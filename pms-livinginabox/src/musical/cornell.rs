//! The box: Cornell's, ten times its size, built as a stage set. Walls 0.12 thick round the inside's 5.5 m cube, its front open;
//! its blocks, its light, the teapot, Lena's frames, the footlights; the cracks, seams and matrices that come over it at the
//! bridge; the side walls' traps, which the pulpits' lifts come up through once they're down.

use super::stage::{CB, CS};
use super::*;

/// The blocks' corners on the floor (x, z), round each the way its faces face out, and their heights.
const TALL: [[f32; 2]; 4] = [[-1.45, 2.47], [0.13, 2.96], [-0.36, 4.56], [-1.94, 4.06]];
const TALL_HIGH: f32 = 3.3;
const SHORT: [[f32; 2]; 4] = [[-0.12, 1.14], [1.48, 0.65], [1.96, 2.25], [0.38, 2.72]];
const SHORT_HIGH: f32 = 1.65;

/// The ceiling's light (x and z, from and to), how far under the ceiling it hangs, its color and its rim's.
const LIGHT: [f32; 4] = [-0.65, 0.65, 2.225, 3.275];
const LIGHT_DOWN: f32 = 0.01;
const LIGHT_RGB: [u8; 3] = [255, 255, 250];
const RIM: f32 = 0.04;
const RIM_RGB: [u8; 3] = [180, 180, 176];

/// Lena: how big her picture is, her frame's width and color, how high her middle hangs and how far off the wall; where along
/// each wall (z), the red's and the green's.
const LENA: f32 = 1.6;
const FRAME: f32 = 0.06;
const FRAME_RGB: [u8; 3] = [48, 48, 48];
const LENA_UP: f32 = 3.3;
const LENA_OFF: f32 = 0.01;
const LENA_ALONG: [f32; 2] = [1.6, 3.9];

/// The footlights: a black trough along the front of the floor (x either way, z from and to, high), and its twelve lenses, each
/// so big (across and up its slope), tilted this far back from facing straight up, and their color.
const TROUGH: [f32; 4] = [2.6, 0.02, 0.17, 0.12];
const TROUGH_RGB: [u8; 3] = [14, 14, 18];
const LENSES: usize = 12;
const LENS: [f32; 2] = [0.3, 0.08];
const LENS_TILT: f32 = 35.0 * std::f32::consts::PI / 180.0;
const LENS_RGB: [u8; 3] = [255, 176, 90];

/// The teapot's color.
const POT_RGB: [u8; 3] = [206, 206, 203];

/// How far the cracks, seams and matrices stand off their walls, and how wide a crack is.
const OFF: f32 = 0.005;
pub const CRACK_WIDE: f32 = 0.04;

/// The cracks: which wall (0 the back, 1 the ceiling, 2 the red, 3 the green), when the first segment's drawn in,
/// and the points, in the wall's own two numbers (x and y on the back, x and z on the ceiling, z and y on the sides). Each
/// segment a beat after the one before.
const CRACKS: [(u8, i32, &[[f32; 2]]); 7] = [
    (0, 88_000, &[[0.62, 0.00], [0.50, 0.75], [0.72, 1.50], [0.46, 2.25], [0.64, 3.00], [0.42, 3.75], [0.60, 4.50], [0.38, 5.50]]),
    (1, 90_000, &[[0.38, 5.50], [0.18, 4.70], [0.44, 4.00], [0.65, 3.275]]),
    (0, 92_000, &[[0.46, 2.25], [1.10, 2.50], [1.62, 2.28], [2.20, 2.75], [2.75, 2.66]]),
    (3, 93_000, &[[5.50, 2.66], [4.95, 2.20], [4.30, 2.38], [3.55, 1.80], [2.80, 2.02], [2.00, 1.55]]),
    (0, 94_000, &[[0.60, 4.50], [-0.20, 4.78], [-0.92, 4.52], [-1.70, 4.95], [-2.75, 4.74]]),
    (2, 95_000, &[[5.50, 4.74], [4.62, 4.30], [3.90, 4.62], [3.25, 3.86], [2.70, 3.30], [2.55, 2.20], [1.70, 1.90], [0.90, 2.15]]),
    (1, 96_000, &[[-2.75, 1.20], [-1.90, 1.55], [-1.30, 1.25], [-0.65, 2.225]]),
];
const BEAT: i32 = 500;
const SEAMS_AT: i32 = 98_000;

/// The matrices: which wall (as the cracks', 4 the tall block's front), when, and their bottom left and top right corners in its
/// two numbers (on the tall block, along its front from its middle, and up).
const MATRICES: [(Id, u8, i32, [f32; 4]); 4] = [
    (Id::MatrixGreen, 3, 88_000, [1.6, 2.9, 0.4, 4.1]),
    (Id::MatrixBack, 0, 92_000, [1.0, 3.3, 2.3, 4.5]),
    (Id::MatrixBlock, 4, 94_000, [-0.6, 1.2, 0.6, 2.4]),
    (Id::MatrixRed, 2, 96_000, [3.3, 1.0, 4.5, 2.2]),
];

/// Texels across a wall, and across and up a block's face.
const WALL_TEXELS: u16 = 24;
const BLOCK_TEXELS: u16 = 16;

/// Where a point of a wall's own two numbers (as `CRACKS` has them) is, set `off` into the box from its inside face; which way
/// that face faces; and which way is right for someone in the box looking at it (and up is the other).
fn on_wall(wall: u8, a: f32, b: f32, off: f32) -> (V, V, V) {
    match wall {
        0 => ([a, b, DEEP - off], [0.0, 0.0, -1.0], [1.0, 0.0, 0.0]),
        1 => ([a, HIGH - off, b], [0.0, -1.0, 0.0], [1.0, 0.0, 0.0]),
        2 => ([-HALF + off, b, a], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
        _ => ([HALF - off, b, a], [-1.0, 0.0, 0.0], [0.0, 0.0, -1.0]),
    }
}

/// A tile made from its first corner and its two edges (across, then up): the light's (u, v) runs along them.
fn tile(tiles: &mut Vec<Tile>, o: V, u: V, v: V, (w, h): (u16, u16), rgb: [u8; 3], id: Id) -> u16 {
    tiles.push(Tile { pts: [o, add(o, u), add(add(o, u), v), add(o, v)], n: norm(cross(v, u)), w, h, rgb, id });
    (tiles.len() - 1) as u16
}

/// Where point `p` of a tile's plane is in the tile's (u, v).
fn uv(t: &Tile, p: V) -> [f32; 2] {
    let (u, v) = (sub(t.pts[1], t.pts[0]), sub(t.pts[3], t.pts[0]));
    let d = sub(p, t.pts[0]);
    [dot(d, u) / dot(u, u), dot(d, v) / dot(v, v)]
}

/// Face `f` painted `rgb` and lit by the part of tile `k` it lies over (its corners as the tile's: first to second along u).
fn mapped(tiles: &[Tile], k: u16, f: SetFace, rgb: [u8; 3]) -> SetFace {
    let t = &tiles[usize::from(k)];
    SetFace { paint: Paint::Baked { rgb, map: Map { tile: k, from: uv(t, f.pts[0]), to: uv(t, f.pts[2]) } }, ..f }
}

/// The face over the part of tile `k` from (u, v) `from` to `to`, painted as `paint` says with that part.
fn part(tiles: &[Tile], k: u16, from: [f32; 2], to: [f32; 2], paint: impl Fn(Map) -> Paint) -> SetFace {
    let t = &tiles[usize::from(k)];
    let at = |u: f32, v: f32| bilinear(&t.pts, u, v);
    let f = face([at(from[0], from[1]), at(to[0], from[1]), at(to[0], to[1]), at(from[0], to[1])], paint(Map { tile: k, from, to }));
    SetFace { n: t.n, ..f }
}

/// A point of a quad at (u, v).
pub(crate) fn bilinear(p: &[V; 4], u: f32, v: f32) -> V {
    add(add(mul(p[0], (1.0 - u) * (1.0 - v)), mul(p[1], u * (1.0 - v))), add(mul(p[2], u * v), mul(p[3], (1.0 - u) * v)))
}

/// A color darkened, as the walls' front edges are.
fn edged(rgb: [u8; 3]) -> [u8; 3] {
    rgb.map(|c| (f32::from(c) * 0.75).round() as u8)
}

/// Seam `k`'s line, where the box comes apart: a point on it, and the way across it the seam opens.
pub(super) fn seam_line(k: usize) -> (V, V) {
    match k {
        0 => ([-HALF, 0.0, DEEP], [1.0, 0.0, 0.0]),
        1 => ([HALF, 0.0, DEEP], [1.0, 0.0, 0.0]),
        2 => ([-HALF, HIGH, 0.0], [1.0, 0.0, 0.0]),
        3 => ([HALF, HIGH, 0.0], [1.0, 0.0, 0.0]),
        _ => ([0.0, HIGH, DEEP], [0.0, 0.0, 1.0]),
    }
}

/// A side wall (`side` -1 the red, 1 the green) and its trap: the wall built round the trap's hole as four slabs, its inside lit
/// by tile `k`, its edges its color darkened; the trap a slab of its own, its inside lit by the same tile, its edges striped.
fn side_wall(tiles: &[Tile], k: u16, side: f32, rgb: [u8; 3]) -> (Vec<SetFace>, Vec<SetFace>) {
    let (inside, outside) = if side < 0.0 { (3, 2) } else { (2, 3) };
    let x = if side < 0.0 { [-HALF - WALL, -HALF] } else { [HALF, HALF + WALL] };
    let paint = |s: usize, trap: bool| {
        Some(if s == inside {
            Paint::Baked { rgb, map: Map::whole(k) }
        } else if s == outside {
            Paint::Lit(OUTER)
        } else if trap {
            Paint::Hazard
        } else {
            Paint::Lit(edged(rgb))
        })
    };
    let [z0, z1, y0, y1] = TRAP;
    let slab = |zs: [f32; 2], ys: [f32; 2], trap: bool| -> Vec<SetFace> {
        cuboid([x[0], ys[0], zs[0]], [x[1], ys[1], zs[1]], &|p| p, &|s| paint(s, trap))
            .into_iter()
            .map(|f| if matches!(f.paint, Paint::Baked { .. }) { mapped(tiles, k, f, rgb) } else { f })
            .collect()
    };
    let mut wall = slab([0.0, DEEP], [0.0, y0], false);
    wall.extend(slab([0.0, DEEP], [y1, HIGH], false));
    wall.extend(slab([0.0, z0], [y0, y1], false));
    wall.extend(slab([z1, DEEP], [y0, y1], false));
    (wall, slab([z0, z1], [y0, y1], true))
}

/// A block standing on the floor on `corners`, `high` tall: each side and its top lit by a tile of its own.
fn block_faces(tiles: &mut Vec<Tile>, corners: &[[f32; 2]; 4], high: f32, id: Id) -> Vec<SetFace> {
    let at = |c: [f32; 2], y: f32| [c[0], y, c[1]];
    let up = BLOCK_TEXELS * (high / SHORT_HIGH).round() as u16;
    let mut out = Vec::new();
    for i in 0..4 {
        let (a, b) = (corners[i], corners[(i + 1) % 4]);
        let k = tile(tiles, at(a, 0.0), sub(at(b, 0.0), at(a, 0.0)), [0.0, high, 0.0], (BLOCK_TEXELS, up), WHITE, id);
        out.push(part(tiles, k, [0.0, 0.0], [1.0, 1.0], |map| Paint::Baked { rgb: WHITE, map }));
    }
    let c = corners.map(|c| at(c, high));
    let k = tile(tiles, c[0], sub(c[1], c[0]), sub(c[3], c[0]), (BLOCK_TEXELS, BLOCK_TEXELS), WHITE, id);
    tiles[usize::from(k)].pts = c;
    out.push(SetFace { pts: c, n: [0.0, 1.0, 0.0], paint: Paint::Baked { rgb: WHITE, map: Map::whole(k) } });
    let foot = corners.map(|c| at(c, 0.0));
    out.push(SetFace { pts: [foot[0], foot[3], foot[2], foot[1]], n: [0.0, -1.0, 0.0], paint: Paint::Lit(WHITE) });
    out
}

/// A strip `wide` across from `a` to `b` on a face facing `n`, facing that way too.
fn strip(a: V, b: V, n: V, wide: f32, paint: Paint) -> SetFace {
    let across = mul(norm(cross(n, sub(b, a))), wide / 2.0);
    let f = face([sub(a, across), sub(b, across), add(b, across), add(a, across)], paint);
    if dot(f.n, n) < 0.0 { back_of(f) } else { f }
}

/// Every piece of the box, and its tiles.
pub(super) fn pieces(tiles: &mut Vec<Tile>) -> Vec<Piece> {
    let still = |id, era, moves, faces| Piece { id, era, moves, faces };
    let gone = Era::Till(BOX_GONE);
    let wall = (WALL_TEXELS, WALL_TEXELS);
    // The box's five tiles, each across and up as someone in the box looking at it has them.
    let red = tile(tiles, [-HALF, 0.0, 0.0], [0.0, 0.0, DEEP], [0.0, HIGH, 0.0], wall, RED, Id::RedWall);
    let green = tile(tiles, [HALF, 0.0, DEEP], [0.0, 0.0, -DEEP], [0.0, HIGH, 0.0], wall, GREEN, Id::GreenWall);
    let back = tile(tiles, [-HALF, 0.0, DEEP], [2.0 * HALF, 0.0, 0.0], [0.0, HIGH, 0.0], wall, WHITE, Id::BackWall);
    let ceiling = tile(tiles, [-HALF, HIGH, DEEP], [2.0 * HALF, 0.0, 0.0], [0.0, 0.0, -DEEP], wall, WHITE, Id::Ceiling);
    let floor = tile(tiles, [-HALF, 0.0, 0.0], [2.0 * HALF, 0.0, 0.0], [0.0, 0.0, DEEP], wall, WHITE, Id::Floor);
    let mut out = Vec::new();

    let (red_wall, red_lid) = side_wall(tiles, red, -1.0, RED);
    let (green_wall, green_lid) = side_wall(tiles, green, 1.0, GREEN);
    out.push(still(Id::RedWall, Era::Always, Moves::Falls(-1), red_wall));
    out.push(still(Id::GreenWall, Era::Always, Moves::Falls(1), green_wall));
    out.push(still(Id::LidRed, Era::Always, Moves::Lid(0), red_lid));
    out.push(still(Id::LidGreen, Era::Always, Moves::Lid(1), green_lid));

    // The back wall: its inside lit where it shows, its ends behind the side walls.
    let mut faces = Vec::new();
    for (x0, x1, lit) in [(-HALF - WALL, -HALF, false), (-HALF, HALF, true), (HALF, HALF + WALL, false)] {
        for f in cuboid([x0, 0.0, DEEP], [x1, HIGH, DEEP + WALL], &|p| p, &|s| Some(if s == 0 && lit { Paint::Baked { rgb: WHITE, map: Map::whole(back) } } else { Paint::Lit(OUTER) })) {
            faces.push(if matches!(f.paint, Paint::Baked { .. }) { mapped(tiles, back, f, WHITE) } else { f });
        }
    }
    out.push(still(Id::BackWall, gone, Moves::FliesBack, faces));

    // The ceiling, over the side walls and the back wall; its front edge white darkened.
    let mut faces = Vec::new();
    for (lo, hi, lit) in [
        ([-HALF, HIGH, 0.0], [HALF, HIGH + WALL, DEEP], true),
        ([-HALF - WALL, HIGH, 0.0], [-HALF, HIGH + WALL, DEEP + WALL], false),
        ([HALF, HIGH, 0.0], [HALF + WALL, HIGH + WALL, DEEP + WALL], false),
        ([-HALF, HIGH, DEEP], [HALF, HIGH + WALL, DEEP + WALL], false),
    ] {
        let paint = |s: usize| {
            Some(match s {
                5 if lit => Paint::Baked { rgb: WHITE, map: Map::whole(ceiling) },
                0 => Paint::Lit(edged(WHITE)),
                _ => Paint::Lit(OUTER),
            })
        };
        for f in cuboid(lo, hi, &|p| p, &paint) {
            faces.push(if matches!(f.paint, Paint::Baked { .. }) { mapped(tiles, ceiling, f, WHITE) } else { f });
        }
    }
    out.push(still(Id::Ceiling, gone, Moves::FliesCeiling, faces));

    // The light, a little under the ceiling, and its rim, lit as the ceiling round it is.
    let y = HIGH - LIGHT_DOWN;
    let down = |x0: f32, x1: f32, z0: f32, z1: f32, paint: Paint| face([[x0, y, z1], [x1, y, z1], [x1, y, z0], [x0, y, z0]], paint);
    let [lx0, lx1, lz0, lz1] = LIGHT;
    let mut faces = vec![down(lx0, lx1, lz0, lz1, Paint::Glow { rgb: LIGHT_RGB, of: Glow::Key })];
    for (x0, x1, z0, z1) in [(lx0 - RIM, lx1 + RIM, lz0 - RIM, lz0), (lx0 - RIM, lx1 + RIM, lz1, lz1 + RIM), (lx0 - RIM, lx0, lz0, lz1), (lx1, lx1 + RIM, lz0, lz1)] {
        faces.push(mapped(tiles, ceiling, down(x0, x1, z0, z1, Paint::Lit(RIM_RGB)), RIM_RGB));
    }
    out.push(still(Id::LightPanel, gone, Moves::FliesCeiling, faces));

    let f = face([[-HALF, 0.0, 0.0], [HALF, 0.0, 0.0], [HALF, 0.0, DEEP], [-HALF, 0.0, DEEP]], Paint::Lit(WHITE));
    let f = if f.n[1] < 0.0 { back_of(f) } else { f };
    out.push(still(Id::Floor, Era::Always, Moves::Still, vec![mapped(tiles, floor, f, WHITE)]));

    let tall = block_faces(tiles, &TALL, TALL_HIGH, Id::TallBlock);
    out.push(still(Id::TallBlock, gone, Moves::Sinks, tall));
    let short = block_faces(tiles, &SHORT, SHORT_HIGH, Id::ShortBlock);
    out.push(still(Id::ShortBlock, gone, Moves::Sinks, short));
    out.push(still(Id::Teapot, Era::Always, Moves::Teapot, teapot(4, POT_RGB)));

    // Lena's frames: each a tile of its own, her picture its middle.
    for (i, (id, side)) in [(Id::LenaRed, -1.0f32), (Id::LenaGreen, 1.0)].into_iter().enumerate() {
        let out_by = LENA / 2.0 + FRAME;
        let along = LENA_ALONG[i];
        let x = side * (HALF - LENA_OFF);
        let (o, u) = if side < 0.0 { ([x, LENA_UP - out_by, along - out_by], [0.0, 0.0, 2.0 * out_by]) } else { ([x, LENA_UP - out_by, along + out_by], [0.0, 0.0, -2.0 * out_by]) };
        let k = tile(tiles, o, u, [0.0, 2.0 * out_by, 0.0], (4, 4), FRAME_RGB, id);
        let f = FRAME / (2.0 * out_by);
        let frame = |map| Paint::Baked { rgb: FRAME_RGB, map };
        let faces = vec![
            part(tiles, k, [f, f], [1.0 - f, 1.0 - f], |map| Paint::Lena { frame: i as u8, map }),
            part(tiles, k, [0.0, 0.0], [1.0, f], frame),
            part(tiles, k, [0.0, 1.0 - f], [1.0, 1.0], frame),
            part(tiles, k, [0.0, f], [f, 1.0 - f], frame),
            part(tiles, k, [1.0 - f, f], [1.0, 1.0 - f], frame),
        ];
        out.push(still(id, Era::Always, Moves::Falls(side as i8), faces));
    }

    // The footlights: the trough, and its lenses facing up and into the box, the left half's and the right's.
    let [half, z0, z1, high] = TROUGH;
    let mut faces = block([-half, 0.0, z0], [half, high, z1], Paint::Lit(TROUGH_RGB));
    let (s, c) = LENS_TILT.sin_cos();
    let up = [0.0, -s * LENS[1], c * LENS[1]];
    for i in 0..LENSES {
        let x = -half + 2.0 * half * (i as f32 + 0.5) / LENSES as f32;
        let mid = [x, high + 0.5 * s * LENS[1] + 0.002, (z0 + z1) / 2.0];
        let o = sub(sub(mid, [LENS[0] / 2.0, 0.0, 0.0]), mul(up, 0.5));
        let f = face([o, add(o, [LENS[0], 0.0, 0.0]), add(add(o, [LENS[0], 0.0, 0.0]), up), add(o, up)], Paint::Glow { rgb: LENS_RGB, of: Glow::Foot(u8::from(x > 0.0)) });
        faces.push(if f.n[1] < 0.0 { back_of(f) } else { f });
    }
    out.push(still(Id::Footlights, Era::Always, Moves::Still, faces));

    // The cracks, a piece for each wall they're on, each segment drawn in a beat after the one before; the seams.
    let mut cracks: [Vec<SetFace>; 4] = Default::default();
    for (wall, at, points) in CRACKS {
        for (i, ab) in points.windows(2).enumerate() {
            let (a, n, _) = on_wall(wall, ab[0][0], ab[0][1], OFF);
            let (b, _, _) = on_wall(wall, ab[1][0], ab[1][1], OFF);
            let layer = if wall == 0 { CB } else { CS };
            cracks[usize::from(wall)].push(strip(a, b, n, CRACK_WIDE, Paint::Crack { layer, at: at + BEAT * i as i32 }));
        }
    }
    let [back_cracks, ceiling_cracks, red_cracks, green_cracks] = cracks;
    out.push(still(Id::CracksBack, gone, Moves::FliesBack, back_cracks));
    out.push(still(Id::CracksCeiling, gone, Moves::FliesCeiling, ceiling_cracks));
    out.push(still(Id::CracksRed, Era::Always, Moves::Falls(-1), red_cracks));
    out.push(still(Id::CracksGreen, Era::Always, Moves::Falls(1), green_cracks));
    let seams = [Id::Seam0, Id::Seam1, Id::Seam2, Id::Seam3, Id::Seam4];
    for (k, id) in seams.into_iter().enumerate() {
        let (at, across) = seam_line(k);
        let inward = if k == 1 || k == 3 { -1.0 } else { 1.0 };
        let (a, b, n) = match k {
            0 | 1 => ([at[0], 0.0, DEEP - OFF], [at[0], HIGH, DEEP - OFF], [0.0, 0.0, -1.0]),
            2 | 3 => ([at[0], HIGH - OFF, 0.0], [at[0], HIGH - OFF, DEEP], [0.0, -1.0, 0.0]),
            _ => ([-HALF, HIGH - OFF, DEEP], [HALF, HIGH - OFF, DEEP], [0.0, -1.0, 0.0]),
        };
        let shift = mul(across, inward * SEAM_OPEN / 2.0 * if k == 4 { -1.0 } else { 1.0 });
        let f = strip(add(a, shift), add(b, shift), n, SEAM_OPEN, Paint::Crack { layer: CS, at: SEAMS_AT });
        out.push(still(id, Era::Till(TURN), Moves::Seam(k as u8), vec![f]));
    }

    // The matrices: one face each, for the digits to be lettered on.
    for (k, (id, wall, at, [a0, b0, a1, b1])) in MATRICES.into_iter().enumerate() {
        let paint = Paint::Matrix { k: k as u8, at };
        let (f, moves, era) = if wall == 4 {
            let (a, b) = ([TALL[0][0], 0.0, TALL[0][1]], [TALL[1][0], 0.0, TALL[1][1]]);
            let along = norm(sub(b, a));
            let n = norm(cross([0.0, 1.0, 0.0], along));
            let n = if n[2] > 0.0 { mul(n, -1.0) } else { n };
            let mid = add(mul(add(a, b), 0.5), mul(n, OFF));
            let o = add(add(mid, mul(along, a0)), [0.0, b0, 0.0]);
            let f = face([o, add(o, mul(along, a1 - a0)), add(add(o, mul(along, a1 - a0)), [0.0, b1 - b0, 0.0]), add(o, [0.0, b1 - b0, 0.0])], paint);
            (f, Moves::Sinks, gone)
        } else {
            let (o, _, right) = on_wall(wall, a0, b0, OFF);
            let (far, _, _) = on_wall(wall, a1, b1, OFF);
            let d = sub(far, o);
            let (u, v) = (mul(right, dot(d, right)), sub(d, mul(right, dot(d, right))));
            let f = face([o, add(o, u), add(add(o, u), v), add(o, v)], paint);
            let moves = match wall {
                0 => Moves::FliesBack,
                2 => Moves::Falls(-1),
                _ => Moves::Falls(1),
            };
            (f, moves, if wall == 0 { gone } else { Era::Always })
        };
        out.push(still(id, era, moves, vec![f]));
    }
    out
}
