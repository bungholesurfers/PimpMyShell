//! The container yard, past the park's south side, and the lot out of its south gate that's been made a spot (the level's `lot`).
//!
//! - **Containers**, forty-footers and twenty-footers in the lines' colours, ribbed, their doors locked by four bars, their roofs
//!   ridged, rust run down from the top here and there, each line's mark on their sides (`container_fine`; on a set, flat:
//!   `container`). The marks are our own: a crescent and three bars, three bars aslant, a diamond and a line, a planet with a wave
//!   through it. Each face is only drawn where nothing's against it, so what's stacked shows the faces it shows.
//! - **The lot**: what pms-skate's pieces there are, as somebody built it from what the yard had: plywood banks up onto the
//!   containers' roofs, pallets piled in the gap between them, angle iron along the roofs' edges there; a quarter pipe against one,
//!   its deck the roof; an I-beam on cinder blocks for a rail; pallets for a ledge; the containers stacked two high along its back,
//!   work lamps on top; a paved floor.
//! - **The yard round it**: a block of stacks east of the lot and two south of it, a lane between those; a gantry crane over the
//!   far one lowering a box onto a stack; a straddle carrier in the lane with one between its legs; light masts.
//!
//! The height up a container's face is the height in the world, a container's worth at a time (all of them sit a whole number of
//! containers up), so that their faces' own corners are where they are, and lamps that move light them.

use pms_draw::solid::{Ctx, Mat, Mesh, Rgb, V3, add, all, clamp01, color, cross, cube, mix, mul, noise, norm, one, shade, textured};
use pms_skate::level::{Bit, Kind, Outline, Piece};

use super::super::bumps::{NAVY, PEE};
use super::park::{CONCRETE_DARK, FLOOD, PLY_DARK, STEEL, WOOD, face, piece};

/// A container's length, forty foot and twenty; its width and height.
pub(super) const LONG: (f32, f32) = (12.19, 6.06);
const WIDE: f32 = 2.44;
const HIGH: f32 = 2.59;

/// The lines' colours, and each one's mark (`in_mark`; 0, none: a box leased out, plain).
const BOXES: [Rgb; 8] = [[180, 56, 42], [40, 98, 160], [212, 164, 40], [56, 128, 84], [212, 212, 216], [218, 108, 38], [34, 50, 96], [124, 80, 58]];
const MARKS: [i32; 8] = [1, 4, 2, 3, 4, 0, 1, 0];
const MARK_LIGHT: Rgb = [236, 236, 238];
const MARK_DARK: Rgb = [34, 40, 64];
const RUSTED: Rgb = [132, 72, 40];
const LOCKS: Rgb = [150, 152, 160];
const PAVED: Rgb = [112, 110, 116];
const CRANE: Rgb = PEE;
const CARRIER: Rgb = [232, 120, 36];
const BLOCKS: Rgb = [150, 146, 140];
const BEAM: Rgb = [124, 70, 44];

/// Which face of a container: a side, its doors, its other end, its roof.
#[derive(Clone, Copy, PartialEq)]
enum Of {
    Side = 0,
    Doors = 1,
    End = 2,
    Roof = 3,
}

/// A container's face's two numbers: its colour, which face, forty foot or twenty, its mark; and the box's own number, for its rust.
fn param(c: usize, of: Of, long: bool, mark: i32, seed: i32) -> [i32; 2] {
    [c as i32 | (of as i32) << 3 | i32::from(long) << 5 | mark << 6, seed]
}

/// A container's face on a set: its colour, its ends and roof a little darker.
pub(crate) fn container(_: &Ctx, p: [i32; 2], _u: f32, _v: f32, _o: V3) -> Rgb {
    shade(BOXES[(p[0] & 7) as usize], [1.0, 0.8, 0.9, 0.94][(p[0] >> 3 & 3) as usize])
}

/// A container's face on the card: u along it (from its left, seen from outside), v up it (a roof's across), its height the world's.
pub(crate) fn container_fine(_: &Ctx, p: [i32; 2], u: f32, v: f32, o: V3) -> Rgb {
    let (c, of, long, mark, seed) = ((p[0] & 7) as usize, p[0] >> 3 & 3, p[0] >> 5 & 1 != 0, p[0] >> 6 & 7, i64::from(p[1]));
    let base = BOXES[c];
    let l = if long { LONG.0 } else { LONG.1 };
    let wide = if of == Of::Side as i32 || of == Of::Roof as i32 { l } else { WIDE };
    let x = u * wide;
    if of == Of::Roof as i32 {
        // Ridges across it, its edges, a spot of rust here and there.
        let y = v * WIDE;
        let k = if y < 0.08 || y > WIDE - 0.08 || x < 0.12 || x > l - 0.12 { 0.78 } else if (x / 0.5).rem_euclid(1.0) < 0.82 { 1.0 } else { 0.9 };
        let col = shade(base, k);
        return if noise(&[seed, (x / 0.4).floor() as i64, (y / 0.4).floor() as i64, 5]) > 246 { mix(col, RUSTED, 0.55) } else { col };
    }
    let y = o[1].rem_euclid(HIGH);
    // Dirtier toward its foot; its rails, foot and top; the posts at its corners.
    let grime = 0.84 + 0.16 * clamp01(y / 1.4);
    if y < 0.16 {
        return shade(base, 0.55 * grime);
    }
    if y > HIGH - 0.1 {
        return shade(base, 0.8);
    }
    if x < 0.14 || x > wide - 0.14 {
        return shade(base, 0.68 * grime);
    }
    if of == Of::Doors as i32 {
        // Where they meet; the four bars that lock them, and their handles; the header over them; their ribs, finer.
        if (x - wide / 2.0).abs() < 0.015 {
            return shade(base, 0.35);
        }
        for bx in [0.42f32, 0.86, 1.58, 2.02] {
            if (x - bx).abs() < 0.024 || ((x - bx - 0.07).abs() < 0.05 && (y - 1.25).abs() < 0.035) {
                return LOCKS;
            }
        }
        if y > 2.3 {
            return shade(base, 0.78);
        }
        return shade(base, if (x / 0.18).rem_euclid(1.0) < 0.5 { grime } else { 0.92 * grime });
    }
    // A side's or an end's ribs: an outer flat, its slope in, an inner flat, its slope out.
    let t = (x / 0.3).rem_euclid(1.0);
    let k = if t < 0.4 { 1.0 } else if t < 0.5 { 0.84 } else if t < 0.9 { 0.93 } else { 0.96 };
    let mut col = shade(base, k * grime);
    if of == Of::Side as i32 && mark != 0 && in_mark(mark, x - wide / 2.0, y - 1.35, if long { 1.0 } else { 0.62 }) {
        col = shade(if c == 2 || c == 4 { MARK_DARK } else { MARK_LIGHT }, k);
    }
    // Rust run down from the top, a rib's worth here and there.
    let rib = (x / 0.3).floor() as i64;
    if noise(&[seed, rib, 7]) > 226 && y > HIGH - 0.1 - noise(&[seed, rib, 8]) as f32 / 255.0 * 1.8 {
        col = mix(col, RUSTED, 0.45);
    }
    col
}

/// Whether (`x`, `y`), from the middle of a side (in metres, its mark `s` as big as a forty-footer's), is in line `mark`'s mark.
fn in_mark(mark: i32, x: f32, y: f32, s: f32) -> bool {
    let (x, y) = (x / s, y / s);
    let d = |a: f32, b: f32| ((x - a) * (x - a) + (y - b) * (y - b)).sqrt();
    match mark {
        // A crescent, and three bars from it, shorter and shorter.
        1 => (d(-2.2, 0.0) < 0.85 && d(-1.85, 0.12) > 0.68) || [(0.32f32, 3.4f32), (0.0, 2.8), (-0.32, 2.2)].iter().any(|&(b, l)| x > -1.1 && x < -1.1 + l && (y - b).abs() < 0.09),
        // Three bars aslant.
        2 => {
            let s = x - 0.6 * y + 1.5;
            y.abs() < 0.95 && (0.0..3.0).contains(&s) && s.rem_euclid(1.0) < 0.42
        }
        // A diamond, a dot in it, and a line from it.
        3 => {
            let dd = (x + 2.0).abs() + y.abs();
            (dd < 1.0 && dd > 0.72) || dd < 0.36 || (x > -0.7 && x < 3.2 && y.abs() < 0.12)
        }
        // A planet, a wave through it, and a line under.
        4 => (d(-2.0, 0.0) < 0.95 && (y - 0.22 * (x * 3.0).sin()).abs() > 0.09) || (x > -0.8 && x < 3.0 && (y + 0.5).abs() < 0.08),
        _ => false,
    }
}

/// A container: its least corner, which way it's long, forty foot or twenty, its colour and mark, its own number; which of its faces
/// are drawn (`Shows`); its doors at its high end or its low.
#[derive(Clone, Copy)]
struct Container {
    lo: V3,
    along_x: bool,
    long: bool,
    c: usize,
    mark: i32,
    seed: i32,
    doors_high: bool,
}

/// Which faces of a container are drawn: its sides (low and high across it), its ends (low and high along it), its roof; and from
/// how far up its sides are, where something's against the rest of them.
#[derive(Clone, Copy)]
struct Shows {
    sides: [bool; 2],
    ends: [bool; 2],
    roof: bool,
    from: [f32; 2],
}

const EVERY: Shows = Shows { sides: [true; 2], ends: [true; 2], roof: true, from: [0.0; 2] };

impl Container {
    /// One of the yard's: its colour and mark (now and then plain, leased), and which end its doors are at, from its number.
    fn of(lo: V3, along_x: bool, long: bool, seed: i32) -> Container {
        let c = noise(&[i64::from(seed), 41]).rem_euclid(8) as usize;
        let mark = if noise(&[i64::from(seed), 42]) < 40 { 0 } else { MARKS[c] };
        Container { lo, along_x, long, c, mark, seed, doors_high: noise(&[i64::from(seed), 43]) & 1 != 0 }
    }

    fn hi(&self) -> V3 {
        let l = if self.long { LONG.0 } else { LONG.1 };
        let [x, y, z] = self.lo;
        if self.along_x { [x + l, y + HIGH, z + WIDE] } else { [x + WIDE, y + HIGH, z + l] }
    }

    /// Its faces, as `shows` says: textured as a set has it (`container`), the card's twin (`container_fine`) put in for the card.
    fn draw(&self, shows: Shows, m: &mut Mesh) {
        let (lo, hi) = (self.lo, self.hi());
        let mat = |of: Of| textured(container).with(param(self.c, of, self.long, self.mark, self.seed));
        let mid = [(lo[0] + hi[0]) / 2.0, lo[1], (lo[2] + hi[2]) / 2.0];
        let (along, across) = if self.along_x { ([1.0, 0.0, 0.0], [0.0, 0.0, 1.0]) } else { ([0.0, 0.0, 1.0], [1.0, 0.0, 0.0]) };
        let (l, w) = if self.along_x { (hi[0] - lo[0], hi[2] - lo[2]) } else { (hi[2] - lo[2], hi[0] - lo[0]) };
        for (k, side) in [-1.0f32, 1.0].into_iter().enumerate() {
            if shows.sides[k] {
                wall(add(mid, mul(across, side * w / 2.0)), mul(across, side), l / 2.0, (lo[1] + shows.from[k], hi[1]), mat(Of::Side), m);
            }
            if shows.ends[k] {
                let doors = (k == 1) == self.doors_high;
                wall(add(mid, mul(along, side * l / 2.0)), mul(along, side), w / 2.0, (lo[1], hi[1]), mat(if doors { Of::Doors } else { Of::End }), m);
            }
        }
        if shows.roof {
            // u along it, v across.
            let c = |a: f32, b: f32| add([mid[0], hi[1], mid[2]], add(mul(along, a * l / 2.0), mul(across, b * w / 2.0)));
            m.push(face([c(-1.0, -1.0), c(1.0, -1.0), c(1.0, 1.0), c(-1.0, 1.0)], [0.0, 1.0, 0.0], mat(Of::Roof)));
        }
    }
}

/// A face standing up, `foot` the middle of its foot, facing `n`, `half` wide each side, from `ys.0` up to `ys.1`: its corners from
/// its left foot round, seen from in front, so that u goes along it and v up.
fn wall(foot: V3, n: V3, half: f32, ys: (f32, f32), mat: Mat, m: &mut Mesh) {
    let right = norm(cross(mul(n, -1.0), [0.0, 1.0, 0.0]));
    let at = |s: f32, y: f32| [foot[0] + right[0] * s, y, foot[2] + right[2] * s];
    m.push(face([at(-half, ys.0), at(half, ys.0), at(half, ys.1), at(-half, ys.1)], n, mat));
}

/// Whether one of the lot's pieces is drawn here (`piece`).
pub(super) fn ours(name: &str) -> bool {
    matches!(name, "container bank" | "container quarter" | "pallets" | "gap pallets")
}

/// One of the lot's pieces: what's plywood of a bank or the quarter as park.rs draws a ramp, and the container its top is the roof of;
/// the pallets, three high.
pub(super) fn lot_piece(p: &Piece, m: &mut Mesh) {
    let high = p.outline.high();
    let half = match p.sweep {
        pms_skate::level::Sweep::Straight { half } => half,
        pms_skate::level::Sweep::Round { half, .. } => half,
    };
    if p.name == "pallets" || p.name == "gap pallets" {
        piece(p, WOOD, m);
        // The gaps between them, along each side.
        let long = p.outline.long();
        for y in [high / 3.0, 2.0 * high / 3.0] {
            for side in [-1.0f32, 1.0] {
                let q = |a: f32, b: f32| p.out([a, b, side * (half + 0.004)]);
                m.push(face([q(0.0, y - 0.025), q(long, y - 0.025), q(long, y + 0.025), q(0.0, y + 0.025)], p.out_way([0.0, 0.0, side]), color(PLY_DARK)));
            }
        }
        return;
    }
    for bit in &p.outline.0 {
        let (a, b) = (bit.start(), bit.end());
        let flat = (a[1] - high).abs() < 1e-4 && (b[1] - high).abs() < 1e-4;
        if flat {
            // The container: as long as the piece is wide, as wide as its top's long.
            let (c0, c1) = (p.out([a[0], 0.0, -half]), p.out([b[0], high, half]));
            let lo = [c0[0].min(c1[0]), 0.0, c0[2].min(c1[2])];
            let along_x = (c1[0] - c0[0]).abs() > (c1[2] - c0[2]).abs();
            let seed = (lo[0] * 7.0 + lo[2] * 13.0) as i32;
            let mut b = Container::of(lo, along_x, true, seed);
            if b.mark == 0 {
                b.mark = 1;
                b.c = 0;
            }
            // Its side toward the start of the outline and the one toward its end (which of its two `sides` each is): a bank's face
            // hides the side it's against; over a quarter's curve, past the straight bit up from it, the last of the side shows. With
            // nothing past it, a bank's looks over the pallets in the gap, and a quarter's back is against the stack behind.
            let across = if along_x { [0.0, 0.0, 1.0] } else { [1.0, 0.0, 0.0] };
            let out = p.out_way([1.0, 0.0, 0.0]);
            let toward_end = usize::from(out[0] * across[0] + out[2] * across[2] > 0.0);
            let mut shows = EVERY;
            let i = p.outline.0.iter().position(|o| std::ptr::eq(o, bit)).unwrap_or(0);
            for (j, mut k, step) in [(1 - toward_end, i as isize - 1, -1isize), (toward_end, i as isize + 1, 1)] {
                loop {
                    let Some(o) = usize::try_from(k).ok().and_then(|k| p.outline.0.get(k)) else {
                        if p.name == "container bank" {
                            shows.from[j] = pms_skate::park::plan().piled;
                        } else {
                            shows.sides[j] = false;
                        }
                        break;
                    };
                    let (s0, s1) = (o.start(), o.end());
                    if (s0[0] - s1[0]).abs() < 1e-4 {
                        k += step;
                        continue;
                    }
                    match o {
                        Bit::Arc { .. } => shows.from[j] = s0[1].max(s1[1]),
                        Bit::Line(..) => shows.sides[j] = false,
                    }
                    break;
                }
            }
            b.draw(shows, m);
        } else if (a[0] - b[0]).abs() > 1e-4 {
            piece(&Piece::new(p.name, Kind::Ramp, p.at, p.h, Outline(vec![*bit]), p.sweep), WOOD, m);
            // A steel plate where a bank meets the ground.
            if let Bit::Line(..) = bit {
                let (lo, hi) = if a[1] < b[1] { (a, b) } else { (b, a) };
                let d = [hi[0] - lo[0], hi[1] - lo[1]];
                let len = d[0].hypot(d[1]);
                let (t, n) = ([d[0] / len, d[1] / len], [-d[1] / len * (hi[0] - lo[0]).signum(), d[0].abs() / len]);
                let at = |s: f32, side: f32| p.out([lo[0] + t[0] * s + n[0] * 0.006, lo[1] + t[1] * s + n[1] * 0.006, side]);
                m.push(face([at(0.0, -half), at(0.0, half), at(0.35, half), at(0.35, -half)], p.out_way([n[0], n[1], 0.0]), color(STEEL)));
            }
        }
    }
}

/// The lot itself and the yard round it: the floor, the containers along its back, its work lamps, the rail; the yard's stacks, the
/// crane, the carrier, the masts.
pub(super) fn yard(m: &mut Mesh) {
    let ([x0, z0], [x1, z1]) = pms_skate::park::plan().lot;
    m.push(face([[x0, 0.004, z1], [x1, 0.004, z1], [x1, 0.004, z0], [x0, 0.004, z0]], [0.0, 1.0, 0.0], color(PAVED)));
    // Along its back, two high: what the game has as one block (`stacked`), from the fence on its left to the one on its right, and on
    // past them a little.
    let back = z0;
    let rows: [&[(f32, bool)]; 2] = [&[(19.6, true), (31.89, false), (38.05, true)], &[(19.6, true), (31.89, true), (44.18, false)]];
    for (k, row) in rows.iter().enumerate() {
        for (i, &(x, long)) in row.iter().enumerate() {
            let b = Container::of([x, k as f32 * HIGH, back], true, long, 900 + (k * 10 + i) as i32);
            b.draw(Shows { sides: [false, true], ends: [i == 0, i + 1 == row.len()], roof: k == 1, from: [0.0; 2] }, m);
        }
    }
    // Work lamps on top, clamped to its edge, looking down into the lot.
    for x in [25.0f32, 42.0] {
        let (y, z) = (2.0 * HIGH, back + WIDE);
        m.extend(cube([x - 0.05, y, z - 0.3], [x + 0.05, y + 0.6, z - 0.2], all(color(STEEL)), false));
        m.extend(cube([x - 0.35, y + 0.45, z - 0.25], [x + 0.35, y + 0.85, z], one(pms_draw::solid::Side::Front, color(FLOOD).unlit(), color(NAVY)), false));
    }
    // The I-beam on its cinder blocks.
    for r in pms_skate::park::PARK.rails.iter().filter(|r| r.name == "beam rail") {
        let (a, b) = (r.a, r.b);
        let (t, w) = (a[1], 0.07);
        let along_x = (b[0] - a[0]).abs() > (b[2] - a[2]).abs();
        let lohi = |p: V3, q: V3, dw: f32, y0: f32, y1: f32| {
            let (lo, hi) = ([p[0].min(q[0]), y0, p[2].min(q[2])], [p[0].max(q[0]), y1, p[2].max(q[2])]);
            if along_x { ([lo[0], y0, lo[2] - dw], [hi[0], y1, hi[2] + dw]) } else { ([lo[0] - dw, y0, lo[2]], [hi[0] + dw, y1, hi[2]]) }
        };
        for (dw, y0, y1) in [(w, t - 0.02, t), (0.008, t - 0.12, t - 0.02), (w, t - 0.14, t - 0.12)] {
            let (lo, hi) = lohi(a, b, dw, y0, y1);
            m.extend(cube(lo, hi, all(color(BEAM)), false));
        }
        for end in [a, b] {
            let inward = if along_x { [(b[0] - a[0]).signum() * if end == a { 1.0 } else { -1.0 }, 0.0, 0.0] } else { [0.0, 0.0, (b[2] - a[2]).signum() * if end == a { 1.0 } else { -1.0 }] };
            let c = add(end, mul(inward, 0.45));
            for k in 0..2 {
                let y = k as f32 * 0.2;
                m.extend(cube([c[0] - 0.2, y, c[2] - 0.2], [c[0] + 0.2, y + 0.19, c[2] + 0.2], all(color(BLOCKS)), false));
            }
        }
    }
    stacks(m);
    crane(m);
    carrier(m);
    for (x, z) in [(85.0f32, -73.0f32), (18.0, -102.0)] {
        mast(x, z, m);
    }
}

/// The yard's stacks: a block east of the lot, two south of it with a lane between; each stack a box or a few high, rows of them
/// along x, each face drawn only where the stack beside it is lower.
fn stacks(m: &mut Mesh) {
    // Each block: its first row's least z, how many rows (back along -z), its columns' least x, and how high its stacks go at most.
    let blocks: [(f32, usize, &[f32], i64); 3] = [
        (-59.0, 5, &[50.5, 63.0], 3),
        (-82.6 - WIDE, 4, &[20.5, 33.0, 45.5, 58.0, 70.5], 3),
        (-98.8 - WIDE, 3, &[20.5, 33.0, 45.5], 4),
    ];
    for (b, &(z0, rows, cols, most)) in blocks.iter().enumerate() {
        let high = |r: usize, c: usize| -> usize {
            // Under the crane's load (`crane`), one high, for it to be lowered onto.
            if b == 2 && r == 1 && c == 1 {
                return 1;
            }
            1 + noise(&[b as i64, r as i64, c as i64, 61]).rem_euclid(most) as usize
        };
        for r in 0..rows {
            for (c, &x) in cols.iter().enumerate() {
                let z = z0 - r as f32 * (WIDE + 0.3);
                let n = high(r, c);
                for k in 0..n {
                    let seed = (b * 1000 + r * 100 + c * 10 + k) as i32;
                    let bx = Container::of([x, k as f32 * HIGH, z], true, true, seed);
                    // Across: the row behind is further along -z (its side low), the row before it along +z.
                    let shows = Shows {
                        sides: [r + 1 == rows || high(r + 1, c) <= k, r == 0 || high(r - 1, c) <= k],
                        ends: [c == 0 || high(r, c - 1) <= k, c + 1 == cols.len() || high(r, c + 1) <= k],
                        roof: k + 1 == n,
                        from: [0.0; 2],
                    };
                    bx.draw(shows, m);
                }
            }
        }
    }
}

/// A gantry crane over the far block: four legs on their wheels, sills along under them, two girders across the rows, the trolley on
/// them, its cab under; its spreader lowering a forty-footer onto the stack under it.
fn crane(m: &mut Mesh) {
    let (xa, xb, za, zb, top) = (34.0f32, 47.0f32, -97.9f32, -107.7f32, 15.5f32);
    for (x, z) in [(xa, za), (xb, za), (xa, zb), (xb, zb)] {
        m.extend(cube([x - 0.4, 0.9, z - 0.4], [x + 0.4, top, z + 0.4], all(color(CRANE)), false));
        m.extend(cube([x - 0.9, 0.0, z - 0.45], [x + 0.9, 0.9, z + 0.45], all(color([40, 40, 46])), false));
    }
    for z in [za, zb] {
        m.extend(cube([xa - 0.4, 1.4, z - 0.3], [xb + 0.4, 2.2, z + 0.3], all(color(CRANE)), false));
    }
    for x in [xa, xb] {
        m.extend(cube([x - 0.5, top, zb - 0.5], [x + 0.5, top + 1.3, za + 0.5], all(color(CRANE)), false));
    }
    // The trolley, over the load; the cab hung under the near girder; the spreader and the box.
    // The load: over the stack that's one high (`stacks`), the far block's second row, its second column; two boxes up.
    let (lz, ly) = (-98.8 - WIDE - (WIDE + 0.3) + WIDE / 2.0, 2.0 * HIGH);
    let (cx0, cx1) = (33.0f32, 33.0 + LONG.0);
    m.extend(cube([xa - 0.6, top + 1.3, lz - 1.6], [xb + 0.6, top + 2.4, lz + 1.6], one(pms_draw::solid::Side::Top, color(STEEL), color(CRANE)), false));
    m.extend(cube([xa - 1.7, top - 2.4, za - 1.2], [xa - 0.5, top, za + 0.6], one(pms_draw::solid::Side::Front, color(NAVY), color([226, 226, 230])), false));
    let spreader = ly + HIGH + 0.05;
    m.extend(cube([cx0, spreader, lz - WIDE / 2.0], [cx1, spreader + 0.35, lz + WIDE / 2.0], all(color(CRANE)), false));
    for x in [cx0 + 2.0, cx1 - 2.0] {
        for dz in [-0.8f32, 0.8] {
            super::park::beam([x, spreader + 0.35, lz + dz], [(xa + xb) / 2.0 + (x - (cx0 + cx1) / 2.0) * 0.3, top + 1.3, lz + dz * 0.6], 0.02, [50, 50, 56], m);
        }
    }
    Container::of([cx0, ly, lz - WIDE / 2.0], true, true, 7001).draw(EVERY, m);
}

/// A straddle carrier in the lane, a box held up between its legs: three legs a side on their wheels, a beam along the top of each
/// side, joined at its ends; its cab up at the front, and its engine.
fn carrier(m: &mut Mesh) {
    let (x, z, top) = (72.0f32, -96.0f32, 9.0f32);
    for side in [-1.0f32, 1.0] {
        let zs = z + side * (WIDE / 2.0 + 0.55);
        for dx in [-5.2f32, 0.0, 5.2] {
            m.extend(cube([x + dx - 0.25, 0.9, zs - 0.25], [x + dx + 0.25, top, zs + 0.25], all(color(CARRIER)), false));
            m.extend(cube([x + dx - 0.5, 0.0, zs - 0.3], [x + dx + 0.5, 1.0, zs + 0.3], all(color([30, 30, 34])), false));
        }
        m.extend(cube([x - 6.0, top, zs - 0.35], [x + 6.0, top + 0.9, zs + 0.35], all(color(CARRIER)), false));
    }
    for dx in [-6.0f32, 5.6] {
        m.extend(cube([x + dx, top, z - WIDE / 2.0 - 0.9], [x + dx + 0.4, top + 0.9, z + WIDE / 2.0 + 0.9], all(color(CARRIER)), false));
    }
    m.extend(cube([x + 6.0, top - 0.4, z - 1.0], [x + 7.8, top + 1.8, z + 1.0], one(pms_draw::solid::Side::Right, color(NAVY), color([230, 230, 234])), false));
    m.extend(cube([x - 2.5, top + 0.9, z - 0.9], [x + 1.5, top + 2.0, z + 0.9], all(color(CARRIER)), false));
    Container::of([x - LONG.0 / 2.0, HIGH, z - WIDE / 2.0], true, true, 7002).draw(EVERY, m);
}

/// A light mast: a pole, and four lamps round its top, looking out and down.
fn mast(x: f32, z: f32, m: &mut Mesh) {
    let top = 22.0;
    m.extend(cube([x - 0.4, 0.0, z - 0.4], [x + 0.4, 0.6, z + 0.4], all(color(CONCRETE_DARK)), false));
    m.extend(cube([x - 0.16, 0.6, z - 0.16], [x + 0.16, top, z + 0.16], all(color(STEEL)), false));
    m.extend(cube([x - 1.0, top, z - 1.0], [x + 1.0, top + 0.2, z + 1.0], all(color(STEEL)), false));
    for k in 0..4 {
        let (dx, dz) = [(1.0f32, 0.0f32), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)][k];
        let c = [x + dx * 0.8, top + 0.55, z + dz * 0.8];
        let f = norm([dx, -0.6, dz]);
        let r = norm(cross(f, [0.0, 1.0, 0.0]));
        let u = cross(r, f);
        let q = |a: f32, b: f32, d: f32| add(c, add(add(mul(r, a), mul(u, b)), mul(f, d)));
        let (w, h, d) = (0.3, 0.2, 0.12);
        m.push(face([q(-w, -h, d), q(w, -h, d), q(w, h, d), q(-w, h, d)], f, color(FLOOD).unlit()));
        m.push(face([q(w, -h, -d), q(-w, -h, -d), q(-w, h, -d), q(w, h, -d)], mul(f, -1.0), color(NAVY)));
        m.push(face([q(-w, h, -d), q(-w, h, d), q(w, h, d), q(w, h, -d)], u, color(NAVY)));
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::bumps::{Sc, graphics_within, halved};
    use super::super::super::gpu::{drawing_with, renderer_on};
    use super::*;
    use pms_draw::solid::{Ctx, Face};

    /// The graphics card (WARP, made for the test) draws the containers as solid does, as the feed has them (`container_fine`):
    /// every colour and mark, their doors, their ends and roofs, a twenty-footer; within the tolerance PTV's pictures are held to.
    #[test]
    fn the_graphics_card_draws_the_containers_as_solid_does() {
        let Ok(warp) = pms_draw::straight::warp() else { return };
        let mut gpu = Some(Box::new(renderer_on(warp)));
        assert!(gpu.as_ref().is_some_and(|g| g.is_ready()), "the shaders compiled");
        let mut m = Mesh::new();
        for (c, &mark) in MARKS.iter().enumerate() {
            let (k, tier) = (c % 4, c / 4);
            let b = Container { lo: [k as f32 * 1.5, tier as f32 * HIGH, -(k as f32) * 4.0], along_x: true, long: c != 5, c, mark: mark.max(i32::from(c == 5) * 2), seed: c as i32 * 17, doors_high: c % 2 == 0 };
            b.draw(EVERY, &mut m);
        }
        let m: Mesh = m.iter().map(|f| Face { mat: Mat { tex: Some(container_fine), ..f.mat }, ..*f }).collect();
        let (w, h) = (640usize, 480usize);
        let sc = Sc::new(w, h);
        let cam = super::super::cam::View { shoot: super::super::cam::Shoot::Orbit, eye: [-7.0, 7.5, 9.0], look: [7.0, 2.6, -6.0], fov: 55.0, roll: 0.0, fish: 0.0 }.cam(&sc);
        let draw = || {
            let mut fr = sc.frame(|_: usize, _: usize| [6, 6, 16]);
            fr.draw(&m, &cam, 0.55, &Ctx::default());
            halved(&fr, &sc).px
        };
        let fine = || super::super::super::fine::drawing(Some((85, 48)), || graphics_within(80, draw));
        let (cpu, on) = (fine(), drawing_with(&mut gpu, fine));
        let far: Vec<i32> = cpu.iter().zip(&on).map(|(a, b)| (0..3).map(|i| (i32::from(a[i]) - i32::from(b[i])).abs()).max().unwrap_or(0)).collect();
        let (over, mean) = (far.iter().filter(|d| **d > 60).count() as f64 / far.len() as f64, far.iter().map(|d| f64::from(*d)).sum::<f64>() / far.len() as f64);
        let lit = cpu.iter().filter(|p| **p != [6, 6, 16]).count();
        println!("{:.3}% off by more than 60, {mean:.3} on average, {:.0}% of it containers", over * 100.0, lit as f64 * 100.0 / cpu.len() as f64);
        assert!(lit * 5 > cpu.len(), "the containers fill a good part of the picture");
        assert!(over < 0.005 && mean < 1.0, "{:.2}% off by more than 60, {mean:.2} on average", over * 100.0);
        assert_eq!(gpu.as_ref().map(|g| g.counts()), Some((1, 0)), "drawn by the graphics card");
    }

    /// Each line's mark is on its side where it's meant to be, and none's off the side of a twenty-footer.
    #[test]
    fn the_marks_fit_their_boxes() {
        for mark in 1..=4 {
            let mut any = false;
            for i in 0..200 {
                for j in 0..40 {
                    let (x, y) = (-LONG.1 / 2.0 + i as f32 / 200.0 * LONG.1, -1.35 + j as f32 / 40.0 * HIGH);
                    if in_mark(mark, x, y, 0.62) {
                        any = true;
                        assert!(x.abs() < LONG.1 / 2.0 - 0.2 && y + 1.35 > 0.2 && y + 1.35 < HIGH - 0.15, "mark {mark} at {x}, {y}");
                    }
                }
            }
            assert!(any, "mark {mark}");
        }
    }
}
