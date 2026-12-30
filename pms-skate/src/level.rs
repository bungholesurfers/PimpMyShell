//! What there is to skate: the ground, the pieces on it, and the edges that can be ground.
//!
//! - **A piece** is an outline seen from the side (`Outline`: straight bits and arcs, from where it leaves the ground to where it
//!   comes back to it), pulled out sideways (a ramp, a ledge, a half pipe) or swung round a corner (a bowl's). How far any point
//!   is from it, and which way its surface faces there, is worked out exactly, never from flat facets: a wheel on a transition
//!   feels a curve.
//! - **An edge** (`Rail`) is a straight stretch that a board grinds: a rail's, a ledge's, a ramp's coping. One can go on into
//!   another at its end.
//! - **A lip** is a ramp's top where it's so steep that whoever leaves it goes straight up and comes back down into it: where a
//!   skate game's vert begins.
//!
//! Whoever draws the level makes its picture from the same pieces (`Piece::outline`), so what's seen and what's skated can't
//! disagree.

use std::f32::consts::{FRAC_PI_2, PI};

use crate::math::{V3, add, cross, dot, flat, len, mul, norm_or, on, sub};

/// Which way a heading goes over the ground: nought is toward +x, a quarter turn toward -z.
pub fn way(h: f32) -> V3 {
    [h.cos(), 0.0, -h.sin()]
}

/// The heading of a way over the ground.
pub fn heading(v: V3) -> f32 {
    (-v[2]).atan2(v[0])
}

// --- Outlines -------------------------------------------------------------------------------------------------------------------

/// A bit of an outline, gone along with the outside (the air) on its left: straight from one point to another; or round a middle,
/// from one angle to another (measured from straight down, growing toward +x: a quarter pipe's foot is at 0, its lip at a quarter
/// turn), hollow (a transition) or full (the top of a roll-in).
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Bit {
    Line([f32; 2], [f32; 2]),
    Arc { mid: [f32; 2], r: f32, from: f32, to: f32, hollow: bool },
}

impl Bit {
    fn at_angle(mid: [f32; 2], r: f32, a: f32) -> [f32; 2] {
        [mid[0] + r * a.sin(), mid[1] - r * a.cos()]
    }

    pub fn start(&self) -> [f32; 2] {
        match *self {
            Bit::Line(a, _) => a,
            Bit::Arc { mid, r, from, .. } => Bit::at_angle(mid, r, from),
        }
    }

    pub fn end(&self) -> [f32; 2] {
        match *self {
            Bit::Line(_, b) => b,
            Bit::Arc { mid, r, to, .. } => Bit::at_angle(mid, r, to),
        }
    }

    pub fn long(&self) -> f32 {
        match *self {
            Bit::Line(a, b) => (b[0] - a[0]).hypot(b[1] - a[1]),
            Bit::Arc { r, from, to, .. } => r * (to - from).abs(),
        }
    }

    /// The nearest point of it to `p`, and which way it faces there.
    fn nearest(&self, p: [f32; 2]) -> ([f32; 2], [f32; 2]) {
        match *self {
            Bit::Line(a, b) => {
                let d = [b[0] - a[0], b[1] - a[1]];
                let l2 = d[0] * d[0] + d[1] * d[1];
                let t = if l2 > 0.0 { (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / l2).clamp(0.0, 1.0) } else { 0.0 };
                let l = l2.sqrt().max(1e-9);
                ([a[0] + d[0] * t, a[1] + d[1] * t], [-d[1] / l, d[0] / l])
            }
            Bit::Arc { mid, r, from, to, hollow } => {
                let v = [p[0] - mid[0], p[1] - mid[1]];
                let (lo, hi) = (from.min(to), from.max(to));
                // Its angle from straight down, brought next to the arc's own.
                let middle = (lo + hi) / 2.0;
                let a = middle + crate::math::near(v[0].atan2(-v[1]) - middle);
                let a = a.clamp(lo, hi);
                let out = [a.sin(), -a.cos()];
                let n = if hollow { [-out[0], -out[1]] } else { out };
                ([mid[0] + r * out[0], mid[1] + r * out[1]], n)
            }
        }
    }

    /// How high it is at `x`, if it goes over it (the higher, if twice).
    fn top(&self, x: f32) -> Option<f32> {
        match *self {
            Bit::Line(a, b) => {
                let (lo, hi) = (a[0].min(b[0]), a[0].max(b[0]));
                if x < lo || x > hi {
                    return None;
                }
                Some(if hi - lo < 1e-6 { a[1].max(b[1]) } else { a[1] + (b[1] - a[1]) * (x - a[0]) / (b[0] - a[0]) })
            }
            Bit::Arc { mid, r, hollow, .. } => {
                let (lo, hi) = (self.start()[0].min(self.end()[0]), self.start()[0].max(self.end()[0]));
                if x < lo || x > hi {
                    return None;
                }
                let up = (r * r - (x - mid[0]).powi(2)).max(0.0).sqrt();
                Some(if hollow { mid[1] - up } else { mid[1] + up })
            }
        }
    }
}

/// A piece from the side: its bits one after another, from the ground at its near end (the smaller x) to the ground at its far one.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Outline(pub Vec<Bit>);

impl Outline {
    /// A quarter pipe: its foot at 0, round a curve of `r` through `turn` (a quarter turn, for vert), `up` straight on from there
    /// (a vert's last half meter), a deck `deck` deep, and straight down behind.
    pub fn quarter(r: f32, turn: f32, up: f32, deck: f32) -> Outline {
        let arc = Bit::Arc { mid: [0.0, r], r, from: 0.0, to: turn, hollow: true };
        let mut bits = vec![arc];
        let mut lip = arc.end();
        if up > 0.0 {
            let top = [lip[0] + up * turn.cos(), lip[1] + up * turn.sin()];
            bits.push(Bit::Line(lip, top));
            lip = top;
        }
        let back = lip[0] + deck;
        bits.extend([Bit::Line(lip, [back, lip[1]]), Bit::Line([back, lip[1]], [back, 0.0])]);
        Outline(bits)
    }

    /// Two quarter pipes back to back, each `up` straight on from its curve, with a deck between, `deck` across (nought: a spine).
    pub fn spine(r: f32, turn: f32, up: f32, deck: f32) -> Outline {
        let one = Bit::Arc { mid: [0.0, r], r, from: 0.0, to: turn, hollow: true };
        let end = one.end();
        let lip = [end[0] + up * turn.cos(), end[1] + up * turn.sin()];
        let far = 2.0 * lip[0] + deck;
        let bits = [
            one,
            Bit::Line(end, lip),
            Bit::Line(lip, [lip[0] + deck, lip[1]]),
            Bit::Line([lip[0] + deck, lip[1]], [far - end[0], end[1]]),
            Bit::Arc { mid: [far, r], r, from: -turn, to: 0.0, hollow: true },
        ];
        Outline(bits.into_iter().filter(|b| b.long() > 1e-4).collect())
    }

    /// Straight up a bank `up` long over the ground and `high` high, along a top `top` long, and down one `down` long (nought: a
    /// drop).
    pub fn banks(up: f32, top: f32, down: f32, high: f32) -> Outline {
        let (a, b) = ([up, high], [up + top, high]);
        Outline([Bit::Line([0.0, 0.0], a), Bit::Line(a, b), Bit::Line(b, [up + top + down, 0.0])].into_iter().filter(|b| b.long() > 1e-4).collect())
    }

    /// A box: straight up, along, and straight down.
    pub fn block(long: f32, high: f32) -> Outline {
        Outline::banks(0.0, long, 0.0, high)
    }

    /// A pyramid's corner, swung round nothing (`Sweep::Round` of no radius): its top `high` at the middle, down a bank `run` long.
    pub fn hip(run: f32, high: f32) -> Outline {
        Outline(vec![Bit::Line([0.0, high], [run, 0.0])])
    }

    /// A slope's ledge: `over` higher than a slope `run` long that comes down from `high` to nothing, and `on` further along the top.
    pub fn hubba(run: f32, high: f32, over: f32, on: f32) -> Outline {
        Outline(vec![Bit::Line([0.0, 0.0], [0.0, over]), Bit::Line([0.0, over], [run, high + over]), Bit::Line([run, high + over], [run + on, high + over]), Bit::Line([run + on, high + over], [run + on, 0.0])])
    }

    /// A kicker: round a curve of `r` through `turn`, and a drop.
    pub fn kicker(r: f32, turn: f32) -> Outline {
        let arc = Bit::Arc { mid: [0.0, r], r, from: 0.0, to: turn, hollow: true };
        let lip = arc.end();
        Outline(vec![arc, Bit::Line(lip, [lip[0], 0.0])])
    }

    pub fn long(&self) -> f32 {
        self.0.last().map_or(0.0, |b| b.end()[0])
    }

    pub fn high(&self) -> f32 {
        self.0.iter().flat_map(|b| [b.start()[1], b.end()[1]]).fold(0.0, f32::max)
    }

    /// How high its top is at `x`: nothing off its ends.
    pub fn top(&self, x: f32) -> Option<f32> {
        self.0.iter().filter_map(|b| b.top(x)).reduce(f32::max)
    }

    /// The nearest point of its surface to `p`, and how far that is.
    fn nearest(&self, p: [f32; 2]) -> ([f32; 2], f32) {
        self.0.iter().map(|b| b.nearest(p).0).map(|q| (q, (p[0] - q[0]).hypot(p[1] - q[1]))).min_by(|a, b| a.1.total_cmp(&b.1)).unwrap_or((p, 0.0))
    }

    /// How far `p` is from its surface (under it, less than nothing), and which way the surface faces at the nearest of it.
    fn apart(&self, p: [f32; 2]) -> (f32, [f32; 2]) {
        let under = p[1] < 0.0 || self.top(p[0]).is_some_and(|t| p[1] < t);
        let mut best = (f32::MAX, [0.0, 1.0]);
        for b in &self.0 {
            let (q, n) = b.nearest(p);
            let v = [p[0] - q[0], p[1] - q[1]];
            let d = (v[0] * v[0] + v[1] * v[1]).sqrt();
            // At a corner two bits are as near: the one that faces `p` more, so that what's over a deck's edge is over the deck.
            let better = d < best.0 - 1e-5 || (d < best.0 + 1e-5 && v[0] * n[0] + v[1] * n[1] > v[0] * best.1[0] + v[1] * best.1[1]);
            if better {
                best = (d, n);
            }
        }
        (if under { -best.0 } else { best.0 }, best.1)
    }

    /// Its points, for drawing: a curve in steps of `step` radians or less, with which bit each begins.
    pub fn points(&self, step: f32) -> Vec<([f32; 2], usize)> {
        let mut out = Vec::new();
        for (i, b) in self.0.iter().enumerate() {
            match *b {
                Bit::Line(a, _) => out.push((a, i)),
                Bit::Arc { mid, r, from, to, .. } => {
                    let n = ((to - from).abs() / step).ceil().max(1.0) as usize;
                    out.extend((0..n).map(|k| (Bit::at_angle(mid, r, from + (to - from) * k as f32 / n as f32), i)));
                }
            }
        }
        if let Some(b) = self.0.last() {
            out.push((b.end(), self.0.len()));
        }
        out
    }
}

// --- Pieces ---------------------------------------------------------------------------------------------------------------------

/// How an outline becomes a solid thing.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Sweep {
    /// Pulled out sideways, this far either side.
    Straight { half: f32 },
    /// Swung round a corner: about a middle this far before the outline's foot, through this much of a turn either side of the way
    /// it faces. (The inside of a bowl's corner, the foot being a curve of that radius round the middle.)
    Round { r: f32, half: f32 },
}

/// What it is to ride.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// A ramp, a bank, a deck.
    Ramp,
    /// Something to grind along the edges of, or manual across the top of.
    Block,
    /// Steps, ridden as the slope they're cut from.
    Stairs,
    /// A wall, to ride along or bounce off.
    Wall,
    /// Something in the way that isn't for skating (a kiosk, a pole): whoever draws the level has its picture already.
    Prop,
}

/// A piece of the level: an outline, put somewhere and turned some way, and swept.
#[derive(Clone, PartialEq, Debug)]
pub struct Piece {
    pub name: &'static str,
    pub kind: Kind,
    pub at: V3,
    pub h: f32,
    pub outline: Outline,
    pub sweep: Sweep,
    /// Its box: its least and greatest corners, for looking past it quickly.
    lo: V3,
    hi: V3,
    /// Which way it goes up, and which way is to its side.
    axes: (V3, V3),
}

impl Piece {
    pub fn new(name: &'static str, kind: Kind, at: V3, h: f32, outline: Outline, sweep: Sweep) -> Piece {
        let x = way(h);
        let mut p = Piece { name, kind, at, h, outline, sweep, lo: [0.0; 3], hi: [0.0; 3], axes: (x, [-x[2], 0.0, x[0]]) };
        let (long, high) = (p.outline.long(), p.outline.high());
        let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
        let mut take = |q: V3| {
            for k in 0..3 {
                (lo[k], hi[k]) = (lo[k].min(q[k]), hi[k].max(q[k]));
            }
        };
        match sweep {
            Sweep::Straight { half } => {
                for x in [0.0, long] {
                    for z in [-half, half] {
                        take(p.out([x, 0.0, z]));
                        take(p.out([x, high, z]));
                    }
                }
            }
            Sweep::Round { r, half } => {
                for k in 0..=16 {
                    let a = half * (k as f32 / 8.0 - 1.0);
                    for x in [0.0, long] {
                        let q = [(r + x) * a.cos() - r, 0.0, (r + x) * a.sin()];
                        take(p.out(q));
                        take(p.out([q[0], high, q[2]]));
                    }
                }
            }
        }
        (p.lo, p.hi) = (lo, hi);
        p
    }

    pub fn wide(name: &'static str, kind: Kind, at: V3, h: f32, outline: Outline, half: f32) -> Piece {
        Piece::new(name, kind, at, h, outline, Sweep::Straight { half })
    }

    /// A point of its own space (along its outline, up, across) in the world; and a direction.
    pub fn out(&self, p: V3) -> V3 {
        add(self.at, self.out_way(p))
    }

    pub fn out_way(&self, v: V3) -> V3 {
        let (x, z) = self.axes;
        [x[0] * v[0] + z[0] * v[2], v[1], x[2] * v[0] + z[2] * v[2]]
    }

    /// A point of the world in its own space.
    pub fn own(&self, p: V3) -> V3 {
        let d = sub(p, self.at);
        let (x, z) = self.axes;
        [dot(d, x), d[1], dot(d, z)]
    }

    /// How far its box is from `p`.
    fn box_apart(&self, p: V3) -> f32 {
        let d: V3 = std::array::from_fn(|k| (self.lo[k] - p[k]).max(p[k] - self.hi[k]).max(0.0));
        len(d)
    }

    /// How far `p` is from it (inside it, less than nothing), and which way its surface faces at the nearest of it.
    pub fn apart(&self, p: V3) -> (f32, V3) {
        let q = self.own(p);
        // Along its outline from the foot, how far past its side (less than nothing, between them), and those two ways there.
        let (along, side, out, beside) = match self.sweep {
            Sweep::Straight { half } => (q[0], q[2].abs() - half, [1.0, 0.0], [0.0, q[2].signum()]),
            Sweep::Round { r, half } => {
                let (x, z) = (q[0] + r, q[2]);
                let a = z.atan2(x);
                let a0 = a.clamp(-half, half);
                let (out, round) = ([a0.cos(), a0.sin()], [-a0.sin() * a.signum(), a0.cos() * a.signum()]);
                if a.abs() <= half { (x.hypot(z) - r, (a.abs() - half) * x.hypot(z), out, round) } else { (x * out[0] + z * out[1] - r, x * round[0] + z * round[1], out, round) }
            }
        };
        let (d, n) = self.outline.apart([along, q[1]]);
        let world = |n: [f32; 2], s: f32| self.out_way([n[0] * out[0] + s * beside[0], n[1], n[0] * out[1] + s * beside[1]]);
        if side <= 0.0 && (d >= 0.0 || d >= side) {
            return (d, world(n, 0.0));
        }
        if d <= 0.0 {
            // Beside it, or inside and nearer its side than its top.
            return (side, world([0.0, 0.0], 1.0));
        }
        let far = d.hypot(side);
        // Past its side and over its top at once: the way there from the corner between, which isn't quite the top's own.
        let (q2, _) = self.outline.nearest([along, q[1]]);
        let up = [along - q2[0], q[1] - q2[1]];
        (far, world([up[0] / far, up[1] / far], side / far))
    }
}

// --- Edges ----------------------------------------------------------------------------------------------------------------------

/// What an edge is of.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Of {
    Rail,
    Ledge,
    Coping,
}

/// An edge that can be ground: from here to there. Whatever it's the edge of is on the side `in_` points away from (a ledge's
/// open side; a coping's pipe; nothing for a rail, which is open both sides).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Rail {
    pub a: V3,
    pub b: V3,
    pub of: Of,
    pub open: Option<V3>,
    /// The edge it goes on into at its far end, and at its near one.
    pub on: [Option<usize>; 2],
    pub name: &'static str,
}

impl Rail {
    pub fn long(&self) -> f32 {
        len(sub(self.b, self.a))
    }

    pub fn way(&self) -> V3 {
        norm_or(sub(self.b, self.a), [1.0, 0.0, 0.0])
    }

    pub fn at(&self, s: f32) -> V3 {
        on(self.a, self.way(), s)
    }

    /// How far along it the nearest of it to `p` is, and how far off that is.
    pub fn nearest(&self, p: V3) -> (f32, f32) {
        let s = dot(sub(p, self.a), self.way()).clamp(0.0, self.long());
        (s, len(sub(p, self.at(s))))
    }
}

/// A vert ramp's top edge: from here to there, which way the ramp it's the top of is (level, toward its flat), and the next one back to
/// back with it, if there's one to carry over into (a spine).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Lip {
    pub a: V3,
    pub b: V3,
    pub inward: V3,
    pub over: Option<usize>,
    pub piece: usize,
}

impl Lip {
    pub fn long(&self) -> f32 {
        len(sub(self.b, self.a))
    }

    pub fn way(&self) -> V3 {
        norm_or(sub(self.b, self.a), [1.0, 0.0, 0.0])
    }
}

// --- The level ------------------------------------------------------------------------------------------------------------------

/// What a look finds: where, how far along the look, which way the surface faces, and which piece it is (none: the ground).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Hit {
    pub at: V3,
    pub far: f32,
    pub n: V3,
    pub piece: Option<usize>,
}

/// How steep a ramp's top has to be for what leaves it to go up and come back down into it.
const VERT: f32 = 70.0 * PI / 180.0;
/// How near counts as touching.
const TOUCH: f32 = 0.002;

#[derive(Clone, Default, Debug)]
pub struct Level {
    pub pieces: Vec<Piece>,
    pub rails: Vec<Rail>,
    pub lips: Vec<Lip>,
    /// How far it goes: its least and greatest x, and z.
    pub bounds: [f32; 4],
    /// Squares of the ground, `CELL` across, and the pieces near enough each to matter there; and the rails.
    cells: Vec<Vec<u16>>,
    bars: Vec<Vec<u16>>,
    /// How high the highest of a square's pieces is: over that, there's nothing to meet till past them.
    roofs: Vec<f32>,
    across: usize,
}

const CELL: f32 = 4.0;
/// How far past a cell's own square a piece can be and still be looked at from it.
const NEAR: f32 = 2.5;

/// How near a rail somebody can be before they're up against it; and how far over their wheels it is to be in their way: over their
/// board as they jump it, and under their helmet.
const BESIDE: f32 = 0.2;
const IN_THE_WAY: std::ops::Range<f32> = 0.16..1.6;

impl Level {
    pub fn new(bounds: [f32; 4]) -> Level {
        Level { bounds, ..Level::default() }
    }

    /// A piece, and the edges it has: a vert ramp's lip and its coping.
    pub fn put(&mut self, piece: Piece) -> usize {
        let i = self.pieces.len();
        // Where a hollow curve (and any straight on from it) ends in a level top, going up toward it: that's a coping; steep enough, a lip.
        let bits = piece.outline.0.clone();
        let mut tops: Vec<([f32; 2], f32, f32)> = Vec::new();
        for (k, b) in bits.iter().enumerate() {
            let Bit::Arc { from, to, hollow: true, .. } = *b else { continue };
            // Up away from its near end, or down to its far one.
            if to > 0.0 && from >= 0.0 {
                let next = bits.get(k + 1).filter(|n| matches!(n, Bit::Line(a, e) if e[1] > a[1] + 1e-4)).map_or(b.end(), |n| n.end());
                tops.push((next, to, -1.0));
            } else if from < 0.0 && to <= 0.0 {
                let before = k.checked_sub(1).map(|j| bits[j]).filter(|n| matches!(n, Bit::Line(a, e) if a[1] > e[1] + 1e-4)).map_or(b.start(), |n| n.start());
                tops.push((before, -from, 1.0));
            }
        }
        for (top, steep, toward) in tops {
            match piece.sweep {
                Sweep::Straight { half } => {
                    let (a, b) = (piece.out([top[0], top[1], -half]), piece.out([top[0], top[1], half]));
                    let inward = piece.out_way([toward, 0.0, 0.0]);
                    self.rails.push(Rail { a, b, of: Of::Coping, open: Some(inward), on: [None; 2], name: piece.name });
                    if steep >= VERT {
                        self.lips.push(Lip { a, b, inward, over: None, piece: i });
                    }
                }
                Sweep::Round { r, half } => {
                    let n = (half * 2.0 / 0.2).ceil().max(2.0) as usize;
                    let pt = |k: usize| {
                        let a = half * (2.0 * k as f32 / n as f32 - 1.0);
                        piece.out([(r + top[0]) * a.cos() - r, top[1], (r + top[0]) * a.sin()])
                    };
                    for k in 0..n {
                        let m = half * (2.0 * (k as f32 + 0.5) / n as f32 - 1.0);
                        let inward = piece.out_way([toward * m.cos(), 0.0, toward * m.sin()]);
                        self.rails.push(Rail { a: pt(k), b: pt(k + 1), of: Of::Coping, open: Some(inward), on: [None; 2], name: piece.name });
                        if steep >= VERT {
                            self.lips.push(Lip { a: pt(k), b: pt(k + 1), inward, over: None, piece: i });
                        }
                    }
                }
            }
        }
        self.pieces.push(piece);
        i
    }

    /// A rail in the air, from here to there.
    pub fn rail(&mut self, name: &'static str, a: V3, b: V3) {
        self.rails.push(Rail { a, b, of: Of::Rail, open: None, on: [None; 2], name });
    }

    /// A ledge's edge, open on the side `open` points to.
    pub fn edge(&mut self, name: &'static str, a: V3, b: V3, open: V3) {
        self.rails.push(Rail { a, b, of: Of::Ledge, open: Some(open), on: [None; 2], name });
    }

    /// A block's two long edges, to grind: along its sides (across its outline), at its top.
    pub fn ledges(&mut self, piece: usize) {
        let p = &self.pieces[piece];
        let Sweep::Straight { half } = p.sweep else { return };
        let high = p.outline.high();
        let tops: Vec<Bit> = p.outline.0.iter().copied().filter(|b| matches!(b, Bit::Line(a, e) if a[1] == high && e[1] == high)).collect();
        for t in tops {
            let (x0, x1) = (t.start()[0], t.end()[0]);
            for side in [-1.0f32, 1.0] {
                let (a, b) = (p.out([x0, high, side * half]), p.out([x1, high, side * half]));
                self.rails.push(Rail { a, b, of: Of::Ledge, open: Some(p.out_way([0.0, 0.0, side])), on: [None; 2], name: p.name });
            }
        }
    }

    /// Everything in place: which edges go on into which, which lips are back to back, and which pieces are near where.
    pub fn done(mut self) -> Level {
        let ends: Vec<(V3, V3, Of)> = self.rails.iter().map(|r| (r.a, r.b, r.of)).collect();
        for i in 0..self.rails.len() {
            for (k, end) in [(0, ends[i].1), (1, ends[i].0)] {
                let out = if k == 0 { self.rails[i].way() } else { mul(self.rails[i].way(), -1.0) };
                self.rails[i].on[k] = (0..ends.len()).filter(|j| *j != i && ends[*j].2 == ends[i].2).find(|j| {
                    let (a, b, _) = ends[*j];
                    let on_way = |from: V3, to: V3| len(sub(from, end)) < 0.08 && dot(norm_or(sub(to, from), out), out) > 0.5;
                    on_way(a, b) || on_way(b, a)
                });
            }
        }
        let lips = self.lips.clone();
        for (i, l) in self.lips.iter_mut().enumerate() {
            // Facing the other way, as high, no further off than a man can carry over a narrow deck, and along most of it.
            l.over = lips.iter().enumerate().position(|(j, o)| {
                let d = sub(mul(add(o.a, o.b), 0.5), l.a);
                let (back, along) = (-dot(d, l.inward), dot(d, l.way()));
                j != i && dot(o.inward, l.inward) < -0.95 && (o.a[1] - l.a[1]).abs() < 0.4 && (-0.1..2.2).contains(&back) && (0.0..=l.long()).contains(&along)
            });
        }
        let [x0, x1, z0, z1] = self.bounds;
        self.across = ((x1 - x0) / CELL).ceil() as usize;
        let down = ((z1 - z0) / CELL).ceil() as usize;
        self.cells = (0..self.across * down)
            .map(|c| {
                let (cx, cz) = (x0 + (c % self.across) as f32 * CELL, z0 + (c / self.across) as f32 * CELL);
                self.pieces
                    .iter()
                    .enumerate()
                    .filter(|(_, p)| p.lo[0] - NEAR < cx + CELL && p.hi[0] + NEAR > cx && p.lo[2] - NEAR < cz + CELL && p.hi[2] + NEAR > cz)
                    .map(|(i, _)| i as u16)
                    .collect()
            })
            .collect();
        self.roofs = self.cells.iter().map(|c| c.iter().map(|i| self.pieces[usize::from(*i)].hi[1]).fold(0.0, f32::max)).collect();
        self.bars = (0..self.across * down)
            .map(|c| {
                let (cx, cz) = (x0 + (c % self.across) as f32 * CELL, z0 + (c / self.across) as f32 * CELL);
                let by = |a: f32, b: f32, c: f32| a.min(b) - 1.0 < c + CELL && a.max(b) + 1.0 > c;
                (0..self.rails.len()).filter(|i| self.rails[*i].of == Of::Rail && by(self.rails[*i].a[0], self.rails[*i].b[0], cx) && by(self.rails[*i].a[2], self.rails[*i].b[2], cz)).map(|i| i as u16).collect()
            })
            .collect();
        self
    }

    /// What's near enough `p` to matter, of what's kept by the square.
    fn about<'a>(&self, of: &'a [Vec<u16>], p: V3) -> &'a [u16] {
        let (x, z) = (p[0] - self.bounds[0], p[2] - self.bounds[2]);
        if x < 0.0 || z < 0.0 || self.across == 0 {
            return &[];
        }
        let (x, z) = ((x / CELL) as usize, (z / CELL) as usize);
        if x >= self.across { &[] } else { of.get(z * self.across + x).map_or(&[], Vec::as_slice) }
    }

    /// The rail somebody with their wheels at `p` is up against, going `v`, if there is one: it faces them level (to the side they came
    /// from, if they're right in the middle of it), and what it has for where is the place beside it they should be.
    pub fn barred(&self, p: V3, v: V3) -> Option<Hit> {
        self.about(&self.bars, p).iter().find_map(|&i| {
            let r = &self.rails[usize::from(i)];
            let w = sub(r.b, r.a);
            let k = (((p[0] - r.a[0]) * w[0] + (p[2] - r.a[2]) * w[2]) / (w[0] * w[0] + w[2] * w[2]).max(1e-6)).clamp(0.0, 1.0);
            let q = on(r.a, w, k);
            let d = [p[0] - q[0], 0.0, p[2] - q[2]];
            let far = d[0].hypot(d[2]);
            if far > BESIDE || !IN_THE_WAY.contains(&(q[1] - p[1])) {
                return None;
            }
            let n = if far > 0.01 {
                mul(d, 1.0 / far)
            } else {
                let side = level(cross(w, crate::math::UP));
                if dot(side, v) > 0.0 { mul(side, -1.0) } else { side }
            };
            (dot(v, n) < 0.0 || far < BESIDE * 0.9).then(|| Hit { at: [q[0] + n[0] * BESIDE, p[1], q[2] + n[2] * BESIDE], far, n, piece: None })
        })
    }

    /// How high over `p` the highest rail nearer than `room` to somebody stood there is, if one is.
    pub fn rail_by(&self, p: V3, room: f32) -> Option<f32> {
        self.rails.iter().filter(|r| r.of == Of::Rail).filter_map(|r| {
            let w = sub(r.b, r.a);
            let k = (((p[0] - r.a[0]) * w[0] + (p[2] - r.a[2]) * w[2]) / (w[0] * w[0] + w[2] * w[2]).max(1e-6)).clamp(0.0, 1.0);
            let q = on(r.a, w, k);
            ((p[0] - q[0]).hypot(p[2] - q[2]) < room && IN_THE_WAY.contains(&(q[1] - p[1]))).then_some(q[1] - p[1])
        }).reduce(f32::max)
    }

    /// How far `p` is from anything (under it, less than nothing), which way that faces, and what it is. No further than `NEAR` is
    /// ever said of a piece: past that, something may be nearer than is known.
    pub fn apart(&self, p: V3) -> (f32, V3, Option<usize>) {
        let mut best = (p[1], crate::math::UP, None);
        for &i in self.about(&self.cells, p) {
            let piece = &self.pieces[usize::from(i)];
            if piece.box_apart(p) >= best.0 {
                continue;
            }
            let (d, n) = piece.apart(p);
            if d < best.0 {
                best = (d, n, Some(usize::from(i)));
            }
        }
        best
    }

    /// How far on from `p`, going `u`, there's certainly nothing to meet: over everything there is about there, till it's down to the
    /// highest of it or out past where that's known. Nothing, where that can't be said.
    fn open(&self, p: V3, u: V3) -> f32 {
        let q = [p[0] - self.bounds[0], p[2] - self.bounds[2]];
        if q[0] < 0.0 || q[1] < 0.0 || self.across == 0 {
            return 0.0;
        }
        let c = q.map(|v| (v / CELL) as usize);
        let Some(roof) = self.roofs.get(c[1] * self.across + c[0]).filter(|r| c[0] < self.across && p[1] > **r) else { return 0.0 };
        let down = if u[1] < 0.0 { (p[1] - roof) / -u[1] } else { f32::MAX };
        // (The square's pieces are all those within `NEAR` of it.)
        let out = |k: usize, u: f32| if u > 1e-6 { ((c[k] + 1) as f32 * CELL + NEAR - q[k]) / u } else if u < -1e-6 { (q[k] - c[k] as f32 * CELL + NEAR) / -u } else { f32::MAX };
        down.min(out(0, u[0])).min(out(1, u[2])) - TOUCH
    }

    /// What's first met going from `from` toward `to`: nothing, if nothing's in the way. Only what's come at from outside counts:
    /// going out of something isn't meeting it.
    pub fn look(&self, from: V3, to: V3) -> Option<Hit> {
        let d = sub(to, from);
        let long = len(d);
        let u = norm_or(d, [0.0, -1.0, 0.0]);
        let mut s = 0.0f32;
        for _ in 0..96 {
            let p = on(from, u, s);
            let open = self.open(p, u);
            if open > NEAR {
                s += open;
                if s >= long {
                    return None;
                }
                continue;
            }
            let (d, n, piece) = self.apart(p);
            if d < TOUCH {
                if dot(u, n) < 0.0 {
                    return Some(Hit { at: on(p, n, -d), far: s, n, piece });
                }
                // Sliding along it, or coming out of it: on past.
                s += 0.02;
            } else {
                // Never further at once than what's known to be clear.
                s += d.clamp(TOUCH, NEAR * 0.9);
            }
            if s >= long {
                return None;
            }
        }
        None
    }

    /// The ground under `p`, as someone stood on a surface facing `n` has it: from a little over them to `reach` under.
    pub fn under(&self, p: V3, n: V3, over: f32, reach: f32) -> Option<Hit> {
        self.look(on(p, n, over), on(p, n, -reach))
    }

    /// How high the ground is at (`x`, `z`), looking straight down on it.
    pub fn high_at(&self, x: f32, z: f32) -> f32 {
        self.look([x, 30.0, z], [x, -1.0, z]).map_or(0.0, |h| h.at[1])
    }

    pub fn inside(&self, p: V3) -> bool {
        let [x0, x1, z0, z1] = self.bounds;
        p[0] > x0 && p[0] < x1 && p[2] > z0 && p[2] < z1
    }
}

/// The steepest there is of vert: a quarter turn.
pub const QUARTER: f32 = FRAC_PI_2;

/// A way over the ground, level: `v` with no up in it, one long.
pub fn level(v: V3) -> V3 {
    norm_or(flat(v, crate::math::UP), [1.0, 0.0, 0.0])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ramps() -> Level {
        let mut l = Level::new([-40.0, 40.0, -40.0, 40.0]);
        l.put(Piece::wide("quarter", Kind::Ramp, [10.0, 0.0, 0.0], 0.0, Outline::quarter(3.0, QUARTER, 0.4, 2.0), 6.0));
        l.put(Piece::wide("bank", Kind::Ramp, [-10.0, 0.0, 0.0], 0.0, Outline::banks(3.0, 2.0, 3.0, 1.0), 3.0));
        l.put(Piece::new("corner", Kind::Ramp, [0.0, 0.0, 20.0], 0.0, Outline::quarter(2.5, QUARTER, 0.0, 1.0), Sweep::Round { r: 4.0, half: QUARTER / 2.0 }));
        l.done()
    }

    /// How far it says anything is, is how far it is: stepping that far toward the surface lands on it, all over the place.
    #[test]
    fn it_knows_how_far_everything_is() {
        let l = ramps();
        let mut tried = 0;
        for i in 0..4000 {
            let h = |k: u32| {
                let x = (i * 4 + k + 1u32).wrapping_mul(2_654_435_761);
                (x ^ (x >> 15)).wrapping_mul(2_246_822_519) as f32 / u32::MAX as f32
            };
            let p = [h(1) * 60.0 - 30.0, h(2) * 6.0, h(3) * 60.0 - 30.0];
            let (d, n, _) = l.apart(p);
            if !(0.01..2.0).contains(&d) {
                continue;
            }
            tried += 1;
            let q = on(p, n, -d);
            let (e, ..) = l.apart(q);
            assert!(e.abs() < 0.03 || l.apart(on(p, n, -d * 0.5)).0 < d * 0.75, "{p:?}: {d} off, facing {n:?}, and {e} from there");
        }
        assert!(tried > 300, "{tried}");
    }

    /// Going over open ground and over the top of things all at once (`open`), a long look meets what's there: as a walk along it a
    /// centimetre at a time does.
    #[test]
    fn a_long_look_misses_nothing() {
        let l = &*crate::park::PARK;
        let mut luck = crate::luck::Luck::new(7);
        let [x0, x1, z0, z1] = l.bounds;
        let (mut met, mut off) = (0, 0);
        for _ in 0..2000 {
            let mut at = |high: f32| [luck.between(x0, x1), luck.between(0.05, high), luck.between(z0, z1)];
            let (a, b) = (at(6.0), at(20.0));
            if l.apart(a).0 < 0.05 {
                continue;
            }
            let (long, way) = (len(sub(b, a)), norm_or(sub(b, a), [1.0, 0.0, 0.0]));
            let walked = (0..(long * 100.0) as usize).map(|k| on(a, way, k as f32 * 0.01)).find(|p| l.apart(*p).0 < 0.0);
            met += usize::from(walked.is_some());
            off += usize::from(match (l.look(a, b), walked) {
                (Some(x), Some(y)) => len(sub(x.at, y)) > 0.1,
                (None, None) => false,
                _ => true,
            });
        }
        // (One that only brushes something is met or not by where the steps fall.)
        assert!(met > 400 && off < 6, "{met} met something, {off} not the same");
    }

    /// A look down finds the ground, a bank's slope and a ramp's deck, each facing as it should.
    #[test]
    fn a_look_finds_the_ground() {
        let l = ramps();
        assert!(l.high_at(0.0, -20.0).abs() < 0.01);
        assert!((l.high_at(-8.5, 0.0) - 0.5).abs() < 0.01, "half way up the bank: {}", l.high_at(-8.5, 0.0));
        assert!((l.high_at(14.0, 2.0) - 3.4).abs() < 0.01, "the deck: {}", l.high_at(14.0, 2.0));
        let up = l.look([5.0, 1.5, 0.0], [20.0, 1.5, 0.0]).expect("the ramp");
        assert!(up.n[0] < -0.4 && up.n[1] > 0.2, "{up:?}");
        assert!((3.0 - (9.0f32 - 1.5 * 1.5).sqrt() - 0.4).abs() < 0.05);
        assert!(l.look([0.0, 1.0, -20.0], [5.0, 1.0, -20.0]).is_none());
    }

    /// A vert ramp has a lip and a coping, facing its flat; a bank has neither.
    #[test]
    fn steep_ramps_have_lips() {
        let l = ramps();
        let q: Vec<_> = l.lips.iter().filter(|x| l.pieces[x.piece].name == "quarter").collect();
        assert_eq!(q.len(), 1);
        assert!(q[0].inward[0] < -0.99 && (q[0].a[1] - 3.4).abs() < 1e-4);
        assert!(l.rails.iter().all(|r| r.name != "bank"));
        let round: Vec<_> = l.rails.iter().filter(|r| r.name == "corner").collect();
        assert!(round.len() > 4 && round[1].on.iter().all(Option::is_some), "a corner's coping goes on round: {round:?}");
    }
}
