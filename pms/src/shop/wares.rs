//! The goods that are neither a box nor for the park, each made here to stand on the wheel.
//!
//! What's polished is told which way it's been turned, for what it shows of the room to stay where the room is.

use std::f32::consts::{PI, TAU};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};

use super::bling::{self, pave};
use super::goods::lettered;
use super::Show;
use crate::feed::motion::ease::{chance, hop, smooth, span};
use crate::feed::motion::along;
use crate::feed::pic::{Rgb, mix};
use crate::iss::skate::{ball, face, letters, limb, quad};
use pms_skate::rig::Xf;
use crate::lang::shop as t;
use pms_draw::solid::{self, Ctx, Mat, Mesh, Side, V3, all, color, cube, one, textured};

const INK: Rgb = [20, 18, 24];
const WHITE: Rgb = [246, 246, 240];

/// `t` along what chrome shows, or gold, looked up: it's asked for at every pixel there is.
fn seen(kept: &'static OnceLock<Vec<Rgb>>, of: fn(f32) -> Rgb, t: f32) -> Rgb {
    const FINE: usize = 1024;
    kept.get_or_init(|| (0..=FINE).map(|i| of(i as f32 / FINE as f32)).collect())[(t.clamp(0.0, 1.0) * FINE as f32) as usize]
}

fn chrome(t: f32) -> Rgb {
    static KEPT: OnceLock<Vec<Rgb>> = OnceLock::new();
    seen(&KEPT, bling::chrome, t)
}

fn golden(t: f32) -> Rgb {
    static KEPT: OnceLock<Vec<Rgb>> = OnceLock::new();
    seen(&KEPT, gold, t)
}

/// Gold as the room lights it, `t` from its dark end to its bright.
fn gold(t: f32) -> Rgb {
    const SEEN: [(f32, Rgb); 8] = [(0.0, [82, 42, 6]), (0.18, [184, 114, 20]), (0.36, [252, 204, 84]), (0.48, [255, 246, 194]), (0.56, [140, 80, 10]), (0.68, [200, 126, 26]), (0.84, [250, 200, 80]), (1.0, [255, 242, 186])];
    along(&SEEN, t.clamp(0.0, 1.0))
}

/// What something round's made of: one color, or what a texture makes of which way each place on it faces, `turn` thousandths round.
#[derive(Clone, Copy)]
pub(super) enum Skin {
    Plain(Rgb),
    Bright(solid::Tex, i32),
}

/// Which way a place on a stave of a barrel (`barrel`) faces on the thing itself, by which stave it is and how far across that: 0 is its front.
fn faces(stave: i32, u: f32) -> f32 {
    ((stave & 0xff) as f32 + u) / (stave >> 8) as f32 * TAU - PI
}

/// `of` all the way round, looked up: `a` as the room has it.
fn round(kept: &'static OnceLock<Vec<Rgb>>, of: fn(f32) -> Rgb, a: f32) -> Rgb {
    const FINE: usize = 1024;
    kept.get_or_init(|| (0..FINE).map(|i| of(i as f32 / FINE as f32 * TAU)).collect())[((a * (FINE as f32 / TAU)) as i32).rem_euclid(FINE as i32) as usize]
}

fn steel(_: &Ctx, [stave, turn]: [i32; 2], u: f32, _: f32, _: V3) -> Rgb {
    static KEPT: OnceLock<Vec<Rgb>> = OnceLock::new();
    // Whole times round, for it to meet itself.
    round(&KEPT, |a| mix(chrome(0.52 + 0.28 * (a + 0.5).sin() + 0.16 * (a * 2.0 + 0.2).sin()), [168, 176, 190], 0.34), faces(stave, u) + turn as f32 / 1000.0)
}

fn shiny(_: &Ctx, [stave, turn]: [i32; 2], u: f32, _: f32, _: V3) -> Rgb {
    static KEPT: OnceLock<Vec<Rgb>> = OnceLock::new();
    round(&KEPT, |a| chrome(0.52 + 0.46 * (a * 2.0 + 0.3).sin()), faces(stave, u) + turn as f32 / 1000.0)
}

/// `n` flat staves round an upright axis, from `y0`, `r0` round, to `y1`, `r1` round.
pub(super) fn barrel([y0, r0]: [f32; 2], [y1, r1]: [f32; 2], n: usize, skin: Skin, out: &mut Mesh) {
    let way = |i: usize| (i as f32 / n as f32 * TAU).sin_cos();
    let slope = (r0 - r1) / (y1 - y0).abs().max(1e-4);
    for i in 0..n {
        let ((s, c), (s2, c2)) = (way(i), way(i + 1));
        let m = match skin {
            Skin::Plain(c) => color(c),
            Skin::Bright(tex, turn) => textured(tex).with([(i | n << 8) as i32, turn]).unlit(),
        };
        out.push(face([[s * r0, y0, c * r0], [s2 * r0, y0, c2 * r0], [s2 * r1, y1, c2 * r1], [s * r1, y1, c * r1]], [s + s2, slope, c + c2], m));
    }
}

/// A flat ring at `y`, seen from over it: from `r0` round out to `r1`.
pub(super) fn ring(y: f32, r0: f32, r1: f32, n: usize, m: Mat, out: &mut Mesh) {
    let way = |i: usize| (i as f32 / n as f32 * TAU).sin_cos();
    for i in 0..n {
        let ((s, c), (s2, c2)) = (way(i), way(i + 1));
        out.push(face([[s * r0, y, c * r0], [s2 * r0, y, c2 * r0], [s2 * r1, y, c2 * r1], [s * r1, y, c * r1]], [0.0, 1.0, 0.0], m));
    }
}

/// A limb through all of `at`, `r` round.
fn wire(at: &[V3], r: f32, n: usize, c: Rgb, out: &mut Mesh) {
    for two in at.windows(2) {
        limb((two[0], r), (two[1], r), n, c, out);
    }
}

/// `show`'s thing, if it's one of these, `secs` into its time and about to be turned `turn`.
pub(super) fn ware(show: &Show, secs: f32, turn: f32) -> Option<Mesh> {
    use super::Item;
    let turned = (turn * 1000.0) as i32;
    let mut m = Mesh::new();
    match show.item {
        // He's in it.
        Item::Pot if show.has => {}
        Item::Pot => pot(claps(secs), turned, &mut m),
        Item::Peace => {}
        Item::Hold => phone(show, secs, &mut m),
        Item::Cooker => cooker(turned, &mut m),
        Item::Shirts => shirt(turned, &mut m),
        Item::Chain => medallion(turned, true, &mut m),
        Item::Bug => bulb(secs, show.has, &mut m),
        Item::Before => before(&mut m),
        Item::MoreRam => more_ram(secs, show.has, &mut m),
        Item::Hydraulics => lowrider(secs, turned, &mut m),
        Item::Toaster => toaster(secs, show.has, turned, &mut m),
        Item::TallRat => m = solid::place(&crate::ph1::tall::on_the_wheel(secs), [1.72; 3], [0.0; 3], [0.0; 3]),
        Item::Film => super::wares2::film(secs, show.has, &mut m),
        Item::Reader => super::wares2::reader(secs, &mut m),
        Item::Miles => super::wares2::miles(turned, &mut m),
        Item::Pie => super::wares2::emergency(secs, show.has, &mut m),
        Item::Pixel => super::wares2::pixel(secs, &mut m),
        _ => return None,
    }
    Some(m)
}

// --- The pot --------------------------------------------------------------------------------------------------------------------------

/// How far up its lid is: every four seconds something in it has another go.
fn claps(secs: f32) -> f32 {
    let into = secs.rem_euclid(4.0) - 2.2;
    if (0.0..0.9).contains(&into) { hop((into / 0.3).fract()) * 0.25 * (1.0 - into * 0.7) } else { 0.0 }
}

/// Its side: steel, with its quarts marked up the front, and somebody's outline scratched where he comes up to.
fn potted(ctx: &Ctx, of: [i32; 2], u: f32, v: f32, p: V3) -> Rgb {
    const TALL: usize = 60;
    static HIM: OnceLock<Option<(usize, usize, Vec<u8>)>> = OnceLock::new();
    let metal = steel(ctx, of, u, v, p);
    let (a, y) = (faces(of[0], u), p[1]);
    if a.abs() > 1.0 {
        return metal;
    }
    let x = -a * POT;
    let dark = |k: f32| mix(metal, [38, 44, 58], k);
    // A mark every four quarts, and what the one he's at says.
    if (0.42..0.60).contains(&x) && [0.30f32, 0.52, 0.74, 0.96].iter().any(|at| (y - at).abs() < 0.012) {
        return dark(0.8);
    }
    if lettered("16", (x - 0.64) / 0.03, (0.815 - y) / 0.03) {
        return dark(0.85);
    }
    if let Some((w, h, mask)) = HIM.get_or_init(|| crate::tv::crab_mask(TALL)) {
        let big = 0.50 / *h as f32;
        let (mx, my) = ((x / big + *w as f32 / 2.0) as i32, ((0.74 + 0.02 - y) / big) as i32);
        let on = |x: i32, y: i32| x >= 0 && y >= 0 && (x as usize) < *w && (y as usize) < *h && mask[y as usize * w + x as usize] > 110;
        if on(mx, my) != on(mx + 2, my) || on(mx, my) != on(mx, my + 2) {
            return dark(0.72);
        }
    }
    metal
}

const POT: f32 = 0.95;

/// What of the pot's drawn before what's in it, and what after: for the host, who's the one that is (host.rs).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Part {
    Inside,
    Front,
    Lid,
}

pub(super) fn pot_part(part: Part, out: &mut Mesh) {
    match part {
        Part::Inside => kettle(0, out),
        Part::Front => {
            barrel([0.0, POT], [1.15, POT], 24, Skin::Bright(potted, 0), out);
            barrel([1.10, POT + 0.035], [1.17, POT + 0.035], 24, Skin::Bright(steel, 0), out);
        }
        Part::Lid => lid([0.0, 1.0, 0.0], [0.0; 3], 0, out),
    }
}

/// The pot, its lid `up`.
fn pot(up: f32, turned: i32, out: &mut Mesh) {
    kettle(turned, out);
    lid([0.0, 1.17 + up, 0.0], [up * 0.5, 0.0, up * 0.35], turned, out);
}

/// The pot without it.
fn kettle(turned: i32, out: &mut Mesh) {
    barrel([0.0, POT], [1.15, POT], 24, Skin::Bright(potted, turned), out);
    barrel([1.10, POT + 0.035], [1.17, POT + 0.035], 24, Skin::Bright(steel, turned), out);
    ring(1.17, POT - 0.03, POT + 0.035, 24, color([214, 220, 232]), out);
    ring(1.02, 0.0, POT - 0.03, 24, color([40, 46, 58]), out);
    for side in [-1.0f32, 1.0] {
        let x = |v: f32| side * v;
        wire(&[[x(0.90), 0.86, -0.24], [x(1.12), 0.88, -0.22], [x(1.12), 0.88, 0.22], [x(0.90), 0.86, 0.24]], 0.045, 8, [196, 204, 218], out);
    }
}

/// Its lid, `at` its rim's middle, tipped.
fn lid(at: V3, tip: V3, turned: i32, out: &mut Mesh) {
    let mut m = Mesh::new();
    let metal = Skin::Bright(steel, turned);
    barrel([0.0, POT + 0.045], [0.05, POT + 0.04], 24, metal, &mut m);
    barrel([0.05, POT + 0.04], [0.15, 0.62], 24, metal, &mut m);
    barrel([0.15, 0.62], [0.20, 0.0], 24, metal, &mut m);
    limb(([0.0, 0.18, 0.0], 0.05), ([0.0, 0.28, 0.0], 0.05), 8, INK, &mut m);
    ball([0.0, 0.32, 0.0], [0.14, 0.07, 0.14], (12, 6), INK, &Xf::at([0.0; 3]), &mut m);
    out.extend(solid::place(&m, [1.0; 3], tip, at));
}

// --- On hold --------------------------------------------------------------------------------------------------------------------------

/// The top of the phone: its little window, its keys, its lines, of which one's blinking.
fn phone_top(ctx: &Ctx, [held, secs]: [i32; 2], u: f32, v: f32, _: V3) -> Rgb {
    const BEIGE: Rgb = [222, 210, 182];
    // The window: how long.
    if (0.34..0.94).contains(&u) && (0.76..0.93).contains(&v) {
        let says = if held > 0 { format!("{:02}:{:02}", secs / 60 % 100, secs % 60) } else { "-- --".into() };
        return if lettered(&says, (u - 0.42) / 0.022, (0.895 - v) / 0.02) { [30, 42, 30] } else { [150, 172, 132] };
    }
    if (0.44..0.86).contains(&u) && (0.20..0.70).contains(&v) {
        let (kx, ky) = ((u - 0.44) / 0.14, (0.70 - v) / 0.125);
        let (fx, fy) = (kx.fract(), ky.fract());
        let key = ["1", "2", "3", "4", "5", "6", "7", "8", "9", "*", "0", "#"][(ky as usize * 3 + kx as usize).min(11)];
        if !(0.14..0.86).contains(&fx) || !(0.16..0.84).contains(&fy) {
            return BEIGE;
        }
        return if lettered(key, (fx - 0.36) / 0.10, (fy - 0.28) / 0.09) { [60, 56, 52] } else { [250, 246, 232] };
    }
    // Four lines; the second's yours.
    if (0.34..0.94).contains(&u) && (0.05..0.14).contains(&v) {
        let x = (u - 0.34) / 0.15;
        if !(0.12..0.88).contains(&x.fract()) {
            return BEIGE;
        }
        return if x as usize == 1 && ctx.t.rem_euclid(1.0) < 0.55 { [255, 178, 30] } else { [120, 92, 52] };
    }
    BEIGE
}

fn phone(show: &Show, secs: f32, out: &mut Mesh) {
    const BEIGE: Rgb = [214, 200, 170];
    let held = super::since(super::When::Hold).filter(|_| show.has).map(|at| ((pms_screen::now_ms() as i64 - at) / 1000).clamp(0, 5999) as i32);
    let of = |x: f32, back: bool| if back { [x, 0.62, 0.62] } else { [x, 0.26, -0.62] };
    let (l, r) = (-0.92f32, 0.62f32);
    out.push(face([of(l, false), of(r, false), of(r, true), of(l, true)], [0.0, 1.0, -0.3], textured(phone_top).with([held.is_some().into(), held.unwrap_or(0)]).unlit()));
    let low = |x: f32, z: f32| [x, 0.0, z];
    out.push(quad([low(l, -0.62), low(r, -0.62), of(r, false), of(l, false)], [0.0, 0.0, -1.0], BEIGE));
    out.push(quad([low(r, 0.62), low(l, 0.62), of(l, true), of(r, true)], [0.0, 0.0, 1.0], BEIGE));
    for (x, n) in [(l, -1.0f32), (r, 1.0)] {
        out.push(quad([low(x, -0.62), low(x, 0.62), of(x, true), of(x, false)], [n, 0.0, 0.0], BEIGE));
    }
    // Where it hangs up, which it isn't.
    for z in [-0.40f32, 0.36] {
        let y = 0.26 + (z + 0.62) / 1.24 * 0.36;
        out.extend(cube([l + 0.05, y - 0.02, z - 0.13], [l + 0.36, y + 0.05, z + 0.13], one(Side::Top, color([120, 110, 92]), color(BEIGE)), false));
    }
    // The receiver, lying by it; it hears something now and then.
    let tremble = if held.is_none() && secs.rem_euclid(5.0) < 0.5 { (secs * 60.0).sin() * 0.012 } else { 0.0 };
    let mut m = Mesh::new();
    limb(([0.0, 0.20, -0.46], 0.09), ([0.0, 0.24, 0.0], 0.10), 10, BEIGE, &mut m);
    limb(([0.0, 0.24, 0.0], 0.10), ([0.0, 0.20, 0.46], 0.09), 10, BEIGE, &mut m);
    for z in [-0.46f32, 0.46] {
        ball([0.0, 0.14, z], [0.19, 0.14, 0.19], (12, 6), BEIGE, &Xf::at([0.0; 3]), &mut m);
        limb(([0.0, 0.02, z], 0.17), ([0.0, 0.10, z], 0.19), 12, [120, 110, 92], &mut m);
    }
    out.extend(solid::place(&m, [1.0; 3], [0.0, 0.42 + tremble, 0.0], [0.96, 0.0, -0.16 + tremble]));
    // Its cord, wound as they all were.
    let coil: Vec<V3> = (0..=84)
        .map(|i| {
            let k = i as f32 / 84.0;
            let (s, c) = (k * TAU * 13.0).sin_cos();
            [-0.60 + 1.30 * k, 0.09 + c * 0.055, -0.80 - hop(k) * 0.14 + s * 0.055]
        })
        .collect();
    wire(&coil, 0.02, 4, [196, 180, 146], out);
}

// --- Chili ----------------------------------------------------------------------------------------------------------------------------

/// How the chili is, for its lid: how full (an `f32`'s bits), its color over that, and over that whether it still has its beans. Worked out
/// once a picture, and the same for whoever's drawing it, on whichever thread.
static CHILI: AtomicU64 = AtomicU64::new(0);

fn chili_is(full: f32, [r, g, b]: Rgb, beans: bool) {
    CHILI.store(u64::from(full.to_bits()) | u64::from(u32::from_le_bytes([r, g, b, u8::from(beans)])) << 32, Ordering::Relaxed);
}

fn chili_now() -> (f32, Rgb, bool) {
    let kept = CHILI.load(Ordering::Relaxed);
    let [r, g, b, beans] = ((kept >> 32) as u32).to_le_bytes();
    (f32::from_bits(kept as u32), [r, g, b], beans != 0)
}

/// The lid, which is glass: what's under it, and the lamps on it.
fn chili_lid(_: &Ctx, [stave, turn]: [i32; 2], u: f32, _: f32, p: V3) -> Rgb {
    let r = p[0].hypot(p[2]);
    let (full, c, beans) = chili_now();
    let (ix, iz) = ((p[0] * 9.0) as i32, (p[2] * 9.0) as i32);
    let bean = chance((ix * 31 + iz * 17) as u32, 5) > 0.74 && beans;
    let c = if r > 0.60 + 0.30 * full { [204, 190, 158] } else if bean { mix(c, [50, 12, 10], 0.5) } else { c };
    let a = faces(stave, u) + turn as f32 / 1000.0;
    let lamp = (1.0 - ((a - 0.5).sin() * 5.0).abs()).max(0.0) * f32::from(u8::from((0.35..0.82).contains(&r)));
    mix(mix(c, [190, 214, 230], 0.16), [255; 3], lamp * 0.75)
}

fn almond(_: &Ctx, [stave, turn]: [i32; 2], u: f32, _: f32, p: V3) -> Rgb {
    let a = faces(stave, u) + turn as f32 / 1000.0;
    let lit = (a + 0.4).cos() * 0.5 + 0.5;
    let glaze = (1.0 - ((a + 0.62).sin() * 6.0).abs()).max(0.0) * f32::from(u8::from(a.cos() > 0.0));
    let band = (0.24..0.36).contains(&p[1]);
    mix(mix([92, 74, 46], if band { [124, 70, 34] } else { [240, 226, 192] }, 0.35 + 0.65 * lit), [255; 3], glaze * 0.6)
}

fn cooker(turned: i32, out: &mut Mesh) {
    let mut m = Mesh::new();
    let glazed = Skin::Bright(almond, turned);
    barrel([0.0, 0.90], [0.10, 0.98], 28, Skin::Plain([60, 46, 36]), &mut m);
    barrel([0.10, 0.98], [0.95, 1.0], 28, glazed, &mut m);
    barrel([0.95, 1.04], [1.02, 1.04], 28, Skin::Plain([66, 52, 42]), &mut m);
    let days = crate::cooker::on_for() as f32 / 86_400_000.0;
    let (full, c) = crate::cooker::chili(days);
    chili_is(full, c, days < 8.0);
    let glass = Skin::Bright(chili_lid, turned);
    barrel([1.02, 1.02], [1.10, 0.94], 28, Skin::Plain([176, 186, 198]), &mut m);
    barrel([1.10, 0.94], [1.22, 0.5], 28, glass, &mut m);
    barrel([1.22, 0.5], [1.26, 0.0], 28, glass, &mut m);
    ball([0.0, 1.36, 0.0], [0.13, 0.09, 0.16], (12, 6), [58, 42, 34], &Xf::at([0.0; 3]), &mut m);
    out.extend(solid::place(&m, [1.1, 1.0, 0.82], [0.0; 3], [0.0; 3]));
    for side in [-1.0f32, 1.0] {
        out.extend(cube([side * 1.16 - 0.1, 0.66, -0.2], [side * 1.16 + 0.1, 0.78, 0.2], all(color([66, 52, 42])), false));
    }
    // Its one knob; and what somebody wrote on it, the day it was put on.
    let z = -0.835;
    limb(([0.0, 0.16, z + 0.04], 0.09), ([0.0, 0.16, z - 0.05], 0.08), 14, [40, 34, 32], out);
    out.push(quad([[-0.02, 0.17, z - 0.055], [0.02, 0.17, z - 0.055], [0.02, 0.24, z - 0.055], [-0.02, 0.24, z - 0.055]], [0.0, 0.0, -1.0], WHITE));
    let mut tape = Mesh::new();
    tape.push(quad([[-0.44, -0.15, 0.0], [0.44, -0.15, 0.0], [0.44, 0.15, 0.0], [-0.44, 0.15, 0.0]], [0.0, 0.0, -1.0], [236, 222, 170]));
    letters(&format!("CHILI {}", crate::cooker::since()), [0.0, -0.075], 0.15, 0.80, -0.006, [36, 40, 120], &mut tape);
    out.extend(solid::place(&tape, [1.0; 3], [0.0, 0.0, 0.05], [0.0, 0.62, z - 0.012]));
}

// --- The shirt ------------------------------------------------------------------------------------------------------------------------

fn shirt(turned: i32, out: &mut Mesh) {
    const CLOTH: Rgb = [26, 24, 32];
    const PRINT: Rgb = [240, 236, 220];
    let rail = Skin::Bright(shiny, turned);
    // The rail it's on.
    for x in [-0.98f32, 0.98] {
        let mut post = Mesh::new();
        barrel([0.0, 0.03], [1.9, 0.03], 10, rail, &mut post);
        out.extend(solid::place(&post, [1.0; 3], [0.0; 3], [x, 0.0, 0.0]));
        wire(&[[x, 0.03, -0.32], [x, 0.03, 0.32]], 0.03, 8, [150, 158, 172], out);
    }
    wire(&[[-0.98, 1.9, 0.0], [0.98, 1.9, 0.0]], 0.03, 10, [206, 214, 226], out);
    wire(&[[0.0, 1.9, -0.05], [0.05, 1.82, 0.0], [0.0, 1.74, 0.0]], 0.014, 6, [206, 214, 226], out);
    wire(&[[-0.42, 1.52, 0.0], [0.0, 1.74, 0.0], [0.42, 1.52, 0.0]], 0.02, 6, [170, 120, 70], out);
    // Cut out of cloth: its body, and a sleeve each side.
    const DEEP: f32 = 0.075;
    let mut piece = |p: [[f32; 2]; 4]| {
        let at = |i: usize, z: f32| [p[i][0], p[i][1], z];
        out.push(quad([at(0, -DEEP), at(1, -DEEP), at(2, -DEEP), at(3, -DEEP)], [0.0, 0.12, -1.0], CLOTH));
        out.push(quad([at(1, DEEP), at(0, DEEP), at(3, DEEP), at(2, DEEP)], [0.0, 0.12, 1.0], CLOTH));
        for i in 0..4 {
            let (a, b) = (p[i], p[(i + 1) % 4]);
            out.push(quad([at(i, DEEP), at((i + 1) % 4, DEEP), at((i + 1) % 4, -DEEP), at(i, -DEEP)], [b[1] - a[1], a[0] - b[0], 0.0], mix(CLOTH, WHITE, 0.06)));
        }
    };
    piece([[-0.52, 0.14], [0.52, 0.14], [0.50, 1.56], [-0.50, 1.56]]);
    piece([[-0.90, 1.08], [-0.66, 0.96], [-0.46, 1.28], [-0.50, 1.56]]);
    piece([[0.66, 0.96], [0.90, 1.08], [0.50, 1.56], [0.46, 1.28]]);
    for z in [-1.0f32, 1.0] {
        let c = [12, 11, 16];
        let pts = [[-0.17f32, 1.50f32], [0.17, 1.50], [0.24, 1.58], [-0.24, 1.58]].map(|[x, y]| [x * -z, y, z * (DEEP + 0.004)]);
        out.push(quad(pts, [0.0, 0.0, z], c));
    }
    // Who's playing, on the front; where they've played, on the back.
    let tour = crate::ph1::tour();
    let who = tour.last().map_or_else(|| "pH1".to_string(), |d| d.artist.to_uppercase());
    let words: Vec<&str> = who.split_whitespace().collect();
    // On two lines, where there's more than one word to it, as near as goes to half each.
    let lines: Vec<String> = match words.len() {
        0 | 1 => vec![who.clone()],
        n => {
            let half = |i: usize| words[..i].iter().map(|w| w.len() + 1).sum::<usize>().abs_diff(who.len() / 2);
            let at = (1..n).min_by_key(|i| half(*i)).unwrap_or(1);
            vec![words[..at].join(" "), words[at..].join(" ")]
        }
    };
    let z = -DEEP - 0.006;
    for (i, line) in lines.iter().enumerate() {
        letters(line, [0.0, 1.10 - i as f32 * 0.27], 0.22, 0.88, z, PRINT, out);
    }
    for (y, c) in [(1.38f32, [226, 40, 60]), (0.62, [226, 40, 60])] {
        out.push(quad([[-0.40, y, z], [0.40, y, z], [0.40, y + 0.03, z], [-0.40, y + 0.03, z]], [0.0, 0.0, -1.0], c));
    }
    let mut back = Mesh::new();
    letters(t::ON_TOUR.t(), [0.0, 1.24], 0.17, 0.86, z, [226, 40, 60], &mut back);
    for (i, date) in tour.iter().rev().take(6).enumerate() {
        letters(&format!("{:02}:{:02}   {}", date.at / 60, date.at % 60, t::THIS_PC.t()), [0.0, 1.06 - i as f32 * 0.15], 0.085, 0.86, z, PRINT, &mut back);
    }
    out.extend(solid::place(&back, [1.0; 3], [0.0, PI, 0.0], [0.0; 3]));
}

// --- The big chain --------------------------------------------------------------------------------------------------------------------

/// The face of it: gold, turned on a lathe, with a rim that stands up; `p` is from its middle.
fn struck(_: &Ctx, [_, turn]: [i32; 2], _: f32, _: f32, p: V3) -> Rgb {
    let (x, y) = (p[0], p[1]);
    let r = x.hypot(y);
    let a = y.atan2(x) + turn as f32 / 1600.0;
    if (0.70..0.78).contains(&r) || r > 0.86 {
        return golden(0.5 + 0.5 * (a * 2.0 + r * 9.0).sin());
    }
    if r > 0.78 {
        return pave(a * 0.82, r, 0.062, (turn as f32 / 900.0, 0.2));
    }
    mix(golden(0.36 + 0.3 * (a * 3.0).sin().powi(3)), [120, 70, 10], if (r * 34.0).fract() < 0.3 { 0.22 } else { 0.0 })
}

/// Stones, close set, on something flat.
fn stones(_: &Ctx, [_, turn]: [i32; 2], _: f32, _: f32, p: V3) -> Rgb {
    pave(p[0], p[1], 0.058, (turn as f32 / 700.0, turn as f32 / 1900.0))
}

/// It, on its edge; and the chain it hangs by, in a coil, if that's here too.
pub(super) fn medallion(turned: i32, coil: bool, out: &mut Mesh) {
    const R: f32 = 0.90;
    let mut side = Mesh::new();
    const N: usize = 40;
    let deep = -0.10;
    let way = |i: usize| (i as f32 / N as f32 * TAU).sin_cos();
    let m = textured(struck).with([0, turned]).unlit();
    for i in (0..N).step_by(2) {
        let p = |i: usize| [way(i).0 * R, way(i).1 * R, deep];
        side.push(face([[0.0, 0.0, deep], p(i), p(i + 1), p(i + 2)], [0.0, 0.0, -1.0], m));
    }
    let mut sign = Mesh::new();
    letters("$", [0.0, -0.40], 0.80, 1.2, deep - 0.05, WHITE, &mut sign);
    // Under them, the same in dark, for it to stand up from.
    side.extend(solid::place(&sign, [1.10, 1.07, 1.0], [0.0; 3], [0.0, -0.005, 0.03]).into_iter().map(|f| solid::Face { mat: color([64, 34, 4]).unlit(), ..f }));
    side.extend(sign.into_iter().map(|f| solid::Face { mat: textured(stones).with([0, turned]).unlit(), ..f }));
    for back in [0.0, PI] {
        out.extend(solid::place(&side, [1.0; 3], [0.0, back, 0.0], [0.0, R, 0.0]));
    }
    for i in 0..N {
        let ((s, c), (s2, c2)) = (way(i), way(i + 1));
        let k = 0.5 + 0.5 * (i as f32 * 1.7).sin();
        out.push(quad([[s * R, c * R + R, -0.1], [s2 * R, c2 * R + R, -0.1], [s2 * R, c2 * R + R, 0.1], [s * R, c * R + R, 0.1]], [s + s2, c + c2, 0.0], mix([176, 108, 18], [255, 224, 120], k)));
    }
    // What it hangs by, which has gone to the floor: a coil of it.
    for i in 0..if coil { 54 } else { 0 } {
        let a = i as f32 / 54.0 * TAU;
        let (s, c) = a.sin_cos();
        let (s2, c2) = (a + 0.17).sin_cos();
        let lit = 0.5 + 0.5 * (i as f32 * 2.1 + turned as f32 / 400.0).sin();
        limb(([s * 0.98, 0.05, c * 0.98], 0.058), ([s2 * 1.05, 0.10, c2 * 1.05], 0.05), 6, mix([188, 118, 22], [255, 240, 176], lit), out);
    }
}

// --- One bug --------------------------------------------------------------------------------------------------------------------------

fn bulb(secs: f32, gone: bool, out: &mut Mesh) {
    limb(([0.0, 1.70, 0.0], 0.026), ([0.0, 3.2, 0.0], 0.026), 6, [58, 54, 58], out);
    limb(([0.0, 1.44, 0.0], 0.17), ([0.0, 1.74, 0.0], 0.12), 14, [74, 66, 60], out);
    let glass = Xf::at([0.0, 0.98, 0.0]);
    let mut m = Mesh::new();
    ball([0.0; 3], [0.42, 0.42, 0.42], (18, 10), [255, 238, 176], &glass, &mut m);
    limb(([0.0, 1.28, 0.0], 0.27), ([0.0, 1.46, 0.0], 0.15), 14, [255, 232, 160], &mut m);
    out.extend(m.into_iter().map(|f| solid::Face { mat: f.mat.unlit(), ..f }));
    if gone {
        return;
    }
    // Round it, never the same way twice, and into it now and then.
    let hits = secs.rem_euclid(3.1);
    let near = if hits < 0.5 { hop(hits / 0.5) * 0.30 } else { 0.0 };
    let a = secs * 3.3 + (secs * 1.7).sin() * 0.9;
    let r = 0.86 + (secs * 2.3).sin() * 0.12 - near;
    let at = [a.sin() * r, 1.02 + (secs * 2.9).sin() * 0.22 + (secs * 7.0).sin() * 0.05, a.cos() * r];
    let mut moth = Mesh::new();
    limb(([0.0, 0.0, -0.13], 0.03), ([0.0, 0.0, 0.13], 0.045), 7, [116, 96, 72], &mut moth);
    let flap = 0.25 + (secs * 38.0).sin() * 0.85;
    for side in [-1.0f32, 1.0] {
        let (s, c) = flap.sin_cos();
        for (z0, z1, wide, c1) in [(-0.13f32, 0.06f32, 0.30f32, [206, 190, 156]), (0.02, 0.15, 0.20, [180, 160, 124])] {
            let tip = |z: f32| [side * wide * c, wide * s, z];
            for n in [1.0f32, -1.0] {
                moth.push(quad([[0.0, 0.0, z0 + 0.05], tip(z0), tip(z1), [0.0, 0.0, z1]], [-side * s * n, c * n, 0.0], if n > 0.0 { c1 } else { mix(c1, INK, 0.3) }));
            }
        }
    }
    out.extend(solid::place(&moth, [2.0; 3], [0.5, a + PI / 2.0, 0.0], at));
}

// --- Before ---------------------------------------------------------------------------------------------------------------------------

/// A kitchen as it was before anybody bought anything. (That it's gray, and crossed out, is the stage's to do.)
fn before(out: &mut Mesh) {
    let gray = |v: u8| [v, v, v];
    // The table, and its cloth's checks.
    let checks: solid::Tex = |_, _, _, _, p| if ((p[0] * 5.0).floor() as i32 + (p[2] * 5.0).floor() as i32) & 1 == 0 { [246; 3] } else { [178; 3] };
    out.extend(cube([-0.98, 0.70, -0.56], [0.98, 0.78, 0.56], one(Side::Top, textured(checks), color(gray(134))), false));
    for (x, z) in [(-0.88f32, -0.46f32), (0.88, -0.46), (-0.88, 0.46), (0.88, 0.46)] {
        limb(([x, 0.0, z], 0.04), ([x, 0.70, z], 0.055), 8, gray(120), out);
    }
    // The tomato, as far as it can be told; its insides, further.
    ball([-0.16, 0.90, 0.0], [0.46, 0.17, 0.36], (14, 6), gray(84), &Xf::at([0.0; 3]), out);
    ball([-0.04, 0.99, -0.10], [0.24, 0.10, 0.18], (10, 6), gray(44), &Xf::at([0.0; 3]), out);
    for i in 0..13u32 {
        let (a, r) = (chance(i, 1) * TAU, 0.50 + chance(i, 2) * 0.44);
        ball([a.sin() * r * 0.95 - 0.08, 0.785, a.cos() * r * 0.6], [0.07 + chance(i, 3) * 0.07, 0.015, 0.06 + chance(i, 4) * 0.05], (8, 4), gray(70), &Xf::at([0.0; 3]), out);
    }
    // The knife that did it, which is no use to anybody now.
    let blade = [[0.16f32, 1.04f32], [0.36, 1.14], [0.52, 1.32], [0.54, 1.54], [0.42, 1.76]];
    for two in blade.windows(2) {
        for n in [1.0f32, -1.0] {
            let [a, b] = [two[0], two[1]];
            out.push(quad([[a[0], a[1], -0.11], [b[0], b[1], -0.11], [b[0], b[1], 0.11], [a[0], a[1], 0.11]], [(a[1] - b[1]) * n, (b[0] - a[0]) * n, 0.0], if n > 0.0 { gray(228) } else { gray(176) }));
        }
    }
    limb(([0.18, 1.05, 0.0], 0.085), ([-0.30, 0.98, -0.02], 0.075), 10, gray(30), out);
}

// --- More RAM -------------------------------------------------------------------------------------------------------------------------

/// A stick of it: a card, eight chips a side, its gold feet.
fn stick(out: &mut Mesh) {
    out.extend(cube([-0.72, 0.0, -0.025], [0.72, 0.44, 0.025], all(color([20, 112, 62])), false));
    for side in [-1.0f32, 1.0] {
        let mut m = Mesh::new();
        for i in 0..8 {
            let x = -0.66 + i as f32 * 0.17;
            m.extend(cube([x, 0.15, -0.065], [x + 0.13, 0.36, -0.024], one(Side::Front, color([34, 34, 40]), color([18, 18, 22])), false));
            m.push(quad([[x + 0.02, 0.30, -0.067], [x + 0.08, 0.30, -0.067], [x + 0.08, 0.32, -0.067], [x + 0.02, 0.32, -0.067]], [0.0, 0.0, -1.0], [150, 150, 160]));
        }
        for i in 0..34 {
            let x = -0.69 + i as f32 * 0.0408;
            if i != 19 {
                m.push(quad([[x, 0.01, -0.028], [x + 0.026, 0.01, -0.028], [x + 0.026, 0.085, -0.028], [x, 0.085, -0.028]], [0.0, 0.0, -1.0], [252, 206, 92]));
            }
        }
        out.extend(solid::place(&m, [1.0; 3], [0.0, if side < 0.0 { 0.0 } else { PI }, 0.0], [0.0; 3]));
    }
}

/// And the mirror behind it, which is the other half of it; `yours`: it's had, and there are as many as anybody could count.
fn more_ram(secs: f32, yours: bool, out: &mut Mesh) {
    let mut m = Mesh::new();
    stick(&mut m);
    let bob = (secs * 1.7).sin() * 0.03;
    out.extend(solid::place(&m, [1.0, 1.0, 1.0], [0.0; 3], [0.0, 0.26 + bob, -0.62]));
    let (l, r, low, high, z) = (-0.98f32, 0.98f32, 0.10f32, 1.78f32, 0.40f32);
    let glass: solid::Tex = |_, _, u, v, _| {
        let streak = (1.0 - (((u - v * 0.4 - 0.18) * 9.0).abs())).max(0.0) * 0.4 + (1.0 - (((u - v * 0.4 - 0.36) * 22.0).abs())).max(0.0) * 0.3;
        mix(mix([24, 30, 46], [86, 104, 140], v), [230, 240, 255], streak)
    };
    out.push(face([[l, low, z], [r, low, z], [r, high, z], [l, high, z]], [0.0, 0.0, -1.0], textured(glass).unlit()));
    out.push(quad([[r, low, z + 0.06], [l, low, z + 0.06], [l, high, z + 0.06], [r, high, z + 0.06]], [0.0, 0.0, 1.0], [96, 66, 40]));
    // It again, the size it'd be from here; and in the second mirror there must be, again.
    for i in 0..if yours { 5 } else { 1 } {
        let k = 0.78f32.powi(i + 1);
        out.extend(solid::place(&m, [k, k, 0.01], [0.0; 3], [0.0, 0.42 + bob * k + i as f32 * 0.24 + (1.0 - k) * 0.1, z - 0.012 + i as f32 * 0.0015]));
    }
    // Its frame's gold, and more than it needs.
    let edge = |a: [f32; 2], b: [f32; 2], out: &mut Mesh| {
        let n = 14;
        for i in 0..n {
            let k = |i: usize| i as f32 / n as f32;
            let at = |k: f32| [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k, z];
            let lit = 0.5 + 0.5 * (i as f32 * 1.9).sin();
            limb((at(k(i)), 0.085), (at(k(i + 1)), 0.085), 8, mix([180, 110, 20], [255, 226, 130], lit), out);
        }
    };
    for (a, b) in [([l, low], [r, low]), ([l, high], [r, high]), ([l, low], [l, high]), ([r, low], [r, high])] {
        edge(a, b, out);
    }
    for (x, y) in [(l, low), (r, low), (l, high), (r, high)] {
        ball([x, y, z - 0.02], [0.14, 0.14, 0.10], (10, 6), [255, 214, 100], &Xf::at([0.0; 3]), out);
    }
}

// --- Hydraulics -----------------------------------------------------------------------------------------------------------------------

/// How far up each side of a window on rams is, `at` seconds after they're first heard, left and right, from 0 to 1: one side, the other, both.
pub(crate) fn rams(at: f32) -> [f32; 2] {
    let up = |from: f32, to: f32| {
        let k = ((at - from) / (to - from)).clamp(0.0, 1.0);
        // Up as if it were thrown, and it bounces where it lands.
        if k <= 0.0 || k >= 1.0 { 0.0 } else if k < 0.72 { hop(k / 0.72) } else { hop((k - 0.72) / 0.28) * 0.28 }
    };
    let both = up(1.13, 1.60);
    [up(0.66, 1.13).max(both), up(0.20, 0.66).max(both)]
}

fn windowed(_: &Ctx, _: [i32; 2], u: f32, v: f32, _: V3) -> Rgb {
    let (x, y) = (u * 1.5, v * 1.1);
    if y > 0.94 && (0.03..1.47).contains(&x) && y < 1.07 {
        for (i, c) in ["X", "O", "-"].into_iter().enumerate() {
            let bx = 1.44 - (i as f32 + 1.0) * 0.12;
            if (bx..bx + 0.10).contains(&x) && (0.955..1.055).contains(&y) {
                return if lettered(c, (x - bx - 0.03) / 0.014, (1.04 - y) / 0.014) { INK } else { [214, 212, 206] };
            }
        }
        return if lettered("PMS", (x - 0.07) / 0.017, (1.045 - y) / 0.017) { WHITE } else { mix([20, 30, 130], [70, 140, 220], u) };
    }
    if (0.05..1.45).contains(&x) && (0.05..0.90).contains(&y) {
        // What's on: the picture of a set with nobody at the other end.
        const BARS: [Rgb; 7] = [[214, 214, 214], [214, 214, 24], [24, 208, 208], [24, 200, 24], [204, 30, 204], [206, 28, 28], [30, 40, 206]];
        let bar = BARS[(((x - 0.05) / 1.40 * 7.0) as usize).min(6)];
        return if y > 0.26 { bar } else { mix([14, 14, 18], bar, 0.12) };
    }
    [206, 204, 198]
}

fn lowrider(secs: f32, turned: i32, out: &mut Mesh) {
    let [left, right] = rams(secs.rem_euclid(3.2) - 0.8).map(|k| k * 0.52);
    // The plate, candy red, on nothing.
    out.extend(cube([-0.92, 0.0, -0.42], [0.92, 0.10, 0.42], one(Side::Top, color([214, 20, 40]), color([140, 8, 24])), false));
    let foot = |x: f32| 0.34 + (left + (right - left) * (x + 0.75) / 1.5);
    for (x, z) in [(-0.62f32, -0.20f32), (0.62, -0.20), (-0.62, 0.20), (0.62, 0.20)] {
        let mut ram = Mesh::new();
        let metal = Skin::Bright(shiny, turned);
        barrel([0.10, 0.085], [0.30, 0.085], 12, metal, &mut ram);
        ring(0.30, 0.0, 0.085, 12, color([60, 64, 76]), &mut ram);
        barrel([0.30, 0.045], [foot(x), 0.045], 10, metal, &mut ram);
        out.extend(solid::place(&ram, [1.0; 3], [0.0; 3], [x, 0.0, z]));
    }
    // And what's on them.
    let tip = ((right - left) / 1.5).atan();
    let face_of = textured(windowed).unlit();
    let m = cube([-0.75, 0.0, -0.13], [0.75, 1.1, 0.13], |s| Some(if s == Side::Front { face_of } else if s == Side::Back { color([150, 148, 144]) } else { color([190, 188, 182]) }), false);
    out.extend(solid::place(&m, [1.0; 3], [0.0, 0.0, tip], [0.0, foot(0.0), 0.0]));
}

// --- The toaster ----------------------------------------------------------------------------------------------------------------------

fn toast_side(_: &Ctx, [end, turn]: [i32; 2], u: f32, v: f32, p: V3) -> Rgb {
    // Bent a little at its edges, so that what it shows of the room goes with that.
    let bent = |k: f32| (k - 0.5) * (1.0 + 2.6 * (k - 0.5).abs().powi(3) * 8.0);
    let a = bent(u) * 0.9 + turn as f32 / 1000.0 + end as f32 * PI / 2.0;
    if end % 2 == 0 && (p[1] - 0.30).abs() < 0.014 {
        return [26, 26, 32];
    }
    // The room, lying down: its floor, where that ends, and its curtain, which goes by as it's turned.
    chrome(0.08 + 0.84 * v.powf(0.8) + 0.055 * (a * 5.0).sin() * v + 0.03 * a.sin())
}

fn toaster(secs: f32, yours: bool, turned: i32, out: &mut Mesh) {
    let side = |end: i32| textured(toast_side).with([end, turned]).unlit();
    out.extend(cube([-0.86, 0.10, -0.44], [0.86, 1.02, 0.44], |s| {
        Some(match s {
            Side::Front => side(0),
            Side::Right => side(1),
            Side::Back => side(2),
            Side::Left => side(3),
            _ => color([206, 214, 226]),
        })
    }, false));
    out.extend(cube([-0.90, 0.0, -0.48], [0.90, 0.12, 0.48], all(color([30, 28, 34])), false));
    // Rounded off along its top, as near as makes no difference.
    for z in [-1.0f32, 1.0] {
        let ([a, b], n) = ([[1.02f32, z * 0.44], [1.10, z * 0.34]], [0.0, 0.8, z * 0.7]);
        let (l, r) = if z < 0.0 { (-0.86, 0.86) } else { (0.86, -0.86) };
        out.push(quad([[l, a[0], a[1]], [r, a[0], a[1]], [r, b[0], b[1]], [l, b[0], b[1]]], n, [236, 242, 250]));
    }
    for x in [-1.0f32, 1.0] {
        out.push(quad([[x * 0.86, 1.02, -0.44], [x * 0.86, 1.10, -0.34], [x * 0.86, 1.10, 0.34], [x * 0.86, 1.02, 0.44]], [x, 0.0, 0.0], [160, 170, 188]));
    }
    ring_top(out);
    // Its slice: every four seconds, whether anybody put one in.
    let into = secs.rem_euclid(4.0) - 1.2;
    let up = if (0.0..1.5).contains(&into) { hop(span(into, 0.0, 1.1)) * 0.86 + 0.30 * smooth(span(into, 0.0, 0.2)) * (1.0 - smooth(span(into, 1.1, 0.4))) } else { 0.0 };
    let crumb: solid::Tex = |_, [gold, turn], u, v, _| {
        if gold > 0 {
            return golden(0.5 + 0.5 * ((u + v) * 4.0 + turn as f32 / 500.0).sin());
        }
        let hole = chance((u * 24.0) as u32 * 57 + (v * 24.0) as u32, 3) > 0.8;
        if hole { [222, 192, 142] } else { [240, 216, 170] }
    };
    let crust = if yours { [214, 146, 34] } else { [168, 104, 52] };
    let m = textured(crumb).with([yours.into(), turned]);
    let m = if yours { m.unlit() } else { m };
    let low = 0.32 + up;
    out.extend(cube([-0.44, low, -0.20], [0.44, low + 0.66, -0.06], |s| Some(if matches!(s, Side::Front | Side::Back) { m } else { color(crust) }), false));
    out.extend(cube([-0.50, low + 0.56, -0.20], [0.50, low + 0.84, -0.06], |s| Some(if matches!(s, Side::Front | Side::Back) { m } else { color(crust) }), false));
    // The lever goes with it.
    let lever = 0.42 + (up * 1.6).min(0.40);
    out.extend(cube([0.86, lever, -0.12], [1.02, lever + 0.08, 0.12], all(color(INK)), false));
}

/// The top of it, round its two slots.
fn ring_top(out: &mut Mesh) {
    let y = 1.10;
    let flat = |x0: f32, z0: f32, x1: f32, z1: f32, y: f32, c: Rgb| quad([[x0, y, z0], [x1, y, z0], [x1, y, z1], [x0, y, z1]], [0.0, 1.0, 0.0], c);
    out.push(flat(-0.86, -0.34, 0.86, 0.34, y, [222, 230, 242]));
    for z in [-0.23f32, 0.03] {
        out.push(flat(-0.60, z, 0.60, z + 0.20, y + 0.004, [18, 14, 16]));
        out.push(flat(-0.56, z + 0.03, 0.56, z + 0.17, y + 0.006, [130, 36, 14]));
    }
}
