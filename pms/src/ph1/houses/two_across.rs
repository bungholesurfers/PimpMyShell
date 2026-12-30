//! Two Across, One Up: Marit Dobbelsteen, who drew a town council's drains, and still draws the drains. The picture's the ground, and her crew
//! digs it up.
//!
//! Her rules:
//!
//! - no line's level: everything runs two across and one up, or two across and one down, or straight up. Nothing's smaller for being further off;
//! - the sun's on the right: tops are lightest, what faces right is its own color, what faces left is dark. Shadows are hard, and fall to the left;
//! - white is the name's, and nothing else is. Under any street there's the channel's seven dyes in layers, the most acid lowest;
//! - people take another pose every three frames. Machines go at one speed, and then they've stopped, and there's dust. Nothing eases, bounces or blurs;
//! - whoever comes in goes out again, and in every ident there's one, in a blue hat, who does nothing.
//!
//! A video's a street that's being dug up: a trench along the foot of it, and a pipe laid in that a length at a time, all through the song, from
//! the left edge to the name, which stands in a hole of its own in the corner. When the pipe gets there the song's over.

use std::cell::OnceCell;
use std::rc::Rc;

use super::super::house::{Air, House, Lines, Mark, Span};
use super::super::look::{self, DYES};
use crate::feed::fonts::{CONDENSED, Cast, Cut, NORMAL};
use crate::feed::motion::ease::{chance, lerp};
use crate::feed::motion::ink::{Path, V3};
use crate::feed::motion::letters::{Word, word};
use crate::feed::motion::{Stage, faint};
use crate::feed::pic::{Rgb, mix};
use crate::feed::safe;
use crate::feed::shape::{Map, P};

const INK: Rgb = [0x1b, 0x1d, 0x2a];
const WHITE: Rgb = [255, 255, 255];
const NAME: Tint = Tint { top: WHITE, right: [0xf7, 0xf3, 0xe6], left: [0xa9, 0xa3, 0x92] };
const ROAD: Tint = Tint { top: [0x6b, 0x72, 0x86], right: [0x56, 0x5c, 0x70], left: [0x3c, 0x41, 0x54] };
const BRICK: Tint = Tint { top: [0xe2, 0x60, 0x4c], right: [0xc7, 0x45, 0x2f], left: [0x8e, 0x2d, 0x22] };
const PIPE: Tint = Tint { top: [0x7f, 0xdd, 0xe3], right: [0x46, 0xb8, 0xc6], left: [0x23, 0x80, 0x8f] };
const VEST: Rgb = [0xff, 0x7a, 0x1a];
const HAT: Rgb = [0xff, 0xd4, 0x3a];
/// The hat of the one who does nothing.
const IDLE: Rgb = [0x2f, 0x6f, 0xd6];

/// What a street's name is painted in.
static PAINTED: Cast = Cast { role: "Two Across, One Up's paint", cuts: &[Cut::new("Bahnschrift", 700, CONDENSED), Cut::new("Bahnschrift", 700, NORMAL), Cut::new("Arial", 700, NORMAL)], track: 0.0 };

/// How tall the name's capitals are on the site, and how thick they are, in its units.
const CAP: f32 = 9.0;
const THICK: f32 = 2.0;

// --- Two across, one up -----------------------------------------------------------------------------------------------------------------------

/// Where the site is in the picture: the place of its own (0, 0, 0), and how far across a step along either of its two ways goes, in units of the
/// picture's. x goes right and down, y left and down, z up.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Site {
    x: f32,
    y: f32,
    step: f32,
}

impl Site {
    fn at(&self, [x, y, z]: V3) -> P {
        (self.x + (x - y) * self.step, self.y + (x + y) * self.step * 0.5 - z * self.step * 1.25)
    }

    /// The same with its middle at `p`: for a thing that's made once, and put wherever it goes.
    fn moved(self, p: V3) -> Site {
        let (x, y) = self.at(p);
        Site { x, y, ..self }
    }
}

/// A thing's three colors: its top, what faces right, and what faces left.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Tint {
    top: Rgb,
    right: Rgb,
    left: Rgb,
}

/// The three, for something that's `c` where the sun's on it.
fn tint(c: Rgb) -> Tint {
    Tint { top: mix(c, [255, 250, 225], 0.26), right: c, left: mix(c, [44, 26, 70], 0.42) }
}

impl Tint {
    /// What faces `n`, which is one long.
    fn facing(&self, n: V3) -> Rgb {
        let [r, l, t] = n.map(|v| v.max(0.0).powi(2));
        let all = (r + l + t).max(1e-4);
        std::array::from_fn(|i| ((f32::from(self.right[i]) * r + f32::from(self.left[i]) * l + f32::from(self.top[i]) * t) / all) as u8)
    }
}

impl Site {
    /// The way onto the picture from a flat place on the site: its own (0, 0) is at `at`, and its two ways go along `u` and `v`.
    fn plane(&self, at: V3, u: V3, v: V3) -> Map {
        let (o, a, b) = (self.at(at), self.at(plus(at, u)), self.at(plus(at, v)));
        Map([a.0 - o.0, b.0 - o.0, o.0, a.1 - o.1, b.1 - o.1, o.1])
    }

    /// The same for words on what faces right, reading up the street: their capitals `cap` tall, their left end's foot at `at`.
    fn wall(&self, [x, y, z]: V3, cap: f32) -> Map {
        self.plane([x, y, z + cap], [0.0, -cap, 0.0], [0.0, 0.0, -cap])
    }
}

fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn plus(a: V3, b: V3) -> V3 {
    std::array::from_fn(|i| a[i] + b[i])
}

fn times(a: V3, k: f32) -> V3 {
    a.map(|v| v * k)
}

/// Where it's all looked at from: what faces this way is seen.
const SEEN: V3 = [1.0, 1.0, 0.8];
/// Where a shadow falls on the ground, for each unit whatever throws it stands above that.
const SHADE: P = (-0.62, 0.16);

/// `run` the way round a shape goes, whichever way it was.
fn wound(mut run: Vec<P>) -> Vec<P> {
    let area: f32 = (0..run.len()).map(|i| (run[i], run[(i + 1) % run.len()])).map(|(a, b)| a.0 * b.1 - b.0 * a.1).sum();
    if area < 0.0 {
        run.reverse();
    }
    run
}

/// A shape with no corner that goes in, `by` bigger all round.
fn grown(run: &[P], by: f32) -> Vec<P> {
    let mut clean: Vec<P> = Vec::with_capacity(run.len());
    for p in run {
        if clean.last().is_none_or(|q| (q.0 - p.0).abs() + (q.1 - p.1).abs() > 0.05) {
            clean.push(*p);
        }
    }
    while clean.len() > 2 && (clean[0].0 - clean[clean.len() - 1].0).abs() + (clean[0].1 - clean[clean.len() - 1].1).abs() < 0.05 {
        clean.pop();
    }
    let run = wound(clean);
    let n = run.len();
    if n < 3 {
        return run;
    }
    let out = |a: P, b: P| {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let l = dx.hypot(dy).max(1e-6);
        (dy / l, -dx / l)
    };
    (0..n)
        .map(|i| {
            let (a, b, c) = (run[(i + n - 1) % n], run[i], run[(i + 1) % n]);
            let (p, q) = (out(a, b), out(b, c));
            let k = by / (1.0 + p.0 * q.0 + p.1 * q.1).max(0.45);
            (b.0 + (p.0 + q.0) * k, b.1 + (p.1 + q.1) * k)
        })
        .collect()
}

/// The outside of some points.
fn hull(mut points: Vec<P>) -> Vec<P> {
    points.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let turn = |a: P, b: P, c: P| (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0);
    let mut out: Vec<P> = Vec::with_capacity(points.len() + 1);
    for pass in 0..2 {
        let from = out.len();
        for i in 0..points.len() {
            let p = points[if pass == 0 { i } else { points.len() - 1 - i }];
            while out.len() >= from + 2 && turn(out[out.len() - 2], out[out.len() - 1], p) <= 0.0 {
                out.pop();
            }
            out.push(p);
        }
        out.pop();
    }
    out
}

// --- Things -----------------------------------------------------------------------------------------------------------------------------------

/// How wide the ink is round a thing: only its outside has any.
const EDGE: f32 = 1.5;

/// A shape with no corner that goes in, `c` all over: the picture's nearly all of these, thousands of them, so they're laid straight across,
/// a row at a time, instead of the kit's way, which can do any shape.
fn flat(s: &mut Stage, run: &[P], off: P, c: Rgb) {
    let (w, h, k) = (s.w, s.h, s.k);
    flat_on(s.pixels_mut().as_chunks_mut::<4>().0, (w, h), k, run, off, c);
}

/// The same on a picture `w` by `h`, `k` pixels a unit. Where there's nothing on that yet, how much there is of a pixel's in its last byte.
fn flat_on(px: &mut [[u8; 4]], (w, h): (usize, usize), k: f32, run: &[P], (dx, dy): P, c: Rgb) {
    // Its sides: from which height to which, where each begins, and how far it goes along in one row.
    let mut sides = [(0.0f32, 0.0f32, 0.0f32, 0.0f32); 24];
    let (mut n, mut top, mut low, mut left, mut right) = (0, f32::MAX, f32::MIN, f32::MAX, f32::MIN);
    let Some(last) = run.last() else { return };
    let mut a = ((last.0 + dx) * k, (last.1 + dy) * k);
    for p in run {
        let b = ((p.0 + dx) * k, (p.1 + dy) * k);
        (top, low, left, right) = (top.min(b.1), low.max(b.1), left.min(b.0), right.max(b.0));
        let (t, l) = if a.1 < b.1 { (a, b) } else { (b, a) };
        if t.1 < l.1 && let Some(side) = sides.get_mut(n) {
            *side = (t.1, l.1, t.0, (l.0 - t.0) / (l.1 - t.1));
            n += 1;
        }
        a = b;
    }
    if !(top + low + left + right).is_finite() || low <= 0.0 || top >= h as f32 || right <= -1.0 || left >= w as f32 + 1.0 {
        return;
    }
    let sides = &sides[..n];
    let c = [c[2], c[1], c[0], 255];
    let wide = c.map(u32::from);
    let rows = top.max(0.0) as usize..(low.ceil() as usize).min(h);
    for (y, row) in rows.clone().zip(px[rows.start * w..].chunks_exact_mut(w)) {
        let (from, to) = (top.max(y as f32), low.min(y as f32 + 1.0));
        let (much, at) = (to - from, (from + to) / 2.0);
        // Where the row goes in and comes out, and how far each of those sides goes along in one.
        let (mut l, mut r) = ((f32::MAX, 1.0f32), (f32::MIN, 1.0f32));
        for (t, b, x, lean) in sides {
            if *t <= at && at < *b {
                let x = x + (at - t) * lean;
                if x < l.0 { l = (x, *lean) }
                if x > r.0 { r = (x, *lean) }
            }
        }
        if l.0 >= r.0 || much <= 0.0 {
            continue;
        }
        let (ll, rl) = (l.1.abs().clamp(1.0, 24.0), r.1.abs().clamp(1.0, 24.0));
        let (first, end) = ((l.0 - ll / 2.0 - 0.5).clamp(0.0, w as f32) as usize, (r.0 + rl / 2.0 + 0.5).ceil().clamp(0.0, w as f32) as usize);
        // All of it that's whole, between its two sides.
        let (mut a, mut b) = ((l.0 + ll / 2.0 + 0.5).ceil().max(0.0) as usize, (r.0 - rl / 2.0 - 0.5).floor().max(0.0) as usize);
        if much < 0.99 || a >= b.min(end) {
            (a, b) = (end, end);
        }
        let (il, ir) = (1.0 / ll, 1.0 / rl);
        let b = b.min(end);
        for (x, p) in (first..).zip(&mut row[first..end.max(first)]) {
            if x == a {
                break;
            }
            soft(p, wide, x, (l.0, il), (r.0, ir), much);
        }
        if a < b {
            row[a..b].fill(c);
            for (x, p) in (b..).zip(&mut row[b..end]) {
                soft(p, wide, x, (l.0, il), (r.0, ir), much);
            }
        }
    }
}

/// A pixel that's partly inside: `l` and `r` are where its row goes in and comes out, and how quickly.
#[inline(always)]
fn soft(p: &mut [u8; 4], c: [u32; 4], x: usize, l: P, r: P, much: f32) {
    let x = x as f32 + 0.5;
    let k = (((x - l.0) * l.1 + 0.5).clamp(0.0, 1.0) + ((r.0 - x) * r.1 + 0.5).clamp(0.0, 1.0) - 1.0).max(0.0) * much;
    let k = (k * 256.0 + 0.5) as u32;
    *p = std::array::from_fn(|i| ((u32::from(p[i]) * (256 - k) + c[i] * k + 128) >> 8) as u8);
}

/// A thing as it was drawn once, for the picture's own size: put on it again a row at a time, to the nearest pixel.
#[derive(Clone, Debug)]
struct Stamp {
    x: i32,
    y: i32,
    w: usize,
    px: Vec<[u8; 4]>,
    /// Each row's: from where to where there's anything, and the longest run in it that's all there.
    rows: Vec<[u32; 4]>,
}

impl Stamp {
    fn new(thing: &Thing, k: f32) -> Stamp {
        let [l, t, r, b] = thing.bounds().map(|v| v * k);
        let (x, y) = (l.floor() as i32 - 1, t.floor() as i32 - 1);
        let (w, h) = ((r.ceil() as i32 + 1 - x).clamp(1, 2000) as usize, (b.ceil() as i32 + 1 - y).clamp(1, 2000) as usize);
        let mut px = vec![[0; 4]; w * h];
        let off = (-x as f32 / k, -y as f32 / k);
        thing.edge.iter().for_each(|run| flat_on(&mut px, (w, h), k, run, off, INK));
        for (c, faces) in &thing.faces {
            if let Faces::Flat(all) = faces {
                all.iter().for_each(|run| flat_on(&mut px, (w, h), k, run, off, *c));
            }
        }
        let rows = px
            .chunks_exact(w)
            .map(|row| {
                let first = row.iter().position(|p| p[3] > 0).unwrap_or(0);
                let last = row.iter().rposition(|p| p[3] > 0).map_or(first, |i| i + 1);
                let (mut best, mut from) = ((first, first), first);
                for i in first..=last {
                    if i == last || row.get(i).is_none_or(|p| p[3] < 255) {
                        if i - from > best.1 - best.0 {
                            best = (from, i);
                        }
                        from = i + 1;
                    }
                }
                [first, best.0, best.1, last].map(|v| v as u32)
            })
            .collect();
        Stamp { x, y, w, px, rows }
    }

    fn onto(&self, s: &mut Stage, off: P) {
        let (w, h, k) = (s.w as i32, s.h as i32, s.k);
        if !(off.0 + off.1).is_finite() || off.0.abs() + off.1.abs() > 1e5 {
            return;
        }
        let (x, y) = (self.x + (off.0 * k).round() as i32, self.y + (off.1 * k).round() as i32);
        if x >= w || x + self.w as i32 <= 0 {
            return;
        }
        let to = s.pixels_mut().as_chunks_mut::<4>().0;
        for ((i, row), from) in (y..).zip(&self.rows).zip(self.px.chunks_exact(self.w)) {
            if !(0..h).contains(&i) {
                continue;
            }
            let there = |v: u32| (v as i32 + x).clamp(0, w);
            let to = &mut to[(i * w) as usize..][..w as usize];
            let [a, b, c, d] = row.map(there);
            let under = |to: &mut [[u8; 4]], a: i32, b: i32| {
                for (p, q) in to[a as usize..b as usize].iter_mut().zip(&from[(a - x).max(0) as usize..]) {
                    let left = 256 - u32::from(q[3]) - u32::from(q[3] >> 7);
                    *p = std::array::from_fn(|i| (u32::from(q[i]) + ((u32::from(p[i]) * left + 128) >> 8)).min(255) as u8);
                }
            };
            if a < d {
                under(to, a, b);
                under(to, c, d);
            }
            if b < c {
                to[b as usize..c as usize].copy_from_slice(&from[(b - x) as usize..(c - x) as usize]);
            }
        }
    }
}

/// Some faces of one color.
#[derive(Clone, Debug)]
enum Faces {
    /// With no corner that goes in.
    Flat(Vec<Vec<P>>),
    /// Any shape there is, holes and all.
    Cut(Path),
}

/// Something with an outside, made of flat faces: back to front, those of one color together as long as nothing's between them.
#[derive(Clone, Default, Debug)]
struct Thing {
    edge: Vec<Vec<P>>,
    faces: Vec<(Rgb, Faces)>,
    /// What it throws on the ground.
    shade: Path,
    /// It, drawn: if it's all of flat faces, once it's been wanted.
    stamp: OnceCell<Stamp>,
}

impl Thing {
    fn face(&mut self, c: Rgb, run: Vec<P>) {
        match self.faces.last_mut() {
            Some((last, Faces::Flat(all))) if *last == c => all.push(run),
            _ => self.faces.push((c, Faces::Flat(vec![run]))),
        }
    }

    fn drawn(s: &mut Stage, (c, faces): &(Rgb, Faces), off: P) {
        match faces {
            Faces::Flat(all) => all.iter().for_each(|run| flat(s, run, off, *c)),
            Faces::Cut(path) => s.fill(path, &Map::shift(off.0, off.1), *c),
        }
    }

    /// All of it, and `last` drawn just before the last of its faces: what's seen through a hole in that.
    fn shown_with(&self, s: &mut Stage, off: P, last: impl FnOnce(&mut Stage)) {
        self.edge.iter().for_each(|run| flat(s, run, off, INK));
        if let Some((face, rest)) = self.faces.split_last() {
            rest.iter().for_each(|f| Thing::drawn(s, f, off));
            last(s);
            Thing::drawn(s, face, off);
        }
    }

    fn shown(&self, s: &mut Stage, off: P) {
        if s.small() || self.faces.iter().any(|f| matches!(f.1, Faces::Cut(_))) {
            return self.shown_with(s, off, |_| {});
        }
        self.stamp.get_or_init(|| Stamp::new(self, s.k)).onto(s, off);
    }

    /// The same for one that's made for a single picture.
    fn shown_once(&self, s: &mut Stage) {
        self.shown_with(s, (0.0, 0.0), |_| {});
    }

    /// What of it, `off` from where it was made, is inside `hole`, which has no corner that goes in.
    fn inside(&self, (x, y): P, hole: &[P]) -> Thing {
        // What's no more than a speck of one isn't worth having.
        let speck = |r: &[P]| r.iter().fold(f32::MIN, |m, p| m.max(p.1)) - r.iter().fold(f32::MAX, |m, p| m.min(p.1)) < 2.0;
        let cut = |run: &Vec<P>| Some(within(&run.iter().map(|p| (p.0 + x, p.1 + y)).collect::<Vec<P>>(), hole)).filter(|r| r.len() > 2 && !speck(r));
        let faces = self.faces.iter().map(|(c, f)| {
            let f = match f {
                Faces::Flat(all) => Faces::Flat(all.iter().filter_map(cut).collect()),
                Faces::Cut(path) => Faces::Cut(Path { runs: path.runs.iter().filter_map(cut).collect() }),
            };
            (*c, f)
        });
        Thing { edge: self.edge.iter().filter_map(cut).collect(), faces: faces.collect(), ..Thing::default() }
    }

    fn shaded(&self, s: &mut Stage, (x, y): P) {
        if !self.shade.runs.is_empty() {
            s.fill(&self.shade, &Map::shift(x, y), faint(INK, 0.35));
        }
    }

    /// Its left, top, right and bottom.
    fn bounds(&self) -> [f32; 4] {
        self.edge.iter().flatten().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |b, p| [b[0].min(p.0), b[1].min(p.1), b[2].max(p.0), b[3].max(p.1)])
    }
}

/// Makes a thing, on a site.
struct Build {
    site: Site,
    out: Thing,
    ink: f32,
}

impl Build {
    fn on(site: Site) -> Build {
        Build { site, out: Thing::default(), ink: EDGE }
    }

    fn quad(&mut self, c: Rgb, points: &[V3]) {
        let run = points.iter().map(|p| self.site.at(*p)).collect();
        self.out.face(c, grown(&wound(run), 0.25));
    }

    /// What of the ground it's between the sun and.
    fn casts(&mut self, points: impl Iterator<Item = V3>) {
        let run = hull(points.map(|[x, y, z]| self.site.at([x + SHADE.0 * z.max(0.0), y + SHADE.1 * z.max(0.0), 0.0])).collect());
        self.out.shade.runs.push(wound(run));
    }

    fn edged(&mut self, run: Vec<P>) {
        if self.ink > 0.0 {
            self.out.edge.push(grown(&run, self.ink));
        }
    }

    /// A block, from its least corner to its greatest.
    fn block(&mut self, a: V3, b: V3, t: Tint) {
        let c = |i: usize| -> V3 { [if i & 1 > 0 { b[0] } else { a[0] }, if i & 2 > 0 { b[1] } else { a[1] }, if i & 4 > 0 { b[2] } else { a[2] }] };
        self.edged([4, 5, 1, 3, 2, 6].iter().map(|i| self.site.at(c(*i))).collect());
        self.quad(t.left, &[c(2), c(3), c(7), c(6)]);
        self.quad(t.right, &[c(1), c(3), c(7), c(5)]);
        self.quad(t.top, &[c(4), c(5), c(7), c(6)]);
        self.casts((0..8).map(c));
    }

    /// A patch on what faces right, at `x`: from `y` to `y - w`, and up from `z`.
    fn right(&mut self, c: Rgb, [x, y, z]: V3, w: f32, h: f32) {
        self.quad(c, &[[x, y, z], [x, y - w, z], [x, y - w, z + h], [x, y, z + h]]);
    }

    /// The same on what faces left, at `y`: from `x` to `x + w`.
    fn left(&mut self, c: Rgb, [x, y, z]: V3, w: f32, h: f32) {
        self.quad(c, &[[x, y, z], [x + w, y, z], [x + w, y, z + h], [x, y, z + h]]);
    }

    /// And on what faces up, at `z`.
    fn flat(&mut self, c: Rgb, [x, y, z]: V3, w: f32, h: f32) {
        self.quad(c, &[[x, y, z], [x + w, y, z], [x + w, y + h, z], [x, y + h, z]]);
    }

    /// A roof over a block, with its ridge along y, `up` over its eaves.
    fn gable(&mut self, a: V3, w: f32, h: f32, up: f32, roof: Tint, wall: Rgb) {
        let [x, y, z] = a;
        let (m, t) = (x + w / 2.0, z + up);
        let all = [[x, y, z], [x + w, y, z], [x + w, y + h, z], [x, y + h, z], [m, y, t], [m, y + h, t]];
        self.edged(hull(all.iter().map(|p| self.site.at(*p)).collect()));
        self.quad(mix(roof.left, roof.right, 0.4), &[[x, y, z], [m, y, t], [m, y + h, t], [x, y + h, z]]);
        self.quad(wall, &[[x, y + h, z], [x + w, y + h, z], [m, y + h, t]]);
        self.quad(mix(roof.right, roof.top, 0.5), &[[x + w, y, z], [m, y, t], [m, y + h, t], [x + w, y + h, z]]);
        self.casts(all.into_iter());
    }

    /// A round thing `r` across its half, flat to `way` (0 what's right, 1 what's left), `deep` back from its middle: a wheel, an ear.
    fn disc(&mut self, at: V3, r: f32, deep: f32, way: usize, t: Tint, inside: Option<(f32, Rgb)>) {
        let (n, site) = (if r * self.site.step > 7.0 { 18 } else { 12 }, self.site);
        let ring = |r: f32, back: f32| -> Vec<P> {
            (0..n)
                .map(|i| (i as f32 / n as f32 * std::f32::consts::TAU).sin_cos())
                .map(|(s, c)| site.at(if way == 0 { [at[0] - back, at[1] + c * r, at[2] + s * r] } else { [at[0] + c * r, at[1] - back, at[2] + s * r] }))
                .collect()
        };
        let (front, back) = (ring(r, 0.0), ring(r, deep));
        let all = hull(front.iter().chain(&back).copied().collect());
        let face = if way == 0 { t.right } else { t.left };
        self.edged(all.clone());
        self.out.face(mix(t.top, face, 0.35), all);
        self.out.face(face, front);
        if let Some((k, c)) = inside {
            self.out.face(c, ring(r * k, 0.0));
        }
    }

    /// A line through places, as thick all along it.
    fn line(&mut self, points: &[V3], wide: f32, c: Rgb) {
        let run: Vec<P> = points.iter().map(|p| self.site.at(*p)).collect();
        for two in run.windows(2) {
            let l = (two[1].0 - two[0].0).hypot(two[1].1 - two[0].1).max(1e-4);
            let (nx, ny) = ((two[1].1 - two[0].1) / l * wide / 2.0, -(two[1].0 - two[0].0) / l * wide / 2.0);
            // Its ends are longer by half its width, for its corners to be whole.
            let (ex, ey) = (-ny * 0.7, nx * 0.7);
            let four = vec![(two[0].0 + nx - ex, two[0].1 + ny - ey), (two[1].0 + nx + ex, two[1].1 + ny + ey), (two[1].0 - nx + ex, two[1].1 - ny + ey), (two[0].0 - nx - ex, two[0].1 - ny - ey)];
            self.edged(four.clone());
            self.out.face(c, four);
        }
    }

    fn done(self) -> Thing {
        self.out
    }
}

// --- The name -----------------------------------------------------------------------------------------------------------------------------------

/// A slab cut to a shape: where the shape's (0, 0) is, and which ways its u, its v and its thickness go.
#[derive(Clone, Copy)]
struct Slab {
    at: V3,
    u: V3,
    v: V3,
    deep: V3,
}

impl Slab {
    /// A letter of the name as it stands on the site: its foot on the ground, along the street.
    fn standing(at: V3, cap: f32, thick: f32) -> Slab {
        Slab { at: plus(at, [0.0, 0.0, cap]), u: [0.0, -cap, 0.0], v: [0.0, 0.0, -cap], deep: [-thick, 0.0, 0.0] }
    }

    /// The same, tipped over its own foot by `turn` (0 it's standing, a quarter turn and it's on its face).
    fn tipped(at: V3, cap: f32, thick: f32, turn: f32) -> Slab {
        let (s, c) = turn.sin_cos();
        let up = [s, 0.0, c];
        Slab { at: plus(at, times(up, cap)), u: [0.0, -cap, 0.0], v: times(up, -cap), deep: [-c * thick, 0.0, s * thick] }
    }

    fn place(&self, (u, v): P, k: f32) -> V3 {
        std::array::from_fn(|i| self.at[i] + self.u[i] * u + self.v[i] * v + self.deep[i] * k)
    }

    fn face(&self, path: &Path, site: &Site, k: f32) -> Path {
        Path { runs: path.runs.iter().map(|run| run.iter().map(|p| site.at(self.place(*p, k))).collect()).collect() }
    }

    /// All of `path` in it: ink round it, its sides, and whichever of its two faces is seen.
    fn made(&self, path: &Path, site: &Site, t: Tint) -> Thing {
        let mut out = Thing::default();
        let (front, back) = (self.face(path, site, 0.0), self.face(path, site, 1.0));
        let l = |v: V3| dot(v, v).sqrt().max(1e-6);
        let (u, v, d) = (times(self.u, 1.0 / l(self.u)), times(self.v, 1.0 / l(self.v)), times(self.deep, 1.0 / l(self.deep)));
        let mut sides: Vec<(f32, Rgb, Vec<P>)> = Vec::new();
        for ((run, f), b) in path.runs.iter().zip(&front.runs).zip(&back.runs) {
            let n = run.len();
            for i in 0..n {
                let j = (i + 1) % n;
                let (du, dv) = (run[j].0 - run[i].0, run[j].1 - run[i].1);
                let long = du.hypot(dv);
                if long < 1e-5 {
                    continue;
                }
                let four = [f[i], f[j], b[j], b[i]];
                let mut four = four.to_vec();
                out.edge.push(grown(&four, EDGE));
                // What's inside it is on the right of the way its edge goes round, on a page whose y is down.
                let normal = plus(times(u, dv / long), times(v, -du / long));
                if dot(normal, SEEN) > 0.0 {
                    four = grown(&four, 0.5);
                    let p = self.place(run[i], 0.5);
                    sides.push((dot(p, SEEN), t.facing(normal), four));
                }
            }
        }
        sides.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, c, run) in sides {
            out.face(c, run);
        }
        // The nearer of its faces, over all that.
        let near = dot(d, SEEN) < 0.0;
        let n = if near { times(d, -1.0) } else { d };
        out.faces.push((t.facing(n), Faces::Cut(if near { front.clone() } else { back.clone() })));
        for run in &path.runs {
            let (f, b) = (self.thrown(run, site, 0.0), self.thrown(run, site, 1.0));
            let n = f.len();
            out.shade.runs.push(f.clone());
            out.shade.runs.push(b.clone());
            let area: f32 = (0..n).map(|i| (f[i], f[(i + 1) % n])).map(|(a, b)| a.0 * b.1 - b.0 * a.1).sum();
            let hole = area < 0.0;
            for i in 0..n {
                let j = (i + 1) % n;
                let mut four = wound(vec![f[i], f[j], b[j], b[i]]);
                if hole {
                    continue;
                }
                four.dedup();
                out.shade.runs.push(four);
            }
        }
        out
    }

    fn thrown(&self, run: &[P], site: &Site, k: f32) -> Vec<P> {
        run.iter().map(|p| self.place(*p, k)).map(|[x, y, z]| site.at([x + SHADE.0 * z.max(0.0), y + SHADE.1 * z.max(0.0), 0.0])).collect()
    }
}

// --- The crew -----------------------------------------------------------------------------------------------------------------------------------

/// Which way somebody faces: down to the right, down to the left, and away from either.
type Way = u8;
const RIGHT: Way = 0;
const LEFT: Way = 1;
const AWAY_LEFT: Way = 2;
const AWAY_RIGHT: Way = 3;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Legs {
    Stand,
    /// Four of them, over and over.
    Step(u8),
    /// On an edge, with them hanging over it.
    Sit,
}

/// What somebody has hold of.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Holds {
    Nothing,
    Lunch,
    Shovel,
    /// A flag in each hand.
    Flags,
    /// Whatever there is to read.
    Paper,
    Hammer,
}

/// Somebody at one moment. A hand is where it is from the middle of their feet, or of what they sit on: ahead, to their own right, and up.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Pose {
    way: Way,
    /// Which way they look: so many quarter turns from the way they face.
    look: i8,
    legs: Legs,
    bend: f32,
    hands: [V3; 2],
    holds: Holds,
    /// How far over their head their hat is.
    hat: f32,
}

const STANDS: Pose = Pose { way: RIGHT, look: 0, legs: Legs::Stand, bend: 0.0, hands: [[0.12, -0.42, 0.42], [0.12, 0.42, 0.42]], holds: Holds::Nothing, hat: 0.0 };

/// Who it is: their fur, what they have on, and their hat, if they've one. Only the crew's in orange.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Who {
    fur: Rgb,
    coat: Rgb,
    hat: Option<Rgb>,
}

const FURS: [Rgb; 5] = [[0x9a, 0x9a, 0xa8], [0x6e, 0x6a, 0x7c], [0xb8, 0x8e, 0x6a], [0xc9, 0xc2, 0xb6], [0x7f, 0x5a, 0x48]];
const PINK: Rgb = [0xf4, 0x9a, 0x9c];

fn one(n: u32) -> Who {
    Who { fur: FURS[n as usize % FURS.len()], coat: VEST, hat: Some(HAT) }
}

/// The one who does nothing.
fn idle() -> Who {
    Who { hat: Some(IDLE), ..one(0) }
}

/// Somebody who lives there.
fn passer(n: u32) -> Who {
    const COATS: [Rgb; 6] = [[0x2f, 0x8a, 0x7c], [0x8a, 0x3f, 0x7a], [0xc2, 0x3f, 0x4c], [0x3e, 0x5c, 0xa8], [0xd9, 0x9a, 0x2c], [0x4c, 0x7a, 0x3c]];
    Who { fur: FURS[(n * 3 + 2) as usize % FURS.len()], coat: COATS[n as usize % COATS.len()], hat: None }
}

/// How much bigger somebody is than what they're drawn at.
const BIG: f32 = 1.4;

/// A part of somebody: a block, a round of an ear, or a line; and the box it's in, for what's behind what.
enum Part {
    Block(V3, V3, Tint),
    Ear(V3),
    Eyes(V3, V3),
    Arm(Vec<V3>, Rgb),
    Tool(Holds, V3, V3),
}

/// Cheese and something green, `big` times as big as it is in somebody's hands.
fn lunch(b: &mut Build, m: V3, big: f32) {
    let r = 0.15 * big;
    for (low, high, c) in [(0.0, 0.10, [0xf2, 0xc9, 0x6a]), (0.10, 0.16, [0x6f, 0xb8, 0x4a]), (0.16, 0.26, [0xf2, 0xc9, 0x6a])] {
        b.block(plus(m, [-r, -r, low * big]), plus(m, [r, r, high * big]), tint(c));
    }
}

fn somebody(who: Who, p: &Pose, step: f32) -> Thing {
    let mut b = Build::on(Site { x: 0.0, y: 0.0, step: step * BIG });
    let turn = |way: Way, [f, r, z]: V3| -> V3 {
        match way & 3 {
            0 => [f, r, z],
            1 => [-r, f, z],
            2 => [-f, -r, z],
            _ => [r, -f, z],
        }
    };
    let p_way = p.way;
    let mut parts: Vec<(V3, V3, Part)> = Vec::new();
    let mut block = |way: Way, a: V3, c: V3, t: Tint| {
        let (p, q) = (turn(way, a), turn(way, c));
        let (lo, hi): (V3, V3) = (std::array::from_fn(|i| p[i].min(q[i])), std::array::from_fn(|i| p[i].max(q[i])));
        parts.push((lo, hi, Part::Block(lo, hi, t)));
    };
    let (jeans, boots, vest) = (tint([0x3d, 0x55, 0x8f]), tint([0x4a, 0x35, 0x30]), tint(who.coat));
    let tape = tint(if who.coat == VEST { [0xff, 0xf0, 0x9a] } else { mix(who.coat, INK, 0.45) });
    let fur = tint(who.fur);
    let hip = match p.legs {
        Legs::Stand | Legs::Step(_) => {
            let swing = |side: usize| match p.legs {
                Legs::Step(n) => [[0.26, 0.0], [0.0, 0.10], [-0.26, 0.0], [0.0, 0.0]][(n as usize + side * 2) & 3],
                _ => [0.0, 0.0],
            };
            for side in 0..2 {
                let r = if side == 0 { -0.30 } else { 0.05 };
                let [f, up] = swing(side);
                block(p.way, [f - 0.15, r, up + 0.12], [f * 0.6 + 0.13, r + 0.25, 0.46], jeans);
                block(p.way, [f - 0.17, r - 0.01, up], [f + 0.24, r + 0.26, up + 0.15], boots);
            }
            0.44
        }
        Legs::Sit => {
            for r in [-0.31, 0.06] {
                block(p.way, [0.0, r, 0.0], [0.60, r + 0.25, 0.25], jeans);
                block(p.way, [0.36, r, -0.38], [0.60, r + 0.25, 0.0], jeans);
                block(p.way, [0.36, r - 0.01, -0.52], [0.74, r + 0.26, -0.36], boots);
            }
            0.0
        }
    };
    let (lean, up) = (p.bend, hip);
    block(p.way, [-0.24, -0.33, up], [0.22, 0.33, up + 0.30], vest);
    block(p.way, [-0.25, -0.34, up + 0.26], [0.23, 0.34, up + 0.36], tape);
    block(p.way, [-0.24 + lean * 0.5, -0.33, up + 0.36], [0.22 + lean * 0.5, 0.33, up + 0.60], vest);
    let face = ((i32::from(p.way) + i32::from(p.look)).rem_euclid(4)) as Way;
    // Where the head's middle is: over the body's, whichever way it looks.
    let mid = turn(p.way, [lean, 0.0, 0.0]);
    let back = turn((4 - face) & 3, mid);
    let head = |v: V3| -> V3 { [v[0] + back[0], v[1] + back[1], v[2] + up + 0.58 - lean.abs() * 0.15] };
    block(face, head([-0.30, -0.35, 0.0]), head([0.32, 0.35, 0.56]), fur);
    block(face, head([0.32, -0.15, 0.02]), head([0.56, 0.15, 0.20]), tint(mix(who.fur, [255, 235, 225], 0.4)));
    block(face, head([0.56, -0.07, 0.10]), head([0.65, 0.07, 0.21]), tint(PINK));
    if let Some(hat) = who.hat {
        let h = p.hat + 0.54;
        block(face, head([-0.35, -0.38, h]), head([0.44, 0.38, h + 0.07]), tint(hat));
        block(face, head([-0.30, -0.33, h + 0.08]), head([0.34, 0.33, h + 0.28]), tint(hat));
        block(face, head([-0.24, -0.09, h + 0.28]), head([0.28, 0.09, h + 0.35]), tint(hat));
    }
    for r in [-0.47, 0.47] {
        let at = turn(face, head([-0.10, r, 0.64]));
        let flat = turn(face, [0.06, 0.27, 0.27]).map(f32::abs);
        parts.push((plus(at, times(flat, -0.7)), plus(at, times(flat, 0.7)), Part::Ear(at)));
    }
    let (e0, e1) = (turn(face, head([0.325, -0.27, 0.24])), turn(face, head([0.325, 0.27, 0.24])));
    parts.push((e0, e1, Part::Eyes(e0, e1)));
    for (i, r) in [-0.36f32, 0.36].into_iter().enumerate() {
        let (a, c) = ([lean * 0.5, r, up + 0.52], p.hands[i]);
        let c = [c[0], c[1], c[2]];
        // An elbow, as far out as leaves the arm as long as it is.
        let half = times(plus(a, c), 0.5);
        let d = dot(plus(a, times(c, -1.0)), plus(a, times(c, -1.0))).sqrt();
        let out = (0.32f32.powi(2) - (d / 2.0).powi(2)).max(0.0).sqrt();
        let elbow = plus(half, [-out * 0.5, out * r.signum() * 0.7, -out * 0.5]);
        let run: Vec<V3> = [a, elbow, c].iter().map(|v| turn(p.way, *v)).collect();
        let lo = run.iter().fold([f32::MAX; 3], |m, v| std::array::from_fn(|i| m[i].min(v[i])));
        let hi = run.iter().fold([f32::MIN; 3], |m, v| std::array::from_fn(|i| m[i].max(v[i])));
        parts.push((lo, hi, Part::Arm(run, mix(who.coat, [110, 20, 20], 0.35))));
    }
    if p.holds != Holds::Nothing {
        let (a, c) = (turn(p.way, p.hands[0]), turn(p.way, p.hands[1]));
        let m = times(plus(a, c), 0.5);
        parts.push((plus(m, [-0.05; 3]), plus(m, [0.05; 3]), Part::Tool(p.holds, a, c)));
    }
    // Back to front: each as soon as nothing that's left is behind it.
    let behind = |a: &(V3, V3, Part), b: &(V3, V3, Part)| (0..3).any(|i| a.1[i] <= b.0[i] + 0.02) && !(0..3).any(|i| b.1[i] <= a.0[i] + 0.02);
    let depth = |p: &(V3, V3, Part)| dot(plus(p.0, p.1), SEEN);
    parts.sort_by(|a, b| depth(a).total_cmp(&depth(b)));
    while !parts.is_empty() {
        let next = (0..parts.len()).find(|i| (0..parts.len()).all(|j| j == *i || !behind(&parts[j], &parts[*i]))).unwrap_or(0);
        let (_, _, part) = parts.remove(next);
        match part {
            Part::Block(a, c, t) => b.block(a, c, t),
            Part::Ear(at) => {
                let away = face == AWAY_LEFT || face == AWAY_RIGHT;
                let way = (face & 1) as usize;
                let ahead = turn(face & 1, [0.05, 0.0, 0.0]);
                b.disc(plus(at, ahead), 0.28, 0.10, way, fur, (!away).then_some((0.62, mix(PINK, [120, 60, 90], if way == 0 { 0.0 } else { 0.35 }))));
            }
            Part::Eyes(p, q) => {
                if face == RIGHT || face == LEFT {
                    for k in [0.14, 0.86] {
                        let at: V3 = std::array::from_fn(|i| p[i] + (q[i] - p[i]) * k);
                        if face == RIGHT { b.right(INK, plus(at, [0.0, 0.065, 0.0]), 0.13, 0.20) } else { b.left(INK, plus(at, [-0.065, 0.0, 0.0]), 0.13, 0.20) }
                    }
                }
            }
            Part::Arm(run, c) => {
                b.line(&run, 0.21 * b.site.step, c);
                let hand = b.site.at(run[2]);
                let r = 0.15 * b.site.step;
                let ring: Vec<P> = (0..8).map(|i| (i as f32 * std::f32::consts::FRAC_PI_4).sin_cos()).map(|(s, c)| (hand.0 + c * r, hand.1 + s * r)).collect();
                b.edged(ring.clone());
                b.out.face(PINK, ring);
            }
            Part::Tool(what, p, q) => match what {
                Holds::Lunch => {
                    lunch(&mut b, times(plus(p, q), 0.5), 1.0);
                }
                Holds::Shovel => {
                    let d = plus(q, times(p, -1.0));
                    let foot = plus(q, times(d, 1.0));
                    b.line(&[p, foot], 2.2, [0xa8, 0x72, 0x3f]);
                    b.line(&[foot, plus(foot, times(d, 0.5))], 6.0, [0xb9, 0xc2, 0xcc]);
                }
                Holds::Flags => {
                    for (hand, c) in [(p, [0x3d, 0xa8, 0x5c]), (q, [0xde, 0x36, 0x3a])] {
                        let from = plus(times(turn(p_way, [0.0, 0.0, 0.0]), 0.0), [0.0, 0.0, 0.95]);
                        let d = plus(hand, times(from, -1.0));
                        let d = times(d, 1.0 / dot(d, d).sqrt().max(0.1));
                        let tip = plus(hand, times(d, 0.95));
                        b.line(&[hand, tip], 2.0, [0x7a, 0x4e, 0x32]);
                        let root = plus(hand, times(d, 0.25));
                        let hang = if d[2] > 0.6 { turn(p_way, [0.0, if hand == p { -0.62 } else { 0.62 }, 0.0]) } else { [0.0, 0.0, 0.62] };
                        let four: Vec<P> = [root, tip, plus(tip, hang), plus(root, hang)].iter().map(|v| b.site.at(*v)).collect();
                        b.edged(four.clone());
                        b.out.face(c, wound(four));
                    }
                }
                Holds::Paper => {
                    let m = times(plus(p, q), 0.5);
                    let side = turn(p_way, [0.0, 0.34, 0.0]);
                    let four: Vec<P> = [plus(m, side), plus(m, times(side, -1.0)), plus(m, plus(times(side, -1.0), [0.0, 0.0, 0.5])), plus(m, plus(side, [0.0, 0.0, 0.5]))].iter().map(|v| b.site.at(*v)).collect();
                    b.edged(four.clone());
                    b.out.face([0xe4, 0xdc, 0xc4], wound(four));
                }
                Holds::Hammer => {
                    let m = times(plus(p, q), 0.5);
                    let out = turn(p_way, if m[2] > 1.0 { [-0.10, 0.0, 0.62] } else { [0.58, 0.0, -0.10] });
                    let end = plus(m, out);
                    b.line(&[m, end], 2.4, [0xa8, 0x72, 0x3f]);
                    b.block(plus(end, [-0.20, -0.20, -0.14]), plus(end, [0.20, 0.20, 0.14]), tint([0x8a, 0x92, 0xa4]));
                }
                Holds::Nothing => {}
            },
        }
    }
    // On the ground they've one shadow, not one for each part of them.
    let site = b.site;
    let mut out = b.done();
    out.shade = Path::default();
    if p.legs != Legs::Sit {
        let r = 0.36;
        let corners = [[-r, -r], [r, -r], [r, r], [-r, r]];
        let run = hull(corners.iter().flat_map(|[x, y]| [0.0, 1.9].map(|z| site.at([x + SHADE.0 * z, y + SHADE.1 * z, 0.0]))).collect());
        out.shade.runs.push(wound(run));
    }
    out
}

// --- The street ---------------------------------------------------------------------------------------------------------------------------------

/// What light it's in, and what the ground is: the play's to say.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Day {
    ground: Rgb,
    paved: Rgb,
    /// What everything's color goes towards, and how far.
    air: Rgb,
    much: f32,
    lamps: bool,
}

const DAYS: [Day; 4] = [
    Day { ground: [0x8c, 0xc5, 0x6a], paved: [0xe6, 0xd3, 0xa1], air: [255, 240, 200], much: 0.0, lamps: false },
    Day { ground: [0xd9, 0xb0, 0x6c], paved: [0xe6, 0xd3, 0xa1], air: [255, 240, 200], much: 0.0, lamps: false },
    Day { ground: [0x86, 0x62, 0xb4], paved: [0xc9, 0xa2, 0xd6], air: [150, 70, 170], much: 0.24, lamps: true },
    Day { ground: [0x2b, 0x3b, 0x6b], paved: [0x3c, 0x4c, 0x82], air: [22, 26, 74], much: 0.52, lamps: true },
];

impl Day {
    fn on(&self, c: Rgb) -> Rgb {
        mix(c, self.air, self.much)
    }

    fn tint(&self, t: Tint) -> Tint {
        Tint { top: self.on(t.top), right: self.on(t.right), left: self.on(t.left) }
    }

    fn of(&self, c: Rgb) -> Tint {
        self.tint(tint(c))
    }

    fn pane(&self, lit: bool) -> Rgb {
        if self.lamps && lit { HAT } else { self.on([0x3a, 0x4a, 0x72]) }
    }
}

/// Where the p's foot is in the picture, in the `n`th ident. On a screen all of the name's in title safe, from the p's foot to the top of the 1; and
/// where there's something painted on the road it stands further to the left, for that to be in it too. On a set it's as big as it can be.
fn site_of(n: usize, small: bool) -> Site {
    if small { Site { x: 140.0, y: 384.0, step: 16.0 } } else { Site { x: if n == 1 { 96.0 } else { 150.0 }, y: 373.0, step: 14.5 } }
}

/// The hole the p's tail goes down: where it is on the site, and how deep.
const PIT: [f32; 4] = [-2.3, -3.1, 4.3, 4.3];
const DEEP: f32 = 3.24;

/// A hole with the seven dyes in its walls: [least x, least y, greatest x, greatest y], and how deep.
fn pit(s: &mut Stage, site: Site, day: &Day, [x0, y0, x1, y1]: [f32; 4], deep: f32) {
    let mut b = Build::on(site);
    b.ink = 0.0;
    let slab = 0.30f32.min(deep * 0.2);
    b.flat(day.on(mix(DYES[0], [255, 200, 190], 0.10)), [x0, y0, -deep], x1 - x0, y1 - y0);
    for i in 0..7 {
        // The most acid's lowest.
        let c = DYES[6 - i];
        let (top, low) = (-slab - (deep - slab) * i as f32 / 7.0, -slab - (deep - slab) * (i + 1) as f32 / 7.0);
        let t = day.tint(Tint { top: c, right: c, left: mix(c, [30, 14, 50], 0.45) });
        b.right(t.right, [x0, y1, low], y1 - y0, top - low);
        b.left(t.left, [x0, y0, low], x1 - x0, top - low);
    }
    let edge = day.of([0xa8, 0x9f, 0x92]);
    b.right(edge.right, [x0, y1, -slab], y1 - y0, slab);
    b.left(edge.left, [x0, y0, -slab], x1 - x0, slab);
    // Only what's seen through the hole.
    let hole: Vec<P> = [[x0, y0], [x1, y0], [x1, y1], [x0, y1]].iter().map(|[x, y]| site.at([*x, *y, 0.0])).collect();
    for (c, faces) in b.done().faces {
        if let Faces::Flat(all) = faces {
            all.iter().map(|r| within(r, &hole)).for_each(|r| flat(s, &r, (0.0, 0.0), c));
        }
    }
}

/// What of `run` is inside `hole`, which has no corner that goes in.
fn within(run: &[P], hole: &[P]) -> Vec<P> {
    let hole = wound(hole.to_vec());
    let mut run = run.to_vec();
    for i in 0..hole.len() {
        let (a, b) = (hole[i], hole[(i + 1) % hole.len()]);
        let side = |p: P| (b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0);
        let mut out = Vec::with_capacity(run.len() + 2);
        for j in 0..run.len() {
            let (p, q) = (run[j], run[(j + 1) % run.len()]);
            let (d, e) = (side(p), side(q));
            if d >= 0.0 {
                out.push(p);
            }
            if (d >= 0.0) != (e >= 0.0) {
                let k = d / (d - e);
                out.push((lerp(p.0, q.0, k), lerp(p.1, q.1, k)));
            }
        }
        run = out;
    }
    run
}

/// A house: from its nearest corner on the ground back, how long it is along the street, how deep, how tall; what it's made of; and its number,
/// for which of its windows are lit and what's on its roof.
#[allow(clippy::too_many_arguments)]
fn house(site: Site, day: &Day, [x, y]: [f32; 2], long: f32, deep: f32, tall: f32, c: Rgb, n: u32) -> Thing {
    let mut b = Build::on(site);
    let t = day.of(c);
    b.block([x - deep, y - long, 0.0], [x, y, tall], t);
    let (rows, across, side) = (((tall - 0.6) / 1.75) as usize, ((long - 0.5) / 1.35) as usize, ((deep - 0.5) / 1.35) as usize);
    let frame = day.of(mix(c, [255, 240, 210], 0.5));
    let dark = |c: Rgb| mix(c, INK, 0.25);
    // Every frame, then every pane that's dark, then every one that's lit: what's of one color is drawn at once.
    let mut panes: Vec<(bool, bool, V3)> = Vec::new();
    let mut door = None;
    for r in 0..rows {
        let z = 0.75 + r as f32 * 1.75;
        for i in 0..across {
            let at = y - (long - across as f32 * 1.35) / 2.0 - 0.25 - i as f32 * 1.35;
            let k = chance(n, (r * 40 + i) as u32);
            if r == 0 && i == n as usize % across.max(1) {
                door = Some(at);
            } else {
                panes.push((true, k < 0.55, [x, at, z]));
            }
        }
        for i in 0..side {
            let at = x - deep + (deep - side as f32 * 1.35) / 2.0 + 0.25 + i as f32 * 1.35;
            panes.push((false, chance(n, (900 + r * 40 + i) as u32) < 0.4, [at, y, z]));
        }
    }
    for (right, _, [x, y, z]) in &panes {
        if *right { b.right(frame.right, [*x, y + 0.08, z - 0.08], 1.0, 1.16) }
    }
    for (right, _, [x, y, z]) in &panes {
        if !*right { b.left(frame.left, [x - 0.08, *y, z - 0.08], 1.0, 1.16) }
    }
    for lit in [false, true] {
        for on_right in [true, false] {
            let c = if on_right { day.pane(lit) } else { dark(day.pane(lit)) };
            for (_, _, at) in panes.iter().filter(|p| p.0 == on_right && p.1 == lit) {
                if on_right { b.right(c, *at, 0.84, 1.0) } else { b.left(c, *at, 0.84, 1.0) }
            }
        }
    }
    if let Some(at) = door {
        b.right(day.of([0x2e, 0x5e, 0x6b]).right, [x, at, 0.0], 0.95, 1.75);
        b.right(day.pane(true), [x, at - 0.22, 1.05], 0.5, 0.4);
    }
    match n % 3 {
        0 => b.gable([x - deep, y - long, tall], deep, long, deep * 0.42, day.of([0x6d, 0x3f, 0x4e]), t.left),
        1 => {
            // A flat roof, with a wall round it and somebody's water in a tank.
            b.flat(mix(t.top, INK, 0.28), [x - deep + 0.3, y - long + 0.3, tall], deep - 0.6, long - 0.6);
            b.block([x - deep + 0.8, y - long + 0.8, tall], [x - deep + 2.2, y - long + 2.2, tall + 1.3], day.of([0x9a, 0x8a, 0x7a]));
        }
        _ => {
            b.flat(mix(t.top, INK, 0.28), [x - deep + 0.3, y - long + 0.3, tall], deep - 0.6, long - 0.6);
            b.block([x - 1.7, y - long + 0.7, tall], [x - 0.9, y - long + 1.5, tall + 0.9], day.of([0x8a, 0x92, 0xa4]));
            b.block([x - deep + 0.6, y - 1.6, tall], [x - deep + 1.3, y - 0.9, tall + 1.6], day.tint(BRICK));
        }
    }
    b.done()
}

fn tree(site: Site, day: &Day, [x, y]: [f32; 2], n: u32) -> Thing {
    let mut b = Build::on(site);
    let c = if n.is_multiple_of(3) { [0x5f, 0xa8, 0x4a] } else { [0x3f, 0x8f, 0x56] };
    b.block([x - 0.18, y - 0.18, 0.0], [x + 0.18, y + 0.18, 1.0], day.of([0x7a, 0x4e, 0x32]));
    b.block([x - 0.85, y - 0.85, 0.9], [x + 0.85, y + 0.85, 2.3], day.of(c));
    b.block([x - 0.55, y - 0.55, 2.3], [x + 0.55, y + 0.55, 3.2], day.of(c));
    b.done()
}

// --- The house ----------------------------------------------------------------------------------------------------------------------------------

/// A house or a tree, and where its middle is: across the street, and along it.
struct Home {
    x: f32,
    y: f32,
    thing: Thing,
}

/// A street, as one play has it: what stands along it, back to front.
struct Town {
    key: (usize, u32),
    /// Where it is in the picture, when it's where it belongs.
    site: Site,
    day: Day,
    homes: Vec<Home>,
    /// The name's letters, standing.
    letters: [Thing; 3],
}

/// The strips of ground there are along a street: from where to where across it.
const PAVED: [f32; 2] = [-6.0, 7.0];
const ROADS: [f32; 2] = [7.3, 13.6];
const FAR_SIDE: [f32; 2] = [13.9, 17.6];
/// How far the site goes in the picture: past every corner of it.
const ENDS: [f32; 4] = [-60.0, 28.0, -60.0, 17.0];
/// How thick the ground is, when it's anywhere but where it belongs.
const THICKNESS: f32 = 3.0;

const WALLS: [Rgb; 6] = [[0xc7, 0x45, 0x2f], [0xe0, 0x9a, 0x3e], [0x3f, 0x8f, 0x8c], [0x7a, 0x5c, 0x9c], [0xc4, 0x6a, 0x4a], [0x4f, 0x7c, 0xb0]];

impl Town {
    fn new(n: usize, site: Site, air: &Air) -> Town {
        let by = |i: u32| air.chance(n as u32 * 100 + i);
        let day = DAYS[(by(1) * 4.0) as usize & 3];
        let mut homes = Vec::new();
        let mut k = (by(2) * 60.0) as u32;
        // Where a street comes apart there's no house across the cut.
        let whole: &[[f32; 2]] = &[[-37.0, 13.0]];
        let parts = match n {
            1 => [&[[-37.0, CUTS[0]], [CUTS[0], CUTS[1]], [CUTS[1], 13.0]][..]; 2],
            2 => [&[[-37.0, GAP[0] - 0.8], [GAP[1] + 0.8, 13.0]][..], &[[-37.0, GAP[0] - 6.0], [GAP[1] + 6.4, 13.0]][..]],
            _ => [whole; 2],
        };
        if n == 1 {
            // A street that's driven off leaves by its back gardens.
            for i in 0..18 {
                let (x, y) = (-24.0 - 6.0 * (i % 3) as f32 - 3.0 * chance(k + i, 15), -36.0 + 2.7 * i as f32);
                if !CUTS.iter().any(|c| (y - c).abs() < 1.6) {
                    homes.push(Home { x, y, thing: tree(site, &day, [x, y], k + i) });
                }
            }
        }
        for ((x, deep, low), parts) in [(-15.0, 5.0, 4.6), (-7.6, 4.4, 2.9)].into_iter().zip(parts) {
            for [from, to] in parts {
                let mut left = ((to - from) / 6.4).round().max(1.0);
                let mut y = *from;
                while left > 0.5 {
                    k += 1;
                    let even = (to - y) / left;
                    let long = if left > 1.5 { even * (0.82 + 0.36 * chance(k, 11)) } else { even };
                    let tall = low + 1.75 * (chance(k, 12) * 2.6).floor();
                    y += long;
                    homes.push(Home { x, y: y - long / 2.0, thing: house(site, &day, [x, y - 0.4], long - 0.8, deep, tall, WALLS[k as usize % WALLS.len()], k) });
                    left -= 1.0;
                }
            }
        }
        if n == 2 {
            // The two there's only just no room between, the far one first.
            for (i, (y, long)) in [(GAP[0], 5.8), (GAP[1] + 6.0, 6.0)].into_iter().enumerate() {
                let c = WALLS[(k as usize + i * 2) % 3];
                homes.push(Home { x: NARROW + 4.4, y: y - long / 2.0, thing: house(site, &day, [NARROW + 4.4, y], long, 4.4, 2.9, c, 3 * (k + i as u32)) });
            }
        }
        for i in 0..14 {
            let y = -36.0 + i as f32 * 4.0;
            if chance(k + i, 13) < 0.7 && !(n == 1 && (-19.0..-7.0).contains(&y)) {
                homes.push(Home { x: 20.0, y, thing: tree(site, &day, [20.0 + 2.0 * chance(k + i, 14), y], k + i) });
            }
        }
        let logo = look::logo();
        let letters = std::array::from_fn(|i| Slab::standing([0.0; 3], CAP, THICK).made(&logo.letters[i], &site, NAME));
        Town { key: (n, air.seed), site, day, homes, letters }
    }

    /// The ground, from `y0` to `y1` along the street and from `x0` to `x1` across it. While it `goes` along by, there's nothing to be seen of what's
    /// across it.
    fn ground(&self, s: &mut Stage, site: Site, [x0, x1, y0, y1]: [f32; 4], goes: bool) {
        let day = &self.day;
        // Each goes a little way under the next.
        let strip = |s: &mut Stage, c: Rgb, a: f32, b: f32| {
            let (a, b) = (a.max(x0), (b + 0.12).min(x1));
            if a < b {
                flat(s, &[[a, y0], [b, y0], [b, y1], [a, y1]].map(|[x, y]| site.at([x, y, 0.0])), (0.0, 0.0), c);
            }
        };
        strip(s, day.ground, x0, PAVED[0]);
        let kerb = day.on([0xb4, 0xa8, 0x94]);
        strip(s, day.paved, PAVED[0], PAVED[1]);
        strip(s, kerb, PAVED[1], ROADS[0]);
        strip(s, day.on(ROAD.top), ROADS[0], ROADS[1]);
        strip(s, day.on(ROAD.left), ROADS[0], ROADS[0] + 0.3);
        strip(s, kerb, ROADS[1], FAR_SIDE[0]);
        strip(s, day.paved, FAR_SIDE[0], FAR_SIDE[1]);
        strip(s, day.ground, FAR_SIDE[1], x1);
        // Slabs, two by two; and the line down the middle of the road.
        let mut b = Build::on(site);
        b.ink = 0.0;
        let seam = mix(day.paved, INK, 0.14);
        for paved in [PAVED, FAR_SIDE] {
            let (a, c) = (paved[0].max(x0), paved[1].min(x1));
            if a < c {
                let first = (y0.max(ENDS[2]) / 2.0).ceil() as i32;
                for i in first..first + if goes { 0 } else { 60 } {
                    let y = i as f32 * 2.0;
                    if y < y1 {
                        b.line(&[[a, y, 0.0], [c, y, 0.0]], 1.0, seam);
                    }
                }
                let mut x = paved[0] + 1.0;
                while x < c {
                    if x > a {
                        b.line(&[[x, y0, 0.0], [x, y1, 0.0]], 1.0, seam);
                    }
                    x += 2.0;
                }
            }
        }
        if x0 < 10.3 && x1 > 10.6 {
            let first = (y0.max(ENDS[2]) / 3.0).ceil() as i32;
            for y in (first..first + 40).map(|i| i as f32 * 3.0).filter(|y| y + 1.5 < y1) {
                b.flat(day.on(HAT), [10.3, y, 0.0], 0.28, 1.5);
            }
        }
        b.done().shown_once(s);
    }

    /// Draws a few of its houses, for them to be there when they're wanted; false if they all are.
    fn readied(&self, s: &Stage) -> bool {
        let mut some = false;
        for h in self.homes.iter().filter(|h| !s.small() && h.thing.stamp.get().is_none()).take(7) {
            h.thing.stamp.get_or_init(|| Stamp::new(&h.thing, s.k));
            some = true;
        }
        some
    }

    /// Those of what stands on it that `which` says (by how far across the street they are, and how far along), `off` from where they belong in the
    /// picture; on the ground, or on their way up out of it, and then there's nothing of their shadows yet.
    fn stands(&self, s: &mut Stage, off: P, grounded: bool, which: impl Fn(f32, f32) -> bool) {
        let on = |b: [f32; 4]| b[2] + off.0 > 0.0 && b[0] + off.0 < 640.0 && b[3] + off.1 > 0.0 && b[1] + off.1 < 480.0;
        let there = |h: &&Home| which(h.x, h.y) && on(h.thing.bounds());
        if grounded {
            let mut shade = Path::default();
            for h in self.homes.iter().filter(there) {
                shade.runs.extend_from_slice(&h.thing.shade.runs);
            }
            s.fill(&shade, &Map::shift(off.0, off.1), faint(INK, 0.35));
        }
        for h in self.homes.iter().filter(there) {
            h.thing.shown(s, off);
        }
    }
}

/// The cut edge of the ground where it faces left, at `y`, from `a` to `b` across the street: its slabs, and the seven dyes under them.
fn cut_left(s: &mut Stage, site: Site, day: &Day, y: f32, a: f32, b: f32) {
    let mut all = Build::on(site);
    all.edged([[a, 0.0], [b, 0.0], [b, -THICKNESS], [a, -THICKNESS]].iter().map(|[x, z]| site.at([*x, y, *z])).collect());
    for (c, top, low) in layers(THICKNESS) {
        all.left(day.on(mix(c, [40, 20, 70], 0.24)), [a, y, low], b - a, top - low);
    }
    all.done().shown_once(s);
}

/// The same where it faces right, at `x`, from `a` to `b` along the street.
fn cut_right(s: &mut Stage, site: Site, day: &Day, x: f32, a: f32, b: f32) {
    let mut all = Build::on(site);
    all.edged([[a, 0.0], [b, 0.0], [b, -THICKNESS], [a, -THICKNESS]].iter().map(|[y, z]| site.at([x, *y, *z])).collect());
    for (c, top, low) in layers(THICKNESS) {
        all.right(day.on(c), [x, b, low], b - a, top - low);
    }
    all.done().shown_once(s);
}

/// What's under a street, `deep` of it: the slabs, and then the dyes, the most acid lowest. Each with its top and its foot.
fn layers(deep: f32) -> impl Iterator<Item = (Rgb, f32, f32)> {
    let slab = 0.3f32.min(deep * 0.2);
    let each = (deep - slab) / 7.0;
    std::iter::once(([0xa8, 0x9f, 0x92], 0.0, -slab)).chain((0..7).map(move |i| (DYES[6 - i], -slab - each * i as f32, -slab - each * (i + 1) as f32)))
}

/// The name's p, `off` from where it belongs on `site`: there's a tank in it, with a window, and so much dye in that as `full` says (0 none, 1 all it holds).
fn tank(s: &mut Stage, p: &Thing, site: Site, off: P, day: &Day, full: f32) {
    let site = Site { x: site.x + off.0, y: site.y + off.1, ..site };
    tank_of(s, p, off, day, full, site.plane([-0.5, 0.0, CAP], [0.0, -CAP, 0.0], [0.0, 0.0, -CAP]));
}

/// The same for a p of any size, with `m` the way onto the picture from the name as it's drawn to the glass of the window.
fn tank_of(s: &mut Stage, p: &Thing, off: P, day: &Day, full: f32, m: Map) {
    let drop = &look::logo().drop;
    p.shown_with(s, off, |s| {
        s.fill(drop, &m, day.on([0x1e, 0x3c, 0x5a]));
        let level = lerp(0.80, 0.42, full.clamp(0.0, 1.0));
        let dye = Path { runs: drop.runs.iter().map(|r| within(r, &[(0.0, level), (1.0, level), (1.0, 1.0), (0.0, 1.0)])).filter(|r| r.len() > 2).collect() };
        s.fill(&dye, &m, PIPE.right);
        // The top of it, as far back as the glass is from it.
        let (l, r) = dye.runs.iter().flatten().filter(|p| p.1 < level + 0.004).fold((1.0f32, 0.0f32), |(l, r), p| (l.min(p.0), r.max(p.0)));
        if l < r {
            s.fill(&Path::of(vec![(l, level), (r, level), (r, level + 0.035), (l, level + 0.035)]), &m, PIPE.top);
        }
    });
}

/// Dust where something heavy's come down, `age` seconds ago: four cubes of it, and four poses.
fn dust(s: &mut Stage, site: Site, day: &Day, at: V3, age: f32, big: f32) {
    let n = (age * 10.0).floor();
    if !(0.0..4.0).contains(&n) {
        return;
    }
    let mut b = Build::on(site);
    let r = (0.42 - 0.08 * n) * big;
    for (x, y) in [(-1.0, -0.4), (0.3, -1.0), (-0.3, 1.0), (1.0, 0.4)] {
        let far = (0.8 + 0.7 * n) * big;
        let p = plus(at, [x * far, y * far, 0.2 + 0.35 * n * big]);
        b.block(plus(p, [-r; 3]), plus(p, [r; 3]), day.of([0xe4, 0xcf, 0xa6]));
    }
    b.done().shown_once(s);
}

pub(in super::super) struct TwoAcross {
    crew: Vec<(Who, Pose, u32, Rc<Thing>)>,
    town: Option<Town>,
    /// A pair of legs under a street that's being carried, four poses of them.
    legs: Vec<Thing>,
    /// The street as it stands, without whatever moves in it: none until it's been drawn.
    kept: (Option<u32>, Vec<u8>),
    /// The name, in a street that's in three: which part each piece of it's on. And the same of what's on the road, with where that's painted and how tall.
    pieces: Vec<(usize, Thing)>,
    motto: Vec<(Path, V3, f32)>,
    /// The picture under an ident, while that's being cut through.
    under: Vec<u8>,
    /// When what an ident's about happens, in seconds from the cut: on a beat, if there's one near enough.
    hit: f32,
    work: Works,
    /// The name, as it stands in the corner of a video.
    corner: Option<[Thing; 3]>,
    /// The lorries with a song's lines on; which lines those are, and how big a step is on them.
    fleet: (String, f32, Vec<Lorry>),
    said: Option<Hoarding>,
    halt: Option<Halt>,
    cars: Vec<Thing>,
}

pub(in super::super) fn new() -> TwoAcross {
    TwoAcross { crew: Vec::new(), town: None, legs: Vec::new(), kept: (None, Vec::new()), pieces: Vec::new(), motto: Vec::new(), under: Vec::new(), hit: 0.0, work: Works::default(), corner: None, fleet: (String::new(), WORKS.step, Vec::new()), said: None, halt: None, cars: Vec::new() }
}

/// How many of the crew are kept as they were last drawn.
const KEPT: usize = 96;

/// Somebody somewhere on the site.
type One = (V3, Who, Pose);

/// Which pose it is, `t` seconds after the first: there's another every three frames.
fn pose(t: f32) -> i32 {
    (t * 10.0 + 1e-3).floor() as i32
}

/// How far a hat's off somebody's head, `since` whatever they're standing on was knocked.
fn hop(since: f32) -> f32 {
    match pose(since) {
        0 => 0.30,
        1 => 0.12,
        _ => 0.0,
    }
}

impl TwoAcross {
    /// Somebody, at a place on the site, in a pose.
    fn put(&mut self, s: &mut Stage, site: Site, (at, who, pose): One, shade: bool) {
        let key = (site.step * 100.0) as u32;
        let thing = match self.crew.iter().find(|(w, p, k, _)| *w == who && *p == pose && *k == key) {
            Some((.., t)) => t.clone(),
            None => {
                if self.crew.len() >= KEPT {
                    self.crew.remove(0);
                }
                let t = Rc::new(somebody(who, &pose, site.step));
                self.crew.push((who, pose, key, t.clone()));
                t
            }
        };
        let p = site.at(at);
        if shade {
            thing.shaded(s, p);
        } else {
            thing.shown(s, p);
        }
    }

    /// All of them, whoever's furthest off first.
    fn put_all(&mut self, s: &mut Stage, site: Site, mut all: Vec<One>) {
        all.sort_by(|a, b| dot(a.0, SEEN).total_cmp(&dot(b.0, SEEN)));
        for one in &all {
            self.put(s, site, *one, true);
        }
        for one in &all {
            self.put(s, site, *one, false);
        }
    }

    /// The street this ident's in, and when what it's about happens: near `hit`.
    fn town(&mut self, n: usize, t: f32, hit: f32, small: bool, air: &Air) -> Town {
        match self.town.take_if(|w| w.key == (n, air.seed)) {
            Some(w) => w,
            None => {
                let beat = air.beat.clamp(0.2, 2.0);
                let next = t + (1.0 - air.cue.far) * beat;
                let near = next + ((hit - next) / beat).round() * beat;
                self.hit = if (near - hit).abs() <= 0.26 { near } else { hit };
                self.kept.0 = None;
                Town::new(n, site_of(n, small), air)
            }
        }
    }

    /// Lunch: the crew has it sitting on the 1. At one o'clock everybody's up, and so's the 1, with one of them still on it.
    fn lunch(&mut self, s: &mut Stage, t: f32, air: &Air) {
        let w = self.town(0, t, 0.10, s.small(), air);
        // Carried in, and carried off again: how far off it is, along the street, and whether it's in the air.
        let off = if t < LUNCH.down { FAR * (LUNCH.down - t) / (LUNCH.down - LUNCH.comes) } else if t > LUNCH.goes { FAR * (t - LUNCH.goes) / (LUNCH.gone - LUNCH.goes) } else { 0.0 };
        let up = !(LUNCH.down..=LUNCH.goes).contains(&t);
        let site = w.site.moved([0.0, -off, if up { 1.6 + 0.12 * (pose(t * 1.5) & 1) as f32 } else { 0.0 }]);
        let by = (site.x - w.site.x, site.y - w.site.y);
        if up {
            self.carried(s, site, &w.day, t);
        }
        // When the clock changes; when they begin to push; and when it's up, ten pushes later.
        let hit = self.hit;
        let (push, stood) = (hit + 0.2, hit + 0.2 + 10.0 / 15.0);
        let turn = (9.0 - ((t - push) * 15.0).floor()).clamp(-1.0, 9.0) + 1.0;
        let turn = std::f32::consts::FRAC_PI_2 * turn / 10.0;
        self.still(s, (!up).then_some(0), |s| {
            w.ground(s, site, ENDS, up);
            w.stands(s, by, true, |_, _| true);
            pit(s, site, &w.day, PIT, DEEP);
            for l in &w.letters[..2] {
                l.shaded(s, by);
            }
            clock(s, site, &w.day);
        });
        if t < 9.0 {
            let said = if t < hit { "12:59" } else { "1:00" };
            let set = word(&PAINTED, said, 0.06);
            s.fill(&set.path(), &site.wall([CLOCK[0], CLOCK[1] - 2.9 + set.wide * 0.9, CLOCK[2] + 0.55], 1.8), HAT);
        }
        let lies = Slab::tipped([0.0; 3], CAP, THICK, turn).made(&look::logo().letters[2], &site, NAME);
        let knocked = if t >= stood { t - stood } else { t - LUNCH.down };
        let (mut before, mut after): (Vec<One>, Vec<One>) = (Vec::new(), Vec::new());
        let mut thrown: Vec<V3> = Vec::new();
        let beat = pose(t);
        let bites = |i: i32| if (beat + i * 4).rem_euclid(9) < 2 { 0.80 } else { 0.42 };
        after.push(([2.6, -6.9, 0.0], idle(), Pose { way: RIGHT, hands: [[0.34, 0.10, 0.74], [0.38, 0.20, 0.46]], holds: Holds::Shovel, hat: hop(knocked), ..STANDS }));
        let last = one(3);
        if t < push {
            for i in 0..6 {
                let at = [0.9 + i as f32 * 1.46, -1.92 * CAP - 0.45, THICK];
                let who = if i == 5 { last } else { one(i as u32 * 7 + 1) };
                let eats = Pose { way: LEFT, look: [0, 0, -1, 1, 0, 0][i as usize], legs: Legs::Sit, hands: [[0.42, -0.14, bites(i)], [0.42, 0.14, bites(i)]], holds: Holds::Lunch, hat: hop(knocked), ..STANDS };
                if t < hit || i == 5 {
                    after.push((at, who, eats));
                    continue;
                }
                // Off their seats in one, and what they were eating's still in the air.
                let first = pose(t - hit) == 0;
                let hands = if first { [[0.0, -0.62, 1.45], [0.0, 0.62, 1.45]] } else { STANDS.hands };
                after.push((plus(at, [0.0, -0.9, if first { 0.55 } else { 0.0 }]), who, Pose { way: LEFT, hands, hat: if first { 0.55 } else { 0.0 }, ..STANDS }));
                thrown.push(plus(at, [0.5, 0.3, if first { 4.5 } else { 3.3 }]));
            }
        } else {
            let far = if turn > 1.45 { 9.6 } else { (2.3 * turn.tan()).clamp(0.72, 9.6) };
            let n = pose(t - push);
            for i in 0..5 {
                let (row, across) = if i < 3 { (0.0, i as f32 * 1.5) } else { (1.35, 0.75 + (i - 3) as f32 * 1.5) };
                let at = [far + row, -15.9 - across, 0.0];
                let walks = if t < stood { Legs::Step(((n + i) & 3) as u8) } else { Legs::Stand };
                let hands = if t > stood + 0.5 { STANDS.hands } else if row > 0.0 { [[0.62, -0.30, 0.95], [0.62, 0.30, 0.95]] } else { [[0.45, -0.38, 1.25], [0.45, 0.38, 1.25]] };
                let way = if t > stood + 0.5 { [LEFT, RIGHT, LEFT, RIGHT, RIGHT][i as usize] } else { AWAY_LEFT };
                let who = (at, one(i as u32 * 7 + 1), Pose { way, legs: walks, hands, bend: if t < stood { 0.12 } else { 0.0 }, hat: hop(t - stood), ..STANDS });
                if turn > 0.9 { before.push(who) } else { after.push(who) }
            }
        }
        lies.shaded(s, (0.0, 0.0));
        let full = if t < stood { 0.0 } else { air.cue.loud };
        tank(s, &w.letters[0], w.site, by, &w.day, full);
        w.letters[1].shown(s, by);
        self.put_all(s, site, before);
        lies.shown_once(s);
        if t >= push {
            let slab = Slab::tipped([0.0; 3], CAP, THICK, turn);
            let (at, way) = if turn > 0.9 { (slab.place((1.96, 0.09), 1.0), LEFT) } else { (slab.place((2.08, 0.0), 0.12), RIGHT) };
            let h = bites(5);
            after.push((at, last, Pose { way, legs: Legs::Sit, hands: [[0.42, -0.14, h], [0.42, 0.14, h]], holds: Holds::Lunch, hat: hop(t - stood), ..STANDS }));
        }
        self.put_all(s, site, after);
        for at in thrown {
            let mut b = Build::on(site);
            lunch(&mut b, at, 1.4);
            b.done().shown_once(s);
        }
        dust(s, site, &w.day, [1.2, -15.2, 0.0], t - stood, 1.0);
        dust(s, site, &w.day, [0.8, -20.6, 0.0], t - stood, 0.8);
        self.town = Some(w);
    }

    /// The crew under a street that's being carried, and the edge of it, where its (0, 0, 0) has got to in the picture.
    fn carried(&mut self, s: &mut Stage, site: Site, day: &Day, t: f32) {
        let edge = ENDS[3];
        let dark = [[ENDS[0], edge], [ENDS[1], edge], [ENDS[1], edge + 1.4], [ENDS[0], edge + 1.4]].iter().map(|[x, y]| site.at([*x, *y, -THICKNESS - 1.5])).collect();
        s.fill(&Path::of(dark), &Map::ID, faint(INK, 0.35));
        if self.legs.is_empty() {
            self.legs = (0..4).map(|n| legs(n, site.step * 1.5)).collect();
        }
        for i in 0..36 {
            let p = site.at([ENDS[0] + 14.0 + i as f32 * 2.1, edge - 0.6, -THICKNESS - 1.7]);
            if (-30.0..670.0).contains(&p.0) && (-30.0..520.0).contains(&p.1) {
                self.legs[(pose(t * 1.5) + i * 3).rem_euclid(4) as usize].shown(s, p);
            }
        }
        cut_left(s, site, day, edge, ENDS[0], ENDS[1]);
    }

    /// What doesn't move of a street, drawn by `of`: once, and kept, for as long as `at` says it's where it was. None while it goes by.
    fn still(&mut self, s: &mut Stage, at: Option<u32>, of: impl FnOnce(&mut Stage)) {
        if at.is_some() && self.kept.0 == at && self.kept.1.len() == s.pixels().len() {
            s.pixels_mut().copy_from_slice(&self.kept.1);
            return;
        }
        of(s);
        if at.is_some() {
            self.kept.1.clear();
            self.kept.1.extend_from_slice(s.pixels());
            self.kept.0 = at;
        }
    }

    /// Left a Bit: a street in three, and the middle of it's not where it should be.
    fn shoved(&mut self, s: &mut Stage, t: f32, air: &Air) {
        let w = self.town(1, t, 0.45, s.small(), air);
        let back = self.hit;
        // They drive in, at one speed, and the middle one's a good way out. It goes too far; and then it comes back.
        const MET: f32 = -0.92;
        const SPEED: f32 = 112.0;
        const GOES: f32 = 1.66;
        const SHOVE: f32 = 34.0;
        const OUT: f32 = 3.0;
        const OVER: f32 = -2.6;
        let order = back - 0.82;
        let comes = |arrives: f32| ((arrives - t) * SPEED).max(0.0);
        let leaves = |from: f32| ((t - from) * SPEED).max(0.0);
        let middle = (OUT - ((t - order) * SHOVE).max(0.0)).max(OVER) + ((t - back) * SHOVE).clamp(0.0, -OVER);
        let off = [leaves(GOES + 0.04) - comes(MET - 0.10), middle + comes(MET) - leaves(GOES), leaves(GOES + 0.12) - comes(MET - 0.05)];
        let site = off.map(|x| w.site.moved([x, 0.0, 0.0]));
        let rests = (MET..=GOES).contains(&t) && (middle == OUT || middle == OVER || middle == 0.0);
        let logo = look::logo();
        let ranges = [[ENDS[2], CUTS[0]], CUTS, [CUTS[1], ENDS[3]]];
        if self.pieces.is_empty() {
            let cut = |path: &Path, a: f32, b: f32| Path { runs: path.runs.iter().map(|r| within(r, &[(a, -1.0), (b, -1.0), (b, 3.0), (a, 3.0)])).filter(|r| r.len() > 2).collect() };
            let at = CUTS.map(|y| -y / CAP);
            let stands = |path: &Path| Slab::standing([0.0; 3], CAP, THICK).made(path, &w.site, NAME);
            let [p, h, one] = &logo.letters;
            self.pieces = vec![(0, stands(&cut(h, at[0], 9.0))), (0, stands(one)), (1, stands(&cut(p, at[1], 9.0))), (1, stands(&cut(h, -9.0, at[0]))), (2, stands(&cut(p, -9.0, at[1])))];
            let set = word(&PAINTED, crate::lang::ph1::MOTTO.t(), 0.05);
            let (at, cap) = painted(set.wide, w.site, s.small());
            let path = set.path();
            // Where the cuts are in the words, in capitals along them.
            self.motto = ranges.iter().map(|[a, b]| (cut(&path, (at[1] - b) / cap, (at[1] - a) / cap), at, cap)).collect();
        }
        let (pieces, motto) = (std::mem::take(&mut self.pieces), std::mem::take(&mut self.motto));
        let full = if t < back - OVER / SHOVE { 0.0 } else { air.cue.loud };
        // A pose after the ground goes from under them they lean, and a pose after it stops they lean the other way.
        let (gone, stopped) = (order + (OUT - OVER) / SHOVE, back - OVER / SHOVE);
        let sway = |late: f32| -> f32 {
            let t = t - late;
            let since = |from: f32| if t >= from { pose(t - from) } else { -1 };
            let (a, b, c, d, e) = (since(MET), since(order), since(gone), since(back), since(stopped));
            match (a, b, c, d, e) {
                (.., 0) => 0.42,
                (.., 1) => 0.22,
                (.., 2) => -0.12,
                (.., e) if e > 2 => 0.0,
                (.., 0.., _) => -0.42,
                (_, _, 0, ..) => -0.5,
                (_, _, 1, ..) => -0.3,
                (_, _, 2, ..) => 0.14,
                (_, _, 3.., ..) => 0.0,
                (_, 0.., ..) => 0.45,
                (0, ..) => -0.42,
                (1, ..) => 0.2,
                _ => 0.0,
            }
        };
        let mut on: Vec<One> = Vec::new();
        for i in 0..4u32 {
            let holds = if i == 1 { Holds::Paper } else { Holds::Nothing };
            let hands = if i == 1 { [[0.55, -0.26, 0.80], [0.55, 0.26, 0.80]] } else { STANDS.hands };
            on.push(([6.2 - i as f32 * 1.55, -9.7, 0.0], passer(i + w.key.1 % 7), Pose { way: RIGHT, bend: sway(0.05 + i as f32 * 0.04), hands, holds, ..STANDS }));
        }
        on.push(([2.2, -7.3, 0.0], idle(), LEANS));
        // His flags: one's for that way, and the other's for this.
        let hands = if t < order - 0.1 {
            [[0.2, -0.55, 0.45], [0.2, 0.55, 0.45]]
        } else if t < gone + 0.1 {
            [[0.1, -0.55, 0.45], [0.0, 0.85, 1.15]]
        } else if t < back - 0.1 {
            [[0.5, -0.12, 0.70], [0.5, 0.12, 0.70]]
        } else if t < stopped + 0.1 {
            [[0.0, -0.85, 1.15], [0.1, 0.55, 0.45]]
        } else {
            [[0.0, -0.50, 1.60], [0.0, 0.50, 1.60]]
        };
        let down = t >= gone + 0.1 && t < back - 0.1;
        // Clear of what the road says.
        let stands = if s.small() { [15.1, -12.4, 0.0] } else { [16.6, -14.4, 0.0] };
        let flags: One = (stands, one(1), Pose { way: LEFT, look: 0, hands, holds: Holds::Flags, bend: if down { 0.22 } else { 0.0 }, ..STANDS });
        // Once it's where it belongs, the name's in one piece again.
        // One of the three, without whoever's on it: its ground and what that's cut to, what's painted on it, and what stands on it.
        let whole = rests && middle == 0.0;
        let part = |s: &mut Stage, i: usize| {
            let (site, [a, b]) = (site[i], ranges[i]);
            let by = (site.x - w.site.x, site.y - w.site.y);
            w.ground(s, site, [ENDS[0], ENDS[1], a, b], !rests);
            if b < ENDS[3] {
                cut_left(s, site, &w.day, b, ENDS[0], ENDS[1]);
            }
            if off[i] < -2.0 {
                cut_right(s, site, &w.day, ENDS[1], a, b);
            }
            let (path, at, cap) = &motto[i];
            s.fill(path, &site.plane(*at, [0.0, -cap, 0.0], [*cap, 0.0, 0.0]), w.day.on(HAT));
            w.stands(s, by, true, |_, y| (a..b).contains(&y));
            if i == 2 {
                pit(s, site, &w.day, PIT, DEEP);
            }
            for (_, l) in pieces.iter().filter(|p| p.0 == i) {
                l.shaded(s, by);
            }
            if !whole {
                for (_, l) in pieces.iter().filter(|p| p.0 == i && i < 2) {
                    l.shown(s, by);
                }
            }
            if i == 1 {
                bus_stop(s, site, &w.day);
            }
        };
        if rests {
            self.still(s, Some((middle * 8.0) as i32 as u32), |s| (0..3).for_each(|i| part(s, i)));
            self.put_all(s, site[0], vec![flags]);
            if !whole {
                self.put_all(s, site[1], std::mem::take(&mut on));
            }
        } else {
            part(s, 0);
            self.put_all(s, site[0], vec![flags]);
            part(s, 1);
            self.put_all(s, site[1], std::mem::take(&mut on));
            part(s, 2);
        }
        if whole {
            w.letters[2].shown(s, (0.0, 0.0));
            w.letters[1].shown(s, (0.0, 0.0));
            tank(s, &w.letters[0], w.site, (0.0, 0.0), &w.day, full);
            self.put_all(s, site[1], on);
        } else if let Some((_, p)) = pieces.last() {
            tank(s, p, w.site, (site[2].x - w.site.x, site[2].y - w.site.y), &w.day, full);
        }
        (self.pieces, self.motto) = (pieces, motto);
        for (when, at) in [(MET, 12.0), (gone, 11.0), (stopped, 11.0)] {
            dust(s, site[1], &w.day, [at, CUTS[1], 0.0], t - when, 0.9);
            dust(s, site[1], &w.day, [at + 1.0, CUTS[0] - 0.4, 0.0], t - when, 0.9);
        }
        self.town = Some(w);
    }

    /// Wide Load: the H comes down between two houses, and there isn't room for it, until its pipe comes out like a cork.
    fn wide(&mut self, s: &mut Stage, t: f32, air: &Air) {
        let w = self.town(2, t, 0.20, s.small(), air);
        const COMES: f32 = -1.58;
        const GOES: f32 = 1.74;
        /// How fast the ground comes up, and goes down again, across the street; and how fast the H comes.
        const RISES: f32 = 122.0;
        const ROLLS: f32 = 30.0;
        // On a set the street's further down the picture, for more of the H to be seen up behind it.
        let down = if s.small() { 18.0 } else { 0.0 };
        let site = Site { y: w.site.y + down, ..w.site };
        let by = (0.0, down);
        let pop = self.hit;
        let stuck = pop - 0.62;
        // When it's through, and has room again; and when the pipe's back in it.
        let (through, done) = (pop + 0.1 - NARROW / ROLLS, pop + 0.84);
        let front = if t < 0.0 { -44.0 + (t - COMES) * RISES } else { 30.0 - (t - GOES).max(0.0) * RISES };
        let up = front >= ENDS[1];
        let x = if t < pop + 0.1 { NARROW - ((stuck - t) * ROLLS).max(0.0) } else { (NARROW + (t - pop - 0.1) * ROLLS).min(0.0) };
        let hit = pose(t - stuck);
        let bump = match hit { 0 => 5.0, 1 => 2.0, _ => 0.0 };
        let hat = if t >= done { hop(t - done) } else { hop(t - stuck) };
        // Whatever stands at `x`, `tall`, comes up out of the ground as the edge of that goes by: how much of it's still under, and whether it's come.
        let sunk = |x: f32, tall: f32| ((1.0 - (front - x) / 10.0).clamp(0.0, 1.0) * tall * 20.0, front > x);
        let ground = |s: &mut Stage, a: f32, b: f32| {
            if a < b.min(front) {
                w.ground(s, site, [a, b.min(front), ENDS[2], ENDS[3]], !up);
            }
        };
        let row = |s: &mut Stage, from: f32, to: f32, tall: f32| {
            let (low, there) = sunk(to, tall);
            if there {
                w.stands(s, (0.0, down + low), low < 1.0, |x, _| x > from && x <= to);
            }
        };
        const WALL: f32 = NARROW + 4.4;
        if up {
            self.still(s, Some(0), |s| {
                ground(s, ENDS[0], ENDS[1]);
                w.stands(s, by, true, |x, _| x != WALL);
                w.letters.iter().for_each(|l| l.shaded(s, by));
                pit(s, site, &w.day, PIT, DEEP);
            });
        } else {
            // The next two rows, on their way up: a step each.
            for i in 0..3 {
                let (a, low) = (front + i as f32 * 3.0, site.moved([0.0, 0.0, -THICKNESS * i as f32]));
                if i > 0 {
                    let c = if a > PAVED[0] && a < FAR_SIDE[1] { w.day.paved } else { w.day.ground };
                    flat(s, &[[a - 3.0, ENDS[2]], [a, ENDS[2]], [a, ENDS[3]], [a - 3.0, ENDS[3]]].map(|[x, y]| low.at([x, y, 0.0])), (0.0, 0.0), c);
                }
                cut_right(s, low, &w.day, a, ENDS[2], ENDS[3]);
            }
            ground(s, ENDS[0], -15.0);
            row(s, -99.0, -15.0, 9.0);
            ground(s, -15.0, -7.6);
            row(s, -15.0, -7.6, 7.0);
            ground(s, -7.6, WALL);
        }
        // What the H is by now: whole, or two halves as far together as the houses have them.
        let whole = t < pop || t >= done;
        let lift = if t < done { 0.6 } else { 0.0 };
        let near = if t < pop + 0.1 { 0.5 } else if t < through { 0.86 } else if t < through + 0.1 { 0.4 } else { 0.0 };
        let load = |s: &mut Stage| {
            if whole && lift == 0.0 {
                return w.letters[1].shown(s, by);
            }
            let mut b = Build::on(site);
            for u in [0.92f32, 1.01, 1.10, 1.41, 1.50, 1.59] {
                b.disc([x - 0.15, -u * CAP + if whole { 0.0 } else if u > 1.25 { near } else { -near }, 0.36], 0.36, 0.5, 0, tint([0x4a, 0x4e, 0x60]), Some((0.4, HAT)));
            }
            b.done().shown_once(s);
            let made = |d: &Path, off: f32| Slab::standing([x, off, lift], CAP, THICK).made(d, &site, NAME);
            if whole {
                return made(&look::logo().letters[1], 0.0).shown_once(s);
            }
            for (u, off) in [(1.35, near), (0.86, -near)] {
                made(&Path::rect(u, 0.0, 0.30, 1.0), off).shown_once(s);
            }
        };
        // The two houses, and whatever's behind them, between them, or in front of them.
        let (low, there) = sunk(WALL, 5.0);
        let two: Vec<&Home> = w.homes.iter().filter(|h| h.x == WALL && there).collect();
        let at = (0.0, down + low);
        if low < 1.0 {
            two.iter().for_each(|h| h.thing.shaded(s, at));
        }
        let passes = (NARROW + 0.1..WALL + THICK).contains(&x);
        if x <= NARROW + 0.1 && up {
            load(s);
        }
        for (i, h) in two.iter().enumerate() {
            h.thing.shown(s, (0.0, at.1 - bump));
            if i == 0 && passes {
                load(s);
            }
        }
        let letters = sunk(0.0, CAP);
        if !up {
            ground(s, WALL, 0.0);
            if letters.1 && letters.0 > 0.0 {
                // There's no H yet, as it comes up.
                w.letters.iter().enumerate().rev().filter(|(i, _)| *i != 1 || t > 0.0).for_each(|(_, l)| l.shown(s, (0.0, down + letters.0)));
            }
            ground(s, 0.0, ENDS[1]);
            row(s, 0.0, ENDS[1], 4.0);
            if front > PIT[2] {
                pit(s, site, &w.day, PIT, DEEP);
            }
        }
        if letters.0 <= 0.0 {
            w.letters[2].shown(s, by);
            if x > WALL + THICK - 0.1 {
                load(s);
            }
            tank(s, &w.letters[0], w.site, by, &w.day, if t < done { 0.0 } else { air.cue.loud });
        }
        if front < 8.0 {
            self.town = Some(w);
            return;
        }
        // The pipe goes up, and two of them have it, and take it back.
        let flown = ((t - pop) * 15.0).floor() / 15.0 / 0.46;
        let walked = ((t - pop - 0.52) * 10.0).floor().max(0.0) / 10.0 / 0.32;
        let (px, pz) = if flown < 1.0 { (lerp(NARROW, 4.6, flown), lerp(3.9, 2.95, flown) + 22.0 * flown * (1.0 - flown)) } else { (lerp(4.6, 0.6, walked.min(1.0)), lerp(2.95, 3.33, walked.min(1.0))) };
        let mut crew: Vec<One> = vec![([2.6, -6.9, 0.0], idle(), Pose { hat, ..LEANS })];
        let has = t >= pop && t < done;
        let look = pose(t - stuck - 0.2);
        let bears = lerp(3.6, 1.4, ((t - pop - 0.52) / 0.32).clamp(0.0, 1.0));
        for (i, y) in [(0, -10.1f32), (1, -12.6)] {
            let (way, hands) = match t {
                t if t < stuck + 0.2 => (AWAY_LEFT, STANDS.hands),
                // They look at each other. One of them looks at us.
                t if t < pop => (if i == 0 { if look < 2 { AWAY_RIGHT } else { RIGHT } } else { LEFT }, STANDS.hands),
                t if t < done + 0.25 => (AWAY_LEFT, [[0.05, -0.48, 1.62], [0.05, 0.48, 1.62]]),
                _ => (if i == 0 { RIGHT } else { LEFT }, STANDS.hands),
            };
            let steps = if t > pop + 0.52 && t < done { Legs::Step((pose(t) & 3) as u8) } else { Legs::Stand };
            let bend = if (pop + 0.46..pop + 0.62).contains(&t) { -0.22 } else { 0.0 };
            crew.push(([if t < pop { 3.6 } else { bears }, y, 0.0], one(i * 7 + 2), Pose { way, legs: steps, hands, bend, hat, ..STANDS }));
        }
        let pipe = |s: &mut Stage| {
            let mut b = Build::on(site);
            b.block([px - 2.0, -12.15, pz], [px, -10.44, pz + 2.52], NAME);
            b.done().shown_once(s);
        };
        self.put_all(s, site, crew);
        if has {
            pipe(s);
        }
        dust(s, site, &w.day, [WALL + 0.8, -11.3, 0.0], t - stuck, 1.0);
        dust(s, site, &w.day, [1.6, -8.4, 0.0], t - done, 0.9);
        dust(s, site, &w.day, [1.6, -14.4, 0.0], t - done, 0.9);
        self.town = Some(w);
    }

    /// Stand Clear: the p comes down on its face, and the one who does nothing is standing where its eye is.
    fn falls(&mut self, s: &mut Stage, t: f32, air: &Air) {
        const COMES: f32 = -1.58;
        const GOES: f32 = 1.74;
        let fresh = self.town.as_ref().is_none_or(|w| w.key != (3, air.seed));
        let w = self.town(3, t, 0.22, s.small(), air);
        if t < COMES + 0.12 && (fresh || w.readied(s)) {
            // Built in one picture, and the houses drawn a few at a time in the next ones: there's nothing of it to be seen yet.
            self.town = Some(w);
            return;
        }
        let site = w.site;
        let (from, fell) = (self.hit, self.hit + 9.0 / 30.0);
        let whole = (FALLS[0]..FALLS[1]).contains(&t);
        // What's under it, or will be, until it's all covered; and what's to be seen through where the slabs have been taken up.
        self.under.clear();
        if !whole {
            self.under.extend_from_slice(s.pixels());
        }
        let bump = if pose(t - fell) == 0 { 3.0 } else { 0.0 };
        self.still(s, Some(bump as u32), |s| {
            w.ground(s, site, ENDS, false);
            w.stands(s, (0.0, -bump), true, |_, _| true);
            pit(s, site, &w.day, PIT, DEEP);
            w.letters[1..].iter().for_each(|l| l.shaded(s, (0.0, 0.0)));
            w.letters[2].shown(s, (0.0, 0.0));
            w.letters[1].shown(s, (0.0, 0.0));
        });
        // It leans, and thinks about it, and then there's no stopping it.
        const TURNS: [f32; 10] = [5.0, 7.0, 10.0, 14.0, 20.0, 29.0, 41.0, 57.0, 76.0, 90.0];
        let turn = if t < from - 0.30 { 0.0 } else if t < from { 3.0 } else { TURNS[(((t - from) * 30.0) as usize).min(9)] }.to_radians();
        let lies = Slab::tipped([0.0; 3], CAP, THICK, turn);
        let p = lies.made(&look::logo().letters[0], &site, NAME);
        p.shaded(s, (0.0, 0.0));
        // The others get a fright: off the ground when it lands, and their hands on their heads for the rest of it.
        let landed = pose(t - fell);
        let jump = match landed { 0 => 0.5, 1 => 0.2, _ => 0.0 };
        let sees = t >= from - 0.1;
        let mut near: Vec<One> = Vec::new();
        for (i, (x, y, way)) in [(4.6, -9.0, AWAY_LEFT), (2.2, -11.6, LEFT), (5.4, -13.2, LEFT), (15.4, -5.2, AWAY_LEFT)].into_iter().enumerate() {
            let hands = if sees { [[0.02, -0.50, 1.52], [0.02, 0.50, 1.52]] } else { STANDS.hands };
            let works = i == 1 && !sees;
            let swing = if air.cue.kick > 0.5 { [0.62, 0.0, 0.45] } else { [0.34, 0.0, 1.50] };
            let pose = Pose {
                way: if sees && i != 1 { LEFT } else { way },
                hands: if works { [plus(swing, [0.0, -0.14, 0.0]), plus(swing, [0.0, 0.14, 0.0])] } else { hands },
                holds: if works { Holds::Hammer } else { Holds::Nothing },
                hat: jump * 1.2,
                bend: if sees && landed > 3 { 0.10 } else { 0.0 },
                ..STANDS
            };
            near.push(([x, y, jump], one(i as u32 * 7 + 4), pose));
        }
        // He looks one way, and he looks the other.
        let look = match landed { 4..=6 => -1, 7..=9 => 1, _ => 0 };
        let him: One = ([UNDER.0, UNDER.1, 0.0], idle(), Pose { look, hat: jump * 1.2, ..LEANS });
        // A bird, and that's all it takes.
        let bird = |s: &mut Stage| {
            let lands = from - 0.42;
            let left = ((lands - t) * 10.0).ceil().max(0.0);
            let top = lies.place((0.36, 0.24), 0.4);
            let flies = left > 0.0 || t >= from;
            let at = if t < from { plus(top, [left * 0.4, -left * 1.6, left * 0.8]) } else { [-0.8, -3.2, 7.5 + 0.25 * (pose(t) & 1) as f32] };
            if left < 9.0 {
                bird(site, at, flies.then_some(pose(t) & 1 == 0)).shown_once(s);
            }
        };
        if turn < 1.0 {
            p.shown_once(s);
            bird(s);
            near.push(him);
            self.put_all(s, site, near);
            if turn > 0.5 {
                // It's over him by now, and he's in its shade.
                p.shown_once(s);
            }
        } else {
            p.shown_once(s);
            bird(s);
            self.put(s, site, him, false);
            // The near half of it goes in front of him again.
            let half: Path = Path { runs: look::logo().letters[0].runs.iter().map(|r| within(r, &[(-1.0, -1.0), (2.06, -1.0), (-1.0, 2.06)])).filter(|r| r.len() > 2).collect() };
            let mut front = lies.made(&half, &site, NAME);
            front.edge.clear();
            front.shown_once(s);
            self.put_all(s, site, near);
        }
        for at in [[7.4, -1.6, 0.0], [7.6, -5.8, 0.0], [3.0, -8.6, 0.0]] {
            dust(s, site, &w.day, at, t - fell, 1.35);
        }
        if !whole {
            // Slab by slab: they go from one side to the other as it comes, and it goes from the outside in, and he's the last.
            let made = std::mem::take(&mut self.under);
            let (x, y) = site.at([UNDER.0, UNDER.1, 1.5]);
            let site = Site { x: x.round(), y: y.round(), ..site };
            let side = if air.chance(341) < 0.5 { 1.0 } else { -1.0 };
            let by = |i: i32, j: i32| chance((i * 41 + j) as u32, 9);
            if t < 0.0 {
                let gone = (t - COMES) / (FALLS[0] - COMES - 0.02) * 21.0 - 10.0;
                slabs(s, &made, site, &w.day, false, |i, j| (i - j) as f32 * 0.62 * side + (i + j) as f32 * 0.3 + by(i, j) * 2.0 > gone);
            } else {
                let left = 8.0 - (t - GOES) / 0.50 * 8.0;
                slabs(s, &made, site, &w.day, true, |i, j| (i.abs().max(j.abs()) as f32 + by(i, j) * 0.9 > left) && !(i == 0 && j == 0 && t < 2.32));
            }
            self.under = made;
        }
        self.town = Some(w);
    }
}

/// From when till when there's nothing but the site, in the one whose p falls; and where its eye comes down.
const FALLS: [f32; 2] = [-0.90, 1.74];
const UNDER: P = (2.9, -4.1);

/// A bird that's sitting, or flying with its wings up or down.
fn bird(site: Site, at: V3, wings: Option<bool>) -> Thing {
    let mut b = Build::on(site);
    let c = tint([0x7c, 0x86, 0xa6]);
    b.block(plus(at, [-0.22, -0.40, 0.12]), plus(at, [0.22, 0.36, 0.52]), c);
    b.block(plus(at, [-0.16, 0.28, 0.42]), plus(at, [0.16, 0.62, 0.78]), tint([0x4f, 0x8a, 0x86]));
    b.block(plus(at, [-0.06, 0.62, 0.54]), plus(at, [0.06, 0.80, 0.64]), tint(HAT));
    if let Some(up) = wings {
        let z = if up { 0.75 } else { 0.30 };
        b.block(plus(at, [0.22, -0.26, z]), plus(at, [0.95, 0.22, z + 0.12]), c);
        b.block(plus(at, [-0.95, -0.26, z]), plus(at, [-0.22, 0.22, z + 0.12]), c);
    }
    b.done()
}

/// What's on `s` in slabs of four by four, and `other` wherever `gone` says one's another's: which is lower than the rest, or higher, by what's cut
/// through between them.
fn slabs(s: &mut Stage, other: &[u8], site: Site, day: &Day, higher: bool, gone: impl Fn(i32, i32) -> bool) {
    const SIZE: f32 = 4.0;
    const TALL: f32 = 1.3;
    let (w, h, k) = (s.w as i32, s.h as i32, s.k);
    if other.len() != s.pixels().len() {
        return;
    }
    let from = other.as_chunks::<4>().0;
    let seen = |i: i32, j: i32| {
        let (x, y) = site.at([i as f32 * SIZE, j as f32 * SIZE, 0.0]);
        (-70.0..710.0).contains(&x) && (-70.0..550.0).contains(&y)
    };
    let all: Vec<(i32, i32)> = (-16..=16).flat_map(|n| (-16..=16).map(move |i| (i, n - i))).chain((-16..=16).flat_map(|n: i32| (-16..=16).map(move |i| (i, n * 2 + 1 - i)))).filter(|(i, j)| seen(*i, *j)).collect();
    let mut done: Vec<(i32, i32)> = all;
    done.sort_unstable_by_key(|(i, j)| (i + j, *i));
    done.dedup();
    let half = SIZE * site.step * k;
    let px = s.pixels_mut().as_chunks_mut::<4>().0;
    for (i, j) in done.iter().filter(|(i, j)| gone(*i, *j)) {
        let (x, y) = site.at([*i as f32 * SIZE, *j as f32 * SIZE, 0.0]);
        let (x, y) = (x * k, y * k);
        for row in ((y - half / 2.0).floor().max(0.0) as i32)..((y + half / 2.0).ceil() as i32).clamp(0, h) {
            let wide = half - (row as f32 + 0.5 - y).abs() * 2.0 + 1.0;
            let (a, b) = (((x - wide).round() as i32).clamp(0, w), ((x + wide).round() as i32).clamp(0, w));
            if a < b {
                let at = (row * w) as usize;
                px[at + a as usize..at + b as usize].copy_from_slice(&from[at + a as usize..at + b as usize]);
            }
        }
    }
    // The cut sides: of what's left, towards us, if that's higher; or of what's gone from in front of it.
    for (i, j) in done {
        let is = gone(i, j);
        if is == higher {
            continue;
        }
        let (x, y) = (i as f32 * SIZE, j as f32 * SIZE);
        let r = SIZE / 2.0;
        let to = if higher { r } else { -r };
        let other = |di: i32, dj: i32| gone(i + if higher { di } else { -di }, j + if higher { dj } else { -dj }) != is;
        let mut b = Build::on(site);
        b.ink = 0.0;
        for (c, top, low) in layers(TALL) {
            if other(0, 1) {
                b.left(day.on(mix(c, [40, 20, 70], 0.24)), [x - r, y + to, low], SIZE, top - low);
            }
            if other(1, 0) {
                b.right(day.on(c), [x + to, y + r, low], SIZE, top - low);
            }
        }
        b.done().shown_once(s);
    }
}

/// Leaning on a shovel.
const LEANS: Pose = Pose { way: RIGHT, look: 0, legs: Legs::Stand, bend: 0.0, hands: [[0.34, 0.10, 0.74], [0.38, 0.20, 0.46]], holds: Holds::Shovel, hat: 0.0 };

/// The way through for the H: from where to where along the street, and where across it the houses either side begin.
const GAP: [f32; 2] = [-14.15, -8.45];
const NARROW: f32 = -9.0;

/// Where the street comes apart, along it: through the H's pipe, and through the p's bowl.
const CUTS: [f32; 2] = [-1.255 * CAP, -0.66 * CAP];

/// Where what's painted down the middle of the road begins, and how tall it is, when it's so many capitals long. The road goes off both sides of the
/// picture, but on a screen what it says is as big as it can be with all of it in title safe.
fn painted(wide: f32, site: Site, small: bool) -> (V3, f32) {
    if small {
        return ([ROADS[0] + 1.4, -1.4, 0.0], (18.4 / wide.max(1.0)).min(3.4));
    }
    let middle = ROADS[0] + 3.1;
    // Title safe's foot and its right side, in steps down the picture from the p's foot, and across it.
    let safe = safe::title(640, 480);
    let (low, far) = (((safe.y + safe.h) as f32 - site.y) / site.step * 2.0, ((safe.x + safe.w) as f32 - site.x) / site.step);
    let cap = ((low + far - 2.0 * middle) / (wide + 1.0)).min(3.4);
    ([middle - cap / 2.0, low - middle - cap / 2.0, 0.0], cap)
}

fn bus_stop(s: &mut Stage, site: Site, day: &Day) {
    let mut b = Build::on(site);
    b.block([7.0, -10.9, 0.0], [7.16, -10.74, 4.2], day.of([0x6a, 0x70, 0x84]));
    b.block([7.0, -11.1, 3.2], [7.16, -9.7, 4.6], day.of([0x2f, 0x6f, 0xd6]));
    b.right(day.on(HAT), [7.17, -9.95, 3.65], 0.9, 0.55);
    b.right(INK, [7.17, -10.02, 3.84], 0.56, 0.26);
    let t = b.done();
    t.shaded(s, (0.0, 0.0));
    t.shown_once(s);
}

/// When a street that's carried in and off again begins to come, is put down, is picked up, and is gone.
struct Carried {
    comes: f32,
    down: f32,
    goes: f32,
    gone: f32,
}

const LUNCH: Carried = Carried { comes: -1.58, down: -1.0, goes: 1.80, gone: 2.38 };
/// As far as it's carried, along the street, to be off the picture altogether.
const FAR: f32 = 60.0;

/// The clock: its left foot, across and along the street, and how far up its board is.
const CLOCK: V3 = [-2.4, -23.2, 2.4];

fn clock(s: &mut Stage, site: Site, day: &Day) {
    let mut b = Build::on(site);
    let [x, y, z] = CLOCK;
    let post = day.of([0x6a, 0x70, 0x84]);
    for at in [y - 0.7, y - 5.1] {
        b.block([x - 0.3, at - 0.3, 0.0], [x, at, z], post);
    }
    b.block([x - 0.4, y - 5.8, z], [x, y, z + 2.9], day.of([0x34, 0x38, 0x50]));
    b.right(INK, [x, y - 0.25, z + 0.25], 5.3, 2.4);
    let t = b.done();
    t.shaded(s, (0.0, 0.0));
    t.shown_once(s);
}

/// Whoever's under a street that's being carried, as far up as can be seen of them: one of four poses.
fn legs(n: usize, step: f32) -> Thing {
    let mut b = Build::on(Site { x: 0.0, y: 0.0, step });
    let (jeans, boots) = (tint([0x3d, 0x55, 0x8f]), tint([0x4a, 0x35, 0x30]));
    for side in [1usize, 0] {
        let [f, up] = [[0.34, 0.0], [0.0, 0.16], [-0.34, 0.0], [0.0, 0.0]][(n + side * 2) & 3];
        let x = if side == 0 { -0.36 } else { 0.06 };
        b.block([x, f * 0.5 - 0.15, up + 0.14], [x + 0.28, f * 0.5 + 0.15, 1.5], jeans);
        b.block([x - 0.01, f - 0.17, up], [x + 0.29, f + 0.26, up + 0.18], boots);
    }
    let mut out = b.done();
    out.shade = Path::default();
    out
}

// --- On a video ---------------------------------------------------------------------------------------------------------------------------------

/// The works along the foot of a video: where the pipe begins. There are so many lengths of it, each so long; and from the `CLIMBS`th they all go
/// up the street, to where the name is.
const WORKS: Site = Site { x: 0.0, y: 432.0, step: 10.0 };
const LONG: f32 = 2.29;
const LENGTHS: u32 = 20;
const CLIMBS: i32 = 17;
/// Half as wide as the trench is, and how deep that is.
const HALF: f32 = 0.9;
const TRENCH: f32 = 0.98;
/// How long a length of pipe takes to lay, in seconds, for a song nobody's told us the end of (one that's known has them all in by its end, but
/// for what nobody could lay that fast); and when that's come.
const EACH: f32 = 12.0;
const HURRIED: f32 = 0.2;
const QUICKEST: f32 = 6.0;
/// How far somebody walks in a second.
const WALKS: f32 = 5.0;

/// Where a joint of the pipe is: the odd ones are the near ones, as far as it goes along. On a set it's longer, for there being no name there to
/// climb to.
fn joint(n: i32, small: bool) -> V3 {
    // So many lengths go down the street, and the rest go up it.
    let down = (if small { n } else { n.min(CLIMBS + 1) } + 1).div_euclid(2);
    let long = if small { 2.5 } else { LONG };
    [down as f32 * long, (down - n) as f32 * long, 0.0]
}

/// Whether a length of it goes down the street.
fn goes_down(n: i32, small: bool) -> bool {
    n.rem_euclid(2) == 0 && (small || n < CLIMBS)
}

/// `d` along the pipe, `off` to the far side of it: where that is, and which way it goes from there, and back.
fn along(d: f32, off: f32) -> (V3, Way, Way) {
    let n = (d / LONG).floor() as i32;
    let far = d - n as f32 * LONG;
    let (a, near) = (joint(n, false), goes_down(n, false));
    (plus(a, if near { [far - off, -off, 0.0] } else { [-off, -far - off, 0.0] }), if near { RIGHT } else { AWAY_RIGHT }, if near { AWAY_LEFT } else { LEFT })
}

/// The trench, as far as it's dug, and the pipe, as far as it's laid: in lengths. On a set it's all twice as big.
fn trench(laid: u32, dug: f32, small: bool) -> Thing {
    let site = if small { Site { y: 440.0, ..WORKS } } else { WORKS };
    let mut b = Build::on(site);
    let (half, deep) = if small { (HALF * 2.0, TRENCH * 2.0) } else { (HALF, TRENCH) };
    let last = dug.ceil() as i32;
    let ends = |i: i32| -> (V3, V3) {
        let (a, z) = (joint(i, small), joint(i + 1, small));
        let k = (dug - i as f32).clamp(0.0, 1.0);
        (a, std::array::from_fn(|c| a[c] + (z[c] - a[c]) * k))
    };
    // Each length's hole, and then what's seen in it.
    let hole = |i: i32| -> Vec<P> {
        let (a, z) = ends(i);
        let (x0, x1, y0, y1) = (a[0].min(z[0]) - half, a[0].max(z[0]) + half, a[1].min(z[1]) - half, a[1].max(z[1]) + half);
        [[x0, y0], [x1, y0], [x1, y1], [x0, y1]].iter().map(|[x, y]| site.at([*x, *y, 0.0])).collect()
    };
    for i in -1..last {
        b.edged(hole(i));
    }
    for i in -1..last {
        b.out.face([0x62, 0x3a, 0x1e], grown(&hole(i), 0.25));
    }
    let mut wall = |i: i32, c: Rgb, a: V3, z: V3, top: f32, low: f32| {
        let run: Vec<P> = [[a[0], a[1], top], [z[0], z[1], top], [z[0], z[1], low], [a[0], a[1], low]].iter().map(|p| site.at(*p)).collect();
        let run = within(&grown(&wound(run), 0.2), &hole(i));
        if run.len() > 2 {
            b.out.face(c, run);
        }
    };
    for i in -1..last {
        let ((a, z), ends_here) = (ends(i), i + 1 == last);
        for (c, top, low) in layers(deep) {
            let dark = mix(c, [30, 14, 50], 0.45);
            if goes_down(i, small) {
                wall(i, dark, [a[0] - half, a[1] - half, 0.0], [z[0] + if ends_here { half } else { -half }, z[1] - half, 0.0], top, low);
            } else {
                wall(i, c, [a[0] - half, a[1] - half, 0.0], [z[0] - half, z[1] - half, 0.0], top, low);
                if ends_here {
                    wall(i, dark, [z[0] - half, z[1] - half, 0.0], [z[0] + half, z[1] - half, 0.0], top, low);
                }
            }
        }
    }
    b.ink = 0.0;
    let (r, low, top) = if small { (0.5, -1.1, -0.3) } else { (0.24, -0.62, -0.18) };
    for i in (-1..laid as i32).rev().filter(|i| !goes_down(*i, small)).chain((0..laid as i32).filter(|i| goes_down(*i, small))) {
        let (a, z) = (joint(i, small), joint(i + 1, small));
        b.block([a[0].min(z[0]) - r, a[1].min(z[1]) - r, low], [a[0].max(z[0]) + r, a[1].max(z[1]) + r, top], PIPE);
    }
    let r = r * 1.5;
    for i in 0..if small { 0 } else { laid as i32 + 1 } {
        let up = !goes_down(i - 1, small);
        let p = plus(joint(i, small), if up { [0.0, -0.45, 0.0] } else { [-0.45, 0.0, 0.0] });
        let way = if up { [r, 0.22, 0.0] } else { [0.22, r, 0.0] };
        b.block([p[0] - way[0], p[1] - way[1], low - 0.05], [p[0] + way[0], p[1] + way[1], top + 0.10], Tint { top: [0xb4, 0xf2, 0xf2], right: PIPE.top, left: PIPE.right });
    }
    let mut out = b.done();
    out.shade = Path::default();
    out
}

/// How the work on the videos is going, all through a song.
#[derive(Default)]
struct Works {
    /// How long they've been at it, in seconds, by the picture's clock.
    been: f32,
    last: Option<f64>,
    laid: u32,
    /// When they laid the last one.
    since: f32,
    /// Whether the song's said that it's ending: then the rest go in in a hurry.
    closing: bool,
    /// The trench as it is, and for how many lengths of pipe, and quarters of one dug.
    drawn: Option<((u32, u32), Thing)>,
}

impl TwoAcross {
    /// The trench, the pipe, and those who lay it: `off` from where they belong. `rests` is whether they've sat down, the song having stopped.
    fn works(&mut self, s: &mut Stage, air: &Air, off: P, rests: bool) {
        let w = &mut self.work;
        let step = w.last.map_or(0.0, |last| (air.cue.t - last) as f32);
        w.last = Some(air.cue.t);
        if (0.0..5.0).contains(&step) && !rests {
            w.been += step;
        }
        let each = air.song.map_or(EACH, |(_, long)| (long / LENGTHS as f32).max(QUICKEST));
        if let Some((into, _)) = air.song.filter(|_| !rests) {
            // Wherever the song's put, there's as much pipe in as there would be by then.
            let due = ((into / each) as u32).min(LENGTHS - 1);
            w.closing &= into > w.been - 1.0;
            if !w.closing && (into < w.been - 1.0 || due > w.laid + 1) {
                (w.laid, w.since) = (due, into - each);
            }
            w.been = into;
        }
        let due = if w.closing { LENGTHS } else { ((w.been / each) as u32).min(LENGTHS - 1) };
        let age = w.been - w.since;
        // On a kick, if there's one soon.
        let ready = if w.closing { age > HURRIED } else { air.cue.kick > 0.6 || w.been > (w.laid + 1) as f32 * each + 1.0 };
        if w.laid < due && ready {
            (w.laid, w.since) = (w.laid + 1, w.been);
        }
        let age = w.been - w.since;
        let (laid, waits) = (w.laid, w.laid + 1 >= LENGTHS && !w.closing);
        // How long till the next one's laid.
        let left = (laid + 1) as f32 * each - w.been;
        let dug = if laid >= LENGTHS { 0 } else if w.closing || waits { 4 } else { (((each - left - 1.5) / (each - 4.0) * 4.0).floor().clamp(0.0, 4.0)) as u32 };
        if w.drawn.as_ref().is_none_or(|(k, _)| *k != (laid, dug)) {
            w.drawn = Some(((laid, dug), trench(laid, laid as f32 + dug as f32 / 4.0, s.small())));
        }
        if let Some((_, thing)) = &w.drawn {
            thing.shown(s, off);
        }
        if s.small() || laid >= LENGTHS {
            return;
        }
        let site = Site { x: WORKS.x + off.0, y: WORKS.y + off.1, ..WORKS };
        let head = laid as f32 * LONG;
        let mut crew: Vec<One> = Vec::new();
        let mut lengths: Vec<(V3, Way)> = Vec::new();
        // Whoever digs is ahead of the trench, and looks back at it.
        let (at, _, back) = along(head + dug as f32 / 4.0 * LONG + 1.7, 0.0);
        let down = air.cue.kick > 0.45;
        let digs = Pose { way: back, holds: Holds::Shovel, bend: if down { 0.16 } else { 0.04 }, hands: if down { [[0.28, -0.10, 0.80], [0.52, 0.02, 0.44]] } else { [[0.16, -0.20, 0.66], [0.50, 0.02, 0.78]] }, ..STANDS };
        if waits || rests {
            // There's no more to do till the song's over, and so it's lunch.
            let bite = if pose(w.been).rem_euclid(9) < 2 { 0.80 } else { 0.42 };
            let (at, there, _) = along(head + LONG * 0.4, HALF);
            crew.push((at, one(1), Pose { way: LEFT - (there & 1), legs: Legs::Sit, holds: Holds::Lunch, hands: [[0.42, -0.14, bite], [0.42, 0.14, bite]], ..STANDS }));
        } else {
            crew.push((at, one(1), digs));
        }
        // One comes with the next length, along the pipe, and the one who brought the last goes back for another.
        let walk = |n: u32, d: f32, out: bool, still: bool| -> One {
            let (at, there, back) = along(d, if rests { HALF } else { HALF + 0.7 });
            if rests {
                return (at, one(n * 7 + 2), Pose { way: LEFT - (there & 1), legs: Legs::Sit, hands: [[0.42, -0.24, 0.30], [0.42, 0.24, 0.30]], ..STANDS });
            }
            let legs = if still { Legs::Stand } else { Legs::Step(((d * 2.0).floor() as i32).rem_euclid(4) as u8) };
            let hands = if out { STANDS.hands } else { [[0.10, -0.40, 0.95], [0.10, 0.30, 1.28]] };
            (at, one(n * 7 + 2), Pose { way: if out { back } else { there }, legs, hands, ..STANDS })
        };
        let paces = |d: f32| (d * WALKS * 2.0 / 5.0).floor() / (WALKS * 2.0 / 5.0);
        if !w.closing && !waits {
            let far = paces(((left - 0.8) * WALKS).max(0.0));
            if head - far > -3.0 {
                let it = walk((laid + 1) % 2, head - far, false, far <= 0.0);
                if rests {
                    lengths.push((plus(it.0, [-1.3, -1.3, 0.0]), RIGHT));
                } else {
                    lengths.push((plus(it.0, [0.0, 0.0, 1.9]), it.2.way));
                }
                crew.push(it);
            }
        }
        if laid > 0 {
            let far = paces((age - 0.4).max(0.0) * WALKS);
            if head - LONG - far > -3.0 {
                crew.push(walk(laid % 2, head - LONG - far, true, far <= 0.0));
            }
        }
        self.put_all(s, site, crew);
        for (at, way) in lengths {
            let mut b = Build::on(site);
            let (x, y) = if way & 1 == 0 { (LONG / 2.0, 0.24) } else { (0.24, LONG / 2.0) };
            let at = plus(at, if way & 1 == 0 { [0.0, 0.55, 0.0] } else { [0.55, 0.0, 0.0] });
            b.block(plus(at, [-x, -y, 0.0]), plus(at, [x, y, 0.44]), PIPE);
            b.done().shown_once(s);
        }
        if laid > 0 && !self.work.closing {
            let (at, ..) = along(head - LONG / 2.0, 0.0);
            dust(s, site, &DAYS[0], at, age, 0.8);
        }
    }
}

/// The name as it stands in the corner of a video: where its (0, 0, 0) is on the works, how tall its capitals are and how thick, and the hole its
/// p's tail goes down, which the pipe comes to.
const CORNER: V3 = [20.26, -26.39, 0.0];
const CORNER_CAP: f32 = 3.2;
const CORNER_PIT: [f32; 4] = [-0.95, -1.15, 1.75, 1.6];

/// All there is above a line up the street, from `a` for `long`: what's seen of a thing that's coming up out of the ground there.
fn over(site: Site, a: V3, long: f32) -> Vec<P> {
    let (p, q) = (site.at(plus(a, [0.0, 3.0, 0.0])), site.at(plus(a, [0.0, -long - 3.0, 0.0])));
    vec![(p.0, p.1 - 900.0), (q.0, q.1 - 900.0), q, p]
}

/// A cone, for round a hole.
fn cone(b: &mut Build, at: V3) {
    for (r, low, high, c) in [(0.42, 0.0, 0.12, VEST), (0.30, 0.12, 0.50, VEST), (0.22, 0.50, 0.80, HAT), (0.13, 0.80, 1.15, VEST)] {
        b.block(plus(at, [-r, -r, low]), plus(at, [r, r, high]), tint(c));
    }
}

impl TwoAcross {
    /// The name in its hole, `much` of it up; one who digs on the snare, and one who doesn't.
    fn corner(&mut self, s: &mut Stage, much: f32, air: &Air) {
        let site = WORKS.moved(CORNER);
        let day = &DAYS[0];
        let letters = self.corner.get_or_insert_with(|| std::array::from_fn(|i| Slab::standing([0.0; 3], CORNER_CAP, 0.9).made(&look::logo().letters[i], &site, NAME)));
        let [x0, y0, x1, y1] = CORNER_PIT;
        let k = (much * 2.0).min(1.0);
        let mid = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
        let hole = [mid.0 + (x0 - mid.0) * k, mid.1 + (y0 - mid.1) * k, mid.0 + (x1 - mid.0) * k, mid.1 + (y1 - mid.1) * k];
        let edge: Vec<P> = [[hole[0], hole[1]], [hole[2], hole[1]], [hole[2], hole[3]], [hole[0], hole[3]]].iter().map(|[x, y]| site.at([*x, *y, 0.0])).collect();
        flat(s, &grown(&edge, EDGE), (0.0, 0.0), INK);
        pit(s, site, day, hole, 1.16 * k);
        let full = if self.work.laid >= LENGTHS { air.cue.loud } else { 0.0 };
        let m = site.plane([-0.2, 0.0, CORNER_CAP], [0.0, -CORNER_CAP, 0.0], [0.0, 0.0, -CORNER_CAP]);
        if much >= 1.0 {
            letters[1..].iter().for_each(|l| l.shaded(s, (0.0, 0.0)));
            letters[2].shown(s, (0.0, 0.0));
            letters[1].shown(s, (0.0, 0.0));
            tank_of(s, &letters[0], (0.0, 0.0), day, full, m);
        } else {
            // They come up out of the ground at one speed, the p first.
            for i in (0..3).rev() {
                let low = ((1.0 - much) * 1.4 + i as f32 * 0.12 * (1.0 - much)) * CORNER_CAP * site.step * 1.25;
                let ground = over(site, [if i == 0 { hole[2] } else { 0.0 }, if i == 0 { hole[3] } else { 0.0 }, 0.0], 9.0);
                letters[i].inside((0.0, low), &ground).shown_once(s);
            }
        }
        // The rest come up with it, each out of the ground where they stand.
        let low = (1.0 - much) * 3.4;
        for at in [[2.7, 2.3, 0.0], [2.4, -1.9, 0.0]] {
            let mut b = Build::on(site);
            cone(&mut b, at);
            if low > 0.0 {
                b.done().inside((0.0, low * site.step * 1.25), &over(site, plus(at, [0.42, 0.42, 0.0]), 0.8)).shown_once(s);
            } else {
                b.done().shown_once(s);
            }
        }
        let down = air.cue.snap > 0.45;
        let digs = Pose { way: LEFT, holds: Holds::Shovel, bend: if down { 0.16 } else { 0.04 }, hands: if down { [[0.28, -0.10, 0.80], [0.52, 0.02, 0.44]] } else { [[0.16, -0.20, 0.66], [0.50, 0.02, 0.78]] }, ..STANDS };
        let on = self.halt.is_some();
        let does = if on { Pose { way: LEFT, ..STANDS } } else { digs };
        let two = vec![([1.0, -8.6, 0.0], one(4), does), ([4.2, -4.2, 0.0], idle(), LEANS)];
        if low > 0.0 {
            for (at, who, pose) in two {
                let p = site.at(plus(at, [0.0, 0.0, -low]));
                somebody(who, &pose, site.step).inside(p, &over(site, plus(at, [0.5, 0.0, 0.0]), 0.0)).shown_once(s);
            }
        } else {
            self.put_all(s, site, two);
        }
    }
}

// --- The credits ------------------------------------------------------------------------------------------------------------------------------------

/// How fast a machine goes, along the street, in a second.
const DRIVES: f32 = 36.0;

/// A lorry with something painted on its side: it stands at (0, 0, 0) by its near back corner, and points up the street.
struct Lorry {
    thing: Thing,
    lines: Vec<(Rc<Word>, Map)>,
    paint: Rgb,
    long: f32,
    /// Where it stands in the picture.
    site: Site,
}

/// `text` on one line `cap` tall if there's `room` for it, or on two, or as much of it as goes.
fn set(text: &str, cap: f32, room: f32) -> (Vec<Rc<Word>>, f32) {
    let one = word(look::cast_for(text, &PAINTED), text, 0.05);
    if one.wide * cap * 0.78 <= room {
        let cap = cap.min(room / one.wide.max(0.1));
        return (vec![one], cap);
    }
    for k in [0.80, 0.68, 0.60] {
        let two = look::wrapped(&PAINTED, text, room / (cap * k), 0.05);
        if two.len() <= 2 && two.iter().all(|w| w.wide * cap * k <= room) {
            return (two, cap * k);
        }
    }
    let (w, cap) = look::fitted(&PAINTED, text, cap * 0.68, cap * 0.60, room, 0.05);
    (vec![w], cap)
}

/// How wide a lorry is, how far off the ground what it carries is, and how far the front of its cab is from the front of that.
const WIDE: f32 = 1.6;
const FLOOR: f32 = 0.8;
const CAB: f32 = 2.6;
/// Where the first of them stands, and how much there is to write on that and on any other: it has the most, for there being nothing further off to
/// cover.
const FIRST: P = (57.0, 430.0);
const ROOMS: [f32; 2] = [28.0, 23.0];

/// How tall what a lorry carries is, for so many lines so tall; and how far on that one stands from the one before it, for what's painted on that to
/// be read over it.
fn carries(lines: usize, cap: f32) -> (f32, f32) {
    let tall = lines as f32 * cap * 1.32 + 0.75;
    (tall, ((FLOOR + tall) * 1.25 + WIDE - 1.2) * 2.0)
}

impl Lorry {
    /// On `site`, with `before` the place of the one before it, if there's one.
    fn new(before: Option<f32>, step: f32, text: &str, cap: f32, body: Tint, paint: Rgb, n: u32) -> Lorry {
        let made = |room: f32| {
            let (words, cap) = set(text, cap, room);
            let long = words.iter().map(|w| w.wide * cap).fold(3.0, f32::max) + 1.4;
            let (tall, on) = carries(words.len(), cap);
            (words, cap, long, tall, Site { x: before.map_or(FIRST.0, |x| x + on * step), y: FIRST.1, step })
        };
        // The last of four may have less to write on, for all of it to be in the picture.
        let action = safe::action(640, 480);
        let mut room = ROOMS[(n > 0) as usize];
        let (words, cap, long, tall, site) = loop {
            let it = made(room);
            let past = it.2 + CAB - ((action.x + action.w) as f32 - it.4.x) / step;
            if past <= 0.0 || room < 8.0 {
                break it;
            }
            room -= past.max(0.5);
        };
        let (floor, front) = (FLOOR, -long);
        let mut b = Build::on(site);
        // The far wheels are never seen. The cab's in front, and so it's drawn first.
        let cab = tall.min(2.5) + floor - 0.3;
        b.block([-WIDE + 0.1, front - 2.5, 0.45], [-0.1, front - 0.15, cab], tint(WALLS[(n as usize + 2) % WALLS.len()]));
        b.right([0x3a, 0x4a, 0x72], [-0.1, front - 0.6, cab - 1.25], 1.5, 0.95);
        let fur = FURS[n as usize % FURS.len()];
        b.right(fur, [-0.1, front - 0.95, cab - 1.25], 0.8, 0.55);
        b.right(HAT, [-0.1, front - 0.85, cab - 0.75], 1.0, 0.22);
        b.block([-WIDE, front, floor], [0.0, 0.0, floor + tall], body);
        // Its doors, and its lights.
        b.left(mix(body.left, INK, 0.45), [-WIDE / 2.0 - 0.06, 0.0, floor + 0.25], 0.12, tall - 0.5);
        b.left([0xde, 0x36, 0x3a], [-WIDE + 0.12, 0.0, floor + 0.1], 0.3, 0.28);
        b.left([0xde, 0x36, 0x3a], [-0.42, 0.0, floor + 0.1], 0.3, 0.28);
        let mut wheels = vec![-1.0, -2.1, front - 1.3];
        if long > 12.0 {
            wheels.push(front + 1.6);
        }
        for y in wheels {
            b.disc([0.02, y, 0.5], 0.52, 0.5, 0, tint([0x3a, 0x3e, 0x50]), Some((0.4, [0xb9, 0xc2, 0xcc])));
        }
        let n = words.len();
        let lines = words.into_iter().enumerate().map(|(i, w)| (w, site.wall([0.0, -0.7, floor + 0.42 + (n - 1 - i) as f32 * cap * 1.32], cap))).collect();
        Lorry { thing: b.done(), lines, paint, long: long + CAB, site }
    }

    /// How long it takes from out of the picture, or out of it again: the longer it is, the further.
    fn away(&self) -> f32 {
        (self.long + self.site.x / self.site.step) / DRIVES
    }

    /// When the `i`th is where it stands, in seconds from the first picture; and how long before the last it sets off.
    fn comes(&self, i: usize) -> f32 {
        self.away().max(0.72 + 0.16 * i as f32)
    }

    fn goes(&self, i: usize) -> f32 {
        self.away().max(0.72 + 0.10 * i as f32)
    }

    fn shown(&self, s: &mut Stage, off: P) {
        self.thing.shaded(s, off);
        self.thing.shown(s, off);
        for (w, m) in &self.lines {
            let Map([a, b, x, c, d, y]) = *m;
            s.fill(&w.path(), &Map([a, b, x + off.0, c, d, y + off.1]), self.paint);
        }
    }
}

impl TwoAcross {
    /// A lorry for each line there is. They drive in, one after another, and they reverse out.
    fn lorries(&mut self, s: &mut Stage, l: &Lines, t: f32, left: f32) {
        let key = format!("{}\n{}\n{}\n{}\n{}", l.title, l.artist, l.source, l.by, l.closing);
        let grey = Tint { top: [0xc9, 0xcf, 0xdc], right: [0xa9, 0xb1, 0xc4], left: [0x74, 0x7c, 0x92] };
        let all = [(l.title, 1.95, ROAD, HAT), (l.artist, 1.45, BRICK, [0xff, 0xe9, 0xb0]), (l.source, 1.15, PIPE, INK), (if l.closing { l.by } else { "" }, 1.15, grey, INK)];
        let all = all.into_iter().filter(|l| !l.0.trim().is_empty());
        if self.fleet.0 != key {
            // They're as much smaller as it takes for the last of them to be clear of the name in its corner, over the top of its p.
            let p = WORKS.moved(CORNER).at([-1.0, 0.0, CORNER_CAP * 0.9]);
            let last = p.0 - 2.0 * (FIRST.1 + 12.0 - p.1);
            let on: f32 = all.clone().skip(1).map(|(text, cap, ..)| set(text.trim(), cap, ROOMS[1])).map(|(words, cap)| carries(words.len(), cap).1).sum();
            self.fleet = (key, ((last - FIRST.0) / on.max(1.0)).min(WORKS.step), Vec::new());
        }
        let (_, step, fleet) = &mut self.fleet;
        // One's painted in each picture: the first isn't in sight yet by the time the last one's done.
        let made = fleet.len();
        if let Some((text, cap, body, paint)) = all.into_iter().nth(made) {
            fleet.push(Lorry::new(fleet.last().map(|l| l.site.x), *step, text.trim(), cap, body, paint, made as u32));
        }
        for (i, lorry) in fleet.iter().enumerate() {
            let near = (lorry.comes(i) - t).max(lorry.goes(i) - left).max(0.0) * DRIVES;
            // Out of the picture altogether.
            if near > lorry.long + lorry.site.x / WORKS.step + 2.0 {
                continue;
            }
            let off = (-near * WORKS.step, near * WORKS.step * 0.5);
            lorry.shown(s, off);
        }
        for (i, lorry) in fleet.iter().enumerate() {
            dust(s, lorry.site, &DAYS[0], [0.6, 0.6, 0.0], t - lorry.comes(i), 0.8);
        }
    }
}

// --- A fact ------------------------------------------------------------------------------------------------------------------------------------------

/// A hoarding with a fact on it, a strip of paper for each of its lines.
struct Hoarding {
    text: String,
    site: Site,
    thing: Thing,
    lines: Vec<(Path, f32)>,
    cap: f32,
    /// What's painted along the foot of it.
    foot: (u32, Rc<Word>, f32),
}

const BOARD: f32 = 26.0;
const LEGS: f32 = 2.6;
/// How far under its top the paper begins: there are legs hanging over that.
const ROOM: f32 = 0.95;

impl Hoarding {
    fn new(text: &str, laid: u32, air: &Air) -> Hoarding {
        // As big as three lines of it can be, near enough, and smaller from there.
        let whole = word(look::cast_for(text, &PAINTED), text, 0.05).wide;
        let mut cap = ((BOARD - 1.6) * 2.75 / whole.max(0.1)).clamp(0.9, 1.62);
        let mut lines = look::wrapped(&PAINTED, text, (BOARD - 1.6) / cap, 0.05);
        while cap > 0.9 && (lines.len() > 3 || lines.iter().any(|w| w.wide * cap > BOARD - 1.4)) {
            cap *= 0.93;
            lines = look::wrapped(&PAINTED, text, (BOARD - 1.6) / cap, 0.05);
        }
        lines.truncate(4);
        let tall = lines.len() as f32 * cap * 1.5 + ROOM + 0.35;
        // Wherever it's over nobody's face, or the fewest and the smallest.
        let covered = |(x, y): P| -> f32 {
            let within = |(hx, hy): P, r: f32| {
                let foot = y - (hx - x) * 0.5;
                hx + r > x && hx - r < x + BOARD * WORKS.step && hy - r < foot && hy + r > foot - (LEGS + tall + 2.0) * WORKS.step * 1.25
            };
            air.heads.iter().map(|(p, across)| if within(*p, across * 0.6) { *across } else { 0.0 }).sum()
        };
        let places = [(324.0, 316.0), (55.0, 330.0), (324.0, 372.0), (190.0, 400.0), (55.0, 306.0)];
        let (x, y) = places.into_iter().fold((f32::MAX, places[0]), |best, p| if covered(p) < best.0 { (covered(p), p) } else { best }).1;
        let site = Site { x, y, ..WORKS };
        let mut b = Build::on(site);
        let post = tint([0x9a, 0x6a, 0x42]);
        for y in [-1.4, -BOARD / 2.0, -BOARD + 1.4] {
            b.block([-0.7, y - 0.25, 0.0], [-0.25, y + 0.25, LEGS], post);
        }
        b.block([-0.6, -BOARD, LEGS], [0.0, 0.0, LEGS + tall], tint([0xd8, 0xa8, 0x4a]));
        b.block([-0.2, -BOARD + 2.0, 0.75], [0.12, -2.0, 2.15], tint(VEST));
        Hoarding { text: text.to_string(), site, thing: b.done(), lines: lines.iter().map(|w| (Path { runs: w.path().runs.clone() }, w.wide)).collect(), cap, foot: Hoarding::foot(laid) }
    }

    /// How many lengths are in, in so many words, and how tall that goes.
    fn foot(laid: u32) -> (u32, Rc<Word>, f32) {
        let text = crate::lang::ph1::PIPES_IN.with(&[("n", &laid)]);
        let said = word(look::cast_for(&text, &PAINTED), &text, 0.05);
        let cap = ((BOARD - 5.4) / said.wide.max(0.1)).min(1.0);
        (laid, said, cap)
    }

    fn tall(&self) -> f32 {
        self.lines.len() as f32 * self.cap * 1.5 + ROOM + 0.35
    }
}

impl TwoAcross {
    /// It comes up out of the ground with somebody sitting on it; and the cradle goes along it, a strip at a time.
    fn hoarding(&mut self, s: &mut Stage, text: &str, t: f32, left: f32, air: &Air) {
        const STRIP: f32 = 0.42;
        let laid = self.work.laid;
        let mut h = match self.said.take_if(|h| h.text == text) {
            Some(h) => h,
            // It isn't out of the ground yet.
            None if t < 0.1 => {
                self.said = Some(Hoarding::new(text, laid, air));
                return;
            }
            // It's up, and the figure in it's changed.
            None => Hoarding::new(text, laid, air),
        };
        if h.foot.0 != laid {
            h.foot = Hoarding::foot(laid);
        }
        let tall = h.tall();
        let whole = LEGS + tall + 2.4;
        let low = (whole - t * DRIVES).max(whole - left * DRIVES).clamp(0.0, whole);
        let site = h.site;
        let up = low <= 0.0;
        let off = (0.0, low * site.step * 1.25);
        let ground = over(site, [0.12, 0.0, 0.0], BOARD);
        if up {
            h.thing.shaded(s, (0.0, 0.0));
            h.thing.shown(s, (0.0, 0.0));
        } else {
            h.thing.inside(off, &ground).shown_once(s);
        }
        let fill = |s: &mut Stage, path: Path, m: Map, c: Rgb| {
            if up {
                s.fill(&path, &m, c);
            } else {
                let cut = Path { runs: path.runs.iter().map(|r| within(&r.iter().map(|p| m.at(*p)).collect::<Vec<P>>(), &ground)).filter(|r| r.len() > 2).collect() };
                s.fill(&cut, &Map::ID, c);
            }
        };
        let deep = -low;
        let (_, said, cap) = &h.foot;
        fill(s, Path { runs: said.path().runs.clone() }, site.wall([0.12, -2.0 - (BOARD - 4.0 - said.wide * cap) / 2.0, 1.45 - cap / 2.0 + deep], *cap), INK);
        // Each strip, as far along as it's stuck.
        let began = t - 0.45;
        let every = h.cap * 1.5;
        for (i, (path, wide)) in h.lines.iter().enumerate() {
            let far = ((began - i as f32 * (STRIP + 0.1)) / STRIP).clamp(0.0, 1.0) * (BOARD - 0.8);
            if far <= 0.0 {
                continue;
            }
            let z = LEGS + tall - ROOM - (i + 1) as f32 * every;
            let paper = [[0.02, -0.4, z + 0.06], [0.02, -0.4 - far, z + 0.06], [0.02, -0.4 - far, z + every - 0.06], [0.02, -0.4, z + every - 0.06]];
            fill(s, Path::of(wound(paper.iter().map(|p| site.at(*p)).collect())), Map::shift(0.0, off.1), [0xff, 0xe2, 0x7a]);
            let m = site.wall([0.02, -0.8, z + every / 2.0 - h.cap / 2.0 + deep], h.cap);
            let to = (far - 0.4) / h.cap;
            if to >= *wide {
                fill(s, path.clone(), m, INK);
            } else if to > 0.0 {
                let cut = [(-1.0, -1.0), (to, -1.0), (to, 2.0), (-1.0, 2.0)];
                fill(s, Path { runs: path.runs.iter().map(|r| within(r, &cut)).filter(|r| r.len() > 2).collect() }, m, INK);
            }
        }
        // The one with the brush goes along with it, and then up out of the way.
        let n = h.lines.len() as f32;
        let (row, far) = ((began / (STRIP + 0.1)).floor().clamp(0.0, n), (began.rem_euclid(STRIP + 0.1) / STRIP).min(1.0));
        let done = row >= n || began < 0.0;
        let top = LEGS + tall;
        let mut crew: Vec<One> = Vec::new();
        let who = |n: u32| one(n * 7 + 5);
        if done {
            crew.push(([-0.1, -BOARD + 3.4, top], who(1), Pose { way: RIGHT, legs: Legs::Sit, hands: [[0.42, -0.24, 0.30], [0.42, 0.24, 0.30]], ..STANDS }));
        }
        let bite = if pose(t).rem_euclid(9) < 2 { 0.80 } else { 0.42 };
        crew.push(([-0.1, -BOARD + 6.2, top], idle(), Pose { way: RIGHT, legs: Legs::Sit, holds: Holds::Lunch, hands: [[0.42, -0.14, bite], [0.42, 0.14, bite]], ..STANDS }));
        let seat = Site { y: site.y + off.1, ..site };
        if up {
            self.put_all(s, seat, crew);
        } else {
            for (at, who, pose) in crew {
                let p = seat.at(at);
                somebody(who, &pose, site.step).inside(p, &ground).shown_once(s);
            }
        }
        if !done {
            let y = -0.6 - far * (BOARD - 2.4);
            let z = top - ROOM - (row + 1.0) * every - 1.0;
            let mut b = Build::on(site);
            for d in [0.9, -0.9] {
                b.line(&[[0.9, y + d, z], [0.0, y + d, top]], 1.2, INK);
            }
            b.block([0.25, y - 1.1, z - 0.3], [1.4, y + 1.1, z], tint(VEST));
            b.done().shown_once(s);
            let high = pose(t * 1.5) & 1 == 0;
            let hands = [[0.52, -0.10, if high { 1.6 } else { 0.9 }], [0.50, 0.10, if high { 1.4 } else { 0.7 }]];
            self.put(s, site, ([0.85, y, z], who(1), Pose { way: AWAY_LEFT, hands, ..STANDS }), false);
        }
        self.said = Some(h);
    }
}

// --- Paused --------------------------------------------------------------------------------------------------------------------------------------------

/// The roadworks' lights are red, and what's come up to them since.
struct Halt {
    began: f64,
    /// When it was last said that the song's stopped, and when it had begun again.
    last: f64,
    go: Option<f64>,
    /// Whether it's been said since the picture before this one.
    told: bool,
    /// Which picture it was last drawn for, with the video.
    seen: f64,
    said: Rc<Word>,
}

/// Where the first car stops; how many are in a lane, how far apart, and how far apart the lanes are.
const LINE: Site = Site { x: 428.0, y: 214.0, step: 10.0 };
const LANE: usize = 9;
const NEXT: f32 = 5.0;
const LANES: f32 = 3.3;
/// How often another comes, in seconds.
const OFTEN: f64 = 2.0;

/// A car, its near front corner at (0, 0, 0), pointing up the street. Whoever drives it doesn't fit in it.
fn car(n: usize) -> Thing {
    const PAINTS: [Rgb; 6] = [[0xd8, 0x3f, 0x3a], [0x3e, 0x74, 0xc8], [0xe8, 0xa8, 0x2e], [0x3f, 0x9a, 0x72], [0x8a, 0x5c, 0xb0], [0xd9, 0x76, 0x3a]];
    let (c, van) = (tint(PAINTS[n % PAINTS.len()]), n % 4 == 3);
    let mut b = Build::on(Site { x: 0.0, y: 0.0, step: LINE.step });
    let pane = [0x3a, 0x4a, 0x72];
    let ears = |b: &mut Build, y: f32, z: f32| {
        let fur = tint(FURS[n % FURS.len()]);
        for x in [-1.75, -0.65] {
            b.disc([x, y, z + 0.32], 0.42, 0.14, 1, fur, None);
        }
    };
    b.block([-2.3, 0.0, 0.35], [0.0, 4.2, 1.15], c);
    if van {
        b.block([-2.2, 0.9, 1.15], [-0.05, 4.2, 2.6], c);
        b.right(pane, [-0.05, 2.0, 1.45], 0.9, 0.75);
        b.left(pane, [-1.9, 4.2, 1.5], 1.5, 0.75);
        ears(&mut b, 1.7, 2.6);
    } else {
        b.block([-2.1, 1.2, 1.15], [-0.15, 3.5, 1.95], c);
        b.right(pane, [-0.15, 3.3, 1.22], 0.95, 0.55);
        b.right(pane, [-0.15, 2.2, 1.22], 0.85, 0.55);
        b.left(pane, [-1.9, 3.5, 1.22], 1.55, 0.55);
        ears(&mut b, 2.2, 1.95);
    }
    for x in [-2.15, -0.55] {
        b.left([0xff, 0x5a, 0x4a], [x, 4.2, 0.7], 0.4, 0.25);
    }
    for y in [0.85, 3.3] {
        b.disc([0.02, y, 0.42], 0.44, 0.4, 0, tint([0x3a, 0x3e, 0x50]), Some((0.4, [0xb9, 0xc2, 0xcc])));
    }
    b.done()
}

impl TwoAcross {
    /// The lights, what they say, and the queue.
    fn traffic(&mut self, s: &mut Stage, now: f64) {
        let Some(halt) = &self.halt else { return };
        let since = (now - halt.began).clamp(0.0, 3600.0);
        let gone = halt.go.map_or(-1.0, |go| (now - go) as f32);
        if self.cars.is_empty() {
            self.cars = (0..12).map(car).collect();
        }
        // The furthest lane first, and in a lane whoever's in front.
        let stopped = halt.go.unwrap_or(now) - halt.began;
        let n = ((stopped / OFTEN) as usize + 1).min(LANE * 8);
        for lane in (0..n.div_ceil(LANE)).rev() {
            for place in 0..LANE.min(n - lane * LANE) {
                let i = lane * LANE + place;
                let left = (0.25 + i as f64 * OFTEN + 1.4 - since) as f32;
                let mut y = place as f32 * NEXT + left.max(0.0) * DRIVES;
                if gone > 0.0 {
                    y -= (gone - place as f32 * 0.07).max(0.0) * DRIVES;
                }
                let p = LINE.at([-(lane as f32) * LANES, y, 0.0]);
                if (-60.0..700.0).contains(&p.0) && (-60.0..560.0).contains(&p.1) {
                    self.cars[(i * 5 + i / 7) % self.cars.len()].shown(s, p);
                }
            }
        }
        // The lights and the board come up out of the ground, and go down again.
        let low = (5.6 - since as f32 * 24.0).max((gone - 1.6) * 24.0).max(0.0);
        if low > 9.0 {
            return;
        }
        let site = Site { x: 474.0, y: 236.0, ..LINE };
        let green = gone >= 0.0;
        let mut b = Build::on(site);
        let dark = tint([0x34, 0x38, 0x50]);
        b.block([-0.25, -0.25, 0.0], [0.25, 0.25, 3.0], tint([0x6a, 0x70, 0x84]));
        b.block([-0.65, -0.5, 3.0], [0.65, 0.5, 6.9], dark);
        for (z, on, c) in [(6.2, !green, [0xff, 0x3b, 0x30]), (4.95, false, [0xff, 0xb0, 0x20]), (3.7, green, [0x3d, 0xe0, 0x6a])] {
            b.disc([0.0, 0.52, z], 0.5, 0.05, 1, tint(if on { c } else { mix(c, INK, 0.75) }), None);
        }
        let cap = 2.1;
        let wide = halt.said.wide * cap + 1.4;
        for y in [-2.2, -1.2 - wide + 0.8] {
            b.block([-0.4, y - 0.2, 0.0], [-0.1, y + 0.2, 1.6], tint([0x6a, 0x70, 0x84]));
        }
        b.block([-0.5, -1.4 - wide, 1.6], [0.0, -1.4, 1.6 + cap + 1.1], dark);
        b.right(INK, [0.0, -1.55, 1.75], wide - 0.3, cap + 0.8);
        let ground = over(site, [0.65, 0.5, 0.0], 22.0);
        let all = b.done();
        let off = (0.0, low * site.step * 1.25);
        if low > 0.0 {
            all.inside(off, &ground).shown_once(s);
        } else {
            all.shaded(s, off);
            all.shown_once(s);
        }
        if low <= 0.0 && !green {
            s.fill(&halt.said.path(), &site.wall([0.02, -2.1, 2.15], cap), HAT);
        }
    }
}

impl House for TwoAcross {
    fn ident(&self, n: usize) -> Span {
        match n {
            0 => Span { before: 1.58, after: 2.38, covers: (-1.0, 1.80) },
            1 => Span { before: 1.58, after: 2.38, covers: (-0.92, 1.66) },
            2 => Span { before: 1.58, after: 2.38, covers: (-0.94, 1.74) },
            _ => Span { before: 1.58, after: 2.38, covers: (FALLS[0], FALLS[1]) },
        }
    }

    fn lay(&mut self, s: &mut Stage, n: usize, t: f32, air: &Air) {
        if air.still.is_some() && t < 0.0 {
            // A song's first: nothing's been dug for it.
            self.work = Works::default();
        }
        match n {
            0 => self.lunch(s, t, air),
            1 => self.shoved(s, t, air),
            2 => self.wide(s, t, air),
            _ => self.falls(s, t, air),
        }
    }

    fn treat(&mut self, s: &mut Stage, air: &Air) {
        // When a video's to be left alone they go off its foot, two across and one down.
        let gone = air.bare.clamp(0.0, 1.0) * 80.0;
        let now = air.cue.t;
        if let Some(halt) = &mut self.halt {
            // Nobody's said it's stopped since the picture before last: it's going again.
            if halt.go.is_none() && !halt.told {
                halt.go = Some(now);
            }
            (halt.told, halt.seen) = (false, now);
            let over = halt.go.is_some_and(|go| !(0.0..2.7).contains(&(now - go)));
            if over || !(0.0..3.0).contains(&(now - halt.last)) {
                self.halt = None;
            }
        }
        let rests = self.halt.as_ref().is_some_and(|h| h.go.is_none());
        self.works(s, air, (-gone * 2.0, gone), rests);
        if !s.small() {
            self.traffic(s, now);
        }
    }

    fn credits(&mut self, s: &mut Stage, lines: &Lines, t: f32, left: f32, _air: &Air) {
        if lines.closing {
            self.work.closing = true;
        } else if self.work.closing {
            // It's another song's: there's another pipe to lay.
            self.work = Works::default();
        }
        if left > 0.0 && !s.small() {
            self.lorries(s, lines, t, left);
        }
    }

    fn fact(&mut self, s: &mut Stage, text: &str, t: f32, left: f32, air: &Air) {
        if left > 0.0 && !s.small() && !text.trim().is_empty() {
            self.hoarding(s, text.trim(), t, left, air);
        }
    }

    fn bug(&mut self, s: &mut Stage, much: f32, air: &Air) {
        if much > 0.0 && !s.small() {
            self.corner(s, much, air);
        }
    }

    fn paused(&mut self, s: &mut Stage, text: &str, air: &Air) {
        let now = air.cue.t;
        let drawn = match &mut self.halt {
            // What's come up to the lights has been drawn already, with the video.
            Some(halt) if halt.go.is_none() && (0.0..3.0).contains(&(now - halt.last)) => {
                let drawn = halt.last < now && halt.seen == now;
                (halt.last, halt.told) = (now, true);
                drawn
            }
            _ => {
                self.halt = Some(Halt { began: now, last: now, go: None, told: true, seen: now, said: word(look::cast_for(text, &PAINTED), text, 0.05) });
                false
            }
        };
        if s.small() {
            // As big as it has to be, to be seen on one: a red light.
            for (r, c) in [(52.0, INK), (40.0, [0xff, 0x3b, 0x30])] {
                s.fill(&Path::circle((540.0, 100.0), r), &Map::ID, c);
            }
        } else if !drawn {
            self.traffic(s, now);
        }
    }

    fn mark(&self) -> Mark {
        Mark { ink: [0x2b, 0x31, 0x48], paper: HAT, cast: &PAINTED }
    }
}
