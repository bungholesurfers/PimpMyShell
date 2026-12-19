//! CRIB IN ORBIT, a show of PTV's (after the 2000 house tours, not a frame of them): the astronaut's tour of his crib, through a
//! fisheye, hand-held. The hatch swings open on him; the station from outside; the bathroom, WHERE THE MAGIC HAPPENS, a throne
//! in 80s dusty rose on seafoam tiles; the fridge, the drinking water at its real level; the garage, the Soyuz at the window;
//! his pride and joy, the urine tank at its real level, hugged; and the hatch slammed on us. PTV's sting. 36 s.
//!
//! The hand-held wobble is sines of the time, the fisheye a pass on the picture before it's halved (reel.rs).

use std::f32::consts::PI;
use std::sync::LazyLock;

use super::bumps::{CAN, P_FULL, PEE, Pose, Prop, Rows, SIGNED, Sc, TANK, WHITE, astronaut, drop_from_foot, rest_cam, scrawl, sky, solid, with};
use super::reel::{self, Reel, Water};
use pms_draw::solid::{Cam, Ctx, Effect, Frame, Mat, Mesh, Rgb, Side, V3, add, all, at, color, cube, ease, lerp, mix, mul, noise, norm, one, only, place, shade, textured};
use super::throne::{Kit, MAUVE, commode};
use super::{Now, metal, news};
use crate::lang::ptv_shows as t;

pub(super) const ROSE: Rgb = [208, 148, 158];
const TILE: Rgb = [124, 198, 172];
const GROUT: Rgb = [228, 230, 222];
const PANEL: Rgb = [214, 214, 206];
const SEAM: Rgb = [160, 160, 154];
const RAIL: Rgb = [96, 112, 160];
const HEART: Rgb = [255, 90, 150];
const LENS: f32 = 0.32;

/// The station's walls inside: off-white panels, their seams, a handrail, and here and there something stowed.
pub(super) fn module_wall(_: &Ctx, _: [i32; 2], _u: f32, _v: f32, o: V3) -> Rgb {
    let (a, b) = ((o[0] + o[2]) / 0.6, o[1] / 0.55);
    let (fa, fb) = (a.rem_euclid(1.0), b.rem_euclid(1.0));
    if fa < 0.04 || fb < 0.05 {
        return SEAM;
    }
    if (o[1] - 1.1).abs() < 0.035 {
        return RAIL;
    }
    let n = noise(&[a.floor() as i64, b.floor() as i64, o[0].signum() as i64, 3]);
    if n > 196 && (0.25..0.75).contains(&fa) && (0.25..0.7).contains(&fb) {
        return [[206, 128, 64], [70, 110, 170], [150, 150, 96], [190, 190, 200]][(n % 4) as usize];
    }
    PANEL
}

/// An 80s bathroom's: seafoam tiles, a mauve border; flashing pee while `Ctx::spray` is over a half (a homage's light show).
pub(super) fn tiles(c: &Ctx, _: [i32; 2], _u: f32, _v: f32, o: V3) -> Rgb {
    let (a, b) = ((o[0] + o[2]) / 0.22, o[1] / 0.22);
    if a.rem_euclid(1.0) < 0.1 || b.rem_euclid(1.0) < 0.1 {
        return GROUT;
    }
    if (4.0..5.0).contains(&b) {
        return if c.spray > 0.5 { PEE } else { MAUVE };
    }
    TILE
}

pub(super) fn checks(_: &Ctx, _: [i32; 2], _u: f32, _v: f32, o: V3) -> Rgb {
    if ((o[0] / 0.3).floor() as i64 + (o[2] / 0.3).floor() as i64) % 2 != 0 { [40, 40, 46] } else { [226, 226, 230] }
}

/// A room of the station, the camera in it, its walls as `wall` says.
fn module(wall: pms_draw::solid::Tex, floor: pms_draw::solid::Tex) -> Mesh {
    let w = textured(wall);
    let mut m = cube([-1.4, -0.1, -3.0], [1.4, 0.0, 4.0], only(Side::Top, textured(floor)), false);
    m.extend(cube([-1.4, 2.3, -3.0], [1.4, 2.4, 4.0], only(Side::Bottom, textured(module_wall)), false));
    m.extend(cube([-1.5, 0.0, -3.0], [-1.4, 2.3, 4.0], only(Side::Right, w), false));
    m.extend(cube([1.4, 0.0, -3.0], [1.5, 2.3, 4.0], only(Side::Left, w), false));
    m.extend(cube([-1.5, 0.0, 4.0], [1.5, 2.3, 4.1], only(Side::Front, w), false));
    m.extend(cube([-1.5, 0.0, -3.1], [1.5, 2.3, -3.0], only(Side::Back, w), false));
    m
}

pub(super) static HALL: LazyLock<Mesh> = LazyLock::new(|| module(module_wall, module_wall));
pub(super) static BATHROOM: LazyLock<Mesh> = LazyLock::new(|| module(tiles, checks));

/// The hatch's door: a round window, a handle.
pub(super) fn hatch_face(_: &Ctx, _: [i32; 2], u: f32, v: f32, _o: V3) -> Rgb {
    if !(0.05..0.95).contains(&u) || !(0.04..0.96).contains(&v) {
        return [130, 132, 142];
    }
    let (dx, dy) = ((u - 0.5) * 1.3, v - 0.66);
    let r = dx.hypot(dy);
    if r < 0.16 {
        return if (0.04..0.08).contains(&dx) && (0.04..0.09).contains(&dy) { WHITE } else { [36, 54, 90] };
    }
    if r < 0.2 {
        return [120, 122, 132];
    }
    if (0.7..0.86).contains(&u) && (0.3..0.46).contains(&v) {
        return [60, 60, 70];
    }
    [200, 202, 210]
}

/// The bulkhead between two rooms, with the hatch's way through: from x -0.55 to 0.55, y 0.2 to 1.6.
pub(super) static BULKHEAD: LazyLock<Mesh> = LazyLock::new(|| {
    let wall = all(color([196, 198, 206]));
    let mut m = cube([-1.4, 0.0, -0.06], [-0.55, 2.3, 0.06], &wall, false);
    m.extend(cube([0.55, 0.0, -0.06], [1.4, 2.3, 0.06], &wall, false));
    m.extend(cube([-0.55, 1.6, -0.06], [0.55, 2.3, 0.06], &wall, false));
    m.extend(cube([-0.55, 0.0, -0.06], [0.55, 0.2, 0.06], &wall, false));
    m
});

/// The hatch, swung `a` open toward us on its hinge, at the way through's left.
pub(super) fn hatch(a: f32) -> Mesh {
    let door = cube([0.0, 0.2, -0.1], [1.1, 1.6, -0.04], one(Side::Front, textured(hatch_face), color([170, 172, 182])), false);
    place(&door, [1.0; 3], [0.0, a, 0.0], [-0.55, 0.0, 0.0])
}

/// The drinking water's bag, its level `Ctx::tank`.
pub(super) fn water_bag(c: &Ctx, _: [i32; 2], u: f32, v: f32, _o: V3) -> Rgb {
    if !(0.08..0.92).contains(&u) || !(0.06..0.94).contains(&v) {
        return [210, 222, 236];
    }
    let level = (v - 0.06) / 0.88;
    if level < c.tank { if (u * 7.0 + level * 3.0).sin() > 0.85 { [120, 180, 250] } else { [40, 110, 220] } } else { [196, 212, 232] }
}

/// The fridge's door: white, with a PTV magnet.
pub(super) fn fridge_door(_: &Ctx, _: [i32; 2], u: f32, v: f32, _o: V3) -> Rgb {
    let (gx, gy) = (((u - 0.12) * 40.0) as i64, ((0.86 - v) * 40.0) as i64);
    if (0..5).contains(&gx) && (0..7).contains(&gy) && super::bumps::P_SMALL[gy as usize].as_bytes()[gx as usize] == b'X' {
        return PEE;
    }
    if (0.84..0.9).contains(&u) && (0.4..0.7).contains(&v) {
        return [170, 172, 182];
    }
    [236, 236, 240]
}

/// The fridge, its door `a` open: shelves, food, and the drinking water.
fn fridge(a: f32) -> Mesh {
    let white = all(color([226, 228, 234]));
    let mut m = cube([-0.5, 0.0, 0.3], [-0.45, 1.9, 0.95], &white, false);
    m.extend(cube([0.45, 0.0, 0.3], [0.5, 1.9, 0.95], &white, false));
    m.extend(cube([-0.5, 1.85, 0.3], [0.5, 1.9, 0.95], &white, false));
    m.extend(cube([-0.5, 0.0, 0.3], [0.5, 0.1, 0.95], &white, false));
    m.extend(cube([-0.5, 0.0, 0.9], [0.5, 1.9, 0.95], all(color([150, 170, 190])), false));
    for y in [0.6, 1.45] {
        m.extend(cube([-0.45, y, 0.35], [0.45, y + 0.03, 0.9], all(color([200, 214, 226])), false));
    }
    m.extend(cube([-0.32, 0.63, 0.45], [0.32, 1.42, 0.8], one(Side::Front, textured(water_bag).unlit(), color([196, 212, 232])), false));
    for (i, x) in [-0.35f32, -0.12, 0.12, 0.3].into_iter().enumerate() {
        let col = [[220, 90, 60], [240, 200, 80], [120, 180, 90], [200, 120, 170]][i];
        m.extend(cube([x - 0.08, 1.48, 0.5], [x + 0.08, 1.66 + 0.04 * (i % 2) as f32, 0.7], all(color(col)), false));
        m.extend(cube([x - 0.07, 0.1, 0.5], [x + 0.07, 0.3 + 0.05 * (i % 3) as f32, 0.7], all(color(col)), false));
    }
    let door = cube([0.0, 0.0, -0.06], [1.0, 1.9, 0.0], one(Side::Front, textured(fridge_door), color([226, 228, 234])), false);
    m.extend(place(&door, [1.0; 3], [0.0, a, 0.0], [-0.5, 0.0, 0.3]));
    m
}

pub(super) fn solar(_: &Ctx, _: [i32; 2], u: f32, v: f32, _o: V3) -> Rgb {
    if (u * 3.0).rem_euclid(1.0) < 0.08 || (v * 8.0).rem_euclid(1.0) < 0.1 { [190, 160, 70] } else { [30, 44, 116] }
}

/// The Soyuz, docked at a port on the left: its orbital module, its bell of a descent module, its service module and wings.
static SOYUZ: LazyLock<Mesh> = LazyLock::new(|| soyuz(1.0, true));

/// The Soyuz, nose to -x: its orbital module, its bell of a descent module, its service module, and its wings `wings` of the way
/// out (they unfold once it's up); and the station's port it's docked at, if it is.
pub(super) fn soyuz(wings: f32, port: bool) -> Mesh {
    let mut m = if port { cube([-3.2, -0.26, -0.26], [-1.5, 0.26, 0.26], all(color([200, 200, 206])), false) } else { Vec::new() };
    m.extend(cube([-1.5, -0.4, -0.4], [-0.85, 0.4, 0.4], all(color([150, 160, 118])), false));
    m.extend(cube([-0.85, -0.5, -0.5], [-0.25, 0.5, 0.5], all(color([132, 128, 104])), false));
    m.extend(cube([-0.25, -0.46, -0.46], [0.7, 0.46, 0.46], all(color([206, 206, 212])), false));
    m.extend(cube([0.0, -0.48, -0.48], [0.12, 0.48, 0.48], all(color([70, 70, 80])), false));
    m.extend(cube([0.7, -0.22, -0.22], [0.9, 0.22, 0.22], all(color([60, 60, 66])), false));
    let reach = 0.46 + 1.44 * wings.clamp(0.05, 1.0);
    for (y0, y1) in [(0.46, reach), (-reach, -0.46)] {
        m.extend(cube([0.15, y0, -0.02], [0.6, y1, 0.02], one(Side::Front, textured(solar), color([90, 90, 100])), false));
    }
    m
}

/// The station's wall round a window, drawn on the picture before the lens: `wx`, `wy` where the window is, moved by the hand
/// (solid.rs's `Effect::Window`).
pub(super) fn window(fr: &mut Frame, sc: &Sc, wx: f32, wy: f32) {
    let (rw, rh) = (fr.rw as f32, fr.rh as f32);
    fr.effect(Effect::Window { cx: rw / 2.0 + wx, cy: rh / 2.0 + wy, hw: rw * 0.32, hh: rh * 0.34, r: rh * 0.16, s: sc.s, seam: SEAM, panel: PANEL });
}

/// A heart, drawn over the picture at (`x`, `y`), `r` across a lobe.
pub(super) fn heart(fr: &mut Frame, x: f32, y: f32, r: f32) {
    heart_in(fr, x, y, r, HEART);
}

/// A heart of `col`: a metalhead's, dark red.
pub(super) fn heart_in(fr: &mut Frame, x: f32, y: f32, r: f32, col: Rgb) {
    fr.disc(x - r * 0.8, y, r, col);
    fr.disc(x + r * 0.8, y, r, col);
    for k in 0..4 {
        let k = k as f32;
        fr.disc(x, y + r * 0.6 + k * r * 0.35, r * (1.3 - k * 0.3), col);
    }
}

/// A beam from `a` to `b`, `r` either side of its middle line, of `mat`: a robot arm's boom, a strut.
pub(super) fn beam(a: V3, b: V3, r: f32, mat: Mat) -> Mesh {
    let d = pms_draw::solid::sub(b, a);
    let long = pms_draw::solid::dot(d, d).sqrt().max(1e-4);
    let n = mul(d, 1.0 / long);
    let rot = [n[1].clamp(-1.0, 1.0).acos(), n[0].atan2(n[2]), 0.0];
    place(&cube([-r, 0.0, -r], [r, long, r], all(mat), false), [1.0; 3], rot, a)
}

/// Which episode: the astronaut's own tour (the first); PJ Riki Tinkle's crypt; PJ Mellow Yellow's crib.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Ep {
    Tour,
    Crypt,
    Mellow,
}

/// The episodes, dealt round by the day (`reel::episode`).
const EPISODES: [Ep; 3] = [Ep::Tour, Ep::Crypt, Ep::Mellow];

impl Ep {
    fn cues(self) -> &'static [(f32, f32, Shot)] {
        match self {
            Ep::Tour => &CUES,
            Ep::Crypt => &CRYPT,
            Ep::Mellow => &MELLOW_CUES,
        }
    }

    fn length(self) -> f32 {
        match self {
            Ep::Tour => 36.0,
            Ep::Crypt | Ep::Mellow => 34.0,
        }
    }

    /// Where its ad break is: right before what you'd stay for. The garage, before his pride and joy; her band; her baby.
    fn act_break(self) -> f32 {
        let shot = match self {
            Ep::Tour => Shot::Garage,
            Ep::Crypt => Shot::Band,
            Ep::Mellow => Shot::Baby,
        };
        start(self.cues(), shot)
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Shot {
    Hatch,
    Hello,
    Outside,
    Bathroom,
    Fridge,
    Garage,
    Tank,
    Slam,
    Out,
    Sting,
    // Riki's crypt.
    Bedroom,
    Metal,
    Arm,
    Band,
    // Mellow's crib.
    Closet,
    Hair,
    Cupola,
    Baby,
}

const CUES: [(f32, f32, Shot); 10] = [
    (0.0, 15.0, Shot::Hatch),
    (1.0, 7.5, Shot::Hello),
    (3.6, 7.5, Shot::Outside),
    (6.0, 7.5, Shot::Bathroom),
    (13.0, 7.5, Shot::Fridge),
    (20.0, 7.5, Shot::Garage),
    (26.0, 7.5, Shot::Tank),
    (32.4, 15.0, Shot::Slam),
    (33.3, 0.0, Shot::Out),
    (34.6, 15.0, Shot::Sting),
];

/// RIKI'S CRYPT: the hatch, her hello, the station, her bedroom, where the metal happens, her other arm, her band (after the act
/// break), and out. 34 s.
const CRYPT: [(f32, f32, Shot); 10] = [
    (0.0, 15.0, Shot::Hatch),
    (1.0, 7.5, Shot::Hello),
    (3.6, 7.5, Shot::Outside),
    (6.0, 7.5, Shot::Bedroom),
    (12.0, 7.5, Shot::Metal),
    (18.0, 7.5, Shot::Arm),
    (24.0, 7.5, Shot::Band),
    (30.4, 15.0, Shot::Slam),
    (31.3, 0.0, Shot::Out),
    (32.6, 15.0, Shot::Sting),
];

/// MELLOW'S CRIB: the hatch, her hello, the station, her closet, her hair, the Cupola, her baby (after the act break), and out.
/// 34 s.
const MELLOW_CUES: [(f32, f32, Shot); 10] = [
    (0.0, 15.0, Shot::Hatch),
    (1.0, 7.5, Shot::Hello),
    (3.6, 7.5, Shot::Outside),
    (6.0, 7.5, Shot::Closet),
    (12.0, 7.5, Shot::Hair),
    (18.0, 7.5, Shot::Cupola),
    (24.0, 7.5, Shot::Baby),
    (30.4, 15.0, Shot::Slam),
    (31.3, 0.0, Shot::Out),
    (32.6, 15.0, Shot::Sting),
];

/// The show, with the station's water as it was when it began, and its urine processor: what it was doing, and for how long (s).
#[derive(Clone)]
struct Crib {
    ep: Ep,
    water: Water,
    processor: Option<u32>,
    since: Option<i64>,
}

/// CRIB IN ORBIT, now: the episode dealt for it, with an ad break where it has one, where the ads play (ads.rs).
pub(crate) fn crib(now: &Now) -> Box<dyn super::Bump> {
    let ep = EPISODES[reel::episode("crib", EPISODES.len(), 13).min(EPISODES.len() - 1)];
    let r = now.reading.as_ref().filter(|_| now.failures < 3);
    let show = Crib { ep, water: Water::of(now), processor: r.and_then(|r| r.processor), since: r.and_then(|r| r.processor_at).map(|p| super::unix() - p) };
    if super::ads_on() { reel::broken("crib", show, ep.act_break(), super::ads::act_break(now)) } else { reel::roll(show) }
}

/// Every episode of CRIB IN ORBIT, without its ad break: for the graphics card's twin's tests (gpu.rs).
#[cfg(test)]
pub(super) fn every_episode(now: &Now) -> Vec<Box<dyn super::Bump>> {
    EPISODES.iter().map(|ep| reel::roll(Crib { ep: *ep, water: Water::of(now), processor: None, since: None })).collect()
}

/// When `shot` starts, in `cues`.
fn start(cues: &[(f32, f32, Shot)], shot: Shot) -> f32 {
    cues.iter().find(|c| c.2 == shot).map_or(0.0, |c| c.0)
}

impl Reel for Crib {
    type Shot = Shot;

    fn cues(&self) -> &'static [(f32, f32, Shot)] {
        self.ep.cues()
    }

    fn length(&self) -> f32 {
        self.ep.length()
    }

    /// After the name's own lower third (the station from outside), over the next two rooms, done before the act break.
    fn marquee(&self) -> Option<(f32, crate::lang::ptv::Id)> {
        Some((6.6, crate::lang::ptv::SHOW_CRIB))
    }

    fn draw(&self, shot: Shot, t: f32, sc: &Sc) -> Rows {
        let when = start(self.cues(), shot) + t;
        let c = Ctx { t: when, f: (when * 15.0) as i64, tank: self.water.urine, ..Ctx::default() };
        let out_at = start(self.cues(), Shot::Out);
        match (self.ep, shot) {
            (Ep::Tour, Shot::Hatch | Shot::Hello) => hello(sc, shot == Shot::Hello, t, when, &c),
            (_, Shot::Hatch | Shot::Hello) => her_hello(sc, self.ep, shot == Shot::Hello, t, when, &c),
            (Ep::Tour, Shot::Outside) => outside(sc, t, &c),
            (_, Shot::Outside) => blueprint(sc, t),
            (_, Shot::Bathroom) => bathroom(sc, t, when, &c),
            (_, Shot::Fridge) => galley(sc, t, when, self.water.drinking, &c),
            (_, Shot::Garage) => garage(sc, t, when, &c),
            (_, Shot::Tank) => tank(sc, t, when, &self.water, &c),
            (Ep::Tour, Shot::Slam | Shot::Out) => slam(sc, shot == Shot::Out, t, when, out_at, &c),
            (_, Shot::Slam | Shot::Out) => her_slam(sc, self.ep, shot == Shot::Out, t, when, out_at, &c),
            (_, Shot::Sting) => sting(sc, t, &c),
            (_, Shot::Bedroom) => bedroom(sc, t, when, &c),
            (_, Shot::Metal) => crypt_loo(sc, t, when, &c),
            (_, Shot::Arm) => robot_arm(sc, t, when, &c),
            (_, Shot::Band) => band(sc, t, when, self.processor, self.since, &c),
            (_, Shot::Closet) => closet(sc, t, when, &c),
            (_, Shot::Hair) => hairspray(sc, t, when, &c),
            (_, Shot::Cupola) => cupola(sc, t, when, &c),
            (_, Shot::Baby) => baby(sc, t, when, self.water.drinking, &c),
        }
    }
}

/// A hand-held camera at `eye` looking at `target`, its wobble `when` seconds in, wide for the fisheye.
pub(super) fn handheld(sc: &Sc, eye: V3, target: V3, when: f32) -> Cam {
    let w = reel::handheld(when, 1.0);
    sc.cam(add(eye, w), add(target, [w[1] * 1.5, w[0] * 1.2, 0.0]), 72.0)
}

/// Through the lens, halved, with the bug.
pub(super) fn lens(mut fr: Frame, sc: &Sc) -> Rows {
    reel::fisheye(&mut fr, LENS);
    reel::done(&fr, sc)
}

/// The hatch swings open on him; he leans in, arms wide.
fn hello(sc: &Sc, talking: bool, t: f32, when: f32, c: &Ctx) -> Rows {
    let cam = handheld(sc, [0.1, 1.0, -1.55], [0.0, 1.18, 0.5], when);
    let open = if talking { 1.75 } else { 1.75 * ease(t / 0.9) };
    let lean = if talking { ease(t / 0.5) } else { 0.0 };
    let pose = Pose { arms: [(1.3 * lean + 0.1, 0.2 + 1.0 * lean), (1.3 * lean + 0.1, 0.2 + 1.0 * lean)], prop: Prop::None, shades: Some(0.0), lean: -0.15 * lean, nod: 0.1 * (when * 6.0).sin().max(0.0) * lean, ..Pose::default() };
    let guy = astronaut([0.0, 0.0, 1.0 - 0.3 * lean], &pose);
    let mut fr = Frame::new(sc.rw, sc.rh, solid([40, 40, 44]));
    fr.draw(&with(with(with(HALL.clone(), BULKHEAD.clone()), hatch(open)), guy), &cam, 0.6, c);
    let mut rows = lens(fr, sc);
    if talking && t >= 0.4 {
        reel::top(&mut rows, sc, t::CRIB_HELLO.t(), 2);
    }
    rows
}

/// The station from outside, Earth behind it, and the show's name on a lower third.
fn outside(sc: &Sc, t: f32, c: &Ctx) -> Rows {
    let k = t / 2.4;
    let cam = sc.cam(lerp([-1.4, 1.9, -7.6], [0.5, 1.2, -7.2], k), [0.0, -0.25, 0.0], 55.0);
    let mut fr = Frame::new(sc.rw, sc.rh, sky(&cam, Some(norm([0.1, -0.85, 0.5])), 0.9));
    fr.draw(&super::bumps::STATION, &cam, 0.6, c);
    reel::fisheye(&mut fr, LENS * 0.5);
    let mut rows = reel::done(&fr, sc);
    let slide = 1.0 - ease(t / 0.45);
    let (y0, y1) = (rows.h - 20 * sc.dot, rows.h - 10 * sc.dot);
    let shift = (slide * rows.w as f32) as i64;
    let line = reel::lines(t::CRIB_TITLE.t()).concat();
    let wide = super::fine::width(&line, sc.dot);
    for y in y0..y1 {
        let col = mix([236, 238, 246], [128, 132, 150], (y - y0) as f32 / (y1 - y0) as f32);
        let col = if y == y0 + sc.dot { [255, 90, 200] } else { col };
        for x in 0..rows.w - shift {
            rows.set(x, y, col);
        }
    }
    rows.text(&line, y0 + 3 * sc.dot, [24, 24, 60], sc.dot, Some((rows.w - wide) / 2 - shift), None);
    rows
}

/// The blueprint's name on the card: Arial Black, as wide and heavy as Windows has.
static BLUEPRINT_FACE: crate::feed::fonts::Cast = crate::feed::fonts::Cast { role: "PTV's blueprint title", cuts: &[crate::feed::fonts::Cut::new("Arial", 900, crate::feed::fonts::NORMAL)], track: 0.06 };

/// Blueprint blue, and its grid.
const BLUEPRINT: Rgb = [22, 66, 156];

/// The hosts' episodes open on the station as a blueprint, as the house tours opened on the house: white wireframe on blue, going
/// round it, and the show's name in outlined letters.
fn blueprint(sc: &Sc, t: f32) -> Rows {
    let eye = reel::orbit([0.0, -0.2, 0.0], 7.4, 2.2 - 0.5 * t / 2.4, -0.7 + 0.5 * t / 2.4);
    let cam = sc.cam(eye, [0.0, -0.3, 0.0], 55.0);
    let cell = (10.0 * sc.s).max(4.0) as usize;
    let mut fr = Frame::new(sc.rw, sc.rh, |x, y| if x % cell == 0 || y % cell == 0 { [44, 92, 184] } else { BLUEPRINT });
    fr.draw_wire(&super::bumps::STATION, &cam, BLUEPRINT);
    fr.outline_in(sc.s * 0.5, WHITE);
    let mut rows = reel::done(&fr, sc);
    let line = reel::lines(t::CRIB_TITLE.t()).concat();
    if t >= 0.3 {
        // On the card, wide heavy capitals drawn in outline, as the house tours' blueprint open had its name.
        super::fine::set_in(&BLUEPRINT_FACE, || rows.text(&line, rows.h - 15 * sc.dot, BLUEPRINT, sc.dot, None, Some(WHITE)));
    }
    rows
}

/// The bathroom: pushing in on the throne, him patting its tank like a car's hood; the magic rising out of it.
fn bathroom(sc: &Sc, t: f32, when: f32, c: &Ctx) -> Rows {
    let k = ease(t / 6.0);
    let cam = handheld(sc, lerp([0.95, 1.45, -2.0], [0.55, 1.25, -1.25], k), [0.1, 0.75, 0.3], when);
    let pat = (when * 7.0).sin().abs();
    let pose = Pose { yaw: -0.35, arms: [(1.25 + 0.25 * pat, -0.55), (0.15, 0.25)], prop: Prop::None, shades: Some(0.0), ..Pose::default() };
    let guy = astronaut([0.7, 0.0, 0.25], &pose);
    let throne = commode(&Kit::plain(color(ROSE)));
    let mut fr = Frame::new(sc.rw, sc.rh, solid([40, 40, 44]));
    fr.draw(&with(with(BATHROOM.clone(), at(&throne, [-0.2, 0.0, 0.35])), guy), &cam, 0.6, c);
    if t >= 3.0 {
        // The magic: sparkles up out of the bowl.
        for i in 0..9i64 {
            let age = (t - 3.0 - noise(&[i, 21]) as f32 / 255.0 * 1.2).rem_euclid(1.4);
            let p = [-0.2 + (noise(&[i, 22]) as f32 / 255.0 - 0.5) * 0.4, 0.5 + age * 0.9, 0.2 + (noise(&[i, 23]) as f32 / 255.0 - 0.5) * 0.3];
            fr.blob(&cam, p, 0.035 + 0.015 * (i % 3) as f32, if i % 3 == 0 { WHITE } else { PEE });
        }
    }
    let mut rows = lens(fr, sc);
    let n = [0.8, 2.0, 3.0].iter().filter(|s| t >= **s).count();
    reel::top(&mut rows, sc, t::CRIB_MAGIC.t(), n);
    rows
}

/// The fridge: open it swings, on the drinking water, at its level.
fn galley(sc: &Sc, t: f32, when: f32, drinking: f32, c: &Ctx) -> Rows {
    let k = ease(t / 6.0);
    let cam = handheld(sc, lerp([0.55, 1.35, -1.6], [0.25, 1.15, -1.05], k), [-0.05, 1.0, 0.6], when);
    let open = 1.95 * ease((t - 0.3) / 0.9);
    let point = ease((t - 2.6) / 0.4);
    let pose = Pose { yaw: -0.9, arms: [(0.15 + 1.3 * point, -0.1), (0.15, 0.2)], prop: Prop::None, shades: Some(0.0), ..Pose::default() };
    let guy = astronaut([1.0, 0.0, 0.15], &pose);
    let c = Ctx { tank: drinking, ..*c };
    let mut fr = Frame::new(sc.rw, sc.rh, solid([40, 40, 44]));
    fr.draw(&with(with(HALL.clone(), fridge(open)), guy), &cam, 0.6, &c);
    let mut rows = lens(fr, sc);
    if t >= 3.0 {
        let n = reel::percent(drinking);
        reel::top(&mut rows, sc, &t::CRIB_DRINK.with(&[("level", &n)]), 2);
    } else if t >= 0.6 {
        reel::top(&mut rows, sc, t::CRIB_FRIDGE.t(), 1);
    }
    rows
}

/// The garage: the Soyuz at the window, Earth below.
fn garage(sc: &Sc, t: f32, when: f32, c: &Ctx) -> Rows {
    let w = reel::handheld(when, 1.0);
    let cam = sc.cam(add([0.3, 0.8, -6.6], mul(w, 3.0)), [-0.6, -0.35, 0.0], 50.0);
    let mut fr = Frame::new(sc.rw, sc.rh, sky(&cam, Some(norm([0.2, -0.9, 0.35])), 0.85));
    fr.draw(&place(&SOYUZ, [1.0; 3], [0.15, -0.35 + 0.02 * t, 0.05], [0.0; 3]), &cam, 0.6, c);
    window(&mut fr, sc, w[0] * 300.0 * sc.s, -w[1] * 300.0 * sc.s);
    let mut rows = lens(fr, sc);
    let n = [0.5, 2.0, 3.5].iter().filter(|s| t >= **s).count();
    reel::top(&mut rows, sc, t::CRIB_RIDE.t(), n);
    rows
}

/// His pride and joy: the urine tank, big, at its level, hugged; hearts.
fn tank(sc: &Sc, t: f32, when: f32, water: &Water, c: &Ctx) -> Rows {
    let k = ease(t / 5.0);
    let cam = handheld(sc, lerp([0.8, 1.45, -2.4], [0.55, 1.4, -1.9], k), [-0.1, 1.15, 0.5], when);
    let hug = ease((t - 0.5) / 0.6);
    let squeeze = 0.08 * (when * 5.0).sin().max(0.0) * hug;
    let pose = Pose { yaw: 1.1, arms: [(1.2 + 0.25 * hug, -0.2 - 0.45 * hug - squeeze), (1.2 + 0.25 * hug, -0.2 - 0.45 * hug - squeeze)], prop: Prop::None, shades: Some(0.0), lean: -0.18 * hug, look: 0.2 * hug, sway: 0.08 * hug, ..Pose::default() };
    let guy = astronaut([0.45 - 0.12 * hug, 0.0, 0.5], &pose);
    let big = place(&TANK, [3.2; 3], [0.0, 0.25, 0.0], [-0.55, 0.62, 0.65]);
    let mut fr = Frame::new(sc.rw, sc.rh, solid([40, 40, 44]));
    fr.draw(&with(with(HALL.clone(), big), guy), &cam, 0.6, c);
    if t >= 1.2 {
        for i in 0..3 {
            let age = (t - 1.2 - i as f32 * 0.5).rem_euclid(1.5);
            let [x, y, z] = cam.screen([0.25 + 0.14 * (i as f32 - 1.0), 1.45 + age * 0.3, 0.3]);
            if z > 0.1 {
                heart(&mut fr, x + (age * 5.0 + i as f32).sin() * 4.0 * sc.s, y, (2.6 - age) * sc.s);
            }
        }
    }
    let mut rows = lens(fr, sc);
    let n = reel::percent(water.urine);
    if t >= 2.6 {
        let words = if water.distilling { t::CRIB_DRAINING } else { t::CRIB_RISING };
        reel::top(&mut rows, sc, &words.with(&[("level", &n)]), 2);
    } else if t >= 0.4 {
        reel::top(&mut rows, sc, t::CRIB_BABY.t(), 1);
    }
    rows
}

/// He backs out through the hatch and slams it on us; NOW GET OUT. Held from `out_at`.
fn slam(sc: &Sc, out: bool, t: f32, when: f32, out_at: f32, c: &Ctx) -> Rows {
    let shut = if out { 1.0 } else { ease((t - 0.35) / 0.45) };
    let bump = if out { 0.0 } else { 0.06 * (-(t - 0.8).max(0.0) * 9.0).exp() * ((t - 0.8).max(0.0) * 40.0).sin() * f32::from(u8::from(t >= 0.8)) };
    let cam = handheld(sc, [0.1, 1.05 + bump, -1.2], [0.0, 0.95 + bump, 0.5], if out { out_at } else { when });
    let back = ease(t / 0.5);
    let pose = Pose { arms: [(0.1, 0.2), (0.6 + 0.8 * back, 0.3)], prop: Prop::None, shades: Some(0.0), walk: Some(-t * 9.0), ..Pose::default() };
    let guy = astronaut([0.0, 0.0, 0.5 + 0.9 * back], &pose);
    let mut fr = Frame::new(sc.rw, sc.rh, solid([40, 40, 44]));
    fr.draw(&with(with(with(HALL.clone(), BULKHEAD.clone()), hatch(1.75 * (1.0 - shut))), guy), &cam, 0.6, c);
    let mut rows = lens(fr, sc);
    if out {
        let y = rows.h / 2 - 9 * sc.dot;
        reel::caption(&mut rows, sc, t::CRIB_OUT.t(), 1, y);
    }
    rows
}

/// PTV's sting: the P drops in on the dark, it's signed, and it drips.
pub(super) fn sting(sc: &Sc, t: f32, c: &Ctx) -> Rows {
    let cam = rest_cam(sc);
    let mut fr = sc.frame(super::bumps::sunburst(sc, [40, 200, 220], [30, 110, 210], -t * 1.6, 14.0));
    let d = t;
    let s = if d < 0.25 { 1.2 * ease(d / 0.25) } else { 1.0 + 0.15 * (-(d - 0.25) * 6.0).exp() * ((d - 0.25) * 20.0).cos() };
    let c = Ctx { t, ..*c };
    fr.draw(&place(&P_FULL, [s; 3], [0.0, 0.0, 0.0], [0.0; 3]), &cam, 0.7, &c);
    fr.outline(sc.s);
    if t >= 0.3 {
        scrawl(&mut fr, &cam, sc, &c, ((t - 0.3) / 0.6).min(1.0), [s; 3], [0.0; 3], SIGNED);
    }
    if t >= 0.95 {
        drop_from_foot(&mut fr, &cam, sc, t - 0.95, [s; 3], [0.0; 3]);
    }
    super::bumps::halved(&fr, sc)
}

// --- The hosts' own episodes: RIKI'S CRYPT, MELLOW'S CRIB ---------------------------------------------------------------------

/// PJ Mellow Yellow at home: the news's look, her hair a tower in zero-g, in white slacks and pink heels.
const MELLOW_HOME: news::Look = news::Look { style: news::Hair::Tower, ..news::MELLOW };
const SLACKS: (Rgb, Rgb) = ([236, 232, 226], [246, 120, 176]);
/// PJ Riki Tinkle's leathers and boots.
const LEATHERS: (Rgb, Rgb) = (metal::LEATHER, metal::BOOTS);
/// A metalhead's hearts.
const DARK_RED: Rgb = [150, 16, 36];

/// Her long hair in zero-g, `when` seconds in: swung up off her head, drifting.
fn zero_g(when: f32) -> f32 {
    -2.8 + 0.15 * (when * 1.3).sin()
}

/// The episode's host, the feet at the origin, as `pose` and `stride` have her.
fn her_mesh(ep: Ep, pose: &news::Pose, stride: [(f32, f32); 2]) -> Mesh {
    if ep == Ep::Mellow { news::standing(&MELLOW_HOME, pose, SLACKS, stride) } else { news::standing(&metal::RIKI, pose, LEATHERS, stride) }
}

/// The host standing at `pos`, turned `yaw` (0: facing us), and rolled `roll` about her middle (half round: upside down).
fn her(ep: Ep, pos: V3, (yaw, roll): (f32, f32), pose: &news::Pose, stride: [(f32, f32); 2]) -> Mesh {
    place(&at(&her_mesh(ep, pose, stride), [0.0, -1.0, 0.0]), [1.0; 3], [0.0, yaw, roll], add(pos, [0.0, 1.0, 0.0]))
}

/// Every other picture at 7.5 a second: her mouth, her headbanging.
fn beat(when: f32) -> bool {
    (when * 7.5 + 0.01) as i64 % 2 == 0
}

/// The hatch swings open on her; she leans in: Riki horns up, Mellow arms wide (her tower of hair won't go through the hatch).
fn her_hello(sc: &Sc, ep: Ep, talking: bool, t: f32, when: f32, c: &Ctx) -> Rows {
    let cam = handheld(sc, [0.1, 1.0, -1.55], [0.0, 1.22, 0.5], when);
    let open = if talking { 1.75 } else { 1.75 * ease(t / 0.9) };
    let lean = if talking { ease(t / 0.5) } else { 0.0 };
    let talk = talking && beat(when);
    let pose = match ep {
        Ep::Mellow => news::Pose { nod: -0.08 * lean, tilt: 0.08 * (when * 3.0).sin(), talk, arms: [(0.9 + 0.5 * lean, 0.9, 0.4); 2], ..news::Pose::default() },
        _ => news::Pose { nod: -0.1 * lean, talk, swing: zero_g(when), arms: [(2.85, 0.3, 0.1); 2], horns: [true; 2], ..news::Pose::default() },
    };
    let host = her(ep, [0.0, 0.0, 1.0 - 0.3 * lean], (0.0, 0.0), &pose, [(0.0, 0.0); 2]);
    let mut fr = Frame::new(sc.rw, sc.rh, solid([40, 40, 44]));
    fr.draw(&with(with(with(HALL.clone(), BULKHEAD.clone()), hatch(open)), host), &cam, 0.6, c);
    let mut rows = lens(fr, sc);
    if talking && t >= 0.4 {
        reel::top(&mut rows, sc, if ep == Ep::Mellow { t::CRIB3_HELLO.t() } else { t::CRIB2_HELLO.t() }, 3);
    }
    rows
}

/// She floats back through the hatch and slams it on us: NOW GET OUT, or BYE, HONEY. Held from `out_at`.
fn her_slam(sc: &Sc, ep: Ep, out: bool, t: f32, when: f32, out_at: f32, c: &Ctx) -> Rows {
    let shut = if out { 1.0 } else { ease((t - 0.35) / 0.45) };
    let bump = if out { 0.0 } else { 0.06 * (-(t - 0.8).max(0.0) * 9.0).exp() * ((t - 0.8).max(0.0) * 40.0).sin() * f32::from(u8::from(t >= 0.8)) };
    let cam = handheld(sc, [0.1, 1.05 + bump, -1.2], [0.0, 1.0 + bump, 0.5], if out { out_at } else { when });
    let back = ease(t / 0.5);
    let reach = (0.6 + 0.8 * back, 0.3, 0.2);
    let pose = match ep {
        Ep::Mellow => news::Pose { arms: [(0.1, 0.15, 0.2), reach], tilt: 0.1, ..news::Pose::default() },
        _ => news::Pose { swing: zero_g(when), arms: [(2.85, 0.3, 0.1), reach], horns: [true, false], ..news::Pose::default() },
    };
    let host = her(ep, [0.0, 0.1 * back, 0.5 + 0.9 * back], (0.0, 0.0), &pose, [(0.3 * back, -0.4 * back), (-0.1, -0.2 * back)]);
    let mut fr = Frame::new(sc.rw, sc.rh, solid([40, 40, 44]));
    fr.draw(&with(with(with(HALL.clone(), BULKHEAD.clone()), hatch(1.75 * (1.0 - shut))), host), &cam, 0.6, c);
    let mut rows = lens(fr, sc);
    if out {
        let y = rows.h / 2 - 9 * sc.dot;
        reel::caption(&mut rows, sc, if ep == Ep::Mellow { t::CRIB3_OUT.t() } else { t::CRIB2_OUT.t() }, 2, y);
    }
    rows
}

/// Her band's poster on the booth's wall: red, a black lightning stripe down it; the wall round it.
pub(super) fn poster(_: &Ctx, _: [i32; 2], _u: f32, _v: f32, o: V3) -> Rgb {
    let (pu, pv) = ((o[2] - 0.45) / 0.55, (1.85 - o[1]) / 0.75);
    if !(0.0..1.0).contains(&pu) || !(0.0..1.0).contains(&pv) {
        return [70, 66, 78];
    }
    if !(0.06..0.94).contains(&pu) || !(0.05..0.95).contains(&pv) {
        return [236, 230, 220];
    }
    let zig = 0.5 + 0.36 * ((pv * 3.0).fract() - 0.5).abs() - 0.09;
    if (pu - zig).abs() < 0.08 { [14, 12, 16] } else { [196, 24, 34] }
}

/// Her sleeping bag: black, a red stripe down it, the zip, and the hood at its top.
pub(super) fn bag(_: &Ctx, _: [i32; 2], u: f32, v: f32, _o: V3) -> Rgb {
    if v > 0.86 {
        return if (0.25..0.75).contains(&u) && v < 0.97 { [12, 10, 14] } else { [44, 40, 48] };
    }
    if (0.42..0.58).contains(&u) {
        return [150, 20, 30];
    }
    if (u - 0.78).abs() < 0.02 { [130, 130, 140] } else { [34, 32, 38] }
}

/// The candles on her shelves: where, and how tall.
const CANDLES: [(f32, f32, f32); 4] = [(-0.45, 0.62, 0.14), (-0.45, 0.86, 0.09), (0.45, 0.6, 0.11), (0.45, 0.85, 0.16)];

/// A crew member's sleeping booth, the size of a phone box, the bag strapped upright to its back wall (as the station's are): hers,
/// with candles on its shelves, and her band's poster.
static BOOTH: LazyLock<Mesh> = LazyLock::new(|| {
    let grey = color([70, 66, 78]);
    let mut m = cube([-0.6, 0.0, 0.35], [-0.5, 2.1, 1.3], all(grey), false);
    m.extend(cube([0.5, 0.0, 0.35], [0.6, 2.1, 1.3], one(Side::Left, textured(poster), grey), false));
    m.extend(cube([-0.6, 2.0, 0.35], [0.6, 2.1, 1.3], all(grey), false));
    m.extend(cube([-0.6, 0.0, 1.22], [0.6, 2.1, 1.3], all(color([40, 36, 46])), false));
    m.extend(cube([-0.3, 0.2, 1.04], [0.3, 1.9, 1.22], one(Side::Front, textured(bag), color([30, 28, 34])), false));
    for y in [0.65, 1.45] {
        m.extend(cube([-0.34, y, 1.02], [0.34, y + 0.06, 1.05], all(color([150, 150, 160])), false));
    }
    for (x0, x1) in [(-0.5, -0.38), (0.38, 0.5)] {
        m.extend(cube([x0, 0.92, 0.5], [x1, 0.96, 0.95], all(color([90, 84, 96])), false));
    }
    for (x, z, tall) in CANDLES {
        m.extend(cube([x - 0.025, 0.96, z - 0.025], [x + 0.025, 0.96 + tall, z + 0.025], all(color([236, 228, 200])), false));
    }
    m
});

/// Her bedroom: pushing in on the booth, candles flickering, her pointing; then she turns upside down, arms folded, as a bat.
fn bedroom(sc: &Sc, t: f32, when: f32, c: &Ctx) -> Rows {
    let k = ease(t / 6.0);
    let bat = ease((t - 2.4) / 0.6);
    let cam = handheld(sc, lerp([-0.3, 1.35, -1.9], [-0.15, 1.25, -1.2], k), lerp([0.05, 1.12, 0.8], [0.1, 1.05, 0.5], bat), when);
    let pose = if bat > 0.0 {
        news::Pose { swing: zero_g(when), arms: [(1.35, -0.55, 1.7), (1.35, -0.55, 1.7)], ..news::Pose::default() }
    } else {
        news::Pose { swing: zero_g(when), talk: beat(when), arms: [(0.95, 1.15, 0.1), (0.2, 0.15, 0.3)], ..news::Pose::default() }
    };
    let host = her(Ep::Crypt, [0.58 - 0.5 * bat, 0.15 * bat, -0.15 + 0.1 * bat], (0.45 - 0.45 * bat, PI * bat), &pose, [(0.0, 0.0), (0.15 * bat, -0.3 * bat)]);
    let mut fr = Frame::new(sc.rw, sc.rh, solid([40, 40, 44]));
    fr.draw(&with(with(HALL.clone(), BOOTH.clone()), host), &cam, 0.55, c);
    for (i, (x, z, tall)) in CANDLES.into_iter().enumerate() {
        let n = noise(&[i as i64, c.f, 31]);
        let lick = [0.0, 0.03 + 0.015 * n as f32 / 255.0];
        fr.blob(&cam, [x, 0.96 + tall + 0.025, z], 0.03, [255, 150, 40]);
        fr.blob(&cam, [x, 0.96 + tall + lick[1], z], 0.016 + 0.008 * (n % 3) as f32, if n > 128 { PEE } else { [255, 236, 170] });
    }
    let mut rows = lens(fr, sc);
    if t >= 2.4 {
        reel::top(&mut rows, sc, t::CRIB2_BAT.t(), 2);
    } else if t >= 0.6 {
        reel::top(&mut rows, sc, t::CRIB2_BED.t(), 1);
    }
    rows
}

/// A crypt's tiles: slate, red grout, a border of black.
pub(super) fn crypt_tiles(_: &Ctx, _: [i32; 2], _u: f32, _v: f32, o: V3) -> Rgb {
    let (a, b) = ((o[0] + o[2]) / 0.22, o[1] / 0.22);
    if a.rem_euclid(1.0) < 0.1 || b.rem_euclid(1.0) < 0.1 {
        return [110, 18, 26];
    }
    if (4.0..5.0).contains(&b) { [12, 10, 14] } else { [44, 42, 52] }
}

static CRYPT_LOO: LazyLock<Mesh> = LazyLock::new(|| module(crypt_tiles, checks));

/// Where the metal happens: her throne in black porcelain, a red seat, pee-yellow flames out of the bowl, and her headbanging by it.
fn crypt_loo(sc: &Sc, t: f32, when: f32, c: &Ctx) -> Rows {
    let k = ease(t / 6.0);
    let cam = handheld(sc, lerp([0.95, 1.45, -2.05], [0.6, 1.3, -1.35], k), [0.05, 0.85, 0.3], when);
    let red = [196, 26, 38];
    let throne = commode(&Kit { body: color([26, 24, 30]), seat: color(red), rim: red, handle: [150, 150, 162], ..Kit::plain(color([26, 24, 30])) });
    let down = beat(when);
    let pose = news::Pose { nod: if down { -0.55 } else { 0.22 }, swing: zero_g(when) + if down { 0.5 } else { -0.3 }, arms: [(2.85, 0.3, 0.1), (0.3, 0.2, 0.5)], horns: [true, false], ..news::Pose::default() };
    let host = her(Ep::Crypt, [0.75, 0.0, 0.3], (-0.3, 0.0), &pose, [(0.0, 0.0); 2]);
    let mut fr = Frame::new(sc.rw, sc.rh, solid([20, 18, 24]));
    fr.draw(&with(with(CRYPT_LOO.clone(), at(&throne, [-0.2, 0.0, 0.35])), host), &cam, 0.5, c);
    let f = (when * 7.5) as i64;
    let power = 0.32 + 0.12 * (noise(&[f, 77]) as f32 / 255.0);
    for (i, dx) in [-0.07f32, 0.07].into_iter().enumerate() {
        super::metal::jet(&mut fr, &cam, [-0.2 + dx, 0.47, 0.22], power, f, i as i64, 1.0);
    }
    let mut rows = lens(fr, sc);
    let n = [0.8, 2.0, 3.0].iter().filter(|s| t >= **s).count();
    reel::top(&mut rows, sc, t::CRIB2_METAL.t(), n);
    rows
}

/// The station's robot arm, waving `t` seconds in, its hand making the horns: three long white booms, their joints, a hand.
fn robot(t: f32) -> Mesh {
    let (white, joint) = (color([232, 232, 236]), color([150, 152, 166]));
    let (base, elbow) = ([-2.4, -2.2, 0.0], [-0.9, -0.55, -0.4]);
    let wave = 0.3 * (t * 4.0).sin();
    let wrist = add(elbow, pms_draw::solid::turn([1.0, 0.95, -0.1], [0.0, 0.0, wave]));
    let up = norm(pms_draw::solid::turn([0.2, 1.0, 0.0], [0.0, 0.0, wave * 1.8]));
    let palm = add(wrist, mul(up, 0.42));
    let mut m = beam(base, elbow, 0.17, white);
    m.extend(beam(elbow, wrist, 0.15, white));
    m.extend(beam(wrist, palm, 0.12, white));
    for p in [base, elbow, wrist] {
        m.extend(cube(add(p, [-0.22; 3]), add(p, [0.22; 3]), all(joint), false));
    }
    m.extend(cube(add(palm, [-0.24, -0.08, -0.12]), add(palm, [0.24, 0.2, 0.12]), all(joint), false));
    // Two fingers up, the index and the little, and the thumb across the two between: the horns.
    let side = [up[1], -up[0], 0.0];
    for s in [-0.17f32, 0.17] {
        let root = add(add(palm, mul(side, s)), mul(up, 0.16));
        m.extend(beam(root, add(root, mul(up, 0.5)), 0.065, white));
    }
    m.extend(beam(add(palm, mul(up, 0.22)), add(add(palm, mul(up, 0.22)), mul(side, 0.12)), 0.05, white));
    m
}

/// Her other arm: the station's robot arm at the window, waving, making the horns back at her; her own, up, in front of us.
fn robot_arm(sc: &Sc, t: f32, when: f32, c: &Ctx) -> Rows {
    let w = reel::handheld(when, 1.0);
    let eye = add([0.0, 0.5, -6.0], mul(w, 3.0));
    let cam = sc.cam(eye, [0.0, 0.1, 0.0], 50.0);
    let mut fr = Frame::new(sc.rw, sc.rh, sky(&cam, Some(norm([0.2, -0.9, 0.35])), 0.85));
    fr.draw(&robot(t), &cam, 0.6, c);
    window(&mut fr, sc, w[0] * 300.0 * sc.s, -w[1] * 300.0 * sc.s);
    // Her, from behind, close: the back of her head, and her arm up, horns at it.
    let pose = news::Pose { swing: zero_g(when), arms: [(2.75 + 0.12 * (t * 4.0).sin(), 0.35, 0.25), (0.15, 0.1, 0.2)], horns: [true, false], ..news::Pose::default() };
    let back = place(&news::host(&metal::RIKI, &pose), [1.0; 3], [0.0, PI - 0.25, 0.0], add(eye, [-0.75, -1.85, 3.0]));
    fr.draw(&back, &cam, 0.55, c);
    let mut rows = lens(fr, sc);
    // Up till the act break, which freezes on the arm alone.
    let n = [0.5, 2.0].iter().filter(|s| t >= **s).count();
    if t < 5.4 {
        reel::top(&mut rows, sc, t::CRIB2_ARM.t(), n);
    }
    rows
}

/// Her pride and joy: DISTILLATOR, her band (the station's urine processor), its drum turning while it's distilling; hugged; hearts in
/// dark red. And where the band's at, as the processor is: on tour, on a break, in rehab.
fn band(sc: &Sc, t: f32, when: f32, processor: Option<u32>, since: Option<i64>, c: &Ctx) -> Rows {
    let k = ease(t / 5.0);
    let cam = handheld(sc, lerp([0.6, 1.35, -2.6], [0.4, 1.3, -2.0], k), [-0.05, 0.95, 0.5], when);
    let distilling = processor == Some(super::DISTILLING);
    let light = super::metal::song(processor).1;
    let drum = if distilling { when * 3.0 } else { 0.0 };
    let band = place(&super::metal::distillator(drum, light), [0.9; 3], [0.0, 0.2, 0.0], [-0.55, 0.0, 0.7]);
    let hug = ease((t - 0.5) / 0.6);
    let squeeze = 0.1 * (when * 5.0).sin().max(0.0) * hug;
    let pose = news::Pose { swing: zero_g(when), nod: -0.12 * hug, tilt: 0.2 * hug, arms: [(1.3, 0.5 + 0.4 * hug, 0.2), (1.25 + 0.2 * hug, 0.3 - 0.5 * hug - squeeze, 0.6 * hug)], ..news::Pose::default() };
    let host = her(Ep::Crypt, [0.7 - 0.12 * hug, 0.0, 0.35], (0.35 * hug, 0.0), &pose, [(0.0, 0.0); 2]);
    let mut fr = Frame::new(sc.rw, sc.rh, solid([40, 40, 44]));
    fr.draw(&with(with(HALL.clone(), band), host), &cam, 0.6, c);
    if distilling {
        for i in 0..4i64 {
            let k = ((c.f / 2 + i * 3) % 12) as f32 / 12.0;
            fr.blob(&cam, [-0.3 + 0.05 * (i as f32 - 1.5), 1.3 + k * 0.6, 0.7], 0.04 + 0.07 * k, mix([230, 230, 236], [80, 80, 86], k));
        }
    }
    if t >= 1.2 {
        for i in 0..3 {
            let age = (t - 1.2 - i as f32 * 0.5).rem_euclid(1.5);
            let [x, y, z] = cam.screen([0.25 + 0.14 * (i as f32 - 1.0), 1.45 + age * 0.3, 0.2]);
            if z > 0.1 {
                heart_in(&mut fr, x + (age * 5.0 + i as f32).sin() * 4.0 * sc.s, y, (2.6 - age) * sc.s, DARK_RED);
            }
        }
    }
    let mut rows = lens(fr, sc);
    if t >= 2.6 {
        let words = match processor {
            Some(super::DISTILLING) => t::CRIB2_TOUR.with(&[("time", &since.map_or_else(|| "??".to_string(), news::span))]),
            Some(2 | 4 | 8) => t::CRIB2_REHAB.t().to_string(),
            _ => t::CRIB2_BREAK.t().to_string(),
        };
        reel::top(&mut rows, sc, &words, 2);
    } else if t >= 0.4 {
        reel::top(&mut rows, sc, t::CRIB2_BAND.t(), 1);
    }
    rows
}

/// A wall of shoulder pads, as a wall of shoes: shelves of them, in rows, each a pastel dome sat on its shelf.
pub(super) fn pads(_: &Ctx, _: [i32; 2], _u: f32, _v: f32, o: V3) -> Rgb {
    const PASTELS: [Rgb; 6] = [[246, 170, 200], [170, 220, 236], [250, 226, 150], [196, 176, 236], [170, 230, 196], [250, 196, 160]];
    let (a, b) = (o[2] / 0.3, (o[1] - 0.2) / 0.27);
    let (cu, cv) = (a.rem_euclid(1.0), b.rem_euclid(1.0));
    if cv < 0.12 {
        return [120, 116, 128];
    }
    let (dx, dy) = ((cu - 0.5) / 0.42, (cv - 0.12) / 0.7);
    if dx * dx + dy * dy < 1.0 {
        let col = PASTELS[noise(&[a.floor() as i64, b.floor() as i64, 61]) as usize % PASTELS.len()];
        return if dy > 0.75 && dx.abs() < 0.3 { shade(col, 1.08) } else { col };
    }
    [236, 232, 238]
}

/// Her closet, along the module's wall: shelf on shelf of shoulder pads.
static CLOSET: LazyLock<Mesh> = LazyLock::new(|| cube([-1.4, 0.2, -1.0], [-1.3, 2.1, 3.0], one(Side::Right, textured(pads), color([200, 196, 204])), false));

/// Her closet: the camera along a wall of shoulder pads, her showing it off.
fn closet(sc: &Sc, t: f32, when: f32, c: &Ctx) -> Rows {
    let k = ease(t / 6.0);
    let cam = handheld(sc, lerp([0.7, 1.45, -1.7], [0.35, 1.35, -1.1], k), lerp([-1.1, 1.2, 1.0], [-1.0, 1.15, 1.6], k), when);
    let wave = (when * 4.0).sin();
    let pose = news::Pose { talk: beat(when), tilt: 0.06 * wave, arms: [(1.0, 1.2 + 0.1 * wave, 0.15), (0.3, 0.3, 1.4)], ..news::Pose::default() };
    let host = her(Ep::Mellow, [0.35, 0.0, 1.0], (0.35, 0.0), &pose, [(0.0, 0.0); 2]);
    let mut fr = Frame::new(sc.rw, sc.rh, solid([40, 40, 44]));
    fr.draw(&with(with(HALL.clone(), CLOSET.clone()), host), &cam, 0.6, c);
    let mut rows = lens(fr, sc);
    if t >= 2.4 {
        reel::top(&mut rows, sc, t::CRIB3_PADS.t(), 2);
    } else if t >= 0.6 {
        reel::top(&mut rows, sc, t::CRIB3_CLOSET.t(), 1);
    }
    rows
}

/// Her hair: cans of hairspray adrift round her, one in her hand, and the module filling with its cloud.
fn hairspray(sc: &Sc, t: f32, when: f32, c: &Ctx) -> Rows {
    let cam = handheld(sc, [0.45, 1.6, -1.55], [0.0, 1.7, 0.6], when);
    let spray = (t * 2.0).fract() < 0.6;
    let pose = news::Pose { nod: 0.08, tilt: -0.1, talk: beat(when), arms: [(2.6, 0.5, 0.9), (0.4, 0.3, 0.6)], ..news::Pose::default() };
    let mut m = with(HALL.clone(), her(Ep::Mellow, [0.0, 0.0, 0.7], (0.0, 0.0), &pose, [(0.0, 0.0); 2]));
    // Cans, turning round her, tumbling.
    for i in 0..8i64 {
        let a = i as f32 * PI / 4.0 + when * 0.5;
        let r = 0.75 + 0.15 * (noise(&[i, 51]) as f32 / 255.0);
        let p = [r * a.cos(), 1.1 + 0.9 * (noise(&[i, 52]) as f32 / 255.0), 0.7 + r * a.sin()];
        m.extend(place(&CAN, [1.0; 3], [when * (0.8 + i as f32 * 0.1), 0.0, when * 0.6 + i as f32], p));
    }
    m.extend(place(&CAN, [1.0; 3], [0.0, 0.0, -0.6], [-0.42, 2.0, 0.55]));
    let mut fr = Frame::new(sc.rw, sc.rh, solid([40, 40, 44]));
    fr.draw(&m, &cam, 0.6, c);
    // The cloud: more of it the longer she goes, till the room's white.
    let puffs = ((t * 9.0) as i64).min(48);
    for i in 0..puffs {
        let age = t - i as f32 / 9.0;
        let (h1, h2, h3) = (noise(&[i, 53]) as f32 / 255.0, noise(&[i, 54]) as f32 / 255.0, noise(&[i, 55]) as f32 / 255.0);
        let p = [(h1 - 0.5) * 2.4, 0.8 + h2 * 1.6, 0.2 + h3 * 1.4];
        fr.blob(&cam, p, 0.08 + 0.05 * age.min(3.0), mix([250, 250, 252], [196, 198, 206], h3));
    }
    if spray {
        for i in 0..4 {
            fr.blob(&cam, [-0.32 + 0.06 * i as f32, 2.05 - 0.04 * i as f32, 0.6], 0.03 + 0.02 * i as f32, WHITE);
        }
    }
    let mut rows = lens(fr, sc);
    if t >= 2.8 {
        reel::top(&mut rows, sc, t::CRIB3_HAZARD.t(), 2);
    } else if t >= 0.5 {
        reel::top(&mut rows, sc, t::CRIB3_SPRAY.t(), 2);
    }
    rows
}

/// The Cupola: down through its round window at Earth turning under it, her silhouette at its edge, her hair and all.
fn cupola(sc: &Sc, t: f32, when: f32, c: &Ctx) -> Rows {
    let w = reel::handheld(when, 0.6);
    let a = 0.6 + when * 0.04;
    let look = [0.35 * a.sin(), -1.0, 0.35 * a.cos()];
    let eye = mul(w, 2.0);
    let cam = sc.cam(eye, add(eye, look), 60.0);
    let mut fr = Frame::new(sc.rw, sc.rh, sky(&cam, Some([0.0, -1.0, 0.0]), 1.15));
    // Her, black against the light off Earth, her tower of hair and all, at the window's edge.
    let pose = news::Pose { nod: -0.6, tilt: 0.15, ..news::Pose::default() };
    let (side, ahead) = (norm([look[2], 0.0, -look[0]]), norm([look[0], 0.0, look[2]]));
    let host: Mesh = place(&news::host(&MELLOW_HOME, &pose), [1.0; 3], [0.0, a + PI / 2.0, 0.0], add(add(add(eye, mul(side, -0.45)), mul(ahead, 0.55)), [0.0, -2.45, 0.0]));
    let shadow: Mesh = host.into_iter().map(|f| pms_draw::solid::Face { mat: color([8, 8, 12]).unlit(), ..f }).collect();
    fr.draw(&shadow, &cam, 1.0, c);
    reel::fisheye(&mut fr, LENS * 0.6);
    let mut rows = reel::done(&fr, sc);
    reel::porthole(&mut rows, sc, 0.9, [196, 198, 208]);
    rows.bug(sc.t);
    // Up till the act break, which freezes on the view alone.
    if (2.6..5.4).contains(&t) {
        reel::top(&mut rows, sc, t::CRIB3_VIEW.t(), 2);
    } else if (0.5..2.6).contains(&t) {
        reel::top(&mut rows, sc, t::CRIB3_CUPOLA.t(), 1);
    }
    rows
}

/// Where her lipstick's left its mark on the bag.
const KISS: V3 = [-0.42, 1.22, 0.61];

/// Her baby: the drinking water's bag, big, at its real level; she kisses it, and leaves her lipstick on it.
fn baby(sc: &Sc, t: f32, when: f32, drinking: f32, c: &Ctx) -> Rows {
    let k = ease(t / 5.0);
    let cam = handheld(sc, lerp([0.35, 1.45, -1.95], [0.25, 1.4, -1.45], k), [-0.3, 1.3, 0.6], when);
    let bag = cube([-1.0, 0.55, 0.62], [0.2, 2.0, 0.9], one(Side::Front, textured(water_bag).unlit(), color([196, 212, 232])), false);
    let kiss = ease((t - 0.6) / 0.4) * (1.0 - ease((t - 1.5) / 0.4));
    let pose = news::Pose { nod: -0.15 * kiss, tilt: -0.2 * kiss, arms: [(1.3, 0.3 + 0.3 * kiss, 0.6), (1.3, 0.3 + 0.3 * kiss, 0.6)], ..news::Pose::default() };
    let host = her(Ep::Mellow, [0.62 - 0.7 * kiss, 0.0, 0.3 + 0.12 * kiss], (1.1 - 0.3 * kiss, 0.0), &pose, [(0.0, 0.0); 2]);
    let water = Ctx { tank: drinking, ..*c };
    let mut fr = Frame::new(sc.rw, sc.rh, solid([40, 40, 44]));
    fr.draw(&with(with(HALL.clone(), bag), host), &cam, 0.6, &water);
    if t >= 1.3 {
        let [x, y, z] = cam.screen(KISS);
        if z > 0.1 {
            let r = 0.035 / z * cam.big_f;
            fr.disc(x - r * 0.7, y, r, [210, 30, 80]);
            fr.disc(x + r * 0.7, y, r, [210, 30, 80]);
            fr.disc(x, y + r * 0.8, r * 0.9, [210, 30, 80]);
        }
        for i in 0..2 {
            let age = (t - 1.3 - i as f32 * 0.7).rem_euclid(1.4);
            let [hx, hy, hz] = cam.screen([-0.2 + 0.2 * i as f32, 1.5 + age * 0.3, 0.4]);
            if hz > 0.1 {
                heart(&mut fr, hx, hy, (2.4 - age) * sc.s);
            }
        }
    }
    let mut rows = lens(fr, sc);
    if t >= 2.6 {
        reel::top(&mut rows, sc, &t::CRIB3_DRINK.with(&[("level", &reel::percent(drinking))]), 3);
    } else if t >= 0.4 {
        reel::top(&mut rows, sc, t::CRIB3_BABY.t(), 1);
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    fn show(water: Water) -> Crib {
        Crib { ep: Ep::Tour, water, processor: None, since: None }
    }

    const WATER: Water = Water { urine: 0.29, drinking: 0.67, distilling: false };

    fn episode(ep: Ep) -> Crib {
        Crib { ep, water: WATER, processor: Some(super::super::DISTILLING), since: Some(5 * 3600) }
    }

    #[test]
    fn its_cues_run_in_order_and_it_ends() {
        for ep in EPISODES {
            let cues = ep.cues();
            assert!(cues.windows(2).all(|w| w[0].0 < w[1].0), "{ep:?}");
            assert!(cues.last().is_some_and(|c| c.0 < ep.length()), "{ep:?}");
            assert!((30.0..=40.0).contains(&ep.length()), "{ep:?}");
            // Its act break is at a cut, after the opening's done.
            assert!(cues.iter().any(|c| c.0 == ep.act_break()) && ep.act_break() > 15.0, "{ep:?}");
        }
    }

    #[test]
    fn it_plays_through_holding_still_between_pictures() {
        reel::try_out(show(WATER), 400);
        // YOU ARE WATCHING's over shots at 7.5 a second: it moves in their pictures, and costs nothing.
        assert_eq!(reel::sent(show(WATER)), reel::sent(reel::Unwatched(show(WATER))));
        println!("Tour: {} pictures", reel::sent(show(WATER)));
        for ep in [Ep::Crypt, Ep::Mellow] {
            reel::try_out(episode(ep), 400);
            let (with, without) = (reel::sent(episode(ep)), reel::sent(reel::Unwatched(episode(ep))));
            assert_eq!(with, without, "{ep:?}");
            println!("{ep:?}: {with} pictures");
        }
    }

    #[test]
    fn you_are_watching_is_done_before_each_episodes_act_break() {
        use crate::lang::ptv as p;
        for ep in EPISODES {
            let (from, title) = episode(ep).marquee().unwrap();
            for language in 0..pms_lang::LANGUAGES.len() {
                for (w, h) in [(85, 48), (107, 60), (128, 72), (170, 96), (64, 48)] {
                    let sc = Sc::new(w, h);
                    let long = (0..).find(|n| reel::crawl_at(&sc, p::WATCHING.of(language), title.of(language), *n).is_none() && *n > 0).unwrap();
                    assert!(from + long as f32 / 15.0 <= ep.act_break(), "{ep:?} {w}x{h}: {long} frames from {from} s");
                }
            }
        }
    }

    #[test]
    fn the_episodes_are_dealt_round_by_the_day() {
        // Each time it's the feature, the next episode, and none again till all have been.
        let day = 20_000;
        let turns: Vec<usize> = (0..24).filter(|h| super::super::feature(day, *h) == "crib").map(|h| reel::episode_on("crib", EPISODES.len(), 13, day, h)).collect();
        assert!(turns.len() >= EPISODES.len(), "{turns:?}");
        for round in turns.chunks(EPISODES.len()).filter(|r| r.len() == EPISODES.len()) {
            let mut seen = round.to_vec();
            seen.sort_unstable();
            assert_eq!(seen, (0..EPISODES.len()).collect::<Vec<_>>(), "{turns:?}");
        }
    }

    #[test]
    fn riki_says_where_her_band_is() {
        let at = |ep: Crib| reel::picture(&ep, (27.0 * 15.0) as usize, 85, 48);
        let touring = at(episode(Ep::Crypt));
        let resting = at(Crib { processor: Some(32), ..episode(Ep::Crypt) });
        let rehab = at(Crib { processor: Some(8), ..episode(Ep::Crypt) });
        assert!(touring != resting && resting != rehab && touring != rehab);
        // Mellow's baby is at its level.
        let bag = |drinking: f32| reel::picture(&Crib { water: Water { drinking, ..WATER }, ..episode(Ep::Mellow) }, 26 * 15, 85, 48);
        let blue = |p: &[Rgb]| p.iter().filter(|c| c[2] > 180 && c[0] < 90).count();
        assert!(blue(&bag(0.95)) > blue(&bag(0.1)) + 10);
    }

    #[test]
    fn the_fridge_and_the_tank_are_at_their_levels() {
        // The fridge, its door open: more blue the fuller the drinking water.
        let fridge = |drinking: f32| reel::picture(&show(Water { drinking, ..WATER }), 18 * 15, 85, 48);
        let blue = |p: &[Rgb]| p.iter().filter(|c| c[2] > 180 && c[0] < 90).count();
        assert!(blue(&fridge(0.95)) > blue(&fridge(0.1)) + 10);
        let tank = |urine: f32| reel::picture(&show(Water { urine, ..WATER }), 31 * 15, 85, 48);
        let pee = |p: &[Rgb]| p.iter().filter(|c| c[0] > 200 && c[1] > 160 && c[2] < 90).count();
        assert!(pee(&tank(0.9)) > pee(&tank(0.1)) + 10);
        // Draining, it says so.
        assert_ne!(tank(0.29), reel::picture(&show(Water { distilling: true, ..WATER }), 31 * 15, 85, 48));
    }
}
