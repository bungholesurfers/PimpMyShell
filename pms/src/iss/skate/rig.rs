//! What the skater and his board look like: the bumps' boxy astronaut (bumps.rs's, box for box, with elbows and pads besides), each
//! part where the skating game's joints have it (pms-skate's `Rig`: how he's posed is all worked out there).
//!
//! The day's dress isn't a pose's: whoever draws him says (`Dress`: a Santa hat on his helmet, an orange board).

use std::sync::LazyLock;

use super::super::bumps::{BOOT, PEE, RED, SUIT, WHITE, chest, visor};
use pms_draw::solid::{Face, Mesh, Rgb, Side, V3, all, color, cube, one, only, textured};
#[cfg(test)]
pub(super) use pms_skate::rig::{Pose, ch};
pub(super) use pms_skate::rig::{Prop, Rig, Xf};
use pms_skate::rig::{ANKLE, AXLE, DECK, FLAT, HALF_WIDE, KICK, KICKED, SHIN, THIGH, UPPER};

const PACK: Rgb = [170, 172, 186];
const PAD: Rgb = [66, 68, 80];
const GRIP: Rgb = [40, 40, 48];
const TRUCK: Rgb = [170, 172, 186];
const NAVY: Rgb = [28, 34, 82];
const PUMPKIN: Rgb = [240, 128, 22];
const PUMPKIN_DARK: Rgb = [176, 84, 14];
const CARVED: Rgb = [34, 24, 16];
const STALK: Rgb = [70, 120, 44];
const CHINA: Rgb = [236, 236, 244];
const TIN: Rgb = [186, 190, 204];
const STRING: Rgb = [214, 214, 222];

static PELVIS: LazyLock<Mesh> = LazyLock::new(|| {
    let mut m = cube([-0.26, -0.03, -0.18], [0.26, 0.05, 0.18], all(color(BOOT)), false);
    m.extend(cube([-0.23, -0.13, -0.15], [0.23, -0.03, 0.15], all(color(SUIT)), false));
    m
});

static CHEST: LazyLock<Mesh> = LazyLock::new(|| {
    let mut m = cube([-0.25, 0.0, -0.17], [0.25, 0.58, 0.17], one(Side::Front, textured(chest), color(SUIT)), false);
    m.extend(cube([-0.22, 0.06, 0.17], [0.22, 0.54, 0.38], all(color(PACK)), false));
    m.extend(cube([-0.17, 0.56, -0.175], [0.17, 0.62, 0.17], all(color(BOOT)), false));
    m
});

static HELMET: LazyLock<Mesh> = LazyLock::new(|| cube([-0.21, 0.0, -0.21], [0.21, 0.44, 0.21], one(Side::Front, textured(visor), color(SUIT)), false));

static UPPER_ARM: LazyLock<Mesh> = LazyLock::new(|| {
    let mut m = cube([-0.07, -UPPER, -0.07], [0.07, 0.0, 0.07], all(color(SUIT)), false);
    m.extend(cube([-0.075, -0.13, -0.075], [0.075, -0.07, 0.075], all(color(RED)), false));
    m
});

static FOREARM: LazyLock<Mesh> = LazyLock::new(|| {
    let mut m = cube([-0.065, -0.19, -0.065], [0.065, 0.0, 0.065], all(color(SUIT)), false);
    // An elbow pad, and the glove.
    m.extend(cube([-0.078, -0.07, -0.01], [0.078, 0.03, 0.085], all(color(PAD)), false));
    m.extend(cube([-0.08, -0.31, -0.08], [0.08, -0.19, 0.08], all(color(BOOT)), false));
    m
});

static THIGH_MESH: LazyLock<Mesh> = LazyLock::new(|| cube([-0.09, -THIGH, -0.09], [0.09, 0.0, 0.09], all(color(SUIT)), false));

static SHIN_MESH: LazyLock<Mesh> = LazyLock::new(|| {
    let mut m = cube([-0.085, -SHIN, -0.085], [0.085, 0.0, 0.085], all(color(SUIT)), false);
    // A knee pad.
    m.extend(cube([-0.098, -0.09, -0.11], [0.098, 0.04, -0.01], all(color(PAD)), false));
    m
});

static BOOT_MESH: LazyLock<Mesh> = LazyLock::new(|| cube([-0.1, -ANKLE, -0.17], [0.1, 0.0, 0.1], all(color(BOOT)), false));

/// A board, its wheels' foot at its origin: grip on top, `under` underneath with what's `stuck` on it (thin, each from where to
/// where along and across, and its color), its edges `edge`, and its nose's underside and its tail's each a color of its own, so
/// that which way up and which way round it is shows from anywhere.
fn board(under: Rgb, edge: Rgb, ends: [Rgb; 2], stuck: &[([f32; 4], Rgb)]) -> Mesh {
    let deck = |under: Rgb| move |s: Side| Some(color(match s {
        Side::Top => GRIP,
        Side::Bottom => under,
        _ => edge,
    }));
    let mut m = cube([-FLAT, 0.085, -HALF_WIDE], [FLAT, DECK, HALF_WIDE], deck(under), false);
    for ([x0, x1, z0, z1], c) in stuck {
        m.extend(cube([*x0, 0.079, *z0], [*x1, 0.085, *z1], all(color(*c)), false));
    }
    for (end, under) in [(1.0f32, ends[0]), (-1.0, ends[1])] {
        let kick = if end > 0.0 { cube([0.0, 0.0, -HALF_WIDE], [KICK, 0.03, HALF_WIDE], deck(under), false) } else { cube([-KICK, 0.0, -HALF_WIDE], [0.0, 0.03, HALF_WIDE], deck(under), false) };
        put(&kick, &Xf::at([end * FLAT, 0.085, 0.0]).then(Xf::rz(end * KICKED)), &mut m);
        m.extend(cube([end * AXLE - 0.035, 0.04, -0.1], [end * AXLE + 0.035, 0.085, 0.1], all(color(TRUCK)), false));
    }
    m
}

/// A wheel, its middle at its origin, its axle along z: white where it rolls and grey on its other sides, so that it shows when it
/// spins.
static WHEEL: LazyLock<Mesh> = LazyLock::new(|| cube([-0.045, -0.045, -0.035], [0.045, 0.045, 0.035], |s: Side| Some(color(if matches!(s, Side::Left | Side::Right) { WHEEL_SIDE } else { WHITE })), false));
const WHEEL_SIDE: Rgb = [150, 152, 166];

/// His board: pee-yellow underneath with a red band, its nose's underside red and its tail's navy.
static BOARD: LazyLock<Mesh> = LazyLock::new(|| board(PEE, RED, [RED, NAVY], &[([-0.11, 0.11, -HALF_WIDE, HALF_WIDE], RED)]));

/// And Halloween's: a pumpkin's orange, with its face cut in it (two eyes toward the nose, a nose, and a mouth turned up at its
/// ends), and a stalk's green under its nose.
static PUMPKIN_BOARD: LazyLock<Mesh> = LazyLock::new(|| {
    let cut = |x0: f32, x1: f32, z0: f32, z1: f32| ([x0, x1, z0, z1], CARVED);
    board(PUMPKIN, PUMPKIN_DARK, [STALK, PUMPKIN_DARK], &[cut(0.1, 0.2, -0.1, -0.03), cut(0.1, 0.2, 0.03, 0.1), cut(-0.04, 0.03, -0.025, 0.025), cut(-0.2, -0.11, -0.1, 0.1), cut(-0.11, -0.07, -0.1, -0.06), cut(-0.11, -0.07, 0.06, 0.1)])
});

/// A mug, held: where his hand is at its origin, his front toward -z. White, a red band round it, with what the urine processor
/// made in it.
static MUG: LazyLock<Mesh> = LazyLock::new(|| {
    let mut m = cube([-0.085, -0.08, -0.2], [0.085, 0.12, -0.03], all(color(CHINA)), false);
    m.extend(cube([-0.065, 0.117, -0.18], [0.065, 0.123, -0.05], only(Side::Top, color(PEE)), false));
    m.extend(cube([0.085, -0.04, -0.14], [0.13, 0.07, -0.09], all(color(CHINA)), false));
    m.extend(cube([-0.088, -0.03, -0.203], [0.088, 0.03, -0.027], all(color(RED)), false));
    m
});

/// A tin can, held to his helmet, and its string: from its far end straight up, further than any picture goes.
static CAN: LazyLock<Mesh> = LazyLock::new(|| {
    let mut m = cube([-0.13, -0.08, -0.08], [0.07, 0.08, 0.08], all(color(TIN)), false);
    m.extend(cube([-0.08, -0.084, -0.084], [0.02, 0.084, 0.084], all(color(RED)), false));
    m.extend(cube([-0.146, -0.014, -0.014], [-0.118, 9.0, 0.014], all(color(STRING).unlit()), false));
    m
});

/// December's hat, on his helmet (the helmet's foot at its origin): a white brim round its top, red above it, bent over to one
/// side, and a white bobble on its end.
static SANTA_HAT: LazyLock<Mesh> = LazyLock::new(|| {
    let mut m = cube([-0.235, 0.36, -0.235], [0.235, 0.46, 0.235], all(color(WHITE)), false);
    m.extend(cube([-0.19, 0.46, -0.19], [0.19, 0.58, 0.19], all(color(RED)), false));
    m.extend(cube([-0.11, 0.58, -0.13], [0.17, 0.68, 0.13], all(color(RED)), false));
    m.extend(cube([0.05, 0.62, -0.08], [0.27, 0.74, 0.08], all(color(RED)), false));
    m.extend(cube([0.24, 0.5, -0.07], [0.38, 0.64, 0.07], all(color(WHITE)), false));
    m
});

/// `mesh`, in `xf`'s space, onto `out`.
pub(super) fn put(mesh: &[Face], xf: &Xf, out: &mut Mesh) {
    out.extend(mesh.iter().map(|f| Face { pts: f.pts.map(|p| xf.pt(p)), n: xf.dir(f.n), ..*f }));
}
/// A part of him as what casts its shadow (shade.rs): a capsule round its box, along its longest side and as thick as the wider of
/// the other two, in its own space (ends, radius).
type Capsule = (V3, V3, f32);

fn capsule(m: &[Face]) -> Capsule {
    let (lo, hi) = m.iter().flat_map(|f| f.pts).fold(([f32::MAX; 3], [f32::MIN; 3]), |(lo, hi), p| (std::array::from_fn(|k| lo[k].min(p[k])), std::array::from_fn(|k| hi[k].max(p[k]))));
    let (mid, half): (V3, V3) = (std::array::from_fn(|k| (lo[k] + hi[k]) / 2.0), std::array::from_fn(|k| (hi[k] - lo[k]) / 2.0));
    let long = (0..3).max_by(|a, b| half[*a].total_cmp(&half[*b])).unwrap_or(1);
    let r = (0..3).filter(|k| *k != long).map(|k| half[k]).fold(0.0f32, f32::max);
    let along = (half[long] - r).max(0.0);
    let (mut a, mut b) = (mid, mid);
    (a[long], b[long]) = (mid[long] - along, mid[long] + along);
    (a, b, r)
}

/// His parts' capsules: pelvis, chest, helmet, upper arm, forearm, thigh, shin, boot, board.
static CAPSULES: LazyLock<[Capsule; 9]> = LazyLock::new(|| [&PELVIS, &CHEST, &HELMET, &UPPER_ARM, &FOREARM, &THIGH_MESH, &SHIN_MESH, &BOOT_MESH, &BOARD].map(|m| capsule(m)));

/// What of `rig` casts a shadow, onto `out`: each part a capsule where the rig has it (ends, radius), and the board's if `board`.
pub(super) fn limbs(rig: &Rig, board: bool, out: &mut Vec<Capsule>) {
    let c = &*CAPSULES;
    let mut put = |k: usize, xf: &Xf| out.push((xf.pt(c[k].0), xf.pt(c[k].1), c[k].2));
    put(0, &rig.pelvis);
    put(1, &rig.chest);
    put(2, &rig.head);
    for (upper, fore, _) in &rig.arms {
        put(3, upper);
        put(4, fore);
    }
    for (thigh, shin, boot, _) in &rig.legs {
        put(5, thigh);
        put(6, shin);
        put(7, boot);
    }
    if board {
        put(8, &rig.board);
    }
}

/// How he's dressed for the day: a Santa hat on his helmet (December), an orange board (Halloween).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(super) struct Dress {
    pub santa_hat: bool,
    pub pumpkin_board: bool,
}

/// His faces as `rig` has him, and what's in his hand, dressed for the day, onto `out`.
pub(super) fn body(rig: &Rig, dress: Dress, out: &mut Mesh) {
    put(&PELVIS, &rig.pelvis, out);
    put(&CHEST, &rig.chest, out);
    put(&HELMET, &rig.head, out);
    if dress.santa_hat {
        put(&SANTA_HAT, &rig.head, out);
    }
    if let Some((which, at)) = &rig.prop {
        put(if *which == Prop::Mug { &MUG } else { &CAN }, at, out);
    }
    for (upper, fore, _) in &rig.arms {
        put(&UPPER_ARM, upper, out);
        put(&FOREARM, fore, out);
    }
    for (thigh, shin, boot, _) in &rig.legs {
        put(&THIGH_MESH, thigh, out);
        put(&SHIN_MESH, shin, out);
        put(&BOOT_MESH, boot, out);
    }
}

/// His board's, as the day has it.
pub(super) fn deck(rig: &Rig, dress: Dress, out: &mut Mesh) {
    put(if dress.pumpkin_board { &PUMPKIN_BOARD } else { &BOARD }, &rig.board, out);
    for end in [-1.0f32, 1.0] {
        for side in [-1.0f32, 1.0] {
            put(&WHEEL, &rig.board.then(Xf::at([end * AXLE, 0.045, side * 0.125])).then(Xf::rz(rig.wheels)), out);
        }
    }
}

/// Someone else in his suit, of another colour: what's the suit's white is `suit`, and their board's underside `under`, if they've
/// one with them; none of the day's dress. Their pads and their boots are his.
pub(super) fn other(rig: &Rig, suit: Rgb, under: Option<Rgb>, out: &mut Mesh) {
    let from = out.len();
    body(rig, Dress::default(), out);
    if under.is_some() {
        deck(rig, Dress::default(), out);
    }
    for f in &mut out[from..] {
        if f.mat.tex.is_none() && f.mat.color == SUIT {
            f.mat.color = suit;
        } else if let Some(under) = under.filter(|_| f.mat.tex.is_none() && f.mat.color == PEE) {
            f.mat.color = under;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::bumps::{Paint, Sc, halved};
    use pms_draw::solid::Ctx;
    use pms_skate::moves;
    use super::*;

    /// What a pose and a day's dress have drawn: how many faces he is, how many his board is, and what's in his hand.
    fn drawn(p: &Pose, dress: Dress) -> (usize, usize, Option<Prop>) {
        let rig = Rig::of(p);
        let (mut him, mut deck) = (Vec::new(), Vec::new());
        body(&rig, dress, &mut him);
        super::deck(&rig, dress, &mut deck);
        (him.len(), deck.len(), rig.prop.map(|p| p.0))
    }

    #[test]
    fn he_can_be_dressed_for_the_day_and_handed_a_mug_or_a_can() {
        let (stood, plain) = (moves::stand(), Dress::default());
        let bare = drawn(&stood, plain);
        assert_eq!(bare.2, None, "nothing in his hand unless a pose says so");
        // The hat's on him and the pumpkin's his board: each changes only its own.
        let hat = drawn(&stood, Dress { santa_hat: true, ..plain });
        assert!(hat.0 > bare.0 && hat.1 == bare.1);
        let pumpkin = drawn(&stood, Dress { pumpkin_board: true, ..plain });
        assert!(pumpkin.0 == bare.0 && pumpkin.1 > bare.1, "its face is cut in it");
        // The mug and the can are in his right hand, upright whatever his arm's doing; between the two, nothing.
        for (prop, which) in [(1.0f32, Prop::Mug), (-1.0, Prop::Can)] {
            let p = stood.with(&[(ch::PROP, prop)]).arm(0, 1.3, 0.4, 2.0);
            assert_eq!(drawn(&p, plain).2, Some(which));
            assert!(drawn(&p, plain).0 > bare.0);
            let (at, hand) = (Rig::of(&p).prop.map(|p| p.1).unwrap(), Rig::of(&p).arms[0].2);
            assert!((at.y[1] - 1.0).abs() < 1e-5 && at.t == hand, "upright, in his hand");
        }
        assert_eq!(drawn(&stood.with(&[(ch::PROP, 0.4)]), plain).2, None);
        assert_eq!(drawn(&stood.with(&[(ch::PROP, -0.4)]), plain).2, None);
        // The can's string goes up off the top of any picture.
        let can = Rig::of(&stood.with(&[(ch::PROP, -1.0)]));
        let mut him = Vec::new();
        body(&can, plain, &mut him);
        assert!(him.iter().flat_map(|f| f.pts).any(|p| p[1] > 8.0));
    }

    /// For looking at: him in December's hat, with Halloween's board, with the mug at his visor and with the can at his helmet,
    /// side by side, into the folder `PMS_SKATE_OUT` names as `dress.png`.
    #[test]
    #[ignore = "writes a picture somewhere to look at"]
    fn dress_sheet() {
        let Some(out) = std::env::var_os("PMS_SKATE_OUT").map(std::path::PathBuf::from) else { return };
        let pose = |name: &str, t: f32| moves::named(name).map_or(moves::stand(), |c| c.pose(t));
        let views = [(moves::stand(), Dress { santa_hat: true, pumpkin_board: false }), (moves::stand(), Dress { santa_hat: true, pumpkin_board: true }), (pose("brew", 3.0), Dress::default()), (pose("brew", 4.1), Dress::default()), (pose("tin-can", 1.0), Dress::default())];
        let (w, h) = (200usize, 200usize);
        let mut all = vec![0u8; views.len() * w * h * 3];
        for (i, (p, dress)) in views.iter().enumerate() {
            let sc = Sc::new(w, h);
            let cam = sc.cam([0.5, 1.15, -4.6], [0.15, 0.95, 0.0], 30.0);
            let mut fr = sc.frame(Paint::Flat([24, 26, 46]));
            let rig = Rig::of(p);
            let mut mesh = Vec::new();
            body(&rig, *dress, &mut mesh);
            deck(&rig, *dress, &mut mesh);
            fr.draw(&mesh, &cam, 0.55, &Ctx::default());
            let rows = halved(&fr, &sc);
            for y in 0..h {
                for x in 0..w {
                    let at = (y * views.len() * w + i * w + x) * 3;
                    all[at..at + 3].copy_from_slice(&rows.px[y * w + x]);
                }
            }
        }
        let file = std::fs::File::create(out.join("dress.png")).unwrap();
        let mut e = png::Encoder::new(file, (views.len() * w) as u32, h as u32);
        e.set_color(png::ColorType::Rgb);
        e.write_header().unwrap().write_image_data(&all).unwrap();
    }
}
