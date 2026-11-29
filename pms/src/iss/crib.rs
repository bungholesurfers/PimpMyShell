//! CRIB IN ORBIT, a show of PTV's (after the 2000 house tours, not a frame of them): the astronaut's tour of his crib, through a
//! fisheye, hand-held. The hatch swings open on him; the station from outside; the bathroom, WHERE THE MAGIC HAPPENS, a throne
//! in 80s dusty rose on seafoam tiles; the fridge, the drinking water at its real level; the garage, the Soyuz at the window;
//! his pride and joy, the urine tank at its real level, hugged; and the hatch slammed on us. PTV's sting. 36 s.
//!
//! The hand-held wobble is sines of the time, the fisheye a pass on the picture before it's halved (reel.rs).

use std::sync::LazyLock;

use super::Now;
use super::bumps::{P_FULL, PEE, Pose, Prop, Rows, SIGNED, Sc, TANK, WHITE, astronaut, drop_from_foot, rest_cam, scrawl, sky, with};
use super::reel::{self, Reel, Water};
use super::solid::{Cam, Ctx, Frame, Mesh, Rgb, Side, V3, add, all, at, color, cube, ease, lerp, mix, mul, noise, norm, one, only, place, shade, textured};
use super::throne::{Kit, MAUVE, commode};
use crate::lang::ptv_shows as t;

const ROSE: Rgb = [208, 148, 158];
const TILE: Rgb = [124, 198, 172];
const GROUT: Rgb = [228, 230, 222];
const PANEL: Rgb = [214, 214, 206];
const SEAM: Rgb = [160, 160, 154];
const RAIL: Rgb = [96, 112, 160];
const HEART: Rgb = [255, 90, 150];
const LENS: f32 = 0.32;

/// The station's walls inside: off-white panels, their seams, a handrail, and here and there something stowed.
fn module_wall(_: &Ctx, _: [i32; 2], _u: f32, _v: f32, o: V3) -> Rgb {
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

/// An 80s bathroom's: seafoam tiles, a mauve border.
fn tiles(_: &Ctx, _: [i32; 2], _u: f32, _v: f32, o: V3) -> Rgb {
    let (a, b) = ((o[0] + o[2]) / 0.22, o[1] / 0.22);
    if a.rem_euclid(1.0) < 0.1 || b.rem_euclid(1.0) < 0.1 {
        return GROUT;
    }
    if (4.0..5.0).contains(&b) { MAUVE } else { TILE }
}

fn checks(_: &Ctx, _: [i32; 2], _u: f32, _v: f32, o: V3) -> Rgb {
    if ((o[0] / 0.3).floor() as i64 + (o[2] / 0.3).floor() as i64) % 2 != 0 { [40, 40, 46] } else { [226, 226, 230] }
}

/// A room of the station, the camera in it, its walls as `wall` says.
fn module(wall: super::solid::Tex, floor: super::solid::Tex) -> Mesh {
    let w = textured(wall);
    let mut m = cube([-1.4, -0.1, -3.0], [1.4, 0.0, 4.0], only(Side::Top, textured(floor)), false);
    m.extend(cube([-1.4, 2.3, -3.0], [1.4, 2.4, 4.0], only(Side::Bottom, textured(module_wall)), false));
    m.extend(cube([-1.5, 0.0, -3.0], [-1.4, 2.3, 4.0], only(Side::Right, w), false));
    m.extend(cube([1.4, 0.0, -3.0], [1.5, 2.3, 4.0], only(Side::Left, w), false));
    m.extend(cube([-1.5, 0.0, 4.0], [1.5, 2.3, 4.1], only(Side::Front, w), false));
    m.extend(cube([-1.5, 0.0, -3.1], [1.5, 2.3, -3.0], only(Side::Back, w), false));
    m
}

static HALL: LazyLock<Mesh> = LazyLock::new(|| module(module_wall, module_wall));
static BATHROOM: LazyLock<Mesh> = LazyLock::new(|| module(tiles, checks));

/// The hatch's door: a round window, a handle.
fn hatch_face(_: &Ctx, _: [i32; 2], u: f32, v: f32, _o: V3) -> Rgb {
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
static BULKHEAD: LazyLock<Mesh> = LazyLock::new(|| {
    let wall = all(color([196, 198, 206]));
    let mut m = cube([-1.4, 0.0, -0.06], [-0.55, 2.3, 0.06], &wall, false);
    m.extend(cube([0.55, 0.0, -0.06], [1.4, 2.3, 0.06], &wall, false));
    m.extend(cube([-0.55, 1.6, -0.06], [0.55, 2.3, 0.06], &wall, false));
    m.extend(cube([-0.55, 0.0, -0.06], [0.55, 0.2, 0.06], &wall, false));
    m
});

/// The hatch, swung `a` open toward us on its hinge, at the way through's left.
fn hatch(a: f32) -> Mesh {
    let door = cube([0.0, 0.2, -0.1], [1.1, 1.6, -0.04], one(Side::Front, textured(hatch_face), color([170, 172, 182])), false);
    place(&door, [1.0; 3], [0.0, a, 0.0], [-0.55, 0.0, 0.0])
}

/// The drinking water's bag, its level `Ctx::tank`.
fn water_bag(c: &Ctx, _: [i32; 2], u: f32, v: f32, _o: V3) -> Rgb {
    if !(0.08..0.92).contains(&u) || !(0.06..0.94).contains(&v) {
        return [210, 222, 236];
    }
    let level = (v - 0.06) / 0.88;
    if level < c.tank { if (u * 7.0 + level * 3.0).sin() > 0.85 { [120, 180, 250] } else { [40, 110, 220] } } else { [196, 212, 232] }
}

/// The fridge's door: white, with a PTV magnet.
fn fridge_door(_: &Ctx, _: [i32; 2], u: f32, v: f32, _o: V3) -> Rgb {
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

fn solar(_: &Ctx, _: [i32; 2], u: f32, v: f32, _o: V3) -> Rgb {
    if (u * 3.0).rem_euclid(1.0) < 0.08 || (v * 8.0).rem_euclid(1.0) < 0.1 { [190, 160, 70] } else { [30, 44, 116] }
}

/// The Soyuz, docked at a port on the left: its orbital module, its bell of a descent module, its service module and wings.
static SOYUZ: LazyLock<Mesh> = LazyLock::new(|| {
    let mut m = cube([-3.2, -0.26, -0.26], [-1.5, 0.26, 0.26], all(color([200, 200, 206])), false);
    m.extend(cube([-1.5, -0.4, -0.4], [-0.85, 0.4, 0.4], all(color([150, 160, 118])), false));
    m.extend(cube([-0.85, -0.5, -0.5], [-0.25, 0.5, 0.5], all(color([132, 128, 104])), false));
    m.extend(cube([-0.25, -0.46, -0.46], [0.7, 0.46, 0.46], all(color([206, 206, 212])), false));
    m.extend(cube([0.0, -0.48, -0.48], [0.12, 0.48, 0.48], all(color([70, 70, 80])), false));
    m.extend(cube([0.7, -0.22, -0.22], [0.9, 0.22, 0.22], all(color([60, 60, 66])), false));
    for (y0, y1) in [(0.46, 1.9), (-1.9, -0.46)] {
        m.extend(cube([0.15, y0, -0.02], [0.6, y1, 0.02], one(Side::Front, textured(solar), color([90, 90, 100])), false));
    }
    m
});

/// The station's wall round a window, drawn on the picture before the lens: `wx`, `wy` where the window is, moved by the hand.
fn window(fr: &mut Frame, sc: &Sc, wx: f32, wy: f32) {
    let (rw, rh) = (fr.rw as f32, fr.rh as f32);
    let (cx, cy, hw, hh, r) = (rw / 2.0 + wx, rh / 2.0 + wy, rw * 0.32, rh * 0.34, rh * 0.16);
    for y in 0..fr.rh {
        for x in 0..fr.rw {
            let (dx, dy) = (((x as f32 + 0.5 - cx).abs() - (hw - r)).max(0.0), ((y as f32 + 0.5 - cy).abs() - (hh - r)).max(0.0));
            let d = dx.hypot(dy) - r;
            if d > 0.0 {
                let c = if d < 3.0 * sc.s {
                    [60, 62, 72]
                } else if d < 7.0 * sc.s {
                    [150, 152, 162]
                } else if ((y as f32 / sc.s) as i64 % 30) < 2 || ((x as f32 / sc.s) as i64 % 44) < 2 {
                    SEAM
                } else {
                    PANEL
                };
                fr.c[y * fr.rw + x] = shade(c, 0.85);
            }
        }
    }
}

/// A heart, drawn over the picture at (`x`, `y`), `r` across a lobe.
fn heart(fr: &mut Frame, x: f32, y: f32, r: f32) {
    fr.disc(x - r * 0.8, y, r, HEART);
    fr.disc(x + r * 0.8, y, r, HEART);
    for k in 0..4 {
        let k = k as f32;
        fr.disc(x, y + r * 0.6 + k * r * 0.35, r * (1.3 - k * 0.3), HEART);
    }
}

const LENGTH: f32 = 36.0;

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

/// The show, with the station's water as it was when it began.
struct Crib {
    water: Water,
}

/// CRIB IN ORBIT, now.
pub(crate) fn crib(now: &Now) -> Box<dyn super::Bump> {
    reel::roll(Crib { water: Water::of(now) })
}

fn start(shot: Shot) -> f32 {
    CUES.iter().find(|c| c.2 == shot).map_or(0.0, |c| c.0)
}

impl Reel for Crib {
    type Shot = Shot;

    fn cues(&self) -> &'static [(f32, f32, Shot)] {
        &CUES
    }

    fn length(&self) -> f32 {
        LENGTH
    }

    fn draw(&self, shot: Shot, t: f32, sc: &Sc) -> Rows {
        let when = start(shot) + t;
        let c = Ctx { t: when, f: (when * 15.0) as i64, tank: self.water.urine, ..Ctx::default() };
        match shot {
            Shot::Hatch | Shot::Hello => hello(sc, shot == Shot::Hello, t, when, &c),
            Shot::Outside => outside(sc, t, &c),
            Shot::Bathroom => bathroom(sc, t, when, &c),
            Shot::Fridge => galley(sc, t, when, self.water.drinking, &c),
            Shot::Garage => garage(sc, t, when, &c),
            Shot::Tank => tank(sc, t, when, &self.water, &c),
            Shot::Slam | Shot::Out => slam(sc, shot == Shot::Out, t, when, &c),
            Shot::Sting => sting(sc, t, &c),
        }
    }
}

/// A hand-held camera at `eye` looking at `target`, its wobble `when` seconds in, wide for the fisheye.
fn handheld(sc: &Sc, eye: V3, target: V3, when: f32) -> Cam {
    let w = reel::handheld(when, 1.0);
    sc.cam(add(eye, w), add(target, [w[1] * 1.5, w[0] * 1.2, 0.0]), 72.0)
}

/// Through the lens, halved, with the bug.
fn lens(mut fr: Frame, sc: &Sc) -> Rows {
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
    let mut fr = Frame::new(sc.rw, sc.rh, |_, _| [40, 40, 44]);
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
    let wide = (line.chars().count() as i64 * 4 - 1) * sc.dot;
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

/// The bathroom: pushing in on the throne, him patting its tank like a car's hood; the magic rising out of it.
fn bathroom(sc: &Sc, t: f32, when: f32, c: &Ctx) -> Rows {
    let k = ease(t / 6.0);
    let cam = handheld(sc, lerp([0.95, 1.45, -2.0], [0.55, 1.25, -1.25], k), [0.1, 0.75, 0.3], when);
    let pat = (when * 7.0).sin().abs();
    let pose = Pose { yaw: -0.35, arms: [(1.25 + 0.25 * pat, -0.55), (0.15, 0.25)], prop: Prop::None, shades: Some(0.0), ..Pose::default() };
    let guy = astronaut([0.7, 0.0, 0.25], &pose);
    let throne = commode(&Kit::plain(color(ROSE)));
    let mut fr = Frame::new(sc.rw, sc.rh, |_, _| [40, 40, 44]);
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
    let mut fr = Frame::new(sc.rw, sc.rh, |_, _| [40, 40, 44]);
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
    let mut fr = Frame::new(sc.rw, sc.rh, |_, _| [40, 40, 44]);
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

/// He backs out through the hatch and slams it on us; NOW GET OUT.
fn slam(sc: &Sc, out: bool, t: f32, when: f32, c: &Ctx) -> Rows {
    let shut = if out { 1.0 } else { ease((t - 0.35) / 0.45) };
    let bump = if out { 0.0 } else { 0.06 * (-(t - 0.8).max(0.0) * 9.0).exp() * ((t - 0.8).max(0.0) * 40.0).sin() * f32::from(u8::from(t >= 0.8)) };
    let cam = handheld(sc, [0.1, 1.05 + bump, -1.2], [0.0, 0.95 + bump, 0.5], if out { 33.3 } else { when });
    let back = ease(t / 0.5);
    let pose = Pose { arms: [(0.1, 0.2), (0.6 + 0.8 * back, 0.3)], prop: Prop::None, shades: Some(0.0), walk: Some(-t * 9.0), ..Pose::default() };
    let guy = astronaut([0.0, 0.0, 0.5 + 0.9 * back], &pose);
    let mut fr = Frame::new(sc.rw, sc.rh, |_, _| [40, 40, 44]);
    fr.draw(&with(with(with(HALL.clone(), BULKHEAD.clone()), hatch(1.75 * (1.0 - shut))), guy), &cam, 0.6, c);
    let mut rows = lens(fr, sc);
    if out {
        let y = rows.h / 2 - 9 * sc.dot;
        reel::caption(&mut rows, sc, t::CRIB_OUT.t(), 1, y);
    }
    rows
}

/// PTV's sting: the P drops in on the dark, it's signed, and it drips.
fn sting(sc: &Sc, t: f32, c: &Ctx) -> Rows {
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

#[cfg(test)]
mod tests {
    use super::*;

    fn show(water: Water) -> Crib {
        Crib { water }
    }

    const WATER: Water = Water { urine: 0.29, drinking: 0.67, distilling: false };

    #[test]
    fn its_cues_run_in_order_and_it_ends() {
        assert!(CUES.windows(2).all(|w| w[0].0 < w[1].0));
        assert!(CUES.last().is_some_and(|c| c.0 < LENGTH));
        assert!((30.0..=40.0).contains(&LENGTH));
    }

    #[test]
    fn it_plays_through_holding_still_between_pictures() {
        reel::try_out(show(WATER), 400);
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
