//! The city far off on the other side of the park from Earth, past the rim: what tells you, from the park, that the Moon's lived
//! on, and how big it all is. It starts a few hundred metres past the rim and goes on for kilometres, out past both sides of every
//! picture: sheds and low blocks nearest, then a wall of towers, then more city behind that as far as can be seen, its tops a ragged
//! line against the black. Ordinary buildings, boxes and boxes stepped back as they rise, put up by whoever got here first and by
//! everyone since:
//!
//! - **The settlers'**, west: the first city, stone and brick, its windows small and lit warm, stepped back the old way.
//! - **The corporations'**, in the middle: glass, tall and close together, lit floor on floor in cold white; among them the tallest
//!   of all, a kilometre high, with a mast.
//! - **The agency's**, east: concrete and white panels, windows in long ribbons, lit by tubes.
//! - **Homes** everywhere, and **pencil towers** here and there among the rest, thin and very tall, their tops lit in colour; and
//!   **sheds and works** nearest the rim, the elevated line coming out over them toward the park.
//! - **The space elevator**: a tether thick enough to see from here going up out of every picture, lit beacons up it, a ring
//!   station on it, and its anchor, a massive block with four buttresses.
//! - **Big screens** on the broadest fronts, each a mosaic of lit cells as a screen that big is seen from kilometres off, cycling
//!   through the broader world's ads (shops.rs's `ad`), colour bars between.
//!
//! Each side of a building is one face, its windows its texture's (`city_facade`): floors and bays, each window lit or not by a
//! hash, a floor of plant now and then, the lobby lit. The texture lights the wall itself, by the same sums as a lit face (solid.rs's
//! `Rig`), so that the windows can glow whatever the Sun's doing. Seen from too far to make out a window, the windows are what
//! they'd come to together, and further still what the building's would: so they don't sparkle as the camera moves.
//!
//! What moves (`moving`): the searchlights sweeping, the red lights blinking on the tallest, the tether's beacons, a train along the
//! line, a climber going up the tether. All of it's drawn only when a camera's looking that way (`shows`): the camera at his spot
//! never is.

use std::f32::consts::{PI, TAU};
use std::sync::LazyLock;

use pms_draw::solid::{Ctx, Fixed, Mesh, Rgb, V3, add, all, color, cube, dot, ease, noise, textured};
use super::brands::Wall;
use super::park::{beam, face, quad};
use super::data::{self, Style};
use super::rig::{Xf, put};

/// The colours of what isn't a building's face: concrete, warmer, pale, undersides, the ground, roofs; the screens' cells' light,
/// the decks' bands, the searchlights, the red lights, the tether's pale stripe.
const CONCRETE: Rgb = [58, 56, 60];
const WARM_CONCRETE: Rgb = [96, 88, 80];
const PALE: Rgb = [112, 110, 116];
const UNDER: Rgb = [36, 36, 42];
const GROUND: Rgb = [92, 92, 102];
const ROOF: Rgb = [74, 74, 80];
const WINDOW: Rgb = [255, 236, 190];
const COLD: Rgb = [170, 214, 255];
const BAND: Rgb = [255, 196, 110];
const VIOLET: Rgb = [176, 150, 255];
const RED: Rgb = [255, 56, 46];
const STRIPE: Rgb = [210, 214, 226];
/// The colours pencil towers' and the tallest's tops are lit in.
const CROWNS: [Rgb; 5] = [[255, 70, 190], [70, 220, 255], [255, 190, 70], [235, 240, 255], [150, 110, 255]];

/// The tallest building, where it stands; and the tether.
const TALLEST: V3 = [360.0, 0.0, -2900.0];
const TETHER: V3 = [-780.0, 0.0, -3450.0];
/// How high the tether goes: under the far plane's twenty kilometres (gpu.rs), and out of most pictures' tops long before.
const TETHER_TOP: f32 = 8600.0;
/// Its half width: wide enough to be a line of pixels from the park, three and a half kilometres off.
const TETHER_HALF: f32 = 14.0;
/// The elevated line: from near the rim to the city, how high its deck is.
const LINE_FROM: V3 = [-160.0, 0.0, -820.0];
const LINE_TO: V3 = [-420.0, 0.0, -2500.0];
const LINE_UP: f32 = 46.0;
/// Where the city begins and ends, away from the park; and how far out to each side it goes, at its far end (`assets/skate/city.toml`).
fn city_near() -> f32 {
    data::city().layout.near
}

fn city_far() -> f32 {
    data::city().layout.far
}

fn city_widest() -> f32 {
    data::city().layout.widest
}

/// How far the ground's gone down at (`x`, `z`), the Moon round: nothing out to about where the horizon is from the park (and its
/// own ground goes), then as the Moon's 1737 kilometres round have it, so that the furthest of the city stands up from past the
/// horizon, its feet hidden, as a city a dozen kilometres off would.
fn sink(x: f32, z: f32) -> f32 {
    const ROUND_FROM: f32 = 3400.0;
    const MOON: f32 = 1_737_400.0;
    let past = ((x * x + z * z).sqrt() - ROUND_FROM).max(0.0);
    past * past / (2.0 * MOON)
}

/// A whole number from `k`, 0 to 999, the same every time.
fn h(k: &[i64]) -> f32 {
    (super::super::hash(k) % 1000) as f32
}

// --- The faces' windows -------------------------------------------------------------------------------------------------------

/// How a building's faces are made, by style (`assets/skate/city.toml`): the settlers' stone and brick; the corporations' blue glass
/// and silver; the agency's concrete with ribbon windows and its white panels; sheds and works, few windows and high; and homes.
fn styles() -> &'static [Style] {
    &data::city().styles
}

/// How the city's glass and what's round a building are made (`assets/skate/city.toml`).
fn panes() -> &'static data::Glass {
    &data::city().glass
}
const SETTLERS: [u8; 2] = [0, 1];
const GLASS: [u8; 2] = [2, 3];
const SHEDS: u8 = 6;
const HOMES: u8 = 7;

/// How far one pixel of the card's picture is across, a metre off (its 640 across some 66 degrees): a window that's less than a
/// pixel or two is drawn as what its windows come to.
const PIXEL: f32 = 0.0018;
/// What a lit window's light is on the whole, of its brightest (each is between 0.55 and 1 of it).
const MEAN: f32 = 0.775;
/// How much of a floor's windows are lit where its office is in, and where it's out.
const IN: f32 = 0.85;
const OUT: f32 = 0.06;

/// What a building's windows come to, `lit` of its floors in: each in or out (`IN`, `OUT`).
fn share(lit: f32) -> f32 {
    lit * IN + (1.0 - lit) * OUT
}

/// A face's numbers: its style, which way it faces (of 1024 round from +z, toward the park, to +x), how much of the building's lit
/// (0 to 15), how tall the city's about there (in fours of metres, to 2 km), and its building's number.
fn facade_param(style: u8, facing: i32, lit: u8, tall: f32, seed: i32) -> [i32; 2] {
    let tall = ((tall / 4.0).round() as i32).clamp(0, 511);
    [i32::from(style) | facing << 3 | i32::from(lit) << 13 | tall << 17, seed]
}

/// A building's face, a set's: what its wall and its windows come to from far off (`facade`).
pub(crate) fn city_facade(ctx: &Ctx, param: [i32; 2], _: f32, _: f32, o: V3) -> Rgb {
    facade(ctx, param, o, false)
}

/// A building's face, the card's: its windows, where they're big enough to make out.
pub(crate) fn city_facade_fine(ctx: &Ctx, param: [i32; 2], _: f32, _: f32, o: V3) -> Rgb {
    facade(ctx, param, o, true)
}

/// A face of each style, way and share of it lit, as it's lit (`Lit`), under the light it was worked out for: a city's thousands of
/// faces are each lit the one way all over, so it's worked out once a picture, not at every pixel.
struct Far {
    light: [f32; 9],
    known: [Option<Lit>; 512],
    looks: [Option<[f32; 3]>; 512],
    ground: Option<[f32; 3]>,
}

thread_local! {
    static FAR_OFF: std::cell::RefCell<Far> = const { std::cell::RefCell::new(Far { light: [f32::NAN; 9], known: [None; 512], looks: [None; 512], ground: None }) };
}

/// What's kept for `ctx`'s light (`Far`), `work` with it.
fn kept<T>(ctx: &Ctx, work: impl FnOnce(&mut Far) -> T) -> Option<T> {
    let l = ctx.light.filter(|_| ctx.probe.is_none())?;
    let key = [l.ambient, l.sun.0[0], l.sun.0[1], l.sun.0[2], l.sun.1, l.earth.0[0], l.earth.0[1], l.earth.0[2], l.earth.1];
    Some(FAR_OFF.with_borrow_mut(|f| {
        if f.light != key {
            *f = Far { light: key, known: [None; 512], looks: [None; 512], ground: None };
        }
        work(f)
    }))
}

/// A face as it's lit: kept for its light where it faces one of the four ways (all the city's do).
fn far(ctx: &Ctx, p: i32) -> Lit {
    let k = ((p & 7) | ((p >> 11) & 3) << 3 | ((p >> 13) & 15) << 5) as usize;
    let known = if (p >> 3) & 255 == 0 { kept(ctx, |f| *f.known[k].get_or_insert_with(|| Lit::of(ctx, p))) } else { None };
    known.unwrap_or_else(|| Lit::of(ctx, p))
}

/// What a face that's lit as `far` has it looks from far off (`Lit::far`), kept the same way: what's seen in the city's glass.
fn far_look(ctx: &Ctx, p: i32) -> [f32; 3] {
    let k = ((p & 7) | ((p >> 11) & 3) << 3 | ((p >> 13) & 15) << 5) as usize;
    let known = if (p >> 3) & 255 == 0 { kept(ctx, |f| *f.looks[k].get_or_insert_with(|| Lit::of(ctx, p).far())) } else { None };
    known.unwrap_or_else(|| Lit::of(ctx, p).far())
}

/// The light on the ground, kept as `far` keeps a face's.
fn ground_lit(ctx: &Ctx, rig: &pms_draw::solid::Rig) -> [f32; 3] {
    kept(ctx, |f| *f.ground.get_or_insert_with(|| rig.at([0.0, 1.0, 0.0]))).unwrap_or_else(|| rig.at([0.0, 1.0, 0.0]))
}

/// A face as it's lit: its style, which way it faces, how much of it's lit; its wall and its glass as the light has them, and as
/// they are in the shade of what's round it (all but the Sun's); how much of the Sun's on it; and how much its windows glow: all of
/// it at night, and little by day, when it's the Sun on the wall (its share of the light's under half of it then, the rest all round).
#[derive(Clone, Copy)]
struct Lit {
    st: usize,
    n: V3,
    lit: f32,
    wall: [f32; 3],
    glass: [f32; 3],
    wall_shade: [f32; 3],
    glass_shade: [f32; 3],
    sun: f32,
    glow: f32,
}

impl Lit {
    fn of(ctx: &Ctx, p: i32) -> Lit {
        let st = (p & 7) as usize;
        let a = ((p >> 3) & 1023) as f32 * (TAU / 1024.0);
        let rig = pms_draw::solid::rig(0.0, ctx);
        let n = [a.sin(), 0.0, a.cos()];
        let light = rig.at(n);
        let sun = rig.keys[0].1 * dot(n, rig.keys[0].0).max(0.0);
        let by = |c: Rgb, k: f32| [f32::from(c[0]) * (light[0] - k), f32::from(c[1]) * (light[1] - k), f32::from(c[2]) * (light[2] - k)];
        let s = &styles()[st];
        Lit { st, n, lit: 0.06 + 0.035 * ((p >> 13) & 15) as f32, wall: by(s.wall, 0.0), glass: by(s.glass, 0.0), wall_shade: by(s.wall, sun), glass_shade: by(s.glass, sun), sun, glow: 1.0 - 0.85 * (rig.keys[0].1 * 2.5).clamp(0.0, 1.0) }
    }

    /// What it comes to from far off, wall and windows together, its windows' share lit as its building's is.
    fn far(&self) -> [f32; 3] {
        let s = &styles()[self.st];
        blend(self.wall, add3(self.glass, scale3(glow(s), share(self.lit) * MEAN * self.glow)), s.across * s.up)
    }
}

fn glow(s: &Style) -> [f32; 3] {
    s.glow.map(f32::from)
}

/// Earth's and the Sun's radius in the sky (radians); Earth's lit side as it looks, all of it lit.
const EARTH_R: f32 = 0.0166;
const SUN_R: f32 = 0.0047;
const EARTH_SEEN: [f32; 3] = [120.0, 150.0, 205.0];

/// A building's glass's tint, of its style's (`TINTS`), or none.
fn tint(st: usize, seed: i32) -> [f32; 3] {
    let tints = &styles()[st].tints;
    if tints.is_empty() { [1.0; 3] } else { tints[(noise(&[i64::from(seed), 0, 0, 79]) & 3) as usize] }
}

/// How light a building's wall is, of its style's: no two of the same quarry, the same kiln.
fn bright(seed: i32) -> f32 {
    0.88 + 0.24 * noise(&[i64::from(seed), 0, 0, 78]) as f32 / 255.0
}

/// Who's in the square of the city over (`x`, `z`), round a building of style `own` where it's about `tall`: how tall, their style
/// and how much of theirs is lit; nobody where it's a street or a square, or past the city's near edge. Made up as the city's own lots
/// are (`lot`): as often of the same style as not, else one of their side of the city's (`style_at`).
/// Here how tall theirs is, and the square: the rest (`neighbours_style`, and how much of theirs is lit) is worked out only where
/// they're in the way.
fn neighbours_height(x: f32, z: f32, tall: f32) -> Option<(f32, [i64; 2])> {
    if z > -city_near() {
        return None;
    }
    let (i, j) = (i64::from(down(x / panes().cell)), i64::from(down(z / panes().cell)));
    if noise(&[i, j, 0, 82]) < 64 {
        return None;
    }
    let r = noise(&[i, j, 0, 81]) as f32 / 255.0;
    Some((tall * (0.3 + 1.1 * r * r), [i, j]))
}

fn neighbours_style(x: f32, [i, j]: [i64; 2], own: usize) -> usize {
    if noise(&[i, j, 0, 83]) < 128 { own } else { usize::from(data::city().district(x)[noise(&[i, j, 0, 84]) as usize & 3]) }
}

/// How much of the Sun what's round a building of style `st` takes off its face at `o` (its foot at `base`): 1 where the building
/// the Sun's way stands high enough to shade it there, as softly as `soft` metres.
fn shaded(f: &Lit, sun: V3, o: V3, base: f32, tall: f32, soft: f32) -> f32 {
    let level = (sun[0] * sun[0] + sun[2] * sun[2]).sqrt();
    if f.sun <= 0.0 || level < 0.05 {
        return 0.0;
    }
    let Some((high, _)) = neighbours_height(o[0] + sun[0] / level * panes().shade_from, o[2] + sun[2] / level * panes().shade_from, tall) else { return 0.0 };
    let top = base + high - panes().shade_from * sun[1] / level;
    ((top - o[1]) / soft + 0.5).clamp(0.0, 1.0)
}

/// What's seen in a face's glass at `o` from the eye's way `v`, the glass facing `n`, as blurred as `blur` (radians): the building
/// across from it, if there's one in the way, its windows and wall where it's seen in a pane (`pane`), else as it looks from far off;
/// or under the horizon the ground; or Earth, the Sun, the black of the sky.
#[allow(clippy::too_many_arguments)]
fn seen_in(ctx: &Ctx, rig: &pms_draw::solid::Rig, v: V3, n: V3, o: V3, base: f32, tall: f32, st: usize, blur: f32, pane: bool) -> [f32; 3] {
    let vn = dot(v, n);
    let r = [v[0] - 2.0 * vn * n[0], v[1] - 2.0 * vn * n[1], v[2] - 2.0 * vn * n[2]];
    let level = (r[0] * r[0] + r[2] * r[2]).sqrt();
    for away in panes().seen_in.into_iter().filter(|_| level > 0.05) {
        let (x, z) = (o[0] + r[0] / level * away, o[2] + r[2] / level * away);
        let y = o[1] + r[1] / level * away;
        if let Some((high, cell)) = neighbours_height(x, z, tall)
            && y < base + high
        {
            let (their, lit) = (neighbours_style(x, cell, st), (noise(&[cell[0], cell[1], 0, 85]) & 15) as i32);
            // Their face that's toward this one: of the four ways, the nearest to back along what's seen.
            let facing = if r[2].abs() > r[0].abs() { if r[2] < 0.0 { 0 } else { 512 } } else if r[0] < 0.0 { 256 } else { 768 };
            if !pane {
                return far_look(ctx, their as i32 | facing << 3 | lit << 13);
            }
            let f = far(ctx, their as i32 | facing << 3 | lit << 13);
            // Where on it: its floor and its bay, a window or its wall, the window lit or not.
            let s = &styles()[their];
            let (fi, fj) = ((y - base) / s.floor, (x * f.n[2] - z * f.n[0]) / s.bay);
            let (i, j) = (down(fi), down(fj));
            let (ui, uj) = (fi - i as f32, fj - j as f32);
            if (uj - 0.5).abs() >= s.across * 0.5 || (ui - 0.55).abs() >= s.up * 0.5 {
                return f.wall;
            }
            let who = noise(&[i64::from(down(x / panes().cell)), i64::from(down(z / panes().cell)), 0, 86]) as i32;
            let on = noise(&[i64::from(who), i64::from(i), i64::from(j), 72]) as f32 / 255.0 < f.lit;
            return add3(f.glass, scale3(glow(s), if on { MEAN * f.glow } else { 0.0 }));
        }
    }
    let mut c = [0.0f32; 3];
    if r[1] < 0.0 {
        c = scale3(mul3(GROUND.map(f32::from), ground_lit(ctx, rig)), 1.0 / 255.0 * (-r[1] / 0.02).min(1.0));
    }
    let lobe = |d: V3, rad: f32, k: f32| {
        let w = rad * rad + blur * blur;
        gleam(-2.0 * (1.0 - dot(r, d)) / w, k * rad * rad / w)
    };
    let earth = lobe(rig.keys[1].0, EARTH_R, rig.keys[1].1 / 0.42);
    // The Sun as bright as it is: what it gives a face square to it, all of it in so small a piece of the sky.
    let sun = lobe(rig.keys[0].0, SUN_R, rig.keys[0].1 * 255.0 / (SUN_R * SUN_R));
    [c[0] + EARTH_SEEN[0] * earth + sun, c[1] + EARTH_SEEN[1] * earth + sun, c[2] + EARTH_SEEN[2] * earth + sun]
}

/// The Sun in brushed metal facing `n`, seen from the eye's way `v`: a broad sheen where it's near where the Sun would be seen in it.
fn sheen(rig: &pms_draw::solid::Rig, v: V3, n: V3) -> f32 {
    let vn = dot(v, n);
    let r = [v[0] - 2.0 * vn * n[0], v[1] - 2.0 * vn * n[1], v[2] - 2.0 * vn * n[2]];
    let w = panes().brushed * panes().brushed;
    gleam(-2.0 * (1.0 - dot(r, rig.keys[0].0)) / w, rig.keys[0].1 * 255.0 * panes().sheen / w)
}

/// `x` rounded down, as `floor` would, which without SSE 4.1 is a call into the C runtime, and the city's faces do it at every pixel.
fn down(x: f32) -> i32 {
    let t = x as i32;
    if (t as f32) > x { t - 1 } else { t }
}

/// `k` times e to the `e`: nothing where that's nothing to see (where it isn't looked at, or there's none of it), without working
/// out the power, which most of the city's pixels would.
fn gleam(e: f32, k: f32) -> f32 {
    if k <= 0.0 || e < -16.0 { 0.0 } else { e.exp() * k }
}

/// How much glass that reflects `f0` square on reflects, seen `cos` from square on.
fn fresnel(f0: f32, cos: f32) -> f32 {
    f0 + (1.0 - f0) * (1.0 - cos).max(0.0).powi(5)
}

fn facade(ctx: &Ctx, [p, seed]: [i32; 2], o: V3, fine: bool) -> Rgb {
    let f = far(ctx, p);
    let (st, n) = (&styles()[f.st], f.n);
    let (b, tn) = (bright(seed), tint(f.st, seed));
    let cover = st.across * st.up;
    if !fine {
        return rgb(blend(scale3(f.wall, b), add3(mul3(f.glass, tn), scale3(glow(st), share(f.lit) * MEAN * f.glow)), cover));
    }
    // How big a pixel is there, across the face and up it.
    let d = [o[0] - ctx.eye[0], o[1] - ctx.eye[1], o[2] - ctx.eye[2]];
    let dist = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1.0);
    let v = scale3(d, 1.0 / dist);
    let cos = dot(n, v).abs();
    let facing = cos.max(0.2);
    let (across, up) = (PIXEL * dist / facing, PIXEL * dist);
    // In the shade of what's round it, the Sun's way, or not.
    let rig = pms_draw::solid::rig(0.0, ctx);
    let (base, tall) = (-sink(o[0], o[2]), ((p >> 17) & 511) as f32 * 4.0);
    let shade = shaded(&f, rig.keys[0].0, o, base, tall, up.max(2.0));
    // Down in the streets less of the sky's and the ground's light reaches it, the buildings across taking it.
    let canyon = panes().canyon + (1.0 - panes().canyon) * ease((o[1] - base) / (0.6 * tall + 10.0));
    let lit = |all: [f32; 3], shaded: [f32; 3]| add3(scale3(shaded, canyon), scale3([all[0] - shaded[0], all[1] - shaded[1], all[2] - shaded[2]], 1.0 - shade));
    let wall = scale3(lit(f.wall, f.wall_shade), b);
    let glass = mul3(lit(f.glass, f.glass_shade), tn);
    // What its glass and its metal show, blurred as its panes are tipped this way and that.
    let seen = mul3(seen_in(ctx, &rig, v, n, o, base, tall, f.st, panes().tilt, false), tn);
    let metal = if styles()[f.st].metal > 0.0 { scale3(add3(seen, [sheen(&rig, v, n); 3]), styles()[f.st].metal) } else { [0.0; 3] };
    // What's seen in the glass over its own colour; and of the light inside, what it doesn't reflect.
    let k = fresnel(styles()[f.st].mirror, cos);
    let shown = add3(scale3(seen, cover * k), scale3(metal, 1.0 - cover));
    let windows_at = |lit: f32| add3(glass, scale3(glow(st), lit * MEAN * f.glow * (1.0 - k)));
    let far_off = add3(blend(wall, windows_at(share(f.lit)), cover), shown);
    let groups = ease((f32::max(across / (4.0 * st.bay), up / (2.0 * st.floor)) - 0.5) / 1.0);
    if groups >= 1.0 {
        return rgb(far_off);
    }
    let s = o[0] * n[2] - o[2] * n[0];
    let (fi, fj) = (o[1] / st.floor, s / st.bay);
    let (i, j) = (down(fi), down(fj));
    let (ui, uj) = (fi - i as f32, fj - j as f32);
    let hash = |a: i32, b: i32, k: i64| noise(&[i64::from(seed), i64::from(a), i64::from(b), k]) as f32 / 255.0;
    // Its offices, two floors by four bays each, in or out.
    let group = if hash(i.div_euclid(2), j.div_euclid(4), 71) < f.lit { IN } else { OUT };
    let plant = st.floor < 8.0 && (i + seed.rem_euclid(7)).rem_euclid(18) == 17;
    let lobby = i == 0;
    let mid = if plant { add3(wall, metal) } else { add3(blend(wall, windows_at(if lobby { 0.95 / MEAN } else { group }), cover), shown) };
    let windows = ease((f32::max(across / st.bay, up / st.floor) - 0.3) / 0.7);
    let exact = if windows >= 1.0 {
        mid
    } else if plant || (uj - 0.5).abs() >= st.across * 0.5 || (ui - 0.55).abs() >= if lobby { 0.4 } else { st.up * 0.5 } {
        // Its wall, each panel a little lighter or darker than the next.
        add3(scale3(wall, 0.95 + 0.1 * hash(i, j.div_euclid(2), 77)), metal)
    } else {
        // A pane: what's behind it (a dark room, a room, blinds down), its light if it's lit, and what's seen in it, the pane tipped.
        let behind = [0.55, 1.0, 1.7][(hash(i, j, 74) * 2.99) as usize];
        let lit = if lobby || hash(i, j, 72) < group { (0.55 + 0.45 * hash(i, j, 73)) * f.glow } else { 0.0 };
        let t = [n[2], 0.0, -n[0]];
        let (dx, dy) = ((hash(i, j, 75) - 0.5) * 2.0 * panes().tilt, (hash(i, j, 76) - 0.5) * 2.0 * panes().tilt);
        let tipped = norm3([n[0] + t[0] * dx, dy, n[2] + t[2] * dx]);
        let pane = mul3(seen_in(ctx, &rig, v, tipped, o, base, tall, f.st, 0.002, true), tn);
        add3(add3(scale3(glass, behind), scale3(glow(st), lit * (1.0 - k))), scale3(pane, k))
    };
    rgb(blend(blend(exact, mid, windows), far_off, groups))
}

fn add3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn mul3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] * b[0], a[1] * b[1], a[2] * b[2]]
}

fn scale3(a: [f32; 3], k: f32) -> [f32; 3] {
    a.map(|c| c * k)
}

fn norm3(a: [f32; 3]) -> [f32; 3] {
    scale3(a, 1.0 / dot(a, a).sqrt())
}

/// `a`, and `b` over `k` of it.
fn blend(a: [f32; 3], b: [f32; 3], k: f32) -> [f32; 3] {
    [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k, a[2] + (b[2] - a[2]) * k]
}

fn rgb(c: [f32; 3]) -> Rgb {
    c.map(|v| v.clamp(0.0, 255.0) as u8)
}

// --- The buildings ----------------------------------------------------------------------------------------------------------

/// What's on a building's roof: nothing but its parapet; a plant room; a mast; or its top lit round in a colour.
#[derive(Clone, Copy, PartialEq)]
enum Crown {
    Flat,
    Plant,
    Mast,
    Band(Rgb),
}

/// A building: its middle at the ground (x, z), and how high the ground is there (`sink`); its tiers from the ground up, each its half
/// width across x, its half depth along z and the height it goes up to over its foot; its faces' style; how much of it's lit at night
/// (0 to 15); its roof; its number.
struct Building {
    at: [f32; 2],
    y: f32,
    tiers: Vec<[f32; 3]>,
    style: u8,
    lit: u8,
    crown: Crown,
    seed: i32,
}

impl Building {
    /// How tall it is, over its foot.
    fn high(&self) -> f32 {
        self.tiers.last().map_or(0.0, |t| t[2])
    }

    /// How high its top is.
    fn top(&self) -> f32 {
        self.y + self.high()
    }
}

/// A bridge between two towers, high up: from one's face to the other's (a little into each), its floor's height, half its width.
struct Bridge {
    from: [f32; 2],
    to: [f32; 2],
    y: f32,
    half: f32,
    style: u8,
    seed: i32,
}


/// How tall the city is about (`x`, `z`): low near the rim, and taller the further, and toward each cluster's middle.
fn tall_at(x: f32, z: f32) -> f32 {
    let d = -z;
    let base = if d < 1500.0 { 14.0 + 18.0 * (d - city_near()) / (1500.0 - city_near()) } else { 40.0 + 30.0 * ((d - 1500.0) / (city_far() - 1500.0)).min(1.0) };
    base + data::city().clusters.iter().map(|c| c.peak * (-1.6 * ((x - c.at[0]).powi(2) + (z - c.at[1]).powi(2)) / (c.reach * c.reach)).exp()).sum::<f32>()
}

/// Whose a building at (`x`, `z`) is, by its style: sheds, homes and brick nearest the rim; then west the settlers', the middle the
/// corporations', east the agency's, the borders between them ragged; homes among all of them, and more of them far off.
fn style_at(x: f32, z: f32, k: i64) -> u8 {
    let r = h(&[k, 21]);
    if z > -1500.0 {
        return if r < 420.0 { SHEDS } else if r < 780.0 { HOMES } else { 1 };
    }
    if z < -4500.0 && r < 220.0 {
        return HOMES;
    }
    let w = x + (h(&[(x / 600.0).floor() as i64, (z / 600.0).floor() as i64, 22]) - 500.0) * 0.8;
    if w < -1100.0 {
        if r < 480.0 { 0 } else if r < 820.0 { 1 } else { HOMES }
    } else if w < 1100.0 {
        if r < 430.0 { 2 } else if r < 780.0 { 3 } else if r < 900.0 { 5 } else { HOMES }
    } else if r < 520.0 {
        4
    } else if r < 860.0 {
        5
    } else {
        2
    }
}

/// Whether there's to be nothing built at (`x`, `z`), `r` round: on the elevated line, round the tether's anchor and the tallest.
fn kept_clear(x: f32, z: f32, r: f32) -> bool {
    let (a, b) = ([LINE_FROM[0], LINE_FROM[2]], [LINE_TO[0], LINE_TO[2]]);
    let ab = [b[0] - a[0], b[1] - a[1]];
    let t = (((x - a[0]) * ab[0] + (z - a[1]) * ab[1]) / (ab[0] * ab[0] + ab[1] * ab[1])).clamp(0.0, 1.0);
    let off = (x - a[0] - ab[0] * t).hypot(z - a[1] - ab[1] * t);
    off < 30.0 + r
        || (x - TETHER[0]).hypot(z - TETHER[2]) < 380.0 + r
        || (x - TALLEST[0]).hypot(z - TALLEST[2]) < 150.0 + r
        || data::city().supertalls.iter().any(|t| (x - t.at[0]).hypot(z - t.at[1]) < 110.0 + r)
}

/// A supertall `high` tall at (`x`, `z`): on a plaza's podium, stepped in three times on the way up, its narrow side some 80 metres
/// across at a kilometre; a mast on it or its top lit round.
fn supertall(x: f32, z: f32, high: f32, style: u8, k: i64) -> Building {
    let narrow = 0.04 * high * (0.9 + 0.2 * h(&[k, 60]) / 1000.0);
    let broad = narrow * (1.0 + 0.3 * h(&[k, 61]) / 1000.0);
    let mut tiers = vec![[broad * 1.8, narrow * 1.8, 30.0]];
    for (s, upto) in [(1.0f32, 0.45f32), (0.84, 0.72), (0.68, 0.9), (0.5, 1.0)] {
        tiers.push([broad * s, narrow * s, high * upto]);
    }
    let crown = if h(&[k, 62]) < 600.0 { Crown::Mast } else { Crown::Band(CROWNS[(h(&[k, 63]) as usize) % CROWNS.len()]) };
    Building { at: [x, z], y: -sink(x, z), tiers, style, lit: 12, crown, seed: k as i32 }
}

/// The city laid out: its buildings, and its ground, each piece of ground (x from, z from, x to, z to) with how many buildings there
/// are before it, so that it's put with those on it: a run of faces that's all near together is passed over together (`Fixed`).
struct Laid {
    buildings: Vec<Building>,
    ground: Vec<(usize, [f32; 4])>,
    bridges: Vec<Bridge>,
}

/// The buildings: the tallest, then block after block from near the rim out to the far end, wider further off as the picture is.
fn buildings() -> &'static [Building] {
    &LAID.buildings
}

static LAID: LazyLock<Laid> = LazyLock::new(|| {
    // The ground from the far Moon's (park.rs's) to the first row, and past the last, in pieces.
    let strip = |z0: f32, z1: f32, at: usize, ground: &mut Vec<(usize, [f32; 4])>| {
        for k in 0..8 {
            let w = (city_widest() + 600.0) / 4.0;
            ground.push((at, [-city_widest() - 600.0 + k as f32 * w, z0, -city_widest() - 600.0 + (k + 1) as f32 * w, z1]));
        }
    };
    let mut ground = Vec::new();
    strip(-480.0, -city_near(), 1, &mut ground);
    let mut out = vec![Building { at: [TALLEST[0], TALLEST[2]], y: 0.0, tiers: vec![[110.0, 110.0, 34.0], [46.0, 46.0, 560.0], [38.0, 38.0, 900.0], [30.0, 30.0, 1160.0], [21.0, 21.0, 1300.0]], style: 3, lit: 13, crown: Crown::Mast, seed: 1 }];
    for (i, &data::Supertall { at: [x, z], high, style }) in data::city().supertalls.iter().enumerate() {
        out.push(supertall(x, z, high, style, 9000 + i as i64));
    }
    let mut bridges = Vec::new();
    let mut z = -city_near();
    let mut row = 0i64;
    while z > -city_far() {
        let (wide, deep) = if z > -1600.0 { (140.0, 90.0) } else if z > -4200.0 { (140.0, 120.0) } else if z > -8000.0 { (160.0, 140.0) } else { (200.0, 180.0) };
        let span = (2400.0 + (-z - city_near()) * 0.45).min(city_widest());
        let mut x = -span + (h(&[row, 11]) / 1000.0) * wide;
        // Out to the side of the row, either side, as far as the ground goes.
        ground.push((out.len(), [-city_widest() - 600.0, z, x - wide / 2.0, z - deep]));
        let mut col = 0i64;
        while x < span {
            let k = row * 1000 + col;
            ground.push((out.len(), [x - wide / 2.0, z, x + wide / 2.0, z - deep]));
            // Now and then a block left open: a square, a yard, a park.
            if h(&[k, 12]) > 70.0 {
                city_block(x, z - deep / 2.0, wide - 24.0, deep - 24.0, k, &mut out, &mut bridges);
            }
            x += wide;
            col += 1;
        }
        ground.push((out.len(), [x - wide / 2.0, z, city_widest() + 600.0, z - deep]));
        z -= deep;
        row += 1;
    }
    strip(z, -city_far() - 600.0, out.len(), &mut ground);
    // Past two and a half kilometres, what no camera over the park can see any of over the nearer ones, a box: the tower's shaft as
    // tall as it goes. From the park nearly all of the city out there is behind what's nearer (a thousandth of a picture or so of it
    // shows), and as it's built it'd be eight times the faces on the graphics card; but from the fly cam it's all there.
    let seen = seen_from_park(&out);
    for (b, seen) in out.iter_mut().zip(seen) {
        if !seen && -b.at[1] > data::city().layout.boxes_from {
            let main = if b.tiers.len() > 2 && b.tiers[0][2] <= 34.0 { b.tiers[1] } else { b.tiers[0] };
            b.tiers = vec![[main[0], main[1], b.high()]];
            b.crown = Crown::Flat;
        }
    }
    Laid { buildings: out, ground, bridges }
});


/// Which of `all` some camera over the park can see some of, over the nearer ones (`Skyline`).
fn seen_from_park(all: &[Building]) -> Vec<bool> {
    let card = |b: &Building| {
        let [x, z] = b.at;
        let (hw, hd) = b.tiers.iter().fold((0.0f32, 0.0f32), |(w, d), t| (w.max(t[0]), d.max(t[1])));
        let far = x.hypot(z).max(1.0);
        let t = [-z / far, x / far];
        let half = hw * t[0].abs() + hd * t[1].abs();
        let deep = hw * (x / far).abs() + hd * (z / far).abs();
        ([[x - t[0] * half, z - t[1] * half], [x + t[0] * half, z + t[1] * half]], far - deep, far + deep)
    };
    let mut order: Vec<usize> = (0..all.len()).collect();
    order.sort_by(|&a, &b| card(&all[a]).1.total_cmp(&card(&all[b]).1));
    let mut sky = Skyline::new();
    let mut seen = vec![true; all.len()];
    for k in order {
        let (ends, near, far) = card(&all[k]);
        seen[k] = sky.over(ends, near, far, all[k].top()).is_some();
    }
    seen
}

/// A block's buildings, its middle at (`x`, `z`) and `w` by `d`: in lots some fifty metres across, wider far off, each a building;
/// and between two tall towers of the corporations' side by side, now and then a bridge.
fn city_block(x: f32, z: f32, w: f32, d: f32, k: i64, out: &mut Vec<Building>, bridges: &mut Vec<Bridge>) {
    let tall = tall_at(x, z);
    let r = h(&[k, 31]) as usize;
    let across = if z < -7000.0 { 150.0 } else if z < -3000.0 { if tall > 160.0 { 80.0 } else { 72.0 } } else if tall > 160.0 { 56.0 } else { 48.0 };
    let across = across * (0.8 + 0.4 * (r % 100) as f32 / 100.0);
    let (nx, nz) = (((w / across).round() as usize).max(1), ((d / across).round() as usize).max(1));
    let (lw, ld) = (w / nx as f32, d / nz as f32);
    let first = out.len();
    for i in 0..nx {
        for j in 0..nz {
            let (cx, cz) = (x - w / 2.0 + lw * (i as f32 + 0.5), z - d / 2.0 + ld * (j as f32 + 0.5));
            if !kept_clear(cx, cz, lw.max(ld) / 2.0) {
                lot(cx, cz, lw, ld, tall, k * 16 + i as i64 * 4 + j as i64, out);
            }
        }
    }
    // Two towers of glass side by side across x, both over 250 metres: a bridge between them at about half the lower one's height.
    let towers: Vec<usize> = (first..out.len()).filter(|&i| GLASS.contains(&out[i].style) && out[i].high() > 250.0 && out[i].tiers.len() > 2).collect();
    if let [a, b, ..] = towers[..]
        && h(&[k, 32]) < 450.0
        && (out[a].at[1] - out[b].at[1]).abs() < 1.0
    {
        let (l, r) = if out[a].at[0] < out[b].at[0] { (a, b) } else { (b, a) };
        let (tl, tr) = (out[l].tiers[1], out[r].tiers[1]);
        let y = out[l].y.max(out[r].y) + 0.5 * tl[2].min(tr[2]);
        let half = 4.0 + 3.0 * h(&[k, 33]) / 1000.0;
        if out[r].at[0] - tr[0] - (out[l].at[0] + tl[0]) > 8.0 && half < tl[1].min(tr[1]) - 2.0 {
            bridges.push(Bridge { from: [out[l].at[0] + tl[0] - 1.0, out[l].at[1]], to: [out[r].at[0] - tr[0] + 1.0, out[r].at[1]], y, half, style: out[l].style, seed: out[l].seed });
        }
    }
}

/// A building on a lot at (`x`, `z`), `w` by `d`, where the city's about `tall`. Low ones fill their lots, as a street's buildings do;
/// a tower stands on its, as narrow as towers are: its narrow side some 26 metres across at a hundred metres up, 40 at three hundred,
/// 60 at a thousand, its broad side up to half as much again. None where the Moon's round hides it all from the park.
fn lot(x: f32, z: f32, w: f32, d: f32, tall: f32, k: i64, out: &mut Vec<Building>) {
    let style = style_at(x, z, k);
    let r = h(&[k, 41]) / 1000.0;
    let (hw0, hd0) = (w / 2.0 - 3.0 - 5.0 * h(&[k, 42]) / 1000.0, d / 2.0 - 3.0 - 5.0 * h(&[k, 43]) / 1000.0);
    let lit = match style {
        SHEDS => 1 + (r * 5.0) as u8,
        2 | 3 => 8 + (h(&[k, 44]) / 1000.0 * 8.0) as u8,
        _ => 5 + (h(&[k, 44]) / 1000.0 * 9.0) as u8,
    }
    .min(15);
    let (y, seed) = (-sink(x, z), k as i32);
    let pencil = z < -1600.0 && style != SHEDS && h(&[k, 45]) < 45.0 && tall > 70.0;
    if pencil {
        let high = 280.0 + 420.0 * r;
        let half = 9.0 + 5.0 * h(&[k, 46]) / 1000.0;
        let c = CROWNS[(h(&[k, 47]) as usize) % CROWNS.len()];
        out.push(Building { at: [x, z], y, tiers: vec![[hw0.min(24.0), hd0.min(24.0), 24.0], [half, half, high]], style: if style == 1 { 0 } else { style }, lit, crown: Crown::Band(c), seed });
        return;
    }
    // Most a good deal lower than it's about there, now and then one a good deal taller; the supertalls are the landmarks' own.
    let high = (tall * (0.3 + 1.1 * r * r)).clamp(9.0, 560.0 + 80.0 * h(&[k, 52]) / 1000.0);
    if high < -y + 4.0 {
        return;
    }
    // Half its narrow side and its broad side, were it a tower, its broad side along its lot's longer.
    let narrow = (11.0 + 0.028 * high).min(34.0) * (0.85 + 0.3 * h(&[k, 50]) / 1000.0);
    let broad = narrow * (1.0 + 0.5 * h(&[k, 51]) / 1000.0);
    let (tw, td) = if hw0 >= hd0 { (broad.min(hw0), narrow.min(hd0)) } else { (narrow.min(hw0), broad.min(hd0)) };
    let mut tiers = Vec::new();
    if high > 90.0 && GLASS.contains(&style) {
        // A podium the width of its lot, the tower on it, stepped back once or twice near its top.
        let base = 16.0 + 14.0 * h(&[k, 48]) / 1000.0;
        tiers.push([hw0, hd0, base]);
        tiers.push([tw, td, high * 0.78]);
        if high > 220.0 {
            tiers.push([tw * 0.88, td * 0.88, high * 0.92]);
        }
        tiers.push([tw * 0.74, td * 0.74, high]);
    } else if high > 70.0 && SETTLERS.contains(&style) {
        // Stepped back the old way, a wedding cake, from half as wide again as a tower's.
        let (bw, bd) = ((tw * 1.5).min(hw0), (td * 1.5).min(hd0));
        for (k, (s, upto)) in [(1.0f32, 0.42f32), (0.82, 0.68), (0.64, 0.88), (0.44, 1.0)].into_iter().enumerate() {
            if k < 3 || high > 120.0 {
                tiers.push([bw * s, bd * s, high * upto]);
            }
        }
    } else if high > 110.0 {
        // A slab: long and thin, its top stepped in.
        let (sw, sd) = if hw0 >= hd0 { ((broad * 1.3).min(hw0), (narrow * 0.75).min(hd0)) } else { ((narrow * 0.75).min(hw0), (broad * 1.3).min(hd0)) };
        tiers.push([sw, sd, high * 0.9]);
        tiers.push([sw * 0.86, sd * 0.8, high]);
    } else if high > 60.0 {
        // A block of flats or offices, a little wider than a tower.
        tiers.push([(tw * 1.25).min(hw0), (td * 1.25).min(hd0), high]);
    } else {
        tiers.push([hw0, hd0, high]);
    }
    let crown = if high > 150.0 {
        match h(&[k, 49]) as usize % 10 {
            0..=2 => Crown::Mast,
            3..=4 => Crown::Band(CROWNS[(h(&[k, 47]) as usize) % CROWNS.len()]),
            5..=8 => Crown::Plant,
            _ => Crown::Flat,
        }
    } else if high > 30.0 && h(&[k, 49]) < 500.0 {
        Crown::Plant
    } else {
        Crown::Flat
    };
    out.push(Building { at: [x, z], y, tiers, style, lit, crown, seed });
}

/// A box of a building's, `y0` to `top` up, `hw` and `hd` out from its middle each way: its four sides and its roof.
fn tier(b: &Building, [hw, hd, top]: [f32; 3], y0: f32, m: &mut Mesh) {
    let [x, z] = b.at;
    let (y0, top) = (b.y + y0, b.y + top);
    let (x0, x1, z0, z1) = (x - hw, x + hw, z - hd, z + hd);
    let tall = tall_at(x, z);
    let side = |facing: i32| textured(city_facade).unlit().with(facade_param(b.style, facing, b.lit, tall, b.seed));
    m.push(face([[x0, y0, z1], [x1, y0, z1], [x1, top, z1], [x0, top, z1]], [0.0, 0.0, 1.0], side(0)));
    m.push(face([[x1, y0, z1], [x1, y0, z0], [x1, top, z0], [x1, top, z1]], [1.0, 0.0, 0.0], side(256)));
    m.push(face([[x1, y0, z0], [x0, y0, z0], [x0, top, z0], [x1, top, z0]], [0.0, 0.0, -1.0], side(512)));
    m.push(face([[x0, y0, z0], [x0, y0, z1], [x0, top, z1], [x0, top, z0]], [-1.0, 0.0, 0.0], side(768)));
    m.push(quad([[x0, top, z1], [x1, top, z1], [x1, top, z0], [x0, top, z0]], [0.0, 1.0, 0.0], ROOF));
}

/// A building's faces: each tier's, and its crown.
fn build(b: &Building, m: &mut Mesh) {
    let mut y0 = 0.0f32;
    for &t in &b.tiers {
        tier(b, t, y0, m);
        y0 = t[2];
    }
    build_crown(b, m);
}

/// A building's crown, on its top tier.
fn build_crown(b: &Building, m: &mut Mesh) {
    let [x, z] = b.at;
    let Some(&[hw, hd, top]) = b.tiers.last() else { return };
    let top = b.y + top;
    match b.crown {
        Crown::Flat => {}
        Crown::Plant => m.extend(cube([x - hw * 0.4, top, z - hd * 0.4], [x + hw * 0.4, top + 6.0 + hw * 0.15, z + hd * 0.4], all(color(UNDER)), false)),
        Crown::Mast => beam([x, top, z], [x, top + (top * 0.2).min(190.0), z], (hw * 0.06).max(1.2), PALE, m),
        Crown::Band(c) => {
            // Lit round its top, a little out from its faces.
            let (y0, y1) = (top - 7.0, top - 1.0);
            let (x0, x1, z0, z1) = (x - hw - 0.6, x + hw + 0.6, z - hd - 0.6, z + hd + 0.6);
            let lit = color(c).unlit();
            m.push(face([[x0, y0, z1], [x1, y0, z1], [x1, y1, z1], [x0, y1, z1]], [0.0, 0.0, 1.0], lit));
            m.push(face([[x1, y0, z1], [x1, y0, z0], [x1, y1, z0], [x1, y1, z1]], [1.0, 0.0, 0.0], lit));
            m.push(face([[x1, y0, z0], [x0, y0, z0], [x0, y1, z0], [x1, y1, z0]], [0.0, 0.0, -1.0], lit));
            m.push(face([[x0, y0, z0], [x0, y0, z1], [x0, y1, z1], [x0, y1, z0]], [-1.0, 0.0, 0.0], lit));
        }
    }
}

/// The city as it stands (what moves is `moving`'s), as the card has it: handed to the graphics card once, and kept there.
pub(super) static CITY: LazyLock<Fixed> = LazyLock::new(|| {
    let mut m = laid(build);
    bridges(&mut m);
    let fine = city(m).iter().map(|f| f.twinned(super::super::bumps::fine_twin)).collect();
    Fixed::only(fine)
});

/// The city as a set has it, a picture a few dozen pixels high, where a building three kilometres off is a pixel or two wide: each
/// building one face, standing where it does and turned to the park, as wide as it looks from there and as tall as it is, lit as its
/// front is; no crown but the tallest's mast; none so low, so far off, that it's under a pixel; and of each only what can be seen
/// over the nearer ones (`Skyline`). Drawn whole, what it costs is every face's every pixel, hidden or not, and looking across
/// kilometres of city most are hidden: a dozen faces and more behind each one seen.
pub(super) static CITY_SET: LazyLock<Fixed> = LazyLock::new(|| Fixed::only(set_city(true)));

/// The set's city's faces, its buildings `cut` to what shows or whole.
fn set_city(cut: bool) -> Mesh {
    let mut sky = Skyline::new();
    let cards: Vec<Option<(Building, f32)>> = {
        let mut order: Vec<usize> = (0..buildings().len()).collect();
        let card = |b: &Building| {
            let [x, z] = b.at;
            let (hw, hd) = b.tiers.iter().fold((0.0f32, 0.0f32), |(w, d), t| (w.max(t[0] * 0.85), d.max(t[1] * 0.85)));
            let far = x.hypot(z).max(1.0);
            let (n, t) = ([-x / far, 0.0, -z / far], [-z / far, 0.0, x / far]);
            let half = hw * t[0].abs() + hd * t[2].abs();
            let deep = hw * n[0].abs() + hd * n[2].abs();
            (n, t, half, far - deep, far + deep)
        };
        order.sort_by(|&a, &b| card(&buildings()[a]).3.total_cmp(&card(&buildings()[b]).3));
        let mut out: Vec<Option<(Building, f32)>> = (0..buildings().len()).map(|_| None).collect();
        for k in order {
            let b = &buildings()[k];
            if b.top() <= -b.at[1] * 0.012 {
                continue;
            }
            let (_, t, half, near, far) = card(b);
            let ends = [[b.at[0] - t[0] * half, b.at[1] - t[2] * half], [b.at[0] + t[0] * half, b.at[1] + t[2] * half]];
            if let Some(from) = if cut { sky.over(ends, near, far, b.top()) } else { Some(b.y) } {
                out[k] = Some((Building { at: b.at, y: b.y, tiers: vec![[half, 0.0, b.high()]], style: b.style, lit: b.lit, crown: b.crown, seed: b.seed }, from.max(b.y)));
            }
        }
        out
    };
    let m = laid_set(|i, m| {
        let Some((b, from)) = &cards[i] else { return };
        let [x, z] = b.at;
        let far = x.hypot(z).max(1.0);
        let (n, t, half, top) = ([-x / far, 0.0, -z / far], [-z / far, 0.0, x / far], b.tiers[0][0], b.top());
        let (l, r) = ([x - t[0] * half, z - t[2] * half], [x + t[0] * half, z + t[2] * half]);
        m.push(face([[l[0], *from, l[1]], [r[0], *from, r[1]], [r[0], top, r[1]], [l[0], top, l[1]]], n, textured(city_facade).unlit().with(facade_param(b.style, 0, b.lit, 0.0, b.seed))));
        if i == 0 {
            build_crown(&buildings()[0], m);
        }
    });
    city(m)
}

/// How high a set's camera can be over the park: a little over the highest he flies out of a bowl and the camera over him.
const SET_EYE: f32 = 25.0;

/// What's seen of the city from over the park, as each building's added nearest first: the highest any nearer one stands, in each
/// tenth of a degree round, as a slope up from `SET_EYE`. What a building has under that's hidden from anywhere a set's camera is:
/// but for a margin, half a degree up, and either way round as far as a camera at the park's edge sees the nearest of the city slide
/// across it (`PARK_EDGE`), so that a gap between nearer towers it shows through is allowed for wherever the camera is.
struct Skyline {
    slope: Vec<f32>,
}

const SKY_BINS: usize = 3600;
/// How far off the park's middle a camera can be, sideways to the city and back from it, and how near the nearest of the city is to
/// it: from the back, what's nearer stands lower over what's behind it.
const PARK_EDGE: f32 = 80.0;
const PARK_BACK: f32 = 60.0;
/// How much nearer or further a building's neighbour may be, a row's worth.
const ROW: f32 = 100.0;
const NEAREST: f32 = 700.0;

impl Skyline {
    fn new() -> Skyline {
        Skyline { slope: vec![f32::MIN; SKY_BINS] }
    }

    fn bin(x: f32, z: f32) -> usize {
        ((x.atan2(-z).to_degrees() + 180.0) * 10.0).clamp(0.0, SKY_BINS as f32 - 1.0) as usize
    }

    /// A building from `ends[0]` to `ends[1]`, its nearest `near` off and its furthest `far`, `high` tall: how high up it's first
    /// seen, if any of it is; and what it hides of those behind it, added.
    fn over(&mut self, ends: [[f32; 2]; 2], near: f32, far: f32, high: f32) -> Option<f32> {
        let (a, b) = (Self::bin(ends[0][0], ends[0][1]), Self::bin(ends[1][0], ends[1][1]));
        let (lo, hi) = (a.min(b), a.max(b));
        let wide = ((PARK_EDGE / NEAREST - PARK_EDGE / near.max(NEAREST)).max(0.0035).to_degrees() * 10.0).ceil() as usize;
        let under = self.slope[lo.saturating_sub(wide)..(hi + wide + 1).min(SKY_BINS)].iter().fold(f32::MAX, |m, s| m.min(*s));
        let from = if under == f32::MIN { 0.0 } else { (SET_EYE + (under - 0.0087) * near).max(0.0) };
        if from >= high {
            return None;
        }
        // It hides what's behind it but for its edges, where from off the middle a gap can open between it and its neighbour, a row
        // nearer or further.
        let top = (high - SET_EYE) / (far + PARK_BACK);
        let edge = ((PARK_EDGE * ROW / (near.max(NEAREST) * near.max(NEAREST))).to_degrees() * 10.0).ceil() as usize;
        if hi >= lo + 2 * edge {
            for s in &mut self.slope[lo + edge..=hi - edge] {
                *s = s.max(top);
            }
        }
        Some(from)
    }
}

/// `laid` for the set: the buildings by number, nearest first; then the ground, out only to where it's a line of pixels on the
/// horizon, in a few pieces, none of them taking in the park (where it'd be drawn whatever the camera looked at).
fn laid_set(each: impl Fn(usize, &mut Mesh)) -> Mesh {
    let mut m = Vec::new();
    for i in 0..buildings().len() {
        each(i, &mut m);
    }
    let w = (city_widest() + 600.0) / 4.0;
    for (z0, z1) in [(-480.0, -city_near()), (-city_near(), -1500.0), (-1500.0, -2500.0)] {
        for k in 0..8 {
            let (x0, x1) = (-city_widest() - 600.0 + k as f32 * w, -city_widest() - 600.0 + (k + 1) as f32 * w);
            m.push(piece(x0, z0, x1, z1));
        }
    }
    m
}

/// The city's ground and its buildings as `each` makes them, each piece of ground before the buildings on it.
fn laid(each: impl Fn(&Building, &mut Mesh)) -> Mesh {
    let mut m = Vec::new();
    let (all, ground) = (buildings(), &LAID.ground);
    let mut next = 0;
    for &(at, [x0, z0, x1, z1]) in ground {
        for b in &all[next..at] {
            each(b, &mut m);
        }
        next = next.max(at);
        m.push(piece(x0, z0, x1, z1));
    }
    for b in &all[next..] {
        each(b, &mut m);
    }
    m
}

/// A piece of the city's ground, its corners as far down as the Moon's round has them.
fn piece(x0: f32, z0: f32, x1: f32, z1: f32) -> pms_draw::solid::Face {
    let at = |x: f32, z: f32| [x, -0.02 - sink(x, z), z];
    quad([at(x0, z0), at(x1, z0), at(x1, z1), at(x0, z1)], [0.0, 1.0, 0.0], GROUND)
}

/// The bridges between towers: a floor's box, faced as the tower it's from is, its roof and its underside.
fn bridges(m: &mut Mesh) {
    for b in &LAID.bridges {
        let (x0, x1, z0, z1, y0, y1) = (b.from[0], b.to[0], b.from[1] - b.half, b.from[1] + b.half, b.y, b.y + 7.0);
        let tall = tall_at(b.from[0], b.from[1]);
        let side = |facing: i32| textured(city_facade).unlit().with(facade_param(b.style, facing, 12, tall, b.seed));
        m.push(face([[x0, y0, z1], [x1, y0, z1], [x1, y1, z1], [x0, y1, z1]], [0.0, 0.0, 1.0], side(0)));
        m.push(face([[x1, y0, z0], [x0, y0, z0], [x0, y1, z0], [x1, y1, z0]], [0.0, 0.0, -1.0], side(512)));
        m.push(quad([[x0, y1, z1], [x1, y1, z1], [x1, y1, z0], [x0, y1, z0]], [0.0, 1.0, 0.0], ROOF));
        m.push(quad([[x0, y0, z0], [x1, y0, z0], [x1, y0, z1], [x0, y0, z1]], [0.0, -1.0, 0.0], UNDER));
    }
}

/// The city's faces but its buildings' and its ground's, onto `m`'s.
fn city(mut m: Mesh) -> Mesh {
    tether(&mut m);
    elevated(&mut m);
    // The screens' frames, dark (what's on them is `screen`'s).
    for sc in SCREENS.iter() {
        let mut b = Vec::new();
        b.extend(cube([-sc.w / 2.0 - 3.0, sc.y0 - 3.0, sc.front + 0.2], [sc.w / 2.0 + 3.0, sc.y0 + sc.h + 3.0, sc.front + 1.2], all(color([22, 22, 26])), false));
        put(&b, &sc.xf, &mut m);
    }
    m
}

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

/// The screens: on the broadest fronts toward the park, of the corporations' and the agency's, below where they step back, one tall
/// and one wide in turn; and one on the tallest.
static SCREENS: LazyLock<Vec<Screen>> = LazyLock::new(|| {
    let mut out = Vec::new();
    for (i, b) in buildings().iter().enumerate().skip(1) {
        if ![2, 3, 4, 5].contains(&b.style) || !(-3000.0..-1700.0).contains(&b.at[1]) {
            continue;
        }
        let Some(t) = b.tiers.iter().position(|t| t[0] >= 24.0 && t[2] >= 90.0) else { continue };
        let [hw, hd, top] = b.tiers[t];
        let w = (hw * 2.0 * 0.72).min(80.0);
        let y0 = if t == 0 { 26.0 } else { b.tiers[t - 1][2] + 10.0 };
        let tall = if out.len() % 2 == 0 { 1.3 } else { 0.62 };
        let Some(h) = [w * tall, w * 0.62].into_iter().find(|h| y0 + h < top - 12.0) else { continue };
        out.push(Screen { xf: Xf::at([b.at[0], b.y, b.at[1]]), w, h, y0, front: hd, cols: 28, offset: h_unit(i as i64) });
        if out.len() >= 9 {
            break;
        }
    }
    out.push(Screen { xf: Xf::at(TALLEST), w: 70.0, h: 40.0, y0: 60.0, front: 46.0, cols: 36, offset: 0.37 });
    out
});

fn h_unit(k: i64) -> f32 {
    h(&[k, 915]) / 1000.0
}

/// A screen's picture: its cells, a run of one color at a time (row, first column, the column after the last, color).
type Mosaic = Vec<(usize, usize, usize, Rgb)>;

/// The world's ads as screen `i` shows them, each a mosaic of its cells: (row up from its foot, first column, the column after the
/// last, color), each row's cells of one color run together. Made once, for every screen and ad, before the city's first seen
/// (making.rs).
pub(super) static MOSAICS: LazyLock<Vec<Vec<Mosaic>>> = LazyLock::new(|| {
    SCREENS.iter().map(|sc| (0..super::shops::ADS).map(|which| mosaic(which, sc.cols, sc.h / sc.w)).collect()).collect()
});

/// Ad `which` on a grid `cols` across and as many down as `tall` (its height over its width) makes square cells: each cell the
/// color of the topmost of the ad's faces over its middle.
fn mosaic(which: usize, cols: usize, tall: f32) -> Mosaic {
    let flat = Wall::facing_park([0.0; 3]);
    let mut faces = Vec::new();
    super::shops::ad(&flat, [0.0, 0.0], 1.0, tall, which, &mut faces);
    // The topmost first (of two as high, the later drawn), each with the box round it, so that most are passed over at a glance: there
    // are thousands of cells, and hundreds of faces.
    let mut faces: Vec<([f32; 4], pms_draw::solid::Face)> = faces.into_iter().map(|f| (f.pts.iter().fold([f32::MAX, f32::MIN, f32::MAX, f32::MIN], |b, p| [b[0].min(p[0]), b[1].max(p[0]), b[2].min(p[1]), b[3].max(p[1])]), f)).collect();
    faces.sort_by(|a, b| b.1.pts[0][2].total_cmp(&a.1.pts[0][2]));
    faces.reverse();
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
                faces.iter().find(|(b, f)| x >= b[0] && x <= b[1] && y >= b[2] && y <= b[3] && inside(&f.pts, x, y)).map_or([10, 10, 14], |(_, f)| f.mat.color)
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
        // Seen from the park, whose left is the way of +x on what faces it from out there.
        let (x0, x1, y0, y1) = (sc.w / 2.0 - c1 as f32 * cw, sc.w / 2.0 - c0 as f32 * cw, sc.y0 + r as f32 * ch, sc.y0 + (r + 1) as f32 * ch);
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

/// The parts of it a camera might see, as balls (middle, radius), for `shows`: the city a square a mile across at a time, and further
/// off nearly two, none of them so big as to take in the park; and the tether up out of it.
static PARTS: LazyLock<Vec<(V3, f32)>> = LazyLock::new(|| {
    let mut out = vec![([-780.0, 1500.0, -3450.0], 1600.0)];
    let mut z = -city_near();
    while z > -city_far() - 600.0 {
        let side = if z > -6000.0 { 1600.0 } else { 2800.0 };
        let mut x = -city_widest() - 600.0;
        while x < city_widest() + 600.0 {
            out.push(([x + side / 2.0, 400.0, z - side / 2.0], side * 0.72 + 300.0));
            x += side;
        }
        z -= side;
    }
    out
});

/// Whether the camera can see any of it, as `seen` says.
pub(super) fn shows(seen: &dyn Fn(V3, f32) -> bool) -> bool {
    PARTS.iter().any(|(p, r)| seen(*p, *r))
}

/// What moves in it at `t` and can be seen, onto `out`.
pub(super) fn moving(t: f32, seen: &dyn Fn(V3, f32) -> bool, out: &mut Mesh) {
    lights(t, seen, out);
    for (i, sc) in SCREENS.iter().enumerate() {
        if seen(sc.xf.pt([0.0, sc.y0 + sc.h / 2.0, sc.front]), sc.w.max(sc.h)) {
            screen(i, t, out);
        }
    }
}

/// The tallest buildings' red lights: where each is, when it blinks, how big.
static BLINKERS: LazyLock<Vec<(V3, f32, f32)>> = LazyLock::new(|| {
    buildings()
        .iter()
        .enumerate()
        .filter(|(_, b)| b.high() > 280.0)
        .map(|(i, b)| ([b.at[0], b.top() + if b.crown == Crown::Mast { (b.high() * 0.2).min(190.0) } else { 2.0 }, b.at[1]], i as f32 * 0.61, if i == 0 { 9.0 } else { 5.0 }))
        .collect()
});

/// What moves: the searchlights sweeping slowly round from the city's ground into the sky, each in its own time; the red lights on
/// the arcology's mast and the tallest towers, blinking; the tether's beacons, white, one after another up it; a train out along
/// the line and back; a climber's light going up the tether.
fn lights(t: f32, seen: &dyn Fn(V3, f32) -> bool, out: &mut Mesh) {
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
    for &(at, k, big) in BLINKERS.iter() {
        if seen(at, big * 2.0) {
            blink(at, k, big, RED, out);
        }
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

#[cfg(test)]
mod tests {
    use super::super::super::bumps::{Sc, graphics_within, halved};
    use super::super::super::gpu::{drawing_with, renderer_on};
    use super::*;
    use pms_draw::solid::{Face, Mat};

    /// The graphics card (WARP, made for the test) draws the city's faces as solid does, as the feed has them (`city_facade_fine`):
    /// every style, near enough for each window and far enough for what they come to, by night and by day; within the tolerance
    /// PTV's pictures are held to.
    #[test]
    fn the_graphics_card_draws_the_city_as_solid_does() {
        let Ok(warp) = pms_draw::straight::warp() else { return };
        let mut gpu = Some(Box::new(renderer_on(warp)));
        assert!(gpu.as_ref().is_some_and(|g| g.is_ready()), "the shaders compiled");
        let mut m = Mesh::new();
        for (k, style) in (0..8u8).enumerate() {
            // In the city, so that there's what's round them in their glass and casting its shade on them.
            for (far, wide, high) in [(70.0f32, 14.0f32, 40.0f32), (900.0, 40.0, 180.0)] {
                let x = (k as f32 - 3.5) * wide * 2.6;
                let b = Building { at: [x, -far - 700.0], y: 0.0, tiers: vec![[wide / 2.0, wide / 2.0, high]], style, lit: (k * 2) as u8, crown: Crown::Flat, seed: k as i32 * 31 + far as i32 };
                build(&b, &mut m);
            }
        }
        let m: Mesh = m.iter().map(|f| Face { mat: Mat { tex: f.mat.tex.map(|_| city_facade_fine as pms_draw::solid::Tex), ..f.mat }, ..*f }).collect();
        let (w, h) = (640usize, 480usize);
        let sc = Sc::new(w, h);
        let eye = [0.0, 6.0, -640.0];
        let cam = sc.cam(eye, [0.0, 30.0, -1100.0], 62.0);
        let night = pms_draw::light::Light { ambient: 0.246, sun: ([-0.1, -0.3, 0.947], 0.0), earth: ([-0.074, 0.141, 0.987], 0.021) };
        let day = pms_draw::light::Light { ambient: 0.55, sun: ([0.025, 0.964, -0.266], 1.0), earth: ([-0.074, 0.141, 0.987], 0.0) };
        // The Sun low behind the camera: in the glass, and the buildings round them shading them.
        let low = pms_draw::light::Light { ambient: 0.4, sun: (pms_draw::solid::norm([0.45, 0.35, 0.82]), 1.0), earth: ([-0.074, 0.141, 0.987], 0.0) };
        for (when, light) in [("night", night), ("day", day), ("low Sun", low)] {
            let ctx = Ctx { light: Some(light), eye, ..Ctx::default() };
            let draw = || {
                let mut fr = sc.frame(|_: usize, _: usize| [6, 6, 16]);
                fr.draw(&m, &cam, 0.3, &ctx);
                halved(&fr, &sc).px
            };
            let fine = || super::super::super::fine::drawing(Some((85, 48)), || graphics_within(80, draw));
            let (cpu, on) = (fine(), drawing_with(&mut gpu, fine));
            let far: Vec<i32> = cpu.iter().zip(&on).map(|(a, b)| (0..3).map(|i| (i32::from(a[i]) - i32::from(b[i])).abs()).max().unwrap_or(0)).collect();
            let (over, mean) = (far.iter().filter(|d| **d > 60).count() as f64 / far.len() as f64, far.iter().map(|d| f64::from(*d)).sum::<f64>() / far.len() as f64);
            let lit = cpu.iter().filter(|p| **p != [6, 6, 16]).count();
            println!("{when}: {:.3}% off by more than 60, {mean:.3} on average, {:.0}% of it buildings", over * 100.0, lit as f64 * 100.0 / cpu.len() as f64);
            assert!(lit * 10 > cpu.len(), "the buildings fill a good part of the picture");
            assert!(over < 0.005 && mean < 1.0, "{when}: {:.2}% off by more than 60, {mean:.2} on average", over * 100.0);
        }
        assert_eq!(gpu.as_ref().map(|g| g.counts()).map(|c| c.0 >= 1), Some(true), "drawn by the graphics card");
    }

    /// The set's city, each building cut to what shows over the nearer ones (`Skyline`), draws the same picture as with them whole,
    /// from anywhere a set's camera is over the park, low and high, looking across the city and to either side of it.
    #[test]
    fn the_sets_city_cut_shows_what_it_does_whole() {
        let (cut, whole): (&'static Fixed, &'static Fixed) = (Box::leak(Box::new(Fixed::only(set_city(true)))), Box::leak(Box::new(Fixed::only(set_city(false)))));
        // Night, when the windows are lit and any gap would show most.
        let light = pms_draw::light::Light { ambient: 0.246, sun: ([-0.1, -0.3, 0.947], 0.0), earth: ([-0.074, 0.141, 0.987], 0.021) };
        let sc = Sc::new(128, 96);
        let (mut worst, mut off, mut all) = ((0.0f32, [0.0f32; 3]), 0usize, 0usize);
        for x in [-70.0, 0.0, 70.0] {
            for z in [-85.0, -20.0, 45.0] {
                for y in [1.5, 8.0, 20.0] {
                    for way in [-35f32, 0.0, 35.0] {
                        let eye = [x, y, z];
                        let a = way.to_radians();
                        let cam = sc.cam(eye, [x - a.sin() * 1000.0, 40.0, z - a.cos() * 1000.0], 62.0);
                        let ctx = Ctx { light: Some(light), eye, ..Ctx::default() };
                        let draw = |what: &'static Fixed| {
                            let mut fr = sc.frame(|_: usize, _: usize| [0u8, 0, 0]);
                            fr.draw_fixed(what, &cam, 0.3, &ctx);
                            halved(&fr, &sc).px
                        };
                        let (a, b) = (draw(cut), draw(whole));
                        let differ = a.iter().zip(&b).filter(|(p, q)| (0..3).any(|i| p[i].abs_diff(q[i]) > 24)).count();
                        off += differ;
                        all += a.len();
                        let share = differ as f32 / a.len() as f32;
                        if share > worst.0 {
                            worst = (share, [x, y, z]);
                        }
                    }
                }
            }
        }
        println!("{off} of {all} pixels differ; the most, {:.2}%, from {:?}", worst.0 * 100.0, worst.1);
        assert!(worst.0 < 0.002, "{:.2}% of a picture differs from {:?}", worst.0 * 100.0, worst.1);
    }
}
