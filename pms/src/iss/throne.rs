//! PIMP MY THRONE, a show of PTV's (after the 2004 car makeovers, not a frame of them): the station's sad beige toilet, BEFORE;
//! the host, cap and chain, come to pimp it; into ORBIT CUSTOMS, and the crew's work, a gag every two seconds (candy paint, the
//! skins ident's skins landing on 80s mauve and seafoam; spinners, which keep spinning; hydraulics; neon underglow; a TV on the
//! tank; a gold seat and fuzzy dice); the reveal, the owner's face, and him on it, shades down; and what's true of the station's
//! water recovery: WE HOOKED YO PEE TO YO COFFEE. AFTER: the gauge on the tank, at the real tank's level. 40 s.

use std::f32::consts::PI;
use std::sync::LazyLock;

use super::Now;
use super::bumps::{CABINET, GOLD, INK, PEE, PEE_DARK, Pose, Prop, RED, Rows, SEAT, SKINS, Sc, WHITE, astronaut, held, screen_mat, seat_top, solid, sunburst, with};
use super::reel::{self, Reel, Water};
use super::solid::{Ctx, Frame, Mat, Mesh, Rgb, Side, V3, add, all, at, color, cube, ease, mix, noise, one, only, place, shade, textured};
use crate::lang::ptv_shows as t;

const BEIGE: Rgb = [200, 186, 150];
const GRIME: Rgb = [150, 132, 96];
pub(super) const MAUVE: Rgb = [196, 122, 162];
const SEAFOAM: Rgb = [112, 210, 178];
const CHROME: Rgb = [214, 218, 228];
const TIRE: Rgb = [28, 28, 32];
const NEON: Rgb = [200, 60, 255];
const GLINT: Rgb = [255, 244, 200];
const FLASH: Rgb = [255, 255, 255];
const CAP: Rgb = [214, 36, 48];
const COFFEE: Rgb = [92, 54, 30];

/// How the throne's done up.
#[derive(Clone, Copy)]
pub(super) struct Kit {
    pub body: Mat,
    pub seat: Mat,
    pub rim: Rgb,
    pub handle: Rgb,
    /// The gauge on the tank's front, showing `Ctx::tank`.
    pub gauge: bool,
    /// The spinners, and how far round.
    pub spinners: Option<f32>,
    pub tv: bool,
    /// The fuzzy dice, and how far they've swung.
    pub dice: Option<f32>,
}

impl Kit {
    /// As it came: one color, a black seat.
    pub(super) fn plain(body: Mat) -> Kit {
        Kit { body, seat: textured(seat_top), rim: SEAT, handle: [210, 212, 220], gauge: false, spinners: None, tv: false, dice: None }
    }
}

/// The station's toilet as a throne (bumps.rs's, made of whatever the kit says), its foot's middle at the origin, facing -z.
pub(super) fn commode(k: &Kit) -> Mesh {
    let body = all(k.body);
    let mut m = cube([-0.16, 0.0, -0.1], [0.16, 0.14, 0.18], &body, false);
    m.extend(cube([-0.3, 0.14, -0.4], [0.3, 0.4, 0.2], &body, false));
    m.extend(cube([-0.33, 0.4, -0.43], [0.33, 0.45, 0.2], one(Side::Top, k.seat, color(k.rim)), false));
    m.extend(cube([-0.4, 0.42, 0.2], [0.4, 1.3, 0.38], &body, false));
    m.extend(cube([-0.43, 1.3, 0.17], [0.43, 1.36, 0.41], &body, false));
    m.extend(cube([0.28, 1.16, 0.12], [0.42, 1.22, 0.2], all(color(k.handle)), false));
    if k.gauge {
        m.extend(cube([-0.13, 0.6, 0.185], [0.13, 1.14, 0.2], only(Side::Front, textured(gauge).unlit()), false));
    }
    if let Some(a) = k.spinners {
        m.extend(spinners(a));
    }
    if k.tv {
        m.extend(cube([-0.26, 1.36, 0.2], [0.26, 1.72, 0.38], one(Side::Front, screen_mat(0, 0), color(CABINET)), false));
        for (x, lean) in [(-0.08, -0.35), (0.08, 0.35)] {
            m.extend(place(&cube([-0.012, 0.0, -0.012], [0.012, 0.22, 0.012], all(color(CHROME)), false), [1.0; 3], [0.0, 0.0, lean], [x, 1.72, 0.3]));
        }
    }
    if let Some(swing) = k.dice {
        let mut d = cube([-0.006, -0.16, -0.006], [0.006, 0.0, 0.006], all(color(WHITE)), false);
        d.extend(cube([-0.055, -0.27, -0.055], [0.055, -0.16, 0.055], all(color([255, 110, 190])), false));
        d.extend(cube([0.01, -0.33, -0.05], [0.11, -0.23, 0.05], all(color([250, 250, 250])), false));
        m.extend(place(&d, [1.0; 3], [0.0, 0.0, swing], [0.42, 1.19, 0.15]));
    }
    m
}

/// Rims on the bowl's sides, the spokes `a` round.
fn spinners(a: f32) -> Mesh {
    let mut m = Vec::new();
    for side in [-1.0f32, 1.0] {
        let hub = [side * 0.33, 0.21, -0.12];
        for k in 0..2 {
            m.extend(place(&cube([-0.025, -0.19, -0.19], [0.025, 0.19, 0.19], all(color(TIRE)), false), [1.0; 3], [k as f32 * PI / 4.0, 0.0, 0.0], hub));
        }
        for j in 0..3 {
            m.extend(place(&cube([-0.02, -0.02, -0.17], [0.02, 0.02, 0.17], all(color(CHROME)), false), [1.0; 3], [a + j as f32 * PI / 3.0, 0.0, 0.0], add(hub, [side * 0.03, 0.0, 0.0])));
        }
        m.extend(at(&cube([-0.03, -0.05, -0.05], [0.03, 0.05, 0.05], all(color(GOLD)), false), add(hub, [side * 0.055, 0.0, 0.0])));
    }
    m
}

/// Sad beige, grimy, and cracked down the tank.
fn busted(_: &Ctx, _: [i32; 2], _u: f32, _v: f32, o: V3) -> Rgb {
    if (0.62..1.26).contains(&o[1]) && o[2] < 0.25 {
        let zig = 0.05 + 0.05 * ((o[1] * 9.0).fract() - 0.5).abs() * 2.0;
        if (o[0] - zig).abs() < 0.014 {
            return [70, 56, 40];
        }
    }
    if noise(&[(o[0] * 18.0 + 99.0) as i64, (o[1] * 18.0 + 99.0) as i64, (o[2] * 18.0 + 99.0) as i64]) < 40 { GRIME } else { BEIGE }
}

/// Candy paint: mauve fading to seafoam up it, with flake in it and a gold pinstripe round the tank.
pub(super) fn candy(_: &Ctx, _: [i32; 2], _u: f32, _v: f32, o: V3) -> Rgb {
    if (o[1] - 1.22).abs() < 0.016 {
        return GOLD;
    }
    if noise(&[(o[0] * 70.0 + 300.0) as i64, (o[1] * 70.0 + 300.0) as i64, (o[2] * 70.0 + 300.0) as i64]) > 247 {
        return GLINT;
    }
    mix(MAUVE, SEAFOAM, (o[1] - 0.15) / 1.1)
}

/// Gold flake, round the pee.
fn gold_seat(_: &Ctx, _: [i32; 2], _u: f32, _v: f32, o: V3) -> Rgb {
    if (o[0] / 0.16).powi(2) + ((o[2] + 0.1) / 0.21).powi(2) < 1.0 {
        return PEE;
    }
    let n = noise(&[(o[0] * 60.0 + 200.0) as i64, (o[2] * 60.0 + 200.0) as i64, 5]);
    if n > 215 {
        GLINT
    } else if n < 50 {
        shade(GOLD, 0.8)
    } else {
        GOLD
    }
}

/// The tank's gauge, chrome round a window, full to `Ctx::tank`.
fn gauge(c: &Ctx, _: [i32; 2], u: f32, v: f32, _o: V3) -> Rgb {
    if !(0.14..=0.86).contains(&u) || !(0.08..=0.92).contains(&v) {
        return CHROME;
    }
    let level = (v - 0.08) / 0.84;
    if u > 0.68 && (level * 10.0).fract() < 0.14 {
        return WHITE;
    }
    if level < c.tank - 0.04 {
        PEE
    } else if level < c.tank {
        PEE_DARK
    } else {
        [34, 38, 56]
    }
}

fn loo_floor(_: &Ctx, _: [i32; 2], _u: f32, _v: f32, o: V3) -> Rgb {
    if ((o[0] / 0.32).floor() as i64 + (o[2] / 0.32).floor() as i64) % 2 != 0 { [150, 146, 134] } else { [132, 128, 120] }
}

/// The station's wall: off-white panels, their seams, a handrail.
fn loo_wall(_: &Ctx, _: [i32; 2], _u: f32, _v: f32, o: V3) -> Rgb {
    let along = o[0] + o[2];
    if (along / 0.7).rem_euclid(1.0) < 0.03 || (o[1] - 1.5).abs() < 0.02 {
        return [150, 150, 144];
    }
    if (o[1] - 0.95).abs() < 0.035 {
        return [96, 112, 160];
    }
    [208, 206, 196]
}

/// The garage's floor, diamond plate, with the underglow's pool (`Ctx::spray`) round the middle.
fn bay_floor(c: &Ctx, _: [i32; 2], _u: f32, _v: f32, o: V3) -> Rgb {
    let plate = if ((o[0] + o[2]) * 7.0).rem_euclid(1.0) < 0.12 || ((o[0] - o[2]) * 7.0).rem_euclid(1.0) < 0.12 { [92, 94, 106] } else { [64, 66, 78] };
    let d = (o[0] / 0.85).powi(2) + ((o[2] - 0.0) / 0.75).powi(2);
    if c.spray > 0.0 && d < 1.0 { mix(plate, NEON, c.spray * (1.0 - d).sqrt()) } else { plate }
}

/// Its walls, corrugated, with a neon strip.
fn bay_wall(_: &Ctx, _: [i32; 2], _u: f32, _v: f32, o: V3) -> Rgb {
    if (o[1] - 2.0).abs() < 0.035 {
        return [255, 90, 210];
    }
    if ((o[0] + o[2]) * 9.0).rem_euclid(1.0) < 0.5 { [40, 36, 58] } else { [50, 46, 72] }
}

/// The station's bathroom, and the garage.
static LOO: LazyLock<Mesh> = LazyLock::new(|| {
    let mut m = cube([-4.0, -0.1, -4.0], [4.0, 0.0, 3.0], only(Side::Top, textured(loo_floor)), false);
    m.extend(cube([-4.0, 0.0, 0.75], [4.0, 3.0, 0.85], only(Side::Front, textured(loo_wall)), false));
    m.extend(cube([-1.95, 0.0, -4.0], [-1.85, 3.0, 3.0], only(Side::Right, textured(loo_wall)), false));
    m
});
static BAY: LazyLock<Mesh> = LazyLock::new(|| {
    let mut m = cube([-4.0, -0.1, -4.0], [4.0, 0.0, 3.0], only(Side::Top, textured(bay_floor)), false);
    m.extend(cube([-4.0, 0.0, 1.0], [4.0, 3.2, 1.1], only(Side::Front, textured(bay_wall).unlit()), false));
    m.extend(cube([-2.3, 0.0, -4.0], [-2.2, 3.2, 3.0], only(Side::Right, textured(bay_wall).unlit()), false));
    m
});

/// What's worn over the suit (on the helmet, and on the chest), turned and moved as `astronaut` turns and moves him.
pub(super) fn worn(p: &Pose, pos: V3, head: &[super::solid::Face], chest: &[super::solid::Face]) -> Mesh {
    let mut upper = place(head, [1.0; 3], [p.nod, p.look, -p.sway * 0.7], [0.0, 1.34, 0.0]);
    upper.extend_from_slice(chest);
    let body = place(&at(&upper, [0.0, -0.72, 0.0]), [1.0; 3], [p.lean, 0.0, p.sway], [0.0, 0.72, 0.0]);
    let bob = p.walk.map_or(0.0, |w| w.sin().abs() * 0.03);
    place(&at(&body, [0.0, -0.9, 0.0]), [1.0; 3], [p.spin.0, p.yaw, p.spin.1], [pos[0], pos[1] + 0.9 + bob, pos[2]])
}

/// The host's trucker cap, on the helmet, its peak off to the side.
static CAP_MESH: LazyLock<Mesh> = LazyLock::new(|| {
    let mut m = cube([-0.23, 0.38, -0.23], [0.23, 0.52, 0.23], one(Side::Front, color(CAP), color(WHITE)), false);
    m.extend(place(&cube([-0.19, 0.0, -0.24], [0.19, 0.04, 0.0], all(color(CAP)), false), [1.0; 3], [0.0, 0.6, 0.0], [0.0, 0.38, 0.0]));
    m
});

/// His gold chain, and its medallion.
static CHAIN: LazyLock<Mesh> = LazyLock::new(|| {
    let link = cube([-0.022, -0.022, -0.02], [0.022, 0.022, 0.02], all(color(GOLD)), false);
    let mut m = Vec::new();
    for i in 0..9 {
        let k = i as f32 / 8.0;
        let x = -0.16 + 0.32 * k;
        m.extend(at(&link, [x, 1.3 - 0.27 * (1.0 - (2.0 * k - 1.0).powi(2)), -0.19]));
    }
    m.extend(cube([-0.07, 0.92, -0.22], [0.07, 1.05, -0.18], all(color(GOLD)), false));
    m
});

/// The host: the astronaut, in a cap and a chain.
fn host(pos: V3, p: &Pose) -> Mesh {
    with(astronaut(pos, p), worn(p, pos, &CAP_MESH, &CHAIN))
}

/// A mug of coffee.
static MUG: LazyLock<Mesh> = LazyLock::new(|| {
    let mut m = cube([-0.06, -0.07, -0.06], [0.06, 0.07, 0.06], one(Side::Top, color(COFFEE), color(WHITE)), false);
    m.extend(cube([0.06, -0.04, -0.015], [0.1, 0.04, 0.015], all(color(WHITE)), false));
    m
});

/// The coffee machine, by the throne, the pipe from its tank to it.
static MACHINE: LazyLock<Mesh> = LazyLock::new(|| {
    let black = all(color([44, 44, 50]));
    let mut m = cube([1.0, 0.0, 0.1], [1.5, 0.12, 0.6], &black, false);
    m.extend(cube([1.0, 0.12, 0.42], [1.5, 0.95, 0.6], &black, false));
    m.extend(cube([1.0, 0.95, 0.1], [1.5, 1.12, 0.6], &black, false));
    m.extend(cube([1.33, 0.78, 0.4], [1.41, 0.85, 0.42], all(color([255, 40, 40]).unlit()), false));
    m.extend(at(&MUG, [1.22, 0.19, 0.3]));
    let pipe = all(color(PEE));
    m.extend(cube([0.38, 0.5, 0.26], [0.7, 0.58, 0.34], &pipe, false));
    m.extend(cube([0.62, 0.5, 0.26], [0.7, 1.3, 0.34], &pipe, false));
    m.extend(cube([0.62, 1.22, 0.26], [1.25, 1.3, 0.34], &pipe, false));
    m.extend(cube([1.17, 1.05, 0.26], [1.25, 1.3, 0.34], &pipe, false));
    m
});

/// The throne as far as the crew have got `when` seconds into the show, its spinners and dice as they are `t` seconds in.
fn kit_at(t: f32, when: f32) -> Kit {
    let mut k = Kit::plain(textured(busted));
    if when < MONTAGE {
        return k;
    }
    k.body = textured(candy);
    k.gauge = true;
    if when >= MONTAGE + GAG {
        k.spinners = Some(-t * 9.0);
    }
    if when >= MONTAGE + 4.0 * GAG {
        k.tv = true;
    }
    if when >= MONTAGE + 5.0 * GAG {
        (k.seat, k.rim, k.handle, k.dice) = (textured(gold_seat), GOLD, GOLD, Some(0.5 * (t * 5.0).sin()));
    }
    k
}

/// How high the hydraulics have it, and how squashed, `t` seconds in: two hops a second.
fn hop(t: f32) -> (f32, f32) {
    let p = (t * 2.0).fract();
    let y = 0.32 * 4.0 * p * (1.0 - p);
    (y, if y < 0.06 { 0.84 + y * 2.6 } else { 1.0 })
}

/// The throne, done up as `k`, bouncing `bounce` seconds in (or not), with its pistons.
fn throne_mesh(k: &Kit, bounce: Option<f32>) -> Mesh {
    let (y, sy) = bounce.map_or((0.0, 1.0), hop);
    let mut m = place(&commode(k), [1.0 / sy.sqrt(), sy, 1.0 / sy.sqrt()], [0.0; 3], [0.0, y, 0.0]);
    if y > 0.02 {
        for (x, z) in [(-0.1, -0.05), (0.1, -0.05), (-0.1, 0.13), (0.1, 0.13)] {
            m.extend(cube([x - 0.02, 0.0, z - 0.02], [x + 0.02, y, z + 0.02], all(color(CHROME)), false));
        }
    }
    m
}

/// The owner, sat on it: the throne's origin.
fn owner_on(k: &Kit, bounce: Option<f32>, pose: &Pose, mug: bool) -> Mesh {
    let (y, sy) = bounce.map_or((0.0, 1.0), hop);
    let p = Pose { sit: true, prop: Prop::None, ..*pose };
    let pos = [0.0, -0.29, -0.18];
    let mut guy = astronaut(pos, &p);
    if mug {
        let a = (p.arms[0].0 + p.arms[1].0) / 2.0;
        guy.extend(worn(&p, pos, &[], &at(&MUG, held(a))));
    }
    with(throne_mesh(k, bounce), place(&guy, [1.0, sy, 1.0], [0.0; 3], [0.0, y, 0.0]))
}

const MONTAGE: f32 = 13.6;
const GAG: f32 = 2.0;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Shot {
    Title,
    Before,
    HostIn,
    HostTalks,
    Shop,
    Flash,
    Gag(usize),
    Reveal,
    Face,
    Sits,
    Coffee,
    Drank,
    After,
    /// The end card, held.
    Over,
}

/// Every shot: from when, and how many pictures a second.
const CUES: [(f32, f32, Shot); 25] = [
    (0.0, 7.5, Shot::Title),
    (3.0, 3.0, Shot::Before),
    (8.0, 15.0, Shot::HostIn),
    (9.4, 5.0, Shot::HostTalks),
    (12.0, 10.0, Shot::Shop),
    (MONTAGE, 0.0, Shot::Flash),
    (MONTAGE + 0.07, 6.0, Shot::Gag(0)),
    (MONTAGE + GAG, 0.0, Shot::Flash),
    (MONTAGE + GAG + 0.07, 7.5, Shot::Gag(1)),
    (MONTAGE + 2.0 * GAG, 0.0, Shot::Flash),
    (MONTAGE + 2.0 * GAG + 0.07, 15.0, Shot::Gag(2)),
    (MONTAGE + 3.0 * GAG, 0.0, Shot::Flash),
    (MONTAGE + 3.0 * GAG + 0.07, 5.0, Shot::Gag(3)),
    (MONTAGE + 4.0 * GAG, 0.0, Shot::Flash),
    (MONTAGE + 4.0 * GAG + 0.07, 5.0, Shot::Gag(4)),
    (MONTAGE + 5.0 * GAG, 0.0, Shot::Flash),
    (MONTAGE + 5.0 * GAG + 0.07, 7.5, Shot::Gag(5)),
    (MONTAGE + 6.0 * GAG, 0.0, Shot::Flash),
    (MONTAGE + 6.0 * GAG + 0.07, 15.0, Shot::Reveal),
    (27.2, 10.0, Shot::Face),
    (29.0, 7.5, Shot::Sits),
    (32.0, 5.0, Shot::Coffee),
    (35.0, 5.0, Shot::Drank),
    (38.0, 10.0, Shot::After),
    (39.0, 0.0, Shot::Over),
];
const LENGTH: f32 = 40.0;

/// The show, with the station's water as it was when it began.
struct Throne {
    water: Water,
}

/// PIMP MY THRONE, now.
pub(crate) fn throne(now: &Now) -> Box<dyn super::Bump> {
    reel::roll(Throne { water: Water::of(now) })
}

/// The shot's start, for what the throne's got by then.
fn start(shot: Shot) -> f32 {
    CUES.iter().find(|c| c.2 == shot).map_or(0.0, |c| c.0)
}

impl Reel for Throne {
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
            Shot::Flash => reel::flat(sc, FLASH),
            Shot::Title => title(sc, t, &c),
            Shot::Before => before(sc, t, &c),
            Shot::HostIn | Shot::HostTalks => arrives(sc, shot == Shot::HostTalks, t, &c),
            Shot::Shop => shop(sc, t, &c),
            Shot::Gag(g) => gag(sc, g, t, when, &c),
            Shot::Reveal => reveal(sc, t, when, &c),
            Shot::Face => face(sc, t, when, &c),
            Shot::Sits => sits(sc, t, when, &c),
            Shot::Coffee => coffee(sc, t, when, &c),
            Shot::Drank => drank(sc, t, when, &c),
            Shot::After => after(sc, t, self.water.urine, &c),
            Shot::Over => after(sc, 1.0, self.water.urine, &c),
        }
    }
}

/// The title over a sunburst, the finished throne turning under it.
fn title(sc: &Sc, t: f32, c: &Ctx) -> Rows {
    let cam = sc.cam([0.0, 1.0, -4.1], [0.0, 0.8, 0.0], 45.0);
    let mut fr = sc.frame(sunburst(sc, [255, 70, 170], [120, 40, 200], t * 0.9, 12.0));
    let k = kit_at(t, LENGTH);
    let pop = 0.25 + 0.75 * ease(t / 0.5);
    fr.draw(&place(&throne_mesh(&k, None), [pop; 3], [0.0, 0.5 * (t * 2.2).sin() - 0.35, 0.0], [0.0; 3]), &cam, 0.65, c);
    let mut rows = super::bumps::halved(&fr, sc);
    let words = reel::lines(t::THRONE_TITLE.t());
    let d = sc.dot * 2;
    let last = words.len().saturating_sub(1) as i64;
    for (i, line) in words.iter().enumerate() {
        let i = i as i64;
        let y = if i == last && i > 0 { rows.h - 13 * sc.dot } else { 2 * sc.dot + i * 12 * sc.dot };
        if t >= 0.3 + i as f32 * 0.5 {
            rows.text(line, y, PEE, d, None, Some(INK));
            drips(&mut rows, sc, line, y, d, t - 0.3 - i as f32 * 0.5, i);
        }
    }
    rows
}

/// Pee running off the bottoms of a line's letters, as it does off the P: a few, longer as `t` goes on.
fn drips(rows: &mut Rows, sc: &Sc, line: &str, y: i64, d: i64, t: f32, seed: i64) {
    let x0 = (rows.w - (line.chars().count() as i64 * 4 - 1) * d) / 2;
    for (i, ch) in line.chars().enumerate() {
        let g = crate::tv::glyph(ch);
        for rx in 0..3i64 {
            if g[4] & (4 >> rx) == 0 || noise(&[i as i64, rx, seed, 77]) < 170 {
                continue;
            }
            let long = ((t * 6.0 * sc.dot as f32) as i64).min(2 + noise(&[i as i64, rx, seed, 78]) * 4 * sc.dot / 255);
            let x = x0 + (i as i64 * 4 + rx) * d;
            for k in 0..long {
                for sx in 0..sc.dot {
                    rows.set(x + sx + (d - sc.dot) / 2, y + 5 * d + k, if k == long - 1 { PEE_DARK } else { PEE });
                }
            }
        }
    }
}

/// Before: the bathroom, the light flickering, a fly.
fn before(sc: &Sc, t: f32, c: &Ctx) -> Rows {
    let step = (t * 3.0) as i64;
    let dim = noise(&[step, 41]) > 170;
    let cam = sc.cam([0.85, 1.1, -1.95], [-0.05, 0.72, 0.2], 45.0);
    let mut fr = sc.frame(solid(if dim { [30, 30, 28] } else { [70, 70, 64] }));
    fr.draw(&with(LOO.clone(), commode(&Kit::plain(textured(busted)))), &cam, if dim { 0.25 } else { 0.55 }, c);
    let (fx, fy) = (0.2 + 0.25 * (noise(&[step, 1]) as f32 / 255.0 - 0.5), 1.0 + 0.3 * (noise(&[step, 2]) as f32 / 255.0 - 0.5));
    fr.blob(&cam, [fx, fy, -0.2], 0.018, [10, 10, 10]);
    let mut rows = reel::done(&fr, sc);
    if t >= 0.4 {
        let word = t::THRONE_BEFORE.t();
        let half = (word.chars().count() as i64 * 4 + 3) * sc.dot / 2;
        let (x, y) = (rows.w - half - 3 * sc.dot, rows.h - 12 * sc.dot);
        reel::stamp(&mut rows, sc, word, RED, 1, x, y);
    }
    if t >= 1.6 {
        reel::top(&mut rows, sc, t::THRONE_BUSTED.t(), 2);
    }
    rows
}

/// The host floats in, and says what he's come for.
fn arrives(sc: &Sc, talking: bool, t: f32, c: &Ctx) -> Rows {
    let cam = sc.cam([0.9, 1.3, -4.0], [0.45, 0.95, 0.2], 45.0);
    let mut fr = sc.frame(solid([70, 70, 64]));
    let (pos, pose) = if talking {
        let pump = (t * 7.0).sin();
        let arms = [(2.4 + 0.3 * pump, 0.5), (0.9 + 0.3 * pump, -0.1)];
        ([0.95, 0.05 + 0.03 * (t * 2.0).sin(), -0.35], Pose { yaw: -0.45, arms, prop: Prop::None, nod: 0.12 * (t * 7.0).sin().max(0.0), ..Pose::default() })
    } else {
        let k = ease(t / 1.3);
        ([2.9 - 1.95 * k, 0.25 - 0.2 * k, -0.35], Pose { yaw: -0.45 - 0.9 * (1.0 - k), arms: [(1.9, 0.9), (1.9, 0.9)], prop: Prop::None, spin: (0.0, 0.3 * (1.0 - k)), legs: Some([(0.3, -0.5), (-0.1, -0.2)]), ..Pose::default() })
    };
    fr.draw(&with(with(LOO.clone(), commode(&Kit::plain(textured(busted)))), host(pos, &pose)), &cam, 0.55, c);
    let mut rows = reel::done(&fr, sc);
    if talking {
        reel::top(&mut rows, sc, t::THRONE_HOST.t(), 2);
    }
    rows
}

/// The garage, from outside: its door, open on the throne; or `k` of the way down.
fn garage(sc: &Sc, fr: &Frame, k: f32, sign: bool) -> Rows {
    let mut rows = super::bumps::halved(fr, sc);
    let (w, h) = (rows.w, rows.h);
    let (x0, x1, y0) = (w * 14 / 100, w - w * 14 / 100, h * 26 / 100);
    for y in 0..h {
        for x in 0..w {
            if x < x0 || x >= x1 || y < y0 {
                let seam = (x % (12 * sc.dot)) < sc.dot || (y % (10 * sc.dot)) < sc.dot;
                rows.set(x, y, if seam { [150, 152, 160] } else { [214, 216, 222] });
            }
        }
    }
    // The frame round the door.
    for y in y0 - sc.dot..h {
        for x in x0 - sc.dot..x1 + sc.dot {
            if x < x0 || x >= x1 || y < y0 {
                rows.set(x, y, [70, 72, 82]);
            }
        }
    }
    let down = y0 + ((h - y0) as f32 * k) as i64;
    for y in y0..down {
        let slat = (y - y0) % (3 * sc.dot) >= 2 * sc.dot || y >= down - sc.dot;
        for x in x0..x1 {
            rows.set(x, y, if slat { [104, 108, 120] } else { [178, 182, 194] });
        }
    }
    if sign {
        let word = t::THRONE_SHOP.t();
        reel::stamp(&mut rows, sc, word, [180, 30, 150], 1, w / 2, 2 * sc.dot);
    }
    rows.bug(sc.dot);
    rows
}

/// The garage's camera, from in front.
fn front_cam(sc: &Sc) -> super::solid::Cam {
    sc.cam([0.0, 1.0, -3.4], [0.0, 0.75, 0.0], 45.0)
}

/// Into the shop, and the door comes down.
fn shop(sc: &Sc, t: f32, c: &Ctx) -> Rows {
    let mut fr = sc.frame(solid([30, 28, 44]));
    fr.draw(&with(BAY.clone(), commode(&Kit::plain(textured(busted)))), &front_cam(sc), 0.55, c);
    garage(sc, &fr, ease(t / 0.6), t >= 0.5)
}

/// The montage: a gag each, the throne as far as it's got, from its own angle.
fn gag(sc: &Sc, g: usize, t: f32, when: f32, c: &Ctx) -> Rows {
    let mut k = kit_at(when, when);
    let mut c = *c;
    let (mut bounce, mut ambient, mut bg) = (None, 0.6, [30, 28, 44]);
    let cam = match g {
        0 => {
            // The skins, one after another, till it lands on the candy.
            if t < 1.2 {
                k.body = textured(SKINS[((t * 6.0) as usize) % SKINS.len()].0);
            }
            sc.cam([1.3, 1.1, -2.2], [0.0, 0.75, 0.1], 45.0)
        }
        1 => sc.cam([1.75, 0.55, -1.15], [0.2, 0.35, -0.1], 45.0),
        2 => {
            bounce = Some(t);
            sc.cam([-1.2, 0.9, -2.6], [0.0, 0.75, 0.1], 45.0)
        }
        3 => {
            c.spray = 0.75 + 0.25 * (t * 6.0).sin();
            (ambient, bg) = (0.35, [12, 10, 20]);
            sc.cam([1.2, 0.6, -2.4], [0.0, 0.55, 0.1], 45.0)
        }
        4 => sc.cam([0.7, 1.75, -1.5], [0.0, 1.35, 0.25], 45.0),
        _ => sc.cam([0.9, 1.45, -1.4], [0.15, 0.95, 0.1], 45.0),
    };
    let mut fr = sc.frame(solid(bg));
    fr.draw(&with(BAY.clone(), throne_mesh(&k, bounce)), &cam, ambient, &c);
    let mut rows = reel::done(&fr, sc);
    let words = [t::THRONE_PAINT, t::THRONE_SPINNERS, t::THRONE_HYDRAULICS, t::THRONE_GLOW, t::THRONE_TV, t::THRONE_GOLD][g.min(5)];
    reel::top(&mut rows, sc, words.t(), 2);
    rows
}

/// The door rolls up on it: bouncing, spinning, glowing.
fn reveal(sc: &Sc, t: f32, when: f32, c: &Ctx) -> Rows {
    let k = kit_at(when, LENGTH);
    let mut fr = sc.frame(solid([12, 10, 20]));
    let c = Ctx { spray: 0.8 + 0.2 * (t * 6.0).sin(), ..*c };
    fr.draw(&with(BAY.clone(), throne_mesh(&k, Some(t))), &front_cam(sc), 0.45, &c);
    garage(sc, &fr, 1.0 - ease((t - 0.2) / 0.7), false)
}

/// The owner sees it: hands to his helmet, and over he goes.
fn face(sc: &Sc, t: f32, when: f32, c: &Ctx) -> Rows {
    let k = kit_at(when, LENGTH);
    let c = Ctx { spray: 0.8 + 0.2 * (when * 6.0).sin(), ..*c };
    let cam = sc.cam([0.15, 1.35, -3.0], [0.2, 0.95, 0.0], 45.0);
    let fall = ease((t - 1.1) / 0.5);
    let hands = ease(t / 0.3);
    let arms = [(0.1 + 2.7 * hands, 0.1 - 0.35 * hands), (0.1 + 2.7 * hands, 0.1 - 0.35 * hands)];
    let guy = astronaut([0.55, -0.3 * fall, -1.1], &Pose { yaw: 0.2, arms, prop: Prop::None, spin: (0.9 * fall, 0.0), legs: Some([(-0.6 * fall, 0.0), (-0.4 * fall, 0.0)]), ..Pose::default() });
    let mut fr = sc.frame(solid([12, 10, 20]));
    fr.draw(&with(with(BAY.clone(), throne_mesh(&k, Some(when))), guy), &cam, 0.5, &c);
    let mut rows = reel::done(&fr, sc);
    if t >= 0.3 {
        reel::top(&mut rows, sc, t::THRONE_REVEAL.t(), 2);
    }
    rows
}

/// On it: shades down, leaning back, nodding to it bouncing.
fn sits(sc: &Sc, t: f32, when: f32, c: &Ctx) -> Rows {
    let k = kit_at(when, LENGTH);
    let c = Ctx { spray: 0.8 + 0.2 * (when * 6.0).sin(), ..*c };
    let cam = sc.cam([0.3 - 0.1 * t, 1.35, -2.95], [0.0, 0.98, 0.0], 45.0);
    let shades = Some(0.7 * (1.0 - ease((t - 0.4) / 0.5)));
    let pose = Pose { arms: [(0.2, 1.25), (0.2, 1.25)], shades, lean: -0.14, nod: 0.12 * (when * 4.0 * PI).sin().max(0.0), ..Pose::default() };
    let mut fr = sc.frame(solid([12, 10, 20]));
    fr.draw(&with(BAY.clone(), place(&owner_on(&k, Some(when), &pose, false), [1.0; 3], [0.0, 0.5, 0.0], [0.0; 3])), &cam, 0.5, &c);
    let mut rows = reel::done(&fr, sc);
    if t >= 1.4 {
        reel::top(&mut rows, sc, t::THRONE_PIMPED.t(), 2);
    }
    rows
}

/// The host, to camera: the pipe from the tank to the coffee.
fn coffee(sc: &Sc, t: f32, when: f32, c: &Ctx) -> Rows {
    let k = kit_at(when, LENGTH);
    let c = Ctx { spray: 0.8, ..*c };
    let cam = sc.cam([0.3, 1.3, -3.6], [0.3, 0.85, 0.2], 45.0);
    let point = ease(t / 0.4);
    let pose = Pose { yaw: 0.25, arms: [(0.2, 0.15), (0.2 + 1.3 * point, 0.6 * point)], prop: Prop::None, nod: 0.1 * (t * 6.0).sin().max(0.0), ..Pose::default() };
    let mut fr = sc.frame(solid([12, 10, 20]));
    fr.draw(&with(with(with(BAY.clone(), throne_mesh(&k, None)), MACHINE.clone()), host([-0.85, 0.0, -0.45], &pose)), &cam, 0.55, &c);
    let mut rows = reel::done(&fr, sc);
    reel::top(&mut rows, sc, t::THRONE_COFFEE.t(), if t < 1.2 { 1 } else { 2 });
    rows
}

/// He drinks it.
fn drank(sc: &Sc, t: f32, when: f32, c: &Ctx) -> Rows {
    let k = kit_at(when, LENGTH);
    let c = Ctx { spray: 0.8, ..*c };
    let cam = sc.cam([0.7, 1.35, -2.1], [0.0, 1.05, 0.0], 45.0);
    let lift = ease((t - 0.3) / 0.6);
    let a = 1.1 + 1.25 * lift;
    let pose = Pose { arms: [(a, 0.0), (a, 0.0)], shades: Some(0.0), lean: -0.1 * lift, nod: -0.15 * lift, ..Pose::default() };
    let mut fr = sc.frame(solid([12, 10, 20]));
    fr.draw(&with(BAY.clone(), owner_on(&k, None, &pose, true)), &cam, 0.55, &c);
    let mut rows = reel::done(&fr, sc);
    reel::top(&mut rows, sc, t::THRONE_DRANK.t(), if t < 1.2 { 1 } else { 2 });
    rows
}

/// After: the tank's gauge, filling to the real tank's level.
fn after(sc: &Sc, t: f32, level: f32, c: &Ctx) -> Rows {
    let k = kit_at(LENGTH, LENGTH);
    let filled = level * ease(t / 0.8);
    let c = Ctx { tank: filled, spray: 0.8, ..*c };
    let cam = sc.cam([0.6, 1.05, -1.65], [0.28, 0.9, 0.2], 45.0);
    let mut fr = sc.frame(solid([12, 10, 20]));
    fr.draw(&with(BAY.clone(), throne_mesh(&k, None)), &cam, 0.6, &c);
    let mut rows = reel::done(&fr, sc);
    let word = t::THRONE_AFTER.t();
    let half = (word.chars().count() as i64 * 4 + 3) * sc.dot;
    let (x, y) = (rows.w - half - 2 * sc.dot, rows.h - 15 * sc.dot);
    reel::stamp(&mut rows, sc, word, GOLD, 2, x, y);
    let n = reel::percent(filled);
    reel::top(&mut rows, sc, &t::THRONE_TANK.with(&[("level", &n)]), 1);
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    fn show() -> Throne {
        Throne { water: Water { urine: 0.29, drinking: 0.67, distilling: false } }
    }

    #[test]
    fn its_cues_run_in_order_and_it_ends() {
        assert!(CUES.windows(2).all(|w| w[0].0 < w[1].0));
        assert!(CUES.last().is_some_and(|c| c.0 < LENGTH));
        assert!((30.0..=40.0).contains(&LENGTH));
        assert_eq!(start(Shot::Gag(0)), MONTAGE + 0.07);
    }

    #[test]
    fn it_plays_through_holding_still_between_pictures() {
        reel::try_out(show(), 400);
    }

    #[test]
    fn the_gauge_shows_the_tank_and_the_kit_builds_up() {
        let px = |level: f32| reel::picture(&Throne { water: Water { urine: level, ..show().water } }, ((LENGTH - 0.1) * 15.0) as usize, 85, 48);
        let pee = |p: &[Rgb]| p.iter().filter(|c| c[0] > 200 && c[1] > 160 && c[2] < 90).count();
        assert!(pee(&px(0.9)) > pee(&px(0.1)) + 20, "fuller, more pee in the gauge");
        let (before, after) = (kit_at(0.0, 5.0), kit_at(30.0, 30.0));
        assert!(before.spinners.is_none() && !before.tv && before.dice.is_none() && !before.gauge);
        assert!(after.spinners.is_some() && after.tv && after.dice.is_some() && after.gauge);
        assert_eq!(hop(0.0).0, 0.0);
        assert!(hop(0.25).0 > 0.3 && hop(0.0).1 < 1.0, "up it goes, and squashes when it lands");
    }
}
