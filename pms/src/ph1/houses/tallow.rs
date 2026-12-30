//! Tallow, Nights: Verna Tallow's. It's always night, and one light is on.
//!
//! What it keeps to:
//! - One thing's yellow, never two, and there's always as much of it: 1,536 units, half a hundredth of the picture. It changes its shape and
//!   never its size, it travels and never cuts, and it doesn't glow: what it lights only turns a paler blue. While a song's paused it's out.
//! - Everything else is three inks, the dark, the middle and the light, laid in round dots: the videos too, whatever color they were.
//! - Nothing's lettered over 26 units: nobody shouts after midnight.
//! - One move of the camera an ident, and never back. What moves starts slowly and stops slowly. No bounce, and no spin.
//! - Whoever's in the pictures is a real one of the channel's own, who sat for it under one lamp (`Shoot`), and is printed.

use std::f32::consts::{FRAC_1_SQRT_2, PI, TAU};
use std::rc::Rc;

use super::super::house::{Air, House, Lines, Mark, Span};
use super::super::look::{DROP, WIDE, cast_for, fitted, logo, wrapped};
use crate::feed::fonts::{Cast, Cut, NORMAL};
use crate::feed::motion::ease::{frames, lerp, smooth, span};
use crate::feed::motion::ink::{Path, put};
use crate::feed::motion::letters::{Letter, Set, Word, from_the_right, word};
use crate::feed::motion::{How, Stage, TALL, faint};
use crate::feed::pic::{Rgb, mix};
use crate::feed::safe;
use crate::feed::shape::{Map, P};
use crate::mice::cast::{Level, built, rest};
use crate::mice::paws::{self, Paw, arms_of, paw};
use crate::mice::{Detail, FUR, Grip, Leg, Mouse, Prop, Squeak};
use pms_draw::light::Light;
use pms_draw::solid::{Cam, Ctx, Face, Frame, V3, add, color, cross, dot, mul, norm, sub, turn};

const YELLOW: Rgb = [255, 194, 26];
/// How much of it there is, in units each way: always.
const AREA: f32 = 1536.0;
/// What's lettered, lit.
const LETTER: Rgb = [236, 241, 250];

/// What she prints in: a song has one set of them.
#[derive(Clone, Copy)]
struct Inks {
    dark: Rgb,
    mid: Rgb,
    light: Rgb,
}

/// Nine in the evening, midnight, and four in the morning.
const INKS: [Inks; 3] = [
    Inks { dark: [10, 16, 48], mid: [29, 78, 158], light: [220, 230, 245] },
    Inks { dark: [8, 10, 28], mid: [52, 64, 168], light: [201, 211, 242] },
    Inks { dark: [10, 22, 34], mid: [28, 95, 134], light: [210, 226, 236] },
];

impl Inks {
    /// The dark at 0, the middle one at a half, the light at 1.
    fn ramp(&self, v: f32) -> Rgb {
        let v = v.clamp(0.0, 1.0) * 2.0;
        if v < 1.0 { mix(self.dark, self.mid, v) } else { mix(self.mid, self.light, v - 1.0) }
    }
}

/// Songs, facts, and the word for a song that's stopped.
static SONGS: Cast = Cast { role: "Tallow's songs", cuts: &[Cut::new("Constantia", 400, NORMAL).italic(), Cut::new("Cambria", 400, NORMAL).italic(), Cut::new("Georgia", 400, NORMAL).italic()], track: 0.0 };
/// And whoever made them.
static PEOPLE: Cast = Cast { role: "Tallow's people", cuts: &[Cut::new("Corbel", 700, NORMAL), Cut::new("Candara", 700, NORMAL), Cut::new("Segoe UI", 600, NORMAL)], track: 0.0 };

/// Where words may be, in units: left, top, right and bottom.
const SAFE: [f32; 4] = {
    let r = safe::title(640, 480);
    [r.x as f32, r.y as f32, r.right() as f32, r.bottom() as f32]
};
/// Where a line begins, of a song's or a fact's: a slanted letter may lean out a little to the left of there.
const BEGINS: f32 = SAFE[0] + 2.0;

/// The channel's mark, low on the right: its corner, and how tall its capitals are. The foot of its p's as low as words go.
const BUG: (P, f32) = ((499.0, SAFE[3] - 40.0), 28.0);

/// Where the flame lives: on top of the mark's 1, as on a candle. On a set there's no mark under it.
fn stick(small: bool) -> P {
    (554.5, if small { 368.0 } else { BUG.0.1 - 26.0 })
}

// --- What's yellow --------------------------------------------------------------------------------------------------------------------------

/// How many places there are along its outline.
const POINTS: usize = 192;

/// Its outline, going clockwise from its top, about its own middle; and always as much of it.
#[derive(Clone, Debug)]
struct Yellow(Vec<P>);

/// How much is inside a run: more than none if it goes clockwise.
fn area(run: &[P]) -> f32 {
    (0..run.len()).map(|i| (run[i], run[(i + 1) % run.len()])).map(|(a, b)| a.0 * b.1 - b.0 * a.1).sum::<f32>() / 2.0
}

impl Yellow {
    fn of(run: &[P]) -> Yellow {
        let mut run = run.to_vec();
        if run.is_empty() {
            run.push((0.0, 0.0));
        }
        if area(&run) < 0.0 {
            run.reverse();
        }
        let n = run.len();
        let top = (0..n).min_by(|a, b| run[*a].1.total_cmp(&run[*b].1)).unwrap_or(0);
        run.rotate_left(top);
        let long: Vec<f32> = (0..n).map(|i| (run[i], run[(i + 1) % n])).map(|(a, b)| (a.0 - b.0).hypot(a.1 - b.1)).collect();
        let all: f32 = long.iter().sum();
        let (mut i, mut gone) = (0, 0.0);
        let out = (0..POINTS).map(|k| {
            let at = all * k as f32 / POINTS as f32;
            while i + 1 < n && gone + long[i] < at {
                gone += long[i];
                i += 1;
            }
            let (a, b, k) = (run[i], run[(i + 1) % n], ((at - gone) / long[i].max(1e-6)).clamp(0.0, 1.0));
            (lerp(a.0, b.0, k), lerp(a.1, b.1, k))
        }).collect();
        Yellow(out).sized()
    }

    /// Brought to its size, about its middle.
    fn sized(mut self) -> Yellow {
        let run = &mut self.0;
        let a = area(run);
        let a = if a.abs() < 1.0 { 1.0 } else { a };
        let (mut cx, mut cy) = (0.0, 0.0);
        for i in 0..run.len() {
            let (p, q) = (run[i], run[(i + 1) % run.len()]);
            let k = p.0 * q.1 - q.0 * p.1;
            (cx, cy) = (cx + (p.0 + q.0) * k, cy + (p.1 + q.1) * k);
        }
        let (cx, cy, k) = (cx / (6.0 * a), cy / (6.0 * a), (AREA / a.abs()).sqrt());
        run.iter_mut().for_each(|p| *p = ((p.0 - cx) * k, (p.1 - cy) * k));
        self
    }

    fn disc() -> Yellow {
        Yellow::of(&Path::circle((0.0, 0.0), 22.0).runs[0])
    }

    /// A rule so long, and as thick as that leaves it.
    fn slab(wide: f32) -> Yellow {
        let (x, y) = (wide.max(1.0) / 2.0, AREA / wide.max(1.0) / 2.0);
        // From the middle of its top, so many places to a side, its corners among them.
        let (q, side) = (POINTS / 8, |a: P, b: P, i: usize, n: usize| (lerp(a.0, b.0, i as f32 / n as f32), lerp(a.1, b.1, i as f32 / n as f32)));
        Yellow((0..POINTS).map(|i| match i {
            _ if i < q => side((0.0, -y), (x, -y), i, q),
            _ if i < q * 3 => side((x, -y), (x, y), i - q, q * 2),
            _ if i < q * 5 => side((x, y), (-x, y), i - q * 3, q * 2),
            _ if i < q * 7 => side((-x, y), (-x, -y), i - q * 5, q * 2),
            _ => side((-x, -y), (0.0, -y), i - q * 7, q),
        }).collect())
    }

    /// `lean` is how far its tip's blown over; `tall` is how much taller than wide it's drawn up, and `duck` how far down it's been knocked.
    fn flame(t: f32, lean: f32, tall: f32, duck: f32) -> Yellow {
        let run: Vec<P> = (0..64).map(|i| i as f32 / 64.0 * TAU).map(|a| {
            let (x, y) = (a.sin() * (a / 2.0).sin().abs().powf(1.35), -a.cos());
            // Its foot stays where it is, and its tip's never still.
            let up = ((1.0 - y) / 2.0).powi(2);
            let sway = lean * 34.0 + 2.4 * (t * 7.3).sin() + 1.4 * (t * 12.7 + 1.0).sin() - 4.0 * (up * 5.0 - t * 9.0).sin() * (1.0 - up);
            (x * 25.6 * (1.0 + 0.14 * duck) / tall + sway * up, y * 29.5 * (1.0 - 0.12 * duck) * tall)
        }).collect();
        Yellow::of(&run)
    }

    fn toward(&self, to: &Yellow, k: f32) -> Yellow {
        if k <= 0.0 {
            self.clone()
        } else if k >= 1.0 {
            to.clone()
        } else {
            Yellow(self.0.iter().zip(&to.0).map(|(a, b)| (lerp(a.0, b.0, k), lerp(a.1, b.1, k))).collect()).sized()
        }
    }

    /// The same, upside down.
    fn over(&self) -> Yellow {
        let mut run: Vec<P> = self.0.iter().map(|p| (-p.0, -p.1)).collect();
        run.rotate_left(POINTS / 2);
        Yellow(run)
    }
}

/// Between two places as a candle's carried, `k` of the way there: where it is, and how far its flame's left behind if it takes `long` frames.
fn carried(a: P, b: P, k: f32, long: f32) -> (P, f32) {
    let at = smooth(k);
    let fast = (smooth(k + 0.5 / long) - smooth(k - 0.5 / long)) * (b.0 - a.0);
    ((lerp(a.0, b.0, at), lerp(a.1, b.1, at)), (-fast * 0.028).clamp(-0.9, 0.9))
}

// --- Dots -----------------------------------------------------------------------------------------------------------------------------------

/// A screen of dots: how far apart they are, how it's turned, and where one of them is.
#[derive(Clone, Copy)]
struct Screen {
    pitch: f32,
    turn: f32,
    at: P,
}

/// How far across from its middle a dot is, in parts of how far apart they are, for so much of what's under them to be covered. They join past
/// three quarters.
fn wide(cover: f32) -> f32 {
    let t = cover.clamp(0.0, 1.0);
    if t < 0.75 { (t / PI).sqrt() } else { lerp(0.4886, 0.72, (t - 0.75) * 4.0) }
}

impl Screen {
    /// Every dot there is in the box `over` (its left, top, right and bottom), and just past it.
    fn each(&self, over: [f32; 4], mut f: impl FnMut(P)) {
        let (sin, cos) = self.turn.sin_cos();
        let pitch = self.pitch.max(0.5);
        let corners = [(over[0], over[1]), (over[2], over[1]), (over[2], over[3]), (over[0], over[3])].map(|(x, y)| (x - self.at.0, y - self.at.1)).map(|(x, y)| ((x * cos + y * sin) / pitch, (y * cos - x * sin) / pitch));
        let lo = corners.iter().fold((f32::MAX, f32::MAX), |a, p| (a.0.min(p.0), a.1.min(p.1)));
        let hi = corners.iter().fold((f32::MIN, f32::MIN), |a, p| (a.0.max(p.0), a.1.max(p.1)));
        let m = pitch * 0.75;
        for j in lo.1.floor() as i32 - 1..=hi.1.ceil() as i32 + 1 {
            for i in lo.0.floor() as i32 - 1..=hi.0.ceil() as i32 + 1 {
                let (u, v) = (i as f32 * pitch, j as f32 * pitch);
                let p = (self.at.0 + u * cos - v * sin, self.at.1 + u * sin + v * cos);
                if p.0 > over[0] - m && p.1 > over[1] - m && p.0 < over[2] + m && p.1 < over[3] + m {
                    f(p);
                }
            }
        }
    }
}

/// A round dot, `r` across from its middle. There are thousands of them to a picture, so it's its own: all but its edge is only filled.
fn dot_at(s: &mut Stage, at: P, r: f32, c: Rgb) {
    let (k, w, h) = (s.k, s.w as i32, s.h as i32);
    let (cx, cy, r) = (at.0 * k, at.1 * k, r * k);
    if !(cx + cy).is_finite() || r < 0.08 {
        return;
    }
    // One that's less than a pixel is as faint as it's small.
    let (r, much) = if r < 0.7 { (0.7, (r / 0.7).powi(2) * 256.0) } else { (r, 256.0) };
    let (inv, r2) = (0.5 / r, r * r);
    let (outer, inner) = ((r + 0.6) * (r + 0.6), if r > 1.4 { (r - 0.6) * (r - 0.6) } else { -1.0 });
    let whole = [c[2], c[1], c[0], 255];
    let c = [c[2], c[1], c[0]].map(u32::from);
    let (y0, y1) = (((cy - r - 0.6).floor() as i32).max(0), ((cy + r + 0.6).ceil() as i32).min(h));
    let px = s.pixels_mut().as_chunks_mut::<4>().0;
    for y in y0..y1 {
        let dy = y as f32 + 0.5 - cy;
        let half = (outer - dy * dy).max(0.0).sqrt();
        let (x0, x1) = (((cx - half).floor() as i32).max(0), ((cx + half).ceil() as i32).min(w));
        if x0 >= x1 {
            continue;
        }
        let row = &mut px[(y * w + x0) as usize..(y * w + x1) as usize];
        // From where to where it's all dot.
        let (a, b) = if inner > dy * dy {
            let half = (inner - dy * dy).sqrt();
            let a = (((cx - half - 0.5).ceil() as i32).max(x0) - x0).min(x1 - x0);
            (a as usize, ((((cx + half - 0.5).floor() as i32) + 1).min(x1) - x0).max(a) as usize)
        } else {
            (0, 0)
        };
        row[a..b].fill(whole);
        for x in (0..a).chain(b..row.len()) {
            let dx = (x0 + x as i32) as f32 + 0.5 - cx;
            let a = (((r2 - dx * dx - dy * dy) * inv + 0.5).clamp(0.0, 1.0) * much) as u32;
            let p = &mut row[x];
            for i in 0..3 {
                p[i] = ((u32::from(p[i]) * (256 - a) + c[i] * a) >> 8) as u8;
            }
        }
    }
}

/// A shape in one flat ink. What's as big as the picture is mostly far from any edge of it, and filled a run at a time.
fn flat(s: &mut Stage, path: &Path, m: &Map, ink: Rgb) {
    let (k, w, h) = (s.k, s.w, s.h);
    // What each side of it changes in each row it crosses: from which pixel on, how much more of a pixel is covered, and the one before it in
    // that row, by its number and one.
    let (mut all, mut last) = (Vec::<(usize, f32, usize)>::with_capacity(4 * h), vec![0usize; h]);
    for run in &path.runs {
        let on = |p: P| {
            let p = m.at(p);
            (p.0 * k, p.1 * k)
        };
        let Some(mut before) = run.last().map(|p| on(*p)) else { continue };
        for p in run {
            let (a, b) = (before, on(*p));
            before = b;
            let (way, a, b) = if a.1 < b.1 { (1.0, a, b) } else { (-1.0, b, a) };
            if b.1 <= 0.0 || a.1 >= h as f32 || a.1 == b.1 || !(a.0 + a.1 + b.0 + b.1).is_finite() {
                continue;
            }
            let slope = (b.0 - a.0) / (b.1 - a.1);
            let mut x = if a.1 < 0.0 { a.0 - a.1 * slope } else { a.0 };
            for (y, last) in last.iter_mut().enumerate().take((b.1.ceil() as usize).min(h)).skip(a.1.max(0.0) as usize) {
                let down = (y as f32 + 1.0).min(b.1) - (y as f32).max(a.1);
                let next = x + slope * down;
                let (l, r) = (x.min(next).clamp(0.0, w as f32), x.max(next).clamp(0.0, w as f32));
                x = next;
                // How much of the row's to the left of it, up to each pixel's far side.
                let (first, end) = (l as usize, (r.ceil() as usize).max(l as usize + 1));
                let upto = |x: f32| if r - l < 1e-4 { (x - l).max(0.0) } else { (x - l).clamp(0.0, r - l).powi(2) / (2.0 * (r - l)) + (x - r).max(0.0) };
                let mut was = (0.0, 0.0);
                for i in first..=end {
                    let covered = upto(i as f32 + 1.0);
                    let here = covered - was.0;
                    all.push((i, way * down * (here - was.1), *last));
                    *last = all.len();
                    was = (covered, here);
                }
            }
        }
    }
    let px = s.pixels_mut().as_chunks_mut::<4>().0;
    let (whole, c) = ([ink[2], ink[1], ink[0], 255], [ink[2], ink[1], ink[0]].map(u32::from));
    let mut row: Vec<(usize, f32)> = Vec::new();
    for (px, last) in px.chunks_exact_mut(w).zip(last) {
        row.clear();
        let mut i = last;
        while i > 0 {
            row.push((all[i - 1].0, all[i - 1].1));
            i = all[i - 1].2;
        }
        row.sort_unstable_by_key(|r| r.0);
        let mut sum = 0.0;
        for i in 0..row.len() {
            sum += row[i].1;
            let (from, to) = (row[i].0, row.get(i + 1).map_or(w, |r| r.0.min(w)));
            let a = (sum.abs().min(1.0) * 256.0 + 0.5) as u32;
            if from >= to || a == 0 {
                continue;
            }
            if a >= 255 {
                px[from..to].fill(whole);
                continue;
            }
            for p in &mut px[from..to] {
                for i in 0..3 {
                    p[i] = ((u32::from(p[i]) * (256 - a) + c[i] * a) >> 8) as u8;
                }
            }
        }
    }
}

/// What's printed at a place: how light it is, 0 to 1, and how much of the dark there is under it.
type Tone = (f32, f32);

/// How much of a place that's so light is under the middle ink, and how much under the light one.
fn mid_of(tone: f32) -> f32 {
    tone * 2.1
}

fn light_of(tone: f32) -> f32 {
    (tone - 0.26) / 0.64
}

const ALL: [f32; 4] = [0.0, 0.0, 640.0, TALL];

/// A picture in dots, in the box `over`: `of` says what's at each place in it. Past `dark` across, it's on the dark already.
fn print(s: &mut Stage, inks: &Inks, screen: &Screen, over: [f32; 4], dark: f32, of: impl Fn(P) -> Tone) {
    let k = s.k;
    if screen.pitch * k < 3.2 {
        // On a set, dots that small are only how light it is.
        let w = s.w;
        let [x0, y0, x1, y1] = over.map(|v| (v * k).round().max(0.0) as usize);
        let (x1, y1) = (x1.min(w), y1.min(s.h));
        for (y, row) in s.pixels_mut().as_chunks_mut::<4>().0.chunks_exact_mut(w).enumerate().take(y1).skip(y0) {
            for (x, p) in row.iter_mut().enumerate().take(x1).skip(x0) {
                let (tone, paper) = of(((x as f32 + 0.5) / k, (y as f32 + 0.5) / k));
                let c = mix(mix(inks.dark, inks.mid, mid_of(tone).clamp(0.0, 1.0)), inks.light, light_of(tone).clamp(0.0, 1.0));
                let [r, g, b] = mix([p[2], p[1], p[0]], c, paper.clamp(0.0, 1.0));
                *p = [b, g, r, 255];
            }
        }
        return;
    }
    let mut all: Vec<(P, Tone)> = Vec::with_capacity(((over[2] - over[0]) * (over[3] - over[1]) / (screen.pitch * screen.pitch) * 1.2) as usize + 64);
    screen.each(over, |p| all.push((p, of(p))));
    for (p, (tone, paper)) in &all {
        // There's none to be seen under a dot of the middle ink that's as big as they get.
        if *paper > 0.0 && p.0 < dark + screen.pitch && (*paper < 1.0 || mid_of(*tone) < 1.0) {
            dot_at(s, *p, wide(*paper) * screen.pitch * 1.02, inks.dark);
        }
    }
    for (ink, part) in [(inks.mid, mid_of as fn(f32) -> f32), (inks.light, light_of)] {
        for (p, (tone, paper)) in &all {
            let r = wide(part(*tone)).min(wide(*paper)) * screen.pitch;
            if r > 0.2 {
                dot_at(s, *p, r, ink);
            }
        }
    }
}

// --- The darkroom -------------------------------------------------------------------------------------------------------------------------

/// A photograph: how light each place in it is, 0 to 1, and how much of what was photographed there is.
#[derive(Default)]
struct Plate {
    w: usize,
    h: usize,
    px: Vec<[f32; 2]>,
}

impl Plate {
    /// At a place in it, 0 to 1 each way: nothing, past its edges.
    fn at(&self, u: f32, v: f32) -> [f32; 2] {
        let (x, y) = (u * self.w as f32 - 0.5, v * self.h as f32 - 0.5);
        if self.px.len() != self.w * self.h || self.px.is_empty() || !(-0.5..=self.w as f32 - 0.5).contains(&x) || !(-0.5..=self.h as f32 - 0.5).contains(&y) {
            return [0.0; 2];
        }
        let (x, y) = (x.max(0.0), y.max(0.0));
        let (i, j) = ((x as usize).min(self.w - 1), (y as usize).min(self.h - 1));
        let (i2, j2) = ((i + 1).min(self.w - 1), (j + 1).min(self.h - 1));
        let (fx, fy) = (x - i as f32, y - j as f32);
        let (a, b, c, d) = (self.px[j * self.w + i], self.px[j * self.w + i2], self.px[j2 * self.w + i], self.px[j2 * self.w + i2]);
        std::array::from_fn(|k| {
            let top = a[k] + (b[k] - a[k]) * fx;
            top + (c[k] + (d[k] - c[k]) * fx - top) * fy
        })
    }
}

/// How something's lit to be photographed: the way to the lamp and how strong it is, the way to another behind and how strong, how much light
/// there is all round, and what the lamp's aimed at, and how far round that it reaches.
#[derive(Clone, Copy)]
struct Lit {
    lamp: (V3, f32),
    behind: (V3, f32),
    round: f32,
    aim: V3,
    reach: f32,
}

/// Something being photographed, a part at a time, since all of it's too long for one picture of a song's: once by what light there is, once by
/// the lamp alone, and once from where the lamp is, for what's in its way; and then the three together, printed.
struct Shoot {
    faces: Vec<Face>,
    cam: Cam,
    size: (usize, usize),
    lit: Lit,
    films: Vec<Frame>,
    /// How many of its parts are done; and what's printed so far.
    done: usize,
    px: Vec<[f32; 2]>,
}

/// How many turns each film's exposed in, and the print's made in; and how many parts that is, with setting it up.
const TURNS: usize = 8;
const PARTS: usize = TURNS * 4 + 1;

impl Shoot {
    fn new(faces: Vec<Face>, cam: Cam, (w, h): (usize, usize), lit: Lit) -> Shoot {
        Shoot { faces, cam: cam.sized(w * 2, h * 2), size: (w, h), lit, films: Vec::new(), done: 0, px: Vec::new() }
    }

    /// How the lamp sees it.
    fn by_lamp(&self) -> (Cam, (usize, usize)) {
        let n = (self.size.0 * 2).clamp(120, 320);
        (Cam::new(add(self.lit.aim, mul(norm(self.lit.lamp.0), 6.0)), self.lit.aim, 13.0, n, n), (n, n))
    }

    /// The next part; and the photograph, once that's the last of them.
    fn step(&mut self) -> Option<Plate> {
        let (film, go) = (self.done / TURNS, self.done % TURNS);
        self.done += 1;
        let up = [0.0, 1.0, 0.0];
        let (cam, (w, h), light) = match film {
            0 => (self.cam, (self.size.0 * 2, self.size.1 * 2), Some(Light { ambient: self.lit.round, sun: self.lit.behind, earth: (up, self.lit.round) })),
            1 => (self.cam, (self.size.0 * 2, self.size.1 * 2), Some(Light { ambient: 0.0, sun: (self.lit.lamp.0, 1.0), earth: (up, 0.0) })),
            2 => {
                let (lamp, size) = self.by_lamp();
                (lamp, size, None)
            }
            _ => {
                self.print(go);
                return (go + 1 == TURNS).then(|| Plate { w: self.size.0, h: self.size.1, px: std::mem::take(&mut self.px) });
            }
        };
        if go == 0 {
            self.films.push(Frame::of(w, h, vec![[0; 3]; w * h], vec![f32::MAX; w * h], vec![0; w * h]));
        }
        let n = self.faces.len();
        if let Some(fr) = self.films.last_mut() {
            fr.draw(&self.faces[n * go / TURNS..n * (go + 1) / TURNS], &cam, 0.0, &Ctx { eye: cam.basis().0, light, ..Ctx::default() });
        }
        None
    }

    /// Prints so many of its rows.
    fn print(&mut self, go: usize) {
        let (w, h) = self.size;
        self.px.resize(w * h, [0.0; 2]);
        let [all, key, seen] = &self.films[..] else { return };
        let (rw, rh, lit, lamp) = (w * 2, h * 2, &self.lit, self.by_lamp().0);
        let (eye, r, u, f, big_f) = self.cam.basis();
        let light = |c: [u8; 3]| (f32::from(c[0]) * 0.30 + f32::from(c[1]) * 0.59 + f32::from(c[2]) * 0.11) / 255.0;
        for y in h * go / TURNS * 2..h * (go + 1) / TURNS * 2 {
            let down = (rh as f32 / 2.0 - y as f32 - 0.5) / big_f;
            for x in 0..rw {
                let i = y * rw + x;
                let z = all.z[i];
                if z == f32::MAX {
                    continue;
                }
                let p = add(eye, mul(add(f, add(mul(r, (x as f32 + 0.5 - rw as f32 / 2.0) / big_f), mul(u, down))), z));
                let q = lamp.screen(p);
                let open = [(-1.2, -0.6), (0.6, -1.2), (1.2, 0.6), (-0.6, 1.2)].iter().filter(|(dx, dy)| {
                    let (sx, sy) = ((q[0] + dx) as usize, (q[1] + dy) as usize);
                    sx >= seen.rw || sy >= seen.rh || seen.z[sy * seen.rw + sx] > q[2] - 0.022
                }).count() as f32 * 0.25;
                let off = sub(p, lit.aim);
                let aimed = 1.0 / (1.0 + (dot(off, off) / (lit.reach * lit.reach)).powi(2));
                let t = light(all.c[i]) + light(key.c[i]) * lit.lamp.1 * open * aimed;
                let o = &mut self.px[y / 2 * w + x / 2];
                // Paper's never quite white.
                o[0] += (t / (t + 0.36)).powf(1.3) * 1.12 * 0.25;
                o[1] += 0.25;
            }
        }
    }
}

/// So many photographs, and how far it's got with them.
#[derive(Default)]
struct Roll {
    plates: Vec<Plate>,
    now: Option<Shoot>,
}

impl Roll {
    /// How many parts of it there are already.
    fn done(&self) -> usize {
        self.plates.len() * PARTS + self.now.as_ref().map_or(0, |s| s.done + 1)
    }

    /// Gets on with it: a part at least, and as many as it takes for `due` of all `want` of them to be there. `next` sets up the `n`th.
    fn develop(&mut self, want: usize, due: f32, next: impl Fn(usize) -> Shoot) {
        let goal = (due.clamp(0.0, 1.0) * (want * PARTS) as f32).ceil() as usize;
        loop {
            if self.plates.len() >= want {
                return;
            }
            match &mut self.now {
                None => self.now = Some(next(self.plates.len())),
                Some(now) => if let Some(plate) = now.step() {
                    self.now = None;
                    self.plates.push(plate);
                },
            }
            if self.done() >= goal {
                return;
            }
        }
    }
}

/// Where a place on a head is, on a mouse that stands straight on straight legs.
fn on_head(q: &Squeak, p: V3) -> V3 {
    on_body(q, turned_with(q, p))
}

/// Where a place on a head is on the body, for a hand to go to it.
fn turned_with(q: &Squeak, p: V3) -> V3 {
    add([0.0, 0.64, 0.0], turn(sub(p, [0.0, 0.64, 0.0]), [-q.nod, q.yaw, q.tilt]))
}

/// And on its body.
fn on_body(q: &Squeak, p: V3) -> V3 {
    let p = add([0.0, 0.30, 0.0], turn(sub(p, [0.0, 0.30, 0.0]), [-q.bend, q.twist, q.sway]));
    let p = turn(mul(add(p, [0.0, 0.015 + q.hop, 0.0]), q.scale), [q.tip, 0.0, q.list]);
    add(turn(p, [0.0, q.facing, 0.0]), q.at)
}

/// A pipe along `run`, as far across from its middle at each place as it says there: a horn, a wire, a drum.
fn pipe(run: &[(V3, f32)], n: usize, c: Rgb) -> Vec<Face> {
    let mut out = Vec::with_capacity(run.len() * n);
    let mat = color(c).bent([2.0 * (PI / n as f32).tan(), 0.0]);
    for two in run.windows(2) {
        let ((a, ra), (b, rb)) = (two[0], two[1]);
        let d = norm(sub(b, a));
        let s = norm(cross(d, if d[1].abs() > 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] }));
        let t = cross(d, s);
        let ring = |p: V3, r: f32, j: usize| {
            let (sin, cos) = (j as f32 / n as f32 * TAU).sin_cos();
            add(p, add(mul(s, r * cos), mul(t, r * sin)))
        };
        let mid = mul(add(a, b), 0.5);
        for j in 0..n {
            let pts = [ring(a, ra, j), ring(a, ra, j + 1), ring(b, rb, j + 1), ring(b, rb, j)];
            let way = norm(cross(sub(pts[2], pts[0]), sub(pts[3], pts[1])));
            // A lid faces the way the pipe goes; its sides, out from it.
            let out_is = if (ra - rb).abs() > dot(sub(b, a), sub(b, a)).sqrt() * 4.0 { d } else { sub(mul(add(add(pts[0], pts[1]), add(pts[2], pts[3])), 0.25), mid) };
            let way = if dot(way, out_is) < 0.0 { mul(way, -1.0) } else { way };
            out.push(Face { pts, n: way, mat, obj: pts, id: 0 });
        }
    }
    out
}

/// A flat thing's own color of white, for the darkroom.
const BRIGHT: Rgb = [214, 214, 214];
const WIRE: Rgb = [240, 240, 240];
const SOOT: Rgb = [5, 5, 5];

/// Somebody standing straight, for a portrait.
fn stands() -> Squeak {
    let mut q = rest([0.0; 3], 0.0);
    (q.legs, q.bend) = ([Leg::default(); 2], 0.0);
    q
}

/// Somebody, as fine as they come: his face is what's looked at, his eyes `shut` so far.
fn mouse(pose: Squeak, props: &[Prop], shut: f32) -> Vec<Face> {
    let props = props.iter().copied().chain([Prop::Lids((shut.clamp(0.0, 1.0) * 100.0) as u8)]).collect();
    built(&Mouse { pose, fur: FUR, detail: Detail::Face, props }, Level::Face, true)
}

/// Somebody who sat for a portrait: asleep to the world and awake, and what of theirs is yellow, and where that is.
struct Sitter {
    roll: Roll,
    yellow: Yellow,
    at: P,
    pose: Squeak,
    props: Vec<Prop>,
    own: Vec<Face>,
    cam: Cam,
    lit: Lit,
}

/// How much bigger than the picture a portrait is, all round.
const MARGIN: f32 = 24.0;

impl Sitter {
    /// The `n`th of the five: he plays the trumpet, he conducts, he can't bear the light, he keeps time, and he has a new hat.
    fn new(n: usize) -> Sitter {
        let mut q = stands();
        let mut props = Vec::new();
        // A lamp over him to the side that he looks from, so that it's light and dark that he's made of; and another behind him, on the other side.
        let by = |lamp: V3, k: f32| Lit { lamp: (norm(lamp), k), behind: (norm([-lamp[0], 0.35, 0.60]), 0.7), round: 0.06, aim: [0.0; 3], reach: 0.50 };
        // Where he's looked at, from how far off and how far up, and his lamp.
        let (to, off, up, lit) = match n {
            0 => {
                (q.facing, q.nod, q.tilt) = (-0.98, -0.26, 0.0);
                ([0.19, 0.835, -0.1], 1.36, 0.02, by([-0.80, 0.62, -0.42], 1.0))
            }
            1 => {
                (q.facing, q.nod, q.tilt) = (0.56, -0.16, -0.05);
                props.push(Prop::Tailcoat);
                ([-0.03, 0.770, 0.0], 1.24, -0.04, by([0.72, 0.42, -0.62], 1.0))
            }
            2 => {
                (q.facing, q.nod, q.tilt) = (0.05, 0.03, 0.07);
                ([0.0, 0.875, -0.1], 1.14, 0.0, by([0.95, 0.50, -0.42], 1.05))
            }
            3 => {
                (q.facing, q.nod, q.tilt) = (-0.62, 0.02, 0.06);
                arms_of(&mut q, [paw([0.40, 0.90, -0.10], [1.0, -0.8, -0.2], Grip::Fist), paws::REST]);
                ([0.13, 0.82, -0.1], 1.34, 0.05, by([-0.62, 0.72, -0.62], 1.1))
            }
            _ => {
                (q.facing, q.nod, q.tilt) = (0.62, -0.05, -0.06);
                ([-0.04, 0.90, -0.1], 1.20, 0.0, by([0.80, 0.62, -0.45], 1.0))
            }
        };
        let mut own: Vec<Face> = Vec::new();
        let ring = |c: V3, x: V3, y: V3| -> Vec<V3> { (0..48).map(|i| (i as f32 / 48.0 * TAU).sin_cos()).map(|(s, k)| add(c, add(mul(x, s), mul(y, k)))).collect() };
        // What's yellow of it, where it is: its outline.
        let yellow: Vec<V3> = match n {
            0 => {
                // Held out from under his nose: a pipe, the three valves on it, the turn it takes under itself, and as far as where it opens.
                let hold = |x: f32, y: f32, z: f32| paw(turned_with(&q, [x, y, z]), paws::DOWNISH, Grip::Fist);
                let arms = [hold(0.035, 0.630, -0.36), hold(-0.035, 0.640, -0.37)];
                arms_of(&mut q, [arms[0], Paw { h: [-arms[1].h[0], arms[1].h[1], arms[1].h[2]], ..arms[1] }]);
                let h = |y: f32, z: f32| on_head(&q, [0.0, y, z]);
                own.extend(pipe(&[(h(0.690, -0.262), 0.020), (h(0.688, -0.285), 0.011), (h(0.672, -0.50), 0.012), (h(0.668, -0.575), 0.014)], 14, BRIGHT));
                own.extend(pipe(&[(0.677, -0.43), (0.660, -0.462), (0.630, -0.468), (0.608, -0.445), (0.612, -0.33), (0.636, -0.306), (0.668, -0.310), (0.685, -0.33)].map(|(y, z)| (h(y, z), 0.010)), 10, BRIGHT));
                for z in [-0.355, -0.385, -0.415] {
                    own.extend(pipe(&[(h(0.596, z), 0.013), (h(0.712, z - 0.002), 0.013), (h(0.713, z - 0.002), 0.006), (h(0.736, z - 0.003), 0.006), (h(0.737, z - 0.003), 0.013), (h(0.744, z - 0.003), 0.013), (h(0.745, z - 0.003), 0.0)], 10, BRIGHT));
                }
                // It opens the way a horn does: hardly, and then all at once.
                let (from, end) = (h(0.6685, -0.535), h(0.664, -0.622));
                let along = sub(end, from);
                let out = norm(cross(along, [0.0, 0.0, 1.0]));
                let side = [(0.0, 0.013), (0.25, 0.015), (0.48, 0.020), (0.66, 0.028), (0.80, 0.040), (0.92, 0.056), (0.97, 0.061), (1.02, 0.056)];
                side.iter().map(|(k, r)| add(add(from, mul(along, *k)), mul(out, *r))).chain(side.iter().rev().map(|(k, r)| add(add(from, mul(along, *k)), mul(out, -r)))).collect()
            }
            1 => {
                // Tied by hand: one side's a little bigger.
                let t = |(x, y): P| on_body(&q, [x * 0.86, 0.612 + y * 0.86, -0.235 + x.abs() * 0.35]);
                [(-0.008, 0.009), (-0.030, 0.021), (-0.050, 0.025), (-0.053, 0.0), (-0.049, -0.026), (-0.028, -0.019), (-0.008, -0.009), (0.008, -0.009), (0.030, -0.021), (0.054, -0.024), (0.055, 0.002), (0.051, 0.027), (0.030, 0.019), (0.008, 0.009)].map(t).to_vec()
            }
            2 => {
                // One glass is as dark as they come. The other has the lamp in it.
                const R: f32 = 0.040;
                let h = |p: V3| on_head(&q, p);
                let c = h([-0.090, 0.862, -0.212]);
                for x in [0.090, -0.090] {
                    let rim: Vec<(V3, f32)> = (0..=32).map(|i| (i as f32 / 32.0 * TAU).sin_cos()).map(|(s, k)| (h([x + R * s, 0.862 + R * k, -0.212]), 0.0055)).collect();
                    own.extend(pipe(&rim, 6, WIRE));
                    own.extend(pipe(&[(h([x, 0.862, -0.208]), R), (h([x, 0.862, -0.2085]), 0.0)], 28, SOOT));
                }
                own.extend(pipe(&[(-0.050, 0.868, -0.212), (-0.02, 0.880, -0.220), (0.02, 0.880, -0.220), (0.050, 0.868, -0.212)].map(|(x, y, z)| (h([x, y, z]), 0.0050)), 6, WIRE));
                for side in [-1.0, 1.0] {
                    own.extend(pipe(&[(h([0.130 * side, 0.866, -0.210]), 0.0045), (h([0.200 * side, 0.880, -0.06]), 0.0045)], 6, WIRE));
                }
                ring(c, sub(h([-0.090 + R, 0.862, -0.212]), c), sub(h([-0.090, 0.862 + R, -0.212]), c))
            }
            3 => {
                // The stick he's about to bring down.
                let at = |p: V3| on_body(&q, p);
                own.extend(pipe(&[(at([0.36, 0.90, 0.02]), 0.011), (at([0.42, 1.03, -0.30]), 0.008), (at([0.424, 1.04, -0.32]), 0.014), (at([0.430, 1.05, -0.35]), 0.0)], 10, BRIGHT));
                // On a stand, tipped toward him, seen from its edge; and the nut that holds it on.
                let c = [0.375, 0.80, -0.16];
                let (x, y) = ([0.978, 0.208, 0.0], [-0.208, 0.978, 0.0]);
                let on = |u: f32, v: f32| add(c, add(mul(x, u), mul(y, v)));
                own.extend(pipe(&[([c[0], 0.0, c[2]], 0.012), ([c[0], c[1] - 0.05, c[2]], 0.012), (on(0.0, -0.012), 0.008), (on(0.0, 0.050), 0.006), (on(0.0, 0.052), 0.013), (on(0.0, 0.070), 0.010), (on(0.0, 0.071), 0.0)], 10, BRIGHT));
                let mut run = vec![(-0.112, -0.006), (-0.112, -0.003), (-0.060, 0.006), (-0.034, 0.011), (-0.026, 0.022), (-0.012, 0.029), (0.012, 0.029), (0.026, 0.022), (0.034, 0.011), (0.060, 0.006), (0.112, -0.003), (0.112, -0.006)];
                run.push((0.0, -0.001));
                run.into_iter().map(|(u, v): P| on(u, v)).collect()
            }
            _ => {
                // A small one, a little to one side.
                let b = |(x, y): P| on_head(&q, [0.012 + x, 0.962 + y - x * 0.16, -0.03 + x * 0.1]);
                let mut run = vec![(-0.056, 0.003), (-0.054, -0.005), (0.0, -0.010), (0.054, -0.005), (0.056, 0.003), (0.036, 0.005)];
                run.extend((0..=12).map(|i| i as f32 / 12.0 * PI).map(|a| (0.034 * a.cos(), 0.008 + 0.042 * a.sin().max(0.0).powf(0.6))));
                run.push((-0.036, 0.005));
                run.into_iter().map(b).collect()
            }
        };
        let eye = add(to, [0.0, up, -off]);
        let cam = Cam::new(eye, to, 25.0, 640, 480);
        let outline: Vec<P> = yellow.iter().map(|p| cam.screen(*p)).map(|[x, y, _]| (x, y)).collect();
        let [x0, y0, x1, y1] = Path::of(outline.clone()).bounds();
        let yellow = Yellow::of(&outline);
        // Its middle's where that is of what it's drawn from.
        let [u0, v0, u1, v1] = Path::of(yellow.0.clone()).bounds();
        let at = ((x0 + x1) / 2.0 - (u0 + u1) / 2.0, (y0 + y1) / 2.0 - (v0 + v1) / 2.0);
        // The same camera, with a little more all round.
        let out = Cam::new(eye, to, 2.0 * (12.5f32.to_radians().tan() * (480.0 + 2.0 * MARGIN) / 480.0).atan().to_degrees(), 640, 480);
        let lit = Lit { aim: on_head(&q, [0.0, 0.80, -0.12]), ..lit };
        Sitter { roll: Roll::default(), yellow, at, pose: q, props, own, cam: out, lit }
    }

    /// Photographed twice, `due` of it by now.
    fn develop(&mut self, due: f32, small: bool) {
        let Sitter { roll, pose, props, own, cam, lit, .. } = self;
        roll.develop(2, due, |n| {
            let mut faces = mouse(Squeak { ears: [-0.1, 0.6][n.min(1)], ..*pose }, props, [1.0, 0.15][n.min(1)]);
            faces.extend(own.iter().copied());
            Shoot::new(faces, *cam, if small { (86, 66) } else { (172, 132) }, *lit)
        });
    }

    fn tone(&self, p: P, awake: f32) -> f32 {
        let (u, v) = ((p.0 + MARGIN) / (640.0 + 2.0 * MARGIN), (p.1 + MARGIN) / (480.0 + 2.0 * MARGIN));
        let [a, b] = &self.roll.plates[..] else { return 0.0 };
        if awake <= 0.0 { a.at(u, v)[0] } else { lerp(a.at(u, v)[0], b.at(u, v)[0], awake) }
    }
}

// --- The name -----------------------------------------------------------------------------------------------------------------------------

/// The name, large: where its corner is, and how tall its capitals are.
fn large(s: &Stage) -> (P, f32) {
    let cap = if s.small() { 206.0 } else { 156.0 };
    ((320.0 - WIDE * cap / 2.0, 236.0 - 0.68 * cap), cap)
}

/// The middle of the flame that stands in the eye of its p.
fn eye_of(((x, y), cap): (P, f32)) -> P {
    (x + DROP.0 * cap, y + 0.61 * cap)
}

/// The name by the light of the flame in its eye: the nearer, the lighter, and the 1 nearly lost.
fn name_by_night(at: (P, f32)) -> Plate {
    let (w, h) = (320, 240);
    let mut cover = Stage::new(w, h);
    let m = put(at.0.0, at.0.1, at.1, 0.0);
    for (l, c) in logo().letters.iter().zip([[255, 0, 0], [0, 255, 0], [0, 0, 255]]) {
        cover.fill(l, &m, c);
    }
    let eye = eye_of(at);
    let px = cover.pixels().as_chunks::<4>().0.iter().enumerate().map(|(i, p)| {
        let far = ((i % w) as f32 * 2.0 + 1.0 - eye.0).hypot((i / w) as f32 * 2.0 + 1.0 - eye.1);
        let [one, h, p] = [p[0], p[1], p[2]].map(|v| f32::from(v) / 255.0);
        let lit = (-(far / 165.0).powi(2)).exp();
        let ground = 0.02 + 0.20 * (-(far / 105.0).powi(2)).exp();
        [ground * (1.0 - (p + h + one).min(1.0)) + (0.30 + 0.55 * lit) * (p + h) + (0.17 + 0.6 * lit) * one, 1.0]
    }).collect();
    Plate { w, h, px }
}

// --- Doors --------------------------------------------------------------------------------------------------------------------------------

/// A flat with a way through it, in units about the flame, which can be seen through all of them: the way through; and what's on the flat round
/// that, each lighter than it by so much.
struct Door {
    hole: Path,
    /// How far out the hole goes, each way from the flame, by 64ths of a turn from the right, clockwise.
    out: [f32; 64],
    trim: Vec<(Path, f32)>,
}

/// A double bass, a hundred and fifty across at its widest, its middle's in its belly.
const BASS: &str = "M0 150C78 150 130 102 130 32C130 -18 102 -44 74 -68C58 -84 58 -100 71 -116C93 -137 97 -160 89 -185C79 -214 42 -226 15 -238V-424C32 -434 32 -466 0 -474C-32 -466 -32 -434 -15 -424V-238C-42 -226 -79 -214 -89 -185C-97 -160 -93 -137 -71 -116C-58 -100 -58 -84 -74 -68C-102 -44 -130 -18 -130 32C-130 102 -78 150 0 150Z";

/// How far out a path goes from the origin, each way.
fn reaches(path: &Path) -> [f32; 64] {
    std::array::from_fn(|i| {
        let (s, c) = (i as f32 / 64.0 * TAU).sin_cos();
        path.runs.iter().flat_map(|run| (0..run.len()).map(|i| (run[i], run[(i + 1) % run.len()]))).filter_map(|(a, b)| {
            // Where the way out crosses this side.
            let (da, db) = (a.1 * c - a.0 * s, b.1 * c - b.0 * s);
            if da * db > 0.0 || da == db {
                return None;
            }
            let k = da / (da - db);
            let far = lerp(a.0, b.0, k) * c + lerp(a.1, b.1, k) * s;
            (far > 0.0).then_some(far)
        }).fold(0.0, f32::max)
    })
}

/// A way through the other way round, for it to be cut out of what's round it.
fn cut_out(path: &Path) -> Path {
    let mut p = path.clone();
    p.runs.iter_mut().filter(|r| area(r) > 0.0).for_each(|r| r.reverse());
    p
}

const DOORS: usize = 9;

impl Door {
    fn new(n: usize, wrong: bool) -> Door {
        let mut trim: Vec<(Path, f32)> = Vec::new();
        let hole = match n {
            0 => {
                // An arch, of stones.
                for i in 0..=8 {
                    let (s, c) = (PI + i as f32 / 8.0 * PI).sin_cos();
                    let (dx, dy) = (-s * 1.6, c * 1.6);
                    let (a, b) = ((c * 172.0, -40.0 + s * 172.0), (c * 226.0, -40.0 + s * 226.0));
                    trim.push((Path::of(vec![(a.0 - dx, a.1 - dy), (b.0 - dx, b.1 - dy), (b.0 + dx, b.1 + dy), (a.0 + dx, a.1 + dy)]), -0.10));
                }
                trim.push((Path::ring((0.0, -40.0), 226.0, 3.0, PI, TAU), -0.10));
                trim.push((Path::of(vec![(-19.0, -205.0), (-27.0, -284.0), (27.0, -284.0), (19.0, -205.0)]), 0.10));
                Path::svg("M-170 186V-40A170 170 0 0 1 170 -40V186Z")
            }
            1 => {
                // A stage door, open: the door itself, its bar, its glass with wire in it; and the lamp over it, which is off.
                trim.push((Path::of(vec![(-128.0, -190.0), (-238.0, -226.0), (-238.0, 226.0), (-128.0, 186.0)]), 0.10));
                trim.push((Path::of(vec![(-150.0, -150.0), (-216.0, -170.0), (-216.0, -60.0), (-150.0, -58.0)]), 0.34));
                for i in 0..4 {
                    let x = -163.0 - i as f32 * 14.0;
                    trim.push((Path::rect(x, -166.0, 1.8, 106.0), -0.04));
                }
                trim.push((Path::of(vec![(-134.0, 18.0), (-232.0, 22.0), (-232.0, 36.0), (-134.0, 30.0)]), 0.42));
                trim.push((Path::rect(-138.0, -200.0, 276.0, 10.0).and(Path::rect(128.0, -190.0, 10.0, 376.0)), 0.14));
                trim.push((Path::svg("M-34 -222H34L22 -256H-22Z"), 0.20));
                Path::rect(-128.0, -190.0, 256.0, 376.0)
            }
            2 => {
                // A curtain, parted: its folds hang from where it's held.
                for side in [-1.0f32, 1.0] {
                    for i in 0..7 {
                        let k = i as f32;
                        let (top, low) = (24.0 + k * 34.0, 196.0 + k * 26.0);
                        let run: Vec<P> = (0..=12).map(|j| j as f32 / 12.0).map(|v| (side * lerp(top, low, v * v * (3.0 - 2.0 * v)), lerp(-262.0, 118.0 + k * 9.0, v))).collect();
                        trim.push((Path::ribbon(&run, |v| 3.0 + 9.0 * v), if i % 2 == 0 { 0.13 } else { -0.10 }));
                    }
                }
                trim.push((Path::rect(-600.0, 178.0, 1200.0, 7.0), 0.22));
                Path::svg("M0 -240C-16 -90 -92 44 -178 92C-196 104 -200 130 -200 176H200C200 130 196 104 178 92C92 44 16 -90 0 -240Z")
            }
            3 => {
                // A theater's: a shell over the middle, and the footlights, none of them on.
                for i in 0..9 {
                    let a = PI + (i as f32 + 0.5) / 9.0 * PI;
                    trim.push((Path::ribbon(&[(a.cos() * 22.0, -206.0 + a.sin() * 18.0), (a.cos() * 74.0, -206.0 + a.sin() * 62.0)], |k| 3.0 + 9.0 * k), 0.24));
                }
                for i in 0..11 {
                    let x = -200.0 + i as f32 * 40.0;
                    trim.push((Path::svg("M-13 0A13 13 0 0 1 13 0Z").moved(&Map::shift(x, 176.0)), 0.30));
                }
                for k in 0..2 {
                    let r = k as f32 * 13.0;
                    trim.push((Path::rect(-252.0 - r, -128.0, 5.0, 310.0).and(Path::rect(247.0 + r, -128.0, 5.0, 310.0)), 0.16));
                }
                Path::svg("M-232 182V-116C-232 -160 -196 -178 -150 -178C-96 -178 -70 -204 0 -204C70 -204 96 -178 150 -178C196 -178 232 -160 232 -116V182Z")
            }
            4 => {
                // Cut to fit a double bass, by somebody who'd measured one. Once in a while it's been hung the wrong way up.
                let k = 1.30;
                let m = Map([k, 0.0, 0.0, 0.0, if wrong { -k } else { k }, 0.0]);
                trim.push((Path::rect(-600.0, -330.0, 1200.0, 4.0).and(Path::rect(-600.0, 214.0, 1200.0, 4.0)), -0.10));
                trim.push((Path::rect(-262.0, -330.0, 4.0, 544.0).and(Path::rect(258.0, -330.0, 4.0, 544.0)), -0.10));
                for (x, y) in [(-240.0, -308.0), (240.0, -308.0), (-240.0, 192.0), (240.0, 192.0)] {
                    trim.push((Path::circle((x, y), 5.0), 0.26));
                }
                Path::svg(BASS).moved(&m)
            }
            5 => {
                // A kitchen's: round, with a rim and its bolts.
                trim.push((Path::ring((0.0, -6.0), 202.0, 44.0, 0.0, TAU), 0.12));
                for i in 0..12 {
                    let (s, c) = ((i as f32 + 0.5) / 12.0 * TAU).sin_cos();
                    trim.push((Path::circle((c * 202.0, -6.0 + s * 202.0), 7.0), 0.34));
                }
                trim.push((Path::rect(-150.0, 262.0, 300.0, 70.0), 0.18));
                Path::circle((0.0, -6.0), 180.0)
            }
            6 => {
                // A lift: its gate pushed back, and over it the dial that says which floor.
                trim.push((Path::rect(-156.0, -190.0, 14.0, 376.0).and(Path::rect(142.0, -190.0, 14.0, 376.0)), 0.18));
                for i in 0..5 {
                    let y = -186.0 + i as f32 * 74.0;
                    for (a, b) in [((-216.0, y), (-160.0, y + 74.0)), ((-160.0, y), (-216.0, y + 74.0))] {
                        trim.push((Path::ribbon(&[a, b], |_| 5.0), 0.28));
                    }
                }
                trim.push((Path::svg("M-62 -206A62 62 0 0 1 62 -206Z"), 0.26));
                let (s, c) = (PI * 1.32).sin_cos();
                trim.push((Path::ribbon(&[(0.0, -208.0), (c * 50.0, -208.0 + s * 50.0)], |k| 7.0 - 5.0 * k), -0.10));
                Path::rect(-142.0, -190.0, 284.0, 376.0)
            }
            7 => {
                // Theirs: at the bottom of a wall, through the skirting board; over it, the paper, as far down as the hole.
                for i in -9..=9i32 {
                    let x = i as f32 * 62.0 - 9.0;
                    let low = (0..=6).rev().map(|j| x + j as f32 * 3.0).map(|x| (x, if x.abs() < 158.0 { -26.0 - 166.0 * (1.0 - (x / 158.0).powi(2)).sqrt() } else { 56.0 }));
                    trim.push((Path::of([(x, -700.0), (x + 18.0, -700.0)].into_iter().chain(low).collect()), if i % 2 == 0 { 0.07 } else { 0.03 }));
                }
                let board = |y: f32, tall: f32| Path::rect(-700.0, y, 542.0, tall).and(Path::rect(158.0, y, 542.0, tall));
                trim.push((board(56.0, 128.0).and(Path::rect(-700.0, 184.0, 1400.0, 132.0)), 0.13));
                trim.push((board(56.0, 5.0).and(board(78.0, 4.0)), 0.30));
                Path::svg("M-158 184V-26A158 166 0 0 1 158 -26V184Z")
            }
            _ => {
                // Somebody's been through it already, in a hurry, from the right: his snout, an ear, his fists, his feet and his tail.
                for (a, b) in [((-196.0, -96.0), (-268.0, -124.0)), ((-268.0, -124.0), (-300.0, -96.0)), ((214.0, 60.0), (276.0, 48.0)), ((276.0, 48.0), (312.0, 82.0)), ((-60.0, -246.0), (-92.0, -324.0)), ((96.0, -150.0), (170.0, -226.0))] {
                    trim.push((Path::ribbon(&[a, b], |k| 6.0 - 4.0 * k), -0.12));
                }
                Path::svg("M-196 -92C-186 -110 -166 -114 -150 -120C-140 -140 -112 -160 -82 -172C-106 -212 -90 -262 -44 -262C2 -262 20 -212 -4 -178C14 -160 24 -126 28 -92C84 -76 120 -34 126 -2C168 -18 196 -44 206 -88C210 -102 226 -100 225 -84C220 -30 184 12 134 28C136 58 130 84 122 102C142 116 160 124 176 126C188 102 214 102 219 126C224 152 198 178 170 180C130 182 96 166 72 146C40 160 4 160 -20 148C-40 172 -70 188 -104 190H-152C-178 190 -178 158 -152 156C-126 154 -104 140 -88 112C-104 92 -112 74 -113 54C-130 60 -146 64 -160 64C-198 66 -206 22 -170 18C-146 16 -128 14 -108 8C-104 -14 -96 -34 -84 -44C-112 -44 -142 -56 -160 -70C-186 -66 -206 -76 -196 -92Z")
            }
        };
        // Clockwise, as whatever it's cut out of is.
        let mut hole = hole;
        hole.runs.iter_mut().filter(|r| area(r) < 0.0).for_each(|r| r.reverse());
        Door { out: reaches(&hole), hole, trim }
    }

    /// How far outside its way through a place is, in its own units: less than none, inside it.
    fn past(&self, (x, y): P) -> f32 {
        let turn = (y.atan2(x) / TAU * 64.0).rem_euclid(64.0);
        let i = turn as usize % 64;
        x.hypot(y) - lerp(self.out[i], self.out[(i + 1) % 64], turn.fract())
    }
}

/// What of a shape faces the flame, as a line `wide` inside its edge, as light as `lit` says for how far from the flame it is.
fn rim(s: &mut Stage, path: &Path, from: P, wide: f32, ink: Rgb, lit: impl Fn(f32) -> f32) {
    const STEPS: usize = 12;
    let way = if path.runs.iter().map(|r| area(r)).sum::<f32>() < 0.0 { -1.0 } else { 1.0 };
    // What's as light is laid at once, so that where one side of it ends and the next begins doesn't show.
    let mut all: [Path; STEPS] = Default::default();
    for run in &path.runs {
        let n = run.len();
        // The way in from each side of it, and from each corner where it's round.
        let ways: Vec<P> = (0..n).map(|i| {
            let (a, b) = (run[i], run[(i + 1) % n]);
            let l = (b.0 - a.0).hypot(b.1 - a.1).max(1e-6);
            (-(b.1 - a.1) / l * way, (b.0 - a.0) / l * way)
        }).collect();
        let corner = |i: usize, own: P| {
            let (p, q) = (ways[(i + n - 1) % n], ways[i % n]);
            if p.0 * q.0 + p.1 * q.1 < 0.7 {
                return own;
            }
            let (x, y) = (p.0 + q.0, p.1 + q.1);
            let l = x.hypot(y).max(1e-6);
            (x / l, y / l)
        };
        for i in 0..n {
            let (a, b, own) = (run[i], run[(i + 1) % n], ways[i]);
            let to = (from.0 - (a.0 + b.0) / 2.0, from.1 - (a.1 + b.1) / 2.0);
            let far = to.0.hypot(to.1).max(1e-3);
            let faces = -(own.0 * to.0 + own.1 * to.1) / far;
            let k = ((lit(far) * faces.max(0.0).sqrt()).clamp(0.0, 1.0) * STEPS as f32).round() as usize;
            if faces > 0.02 && k > 0 && (b.0 - a.0).hypot(b.1 - a.1) > 0.02 {
                let (m, n) = (corner(i, own), corner(i + 1, own));
                let mut four = vec![a, b, (b.0 + n.0 * wide, b.1 + n.1 * wide), (a.0 + m.0 * wide, a.1 + m.1 * wide)];
                if area(&four) < 0.0 {
                    four.reverse();
                }
                all[k - 1].runs.push(four);
            }
        }
    }
    for (i, path) in all.iter().enumerate().filter(|(_, p)| !p.runs.is_empty()) {
        s.fill(path, &Map::ID, faint(ink, (i + 1) as f32 / STEPS as f32));
    }
}

/// `ink` on a shape, in dots eight apart that stand at 45 degrees about `at`: `of` says how much of a place is under it, by how far that is
/// from there.
fn dotted(s: &mut Stage, path: &Path, at: P, ink: Rgb, of: impl Fn(f32) -> f32) {
    const PITCH: f32 = 8.0;
    let sharp = s.k;
    // How big each dot is that's so many along and so many down from the first, either way.
    let [x0, y0, x1, y1] = path.bounds();
    let far = (x0.max(-90.0) - at.0).abs().max((x1.min(730.0) - at.0).abs()).hypot((y0.max(-90.0) - at.1).abs().max((y1.min(TALL + 90.0) - at.1).abs()));
    let n = (far / PITCH).clamp(0.0, 200.0) as usize + 2;
    let big: Vec<f32> = (0..n * n).map(|i| wide(of(((i / n) as f32).hypot((i % n) as f32) * PITCH))).collect();
    let near = |v: f32| (v + 1024.5) as i32 - 1024;
    s.each(path, &Map::ID, How::Over, |x, y| {
        let (dx, dy) = ((x - at.0) / PITCH * FRAC_1_SQRT_2, (y - at.1) / PITCH * FRAC_1_SQRT_2);
        let (u, v) = (dx + dy, dy - dx);
        let (i, j) = (near(u), near(v));
        let r = big[(i.unsigned_abs() as usize).min(n - 1) * n + (j.unsigned_abs() as usize).min(n - 1)];
        let (du, dv) = (u - i as f32, v - j as f32);
        let far = du * du + dv * dv;
        (ink, if far < (r + 0.1) * (r + 0.1) && r > 0.02 { ((r - far.sqrt()) * PITCH * sharp + 0.5).clamp(0.0, 1.0) } else { 0.0 })
    });
}

/// Somebody going by: so many pictures of a step and a step.
const STEPS: usize = 8;
/// Which way round his bass is on his back.
const BASS_TURN: f32 = -PI / 2.0;

struct Walker {
    roll: Roll,
    /// What he's carrying's got a double bass's shape.
    bass: bool,
}

/// A flat thing `z0` to `z1` thick, its outline round a middle it can all be seen from; `to` says where a place on it is.
fn plank(run: &[P], (z0, z1): (f32, f32), to: impl Fn(V3) -> V3, c: Rgb) -> Vec<Face> {
    let n = run.len().max(1);
    let mid = run.iter().fold((0.0, 0.0), |a, p| (a.0 + p.0 / n as f32, a.1 + p.1 / n as f32));
    let heart = to([mid.0, mid.1, (z0 + z1) / 2.0]);
    let mut out = Vec::with_capacity(n * 3);
    let mut face = |pts: [V3; 4]| {
        let way = norm(cross(sub(pts[1], pts[0]), sub(pts[2], pts[0])));
        let from = sub(mul(add(add(pts[0], pts[1]), add(pts[2], pts[3])), 0.25), heart);
        let way = if dot(way, from) < 0.0 { mul(way, -1.0) } else { way };
        out.push(Face { pts, n: way, mat: color(c), obj: pts, id: 0 });
    };
    for i in 0..n {
        let (a, b) = (run[i], run[(i + 1) % n]);
        for z in [z0, z1] {
            face([to([mid.0, mid.1, z]), to([a.0, a.1, z]), to([b.0, b.1, z]), to([b.0, b.1, z])]);
        }
        face([to([a.0, a.1, z0]), to([b.0, b.1, z0]), to([b.0, b.1, z1]), to([a.0, a.1, z1])]);
    }
    out
}

/// A double bass, `tall` from its foot to its scroll, as faces: `to` puts it where it stands (its foot at the origin, y up, its front -z).
fn a_bass(tall: f32, to: impl Fn(V3) -> V3 + Copy) -> Vec<Face> {
    let k = tall / 624.0;
    let run: Vec<P> = Path::svg(BASS).runs.into_iter().flatten().step_by(3).map(|(x, y)| (x * k, (150.0 - y) * k)).collect();
    // Its belly and its neck apart: from the middle of the one, all of the other can't be seen.
    let (belly, neck): (Vec<P>, Vec<P>) = (run.iter().copied().filter(|p| p.1 < 392.0 * k).collect(), vec![(-15.0, 380.0), (15.0, 380.0), (13.0, 576.0), (28.0, 592.0), (24.0, 616.0), (0.0, 624.0), (-24.0, 616.0), (-28.0, 592.0), (-13.0, 576.0)].into_iter().map(|(x, y)| (x * k, y * k)).collect());
    let mut out = plank(&belly, (-0.055 * tall / 1.2, 0.055 * tall / 1.2), to, [196, 196, 196]);
    out.extend(plank(&neck, (-0.045, -0.015), to, [70, 70, 70]));
    let z = -0.055 * tall / 1.2 - 0.003;
    let bar = |x0: f32, x1: f32, y0: f32, y1: f32| [[x0, y0, z], [x1, y0, z], [x1, y1, z], [x0, y1, z]].map(|p| to([p[0] * k, p[1] * k, p[2]]));
    let heart = to([0.0, tall * 0.3, 0.0]);
    for pts in [bar(-54.0, -42.0, 130.0, 210.0), bar(42.0, 54.0, 130.0, 210.0), bar(-34.0, 34.0, 118.0, 130.0), bar(-7.0, 7.0, 40.0, 380.0)] {
        let way = norm(cross(sub(pts[1], pts[0]), sub(pts[2], pts[0])));
        let way = if dot(way, sub(pts[0], heart)) < 0.0 { mul(way, -1.0) } else { way };
        out.push(Face { pts, n: way, mat: color(SOOT), obj: pts, id: 0 });
    }
    out
}

impl Walker {
    /// Photographed in each of his steps, `due` of them by now: he goes from the right to the left.
    fn develop(&mut self, due: f32, small: bool) {
        let bass = self.bass;
        self.roll.develop(STEPS, due, |n| Walker::step(bass, n, small));
    }

    fn step(bass: bool, n: usize, small: bool) -> Shoot {
        let a = n as f32 / STEPS as f32 * TAU;
        let (s, c) = a.sin_cos();
        let mut q = stands();
        q.facing = 1.42;
        q.hop = 0.022 * (2.0 * a).cos().abs();
        q.legs = [Leg { swing: 0.75 * s, splay: 0.0, knee: 0.5 * (-c).max(0.0), tap: 0.0 }, Leg { swing: -0.75 * s, splay: 0.0, knee: 0.5 * c.max(0.0), tap: 0.0 }];
        q.tail = 0.5 * s;
        let mut faces;
        if bass {
            // On his back, its front to us, and he's bent under it.
            (q.bend, q.nod, q.ears) = (0.42, -0.25, -0.4);
            arms_of(&mut q, [paw([0.20, 0.74, 0.14], [1.0, -0.4, 0.0], Grip::Fist), paw([0.20, 0.74, 0.14], [1.0, -0.4, 0.0], Grip::Fist)]);
            faces = mouse(q, &[], 0.0);
            let sway = 0.03 * s;
            faces.extend(a_bass(1.42, |p| on_body(&Squeak { bend: 0.0, ..q }, add([0.0, 0.42, 0.40], turn(turn([p[0], p[1] - 0.42, p[2]], [0.0, BASS_TURN, 0.0]), [0.42 + sway, 0.0, 0.0])))));
        } else {
            // His tray's level, whatever the rest of him's doing; and there's nothing on it.
            (q.bend, q.nod) = (0.02, -0.12);
            arms_of(&mut q, [paw([0.26, 0.50, -0.20], [1.0, -0.6, 0.0], Grip::Fist), paw([0.24, 0.93, -0.20], [1.0, -0.4, 0.0], Grip::Open)]);
            faces = mouse(q, &[Prop::Tailcoat], 0.0);
            let at = [-0.20, 1.055, 0.0];
            faces.extend(pipe(&[(at, 0.0), (add(at, [0.0, 0.001, 0.0]), 0.19), (add(at, [0.0, 0.020, 0.0]), 0.20), (add(at, [0.0, 0.021, 0.0]), 0.0)], 18, WIRE));
        }
        // From where he's going, mostly: he's between us and it.
        let lit = Lit { lamp: (norm(if bass { [-0.8, 0.35, -0.75] } else { [-0.9, 0.35, -0.35] }), 1.2), behind: (norm([0.7, 0.5, 0.7]), 0.7), round: 0.05, aim: [0.0, 0.7, 0.0], reach: 1.6 };
        let n = if small { 40 } else { 120 };
        Shoot::new(faces, Cam::new([0.0, 0.76, -6.0], [0.0, 0.76, 0.0], 17.0, 480, 480), (n, n), lit)
    }

    /// The step he's in, `k` of the way through two; and what's at a place in it, 0 to 1 each way.
    fn tone(&self, k: f32, u: f32, v: f32) -> [f32; 2] {
        self.roll.plates.get((k.rem_euclid(1.0) * STEPS as f32) as usize % STEPS).map_or([0.0; 2], |p| p.at(u, v))
    }
}

/// How much of the world he's in there is on his plate, from top to bottom, in his own meters; and how high its middle is.
const WALK: (f32, f32) = (1.794, 0.76);

// --- The bus --------------------------------------------------------------------------------------------------------------------------------

/// How long it is, and how far along it each of its five windows is from the one before. The first of them's this far from its front.
const LONG: f32 = 1280.0;
const APART: f32 = 245.0;
const FIRST: f32 = 60.0;
/// The one the light goes in at.
const HIS: usize = 3;
/// How much of what's behind a window there is to be seen, in meters, from its top to its bottom; and how high the middle of that is.
const SEAT: (f32, f32) = (0.84, 0.76);

/// Who's on it.
#[derive(Clone, Copy, PartialEq)]
enum Fare {
    /// In a tailcoat, and awake.
    Conductor,
    /// His cheek on the glass.
    Asleep,
    /// In a cap.
    Drum,
    /// Asleep, with nothing on his knees.
    Trumpeter,
    /// In the window seat. Whose it is stands.
    Bass,
    Nobody,
}

/// Two eyes shut: the line of each, for the dots to find.
fn shut(q: &Squeak) -> Vec<Face> {
    [-1.0f32, 1.0].into_iter().flat_map(|side| {
        let line: Vec<(V3, f32)> = (0..=8).map(|i| i as f32 / 8.0 * 2.0 - 1.0).map(|k| (on_head(q, [side * 0.092 + k * 0.042, 0.856 - 0.022 * (1.0 - k * k), -0.190 + 0.05 * (k * side + 0.4).max(0.0)]), 0.0095)).collect();
        pipe(&line, 6, SOOT)
    }).collect()
}

struct Rider {
    fare: Fare,
    roll: Roll,
}

impl Rider {
    /// Somebody who's awake is photographed again, looking at the light.
    fn takes(&self) -> usize {
        match self.fare {
            Fare::Conductor | Fare::Bass => 2,
            Fare::Nobody => 0,
            _ => 1,
        }
    }

    fn sits(fare: Fare, looks: bool, small: bool) -> Shoot {
        let mut q = stands();
        let mut faces = Vec::new();
        match fare {
            Fare::Conductor => {
                (q.facing, q.nod, q.ears) = if looks { (-0.75, 0.08, 0.7) } else { (0.30, -0.10, 0.2) };
                arms_of(&mut q, [paw([0.24, 0.80, -0.22], [1.0, -0.5, 0.0], Grip::Fist), paws::CLASP]);
                faces = mouse(q, &[Prop::Tailcoat], 0.1);
            }
            Fare::Asleep => {
                (q.at, q.nod, q.tilt, q.sway, q.blink, q.ears) = ([0.02, -0.02, -0.02], 0.02, 0.36, 0.12, 1.0, -0.6);
                faces = mouse(q, &[], 1.0);
                faces.extend(shut(&q));
            }
            Fare::Trumpeter => {
                (q.at, q.facing, q.nod, q.tilt, q.blink, q.ears) = ([0.0, 0.02, 0.0], -0.34, 0.20, -0.20, 1.0, -0.7);
                arms_of(&mut q, [paw([0.15, 0.40, -0.26], [1.0, -0.4, 0.2], Grip::Open), paw([0.15, 0.40, -0.26], [1.0, -0.4, 0.2], Grip::Open)]);
                faces = mouse(q, &[], 1.0);
                faces.extend(shut(&q));
            }
            Fare::Drum => {
                let (y, z) = (0.66, -0.02);
                let ring = |r: f32, z0: f32, z1: f32, c: Rgb| pipe(&[([0.0, y, z1], r), ([0.0, y, z0], r), ([0.0, y, z0 - 0.001], 0.0)], 40, c);
                faces.extend(ring(0.30, z, z + 0.30, [60, 60, 60]));
                faces.extend(ring(0.315, z - 0.03, z + 0.02, [96, 96, 96]));
                faces.extend(ring(0.283, z - 0.034, z - 0.03, [222, 222, 222]));
                for i in 0..8 {
                    let (sin, cos) = ((i as f32 + 0.5) / 8.0 * TAU).sin_cos();
                    let at = |r: f32, z: f32| [cos * r, y + sin * r, z];
                    faces.extend(pipe(&[(at(0.33, z - 0.05), 0.010), (at(0.33, z + 0.10), 0.010)], 6, WIRE));
                }
                // The cap: it's a little to one side.
                let tip = |p: V3| add([0.05, y + 0.285, z + 0.04], turn(p, [0.10, 0.0, -0.16]));
                faces.extend(pipe(&[([0.0, 0.0, 0.0], 0.150), ([0.0, 0.050, 0.0], 0.158), ([0.0, 0.085, 0.0], 0.140), ([0.0, 0.108, 0.0], 0.085), ([0.0, 0.115, 0.0], 0.0)].map(|(p, r)| (tip(p), r)), 20, [44, 44, 44]));
                let peak: Vec<P> = (0..=12).map(|i| i as f32 / 12.0 * PI).map(|a| (0.150 * a.cos(), 0.085 * a.sin())).collect();
                faces.extend(plank(&peak, (-0.008, 0.008), |p| tip([p[0], 0.004 - p[1] * 0.3 + p[2], -0.115 - p[1]]), [30, 30, 30]));
            }
            Fare::Bass => {
                faces.extend(a_bass(1.24, |p| add([-0.10, 0.20, -0.06], turn(p, [0.0, 0.16, 0.13]))));
                let mut q = Squeak { at: [0.30, 0.02, 0.42], ..stands() };
                (q.facing, q.nod, q.ears) = if looks { (-0.62, 0.28, 0.6) } else { (0.16, 0.02, 0.0) };
                arms_of(&mut q, [paw([0.27, 1.02, -0.02], [1.0, 0.0, 0.0], Grip::Fist), paw([0.18, 0.66, -0.26], [1.0, -0.4, 0.0], Grip::Open)]);
                faces.extend(mouse(q, &[Prop::BowTie], 0.1));
            }
            Fare::Nobody => {}
        }
        // What light there is on a bus is in its ceiling.
        let lit = Lit { lamp: (norm([0.25, 0.9, -0.55]), 0.95), behind: (norm([-0.5, 0.5, 0.6]), 0.30), round: 0.035, aim: [0.0, 0.95, 0.0], reach: 0.9 };
        let cam = Cam::new([0.0, SEAT.1 + 0.02, -2.6], [0.0, SEAT.1, 0.0], 2.0 * (SEAT.0 / 2.0 * 1.2 / 2.6).atan().to_degrees(), 480, 480);
        let n = if small { 32 } else { 112 };
        Shoot::new(faces, cam, (n, n), lit)
    }
}

struct Bus {
    seed: u32,
    riders: Vec<Rider>,
    /// Its side, with its windows out of it; from its front, at 0.
    side: Path,
    /// Where a window's top is and how tall and wide it is; and where the name is, and how big.
    pane: (f32, f32, f32),
    name: (P, f32),
    small: bool,
}

/// A trumpet, side on; a hat; and one shoe.
const LEFT: [&str; 3] = [
    "M-52 -20C-46 -9 -36 -4 -21 -3H-10V-13H-5V-3H-1V-13H4V-3H8V-13H13V-3H47V-6H52V4H47V2H25C27 13 20 18 10 18H-10C-20 18 -26 12 -23 3C-36 5 -46 9 -52 20Z",
    "M-46 10C-40 5 -33 5 -26 4C-27 -10 -24 -24 -13 -24C-6 -24 -5 -20 0 -20C5 -20 6 -24 13 -24C24 -24 27 -10 26 4C33 5 40 5 46 10C30 18 -30 18 -46 10Z",
    "M-40 14C-42 2 -34 -2 -24 -4C-14 -6 -8 -14 -4 -26C4 -22 16 -22 25 -27C28 -16 28 -4 30 14H20V9C10 12 2 14 -6 14Z",
];

impl Bus {
    fn new(air: &Air, small: bool) -> Bus {
        let mut fares = [Fare::Conductor, Fare::Asleep, Fare::Drum, Fare::Bass];
        for i in 0..fares.len() {
            let j = i + pick(air, 300 + i as u32, fares.len() - i);
            fares.swap(i, j);
        }
        let mut all: Vec<Fare> = fares.to_vec();
        all.insert(HIS, Fare::Trumpeter);
        if wrong(air, 4) {
            // Some nights there's nobody on it at all, but for the drum.
            all = (0..5).map(|i| if i == HIS { Fare::Drum } else { Fare::Nobody }).collect();
        }
        let pane = if small { (6.0, 184.0, 214.0) } else { (44.0, 196.0, 205.0) };
        // Under the windows, and in the middle of the picture when it's stopped.
        let name = if small { ((-STOP + 98.0, 206.0), 200.0) } else { ((-STOP + 181.0, 282.0), 110.0) };
        let mut side = Path::svg("M64 -60H1280V474C1280 500 1262 520 1240 520H40C18 520 0 500 0 474V330C0 180 30 40 64 -60Z");
        for i in 0..5 {
            side = side.and(cut_out(&Path::round(FIRST + APART * i as f32, pane.0, pane.2, pane.1, 20.0)));
        }
        Bus { seed: air.seed, riders: all.into_iter().map(|fare| Rider { fare, roll: Roll::default() }).collect(), side, pane, name, small }
    }

    /// Photographs them, `due` of it by now, from the front of the bus to the back, since that's how they come by.
    fn develop(&mut self, due: f32) {
        let small = self.small;
        let all: usize = self.riders.iter().map(|r| r.takes() * PARTS).sum();
        let done: usize = self.riders.iter().map(|r| r.roll.done()).sum();
        let goal = (due.clamp(0.0, 1.0) * all as f32).ceil() as usize;
        for _ in 0..goal.saturating_sub(done).max(1) {
            let Some(r) = self.riders.iter_mut().find(|r| r.roll.plates.len() < r.takes()) else { return };
            let (want, fare) = (r.takes(), r.fare);
            r.roll.develop(want, 0.0, |n| Rider::sits(fare, n == 1, small));
        }
    }

    fn ready(&self) -> bool {
        self.riders.iter().all(|r| r.roll.plates.len() >= r.takes())
    }

    /// How light it is at a place in window `n`, from its top left corner: who's there, and the rest of the bus behind him. `lean` is how far
    /// the stop has thrown everybody, and `looks` how far round they've turned to the light.
    fn tone(&self, n: usize, (x, y): P, lean: f32, looks: f32) -> f32 {
        let (_, tall, wide) = self.pane;
        let (u, v) = (x / wide, y / tall);
        let mut t = lerp(0.92, 0.74, v);
        if v < 0.085 {
            // The lamps along its ceiling.
            t = if (u * 2.0 + n as f32 * 0.4).fract() < 0.8 { 1.0 } else { 0.62 };
        } else if v < 0.11 {
            t = 0.52;
        }
        // A rail to hold on to, and the back of a seat.
        if (u - 0.90).abs() < 0.013 {
            t = 0.45;
        }
        let back = ((u - 0.5) / 0.43).abs().powi(5) + ((v - 1.16) / 0.42).abs().powi(5);
        if back < 1.0 && self.riders.get(n).is_some_and(|r| r.fare != Fare::Bass) {
            t = if back > 0.80 { 0.62 } else { 0.50 };
        }
        // Whoever it is: the higher up him, the further he's thrown.
        let Some(r) = self.riders.get(n) else { return t };
        let on = |p: &Plate| p.at((x - wide / 2.0 - lean * (1.0 - v)) / tall / 1.2 + 0.5, (v - 0.5) / 1.2 + 0.5);
        let who = match &r.roll.plates[..] {
            [] => return t,
            [one] => on(one),
            [a, b, ..] if looks > 0.0 => {
                let (a, b) = (on(a), on(b));
                [lerp(a[0], b[0], looks), lerp(a[1], b[1], looks)]
            }
            [a, ..] => on(a),
        };
        // He's darker than what's behind him, and there's a line round him.
        let edge = 1.0 - (who[1] * 2.0 - 1.0).abs();
        lerp(t, who[0] / who[1].max(0.05) * 0.86, smooth(who[1])) * (1.0 - 0.75 * edge)
    }
}

/// Where its front is while it's stopped.
const STOP: f32 = -410.0;

/// Where its front is, `f` frames in; and how hard it's braking: less than none, as it pulls away.
fn front(f: f32) -> (f32, f32) {
    const BRAKES: f32 = 10.0;
    const STOPS: f32 = 40.0;
    const GOES: f32 = 68.0;
    let long = STOPS - BRAKES;
    let fast = 42.0;
    if f < BRAKES {
        (STOP + fast * long / 2.0 + (BRAKES - f) * fast, 0.0)
    } else if f < STOPS {
        let left = STOPS - f;
        (STOP + fast * left * left / (2.0 * long), smooth(span(f, BRAKES, 8.0)))
    } else {
        // Everybody's thrown back again when it's stopped, and then as it goes.
        let gone = (f - GOES).max(0.0);
        (STOP - 1.11 * gone * gone, (1.0 - smooth(span(f, STOPS, 7.0))) - smooth(span(f, GOES, 8.0)))
    }
}

// --- The clock ------------------------------------------------------------------------------------------------------------------------------

/// How far it is from its middle to its edge: it's far bigger than the picture.
const DIAL: f32 = 635.0;
/// How far over its middle the window with the moon in it is, and how far across from its own middle.
const WINDOW: (f32, f32) = (164.0, 90.0);

/// The time by the PC's own clock: how far round each of a clock's three hands is, the hours' first; and how far into its month the moon is,
/// new at 0 and full at a half.
fn correct_time() -> ([f32; 3], f32) {
    // SAFETY: it only fills in what it gives back.
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    let (h, m, sec) = (f32::from(t.wHour), f32::from(t.wMinute), f32::from(t.wSecond));
    // The seconds go in steps, each over before it's seen.
    let sec = sec - 1.0 + smooth(span(f32::from(t.wMilliseconds), 0.0, 90.0));
    let minutes = m + sec.max(0.0) / 60.0;
    let unix = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64());
    // From a new moon there was, by how long they are apart.
    let month = ((unix - 947_182_440.0) / 86_400.0).rem_euclid(29.530_588_853) / 29.530_588_853;
    ([(h % 12.0 + minutes / 60.0) / 12.0, minutes / 60.0, sec / 60.0], month as f32)
}

/// How big across from its middle the moon is, for there to be as much of it lit as there is of anything yellow: the thinner it is, the
/// bigger.
fn moon_wide(month: f32) -> Option<f32> {
    let lit = (1.0 - (month * TAU).cos()) / 2.0;
    let r = (AREA / (PI * lit.max(1e-4))).sqrt();
    (r <= 78.0).then_some(r)
}

/// Tonight's: what of it's lit; and when that's nothing, a ring round where it is, that's `shut` so far, up to a disc.
fn moon(month: f32, shut: f32) -> (Yellow, P) {
    let half = |a: f32, x: f32, r: f32| (r * a.sin() * x, -r * a.cos());
    let run: Vec<P> = match moon_wide(month) {
        Some(r) => {
            // Down its lit edge, and back up the line between the light and the dark. It's the right that's lit while it grows.
            let side = if month < 0.5 { 1.0 } else { -1.0 };
            let line = (month * TAU).cos() * side;
            (0..=60).map(|i| half(i as f32 / 60.0 * PI, side, r)).chain((1..60).rev().map(|i| half(i as f32 / 60.0 * PI, line, r))).collect()
        }
        None => {
            let ring = |i: i32, r: f32| half(i as f32 / 90.0 * TAU, 1.0, r);
            let inside = 79.5 * (1.0 - shut.clamp(0.0, 1.0));
            let outside = (inside * inside + AREA / PI).sqrt();
            (0..=90).map(|i| ring(i, outside)).chain((0..=90).rev().map(|i| ring(i, inside))).collect()
        }
    };
    // Where its own middle is from the middle of what's lit of it.
    let y = Yellow::of(&run);
    let left = |run: &[P]| run.iter().map(|p| p.0).fold(f32::MAX, f32::min);
    (y.clone(), (left(&run) - left(&y.0), 0.0))
}

/// Its hands: four pairs, the hours' and the minutes' of each, pointing up from their middle; what they're of, where there's a second ink.
fn hands(set: usize) -> [Path; 2] {
    match set {
        // Two plain ones, that end square.
        0 => [Path::svg("M-13 74V-330H13V74Z"), Path::svg("M-8 96V-540H8V96Z")],
        // Two with a ring near the end, and a leaf past that.
        1 => [
            Path::svg("M-8 84L-5 -236H5L8 84Z").and(Path::ring((0.0, -262.0), 24.0, 11.0, 0.0, TAU)).and(Path::svg("M-6 -286C-26 -300 -20 -322 0 -356C20 -322 26 -300 6 -286Z")),
            Path::svg("M-7 104L-3.5 -420H3.5L7 104Z").and(Path::ring((0.0, -440.0), 18.0, 9.0, 0.0, TAU)).and(Path::svg("M-4 -458C-15 -472 -11 -500 0 -548C11 -500 15 -472 4 -458Z")),
        ],
        // Two swords.
        2 => [Path::svg("M0 92L-22 -40L0 -344L22 -40Z"), Path::svg("M0 118L-15 -50L0 -552L15 -50Z")],
        // A double bass, and what it's played with.
        _ => [
            Path::svg(BASS).moved(&put(0.0, -16.0, 0.62, 0.0)),
            Path::svg("M-5 130H12V104H5L4 -548H-3L-4 104H-5Z").and(Path::svg("M-13 96C-15 -120 -12 -360 -3 -536L-6 -536C-20 -360 -23 -120 -20 96Z")),
        ],
    }
}

/// Where its middle is, `f` frames in: up from under the picture, slower as the moon goes by, stopped for the name; and off by the top.
fn dial(f: f32, stop: f32) -> f32 {
    const STOPS: f32 = 52.0;
    const GOES: f32 = 73.0;
    if f < GOES {
        let left = (STOPS - f).max(0.0) / STOPS;
        stop + 400.0 * left * left + 600.0 * left.powi(6)
    } else {
        stop - 1.62 * (f - GOES).powi(2)
    }
}

// --- What she does to a video -------------------------------------------------------------------------------------------------------------

/// The video in her inks, and what that takes from one picture to the next.
struct Night {
    /// The color of each place in a tile of the screen's dots, by how light it is there; and which inks that's in.
    table: Vec<[u8; 4]>,
    /// How far each place in the tile is from the middle of the nearest dot.
    tile: [f32; 64],
    inks: usize,
    /// How light each place was in the last picture; in the last one before a cut, while that's still going; and the two together.
    was: Vec<u8>,
    held: Vec<u8>,
    both: Vec<u8>,
    /// How much lighter than it was it's printed: a dark video still has something in it that's as pale as paper. And how much of the daylight
    /// is taken out of one that's bright: what's between dark and light goes darker, and what's lightest stays.
    push: f32,
    day: f32,
    at: f64,
    cut: f64,
}

/// How long a cut takes: it's a dissolve.
const DISSOLVE: f64 = 20.0 / 30.0;
/// How far round the flame it lights what's there.
const REACH: f32 = 130.0;

/// How light a pixel is.
#[inline(always)]
fn gray(p: &[u8; 4]) -> u8 {
    ((u32::from(p[2]) * 77 + u32::from(p[1]) * 150 + u32::from(p[0]) * 29) >> 8) as u8
}

impl Night {
    fn new() -> Night {
        Night { table: Vec::new(), tile: [0.0; 64], inks: 0, was: Vec::new(), held: Vec::new(), both: Vec::new(), push: 1.0, day: 0.0, at: 0.0, cut: f64::MIN }
    }

    /// In what's darkest, dots of the middle ink; past that the ink itself, up to the paper.
    fn color(inks: &Inks, v: f32, cover: impl Fn(f32) -> f32) -> Rgb {
        const DARK: f32 = 0.36;
        let v = v.powf(1.10);
        if v < DARK {
            return mix(inks.dark, inks.mid, cover((v / DARK).powf(1.25)) * lerp(0.75, 1.0, v / DARK));
        }
        let k = (v - DARK) / (1.0 - DARK);
        mix(inks.mid, inks.light, (k * k * 0.5 + k * 0.55).min(1.0))
    }

    fn mixed(&mut self, which: usize, small: bool) {
        let inks = &INKS[which.min(INKS.len() - 1)];
        // Two dots to a tile of eight by eight, so that they stand at 45 degrees.
        self.tile = std::array::from_fn(|i| {
            let (x, y) = ((i & 7) as f32 + 0.5, (i >> 3) as f32 + 0.5);
            [(0.0, 0.0), (8.0, 0.0), (0.0, 8.0), (8.0, 8.0), (4.0, 4.0)].iter().map(|c: &P| (x - c.0).hypot(y - c.1)).fold(f32::MAX, f32::min)
        });
        self.table = (0..64 * 256).map(|i| {
            let (far, v) = (self.tile[i >> 8], (i & 255) as f32 / 255.0);
            let [r, g, b] = Night::color(inks, v, |t| if small { t } else { (wide(t) * 5.657 - far + 0.5).clamp(0.0, 1.0) });
            [b, g, r, 255]
        }).collect();
        self.inks = which;
    }

    /// `bare` is how much of it is to be left as it is, and `lamp` where the flame was last, if it's lit.
    fn lay(&mut self, s: &mut Stage, which: usize, now: f64, bare: f32, lamp: Option<P>) {
        let (w, h, k) = (s.w, s.h, s.k);
        if self.table.is_empty() || self.inks != which {
            self.mixed(which, s.small());
        }
        let Night { table, tile, was, held, both, push, day, at, cut, .. } = self;
        let gone = now - *at;
        let fresh = was.len() != w * h || !(0.0..0.2).contains(&gone);
        *at = now;
        was.resize(w * h, 0);
        let going = |cut: f64| (0.0..DISSOLVE).contains(&(now - cut));
        let px = s.pixels_mut().as_chunks_mut::<4>().0;
        let printed = |v: u8, push: f32, day: f32| {
            let v = ((u32::from(v) * (push * 256.0) as u32) >> 8).min(255);
            (v - ((v * (255 - v) * (day * 256.0) as u32) >> 16)) as u8
        };
        // How light it is and how far that is from what it was, looked at here and there: a cut's most of it at once.
        let (dx, dy) = ((w / 32).max(1), (h / 24).max(1));
        let (mut far, mut n, mut all, mut light) = (0u32, 0u32, 0u32, [0u32; 256]);
        for y in (dy / 2..h).step_by(dy) {
            for i in (y * w + dx / 2..(y + 1) * w).step_by(dx) {
                let v = gray(&px[i]);
                far += u32::from(printed(v, *push, *day).abs_diff(was[i]));
                light[usize::from(v)] += 1;
                all += u32::from(v);
                n += 1;
            }
        }
        let mut over = n / 40;
        let top = light.iter().enumerate().rev().find(|(_, n)| {
            over = over.saturating_sub(**n);
            over == 0
        }).map_or(255, |(v, _)| v);
        let to = ((226.0 / top.max(1) as f32).clamp(1.0, 1.5), 0.85 * smooth(span(all as f32 / n.max(1) as f32, 70.0, 60.0)));
        let is_cut = !fresh && far > n * 30;
        if is_cut && !(going(*cut) && held.len() == w * h) {
            held.clone_from(was);
            *cut = now;
        }
        let old = if fresh || is_cut { 0.0 } else { (-gone as f32 * 3.0).exp() };
        (*push, *day) = (lerp(to.0, *push, old), lerp(to.1, *day, old));
        let (push_as, day_as) = (*push, *day);
        for (p, o) in px.iter().zip(was.iter_mut()) {
            *o = printed(gray(p), push_as, day_as);
        }
        // The one before's still there, less and less.
        let of: &[u8] = if going(*cut) && held.len() == w * h {
            let k = ((1.0 - smooth(((now - *cut) / DISSOLVE) as f32)) * 256.0) as u16;
            both.resize(w * h, 0);
            for ((o, a), b) in both.iter_mut().zip(held.iter()).zip(was.iter()) {
                *o = ((u16::from(*a) * k + u16::from(*b) * (256 - k)) >> 8) as u8;
            }
            both
        } else {
            was
        };
        let much = ((1.0 - bare.clamp(0.0, 1.0)) * 256.0) as u16;
        let near = lamp.map(|(x, y)| (x * k, y * k, REACH * k));
        let tiny = s.small();
        let px = s.pixels_mut().as_chunks_mut::<4>().0;
        for (y, (row, v)) in px.chunks_exact_mut(w).zip(of.chunks_exact(w)).enumerate() {
            let line = &table[(y & 7) << 11..][..2048];
            let ink = |x: usize, v: u8| line[(x & 7) << 8 | usize::from(v)];
            if much < 256 {
                for (x, (p, v)) in row.iter_mut().zip(v).enumerate() {
                    let c = ink(x, *v);
                    *p = std::array::from_fn(|i| ((u16::from(p[i]) * (256 - much) + u16::from(c[i]) * much) >> 8) as u8);
                }
                continue;
            }
            for (x, (p, v)) in row.iter_mut().zip(v).enumerate() {
                *p = ink(x, *v);
            }
            let Some((cx, cy, r)) = near else { continue };
            // What the flame lights, in dots of its own that are the nearer the bigger, on the same screen: each is as if it were lighter there.
            let dy = y as f32 + 0.5 - cy;
            let half = (r * r - dy * dy).max(0.0).sqrt();
            let (from, to) = ((cx - half).max(0.0) as usize, ((cx + half).max(0.0) as usize).min(w));
            for (x, (p, v)) in row.iter_mut().zip(v).enumerate().take(to).skip(from) {
                let dx = x as f32 + 0.5 - cx;
                let lit = 1.0 - (dx * dx + dy * dy) / (r * r);
                let there = if tiny { 0.45 * lit * lit } else { ((0.60 * lit).max(0.0) * 5.657 - tile[(y & 7) << 3 | (x & 7)] + 0.2).clamp(0.0, 1.0) };
                if there > 0.0 {
                    *p = ink(x, (f32::from(*v) + (40.0 + 0.50 * f32::from(*v)) * there).min(255.0) as u8);
                }
            }
        }
    }
}

// --- Words --------------------------------------------------------------------------------------------------------------------------------

/// A line of words: where its capitals' tops start, and how tall they are.
struct Said {
    word: Rc<Word>,
    at: P,
    cap: f32,
}

impl Said {
    fn wide(&self) -> f32 {
        self.word.wide * self.cap
    }

    /// Each of its letters as lit as `lit` says for where it is along it: the middle ink in the dark, and pale by a light.
    fn say(&self, s: &mut Stage, inks: &Inks, much: f32, lit: impl Fn(P) -> f32) {
        if much <= 0.0 {
            return;
        }
        let all: Vec<i32> = self.word.letters.iter().map(|l| (lit((self.at.0 + (l.x + l.wide / 2.0) * self.cap, self.at.1 + self.cap / 2.0)).clamp(0.0, 1.0) * 24.0).round() as i32).collect();
        let ink = |k: i32| faint(mix(inks.ramp(0.42), LETTER, k as f32 / 24.0), much);
        if all.windows(2).all(|two| two[0] == two[1]) {
            s.say(&self.word, self.at, self.cap, Set::Left, ink(all.first().copied().unwrap_or(0)));
            return;
        }
        for (l, k) in self.word.letters.iter().zip(all) {
            s.fill(&l.path, &put(self.at.0 + l.x * self.cap, self.at.1, self.cap, 0.0), ink(k));
        }
    }
}

/// `text` in lines no wider than `wide`, and no more than `most` of them, as near one length as they go: as tall as `caps` has it first, or
/// as small as it has it last, and cut short past that; `track` is the room between its letters. It's all set once, and then cut up.
fn set_in(cast: &'static Cast, text: &str, caps: &[f32], wide: f32, most: usize, track: f32) -> (Vec<Rc<Word>>, f32) {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    // These have the letters of Europe's languages, and the marks that go with them.
    let ours = text.chars().all(|c| matches!(c as u32, 0..=0x24f | 0x370..=0x52f | 0x1e00..=0x1fff | 0x2010..=0x2044 | 0x20ac));
    let cast = if ours { cast } else { cast_for(&text, cast) };
    let all = word(cast, &text, track);
    let least = caps.last().copied().unwrap_or(12.0);
    if text.chars().any(from_the_right) {
        // Its last letters are the first along the line, so it's its words that are cut up.
        let lines = caps.iter().map(|cap| (wrapped(cast, &text, wide / cap, track), *cap)).find(|(l, cap)| l.len() <= most && l.iter().all(|l| l.wide * cap <= wide));
        return lines.unwrap_or_else(|| {
            let (word, cap) = fitted(cast, &text, least, least, wide, track);
            (vec![word], cap)
        });
    }
    // After which of its letters a line may end: the last before a space; or any, in what's written without them, but what begins or ends there.
    let far = |c: char| matches!(c as u32, 0x2e80..=0xd7ff | 0xf900..=0xfaff | 0xff00..=0xffef);
    let chars: Vec<char> = text.chars().collect();
    let ends: Vec<bool> = chars.iter().enumerate().filter(|(_, c)| **c != ' ').map(|(i, c)| {
        chars.get(i + 1).is_none_or(|next| *next == ' ' || ((far(*c) || far(*next)) && !"、。，．！？」』）〉》】ーっゃゅょッャュョァィゥェォ々,.!?)".contains(*next) && !"「『（〈《【(".contains(*c)))
    }).collect();
    let n = all.letters.len();
    if n == 0 || ends.len() != n {
        // There's something in it that isn't drawn, so what's which can't be told: it's on one line.
        let (word, cap) = fitted(cast, &text, caps.first().copied().unwrap_or(least), least, wide, track);
        return (vec![word], cap);
    }
    let long = |from: usize, to: usize| all.letters[to - 1].x + all.letters[to - 1].wide - all.letters[from].x;
    let cut = |from: usize, to: usize| Word {
        letters: all.letters[from..to].iter().map(|l| Letter { x: l.x - all.letters[from].x, ..l.clone() }).collect(),
        wide: long(from, to),
    };
    // Where each line ends, if none's longer than `wide`; or where one's cut in the middle of a word, if they may be.
    let lines = |wide: f32, anywhere: bool| -> Option<Vec<usize>> {
        let (mut out, mut from) = (Vec::new(), 0);
        while from < n {
            let fit = (from + 1..=n).take_while(|to| long(from, *to) <= wide).last().unwrap_or(from + 1);
            let to = if fit == n { Some(n) } else { (from + 1..=fit).rev().find(|to| ends[to - 1]) };
            let to = if anywhere { to.unwrap_or(fit) } else { to.filter(|to| long(from, *to) <= wide)? };
            out.push(to);
            from = to;
        }
        Some(out)
    };
    for cap in caps {
        let wide = wide / cap;
        let Some(mut best) = lines(wide, false).filter(|l| l.len() <= most) else { continue };
        if best.len() > 1 {
            for i in 1..60 {
                match lines(wide - 0.5 * i as f32, false) {
                    Some(next) if next.len() == best.len() => best = next,
                    _ => break,
                }
            }
        }
        let mut from = 0;
        return (best.into_iter().map(|to| Rc::new(cut(std::mem::replace(&mut from, to), to))).collect(), *cap);
    }
    let wide = wide / least;
    let mut from = 0;
    let mut out = Vec::new();
    for (i, to) in lines(wide, true).unwrap_or_default().into_iter().take(most.max(1)).enumerate() {
        if i + 1 < most || to == n {
            out.push(Rc::new(cut(from, to)));
        } else {
            let dots = word(cast, "…", track);
            let to = (from + 1..=to).rev().find(|to| long(from, *to) + dots.wide <= wide).unwrap_or(from + 1);
            let mut last = cut(from, to);
            last.letters.extend(dots.letters.iter().map(|l| Letter { x: l.x + last.wide, ..l.clone() }));
            last.wide += dots.wide;
            out.push(Rc::new(last));
        }
        from = to;
    }
    (out, least)
}

/// The dark come nearer, behind some words: all of it where they are, and past them, dots that are the smaller the further out. Where the edge
/// of the picture's near, it's in from there. It comes from `from`, as far as `k` says.
fn dusk(s: &mut Stage, inks: &Inks, [x0, y0, x1, y1]: [f32; 4], from: P, k: f32) {
    if k <= 0.0 {
        return;
    }
    const EDGE: f32 = 92.0;
    let (x0, y1) = (if x0 < 90.0 { -EDGE } else { x0 }, if y1 > 400.0 { TALL + EDGE } else { y1 });
    let screen = Screen { pitch: 8.0, turn: PI / 4.0, at: (320.0, 240.0) };
    let over = [(x0 - EDGE).max(0.0), (y0 - EDGE).max(0.0), (x1 + EDGE).min(640.0), (y1 + EDGE).min(TALL)];
    let far = [(over[0], over[1]), (over[2], over[1]), (over[2], over[3]), (over[0], over[3])].iter().map(|p| (p.0 - from.0).hypot(p.1 - from.1)).fold(0.0, f32::max) + 90.0;
    let inside = [x0 + 6.0, y0 + 6.0, x1 - 6.0, y1 - 6.0];
    if k >= 1.0 {
        flat(s, &Path::rect(inside[0], inside[1], inside[2] - inside[0], inside[3] - inside[1]), &Map::ID, inks.dark);
    }
    screen.each(over, |p| {
        if k >= 1.0 && p.0 > inside[0] + 6.0 && p.0 < inside[2] - 6.0 && p.1 > inside[1] + 6.0 && p.1 < inside[3] - 6.0 {
            return;
        }
        let out = (x0 - p.0).max(p.0 - x1).max(0.0).hypot((y0 - p.1).max(p.1 - y1).max(0.0)) / EDGE;
        let cover = (1.0 - out).max(0.0).powf(1.35) * smooth(span(far * k - (p.0 - from.0).hypot(p.1 - from.1), -10.0, 90.0));
        if cover > 0.004 {
            dot_at(s, p, wide(cover) * screen.pitch * 1.03, inks.dark);
        }
    });
}

struct Song {
    of: String,
    lines: Vec<Said>,
    names: usize,
    rule: (P, f32),
}

impl Song {
    fn set(of: String, lines: &Lines) -> Song {
        const X: f32 = BEGINS;
        // Short of the mark; and as low as leaves room for what hangs under the last line.
        const WIDE_AS: f32 = 408.0;
        const LOW: f32 = SAFE[3] - 3.0;
        let (title, cap) = set_in(&SONGS, lines.title, &[19.0, 17.0, 15.0], WIDE_AS, 2, 0.0);
        let long = title.iter().map(|w| w.wide * cap).fold(0.0, f32::max).max(84.0);
        // From the bottom up: whose video it is, at the end; what it's from; who it's by; the rule; and its name.
        let mut y = LOW;
        let mut under = Vec::new();
        let small: [(&str, f32); 3] = [(lines.artist, 12.5), (lines.source, 9.5), (if lines.closing { lines.by } else { "" }, 9.5)];
        for (text, cap) in small.into_iter().rev().filter(|(text, _)| !text.trim().is_empty()) {
            let (words, cap) = set_in(&PEOPLE, text, &[cap, cap * 0.9, cap * 0.8], WIDE_AS, 1, 0.03);
            under.extend(words.into_iter().take(1).map(|word| Said { word, at: (X, y - cap), cap }));
            y -= cap + 8.0;
        }
        let thick = AREA / long;
        y -= 4.0 + thick / 2.0;
        let rule = ((X, y), long);
        y -= thick / 2.0 + 10.0;
        let n = title.len();
        let mut all: Vec<Said> = title.into_iter().enumerate().map(|(i, word)| Said { word, at: (X, y - cap - (n - 1 - i) as f32 * cap * 1.62), cap }).collect();
        all.extend(under.into_iter().rev());
        Song { of, lines: all, names: n, rule }
    }
}

/// A fact, set: where, and where its full stop is.
struct Fact {
    of: String,
    lines: Vec<Said>,
    over: [f32; 4],
    stop: P,
}

impl Fact {
    fn set(text: &str, heads: &[(P, f32)]) -> Fact {
        const DOWN: f32 = 28.0;
        let (words, cap) = set_in(&SONGS, text.trim_end_matches(['.', ' ', '。', '۔']), &[14.0, 13.0, 12.0], 348.0, 3, 0.0);
        let (n, x) = (words.len() as f32, BEGINS);
        let long = words.iter().map(|w| w.wide * cap).fold(0.0, f32::max);
        let last = words.last().map_or(0.0, |w| w.wide * cap);
        let size = (long.max(last + 54.0), (n - 1.0) * DOWN + cap);
        // Low, if nobody's face is there; or in the middle, or high.
        let lies = |y: f32| [x - 14.0, y - 16.0, x + size.0 + 14.0, y + size.1 + 22.0];
        let on = |y: f32| {
            let [x0, y0, x1, y1] = lies(y);
            heads.iter().map(|((x, y), r)| (r * 0.6 - (x0 - x).max(x - x1).max(0.0).hypot((y0 - y).max(y - y1).max(0.0))).max(0.0)).sum::<f32>()
        };
        let y = [428.0 - size.1, 64.0, 236.0 - size.1 / 2.0].into_iter().min_by(|a, b| on(*a).total_cmp(&on(*b))).unwrap_or(330.0);
        let lines = words.into_iter().enumerate().map(|(i, word)| Said { word, at: (x, y + i as f32 * DOWN), cap }).collect();
        Fact { of: text.to_string(), lines, over: lies(y), stop: (x + last + 9.0 + 22.0, y + size.1 - 3.0) }
    }
}

// --- The house ----------------------------------------------------------------------------------------------------------------------------

pub(in super::super) struct Tallow {
    night: Night,
    /// Whether it's a set's, all that's been got ready; and which play it is, and since when.
    small: bool,
    play: Option<(u32, f64)>,
    sitters: [Option<Box<Sitter>>; 5],
    /// The name by night.
    name: Option<Plate>,
    /// The doors of the play they were made for, and who goes by between them, if anybody does.
    doors: Option<(u32, Vec<Door>)>,
    walker: Option<Walker>,
    bus: Option<Bus>,
    /// Whoever's hanging on to the clock.
    hanger: Option<Roll>,
    song: Option<Song>,
    fact: Option<Fact>,
    /// Until when the flame's away from the mark, when whatever has it last said so, and where it was taken from.
    away: Option<(f64, f64, P)>,
    /// Where it was last, and when; and when it was lit.
    lit: Option<(P, f64)>,
    /// When it was last drawn: there's one to a picture, and after a jump in time what's to have it can come on while it's still on the mark.
    shone: Option<f64>,
    struck: f64,
    /// Whoever in the crowd has it: since when, and where he is and how big his head is.
    holder: Option<(f64, P, f32)>,
    /// When the mark was last drawn, and how much of it.
    marked: Option<(f64, f32)>,
}

pub(in super::super) fn new() -> Tallow {
    Tallow { night: Night::new(), small: false, play: None, sitters: Default::default(), name: None, doors: None, walker: None, bus: None, hanger: None, song: None, fact: None, away: None, lit: None, shone: None, struck: 0.0, holder: None, marked: None }
}

/// Hardly at all, and then all at once.
fn off_and_on(k: f32) -> f32 {
    k * k * k
}

/// What varies, by its number, from one play to the next.
fn pick(air: &Air, what: u32, of: usize) -> usize {
    ((air.chance(what) * of as f32) as usize).min(of.saturating_sub(1))
}

/// Whether this is the one play in twelve where something's gone wrong. Nobody's said.
fn wrong(air: &Air, what: u32) -> bool {
    air.chance(what + 5000) < 1.0 / 12.0
}

/// The picture as it was outside a keyhole, `k` as big as it's drawn, that stands at `at`.
fn through_keyhole(s: &mut Stage, old: &[u8], at: P, k: f32) {
    let (w, scale) = (s.w, s.k);
    let old = old.as_chunks::<4>().0;
    for (y, (row, was)) in s.pixels_mut().as_chunks_mut::<4>().0.chunks_exact_mut(w).zip(old.chunks_exact(w)).enumerate() {
        let v = ((y as f32 + 0.5) / scale - at.1) / k;
        // Round at the top, and under that it's wider the further down.
        let head = (44.0f32 * 44.0 - (v + 40.0) * (v + 40.0)).max(0.0).sqrt();
        let half = if (-22.0..92.0).contains(&v) { head.max(lerp(24.0, 52.0, (v + 22.0) / 114.0)) } else { head } * k;
        let (from, to) = ((at.0 - half) * scale, (at.0 + half) * scale);
        for (x, (p, was)) in row.iter_mut().zip(was).enumerate() {
            let x = x as f32;
            let open = (x + 1.0 - from).min(to - x).clamp(0.0, 1.0);
            if open <= 0.0 || half <= 0.0 {
                *p = *was;
            } else if open < 1.0 {
                *p = std::array::from_fn(|i| lerp(f32::from(was[i]), f32::from(p[i]), open) as u8);
            }
        }
    }
}

impl Tallow {
    fn inks(air: &Air) -> usize {
        pick(air, 901, INKS.len())
    }

    /// The flame as it stands now: taller the louder it is, down for a moment on a kick, and just lit, a thin streak.
    fn flame(&self, air: &Air, lean: f32) -> Yellow {
        let new = 1.0 - span((air.cue.t - self.struck) as f32, 0.0, frames(6.0));
        Yellow::flame((air.cue.t % 1000.0) as f32, lean, (0.90 + 0.22 * air.cue.loud.clamp(0.0, 1.0)) * (1.0 + 1.6 * new * new), air.cue.kick.clamp(0.0, 1.0))
    }

    /// Whatever has the flame has it for `left` seconds more: where it was when that took it.
    fn takes(&mut self, air: &Air, left: f32) -> P {
        let now = air.cue.t;
        let from = match self.away {
            Some((until, said, from)) if now < until + 0.1 && (0.0..0.25).contains(&(now - said)) => from,
            _ => self.lit.filter(|(_, at)| (0.0..0.25).contains(&(now - at))).map_or(stick(self.small), |(p, _)| p),
        };
        self.away = Some((now + f64::from(left), now, from));
        self.holder = None;
        from
    }

    fn home(&self, now: f64) -> bool {
        self.away.is_none_or(|(until, said, _)| now >= until - 0.002 || !(0.0..0.25).contains(&(now - said)))
    }

    /// The one yellow thing.
    fn shine(&mut self, s: &mut Stage, air: &Air, what: &Yellow, at: P) {
        if self.shone != Some(air.cue.t) {
            s.fill(&Path::of(what.0.clone()), &Map::shift(at.0, at.1), YELLOW);
            self.shone = Some(air.cue.t);
        }
        self.lit = Some((at, air.cue.t));
    }

    /// If it's been out, it's lit now.
    fn strike(&mut self, air: &Air) {
        if self.lit.is_none_or(|(_, at)| !(0.0..0.6).contains(&(air.cue.t - at))) {
            self.struck = air.cue.t;
        }
    }

    // --- What's got ready ---

    fn who(air: &Air) -> usize {
        pick(air, 11, 5)
    }

    /// What's been got ready is for the pop-out or for a set: if it's for the other one now, it's all to do again.
    fn sized(&mut self, s: &Stage) {
        if self.small != s.small() {
            self.small = s.small();
            (self.sitters, self.name, self.doors, self.walker, self.bus, self.hanger) = Default::default();
        }
    }

    /// Sees that whoever's sitting for this play has been photographed, or `due` of it.
    fn sits(&mut self, air: &Air, due: f32, small: bool) {
        self.sitters[Tallow::who(air)].get_or_insert_with(|| Box::new(Sitter::new(Tallow::who(air)))).develop(due, small);
    }

    /// The same for the doors, and for whoever goes by.
    fn doors(&mut self, air: &Air, due: f32, small: bool) {
        if self.doors.as_ref().is_none_or(|(seed, _)| *seed != air.seed) {
            // Five of the nine, and one of them's always the one cut to fit.
            let mut all: Vec<usize> = (0..DOORS).filter(|n| *n != 4).collect();
            for i in 0..all.len() {
                let j = i + pick(air, 200 + i as u32, all.len() - i);
                all.swap(i, j);
            }
            all.truncate(4);
            all.insert(1 + pick(air, 220, 3), 4);
            // The curtain's never the last: it would hang over the name.
            if all.last() == Some(&2) {
                all.swap(0, 4);
            }
            self.doors = Some((air.seed, all.into_iter().map(|n| Door::new(n, wrong(air, 2))).collect()));
            self.walker = [None, Some(false), Some(true), Some(true)][pick(air, 23, 4)].map(|bass| Walker { roll: Roll::default(), bass });
        }
        if let Some(w) = &mut self.walker {
            w.develop(due, small);
        }
    }

    /// The same for whoever's on the bus.
    fn rides(&mut self, air: &Air, due: f32, small: bool) {
        if self.bus.as_ref().is_none_or(|b| b.seed != air.seed) {
            self.bus = Some(Bus::new(air, small));
        }
        if let Some(bus) = &mut self.bus {
            bus.develop(due);
        }
    }

    /// The same for whoever's hanging on to the clock, if anybody is.
    fn hangs(&mut self, air: &Air, due: f32, small: bool) {
        if air.chance(54) > 0.45 {
            self.hanger = None;
            return;
        }
        self.hanger.get_or_insert_default().develop(1, due, |_| {
            let mut q = stands();
            (q.facing, q.nod, q.ears, q.tail) = (0.95, 0.02, 0.1, 0.4);
            q.legs = [Leg { swing: 0.30, splay: 0.05, knee: 0.45, tap: 0.6 }, Leg { swing: -0.12, splay: 0.05, knee: 0.15, tap: 0.6 }];
            arms_of(&mut q, [paw([0.36, 1.14, 0.06], [1.0, 0.0, 0.0], Grip::Fist); 2]);
            let lit = Lit { lamp: (norm([-0.7, 0.10, -0.8]), 1.5), behind: (norm([0.7, 0.4, 0.6]), 0.4), round: 0.06, aim: [0.0, 0.8, 0.0], reach: 1.4 };
            let n = if small { 36 } else { 120 };
            // His hands are a tenth of the way down.
            Shoot::new(mouse(q, &[], 0.0), Cam::new([0.0, 0.60, -6.0], [0.0, 0.60, 0.0], 13.4, 480, 480), (n, n), lit)
        });
    }

    /// While nothing's going on, the next thing there'll be to show is got ready, a little at a time.
    fn ahead(&mut self, air: &Air, small: bool) {
        let sat = self.sitters[Tallow::who(air)].as_ref().is_some_and(|s| s.roll.plates.len() >= 2);
        let through = self.doors.as_ref().is_some_and(|(seed, _)| *seed == air.seed) && self.walker.as_ref().is_none_or(|w| w.roll.plates.len() >= STEPS);
        if !sat {
            self.sits(air, 0.0, small);
        } else if !through {
            self.doors(air, 0.0, small);
        } else if self.bus.as_ref().is_none_or(|b| b.seed != air.seed || !b.ready()) {
            self.rides(air, 0.0, small);
        } else {
            self.hangs(air, 0.0, small);
        }
    }

    // --- Too Close ---

    /// Out, for as long as it can be: from the middle of one dot to somebody's face; and that's the name.
    fn too_close(&mut self, s: &mut Stage, f: f32, air: &Air, from: P) {
        let inks = &INKS[Tallow::inks(air)];
        let small = s.small();
        // They're taken while there's still only a dot or two to be seen of him.
        self.sits(air, span(f, 0.0, 14.0), small);
        if self.name.is_none() {
            self.name = Some(name_by_night(large(s)));
        }
        let (Some(name), Some(sitter)) = (&self.name, &self.sitters[Tallow::who(air)]) else { return };
        let turn = [15.0f32, 45.0, 75.0][pick(air, 12, 3)].to_radians();
        let eye = eye_of(large(s));
        // Once in a while he's printed upside down.
        let over = if wrong(air, 1) { -1.0 } else { 1.0 };
        let at = if over < 0.0 { (640.0 - sitter.at.0, TALL - sitter.at.1) } else { sitter.at };
        // How much bigger it is than it was printed.
        let near = (20f32.ln() * (1.0 - span(f, 8.0, 48.0)).powf(1.7)).exp() * (1.0 - 0.0006 * (f - 40.0).max(0.0));
        let screen = Screen { pitch: 8.0 * near, turn, at };
        let joined = smooth(span(f, 0.0, 12.0));
        let swell = smooth(span(f, 7.0, 9.0));
        let awake = smooth(span(f, 59.0, 3.0));
        let backing = 1.0 - smooth(span(f, 28.0, 12.0));
        // All of it's on the dark but what's broken up already, from the left.
        const GOES: f32 = 98.0;
        let whole = if f < 12.0 { 640.0 } else { (f - GOES) * 80.0 + 6.0 };
        if whole < 640.0 {
            s.fill(&Path::rect(whole.max(0.0), 0.0, 640.0, TALL), &Map::ID, inks.dark);
        }
        print(s, inks, &screen, ALL, whole, |p| {
            let on = (sitter.at.0 + (p.0 - at.0) / near * over, sitter.at.1 + (p.1 - at.1) / near * over);
            let paper = if f < 12.0 { joined } else { 1.0 - smooth(span(f, GOES + p.0 / 80.0 + p.1 / 480.0, 5.0)) };
            // Each dot goes out where it is, and comes on again as one of the name's, the nearest to the light first.
            let c = span(f, 67.0 + (p.0 - at.0).hypot(p.1 - at.1) / 95.0, 6.0);
            let tone = if c >= 0.5 {
                name.at(p.0 / 640.0, p.1 / 480.0)[0] * smooth(c * 2.0 - 1.0)
            } else {
                // What's yellow is on something pale, till there's enough of him to see what it is.
                let near = if backing > 0.0 && (on.0 - sitter.at.0).hypot(on.1 - sitter.at.1) < 13.0 { backing } else { 0.0 };
                lerp(sitter.tone(on, awake), 0.72, near) * (1.0 - smooth(c * 2.0))
            };
            (tone * swell, paper)
        });
        let (place, lean) = if f < 60.0 { carried(from, at, span(f, 0.0, 12.0), 12.0) } else if f < GOES { carried(at, eye, span(f, 69.0, 13.0), 13.0) } else { carried(eye, stick(self.small), span(f, GOES, 13.0), 13.0) };
        let flame = self.flame(air, lean);
        let his = if over < 0.0 { sitter.yellow.over() } else { sitter.yellow.clone() };
        let shape = if f < 60.0 { flame.toward(&Yellow::disc(), smooth(span(f, 1.0, 10.0))).toward(&his, smooth(span(f, 26.0, 16.0))) } else { his.toward(&flame, smooth(span(f, 69.0, 9.0))) };
        self.shine(s, air, &shape, place);
    }

    // --- Nobody Gets Nearer ---

    /// In, through five doors, to a light that's no bigger for it; and through the eye of the name.
    fn nobody_gets_nearer(&mut self, s: &mut Stage, f: f32, air: &Air, from: P) {
        let inks = &INKS[Tallow::inks(air)];
        let at = large(s);
        let eye = eye_of(at);
        let small = s.small();
        self.doors(air, span(f, 0.0, 16.0), small);
        let Some((_, doors)) = &self.doors else { return };
        // How far in, in doublings, up to where the name's as big as it gets: on at one speed, slower, hardly at all, and through.
        const STOPS: f32 = 66.0;
        const GOES: f32 = 84.0;
        let slow = (f - (STOPS - 18.0)).clamp(0.0, 18.0);
        let depth = 0.1 * (f.min(STOPS - 18.0) + slow - slow * slow / 36.0) - 0.1 * (STOPS - 9.0) + 0.0016 * (f - STOPS).max(0.0) + 0.032 * (f - GOES).max(0.0).powi(2);
        let scale = |off: f32| (depth + off).exp2();
        let about = |off: f32| put(eye.0, eye.1, scale(off), 0.0);
        let (place, lean) = if f < 70.0 { carried(from, eye, span(f, 0.0, 14.0), 14.0) } else { carried(eye, stick(self.small), span(f, 78.0, 16.0), 16.0) };
        // The draft's from behind us.
        let draft = (air.chance(24) - 0.5) * 0.42 * span(f, 14.0, 8.0) * (1.0 - span(f, 58.0, 8.0));
        // It's seen through a keyhole, till that's bigger than the picture.
        let key = 0.02 + 11.0 * off_and_on(span(f, 1.0, 13.0));
        let old = (f < 14.0).then(|| s.pixels().to_vec());
        let shows = if old.is_some() { [(place.0 - 54.0 * key).max(0.0), (place.1 - 86.0 * key).max(0.0), (place.0 + 54.0 * key).min(640.0), (place.1 + 94.0 * key).min(TALL)] } else { ALL };
        // The wall the name's on, a long way down: pale, there, as everything far off is, and dark by the time it's here.
        let far = |off: f32| (-(depth + off) / 4.4).clamp(0.0, 1.0);
        let wall = 0.80 * far(0.0).powf(0.8);
        let m = Map::shift(at.0.0 - eye.0, at.0.1 - eye.1).then(about(0.0));
        let logo = logo();
        let hole = logo.drop.moved(&put(0.0, 0.0, at.1, 0.0)).moved(&m);
        let open = f >= 78.0;
        // Which of the doors there's anything to be seen of, the furthest first: each has to be seen through the ones before it.
        let ways: Vec<(usize, f32, Map, Path)> = doors.iter().enumerate().rev().map(|(i, d)| {
            let off = 2.0 + 0.9 * (doors.len() - 1 - i) as f32;
            (i, off, about(off), d.hole.moved(&about(off)))
        }).filter(|(i, off, ..)| {
            let k = scale(*off);
            !(0..32).map(|j| j as f32 / 8.0).map(|v| match v as i32 {
                0 => (v * 640.0, 0.0),
                1 => (640.0, (v - 1.0) * TALL),
                2 => ((3.0 - v) * 640.0, TALL),
                _ => (0.0, (4.0 - v) * TALL),
            }).all(|p| doors[*i].past(((p.0 - eye.0) / k, (p.1 - eye.1) / k)) * k < -6.0)
        }).collect();
        // And from where to where, with a little to spare: an edge that ends where another begins has a line between them.
        let spare = 2.0 / s.k;
        let within = |i: usize| ways.iter().filter(|w| w.0 < i).fold(shows, |b, w| {
            let h = w.3.bounds();
            [b[0].max(h[0] - spare), b[1].max(h[1] - spare), b[2].min(h[2] + spare), b[3].min(h[3] + spare)]
        });
        let boxed = |[x0, y0, x1, y1]: [f32; 4]| Path::rect(x0, y0, (x1 - x0).max(0.0), (y1 - y0).max(0.0));
        let ground = boxed(within(doors.len()));
        flat(s, &if open { ground.and(cut_out(&hole)) } else { ground }, &Map::ID, inks.ramp(wall));
        // The boards it's made of.
        if !small && scale(0.0) > 0.08 {
            let k = scale(0.0);
            let [x0, y0, x1, y1] = within(doors.len());
            for i in -9..=9i32 {
                let x = eye.0 + (i as f32 * 74.0 + 31.0) * k;
                let w = 2.2 * k.max(0.35);
                if x > x0 && x + w < x1 && y0 < y1 && !(open && (x + w > hole.bounds()[0] && x < hole.bounds()[2])) {
                    flat(s, &Path::rect(x, y0, w, y1 - y0), &Map::ID, inks.ramp((wall - 0.07).max(0.0)));
                    flat(s, &Path::rect(x + w, y0, w * 0.6, y1 - y0), &Map::ID, inks.ramp(wall + 0.05));
                }
            }
        }
        // The light on it, in dots, and its letters.
        let here = 1.0 - far(0.0);
        if here > 0.35 && depth < 1.0 {
            let screen = Screen { pitch: 8.0, turn: PI / 4.0, at: eye };
            let c = inks.ramp(wall + 0.42);
            screen.each([eye.0 - 170.0, eye.1 - 170.0, eye.0 + 170.0, eye.1 + 170.0], |p| {
                let d = (p.0 - eye.0).hypot(p.1 - eye.1);
                if d > 46.0 {
                    dot_at(s, p, wide(0.55 * (-(d / 92.0).powi(2)).exp() * (here - 0.35) * 1.5) * 8.0, c);
                }
            });
        }
        for (i, l) in logo.letters.iter().enumerate() {
            let l = l.moved(&put(0.0, 0.0, at.1, 0.0)).moved(&m);
            let up = if small { [0.62, 0.52, 0.32] } else { [0.45, 0.41, 0.22] }[i];
            flat(s, &l, &Map::ID, inks.ramp(wall + up * lerp(0.35, 1.0, here)));
            if here > 0.4 && !small {
                // The nearer the light, the more of it there is on them.
                let k = scale(0.0).max(0.2);
                let lit = here * (1.0 - span(f, GOES - 5.0, 12.0));
                if lit > 0.02 {
                    dotted(s, &l, eye, inks.ramp(wall + up + 0.34), |d| 0.62 * lit * (-(d / (128.0 * k)).powi(2)).exp());
                }
                rim(s, &l, eye, 3.2 * scale(0.0).clamp(0.4, 1.4), inks.light, |d| here * (1.15 - d / scale(0.0).max(1.0) / 190.0).clamp(0.0, 1.0));
            }
        }
        for (i, off, m, hole) in &ways {
            let (d, k, seen) = (&doors[*i], scale(*off), within(*i));
            if seen[0] >= seen[2] || seen[1] >= seen[3] {
                continue;
            }
            let v = 0.86 * far(off - 1.7).powf(0.85);
            // Its thickness, which the light's on; and its face.
            let edge = d.hole.moved(&Map::scale(1.02, 1.02)).and(cut_out(&d.hole.moved(&Map::scale(0.93, 0.93))));
            flat(s, &edge, m, inks.ramp(v + 0.30));
            flat(s, &boxed(seen).and(cut_out(hole)), &Map::ID, inks.ramp(v));
            if k > 0.12 {
                for (p, more) in &d.trim {
                    flat(s, p, m, inks.ramp(v + more));
                }
                if !small {
                    let reach = 74.0 * k.sqrt();
                    let screen = Screen { pitch: 8.0, turn: PI / 4.0, at: eye };
                    let c = inks.ramp(v + 0.26);
                    let b = hole.bounds();
                    let over = [(b[0] - reach).max(seen[0]), (b[1] - reach).max(seen[1]), (b[2] + reach).min(seen[2]), (b[3] + reach).min(seen[3])];
                    if over[0] < over[2] && over[1] < over[3] {
                        let (least, most) = d.out.iter().fold((f32::MAX, 0.0f32), |a, r| (a.0.min(*r), a.1.max(*r)));
                        let (least, most) = ((least * k).powi(2), (most * k + reach).powi(2));
                        screen.each(over, |p| {
                            // Most of them are well inside it, or well away from it.
                            if !(least..most).contains(&((p.0 - eye.0).powi(2) + (p.1 - eye.1).powi(2))) {
                                return;
                            }
                            let past = d.past(((p.0 - eye.0) / k, (p.1 - eye.1) / k)) * k;
                            let r = wide(0.62 * (1.0 - past / reach).max(0.0).powf(1.4)) * 8.0;
                            if past > r {
                                dot_at(s, p, r, c);
                            }
                        });
                    }
                }
            }
            // Between this one and the one before it, somebody.
            if *i == 3 && let Some(w) = &self.walker {
                Tallow::goes_by(s, inks, w, f, scale(off + 0.45), eye);
            }
        }
        if let Some(old) = old {
            through_keyhole(s, &old, (place.0, place.1 + 8.0 * key), key);
        }
        let flame = self.flame(air, lean + draft);
        self.shine(s, air, &flame, place);
    }

    /// Somebody, `size` as big as he'd be here, between two of the doors: he crosses, and takes no notice of the light.
    fn goes_by(s: &mut Stage, inks: &Inks, w: &Walker, f: f32, size: f32, eye: P) {
        let k = span(f, 17.0, 25.0);
        if k <= 0.0 || k >= 1.0 || w.roll.plates.len() < STEPS {
            return;
        }
        // As tall as the door he's just past; his tray goes by just under the flame.
        let meter = 250.0 * size;
        let tall = WALK.0 * meter;
        let x = eye.0 + lerp(330.0, -330.0, k) * size;
        let y = if w.bass { eye.1 + 186.0 * size - (WALK.1 - 0.05) * meter } else { eye.1 + 27.0 + (1.09 - WALK.1) * meter };
        let over = [(x - tall / 2.0).max(0.0), (y - tall / 2.0).max(0.0), (x + tall / 2.0).min(640.0), (y + tall / 2.0).min(TALL)];
        if over[0] >= over[2] || over[1] >= over[3] {
            return;
        }
        let screen = Screen { pitch: 7.0, turn: PI / 4.0, at: eye };
        print(s, inks, &screen, over, 640.0, |p| {
            let [t, there] = w.tone(k * 3.0, (p.0 - x) / tall + 0.5, (p.1 - y) / tall + 0.5);
            (t * 0.9, if there > 0.4 { 1.0 } else { 0.0 })
        });
    }

    // --- Correct Time ---

    /// Up: the light's the moon, in the window of a clock that's right; and then it's the flame of the name that's printed on that.
    fn correct_time(&mut self, s: &mut Stage, f: f32, air: &Air, from: P) {
        let inks = &INKS[Tallow::inks(air)];
        let small = s.small();
        self.hangs(air, span(f, 0.0, 14.0), small);
        let (hands_at, month) = correct_time();
        let (stop, name) = if small { (96.0, ((320.0 - WIDE * 101.0, 186.0), 202.0)) } else { (118.0, ((320.0 - WIDE * 80.0, 206.0), 160.0)) };
        let y = dial(f, stop);
        let tilt = [-0.12f32, 0.0, 0.12][pick(air, 51, 3)];
        let all = Map::turn(tilt).then(Map::shift(320.0, y));
        let window = all.at((0.0, -WINDOW.0));
        let eye = eye_of(name);
        // How much of a moon it is, rather than a flame: a ring shuts first.
        const SLIDES: f32 = 26.0;
        let is = smooth(span(f, 3.0, 9.0)) * (1.0 - smooth(span(f, SLIDES + 3.0, 11.0)));
        let thin = moon_wide(month).is_none();
        let (moon, off) = moon(month, if thin { 2.0 - 2.0 * is } else { 0.0 });
        let is = if thin { (is * 2.0).min(1.0) } else { is };
        let off = Map::turn(tilt).at(off);
        // Its face, and what shades it: it's hollow, and lit from the top on the left; and what its hands keep the light off.
        let edge = Path::circle((320.0, y), DIAL);
        flat(s, &edge, &Map::ID, inks.dark);
        flat(s, &Path::circle((320.0, y), DIAL - 15.0), &Map::ID, inks.light);
        let ways: [P; 2] = [0, 1].map(|i| (hands_at[i] * TAU + tilt).sin_cos()).map(|(sin, cos)| (sin, -cos));
        let shade = |p: P| {
            let (dx, dy) = (p.0 - 320.0, p.1 - y);
            let d = dx.hypot(dy);
            let hollow = smooth(span(d, 380.0, 260.0)) * (0.62 - 0.28 * (dx + dy) / (d.max(1.0) * 1.42)) + 0.05;
            // Each hand's shadow, down and to the right of it, softer the further out it is.
            let under = ways.iter().zip([(330.0, 15.0, 13.0), (540.0, 10.0, 19.0)]).map(|((wx, wy), (long, wide, high))| {
                let (x, y) = (dx - high, dy - high * 1.3);
                let along = x * wx + y * wy;
                let off = (x * wy - y * wx).abs();
                if (-90.0..long).contains(&along) { 0.55 * (1.0 - smooth(span(off, wide - 6.0, 16.0))) } else { 0.0 }
            }).fold(0.0, f32::max);
            hollow.max(under)
        };
        let screen = Screen { pitch: if small { 8.0 } else { 14.0 }, turn: PI / 4.0, at: (320.0, y) };
        if small {
            let (w, k) = (s.w, 1.0 / s.k);
            for (i, p) in s.pixels_mut().as_chunks_mut::<4>().0.iter_mut().enumerate() {
                let at = ((i % w) as f32 * k + k / 2.0, (i / w) as f32 * k + k / 2.0);
                if (at.0 - 320.0).hypot(at.1 - y) < DIAL - 18.0 {
                    let [r, g, b] = mix(inks.light, inks.mid, shade(at).clamp(0.0, 1.0));
                    *p = [b, g, r, 255];
                }
            }
        } else {
            screen.each(ALL, |p| {
                if (p.0 - 320.0).hypot(p.1 - y) < DIAL - 18.0 {
                    dot_at(s, p, wide(shade(p)) * screen.pitch, inks.mid);
                }
            });
        }
        // Its marks, and no figures: a clock with figures on it is talking.
        let shows = |p: P, r: f32| p.0 > -r && p.0 < 640.0 + r && p.1 > -r && p.1 < TALL + r;
        let marks = pick(air, 52, 3);
        for i in 0..60 {
            let a = i as f32 / 60.0 * TAU;
            let at = Map::turn(a).then(all);
            let hour = i % 5 == 0;
            if !shows(at.at((0.0, -560.0)), 60.0) || (small && !hour) {
                continue;
            }
            let path = match (hour, marks) {
                (false, 1) => Path::circle((0.0, -588.0), 3.0),
                (false, _) => Path::rect(-1.5, -600.0, 3.0, 16.0),
                (true, 0) => Path::rect(-9.0, -600.0, 18.0, if i % 15 == 0 { 78.0 } else { 52.0 }),
                (true, 1) => Path::circle((0.0, -572.0), if i % 15 == 0 { 19.0 } else { 13.0 }),
                (true, _) => Path::of(vec![(-15.0, -600.0), (15.0, -600.0), (0.0, if i % 15 == 0 { -508.0 } else { -536.0 })]),
            };
            s.fill(&path, &at, inks.dark);
        }
        flat(s, &Path::ring((0.0, 0.0), 480.0, 1.6, 0.0, TAU).and(Path::ring((0.0, 0.0), 606.0, 1.4, 0.0, TAU)), &all, inks.mid);
        // The window, the night in it, and what of the moon isn't lit.
        if shows(window, WINDOW.1 + 12.0) {
            s.fill(&Path::circle((0.0, -WINDOW.0), WINDOW.1 + 9.0), &all, inks.mid);
            s.fill(&Path::circle((0.0, -WINDOW.0), WINDOW.1 + 5.0), &all, inks.light);
            s.fill(&Path::circle((0.0, -WINDOW.0), WINDOW.1), &all, inks.dark);
            for i in 0..26 {
                let (a, r) = (air.chance(520 + i) * TAU, WINDOW.1 * 0.94 * air.chance(550 + i).sqrt());
                s.fill(&Path::circle((a.cos() * r, -WINDOW.0 + a.sin() * r), 0.7 + 1.1 * air.chance(580 + i)), &all, inks.light);
            }
            let there = smooth(span(f, 11.0, 5.0)) * (1.0 - smooth(span(f, SLIDES, 5.0)));
            let r = moon_wide(month).unwrap_or(79.5);
            s.fill(&Path::circle((0.0, -WINDOW.0), r - 0.4), &all, faint(inks.ramp(0.22), there));
        }
        // Its hands, a light edge down one side of each; and whoever's hanging on.
        let pair = hands(pick(air, 53, 4));
        for (path, k) in pair.iter().zip(hands_at) {
            let at = Map::turn(k * TAU).then(all);
            flat(s, &path.moved(&at), &Map::shift(-1.6, -1.6), inks.ramp(0.62));
            flat(s, path, &at, inks.dark);
        }
        // Once in a while its seconds go backwards.
        let back = if wrong(air, 3) { -1.0 } else { 1.0 };
        let thin = Path::svg("M-2 120L-1.2 -556H1.2L2 120Z").and(Path::circle((0.0, 86.0), 13.0));
        s.fill(&thin, &Map::turn(hands_at[2] * TAU * back).then(all), inks.mid);
        s.fill(&Path::circle((0.0, 0.0), 24.0), &all, inks.dark);
        s.fill(&Path::circle((0.0, 0.0), 8.0), &all, inks.light);
        if (-0.88..0.72).contains(&ways[1].1) && let Some(plate) = self.hanger.as_ref().and_then(|roll| roll.plates.first()) {
            // By both hands from the minute hand, halfway out or as far as he fits; not near the hour, where he'd cover the moon, nor the half
            // hour, where only his ears would show.
            let way = ways[1];
            let out = (226.0 / way.0.abs().max(0.1)).min(300.0);
            let hold = (320.0 + way.0 * out, y + way.1 * out);
            let big = 280.0;
            let over = [(hold.0 - big / 2.0).max(0.0), (hold.1 - big * 0.1).max(0.0), (hold.0 + big / 2.0).min(640.0), (hold.1 + big * 0.9).min(TALL)];
            if over[0] < over[2] && over[1] < over[3] {
                let swing = 0.10 * (f * 0.16).sin();
                let screen = Screen { pitch: 4.6, turn: PI / 4.0, at: hold };
                print(s, inks, &screen, over, 640.0, |p| {
                    let (dx, dy) = ((p.0 - hold.0) / big, (p.1 - hold.1) / big);
                    let [t, there] = plate.at(dx - dy * swing + 0.5, dy + 0.1);
                    // Dark round the edge of him: what's behind him is as pale as he is.
                    let edge = 1.0 - (there * 2.0 - 1.0).abs();
                    (t / there.max(0.05) * 0.70 * (1.0 - 0.9 * edge), if there > 0.3 { 1.0 } else { 0.0 })
                });
            }
        }
        // The name, printed under its middle; what's under it keeps clear of it, a hand or a shadow.
        let (at, under) = (put(name.0.0, name.0.1 - stop, name.1, 0.0), Map::shift(0.0, y));
        let letters = logo().all.moved(&at);
        let mut clear = Path::default();
        for i in 0..12 {
            let (sin, cos) = (i as f32 / 12.0 * TAU).sin_cos();
            clear = clear.and(letters.moved(&Map::shift(5.0 * cos, 5.0 * sin)));
        }
        flat(s, &clear.and(logo().drop.moved(&at)), &under, inks.light);
        flat(s, &letters, &under, inks.dark);
        // Up into the window; with it; down into the name; and home.
        const LEAVES: f32 = 75.0;
        let held = (window.0 + off.0, window.1.min(430.0) + off.1);
        let sits = (eye.0, eye.1 + y.min(stop + 400.0) - stop);
        let (at, lean) = if f < SLIDES {
            let k = smooth(span(f, 0.0, 13.0));
            ((lerp(from.0, held.0, k), lerp(from.1, held.1, k)), carried(from, held, span(f, 0.0, 13.0), 13.0).1)
        } else if f < LEAVES {
            let k = smooth(span(f, SLIDES, 18.0));
            ((lerp(held.0, sits.0, k), lerp(held.1, sits.1, k)), carried(held, sits, span(f, SLIDES, 18.0), 18.0).1)
        } else {
            carried(eye, stick(self.small), span(f, LEAVES, 16.0), 16.0)
        };
        let turned = Yellow::of(&moon.0.iter().map(|p| Map::turn(tilt).at(*p)).collect::<Vec<_>>());
        let shape = self.flame(air, lean).toward(&turned, is);
        self.shine(s, air, &shape, at);
    }

    // --- Last Bus ---

    /// Along: a bus pulls in, and the light gets on, and is somebody's trumpet. The bus goes. The trumpet doesn't.
    fn last_bus(&mut self, s: &mut Stage, f: f32, air: &Air, from: P) {
        let inks = &INKS[Tallow::inks(air)];
        let small = s.small();
        self.rides(air, span(f, -12.0, 14.0), small);
        let Some(bus) = &self.bus else { return };
        let (x, brakes) = front(f);
        let (top, tall, wide_as) = bus.pane;
        let what = [0, 0, 1, 2][pick(air, 43, 4)];
        // Where it's to be: on his knees, or on his head.
        let seat = (STOP + FIRST + APART * HIS as f32 + wide_as / 2.0, top + tall * if what == 1 { 0.20 } else { 0.80 });
        const BOARDS: f32 = 38.0;
        const HOPS: f32 = 84.0;
        let (at, lean) = if f < 70.0 { carried(from, seat, span(f, BOARDS, 15.0), 15.0) } else { carried(seat, stick(small), span(f, HOPS, 14.0), 14.0) };
        let looks = smooth(span(f, 45.0, 7.0));
        // What its lamps light of the road, before it.
        if x > -40.0 {
            let screen = Screen { pitch: 8.0, turn: PI / 4.0, at: (x, 0.0) };
            let eye = (x + 6.0, 392.0);
            screen.each([(x - 420.0).max(0.0), 250.0, x.min(640.0), TALL], |p| {
                let (dx, dy) = (eye.0 - p.0, p.1 - eye.1 - (eye.0 - p.0) * 0.10);
                let far = dx / 420.0;
                let edge = 1.0 - dy.abs() / (16.0 + dx * 0.34);
                if far > 0.0 && far < 1.0 && edge > 0.0 {
                    dot_at(s, p, wide(0.62 * (1.0 - far).powf(1.2) * smooth(edge * 1.8)) * 8.0, inks.light);
                }
            });
        }
        // Who's on it, by the light in there.
        let screen = Screen { pitch: 5.0, turn: PI / 4.0, at: (x, 0.0) };
        for n in 0..bus.riders.len() {
            let left = x + FIRST + APART * n as f32;
            if left > 640.0 || left + wide_as < 0.0 {
                continue;
            }
            let over = [left.max(0.0), top.max(0.0), (left + wide_as).min(640.0), top + tall];
            let m = 2.0 / s.k;
            s.fill(&Path::rect(over[0] - m, over[1] - m, over[2] - over[0] + 2.0 * m, over[3] - over[1] + 2.0 * m), &Map::ID, inks.dark);
            let sway = 0.8 * (f * 0.35 + n as f32 * 1.7).sin();
            print(s, inks, &screen, over, -99.0, |p| (bus.tone(n, (p.0 - left, p.1 - top), -30.0 * brakes + sway, looks) * 0.97, 1.0));
        }
        // Its side, and what's on that.
        let m = Map::shift(x, 0.0);
        flat(s, &bus.side, &m, inks.ramp(0.13));
        let ends = [x.max(0.0), (x + LONG).min(640.0)];
        if ends[0] >= ends[1] {
            let flame = self.flame(air, lean).toward(&self.left(what), smooth(span(f, BOARDS + 4.0, 11.0)).min(1.0 - smooth(span(f, HOPS + 1.0, 10.0))));
            self.shine(s, air, &flame, at);
            return;
        }
        let low = top + tall;
        if !small {
            // A rail under the windows and one low down, its seams, and its rivets.
            flat(s, &Path::rect(4.0, low + 14.0, LONG - 8.0, 5.0).and(Path::rect(2.0, 456.0, LONG - 4.0, 4.0)), &m, inks.ramp(0.36));
            flat(s, &Path::rect(4.0, low + 19.0, LONG - 8.0, 2.0), &m, inks.dark);
            for i in 0..=5 {
                let seam = FIRST + APART * i as f32 - 20.0;
                s.fill(&Path::rect(seam, -10.0, 1.6, low + 10.0), &m, inks.dark);
                s.fill(&Path::rect(seam, low + 21.0, 1.6, 240.0), &m, inks.dark);
                for j in 0..5 {
                    let y = top + 16.0 + j as f32 * 41.0;
                    s.fill(&Path::circle((seam - 6.0, y), 1.7).and(Path::circle((seam + 8.0, y), 1.7)), &m, inks.ramp(0.32));
                }
            }
            // Round each window, its rubber, and the light on the lip of that.
            for i in 0..bus.riders.len() {
                let l = FIRST + APART * i as f32;
                let lip = Path::round(l - 5.0, top - 5.0, wide_as + 10.0, tall + 10.0, 24.0).and(cut_out(&Path::round(l, top, wide_as, tall, 20.0)));
                flat(s, &lip, &m, inks.dark);
                s.fill(&Path::rect(l + 16.0, top + tall, wide_as - 32.0, 2.4), &m, inks.ramp(0.72));
                s.fill(&Path::rect(l + 14.0, top - 7.0, wide_as - 28.0, 2.0), &m, inks.ramp(0.26));
            }
            // Its wheels, in the dark under it; and its lamps.
            for wheel in [250.0, 1040.0] {
                flat(s, &Path::circle((wheel, 520.0), 96.0), &m, inks.dark);
                flat(s, &Path::circle((wheel, 520.0), 78.0), &m, inks.ramp(0.05));
                s.fill(&Path::ring((wheel, 520.0), 99.0, 4.0, PI, TAU), &m, inks.ramp(0.30));
            }
            s.fill(&Path::ellipse((10.0, 392.0), 9.0, 24.0), &m, inks.light);
            s.fill(&Path::round(LONG - 14.0, 360.0, 9.0, 46.0, 4.0), &m, inks.ramp(0.42));
            // What the light it's waiting with lights of it.
            let near = 1.0 - smooth(span(f, BOARDS + 6.0, 12.0)) + smooth(span(f, HOPS, 10.0));
            let glow = Screen { pitch: 8.0, turn: PI / 4.0, at: (x, 0.0) };
            if near > 0.02 {
                let c = inks.ramp(0.40);
                glow.each([(at.0 - 150.0).max(ends[0]), (at.1 - 150.0).max(low + 24.0), (at.0 + 150.0).min(ends[1]), (at.1 + 150.0).min(452.0)], |p| {
                    let d = (p.0 - at.0).hypot(p.1 - at.1);
                    dot_at(s, p, wide(0.66 * near * (-(d / 84.0).powi(2)).exp()) * 8.0, c);
                });
            }
        }
        // The name along it, and nothing in its eye.
        let ((nx, ny), cap) = bus.name;
        let to = put(x + nx, ny, cap, 0.0);
        s.fill(&logo().drop, &to, inks.dark);
        for (i, l) in logo().letters.iter().enumerate() {
            s.fill(l, &to, inks.ramp([0.80, 0.84, 0.88][i]));
        }
        // The rain, if there is any: it doesn't stop for a bus.
        for i in 0..[0, 12, 40][pick(air, 44, 3)] {
            let long = 26.0 + 22.0 * air.chance(500 + i);
            let fast = 21.0 + 8.0 * air.chance(600 + i);
            let y = (air.chance(700 + i) * 600.0 + fast * f).rem_euclid(600.0) - 60.0;
            let x = (air.chance(800 + i) * 760.0 - y * 0.24).rem_euclid(760.0) - 40.0;
            s.fill(&Path::ribbon(&[(x, y), (x - long * 0.24, y + long)], |_| if small { 6.0 } else { 1.5 }), &Map::ID, faint(inks.light, 0.55));
        }
        let wind = -0.55 * smooth(span(f, 4.0, 8.0)) * (1.0 - smooth(span(f, 22.0, 14.0)));
        let shape = self.flame(air, lean + wind).toward(&self.left(what), smooth(span(f, BOARDS + 4.0, 11.0)).min(1.0 - smooth(span(f, HOPS + 1.0, 10.0))));
        self.shine(s, air, &shape, at);
    }

    fn left(&self, what: usize) -> Yellow {
        LEFT.get(what).and_then(|d| Path::svg(d).runs.into_iter().next()).map_or_else(Yellow::disc, |run| Yellow::of(&run))
    }

    // --- The mark, and who else has its flame ---

    /// The mark, if there's one in this picture, over the dark that's come near for some words, as far as that has come: a long line's reaches it.
    fn stamped_again(&self, s: &mut Stage, inks: &Inks, dark: f32, air: &Air) {
        if let Some((_, much)) = self.marked.filter(|(at, much)| *at == air.cue.t && much * dark > 0.0) {
            stamp(s, inks, much * dark);
        }
    }

    /// Once a song, if there's a crowd, one of it has the flame for eight seconds. Where that is, `k` of the way from the mark to him.
    fn held_up(&mut self, air: &Air) -> Option<(P, f32)> {
        const LONG: f32 = 9.6;
        let now = air.cue.t;
        let since = self.play.map_or(0.0, |(_, at)| now - at) as f32;
        let when = 14.0 + 26.0 * air.chance(41);
        if self.holder.is_none() && (when..when + 20.0).contains(&since) && air.bare <= 0.0 {
            // Somebody who has room over his head.
            let fits: Vec<_> = air.heads.iter().filter(|(p, r)| (34.0..130.0).contains(r) && p.1 - r * 0.6 > 84.0 && (60.0..580.0).contains(&p.0)).collect();
            if let Some((p, r)) = fits.get(pick(air, 42, fits.len())) {
                self.holder = Some((now, *p, *r));
            }
        }
        let (began, at, big) = self.holder?;
        let t = (now - began) as f32;
        if !(0.0..LONG + 60.0).contains(&t) {
            self.holder = None;
            return None;
        }
        // Whoever's nearest to where he was is him. If nobody is, it goes back from there.
        let near = air.heads.iter().filter(|(p, r)| (p.0 - at.0).hypot(p.1 - at.1) < big * 1.1 && *r > big * 0.6 && *r < big * 1.6).min_by(|a, b| (a.0.0 - at.0).hypot(a.0.1 - at.1).total_cmp(&(b.0.0 - at.0).hypot(b.0.1 - at.1)));
        let (began, at, big) = match near {
            Some((p, r)) => (began, *p, *r),
            None if t < LONG - 0.8 => (now - f64::from(LONG - 0.8), at, big),
            None => (began, at, big),
        };
        self.holder = Some((began, at, big));
        let t = (now - began) as f32;
        let (k, long) = if t < LONG / 2.0 { (span(t, 0.0, 0.8), 24.0) } else { (1.0 - span(t, LONG - 0.8, 0.8), 24.0) };
        if t >= LONG {
            return None;
        }
        // Pinned to his paw, over his head and a little to one side.
        let to = (at.0 + big * 0.30, at.1 - big * 0.62 - 30.0);
        Some(carried(stick(self.small), to, k, long))
    }
}

const IDENT: [Span; 4] = [
    Span { before: 1.6, after: 2.1, covers: (-1.2, 1.66) },
    Span { before: 1.4, after: 1.86, covers: (-0.92, 1.19) },
    Span { before: 1.2, after: 2.0, covers: (-0.83, 1.52) },
    Span { before: 1.6, after: 2.1, covers: (-0.62, 1.51) },
];

impl House for Tallow {
    fn ident(&self, n: usize) -> Span {
        IDENT[n % IDENT.len()]
    }

    fn lay(&mut self, s: &mut Stage, n: usize, t: f32, air: &Air) {
        let is = self.ident(n);
        let f = (t + is.before) / frames(1.0);
        self.sized(s);
        if is.covered(t) {
            // Whatever there was of it is under this.
            self.shone = None;
        }
        self.strike(air);
        let from = self.takes(air, is.after - t);
        if air.still.is_some() && t < is.covers.0 + 0.2 {
            // Whatever was on before, the lights go out.
            self.night.lay(s, Tallow::inks(air), air.cue.t, 1.0 - smooth(span(f, 0.0, 7.0)), None);
        }
        match n % IDENT.len() {
            0 => self.too_close(s, f, air, from),
            1 => self.nobody_gets_nearer(s, f, air, from),
            2 => self.correct_time(s, f, air, from),
            // Its lamps come first, along the road.
            _ => self.last_bus(s, f - 12.0, air, from),
        }
    }

    fn treat(&mut self, s: &mut Stage, air: &Air) {
        let now = air.cue.t;
        self.shone = None;
        self.sized(s);
        if self.play.is_none_or(|(seed, at)| seed != air.seed || now < at) {
            self.play = Some((air.seed, now));
            self.holder = None;
        }
        let lamp = self.lit.filter(|(_, at)| (0.0..0.2).contains(&(now - at))).map(|(p, _)| p);
        self.night.lay(s, Tallow::inks(air), now, air.bare, lamp);
        if self.home(now) {
            self.ahead(air, s.small());
            if s.small() {
                // It's too small for the mark, but not for its flame.
                self.strike(air);
                self.shine(s, air, &self.flame(air, 0.0), stick(true));
            }
        }
    }

    fn credits(&mut self, s: &mut Stage, lines: &Lines, t: f32, left: f32, air: &Air) {
        let inks = &INKS[Tallow::inks(air)];
        self.strike(air);
        let from = self.takes(air, left);
        let of = [lines.title, lines.artist, lines.source, lines.by, if lines.closing { "1" } else { "" }].join("\n");
        if self.song.as_ref().is_none_or(|s| s.of != of) {
            self.song = Some(Song::set(of, lines));
        }
        let Some(song) = &self.song else { return };
        let (f, g) = (t / frames(1.0), left / frames(1.0));
        let ((x, y), long) = song.rule;
        let right = song.lines.iter().map(|l| l.at.0 + l.wide()).fold(x + long, f32::max);
        let top = song.lines.first().map_or(y, |l| l.at.1);
        let dark = smooth(span(f, 0.0, 16.0)).min(smooth(span(g, 2.0, 16.0)));
        dusk(s, inks, [x - 6.0, top - 6.0, right + 4.0, 462.0], (x - 40.0, 480.0), dark);
        self.stamped_again(s, inks, dark, air);
        // It comes as a flame, is a block, and draws out to the right; and goes in on itself to the right, to where it leaves from.
        const BLOCK: f32 = 40.0;
        let grown = smooth(span(f, 16.0, 20.0));
        let gone = 1.0 - smooth(span(g, 14.0, 16.0));
        let wide = if gone > 0.0 { lerp(long, BLOCK, gone) } else { lerp(BLOCK, long, grown) } * (1.0 - 0.012 * air.cue.kick.clamp(0.0, 1.0));
        let (from_x, to_x) = if gone > 0.0 { (x + long - wide, x + long) } else { (x, x + wide) };
        // What the light's reached is pale: the name first, then what's under it.
        let lit = |p: P| smooth(span(to_x, p.0 - 24.0, 24.0)) * smooth(span(f, 18.0, 6.0)).min(1.0) * (1.0 - smooth(span(from_x, p.0 - 20.0, 26.0) * f32::from(u8::from(gone > 0.0))));
        for (i, l) in song.lines.iter().enumerate() {
            let much = smooth(span(f, 7.0 + i as f32, 8.0)).min(smooth(span(g, 6.0, 9.0)));
            if i < song.names {
                l.say(s, inks, much, lit);
            } else {
                let late = 4.0 + 3.0 * (i - song.names) as f32;
                l.say(s, inks, much, |_| smooth(span(f, 22.0 + late, 10.0)).min(1.0 - gone));
            }
        }
        let come = (x + BLOCK / 2.0, y);
        let ((px, py), lean) = if gone > 0.0 { carried((x + long - BLOCK / 2.0, y), stick(self.small), 1.0 - span(g, 0.0, 14.0), 14.0) } else { carried(from, come, span(f, 0.0, 14.0), 14.0) };
        let block = smooth(span(f, 9.0, 8.0)).min(smooth(span(g, 7.0, 8.0)));
        let place = if (14.0..).contains(&f) && g > 14.0 { ((from_x + to_x) / 2.0, y) } else { (px, py) };
        let shape = self.flame(air, lean).toward(&Yellow::slab(wide), block);
        self.shine(s, air, &shape, place);
    }

    fn fact(&mut self, s: &mut Stage, text: &str, t: f32, left: f32, air: &Air) {
        let inks = &INKS[Tallow::inks(air)];
        self.strike(air);
        let from = self.takes(air, left);
        if self.fact.as_ref().is_none_or(|f| f.of != text || t < 0.02) {
            self.fact = Some(Fact::set(text, air.heads));
        }
        let Some(fact) = &self.fact else { return };
        let (f, g) = (t / frames(1.0), left / frames(1.0));
        let dark = smooth(span(f, 5.0, 18.0)).min(smooth(span(g, 3.0, 16.0)));
        dusk(s, inks, fact.over, fact.stop, dark);
        self.stamped_again(s, inks, dark, air);
        // It stops first. Then what it's the end of comes on, the last of it first.
        let all: f32 = fact.lines.iter().map(Said::wide).sum::<f32>().max(1.0);
        let mut before = 0.0;
        for l in &fact.lines {
            let from_x = l.at.0;
            let k = |p: P| 1.0 - (before + p.0 - from_x) / all;
            let much = smooth(span(f, 20.0, 5.0)).min(smooth(span(g, 8.0, 8.0)));
            l.say(s, inks, much, |p| smooth(span(f, 24.0 + 20.0 * k(p), 5.0)).min(smooth(span(g, 14.0 + 12.0 * k(p), 5.0))));
            before += l.wide();
        }
        let (place, lean) = if g < 60.0 { carried(fact.stop, stick(self.small), 1.0 - span(g, 0.0, 14.0), 14.0) } else { carried(from, fact.stop, span(f, 0.0, 14.0), 14.0) };
        let shape = self.flame(air, lean).toward(&Yellow::disc(), smooth(span(f, 6.0, 9.0)).min(smooth(span(g, 6.0, 9.0))));
        self.shine(s, air, &shape, place);
    }

    fn bug(&mut self, s: &mut Stage, much: f32, air: &Air) {
        stamp(s, &INKS[Tallow::inks(air)], much);
        self.marked = Some((air.cue.t, much));
        if self.home(air.cue.t) && (much > 0.0 || self.lit.is_some_and(|(_, at)| (0.0..0.5).contains(&(air.cue.t - at)))) {
            self.strike(air);
            let (at, lean) = self.held_up(air).unwrap_or((stick(self.small), 0.0));
            let flame = self.flame(air, lean);
            self.shine(s, air, &flame, at);
        }
    }

    fn paused(&mut self, s: &mut Stage, text: &str, air: &Air) {
        let inks = &INKS[Tallow::inks(air)];
        let small = s.small();
        self.lit = None;
        self.away = None;
        // What there is of the picture without the light: the mark's flame goes too.
        let table: [[u8; 4]; 256] = std::array::from_fn(|i| {
            let [r, g, b] = inks.ramp(0.46 * (i as f32 / 255.0).powf(0.9));
            [b, g, r, 255]
        });
        let w = s.w;
        for row in s.pixels_mut().as_chunks_mut::<4>().0.chunks_exact_mut(w) {
            let mut beside = table[0];
            for p in row {
                if p[2] <= p[0] {
                    beside = table[usize::from(gray(p))];
                }
                *p = beside;
            }
        }
        let at = if small { large(s) } else { ((320.0 - WIDE * 62.0, 226.0), 124.0) };
        // The name's darker than the rest, and there's only the night to see it by: the edges of it that are up.
        for l in &logo().letters {
            let l = l.moved(&put(at.0.0, at.0.1, at.1, 0.0));
            s.fill(&l, &Map::ID, inks.dark);
            if !small {
                rim(s, &l, (at.0.0 - 60.0, at.0.1 - 400.0), 1.5, inks.ramp(0.52), |_| 1.0);
            }
        }
        let eye = eye_of(at);
        let t = (air.cue.t % 1000.0) as f32;
        smoke(s, inks.light, (eye.0, eye.1 - 0.20 * at.1), t);
        if small {
            return;
        }
        let (words, cap) = set_in(&SONGS, text, &[15.0, 13.0, 11.0], 400.0, 1, 0.0);
        for word in words {
            Said { word, at: (SAFE[0], SAFE[3] - 1.0 - cap), cap }.say(s, inks, 1.0, |_| 1.0);
        }
    }

    fn mark(&self) -> Mark {
        Mark { ink: LETTER, paper: INKS[0].dark, cast: &SONGS }
    }
}

/// The mark, with a little of the dark round it: what's behind it may be as pale as it is.
fn stamp(s: &mut Stage, inks: &Inks, much: f32) {
    let ((x, y), cap) = BUG;
    let mut round = Path::default();
    for i in 0..8 {
        let (sin, cos) = (i as f32 / 8.0 * TAU).sin_cos();
        round = round.and(logo().all.moved(&put(x + 1.8 * cos, y + 1.8 * sin, cap, 0.0)));
    }
    s.fill(&round, &Map::ID, faint(inks.dark, 0.7 * much));
    s.fill(&logo().all, &put(x, y, cap, 0.0), faint(inks.light, 0.9 * much));
}

/// What's left of a flame: so many threads, straight up out of where it was, and then over and over each other.
fn smoke(s: &mut Stage, ink: Rgb, (x, y): P, t: f32) {
    const THREADS: usize = 20;
    let (w, k) = (s.w, s.k);
    // Where each is, so far up. It goes up at forty a second, and what it's done it takes with it.
    let row = |up: f32| -> [f32; THREADS] {
        let was = up - 40.0 * t;
        let much = smooth(span(up, 70.0, 170.0));
        let (sway, turn, twist) = (14.0 * (was * 0.0135 + 1.0).sin(), 1.5 * (0.4 + 0.6 * (was * 0.011).sin()), 9.0 * (was * 0.019 + 2.0).cos());
        std::array::from_fn(|i| {
            let u = i as f32 / (THREADS - 1) as f32 * 2.0 - 1.0;
            x + u * lerp(0.5, 7.0, span(up, 0.0, 80.0)) + much * (26.0 * (was * 0.026 + u * turn).sin() + sway + u * twist)
        })
    };
    let low = ((y * k) as usize).min(s.h);
    let mut under = row(0.0);
    let px = s.pixels_mut().as_chunks_mut::<4>().0;
    for j in (0..low).rev() {
        let up = y - (j as f32 + 0.5) / k;
        let here = row(up);
        let much = 0.44 * smooth(span(up, 0.0, 14.0));
        for (a, b) in here.iter().zip(&under) {
            // As wide as a thread is, and as far as it's gone across since the row under this.
            let (from, to) = ((a.min(*b) * k - 0.55).max(0.0), (a.max(*b) * k + 0.55).min(w as f32));
            for i in from as usize..(to.ceil().max(0.0) as usize).min(w) {
                let cover = ((i as f32 + 1.0).min(to) - (i as f32).max(from)).clamp(0.0, 1.0) * much;
                let p = &mut px[j * w + i];
                let [b, g, r] = [p[0], p[1], p[2]];
                let [r, g, b] = mix([r, g, b], ink, cover);
                *p = [b, g, r, 255];
            }
        }
        under = here;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whatever it is, and on its way from one thing to another, there's as much of it.
    #[test]
    fn theres_always_as_much_yellow() {
        let mut all = vec![Yellow::disc(), Yellow::flame(1.0, 0.0, 1.0, 0.0), Yellow::flame(3.7, -0.8, 2.6, 1.0), Yellow::slab(40.0), Yellow::slab(430.0), Yellow::disc().over()];
        all.extend(LEFT.iter().filter_map(|d| Path::svg(d).runs.first().map(|run| Yellow::of(run))));
        all.extend((3..38).map(|i| moon(i as f32 / 40.0, 0.0).0));
        all.extend((0..5).map(|n| Sitter::new(n).yellow));
        for i in 0..=10 {
            let ring = moon(0.0, i as f32 / 10.0).0;
            assert!((area(&ring.0) - AREA).abs() < 1.0, "a ring {i} tenths shut: {}", area(&ring.0));
        }
        for (i, a) in all.iter().enumerate() {
            assert!((area(&a.0) - AREA).abs() < 1.0, "{i}: {}", area(&a.0));
            let k = all[(i * 7 + 3) % all.len()].toward(a, 0.4);
            assert!((area(&k.0) - AREA).abs() < 1.0, "on the way to {i}: {}", area(&k.0));
        }
    }
}
