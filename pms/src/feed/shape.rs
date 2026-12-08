//! Shapes for the feeds' logos (PTV's bug, iss/badge.rs; THC's cable company's, pimpcast/cable.rs): outlines in SVG's words (M, L,
//! H, V, C, A and Z), flattened to lines finer than a pixel, filled (even-odd) or drawn along a width, round at their corners and
//! at their ends or cut square; through a map of the plane to pixels; laid down as one picture, each pixel's color the colors of
//! whatever's topmost at sixteen points across it, and laid on a screen with a soft shadow under it.
//!
//! A picture's laid down a row of points at a time (`render`): where each shape is along the row, worked out from its lines (an
//! outline's crossings, a stroke's reach of each line and corner), and the topmost along the row swept from one end to the other;
//! each shape's paint asked once for each pixel it's topmost somewhere in. So a logo of thirty shapes, 60 pixels across, costs a
//! couple of million cycles, not the thirty that asking each shape of each point did.

use super::pic::{Pic, Rgb};
use crate::tv::Canvas;

pub(crate) type P = (f32, f32);

/// What's drawn on: a screen's picture, or one of a channel's.
pub(crate) trait Ground {
    fn size(&self) -> (i64, i64);
    fn get(&self, x: i64, y: i64) -> Rgb;
    fn put(&mut self, x: i64, y: i64, c: Rgb);
}

impl Ground for Pic {
    fn size(&self) -> (i64, i64) {
        (self.w as i64, self.h as i64)
    }

    fn get(&self, x: i64, y: i64) -> Rgb {
        Pic::get(self, x as usize, y as usize)
    }

    fn put(&mut self, x: i64, y: i64, c: Rgb) {
        self.set(x as i32, y as i32, c);
    }
}

impl Ground for Canvas<'_> {
    fn size(&self) -> (i64, i64) {
        (self.w as i64, self.h as i64)
    }

    fn get(&self, x: i64, y: i64) -> Rgb {
        let i = (y as usize * self.w + x as usize) * 4;
        [self.px[i + 2], self.px[i + 1], self.px[i]]
    }

    fn put(&mut self, x: i64, y: i64, c: Rgb) {
        let i = (y as usize * self.w + x as usize) * 4;
        self.px[i..i + 3].copy_from_slice(&[c[2], c[1], c[0]]);
    }
}

/// A map of the plane: x' = a x + b y + c, y' = d x + e y + f.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Map(pub [f32; 6]);

impl Map {
    pub(crate) const ID: Map = Map([1.0, 0.0, 0.0, 0.0, 1.0, 0.0]);

    pub(crate) fn shift(x: f32, y: f32) -> Map {
        Map([1.0, 0.0, x, 0.0, 1.0, y])
    }

    pub(crate) fn scale(x: f32, y: f32) -> Map {
        Map([x, 0.0, 0.0, 0.0, y, 0.0])
    }

    /// Turned `a` radians, clockwise on a picture (its y down).
    pub(crate) fn turn(a: f32) -> Map {
        let (s, c) = a.sin_cos();
        Map([c, -s, 0.0, s, c, 0.0])
    }

    /// This one, then `next`.
    pub(crate) fn then(self, next: Map) -> Map {
        let [a, b, c, d, e, f] = self.0;
        let [p, q, r, s, t, u] = next.0;
        Map([p * a + q * d, p * b + q * e, p * c + q * f + r, s * a + t * d, s * b + t * e, s * c + t * f + u])
    }

    /// This one about `at` rather than about the origin.
    pub(crate) fn about(self, (x, y): P) -> Map {
        Map::shift(-x, -y).then(self).then(Map::shift(x, y))
    }

    pub(crate) fn at(&self, (x, y): P) -> P {
        let m = &self.0;
        (m[0] * x + m[1] * y + m[2], m[3] * x + m[4] * y + m[5])
    }

    pub(crate) fn inverse(&self) -> Map {
        let [a, b, c, d, e, f] = self.0;
        let det = a * e - b * d;
        let det = if det.abs() < 1e-12 { 1e-12 } else { det };
        Map([e / det, -b / det, (b * f - c * e) / det, -d / det, a / det, (c * d - a * f) / det])
    }

    /// How much bigger it makes things, on the whole.
    fn grows(&self) -> f32 {
        (self.0[0] * self.0[4] - self.0[1] * self.0[3]).abs().sqrt()
    }
}

/// How many lines a curve's laid as: finer than a pixel at any size a logo's drawn on a feed.
const CURVE_STEPS: usize = 24;

/// A path in SVG's words (M, L, H, V, C, A and Z, absolute), flattened: each of its runs' points, and whether it's closed.
pub(crate) fn path(d: &str) -> Vec<(Vec<P>, bool)> {
    // Its words: a command's letter, or a number.
    enum Word {
        Do(char),
        Num(f32),
    }
    let mut words = Vec::new();
    let chars: Vec<char> = d.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_ascii_alphabetic() {
            words.push(Word::Do(c));
            i += 1;
        } else if c.is_ascii_digit() || c == '-' || c == '.' || c == '+' {
            let start = i;
            i += 1;
            while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.' || ((chars[i] == '-' || chars[i] == '+') && matches!(chars[i - 1], 'e' | 'E')) || matches!(chars[i], 'e' | 'E')) {
                i += 1;
            }
            words.push(Word::Num(chars[start..i].iter().collect::<String>().parse().unwrap_or(0.0)));
        } else {
            i += 1;
        }
    }
    let mut runs = Vec::new();
    let mut run: Vec<P> = Vec::new();
    let (mut at, mut start, mut cmd) = ((0.0, 0.0), (0.0, 0.0), 'M');
    let mut k = 0;
    let nums = |k: &mut usize, n: usize| -> Option<Vec<f32>> {
        let got: Vec<f32> = words[*k..].iter().take(n).map_while(|w| if let Word::Num(v) = w { Some(*v) } else { None }).collect();
        (got.len() == n).then(|| {
            *k += n;
            got
        })
    };
    while k < words.len() {
        if let Word::Do(c) = words[k] {
            k += 1;
            cmd = c;
            if c == 'Z' || c == 'z' {
                if !run.is_empty() {
                    runs.push((std::mem::take(&mut run), true));
                }
                at = start;
            }
            continue;
        }
        let before = k;
        match cmd {
            'M' => {
                if let Some(v) = nums(&mut k, 2) {
                    if !run.is_empty() {
                        runs.push((std::mem::take(&mut run), false));
                    }
                    at = (v[0], v[1]);
                    start = at;
                    run.push(at);
                    cmd = 'L';
                }
            }
            'L' => {
                if let Some(v) = nums(&mut k, 2) {
                    at = (v[0], v[1]);
                    run.push(at);
                }
            }
            'H' => {
                if let Some(v) = nums(&mut k, 1) {
                    at = (v[0], at.1);
                    run.push(at);
                }
            }
            'V' => {
                if let Some(v) = nums(&mut k, 1) {
                    at = (at.0, v[0]);
                    run.push(at);
                }
            }
            'C' => {
                if let Some(v) = nums(&mut k, 6) {
                    let (p0, p1, p2, p3) = (at, (v[0], v[1]), (v[2], v[3]), (v[4], v[5]));
                    for n in 1..=CURVE_STEPS {
                        let t = n as f32 / CURVE_STEPS as f32;
                        let u = 1.0 - t;
                        let (a, b, c, e) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
                        run.push((a * p0.0 + b * p1.0 + c * p2.0 + e * p3.0, a * p0.1 + b * p1.1 + c * p2.1 + e * p3.1));
                    }
                    at = p3;
                }
            }
            'A' => {
                if let Some(v) = nums(&mut k, 7) {
                    arc(&mut run, at, (v[0], v[1]), v[2], v[3] != 0.0, v[4] != 0.0, (v[5], v[6]));
                    at = (v[5], v[6]);
                }
            }
            _ => {}
        }
        if k == before {
            // A word it can't use: past it.
            k += 1;
        }
    }
    if !run.is_empty() {
        runs.push((run, false));
    }
    runs
}

/// An arc of an ellipse from `from` to `to`, as SVG's A has it (its radii, its turn in degrees, whether it's the long way round and
/// whether it goes the way angles grow), onto `run`. SVG's own working (its implementation notes, F.6.5).
fn arc(run: &mut Vec<P>, from: P, (rx, ry): P, turn: f32, large: bool, sweep: bool, to: P) {
    let (sp, cp) = turn.to_radians().sin_cos();
    let (dx, dy) = ((from.0 - to.0) / 2.0, (from.1 - to.1) / 2.0);
    let (x1, y1) = (cp * dx + sp * dy, -sp * dx + cp * dy);
    let (mut rx, mut ry) = (rx.abs().max(1e-6), ry.abs().max(1e-6));
    let big = x1 * x1 / (rx * rx) + y1 * y1 / (ry * ry);
    if big > 1.0 {
        rx *= big.sqrt();
        ry *= big.sqrt();
    }
    let num = rx * rx * ry * ry - rx * rx * y1 * y1 - ry * ry * x1 * x1;
    let den = (rx * rx * y1 * y1 + ry * ry * x1 * x1).max(1e-9);
    let k = (num / den).max(0.0).sqrt() * if large == sweep { -1.0 } else { 1.0 };
    let (cx1, cy1) = (k * rx * y1 / ry, -k * ry * x1 / rx);
    let (cx, cy) = (cp * cx1 - sp * cy1 + (from.0 + to.0) / 2.0, sp * cx1 + cp * cy1 + (from.1 + to.1) / 2.0);
    let angle = |(ux, uy): P, (vx, vy): P| (ux * vy - uy * vx).atan2(ux * vx + uy * vy);
    let u = ((x1 - cx1) / rx, (y1 - cy1) / ry);
    let t1 = angle((1.0, 0.0), u);
    let mut dt = angle(u, ((-x1 - cx1) / rx, (-y1 - cy1) / ry));
    if !sweep && dt > 0.0 {
        dt -= std::f32::consts::TAU;
    } else if sweep && dt < 0.0 {
        dt += std::f32::consts::TAU;
    }
    let n = ((dt.abs() / 0.1).ceil() as usize).max(2);
    for i in 1..=n {
        let t = t1 + dt * i as f32 / n as f32;
        let (s, c) = t.sin_cos();
        run.push((cx + rx * c * cp - ry * s * sp, cy + rx * c * sp + ry * s * cp));
    }
}

/// A shape: runs of points, filled (even-odd), or drawn along `wide` wide, round at its corners and at its ends unless they're cut
/// square (`butt`).
#[derive(Clone, Debug)]
pub(crate) struct Shape {
    runs: Vec<(Vec<P>, bool)>,
    line: Option<(f32, bool)>,
    bbox: [f32; 4],
}

impl Shape {
    fn of(runs: Vec<(Vec<P>, bool)>, line: Option<(f32, bool)>) -> Shape {
        let r = line.map_or(0.0, |(w, _)| w / 2.0);
        let mut bbox = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        for (x, y) in runs.iter().flat_map(|(points, _)| points) {
            bbox = [bbox[0].min(x - r), bbox[1].min(y - r), bbox[2].max(x + r), bbox[3].max(y + r)];
        }
        Shape { runs, line, bbox }
    }

    /// `d` filled.
    pub(crate) fn fill(d: &str) -> Shape {
        Shape::of(path(d), None)
    }

    /// `d` drawn along, `wide` wide, round at its ends.
    pub(crate) fn line(d: &str, wide: f32) -> Shape {
        Shape::of(path(d), Some((wide, false)))
    }

    /// `d` drawn along, `wide` wide, its ends cut square.
    pub(crate) fn butt(d: &str, wide: f32) -> Shape {
        Shape::of(path(d), Some((wide, true)))
    }

    /// The edge of `d` filled, `wide` wide, as SVG strokes a shape.
    pub(crate) fn edge(d: &str, wide: f32) -> Shape {
        Shape::of(path(d).into_iter().map(|(points, _)| (points, true)).collect(), Some((wide, false)))
    }

    /// An ellipse round (`x`, `y`), `rx` across from its middle and `ry` up, filled.
    pub(crate) fn ellipse((x, y): P, (rx, ry): P) -> Shape {
        Shape::fill(&format!("M{} {y} A{rx} {ry} 0 1 0 {} {y} A{rx} {ry} 0 1 0 {} {y} Z", x - rx, x + rx, x - rx))
    }

    /// The same, moved by `m`; a line as much wider as `m` makes things bigger.
    pub(crate) fn moved(&self, m: Map) -> Shape {
        let grow = m.grows();
        Shape::of(self.runs.iter().map(|(points, closed)| (points.iter().map(|p| m.at(*p)).collect(), *closed)).collect(), self.line.map(|(w, butt)| (w * grow, butt)))
    }

    /// Where it is along the row at `y`, as spans of x (from, to), to `out`: a filled shape's from its outline's crossings, a line's
    /// from each of its lines' reach and its corners' and round ends'. Asked of all of it, for checking the rows' pieces (`Pieces`).
    #[cfg(test)]
    fn spans(&self, y: f32, out: &mut Vec<(f32, f32)>) {
        if y < self.bbox[1] || y > self.bbox[3] {
            return;
        }
        match self.line {
            None => {
                let mut cross: Vec<f32> = Vec::new();
                for (points, _) in &self.runs {
                    for i in 0..points.len() {
                        let (a, b) = (points[i], points[(i + 1) % points.len()]);
                        if (a.1 > y) != (b.1 > y) {
                            cross.push(a.0 + (y - a.1) * (b.0 - a.0) / (b.1 - a.1));
                        }
                    }
                }
                cross.sort_by(f32::total_cmp);
                out.extend(cross.as_chunks::<2>().0.iter().map(|c| (c[0], c[1])));
            }
            Some((wide, butt)) => {
                let r = wide / 2.0;
                for (points, closed) in &self.runs {
                    let n = points.len();
                    let segments = if *closed { n } else { n.saturating_sub(1) };
                    for i in 0..segments {
                        let (a, b) = (points[i], points[(i + 1) % n]);
                        if (y - a.1).abs() > r + (b.1 - a.1).abs() && (y - b.1).abs() > r + (b.1 - a.1).abs() {
                            continue;
                        }
                        if let Some(s) = reach(a, b, r, y) {
                            out.push(s);
                        }
                    }
                    // Its corners, round; and its ends, unless they're cut square.
                    for (i, c) in points.iter().enumerate() {
                        let end = !*closed && (i == 0 || i + 1 == n);
                        if (end && butt) || (y - c.1).abs() > r {
                            continue;
                        }
                        let s = (r * r - (y - c.1).powi(2)).max(0.0).sqrt();
                        out.push((c.0 - s, c.0 + s));
                    }
                }
            }
        }
    }

    /// Whether it covers `p`: for checking the rows' spans.
    #[cfg(test)]
    pub(crate) fn covers(&self, p: P) -> bool {
        let mut s = Vec::new();
        self.spans(p.1, &mut s);
        s.iter().any(|(a, b)| (*a..=*b).contains(&p.0))
    }
}

/// How far along the row at `y` a line from `a` to `b` reaches, `r` each side of it, between the squares across its ends: where the
/// band round it and the slab between its ends meet the row.
fn reach(a: P, b: P, r: f32, y: f32) -> Option<(f32, f32)> {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let long = (dx * dx + dy * dy).sqrt();
    if long < 1e-6 {
        return None;
    }
    let (ux, uy) = (dx / long, dy / long);
    let (nx, ny) = (-uy, ux);
    let (mut lo, mut hi) = (f32::MIN, f32::MAX);
    // Within `r` of the line: -r <= (x - ax) nx + (y - ay) ny <= r.
    let across = (y - a.1) * ny;
    if nx.abs() < 1e-6 {
        if across.abs() > r {
            return None;
        }
    } else {
        let (p, q) = (a.0 + (-r - across) / nx, a.0 + (r - across) / nx);
        (lo, hi) = (p.min(q), p.max(q));
    }
    // Between its ends: 0 <= (x - ax) ux + (y - ay) uy <= long.
    let along = (y - a.1) * uy;
    if ux.abs() < 1e-6 {
        if along < 0.0 || along > long {
            return None;
        }
    } else {
        let (p, q) = (a.0 + (0.0 - along) / ux, a.0 + (long - along) / ux);
        lo = lo.max(p.min(q));
        hi = hi.min(p.max(q));
    }
    (lo <= hi).then_some((lo, hi))
}

/// A layer of a picture of shapes: its shape, what it is (for its paint), and which group of them it moves with.
#[derive(Clone, Debug)]
pub(crate) struct Layer<T> {
    pub shape: Shape,
    pub tag: T,
    pub group: usize,
}

/// A picture of shapes, to be laid on another, in a box of it (from `x0`, `y0`): each pixel's color times its cover (0 to 1) and how
/// much of what's under it it covers, and how much of it the shapes cover (for its shadow).
#[derive(Clone, Debug)]
pub(crate) struct Sprite {
    pub x0: i64,
    pub y0: i64,
    pub w: usize,
    pub h: usize,
    pub px: Vec<[f32; 5]>,
}

impl Sprite {
    pub(crate) fn new(x0: i64, y0: i64, w: usize, h: usize) -> Sprite {
        Sprite { x0, y0, w, h, px: vec![[0.0; 5]; w * h] }
    }

    /// `col` laid over what it holds at (`x`, `y`), covering `a` of it.
    pub(crate) fn over(&mut self, x: i64, y: i64, col: Rgb, a: f32) {
        let (i, j) = (x - self.x0, y - self.y0);
        if a <= 0.0 || i < 0 || j < 0 || i >= self.w as i64 || j >= self.h as i64 {
            return;
        }
        let p = &mut self.px[j as usize * self.w + i as usize];
        for c in 0..3 {
            p[c] = f32::from(col[c]) / 255.0 * a + p[c] * (1.0 - a);
        }
        p[3] = a + p[3] * (1.0 - a);
        p[4] = a + p[4] * (1.0 - a);
    }

    /// The color and covers at (`x`, `y`) in pixels, between its pixels' middles.
    fn sample(&self, x: f32, y: f32) -> [f32; 5] {
        let (x, y) = (x - self.x0 as f32 - 0.5, y - self.y0 as f32 - 0.5);
        let (i, j) = (x.floor(), y.floor());
        let (fx, fy) = (x - i, y - j);
        let at = |i: i64, j: i64| if i < 0 || j < 0 || i >= self.w as i64 || j >= self.h as i64 { [0.0; 5] } else { self.px[j as usize * self.w + i as usize] };
        let (i, j) = (i as i64, j as i64);
        let (a, b, c, d) = (at(i, j), at(i + 1, j), at(i, j + 1), at(i + 1, j + 1));
        std::array::from_fn(|k| (a[k] * (1.0 - fx) + b[k] * fx) * (1.0 - fy) + (c[k] * (1.0 - fx) + d[k] * fx) * fy)
    }

    /// Turned about the upright through `cx`, as a card turns: `k` as wide (its cosine), its near side a little taller (`near`, -1
    /// its left, 1 its right, 0 square on).
    pub(crate) fn turned(&self, cx: f32, k: f32, near: f32) -> Sprite {
        let k = k.abs().max(0.02);
        let (left, right) = (cx + (self.x0 as f32 - cx) * k, cx + ((self.x0 + self.w as i64) as f32 - cx) * k);
        let grow = 0.1 * near.abs();
        let pad = (self.h as f32 * grow / 2.0).ceil() as i64 + 1;
        let (x0, y0) = (left.floor() as i64 - 1, self.y0 - pad);
        let (w, h) = ((right.ceil() as i64 + 1 - x0).max(1) as usize, self.h + 2 * pad as usize);
        let cy = self.y0 as f32 + self.h as f32 / 2.0;
        let half = (self.w as f32 / 2.0).max(1.0);
        let looks = ((1.0 / k).ceil() as usize).clamp(1, 12);
        let mut out = Sprite::new(x0, y0, w, h);
        for j in 0..h {
            for i in 0..w {
                let mut sum = [0.0f32; 5];
                for n in 0..looks {
                    let x = (x0 + i as i64) as f32 + (n as f32 + 0.5) / looks as f32;
                    let sx = cx + (x - cx) / k;
                    // The side nearer is taller, the further shorter.
                    let tall = 1.0 + grow * near.signum() * ((sx - cx) / half).clamp(-1.0, 1.0);
                    let sy = cy + ((y0 + j as i64) as f32 + 0.5 - cy) / tall;
                    let s = self.sample(sx, sy);
                    (0..5).for_each(|c| sum[c] += s[c] / looks as f32);
                }
                out.px[j * w + i] = sum;
            }
        }
        out
    }
}

/// How many rows of points a pixel's looked at in, and points along each: sixteen a pixel.
const LOOKS: usize = 4;

/// A shape's pieces, for laying it down a row at a time, the rows going down: a filled shape's outline's lines; a line's lines (`r`
/// each side of them) and its round corners and ends. Each with how far up and down it reaches, the highest-reaching first; which
/// the rows have come to and not yet left (`active`), and the next to come to.
struct Pieces {
    fill: bool,
    r: f32,
    all: Vec<(f32, f32, Piece)>,
    next: usize,
    active: Vec<usize>,
    cross: Vec<f32>,
}

#[derive(Clone, Copy)]
enum Piece {
    Line(P, P),
    Disc(P),
}

impl Pieces {
    fn of(s: &Shape) -> Pieces {
        let mut all = Vec::new();
        let (fill, r) = match s.line {
            None => (true, 0.0),
            Some((w, _)) => (false, w / 2.0),
        };
        for (points, closed) in &s.runs {
            let n = points.len();
            if fill {
                for i in 0..n {
                    let (a, b) = (points[i], points[(i + 1) % n]);
                    if a.1 != b.1 {
                        all.push((a.1.min(b.1), a.1.max(b.1), Piece::Line(a, b)));
                    }
                }
                continue;
            }
            let butt = s.line.is_some_and(|(_, butt)| butt);
            let segments = if *closed { n } else { n.saturating_sub(1) };
            for i in 0..segments {
                let (a, b) = (points[i], points[(i + 1) % n]);
                all.push((a.1.min(b.1) - r, a.1.max(b.1) + r, Piece::Line(a, b)));
            }
            // Its corners, round; and its ends, unless they're cut square.
            for (i, c) in points.iter().enumerate() {
                if !(butt && !*closed && (i == 0 || i + 1 == n)) {
                    all.push((c.1 - r, c.1 + r, Piece::Disc(*c)));
                }
            }
        }
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        Pieces { fill, r, all, next: 0, active: Vec::new(), cross: Vec::new() }
    }

    /// Where the shape is along the row at `y` (each further down than the last asked), as spans of x, to `out`.
    fn spans(&mut self, y: f32, out: &mut Vec<(f32, f32)>) {
        while self.next < self.all.len() && self.all[self.next].0 <= y {
            self.active.push(self.next);
            self.next += 1;
        }
        let all = &self.all;
        self.active.retain(|i| all[*i].1 >= y);
        if self.fill {
            self.cross.clear();
            for &i in &self.active {
                if let Piece::Line(a, b) = all[i].2
                    && (a.1 > y) != (b.1 > y)
                {
                    self.cross.push(a.0 + (y - a.1) * (b.0 - a.0) / (b.1 - a.1));
                }
            }
            self.cross.sort_by(f32::total_cmp);
            out.extend(self.cross.as_chunks::<2>().0.iter().map(|c| (c[0], c[1])));
            return;
        }
        let r = self.r;
        for &i in &self.active {
            match all[i].2 {
                Piece::Line(a, b) => {
                    if let Some(s) = reach(a, b, r, y) {
                        out.push(s);
                    }
                }
                Piece::Disc(c) => {
                    if (y - c.1).abs() <= r {
                        let s = (r * r - (y - c.1).powi(2)).max(0.0).sqrt();
                        out.push((c.0 - s, c.0 + s));
                    }
                }
            }
        }
    }
}

/// `layers` (the first at the bottom), each through its group's map (from its units to pixels), painted by `paint` (a layer's tag,
/// the point in its units and in pixels: its color and how much of what's under it it covers), as one picture, each pixel's color
/// the topmost layer's at each of sixteen points across it.
pub(crate) fn render<T: Copy>(layers: &[Layer<T>], maps: &[Map], paint: impl Fn(T, P, P) -> (Rgb, f32)) -> Sprite {
    let [s] = render_n(layers, maps, |t, q, p| [paint(t, q, p)]);
    s
}

/// The same, painted `N` ways at once (`paint` saying each), as `N` pictures: what's where worked out once for them all. A row of
/// points at a time, from each layer's pieces the rows have come to (`Pieces`); and each layer painted once for each pixel it's
/// topmost somewhere in, at the pixel's middle.
pub(crate) fn render_n<T: Copy, const N: usize>(layers: &[Layer<T>], maps: &[Map], paint: impl Fn(T, P, P) -> [(Rgb, f32); N]) -> [Sprite; N] {
    let placed: Vec<Shape> = layers.iter().map(|l| l.shape.moved(maps[l.group])).collect();
    let back: Vec<Map> = maps.iter().map(Map::inverse).collect();
    if placed.is_empty() {
        return std::array::from_fn(|_| Sprite::new(0, 0, 0, 0));
    }
    let (x0, y0) = (placed.iter().map(|s| s.bbox[0]).fold(f32::MAX, f32::min).floor() as i64 - 1, placed.iter().map(|s| s.bbox[1]).fold(f32::MAX, f32::min).floor() as i64 - 1);
    let (x1, y1) = (placed.iter().map(|s| s.bbox[2]).fold(f32::MIN, f32::max).ceil() as i64 + 1, placed.iter().map(|s| s.bbox[3]).fold(f32::MIN, f32::max).ceil() as i64 + 1);
    let (w, h) = ((x1 - x0).clamp(0, 4096) as usize, (y1 - y0).clamp(0, 4096) as usize);
    let mut out: [Sprite; N] = std::array::from_fn(|_| Sprite::new(x0, y0, w, h));
    let n = layers.len();
    let mut pieces: Vec<Pieces> = placed.iter().map(Pieces::of).collect();
    // How many of each pixel's points, along a row of pixels, each layer is topmost at.
    let mut counts = vec![0u8; w * n];
    let mut spans: Vec<(f32, f32)> = Vec::new();
    let mut events: Vec<(f32, usize, i32)> = Vec::new();
    let mut inside = vec![0i32; n];
    let points = (w * LOOKS) as i64;
    for j in 0..h {
        counts.fill(0);
        for sy in 0..LOOKS {
            let y = (y0 + j as i64) as f32 + (sy as f32 + 0.5) / LOOKS as f32;
            events.clear();
            for (k, p) in pieces.iter_mut().enumerate() {
                spans.clear();
                p.spans(y, &mut spans);
                // A line's spans overlap, one for each of its lines and corners near the row: as few as there are apart.
                if spans.len() > 1 {
                    spans.sort_by(|a, b| a.0.total_cmp(&b.0));
                    let mut m = 0;
                    for i in 1..spans.len() {
                        if spans[i].0 <= spans[m].1 {
                            spans[m].1 = spans[m].1.max(spans[i].1);
                        } else {
                            m += 1;
                            spans[m] = spans[i];
                        }
                    }
                    spans.truncate(m + 1);
                }
                for (a, b) in &spans {
                    events.push((*a, k, 1));
                    events.push((*b, k, -1));
                }
            }
            if events.is_empty() {
                continue;
            }
            events.sort_by(|a, b| a.0.total_cmp(&b.0).then(b.2.cmp(&a.2)));
            inside.fill(0);
            let mut top: Option<usize> = None;
            // The point the sweep's up to, counting along the row from the box's left, LOOKS a pixel.
            let mut next = 0i64;
            for e in &events {
                // The points before this event belong to whatever's topmost now.
                let upto = (((e.0 - x0 as f32) * LOOKS as f32 - 0.5).ceil() as i64).clamp(0, points);
                if let Some(k) = top {
                    for p in next..upto {
                        counts[(p as usize / LOOKS) * n + k] += 1;
                    }
                }
                next = next.max(upto);
                inside[e.1] += e.2;
                // The topmost now: this one, if it's come in over it; the next under, if it was the topmost and it's gone.
                if e.2 > 0 {
                    top = top.max(Some(e.1));
                } else if top == Some(e.1) && inside[e.1] == 0 {
                    top = (0..e.1).rev().find(|k| inside[*k] > 0);
                }
            }
        }
        for i in 0..w {
            let at = ((x0 + i as i64) as f32 + 0.5, (y0 + j as i64) as f32 + 0.5);
            let mut sum = [[0.0f32; 5]; N];
            for (k, l) in layers.iter().enumerate() {
                let c = counts[i * n + k];
                if c == 0 {
                    continue;
                }
                let part = f32::from(c) / (LOOKS * LOOKS) as f32;
                for (s, (col, a)) in sum.iter_mut().zip(paint(l.tag, back[l.group].at(at), at)) {
                    for m in 0..3 {
                        s[m] += f32::from(col[m]) / 255.0 * a * part;
                    }
                    s[3] += a * part;
                    s[4] += part;
                }
            }
            for (o, s) in out.iter_mut().zip(sum) {
                o.px[j * w + i] = s;
            }
        }
    }
    out
}

/// A sprite's shadow on what it's laid on: `off` pixels down and to the right, soft over `blur` pixels, `dark` at most.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Shadow {
    pub off: f32,
    pub blur: f32,
    pub dark: f32,
}

/// A sprite's shadow worked out once, to lay again: the shapes' cover moved down and right and blurred, in a box `pad` bigger than
/// the sprite's on every side.
#[derive(Clone, Debug)]
pub(crate) struct Shade {
    pub pad: i64,
    pub a: Vec<f32>,
}

impl Shade {
    pub(crate) fn of(sprite: &Sprite, off: f32, blur: f32) -> Shade {
        let (off, r) = (off.round() as i64, blur.round().max(0.0) as i64);
        let pad = off + 2 * r + 1;
        let (w, h) = (sprite.w + 2 * pad as usize, sprite.h + 2 * pad as usize);
        let mut a = vec![0.0f32; w * h];
        for j in 0..h {
            for i in 0..w {
                let (x, y) = (i as i64 - pad - off, j as i64 - pad - off);
                if x >= 0 && y >= 0 && x < sprite.w as i64 && y < sprite.h as i64 {
                    a[j * w + i] = sprite.px[y as usize * sprite.w + x as usize][4];
                }
            }
        }
        for _ in 0..2 {
            box_blur(&mut a, w, h, r as usize);
        }
        Shade { pad, a }
    }
}

/// `sprite` laid on `g`, its shadow under it if it has one (`dark` of it), as a graphics package keyed its bug: the shadow only where
/// the logo isn't, and nothing of either from row `clip` down.
pub(crate) fn lay<G: Ground + ?Sized>(g: &mut G, sprite: &Sprite, shadow: Option<Shadow>, clip: Option<i64>) {
    let shade = shadow.filter(|s| s.dark > 0.0).map(|s| (Shade::of(sprite, s.off, s.blur), s.dark));
    lay_shaded(g, sprite, shade.as_ref().map(|(s, d)| (s, *d)), clip);
}

/// The same, its shadow worked out already.
pub(crate) fn lay_shaded<G: Ground + ?Sized>(g: &mut G, sprite: &Sprite, shade: Option<(&Shade, f32)>, clip: Option<i64>) {
    let pad = shade.map_or(0, |(s, _)| s.pad);
    let (x0, y0) = (sprite.x0 - pad, sprite.y0 - pad);
    let (w, h) = (sprite.w + 2 * pad as usize, sprite.h + 2 * pad as usize);
    let (gw, gh) = g.size();
    for j in 0..h {
        let y = y0 + j as i64;
        if y < 0 || y >= gh || clip.is_some_and(|c| y >= c) {
            continue;
        }
        for i in 0..w {
            let x = x0 + i as i64;
            if x < 0 || x >= gw {
                continue;
            }
            let (si, sj) = (i as i64 - pad, j as i64 - pad);
            let p = if si >= 0 && sj >= 0 && si < sprite.w as i64 && sj < sprite.h as i64 { sprite.px[sj as usize * sprite.w + si as usize] } else { [0.0; 5] };
            let sa = shade.map_or(0.0, |(s, dark)| s.a[j * w + i] * dark * (1.0 - p[4]));
            if p[3] <= 0.0 && sa <= 0.0 {
                continue;
            }
            let under = g.get(x, y);
            let keep = (1.0 - p[3] - sa).clamp(0.0, 1.0);
            let c: Rgb = std::array::from_fn(|n| (f32::from(under[n]) * keep + p[n] * 255.0).round().clamp(0.0, 255.0) as u8);
            g.put(x, y, c);
        }
    }
}

/// `v` blurred over a box `r` each side of each pixel, across and then down.
fn box_blur(v: &mut [f32], w: usize, h: usize, r: usize) {
    if r == 0 {
        return;
    }
    let n = (2 * r + 1) as f32;
    let mut line = vec![0.0f32; w.max(h)];
    for j in 0..h {
        for (i, out) in line[..w].iter_mut().enumerate() {
            *out = (i.saturating_sub(r)..(i + r + 1).min(w)).map(|k| v[j * w + k]).sum::<f32>() / n;
        }
        v[j * w..j * w + w].copy_from_slice(&line[..w]);
    }
    for i in 0..w {
        for (j, out) in line[..h].iter_mut().enumerate() {
            *out = (j.saturating_sub(r)..(j + r + 1).min(h)).map(|k| v[k * w + i]).sum::<f32>() / n;
        }
        for (j, l) in line[..h].iter().enumerate() {
            v[j * w + i] = *l;
        }
    }
}

/// From `a` to `b`, `k` of the way.
pub(crate) fn mix(a: Rgb, b: Rgb, k: f32) -> Rgb {
    let k = k.clamp(0.0, 1.0);
    std::array::from_fn(|i| (f32::from(a[i]) + (f32::from(b[i]) - f32::from(a[i])) * k).round() as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_are_flattened_as_svg_draws_them() {
        // An arc the long way round, below its chord: a drip's bulb.
        let runs = path("M142 640 C163 648 163 673.6 163 711 A25 25 0 1 0 181 711 C181 673.6 181 648 202 640 Z");
        assert_eq!(runs.len(), 1);
        assert!(runs[0].1, "closed");
        let lowest = runs[0].0.iter().map(|p| p.1).fold(f32::MIN, f32::max);
        assert!((lowest - (734.32 + 25.0)).abs() < 1.0, "{lowest}");
        // Even-odd: a box with a hole.
        let holed = Shape::fill("M0 0 L100 0 L100 100 L0 100 Z M30 30 L70 30 L70 70 L30 70 Z");
        assert!(holed.covers((10.0, 50.0)) && !holed.covers((50.0, 50.0)));
        // A line's round at its ends and at its corners, and a square-cut one isn't at its ends.
        let (round, square) = (Shape::line("M0 0 L100 0 L100 50", 20.0), Shape::butt("M0 0 L100 0", 20.0));
        assert!(round.covers((-6.0, 2.0)) && !square.covers((-6.0, 2.0)) && square.covers((50.0, 9.0)) && round.covers((106.0, -6.0)));
        assert!(round.covers((95.0, 40.0)) && !round.covers((80.0, 30.0)));
        let m = Map::turn(0.3).then(Map::shift(5.0, -2.0));
        let p = m.inverse().at(m.at((3.0, 4.0)));
        assert!((p.0 - 3.0).abs() < 1e-4 && (p.1 - 4.0).abs() < 1e-4);
    }

    /// The rows' sweep covers each pixel as much as asking each shape at each of its points would.
    #[test]
    fn a_picture_laid_by_rows_is_what_asking_each_point_makes() {
        let layers = vec![
            Layer { shape: Shape::fill("M10 10 L90 14 L70 80 L14 60 Z"), tag: 0u8, group: 0 },
            Layer { shape: Shape::line("M0 70 C30 10 60 100 100 20", 12.0), tag: 1, group: 0 },
            Layer { shape: Shape::ellipse((50.0, 50.0), (20.0, 12.0)), tag: 2, group: 1 },
        ];
        let maps = [Map::scale(0.4, 0.4).then(Map::shift(3.3, 2.7)), Map::turn(0.4).about((50.0, 50.0)).then(Map::scale(0.4, 0.4)).then(Map::shift(3.3, 2.7))];
        let colors = [[255, 0, 0], [0, 255, 0], [0, 0, 255]];
        let s = render(&layers, &maps, |t, _, _| (colors[usize::from(t)], 1.0));
        let back: Vec<Map> = maps.iter().map(Map::inverse).collect();
        let mut worst = 0.0f32;
        for j in 0..s.h {
            for i in 0..s.w {
                let mut sum = [0.0f32; 4];
                for sy in 0..LOOKS {
                    for sx in 0..LOOKS {
                        let p = ((s.x0 + i as i64) as f32 + (sx as f32 + 0.5) / 4.0, (s.y0 + j as i64) as f32 + (sy as f32 + 0.5) / 4.0);
                        if let Some(l) = layers.iter().rev().find(|l| l.shape.covers(back[l.group].at(p))) {
                            let c = colors[usize::from(l.tag)];
                            (0..3).for_each(|m| sum[m] += f32::from(c[m]) / 255.0 / 16.0);
                            sum[3] += 1.0 / 16.0;
                        }
                    }
                }
                let got = s.px[j * s.w + i];
                worst = (0..4).map(|m| (got[m] - sum[m]).abs()).fold(worst, f32::max);
            }
        }
        // A stroke moved by a turn is a stroke turned: its points are the same within a sixteenth of a pixel's worth.
        assert!(worst <= 2.0 / 16.0 + 1e-3, "{worst}");
    }
}
