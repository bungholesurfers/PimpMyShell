//! STILL AVAILABLE: a card of puffy stickers, on its hook in a shop: vinyl welded all round with air in it, on a card of broken foil. One light,
//! the shop's window, high on the right; a white edge round everything; letters as fat as they'll go; and nothing fades: what goes is pulled off,
//! and leaves its paper behind.
//!
//! The stickers are made once: how far each place is from what's printed gives the edge, air let into that gives how high it stands, and that which
//! way it faces. What a way does to a color is looked up, so all there is to do in each picture is to say how the light's moved. The foil's the
//! same: which piece a place is on, and how far along that piece's rainbow. All that's drawn flat, as the card, and the card's hung on the wall.

use std::arch::x86_64::*;
use std::f32::consts::{PI, TAU};

use super::super::live::Camera;
use super::super::look::{cast_for, fitted, logo};
use super::super::show::{Board, Today};
use crate::feed::fonts::{Cast, Cut, NORMAL};
use crate::feed::motion::ease::{chance, hop, lerp, off, past, rung, smooth, span, sprung};
use crate::feed::motion::ink::{Card, Eye, Path, Place, put};
use crate::feed::motion::letters::{in_order, word};
use crate::feed::motion::sheet::clouds;
use crate::feed::motion::{Paint, Stage, TALL, along, faint};
use crate::feed::pic::{Rgb, mix};
use crate::feed::shape::{Map, P};
use crate::lang::ph1 as t;

/// The letters, before they're blown up: a felt pen's.
static FELT: Cast = Cast { role: "the stickers' letters", cuts: &[Cut::new("MV Boli", 400, NORMAL), Cut::new("Comic Sans MS", 700, NORMAL), Cut::new("Segoe UI", 700, NORMAL)], track: 0.0 };

/// A pixel, blue first, and how much of it there is.
type Dot = [u8; 4];

const WHITE: Rgb = [255, 255, 255];
const VIOLET: Rgb = [94, 48, 146];
const LILAC: Rgb = [184, 180, 216];

fn dot([r, g, b]: Rgb, a: u8) -> Dot {
    [b, g, r, a]
}

/// The clouds at a place, as `cloud` has them, a tile of them `size` units across: for asking of every pixel there is.
#[inline(always)]
fn mist(x: f32, y: f32, size: f32) -> f32 {
    let at = |v: f32| (v * (256.0 / size) + 65536.0) as usize & 255;
    clouds()[at(y) * 256 + at(x)]
}

// --- Cutting out -----------------------------------------------------------------------------------------------------------------------------

/// Somewhere to draw what's printed: so many pixels a unit, from a corner.
struct Easel {
    s: Stage,
    m: Map,
}

impl Easel {
    fn new((w, h): (usize, usize), q: f32, (x, y): P, ground: Rgb) -> Easel {
        let mut s = Stage::new(w, h);
        s.ground(ground);
        let z = q / s.k;
        Easel { m: Map([z, 0.0, -x * z, 0.0, z, -y * z]), s }
    }

    fn fill(&mut self, path: &Path, c: Rgb) {
        self.s.fill(path, &self.m, c);
    }

    /// `path`, from one color at its top to another at its foot, as an airbrush goes.
    fn sprayed(&mut self, path: &Path, top: Rgb, foot: Rgb) {
        let [l, t, _, b] = path.bounds();
        let (a, b) = (self.m.at((l, t)), self.m.at((l, b)));
        self.s.fill(path, &self.m, Paint::Along(a, b, &[(0.0, top), (1.0, foot)]));
    }

    fn px(&self) -> &[Dot] {
        self.s.pixels().as_chunks::<4>().0
    }
}

/// A shape with `points` for its corners, each of them rounded by `r`.
fn soft(points: &[P], r: f32) -> Path {
    let n = points.len();
    let mut run = Vec::with_capacity(n * 7);
    for i in 0..n {
        let (a, b, c) = (points[(i + n - 1) % n], points[i], points[(i + 1) % n]);
        let to = |p: P| {
            let (dx, dy) = (p.0 - b.0, p.1 - b.1);
            let l = dx.hypot(dy).max(1e-3);
            let k = r.min(l * 0.5) / l;
            (b.0 + dx * k, b.1 + dy * k)
        };
        let (from, till) = (to(a), to(c));
        for i in 0..=6 {
            let k = i as f32 / 6.0;
            let (p, q, s) = ((1.0 - k) * (1.0 - k), 2.0 * k * (1.0 - k), k * k);
            run.push((from.0 * p + b.0 * q + till.0 * s, from.1 * p + b.1 * q + till.1 * s));
        }
    }
    Path::of(run)
}

/// From each place, how far it is to the nearest that's `seed`, right and down.
fn nearest(w: usize, h: usize, seed: impl Fn(usize) -> bool) -> Vec<[i16; 2]> {
    const FAR: i16 = 9000;
    let mut to: Vec<[i16; 2]> = (0..w * h).map(|i| if seed(i) { [0, 0] } else { [FAR, FAR] }).collect();
    fn better(best: &mut ([i16; 2], i32), of: [i16; 2], by: [i16; 2]) {
        let v = [of[0].saturating_add(by[0]), of[1].saturating_add(by[1])];
        let long = i32::from(v[0]).pow(2) + i32::from(v[1]).pow(2);
        if long < best.1 {
            *best = (v, long);
        }
    }
    let long = |v: [i16; 2]| i32::from(v[0]).pow(2) + i32::from(v[1]).pow(2);
    // Down it, each row from the one over it and both its sides; and up it the same way.
    for down in [true, false] {
        for n in 0..h {
            let y = if down { n } else { h - 1 - n };
            let (before, by) = if down { (y.wrapping_sub(1), -1) } else { (y + 1, 1) };
            let (start, over) = (y * w, before.wrapping_mul(w));
            if before < h {
                for x in 0..w {
                    let mut best = (to[start + x], long(to[start + x]));
                    if best.1 > 0 {
                        better(&mut best, to[over + x], [0, by]);
                        if x > 0 {
                            better(&mut best, to[over + x - 1], [-1, by]);
                        }
                        if x + 1 < w {
                            better(&mut best, to[over + x + 1], [1, by]);
                        }
                        to[start + x] = best.0;
                    }
                }
            }
            for x in 1..w {
                let mut best = (to[start + x], long(to[start + x]));
                better(&mut best, to[start + x - 1], [-1, 0]);
                to[start + x] = best.0;
            }
            for x in (0..w.saturating_sub(1)).rev() {
                let mut best = (to[start + x], long(to[start + x]));
                better(&mut best, to[start + x + 1], [1, 0]);
                to[start + x] = best.0;
            }
        }
    }
    to
}

/// Air blown into what's welded all round: how high it stands at each place, squared. It's done at half the size first, and half of that, so that
/// the air has got everywhere by the time it's done in full.
fn blown(w: usize, h: usize, open: &[f32]) -> Vec<f32> {
    let mut now = vec![0.0f32; w * h];
    let mut goes = 50;
    if w.min(h) >= 24 {
        let (hw, hh) = (w / 2, h / 2);
        let half: Vec<f32> = (0..hw * hh)
            .map(|i| {
                let j = i / hw * 2 * w + i % hw * 2;
                if open[j] + open[j + 1] + open[j + w] + open[j + w + 1] >= 3.0 { 1.0 } else { 0.0 }
            })
            .collect();
        let was = blown(hw, hh, &half);
        for y in 0..h {
            for x in 0..w {
                // Three parts of the nearest and one of the next, each way.
                let (i, j) = ((x / 2).min(hw - 1), (y / 2).min(hh - 1));
                let (a, b) = (if x & 1 == 1 { (i + 1).min(hw - 1) } else { i.saturating_sub(1) }, if y & 1 == 1 { (j + 1).min(hh - 1) } else { j.saturating_sub(1) });
                now[y * w + x] = (was[j * hw + i] * 9.0 + (was[j * hw + a] + was[b * hw + i]) * 3.0 + was[b * hw + a]) * 0.25;
            }
        }
        goes = 9;
    }
    let mut next = now.clone();
    for _ in 0..goes {
        for y in 1..h.saturating_sub(1) {
            // All of a row but its two ends, each as long as the others, for them to be done many at a time.
            let row = |of: usize| &now[of..][..w - 2];
            let at = y * w + 1;
            let (up, down, left, right, open) = (row(at - w), row(at + w), row(at - 1), row(at + 1), &open[at..][..w - 2]);
            for (x, to) in next[at..][..w - 2].iter_mut().enumerate() {
                *to = open[x] * (0.25 * (up[x] + down[x] + left[x] + right[x]) + 1.0);
            }
        }
        std::mem::swap(&mut now, &mut next);
    }
    now
}

/// Each place a little of its neighbors, for what's cut to the nearest pixel not to look it.
fn soften(px: &mut [f32], w: usize, h: usize) {
    for (from, step, n, lines) in [(1usize, 1usize, w, h), (w, w, h, w)] {
        for i in 0..lines {
            let start = if step == 1 { i * w } else { i };
            let mut was = px[start];
            for j in 1..n.saturating_sub(1) {
                let at = start + j * from;
                let here = px[at];
                px[at] = 0.25 * (was + px[at + step]) + 0.5 * here;
                was = here;
            }
        }
    }
}

/// Spread out by `r` pixels each way, twice over.
fn spread(px: &mut [f32], w: usize, h: usize, r: usize) {
    if r == 0 || w == 0 || h == 0 {
        return;
    }
    let share = 1.0 / (2 * r + 1) as f32;
    let mut line = vec![0.0f32; w.max(h)];
    let mut boxed = |px: &mut [f32], from: usize, step: usize, n: usize| {
        for i in 0..n {
            line[i] = px[from + i * step];
        }
        let mut sum: f32 = line[..n.min(r + 1)].iter().sum();
        for i in 0..n {
            px[from + i * step] = sum * share;
            sum += if i + r + 1 < n { line[i + r + 1] } else { 0.0 } - if i >= r { line[i - r] } else { 0.0 };
        }
    };
    for _ in 0..2 {
        (0..h).for_each(|y| boxed(px, y * w, 1, w));
        (0..w).for_each(|x| boxed(px, x, w, h));
    }
}

// --- A sticker -------------------------------------------------------------------------------------------------------------------------------

/// What's printed on one, from the back to the front, each from one color down to another; and where it's welded down between its parts.
#[derive(Default)]
struct Art {
    print: Vec<(Path, Rgb, Rgb)>,
    weld: Vec<Path>,
}

impl Art {
    fn and(mut self, path: Path, top: Rgb, foot: Rgb) -> Art {
        self.print.push((path, top, foot));
        self
    }

    fn weld(mut self, path: Path) -> Art {
        self.weld.push(path);
        self
    }
}

/// How one's made.
#[derive(Clone, Copy)]
struct Make {
    /// Pixels a unit.
    q: f32,
    /// How much fatter it's blown up than it's drawn, and how much of its white edge there is past that.
    fat: f32,
    edge: f32,
    /// How high it stands, at the most.
    high: f32,
    rim: Rgb,
    /// Room round it, for its shade.
    room: f32,
    /// Whether it's big enough for its creases to show, where it's welded, and to come off the card and go back.
    fine: bool,
}

/// How round what's blown up is: 0.7 would be as round as a pipe.
const BLOWN: f32 = 0.36;

/// A sticker, blown up: what color it is, which way it faces and how much of it there is at each place; and the shade there is under it.
struct Puff {
    /// Its corner on the card, in pixels.
    x: i32,
    y: i32,
    w: usize,
    h: usize,
    skin: Vec<Dot>,
    ways: Vec<[i8; 2]>,
    shade: Vec<u8>,
    /// The same, for when it's well off the card.
    far: Vec<u8>,
    /// How far each place is out from its white edge, in pixels: less than none is in it.
    out: Vec<f32>,
    /// From where to where along each row there's any of it.
    rows: Vec<(usize, usize)>,
}

impl Puff {
    fn new(art: &Art, m: &Map, make: &Make) -> Puff {
        let q = make.q;
        let print: Vec<(Path, Rgb, Rgb)> = art.print.iter().map(|(p, a, b)| (p.moved(m), *a, *b)).collect();
        let all = print.iter().map(|(p, _, _)| p.bounds()).fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]);
        let room = make.fat + make.edge + make.room;
        let all = if all[0] <= all[2] { all } else { [0.0; 4] };
        let (x, y) = (((all[0] - room) * q).floor() as i32, ((all[1] - room) * q).floor() as i32);
        let (w, h) = ((((all[2] + room) * q).ceil() as i32 - x).clamp(4, 2400) as usize, (((all[3] + room) * q).ceil() as i32 - y).clamp(4, 2400) as usize);
        let at = (x as f32 / q, y as f32 / q);
        let (mut cover, mut skin) = (Easel::new((w, h), q, at, [0; 3]), Easel::new((w, h), q, at, make.rim));
        for (p, a, b) in &print {
            cover.fill(p, WHITE);
            skin.sprayed(p, *a, *b);
        }
        let weld = (!art.weld.is_empty()).then(|| {
            let mut weld = Easel::new((w, h), q, at, [0; 3]);
            art.weld.iter().for_each(|p| weld.fill(&p.moved(m), WHITE));
            weld
        });
        let (cover, skin, weld) = (cover.px(), skin.px(), weld.as_ref().map_or(&[][..], Easel::px));
        let welded = |i: usize| weld.get(i).map_or(0.0, |p| f32::from(p[0]) / 255.0);
        // How far each place is from what's drawn; and from there, all round it, what's blown up and its edge.
        let to = nearest(w, h, |i| cover[i][0] >= 128);
        let far = |i: usize| {
            let v = to[i];
            if v == [0, 0] {
                return 0.5 - f32::from(cover[i][0]) / 255.0;
            }
            let j = (i as i64 + i64::from(v[1]) * w as i64 + i64::from(v[0])).clamp(0, (w * h) as i64 - 1) as usize;
            (f32::from(v[0]).powi(2) + f32::from(v[1]).powi(2)).sqrt() - (f32::from(cover[j][0]) / 255.0 - 0.5)
        };
        let (fat, edge) = (make.fat * q, make.edge * q);
        let mut far: Vec<f32> = (0..w * h).map(far).collect();
        soften(&mut far, w, h);
        let open: Vec<f32> = (0..w * h).map(|i| (fat + 0.5 - far[i]).clamp(0.0, 1.0) * (1.0 - welded(i))).collect();
        let inside = if make.fine { nearest(w, h, |i| open[i] < 0.5) } else { Vec::new() };
        let mut high = blown(w, h, &open);
        let most = make.high * q;
        for (i, v) in high.iter_mut().enumerate() {
            if *v > 0.0 {
                // It creases where it's welded: the nearer to that, the more.
                let crease = inside.get(i).map_or(0.0, |to| {
                    let [dx, dy] = to.map(f32::from);
                    let (a, b) = (((i % w) as f32 + dx + x as f32) / q, ((i / w) as f32 + dy + y as f32) / q);
                    ((a * 0.31 + (b * 0.17).sin() * 1.9 + (a * 0.071).sin() * 2.6).sin() + (b * 0.39 + (a * 0.13).sin() * 2.0 + (b * 0.063).sin() * 2.9).sin()) * (-(dx * dx + dy * dy).sqrt() / (10.0 * q)).exp()
                });
                *v = most * (1.0 - (-v.sqrt() * BLOWN / most).exp()) * (1.0 + crease * 0.10);
            }
        }
        (0..2).for_each(|_| soften(&mut high, w, h));
        let (mid, size) = ((w as f32 / 2.0, h as f32 / 2.0), w.max(h) as f32);
        let ways = (0..w * h)
            .map(|i| {
                if far[i] > fat + edge + 1.0 {
                    return [0; 2];
                }
                let (px, py) = (i % w, i / w);
                let at = |x: usize, y: usize| high[y.min(h - 1) * w + x.min(w - 1)];
                let (sx, sy) = ((at(px + 1, py) - at(px.saturating_sub(1), py)) * 0.5, (at(px, py + 1) - at(px, py.saturating_sub(1))) * 0.5);
                let l = (1.0 + sx * sx + sy * sy).sqrt();
                let (mut nx, mut ny) = (-sx / l, -sy / l);
                let past = far[i] - fat - edge;
                if open[i] < 0.5 && past > -1.8 * q && past < 1.0 {
                    // Its edge is cut, and catches the light too.
                    let at = |x: usize, y: usize| far[y.min(h - 1) * w + x.min(w - 1)];
                    let v = (at(px + 1, py) - at(px.saturating_sub(1), py), at(px, py + 1) - at(px, py.saturating_sub(1)));
                    let l = v.0.hypot(v.1).max(1.0);
                    (nx, ny) = (nx * 0.3 + v.0 / l * 0.5, ny * 0.3 + v.1 / l * 0.5);
                }
                // What's flat would be all one color: where it is counts too, as it does for an eye that's near.
                (nx, ny) = (nx * 0.92 + (px as f32 - mid.0) / size * 0.16, ny * 0.92 + (py as f32 - mid.1) / size * 0.16);
                [(nx * 127.0).clamp(-127.0, 127.0) as i8, (ny * 127.0).clamp(-127.0, 127.0) as i8]
            })
            .collect();
        let alpha: Vec<f32> = far.iter().map(|d| (fat + edge + 0.5 - d).clamp(0.0, 1.0)).collect();
        let mut soft = if make.fine { alpha.clone() } else { Vec::new() };
        if make.fine {
            spread(&mut soft, w, h, (make.room * 0.5 * q).round() as usize);
        }
        let mut under = vec![0.0f32; w * h];
        let (dx, dy) = ((3.0 * q).round() as usize, (4.5 * q).round() as usize);
        for y in dy..h {
            under[y * w..(y + 1) * w - dx].copy_from_slice(&alpha[(y - dy) * w + dx..(y - dy + 1) * w]);
        }
        spread(&mut under, w, h, (3.0 * q).round() as usize);
        let skin: Vec<Dot> = (0..w * h)
            .map(|i| {
                if alpha[i] <= 0.0 {
                    return [0; 4];
                }
                let mut j = if far[i] < fat + 0.5 && to[i] != [0, 0] { (i as i64 + i64::from(to[i][1]) * w as i64 + i64::from(to[i][0])).clamp(0, (w * h) as i64 - 1) as usize } else { i };
                if (128..250).contains(&cover[j][0]) {
                    // Part of that's the white it was printed on: the next one in is all ink.
                    let near = [j.saturating_sub(1), j + 1, j.saturating_sub(w), j + w, j.saturating_sub(w + 1), j.saturating_sub(w - 1), j + w - 1, j + w + 1];
                    j = near.into_iter().filter(|n| *n < w * h).fold(j, |a, b| if cover[b][0] > cover[a][0] { b } else { a });
                }
                let seam = if far[i] < fat { welded(i) * 0.22 } else { 0.0 };
                let c = [skin[j][2], skin[j][1], skin[j][0]];
                let c = mix(c, make.rim, (far[i] - fat + 0.5).clamp(0.0, 1.0));
                dot(mix(c, [40, 16, 60], seam), (alpha[i] * 255.0 + 0.5) as u8)
            })
            .collect();
        let rows = alpha.chunks_exact(w).map(|row| (row.iter().position(|a| *a > 0.0).unwrap_or(0), row.iter().rposition(|a| *a > 0.0).map_or(0, |i| i + 1))).collect();
        Puff { x, y, w, h, rows, skin, ways, shade: under.iter().map(|v| (v * 0.46 * 255.0) as u8).collect(), far: soft.iter().map(|v| (v * 0.40 * 255.0) as u8).collect(), out: far.iter().map(|d| d - fat - edge).collect() }
    }

    /// From how far to how far along `way` there's any of it, in the card's units.
    fn ends(&self, q: f32, way: P) -> P {
        let (l, t, r, low) = (self.x as f32, self.y as f32, self.x as f32 + self.w as f32, self.y as f32 + self.h as f32);
        [(l, t), (r, t), (r, low), (l, low)].map(|c| dots(c, way) / q).into_iter().fold((f32::MAX, f32::MIN), |e, v| (e.0.min(v), e.1.max(v)))
    }
}

// --- The light -------------------------------------------------------------------------------------------------------------------------------

/// Which ways vinyl's worked out for: this many each way, from so far round to the left to so far to the right.
const WAYS: usize = 96;
const ROUND: f32 = 1.5;

/// What's done to a color by which way it faces: so many 128ths of it, and so much light.
#[repr(align(16))]
#[derive(Clone, Copy)]
struct Lit([u16; 8]);

fn sharp(v: f32, from: f32, to: f32) -> f32 {
    smooth((v - from) / (to - from))
}

/// The shop's light in vinyl: its window, high on the right, in a streak as `wide` as that along whichever side's turned to it; the foil all round, from
/// below; and what comes through it.
fn vinyl(wide: f32) -> Vec<Lit> {
    (0..WAYS * WAYS)
        .map(|i| {
            let (x, y) = ((i % WAYS) as f32 / (WAYS - 1) as f32 * 2.0 - 1.0, (i / WAYS) as f32 / (WAYS - 1) as f32 * 2.0 - 1.0);
            let (x, y) = (x * ROUND, y * ROUND);
            let round = x.hypot(y);
            let far = round.min(1.0);
            let z = (1.0 - far * far).sqrt();
            let sun = (x * 0.46 - y * 0.62 + z * 0.64).max(0.0);
            // The light goes in at the top and comes out at the foot.
            let through = sharp(y * 0.85 - x * 0.5, 0.20, 0.95) * (1.0 - sharp(far, 0.93, 1.0));
            let mul = 0.58 + 0.52 * sun + 0.42 * through;
            // How much of it's turned to the window: the streak thins out to nothing where it's not.
            let to = (x * 0.62 - y * 0.78) / round.max(1e-3);
            let half = wide * sharp(to, 0.10, 0.75);
            let streak = (1.0 - sharp((round - 0.50).abs(), half, half + 0.09)) * sharp(to, 0.10, 0.40) * 0.96;
            let sheen = (-((x - 0.36).powi(2) + (y + 0.46).powi(2)) / 0.16).exp() * 0.20;
            let foil = sharp(far, 0.72, 0.98) * sharp(y * 0.8 - x * 0.55, 0.0, 0.7);
            let rim = sharp(far, 0.84, 0.97) * (1.0 - foil) * 0.30;
            let add = [255.0, 150.0, 215.0].map(|c| c * foil * 0.42 + 255.0 * (streak + sheen + rim).min(1.0));
            let m = (mul * 128.0) as u16;
            Lit([m, m, m, 128, add[2] as u16, add[1] as u16, add[0] as u16, 0])
        })
        .collect()
}

/// Where in all that a way is, for something blown up so far and with the light moved so far.
struct Facing([u16; 256], [u16; 256]);

impl Facing {
    fn new(blown: f32, (dx, dy): P) -> Facing {
        let of = |by: f32, i: usize| {
            let v = f32::from(i as u8 as i8) / 127.0 * blown + by;
            ((v / ROUND * 0.5 + 0.5).clamp(0.0, 1.0) * (WAYS - 1) as f32 + 0.5) as u16
        };
        Facing(std::array::from_fn(|i| of(dx, i)), std::array::from_fn(|i| of(dy, i) * WAYS as u16))
    }

    #[inline(always)]
    fn at(&self, way: [i8; 2]) -> usize {
        usize::from(self.0[usize::from(way[0] as u8)] + self.1[usize::from(way[1] as u8)])
    }
}

/// `c` in that light.
#[inline(always)]
fn lit(c: Dot, by: &Lit) -> Dot {
    // SAFETY: SSE2 is every x86-64's, and it's sixteen bytes, laid out for it.
    unsafe {
        let c = _mm_unpacklo_epi8(_mm_cvtsi32_si128(i32::from_le_bytes(c)), _mm_setzero_si128());
        let by = _mm_load_si128(by.0.as_ptr().cast());
        let c = _mm_add_epi16(_mm_srli_epi16::<7>(_mm_mullo_epi16(c, by)), _mm_srli_si128::<8>(by));
        _mm_cvtsi128_si32(_mm_packus_epi16(c, c)).to_le_bytes()
    }
}

/// `c` over `p`, `a` of 256.
#[inline(always)]
fn over(p: Dot, c: Dot, a: u32) -> Dot {
    let (p, c) = (u32::from_le_bytes(p), u32::from_le_bytes(c));
    let two = |p: u32, c: u32| ((p & 0xff00ff) * (256 - a) + (c & 0xff00ff) * a + 0x800080) >> 8 & 0xff00ff;
    (two(p, c) | two(p >> 8, c >> 8) << 8).to_le_bytes()
}

/// `p`, `k` of 256 of it.
#[inline(always)]
fn less(p: Dot, k: u32) -> Dot {
    let p = u32::from_le_bytes(p);
    ((((p & 0xff00ff) * k) >> 8 & 0xff00ff) | (((p >> 8 & 0xff) * k) & 0xff00) | 0xff00_0000).to_le_bytes()
}

// --- The card --------------------------------------------------------------------------------------------------------------------------------

/// The card, in its own units, from the hook it hangs on: how far it goes left, up, right and down.
const CARD: [f32; 4] = [-292.0, -18.0, 292.0, 436.0];
/// The pieces the foil's broken into.
const PIECES: usize = 256;

/// The foil, and what's printed or torn on it. Each place on the foil is a piece of it and how far along that piece's rainbow it is.
struct Foil {
    q: f32,
    small: bool,
    w: usize,
    h: usize,
    /// What's there whatever the light: as much of it as there is.
    plain: Vec<Dot>,
    /// Where it is in the rainbows, and how much of that there is, of 256.
    piece: Vec<(u16, u16)>,
    /// How each piece lies, and which of them there's any of.
    lies: Vec<(P, f32)>,
    used: Vec<bool>,
}

/// Which way each piece leans, and where it begins.
fn piece(n: usize) -> (P, f32) {
    let a = chance(n as u32, 11) * TAU;
    ((a.cos(), a.sin()), chance(n as u32, 12))
}

/// The torn paper a sticker leaves behind it: how much of it's torn there, how much of a lip there is round that, and what it's like.
fn torn(p: &Puff, i: usize, (q, small): (f32, bool), n: u32) -> (f32, f32, Rgb) {
    let rough = if small { 0.3 } else { 1.0 };
    let a = 0.6 + chance(n, 5) * 0.5;
    let (s, c) = a.sin_cos();
    // How far in from where it stops, which is ragged, and further in here than there.
    let deep = |x: f32, y: f32| {
        let at = (y.clamp(0.0, p.h as f32 - 1.0) as usize) * p.w + x.clamp(0.0, p.w as f32 - 1.0) as usize;
        let (u, v) = ((x + p.x as f32) / q, (y + p.y as f32) / q);
        let (along, across) = (u * c + v * s, v * c - u * s);
        (-p.out[at] / q - (mist(u, v, 46.0) * 2.2 + mist(along * 0.5, across * 2.0, 40.0) * 2.0 + 2.4) * rough + 0.4, along, across)
    };
    let (x, y) = ((i % p.w) as f32, (i / p.w) as f32);
    let (here, along, across) = deep(x, y);
    let much = (here * q + 0.5).clamp(0.0, 1.0);
    let lip = (1.0 - here.abs() / 1.5).clamp(0.0, 1.0) * (1.0 - much);
    if much <= 0.0 {
        return (0.0, lip, WHITE);
    }
    // Its fibers lie the way it was pulled, it's come off in layers, and what's left round it throws its shade in.
    let hair = mist(along * 0.45 + 9.0, across * 3.2, 44.0) - 0.5;
    let layer = sharp(mist(along * 0.8 + 70.0, across * 1.3, 90.0), 0.50, 0.56);
    let shade = 1.0 - (deep(x + 2.0 * q, y - 2.6 * q).0 * 0.6 + 0.2).clamp(0.0, 1.0);
    let dark = (hair * -0.75 + layer * 0.26 + shade * 0.80).clamp(0.0, 1.0);
    (much, lip, mix([255, 253, 250], [196, 158, 196], if small { dark * 0.3 } else { dark }))
}

impl Foil {
    fn new(q: f32, small: bool) -> Foil {
        let (w, h) = ((((CARD[2] - CARD[0] + 4.0) * q).ceil()) as usize, (((CARD[3] - CARD[1] + 4.0) * q).ceil()) as usize);
        let corner = (CARD[0] - 2.0, CARD[1] - 2.0);
        let mut shape = Easel::new((w, h), q, corner, [0; 3]);
        shape.fill(&Path::round(CARD[0], CARD[1], CARD[2] - CARD[0], CARD[3] - CARD[1], 18.0), WHITE);
        // The hole it hangs by.
        shape.fill(&Path::round(-46.0, -5.0, 92.0, 13.0, 6.5).and(Path::circle((0.0, 0.0), 11.0)), [0; 3]);
        let shape = shape.px();
        // The foil's broken up like ice: each place belongs to the nearest middle of a piece.
        const EACH: f32 = 66.0;
        let middle = |cx: i32, cy: i32| {
            let n = (cy * 16 + cx) as u32;
            ((cx as f32 + 0.1 + 0.8 * chance(n, 1)) * EACH, (cy as f32 + 0.1 + 0.8 * chance(n, 2)) * EACH)
        };
        let mids: Vec<P> = (0..PIECES as i32).map(|n| middle(n % 16, n / 16)).collect();
        let lies: Vec<(P, f32)> = (0..PIECES).map(piece).collect();
        let mut used = vec![false; PIECES];
        let (mut plain, mut pieces) = (vec![[0u8; 4]; w * h], vec![(0u16, 0u16); w * h]);
        // A square of the middles' own grid at a time: the nine there are to choose from are the same all over it.
        let starts = |cell: usize, most: usize| ((((cell as f32 - 1.0) * EACH * q).ceil().max(0.0)) as usize).min(most);
        let (mut best, mut next, mut which) = (Vec::new(), Vec::new(), Vec::new());
        let across: Vec<f32> = (0..w).map(|x| x as f32 / q + EACH).collect();
        for cell in 0..256usize {
            let (cx, cy) = (cell % 16, cell / 16);
            let ((x0, x1), (y0, y1)) = ((starts(cx, w), starts(cx + 1, w)), (starts(cy, h), starts(cy + 1, h)));
            if x0 >= x1 || y0 >= y1 {
                continue;
            }
            let near: [(P, u32); 9] = std::array::from_fn(|i| {
                let n = ((cy + i / 3 + 15) & 15) * 16 + ((cx + i % 3 + 15) & 15);
                (mids[n], n as u32)
            });
            for y in y0..y1 {
                let v = y as f32 / q + EACH;
                for of in [&mut best, &mut next] {
                    of.clear();
                    of.resize(x1 - x0, f32::MAX);
                }
                which.clear();
                which.resize(x1 - x0, 0u32);
                for (m, n) in near {
                    let down = (m.1 - v).powi(2);
                    for (((best, next), which), u) in best.iter_mut().zip(&mut next).zip(&mut which).zip(&across[x0..x1]) {
                        let d = (m.0 - u).powi(2) + down;
                        let nearer = d < *best;
                        *next = next.min(if nearer { *best } else { d });
                        *which = if nearer { n } else { *which };
                        *best = if nearer { d } else { *best };
                    }
                }
                for x in x0..x1 {
                    let i = y * w + x;
                    let cover = f32::from(shape[i][0]) / 255.0;
                    if cover <= 0.0 {
                        continue;
                    }
                    let (u, best, next, which) = (across[x], best[x - x0], next[x - x0], which[x - x0] as usize);
                    let (way, begins) = lies[which];
                    used[which] = true;
                    let along = (u - mids[which].0) * way.0 + (v - mids[which].1) * way.1;
                    let phase = begins + along / 230.0 + mist(u, v, 300.0) * 0.10 + 8.0;
                    let phase = phase - phase as u32 as f32;
                    // A crack between two is a bright line.
                    let crack = if next - best < 240.0 / q { 1.0 - sharp((next.sqrt() - best.sqrt()) * q, 0.0, 1.6) } else { 0.0 };
                    let c = if crack > 0.0 { mix([0; 3], [255, 240, 250], crack * 0.42 * cover) } else { [0; 3] };
                    plain[i] = dot(c, (cover * 255.0) as u8);
                    pieces[i] = ((which << 8) as u16 | (phase * 255.0) as u16, (cover * (1.0 - crack * 0.42) * 256.0) as u16);
                }
            }
        }
        Foil { q, small, w, h, plain, piece: pieces, lies, used }
    }

    /// Its corner, in its pixels from the hook.
    fn corner(&self) -> (i32, i32) {
        (((CARD[0] - 2.0) * self.q) as i32, ((CARD[1] - 2.0) * self.q) as i32)
    }

    /// Where `p` was, torn off.
    fn tear(&mut self, p: &Puff, n: u32) {
        let (ox, oy) = self.corner();
        for i in 0..p.w * p.h {
            if p.out[i] > 0.0 {
                continue;
            }
            let (x, y) = ((i % p.w) as i32 + p.x - ox, (i / p.w) as i32 + p.y - oy);
            if x < 0 || y < 0 || x as usize >= self.w || y as usize >= self.h {
                continue;
            }
            let (much, lip, c) = torn(p, i, (self.q, self.small), n);
            let at = y as usize * self.w + x as usize;
            // Where its edge was the foil's come away clean, and dull.
            let clean = if self.small { 0.0 } else { (-p.out[i]).clamp(0.0, 1.0) * 0.62 };
            for (c, k) in [([148, 26, 112], clean), (WHITE, lip * 0.55), (c, much)] {
                if k > 0.0 {
                    let a = self.plain[at][3];
                    self.plain[at] = over(self.plain[at], dot(c, 255), (k * 256.0) as u32);
                    self.plain[at][3] = a;
                    self.piece[at].1 = (f32::from(self.piece[at].1) * (1.0 - k)) as u16;
                }
            }
        }
    }

    /// The last of `p`, that wouldn't come off: what's furthest the way it was pulled.
    fn keep(&mut self, p: &Puff, pull: P, vinyl: &[Lit]) {
        let (ox, oy) = self.corner();
        let far = |i: usize| (i % p.w) as f32 * pull.0 + (i / p.w) as f32 * pull.1;
        let most = (0..p.w * p.h).filter(|i| p.out[*i] < -1.0).map(far).fold(f32::MIN, f32::max);
        let facing = Facing::new(0.9, (0.0, 0.0));
        for i in (0..p.w * p.h).filter(|i| p.skin[*i][3] > 0) {
            let (x, y) = ((i % p.w) as i32 + p.x - ox, (i / p.w) as i32 + p.y - oy);
            if x < 0 || y < 0 || x as usize >= self.w || y as usize >= self.h {
                continue;
            }
            let (u, v) = (x as f32 / self.q, y as f32 / self.q);
            let deep = 17.0 + mist(u, v, 40.0) * 12.0 - (most - far(i)) / self.q;
            let at = y as usize * self.w + x as usize;
            let a = self.plain[at][3];
            if deep > -5.0 && deep < 0.0 {
                self.plain[at] = less(self.plain[at], 256 - (60.0 * (1.0 + deep / 5.0)) as u32);
            }
            let k = (deep * self.q + 0.5).clamp(0.0, 1.0) * f32::from(p.skin[i][3]) / 255.0;
            if k > 0.0 {
                // Where it tore, it's white all through.
                let c = lit(p.skin[i], &vinyl[facing.at(p.ways[i])]);
                self.plain[at] = over(self.plain[at], over(c, [255; 4], (256.0 * (1.0 - deep / 2.2).clamp(0.0, 1.0)) as u32), (k * 256.0) as u32);
                self.piece[at].1 = (f32::from(self.piece[at].1) * (1.0 - k)) as u16;
            }
            self.plain[at][3] = a;
        }
    }

    /// Its rainbows, as they are with it leaning so far right and down.
    fn rainbows(&self, lean: P) -> Vec<Dot> {
        // Pink, most of the way; and where it catches the light, all the rest at once.
        const BOW: [(f32, Rgb); 12] = [
            (0.0, [206, 44, 140]),
            (0.16, [226, 68, 160]),
            (0.34, [240, 96, 178]),
            (0.48, [252, 138, 198]),
            (0.56, [255, 184, 168]),
            (0.61, [255, 214, 110]),
            (0.67, [122, 226, 176]),
            (0.74, [84, 186, 250]),
            (0.81, [140, 116, 246]),
            (0.88, [210, 76, 206]),
            (0.94, [226, 66, 166]),
            (1.0, [206, 44, 140]),
        ];
        // On a set it's all but only pink, deep enough for white to show on it.
        let ramp: Vec<Dot> = (0..256).map(|i| along(&BOW, i as f32 / 256.0)).map(|c| dot(if self.small { mix(c, [226, 62, 152], 0.55) } else { c }, 255)).collect();
        let mut out = vec![[0; 4]; PIECES * 256];
        for (n, out) in out.as_chunks_mut::<256>().0.iter_mut().enumerate().filter(|(n, _)| self.used[*n]) {
            let (way, begins) = self.lies[n];
            let by = way.0 * lean.0 + way.1 * lean.1;
            // Now and then one of them faces the window.
            let flash = smooth(1.0 - ((by * 1.7 + begins * 5.3).rem_euclid(1.0) - 0.5).abs() * 9.0) * if self.small { 0.0 } else { 0.45 };
            let (by, flash) = ((by * 256.0).rem_euclid(256.0) as usize & 255, (flash * 256.0) as u32);
            for (out, c) in out.iter_mut().zip(ramp[by..].iter().chain(&ramp[..by])) {
                *out = if flash == 0 { *c } else { over(*c, [255; 4], flash) };
            }
        }
        out
    }

    fn light(&self, lean: P, out: &mut Vec<Dot>) {
        let bows = self.rainbows(lean);
        out.clear();
        out.extend(self.plain.iter().zip(&self.piece).map(|(p, (at, k))| {
            let (c, k) = (u32::from_le_bytes(bows[usize::from(*at)]), u32::from(*k));
            let c = (((c & 0xff00ff) * k) >> 8 & 0xff00ff) | (((c >> 8 & 0xff) * k) & 0xff00);
            u32::from_le_bytes(*p).wrapping_add(c).to_le_bytes()
        }));
    }
}

/// `p`, lying on the card in that light, and standing so far off it; but for what's bent off it, of so many pixels a unit.
fn stuck(p: &Puff, on: &mut [Dot], (w, h): (usize, usize), (ox, oy): (i32, i32), (vinyl, facing): (&[Lit], &Facing), stands: f32, but: Option<(&Bend, f32)>) {
    let deep = (stands.max(0.0) * 256.0) as u32;
    for y in 0..p.h {
        let (cy, from) = (y as i32 + p.y - oy, p.x - ox);
        if cy < 0 || cy as usize >= h {
            continue;
        }
        let (mut skip, mut end) = ((-from).max(0) as usize, ((w as i32 - from).max(0) as usize).min(p.w));
        if let Some((b, q)) = but {
            // As far along the row as it's still on the card.
            let stops = (((b.from - (y as i32 + p.y) as f32 / q * b.along.1) / b.along.0) * q - p.x as f32).clamp(0.0, p.w as f32) as usize;
            if b.along.0 > 0.0 { end = end.min(stops) } else { skip = skip.max(stops) }
        }
        if skip >= end {
            continue;
        }
        let row = &mut on[cy as usize * w + (from + skip as i32) as usize..][..end - skip];
        let at = y * p.w + skip..y * p.w + end;
        for (((out, c), way), shade) in row.iter_mut().zip(&p.skin[at.clone()]).zip(&p.ways[at.clone()]).zip(&p.shade[at]) {
            let shade = ((u32::from(*shade) * deep) >> 8).min(255);
            if c[3] == 0 {
                if shade > 0 {
                    let a = out[3];
                    *out = less(*out, 256 - shade);
                    out[3] = a;
                }
                continue;
            }
            let now = lit(*c, &vinyl[facing.at(*way)]);
            let a = out[3];
            *out = if c[3] == 255 { now } else { over(less(*out, 256 - shade), now, u32::from(c[3]) + 1) };
            out[3] = a;
        }
    }
}

/// The shade of `p` alone, moved by so many pixels, `k` of it.
fn shade(p: &Puff, on: &mut [Dot], (w, h): (usize, usize), (ox, oy): (i32, i32), by: P, k: f32) {
    let (left, top, k) = (p.x - ox + by.0 as i32, p.y - oy + by.1 as i32, (k.clamp(0.0, 1.0) * 256.0) as u32);
    for y in 0..p.h {
        let to = y as i32 + top;
        if to < 0 || to as usize >= h {
            continue;
        }
        let (skip, end) = ((-left).max(0) as usize, ((w as i32 - left).max(0) as usize).min(p.w));
        if skip >= end {
            continue;
        }
        let row = &mut on[to as usize * w + (left + skip as i32) as usize..][..end - skip];
        for (out, dark) in row.iter_mut().zip(&p.shade[y * p.w + skip..y * p.w + end]) {
            let a = out[3];
            *out = over(*out, dot([84, 20, 92], 255), (u32::from(*dark) * k) >> 8);
            out[3] = a;
        }
    }
}

// --- What there was --------------------------------------------------------------------------------------------------------------------------

/// The eight that go. Each is about a hundred units across, round its own middle.
fn thing(n: usize) -> Art {
    let line = |points: &[P], wide: f32| Path::ribbon(points, |_| wide);
    match n {
        // A guitar.
        0 => {
            let m = put(0.0, 0.0, 0.92, 0.55);
            let body = Path::svg("M0 -14C10 -20 22 -14 21 -2C20 6 18 9 22 16C30 26 27 48 0 48C-27 48 -30 26 -22 16C-18 9 -20 6 -21 -2C-22 -14 -10 -20 0 -14Z");
            let mut art = Art::default().and(body, [255, 142, 30], [226, 52, 20]);
            art = art.and(Path::rect(-4.5, -56.0, 9.0, 62.0), [120, 58, 30], [88, 36, 22]).and(soft(&[(-10.0, -78.0), (10.0, -78.0), (7.0, -54.0), (-7.0, -54.0)], 4.0), [255, 196, 70], [240, 130, 30]);
            art = art.and(Path::circle((0.0, 12.0), 7.5), [70, 24, 20], [50, 14, 20]).and(Path::round(-11.0, 32.0, 22.0, 5.0, 2.0), [70, 24, 20], [50, 14, 20]);
            art = art.weld(line(&[(-7.0, -54.0), (7.0, -54.0)], 1.6)).weld(line(&[(-4.8, -14.0), (4.8, -14.0)], 1.6));
            moved(art, &m)
        }
        1 => Art::default().and(soft(&star(5, 52.0, 24.0), 7.0), [255, 226, 70], [255, 164, 10]),
        2 => Art::default().and(Path::svg("M0 46C-14 30 -50 12 -50 -14A25.5 25.5 0 0 1 0 -26A25.5 25.5 0 0 1 50 -14C50 12 14 30 0 46Z"), [255, 74, 90], [206, 14, 44]),
        3 => Art::default().and(soft(&[(10.0, -56.0), (-32.0, 8.0), (-6.0, 8.0), (-16.0, 56.0), (34.0, -14.0), (8.0, -14.0), (28.0, -56.0)], 5.0), [110, 236, 255], [22, 140, 222]),
        // A boombox.
        4 => Art::default()
            .and(Path::round(-34.0, -44.0, 68.0, 30.0, 9.0), [60, 66, 92], [40, 44, 66])
            .and(Path::round(-23.0, -34.0, 46.0, 30.0, 4.0), WHITE, WHITE)
            .and(Path::round(-54.0, -24.0, 108.0, 62.0, 9.0), [52, 210, 180], [10, 142, 128])
            .and(Path::circle((-32.0, 10.0), 18.0), [44, 48, 70], [30, 32, 50])
            .and(Path::circle((32.0, 10.0), 18.0), [44, 48, 70], [30, 32, 50])
            .and(Path::circle((-32.0, 10.0), 8.0), [255, 214, 60], [250, 160, 20])
            .and(Path::circle((32.0, 10.0), 8.0), [255, 214, 60], [250, 160, 20])
            .and(Path::round(-10.0, -2.0, 20.0, 14.0, 3.0), [255, 246, 220], [255, 230, 190])
            .weld(Path::ring((-32.0, 10.0), 19.0, 1.8, 0.0, TAU))
            .weld(Path::ring((32.0, 10.0), 19.0, 1.8, 0.0, TAU)),
        // A microphone.
        5 => {
            let art = Art::default()
                .and(soft(&[(-12.0, -14.0), (12.0, -14.0), (6.0, 60.0), (-6.0, 60.0)], 5.0), [150, 90, 210], [94, 48, 146])
                .and(Path::circle((0.0, -34.0), 23.0), [236, 240, 250], [150, 158, 184])
                .and(Path::round(-16.0, -20.0, 32.0, 10.0, 4.0), [255, 214, 60], [250, 160, 20])
                .weld(line(&[(-24.0, -20.5), (24.0, -20.5)], 1.6))
                .weld(line(&[(-24.0, -9.5), (24.0, -9.5)], 1.6));
            moved(art, &put(0.0, 0.0, 0.95, 0.6))
        }
        // A drum kit.
        6 => Art::default()
            .and(line(&[(-44.0, -34.0), (-34.0, 46.0)], 4.0), [120, 124, 150], [90, 94, 120])
            .and(line(&[(44.0, -34.0), (34.0, 46.0)], 4.0), [120, 124, 150], [90, 94, 120])
            .and(Path::ellipse((-42.0, -36.0), 20.0, 6.0), [255, 230, 110], [240, 160, 20])
            .and(Path::ellipse((42.0, -36.0), 20.0, 6.0), [255, 230, 110], [240, 160, 20])
            .and(Path::round(-31.0, -36.0, 29.0, 26.0, 6.0), [70, 150, 240], [26, 92, 178])
            .and(Path::round(2.0, -36.0, 29.0, 26.0, 6.0), [70, 150, 240], [26, 92, 178])
            .and(Path::circle((0.0, 18.0), 32.0), [60, 136, 230], [22, 80, 170])
            .and(Path::circle((0.0, 18.0), 24.0), [255, 252, 240], [236, 226, 236])
            .weld(Path::ring((0.0, 18.0), 32.0, 1.8, 0.0, TAU))
            .weld(line(&[(0.0, -38.0), (0.0, -12.0)], 1.8)),
        // A pair of dark glasses.
        _ => Art::default()
            .and(Path::svg("M-56 -22C-40 -26 -16 -26 -6 -20C-2 -18 2 -18 6 -20C16 -26 40 -26 56 -22L54 -8C52 14 44 24 30 24C16 24 8 14 5 -4C3 -8 -3 -8 -5 -4C-8 14 -16 24 -30 24C-44 24 -52 14 -54 -8Z"), [255, 90, 180], [224, 26, 120])
            .and(Path::svg("M-47 -15C-36 -18 -20 -18 -11 -14C-10 4 -18 17 -30 17C-42 17 -46 6 -47 -15Z"), [60, 40, 90], [140, 80, 190])
            .and(Path::svg("M47 -15C36 -18 20 -18 11 -14C10 4 18 17 30 17C42 17 46 6 47 -15Z"), [60, 40, 90], [140, 80, 190]),
    }
}

fn moved(art: Art, m: &Map) -> Art {
    Art { print: art.print.into_iter().map(|(p, a, b)| (p.moved(m), a, b)).collect(), weld: art.weld.into_iter().map(|p| p.moved(m)).collect() }
}

fn star(points: usize, outer: f32, inner: f32) -> Vec<P> {
    (0..points * 2).map(|i| (i as f32 / points as f32 * PI - PI / 2.0, if i % 2 == 0 { outer } else { inner })).map(|(a, r)| (a.cos() * r, a.sin() * r)).collect()
}

/// The one that doesn't: a music stand, from the middle of the top of its desk.
fn stand() -> Art {
    let leg = |x: f32, y: f32| Path::ribbon(&[(0.0, 170.0), (x, y)], |_| 13.0);
    let (dark, darker) = ([150, 144, 194], [122, 114, 172]);
    let mut art = Art::default()
        .and(leg(0.0, 226.0), dark, darker)
        .and(leg(-58.0, 218.0), dark, darker)
        .and(leg(58.0, 218.0), dark, darker)
        .and(Path::circle((0.0, 227.0), 9.0), VIOLET, VIOLET)
        .and(Path::circle((-58.0, 219.0), 9.0), VIOLET, VIOLET)
        .and(Path::circle((58.0, 219.0), 9.0), VIOLET, VIOLET)
        .and(Path::rect(-7.5, 108.0, 15.0, 68.0), LILAC, dark)
        // What it's put higher and lower with: a collar, and the screw in that.
        .and(Path::rect(10.0, 143.5, 14.0, 8.0), dark, darker)
        .and(Path::round(20.0, 137.0, 12.0, 21.0, 6.0), VIOLET, VIOLET)
        .and(Path::round(-14.0, 138.0, 28.0, 19.0, 7.0), VIOLET, VIOLET)
        // Its desk, wider than it's high and widest at the top, and the ledge that music stands on.
        .and(soft(&[(-86.0, 0.0), (86.0, 0.0), (77.0, 104.0), (-77.0, 104.0)], 17.0), [206, 202, 238], LILAC)
        .and(Path::round(-88.0, 97.0, 176.0, 19.0, 9.5), dark, [138, 130, 186]);
    for (x, y, r) in EYES {
        art = art.and(Path::circle((x - 1.5, y + 3.0), r + 1.0), [120, 108, 164], [132, 122, 176]);
    }
    let smile = [("M-47 62C-24 73 24 73 47 62C45 82 24 94 0 94C-24 94 -45 82 -47 62Z", [70, 22, 100], [96, 34, 126]), ("M-42 65.5C-22 74 22 74 42 65.5C41 70 39 74 36 77C16 82 -16 82 -36 77C-39 74 -41 70 -42 65.5Z", WHITE, WHITE)];
    for (d, top, foot) in smile {
        art = art.and(Path::svg(d).moved(&Map::shift(-9.0, 0.0)), top, foot);
    }
    art.weld(Path::ribbon(&[(-90.0, 97.0), (90.0, 97.0)], |_| 1.8))
        .weld(Path::ribbon(&[(-9.0, 117.0), (9.0, 117.0)], |_| 1.8))
        .weld(Path::ribbon(&[(-15.0, 138.0), (15.0, 138.0)], |_| 1.8))
        .weld(Path::ribbon(&[(-15.0, 157.0), (15.0, 157.0)], |_| 1.8))
}

// --- Peeling ---------------------------------------------------------------------------------------------------------------------------------

/// How a sticker's bent off the card: from a line across it on, round so far, and straight on from there. All of it in the card's units.
#[derive(Clone, Copy)]
struct Bend {
    /// Which way across the sticker its loose end is, one long; and how far that way it leaves the card.
    along: P,
    from: f32,
    round: f32,
    most: f32,
    /// The place it's seen from over.
    over: P,
}

/// How far off the card the eye is.
const EYE: f32 = 520.0;

fn dots(a: P, b: P) -> f32 {
    a.0 * b.0 + a.1 * b.1
}

impl Bend {
    /// What's `u` of the way along it: how far along the card that's now over, how far off it, and which way it faces.
    fn curve(&self, u: f32) -> (f32, f32, f32) {
        let far = u - self.from;
        if far <= 0.0 || self.most <= 0.0 {
            return (u, 0.0, 0.0);
        }
        let a = (far / self.round).min(self.most);
        let on = far - a * self.round;
        (self.from + self.round * a.sin() + on * a.cos(), self.round * (1.0 - a.cos()) + on * a.sin(), a)
    }

    /// How much bigger what's that far off the card is seen.
    fn near(z: f32) -> f32 {
        EYE / (EYE - z).max(60.0)
    }
}

/// The light on a sticker that's bent: each place's color, as much of it as there is, from `after` before where it's bent on.
fn shone(p: &Puff, q: f32, vinyl: &[Lit], blown: f32, (dx, dy): P, (b, after): (&Bend, f32), out: &mut Vec<Dot>) {
    out.clear();
    out.resize(p.w * p.h, [0; 4]);
    let facing = Facing::new(blown, (dx, dy));
    let (ax, ay) = b.along;
    let put = |v: f32| ((v / ROUND * 0.5 + 0.5).clamp(0.0, 1.0) * (WAYS - 1) as f32 + 0.5) as usize;
    let first = p.x as f32 / q * ax + p.y as f32 / q * ay;
    let turns: Vec<(f32, f32)> = (0..256).map(|i| b.curve(b.from + i as f32).2.sin_cos()).collect();
    for (y, (from, to)) in p.rows.iter().enumerate() {
        // Only what's off the card, and a little before that.
        let (mut from, mut to) = (*from, *to);
        let leaves = ((b.from - after - first) * q - y as f32 * ay) / ax;
        if ax > 0.0 { from = from.max(leaves.max(0.0) as usize) } else { to = to.min(leaves.max(0.0) as usize + 1) }
        for x in from..to {
            let i = y * p.w + x;
            let (c, way) = (p.skin[i], p.ways[i]);
            let u = first + (x as f32 * ax + y as f32 * ay) / q - b.from;
            let at = if u <= 0.0 {
                facing.at(way)
            } else {
                let (sin, cos) = turns[(u as usize).min(255)];
                let way = way.map(|v| f32::from(v) / 127.0 * blown);
                let (on, side) = (way[0] * ax + way[1] * ay, way[1] * ax - way[0] * ay);
                let on = on * cos - (1.0 - on * on - side * side).max(0.0).sqrt() * sin;
                put(on * ay + side * ax + dy) * WAYS + put(on * ax - side * ay + dx)
            };
            let (now, a) = (lit(c, &vinyl[at]), u32::from(c[3]));
            out[i] = if a == 255 { now } else { [0, 1, 2, 3].map(|i| if i == 3 { c[3] } else { (u32::from(now[i]) * a / 255) as u8 }) };
        }
    }
}

/// How far `p` gets, bent like that: four corners round all that's seen of it, in the card's units.
fn reaches(p: &Puff, q: f32, bend: &Bend) -> [P; 4] {
    let (a, b) = (bend.along, (-bend.along.1, bend.along.0));
    let (ca, cb) = (dots(bend.over, a), dots(bend.over, b));
    let ((u0, u1), (v0, v1)) = (p.ends(q, a), p.ends(q, b));
    let (mut from, mut to, mut big) = (f32::MAX, f32::MIN, 1.0f32);
    for i in 0..=24 {
        let (x, z, _) = bend.curve(lerp(u0, u1, i as f32 / 24.0));
        let near = Bend::near(z);
        let on = ca + (x - ca) * near;
        (from, to, big) = (from.min(on), to.max(on), big.max(near));
    }
    let (s0, s1) = (cb + (v0 - cb) * big, cb + (v1 - cb) * big);
    [(from, s0), (to, s0), (to, s1), (from, s1)].map(|(on, side)| (on * a.0 + side * b.0, on * a.1 + side * b.1))
}

/// `p` bent, with that light on it, laid by `put`: which of the picture's pixels, and what's to go over it. `map` is from the card's units to those.
/// Only what's past `after` along it is.
fn laid(p: &Puff, q: f32, lit: &[Dot], (bend, after): (&Bend, f32), map: &Map, (w, h): (usize, usize), mut put: impl FnMut(usize, Dot)) {
    let (a, b) = (bend.along, (-bend.along.1, bend.along.0));
    let ((u0, u1), (v0, v1)) = (p.ends(q, a), p.ends(q, b));
    let u0 = u0.max(after);
    if u0 >= u1 {
        return;
    }
    let (ca, cb) = (dots(bend.over, a), dots(bend.over, b));
    let n = ((u1 - u0).ceil() as usize).clamp(1, 1500) + 1;
    // Along it: where each place is seen, how far along the sticker that is, how much smaller than it's seen and which way it faces.
    let line: Vec<[f32; 4]> = (0..n)
        .map(|i| {
            let u = u0 + (u1 - u0) * i as f32 / (n - 1) as f32;
            let (x, z, turn) = bend.curve(u);
            let near = Bend::near(z);
            [ca + (x - ca) * near, u, 1.0 / near, turn]
        })
        .collect();
    let back = map.inverse();
    let scale = (map.0[0].hypot(map.0[3]) + map.0[1].hypot(map.0[4])) * 0.5;
    let mut i = 0;
    while i + 1 < n {
        // As far as it goes one way: its face, or once it's turned over, its back.
        let face = line[i + 1][0] >= line[i][0];
        let mut j = i + 1;
        while j + 1 < n && (line[j + 1][0] >= line[j][0]) == face {
            j += 1;
        }
        let part = &line[i..=j];
        i = j;
        let here = |n: usize| if face { part[n] } else { part[part.len() - 1 - n] };
        let (from, to) = (here(0)[0], here(part.len() - 1)[0]);
        let long = to - from;
        let mut table = vec![[0.0f32; 3]; (long.ceil() as usize).min(3000) + 2];
        let mut at = 0;
        for (k, v) in table.iter_mut().enumerate() {
            let want = from + k as f32;
            while at + 2 < part.len() && here(at + 1)[0] < want {
                at += 1;
            }
            let (one, two) = (here(at), here(at + 1));
            let k = ((want - one[0]) / (two[0] - one[0]).max(1e-4)).clamp(0.0, 1.0);
            *v = [1, 2, 3].map(|n| one[n] + (two[n] - one[n]) * k);
        }
        // Where in its own picture a place is, in 65536ths of its pixels.
        let of = |on: f32, side: f32| -> [i32; 2] {
            let on = on.clamp(0.0, (table.len() - 2) as f32);
            let k = on as usize;
            let (one, two, f) = (&table[k], &table[k + 1], on - k as f32);
            let (u, v) = (one[0] + (two[0] - one[0]) * f, cb + side * (one[1] + (two[1] - one[1]) * f));
            [((u * a.0 + v * b.0) * q - p.x as f32 - 0.5).clamp(-9000.0, 9000.0), ((u * a.1 + v * b.1) * q - p.y as f32 - 0.5).clamp(-9000.0, 9000.0)].map(|v| (v * 65536.0) as i32)
        };
        let big = part.iter().map(|p| 1.0 / p[2]).fold(1.0, f32::max);
        let (s0, s1) = ((v0 - cb).min((v0 - cb) * big), (v1 - cb).max((v1 - cb) * big));
        let corners = [(from, s0), (to, s0), (to, s1), (from, s1)].map(|(on, side)| map.at((on * a.0 + (side + cb) * b.0, on * a.1 + (side + cb) * b.1)));
        if !corners.iter().all(|c| (c.0 + c.1).is_finite()) {
            return;
        }
        let (y0, y1) = corners.iter().fold((f32::MAX, f32::MIN), |e, c| (e.0.min(c.1), e.1.max(c.1)));
        let (don, dside) = (back.0[0] * a.0 + back.0[3] * a.1, back.0[0] * b.0 + back.0[3] * b.1);
        for y in y0.floor().clamp(0.0, h as f32) as usize..y1.ceil().clamp(0.0, h as f32) as usize {
            let start = back.at((0.5, y as f32 + 0.5));
            let (on, side) = (dots(start, a) - from, dots(start, b) - cb);
            // From where to where along the row it's any of it.
            let (mut x0, mut x1) = (0.0f32, w as f32);
            for (at, by, low, high) in [(on, don, -1.0, long + 1.0), (side, dside, s0, s1)] {
                if by.abs() > 1e-6 {
                    let (one, two) = ((low - at) / by, (high - at) / by);
                    (x0, x1) = (x0.max(one.min(two)), x1.min(one.max(two) + 1.0));
                } else if at < low || at > high {
                    x1 = -1.0;
                }
            }
            if x0 >= x1 {
                continue;
            }
            const RUN: usize = 8;
            let (x0, x1) = (x0 as usize, (x1 as usize).min(w));
            let mut now = of(on + don * x0 as f32, side + dside * x0 as f32);
            for x in (x0..x1).step_by(RUN) {
                let next = of(on + don * (x + RUN) as f32, side + dside * (x + RUN) as f32);
                let (du, dv) = ((next[0] - now[0]) / RUN as i32, (next[1] - now[1]) / RUN as i32);
                let [mut u, mut v] = now;
                now = next;
                // The back of it's lighter the further it is from where it turns over, and the more it faces us.
                let along = on + don * x as f32;
                let shade = if face { 0.0 } else { 0.74 - 0.20 * table[(along.max(0.0) as usize).min(table.len() - 1)][2].cos() + 0.12 * (1.0 - along / long).clamp(0.0, 1.0) };
                for x in x..(x + RUN).min(x1) {
                    let (at_u, at_v) = (u, v);
                    (u, v) = (u + du, v + dv);
                    if at_u < 0 || at_v < 0 || at_u >> 16 >= p.w as i32 - 1 || at_v >> 16 >= p.h as i32 - 1 {
                        continue;
                    }
                    let mut c = between(lit, p.w, at_u, at_v);
                    if c[3] == 0 {
                        continue;
                    }
                    if !face {
                        // White paper, darker the further it's from facing us.
                        let k = shade * f32::from(c[3]);
                        c = [(250.0 * k / 255.0) as u8, (242.0 * k / 255.0) as u8, (246.0 * k / 255.0) as u8, c[3]];
                    }
                    // Where it turns over is an edge as well.
                    let here = on + don * x as f32;
                    let cover = here.min(long - here) * scale + 0.5;
                    if cover < 1.0 {
                        c = c.map(|v| (f32::from(v) * cover.max(0.0)) as u8);
                    }
                    put(y * w + x, c);
                }
            }
        }
    }
}

/// `c`, as much of it as there is, over `p`.
#[inline(always)]
fn laid_on(p: &mut Dot, c: Dot) {
    if c[3] >= 253 {
        *p = [c[0], c[1], c[2], 255];
        return;
    }
    let was = less(*p, 256 - u32::from(c[3]));
    *p = [c[0].saturating_add(was[0]), c[1].saturating_add(was[1]), c[2].saturating_add(was[2]), 255];
}

/// The same, where there may be nothing yet under it.
#[inline(always)]
fn laid_in(p: &mut Dot, c: Dot) {
    let k = 256 - u32::from(c[3]) - u32::from(c[3] >> 7);
    *p = [0, 1, 2, 3].map(|i| c[i].saturating_add(((u32::from(p[i]) * k) >> 8) as u8));
}

/// A picture `w` pixels wide smeared back along the way it's come, `by` pixels, as it is with the shutter open: mixed with itself half that way
/// off, then a quarter, and so on, so that a few goes leave no steps in it however far it's come. `other`'s only room to do it in.
fn smeared(px: &mut Vec<Dot>, other: &mut Vec<Dot>, w: usize, by: P) {
    other.clear();
    other.resize(px.len(), [0; 4]);
    let Some(h) = px.len().checked_div(w) else { return };
    let mut share = 0.5;
    loop {
        let (dx, dy) = ((by.0 * share).round() as i32, (by.1 * share).round() as i32);
        if dx == 0 && dy == 0 {
            return;
        }
        for (y, to) in other.chunks_exact_mut(w).enumerate() {
            let here = &px[y * w..][..w];
            let from = y as i32 + dy;
            let there = if from >= 0 && (from as usize) < h { &px[from as usize * w..][..w] } else { &[][..] };
            // Where there's something so far off to mix it with, and either side of that where there's nothing.
            let (first, end) = ((-dx).clamp(0, w as i32) as usize, (w as i32 - dx).clamp(0, w as i32) as usize);
            let (first, end) = if there.is_empty() { (0, 0) } else { (first, end) };
            let half = |p: &Dot| ((u32::from_le_bytes(*p) >> 1) & 0x7f7f_7f7f).to_le_bytes();
            to[..first].iter_mut().zip(here).for_each(|(to, p)| *to = half(p));
            to[end..].iter_mut().zip(&here[end..]).for_each(|(to, p)| *to = half(p));
            if first < end {
                for ((to, a), b) in to[first..end].iter_mut().zip(&here[first..end]).zip(&there[(first as i32 + dx) as usize..]) {
                    let (a, b) = (u32::from_le_bytes(*a), u32::from_le_bytes(*b));
                    *to = ((a & b) + (((a ^ b) >> 1) & 0x7f7f_7f7f)).to_le_bytes();
                }
            }
        }
        std::mem::swap(px, other);
        share *= 0.5;
    }
}

// --- Pictures hung in the room ---------------------------------------------------------------------------------------------------------------

/// Two pixels side by side, and the two under them, mixed one way: down.
#[inline(always)]
fn sides(px: &[Dot], w: usize, u: i32, v: i32) -> __m128i {
    let at = (v >> 16) as usize * w + (u >> 16) as usize;
    // SAFETY: SSE2 is every x86-64's, and both loads are of eight bytes that are there: the first two pixels of these and the last two.
    unsafe {
        let Some(px) = px.get(at..at + w + 2) else { return _mm_setzero_si128() };
        let zero = _mm_setzero_si128();
        let (top, low) = (_mm_unpacklo_epi8(_mm_loadl_epi64(px.as_ptr().cast()), zero), _mm_unpacklo_epi8(_mm_loadl_epi64(px.as_ptr().add(w).cast()), zero));
        _mm_add_epi16(top, _mm_srai_epi16::<7>(_mm_mullo_epi16(_mm_sub_epi16(low, top), _mm_set1_epi16(((v >> 9) & 127) as i16))))
    }
}

/// Four pixels of `px` round each of two places in it, in 65536ths, mixed.
#[inline(always)]
fn between_two(px: &[Dot], w: usize, [u, v]: [i32; 2], [du, dv]: [i32; 2]) -> [Dot; 2] {
    let (one, two) = (sides(px, w, u, v), sides(px, w, u + du, v + dv));
    // SAFETY: SSE2 is every x86-64's.
    unsafe {
        let (left, right) = (_mm_unpacklo_epi64(one, two), _mm_unpackhi_epi64(one, two));
        let by = _mm_unpacklo_epi64(_mm_set1_epi16(((u >> 9) & 127) as i16), _mm_set1_epi16((((u + du) >> 9) & 127) as i16));
        let c = _mm_add_epi16(left, _mm_srai_epi16::<7>(_mm_mullo_epi16(_mm_sub_epi16(right, left), by)));
        let c = _mm_packus_epi16(c, c);
        [_mm_cvtsi128_si32(c).to_le_bytes(), _mm_cvtsi128_si32(_mm_srli_si128::<4>(c)).to_le_bytes()]
    }
}

/// The same, round one.
#[inline(always)]
fn between(px: &[Dot], w: usize, u: i32, v: i32) -> Dot {
    let c = sides(px, w, u, v);
    // SAFETY: SSE2 is every x86-64's.
    unsafe {
        let c = _mm_add_epi16(c, _mm_srai_epi16::<7>(_mm_mullo_epi16(_mm_sub_epi16(_mm_unpackhi_epi64(c, c), c), _mm_set1_epi16(((u >> 9) & 127) as i16))));
        _mm_cvtsi128_si32(_mm_packus_epi16(c, c)).to_le_bytes()
    }
}

/// A picture to be hung: how big it is, where its corner is on its own plane, and how many pixels a unit of that is.
struct Hanging<'a> {
    px: &'a [Dot],
    w: usize,
    h: usize,
    corner: P,
    q: f32,
    /// Where there's no edge or hole in it: from left and top to right and foot, in 65536ths of its pixels.
    solid: [i32; 4],
}

/// From where to where along each row there's nothing to be seen but what's inside these four corners.
fn behind(corners: [P; 4], (w, h): (usize, usize)) -> Vec<(usize, usize)> {
    let row = |y: f32| {
        let (mut from, mut to) = (f32::MAX, f32::MIN);
        for i in 0..4 {
            let (a, b) = (corners[i], corners[(i + 1) % 4]);
            if (a.1 <= y) != (b.1 <= y) {
                let x = a.0 + (b.0 - a.0) * (y - a.1) / (b.1 - a.1);
                (from, to) = (from.min(x), to.max(x));
            }
        }
        if from < to { ((from.max(0.0).ceil() as usize).min(w), (to.max(0.0) as usize).min(w)) } else { (0, 0) }
    };
    (0..h).map(|y| row(y as f32 + 0.5)).collect()
}

/// `of`, hung in the room as `place` has it, over what's there; but where `but` says, row by row, that there'll be something before it.
fn hung(px: &mut [Dot], (wide, k): (usize, f32), of: &Hanging, place: &Card, but: &[(usize, usize)]) {
    const RUN: usize = 16;
    let b = place.back();
    let on = |x: f32, y: f32| -> [i32; 2] {
        let over = 1.0 / (b[6] * x + b[7] * y + b[8]);
        [((b[0] * x + b[1] * y + b[2]) * over - of.corner.0) * of.q - 0.5, ((b[3] * x + b[4] * y + b[5]) * over - of.corner.1) * of.q - 0.5].map(|p| (p.clamp(-8000.0, 8000.0) * 65536.0) as i32)
    };
    let (most_u, most_v) = ((of.w as i32 - 1) << 16, (of.h as i32 - 1) << 16);
    let unit = 1.0 / k;
    for (y, row) in px.chunks_exact_mut(wide).enumerate() {
        let v = (y as f32 + 0.5) * unit;
        let mut here = on(0.5 * unit, v);
        for (n, part) in row.chunks_mut(RUN).enumerate() {
            let next = on((((n + 1) * RUN) as f32 + 0.5) * unit, v);
            let (from, [mut u, mut v]) = (here, here);
            here = next;
            if but.get(y).is_some_and(|b| n * RUN >= b.0 && (n + 1) * RUN <= b.1) {
                continue;
            }
            let (du, dv) = ((next[0] - from[0]) / RUN as i32, (next[1] - from[1]) / RUN as i32);
            // Where all of the run's well inside it, there's nothing to ask of each.
            let solid = |[u, v]: [i32; 2]| u > of.solid[0] && v > of.solid[1] && u < of.solid[2] && v < of.solid[3];
            if solid(from) && solid(next) {
                let (twos, one) = part.as_chunks_mut::<2>();
                for two in twos {
                    *two = between_two(of.px, of.w, [u, v], [du, dv]);
                    (u, v) = (u + du * 2, v + dv * 2);
                }
                for p in one {
                    *p = between(of.px, of.w, u, v);
                }
                continue;
            }
            for p in part {
                if u >= 0 && v >= 0 && u < most_u && v < most_v {
                    let c = between(of.px, of.w, u, v);
                    if c[3] > 0 {
                        laid_on(p, c);
                    }
                }
                (u, v) = (u + du, v + dv);
            }
        }
    }
}

// --- When ------------------------------------------------------------------------------------------------------------------------------------

/// How long it takes a sticker to come off, and to be gone.
const PEEL: f32 = 0.17;
const GONE: f32 = 0.54;
/// When it lifts itself off the card, when it looks one way and the other, and when it lies down again.
const UP_AT: f32 = 3.34;
const LEFT: f32 = 3.98;
const RIGHT: f32 = 4.46;
const DOWN_AT: f32 = 5.10;
const FLAT: f32 = 5.30;
/// When the shop's label goes on.
const LABEL: f32 = 6.24;
/// When it tries again.
const AGAIN: f32 = 7.2;

/// What goes when: each of the eight's own time, the first of them first; and which goes in which place by the turn.
fn rips(small: bool, turn: u32) -> [(usize, f32); 8] {
    const WHEN: [f32; 8] = [0.0, 0.32, 0.58, 0.79, 0.95, 1.07, 1.16, 1.23];
    let mut order: [usize; 8] = std::array::from_fn(|i| i);
    order.sort_by(|a, b| chance(turn, 40 + *a as u32).total_cmp(&chance(turn, 40 + *b as u32)));
    // A set's has to be done with them by the time it holds still.
    let (first, quick) = if small { (0.16, 0.70) } else { (0.62, 1.0) };
    std::array::from_fn(|i| (order[i], first + WHEN[i] * quick))
}

/// How the card hangs `t` in: how far it's turned on its hook, and how far it's swung round and up.
fn swings(t: f32, rips: &[(usize, f32); 8], spots: &[P; 8]) -> [f32; 3] {
    let ring = |since: f32, times: f32, stiff: f32| if since < 0.0 { 0.0 } else { (-since * stiff).exp() * (since * times * TAU).sin() };
    // Somebody's just let go of it.
    let mut out = [2.3 - 4.6 * (-t * 1.7).exp() * (t * 0.95 * TAU).cos(), 7.0 * ring(t + 0.1, 0.8, 1.3), 2.0 * ring(t + 0.1, 1.3, 1.6)];
    for (n, at) in rips {
        // Each one that's pulled off it pulls it along.
        let side = spots[*n].0 / 230.0;
        out[0] += ring(t - at, 1.15, 2.4) * side * 1.0;
        out[1] += ring(t - at, 1.45, 2.2) * -side * 5.0;
        out[2] += ring(t - at, 1.9, 2.6) * 2.6;
    }
    out[0] += ring(t - UP_AT, 0.9, 2.0) * 0.4 - ring(t - FLAT, 1.1, 2.2) * 0.8;
    out[1] += ring(t - UP_AT, 0.7, 1.6) * 2.0 - ring(t - FLAT, 1.3, 2.0) * 3.0;
    out[2] += ring(t - FLAT, 1.9, 2.4) * 2.4 + ring(t - LABEL, 2.0, 2.6) * 2.4;
    out[1] += ring(t - LABEL, 1.4, 2.2) * -2.6;
    // And there's a draft.
    out[1] += (t * 0.95).sin() * 3.0 * smooth(t);
    out[2] += (t * 0.71 + 1.0).sin() * 1.3 * smooth(t);
    out.map(f32::to_radians)
}

/// How it peels its own corner up: how far in from that it's off the card, 0 to 1, and how far round it's rolled, in degrees.
fn peels(t: f32) -> (f32, f32) {
    let shake = (t * 23.0).sin() * 0.6 + (t * 37.0).sin() * 0.4;
    if t < UP_AT {
        return (0.0, 0.0);
    }
    if t < FLAT {
        let up = past(span(t, UP_AT, 0.40), 1.5) * (1.0 - off(span(t, DOWN_AT, FLAT - DOWN_AT)));
        return (up.clamp(0.0, 1.1), 122.0 * up.max(0.0).powf(0.7) + shake * 3.0 * smooth(span(t, UP_AT + 0.4, 0.2)) * (1.0 - span(t, DOWN_AT, 0.1)));
    }
    // It never lies quite flat again.
    let (much, round) = (0.45, 18.0);
    if t < AGAIN {
        return (much, round + 26.0 * hop(span(t, FLAT, 0.18)) + 8.0 * hop(span(t, FLAT + 0.18, 0.14)));
    }
    // Not so far this time; but it waves.
    let up = smooth(span(t, AGAIN, 0.30)) * (1.0 - smooth(span(t, AGAIN + 1.16, 0.40)));
    let wave = hop(span(t, AGAIN + 0.40, 0.28)) + hop(span(t, AGAIN + 0.74, 0.28));
    (much + 0.48 * up, round + up * (56.0 + 72.0 * wave + shake * 3.0))
}

/// The corner it takes hold of, from the middle of the top of its desk.
const CORNER: P = (80.0, 4.0);

/// How near the camera's come to it, 0 to 1.
fn comes(t: f32) -> f32 {
    // It's there, and still, before anything happens.
    smooth(span(t, 2.42, 0.78)) * (1.0 - smooth(span(t, FLAT + 0.26, 0.64)))
}

/// Where its eyes are: right and down, as far as they go being 1.
fn looks(t: f32, rips: &[(usize, f32); 8], spots: &[P; 8], face: P) -> P {
    let mut seen: [(f32, P); 17] = [(f32::MAX, (0.0, 0.0)); 17];
    seen[0] = (-1.0, (0.0, 0.15));
    for (i, (n, at)) in rips.iter().enumerate() {
        let (dx, dy) = (spots[*n].0 - face.0, spots[*n].1 - face.1);
        let l = dx.hypot(dy).max(1.0);
        seen[i + 1] = (at + 0.03, (dx / l, dy / l));
    }
    let last = rips[7].1;
    // Up after the last of them; then at us.
    seen[9] = (last + 0.22, (-0.55, -0.8));
    seen[10] = (last + 0.85, (0.0, 0.1));
    seen[11] = (LEFT, (-1.0, 0.05));
    seen[12] = (RIGHT, (1.0, 0.05));
    seen[13] = (RIGHT + 0.5, (0.0, 0.1));
    seen[14] = (LABEL + 0.05, (-0.95, 0.35));
    seen[15] = (LABEL + 0.75, (0.0, 0.1));
    seen[16] = (AGAIN + 0.40, (0.0, -0.10));
    let now = seen.iter().rposition(|(at, _)| *at <= t).unwrap_or(0);
    let (from, to) = (seen[now.saturating_sub(1)].1, seen[now].1);
    let k = past(span(t, seen[now].0, 0.11), 2.2);
    (lerp(from.0, to.0, k), lerp(from.1, to.1, k))
}

/// How far from there each of the two's been knocked: they're loose, and don't go the same way.
fn rattles(t: f32, eye: usize) -> P {
    let own = eye as f32;
    [(0.0, 0.7), (FLAT - 0.02, 1.7), (LABEL + 0.07, 0.8)].into_iter().filter(|(at, _)| t >= *at).fold((0.0, 0.0), |to, (at, hard)| {
        let since = t - at;
        let (k, a) = (hard * (-since * 4.6).exp(), since * (4.6 - own * 0.9) * TAU);
        (to.0 + k * (a + own * 2.4).sin() * 0.8, to.1 - k * (a * 0.5 + 0.3).sin().abs())
    })
}

// --- The board -------------------------------------------------------------------------------------------------------------------------------

/// Where the eight were on the card and how big; where the stand is, and how big: the board's, and a set's.
const SPOTS: ([P; 8], f32) = ([(-232.0, 236.0), (-136.0, 236.0), (-38.0, 236.0), (56.0, 238.0), (-228.0, 338.0), (-134.0, 338.0), (-38.0, 338.0), (58.0, 342.0)], 0.86);
const SMALL_SPOTS: ([P; 8], f32) = ([(-236.0, 66.0), (-128.0, 64.0), (-14.0, 68.0), (-236.0, 196.0), (-126.0, 200.0), (-14.0, 200.0), (-228.0, 326.0), (-94.0, 326.0)], 0.96);
const STAND: (P, f32) = ((190.0, 180.0), 0.98);
const SMALL_STAND: (P, f32) = ((172.0, 44.0), 1.26);

/// More pixels in the card's own picture than there are in ours, each way.
const FINE: f32 = 1.12;

pub(in super::super) struct Stand {
    made: Option<Made>,
    /// A set's picture before it's made that small.
    big: Option<Stage>,
}

struct Made {
    size: (usize, usize),
    turn: u32,
    q: f32,
    small: bool,
    foil: Foil,
    vinyl: Vec<Lit>,
    /// The same for what's a lot bigger, where so wide a streak would be all there is.
    taut: Vec<Lit>,
    wall: Vec<Dot>,
    letters: Vec<Puff>,
    gone: Vec<Puff>,
    /// Which of their places have been torn so far.
    torn: [bool; 8],
    label: Option<Puff>,
    stand: Puff,
    card: Vec<Dot>,
    own: Vec<Dot>,
    /// What one that's on its way is drawn on, and room to smear it in.
    piece: Vec<Dot>,
    spare: Vec<Dot>,
}

pub(in super::super) fn new(_small: bool) -> Stand {
    Stand { made: None, big: None }
}

fn letters(q: f32) -> Vec<Puff> {
    let make = Make { q, fat: 5.4, edge: 4.2, high: 34.0, rim: WHITE, room: 9.0, fine: false };
    let mut out = Vec::new();
    // On two lines, as even as they'll go, the first one short of the channel's name; or if it's all one word, on the second.
    let text = t::STILL_AVAILABLE.t();
    let words: Vec<&str> = text.split_whitespace().collect();
    let long = |words: &[&str]| words.iter().map(|w| w.chars().count() + 1).sum::<usize>();
    let cut = (1..words.len()).min_by_key(|n| long(&words[..*n]).abs_diff(long(&words[*n..]))).unwrap_or(0);
    let lines = [(words[..cut].join(" "), 26.0f32, 56.0f32, 392.0f32), (words[cut..].join(" "), 103.0, 52.0, 530.0)];
    for (line, y, cap, room) in &lines {
        let w = word(cast_for(line, &FELT), line, 0.30);
        let cap = cap.min(room / w.wide.max(0.1));
        let y = y + (52.0 - cap).max(0.0) * 0.5;
        // Small ones, and those with a lot of strokes in them, would close up if they were as fat.
        let fat = make.fat * (cap / 52.0).min(1.0) * if line.chars().any(|c| c >= '\u{2e80}') { 0.5 } else { 1.0 };
        for l in &w.letters {
            let n = out.len() as u32;
            let turn = (chance(n, 3) - 0.5) * 0.14;
            let mid = ((l.x + l.wide / 2.0) * cap - 266.0, y + cap / 2.0 + (chance(n, 4) - 0.5) * 6.0);
            let m = Map::shift(-l.wide / 2.0, -0.5).then(put(mid.0, mid.1, cap, turn));
            out.push(Puff::new(&Art::default().and(l.path.clone(), [136, 76, 200], VIOLET), &m, &Make { fat, ..make }));
        }
    }
    let l = logo();
    for p in &l.letters {
        out.push(Puff::new(&Art::default().and(p.clone(), [255, 60, 70], [214, 20, 50]), &put(148.0, 25.0, 50.0, 0.05), &Make { fat: 1.5, ..make }));
    }
    out
}

/// The shop's own label, that somebody's had to stick on after.
fn label(q: f32) -> Puff {
    let (w, cap) = fitted(&FELT, t::STILL_UNDER.t(), 16.0, 9.0, 350.0, 0.06);
    let (x, y) = (-274.0, 394.0);
    // This pen's full stops hang halfway up: they're put on the line.
    let letters = w.letters.iter().zip(in_order(t::STILL_UNDER.t()).chars().filter(|c| !c.is_whitespace())).fold(Path::default(), |all, (l, c)| {
        let up = if c == '.' { (1.0 - l.path.bounds()[3]).max(0.0) } else { 0.0 };
        all.and(l.path.moved(&Map::shift(l.x, up)))
    });
    let art = Art::default().and(Path::round(0.0, 0.0, w.wide * cap + 22.0, 29.0, 4.0), [255, 255, 255], [246, 242, 250]).and(letters.moved(&put(11.0, 14.5 - cap * 0.5, cap, 0.0)), VIOLET, VIOLET);
    Puff::new(&art, &put(x, y, 1.0, -0.012), &Make { q, fat: 0.0, edge: 0.0, high: 0.0, rim: WHITE, room: 9.0, fine: false })
}

impl Made {
    fn new(size: (usize, usize), k: f32, small: bool, turn: u32) -> Made {
        let q = k * FINE;
        let make = Make { q, fat: 1.0, edge: if small { 5.5 } else { 4.2 }, high: 34.0, rim: WHITE, room: 9.0, fine: false };
        let ((spots, big), (at, tall)) = if small { (SMALL_SPOTS, SMALL_STAND) } else { (SPOTS, STAND) };
        let gone: Vec<Puff> = (0..8).map(|n| Puff::new(&thing(n), &put(spots[n].0, spots[n].1, big, (chance(n as u32, 6) - 0.5) * 0.16), &make)).collect();
        let stand = Puff::new(&stand(), &put(at.0, at.1, tall, 0.0), &Make { edge: if small { 8.0 } else { 5.0 }, room: 16.0, fine: true, ..make });
        let (letters, label) = if small { (Vec::new(), None) } else { (letters(q), (!t::STILL_UNDER.t().trim().is_empty()).then(|| label(q))) };
        Made { size, turn, q, small, foil: Foil::new(q, small), vinyl: vinyl(0.115), taut: vinyl(0.045), wall: wall(size, k, small), letters, gone, torn: [false; 8], label, stand, card: Vec::new(), own: Vec::new(), piece: Vec::new(), spare: Vec::new() }
    }
}

/// How much more of the wall there is on the right than there's room for, in units: the camera goes that way.
const MORE: f32 = 96.0;

/// The shop's wall, that's all holes, in the shade of the card.
fn wall((w, h): (usize, usize), k: f32, small: bool) -> Vec<Dot> {
    let wide = w as f32 / k;
    let w = w + (MORE * k) as usize;
    let mut s = Stage::new(w, h);
    s.ground(Paint::Along((0.0, 0.0), (wide * 0.5, TALL), &[(0.0, [96, 226, 214]), (0.5, [52, 190, 186]), (1.0, [22, 138, 150])]));
    let each = 46.0;
    let mid = wide / 2.0;
    // The hook's halfway between two rows of the holes.
    let (hook, card) = (hook(mid, small), hangs(small));
    for row in 0..11 {
        for col in -14i32..=17 {
            let at = (mid + (col as f32 + 0.5) * each, hook.1 - 22.0 + row as f32 * each);
            s.fill(&Path::circle((at.0 + 1.0, at.1 + 1.4), 7.6), &Map::ID, [150, 240, 230]);
            s.fill(&Path::circle(at, 7.0), &Map::ID, Paint::Along((at.0, at.1 - 7.0), (at.0, at.1 + 7.0), &[(0.0, [4, 44, 58]), (1.0, [10, 84, 94])]));
        }
    }
    // The card's shade: how far each place is out from it, softly.
    let (sin, cos) = 0.04f32.sin_cos();
    let [left, top, right, foot] = CARD.map(|v| v * card);
    let (half, middle) = (((right - left) / 2.0 - 18.0, (foot - top) / 2.0 - 18.0), ((right + left) / 2.0, (foot + top) / 2.0));
    let mut out = vec![[0; 4]; w * h];
    for (y, (out, px)) in out.chunks_exact_mut(w).zip(s.pixels().as_chunks::<4>().0.chunks_exact(w)).enumerate() {
        let dy = (y as f32 + 0.5) / k - hook.1 - 16.0;
        for (x, (out, p)) in out.iter_mut().zip(px).enumerate() {
            let dx = (x as f32 + 0.5) / k - hook.0 + 11.0;
            let (u, v) = ((dx * cos + dy * sin - middle.0).abs() - half.0, (dy * cos - dx * sin - middle.1).abs() - half.1);
            let far = (u.max(0.0).powi(2) + v.max(0.0).powi(2)).sqrt() + u.max(v).min(0.0) - 18.0;
            *out = less(*p, 256 - (smooth(0.5 - far / 34.0) * 140.0) as u32);
        }
    }
    out
}

/// Where the hook is: a set's is higher, as all of its picture's seen.
fn hook(mid: f32, small: bool) -> P {
    (mid + 9.0, if small { 27.0 } else { 44.0 })
}

/// How big the card is as it hangs there: no bigger than leaves what's printed on it in title safe, and the card itself in action safe.
fn hangs(small: bool) -> f32 {
    if small { 1.0 } else { 0.92 }
}

/// From the card's own units to the picture's pixels, as it is round `at`: near enough for something no bigger than a sticker.
fn pinned(place: &Card, at: P, k: f32) -> Map {
    let (o, x, y) = (place.at(at), place.at((at.0 + 40.0, at.1)), place.at((at.0, at.1 + 40.0)));
    let [a, b, d, e] = [x.0 - o.0, y.0 - o.0, x.1 - o.1, y.1 - o.1].map(|v| v / 40.0 * k);
    Map([a, b, o.0 * k - a * at.0 - b * at.1, d, e, o.1 * k - d * at.0 - e * at.1])
}

/// One of the eight on its way.
struct Flight {
    bend: Bend,
    /// Where it is on the card, how much bigger, and how far turned.
    at: P,
    big: f32,
    spin: f32,
    /// How far off the card, 0 to 1.
    off: f32,
}

/// A number of its own for each of the eight, each time it's on.
fn once(turn: u32, n: usize) -> u32 {
    turn.wrapping_mul(8).wrapping_add(n as u32)
}

/// Which way one's pulled: up, and away from the one that isn't.
fn pulled(turn: u32, n: usize, spot: P) -> P {
    let a = lerp(-2.3, -1.2, chance(once(turn, n), 51)) + if spot.0 > -60.0 { 0.10 } else { -0.10 };
    (a.cos(), a.sin())
}

fn flies(turn: u32, n: usize, spot: P, since: f32) -> Flight {
    // It's got by one corner, pulled over itself, and once it's off it springs flat, and it's away.
    let pull = pulled(turn, n, spot);
    let loose = (-pull.0, -pull.1);
    let reach = 66.0;
    let mid = dots(spot, loose);
    let fly = (since - PEEL * 0.62).max(0.0);
    let from = mid + lerp(reach, -reach * 1.05, smooth(span(since, 0.0, PEEL)));
    let most = lerp(2.7, 0.55, smooth(span(since, PEEL * 0.72, 0.11))) * (1.0 + 0.5 * rung(since - PEEL - 0.05, 5.0, 7.0));
    let bend = Bend { along: loose, from, round: lerp(15.0, 90.0, span(since, PEEL * 0.8, 0.14)), most: most.clamp(0.0, 2.9), over: spot };
    let far = 210.0 * fly + 3300.0 * fly * fly;
    let spin = (chance(once(turn, n), 52) - 0.5) * 5.0 * fly;
    Flight { bend, at: (spot.0 + pull.0 * far, spot.1 + pull.1 * far), big: 1.0 + 2.1 * fly, spin, off: (fly * 4.0).min(1.0) }
}

impl Made {
    fn draw(&mut self, s: &mut Stage, t: f32) {
        let ((spots, _), (stand, tall)) = if self.small { (SMALL_SPOTS, SMALL_STAND) } else { (SPOTS, STAND) };
        let rips = rips(self.small, self.turn);
        let (k, q) = (s.k, self.q);
        let [roll, yaw, pitch] = swings(t, &rips, &spots);
        // A card that's swung a little throws its light a long way.
        let lean = (yaw * 3.0 + t * 0.035, pitch * 4.0 + t * 0.02);
        let shift = ((yaw * 2.2).clamp(-0.3, 0.3), (pitch * 2.6).clamp(-0.3, 0.3));
        // Their places are torn while they're still there to hide it: one a picture, unless there's no time left for that.
        let kept = (chance(self.turn, 77) * 7.99) as usize;
        let mut time = 1;
        for (n, at) in rips {
            if !self.torn[n] && (time > 0 || t >= at) {
                (self.torn[n], time) = (true, 0);
                self.foil.tear(&self.gone[n], n as u32);
                if n == kept && !self.small {
                    self.foil.keep(&self.gone[n], pulled(self.turn, n, spots[n]), &self.vinyl);
                }
            }
        }
        self.foil.light(lean, &mut self.card);
        let (size, corner) = ((self.foil.w, self.foil.h), self.foil.corner());
        // It's all printed flat; then the air's let in, from one side to the other.
        let blown = |x: f32| sprung(t - 0.04 - (x + 292.0) / 584.0 * 0.30, 2.6, 8.0);
        for p in &self.letters {
            let air = blown((p.x as f32 + p.w as f32 / 2.0) / q);
            stuck(p, &mut self.card, size, corner, (&self.vinyl, &Facing::new(air, shift)), air.min(1.2), None);
        }
        for (n, at) in rips {
            if t < at {
                let air = blown(spots[n].0);
                stuck(&self.gone[n], &mut self.card, size, corner, (&self.vinyl, &Facing::new(air, shift)), air.min(1.2), None);
            } else if t < at + GONE {
                // Its shade goes with it, and thins out.
                let f = flies(self.turn, n, spots[n], t - at);
                let by = (f.at.0 - spots[n].0 - f.off * 34.0, f.at.1 - spots[n].1 + f.off * 26.0);
                shade(&self.gone[n], &mut self.card, size, corner, (by.0 * q, by.1 * q), 0.62 * (1.0 - f.off) + 0.16);
            }
        }
        if let Some(l) = &self.label && t >= LABEL + 0.07 {
            stuck(l, &mut self.card, size, corner, (&self.vinyl, &Facing::new(1.0, (0.0, 0.0))), 0.5, None);
        }
        // The one that's left; and its corner, when it's off the card.
        let air = blown(stand.0) * (1.0 - 0.30 * rung(t - FLAT, 2.4, 6.0));
        let (much, round) = peels(t);
        let along = (0.66f32, -0.7513f32);
        let tip = dots((stand.0 + CORNER.0 * tall, stand.1 + CORNER.1 * tall), along);
        let bend = Bend { along, from: tip - 42.0 * tall * much, round: 9.0 * tall, most: round.max(0.0).to_radians(), over: (stand.0 + 40.0 * tall, stand.1 + 20.0 * tall) };
        let bent = (much > 0.0 && round > 0.0).then_some(&bend);
        if let Some(b) = bent {
            shaded(&self.stand, q, b, &mut self.card, size, corner);
        }
        stuck(&self.stand, &mut self.card, size, corner, (&self.taut, &Facing::new(air, shift)), air.min(1.2), bent.map(|b| (b, q)));
        let face = (stand.0, stand.1 + 44.0 * tall);
        let look = looks(t, &rips, &spots, face);
        let look = [0, 1].map(|n| rattles(t, n)).map(|loose| (look.0 + loose.0, look.1 + loose.1));
        eyes(&mut self.card, size, corner, q, (stand, tall), look, shift);
        if let Some(b) = bent {
            shone(&self.stand, q, &self.taut, air, shift, (b, 4.0), &mut self.own);
            let card = &mut self.card;
            // What's rolled over throws its shade on the face it's over, and it's softer the higher it is.
            for n in 1..=4 {
                let by = n as f32 * 1.7 * tall;
                laid(&self.stand, q, &self.own, (b, b.from + b.round * 1.6), &Map([q, 0.0, -corner.0 as f32 - by * q * 0.8, 0.0, q, -corner.1 as f32 + by * q]), size, |i, c| {
                    let a = card[i][3];
                    card[i] = less(card[i], 256 - u32::from(c[3]) * 30 / 255);
                    card[i][3] = a;
                });
            }
            laid(&self.stand, q, &self.own, (b, b.from - 1.0), &Map([q, 0.0, -corner.0 as f32, 0.0, q, -corner.1 as f32]), size, |i, c| {
                let a = card[i][3];
                laid_on(&mut card[i], c);
                card[i][3] = a;
            });
        }

        // The room: the wall, and the card on its hook before it.
        let (w, h, wide) = (s.w, s.h, s.w + (MORE * k) as usize);
        let (mid, hook, big) = (s.middle(), hook(s.wide() / 2.0, self.small), hangs(self.small));
        let near = comes(t);
        let (zoom, sees) = (lerp(1.0, 1.6 / big, near), (hook.0 + (face.0 - 8.0) * big, hook.1 + (face.1 + 30.0) * big));
        let to = (lerp(sees.0, mid.0 + 106.0, near), lerp(sees.1, mid.1 - 2.0, near));
        let eye = Eye::new([mid.0, mid.1, -1100.0], [mid.0, mid.1, 0.0], 0.0, 1100.0 * zoom, (to.0 - (sees.0 - mid.0) * zoom, to.1 - (sees.1 - mid.1) * zoom));
        let place = eye.card([hook.0, hook.1, 0.0], [pitch, yaw, roll], big);
        let solid = [24.0, 40.0, CARD[2] - CARD[0] - 20.0, CARD[3] - CARD[1] - 20.0].map(|v: f32| (v * q) as i32 * 65536);
        let corners = [(CARD[0] + 20.0, CARD[1] + 38.0), (CARD[2] - 20.0, CARD[1] + 38.0), (CARD[2] - 20.0, CARD[3] - 20.0), (CARD[0] + 20.0, CARD[3] - 20.0)].map(|c| place.at(c)).map(|c| (c.0 * k, c.1 * k));
        let px = s.pixels_mut().as_chunks_mut::<4>().0;
        if near > 0.0 {
            hung(px, (w, k), &Hanging { px: &self.wall, w: wide, h, corner: (0.0, 0.0), q: k, solid: [0, 0, (wide as i32 - 2) << 16, (h as i32 - 2) << 16] }, &eye.card([0.0; 3], [0.0; 3], 1.0), &behind(corners, (w, h)));
        } else {
            px.chunks_exact_mut(w).zip(self.wall.chunks_exact(wide)).for_each(|(px, wall)| px.copy_from_slice(&wall[..w]));
        }
        hung(px, (w, k), &Hanging { px: &self.card, w: size.0, h: size.1, corner: (CARD[0] - 2.0, CARD[1] - 2.0), q, solid }, &place, &[]);
        let at = eye.point([hook.0, hook.1, 0.0]).map_or(hook, |p| p.0);
        self.hooked(s, &put(at.0, at.1, zoom * big, 0.0));

        for (n, at) in rips {
            if (at..at + 1.6).contains(&t) && !self.small {
                self.crumbs(s, n, t - at, &place, spots[n]);
            }
            if (at..at + GONE).contains(&t) {
                self.goes(s, n, t - at, &place, spots[n], shift);
            }
        }
        self.glints(s, t, &place);
        if let Some(l) = &self.label && (LABEL..LABEL + 0.07).contains(&t) {
            let far = 1.0 - (t - LABEL) / 0.07;
            let mid = ((l.x as f32 + l.w as f32 / 2.0) / q, (l.y as f32 + l.h as f32 / 2.0) / q);
            let map = Map::scale(1.0 + far * 0.7, 1.0 + far * 0.7).about(mid).then(Map::shift(-far * 20.0, far * 40.0)).then(pinned(&place, mid, k));
            let flat = Bend { along: (1.0, 0.0), from: 9000.0, round: 1.0, most: 0.0, over: mid };
            shone(l, q, &self.vinyl, 1.0, (0.0, 0.0), (&flat, 20000.0), &mut self.own);
            let px = s.pixels_mut().as_chunks_mut::<4>().0;
            laid(l, q, &self.own, (&flat, -9000.0), &map, (w, h), |i, c| laid_on(&mut px[i], c));
        }
    }

    /// One of the eight, `since` it was got hold of.
    fn goes(&mut self, s: &mut Stage, n: usize, since: f32, place: &Card, spot: P, shift: P) {
        let (k, q, turn, wide) = (s.k, self.q, self.turn, s.w);
        let p = &self.gone[n];
        let at = |since: f32| {
            let f = flies(turn, n, spot, since);
            (f.bend, Map::shift(-spot.0, -spot.1).then(put(f.at.0, f.at.1, f.big, f.spin)).then(pinned(place, spot, k)))
        };
        shone(p, q, &self.vinyl, 1.0, (shift.0 + (since * 9.0).sin() * 0.2, shift.1), (&at(since).0, 1000.0), &mut self.own);
        // It's drawn on a piece just big enough for it and for how far it's come while the shutter was open.
        let (bend, map) = at(since);
        let middle = |since: f32| at(since).1.at(spot);
        let (now, was) = (middle(since), middle(since - 1.0 / 60.0));
        let by = ((now.0 - was.0).clamp(-160.0, 160.0), (now.1 - was.1).clamp(-160.0, 160.0));
        let corners = reaches(p, q, &bend).map(|c| map.at(c));
        let edge = |of: fn(&P) -> f32, by: f32, most: usize| {
            let (from, to) = corners.iter().map(of).fold((f32::MAX, f32::MIN), |e, v| (e.0.min(v), e.1.max(v)));
            ((from - by.abs() - 2.0).clamp(0.0, most as f32) as usize, (to + by.abs() + 2.0).clamp(0.0, most as f32) as usize)
        };
        let ((x0, x1), (y0, y1)) = (edge(|c| c.0, by.0, s.w), edge(|c| c.1, by.1, s.h));
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        let w = x1 - x0;
        self.piece.clear();
        self.piece.resize(w * (y1 - y0), [0; 4]);
        let piece = &mut self.piece;
        laid(p, q, &self.own, (&bend, -9000.0), &map.then(Map::shift(-(x0 as f32), -(y0 as f32))), (w, y1 - y0), |i, c| laid_in(&mut piece[i], c));
        smeared(&mut self.piece, &mut self.spare, w, by);
        for (from, to) in self.piece.chunks_exact(w).zip(s.pixels_mut().as_chunks_mut::<4>().0.chunks_exact_mut(wide).skip(y0)) {
            to[x0..x1].iter_mut().zip(from).filter(|(_, c)| c[3] > 0).for_each(|(p, c)| laid_on(p, *c));
        }
    }

    /// What comes off the card with it, that falls.
    fn crumbs(&self, s: &mut Stage, n: usize, since: f32, place: &Card, spot: P) {
        let pull = pulled(self.turn, n, spot);
        for i in 0..9 {
            let of = |what: u32| chance(once(self.turn, n), 100 + i * 8 + what);
            let t = since - PEEL * (0.3 + 0.7 * of(0));
            if t < 0.0 {
                continue;
            }
            let speed = (pull.0 * lerp(40.0, 260.0, of(1)) + (of(2) - 0.5) * 160.0, pull.1 * lerp(40.0, 240.0, of(3)));
            let at = (spot.0 + (of(4) - 0.5) * 60.0 + speed.0 * t + (t * 9.0 + of(5) * 6.0).sin() * 7.0, spot.1 + (of(6) - 0.5) * 60.0 + speed.1 * t + 330.0 * t * t);
            let (r, turns) = (lerp(1.6, 4.4, of(7)), of(5) * 6.0 + t * lerp(-9.0, 9.0, of(2)));
            let flat = Path::of(vec![(-r, -r * 0.5), (r * 0.7, -r * 0.8), (r, r * 0.4), (-r * 0.4, r * 0.7)]);
            // It turns over as it falls.
            let over = Map::scale(1.0, 0.35 + 0.65 * (t * 14.0 + of(0) * 6.0).cos().abs());
            let at = place.at(at);
            s.fill(&flat, &over.then(put(at.0 - 2.0, at.1 + 3.0, 1.0, turns)), faint([90, 20, 90], 0.22));
            s.fill(&flat, &over.then(put(at.0, at.1, 1.0, turns)), if i % 3 == 0 { [255, 206, 230] } else { WHITE });
        }
    }

    /// The window, in whatever's facing it just then: a star.
    fn glints(&self, s: &mut Stage, t: f32, place: &Card) {
        const WHEN: [f32; 6] = [0.34, 0.50, 2.18, 5.72, 6.70, 8.45];
        if self.letters.is_empty() {
            return;
        }
        for (i, at) in WHEN.into_iter().enumerate() {
            let k = span(t, at, 0.42);
            if k <= 0.0 || k >= 1.0 {
                continue;
            }
            let n = (chance(self.turn, 60 + i as u32) * self.letters.len() as f32) as usize;
            let Some(p) = self.letters.get(if i == 1 { self.letters.len() - 1 } else { n }) else { continue };
            let at = place.at(((p.x as f32 + p.w as f32 * 0.64) / self.q, (p.y as f32 + p.h as f32 * 0.27) / self.q));
            s.glint(at, 46.0 * hop(k), 4, 0.35 + k * 0.5, [0.9, 0.82, 0.95]);
        }
        s.develop();
    }

    /// The hook it all hangs on, that comes out at us through the hole.
    fn hooked(&self, s: &mut Stage, m: &Map) {
        s.fill(&Path::round(-14.0, -2.0, 15.0, 22.0, 7.0), m, faint([60, 20, 70], 0.30));
        let steel: &[(f32, Rgb)] = &[(0.0, [250, 252, 255]), (0.35, [176, 188, 206]), (0.55, [84, 92, 116]), (0.75, [190, 200, 216]), (1.0, [120, 128, 150])];
        s.fill(&Path::round(-5.0, -13.0, 10.0, 20.0, 5.0), m, Paint::Along(m.at((-5.0, 0.0)), m.at((5.0, 0.0)), steel));
        s.fill(&Path::circle((0.0, 5.0), 9.0), m, Paint::Round(m.at((3.0, 1.5)), 13.0 * m.0[0], &[(0.0, WHITE), (0.18, [240, 244, 250]), (0.5, [150, 160, 184]), (0.85, [70, 76, 104]), (1.0, [150, 150, 180])]));
    }
}

/// The shade under a corner that's off the card: darkest where it leaves it.
fn shaded(p: &Puff, q: f32, bend: &Bend, card: &mut [Dot], (w, h): (usize, usize), (ox, oy): (i32, i32)) {
    let (a, b) = (bend.along, (-bend.along.1, bend.along.0));
    let long = bend.round * (1.0 + bend.most.min(2.0) * 1.3);
    let (u1, (v0, v1)) = (bend.from + long, p.ends(q, b));
    let corners = [(bend.from, v0), (u1, v0), (u1, v1), (bend.from, v1)].map(|(u, v)| ((u * a.0 + v * b.0) * q, (u * a.1 + v * b.1) * q));
    let edge = |of: fn(&P) -> f32| corners.iter().map(of).fold((f32::MAX, f32::MIN), |e, v| (e.0.min(v), e.1.max(v)));
    let ((x0, x1), (y0, y1)) = (edge(|c| c.0), edge(|c| c.1));
    for y in (y0 as i32 - oy).clamp(0, h as i32)..(y1 as i32 - oy).clamp(0, h as i32) {
        for x in (x0 as i32 - ox).clamp(0, w as i32)..(x1 as i32 - ox).clamp(0, w as i32) {
            let (u, v) = ((x + ox) as f32 / q, (y + oy) as f32 / q);
            let on = dots((u, v), a) - bend.from;
            if on < 0.0 || on > long {
                continue;
            }
            // As wide as the sticker is where it leaves the card.
            let back = on * 0.8 + 3.0;
            let (px, py) = ((u - a.0 * back) * q - p.x as f32, (v - a.1 * back) * q - p.y as f32);
            if px < 0.0 || py < 0.0 || px >= p.w as f32 || py >= p.h as f32 {
                continue;
            }
            let dark = f32::from(p.far[py as usize * p.w + px as usize]) * 1.7 * (1.0 - smooth(on / long));
            let at = y as usize * w + x as usize;
            let was = card[at][3];
            card[at] = less(card[at], 256 - (dark as u32).min(200));
            card[at][3] = was;
        }
    }
}

/// Where its eyes are and how big, from the middle of the top of its desk.
const EYES: [(f32, f32, f32); 2] = [(-36.0, 41.0, 23.0), (15.0, 39.0, 25.5)];

/// Its eyes: a black disc loose behind a dome, in each of the two.
fn eyes(card: &mut [Dot], (w, h): (usize, usize), (ox, oy): (i32, i32), q: f32, ((x, y), tall): (P, f32), look: [P; 2], shift: P) {
    for ((cx, cy, r), (lx, ly)) in EYES.into_iter().zip(look) {
        let (cx, cy, r) = ((x + cx * tall) * q - ox as f32, (y + cy * tall) * q - oy as f32, r * tall * q);
        let far = lx.hypot(ly).max(1.0);
        let (px, py, pr) = (cx + lx / far * r * 0.40, cy + ly / far * r * 0.40, r * 0.54);
        for y in (cy - r - 1.0).max(0.0) as usize..((cy + r + 2.0).max(0.0) as usize).min(h) {
            for x in (cx - r - 1.0).max(0.0) as usize..((cx + r + 2.0).max(0.0) as usize).min(w) {
                let (u, v) = (x as f32 + 0.5, y as f32 + 0.5);
                let (nx, ny) = ((u - cx) / r, (v - cy) / r);
                let d = (nx * nx + ny * ny).sqrt();
                let cover = (r + 0.5 - d * r).clamp(0.0, 1.0);
                if cover <= 0.0 {
                    continue;
                }
                // The disc's at the bottom of it, with a shade of its own, and the dome's edge is dark.
                let away = |dx: f32, dy: f32| ((u - px - dx).powi(2) + (v - py - dy).powi(2)).sqrt() - pr;
                let mut c = mix(WHITE, [202, 194, 226], (0.35 + 0.4 * ny).clamp(0.0, 1.0));
                let shade = 1.0 - away(-1.5 * q, 2.5 * q) / (3.0 * q);
                if shade > 0.0 {
                    c = mix(c, [60, 30, 90], shade.min(1.0) * 0.30);
                }
                let disc = 0.5 - away(0.0, 0.0);
                if disc > 0.0 {
                    c = mix(c, [16, 10, 26], disc.min(1.0));
                }
                let edge = sharp(d, 0.86, 1.0);
                if edge > 0.0 {
                    c = mix(c, [70, 40, 110], edge * 0.75);
                }
                // The window, with a cross in it, in the dome.
                let (wx, wy) = (nx - 0.36 + shift.0 * 0.6, ny + 0.40 + shift.1 * 0.6);
                let (wx, wy) = ((wx * 0.96 - wy * 0.2).abs(), (wy * 0.96 + wx * 0.2).abs());
                if wx < 0.28 && wy < 0.28 {
                    let pane = |v: f32| (1.0 - sharp(v, 0.21, 0.28)) * sharp(v, 0.01, 0.06);
                    c = mix(c, WHITE, pane(wx) * pane(wy) * 0.96);
                }
                let foot = sharp(ny * 0.8 - nx * 0.5, 0.45, 0.85) * (1.0 - edge) * 0.22;
                let at = y * w + x;
                let a = card[at][3];
                card[at] = over(card[at], dot(mix(c, WHITE, foot), 255), (cover * 256.0) as u32);
                card[at][3] = a;
            }
        }
    }
}

impl Board for Stand {
    fn draw(&mut self, s: &mut Stage, _camera: &mut Camera, t: f32, today: &Today) {
        let small = s.small();
        // A set's is drawn some times as big, and made small after.
        let by = if small { 200usize.div_ceil(s.h.max(1)).clamp(1, 8) } else { 1 };
        let size = (s.w * by, s.h * by);
        if self.made.as_ref().is_none_or(|m| m.size != size || m.turn != today.turn || m.small != small) {
            self.made = Some(Made::new(size, s.k * by as f32, small, today.turn));
        }
        let Some(made) = &mut self.made else { return };
        if by == 1 {
            return made.draw(s, t);
        }
        if self.big.as_ref().is_none_or(|b| (b.w, b.h) != size) {
            self.big = Some(Stage::new(size.0, size.1));
        }
        let Some(big) = &mut self.big else { return };
        made.draw(big, t);
        let from = big.pixels().as_chunks::<4>().0;
        let (w, n) = (s.w, (by * by) as u32);
        for (i, p) in s.pixels_mut().as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let (x, y) = (i % w * by, i / w * by);
            let mut sum = [0u32; 3];
            for row in 0..by {
                for c in &from[(y + row) * size.0 + x..][..by] {
                    (0..3).for_each(|i| sum[i] += u32::from(c[i]));
                }
            }
            *p = [(sum[0] / n) as u8, (sum[1] / n) as u8, (sum[2] / n) as u8, 255];
        }
    }
}
