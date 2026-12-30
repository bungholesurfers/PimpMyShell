//! What everything on H$N is made of: chrome, gold, stones set close (pavé), a rope chain, what a star filter makes of a bright place, and the
//! name itself, all drawn from sums and none of it from a picture.

use std::f32::consts::{FRAC_PI_2, TAU};

use crate::feed::motion::ease::{chance, hop};
use crate::feed::motion::ink::{Card, Eye, Path, V3, put};
use crate::feed::motion::relief::{Finish, Relief, Spot};
use crate::feed::motion::{How, Paint, Stage as Room, along, lit};
use crate::feed::pic::{Rgb, mix};
use crate::feed::shape::{Map, P};

pub(super) const GOLD: Rgb = [255, 208, 84];
pub(super) const GOLD_DARK: Rgb = [128, 74, 10];
pub(super) const INK: Rgb = [10, 8, 14];

/// Every star on the channel's at the one angle, as they are through the one filter.
const FILTER: f32 = 0.085;

/// What chrome shows of a studio, `t` from its dark end to its bright: hard from one to the next, and hardly any gray between.
pub(super) fn chrome(t: f32) -> Rgb {
    const SEEN: [(f32, Rgb); 11] = [
        (0.0, [4, 5, 10]),
        (0.12, [60, 72, 96]),
        (0.20, [222, 232, 244]),
        (0.30, [120, 136, 160]),
        (0.42, [22, 26, 38]),
        (0.50, [40, 48, 66]),
        (0.56, [244, 248, 255]),
        (0.66, [204, 214, 228]),
        (0.71, [34, 38, 52]),
        (0.80, [96, 106, 126]),
        (1.0, [255, 255, 255]),
    ];
    // Past either end it's seen going back.
    let t = t.rem_euclid(2.0);
    along(&SEEN, if t > 1.0 { 2.0 - t } else { t })
}

/// A gold that's more metal than paint: brown in its shadows, nearly white where it's lit.
pub(super) fn gold() -> Finish {
    Finish::of_metal(&[(0.0, [82, 42, 6]), (0.14, [184, 114, 20]), (0.32, [252, 204, 84]), (0.46, [255, 246, 194]), (0.51, [255, 253, 232]), (0.53, [112, 60, 8]), (0.64, [188, 116, 22]), (0.82, [248, 194, 74]), (1.0, [255, 242, 186])])
}

/// Stones set edge to edge, `pitch` across each, at (`u`, `v`): `tilt` is how the whole of it's turned, and each stone answers that its own way.
#[inline]
pub(super) fn pave(u: f32, v: f32, pitch: f32, tilt: (f32, f32)) -> Rgb {
    let row = v / (pitch * 0.88);
    let y = row.floor();
    let x = u / pitch + if y as i32 & 1 == 0 { 0.0 } else { 0.5 };
    let i = x.floor();
    let (dx, dy) = (x - i - 0.5, (row - y - 0.5) * 0.92);
    let far = dx * dx + dy * dy;
    let who = (i as i32 as u32).wrapping_mul(0x9e37_79b1) ^ (y as i32 as u32).wrapping_mul(0x85eb_ca6b);
    let who = (who ^ who >> 13).wrapping_mul(0x2c1b_3c6d);
    let (a, b) = ((who >> 8 & 0xff) as f32 / 255.0, (who >> 16 & 0xff) as f32 / 255.0);
    if far > 0.235 {
        // What holds them: a bead of metal where four meet.
        return if dx * dy > 0.17 || dx * dy < -0.17 { [214, 208, 190] } else { [62, 62, 74] };
    }
    // Its table, flat, and round that eight facets, each facing somewhere else.
    let facet = if far < 0.055 { 0.0 } else { (u8::from(dx > 0.0) * 3 + u8::from(dy > 0.0) * 5 + u8::from(dx.abs() > dy.abs()) * 2) as f32 * 0.137 + 0.2 };
    let at = (a + facet + tilt.0 * (2.0 + b * 3.0) + tilt.1 * (3.0 - b * 2.0)).rem_euclid(1.0);
    let bright = if at < 0.46 { 1.0 } else if at < 0.74 { 0.80 } else if at < 0.90 { 0.58 } else { 0.30 };
    let stone = mix([44, 54, 78], [255, 255, 255], bright);
    // Now and then one of them throws a color.
    match who >> 24 {
        0..=9 if bright > 0.7 => mix(stone, [120, 200, 255], 0.55),
        10..=16 if bright > 0.7 => mix(stone, [255, 170, 210], 0.5),
        17..=22 if bright > 0.7 => mix(stone, [255, 232, 140], 0.55),
        _ => stone,
    }
}

/// A star, as the filter makes of a bright place: `r` to the end of its arms, `k` of it.
pub(super) fn star(s: &mut Room, at: P, r: f32, k: f32) {
    if k <= 0.01 || r * s.k < 1.0 {
        return;
    }
    let much = |c: Rgb, k: f32| c.map(|v| (f32::from(v) * k.clamp(0.0, 1.0)) as u8);
    for arm in 0..2 {
        let turn = FILTER + arm as f32 * FRAC_PI_2;
        let r = if arm == 0 { r } else { r * 0.82 };
        let (dx, dy) = (turn.cos(), turn.sin());
        let line = |off: f32, r: f32, wide: f32| {
            let (ox, oy) = (at.0 - dy * off, at.1 + dx * off);
            Path::of(vec![(ox - dx * r, oy - dy * r), (ox + dy * wide, oy - dx * wide), (ox + dx * r, oy + dy * r), (ox - dy * wide, oy + dx * wide)])
        };
        // The glass spreads it into its colors, red to one side and blue to the other.
        let wide = (r * 0.022).max(0.7 / s.k);
        for (off, c) in [(-wide, [255, 60, 90]), (wide, [50, 120, 255])] {
            s.fill(&line(off, r, wide), &Map::ID, Paint::Round(at, r, &[(0.0, much(c, k * 0.55)), (0.5, much(c, k * 0.34)), (1.0, [0; 3])]).how(How::Add));
        }
        s.fill(&line(0.0, r * 0.8, wide), &Map::ID, Paint::Round(at, r * 0.8, &[(0.0, much([255; 3], k)), (0.4, much([255, 252, 240], k * 0.8)), (1.0, [0; 3])]).how(How::Add));
    }
    s.glow.spot(at, r * 0.34, [0.55 * k, 0.5 * k, 0.42 * k]);
    s.glow.spot(at, r * 0.12, [1.5 * k; 3]);
}

/// How bright a place's star is at `t` seconds: `who` of them lit for a moment every `every` seconds, each at its own time.
pub(super) fn winks(who: u32, t: f32, every: f32) -> f32 {
    let at = t / every + chance(who, 3);
    let turn = at.floor() as i32 as u32;
    let into = (at.fract() - chance(who, turn) * 0.6) * every / 0.55;
    if (0.0..1.0).contains(&into) { hop(into).powi(2) } else { 0.0 }
}

/// A rope chain along `points` (close together), `wide` across: strands wound round each other, their flat faces catching the light one after
/// another as it moves; `shine` says how far that's got.
pub(super) fn rope(s: &mut Room, points: &[P], wide: f32, shine: f32) {
    s.fill(&Path::ribbon(points, |_| wide * 0.86), &Map::ID, GOLD_DARK);
    let step = wide * 0.46;
    let (mut gone, mut next, mut n) = (0.0, 0.0, 0u32);
    let link = Path::of((0..8).map(|i| i as f32 / 8.0 * TAU).map(|a| (a.cos() * 0.60, a.sin() * 0.27)).collect());
    for two in points.windows(2) {
        let (dx, dy) = (two[1].0 - two[0].0, two[1].1 - two[0].1);
        let long = dx.hypot(dy);
        let turn = dy.atan2(dx);
        while next <= gone + long {
            let k = (next - gone) / long.max(1e-6);
            let at = (two[0].0 + dx * k, two[0].1 + dy * k);
            let lit = ((n as f32 * 0.71 + shine).sin() * 0.5 + 0.5).powi(3);
            let c = mix([206, 138, 30], [255, 250, 214], lit);
            s.fill(&link, &put(at.0, at.1, wide, turn - 0.95), if n.is_multiple_of(2) { c } else { lit_down(c) });
            (next, n) = (next + step, n + 1);
        }
        gone += long;
    }
}

fn lit_down(c: Rgb) -> Rgb {
    lit(c, -0.22)
}

/// A coin, `r` across from its middle, tumbling: `turn` in its own plane and `flip` over. There's a nought on it, being what it's worth.
pub(super) fn coin(s: &mut Room, at: P, r: f32, turn: f32, flip: f32) {
    let (thin, side) = (flip.cos(), flip.sin());
    let round = Path::sided((0.0, 0.0), 1.0, 26, 0.0);
    let m = |off: f32| {
        let (sin, cos) = turn.sin_cos();
        let y = thin.abs().max(0.08);
        Map([cos * r, -sin * r * y, at.0 - sin * off, sin * r, cos * r * y, at.1 + cos * off])
    };
    let edge = side * r * 0.16;
    s.fill(&round, &m(edge), [138, 82, 12]);
    let face = mix([196, 128, 24], [255, 238, 150], (thin * 0.5 + 0.5 + (turn * 2.0).sin() * 0.25).clamp(0.0, 1.0));
    s.fill(&round, &m(0.0), face);
    if r * s.k > 3.0 {
        s.fill(&round.moved(&Map::scale(0.90, 0.90)), &m(0.0), lit(face, 0.45));
        s.fill(&round.moved(&Map::scale(0.80, 0.80)), &m(0.0), face);
        s.fill(&Path::ellipse((0.0, 0.0), 0.40, 0.54).and(hole(0.20, 0.33)), &m(0.0), lit(face, -0.45));
    }
}

fn hole(rx: f32, ry: f32) -> Path {
    let mut p = Path::ellipse((0.0, 0.0), rx, ry);
    p.runs.iter_mut().for_each(|r| r.reverse());
    p
}

// --- Its name ---------------------------------------------------------------------------------------------------------------------

/// H, $ and N, 100 tall each: drawn for the channel, flared at the ends as they'd be cut out of a plate.
const LETTERS: [(&str, f32); 3] = [
    ("M0,0 L33,0 C28,12 27,24 27,38 L53,38 C53,24 52,12 47,0 L80,0 C76,14 75,32 75,50 C75,68 76,86 80,100 L47,100 C52,88 53,76 53,62 L27,62 C27,76 28,88 33,100 L0,100 C4,86 5,68 5,50 C5,32 4,14 0,0 Z", 80.0),
    (
        "M31,-9 L49,-9 L49,5 C66,7 76,16 78,33 L51,33 C50,28 46,25 40,25 C33,25 29,28 29,32 C29,37 34,39 44,41 C68,46 80,54 80,70 C80,85 67,94 49,96 L49,110 L31,110 L31,96 C13,94 2,85 0,67 L27,67 C28,73 33,76 40,76 C48,76 52,73 52,69 C52,64 47,62 37,60 C13,55 2,47 2,31 C2,16 14,7 31,5 Z",
        80.0,
    ),
    ("M0,0 L33,0 L57,48 C57,28 56,12 52,0 L84,0 C80,14 79,32 79,50 C79,68 80,86 84,100 L52,100 L27,52 C27,72 28,88 32,100 L0,100 C4,86 5,68 5,50 C5,32 4,14 0,0 Z", 84.0),
];

/// The name as a shape, its capitals 1 tall in the middle and its middle at the origin; deeper towards its sides, as names were done.
pub(super) fn name() -> Path {
    const GAP: f32 = 7.0;
    let wide: f32 = LETTERS.iter().map(|l| l.1).sum::<f32>() + GAP * 2.0;
    let mut all = Path::default();
    let mut x = -wide / 2.0;
    for (d, w) in LETTERS {
        let mut p = finely(&Path::svg(d));
        for at in p.runs.iter_mut().flatten() {
            let across = (at.0 + x) / (wide / 2.0);
            let deeper = 1.0 + 0.30 * across * across;
            *at = ((at.0 + x) / 100.0, (at.1 - 46.0) / 100.0 * deeper - 0.05 * across * across);
        }
        all = all.and(p);
        x += w + GAP;
    }
    all
}

/// The same shape with no side of it longer than a tenth, for it to be bent.
fn finely(p: &Path) -> Path {
    let runs = p.runs.iter().map(|run| {
        let mut out = Vec::new();
        for (i, a) in run.iter().enumerate() {
            let b = run[(i + 1) % run.len()];
            let n = ((b.0 - a.0).hypot(b.1 - a.1) / 10.0).ceil().max(1.0) as usize;
            out.extend((0..n).map(|j| j as f32 / n as f32).map(|k| (a.0 + (b.0 - a.0) * k, a.1 + (b.1 - a.1) * k)));
        }
        out
    });
    Path { runs: runs.collect() }
}

/// Something cut out of gold, its edge chrome and its face full of stones.
pub(super) struct Ice {
    pub cut: Relief,
    /// How big a stone is, in its own units.
    pub stone: f32,
    /// How much of the stones' sparkle is left out, for one so small that it'd be noise.
    pub calm: f32,
}

/// What metals there are, made once.
pub(super) struct Metals {
    pub gold: Finish,
    pub chrome: Finish,
}

impl Metals {
    pub fn new() -> Metals {
        Metals { gold: gold(), chrome: Finish::chrome() }
    }
}

impl Ice {
    pub fn new(path: Path, bevel: f32, fine: f32, stone: f32, calm: f32) -> Ice {
        Ice { cut: Relief::new(path, bevel, fine), stone, calm }
    }

    /// It, stood where it's put, `deep` of its own units through.
    pub fn stand(&self, s: &mut Room, metals: &Metals, eye: &Eye, at: (V3, V3, f32), deep: f32) {
        let tilt = (at.1[1] * 1.4, at.1[0] * 1.4 + at.1[2]);
        s.stand(&self.cut, eye, at, deep, &metals.gold, |p: &Spot| {
            if p.deep >= 0.97 {
                mix(pave(p.u, p.v, self.stone, tilt), [232, 240, 252], self.calm)
            } else if p.deep < 0.55 {
                metals.gold.at(p)
            } else {
                metals.chrome.at(p)
            }
        });
    }
}

/// A camera a long way back, for what hangs before everything: a unit's a unit where z is 0.
pub(super) fn front_on(middle: P) -> Eye {
    Eye::new([0.0, 0.0, -900.0], [0.0, 0.0, 0.0], 0.0, 900.0, middle)
}

/// A shape on a card as it's seen, a little bigger all round and black: what's under a cut thing's edge.
pub(super) fn edged(s: &mut Room, path: &Path, card: &Card, wide: f32) {
    let seen = path.moved(card);
    for (dx, dy) in [(-0.8, -0.6), (0.8, -0.6), (-0.8, 0.8), (0.8, 0.8)] {
        s.fill(&seen, &Map::shift(dx * wide, dy * wide), INK);
    }
}
