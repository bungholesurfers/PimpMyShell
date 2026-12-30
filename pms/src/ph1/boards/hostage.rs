//! WE HAVE YOUR SONG: a ransom note, and a snapshot of who they've got, a quaver roped to a kitchen chair with today's paper.
//!
//! Its rules, which are what it looks like:
//! - There are two things in the world, toner and pink paper. White's only on what was stuck down by hand, and doesn't survive being copied.
//! - It's copied twice while it's up. A copy keeps what's black and loses what isn't: everything's a little askew, a little thicker and a little
//!   further from what it was, but for the date, which is what the picture's for.
//! - Nothing on the page moves once it's stuck down, but for who's in the snapshot. That takes its chair along; and by the next copy they've got
//!   it back, with all the rope there is.
//! - Nothing's lit but by a flash, in the snapshot, and by the copier's lamp.
//!
//! All of it's drawn as an original first, in how light things are, and then put through a copier (`Copier`), which is what gives it its colors.

use std::f32::consts::{PI, TAU};

use super::super::look::{cast_for, logo};
use super::super::live::Camera;
use super::super::show::{Board, Today};
use crate::feed::fonts::{CONDENSED, Cast, Cut, NORMAL};
use crate::feed::motion::ease::{chance, hop, lerp, out, rung, smooth, span, wiggle};
use crate::feed::motion::ink::{Eye, Path, V3, put, unit};
use crate::feed::motion::letters::{in_order, word};
use crate::feed::motion::sheet::cloud;
use crate::feed::motion::{Paint, Stage, faint};
use crate::feed::pic::Rgb;
use crate::feed::shape::{Map, P};
use crate::lang::ph1 as t;

const TONER: [f32; 3] = [22.0, 22.0, 22.0];
const PINK: [f32; 3] = [244.0, 166.0, 187.0];
const WHITE: [f32; 3] = [253.0, 249.0, 244.0];

// --- An original ------------------------------------------------------------------------------------------------------------------------------

/// What's drawn, before it has a color: how light it is, 0 to 1, as line work, on the pink paper.
const fn line(light: f32) -> Rgb {
    [(light * 255.0) as u8, 0, 0]
}

/// The same, on paper of its own, which is white.
const fn white(light: f32) -> Rgb {
    [(light * 255.0) as u8, 0, 255]
}

/// The same, as a photograph: it's all dots.
const fn photo(light: f32) -> Rgb {
    [(light * 255.0) as u8, 255, 255]
}

const BLACK: Rgb = line(0.0);

/// How copy `n` lay on the glass.
fn askew(n: usize) -> Map {
    [Map::ID, put(6.0, 7.0, 0.985, 0.012), put(-4.0, 16.0, 0.975, -0.022)][n.min(2)]
}

// --- The copier -------------------------------------------------------------------------------------------------------------------------------

/// How far apart its dots are for each copy, along a row: as they're set at 45 degrees, they're 5, 7 and 10 from each other.
const DOTS: [usize; 3] = [7, 10, 14];
/// How long its lamp takes to cross, and when it sets out.
const CROSS: f32 = 0.7;
const COPIES: [f32; 2] = [3.3, 6.1];

/// How many pixels it does at a time, all of them alike.
const RUN: usize = 128;

/// What turns an original into a picture. All of it's in sixteen bits, for a run of pixels to be done eight at a time.
struct Copier {
    /// Each copy's dots: how dark it has to be, at each place in a tile of them, for there to be ink there, of 255.
    dots: [Vec<Vec<i16>>; 3],
    /// Toner's own unevenness, 256 by 256 and a run more: how much of it takes (of 128), where it lands with nothing asking for it, and how its
    /// edges crumble (either way of 0).
    takes: Vec<[i16; 256 + RUN]>,
    strays: Vec<[i16; 256 + RUN]>,
    grain: Vec<[i16; 256 + RUN]>,
    light: Vec<u8>,
    soft: Vec<u8>,
    spare: Vec<u8>,
}

impl Copier {
    fn new() -> Copier {
        let dots = DOTS.map(|n| {
            let at = |x: usize, y: usize| (TAU * (x as f32 + 0.5) / n as f32).cos() * (TAU * (y as f32 + 0.5) / n as f32).cos();
            let mut all: Vec<f32> = (0..n * n).map(|i| at(i % n, i / n)).collect();
            all.sort_by(f32::total_cmp);
            // By its place among all of them, so that as much of a tile is inked as the picture's dark.
            let share = |v: f32| all.partition_point(|a| *a < v) as f32 / all.len() as f32;
            (0..n).map(|y| (0..n + RUN).map(|x| (5.0 + 245.0 * share(at(x % n, y))) as i16).collect()).collect()
        });
        let tile = |of: &dyn Fn(usize, usize) -> f32| -> Vec<[i16; 256 + RUN]> {
            (0..256)
                .map(|y| {
                    let mut row: [i16; 256 + RUN] = std::array::from_fn(|x| if x < 256 { of(x, y) as i16 } else { 0 });
                    row.copy_within(0..RUN, 256);
                    row
                })
                .collect()
        };
        let speck = |x: usize, y: usize, what: u32| chance((y * 256 + x) as u32, what);
        Copier {
            dots,
            takes: tile(&|x, y| {
                let thin = smooth((cloud(x as f32, y as f32, 256.0) - 0.45) * 2.4);
                let pit = if speck(x, y, 5) < 0.01 + thin * 0.06 { 0.55 } else { 1.0 };
                pit * (1.0 - 0.09 * thin - 0.07 * speck(x, y, 6)) * 128.0
            }),
            strays: tile(&|x, y| if speck(x, y, 7) > 0.9988 { 216.0 } else if speck(x, y, 8) > 0.985 { 40.0 } else { 0.0 }),
            grain: tile(&|x, y| (speck(x, y, 9) - 0.5) * 255.0),
            light: Vec::new(),
            soft: Vec::new(),
            spare: Vec::new(),
        }
    }

    /// A part of `s` as copy `n` of what's drawn on it: none, once, or a copy of the copy.
    fn copy(&mut self, s: &mut Stage, n: usize, [x0, y0, x1, y1]: [usize; 4]) {
        let (w, h, n) = (s.w, s.h, n.min(DOTS.len() - 1));
        let (x0, x1, y0, y1) = (x0.min(w), x1.min(w), y0.min(h), y1.min(h));
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        let wide = x1 - x0;
        let px = &mut s.pixels_mut().as_chunks_mut::<4>().0[y0 * w..y1 * w];
        self.light.clear();
        px.chunks_exact(w).for_each(|row| self.light.extend(row[x0..x1].iter().map(|p| p[2])));
        self.soft.clone_from(&self.light);
        if n > 0 {
            spread(&mut self.light, &mut self.spare, wide, 1);
            self.soft.clone_from(&self.light);
            spread(&mut self.soft, &mut self.spare, wide, 2);
        }
        if n > 1 {
            spread(&mut self.light, &mut self.spare, wide, 1);
            spread(&mut self.soft, &mut self.spare, wide, 3);
        }
        let pitch = DOTS[n];
        // How much harder its blacks and whites are than what it's of (in 64ths), how much darker, how rough its edges (in 64ths), and how sharp
        // the edge of a dot is, and of a line (in 16ths).
        let (hard, dark, crumbs): (i16, i16, i16) = [(91, 0, 0), (109, 8, 22), (134, 18, 32)][n];
        let (fine, sharp): (i16, i16) = [(42, 16), (58, 51), (74, 58)][n];
        // The original's its own black, right down to gray, and has white on it; a copy hasn't, but it has dirt.
        let (middle, white, strewn): (i16, i16, i16) = if n == 0 { (127, 1, 0) } else { (143, 0, 1) };
        let pink = PINK.map(|v| v as i16);
        let whiter: [i16; 3] = std::array::from_fn(|c| (WHITE[c] - PINK[c]) as i16 * white);
        let toner = TONER.map(|v| v as i16);
        for (i, ((row, light), soft)) in px.chunks_exact_mut(w).zip(self.light.chunks_exact(wide)).zip(self.soft.chunks_exact(wide)).enumerate() {
            let y = y0 + i;
            let j = (y + n * 91) & 255;
            for (k, ((row, light), soft)) in row[x0..x1].chunks_mut(RUN).zip(light.chunks(RUN)).zip(soft.chunks(RUN)).enumerate() {
                let x = x0 + k * RUN;
                let of = |tile: &[i16], from: usize| -> [i16; RUN] { tile[from..].first_chunk::<RUN>().copied().unwrap_or([0; RUN]) };
                let dots = of(&self.dots[n][y % pitch], x % pitch);
                let (takes, strays, grain) = (of(&self.takes[j], x & 255), of(&self.strays[j], x & 255), of(&self.grain[j], x & 255));
                let (mut own, mut dotted, mut lit, mut gray) = ([0i16; RUN], [0i16; RUN], [0i16; RUN], [0i16; RUN]);
                for ((own, dotted), p) in own.iter_mut().zip(&mut dotted).zip(row.iter()) {
                    (*own, *dotted) = (i16::from(p[0]), i16::from(p[1]) >> 1);
                }
                lit.iter_mut().zip(light).for_each(|(to, v)| *to = i16::from(*v));
                gray.iter_mut().zip(soft).for_each(|(to, v)| *to = i16::from(*v));
                let mut ink = [0i16; RUN];
                for i in 0..RUN {
                    let soft = (((gray[i] - 128) * hard) >> 6) + 128 - dark;
                    let as_dots = ((((dots[i] - soft).clamp(-200, 200) * fine) >> 4) + 128).clamp(0, 255);
                    let as_line = ((((middle + ((grain[i] * crumbs) >> 6) - lit[i]).clamp(-200, 200) * sharp) >> 4) + 128).clamp(0, 255);
                    let laid = as_line + (((as_dots - as_line) * dotted[i]) >> 7);
                    ink[i] = ((laid * takes[i]) >> 7).max(strays[i] * strewn) >> 1;
                }
                let mut out = [[0i16; RUN]; 3];
                for (c, out) in out.iter_mut().enumerate() {
                    for i in 0..RUN {
                        let paper = pink[c] + ((whiter[c] * own[i]) >> 8);
                        out[i] = paper + (((toner[c] - paper) * ink[i]) >> 7);
                    }
                }
                for (i, p) in row.iter_mut().enumerate().take(RUN) {
                    *p = [out[2][i] as u8, out[1][i] as u8, out[0][i] as u8, 255];
                }
            }
        }
    }
}

/// `px`, `w` wide, spread out by `by` each way.
fn spread(px: &mut [u8], spare: &mut Vec<u8>, w: usize, by: usize) {
    let h = px.len() / w.max(1);
    if w < 2 * by + 1 || h < 2 * by + 1 {
        return;
    }
    spare.clear();
    spare.extend_from_slice(px);
    let three = |a: u8, b: u8, c: u8| ((u16::from(a) + 2 * u16::from(b) + u16::from(c) + 2) >> 2) as u8;
    for (to, from) in spare.chunks_exact_mut(w).zip(px.chunks_exact(w)) {
        for (((to, a), b), c) in to[by..w - by].iter_mut().zip(from).zip(&from[by..]).zip(&from[2 * by..]) {
            *to = three(*a, *b, *c);
        }
    }
    for y in by..h - by {
        let row = |y: usize| &spare[y * w..][..w];
        for (((to, a), b), c) in px[y * w..][..w].iter_mut().zip(row(y - by)).zip(row(y)).zip(row(y + by)) {
            *to = three(*a, *b, *c);
        }
    }
}

// --- The scraps -------------------------------------------------------------------------------------------------------------------------------

static HEADLINE: Cast = Cast { role: "the ransom note's headlines", cuts: &[Cut::new("Impact", 400, CONDENSED), Cut::new("Impact", 400, NORMAL), Cut::new("Arial", 900, NORMAL)], track: 0.0 };
static BOOK: Cast = Cast { role: "the ransom note's books", cuts: &[Cut::new("Georgia", 700, NORMAL), Cut::new("Times New Roman", 700, NORMAL)], track: 0.0 };
static TYPED: Cast = Cast { role: "the ransom note's typing", cuts: &[Cut::new("Courier New", 700, NORMAL), Cut::new("Consolas", 700, NORMAL)], track: 0.0 };
static COMIC: Cast = Cast { role: "the ransom note's comics", cuts: &[Cut::new("Comic Sans MS", 700, NORMAL), Cut::new("Segoe Print", 700, NORMAL)], track: 0.0 };
static POEM: Cast = Cast { role: "the ransom note's poems", cuts: &[Cut::new("Palatino Linotype", 700, NORMAL).italic(), Cut::new("Georgia", 700, NORMAL)], track: 0.0 };
static ADVERT: Cast = Cast { role: "the ransom note's adverts", cuts: &[Cut::new("Arial", 900, NORMAL), Cut::new("Segoe UI", 900, NORMAL)], track: 0.0 };
static NEWS: Cast = Cast { role: "the ransom note's newspaper", cuts: &[Cut::new("Times New Roman", 700, NORMAL), Cut::new("Georgia", 700, NORMAL)], track: 0.0 };

/// What a letter was cut out of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Plain,
    Black,
    Column,
    Gray,
    Boxed,
    Night,
    Burst,
}

const KINDS: [(Kind, &Cast); 9] = [
    (Kind::Black, &ADVERT), (Kind::Column, &BOOK), (Kind::Plain, &HEADLINE), (Kind::Gray, &POEM), (Kind::Boxed, &COMIC),
    (Kind::Night, &HEADLINE), (Kind::Plain, &TYPED), (Kind::Burst, &ADVERT), (Kind::Column, &HEADLINE),
];

/// Every face there is on it, to be looked up before it's wanted.
const ALL: [&Cast; 7] = [&HEADLINE, &BOOK, &TYPED, &COMIC, &POEM, &ADVERT, &NEWS];

/// A letter torn out of something: everything of it about its own middle.
struct Scrap {
    /// All of the paper, and what of it has its print still on.
    torn: Path,
    face: Path,
    kind: Kind,
    /// What's printed on it besides the letter.
    print: Path,
    letter: Path,
    at: P,
    turn: f32,
    tall: f32,
    /// When it's down, in seconds.
    lands: f32,
}

/// Round a box about its middle: each side cut with scissors, or torn. `off` is how much further in it's torn, for what's printed on it; `k` is how
/// big everything is, for its tears to go with that.
fn torn(w: f32, h: f32, seed: u32, off: f32, k: f32) -> Path {
    let (w, h) = (w / k, h / k);
    let corners: [P; 4] = std::array::from_fn(|i| {
        let (x, y) = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)][i];
        (x * w / 2.0 + (chance(seed, i as u32) - 0.5) * 7.0, y * h / 2.0 + (chance(seed, 10 + i as u32) - 0.5) * 7.0)
    });
    let mut run = Vec::new();
    for i in 0..4 {
        let (a, b) = (corners[i], corners[(i + 1) % 4]);
        let long = (b.0 - a.0).hypot(b.1 - a.1).max(1.0);
        // Out of it, away from its middle.
        let n = ((b.1 - a.1) / long, -(b.0 - a.0) / long);
        let ripped = chance(seed, 20 + i as u32) < 0.55;
        let steps = if ripped { (long / 4.5) as usize + 1 } else { 1 };
        for j in 0..steps {
            let k = j as f32 / steps as f32;
            let who = seed.wrapping_mul(31).wrapping_add(i as u32 * 977);
            let d = if ripped {
                let wave = wiggle(who, k * long / 17.0, 1.0) * 2.6 + (chance(who, 40 + j as u32) - 0.5) * 2.6;
                let bare = off * (2.8 + 2.6 * wiggle(who ^ 77, k * long / 11.0, 1.0) + 1.4 * chance(who, 300 + j as u32));
                wave - bare
            } else {
                0.0
            };
            run.push((lerp(a.0, b.0, k) + n.0 * d, lerp(a.1, b.1, k) + n.1 * d));
        }
    }
    Path::of(run.into_iter().map(|p| (p.0 * k, p.1 * k)).collect())
}

impl Scrap {
    /// `text`, a letter with whatever hangs on it, at `at` and about `tall`; `n`th of them.
    fn new(text: &str, n: usize, seed: u32, tall: f32) -> Scrap {
        let who = seed.wrapping_mul(7919).wrapping_add(n as u32 * 131 + 17);
        let (kind, cast) = KINDS[(n * 4 + seed as usize % KINDS.len()) % KINDS.len()];
        // Some are small letters, where that's still one letter.
        let small = text.to_lowercase();
        let text = if chance(who, 1) < 0.34 && small.chars().count() == text.chars().count() { small.as_str() } else { text };
        let far = text.chars().any(|c| c as u32 > 0x52f);
        let w = word(cast_for(text, cast), text, 0.0);
        let path = w.path();
        let [l, t, r, b] = if path.runs.is_empty() { [0.0, 0.0, 0.6, 1.0] } else { path.bounds() };
        let tall = tall * lerp(0.84, 1.08, chance(who, 2));
        // As tall as the rest, whatever letter it is; but in other writing, a small one's another letter.
        let size = if far { tall / 1.2 } else { (tall / (b - t).max(0.2)).min(tall * 1.12 / (r - l).max(0.05)).min(tall * 1.5) };
        let letter = path.moved(&put(-(l + r) / 2.0 * size, -(t + b) / 2.0 * size, size, 0.0));
        let (wide, high) = ((r - l) * size, (b - t) * size);
        // A burst has points round it.
        let more = if kind == Kind::Burst { 0.30 } else { 0.0 };
        let (pw, ph) = ((wide + tall * (0.26 + more)).max(tall * (0.52 + more)), (high + tall * (0.24 + more * 0.4)).max(tall * 0.8));
        Scrap::with(letter, kind, (pw, ph), who, tall)
    }

    fn with(letter: Path, kind: Kind, (pw, ph): P, who: u32, tall: f32) -> Scrap {
        let mut print = Path::default();
        match kind {
            // The lines of what it was in the middle of.
            Kind::Column => {
                let step = tall * 0.105;
                for i in 0..(ph / step) as usize {
                    let y = -ph / 2.0 + step * (i as f32 + 0.6);
                    let (mut x, end) = (-pw / 2.0 + tall * 0.04, pw / 2.0 - tall * 0.04);
                    let mut j = 0;
                    while x < end && j < 40 {
                        let long = (tall * lerp(0.06, 0.24, chance(who ^ i as u32, 60 + j))).min(end - x);
                        print.runs.extend(Path::rect(x, y, long, step * 0.42).runs);
                        x += long + tall * 0.045;
                        j += 1;
                    }
                }
            }
            Kind::Boxed => {
                let (x, y) = (pw / 2.0 - tall * 0.05, ph / 2.0 - tall * 0.05);
                let d = tall * 0.055;
                print = Path { runs: vec![vec![(-x, -y), (x, -y), (x, y), (-x, y)], vec![(-x + d, -y + d), (-x + d, y - d), (x - d, y - d), (x - d, -y + d)]] };
            }
            // Its points as far out as its paper goes, whichever way that is.
            Kind::Burst => {
                let (points, turn) = (13, chance(who, 6));
                print = Path::of((0..points * 2).map(|i| {
                    let (s, c) = (turn + i as f32 / points as f32 * PI).sin_cos();
                    // Between a box and an oval.
                    let r = (c.abs().powi(4) + s.abs().powi(4)).powf(-0.25) * if i % 2 == 0 { 0.485 } else { 0.40 };
                    (c * r * pw, s * r * ph)
                }).collect());
            }
            _ => {}
        }
        let k = (tall / 74.0).max(0.02);
        Scrap { torn: torn(pw, ph, who, 0.0, k), face: torn(pw, ph, who, 1.0, k), kind, print, letter, at: (0.0, 0.0), turn: (chance(who, 3) - 0.5) * 0.30, tall, lands: 0.0 }
    }

    /// It, put by `m`, `shade` below it as its shadow and that `dark`.
    fn draw(&self, s: &mut Stage, m: &Map, shade: P, dark: f32) {
        let under = m.then(Map::shift(shade.0, shade.1));
        s.fill(&self.torn, &under, faint(BLACK, dark));
        s.fill(&self.torn, m, white(1.0));
        let mut ink = white(0.0);
        match self.kind {
            Kind::Plain => {}
            Kind::Black => {
                s.fill(&self.face, m, white(0.04));
                ink = white(1.0);
            }
            Kind::Night => {
                let (a, b) = (m.at((0.0, -self.tall * 0.6)), m.at((0.0, self.tall * 0.6)));
                s.fill(&self.face, m, Paint::Along(a, b, &[(0.0, photo(0.02)), (1.0, photo(0.34))]));
                ink = white(1.0);
            }
            Kind::Gray => s.fill(&self.face, m, photo(0.68)),
            Kind::Column => s.fill(&self.print, m, white(0.62)),
            Kind::Boxed => s.fill(&self.print, m, white(0.05)),
            Kind::Burst => {
                s.fill(&self.face, m, white(0.04));
                s.fill(&self.print, m, white(1.0));
            }
        }
        s.fill(&self.letter, m, ink);
    }
}

/// How far apart the note's lines are, for how tall they are.
const LEAD: f32 = 1.2;
/// The longest a word can be before it's broken, in letters.
const LONG: usize = 9;

/// `text`'s words, and each word's letters, with whatever isn't a letter along with the one before it. In writing with no spaces a word's one letter,
/// so that a line can end anywhere.
fn words(text: &str) -> Vec<Vec<String>> {
    let mut words: Vec<Vec<String>> = Vec::new();
    for part in text.split_whitespace() {
        let mut now: Vec<String> = Vec::new();
        for c in part.chars() {
            if !c.is_alphanumeric() && let Some(last) = now.last_mut() {
                last.push(c);
                continue;
            }
            if (c as u32 > 0x2e7f && !(0xfb1d..0xff00).contains(&(c as u32)) || now.len() >= LONG) && !now.is_empty() {
                words.push(std::mem::take(&mut now));
            }
            now.push(c.to_string());
        }
        if !now.is_empty() {
            words.push(now);
        }
    }
    words
}

/// The note: `text`'s letters, each a scrap, in as few lines as keeps them big, in the box from `x`, `y`.
fn note(text: &str, seed: u32, [x, y, w, h]: [f32; 4]) -> Vec<Scrap> {
    let mut every = words(text);
    every.truncate(24);
    let most = every.iter().map(Vec::len).max().unwrap_or(1);
    let broken = |long: usize| -> Vec<Vec<&Vec<String>>> {
        let mut lines: Vec<Vec<&Vec<String>>> = Vec::new();
        let mut now = 0;
        for w in &every {
            match lines.last_mut() {
                Some(last) if now + 1 + w.len() <= long => {
                    last.push(w);
                    now += 1 + w.len();
                }
                _ => {
                    lines.push(vec![w]);
                    now = w.len();
                }
            }
        }
        lines
    };
    let size = |lines: &[Vec<&Vec<String>>]| {
        let long = lines.iter().map(|l| l.iter().map(|w| w.len()).sum::<usize>() as f32 + (l.len() as f32 - 1.0) * 0.4).fold(1.0, f32::max);
        (w / long / 0.98).min(h / lines.len().max(1) as f32 / LEAD).min(84.0)
    };
    let lines = (most..most + 24).map(broken).max_by(|a, b| size(a).total_cmp(&size(b))).unwrap_or_default();
    let tall = size(&lines);
    let (mut all, mut rows) = (Vec::<Scrap>::new(), Vec::new());
    let mut beat = 0.0;
    for line in &lines {
        // One that's read from the right is put down from the right, each letter as it is beside its neighbors.
        let said = line.iter().map(|w| w.concat()).collect::<Vec<_>>().join(" ");
        let drawn = in_order(&said);
        let back = drawn != said;
        let line = if back { words(&drawn) } else { line.iter().map(|w| (*w).clone()).collect() };
        let from = all.len();
        let mut pen = 0.0;
        for (j, word) in line.iter().enumerate() {
            if j > 0 && word.first().is_some_and(|l| l.chars().all(|c| (c as u32) < 0x2e80)) {
                pen += tall * 0.3;
            }
            // A word goes down in one go, and then there's a breath.
            beat += if all.is_empty() { 0.0 } else { 1.3 };
            for l in word {
                let mut scrap = Scrap::new(l, all.len(), seed, tall);
                scrap.lands = beat;
                beat += 1.0;
                let [l, _, r, _] = scrap.torn.bounds();
                scrap.at = (pen - l, (chance(seed, 500 + all.len() as u32) - 0.5) * tall * 0.13);
                pen += r - l - tall * 0.015;
                all.push(scrap);
            }
        }
        if back && let (Some(first), Some(last)) = (all.get(from), all.last()) {
            let both = first.lands + last.lands;
            all[from..].iter_mut().for_each(|scrap| scrap.lands = both - scrap.lands);
            all[from..].reverse();
        }
        // As wide as there's room for, if that isn't much too big beside the rest.
        let k = (w / pen.max(1.0)).min(1.5);
        for scrap in &mut all[from..] {
            let m = Map::scale(k, k);
            for p in [&mut scrap.torn, &mut scrap.face, &mut scrap.print, &mut scrap.letter] {
                *p = p.moved(&m);
            }
            scrap.at = (scrap.at.0 * k, scrap.at.1 * k);
            scrap.tall *= k;
        }
        rows.push((from..all.len(), pen * k, tall * k));
    }
    // And as tall as there's room for, each line not quite under the one above.
    let high: f32 = rows.iter().map(|r| r.2 * LEAD).sum();
    let k = (h / high.max(1.0)).min(1.0);
    let mut top = y + (h - high * k) / 2.0;
    for (i, (which, wide, tall)) in rows.into_iter().enumerate() {
        let left = x + (w - wide * k) * chance(seed, 700 + i as u32);
        let middle = top + tall * k * LEAD / 2.0;
        top += tall * k * LEAD;
        for scrap in &mut all[which] {
            scrap.at = (left + scrap.at.0 * k, middle + scrap.at.1 * k);
            if k < 1.0 {
                for p in [&mut scrap.torn, &mut scrap.face, &mut scrap.print, &mut scrap.letter] {
                    *p = p.moved(&Map::scale(k, k));
                }
                scrap.tall *= k;
            }
        }
    }
    // In seconds; however many there are, they're all down before the snapshot.
    let each = 0.066f32.min(1.18 / beat.max(1.0));
    all.iter_mut().for_each(|scrap| scrap.lands = FIRST + FALL + scrap.lands * each);
    all
}

// --- The snapshot -----------------------------------------------------------------------------------------------------------------------------

/// The snapshot's paper, and the picture on it from (`EDGE`, `EDGE`): its places are the picture's own, in units.
const SNAP: P = (266.0, 354.0);
const EDGE: f32 = 11.0;
const SHOT: P = (244.0, 304.0);

/// Where its middle is on the page, and how big it is there: its paper's edges are inside action safe, on the original and on both copies.
const THERE: P = (470.0, 208.0);
const SIZE: f32 = 0.94;

/// Where the snapshot is on the page, `k` of the way down to it.
fn snapped(k: f32) -> Map {
    put(-SNAP.0 / 2.0, -SNAP.1 / 2.0, 1.0, 0.0).then(put(THERE.0, THERE.1, SIZE * lerp(1.7, 1.0, k * k), lerp(-0.25, 0.055, k)))
}

/// Its picture's edge, `by` further out, going round the other way from its paper's.
fn window(by: f32) -> Vec<P> {
    vec![(EDGE - by, EDGE - by), (EDGE - by, EDGE + SHOT.1 + by), (EDGE + SHOT.0 + by, EDGE + SHOT.1 + by), (EDGE + SHOT.0 + by, EDGE - by)]
}

/// Its paper, with a hole for the picture.
fn card() -> Path {
    let mut card = Path::rect(0.0, 0.0, SNAP.0, SNAP.1);
    card.runs.push(window(-0.8));
    card
}

/// How the hostage is, at one moment.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Held {
    /// How far the chair's got, how high it is, and how far it's tipped, on its right feet or its left.
    x: f32,
    lift: f32,
    tip: f32,
    /// How full its chest is, how far its flag's swung out, and how far its neck's bent.
    breath: f32,
    swing: f32,
    lean: f32,
    /// Whether it's in all the rope there is.
    bound: bool,
    paper: Paper,
}

/// How the newspaper is: how far from where it's tucked, and out from under the rope or not.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Paper {
    x: f32,
    fell: f32,
    turn: f32,
    loose: bool,
}

/// When it hops, how long each takes and how far it gets: it's in more of a hurry as it goes. And again, at the end, in all that rope.
const HOPS: [(f32, f32, f32); 4] = [(4.55, 0.32, 46.0), (4.94, 0.28, 64.0), (5.28, 0.25, 78.0), (5.58, 0.23, 90.0)];
const AGAIN: [(f32, f32, f32); 3] = [(7.98, 0.30, 30.0), (8.40, 0.28, 46.0), (8.76, 0.28, 60.0)];
/// When it first tries the chair, and when, in all that rope, its flag comes up.
const ROCKS: f32 = 4.16;
const PERKS: f32 = 7.55;

impl Held {
    /// As it is `t` seconds along, in copy `n`. It hops for it, `way` 1 to the right and -1 to the left, between the first copy and the second; in
    /// the second it's back, with all the rope there is; and then it's off again.
    fn new(t: f32, n: usize, way: f32) -> Held {
        // It holds its breath while it's copied.
        let still = |at: f32| t - (t - at).clamp(0.0, CROSS);
        let mut held = Held { bound: n > 1, paper: Paper { turn: 0.05, ..Paper::default() }, ..Held::default() };
        if held.bound {
            // Hardly any air, and its flag hangs; then that comes up, this way and that.
            let air = ((still(COPIES[1]) - COPIES[1]) / 0.9 * TAU).sin();
            let up = out(span(t, PERKS, 0.10));
            held.swing = lerp(-0.42 + 0.03 * air, 0.55, up) + 0.5 * up * rung(t - PERKS - 0.10, 3.2, 5.0);
            held.breath = 0.5 * air * (1.0 - up) + up;
        } else {
            let air = still(COPIES[0]) / 1.9 * TAU;
            (held.breath, held.swing) = (air.sin(), 0.10 * (air - 0.9).sin());
            // Whatever's slapped down beside it makes it jump.
            for (at, k) in [(TAPED + 0.09, 1.0), (SIGNED + FALL, 0.6), (SIGNED + FALL + 0.13, 0.5), (SIGNED + FALL + 0.26, 0.5)].into_iter().filter(|(at, _)| (0.0..0.8).contains(&(t - at))) {
                let start = hop(span(t, at, 0.12)) * k;
                held.lift += 7.0 * start;
                held.breath += 1.4 * start;
                held.swing += 0.8 * start - 0.35 * k * (rung(t - at - 0.12, 4.0, 9.0) * span(t, at + 0.12, 0.02));
            }
            // First it rocks, to see whether it can.
            let rock = span(t, ROCKS, 0.08) * (1.0 - span(t, ROCKS + 0.31, 0.05)) * ((t - ROCKS) / 0.18 * TAU).sin();
            held.tip = 0.075 * rock;
            held.lean = -0.5 * rock;
        }
        for (at, long, far) in if held.bound { &AGAIN[..] } else { &HOPS } {
            let k = span(t, *at, *long);
            // Down before it goes and as it lands, and long on the way up.
            let down = hop(span(t, at - 0.09, 0.13)) + 1.2 * rung(t - at - long, 5.0, 13.0) * k.floor();
            held.x += way * far * k;
            held.lift += (15.0 + far * 0.16) * 4.0 * k * (1.0 - k);
            held.tip += way * 0.13 * (hop(k) * (1.0 - 1.5 * k) + 0.4 * rung(t - at - long, 7.0, 15.0) * k.floor());
            held.breath += 1.6 * hop(k) - 2.6 * down;
            held.lean += way * (0.9 * hop(k) * (1.0 - 1.7 * k) - 0.5 * rung(t - at - long, 4.0, 9.0) * k.floor());
            held.swing += 0.75 * hop(k) - 0.35 * down;
        }
        held.paper = Paper { x: held.x, fell: -held.lift, turn: 0.05 + held.tip * 0.6 - 0.04 * held.lean, loose: false };
        // It loses the paper at the first of them, which lands on its edge; but not when it's tied to it.
        let goes = HOPS[0].0 + 0.08;
        let since = t - goes;
        if since > 0.0 && !held.bound {
            let from = Held::new(goes, n, way).paper;
            let drop = (since / 0.17).min(1.0).powi(2);
            let bounce = hop(span(since, 0.17, 0.14)) * 6.0;
            held.paper = Paper { x: lerp(from.x, way * 5.0, out(since / 0.2)), fell: lerp(from.fell, FALLS, drop) - bounce, turn: lerp(from.turn, -0.03, out(since / 0.3)) + 0.08 * rung(since - 0.17, 5.0, 8.0), loose: true };
        }
        held
    }
}

struct Room {
    eye: Eye,
    /// How big it's drawn: 1 in the snapshot; and whether that's for a set.
    k: f32,
    small: bool,
}

const YAW: f32 = -0.20;
const WALL: f32 = 130.0;
/// Where the flash is: off to the right, for there to be a shadow to see.
const FLASH: V3 = [270.0, -250.0, -430.0];
/// The seat's height, half its width and half its depth.
const SEAT: f32 = -84.0;
const HALF: f32 = 60.0;
const DEEP: f32 = 46.0;
/// How far down the newspaper falls, to stand on the floor.
const FALLS: f32 = 25.0;

impl Room {
    /// As it's in the snapshot; or, on a set, all there is.
    fn new(small: bool) -> Room {
        let (k, middle) = if small { (1.63, (388.0, 249.0)) } else { (1.0, (SHOT.0 / 2.0, SHOT.1 / 2.0)) };
        Room { eye: Eye::new([10.0, -200.0, -470.0], [12.0, -140.0, 0.0], 0.0, 398.0 * k, middle), k, small }
    }

    fn at(&self, p: V3) -> P {
        self.eye.point(p).map_or((-999.0, -999.0), |(p, _)| p)
    }

    /// Where a place on the chair is in the room.
    fn sat(&self, held: &Held, [x, y, z]: V3) -> V3 {
        let foot = if held.tip > 0.0 { HALF } else { -HALF };
        let (s, c) = held.tip.sin_cos();
        let (x, y) = ((x - foot) * c - y * s + foot, (x - foot) * s + y * c);
        let (s, c) = YAW.sin_cos();
        [x * c + z * s + held.x, y - held.lift, z * c - x * s]
    }

    /// Where the flash throws a place's shadow: on the wall, or on the floor before that.
    fn shaded(&self, p: V3) -> (P, P) {
        let to = |k: f32| -> V3 { std::array::from_fn(|i| FLASH[i] + (p[i] - FLASH[i]) * k) };
        let far = (WALL - FLASH[2]) / (p[2] - FLASH[2]).max(1.0);
        let mut wall = to(far);
        wall[1] = wall[1].min(0.0);
        let mut floor = to((-FLASH[1] / (p[1] - FLASH[1]).max(1.0)).min(far));
        floor[1] = 0.0;
        (self.at(wall), self.at(floor))
    }
}

/// A piece of wood: the ends of a square stick, or a board, as eight corners.
type Block = [V3; 8];

fn block([x0, x1]: [f32; 2], [y0, y1]: [f32; 2], [z0, z1]: [f32; 2]) -> Block {
    std::array::from_fn(|i| [if i & 1 == 0 { x0 } else { x1 }, if i & 2 == 0 { y0 } else { y1 }, if i & 4 == 0 { z0 } else { z1 }])
}

const FACES: [[usize; 4]; 6] = [[0, 1, 3, 2], [5, 4, 6, 7], [4, 0, 2, 6], [1, 5, 7, 3], [4, 5, 1, 0], [2, 3, 7, 6]];

/// How tall the chair's back is.
const BACK: f32 = 114.0;

/// A kitchen chair: stouter on a set, and without what's too thin to be seen there.
fn chair(small: bool) -> Vec<Block> {
    let mut all = Vec::new();
    let (leg, h, d) = (if small { 14.0 } else { 10.0 }, HALF, DEEP);
    for (x, z) in [(-h, d - leg), (h - leg, d - leg), (-h, -d), (h - leg, -d)] {
        all.push(block([x, x + leg], [SEAT, 0.0], [z, z + leg]));
    }
    for (y, x, z) in [(-28.0, [-h + 2.0, -h + 7.0], [-d, d]), (-28.0, [h - 7.0, h - 2.0], [-d, d]), (-38.0, [-h, h], [-d + 2.0, -d + 7.0])] {
        all.push(block(x, [y - 6.0, y], z));
    }
    all.push(block([-h - 4.0, h + 4.0], [SEAT - 8.0, SEAT], [-d - 4.0, d + 4.0]));
    // Its back leans, so its posts and rails are further off the higher they are.
    let lean = |b: Block| b.map(|[x, y, z]| [x, y, z + (SEAT - y) * 0.10]);
    for x in [-h, h - leg] {
        all.push(lean(block([x, x + leg], [SEAT - BACK, SEAT - 6.0], [d - leg, d])));
    }
    for i in 0..if small { 0 } else { 4 } {
        let x = lerp(-h + leg + 14.0, h - leg - 20.0, i as f32 / 3.0);
        all.push(lean(block([x, x + 6.0], [SEAT - BACK + 12.0, SEAT - 6.0], [d - 6.0, d - 2.0])));
    }
    all.push(lean(block([-h - 5.0, h + 5.0], [SEAT - BACK - 4.0, SEAT - BACK + 18.0], [d - leg, d])));
    all
}

/// Its head's middle, and how far it goes each way; and the top of its stem.
const HEAD: (P, P) = ((-12.0, -44.0), (58.0, 43.0));
const TOP: f32 = -212.0;

/// A quaver, sat down on (0, 0): its head, and its stem with its flag.
fn quaver(held: &Held) -> [Path; 2] {
    let (c, (rx, ry)) = (HEAD.0, HEAD.1);
    let (full, swing) = (held.breath.clamp(-3.0, 3.0), held.swing);
    let (rx, ry) = (rx * (1.0 - 0.012 * full), ry * (1.0 + 0.05 * full));
    let c = (c.0, c.1 - ry * 0.05 * full);
    // Its neck bends from where it leaves its head.
    let neck = |p: P| {
        let k = ((c.1 - 20.0 - p.1) / 150.0).max(0.0);
        (p.0 + held.lean * 26.0 * k * k, p.1)
    };
    let head = Path::of((0..48).map(|i| i as f32 / 48.0 * TAU).map(|a| (a.cos() * rx, a.sin() * ry)).map(|(x, y)| (c.0 + x * 0.95 + y * 0.27, c.1 + y * 0.93 - x * 0.27)).collect());
    let (r, top) = (c.0 + rx * 0.99, TOP - 4.0 * full);
    let (l, foot) = (r - 13.0, c.1 - 10.0);
    // Down off the top of its stem, out, and back in to a point.
    let bend = |p: P| {
        let k = ((p.1 - top) / 120.0).clamp(0.0, 1.4);
        neck((p.0 + swing * 30.0 * k, p.1 - swing * 34.0 * k * k))
    };
    let mut run: Vec<P> = (0..=6).map(|i| neck((l, lerp(foot, top, i as f32 / 6.0)))).collect();
    let mut curve = |a: P, b: P, c: P, d: P| {
        for i in 0..=14 {
            let k = i as f32 / 14.0;
            let u = 1.0 - k;
            let w = [u * u * u, 3.0 * u * u * k, 3.0 * u * k * k, k * k * k];
            run.push(bend((a.0 * w[0] + b.0 * w[1] + c.0 * w[2] + d.0 * w[3], a.1 * w[0] + b.1 * w[1] + c.1 * w[2] + d.1 * w[3])));
        }
    };
    let tip = (r + 36.0, top + 146.0);
    curve((r, top), (r + 5.0, top + 48.0), (r + 92.0, top + 72.0), tip);
    curve(tip, (r + 54.0, top + 104.0), (r + 32.0, top + 78.0), (r, top + 74.0));
    run.push((r, foot));
    [head, Path::of(run)]
}

/// How wide the newspaper is, and how tall.
const PAPER: P = (118.0, 80.0);

/// The newspaper's front page, from its top left corner: what's black on it, and what's gray. On a set, only where they'd be.
fn front_page(date: &str, small: bool) -> [Path; 2] {
    let (w, h) = PAPER;
    if small {
        return [Path::rect(10.0, 16.0, w - 20.0, 20.0), Path::rect(10.0, 48.0, 40.0, h - 58.0).and(Path::rect(60.0, 48.0, w - 70.0, 7.0)).and(Path::rect(60.0, 62.0, w - 70.0, 7.0))];
    }
    // Without the marks Windows puts in some, which say which way it's read and aren't there to be seen.
    let date: String = date.chars().filter(|c| !matches!(c, '\u{200e}' | '\u{200f}' | '\u{61c}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')).collect();
    // A figure at a time: they go from left to right in any writing.
    let (mut line, mut wide) = (Path::default(), 0.0);
    for c in date.chars() {
        let c = c.to_string();
        let c = word(cast_for(&c, &NEWS), &c, 0.0);
        line = line.and(c.path().moved(&Map::shift(wide, 0.0)));
        wide += c.wide;
    }
    // A long one's set narrow, so that it's as tall as any.
    let cap = ((w - 10.0) / wide.max(1e-3)).min(24.0);
    let tall = (cap * 1.6).clamp(14.0, 23.0).max(cap);
    let mut black = line.moved(&Map([cap, 0.0, (w - wide * cap) / 2.0, 0.0, tall, 24.0 + (24.0 - tall) / 2.0]));
    black = black.and(Path::rect(6.0, 14.0, w - 12.0, 4.5)).and(Path::rect(6.0, 54.0, w - 12.0, 1.8));
    let mut gray = Path::rect(6.0, 60.0, 44.0, h - 65.0);
    for i in 0..4 {
        for x in [56.0, 87.0] {
            gray = gray.and(Path::rect(x, 60.5 + i as f32 * 5.6, if i == 3 { 17.0 } else { 26.0 }, 2.6));
        }
    }
    [black, gray]
}

/// All of it: what doesn't change while it's up.
struct Set {
    turn: u32,
    text: String,
    date: String,
    scraps: Vec<Scrap>,
    signed: Vec<Scrap>,
    page: [Path; 2],
}

impl Set {
    /// Which way out it takes.
    fn way(&self) -> f32 {
        if self.turn % 2 == 0 { 1.0 } else { -1.0 }
    }
}

/// A copy of the page, once everything's stuck to it and only what's in the snapshot moves: all of it as it comes out, and the part the
/// snapshot's in as it goes in.
#[derive(Default)]
struct Plate {
    done: Vec<[u8; 4]>,
    part: [usize; 4],
    /// What's round the picture and over it, with how much of the picture shows; and the room.
    round: Vec<[u8; 4]>,
    room: Vec<[u8; 4]>,
    /// That part as it last came out, or went in for the original with the lamp on it, and how the hostage was then.
    last: (Option<Held>, Vec<[u8; 4]>),
    /// How many of the steps it's made in are done.
    made: u8,
}

const MADE: u8 = 4;

/// The rows of a part of `px`, `w` wide.
fn rows(px: &mut [[u8; 4]], w: usize, [x0, y0, x1, y1]: [usize; 4]) -> impl Iterator<Item = &mut [[u8; 4]]> {
    px.chunks_exact_mut(w.max(1)).skip(y0).take(y1 - y0).map(move |row| &mut row[x0..x1])
}

fn pixels(s: &mut Stage) -> &mut [[u8; 4]] {
    s.pixels_mut().as_chunks_mut::<4>().0
}

pub(in super::super) struct Hostage {
    small: bool,
    copier: Copier,
    room: Room,
    chair: Vec<Block>,
    /// How many of `ALL` have been looked up.
    ready: usize,
    /// Whether what's kept of the original is as it goes in, for the lamp to go over, rather than as it comes out.
    lit: bool,
    set: Option<Set>,
    /// The page as far as it's been put together: how many things are down, and all of them.
    stuck: (usize, Vec<[u8; 4]>),
    plates: [Plate; 3],
    kept: Vec<[u8; 4]>,
}

pub(in super::super) fn new(small: bool) -> Hostage {
    Hostage { small, copier: Copier::new(), room: Room::new(small), chair: chair(small), ready: 0, lit: false, set: None, stuck: (0, Vec::new()), plates: Default::default(), kept: Vec::new() }
}

/// `path`, its runs all going round the same way, so that where they overlap they add up.
fn one_way(path: &mut Path) {
    for run in &mut path.runs {
        let area: f32 = (0..run.len()).map(|i| (run[i], run[(i + 1) % run.len()])).map(|(a, b)| a.0 * b.1 - b.0 * a.1).sum();
        if area < 0.0 {
            run.reverse();
        }
    }
}

/// A rope along `points`; `plain`, as it's seen from far off.
fn rope(s: &mut Stage, m: &Map, points: &[P], wide: f32, plain: bool) {
    let edge = 1.4 + wide * 0.09;
    s.fill(&Path::ribbon(points, |_| wide + 2.0 * edge), m, white(0.0));
    s.fill(&Path::ribbon(points, |_| wide), m, white(1.0));
    if plain {
        return;
    }
    // Its strands, as short strokes across it, all leaning one way.
    let mut lay = Path::default();
    let (mut left, thick) = (wide * 0.6, 0.45 + wide * 0.045);
    for two in points.windows(2) {
        let (a, b) = (two[0], two[1]);
        let long = (b.0 - a.0).hypot(b.1 - a.1);
        let d = ((b.0 - a.0) / long.max(1e-3), (b.1 - a.1) / long.max(1e-3));
        while left < long {
            let c = (a.0 + d.0 * left, a.1 + d.1 * left);
            let (x, y) = (wide * 0.5, wide * 0.36);
            let at = |u: f32, v: f32| (c.0 + d.0 * u - d.1 * v, c.1 + d.1 * u + d.0 * v);
            lay.runs.push(vec![at(-y - thick, -x), at(-y + thick, -x), at(y + thick, x), at(y - thick, x)]);
            left += (wide * 1.3).max(1.0);
        }
        left -= long;
    }
    s.fill(&lay, m, white(0.0));
}

/// As much of `run` as there is right of `x`.
fn right_of(run: &[P], x: f32) -> Vec<P> {
    let mut out = Vec::with_capacity(run.len() + 2);
    for (i, b) in run.iter().enumerate() {
        let a = run[(i + run.len() - 1) % run.len()];
        if (a.0 >= x) != (b.0 >= x) {
            out.push((x, lerp(a.1, b.1, (x - a.0) / (b.0 - a.0))));
        }
        if b.0 >= x {
            out.push(*b);
        }
    }
    out
}

/// Who's in the snapshot, in `room` and on `chair`, with today's front page.
fn sitter(s: &mut Stage, room: &Room, chair: &[Block], m: &Map, held: &Held, page: &[Path; 2], n: usize) {
    let mut all = Vec::with_capacity(chair.len());
    let [head, stem] = quaver(held);
    let note = |p: P, z: f32| room.sat(held, [p.0, SEAT - 8.0 + p.1, z]);
    // The shadow of all of it, thrown once for the floor and once for the wall.
    let (mut wall, mut floor) = (Path::default(), Path::default());
    for b in chair {
        let b = b.map(|p| room.sat(held, p));
        let thrown = b.map(|p| room.shaded(p));
        for f in [FACES[0], FACES[3], FACES[4]] {
            let both = f.map(|i| thrown[i]);
            wall.runs.push(both.map(|b| b.0).to_vec());
            floor.runs.push(both.map(|b| b.1).to_vec());
        }
        all.push(b);
    }
    for run in head.runs.iter().chain(&stem.runs) {
        let both: Vec<(P, P)> = run.iter().map(|p| room.shaded(note(*p, -10.0))).collect();
        wall.runs.push(both.iter().map(|b| b.0).collect());
        floor.runs.push(both.iter().map(|b| b.1).collect());
    }
    // What's thrown past the picture's edge isn't in it.
    for path in [&mut wall, &mut floor] {
        path.runs.iter_mut().for_each(|run| *run = right_of(run, -2.0));
        one_way(path);
    }
    // Each copy has it blacker.
    let (dark, under) = [(0.55, 0.60), (0.56, 0.80), (0.50, 1.0)][n.min(2)];
    s.fill(&wall, m, faint(photo(0.0), dark));
    s.fill(&floor, m, faint(photo(0.0), under));
    // The chair, its furthest piece first, each with a line round it.
    all.sort_by(|a, b| {
        let far = |b: &Block| b.iter().map(|p| room.eye.sees(*p)[2]).sum::<f32>();
        far(b).total_cmp(&far(a))
    });
    for b in &all {
        let mut edge = Path::default();
        let mut sides: Vec<([P; 4], f32)> = Vec::with_capacity(3);
        for f in FACES {
            let four = f.map(|i| b[i]);
            let seen = four.map(|p| room.at(p));
            let area: f32 = (0..4).map(|i| (seen[i], seen[(i + 1) % 4])).map(|(p, q)| p.0 * q.1 - q.0 * p.1).sum();
            if area <= 0.0 {
                continue;
            }
            let (u, v): (V3, V3) = (std::array::from_fn(|i| four[1][i] - four[0][i]), std::array::from_fn(|i| four[3][i] - four[0][i]));
            let n = unit([u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]]);
            let facing = (n[0] * 0.10 + n[1] * 0.62 + n[2] * 0.80).max(0.0);
            sides.push((seen, 0.30 + 0.72 * facing.min(1.0)));
            for (x, y) in [(-1.3, 0.0), (1.3, 0.0), (0.0, -1.3), (0.0, 1.3)].map(|(x, y)| (x * room.k, y * room.k)) {
                edge.runs.push(seen.map(|p| (p.0 + x, p.1 + y)).to_vec());
            }
        }
        s.fill(&edge, m, white(0.0));
        for (four, light) in &sides {
            s.fill(&Path::of(four.to_vec()), m, photo(*light));
        }
    }
    // The quaver: its thickness, its front, and what the flash does on its lacquer.
    let seen = |path: &Path, z: f32| Path { runs: path.runs.iter().map(|r| r.iter().map(|p| room.at(note(*p, z))).collect()).collect() };
    for part in [&stem, &head] {
        let (front, back) = (seen(part, -20.0), seen(part, -12.0));
        let mut deep = back.clone();
        for (f, b) in front.runs.iter().zip(&back.runs) {
            for i in 0..f.len() {
                let j = (i + 1) % f.len();
                deep.runs.push(vec![f[i], f[j], b[j], b[i]]);
            }
        }
        one_way(&mut deep);
        s.fill(&deep, m, photo(0.36));
    }
    for part in [&stem, &head] {
        s.fill(&seen(part, -20.0), m, photo(0.02));
    }
    // Where it's caught the flash: a window's worth on its head, a line down its stem, and one along its flag.
    let shine = |s: &mut Stage, points: &[P], wide: f32| {
        let run: Vec<P> = points.iter().map(|p| room.at(note(*p, -20.0))).collect();
        s.fill(&Path::ribbon(&run, |k| wide * room.k * hop(0.08 + 0.84 * k)), m, white(1.0));
    };
    let ((cx, cy), (rx, ry)) = HEAD;
    let puff = 1.0 + 0.05 * held.breath.clamp(-3.0, 3.0);
    let ry = ry * puff;
    if !held.bound {
        shine(s, &[(cx - 40.0, cy + 2.0), (cx - 34.0, cy - ry * 0.36), (cx - 18.0, cy - ry * 0.62), (cx + 2.0, cy - ry * 0.74)], 9.0);
    }
    // Round it and the chair's back, from one post to the other: a turn of rope, higher in the middle or lower by `sag`.
    let turn = |y: f32, [l, r]: [f32; 2], sag: f32, tilt: f32| -> Vec<P> {
        (0..=8).map(|i| i as f32 / 8.0 * 2.0 - 1.0).map(|u| room.at(room.sat(held, [lerp(l, r, (u + 1.0) / 2.0), y + sag * (1.0 - u * u) + tilt * u, lerp(-26.0, 34.0, u.abs().powi(6))]))).collect()
    };
    let wide = [-HALF - 5.0, HALF + 5.0];
    let slack = 9.0 * room.k;
    if held.bound {
        // All the way up it, as far as its flag, each turn a little its own way.
        let neck = |y: f32| cx + rx - 6.0 + held.lean * 26.0 * (((SEAT - 8.0 + cy - 20.0 - y) / 150.0).max(0.0)).powi(2);
        for i in 0..13u32 {
            let y = SEAT - 7.0 - i as f32 * 15.4 - held.breath * i as f32 * 0.2;
            // As wide as the chair's back to the top of that, and then in round its neck.
            let k = smooth(((SEAT - BACK + 14.0 - y) / 34.0).clamp(0.0, 1.0));
            let own = |what: u32| chance(i, what) - 0.5;
            let ends = [lerp(wide[0] - own(1) * 5.0, neck(y) - 15.0, k), lerp(wide[1] + own(2) * 5.0, neck(y) + 15.0, k)];
            rope(s, m, &turn(y, ends, lerp(6.0, 3.0, k), own(3) * lerp(9.0, 5.0, k)), 13.0 * room.k, room.small);
        }
        // And one across all of those.
        rope(s, m, &turn(SEAT - 58.0, wide, 6.0, 38.0), 12.5 * room.k, room.small);
    } else {
        rope(s, m, &turn(SEAT - 60.0 * puff, wide, 5.0, -2.0), slack, room.small);
    }
    let lower = turn(SEAT - 30.0 * puff, wide, 6.0, 5.0);
    if held.paper.loose {
        rope(s, m, &lower, slack, room.small);
    }
    // Today's paper, tucked under a turn of it; or dropped, and stood where it fell.
    let paper = &held.paper;
    let put = |p: P| -> P {
        let (s, c) = paper.turn.sin_cos();
        let (x, y) = (p.0 - PAPER.0 / 2.0, p.1 - PAPER.1 / 2.0);
        room.at([52.0 + paper.x + x * c - y * s, SEAT + 19.0 + paper.fell + x * s + y * c, -66.0 - y * 0.08])
    };
    let laid = |path: &Path| Path { runs: path.runs.iter().map(|r| r.iter().map(|p| put(*p)).collect()).collect() };
    s.fill(&laid(&Path::rect(3.0, 5.0, PAPER.0, PAPER.1)), m, faint(photo(0.0), 0.7));
    s.fill(&laid(&Path::rect(-1.0, -1.0, PAPER.0 + 2.0, PAPER.1 + 2.0)), m, white(0.0));
    s.fill(&laid(&Path::rect(0.0, 0.0, PAPER.0, PAPER.1)), m, white(1.0));
    s.fill(&laid(&page[1]), m, white(0.55));
    s.fill(&laid(&page[0]), m, white(0.0));
    // The turn it's tucked under; and in all that rope, one just for it.
    if held.bound {
        let (a, b) = (room.at(room.sat(held, [-HALF - 2.0, SEAT - 30.0, 20.0])), room.at(room.sat(held, [HALF + 6.0, SEAT - 6.0, 0.0])));
        rope(s, m, &[a, put((6.0, 2.0)), put((PAPER.0 * 0.5, 5.0)), put((PAPER.0 - 14.0, 1.0)), b], slack, room.small);
    } else if !paper.loose {
        rope(s, m, &lower, slack, room.small);
    }
}

impl Hostage {
    /// The room the snapshot was taken in, put by `m` from the picture's own top left corner, for copy `n`: its wall, as the flash leaves it, and its
    /// floor, with less left of both each time.
    fn cell(&self, s: &mut Stage, m: &Map, n: usize) {
        let (w, h) = SHOT;
        let sill = self.room.at([0.0, 0.0, WALL]).1;
        let hot = m.at((w * 0.60, h * 0.34));
        let [near, far, floor, end] = [[0.84, 0.42, 0.44, 0.60], [0.74, 0.26, 0.36, 0.44], [0.74, 0.02, 0.14, 0.20]][n.min(2)];
        s.fill(&Path::rect(-2.0, sill, w + 4.0, h - sill + 2.0), m, Paint::Along(m.at((0.0, sill)), m.at((0.0, h)), &[(0.0, photo(floor)), (1.0, photo(end))]));
        s.fill(&Path::rect(-2.0, -2.0, w + 4.0, sill + 2.0), m, Paint::Round(hot, 215.0, &[(0.0, photo(0.96)), (0.35, photo(near)), (1.0, photo(far))]));
        s.fill(&Path::rect(-2.0, sill - 7.0, w + 4.0, 7.0), m, photo(0.20));
    }

    /// When the `i`th thing to be stuck to the page is: its letters, the snapshot, and then who it's from.
    fn lands(&self, i: usize) -> f32 {
        let Some(set) = &self.set else { return f32::MAX };
        let letters = set.scraps.len();
        match set.scraps.get(i).or_else(|| set.signed.get(i.wrapping_sub(letters + 1))) {
            Some(scrap) => scrap.lands,
            _ => DOWN + FALL,
        }
    }

    /// How far down that thing is at `t`, 0 to 1.
    fn down(&self, i: usize, t: f32) -> f32 {
        span(t, self.lands(i) - FALL, FALL)
    }

    /// That thing, `k` of the way down, on what's for copy `n`. `shot` puts what's in the snapshot there; `lamp` is where the copier's is.
    fn stick(&self, s: &mut Stage, i: usize, k: f32, n: usize, lamp: Option<f32>, shot: impl Fn(&mut Stage, &Map)) {
        let Some(set) = &self.set else { return };
        let m = askew(n);
        let up = 1.0 - k * k;
        let dark = if n == 0 { 0.42 } else { 0.9 };
        // On the original, the lamp throws the shadows of what's stuck to it, away from it and longer the further off it is.
        let shade = |x: f32, up: f32| match lamp {
            Some(at) if n == 0 => (((x - at) / 13.0).clamp(-15.0, 15.0), 1.5),
            _ => (up * 0.75, up),
        };
        let letters = set.scraps.len();
        if i == letters {
            let snap = snapped(k).then(m);
            let off = shade(THERE.0, 3.6 + up * 40.0);
            s.fill(&Path::rect(off.0, off.1, SNAP.0, SNAP.1), &snap, faint(BLACK, dark * k));
            shot(s, &Map::shift(EDGE, EDGE).then(snap));
            s.fill(&card(), &snap, white(1.0));
        } else if let Some(scrap) = set.scraps.get(i).or_else(|| set.signed.get(i.wrapping_sub(letters + 1)))
            // What the lamp's been over is a copy already.
            && lamp.is_none_or(|at| scrap.at.0 + scrap.tall > at)
        {
            let put = put(scrap.at.0, scrap.at.1 - up * 30.0, 1.0 + up * 0.9, scrap.turn + up * 0.5).then(m);
            scrap.draw(s, &put, shade(scrap.at.0, 2.6 + up * 40.0), dark * lerp(0.35, 1.0, k));
        }
    }

    /// How many things there are to stick to it.
    fn things(&self) -> usize {
        self.set.as_ref().map_or(0, |set| set.scraps.len() + 1 + set.signed.len())
    }

    /// The strip of tape that holds the snapshot, `k` of the way down.
    fn tape(&self, s: &mut Stage, k: f32, n: usize) {
        if k <= 0.0 {
            return;
        }
        let up = 1.0 - k * k;
        let m = &put(476.0, 42.0 - up * 26.0, 1.0 + up * 0.6, -0.07 - up * 0.3).then(askew(n));
        let (w, h) = (46.0, 13.0);
        let mut run: Vec<P> = Vec::with_capacity(12);
        // Its ends are as the cutter's teeth left them.
        for i in 0..=5 {
            run.push((w - if i % 2 == 0 { 0.0 } else { 4.0 }, -h + 2.0 * h * i as f32 / 5.0));
        }
        for i in 0..=5 {
            run.push((-w + if i % 2 == 0 { 0.0 } else { 4.0 }, h - 2.0 * h * i as f32 / 5.0));
        }
        let strip = Path::of(run);
        s.fill(&strip, &m.then(Map::shift(1.4, 2.0)), faint(BLACK, k * if n == 0 { 0.30 } else { 0.63 }));
        s.fill(&strip, m, faint(white(0.86), 0.80));
        let mut creases = Path::default();
        for (x, lean) in [(-27.0, 3.0), (-9.0, -2.0), (5.0, 2.0), (30.0, -3.0)] {
            creases = creases.and(Path::of(vec![(x, -h), (x + 1.6, -h), (x + lean + 1.0, h), (x + lean, h)]));
        }
        s.fill(&creases, m, faint(white(0.4), 0.45));
    }

    /// The whole page with everything stuck to it, as an original for copy `n`.
    fn page(&self, s: &mut Stage, n: usize, lamp: Option<f32>, shot: impl Fn(&mut Stage, &Map)) {
        // The original's as big as the glass. A copy's edges show, and what's past them's black.
        s.ground(if n == 0 { line(1.0) } else { BLACK });
        if n > 0 {
            s.fill(&Path::rect(0.0, 0.0, 640.0, 480.0), &askew(n), line(1.0));
        }
        let letters = self.things().saturating_sub(4);
        for i in 0..self.things() {
            self.stick(s, i, 1.0, n, lamp, &shot);
            if i == letters {
                self.tape(s, 1.0, n);
            }
        }
    }

    /// The page being put together, `t` seconds along.
    fn making(&mut self, s: &mut Stage, t: f32) {
        let things = self.things();
        let letters = things.saturating_sub(4);
        // What's down stays down: it's drawn the once, and kept.
        let down = (0..things).take_while(|i| self.down(*i, t) >= 1.0).count();
        if down < self.stuck.0 || self.stuck.1.len() != s.w * s.h {
            s.ground(line(1.0));
            self.stuck = (0, pixels(s).to_vec());
        }
        pixels(s).copy_from_slice(&self.stuck.1);
        if down > self.stuck.0 {
            for i in self.stuck.0..down {
                self.stick(s, i, 1.0, 0, None, |s, m| self.cell(s, m, 0));
            }
            self.stuck.1.copy_from_slice(pixels(s));
            self.stuck.0 = down;
        }
        let Some(set) = &self.set else { return };
        let held = Held::new(t, 0, set.way());
        if down > letters {
            sitter(s, &self.room, &self.chair, &Map::shift(EDGE, EDGE).then(snapped(1.0)), &held, &set.page, 0);
            s.fill(&card(), &snapped(1.0), white(1.0));
            self.tape(s, span(t, TAPED, 0.09), 0);
        }
        for i in down..things {
            let k = self.down(i, t);
            if k > 0.0 {
                self.stick(s, i, k, 0, None, |s, m| {
                    self.cell(s, m, 0);
                    sitter(s, &self.room, &self.chair, m, &held, &set.page, 0);
                });
            }
        }
    }

    /// How far everything that's slapped down has knocked the page at `t`, in pixels.
    fn knock(&self, t: f32) -> (i32, i32) {
        let letters = self.things().saturating_sub(4);
        let mut by = (0.0, 0.0);
        for i in 0..=self.things() {
            let since = if i == self.things() { t - TAPED - 0.09 } else if self.down(i, t) >= 1.0 { t - self.lands(i) } else { -1.0 };
            let k = if i == letters { 6.0 } else { 1.7 } * rung(since, 9.0, 24.0);
            by = (by.0 + k * (chance(i as u32, 1) - 0.5) * 2.0, by.1 + k);
        }
        (by.0.round() as i32, by.1.round() as i32)
    }

    /// One step towards copy `n`'s plate, or the next one's once that's made: each is less than a picture's work.
    fn prepare(&mut self, s: &mut Stage, n: usize) {
        let Some(n) = (n..self.plates.len().min(n + 2)).find(|n| self.plates[*n].made < MADE) else { return };
        let mut plate = std::mem::take(&mut self.plates[n]);
        let snap = snapped(1.0).then(askew(n));
        let (w, h) = (s.w, s.h);
        if plate.made == 0 {
            let [l, t, r, b] = Path::of(window(0.0)).moved(&snap).bounds();
            let to = |v: f32, most: usize| ((v * s.k).max(0.0) as usize).min(most);
            plate.part = [to(l - 8.0, w), to(t - 8.0, h), to(r + 8.0, w), to(b + 8.0, h)];
            self.page(s, n, None, |s, m| s.fill(&Path::rect(-2.0, -2.0, SHOT.0 + 4.0, SHOT.1 + 4.0), m, [0; 3]));
            plate.round = rows(pixels(s), w, plate.part).flat_map(|row| row.iter().copied()).collect();
        } else if plate.made == 1 {
            // Its picture all black and then all white says how much of it shows at each place.
            self.page(s, n, None, |s, m| s.fill(&Path::rect(-2.0, -2.0, SHOT.0 + 4.0, SHOT.1 + 4.0), m, [255; 3]));
            plate.round.iter_mut().zip(rows(pixels(s), w, plate.part).flatten()).for_each(|(p, white)| p[3] = white[2].saturating_sub(p[2]));
            plate.done = pixels(s).to_vec();
        } else if plate.made == 2 {
            pixels(s).copy_from_slice(&plate.done);
            self.copier.copy(s, n, [0, 0, w, h]);
            plate.done.copy_from_slice(pixels(s));
        } else {
            self.cell(s, &Map::shift(EDGE, EDGE).then(snap), n);
            plate.room = rows(pixels(s), w, plate.part).flat_map(|row| row.iter().copied()).collect();
        }
        plate.made += 1;
        self.plates[n] = plate;
    }

    /// Copy `n` as it is at `t`, from `from` across it to `to`, whatever's drawn of the rest.
    fn copied(&mut self, s: &mut Stage, n: usize, t: f32, [from, to]: [usize; 2]) {
        let n = n.min(self.plates.len() - 1);
        if from >= to {
            return;
        }
        while self.plates[n].made < MADE {
            self.prepare(s, n);
        }
        let Some(set) = &self.set else { return };
        let plate = &mut self.plates[n];
        let (w, part) = (s.w, plate.part);
        let [x0, y0, x1, y1] = part;
        let wide = (x1 - x0).max(1);
        let seen = from < x1 && to > x0;
        let held = Held::new(t, n, set.way());
        if seen && plate.last.0 == Some(held) {
            rows(pixels(s), w, part).zip(plate.last.1.chunks_exact(wide)).for_each(|(row, last)| row.copy_from_slice(last));
        } else if seen {
            rows(pixels(s), w, part).zip(plate.room.chunks_exact(wide)).for_each(|(row, room)| row.copy_from_slice(room));
            sitter(s, &self.room, &self.chair, &Map::shift(EDGE, EDGE).then(snapped(1.0)).then(askew(n)), &held, &set.page, n);
            for (row, round) in rows(pixels(s), w, part).zip(plate.round.chunks_exact(wide)) {
                for (p, r) in row.iter_mut().zip(round) {
                    let k = u16::from(r[3]);
                    let k = k + (k >> 7);
                    for (p, r) in p[..3].iter_mut().zip(r) {
                        *p = (u16::from(*r) + ((u16::from(*p) * k + 128) >> 8)).min(255) as u8;
                    }
                }
            }
            self.copier.copy(s, n, part);
            plate.last.1.clear();
            rows(pixels(s), w, part).for_each(|row| plate.last.1.extend_from_slice(row));
            plate.last.0 = Some(held);
        }
        // The rest of it, up to a little inside that part, where what's outside it was missed.
        for (y, (row, done)) in pixels(s).chunks_exact_mut(w).zip(plate.done.chunks_exact(w)).enumerate() {
            if seen && y >= y0 + 5 && y + 5 < y1 {
                row[..x0 + 5].copy_from_slice(&done[..x0 + 5]);
                row[x1 - 5..].copy_from_slice(&done[x1 - 5..]);
            } else {
                row.copy_from_slice(done);
            }
        }
    }
}

/// Where the note goes: its letters are a little way inside their scraps, and so inside title safe, on the original and as each copy has it.
const NOTE: [f32; 4] = [62.0, 41.0, 272.0, 386.0];

/// When things come down: the first letter, the snapshot, its tape, and who it's from.
const FIRST: f32 = 0.12;
const FALL: f32 = 0.12;
const DOWN: f32 = 1.42;
const TAPED: f32 = 1.70;
const SIGNED: f32 = 1.98;
/// When it's all still.
const SETTLED: f32 = 2.62;

/// The channel's name, as whoever sent this signs: a scrap for each letter of it, over the foot of the snapshot.
fn signature(seed: u32) -> Vec<Scrap> {
    let mut all = Vec::new();
    for (i, (kind, x, y)) in [(Kind::Plain, 460.0, 390.0), (Kind::Black, 512.0, 377.0), (Kind::Plain, 560.0, 379.0)].into_iter().enumerate() {
        let path = &logo().letters[i];
        let [l, t, r, b] = path.bounds();
        let size = 48.0;
        let letter = path.moved(&put(-(l + r) / 2.0 * size, -(t + b) / 2.0 * size, size, 0.0));
        let mut scrap = Scrap::with(letter, kind, ((r - l) * size + 13.0, (b - t) * size + 12.0), seed.wrapping_mul(53).wrapping_add(9000 + i as u32), 44.0);
        scrap.at = (x, y);
        scrap.turn *= 0.7;
        scrap.lands = SIGNED + FALL + i as f32 * 0.13;
        all.push(scrap);
    }
    all
}

impl Hostage {
    /// On a set: the hostage and nothing else, left there by the copier's lamp as it goes over.
    fn on_a_set(&mut self, s: &mut Stage, t: f32, today: &Today) {
        let lamp = lerp(-60.0, 720.0, span(t, 0.10, 0.75));
        let page = front_page(today.date, true);
        let rock = span(t, 0.95, 0.05) * (1.0 - span(t, 1.35, 0.15)) * ((t - 0.95) / 0.22 * TAU).sin();
        let held = Held { tip: 0.06 * rock, lean: -0.4 * rock, paper: Paper { turn: 0.05 + 0.04 * rock, ..Paper::default() }, ..Held::default() };
        s.ground(line(1.0));
        sitter(s, &self.room, &self.chair, &Map::ID, &held, &page, 0);
        let w = s.w;
        let k = 1.0 / s.k;
        for (y, row) in pixels(s).chunks_exact_mut(w).enumerate() {
            for (x, p) in row.iter_mut().enumerate() {
                let (light, own) = (f32::from(p[2]) / 255.0, f32::from(p[0]) / 255.0);
                // What's a photograph's in dots here too: every other pixel.
                let dot = ((light - if (x + y) % 2 == 0 { 0.26 } else { 0.64 }) * 3.0 + 0.5).clamp(0.0, 1.0);
                let light = lerp(light, dot, f32::from(p[1]) / 255.0);
                let x = (x as f32 + 0.5) * k;
                // Nothing's on the paper that the lamp hasn't been over.
                let (light, own) = if x > lamp { (1.0, 0.0) } else { (light, own) };
                let lit = if t < 1.0 { smooth(1.0 - (x - lamp).abs() / 55.0) } else { 0.0 };
                for (c, i) in p[..3].iter_mut().zip([2, 1, 0]) {
                    let paper = lerp(PINK[i], WHITE[i], own);
                    *c = lerp(lerp(TONER[i], paper, light), 255.0, lit) as u8;
                }
            }
        }
    }
}

impl Board for Hostage {
    fn draw(&mut self, s: &mut Stage, _: &mut Camera, t: f32, today: &Today) {
        if self.small || s.small() {
            return self.on_a_set(s, t, today);
        }
        // Before anything comes down, its faces are looked up, one a picture.
        if t < FIRST && let Some(cast) = ALL.get(self.ready) {
            word(cast, "A", 0.0);
            self.ready += 1;
            s.ground(line(1.0));
            return self.copier.copy(s, 0, [0, 0, s.w, s.h]);
        }
        let text = t::HOSTAGE.t();
        if self.set.as_ref().is_none_or(|set| set.turn != today.turn || set.date != today.date || set.text != text) {
            self.plates = Default::default();
            self.stuck = (0, Vec::new());
            let scraps = note(text, today.turn, NOTE);
            self.set = Some(Set { turn: today.turn, text: text.to_string(), date: today.date.to_string(), scraps, signed: signature(today.turn), page: front_page(today.date, false) });
        }
        // Which copy it is, and where the lamp's got to across the next.
        let n = COPIES.iter().filter(|at| t >= **at + CROSS).count();
        let lamp = COPIES.get(n).filter(|at| t > **at).map(|at| lerp(-70.0, 710.0, (t - at) / CROSS));
        let split = lamp.map_or(0, |at| ((at * s.k).max(0.0) as usize).min(s.w));
        if n > 0 {
            // What's been copied isn't wanted again.
            self.plates[..n].iter_mut().filter(|plate| plate.made > 0).for_each(|plate| *plate = Plate::default());
            self.stuck = (0, Vec::new());
        }
        // The next copy's plate is made ahead, once the lid's up again.
        if t >= SETTLED && COPIES.iter().all(|at| !(at - 0.14..at + CROSS + 0.16).contains(&t)) {
            self.prepare(s, n);
        }
        if self.lit && (n > 0 || lamp.is_none()) {
            (self.lit, self.plates[0].last.0) = (false, None);
        }
        if t < SETTLED || (n == 0 && self.plates[0].made < MADE && lamp.is_none()) {
            self.making(s, t);
            self.copier.copy(s, 0, [0, 0, s.w, s.h]);
            let (dx, dy) = self.knock(t);
            if (dx, dy) != (0, 0) {
                self.kept.clear();
                self.kept.extend_from_slice(pixels(s));
                let (w, h) = (s.w, s.h);
                for (y, row) in pixels(s).chunks_exact_mut(w).enumerate() {
                    let from = &self.kept[(y as i32 - dy).clamp(0, h as i32 - 1) as usize * w..][..w];
                    let by = dx.unsigned_abs().min(w as u32) as usize;
                    if dx > 0 { row[by..].copy_from_slice(&from[..w - by]) } else { row[..w - by].copy_from_slice(&from[by..]) }
                }
            }
            return;
        }
        if n == 0 && lamp.is_some() {
            while self.plates[0].made < MADE {
                self.prepare(s, 0);
            }
            if let Some(set) = &self.set {
                let held = Held::new(t, 0, set.way());
                let mut plate = std::mem::take(&mut self.plates[0]);
                let (w, wide) = (s.w, (plate.part[2] - plate.part[0]).max(1));
                if plate.last.0 != Some(held) || !self.lit {
                    rows(pixels(s), w, plate.part).zip(plate.room.chunks_exact(wide)).for_each(|(row, room)| row.copy_from_slice(room));
                    sitter(s, &self.room, &self.chair, &Map::shift(EDGE, EDGE).then(snapped(1.0)), &held, &set.page, 0);
                    plate.last = (Some(held), rows(pixels(s), w, plate.part).flat_map(|row| row.iter().copied()).collect());
                }
                self.page(s, 0, lamp, |s, _| {
                    for ((row, last), round) in rows(pixels(s), w, plate.part).zip(plate.last.1.chunks_exact(wide)).zip(plate.round.chunks_exact(wide)) {
                        row.iter_mut().zip(last.iter().zip(round)).filter(|(_, (_, round))| round[3] > 0).for_each(|(p, (last, _))| *p = *last);
                    }
                });
                self.plates[0] = plate;
                self.lit = true;
            }
            self.copier.copy(s, 0, [split, 0, s.w, s.h]);
        } else {
            self.copied(s, n, t, [split, s.w]);
        }
        if lamp.is_some() {
            self.kept.clear();
            self.kept.extend_from_slice(pixels(s));
            self.copied(s, n + 1, t, [0, split]);
            let w = s.w;
            for (row, kept) in pixels(s).chunks_exact_mut(w).zip(self.kept.chunks_exact(w)) {
                row[split..].copy_from_slice(&kept[split..]);
            }
        }
        // Under the lid it's dark but for the lamp.
        let lid = COPIES.iter().map(|at| span(t, at - 0.14, 0.14) * (1.0 - smooth(span(t, at + CROSS - 0.02, 0.16)))).fold(0.0, f32::max);
        if lid > 0.0 {
            let lamp = lamp.unwrap_or(-500.0);
            // How much of what's there each pixel along a row keeps, and what's added to that.
            let lit: Vec<([f32; 4], [f32; 4])> = (0..s.w)
                .map(|x| {
                    let d = ((x as f32 + 0.5) / s.k - lamp).abs();
                    let k = 1.0 - 0.80 * lid + 1.25 * (-d / 115.0).exp() * lid;
                    let (tube, round) = (smooth(1.0 - (d - 8.0) / 9.0) * 255.0, 0.42 * (-d / 30.0).exp() * lid);
                    // Its light's a little green.
                    ([k, k * (1.0 + 0.02 * lid), k * (1.0 - 0.05 * lid), 1.0], [200.0, 255.0, 70.0, 0.0].map(|add| tube + round * add))
                })
                .collect();
            let plus: Vec<u16> = lit.iter().flat_map(|(_, add)| add.map(|v| v.min(255.0) as u16)).collect();
            // In 128ths, some pixels rounded up and some down, for the dark to have no stripes in it.
            const UP: [[f32; 4]; 4] = [[0.03, 0.53, 0.16, 0.66], [0.78, 0.28, 0.91, 0.41], [0.22, 0.72, 0.09, 0.59], [0.97, 0.47, 0.84, 0.34]];
            let times = UP.map(|up| lit.iter().zip(up.iter().cycle()).flat_map(|((k, _), up)| k.map(|k| (k * 128.0 + up) as u16)).collect::<Vec<u16>>());
            let wide = s.w * 4;
            for (row, times) in s.pixels_mut().chunks_exact_mut(wide).zip(times.iter().cycle()) {
                for ((v, k), add) in row.iter_mut().zip(times).zip(&plus) {
                    *v = (((u16::from(*v) * k) >> 7) + add).min(255) as u8;
                }
            }
        }
    }
}
