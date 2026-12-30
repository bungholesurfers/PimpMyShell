//! Shapes, and how they're laid down: a path is runs of points, each closed, filled wherever it goes round (by winding, so what's cut out of
//! one goes the other way round). It's filled by adding up how much of each pixel is right of each of its edges, which antialiases it exactly,
//! and costs by its edges and its size and nothing else.
//!
//! That's also what makes motion blur cheap: a shape on the move is the sum of itself at a few moments while the shutter's open, each at its
//! share, and all of them are still only the one fill.

use crate::feed::shape::{self, Map, P};

pub(crate) type V3 = [f32; 3];

/// Runs of points, each closed.
#[derive(Clone, Debug, Default)]
pub(crate) struct Path {
    pub runs: Vec<Vec<P>>,
}

impl Path {
    /// `d` in SVG's words (shape.rs's).
    pub fn svg(d: &str) -> Path {
        Path { runs: shape::path(d).into_iter().map(|(run, _)| run).collect() }
    }

    pub fn of(run: Vec<P>) -> Path {
        Path { runs: vec![run] }
    }

    /// A box from its top left corner.
    pub fn rect(x: f32, y: f32, w: f32, h: f32) -> Path {
        Path::of(vec![(x, y), (x + w, y), (x + w, y + h), (x, y + h)])
    }

    /// A box with round corners.
    pub fn round(x: f32, y: f32, w: f32, h: f32, r: f32) -> Path {
        let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
        let mut run = Vec::with_capacity(36);
        for (corner, (cx, cy)) in [(x + w - r, y + r), (x + w - r, y + h - r), (x + r, y + h - r), (x + r, y + r)].into_iter().enumerate() {
            for i in 0..=8 {
                let a = (corner as f32 - 1.0 + i as f32 / 8.0) * std::f32::consts::FRAC_PI_2;
                run.push((cx + a.cos() * r, cy + a.sin() * r));
            }
        }
        Path::of(run)
    }

    /// Something with `sides`, its first corner at `turn` (radians, clockwise from the right).
    pub fn sided((x, y): P, r: f32, sides: usize, turn: f32) -> Path {
        Path::of((0..sides).map(|i| turn + i as f32 / sides as f32 * std::f32::consts::TAU).map(|a| (x + a.cos() * r, y + a.sin() * r)).collect())
    }

    pub fn circle(at: P, r: f32) -> Path {
        Path::sided(at, r, ((r.abs().sqrt() * 7.0) as usize).clamp(16, 120), 0.0)
    }

    pub fn ellipse((x, y): P, rx: f32, ry: f32) -> Path {
        let n = ((rx.max(ry).sqrt() * 7.0) as usize).clamp(16, 120);
        Path::of((0..n).map(|i| i as f32 / n as f32 * std::f32::consts::TAU).map(|a| (x + a.cos() * rx, y + a.sin() * ry)).collect())
    }

    /// A star of `points`, from `inner` to `outer` of the way out.
    pub fn star((x, y): P, outer: f32, inner: f32, points: usize, turn: f32) -> Path {
        Path::of((0..points * 2).map(|i| (turn + i as f32 / points as f32 * std::f32::consts::PI, if i % 2 == 0 { outer } else { inner })).map(|(a, r)| (x + a.cos() * r, y + a.sin() * r)).collect())
    }

    /// A ring, or as much of one as from `from` to `to` (radians, clockwise from the right), `wide` across, `r` to its middle.
    pub fn ring((x, y): P, r: f32, wide: f32, from: f32, to: f32) -> Path {
        let (a, b) = ((r - wide / 2.0).max(0.0), r + wide / 2.0);
        let sweep = to - from;
        let n = ((b.sqrt() * 8.0 * sweep.abs() / std::f32::consts::TAU) as usize).clamp(4, 160);
        let at = |i: usize, r: f32| {
            let a = from + sweep * i as f32 / n as f32;
            (x + a.cos() * r, y + a.sin() * r)
        };
        if sweep.abs() >= std::f32::consts::TAU - 1e-3 {
            return Path { runs: vec![(0..n).map(|i| at(i, b)).collect(), (0..n).rev().map(|i| at(i, a)).collect()] };
        }
        Path::of((0..=n).map(|i| at(i, b)).chain((0..=n).rev().map(|i| at(i, a))).collect())
    }

    /// Along `points`, `wide(k)` across at `k` of the way: a ribbon, mitred where it turns, square at its ends. For lines that bend, not that
    /// turn back on themselves.
    pub fn ribbon(points: &[P], wide: impl Fn(f32) -> f32) -> Path {
        let n = points.len();
        if n < 2 {
            return Path::default();
        }
        let dir = |a: P, b: P| {
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let l = dx.hypot(dy).max(1e-6);
            (dx / l, dy / l)
        };
        let (mut left, mut right) = (Vec::with_capacity(n * 2), Vec::with_capacity(n));
        for i in 0..n {
            let a = if i > 0 { dir(points[i - 1], points[i]) } else { dir(points[0], points[1]) };
            let b = if i + 1 < n { dir(points[i], points[i + 1]) } else { a };
            let m = (a.0 + b.0, a.1 + b.1);
            let l = m.0.hypot(m.1).max(1e-6);
            let m = (m.0 / l, m.1 / l);
            // As much further out at a turn as keeps it as wide, up to twice.
            let k = wide(i as f32 / (n - 1) as f32) / 2.0 / (m.0 * a.0 + m.1 * a.1).max(0.5);
            left.push((points[i].0 - m.1 * k, points[i].1 + m.0 * k));
            right.push((points[i].0 + m.1 * k, points[i].1 - m.0 * k));
        }
        left.extend(right.into_iter().rev());
        Path::of(left)
    }

    pub fn moved(&self, m: &impl Place) -> Path {
        let mut runs = Vec::with_capacity(self.runs.len());
        for run in &self.runs {
            let mut out = Vec::with_capacity(run.len());
            m.run(run, &mut out);
            runs.push(out);
        }
        Path { runs }
    }

    pub fn and(mut self, other: Path) -> Path {
        self.runs.extend(other.runs);
        self
    }

    /// Its left, top, right and bottom.
    pub fn bounds(&self) -> [f32; 4] {
        self.runs.iter().flatten().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |b, p| [b[0].min(p.0), b[1].min(p.1), b[2].max(p.0), b[3].max(p.1)])
    }
}

/// Where a shape is put: a map of its own plane onto the picture's.
pub(crate) trait Place {
    fn at(&self, p: P) -> P;

    /// A closed run of points, mapped: what's behind the camera cut off, if there's a camera.
    fn run(&self, run: &[P], out: &mut Vec<P>) {
        out.extend(run.iter().map(|p| self.at(*p)));
    }
}

impl Place for Map {
    fn at(&self, p: P) -> P {
        Map::at(self, p)
    }
}

/// `scale`d and `turn`ed about its own origin, and put at (`x`, `y`).
pub(crate) fn put(x: f32, y: f32, scale: f32, turn: f32) -> Map {
    let (s, c) = turn.sin_cos();
    Map([c * scale, -s * scale, x, s * scale, c * scale, y])
}

/// A camera, over a picture whose middle is `middle` (units): y is down and z is away, as on a page.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Eye {
    at: V3,
    /// What it takes as right, down and ahead.
    axes: [V3; 3],
    zoom: f32,
    middle: P,
}

/// Nearer the camera than this isn't seen, in units.
const NEAR: f32 = 4.0;

fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

pub(crate) fn unit(a: V3) -> V3 {
    let l = dot(a, a).sqrt().max(1e-6);
    a.map(|v| v / l)
}

/// `p` turned about x, then y, then z.
pub(crate) fn turned(p: V3, [ax, ay, az]: V3) -> V3 {
    let (s, c) = ax.sin_cos();
    let [x, y, z] = [p[0], p[1] * c - p[2] * s, p[1] * s + p[2] * c];
    let (s, c) = ay.sin_cos();
    let [x, y, z] = [x * c + z * s, y, z * c - x * s];
    let (s, c) = az.sin_cos();
    [x * c - y * s, x * s + y * c, z]
}

impl Eye {
    /// At `at`, looking at `to`, rolled `roll`; a unit at `zoom` units away is one in the picture.
    pub fn new(at: V3, to: V3, roll: f32, zoom: f32, middle: P) -> Eye {
        let ahead = unit([to[0] - at[0], to[1] - at[1], to[2] - at[2]]);
        let right = unit(cross([0.0, 1.0, 0.0], ahead));
        let down = cross(ahead, right);
        let (s, c) = roll.sin_cos();
        let (r, d) = (std::array::from_fn(|i| right[i] * c + down[i] * s), std::array::from_fn(|i| down[i] * c - right[i] * s));
        Eye { at, axes: [r, d, ahead], zoom, middle }
    }

    /// `p` as the camera has it: right, down, and how far away.
    pub fn sees(&self, p: V3) -> V3 {
        let d = [p[0] - self.at[0], p[1] - self.at[1], p[2] - self.at[2]];
        self.axes.map(|a| dot(a, d))
    }

    fn shown(&self, [x, y, z]: V3) -> P {
        let k = self.zoom / z.max(NEAR);
        (self.middle.0 + x * k, self.middle.1 + y * k)
    }

    /// Where `p` is in the picture, and how many units there a unit of its is; none behind the camera.
    pub fn point(&self, p: V3) -> Option<(P, f32)> {
        let v = self.sees(p);
        (v[2] > NEAR).then(|| (self.shown(v), self.zoom / v[2]))
    }

    /// A closed run of places, as it's seen: what's behind the camera cut off.
    pub fn run(&self, run: impl Iterator<Item = V3>, out: &mut Vec<P>) {
        let seen: Vec<V3> = run.map(|p| self.sees(p)).collect();
        for i in 0..seen.len() {
            let (a, b) = (seen[i], seen[(i + 1) % seen.len()]);
            if a[2] > NEAR {
                out.push(self.shown(a));
            }
            if (a[2] > NEAR) != (b[2] > NEAR) {
                let k = (NEAR - a[2]) / (b[2] - a[2]);
                out.push(self.shown(std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k)));
            }
        }
    }

    /// A flat thing's place before it: its own origin at `at`, turned (about x, y and z) and `scale`d.
    pub fn card(&self, at: V3, turn: V3, scale: f32) -> Card {
        Card { eye: *self, at, x: turned([scale, 0.0, 0.0], turn), y: turned([0.0, scale, 0.0], turn) }
    }
}

/// A flat thing before a camera.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Card {
    eye: Eye,
    at: V3,
    x: V3,
    y: V3,
}

impl Card {
    pub fn eye(&self) -> &Eye {
        &self.eye
    }

    pub fn place(&self, (x, y): P) -> V3 {
        std::array::from_fn(|i| self.at[i] + self.x[i] * x + self.y[i] * y)
    }

    /// Which way it faces, as the camera has it: away from it, if the last is more than 0.
    pub fn faces(&self) -> V3 {
        let n = unit(cross(self.x, self.y));
        self.eye.axes.map(|a| dot(a, n))
    }

    /// Its own right and down, as the camera has them, each one long.
    pub fn sides(&self) -> (V3, V3) {
        let of = |v: V3| {
            let v = unit(v);
            self.eye.axes.map(|a| dot(a, v))
        };
        (of(self.x), of(self.y))
    }

    /// The nine numbers that take a place in the picture back to one on it: (a x + b y + c, d x + e y + f) over (g x + h y + i).
    pub fn back(&self) -> [f32; 9] {
        let (o, x, y) = (self.eye.sees(self.at), self.eye.axes.map(|a| dot(a, self.x)), self.eye.axes.map(|a| dot(a, self.y)));
        // A ray through the picture at (u, v) meets the plane where M (s, t, 1) = k (u, v, 1): so (s, t, 1) goes as M's inverse of it.
        let z = self.eye.zoom;
        let m = [x[0] * z, y[0] * z, o[0] * z, x[1] * z, y[1] * z, o[1] * z, x[2], y[2], o[2]];
        let c = |a: usize, b: usize, c: usize, d: usize| m[a] * m[d] - m[b] * m[c];
        let i = [c(4, 5, 7, 8), -c(1, 2, 7, 8), c(1, 2, 4, 5), -c(3, 5, 6, 8), c(0, 2, 6, 8), -c(0, 2, 3, 5), c(3, 4, 6, 7), -c(0, 1, 6, 7), c(0, 1, 3, 4)];
        let (mx, my) = self.eye.middle;
        [i[0], i[1], i[2] - i[0] * mx - i[1] * my, i[3], i[4], i[5] - i[3] * mx - i[4] * my, i[6], i[7], i[8] - i[6] * mx - i[7] * my]
    }
}

impl Place for Card {
    fn at(&self, p: P) -> P {
        self.eye.shown(self.eye.sees(self.place(p)))
    }

    fn run(&self, run: &[P], out: &mut Vec<P>) {
        self.eye.run(run.iter().map(|p| self.place(*p)), out);
    }
}

/// Where a fill's added up: for each pixel, how much what's left of it changes there.
pub(super) struct Ink {
    w: usize,
    h: usize,
    sums: Vec<f32>,
    /// The first and last of each row's that anything was added to, and the rows there are.
    rows: Vec<(u32, u32)>,
    top: usize,
    bottom: usize,
    cover: Vec<f32>,
    run: Vec<P>,
}

impl Ink {
    pub fn new(w: usize, h: usize) -> Ink {
        Ink { w, h, sums: vec![0.0; (w + 2) * h], rows: vec![(u32::MAX, 0); h], top: h, bottom: 0, cover: vec![0.0; w + 2], run: Vec::new() }
    }

    /// `path`, put by `m` and `k` pixels a unit, `share` of it.
    pub fn add(&mut self, path: &Path, m: &impl Place, k: f32, share: f32) {
        let mut run = std::mem::take(&mut self.run);
        for r in &path.runs {
            run.clear();
            m.run(r, &mut run);
            self.points(&run, k, share);
        }
        self.run = run;
    }

    pub fn points(&mut self, run: &[P], k: f32, share: f32) {
        let Some(last) = run.last() else { return };
        let mut a = (last.0 * k, last.1 * k);
        for p in run {
            let b = (p.0 * k, p.1 * k);
            self.edge(a, b, share);
            a = b;
        }
    }

    fn edge(&mut self, a: P, b: P, share: f32) {
        if a.1 == b.1 || !(a.0 + a.1 + b.0 + b.1).is_finite() {
            return;
        }
        let (way, a, b) = if a.1 < b.1 { (share, a, b) } else { (-share, b, a) };
        if b.1 <= 0.0 || a.1 >= self.h as f32 {
            return;
        }
        let slope = (b.0 - a.0) / (b.1 - a.1);
        let mut x = if a.1 < 0.0 { a.0 - a.1 * slope } else { a.0 };
        let (from, to) = (a.1.max(0.0) as usize, (b.1.ceil() as usize).min(self.h));
        self.top = self.top.min(from);
        self.bottom = self.bottom.max(to);
        let most = self.w as f32;
        for y in from..to {
            let line = y * (self.w + 2);
            let down = (y as f32 + 1.0).min(b.1) - (y as f32).max(a.1);
            let next = x + slope * down;
            let d = way * down;
            // What's off either side counts for all that's right of it.
            let (l, r) = if x < next { (x, next) } else { (next, x) };
            let (l, r) = (l.clamp(0.0, most), r.clamp(0.0, most));
            x = next;
            let (first, end) = (l as usize, r.ceil() as usize);
            let row = &mut self.rows[y];
            *row = (row.0.min(first as u32), row.1.max(end.max(first + 1) as u32));
            let sums = &mut self.sums[line..line + self.w + 2];
            if end <= first + 1 {
                let mid = 0.5 * (l + r) - first as f32;
                sums[first] += d - d * mid;
                sums[first + 1] += d * mid;
            } else {
                let s = 1.0 / (r - l);
                let l0 = l - first as f32;
                let a0 = 0.5 * s * (1.0 - l0) * (1.0 - l0);
                let r1 = r - end as f32 + 1.0;
                let am = 0.5 * s * r1 * r1;
                sums[first] += d * a0;
                if end == first + 2 {
                    sums[first + 1] += d * (1.0 - a0 - am);
                } else {
                    let a1 = s * (1.5 - l0);
                    sums[first + 1] += d * (a1 - a0);
                    for v in &mut sums[first + 2..end - 1] {
                        *v += d * s;
                    }
                    let a2 = a1 + (end - first - 3) as f32 * s;
                    sums[end - 1] += d * (1.0 - a2 - am);
                }
                sums[end] += d * am;
            }
        }
    }

    /// What's been added, laid: each row's cover, from which pixel on; and cleared for the next.
    pub fn lay(&mut self, mut row: impl FnMut(usize, usize, &[f32])) {
        for y in self.top..self.bottom {
            let (first, last) = std::mem::replace(&mut self.rows[y], (u32::MAX, 0));
            if first > last {
                continue;
            }
            let (first, last) = (first as usize, (last as usize + 1).min(self.w + 2));
            let sums = &mut self.sums[y * (self.w + 2)..][first..last];
            let mut sum = 0.0;
            for (c, s) in self.cover.iter_mut().zip(sums.iter_mut()) {
                sum += std::mem::take(s);
                *c = sum.abs().min(1.0);
            }
            let end = last.min(self.w);
            if first < end {
                row(y, first, &self.cover[..end - first]);
            }
        }
        (self.top, self.bottom) = (self.h, 0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn laid(path: &Path, w: usize, h: usize) -> Vec<f32> {
        let mut ink = Ink::new(w, h);
        ink.add(path, &Map::ID, 1.0, 1.0);
        let mut out = vec![0.0; w * h];
        ink.lay(|y, x, cover| out[y * w + x..][..cover.len()].copy_from_slice(cover));
        assert!(ink.sums.iter().all(|s| *s == 0.0), "it's left clean");
        out
    }

    #[test]
    fn a_shape_covers_as_much_as_it_is_big() {
        for (what, path, area) in [
            ("a box", Path::rect(2.25, 3.5, 10.5, 4.25), 10.5 * 4.25),
            ("a circle", Path::sided((20.0, 20.0), 11.3, 200, 0.0), std::f32::consts::PI * 11.3 * 11.3),
            ("a ring", Path::ring((20.0, 20.0), 12.0, 3.0, 0.0, std::f32::consts::TAU), std::f32::consts::TAU * 12.0 * 3.0),
            ("a slanted line", Path::ribbon(&[(4.0, 5.0), (33.0, 29.0)], |_| 1.5), (29.0f32).hypot(24.0) * 1.5),
        ] {
            let sum: f32 = laid(&path, 40, 40).iter().sum();
            assert!((sum - area).abs() < area * 0.012, "{what}: {sum} for {area}");
        }
    }

    #[test]
    fn what_hangs_off_the_edge_is_cut_there() {
        let sum: f32 = laid(&Path::rect(-30.0, -10.0, 50.0, 100.0), 40, 40).iter().sum();
        assert!((sum - 800.0).abs() < 0.5, "{sum}");
        let sum: f32 = laid(&Path::rect(30.0, 10.0, 500.0, 10.0), 40, 40).iter().sum();
        assert!((sum - 100.0).abs() < 0.5, "{sum}");
    }

    #[test]
    fn a_place_on_a_card_comes_back_from_the_picture() {
        let eye = Eye::new([30.0, -80.0, -500.0], [0.0, 10.0, 0.0], 0.2, 640.0, (320.0, 240.0));
        let card = eye.card([40.0, 20.0, 60.0], [0.3, -0.6, 0.1], 1.4);
        let b = card.back();
        for p in [(0.0, 0.0), (50.0, -20.0), (-70.0, 33.0)] {
            let (x, y) = card.at(p);
            let k = b[6] * x + b[7] * y + b[8];
            let back = ((b[0] * x + b[1] * y + b[2]) / k, (b[3] * x + b[4] * y + b[5]) / k);
            assert!((back.0 - p.0).abs() < 0.05 && (back.1 - p.1).abs() < 0.05, "{p:?} came back as {back:?}");
        }
    }
}
