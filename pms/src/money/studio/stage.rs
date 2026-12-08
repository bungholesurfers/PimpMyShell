//! BAD MONEY's set, in 3D, as a 1985 video's would have been: flat-shaded, saturated, chunky. A round red carpet on a checked
//! floor; the curved desk, steel-framed, frosted panels either side of a red one with P&D in gold, squeeze-toy bulls, pigs and
//! bears along its top, the gold bull at one end, the sound board and the big red button; behind, two rows of monitors, the ON
//! AIR ring over his head, warm red walls with P&D on them; gold dollar signs on the walls round the room, as the 1985 video
//! had lightning bolts; a wall of monitors he faces, two studio cameras, and the lighting grid. And round the room, so that every
//! camera has something behind him: a giant gold coin on the left wall over stacks of gold bars, a board on the right wall with
//! a green arrow zigzagging up it, a cart of monitors on the floor, and lights on stands. Ours, drawn from nothing but boxes.
//!
//! In metres, more or less: the floor at y 0, Max standing at z 0.2 facing -z (the front cameras), the desk's top at 1.

use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::sync::LazyLock;

use super::kit::{annulus, band, beam, block, lettered, prism, quad, round, tri};
use crate::iss::solid::{Cam, Ctx, Frame, LIGHT, Mesh, Rgb, Side, Tex, V3, add, color, cube, dot, mix, mul, one, place, shade, textured, turn};
use crate::money::market::hash2;

pub(super) const MAX_AT: V3 = [0.0, 0.0, 0.2];
/// The cart of monitors on the floor, front right, its screens toward him: a camera peeks over it.
pub(super) const CART: V3 = [1.42, 0.0, -2.2];
/// The desk: its curve's middle (Max), its radii out and in, how far round it goes either side, and its top.
const DESK_C: V3 = MAX_AT;
const DESK_R: f32 = 1.0;
const DESK_IN: f32 = 0.62;
const DESK_A: f32 = 1.3;
pub(super) const DESK_TOP: f32 = 1.0;
/// Where things are on the desk, round it (as `kit::round` has it) and out from its middle: the big red button, the sound
/// board, the wok, and the bear before it's chopped.
const BUTTON: (f32, f32) = (0.78, 0.76);
const BOARD: (f32, f32) = (-0.92, 0.72);
const WOK: (f32, f32) = (-0.45, 0.78);
const BEAR: (f32, f32) = (0.42, 0.8);

const WALL_TOP: Rgb = [128, 30, 26];
const WALL_LOW: Rgb = [246, 100, 40];
const PAPER: Rgb = [140, 18, 30];
const DOLLAR: Rgb = [255, 196, 50];
const PILLAR: Rgb = [92, 20, 18];
const BEZEL: Rgb = [40, 40, 54];
const STEEL: Rgb = [214, 220, 236];
const STEEL_DARK: Rgb = [118, 124, 142];
const DESK_RED: Rgb = [196, 22, 30];
const DESK_INSIDE: Rgb = [70, 16, 22];
const FROSTED: Rgb = [236, 190, 196];
const GOLD: Rgb = [255, 204, 56];
const COIN_RIM: Rgb = [214, 150, 24];
const CARPET: Rgb = [200, 34, 36];
const CARPET_RIM: Rgb = [120, 18, 26];
const CHECK_DARK: Rgb = [44, 36, 52];
const CHECK_LIGHT: Rgb = [226, 220, 232];
const GRID: Rgb = [70, 70, 84];
const LAMP: Rgb = [255, 246, 214];
const CEILING: Rgb = [24, 22, 34];
const BULL: Rgb = [236, 36, 30];
const HORN: Rgb = [255, 226, 60];
const PIG: Rgb = [255, 160, 186];
const PIG_DARK: Rgb = [226, 110, 140];
const BEAR_GREY: Rgb = [156, 160, 172];
const BEAR_DARK: Rgb = [100, 104, 116];
const INK: Rgb = [24, 22, 28];
const RED_BUTTON: Rgb = [220, 24, 24];
const RED_LIT: Rgb = [255, 140, 120];
const BOARD_GREY: Rgb = [60, 62, 74];
const WOK_BLACK: Rgb = [46, 46, 54];
const FLAME: Rgb = [255, 128, 20];
const FLAME_CORE: Rgb = [255, 236, 90];

// --- Textures ------------------------------------------------------------------------------------------------------------------
// The room's are asked for every pixel of a plate, so they keep to multiplying and adding: without SSE4.1 in the build's target,
// f32's floor, fract and rem_euclid are each a call into the C library, and a division by a constant is a division.

/// The whole number at or below `x`, for one not far from 0.
fn below(x: f32) -> i32 {
    let t = x as i32;
    t - i32::from(x < t as f32)
}

/// The back wall's bands, warm red, darker toward the top.
const BANDS: [Rgb; 8] = {
    let mut out = [[0; 3]; 8];
    let mut i = 0;
    while i < 8 {
        let mut c = 0;
        while c < 3 {
            out[i][c] = ((WALL_LOW[c] as i32 * (7 - i as i32) + WALL_TOP[c] as i32 * i as i32) / 7) as u8;
            c += 1;
        }
        i += 1;
    }
    out
};

/// Which of the back wall's bands a height is in.
fn wall_band(y: f32) -> usize {
    ((y * (8.0 / 3.6)) as i32).clamp(0, 7) as usize
}

/// The back wall.
fn wall(_: &Ctx, _: [i32; 2], _u: f32, _v: f32, o: V3) -> Rgb {
    BANDS[wall_band(o[1])]
}

/// P&D, painted big on a panel of the back wall.
fn wall_letters(c: &Ctx, p: [i32; 2], u: f32, v: f32, o: V3) -> Rgb {
    if lettered("P&D", u, v, 0.06) { [255, 150, 70] } else { wall(c, p, u, v, o) }
}

/// Whether a point of the walls round the room, `along` them and `up`, is on one of the gold dollar signs on their red, as the
/// 1985 video's wallpaper had lightning bolts: a sign each 42 cm, every other row a half along.
fn dollar(sign: &[u8; 5], along: f32, up: f32) -> bool {
    let up = up * (1.0 / 0.42);
    let row = below(up);
    let a = along * (1.0 / 0.42) + if row % 2 == 0 { 0.0 } else { 0.5 };
    let (fx, fy) = (a - below(a) as f32, up - row as f32);
    let (x, y) = ((fx - 0.3) * 7.5, (0.8 - fy) * (5.0 / 0.6));
    (0.0..3.0).contains(&x) && (0.0..5.0).contains(&y) && sign[y as usize] & (4 >> x as usize) != 0
}

/// Which of the floor's colors a point of it is: the round red carpet, its rim, or the checks past it, dark or light.
fn floor(x: f32, z: f32) -> usize {
    let r2 = x * x + (z - MAX_AT[2]) * (z - MAX_AT[2]);
    if r2 < 1.62 * 1.62 {
        0
    } else if r2 < 1.74 * 1.74 {
        1
    } else if (below(x * (1.0 / 0.6)) + below(z * (1.0 / 0.6))) % 2 != 0 {
        2
    } else {
        3
    }
}

/// A monitor's picture, by its own numbers (which it is, and what it shows): a chart up or down, P&D, or candles. Lit from
/// inside.
fn screen(_: &Ctx, p: [i32; 2], u: f32, v: f32, _o: V3) -> Rgb {
    let base = mix([24, 44, 120], [60, 120, 220], v);
    match p[1] {
        1 => {
            if lettered("P&D", u, v, 0.18) { GOLD } else { [30, 30, 90] }
        }
        2 => {
            // Candles, red and green, each a little up or down.
            let i = (u * 6.0) as u32;
            let h = 0.25 + (hash2(p[0] as u32, i) % 50) as f32 / 100.0;
            let up = hash2(p[0] as u32 ^ 7, i).is_multiple_of(2);
            let x = u * 6.0 - i as f32;
            if (0.3..0.7).contains(&x) && v > 0.15 && v < 0.15 + h * 0.7 { if up { [40, 230, 90] } else { [255, 70, 60] } } else { [16, 20, 40] }
        }
        _ => {
            let up = p[0] % 2 == 0;
            // A zigzag of three legs, up or down.
            let t = u * 3.0;
            let leg = below(t);
            let f = t - leg as f32;
            let wiggle = if leg % 2 == 0 { f } else { 1.0 - f } * 0.18;
            let line = if up { 0.18 + u * 0.6 + wiggle } else { 0.82 - u * 0.6 - wiggle };
            if (v - line).abs() < 0.07 {
                if up { [60, 255, 110] } else { [255, 80, 70] }
            } else if v * 4.0 - (below(v * 4.0) as f32) < 0.06 {
                shade(base, 0.8)
            } else {
                base
            }
        }
    }
}

/// The desk's middle panel, a part of it of four (its own numbers): red, P&D in gold over a gold rule.
fn desk_logo(_: &Ctx, p: [i32; 2], u: f32, v: f32, _o: V3) -> Rgb {
    let across = (p[0] as f32 + u) / p[1].max(1) as f32;
    if lettered("P&D", across, (v - 0.2) / 0.8, 0.12) || ((0.18..0.24).contains(&v) && (0.16..0.84).contains(&across)) {
        return GOLD;
    }
    DESK_RED
}

/// Frosted glass, lighter toward the top.
fn frosted(_: &Ctx, _: [i32; 2], _u: f32, v: f32, _o: V3) -> Rgb {
    mix(shade(FROSTED, 0.8), FROSTED, v)
}

/// The giant coin's face, by its own point (its middle at 0, 0.75 across): a rim, and a dollar sign, darker gold on gold.
fn coin_face(_: &Ctx, _: [i32; 2], _u: f32, _v: f32, o: V3) -> Rgb {
    let r2 = o[0] * o[0] + o[1] * o[1];
    if r2 > 0.62 * 0.62 {
        return COIN_RIM;
    }
    if lettered("$", (o[0] / 0.62 + 1.0) / 2.0, (o[1] / 0.62 + 1.0) / 2.0, 0.24) { COIN_RIM } else { GOLD }
}

/// The arrow board's face: navy, a lighter grid over it.
fn board_face(_: &Ctx, _: [i32; 2], u: f32, v: f32, _o: V3) -> Rgb {
    let (gu, gv) = (u * 8.0, v * 6.0);
    if gu - below(gu) as f32 > 0.94 || gv - below(gv) as f32 > 0.92 { [52, 70, 150] } else { [16, 24, 72] }
}

/// The ring's band, a part of it of eight round the front (its own numbers): ON AIR in white on red.
fn on_air(_: &Ctx, p: [i32; 2], u: f32, v: f32, _o: V3) -> Rgb {
    if !(0.18..0.82).contains(&v) {
        return STEEL;
    }
    if p[1] > 0 && lettered(crate::lang::money::ON_AIR.t(), (p[0] as f32 + u) / p[1] as f32, (v - 0.18) / 0.64, 0.08) {
        return [255, 255, 255];
    }
    [236, 34, 30]
}

// --- The set -------------------------------------------------------------------------------------------------------------------

/// A row of monitors facing -z, `n` across from `x0`, each `w` by `h`, `gap` apart, their bottoms at `y`, their fronts at `z`:
/// bezels, and pictures lit from inside, numbered from `first`, showing what `kinds` deals them in turn.
#[allow(clippy::too_many_arguments)]
fn monitors(out: &mut Mesh, n: i32, x0: f32, w: f32, h: f32, gap: f32, y: f32, z: f32, first: i32, kinds: &[i32]) {
    for i in 0..n {
        let x = x0 + i as f32 * (w + gap);
        out.extend(block([x, y, z], [x + w, y + h, z + 0.12], color(BEZEL)));
        let b = 0.035;
        let kind = kinds[i as usize % kinds.len()];
        let pts = [[x + b, y + b, z - 0.005], [x + w - b, y + b, z - 0.005], [x + w - b, y + h - b, z - 0.005], [x + b, y + h - b, z - 0.005]];
        out.push(quad(pts, [x + w / 2.0, y + h / 2.0, z + 1.0], textured(screen).unlit().with([first + i, kind])));
    }
}

/// The desk: its curved front of frosted panels either side of the red one, the steel that frames them, its top, its inside.
fn desk(out: &mut Mesh) {
    let c = DESK_C;
    let (y0, y1, top) = (0.06, DESK_TOP - 0.04, DESK_TOP);
    band(c, DESK_R, y0, y1, -DESK_A, -0.36, 6, true, |_| textured(frosted), out);
    band(c, DESK_R, y0, y1, -0.36, 0.36, 4, true, |i| textured(desk_logo).with([i as i32, 4]), out);
    band(c, DESK_R, y0, y1, 0.36, DESK_A, 6, true, |_| textured(frosted), out);
    for a in [-DESK_A, -0.36, 0.36, DESK_A] {
        let (p, q) = (round(c, DESK_R + 0.02, a, 0.0), round(c, DESK_R + 0.02, a, top));
        out.extend(beam(p, q, 0.05, 0.05, [0.0, 0.0, -1.0], color(STEEL)));
    }
    // The kick at the floor, and the rail over it.
    band(c, DESK_R - 0.03, 0.0, y0, -DESK_A, DESK_A, 16, true, |_| color(STEEL_DARK), out);
    band(c, DESK_R + 0.012, y0, y0 + 0.04, -DESK_A, DESK_A, 16, true, |_| color(STEEL), out);
    // The top, dark glass, a steel lip round its front, and its inside, dark, toward him.
    annulus(c, DESK_IN, DESK_R + 0.03, top, -DESK_A, DESK_A, 16, true, color([90, 92, 106]), out);
    band(c, DESK_R + 0.03, y1, top, -DESK_A, DESK_A, 16, true, |_| color(STEEL), out);
    band(c, DESK_IN, 0.0, top, -DESK_A, DESK_A, 12, false, |_| color(DESK_INSIDE), out);
    for a in [-DESK_A, DESK_A] {
        let pts = [round(c, DESK_IN, a, 0.0), round(c, DESK_R + 0.03, a, 0.0), round(c, DESK_R + 0.03, a, top), round(c, DESK_IN, a, top)];
        out.push(quad(pts, round(c, (DESK_IN + DESK_R) / 2.0, a * 0.9, 0.5), color(DESK_INSIDE)));
    }
}

/// A squeeze toy, its head toward +x, sitting on y 0: a bull, a pig or a bear (`kind` 0 or 2, 1, 3).
pub(super) fn toy(kind: usize) -> Mesh {
    let body = match kind {
        1 => PIG,
        3 => BEAR_GREY,
        _ => BULL,
    };
    let mut m = block([-0.075, 0.0, -0.04], [0.045, 0.065, 0.04], color(body));
    m.extend(block([0.03, 0.035, -0.033], [0.095, 0.095, 0.033], color(body)));
    match kind {
        1 => {
            m.extend(block([0.095, 0.045, -0.018], [0.108, 0.075, 0.018], color(PIG_DARK)));
            for z in [-0.03, 0.018] {
                m.extend(block([0.045, 0.095, z], [0.065, 0.11, z + 0.012], color(PIG_DARK)));
            }
        }
        3 => {
            m.extend(block([0.095, 0.045, -0.014], [0.108, 0.07, 0.014], color(BEAR_DARK)));
            for z in [-0.034, 0.016] {
                m.extend(block([0.04, 0.095, z], [0.065, 0.118, z + 0.018], color(BEAR_DARK)));
            }
        }
        _ => {
            for z in [-1.0f32, 1.0] {
                m.extend(beam([0.06, 0.09, 0.025 * z], [0.075, 0.125, 0.05 * z], 0.016, 0.016, [1.0, 0.0, 0.0], color(HORN)));
            }
        }
    }
    m
}

/// The gold bull: a big one, on a black plinth, head down, horns out.
fn gold_bull() -> Mesh {
    let gold = color(GOLD);
    let mut m = block([-0.2, 0.0, -0.1], [0.2, 0.05, 0.1], color(INK));
    m.extend(prism(&[(-0.17, 0.12), (0.1, 0.11), (0.14, 0.2), (0.06, 0.27), (-0.13, 0.26), (-0.19, 0.2)], -0.07, 0.07, gold, gold, gold));
    m.extend(prism(&[(0.1, 0.12), (0.2, 0.1), (0.24, 0.16), (0.2, 0.24), (0.12, 0.24)], -0.055, 0.055, gold, gold, gold));
    for (x, z) in [(-0.14, -0.05), (-0.14, 0.03), (0.06, -0.05), (0.06, 0.03)] {
        m.extend(block([x, 0.05, z], [x + 0.035, 0.13, z + 0.025], gold));
    }
    for z in [-1.0f32, 1.0] {
        m.extend(beam([0.19, 0.22, 0.04 * z], [0.24, 0.29, 0.11 * z], 0.025, 0.025, [1.0, 0.0, 0.0], gold));
    }
    m.extend(beam([-0.18, 0.22, 0.0], [-0.24, 0.12, 0.0], 0.02, 0.02, [0.0, 0.0, 1.0], gold));
    m
}

/// The sound board: a sloped box, two rows of red buttons with white tops.
fn sound_board() -> Mesh {
    let side = color(BOARD_GREY);
    // Its side's outline across x is its depth: turned a quarter round, its high edge is toward the cameras (-z), its low one
    // toward him.
    let shape = prism(&[(-0.02, 0.0), (0.12, 0.0), (0.12, 0.07), (-0.02, 0.025)], -0.2, 0.2, side, side, side);
    let mut m = place(&shape, [1.0; 3], [0.0, FRAC_PI_2, 0.0], [0.0; 3]);
    for row in 0..2 {
        for i in 0..5 {
            let x = -0.16 + i as f32 * 0.08;
            let z = -0.02 - row as f32 * 0.06;
            let y = 0.025 + (0.02 - z) / 0.14 * 0.045 - 0.006;
            m.extend(cube([x - 0.018, y, z - 0.018], [x + 0.018, y + 0.03, z + 0.018], one(Side::Top, color([250, 250, 250]), color(RED_BUTTON)), false));
        }
    }
    m
}

/// A studio camera on its pedestal, its lens toward -z, its tally light red.
fn studio_camera() -> Mesh {
    let dark = color([50, 52, 62]);
    let mut m = block([-0.25, 0.0, -0.25], [0.25, 0.08, 0.25], dark);
    m.extend(block([-0.05, 0.08, -0.05], [0.05, 1.2, 0.05], color([120, 124, 140])));
    m.extend(block([-0.17, 1.2, -0.3], [0.17, 1.48, 0.3], color([70, 72, 86])));
    m.extend(block([-0.1, 1.24, -0.48], [0.1, 1.44, -0.3], color([30, 30, 36])));
    m.extend(block([-0.2, 1.3, 0.3], [0.2, 1.52, 0.36], dark));
    m.extend(block([0.12, 1.48, -0.26], [0.16, 1.52, -0.22], color([255, 30, 30]).unlit()));
    m
}

/// Which way round (about y) turns something that faces -z to face from `from` to `to`.
fn turned_to(from: V3, to: V3) -> f32 {
    let (dx, dz) = (to[0] - from[0], to[2] - from[2]);
    (-dx).atan2(-dz)
}

/// The cart of monitors, its screens toward -z: a steel cart, two sets on it and one more on those, to one side.
fn cart() -> Mesh {
    let mut m = block([-0.36, 0.08, -0.26], [0.36, 0.74, 0.26], color(STEEL_DARK));
    for (x, z) in [(-0.3, -0.2), (0.3, -0.2), (-0.3, 0.2), (0.3, 0.2)] {
        m.extend(block([x - 0.04, 0.0, z - 0.04], [x + 0.04, 0.08, z + 0.04], color(INK)));
    }
    for (lo, hi, kind) in [([-0.35, 0.74, -0.22], [-0.01, 1.04, 0.2], 0), ([0.01, 0.74, -0.22], [0.35, 1.04, 0.2], 2), ([-0.05, 1.04, -0.2], [0.29, 1.32, 0.18], 1)] {
        m.extend(block(lo, hi, color([58, 58, 70])));
        let b = 0.03;
        let z = lo[2] - 0.004;
        let pts = [[lo[0] + b, lo[1] + b, z], [hi[0] - b, lo[1] + b, z], [hi[0] - b, hi[1] - b, z], [lo[0] + b, hi[1] - b, z]];
        m.push(quad(pts, [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, z + 1.0], textured(screen).unlit().with([40 + kind, kind])));
    }
    m
}

/// A light on a stand, its lamp toward -z: three legs, a pole, and a lamp with a lit front and barn doors.
fn light_stand() -> Mesh {
    let mut m = Vec::new();
    for k in 0..3 {
        let a = k as f32 / 3.0 * TAU;
        m.extend(beam([0.32 * a.sin(), 0.0, 0.32 * a.cos()], [0.0, 0.5, 0.0], 0.03, 0.03, [0.0, 1.0, 0.0], color(INK)));
    }
    m.extend(block([-0.025, 0.4, -0.025], [0.025, 2.05, 0.025], color(STEEL_DARK)));
    m.extend(cube([-0.17, 1.95, -0.14], [0.17, 2.25, 0.14], one(Side::Front, color(LAMP).unlit(), color(INK)), false));
    for x in [-1.0f32, 1.0] {
        m.extend(beam([0.17 * x, 2.1, -0.14], [0.26 * x, 2.1, -0.28], 0.28, 0.015, [0.0, 0.0, -1.0], color([40, 40, 48])));
    }
    m
}

/// The giant coin, its face toward -z: a disc of twenty sides, a dollar sign on its face.
fn coin() -> Mesh {
    let outline: Vec<(f32, f32)> = (0..20).map(|i| (i as f32 / 20.0 * TAU).sin_cos()).map(|(s, c)| (0.75 * s, 0.75 * c)).collect();
    prism(&outline, -0.06, 0.06, textured(coin_face), color(COIN_RIM), color(COIN_RIM))
}

/// A gold bar, along x: wider at its foot.
fn gold_bar() -> Mesh {
    let (gold, rim) = (color(GOLD), color(COIN_RIM));
    prism(&[(-0.2, 0.0), (0.2, 0.0), (0.16, 0.09), (-0.16, 0.09)], -0.08, 0.08, rim, rim, gold)
}

fn on_desk((a, r): (f32, f32), up: f32) -> V3 {
    round(DESK_C, r, a, DESK_TOP + up)
}

/// The room's walls: x from and to, z from and to, and the ceiling's height.
const ROOM: (f32, f32, f32, f32, f32) = (-4.6, 4.6, -4.6, 1.9, 3.9);

/// A frame of the room's floor, walls and ceiling as `cam` (at `eye`) sees them, `pw` by `ph`, lit as the renderer lights a face
/// with `ambient` of the light everywhere, and with nothing yet in front of them: what's behind everything else, painted a pixel
/// at a time rather than drawn as faces. The room's a box, so each pixel's only which of three planes its look meets first; as
/// faces, the floor and the walls cost the renderer every pixel round each of their triangles, several times over.
pub(super) fn room(cam: &Cam, eye: V3, pw: usize, ph: usize, ambient: f32) -> Frame {
    static SIGN: LazyLock<[u8; 5]> = LazyLock::new(|| crate::tv::glyph('$'));
    let (x0, x1, z0, z1, ceiling) = ROOM;
    // The camera's across, up and ahead, from where it puts a step along each axis from its eye.
    let axis = |a: V3| cam.to(add(eye, a));
    let (ax, ay, az) = (axis([1.0, 0.0, 0.0]), axis([0.0, 1.0, 0.0]), axis([0.0, 0.0, 1.0]));
    let (r, u, f) = ([ax[0], ay[0], az[0]], [ax[1], ay[1], az[1]], [ax[2], ay[2], az[2]]);
    let Palette { floors, back, front, left, right } = palette(ambient);
    // How far along the look a plane is, or never, for one it runs along or away from.
    let ahead = |t: f32| if t > 0.0 { t } else { f32::MAX };
    let step = 1.0 / cam.big_f;
    let mut c = Vec::with_capacity(pw * ph);
    for y in 0..ph {
        let row = add(f, mul(u, (ph as f32 / 2.0 - y as f32 - 0.5) * step));
        for x in 0..pw {
            let d = add(row, mul(r, (x as f32 + 0.5 - pw as f32 / 2.0) * step));
            let tx = ahead((if d[0] >= 0.0 { x1 } else { x0 } - eye[0]) / d[0]);
            let ty = ahead((if d[1] >= 0.0 { ceiling } else { 0.0 } - eye[1]) / d[1]);
            let tz = ahead((if d[2] >= 0.0 { z1 } else { z0 } - eye[2]) / d[2]);
            c.push(if ty <= tx && ty <= tz {
                if d[1] >= 0.0 { CEILING } else { floors[floor(eye[0] + d[0] * ty, eye[2] + d[2] * ty)] }
            } else if tz <= tx {
                let up = eye[1] + d[1] * tz;
                if d[2] >= 0.0 { back[wall_band(up)] } else { front[usize::from(dollar(&SIGN, eye[0] + d[0] * tz + z0, up))] }
            } else {
                let (wall, at) = if d[0] >= 0.0 { (&right, x1) } else { (&left, x0) };
                wall[usize::from(dollar(&SIGN, at + eye[2] + d[2] * tx, eye[1] + d[1] * tx))]
            });
        }
    }
    Frame::of(pw, ph, c, vec![f32::MAX; pw * ph], vec![0; pw * ph])
}

/// The room's colors, lit as the renderer lights a face with `ambient` of the light everywhere: the floor's (the carpet, its
/// rim, the checks dark and light), the back wall's bands, and the paper and its dollar signs on the front wall, the left and the
/// right.
struct Palette {
    floors: [Rgb; 4],
    back: [Rgb; 8],
    front: [Rgb; 2],
    left: [Rgb; 2],
    right: [Rgb; 2],
}

fn palette(ambient: f32) -> Palette {
    let lit = |n: V3| ambient + (1.0 - ambient) * dot(n, LIGHT).max(0.0);
    let paper = |n: V3| [shade(PAPER, lit(n)), shade(DOLLAR, lit(n))];
    Palette {
        floors: [CARPET, CARPET_RIM, CHECK_DARK, CHECK_LIGHT].map(|c| shade(c, lit([0.0, 1.0, 0.0]))),
        back: BANDS.map(|c| shade(c, lit([0.0, 0.0, -1.0]))),
        front: paper([0.0, 0.0, 1.0]),
        left: paper([1.0, 0.0, 0.0]),
        right: paper([-1.0, 0.0, 0.0]),
    }
}

/// What the graphics card's shader is written from (gpu.hlsl, above it): the room's colors, lit with `ambient` of the light
/// everywhere, and its walls; the textures' named colors; the letters of P&D and the dollar sign. From the ones here, so there's
/// one of each.
pub(super) fn gpu_header(ambient: f32) -> String {
    let c = |c: Rgb| format!("float3({}, {}, {})", c[0], c[1], c[2]);
    let list = |name: &str, cs: &[Rgb]| format!("static const float3 {name}[{}] = {{ {} }};\n", cs.len(), cs.iter().map(|x| c(*x)).collect::<Vec<_>>().join(", "));
    let p = palette(ambient);
    let (x0, x1, z0, z1, ceiling) = ROOM;
    let mut h = list("FLOORS", &p.floors) + &list("BACK", &p.back) + &list("FRONT", &p.front) + &list("LEFT", &p.left) + &list("RIGHT", &p.right) + &list("BANDS", &BANDS);
    h += &format!("static const float4 ROOM = float4({x0:?}, {x1:?}, {z0:?}, {z1:?});\nstatic const float ROOF = {ceiling:?};\nstatic const float MAX_Z = {:?};\n", MAX_AT[2]);
    let pd: Vec<String> = "P&D".chars().map(|ch| format!("{}u", super::gpu::packed(crate::tv::glyph(ch)))).collect();
    h += &format!("static const uint PD[3] = {{ {} }};\nstatic const uint DOLLAR = {}u;\n", pd.join(", "), super::gpu::packed(crate::tv::glyph('$')));
    for (name, col) in [("CEILING", CEILING), ("GOLD", GOLD), ("DESK_RED", DESK_RED), ("FROSTED", FROSTED), ("COIN_RIM", COIN_RIM), ("STEEL", STEEL)] {
        h += &format!("static const float3 {name} = {};\n", c(col));
    }
    h
}

/// The set's textures, each by the number the graphics card's shader knows it by (gpu.hlsl's `texel`).
pub(super) fn gpu_textures() -> Vec<(Tex, u32)> {
    vec![(wall as Tex, 1), (wall_letters, 2), (screen, 3), (desk_logo, 4), (frosted, 5), (coin_face, 6), (board_face, 7), (on_air, 8)]
}

/// Everything in the room that doesn't move: the room itself is `room`'s.
pub(super) static STAGE: LazyLock<Mesh> = LazyLock::new(|| {
    let mut m: Mesh = Vec::new();
    let (x0, x1, z0, z1, ceiling) = ROOM;
    // P&D, big, on the back wall either side; the pillars either side of the monitors.
    for (a, b) in [(-3.6, -1.75), (1.75, 3.6)] {
        m.push(quad([[a, 1.45, z1 - 0.01], [b, 1.45, z1 - 0.01], [b, 2.3, z1 - 0.01], [a, 2.3, z1 - 0.01]], [0.0, 1.8, z1 + 1.0], textured(wall_letters)));
    }
    for x in [-1.62, 1.48] {
        m.extend(block([x, 0.0, 1.15], [x + 0.14, ceiling, 1.3], color(PILLAR)));
    }
    // The monitors behind him, two rows of seven, and the wall of them he faces.
    monitors(&mut m, 7, -1.43, 0.37, 0.27, 0.04, 1.68, 1.25, 0, &[0, 0, 2, 1, 2, 0, 0]);
    monitors(&mut m, 7, -1.43, 0.37, 0.27, 0.04, 1.37, 1.25, 7, &[2, 0, 0, 0, 0, 0, 2]);
    let mut facing = Vec::new();
    monitors(&mut facing, 5, -2.3, 0.86, 0.56, 0.1, 1.3, -0.06, 20, &[0, 2, 1, 2, 0]);
    m.extend(place(&facing, [1.0; 3], [0.0, PI, 0.0], [0.0, 0.0, z0 + 0.08]));
    // The ON AIR ring, hung over him, its words round the front: just clear of his hair, from the front camera.
    let ring = [0.0, 0.0, 0.62];
    band(ring, 0.42, 2.33, 2.47, -PI, PI, 24, true, |i| {
        let k = i as i32 - 8;
        textured(on_air).with(if (0..8).contains(&k) { [k, 8] } else { [0, 0] })
    }, &mut m);
    band(ring, 0.4, 2.33, 2.47, -PI, PI, 12, false, |_| color(STEEL_DARK), &mut m);
    annulus(ring, 0.4, 0.42, 2.33, -PI, PI, 12, false, color(STEEL_DARK), &mut m);
    annulus(ring, 0.4, 0.42, 2.47, -PI, PI, 12, true, color(STEEL), &mut m);
    for a in [-2.0f32, 0.0, 2.0] {
        let p = round(ring, 0.41, a + 0.5, 2.47);
        m.extend(beam(p, [p[0], ceiling, p[2]], 0.02, 0.02, [0.0, 0.0, -1.0], color(STEEL_DARK)));
    }
    // The lighting grid, in lengths (a long one through the near plane would cost the renderer the whole picture), and its
    // lamps.
    let cross = [z0, -3.0, -1.6, -0.2, 1.2, z1];
    for i in -4..=4 {
        let x = i as f32 * 0.9;
        for w in cross.windows(2) {
            m.extend(block([x - 0.04, 3.45, w[0]], [x + 0.04, 3.53, w[1]], color(GRID)));
        }
    }
    for z in [-3.0f32, -1.6, -0.2, 1.2] {
        for k in 0..4 {
            let (a, b) = (x0 + (x1 - x0) * k as f32 / 4.0, x0 + (x1 - x0) * (k + 1) as f32 / 4.0);
            m.extend(block([a, 3.45, z - 0.04], [b, 3.53, z + 0.04], color(GRID)));
        }
        for i in -3..=4 {
            let x = i as f32 * 0.9 - 0.45;
            m.extend(cube([x - 0.1, 3.27, z - 0.1], [x + 0.1, 3.45, z + 0.1], one(Side::Bottom, color(LAMP).unlit(), color([40, 40, 48])), false));
        }
    }
    desk(&mut m);
    // The squeeze toys along the desk's top, each a little turned toward the cameras.
    for i in 0..13 {
        let a = -0.9 + i as f32 * (2.1 / 12.0);
        if (a - BUTTON.0).abs() < 0.1 || a > 1.0 {
            continue;
        }
        m.extend(place(&toy(i % 4), [1.0; 3], [0.0, -a + 0.7, 0.0], on_desk((a, 0.91), 0.0)));
    }
    m.extend(place(&gold_bull(), [1.0; 3], [0.0, 2.2, 0.0], on_desk((1.12, 0.82), 0.0)));
    m.extend(place(&sound_board(), [1.0; 3], [0.0, -BOARD.0, 0.0], on_desk(BOARD, 0.0)));
    m.extend(place(&block([-0.075, 0.0, -0.075], [0.075, 0.035, 0.075], color(STEEL_DARK)), [1.0; 3], [0.0, -BUTTON.0, 0.0], on_desk(BUTTON, 0.0)));
    // Two cameras on the floor, either side of the front, toward him.
    for (x, z, a) in [(-1.7f32, -2.9f32, 0.5f32), (1.9, -3.2, -0.45)] {
        m.extend(place(&studio_camera(), [1.0; 3], [0.0, a + PI, 0.0], [x, 0.0, z]));
    }
    // Round the room. The cart of monitors, its screens toward him; lights on stands in three corners, toward him.
    m.extend(place(&cart(), [1.0; 3], [0.0, turned_to(CART, MAX_AT), 0.0], CART));
    for at in [[-3.3f32, 0.0, -2.7f32], [3.5, 0.0, 0.9], [-3.4, 0.0, 1.1]] {
        m.extend(place(&light_stand(), [1.0; 3], [0.0, turned_to(at, MAX_AT), 0.0], at));
    }
    // The left wall: the giant coin, facing the room, over two stacks of gold bars.
    m.extend(place(&coin(), [1.0; 3], [0.0, -FRAC_PI_2, 0.0], [x0 + 0.08, 2.05, -0.5]));
    for z in [-1.75f32, 0.75] {
        for (row, n) in [(0, 3), (1, 2), (2, 1)] {
            for i in 0..n {
                let along = (i as f32 - (n - 1) as f32 / 2.0) * 0.18;
                m.extend(place(&gold_bar(), [1.0; 3], [0.0, FRAC_PI_2, 0.0], [x0 + 0.35, row as f32 * 0.09, z + along]));
            }
        }
    }
    // The right wall: the board, and a green arrow zigzagging up it toward the front.
    let bx = x1 - 0.01;
    m.push(quad([[bx, 1.0, 0.9], [bx, 1.0, -2.1], [bx, 3.0, -2.1], [bx, 3.0, 0.9]], [x1 + 1.0, 2.0, -0.6], textured(board_face)));
    let zig = [(0.6, 1.25), (-0.1, 1.95), (-0.55, 1.6), (-1.45, 2.6)];
    let green = color([40, 220, 80]);
    for w in zig.windows(2) {
        m.extend(beam([bx - 0.05, w[0].1, w[0].0], [bx - 0.05, w[1].1, w[1].0], 0.16, 0.06, [-1.0, 0.0, 0.0], green));
    }
    // Its head: a triangle on the last leg's end, pointing on along it.
    let ((za, ya), (zb, yb)) = (zig[2], zig[3]);
    let long = ((zb - za) * (zb - za) + (yb - ya) * (yb - ya)).sqrt();
    let (dz, dy) = ((zb - za) / long, (yb - ya) / long);
    let p = |along: f32, side: f32| [bx - 0.08, yb + dy * along + dz * side, zb + dz * along - dy * side];
    m.push(tri(p(0.34, 0.0), p(-0.04, 0.24), p(-0.04, -0.24), [x1, yb, zb], green));
    m
});

/// The big red button, lit or not.
pub(super) fn button(lit: bool) -> Mesh {
    let side = if lit { color(RED_LIT).unlit() } else { color(RED_BUTTON) };
    let top = if lit { color([255, 240, 230]).unlit() } else { color([255, 80, 70]) };
    let mut b = cube([-0.05, 0.035, -0.05], [0.05, 0.075, 0.05], one(Side::Top, top, side), false);
    if lit {
        b.extend(block([-0.07, 0.035, -0.07], [0.07, 0.045, 0.07], color([255, 200, 120]).unlit()));
    }
    place(&b, [1.0; 3], [0.0, -BUTTON.0, 0.0], on_desk(BUTTON, 0.0))
}

/// Where the big red button's top is: where his hand comes down to smack it.
pub(super) fn button_top() -> V3 {
    on_desk(BUTTON, 0.08)
}

/// Where the bear sits on the desk, whole: where the cleaver comes down.
pub(super) fn bear_at() -> V3 {
    on_desk(BEAR, 0.0)
}

/// The bear for the stir-fry, `chop` fifteenths of a second after the cleaver came down (less than none, before): whole on the
/// desk, then in pieces flying, turning, into the wok, each a little after the one before.
pub(super) fn bear(chop: i32) -> Mesh {
    let (grey, dark) = (color(BEAR_GREY), color(BEAR_DARK));
    // The pieces as they lie, in the bear's own space (its head toward +x): each, and where its middle is.
    let pieces: [(Mesh, V3); 6] = [
        (block([-0.09, -0.07, -0.08], [0.09, 0.07, 0.08], grey), [-0.12, 0.07, 0.0]),
        (block([-0.07, -0.065, -0.075], [0.07, 0.065, 0.075], grey), [0.04, 0.065, 0.0]),
        (block([-0.07, -0.07, -0.07], [0.07, 0.07, 0.07], grey), [0.17, 0.15, 0.0]),
        (block([-0.025, -0.025, -0.02], [0.025, 0.025, 0.02], dark), [0.15, 0.24, -0.05]),
        (block([-0.025, -0.025, -0.02], [0.025, 0.025, 0.02], dark), [0.15, 0.24, 0.05]),
        (block([-0.03, -0.025, -0.035], [0.03, 0.025, 0.035], dark), [0.25, 0.13, 0.0]),
    ];
    let turned = [0.0, -BEAR.0 + 1.9, 0.0];
    let wok = on_desk(WOK, 0.12);
    let mut out = Vec::new();
    for (i, (piece, mid)) in pieces.iter().enumerate() {
        let t = ((chop - i as i32) as f32 / 14.0).clamp(0.0, 1.0);
        if t >= 1.0 {
            continue;
        }
        let from = add(bear_at(), turn(*mid, turned));
        let to = [from[0] + (wok[0] - from[0]) * t, from[1] + (wok[1] - from[1]) * t + 0.6 * (t * PI).sin(), from[2] + (wok[2] - from[2]) * t];
        let spin = t * 6.0 * if i % 2 == 0 { 1.0 } else { -1.0 };
        out.extend(place(piece, [1.0; 3], [spin, turned[1] + spin * 0.5, spin * 0.7], to));
        if i == 2 && chop < 0 {
            // Its eyes and nose, while it's whole.
            let mut face = block([0.069, 0.0, -0.015], [0.077, 0.03, 0.015], color(INK).unlit());
            for z in [-0.04f32, 0.04] {
                face.extend(block([0.069, 0.035, z - 0.012], [0.075, 0.055, z + 0.012], color(INK).unlit()));
            }
            out.extend(place(&face, [1.0; 3], turned, to));
        }
    }
    out
}

/// The wok on the desk, and its flames once they're lit (`flames` is their frame, for their flicker; 0, not lit yet): low-poly
/// fire, cones of orange round cones of yellow, each as tall and as leaning as its frame deals it.
pub(super) fn wok(flames: u32) -> Mesh {
    let at = on_desk(WOK, 0.0);
    let mut m = Vec::new();
    let p = |r: f32, ang: f32, y: f32| [at[0] + r * ang.cos(), at[1] + y, at[2] + r * ang.sin()];
    // The bowl: eight sides, wider at the top, and dark inside.
    for i in 0..8 {
        let (a, b) = (i as f32 / 8.0 * TAU, (i + 1) as f32 / 8.0 * TAU);
        m.push(quad([p(0.08, a, 0.01), p(0.08, b, 0.01), p(0.17, b, 0.12), p(0.17, a, 0.12)], [at[0], at[1] + 0.05, at[2]], color(WOK_BLACK)));
        m.push(quad([p(0.08, a, 0.012), p(0.08, b, 0.012), p(0.17, b, 0.115), p(0.17, a, 0.115)], [at[0], at[1] + 1.0, at[2]], color([30, 30, 36])));
    }
    m.extend(beam(p(0.16, 0.0, 0.1), p(0.36, 0.0, 0.14), 0.04, 0.03, [0.0, 1.0, 0.0], color([90, 56, 30])));
    m.extend(block([at[0] - 0.09, at[1], at[2] - 0.09], [at[0] + 0.09, at[1] + 0.012, at[2] + 0.09], color(INK)));
    for i in (0..6u32).filter(|_| flames > 0) {
        let ang = i as f32 / 6.0 * TAU + 0.3;
        let base = p(0.12, ang, 0.1);
        let tall = 0.18 + (hash2(flames, i) % 40) as f32 / 120.0;
        let lean = ((hash2(flames ^ 99, i) % 20) as f32 - 10.0) / 110.0;
        for (k, col) in [(1.0f32, FLAME), (0.55, FLAME_CORE)] {
            let tip = [base[0] + lean * k, base[1] + tall * k, base[2] - 0.02 * k];
            let r = 0.05 * k;
            let ring: Vec<V3> = (0..4).map(|j| {
                let a = j as f32 / 4.0 * TAU + ang;
                [base[0] + r * a.cos(), base[1], base[2] + r * a.sin() - 0.02 * (1.0 - k)]
            }).collect();
            for j in 0..4 {
                m.push(tri(ring[j], ring[(j + 1) % 4], tip, base, color(col).unlit()));
            }
        }
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_set_is_built() {
        assert!(STAGE.len() > 300, "{} faces", STAGE.len());
        assert!(!bear(-1).is_empty() && bear(100).is_empty(), "whole, then all in the wok");
        assert!(wok(3).len() > wok(0).len(), "and its flames");
        assert!(button(true).len() > button(false).len());
    }
}
