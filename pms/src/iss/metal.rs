//! HEADBLADDERS BALL, on Number One: the late-night metal show, where the pyro's pee yellow and the headbanging is a full
//! bladder. Lightning, then the chrome logo (spikes off its letters) over a wall of flame; PJ Riki Tinkle (long black hair,
//! leather, shades) headbangs, horns up, as flame jets go off along the stage; and the band's DISTILLATOR: the station's urine
//! processor, its drum turning while it's distilling, and its song what it's doing (BOILING POINT, STANDBY ME). Then the
//! verdict on the tank (BREWTAL; DOOM at 90% and over, VOID under 10), and a goodbye. About 20 s.
//!
//! What moves costs: the flames at 8 to 12 frames a second while they burn, the headbanging at 6, the drum at 5 while it
//! turns, and the captions a picture each; nothing between. The strobe's red is never more than twice a second.

use std::f32::consts::PI;
use std::sync::LazyLock;

use super::bumps::{Rows, Sc, halved, solid};
use super::news::{Beat, Hair, Look, PEE, Paint, Pose, RED, Show, WHITE, band, chrome_text, host, still, text_width};
use pms_draw::solid::{Cam, Ctx, Frame, Mesh, Rgb, Side, add, all, color, cube, ease, mix, noise, one, place, textured, turn};
use super::{Bump, DISTILLING, Now};
use crate::lang::ptv_news as t;

const STEEL: Rgb = [168, 174, 190];
pub(super) const LEATHER: Rgb = [34, 32, 38];
/// Her boots.
pub(super) const BOOTS: Rgb = [16, 14, 18];
const STAGE: Rgb = [24, 22, 26];

/// PJ Riki Tinkle.
pub(super) const RIKI: Look = Look { skin: [214, 164, 122], hair: [22, 18, 24], style: Hair::Long, jacket: LEATHER, shirt: [120, 120, 130], rolled: false };

/// A beat of the show.
enum What {
    /// The open: lightning, then the logo over the flames; and the logo as the flames die down, to close.
    Open { lightning: bool },
    Close,
    /// The host: banging (a frame down, a frame up), horns up and the pyro going, or just there, talking; with a caption.
    Host { bang: bool, horns: bool, pyro: bool, lines: [String; 2] },
    /// The band: the processor, its drum turning or not, with a caption.
    Band { lines: [String; 2] },
    /// The pit: in the crowd, hand-held, a toilet crowd-surfed over their heads.
    Pit { lines: [String; 2] },
    /// The shred: her air guitar, the drum turning faster, the shred-o-meter filling to the tank's level.
    Shred { lines: [String; 2] },
    /// The world premiere video: her on the black throne in the wind, pyro, the camera going round her; and its credit.
    Video { credit: [String; 3] },
}

/// The show's new beats, one dealt into each: the pit, or the shred.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Extra {
    Pit,
    Shred,
}

const EXTRAS: [Extra; 2] = [Extra::Pit, Extra::Shred];

struct Metal {
    /// How full the tank is, 0 to 1: the flames' tips go from red (empty) to pee (full).
    tank: f32,
    distilling: bool,
    /// The processor's light.
    light: Rgb,
}

/// The flames' colors, from the root (0) to the tip (1).
fn flame(k: f32, tank: f32, n: i64) -> Rgb {
    let tip = mix([230, 40, 20], PEE, tank);
    if k < 0.2 {
        [255, 250, 220]
    } else if k < 0.55 {
        if n & 1 == 0 { PEE } else { [255, 236, 110] }
    } else {
        mix(PEE, tip, (k - 0.55) / 0.45)
    }
}

/// A flame jet from `at`, `power` of its height (0 to 1), its flicker frame `f`.
pub(super) fn jet(fr: &mut Frame, cam: &Cam, at: [f32; 3], power: f32, f: i64, which: i64, tank: f32) {
    if power <= 0.02 {
        return;
    }
    let n = 12;
    for i in (0..n).rev() {
        let k = i as f32 / n as f32;
        let wob = (noise(&[i, which, f]) as f32 / 255.0 - 0.5) * 0.12 * k;
        let p = [at[0] + wob, at[1] + k * 1.8 * power, at[2]];
        let r = (0.16 * (1.0 - k * 0.8) + noise(&[i, which, f, 2]) as f32 / 255.0 * 0.05) * power.sqrt();
        fr.blob(cam, p, r, flame(k, tank, noise(&[i, f])));
    }
}

/// A wall of flame along the bottom of the picture, `power` high: for the open.
fn wall(fr: &mut Frame, cam: &Cam, power: f32, f: i64, tank: f32) {
    for j in 0..20i64 {
        let x = -2.66 + j as f32 * 0.28;
        let h = power * (0.5 + noise(&[j, f, 5]) as f32 / 255.0 * 0.6);
        jet(fr, cam, [x, -1.25, 0.0], h, f, j, tank);
    }
}

pub(super) fn grille(_: &Ctx, _: [i32; 2], u: f32, v: f32, _o: [f32; 3]) -> Rgb {
    // Two speakers, one over the other.
    let (fu, fv) = (u - 0.5, (v * 2.0).rem_euclid(1.0) - 0.5);
    let r = fu * fu + fv * fv;
    if !(0.06..0.94).contains(&u) || !(0.04..0.96).contains(&v) {
        [60, 58, 64]
    } else if r < 0.012 {
        [70, 70, 78]
    } else if r < 0.13 {
        [14, 14, 16]
    } else {
        [34, 34, 38]
    }
}

pub(super) fn stage_top(_: &Ctx, _: [i32; 2], _u: f32, _v: f32, o: [f32; 3]) -> Rgb {
    if ((o[0] / 0.4).floor() as i64 + (o[2] / 0.4).floor() as i64) % 2 != 0 { [40, 10, 12] } else { [16, 14, 18] }
}

/// The stage: its floor, a stack of amps either side, and the stage's front, as high as the host's waist.
static STAGE_SET: LazyLock<Mesh> = LazyLock::new(|| {
    let mut set = cube([-4.0, -0.1, -1.0], [4.0, 0.0, 3.0], one(Side::Top, textured(stage_top), color(STAGE)), false);
    for x in [-1.75f32, 1.15] {
        for (y0, y1) in [(0.0, 0.8), (0.8, 1.6), (1.6, 2.4)] {
            set.extend(cube([x, y0, 0.6], [x + 0.6, y1 - 0.03, 1.0], one(Side::Front, textured(grille).unlit(), color([50, 48, 54])), false));
        }
    }
    set.extend(cube([-3.0, 0.0, -0.7], [3.0, 0.42, -0.45], one(Side::Front, color([20, 18, 22]), color([90, 20, 24])), false));
    set.extend(cube([-3.0, 0.4, -0.72], [3.0, 0.44, -0.43], all(color(RED).unlit()), false));
    set
});

pub(super) fn facet(c: &Ctx, param: [i32; 2], u: f32, v: f32, _o: [f32; 3]) -> Rgb {
    if param[0] % 2 == 1 {
        // A window on the pee, boiling.
        if (0.08..0.92).contains(&u) && (0.15..0.85).contains(&v) {
            let b = noise(&[(u * 9.0) as i64, (v * 5.0) as i64, c.f]);
            return if b > 225 { [255, 244, 170] } else { PEE };
        }
        return [90, 94, 106];
    }
    if (u * 6.0).rem_euclid(1.0) < 0.1 && (v < 0.15 || v > 0.85) { [220, 224, 236] } else { STEEL }
}

/// DISTILLATOR: the urine processor, as the band. A drum turning on its axis (the distillation assembly, as it really is) with
/// windows on the pee, a tank beside it, pipes, and its light; turned `angle`.
pub(super) fn distillator(angle: f32, light: Rgb) -> Mesh {
    let mut m = cube([-1.0, 0.0, -0.5], [1.0, 0.36, 0.5], all(color([70, 72, 84])), false);
    let (r, len) = (0.55f32, 1.3f32);
    let width = 2.0 * r * (PI / 12.0).tan();
    for k in 0..12 {
        let a = angle + k as f32 * PI / 6.0;
        let plate = cube([-len / 2.0, -width / 2.0, -0.03], [len / 2.0, width / 2.0, 0.0], one(Side::Front, textured(facet).with([k, 0]), color([120, 124, 136])), false);
        m.extend(place(&plate, [1.0; 3], [a, 0.0, 0.0], add(turn([0.0, 0.0, -r], [a, 0.0, 0.0]), [0.0, 0.95, 0.0])));
    }
    // Its axle, through hubs at either end, on stands.
    for x in [-len / 2.0 - 0.1, len / 2.0] {
        m.extend(cube([x, 0.8, -0.12], [x + 0.1, 1.1, 0.12], all(color([110, 112, 124])), false));
        m.extend(cube([x + 0.02, 0.36, -0.06], [x + 0.08, 0.8, 0.06], all(color([90, 92, 104])), false));
    }
    m.extend(cube([0.8, 0.36, -0.2], [1.15, 1.35, 0.2], one(Side::Front, textured(facet).with([1, 0]), color([120, 124, 136])), false));
    m.extend(cube([0.2, 1.5, -0.06], [1.0, 1.58, 0.06], all(color(STEEL)), false));
    m.extend(cube([0.93, 1.35, -0.06], [1.01, 1.58, 0.06], all(color(STEEL)), false));
    m.extend(cube([-0.18, 0.12, -0.52], [0.18, 0.26, -0.5], all(color(light).unlit()), false));
    m
}

/// The camera on the host, and on the band.
fn host_cam(sc: &Sc) -> Cam {
    sc.cam([0.0, 1.3, -2.8], [0.0, 1.06, 0.0], 30.0)
}

/// Behind the host, a glow of stage light, so they stand out black against it: red, or the strobe's brighter red.
fn glow(sc: &Sc, strobe: bool) -> super::bumps::Paint {
    let middle = if strobe { [210, 30, 40] } else { [120, 26, 70] };
    super::bumps::Paint::Glow { rw: sc.rw, rh: sc.rh, c1: middle, c2: [6, 3, 8] }
}

impl Metal {
    fn ctx(f: i64) -> Ctx {
        Ctx { f, ..Ctx::default() }
    }

    fn open(&self, sc: &Sc, lightning: bool, f: i64) -> Rows {
        let cam = sc.cam([0.0, 0.0, -4.0], [0.0, 0.0, 0.0], 45.0);
        if lightning {
            // Dark, the bolt, dark, the bolt again: the flash is the frame after each.
            let lit = f == 1 || f == 4;
            let mut rows = halved(&sc.frame(solid(if lit { [235, 235, 255] } else { [4, 4, 8] })), sc);
            if f == 1 || f == 3 || f == 4 {
                bolt(&mut rows, sc, f);
            }
            return rows;
        }
        let mut fr = sc.frame(solid([6, 2, 4]));
        let power = ease(f as f32 / 6.0) * (1.0 - 0.6 * ease((f as f32 - 12.0) / 8.0));
        wall(&mut fr, &cam, power, f, self.tank);
        let mut rows = halved(&fr, sc);
        if f >= 3 {
            logo(&mut rows, sc);
        }
        rows
    }

    fn stage(&self, sc: &Sc, bang: Option<bool>, horns: bool, pyro: Option<i64>, f: i64) -> Rows {
        let cam = host_cam(sc);
        let strobe = pyro.is_some_and(|p| (p / 3) % 2 == 0 && p < 9);
        let mut fr = sc.frame(glow(sc, strobe));
        let pose = match bang {
            Some(true) => Pose { nod: -0.55, swing: -0.7, arms: [(0.25, 0.15, 0.5), (0.25, 0.15, 0.5)], ..Pose::default() },
            Some(false) => Pose { nod: 0.22, swing: 0.55, arms: [(0.2, 0.2, 0.3), (0.2, 0.2, 0.3)], ..Pose::default() },
            None if horns => Pose { nod: -0.1, swing: -0.1, talk: true, arms: [(2.85, 0.3, 0.1), (2.85, 0.3, 0.1)], horns: [true, true], ..Pose::default() },
            None => Pose { talk: f == 0, nod: if f == 0 { -0.08 } else { 0.0 }, arms: [(0.15, 0.12, 0.2), (2.75, 0.3, 0.1)], horns: [false, true], ..Pose::default() },
        };
        let mut mesh = STAGE_SET.clone();
        mesh.extend(place(&host(&RIKI, &pose), [1.0; 3], [0.0; 3], [0.0, 0.42, 0.0]));
        fr.draw(&mesh, &cam, if strobe { 0.75 } else { 0.55 }, &Metal::ctx(f));
        if let Some(p) = pyro {
            let power = ease(p as f32 / 3.0) * (1.0 - ease((p as f32 - 7.0) / 4.0));
            // Behind the host, between them and the amps: they stand black against it.
            for (i, x) in [-1.1f32, -0.68, 0.68, 1.1].into_iter().enumerate() {
                jet(&mut fr, &cam, [x, 0.3, 0.45], power, p, i as i64, self.tank);
            }
        }
        halved(&fr, sc)
    }

    fn band(&self, sc: &Sc, f: i64) -> Rows {
        let cam = sc.cam([0.6, 1.5, -3.6], [0.0, 0.9, 0.0], 36.0);
        let mut fr = sc.frame(glow(sc, false));
        let turn = if self.distilling { f as f32 * PI / 16.0 } else { 0.0 };
        let mut mesh = STAGE_SET.clone();
        mesh.extend(place(&distillator(turn, self.light), [1.0; 3], [0.0, -0.25, 0.0], [0.0, 0.0, 0.1]));
        fr.draw(&mesh, &cam, 0.55, &Metal::ctx(f));
        // Steam off its top, while it's cooking.
        if self.distilling {
            for i in 0..5i64 {
                let k = ((f + i * 3) % 15) as f32 / 15.0;
                fr.blob(&cam, [0.62 + 0.05 * (i as f32 - 2.0), 1.6 + k * 0.7, 0.1], 0.05 + 0.08 * k, mix([230, 230, 236], [60, 60, 66], k));
            }
        }
        halved(&fr, sc)
    }
}

/// The crowd's suits, a color each, as a festival's.
const CROWD: [Rgb; 6] = [[230, 230, 236], [60, 60, 70], [200, 40, 50], [40, 90, 200], [236, 200, 50], [130, 60, 170]];

impl Metal {
    /// The pit, frame `f` at 6 a second: twelve small astronauts bouncing, each to a beat of its own, a toilet passed over their
    /// heads with one of them on it; hand-held in among them, through a wide lens, the stage glowing beyond.
    fn pit(&self, sc: &Sc, f: i64) -> Rows {
        let t = f as f32 / 6.0;
        let w = super::reel::handheld(t, 1.4);
        let bob = 0.05 * (t * PI * 3.0).sin().abs();
        let cam = sc.cam(add([0.1, 0.5 + bob, -4.4], pms_draw::solid::mul(w, 2.0)), [0.0, 0.62, 0.0], 55.0);
        let mut fr = sc.frame(glow(sc, f % 6 < 2));
        let mut mesh = STAGE_SET.clone();
        mesh.extend(place(&host(&RIKI, &Pose { nod: -0.4, swing: -0.6, arms: [(2.85, 0.3, 0.1); 2], horns: [true; 2], ..Pose::default() }), [1.0; 3], [0.0; 3], [0.0, 0.42, 0.0]));
        for i in 0..12i64 {
            let (col, row) = (i % 4, i / 4);
            let x = -1.35 + col as f32 * 0.9 + (noise(&[i, 81]) as f32 / 255.0 - 0.5) * 0.4 + row as f32 * 0.3;
            let z = -1.5 - row as f32 * 0.6;
            let phase = noise(&[i, 82]) as f32 / 255.0 * 2.0 * PI;
            let up = 0.18 * (t * PI * 2.0 + phase).sin().abs();
            let arms = if noise(&[i, 83]) > 128 { [(2.9, 0.3), (2.9, 0.3)] } else { [(2.7, 0.5), (0.4, 0.2)] };
            // Most to the stage; one in three turned round to us, moshing.
            let turned = noise(&[i, 86]) < 85;
            let yaw = if turned { 0.0 } else { PI } + (noise(&[i, 84]) as f32 / 255.0 - 0.5) * 0.9;
            let fan = super::bumps::astronaut([0.0; 3], &super::bumps::Pose { yaw, arms, prop: super::bumps::Prop::None, nod: if turned { -0.1 } else { 0.2 }, ..super::bumps::Pose::default() });
            let suit = color(CROWD[(noise(&[i, 85]) as usize) % CROWD.len()]);
            mesh.extend(place(&super::throne::suited(fan, suit), [0.55; 3], [0.0; 3], [x, up - 0.25, z]));
        }
        // The toilet, passed over their heads from left to right, one of them sat on it, arms up.
        let k = t / 3.0;
        let tilt = 0.25 * (t * 5.0).sin();
        let mut surf = super::throne::commode(&super::throne::Kit::plain(color([236, 238, 244])));
        surf.extend(super::bumps::astronaut([0.0, -0.29, -0.18], &super::bumps::Pose { sit: true, arms: [(2.9, 0.3), (2.9, 0.3)], prop: super::bumps::Prop::None, nod: 0.25, ..super::bumps::Pose::default() }));
        mesh.extend(place(&surf, [0.5; 3], [tilt * 0.4, 0.3, tilt], [-1.5 + 3.0 * k, 0.88 + 0.05 * (t * 9.0).sin(), -2.2]));
        fr.draw(&mesh, &cam, 0.5, &Metal::ctx(f));
        super::reel::fisheye(&mut fr, 0.4);
        halved(&fr, sc)
    }

    /// The shred, frame `f` at 6 a second: her air guitar, the strumming arm down and up; the band behind her, its drum going
    /// round fast; and the shred-o-meter filling to the tank's level.
    fn shred(&self, sc: &Sc, f: i64) -> Rows {
        let cam = sc.cam([0.3, 1.25, -3.7], [0.0, 1.0, 0.0], 40.0);
        let mut fr = sc.frame(glow(sc, f % 4 == 0));
        let strum = f % 2 == 0;
        let pose = Pose { nod: if strum { -0.3 } else { -0.15 }, swing: if strum { -0.5 } else { 0.2 }, tilt: 0.15, arms: [(1.25, 0.85, 0.35), (0.85, -0.25, if strum { 1.9 } else { 1.2 })], ..Pose::default() };
        let mut mesh = STAGE_SET.clone();
        mesh.extend(place(&distillator(f as f32 * PI / 3.0, self.light), [0.55; 3], [0.0, 0.3, 0.0], [-1.05, 0.0, 0.7]));
        mesh.extend(place(&host(&RIKI, &pose), [1.0; 3], [0.0, -0.2, 0.0], [0.15, 0.42, 0.0]));
        fr.draw(&mesh, &cam, 0.55, &Metal::ctx(f));
        let mut rows = halved(&fr, sc);
        // The meter: up the right of the picture, red at its top, filling to the tank's level.
        let (ox, oy) = super::news::origin(sc);
        let d = sc.dot;
        let (x0, top, foot) = (ox + (56.0 * sc.s) as i64, oy + (6.0 * sc.s) as i64, oy + (30.0 * sc.s) as i64);
        let full = (self.tank * ease(f as f32 / 8.0)).clamp(0.0, 1.0);
        for y in top - d..foot + d {
            for x in x0 - d..x0 + 4 * d + d {
                rows.set(x, y, super::news::INK);
            }
        }
        let lit = foot - ((foot - top) as f32 * full) as i64;
        for y in top..foot {
            let k = (foot - y) as f32 / (foot - top) as f32;
            let col = if y < lit { [40, 30, 36] } else if k > 0.8 { RED } else if k > 0.5 { PEE } else { [60, 220, 90] };
            for x in x0..x0 + 4 * d {
                rows.set(x, y, if (y - top) % (2 * d) < d / 2 + 1 && y >= lit { pms_draw::solid::shade(col, 0.7) } else { col });
            }
        }
        rows
    }

    /// The world premiere video, frame `f` at 8 a second: her on the black throne in a wind machine, hair blowing, pyro either
    /// side, the camera a third of the way round her through a wide lens, at a Dutch angle; and its credit, bottom left.
    fn video(&self, sc: &Sc, credit: &[String; 3], f: i64) -> Rows {
        let t = f as f32 / 8.0;
        let center = [0.0, 0.85, 0.2];
        let eye = super::reel::orbit(center, 3.0, 0.6 - 0.25 * (t / 6.0), -1.05 + 2.1 * t / 6.0);
        let cam = sc.cam(eye, center, 66.0).rolled(0.3);
        let mut fr = sc.frame(glow(sc, f % 5 == 0));
        let red = [196, 26, 38];
        let black = color([46, 40, 58]);
        let throne = place(&super::throne::commode(&super::throne::Kit { body: black, seat: color(red), rim: red, handle: [150, 150, 162], ..super::throne::Kit::plain(black) }), [1.0; 3], [0.0; 3], [0.0, 0.0, 0.2]);
        let wind = (t * 9.0).sin();
        let pose = Pose { nod: 0.1, tilt: 0.05 * wind, swing: -1.3 + 0.35 * wind, talk: f % 3 == 0, arms: [(2.85, 0.35, 0.1), (0.9, 0.3, 0.6)], horns: [true, false] };
        let mut mesh = STAGE_SET.clone();
        mesh.extend(throne);
        mesh.extend(place(&host(&RIKI, &pose), [1.0; 3], [0.0; 3], [0.0, 0.47, 0.08]));
        mesh.extend(place(&super::news::legs(LEATHER, BOOTS, [(PI / 2.0, -PI / 2.0), (PI / 2.0 - 0.2, -PI / 2.0 + 0.1)]), [1.0; 3], [0.0; 3], [0.0, 0.47, 0.08]));
        fr.draw(&mesh, &cam, 0.55, &Metal::ctx(f));
        for (i, x) in [-0.95f32, 0.95].into_iter().enumerate() {
            let p = (f % 8) as f32 / 8.0;
            jet(&mut fr, &cam, [x, 0.0, 0.3], 0.35 + 0.35 * (1.0 - p), f, i as i64, self.tank);
        }
        super::reel::fisheye(&mut fr, 0.3);
        let mut rows = halved(&fr, sc);
        if (0.8..4.0).contains(&t) {
            // Over the bug's corner, where the graphics go (title safe, on the feed), at the graphics package's size.
            let d = sc.t;
            let (left, _, _, foot) = super::bumps::graphics(rows.w, rows.h);
            let foot = foot - 9 * d;
            for (i, line) in credit.iter().enumerate() {
                rows.text(line, foot - 5 * d - (2 - i as i64) * 7 * d, WHITE, d, Some(left + 2 * d), Some(super::news::INK));
            }
        }
        rows
    }
}

/// Lightning, top to bottom: a jag of it, where frame `f` has it.
fn bolt(rows: &mut Rows, sc: &Sc, f: i64) {
    let d = sc.dot;
    let mut x = rows.w / 2 + (noise(&[f, 1]) - 128) * rows.w / 600;
    let step = (4.0 * sc.s).max(2.0) as i64;
    let mut y = 0;
    while y < rows.h {
        let nx = x + (noise(&[f, y]) - 128) * step / 64;
        for k in 0..step {
            let px = x + (nx - x) * k / step;
            for t in 0..d {
                rows.set(px + t, y + k, WHITE);
                rows.set(px + t + d, y + k, [150, 150, 255]);
            }
        }
        x = nx;
        y += step;
    }
}

/// The logo: HEADBLADDERS, and BALL twice the size under it, chrome with a red edge and spikes.
fn logo(rows: &mut Rows, sc: &Sc) {
    let d = sc.dot;
    let (a, b) = (t::METAL_1.t(), t::METAL_2.t());
    let top = (rows.h - 18 * d) / 2 - 4 * d;
    chrome_text(rows, a, (rows.w - text_width(a, d)) / 2, top, d, RED, true);
    chrome_text(rows, b, (rows.w - text_width(b, 2 * d)) / 2, top + 8 * d, 2 * d, RED, false);
}

impl Paint<What> for Metal {
    fn paint(&mut self, what: &What, f: i64, _fps: i64, sc: &Sc) -> Rows {
        match what {
            What::Open { lightning } => self.open(sc, *lightning, f),
            What::Close => self.open(sc, false, 19),
            What::Host { bang, horns, pyro, lines } => {
                let bang = bang.then_some(f % 2 == 0);
                let mut rows = self.stage(sc, bang, *horns, pyro.then_some(f), f);
                band(&mut rows, sc, lines, PEE);
                rows
            }
            What::Band { lines } => {
                let mut rows = self.band(sc, f);
                band(&mut rows, sc, lines, PEE);
                rows
            }
            What::Pit { lines } => {
                let mut rows = self.pit(sc, f);
                band(&mut rows, sc, lines, PEE);
                rows
            }
            What::Shred { lines } => {
                let mut rows = self.shred(sc, f);
                band(&mut rows, sc, lines, PEE);
                rows
            }
            What::Video { credit } => self.video(sc, credit, f),
        }
    }
}

/// The processor's song, and its light: what it's doing.
pub(super) fn song(processor: Option<u32>) -> (&'static str, Rgb) {
    match processor {
        Some(DISTILLING) => (t::SONG_DISTILLING.t(), [60, 230, 90]),
        Some(32) => (t::SONG_STANDBY.t(), [255, 170, 30]),
        Some(2) => (t::SONG_STOPPED.t(), [230, 30, 30]),
        Some(4) => (t::SONG_SHUT_DOWN.t(), [230, 30, 30]),
        Some(8) => (t::SONG_MAINTENANCE.t(), [60, 140, 255]),
        Some(64) => (t::SONG_IDLE.t(), [255, 170, 30]),
        Some(128) => (t::SONG_STARTING.t(), [60, 140, 255]),
        _ => (t::SONG_UNKNOWN.t(), [80, 80, 90]),
    }
}

/// The show, as `level` (or none known) and `processor` make it, with its new beat (`extra`) after the horns and, if it's the
/// night for it, the world premiere of the band's video after its song: its beats, and when it ends.
fn beats(level: Option<f32>, processor: Option<u32>, extra: Option<Extra>, premiere: bool) -> (Vec<Beat<What>>, i64) {
    let lines = |a: &str, b: &str| [a.to_string(), b.to_string()];
    let on_stage = |bang: bool, horns: bool, pyro: bool, lines: [String; 2]| What::Host { bang, horns, pyro, lines };
    let distilling = processor == Some(DISTILLING);
    let (tune, _) = song(processor);
    let level = level.map(|l| l.round().clamp(0.0, 100.0) as i64);
    let word = match level {
        Some(l) if l >= 90 => t::DOOM.t(),
        Some(l) if l < 10 => t::VOID.t(),
        _ => t::BRUTAL.t(),
    };
    let verdict = level.map_or_else(|| "??".to_string(), |l| t::VERDICT.with(&[("level", &l)]));
    let mut beats = vec![
        Beat { at: 0, fps: 10, frames: 6, what: What::Open { lightning: true } },
        Beat { at: 600, fps: 8, frames: 20, what: What::Open { lightning: false } },
        Beat { at: 3200, fps: 5, frames: 2, what: on_stage(false, false, false, lines(t::HOST.t(), t::LIVE.t())) },
        Beat { at: 5700, fps: 6, frames: 16, what: on_stage(true, false, false, lines(t::READY_1.t(), t::READY_2.t())) },
        Beat { at: 8700, fps: 12, frames: 12, what: on_stage(false, true, true, lines(t::HORNS_1.t(), t::HORNS_2.t())) },
    ];
    let mut at = 11_200;
    match extra {
        Some(Extra::Pit) => {
            beats.push(Beat { at, fps: 6, frames: 18, what: What::Pit { lines: lines(t::MOSH_1.t(), t::MOSH_2.t()) } });
            at += 3000;
        }
        Some(Extra::Shred) => {
            let shred = level.map_or_else(|| "??".to_string(), |l| t::SHRED_2.with(&[("level", &l)]));
            beats.push(Beat { at, fps: 6, frames: 12, what: What::Shred { lines: lines(t::SHRED_1.t(), &shred) } });
            at += 2200;
        }
        None => {}
    }
    beats.push(Beat { at, fps: 5, frames: if distilling { 15 } else { 1 }, what: What::Band { lines: lines(t::BAND.t(), if distilling { t::DISTORTION_ON.t() } else { t::DISTORTION_OFF.t() }) } });
    at += 3000;
    beats.push(Beat { at, fps: 5, frames: if distilling { 12 } else { 1 }, what: What::Band { lines: lines(t::PLAYING.t(), tune) } });
    at += 2500;
    if premiere {
        let credit = [t::BAND.t().to_string(), tune.to_string(), crate::lang::ptv::ROTATION_LABEL.t().to_string()];
        beats.push(Beat { at, fps: 8, frames: 48, what: What::Video { credit } });
        at += 6000;
    }
    beats.push(Beat { at, fps: 12, frames: 12, what: on_stage(false, true, true, lines(&verdict, word)) });
    at += 2200;
    beats.push(Beat { at, fps: 6, frames: 6, what: on_stage(true, false, false, lines(t::METAL_BYE_1.t(), t::METAL_BYE_2.t())) });
    at += 1500;
    beats.push(still(at, What::Close));
    (beats, at + 1000)
}

/// When YOU ARE WATCHING comes along the top, ms in.
const WATCHING_FROM: i64 = 5_700;

/// HEADBLADDERS BALL, as `now` has it: the pit or the shred dealt round by the night, and one late night in two the world premiere
/// of the band's video.
pub(crate) fn metal(now: &Now) -> Box<dyn Bump> {
    let r = now.reading.as_ref().filter(|_| now.failures < 3);
    let (level, processor) = (r.and_then(|r| r.urine), r.and_then(|r| r.processor));
    let when = super::When::now();
    let late = !(super::LATE_TO..super::LATE_FROM).contains(&when.hour);
    let extra = EXTRAS[super::deal_of(EXTRAS.len(), when.day, when.hour, 30)];
    let (beats, end) = beats(level, processor, Some(extra), late && super::hash(&[when.day, when.hour, 31]).is_multiple_of(2));
    // YOU ARE WATCHING along the top, its band having the bottom: from the headbanging, once the logo's said what it is.
    Box::new(Show::new(beats, end, Metal { tank: super::tank_of(now), distilling: processor == Some(DISTILLING), light: song(processor).1 }).watching(WATCHING_FROM, crate::lang::ptv::SHOW_METAL))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::iss::news::INK;
    use crate::iss::news::tests::{now_at, run};

    fn playing(level: f32, processor: u32) -> Box<dyn Bump> {
        let mut now = now_at(level);
        now.reading.as_mut().unwrap().processor = Some(processor);
        metal(&now)
    }

    #[test]
    fn it_ends_and_pays_for_motion_only() {
        // The pit or the shred, and the premiere, are dealt by the hour: one that doesn't change while the test runs.
        crate::iss::TEST_NOW.with(|t| t.set(Some(crate::iss::When { day: 20_000, hour: 23, second: 25 * 60, often: 0, seen: true, back: (0, 0), now_ms: 0 })));
        for processor in [DISTILLING, 32] {
            let (drawn, ms, _) = run(playing(61.0, processor).as_mut(), 85, 48);
            // 21 s, and the pit or the shred, and now and then the premiere.
            assert!((20_000..31_000).contains(&ms), "{ms}");
            assert!(drawn < 210, "{drawn} pictures");
        }
        // Not distilling, the drum holds still: fewer pictures.
        let (still, _, _) = run(playing(61.0, 32).as_mut(), 85, 48);
        let (turning, _, _) = run(playing(61.0, DISTILLING).as_mut(), 85, 48);
        assert!(still + 20 <= turning, "{still} {turning}");
    }

    fn show(processor: u32, extra: Option<Extra>, premiere: bool) -> Show<What, Metal> {
        let (b, end) = beats(Some(61.0), Some(processor), extra, premiere);
        Show::new(b, end, Metal { tank: 0.61, distilling: processor == DISTILLING, light: song(Some(processor)).1 })
    }

    #[test]
    fn its_new_beats_pay_for_their_motion() {
        let (plain, plain_ms, _) = run(&mut show(32, None, false), 85, 48);
        for (extra, most) in [(Extra::Pit, 18), (Extra::Shred, 12)] {
            let (drawn, ms, pictures) = run(&mut show(32, Some(extra), false), 85, 48);
            assert!(drawn <= plain + most && drawn > plain, "{extra:?}: {drawn} against {plain}");
            println!("{extra:?}: {drawn} pictures in {ms} ms, against {plain} in {plain_ms} ms");
            assert!(ms > plain_ms && ms < plain_ms + 3500, "{extra:?}: {ms}");
            assert!(pictures.iter().all(|p| p.len() == 85 * 48 * 4));
        }
        // The premiere: 48 pictures in 6 s, the credit over it.
        let (drawn, ms, _) = run(&mut show(32, Some(Extra::Pit), true), 85, 48);
        let (without, ms_without, _) = run(&mut show(32, Some(Extra::Pit), false), 85, 48);
        assert!(drawn <= without + 48 && drawn > without + 30, "{drawn} against {without}");
        println!("the premiere: {drawn} pictures in {ms} ms, against {without}");
        assert!((ms - ms_without - 6000).abs() < 40 && ms < 31_000, "{ms}");
        // At every size, each new beat.
        for (w, h) in [(64, 48), (107, 60), (170, 96), (3, 2)] {
            let (_, _, pictures) = run(&mut show(DISTILLING, Some(Extra::Shred), true), w, h);
            assert!(pictures.iter().all(|p| p.len() == w * h * 4));
            let (_, _, pictures) = run(&mut show(DISTILLING, Some(Extra::Pit), false), w, h);
            assert!(pictures.iter().all(|p| p.len() == w * h * 4));
        }
    }

    #[test]
    fn the_shred_o_meter_reads_the_tank() {
        // Its column, up the right of the 4:3 middle: from 66 to 70, and 6 to 30 down, at 85 by 48.
        let meter = |tank: f32| Metal { tank, distilling: false, light: song(Some(32)).1 }.shred(&Sc::new(85, 48), 11).px.chunks(85).skip(6).take(24).flat_map(|row| row[66..70].to_vec()).collect::<Vec<Rgb>>();
        let green = |p: &[Rgb]| p.iter().filter(|c| **c == [60, 220, 90]).count();
        let red = |p: &[Rgb]| p.iter().filter(|c| **c == RED).count();
        assert!(green(&meter(0.45)) > 10 && red(&meter(0.45)) == 0, "half full: green, and not up to the red");
        assert!(red(&meter(0.95)) > red(&meter(0.45)));
    }

    #[test]
    fn you_are_watching_comes_along_the_top_over_the_headbanging() {
        for processor in [DISTILLING, 32] {
            let (b, end) = beats(Some(61.0), Some(processor), Some(Extra::Pit), true);
            let (b2, _) = beats(Some(61.0), Some(processor), Some(Extra::Pit), true);
            let metal = || Metal { tank: 0.61, distilling: processor == DISTILLING, light: song(Some(processor)).1 };
            let (with, without, below) = crate::iss::news::tests::side_by_side(&mut Show::new(b, end, metal()).watching(WATCHING_FROM, crate::lang::ptv::SHOW_METAL), &mut Show::new(b2, end, metal()), (85, 48), 9);
            assert!(!below, "along the top only");
            assert!(with > without && with <= without + 14, "{with} against {without}");
        }
    }

    #[test]
    fn it_draws_at_every_size() {
        for (w, h) in [(85, 48), (107, 60), (170, 96), (64, 48), (3, 2)] {
            let (_, _, pictures) = run(playing(95.0, DISTILLING).as_mut(), w, h);
            assert!(pictures.iter().all(|p| p.len() == w * h * 4));
        }
        // The flames are pee, and the logo's edge is red.
        let (_, _, pictures) = run(playing(80.0, DISTILLING).as_mut(), 170, 96);
        let has = |p: &[u8], c: Rgb| p.chunks(4).any(|q| [q[2], q[1], q[0]] == c);
        assert!(pictures.iter().any(|p| has(p, PEE)));
        assert!(pictures.iter().any(|p| has(p, RED) && has(p, INK)));
    }

    #[test]
    fn the_song_is_what_the_processor_is_doing() {
        assert_eq!(song(Some(DISTILLING)).0, t::SONG_DISTILLING.t());
        assert_eq!(song(Some(32)).0, t::SONG_STANDBY.t());
        assert_eq!(song(None).0, t::SONG_UNKNOWN.t());
        let said = |level: f32| {
            let (beats, _) = beats(Some(level), Some(32), None, false);
            beats
                .iter()
                .filter_map(|b| match &b.what {
                    What::Host { lines, .. } => Some(lines[1].clone()),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        assert!(said(95.0).contains(&t::DOOM.t().to_string()));
        assert!(said(4.0).contains(&t::VOID.t().to_string()));
        assert!(said(50.0).contains(&t::BRUTAL.t().to_string()));
    }
}
