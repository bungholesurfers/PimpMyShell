//! Latewood: Ottilie Grubb's show printing. Wood type, two inks, petrol and then red; and the red's always late.
//!
//! Her rules:
//!
//! - there are two inks and three papers: canary, mint and sugar blue. Where one ink's over the other they multiply, and that third color is all
//!   the others she has;
//! - the petrol's printed first. The red comes five frames after it, or later, and it's three units off;
//! - a line's as wide as the sheet has room for, and however tall that makes it. What's too short for that has a rule on either side;
//! - she has two of each letter in a drawer. A line's third is out of the next one;
//! - nothing's drawn on: it's inked, it's hit, and it's there. What moves does because it's another sheet, or because it's fallen;
//! - it's wood and iron and paper, and it weighs what they weigh.
//!
//! A video's a two-color engraving on canary, a sixth of a second late in its red: what's still fits, what dances comes apart, and each kick
//! knocks it out of register some other way. While it's paused the red catches up. The four idents are a pile of bills with a hand on them that
//! only moves because there's another; a page of type, dropped; a sheet that's been under everything there was to print; and the end of a log
//! with a ring for each of the last beats, as wide as it was loud.
//!
//! What a bill, a card or a page is made of is made once and kept, and what's to come is made a little at a time before it's wanted.
use std::f32::consts::{PI, TAU};
use std::sync::OnceLock;

use super::super::house::{Air, House, Lines, Mark, Span};
use super::super::look::cast_for;
use crate::feed::fonts::{CONDENSED, Cast, Cut, NORMAL};
use crate::feed::motion::ease::{chance, lerp, rung, smooth, span};
use crate::feed::motion::ink::{Card, Eye, Path, Place, V3, put, turned};
use crate::feed::motion::letters::{in_order, word};
use crate::feed::motion::relief::{Finish, Relief, Spot};
use crate::feed::motion::sheet::{Sheet, clouds};
use crate::feed::motion::{How, Stage, faint, lit};
use crate::feed::pic::{Rgb, mix};
use crate::feed::shape::{Map, P};
use crate::lang::ph1 as t;

/// An ink: how much of each of the paper's red, green and blue comes back through it, and what it has of its own.
#[derive(Clone, Copy)]
struct Ink {
    through: [f32; 3],
    body: [f32; 3],
}

const PETROL: Ink = Ink { through: [0.02, 0.10, 0.10], body: [0.010, 0.100, 0.165] };
const RED: Ink = Ink { through: [0.46, 0.04, 0.03], body: [0.46, 0.105, 0.045] };

/// What she prints on.
const CANARY: Rgb = [248, 208, 52];
const MINT: Rgb = [178, 220, 190];
const SUGAR: Rgb = [146, 176, 198];

/// The name, in her biggest letters: a capital's 1 tall. Its p and its H are printed first; its 1 and the drop in the p's eye are red.
struct Name {
    p: Path,
    h: Path,
    one: Path,
    drop: Path,
}

/// How wide it is.
const WIDE: f32 = 2.56;

fn name() -> &'static Name {
    static NAME: OnceLock<Name> = OnceLock::new();
    NAME.get_or_init(|| {
        let drop = Path::svg("M.555 .345C.60 .47 .705 .56 .705 .685A.15 .15 0 0 1 .405 .685C.405 .56 .51 .47 .555 .345Z");
        let mut p = Path::svg("M0 .24H.54A.38 .38 0 0 1 .54 1H.39V1.16C.39 1.19 .41 1.21 .44 1.21H.50V1.36H0V1.21H.04C.07 1.21 .09 1.19 .09 1.16V.44C.09 .41 .07 .39 .04 .39H0Z");
        p.runs.extend(drop.runs.iter().map(|run| run.iter().rev().copied().collect::<Vec<P>>()));
        let h = Path::svg("M0 0H.48V.15H.44C.41 .15 .39 .17 .39 .20V.40H.67V.20C.67 .17 .65 .15 .62 .15H.58V0H1.06V.15H1.02C.99 .15 .97 .17 .97 .20V.80C.97 .83 .99 .85 1.02 .85H1.06V1H.58V.85H.62C.65 .85 .67 .83 .67 .80V.62H.39V.80C.39 .83 .41 .85 .44 .85H.48V1H0V.85H.04C.07 .85 .09 .83 .09 .80V.20C.09 .17 .07 .15 .04 .15H0Z").moved(&Map::shift(0.98, 0.0));
        let one = Path::svg("M.52 0H.30C.27 .11 .16 .195 0 .20V.36H.20V.80C.20 .83 .18 .85 .15 .85H.04V1H.68V.85H.57C.54 .85 .52 .83 .52 .80Z").moved(&Map::shift(1.88, 0.0));
        // It goes round the way the others do, for two of them to be filled as one.
        let one = Path { runs: one.runs.into_iter().map(|run| run.into_iter().rev().collect()).collect() };
        Name { p, h, one, drop }
    })
}

// --- Letters ----------------------------------------------------------------------------------------------------------------------------------

static IMPACT: Cast = Cast { role: "Latewood's first drawer", cuts: &[Cut::new("Impact", 400, CONDENSED), Cut::new("Impact", 400, NORMAL), Cut::new("Arial", 900, NORMAL)], track: 0.0 };
static FRANKLIN: Cast = Cast { role: "Latewood's second drawer", cuts: &[Cut::new("Franklin Gothic", 400, NORMAL), Cut::new("Franklin Gothic Medium", 400, NORMAL), Cut::new("Arial", 700, NORMAL)], track: 0.0 };
static GEORGIA: Cast = Cast { role: "Latewood's third drawer", cuts: &[Cut::new("Georgia", 700, NORMAL), Cut::new("Times New Roman", 700, NORMAL)], track: 0.0 };
static BAHN: Cast = Cast { role: "Latewood's last drawer", cuts: &[Cut::new("Bahnschrift", 700, CONDENSED), Cut::new("Arial", 700, NORMAL)], track: 0.0 };
static DRAWERS: [&Cast; 4] = [&IMPACT, &FRANKLIN, &GEORGIA, &BAHN];

/// `text` in capitals out of the `n`th drawer. She has two of each letter there: a line's third comes out of the next.
fn set(n: usize, text: &str) -> (Path, f32) {
    let text = text.to_uppercase();
    let cast = cast_for(&text, DRAWERS[n % 4]);
    let whole = word(cast, &text, 0.02);
    if !std::ptr::eq(cast, DRAWERS[n % 4]) {
        return (whole.path(), whole.wide);
    }
    let (mut out, mut push) = (Path::default(), 0.0);
    let chars: Vec<char> = in_order(&text).chars().filter(|c| !c.is_whitespace()).collect();
    if chars.len() != whole.letters.len() {
        return (whole.path(), whole.wide);
    }
    for (i, l) in whole.letters.iter().enumerate() {
        let had = chars[..i].iter().filter(|c| **c == chars[i]).count();
        let other = (had >= 2 && chars[i].is_alphabetic()).then(|| word(DRAWERS[(n + had / 2) % 4], chars[i].encode_utf8(&mut [0; 4]), 0.0));
        match other.as_ref().and_then(|w| w.letters.first()) {
            Some(o) => {
                out = out.and(o.path.moved(&Map::shift(l.x + push + o.x, 0.0)));
                push += o.wide - l.wide;
            }
            None => out = out.and(l.path.moved(&Map::shift(l.x + push, 0.0))),
        }
    }
    (out, whole.wide + push)
}

// --- The press --------------------------------------------------------------------------------------------------------------------------------

/// How wide a row of `takes` is: 256 of it, and the first few again.
const ROW: usize = 260;

/// How ink takes on paper, and what paper's like, 256 by 256 and the same past its edges: how much of the ink's missing there, 0 to 255, and how
/// much light the paper gives back, of 256.
fn takes() -> &'static [[u8; 4]] {
    static TILE: OnceLock<Vec<[u8; 4]>> = OnceLock::new();
    TILE.get_or_init(|| {
        let cloud = |x: usize, y: usize| clouds()[(y & 255) * 256 + (x & 255)];
        (0..ROW * 256)
            .map(|i| {
                let (x, y) = (i % ROW % 256, i / ROW);
                // Along the wood's grain it's a little thin; and where the wood's low, paper shows in specks.
                let grain = smooth((cloud(x + y / 61, y * 7 + 31) * 0.6 + cloud(x / 2 + 90, y * 3) * 0.4 - 0.52) * 5.0) * 30.0;
                let low = smooth((cloud(x * 2 + 40, y * 2 + 77) - 0.50) * 3.0);
                let speck = chance(x as u32 + 7, y as u32 + 900);
                let near = chance((x / 2) as u32 + 511, (y / 2) as u32 + 77);
                let bare = if speck > 1.0 - 0.05 * low - 0.003 { 170.0 } else if near > 1.0 - 0.03 * low { 90.0 } else { 0.0 };
                let kiss = (cloud(x + 200, y + 10) - 0.35).max(0.0) * 40.0;
                let fibre = cloud(x, y * 3 + 9) * 0.6 + cloud(x * 5, y + 90) * 0.4;
                let paper = 0.982 + (fibre - 0.5) * 0.05 + (chance(x as u32, y as u32 + 3000) - 0.5) * 0.035;
                [(grain + bare + kiss).min(235.0) as u8, (paper * 256.0).clamp(0.0, 255.0) as u8, 0, 0]
            })
            .collect()
    })
}

/// Where the next picture's inked up: a picture of its own, blue where there's paper and green where there's petrol; and another for the red.
struct Press {
    plates: Stage,
    reds: Stage,
    /// From which row to which it prints.
    rows: (usize, usize),
}

/// What a solid of `ink` comes to on `stock`.
fn printed(stock: Rgb, ink: Ink) -> Rgb {
    std::array::from_fn(|i| ((f32::from(stock[i]) / 255.0 * ink.through[i] + ink.body[i]).clamp(0.0, 1.0) * 255.0) as u8)
}

/// What there is to know of a pull that's the same for all of it: each ink's three colors, what each takes and what it gives, and the paper's.
struct Pull {
    less: [[u8; 4]; 2],
    body: [[u8; 4]; 2],
    fat: [i16; 2],
    stock: [u8; 4],
    fine: bool,
}

impl Press {
    fn new(w: usize, h: usize) -> Press {
        let mut press = Press { plates: Stage::new(w, h), reds: Stage::new(w, h), rows: (0, h) };
        press.clean();
        press
    }

    fn clean(&mut self) {
        self.plates.ground([0; 3]);
        self.reds.ground([0; 3]);
    }

    fn paper(&mut self, path: &Path, m: &impl Place) {
        self.plates.fill(path, m, [0, 0, 255]);
    }

    /// Paper under all of it.
    fn sheet(&mut self) {
        self.plates.ground([0, 0, 255]);
    }

    /// The first ink, on paper.
    fn first(&mut self, path: &Path, m: &impl Place) {
        self.plates.fill(path, m, [0, 255, 255]);
    }

    /// What's cut out of the wood again, for the paper to show.
    fn cut(&mut self, path: &Path, m: &impl Place) {
        self.plates.fill(path, m, [0, 0, 255]);
    }

    /// The first ink again, on whatever there is, paper or not.
    fn over(&mut self, path: &Path, m: &impl Place) {
        self.plates.fill(path, m, [0, 255, 0]);
    }

    fn red(&mut self, path: &Path, m: &impl Place) {
        self.reds.fill(path, m, [255, 0, 0]);
    }

    /// Printed, on `stock`, whose corner's at `from`; and it's clean again. `fat` is how much there is of each ink.
    fn pull(&mut self, s: &mut Stage, stock: Rgb, from: P, fat: [f32; 2]) {
        self.pulled(s, stock, from, fat);
        self.clean();
    }

    /// The same, and it's still inked up after.
    fn pulled(&self, s: &mut Stage, stock: Rgb, from: P, fat: [f32; 2]) {
        let (w, h) = (s.w.min(self.plates.w), s.h.min(self.plates.h));
        let of = |v: f32| (v * 255.0 + 0.5).clamp(0.0, 255.0) as u8;
        let four = |c: [f32; 3]| [of(c[2]), of(c[1]), of(c[0]), 0];
        let inks = [PETROL, RED];
        let pull = Pull {
            less: std::array::from_fn(|i| four(inks[i].through.map(|v| 1.0 - v))),
            body: std::array::from_fn(|i| four(inks[i].body)),
            fat: fat.map(|f| (f.clamp(0.0, 1.0) * 256.0) as i16),
            stock: [stock[2], stock[1], stock[0], 0],
            fine: !s.small(),
        };
        let (ox, oy) = ((-from.0 * s.k).round() as i64, (-from.1 * s.k).round() as i64);
        let tile = takes();
        let plates = self.plates.pixels().as_chunks::<4>().0;
        let reds = self.reds.pixels().as_chunks::<4>().0;
        let px = s.pixels_mut().as_chunks_mut::<4>().0;
        for y in self.rows.0..self.rows.1.min(h) {
            let rows = [plates, reds].map(|p| [&p[y * w..(y + 1) * w], &p[y.saturating_sub(1) * w..][..w], &p[(y + 1).min(h - 1) * w..][..w]]);
            let tile = &tile[(y as i64 + oy).rem_euclid(256) as usize * ROW..][..ROW];
            for (n, px) in px[y * w..(y + 1) * w].chunks_mut(4).enumerate() {
                let x = n * 4;
                let at = ((x as i64 + ox) & 255) as usize;
                let Some(grain) = tile[at..].first_chunk::<4>() else { continue };
                if x > 0 && x + 5 <= w && let Some(px) = px.first_chunk_mut::<4>() {
                    let four = |row: &'_ [[u8; 4]], x: usize| row.get(x..).and_then(|r| r.first_chunk::<4>().map(|r| r.as_ptr()));
                    if let [[Some(a), Some(b), Some(c)], [Some(d), Some(e), Some(f)]] = rows.map(|[here, up, down]| [four(here, x), four(up, x - 1), four(down, x + 1)]) {
                        // SAFETY: each is the first of four that are there.
                        unsafe { pull.four(px, [[a, b, c], [d, e, f]], grain) };
                    }
                    continue;
                }
                // At either end there's nothing past the edge to look at but the edge.
                let near = |row: &[[u8; 4]], by: i64| -> [[u8; 4]; 4] { std::array::from_fn(|i| row[((x + i) as i64 + by).clamp(0, w as i64 - 1) as usize]) };
                let mut some: [[u8; 4]; 4] = std::array::from_fn(|i| px.get(i).copied().unwrap_or_default());
                let ends = rows.map(|[here, up, down]| [near(here, 0), near(up, -1), near(down, 1)]);
                // SAFETY: as above.
                unsafe { pull.four(&mut some, [0, 1].map(|p| [0, 1, 2].map(|i| ends[p][i].as_ptr())), grain) };
                px.iter_mut().zip(some).for_each(|(p, v)| *p = v);
            }
        }
    }
}

impl Pull {
    /// Four pixels of it: what's inked up there, up and to the left of each, and down and to the right, in the first plates and in the red.
    ///
    /// # Safety
    /// Each of those is the first of four pixels.
    #[inline(always)]
    unsafe fn four(&self, px: &mut [[u8; 4]; 4], [plates, reds]: [[*const [u8; 4]; 3]; 2], grain: &[[u8; 4]; 4]) {
        use std::arch::x86_64::*;
        // SAFETY: SSE2 is every x86-64's, and each of these is sixteen bytes long, or four.
        unsafe {
            let load = |p: *const [u8; 4]| _mm_loadu_si128(p.cast());
            let one = |c: &[u8; 4]| _mm_unpacklo_epi8(_mm_set1_epi32(i32::from_le_bytes(*c)), _mm_setzero_si128());
            // One of a pixel's bytes, as all four.
            let all = |v: __m128i| {
                let v = _mm_or_si128(v, _mm_slli_epi32::<8>(v));
                _mm_or_si128(v, _mm_slli_epi32::<16>(v))
            };
            let zero = _mm_setzero_si128();
            let byte = _mm_set1_epi32(255);
            // The red goes where the first plates have nothing.
            let both = |i: usize| {
                let green = _mm_and_si128(load(plates[i]), _mm_set1_epi32(0xffff));
                _mm_or_si128(green, _mm_and_si128(load(reds[i]), _mm_set1_epi32(0xff_0000)))
            };
            let here = both(0);
            if _mm_movemask_epi8(_mm_cmpeq_epi32(here, zero)) == 0xffff {
                return;
            }
            let (up, down) = (both(1), both(2));
            let bare = _mm_or_si128(_mm_or_si128(here, up), down);
            if _mm_movemask_epi8(_mm_cmpeq_epi32(_mm_andnot_si128(byte, bare), zero)) == 0xffff && _mm_movemask_epi8(_mm_cmpeq_epi32(here, byte)) == 0xffff {
                // Nothing but paper, as most of it is.
                let light = if self.fine { all(_mm_and_si128(_mm_srli_epi32::<8>(load(grain.as_ptr())), byte)) } else { _mm_set1_epi8(-4) };
                let half = |light: __m128i| _mm_srli_epi16::<8>(_mm_mullo_epi16(light, one(&self.stock)));
                let v = _mm_packus_epi16(half(_mm_unpacklo_epi8(light, zero)), half(_mm_unpackhi_epi8(light, zero)));
                _mm_storeu_si128(px.as_mut_ptr().cast(), _mm_or_si128(v, _mm_set1_epi32(0xff00_0000u32 as i32)));
                return;
            }
            let (sheet, first, red) = (all(_mm_and_si128(here, byte)), all(_mm_and_si128(_mm_srli_epi32::<8>(here), byte)), all(_mm_and_si128(_mm_srli_epi32::<16>(here), byte)));
            let grain = load(grain.as_ptr());
            let (miss, light) = (all(_mm_and_si128(grain, byte)), all(_mm_and_si128(_mm_srli_epi32::<8>(grain), byte)));
            // It's only thin well inside of an edge: the edge itself is where the ink's squeezed out to.
            let inside = _mm_min_epu8(up, down);
            let inside = [all(_mm_and_si128(_mm_srli_epi32::<8>(inside), byte)), all(_mm_and_si128(_mm_srli_epi32::<16>(inside), byte))];
            let whole = _mm_set1_epi16(256);
            let part = |a: __m128i, b: __m128i| _mm_srli_epi16::<8>(_mm_mullo_epi16(a, b));
            let up_to = |a: __m128i| _mm_add_epi16(a, _mm_srli_epi16::<7>(a));
            let inks = [first, red];
            let any = [0, 1].map(|i| _mm_movemask_epi8(_mm_cmpeq_epi8(inks[i], zero)) != 0xffff);
            let on_paper = _mm_movemask_epi8(_mm_cmpeq_epi8(sheet, zero)) != 0xffff;
            // How much deeper there is up and to the left than down and to the right: it's pressed in, so that's lit, and the other's in shade.
            let ink = |v: __m128i| _mm_max_epu8(all(_mm_and_si128(_mm_srli_epi32::<8>(v), byte)), all(_mm_and_si128(_mm_srli_epi32::<16>(v), byte)));
            let (over, under) = (ink(up), ink(down));
            let was = load(px.as_ptr());
            let half = |lo: bool| {
                let wide = |v: __m128i| if lo { _mm_unpacklo_epi8(v, zero) } else { _mm_unpackhi_epi8(v, zero) };
                let mut v = wide(was);
                if on_paper {
                    let a = up_to(wide(sheet));
                    let light = if self.fine { wide(light) } else { _mm_set1_epi16(252) };
                    v = _mm_srli_epi16::<8>(_mm_add_epi16(_mm_mullo_epi16(v, _mm_sub_epi16(whole, a)), _mm_mullo_epi16(part(one(&self.stock), light), a)));
                }
                for i in 0..2 {
                    if any[i] {
                        let mut d = wide(inks[i]);
                        if self.fine {
                            d = part(d, _mm_sub_epi16(whole, part(wide(miss), wide(inside[i]))));
                        }
                        let d = up_to(part(d, _mm_set1_epi16(self.fat[i])));
                        v = _mm_add_epi16(_mm_sub_epi16(v, part(v, up_to(part(d, one(&self.less[i]))))), part(d, one(&self.body[i])));
                    }
                }
                if self.fine {
                    let dent = _mm_sub_epi16(wide(over), wide(under));
                    v = _mm_add_epi16(v, _mm_srai_epi16::<8>(_mm_mullo_epi16(dent, _mm_set1_epi16(28))));
                }
                v
            };
            let (lo, hi) = (half(true), half(false));
            _mm_storeu_si128(px.as_mut_ptr().cast(), _mm_or_si128(_mm_packus_epi16(lo, hi), _mm_set1_epi32(0xff00_0000u32 as i32)));
        }
    }
}

/// What's on top of the pile: whose it is, which sheet, and whether its red's on it.
type OnTop = (u32, usize, bool);

pub(in super::super) struct Latewood {
    press: Option<Press>,
    /// The top of the pile, and what it looks like.
    lain: Option<(OnTop, Vec<[u8; 4]>)>,
    page: Option<Page>,
    plates: Plates,
    /// What the two inks come to on what a video's printed on.
    mixes: Option<Vec<[u8; 4]>>,
    /// The job that's up, a song's lines or a fact.
    job: Option<Bill>,
    waste: Option<Waste>,
    log: Option<Log>,
    /// How loud each of the last beats was, and how loud it was from the bottom to the top.
    beats: Vec<(u32, f32, [f32; 8])>,
    pasted: Pasted,
}

pub(in super::super) fn new() -> Latewood {
    Latewood { press: None, lain: None, page: None, plates: Plates::default(), mixes: None, job: None, waste: None, log: None, beats: Vec::new(), pasted: Pasted::default() }
}

/// The press, for pictures as big as this one.
fn press<'a>(press: &'a mut Option<Press>, s: &Stage) -> &'a mut Press {
    if press.as_ref().is_some_and(|p| p.plates.w != s.w || p.plates.h != s.h) {
        *press = None;
    }
    press.get_or_insert_with(|| Press::new(s.w, s.h))
}

/// How far off the red is, wherever it is.
const OFF: Map = Map([1.0, 0.0, 3.0, 0.0, 1.0, -2.0]);
/// The name on a bill: where its capitals begin, and how tall they are.
#[derive(Clone, Copy)]
struct Stand {
    left: f32,
    top: f32,
    cap: f32,
}

/// Where that is: on a screen all of it's in title safe, however a bill lies and however far off the red is; and on a set, that's seen whole, it's
/// bigger.
const fn stand(small: bool) -> Stand {
    let (cap, top) = if small { (212.0, 92.0) } else { (192.0, 104.0) };
    Stand { left: (640.0 - WIDE * cap) / 2.0, top, cap }
}

impl Stand {
    fn map(self) -> Map {
        put(self.left, self.top, self.cap, 0.0)
    }

    /// The eye of the p.
    fn heart(self) -> P {
        (self.left + 0.555 * self.cap, self.top + 0.62 * self.cap)
    }
}

/// The bill every ident comes to, inked up: the name, and what the channel says set in beside the foot of its p, as far as the 1 goes.
fn poster(p: &mut Press, m: &Map, small: bool, red: bool) {
    let at = stand(small).map().then(*m);
    let name = name();
    p.first(&name.p, &at);
    p.first(&name.h, &at);
    if !small {
        motto(p, m, true, red);
    }
    if red {
        let off = if small { Map::ID } else { OFF };
        p.red(&name.one, &at.then(off));
        // Cut a little big, for none of the paper to show between it and the p. It does.
        p.red(&name.drop, &Map::scale(1.07, 1.07).about((0.555, 0.62)).then(at).then(off));
    }
}

/// What the channel says, beside the foot of the p: the petrol of it, the red of it, or both. A set has no room for it.
fn motto(p: &mut Press, m: &Map, petrol: bool, red: bool) {
    let words: Vec<&str> = t::MOTTO.t().splitn(2, ' ').collect();
    let (first, wide_first) = set(0, words[0]);
    let (second, wide_second) = set(0, words.get(1).unwrap_or(&""));
    const GAP: f32 = 0.24;
    let n = stand(false);
    let from = n.left + 0.60 * n.cap;
    let cap = ((n.left + WIDE * n.cap - from) / (wide_first + GAP + wide_second)).min(0.29 * n.cap);
    let top = n.top + 1.36 * n.cap - cap;
    if petrol {
        p.first(&first, &put(from, top, cap, 0.0).then(*m));
    }
    if red {
        p.red(&second, &put(from + (wide_first + GAP) * cap, top, cap, 0.0).then(*m).then(OFF));
    }
}

// --- The hand ---------------------------------------------------------------------------------------------------------------------------------

/// What she has a drawer of besides letters: a hand, cut in wood. This one's jointed, and there's a cut of it for whatever it's doing. It's
/// looked at from the palm's side with its fingers up, a left hand's; a hundred units is as wide as it is.
#[derive(Clone, Copy)]
struct Hand {
    /// Where its wrist is, which way its fingers point (0 is up, a quarter turn back is left), and how big it is.
    at: P,
    turn: f32,
    scale: f32,
    /// How far each finger's folded, the first one first, 0 to 1; and how far apart they are.
    folds: [f32; 4],
    spread: f32,
    /// Where the end of the thumb is.
    thumb: P,
}

impl Hand {
    /// `k` of the way from this to `other`.
    fn toward(&self, other: &Hand, k: f32) -> Hand {
        let two = |a: P, b: P| (lerp(a.0, b.0, k), lerp(a.1, b.1, k));
        Hand {
            at: two(self.at, other.at),
            turn: lerp(self.turn, other.turn, k),
            scale: lerp(self.scale, other.scale, k),
            folds: std::array::from_fn(|i| lerp(self.folds[i], other.folds[i], k)),
            spread: lerp(self.spread, other.spread, k),
            thumb: two(self.thumb, other.thumb),
        }
    }
}

/// A rounded length of something, thicker at one end or not.
#[derive(Clone, Copy)]
struct Slab {
    a: P,
    b: P,
    ra: f32,
    rb: f32,
}

impl Slab {
    /// Its outline, `more` out from it all round.
    fn path(&self, more: f32) -> Path {
        let (dx, dy) = (self.b.0 - self.a.0, self.b.1 - self.a.1);
        let far = dx.hypot(dy);
        let (ra, rb) = ((self.ra + more).max(0.1), (self.rb + more).max(0.1));
        if far < 0.5 {
            return Path::circle(self.a, ra.max(rb));
        }
        let along = dy.atan2(dx);
        let lean = ((ra - rb) / far).clamp(-0.95, 0.95).acos();
        let mut run = Vec::with_capacity(26);
        let end = |run: &mut Vec<P>, (x, y): P, r: f32, from: f32, to: f32| (0..=12).map(|i| lerp(from, to, i as f32 / 12.0)).for_each(|a| run.push((x + a.cos() * r, y + a.sin() * r)));
        end(&mut run, self.b, rb, along - lean, along + lean);
        end(&mut run, self.a, ra, along + lean, along + TAU - lean);
        Path::of(run)
    }
}

/// Each finger: where it grows from, how long its three joints are, how thick it is, and how far it leans when they're spread.
const FINGERS: [(P, [f32; 3], f32, f32); 4] =
    [((-35.0, -98.0), [38.0, 27.0, 21.0], 13.5, -0.20), ((-11.5, -104.0), [42.0, 30.0, 22.0], 14.0, -0.05), ((12.5, -101.0), [39.0, 28.0, 21.0], 13.2, 0.09), ((35.0, -91.0), [30.0, 21.0, 18.0], 11.5, 0.26)];

impl Hand {
    fn map(&self) -> Map {
        // It's cut with its thumb on the left, and a print's the other way round.
        Map::scale(-1.0, 1.0).then(put(self.at.0, self.at.1, self.scale, self.turn))
    }

    /// A finger's joints as they're seen: what's behind the fold in it, and what's come over in front of that.
    fn finger(&self, n: usize) -> (Vec<Slab>, Vec<Slab>) {
        let (root, long, thick, lean) = FINGERS[n];
        let fold = self.folds[n].clamp(0.0, 1.0);
        let lean = lean * self.spread;
        let (mut at, mut near, mut bent) = (root, 0.0f32, 0.0f32);
        let (mut behind, mut before) = (Vec::new(), Vec::new());
        for (i, (long, bends)) in long.into_iter().zip([1.50, 1.62, 0.95]).enumerate() {
            bent += bends * fold;
            let (up, out) = (bent.cos() * long, bent.sin() * long);
            let to = (at.0 + lean.sin() * up, at.1 - lean.cos() * up);
            let thin = 1.0 - 0.07 * i as f32;
            let slab = Slab { a: at, b: to, ra: thick * thin * (1.0 + near / 420.0), rb: thick * (thin - 0.07) * (1.0 + (near + out) / 420.0) };
            if bent > 1.75 { before.push(slab) } else { behind.push(slab) }
            (at, near) = (to, near + out);
        }
        (behind, before)
    }

    fn palm() -> [Slab; 5] {
        let to = |x: f32, y: f32, ra: f32, rb: f32, from: f32| Slab { a: (from, -14.0), b: (x, y), ra, rb };
        [to(-33.0, -92.0, 20.0, 17.0, -13.0), to(-11.0, -96.0, 20.0, 17.0, -6.0), to(12.0, -94.0, 20.0, 17.0, 6.0), to(33.0, -84.0, 20.0, 16.0, 13.0), Slab { a: (0.0, -14.0), b: (0.0, -44.0), ra: 28.0, rb: 36.0 }]
    }

    fn thumb(&self) -> [Slab; 2] {
        let root = (-26.0, -34.0);
        let (dx, dy) = (self.thumb.0 - root.0, self.thumb.1 - root.1);
        let far = dx.hypot(dy).max(1.0);
        // Its knuckle's a little out of the straight line, away from the palm.
        let knuckle = (root.0 + dx * 0.52 + dy / far * 7.0, root.1 + dy * 0.52 - dx / far * 7.0);
        [Slab { a: root, b: knuckle, ra: 19.0, rb: 13.5 }, Slab { a: knuckle, b: self.thumb, ra: 13.5, rb: 11.0 }]
    }

    /// It in ink: its lines in the first, and all of it flat in the red as it stood `then`.
    fn first(&self, p: &mut Press, m: &Map, small: bool) {
        let at = self.map().then(*m);
        let line = if small { 6.0 } else { 3.4 };
        // The light's from the top left of the sheet, however the hand's turned: a line's thicker on its far side.
        let away = {
            let back = at.inverse();
            let (o, to) = (back.at((0.0, 0.0)), back.at((1.0, 1.0)));
            let (x, y) = (to.0 - o.0, to.1 - o.1);
            let far = x.hypot(y).max(1e-6);
            (x / far, y / far)
        };
        let shade = |k: f32| Map::shift(-away.0 * k * 1.4, -away.1 * k * 1.4);
        let all = |p: &mut Press, slabs: &[Slab]| slabs.iter().for_each(|q| p.first(&q.path(line), &at));
        let clear = |p: &mut Press, slabs: &[Slab], by: f32| slabs.iter().for_each(|q| p.cut(&q.path(-0.4), &shade(by).then(at)));
        // Cut across the side the light isn't on: shorter and shorter lines towards both ends of it.
        let hatched = |p: &mut Press, q: &Slab, [from, to]: [f32; 2], deep: f32| {
            let (dx, dy) = (q.b.0 - q.a.0, q.b.1 - q.a.1);
            let far = dx.hypot(dy).max(1.0);
            let (ux, uy) = (dx / far, dy / far);
            let (nx, ny) = if -uy * away.0 + ux * away.1 > 0.0 { (-uy, ux) } else { (uy, -ux) };
            let n = (far * (to - from) / 6.2) as usize;
            let mut lines = Path::default();
            for i in 0..=n {
                let k = (i as f32 + 0.5) / (n as f32 + 1.0);
                let at = lerp(from, to, k);
                let r = lerp(q.ra, q.rb, at);
                let (x, y) = (q.a.0 + dx * at + nx * (r + 1.0), q.a.1 + dy * at + ny * (r + 1.0));
                let long = r * deep * (1.0 - 0.55 * (k * 2.0 - 1.0).powi(2)) * (0.86 + 0.28 * chance(i as u32, (q.ra * 40.0) as u32));
                lines = lines.and(Path::ribbon(&[(x, y), (x - nx * long + ux * long * 0.28, y - ny * long + uy * long * 0.28)], |k| lerp(3.2, 0.7, k)));
            }
            p.first(&lines, &at);
        };
        let line_of = |p: &mut Press, points: &[P], thick: f32| p.first(&Path::ribbon(points, |k| lerp(0.6, thick, (k * PI).sin())), &at);
        let palm = Hand::palm();
        all(p, &palm);
        let fingers: [(Vec<Slab>, Vec<Slab>); 4] = std::array::from_fn(|n| self.finger(n));
        for (behind, _) in &fingers {
            all(p, behind);
            clear(p, behind, 1.4);
        }
        clear(p, &palm, 1.4);
        if !small {
            if away.0 > 0.0 {
                hatched(p, &Slab { a: (17.0, -18.0), b: (37.0, -80.0), ra: 12.0, rb: 12.0 }, [0.0, 1.0], 2.0);
            }
            for (behind, before) in &fingers {
                let (root, last) = (behind.first(), behind.last());
                if before.is_empty() && let (Some(root), Some(last)) = (root, last) {
                    hatched(p, &Slab { a: root.a, b: last.b, ra: root.ra, rb: last.rb }, [0.10, 0.98], 0.95);
                    // Where it bends.
                    for q in behind.iter().take(2) {
                        let r = q.rb * 0.72;
                        line_of(p, &[(q.b.0 - r, q.b.1 - 1.0), (q.b.0, q.b.1 + 2.4), (q.b.0 + r, q.b.1 - 1.0)], 2.6);
                    }
                }
            }
            if self.folds[1] < 0.5 {
                // The lines of the palm: whatever they say.
                line_of(p, &[(-46.0, -76.0), (-30.0, -70.0), (-8.0, -62.0), (14.0, -52.0), (30.0, -38.0)], 3.0);
                line_of(p, &[(44.0, -72.0), (26.0, -66.0), (6.0, -72.0), (-10.0, -86.0)], 3.0);
                line_of(p, &[(-34.0, -74.0), (-14.0, -58.0), (-4.0, -40.0), (-4.0, -16.0)], 3.0);
            }
        }
        for (_, before) in &fingers {
            if let (Some(first), Some(last)) = (before.first(), before.last()) {
                all(p, before);
                clear(p, before, 1.4);
                if !small {
                    let whole = Slab { a: first.a, b: last.b, ra: first.ra, rb: last.rb };
                    hatched(p, &whole, [0.0, 1.0], 0.9);
                    // A nail.
                    let (x, y, r) = (last.b.0, last.b.1, last.rb * 0.56);
                    line_of(p, &[(x - r, y - r * 0.8), (x - r * 0.9, y + r * 0.5), (x, y + r), (x + r * 0.9, y + r * 0.5), (x + r, y - r * 0.8)], 2.4);
                }
            }
        }
        let thumb = self.thumb();
        all(p, &thumb);
        clear(p, &thumb, 1.4);
        if !small {
            hatched(p, &thumb[0], [0.05, 0.95], 0.8);
            hatched(p, &thumb[1], [0.0, 0.9], 0.8);
            // What's over the ball of it is the palm.
            let (x, y) = thumb[1].a;
            let (dx, dy) = (thumb[1].b.0 - x, thumb[1].b.1 - y);
            let far = dx.hypot(dy).max(1.0);
            let (nx, ny) = (-dy / far * 9.5, dx / far * 9.5);
            line_of(p, &[(x - nx, y - ny), (x - dx / far * 2.6, y - dy / far * 2.6), (x + nx, y + ny)], 2.6);
        }
        // The cuff, with its three buttons, and the sleeve it comes out of, solid.
        p.first(&Path::svg("M-51 9C-51 4 -47 1 -42 0C-14 -5 14 -5 42 0C47 1 51 4 51 9V52H-51Z"), &at);
        p.cut(&Path::svg("M-47 11C-47 7 -44 5 -40 4C-14 -1 14 -1 40 4C44 5 47 7 47 11V50H-47Z"), &shade(0.8).then(at));
        for x in [22.0, 32.0, 42.0] {
            p.first(&Path::circle((x - 4.0, 27.0), 3.6), &at);
        }
        if !small {
            line_of(p, &[(-46.0, 13.0), (0.0, 7.0), (46.0, 13.0)], 1.6);
        }
        p.first(&Path::svg("M-60 46C-30 40 30 40 60 46L74 420L-74 420Z"), &at);
    }

    fn red(&self, p: &mut Press, m: &Map) {
        let at = self.map().then(*m).then(OFF);
        for slab in Hand::palm().iter().chain(&self.thumb()) {
            p.red(&slab.path(1.0), &at);
        }
        for n in 0..4 {
            let (behind, before) = self.finger(n);
            behind.iter().chain(&before).for_each(|q| p.red(&q.path(1.0), &at));
        }
        for x in [-42.0, -14.0, 14.0, 42.0] {
            p.red(&Path::of(vec![(x - 4.5, 45.0), (x + 4.5, 45.0), (x * 1.24 + 5.5, 420.0), (x * 1.24 - 5.5, 420.0)]), &at);
        }
    }
}

// --- The Pile: a bill can't move, and a pile of them can ---------------------------------------------------------------------------------------

/// Frames of it before the cut, and all told; how many a sheet's there for; and when the last three are.
const PILE_CUT: f32 = 33.0;
const PILE_OVER: f32 = 97.0;
const EACH: f32 = 3.0;
const RAISED: usize = 16;
const PRINTED: f32 = 55.0;
const SHOVED: f32 = 84.0;
/// How many sheets there are by the end.
const SHEETS: usize = 18;

/// A sheet of the pile: its own middle's at 0, 0.
fn bill() -> Path {
    Path::rect(-330.0, -249.0, 660.0, 498.0)
}

/// How the `i`th sheet lies.
fn lies(air: &Air, i: usize) -> Map {
    let by = |k: u32| air.chance(300 + i as u32 * 4 + k) - 0.5;
    put(320.0 + by(0) * 12.0, 240.0 + by(1) * 9.0, 1.0, by(2) * 0.075)
}

/// The hand as it is on the `i`th sheet.
fn posed(air: &Air, i: usize, small: bool) -> Hand {
    let points = Hand { at: (412.0, 250.0), turn: -PI / 2.0, scale: 1.75, folds: [0.0, 1.0, 1.0, 1.0], spread: 0.0, thumb: (-20.0, -92.0) };
    let up = Hand { at: (318.0, 412.0), turn: 0.0, ..points };
    let open = Hand { folds: [0.0; 4], spread: 1.0, thumb: (-88.0, -86.0), ..up };
    let fist = Hand { folds: [1.0; 4], thumb: (6.0, -74.0), ..up };
    // As big as the name is, for its finger to stand where the 1's to be.
    let n = stand(small);
    let big = n.cap / 212.0;
    let one = Hand { at: (n.left + 2.24 * n.cap - 35.0 * (2.7 * big), n.top + 532.0 * big), scale: 2.7 * big, folds: [0.0, 1.0, 1.0, 1.0], thumb: (14.0, -66.0), ..up };
    let i = i as i32;
    match i {
        // It comes in from the right, too far, and points.
        ..4 => Hand { at: (points.at.0 + [170.0, -34.0, 10.0, 0.0][i.max(0) as usize], 250.0), ..points },
        4..12 => {
            let k = (i - 4) as usize;
            match (air.chance(311) * 4.0) as u32 {
                // It waves.
                0 => Hand { turn: [-0.75, -0.1, 0.30, 0.04, -0.28, 0.02, 0.30, 0.05][k], at: (318.0 + [70.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0][k], 412.0), ..points.toward(&open, [0.55, 1.0][k.min(1)]) },
                // It counts them in: one, two, three, four.
                1 => {
                    let n = k / 2 + 1;
                    let bob = if k % 2 == 0 { 14.0 } else { 0.0 };
                    Hand { folds: std::array::from_fn(|f| if f < n { 0.0 } else { 1.0 }), spread: 0.8, thumb: if n > 3 { (20.0, -58.0) } else { (14.0, -66.0) }, at: (318.0 + if k == 0 { 50.0 } else { 0.0 }, 412.0 + bob), turn: if k == 0 { -0.6 } else { 0.0 }, ..up }
                }
                // It wants you over here.
                2 => {
                    let fold = [0.15, 0.0, 0.42, 0.85, 0.30, 0.0, 0.42, 0.85][k];
                    Hand { folds: [fold, 1.0, 1.0, 1.0], thumb: (6.0, -70.0), turn: 0.16 - 0.9 * f32::from(u8::from(k == 0)), at: (300.0 + if k == 0 { 70.0 } else { 0.0 }, 418.0 - fold * 10.0), ..up }
                }
                // It snaps its fingers, twice.
                _ => {
                    let snapped = [false, false, false, true, true, false, false, true][k];
                    let ready = Hand { folds: [0.10, 0.36, 0.72, 0.86], spread: 0.3, thumb: (-18.0, -140.0), turn: if k == 0 { -0.6 } else { -0.10 }, ..up };
                    if snapped { Hand { folds: [0.06, 1.0, 0.95, 1.0], spread: 0.3, thumb: (-62.0, -112.0), turn: 0.10, at: (318.0, 396.0), ..up } } else { ready }
                }
            }
        }
        // A fist; and out of it, where the name wants a 1, there's one.
        12 => fist.toward(&one, 0.35),
        13 => Hand { folds: [1.0; 4], at: (one.at.0, one.at.1 + 30.0), ..one },
        14 => Hand { folds: [0.34, 1.0, 1.0, 1.0], ..one },
        15 => Hand { at: (one.at.0 - 3.0, one.at.1 - 16.0), ..one },
        _ => one,
    }
}

impl Latewood {
    fn pile(&mut self, s: &mut Stage, t: f32, air: &Air) {
        let f = t * 30.0 + PILE_CUT;
        let small = s.small();
        let stock = stock_of(air, 0);
        // Which sheet's on top, and how long it's been there.
        let (top, since) = if f >= PRINTED { (SHEETS - 1, f - PRINTED) } else { let i = ((f / EACH).max(0.0) as usize).min(RAISED); (i, f - i as f32 * EACH) };
        let gone = if f < SHOVED { 0.0 } else if f < SHOVED + 3.0 { 9.0 * smooth((f - SHOVED) / 3.0) } else { 9.0 - 30.0 * (f - SHOVED - 3.0) - 9.5 * (f - SHOVED - 3.0).powi(2) };
        // A sheet that's down is the same until there's another.
        let lies_still = gone == 0.0 && since >= 1.0;
        let on_it = (air.seed, top, top == SHEETS - 1 && since >= LATE);
        if let Some((_, px)) = self.lain.as_ref().filter(|(what, px)| lies_still && *what == on_it && px.len() == s.w * s.h) {
            return s.pixels_mut().as_chunks_mut::<4>().0.copy_from_slice(px);
        }
        let shove = Map::shift(gone, 0.0);
        let bill = bill();
        if gone != 0.0 {
            // It goes as one block, and all its edges are there to be counted.
            s.fill(&Path::rect(200.0, -249.0, 176.0, 520.0), &lies(air, 0).then(shove).then(Map::shift(22.0, 10.0)), faint([10, 14, 18], 0.34));
            let edge = Path::rect(300.0, -249.0, 30.0, 498.0);
            for i in 0..top {
                let down = (top - i) as f32;
                let m = lies(air, i).then(shove).then(Map::shift(down * 2.1, down * 0.5));
                s.fill(&edge, &m.then(Map::shift(1.0, 1.0)), lit(stock, -0.55));
                s.fill(&edge, &m, lit(stock, -0.05 - 0.13 * (i % 2) as f32));
            }
        } else {
            // Of what's under the top one there's an edge to be seen here and there.
            if top > 0 {
                s.ground(lit(stock, -0.10));
            }
            for i in top.saturating_sub(3)..top {
                let m = lies(air, i);
                for (x, y, w, h) in [(-330.0, -249.0, 660.0, 1.6), (-330.0, 247.4, 660.0, 1.6), (-330.0, -249.0, 1.6, 498.0), (328.4, -249.0, 1.6, 498.0)] {
                    s.fill(&Path::rect(x, y, w, h), &m, lit(stock, -0.45));
                }
            }
        }
        // For the first picture or two of it a sheet's still on its way down.
        let high = 1.0 - span(since, 0.0, 1.0);
        let m = if high > 0.0 { put(high * 7.0, -high * 12.0, 1.0 + 0.05 * high, high * 0.022).about((320.0, 240.0)) } else { Map::ID };
        let m = lies(air, top).then(m).then(shove);
        if top == 0 {
            s.fill(&bill, &m.then(Map::shift(16.0 * high, 22.0 * high)), faint([10, 14, 18], 0.42));
        }
        let p = press(&mut self.press, s);
        p.paper(&bill, &m);
        // What's on it is where it is on the picture when it's lying square.
        let on = Map::shift(-320.0, -240.0).then(m);
        if top == SHEETS - 1 {
            poster(p, &on, small, since >= LATE);
        } else {
            if top == RAISED {
                let at = stand(small).map().then(on);
                p.first(&name().p, &at);
                p.first(&name().h, &at);
            }
            posed(air, top, small).first(p, &on, small);
            if top > 0 {
                posed(air, top - 1, small).red(p, &on);
            }
        }
        if !small {
            let number = 1 + (air.chance(312) * 900.0) as usize + top;
            let (figures, wide) = set(1, &number.to_string());
            p.first(&figures, &put(572.0 - wide * 11.0, 411.0, 11.0, 0.0).then(on));
        }
        let from = m.at((-330.0, -249.0));
        // The ink's run down a little with every sheet, and then there's a fat one, when she's seen to it: the last two are.
        let fat = 1.0 - 0.045 * (top % 8) as f32;
        p.pull(s, stock, from, [fat, fat]);
        if lies_still {
            self.lain = Some((on_it, s.pixels().as_chunks::<4>().0.to_vec()));
        }
    }
}

// --- Pie: what printers call type that's been dropped -------------------------------------------------------------------------------------------

/// Frames of it: when the cut is and when it's over; when the last of the letters is in; each turn of the key; when a strip begins to creep out,
/// when it all goes, when the red's there, when one last piece falls, and when the cord does.
const PIE_CUT: f32 = 33.0;
const PIE_OVER: f32 = 101.0;
const LOCKED: f32 = 24.0;
const TURNS: [f32; 3] = [28.0, 35.0, 42.0];
const CREEPS: f32 = 45.0;
const FALLS: f32 = 52.0;
const REDDENS: f32 = 74.0;
const ONE_MORE: f32 = 80.0;
const CORD: f32 = 92.0;

const MAPLE: Rgb = [214, 164, 96];
/// The same, where nothing's ever been set in it.
const PALE: Rgb = [244, 218, 164];
const DARK_MAPLE: Rgb = [112, 68, 32];
const IRON: Rgb = [62, 66, 72];
const WET: Rgb = [11, 60, 72];
const VERMILION: Rgb = [228, 44, 18];
const CORD_COLOR: Rgb = [226, 210, 168];

/// How tall the capitals of the name are here, in wood, and how deep that is; and where the middle of it is.
const WOOD_CAP: f32 = 164.0;
const DEEP: f32 = 44.0;
/// Where the strip is that creeps.
const STRIP: P = (320.0, 424.0);
const HUNG: P = (320.0, 214.0);

/// What's on the face of a piece.
#[derive(Clone, Copy, PartialEq)]
enum On {
    Nothing,
    /// A letter of what the channel says, the `n`th from the right.
    Letter(usize),
    Star,
    RedStar,
    Fist,
    Rule,
    /// Iron: a side of the frame, or the wedge that locks it all.
    Bar,
    Wedge,
    /// What one of the name's three letters is set in, with its hole.
    Mount(usize),
}

/// A piece of a page of type: where it is, how big, and what's on it. The first there are lie furthest out.
#[derive(Clone, Copy)]
struct Piece {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    on: On,
    /// How it's nudged in: from which way, and in which frame it's there.
    from: P,
    there: f32,
}

/// Something cut right through a plank: its outline about the middle of the name, and what it's like on its inked face and its back.
struct Cutout {
    path: Path,
    bounds: [f32; 4],
    relief: Option<Relief>,
    face: Option<Sheet>,
    back: Option<Sheet>,
    /// How its sides go: where each begins and ends, and which way it faces.
    sides: Vec<(P, P, P)>,
}

/// What there is to be made of a page, a little of it at a time, for no picture to take long over it: a band of what a piece is made of; that
/// piece with what's on it, and with its letter in it, if it's a mount; a big letter's shape, its face and its back; and the last piece.
#[derive(Clone, Copy, PartialEq)]
enum Job {
    Ground(usize, usize),
    Piece(usize),
    Full(usize),
    Shape(usize),
    Front(usize),
    Back(usize),
    Last,
}

/// A page of type: its pieces, what each looks like once it's been made, and the big letters: the p, the H, the 1, and the drop.
struct Page {
    seed: u32,
    small: bool,
    pieces: Vec<Piece>,
    faces: Vec<Option<Sheet>>,
    cut: [Cutout; 4],
    /// The three mounts with their letters in them, and one more star, which is red.
    full: [Option<Sheet>; 3],
    last: Option<Sheet>,
    todo: Vec<(Job, f32)>,
    bench: Option<Stage>,
    /// All of it as it was last drawn standing still, and how far out it was then.
    kept: Vec<[u8; 4]>,
    kept_at: Option<[f32; 2]>,
}

/// A piece of wood: where in all the wood there is it's from, and how dark it is.
#[derive(Clone, Copy)]
struct Grain {
    from: P,
    ring: f32,
    color: Rgb,
}

impl Grain {
    fn new(who: u32, color: Rgb) -> Grain {
        let color = mix(mix(color, [250, 214, 150], chance(who, 4) * 0.5), [186, 124, 66], chance(who, 5) * 0.35);
        Grain { from: (chance(who, 1) * 256.0, chance(who, 2) * 256.0), ring: chance(who, 3) * 9.0, color }
    }

    /// What it's like at a place on it: its grain goes across.
    fn at(&self, x: f32, y: f32) -> Rgb {
        let (dx, dy) = self.from;
        let at = |x: f32, y: f32| clouds()[(y as i32 & 255) as usize * 256 + (x as i32 & 255) as usize];
        let slow = at(x * 0.22 + dx, y * 0.9 + dy);
        let line = ((y * 0.33 + slow * 11.0 + self.ring).fract() - 0.5).abs() * 2.0;
        let fine = at(x * 0.5 + dy, y * 5.0 + dx);
        mix(self.color, DARK_MAPLE, (0.12 + 0.36 * slow + 0.22 * line * line + 0.30 * (fine - 0.3)).clamp(0.0, 1.0) * 0.62)
    }
}

/// Ink that's still wet: there's a window in it.
fn wet(x: f32, y: f32) -> Rgb {
    let band = |from: f32, wide: f32| smooth(1.0 - ((x + y * 0.55 - from).abs() / wide));
    let gloss = (band(250.0, 46.0) + band(330.0, 14.0) * 0.7 + band(560.0, 60.0) * 0.8).min(1.0);
    let ripple = clouds()[((y as usize * 2) & 255) * 256 + (x as usize & 255)];
    mix(lit(WET, (ripple - 0.5) * 0.25), [138, 196, 200], gloss * (0.30 + 0.5 * ripple))
}

/// The page as this play has it: iron round it, wood furniture inside of that, and then the type. On a screen what the
/// channel says stops short of the furniture at the end of it, for all its letters to be in title safe.
fn page(seed: u32, small: bool) -> Vec<Piece> {
    let mut out: Vec<Piece> = Vec::new();
    let mut add = |x: f32, y: f32, w: f32, h: f32, on: On| {
        // From the nearest side of the picture.
        let (mx, my) = (x + w / 2.0, y + h / 2.0);
        let (l, r, u, d) = (mx, 640.0 - mx, my, 480.0 - my);
        let least = l.min(r).min(u).min(d);
        let from = if least == u { (0.0, -(y + h + 20.0)) } else if least == d { (0.0, 500.0 - y) } else if least == l { (-(x + w + 20.0), 0.0) } else { (660.0 - x, 0.0) };
        out.push(Piece { x, y, w, h, on, from, there: 0.0 });
    };
    let which = |k: u32| chance(seed, 400 + k);
    add(0.0, 0.0, 640.0, 24.0, On::Bar);
    add(0.0, 456.0, 640.0, 24.0, On::Bar);
    add(0.0, 24.0, 24.0, 432.0, On::Bar);
    add(616.0, 24.0, 24.0, 432.0, On::Bar);
    // Three strips along the top; what they're cut to is this play's.
    let a = 24.0 + 592.0 * (0.30 + 0.35 * which(1));
    add(24.0, 24.0, a - 24.0, 24.0, On::Nothing);
    add(a, 24.0, 616.0 - a, 24.0, On::Nothing);
    let b = 24.0 + 592.0 * (0.25 + 0.4 * which(2));
    let stars = which(3) < 0.5;
    add(24.0, 48.0, 60.0, 46.0, if stars { On::Star } else { On::Nothing });
    add(84.0, 48.0, 472.0, 14.0, On::Nothing);
    add(84.0, 62.0, 472.0, 18.0, On::Rule);
    add(84.0, 80.0, b - 84.0, 14.0, On::Nothing);
    add(b, 80.0, 556.0 - b, 14.0, On::Nothing);
    add(556.0, 48.0, 60.0, 46.0, if stars { On::Star } else { On::Nothing });
    // And along the foot: a hand, the wedges, and what holds them.
    add(24.0, 424.0, 250.0, 32.0, On::Nothing);
    add(274.0, 424.0, 46.0, 32.0, On::Wedge);
    add(STRIP.0, STRIP.1, 74.0, 32.0, On::Nothing);
    add(394.0, 424.0, 46.0, 32.0, On::Wedge);
    add(440.0, 424.0, 176.0, 32.0, On::Nothing);
    let left = which(4) < 0.5;
    let (spare, fist, end) = (if left { 466.0 } else { 24.0 }, if small { 150.0 } else { 140.0 }, if small { 0.0 } else { 40.0 });
    add(if left { 24.0 } else { 616.0 - fist }, 344.0, fist, 80.0, On::Fist);
    add(spare, 344.0, 150.0, 30.0, On::Nothing);
    add(spare, 374.0, 150.0, 18.0, On::Rule);
    add(spare, 392.0, 150.0, 32.0, On::Nothing);
    // Down either side of the name.
    let w = WOOD_CAP;
    let (wide, top) = (2.78 * w, 94.0);
    let from = 320.0 - wide / 2.0 - 8.0;
    add(24.0, top, from - 24.0, 130.0, On::Nothing);
    add(24.0, top + 130.0, from - 24.0, 344.0 - top - 130.0, On::Nothing);
    add(640.0 - from, top, from - 24.0, 96.0, On::Nothing);
    add(640.0 - from, top + 96.0, from - 24.0, 344.0 - top - 96.0, On::Nothing);
    // What the channel says, a letter at a time, in the middle of the foot of it.
    let text: Vec<char> = t::MOTTO.t().chars().take(16).collect();
    let n = text.len().max(1);
    let (at, each) = (24.0 + if left { fist } else { end }, (592.0 - fist - end) / n as f32);
    for i in 0..n {
        let blank = text.get(i).is_none_or(|c| c.is_whitespace());
        add(at + (n - 1 - i) as f32 * each, 344.0, each, 80.0, if blank { On::Nothing } else { On::Letter(i) });
    }
    // And the name: a 1, an H and a p, from left to right, each in what it's set in.
    let edges = [320.0 + wide / 2.0 + 8.0, 320.0 + wide / 2.0 - 0.95 * w, 320.0 + wide / 2.0 - 2.07 * w, from];
    for i in 0..3 {
        add(edges[i + 1], top, edges[i] - edges[i + 1], 250.0, On::Mount(i));
    }
    // They're in from the outside to the middle, five frames each.
    let mut order: Vec<usize> = (4..out.len() - 3).collect();
    let far = |p: &Piece| ((p.x + p.w / 2.0 - 320.0) / 320.0).abs().max(((p.y + p.h / 2.0 - 240.0) / 240.0).abs());
    order.sort_by(|a, b| far(&out[*b]).total_cmp(&far(&out[*a])));
    let many = order.len().max(1) as f32;
    for (n, i) in order.into_iter().enumerate() {
        out[i].there = 8.5 + 11.5 * n as f32 / many;
    }
    for (i, bar) in out.iter_mut().take(4).enumerate() {
        bar.there = if i < 2 { 3.0 } else { 4.5 };
    }
    let all = out.len();
    for i in 0..3 {
        out[all - 3 + i].there = [21.0, 22.5, LOCKED][i];
    }
    out
}

/// The name in wood, back to front about the middle of it: 0 the p, 1 the H, 2 the 1, 3 the drop that goes in the p's eye.
fn letter(i: usize) -> Path {
    let name = name();
    let (path, along) = [(&name.p, 0.0), (&name.h, 0.0), (&name.one, 0.22), (&name.drop, 0.0)][i.min(3)];
    path.moved(&Map::shift(along - 1.39, -0.68).then(Map::scale(-WOOD_CAP, WOOD_CAP)))
}

impl Cutout {
    fn new(path: Path) -> Cutout {
        let area: f32 = path.runs.iter().flat_map(|run| run.iter().zip(run.iter().cycle().skip(1))).map(|(a, b)| a.0 * b.1 - b.0 * a.1).sum();
        let way = if area < 0.0 { -1.0 } else { 1.0 };
        let mut sides = Vec::new();
        for run in &path.runs {
            // A curve's in very short lines: two at a time do for its side.
            let mut from = 0;
            for i in 1..=run.len() {
                let (a, b) = (run[from], run[i % run.len()]);
                let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                let far = dx.hypot(dy);
                if far > 7.0 || i == run.len() || run.get(i + 1).is_some_and(|c| (c.0 - b.0).hypot(c.1 - b.1) > 12.0) {
                    if far > 0.01 {
                        sides.push((a, b, (dy / far * way, -dx / far * way)));
                    }
                    from = i;
                }
            }
        }
        Cutout { bounds: path.bounds(), path, relief: None, face: None, back: None, sides }
    }
}

impl Page {
    fn new(seed: u32, small: bool) -> Page {
        let pieces = page(seed, small);
        let first = pieces.len().saturating_sub(3);
        // In the order they're wanted, and when each is. A piece is all done before the next is begun: they're made in one place.
        let mut todo: Vec<(Job, f32)> = Vec::new();
        let ground = |todo: &mut Vec<(Job, f32)>, i: usize, p: &Piece, by: f32| {
            (0..bands(p)).for_each(|n| todo.push((Job::Ground(i, n), by)));
            todo.push((Job::Piece(i), by));
        };
        let mut order: Vec<(usize, &Piece)> = pieces.iter().enumerate().take(first).collect();
        order.sort_by(|a, b| a.1.there.total_cmp(&b.1.there));
        for (i, p) in order {
            // Well ahead, for there to be time for the big ones after.
            ground(&mut todo, i, p, (p.there - 5.0) * 0.6);
        }
        let small_ones = todo.len();
        for (n, p) in pieces.iter().skip(first).enumerate() {
            todo.push((Job::Shape(n), 0.0));
            ground(&mut todo, first + n, p, 0.0);
            todo.push((Job::Full(n), 0.0));
        }
        let many = (todo.len() - small_ones).max(1) as f32;
        todo.iter_mut().skip(small_ones).enumerate().for_each(|(n, job)| job.1 = 7.0 + 11.0 * n as f32 / many);
        todo.extend((0..3).map(|i| (Job::Front(i), FALLS)));
        todo.push((Job::Shape(3), FALLS));
        todo.extend((0..4).map(|i| (Job::Back(i), FALLS + 5.0)));
        todo.push((Job::Last, ONE_MORE));
        Page {
            seed,
            small,
            faces: pieces.iter().map(|_| None).collect(),
            pieces,
            cut: std::array::from_fn(|i| Cutout::new(letter(i))),
            full: [None, None, None],
            last: None,
            todo,
            bench: None,
            kept: Vec::new(),
            kept_at: None,
        }
    }

    /// All that's wanted by frame `f` made, and `ahead` more.
    fn ready(&mut self, f: f32, ahead: usize) {
        if self.todo.is_empty() {
            self.bench = None;
            return;
        }
        let many = (self.todo.partition_point(|(_, by)| *by <= f) + ahead).min(self.todo.len());
        let bench = self.bench.get_or_insert_with(|| Stage::new(640, 480));
        for (job, _) in self.todo.drain(..many) {
            let who = |i: usize| self.seed.wrapping_add(i as u32 * 31);
            match job {
                Job::Ground(i, n) => {
                    if let Some(p) = self.pieces.get(i) {
                        bare(bench, p, who(i), n);
                    }
                }
                Job::Piece(i) => {
                    if let (Some(p), Some(to)) = (self.pieces.get(i), self.faces.get_mut(i)) {
                        raise(bench, p);
                        *to = Some(lifted(bench, p.w, p.h));
                    }
                }
                Job::Full(n) => {
                    if let (Some(p), Some(shape)) = (self.pieces.get(self.pieces.len() - 3 + n), &self.cut[n].relief) {
                        filled(bench, p, shape);
                        self.full[n] = Some(lifted(bench, p.w, p.h));
                    }
                }
                Job::Shape(i) => self.cut[i].relief = Some(Relief::new(letter(i), 3.0, 1.0)),
                Job::Front(i) => self.cut[i].face = self.cut[i].relief.as_ref().map(|shape| faced(bench, shape, i, false)),
                Job::Back(i) => {
                    self.cut[i].back = self.cut[i].relief.as_ref().map(|shape| faced(bench, shape, i, true));
                    self.cut[i].relief = None;
                }
                Job::Last => {
                    let star = Piece { x: 0.0, y: 0.0, w: 62.0, h: 62.0, on: On::RedStar, from: (0.0, 0.0), there: 0.0 };
                    bare(bench, &star, 5, 0);
                    raise(bench, &star);
                    self.last = Some(lifted(bench, star.w, star.h));
                }
            }
        }
    }
}

/// What's at the top left of the `bench`, `w` by `h`.
fn lifted(bench: &Stage, w: f32, h: f32) -> Sheet {
    let (across, down) = ((w.ceil() as usize).clamp(2, 640), (h.ceil() as usize).clamp(2, 480));
    let px = bench.pixels().as_chunks::<4>().0;
    Sheet::new(across, down, |x, y| {
        let p = px[y * bench.w + x];
        ([p[2], p[1], p[0]], 1.0)
    })
}

/// One of the big letters, front or back, straight on: in the box it's in. The 1 and the drop have red backs, for when they've been seen to.
fn faced(bench: &mut Stage, relief: &Relief, i: usize, back: bool) -> Sheet {
    let [l, t, r, b] = relief.path().bounds();
    // It's lit from the top left whichever way round it hangs.
    let way = if back { -1.0 } else { 1.0 };
    let eye = Eye::new([0.0, 0.0, -9000.0], [0.0; 3], 0.0, 9000.0, (0.0, 0.0));
    let grain = Grain::new(77 + i as u32, PALE);
    let plain = Finish::new(|_, _| [0; 3]);
    let skin = |spot: &Spot| {
        let c = if !back { wet(spot.u + HUNG.0, spot.v + HUNG.1) } else if i == 3 { VERMILION } else { grain.at(spot.v + 300.0, spot.u + 300.0) };
        lit(c, (-spot.n[0] * 0.55 * way - spot.n[1] * 0.8).clamp(-0.6, 0.5))
    };
    bench.fill(&Path::rect(0.0, 0.0, r - l + 2.0, b - t + 2.0), &Map::ID, if back { DARK_MAPLE } else { WET });
    bench.stand(relief, &eye, ([-l, -t, 0.0], [0.0; 3], 1.0), 0.0, &plain, skin);
    lifted(bench, r - l, b - t)
}

/// How many bands the ground of a piece is made in.
fn bands(p: &Piece) -> usize {
    ((p.w * p.h / 7_000.0).ceil() as usize).clamp(1, 12)
}

/// What a piece is made of, straight on, at the top left of the `bench`: the `n`th band of it.
fn bare(bench: &mut Stage, piece: &Piece, who: u32, n: usize) {
    let (w, h) = (piece.w.min(640.0), piece.h.min(480.0));
    let tall = h > w;
    let grain = Grain::new(who, MAPLE);
    let iron = matches!(piece.on, On::Bar | On::Wedge);
    let set = !matches!(piece.on, On::Nothing | On::Bar | On::Wedge);
    let cloud = |x: f32, y: f32| clouds()[(y as i32 & 255) as usize * 256 + ((x as i32 + who as i32 % 256) & 255) as usize];
    let high = (h / bands(piece) as f32).ceil();
    let band = Path::rect(0.0, n as f32 * high, w, high.min(h - n as f32 * high));
    bench.each(&band, &Map::ID, How::Over, |x, y| {
        let c = if iron {
            lit(IRON, (cloud(x * 3.0, y * 3.0) - 0.5) * 0.34 + 0.20 - 0.40 * if tall { x / w } else { y / h })
        } else {
            let c = if tall { grain.at(y, x) } else { grain.at(x, y) };
            // Type stands on lower ground than its face, and there's old ink on that.
            if set { mix(lit(c, -0.30), WET, 0.18 + 0.30 * smooth((cloud(x * 2.0, y * 2.0) - 0.55) * 4.0)) } else { c }
        };
        // Its corners are worn: light along the top and the left, dark along the other two.
        let (light, dark) = (3.0 - x.min(y), 4.0 - (w - x).min(h - y));
        (if light > 0.0 || dark > 0.0 { lit(c, light.max(0.0) * 0.113 - dark.max(0.0) * 0.138) } else { c }, 1.0)
    });
}

/// A mount with its letter standing in it, over the hole that's for it: as it's seen from the middle of the picture.
fn filled(bench: &mut Stage, piece: &Piece, shape: &Relief) {
    let middle = (HUNG.0 - piece.x, HUNG.1 - piece.y);
    let side = Finish::new(|x, y| lit(mix(MAPLE, DARK_MAPLE, 0.45), (-0.55 * y - 0.30 * x - 0.15).clamp(-0.72, 0.35)));
    let from = (320.0 - piece.x, 240.0 - piece.y);
    let eye = Eye::new([from.0, from.1, -900.0], [from.0, from.1, 0.0], 0.0, 900.0, from);
    bench.fill(shape.path(), &Map::shift(middle.0 + 7.0, middle.1 + 10.0), faint([14, 10, 8], 0.5));
    bench.stand(shape, &eye, ([middle.0, middle.1, -14.0], [0.0; 3], 1.0), 16.0, &side, |spot| lit(wet(spot.u + HUNG.0, spot.v + HUNG.1), (-spot.n[0] * 0.5 - spot.n[1] * 0.75).clamp(-0.6, 0.5)));
}

/// What's on a piece, onto the ground of it that's there.
fn raise(bench: &mut Stage, piece: &Piece) {
    let (w, h) = (piece.w.min(640.0), piece.h.min(480.0));
    let raised = |bench: &mut Stage, path: &Path, high: f32| {
        bench.fill(path, &Map::shift(high * 1.4, high * 1.9), faint([14, 10, 8], 0.55));
        for i in (0..=high as usize).rev() {
            bench.fill(path, &Map::shift(i as f32 * 0.55, i as f32 * 0.85), lit(DARK_MAPLE, if i == 0 { 0.75 } else { -0.25 }));
        }
        let (x0, y0) = (piece.x, piece.y);
        let red = piece.on == On::RedStar;
        bench.each(path, &Map::shift(0.6, 0.7), How::Over, |x, y| (if red { mix(VERMILION, [255, 190, 150], f32::from(wet(x + 230.0, y)[0]) / 255.0) } else { wet(x + x0, y + y0) }, 1.0));
    };
    match piece.on {
        On::Letter(i) => {
            if let Some(c) = t::MOTTO.t().chars().nth(i) {
                let text = c.to_uppercase().to_string();
                let word = word(cast_for(&text, &IMPACT), &text, 0.0);
                let [l, t, r, b] = word.path().bounds();
                let k = ((h - 14.0) / (b - t).max(0.2)).min((w - 7.0) / (r - l).max(0.05));
                raised(bench, &word.path().moved(&Map::shift(-(l + r) / 2.0, -(t + b) / 2.0).then(Map::scale(-k, k)).then(Map::shift(w / 2.0 - 1.0, h / 2.0 - 1.0))), 3.0);
            }
        }
        On::Star | On::RedStar => raised(bench, &Path::star((w / 2.0, h / 2.0), h * 0.42, h * 0.17, 5, -PI / 2.0), 3.0),
        On::Rule => raised(bench, &Path::rect(4.0, h * 0.2, w - 8.0, h * 0.34).and(Path::rect(4.0, h * 0.72, w - 8.0, h * 0.12)), 2.0),
        On::Fist => {
            // The drawer's hand, and what's between its fingers cut away.
            let hand = Hand { at: (0.0, 0.0), turn: 0.0, scale: 1.0, folds: [0.0, 1.0, 1.0, 1.0], spread: 0.0, thumb: (-20.0, -92.0) };
            let k = (w / 330.0).min(h / 150.0);
            let at = Map::scale(-1.0, 1.0).then(put(w * 0.44, h * 0.47, k, PI / 2.0));
            let mut all = Path::default();
            for slab in &Hand::palm() {
                all = all.and(slab.path(0.0));
            }
            let mut over = Vec::new();
            for n in 0..4 {
                let (behind, before) = hand.finger(n);
                behind.iter().for_each(|q| all.runs.extend(q.path(0.0).runs));
                over.extend(before);
            }
            over.extend(hand.thumb());
            over.iter().for_each(|q| all.runs.extend(q.path(0.0).runs));
            all = all.and(Path::rect(-50.0, 6.0, 100.0, 28.0)).and(Path::rect(-62.0, 42.0, 124.0, 80.0));
            raised(bench, &all.moved(&at), 3.0);
            for q in &over {
                bench.fill(&q.path(3.0), &at, lit(DARK_MAPLE, -0.3));
                bench.each(&q.path(-1.5), &at, How::Over, |x, y| (wet(x + piece.x, y + piece.y), 1.0));
            }
        }
        On::Wedge => {
            let (x, y) = (w / 2.0, h / 2.0);
            bench.fill(&Path::of(vec![(4.0, h - 4.0), (w - 4.0, 4.0), (w - 4.0, 6.5), (4.0, h - 1.5)]), &Map::ID, lit(IRON, -0.6));
            bench.fill(&Path::circle((x, y), 9.5), &Map::shift(-0.8, -1.0), lit(IRON, 0.5));
            bench.fill(&Path::circle((x, y), 9.5), &Map::ID, lit(IRON, -0.25));
        }
        On::Mount(i) => {
            // The hole its letter goes in, which is as deep as it's dark.
            bench.fill(&letter(i), &Map::shift(HUNG.0 - piece.x, HUNG.1 - piece.y), [22, 15, 10]);
        }
        _ => {}
    }
}

/// How far a piece has got: where its middle is, how it's turned.
struct Falling {
    at: V3,
    turn: V3,
}

impl Page {
    /// Where the `i`th piece is `since` seconds after the whole page let go, if it's anywhere to be seen.
    fn falls(&self, i: usize, since: f32) -> Option<Falling> {
        let p = self.pieces.get(i)?;
        let by = |k: u32| chance(self.seed.wrapping_add(i as u32 * 97), 500 + k);
        let (mx, my) = (p.x + p.w / 2.0, p.y + p.h / 2.0);
        // The lowest go first, and what's on them after; the iron last of all.
        let wait = if p.on == On::Bar { [0.20, 0.0, 0.09, 0.12][i.min(3)] } else { (1.0 - my / 480.0) * 0.20 + by(1) * 0.05 };
        let t = (since - wait).max(0.0);
        let heavy = if p.on == On::Bar { 0.25 } else { 1.0 };
        let y = my + 1350.0 * t * t;
        let out = (mx - 320.0) / 320.0;
        let at = [mx + (out * 130.0 + (by(2) - 0.5) * 120.0) * t * heavy, y, -(60.0 + 520.0 * by(3)) * t * heavy];
        // It goes over slowly, and faster and faster: something that heavy does.
        let over = t * t * 7.0 + t * 1.2;
        let long = (90.0 / p.w.max(p.h)).clamp(0.22, 1.0);
        let turn = [(by(4) - 0.35) * 5.5 * over * heavy, (by(5) - 0.5) * 4.0 * over * long * heavy, (by(6) - 0.5) * 3.4 * over * long];
        (y < 480.0 + p.w.max(p.h)).then_some(Falling { at, turn })
    }

    /// A piece with nothing holding it: its middle at `at`, turned, with its sides.
    fn put(&self, s: &mut Stage, eye: &Eye, i: usize, at: V3, turn: V3) {
        if let Some(p) = self.pieces.get(i) {
            if turn == [0.0; 3] && at[2] == 0.0 && !s.small() && let Some(Some(face)) = self.faces.get(i) {
                // It hasn't gone yet.
                return laid(s, face, (at[0], at[1]));
            }
            let iron = matches!(p.on, On::Bar | On::Wedge);
            let base = if iron { lit(IRON, 0.10) } else { mix(Grain::new(self.seed.wrapping_add(i as u32 * 31), MAPLE).color, DARK_MAPLE, 0.22) };
            block(s, eye, (p.w, p.h, if p.on == On::Bar { 30.0 } else { DEEP }), at, turn, base, !iron, self.faces.get(i).and_then(Option::as_ref));
        }
    }
}

/// A block of so much by so much by so much, its middle at `at`, turned: its near side's what `face` is, and the rest of it's `base`, with a line or
/// two of `grain` in it or not.
#[allow(clippy::too_many_arguments, reason = "each is one thing about a block")]
fn block(s: &mut Stage, eye: &Eye, (w, h, deep): (f32, f32, f32), at: V3, turn: V3, base: Rgb, grain: bool, face: Option<&Sheet>) {
    let small = s.small();
    let (w, h) = (w / 2.0, h / 2.0);
    let c: [V3; 8] = std::array::from_fn(|n| {
        let v = turned([if n & 1 == 0 { -w } else { w }, if n & 2 == 0 { -h } else { h }, if n & 4 == 0 { 0.0 } else { deep }], turn);
        [at[0] + v[0], at[1] + v[1], at[2] + v[2]]
    });
    // Whether a side of it faces the eye: each is told by one of its corners, and which way is out of it.
    let seen = |from: V3, n: V3| {
        let a = eye.sees(from);
        let b = eye.sees([from[0] + n[0], from[1] + n[1], from[2] + n[2]]);
        (0..3).map(|i| (b[i] - a[i]) * a[i]).sum::<f32>() < 0.0
    };
    // Each side's corners go along the grain first, which is the long way of it.
    let along = w >= h;
    let sides = [([0, 2, 6, 4], [-1.0, 0.0, 0.0], !along), ([1, 3, 7, 5], [1.0, 0.0, 0.0], !along), ([0, 1, 5, 4], [0.0, -1.0, 0.0], along), ([2, 3, 7, 6], [0.0, 1.0, 0.0], along), ([4, 5, 7, 6], [0.0, 0.0, 1.0], along)];
    for (four, normal, long) in sides {
        let n = turned(normal, turn);
        if !seen(c[four[0]], n) {
            continue;
        }
        let light = (-0.62 * n[1] - 0.38 * n[0] - 0.30 * n[2]).clamp(-1.0, 1.0) * 0.46 - 0.16;
        let mut run = Vec::with_capacity(8);
        eye.run(four.iter().map(|i| c[*i]), &mut run);
        let path = Path::of(run);
        let [l, t, r, b] = path.bounds();
        s.fill(&path, &Map::ID, lit(base, light));
        if grain && !small && (r - l) * (b - t) > 700.0 {
            let between = |i: usize, j: usize, k: f32| -> V3 { std::array::from_fn(|n| lerp(c[four[i]][n], c[four[j]][n], k)) };
            let mut lines = Path::default();
            // An end or an edge has a few broad lines in it, and a back a good many thin ones.
            let some: &[(f32, f32)] = if four[0] == 4 && w * h > 2500.0 {
                &[(0.05, 0.012), (0.12, 0.02), (0.21, 0.008), (0.27, 0.014), (0.38, 0.024), (0.45, 0.008), (0.53, 0.012), (0.61, 0.02), (0.72, 0.009), (0.78, 0.016), (0.88, 0.022), (0.95, 0.01)]
            } else {
                &[(0.13, 0.05), (0.31, 0.025), (0.47, 0.07), (0.70, 0.03), (0.86, 0.045)]
            };
            for &(k, thick) in some {
                let ends = if long || four[0] == 4 { [between(0, 3, k), between(1, 2, k), between(1, 2, k + thick), between(0, 3, k + thick)] } else { [between(0, 1, k), between(3, 2, k), between(3, 2, k + thick), between(0, 1, k + thick)] };
                let mut run = Vec::with_capacity(8);
                eye.run(ends.into_iter(), &mut run);
                lines.runs.push(run);
            }
            s.fill(&lines, &Map::ID, lit(base, light - 0.24));
        }
    }
    if !seen(at, turned([0.0, 0.0, -1.0], turn)) {
        return;
    }
    let card = eye.card(at, turn, 1.0);
    match face.filter(|_| !small) {
        Some(face) => {
            // It's a side like the others: lighter as it's turned to the light.
            let n = turned([0.0, 0.0, -1.0], turn);
            let light = -0.62 * n[1] - 0.38 * n[0];
            s.fill(&Path::rect(-w, -h, w * 2.0, h * 2.0), &card, lit(base, light * 0.46 - 0.2));
            shown(s, face, &card, (w * 2.0, h * 2.0), if light > 0.0 { [255, 232, 190] } else { [12, 8, 6] }, (light.abs() * 0.5).min(0.45));
        }
        None => s.fill(&Path::rect(-w, -h, w * 2.0, h * 2.0), &card, base),
    }
}

/// `face` on a `card` as big as (`w`, `h`), all but the very edge of it, which has a color already; and `much` of the light there is on it. What's
/// seen of it goes by too fast for what's between two of its pixels to be missed.
fn shown(s: &mut Stage, face: &Sheet, card: &Card, (w, h): P, light: Rgb, much: f32) {
    let (wide, high, k) = (s.w as i64, s.h as i64, s.k);
    let mut run = Vec::with_capacity(8);
    card.run(&[(-w / 2.0, -h / 2.0), (w / 2.0, -h / 2.0), (w / 2.0, h / 2.0), (-w / 2.0, h / 2.0)], &mut run);
    let run: Vec<P> = run.into_iter().map(|p| (p.0 * k, p.1 * k)).collect();
    if run.iter().any(|p| !(p.0 + p.1).is_finite()) || face.w < 2 || face.h < 2 {
        return;
    }
    let (top, low) = run.iter().fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p.1), b.max(p.1)));
    let b = card.back();
    let (su, sv) = (face.w as f32 / w * 65536.0, face.h as f32 / h * 65536.0);
    let (most_u, most_v) = (((face.w as i32) << 16) - 1, ((face.h as i32) << 16) - 1);
    let at = |x: f32, y: f32| {
        let (x, y) = (x / k, y / k);
        let over = 1.0 / (b[6] * x + b[7] * y + b[8]);
        [((b[0] * x + b[1] * y + b[2]) * over + w / 2.0) * su, ((b[3] * x + b[4] * y + b[5]) * over + h / 2.0) * sv].map(|v| v.clamp(-1e9, 1e9) as i32)
    };
    let a = (much.clamp(0.0, 1.0) * 256.0) as u32;
    let light = u32::from_le_bytes([light[2], light[1], light[0], 255]);
    const TWO: u32 = 0x00ff_00ff;
    let light = [(light & TWO) * a, ((light >> 8) & TWO) * a];
    let px = s.pixels_mut().as_chunks_mut::<4>().0;
    for row in (top.floor() as i64 + 1).max(0)..(low.ceil() as i64 - 1).min(high) {
        let y = row as f32 + 0.5;
        // From where to where it's inside, on this row: it's all corners outward.
        let (mut from, mut to) = (f32::MAX, f32::MIN);
        for (p, q) in run.iter().zip(run.iter().cycle().skip(1)) {
            if (p.1 <= y) != (q.1 <= y) {
                let x = p.0 + (q.0 - p.0) * (y - p.1) / (q.1 - p.1);
                (from, to) = (from.min(x), to.max(x));
            }
        }
        let (from, to) = ((from + 1.2).ceil().max(0.0) as i64, ((to - 1.2).floor().max(-1.0) as i64).min(wide));
        if from >= to {
            continue;
        }
        let mut x = from as f32 + 0.5;
        let mut here = at(x, y);
        for part in px[(row * wide + from) as usize..(row * wide + to) as usize].chunks_mut(16) {
            x += 16.0;
            let next = at(x, y);
            let (du, dv) = (next[0].wrapping_sub(here[0]) >> 4, next[1].wrapping_sub(here[1]) >> 4);
            let [mut u, mut v] = here;
            for p in part {
                let from = (v.clamp(0, most_v) >> 16) as usize * face.w + (u.clamp(0, most_u) >> 16) as usize;
                if let Some(c) = face.px.get(from) {
                    let c = u32::from_le_bytes(*c);
                    let even = (((c & TWO) * (256 - a) + light[0]) >> 8) & TWO;
                    let odd = (((c >> 8) & TWO) * (256 - a) + light[1]) & !TWO;
                    *p = (even | odd | 0xff00_0000).to_le_bytes();
                }
                (u, v) = (u.wrapping_add(du), v.wrapping_add(dv));
            }
            here = next;
        }
    }
}

/// `face` straight onto the picture, its middle at `at`: nothing of it's between one pixel and the next.
fn laid(s: &mut Stage, face: &Sheet, at: P) {
    let (w, h) = (s.w as i64, s.h as i64);
    let (x, y) = ((at.0 - face.w as f32 / 2.0).round() as i64, (at.1 - face.h as f32 / 2.0).round() as i64);
    let (from, to) = (x.max(0), (x + face.w as i64).min(w));
    if from >= to {
        return;
    }
    let px = s.pixels_mut().as_chunks_mut::<4>().0;
    for row in y.max(0)..(y + face.h as i64).min(h) {
        let line = (row - y) as usize * face.w;
        if let Some(part) = face.px.get(line + (from - x) as usize..line + (to - x) as usize) {
            px[(row * w + from) as usize..(row * w + to) as usize].copy_from_slice(part);
        }
    }
}

impl Latewood {
    /// This play's page, and a little more of it made.
    fn made(&mut self, seed: u32, small: bool, f: f32, ahead: usize) -> &mut Page {
        if self.page.as_ref().is_some_and(|p| p.seed != seed || p.small != small) {
            self.page = None;
        }
        let page = self.page.get_or_insert_with(|| Page::new(seed, small));
        page.ready(f, ahead);
        page
    }

    fn pie(&mut self, s: &mut Stage, t: f32, air: &Air) {
        let f = t * 30.0 + PIE_CUT;
        let small = s.small();
        let page = if small { self.made(air.seed, small, f32::MIN, 0) } else { self.made(air.seed, small, f, 2) };
        let eye = Eye::new([320.0, 240.0, -900.0], [320.0, 240.0, 0.0], 0.0, 900.0, (320.0, 240.0));
        // What shakes it: everything that lands, and each turn of the key; and then all of it, down on the floor.
        let knock = |at: f32, by: f32| if f >= at { by * rung((f - at) / 30.0, 9.0, 13.0) } else { 0.0 };
        if f < FALLS {
            let shake = knock(3.0, 5.0) + knock(21.0, 3.0) + knock(22.5, 3.0) + knock(LOCKED, 4.0) + TURNS.iter().map(|at| knock(*at, 3.0)).sum::<f32>();
            return page.stands(s, &eye, f, shake);
        }
        let landed = knock(FALLS + 13.0, 12.0) + knock(FALLS + 18.0, 8.0) + knock(CORD + 12.0, 8.0);
        if landed.abs() >= 0.5 {
            shifted(s, landed);
        }
        let since = (f - FALLS) / 30.0;
        // It's all let go of. What's furthest is drawn first.
        let mut all: Vec<(usize, Falling)> = (0..page.pieces.len()).filter_map(|i| page.falls(i, since).map(|at| (i, at))).collect();
        all.sort_by(|a, b| b.1.at[2].total_cmp(&a.1.at[2]));
        for (i, to) in &all {
            page.put(s, &eye, *i, to.at, to.turn);
        }
        // But the name's tied up with cord, and somebody's got hold of that.
        let held = (f - FALLS - 2.0).max(0.0) / 30.0;
        let round = PI - PI * (-5.2 * held).exp() * ((6.4 * held).cos() + 0.81 * (6.4 * held).sin());
        let drop = 18.0 * (1.0 - rung(held, 2.6, 6.0));
        let cut = ((f - CORD) / 30.0).max(0.0);
        let at = [HUNG.0 + 10.0 * rung(held, 0.9, 1.6) - 10.0, HUNG.1 + drop + 1350.0 * cut * cut, -14.0 - 200.0 * cut];
        let turn = [-5.7 * cut * cut, round, 0.035 * rung(held, 1.1, 1.8) - 0.035 + 3.6 * cut * cut];
        if at[1] < 640.0 {
            page.hangs(s, &eye, at, turn, f >= REDDENS, cut > 0.0);
        }
        // Some of it comes up again off the floor, but not far.
        let letters: Vec<usize> = page.pieces.iter().enumerate().filter(|(_, p)| matches!(p.on, On::Letter(_))).map(|(i, _)| i).collect();
        for (n, i) in letters.into_iter().step_by(2).take(5).enumerate() {
            let up = (f - FALLS - 13.0 - n as f32 * 1.3) / 30.0;
            let by = |k: u32| air.chance(420 + n as u32 * 5 + k);
            let y = 530.0 - (640.0 + 260.0 * by(0)) * up + 1350.0 * up * up;
            if up > 0.0 && y < 535.0 {
                page.put(s, &eye, i, [70.0 + n as f32 * 125.0 + (by(1) - 0.5) * 60.0 + (by(2) - 0.5) * 160.0 * up, y, -90.0 + 60.0 * by(3)], [up * 5.0 * (by(1) - 0.5), up * 4.0 * (by(2) - 0.5), by(4) * 3.0 + up * 9.0 * (by(3) - 0.5)]);
            }
        }
        // One more; and it's red.
        let last = (f - ONE_MORE) / 30.0;
        let y = -60.0 + 1350.0 * last * last;
        if last > 0.0 && y < 540.0 {
            block(s, &eye, (62.0, 62.0, DEEP), [602.0 - 24.0 * last, y, -60.0], [last * 2.2, last * -1.6, 0.3 + last * 3.0], mix(MAPLE, DARK_MAPLE, 0.2), true, page.last.as_ref());
        }
    }
}

impl Page {
    /// All that's been slid in by frame `f`, locked up tighter and tighter, `shake` further down than it should be.
    fn stands(&mut self, s: &mut Stage, eye: &Eye, f: f32, shake: f32) {
        let small = s.small();
        // How far apart it all still is, and how far one strip of the furniture has crept out of the foot of it.
        let loose = 1.0 + 0.0125 * (1.0 - TURNS.iter().map(|at| span(f, *at, 1.0)).sum::<f32>() / 3.0);
        let creeps = smooth(span(f, CREEPS, 3.0));
        let covers = f >= LOCKED;
        if covers {
            if self.kept_at == Some([loose, creeps]) && self.kept.len() == s.w * s.h {
                s.pixels_mut().as_chunks_mut::<4>().0.copy_from_slice(&self.kept);
                return shifted(s, shake);
            }
            s.ground([20, 16, 14]);
        }
        let shook = if covers { 0.0 } else { shake };
        for (i, p) in self.pieces.iter().enumerate() {
            let bar = p.on == On::Bar;
            let mount = if let On::Mount(n) = p.on { Some(n) } else { None };
            let long = if bar || mount.is_some() { 3.0 } else { 5.0 };
            let k = span(f, p.there - long, long);
            if k <= 0.0 {
                continue;
            }
            let k = 1.0 - (1.0 - k).powf(1.5);
            let (mx, my) = (p.x + p.w / 2.0, p.y + p.h / 2.0);
            let spread = if bar { 1.0 } else { loose };
            let mut at = [320.0 + (mx - 320.0) * spread, 240.0 + (my - 240.0) * spread + shook, 0.0];
            if mount.is_some() {
                at[2] = -420.0 * (1.0 - k);
            } else {
                at[0] += p.from.0 * (1.0 - k);
                at[1] += p.from.1 * (1.0 - k);
            }
            let strip = (p.x, p.y) == STRIP;
            if strip {
                at[1] += 13.0 * creeps;
            }
            // It's dark round it, where it doesn't quite meet the next.
            if at[2] == 0.0 && !bar && !small {
                s.fill(&Path::rect(at[0] - p.w / 2.0 - 2.0, at[1] - p.h / 2.0 - 2.0, p.w + 5.0, p.h + 5.0), &Map::ID, faint([16, 12, 10], 0.8));
            }
            let face = mount.map_or_else(|| self.faces.get(i), |n| self.full.get(n)).and_then(Option::as_ref);
            match face {
                Some(face) if at[2] == 0.0 && !small => laid(s, face, (at[0], at[1])),
                Some(face) if !small => s.sheet(face, [-p.w / 2.0, -p.h / 2.0, p.w, p.h], &eye.card(at, [0.0; 3], 1.0), How::Over, 1.0),
                _ => {
                    // On a set it's all in flat colors: wood, iron, and what's inked.
                    let card = eye.card(at, [0.0; 3], 1.0);
                    let base = if bar || p.on == On::Wedge { IRON } else { Grain::new(self.seed.wrapping_add(i as u32 * 31), MAPLE).color };
                    s.fill(&Path::rect(-p.w / 2.0, -p.h / 2.0, p.w, p.h), &card, lit(base, -0.45));
                    s.fill(&Path::rect(-p.w / 2.0, -p.h / 2.0, p.w - 7.0, p.h - 7.0), &card, if mount.is_some() { lit(base, -0.12) } else { base });
                    match p.on {
                        On::Letter(_) | On::Fist => s.fill(&Path::rect(-p.w * 0.32, -p.h * 0.36, p.w * 0.64, p.h * 0.72), &card, WET),
                        On::Mount(n) => s.fill(&self.cut[n.min(3)].path, &eye.card([HUNG.0 - mx + at[0], HUNG.1 - my + at[1], at[2]], [0.0; 3], 1.0), WET),
                        _ => {}
                    }
                }
            }
        }
        if covers {
            self.kept.clear();
            self.kept.extend_from_slice(s.pixels().as_chunks::<4>().0);
            self.kept_at = Some([loose, creeps]);
            shifted(s, shake);
        }
    }

    /// The name in wood on its cord, about its own middle: its 1 and its drop red, or not yet. When it's been `let_go` there's nothing it hangs by.
    fn hangs(&self, s: &mut Stage, eye: &Eye, at: V3, turn: V3, red: bool, let_go: bool) {
        let small = s.small();
        let there = |v: V3| {
            let v = turned(v, turn);
            [at[0] + v[0], at[1] + v[1], at[2] + v[2]]
        };
        let half = 1.39 * WOOD_CAP;
        let seen = |from: V3, n: V3| {
            let n = turned(n, turn);
            let a = eye.sees(from);
            let b = eye.sees([from[0] + n[0], from[1] + n[1], from[2] + n[2]]);
            (0..3).map(|i| (b[i] - a[i]) * a[i]).sum::<f32>() < 0.0
        };
        // Whether it's its face that's seen, or its back.
        let facing = seen(at, [0.0, 0.0, -1.0]);
        let rope = |s: &mut Stage, points: &[P]| {
            s.fill(&Path::ribbon(points, |_| if small { 9.0 } else { 4.6 }), &Map::ID, [44, 30, 18]);
            s.fill(&Path::ribbon(points, |_| if small { 6.0 } else { 2.6 }), &Map::ID, CORD_COLOR);
        };
        let cord = |s: &mut Stage, front: bool| {
            let z = if front == facing { -2.5 } else { DEEP + 2.5 };
            for (y, sag) in [(-0.385, 1.5), (-0.345, 2.5), (0.19, 2.5), (0.23, 3.5)] {
                let points: Vec<P> = (0..=8)
                    .filter_map(|i| {
                        let k = i as f32 / 4.0 - 1.0;
                        eye.point(there([k * (half + 3.0), y * WOOD_CAP + sag * (1.0 - k * k), z]))
                    })
                    .map(|p| p.0)
                    .collect();
                rope(s, &points);
            }
        };
        if !let_go {
            // Two ends of it go up, to wherever it's held from.
            for x in [-0.62, 0.62] {
                if let (Some((a, _)), Some((b, _))) = (eye.point(there([x * half, -0.36 * WOOD_CAP, DEEP / 2.0])), eye.point([HUNG.0, -420.0, 0.0])) {
                    rope(s, &[a, b]);
                }
            }
        }
        cord(s, false);
        let mut order = [0usize, 1, 2];
        if turn[1].sin() > 0.0 {
            order.reverse();
        }
        let near = if facing { 0.0 } else { DEEP };
        let (front, back) = (eye.card(there([0.0, 0.0, near]), turn, 1.0), eye.card(there([0.0, 0.0, DEEP - near]), turn, 1.0));
        for i in order.into_iter().chain(red.then_some(3)) {
            let cut = &self.cut[i];
            let painted = red && i >= 2;
            let wood = if painted { [168, 34, 14] } else { mix(PALE, DARK_MAPLE, 0.42) };
            // Its sides, those that face one way together, the furthest first.
            let mut ways: Vec<(f32, usize, Path)> = Vec::new();
            for (a, b, n) in &cut.sides {
                if !seen(there([a.0, a.1, 0.0]), [n.0, n.1, 0.0]) {
                    continue;
                }
                let way = ((n.1.atan2(n.0) / TAU).rem_euclid(1.0) * 12.0 + 0.5) as usize % 12;
                let mut four = vec![front.at(*a), front.at(*b), back.at(*b), back.at(*a)];
                let area: f32 = (0..4).map(|i| (four[i], four[(i + 1) % 4])).map(|(p, q)| p.0 * q.1 - q.0 * p.1).sum();
                if area < 0.0 {
                    four.reverse();
                }
                let far = eye.sees(there([(a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0, DEEP / 2.0]))[2];
                match ways.iter_mut().find(|w| w.1 == way) {
                    Some(w) => {
                        w.0 = w.0.max(far);
                        w.2.runs.push(four);
                    }
                    None => ways.push((far, way, Path::of(four))),
                }
            }
            ways.sort_by(|a, b| b.0.total_cmp(&a.0));
            for (_, way, path) in &ways {
                let (y, x) = (*way as f32 / 12.0 * TAU).sin_cos();
                let n = turned([x, y, 0.0], turn);
                s.fill(path, &Map::ID, lit(wood, (-0.55 * n[1] - 0.34 * n[0] - 0.12 * n[2]).clamp(-1.0, 1.0) * 0.55 - 0.12));
            }
            let [l, t, r, b] = cut.bounds;
            let flat = if painted { VERMILION } else if facing { WET } else { PALE };
            match if facing { &cut.face } else { &cut.back } {
                Some(sheet) if !small => {
                    s.cut(&cut.path, sheet, [l, t, r - l, b - t], &front, How::Over, 1.0);
                    if painted && i == 2 {
                        // Printed over the grain, and the grain still there.
                        s.fill(&cut.path, &front, faint(VERMILION, 0.90));
                    }
                    // The light goes over it as it comes round.
                    let n = turned([0.0, 0.0, if facing { -1.0 } else { 1.0 }], turn);
                    let light = -0.9 * n[0] - 0.4 * n[1];
                    if light.abs() > 0.04 {
                        s.fill(&cut.path, &front, faint(if light > 0.0 { [255, 246, 222] } else { [14, 9, 6] }, (light.abs() * 0.55).min(0.5)));
                    }
                }
                _ => s.fill(&cut.path, &front, flat),
            }
        }
        cord(s, true);
    }
}

/// The picture as it is, `by` further down, what's beyond its edge as its edge is.
fn shifted(s: &mut Stage, by: f32) {
    let (w, h) = (s.w, s.h);
    let by = (by * s.k).round() as i64;
    if by == 0 || by.unsigned_abs() as usize >= h {
        return;
    }
    let row = w * 4;
    let px = s.pixels_mut();
    let n = by.unsigned_abs() as usize;
    if by > 0 {
        px.copy_within(0..(h - n) * row, n * row);
        (0..n).for_each(|y| px.copy_within(n * row..(n + 1) * row, y * row));
    } else {
        px.copy_within(n * row..h * row, 0);
        (h - n..h).for_each(|y| px.copy_within((h - n - 1) * row..(h - n) * row, y * row));
    }
}

// --- Waste: a sheet that's been under everything ------------------------------------------------------------------------------------------------

/// Frames of it before the cut, and all told; when all of it's paper; when the masks begin to come off; when the red comes; and when it's dropped.
const WASTE_CUT: f32 = 36.0;
const WASTE_OVER: f32 = 96.0;
const PLANKED: f32 = 27.0;
const PEELS: f32 = 44.0;
const DRIPS: f32 = 64.0;
const DROPPED: f32 = 84.0;
/// When each mask goes down, and when each thing's printed.
const MASKS: [f32; 3] = [0.0, 3.0, 6.0];
const STRIKES: [f32; 4] = [10.0, 14.0, 18.0, 22.0];

/// The sheet as it's printed. What's on the masks is printed apart from what's round them, a picture later.
struct Waste {
    seed: u32,
    /// What's inked up for round the masks, and for the masks; how much of each is; and the masks as they are, all over.
    round: Press,
    scraps: Press,
    struck: usize,
    on_scraps: usize,
    bench: Stage,
    /// How much of each pixel's a mask, 0 to 255, and how much is one or the edge round it, where nothing takes.
    masks: Vec<u8>,
    edge: Vec<u8>,
    /// All of it, once it's all there.
    kept: Vec<[u8; 4]>,
}

/// The name for a stencil, about where it goes: its 1 stands clear of its H.
fn stencil(i: usize) -> Path {
    let name = name();
    match i {
        0 => name.p.clone(),
        1 => name.h.clone(),
        _ => name.one.moved(&Map::shift(0.20, 0.0)),
    }
}

/// Where that is: on a screen it's in title safe, with the edge there is round it.
fn stenciled(small: bool) -> Map {
    let (cap, top) = if small { (204.0, 98.0) } else { (181.0, 113.0) };
    put((640.0 - 2.76 * cap) / 2.0, top, cap, 0.0)
}

/// `path` and a little more all round it.
fn fatter(path: &Path, by: f32) -> Path {
    let mut all = path.clone();
    for i in 0..8 {
        let (y, x) = (i as f32 / 8.0 * TAU).sin_cos();
        all = all.and(path.moved(&Map::shift(x * by, y * by)));
    }
    all
}

/// The part of `kept` that's in `bounds` (in units), put on the picture by `m`: as much of each pixel as `cover` says there is, or, `rest`, as much as it
/// says there isn't.
fn thrown(s: &mut Stage, kept: &[[u8; 4]], cover: &[u8], rest: bool, [l, t, r, b]: [f32; 4], m: Map) {
    let (w, h, k) = (s.w, s.h, s.k);
    if kept.len() != w * h || cover.len() != w * h {
        return;
    }
    let corners = [(l, t), (r, t), (r, b), (l, b)].map(|p| m.at(p));
    if corners.iter().any(|p| !(p.0 + p.1).is_finite()) {
        return;
    }
    let most = |of: fn(&P) -> f32| corners.iter().map(of).fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(v), b.max(v)));
    let ((x0, x1), (y0, y1)) = (most(|p| p.0), most(|p| p.1));
    let span = |a: f32, b: f32, all: usize| ((a * k).floor().clamp(0.0, all as f32) as usize, (b * k).ceil().clamp(0.0, all as f32) as usize);
    let ((x0, x1), (y0, y1)) = (span(x0, x1, w), span(y0, y1, h));
    let back = m.inverse();
    let at = |x: f32, y: f32| {
        let p = back.at((x / k, y / k));
        (p.0 * k, p.1 * k)
    };
    let fixed = |v: f32| (v * 65536.0).clamp(-2e9, 2e9) as i64;
    let (o, dx) = (at(0.0, 0.0), at(1.0, 0.0));
    let (du, dv) = (fixed(dx.0 - o.0), fixed(dx.1 - o.1));
    let [l, t, r, b] = [l, t, r, b].map(|v| (v * k).round().max(0.0) as i64);
    let (r, b) = (r.min(w as i64), b.min(h as i64));
    let px = s.pixels_mut().as_chunks_mut::<4>().0;
    for y in y0..y1 {
        let from = at(x0 as f32 + 0.5, y as f32 + 0.5);
        let (mut u, mut v) = (fixed(from.0), fixed(from.1));
        for p in &mut px[y * w + x0..y * w + x1.max(x0)] {
            let (x, y) = (u >> 16, v >> 16);
            (u, v) = (u + du, v + dv);
            if x < l || x >= r || y < t || y >= b {
                continue;
            }
            let i = y as usize * w + x as usize;
            let a = if rest { 255 - cover[i] } else { cover[i] };
            match a {
                0 => {}
                255 => *p = kept[i],
                a => *p = std::array::from_fn(|c| ((u32::from(p[c]) * (255 - u32::from(a)) + u32::from(kept[i][c]) * u32::from(a) + 127) / 255) as u8),
            }
        }
    }
}

/// Where the sheet is over a picture there's a bit of its shade on that, through the holes in it.
fn holed(s: &mut Stage, kept: &[[u8; 4]], cover: &[u8]) {
    let (w, h) = (s.w, s.h);
    if kept.len() != w * h || cover.len() != w * h {
        return;
    }
    let far = if s.small() { 0 } else { (5.0 * s.k) as usize };
    let px = s.pixels_mut().as_chunks_mut::<4>().0;
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            match cover[i] {
                0 => px[i] = kept[i],
                a => {
                    let lit = if far == 0 { 255 } else { 130 + u32::from(cover[y.saturating_sub(far) * w + x.saturating_sub(far)]) * 125 / 255 };
                    px[i] = std::array::from_fn(|c| ((u32::from(px[i][c]) * lit / 255 * u32::from(a) + u32::from(kept[i][c]) * (255 - u32::from(a)) + 127) / 255) as u8);
                }
            }
        }
    }
}

/// How much of each pixel `path` covers, 0 to 255.
fn cover(press: &mut Press, path: &Path, m: &Map) -> Vec<u8> {
    press.over(path, m);
    let all = press.plates.pixels().as_chunks::<4>().0.iter().map(|p| p[1]).collect();
    press.plates.ground([0; 3]);
    all
}

impl Waste {
    fn new(w: usize, h: usize, seed: u32) -> Waste {
        let mut round = Press::new(w, h);
        let all = stencil(0).and(stencil(1)).and(stencil(2));
        let at = stenciled(round.plates.small());
        let masks = cover(&mut round, &all, &at);
        let mut scraps = Press::new(w, h);
        // The masks don't go all the way down.
        let k = scraps.plates.k;
        scraps.rows = ((90.0 * k) as usize, (390.0 * k) as usize + 1);
        Waste { seed, round, scraps, struck: 0, on_scraps: 0, bench: Stage::new(w, h), masks, edge: Vec::new(), kept: Vec::new() }
    }

    fn by(&self, k: u32) -> f32 {
        chance(self.seed, 700 + k)
    }

    /// The `n`th thing there is to print, inked up on one or the other: each as big as will go on, and most of it off the sheet.
    fn strike(&mut self, n: usize, scraps: bool) {
        let by: [f32; 14] = std::array::from_fn(|k| self.by(k as u32));
        let press = if scraps { &mut self.scraps } else { &mut self.round };
        let petrol: Rgb = if scraps { [0, 255, 255] } else { [0, 255, 0] };
        match n {
            0 => {
                let letter = ["R", "&", "8", "S", "G", "K", "?", "3"][(by[0] * 8.0) as usize % 8];
                let (path, wide) = set((by[1] * 3.0) as usize, letter);
                const HIGH: f32 = 620.0;
                press.plates.fill(&path, &put(lerp(-0.20, 0.12, by[2]) * 640.0 + (640.0 - wide * HIGH) / 2.0, lerp(-170.0, 10.0, by[3]), HIGH, (by[4] - 0.5) * 0.3), petrol);
            }
            1 => {
                let hand = Hand { at: (lerp(390.0, 470.0, by[5]), lerp(230.0, 330.0, by[6])), turn: -PI / 2.0 + (by[7] - 0.5) * 0.5, scale: 2.9, folds: [0.0, 1.0, 1.0, 1.0], spread: 0.0, thumb: (-20.0, -92.0) };
                hand.red(press, &Map::ID);
            }
            2 => {
                // An old line of hers, the wrong way up.
                let (path, wide) = set(0, t::MOTTO.t());
                let cap = 740.0 / wide.max(0.1);
                press.plates.fill(&path, &put(-370.0, -cap / 2.0, cap, 0.0).then(put(320.0 + (by[8] - 0.5) * 120.0, lerp(330.0, 420.0, by[9]), 1.0, PI + (by[10] - 0.5) * 0.16)), petrol);
            }
            _ => {
                for i in 0..5 {
                    press.red(&Path::star((60.0 + i as f32 * 130.0, lerp(60.0, 120.0, by[11]) + i as f32 * (by[12] - 0.5) * 60.0), 62.0, 25.0, 5, by[13]), &Map::ID);
                }
            }
        }
    }

    /// What there's to be done by frame `f`, and one thing more.
    fn ready(&mut self, f: f32, small: bool) {
        if self.on_scraps == 0 {
            // They're cut out of something she printed before.
            self.scraps.sheet();
            for i in 0..if small { 0 } else { 9 } {
                let (path, wide) = set(i, t::MOTTO.t());
                let by = |k: u32| self.by(30 + k + i as u32);
                let cap = 15.0 + 9.0 * by(0);
                let mut left = -30.0 - 60.0 * by(10);
                while left < 640.0 {
                    self.scraps.first(&path, &put(left, 84.0 + i as f32 * 34.0, cap, 0.0).then(Map::turn(0.05).about((320.0, 240.0))));
                    left += (wide + 0.7) * cap;
                }
            }
            self.scraps.pulled(&mut self.bench, SUGAR, (0.0, 0.0), [0.92, 0.95]);
            self.on_scraps = 1;
            return;
        }
        if self.edge.is_empty() {
            let wide = if small { 0.018 } else { 0.030 };
            let all = (0..3).map(|i| fatter(&stencil(i), wide)).fold(Path::default(), Path::and);
            // It's in nobody's way there: nothing's inked up yet.
            self.edge = cover(&mut self.round, &all, &stenciled(small));
            return;
        }
        let struck = STRIKES.iter().filter(|at| f >= **at).count();
        if self.on_scraps <= self.struck {
            while self.on_scraps <= self.struck {
                self.strike(self.on_scraps - 1, true);
                self.on_scraps += 1;
            }
            self.scraps.pulled(&mut self.bench, SUGAR, (0.0, 0.0), [0.92, 0.95]);
        }
        if self.struck < struck {
            while self.struck < struck {
                self.strike(self.struck, false);
                self.struck += 1;
            }
            for plate in [&mut self.round.plates, &mut self.round.reds] {
                for (p, e) in plate.pixels_mut().as_chunks_mut::<4>().0.iter_mut().zip(&self.edge) {
                    if *e > 0 {
                        *p = p.map(|v| (u32::from(v) * (255 - u32::from(*e)) / 255) as u8);
                    }
                }
            }
        }
    }

    /// The masks on the picture, those that are to the left of `far`.
    fn put_down(&self, s: &mut Stage, far: f32) {
        let (w, far) = (s.w, (far * s.k) as usize);
        let from = self.bench.pixels().as_chunks::<4>().0;
        for ((to, from), cover) in s.pixels_mut().as_chunks_mut::<4>().0.chunks_mut(w).zip(from.chunks(w)).zip(self.masks.chunks(w)) {
            for ((p, c), a) in to.iter_mut().zip(from).zip(cover).take(far) {
                match *a {
                    0 => {}
                    255 => *p = *c,
                    a => *p = std::array::from_fn(|i| ((u32::from(p[i]) * (255 - u32::from(a)) + u32::from(c[i]) * u32::from(a) + 127) / 255) as u8),
                }
            }
        }
    }

    /// Paper under all of it, and a plank over all of it, edge to edge; and that's kept.
    fn plank(&mut self, s: &mut Stage) {
        let edges = self.edge.iter().chain(std::iter::repeat(&0));
        let mut twice: Vec<u8> = Vec::with_capacity(self.masks.len());
        for (p, e) in self.round.plates.pixels_mut().as_chunks_mut::<4>().0.iter_mut().zip(edges) {
            twice.push(p[1]);
            *p = [255, 255 - *e, 0, 255];
        }
        self.round.pulled(s, CANARY, (0.0, 0.0), [0.93, 1.0]);
        // What had petrol on it before has two coats of it.
        for (p, a) in s.pixels_mut().as_chunks_mut::<4>().0.iter_mut().zip(twice).filter(|(_, a)| *a > 0) {
            let left = 255 - u32::from(a) * 5 / 11;
            *p = [p[0], p[1], p[2], 255].map(|v| (u32::from(v) * left / 255) as u8);
            p[3] = 255;
        }
        self.put_down(s, 700.0);
        self.kept = s.pixels().as_chunks::<4>().0.to_vec();
    }
}

impl Latewood {
    fn wasted(&mut self, s: &mut Stage, t: f32, air: &Air) {
        let f = t * 30.0 + WASTE_CUT;
        let small = s.small();
        if self.waste.as_ref().is_none_or(|w| w.seed != air.seed || w.masks.len() != s.w * s.h || (f < PLANKED && !w.kept.is_empty()) || w.struck > STRIKES.iter().filter(|at| f >= **at).count()) {
            self.waste = Some(Waste::new(s.w, s.h, air.seed));
        } else if let Some(waste) = &mut self.waste {
            waste.ready(f, small);
        }
        let Some(waste) = &mut self.waste else { return };
        let knock = |at: f32, by: f32| if f >= at { by * rung((f - at) / 30.0, 15.0, 15.0) } else { 0.0 };
        let shake = MASKS.iter().map(|at| knock(at + 1.0, 2.0)).sum::<f32>() + STRIKES.iter().map(|at| knock(*at, 6.0)).sum::<f32>() + knock(PLANKED, 7.0);
        let at = stenciled(small);
        if f < PLANKED {
            if waste.struck > 0 {
                waste.round.pulled(s, CANARY, (0.0, 0.0), [1.0, 1.0]);
            }
            // Each has its place across the sheet, and there's nothing of the next one to the left of its own.
            let down = MASKS.iter().filter(|at| f >= **at + 1.0).count();
            if down > 0 {
                while waste.on_scraps == 0 {
                    waste.ready(f, small);
                }
                let all = (0..down).map(stencil).fold(Path::default(), Path::and);
                s.fill(&all, &at.then(Map::shift(3.0, 4.0)), faint([8, 12, 14], 0.5));
                waste.put_down(s, at.at(([0.95, 2.06, 9.0][down.min(3) - 1], 0.0)).0);
            }
            for (i, from) in MASKS.iter().enumerate().filter(|(_, from)| (0.0..1.0).contains(&(f - **from))) {
                let high = 1.0 - (f - from);
                let m = at.then(put(-320.0 * 0.12 * high, -240.0 * 0.12 * high - 20.0 * high, 1.0 + 0.12 * high, 0.0));
                s.fill(&stencil(i), &m.then(Map::shift(12.0, 18.0)), faint([8, 12, 14], 0.4));
                s.fill(&stencil(i), &m, SUGAR);
            }
            return shifted(s, shake);
        }
        if waste.kept.is_empty() {
            while waste.edge.is_empty() || waste.on_scraps <= STRIKES.len() {
                waste.ready(f, small);
            }
            let under = (f >= PEELS).then(|| s.pixels().as_chunks::<4>().0.to_vec());
            waste.plank(s);
            if let Some(under) = under {
                s.pixels_mut().as_chunks_mut::<4>().0.copy_from_slice(&under);
            }
        }
        if f < PEELS {
            s.pixels_mut().as_chunks_mut::<4>().0.copy_from_slice(&waste.kept);
            return shifted(s, shake);
        }
        let dropped = ((f - DROPPED) / 30.0).max(0.0);
        let fallen = 3.0 * dropped + 1500.0 * dropped * dropped;
        let off = Map::turn(-0.5 * dropped - 2.4 * dropped * dropped).about((40.0, 20.0)).then(Map::shift(0.0, fallen));
        if dropped <= 0.0 {
            holed(s, &waste.kept, &waste.masks);
        } else if fallen < 700.0 {
            thrown(s, &waste.kept, &waste.masks, true, [0.0, 0.0, 640.0, 480.0], off);
        }
        // The drop's the last thing on it, as ever.
        if f >= DRIPS && fallen < 700.0 {
            let fat = 1.0 + 0.16 * rung((f - DRIPS) / 30.0, 9.0, 20.0);
            s.fill(&name().drop, &Map::scale(fat, fat).about((0.555, 0.62)).then(at).then(off), printed(CANARY, RED));
        }
        for i in [2usize, 1, 0] {
            // The one on the right first: they're taken by the corner, up and away.
            let since = ((f - PEELS - (2 - i) as f32 * 3.5) / 30.0).max(0.0);
            let [l, t, r, b] = stencil(i).moved(&at).bounds();
            let up = 1.0 + 1.1 * since;
            let m = Map::scale(up, up).then(Map::turn(-since - 5.0 * since * since)).about((l, t)).then(Map::shift(-30.0 * since, -70.0 * since + 1900.0 * since * since));
            if since < 0.62 {
                if since > 0.0 && !small {
                    s.fill(&stencil(i), &at.then(m).then(Map::shift(6.0 + 40.0 * since, 9.0 + 60.0 * since)), faint([8, 12, 14], 0.42));
                }
                thrown(s, &waste.kept, &waste.masks, false, [l - 1.0, t - 1.0, r + 1.0, b + 1.0], m);
            }
        }
    }
}

// --- Rings: a log with the last of the song in it ------------------------------------------------------------------------------------------------

/// Frames of it before the cut, and all told; when the first ring is; when it's all wood; when the name's cut in it, and when the red of that is;
/// when it cracks, and when it opens.
const LOG_CUT: f32 = 38.0;
const LOG_OVER: f32 = 96.0;
const DROPS: f32 = 3.0;
const GROWS: f32 = 6.0;
const GROWN: f32 = 34.0;
const CARVED: f32 = 42.0;
const CRACKS: f32 = 70.0;
const OPENS: f32 = 77.0;
/// How many rings there are, one for each of the last beats.
const RINGS: usize = 14;
/// How many corners a ring has.
const ROUNDS: usize = 80;

struct Log {
    seed: u32,
    /// Where the middle of it is: the eye of the p.
    heart: P,
    /// How far out each ring is, by which way it is from the middle.
    rings: Vec<Vec<P>>,
    /// How thick the dark of each is.
    dark: Vec<f32>,
    press: Press,
    /// How many of them are inked up, and how many have their red.
    inked: (usize, usize),
    /// It with nothing cut in it, with the name in petrol, and with the red of that.
    kept: [Vec<[u8; 4]>; 3],
    bench: Option<Stage>,
    /// How much of each pixel's on the left of the crack, 0 to 255.
    left: Vec<u8>,
}

impl Log {
    fn new(w: usize, h: usize, small: bool, seed: u32, beats: &[(u32, f32, [f32; 8])]) -> Log {
        let heart = stand(small).heart();
        let by = |k: u32| chance(seed, 800 + k);
        // One that isn't there to be had is made up.
        let beat = |i: usize| match beats.len().checked_sub(RINGS - i).and_then(|n| beats.get(n)) {
            Some((_, loud, bands)) => (*loud, *bands),
            None => (0.25 + 0.6 * by(i as u32 + 20), std::array::from_fn(|b| by((i * 8 + b) as u32 + 40))),
        };
        let all: f32 = (0..RINGS).map(|i| 0.45 + beat(i).0.clamp(0.0, 1.0)).sum();
        let (mut far, mut rings, mut dark) = (22.0, Vec::new(), Vec::new());
        // No tree's round: this one's the same way out of it all through.
        let lean: [f32; 3] = std::array::from_fn(|k| by(k as u32) * TAU);
        for i in 0..RINGS {
            let (loud, bands) = beat(i);
            let wide = (0.45 + loud.clamp(0.0, 1.0)) / all * 650.0;
            far += wide;
            let ring = (0..ROUNDS)
                .map(|n| {
                    let a = n as f32 / ROUNDS as f32 * TAU;
                    let bent: f32 = bands.iter().enumerate().map(|(b, v)| (v.clamp(0.0, 1.0) - 0.4) * ((b as f32 + 2.0) * a + b as f32 * 1.7 + lean[0]).sin()).sum();
                    let round = 1.0 + 0.07 * (a + lean[0]).sin() + 0.040 * (2.0 * a + lean[1]).sin() + 0.022 * (5.0 * a + lean[2]).sin();
                    let r = far * round + bent * wide * 0.11;
                    (heart.0 + a.cos() * r, heart.1 + a.sin() * r)
                })
                .collect();
            rings.push(ring);
            dark.push(3.0 + 10.0 * loud.clamp(0.0, 1.0) * wide / 60.0);
        }
        Log { seed, heart, rings, dark, press: Press::new(w, h), inked: (0, 0), kept: Default::default(), bench: None, left: Vec::new() }
    }

    /// The `i`th ring brought in to `k` of the way from the one inside it, and `by` further in.
    fn ring(&self, i: usize, k: f32, by: f32) -> Vec<P> {
        let inner = i.checked_sub(1).and_then(|i| self.rings.get(i));
        self.rings.get(i).map_or(Vec::new(), |ring| {
            ring.iter()
                .enumerate()
                .map(|(n, p)| {
                    let q = inner.and_then(|r| r.get(n)).copied().unwrap_or(self.heart);
                    let (x, y) = (lerp(q.0, p.0, k), lerp(q.1, p.1, k));
                    let (dx, dy) = (x - self.heart.0, y - self.heart.1);
                    let r = dx.hypot(dy).max(0.1);
                    (x - dx / r * by, y - dy / r * by)
                })
                .collect()
        })
    }

    /// What's between two of those.
    fn between(outer: Vec<P>, mut inner: Vec<P>) -> Path {
        inner.reverse();
        Path { runs: vec![outer, inner] }
    }

    /// The first `many` rings inked up, and the red of the first `reds`.
    fn ink(&mut self, many: usize, reds: usize, small: bool) {
        if self.inked.0 > many || self.inked.1 > reds {
            self.press.clean();
            self.inked = (0, 0);
        }
        while self.inked.0 < many {
            let i = self.inked.0;
            let inner = if i == 0 { vec![self.heart; ROUNDS] } else { self.ring(i - 1, 1.0, 1.0) };
            self.press.plates.fill(&Log::between(self.ring(i, 1.0, 0.0), inner), &Map::ID, [0, 0, 255]);
            // It's pale where it grew in the spring, and closer and closer lines till it stops: that's the late wood.
            let dark = self.dark.get(i).copied().unwrap_or(4.0);
            let thin: &[(f32, f32)] = if small { &[] } else { &[(0.34, 0.9), (0.56, 1.3), (0.74, 1.9)] };
            for (k, wide) in thin {
                self.press.plates.fill(&Log::between(self.ring(i, *k, 0.0), self.ring(i, *k, *wide)), &Map::ID, [0, 255, 255]);
            }
            self.press.plates.fill(&Log::between(self.ring(i, 1.0, 0.0), self.ring(i, 1.0, dark)), &Map::ID, [0, 255, 255]);
            self.inked.0 += 1;
        }
        while self.inked.1 < reds.min(many) {
            let i = self.inked.1;
            let dark = self.dark.get(i).copied().unwrap_or(4.0);
            self.press.reds.fill(&Log::between(self.ring(i, 1.0, -1.0), self.ring(i, 1.0, dark * 0.55 + 1.0)), &OFF, [255, 0, 0]);
            self.inked.1 += 1;
        }
    }

    /// How far across the crack is at `y`.
    fn crack(&self, y: f32) -> f32 {
        let bent = |every: f32, from: u32| {
            let at = |n: f32| chance(self.seed, from + n as u32) - 0.5;
            let n = ((y + 40.0) / every).max(0.0);
            lerp(at(n.floor()), at(n.floor() + 1.0), n.fract())
        };
        // It goes along the wood for a while, and then it jumps.
        let off = bent(47.0, 900) * 30.0 + bent(11.0, 930) * 8.0;
        let way = (chance(self.seed, 890) - 0.5) * 0.5;
        self.heart.0 + (y - self.heart.1) * way + off * ((y - self.heart.1).abs() / 40.0).min(1.0)
    }
}

impl Latewood {
    /// How loud each beat is is kept, for a log.
    fn listen(&mut self, air: &Air) {
        let cue = air.cue;
        let many = cue.bands.len();
        let bands: [f32; 8] = std::array::from_fn(|b| cue.bands.get(b * many / 8).copied().unwrap_or(0.0));
        if self.beats.last().is_some_and(|b| cue.beat < b.0) {
            self.beats.clear();
        }
        match self.beats.last_mut() {
            Some(last) if last.0 == cue.beat => {
                last.1 = last.1.max(cue.loud);
                last.2.iter_mut().zip(bands).for_each(|(a, b)| *a = a.max(b));
            }
            _ => {
                if self.beats.len() >= RINGS + 2 {
                    self.beats.remove(0);
                }
                self.beats.push((cue.beat, cue.loud, bands));
            }
        }
    }

    fn rings(&mut self, s: &mut Stage, t: f32, air: &Air) {
        let f = t * 30.0 + LOG_CUT;
        let small = s.small();
        if self.log.as_ref().is_none_or(|l| l.seed != air.seed || l.press.plates.w != s.w || l.press.plates.h != s.h || (f < GROWS && l.inked.0 > 0)) {
            self.log = Some(Log::new(s.w, s.h, small, air.seed, &self.beats));
        }
        let Some(log) = &mut self.log else { return };
        let stock = stock_of(air, 3);
        let at = stand(small).map();
        let knock = |at: f32, by: f32| if f >= at { by * rung((f - at) / 30.0, 12.0, 14.0) } else { 0.0 };
        let many = (((f - GROWS) / 2.0).floor() + 1.0).clamp(0.0, RINGS as f32) as usize;
        let reds = (((f - GROWS - LATE) / 2.0).floor() + 1.0).clamp(0.0, RINGS as f32) as usize;
        if f < GROWN {
            if many > 0 {
                log.ink(many, reds, small);
                if let Some(outer) = log.rings.get(many - 1) {
                    s.fill(&Log::between(outer.clone(), log.ring(many - 1, 1.0, 14.0)), &Map::shift(5.0, 7.0), faint([8, 12, 14], 0.45));
                }
                log.press.pulled(s, stock, (0.0, 0.0), [0.96, 0.96]);
            }
            // The one thing of hers that's ever early.
            let down = span(f, 0.0, DROPS);
            let big = if f < DROPS { 1.25 } else { 1.0 + 0.45 * rung((f - DROPS) / 30.0, 8.0, 15.0) };
            let m = Map::scale(big, if f < DROPS { big * 1.3 } else { 2.0 - big }).about((0.555, 0.62)).then(at).then(Map::shift(0.0, -330.0 * (1.0 - down * down)));
            s.fill(&name().drop, &m, printed(stock, RED));
            return shifted(s, knock(DROPS, 5.0));
        }
        // How far it's got; and one thing more is made while there's nothing else to do.
        let stage = if f < CARVED { 0 } else if f < CARVED + LATE { 1 } else { 2 };
        let under = (f >= OPENS && log.left.is_empty()).then(|| s.pixels().as_chunks::<4>().0.to_vec());
        let mut made = false;
        while log.kept[stage].is_empty() || (f >= OPENS && log.left.is_empty()) {
            log.more(stock, &at, small);
            made = true;
        }
        if !made {
            log.more(stock, &at, small);
        }
        if let Some(under) = under {
            s.pixels_mut().as_chunks_mut::<4>().0.copy_from_slice(&under);
        }
        if f < OPENS {
            s.pixels_mut().as_chunks_mut::<4>().0.copy_from_slice(&log.kept[stage]);
            if stage == 0 {
                s.fill(&name().drop, &at, printed(stock, RED));
            }
            if f >= CRACKS {
                // It runs both ways from the drop.
                let far = 420.0 * span(f, CRACKS, OPENS - CRACKS - 1.0).powi(2) + 24.0;
                let points: Vec<P> = (0..=60).map(|n| log.heart.1 - far + n as f32 * far / 30.0).map(|y| (log.crack(y), y)).collect();
                let wide = 3.0 + 5.0 * span(f, CRACKS, OPENS - CRACKS);
                s.fill(&Path::ribbon(&points, |k| wide * (k * PI).sin().max(0.0)), &Map::ID, [18, 12, 12]);
            }
            return shifted(s, knock(CARVED, 7.0) + knock(CARVED + LATE, 5.0) + knock(CRACKS, 5.0) + knock(CRACKS + 3.0, 4.0));
        }
        let since = (f - OPENS) / 30.0;
        let far = 14.0 + 120.0 * since + 1900.0 * since * since;
        let (left, right) = (Map::turn(-0.10 * since - 1.1 * since * since).about((0.0, 520.0)).then(Map::shift(-far * 0.55, far * 0.10)), Map::turn(0.08 * since + 0.9 * since * since).about((640.0, 560.0)).then(Map::shift(far, far * 0.14)));
        // The wood where it's split, and its shade on what's behind.
        let edge: Vec<P> = (-1..=39).map(|n| n as f32 * 13.0).map(|y| (log.crack(y), y)).collect();
        for (m, way) in [(left, 1.0), (right, -1.0)] {
            let side = |by: f32| {
                let mut run = edge.clone();
                run.extend(edge.iter().rev().map(|p| (p.0 + way * by + (p.1 * 0.37).sin() * 2.0, p.1)));
                Path::of(run)
            };
            s.fill(&side(26.0), &m, faint([8, 10, 12], 0.45));
            s.fill(&side(13.0), &m, [122, 62, 24]);
            s.fill(&side(8.0), &m, [222, 160, 84]);
        }
        thrown(s, &log.kept[2], &log.left, false, [0.0, 0.0, 640.0, 480.0], left);
        thrown(s, &log.kept[2], &log.left, true, [0.0, 0.0, 640.0, 480.0], right);
    }
}

impl Log {
    /// The next thing it needs: itself with nothing in it, with the name in petrol, with the red, and which side of the crack's which.
    fn more(&mut self, stock: Rgb, at: &Map, small: bool) {
        let (w, h) = (self.press.plates.w, self.press.plates.h);
        let Some(n) = self.kept.iter().position(Vec::is_empty) else {
            if self.left.is_empty() {
                let k = self.press.plates.k;
                self.left = (0..h)
                    .flat_map(|y| {
                        let edge = self.crack(y as f32 / k) * k;
                        (0..w).map(move |x| ((edge - x as f32).clamp(0.0, 1.0) * 255.0) as u8)
                    })
                    .collect();
            }
            return;
        };
        let name = name();
        match n {
            0 => self.ink(RINGS, RINGS, small),
            1 => {
                // There's a clear way cut round it, and what's round its middle is gone altogether.
                let wide = if small { 0.0 } else { 0.036 };
                let [l, t, r, b] = name.drop.bounds();
                let around = fatter(&name.p, wide).and(fatter(&name.h, wide)).and(fatter(&name.one, wide)).and(Path::rect(l, t, r - l, b - t));
                self.press.plates.fill(&around, at, [0, 0, 255]);
                self.press.reds.fill(&around, at, [0; 3]);
                if !small {
                    let n = stand(small);
                    let block = Path::rect(n.left + 0.565 * n.cap, n.top + 1.02 * n.cap, (WIDE - 0.565) * n.cap + 9.0, 0.375 * n.cap);
                    self.press.plates.fill(&block, &Map::ID, [0, 0, 255]);
                    self.press.reds.fill(&block, &Map::ID, [0; 3]);
                    motto(&mut self.press, &Map::ID, true, false);
                }
                self.press.first(&name.p, at);
                self.press.first(&name.h, at);
                self.press.red(&name.drop, &Map::scale(1.05, 1.05).about((0.555, 0.62)).then(*at));
            }
            _ => {
                self.press.red(&name.one, &at.then(if small { Map::ID } else { OFF }));
                if !small {
                    motto(&mut self.press, &Map::ID, false, true);
                }
            }
        }
        let bench = self.bench.get_or_insert_with(|| Stage::new(w, h));
        self.press.pulled(bench, stock, (0.0, 0.0), [0.97, 0.98]);
        self.kept[n] = bench.pixels().as_chunks::<4>().0.to_vec();
        if n == 2 {
            self.bench = None;
        }
    }
}

// --- The video, printed -----------------------------------------------------------------------------------------------------------------------

/// How wide the paper is round a video, in units; and how late its red is, in seconds.
const MARGIN: f32 = 13.0;
const BEHIND: f64 = 5.0 / 30.0;
/// How many red plates are kept, at the most: a sixth of a second of them, however many pictures there are in one.
const REDS: usize = 16;

/// How deep a block of wood's cut at each place, 256 by 256 and the same past its edges, 0 to 255: what's darker than that prints. In lines, along
/// the grain, four pixels apart.
fn engraved() -> &'static [u8] {
    static TILE: OnceLock<Vec<u8>> = OnceLock::new();
    TILE.get_or_init(|| {
        (0..65536usize)
            .map(|i| {
                let (x, y) = (i % 256, i / 256);
                let cloud = |x: usize, y: usize| clouds()[(y & 255) * 256 + (x & 255)];
                // A little downhill, and never quite straight: it's cut by hand.
                let line = ((y as f32 + x as f32 * 0.25 + cloud(x, y + 40) * 11.0) / 4.0).fract();
                let line = (line * 2.0 - 1.0).abs();
                let rough = (chance(x as u32 + 70, y as u32 + 8000) - 0.5) * 0.16;
                ((0.10 + 0.80 * line + rough).clamp(0.02, 0.98) * 255.0) as u8
            })
            .collect()
    })
}

/// The video's red plates, each with when it was made; how far off the red is, and since which kick; and how dark and how light the video's been.
#[derive(Default)]
struct Plates {
    reds: Vec<(f64, Vec<u8>)>,
    first: Vec<u8>,
    off: P,
    kicks: Option<u32>,
    levels: Option<[f32; 2]>,
    last: f64,
}

impl Plates {
    /// How light the darkest and the lightest of it are, 0 to 255, following it slowly but where it's another picture altogether.
    fn level(&mut self, px: &[[u8; 4]], since: f32) -> [f32; 2] {
        let mut many = [0u32; 256];
        let step = (px.len() / 6000).max(1) | 1;
        let mut all = 0u32;
        for p in px.iter().step_by(step) {
            many[usize::from(p[1])] += 1;
            all += 1;
        }
        let at = |share: f32| {
            let mut left = (all as f32 * share) as u32;
            many.iter().position(|n| if *n > left { true } else { left -= n; false }).unwrap_or(255) as f32
        };
        let dark = at(0.03).min(90.0);
        let new = [dark, at(0.96).max(dark + 90.0)];
        let k = 1.0 - (-since * 3.0).exp();
        let now = match self.levels {
            Some(was) if (was[0] - new[0]).abs() + (was[1] - new[1]).abs() < 90.0 => std::array::from_fn(|i| lerp(was[i], new[i], k)),
            _ => new,
        };
        self.levels = Some(now);
        now
    }
}

/// Every color there can be of so much petrol and so much red on `stock`, 64 steps of each.
fn mixes(stock: Rgb) -> Vec<[u8; 4]> {
    (0..4096usize)
        .map(|i| {
            let much = [(i / 64) as f32 / 63.0, (i % 64) as f32 / 63.0];
            let c: [f32; 3] = std::array::from_fn(|c| {
                [PETROL, RED].iter().zip(much).fold(f32::from(stock[c]) / 255.0, |v, (ink, much)| v * (1.0 - much * (1.0 - ink.through[c])) + much * ink.body[c])
            });
            let [r, g, b] = c.map(|v| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
            [b, g, r, 255]
        })
        .collect()
}

impl Latewood {
    /// A video as she has it: two plates, and the red one a sixth of a second old. What's still very nearly fits; what dances comes apart.
    fn print(&mut self, s: &mut Stage, air: &Air) {
        let now = air.cue.t;
        let paused = self.pasted.last.is_some_and(|last| now >= last && now - last < 0.1);
        let fits = paused && self.pasted.began.is_some_and(|began| now - began > BEHIND);
        let (w, h, small, edge) = (s.w, s.h, s.small(), if s.small() { 0 } else { (MARGIN * s.k) as usize });
        let plates = &mut self.plates;
        if plates.first.len() != w * h || now < plates.last || now - plates.last > 0.7 {
            plates.reds.clear();
            plates.levels = None;
        }
        let since = (now - plates.last).clamp(0.0, 1.0) as f32;
        plates.last = now;
        // Each kick knocks it out of register, some other way, and there it is until the next.
        if plates.kicks != Some(air.cue.kicks) {
            plates.kicks = Some(air.cue.kicks);
            let by = |k: u32| air.chance(air.cue.kicks.wrapping_mul(4).wrapping_add(9000 + k));
            let (far, way) = (2.6 + 3.0 * air.heat * by(1), by(2) * TAU);
            plates.off = (way.cos() * far, way.sin() * far);
        }
        let off = if fits || small { (0, 0) } else { (plates.off.0.round() as i64, plates.off.1.round() as i64) };
        let px = s.pixels_mut().as_chunks_mut::<4>().0;
        let [dark, bright] = plates.level(px, since);
        // What each lightness is on either plate.
        let deep = |i: usize, bend: f32, most: f32| {
            let v = 1.0 - ((i as f32 - dark) / (bright - dark)).clamp(0.0, 1.0);
            (v.powf(bend) * most * 255.0) as u8
        };
        let first: [u8; 256] = std::array::from_fn(|i| deep(i, 1.15, 1.0));
        // The red block has few tones in it: it's red, or it isn't.
        let red: [u8; 256] = std::array::from_fn(|i| (smooth((f32::from(deep(i, 0.9, 1.0)) / 255.0 - 0.5) * 1.5 + 0.55) * 255.0) as u8);
        plates.first.resize(w * h, 0);
        // This picture's red goes in the place of the oldest there is that's no use any more.
        let old = plates.reds.iter().position(|(at, _)| now - at > BEHIND * 1.6).filter(|_| plates.reds.len() > 2);
        let mut mine = match old {
            Some(i) => plates.reds.swap_remove(i).1,
            None if plates.reds.len() >= REDS => plates.reds.swap_remove(plates.reds.iter().enumerate().min_by(|a, b| a.1.0.total_cmp(&b.1.0)).map_or(0, |r| r.0)).1,
            None => Vec::new(),
        };
        mine.resize(w * h, 0);
        for ((p, a), r) in px.iter().zip(plates.first.iter_mut()).zip(mine.iter_mut()) {
            *a = first[(usize::from(p[2]) * 3 + usize::from(p[1])) >> 2];
            // Where there's petrol already there's less red: a dark that's all of both is only brown.
            let much = u32::from(red[(usize::from(p[1]) + usize::from(p[0])) >> 1]);
            *r = ((much * (256 - ((u32::from(*a) * 160) >> 8))) >> 8) as u8;
        }
        plates.reds.push((now, mine));
        // The newest that's late enough; or the oldest there is.
        let late = if fits { 0.0 } else { BEHIND - 0.004 };
        let from = plates.reds.iter().filter(|(at, _)| now - at >= late).max_by(|a, b| a.0.total_cmp(&b.0)).or_else(|| plates.reds.iter().min_by(|a, b| a.0.total_cmp(&b.0)));
        let Some((_, from)) = from else { return };
        let mixes = self.mixes.get_or_insert_with(|| mixes(CANARY));
        let (cut, takes) = (engraved(), takes());
        let bare = (air.bare.clamp(0.0, 1.0) * 256.0) as u32;
        for y in 0..h {
            let there = y >= edge && y + edge < h;
            let row = &mut px[y * w..(y + 1) * w];
            let first = &plates.first[y * w..(y + 1) * w];
            let from_y = (y as i64 - off.1).clamp(0, h as i64 - 1) as usize;
            let red = &from[from_y * w..(from_y + 1) * w];
            let line = &cut[(y & 255) * 256..][..256];
            let grain = &takes[(y & 255) * ROW..][..256];
            for (x, p) in row.iter_mut().enumerate() {
                let (a, r) = if small {
                    (u32::from(first[x]), u32::from(red[x]))
                } else {
                    let inside = there && x >= edge && x + edge < w;
                    let r = red[(x as i64 - off.0).clamp(0, w as i64 - 1) as usize];
                    let g = grain[x & 255][0] as u32;
                    if inside {
                        let a = ((i32::from(first[x]) - i32::from(line[x & 255])) * 3 + 128).clamp(0, 255) as u32;
                        ((a * (256 - g)) >> 8, (u32::from(r) * (256 - g)) >> 8)
                    } else {
                        (0, 0)
                    }
                };
                let c = mixes[((a >> 2) << 6 | (r >> 2)) as usize & 4095];
                if bare == 0 {
                    *p = c;
                } else {
                    *p = std::array::from_fn(|i| ((u32::from(c[i]) * (256 - bare) + u32::from(p[i]) * bare) >> 8) as u8);
                }
            }
        }
    }
}

// --- Jobs: the small things she prints ---------------------------------------------------------------------------------------------------------

/// A line of a job: what's on it, how tall, whether it's red, and how far down it is.
struct Row {
    path: Path,
    red: bool,
    cap: f32,
}

/// A job: a sheet with lines on it, each as wide as the sheet has room for.
struct Bill {
    /// What it was made of, to tell whether it's still that.
    of: String,
    rows: Vec<(f32, Row)>,
    w: f32,
    h: f32,
    at: P,
    turn: f32,
}

/// How far from its edges a job's lines keep, and what's between two of them.
const ROUND: f32 = 13.0;
const LEAD: f32 = 7.0;

/// `text` out of the `n`th drawer, in as many lines as it takes for none to be lower than `least`, each as wide as `measure`: and what's too short
/// for that at its tallest, `most`, has a rule on either side of it.
fn lines(n: usize, text: &str, red: bool, measure: f32, least: f32, most: f32) -> Vec<Row> {
    let text = text.trim();
    let mut out: Vec<Row> = Vec::new();
    if text.is_empty() {
        return out;
    }
    let mut parts = vec![text.to_string()];
    for many in 1..=4 {
        parts = split(text, many);
        if parts.iter().all(|p| measure / set(n, p).1.max(0.01) >= least) {
            break;
        }
    }
    for (i, part) in parts.iter().enumerate() {
        let (path, wide) = set(n + i, part);
        let cap = (measure / wide.max(0.01)).min(most);
        let left = (measure - wide * cap) / 2.0;
        let mut path = path.moved(&put(left, 0.0, cap, 0.0));
        if left > 16.0 {
            for x in [0.0, measure - left + 8.0] {
                path = path.and(Path::rect(x, cap * 0.32, left - 8.0, cap * 0.16)).and(Path::rect(x, cap * 0.58, left - 8.0, cap * 0.06));
            }
        }
        // Some alphabets go a good way under the line, or over it.
        let [_, top, _, low] = path.bounds();
        if low > cap * 1.3 || top < cap * -0.2 {
            out.push(Row { path: path.moved(&Map::shift(0.0, -top)), red, cap: low - top });
        } else {
            out.push(Row { path, red, cap });
        }
    }
    out
}

/// `text` in `many` parts as like in length as can be, between words where there are any.
fn split(text: &str, many: usize) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut from = 0;
    for i in 1..many {
        let ideal = from + (chars.len() - from) / (many - i + 1);
        let gap = (from + 1..chars.len()).filter(|c| chars[*c].is_whitespace()).min_by_key(|c| c.abs_diff(ideal));
        let to = match gap {
            Some(gap) => gap,
            None if chars.len() - from > 12 && !text.contains(' ') => ideal,
            None => break,
        };
        out.push(chars[from..to].iter().collect::<String>().trim().to_string());
        from = to;
    }
    out.push(chars[from..].iter().collect::<String>().trim().to_string());
    out.retain(|p| !p.is_empty());
    out
}

impl Bill {
    fn new(of: String, rows: Vec<Row>, w: f32, at: impl Fn(f32) -> P, turn: f32) -> Bill {
        let mut y = ROUND;
        let rows: Vec<(f32, Row)> = rows
            .into_iter()
            .map(|row| {
                let top = y;
                y += row.cap + LEAD;
                (top, row)
            })
            .collect();
        let h = y - LEAD + ROUND;
        Bill { of, rows, w, h, at: at(h), turn }
    }

    /// The corners a staple's through, torn off the rest: `i` is 0 for the left one.
    fn corner(&self, i: usize) -> Vec<P> {
        let jag = [(0.0, 30.0), (9.0, 25.0), (12.0, 27.5), (19.0, 19.0), (24.0, 20.0), (28.0, 11.0), (33.0, 9.0), (37.0, 0.0)];
        jag.iter().map(|p| if i == 0 { *p } else { (self.w - p.0 * 0.9, p.1 * 1.1) }).collect()
    }

    /// The sheet without the corners that are gone.
    fn body(&self, torn: [bool; 2]) -> Path {
        let mut run = Vec::new();
        if torn[0] { run.extend(self.corner(0)) } else { run.push((0.0, 0.0)) }
        if torn[1] { run.extend(self.corner(1).into_iter().rev()) } else { run.push((self.w, 0.0)) }
        run.extend([(self.w, self.h), (0.0, self.h)]);
        Path::of(run)
    }

    /// It comes down, is blank, is printed in petrol, and `late` frames after it's put up its red is there too; and it's torn off its `staples`.
    #[allow(clippy::too_many_arguments, reason = "each is one thing about a job")]
    fn show(&self, press: &mut Press, s: &mut Stage, stock: Rgb, t: f32, left: f32, late: f32, staples: [bool; 2]) {
        let f = t * 30.0;
        // When it's torn, and when what's left of it goes.
        let torn = 26.0 - left * 30.0;
        let high = 1.0 - span(f, 0.0, 2.5);
        let hit = |at: f32| if f >= at { 1.6 * rung((f - at) / 30.0, 14.0, 17.0) } else { 0.0 };
        let there = put(-self.w / 2.0, -self.h / 2.0, 1.0, 0.0)
            .then(put(self.at.0 + self.w / 2.0, self.at.1 + self.h / 2.0 + hit(2.5) + hit(5.0) + hit(late) * 1.6 - 60.0 * high * high, 1.0 + 0.16 * high, self.turn - 0.05 * high));
        // Off it comes: it swings from the last corner that holds, and that goes too.
        let gone = (torn / 30.0).max(0.0);
        let hinge = if staples[1] { (self.w - 20.0, 12.0) } else { (20.0, 12.0) };
        let way = if staples[1] { 1.0 } else { -1.0 };
        let off = put(0.0, 0.0, 1.0, way * -3.2 * gone).about(hinge).then(there).then(Map::shift(way * -90.0 * gone, 60.0 * gone + 1900.0 * gone * gone));
        let off = if torn > 0.0 { off } else { there };
        let is_torn = torn > 0.0;
        let body = self.body(staples.map(|st| st && is_torn));
        let lift = 3.0 + 18.0 * high + 40.0 * gone.min(0.5);
        s.fill(&body, &off.then(Map::shift(lift * 0.7, lift)), faint([8, 12, 14], 0.46 - 0.2 * high));
        press.paper(&body, &off);
        let fresh = f >= 5.0;
        if fresh {
            press.first(&Path::rect(4.5, 4.5, self.w - 9.0, 1.4).and(Path::rect(4.5, self.h - 5.9, self.w - 9.0, 1.4)), &off);
            for (top, row) in &self.rows {
                let m = Map::shift(ROUND, *top).then(off);
                if !row.red {
                    press.first(&row.path, &m);
                } else if f >= late {
                    press.red(&row.path, &m.then(Map::shift(1.5, -1.0)));
                }
            }
        }
        // There's most ink on it as it's printed.
        press.pull(s, stock, off.at((0.0, 0.0)), [if f < 7.0 { 1.0 } else { 0.95 }, if f < late + 2.0 { 1.0 } else { 0.96 }]);
        let staple = |s: &mut Stage, m: &Map, i: usize| {
            let x = if i == 0 { 9.0 } else { self.w - 21.0 };
            s.fill(&Path::rect(x, 9.6, 13.0, 2.6), m, faint([10, 14, 16], 0.6));
            s.fill(&Path::rect(x, 8.0, 13.0, 2.2), m, [206, 212, 214]);
        };
        for (i, _) in staples.iter().enumerate().filter(|(_, there)| **there) {
            // What's left on its staple curls a little, and then that's gone as well.
            if is_torn {
                let mut run = self.corner(i);
                run.push(if i == 0 { (0.0, 0.0) } else { (self.w, 0.0) });
                let m = there.then(Map::shift(0.0, 1500.0 * ((torn - 21.0 + i as f32 * 3.0) / 30.0).max(0.0).powi(2)));
                s.fill(&Path::of(run.clone()), &m.then(Map::shift(2.0, 3.0)), faint([8, 12, 14], 0.45));
                s.fill(&Path::of(run), &m, stock);
                s.fill(&Path::ribbon(&self.corner(i), |_| 2.4), &m, mix(stock, [255; 3], 0.6));
                staple(s, &m, i);
            } else if f >= 3.0 {
                staple(s, &there, i);
            }
        }
    }
}

impl Latewood {
    fn bill_of(&mut self, s: &mut Stage, l: &Lines, t: f32, left: f32, air: &Air) {
        let of = format!("{}\n{}\n{}\n{}\n{}\n{}", l.closing, l.title, l.artist, l.source, l.by, air.seed);
        if self.job.as_ref().is_none_or(|j| j.of != of) {
            let (w, least, most) = if l.closing { (452.0, 17.0, 84.0) } else { (392.0, 13.0, 42.0) };
            let measure = w - ROUND * 2.0;
            let set = |most: f32| {
                let mut rows = lines(1, l.artist, false, measure, least, most * 0.62);
                if l.title.trim().is_empty() {
                    // There's always something in red.
                    rows.iter_mut().for_each(|row| row.red = true);
                } else {
                    // In a line or two of the biggest there is; or, if it's too long for that, as many as it takes.
                    let big = lines(0, l.title, true, measure, most * 0.68, most);
                    rows.extend(if big.len() > 2 { lines(0, l.title, true, measure, most * 0.40, most) } else { big });
                }
                rows.extend(lines(2, l.source, false, measure, least * 0.85, most * 0.42));
                if l.closing {
                    rows.extend(lines(3, l.by, false, measure, least * 0.85, most * 0.42));
                }
                rows
            };
            // The one at the end is in the middle, or as much higher as it has to be to keep off the mark, and never taller than there's room for over that.
            const FOOT: f32 = 372.0;
            const TALLEST: f32 = FOOT - 38.0;
            let (mut rows, mut k) = (set(most), 1.0f32);
            while l.closing && k > 0.5 && rows.iter().map(|row| row.cap + LEAD).sum::<f32>() - LEAD + ROUND * 2.0 > TALLEST {
                k *= 0.94;
                rows = set(most * k);
            }
            let turn = -0.012 - 0.014 * air.chance(41);
            let closing = l.closing;
            self.job = Some(Bill::new(of, rows, w, move |h| if closing { (94.0, (240.0 - h / 2.0).min(FOOT - h)) } else { (60.0, 442.0 - h) }, turn));
        }
        let stock = if stock_of(air, 0) == MINT { SUGAR } else { MINT };
        let press = press(&mut self.press, s);
        if let Some(job) = &self.job {
            job.show(press, s, stock, t, left, 14.0, [true, l.closing]);
        }
    }

    fn card(&mut self, s: &mut Stage, text: &str, t: f32, left: f32, air: &Air) {
        if self.job.as_ref().is_none_or(|j| j.of != text) {
            const W: f32 = 254.0;
            let measure = W - ROUND * 2.0;
            // The number in it has a line to itself. If it hasn't got one, that's its last few words.
            let words: Vec<&str> = text.split_whitespace().collect();
            let number = words.iter().position(|w| w.chars().any(|c| c.is_ascii_digit()));
            let (before, it, after) = match number {
                Some(n) => (words[..n].join(" "), words[n].to_string(), words[n + 1..].join(" ")),
                None => {
                    let mut parts = split(text, (text.chars().count() / 15).clamp(1, 6));
                    let last = parts.pop().unwrap_or_default();
                    (parts.join(" "), last, String::new())
                }
            };
            let of = |n: usize, text: &str| -> Vec<Row> {
                let many = (text.chars().count() as f32 / 15.0).round().max(1.0) as usize;
                split(text, many).iter().enumerate().flat_map(|(i, part)| lines(n + i, part, false, measure, 11.0, 30.0)).collect()
            };
            let mut rows = of(1, &before);
            rows.extend(lines(0, &it, true, measure, 20.0, 74.0));
            rows.extend(of(rows.len(), &after));
            // It's never over a face, if there's anywhere for it that isn't.
            let place = |h: f32| {
                let all = [(319.0, 44.0), (67.0, 44.0), (319.0, 372.0 - h), (67.0, 430.0 - h)];
                let over = |p: &P| air.heads.iter().map(|(at, big)| {
                    let r = big * 0.6;
                    let (x, y) = ((at.0 + r).min(p.0 + W) - (at.0 - r).max(p.0), (at.1 + r).min(p.1 + h) - (at.1 - r).max(p.1));
                    x.max(0.0) * y.max(0.0)
                }).sum::<f32>();
                all.into_iter().min_by(|a, b| over(a).total_cmp(&over(b))).unwrap_or(all[0])
            };
            let turn = 0.012 + 0.016 * chance(text.len() as u32, 5);
            self.job = Some(Bill::new(text.to_string(), rows, W, place, turn));
        }
        let stock = if stock_of(air, 0) == MINT { SUGAR } else { MINT };
        let press = press(&mut self.press, s);
        if let Some(job) = &self.job {
            job.show(press, s, stock, t, left, 20.0, [true, true]);
        }
    }

    /// The name in the corner: pressed into the paper with no ink on it, but for the drop.
    fn pressed(&mut self, s: &mut Stage, much: f32, air: &Air) {
        const CAP: f32 = 34.0;
        // Its edge goes a little further than it does, and the foot of its p further down than the rest: all of that's in title safe.
        let at = put(573.0 - WIDE * CAP, 417.0 - CAP, CAP, 0.0);
        let name = name();
        let all = name.p.clone().and(name.h.clone()).and(name.one.clone());
        // Where the paper's pressed down there's an edge round it, and it's dark on the side the light doesn't get to.
        for (x, y) in [(-1.3, -1.3), (1.3, -1.3), (-1.3, 1.3), (2.2, 2.2), (0.6, 2.4), (2.4, 0.6)] {
            s.fill(&all, &at.then(Map::shift(x, y)), faint(WET, much));
        }
        s.fill(&all, &at, faint(CANARY, much));
        let full = 0.94 + 0.16 * air.cue.kick * air.heat;
        s.fill(&name.drop, &Map::scale(full, full).about((0.555, 0.62)).then(at), faint(VERMILION, much));
    }
}

/// The strips over a paused song: when they went up, when they were last there, and how they look once they lie flat, over black, with how much
/// of each pixel is them.
#[derive(Default)]
struct Pasted {
    began: Option<f64>,
    last: Option<f64>,
    flat: Vec<([u8; 4], u8)>,
}

/// How long it takes for them to be torn off, in frames, and how long till they lie flat.
const TORN: f64 = 9.0;
const FLAT: f32 = 20.0;

impl Latewood {
    fn postpone(&mut self, s: &mut Stage, air: &Air) {
        let now = air.cue.t;
        if self.pasted.last.is_none_or(|last| now < last || now - last > 0.5) {
            self.pasted = Pasted { began: Some(now), ..Pasted::default() };
        }
        self.pasted.last = Some(now);
        self.strips(s, (now - self.pasted.began.unwrap_or(now)) as f32 * 30.0, 0.0, air);
    }

    /// When it plays again they come off. The first picture of that is like any other, so they're there under what else there is while it's
    /// paused too.
    fn unpasted(&mut self, s: &mut Stage, air: &Air) {
        let (Some(began), Some(last)) = (self.pasted.began, self.pasted.last) else { return };
        let gone = (air.cue.t - last) * 30.0;
        let f = (last - began) as f32 * 30.0;
        if !(0.0..=TORN).contains(&gone) {
            self.pasted = Pasted::default();
        } else if gone > 1.6 || f > FLAT {
            self.strips(s, f.max(9.0), (gone as f32 - 1.6).max(0.0), air);
        }
    }

    /// The two strips `f` frames after the first went up, `off` frames after they began to come off.
    fn strips(&mut self, s: &mut Stage, f: f32, off: f32, air: &Air) {
        if f <= FLAT || off > 0.0 {
            return self.strip_by_strip(s, f, off, air);
        }
        if self.pasted.flat.len() != s.w * s.h {
            let mut bench = [0u8, 255].map(|c| {
                let mut bench = Stage::new(s.w, s.h);
                bench.ground([c; 3]);
                bench
            });
            for bench in &mut bench {
                self.strip_by_strip(bench, f, 0.0, air);
            }
            // What's the same on black as on white is all them; and what isn't is that much less.
            let [black, white] = &bench;
            self.pasted.flat = black.pixels().as_chunks::<4>().0.iter().zip(white.pixels().as_chunks::<4>().0).map(|(b, w)| (*b, 255 - w[1].saturating_sub(b[1]))).collect();
        }
        for (p, (c, a)) in s.pixels_mut().as_chunks_mut::<4>().0.iter_mut().zip(&self.pasted.flat) {
            match a {
                0 => {}
                255 => *p = *c,
                a => *p = std::array::from_fn(|i| c[i].saturating_add((u32::from(p[i]) * (255 - u32::from(*a)) / 255) as u8)),
            }
        }
    }

    fn strip_by_strip(&mut self, s: &mut Stage, f: f32, off: f32, air: &Air) {
        let small = s.small();
        // How tall a strip is, how tall what's on it, and how long that may be: on a screen it goes across title safe, and the strips off both sides.
        let (tall, most, long) = if small { (128.0, 96.0, 590.0) } else { (112.0, 84.0, 498.0) };
        let text = t::LATEWOOD_POSTPONED.t().to_uppercase();
        let word = word(cast_for(&text, &IMPACT), &text, 0.02);
        let cap = f32::min(most, long / word.wide.max(0.1));
        // Where the word's cut in two: between two letters of it, the nearest to its middle.
        let cut = word.letters.iter().skip(1).map(|l| l.x).min_by(|a, b| (a - word.wide / 2.0).abs().total_cmp(&(b - word.wide / 2.0).abs())).unwrap_or(word.wide / 2.0);
        let seam = (cut - word.wide / 2.0) * cap - 1.0;
        let stock = if stock_of(air, 0) == MINT { SUGAR } else { MINT };
        for i in 0..2usize {
            let since = f - i as f32 * 4.5;
            if since < 0.0 {
                continue;
            }
            let high = 1.0 - span(since, 0.0, 2.0);
            let side = if i == 0 { -1.0 } else { 1.0 };
            let away = (off - (1 - i) as f32 * 1.5).max(0.0);
            let hit = if since > 2.0 { 2.4 * rung((since - 2.0) / 30.0, 15.0, 18.0) } else { 0.0 };
            let turn = -0.205 + side * 0.010 + side * 0.10 * high + side * 0.05 * away;
            let m = Map::scale(1.0 + 0.10 * high, 1.0 + 0.10 * high)
                .then(put(320.0 + side * 8.0 * away * away, 238.0 + i as f32 * 7.0 + hit - 26.0 * high + 7.0 * away * away, 1.0, turn));
            let (l, r) = if i == 0 { (-420.0, seam + 24.0) } else { (seam - 3.0, 420.0) };
            // Its ends were torn, not cut.
            let mut run = vec![(l, -tall / 2.0), (r, -tall / 2.0)];
            run.extend((1..9).map(|n| (r + (air.chance(500 + n + i as u32 * 20) - 0.5) * 8.0, -tall / 2.0 + tall * n as f32 / 9.0)));
            run.extend([(r, tall / 2.0), (l, tall / 2.0)]);
            run.extend((1..9).map(|n| (l + (air.chance(540 + n + i as u32 * 20) - 0.5) * 8.0, tall / 2.0 - tall * n as f32 / 9.0)));
            let strip = Path::of(run);
            s.fill(&strip, &m.then(Map::shift(2.0 + 10.0 * high, 4.0 + 20.0 * high)), faint([8, 12, 14], 0.5));
            let p = press(&mut self.press, s);
            p.paper(&strip, &m);
            if !small {
                // What's on it is its half of the word; the second isn't put quite up to the first.
                let at = put(-word.wide * cap / 2.0 + i as f32 * 5.0, -cap / 2.0, cap, 0.0).then(m);
                let half = word.letters.iter().filter(|l| (l.x + 0.01 < cut) == (i == 0)).fold(Path::default(), |all, l| all.and(l.path.moved(&Map::shift(l.x, 0.0))));
                p.red(&half, &at);
                p.first(&Path::rect(l, -tall / 2.0 + 6.0, r - l, 3.0).and(Path::rect(l, tall / 2.0 - 9.0, r - l, 3.0)), &m);
            }
            p.pull(s, stock, m.at((0.0, 0.0)), [0.95, 1.0]);
            if !small {
                // It went up wet, and in a hurry.
                for n in 0..5u32 {
                    let by = |k: u32| air.chance(560 + n * 5 + k + i as u32 * 40);
                    let (x, y, long) = (lerp(l + 90.0, r - 60.0, by(0)), (by(1) - 0.5) * tall * 0.5, 26.0 + 50.0 * by(2));
                    let way = (by(3) - 0.5) * 1.6 + PI / 2.0;
                    let ends = [(x - way.cos() * long / 2.0, y - way.sin() * long / 2.0), (x + way.cos() * long / 2.0, y + way.sin() * long / 2.0)];
                    s.fill(&Path::ribbon(&ends, |k| 3.0 * (k * PI).sin()), &m, faint([8, 20, 26], 0.20));
                    s.fill(&Path::ribbon(&ends, |k| 2.4 * (k * PI).sin()), &m.then(Map::shift(-1.8, -1.2)), faint([255; 3], 0.34));
                }
            }
        }
    }
}

/// How long after everything else the red comes, in frames.
const LATE: f32 = 5.0;

/// What this play's printed on, for the `n`th thing there is to print.
fn stock_of(air: &Air, n: u32) -> Rgb {
    [CANARY, MINT, SUGAR][((air.chance(300 + n * 7) * 3.0) as usize).min(2)]
}

impl House for Latewood {
    fn ident(&self, n: usize) -> Span {
        let (cut, over, covers) = match n {
            0 => (PILE_CUT, PILE_OVER, (1.0, SHOVED)),
            2 => (WASTE_CUT, WASTE_OVER, (PLANKED, PEELS)),
            3 => (LOG_CUT, LOG_OVER, (GROWN, OPENS)),
            _ => (PIE_CUT, PIE_OVER, (LOCKED, FALLS)),
        };
        Span { before: cut / 30.0, after: (over - cut) / 30.0, covers: ((covers.0 - cut) / 30.0, (covers.1 - cut) / 30.0) }
    }

    fn lay(&mut self, s: &mut Stage, n: usize, t: f32, air: &Air) {
        // What one's made of is a few megabytes, and it isn't asked for again before another has been.
        if n != 0 {
            self.lain = None;
        }
        if n != 1 {
            self.page = None;
        }
        if n != 2 {
            self.waste = None;
        }
        if n != 3 {
            self.log = None;
        }
        match n {
            0 => self.pile(s, t, air),
            2 => self.wasted(s, t, air),
            3 => self.rings(s, t, air),
            _ => self.pie(s, t, air),
        }
    }

    fn treat(&mut self, s: &mut Stage, air: &Air) {
        self.listen(air);
        self.print(s, air);
        self.unpasted(s, air);
    }

    fn credits(&mut self, s: &mut Stage, l: &Lines, t: f32, left: f32, air: &Air) {
        self.bill_of(s, l, t, left, air);
    }

    fn fact(&mut self, s: &mut Stage, text: &str, t: f32, left: f32, air: &Air) {
        self.card(s, text, t, left, air);
    }

    fn bug(&mut self, s: &mut Stage, much: f32, air: &Air) {
        self.pressed(s, much, air);
    }

    fn paused(&mut self, s: &mut Stage, _text: &str, air: &Air) {
        self.postpone(s, air);
    }

    fn mark(&self) -> Mark {
        Mark { ink: [14, 58, 70], paper: CANARY, cast: &IMPACT }
    }
}
