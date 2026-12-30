//! Krand Screen Painting: Ottilie Krand's, on a computer of 1988. Nothing moves but the colors: each square of a picture has a number that never
//! changes, and what the numbers show does.
//!
//! Her rules:
//!
//! - sixteen colors, and no others: any pixel of a picture of hers is one of them. What's between two is dots of both;
//! - a video isn't a picture of hers, and most of the time it's itself, in its own colors. She has it in the sixteen for a bar as it begins, for
//!   as long as it's stopped, and for its song's last two bars; and a band of it now and then, for as long as that takes to come down through the
//!   picture (`hers`). What she has of it is whole cells of the screen, and hard at the edge;
//! - sixteen numbers in a picture, and one table that says what each shows: a color, or nothing, and then it's a hole with the video behind it.
//!   The table may be another one further down the screen, as the beam gets there (`show`), but a square's number is its number;
//! - only the cursor changes squares: a white block, painting from the top, left to right. It's what takes a video, and what gives it back;
//! - no easing, blur, fading, turning or scaling, and no edge that's half there;
//! - the name's in the same squares in every ident, and every ident ends on it in white;
//! - every picture's signed OK;
//! - what's to be read is in what any television shows of a picture (`crate::feed::safe`), which is cells 8 to 72 across and rows 3 to 27 down.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::OnceLock;

use super::super::house::{Air, House, Lines, Mark, Span};
use crate::feed::fonts::{Cast, Cut, NORMAL};
use crate::feed::motion::Stage;
use crate::feed::motion::ease::chance;
use crate::feed::motion::ink::Path;
use crate::feed::motion::letters::{in_order, word};
use crate::feed::pic::{Rect, Rgb};
use crate::feed::{SCREEN_H, SCREEN_W, safe};
use crate::lang::ph1 as t;

// --- Sixteen colors -------------------------------------------------------------------------------------------------------------------------

/// The sixteen, as the first card she bought had them: 0 to 7, and the same again lit.
const SIXTEEN: [Rgb; 16] = [
    [0x00, 0x00, 0x00],
    [0x00, 0x00, 0xaa],
    [0x00, 0xaa, 0x00],
    [0x00, 0xaa, 0xaa],
    [0xaa, 0x00, 0x00],
    [0xaa, 0x00, 0xaa],
    [0xaa, 0x55, 0x00],
    [0xaa, 0xaa, 0xaa],
    [0x55, 0x55, 0x55],
    [0x55, 0x55, 0xff],
    [0x55, 0xff, 0x55],
    [0x55, 0xff, 0xff],
    [0xff, 0x55, 0x55],
    [0xff, 0x55, 0xff],
    [0xff, 0xff, 0x55],
    [0xff, 0xff, 0xff],
];

/// The names she has for those she uses most.
const BLACK: u8 = 0x0;
const NAVY: u8 = 0x1;
const GREEN: u8 = 0x2;
const TEAL: u8 = 0x3;
const RED: u8 = 0x4;
const PLUM: u8 = 0x5;
const BROWN: u8 = 0x6;
const SILVER: u8 = 0x7;
const GRAY: u8 = 0x8;
const BLUE: u8 = 0x9;
const LIME: u8 = 0xa;
const SKY: u8 = 0xb;
const SALMON: u8 = 0xc;
const PINK: u8 = 0xd;
const YELLOW: u8 = 0xe;
const WHITE: u8 = 0xf;
/// What a number shows that shows nothing: the video's behind it.
const HOLE: u8 = 16;

/// Twelve of them aren't grays, and this is the way round they go.
const TWELVE: [u8; 12] = [0x4, 0xc, 0x6, 0xe, 0xa, 0x2, 0x3, 0xb, 0x9, 0x1, 0x5, 0xd];

/// Six of those, which are the lit ones: without the 8 that lights it, each is another of the twelve.
const BRIGHT: [u8; 6] = [SALMON, YELLOW, LIME, SKY, BLUE, PINK];

/// What each of the sixteen numbers shows.
type Table = [u8; 16];

/// A color as a pixel: blue first.
const fn pixel(c: u8) -> [u8; 4] {
    let [r, g, b] = SIXTEEN[(c & 15) as usize];
    [b, g, r, 255]
}

const PIXELS: [[u8; 4]; 16] = {
    let mut out = [[0; 4]; 16];
    let mut i = 0;
    while i < 16 {
        out[i] = pixel(i as u8);
        i += 1;
    }
    out
};

/// Sixteen dots, four by four, and in what order they're put as there come to be more of them.
const DOTS: [[u8; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];

/// A frame, as she counts them.
const FRAME: f32 = 1.0 / 30.0;

/// Where whatever's to be read goes, in the pop-out's pixels.
const SAFE: Rect = safe::title(SCREEN_W, SCREEN_H);
const LEFT: i32 = SAFE.x as i32;
const TOP: i32 = SAFE.y as i32;
const RIGHT: i32 = (SAFE.x + SAFE.w) as i32;
const FOOT: i32 = (SAFE.y + SAFE.h) as i32;

// --- A picture in numbers -------------------------------------------------------------------------------------------------------------------

/// A square: its number; or two of them, the second in so many of its sixteen dots.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
struct Square {
    one: u8,
    two: u8,
    dots: u8,
}

const fn all(n: u8) -> Square {
    Square { one: n, two: n, dots: 0 }
}

/// `two` over `one`, in `much` of the dots: 0 none, 1 all.
fn dotted(one: u8, two: u8, much: f32) -> Square {
    Square { one, two, dots: (much * 16.0 + 0.5).clamp(0.0, 16.0) as u8 }
}

/// A picture: squares, each with a number. It's painted in units, 160 across and 120 down, which are squares of 4 pixels in the pop-out. On a
/// set they're pixels, and there are fewer.
#[derive(Clone, Default)]
struct Painting {
    across: i32,
    down: i32,
    /// Squares a unit.
    k: f32,
    squares: Vec<Square>,
}

impl Painting {
    fn new(s: &Stage, ground: Square) -> Painting {
        let each = square_of(s);
        let (across, down) = (s.w.div_ceil(each).max(1), s.h.div_ceil(each).max(1));
        Painting { across: across as i32, down: down as i32, k: down as f32 / 120.0, squares: vec![ground; across * down] }
    }

    fn at(&mut self, x: i32, y: i32) -> Option<&mut Square> {
        if x < 0 || y < 0 || x >= self.across || y >= self.down {
            return None;
        }
        self.squares.get_mut((y * self.across + x) as usize)
    }

    fn get(&self, x: i32, y: i32) -> Square {
        let (x, y) = (x.clamp(0, self.across - 1), y.clamp(0, self.down - 1));
        self.squares.get((y * self.across + x) as usize).copied().unwrap_or_default()
    }

    fn put(&mut self, x: i32, y: i32, q: Square) {
        if let Some(s) = self.at(x, y) {
            *s = q;
        }
    }

    /// A box, in squares.
    fn block(&mut self, [x, y, w, h]: [i32; 4], q: Square) {
        for v in y.max(0)..(y + h).min(self.down) {
            for u in x.max(0)..(x + w).min(self.across) {
                self.put(u, v, q);
            }
        }
    }

    /// All of it, by where each square is, in units.
    fn every(&mut self, of: impl Fn(f32, f32) -> Square) {
        let (across, over) = (self.across as usize, 1.0 / self.k);
        for (i, q) in self.squares.iter_mut().enumerate() {
            *q = of(((i % across) as f32 + 0.5) * over, ((i / across) as f32 + 0.5) * over);
        }
    }

    /// Every square whose middle's inside `path`, in units: `of` says what's put there, by where it is and what was.
    fn fill(&mut self, path: &Path, of: impl Fn(f32, f32, Square) -> Square) {
        let [_, top, _, low] = path.bounds();
        if !(top.is_finite() && low.is_finite()) {
            return;
        }
        let over = 1.0 / self.k;
        let mut crossed: Vec<(f32, i32)> = Vec::new();
        for y in ((top * self.k) as i32 - 1).max(0)..((low * self.k) as i32 + 2).min(self.down) {
            let v = (y as f32 + 0.5) * over;
            crossed.clear();
            for run in &path.runs {
                for (i, a) in run.iter().enumerate() {
                    let b = run[(i + 1) % run.len()];
                    if (a.1 <= v) != (b.1 <= v) {
                        crossed.push((a.0 + (v - a.1) / (b.1 - a.1) * (b.0 - a.0), if a.1 < b.1 { 1 } else { -1 }));
                    }
                }
            }
            crossed.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut round = 0;
            for two in crossed.windows(2) {
                round += two[0].1;
                if round != 0 {
                    let (from, to) = ((two[0].0 * self.k - 0.5).ceil() as i32, (two[1].0 * self.k - 0.5).ceil() as i32);
                    for x in from.max(0)..to.min(self.across) {
                        let was = self.get(x, y);
                        self.put(x, y, of((x as f32 + 0.5) * over, v, was));
                    }
                }
            }
        }
    }

    fn disc(&mut self, at: (f32, f32), r: f32, q: Square) {
        self.fill(&Path::sided(at, r, 40, 0.0), |_, _, _| q);
    }

    /// A line a square thick from place to place, in units.
    fn line(&mut self, points: &[(f32, f32)], q: Square) {
        for two in points.windows(2) {
            let [a, b] = [two[0], two[1]].map(|p| ((p.0 * self.k).floor() as i32, (p.1 * self.k).floor() as i32));
            let n = (b.0 - a.0).abs().max((b.1 - a.1).abs()).clamp(1, 400);
            for i in 0..=n {
                let of = |a: i32, b: i32| (a as f32 + (b - a) as f32 * i as f32 / n as f32).round() as i32;
                self.put(of(a.0, b.0), of(a.1, b.1), q);
            }
        }
    }

    /// `boxes` of the name's, in its place, with what `of` makes of what was there.
    fn stamp(&mut self, name: &Name, boxes: &[[i32; 4]], of: impl Fn(Square) -> Square) {
        for [x, y, w, h] in boxes {
            for v in name.at.1 + y..name.at.1 + y + h {
                for u in name.at.0 + x..name.at.0 + x + w {
                    let was = self.get(u, v);
                    self.put(u, v, of(was));
                }
            }
        }
    }
}

/// How many pixels a square of a picture is: 4 in the pop-out; on a set, one, or as many as leave it 48 squares tall.
fn square_of(s: &Stage) -> usize {
    if s.small() { (s.h / 48).max(1) } else { (s.h / 120).max(1) }
}

/// The channel's name, in boxes of a picture's squares: a capital's 48 of them tall in the pop-out, and 20 on a set.
struct Name {
    at: (i32, i32),
    p: Vec<[i32; 4]>,
    h: Vec<[i32; 4]>,
    one: Vec<[i32; 4]>,
    /// The drop in its p, which is a stamp she has; and the box round it.
    eye: Vec<[i32; 4]>,
    drop: [i32; 4],
    /// How wide and tall all of it is.
    size: (i32, i32),
}

/// Rows a square tall, each so wide, from `top`: `from` says where each begins.
fn rows(wide: &[i32], top: i32, from: impl Fn(i32) -> i32) -> impl Iterator<Item = [i32; 4]> {
    wide.iter().enumerate().map(move |(i, w)| [from(*w), top + i as i32, *w, 1])
}

fn name(small: bool) -> &'static Name {
    static BIG: OnceLock<Name> = OnceLock::new();
    static SMALL: OnceLock<Name> = OnceLock::new();
    if small {
        return SMALL.get_or_init(|| Name {
            at: (10, 13),
            p: rows(&[11, 13, 14, 15, 15, 16, 16, 16, 16, 16, 15, 15, 14, 13, 11], 5, |_| 0).chain([[0, 20, 6, 7]]).collect(),
            h: vec![[17, 0, 6, 20], [27, 0, 6, 20], [23, 7, 4, 6]],
            one: rows(&[6, 7, 8, 9, 10, 10, 10], 0, |w| 44 - w).chain([[38, 7, 6, 13]]).collect(),
            eye: rows(&[1, 1, 3, 3, 5, 5, 5, 5, 3], 7, |w| 9 - w / 2).collect(),
            drop: [7, 7, 5, 9],
            size: (44, 27),
        });
    }
    BIG.get_or_init(|| {
        // The p's bowl goes round as evenly as squares let it.
        let bowl: Vec<i32> = (0..36).map(|i| 21 + (17.4 * (1.0 - ((i as f32 - 17.5) / 18.0).abs().powf(2.3)).powf(1.0 / 2.3)).round() as i32).collect();
        let flag: Vec<i32> = (0..18).map(|i| (14 + i).min(24)).collect();
        Name {
            at: (26, 40),
            p: rows(&bowl, 12, |_| 0).chain([[0, 48, 14, 18]]).collect(),
            h: vec![[42, 0, 14, 48], [66, 0, 14, 48], [56, 16, 10, 14]],
            one: rows(&flag, 0, |w| 106 - w).chain([[92, 18, 14, 30]]).collect(),
            eye: rows(&[2, 2, 4, 4, 6, 6, 8, 8, 10, 10, 12, 12, 14, 14, 16, 16, 16, 16, 16, 16, 14, 12, 8], 18, |w| 22 - w / 2).collect(),
            drop: [14, 18, 16, 23],
            size: (106, 66),
        }
    })
}

/// How far the cursor's got with a picture: so many lines of the screen's thirty; and whether it's to be seen.
#[derive(Clone, Copy)]
struct Reach {
    lines: f32,
    seen: bool,
}

/// Shows a picture: each square what its number shows. `table` is asked for that at every row of squares, so it can be another further down:
/// she changes it while the beam's still on its way.
fn show(s: &mut Stage, of: &Painting, reach: Reach, table: impl Fn(i32) -> Table) {
    let (w, h, each) = (s.w, s.h, square_of(s));
    let dot = if s.small() { each } else { (each / 2).max(1) };
    let cell = (w.div_ceil(80).max(1), h.div_ceil(30).max(1));
    let (row, along) = (reach.lines.max(0.0) as usize, (reach.lines.max(0.0).fract() * 80.0) as usize * cell.0);
    let mut line = vec![[0u8; 4]; w];
    let mut shows = [[0u8; 4]; 16];
    let px = s.pixels_mut().as_chunks_mut::<4>().0;
    for y in (0..h).step_by(dot) {
        let v = (y / each).min(of.down.max(1) as usize - 1);
        if y % each == 0 {
            shows = table(v as i32).map(|c| if c >= HOLE { [0; 4] } else { PIXELS[usize::from(c)] });
        }
        let here = y / cell.1;
        let to = if here < row { w } else if here == row { along.min(w) } else { 0 };
        let holes = shows.iter().any(|c| c[3] == 0);
        let Some(squares) = of.squares.get(v * of.across as usize..(v + 1) * of.across as usize) else { continue };
        let dots = &DOTS[(y / dot) & 3];
        for (i, out) in line[..to].chunks_mut(dot).enumerate() {
            let Some(q) = squares.get(i * dot / each) else { break };
            out.fill(shows[usize::from(if dots[i & 3] < q.dots { q.two } else { q.one } & 15)]);
        }
        for y in y..(y + dot).min(h) {
            let Some(px) = px.get_mut(y * w..(y + 1) * w) else { continue };
            if holes {
                for (p, c) in px.iter_mut().zip(&line[..to]) {
                    if c[3] != 0 {
                        *p = *c;
                    }
                }
            } else {
                px[..to].copy_from_slice(&line[..to]);
            }
            if reach.seen && here == row {
                px.iter_mut().skip(along).take(cell.0).for_each(|p| *p = PIXELS[usize::from(WHITE)]);
            }
        }
    }
}

/// The cursor painting a picture from `from` until `to`, or a moment sooner, `f` frames in: it goes round and round the lines too quickly to be
/// followed.
fn painting(f: f32, from: f32, to: f32) -> Reach {
    // Never a whole number of lines to a screen's picture, be there 30 of those a second or 60, or it'd come straight down one column.
    let lines = ((f - from) / (to - from).max(1e-3) * 36.7).clamp(0.0, 30.0);
    Reach { lines, seen: lines < 30.0 && f >= from }
}

/// `c` until frame `at`, and a hole from there.
fn until(f: f32, at: f32, c: u8) -> u8 {
    if f >= at { HOLE } else { c }
}

/// What's heard, in eight, low to high.
fn eight(air: &Air) -> [f32; 8] {
    let bands = &air.cue.bands;
    std::array::from_fn(|i| {
        let (from, to) = (i * bands.len() / 8, ((i + 1) * bands.len() / 8).max(i * bands.len() / 8 + 1));
        let of = bands.get(from..to.min(bands.len())).unwrap_or(&[]);
        of.iter().sum::<f32>() / of.len().max(1) as f32
    })
}

// --- 0: Twelve ------------------------------------------------------------------------------------------------------------------------------

/// A drop bounces in along the name and falls into the p. There are twelve of them, and they're all there from the start, black on black, each
/// with a pool of light round it in dots; it's only ever the next one's turn to show. Then it's everybody's.
struct Twelve {
    sheet: Painting,
    /// Which drop shows when: 12 as a rule. One time in twelve it changes its mind at the edge.
    order: Vec<u8>,
    /// What the one that bounces is in, where on the wheel the twelve begin, and which way they go round it.
    color: u8,
    begins: usize,
    way: usize,
    /// One that's burnt out.
    dead: Option<u8>,
}

/// Where each is, by its corner: hopping along under the name, up the side of it, onto the 1, over and onto the H, and in. The last's the eye.
const BOUNCES: [(i32, i32); 11] = [(44, 91), (67, 89), (90, 91), (113, 89), (136, 77), (136, 42), (135, 6), (113, 16), (90, 6), (67, 16), (44, 6)];
/// And on a set.
const BOUNCES_SMALL: [(i32, i32); 11] = [(19, 38), (28, 36), (37, 38), (46, 36), (56, 38), (57, 20), (56, 2), (48, 3), (38, 1), (27, 3), (18, 6)];
/// Frames: the first's lit, how long each is, all of them are, they go; the ground goes.
const FIRST: f32 = 14.0;
const EACH: f32 = 3.0;
const EVERYBODY: f32 = 54.0;
const LEAVE: f32 = 78.0;

impl Twelve {
    fn new(s: &Stage, air: &Air) -> Twelve {
        let name = name(s.small());
        let mut p = Painting::new(s, all(0));
        let small = s.small();
        let [ex, ey, ew, eh] = name.drop;
        let eye = (name.at.0 + ex, name.at.1 + ey);
        let corners: Vec<(i32, i32)> = if small { &BOUNCES_SMALL } else { &BOUNCES }.iter().copied().chain([eye]).collect();
        // The stamp, with its corner there, and so much bigger all round.
        let drop = |(x, y): (i32, i32), more: i32| -> Vec<[i32; 4]> { name.eye.iter().map(|[u, v, w, h]| [x - eye.0 + u - more, y - eye.1 + v - more, w + more * 2, h + more * 2]).collect() };
        let at: Vec<(f32, f32)> = corners.iter().map(|(x, y)| ((*x as f32 + ew as f32 / 2.0) / p.k, (*y as f32 + eh as f32 * 0.65) / p.k)).collect();
        // Every square's the nearest one's, with fewer of its dots the further off it is.
        let right = (name.at.0 + name.size.0) as f32 / p.k;
        let beside = name.at.1 as f32 / p.k..(name.at.1 + name.size.1) as f32 / p.k;
        p.every(|x, y| {
            let mut two = [(f32::MAX, 0u8); 2];
            for (i, c) in at.iter().enumerate() {
                // What's right of the name doesn't shine through it.
                if c.0 > right && x < right && beside.contains(&y) {
                    continue;
                }
                let d = (x - c.0) * (x - c.0) + (y - c.1) * (y - c.1);
                if d < two[0].0 {
                    two = [(d, i as u8 + 1), two[0]];
                } else if d < two[1].0 {
                    two[1] = (d, i as u8 + 1);
                }
            }
            let ((d, n), next) = ((two[0].0.sqrt(), two[0].1), two[1].0.sqrt());
            // Black between one's light and the next one's, as the lead is in a window.
            if next - d < if small { 1.2 } else { 1.6 } {
                return all(0);
            }
            // It's in rings, each half as strong as the last.
            let ring = (((d - 14.0).max(0.0)) / 10.0) as usize;
            dotted(0, n, [0.75, 0.5, 0.25, 0.125][ring.min(3)])
        });
        for (boxes, n) in [(&name.p, 13), (&name.h, 14), (&name.one, 15)] {
            p.stamp(name, boxes, |_| all(n));
        }
        for (i, c) in corners.iter().enumerate() {
            let letter = |q: Square| i < 11 && (13..16).contains(&q.one);
            if i < 11 {
                p.stamp(name, &drop(*c, 1), |was| if letter(was) { was } else { all(0) });
            }
            p.stamp(name, &drop(*c, 0), |was| if letter(was) { was } else { all(i as u8 + 1) });
        }
        let lot = air.chance(620);
        let mut order: Vec<u8> = (1..=12).collect();
        if lot > 1.0 - 1.0 / 12.0 {
            order = vec![1, 3, 5, 6, 7, 8, 9, 10, 11, 10, 11, 12];
        }
        Twelve { sheet: p, order, color: BRIGHT[(air.chance(621) * 6.0) as usize % 6], begins: (air.chance(622) * 12.0) as usize, way: if air.chance(623) < 0.5 { 1 } else { 11 }, dead: (lot < 0.2).then_some(2 + (lot * 50.0) as u8) }
    }

    fn lay(&mut self, s: &mut Stage, f: f32) {
        let turn = ((f - FIRST) / EACH).floor();
        let lit = if turn < 0.0 { None } else { self.order.get(turn as usize).or(self.order.last()).copied() };
        let past = if turn < 1.0 { None } else { self.order.get(turn as usize - 1).copied() };
        // What it's touched is lit from then on.
        let touched = |n: usize| turn >= n as f32;
        let mut shows: Table = [BLACK; 16];
        for n in 1..=12u8 {
            shows[usize::from(n)] = if f >= EVERYBODY {
                let step = ((f - EVERYBODY) / 10.0) as usize;
                let c = TWELVE[(self.begins + usize::from(n) + step * self.way) % 12];
                if self.dead == Some(n) { until(f, LEAVE + f32::from(n), GRAY) } else { until(f, LEAVE + f32::from(n), c) }
            } else if lit == Some(n) {
                self.color
            } else if past == Some(n) {
                // The tube hasn't quite forgotten it: it's the same color, not lit.
                self.color & 7
            } else {
                BLACK
            };
        }
        let out = LEAVE + 13.0;
        shows[0] = until(f, out, BLACK);
        for (n, when, last) in [(15usize, 7, 0.0), (14, 9, 2.0), (13, 11, 4.0)] {
            shows[n] = until(f, 112.0 + last, if touched(when) { WHITE } else { BLACK });
        }
        show(s, &self.sheet, painting(f, 0.0, 15.0), |_| shows);
    }
}

// --- 1: Town --------------------------------------------------------------------------------------------------------------------------------

/// Eight buildings by night, whose windows are the song, low on the left; and the name, where no windows are. The drop in the p's hers: she's
/// in it, at a desk, and it's lit whatever the rest of the town does.
struct Town {
    sheet: Painting,
    /// The row the street begins at, and how many each building is tall.
    street: i32,
    tall: [i32; 8],
    /// What its sky's in, above and down by the roofs; and its walls.
    sky: (u8, u8, u8),
    /// How far up each is lit, when that was last seen to, and when each last went up.
    lit: [f32; 8],
    seen: f64,
    rose: [f64; 8],
    /// A building that's dark tonight; and whether all of them will be.
    out: Option<usize>,
    cut: bool,
}

/// Its numbers: the buildings' windows are 1 to 8, and 0's the street, and wherever it's dark.
const SKY_N: u8 = 9;
const P: u8 = 10;
const H: u8 = 11;
const ONE: u8 = 12;
const MOON: u8 = 13;
const WALL: u8 = 14;
/// The sky down by the roofs; and from the top of the name's drop on down, that.
const DUSK: u8 = 15;

/// Her at her desk, in dots half as big as a picture's squares: a lamp over her, her ear, her nose, the computer she bought, and what's on it.
const DESK: [&str; 46] = [
    "................................",
    "................................",
    "................................",
    "................................",
    "................................",
    "...............##...............",
    "...............##...............",
    "...............##...............",
    "...............##...............",
    "...............##...............",
    "...............##...............",
    "...............##...............",
    "...............##...............",
    "...............##...............",
    "...............##...............",
    "...............##...............",
    "..............####..............",
    "............########............",
    "...........##########...........",
    "...........##########...........",
    "......####......................",
    ".....######.....................",
    "....###..###....................",
    "....##....##....................",
    "....##....####..................",
    "....###..#######................",
    ".....############...##########..",
    "......#####.######..#ssssssss#..",
    "......#############.#ssssssss#..",
    ".......############.#ssssssss#..",
    "........########....#ssssssss#..",
    ".......#######......#ssssssss#..",
    "......########......#ssssssss#..",
    ".....###########....##########..",
    ".....#############.....####.....",
    "....########.#######.########...",
    "....########...#####............",
    "....########..#################.",
    "....########..#################.",
    "....########.............###....",
    "....########.............###....",
    ".....#######.............###....",
    "....#########............###....",
    "....#########............##.....",
    "........#..#....................",
    "........#..#....................",
];

/// Her, in black, in a drop whose left top corner's at (`x`, `y`) in the pop-out's pixels, as far down as `to`.
fn desk(s: &mut Stage, (x, y): (i32, i32), to: i32, screen: u8) {
    for (v, row) in DESK.iter().enumerate() {
        let y = y + v as i32 * 2;
        if y >= to {
            break;
        }
        for (u, c) in row.bytes().enumerate().filter(|(_, c)| *c != b'.') {
            boxed(s, [x + u as i32 * 2, y, 2, 2], if c == b's' { screen } else { BLACK });
        }
    }
}

impl Town {
    fn new(s: &Stage, air: &Air) -> Town {
        let small = s.small();
        let ch = |n: u32| air.chance(700 + n);
        let mut p = Painting::new(s, all(BLACK));
        let (w, h, k) = (p.across, p.down, p.k);
        let name = name(small);
        let street = (108.0 * k) as i32;
        // The sky comes up out of black, and is another color by the roofs.
        let turn = if small { 14.0 } else { 18.0 };
        let low = (name.at.1 + name.drop[1]) as f32 / k;
        p.every(|_, v| match v {
            _ if v > low => all(BLACK),
            _ if small && v < turn => all(SKY_N),
            _ if v < turn => dotted(BLACK, SKY_N, 0.25 + v / turn * 0.75),
            _ => dotted(SKY_N, DUSK, (v - turn) / 30.0),
        });
        for i in 0..if small { 12 } else { 46 } {
            p.put((ch(i) * w as f32) as i32, (ch(i + 50).powi(2) * 44.0 * k) as i32, all(MOON));
        }
        // The moon: full, half or as good as none, with its seas in dots.
        let (at, r) = ((132.0 + (ch(301) - 0.5) * 12.0, if small { 17.0 } else { 18.0 }), 12.0);
        p.disc(at, r, all(MOON));
        if !small {
            for (x, y, r) in [(-4.0, -3.0, 3.6), (3.5, 2.5, 2.7), (-2.0, 6.0, 2.3), (4.5, -6.0, 1.9), (-8.0, 2.0, 1.7)] {
                p.disc((at.0 + x, at.1 + y), r, dotted(MOON, BLACK, 0.36));
            }
        }
        let phase = (ch(302) * 3.0) as u32;
        if phase > 0 {
            let off = if phase == 1 { 9.0 } else { 4.5 };
            let shade = Path::sided((at.0 - off, at.1 - off * 0.3), r + 0.6, 40, 0.0);
            p.fill(&shade, |x, y, was| if (x - at.0).hypot(y - at.1) < r + 0.5 { if small { all(SKY_N) } else { dotted(BLACK, SKY_N, 0.7) } } else { was });
        }
        // What's behind the first row of them, as dark as the night makes it.
        let (mut x, mut i) = (0, 100);
        while x < w {
            let wide = ((5.0 + ch(i) * 8.0) * k) as i32 + 1;
            let top = ((26.0 + ch(i + 1) * 20.0) * k) as i32;
            p.block([x, top, wide, street - top], dotted(SKY_N, BLACK, 0.62));
            (x, i) = (x + wide, i + 2);
        }
        let mut tall = [1; 8];
        let mut left = 0;
        for (b, tall) in tall.iter_mut().enumerate() {
            let n = b as u32;
            let right = if b == 7 { w } else { ((n + 1) as f32 * 20.0 * k + (ch(200 + n) - 0.5) * 6.0 * k).round() as i32 };
            let top = ((15.0 + ch(210 + n) * 21.0) * k) as i32;
            *tall = (street - top).max(1);
            let wide = right - left - 1;
            p.block([left, top, wide, street - top], all(WALL));
            if !small {
                roof(&mut p, [left, top, wide], (ch(230 + n) * 7.0) as u32);
                // The light's from the left, what there is of it.
                p.block([right - 3, top, 2, street - top], dotted(WALL, BLACK, 0.5));
            }
            // The windows, a storey at a time from the street up: some have a blind down, and some nobody's in.
            let [px, py, ww, wh] = if small { [2, 2, 1, 1] } else { [[3, 3, 2, 2], [3, 4, 2, 3], [4, 3, 3, 2], [2, 3, 1, 2]][(ch(220 + n) * 4.0) as usize % 4] };
            let many = ((wide - 2 + px - ww) / px).max(0);
            let from = left + (wide - (many * px - (px - ww))) / 2;
            let mut y = street - 1 - wh;
            let mut storey = 0;
            while y > top + 1 {
                for i in 0..many {
                    let who = chance(air.seed ^ (n << 16), storey * 40 + i as u32);
                    let q = if small || who > 0.12 { all(n as u8 + 1) } else if who > 0.04 { dotted(BLACK, n as u8 + 1, 0.5) } else { all(WALL) };
                    p.block([from + i * px, y, ww, wh], q);
                }
                (y, storey) = (y - py, storey + 1);
            }
            left = right;
        }
        for (boxes, n) in [(&name.p, P), (&name.h, H), (&name.one, ONE)] {
            p.stamp(name, boxes, |_| all(n));
        }
        p.stamp(name, &name.eye, |_| all(DUSK));
        // The p's foot all but stands on the street, and a sliver of a window under it's no use to anybody.
        for x in 0..w {
            let foot = (street - 5..street).rev().find(|y| p.get(x, *y).one == P);
            for y in foot.map_or(street, |y| y + 1)..street {
                p.put(x, y, all(WALL));
            }
        }
        // The street's wet: it's the town upside down, every second row of it, and longer than it is.
        let upside = p.clone();
        for y in street..h {
            let from = street - 1 - (y - street) * 3;
            for x in 0..w {
                // Three rows come to one: what's lit in any of them.
                let n = (0..3).map(|i| upside.get(x, from - i)).map(|q| if q.dots > 8 { q.two } else { q.one }).find(|n| (1..=8).contains(n));
                p.put(x, y, all(n.filter(|_| (y - street) % 2 == 1).unwrap_or(BLACK)));
            }
        }
        let lot = ch(303);
        Town {
            sheet: p,
            street,
            tall,
            sky: [(NAVY, PLUM, GRAY), (PLUM, SALMON, GRAY), (NAVY, BLUE, PLUM), (TEAL, SKY, GRAY)][(ch(300) * 4.0) as usize % 4],
            lit: [0.0; 8],
            seen: f64::MIN,
            rose: [f64::MIN; 8],
            out: (lot < 0.3).then_some((lot / 0.3 * 8.0) as usize % 8),
            cut: lot > 1.0 - 1.0 / 12.0,
        }
    }

    /// How far up each building's lit: up at once, but no more than three times a second, and down again a storey at a time.
    fn hears(&mut self, air: &Air) {
        let now = air.cue.t;
        let gone = (now - self.seen).clamp(0.0, 0.5) as f32;
        self.seen = now;
        for (b, heard) in eight(air).into_iter().enumerate() {
            // With nothing to hear, it's an evening like any other.
            let to = if air.cue.loud < 0.02 { 0.35 + 0.4 * air.chance(400 + b as u32) } else { (heard * 1.12).clamp(0.05, 1.0) };
            let down = (self.lit[b] - gone * 0.95).max(0.0);
            if to > down && (to - down < 0.12 || (now - self.rose[b]).abs() > 0.33) {
                if to - down >= 0.12 {
                    self.rose[b] = now;
                }
                self.lit[b] = to;
            } else {
                self.lit[b] = down;
            }
        }
    }

    fn lay(&mut self, s: &mut Stage, f: f32, air: &Air) {
        self.hears(air);
        let (dark, gone) = (self.cut && (30.0..46.0).contains(&f), 66.0);
        let letter = |out: f32| if f < gone { BLACK } else { until(f, out, WHITE) };
        let (p, h, one) = (letter(88.0), letter(86.0), letter(84.0));
        let name = name(s.small());
        let low = name.at.1 + name.drop[1];
        show(s, &self.sheet, painting(f, 0.0, 15.0), |y| {
            let wet = y >= self.street;
            let up = if wet { (y - self.street) * 3 + 1 } else { self.street - y };
            let mut t = [HOLE; 16];
            if f < gone {
                t[0] = BLACK;
                t[usize::from(MOON)] = WHITE;
                t[usize::from(WALL)] = self.sky.2;
                for b in 0..8 {
                    let (k, lit) = (up as f32 / self.tall[b] as f32, self.lit[b]);
                    t[b + 1] = match () {
                        _ if f < 15.0 || dark || self.out == Some(b) || k > lit => BLACK,
                        // The last storey to have been lit's the brightest; and the street gives back half of it.
                        _ if k > lit - 0.07 => if wet { YELLOW } else { WHITE },
                        _ => if wet { BROWN } else { YELLOW },
                    };
                }
            }
            t[usize::from(SKY_N)] = until(f, 51.0, self.sky.0);
            t[usize::from(DUSK)] = if y >= low { until(f, 88.0, YELLOW) } else { until(f, 51.0, self.sky.1) };
            (t[usize::from(P)], t[usize::from(H)], t[usize::from(ONE)]) = (p, h, one);
            t
        });
        if !s.small() && (0.0..88.0).contains(&f) {
            desk(s, ((name.at.0 + name.drop[0]) * 4, low * 4), (painting(f, 0.0, 15.0).lines * 16.0) as i32, SKY);
        }
    }
}

/// What's on a roof, from its left corner: a tank, a mast, a gable.
fn roof(p: &mut Painting, [x, y, wide]: [i32; 3], what: u32) {
    let (end, mid) = (x + wide, x + wide / 2);
    let boxes: Vec<[i32; 4]> = match what {
        0 => vec![[x + 2, y - 3, 6, 3], [end - 6, y - 9, 1, 9]],
        1 => vec![[x + 3, y - 3, wide - 6, 3], [x + 6, y - 6, wide - 12, 3], [mid, y - 14, 1, 8]],
        2 => vec![[mid - 3, y - 9, 7, 6], [mid - 2, y - 10, 5, 1], [mid, y - 11, 1, 1], [mid - 3, y - 3, 1, 3], [mid + 3, y - 3, 1, 3], [mid, y - 3, 1, 3]],
        3 => (0..wide / 2).map(|i| [x + i, y - 1 - i, wide - 2 * i, 1]).collect(),
        4 => vec![[x, y - 2, 3, 2], [end - 3, y - 2, 3, 2], [mid - 1, y - 4, 3, 4]],
        5 => (0..wide / 4).map(|i| [x + i * 4, y - 2 - i % 2, 2, 3]).collect(),
        _ => vec![[end - 9, y - 4, 7, 4], [x + 3, y - 7, 1, 7], [x + 1, y - 6, 5, 1], [x + 2, y - 4, 3, 1]],
    };
    boxes.into_iter().for_each(|b| p.block(b, all(WALL)));
    // A light at the top of a mast, for whoever's flying past.
    match what {
        0 => p.put(end - 6, y - 10, all(MOON)),
        1 => p.put(mid, y - 15, all(MOON)),
        _ => {}
    }
}

// --- 2: Half a picture ----------------------------------------------------------------------------------------------------------------------

/// A picture in eight colors and sixteen numbers: the eight, twice. The squares under the name have the second lot, so that until those show
/// something else, nobody can see it's in there.
///
/// It's painted down to the middle, and stops, for long enough to be wrong about what it's of.
struct Half {
    sheet: Painting,
    /// Which it's of, above and below the middle: one play in twelve, they aren't the same.
    of: [Of; 2],
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Of {
    /// Two moons over a dark sea.
    Moons,
    /// A pyramid at dusk.
    Pyramid,
    /// Two hills, and a rainbow from one to the other.
    Hills,
}

/// The row it stops at.
const MIDDLE: f32 = 44.0;

impl Half {
    fn new(s: &Stage, air: &Air) -> Half {
        const ALL: [Of; 3] = [Of::Moons, Of::Pyramid, Of::Hills];
        let which = (air.chance(810) * 3.0) as usize % 3;
        let other = if air.chance(811) > 1.0 - 1.0 / 12.0 { (which + 1) % 3 } else { which };
        let of = [ALL[which], ALL[other]];
        let mut p = Half::painted(s, of[0]);
        if of[1] != of[0] {
            let below = Half::painted(s, of[1]);
            let from = ((MIDDLE * p.k) as i32 * p.across) as usize;
            if let (Some(to), Some(with)) = (p.squares.get_mut(from..), below.squares.get(from..)) {
                to.copy_from_slice(with);
            }
        }
        // It faces the other way as often as not.
        if air.chance(812) < 0.5 {
            for row in p.squares.chunks_exact_mut(p.across.max(1) as usize) {
                row.reverse();
            }
        }
        let name = name(s.small());
        let second = |q: Square| Square { one: q.one | 8, two: q.two | 8, dots: q.dots };
        for boxes in [&name.p, &name.h, &name.one] {
            p.stamp(name, boxes, second);
        }
        p.stamp(name, &name.eye, |q| Square { one: q.one & 7, two: q.two & 7, dots: q.dots });
        Half { sheet: p, of }
    }

    fn painted(s: &Stage, of: Of) -> Painting {
        match of {
            Of::Moons => moons(s),
            Of::Pyramid => pyramid(s),
            Of::Hills => hills(s),
        }
    }

    fn lay(&mut self, s: &mut Stage, f: f32, air: &Air) {
        let reach = if f < STOPS {
            Reach { lines: painting(f, 0.0, STOPS).lines * MIDDLE / 120.0, seen: true }
        } else if f < GOES_ON {
            // It's thinking.
            Reach { lines: 30.0 * MIDDLE / 120.0 + 0.001, seen: ((f - STOPS) / 4.0) as u32 % 2 == 0 }
        } else {
            let k = ((f - GOES_ON) / (WHOLE - GOES_ON)).clamp(0.0, 1.0);
            Reach { lines: 30.0 * (MIDDLE + (120.0 - MIDDLE) * k) / 120.0, seen: k < 1.0 }
        };
        let since = (f - WHOLE) * FRAME;
        let tables = [self.of[0].shows(since, air, true), self.of[1].shows(since, air, false)];
        let middle = (MIDDLE * self.sheet.k) as i32;
        show(s, &self.sheet, reach, |y| {
            let mut first = tables[usize::from(y >= middle)];
            self.of[usize::from(y >= middle)].lower(&mut first, y as f32 / self.sheet.k);
            std::array::from_fn(|n| {
                let c = first[n & 7];
                if n >= 8 {
                    if f >= OPENS { HOLE } else if f >= NAMED + (n - 8) as f32 { WHITE } else { c }
                } else if f >= OPENS - 4.0 {
                    HOLE
                } else if f >= ALONE {
                    unlit(c)
                } else {
                    c
                }
            })
        });
    }
}

/// The same color with its light off; and black, for one that wasn't lit.
fn unlit(c: u8) -> u8 {
    match c {
        WHITE | SILVER => GRAY,
        9..=14 => c & 7,
        _ => BLACK,
    }
}

/// Frames: it stops, goes on, is all there; the name comes out of it, a number a frame; the light goes, but for the name's; and it's gone.
const STOPS: f32 = 11.0;
const GOES_ON: f32 = 33.0;
const WHOLE: f32 = 45.0;
const NAMED: f32 = 72.0;
const ALONE: f32 = 84.0;
const OPENS: f32 = 112.0;

impl Of {
    /// What its eight numbers show, `t` seconds after all of it's there: in its upper half or its lower one. The upper one's something else until
    /// then, and some of it has to be told.
    fn shows(self, t: f32, air: &Air, upper: bool) -> [u8; 8] {
        let shut = (0.42..0.52).contains(&t) || (0.60..0.68).contains(&t);
        let before = upper && t < 0.0;
        // What the light's like varies.
        let light = (air.chance(813) * 3.0) as usize % 3;
        match self {
            Of::Moons => {
                let (sky, low) = [(NAVY, BLUE), (NAVY, BLUE), (PLUM, PINK)][light];
                let (stalk, bright) = if before { (low, WHITE) } else { (RED, SALMON) };
                [BLACK, sky, low, if shut { RED } else { WHITE }, if before { SILVER } else if shut { RED } else { BLACK }, stalk, bright, WHITE]
            }
            Of::Pyramid => {
                // The arm goes over on every beat; from one side to the other it's upright for a moment.
                let (far, left) = (air.cue.far, air.cue.beat % 2 == 0);
                let at = if t < 0.0 { 3 } else if !(0.12..0.88).contains(&far) { 1 } else if left { 0 } else { 2 };
                let arm = |i: usize| if at == i { BLACK } else { YELLOW };
                let (sky, low) = [(RED, SALMON), (PLUM, SALMON), (PLUM, PINK)][light];
                [BLACK, sky, low, YELLOW, BROWN, arm(0), arm(1), arm(2)]
            }
            Of::Hills => {
                let (sky, low) = [(PLUM, PINK), (NAVY, BLUE), (TEAL, SKY)][light];
                if before { [BLUE, sky, low, GREEN, LIME, RED, YELLOW, GREEN] } else { [BLACK, sky, low, GRAY, SILVER, if light == 0 { SKY } else { YELLOW }, if shut { GRAY } else { WHITE }, if upper { PLUM } else { WHITE }] }
            }
        }
    }

    /// What's shown by another color down at `y`.
    fn lower(self, shows: &mut [u8; 8], y: f32) {
        // Out on the water the dark's the sea's.
        if self == Of::Moons && shows[5] != RED && y >= 36.0 {
            shows[5] = shows[1];
        }
        // The keys are ivory: it's only the light that isn't.
        if self == Of::Pyramid && y >= 105.0 {
            shows[3] = WHITE;
        }
    }
}

/// Two moons over a dark sea; and what they're the eyes of.
fn moons(s: &Stage) -> Painting {
    let mut p = Painting::new(s, all(0));
    let small = s.small();
    const SEA: f32 = 36.0;
    // How high the moons are.
    let high = if small { 18.0 } else { 19.5 };
    // And how far in from the sides the claws.
    let reach = if small { 63.0 } else { 59.0 };
    p.every(|_, y| if y < SEA { if y < 20.0 { dotted(0, 1, 0.15 + y / 20.0 * 0.85) } else { dotted(1, 2, (y - 19.0) / 11.0) } } else { dotted(0, 1, 0.65 - (y - SEA) / 110.0) });
    for i in 0..if small { 10 } else { 40 } {
        let (x, y) = (chance(i, 31) * 160.0, chance(i, 32) * 30.0);
        p.put((x * p.k) as i32, (y * p.k) as i32, all(7));
    }
    // Waves: short lines, shorter the further off.
    for i in 0..90 {
        let v = chance(i, 41).powf(1.6);
        let y = SEA + 1.0 + v * 82.0;
        let long = 2.0 + v * 9.0;
        let x = chance(i, 42) * 170.0 - 5.0;
        p.line(&[(x, y), (x + long, y)], if small { all(1) } else { dotted(1, 2, 0.5) });
    }
    // The legs, and the claws.
    for side in [-1.0f32, 1.0] {
        let x = |v: f32| 80.0 + side * v;
        for (i, reach) in [66.0f32, 62.0, 54.0].into_iter().enumerate() {
            let y = 92.0 + i as f32 * 9.0;
            let leg = Path::ribbon(&[(x(38.0), y), (x(reach - 6.0), y - 3.0), (x(reach + 4.0), y + 15.0)], |k| 6.0 - k * 3.5);
            p.fill(&leg, |_, _, _| all(5));
        }
        let arm = Path::ribbon(&[(x(40.0), 88.0), (x(reach - 3.0), 84.0), (x(reach + 1.0), 72.0)], |_| 9.0);
        p.fill(&arm, |_, _, _| all(5));
        claw(&mut p, (x(reach), 62.0), side);
    }
    // The shell: lit from above, by the two of them.
    let shell = Path::ellipse((80.0, 96.0), 50.0, 33.0);
    p.fill(&shell, |x, y, _| {
        let (u, v) = ((x - 80.0) / 50.0, (y - 96.0) / 33.0);
        let up = -v - u * u * 0.5;
        if up > 0.12 { dotted(5, 6, (up - 0.12) * 1.25) } else { dotted(5, 0, (-up) * 0.62) }
    });
    for (x, y, r) in [(60.0, 78.0, 3.0), (71.0, 72.5, 2.2), (98.0, 77.0, 3.4), (87.0, 71.0, 1.8), (109.0, 87.0, 2.4), (49.0, 88.0, 2.2)] {
        p.disc((x, y), r, all(6));
    }
    p.fill(&Path::rect(72.0, 98.0, 17.0, 1.2), |_, _, _| all(0));
    for (x, side) in [(52.0f32, 1.0f32), (108.0, -1.0)] {
        // What the moon does on the water; and lower down, what that was.
        for i in 0..22 {
            let n = i + if side > 0.0 { 0 } else { 40 };
            let y = SEA + 0.5 + chance(n, 51) * 22.0;
            let u = x + (chance(n, 52) - 0.5) * (10.0 + (y - SEA) * 1.1);
            p.line(&[(u - 1.0, y), (u + 1.0, y)], all(7));
        }
        let stalk = Path::ribbon(&[(x, 29.0), (x, 50.0), (x + side * 3.0, 72.0)], |_| 7.0);
        p.fill(&stalk, |u, y, _| {
            let bright = y > SEA && (y as i32) % 2 == 0;
            if bright && (y < MIDDLE || (u - x).abs() < 1.6) { all(6) } else { all(5) }
        });
        p.disc((x, high), 13.5, all(3));
        // Their seas: a big one, in the same place on both.
        p.disc((x + side * 3.0, high + 2.5), 5.4, all(4));
        if !small {
            for (u, v, r) in [(-7.0, -4.5, 2.2), (-8.0, 4.0, 1.6), (2.0, -9.0, 1.9)] {
                p.disc((x + u * side, high + v), r, dotted(3, 4, 0.34));
            }
        }
    }
    p
}

/// One of its claws, open upward.
fn claw(p: &mut Painting, (x, y): (f32, f32), side: f32) {
    let palm = Path::ellipse((x, y), 13.0, 14.0);
    p.fill(&palm, |u, v, _| if (u - x) * -side + (y - v) > 3.0 { dotted(5, 6, 0.55) } else { all(5) });
    // What's between the two halves of it.
    let gap = Path::of(vec![(x - side * 1.0, y + 1.0), (x + side * 10.0, y - 18.0), (x - side * 3.0, y - 18.0)]);
    p.fill(&gap, |_, v, _| dotted(0, 1, 0.65 - (v - 36.0).max(0.0) / 110.0));
}

/// A pyramid at dusk; and what keeps time with it.
fn pyramid(s: &Stage) -> Painting {
    let mut p = Painting::new(s, all(0));
    let small = s.small();
    // The sun's behind it.
    const LAND: f32 = 40.0;
    p.every(|x, y| {
        if y >= LAND {
            // Down here it's a room, in what the sky leaves of the evening.
            return match y {
                _ if y < MIDDLE => dotted(4, 0, 0.45),
                _ if y < 105.0 => dotted(1, 0, 0.3 + (y - MIDDLE) / 90.0),
                _ => all(3),
            };
        }
        let far = (x - 112.0).hypot((y - 40.0) * 1.25);
        match far {
            _ if far < 13.0 => all(3),
            _ if far < 40.0 => dotted(3, 2, (far - 11.0) / 29.0),
            _ if far < 84.0 => dotted(2, 1, (far - 40.0) / 44.0),
            _ => dotted(1, 0, (far - 84.0) / 60.0),
        }
    });
    // Dunes; which are what's on the table behind it.
    let dunes = Path::of(vec![(0.0, 46.0), (0.0, 36.0), (18.0, 33.0), (40.0, 38.0), (62.0, 40.0), (100.0, 39.0), (126.0, 35.0), (150.0, 38.0), (160.0, 36.0), (160.0, 46.0)]);
    p.fill(&dunes, |_, y, was| if y < MIDDLE { dotted(4, 0, 0.45 + (y - 34.0) / 40.0) } else { was });
    // The keys it's standing over.
    for i in 0..16 {
        let x = i as f32 * 10.0;
        p.fill(&Path::rect(x, 107.0, 10.0, 14.0), |u, v, _| if u > x + 9.0 || v < 108.0 { all(0) } else { all(3) });
    }
    for i in (0..16).filter(|i| ![2, 6].contains(&(i % 7))) {
        p.fill(&Path::rect(i as f32 * 10.0 + 6.5, 107.0, 6.0, 8.0), |_, _, _| all(0));
    }
    let (top, foot) = ((82.0, if small { 5.0 } else { 6.0 }), 98.0);
    let at = |k: f32, y: f32| (top.0 + (y - top.1) * k, y);
    // Two sides of it: one in the light, one not.
    let (left, edge, right) = (-0.74, 0.4, 0.72);
    p.fill(&Path::of(vec![top, at(left, foot), at(edge, foot)]), |_, y, _| dotted(3, 4, if y < MIDDLE { 0.0 } else { (y - MIDDLE) / 190.0 }));
    p.fill(&Path::of(vec![top, at(edge, foot), at(right, foot - 6.0)]), |_, y, _| dotted(4, 0, 0.12 + y / 260.0));
    if !small {
        // Its stones, for as long as they're stones.
        for i in 0..9 {
            let y = 9.0 + i as f32 * 4.0;
            let (a, b) = (at(left, y).0 + 1.0, at(edge, y).0 - 1.0);
            p.line(&[(a, y), (b, y)], dotted(3, 4, 0.5));
            for x in (0..12).map(|j| 34.0 + j as f32 * 8.0 + if i % 2 == 0 { 4.0 } else { 0.0 }).filter(|x| (a + 1.0..b - 1.0).contains(x)) {
                p.line(&[(x, y), (x, y + 3.0)], dotted(3, 4, 0.5));
            }
        }
    }
    // Its foot, and the key it's wound with.
    let (from, key) = if small { (6.0, 147.0) } else { (8.0, 144.5) };
    p.fill(&Path::rect(from, 97.0, 160.0 - from * 2.0, 8.0), |_, y, _| if y < 99.0 { all(4) } else { dotted(4, 0, 0.5) });
    p.fill(&Path::rect(132.0, 75.0, key - 137.0, 3.0), |_, _, _| all(4));
    p.fill(&Path::ring((key, 76.5), 5.6, 3.4, 0.0, std::f32::consts::TAU), |_, _, _| all(3));
    // A plate, as what's behind the arm has to be all of one color, and the marks it's set by.
    let pivot = (73.0, 92.0);
    let plate = [(54.0, MIDDLE + 1.5), (92.0, MIDDLE + 1.5), (80.0, 97.0), (66.0, 97.0)];
    p.fill(&Path::of(plate.to_vec()), |_, _, _| all(3));
    if !small {
        p.line(&[plate[3], plate[0], plate[1], plate[2]], all(4));
        // Those are beside it, where the arm never is.
        for i in 0..11 {
            let y = MIDDLE + 8.0 + i as f32 * 4.0;
            let x = 80.0 + (97.0 - y) * 12.0 / 51.5 + 2.0;
            p.line(&[(x, y), (x + if i % 5 == 0 { 5.0 } else { 2.0 }, y)], all(4));
        }
    }
    // The arm, three times: whichever it is that shows.
    for (n, lean) in [(5, -0.27f32), (7, 0.27), (6, 0.0)] {
        let tip = |r: f32| (pivot.0 + lean.sin() * r, pivot.1 - lean.cos() * r);
        p.fill(&Path::ribbon(&[pivot, tip(45.0)], |_| if small { 3.0 } else { 2.2 }), |_, _, _| all(n));
        p.fill(&Path::ribbon(&[tip(25.0), tip(36.0)], |k| 7.0 + k * 6.0), |_, _, _| all(n));
    }
    p.disc(pivot, 3.6, all(4));
    p
}

/// Two hills with a rainbow between them, in pink light; and who's under it.
fn hills(s: &Stage) -> Painting {
    let mut p = Painting::new(s, all(0));
    let small = s.small();
    p.every(|_, y| if y < MIDDLE { dotted(1, 2, y / 30.0) } else { dotted(2, 1, (y - MIDDLE) / 70.0) });
    // Clouds.
    for (x, y, w) in [(8.0, 7.0, 24.0), (16.0, 4.5, 13.0), (128.0, 8.0, 27.0), (136.0, 5.5, 13.0), (70.0, 4.0, 16.0)] {
        p.fill(&Path::rect(x, y, w, 2.0), |_, _, _| all(2));
    }
    // A hill each side, with a few trees on it: the light's on the left, and it's another color where it's hollow.
    for (x, side) in [(38.0, 1.0f32), (122.0, -1.0)] {
        for (u, tall) in [(-9.0, 2.0), (-6.0, 4.0), (-4.0, 3.0), (7.0, 3.0), (9.0, 2.0)] {
            let y = 42.0 - (27.0f32 * 27.0 - u * u).sqrt();
            p.line(&[(x + u * side, y + 1.0), (x + u * side, y - tall)], all(3));
        }
        p.fill(&Path::sided((x, 42.0), 27.0, 48, 0.0), |u, v, _| {
            let k = ((x - u) * 0.7 + (42.0 - v)) / 27.0;
            if k > 0.25 { dotted(3, 4, (k - 0.25) * 1.1) } else { all(3) }
        });
        p.fill(&Path::ellipse((x + side * 3.0, 45.0), 16.0, 18.0), |_, v, _| if v < MIDDLE { all(7) } else { dotted(1, 2, (v - MIDDLE) / 24.0) });
    }
    // The head, which is what's under it all; then the rainbow over that, and what's at both its ends.
    p.fill(&Path::ellipse((80.0, 87.0), 44.0, 42.0), |x, y, was| {
        if y < MIDDLE {
            return was;
        }
        let k = ((80.0 - x) * 0.6 + (80.0 - y)) / 42.0;
        if k > 0.0 { dotted(3, 4, k * 1.1) } else { dotted(3, 0, -k * 0.55) }
    });
    p.fill(&Path::of(vec![(36.0, 128.0), (50.0, 113.0), (110.0, 113.0), (124.0, 128.0)]), |_, _, _| all(3));
    let stripes: &[(f32, Square)] = if small { &[(48.0, all(5)), (45.0, all(6)), (42.0, all(0))] } else { &[(48.6, all(5)), (47.0, dotted(5, 6, 0.5)), (45.4, all(6)), (43.8, dotted(6, 0, 0.5)), (42.2, all(0))] };
    for (r, q) in stripes {
        let arch = Path::ring((80.0, 62.0), *r, if small { 3.2 } else { 1.9 }, std::f32::consts::PI, std::f32::consts::TAU);
        p.fill(&arch, |_, _, _| *q);
    }
    for side in [-1.0f32, 1.0] {
        let x = 80.0 + side * 45.0;
        p.fill(&Path::round(x - 9.0, 58.0, 18.0, 34.0, 8.0), |_, _, _| all(0));
        p.fill(&Path::round(x - 6.5 + side * 1.5, 61.0, 13.0, 28.0, 6.0), |_, y, _| if y < 70.0 { dotted(5, 7, 0.4) } else { all(5) });
        p.fill(&Path::round(x - side * 11.0 - 3.0, 60.0, 6.0, 30.0, 3.0), |_, _, _| all(0));
        // An eye.
        let at = (80.0 + side * 17.0, 77.0);
        p.disc(at, 8.0, all(6));
        p.disc((at.0 - side * 1.5, at.1 + 1.0), 4.6, all(0));
        if !small {
            p.disc((at.0 - side * 1.5 - 1.6, at.1 - 0.8), 1.5, all(6));
        }
    }
    // Its nose and its teeth, and whiskers.
    p.fill(&Path::ellipse((80.0, 98.0), 17.0, 12.5), |_, y, _| dotted(4, 7, (104.0 - y) / 40.0));
    p.fill(&Path::ellipse((80.0, 90.5), 6.4, 4.4), |_, y, _| if y < 89.0 { dotted(2, 7, 0.4) } else { all(2) });
    p.line(&[(80.0, 95.0), (80.0, 101.0)], all(0));
    p.line(&[(72.0, 103.0), (80.0, 101.0), (88.0, 103.0)], all(0));
    p.fill(&Path::rect(76.0, 103.0, 8.0, 8.0), |x, _, _| if (x - 80.0).abs() < 0.6 { all(0) } else { all(7) });
    if !small {
        for side in [-1.0f32, 1.0] {
            for (y, down) in [(94.0, -4.0), (98.0, 0.0), (102.0, 5.0)] {
                p.line(&[(80.0 + side * 12.0, y), (80.0 + side * 36.0, y + down)], all(7));
            }
        }
    }
    p
}

// --- 3: The sign ----------------------------------------------------------------------------------------------------------------------------

/// A motel's sign, off the main road: a rat goes off the high board into the pool, which is the p's drop. There's one of it for every place it's
/// in on the way, all of them up there all day, and it only ever moves because the next one's lit.
struct Sign {
    sheet: Painting,
    /// The rat's color, the letters' unlit and lit, and the sky's.
    rat: u8,
    letters: (u8, u8),
    sky: u8,
    /// The row its p begins at: below that, the rat's numbers are other things.
    top: i32,
    /// Which way the bulbs run; and whether it'll go at all, tonight.
    way: u32,
    goes: bool,
    /// Its words are on it.
    worded: bool,
}

/// Its numbers: 1 to 5 are the rat's, and 13 to 15 the bulbs', every third one of which is lit. What the letters light of the board is 6.
const LIT_S: u8 = 6;
const P_S: u8 = 7;
const H_S: u8 = 8;
const ONE_S: u8 = 9;
const POOL: u8 = 10;
const WORDS: u8 = 11;
const NIGHT: u8 = 12;
/// Frames: the power comes on; it's on the board, and then in each of the others; it's in; the words; the sky goes; the sign; and the name.
const ON: f32 = 16.0;
const JUMPS: [f32; 5] = [18.0, 32.0, 36.0, 40.0, 44.0];
const IN: f32 = 47.0;
const DARK: f32 = 80.0;
const AWAY: f32 = 88.0;
const LAST: f32 = 114.0;

/// It, in squares: `#` is lit, and `o` a line across that. On the board, it's on its toes; in the air, on its front, or going down with its head
/// where its tail was; and rolled up on the way from one to the other. The line round all of it's put on as it's painted.
const STANDS: [&str; 28] = [
    "..................#####.......",
    "..........####..#########.....",
    ".........#####o####ooo####....",
    ".........####o####ooooo###....",
    ".........####o####ooooo####...",
    ".........####o####ooooo####...",
    "..........###o#####ooo####....",
    "..........####o##########.....",
    "........#######oo#####o#......",
    "......###oo######ooooo###.....",
    ".....####oo##############.....",
    "##.######################.....",
    "###o#####################.....",
    "###o####################......",
    "##.o###################.......",
    ".....oo#############o.........",
    ".......ooooo#####ooo#.........",
    ".##################o###.......",
    "####################o###......",
    "####################o###......",
    ".##################o####......",
    "............oooooooo####......",
    ".............###########...##.",
    ".............###########..##..",
    ".............###########..##..",
    ".............####o######..##..",
    "..........#######o##########..",
    ".........########o##oo####....",
];
const FLIES: [&str; 19] = [
    "...............#####................",
    ".........####o########..............",
    "........####o###ooo####.............",
    "........####o##ooooo###.............",
    "........####o##ooooo###...........#.",
    ".........###o##ooooo###..........##.",
    ".......#####o###ooo###o.........##..",
    ".....###oo###o#######o####.....###..",
    ".##.####oo####ooooooo########.###...",
    "####o#########################o##...",
    "####o#########################o.....",
    ".##.o#######################o#####..",
    ".....oo################ooooo########",
    ".......oooooooo#####o###############",
    ".################oo##o#############.",
    "##################oo##ooooooooooo...",
    "##################oo################",
    ".################oo#################",
    "......................############..",
];
const ROLLS: [&str; 22] = [
    "........#####.................",
    "..####o########...............",
    ".####o###ooo####.######.......",
    ".####o##ooooo###o########.....",
    ".####o##ooooo###o#########....",
    "..###o##ooooo###o##########...",
    ".....#o##ooo###o############..",
    "...###oo######o#############..",
    "..#######ooooo###############.",
    "..##oo########o##############.",
    "..##oo########o##############.",
    "..############o##############.",
    "..##########oo##############o#",
    "..########oo###o###########o##",
    "..#######o######oo########o##.",
    ".#######o##########ooo###o##..",
    ".######o############oo##o##...",
    "#oo###o##############o##......",
    "##ooooo#############oo#.......",
    "##.########ooooooooo###.......",
    "....##################........",
    ".....###############..........",
];

/// One of those, painted in number `n` with its top left corner at (`x`, `y`) in units; turned a quarter to the left, if it's on its way `down`.
fn rat(p: &mut Painting, of: &[&str], (x, y): (i32, i32), down: bool, n: u8) {
    let (wide, tall) = (of.first().map_or(0, |r| r.len()) as i32, of.len() as i32);
    let at = |u: i32, v: i32| -> u8 {
        let (u, v) = if down { (wide - 1 - v, u) } else { (u, v) };
        usize::try_from(v).ok().and_then(|v| of.get(v)).and_then(|r| r.as_bytes().get(usize::try_from(u).ok()?)).copied().unwrap_or(b'.')
    };
    let (w, h) = if down { (tall, wide) } else { (wide, tall) };
    if p.k < 1.0 {
        // On a set, whatever's mostly it is.
        for v in (y as f32 * p.k) as i32..=((y + h) as f32 * p.k) as i32 {
            for u in (x as f32 * p.k) as i32..=((x + w) as f32 * p.k) as i32 {
                let lit = (0..9).filter(|i| {
                    let of = |a: i32, i: i32, from: i32| ((a as f32 + (i as f32 + 0.5) / 3.0) / p.k).floor() as i32 - from;
                    at(of(u, i % 3, x), of(v, i / 3, y)) == b'#'
                });
                if lit.count() > 4 {
                    p.put(u, v, all(n));
                }
            }
        }
        return;
    }
    for v in -1..=h {
        for u in -1..=w {
            let edge = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(i, j)| at(u + i, v + j) == b'#');
            match at(u, v) {
                b'#' => p.put(x + u, y + v, all(n)),
                b'o' => p.put(x + u, y + v, all(0)),
                _ if edge => p.put(x + u, y + v, all(0)),
                _ => {}
            }
        }
    }
}

impl Sign {
    fn new(s: &Stage, air: &Air) -> Sign {
        let name = name(s.small());
        let small = s.small();
        let mut p = Painting::new(s, all(0));
        // Dusk, with a few stars, which are on the same wires as the bulbs.
        p.every(|x, y| if y > 104.0 + (x * 0.11).sin() * 2.0 { all(0) } else if small { all(NIGHT) } else { dotted(0, NIGHT, 0.32 + y / 90.0) });
        for i in 0..if small { 0 } else { 34 } {
            p.put((air.chance(840 + i) * 160.0) as i32, (air.chance(880 + i) * 40.0) as i32, all(13 + (i % 3) as u8));
        }
        // The board, on its two posts, and bulbs all the way round.
        let [l, t, r, b] = [11.0, 35.0, 149.0, 111.0];
        p.fill(&Path::rect(30.0, b, 4.0, 12.0), |_, _, _| all(0));
        p.fill(&Path::rect(126.0, b, 4.0, 12.0), |_, _, _| all(0));
        p.fill(&Path::rect(l, t, r - l, b - t), |_, _, _| all(0));
        let step = if small { 5.0 } else { 4.0 };
        let (wide, tall) = (r - l - 4.0, b - t - 4.0);
        let round = (wide + tall) * 2.0;
        let many = ((round / step / 3.0) as i32 * 3).max(3);
        for i in 0..many {
            let d = i as f32 * round / many as f32;
            let (x, y) = match d {
                _ if d < wide => (d, 0.0),
                _ if d < wide + tall => (wide, d - wide),
                _ if d < wide * 2.0 + tall => (wide * 2.0 + tall - d, tall),
                _ => (0.0, round - d),
            };
            let n = all(13 + (i % 3) as u8);
            let (x, y) = (((l + 1.0 + x) * p.k) as i32, ((t + 1.0 + y) * p.k) as i32);
            p.block(if small { [x, y, 1, 1] } else { [x, y, 2, 2] }, n);
        }
        for (boxes, n) in [(&name.p, P_S), (&name.h, H_S), (&name.one, ONE_S)] {
            p.stamp(name, boxes, |_| all(n));
        }
        p.stamp(name, &name.eye, |_| all(POOL));
        // The high board, and the ladder up to it: as low as it goes over the sign, for all of the rat to be seen on any television.
        let high = if small { 29.0 } else { 32.0 };
        for l in [&[(121.0f32, high), (160.0, high)][..], &[(121.0, high + 1.0), (160.0, high + 1.0)], &[(154.0, high + 1.0), (154.0, 118.0)], &[(158.0, high + 1.0), (158.0, 118.0)]] {
            p.line(l, all(0));
        }
        for i in 0..if small { 0 } else { 21 } {
            p.line(&[(154.0, high + 5.0 + i as f32 * 4.0), (158.0, high + 5.0 + i as f32 * 4.0)], all(0));
        }
        // It, in every place it's in, each painted for itself. Up there it's two rows shorter than it's drawn, which are two of a kind with those
        // they're next to. The last's on its way down, and there's nothing of it past what's seen but its tail and its feet.
        let stands: Vec<&str> = STANDS.iter().enumerate().filter(|(i, _)| small || ![19, 24].contains(i)).map(|(_, r)| *r).collect();
        let (up, flies) = if small { (1, 0) } else { (6, 6) };
        let places: [(&[&str], (i32, i32), bool); 4] = [(&stands, (122, up), false), (&FLIES, (87, flies), false), (&ROLLS, (57, 7), false), (&FLIES, (37, 0), true)];
        for (n, (of, at, down)) in places.into_iter().enumerate() {
            rat(&mut p, of, at, down, n as u8 + 1);
        }
        // Half of the sky's dots near one are that one's too: nobody can tell, until it's lit and lights them.
        const NEAR: [(f32, f32); 4] = [(136.0, 19.0), (104.0, 16.0), (72.0, 18.0), (47.0, 18.0)];
        for y in 0..if small { 0 } else { p.down } {
            for x in 0..p.across {
                let q = p.get(x, y);
                let near = NEAR.iter().map(|at| (x as f32 - at.0).hypot(y as f32 - at.1)).enumerate().min_by(|a, b| a.1.total_cmp(&b.1));
                if let Some((n, far)) = near
                    && (q.one, q.two) == (0, NIGHT)
                    && (far < 16.0 && (x + y) % 2 == 0 || far < 21.0 && x % 2 == 0 && y % 2 == 0)
                {
                    p.put(x, y, Square { two: n as u8 + 1, ..q });
                }
            }
        }
        // The letters light the board round them, in dots.
        for (far, much) in if small { &[][..] } else { &[(2, 0.25), (1, 0.5)] } {
            for boxes in [&name.p, &name.h, &name.one] {
                let wider: Vec<[i32; 4]> = boxes.iter().map(|[x, y, w, h]| [x - far, y - far, w + far * 2, h + far * 2]).collect();
                p.stamp(name, &wider, |was| if was.one == 0 && matches!(was.two, 0 | LIT_S) { dotted(0, LIT_S, *much) } else { was });
            }
        }
        // Its feet and its tail, which are the last there is of it; and the splash.
        let mut bent = |line: &[(f32, f32)], n: u8, wide: f32| p.fill(&Path::ribbon(line, |k| wide * (1.0 - k * 0.3)), |_, _, _| all(n));
        for (line, wide) in [(&[(47.0f32, 60.0f32), (44.5, 52.0), (40.0, 50.0)][..], 3.0), (&[(49.0, 60.0), (51.5, 52.0), (56.0, 50.0)], 3.0), (&[(48.0, 60.0), (48.4, 53.0), (45.6, 47.0), (49.4, 42.5), (47.6, 37.5)], 1.7)] {
            bent(line, 5, if small { 2.6 } else { wide });
        }
        // Drops thrown up out of it, further and further off. Down here 2 to 4 aren't the rat.
        for ring in 0..if small { 0 } else { 3u8 } {
            let r = 11.0 + f32::from(ring) * 4.0;
            for i in 0..9 {
                let a = -0.35 - i as f32 * 0.305 - f32::from(ring) * 0.12;
                let (x, y) = ((48.0 + a.cos() * r) as i32, (69.0 + a.sin() * r * 1.1) as i32);
                for (u, v) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    if p.get(x + u, y + v) == all(P_S) && (ring < 2 || u == 0) {
                        p.put(x + u, y + v, all(2 + ring));
                    }
                }
            }
        }
        p.stamp(name, &name.eye, |_| all(POOL));
        // An evening, letters, and a rat to be seen against the both of them.
        const NIGHTS: [(u8, (u8, u8), u8); 6] = [(NAVY, (PLUM, PINK), YELLOW), (PLUM, (TEAL, SKY), YELLOW), (NAVY, (RED, SALMON), WHITE), (PLUM, (GREEN, LIME), WHITE), (TEAL, (RED, SALMON), YELLOW), (RED, (NAVY, BLUE), YELLOW)];
        let (sky, letters, rat) = NIGHTS[(air.chance(830) * 6.0) as usize % 6];
        Sign {
            sheet: p,
            top: name.at.1 + name.p.first().map_or(0, |b| b[1]),
            rat,
            letters,
            sky,
            way: if air.chance(833) < 0.5 { 1 } else { 2 },
            goes: air.chance(834) < 11.0 / 12.0,
            worded: small,
        }
    }

    /// The words, in what room there is right of the p's foot: a dot of her letters is a square.
    fn words(&mut self, letters: &mut Letters) {
        let text = t::MOTTO.t();
        let mut x = 94 - (long(text) as i32 * 8).min(92) / 2;
        for c in in_order(text).chars() {
            let c = letters.get(c);
            for (v, row) in c.rows.iter().enumerate() {
                for u in (0..c.cells * 8).filter(|u| row & (0x8000 >> u) != 0) {
                    self.sheet.put(x + u as i32, 91 + v as i32, all(WORDS));
                }
            }
            x += c.cells as i32 * 8;
        }
        self.worded = true;
    }

    fn lay(&mut self, s: &mut Stage, f: f32) {
        let lit = JUMPS.iter().rposition(|j| f >= *j).map(|i| if self.goes { i } else { 0 });
        let on = f >= ON;
        let glass = |c: u8| if f >= DARK { HOLE } else { c };
        let mut shows: Table = [HOLE; 16];
        shows[0] = if f >= AWAY { HOLE } else { BLACK };
        for n in 0..4 {
            // Not lit, it's glass, with the evening in it.
            shows[n + 1] = if f >= AWAY { HOLE } else if lit == Some(n) { self.rat } else { glass(self.sky) };
        }
        let feet = lit == Some(4) && f < IN + 12.0;
        shows[5] = if f >= AWAY { HOLE } else if feet { self.rat } else { BLACK };
        shows[usize::from(LIT_S)] = if f >= AWAY - 4.0 { HOLE } else if f >= IN + 8.0 { self.letters.0 } else { BLACK };
        let word = |at: f32| if f >= AWAY - 4.0 { WHITE } else if f >= at { self.letters.1 } else { self.letters.0 };
        shows[usize::from(P_S)] = until(f, LAST + 4.0, word(IN));
        shows[usize::from(H_S)] = until(f, LAST + 2.0, word(IN + 4.0));
        shows[usize::from(ONE_S)] = until(f, LAST, word(IN + 8.0));
        // It's water, and has to be told from what it's in.
        let water = if self.letters.1 == SKY { [NAVY, BLUE] } else { [TEAL, SKY] };
        shows[usize::from(POOL)] = if f >= AWAY { HOLE } else if self.goes && (IN..IN + 6.0).contains(&f) { WHITE } else { water[usize::from(on)] };
        shows[usize::from(WORDS)] = until(f, LAST, if f < IN + 12.0 || (IN + 14.0..IN + 16.0).contains(&f) { GRAY } else { WHITE });
        shows[usize::from(NIGHT)] = glass(self.sky);
        for i in 0..3u32 {
            let turn = (f / 3.0).max(0.0) as u32 * self.way + i;
            shows[13 + i as usize] = if f >= LAST - 8.0 { HOLE } else if !on { BROWN } else if turn.is_multiple_of(3) { YELLOW } else { BROWN };
        }
        let wet = self.goes && f >= IN;
        let p = shows[usize::from(P_S)];
        show(s, &self.sheet, painting(f, 0.0, 15.0), |y| {
            let mut shows = shows;
            if y >= self.top {
                // Down here these are the p's own, until they're the splash.
                for ring in 2..5u8 {
                    let at = IN + f32::from(ring - 2) * 2.0;
                    shows[usize::from(ring)] = if wet && (at..at + 3.0).contains(&f) { SKY } else { p };
                }
                shows[5] = if feet { self.rat } else { p };
            }
            shows
        });
    }
}

// --- Letters --------------------------------------------------------------------------------------------------------------------------------

/// Her letters: every one of them in a cell, eight dots wide and sixteen tall.
static CELLS: Cast = Cast { role: "Krand's letters", cuts: &[Cut::new("Consolas", 700, NORMAL), Cut::new("Lucida Console", 400, NORMAL), Cut::new("Courier New", 700, NORMAL)], track: 0.0 };
/// And for what those haven't got: two cells wide where a letter's as wide as it's tall.
static EAST: Cast = Cast { role: "Krand's letters of the East", cuts: &[Cut::new("Yu Gothic UI", 600, NORMAL), Cut::new("Yu Gothic UI", 400, NORMAL), Cut::new("Microsoft YaHei UI", 400, NORMAL)], track: 0.0 };
static HANGUL: Cast = Cast { role: "Krand's Hangul", cuts: &[Cut::new("Malgun Gothic", 400, NORMAL), Cut::new("Yu Gothic UI", 400, NORMAL)], track: 0.0 };
static REST: Cast = Cast { role: "Krand's other letters", cuts: &[Cut::new("Segoe UI", 700, NORMAL), Cut::new("Arial", 700, NORMAL)], track: 0.0 };

/// A letter's dots, the leftmost of a row its highest bit; and how many cells it's in.
#[derive(Clone, Copy, Default)]
struct Letter {
    rows: [u16; 16],
    cells: usize,
}

/// Those that come out of any face as a blot at eight dots, so she's drawn them herself: the row each begins at, and it.
const DRAWN: [(char, usize, &[u8]); 4] = [
    ('M', 2, &[0b1100011, 0b1100011, 0b1110111, 0b1111111, 0b1101011, 0b1101011, 0b1100011, 0b1100011, 0b1100011, 0b1100011]),
    ('W', 2, &[0b1100011, 0b1100011, 0b1100011, 0b1100011, 0b1101011, 0b1101011, 0b1101011, 0b1111111, 0b1110111, 0b1100011]),
    ('m', 5, &[0b1111110, 0b1111111, 0b1101011, 0b1101011, 0b1101011, 0b1101011, 0b1101011]),
    ('w', 5, &[0b1100011, 0b1100011, 0b1101011, 0b1101011, 0b1101011, 0b1111111, 0b0110110]),
];

/// The letters she's made so far.
#[derive(Default)]
struct Letters(HashMap<char, Letter>);

impl Letters {
    fn get(&mut self, c: char) -> Letter {
        if self.0.len() > 600 {
            self.0.clear();
        }
        *self.0.entry(c).or_insert_with(|| lettered(c))
    }
}

/// How many cells `c` takes: the East's letters are two wide.
fn cells(c: char) -> usize {
    match c as u32 {
        0x1100..=0x115f | 0x2e80..=0x303e | 0x3041..=0xa4cf | 0xac00..=0xd7a3 | 0xf900..=0xfaff | 0xfe30..=0xfe4f | 0xff00..=0xff60 | 0x1f000..=0x3ffff => 2,
        _ => 1,
    }
}

/// How many `text` does.
fn long(text: &str) -> usize {
    text.chars().map(cells).sum()
}

/// `text` in lines of so many cells at the most, between its words where that can be; no more than `most` lines of it, the last cut short.
fn wrapped(text: &str, wide: usize, most: usize) -> Vec<String> {
    let mut out: Vec<String> = vec![String::new()];
    for w in text.split_whitespace() {
        let mut w = w.to_string();
        loop {
            let last = out.last().cloned().unwrap_or_default();
            let longer = if last.is_empty() { w.clone() } else { format!("{last} {w}") };
            if long(&longer) <= wide {
                if let Some(l) = out.last_mut() {
                    *l = longer;
                }
                break;
            }
            if !last.is_empty() {
                out.push(String::new());
                continue;
            }
            // A word that's longer than a line by itself.
            let mut some = String::new();
            while let Some(c) = w.chars().next()
                && long(&some) + cells(c) <= wide
            {
                some.push(w.remove(0));
            }
            if some.is_empty() {
                break;
            }
            // No line begins with what ends a sentence.
            if w.starts_with(['、', '。', '」', '）', '！', '？', 'ー']) && some.chars().count() > 1 && let Some(c) = some.pop() {
                w.insert(0, c);
            }
            if let Some(l) = out.last_mut() {
                *l = some;
            }
            if w.is_empty() {
                break;
            }
            out.push(String::new());
        }
        if out.len() > most {
            break;
        }
    }
    if out.len() > most {
        out.truncate(most);
        if let Some(l) = out.last_mut() {
            while long(l) + 1 > wide && l.pop().is_some() {}
            l.push('…');
        }
    }
    out
}

/// The same, its lines as near one length as they go.
fn balanced(text: &str, wide: usize, most: usize) -> Vec<String> {
    let mut best = wrapped(text, wide, most);
    for wide in (8..wide).rev() {
        let next = wrapped(text, wide, most + 1);
        if next.len() > best.len() || next.iter().any(|l| l.ends_with('…')) || text.split_whitespace().any(|w| long(w) > wide) {
            break;
        }
        best = next;
    }
    best
}

/// `text` in the first of `sizes` that it goes in, `wide` pixels across: how many pixels a dot is, and in how many lines at the most. It's cut
/// short in the last of them, if it has to be.
fn sized(text: &str, sizes: &[((i32, i32), usize)], wide: i32) -> ((i32, i32), Vec<String>) {
    let across = |big: (i32, i32)| (wide / (8 * big.0.max(1))) as usize;
    let whole = |rows: &[String]| !rows.last().is_some_and(|r| r.ends_with('…')) || text.trim_end().ends_with('…');
    let last = sizes.last().copied().unwrap_or(((1, 1), 1));
    sizes.iter().map(|(big, most)| (*big, balanced(text, across(*big), *most))).find(|(_, rows)| whole(rows)).unwrap_or_else(|| (last.0, wrapped(text, across(last.0), last.1)))
}

/// `c` in dots: whichever of its cell's the letter goes through the middle of.
fn lettered(c: char) -> Letter {
    let (n, cells) = (c as u32, cells(c));
    let two = cells == 2;
    if c.is_whitespace() || c.is_control() {
        return Letter { cells, ..Letter::default() };
    }
    if let Some((_, top, dots)) = DRAWN.iter().find(|d| d.0 == c) {
        let mut rows = [0; 16];
        rows.iter_mut().skip(*top).zip(*dots).for_each(|(r, d)| *r = u16::from(*d) << 9);
        return Letter { rows, cells };
    }
    let cast = match n {
        0..=0x52f | 0x1e00..=0x259f => &CELLS,
        0x1100..=0x11ff | 0x3130..=0x318f | 0xac00..=0xd7a3 => &HANGUL,
        _ if two => &EAST,
        _ => &REST,
    };
    let w = word(cast, &c.to_string(), 0.0);
    let Some(l) = w.letters.first() else { return Letter { cells, ..Letter::default() } };
    let wide = cells as f32 * 8.0;
    // As wide as its cell, and its capitals ten dots tall, or as tall as leaves room for what's on them; a letter of the East's as tall as it's
    // wide.
    let over = l.path.runs.iter().flatten().map(|p| -p.1).fold(0.0, f32::max);
    let (kx, ky) = (wide / l.wide.max(0.1), if two { wide / l.wide.max(0.1) } else { (12.0 / (1.0 + over)).min(10.0) });
    let foot = if two { 13.0 } else { 12.0 };
    let crossed = |v: f32| -> Vec<(f32, i32)> {
        let mut at: Vec<(f32, i32)> = Vec::new();
        for run in &l.path.runs {
            for (i, a) in run.iter().enumerate() {
                let b = run[(i + 1) % run.len()];
                if (a.1 <= v) != (b.1 <= v) {
                    at.push(((a.0 + (v - a.1) / (b.1 - a.1) * (b.0 - a.0)) * kx, if a.1 < b.1 { 1 } else { -1 }));
                }
            }
        }
        at.sort_by(|a, b| a.0.total_cmp(&b.0));
        at
    };
    let of = |lines: &[Vec<(f32, i32)>], off: f32| -> ([u16; 16], f32) {
        let (mut rows, mut doubt) = ([0u16; 16], 0.0);
        for (row, lines) in rows.iter_mut().zip(lines.chunks(4)) {
            // How much of each dot it covers, by four looks at it.
            let mut much = [0.0f32; 16];
            for line in lines {
                let (mut round, mut from) = (0, 0.0);
                for (x, way) in line {
                    if round != 0 {
                        for (i, m) in much.iter_mut().enumerate() {
                            *m += ((x + off).min(i as f32 + 1.0) - (from + off).max(i as f32)).max(0.0) / 4.0;
                        }
                    }
                    (round, from) = (round + way, *x);
                }
            }
            for (i, m) in much.iter().enumerate() {
                doubt += m.min(1.0 - m.min(1.0));
                if *m > 0.5 && (i as f32) < wide {
                    *row |= 0x8000 >> i;
                }
            }
        }
        (rows, doubt)
    };
    // It's nudged to where the most of its dots are all there or not there at all, which is where it's crispest.
    let mut best = ([0; 16], f32::MAX);
    for down in [0.0, 0.25, -0.25] {
        let lines: Vec<Vec<(f32, i32)>> = (0..64).map(|i| crossed(((i as f32 + 0.5) / 4.0 + down - foot) / ky + 1.0)).collect();
        for along in [0.0, -0.2, 0.2, -0.4, 0.4] {
            let made = of(&lines, along);
            if made.1 < best.1 {
                best = made;
            }
        }
    }
    Letter { rows: best.0, cells }
}

/// How a line of letters is printed.
#[derive(Clone, Copy)]
struct Print {
    /// Its top left corner, in pixels of the pop-out's.
    at: (i32, i32),
    /// How many pixels a dot of it is, across and down.
    big: (i32, i32),
    /// How many of its cells have been typed; and whether the cursor's after them.
    typed: f32,
    cursor: bool,
    /// What's behind the letters.
    ground: u8,
}

/// A box of one color, in the pop-out's pixels.
fn boxed(s: &mut Stage, [x, y, w, h]: [i32; 4], c: u8) {
    let (wide, tall, k) = (s.w as i32, s.h as i32, (s.h as i32 / 480).max(1));
    let (from, to) = ((x * k).clamp(0, wide) as usize, ((x + w) * k).clamp(0, wide) as usize);
    let px = s.pixels_mut().as_chunks_mut::<4>().0;
    for y in (y * k).clamp(0, tall)..((y + h) * k).clamp(0, tall) {
        if let Some(row) = px.get_mut(y as usize * wide as usize + from..y as usize * wide as usize + to.max(from)) {
            row.fill(PIXELS[usize::from(c & 15)]);
        }
    }
}

impl Letters {
    /// A line of letters, as far as it's been typed: `ink` says what each row of dots is in, 0 to 15.
    fn print(&mut self, s: &mut Stage, text: &str, how: Print, ink: impl Fn(usize, usize) -> u8) {
        let (x, y) = how.at;
        let (bw, bh) = how.big;
        let typed = how.typed.max(0.0) as usize;
        let mut cell = 0;
        for c in in_order(text).chars() {
            let l = self.get(c);
            if cell + l.cells > typed {
                break;
            }
            let left = x + cell as i32 * 8 * bw;
            if how.ground < HOLE {
                boxed(s, [left, y, l.cells as i32 * 8 * bw, 16 * bh], how.ground);
            }
            for (v, row) in l.rows.iter().enumerate() {
                let mut from = 0;
                // Dots that are side by side are one box.
                while from < l.cells * 8 {
                    let on = |i: usize| row & (0x8000 >> i) != 0;
                    let mut to = from;
                    while to < l.cells * 8 && on(to) {
                        to += 1;
                    }
                    if to > from {
                        boxed(s, [left + from as i32 * bw, y + v as i32 * bh, (to - from) as i32 * bw, bh], ink(cell, v));
                    }
                    from = to + 1;
                }
            }
            cell += l.cells;
        }
        if how.cursor {
            boxed(s, [x + cell as i32 * 8 * bw, y, 8 * bw, 16 * bh], WHITE);
        }
    }
}

// --- The video ------------------------------------------------------------------------------------------------------------------------------

/// What each color comes to in hers: sixteen dots of them, side by side, dark to light. There are sixteen levels of each light to a color, and
/// it's worked out the first time one's met.
struct Mixes {
    /// How far she'll go to get it: at 0 it's the one that's nearest.
    rough: f32,
    of: Vec<[u8; 16]>,
}

/// It hasn't been met.
const UNMET: u8 = 255;

/// One of the sixteen: as it looks, as light, which is what adds up, and how far off gray it is.
#[derive(Clone, Copy)]
struct Paint {
    looks: [f32; 3],
    light: [f32; 3],
    tint: [f32; 3],
}

const fn light(c: [f32; 3]) -> f32 {
    c[0] * 0.30 + c[1] * 0.59 + c[2] * 0.11
}

/// How far off gray a color is, and which way.
fn tint(c: [f32; 3]) -> [f32; 3] {
    let l = light(c);
    c.map(|v| v - l)
}

impl Mixes {
    fn new(rough: f32) -> Mixes {
        Mixes { rough, of: vec![[UNMET; 16]; 4096] }
    }

    /// Has it worked out for every one of `met`: four bits each of red, green and blue.
    fn meet(&mut self, met: &[u16]) {
        for n in met {
            if self.of.get(usize::from(*n)).is_some_and(|m| m[0] == UNMET) {
                self.of[usize::from(*n)] = mixed(*n, self.rough);
            }
        }
    }
}

fn mixed(n: u16, rough: f32) -> [u8; 16] {
    static PAINTS: OnceLock<[Paint; 16]> = OnceLock::new();
    let have = PAINTS.get_or_init(|| SIXTEEN.map(|c| c.map(|v| f32::from(v) / 255.0)).map(|c| Paint { looks: c, light: c.map(|v| v * v), tint: tint(c) }));
    let c = [n >> 8, n >> 4 & 15, n & 15].map(|v| f32::from(v) / 15.0);
    // Hers are strong colors: it's made stronger first, to come to more of them.
    let l = light(c);
    let looks = c.map(|v| ((l + (v - l) * 1.3 - 0.5) * 1.15 + 0.5).clamp(0.0, 1.0));
    let (want, own) = (looks.map(|v| v * v), tint(looks));
    let mut owed = [0.0f32; 3];
    let mut dots = [0u8; 16];
    for dot in &mut dots {
        let now: [f32; 3] = std::array::from_fn(|i| (want[i] + owed[i] * rough).clamp(0.0, 1.0).sqrt());
        let mut best = (f32::MAX, 0);
        for (i, p) in have.iter().enumerate() {
            let d: [f32; 3] = std::array::from_fn(|i| p.looks[i] - now[i]);
            // Dots of some other color than its own are specks, however well they add up.
            let speck: f32 = (0..3).map(|i| (p.tint[i] - own[i]).powi(2)).sum();
            let far = light(d).powi(2) + light(d.map(|v| v * v)) * 0.75 + speck * 0.25;
            if far < best.0 {
                best = (far, i);
            }
        }
        (0..3).for_each(|i| owed[i] += want[i] - have[best.1].light[i]);
        *dot = best.1 as u8;
    }
    dots.sort_by(|a, b| light(have[usize::from(*a)].looks).total_cmp(&light(have[usize::from(*b)].looks)));
    dots
}

/// How a picture's put in the sixteen: in squares of `each` pixels, whose shades are dots of `dot`. `spared` of the sixteen dots are left as they
/// were. The numbers show the colors `turn` places on, round the wheel.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Squares {
    each: usize,
    dot: usize,
    spared: u8,
    turn: usize,
    /// How much lighter it's made first, in eighths: 8 is as it is.
    light: u32,
}

/// Rows of a picture `w` pixels wide in the sixteen, of which the first is its row `from`, where one of its squares begins.
fn painted(px: &mut [[u8; 4]], w: usize, from: usize, mixes: &mut Mixes, how: Squares) {
    // The six colors, in the order they're in round the wheel; and there's a bright one of each.
    const WHEEL: [u8; 6] = [RED, BROWN, GREEN, TEAL, NAVY, PLUM];
    let shows: [[u8; 4]; 16] = std::array::from_fn(|n| {
        let on = WHEEL.iter().position(|c| usize::from(*c) == n & 7).map_or(n & 7, |i| usize::from(WHEEL[(i + how.turn) % 6]));
        PIXELS[on | n & 8]
    });
    let (w, spared, dot) = (w.max(1), how.spared, how.dot.max(1));
    let (h, each) = (px.len() / w, how.each.max(dot));
    let mut found = vec![0u16; w.div_ceil(each)];
    let mut sums = vec![[0u32; 4]; found.len()];
    let mut line = vec![[0u8; 4]; w];
    // A square's color is the mean of a few places in it, or a crowd's only noise: as many as sixteen of them, and two for the smallest.
    let step = if each >= 8 { each / 4 } else { (each / 2).max(1) };
    let bits = |v: [u32; 3]| { let n = |v: u32| ((v * how.light / 8 + 8) >> 4).min(15) as u16; n(v[2]) << 8 | n(v[1]) << 4 | n(v[0]) };
    for top in (0..h).step_by(each) {
        let Some(block) = px.get_mut(top * w..(top + each).min(h) * w) else { break };
        if each == 2 && block.len() == w * 2 {
            let (one, two) = block.split_at(w);
            for (f, (p, q)) in found.iter_mut().zip(one.chunks(2).zip(two.chunks(2))) {
                let (p, q) = (p[0], q[q.len() - 1]);
                *f = bits(std::array::from_fn(|i| (u32::from(p[i]) + u32::from(q[i])) / 2));
            }
        } else {
            sums.fill([0; 4]);
            for y in (step / 2..each).step_by(step) {
                let Some(row) = block.get(y * w..(y + 1) * w) else { break };
                for (sum, some) in sums.iter_mut().zip(row.chunks(each)) {
                    for p in some.iter().skip(step / 2).step_by(step) {
                        (0..3).for_each(|i| sum[i] += u32::from(p[i]));
                        sum[3] += 1;
                    }
                }
            }
            for (f, sum) in found.iter_mut().zip(&sums) {
                *f = bits(std::array::from_fn(|i| sum[i] / sum[3].max(1)));
            }
        }
        mixes.meet(&found);
        // Its rows of dots, each of them as many rows of pixels.
        for (y, rows) in block.chunks_mut(dot * w).enumerate() {
            let dots = &DOTS[((from + top) / dot + y) & 3];
            for (i, (square, f)) in line.chunks_mut(each).zip(&found).enumerate() {
                let Some(of) = mixes.of.get(usize::from(*f)) else { continue };
                if each == dot {
                    square.fill(shows[usize::from(of[usize::from(dots[i & 3])] & 15)]);
                    continue;
                }
                for (j, few) in square.chunks_mut(dot).enumerate() {
                    few.fill(shows[usize::from(of[usize::from(dots[(i * (each / dot) + j) & 3])] & 15)]);
                }
            }
            for row in rows.chunks_mut(w) {
                if spared == 0 {
                    row.copy_from_slice(&line[..row.len()]);
                    continue;
                }
                for (x, (p, c)) in row.iter_mut().zip(&line).enumerate() {
                    if dots[(x / dot) & 3] >= spared {
                        *p = *c;
                    }
                }
            }
        }
    }
}

/// How much lighter a video's made before it's painted: hers has nothing between black and her darkest colors, and a video of a night would be all
/// black in it.
fn lift(px: &[[u8; 4]]) -> f32 {
    let (sum, n) = px.iter().step_by(px.len() / 1201 + 1).fold((0, 0), |(sum, n), p| (sum + u32::from(p[0]) * 29 + u32::from(p[1]) * 150 + u32::from(p[2]) * 77, n + 256));
    (84.0 * n as f32 / sum.max(1) as f32).clamp(1.0, 2.6)
}

/// The picture in squares, each the mean of what it's over: what comes out of dots again, to be painted afresh.
fn squared(s: &mut Stage, each: usize) {
    let (w, h, each) = (s.w, s.h, each.max(1));
    let px = s.pixels_mut().as_chunks_mut::<4>().0;
    for y in (0..h).step_by(each) {
        for x in (0..w).step_by(each) {
            let (rows, across) = (y..(y + each).min(h), x..(x + each).min(w));
            let mut sum = [0u32; 3];
            for row in rows.clone() {
                for p in px.get(row * w + across.start..row * w + across.end).into_iter().flatten() {
                    (0..3).for_each(|i| sum[i] += u32::from(p[i]));
                }
            }
            let of = (rows.len() * across.len()).max(1) as u32;
            let mean = [(sum[0] / of) as u8, (sum[1] / of) as u8, (sum[2] / of) as u8, 255];
            for row in rows {
                if let Some(to) = px.get_mut(row * w + across.start..row * w + across.end) {
                    to.fill(mean);
                }
            }
        }
    }
}

/// What of a video's hers: which of the screen's cells, in the order they're read in; in what squares, and how far round the wheel their colors
/// are; and which cell her cursor's in.
struct Hers {
    cells: Range<usize>,
    each: usize,
    turn: usize,
    cursor: Option<usize>,
}

/// Rows of a video as she's painted them: which picture of hers it was, how, and which rows.
#[derive(Default)]
struct Kept {
    of: Option<(i64, Squares)>,
    rows: Range<usize>,
    px: Vec<[u8; 4]>,
    /// How much lighter she makes it (`lift`), which follows the video slowly.
    light: f32,
}

/// The screen's cells for a video, in pixels: twice as wide and as tall as a letter's, for the cursor to be followed.
fn cell(s: &Stage) -> (usize, usize) {
    (s.w.div_ceil(40).max(1), s.h.div_ceil(15).max(1))
}

/// How long she takes over a thing, in beats: a bar, or as much of one as goes in two and a half seconds.
fn bar(beat: f32) -> f32 {
    (2.5 / beat).floor().clamp(1.0, 4.0)
}

/// The beat a picture goes by, in seconds.
fn beat(air: &Air) -> f32 {
    if (0.2..2.0).contains(&air.beat) { air.beat } else { 0.5 }
}

impl Krand {
    /// What she has of a video, on a screen of so many cells: nothing, most of the time.
    ///
    /// As it begins she gets it down roughly, in big squares, and again in smaller ones, half a bar of each; and then her cursor goes over it from
    /// the top, and behind that it's itself. At its song's end it goes back the way it came. In between, a band of it comes down through the
    /// picture in every fourth bar, a step on each beat, with the cursor before it; and in every sixteenth, if there's something going on, a
    /// bigger one, whose numbers show another color at every step.
    fn hers(&mut self, (across, down): (usize, usize), small: bool, air: &Air) -> Option<Hers> {
        let (now, beat, far) = (air.cue.t, beat(air), air.cue.far.clamp(0.0, 1.0));
        let (all, bar) = (across * down, bar(beat));
        let squares = if small { [4, 2, 2] } else { [16, 8, 4] };
        // Never a whole number of lines to one of the screen's pictures, or the cursor'd come straight down a few columns.
        let over = |k: f32| ((k * 1.03) * all as f32) as usize;
        if let Some(left) = self.left(small, air) {
            let bars = left / (bar * beat);
            let taken = over(3.0 - bars);
            return match bars {
                3.0.. => None,
                2.0.. => Some(Hers { cells: 0..taken.min(all), each: squares[2], turn: 0, cursor: Some(taken) }),
                1.0.. => Some(Hers { cells: 0..all, each: squares[1], turn: 0, cursor: None }),
                _ => Some(Hers { cells: 0..all, each: squares[0], turn: 0, cursor: None }),
            };
        }
        let since = (now - self.began) as f32 / beat;
        if since < bar {
            return Some(Hers { cells: 0..all, each: squares[usize::from(since >= (bar / 2.0).ceil())], turn: 0, cursor: None });
        }
        if since < bar * 2.0 {
            let given = over(since / bar - 1.0);
            return Some(Hers { cells: given.min(all)..all, each: squares[2], turn: 0, cursor: Some(given) });
        }
        // The fourth bar of every four, and a beat more for the band to be gone by.
        let beats = air.cue.beat.wrapping_add(4);
        let (step, which) = (beats % 16, beats / 16);
        if step > 4 || since - (step as f32 + far) < bar * 2.0 {
            return None;
        }
        if self.band.0 != which {
            let big = which.is_multiple_of(4) && air.heat > 0.4;
            self.band = (which, if big { down / 3 } else { (down / 6).max(1) }, big);
        }
        let (_, tall, big) = self.band;
        // It's in five steps from above the picture to below it, each of them half a beat long; and then it waits.
        let at = |step: u32| ((down + tall) * step as usize).div_ceil(5) * across;
        let head = at(step) + ((at(step + 1) - at(step)) as f32 * (far * 2.0).min(1.0)) as usize;
        let cells = head.saturating_sub(tall * across).min(all)..head.min(all);
        let waits = far >= 0.5 && ((far - 0.5) * beat / FRAME / 4.0) as u32 % 2 == 1;
        // A big one's always in big squares, and the rest as often in smaller ones, for more of what's under it to be made out.
        let each = squares[usize::from(!big && air.chance(920 + which) < 0.5)];
        Some(Hers { cells, each, turn: if big { step as usize + 1 } else { 0 }, cursor: (!waits).then_some(head) })
    }

    /// How long the song has left, in seconds, once its last lines are on. A set isn't asked for those, and goes by the song.
    fn left(&self, small: bool, air: &Air) -> Option<f32> {
        let song = air.song.map(|(into, long)| (long - into, long));
        if small {
            // (A player may say it's further along than it's long.)
            return song.filter(|(left, long)| (-6.0..10.0).contains(left) && *long > 60.0).map(|(left, _)| left);
        }
        let (at, left, over) = self.ending?;
        let gone = air.cue.t - at;
        // They're through before it is; or there are none, and it's been put somewhere else.
        let through = left < 0.2 && gone < 6.0 && song.is_none_or(|(left, _)| left < 12.0);
        ((0.0..0.2).contains(&gone) || through).then_some((over - air.cue.t) as f32)
    }
}

// --- What goes over a video -------------------------------------------------------------------------------------------------------------------

/// Bars of color, one over another: lit ones only, as a letter has to be read through them.
const COPPER: [u8; 18] = [SALMON, SALMON, YELLOW, YELLOW, WHITE, YELLOW, LIME, LIME, SKY, SKY, WHITE, SKY, BLUE, BLUE, PINK, PINK, WHITE, PINK];

/// One of a song's lines: how it's printed, and in what.
struct Said {
    text: String,
    at: (i32, i32),
    big: (i32, i32),
    /// Letters a frame, as it's typed.
    quick: f32,
    ink: Ink,
}

#[derive(Clone, Copy, PartialEq)]
enum Ink {
    One(u8),
    /// From the top of a letter to its foot, with a bar that goes down through it on the beat.
    Three([u8; 3]),
    /// Bars of every color, on their way down the screen.
    Copper,
}

impl Letters {
    /// Lines of letters as they're typed, one after the other, `t` seconds in; and deleted from the last one's end, three a frame, to be gone by
    /// the time there's nothing left.
    fn typed(&mut self, s: &mut Stage, lines: &[Said], t: f32, left: f32, air: &Air) {
        let long: Vec<f32> = lines.iter().map(|l| long(&l.text) as f32).collect();
        let most: f32 = long.iter().sum();
        let mut kept = most.min((left / FRAME * 3.0).max(0.0));
        let mut frames = (t / FRAME).max(0.0);
        let beats = (air.cue.far * air.beat / FRAME) as i32;
        let clock = (air.cue.t * 30.0) as i64;
        let going = kept < most;
        for (i, (l, long)) in lines.iter().zip(&long).enumerate() {
            let typed = (frames * l.quick).min(*long).min(kept);
            let done = frames * l.quick >= *long;
            let last = i + 1 == lines.len();
            // The cursor's where the next letter goes; and once there's no more to say, it blinks there.
            let here = if going { kept <= *long && (kept > 0.0 || i == 0) } else { !done || last };
            let blinks = !going && done && (clock / 8) % 2 == 1;
            let how = Print { at: l.at, big: l.big, typed, cursor: here && !blinks && left > 0.0, ground: BLACK };
            let y = l.at.1;
            self.print(s, &l.text, how, |_, v| match l.ink {
                Ink::One(c) => c,
                Ink::Three([top, middle, foot]) => match v as i32 {
                    v if beats < 9 && (v - beats * 2 == 0 || v - beats * 2 == 1) => YELLOW,
                    ..6 => top,
                    6..10 => middle,
                    _ => foot,
                },
                Ink::Copper => COPPER[(i64::from(y / l.big.1 + v as i32) - clock / 2).rem_euclid(COPPER.len() as i64) as usize],
            });
            if going {
                kept -= long.min(kept);
                if kept <= 0.0 {
                    return;
                }
            }
            if !done {
                return;
            }
            frames -= long / l.quick;
        }
    }
}

/// The colors a song's title is in, top to foot, and who it's by.
const TITLES: [([u8; 3], u8); 4] = [([WHITE, SKY, TEAL], YELLOW), ([WHITE, YELLOW, SALMON], SKY), ([WHITE, PINK, PLUM], YELLOW), ([WHITE, LIME, GREEN], YELLOW)];

/// Her initials.
const SIGNED: &str = "OK";

/// Where the channel's mark is, by its corner: it's 88 pixels by 54, and its shadow's 4 more.
const MARK: (i32, i32) = (480, FOOT - 58);

/// Where a fact goes that's so wide: low on the left, or as near there as it isn't over a face, nor the channel's mark. The box and its shadow are
/// where any television shows them.
fn clear_of(heads: &[((f32, f32), f32)], wide: i32) -> (i32, i32) {
    let home = (32, 288);
    let mut best = (f32::MAX, home);
    for y in (32..=304).step_by(16) {
        for x in (32..=(592 - wide).max(32)).step_by(16) {
            let over: f32 = heads.iter().map(|((u, v), r)| {
                let r = r * 0.6;
                let of = |a: f32, b: f32, from: i32, long: i32| (b.min((from + long) as f32) - a.max(from as f32)).max(0.0);
                of(u - r, u + r, x, wide + 16) * of(v - r, v + r, y, BOX + 16)
            }).sum();
            let over = over + if x + wide + 32 > MARK.0 && y + BOX + 32 > MARK.1 { 9999.0 } else { 0.0 };
            let cost = over + ((x - home.0) as f32).hypot((y - home.1) as f32) * 0.05;
            if cost < best.0 {
                best = (cost, (x, y));
            }
        }
    }
    best.1
}

/// Her box for a fact: how tall it is, and how much of it there is, in sixteenths, on each frame that it opens.
const BOX: i32 = 128;
const OPENS_BY: [i32; 4] = [3, 7, 11, 16];

/// A box's shadow: what's under it, in black and gray.
fn shaded(s: &mut Stage, [x, y, w, h]: [i32; 4]) {
    let (wide, k) = (s.w, (s.h / 480).max(1) as i32);
    let (from, to) = (((x * k).max(0) as usize).min(wide), (((x + w) * k).max(0) as usize).min(wide));
    let rows = ((y * k).max(0) as usize).min(s.h)..(((y + h) * k).max(0) as usize).min(s.h);
    let px = s.pixels_mut().as_chunks_mut::<4>().0;
    for y in rows {
        for x in from..to {
            if let Some(p) = px.get_mut(y * wide + x) {
                let light = (u32::from(p[0]) * 29 + u32::from(p[1]) * 150 + u32::from(p[2]) * 77) >> 8;
                *p = PIXELS[usize::from(if light > 105 { GRAY } else { BLACK })];
            }
        }
    }
}

/// A song that's paused: since when, the picture it stopped on, as it came, and that as she's painted it so far: in what squares, and in what
/// before those.
struct Pause {
    began: f64,
    held: Vec<u8>,
    now: (usize, Vec<u8>),
    was: Vec<u8>,
    /// How many pictures of a video there have been since it was last asked for: more than its own, and the song's gone on.
    since: u32,
}

/// The seconds into a pause she begins again at, in squares of so many pixels.
const AGAIN: [(f32, usize); 3] = [(0.0, 8), (4.0, 4), (12.0, 2)];
/// And when she calls it done.
const SIGNS: f32 = 60.0;

// --- The house ------------------------------------------------------------------------------------------------------------------------------

/// An ident that's on.
enum Sheet {
    Twelve(Twelve),
    Town(Town),
    Half(Half),
    Sign(Sign),
}

pub(in super::super) struct Krand {
    letters: Letters,
    /// What the video's colors come to in hers; and on a set, which has no room for dots between two colors: a pixel's a whole square there.
    mixes: Mixes,
    rough: Mixes,
    /// When a video was last asked for, and how much it wanted leaving alone (`Air::bare`); and the beat it began on, to have been seen: one that's
    /// been out of sight for longer than a moment begins again.
    seen: (f64, f32),
    began: f64,
    /// When the song was last stopped.
    stopped: f64,
    /// The last time there was one, how many rows of the screen a band of hers is; and whether it's one for changing the numbers in.
    band: (u32, usize, bool),
    /// What she's painted of a video, which is shown for more than one of the screen's pictures.
    kept: Kept,
    /// The song's last lines are on: when that was so, how long they'd left, and when the song's over.
    ending: Option<(f64, f32, f64)>,
    /// Where a fact is, and when it was last asked for.
    fact: Option<(f64, (i32, i32))>,
    pause: Option<Pause>,
    /// The ident that's on: which, which play of the song's it's for, and how far in it was when last asked for.
    on: Option<(usize, u32, f32, Sheet)>,
    /// When the name was last up as big as it goes, at an ident's end: it isn't in the corner as well.
    named: f64,
}

pub(in super::super) fn new() -> Krand {
    Krand { letters: Letters::default(), mixes: Mixes::new(0.7), rough: Mixes::new(0.2), seen: (f64::MIN, 0.0), began: f64::MIN, stopped: f64::MIN, band: (u32::MAX, 0, false), kept: Kept::default(), ending: None, fact: None, pause: None, on: None, named: f64::MIN }
}

const TWELVE_IS: Span = Span { before: 1.5, after: 2.4, covers: (-1.0, 1.1) };
const TOWN: Span = Span { before: 1.1, after: 1.9, covers: (-0.6, 0.6) };
const SIGN: Span = Span { before: 1.6, after: 2.4, covers: (-1.07, 1.05) };
const HALF: Span = Span { before: 1.6, after: 2.2, covers: (-0.1, 2.0) };

impl House for Krand {
    fn ident(&self, n: usize) -> Span {
        match n {
            0 => TWELVE_IS,
            1 => TOWN,
            2 => HALF,
            _ => SIGN,
        }
    }

    fn lay(&mut self, s: &mut Stage, n: usize, t: f32, air: &Air) {
        let is = self.ident(n);
        if !(-is.before - 0.05..is.after).contains(&t) {
            self.on = None;
            return;
        }
        if self.on.as_ref().is_none_or(|(which, seed, was, _)| *which != n || *seed != air.seed || t < was - 0.5) {
            let made = match n {
                0 => Sheet::Twelve(Twelve::new(s, air)),
                1 => Sheet::Town(Town::new(s, air)),
                2 => Sheet::Half(Half::new(s, air)),
                _ => Sheet::Sign(Sign::new(s, air)),
            };
            self.on = Some((n, air.seed, t, made));
        }
        let Some((_, _, was, sheet)) = &mut self.on else { return };
        *was = t;
        if t >= 0.0 {
            self.named = air.cue.t;
        }
        let f = (t + is.before) / FRAME;
        match sheet {
            Sheet::Twelve(twelve) => twelve.lay(s, f),
            Sheet::Town(town) => town.lay(s, f, air),
            Sheet::Half(half) => half.lay(s, f, air),
            Sheet::Sign(sign) => {
                // Not on the first picture, which has the rest of it to paint: it's a while before the cursor's down there.
                if !sign.worded && f >= 0.5 {
                    sign.words(&mut self.letters);
                }
                sign.lay(s, f);
            }
        }
        // Signed, in the corner, once there's no more to do to it; and that goes when the 1 does.
        let (from, to) = [(EVERYBODY, 112.0), (69.0, 84.0), (ALONE + 6.0, OPENS), (IN + 18.0, LAST)][n.min(3)];
        if !s.small() && (from..to).contains(&f) {
            let how = Print { at: (RIGHT - 16, FOOT - 16), big: (1, 1), typed: (f - from) / 2.0, cursor: false, ground: BLACK };
            self.letters.print(s, SIGNED, how, |_, _| WHITE);
        }
    }

    /// The video's itself, but for what she has of it (`hers`): that's in the sixteen.
    fn treat(&mut self, s: &mut Stage, air: &Air) {
        let now = air.cue.t;
        let fell = now - f64::from(air.cue.far.clamp(0.0, 1.0) * beat(air));
        if (now - self.stopped).abs() < 0.1 {
            // She has all of a song that's stopped; and when it goes on, she gives it back.
            self.began = fell - f64::from(bar(beat(air)) * beat(air));
        } else if !(0.0..0.6).contains(&(now - self.seen.0)) && self.seen.1.min(air.bare) < 0.5 {
            self.began = fell;
        }
        self.seen = (now, air.bare);
        if let Some(p) = &mut self.pause {
            p.since += 1;
            if p.since > 2 {
                self.pause = None;
            } else {
                if p.held.is_empty() {
                    p.held.extend_from_slice(s.pixels());
                }
                if p.now.0 > 0 && p.now.1.len() == s.pixels().len() {
                    return s.pixels_mut().copy_from_slice(&p.now.1);
                }
            }
        }
        let spared = (air.bare.clamp(0.0, 1.0) * 16.0 + 0.5) as u8;
        if spared >= 16 {
            return;
        }
        let (w, h, small, (wide, tall)) = (s.w, s.h, s.small(), cell(s));
        let across = w.div_ceil(wide);
        let Some(hers) = self.hers((across, h.div_ceil(tall)), small, air) else { return };
        let k = (h / if small { 48 } else { 480 }).max(1);
        let how = Squares { each: hers.each * k, dot: if small { k } else { 2 * k }, spared, turn: hers.turn, light: 8 };
        let px = s.pixels_mut().as_chunks_mut::<4>().0;
        let rows = hers.cells.start / across * tall / how.each * how.each..(hers.cells.end.div_ceil(across) * tall).next_multiple_of(how.each).min(h);
        // The fewer squares there are of it, the fewer pictures of it a second.
        let of = Some(((now * if hers.each > 4 { 15.0 } else { 30.0 }) as i64, how));
        let kept = &mut self.kept;
        if !hers.cells.is_empty() && (kept.of != of || rows.start < kept.rows.start || rows.end > kept.rows.end || kept.px.len() != kept.rows.len() * w) {
            let light = lift(px);
            kept.light = if kept.of.zip(of).is_some_and(|(a, b)| (0..8).contains(&(b.0 - a.0))) { kept.light + (light - kept.light) * 0.4 } else { light };
            kept.px.clear();
            kept.px.extend_from_slice(px.get(rows.start * w..rows.end * w).unwrap_or_default());
            painted(&mut kept.px, w, rows.start, if small { &mut self.rough } else { &mut self.mixes }, Squares { light: (kept.light * 8.0) as u32, ..how });
            (kept.of, kept.rows) = (of, rows.clone());
        }
        for y in rows {
            let at = |cell: usize| (cell.saturating_sub(y / tall * across).min(across) * wide).min(w);
            let (from, to) = (at(hers.cells.start), at(hers.cells.end));
            if from < to && let (Some(to), Some(with)) = (px.get_mut(y * w + from..y * w + to), kept.px.get((y - kept.rows.start) * w + from..(y - kept.rows.start) * w + to)) {
                to.copy_from_slice(with);
            }
        }
        if let Some(at) = hers.cursor.filter(|_| spared == 0) {
            let (x, y) = (at % across * wide, at / across * tall);
            for y in y..(y + tall).min(h) {
                px.get_mut(y * w + x..y * w + (x + wide).min(w)).unwrap_or_default().fill(PIXELS[usize::from(WHITE)]);
            }
        }
    }

    fn credits(&mut self, s: &mut Stage, lines: &Lines, t: f32, left: f32, air: &Air) {
        if s.small() {
            return;
        }
        let (title, by) = TITLES[(air.chance(900) * 4.0) as usize % 4];
        let mut said: Vec<Said> = Vec::new();
        if lines.closing {
            // The song goes on for a moment after them, unless there's something else to come.
            let after = air.song.map_or(0.0, |(into, long)| long - into - left);
            self.ending = Some((air.cue.t, left, air.cue.t + f64::from(left + if (0.0..4.0).contains(&after) { after } else { 0.0 })));
            // As big as they'll go, down the middle, and signed.
            let mut y = 72;
            let mut set = |text: &str, sizes: &[((i32, i32), usize)], ink: Ink, quick: f32, after: i32| {
                if text.trim().is_empty() {
                    return;
                }
                let (big, rows) = sized(text, sizes, RIGHT - LEFT);
                for r in rows {
                    let x = (640 - long(&r) as i32 * 8 * big.0) / 2 / 8 * 8;
                    said.push(Said { text: r, at: (x, y), big, quick, ink });
                    y += 16 * big.1;
                }
                y += after;
            };
            set(lines.title, &[((8, 8), 1), ((6, 6), 1), ((4, 4), 2), ((2, 4), 2), ((2, 2), 3)], Ink::Copper, 1.0, 24);
            set(lines.artist, &[((2, 2), 1), ((1, 2), 2)], Ink::One(by), 1.0, 24);
            set(lines.source, &[((1, 2), 2)], Ink::One(WHITE), 2.0, 8);
            set(lines.by, &[((1, 2), 1)], Ink::One(SILVER), 2.0, 0);
            said.push(Said { text: SIGNED.into(), at: (RIGHT - 32, FOOT - 32), big: (2, 2), quick: 0.25, ink: Ink::One(SALMON) });
        } else {
            // From the foot of the picture up, each in the biggest letters it goes in. The lowest two have the channel's mark to their right.
            let mut y = FOOT;
            let mut set = |text: &str, sizes: &[((i32, i32), usize)], wide: i32, ink: Ink, quick: f32, over: i32| {
                if text.trim().is_empty() {
                    return;
                }
                let (big, rows) = sized(text, sizes, wide);
                y -= rows.len() as i32 * 16 * big.1;
                for (i, r) in rows.into_iter().enumerate() {
                    said.push(Said { text: r, at: (LEFT, y + i as i32 * 16 * big.1), big, quick, ink });
                }
                y -= over;
            };
            set(lines.source, &[((1, 2), 1)], 400, Ink::One(SILVER), 2.0, 0);
            set(lines.artist, &[((2, 2), 1), ((1, 2), 1)], 400, Ink::One(by), 1.0, 8);
            set(lines.title, &[((5, 5), 1), ((4, 4), 1), ((3, 3), 1), ((2, 3), 1), ((2, 2), 2), ((1, 2), 2)], 472, Ink::Three(title), 1.0, 0);
            // They're typed from the top.
            said.sort_by_key(|l| l.at.1);
        }
        self.letters.typed(s, &said, t, left, air);
    }

    fn fact(&mut self, s: &mut Stage, text: &str, t: f32, left: f32, air: &Air) {
        if s.small() {
            return;
        }
        let now = air.cue.t;
        let lines = {
            let three = balanced(text, 36, 4);
            if three.len() <= 3 { (2, three) } else { (1, wrapped(text, 36, 6)) }
        };
        let long: Vec<usize> = lines.1.iter().map(|l| long(l)).collect();
        let wide = ((84 + long.iter().max().copied().unwrap_or(0) as i32 * 8 + 24 + 15) / 16 * 16).clamp(160, 400);
        let at = match self.fact {
            Some((last, at)) if (0.0..0.5).contains(&(now - last)) && t > 0.02 => at,
            _ => clear_of(air.heads, wide),
        };
        self.fact = Some((now, at));
        let size = ((t / FRAME) as usize).min((left / FRAME).max(0.0) as usize).min(3);
        let (w, h) = (wide * OPENS_BY[size] / 16 / 8 * 8, BOX * OPENS_BY[size] / 16 / 8 * 8);
        let (x, y) = (at.0 + (wide - w) / 16 * 8, at.1 + (BOX - h) / 16 * 8);
        shaded(s, [x + 16, y + h, w, 16]);
        shaded(s, [x + w, y + 16, 16, h - 16]);
        boxed(s, [x, y, w, h], NAVY);
        for i in [4, 8] {
            boxed(s, [x + i, y + i, w - 2 * i, 2], SKY);
            boxed(s, [x + i, y + h - i - 2, w - 2 * i, 2], SKY);
            boxed(s, [x + i, y + i, 2, h - 2 * i], SKY);
            boxed(s, [x + w - i - 2, y + i, 2, h - 2 * i], SKY);
        }
        if size < 3 {
            return;
        }
        // Her window, which is where it's from.
        let typed = (t - 4.0 * FRAME) / FRAME * 1.5;
        let busy = typed < long.iter().sum::<usize>() as f32;
        let (at, name) = ((x + 18, y + 18), name(false));
        for [u, v, w, h] in &name.eye {
            boxed(s, [at.0 + (u - name.drop[0]) * 4, at.1 + (v - name.drop[1]) * 4, w * 4, h * 4], YELLOW);
        }
        desk(s, at, i32::MAX, if busy && (now * 9.0) as i64 % 3 == 0 { WHITE } else { SKY });
        let mut typed = typed;
        for (i, (l, long)) in lines.1.iter().zip(&long).enumerate() {
            let long = *long as f32;
            let last = i + 1 == lines.1.len();
            let here = typed < long || last;
            let figures: Vec<bool> = in_order(l).chars().flat_map(|c| std::iter::repeat_n(c.is_numeric(), cells(c))).collect();
            let top = y + 16 + (96 - lines.1.len() as i32 * 16 * lines.0) / 2;
            let how = Print { at: (x + 88, top + i as i32 * 16 * lines.0), big: (1, lines.0), typed: typed.min(long), cursor: here && (busy || (now * 30.0 / 8.0) as i64 % 2 == 0), ground: HOLE };
            self.letters.print(s, l, how, |cell, _| if figures.get(cell).copied().unwrap_or(false) { YELLOW } else { WHITE });
            typed -= long;
            if typed < 0.0 {
                break;
            }
        }
    }

    /// The name, in the least squares she has: filled up to how loud it is, in the bar's own color.
    fn bug(&mut self, s: &mut Stage, much: f32, air: &Air) {
        if s.small() || (air.cue.t - self.named).abs() < 0.1 {
            return;
        }
        let name = name(true);
        let (x, y) = MARK;
        let rows = (much.clamp(0.0, 1.0) * name.size.1 as f32 + 0.5) as i32;
        // The bright ones: a dark one's lost on a dark video. And its top's always white.
        let color = BRIGHT[1 + (air.cue.beat / 4 * 2 + (air.chance(910) * 5.0) as u32) as usize % 5];
        let full = name.size.1 - (air.cue.loud.clamp(0.0, 1.0) * name.size.1 as f32 * 0.8) as i32;
        for (off, shadow) in [(4, true), (0, false)] {
            for [u, v, w, h] in name.p.iter().chain(&name.h).chain(&name.one) {
                for v in *v..(v + h).min(rows) {
                    let c = if shadow { BLACK } else if v >= full { color } else { WHITE };
                    boxed(s, [x + u * 2 + off, y + v * 2 + off, w * 2, 2], c);
                }
            }
        }
        for [u, v, w, h] in name.eye.iter().filter(|e| e[1] < rows) {
            boxed(s, [x + u * 2, y + v * 2, w * 2, h * 2], BLACK);
        }
    }

    /// The song's stopped, so for once the picture keeps still, and she can get it down properly: in big squares first, and then smaller.
    fn paused(&mut self, s: &mut Stage, text: &str, air: &Air) {
        let now = air.cue.t;
        self.stopped = now;
        if s.small() {
            let k = (s.h / 48).max(1);
            squared(s, 4 * k);
            let (w, px) = (s.w, s.pixels_mut().as_chunks_mut::<4>().0);
            let light = (lift(px) * 8.0) as u32;
            return painted(px, w, 0, &mut self.rough, Squares { each: 4 * k, dot: k, spared: 0, turn: 0, light });
        }
        if self.pause.as_ref().is_none_or(|p| now < p.began || p.was.len() != s.pixels().len()) {
            // The picture as it came is the next one's to have: some of it may be hers already, by now.
            self.pause = Some(Pause { began: now, held: Vec::new(), was: s.pixels().to_vec(), now: (0, s.pixels().to_vec()), since: 0 });
        }
        let Some(p) = &mut self.pause else { return };
        if p.since == 0 && p.held.is_empty() && now > p.began {
            // Nor was there a next one: then it's as she has it.
            p.held.clone_from(&p.was);
        }
        p.since = 0;
        let t = (now - p.began) as f32;
        let k = (s.h / 480).max(1);
        let (from, each) = AGAIN.iter().rev().find(|(at, _)| t >= *at).copied().unwrap_or(AGAIN[0]);
        if p.now.0 != each && p.held.len() == p.was.len() {
            p.was.clone_from(&p.now.1);
            s.pixels_mut().copy_from_slice(&p.held);
            let (w, px) = (s.w, s.pixels_mut().as_chunks_mut::<4>().0);
            let light = (lift(px) * 8.0) as u32;
            painted(px, w, 0, &mut self.mixes, Squares { each: each * k, dot: 2 * k, spared: 0, turn: 0, light });
            p.now = (each, s.pixels().to_vec());
        }
        // A cursor's height at a time, down to where she's got to.
        let reach = painting((t - from) / FRAME, 0.0, 15.0);
        let (row, along) = (reach.lines as usize, (reach.lines.fract() * 80.0) as usize * 8 * k);
        let line = 16 * k * s.w * 4;
        for (i, ((to, new), old)) in s.pixels_mut().chunks_mut(line).zip(p.now.1.chunks(line)).zip(p.was.chunks(line)).enumerate() {
            to.copy_from_slice(if i < row { new } else { old });
            if i == row {
                for (to, new) in to.chunks_mut(line / (16 * k)).zip(new.chunks(line / (16 * k))) {
                    let n = (along * 4).min(to.len());
                    to[..n].copy_from_slice(&new[..n]);
                }
            }
        }
        if reach.seen {
            boxed(s, [(along / k) as i32, row as i32 * 16, 8, 16], WHITE);
        }
        let long = long(text) as f32;
        let typed = (t / FRAME * 0.5).min(long);
        let big = if long * 32.0 <= 480.0 { 4 } else { 2 };
        let how = Print { at: (LEFT, TOP), big: (big, big), typed, cursor: typed < long || (now * 30.0 / 15.0) as i64 % 2 == 0, ground: BLACK };
        self.letters.print(s, text, how, |_, _| WHITE);
        if t >= SIGNS {
            let how = Print { at: (RIGHT - 32, FOOT - 32), big: (2, 2), typed: ((t - SIGNS) / FRAME * 0.25).min(2.0), cursor: false, ground: BLACK };
            self.letters.print(s, SIGNED, how, |_, _| SALMON);
        }
    }

    fn mark(&self) -> Mark {
        Mark { ink: SIXTEEN[usize::from(YELLOW)], paper: SIXTEEN[usize::from(NAVY)], cast: &CELLS }
    }
}
