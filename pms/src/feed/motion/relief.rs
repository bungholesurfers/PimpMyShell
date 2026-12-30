//! Words and shapes with a depth: stood up in a room, their edges beveled, and lit by what's round them, as chrome and gold and candy paint are:
//! by nothing but its reflection. What's round them is a small picture of every way a surface can face (`Finish`), so that a thing that turns
//! has its lights run along it, and costs a look in a table for each pixel.

use std::f32::consts::FRAC_PI_2;

use super::ease::smooth;
use super::ink::{Card, Eye, Path, Place, V3, turned, unit};
use super::{How, Stage, lay};
use crate::feed::pic::{Rgb, mix};
use crate::feed::shape::{Map, P};

/// A shape with a bevel: its outline, and which way its front faces at each place on it.
pub(crate) struct Relief {
    path: Path,
    /// Its box, in its own units, and how many of the map's points a unit is.
    x: f32,
    y: f32,
    k: f32,
    w: usize,
    h: usize,
    /// Which way it faces there, right and down, and how far in from its edge it is, in parts of the bevel: 1 on its flat.
    faces: Vec<[f32; 3]>,
    /// Its edges, for its sides: two ends, and which way the side between them faces.
    edges: Vec<(P, P, P)>,
}

/// A place on something's front, for its skin to say the color of.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Spot {
    /// Where on it, in its own units.
    pub u: f32,
    pub v: f32,
    /// Which way it faces, as the camera has it: right, down, and away (towards the camera is less than 0).
    pub n: V3,
    /// How far in from its edge, in parts of the bevel, to 1.
    pub deep: f32,
}

impl Relief {
    /// `path` with a bevel `bevel` of its units wide, as fine as `k` points a unit.
    pub fn new(path: Path, bevel: f32, k: f32) -> Relief {
        let [l, t, r, b] = path.bounds();
        let pad = 2.0 / k;
        let (x, y) = (l - pad, t - pad);
        let (w, h) = ((((r - l + 2.0 * pad) * k).ceil() as usize).max(1), (((b - t + 2.0 * pad) * k).ceil() as usize).max(1));
        // How near each point is to an edge, and which way that is: asked only of the edges near enough.
        let mut near = vec![(f32::MAX, 0.0f32, 0.0f32); w * h];
        let mut edges = Vec::new();
        for run in &path.runs {
            for i in 0..run.len() {
                let (a, c) = (run[i], run[(i + 1) % run.len()]);
                let (dx, dy) = (c.0 - a.0, c.1 - a.1);
                let l = dx.hypot(dy);
                if l < 1e-5 {
                    continue;
                }
                edges.push((a, c, (dy / l, -dx / l)));
                let span = |lo: f32, hi: f32, from: f32, n: usize| ((((lo - bevel - from) * k).floor().max(0.0)) as usize, ((((hi + bevel - from) * k).ceil().max(0.0)) as usize).min(n));
                let (x0, x1) = span(a.0.min(c.0), a.0.max(c.0), x, w);
                let (y0, y1) = span(a.1.min(c.1), a.1.max(c.1), y, h);
                for py in y0..y1 {
                    for px in x0..x1 {
                        let p = (x + (px as f32 + 0.5) / k, y + (py as f32 + 0.5) / k);
                        let s = (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / (l * l)).clamp(0.0, 1.0);
                        let to = (a.0 + dx * s - p.0, a.1 + dy * s - p.1);
                        let far = to.0.hypot(to.1);
                        let was = &mut near[py * w + px];
                        if far < was.0 {
                            *was = (far, to.0, to.1);
                        }
                    }
                }
            }
        }
        // Rounded: steepest at the edge, flat where it meets the front.
        let faces = near
            .iter()
            .map(|&(far, dx, dy)| {
                if far >= bevel {
                    return [0.0, 0.0, 1.0];
                }
                let deep = far / bevel;
                let tilt = ((1.0 - deep) * FRAC_PI_2 * 0.72).sin();
                let l = far.max(1e-6);
                [dx / l * tilt, dy / l * tilt, deep]
            })
            .collect();
        // Which side of an edge is out depends on which way round its run goes; the whole path's the same way.
        let area: f32 = path.runs.iter().map(|run| (0..run.len()).map(|i| (run[i], run[(i + 1) % run.len()])).map(|(a, b)| a.0 * b.1 - b.0 * a.1).sum::<f32>()).sum();
        if area < 0.0 {
            edges.iter_mut().for_each(|(_, _, n)| *n = (-n.0, -n.1));
        }
        Relief { path, x, y, k, w, h, faces, edges }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    fn at(&self, u: f32, v: f32) -> [f32; 3] {
        let (x, y) = (((u - self.x) * self.k - 0.5).clamp(0.0, self.w as f32 - 1.001), ((v - self.y) * self.k - 0.5).clamp(0.0, self.h as f32 - 1.001));
        let (ix, iy) = (x as usize, y as usize);
        let (fx, fy) = (x - ix as f32, y - iy as f32);
        let at = iy * self.w + ix;
        let (right, below) = (usize::from(ix + 1 < self.w), if iy + 1 < self.h { self.w } else { 0 });
        let (a, b, c, d) = (&self.faces[at], &self.faces[at + right], &self.faces[at + below], &self.faces[at + below + right]);
        std::array::from_fn(|i| {
            let top = a[i] + (b[i] - a[i]) * fx;
            top + (c[i] + (d[i] - c[i]) * fx - top) * fy
        })
    }
}

/// How something's finished: what it's like facing each way, from up and to the left to down and to the right.
pub(crate) struct Finish(Vec<Rgb>);

const WAYS: usize = 128;

impl Finish {
    /// `of` each way it can face: right and down, each -1 to 1.
    pub fn new(of: impl Fn(f32, f32) -> Rgb) -> Finish {
        Finish((0..WAYS * WAYS).map(|i| of((i % WAYS) as f32 / (WAYS - 1) as f32 * 2.0 - 1.0, (i / WAYS) as f32 / (WAYS - 1) as f32 * 2.0 - 1.0)).collect())
    }

    /// Chrome, as an airbrush had it: the sky going pale to the horizon, a hard line, and the desert under it.
    pub fn chrome() -> Finish {
        Finish::of_metal(&[(0.0, [14, 24, 62]), (0.22, [58, 104, 178]), (0.44, [214, 234, 252]), (0.495, [255, 255, 255]), (0.51, [40, 28, 34]), (0.60, [92, 66, 58]), (0.80, [214, 186, 150]), (1.0, [255, 250, 236])])
    }

    /// A metal, from what it's like facing up to facing down; with a window's light in its shoulder.
    pub fn of_metal(stops: &'static [(f32, Rgb)]) -> Finish {
        Finish::new(|x, y| {
            // The horizon isn't quite level: it's bent round, as in a spoon.
            let k = (y * 0.5 + 0.5 + x * x * 0.05 * y.signum()).clamp(0.0, 1.0);
            let c = super::along(stops, k);
            let lamp = 1.0 - ((x + 0.42) / 0.26).hypot((y + 0.55) / 0.13).min(1.0);
            mix(c, [255, 255, 255], smooth(lamp * 1.6) * 0.9)
        })
    }

    /// Candy: a color deep under a clear coat, darkest where it faces away, with a hard light in it above and a soft one below.
    pub fn candy(c: Rgb) -> Finish {
        Finish::new(move |x, y| {
            let away = (x * x + y * y).sqrt().min(1.0);
            let base = mix(super::lit(c, 0.10), super::lit(c, -0.72), away * away);
            let up = mix(base, super::lit(c, 0.35), ((y - 0.2) / 0.8).clamp(0.0, 1.0) * 0.55);
            let band = smooth(1.0 - ((y + 0.52) / 0.17).abs()) * smooth(1.35 - x.abs() * 1.3);
            let dot = smooth(1.0 - (x + 0.45).hypot(y + 0.40) / 0.22);
            mix(up, [255, 255, 255], (band * 0.85 + dot).min(1.0))
        })
    }

    #[inline]
    pub fn facing(&self, x: f32, y: f32) -> Rgb {
        let at = |v: f32| ((v.clamp(-1.0, 1.0) * 0.5 + 0.5) * (WAYS - 1) as f32 + 0.5) as usize;
        self.0[at(y) * WAYS + at(x)]
    }

    /// At a place on something's front. A flat front faces one way all over, and would be all one color: so what's seen in it goes by where on
    /// the picture it is as well, as it does for an eye that's near.
    #[inline]
    pub fn at(&self, s: &Spot) -> Rgb {
        self.facing(s.n[0] + s.u * 0.22, s.n[1] + s.v * 0.22)
    }
}

impl Stage {
    /// `r`, its front `at` where the card is and `deep` of its own units through; its front's skin, and its sides' finish.
    pub fn stand(&mut self, r: &Relief, eye: &Eye, (at, turn, scale): (V3, V3, f32), deep: f32, side: &Finish, skin: impl Fn(&Spot) -> Rgb) {
        let front = eye.card(at, turn, scale);
        let through = turned([0.0, 0.0, deep * scale], turn);
        let back = eye.card([at[0] + through[0], at[1] + through[1], at[2] + through[2]], turn, scale);
        self.sides(r, &front, &back, side);
        self.front(r, &front, skin);
    }

    /// The sides of what's between two cards: those that face us, the furthest first.
    fn sides(&mut self, r: &Relief, front: &Card, back: &Card, finish: &Finish) {
        let (right, down) = front.sides();
        let mut all: Vec<(f32, [P; 4], Rgb)> = Vec::with_capacity(r.edges.len());
        for (a, b, n) in &r.edges {
            let four = [front.at(*a), front.at(*b), back.at(*b), back.at(*a)];
            // Which way round it's seen says whether it faces us; which way out is, the run it's on does.
            let area: f32 = (0..4).map(|i| (four[i], four[(i + 1) % 4])).map(|(p, q)| p.0 * q.1 - q.0 * p.1).sum();
            if !area.is_finite() || area.abs() < 1e-3 {
                continue;
            }
            let way: V3 = std::array::from_fn(|i| right[i] * n.0 + down[i] * n.1);
            let mid = front.place(((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0));
            // A side that faces away from the eye is behind the rest of it.
            let seen = front_eye(front, mid);
            if way[0] * seen[0] + way[1] * seen[1] + way[2] * seen[2] >= 0.0 {
                continue;
            }
            let k = 0.72 + 0.28 * (1.0 - n.1.abs());
            all.push((seen[2], four, finish.facing(way[0] * 0.95, way[1] * 0.95).map(|v| (f32::from(v) * k) as u8)));
        }
        all.sort_by(|a, b| b.0.total_cmp(&a.0));
        // Under them all, so that nothing shows between one and the next.
        for (_, four, _) in &all {
            self.ink.points(four, self.k, area_sign(four));
        }
        if let Some(c) = all.get(all.len() / 2).map(|(_, _, c)| *c) {
            self.inked(super::lit(c, -0.35).into());
        }
        for (_, four, c) in &all {
            self.fill(&Path::of(four.to_vec()), &Map::ID, *c);
        }
    }

    /// Its front, on the card.
    fn front(&mut self, r: &Relief, card: &Card, skin: impl Fn(&Spot) -> Rgb) {
        let b = card.back();
        let (right, down) = card.sides();
        let ahead = card.faces();
        // Its front faces the eye, whichever way round its own right and down are.
        let ahead = if ahead[2] > 0.0 { ahead.map(|v| -v) } else { ahead };
        let (wide, k, px) = (self.w, 1.0 / self.k, &mut self.px);
        self.ink.add(&r.path, card, self.k, 1.0);
        self.ink.lay(|row, x0, cover| {
            let (x, y) = ((x0 as f32 + 0.5) * k, (row as f32 + 0.5) * k);
            let (mut p, mut q, mut d) = (b[0] * x + b[1] * y + b[2], b[3] * x + b[4] * y + b[5], b[6] * x + b[7] * y + b[8]);
            for (out, cover) in px[row * wide + x0..].iter_mut().zip(cover) {
                if *cover > 0.002 {
                    let over = 1.0 / d;
                    let (u, v) = (p * over, q * over);
                    let [nx, ny, deep] = r.at(u, v);
                    let nz = (1.0 - nx * nx - ny * ny).max(0.0).sqrt();
                    let n = std::array::from_fn(|i| right[i] * nx + down[i] * ny + ahead[i] * nz);
                    let [cr, cg, cb] = skin(&Spot { u, v, n, deep });
                    lay(out, [cb, cg, cr, 255], (cover * 256.0 + 0.5) as i32, How::Over);
                }
                (p, q, d) = (p + b[0] * k, q + b[3] * k, d + b[6] * k);
            }
        });
    }
}

fn area_sign(four: &[P; 4]) -> f32 {
    let area: f32 = (0..4).map(|i| (four[i], four[(i + 1) % 4])).map(|(p, q)| p.0 * q.1 - q.0 * p.1).sum();
    if area < 0.0 { -1.0 } else { 1.0 }
}

/// From the eye to `at`, as the eye has it.
fn front_eye(card: &Card, at: V3) -> V3 {
    unit(card.eye().sees(at))
}
