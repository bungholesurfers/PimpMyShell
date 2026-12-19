//! PIMP MY THRONE, a show of PTV's (after the 2004 car makeovers, not a frame of them): the station's sad beige toilet, BEFORE;
//! the host, cap and chain, come to pimp it; into ORBIT CUSTOMS, and the crew's work, a gag every two seconds (candy paint, the
//! skins ident's skins landing on 80s mauve and seafoam; spinners, which keep spinning; hydraulics; neon underglow; a TV on the
//! tank; a gold seat and fuzzy dice); the reveal, the owner's face, and him on it, shades down; and what's true of the station's
//! water recovery: WE HOOKED YO PEE TO YO COFFEE. AFTER: the gauge on the tank, at the real tank's level. 40 s.

use std::f32::consts::PI;
use std::sync::LazyLock;

use super::Now;
use super::bumps::{CABINET, GOLD, INK, PEE, PEE_DARK, Pose, Prop, RED, Rows, SEAT, SKINS, SUIT, Sc, WHITE, astronaut, held, screen_mat, seat_top, solid, sunburst, with};
use super::reel::{self, Reel, Water};
use super::news;
use pms_draw::solid::{Ctx, Frame, Mat, Mesh, Rgb, Side, V3, add, all, at, color, cube, ease, mix, mul, noise, one, only, place, shade, textured};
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
pub(super) fn busted(_: &Ctx, _: [i32; 2], _u: f32, _v: f32, o: V3) -> Rgb {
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
pub(super) fn gold_seat(_: &Ctx, _: [i32; 2], _u: f32, _v: f32, o: V3) -> Rgb {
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
pub(super) fn gauge(c: &Ctx, _: [i32; 2], u: f32, v: f32, _o: V3) -> Rgb {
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

pub(super) fn loo_floor(_: &Ctx, _: [i32; 2], _u: f32, _v: f32, o: V3) -> Rgb {
    if ((o[0] / 0.32).floor() as i64 + (o[2] / 0.32).floor() as i64) % 2 != 0 { [150, 146, 134] } else { [132, 128, 120] }
}

/// The station's wall: off-white panels, their seams, a handrail.
pub(super) fn loo_wall(_: &Ctx, _: [i32; 2], _u: f32, _v: f32, o: V3) -> Rgb {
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
pub(super) fn bay_floor(c: &Ctx, _: [i32; 2], _u: f32, _v: f32, o: V3) -> Rgb {
    let plate = if ((o[0] + o[2]) * 7.0).rem_euclid(1.0) < 0.12 || ((o[0] - o[2]) * 7.0).rem_euclid(1.0) < 0.12 { [92, 94, 106] } else { [64, 66, 78] };
    let d = (o[0] / 0.85).powi(2) + ((o[2] - 0.0) / 0.75).powi(2);
    if c.spray > 0.0 && d < 1.0 { mix(plate, NEON, c.spray * (1.0 - d).sqrt()) } else { plate }
}

/// Its walls, corrugated, with a neon strip.
pub(super) fn bay_wall(_: &Ctx, _: [i32; 2], _u: f32, _v: f32, o: V3) -> Rgb {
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
pub(super) fn worn(p: &Pose, pos: V3, head: &[pms_draw::solid::Face], chest: &[pms_draw::solid::Face]) -> Mesh {
    let mut upper = place(head, [1.0; 3], [p.nod, p.look, -p.sway * 0.7], [0.0, 1.34, 0.0]);
    upper.extend_from_slice(chest);
    let body = place(&at(&upper, [0.0, -0.72, 0.0]), [1.0; 3], [p.lean, 0.0, p.sway], [0.0, 0.72, 0.0]);
    let bob = p.walk.map_or(0.0, |w| w.sin().abs() * 0.03);
    place(&at(&body, [0.0, -0.9, 0.0]), [1.0; 3], [p.spin.0, p.yaw, p.spin.1], [pos[0], pos[1] + 0.9 + bob, pos[2]])
}

/// The host's trucker cap, on the helmet, its peak off to the side.
pub(super) static CAP_MESH: LazyLock<Mesh> = LazyLock::new(|| {
    let mut m = cube([-0.23, 0.38, -0.23], [0.23, 0.52, 0.23], one(Side::Front, color(CAP), color(WHITE)), false);
    // The brim 3 mm under the cap: flush with its underside, the two fought over which was nearer.
    m.extend(place(&cube([-0.19, 0.0, -0.24], [0.19, 0.04, 0.0], all(color(CAP)), false), [1.0; 3], [0.0, 0.6, 0.0], [0.0, 0.377, 0.0]));
    m
});

/// His gold chain, and its medallion.
pub(super) static CHAIN: LazyLock<Mesh> = LazyLock::new(|| {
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

/// `mesh` with its suit (what's the suit's white) in `suit` instead: a crowd's colors, candy paint, grime.
pub(super) fn suited(mesh: Mesh, suit: Mat) -> Mesh {
    mesh.into_iter().map(|f| if f.mat.tex.is_none() && f.mat.color == SUIT { pms_draw::solid::Face { mat: Mat { lit: f.mat.lit && suit.lit, ..suit }, ..f } } else { f }).collect()
}

/// The host: the astronaut, in a cap and a chain.
pub(super) fn host(pos: V3, p: &Pose) -> Mesh {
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

/// Which episode: the station's throne (the first); a spacesuit (they have a diaper in them, which is true); the Soyuz (it has a
/// toilet in its orbital module, which is true too). The same cues, the same shop, the same host; their own gags and lines.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Pimp {
    Throne,
    Suit,
    Soyuz,
}

/// The episodes, dealt round by the day (`reel::episode`).
const EPISODES: [Pimp; 3] = [Pimp::Throne, Pimp::Suit, Pimp::Soyuz];

/// What an episode says, cue by cue: its title, BEFORE's line, the host's, the montage's six, the owner's, him in it, and the
/// host's two at the end.
struct Words {
    title: t::Id,
    busted: t::Id,
    host: t::Id,
    gags: [t::Id; 6],
    reveal: t::Id,
    pimped: t::Id,
    coffee: t::Id,
    drank: t::Id,
}

impl Pimp {
    fn words(self) -> Words {
        match self {
            Pimp::Throne => Words {
                title: t::THRONE_TITLE,
                busted: t::THRONE_BUSTED,
                host: t::THRONE_HOST,
                gags: [t::THRONE_PAINT, t::THRONE_SPINNERS, t::THRONE_HYDRAULICS, t::THRONE_GLOW, t::THRONE_TV, t::THRONE_GOLD],
                reveal: t::THRONE_REVEAL,
                pimped: t::THRONE_PIMPED,
                coffee: t::THRONE_COFFEE,
                drank: t::THRONE_DRANK,
            },
            Pimp::Suit => Words {
                title: t::SUIT_TITLE,
                busted: t::SUIT_BUSTED,
                host: t::SUIT_HOST,
                gags: [t::THRONE_PAINT, t::SUIT_SPINNERS, t::THRONE_HYDRAULICS, t::THRONE_GLOW, t::SUIT_TV, t::SUIT_VISOR],
                reveal: t::SUIT_REVEAL,
                pimped: t::SUIT_UP,
                coffee: t::SUIT_DIAPER,
                drank: t::SUIT_WALK,
            },
            Pimp::Soyuz => Words {
                title: t::SOYUZ_TITLE,
                busted: t::SOYUZ_BUSTED,
                host: t::SOYUZ_HOST,
                gags: [t::SOYUZ_FLAMES, t::SOYUZ_SPINNERS, t::SOYUZ_HOPS, t::THRONE_GLOW, t::SOYUZ_FISH, t::SOYUZ_DICE],
                reveal: t::SOYUZ_REVEAL,
                pimped: t::THRONE_PIMPED,
                coffee: t::SOYUZ_TOILET,
                drank: t::SOYUZ_GO,
            },
        }
    }
}

/// The show, with the station's water as it was when it began.
#[derive(Clone)]
struct Throne {
    ep: Pimp,
    water: Water,
}

/// PIMP MY THRONE, now: the episode dealt for it, where the ads play (ads.rs), with an ad break after the garage door's gone up on
/// it and before the owner's face, as reality TV would have it.
pub(crate) fn throne(now: &Now) -> Box<dyn super::Bump> {
    let ep = EPISODES[reel::episode("throne", EPISODES.len(), 12).min(EPISODES.len() - 1)];
    let show = Throne { ep, water: Water::of(now) };
    if super::ads_on() { reel::broken("throne", show, start(Shot::Face), super::ads::act_break(now)) } else { reel::roll(show) }
}

/// What the episode on now is called, as `throne` deals it: for its open's card (mod.rs's `rated`).
pub(super) fn title_now() -> crate::lang::ptv::Id {
    match EPISODES[reel::episode("throne", EPISODES.len(), 12).min(EPISODES.len() - 1)] {
        Pimp::Throne => crate::lang::ptv::SHOW_THRONE,
        Pimp::Suit => crate::lang::ptv::SHOW_SUIT,
        Pimp::Soyuz => crate::lang::ptv::SHOW_SOYUZ,
    }
}

/// Every episode of PIMP MY THRONE, without its ad break: for the graphics card's twin's tests (gpu.rs).
#[cfg(test)]
pub(super) fn every_episode(now: &Now) -> Vec<Box<dyn super::Bump>> {
    EPISODES.iter().map(|ep| reel::roll(Throne { ep: *ep, water: Water::of(now) })).collect()
}

/// The first episode from its act break on: for the transitions' pictures (sheets.rs).
#[cfg(test)]
pub(super) fn after_break(now: &Now) -> Box<dyn super::Bump> {
    reel::roll_range(Throne { ep: Pimp::Throne, water: Water::of(now) }, start(Shot::Face), LENGTH)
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

    /// After the title and BEFORE (whose stamp is at the bottom), over the host and the shop and the montage's first gags. It names
    /// the episode its title card did: the suit and the Soyuz are shows of their own, from the same shop.
    fn marquee(&self) -> Option<(f32, crate::lang::ptv::Id)> {
        use crate::lang::ptv as p;
        Some((8.2, match self.ep {
            Pimp::Throne => p::SHOW_THRONE,
            Pimp::Suit => p::SHOW_SUIT,
            Pimp::Soyuz => p::SHOW_SOYUZ,
        }))
    }

    fn draw(&self, shot: Shot, t: f32, sc: &Sc) -> Rows {
        let when = start(shot) + t;
        let c = Ctx { t: when, f: (when * 15.0) as i64, tank: self.water.urine, ..Ctx::default() };
        let ep = self.ep;
        match shot {
            Shot::Flash => reel::flat(sc, FLASH),
            Shot::Title => title(sc, ep, t, &c),
            Shot::Before => before(sc, ep, t, &c),
            Shot::HostIn | Shot::HostTalks => arrives(sc, ep, shot == Shot::HostTalks, t, &c),
            Shot::Shop => shop(sc, ep, t, &c),
            Shot::Gag(g) => gag(sc, ep, g, t, when, &c),
            Shot::Reveal => reveal(sc, ep, t, when, &c),
            Shot::Face => face(sc, ep, t, when, &c),
            Shot::Sits => sits(sc, ep, t, when, &c),
            Shot::Coffee => coffee(sc, ep, t, when, &c),
            Shot::Drank => drank(sc, ep, t, when, &c),
            Shot::After => after(sc, ep, t, self.water.urine, &c),
            Shot::Over => after(sc, ep, 1.0, self.water.urine, &c),
        }
    }
}

// --- The suit, and the Soyuz ---------------------------------------------------------------------------------------------------

/// Whether the montage's gag `g` is done by `when` seconds into the show.
fn done(when: f32, g: usize) -> bool {
    when >= MONTAGE + g as f32 * GAG
}

/// Candy paint on a suit: each panel mauve to seafoam, with flake in it.
pub(super) fn candy_suit(_: &Ctx, _: [i32; 2], _u: f32, v: f32, o: V3) -> Rgb {
    if noise(&[(o[0] * 70.0 + 300.0) as i64, (o[1] * 70.0 + 300.0) as i64, (o[2] * 70.0 + 300.0) as i64]) > 246 {
        return GLINT;
    }
    mix(MAUVE, SEAFOAM, v)
}

/// The suit standing empty: slumped, its arms hanging, as it hangs in the airlock.
const EMPTY: Pose = Pose { yaw: 0.0, walk: None, look: 0.0, nod: -0.35, arms: [(0.06, 0.1), (0.06, 0.1)], prop: Prop::None, sit: false, sway: 0.0, lean: -0.3, shades: None, spin: (0.0, 0.0), legs: None };

/// Stood up on its stand in the shop, arms a little out.
const STOOD: Pose = Pose { nod: 0.0, lean: 0.0, arms: [(0.15, 0.35), (0.15, 0.35)], ..EMPTY };

/// The suit as far as the crew have got `when` seconds in: grimy, then candy paint, boot spinners turning `t` seconds in, a TV on
/// its pack; standing at the origin as `pose` has it, on hydraulics `bounce` seconds in or not, and the gauge on its chest if it's
/// got one.
fn suit_mesh(t: f32, when: f32, pose: &Pose, bounce: Option<f32>, gauged: bool) -> Mesh {
    let (y, sy) = bounce.map_or((0.0, 1.0), hop);
    let paint = if done(when, 0) { textured(candy_suit) } else { textured(busted) };
    let p = Pose { prop: Prop::None, ..*pose };
    let mut m = suited(astronaut([0.0; 3], &p), paint);
    let mut chest = Vec::new();
    if done(when, 4) {
        chest.extend(cube([-0.2, 0.84, 0.38], [0.2, 1.24, 0.43], one(Side::Back, screen_mat(0, 0), color(CABINET)), false));
    }
    if gauged {
        chest.extend(cube([-0.11, 0.86, -0.19], [0.11, 1.18, -0.17], only(Side::Front, textured(gauge).unlit()), false));
    }
    m.extend(worn(&p, [0.0; 3], &[], &chest));
    if done(when, 1) && p.walk.is_none() && !p.sit {
        // The throne's spinners, small, on his boots' outsides.
        m.extend(place(&spinners(-t * 9.0), [0.72, 0.5, 0.5], [0.0; 3], [0.0, -0.04, 0.02]));
    }
    let mut m = place(&m, [1.0 / sy.sqrt(), sy, 1.0 / sy.sqrt()], [0.0; 3], [0.0, y, 0.0]);
    if y > 0.02 {
        for x in [-0.12f32, 0.12] {
            m.extend(cube([x - 0.025, 0.0, -0.06], [x + 0.025, y, -0.01], all(color(CHROME)), false));
        }
    }
    m
}

/// A suit on a hook, from the ceiling: its strap.
fn hook(x: f32, z: f32) -> Mesh {
    cube([x - 0.025, 1.75, z - 0.025], [x + 0.025, 2.3, z + 0.025], all(color([60, 60, 70])), false)
}

/// The Soyuz's service module, done with flames: red off its front, licking back to pee.
pub(super) fn flames(_: &Ctx, _: [i32; 2], _u: f32, _v: f32, o: V3) -> Rgb {
    let along = (o[0] + 0.25) / 0.95;
    let reach = 0.5 + 0.22 * ((o[1] + o[2]) * 13.0).sin().abs();
    if along < reach { mix(RED, PEE, along / reach) } else { [44, 22, 74] }
}

/// The Soyuz as far as the crew have got `when` seconds in, its middle at the origin, nose to -x, its wings out either side along
/// z: grimy, then candy paint and flames; its wings spinning about their long axes `t` seconds in; its periscope, and the dice off
/// it; and the gauge on its side, if it's got one.
fn soyuz_model(t: f32, when: f32, gauged: bool) -> Mesh {
    soyuz_mounted(t, when, gauged, -0.45)
}

/// `soyuz_model`, its wings `mount` round its long axis (0: flat out along z; the shop has them slanting, so that they're seen from
/// the front, and space has them near upright, as the first episode's garage did).
fn soyuz_mounted(t: f32, when: f32, gauged: bool, mount: f32) -> Mesh {
    let pimped = done(when, 0);
    let (shell, body) = if pimped { (textured(candy), textured(flames)) } else { (textured(busted), textured(busted)) };
    let mut m = cube([-1.5, -0.4, -0.4], [-0.85, 0.4, 0.4], all(shell), false);
    m.extend(cube([-0.85, -0.5, -0.5], [-0.25, 0.5, 0.5], all(shell), false));
    m.extend(cube([-0.25, -0.46, -0.46], [0.7, 0.46, 0.46], all(body), false));
    m.extend(cube([0.0, -0.48, -0.48], [0.12, 0.48, 0.48], all(color(if pimped { GOLD } else { [70, 70, 80] })), false));
    m.extend(cube([0.7, -0.22, -0.22], [0.9, 0.22, 0.22], all(color([60, 60, 66])), false));
    // The orbital module's window, and the periscope up off the descent module.
    m.extend(cube([-1.3, -0.12, -0.415], [-1.05, 0.14, -0.4], all(color([30, 40, 70]).unlit()), false));
    m.extend(cube([-0.62, 0.5, -0.6], [-0.5, 0.6, -0.4], all(color([110, 112, 122])), false));
    m.extend(cube([-0.62, 0.5, -0.6], [-0.5, 0.66, -0.52], all(color([110, 112, 122])), false));
    let spin = if done(when, 1) { -t * 6.0 } else { 0.0 };
    for (z0, z1) in [(0.46, 1.9), (-1.9, -0.46)] {
        let wing = cube([-0.225, -0.02, z0], [0.225, 0.02, z1], move |s| Some(if matches!(s, Side::Top | Side::Bottom) { textured(super::crib::solar) } else { color([90, 90, 100]) }), false);
        m.extend(place(&place(&wing, [1.0; 3], [0.0, 0.0, spin], [0.375, 0.0, 0.0]), [1.0; 3], [mount, 0.0, 0.0], [0.0; 3]));
    }
    if done(when, 5) {
        let swing = 0.5 * (t * 5.0).sin();
        let mut d = cube([-0.008, -0.2, -0.008], [0.008, 0.0, 0.008], all(color(WHITE)), false);
        d.extend(cube([-0.07, -0.33, -0.07], [0.07, -0.19, 0.07], all(color([255, 110, 190])), false));
        d.extend(cube([0.02, -0.4, -0.06], [0.14, -0.28, 0.06], all(color([250, 250, 250])), false));
        m.extend(place(&d, [1.0; 3], [0.0, 0.0, swing], [-0.56, 0.52, -0.57]));
    }
    if gauged {
        m.extend(cube([0.02, -0.3, -0.475], [0.5, 0.3, -0.46], only(Side::Front, textured(gauge).unlit()), false));
    }
    m
}

/// How the Soyuz sits in the shop: a little smaller, its middle this high.
const BAY_SCALE: f32 = 0.7;
const BAY_UP: f32 = 0.7;

/// The Soyuz in the shop, as `soyuz_model`, lifted `lift`, turned `yaw` round.
fn soyuz_in_bay(t: f32, when: f32, lift: f32, yaw: f32, gauged: bool) -> Mesh {
    place(&soyuz_model(t, when, gauged), [BAY_SCALE; 3], [0.0, yaw, 0.0], [0.0, BAY_UP + lift, 0.0])
}

/// The fish tank in the Soyuz's window, once it's got one: the water a floating ball, as water is up there, orange fish in it.
fn fish_tank(fr: &mut Frame, cam: &pms_draw::solid::Cam, lift: f32, yaw: f32, t: f32) {
    let at = add(pms_draw::solid::turn(mul([-1.18, 0.01, -0.44], BAY_SCALE), [0.0, yaw, 0.0]), [0.0, BAY_UP + lift, 0.0]);
    fr.blob(cam, at, 0.1, [40, 120, 220]);
    fr.blob(cam, add(at, [-0.03, 0.035, -0.02]), 0.03, [170, 220, 255]);
    for i in 0..3 {
        let a = t * 2.0 + i as f32 * 2.1;
        fr.blob(cam, add(at, [0.05 * a.cos(), 0.04 * (a * 1.3).sin(), -0.06]), 0.016, [255, 140, 30]);
    }
}

/// How high the Soyuz has hopped, `t` seconds into its gag: up it goes, and stays up, as nothing brings it down in zero-g, till
/// the host pulls it down.
fn zero_g_hop(t: f32) -> f32 {
    0.55 * ease(t / 0.3) * (1.0 - ease((t - 1.35) / 0.45))
}

/// The suit's owner: a crew member in a T-shirt and jeans.
const CREW: news::Look = news::Look { skin: [214, 170, 132], hair: [70, 46, 30], style: news::Hair::Short, jacket: [60, 110, 200], shirt: [60, 110, 200], rolled: true };
const JEANS: (Rgb, Rgb) = ([50, 70, 120], [232, 232, 236]);

/// A diaper, held up: the suit's own (it's called the MAG).
static DIAPER: LazyLock<Mesh> = LazyLock::new(|| {
    let mut m = cube([-0.17, -0.12, -0.03], [0.17, 0.1, 0.03], all(color([246, 246, 250])), false);
    for x in [-0.2f32, 0.15] {
        m.extend(cube([x, 0.02, -0.035], [x + 0.05, 0.08, 0.035], all(color([120, 190, 240])), false));
    }
    m
});

/// The subject of `ep`, done up as far as `when` (its turning parts `t` seconds in), on the shop's floor at the origin, bouncing
/// `bounce` seconds in or not.
fn subject(ep: Pimp, t: f32, when: f32, bounce: Option<f32>) -> Mesh {
    match ep {
        Pimp::Throne => throne_mesh(&kit_at(t, when), bounce),
        Pimp::Suit => suit_mesh(t, when, &STOOD, bounce, false),
        Pimp::Soyuz => soyuz_in_bay(t, when, bounce.map_or(0.0, |b| hop(b).0 * 0.5), 0.0, false),
    }
}

// --- The shots -----------------------------------------------------------------------------------------------------------------

/// The title over a sunburst, the finished subject turning under it.
/// The makeover show's title on the card: Shrikhand, a groovy 70s display face, as the real show's logo had one; PimpMyShell brings
/// it (assets/fonts/, feed/fonts.rs), as Windows has nothing like it. The sets keep their dots.
static TITLE_FACE: crate::feed::fonts::Cast = crate::feed::fonts::Cast { role: "PTV's makeover show's title", cuts: &[crate::feed::fonts::Cut::new("Shrikhand", 400, crate::feed::fonts::NORMAL)], track: 0.02 };

fn title(sc: &Sc, ep: Pimp, t: f32, c: &Ctx) -> Rows {
    let cam = sc.cam([0.0, 1.0, -4.1], [0.0, 0.8, 0.0], 45.0);
    let mut fr = sc.frame(sunburst(sc, [255, 70, 170], [120, 40, 200], t * 0.9, 12.0));
    let pop = 0.25 + 0.75 * ease(t / 0.5);
    let yaw = 0.5 * (t * 2.2).sin() - 0.35;
    let mesh = match ep {
        Pimp::Throne => place(&throne_mesh(&kit_at(t, LENGTH), None), [pop; 3], [0.0, yaw, 0.0], [0.0; 3]),
        Pimp::Suit => place(&suit_mesh(t, LENGTH, &STOOD, None, false), [pop * 0.78; 3], [0.0, yaw, 0.0], [0.0, 0.05, 0.0]),
        Pimp::Soyuz => place(&soyuz_mounted(t, LENGTH, false, -1.0), [pop * 0.62; 3], [0.25, yaw * 1.6 + 0.6, 0.0], [0.0, 0.75, 0.0]),
    };
    fr.draw(&mesh, &cam, 0.65, c);
    let mut rows = super::bumps::halved(&fr, sc);
    let words = reel::lines(ep.words().title.t());
    // As big as it's composed; on the feed, no wider than title safe.
    let (left, _, right, _) = super::bumps::graphics(rows.w, rows.h);
    let d = super::fine::set_in(&TITLE_FACE, || words.iter().map(|l| super::fine::fitted(l, sc.dot * 2, right - left)).min().unwrap_or(sc.dot * 2));
    let last = words.len().saturating_sub(1) as i64;
    for (i, line) in words.iter().enumerate() {
        let i = i as i64;
        // Inside title safe, on the feed (bumps.rs's `graphics`).
        let (_, top, _, foot) = super::bumps::graphics(rows.w, rows.h);
        let y = if i == last && i > 0 { foot - 13 * sc.dot } else { top + 2 * sc.dot + i * 12 * sc.dot };
        if t >= 0.3 + i as f32 * 0.5 {
            super::fine::set_in(&TITLE_FACE, || {
                rows.text(line, y, PEE, d, None, Some(INK));
                drips(&mut rows, sc, line, y, d, t - 0.3 - i as f32 * 0.5, i);
            });
        }
    }
    rows
}

/// Pee running off the bottoms of a line's letters, as it does off the P: a few, longer as `t` goes on.
fn drips(rows: &mut Rows, sc: &Sc, line: &str, y: i64, d: i64, t: f32, seed: i64) {
    if super::fine::fine() {
        return super::fine::drips(rows, line, y, d, sc.dot, t, seed);
    }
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

/// BEFORE, stamped on the picture, and after a moment what's wrong with it.
fn stamped_before(rows: &mut Rows, sc: &Sc, ep: Pimp, t: f32) {
    if t >= 0.4 {
        let word = t::THRONE_BEFORE.t();
        let half = (super::fine::width(word, sc.dot) + 4 * sc.dot) / 2;
        let (_, _, right, foot) = super::bumps::graphics(rows.w, rows.h);
        let (x, y) = (right - half - 3 * sc.dot, foot - 12 * sc.dot);
        reel::stamp(rows, sc, word, RED, 1, x, y);
    }
    if t >= 1.6 {
        reel::top(rows, sc, ep.words().busted.t(), 2);
    }
}

/// Space round the station, Earth below: for the Soyuz's scenes outside.
fn outside(sc: &Sc, cam: &pms_draw::solid::Cam) -> Frame {
    sc.frame(super::bumps::sky(cam, Some(pms_draw::solid::norm([0.2, -0.9, 0.3])), 0.9))
}

/// The station's port the Soyuz is docked at, by its nose.
fn port() -> Mesh {
    cube([-3.4, -0.3, -0.3], [-1.5, 0.3, 0.3], all(color([206, 206, 212])), false)
}

/// Before: the throne in the bathroom, the light flickering, a fly; the suit hung in the airlock, slumped and grimy, the light
/// flickering; the Soyuz at its port over Earth, grimy and dusty.
fn before(sc: &Sc, ep: Pimp, t: f32, c: &Ctx) -> Rows {
    let step = (t * 3.0) as i64;
    let dim = noise(&[step, 41]) > 170;
    let mut rows = match ep {
        Pimp::Throne => {
            let cam = sc.cam([0.85, 1.1, -1.95], [-0.05, 0.72, 0.2], 45.0);
            let mut fr = sc.frame(solid(if dim { [30, 30, 28] } else { [70, 70, 64] }));
            fr.draw(&with(LOO.clone(), commode(&Kit::plain(textured(busted)))), &cam, if dim { 0.25 } else { 0.55 }, c);
            let (fx, fy) = (0.2 + 0.25 * (noise(&[step, 1]) as f32 / 255.0 - 0.5), 1.0 + 0.3 * (noise(&[step, 2]) as f32 / 255.0 - 0.5));
            fr.blob(&cam, [fx, fy, -0.2], 0.018, [10, 10, 10]);
            reel::done(&fr, sc)
        }
        Pimp::Suit => {
            let cam = sc.cam([0.7, 1.35, -2.3], [0.0, 1.05, 0.5], 45.0);
            let mut fr = sc.frame(solid(if dim { [24, 24, 26] } else { [60, 60, 62] }));
            let hung = with(place(&suit_mesh(t, 0.0, &EMPTY, None, false), [1.0; 3], [0.0, 0.25, 0.0], [0.0, 0.08, 0.6]), hook(0.0, 0.55));
            fr.draw(&with(super::crib::HALL.clone(), hung), &cam, if dim { 0.22 } else { 0.55 }, c);
            reel::done(&fr, sc)
        }
        Pimp::Soyuz => {
            let cam = sc.cam([0.9 - 0.08 * t, 0.9, -5.2], [-0.4, 0.0, 0.0], 45.0);
            let mut fr = outside(sc, &cam);
            fr.draw(&with(port(), soyuz_mounted(t, 0.0, false, -1.3)), &cam, 0.55, c);
            // Dust off it, drifting.
            for i in 0..6i64 {
                let k = ((t * 0.4 + noise(&[i, 43]) as f32 / 255.0) % 1.0) * 1.2;
                fr.blob(&cam, [-1.0 + (noise(&[i, 44]) as f32 / 255.0) * 1.8 + k * 0.4, 0.5 + k * 0.5, -0.5], 0.02, [150, 140, 120]);
            }
            reel::done(&fr, sc)
        }
    };
    stamped_before(&mut rows, sc, ep, t);
    rows
}

/// The host floats in (on a jetpack, outside), and says what he's come for.
fn arrives(sc: &Sc, ep: Pimp, talking: bool, t: f32, c: &Ctx) -> Rows {
    let (pos, pose) = if talking {
        let pump = (t * 7.0).sin();
        let arms = [(2.4 + 0.3 * pump, 0.5), (0.9 + 0.3 * pump, -0.1)];
        ([0.95, 0.05 + 0.03 * (t * 2.0).sin(), -0.35], Pose { yaw: -0.45, arms, prop: Prop::None, nod: 0.12 * (t * 7.0).sin().max(0.0), ..Pose::default() })
    } else {
        let k = ease(t / 1.3);
        ([2.9 - 1.95 * k, 0.25 - 0.2 * k, -0.35], Pose { yaw: -0.45 - 0.9 * (1.0 - k), arms: [(1.9, 0.9), (1.9, 0.9)], prop: Prop::None, spin: (0.0, 0.3 * (1.0 - k)), legs: Some([(0.3, -0.5), (-0.1, -0.2)]), ..Pose::default() })
    };
    let mut rows = match ep {
        Pimp::Throne => {
            let cam = sc.cam([0.9, 1.3, -4.0], [0.45, 0.95, 0.2], 45.0);
            let mut fr = sc.frame(solid([70, 70, 64]));
            fr.draw(&with(with(LOO.clone(), commode(&Kit::plain(textured(busted)))), host(pos, &pose)), &cam, 0.55, c);
            reel::done(&fr, sc)
        }
        Pimp::Suit => {
            let cam = sc.cam([1.0, 1.4, -3.4], [0.45, 1.0, 0.4], 45.0);
            let mut fr = sc.frame(solid([60, 60, 62]));
            let hung = with(place(&suit_mesh(t, 0.0, &EMPTY, None, false), [1.0; 3], [0.0, 0.25, 0.0], [0.0, 0.08, 0.6]), hook(0.0, 0.55));
            fr.draw(&with(with(super::crib::HALL.clone(), hung), host(pos, &pose)), &cam, 0.55, c);
            reel::done(&fr, sc)
        }
        Pimp::Soyuz => {
            // Outside, on a jetpack: its thrust out behind and under him.
            let cam = sc.cam([1.2, 0.8, -5.0], [0.3, 0.1, 0.0], 45.0);
            let mut fr = outside(sc, &cam);
            let pos = add(pos, [0.4, -0.6, -0.6]);
            fr.draw(&with(with(port(), soyuz_mounted(t, 0.0, false, -1.3)), host(pos, &pose)), &cam, 0.55, c);
            for i in 0..4 {
                let k = ((t * 6.0 + i as f32 * 0.25) % 1.0) * 0.4;
                let flare = if talking { 0.5 } else { 1.0 };
                fr.blob(&cam, add(pos, [0.15 + k * flare, 0.75 - k * 0.6, 0.35 + k * 0.3]), (0.07 - k * 0.1) * flare + 0.02, if i % 2 == 0 { PEE } else { [255, 150, 40] });
            }
            reel::done(&fr, sc)
        }
    };
    if talking {
        reel::top(&mut rows, sc, ep.words().host.t(), 2);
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
    rows.bug(sc.t);
    rows
}

/// The garage's camera, from in front.
fn front_cam(sc: &Sc) -> pms_draw::solid::Cam {
    sc.cam([0.0, 1.0, -3.4], [0.0, 0.75, 0.0], 45.0)
}

/// Into the shop, and the door comes down.
fn shop(sc: &Sc, ep: Pimp, t: f32, c: &Ctx) -> Rows {
    let mut fr = sc.frame(solid([30, 28, 44]));
    fr.draw(&with(BAY.clone(), subject(ep, t, 0.0, None)), &front_cam(sc), 0.55, c);
    garage(sc, &fr, ease(t / 0.6), t >= 0.5)
}

/// The montage: a gag each, the subject as far as it's got, from its own angle.
fn gag(sc: &Sc, ep: Pimp, g: usize, t: f32, when: f32, c: &Ctx) -> Rows {
    let mut c = *c;
    let (mut ambient, mut bg) = (0.6, [30, 28, 44]);
    if g == 3 {
        c.spray = 0.75 + 0.25 * (t * 6.0).sin();
        (ambient, bg) = (0.35, [12, 10, 20]);
    }
    let (mesh, cam, tank_at) = match ep {
        Pimp::Throne => {
            let mut k = kit_at(when, when);
            let mut bounce = None;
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
                3 => sc.cam([1.2, 0.6, -2.4], [0.0, 0.55, 0.1], 45.0),
                4 => sc.cam([0.7, 1.75, -1.5], [0.0, 1.35, 0.25], 45.0),
                _ => sc.cam([0.9, 1.45, -1.4], [0.15, 0.95, 0.1], 45.0),
            };
            (throne_mesh(&k, bounce), cam, None)
        }
        Pimp::Suit => {
            let (mut pose, mut yaw, mut bounce) = (STOOD, 0.0, None);
            let cam = match g {
                0 => sc.cam([1.3, 1.3, -2.4], [0.0, 0.95, 0.0], 45.0),
                1 => sc.cam([0.75, 0.32, -1.0], [0.08, 0.1, 0.0], 45.0),
                2 => {
                    bounce = Some(t);
                    pose.arms = [(0.3, 0.9), (0.3, 0.9)];
                    sc.cam([-1.2, 1.0, -2.8], [0.0, 0.95, 0.0], 45.0)
                }
                3 => sc.cam([1.2, 0.7, -2.6], [0.0, 0.75, 0.0], 45.0),
                4 => {
                    yaw = PI + 0.45;
                    sc.cam([0.4, 1.25, -1.9], [0.0, 1.05, 0.0], 45.0)
                }
                _ => sc.cam([0.35, 1.62, -0.95], [0.0, 1.56, 0.0], 45.0),
            };
            (place(&suit_mesh(when, when, &pose, bounce, false), [1.0; 3], [0.0, yaw, 0.0], [0.0; 3]), cam, None)
        }
        Pimp::Soyuz => {
            let (mut lift, mut extra) = (0.0, Vec::new());
            let cam = match g {
                0 => sc.cam([1.4, 1.0, -2.4], [0.1, 0.6, 0.0], 45.0),
                1 => sc.cam([-1.1, 1.7, -2.3], [0.0, 0.6, 0.0], 45.0),
                2 => {
                    // It hops, and stays up, till the host pulls it down on a line.
                    lift = zero_g_hop(t);
                    let pull = ease((t - 1.1) / 0.3);
                    let pose = Pose { yaw: -0.5, arms: [(2.6 - 0.8 * pull, 0.3), (2.4 - 0.8 * pull, 0.2)], prop: Prop::None, legs: Some([(0.3, -0.6), (-0.2, -0.3)]), ..Pose::default() };
                    let at = [1.35, 0.0, -0.5];
                    extra.extend(host(at, &pose));
                    extra.extend(super::crib::beam([1.2, 1.5 - 0.3 * pull, -0.6], [0.9 * BAY_SCALE, BAY_UP + lift, 0.0], 0.01, color([240, 240, 240])));
                    sc.cam([-1.3, 1.0, -2.9], [0.2, 0.85, 0.0], 45.0)
                }
                3 => sc.cam([1.2, 0.5, -2.6], [0.0, 0.5, 0.0], 45.0),
                4 => sc.cam([-0.35, 0.75, -1.35], [-0.65, 0.62, 0.0], 45.0),
                _ => sc.cam([0.3, 1.3, -1.6], [-0.3, 0.85, 0.0], 45.0),
            };
            (with(soyuz_in_bay(when, when, lift, 0.0, false), extra), cam, Some(lift))
        }
    };
    let mut fr = sc.frame(solid(bg));
    fr.draw(&with(BAY.clone(), mesh), &cam, ambient, &c);
    if let Some(lift) = tank_at.filter(|_| done(when, 4)) {
        fish_tank(&mut fr, &cam, lift, 0.0, when);
    }
    let mut rows = reel::done(&fr, sc);
    if ep == Pimp::Suit && g == 5 {
        // 24 karat: it already was. Glints off it.
        let k = (t * 3.0) as i64;
        for i in 0..2i64 {
            let (gx, gy) = (rows.w / 2 + (noise(&[k, i, 91]) - 128) * rows.w / 400, rows.h / 2 + (noise(&[k, i, 92]) - 128) * rows.h / 500);
            reel::glint(&mut rows, gx, gy, 2 * sc.dot + i, [255, 250, 220]);
        }
    }
    reel::top(&mut rows, sc, ep.words().gags[g.min(5)].t(), 2);
    rows
}

/// The door rolls up on it: bouncing, spinning, glowing.
fn reveal(sc: &Sc, ep: Pimp, t: f32, when: f32, c: &Ctx) -> Rows {
    let mut fr = sc.frame(solid([12, 10, 20]));
    let c = Ctx { spray: 0.8 + 0.2 * (t * 6.0).sin(), ..*c };
    let mesh = match ep {
        Pimp::Throne => throne_mesh(&kit_at(when, LENGTH), Some(t)),
        Pimp::Suit => suit_mesh(when, LENGTH, &STOOD, Some(t), false),
        Pimp::Soyuz => soyuz_in_bay(when, LENGTH, hop(t).0 * 0.5, 0.0, false),
    };
    fr.draw(&with(BAY.clone(), mesh), &front_cam(sc), 0.45, &c);
    if ep == Pimp::Soyuz {
        fish_tank(&mut fr, &front_cam(sc), hop(t).0 * 0.5, 0.0, when);
    }
    garage(sc, &fr, 1.0 - ease((t - 0.2) / 0.7), false)
}

/// The owner sees it: hands to his helmet (his head), and over he goes; or, the Soyuz's, he faints, floating, turning slowly.
fn face(sc: &Sc, ep: Pimp, t: f32, when: f32, c: &Ctx) -> Rows {
    let c = Ctx { spray: 0.8 + 0.2 * (when * 6.0).sin(), ..*c };
    let cam = sc.cam([0.15, 1.35, -3.0], [0.2, 0.95, 0.0], 45.0);
    let fall = ease((t - 1.1) / 0.5);
    let hands = ease(t / 0.3);
    let arms = [(0.1 + 2.7 * hands, 0.1 - 0.35 * hands), (0.1 + 2.7 * hands, 0.1 - 0.35 * hands)];
    let owner = match ep {
        Pimp::Throne => astronaut([0.55, -0.3 * fall, -1.1], &Pose { yaw: 0.2, arms, prop: Prop::None, spin: (0.9 * fall, 0.0), legs: Some([(-0.6 * fall, 0.0), (-0.4 * fall, 0.0)]), ..Pose::default() }),
        Pimp::Suit => {
            let pose = news::Pose { nod: 0.15 - 0.3 * fall, talk: true, arms: [(2.5 * hands, 0.55 * hands, 2.1 * hands); 2], ..news::Pose::default() };
            place(&at(&news::standing(&CREW, &pose, JEANS, [(0.0, 0.0); 2]), [0.0, -1.0, 0.0]), [1.0; 3], [-0.9 * fall, 0.2, 0.0], [0.6, 1.0 - 0.25 * fall, -1.1])
        }
        Pimp::Soyuz => {
            // Out cold, adrift.
            let out = ease((t - 0.6) / 0.6);
            let limp = [(0.1 + 2.7 * hands * (1.0 - out) + 0.8 * out, 0.1 + 0.6 * out), (0.1 + 2.7 * hands * (1.0 - out) + 0.5 * out, 0.1 + 0.8 * out)];
            astronaut([0.55, 0.2 * out, -1.1], &Pose { yaw: 0.2 + 0.4 * out, arms: limp, prop: Prop::None, nod: 0.3 * out, spin: (0.3 * out, 0.5 * out * t), legs: Some([(0.4 * out, -0.6 * out), (0.1 * out, -0.3 * out)]), ..Pose::default() })
        }
    };
    let mut fr = sc.frame(solid([12, 10, 20]));
    fr.draw(&with(with(BAY.clone(), subject(ep, when, LENGTH, Some(when))), owner), &cam, 0.5, &c);
    let mut rows = reel::done(&fr, sc);
    if t >= 0.3 {
        reel::top(&mut rows, sc, ep.words().reveal.t(), 2);
    }
    rows
}

/// On it, in it: shades down, nodding to it bouncing.
fn sits(sc: &Sc, ep: Pimp, t: f32, when: f32, c: &Ctx) -> Rows {
    let c = Ctx { spray: 0.8 + 0.2 * (when * 6.0).sin(), ..*c };
    let shades = Some(0.7 * (1.0 - ease((t - 0.4) / 0.5)));
    let nod = 0.12 * (when * 4.0 * PI).sin().max(0.0);
    let (mesh, cam) = match ep {
        Pimp::Throne => {
            let pose = Pose { arms: [(0.2, 1.25), (0.2, 1.25)], shades, lean: -0.14, nod, ..Pose::default() };
            (place(&owner_on(&kit_at(when, LENGTH), Some(when), &pose, false), [1.0; 3], [0.0, 0.5, 0.0], [0.0; 3]), sc.cam([0.3 - 0.1 * t, 1.35, -2.95], [0.0, 0.98, 0.0], 45.0))
        }
        Pimp::Suit => {
            // In it: the shades come down, and he leans back, cool.
            let pose = Pose { arms: [(0.25, 0.5), (1.5, 0.3)], shades, lean: 0.1, nod, ..STOOD };
            (place(&suit_mesh(when, LENGTH, &pose, Some(when), false), [1.0; 3], [0.0, 0.35, 0.0], [0.0; 3]), sc.cam([0.3 - 0.1 * t, 1.45, -2.6], [0.0, 1.1, 0.0], 45.0))
        }
        Pimp::Soyuz => {
            // Astride its orbital module, shades down.
            let y = hop(when).0 * 0.5;
            let rider = astronaut([-1.18 * BAY_SCALE, BAY_UP + 0.4 * BAY_SCALE - 0.73 + y, 0.0], &Pose { sit: true, arms: [(0.6, 0.4), (2.7, 0.3)], shades, lean: 0.12, nod, prop: Prop::None, ..Pose::default() });
            (with(soyuz_in_bay(when, LENGTH, y, 0.0, false), rider), sc.cam([0.4 - 0.1 * t, 1.5, -3.0], [-0.3, 0.95, 0.0], 45.0))
        }
    };
    let mut fr = sc.frame(solid([12, 10, 20]));
    fr.draw(&with(BAY.clone(), mesh), &cam, 0.5, &c);
    let mut rows = reel::done(&fr, sc);
    if t >= 1.4 {
        reel::top(&mut rows, sc, ep.words().pimped.t(), 2);
    }
    rows
}

/// The host, to camera: the pipe from the tank to the coffee; the suit's diaper, held up; the Soyuz's toilet.
fn coffee(sc: &Sc, ep: Pimp, t: f32, when: f32, c: &Ctx) -> Rows {
    let c = Ctx { spray: 0.8, ..*c };
    let cam = sc.cam([0.3, 1.3, -3.6], [0.3, 0.85, 0.2], 45.0);
    let point = ease(t / 0.4);
    let nod = 0.1 * (t * 6.0).sin().max(0.0);
    let mesh = match ep {
        Pimp::Throne => {
            let pose = Pose { yaw: 0.25, arms: [(0.2, 0.15), (0.2 + 1.3 * point, 0.6 * point)], prop: Prop::None, nod, ..Pose::default() };
            with(with(throne_mesh(&kit_at(when, LENGTH), None), MACHINE.clone()), host([-0.85, 0.0, -0.45], &pose))
        }
        Pimp::Suit => {
            // The diaper, held up to us.
            let a = 0.4 + 1.0 * point;
            let pose = Pose { yaw: 0.2, arms: [(a, 0.1), (a, 0.1)], prop: Prop::None, nod, ..Pose::default() };
            let pos = [-0.85, 0.0, -0.45];
            let mut m = with(place(&suit_mesh(when, LENGTH, &STOOD, None, false), [1.0; 3], [0.0, -0.3, 0.0], [0.55, 0.0, 0.1]), host(pos, &pose));
            m.extend(worn(&pose, pos, &[], &at(&DIAPER, add(held(a), [0.0, 0.05, -0.05]))));
            m
        }
        Pimp::Soyuz => {
            let pose = Pose { yaw: 0.25, arms: [(0.2, 0.15), (0.2 + 1.3 * point, 0.6 * point)], prop: Prop::None, nod, ..Pose::default() };
            let toilet = place(&commode(&Kit { tv: false, ..kit_at(when, LENGTH) }), [0.42; 3], [0.0, -0.4, 0.0], [0.05, 0.0, -0.75]);
            with(with(soyuz_in_bay(when, LENGTH, 0.0, 0.0, false), toilet), host([-1.0, 0.0, -0.55], &pose))
        }
    };
    let mut fr = sc.frame(solid([12, 10, 20]));
    fr.draw(&with(BAY.clone(), mesh), &cam, 0.55, &c);
    if ep == Pimp::Soyuz {
        fish_tank(&mut fr, &cam, 0.0, 0.0, when);
    }
    let mut rows = reel::done(&fr, sc);
    reel::top(&mut rows, sc, ep.words().coffee.t(), if t < 1.2 { 1 } else { 2 });
    rows
}

/// He drinks it; walks off in the suit, easy; rides off in the Soyuz.
fn drank(sc: &Sc, ep: Pimp, t: f32, when: f32, c: &Ctx) -> Rows {
    let c = Ctx { spray: 0.8, ..*c };
    let (mesh, cam) = match ep {
        Pimp::Throne => {
            let lift = ease((t - 0.3) / 0.6);
            let a = 1.1 + 1.25 * lift;
            let pose = Pose { arms: [(a, 0.0), (a, 0.0)], shades: Some(0.0), lean: -0.1 * lift, nod: -0.15 * lift, ..Pose::default() };
            (owner_on(&kit_at(when, LENGTH), None, &pose, true), sc.cam([0.7, 1.35, -2.1], [0.0, 1.05, 0.0], 45.0))
        }
        Pimp::Suit => {
            // Walking, and going, and not stopping.
            let stride = t * 7.0;
            let pose = Pose { walk: Some(stride), arms: [(0.4 * stride.sin(), 0.15), (-0.4 * stride.sin(), 0.15)], shades: Some(0.0), nod: 0.06 * (stride * 2.0).sin(), sway: 0.05 * stride.sin(), ..STOOD };
            let z = 0.8 - 0.35 * t;
            (place(&suit_mesh(when, LENGTH, &pose, None, false), [1.0; 3], [0.0, 0.0, 0.0], [0.1, 0.0, z]), sc.cam([0.6, 1.3, -2.8], [0.1, 1.0, z], 45.0))
        }
        Pimp::Soyuz => {
            // Off it goes, him on it, its engine lit.
            let x = -0.6 * t * t;
            let rider = astronaut([-1.18 * BAY_SCALE + x, BAY_UP + 0.4 * BAY_SCALE - 0.73, 0.0], &Pose { sit: true, arms: [(0.6, 0.4), (2.8, 0.4)], shades: Some(0.0), lean: 0.2, prop: Prop::None, ..Pose::default() });
            (with(place(&soyuz_model(when, LENGTH, false), [BAY_SCALE; 3], [0.0; 3], [x, BAY_UP, 0.0]), rider), sc.cam([0.6, 1.2, -3.4], [-0.3, 0.8, 0.0], 45.0))
        }
    };
    let mut fr = sc.frame(solid([12, 10, 20]));
    fr.draw(&with(BAY.clone(), mesh), &cam, 0.55, &c);
    if ep == Pimp::Soyuz {
        let x = -0.6 * t * t;
        for i in 0..5 {
            let k = ((t * 5.0 + i as f32 * 0.2) % 1.0) * 0.5;
            fr.blob(&cam, [x + 0.9 * BAY_SCALE + k, BAY_UP + 0.02 * (i as f32 - 2.0), 0.0], 0.09 - k * 0.12 + 0.02, if i % 2 == 0 { PEE } else { [255, 140, 40] });
        }
    }
    let mut rows = reel::done(&fr, sc);
    reel::top(&mut rows, sc, ep.words().drank.t(), if t < 1.2 { 1 } else { 2 });
    rows
}

/// After: its gauge, filling to the real tank's level: on the throne's tank, the suit's chest, the Soyuz's side.
fn after(sc: &Sc, ep: Pimp, t: f32, level: f32, c: &Ctx) -> Rows {
    let filled = level * ease(t / 0.8);
    let c = Ctx { tank: filled, spray: 0.8, ..*c };
    let (mesh, cam) = match ep {
        Pimp::Throne => (throne_mesh(&kit_at(LENGTH, LENGTH), None), sc.cam([0.6, 1.05, -1.65], [0.28, 0.9, 0.2], 45.0)),
        Pimp::Suit => (suit_mesh(LENGTH, LENGTH, &Pose { shades: Some(0.0), ..STOOD }, None, true), sc.cam([0.55, 1.25, -1.35], [0.15, 1.05, 0.0], 45.0)),
        Pimp::Soyuz => (soyuz_in_bay(LENGTH, LENGTH, 0.0, 0.0, true), sc.cam([0.75, 0.85, -1.6], [0.25, 0.62, -0.2], 45.0)),
    };
    let mut fr = sc.frame(solid([12, 10, 20]));
    fr.draw(&with(BAY.clone(), mesh), &cam, 0.6, &c);
    let mut rows = reel::done(&fr, sc);
    let word = t::THRONE_AFTER.t();
    let half = super::fine::width(word, 2 * sc.dot) / 2 + 4 * sc.dot;
    let (_, _, right, foot) = super::bumps::graphics(rows.w, rows.h);
    let (x, y) = (right - half - 2 * sc.dot, foot - 15 * sc.dot);
    reel::stamp(&mut rows, sc, word, GOLD, 2, x, y);
    let n = reel::percent(filled);
    reel::top(&mut rows, sc, &t::THRONE_TANK.with(&[("level", &n)]), 1);
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    fn show() -> Throne {
        episode(Pimp::Throne)
    }

    fn episode(ep: Pimp) -> Throne {
        Throne { ep, water: Water { urine: 0.29, drinking: 0.67, distilling: false } }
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
        // YOU ARE WATCHING moves in the show's pictures, and has a few of its own only over the montage's flashes.
        let (with, without) = (reel::sent(show()), reel::sent(reel::Unwatched(show())));
        assert!(with >= without && with <= without + 15, "{with} against {without}");
        println!("Throne: {with} pictures");
        for ep in [Pimp::Suit, Pimp::Soyuz] {
            reel::try_out(episode(ep), 400);
            let (with, without) = (reel::sent(episode(ep)), reel::sent(reel::Unwatched(episode(ep))));
            // Their montages hold stiller than the throne's, and the crawl goes on over them: a few more of its own.
            assert!(with >= without && with <= without + 30, "{ep:?}: {with} against {without}");
            println!("{ep:?}: {with} pictures");
        }
    }

    #[test]
    fn the_episodes_are_dealt_round_by_the_day() {
        let day = 20_000;
        let turns: Vec<usize> = (0..24).filter(|h| super::super::feature(day, *h) == "throne").map(|h| reel::episode_on("throne", EPISODES.len(), 12, day, h)).collect();
        for round in turns.chunks(EPISODES.len()).filter(|r| r.len() == EPISODES.len()) {
            let mut seen = round.to_vec();
            seen.sort_unstable();
            assert_eq!(seen, (0..EPISODES.len()).collect::<Vec<_>>(), "{turns:?}");
        }
        // Each episode its own words, but BEFORE, AFTER and the shop's.
        let titles: Vec<&str> = EPISODES.iter().map(|ep| ep.words().title.t()).collect();
        assert!(titles[0] != titles[1] && titles[1] != titles[2] && titles[0] != titles[2]);
    }

    #[test]
    fn the_suit_and_the_soyuz_have_their_gauges_and_get_done_up() {
        let pee = |p: &[Rgb]| p.iter().filter(|c| c[0] > 200 && c[1] > 160 && c[2] < 90).count();
        for ep in [Pimp::Suit, Pimp::Soyuz] {
            let px = |level: f32| reel::picture(&Throne { water: Water { urine: level, ..show().water }, ep }, ((LENGTH - 0.1) * 15.0) as usize, 85, 48);
            assert!(pee(&px(0.9)) > pee(&px(0.1)) + 10, "{ep:?}: fuller, more pee in the gauge");
            // Before, grimy; done, it's not.
            let (grimy, done_up) = (subject(ep, 0.0, 0.0, None), subject(ep, 30.0, LENGTH, None));
            let has = |m: &Mesh, t: pms_draw::solid::Tex| m.iter().any(|f| f.mat.tex.is_some_and(|x| std::ptr::fn_addr_eq(x, t)));
            assert!(has(&grimy, busted) && !has(&done_up, busted), "{ep:?}");
        }
        assert!(zero_g_hop(0.8) > 0.5 && zero_g_hop(1.9) < 0.01, "up it stays, till it's pulled down");
    }

    #[test]
    fn the_gauge_shows_the_tank_and_the_kit_builds_up() {
        let px = |level: f32| reel::picture(&Throne { water: Water { urine: level, ..show().water }, ep: Pimp::Throne }, ((LENGTH - 0.1) * 15.0) as usize, 85, 48);
        let pee = |p: &[Rgb]| p.iter().filter(|c| c[0] > 200 && c[1] > 160 && c[2] < 90).count();
        assert!(pee(&px(0.9)) > pee(&px(0.1)) + 20, "fuller, more pee in the gauge");
        let (before, after) = (kit_at(0.0, 5.0), kit_at(30.0, 30.0));
        assert!(before.spinners.is_none() && !before.tv && before.dice.is_none() && !before.gauge);
        assert!(after.spinners.is_some() && after.tv && after.dice.is_some() && after.gauge);
        assert_eq!(hop(0.0).0, 0.0);
        assert!(hop(0.25).0 > 0.3 && hop(0.0).1 < 1.0, "up it goes, and squashes when it lands");
    }
}
