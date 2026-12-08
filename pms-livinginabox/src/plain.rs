//! The room as a renderer that doesn't trace rays draws it: P&D's RAY SEX OFF (pms/src/money/interview.rs), beside the
//! photograph (`photograph`), RAY SEX ON. The same room, its front wall off as the photograph has it, as flat faces: each one
//! color (or Lena, or PTV's bars), lit by the one light such a renderer has, from above, nothing reflected, nothing seen through
//! glass, no shadow anywhere, the teapot cut coarse. Each face has four corners (a triangle's last two the same), in order round
//! it, and the way it faces: out of what it's part of, and into the room for the room's sides.

use super::*;

/// What a face is painted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Paint {
    /// A color, sRGB, lit.
    Color([u8; 3]),
    /// A color that glows: as bright however it's lit (the lamp, the picture lights).
    Glow([u8; 3]),
    /// Lena (`lena_rgb`): the face's first corner is her bottom left, its second her bottom right, its fourth her top left.
    Lena,
    /// PTV's bars, the same way round.
    Bars,
    /// One of the disco ball's tiles, of this color: it turns about `DISCO_MIDDLE`.
    Disco([u8; 3]),
}

/// A face: its corners, the way it faces, and what it's painted.
#[derive(Clone, Copy, Debug)]
pub struct Face {
    pub pts: [[f64; 3]; 4],
    pub n: [f64; 3],
    pub paint: Paint,
}

/// Where the disco ball's middle is.
pub const DISCO_MIDDLE: [f64; 3] = DISCO.0;

/// How finely its teapot's patches are cut, each way: coarse, as a game of the time had it.
const PLAIN_CUTS: usize = 5;

/// A light, as sRGB.
fn srgb(c: V) -> [u8; 3] {
    c.map(|l| code(l as f32).round() as u8)
}

/// PTV's bars at (`u` across, `v` up) the screen, each 0 to 1, as sRGB.
pub fn bars_at(u: f64, v: f64) -> [u8; 3] {
    srgb(bars(u, 1.0 - v).map(|l| l / TV_GLOW))
}

/// A box standing at `foot`, its width and depth halved `half`, `high` tall, turned `turn` about the vertical.
fn boxed_faces(foot: V, (hx, hz): (f64, f64), high: f64, turn: f64, paint: Paint, out: &mut Vec<Face>) {
    let c = |x: f64, y: f64, z: f64| add(turned([x, y, z], turn), foot);
    let (x0, x1, y0, y1, z0, z1) = (-hx, hx, 0.0, high, -hz, hz);
    let sides: [(V, [V; 4]); 6] = [
        ([1.0, 0.0, 0.0], [c(x1, y0, z0), c(x1, y1, z0), c(x1, y1, z1), c(x1, y0, z1)]),
        ([-1.0, 0.0, 0.0], [c(x0, y0, z0), c(x0, y0, z1), c(x0, y1, z1), c(x0, y1, z0)]),
        ([0.0, 1.0, 0.0], [c(x0, y1, z0), c(x0, y1, z1), c(x1, y1, z1), c(x1, y1, z0)]),
        ([0.0, -1.0, 0.0], [c(x0, y0, z0), c(x1, y0, z0), c(x1, y0, z1), c(x0, y0, z1)]),
        ([0.0, 0.0, 1.0], [c(x0, y0, z1), c(x1, y0, z1), c(x1, y1, z1), c(x0, y1, z1)]),
        ([0.0, 0.0, -1.0], [c(x0, y0, z0), c(x0, y1, z0), c(x1, y1, z0), c(x1, y0, z0)]),
    ];
    for (n, pts) in sides {
        out.push(Face { pts, n: turned(n, turn), paint });
    }
}

/// A ball, `paint` for each of its faces (by band from its foot, and round).
fn ball_faces((c, r): (V, f64), paint: impl Fn(usize, usize) -> Paint, out: &mut Vec<Face>) {
    const BANDS: usize = 8;
    const ROUND: usize = 12;
    let at = |i: usize, j: usize| {
        let (a, b) = (PI * i as f64 / BANDS as f64 - FRAC_PI_2, TAU * j as f64 / ROUND as f64);
        add(c, mul([a.cos() * b.cos(), a.sin(), a.cos() * b.sin()], r))
    };
    for i in 0..BANDS {
        for j in 0..ROUND {
            let pts = [at(i, j), at(i, j + 1), at(i + 1, j + 1), at(i + 1, j)];
            let mid = mul(add(add(pts[0], pts[1]), add(pts[2], pts[3])), 0.25);
            out.push(Face { pts, n: norm(sub(mid, c)), paint: paint(i, j) });
        }
    }
}

/// A flat face from its corners (in order round it), facing `n`.
fn flat(pts: [V; 4], n: V, paint: Paint) -> Face {
    Face { pts, n, paint }
}

/// The room, its front wall off, as faces.
pub fn faces() -> Vec<Face> {
    let mut out = Vec::new();
    let (x0, x1, z0, z1) = (-HALF, HALF, -DEEP, 0.0);
    // Its sides, facing into it: the floor, the ceiling, the red wall, the green, the back.
    out.push(flat([[x0, 0.0, z0], [x1, 0.0, z0], [x1, 0.0, z1], [x0, 0.0, z1]], [0.0, 1.0, 0.0], Paint::Color(srgb(WHITE))));
    out.push(flat([[x0, HIGH, z0], [x0, HIGH, z1], [x1, HIGH, z1], [x1, HIGH, z0]], [0.0, -1.0, 0.0], Paint::Color(srgb(WHITE))));
    out.push(flat([[x0, 0.0, z0], [x0, 0.0, z1], [x0, HIGH, z1], [x0, HIGH, z0]], [1.0, 0.0, 0.0], Paint::Color(srgb(RED))));
    out.push(flat([[x1, 0.0, z0], [x1, HIGH, z0], [x1, HIGH, z1], [x1, 0.0, z1]], [-1.0, 0.0, 0.0], Paint::Color(srgb(GREEN))));
    out.push(flat([[x0, 0.0, z0], [x0, HIGH, z0], [x1, HIGH, z0], [x1, 0.0, z0]], [0.0, 0.0, 1.0], Paint::Color(srgb(WHITE))));
    // The light in the ceiling.
    let (lamp, hx, hz) = LAMP;
    let y = HIGH - 0.01;
    out.push(flat([[lamp[0] - hx, y, lamp[2] - hz], [lamp[0] + hx, y, lamp[2] - hz], [lamp[0] + hx, y, lamp[2] + hz], [lamp[0] - hx, y, lamp[2] + hz]], [0.0, -1.0, 0.0], Paint::Glow([255, 255, 255])));
    // Whitted's rug, a face a check.
    let (at, half, check) = RUG;
    let n = (2.0 * half / check).round() as usize;
    for i in 0..n {
        for j in 0..n {
            let (x, z) = (at[0] - half + i as f64 * check, at[2] - half + j as f64 * check);
            let color = if (i + j) % 2 == 0 { RUG_RED } else { RUG_YELLOW };
            out.push(flat([[x, 0.003, z], [x + check, 0.003, z], [x + check, 0.003, z + check], [x, 0.003, z + check]], [0.0, 1.0, 0.0], Paint::Color(srgb(color))));
        }
    }
    // Lena on each wall but the front, framed, and her light over her.
    let half = LENA_SIZE / 2.0;
    let edge = half + LENA_FRAME;
    for w in WALLS.iter().filter(|w| w.side != 5) {
        let mut n = [0.0; 3];
        n[w.axis] = w.out;
        out.push(flat([w.point(0.004, LENA_HIGH - edge, -edge), w.point(0.004, LENA_HIGH - edge, edge), w.point(0.004, LENA_HIGH + edge, edge), w.point(0.004, LENA_HIGH + edge, -edge)], n, Paint::Color(srgb(FRAME))));
        out.push(flat([w.point(0.008, LENA_HIGH - half, -half * w.right), w.point(0.008, LENA_HIGH - half, half * w.right), w.point(0.008, LENA_HIGH + half, half * w.right), w.point(0.008, LENA_HIGH + half, -half * w.right)], n, Paint::Lena));
        let f = fixture(w);
        for (foot, halves, high) in f.boxes {
            boxed_faces(foot, halves, high, 0.0, Paint::Color(srgb(BRASS)), &mut out);
        }
        // Its tube, square: a game of the time had no round ones.
        boxed_faces(sub(f.tube, [0.0, TUBE_R, 0.0]), w.halves(TUBE_HALF, TUBE_R), 2.0 * TUBE_R, 0.0, Paint::Color(srgb(BRASS)), &mut out);
        let y = TUBE_HIGH - TUBE_R - 0.004;
        out.push(flat([w.point(TUBE_OUT - TUBE_R, y, -GLOW_HALF), w.point(TUBE_OUT - TUBE_R, y, GLOW_HALF), w.point(TUBE_OUT, y, GLOW_HALF), w.point(TUBE_OUT, y, -GLOW_HALF)], [0.0, -1.0, 0.0], Paint::Glow([214, 228, 255])));
    }
    // The tall block, the TV and its bars.
    let (foot, half, high, turn) = BLOCK;
    boxed_faces(foot, (half, half), high, turn, Paint::Color(srgb(WHITE)), &mut out);
    let to = sub(FROM, TV_AT);
    let tv_turn = to[0].atan2(to[2]);
    boxed_faces(TV_AT, (CABINET.0, CABINET.1), CABINET.2, tv_turn, Paint::Color(srgb(WOOD)), &mut out);
    let set = add(TV_AT, [0.0, CABINET.2, 0.0]);
    boxed_faces(set, (SET.0, SET.1), SET.2, tv_turn, Paint::Color(srgb(PLASTIC)), &mut out);
    let screen = |x: f64, y: f64| add(set, turned([x, y, SET.1 + 0.004], tv_turn));
    out.push(flat([screen(-SCREEN.0, SCREEN.1), screen(SCREEN.0, SCREEN.1), screen(SCREEN.0, SCREEN.2), screen(-SCREEN.0, SCREEN.2)], turned([0.0, 0.0, 1.0], tv_turn), Paint::Bars));
    // The balls: glass, mirror and disco, and the disco ball's chain; the pin spots on it.
    ball_faces(GLASS, |_, _| Paint::Color([168, 214, 224]), &mut out);
    ball_faces(CHROME, |_, _| Paint::Color([150, 150, 156]), &mut out);
    ball_faces(DISCO, |i, j| Paint::Disco(if (i + j) % 2 == 0 { [214, 214, 220] } else { [104, 104, 116] }), &mut out);
    let chain = [DISCO.0[0], DISCO.0[1] + DISCO.1, DISCO.0[2]];
    boxed_faces(chain, (0.012, 0.012), HIGH - chain[1], 0.0, Paint::Color([90, 90, 90]), &mut out);
    for pin in PINS {
        boxed_faces(sub(pin, [0.0, 0.12, 0.0]), (0.12, 0.12), 0.12, 0.0, Paint::Color([40, 40, 44]), &mut out);
    }
    // The teapot, coarse, each triangle both ways (its patches don't all wind the same way).
    let patches = patches(TEAPOT).expect("the teapot's patches are as they were posted");
    for t in teapot(&patches, PLAIN_CUTS) {
        let n = norm(cross(sub(t[1], t[0]), sub(t[2], t[0])));
        out.push(Face { pts: [t[0], t[1], t[2], t[2]], n, paint: Paint::Color(srgb(POT)) });
        out.push(Face { pts: [t[0], t[2], t[1], t[1]], n: mul(n, -1.0), paint: Paint::Color(srgb(POT)) });
    }
    out
}
