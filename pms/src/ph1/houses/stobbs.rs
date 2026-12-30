//! Stobbs Multimedia: everything a home computer's buttons do, all of it used, and none of it as a joke.
//!
//! Its rules:
//! - Everything's on a white page with a picture put on it, too wide. Every so often he drags a side of it to where it's better.
//! - The name's in word art: a fill from left to right, a blue line, a white one, and a gray shadow lying back from its feet.
//! - Nothing moves unless the pointer's moved it, and it moves in jerks, as things dragged do. The pointer gets there nine units off, sees that, and
//!   puts it right. A box and handles stay on until it clicks somewhere else.
//! - The song's the red line under a word that's spelled wrong: the bass at its left and the cymbals at its right. It's under everything.
//! - Words are in Times, for that was what it was on.
//! - Nothing's soft, nothing fades, and what he does once he does everywhere.

use std::f32::consts::{PI, TAU};
use std::rc::Rc;

use super::super::house::{Air, House, Lines, Mark, Span};
use super::super::look::{DROP, WIDE, cast_for, fitted, logo, wrapped};
use crate::feed::fonts::{Cast, Cut, NORMAL};
use crate::feed::motion::ease::{chance, lerp, smooth, span};
use crate::feed::motion::ink::Path;
use crate::feed::motion::letters::{Set, Word, word};
use crate::feed::motion::sheet::Sheet;
use crate::feed::motion::{How, Paint, Stage, Stops, along};
use crate::feed::pic::{Rgb, mix};
use crate::feed::shape::{Map, P};
use crate::lang::ph1 as t;

const PAGE: Rgb = [255, 255, 255];
const INK: Rgb = [0, 0, 0];
const RED: Rgb = [255, 0, 0];
const BLUE: Rgb = [0, 0, 255];
const SHADE: Rgb = [160, 160, 160];
const LEMON: Rgb = [255, 230, 0];
/// What the computer's own things are, and the dark side of them.
const FACE: Rgb = [192, 192, 192];
const DULL: Rgb = [128, 128, 128];
/// What's said is said on this.
const NOTE: Rgb = [255, 255, 153];

const SUNSET: Stops = &[(0.0, [91, 0, 200]), (0.36, [255, 0, 144]), (0.70, [255, 138, 0]), (1.0, [255, 242, 0])];
const METAL: Stops = &[(0.0, [0, 0, 0]), (0.25, [255, 255, 255]), (0.5, [128, 128, 128]), (0.75, [255, 255, 255]), (1.0, [0, 0, 0])];
const LAGOON: Stops = &[(0.0, [0, 0, 255]), (0.34, [0, 180, 255]), (0.68, [0, 255, 180]), (1.0, [242, 255, 0])];

/// How much wider than it was drawn everything of his is.
const FAT: f32 = 1.33;
/// How wide the name is, where its middle goes, and how far under that its red line is: under its capitals, behind the leg of the "p".
const NAME: f32 = 360.0;
const HOME: P = (320.0, 202.0);
const UNDER: f32 = 84.0;

static BIG: Cast = Cast { role: "Stobbs Multimedia's word art", cuts: &[Cut::new("Arial", 900, NORMAL), Cut::new("Arial", 700, NORMAL)], track: 0.0 };

/// What everything else is in: it was already selected.
static PLAIN: Cast = Cast { role: "Stobbs Multimedia's words", cuts: &[Cut::new("Times New Roman", 400, NORMAL)], track: 0.0 };
/// How tall its capitals are where there's little to read and not long to do it in.
const LARGE: f32 = 19.0;

// --- Word art

/// A line along all of `path`'s edges, `r` to each side of them, and round where they turn.
fn stroke(path: &Path, r: f32) -> Path {
    let mut out = Path::default();
    for run in &path.runs {
        // Each edge there's anything of: from where, to where, and what's `r` to the side of it.
        let edges: Vec<(P, P, P)> = (0..run.len())
            .map(|i| (run[i], run[(i + 1) % run.len()]))
            .filter_map(|(a, b)| {
                let l = (b.0 - a.0).hypot(b.1 - a.1);
                (l > 1e-4).then_some((a, b, (-(b.1 - a.1) / l * r, (b.0 - a.0) / l * r)))
            })
            .collect();
        for (i, &(a, b, n)) in edges.iter().enumerate() {
            out.runs.push(vec![(a.0 - n.0, a.1 - n.1), (b.0 - n.0, b.1 - n.1), (b.0 + n.0, b.1 + n.1), (a.0 + n.0, a.1 + n.1)]);
            let (_, _, was) = edges[(i + edges.len() - 1) % edges.len()];
            let (straight, bent) = ((was.0 * n.0 + was.1 * n.1) / (r * r), (was.0 * n.1 - was.1 * n.0) / (r * r));
            if straight < 0.86 {
                out.runs.push((0..8).map(|i| i as f32 / 8.0 * TAU).map(|t| (a.0 + t.cos() * r, a.1 + t.sin() * r)).collect());
            } else if bent > 0.004 {
                out.runs.push(vec![a, (a.0 - was.0, a.1 - was.1), (a.0 - n.0, a.1 - n.1)]);
            } else if bent < -0.004 {
                out.runs.push(vec![a, (a.0 + n.0, a.1 + n.1), (a.0 + was.0, a.1 + was.1)]);
            }
        }
    }
    out
}

/// Something in word art: its shadow, the white round its line, its line and itself.
struct Art {
    shade: Path,
    white: Path,
    line: Path,
    face: Path,
    /// Its own box, without what's round it.
    hull: [f32; 4],
}

impl Art {
    /// `face` in units, about (0, 0); its line and the white past it so wide, and its shadow lying back from `foot`.
    fn new(face: Path, line: f32, white: f32, foot: f32) -> Art {
        // So far to the right for each unit up, and so tall for each of its own.
        let (lean, low) = (0.55, 0.30);
        let lie = Map([1.0, -lean, lean * foot, 0.0, low, foot * (1.0 - low)]);
        let hull = face.bounds();
        Art { shade: face.moved(&lie), white: stroke(&face, line + white), line: stroke(&face, line), face, hull }
    }

    fn draw(&self, s: &mut Stage, m: &Map, stops: Stops) {
        s.fill(&self.shade, m, SHADE);
        self.stand(s, m, stops);
    }

    /// All of it but its shadow.
    fn stand(&self, s: &mut Stage, m: &Map, stops: Stops) {
        let [l, _, r, _] = self.hull;
        s.fill(&self.white, m, PAGE);
        s.fill(&self.line, m, BLUE);
        s.fill(&self.face, m, Paint::Along(m.at((l, 0.0)), m.at((r, 0.0)), stops));
    }
}

/// What a word's bent to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Bend {
    Arch,
    Chevron,
    Fade,
    Inflate,
    Slant,
    Straight,
    Wave,
}

/// `lines` set as word art is: pulled out to fill a box `w` by `h` about (0, 0), each as far as the next, and bent.
fn bent(lines: &[&str], w: f32, h: f32, bend: Bend) -> Path {
    let mut out = Path::default();
    let n = lines.len().max(1) as f32;
    for (i, line) in lines.iter().enumerate() {
        let set = word(cast_for(line, &BIG), line, 0.02);
        let wide = set.wide.max(0.4);
        for run in &set.path().runs {
            let mut to = Vec::with_capacity(run.len() * 2);
            for j in 0..run.len() {
                let (a, b) = (run[j], run[(j + 1) % run.len()]);
                // Short enough for a straight line to bend.
                let parts = (((b.0 - a.0) / wide * w).hypot((b.1 - a.1) * h / n) / 7.0).ceil().clamp(1.0, 40.0) as usize;
                for part in 0..parts {
                    let k = part as f32 / parts as f32;
                    let (u, v) = (lerp(a.0, b.0, k) / wide, (lerp(a.1, b.1, k) * 0.86 + i as f32) / n + if i > 0 { 0.02 } else { 0.0 });
                    let x = u * 2.0 - 1.0;
                    // Where the top and the foot of it are there.
                    let (top, foot) = match bend {
                        Bend::Arch => (0.52 * x * x, 1.0),
                        Bend::Chevron => (0.36 * x.abs(), 0.64 + 0.36 * x.abs()),
                        Bend::Fade => (0.52 * u, 1.0 - 0.16 * u),
                        Bend::Inflate => (0.26 * x * x, 1.0 - 0.26 * x * x),
                        Bend::Slant => (0.40 * (1.0 - u), 1.0 - 0.40 * u),
                        Bend::Straight => (0.0, 1.0),
                        Bend::Wave => (0.15 - 0.15 * (u * TAU).sin(), 0.85 - 0.15 * (u * TAU).sin()),
                    };
                    to.push(((u - 0.5) * w, (lerp(top, foot, v) - 0.5) * h));
                }
            }
            out.runs.push(to);
        }
    }
    out
}

/// The name, too wide, `wide` units across and centered on (0, 0) as its capitals are.
fn name(wide: f32, line: f32, white: f32) -> Art {
    let cap = wide / WIDE / FAT;
    let m = Map([cap * FAT, 0.0, -wide / 2.0, 0.0, cap, -cap / 2.0]);
    Art::new(logo().all.moved(&m), line, white, cap / 2.0)
}

// --- What's dragged about

/// One of its pixels: where in the fill it is, how much of it's the fill's, how much of it there is, and what the rest of it is.
#[derive(Clone, Copy, Default)]
struct Dot {
    u: u8,
    face: u8,
    all: u8,
    rest: Rgb,
}

/// Word art as pixels, for four hundred of them to be left lying about: in a fill that's said each time.
struct Stamp {
    w: usize,
    h: usize,
    /// Where its middle is in it.
    mid: (i32, i32),
    dots: Vec<Dot>,
}

impl Stamp {
    /// `art`, as many pixels a unit as `like` has.
    fn new(art: &Art, like: &Stage) -> Stamp {
        let k = like.k;
        let of = art.white.bounds();
        let (w, h) = ((((of[2] - of[0]) * k).ceil() as usize + 2).clamp(8, like.w), (((of[3] - of[1]) * k).ceil() as usize + 2).clamp(8, like.h));
        let mid = ((-of[0] * k).ceil() as i32 + 1, (-of[1] * k).ceil() as i32 + 1);
        // No more of a stage than it takes, and it's in that one's units.
        let mut s = Stage::new(w, h);
        let to = |v: f32| v / s.k;
        let at = Map([to(k), 0.0, to(mid.0 as f32), 0.0, to(k), to(mid.1 as f32)]);
        let mut cover = |path: &Path| -> Vec<u8> {
            s.ground(INK);
            s.fill(path, &at, PAGE);
            s.pixels().iter().step_by(4).copied().collect()
        };
        let (white, line, face) = (cover(&art.white), cover(&art.line), cover(&art.face));
        let (l, r) = (art.hull[0] * k + mid.0 as f32, art.hull[2] * k + mid.0 as f32);
        let dots = (0..w * h)
            .map(|i| Dot {
                u: (((i % w) as f32 + 0.5 - l) / (r - l).max(1.0) * 255.0).clamp(0.0, 255.0) as u8,
                face: face[i],
                all: white[i].max(line[i]).max(face[i]),
                rest: mix(PAGE, BLUE, f32::from(line[i]) / 255.0),
            })
            .collect();
        Stamp { w, h, mid, dots }
    }
}

/// A fill's colors, as pixels are.
type Dyes = [[u8; 4]; 256];

/// `stops`, each color `turn` further round the wheel (0 to 1).
fn dyes(stops: Stops, turn: f32) -> Dyes {
    std::array::from_fn(|i| {
        let c = along(stops, i as f32 / 255.0);
        let [r, g, b] = if turn > 0.0 { round(c, turn) } else { c };
        [b, g, r, 255]
    })
}

/// A color, `turn` further round the wheel.
fn round(c: Rgb, turn: f32) -> Rgb {
    let [r, g, b] = c.map(f32::from);
    let (most, least) = (r.max(g).max(b), r.min(g).min(b));
    let d = (most - least).max(1e-3);
    let h = if most == r { (g - b) / d } else if most == g { (b - r) / d + 2.0 } else { (r - g) / d + 4.0 };
    let h = (h / 6.0 + turn).rem_euclid(1.0) * 6.0;
    let most = most.max(232.0);
    let of = |n: f32| {
        let k = (n + h).rem_euclid(6.0);
        (most - d * k.min(4.0 - k).clamp(0.0, 1.0)) as u8
    };
    [of(5.0), of(3.0), of(1.0)]
}

/// A picture that nothing's cleared from: what's been left on it, and which of them each pixel's from (0 for none, and from 1 up).
#[derive(Default)]
struct Trail {
    /// What it was made for: the play, and how wide the picture is.
    of: Option<(u32, usize)>,
    /// Where each of them was left.
    route: Vec<P>,
    /// How many there are once he's seen what it does, once the picture's full, and once he's done.
    marks: [usize; 3],
    /// How far round the wheel each one's colors are.
    turns: Vec<f32>,
    stamp: Option<Stamp>,
    px: Vec<[u8; 4]>,
    from: Vec<u16>,
    left: usize,
}

impl Trail {
    /// Up to `n` of them left on it.
    fn up_to(&mut self, n: usize, w: usize, h: usize, k: f32) {
        let n = n.min(self.route.len());
        if n < self.left || self.px.len() != w * h {
            (self.px, self.from, self.left) = (vec![[255; 4]; w * h], vec![0; w * h], 0);
        }
        let Some(stamp) = &self.stamp else { return };
        for i in self.left..n {
            let (x, y) = self.route[i];
            let (x, y) = ((x * k).round() as i32 - stamp.mid.0, (y * k).round() as i32 - stamp.mid.1);
            let dyes = dyes(SUNSET, self.turns.get(i).copied().unwrap_or(0.0));
            let (l, r) = ((-x).clamp(0, stamp.w as i32) as usize, (w as i32 - x).clamp(0, stamp.w as i32) as usize);
            if l >= r {
                continue;
            }
            for row in 0..stamp.h {
                let at = y + row as i32;
                if at < 0 || at >= h as i32 {
                    continue;
                }
                let to = at as usize * w + (x + l as i32) as usize;
                let dots = &stamp.dots[row * stamp.w + l..row * stamp.w + r];
                for ((p, from), d) in self.px[to..].iter_mut().zip(&mut self.from[to..]).zip(dots) {
                    if d.all == 0 {
                        continue;
                    }
                    let [r, g, b] = d.rest;
                    let c = match d.face {
                        0 => [b, g, r, 255],
                        255 => dyes[usize::from(d.u)],
                        k => over([b, g, r, 255], dyes[usize::from(d.u)], k),
                    };
                    *p = if d.all == 255 { c } else { over(*p, c, d.all) };
                    if d.all > 127 {
                        *from = (i + 1) as u16;
                    }
                }
            }
        }
        self.left = n;
    }

    /// It, over the picture: all but the first `gone` of what's been left, and blue in between if it's `full`.
    fn lay(&self, s: &mut Stage, gone: usize, full: bool) {
        for ((to, p), from) in s.pixels_mut().as_chunks_mut::<4>().0.iter_mut().zip(&self.px).zip(&self.from) {
            if usize::from(*from) > gone {
                *to = *p;
            } else if full && *from == 0 {
                *to = [BLUE[2], BLUE[1], BLUE[0], 255];
            }
        }
    }
}

#[inline(always)]
fn over(a: [u8; 4], b: [u8; 4], k: u8) -> [u8; 4] {
    let k = u16::from(k);
    std::array::from_fn(|i| ((u16::from(a[i]) * (255 - k) + u16::from(b[i]) * k + 127) / 255) as u8)
}

/// A line through all of `keys`, bending at each, and then where along it is each `gap`.
fn walked(keys: &[P], gap: f32) -> Vec<P> {
    let mut fine: Vec<P> = Vec::new();
    for i in 0..keys.len().saturating_sub(1) {
        let of = |i: i32| keys[(i.max(0) as usize).min(keys.len() - 1)];
        let i = i as i32;
        let (a, b, c, d) = (of(i - 1), of(i), of(i + 1), of(i + 2));
        for n in 0..24 {
            let t = n as f32 / 24.0;
            let bend = |a: f32, b: f32, c: f32, d: f32| 0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t + (3.0 * b - a - 3.0 * c + d) * t * t * t);
            fine.push((bend(a.0, b.0, c.0, d.0), bend(a.1, b.1, c.1, d.1)));
        }
    }
    fine.extend(keys.last());
    let (mut out, mut left) = (Vec::new(), 0.0);
    for two in fine.windows(2) {
        let (a, b) = (two[0], two[1]);
        let l = (b.0 - a.0).hypot(b.1 - a.1);
        while left < l {
            out.push((lerp(a.0, b.0, left / l), lerp(a.1, b.1, left / l)));
            left += gap;
        }
        left -= l;
    }
    out.extend(keys.last());
    out
}

/// The one picture of anything to do with music there was: flat, in black lines, and in the white it came in. Its layers, each its line and
/// what's in that, and all of it as one shape; in units about its middle.
struct Trumpet {
    layers: Vec<(Path, Path)>,
    all: Path,
}

const BRASS: Rgb = [255, 204, 0];
const SIZE: P = (92.0, 64.0);

/// The box `w` by `h` with its middle at (`x`, `y`).
fn about((x, y): P, (w, h): P) -> [f32; 4] {
    [x - w / 2.0, y - h / 2.0, x + w / 2.0, y + h / 2.0]
}

impl Trumpet {
    fn new() -> Trumpet {
        let turn = Map::shift(-46.0, -30.0).then(Map([0.90, 0.0, 0.0, 0.0, 0.90, 0.0])).then(Map::turn(-0.13));
        let back = |p: Path| Path { runs: p.runs.into_iter().map(|r| r.into_iter().rev().collect()).collect() };
        let mut valves = Path::default();
        for x in [29.0, 38.0, 47.0] {
            valves = valves.and(Path::rect(x - 1.0, 9.0, 2.0, 8.0)).and(Path::round(x - 3.6, 5.6, 7.2, 3.6, 1.6)).and(Path::rect(x - 3.4, 16.0, 6.8, 33.0)).and(Path::rect(x - 4.4, 14.0, 8.8, 3.0)).and(Path::rect(x - 4.4, 47.0, 8.8, 3.6));
        }
        let parts = [
            // The loop under it, and what it's blown by.
            Path::round(13.0, 21.0, 56.0, 24.0, 12.0).and(back(Path::round(18.6, 26.6, 44.8, 12.8, 6.4))),
            Path::rect(6.0, 21.0, 50.0, 5.6).and(Path::svg("M0 18.4H4L8 21V26.6L4 29.2H0Z")),
            Path::svg("M52 20.8C66 20.4 77 15 85 2.6L88 2.6L88 45L85 45C77 32.6 66 27.2 52 26.8Z"),
            Path::ellipse((87.6, 23.8), 3.6, 21.4),
            valves,
            Path::ring((57.0, 17.6), 2.8, 1.8, 0.0, TAU),
        ]
        .map(|p| p.moved(&turn));
        let all = parts.iter().cloned().fold(Path::default(), Path::and);
        Trumpet { layers: parts.into_iter().map(|p| (stroke(&p, 1.25), p)).collect(), all }
    }

    /// It and its white, about `at`.
    fn draw(&self, s: &mut Stage, at: P) {
        block(s, about(at, SIZE), PAGE);
        let m = Map::shift(at.0, at.1);
        for (line, face) in &self.layers {
            s.fill(line, &m, INK);
            s.fill(face, &m, BRASS);
        }
    }
}

// --- The computer's own things

/// A pointer as its dots were drawn, two units each: X for its black, a dot for its white. Its black, then its white.
fn dotted(rows: &[&str]) -> [Path; 2] {
    let mut out = [Path::default(), Path::default()];
    for (y, row) in rows.iter().enumerate() {
        let row = row.as_bytes();
        let mut x = 0;
        while x < row.len() {
            let from = x;
            while x < row.len() && row[x] == row[from] {
                x += 1;
            }
            let which = match row[from] {
                b'X' => 0,
                b'.' => 1,
                _ => continue,
            };
            out[which].runs.extend(Path::rect(from as f32 * 2.0, y as f32 * 2.0, (x - from) as f32 * 2.0, 2.0).runs);
        }
    }
    out
}

const ARROW: &[&str] = &[
    "X", "XX", "X.X", "X..X", "X...X", "X....X", "X.....X", "X......X", "X.......X", "X........X", "X.........X", "X..........X", "X......XXXXXX", "X...X..X", "X..XX..X", "X.X  X..X", "XX   X..X", "X     X..X", "      X..X", "       XX",
];
const BUSY: &[&str] = &[
    "XXXXXXXXXXXXX", "X...........X", "XXXXXXXXXXXXX", " X.........X ", " X.........X ", " X..X.X.X..X ", " X...X.X...X ", "  X...X...X  ", "   X.....X   ", "    X.X.X    ", "    X...X    ", "   X..X..X   ", "  X.......X  ", " X....X....X ", " X...X.X...X ", " X..X.X.X..X ", " X.X.X.X.X.X ", "XXXXXXXXXXXXX", "X...........X", "XXXXXXXXXXXXX",
];

/// Where the pointer waits: on a set, which is seen whole, nearer its corner.
fn park(small: bool) -> P {
    if small { (606.0, 424.0) } else { PARK }
}

/// Who's had the pointer, a bit each.
const IDENT: u8 = 1;
const CREDITS: u8 = 2;
const FACT: u8 = 4;
const PAUSED: u8 = 8;

/// The pointer: there's one, and whoever wants it takes it from where it is.
struct Pointer {
    arrow: [Path; 2],
    busy: [Path; 2],
    /// Where it was last drawn, if it has been; and where it was when each of them took it.
    at: Option<P>,
    from: [P; 4],
    /// Who's taken it since the picture was last put on the page, and who had by then.
    now: u8,
    before: u8,
    /// What it's in front of where it waits: which pixel, what that was, and what it is with the pointer there.
    under: Vec<(usize, [u8; 4], [u8; 4])>,
}

impl Pointer {
    fn new() -> Pointer {
        Pointer { arrow: dotted(ARROW), busy: dotted(BUSY), at: None, from: [PARK; 4], now: 0, before: 0, under: Vec::new() }
    }

    fn draw(&mut self, s: &mut Stage, (x, y): P) {
        self.at = Some((x, y));
        if s.small() {
            let m = Map([4.6, 0.0, x, 0.0, 4.6, y]);
            s.fill(&Path::of(vec![(-1.0, -2.0), (-1.0, 20.0), (4.0, 15.0), (8.0, 23.0), (12.0, 21.0), (8.5, 13.5), (15.0, 13.5)]), &m, INK);
            s.fill(&Path::of(vec![(1.0, 3.0), (1.0, 15.0), (4.6, 11.4), (10.0, 11.4)]), &m, PAGE);
            return;
        }
        let m = Map::shift(x.round(), y.round());
        s.fill(&self.arrow[0], &m, INK);
        s.fill(&self.arrow[1], &m, PAGE);
    }

    /// As it is while the computer's busy.
    fn wait(&mut self, s: &mut Stage, (x, y): P) {
        self.at = Some((x, y));
        let m = Map::shift(x.round() - 6.0, y.round());
        s.fill(&self.busy[0], &m, INK);
        s.fill(&self.busy[1], &m, PAGE);
    }

    /// At `at`, if nobody takes it from there.
    fn leave(&mut self, s: &mut Stage, at: P) {
        let (w, h) = (s.w, s.h);
        let [l, t] = [at.0, at.1].map(|v| (v * s.k).floor().max(0.0) as usize);
        let (r, b) = ((l + (30.0 * s.k) as usize).min(w), (t + (44.0 * s.k) as usize).min(h));
        let spots = || (t..b).flat_map(|y| (l..r).map(move |x| y * w + x));
        let was: Vec<[u8; 4]> = spots().map(|i| s.pixels().as_chunks::<4>().0[i]).collect();
        self.draw(s, at);
        let px = s.pixels().as_chunks::<4>().0;
        self.under = spots().zip(was).map(|(i, was)| (i, was, px[i])).filter(|(_, was, is)| was != is).collect();
    }

    /// `who` has it now: and where they took it from.
    fn taken(&mut self, s: &mut Stage, who: u8) -> P {
        let px = s.pixels_mut().as_chunks_mut::<4>().0;
        for (i, was, is) in self.under.drain(..) {
            // Whatever's been drawn over it since stays.
            if let Some(p) = px.get_mut(i).filter(|p| **p == is) {
                *p = was;
            }
        }
        let from = &mut self.from[who.trailing_zeros() as usize & 3];
        if (self.now | self.before) & who == 0 {
            *from = self.at.unwrap_or(park(s.small()));
        }
        self.now |= who;
        *from
    }
}

/// How he colors a picture in, which is as a child would with one crayon: across and back, down and up, round and in, or in eights. Each bend of it
/// is a bit off, by `shake`.
fn colored_in(how: usize, shake: impl Fn(u32) -> f32) -> Vec<P> {
    let mut out: Vec<P> = Vec::new();
    match how {
        0 | 3 => {
            for (i, y) in [40.0, 126.0, 214.0, 302.0, 388.0, 452.0].into_iter().enumerate() {
                let at = |n: usize, x: f32| (x, y + shake((i * 7 + n) as u32));
                // In eights, every other row crosses to the next.
                let mut row = if how == 0 { vec![at(0, 96.0), at(1, 240.0), at(2, 400.0), at(3, 548.0)] } else { vec![at(0, 100.0), (230.0, y + 34.0), (410.0, y - 34.0), at(3, 544.0)] };
                if i % 2 == 1 {
                    row.reverse();
                }
                out.extend(row);
            }
        }
        1 => {
            for (i, x) in [90.0, 176.0, 262.0, 348.0, 434.0, 520.0, 590.0].into_iter().enumerate() {
                let at = |n: usize, y: f32| (x + shake((i * 7 + n) as u32), y);
                let mut row = vec![at(0, 34.0), at(1, 170.0), at(2, 310.0), at(3, 446.0)];
                if i % 2 == 1 {
                    row.reverse();
                }
                out.extend(row);
            }
        }
        _ => {
            for i in 0..=34 {
                let a = i as f32 / 34.0 * 3.25 * TAU + PI * 1.2;
                let k = 1.0 - i as f32 / 40.0;
                out.push((320.0 + a.cos() * 300.0 * k + shake(i), 232.0 + a.sin() * 246.0 * k));
            }
        }
    }
    out
}

/// Where a hand takes the pointer: places, and at which frame it's there. It's still between two that are the same.
#[derive(Default)]
struct Hand(Vec<(f32, P)>);

impl Hand {
    fn at(f: f32, p: P) -> Hand {
        Hand(vec![(f, p)])
    }

    fn last(&self) -> (f32, P) {
        self.0.last().copied().unwrap_or_default()
    }

    /// Off at `f` for `to`, six frames across: nine units past it (to the side `side` says), three to see that, and three back.
    fn reach(mut self, f: f32, to: P, side: f32) -> Hand {
        let (_, from) = self.last();
        let l = (to.0 - from.0).hypot(to.1 - from.1).max(1.0);
        let d = ((to.0 - from.0) / l, (to.1 - from.1) / l);
        let by = (d.0 * 0.6 - d.1 * 0.8 * side, d.1 * 0.6 + d.0 * 0.8 * side);
        let past = (to.0 + by.0 * 9.0, to.1 + by.1 * 9.0);
        self.0.extend([(f, from), (f + 6.0, past), (f + 9.0, past), (f + 12.0, to)]);
        self
    }

    /// Off at `f`, and at `to` by `by`.
    fn go(mut self, f: f32, by: f32, to: P) -> Hand {
        let (_, from) = self.last();
        self.0.extend([(f, from), (by, to)]);
        self
    }

    fn is(&self, f: f32) -> P {
        let keys = &self.0;
        let i = keys.partition_point(|k| k.0 <= f);
        if i == 0 {
            return keys.first().map_or((0.0, 0.0), |k| k.1);
        }
        let (a, Some(b)) = (keys[i - 1], keys.get(i)) else { return keys[i - 1].1 };
        let k = smooth(span(f, a.0, b.0 - a.0));
        let (dx, dy) = (b.1.0 - a.1.0, b.1.1 - a.1.1);
        // A wrist goes round, not straight.
        let bow = (k * PI).sin() * 0.07;
        (a.1.0 + dx * k + dy * bow, a.1.1 + dy * k - dx * bow)
    }
}

/// `t`, as often as what's dragged is drawn again: twelve times a second.
fn jerky(f: f32) -> f32 {
    (f / 2.5).floor() * 2.5
}

/// A box of one color, to the pixel, as a computer draws them: from its left and top to its right and foot.
fn block(s: &mut Stage, of: [f32; 4], [r, g, b]: Rgb) {
    let (w, h) = (s.w, s.h);
    let [left, top, right, foot] = of.map(|v| (v * s.k).round().max(0.0) as usize);
    let (right, foot) = (right.min(w), foot.min(h));
    if left < right && top < foot {
        s.pixels_mut().as_chunks_mut::<4>().0.chunks_exact_mut(w).take(foot).skip(top).for_each(|row| row[left..right].fill([b, g, r, 255]));
    }
}

/// A dashed line round a box, a unit wide: black, and white between.
fn dashes(s: &mut Stage, [l, t, r, b]: [f32; 4]) {
    let (l, t, r, b) = (l.round(), t.round(), r.round(), b.round());
    for line in [[l, t, r + 1.0, t + 1.0], [l, b, r + 1.0, b + 1.0], [l, t, l + 1.0, b], [r, t, r + 1.0, b]] {
        block(s, line, PAGE);
    }
    let mut x = l;
    while x < r {
        block(s, [x, t, (x + 3.0).min(r), t + 1.0], INK);
        block(s, [x, b, (x + 3.0).min(r), b + 1.0], INK);
        x += 6.0;
    }
    let mut y = t;
    while y < b {
        block(s, [l, y, l + 1.0, (y + 3.0).min(b)], INK);
        block(s, [r, y, r + 1.0, (y + 3.0).min(b)], INK);
        y += 6.0;
    }
}

/// Its eight handles.
fn handles(s: &mut Stage, [l, t, r, b]: [f32; 4]) {
    let (mx, my) = ((l + r) / 2.0, (t + b) / 2.0);
    for (x, y) in [(l, t), (mx, t), (r, t), (r, my), (r, b), (mx, b), (l, b), (l, my)] {
        let (x, y) = (x.round() - 3.0, y.round() - 3.0);
        block(s, [x, y, x + 7.0, y + 7.0], INK);
        block(s, [x + 1.0, y + 1.0, x + 6.0, y + 6.0], PAGE);
    }
}

/// A gray place that's let into the rest.
fn sunk(s: &mut Stage, [l, t, r, b]: [f32; 4]) {
    block(s, [l, t, r, b], PAGE);
    block(s, [l, t, r - 1.0, b - 1.0], DULL);
    block(s, [l + 1.0, t + 1.0, r - 1.0, b - 1.0], FACE);
}

/// What can be done about something: a gray list of it, that comes down from where the pointer is.
struct Menu {
    at: P,
    rows: Vec<Rc<Word>>,
    wide: f32,
}

impl Menu {
    /// How tall each of them is; and where they begin, past where the pointer's in front of them.
    const ROW: f32 = 40.0;
    const INSET: f32 = 38.0;

    fn new(at: P, rows: &[&str]) -> Menu {
        let rows: Vec<_> = rows.iter().map(|r| word(cast_for(r, &PLAIN), r, 0.0)).collect();
        let wide = rows.iter().map(|w| w.wide * LARGE).fold(112.0, f32::max) + Menu::INSET + 52.0;
        Menu { at, rows, wide: wide.min(600.0 - at.0).round() }
    }

    /// Where to click for one of them: off to the right of what it says.
    fn pick(&self, row: usize) -> P {
        (self.at.0 + self.wide - 34.0, self.at.1 + 3.0 + (row as f32 + 0.4) * Menu::ROW)
    }

    /// It, with whichever's under `hand` lit.
    fn draw(&self, s: &mut Stage, hand: Option<P>) {
        let (x, y) = self.at;
        raised(s, [x, y, x + self.wide, y + self.rows.len() as f32 * Menu::ROW + 6.0]);
        for (i, set) in self.rows.iter().enumerate() {
            let top = y + 3.0 + i as f32 * Menu::ROW;
            let lit = hand.is_some_and(|h| (top..top + Menu::ROW).contains(&h.1));
            if lit {
                block(s, [x + 3.0, top, x + self.wide - 3.0, top + Menu::ROW], [0, 0, 128]);
            }
            s.say(set, (x + Menu::INSET, top + (Menu::ROW - LARGE) / 2.0 - 1.0), LARGE, Set::Left, if lit { PAGE } else { INK });
        }
    }
}

/// A gray thing that stands up off the rest: a menu, a slider's knob.
fn raised(s: &mut Stage, [l, t, r, b]: [f32; 4]) {
    block(s, [l, t, r, b], INK);
    block(s, [l, t, r - 1.0, b - 1.0], PAGE);
    block(s, [l + 1.0, t + 1.0, r - 1.0, b - 1.0], DULL);
    block(s, [l + 1.0, t + 1.0, r - 2.0, b - 2.0], FACE);
}

/// The yellow one that does more than the rest.
fn diamond(s: &mut Stage, (x, y): P) {
    s.fill(&Path::sided((x + 0.5, y + 0.5), 8.0, 4, 0.0), &Map::ID, INK);
    s.fill(&Path::sided((x + 0.5, y + 0.5), 6.2, 4, 0.0), &Map::ID, LEMON);
}

/// The line that says it's spelled wrong, which is the song: from `x0` to `x1` about `y`, `teeth` of them, from `low` to `high` as the bands
/// have it, the deepest at its left.
struct Wrong {
    x0: f32,
    x1: f32,
    y: f32,
    teeth: usize,
    thick: f32,
    low: f32,
    high: f32,
    /// How far the white round it goes, for where it isn't on paper.
    white: f32,
}

impl Wrong {
    fn draw(&self, s: &mut Stage, air: &Air) {
        self.part(s, air, [0, 7]);
    }

    /// The same, of only some of the bands, from the first of those to the last.
    fn part(&self, s: &mut Stage, air: &Air, [from, to]: [usize; 2]) {
        let n = self.teeth * 2;
        let at = |i: usize| {
            let k = i as f32 / n as f32;
            let on = lerp(from as f32, to as f32, (k * 1.14 - 0.07).clamp(0.0, 1.0));
            let (b, f) = ((on as usize).min(7), on.fract());
            let band = lerp(air.cue.bands[b], air.cue.bands[(b + 1).min(7)], f);
            let far = lerp(self.low, self.high, (band * (0.55 + 0.70 * air.cue.kick.max(air.cue.snap * 0.6))).clamp(0.0, 1.0));
            (lerp(self.x0, self.x1, k), self.y + if i % 2 == 0 { far } else { -far } / 2.0)
        };
        let points: Vec<P> = (0..=n).map(at).collect();
        if self.white > 0.0 {
            s.fill(&joined(&points, self.thick + self.white * 2.0), &Map::ID, PAGE);
        }
        s.fill(&joined(&points, self.thick), &Map::ID, RED);
    }
}

/// A line through `points`, as thick up and down wherever it is: which is what makes it stripes.
fn stripes(points: &[P], thick: f32) -> Path {
    Path::of(points.iter().map(|p| (p.0, p.1 - thick / 2.0)).chain(points.iter().rev().map(|p| (p.0, p.1 + thick / 2.0))).collect())
}

/// A line through `points`, sharp where it turns.
fn joined(points: &[P], thick: f32) -> Path {
    let mut out = Path::default();
    let r = thick / 2.0;
    for two in points.windows(2) {
        let (a, b) = (two[0], two[1]);
        let l = (b.0 - a.0).hypot(b.1 - a.1).max(1e-3);
        let (dx, dy) = ((b.0 - a.0) / l * r, (b.1 - a.1) / l * r);
        let (a, b) = ((a.0 - dx * 0.8, a.1 - dy * 0.8), (b.0 + dx * 0.8, b.1 + dy * 0.8));
        out.runs.push(vec![(a.0 + dy, a.1 - dx), (b.0 + dy, b.1 - dx), (b.0 - dy, b.1 + dx), (a.0 - dy, a.1 + dx)]);
    }
    out
}

// --- All of them

/// How one picture gives way to the next: sixteen ways, and they go in alphabetical order.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Way {
    BarnDoor,
    Blinds,
    BoxIn,
    BoxOut,
    Checkers,
    Clock,
    Corner,
    Diamond,
    Fan,
    Iris,
    PagePeel,
    Pinwheel,
    Slats,
    Spiral,
    Stairs,
    Zigzag,
}

impl Way {
    const ALL: [Way; 16] = [
        Way::BarnDoor, Way::Blinds, Way::BoxIn, Way::BoxOut, Way::Checkers, Way::Clock, Way::Corner, Way::Diamond, Way::Fan, Way::Iris, Way::PagePeel, Way::Pinwheel, Way::Slats, Way::Spiral, Way::Stairs, Way::Zigzag,
    ];

    /// Where the next picture is by `k` of the way, in a box `w` by `h`.
    fn shows(self, k: f32, w: f32, h: f32) -> Path {
        let (mx, my) = (w / 2.0, h / 2.0);
        let far = mx.hypot(my);
        // A slice of a round one about `at`, from one way out of it to another, a turn being 1 and up being 0.
        let slice = |at: P, from: f32, to: f32| -> Vec<P> {
            let n = ((to - from).abs() * 24.0).ceil().max(1.0) as usize;
            std::iter::once(at).chain((0..=n).map(|i| lerp(from, to, i as f32 / n as f32) * TAU).map(|a| (at.0 + a.sin() * far * 3.0, at.1 - a.cos() * far * 3.0))).collect()
        };
        let mut out = Path::default();
        match self {
            Way::BarnDoor => out = Path::rect(mx * (1.0 - k), 0.0, w * k, h),
            Way::Blinds => (0..5).for_each(|i| out.runs.extend(Path::rect(0.0, i as f32 * h / 5.0, w, h / 5.0 * k).runs)),
            Way::BoxIn => {
                let inner = Path::rect(mx * k, my * k, w * (1.0 - k), h * (1.0 - k));
                out = Path::rect(0.0, 0.0, w, h).and(Path { runs: inner.runs.into_iter().map(|r| r.into_iter().rev().collect()).collect() });
            }
            Way::BoxOut => out = Path::rect(mx * (1.0 - k), my * (1.0 - k), w * k, h * k),
            Way::Checkers => {
                let (cw, ch) = (w / 4.0, h / 4.0);
                for i in 0..16 {
                    let (x, y) = (i % 4, i / 4);
                    let from = (x as f32 + if y % 2 == 0 { 0.0 } else { 0.5 }) * cw;
                    out.runs.extend(Path::rect(from, y as f32 * ch, (cw * k).min(w - from), ch).runs);
                    if from + cw * k > w {
                        out.runs.extend(Path::rect(0.0, y as f32 * ch, from + cw * k - w, ch).runs);
                    }
                }
            }
            Way::Clock => out = Path::of(slice((mx, my), 0.0, k)),
            Way::Corner => out = Path::circle((0.0, h), far * 2.0 * k),
            Way::Diamond => out = Path::of(vec![(mx, my - (mx + my) * k), (mx + (mx + my) * k, my), (mx, my + (mx + my) * k), (mx - (mx + my) * k, my)]),
            Way::Fan => out = Path::of(slice((mx, h), -0.25 * k, 0.25 * k)),
            Way::Iris => out = Path::circle((mx, my), far * k),
            Way::PagePeel => out = Path::of(vec![(w, h - 2.0 * h * k), (w, h), (w - 2.0 * w * k, h)]),
            Way::Pinwheel => (0..4).for_each(|i| out.runs.push(slice((mx, my), i as f32 * 0.25, (i as f32 + k) * 0.25))),
            Way::Slats => (0..6).for_each(|i| out.runs.extend(Path::rect(i as f32 * w / 6.0, 0.0, w / 6.0 * k, h).runs)),
            Way::Spiral => {
                // Round and round, from its corner in.
                const N: i32 = 6;
                let (mut at, mut way, mut been) = ((0, 0), (1, 0), [[false; N as usize]; N as usize]);
                for _ in 0..(k * (N * N) as f32) as usize {
                    let (x, y): (i32, i32) = at;
                    been[y as usize][x as usize] = true;
                    let (cw, ch) = (w / N as f32, h / N as f32);
                    out.runs.extend(Path::rect(x as f32 * cw, y as f32 * ch, cw, ch).runs);
                    let next = (x + way.0, y + way.1);
                    let free = |p: (i32, i32)| (0..N).contains(&p.0) && (0..N).contains(&p.1) && !been[p.1 as usize][p.0 as usize];
                    if !free(next) {
                        way = (-way.1, way.0);
                    }
                    at = (x + way.0, y + way.1);
                    if !free(at) {
                        break;
                    }
                }
            }
            Way::Stairs => (0..5).for_each(|i| out.runs.extend(Path::rect(0.0, i as f32 * h / 5.0, (((k * 9.0).floor() - 4.0 + i as f32) * w / 5.0).clamp(0.0, w), h / 5.0).runs)),
            Way::Zigzag => {
                let x = k * (w + 0.2 * w) - 0.2 * w;
                out = Path::of((0..=8).map(|i| (x + if i % 2 == 0 { 0.2 * w } else { 0.0 }, i as f32 * h / 8.0)).chain([(-w, h), (-w, 0.0)]).collect());
            }
        }
        Path { runs: out.runs.into_iter().map(|run| within(run, w, h)).filter(|run| run.len() > 2).collect() }
    }

    /// Where it isn't yet.
    fn hides(self, k: f32, w: f32, h: f32) -> Path {
        let shown = self.shows(k, w, h);
        let way = shown.runs.iter().map(|run| (0..run.len()).map(|i| (run[i], run[(i + 1) % run.len()])).map(|(a, b)| a.0 * b.1 - b.0 * a.1).sum::<f32>()).sum::<f32>();
        let runs = shown.runs.into_iter().map(|run| if way > 0.0 { run.into_iter().rev().collect() } else { run }).collect();
        Path::rect(0.0, 0.0, w, h).and(Path { runs })
    }
}

/// What of a run of points is in a box from (0, 0) to (`w`, `h`).
fn within(run: Vec<P>, w: f32, h: f32) -> Vec<P> {
    // How far inside each of its sides a point is.
    let sides: [fn(P, f32, f32) -> f32; 4] = [|p, _, _| p.0, |p, w, _| w - p.0, |p, _, _| p.1, |p, _, h| h - p.1];
    let mut run = run;
    for far in sides {
        let mut kept = Vec::with_capacity(run.len() + 4);
        for i in 0..run.len() {
            let (a, b) = (run[i], run[(i + 1) % run.len()]);
            let (da, db) = (far(a, w, h), far(b, w, h));
            if da >= 0.0 {
                kept.push(a);
            }
            if (da >= 0.0) != (db >= 0.0) {
                let k = da / (da - db);
                kept.push((lerp(a.0, b.0, k), lerp(a.1, b.1, k)));
            }
        }
        run = kept;
    }
    run
}

// --- The page the videos are on

/// Where the picture on it is to begin with: too wide. It and its handles stay in action safe, wherever he drags them, and there's room under it
/// for what's to be read.
const PICTURE: [f32; 4] = [42.0, 30.0, 600.0, 320.0];
/// How far under it its red line is.
const LINE: f32 = 30.0;
/// Where the pointer waits: all of it's in action safe, and it's clear of the mark.
const PARK: P = (583.0, 412.0);
/// Where he clicks to have done with something: nowhere, off to the side of it.
const AWAY: P = (524.0, 300.0);

#[derive(Default)]
struct Paper {
    was: Vec<[u8; 4]>,
}

impl Paper {
    /// What's on the stage, in a box of it, all of it, whatever shape the box is; and paper round it.
    fn set(&mut self, s: &mut Stage, of: [f32; 4]) {
        let (w, h) = (s.w, s.h);
        self.was.clear();
        self.was.extend_from_slice(s.pixels().as_chunks::<4>().0);
        s.ground(PAGE);
        let [l, t, r, b] = of.map(|v| (v * s.k).round().max(0.0) as usize);
        let (r, b) = (r.min(w), b.min(h));
        if l + 2 > r || t + 2 > b {
            return;
        }
        let (wide, tall) = (r - l, b - t);
        let across: Vec<(usize, u32)> = (0..wide)
            .map(|x| {
                let at = (((x as f32 + 0.5) * w as f32 / wide as f32 - 0.5).max(0.0) * 256.0) as usize;
                (at >> 8, (at & 255) as u32)
            })
            .collect();
        let mut sums = vec![0u16; w * 4];
        let mut line = vec![0u32; w + 1];
        let px = s.pixels_mut().as_chunks_mut::<4>().0;
        for y in 0..tall {
            // As much of each of its rows as this one's over.
            let (from, to) = (y as f32 * h as f32 / tall as f32, (y + 1) as f32 * h as f32 / tall as f32);
            sums.fill(0);
            let mut left = 256u16;
            let rows = (from as usize)..(to.ceil() as usize).min(h);
            for row in rows.clone() {
                let share = (to.min(row as f32 + 1.0) - from.max(row as f32)) / (to - from);
                let k = if row + 1 == rows.end { left } else { ((share * 256.0) as u16).min(left) };
                left -= k;
                for (sum, v) in sums.iter_mut().zip(self.was[row * w..][..w].as_flattened()) {
                    *sum += u16::from(*v) * k;
                }
            }
            for (to, sum) in line.iter_mut().zip(sums.as_chunks::<4>().0) {
                *to = u32::from_le_bytes(sum.map(|v| (v >> 8) as u8));
            }
            line[w] = line[w - 1];
            for (p, (x, f)) in px[(t + y) * w + l..][..wide].iter_mut().zip(&across) {
                let two = &line[*x..*x + 2];
                let (a, b) = ((two[0] & 0x00ff_00ff) * (256 - f) + (two[1] & 0x00ff_00ff) * f, (two[0] >> 8 & 0x00ff_00ff) * (256 - f) + (two[1] >> 8 & 0x00ff_00ff) * f);
                *p = ((a >> 8 & 0x00ff_00ff) | (b & 0xff00_ff00) | 0xff00_0000).to_le_bytes();
            }
        }
    }
}

// --- Depth

/// How far it is from its middle to the drop's own edge, and what it's like there, for every way out of it: by how far across it goes for each
/// unit it goes across and down together, the lower half first.
struct Drop(Box<[Side; WAYS * 2]>);

#[derive(Clone, Copy, Default)]
struct Side {
    /// How many times as big as it is it'd have to be for its edge to be a unit off.
    k: f32,
    /// How far round it that is, in stripes, in 65536ths of one light and one dark; and how light it is there, of 256.
    round: u16,
    light: u16,
}

const WAYS: usize = 1024;
/// How many stripes there are round it, a light one and a dark one each.
const STRIPES: f32 = 14.0;

impl Drop {
    /// The drop in the name, as big as it is in `cap` high letters.
    fn new(cap: f32) -> Drop {
        let run: Vec<P> = logo().drop.runs.first().cloned().unwrap_or_default().into_iter().map(|p| ((p.0 - DROP.0) * cap * FAT, (p.1 - DROP.1) * cap)).collect();
        let n = run.len().max(1);
        let long: Vec<f32> = (0..n).map(|i| (run[i], run[(i + 1) % n])).map(|(a, b)| (b.0 - a.0).hypot(b.1 - a.1)).collect();
        let all: f32 = long.iter().sum::<f32>().max(1e-3);
        let side = |i: usize| {
            // A place a unit off that way, both together.
            let x = (i % WAYS) as f32 / (WAYS - 1) as f32 * 2.0 - 1.0;
            let d = (x, if i < WAYS { 1.0 - x.abs() } else { x.abs() - 1.0 });
            let mut went = 0.0;
            for j in 0..n {
                let (a, b) = (run[j], run[(j + 1) % n]);
                let (ex, ey) = (b.0 - a.0, b.1 - a.1);
                let cross = d.0 * ey - d.1 * ex;
                if cross.abs() > 1e-6 {
                    let far = (a.0 * ey - a.1 * ex) / cross;
                    let on = (a.0 * d.1 - a.1 * d.0) / cross;
                    if far > 0.0 && (-1e-3..=1.001).contains(&on) {
                        // Which way its wall faces, in: and the light's up and to the left.
                        let l = ex.hypot(ey).max(1e-6);
                        let (nx, ny) = (ey / l, -ex / l);
                        let (nx, ny) = if nx * a.0 + ny * a.1 > 0.0 { (-nx, -ny) } else { (nx, ny) };
                        return (1.0 / far, (went + on * long[j]) / all, lit(nx, ny));
                    }
                }
                went += long[j];
            }
            (1.0, 0.0, 1.0)
        };
        let sides: Vec<(f32, f32, f32)> = (0..WAYS * 2).map(side).collect();
        // Smooth, but for the crease along its top.
        let top = WAYS + WAYS / 2;
        let mut out = Box::new([Side::default(); WAYS * 2]);
        for (i, side) in out.iter_mut().enumerate() {
            let half = i / WAYS * WAYS;
            let near = (i.saturating_sub(20).max(half)..(i + 21).min(half + WAYS)).filter(|j| i < WAYS || (*j < top) == (i < top));
            let n = near.clone().count().max(1) as f32;
            let light = near.map(|j| sides[j].2).sum::<f32>() / n;
            *side = Side { k: sides[i].0, round: stripe(sides[i].1), light: (light * 256.0).clamp(0.0, 256.0) as u16 };
        }
        Drop(out)
    }
}

/// How light a wall is that faces that way.
fn lit(nx: f32, ny: f32) -> f32 {
    0.84 - 0.05 * nx - 0.16 * ny
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Walls {
    Plain,
    Striped,
    Checkered,
}

/// How far round, 0 to 1, in 65536ths of a light stripe and a dark one.
fn stripe(round: f32) -> u16 {
    (round * STRIPES * 65536.0) as i32 as u16
}

/// How many places along them the letters' insides are painted at for each time bigger than they were they are there, and how many in all.
const FINE: f32 = 64.0;
const LONG: usize = 2048;

/// What the letters' insides are painted with, all the way along them: by how many times as big as they were they are there.
struct Bands {
    /// Each place's color; and what's in between, in stripes and in checks.
    dyes: [Box<[u32; LONG]>; 2],
    /// How much further round its stripes are there.
    twist: Box<[u16; LONG]>,
    walls: Walls,
}

impl Bands {
    /// `many` of them in `stops` (and `others`, where there's two of them), `came` of them past us already, as fine as a pixel is `unit`s.
    fn new([stops, others]: [Stops; 2], many: f32, came: f32, walls: Walls, twist: f32, unit: f32) -> Bands {
        const BEND: f32 = 0.30;
        let over = |i: usize| 1.0 / (1.0 + BEND * i as f32 / FINE);
        let of = |stops: Stops, on: f32| -> Box<[u32; LONG]> {
            let colors = dyes(stops, 0.0);
            let mut out = Box::new([0u32; LONG]);
            for (i, c) in out.iter_mut().enumerate() {
                let over = over(i);
                let step = (many * over + came + on).rem_euclid(1.0);
                // What a pixel there takes in of it, the drop's edge being some twenty units off.
                let wide = (many * BEND * over * over * unit / 20.0).clamp(1e-4, 0.5);
                let mut now = colors[(step * 255.0) as usize & 255];
                let near = (1.0 - step) / wide;
                if near < 1.0 {
                    now = over_f(colors[0], now, near);
                }
                let dim = 1.10 - 0.62 * over * over;
                *c = u32::from_le_bytes(now.map(|v| (f32::from(v) * dim).min(255.0) as u8));
            }
            out
        };
        let mut round = Box::new([0u16; LONG]);
        round.iter_mut().enumerate().for_each(|(i, r)| *r = stripe(twist * over(i)));
        let between = match walls {
            Walls::Plain => Box::new([0; LONG]),
            Walls::Striped => of(&[(0.0, PAGE), (1.0, PAGE)], 0.0),
            Walls::Checkered => of(others, 0.5),
        };
        Bands { dyes: [of(stops, 0.0), between], twist: round, walls }
    }

    /// At `place`, `round` its wall, where a stripe and the next are `sharp` pixels, as light as `light` (of 256).
    #[inline(always)]
    fn at(&self, place: usize, round: u16, sharp: f32, light: u32) -> [u8; 4] {
        let place = place & (LONG - 1);
        let c = self.dyes[0][place];
        if self.walls == Walls::Plain {
            return shaded(c, light).to_le_bytes();
        }
        let r = i32::from(round.wrapping_add(self.twist[place]) as i16).abs();
        // How far past the stripe's edge, in 256ths of a pixel.
        let edge = (((16384 - r) as f32 * sharp * (1.0 / 256.0)) as i32 + 128).clamp(0, 256) as u32;
        if edge == 0 {
            return shaded(c, light).to_le_bytes();
        }
        let other = self.dyes[1][place];
        if edge == 256 {
            return shaded(other, light).to_le_bytes();
        }
        let (a, b) = ((c & 0x00ff_00ff) * (256 - edge) + (other & 0x00ff_00ff) * edge, (c >> 8 & 0x00ff_00ff) * (256 - edge) + (other >> 8 & 0x00ff_00ff) * edge);
        shaded((a >> 8 & 0x00ff_00ff) | (b & 0xff00_ff00), light).to_le_bytes()
    }
}

/// `c`, `light` of 256 of it: two of its bytes at once, with room above each.
#[inline(always)]
fn shaded(c: u32, light: u32) -> u32 {
    (((c & 0x00ff_00ff) * light) >> 8 & 0x00ff_00ff) | (((c >> 8 & 0x00ff_00ff) * light) & 0xff00_ff00) | 0xff00_0000
}

#[inline(always)]
fn over_f(a: [u8; 4], b: [u8; 4], k: f32) -> [u8; 4] {
    over(a, b, (k * 255.0) as u8)
}

/// Inside the drop of `cap` high letters, about `eye`: from where they're `far` times as big as they were to where they're `near`.
fn inside(s: &mut Stage, drop: &Drop, cap: f32, bands: &Bands, eye: P, far: f32, near: f32) {
    let (w, k) = (s.w, 1.0 / s.k);
    // The drop's the same on either side of its middle, so half of each row's worked out, and is both.
    let mid = ((eye.0 * s.k).round().max(1.0) as usize).min(w - 1);
    // No further than it reaches: to either side, up to its point and down.
    let [side, up, down] = [0.14 * FAT, 0.285, 0.17].map(|far| (far * cap * near / k).min(1e5) as usize + 2);
    let half = mid.max(w - mid).min(side);
    let middle = (eye.1 / k) as usize;
    let mut spots = vec![(0u16, 0u16); half];
    let (first, last) = ((far * FINE) as u16, (near * FINE).min(65535.0) as u16);
    for (y, row) in s.pixels_mut().as_chunks_mut::<4>().0.chunks_exact_mut(w).enumerate().take(middle + down).skip(middle.saturating_sub(up)) {
        let dy = (y as f32 + 0.5) * k - eye.1;
        let from = if dy >= 0.0 { 0 } else { WAYS };
        let down = dy.abs() + 1e-3;
        for (j, spot) in spots.iter_mut().enumerate() {
            let dx = (j as f32 + 0.5) * k;
            let off = dx + down;
            let way = (dx / off * (WAYS / 2) as f32) as u16 & (WAYS / 2 - 1) as u16;
            *spot = (way, (off * drop.0[(from + WAYS / 2 + usize::from(way)) & (WAYS * 2 - 1)].k * FINE) as u16);
        }
        let (left, right) = row.split_at_mut(mid);
        let up = down / k;
        let paint = |p: &mut [u8; 4], j: usize, way: usize, place: u16| {
            if place > last || place < first {
                return;
            }
            let side = &drop.0[(from + way) & (WAYS * 2 - 1)];
            let c = bands.at(usize::from(place), side.round, (j as f32 + up) * (5.0 / STRIPES), u32::from(side.light));
            // Only a pixel's width of its far end is anything but all there.
            *p = if place > first + 16 {
                c
            } else {
                over_f(*p, c, ((f32::from(place) / FINE - far) / (side.k * k)).clamp(0.0, 1.0))
            };
        };
        for ((j, p), (way, place)) in left.iter_mut().rev().enumerate().zip(&spots) {
            paint(p, j, WAYS / 2 - 1 - usize::from(*way), *place);
        }
        for ((j, p), (way, place)) in right.iter_mut().enumerate().zip(&spots) {
            paint(p, j, WAYS / 2 + usize::from(*way), *place);
        }
    }
}

/// Where the foot of the program begins, for what it says to be in title safe.
const ZOOM: f32 = 392.0;

/// How often he has another go at it, in beats.
const EACH: u32 = 16;

/// Where the right side is once he's improved it.
const BEST: f32 = 604.0;

/// Where each side of it's been dragged to by the end of its `n`th go.
fn sides(seed: u32, n: u32) -> [f32; 4] {
    let mut out = PICTURE;
    for (i, side) in out.iter_mut().enumerate() {
        // The last time it was this one's turn.
        if let Some(when) = (n.saturating_sub(15)..=n).rev().find(|n| *n > 0 && turn(seed, *n) == i) {
            let k = chance(seed ^ 0x51de, when);
            *side = [lerp(41.0, 66.0, k), lerp(28.0, 56.0, k), lerp(568.0, 604.0, k), lerp(298.0, 332.0, k)][i];
        }
    }
    if right(seed, n) {
        out[2] = BEST;
    }
    out
}

/// Which side's turn it is: left, top, right, bottom.
fn turn(seed: u32, n: u32) -> usize {
    [2, 0, 3, 2, 0, 1][(chance(seed ^ 0x7a11, n) * 6.0) as usize % 6]
}

/// Whether this is the one time in a song it comes out right.
fn right(seed: u32, n: u32) -> bool {
    n % 64 == 3 + (chance(seed, 640) * 6.0) as u32
}

/// Where each side's got hold of: its middle.
fn grip(of: [f32; 4], side: usize) -> P {
    [(of[0], (of[1] + of[3]) / 2.0), ((of[0] + of[2]) / 2.0, of[1]), (of[2], (of[1] + of[3]) / 2.0), ((of[0] + of[2]) / 2.0, of[3])][side & 3]
}

/// The picture's sides, and what he's doing to them. He's at it every so many beats, but not while the pointer's wanted: it waits till he has it.
#[derive(Default)]
struct Sides {
    /// The play they're of and which go this is; and when they were last looked at.
    of: Option<(u32, u32)>,
    seen: f64,
    /// Whether he's still to get round to it; and when he began, if he's at it, and how they were then.
    due: bool,
    began: Option<f64>,
    from: [f32; 4],
    now: [f32; 4],
    /// Whether it's the right shape, for once.
    right: bool,
}

impl Sides {
    /// Where they are now, and where the pointer is with them; `busy` is whether anything else has it.
    fn moved(&mut self, air: &Air, busy: bool) -> P {
        let (n, t) = (air.cue.beat / EACH, air.cue.t);
        match self.of {
            Some((seed, was)) if seed == air.seed && (n == was || n == was + 1) && (0.0..3.0).contains(&(t - self.seen)) => self.due |= n != was,
            // The first that's seen of it, or a jump: it's as if he'd been at it all along.
            _ => {
                let into = f64::from(((air.cue.beat % EACH) as f32 + air.cue.far) * air.beat);
                let from = if n > 0 { sides(air.seed, n - 1) } else { PICTURE };
                *self = Sides { began: (n > 0).then_some(t - into), from, now: from, ..Sides::default() };
            }
        }
        (self.of, self.seen) = (Some((air.seed, n)), t);
        if busy {
            // He's let go of it where it was.
            self.began = None;
        } else if self.due {
            (self.due, self.began, self.from) = (false, Some(t), self.now);
        }
        self.right &= self.began.is_some();
        let Some(began) = self.began else { return PARK };
        let f = (t - began) as f32 * 30.0;
        let from = self.from;
        if right(air.seed, n) {
            // In to where it's just as it was made; a bar of that; and then he improves it.
            let good = [from[0], from[1], from[0] + (from[3] - from[1]) * 4.0 / 3.0, from[3]];
            let bar = (4.0 * air.beat * 30.0).clamp(20.0, 120.0);
            let more = f - 28.0 - bar;
            self.now = good;
            if more < 0.0 {
                let k = smooth(span(jerky(f), 14.0, 12.0));
                self.now[2] = lerp(from[2], good[2], k);
                self.right = k >= 1.0;
                return Hand::at(-1.0, PARK).reach(0.0, grip(from, 2), 1.0).go(14.0, 26.0, grip(good, 2)).is(f);
            }
            let best = [from[0], from[1], BEST, from[3]];
            self.now[2] = lerp(good[2], best[2], smooth(span(jerky(more), 0.0, 10.0)));
            self.right = false;
            if more > 24.0 {
                self.began = None;
            }
            return Hand::at(-1.0, grip(good, 2)).go(0.0, 10.0, grip(best, 2)).go(14.0, 22.0, PARK).is(more);
        }
        let side = turn(air.seed, n);
        let mut to = from;
        to[side] = sides(air.seed, n)[side];
        let k = smooth(span(jerky(f), 14.0, 10.0));
        self.now = std::array::from_fn(|i| lerp(from[i], to[i], k));
        if f > 38.0 {
            self.began = None;
        }
        Hand::at(-1.0, PARK).reach(0.0, grip(from, side), 1.0).go(14.0, 24.0, grip(to, side)).go(28.0, 36.0, PARK).is(f)
    }
}

/// Which of the things he says it is that it's paused.
const PAUSE: u32 = 3;
/// How big a name it is that it's corrected to.
const GUESS: P = (380.0, 138.0);

/// Something said in word art, kept as a picture while it's up: what it says, for which play and as which of the things he says; where the picture
/// goes about its middle; and half as wide as its letters are. It's made a part at a time, for no one picture to have to wait for all of it.
struct Title {
    says: String,
    of: (u32, u32),
    art: Art,
    stops: Stops<'static>,
    /// How many of its parts are done; and how it looks on black, and on white.
    done: u8,
    on: [Vec<[u8; 4]>; 2],
    sheet: Option<Sheet>,
    at: [f32; 4],
    half: f32,
}

impl Title {
    fn new(says: &str, of: (u32, u32), art: Art, stops: Stops<'static>) -> Title {
        let round = [art.white.bounds(), art.line.bounds(), art.shade.bounds()];
        let far = |i: usize, most: bool| round.iter().map(|b| b[i]).fold(0.0, |a: f32, b| if most { a.max(b) } else { a.min(b) });
        let (l, t) = (far(0, false).max(-400.0).floor() - 2.0, far(1, false).max(-200.0).floor() - 2.0);
        let (w, h) = (((far(2, true) - l).ceil() + 2.0).clamp(8.0, 800.0), ((far(3, true) - t).ceil() + 2.0).clamp(8.0, 480.0));
        let half = ((art.hull[2] - art.hull[0]) / 2.0).clamp(0.0, 400.0);
        Title { says: says.to_string(), of, art, stops, done: 0, on: [Vec::new(), Vec::new()], sheet: None, at: [l, t, w, h], half }
    }

    /// The next part of making it. Its shape was the first, and enough for one picture.
    fn on_with_it(&mut self) {
        let [l, t, w, h] = self.at;
        let (w, h) = (w as usize, h as usize);
        match self.done {
            1 | 2 => {
                let mut s = Stage::new(w, h);
                let unit = 1.0 / s.k;
                s.ground(if self.done == 1 { INK } else { PAGE });
                self.art.draw(&mut s, &Map([unit, 0.0, -l * unit, 0.0, unit, -t * unit]), self.stops);
                self.on[usize::from(self.done) - 1] = s.pixels().as_chunks::<4>().0.to_vec();
            }
            3 => {
                // How much of it there is anywhere is how alike they are there.
                let [black, white] = std::mem::take(&mut self.on);
                self.sheet = Some(Sheet::new(w, h, |x, y| {
                    let (b, w) = (black[y * w + x], white[y * w + x]);
                    let a = 1.0 - (0..3).map(|i| w[i].saturating_sub(b[i])).max().map_or(0.0, |v| f32::from(v) / 255.0);
                    let of = |v: u8| (f32::from(v) / a.max(1e-3)).min(255.0) as u8;
                    ([of(b[2]), of(b[1]), of(b[0])], a)
                }));
            }
            _ => {}
        }
        self.done = (self.done + 1).min(4);
    }

    fn draw(&mut self, s: &mut Stage, (x, y): P) {
        while self.done < 4 {
            self.on_with_it();
        }
        if let Some(sheet) = &self.sheet {
            s.sheet(sheet, self.at, &Map::shift(x.round(), y.round()), How::Over, 1.0);
        }
    }
}

/// What the trumpet's saying.
struct Said {
    text: String,
    /// The same in its lines, and how tall their capitals are.
    lines: Vec<Rc<Word>>,
    cap: f32,
    /// How many faces he's making it out to be from, once he's begun; which of them he's at, from 1; and from where to where its tail's going.
    whose: Option<usize>,
    leg: usize,
    from: P,
    to: P,
}

pub(in super::super) struct Stobbs {
    hand: Pointer,
    name: Option<Art>,
    trail: Trail,
    drop: Option<Drop>,
    trumpet: Trumpet,
    /// What's in word art now; and what's over everything while it's paused.
    titles: [Option<Title>; 2],
    /// The name as it is in the corner.
    small_name: Option<Art>,
    /// What's seen of the video through the far end of the name.
    hole: Vec<[u8; 4]>,
    said: Option<Said>,
    paper: Paper,
    sides: Sides,
}

pub(in super::super) fn new() -> Stobbs {
    Stobbs { hand: Pointer::new(), name: None, trail: Trail::default(), drop: None, trumpet: Trumpet::new(), titles: [None, None], small_name: None, hole: Vec::new(), said: None, paper: Paper::default(), sides: Sides::default() }
}

fn name_of(small: bool) -> Art {
    if small { name(460.0, 0.0, 9.0) } else { name(NAME, 2.4, 3.6) }
}

/// Where the name's middle goes: on a set it's bigger, so higher.
fn home(small: bool) -> P {
    if small { (320.0, 190.0) } else { HOME }
}

/// The box round the name, where its middle is.
fn round_it((x, y): P) -> [f32; 4] {
    [x - 194.0, y - 78.0, x + 194.0, y + 118.0]
}

impl Stobbs {
    /// The pointer, for an ident: but the song's lines have it first.
    fn arrow(&mut self, s: &mut Stage, at: P) {
        if (self.hand.now | self.hand.before) & CREDITS == 0 {
            self.hand.draw(s, at);
        }
    }

    /// The name where it goes, over the next video, and with its handles while it's still `chosen`.
    fn finished(&mut self, s: &mut Stage, stops: Stops, chosen: bool, air: &Air) {
        self.name_there(s, stops, chosen, Some(air));
    }

    /// The same, with its line flat where there's nothing to go by.
    fn name_there(&mut self, s: &mut Stage, stops: Stops, chosen: bool, air: Option<&Air>) {
        let small = s.small();
        let art = self.name.get_or_insert_with(|| name_of(small));
        let at = home(small);
        let (m, y) = (Map::shift(at.0, at.1), at.1 + UNDER);
        if small {
            art.draw(s, &m, stops);
            return;
        }
        s.fill(&art.shade, &m, SHADE);
        match air {
            Some(air) => Wrong { x0: HOME.0 - NAME / 2.0, x1: HOME.0 + NAME / 2.0, y, teeth: 20, thick: 5.0, low: 6.0, high: 34.0, white: 3.5 }.draw(s, air),
            None => {
                block(s, [HOME.0 - NAME / 2.0 - 3.0, y - 6.0, HOME.0 + NAME / 2.0 + 3.0, y + 6.0], PAGE);
                block(s, [HOME.0 - NAME / 2.0, y - 2.5, HOME.0 + NAME / 2.0, y + 2.5], RED);
            }
        }
        art.stand(s, &m, stops);
        if chosen {
            dashes(s, round_it(HOME));
            handles(s, round_it(HOME));
        }
    }

    fn still_there(&mut self, s: &mut Stage, t: f32, from: P, air: &Air) {
        const CUT: f32 = 48.0;
        let f = t * 30.0 + CUT;
        let (w, h, k) = (s.w, s.h, s.k);
        let start = (166.0, 92.0);
        let gap = if s.small() { 40.0 } else { 10.0 };
        // What's dragged over everything: the name nearly always.
        let what = if s.small() { 0 } else { [0, 0, 0, 1, 2][(air.chance(3) * 5.0) as usize % 5] };
        if self.trail.of != Some((air.seed, w)) {
            let gap = if s.small() { gap } else { [13.0, 15.0, 17.0, 20.0, 24.0][(air.chance(2) * 5.0) as usize % 5] };
            let mut route = walked(&[start, (300.0, 60.0), (440.0, 130.0), (330.0, 226.0), (190.0, 170.0), (150.0, 90.0)], gap);
            let a = route.len();
            let shake = |n: u32| (chance(air.seed, 30 + n) - 0.5) * 22.0;
            let there = colored_in((air.chance(1) * 4.0) as usize % 4, shake);
            route.extend(walked(&there, gap));
            let b = route.len();
            let last = *route.last().unwrap_or(&HOME);
            // Once more round on top of all that, from whichever side he's ended up on.
            let (side, up, big) = (if last.0 < 320.0 { 1.0 } else { -1.0 }, if air.chance(5) < 0.5 { 1.0 } else { -1.0 }, lerp(0.75, 1.2, air.chance(6)));
            let again = [(-170.0, 90.0), (-140.0, -110.0), (110.0, -130.0), (180.0, 30.0), (40.0, 104.0), (-20.0, 44.0)].map(|(x, y)| (HOME.0 + x * side * big, HOME.1 + y * up * big));
            route.extend(walked(&std::iter::once(last).chain(again).chain([HOME]).collect::<Vec<_>>(), gap));
            let c = route.len();
            let far = |i: usize| ((i as f32 - (c - 1) as f32) * gap / 600.0).rem_euclid(1.0);
            let art = match what {
                1 => {
                    let motto = t::MOTTO.t();
                    let two: Vec<&str> = motto.split_whitespace().collect();
                    Art::new(bent(&two, 350.0, 164.0, Bend::Inflate), 1.4, 1.9, 60.0)
                }
                2 => Art::new(self.trumpet.all.moved(&Map([3.9, 0.0, 0.0, 0.0, 2.9, 0.0])), 1.4, 1.9, 60.0),
                _ if s.small() => name_of(true),
                _ => name(NAME, 1.4, 1.9),
            };
            self.trail = Trail { of: Some((air.seed, w)), route, marks: [a, b, c], turns: (0..c).map(far).collect(), stamp: Some(Stamp::new(&art, s)), ..Trail::default() };
        }
        // Once in a while the last few of them never go.
        let stays = if air.chance(4) < 1.0 / 12.0 { 0.93 } else { 1.0 };
        let [a, b, c] = self.trail.marks.map(|n| n as f32);
        let n = if f < 24.0 { a * smooth(span(f, 12.0, 9.0)) } else if f < 45.5 { lerp(a, b, span(f, 24.0, 21.0)) } else { lerp(b, c, smooth(span(f, 45.5, 15.0))) };
        let n = (n as usize).min(self.trail.route.len() - 1);
        let gone = c * stays * [(64.0, 0.0), (66.0, 0.04), (69.0, 0.30), (71.0, 0.36), (75.0, 0.72), (77.0, 0.78), (80.0, 1.0)].windows(2).fold(0.0, |g, p| if f >= p[0].0 { lerp(p[0].1, p[1].1, span(f, p[0].0, p[1].0 - p[0].0)) } else { g });
        if gone < c - 0.5 {
            self.trail.up_to(n + 1, w, h, k);
            self.trail.lay(s, gone as usize, (45.0..64.5).contains(&f));
        } else {
            // Megabytes of it, for one ident: they go with it.
            (self.trail.px, self.trail.from) = (Vec::new(), Vec::new());
        }
        let grab = (12.0, 26.0);
        let now = self.trail.route[n];
        let end = self.ident(0).after * 30.0 + CUT;
        // The last of them, whatever they were, is the name.
        if (61.0..80.0).contains(&f) {
            let (small, at) = (s.small(), home(s.small()));
            self.name.get_or_insert_with(|| name_of(small)).draw(s, &Map::shift(at.0, at.1), SUNSET);
        }
        if f >= 80.0 {
            self.finished(s, SUNSET, f < end - 8.0, air);
        } else if !s.small() {
            dashes(s, round_it(now));
            if f < 12.0 {
                handles(s, round_it(now));
            }
        }
        let hand = if f < 12.0 { Hand::at(-4.0, from).reach(0.0, (start.0 + grab.0, start.1 + grab.1), 1.0).is(f) } else if f < 82.0 { (now.0 + grab.0, now.1 + grab.1) } else { Hand::at(82.0, (HOME.0 + grab.0, HOME.1 + grab.1)).go(83.0, 91.0, AWAY).go(end - 7.0, end, park(s.small())).is(f) };
        if (61.0..80.0).contains(&f) && !s.small() { self.hand.wait(s, hand) } else { self.arrow(s, hand) }
    }

    fn depth(&mut self, s: &mut Stage, t: f32, came: P, air: &Air) {
        const CUT: f32 = 44.0;
        let f = t * 30.0 + CUT;
        let small = s.small();
        let cap = if small { 460.0 } else { NAME } / WIDE / FAT;
        let home = home(small);
        // The drop's place in it, from its middle.
        let eye = ((DROP.0 - WIDE / 2.0) * cap * FAT, (DROP.1 - 0.5) * cap);
        let end = self.ident(1).after * 30.0 + CUT;
        let stops = if air.chance(11) < 0.6 { SUNSET } else { LAGOON };
        let knob = (home.0 + (WIDE / 2.0 * cap * FAT) + 30.0, home.1 + 4.0);
        let mid = s.middle();
        let hand = if f < 34.0 { Hand::at(-3.0, came).reach(2.0, knob, if air.chance(12) < 0.5 { 1.0 } else { -1.0 }).go(15.0, 34.0, mid) } else { Hand::at(34.0, mid).go(62.0, 74.0, knob).go(82.0, 88.0, AWAY).go(end - 7.0, end, park(small)) };
        let j = jerky(f);
        // How far it's pulled out: 1 for all the way past us. Once in a while it isn't quite put back, till he sees.
        let short = air.chance(16) < 1.0 / 12.0;
        let back = if short { 0.84 * smooth(span(j, 62.0, 10.0)) + 0.16 * smooth(span(f, 78.0, 3.0)) } else { smooth(span(j, 62.0, 12.0)) };
        let out = smooth(span(j, 15.0, 19.0)) * (1.0 - back);
        if out <= 0.0 {
            self.finished(s, stops, f < end - 8.0, air);
            if f < end - 8.0 && !small {
                diamond(s, knob);
            }
            self.arrow(s, hand.is(f));
            return;
        }
        let at = (lerp(home.0 + eye.0, mid.0, out), lerp(home.1 + eye.1, mid.1, out));
        self.peep(s, mid, self.ident(1).covered(t));
        let near = 1.0 / (1.0 - out).max(1e-3);
        let far = 1.0 / (1.0 + 2.4 * out);
        let beats = (air.cue.beat % 64) as f32 + smooth(air.cue.far * 1.4);
        let walls = if small { Walls::Plain } else { [Walls::Plain, Walls::Striped, Walls::Checkered][(air.chance(14) * 3.0) as usize % 3] };
        let many = if small { 4.0 } else { 5.0 + (air.chance(13) * 6.0).floor() };
        let bands = Bands::new([stops, if stops == SUNSET { LAGOON } else { SUNSET }], many, out * 2.0 + beats, walls, [0.0, 0.125, 0.25][(air.chance(15) * 3.0) as usize % 3], 1.0 / s.k);
        let unit = 1.0 / s.k;
        let own = |p: P| ((p.0 - DROP.0) * cap * FAT, (p.1 - DROP.1) * cap);
        // Past that the first letter's in front of all of the picture.
        if near < 8.5 {
            // The walls of the other two that face us, back to where the letters end.
            for run in logo().letters[1..].iter().flat_map(|l| &l.runs) {
                let area: f32 = (0..run.len()).map(|i| (run[i], run[(i + 1) % run.len()])).map(|(a, b)| a.0 * b.1 - b.0 * a.1).sum();
                for i in 0..run.len() {
                    let (a, b) = (own(run[i]), own(run[(i + 1) % run.len()]));
                    let (ex, ey) = (b.0 - a.0, b.1 - a.1);
                    let l = ex.hypot(ey);
                    if l < 1e-3 {
                        continue;
                    }
                    let (nx, ny) = (ey / l * area.signum(), -ex / l * area.signum());
                    let off = a.0 * nx + a.1 * ny;
                    if off > -2.0 {
                        continue;
                    }
                    // What's nearer our middle is in front of all of it but its nearest part.
                    let (x, before) = (run[i].0.max(run[(i + 1) % run.len()].0), if run[i].0 > 1.7 { 1.65 } else { 1.16 });
                    let far = if x > 1.2 { far.max(near * (before - DROP.0) / (x - DROP.0)) } else { far };
                    // And close to, the first letter's in front of nearly all there is.
                    let far = if near > 5.0 { far.max(near * 0.35) } else { far };
                    let to = |p: P, k: f32| (at.0 + p.0 * k, at.1 + p.1 * k);
                    let light = ((lit(nx, ny) * 256.0) as u32).min(256);
                    let wall = Path::of(vec![to(a, far), to(b, far), to(b, near), to(a, near)]);
                    // How big it is there, and how far along the wall from where it starts, both from how far off that is.
                    let (bx, by) = (nx / off, ny / off);
                    let (ex, ey) = (ex / l / 140.0, ey / l / 140.0);
                    let from = a.0 * ex + a.1 * ey;
                    let sharp = 140.0 / STRIPES / unit;
                    s.each(&wall, &Map::ID, How::Over, |x, y| {
                        let (dx, dy) = (x - at.0, y - at.1);
                        let big = (dx * bx + dy * by).max(1e-3);
                        let on = (dx * ex + dy * ey) / big - from;
                        let [b, g, r, _] = bands.at((big * FINE) as usize, stripe(on), sharp * big, light);
                        ([r, g, b], 1.0)
                    });
                }
            }
        }
        let drop = self.drop.get_or_insert_with(|| Drop::new(cap));
        inside(s, drop, cap, &bands, at, far, near * 1.03);
        // And past this we're through the drop.
        if near < 30.0 {
            let art = self.name.get_or_insert_with(|| name_of(small));
            let m = Map([near, 0.0, at.0 - eye.0 * near, 0.0, near, at.1 - eye.1 * near]);
            let [l, _, r, _] = art.hull;
            s.fill(&art.line, &m, BLUE);
            s.fill(&art.face, &m, Paint::Along(m.at((l, 0.0)), m.at((r, 0.0)), stops));
        }
        let hand = hand.is(f);
        if !small {
            diamond(s, hand);
        }
        self.arrow(s, hand);
    }

    /// What little of the video's at the far end while there's none under it: as it was a moment ago.
    fn peep(&mut self, s: &mut Stage, at: P, covered: bool) {
        const HALF: usize = 12;
        let (x, y) = ((at.0 * s.k) as usize, (at.1 * s.k) as usize);
        let (w, h) = (s.w, s.h);
        if x < HALF || y < HALF || x + HALF > w || y + HALF > h {
            return;
        }
        let px = s.pixels_mut().as_chunks_mut::<4>().0;
        if !covered {
            self.hole.clear();
            (0..HALF * 2).for_each(|row| self.hole.extend_from_slice(&px[(y - HALF + row) * w + x - HALF..][..HALF * 2]));
        } else {
            self.hole.resize(HALF * HALF * 4, [BLUE[2], BLUE[1], BLUE[0], 255]);
            (0..HALF * 2).for_each(|row| px[(y - HALF + row) * w + x - HALF..][..HALF * 2].copy_from_slice(&self.hole[row * HALF * 2..][..HALF * 2]));
        }
    }

    fn spelling(&mut self, s: &mut Stage, t: f32, came: P, air: &Air) {
        const CUT: f32 = 40.0;
        let f = t * 30.0 + CUT;
        let small = s.small();
        let end = self.ident(2).after * 30.0 + CUT;
        let typed = ["pH1", "PH1", "ph1"][(air.chance(21) * 3.0) as usize % 3];
        let guess = [&t::STOBBS_GUESS_1, &t::STOBBS_GUESS_2, &t::STOBBS_GUESS_3][(air.chance(22) * 3.0) as usize % 3].t();
        let took = air.chance(23) < 1.0 / 12.0 && !small;
        // Where the pointer goes: the zoom, along it, to what's wrong, and what to do about it.
        let (from, to) = if small { ((360.0, 350.0), (530.0, 350.0)) } else { ((424.0, ZOOM + 24.0), (568.0, ZOOM + 24.0)) };
        let menu = Menu::new((226.0, 180.0), &[guess, t::STOBBS_IGNORE.t(), t::STOBBS_ADD.t()]);
        let hand = Hand::at(-2.0, came).reach(3.0, from, -1.0).go(15.0, 31.0, to).go(33.0, 42.0, menu.at).go(52.0, 58.0, menu.pick(if took { 0 } else { 1 })).go(90.0, 98.0, AWAY).go(end - 8.0, end - 1.0, park(small));
        if f < 3.0 {
            self.arrow(s, hand.is(f));
            return;
        }
        if f >= 72.0 {
            self.corrected(s, guess, took && f < 90.0, f, end, air);
            self.arrow(s, hand.is(f));
            return;
        }
        if took && f > 40.0 {
            self.titled(guess, GUESS, air.seed, 4, SUNSET).on_with_it();
        }
        s.ground(PAGE);
        // The page, from as it is to sixty-four times that, about one of the teeth.
        let zoom = 64.0f32.powf(smooth(span(jerky(f), 15.0, 16.0)));
        let k = zoom.ln() / 64.0f32.ln();
        let (left, top, cap) = if small { (60.0, 60.0, 70.0) } else { (66.0, 56.0, 44.0) };
        let set = word(&PLAIN, typed, 0.0);
        let letters = ((f - 4.0) / 2.0).floor().clamp(0.0, set.letters.len() as f32) as usize;
        let wide = set.letters.get(..letters).and_then(|l| l.last()).map_or(0.0, |l| l.x + l.wide) * cap;
        // As wide as a tooth is, before.
        let tooth = 2.5;
        let line = top + cap * if small { 1.34 } else { 1.3 };
        // Past the foot of the first letter, which would be as big as a house.
        let about = (if small { left + cap * 1.6 } else { left + tooth * (11.0 + (air.chance(24) * 3.0).floor()) }, line);
        // The middle of what there is of the page.
        let half = if small { 240.0 } else { ZOOM / 2.0 };
        let mid = (lerp(about.0, 320.0, smooth(k * 1.4)), lerp(about.1, half, smooth(k * 1.4)));
        let m = Map([zoom, 0.0, mid.0 - about.0 * zoom, 0.0, zoom, mid.1 - about.1 * zoom]);
        for l in &set.letters[..letters] {
            s.fill(&l.path, &Map([cap, 0.0, left + l.x * cap, 0.0, cap, top]).then(m), INK);
        }
        let flat = smooth(span(f, 62.0, 4.0));
        if k > 0.55 {
            // How thick it is, before.
            const THICK: f32 = 2.3;
            // The eight arms of it there's room for, each as its band is.
            let much = smooth(span(k, 0.55, 0.45)) * (1.0 - flat);
            let points: Vec<P> = (0..=10usize)
                .map(|i| {
                    let band = air.cue.bands[i.min(8).saturating_sub(1)];
                    let far = lerp(120.0, 430.0, (band * (0.45 + 0.6 * air.cue.kick.max(air.cue.snap * 0.7))).clamp(0.0, 1.0));
                    let far = lerp(tooth * 0.75 * zoom, far, much) * (1.0 - flat);
                    (mid.0 + (i as f32 - 5.0) * tooth / 2.0 * zoom, mid.1 + if i % 2 == 0 { far } else { -far } / 2.0)
                })
                .collect();
            let shrunk = span(f, 66.0, 6.0);
            if shrunk <= 0.0 {
                s.fill(&stripes(&points, lerp(1.5, THICK, much) * zoom), &Map::ID, RED);
            } else {
                // One flat bar, and down to the line it'll be.
                let to = if small { [25.0, 412.0, 615.0, 427.0] } else { [HOME.0 - NAME / 2.0, HOME.1 + UNDER - 2.5, HOME.0 + NAME / 2.0, HOME.1 + UNDER + 2.5] };
                let of: [f32; 4] = std::array::from_fn(|i| lerp([-10.0, half - THICK * 32.0, 650.0, half + THICK * 32.0][i], to[i], smooth(shrunk)));
                s.fill(&Path::rect(of[0], of[1], of[2] - of[0], of[3] - of[1]), &Map::ID, RED);
            }
        } else if wide > 0.0 {
            let n = (wide / tooth * 2.0) as usize;
            let points: Vec<P> = (0..=n).map(|i| (left + i as f32 * tooth / 2.0, line + if i % 2 == 0 { 1.0 } else { -1.0 })).collect();
            s.fill(&joined(&points, if small { 5.0 } else { 1.4 }), &m, RED);
        }
        // Where the next letter would go.
        if (f / 16.0).fract() < 0.6 && k < 0.5 {
            s.fill(&Path::rect(left + wide + 3.0, top - 3.0, if small { 6.0 } else { 1.6 }, cap + 7.0), &m, INK);
        }
        if !small {
            self.zoomer(s, (from.0, to.0), if f < 15.0 { from.0 } else { hand.is(f.min(31.0)).0.clamp(from.0, to.0) }, zoom);
            if (43.0..62.0).contains(&f) {
                menu.draw(s, (f > 52.0).then(|| hand.is(f)));
            }
        }
        self.arrow(s, hand.is(f));
    }

    /// The name as the page has it corrected: as somebody else's, till he puts it back; and the line, flat till a beat.
    fn corrected(&mut self, s: &mut Stage, guess: &str, took: bool, f: f32, end: f32, air: &Air) {
        if took {
            self.titled(guess, GUESS, air.seed, 4, SUNSET).draw(s, HOME);
            dashes(s, round_it(HOME));
            handles(s, round_it(HOME));
            return;
        }
        let beats = (air.cue.beat % 4096) as f32 + air.cue.far;
        let since = (f - 78.0) / 30.0 / air.beat.max(0.1);
        let again = since > 0.0 && beats.floor() > (beats - since).floor();
        self.name_there(s, SUNSET, f < end - 8.0, again.then_some(air));
    }

    /// The foot of the program, with the zoom on its right: how far along it he's got, and what that comes to. It goes on down off the picture.
    fn zoomer(&self, s: &mut Stage, (from, to): (f32, f32), at: f32, zoom: f32) {
        block(s, [0.0, ZOOM, 640.0, 480.0], FACE);
        block(s, [0.0, ZOOM, 640.0, ZOOM + 2.0], PAGE);
        for of in [[8.0, ZOOM + 10.0, 292.0, ZOOM + 48.0], [300.0, ZOOM + 10.0, 400.0, ZOOM + 48.0]] {
            sunk(s, of);
        }
        block(s, [from - 8.0, ZOOM + 27.0, to + 8.0, ZOOM + 31.0], DULL);
        block(s, [from - 8.0, ZOOM + 29.0, to + 8.0, ZOOM + 31.0], PAGE);
        raised(s, [at.round() - 7.0, ZOOM + 14.0, at.round() + 7.0, ZOOM + 44.0]);
        let set = word(&PLAIN, &format!("{}%", (zoom * 100.0).round()), 0.0);
        s.say(&set, (392.0 - set.wide * LARGE, ZOOM + 20.0), LARGE, Set::Left, INK);
    }

    fn all_of_them(&mut self, s: &mut Stage, t: f32, came: P, air: &Air) {
        const CUT: f32 = 33.0;
        let f = t * 30.0 + CUT;
        let small = s.small();
        let (across, down) = if small { (4usize, 4usize) } else { [(4, 4), (4, 4), (5, 4), (8, 6)][(air.chance(31) * 4.0) as usize % 4] };
        let (w, h) = (s.wide() / across as f32, 480.0 / down as f32);
        let first = (air.chance(32) * 16.0) as usize;
        let way = |i: usize| Way::ALL[(i + first) % 16];
        // One of those round the edge, where nothing's in front of it.
        let edge: Vec<usize> = (0..across * down).filter(|i| i % across == 0 || i % across == across - 1 || i / across == 0).collect();
        let which = (air.chance(33) * edge.len() as f32) as usize;
        let stuck = edge[which % edge.len()];
        // Once in a while there's another that he hasn't seen.
        let unseen = edge[(which + 1 + (air.chance(35) * (edge.len() - 1) as f32) as usize) % edge.len()];
        let unseen = |i: usize| i == unseen && air.chance(36) < 1.0 / 12.0;
        let place = |i: usize| ((i % across) as f32 * w, (i / across) as f32 * h);
        // Each of the four times, one after another as they come in the alphabet: how far it's got.
        let late = |i: usize| i as f32 * 4.0 / (across * down) as f32;
        let run = |i: usize, from: f32, long: f32| span(f, from + late(i), long);
        let halfway = |i: usize| if f < 37.0 { 0.5 * run(i, 23.0, 4.0) } else { 0.5 + 0.5 * run(i, 37.0, 4.0) };
        // No two of them alike: one fill goes from corner to corner, and the other across it.
        let part = |i: usize| ((i % across) as f32 / (across - 1) as f32, (i / across) as f32 / (down - 1) as f32);
        let warm = |i: usize| along(SUNSET, part(i).0 * 0.64 + part(i).1 * 0.36);
        let cool = |i: usize| along(LAGOON, part(i).1 * 0.60 + (1.0 - part(i).0) * 0.32);
        let mut hand = Hand::at(-1.0, came).go(0.0, 2.0, (6.0, 6.0)).go(2.5, 11.5, (628.0, 468.0)).go(13.0, 24.0, (560.0, 380.0));
        let to = place(stuck);
        let to = (to.0 + w * 0.5, to.1 + h * 0.5);
        hand = hand.reach(67.0, to, if air.chance(34) < 0.5 { 1.0 } else { -1.0 }).go(85.0, 90.0, AWAY).go(90.0, 96.0, park(small));
        let at = hand.is(f);
        let lines = |s: &mut Stage, c: Rgb| {
            (1..across).for_each(|i| block(s, [(i as f32 * w).round(), 0.0, (i as f32 * w).round() + 1.0, 480.0], c));
            (1..down).for_each(|i| block(s, [0.0, (i as f32 * h).round(), 640.0, (i as f32 * h).round() + 1.0], c));
        };
        if f < 12.0 {
            if !small && f >= 2.5 {
                dashes(s, [6.0, 6.0, at.0.max(8.0), at.1.max(8.0)]);
            }
        } else if f < 21.5 {
            for i in 0..across * down {
                let m = Map::shift(place(i).0, place(i).1);
                s.fill(&way(i).shows(run(i, 12.0, 5.0), w, h), &m, warm(i));
            }
            if !small {
                lines(s, INK);
            }
        } else if f < 44.0 {
            for i in 0..across * down {
                let (x, y) = place(i);
                block(s, [x, y, x + w, y + h], warm(i));
                s.fill(&way(i).shows(halfway(i), w, h), &Map::shift(x, y), cool(i));
            }
        } else if f < 57.0 {
            s.ground(PAGE);
            self.name_there(s, SUNSET, false, None);
            for i in 0..across * down {
                let k = if i == stuck || unseen(i) { 0.0 } else { run(i, 45.0, 6.0) };
                if k < 1.0 {
                    s.fill(&way(i).hides(k, w, h), &Map::shift(place(i).0, place(i).1), cool(i));
                }
            }
        } else {
            for i in 0..across * down {
                let k = if i == stuck { span(f, 80.0, 5.0) } else if unseen(i) { if f < 90.0 { 0.0 } else { 1.0 } } else { run(i, 57.0, 6.0) };
                if k < 1.0 {
                    s.fill(&way(i).hides(k, w, h), &Map::shift(place(i).0, place(i).1), if i == stuck || unseen(i) { cool(i) } else { PAGE });
                }
            }
            self.name_there(s, SUNSET, (64.0..90.0).contains(&f), (f > 64.0).then_some(air));
        }
        self.arrow(s, at);
    }

    /// `text` in word art, no bigger than `wide` by `tall`, bent as this play has it; `which` of the things he says it is.
    fn titled(&mut self, text: &str, (wide, tall): P, seed: u32, which: u32, stops: Stops<'static>) -> &mut Title {
        let of = (seed, which);
        let fresh = |says: &str| {
            let long = says.chars().count();
            let pick = |of: &[Bend]| of[(chance(seed, 700 + which) * of.len() as f32) as usize % of.len()];
            let bend = if long <= 14 { pick(&[Bend::Arch, Bend::Chevron, Bend::Fade, Bend::Inflate, Bend::Slant, Bend::Wave]) } else if long <= 24 { pick(&[Bend::Fade, Bend::Slant, Bend::Wave, Bend::Inflate]) } else { pick(&[Bend::Straight, Bend::Fade, Bend::Inflate]) };
            // In two lines, where there's too much of it: as near one length as they go.
            let words: Vec<&str> = says.split_whitespace().collect();
            let all = words.join(" ");
            let half = (1..words.len()).map(|n| (words[..n].join(" "), words[n..].join(" "))).min_by_key(|(a, b)| a.chars().count().max(b.chars().count()));
            let lines: Vec<String> = match half.filter(|_| long > 24) {
                Some((a, b)) => vec![a, b],
                None => vec![all],
            }
            .into_iter()
            .map(|l| if l.chars().count() > 44 { l.chars().take(43).chain(['…']).collect() } else { l })
            .collect();
            let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
            let own = lines.iter().map(|l| word(cast_for(l, &BIG), l, 0.02).wide).fold(0.0, f32::max) * tall / lines.len() as f32 * FAT;
            let thin = if tall > 100.0 { (2.0, 3.0) } else if lines.len() > 1 { (0.9, 0.0) } else { (1.2, 0.0) };
            let art = Art::new(bent(&lines, own.clamp(tall * 2.6, wide.max(tall * 2.6)), tall, bend), thin.0, thin.1, tall * 0.44);
            Title::new(says, of, art, stops)
        };
        let kept = &mut self.titles[usize::from(which == PAUSE)];
        let known = kept.take().filter(|t| t.of == of && t.says == text);
        kept.insert(known.unwrap_or_else(|| fresh(text)))
    }
}

/// What something says, in the yellow it's said in, with its tail out to `tip`.
fn balloon(s: &mut Stage, [l, t, r, b]: [f32; 4], tip: P) {
    let mid = (tip.0.clamp(l + 40.0, r - 40.0), (t + b) / 2.0);
    let far = (tip.0 - mid.0).hypot(tip.1 - mid.1).max(1.0);
    let (nx, ny) = (-(tip.1 - mid.1) / far * 13.0, (tip.0 - mid.0) / far * 13.0);
    let tail = Path::of(vec![(mid.0 + nx, mid.1 + ny), tip, (mid.0 - nx, mid.1 - ny)]);
    let body = Path::round(l, t, r - l, b - t, 16.0);
    s.fill(&stroke(&tail, 2.0), &Map::ID, INK);
    s.fill(&Path::round(l - 2.0, t - 2.0, r - l + 4.0, b - t + 4.0, 18.0), &Map::ID, INK);
    s.fill(&tail, &Map::ID, NOTE);
    s.fill(&body, &Map::ID, NOTE);
}

impl House for Stobbs {
    fn ident(&self, n: usize) -> Span {
        match n {
            0 => Span { before: 1.6, after: 2.0, covers: (-0.1, 0.5) },
            1 => Span { before: 44.0 / 30.0, after: 56.0 / 30.0, covers: (-0.34, 0.03) },
            2 => Span { before: 40.0 / 30.0, after: 72.0 / 30.0, covers: (-36.9 / 30.0, 32.0 / 30.0) },
            _ => Span { before: 33.0 / 30.0, after: 69.0 / 30.0, covers: (-11.4 / 30.0, 24.0 / 30.0) },
        }
    }

    fn lay(&mut self, s: &mut Stage, n: usize, t: f32, air: &Air) {
        let from = self.hand.taken(s, IDENT);
        match n {
            0 => self.still_there(s, t, from, air),
            1 => self.depth(s, t, from, air),
            2 => self.spelling(s, t, from, air),
            _ => self.all_of_them(s, t, from, air),
        }
    }

    fn treat(&mut self, s: &mut Stage, air: &Air) {
        if air.bare >= 1.0 {
            return;
        }
        if s.small() {
            self.paper.set(s, [20.0, 20.0, 620.0, 360.0]);
            Wrong { x0: 25.0, x1: 615.0, y: 420.0, teeth: 8, thick: 15.0, low: 20.0, high: 90.0, white: 0.0 }.draw(s, air);
            return;
        }
        self.hand.under.clear();
        (self.hand.before, self.hand.now) = (self.hand.now, 0);
        let hand = self.sides.moved(air, self.hand.before != 0);
        let now: [f32; 4] = std::array::from_fn(|i| lerp(self.sides.now[i], [0.0, 0.0, 640.0, 480.0][i], smooth(air.bare)));
        self.paper.set(s, now);
        if air.bare > 0.4 {
            return;
        }
        if !self.sides.right {
            Wrong { x0: now[0], x1: now[2], y: now[3] + LINE, teeth: 32, thick: 4.0, low: 6.0, high: 46.0, white: 0.0 }.draw(s, air);
        }
        let round = [now[0].round() - 1.0, now[1].round() - 1.0, now[2].round(), now[3].round()];
        dashes(s, round);
        handles(s, round);
        self.hand.leave(s, hand);
    }

    fn credits(&mut self, s: &mut Stage, lines: &Lines, t: f32, left: f32, air: &Air) {
        let (f, g) = (t * 30.0, left * 30.0);
        let of = if lines.closing { [35.0f32, 346.0, 456.0, 440.0] } else { [35.0, 282.0, 456.0, 440.0] };
        let (from, to) = ((of[0], of[1]), (of[2], of[3]));
        if [lines.title, lines.artist, lines.source].iter().all(|l| l.trim().is_empty()) {
            return;
        }
        // It's drawn out, and it's clicked and gone; what's between is anybody's.
        let hand = if g < 34.0 {
            let came = self.hand.taken(s, CREDITS);
            Hand::at(-34.0, came).go(-34.0, -24.0, (430.0, 412.0)).go(-9.0, 0.0, PARK).is(-g)
        } else if f < 55.0 {
            let came = self.hand.taken(s, CREDITS);
            Hand::at(-1.0, came).reach(0.0, from, 1.0).go(12.0, 20.0, to).go(46.0, 55.0, PARK).is(f)
        } else {
            self.hand.at.unwrap_or(PARK)
        };
        let stops = [SUNSET, LAGOON, SUNSET][(air.chance(41) * 3.0) as usize % 3];
        let (wide, tall, at, which) = if lines.closing { (450.0, 120.0, (292.0, 114.0), 2) } else { (380.0, 72.0, (0.0, 322.0), 1) };
        if (3.0..20.0).contains(&f) {
            // It's got ready while he's still at the box.
            self.titled(lines.title, (wide, tall), air.seed, which, stops).on_with_it();
        }
        if (12.0..20.0).contains(&f) {
            dashes(s, [from.0, from.1, hand.0.max(from.0 + 2.0), hand.1.max(from.1 + 2.0)]);
        }
        if f >= 20.0 && g > 9.0 {
            if lines.closing {
                block(s, [0.0, self.sides.now[3] + 5.0, of[2], of[1]], PAGE);
            }
            block(s, of, PAGE);
            // Where all of it begins, in title safe.
            let x = of[0] + 31.0;
            let art = self.titled(lines.title, (wide, tall), air.seed, which, stops);
            let half = art.half;
            let at = if lines.closing { at } else { (x + half, at.1) };
            if half > 1.0 {
                art.draw(s, at);
                let y = at.1 + tall / 2.0 + if lines.closing { 16.0 } else { 8.0 };
                let (high, white) = if lines.closing { (30.0, 3.0) } else { (15.0, 0.0) };
                Wrong { x0: at.0 - half, x1: at.0 + half, y, teeth: (half / 8.0).max(2.0) as usize, thick: 3.4, low: 5.0, high, white }.part(s, air, [0, 1]);
            }
            let mut y = if lines.closing { 358.0 } else if half > 1.0 { 379.0 } else { 302.0 };
            let mut typed = (f - 22.0).max(0.0) * 2.0;
            for (text, bands) in [(lines.artist, Some([2, 4])), (lines.source, Some([5, 7])), (if lines.closing { lines.by } else { "" }, None)] {
                if text.trim().is_empty() {
                    continue;
                }
                let (set, cap) = fitted(&PLAIN, text, 15.0, 10.0, of[2] - x - 8.0, 0.0);
                let n = (typed.max(0.0) as usize).min(set.letters.len());
                typed -= set.letters.len() as f32;
                let end = set.letters[..n].last().map_or(0.0, |l| (l.x + l.wide) * cap);
                let path = set.letters[..n].iter().fold(Path::default(), |all, l| all.and(l.path.moved(&Map([cap, 0.0, x + l.x * cap, 0.0, cap, y]))));
                s.fill(&path, &Map::ID, INK);
                if let Some(bands) = bands.filter(|_| end > 8.0) {
                    Wrong { x0: x, x1: x + end, y: y + cap + 5.0, teeth: (end / 8.0).max(1.0) as usize, thick: 1.8, low: 3.0, high: 9.0, white: 0.0 }.part(s, air, bands);
                }
                if n < set.letters.len() || (typed <= 0.0 && typed > -1.0) {
                    block(s, [(x + end + 2.0).round(), y - 3.0, (x + end + 3.0).round(), y + cap + 4.0], INK);
                }
                if n < set.letters.len() {
                    break;
                }
                y += 27.0;
            }
            if f < 48.0 || g < 24.0 {
                dashes(s, of);
                handles(s, of);
            }
        }
        self.hand.draw(s, hand);
    }

    fn fact(&mut self, s: &mut Stage, text: &str, t: f32, left: f32, air: &Air) {
        let (f, g) = (t * 30.0, left * 30.0);
        // Where faces are on his page, which isn't where they were.
        let now = self.sides.now;
        // On the paper under the picture, where nobody's face is, over what's there of the line.
        let (horn, bell) = ((80.0, 392.0), (120.0, 380.0));
        let of @ [x, y, r, b] = [138.0, 342.0, 458.0, 442.0];
        block(s, [0.0, now[3] + 5.0, r + 2.0, 480.0], PAGE);
        if self.said.as_ref().is_none_or(|said| said.text != text) {
            let mut cap = 15.0;
            let mut lines = wrapped(&PLAIN, text, (r - x - 36.0) / cap, 0.0);
            while lines.len() > 3 && cap > 9.0 {
                cap -= 0.8;
                lines = wrapped(&PLAIN, text, (r - x - 36.0) / cap, 0.0);
            }
            self.said = Some(Said { text: text.to_string(), lines, cap, whose: None, leg: 0, from: bell, to: bell });
        }
        let Some(said) = &mut self.said else { return };
        // Who's in the picture, just under their chins, as they are on his page.
        let faces: Vec<P> = air.heads.iter().take(4).map(|((x, y), across)| (lerp(now[0], now[2], x / 640.0), lerp(now[1], now[3], (y + across * 0.35) / 480.0))).collect();
        // One of them a beat, and back to whose it was.
        let each = (air.beat * 30.0).clamp(14.0, 30.0);
        if f < 38.0 {
            said.whose = None;
        } else if said.whose.is_none() {
            // As many as there's time for, and then to read it once more.
            let room = ((f + g - 54.0 - 30.0) / each - 1.0).max(0.0) as usize;
            (said.whose, said.leg) = (Some(if f < 42.0 { faces.len().min(room) } else { 0 }), 0);
        }
        let whose = said.whose.unwrap_or(0);
        let done = 54.0 + (whose + 1) as f32 * each;
        let (mut hand, mut tip) = (None, bell);
        if whose > 0 && f < done + 9.0 && g > 0.0 {
            let came = self.hand.taken(s, FACT);
            hand = Some(if f < 54.0 {
                Hand::at(37.0, came).reach(38.0, bell, 1.0).is(f)
            } else if f < done {
                let leg = ((f - 54.0) / each) as usize + 1;
                let fresh = leg != said.leg;
                if fresh {
                    (said.leg, said.from) = (leg, if leg == 1 { bell } else { said.to });
                }
                // Whichever's nearest is still the same one, wherever they've got to.
                let far = |p: &P| (p.0 - said.to.0).hypot(p.1 - said.to.1);
                let next = if leg > whose { Some(bell) } else if fresh { faces.get(leg - 1).or(faces.first()).copied() } else { faces.iter().copied().min_by(|a, b| far(a).total_cmp(&far(b))) };
                said.to = next.unwrap_or(said.to);
                tip = Hand::at(0.0, said.from).go(0.0, 7.0, said.to).is(f - 54.0 - (leg - 1) as f32 * each);
                tip
            } else {
                Hand::at(done, bell).go(done, done + 9.0, PARK).is(f)
            });
        }
        self.trumpet.draw(s, horn);
        if f < 22.0 {
            dashes(s, about(horn, SIZE));
            handles(s, about(horn, SIZE));
        }
        if f >= 4.0 && g > 0.0 {
            balloon(s, of, tip);
            let pitch = said.cap * 1.78;
            let top = (y + b - pitch * said.lines.len() as f32 + pitch - said.cap) / 2.0;
            for (i, line) in said.lines.iter().enumerate() {
                s.say(line, (x + 18.0, top + i as f32 * pitch), said.cap, Set::Left, INK);
            }
        }
        if tip != bell {
            diamond(s, tip);
        }
        let at = hand.or(self.hand.at).unwrap_or(PARK);
        self.hand.draw(s, at);
    }

    fn bug(&mut self, s: &mut Stage, much: f32, air: &Air) {
        if much < 0.5 {
            return;
        }
        let art = self.small_name.get_or_insert_with(|| name(76.0, 1.0, 0.0));
        // He's not happy with where it is.
        let x = 526.0 - (air.cue.beat / (EACH * 4)) as f32 % 24.0;
        art.draw(s, &Map::shift(x, 394.0), SUNSET);
        Wrong { x0: x - 38.0, x1: x + 38.0, y: 424.0, teeth: 8, thick: 2.2, low: 3.0, high: 13.0, white: 0.0 }.draw(s, air);
    }

    fn paused(&mut self, s: &mut Stage, text: &str, air: &Air) {
        if s.small() {
            block(s, [0.0, 370.0, 640.0, 480.0], PAGE);
            block(s, [20.0, 410.0, 620.0, 430.0], RED);
            return;
        }
        self.hand.taken(s, PAUSED);
        let now = self.sides.now;
        // Its line's gone flat.
        block(s, [0.0, now[3] + 1.0, 640.0, now[3] + LINE * 2.0], PAGE);
        let round = [now[0].round() - 1.0, now[1].round() - 1.0, now[2].round(), now[3].round()];
        dashes(s, round);
        handles(s, round);
        block(s, [now[0], now[3] + LINE - 2.0, now[2], now[3] + LINE + 2.0], RED);
        self.titled(text, (470.0, 132.0), air.seed, PAUSE, METAL).draw(s, (306.0, 196.0));
        let of = about((306.0, 196.0), (496.0, 156.0));
        dashes(s, of);
        handles(s, of);
        self.trumpet.draw(s, (306.0, 400.0));
        self.hand.wait(s, PARK);
    }

    fn mark(&self) -> Mark {
        Mark { ink: BLUE, paper: LEMON, cast: &BIG }
    }
}
