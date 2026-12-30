//! Wet Floor Interactive: everything stands on a sheet of wet glass, and is seen in it upside down.
//!
//! Its rules:
//! - The floor goes first. Whatever's to stand there is in the floor fourteen frames before it's there, and what's in the floor leaves before what
//!   stands on it does. One scene, two clocks: `now` over the line, and `now + EARLY` in the floor.
//! - It's all one room, with a white page at its back, and a real camera in it (`Cam`). What's in the floor is that room seen from under it.
//! - Things are gel: poured, with no corners, thickest at the top and lit through at the foot, one lamp in their shoulder. They come straight down
//!   to where they already are in the floor, and stop dead. Only beads and blinds bounce, and the name in the corner hops on a kick.
//! - Nothing has a shadow: gel lets the light through, and that's what's on the floor under it. And BETA isn't in the floor.
//! - The song's in the water: a kick's a ring on it.

use std::arch::x86_64::*;
use std::f32::consts::{PI, TAU};
use std::rc::Rc;

use super::super::house::{Air, House, Lines, Mark, Span};
use super::super::look::cast_for;
use crate::feed::fonts::{Cast, Cut, NORMAL};
use crate::feed::motion::ease::{chance, hop, lerp, out, past, smooth, span};
use crate::feed::motion::ink::{Card, Eye, Path, Place, V3, put, turned};
use crate::feed::motion::letters::{Word, word};
use crate::feed::motion::sheet::Sheet;
use crate::feed::motion::{How, Paint, Stage, TALL, faint};
use crate::feed::pic::{Rgb, mix};
use crate::feed::safe;
use crate::feed::shape::{Map, P};
use crate::lang::ph1 as t;

const WHITE: Rgb = [255, 255, 255];
/// The page where it comes down to the floor, and the floor where things stand on it.
const PAGE_LOW: Rgb = [230, 238, 243];
const FLOOR: Rgb = [207, 221, 230];
const SLATE: Rgb = [59, 75, 87];

static BOLD: Cast = Cast { role: "Wet Floor's words", cuts: &[Cut::new("Verdana", 700, NORMAL), Cut::new("Segoe UI", 700, NORMAL), Cut::new("Arial", 700, NORMAL)], track: 0.0 };

// --- Words -----------------------------------------------------------------------------------------------------------------------------------

/// `text` as it's set, `track` between its letters. The house's own letters do for all of Europe, and for what's between words anywhere.
fn set(text: &str, track: f32) -> Rc<Word> {
    let ours = |c: char| matches!(c as u32, 0..0x530 | 0x1e00..0x2100);
    word(if text.chars().all(ours) { &BOLD } else { cast_for(text, &BOLD) }, text, track)
}

/// `text` on one line no wider than `wide`: `cap` a capital, or less, or as much of it as goes in with `least`.
fn fitted(text: &str, (cap, least): P, wide: f32, track: f32) -> (Rc<Word>, f32) {
    let w = set(text, track);
    let size = (wide / w.wide.max(1e-3)).min(cap);
    if size >= least {
        return (w, size);
    }
    let chars: Vec<char> = text.chars().collect();
    // About as many as there's room for, and then fewer.
    let mut many = ((chars.len() as f32 * size / least) as usize + 2).min(chars.len());
    while many > 1 {
        many -= 1;
        let cut = chars[..many].iter().collect::<String>().trim_end().to_string() + "…";
        let w = set(&cut, track);
        if w.wide * least <= wide {
            return (w, least);
        }
    }
    (w, size)
}

/// `text` on lines no wider than `wide` capitals and as near one length as they go. A word that's too long for one is broken where there aren't
/// gaps between words, and anywhere if it `must` be.
fn lines_of(text: &str, wide: f32, must: bool) -> Vec<Rc<Word>> {
    let words: Vec<(&str, f32)> = text.split_whitespace().map(|w| (w, set(w, 0.0).wide)).collect();
    let gap = 0.42;
    // Which word each line begins with.
    let lines = |wide: f32| {
        let (mut out, mut long) = (Vec::new(), f32::MAX);
        for (i, (_, w)) in words.iter().enumerate() {
            if long + gap + w > wide {
                out.push(i);
                long = *w;
            } else {
                long += gap + w;
            }
        }
        out
    };
    if words.iter().any(|w| w.1 > wide * 1.02) && (must || !text.is_ascii()) {
        // Its letters are its words.
        let letters: Vec<char> = text.chars().collect();
        let many = ((set(text, 0.0).wide / wide.max(1.0)).ceil() as usize).clamp(1, 12);
        return letters.chunks(letters.len().div_ceil(many).max(1)).map(|part| set(part.iter().collect::<String>().trim(), 0.0)).collect();
    }
    let many = lines(wide).len();
    let (mut least, mut most) = (words.iter().map(|w| w.1).fold(0.0, f32::max), wide);
    for _ in 0..8 {
        let mid = (least + most) / 2.0;
        if lines(mid).len() <= many { most = mid } else { least = mid }
    }
    let begins = lines(most.max(least));
    (0..begins.len())
        .filter_map(|i| words.get(begins[i]..begins.get(i + 1).copied().unwrap_or(words.len())))
        .map(|line| set(&line.iter().map(|w| w.0).collect::<Vec<_>>().join(" "), 0.0))
        .collect()
}

// --- The floor's measures -------------------------------------------------------------------------------------------------------------------

/// How far ahead the floor is, in seconds.
const EARLY: f32 = 14.0 / 30.0;
/// Where the floor begins under a video, in the picture's units; and where the video's cut off to fit over it.
const LINE: f32 = 384.0;
const CUT: f32 = 48.0;

// --- What's flat, and all there --------------------------------------------------------------------------------------------------------------

/// Where in `px`, `w` wide, (`u`, `v`) is in 65536ths, between the four pixels round it, in sixteen bits a color. `at` and all of its four have
/// to be in it.
#[inline(always)]
fn four(px: &[[u8; 4]], w: usize, u: i32, v: i32) -> __m128i {
    let at = (v >> 16) as usize * w + (u >> 16) as usize;
    let (Some(top), Some(low)) = (px.get(at..at + 2), px.get(at + w..at + w + 2)) else {
        // SAFETY: SSE2 is every x86-64's.
        return unsafe { _mm_set1_epi16(255) };
    };
    // SAFETY: SSE2 is every x86-64's, and both loads are of eight bytes that are there.
    unsafe {
        let zero = _mm_setzero_si128();
        let (top, low) = (_mm_unpacklo_epi8(_mm_loadl_epi64(top.as_ptr().cast()), zero), _mm_unpacklo_epi8(_mm_loadl_epi64(low.as_ptr().cast()), zero));
        let (fx, fy) = (((u >> 8) & 255) as i16, ((v >> 8) & 255) as i16);
        let side = _mm_srli_epi16::<8>(_mm_add_epi16(_mm_mullo_epi16(top, _mm_set1_epi16(256 - fy)), _mm_mullo_epi16(low, _mm_set1_epi16(fy))));
        _mm_srli_epi16::<8>(_mm_add_epi16(_mm_mullo_epi16(side, _mm_set1_epi16(256 - fx)), _mm_mullo_epi16(_mm_unpackhi_epi64(side, side), _mm_set1_epi16(fx))))
    }
}

/// A picture to be laid on something: how big it is, and it; and whether its pixels are to be seen for what they are, with hard edges.
#[derive(Clone, Copy)]
struct Skin<'a> {
    w: usize,
    h: usize,
    px: &'a [[u8; 4]],
    hard: bool,
}

impl Skin<'_> {
    /// Its color at a place, in 65536ths of its pixels.
    #[inline(always)]
    fn at(&self, u: i32, v: i32) -> __m128i {
        let (most_u, most_v) = (((self.w as i32 - 1) << 16) - 1, ((self.h as i32 - 1) << 16) - 1);
        let (u, v) = if self.hard { ((u + 32768) & !65535, (v + 32768) & !65535) } else { (u, v) };
        four(self.px, self.w, u.clamp(0, most_u), v.clamp(0, most_v))
    }
}

/// How many pixels are straight on in it from the first of them, near enough.
const RUN: usize = 16;

/// `path` of a card, with `plain` on it, that fills the box `place`; or `lit` on it, which is as big, where `lamp` says so: by how far into its
/// light a place is, in pixels. All that's in the middle of it is put straight in, and only its edge is laid as shapes are.
fn face(s: &mut Stage, path: &Path, card: &Card, [x, y, w, h]: [f32; 4], [plain, lit]: [Skin; 2], lamp: impl Fn(f32, f32) -> f32) {
    if plain.w < 2 || plain.h < 2 || (plain.w, plain.h) != (lit.w, lit.h) {
        return;
    }
    let (k, back) = (s.k, card.back());
    let (su, sv) = (plain.w as f32 / w, plain.h as f32 / h);
    // Where a pixel is in the picture that's on it, and how far into the lamp's light.
    let of = |px: f32, py: f32| -> ([i32; 2], f32) {
        let (px, py) = (px / k, py / k);
        let over = 1.0 / (back[6] * px + back[7] * py + back[8]);
        let (u, v) = ((back[0] * px + back[1] * py + back[2]) * over, (back[3] * px + back[4] * py + back[5]) * over);
        ([(u - x) * su - 0.5, (v - y) * sv - 0.5].map(|p| (p.clamp(-8000.0, 8000.0) * 65536.0) as i32), lamp(u, v))
    };
    let mut edge = path.moved(card);
    let [_, top, _, foot] = edge.bounds();
    let (first, last) = ((top * k).floor().clamp(0.0, s.h as f32) as usize, (foot * k).ceil().clamp(0.0, s.h as f32) as usize);
    if first >= last {
        return;
    }
    // From where to where along each row its edges are, and which way they go through its middle.
    let mut rows: Vec<Vec<(f32, f32, i32)>> = vec![Vec::new(); last - first];
    for run in &edge.runs {
        for i in 0..run.len() {
            let (a, b) = (run[i], run[(i + 1) % run.len()]);
            let (a, b) = ((a.0 * k, a.1 * k), (b.0 * k, b.1 * k));
            if !(a.0 + a.1 + b.0 + b.1).is_finite() {
                return;
            }
            let (low, high) = (a.1.min(b.1), a.1.max(b.1));
            let slope = if high - low > 1e-6 { (b.0 - a.0) / (b.1 - a.1) } else { 0.0 };
            let from = (low.floor().max(first as f32) as usize).min(last);
            let to = (high.floor().max(0.0) as usize + 1).min(last);
            for row in from..to {
                let v = row as f32;
                let (p, q) = if high - low > 1e-6 { (a.0 + (v.max(low) - a.1) * slope, a.0 + ((v + 1.0).min(high) - a.1) * slope) } else { (a.0, b.0) };
                let through = if (a.1 <= v + 0.5) == (b.1 <= v + 0.5) { 0 } else if b.1 > a.1 { 1 } else { -1 };
                rows[row - first].push((p.min(q), p.max(q), through));
            }
        }
    }
    let wide = s.w;
    for (row, edges) in rows.iter_mut().enumerate() {
        let row = row + first;
        edges.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (mut right, mut round) = (f32::MIN, 0i32);
        for &mut (l, r, through) in edges {
            // All that's between two edges is one or the other: in it or not.
            let (from, to) = ((right.ceil().max(0.0) as usize).min(wide), (l.floor().max(0.0) as usize).min(wide));
            if round != 0 && from + 2 < to {
                let v = row as f32 + 0.5;
                let out = &mut s.pixels_mut().as_chunks_mut::<4>().0[row * wide + from..row * wide + to];
                let mut here = of(from as f32 + 0.5, v);
                for (n, out) in out.chunks_mut(RUN).enumerate() {
                    let next = of((from + (n + 1) * RUN) as f32 + 0.5, v);
                    let (du, dv) = ((next.0[0] - here.0[0]) / RUN as i32, (next.0[1] - here.0[1]) / RUN as i32);
                    let [mut u, mut v] = here.0;
                    // SAFETY: SSE2 is every x86-64's.
                    unsafe {
                        if here.1.max(next.1) <= 0.0 || here.1.min(next.1) >= 1.0 {
                            let skin = if here.1 <= 0.0 { &plain } else { &lit };
                            let (twos, one) = out.as_chunks_mut::<2>();
                            for two in twos {
                                let c = _mm_unpacklo_epi64(skin.at(u, v), skin.at(u + du, v + dv));
                                let c = _mm_packus_epi16(c, c);
                                *two = [_mm_cvtsi128_si32(c).to_le_bytes(), _mm_cvtsi128_si32(_mm_srli_si128::<4>(c)).to_le_bytes()];
                                (u, v) = (u + du * 2, v + dv * 2);
                            }
                            for p in one {
                                let c = skin.at(u, v);
                                *p = _mm_cvtsi128_si32(_mm_packus_epi16(c, c)).to_le_bytes();
                            }
                        } else {
                            for (i, p) in out.iter_mut().enumerate() {
                                let much = ((here.1 + (next.1 - here.1) * i as f32 / RUN as f32).clamp(0.0, 1.0) * 256.0) as i16;
                                let c = _mm_add_epi16(_mm_mullo_epi16(plain.at(u, v), _mm_set1_epi16(256 - much)), _mm_mullo_epi16(lit.at(u, v), _mm_set1_epi16(much)));
                                let c = _mm_srli_epi16::<8>(c);
                                *p = _mm_cvtsi128_si32(_mm_packus_epi16(c, c)).to_le_bytes();
                                (u, v) = (u + du, v + dv);
                            }
                        }
                    }
                    here = next;
                }
                // And that's cut out of what's left to be laid.
                let (l, t, r, b) = (from as f32 / k, row as f32 / k, to as f32 / k, (row + 1) as f32 / k);
                let hole = if round < 0 { [(l, t), (l, b), (r, b), (r, t)] } else { [(l, t), (r, t), (r, b), (l, b)] };
                (0..round.abs()).for_each(|_| edge.runs.push(hole.to_vec()));
            }
            (right, round) = (right.max(r), round + through);
        }
    }
    s.each(&edge, &Map::ID, How::Over, |x, y| {
        let ([u, v], lamp) = of(x * k, y * k);
        let c = if lamp > 0.5 { lit.at(u, v) } else { plain.at(u, v) };
        // SAFETY: SSE2 is every x86-64's.
        let [b, g, r, _] = unsafe { _mm_cvtsi128_si32(_mm_packus_epi16(c, c)) }.to_le_bytes();
        ([r, g, b], 1.0)
    });
}

// --- Gel --------------------------------------------------------------------------------------------------------------------------------------

/// A color of gel: where it's thick, what it is, and where the light comes out of it.
#[derive(Clone, Copy, PartialEq)]
struct Gel {
    deep: Rgb,
    base: Rgb,
    bright: Rgb,
}

const SKY: Gel = Gel { deep: [2, 70, 158], base: [11, 143, 216], bright: [112, 232, 255] };
const LIME: Gel = Gel { deep: [52, 128, 0], base: [143, 207, 22], bright: [232, 255, 112] };
const PINK: Gel = Gel { deep: [168, 0, 76], base: [245, 48, 127], bright: [255, 170, 208] };
const TANGERINE: Gel = Gel { deep: [196, 66, 0], base: [255, 139, 15], bright: [255, 222, 112] };
/// BETA's, and nothing else's.
const SUNNY: Gel = Gel { deep: [222, 138, 0], base: [255, 210, 31], bright: [255, 246, 150] };
/// What the hand's of; and a card, that's paper with an edge of gel.
const MILK: Gel = Gel { deep: [128, 152, 172], base: [240, 246, 250], bright: WHITE };
const PAPER: Gel = Gel { deep: [11, 143, 216], base: [250, 252, 253], bright: WHITE };
const GELS: [Gel; 4] = [SKY, LIME, PINK, TANGERINE];

fn sharp(v: f32, from: f32, to: f32) -> f32 {
    smooth((v - from) / (to - from))
}

fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

type Light = [f32; 3];

fn light(c: Rgb) -> Light {
    c.map(f32::from)
}

fn color(c: Light) -> Rgb {
    c.map(|v| v as u8)
}

#[inline(always)]
fn to(a: Light, b: Light, k: f32) -> Light {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k)
}

const PURE: Light = [255.0; 3];

/// What's done to a color by where it's seen: so much of it left, and so much light added.
#[derive(Clone, Copy)]
struct Tint {
    keep: Light,
    add: Light,
}

impl Tint {
    const NONE: Tint = Tint { keep: [1.0; 3], add: [0.0; 3] };

    /// And then `k` of the way to `c`.
    fn mixed(self, c: Light, k: f32) -> Tint {
        Tint { keep: self.keep.map(|v| v * (1.0 - k)), add: to(self.add, c, k) }
    }

    /// And then with `c`'s light on it, `k` of that.
    fn lit(self, c: Light, k: f32) -> Tint {
        let less: Light = std::array::from_fn(|i| 1.0 - c[i] / 255.0 * k);
        Tint { keep: std::array::from_fn(|i| self.keep[i] * less[i]), add: std::array::from_fn(|i| self.add[i] * less[i] + c[i] * k) }
    }

    fn on(&self, c: Light) -> Light {
        std::array::from_fn(|i| c[i] * self.keep[i] + self.add[i])
    }
}

impl Gel {
    /// The same, clear: what's empty.
    fn clear(&self) -> Gel {
        Gel { deep: mix(self.deep, WHITE, 0.72), base: mix(self.base, WHITE, 0.84), bright: mix(self.bright, WHITE, 0.90) }
    }

    /// Its color on its flat, from its top (0) to its foot (1): the light goes in at the top and comes out at the foot.
    fn flat(&self, down: f32) -> Light {
        let (deep, base, bright) = (light(self.deep), light(self.base), light(self.bright));
        if down < 0.52 { to(deep, base, smooth(down * 1.35 + 0.32)) } else { to(base, bright, smooth((down - 0.50) * 1.55)) }
    }

    /// The same on its shoulder, where it leans (`x`, `y`), right and down, and is `deep` of the way in from its edge.
    fn shoulder(&self, down: f32, (x, y): P, deep: f32) -> Light {
        let (steep, aside) = ((x * x + y * y).sqrt().min(1.0), x.abs());
        let c = Tint::NONE
            // It's thicker round its edge, all but at its foot.
            .mixed(light(self.deep), sharp(steep, 0.35, 0.95) * (0.72 - 0.60 * smooth(y * 1.6 + 0.2)))
            // The white floor, in what faces it, and the page on either side.
            .lit(light(self.bright), sharp(y, 0.30, 0.62) * 0.75)
            .mixed(PURE, sharp(y, 0.60, 0.74) * 0.55 + sharp(aside, 0.70, 0.80) * (1.0 - sharp(aside, 0.84, 0.90)) * 0.42)
            // The lamp over it, in its shoulder: a long box, with hard edges.
            .mixed(PURE, sharp(-y, 0.24, 0.31) * (1.0 - sharp(-y, 0.66, 0.76)) * (1.0 - sharp(aside, 0.50, 0.66)) * 0.94)
            .on(self.flat(down * 0.94 + y * 0.34));
        // Its very edge is a line all round, darker.
        to(c, to(light(self.deep), light(self.base), down.clamp(0.0, 1.0) * 0.55), (1.0 - ((deep - 0.07) * 7.7).clamp(0.0, 1.0)) * 0.85)
    }

    /// A bead of it, where that faces (`x`, `y`).
    fn bead(&self, x: f32, y: f32) -> Rgb {
        let far = (x * x + y * y).min(1.0);
        let z = (1.0 - far).sqrt();
        let c = to(light(self.deep), light(self.base), smooth(z * 1.1 + y * 0.35 + 0.1));
        // The lamp, as a box seen in it.
        let (a, b) = (x.atan2(z), y.clamp(-1.0, 1.0).asin());
        let lamp = sharp(a, -0.78, -0.70) * (1.0 - sharp(a, 0.44, 0.52)) * sharp(-b, 0.42, 0.48) * (1.0 - sharp(-b, 1.00, 1.08));
        let foot = sharp(y - x * 0.1, 0.12, 0.85) * (0.35 + 0.65 * far) * 0.95;
        color(Tint::NONE.lit(light(self.bright), foot).mixed(PURE, sharp(far, 0.80, 1.0) * sharp(y, 0.1, 0.7) * 0.5).mixed(PURE, lamp * 0.93).on(c))
    }
}

/// `run` without the points that are nearly on the line between their neighbors.
fn plainer(run: &[P], by: f32) -> Vec<P> {
    fn halve(run: &[P], by: f32, out: &mut Vec<P>) {
        let (Some(a), Some(b)) = (run.first(), run.last()) else { return };
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let l = dx.hypot(dy);
        let off = |p: &P| if l < 1e-6 { (p.0 - a.0).hypot(p.1 - a.1) } else { ((p.0 - a.0) * dy - (p.1 - a.1) * dx).abs() / l };
        let (at, far) = run.iter().enumerate().map(|(i, p)| (i, off(p))).fold((0, 0.0), |m, p| if p.1 > m.1 { p } else { m });
        if far > by && at > 0 && at + 1 < run.len() {
            halve(&run[..=at], by, out);
            halve(&run[at..], by, out);
        } else {
            out.push(*a);
        }
    }
    let mut round = run.to_vec();
    round.extend(run.first());
    let mut out = Vec::new();
    halve(&round, by, &mut out);
    out
}

fn area(run: &[P]) -> f32 {
    (0..run.len()).map(|i| (run[i], run[(i + 1) % run.len()])).map(|(a, b)| a.0 * b.1 - b.0 * a.1).sum()
}

/// The room's right and its down, as the camera has them.
fn room(eye: &Eye, at: V3) -> (V3, V3) {
    let from = eye.sees(at);
    let of = |i: usize| {
        let mut p = at;
        p[i] += 1.0;
        let to = eye.sees(p);
        std::array::from_fn(|i| to[i] - from[i])
    };
    (of(0), of(1))
}

/// Something's front, looked at place by place before it's painted: how far each is from its edge (in its own units, less than 0 outside it), and
/// which way that is.
struct Lie {
    from: P,
    /// How many places there are a unit, and how many across and down.
    fine: f32,
    w: usize,
    h: usize,
    all: Vec<(f32, P)>,
}

impl Lie {
    /// `path`'s, as far as `bevel` in: past that it's all the same.
    fn new(path: &Path, bevel: f32, fine: f32) -> Lie {
        let [l, t, r, b] = path.bounds();
        let pad = 2.0 / fine;
        let from = (l - pad, t - pad);
        let many = |v: f32| ((v * fine).ceil().max(0.0) as usize).clamp(2, 1600);
        let (w, h) = (many(r - l + 2.0 * pad), many(b - t + 2.0 * pad));
        let mut near = vec![(bevel * bevel, 0.0f32, 0.0f32); w * h];
        // Where a row goes into it and comes out of it.
        let mut turns: Vec<Vec<(f32, i32)>> = vec![Vec::new(); h];
        for run in &path.runs {
            let mut run = run.clone();
            run.dedup_by(|a, b| (a.0 - b.0).hypot(a.1 - b.1) < 1e-4);
            // Which way each of its edges faces, one side or the other; and at a corner that's hardly one, what's between the two of them, for a curve
            // to be a curve.
            let faces: Vec<P> = (0..run.len()).map(|i| (run[i], run[(i + 1) % run.len()])).map(|(a, b)| { let l = (b.0 - a.0).hypot(b.1 - a.1).max(1e-9); ((b.1 - a.1) / l, (a.0 - b.0) / l) }).collect();
            let between = |n: P, other: P| if n.0 * other.0 + n.1 * other.1 > 0.86 { ((n.0 + other.0) / 2.0, (n.1 + other.1) / 2.0) } else { n };
            for i in 0..run.len() {
                let (a, c) = (run[i], run[(i + 1) % run.len()]);
                let (dx, dy) = (c.0 - a.0, c.1 - a.1);
                let l = dx * dx + dy * dy;
                if l < 1e-10 || !l.is_finite() {
                    continue;
                }
                let n = faces[i];
                let (first, last) = (between(n, faces[(i + run.len() - 1) % run.len()]), between(n, faces[(i + 1) % run.len()]));
                let span = |lo: f32, hi: f32, from: f32, n: usize| ((((lo - from) * fine).floor().max(0.0)) as usize, ((((hi - from) * fine).ceil().max(0.0)) as usize).min(n));
                let (x0, x1) = span(a.0.min(c.0) - bevel, a.0.max(c.0) + bevel, from.0, w);
                let (y0, y1) = span(a.1.min(c.1) - bevel, a.1.max(c.1) + bevel, from.1, h);
                for py in y0..y1 {
                    let y = from.1 + (py as f32 + 0.5) / fine;
                    if (a.1 <= y) != (c.1 <= y) {
                        turns[py].push((a.0 + dx * (y - a.1) / dy, if dy > 0.0 { 1 } else { -1 }));
                    }
                    for (px, was) in near[py * w..][..w].iter_mut().enumerate().take(x1).skip(x0) {
                        let x = from.0 + (px as f32 + 0.5) / fine;
                        let s = (((x - a.0) * dx + (y - a.1) * dy) / l).clamp(0.0, 1.0);
                        let to = (a.0 + dx * s - x, a.1 + dy * s - y);
                        let far = to.0 * to.0 + to.1 * to.1;
                        if far < was.0 {
                            let side = if s <= 0.0 || s >= 1.0 { 0.0 } else { (to.0 * n.0 + to.1 * n.1).signum() };
                            *was = if side == 0.0 { (far, to.0, to.1) } else { (far, lerp(first.0, last.0, s) * side, lerp(first.1, last.1, s) * side) };
                        }
                    }
                }
            }
        }
        let mut all = Vec::with_capacity(w * h);
        for (row, turns) in near.chunks_exact(w).zip(&mut turns) {
            turns.sort_by(|a, b| a.0.total_cmp(&b.0));
            let (mut next, mut round) = (turns.iter().peekable(), 0);
            for (px, (far, dx, dy)) in row.iter().enumerate() {
                let x = from.0 + (px as f32 + 0.5) / fine;
                while let Some((_, way)) = next.next_if(|t| t.0 <= x) {
                    round += way;
                }
                let (far, l) = (far.sqrt(), dx.hypot(*dy).max(1e-6));
                all.push((if round == 0 { -far } else { far }, (dx / l, dy / l)));
            }
        }
        Lie { from, fine, w, h, all }
    }

    /// The box all of its places are in.
    fn place(&self) -> [f32; 4] {
        [self.from.0, self.from.1, self.w as f32 / self.fine, self.h as f32 / self.fine]
    }
}

/// Something poured of gel, that stands: its front painted once, and kept.
struct Solid {
    path: Path,
    /// Its sides: two ends, and which way what's between them faces.
    edges: Vec<(P, P, P)>,
    gel: Gel,
    top: f32,
    foot: f32,
    /// The box its front was painted in, how big that is painted, and it: as it is, and with the lamp in it.
    place: [f32; 4],
    size: (usize, usize),
    front: [Vec<[u8; 4]>; 2],
    /// The same front with nothing in it, and white for the stripes in it: only where it's ever less than full.
    empty: Option<(Sheet, Sheet)>,
}

/// A wave, near enough: as `sin` goes, and for a tenth of it.
#[inline(always)]
fn wave(a: f32) -> f32 {
    let k = a * (1.0 / TAU);
    let k = k - (k + 1000.0) as i32 as f32 + 1000.0;
    // From 0 to 1 round: two arches.
    let x = k * 2.0 - 1.0;
    -4.0 * x * (1.0 - x.abs())
}

/// Where something stands, how it's turned, and how big it is.
type Stood = (V3, V3, f32);

/// How the light is on something, at the moment, and how much there is in it.
#[derive(Clone, Copy)]
struct Shine {
    /// Where the light that goes across is, along it.
    sweep: f32,
    /// How high the gel's up in it, from its foot, in its own units: over that it's clear.
    full: f32,
    /// How far along it the gel's got, and how far the stripes in it have.
    along: f32,
    stripes: Option<f32>,
}

const DULL: Shine = Shine { sweep: -999.0, full: 999.0, along: 999.0, stripes: None };

impl Solid {
    /// `path` with a shoulder `bevel` of its units wide, as fine as `fine` pixels a unit.
    fn new(path: Path, bevel: f32, fine: f32, gel: Gel) -> Solid {
        let lie = Lie::new(&path, bevel, fine);
        Solid::poured(path, &lie, bevel, gel)
    }

    /// A pill's outline: 1 tall and this long, from 0, standing on its foot.
    fn pill(long: f32) -> Path {
        let end = |x: f32, from: f32| (0..=24).map(move |i| from + i as f32 / 24.0 * PI).map(move |a| (x + a.cos() * 0.5, a.sin() * 0.5 - 0.5));
        Path::of(end((long - 0.5).max(0.5), -PI / 2.0).chain(end(0.5, PI / 2.0)).collect())
    }

    fn poured(path: Path, lie: &Lie, bevel: f32, gel: Gel) -> Solid {
        let [_, top, _, foot] = path.bounds();
        let tall = (foot - top).max(1e-3);
        let plain = Solid::painted(lie, &gel, bevel, (top, foot));
        // The lamp's on its flat, brightest at its top. Where that ends is for later: here it's all over.
        let mut lit = plain.clone();
        for (y, row) in lit.chunks_exact_mut(lie.w).enumerate() {
            let low = (lie.from.1 + (y as f32 + 0.5) / lie.fine - top) / tall;
            for (p, (far, _)) in row.iter_mut().zip(&lie.all[y * lie.w..]) {
                let k = (0.50 - 0.32 * (low / 0.47).clamp(0.05, 1.0)) * ((far / bevel - 0.86) * 8.3).clamp(0.0, 1.0);
                if k > 0.0 {
                    *p = p.map(|v| v + (f32::from(255 - v) * k) as u8);
                }
            }
        }
        let way = if path.runs.iter().map(|r| area(r)).sum::<f32>() < 0.0 { -1.0 } else { 1.0 };
        let mut edges = Vec::new();
        for run in &path.runs {
            let run = plainer(run, tall * 0.002);
            for i in 0..run.len() {
                let (a, b) = (run[i], run[(i + 1) % run.len()]);
                let l = (b.0 - a.0).hypot(b.1 - a.1);
                if l > 1e-5 {
                    edges.push((a, b, ((b.1 - a.1) / l * way, (a.0 - b.0) / l * way)));
                }
            }
        }
        Solid { edges, gel, top, foot, place: lie.place(), size: (lie.w, lie.h), front: [plain, lit], empty: None, path }
    }

    /// The same, for what isn't always full: none of its sides is longer than `most` in one piece, so that they can be told apart.
    fn vessel(path: Path, bevel: f32, fine: f32, gel: Gel, most: f32) -> Solid {
        let lie = Lie::new(&path, bevel, fine);
        let mut all = Solid::poured(path, &lie, bevel, gel);
        // It comes a hair past its edge, over what's in it.
        let far = |i: usize| lie.all.get(i).map_or(-1.0, |p| p.0);
        let clear = Solid::painted(&lie, &gel.clear(), bevel, (all.top, all.foot));
        let clear = Sheet::new(lie.w, lie.h, |x, y| { let i = y * lie.w + x; let [b, g, r, _] = clear.get(i).copied().unwrap_or([255; 4]); ([r, g, b], (far(i) * fine + 1.0).clamp(0.0, 1.0)) });
        let white = Sheet::new(lie.w, lie.h, |x, y| (WHITE, (far(y * lie.w + x) / bevel * 4.0).clamp(0.0, 1.0)));
        all.empty = Some((clear, white));
        all.edges = all
            .edges
            .iter()
            .flat_map(|(a, b, n)| {
                let many = (((b.0 - a.0).hypot(b.1 - a.1) / most).ceil() as usize).clamp(1, 60);
                let at = |i: usize| (lerp(a.0, b.0, i as f32 / many as f32), lerp(a.1, b.1, i as f32 / many as f32));
                (0..many).map(|i| (at(i), at(i + 1), *n)).collect::<Vec<_>>()
            })
            .collect();
        all
    }

    /// The front that `lie` is, of `gel`: its color runs on past its edge, for it to be cut out of that as smoothly as anything is.
    fn painted(lie: &Lie, gel: &Gel, bevel: f32, (top, foot): P) -> Vec<[u8; 4]> {
        let tall = (foot - top).max(1e-3);
        let mut out = Vec::with_capacity(lie.all.len());
        for (y, row) in lie.all.chunks_exact(lie.w).enumerate() {
            let low = (lie.from.1 + (y as f32 + 0.5) / lie.fine - top) / tall;
            let flat = color(gel.flat(low * 0.94));
            out.extend(row.iter().map(|(far, way)| {
                let deep = far.max(0.0) / bevel;
                // It's round: steepest at the edge, flat where it meets the front.
                let tilt = ((1.0 - deep) * PI * 0.36).sin();
                let [r, g, b] = if deep >= 0.999 { flat } else { color(gel.shoulder(low, (way.0 * tilt, way.1 * tilt), deep)) };
                [b, g, r, 255]
            }));
        }
        out
    }

    /// It, `deep` of its own units through.
    fn stand(&self, s: &mut Stage, eye: &Eye, (at, turn, scale): Stood, deep: f32, shine: Shine) {
        let card = eye.card(at, turn, scale);
        let [x, y, w, h] = self.place;
        // What's off the picture altogether isn't drawn.
        let through = turned([0.0, 0.0, deep * scale], turn);
        let mut both = Path::rect(x, y, w, h).moved(&card);
        both.runs.extend(Path::rect(x, y, w, h).moved(&eye.card(std::array::from_fn(|i| at[i] + through[i]), turn, scale)).runs);
        let [l, t, r, b] = both.bounds();
        if r <= 0.0 || b <= 0.0 || l >= s.wide() || t >= s.h as f32 / s.k {
            return;
        }
        self.sides(s, eye, (at, turn, scale), deep, shine);
        let tall = self.foot - self.top;
        // The lamp's in its front down to an edge that's bent, as it is in anything that's not quite flat, and that runs along as we go by.
        let seen = eye.sees(at);
        let lean = (turn[1] + dot(room(eye, at).0, seen) / seen[2].max(1.0)) * 4.0 + 0.6;
        let (near, bent) = (ZOOM / seen[2].max(1.0) * scale * s.k, 2.4 / tall.max(1.0));
        let [plain, lit] = [0, 1].map(|i| Skin { w: self.size.0, h: self.size.1, px: &self.front[i], hard: false });
        face(s, &self.path, &card, self.place, [plain, lit], |u, v| (self.top + (wave(u * bent + lean) * 0.06 + 0.47) * tall - v) * near);
        if let Some((clear, white)) = &self.empty {
            if let Some(by) = shine.stripes {
                let at = |k: f32, v: f32| ((k / 1.35 + by - v * 0.75) / 0.9, v);
                let from = (x * 0.9 + self.top * 0.75 - by) * 1.35;
                let runs = (0..60).map(|i| from.floor() - 1.0 + i as f32).filter(|k| at(*k, self.foot).0 < x + w).map(|k| vec![at(k, self.top), at(k + 0.5, self.top), at(k + 0.5, self.foot), at(k, self.foot)]);
                s.cut(&Path { runs: runs.collect() }, white, self.place, &card, How::Over, 0.22);
            }
            // Where there's nothing in it. The end of what's in it bulges.
            if shine.along < x + w {
                let mut end = (0..=10).map(|i| i as f32 / 10.0 - 0.5).map(|k| (shine.along - k * k * tall * 0.9, self.top + (k + 0.5) * tall));
                let run = [(x + w, self.top - 1.0)].into_iter().chain(end.clone().next().map(|p| (p.0, self.top - 1.0))).chain(end.clone()).chain(end.next_back().map(|p| (p.0, self.foot + 1.0))).chain([(x + w, self.foot + 1.0)]);
                s.cut(&Path::of(run.collect()), clear, self.place, &card, How::Over, 1.0);
            }
            if shine.full < tall {
                s.cut(&Path::rect(x, self.top - 1.0, w, tall + 1.0 - shine.full.max(0.0)), clear, self.place, &card, How::Over, 1.0);
            }
        }
        // And the light that goes across it.
        let across = 0.17 * tall.max(1.0);
        if shine.sweep > x - across - 0.45 * tall && shine.sweep < x + w + across + 0.45 * tall {
            let from = card.at((0.0, 0.0));
            let (along, down) = (card.at((0.1 * tall, 0.0)), card.at((0.0, 0.1 * tall)));
            // The picture's own right and down, on it: near enough one all over.
            let (a, b, c, d) = ((along.0 - from.0) / (0.1 * tall), (along.1 - from.1) / (0.1 * tall), (down.0 - from.0) / (0.1 * tall), (down.1 - from.1) / (0.1 * tall));
            let all = a * d - b * c;
            if all.abs() > 1e-6 {
                let (kx, ky) = ((d - b * 0.45) / all, (a * 0.45 - c) / all);
                s.each(&self.path, &card, How::Over, |px, py| {
                    let k = 1.0 - (((px - from.0) * kx + (py - from.1) * ky - shine.sweep) / across).abs();
                    (WHITE, if k > 0.0 { smooth(k * 1.6) * 0.85 } else { 0.0 })
                });
            }
        }
    }

    /// What's between its front and its back: those that face us, the furthest first. Each has the page in it along its front edge, and is
    /// thicker the further back it goes.
    fn sides(&self, s: &mut Stage, eye: &Eye, (at, turn, scale): Stood, deep: f32, shine: Shine) {
        let front = eye.card(at, turn, scale);
        let through = turned([0.0, 0.0, deep * scale], turn);
        let back = eye.card(std::array::from_fn(|i| at[i] + through[i]), turn, scale);
        let (right, down) = front.sides();
        let (_, ey) = room(eye, at);
        let (full, clear) = (self.gel, self.gel.clear());
        let mut all: Vec<(f32, [P; 4], f32, bool)> = Vec::with_capacity(self.edges.len());
        // Its front comes a hair over them.
        let hair = 0.7 / (scale * s.k);
        for (a, b, n) in &self.edges {
            let way: V3 = std::array::from_fn(|i| right[i] * n.0 + down[i] * n.1);
            let seen = eye.sees(front.place(((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0)));
            if seen[2] < 8.0 || dot(way, seen) >= 0.0 {
                continue;
            }
            let empty = (a.0 + b.0) / 2.0 > shine.along || self.foot - (a.1 + b.1) / 2.0 > shine.full;
            let (a, b) = ((a.0 - n.0 * hair, a.1 - n.1 * hair), (b.0 - n.0 * hair, b.1 - n.1 * hair));
            all.push((seen[2], [front.at(a), front.at(b), back.at(b), back.at(a)], dot(ey, way), empty));
        }
        all.sort_by(|a, b| b.0.total_cmp(&a.0));
        // Under them all, so that nothing shows between one and the next.
        let mut under = Path::default();
        for (_, four, ..) in &all {
            let mut run = four.to_vec();
            if area(&run) < 0.0 {
                run.reverse();
            }
            under.runs.push(run);
        }
        let seen = all.iter().map(|(_, four, ..)| area(four).abs()).sum::<f32>() * s.k * s.k / all.len().max(1) as f32;
        // Where they're all a few pixels big, that's all that's to be seen of them.
        let tiny = seen < 14.0;
        let under_all = if shine.along < 99.0 { &clear } else { &full };
        s.fill(&under, &Map::ID, mix(under_all.base, under_all.deep, if tiny { 0.5 } else { 0.3 }));
        if tiny {
            return;
        }
        // All of them are drawn as finely as they're big, on the whole: one that isn't as the next would be seen.
        for (_, four, up, empty) in all {
            let g = if empty { clear } else { full };
            // Facing up it has the lamp in it, facing down the floor, and to the side neither.
            let (lamp, floor) = (sharp(-up, 0.35, 0.8), sharp(up, 0.2, 0.8));
            let body = mix(mix(g.base, g.deep, 0.62 - 0.5 * floor), g.bright, floor * 0.5);
            let near = mix(mix(body, g.base, 0.7), WHITE, 0.18 + 0.60 * lamp + 0.25 * floor);
            let far = mix(body, g.deep, 0.35 * (1.0 - floor));
            let mid = mix(mix(body, WHITE, 0.42 * lamp), g.bright, 0.12);
            let half = |a: P, b: P| ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
            if seen < 60.0 {
                s.fill(&Path::of(four.to_vec()), &Map::ID, mix(mix(near, mid, 0.6), far, 0.45));
                continue;
            }
            if seen < 450.0 {
                // Too small for its colors to be seen to run into each other.
                let part = |a: P, b: P, k: f32| (lerp(a.0, b.0, k), lerp(a.1, b.1, k));
                let cut = [part(four[0], four[3], 0.32), part(four[1], four[2], 0.32)];
                let last = [part(four[0], four[3], 0.68), part(four[1], four[2], 0.68)];
                for (run, c) in [([four[0], four[1], four[2], four[3]], mix(mid, far, 0.36)), ([last[0], last[1], four[2], four[3]], mix(mid, far, 0.8)), ([four[0], four[1], cut[1], cut[0]], mix(near, mid, 0.2))] {
                    s.fill(&Path::of(run.to_vec()), &Map::ID, c);
                }
                continue;
            }
            let stops = [(0.0, near), (0.30, mix(near, mid, 0.55)), (0.34, mid), (1.0, far)];
            s.fill(&Path::of(four.to_vec()), &Map::ID, Paint::Along(half(four[0], four[1]), half(four[3], four[2]), &stops));
        }
    }

    /// It at `t`, `up` over its place, and `at` says where that is at a moment: standing; or where it's going too fast to be seen for what it is,
    /// a streak of what it's made of.
    fn come(&self, s: &mut Stage, eye: &Eye, (t, up): P, deep: f32, shine: Shine, at: impl Fn(f32) -> Stood) {
        let place = |t: f32| {
            let (at, turn, scale) = at(t);
            eye.card(at, turn, scale)
        };
        let (now, was) = (at(t), at(t - 1.0 / 60.0));
        if up < 0.5 || (now.0[1] - was.0[1]).abs() < 10.0 {
            return self.stand(s, eye, now, deep, shine);
        }
        let (a, b) = (place(t).at((0.0, self.top)), place(t).at((0.0, self.foot)));
        let g = &self.gel;
        let edge = if *g == PAPER || *g == MILK { mix(g.deep, WHITE, 0.55) } else { g.deep };
        let stops = [(0.0, edge), (0.12, mix(g.base, WHITE, 0.5)), (0.45, mix(g.base, WHITE, 0.2)), (0.5, g.base), (1.0, g.bright)];
        s.moving(&self.path, t, place, Paint::Along(a, b, &stops));
    }
}

// --- Pictures that stand ---------------------------------------------------------------------------------------------------------------------

/// A picture kept, for it to be stood in the room: as it is, and at half and a quarter of its size.
#[derive(Default)]
struct Shot {
    sizes: [(usize, usize, Vec<[u8; 4]>); 3],
    /// Whether its pixels are to be seen for what they are, with hard edges.
    hard: bool,
}

/// `px`, `w` by `h`, at half its size.
fn halved(px: &[[u8; 4]], w: usize, h: usize, out: &mut Vec<[u8; 4]>) -> (usize, usize) {
    let (hw, hh) = (w / 2, h / 2);
    out.clear();
    out.reserve(hw * hh);
    for y in 0..hh {
        let (a, b) = (&px[y * 2 * w..][..w], &px[(y * 2 + 1) * w..][..w]);
        out.extend(a.as_chunks::<2>().0.iter().zip(b.as_chunks::<2>().0).map(|(a, b)| std::array::from_fn(|i| ((u16::from(a[0][i]) + u16::from(a[1][i]) + u16::from(b[0][i]) + u16::from(b[1][i]) + 2) >> 2) as u8)));
    }
    (hw, hh)
}

impl Shot {
    /// What's on the stage, down to `rows`.
    fn take(&mut self, s: &Stage, rows: usize) {
        let rows = rows.min(s.h);
        let (w, px) = (s.w, s.pixels().as_chunks::<4>().0);
        let [first, second, third] = &mut self.sizes;
        first.2.clear();
        first.2.extend_from_slice(&px[..w * rows]);
        (first.0, first.1) = (w, rows);
        (second.0, second.1) = halved(&first.2, w, rows, &mut second.2);
        (third.0, third.1) = halved(&second.2, second.0, second.1, &mut third.2);
    }

    /// It in squares, `each` of its pixels across.
    fn squares(&self, each: usize) -> Shot {
        // From the quarter of it, which is near enough and a sixteenth of the work.
        let (from, each) = if each >= 8 && self.sizes[2].1 > 1 { (&self.sizes[2], each / 4) } else { (&self.sizes[0], each) };
        let (w, h) = ((from.0 / each.max(1)).max(1), (from.1 / each.max(1)).max(1));
        let px = (0..w * h)
            .map(|i| {
                let mut sum = [0u32; 4];
                for y in 0..each {
                    let at = (i / w * each + y) * from.0 + i % w * each;
                    from.2.iter().skip(at).take(each).for_each(|p| (0..4).for_each(|c| sum[c] += u32::from(p[c])));
                }
                sum.map(|v| (v / (each * each).max(1) as u32) as u8)
            })
            .collect();
        Shot { sizes: [(w, h, px), (0, 0, Vec::new()), (0, 0, Vec::new())], hard: true }
    }

    /// As if seen through so much of the page.
    fn hush(&mut self, much: f32) {
        let table: [u8; 256] = std::array::from_fn(|v| (v as f32 + (246.0 - v as f32) * much) as u8);
        for (_, _, px) in &mut self.sizes {
            px.iter_mut().for_each(|p| (0..3).for_each(|i| p[i] = table[usize::from(p[i])]));
        }
    }

    fn any(&self) -> bool {
        self.sizes[0].1 > 1
    }

    /// It over the box (`x`, `y`, `w`, `h`) of a card, its corners as round as `round`, and only from `cut.0` to `cut.1` along it. `part` of its
    /// width is shown, from its middle.
    fn paste(&self, s: &mut Stage, card: &Card, [x, y, w, h]: [f32; 4], round: f32, cut: P, part: f32) {
        let (l, r) = (x.max(cut.0), (x + w).min(cut.1));
        if r - l < 0.5 || !self.any() {
            return;
        }
        // The size nearest to how big it's seen, and never much smaller.
        let (a, b) = (card.at((x, y + h / 2.0)), card.at((x + w, y + h / 2.0)));
        let seen = ((b.0 - a.0).hypot(b.1 - a.1) * s.k / part.max(0.05)).max(((card.at((x, y)).1 - card.at((x, y + h)).1) * s.k).abs() * self.sizes[0].0 as f32 / self.sizes[0].1 as f32);
        let from = self.sizes.iter().filter(|z| z.0 > 1 && z.1 > 1).take_while(|z| z.0 as f32 > seen * 0.8 || z.0 == self.sizes[0].0).last().unwrap_or(&self.sizes[0]);
        let skin = Skin { w: from.0, h: from.1, px: &from.2, hard: self.hard };
        let whole = w / part.max(0.05);
        let place = [x + (w - whole) / 2.0, y, whole, h];
        // Its foot stands on something: only its top corners are round.
        let path = if l > x || r < x + w || round <= 0.0 {
            Path::rect(l, y, r - l, h)
        } else {
            let arc = |cx: f32, from: f32| (0..=8).map(move |i| from + i as f32 / 8.0 * PI / 2.0).map(move |a| (cx + a.cos() * round, y + round + a.sin() * round));
            Path::of(arc(x + round, PI).chain(arc(x + w - round, PI * 1.5)).chain([(x + w, y + h), (x, y + h)]).collect())
        };
        face(s, &path, card, place, [skin, skin], |_, _| 0.0);
    }
}

// --- The camera, and the floor ---------------------------------------------------------------------------------------------------------------

/// Where the camera is and what it looks at: x is to the right, y down with the floor at 0, z away.
#[derive(Clone, Copy, Debug)]
struct Cam {
    at: V3,
    to: V3,
    roll: f32,
    /// How soon what's in the floor is lost in it: at once, almost, under a video (1), for the floor to be white; and further down than there is
    /// any of (0).
    thin: f32,
}

/// How far off a unit's one in the picture.
const ZOOM: f32 = 640.0;

impl Cam {
    /// Where it is for a video: square on, so that what stands at 0 is as it was in the picture, its foot at `line`.
    fn home(line: f32) -> Cam {
        let y = TALL / 2.0 - line;
        Cam { at: [0.0, y, -ZOOM], to: [0.0, y, 0.0], roll: 0.0, thin: 1.0 }
    }

    /// Level, `to` before what's at 0, `x` to the side of what it looks at, for the floor to begin at `line` there.
    fn level(x: f32, look: f32, far: f32, line: f32) -> Cam {
        let y = (TALL / 2.0 - line) * far.hypot(x - look) / ZOOM;
        Cam { at: [x, y, -far], to: [look, y, 0.0], roll: 0.0, thin: 0.0 }
    }

    fn towards(self, to: Cam, k: f32) -> Cam {
        let of = |a: V3, b: V3| std::array::from_fn(|i| lerp(a[i], b[i], k));
        Cam { at: of(self.at, to.at), to: of(self.to, to.to), roll: lerp(self.roll, to.roll, k), thin: lerp(self.thin, to.thin, k) }
    }

    fn eye(&self, middle: P) -> Eye {
        Eye::new(self.at, self.to, self.roll, ZOOM, middle)
    }

    /// The camera under the floor, that sees what's in it: its picture's upside down.
    fn under(&self, middle: P) -> Eye {
        let over = |[x, y, z]: V3| [x, -y, z];
        Eye::new(over(self.at), over(self.to), -self.roll, ZOOM, (middle.0, TALL - middle.1))
    }
}

/// Something that touched the water: where, how long ago, and how hard.
#[derive(Clone, Copy, Debug)]
struct Ring {
    x: f32,
    z: f32,
    ago: f32,
    hard: f32,
}

/// Light that's come through gel, on the floor.
#[derive(Clone, Copy, Debug)]
struct Pool {
    x: f32,
    z: f32,
    r: (f32, f32),
    c: Rgb,
    much: f32,
}

/// What's on the floor itself.
#[derive(Default)]
struct Wet {
    rings: Vec<Ring>,
    pools: Vec<Pool>,
}

/// How long a ring's seen, in seconds, how fast it goes, and how far it is from one crest to the next.
const RINGS: f32 = 1.9;
const RUNS: f32 = 330.0;
const CREST: f32 = 84.0;
/// How far apart the places along a row are that the water's looked at, in pixels; and how far from a ring's middle the steps of its table are.
const STEP: usize = 8;
const FAR: f32 = 4.0;

/// What the floor's like at a place, whatever the water does.
#[derive(Clone, Copy, Default)]
struct There {
    /// Where that is in the room: along, and away.
    x: f32,
    z: f32,
    /// How far under the line it is, where things stand.
    below: f32,
    /// How much of what's in it's seen, and how far that's out of focus.
    much: f32,
    soft: f32,
    /// Its own color, blue first.
    own: [f32; 4],
}

impl There {
    /// With the water leaning there: one side of a wave has the page in it, and the other what's darker.
    #[inline(always)]
    fn wet(&mut self, lean: f32) {
        let (to, much) = if lean > 0.0 { ([214.0, 176.0, 120.0], (lean * 0.62).min(0.6)) } else { ([255.0; 3], (-lean * 1.4).min(0.9)) };
        (0..3).for_each(|i| self.own[i] += (to[i] - self.own[i]) * much);
        self.much *= 1.0 - 0.35 * lean.abs().min(1.0);
    }

    fn towards(&self, to: &There, k: f32) -> There {
        let of = |a: f32, b: f32| a + (b - a) * k;
        There { x: of(self.x, to.x), z: of(self.z, to.z), below: of(self.below, to.below), much: of(self.much, to.much), soft: of(self.soft, to.soft), own: std::array::from_fn(|i| of(self.own[i], to.own[i])) }
    }
}

/// The same, as it's laid: where it is in the mirror, in 65536ths of its pixels, and whether that's just where it'd be if there weren't any water;
/// how much is seen of what's in it and how far out of focus that is, in 32768ths; and its own color, in 128ths.
struct Col {
    still: bool,
    u: i32,
    v: i32,
    much: i16,
    soft: i16,
    own: __m128i,
}

/// The floor: what's in it, as seen from under it, before it's laid.
struct Floor {
    /// What's in it, the other way up: a stage as big as the picture's, and one that's only as tall as the floor is where the camera's level.
    mirrors: [Stage; 2],
    /// Which of the two it's in, and how big the picture is.
    low: usize,
    w: usize,
    h: usize,
    small: Vec<[u8; 4]>,
    soft: Vec<[u8; 4]>,
}

/// How much of the picture the floor is where the camera's level, and a little over that, for what the water bends into it.
const LEVEL: f32 = 0.54;

impl Floor {
    fn new(w: usize, h: usize) -> Floor {
        // A picture that's small as it is has the one.
        let short = if h >= 400 { (h as f32 * LEVEL) as usize } else { h };
        let mut low = Stage::new(w, short);
        low.k = h as f32 / TALL;
        Floor { mirrors: [Stage::new(w, h), low], low: 0, w, h, small: Vec::new(), soft: Vec::new() }
    }

    /// The one for a picture this big.
    fn of<'a>(floor: &'a mut Option<Floor>, s: &Stage) -> &'a mut Floor {
        if floor.as_ref().is_some_and(|f| (f.w, f.h) != (s.w, s.h)) {
            *floor = None;
        }
        floor.get_or_insert_with(|| Floor::new(s.w, s.h))
    }

    /// What it's drawn in, where `rows` of it are to be seen: made no taller than that, but for being taken for a set's.
    fn mirror(&mut self, rows: usize) -> &mut Stage {
        let all = |s: &Stage| s.pixels().len() / 4 / s.w.max(1);
        self.low = usize::from(rows <= all(&self.mirrors[1]));
        let mirror = &mut self.mirrors[self.low];
        mirror.h = rows.max(200).min(all(mirror));
        mirror
    }

    /// What's over a picture's row `line`, the other way up: what's in the floor that begins there.
    fn reflect(&mut self, s: &Stage, line: usize) {
        let (w, h) = (s.w, s.h);
        if (self.w, self.h) != (w, h) || line == 0 || line >= h {
            return;
        }
        let from = s.pixels().as_chunks::<4>().0;
        let most = h - line;
        let rows = (most + (14.0 * s.k) as usize + 1).min(h);
        let mirror = self.mirror(rows);
        let rows = rows.min(mirror.h);
        for (row, to) in mirror.pixels_mut().as_chunks_mut::<4>().0.chunks_exact_mut(w).take(rows).enumerate() {
            // The mirror's row `row` is the picture's `h - 1 - row`, which is as far under the line as this is over it.
            let y = (2 * line).saturating_sub(h).saturating_add(row.min(most - 1));
            to.copy_from_slice(&from[y.min(line - 1) * w..][..w]);
        }
    }

    /// The mirror's first `rows` rows, from `x0` to `x1` and a little to either side, smaller and out of focus: which of its own columns that begins
    /// with, how big it is, and how many of the mirror's pixels go to one.
    fn soften(&mut self, rows: usize, (x0, x1): (usize, usize)) -> (usize, usize, usize, usize) {
        let mirror = &self.mirrors[self.low];
        let mw = mirror.w;
        let each = if self.h > 200 { 4 } else if self.h > 90 { 2 } else { 1 };
        let from = (x0 / each).saturating_sub(6).min((mw / each).saturating_sub(2));
        let (w, h) = (((x1 / each + 7).min(mw / each).saturating_sub(from)).max(1), (rows.min(mirror.h) / each).max(1));
        let px = mirror.pixels().as_chunks::<4>().0;
        self.small.clear();
        let mut sums = vec![[0u16; 4]; w * each];
        for rows in px.chunks_exact(mw * each).take(h) {
            sums.fill([0; 4]);
            for row in rows.chunks_exact(mw) {
                for (sum, p) in sums.as_flattened_mut().iter_mut().zip(row.get(from * each..).unwrap_or(&[]).as_flattened()) {
                    *sum += u16::from(*p);
                }
            }
            self.small.extend(sums.chunks_exact(each).take(w).map(|four| -> [u8; 4] { std::array::from_fn(|i| (four.iter().map(|p| p[i]).sum::<u16>() / (each * each) as u16) as u8) }));
        }
        let h = h.min(self.small.len() / w);
        // More up and down than along, as it is in anything that shines and isn't a mirror.
        let (rx, ry) = if each == 4 { (2, 4) } else { (1, 1) };
        self.soft.clear();
        for row in self.small.chunks_exact(w) {
            let mut sum = [0u32; 4];
            let mut many = 0;
            row.iter().take(rx).for_each(|q| { (0..4).for_each(|i| sum[i] += u32::from(q[i])); many += 1 });
            for x in 0..w {
                if let Some(q) = row.get(x + rx) {
                    (0..4).for_each(|i| sum[i] += u32::from(q[i]));
                    many += 1;
                }
                if let Some(q) = x.checked_sub(rx + 1).and_then(|x| row.get(x)) {
                    (0..4).for_each(|i| sum[i] -= u32::from(q[i]));
                    many -= 1;
                }
                self.soft.push(sum.map(|v| (v / many) as u8));
            }
        }
        std::mem::swap(&mut self.small, &mut self.soft);
        self.soft.clear();
        let mut sums = vec![[0u16; 4]; w];
        for y in 0..h {
            let (a, b) = (y.saturating_sub(ry), (y + ry).min(h - 1));
            sums.fill([0; 4]);
            for row in self.small[a * w..(b + 1) * w].chunks_exact(w) {
                for (sum, q) in sums.as_flattened_mut().iter_mut().zip(row.as_flattened()) {
                    *sum += u16::from(*q);
                }
            }
            let share = 65536 / (b - a + 1) as u32;
            self.soft.extend(sums.iter().map(|sum| sum.map(|v| ((u32::from(v) * share + 32768) >> 16) as u8)));
        }
        (from, w, h, each)
    }

    /// The floor, laid in `s` from the row `from` down, and from `x0` to `x1` along (pixels): what's in it, less of it the further down it is, and
    /// the water on it.
    fn lay(&mut self, s: &mut Stage, cam: &Cam, wet: &Wet, from: usize, (x0, x1): (usize, usize)) {
        let (w, h, k, middle) = (s.w, s.h, s.k, s.middle());
        let (x0, x1) = (x0 / STEP * STEP, x1.min(w));
        // What the camera takes as right, down and ahead, in the room.
        let (eye, at) = (cam.eye(middle), cam.at);
        let axis = |i: usize| {
            let mut p = at;
            p[i] += 1.0;
            eye.sees(p)
        };
        let axes = [axis(0), axis(1), axis(2)];
        let ray = |x: f32, y: f32| axes.map(|e| dot(e, [(x - middle.0) / ZOOM, (y - middle.1) / ZOOM, 1.0]));
        // The first row there's any floor in.
        let Some(first) = (from..h).find(|y| [0.0, s.wide()].iter().any(|x| ray(*x, (*y as f32 + 0.5) / k)[1] > 1e-3)) else { return };
        if x0 >= x1 || w < 4 || h < 4 || (self.w, self.h) != (w, h) {
            return;
        }
        let (left, sw, sh, each) = self.soften(h - first + (12.0 * k) as usize, (x0, x1));
        // That many are a power of two; and where the first of its pixels has its middle.
        let (down, half, left) = (each.trailing_zeros(), 32768 - (32768 >> each.trailing_zeros()), (left as i32) << 16);
        // How the water leans, by how far from a ring's middle.
        let rings: Vec<(&Ring, Vec<f32>)> = wet
            .rings
            .iter()
            .filter(|r| (0.0..RINGS).contains(&r.ago) && r.hard > 0.01)
            .map(|r| {
                let front = r.ago * RUNS + 14.0;
                let less = r.hard * (-r.ago * 1.9).exp() * (1.0 - smooth((r.ago - RINGS + 0.4) / 0.4));
                let of = |i: usize| {
                    let far = i as f32 * FAR;
                    let s = front - far;
                    if s <= 0.0 { 0.0 } else { less * (-s / 150.0).exp() * (1.0 - (-s / 16.0).exp()) * (s * TAU / CREST).cos() * (110.0 / (far + 50.0)).min(1.3) }
                };
                (r, (0..(front / FAR) as usize + 3).map(of).collect())
            })
            .collect();
        let tall = self.mirrors[self.low].h;
        let mirror = self.mirrors[self.low].pixels().as_chunks::<4>().0;
        let soft = &self.soft;
        let cols = (x1 - x0).div_ceil(STEP) + 1;
        let (floor, low, near) = (light(FLOOR), light(PAGE_LOW), PURE);
        // The floor along a row, but for the water.
        let along = |y: usize, out: &mut Vec<There>| {
            out.clear();
            let v = (y as f32 + 0.5) / k;
            out.extend((0..cols).map(|i| {
                let d = ray((x0 + i * STEP) as f32 / k, v);
                if d[1] <= 1e-4 {
                    return There { own: [low[2], low[1], low[0], 255.0], ..There::default() };
                }
                let far = -at[1] / d[1];
                let (x, z) = (at[0] + d[0] * far, at[2] + d[2] * far);
                let below = if d[2] > 1e-4 { (at[1] - d[1] * at[2] / d[2]).max(0.0) } else { 400.0 };
                // Deepest where things stand, going up into the page behind and paler the nearer it is.
                let mut own = if z > 0.0 { to(floor, low, smooth(z / 500.0)) } else { to(floor, near, smooth(-z / 380.0)) };
                for p in &wet.pools {
                    let (dx, dz) = ((x - p.x) / p.r.0, (z - p.z) / p.r.1);
                    let less = 1.0 - dx * dx - dz * dz;
                    if less > 0.0 {
                        own = to(own, light(p.c), less * less * p.much);
                    }
                }
                There { x, z, below, much: lerp(0.80 - 0.34 * smooth(below / 300.0), 0.80 - 0.62 * smooth((below + 8.0) / 116.0), cam.thin), soft: smooth((below - 12.0) / 260.0) * 0.8, own: [own[2], own[1], own[0], 255.0] }
            }));
        };
        const ROWS: usize = 4;
        let (mut over, mut under) = (Vec::with_capacity(cols), Vec::with_capacity(cols));
        along(first, &mut under);
        // How far the water bends what's in it, in pixels; and how it leans, for the light on it.
        let mut bends = vec![[0.0f32; 3]; cols];
        let (most_u, most_v) = (((w as i32 - 1) << 16) - 1, ((tall as i32 - 1) << 16) - 1);
        let (most_su, most_sv) = (((sw as i32 - 1).max(1) << 16) - 1, ((sh as i32 - 1).max(1) << 16) - 1);
        let mut line = under.clone();
        let mut cols_now: Vec<Col> = Vec::with_capacity(cols);
        for y in first..h {
            let part = (y - first) % ROWS;
            if part == 0 {
                std::mem::swap(&mut over, &mut under);
                along(y + ROWS, &mut under);
            }
            for (out, (a, b)) in line.iter_mut().zip(over.iter().zip(&under)) {
                *out = a.towards(b, part as f32 / ROWS as f32);
            }
            if !rings.is_empty() {
                for (there, bend) in line.iter_mut().zip(&mut bends) {
                    // Which way it leans is the same from one row to the next, near enough.
                    if part % 2 == 1 {
                        there.wet(bend[2]);
                        continue;
                    }
                    let (mut gx, mut gz) = (0.0f32, 0.0f32);
                    for (r, table) in &rings {
                        let (dx, dz) = (there.x - r.x, there.z - r.z);
                        let far = (dx * dx + dz * dz).sqrt().max(1.0);
                        let at = far * (1.0 / FAR);
                        if let Some([a, b]) = table.get(at as usize..at as usize + 2) {
                            let g = (a + (b - a) * (at - at as usize as f32)) / far;
                            gx += g * dx;
                            gz += g * dz;
                        }
                    }
                    let lean = gx * 0.35 + gz;
                    let deep = (2.0 + there.below.min(300.0) * 0.11) * k;
                    *bend = [gx * deep, gz * deep, lean];
                    there.wet(lean);
                }
            }
            let up = (h - 1 - y) as f32;
            // Where each of those places along the row is in the mirror, and what's there when it's out of focus.
            cols_now.clear();
            cols_now.extend(line.iter().zip(&bends).enumerate().map(|(i, (there, bend))| {
                // Where the water's as good as still, what's in it is pixel for pixel.
                let still = bend[0].abs() + bend[1].abs() < 0.10;
                let (u, v) = (((x0 + i * STEP) as f32 + if still { 0.0 } else { bend[0] }) * 65536.0, (up + if still { 0.0 } else { bend[1] }) * 65536.0);
                let part = |k: f32| (k.clamp(0.0, 0.999) * 32767.0) as i16;
                // SAFETY: SSE2 is every x86-64's, and the load's of four floats that are there.
                let own = unsafe { let own = _mm_cvtps_epi32(_mm_mul_ps(_mm_loadu_ps(there.own.as_ptr()), _mm_set1_ps(128.0))); _mm_packs_epi32(own, own) };
                Col { still, u: u as i32, v: v as i32, much: part(there.much), soft: part(there.soft), own }
            }));
            let faint = |u: i32, v: i32| four(soft, sw, ((u >> down) - half - left).clamp(0, most_su), ((v >> down) - half).clamp(0, most_sv));
            let row = &mut s.pixels_mut().as_chunks_mut::<4>().0[y * w + x0..y * w + x1];
            let mut last = cols_now.first().map_or(faint(0, 0), |c| faint(c.u, c.v));
            for (i, (part, two)) in row.chunks_mut(STEP).zip(cols_now.windows(2)).enumerate() {
                let (a, b) = (&two[0], &two[1]);
                let (mut u, mut v) = (a.u, a.v);
                let (du, dv) = ((b.u - u) / STEP as i32, (b.v - v) / STEP as i32);
                let still = if a.still && b.still { mirror.get((h - 1 - y) * w + x0 + i * STEP..).unwrap_or(&[]) } else { &[] };
                // SAFETY: SSE2 is every x86-64's, and each load and store is of as many bytes as are there.
                unsafe {
                    let zero = _mm_setzero_si128();
                    // What's out of focus is as good halfway between two.
                    let soft = [last, faint(u + du * 4, v + dv * 4), faint(b.u, b.v)];
                    last = soft[2];
                    // All of it's in 128ths from here on, two pixels at a time. `k` of what's between two, that being in 32768ths:
                    let part_of = |between: __m128i, k: __m128i| { let v = _mm_mulhi_epi16(between, k); _mm_add_epi16(v, v) };
                    let share = |a: i16, b: i16| { let step = (b - a) >> 2; (_mm_set1_epi16(a + (step >> 1)), _mm_set1_epi16(step)) };
                    let ((mut much, much_step), (mut dim, dim_step)) = (share(a.much, b.much), share(a.soft, b.soft));
                    let each = _mm_srai_epi16::<3>(_mm_sub_epi16(b.own, a.own));
                    let mut mine = _mm_add_epi16(a.own, _mm_unpacklo_epi64(zero, each));
                    let mine_step = _mm_add_epi16(each, each);
                    for (n, two) in part.chunks_mut(2).enumerate() {
                        // These two are none and one quarter of the way from one of the soft ones to the next, or two and three.
                        let (from, to) = (soft[n / 2], soft[n / 2 + 1]);
                        let step = _mm_slli_epi16::<5>(_mm_sub_epi16(to, from));
                        let from = _mm_slli_epi16::<7>(_mm_unpacklo_epi64(from, from));
                        let ahead = _mm_unpacklo_epi64(zero, step);
                        let ahead = if n % 2 == 0 { ahead } else { let step = _mm_unpacklo_epi64(step, step); _mm_add_epi16(ahead, _mm_add_epi16(step, step)) };
                        let faint = _mm_add_epi16(from, ahead);
                        let hard = match still.get(n * 2..n * 2 + 2) {
                            Some(two) => _mm_unpacklo_epi8(_mm_loadl_epi64(two.as_ptr().cast()), zero),
                            None => _mm_unpacklo_epi64(four(mirror, w, u.clamp(0, most_u), v.clamp(0, most_v)), four(mirror, w, (u + du).clamp(0, most_u), (v + dv).clamp(0, most_v))),
                        };
                        let hard = _mm_slli_epi16::<7>(hard);
                        let seen = _mm_add_epi16(hard, part_of(_mm_sub_epi16(faint, hard), dim));
                        let c = _mm_add_epi16(mine, part_of(_mm_sub_epi16(seen, mine), much));
                        let c = _mm_srai_epi16::<7>(_mm_add_epi16(c, _mm_set1_epi16(64)));
                        let c = _mm_or_si128(_mm_packus_epi16(c, c), _mm_set1_epi32(0xff00_0000u32 as i32));
                        match two {
                            [p, q] => {
                                *p = _mm_cvtsi128_si32(c).to_le_bytes();
                                *q = _mm_cvtsi128_si32(_mm_srli_si128::<4>(c)).to_le_bytes();
                            }
                            _ => two.iter_mut().for_each(|p| *p = _mm_cvtsi128_si32(c).to_le_bytes()),
                        }
                        (mine, much, dim) = (_mm_add_epi16(mine, mine_step), _mm_add_epi16(much, much_step), _mm_add_epi16(dim, dim_step));
                        (u, v) = (u + du * 2, v + dv * 2);
                    }
                }
            }
        }
    }
}

// --- The name --------------------------------------------------------------------------------------------------------------------------------

/// The name, in letters with no corners: a capital 1 tall, from 0 down to 1, and the "p"'s leg down to `LEG`, which is what it all stands on.
const LEG: f32 = 1.36;
const NAME_WIDE: f32 = 2.26;
const P_SHAPE: &str = "M.09 .22H.42A.40 .40 0 0 1 .42 1.02H.34A.03 .03 0 0 0 .31 1.05V1.27A.09 .09 0 0 1 .22 1.36H.09A.09 .09 0 0 1 0 1.27V.31A.09 .09 0 0 1 .09 .22Z";
const DROP_SHAPE: &str = "M.455 .375C.50 .48 .59 .56 .59 .67A.135 .135 0 0 1 .32 .67C.32 .56 .41 .48 .455 .375Z";
const H_SHAPE: &str = "M.99 0H1.11A.09 .09 0 0 1 1.20 .09V.31A.04 .04 0 0 0 1.24 .35H1.35A.04 .04 0 0 0 1.39 .31V.09A.09 .09 0 0 1 1.48 0H1.60A.09 .09 0 0 1 1.69 .09V.91A.09 .09 0 0 1 1.60 1H1.48A.09 .09 0 0 1 1.39 .91V.68A.04 .04 0 0 0 1.35 .64H1.24A.04 .04 0 0 0 1.20 .68V.91A.09 .09 0 0 1 1.11 1H.99A.09 .09 0 0 1 .90 .91V.09A.09 .09 0 0 1 .99 0Z";
const ONE_SHAPE: &str = "M2.02 0H2.17A.09 .09 0 0 1 2.26 .09V.91A.09 .09 0 0 1 2.17 1H2.05A.09 .09 0 0 1 1.96 .91V.43A.04 .04 0 0 0 1.92 .39H1.85A.09 .09 0 0 1 1.76 .30V.26A.09 .09 0 0 1 1.785 .20L1.96 .03A.10 .10 0 0 1 2.02 0Z";
/// What the "H" and the "1" stand on, being as tall as the leg.
const PLINTH_SHAPE: &str = "M1.00 1.0H2.16A.10 .10 0 0 1 2.26 1.10V1.26A.10 .10 0 0 1 2.16 1.36H1.00A.10 .10 0 0 1 .90 1.26V1.10A.10 .10 0 0 1 1.00 1.0Z";
/// How deep it all is, in capitals.
const THICK: f32 = 0.36;
/// The middle of each, from the name's own middle.
const MIDDLES: [f32; 4] = [0.35 - NAME_WIDE / 2.0, 1.30 - NAME_WIDE / 2.0, 2.05 - NAME_WIDE / 2.0, 1.58 - NAME_WIDE / 2.0];

/// The name's four parts, p, H, 1 and what the last two stand on; and BETA's seal.
struct Name {
    parts: [Solid; 4],
    seal: Solid,
}

impl Name {
    /// The first four of these are its parts, in their order, and the last its seal: painted for a capital `fine` pixels tall; `fills`, if it's
    /// ever to be less than full.
    fn part(i: usize, fine: f32, fills: bool) -> Solid {
        let of = |path: Path, gel: Gel| {
            let path = path.moved(&Map::shift(-NAME_WIDE / 2.0, -LEG));
            if fills { Solid::vessel(path, 0.085, fine, gel, 0.2) } else { Solid::new(path, 0.085, fine, gel) }
        };
        match i {
            0 => {
                let mut p = Path::svg(P_SHAPE);
                p.runs.extend(Path::svg(DROP_SHAPE).runs.into_iter().map(|r| r.into_iter().rev().collect()));
                of(p, SKY)
            }
            1 => of(Path::svg(H_SHAPE), LIME),
            2 => of(Path::svg(ONE_SHAPE), PINK),
            3 => of(Path::svg(PLINTH_SHAPE), TANGERINE),
            _ => Solid::new(Path::star((0.0, 0.0), 1.0, 0.84, 12, -PI / 2.0), 0.13, fine * 0.30, SUNNY),
        }
    }

    fn new(fine: f32, fills: bool) -> Name {
        Name { parts: std::array::from_fn(|i| Name::part(i, fine, fills)), seal: Name::part(4, fine, fills) }
    }

    /// It, `size` a capital, its foot at `at`: each part `up` over where it stands at a moment, if it's there at all.
    fn stand(&self, s: &mut Stage, eye: &Eye, (at, size): (V3, f32), t: f32, shine: f32, up: &dyn Fn(usize, f32) -> Option<f32>) {
        let stood = |i: usize, t: f32| ([at[0], at[1] - up(i, t).unwrap_or(0.0), at[2]], [0.0; 3], size);
        for i in [3, 2, 1, 0] {
            if let Some(h) = up(i, t) {
                self.parts[i].come(s, eye, (t, h), THICK, Shine { sweep: shine, ..DULL }, |t| stood(i, t));
            }
        }
    }

    /// BETA, stuck on the shoulder of the "1", `k` of the way to being there. It isn't in the floor. It may not hold: `slips` is how long since it
    /// let go, and it goes on down, for there's no floor where it is.
    fn beta(&self, s: &mut Stage, eye: &Eye, at: V3, size: f32, k: f32, slips: f32) {
        if k <= 0.0 || slips > 1.2 {
            return;
        }
        let slips = slips.max(0.0);
        let near = lerp(3.4, 1.0, k.min(1.0));
        // Where the name's too small for its words to be read, it's a star, and out of the "1"'s way.
        let little = size < 60.0;
        let (r, across, up) = if little { (0.17, 1.27, 1.46) } else { (0.222, 1.13, 1.26) };
        let r = size * r * near;
        let place: V3 = [at[0] + size * across, at[1] - size * up + 1500.0 * (slips - 0.24).max(0.0).powi(2), at[2] - size * (0.10 + (near - 1.0) * 0.3)];
        // It swings by one point first.
        let turn = [0.0, 0.0, -0.21 - (near - 1.0) * 0.25 + 1.3 * smooth(slips / 0.26) + 3.0 * (slips - 0.24).max(0.0)];
        self.seal.stand(s, eye, (place, turn, r), 0.26, DULL);
        if !s.small() && !little {
            let card = eye.card([place[0], place[1], place[2] - 0.5], turn, r);
            let w = set(t::WET_BETA.t(), 0.03);
            let cap = (1.32 / w.wide.max(0.1)).min(0.42);
            s.fill(&w.path().moved(&put(-w.wide * cap / 2.0, -cap / 2.0, cap, 0.0)), &card, SLATE);
        }
    }

    /// MUSIC FIRST, on what they stand on.
    fn motto(&self, s: &mut Stage, eye: &Eye, at: V3, size: f32) {
        if s.small() {
            return;
        }
        let card = eye.card([at[0], at[1], at[2] - 0.4], [0.0; 3], size);
        let (w, cap) = fitted(t::MOTTO.t(), (0.115, 0.05), 1.14, 0.06);
        let place = |dy: f32| put(MIDDLES[3] - w.wide * cap / 2.0, -0.18 - cap / 2.0 + dy, cap, 0.0);
        s.fill(&w.path().moved(&place(-0.008)), &card, TANGERINE.deep);
        s.fill(&w.path().moved(&place(0.0)), &card, WHITE);
    }
}

impl Name {
    /// What the "H" and the "1" stand on, being a player's: back, play and on.
    fn keys(&self, s: &mut Stage, eye: &Eye, at: V3, size: f32) {
        if s.small() {
            return;
        }
        let card = eye.card([at[0], at[1], at[2] - 0.4], [0.0; 3], size);
        let arrow = |x: f32, r: f32| Path::of(vec![(x, -r), (x + r * 1.6, 0.0), (x, r)]);
        let on = arrow(-0.105, 0.062).and(arrow(-0.015, 0.062)).and(Path::rect(0.085, -0.062, 0.028, 0.124));
        let back = Path { runs: on.moved(&Map::scale(-1.0, 1.0)).runs.into_iter().map(|r| r.into_iter().rev().collect()).collect() };
        for (x, path) in [(-0.40, &back), (-0.06, &arrow(0.0, 0.088)), (0.40, &on)] {
            for (dy, c) in [(-0.009, self.parts[3].gel.deep), (0.0, WHITE)] {
                s.fill(&path.moved(&Map::shift(MIDDLES[3] + x, -0.18 + dy)), &card, c);
            }
        }
    }
}

/// How the four parts of the name come and go: when each lands, and when it's off again.
#[derive(Clone, Copy)]
struct Times {
    lands: [f32; 4],
    leaves: f32,
}

/// Before anything: it's there already.
const THERE: f32 = -99.0;

/// How far up things come from, and go to: out of the picture.
const HIGH: f32 = 340.0;
const FALL: f32 = 6.0 / 30.0;

impl Times {
    /// How far over its place a part is, if it's there.
    fn up(&self, i: usize, t: f32) -> Option<f32> {
        if t >= self.leaves {
            let k = (t - self.leaves) / FALL;
            return (k < 1.0).then_some(HIGH * k * k + 0.6);
        }
        drops(t, self.lands[i])
    }

    /// What they do to the floor, `now` by its clock.
    fn wet(&self, wet: &mut Wet, now: f32, size: f32, z: f32) {
        for (i, land) in self.lands.iter().enumerate() {
            if i == 0 || i == 3 {
                wet.rings.push(Ring { x: MIDDLES[i] * size, z: z + 24.0, ago: now - land, hard: 1.05 });
            }
            let there = smooth(span(now, *land, 0.16)) * (1.0 - smooth(span(now, self.leaves, 0.2)));
            let r = ([170.0, 130.0, 110.0, 200.0][i], [190.0, 210.0, 200.0, 90.0][i]);
            wet.pools.push(Pool { x: MIDDLES[i] * size, z: z - 44.0, r, c: [SKY, LIME, PINK, TANGERINE][i].bright, much: 0.72 * there });
        }
    }
}

/// How far over its place something is that lands at `land`: none before it can be seen, and 0 from then on, dead.
fn drops(t: f32, land: f32) -> Option<f32> {
    let k = (t - land + FALL) / FALL;
    (k > 0.0).then_some(HIGH * (1.0 - k * k).max(0.0))
}

/// Where the light that goes across the name is, `t` seconds after it began to.
fn across(t: f32) -> f32 {
    -1.7 + 3.4 * smooth(span(t, 0.0, 0.62))
}

/// How big the name is, a capital.
fn size(small: bool) -> f32 {
    if small { 196.0 } else { 178.0 }
}

/// Where the floor begins in the picture with the name standing on it: on a screen, low enough for BETA, over the "1", to be in title safe.
fn name_line(small: bool) -> f32 {
    if small { 300.0 } else { 322.0 }
}

// --- The house -------------------------------------------------------------------------------------------------------------------------------

/// What it keeps, apart from the floor: made as it's first wanted.
#[derive(Default)]
struct Props {
    name: Option<Name>,
    /// Those of its parts there are, till they're all there.
    parts: Vec<Solid>,
    beads: Vec<Sheet>,
    glass: Option<(usize, Glass)>,
    sleeves: Vec<(usize, Vec<[u8; 4]>)>,
    /// The figures, 0 to 9, and a percent sign, and how wide each is; of which gel.
    figures: Vec<(Solid, f32)>,
    tube: Option<Solid>,
    hand: Option<Solid>,
    /// Who the song's by, and which play that was.
    artist: Option<(u32, String)>,
    /// The song's lines, as they stand at its beginning, and at its end; and the last thing said. Each with what it says, to know it by.
    pills: Option<(String, Vec<Pill>)>,
    /// Those as they stand, in the picture and in its floor.
    stood: [Option<Kept>; 2],
    notes: Option<(String, Vec<Line>)>,
    /// What's under the stars, and one of them.
    stars: Option<[Solid; 2]>,
    bubble: Option<(String, Bubble)>,
    /// The name again, for the corner.
    little: Option<Name>,
    /// Pause, and play.
    keys: Option<[Solid; 2]>,
    shot: Shot,
}

pub(in super::super) struct WetFloor {
    floor: Option<Floor>,
    props: Props,
    /// The kicks lately: when each was, by the channel's clock, and which.
    kicks: Vec<(f64, u32)>,
    /// What's come down on a video's floor, or is about to: when, by the same clock, and where. And all the rings there are now.
    landed: Vec<(f64, Ring)>,
    rings: Vec<Ring>,
    /// When an ident was last drawn that's still to go on, by the same clock.
    laid: Option<f64>,
    /// How loud it's been, lately, and how hard the kick was, for the mark that's behind the floor: newest last.
    loud: Vec<(f64, f32, f32)>,
}

pub(in super::super) fn new() -> WetFloor {
    WetFloor { floor: None, props: Props::default(), kicks: Vec::new(), landed: Vec::new(), rings: Vec::new(), laid: None, loud: Vec::new() }
}

/// The page, down to `low` in the middle: the picture's first `rows` rows of it, white at the top. It leans as the camera does, `lean` down for
/// each one along.
fn page(s: &mut Stage, low: f32, rows: f32, lean: f32) {
    let (w, k, middle) = (s.w, s.k, s.middle().0);
    let rows = ((rows * k).ceil().max(0.0) as usize).min(s.h);
    let from = light(PAGE_LOW);
    for (y, row) in s.pixels_mut().as_chunks_mut::<4>().0.chunks_exact_mut(w).take(rows).enumerate() {
        let v = (y as f32 + 0.5) / k;
        let each = if lean.abs() < 1e-3 { w } else { 16 };
        for (n, part) in row.chunks_mut(each).enumerate() {
            let low = if each == w { low } else { low + lean * ((n * each + each / 2) as f32 / k - middle) };
            let c = to(PURE, from, (1.0 - (low - v) / 215.0).clamp(0.0, 1.0));
            // Less than a step of it or two, by the pixel, so that its steps don't show.
            let four: [[u8; 4]; 4] = std::array::from_fn(|x| {
                let d = [[0.0, 0.5, 0.125, 0.625], [0.75, 0.25, 0.875, 0.375], [0.19, 0.69, 0.06, 0.56], [0.94, 0.44, 0.81, 0.31]][y & 3][x];
                [(c[2] + d) as u8, (c[1] + d) as u8, (c[0] + d) as u8, 255]
            });
            let (parts, rest) = part.as_chunks_mut::<4>();
            parts.fill(four);
            for (p, c) in rest.iter_mut().zip(four) {
                *p = c;
            }
        }
    }
}

/// The page and the floor, and what stands there: `scene` draws it as it is at the moment it's given, for the camera it's given, over the floor
/// or in it.
fn shoot(floor: &mut Option<Floor>, s: &mut Stage, cam: &Cam, now: f32, wet: &Wet, scene: &mut dyn FnMut(&mut Stage, &Eye, f32, bool)) {
    let middle = s.middle();
    let floor = Floor::of(floor, s);
    let eye = cam.eye(middle);
    // The page comes down to where the floor's gone.
    let low = eye.point([cam.at[0], 0.0, cam.at[2] + 20_000.0]).map_or(300.0, |p| p.0.1);
    let lean = -cam.roll.tan();
    let more = 24.0 + lean.abs() * s.wide() / 2.0;
    // As much of what's in it as there's floor for it to be seen in.
    let mirror = floor.mirror(((TALL - low + lean.abs() * s.wide() / 2.0 + 13.0) * s.k).max(0.0) as usize);
    page(mirror, TALL - low, TALL - low + more, -lean);
    scene(mirror, &cam.under(middle), now + EARLY, true);
    page(s, low, low + more, lean);
    let wide = s.w;
    floor.lay(s, cam, wet, 0, (0, wide));
    scene(s, &eye, now, false);
}

/// What's in the ball: something of a client's.
const THINGS: [&str; 5] = [
    // A tooth.
    "M-.34 -.42C-.20 -.52 -.10 -.40 0 -.40C.10 -.40 .20 -.52 .34 -.42C.52 -.28 .44 0 .36 .16C.30 .32 .32 .54 .20 .54C.10 .54 .12 .20 0 .20C-.12 .20 -.10 .54 -.20 .54C-.32 .54 -.30 .32 -.36 .16C-.44 0 -.52 -.28 -.34 -.42Z",
    // A conservatory.
    "M-.56 -.08L-.30 -.46H.30L.56 -.08V.42H.30V.02H.22V.42H-.04V.02H-.12V.42H-.34V.02H-.42V.42H-.56Z",
    // A stapler.
    "M-.64 .34L-.58 .27H-.44L-.38 .34H.36V.08C.36 .02 .40 -.02 .46 -.02H.58C.64 -.02 .68 .02 .68 .08V.44C.68 .47 .66 .49 .63 .49H-.64ZM.32 .05L-.55 -.24V-.35L.32 -.06ZM.36 -.12L-.62 -.44C-.66 -.56 -.58 -.64 -.46 -.61L.54 -.32C.66 -.28 .70 -.20 .68 -.09H.40Z",
    // A palm.
    "M-.08 .50C-.02 .30 0 .10 -.04 -.12C-.18 -.10 -.30 0 -.36 .14C-.42 -.06 -.34 -.20 -.18 -.24C-.30 -.30 -.44 -.28 -.54 -.18C-.50 -.38 -.28 -.44 -.10 -.32C-.12 -.42 -.20 -.50 -.30 -.52C-.12 -.60 .04 -.50 .04 -.34C.14 -.48 .34 -.50 .46 -.36C.32 -.38 .22 -.34 .14 -.26C.30 -.26 .42 -.14 .42 .04C.32 -.10 .20 -.14 .08 -.14C.14 .10 .12 .32 .08 .50Z",
    // A drop.
    "M0 -.52C.10 -.24 .36 -.02 .36 .22A.36 .36 0 0 1 -.36 .22C-.36 -.02 -.10 -.24 0 -.52Z",
];

/// How a ball of clear gel's seen, by where on it: what it does to what's seen through it, and where that's from. Worked out once for each color,
/// `BALL` places each way.
struct Glass {
    all: Vec<[[f32; 4]; 2]>,
    band: Light,
}

const BALL: usize = 128;

impl Glass {
    fn new(gel: &Gel) -> Glass {
        let (deep, base, bright) = (light(gel.deep), light(gel.base), light(gel.bright));
        let of = |i: usize| {
            let at = |v: usize| v as f32 / (BALL - 1) as f32 * 2.0 - 1.0;
            let (dx, dy) = (at(i % BALL), at(i / BALL));
            let far = (dx * dx + dy * dy).min(1.0);
            let z = (1.0 - far).sqrt();
            // Through its middle it's all seen small and upside down; nearer its edge, what's off to the side.
            let bent = 0.40 + 0.40 * far * far;
            // The gel it's come through: the more of it the nearer the edge.
            let thick = 0.12 + 0.84 * smooth(1.06 - z * 1.22);
            let through = Tint { keep: std::array::from_fn(|i| 1.0 - thick + thick * base[i] / 255.0), add: [0.0; 3] };
            let t = through
                .mixed(deep, sharp(far, 0.76, 0.99) * (0.80 - 0.60 * smooth(dy * 1.4)))
                // The light it gathers comes out low on it, and the floor's in its foot.
                .lit(bright, sharp(dy + dx * 0.15, 0.10, 0.95) * (0.10 + 0.90 * far) * 0.95)
                .mixed(PURE, sharp(far, 0.90, 0.99) * sharp(dy, 0.15, 0.8) * 0.75);
            [[t.keep[2], t.keep[1], t.keep[0], 0.5 - dx * bent * 1.15], [t.add[2], t.add[1], t.add[0], 0.5 - dy * bent * 1.3]]
        };
        Glass { all: (0..BALL * BALL).map(of).collect(), band: base }
    }
}

/// A ball of clear gel, `r` from its middle to its edge, and what's in it, which stays the right way up. The picture `shot` is seen through it, all
/// of it, upside down.
fn ball(s: &mut Stage, shot: &Shot, eye: &Eye, (at, r): (V3, f32), (glass, gel): (&Glass, &Gel), roll: f32, thing: usize) {
    let Some((c, k)) = eye.point(at) else { return };
    let r = r * k;
    if r < 0.5 || c.0 + r < 0.0 || c.0 - r > s.wide() || c.1 - r > TALL || c.1 + r < 0.0 {
        return;
    }
    let (w, h, px) = if shot.sizes[1].1 > 4 && r * s.k > 60.0 { &shot.sizes[1] } else { &shot.sizes[0] };
    let (w, h) = (*w, *h);
    if w < 2 || h < 2 {
        return;
    }
    let (sin, cos) = roll.sin_cos();
    let (most_u, most_v) = ((w as f32 - 1.01) * 65536.0, (h as f32 - 1.01) * 65536.0);
    // What the glass does at a place: what's kept of what's seen through it, and what's added; and where that is in the picture.
    let there = |dx: f32, dy: f32| -> [__m128; 2] {
        let at = |v: f32| ((v * 0.5 + 0.5) * (BALL - 1) as f32).clamp(0.0, (BALL - 2) as f32 + 0.99);
        let (x, y) = (at(dx), at(dy));
        let (ix, iy) = (x as usize, y as usize);
        let i = iy * BALL + ix;
        // SAFETY: SSE2 is every x86-64's, and each load's of four floats that are there.
        unsafe {
            let (Some(top), Some(low)) = (glass.all.get(i..i + 2), glass.all.get(i + BALL..i + BALL + 2)) else { return [_mm_setzero_ps(); 2] };
            let (fx, fy) = (_mm_set1_ps(x - ix as f32), _mm_set1_ps(y - iy as f32));
            let load = |p: &[[f32; 4]; 2], j: usize| _mm_loadu_ps(p[j].as_ptr());
            let lerp = |a: __m128, b: __m128, k: __m128| _mm_add_ps(a, _mm_mul_ps(_mm_sub_ps(b, a), k));
            [0, 1].map(|j| lerp(lerp(load(&top[0], j), load(&top[1], j), fx), lerp(load(&low[0], j), load(&low[1], j), fx), fy))
        }
    };
    // The color it comes to, with `band` of that gel in it too.
    // SAFETY: SSE2 is every x86-64's.
    let gel_ps = unsafe { _mm_set_ps(255.0, glass.band[0], glass.band[1], glass.band[2]) };
    let of = |[keep, add]: [__m128; 2], band: f32| -> [u8; 4] {
        // SAFETY: SSE2 is every x86-64's.
        unsafe {
            let last = |c: __m128| _mm_cvtss_f32(_mm_shuffle_ps::<0xff>(c, c));
            let (u, v) = (last(keep), last(add));
            let seen = four(px, w, (u * w as f32 * 65536.0).clamp(0.0, most_u) as i32, (v * h as f32 * 65536.0).clamp(0.0, most_v) as i32);
            // Past the picture's edges there's the page.
            let inside = ((0.5 - (u - 0.5).abs()) * 50.0).clamp(0.0, 1.0) * ((0.5 - (v - 0.5).abs()) * 34.0).clamp(0.0, 1.0);
            let seen = _mm_cvtepi32_ps(_mm_unpacklo_epi16(seen, _mm_setzero_si128()));
            let white = _mm_set1_ps(255.0);
            let c = _mm_add_ps(white, _mm_mul_ps(_mm_sub_ps(seen, white), _mm_set1_ps(inside)));
            let c = _mm_add_ps(c, _mm_mul_ps(_mm_sub_ps(gel_ps, c), _mm_set1_ps(band)));
            let c = _mm_cvtps_epi32(_mm_add_ps(_mm_mul_ps(c, keep), add));
            let c = _mm_packs_epi32(c, c);
            let mut out = _mm_cvtsi128_si32(_mm_packus_epi16(c, c)).to_le_bytes();
            out[3] = 255;
            out
        }
    };
    // A band of thicker gel wound round it, which is how it's seen to roll.
    let band = |dx: f32, dy: f32| {
        let (a, b) = (dx * cos + dy * sin, dy * cos - dx * sin);
        let far = (dx * dx + dy * dy).min(1.0);
        sharp(wave(b * 3.1 + wave(a * 2.6) * 0.8 + (1.0 - far).sqrt() * 0.9), 0.35, 1.0) * 0.34 * (1.0 - far * 0.4)
    };
    // Its middle, straight in; and its edge after, as smooth as any.
    let (wide, tall, k) = (s.w, s.h, s.k);
    let (cx, cy, pr) = (c.0 * k, c.1 * k, r * k);
    let over = 1.0 / pr;
    let safe = (pr - 1.5).max(0.0);
    let rows = ((cy - safe).max(0.0) as usize, ((cy + safe).max(0.0) as usize).min(tall));
    for y in rows.0..rows.1 {
        let dy = y as f32 + 0.5 - cy;
        let half = (safe * safe - dy * dy).max(0.0).sqrt();
        let (x0, x1) = (((cx - half - 0.5).ceil().max(0.0)) as usize, ((cx + half - 0.5).ceil().max(0.0) as usize).min(wide));
        if x0 >= x1 {
            continue;
        }
        let dy = dy * over;
        let row = &mut s.pixels_mut().as_chunks_mut::<4>().0[y * wide + x0..y * wide + x1];
        let at = |i: usize| ((x0 + i) as f32 + 0.5 - cx) * over;
        // What the glass does is looked up at every fourth pixel, and goes straight on in between.
        let (mut here, mut wound) = (there(at(0), dy), band(at(0), dy));
        for (n, part) in row.chunks_mut(4).enumerate() {
            let (next, then) = (there(at(n * 4 + 4), dy), band(at(n * 4 + 4), dy));
            // SAFETY: SSE2 is every x86-64's.
            let step = unsafe { [0, 1].map(|j| _mm_mul_ps(_mm_sub_ps(next[j], here[j]), _mm_set1_ps(0.25))) };
            for (i, p) in part.iter_mut().enumerate() {
                *p = of(here, wound + (then - wound) * i as f32 * 0.25);
                // SAFETY: the same.
                here = unsafe { [0, 1].map(|j| _mm_add_ps(here[j], step[j])) };
            }
            (here, wound) = (next, then);
        }
    }
    let mut ring = Path::circle(c, r);
    ring.runs.extend(Path::circle(c, (safe - 0.7) / k).runs.into_iter().map(|mut r| {
        r.reverse();
        r
    }));
    s.each(&ring, &Map::ID, How::Over, |x, y| {
        let [b, g, r, _] = of(there((x - c.0) / r, (y - c.1) / r), 0.0);
        ([r, g, b], 1.0)
    });
    if let Some(d) = THINGS.get(thing % THINGS.len()) {
        let p = Path::svg(d);
        let size = r * 0.50;
        s.fill(&p, &put(c.0, c.1 + r * 0.045, size, 0.0), faint(gel.deep, 0.35));
        s.fill(&p, &put(c.0, c.1 + r * 0.02, size, 0.0), Paint::Along((c.0, c.1 - size * 0.5), (c.0, c.1 + size * 0.5), &[(0.0, WHITE), (0.49, mix(gel.bright, WHITE, 0.8)), (0.51, mix(gel.bright, WHITE, 0.35)), (1.0, WHITE)]).much(0.96));
    }
    // The lamp in it: two panes of a window, bent round it; and the same from behind, small.
    let pane = |a0: f32, a1: f32, b0: f32, b1: f32| {
        let at = |a: f32, b: f32| (c.0 + a.sin() * b.cos() * r, c.1 + b.sin() * r);
        let side = |from: P, to: P| (0..=8).map(move |i| i as f32 / 8.0).map(move |k| at(lerp(from.0, to.0, k), lerp(from.1, to.1, k)));
        Path::of(side((a0, b0), (a1, b0)).chain(side((a1, b0), (a1, b1))).chain(side((a1, b1), (a0, b1))).chain(side((a0, b1), (a0, b0))).collect())
    };
    let top = c.1 - r;
    for (a0, a1) in [(-0.86, -0.20), (-0.13, 0.42)] {
        s.fill(&pane(a0, a1, -1.12, -0.46), &Map::ID, Paint::Along((c.0, top), (c.0, c.1 - r * 0.4), &[(0.0, WHITE), (1.0, mix(gel.bright, WHITE, 0.6))]).much(0.86));
    }
    s.fill(&pane(0.35, 0.72, 0.62, 0.86), &Map::ID, faint(WHITE, 0.55));
}

impl Props {
    /// Makes what ident `n` is to show, before it's seen: one thing a picture, or all that's left of it once it's to be there.
    fn ready(&mut self, n: usize, small: bool, now: f32, air: &Air) {
        let mut free = true;
        let mut due = |by: f32| now >= by || std::mem::take(&mut free);
        match n % 4 {
            0 => {
                let which = Props::ball_of(air);
                if self.glass.as_ref().is_none_or(|g| g.0 != which) && due(-1.58) {
                    self.glass = GELS.get(which).map(|g| (which, Glass::new(g)));
                }
                if self.beads.is_empty() && due(-1.2) {
                    self.beads();
                }
            }
            1 => {
                while self.sleeves.len() < COVERS && due(-1.35) {
                    self.sleeves.push(cover(self.sleeves.len(), small));
                }
            }
            2 => {
                if self.tube.is_none() && due(-1.25) {
                    self.tube = Some(Solid::vessel(Solid::pill(TUBE), 0.42, 84.0, TANGERINE, 0.5));
                }
                let gel = GELS[(air.chance(61) * 3.0) as usize % 3];
                if self.figures.first().is_some_and(|f| f.0.gel != gel) {
                    self.figures.clear();
                }
                while self.figures.len() < 11 && due(-1.1) {
                    self.figure(small, gel);
                }
            }
            _ => {}
        }
        while self.name.is_none() && due(if n % 4 == 3 { -1.5 } else { -0.4 }) {
            self.parts.push(Name::part(self.parts.len(), if small { 40.0 } else { 240.0 }, false));
            if self.parts.len() >= 5 {
                self.name = <[Solid; 5]>::try_from(std::mem::take(&mut self.parts)).ok().map(|[p, h, one, foot, seal]| Name { parts: [p, h, one, foot], seal });
            }
        }
        if n % 4 == 3 && self.hand.is_none() && due(-1.2) {
            self.hand = Some(Solid::new(Path::svg(HAND), 0.055, if small { 30.0 } else { 130.0 }, MILK));
        }
    }

    /// Which gel the ball's of.
    fn ball_of(air: &Air) -> usize {
        (air.chance(22) * 4.0) as usize % 4
    }

    fn beads(&mut self) {
        if self.beads.is_empty() {
            self.beads = GELS
                .iter()
                .map(|g| {
                    const N: usize = 96;
                    Sheet::new(N, N, |x, y| {
                        let at = |v: usize| (v as f32 + 0.5) / N as f32 * 2.04 - 1.02;
                        let (x, y) = (at(x), at(y));
                        (g.bead(x, y), ((1.0 - x.hypot(y)) * N as f32 * 0.5 + 0.5).clamp(0.0, 1.0))
                    })
                })
                .collect();
        }
    }
}

/// A bead's place `t` seconds after it's let go at (`x`, `z`), going `v` a second along: bouncing, less each time.
fn bounced(t: f32, x: f32, z: f32, v: f32, high: f32) -> V3 {
    const G: f32 = 2600.0;
    const KEEP: f32 = 0.80;
    // From `high` up, down; and then each bounce four fifths as long as the one before.
    let first = (2.0 * high / G).sqrt();
    let y = if t < first {
        high - G * t * t / 2.0
    } else {
        let (mut left, mut long) = (t - first, first * 2.0 * KEEP);
        let mut n = 0;
        while left > long && n < 12 {
            left -= long;
            long *= KEEP;
            n += 1;
        }
        (G * left * (long - left) / 2.0).max(0.0)
    };
    [x + v * t, -y, z]
}

impl House for WetFloor {
    fn ident(&self, n: usize) -> Span {
        match n % 4 {
            0 => Span { before: 1.6, after: 2.4, covers: (-0.05, 0.85) },
            1 => Span { before: 1.6, after: 2.4, covers: (-0.62, 0.86) },
            2 => Span { before: 1.6, after: 2.4, covers: (-0.70, 1.42) },
            _ => Span { before: 1.6, after: 2.4, covers: (-0.58, 1.12) },
        }
    }

    fn lay(&mut self, s: &mut Stage, n: usize, now: f32, air: &Air) {
        let ident = self.ident(n);
        if !ident.covered(now) {
            self.kept(s, now, air);
        }
        self.laid = (now < ident.after - 0.15).then_some(air.cue.t);
        self.props.ready(n, s.small(), now, air);
        match n % 4 {
            0 => self.orb(s, now, air),
            1 => self.shelf(s, now, air),
            2 => self.loading(s, now, air),
            _ => self.tags(s, now, air),
        }
    }

    fn treat(&mut self, s: &mut Stage, air: &Air) {
        self.stood(s, air);
    }

    fn credits(&mut self, s: &mut Stage, lines: &Lines, t: f32, left: f32, air: &Air) {
        self.props.artist = Some((air.seed, lines.artist.to_string()));
        if lines.closing {
            self.notes(s, lines, t, left, air);
        } else {
            self.stack(s, lines, t, left, air);
        }
    }

    fn fact(&mut self, s: &mut Stage, text: &str, t: f32, left: f32, air: &Air) {
        self.says(s, text, t, left, air);
    }

    fn bug(&mut self, s: &mut Stage, much: f32, air: &Air) {
        self.corner(s, much, air);
    }

    fn paused(&mut self, s: &mut Stage, text: &str, _: &Air) {
        self.stopped(s, text);
    }

    fn mark(&self) -> Mark {
        Mark { ink: SKY.base, paper: WHITE, cast: &BOLD }
    }
}

// --- A video ---------------------------------------------------------------------------------------------------------------------------------

impl WetFloor {
    /// The rings the kicks have made: where each is goes by which it was.
    fn heard(&mut self, air: &Air) -> Vec<Ring> {
        let (t, n) = (air.cue.t, air.cue.kicks);
        self.kicks.retain(|(at, _)| (0.0..f64::from(RINGS)).contains(&(t - at)));
        if air.cue.kick > 0.55 && self.kicks.last().is_none_or(|(at, was)| *was != n && t - at > 0.12) {
            self.kicks.push((t, n));
            if self.kicks.len() > 4 {
                self.kicks.remove(0);
            }
        }
        self.landed.retain(|(at, _)| (-1.0..f64::from(RINGS)).contains(&(t - at)));
        let landed = self.landed.iter().map(|(at, r)| Ring { ago: (t - at) as f32, ..*r });
        landed.chain(self.kicks.iter().map(|(at, n)| Ring { x: (chance(*n, 71) - 0.5) * 460.0, z: -60.0 - chance(*n, 72) * 60.0, ago: (t - at) as f32, hard: 1.15 })).collect()
    }

    /// A video, stood on the floor: what's under its line is in the floor.
    fn stood(&mut self, s: &mut Stage, air: &Air) {
        let rings = self.heard(air);
        // An ident that's on has a floor of its own, over all of this one's.
        let hidden = self.laid.take().is_some_and(|at| (0.0..0.12).contains(&(air.cue.t - at)));
        let bare = smooth(air.bare);
        let (w, h, k) = (s.w, s.h, s.k);
        let line = ((lerp(LINE, TALL, bare) * k).round() as usize).min(h);
        let up = ((CUT * (1.0 - bare) * k).round() as usize).min(h - line);
        // As black as anything of this house's gets; and the lamp in the glass before it. Each is so much of a color, and so much more.
        let lift = 1.0 - bare;
        let black = [46.0, 36.0, 18.0, 0.0].map(|v: f32| v * lift);
        let wash = |gloss: f32| -> [[i16; 8]; 2] {
            let of = |i: usize| if i % 4 == 3 { (0.0, 255.0) } else { ((1.0 - black[i % 4] / 255.0) * (1.0 - gloss), black[i % 4] * (1.0 - gloss) + 255.0 * gloss) };
            [std::array::from_fn(|i| (of(i).0 * 256.0) as i16), std::array::from_fn(|i| (of(i).1 * 256.0) as u16 as i16)]
        };
        let (plain, shiny) = (wash(0.0), wash(0.07 * lift));
        let px = s.pixels_mut().as_chunks_mut::<4>().0;
        for y in 0..line {
            px.copy_within((y + up) * w..(y + up + 1) * w, y * w);
            let v = (y as f32 + 0.5) / k;
            // The lamp's edge comes down in a curve, from the right to the left.
            let to = if v < 218.0 { ((1.0 - v / 218.0).sqrt() * 1.25 * w as f32) as usize } else { 0 }.min(w);
            let (lit, rest) = px[y * w..][..w].split_at_mut(to);
            for (part, [keep, add]) in [(lit, &shiny), (rest, &plain)] {
                // SAFETY: SSE2 is every x86-64's, and each load and store is of as many bytes as are there.
                unsafe {
                    let (keep, add, zero) = (_mm_loadu_si128(keep.as_ptr().cast()), _mm_loadu_si128(add.as_ptr().cast()), _mm_setzero_si128());
                    let of = |two: __m128i| _mm_srli_epi16::<8>(_mm_add_epi16(_mm_mullo_epi16(two, keep), add));
                    let (fours, last) = part.as_chunks_mut::<4>();
                    for p in fours {
                        let c = _mm_loadu_si128(p.as_ptr().cast());
                        _mm_storeu_si128(p.as_mut_ptr().cast(), _mm_packus_epi16(of(_mm_unpacklo_epi8(c, zero)), of(_mm_unpackhi_epi8(c, zero))));
                    }
                    for p in last {
                        let c = of(_mm_unpacklo_epi8(_mm_cvtsi32_si128(i32::from_le_bytes(*p)), zero));
                        *p = _mm_cvtsi128_si32(_mm_packus_epi16(c, c)).to_le_bytes();
                    }
                }
            }
        }
        // Its top corners show the page.
        let r = 12.0 * lift;
        if r > 0.5 {
            for (x, dx) in [(0.0, r), (s.wide(), -r)] {
                let arc = (0..=8).map(|i| i as f32 / 8.0 * PI / 2.0).map(|a| (x + dx - dx * a.sin(), r - r * a.cos()));
                s.fill(&Path::of(std::iter::once((x, 0.0)).chain(arc).collect()), &Map::ID, WHITE);
            }
        }
        self.rings = rings;
        if line >= h || hidden {
            return;
        }
        let floor = Floor::of(&mut self.floor, s);
        floor.reflect(s, line);
        let cam = Cam::home(line as f32 / k);
        floor.lay(s, &cam, &Wet { rings: self.rings.clone(), pools: Vec::new() }, line, (0, w));
    }

    /// The picture that's on, kept for it to be stood in the room.
    fn kept(&mut self, s: &Stage, now: f32, air: &Air) {
        self.props.shot.take(s, (tall(now, air) * s.k).round() as usize);
    }
}

/// How tall the picture is that's stood in the room, in units. Before a song's first cut it's whatever was on, all of it; after that it's a
/// video, on its line.
fn tall(now: f32, air: &Air) -> f32 {
    if air.still.is_some() && now < 0.0 { TALL } else { LINE }
}

/// The old picture or the next, stood where it is for a video, only from `cut.0` to `cut.1` along.
fn stand_shot(s: &mut Stage, eye: &Eye, shot: &Shot, tall: f32, cut: P) {
    let wide = s.wide();
    let round = if tall > LINE + 1.0 { 0.0 } else { 12.0 };
    shot.paste(s, &eye.card([0.0, 0.0, 0.0], [0.0; 3], 1.0), [-wide / 2.0, -tall, wide, tall], round, cut, 1.0);
}

// --- Orb -------------------------------------------------------------------------------------------------------------------------------------

/// When things land, from the cut: the "p", the "H", the "1", and what those two stand on. The ball sees them off.
const ORB: Times = Times { lands: [0.56, 0.64, 0.69, 0.60], leaves: 99.0 };
/// In the floor they're further ahead than anything else ever is: for a third of a second the name stands there under nothing at all, which is
/// what this is all about.
const ORB_IN: Times = Times { lands: [0.36, 0.44, 0.49, 0.40], leaves: 99.0 };

impl WetFloor {
    /// A great ball of clear gel rolls by, and where it's been there's only the page.
    fn orb(&mut self, s: &mut Stage, now: f32, air: &Air) {
        let small = s.small();
        let which = Props::ball_of(air);
        let Props { name, beads, shot, glass: Some((_, glass)), .. } = &mut self.props else { return };
        // Which way it goes, what it's of, what's in it, and how many beads come after it: from none to a cloudburst.
        let way = if air.chance(21) < 0.5 { 1.0 } else { -1.0 };
        let gel = &GELS[which];
        let thing = (air.chance(23) * 5.0) as usize;
        let many = [0, 1, 9, 70, 240][(air.chance(24) * 5.0) as usize % 5];
        let many = if small { many / 6 } else { many };
        let slips = air.chance(25) < 1.0 / 12.0;
        let tall = tall(now, air);
        // Tall enough to hide the edge of what it takes.
        let r = tall * 0.535;
        // It slows in the middle, to be seen.
        let slow = |k: f32| k + 0.10 * (k * TAU).sin();
        let rolls = |t: f32| {
            let there = span(t, -1.06, 1.02);
            let back = span(t, 1.36, 0.92);
            if back > 0.0 { way * lerp(-640.0, 640.0, slow(back)) } else { way * lerp(620.0, -640.0, slow(there)) }
        };
        let wide = s.wide() / 640.0;
        let size = size(small);
        // From where all of what's in the floor is seen, and the line it's to stand on, and over that nothing.
        let down = Cam { at: [-130.0 * way, -83.0, -585.0], to: [0.0, 38.0, 0.0], roll: 0.0, thin: 0.0 };
        let level = Cam::level(110.0 * way, 0.0, 600.0, name_line(small));
        let cam = Cam::home(tall).towards(down, smooth(span(now, -1.5, 1.15)));
        let cam = cam.towards(level, smooth(span(now, 0.22, 0.50)));
        let cam = cam.towards(Cam::home(LINE), smooth(span(now, 1.45, 0.85)));
        let at: V3 = [0.0, 0.0, 0.0];
        // What's landed in the floor: it's there first.
        let floor_now = now + EARLY;
        let mut wet = Wet::default();
        ORB_IN.wet(&mut wet, floor_now, size, 0.0);
        // The water's all there is to say that there's a floor, while there's nothing on it.
        wet.rings.iter_mut().for_each(|r| r.hard *= 2.6);
        let left = 1.0 - smooth(span(floor_now, 1.6, 0.4));
        wet.pools.iter_mut().for_each(|p| p.much *= left);
        let orb_at = |t: f32| -> V3 { [rolls(t) * wide, -r, -30.0] };
        // The light that comes through it goes along under it.
        let o = orb_at(floor_now);
        wet.pools.push(Pool { x: o[0], z: o[2] - 30.0, r: (230.0, 170.0), c: gel.bright, much: 0.9 });
        let camera = cam;
        shoot(&mut self.floor, s, &cam, now, &wet, &mut |s, eye, t, under| {
            // How far the ball's gone, on the picture's own plane as the camera has it.
            let o = orb_at(t);
            let on = camera.at[0] + (o[0] - camera.at[0]) * camera.at[2] / (camera.at[2] - o[2]);
            let coming = t < 0.6;
            if coming && t < -0.04 || !coming && t > 1.36 {
                // It takes the old one as it goes, and brings the next as it comes back.
                let cut = if way > 0.0 { (-9999.0, on) } else { (on, 9999.0) };
                stand_shot(s, eye, shot, if coming { tall } else { LINE }, cut);
            }
            let mut near = Vec::new();
            for i in 0..many as u32 {
                let begins = -0.62 + 0.55 * chance(i, 31) + if many == 1 { 1.05 } else { 0.0 };
                let since = t - begins;
                if !(0.0..1.7).contains(&since) {
                    continue;
                }
                let (z, r) = (lerp(-300.0, 420.0, chance(i, 32)), lerp(7.0, 24.0, chance(i, 33).powi(2)));
                let p = bounced(since, 520.0 * wide, z, -lerp(760.0, 1250.0, chance(i, 34)), lerp(60.0, 330.0, chance(i, 35)));
                near.push(([p[0] * way, p[1] - r, p[2]], r, i as usize % 4));
            }
            near.sort_by(|a, b| b.0[2].total_cmp(&a.0[2]));
            let bead = |s: &mut Stage, (at, r, c): &(V3, f32, usize)| {
                if let (Some((p, k)), Some(sheet)) = (eye.point(*at), beads.get(*c)) {
                    let r = r * k * 1.02;
                    s.sheet(sheet, [p.0 - r, p.1 - r, r * 2.0, r * 2.0], &Map::ID, How::Over, 1.0);
                }
            };
            let behind = near.iter().take_while(|b| b.0[2] > 20.0).count();
            near[..behind].iter().for_each(|b| bead(s, b));
            // The ball hides each of them as it goes by, and when it's gone so are they.
            let gone = |i: usize| t > 1.36 && (MIDDLES[i] * size - on) * way < 0.0;
            let times = if under { &ORB_IN } else { &ORB };
            if let Some(name) = name {
                name.stand(s, eye, (at, size), t, across(t - 0.78), &|i, t| if gone(i) { None } else { times.up(i, t) });
                if t >= times.lands[3] && !gone(3) {
                    name.motto(s, eye, at, size);
                }
                if !under && !gone(2) {
                    name.beta(s, eye, at, size, span(t, 0.88, 0.13), if slips { t - 1.12 } else { 0.0 });
                }
            }
            near[behind..].iter().for_each(|b| bead(s, b));
            if o[0].abs() < 636.0 * wide {
                ball(s, shot, eye, (o, r), (glass, gel), -o[0] / r * if under { -1.0 } else { 1.0 }, thing);
            }
        });
    }
}

// --- Shelf -----------------------------------------------------------------------------------------------------------------------------------

/// How big a sleeve is, how far apart they are where they're turned, and how far that is: to the sides of the one that faces us.
const SLEEVE: f32 = 216.0;
const APART: f32 = 56.0;
const TURNED: f32 = 1.13;
/// How many different ones there are, and the last of them, that's to play.
const COVERS: usize = 13;

/// A sleeve's front, and how many pixels that is each way: `n` says which. Gel on paper, and the lamp in what it's wrapped in.
fn cover(n: usize, small: bool) -> (usize, Vec<[u8; 4]>) {
    let across = if small { 48 } else { 180 };
    let mut s = Stage::new(across, across);
    let m = Map::ID;
    let g = |i: usize| GELS[(n + i) % 4];
    let (a, b, c) = (g(0), g(1), g(2));
    let gel = |s: &mut Stage, path: &Path, g: Gel| {
        let [_, top, _, foot] = path.bounds();
        let mid = 0.5;
        s.fill(path, &m, Paint::Along((0.0, top), (0.0, foot), &[(0.0, mix(g.base, WHITE, 0.50)), (mid - 0.02, mix(g.base, WHITE, 0.14)), (mid, g.base), (1.0, mix(g.base, g.bright, 0.8))]));
    };
    let ground = |s: &mut Stage, top: Rgb, foot: Rgb| s.ground(Paint::Along((0.0, 0.0), (0.0, 480.0), &[(0.0, top), (1.0, foot)]));
    match n {
        0 => {
            ground(&mut s, WHITE, PAGE_LOW);
            gel(&mut s, &Path::ring((240.0, 240.0), 130.0, 76.0, 0.0, TAU), a);
        }
        1 => {
            ground(&mut s, a.deep, a.base);
            gel(&mut s, &Path::svg(DROP_SHAPE).moved(&Map([1150.0, 0.0, 240.0 - 0.455 * 1150.0, 0.0, 1150.0, 240.0 - 0.59 * 1150.0])), Gel { base: mix(WHITE, a.bright, 0.4), ..a });
        }
        2 => {
            ground(&mut s, b.bright, b.base);
            for i in 0..12 {
                let at = |k: f32| ((i as f32 + k) / 12.0 * TAU).sin_cos();
                let (p, q) = (at(0.0), at(0.5));
                s.fill(&Path::of(vec![(240.0, 300.0), (240.0 + p.1 * 700.0, 300.0 + p.0 * 700.0), (240.0 + q.1 * 700.0, 300.0 + q.0 * 700.0)]), &m, faint(WHITE, 0.55));
            }
            gel(&mut s, &Path::circle((240.0, 300.0), 104.0), c);
        }
        3 => {
            ground(&mut s, WHITE, WHITE);
            for (i, g) in [a, b, c, g(3)].into_iter().enumerate() {
                let x = i as f32 * 118.0 - 60.0;
                gel(&mut s, &Path::of(vec![(x + 190.0, -10.0), (x + 268.0, -10.0), (x + 78.0, 490.0), (x, 490.0)]), g);
            }
        }
        4 => {
            ground(&mut s, a.base, a.bright);
            for i in 0..26u32 {
                let at = (chance(i, 501) * 480.0, chance(i, 502) * 480.0);
                let r = lerp(16.0, 86.0, chance(i, 503).powi(2));
                gel(&mut s, &Path::circle(at, r), if i % 3 == 0 { b } else { Gel { base: mix(a.base, WHITE, 0.35), ..a } });
            }
        }
        5 => {
            ground(&mut s, a.base, a.deep);
            let one = Path::svg(ONE_SHAPE).moved(&Map([520.0, 0.0, -790.0, 0.0, 520.0, -30.0]));
            gel(&mut s, &one, b);
        }
        6 => {
            ground(&mut s, WHITE, WHITE);
            for i in (0..7).rev() {
                gel(&mut s, &Path::circle((240.0, 240.0), 36.0 + i as f32 * 46.0), if i % 2 == 0 { a } else { Gel { base: WHITE, bright: PAGE_LOW, ..a } });
            }
        }
        7 => {
            ground(&mut s, SLATE, a.deep);
            gel(&mut s, &Path::star((240.0, 252.0), 200.0, 92.0, 5, -PI / 2.0), a);
        }
        8 => {
            ground(&mut s, b.bright, WHITE);
            for i in 0..4 {
                let y = 130.0 + i as f32 * 92.0;
                let mut run: Vec<P> = (0..=24).map(|k| k as f32 * 20.0).map(|x| (x, y + (x / 480.0 * TAU * 1.5 + i as f32 * 1.1).sin() * 34.0)).collect();
                run.extend([(480.0, 490.0), (0.0, 490.0)]);
                gel(&mut s, &Path::of(run), [a, c, g(3), b][i]);
            }
        }
        9 => {
            ground(&mut s, PAGE_LOW, WHITE);
            for i in 0..9 {
                let (x, y) = ((i % 3) as f32 * 146.0 + 32.0, (i / 3) as f32 * 146.0 + 32.0);
                gel(&mut s, &Path::round(x, y, 124.0, 124.0, 30.0), if i == 4 { b } else { a });
            }
        }
        10 => {
            ground(&mut s, a.bright, a.base);
            for i in 0..8 {
                let turn = i as f32 / 8.0 * TAU;
                let petal = Path::ellipse((0.0, -112.0), 44.0, 96.0).moved(&Map::turn(turn)).moved(&Map::shift(240.0, 240.0));
                gel(&mut s, &petal, if i % 2 == 0 { c } else { b });
            }
            gel(&mut s, &Path::circle((240.0, 240.0), 52.0), Gel { base: WHITE, ..a });
        }
        11 => {
            ground(&mut s, WHITE, a.bright);
            let h = Path::svg(H_SHAPE).moved(&Map([440.0, 0.0, 240.0 - 1.295 * 440.0, 0.0, 440.0, 20.0]));
            gel(&mut s, &h, a);
        }
        _ => {
            // The one that's to play.
            ground(&mut s, WHITE, PAGE_LOW);
            gel(&mut s, &Path::round(60.0, 60.0, 360.0, 360.0, 180.0), SKY);
            s.fill(&Path::of(vec![(196.0, 150.0), (346.0, 240.0), (196.0, 330.0)]), &m, WHITE);
        }
    }
    // What it's wrapped in.
    s.fill(&Path::of(vec![(0.0, 0.0), (480.0, 0.0), (480.0, 96.0), (0.0, 330.0)]), &m, Paint::Along((0.0, 0.0), (90.0, 300.0), &[(0.0, WHITE), (1.0, WHITE)]).much(0.15));
    let mut edge = Path::rect(0.0, 0.0, 480.0, 480.0);
    edge.runs.extend(Path::rect(7.0, 7.0, 466.0, 466.0).runs.into_iter().map(|r| r.into_iter().rev().collect()));
    s.fill(&edge, &m, faint(WHITE, 0.55));
    (across, s.pixels().as_chunks::<4>().0.to_vec())
}

const SHELF: Times = Times { lands: [0.40, 0.48, 0.53, 0.44], leaves: 1.44 };

impl WetFloor {
    /// Everything there is on a shelf of sleeves, the picture that was on among them, going by until there's a gap.
    fn shelf(&mut self, s: &mut Stage, now: f32, air: &Air) {
        let small = s.small();
        let Props { name, sleeves, shot, .. } = &self.props;
        let way = if air.chance(41) < 0.5 { 1.0 } else { -1.0 };
        let many = [5, 9, 14, 20, 30][(air.chance(42) * 5.0) as usize % 5];
        let first = (air.chance(43) * 12.0) as i32;
        // In one play of twelve the one by the gap doesn't stand up to it; and one of those before it's the wrong way up.
        let falls = air.chance(45) < 1.0 / 12.0;
        let wrong = many - 1 - i32::from(falls) - (air.chance(44) * 3.0) as i32;
        let size = size(small);
        let tall = tall(now, air);
        let wide = s.wide();
        // Which is before us: the picture that was on is the first, then come the rest, then the gap, and after it the next.
        let at = |t: f32| {
            let k = span(t, -0.74, 0.98);
            // Off slowly, and a long time slowing.
            let k = if k < 0.28 { (k / 0.28).powi(2) * 0.368 } else { 1.0 - 0.632 * ((1.0 - k) / 0.72).powi(3) };
            many as f32 * k + smooth(span(t, 1.50, 0.34))
        };
        let shrunk = |t: f32| smooth(span(t, -1.16, 0.40));
        let grown = |t: f32| smooth(span(t, 1.80, 0.50));
        let level = Cam::level(46.0 * way, 0.0, 640.0, name_line(small));
        let cam = Cam::home(tall).towards(level, smooth(span(now, -1.24, 0.60)));
        let cam = cam.towards(Cam::home(LINE), grown(now));
        let floor_now = now + EARLY;
        let mut wet = Wet::default();
        SHELF.wet(&mut wet, floor_now, size, 0.0);
        let plays = is_on(now);
        shoot(&mut self.floor, s, &cam, now, &wet, &mut |s, eye, t, under| {
            let pos = at(t);
            // How wide the gap is, where it's the gap that's before us.
            let open = (1.0 - (pos - many as f32).abs()).clamp(0.0, 1.0);
            let aside = lerp(178.0, 296.0, smooth(open));
            // They come in from the sides as the picture gets small enough to be one of them, and go as it grows.
            let apart = (1.0 - shrunk(t)).max(grown(t)) * 560.0;
            // Going by fast they're all turned one way, and only as they slow does one of them face us, and those before it turn about.
            let faces = 1.0 - smooth(((at(t + 0.02) - at(t - 0.02)) / 0.04 - 5.0) / 9.0);
            let place = |q: f32| -> (V3, V3) {
                let k = q.abs().min(1.0);
                let x = q.signum() * (k * aside + (q.abs() - 1.0).max(0.0) * APART + k * apart);
                let by = q * APART * 1.45 + q.signum() * k * apart;
                ([lerp(by, x, faces) * way, 0.0, lerp(70.0, 130.0 * smooth(k), faces)], [0.0, way * TURNED * lerp(1.0, q.signum() * smooth(k), faces), 0.0])
            };
            let mut near: Vec<(i32, f32)> = (0..=many + 9).map(|i| (i, i as f32 - pos)).filter(|(i, q)| *i != many && q.abs() < 9.0).collect();
            near.sort_by(|a, b| if faces < 0.5 { a.1.total_cmp(&b.1) } else { b.1.abs().total_cmp(&a.1.abs()) });
            for (i, q) in near {
                let (at, mut turn) = place(q);
                if falls && i == many - 1 {
                    // It goes over on its face, away from what it's leaning on.
                    turn[0] = 1.5 * span(t, 0.95, 0.42).powi(2);
                }
                if i == 0 || i == many + 1 {
                    let k = if i == 0 { 1.0 - shrunk(t) } else { grown(t) };
                    let playing = i == 0 || plays(t);
                    if playing {
                        let (w, h) = (lerp(SLEEVE, wide, k), lerp(SLEEVE, if i == 0 { tall } else { LINE }, k));
                        let part = (w / wide) / (h / if i == 0 { tall } else { LINE });
                        let round = if i == 0 && tall > LINE { 0.0 } else { 12.0 * smooth(k * 4.0 - 3.0) };
                        shot.paste(s, &eye.card(at, turn, 1.0), [-w / 2.0, -h, w, h], round, (-9999.0, 9999.0), part.min(1.0));
                        continue;
                    }
                }
                let which = if i == many + 1 { COVERS - 1 } else { (i + first).rem_euclid(COVERS as i32 - 1) as usize };
                let Some((across, px)) = sleeves.get(which) else { continue };
                let skin = Skin { w: *across, h: *across, px, hard: false };
                // One that's the wrong way up has its foot at its top.
                let card = if i == wrong { eye.card([at[0], at[1] - SLEEVE, at[2]], [turn[0], -turn[1], PI], 1.0) } else { eye.card(at, turn, 1.0) };
                face(s, &Path::rect(-SLEEVE / 2.0, -SLEEVE, SLEEVE, SLEEVE), &card, [-SLEEVE / 2.0, -SLEEVE, SLEEVE, SLEEVE], [skin, skin], |_, _| 0.0);
            }
            let Some(name) = name else { return };
            name.stand(s, eye, ([0.0; 3], size), t, across(t - 0.66), &|i, t| SHELF.up(i, t));
            if (SHELF.lands[3]..SHELF.leaves).contains(&t) {
                name.keys(s, eye, [0.0; 3], size);
            }
            if !under && t < SHELF.leaves {
                name.beta(s, eye, [0.0; 3], size, span(t, 0.74, 0.13), 0.0);
            }
        });
    }
}

/// Whether the next video's in its sleeve yet, `t` by the clock of where it's seen: not before there's one to show, which is `now`.
fn is_on(now: f32) -> impl Fn(f32) -> bool {
    move |t| now >= 0.86 && t >= 0.86 + EARLY
}

// --- Loading ---------------------------------------------------------------------------------------------------------------------------------

/// The tube, in its own units: 1 through, and this long.
const TUBE: f32 = 7.9;
/// How big that is in the room.
const THROUGH: f32 = 56.0;
const LOADED: Times = Times { lands: [1.08, 1.16, 1.21, THERE], leaves: 1.97 };
/// When it gets stuck, when it says it's done, when that's gone, and when the tube's short enough to stand a name on.
const STUCK: f32 = -0.05;
const DONE: f32 = 0.47;
const CLEARED: f32 = 0.91;
const SHORT: f32 = 1.06;

/// A page let down before what's there, like a blind: how far over the floor its foot is, of `tall`. It lands, and bounces twice.
fn blind(t: f32, tall: f32) -> f32 {
    let k = span(t, -1.12, 0.24);
    if k < 1.0 {
        return tall * (1.0 - k * k);
    }
    hop(span(t, -0.88, 0.17)) * 26.0 + hop(span(t, -0.71, 0.09)) * 6.0
}

/// The page itself, down to `up` over the floor, with its rail.
fn sheet(s: &mut Stage, eye: &Eye, z: f32, up: f32, (tall, wide): P, gel: &Gel, much: f32) {
    if up >= tall || much <= 0.0 {
        return;
    }
    let card = eye.card([0.0, 0.0, z], [0.0; 3], 1.0);
    let (l, r) = (-wide / 2.0 - 4.0, wide / 2.0 + 4.0);
    let (a, b) = (card.at((0.0, -tall - up)), card.at((0.0, -up)));
    s.fill(&Path::rect(l, -tall - 40.0, r - l, tall + 40.0 - up), &card, Paint::Along(a, b, &[(0.0, WHITE), (0.45, WHITE), (1.0, PAGE_LOW)]).much(much));
    let rail = 13.0 * much;
    let (a, b) = (card.at((0.0, -up - rail)), card.at((0.0, -up)));
    s.fill(&Path::rect(l, -up - rail, r - l, rail), &card, Paint::Along(a, b, &[(0.0, mix(gel.base, WHITE, 0.6)), (0.45, mix(gel.base, WHITE, 0.2)), (0.5, gel.base), (1.0, gel.bright)]));
}

impl WetFloor {
    /// It says how much of it there is so far. The floor's always known a little more.
    fn loading(&mut self, s: &mut Stage, now: f32, air: &Air) {
        let small = s.small();
        // The tube's what the name's to stand on; it's the figures that aren't always the same.
        let gel = TANGERINE;
        let Props { name, figures, shot, tube, .. } = &self.props;
        let size = size(small);
        let (tall, wide) = (tall(now, air), s.wide());
        // How it fills: steadily, in lurches, or nearly all of it at the end.
        let how = (air.chance(62) * 3.0) as usize;
        let filled = |t: f32| {
            let k = span(t, -0.62, STUCK + 0.62);
            let k = match how {
                0 => k,
                1 => ((k * 4.0).floor() + smooth(((k * 4.0).fract() - 0.55) / 0.45)) / 4.0,
                _ => 0.12 * k + 0.88 * k.powi(5),
            };
            if t >= DONE { 1.0 } else { k * 0.99 }
        };
        let what = [&t::WET_LOADS_1, &t::WET_LOADS_2, &t::WET_LOADS_3, &t::WET_LOADS_4][(air.chance(63) * 4.0) as usize % 4].t();
        let caption = set(what, 0.02);
        let wrong = air.chance(64) < 1.0 / 12.0;
        // Close beside the end of it as it fills, and then back to see all of it.
        let long = TUBE * THROUGH;
        let end = (filled(now) - 0.5) * long;
        let near = Cam { at: [end - 96.0, -92.0, -196.0], to: [end + 26.0, -40.0, 0.0], roll: -0.07, thin: 0.0 };
        let level = Cam::level(-70.0, 0.0, 640.0, name_line(small));
        let cam = Cam::home(tall).towards(near, smooth(span(now, -0.84, 0.40)));
        let cam = cam.towards(level, smooth(span(now, -0.36, 0.52)));
        let cam = cam.towards(Cam::home(LINE), smooth(span(now, 1.84, 0.52)));
        let mut wet = Wet::default();
        let floor_now = now + EARLY;
        LOADED.wet(&mut wet, floor_now, size, 0.0);
        // What's in the tube lights the floor as far as it's got.
        let there = smooth(span(floor_now, -0.72, 0.1)) * (1.0 - smooth(span(floor_now, SHORT - 0.1, 0.1)));
        wet.pools.truncate(3);
        wet.pools.push(Pool { x: lerp(-long / 2.0, 0.0, filled(floor_now)), z: -40.0, r: (60.0 + long * 0.62 * filled(floor_now), 110.0), c: gel.bright, much: 0.85 * there });
        wet.rings.push(Ring { x: 0.0, z: 0.0, ago: floor_now + 0.72, hard: 1.0 });
                shoot(&mut self.floor, s, &cam, now, &wet, &mut |s, eye, t, under| {
            if t < -0.62 {
                stand_shot(s, eye, shot, tall, (-9999.0, 9999.0));
            }
            sheet(s, eye, -3.0, blind(t, tall), (tall, wide), &TANGERINE, 1.0 - smooth(span(t, -0.62, 0.2)));
            // The next one comes as they did: in squares, then smaller ones, then as it is.
            if t >= 1.92 && now >= 1.42 {
                let k = ((t - 1.92) / 0.10) as usize;
                let card = eye.card([0.0, 0.0, 90.0 * (1.0 - smooth(span(t, 2.0, 0.3)))], [0.0; 3], 1.0);
                let place = [-wide / 2.0, -LINE, wide, LINE];
                match k {
                    0 => {
                        let all = shot.squares(((64.0 * s.k) as usize).max(1));
                        let (w, h, px) = &all.sizes[0];
                        let (cw, ch) = (wide / *w as f32, LINE / *h as f32);
                        for (i, [b, g, r, _]) in px.iter().enumerate() {
                            if chance(i as u32, air.seed) < (t - 1.92) / 0.09 {
                                s.fill(&Path::rect(place[0] + (i % w) as f32 * cw - 0.3, place[1] + (i / w) as f32 * ch - 0.3, cw + 0.6, ch + 0.6), &card, [*r, *g, *b]);
                            }
                        }
                    }
                    1..4 => shot.squares((([64.0, 32.0, 16.0, 8.0][k] * s.k) as usize).max(1)).paste(s, &card, place, 0.0, (-9999.0, 9999.0), 1.0),
                    _ => shot.paste(s, &card, place, 12.0, (-9999.0, 9999.0), 1.0),
                }
            }
            // The tube, till it's what they stand on.
            // They go by all the time: it's how far into the next one they are that counts.
            let stripes = Some(((air.cue.t + if under { f64::from(EARLY) } else { 0.0 }) * 1.5 * 1.35).rem_euclid(1.0) as f32 / 1.35);
            let full = filled(t);
            if t < CLEARED + 0.03 {
                let place = |t: f32| ([-long / 2.0, -drops(t, -0.72).unwrap_or(HIGH), 0.0], [0.0; 3], THROUGH);
                if let (Some(up), Some(tube)) = (drops(t, -0.72), tube) {
                    tube.come(s, eye, (t, up), 0.9, Shine { along: full * (TUBE + 0.3) - 0.15, stripes, ..DULL }, place);
                    if up < 0.5 && !small {
                        // What it's fetching, in white where it's got to and slate where it hasn't.
                        let cap = 15.0f32.min((long - 50.0) / caption.wide.max(0.1));
                        let card = eye.card([0.0, 0.0, -0.5], [0.0; 3], 1.0);
                        let path = caption.path().moved(&put(-long / 2.0 + 27.0, -THROUGH / 2.0 - cap / 2.0 + 2.0, cap, 0.0));
                        let edge = card.at(((full - 0.5) * long, -THROUGH / 2.0)).0;
                        s.each(&path, &card, How::Over, |x, _| if x < edge { (WHITE, 1.0) } else { (SLATE, 0.85) });
                    }
                }
            } else if t < SHORT {
                // It shortens, and squares up, under where the last two are to stand.
                let k = smooth(span(t, CLEARED + 0.03, SHORT - CLEARED - 0.03));
                let w = lerp(long, size * 1.36, k);
                let x = lerp(-long / 2.0, (0.90 - NAME_WIDE / 2.0) * size, k);
                let h = lerp(THROUGH, size * 0.36, k);
                let card = eye.card([0.0; 3], [0.0; 3], 1.0);
                let (a, b) = (card.at((0.0, -h)), card.at((0.0, 0.0)));
                let stops = [(0.0, gel.deep), (0.09, gel.deep), (0.13, mix(gel.base, WHITE, 0.9)), (0.25, mix(gel.base, WHITE, 0.85)), (0.30, mix(gel.base, gel.deep, 0.1)), (0.45, gel.base), (0.80, gel.base), (1.0, gel.bright)];
                s.fill(&Path::round(x, -h, w, h, lerp(THROUGH / 2.0, size * 0.10, k)), &card, Paint::Along(a, b, &stops));
            }
            // How much there is, standing on it.
            let over = |t: f32| if t < CLEARED { drops(t, -0.60) } else { Some(HIGH * ((t - CLEARED) / FALL).powi(2) + 0.6) };
            if let Some(up) = over(t).filter(|up| *up < HIGH) {
                let says = if t >= DONE { if wrong && under { 101 } else { 100 } } else { (full * 100.0) as usize };
                let mut chars: Vec<usize> = says.to_string().bytes().map(|b| usize::from(b.wrapping_sub(b'0')).min(9)).collect();
                chars.push(10);
                let cap = if small { 118.0 } else { 113.0 };
                let all: f32 = chars.iter().filter_map(|c| figures.get(*c)).map(|f| f.1).sum::<f32>() * cap;
                let mut x = -all / 2.0;
                for c in chars {
                    let Some((figure, w)) = figures.get(c) else { continue };
                    let at = |t: f32| ([x + w * cap / 2.0, -THROUGH + 1.0 - over(t).unwrap_or(HIGH), 6.0], [0.0; 3], cap);
                    figure.come(s, eye, (t, up), 0.34, DULL, at);
                    x += w * cap;
                }
            }
            let Some(name) = name else { return };
            name.stand(s, eye, ([0.0; 3], size), t, across(t - 1.28), &|i, t| if i == 3 && t < SHORT { None } else { LOADED.up(i, t) });
            if !under && t < LOADED.leaves {
                name.beta(s, eye, [0.0; 3], size, span(t, 1.36, 0.13), 0.0);
            }
        });
    }
}

impl Props {
    /// The next of the figures, 0 to 9 and a percent sign: a capital 1 tall, standing at 0 in the middle.
    fn figure(&mut self, small: bool, gel: Gel) {
        let c = char::from_digit(self.figures.len() as u32, 10).unwrap_or('%').to_string();
        let w = word(&BOLD, &c, 0.0);
        let path = w.path().moved(&Map::shift(-w.wide / 2.0, -1.0));
        self.figures.push((Solid::new(path, 0.10, if small { 24.0 } else { 170.0 }, gel), w.wide));
    }
}

// --- Tags ------------------------------------------------------------------------------------------------------------------------------------

/// Where each tag is on the page, ten along and six down: the first's the biggest, and the last says what's left. The page goes off the picture on
/// every side, and what's by its edges with it: on a screen the last changes places with the one before it, for all of it to be read.
const TAGS: [[u8; 4]; 24] = [
    [3, 1, 4, 3],
    [0, 0, 3, 1],
    [3, 0, 2, 1],
    [5, 0, 3, 1],
    [8, 0, 2, 1],
    [0, 1, 2, 1],
    [2, 1, 1, 1],
    [7, 1, 2, 1],
    [9, 1, 1, 1],
    [0, 2, 1, 1],
    [1, 2, 2, 1],
    [7, 2, 1, 1],
    [8, 2, 2, 1],
    [0, 3, 3, 1],
    [7, 3, 2, 1],
    [9, 3, 1, 1],
    [0, 4, 2, 1],
    [2, 4, 4, 1],
    [6, 4, 2, 1],
    [8, 4, 2, 1],
    [0, 5, 3, 1],
    [3, 5, 3, 1],
    [6, 5, 2, 1],
    [8, 5, 2, 1],
];

/// A hand, its finger's end at (0, 0), pointing up, about 1 tall.
const HAND: &str = "M-.085 .085A.085 .085 0 0 1 .085 .085V.40A.078 .078 0 0 1 .24 .42V.44A.073 .073 0 0 1 .385 .47V.50A.07 .07 0 0 1 .52 .56V.76C.52 .90 .46 .94 .44 1.06H-.06C-.08 .94 -.20 .84 -.28 .70L-.37 .56A.075 .075 0 0 1 -.24 .465L-.085 .62Z";

/// The "1" is what it's all got into, and out of again: it's there, and what it stands on.
const TAGGED: Times = Times { lands: [0.84, 0.91, THERE, THERE], leaves: 2.04 };
/// When it's pressed, when there's nothing to be seen but the color, and when it's all to be seen again.
const PRESSED: f32 = -0.08;
const ASTRAY: f32 = -0.45;
const INSIDE: f32 = 0.27;
const OUTSIDE: f32 = 0.82;
/// How far before a video the name stands, for there to be one behind it.
const BEFORE_IT: f32 = -76.0;

impl WetFloor {
    /// Everything there is, as words, the most wanted the biggest; and somebody wants it.
    fn tags(&mut self, s: &mut Stage, now: f32, air: &Air) {
        let small = s.small();
        let artist = self.props.artist.as_ref().filter(|a| a.0 == air.seed).map(|a| a.1.clone());
        let Props { name, shot, hand, .. } = &self.props;
        let size = size(small);
        let (tall, wide) = (tall(now, air), s.wide());
        let words: Vec<&str> = t::WET_TAGS.t().split(',').map(str::trim).filter(|w| !w.is_empty()).collect();
        // The name as a tag, on the page: as wide as its place lets it be, and where its "1" is.
        let (cw, ch) = (wide / 10.0, tall / 6.0);
        let flat = (cw * 4.0 * 0.80 / NAME_WIDE).min(ch * 3.0 * 0.68 / LEG);
        let mut tags = TAGS;
        if !small {
            tags.swap(TAGS.len() - 2, TAGS.len() - 1);
        }
        let spot = |[x, y, w, h]: [u8; 4]| (f32::from(x) * cw - wide / 2.0, f32::from(y) * ch - tall, f32::from(w) * cw, f32::from(h) * ch);
        let big = spot(tags[0]);
        let mid = (big.0 + big.2 / 2.0, big.1 + big.3 / 2.0 - 6.0);
        // In one play of twelve what's wanted is the last of them, before anything.
        let astray = air.chance(94) < 1.0 / 12.0;
        let rest = spot(tags[tags.len() - 1]);
        // The middle of the "1"'s stem, on the page and in the room.
        let into = (mid.0 + (2.11 - NAME_WIDE / 2.0) * flat, mid.1 + (0.56 - LEG / 2.0) * flat);
        let stem: V3 = [(2.11 - NAME_WIDE / 2.0) * size, (0.56 - LEG) * size, BEFORE_IT];
        let level = Cam::level(78.0, 0.0, 700.0, name_line(small));
        // Nearer by as much again every moment, all the way in; and out again.
        let cam = if now < INSIDE {
            let k = span(now, -0.02, INSIDE + 0.02);
            let home = Cam::home(tall);
            let push = home.towards(Cam { at: [0.0, home.at[1] - 20.0, -590.0], to: [0.0, home.to[1] - 14.0, 0.0], roll: 0.0, thin: 1.0 }, smooth(span(now, -0.9, 0.8)));
            let d = 590.0 * (9.0f32 / 590.0).powf(k.powf(1.5));
            let k = 1.0 - (d - 9.0) / (590.0 - 9.0);
            let k = k.clamp(0.0, 1.0);
            if now < -0.02 { push } else { push.towards(Cam { at: [into.0, into.1, -9.0], to: [into.0, into.1, 0.0], roll: 0.5, thin: 0.0 }, k) }
        } else {
            let k = span(now, INSIDE, OUTSIDE - INSIDE);
            let far = 700.0f32;
            let d = 18.0 * (far / 18.0).powf(smooth(k).powf(0.8));
            let f = ((d - 18.0) / (far - 18.0)).clamp(0.0, 1.0);
            Cam { at: [stem[0] + 3.0, stem[1], stem[2] - 18.0], to: stem, roll: -0.5, thin: 0.0 }.towards(level, f)
        };
        let cam = cam.towards(Cam::home(LINE), smooth(span(now, 1.60, 0.62)));
        let floor_now = now + EARLY;
        let mut wet = Wet::default();
        if now >= INSIDE {
            TAGGED.wet(&mut wet, floor_now, size, BEFORE_IT);
        }
        shoot(&mut self.floor, s, &cam, now, &wet, &mut |s, eye, t, under| {
            // In the floor it's all as far on as it is, but there's only the one camera: what it's in is what it's in.
            let inside = now >= INSIDE;
            if !inside {
                if t < -0.50 {
                    stand_shot(s, eye, shot, tall, (-9999.0, 9999.0));
                }
                let card = eye.card([0.0, 0.0, -2.0], [0.0; 3], 1.0);
                for (i, place) in tags.iter().enumerate() {
                    let begins = -1.04 + if i == 0 { 0.0 } else { 0.05 + 0.30 * chance(i as u32, air.seed) };
                    let k = span(t, begins, 0.15);
                    if k <= 0.0 {
                        continue;
                    }
                    let (x, y, w, h) = spot(*place);
                    let k = past(k, 2.2);
                    let (cx, cy) = (x + w / 2.0, y + h / 2.0);
                    s.fill(&Path::rect(cx - w / 2.0 * k - 0.4, cy - h / 2.0 * k - 0.4, w * k + 0.8, h * k + 0.8), &card, WHITE);
                    let last = i + 1 == tags.len();
                    let pressed = i == 0 && t >= PRESSED || last && astray && t >= ASTRAY;
                    let c = if pressed { PINK.base } else { SKY.base };
                    if i == 0 {
                        let k = k * if pressed { 0.95 } else { 1.0 };
                        let m = put(mid.0, mid.1, flat * k, 0.0);
                        for part in name.iter().flat_map(|n| &n.parts[..3]) {
                            s.fill(&part.path.moved(&Map::shift(0.0, LEG / 2.0)).moved(&m), &card, c);
                        }
                        s.fill(&Path::rect(mid.0 - NAME_WIDE / 2.0 * flat * k, mid.1 + (LEG / 2.0 + 0.09) * flat * k, NAME_WIDE * flat * k, 0.045 * flat * k), &card, c);
                        continue;
                    }
                    let what = match (&artist, i) {
                        (Some(a), 17) => a.as_str(),
                        _ => words.get(if last { words.len().saturating_sub(1) } else { (i - 1) % words.len().max(1) }).copied().unwrap_or(""),
                    };
                    let cap = if last { 10.0 } else { lerp(14.0, 40.0, chance(i as u32, air.seed ^ 77)) } * ch / 64.0;
                    let (word, cap) = fitted(what, (cap, 7.0), w - 16.0, 0.0);
                    let (wx, cap) = (word.wide * cap * k, cap * k);
                    if small {
                        s.fill(&Path::rect(cx - w * 0.34, cy - 7.0, w * 0.68, 14.0), &card, faint(c, 0.8));
                        continue;
                    }
                    s.fill(&word.path().moved(&put(cx - wx / 2.0, cy - cap / 2.0, cap, 0.0)), &card, c);
                    s.fill(&Path::rect(cx - wx / 2.0, cy + cap * 0.80, wx, (cap * 0.09).max(1.0)), &card, c);
                }
                // The hand comes up from the floor's edge, and it's there that it's first seen.
                let name = [mid.0 + 0.44 * flat, mid.1 + 0.10 * flat];
                let (from, begins) = if astray { ([rest.0 + rest.2 / 2.0, rest.1 + rest.3 * 0.62], ASTRAY + 0.08) } else { ([230.0, 140.0], -0.62) };
                let k = if astray { smooth(span(t, begins, 0.26)) } else { out(span(t, begins, 0.36)) };
                let up = if astray { out(span(t, -0.80, 0.30)) } else { 1.0 };
                if let Some(hand) = hand.as_ref().filter(|_| k > 0.0 || astray && up > 0.0) {
                    let down = hop(span(t, PRESSED - 0.05, 0.16)) + if astray { hop(span(t, ASTRAY - 0.05, 0.16)) } else { 0.0 };
                    let at = [lerp(from[0], name[0], k), lerp(from[1], name[1], k) + down * 3.0 + (1.0 - up) * 170.0, -34.0 + down * 26.0];
                    hand.stand(s, eye, (at, [0.0, 0.0, lerp(if astray { -0.05 } else { 0.5 }, -0.16, k)], 104.0), 0.20, DULL);
                }
                return;
            }
            // The page goes up again, and there's the next, with the name standing before it.
            let up = 1.0 - (1.0 - span(t, 1.60, 0.34)).powi(2);
            if t >= 1.58 && now >= 1.12 {
                stand_shot(s, eye, shot, LINE, (-9999.0, 9999.0));
                sheet(s, eye, -3.0, up * (LINE + 14.0), (LINE, wide), &PINK, 1.0);
            }
            let at = [0.0, 0.0, BEFORE_IT];
            let Some(name) = name else { return };
            name.stand(s, eye, (at, size), t, across(t - 0.30), &|i, t| TAGGED.up(i, t));
            if !under && t < TAGGED.leaves {
                name.beta(s, eye, at, size, span(t, 1.10, 0.13), 0.0);
            }
        });
    }
}

// --- What stands on a video's floor ----------------------------------------------------------------------------------------------------------

/// How far before the picture things stand; and how much bigger they are for it than in the room.
const BEFORE: f32 = -56.0;
const NEAR: f32 = ZOOM / (ZOOM + BEFORE);
/// Where along the picture the name in the corner has the floor to itself from: whatever else stands there keeps to the left of it.
const CORNER: f32 = 456.0;

/// Where in the room something is that's at `x` in a picture `wide` across.
fn along(x: f32, wide: f32) -> f32 {
    (x - wide / 2.0) / NEAR
}

/// Lays something over a video that stands on its floor: `scene` draws it, as it is over the floor and as it is in it, and then the floor's laid
/// again from `x0` to `x1` in the picture.
fn over(floor: &mut Option<Floor>, s: &mut Stage, bare: f32, wet: &Wet, now: f32, (x0, x1): P, scene: &mut dyn FnMut(&mut Stage, &Eye, f32, bool)) {
    let line = lerp(LINE, TALL, smooth(bare));
    let (cam, middle, k) = (Cam::home(line), s.middle(), s.k);
    if let Some(floor) = floor.as_mut().filter(|f| (f.w, f.h) == (s.w, s.h) && line < TALL - 1.0) {
        let low = floor.low;
        scene(&mut floor.mirrors[low], &cam.under(middle), now + EARLY, true);
        floor.lay(s, &cam, wet, (line * k).round() as usize, ((x0.max(0.0) * k) as usize, (x1.max(0.0) * k) as usize));
    }
    scene(s, &cam.eye(middle), now, false);
}

/// What's laid over a picture and doesn't change, kept as it came out: a pixel's its color, as much of it as there is, and how much that is.
struct Kept {
    /// The first row there's any of it in, and how big the picture was.
    from: usize,
    w: usize,
    h: usize,
    px: Vec<[u8; 4]>,
}

impl Kept {
    /// As `draw` draws it: over black, and over white, and how much of it there is is what's the same.
    fn new(s: &Stage, draw: &dyn Fn(&mut Stage)) -> Kept {
        let mut on = Stage::new(s.w, s.h);
        on.k = s.k;
        on.ground([0; 3]);
        draw(&mut on);
        let dark = on.pixels().to_vec();
        on.ground(WHITE);
        draw(&mut on);
        let px: Vec<[u8; 4]> = dark
            .as_chunks::<4>()
            .0
            .iter()
            .zip(on.pixels().as_chunks::<4>().0)
            .map(|(a, b)| {
                let through = (0..3).map(|i| b[i].saturating_sub(a[i])).max().unwrap_or(255);
                [a[0], a[1], a[2], 255 - through]
            })
            .collect();
        let any = |row: &[[u8; 4]]| row.iter().any(|p| p[3] > 0);
        let from = px.chunks(s.w.max(1)).position(any).unwrap_or(s.h);
        let to = px.chunks(s.w.max(1)).rposition(any).map_or(from, |y| y + 1);
        Kept { from, w: s.w, h: s.h, px: px[from * s.w..to * s.w].to_vec() }
    }

    fn fits(&self, s: &Stage) -> bool {
        (self.w, self.h) == (s.w, s.h)
    }

    fn lay(&self, s: &mut Stage) {
        for (p, c) in s.pixels_mut().as_chunks_mut::<4>().0.iter_mut().skip(self.from * self.w).zip(&self.px) {
            match c[3] {
                0 => {}
                255 => *p = *c,
                a => {
                    let less = 255 - u16::from(a);
                    let was = *p;
                    *p = std::array::from_fn(|i| (u16::from(c[i]) + (u16::from(was[i]) * less + 127) / 255).min(255) as u8);
                }
            }
        }
    }
}

/// A line of a song's in a pill: a drop of gel that's run out along what it fell on.
struct Pill {
    solid: Solid,
    word: Rc<Word>,
    cap: f32,
    ink: Rgb,
    /// Where it begins, how far over the floor its foot is, how long and how tall, in the picture's units.
    x: f32,
    foot: f32,
    long: f32,
    tall: f32,
    /// When it lands, by the floor's clock from when the first of them's let go; and when it goes, before the end.
    lands: f32,
    goes: f32,
}

/// How long a drop takes to run out, and to gather itself.
const SPREADS: f32 = 0.20;

impl Pill {
    /// How it is at `t`, with `left` to go: how far up, and how much of its length it's run out to.
    fn at(&self, t: f32, left: f32) -> Option<P> {
        let off = self.goes - left;
        if off > 0.0 {
            let k = (off - 0.12) / FALL;
            return (k < 1.0).then(|| (HIGH * k.max(0.0).powi(2), 1.0 - smooth(off / 0.12)));
        }
        drops(t, self.lands).map(|up| (up, out(span(t, self.lands, SPREADS))))
    }

    fn stand(&self, s: &mut Stage, eye: &Eye, t: f32, left: f32, sweep: f32) {
        let Some((up, run)) = self.at(t, left) else { return };
        let (x, foot, tall) = (along(self.x, s.wide()), self.foot / NEAR, self.tall / NEAR);
        let place = |up: f32| eye.card([x, -foot - up, BEFORE], [0.0; 3], tall);
        let long = lerp(1.0, self.long / self.tall, run);
        let g = &self.solid.gel;
        if run < 0.999 {
            // A drop, or what's between that and a pill.
            let path = Path::round(0.0, -1.0, long, 1.0, 0.5);
            let (a, b) = (place(up).at((0.0, -1.0)), place(up).at((0.0, 0.0)));
            let stops = [(0.0, mix(g.deep, g.base, 0.5)), (0.10, mix(g.base, WHITE, 0.72)), (0.34, mix(g.base, WHITE, 0.45)), (0.36, mix(g.base, g.deep, 0.22)), (0.6, g.base), (1.0, g.bright)];
            let look = Paint::Along(a, b, &stops);
            if up > 0.5 {
                s.moving(&path, t, |t| place(self.at(t, left).map_or(HIGH, |p| p.0)), look);
            } else {
                s.fill(&path, &place(0.0), look);
            }
        } else {
            self.solid.stand(s, eye, ([x, -foot, BEFORE], [0.0; 3], tall), 0.62, Shine { sweep: (sweep - self.x) / self.tall, ..DULL });
        }
        if up > 0.5 {
            return;
        }
        // Its words are there as far as it's run.
        let card = eye.card([x, -foot, BEFORE - 0.4], [0.0; 3], tall);
        let cap = self.cap / self.tall;
        let edge = card.at((long - 0.32, -0.5)).0;
        let words = self.word.path().moved(&put(0.5, -0.5 - cap / 2.0 + 0.02, cap, 0.0));
        if self.ink == WHITE {
            s.each(&words.moved(&Map::shift(0.0, -0.045)), &card, How::Over, |x, _| (g.deep, if x < edge { 0.55 } else { 0.0 }));
        }
        s.each(&words, &card, How::Over, |x, _| (self.ink, if x < edge { 1.0 } else { 0.0 }));
    }
}

/// The song's lines in their pills: what it's called on who it's by on where it's from, and whose the video is beside that.
fn pills(lines: &Lines) -> Vec<Pill> {
    const LEFT: f32 = 58.0;
    const WIDE: f32 = 388.0;
    let mut out: Vec<Pill> = Vec::new();
    let pill = |text: &str, gel: Gel, ink: Rgb, (cap, least): P, tall: f32, x: f32, foot: f32, wide: f32| {
        let (word, cap) = fitted(text, (cap, least), wide - tall, 0.0);
        let long = (word.wide * cap + tall).max(tall * 1.5);
        Pill { solid: Solid::new(Solid::pill(long / tall), 0.30, tall * 1.25, gel), word, cap, ink, x, foot, long, tall, lands: 0.0, goes: 0.0 }
    };
    let there = |s: &str| !s.trim().is_empty();
    let mut foot = 0.0;
    if there(lines.source) || there(lines.by) {
        let mut x = LEFT;
        let both = there(lines.source) && there(lines.by);
        for (text, gel, ink) in [(lines.source, MILK, SLATE), (lines.by, TANGERINE, WHITE)] {
            if there(text) {
                let p = pill(text, gel, ink, (10.0, 7.5), 24.0, x, foot, if both { (WIDE - 4.0) * if x > LEFT { 0.45 } else { 0.55 } } else { WIDE });
                x += p.long + 4.0;
                out.push(p);
            }
        }
        foot += 24.0;
    }
    if there(lines.artist) {
        out.push(pill(lines.artist, LIME, SLATE, (13.5, 9.0), 31.0, LEFT, foot, WIDE));
        foot += 31.0;
    }
    if there(lines.title) {
        // A long one's on two.
        let two = set(lines.title, 0.0).wide * 13.0 > WIDE - 42.0;
        let split = if two { lines_of(lines.title, (WIDE - 27.0) / 11.5, false) } else { Vec::new() };
        if split.len() == 2 {
            for word in split.into_iter().rev() {
                let tall = 25.0;
                let cap = 11.5f32.min((WIDE - tall) / word.wide.max(0.1));
                let long = (word.wide * cap + tall).max(tall * 1.5);
                out.push(Pill { solid: Solid::new(Solid::pill(long / tall), 0.30, tall * 1.25, SKY), word, cap, ink: WHITE, x: LEFT, foot, long, tall, lands: 0.0, goes: 0.0 });
                foot += tall;
            }
        } else {
            out.push(pill(lines.title, SKY, WHITE, (19.0, 10.0), 42.0, LEFT, foot, WIDE));
        }
    }
    let n = out.len();
    for (i, p) in out.iter_mut().enumerate() {
        p.lands = 0.24 + i as f32 * 0.10;
        p.goes = 0.40 + (n - 1 - i) as f32 * 0.07;
    }
    out
}

impl WetFloor {
    /// Rings on a video's floor, from things that land on it: when, by the same clock as `t`, where along it, and how hard. They're said again
    /// each picture, and never there twice.
    fn lands(&mut self, air: &Air, t: f32, rings: &[(f32, f32, f32)]) {
        for (when, x, hard) in rings {
            let at = air.cue.t + f64::from(when - t);
            if t < when + 0.5 && self.landed.iter().all(|(was, r)| (was - at).abs() > 0.1 || (r.x - x).abs() > 1.0) {
                self.landed.push((at, Ring { x: *x, z: BEFORE, ago: 0.0, hard: *hard }));
            }
        }
        if self.landed.len() > 12 {
            self.landed.remove(0);
        }
    }

    /// A song's lines as it begins.
    fn stack(&mut self, s: &mut Stage, lines: &Lines, t: f32, left: f32, air: &Air) {
        let key = [lines.title, lines.artist, lines.source, lines.by].join("\n");
        if self.props.pills.as_ref().is_none_or(|p| p.0 != key) {
            self.props.pills = Some((key, pills(lines)));
            self.props.stood = [None, None];
        }
        let wide = s.wide();
        let mut wet = Wet { rings: self.rings.clone(), pools: Vec::new() };
        let Props { pills: Some((_, pills)), stood, .. } = &mut self.props else { return };
        let pills = &*pills;
        let floor_t = t + EARLY;
        for p in pills.iter().filter(|p| p.foot < 1.0) {
            let there = p.at(floor_t, left - EARLY).map_or(0.0, |(up, run)| if up > 0.5 { 0.0 } else { run });
            let long = p.long * (0.2 + 0.8 * there) / NEAR;
            wet.pools.push(Pool { x: along(p.x, wide) + long / 2.0, z: BEFORE - 30.0, r: (long * 0.62, 74.0), c: p.solid.gel.bright, much: 0.8 * there });
        }
        let rings: Vec<(f32, f32, f32)> = pills.iter().filter(|p| p.foot < 1.0).map(|p| (p.lands - EARLY, along(p.x + p.tall / 2.0, wide), 1.1)).collect();
        let sweep = |t: f32| lerp(-40.0, 660.0, span(t, 1.15, 0.8));
        over(&mut self.floor, s, air.bare, &wet, t, (40.0, CORNER), &mut |s, eye, now, under| {
            let left = if under { left - EARLY } else { left };
            let draw = |s: &mut Stage| pills.iter().for_each(|p| p.stand(s, eye, now, left, sweep(now)));
            // For most of the time there they only stand.
            if now < 2.0 || left < 1.2 || air.bare > 0.0 {
                return draw(s);
            }
            let kept = &mut stood[usize::from(under)];
            if kept.as_ref().is_none_or(|k| !k.fits(s)) {
                *kept = Some(Kept::new(s, &draw));
            }
            if let Some(k) = kept {
                k.lay(s);
            }
        });
        self.lands(air, t, &rings);
    }

}

// --- What it's all about, at its end ---------------------------------------------------------------------------------------------------------

/// A line of a song's that stands by itself, its foot `foot` over the floor: poured, or as good as cut out of card.
struct Line {
    poured: Option<Solid>,
    path: Path,
    gel: Option<Gel>,
    cap: f32,
    foot: f32,
    lands: f32,
}

/// Where they stand, how far that's turned to the picture beside them, and how much room there is.
const NOTES: V3 = [28.0, 0.0, -40.0];
const NOTES_TURN: f32 = 0.10;
const NOTES_WIDE: f32 = 204.0;
/// The pill the stars are on, how tall it is, and how big one of them is by that, from its middle.
const RATED: f32 = 38.0;
const STAR: f32 = 0.36;

/// The song's lines as they stand beside its picture: its name the biggest, at the top.
fn notes(lines: &Lines) -> Vec<Line> {
    let mut out: Vec<Line> = Vec::new();
    let mut foot = RATED + 13.0;
    let there = |s: &str| !s.trim().is_empty();
    for text in [lines.by, lines.source] {
        if there(text) {
            let (word, cap) = fitted(text, (10.5, 7.5), NOTES_WIDE, 0.0);
            out.push(Line { poured: None, path: word.path().moved(&Map::shift(0.0, -1.0)), gel: None, cap, foot, lands: 0.0 });
            foot += 19.0;
        }
    }
    foot += 6.0;
    if there(lines.artist) {
        let (word, cap) = fitted(lines.artist, (19.0, 9.0), NOTES_WIDE, 0.0);
        out.push(Line { poured: None, path: word.path().moved(&Map::shift(0.0, -1.0)), gel: Some(PINK), cap, foot, lands: 0.0 });
        foot += cap + 17.0;
    }
    if there(lines.title) {
        // As big as it goes, on as many lines as that takes.
        let mut cap = 46.0;
        let (words, cap) = loop {
            let words = lines_of(lines.title, NOTES_WIDE / cap, cap <= 13.0);
            let widest = words.iter().map(|w| w.wide).fold(0.1, f32::max);
            let fits = words.len() as f32 * cap * 1.46 < 132.0;
            if fits && widest * cap <= NOTES_WIDE + 0.5 || cap <= 13.0 {
                break (words, cap.min(NOTES_WIDE / widest));
            }
            cap -= 1.5;
        };
        for word in words.iter().take(8).rev() {
            out.push(Line { poured: None, path: word.path().moved(&Map::shift(0.0, -1.0)), gel: Some(SKY), cap, foot, lands: 0.0 });
            foot += cap * 1.46;
        }
    }
    for (i, l) in out.iter_mut().enumerate() {
        l.lands = 0.84 + i as f32 * 0.09;
    }
    out
}

impl WetFloor {
    /// The song's picture stands turned to one side, for all it is to stand beside it; and how many liked it. The floor's sure they all did.
    fn notes(&mut self, s: &mut Stage, lines: &Lines, t: f32, left: f32, air: &Air) {
        let key = [lines.title, lines.artist, lines.source, lines.by].join("\n");
        if self.props.notes.as_ref().is_none_or(|p| p.0 != key) {
            self.props.notes = Some((key, notes(lines)));
        }
        self.props.stars.get_or_insert_with(|| [Solid::new(Solid::pill(NOTES_WIDE / RATED), 0.20, RATED * 1.4, MILK), Solid::vessel(Path::star((0.0, 0.0), 1.17, 0.62, 5, -PI / 2.0), 0.16, 34.0, TANGERINE, 9.0)]);
        self.props.shot.take(s, (LINE * s.k).round() as usize);
        // They're poured before they're seen, one a picture, or all that's left of them when they're to be there.
        for l in self.props.notes.iter_mut().flat_map(|n| &mut n.1).filter(|l| l.poured.is_none()) {
            if let Some(gel) = l.gel {
                l.poured = Some(Solid::new(l.path.clone(), 0.08, l.cap * 1.3, gel));
                if t < 0.15 {
                    break;
                }
            }
        }
        let Props { notes: Some((_, notes)), stars: Some([rated, star]), shot, .. } = &self.props else { return };
        let wide = s.wide();
        let all = t + left;
        // It goes on turning for as long as it stands there, slowly.
        let turns = smooth(span(t, 0.0, 0.85)) * smooth(span(left, 0.0, 0.70));
        let drift = lerp(-42.0, 26.0, span(t, 0.0, all.max(1.0)));
        let level = Cam::level(drift, 0.0, 640.0, name_line(false));
        let cam = Cam::home(LINE).towards(level, turns);
        let beat = air.beat.clamp(0.3, 1.2);
        let mut wet = Wet::default();
        let ago = |lands: f32| t + EARLY - lands;
        for x in [0.12, 0.88] {
            wet.rings.push(Ring { x: NOTES[0] + x * NOTES_WIDE, z: NOTES[2], ago: ago(0.72), hard: 0.85 });
        }
        let lit = smooth(span(t + EARLY, 0.66, 0.4)) * smooth(span(left - EARLY, 0.7, 0.4));
        wet.pools.push(Pool { x: NOTES[0] + NOTES_WIDE / 2.0, z: NOTES[2] - 40.0, r: (130.0, 90.0), c: TANGERINE.bright, much: 0.7 * lit });
        shoot(&mut self.floor, s, &cam, t, &wet, &mut |s, eye, now, under| {
            let at = [lerp(0.0, -128.0, turns), 0.0, lerp(0.0, 92.0, turns)];
            shot.paste(s, &eye.card(at, [0.0, -0.50 * turns, 0.0], lerp(1.0, 0.55, turns)), [-wide / 2.0, -LINE, wide, LINE], 12.0, (-9999.0, 9999.0), 1.0);
            let goes = |i: usize| 0.74 + i as f32 * 0.05;
            let up = |t: f32, lands: f32, i: usize| {
                let off = goes(i) - (all - t);
                if off > 0.0 { Some(HIGH * (off / FALL).powi(2) + 0.6).filter(|up| *up < HIGH) } else { drops(t, lands) }
            };
            let turn = [0.0, NOTES_TURN, 0.0];
            // Along the plane they're all in.
            let place = |x: f32, y: f32| { let d = turned([x, 0.0, 0.0], turn); [NOTES[0] + d[0], -y, NOTES[2] + d[2]] };
            if let Some(h) = up(now, 0.72, 0) {
                let over = |t: f32| up(t, 0.72, 0).unwrap_or(HIGH);
                rated.come(s, eye, (now, h), 0.5, DULL, |t| (place(0.0, over(t)), turn, RATED));
                // They're gone from sight till it's as good as down, going as fast as it does.
                for i in (0..5).filter(|_| h < 40.0) {
                    // One a beat, and the last only as they're about to go; but for the floor.
                    let begins = if i == 4 { all - 1.9 } else { 1.9 + i as f32 * beat };
                    let full = if under { 1.0 } else { smooth(span(now, begins, 0.22)) };
                    let at = place(NOTES_WIDE / 2.0 + (i as f32 - 2.0) * RATED * 0.90, h + RATED * 0.5);
                    // Each is a little before what it's on.
                    star.stand(s, eye, ([at[0], at[1], at[2] - 5.0], turn, RATED * STAR), 0.3, Shine { along: lerp(-1.3, 1.3, full), ..DULL });
                }
            }
            for (i, l) in notes.iter().enumerate() {
                let Some(h) = up(now, l.lands, i) else { continue };
                let at = |t: f32| (place(0.0, l.foot + up(t, l.lands, i).unwrap_or(HIGH)), turn, l.cap);
                match &l.poured {
                    Some(solid) => solid.come(s, eye, (now, h), 0.34, Shine { sweep: lerp(-60.0, NOTES_WIDE + 60.0, span(now, 2.0, 0.9)) / l.cap, ..DULL }, at),
                    None => {
                        let ink = l.gel.map_or(SLATE, |g| g.base);
                        let card = |t: f32| { let (at, turn, scale) = at(t); eye.card(at, turn, scale) };
                        if h > 0.5 { s.moving(&l.path, now, card, ink) } else { s.fill(&l.path, &card(now), ink) }
                    }
                }
            }
        });
    }
}

// --- Something true --------------------------------------------------------------------------------------------------------------------------

/// What's said, on a card that stands on its own point.
struct Bubble {
    solid: Solid,
    /// The button its "i" is on.
    button: Solid,
    lines: Vec<Rc<Word>>,
    cap: f32,
    /// Where its point is in the picture; and where its left, its top and its foot are from there.
    x: f32,
    from: f32,
    top: f32,
    foot: f32,
    /// How far on it was when last drawn, to know when it's begun again.
    t: f32,
}

impl Bubble {
    fn new(text: &str, gel: Gel) -> Bubble {
        const WIDE: f32 = 372.0;
        const POINT: f32 = 24.0;
        let mut cap = 12.5;
        let lines = loop {
            let lines = lines_of(text, (WIDE - 100.0) / cap, cap <= 7.5);
            let fits = lines.len() <= 4 && lines.iter().all(|w| w.wide * cap <= WIDE - 90.0);
            if fits || cap <= 7.5 {
                break lines;
            }
            cap -= 0.5;
        };
        let widest = lines.iter().map(|w| w.wide).fold(0.1, f32::max);
        let cap = cap.min((WIDE - 90.0) / widest);
        let wide = (widest * cap + 98.0).max(150.0);
        let tall = (lines.len().max(1) as f32 * cap * 1.78 + 26.0).max(70.0);
        let (l, r, foot, top) = (-74.0, wide - 74.0, -POINT, -POINT - tall);
        const R: f32 = 21.0;
        let path = Path::svg(&format!(
            "M{} {top}H{}A{R} {R} 0 0 1 {r} {}V{}A{R} {R} 0 0 1 {} {foot}H20C12 {foot} 8 -8 2 -1.5A2.6 2.6 0 0 1 -2 -1.5C-5 -8 -7 {foot} -14 {foot}H{}A{R} {R} 0 0 1 {l} {}V{}A{R} {R} 0 0 1 {} {top}Z",
            l + R,
            r - R,
            top + R,
            foot - R,
            r - R,
            l + R,
            foot - R,
            top + R,
            l + R
        ));
        Bubble { solid: Solid::new(path, 7.0, 1.12, PAPER), button: Solid::new(Path::circle((0.0, 0.0), 1.0), 0.26, 32.0, gel), lines, cap, x: 0.0, from: l, top, foot, t: 0.0 }
    }

    /// Stands it where it hides the least of anybody's face.
    fn stand_clear(&mut self, heads: &[(P, f32)]) {
        let [l, _, r, _] = self.solid.path.bounds();
        let hides = |x: f32| -> f32 {
            let of = |((hx, hy), across): &(P, f32)| {
                // They're as much higher in the picture as its foot's cut off.
                let (hy, half) = (hy - CUT, across * 0.62);
                let over = |a: f32, b: f32, c: f32, d: f32| (b.min(d) - a.max(c)).max(0.0);
                over(x + l, x + r, hx - half, hx + half) * over(LINE + self.top, LINE + self.foot, hy - half, hy + half)
            };
            heads.iter().map(of).sum::<f32>() + (x + l - 48.0) * 0.4
        };
        let (from, to) = (47.0 - l, (CORNER - 8.0 - r).max(47.0 - l));
        self.x = (0..=16).map(|i| lerp(from, to, i as f32 / 16.0)).min_by(|a, b| hides(*a).total_cmp(&hides(*b))).unwrap_or(from);
    }
}

impl WetFloor {
    /// Something true, balanced on its point; it's the beat that it's balancing on.
    fn says(&mut self, s: &mut Stage, text: &str, t: f32, left: f32, air: &Air) {
        let wide = s.wide();
        if text.trim().is_empty() {
            return;
        }
        let gel = GELS[(air.chance(81) * 4.0) as usize % 4];
        if self.props.bubble.as_ref().is_none_or(|b| b.0 != text || b.1.button.gel != gel || t < b.1.t - 0.5) {
            let mut b = match self.props.bubble.take() {
                Some(b) if b.0 == text && b.1.button.gel == gel => b.1,
                _ => Bubble::new(text, gel),
            };
            b.stand_clear(air.heads);
            self.props.bubble = Some((text.to_string(), b));
        }
        let Props { bubble: Some((_, b)), .. } = &mut self.props else { return };
        b.t = t;
        let b = &*b;
        const LANDS: f32 = 0.26;
        const GOES: f32 = 0.24;
        let all = t + left;
        let up = |t: f32| {
            let off = GOES - (all - t);
            if off > 0.0 { Some(HIGH * (off / FALL).powi(2) + 0.6).filter(|up| *up < HIGH) } else { drops(t, LANDS) }
        };
        let phase = (air.cue.beat % 64) as f32 + air.cue.far;
        let lean = |t: f32, ahead: f32| {
            let on = smooth(span(t, LANDS + 0.10, 0.8)) * smooth(span(all - t, GOES, 0.3));
            // It tips a good way as it finds its balance, and then only with the beat.
            let found = 0.075 * (-(t - LANDS - 0.1).max(0.0) * 1.7).exp() * ((t - LANDS - 0.1) * 5.4).sin();
            on * (found + 0.020 * ((phase + ahead / air.beat.max(0.2)) * PI).sin())
        };
        let x = along(b.x, wide);
        let there = if up(t + EARLY).is_some_and(|up| up < 0.5) { 1.0 } else { 0.0 };
        let wet = Wet { rings: self.rings.clone(), pools: vec![Pool { x, z: BEFORE - 10.0, r: (90.0, 60.0), c: SKY.bright, much: 0.6 * there }] };
        let scale = 1.0 / NEAR;
        let (from, to) = (b.x + b.from - 24.0, b.x + b.solid.path.bounds()[2] + 24.0);
        over(&mut self.floor, s, air.bare, &wet, t, (from, to.min(CORNER)), &mut |s, eye, now, under| {
            let Some(h) = up(now) else { return };
            let turn = [0.0, 0.0, lean(now, if under { EARLY } else { 0.0 })];
            let at = |t: f32| ([x, -up(t).unwrap_or(HIGH), BEFORE], turn, scale);
            b.solid.come(s, eye, (now, h), 15.0, Shine { sweep: lerp(-140.0, 420.0, span(now, 0.9, 0.7)), ..DULL }, at);
            if h > 0.5 {
                return;
            }
            let card = eye.card([x, 0.0, BEFORE - 0.5], turn, scale);
            // It's in the know: a button, with an "i" on it.
            const R: f32 = 24.0;
            let (ox, oy) = (b.from + 41.0, (b.top + b.foot) / 2.0);
            let o = turned([ox * scale, oy * scale, 0.0], turn);
            b.button.stand(s, eye, ([x + o[0], o[1], BEFORE - 0.4], turn, R * scale), 0.02, DULL);
            let i = Path::circle((ox, oy - 9.6), 3.9).and(Path::round(ox - 3.4, oy - 3.4, 6.8, 17.0, 1.6));
            s.fill(&i.moved(&Map::shift(0.0, -1.0)), &card, gel.deep);
            s.fill(&i, &card, WHITE);
            let step = b.cap * 1.78;
            let first = (b.top + b.foot) / 2.0 - (b.lines.len() as f32 * step - (step - b.cap)) / 2.0;
            let mut words = Path::default();
            for (i, w) in b.lines.iter().enumerate() {
                words = words.and(w.path().moved(&put(b.from + 78.0, first + i as f32 * step, b.cap, 0.0)));
            }
            s.fill(&words, &card, SLATE);
        });
        self.lands(air, t, &[(LANDS - EARLY, x, 1.2)]);
    }
}

// --- The corner ------------------------------------------------------------------------------------------------------------------------------

impl WetFloor {
    /// The name, small, as full as the song's loud. The floor knows how loud it is; the name's fourteen frames behind.
    fn corner(&mut self, s: &mut Stage, much: f32, air: &Air) {
        if much <= 0.0 {
            return;
        }
        let now = air.cue.t;
        self.loud.retain(|(at, ..)| (0.0..1.0).contains(&(now - at)));
        if self.loud.last().is_none_or(|l| l.0 < now) {
            self.loud.push((now, air.cue.loud, air.cue.kick));
        }
        let late = self.loud.iter().rev().find(|l| now - l.0 >= f64::from(EARLY)).or(self.loud.first()).map_or(0.0, |l| l.1);
        let hard = self.loud.iter().map(|l| l.2).fold(0.0, f32::max);
        const SIZE: f32 = 37.0;
        let name = self.props.little.get_or_insert_with(|| Name::new(SIZE * 1.5, true));
        let wide = s.wide();
        // The star's what's furthest to the right, and it's to be in title safe.
        let middle = wide - safe::title(640, 480).x as f32 - 1.49 * SIZE;
        // In the floor it hops before the kick that makes it.
        let next = (air.cue.far + EARLY / air.beat.max(0.2)).fract();
        let hops = |under: bool| 5.0 * if under { (-next * 5.0).exp() * hard } else { air.cue.kick };
        let bare = smooth(air.bare);
        let x = along(middle, wide);
        let live = air.cue.loud;
        let pools = vec![Pool { x, z: BEFORE - 20.0, r: (62.0, 50.0), c: mix(SKY.bright, PINK.bright, 0.5), much: 0.6 * smooth(much) * live }];
        let wet = Wet { rings: self.rings.clone(), pools };
        over(&mut self.floor, s, air.bare, &wet, 0.0, (CORNER, wide), &mut |s, eye, _, under| {
            let k = if under { much * 2.0 } else { much * 2.0 - 1.0 };
            if k <= 0.0 {
                return;
            }
            let up = HIGH * (1.0 - k.min(1.0).powi(2)) + hops(under) + bare * 42.0;
            let at: V3 = [x, -up / NEAR, BEFORE];
            let size = SIZE / NEAR;
            // A little of it's always in there.
            let level = (0.20 + 0.9 * if under { live } else { late }).min(1.0) * LEG;
            for i in [3, 2, 1, 0] {
                let Some(part) = name.parts.get(i) else { continue };
                part.stand(s, eye, (at, [0.0; 3], size), THICK * 0.55, Shine { full: level + part.foot, ..DULL });
            }
            if !under {
                name.beta(s, eye, at, size, 1.0, 0.0);
            }
        });
    }
}

// --- Stopped ---------------------------------------------------------------------------------------------------------------------------------

/// How much of the page there is over a picture that's stopped.
const HUSH: f32 = 0.78;

impl WetFloor {
    /// Two bars stand on the floor, for it's stopped, and the picture stands back. In the floor it's playing already.
    fn stopped(&mut self, s: &mut Stage, text: &str) {
        let line = (LINE * s.k).round() as usize;
        self.props.shot.take(s, line);
        self.props.shot.hush(HUSH);
        self.props.keys.get_or_insert_with(|| {
            // Play's as tall as they are, and its corners as round.
            let play = Path::svg("M-1.36 -2.72V-.28C-1.36 -.06 -1.14 .06 -.94 -.06L1.16 -1.24C1.38 -1.36 1.38 -1.64 1.16 -1.76L-.94 -2.94C-1.14 -3.06 -1.36 -2.94 -1.36 -2.72Z");
            let of = |path: Path, gel: Gel| Solid::new(path, 0.13, 64.0, gel);
            [of(Path::round(-0.5, -3.0, 1.0, 3.0, 0.20), SKY), of(play, LIME)]
        });
        let Props { keys: Some([bar, play]), shot, .. } = &self.props else { return };
        if s.small() {
            // It has only what's done to the picture.
            return shoot(&mut self.floor, s, &Cam::home(LINE), 0.0, &Wet::default(), &mut |s, eye, _, _| stand_shot(s, eye, shot, LINE, (-9999.0, 9999.0)));
        }
        const EACH: f32 = 62.0;
        const TALLER: f32 = 48.0;
        let wide = s.wide();
        let cam = Cam::level(-64.0, 0.0, 640.0, 282.0);
        let wet = Wet { rings: vec![Ring { x: 0.0, z: 0.0, ago: 0.55, hard: 0.9 }], pools: vec![Pool { x: 0.0, z: -30.0, r: (210.0, 130.0), c: LIME.bright, much: 0.85 }] };
        // What it says is on a pill that lies across them both.
        let (word, cap) = fitted(text, (23.0, 10.0), 420.0, 0.05);
        let long = (word.wide * cap + TALLER * 1.3).max(EACH * 3.3) / TALLER;
        let pill = Solid::new(Solid::pill(long), 0.30, TALLER * 1.25, TANGERINE);
        shoot(&mut self.floor, s, &cam, 0.0, &wet, &mut |s, eye, _, under| {
            // It's as wide as the picture is, and a little more, for how it's turned.
            shot.paste(s, &eye.card([20.0, 0.0, 120.0], [0.0; 3], 1.32), [-wide / 2.0, -LINE, wide, LINE], 0.0, (-9999.0, 9999.0), 1.0);
            if under {
                return play.stand(s, eye, ([0.16 * EACH, 0.0, -20.0], [0.0; 3], EACH), 0.8, DULL);
            }
            for x in [-0.94, 0.94] {
                bar.stand(s, eye, ([x * EACH, 0.0, -20.0], [0.0; 3], EACH), 0.8, DULL);
            }
            let at: V3 = [-long * TALLER / 2.0, -3.0 * EACH, -24.0];
            pill.stand(s, eye, (at, [0.0; 3], TALLER), 0.9, DULL);
            let cap = cap / TALLER;
            let place = |down: f32| put((long - word.wide * cap) / 2.0, -0.5 - cap / 2.0 + down, cap, 0.0);
            let card = eye.card([at[0], at[1], at[2] - 0.5], [0.0; 3], TALLER);
            s.fill(&word.path().moved(&place(-0.03)), &card, faint(TANGERINE.deep, 0.7));
            s.fill(&word.path().moved(&place(0.015)), &card, WHITE);
        });
    }
}
