//! The city far off on the other side of the park from Earth, past the rim: what tells you, from the park, that the Moon's lived
//! on. Kilometres away, so it's its skyline you see over the rim (the rim hides all but its tall things, which is the scale of
//! it). Brutalist and square (after a 2003 game's city of the future and its sequels' darker towers):
//!
//! - **Slab towers** of dark concrete, square in plan, on heavy podiums, stepped back once or twice as they rise, some with a block
//!   cantilevered out near the top or their crown cut on a slant; up their faces, strips of windows lit in a checker, warm.
//! - **The arcology**: a square core going up past a kilometre, square decks stacked on it each hung out further than the one
//!   under it then drawn in again, a band of lit windows round each deck's rim, a crown and a mast.
//! - **The space elevator**: a tether thick enough to see from here going up out of every picture, lit beacons up it every few
//!   hundred metres, a ring station on it, and its anchor, a massive block with four buttresses.
//! - **The low city** round their feet, square blocks, and an elevated line coming out of it toward the park.
//! - **Not all of it concrete**: among the slabs, round towers ringed with lit floors, glass needles tapering to a
//!   spire, towers twisting as they rise, twins with a skybridge, and stepped towers in the old deco manner, lit at each setback.
//! - **Big screens** on the broadest slabs, each a mosaic of lit cells as a screen that big is seen from kilometres off, cycling
//!   through the broader world's ads (shops.rs's `ad`: work boots and haulage to lipstick and perfume), colour bars between.
//!
//! What moves (`lights`): the searchlights sweeping, the towers' and the tether's red lights blinking, a train along the line, a
//! climber going up the tether. All of it's drawn only when a camera's looking that way (`seen`): the camera at his spot never is.

use std::f32::consts::{PI, TAU};
use std::sync::LazyLock;

use super::super::solid::{Mesh, Rgb, V3, add, all, color, cube};
use super::brands::Wall;
use super::park::{beam, face, polygon, quad};
use super::rig::{Xf, put};

/// Its colors: the towers' dark concrete and a warmer one, the arcology's, undersides, the ground it stands on; the windows'
/// warm light, a few cold, the decks' bands, the searchlights, the red lights, the tether's pale stripe.
const CONCRETE: Rgb = [58, 56, 60];
const WARM_CONCRETE: Rgb = [96, 88, 80];
const PALE: Rgb = [112, 110, 116];
const UNDER: Rgb = [36, 36, 42];
const GROUND: Rgb = [92, 92, 102];
const WINDOW: Rgb = [255, 236, 190];
const COLD: Rgb = [170, 214, 255];
const BAND: Rgb = [255, 196, 110];
const VIOLET: Rgb = [176, 150, 255];
const RED: Rgb = [255, 56, 46];
const STRIPE: Rgb = [210, 214, 226];

/// Where the arcology stands, and the tether.
const ARCOLOGY: V3 = [360.0, 0.0, -2900.0];
const TETHER: V3 = [-780.0, 0.0, -3450.0];
/// How high the tether goes: under the far plane's ten kilometres (gpu.rs), and out of most pictures' tops long before.
const TETHER_TOP: f32 = 8600.0;
/// Its half width: wide enough to be a line of pixels from the park, three and a half kilometres off.
const TETHER_HALF: f32 = 14.0;
/// The elevated line: from near the rim to the city, how high its deck is.
const LINE_FROM: V3 = [-160.0, 0.0, -820.0];
const LINE_TO: V3 = [-420.0, 0.0, -2500.0];
const LINE_UP: f32 = 46.0;

/// A whole number from `k`, 0 to 999, the same every time.
fn h(k: &[i64]) -> f32 {
    (super::super::hash(k) % 1000) as f32
}

/// A slab tower: where it stands (its middle at the ground), how wide (across x before it's turned) and deep, how high, which way
/// it's turned (a little either way off square with the park), its crown, and whether its windows are the cold light.
struct Tower {
    at: V3,
    wide: f32,
    deep: f32,
    high: f32,
    turn: f32,
    crown: Crown,
    cold: bool,
    form: Form,
}

/// How a tower's built: a concrete slab (`slab`), most of them; round, ringed with lit floors; a needle of glass, tapering in
/// stages to a spire; twisting as it rises, floor by floor; twins with a skybridge between; stepped back in tiers, the deco way.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Form {
    Slab,
    Round,
    Needle,
    Twist,
    Twin,
    Deco,
}

/// How a tower ends at the top: flat with a parapet; cut on a slant (its high side at the back); or a block hung out over one
/// side.
#[derive(Clone, Copy)]
enum Crown {
    Flat,
    Cut,
    Hung,
}

/// The towers, dealt by hash in a band across behind the arcology, kept off it, the tether and each other; taller toward the
/// middle, as a city is.
static TOWERS: LazyLock<Vec<Tower>> = LazyLock::new(|| {
    let mut out: Vec<Tower> = Vec::new();
    let mut k = 0i64;
    while out.len() < 40 && k < 600 {
        k += 1;
        let x = -2000.0 + 4000.0 * h(&[k, 1, 911]) / 1000.0;
        let z = -2150.0 - 1700.0 * h(&[k, 2, 911]) / 1000.0;
        let away = |c: V3, r: f32| (x - c[0]).hypot(z - c[2]) > r;
        if !away(ARCOLOGY, 360.0) || !away(TETHER, 330.0) || out.iter().any(|o| (x - o.at[0]).hypot(z - o.at[2]) < 160.0) {
            continue;
        }
        let middle = 1.0 - (x / 2000.0).abs().min(1.0) * 0.6;
        let high = (160.0 + 420.0 * h(&[k, 3, 911]) / 1000.0) * (0.5 + 0.5 * middle);
        let crown = [Crown::Flat, Crown::Cut, Crown::Hung][(h(&[k, 8, 911]) as usize) % 3];
        let form = match h(&[k, 9, 911]) as usize % 20 {
            0..=7 => Form::Slab,
            8..=10 => Form::Round,
            11..=12 => Form::Needle,
            13..=15 => Form::Twist,
            16..=17 => Form::Twin,
            _ => Form::Deco,
        };
        out.push(Tower { at: [x, 0.0, z], wide: 54.0 + 50.0 * h(&[k, 4, 911]) / 1000.0, deep: 40.0 + 30.0 * h(&[k, 5, 911]) / 1000.0, high, turn: (h(&[k, 6, 911]) / 1000.0 - 0.5) * 0.3, crown, cold: h(&[k, 7, 911]) < 150.0, form });
    }
    out
});

/// The low city round their feet: square blocks, where each is, how big across, how high.
static LOW: LazyLock<Vec<(V3, f32, f32)>> = LazyLock::new(|| {
    (0..90i64)
        .map(|k| ([-2200.0 + 4400.0 * h(&[k, 1, 912]) / 1000.0, 0.0, -2000.0 - 2000.0 * h(&[k, 2, 912]) / 1000.0], 40.0 + 70.0 * h(&[k, 3, 912]) / 1000.0, 24.0 + 60.0 * h(&[k, 4, 912]) / 1000.0))
        .collect()
});

/// The city as it stands (what moves is `lights`'s).
static CITY: LazyLock<Mesh> = LazyLock::new(|| {
    let mut m = Vec::new();
    // The ground out from the rim's far side to past the city, so that a camera up high sees no gap: under the rim's foot.
    m.push(quad([[-2600.0, -0.02, -500.0], [2600.0, -0.02, -500.0], [2600.0, -0.02, -4300.0], [-2600.0, -0.02, -4300.0]], [0.0, 1.0, 0.0], GROUND));
    arcology(&mut m);
    for (i, tw) in TOWERS.iter().enumerate() {
        let mut t = Vec::new();
        tower(tw, i as i64, &mut t);
        put(&t, &Xf::at(tw.at).then(Xf::ry(tw.turn)), &mut m);
    }
    for (k, &(at, wide, high)) in LOW.iter().enumerate() {
        m.extend(cube(add(at, [-wide / 2.0, 0.0, -wide / 2.0]), add(at, [wide / 2.0, high, wide / 2.0]), all(color(if k % 3 == 0 { WARM_CONCRETE } else { UNDER })), false));
        // A row of lit windows along its front, toward the park.
        let y = high * 0.6;
        m.push(face([add(at, [-wide * 0.4, y, wide / 2.0 + 0.5]), add(at, [wide * 0.4, y, wide / 2.0 + 0.5]), add(at, [wide * 0.4, y + 3.0, wide / 2.0 + 0.5]), add(at, [-wide * 0.4, y + 3.0, wide / 2.0 + 0.5])], [0.0, 0.0, 1.0], color(WINDOW).unlit()));
    }
    tether(&mut m);
    elevated(&mut m);
    // The screens' frames, dark (what's on them is `lights`'s).
    for sc in SCREENS.iter() {
        let mut b = Vec::new();
        block([-sc.w / 2.0 - 3.0, sc.y0 - 3.0, sc.front + 0.2], [sc.w / 2.0 + 3.0, sc.y0 + sc.h + 3.0, sc.front + 1.2], [22, 22, 26], &mut b);
        put(&b, &sc.xf, &mut m);
    }
    m
});

/// A big screen on a tower's front: the tower's own space, how wide and tall, how high its foot, where its tower's front is (its
/// own z); the cells across it; when it changes, by its own clock.
struct Screen {
    xf: Xf,
    w: f32,
    h: f32,
    y0: f32,
    front: f32,
    cols: usize,
    offset: f32,
}

/// The screens: on the broadest slabs, below where they step back, one tall and one wide in turn; and one wide across the
/// arcology's second tier.
static SCREENS: LazyLock<Vec<Screen>> = LazyLock::new(|| {
    let mut out = Vec::new();
    for (i, tw) in TOWERS.iter().enumerate().filter(|(_, t)| t.form == Form::Slab && t.wide >= 70.0) {
        let step = if tw.high > 300.0 { tw.high * 0.66 } else { tw.high };
        let w = (tw.wide * 0.72).min(80.0);
        let y0 = tw.high * 0.1 + 24.0;
        let tall = if out.len() % 2 == 0 { 1.3 } else { 0.62 };
        let h = [w * tall, w * 0.62].into_iter().find(|h| y0 + h < step - 15.0);
        let Some(h) = h else { continue };
        out.push(Screen { xf: Xf::at(tw.at).then(Xf::ry(tw.turn)), w, h, y0, front: tw.deep / 2.0, cols: 28, offset: h_unit(i as i64) });
        if out.len() >= 9 {
            break;
        }
    }
    out.push(Screen { xf: Xf::at(ARCOLOGY), w: 170.0, h: 42.0, y0: 44.0, front: 200.0, cols: 44, offset: 0.37 });
    out
});

fn h_unit(k: i64) -> f32 {
    h(&[k, 915]) / 1000.0
}

/// A screen's picture: its cells, a run of one color at a time (row, first column, the column after the last, color).
type Mosaic = Vec<(usize, usize, usize, Rgb)>;

/// The world's ads as screen `i` shows them, each a mosaic of its cells: (row up from its foot, first column, the column after the
/// last, color), each row's cells of one color run together. Made once, for every screen and ad.
static MOSAICS: LazyLock<Vec<Vec<Mosaic>>> = LazyLock::new(|| {
    SCREENS.iter().map(|sc| (0..super::shops::ADS).map(|which| mosaic(which, sc.cols, sc.h / sc.w)).collect()).collect()
});

/// Ad `which` on a grid `cols` across and as many down as `tall` (its height over its width) makes square cells: each cell the
/// color of the topmost of the ad's faces over its middle.
fn mosaic(which: usize, cols: usize, tall: f32) -> Mosaic {
    let flat = Wall { at: [0.0; 3], across: [1.0, 0.0, 0.0], up: [0.0, 1.0, 0.0], n: [0.0, 0.0, 1.0] };
    let mut faces = Vec::new();
    super::shops::ad(&flat, [0.0, 0.0], 1.0, tall, which, &mut faces);
    let rows = ((cols as f32 * tall).round() as usize).max(1);
    let inside = |pts: &[V3; 4], x: f32, y: f32| {
        let mut sign = 0.0f32;
        for k in 0..4 {
            let (a, b) = (pts[k], pts[(k + 1) % 4]);
            let (ex, ey) = (b[0] - a[0], b[1] - a[1]);
            if ex.abs() + ey.abs() < 1e-7 {
                continue;
            }
            let c = ex * (y - a[1]) - ey * (x - a[0]);
            if c.abs() < 1e-9 {
                continue;
            }
            if sign == 0.0 {
                sign = c.signum();
            } else if c.signum() != sign {
                return false;
            }
        }
        true
    };
    let mut out = Vec::new();
    for r in 0..rows {
        let y = (r as f32 + 0.5) / rows as f32 * tall;
        let mut run: Option<(usize, Rgb)> = None;
        for c in 0..=cols {
            let col = (c < cols).then(|| {
                let x = (c as f32 + 0.5) / cols as f32;
                faces.iter().filter(|f| inside(&f.pts, x, y)).max_by(|a, b| a.pts[0][2].total_cmp(&b.pts[0][2])).map_or([10, 10, 14], |f| f.mat.color)
            });
            match (run, col) {
                (Some((_, rc)), Some(cc)) if rc == cc => {}
                (Some((c0, rc)), _) => {
                    out.push((r, c0, c, rc));
                    run = col.map(|cc| (c, cc));
                }
                (None, _) => run = col.map(|cc| (c, cc)),
            }
        }
    }
    out
}

/// What screen `i` shows at `t`: its ad, each for nine seconds and on to another, colour bars for the first moment of each.
fn screen(i: usize, t: f32, out: &mut Mesh) {
    let sc = &SCREENS[i];
    let phase = t / 9.0 + sc.offset * 9.0;
    let which = ((phase.floor() as i64 * 5 + i as i64 * 3).rem_euclid(super::shops::ADS as i64)) as usize;
    let rows = ((sc.cols as f32 * sc.h / sc.w).round() as usize).max(1);
    let (cw, ch) = (sc.w / sc.cols as f32, sc.h / rows as f32);
    let z = sc.front + 1.8;
    let n = sc.xf.dir([0.0, 0.0, 1.0]);
    let cell = |r: usize, c0: usize, c1: usize, c: Rgb, out: &mut Mesh| {
        let (x0, x1, y0, y1) = (-sc.w / 2.0 + c0 as f32 * cw, -sc.w / 2.0 + c1 as f32 * cw, sc.y0 + r as f32 * ch, sc.y0 + (r + 1) as f32 * ch);
        out.push(face([sc.xf.pt([x0, y0, z]), sc.xf.pt([x1, y0, z]), sc.xf.pt([x1, y1, z]), sc.xf.pt([x0, y1, z])], n, color(c).unlit()));
    };
    if phase.fract() * 9.0 < 0.4 {
        const BARS: [Rgb; 7] = [[192, 192, 192], [192, 192, 0], [0, 192, 192], [0, 192, 0], [192, 0, 192], [192, 0, 0], [0, 0, 192]];
        for (k, c) in BARS.iter().enumerate() {
            let (c0, c1) = (k * sc.cols / 7, (k + 1) * sc.cols / 7);
            for r in 0..rows {
                cell(r, c0, c1, *c, out);
            }
        }
        return;
    }
    for &(r, c0, c1, c) in &MOSAICS[i][which] {
        cell(r, c0, c1, c, out);
    }
}

/// A box from `lo` to `hi` of `c`.
fn block(lo: V3, hi: V3, c: Rgb, out: &mut Mesh) {
    out.extend(cube(lo, hi, all(color(c)), false));
}

/// Strips of windows up a face: the face at `z` (its outward side `n`, 1 or -1, the pair given together) from `x0` to `x1` across and `y0` to `y1` up;
/// `cols` strips across it, each a column of panes, lit in a checker dealt by `seed` (most lit, some dark), of `light`.
fn strips((z, n): (f32, f32), (x0, x1): (f32, f32), (y0, y1): (f32, f32), cols: usize, light: Rgb, seed: i64, out: &mut Mesh) {
    let pane = 9.0f32;
    let rows = ((y1 - y0) / pane).floor().max(1.0) as usize;
    let col_w = (x1 - x0) / cols as f32;
    for c in 0..cols {
        let (a, b) = (x0 + col_w * (c as f32 + 0.3), x0 + col_w * (c as f32 + 0.7));
        for r in 0..rows {
            // A checker, with a hash to break it up: a pane on where its row and column's parity agree, and one in five the
            // other way.
            let on = (r + c) % 2 == 0;
            let flip = h(&[seed, c as i64, r as i64, 913]) < 200.0;
            if on == flip {
                continue;
            }
            let y = y0 + r as f32 * pane;
            let zz = z + n * 0.6;
            out.push(face([[a, y + 1.0, zz], [b, y + 1.0, zz], [b, y + pane - 1.0, zz], [a, y + pane - 1.0, zz]], [0.0, 0.0, n], color(light).unlit()));
        }
    }
}

/// A tower, its middle at the origin, as its form has it.
fn tower(tw: &Tower, seed: i64, out: &mut Mesh) {
    match tw.form {
        Form::Slab => slab(tw, seed, out),
        Form::Round => round(tw, seed, out),
        Form::Needle => needle(tw, seed, out),
        Form::Twist => twist(tw, seed, out),
        Form::Twin => twin(tw, seed, out),
        Form::Deco => deco(tw, seed, out),
    }
}

/// A flat polygon round at `y`, `n` corners `r` out, facing up (a round tower's roof).
fn lid(y: f32, r: f32, n: usize, c: Rgb, out: &mut Mesh) {
    let pts: Vec<V3> = (0..n).map(|i| { let a = -(i as f32) / n as f32 * TAU; [a.cos() * r, y, a.sin() * r] }).collect();
    polygon(&pts, [0.0, 1.0, 0.0], c, false, out);
}

/// Bands of light round the front half of a drum `r` round (the half toward the park, +z), `tall` each, from `y0` to `y1` every
/// `every`, some floors dark, dealt by `seed`.
#[allow(clippy::too_many_arguments)]
fn rings(r: f32, y0: f32, y1: f32, every: f32, tall: f32, n: usize, light: Rgb, seed: i64, out: &mut Mesh) {
    let mut y = y0;
    let mut f = 0i64;
    while y + tall < y1 {
        if h(&[seed, f, 914]) > 250.0 {
            for i in 0..n / 2 {
                let (a0, a1) = (i as f32 / n as f32 * TAU, (i + 1) as f32 / n as f32 * TAU);
                let p = |a: f32, y: f32| [a.cos() * (r + 0.6), y, a.sin() * (r + 0.6)];
                let mid = (a0 + a1) / 2.0;
                out.push(face([p(a0, y), p(a1, y), p(a1, y + tall), p(a0, y + tall)], [mid.cos(), 0.0, mid.sin()], color(light).unlit()));
            }
        }
        y += every;
        f += 1;
    }
}

/// A round tower: a podium, a drum, rings of lit floors round its front, a narrower drum on its roof and a spire.
fn round(tw: &Tower, seed: i64, out: &mut Mesh) {
    let (r, high) = (tw.wide * 0.5, tw.high);
    let light = if tw.cold { COLD } else { WINDOW };
    let skin = if seed % 3 == 0 { PALE } else { CONCRETE };
    block([-r - 10.0, 0.0, -r - 10.0], [r + 10.0, high * 0.08, r + 10.0], UNDER, out);
    super::dress::ring([0.0; 3], r, high * 0.08, r, high, 16, skin, out);
    rings(r, high * 0.08 + 10.0, high - 6.0, 11.0, 4.5, 16, light, seed, out);
    lid(high, r, 16, UNDER, out);
    super::dress::ring([0.0; 3], r * 0.55, high, r * 0.55, high + 22.0, 12, skin, out);
    lid(high + 22.0, r * 0.55, 12, UNDER, out);
    beam([0.0, high + 22.0, 0.0], [0.0, high + 90.0, 0.0], 2.0, PALE, out);
}

/// A needle: octagonal, in four stages each narrower than the last, cold light in rings up it, a long spire.
fn needle(tw: &Tower, seed: i64, out: &mut Mesh) {
    let high = tw.high * 1.15;
    let mut r = tw.wide * 0.42;
    let mut y = 0.0;
    for (k, share) in [0.4f32, 0.3, 0.2, 0.1].into_iter().enumerate() {
        let top = y + high * share;
        let r1 = r * 0.82;
        super::dress::ring([0.0; 3], r, y, r1, top, 8, if k % 2 == 0 { [70, 84, 100] } else { [86, 100, 118] }, out);
        rings(r1, y + 6.0, top - 4.0, 18.0, 3.0, 8, COLD, seed * 5 + k as i64, out);
        lid(top, r1, 8, UNDER, out);
        y = top;
        r = r1 * 0.88;
    }
    beam([0.0, y, 0.0], [0.0, y + high * 0.22, 0.0], 2.5, PALE, out);
}

/// A tower that twists as it rises: floor plates stacked, each turned a little further than the one under it, a lit band along each
/// one's front and a dark gap under each.
fn twist(tw: &Tower, seed: i64, out: &mut Mesh) {
    let (hw, hd, high) = (tw.wide * 0.42, tw.deep * 0.42, tw.high);
    let light = if tw.cold { COLD } else { WINDOW };
    block([-hw - 10.0, 0.0, -hd - 10.0], [hw + 10.0, 14.0, hd + 10.0], UNDER, out);
    let n = ((high - 14.0) / 22.0).round().max(4.0) as usize;
    let each = (high - 14.0) / n as f32;
    let way = if seed % 2 == 0 { 1.0 } else { -1.0 };
    for k in 0..n {
        let y = 14.0 + k as f32 * each;
        let mut plate = Vec::new();
        block([-hw, y + 2.0, -hd], [hw, y + each, hd], if k % 2 == 0 { PALE } else { WARM_CONCRETE }, &mut plate);
        block([-hw * 0.85, y, -hd * 0.85], [hw * 0.85, y + 2.0, hd * 0.85], UNDER, &mut plate);
        if h(&[seed, k as i64, 916]) > 200.0 {
            plate.push(face([[-hw + 3.0, y + 6.0, hd + 0.6], [hw - 3.0, y + 6.0, hd + 0.6], [hw - 3.0, y + each - 5.0, hd + 0.6], [-hw + 3.0, y + each - 5.0, hd + 0.6]], [0.0, 0.0, 1.0], color(light).unlit()));
        }
        put(&plate, &Xf::ry(way * k as f32 * 0.075), out);
    }
}

/// Twins: two slabs side by side, one taller, window strips up their fronts, a skybridge between them lit along its front.
fn twin(tw: &Tower, seed: i64, out: &mut Mesh) {
    let (hw, hd, high) = (tw.wide * 0.21, tw.deep * 0.45, tw.high);
    let light = if tw.cold { COLD } else { WINDOW };
    block([-tw.wide * 0.55, 0.0, -hd - 10.0], [tw.wide * 0.55, high * 0.06, hd + 10.0], UNDER, out);
    for (k, (dx, tall)) in [(-tw.wide * 0.3, high), (tw.wide * 0.3, high * 0.84)].into_iter().enumerate() {
        let mut one = Vec::new();
        block([-hw, high * 0.06, -hd], [hw, tall, hd], CONCRETE, &mut one);
        strips((hd, 1.0), (-hw, hw), (high * 0.06 + 8.0, tall - 6.0), 2, light, seed * 3 + k as i64, &mut one);
        block([-hw * 0.5, tall, -hd * 0.5], [hw * 0.5, tall + 14.0, hd * 0.5], UNDER, &mut one);
        put(&one, &Xf::at([dx, 0.0, 0.0]), out);
    }
    let y = high * 0.55;
    block([-tw.wide * 0.1, y, -hd * 0.45], [tw.wide * 0.1, y + 14.0, hd * 0.45], PALE, out);
    out.push(face([[-tw.wide * 0.1, y + 4.0, hd * 0.45 + 0.6], [tw.wide * 0.1, y + 4.0, hd * 0.45 + 0.6], [tw.wide * 0.1, y + 10.0, hd * 0.45 + 0.6], [-tw.wide * 0.1, y + 10.0, hd * 0.45 + 0.6]], [0.0, 0.0, 1.0], color(BAND).unlit()));
}

/// Stepped back in four tiers the deco way, each narrower, window strips up each tier's front, a band lit along each setback, a
/// stepped crown and a spire.
fn deco(tw: &Tower, seed: i64, out: &mut Mesh) {
    let (hw, hd, high) = (tw.wide * 0.5, tw.deep * 0.5, tw.high);
    let light = if tw.cold { COLD } else { WINDOW };
    let skin = if seed % 2 == 0 { WARM_CONCRETE } else { PALE };
    let mut y = 0.0;
    for (k, (wide, upto)) in [(1.0f32, 0.45f32), (0.8, 0.7), (0.6, 0.88), (0.38, 1.0)].into_iter().enumerate() {
        let (w, d, top) = (hw * wide, hd * wide, high * upto);
        block([-w, y, -d], [w, top, d], skin, out);
        strips((d, 1.0), (-w, w), (y + 6.0, top - 6.0), ((w / 12.0) as usize).max(2), light, seed * 7 + k as i64, out);
        out.push(face([[-w, top - 3.0, d + 0.8], [w, top - 3.0, d + 0.8], [w, top - 0.5, d + 0.8], [-w, top - 0.5, d + 0.8]], [0.0, 0.0, 1.0], color(BAND).unlit()));
        y = top;
    }
    block([-hw * 0.24, high, -hd * 0.24], [hw * 0.24, high + 16.0, hd * 0.24], skin, out);
    block([-hw * 0.12, high + 16.0, -hd * 0.12], [hw * 0.12, high + 30.0, hd * 0.12], skin, out);
    beam([0.0, high + 30.0, 0.0], [0.0, high + 100.0, 0.0], 2.0, PALE, out);
}

/// A slab tower, its middle at the origin: a podium wider than it a tenth of its height, the shaft, stepped back at two thirds
/// of the way up on the taller ones, its crown; window strips up its front and back.
fn slab(tw: &Tower, seed: i64, out: &mut Mesh) {
    let (hw, hd, high) = (tw.wide / 2.0, tw.deep / 2.0, tw.high);
    let light = if tw.cold { COLD } else { WINDOW };
    let skin = if seed % 4 == 1 { WARM_CONCRETE } else { CONCRETE };
    block([-hw - 14.0, 0.0, -hd - 14.0], [hw + 14.0, high * 0.1, hd + 14.0], UNDER, out);
    let step = if high > 300.0 { high * 0.66 } else { high };
    block([-hw, high * 0.1, -hd], [hw, step, hd], skin, out);
    let cols = ((tw.wide / 18.0) as usize).max(2);
    for (z, n) in [(hd, 1.0f32), (-hd, -1.0)] {
        strips((z, n), (-hw, hw), (high * 0.1 + 8.0, step - 6.0), cols, light, seed * 2 + (n > 0.0) as i64, out);
    }
    // Stepped back: the rest of it narrower, its own strips.
    let (sw, sd) = if step < high { (hw * 0.72, hd * 0.8) } else { (hw, hd) };
    if step < high {
        block([-sw, step, -sd], [sw, high, sd], skin, out);
        for (z, n) in [(sd, 1.0f32), (-sd, -1.0)] {
            strips((z, n), (-sw, sw), (step + 6.0, high - 6.0), (cols - 1).max(2), light, seed * 2 + 7 + (n > 0.0) as i64, out);
        }
    }
    match tw.crown {
        Crown::Flat => {
            // A parapet and a plant room on the roof.
            block([-sw, high, -sd], [sw, high + 4.0, sd], UNDER, out);
            block([-sw * 0.4, high + 4.0, -sd * 0.4], [sw * 0.4, high + 18.0, sd * 0.4], skin, out);
        }
        Crown::Cut => {
            // Up from the front's top to the back's, the cut face toward the park.
            let rise = sw * 0.9;
            let (f0, f1, b0, b1) = ([-sw, high, sd], [sw, high, sd], [-sw, high, -sd], [sw, high, -sd]);
            let (b0u, b1u) = (add(b0, [0.0, rise, 0.0]), add(b1, [0.0, rise, 0.0]));
            out.push(quad([f0, f1, b1u, b0u], [0.0, 2.0 * sd, rise], skin));
            out.push(quad([b1, b0, b0u, b1u], [0.0, 0.0, -1.0], skin));
            out.push(quad([f0, b0u, b0, f0], [-1.0, 0.0, 0.0], skin));
            out.push(quad([f1, b1, b1u, f1], [1.0, 0.0, 0.0], skin));
        }
        Crown::Hung => {
            // A block hung out over the front near the top, deeper than the shaft, its underside dark and a band lit along it.
            let y0 = high - 46.0;
            block([-sw - 6.0, y0, -sd], [sw + 6.0, high + 8.0, sd + 22.0], skin, out);
            out.push(face([[-sw - 6.0, y0 + 10.0, sd + 22.6], [sw + 6.0, y0 + 10.0, sd + 22.6], [sw + 6.0, y0 + 16.0, sd + 22.6], [-sw - 6.0, y0 + 16.0, sd + 22.6]], [0.0, 0.0, 1.0], color(light).unlit()));
        }
    }
}

/// The arcology: a stepped square base, a square core going up past a kilometre, six square decks on it each hung out further
/// than the one under it to the middle of the stack and drawn in again above, a band of lit windows round each deck's rim, a crown
/// and a mast.
fn arcology(m: &mut Mesh) {
    let c = ARCOLOGY;
    let at = |dx: f32, y: f32, dz: f32| [c[0] + dx, y, c[2] + dz];
    for (half, y0, y1) in [(240.0f32, 0.0f32, 40.0f32), (200.0, 40.0, 90.0), (150.0, 90.0, 150.0)] {
        block(at(-half, y0, -half), at(half, y1, half), UNDER, m);
    }
    block(at(-70.0, 150.0, -70.0), at(70.0, 1060.0, 70.0), PALE, m);
    // Window strips up the core, all four sides.
    for (z, n) in [(70.0f32, 1.0f32), (-70.0, -1.0)] {
        let mut strip = Vec::new();
        strips((z, n), (-60.0, 60.0), (170.0, 1040.0), 5, WINDOW, 77 + n as i64, &mut strip);
        put(&strip, &Xf::at(c), m);
        let mut side = Vec::new();
        strips((z, n), (-60.0, 60.0), (170.0, 1040.0), 5, WINDOW, 79 + n as i64, &mut side);
        put(&side, &Xf::at(c).then(Xf::ry(PI / 2.0)), m);
    }
    let decks = [(300.0f32, 170.0f32), (420.0, 215.0), (540.0, 245.0), (660.0, 230.0), (780.0, 190.0), (890.0, 140.0)];
    for (y, half) in decks {
        block(at(-half, y, -half), at(half, y + 34.0, half), WARM_CONCRETE, m);
        // Its underside stepped in to the core, and the band round its rim.
        block(at(-half * 0.7, y - 14.0, -half * 0.7), at(half * 0.7, y, half * 0.7), UNDER, m);
        for (z, n) in [(half, 1.0f32), (-half, -1.0)] {
            for turn in [0.0f32, PI / 2.0] {
                let band = vec![face([[-half + 6.0, y + 12.0, z + n * 0.8], [half - 6.0, y + 12.0, z + n * 0.8], [half - 6.0, y + 22.0, z + n * 0.8], [-half + 6.0, y + 22.0, z + n * 0.8]], [0.0, 0.0, n], color(BAND).unlit())];
                put(&band, &Xf::at(c).then(Xf::ry(turn)), m);
            }
        }
    }
    block(at(-90.0, 1060.0, -90.0), at(90.0, 1110.0, 90.0), WARM_CONCRETE, m);
    block(at(-40.0, 1110.0, -40.0), at(40.0, 1170.0, 40.0), PALE, m);
    beam(at(0.0, 1170.0, 0.0), at(0.0, 1380.0, 0.0), 5.0, PALE, m);
}

/// The space elevator: its anchor (a massive block, four buttresses out from it to the ground), the tether going up out of sight
/// from its top, a pale stripe up its face toward the park so that it shows against the sky, and a ring station two kilometres up.
fn tether(m: &mut Mesh) {
    let c = TETHER;
    let at = |dx: f32, y: f32, dz: f32| [c[0] + dx, y, c[2] + dz];
    block(at(-170.0, 0.0, -170.0), at(170.0, 140.0, 170.0), CONCRETE, m);
    block(at(-110.0, 140.0, -110.0), at(110.0, 260.0, 110.0), WARM_CONCRETE, m);
    block(at(-50.0, 260.0, -50.0), at(50.0, 360.0, 50.0), PALE, m);
    for (dx, dz) in [(1.0f32, 0.0f32), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
        // A buttress: a wedge from the anchor's top edge down to the ground well out from it.
        let (out_x, out_z) = (dx * 330.0, dz * 330.0);
        let (side_x, side_z) = (dz * 26.0, dx * 26.0);
        let top = at(dx * 160.0, 130.0, dz * 160.0);
        let foot = at(out_x, 0.0, out_z);
        let pts = |s: f32| [add(top, [side_x * s, 0.0, side_z * s]), add(foot, [side_x * s, 0.0, side_z * s])];
        let (l, r) = (pts(-1.0), pts(1.0));
        m.push(quad([l[0], r[0], r[1], l[1]], [dx, 0.6, dz], CONCRETE));
        m.push(quad([l[1], l[0], at(dx * 160.0 - side_x, 0.0, dz * 160.0 - side_z), l[1]], [-dz, 0.0, -dx], UNDER));
        m.push(quad([r[0], r[1], at(dx * 160.0 + side_x, 0.0, dz * 160.0 + side_z), r[0]], [dz, 0.0, dx], UNDER));
    }
    block(at(-TETHER_HALF, 360.0, -TETHER_HALF), at(TETHER_HALF, TETHER_TOP, TETHER_HALF), PALE, m);
    m.push(face([at(-TETHER_HALF * 0.5, 360.0, TETHER_HALF + 0.5), at(TETHER_HALF * 0.5, 360.0, TETHER_HALF + 0.5), at(TETHER_HALF * 0.5, TETHER_TOP, TETHER_HALF + 0.5), at(-TETHER_HALF * 0.5, TETHER_TOP, TETHER_HALF + 0.5)], [0.0, 0.0, 1.0], color(STRIPE).unlit()));
    // The ring station: a square frame round it, and its lit band.
    let (y, r, t) = (2000.0f32, 120.0f32, 22.0f32);
    for (lo, hi) in [([-r, -r], [r, -r + t]), ([-r, r - t], [r, r]), ([-r, -r], [-r + t, r]), ([r - t, -r], [r, r])] {
        block(at(lo[0], y, lo[1]), at(hi[0], y + 30.0, hi[1]), WARM_CONCRETE, m);
    }
    m.push(face([at(-r + 4.0, y + 10.0, r + 0.6), at(r - 4.0, y + 10.0, r + 0.6), at(r - 4.0, y + 18.0, r + 0.6), at(-r + 4.0, y + 18.0, r + 0.6)], [0.0, 0.0, 1.0], color(BAND).unlit()));
    for k in 0..4 {
        let a = k as f32 * PI / 2.0 + PI / 4.0;
        beam(at(a.cos() * r * 0.9, y + 15.0, a.sin() * r * 0.9), at(0.0, y + 15.0, 0.0), 4.0, UNDER, m);
    }
}

/// The elevated line: a deck on legs from near the rim to the city.
fn elevated(m: &mut Mesh) {
    let (a, b) = (add(LINE_FROM, [0.0, LINE_UP, 0.0]), add(LINE_TO, [0.0, LINE_UP, 0.0]));
    beam(a, b, 5.0, CONCRETE, m);
    let n = 14;
    for k in 0..=n {
        let u = k as f32 / n as f32;
        let p = [LINE_FROM[0] + (LINE_TO[0] - LINE_FROM[0]) * u, 0.0, LINE_FROM[2] + (LINE_TO[2] - LINE_FROM[2]) * u];
        beam(p, add(p, [0.0, LINE_UP - 5.0, 0.0]), 3.0, UNDER, m);
    }
}

/// The parts of it a camera might see, as balls (middle, radius), for `seen`.
const PARTS: [(V3, f32); 5] = [([360.0, 600.0, -2900.0], 700.0), ([-780.0, 1500.0, -3450.0], 1600.0), ([-1100.0, 250.0, -2900.0], 1000.0), ([1100.0, 250.0, -2900.0], 1000.0), ([-290.0, 40.0, -1660.0], 900.0)];

/// The city onto `out`, if `seen` says the camera can see any of it, with what moves in it at `t`.
pub(super) fn city(t: f32, seen: &dyn Fn(V3, f32) -> bool, out: &mut Mesh) {
    if !PARTS.iter().any(|(p, r)| seen(*p, *r)) {
        return;
    }
    out.extend(CITY.iter().copied());
    lights(t, out);
    for i in 0..SCREENS.len() {
        screen(i, t, out);
    }
}

/// What moves: the searchlights sweeping slowly round from the city's ground into the sky, each in its own time; the red lights on
/// the arcology's mast and the tallest towers, blinking; the tether's beacons, white, one after another up it; a train out along
/// the line and back; a climber's light going up the tether.
fn lights(t: f32, out: &mut Mesh) {
    for (k, foot) in [[-250.0f32, 0.0, -2600.0], [900.0, 0.0, -3100.0], [-1300.0, 0.0, -2800.0]].iter().enumerate() {
        let a = t * (0.11 + 0.03 * k as f32) + k as f32 * 1.7;
        let lean = 0.32 + 0.12 * (t * 0.07 + k as f32).sin();
        let d = [a.cos() * lean, 1.0, a.sin() * lean];
        let far = 2600.0;
        let top = add(*foot, [d[0] * far, d[1] * far, d[2] * far]);
        // Two crossed faces, so that it reads from any side.
        for side in [[1.0f32, 0.0, 0.0], [0.0, 0.0, 1.0]] {
            let (w0, w1) = ([side[0] * 4.0, 0.0, side[2] * 4.0], [side[0] * 22.0, 0.0, side[2] * 22.0]);
            let n = [-side[2], 0.0, side[0]];
            out.push(face([add(*foot, [-w0[0], 0.0, -w0[2]]), add(*foot, w0), add(top, w1), add(top, [-w1[0], 0.0, -w1[2]])], n, color(VIOLET).unlit()));
            out.push(face([add(*foot, w0), add(*foot, [-w0[0], 0.0, -w0[2]]), add(top, [-w1[0], 0.0, -w1[2]]), add(top, w1)], [-n[0], 0.0, -n[2]], color(VIOLET).unlit()));
        }
    }
    let blink = |at: V3, k: f32, big: f32, c: Rgb, out: &mut Mesh| {
        if (t * 0.45 + k * 0.37).fract() < 0.2 {
            out.extend(cube(add(at, [-big, 0.0, -big]), add(at, [big, big * 2.0, big]), all(color(c).unlit()), false));
        }
    };
    blink(add(ARCOLOGY, [0.0, 1380.0, 0.0]), 0.0, 9.0, RED, out);
    for (i, tw) in TOWERS.iter().enumerate().filter(|(_, t)| t.high > 320.0) {
        blink(add(tw.at, [0.0, tw.high + 20.0, 0.0]), i as f32 * 0.61, 5.0, RED, out);
    }
    // The tether's beacons: every four hundred metres up it, a light that runs up it, three seconds bottom to top.
    let n = ((TETHER_TOP - 400.0) / 400.0) as usize;
    let lit = ((t / 3.0).fract() * n as f32) as usize;
    for k in 0..n {
        let y = 400.0 + k as f32 * 400.0;
        let big = if k == lit { 26.0 } else { 16.0 };
        let c = if k == lit { [255, 255, 255] } else { RED };
        out.extend(cube(add(TETHER, [-big, y, -big]), add(TETHER, [big, y + big, big]), all(color(c).unlit()), false));
    }
    // The train: out and back along the line, two minutes each way, its cars lit.
    let u = { let p = (t / 120.0).rem_euclid(2.0); if p < 1.0 { p } else { 2.0 - p } };
    let (a, b) = (add(LINE_FROM, [0.0, LINE_UP + 5.0, 0.0]), add(LINE_TO, [0.0, LINE_UP + 5.0, 0.0]));
    let along = [b[0] - a[0], 0.0, b[2] - a[2]];
    let len = along[0].hypot(along[2]);
    for car in 0..5 {
        let s = (u * len - car as f32 * 26.0).clamp(0.0, len);
        let p = [a[0] + along[0] * s / len, a[1], a[2] + along[2] * s / len];
        out.extend(cube(add(p, [-9.0, 0.0, -9.0]), add(p, [9.0, 7.0, 9.0]), all(color(WINDOW).unlit()), false));
    }
    // The climber: up the tether, a quarter of an hour to the top, and round again.
    let y = 360.0 + (t * 9.0).rem_euclid(TETHER_TOP - 400.0);
    out.extend(cube(add(TETHER, [-30.0, y, -30.0]), add(TETHER, [30.0, y + 40.0, 30.0]), all(color(COLD).unlit()), false));
}
