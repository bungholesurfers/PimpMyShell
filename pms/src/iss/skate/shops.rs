//! The strip: businesses along the road's far side, facing the park across it, open at all hours (a night on the Moon is two
//! weeks long, and somebody's always up). Each built as one you could walk into: its front open between piers (glazed, its
//! mullions across it), a sign on its fascia, an awning over some; inside, lit, a room with what that business has in it and the
//! people in it, standing and sitting, in their own clothes (it's only outside that you need a suit); a roof with its plant on it.
//! A motel at the west end behind its lot, a petrol station by the side road (the Moon's the last place left to fill up), a bus
//! stop, and lightbox ads along the sidewalks, the broader world's: work boots to fashion.
//!
//! What's lit inside, and the neon, glows day and night (gi.rs's `glows`): it lights the sidewalk in front. The ads light themselves day and night, as a billboard's lit from inside. Signs and ads are art, not text:
//! never translated. Every name and brand is our own.

use std::f32::consts::{FRAC_PI_2, PI};

use pms_draw::solid::{Mat, Mesh, Rgb, Side, V3, all, color, cube, one};
use super::brands::{Set, Wall, disc, rounded};
use super::park::{CONCRETE, CONCRETE_DARK, ROAD_FAR, ROAD_NEAR, STEEL, WALK, face};
use super::rig::{Xf, put};

/// Light inside: warm, cool (a laundromat's, a mart's, a petrol station's), a bar's low red; and the neon's colors.
pub(super) const WARM: Rgb = [255, 214, 158];
pub(super) const COOL: Rgb = [222, 238, 255];
pub(super) const LOW: Rgb = [214, 118, 96];
pub(super) const PINK: Rgb = [255, 93, 197];
pub(super) const TEAL: Rgb = [81, 240, 221];
pub(super) const RED: Rgb = [255, 65, 57];
pub(super) const YELLOW: Rgb = [255, 223, 71];
pub(super) const BLUE: Rgb = [91, 151, 255];
pub(super) const GREEN: Rgb = [121, 255, 122];
/// A tube under a ceiling, by far the brightest of them (the decks' and the car wash's, lots.rs).
pub(super) const TUBE: Rgb = [214, 234, 255];
/// WcDong's red and gold (lots.rs).
pub(super) const SIGN_RED: Rgb = [218, 41, 28];
pub(super) const GOLD: Rgb = [255, 199, 44];
/// All of them, for the light's bake (gi.rs's `glows`): each a color nothing else in the park has.
pub(super) const GLOWING: [Rgb; 12] = [WARM, COOL, LOW, PINK, TEAL, RED, YELLOW, BLUE, GREEN, TUBE, SIGN_RED, GOLD];

/// Where the fronts stand: past the far sidewalk, a step back, a forecourt between at the sidewalk's height.
const FRONT: f32 = ROAD_FAR + WALK + 1.5;
/// How deep a shop's room is behind its front, and how wide its piers.
const ROOM: f32 = 3.6;
const PIER: f32 = 0.45;
/// The sidewalk's height.
const KERB: f32 = 0.14;

const ROOF: Rgb = [96, 98, 108];
const MULLION: Rgb = [40, 42, 50];
const PLANT: Rgb = [150, 154, 164];
const SKINS: [Rgb; 5] = [[234, 196, 164], [198, 150, 112], [150, 104, 72], [104, 70, 50], [244, 214, 190]];
const CLOTHES: [Rgb; 8] = [[52, 64, 120], [180, 48, 52], [40, 40, 44], [220, 220, 210], [70, 130, 90], [214, 160, 40], [120, 70, 150], [60, 140, 190]];
const TROUSERS: [Rgb; 4] = [[44, 50, 76], [36, 36, 40], [96, 82, 64], [70, 74, 86]];

/// What a business is, for what's in its room.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Laundry,
    Pawn,
    Diner,
    Noodle,
    Arcade,
    Tattoo,
    Mart,
    Bar,
}

/// A shop: from `x0` to `x1` along the road, so high and so deep; its walls' and its trim's colors, what lights its room, its name
/// in its sign's color on its fascia, what it is; an awning's two stripes, if it has one.
struct Shop {
    x0: f32,
    x1: f32,
    high: f32,
    deep: f32,
    walls: Rgb,
    trim: Rgb,
    inside: Rgb,
    name: &'static str,
    neon: Rgb,
    kind: Kind,
    awning: Option<(Rgb, Rgb)>,
}

const SHOPS: [Shop; 8] = [
    Shop { x0: -70.0, x1: -58.0, high: 4.2, deep: 9.0, walls: [196, 206, 214], trim: [60, 140, 200], inside: COOL, name: "SPIN CYCLE", neon: BLUE, kind: Kind::Laundry, awning: None },
    Shop { x0: -56.0, x1: -46.5, high: 4.0, deep: 8.0, walls: [150, 128, 104], trim: [60, 52, 44], inside: WARM, name: "CRATER PAWN", neon: YELLOW, kind: Kind::Pawn, awning: Some(([214, 170, 40], [40, 40, 44])) },
    Shop { x0: -44.5, x1: -29.0, high: 4.4, deep: 11.0, walls: [216, 220, 226], trim: [70, 200, 196], inside: WARM, name: "LOW-G DINER", neon: TEAL, kind: Kind::Diner, awning: None },
    Shop { x0: -27.0, x1: -17.0, high: 4.0, deep: 8.0, walls: [120, 36, 40], trim: [230, 190, 80], inside: WARM, name: "MOON NOODLE", neon: RED, kind: Kind::Noodle, awning: Some(([200, 40, 44], [240, 232, 214])) },
    Shop { x0: -15.0, x1: -2.5, high: 4.8, deep: 10.0, walls: [44, 36, 70], trim: [255, 93, 197], inside: [52, 40, 96], name: "GAME OVER", neon: PINK, kind: Kind::Arcade, awning: None },
    Shop { x0: -0.5, x1: 9.5, high: 4.0, deep: 8.0, walls: [36, 36, 40], trim: [150, 30, 40], inside: LOW, name: "INK + ORBIT", neon: GREEN, kind: Kind::Tattoo, awning: None },
    Shop { x0: 11.5, x1: 25.5, high: 4.4, deep: 11.0, walls: [226, 226, 220], trim: [50, 150, 80], inside: COOL, name: "LUNAR MART 24/7", neon: GREEN, kind: Kind::Mart, awning: Some(([50, 150, 80], [240, 240, 236])) },
    Shop { x0: 69.0, x1: 82.0, high: 4.2, deep: 9.0, walls: [70, 50, 44], trim: [214, 160, 60], inside: LOW, name: "DARK SIDE", neon: PINK, kind: Kind::Bar, awning: None },
];

/// The strip, onto the park's faces (dress.rs's `dress`).
pub(super) fn strip(out: &mut Mesh) {
    for (i, s) in SHOPS.iter().enumerate() {
        shop(s, i, out);
    }
    motel(out);
    petrol(out);
    bus_stop([18.5, KERB, ROAD_FAR + 3.3], out);
    // Lightbox ads along the sidewalks: by the shops, and by the park (end on to the park's cameras there, at the edges).
    for (x, z, which) in [(-74.5f32, ROAD_FAR + 4.1, 0usize), (34.0 - 9.0, ROAD_FAR + 4.1, 2), (66.5, ROAD_FAR + 4.1, 4), (-42.0, ROAD_NEAR - 4.4, 1), (47.0, ROAD_NEAR - 4.4, 3), (-88.0, ROAD_NEAR - 4.4, 5)] {
        lightbox([x, 0.0, z], which, out);
    }
}

pub(super) fn mat(c: Rgb) -> Mat {
    color(c)
}

pub(super) fn glow(c: Rgb) -> Mat {
    color(c).unlit()
}

/// Someone at `at` (on the floor they're on), facing `yaw` from facing the park (-z), `seed` their looks: standing, or sitting on a
/// seat at `at`'s height plus 0.45; in their own clothes, inside.
pub(super) fn person(at: V3, yaw: f32, seed: usize, sitting: bool, out: &mut Mesh) {
    let (skin, top, legs) = (SKINS[seed % SKINS.len()], CLOTHES[(seed * 3 + 1) % CLOTHES.len()], TROUSERS[(seed * 7 + 2) % TROUSERS.len()]);
    let mut m = Vec::new();
    let hip = if sitting { 0.47 } else { 0.86 };
    if sitting {
        m.extend(cube([-0.19, 0.42, -0.46], [0.19, 0.56, 0.06], all(mat(legs)), false));
        m.extend(cube([-0.18, 0.0, -0.5], [0.18, 0.44, -0.36], all(mat(legs)), false));
    } else {
        for x in [-0.1f32, 0.1] {
            m.extend(cube([x - 0.08, 0.0, -0.07], [x + 0.08, hip, 0.07], all(mat(legs)), false));
        }
    }
    m.extend(cube([-0.21, hip, -0.12], [0.21, hip + 0.6, 0.12], all(mat(top)), false));
    for x in [-0.27f32, 0.27] {
        m.extend(cube([x - 0.06, hip + 0.1, -0.08], [x + 0.06, hip + 0.58, 0.08], all(mat(top)), false));
    }
    m.extend(cube([-0.1, hip + 0.62, -0.11], [0.1, hip + 0.86, 0.11], all(mat(skin)), false));
    m.extend(cube([-0.11, hip + 0.8, -0.12], [0.11, hip + 0.9, 0.12], all(mat(if seed.is_multiple_of(3) { [40, 30, 24] } else { [90, 60, 36] })), false));
    put(&m, &Xf::at(at).then(Xf::ry(yaw)), out);
}

/// A box from `lo` to `hi`, in `c`.
pub(super) fn boxed(lo: V3, hi: V3, c: Rgb, out: &mut Mesh) {
    out.extend(cube(lo, hi, all(mat(c)), false));
}

/// A shop (`SHOPS`'s `i`th): its forecourt; behind its front, the block of it, the room's back wall lit as its room is; its piers,
/// its fascia with its sign, the room's floor and the light in its ceiling; its mullions; its awning; its roof's parapet and plant;
/// and in its room what its business has, and its people.
fn shop(s: &Shop, i: usize, out: &mut Mesh) {
    let (x0, x1, h, d) = (s.x0, s.x1, s.high, s.deep);
    let (z0, z1) = (FRONT, FRONT + d);
    let open = 2.9f32.min(h - 1.0);
    out.extend(cube([x0 - 1.0, 0.0, FRONT - 1.5], [x1 + 1.0, KERB, FRONT], one(Side::Top, mat(CONCRETE), mat(CONCRETE_DARK)), false));
    // The block behind the room, its front the room's back wall: lit as the room's lit (an arcade's is dark, its screens lit).
    let back = if GLOWING.contains(&s.inside) { glow(s.inside) } else { mat(s.inside) };
    let top = h - 0.02;
    out.extend(cube([x0, 0.0, z0 + ROOM], [x1, top, z1], one(Side::Front, back, mat(s.walls)), false));
    out.extend(cube([x0, top, z0], [x1, h, z1], one(Side::Top, mat(ROOF), mat(s.walls)), false));
    for (a, b) in [(x0, x0 + PIER), (x1 - PIER, x1)] {
        out.extend(cube([a, 0.0, z0], [b, top, z0 + ROOM], all(mat(s.walls)), false));
    }
    out.extend(cube([x0 + PIER, open, z0], [x1 - PIER, top, z0 + ROOM], one(Side::Front, mat(s.trim), mat(s.walls)), false));
    out.extend(cube([x0 + PIER, 0.0, z0], [x1 - PIER, KERB + 0.02, z0 + ROOM], one(Side::Top, mat([120, 112, 104]), mat(s.walls)), false));
    // The light in its ceiling: a strip along it, glowing down.
    if GLOWING.contains(&s.inside) {
        let y = open - 0.02;
        out.push(face([[x0 + PIER + 0.4, y, z0 + 1.0], [x0 + PIER + 0.4, y, z0 + 2.2], [x1 - PIER - 0.4, y, z0 + 2.2], [x1 - PIER - 0.4, y, z0 + 1.0]], [0.0, -1.0, 0.0], glow(s.inside)));
    }
    // Its mullions, and a rail across at the transom; a pawn shop's bars.
    let bays = (((x1 - x0 - 2.0 * PIER) / 1.6).round() as usize).max(2);
    for k in 1..bays {
        let x = x0 + PIER + (x1 - x0 - 2.0 * PIER) * k as f32 / bays as f32;
        boxed([x - 0.04, KERB, z0 - 0.02], [x + 0.04, open, z0 + 0.06], MULLION, out);
    }
    boxed([x0 + PIER, open - 0.55, z0 - 0.02], [x1 - PIER, open - 0.5, z0 + 0.06], MULLION, out);
    boxed([x0 + PIER, KERB, z0 - 0.02], [x1 - PIER, KERB + 0.35, z0 + 0.06], MULLION, out);
    if s.kind == Kind::Pawn {
        for k in 0..((x1 - x0) / 0.3) as usize {
            let x = x0 + PIER + 0.15 + k as f32 * 0.3;
            if x < x1 - PIER {
                boxed([x - 0.015, KERB + 0.35, z0 - 0.06], [x + 0.015, open - 0.55, z0 - 0.03], [70, 70, 74], out);
            }
        }
    }
    // Its sign on the fascia: a board, its name in neon.
    let wall = Wall::facing_park([0.0, 0.0, z0]);
    let mid = (x0 + x1) / 2.0;
    let room = h - open;
    let set = Set { cap: ((room - 0.2) * 0.6).min(1.0), weight: 0.15, gap: 0.12, lean: 0.0 };
    let (_, wide) = set.lines(s.name);
    let set = if wide > x1 - x0 - 1.2 { Set { cap: set.cap * (x1 - x0 - 1.2) / wide, ..set } } else { set };
    let (_, wide) = set.lines(s.name);
    wall.fill(&rounded(mid - wide / 2.0 - 0.3, open + 0.08, mid + wide / 2.0 + 0.3, h - 0.08, 0.15), 0.03, mat([24, 24, 30]), out);
    set.words(&wall, s.name, [mid, open + room / 2.0 - set.cap / 2.0], 0.07, glow(s.neon), out);
    // An awning over the front, striped, both sides of it.
    if let Some((a, b)) = s.awning {
        let stripes = (((x1 - x0) / 0.7).round() as usize).max(2);
        let (y0, y1, out_z) = (open + 0.1, open - 0.55, z0 - 1.3);
        for k in 0..stripes {
            let (u0, u1) = (x0 + (x1 - x0) * k as f32 / stripes as f32, x0 + (x1 - x0) * (k + 1) as f32 / stripes as f32);
            let c = if k % 2 == 0 { a } else { b };
            let pts = [[u0, y0, z0], [u1, y0, z0], [u1, y1, out_z], [u0, y1, out_z]];
            out.push(face(pts, [0.0, 1.3, -0.65], mat(c)));
            out.push(face([pts[1], pts[0], pts[3], pts[2]], [0.0, -1.3, 0.65], mat(c)));
            out.push(face([[u0, y1, out_z], [u1, y1, out_z], [u1, y1 - 0.25, out_z], [u0, y1 - 0.25, out_z]], [0.0, 0.0, -1.0], mat(c)));
        }
    }
    // Its parapet and the plant on its roof.
    out.extend(cube([x0, h, z0], [x1, h + 0.35, z0 + 0.2], all(mat(s.trim)), false));
    boxed([mid - 1.2 + (i as f32 * 0.7) % 1.5, h, z0 + 4.0], [mid + 0.4 + (i as f32 * 0.7) % 1.5, h + 1.0, z0 + 5.6], PLANT, out);
    boxed([x1 - 2.0, h, z1 - 2.0], [x1 - 1.2, h + 1.6, z1 - 1.2], PLANT, out);
    room_of(s, i, out);
}

/// What's in a shop's room, and who.
fn room_of(s: &Shop, i: usize, out: &mut Mesh) {
    let (x0, x1, f) = (s.x0 + PIER, s.x1 - PIER, KERB + 0.02);
    let (z0, z1) = (FRONT, FRONT + ROOM);
    let w = x1 - x0;
    let seed = i * 11;
    match s.kind {
        Kind::Laundry => {
            // Washers along the back, their round doors; a bench by the window with someone waiting, someone folding.
            let n = (w / 0.8) as usize;
            for k in 0..n {
                let x = x0 + 0.4 + k as f32 * 0.8;
                boxed([x - 0.35, f, z1 - 0.75], [x + 0.35, f + 0.95, z1 - 0.05], [236, 238, 240], out);
                boxed([x - 0.2, f + 0.3, z1 - 0.78], [x + 0.2, f + 0.7, z1 - 0.75], [60, 80, 110], out);
                boxed([x - 0.35, f + 0.95, z1 - 0.75], [x + 0.35, f + 1.85, z1 - 0.05], [226, 228, 232], out);
                boxed([x - 0.2, f + 1.2, z1 - 0.78], [x + 0.2, f + 1.6, z1 - 0.75], [60, 80, 110], out);
            }
            boxed([x0 + 0.5, f, z0 + 0.5], [x0 + 3.5, f + 0.45, z0 + 0.95], [90, 120, 160], out);
            person([x0 + 1.4, f, z0 + 0.75], PI, seed, true, out);
            boxed([x1 - 3.0, f, z0 + 1.6], [x1 - 0.8, f + 0.9, z0 + 2.4], [200, 200, 204], out);
            person([x1 - 1.9, f, z0 + 2.7], PI, seed + 1, false, out);
        }
        Kind::Pawn => {
            // Shelves full down each side, guitars on the back wall, a glass counter and who's behind it.
            for (a, b) in [(x0, x0 + 0.6), (x1 - 0.6, x1)] {
                for (k, y) in [0.3f32, 0.9, 1.5, 2.1].into_iter().enumerate() {
                    boxed([a, f + y, z0 + 0.4], [b, f + y + 0.06, z1 - 0.2], [70, 56, 44], out);
                    for j in 0..5 {
                        let c = CLOTHES[(k + j + i) % CLOTHES.len()];
                        let z = z0 + 0.6 + j as f32 * 0.55;
                        boxed([a + 0.1, f + y + 0.06, z], [b - 0.1, f + y + 0.36, z + 0.3], c, out);
                    }
                }
            }
            for k in 0..3 {
                let x = x0 + 1.6 + k as f32 * 1.2;
                boxed([x - 0.18, f + 1.0, z1 - 0.1], [x + 0.18, f + 1.5, z1 - 0.05], [[176, 90, 40], [30, 30, 34], [200, 40, 40]][k], out);
                boxed([x - 0.04, f + 1.5, z1 - 0.1], [x + 0.04, f + 2.3, z1 - 0.05], [60, 40, 30], out);
            }
            boxed([x0 + 1.2, f, z0 + 2.0], [x1 - 1.2, f + 1.0, z0 + 2.5], [200, 220, 226], out);
            person([(x0 + x1) / 2.0, f, z0 + 2.9], 0.0, seed, false, out);
        }
        Kind::Diner => {
            // Booths along the window, a table each, people in them; the counter along the back, its stools, the cook behind.
            let n = (w / 2.2) as usize;
            for k in 0..n {
                let x = x0 + 1.1 + k as f32 * 2.2;
                boxed([x - 0.8, f, z0 + 0.25], [x + 0.8, f + 0.45, z0 + 0.75], [70, 200, 196], out);
                boxed([x - 0.8, f + 0.45, z0 + 0.25], [x + 0.8, f + 1.15, z0 + 0.4], [70, 200, 196], out);
                boxed([x - 0.6, f + 0.72, z0 + 0.8], [x + 0.6, f + 0.78, z0 + 1.4], [236, 236, 230], out);
                boxed([x - 0.8, f, z0 + 1.45], [x + 0.8, f + 0.45, z0 + 1.95], [70, 200, 196], out);
                boxed([x - 0.8, f + 0.45, z0 + 1.8], [x + 0.8, f + 1.15, z0 + 1.95], [70, 200, 196], out);
                if (k + i) % 3 != 1 {
                    person([x - 0.3, f, z0 + 0.5], PI, seed + k, true, out);
                    person([x + 0.3, f, z0 + 1.7], 0.0, seed + k + 5, true, out);
                }
            }
            boxed([x0 + 0.5, f, z1 - 0.9], [x1 - 0.5, f + 1.05, z1 - 0.4], [200, 204, 210], out);
            for k in 0..(w / 0.9) as usize {
                let x = x0 + 0.9 + k as f32 * 0.9;
                if x < x1 - 0.6 {
                    boxed([x - 0.04, f, z1 - 1.3], [x + 0.04, f + 0.7, z1 - 1.22], STEEL, out);
                    boxed([x - 0.2, f + 0.7, z1 - 1.45], [x + 0.2, f + 0.78, z1 - 1.05], [214, 46, 58], out);
                }
            }
            person([x0 + w * 0.3, f, z1 - 1.25], 0.0, seed + 9, true, out);
            person([x0 + w * 0.7, f, z1 - 0.2], PI, seed + 12, false, out);
        }
        Kind::Noodle => {
            // A counter across with stools, people at it, their backs to the street; the cook behind; lanterns outside.
            boxed([x0 + 0.4, f, z0 + 1.9], [x1 - 0.4, f + 1.05, z0 + 2.4], [150, 96, 56], out);
            for k in 0..(w / 0.9) as usize {
                let x = x0 + 0.8 + k as f32 * 0.9;
                if x < x1 - 0.5 {
                    boxed([x - 0.03, f, z0 + 1.45], [x + 0.03, f + 0.7, z0 + 1.51], [40, 40, 44], out);
                    boxed([x - 0.18, f + 0.7, z0 + 1.3], [x + 0.18, f + 0.76, z0 + 1.66], [200, 40, 44], out);
                    if (k + 1) % 2 == 0 {
                        person([x, f + 0.3, z0 + 1.5], PI, seed + k, true, out);
                    }
                }
            }
            person([(x0 + x1) / 2.0, f, z0 + 2.95], 0.0, seed + 3, false, out);
            for k in 0..4 {
                let x = s.x0 + 1.5 + k as f32 * (s.x1 - s.x0 - 3.0) / 3.0;
                boxed([x - 0.01, 2.3, FRONT - 0.95], [x + 0.01, 2.6, FRONT - 0.93], [30, 30, 30], out);
                out.extend(cube([x - 0.18, 1.95, FRONT - 1.12], [x + 0.18, 2.32, FRONT - 0.76], all(glow(RED)), false));
            }
        }
        Kind::Arcade => {
            // Rows of cabinets, each its screen lit in a color of its own, and who's playing.
            let n = (w / 1.0) as usize;
            for row in 0..2 {
                let z = z0 + 1.4 + row as f32 * 1.6;
                for k in 0..n {
                    let x = x0 + 0.5 + k as f32 * 1.0;
                    let screen = [BLUE, PINK, GREEN, YELLOW, TEAL][(k + row * 2 + i) % 5];
                    boxed([x - 0.35, f, z], [x + 0.35, f + 1.8, z + 0.7], [26, 22, 40], out);
                    out.extend(cube([x - 0.27, f + 1.05, z - 0.02], [x + 0.27, f + 1.5, z], all(glow(screen)), false));
                    boxed([x - 0.35, f + 0.9, z - 0.25], [x + 0.35, f + 0.98, z], [60, 50, 90], out);
                    if (k * 3 + row + i).is_multiple_of(4) {
                        person([x, f, z - 0.55], PI, seed + k + row * 7, false, out);
                    }
                }
            }
        }
        Kind::Tattoo => {
            // Flash on the walls, a chair laid back with someone in it, the artist at work.
            for k in 0..10 {
                let (a, y) = (x0 + 0.3 + (k % 5) as f32 * (w - 0.6) / 5.0, f + 1.3 + (k / 5) as f32 * 0.6);
                let c = [RED, YELLOW, GREEN, BLUE, PINK][k % 5];
                boxed([a, y, z1 - 0.04], [a + 0.4, y + 0.5, z1 - 0.01], c, out);
            }
            boxed([x0 + 2.0, f + 0.5, z0 + 1.6], [x0 + 4.2, f + 0.62, z0 + 2.3], [30, 30, 34], out);
            boxed([x0 + 2.8, f, z0 + 1.8], [x0 + 3.2, f + 0.5, z0 + 2.1], [30, 30, 34], out);
            boxed([x0 + 2.2, f + 0.62, z0 + 1.7], [x0 + 4.0, f + 0.82, z0 + 2.2], [120, 70, 150], out);
            boxed([x0 + 3.85, f + 0.62, z0 + 1.8], [x0 + 4.1, f + 0.86, z0 + 2.1], SKINS[1], out);
            person([x0 + 3.0, f, z0 + 2.7], 0.0, seed + 2, true, out);
            person([x1 - 1.2, f, z0 + 1.0], PI * 0.8, seed + 6, false, out);
        }
        Kind::Mart => {
            // Fridges along the back, lit; aisles of shelves, end on; the till by the window, who's at it and who's buying.
            let n = (w / 1.0) as usize;
            for k in 0..n {
                let x = x0 + 0.5 + k as f32 * 1.0;
                boxed([x - 0.48, f, z1 - 0.7], [x + 0.48, f + 2.1, z1 - 0.05], [200, 204, 210], out);
                out.extend(cube([x - 0.42, f + 0.15, z1 - 0.72], [x + 0.42, f + 2.0, z1 - 0.7], all(glow(COOL)), false));
            }
            for k in 0..((w - 4.0) / 1.5) as usize {
                let x = x0 + 3.5 + k as f32 * 1.5;
                boxed([x - 0.3, f, z0 + 1.0], [x + 0.3, f + 1.6, z1 - 1.0], [180, 184, 190], out);
                for (j, y) in [0.3f32, 0.75, 1.2].into_iter().enumerate() {
                    boxed([x - 0.34, f + y, z0 + 1.05], [x + 0.34, f + y + 0.3, z1 - 1.05], CLOTHES[(j + k) % CLOTHES.len()], out);
                }
            }
            boxed([x0 + 0.3, f, z0 + 0.6], [x0 + 2.4, f + 1.0, z0 + 1.2], [50, 150, 80], out);
            person([x0 + 1.3, f, z0 + 1.6], PI, seed, false, out);
            person([x0 + 1.4, f, z0 + 0.25], 0.0, seed + 4, false, out);
        }
        Kind::Bar => {
            // The bar down one side, its bottles lit behind it; stools and who's on them; a pool table and a game at it.
            boxed([x0 + 0.2, f, z0 + 0.8], [x0 + 0.8, f + 1.1, z1 - 0.3], [90, 52, 30], out);
            for k in 0..6 {
                let z = z0 + 0.9 + k as f32 * 0.42;
                boxed([x0 + 0.02, f + 1.4, z], [x0 + 0.12, f + 1.7, z + 0.12], [YELLOW, GREEN, [200, 120, 60], BLUE, RED, [230, 230, 220]][k], out);
            }
            for k in 0..4 {
                let z = z0 + 1.0 + k as f32 * 0.65;
                boxed([x0 + 1.15, f, z - 0.03], [x0 + 1.21, f + 0.72, z + 0.03], [40, 40, 44], out);
                if k != 2 {
                    person([x0 + 1.3, f + 0.3, z], -FRAC_PI_2, seed + k, true, out);
                }
            }
            let (px, pz) = (x1 - 3.0, z0 + 1.9);
            boxed([px - 1.2, f + 0.7, pz - 0.65], [px + 1.2, f + 0.82, pz + 0.65], [40, 110, 70], out);
            boxed([px - 0.9, f, pz - 0.4], [px + 0.9, f + 0.7, pz + 0.4], [70, 44, 30], out);
            person([px + 1.6, f, pz - 0.2], FRAC_PI_2, seed + 8, false, out);
            person([px - 1.0, f, pz + 1.1], PI * 0.9, seed + 9, false, out);
        }
    }
}

/// The motel at the west end, back behind its lot: two floors of rooms, doors and windows (some lit, some not), the walkway along
/// the upper floor and its rail, stairs at the end, the office at the east end lit; its sign on a tall post by the sidewalk, MOTEL
/// over an arrow and VACANCY under it; two cars in the lot.
fn motel(out: &mut Mesh) {
    let (x0, x1, z0, h) = (-98.0f32, -76.0f32, FRONT + 7.0, 6.4f32);
    let walls = [236, 214, 176];
    out.extend(cube([x0 - 1.0, 0.0, FRONT - 1.5], [x1 + 4.0, 0.02, z0], one(Side::Top, mat([58, 58, 66]), mat(CONCRETE_DARK)), false));
    for k in 0..4 {
        let x = x0 + 3.0 + k as f32 * 5.0;
        out.push(face([[x, 0.025, FRONT + 0.5], [x + 0.1, 0.025, FRONT + 0.5], [x + 0.1, 0.025, z0 - 0.5], [x, 0.025, z0 - 0.5]], [0.0, 1.0, 0.0], color([220, 220, 210])));
    }
    out.extend(cube([x0, 0.0, z0], [x1, h, z0 + 9.0], one(Side::Top, mat(ROOF), mat(walls)), false));
    out.extend(cube([x0 - 0.2, h, z0 - 0.2], [x1 + 0.2, h + 0.5, z0 + 9.2], all(mat([214, 90, 60])), false));
    // The walkway, its rail and posts; the stairs.
    out.extend(cube([x0, 3.0, z0 - 1.6], [x1, 3.2, z0], one(Side::Top, mat(CONCRETE), mat(CONCRETE_DARK)), false));
    out.extend(cube([x0, 4.05, z0 - 1.65], [x1, 4.12, z0 - 1.55], all(mat([214, 90, 60])), false));
    let mut x = x0 + 0.1;
    while x < x1 {
        boxed([x - 0.05, 0.0, z0 - 1.65], [x + 0.05, 4.1, z0 - 1.55], [214, 90, 60], out);
        x += 2.75;
    }
    for k in 0..12 {
        let zs = z0 - 1.6 - (12 - k) as f32 * 0.3;
        boxed([x1 + 0.2, 0.0, zs], [x1 + 1.4, (k + 1) as f32 * 0.25, zs + 0.3], CONCRETE_DARK, out);
    }
    // Rooms: a door and a window each, on each floor; a window lit or not, dealt by where it is.
    let wall = Wall::facing_park([0.0, 0.0, z0]);
    for floor in 0..2 {
        let y = 0.2 + floor as f32 * 3.2;
        for k in 0..7 {
            let x = x0 + 1.2 + k as f32 * 2.9;
            let door = if (k + floor) % 2 == 0 { [176, 40, 44] } else { [40, 90, 150] };
            wall.fill(&[[x, y], [x + 0.9, y], [x + 0.9, y + 2.05], [x, y + 2.05]], 0.02, mat(door), out);
            let lit = pms_draw::solid::noise(&[k, floor, 73]) % 3 != 0;
            wall.fill(&[[x + 1.2, y + 0.9], [x + 2.4, y + 0.9], [x + 2.4, y + 2.0], [x + 1.2, y + 2.0]], 0.02, if lit { glow(WARM) } else { mat([50, 56, 70]) }, out);
        }
    }
    // The office, at the east end, lit, OFFICE over it.
    out.extend(cube([x1, 0.0, z0 + 2.0], [x1 + 4.0, 3.4, z0 + 7.0], one(Side::Top, mat(ROOF), mat(walls)), false));
    let side = Wall::facing_park([0.0, 0.0, z0 + 2.0]);
    side.fill(&[[x1 + 0.5, 0.3], [x1 + 3.5, 0.3], [x1 + 3.5, 2.4], [x1 + 0.5, 2.4]], 0.02, glow(WARM), out);
    person([x1 + 2.0, 0.0, z0 + 2.6], 0.0, 17, false, out);
    Set { cap: 0.5, weight: 0.16, gap: 0.12, lean: 0.0 }.words(&side, "OFFICE", [x1 + 2.0, 2.6], 0.04, glow(PINK), out);
    // The sign on its post: MOTEL, an arrow, VACANCY; and the motel's name.
    let (sx, sz) = (x1 + 6.0, FRONT - 1.0);
    boxed([sx - 0.15, 0.0, sz - 0.15], [sx + 0.15, 9.0, sz + 0.15], [60, 60, 66], out);
    let board = Wall::facing_park([0.0, 0.0, sz - 0.2]);
    out.extend(cube([sx - 2.4, 6.2, sz - 0.2], [sx + 2.4, 8.8, sz + 0.2], one(Side::Front, mat([20, 60, 70]), mat([60, 60, 66])), false));
    Set { cap: 0.55, weight: 0.16, gap: 0.12, lean: 0.0 }.words(&board, "LUNA", [sx, 8.0], 0.03, glow(TEAL), out);
    Set { cap: 0.75, weight: 0.17, gap: 0.12, lean: 0.0 }.words(&board, "MOTEL", [sx, 6.95], 0.03, glow(PINK), out);
    board.fill(&[[sx - 2.2, 6.45], [sx + 1.6, 6.45], [sx + 1.6, 6.65], [sx - 2.2, 6.65]], 0.04, glow(YELLOW), out);
    board.fill(&[[sx + 1.6, 6.3], [sx + 2.25, 6.55], [sx + 1.6, 6.8]], 0.04, glow(YELLOW), out);
    out.extend(cube([sx - 1.6, 5.3, sz - 0.18], [sx + 1.6, 6.0, sz + 0.18], one(Side::Front, mat([20, 20, 24]), mat([60, 60, 66])), false));
    Set { cap: 0.42, weight: 0.17, gap: 0.12, lean: 0.0 }.words(&board, "VACANCY", [sx, 5.43], 0.03, glow(RED), out);
    super::traffic::parked(1, 0, [x0 + 5.5, 0.02, FRONT + 3.6], -FRAC_PI_2, out);
    super::traffic::parked(3, 1, [x0 + 15.5, 0.02, FRONT + 3.4], -FRAC_PI_2 + 0.1, out);
}

/// The petrol station by the side road: its canopy over two islands of pumps, lit from under, its name round its fascia; the shop
/// behind, lit; its price sign on a post by the corner; a car filling up, its driver by the pump.
fn petrol(out: &mut Mesh) {
    let (x0, x1, z0, z1) = (45.0f32, 63.0f32, FRONT - 0.5, FRONT + 7.5);
    out.extend(cube([42.0, 0.0, ROAD_FAR + WALK], [66.0, 0.03, FRONT + 15.2], one(Side::Top, mat([150, 150, 158]), mat(CONCRETE_DARK)), false));
    // The canopy: four columns, its slab, the lights under it, its fascia all round in its colors.
    for (x, z) in [(x0 + 2.0, z0 + 1.5), (x1 - 2.0, z0 + 1.5), (x0 + 2.0, z1 - 1.5), (x1 - 2.0, z1 - 1.5)] {
        boxed([x - 0.25, 0.0, z - 0.25], [x + 0.25, 4.8, z + 0.25], [230, 230, 232], out);
    }
    out.extend(cube([x0, 4.8, z0], [x1, 5.6, z1], one(Side::Front, mat([214, 40, 40]), mat([246, 246, 246])), false));
    out.extend(cube([x0 - 0.01, 5.15, z0 - 0.01], [x1 + 0.01, 5.32, z1 + 0.01], all(mat([250, 210, 40])), false));
    for z in [z0 + 1.5, z0 + 4.0, z0 + 6.5] {
        out.push(face([[x0 + 1.0, 4.79, z - 0.4], [x0 + 1.0, 4.79, z + 0.4], [x1 - 1.0, 4.79, z + 0.4], [x1 - 1.0, 4.79, z - 0.4]], [0.0, -1.0, 0.0], glow(COOL)));
    }
    let front = Wall::facing_park([0.0, 0.0, z0]);
    Set { cap: 0.5, weight: 0.17, gap: 0.12, lean: 0.06 }.words(&front, "LAST HAVEN", [(x0 + x1) / 2.0, 4.95], 0.03, mat([250, 246, 236]).unlit(), out);
    // The islands and their pumps, each its screen lit.
    for x in [x0 + 5.0, x1 - 5.0] {
        out.extend(cube([x - 1.8, 0.0, z0 + 3.2], [x + 1.8, 0.16, z0 + 4.8], one(Side::Top, mat(CONCRETE), mat([250, 210, 40])), false));
        for dx in [-0.9f32, 0.9] {
            boxed([x + dx - 0.3, 0.16, z0 + 3.75], [x + dx + 0.3, 1.75, z0 + 4.25], [236, 236, 238], out);
            boxed([x + dx - 0.31, 1.35, z0 + 3.74], [x + dx + 0.31, 1.76, z0 + 4.26], [214, 40, 40], out);
            out.extend(cube([x + dx - 0.18, 0.95, z0 + 3.73], [x + dx + 0.18, 1.2, z0 + 3.75], all(glow(GREEN)), false));
        }
    }
    super::traffic::parked(0, 0, [x0 + 5.0, 0.03, z0 + 2.1], 0.0, out);
    person([x0 + 4.1, 0.16, z0 + 3.4], 2.6, 23, false, out);
    super::traffic::parked(2, 1, [x1 - 5.0, 0.03, z0 + 6.2], PI, out);
    // The shop behind, lit.
    let (sz, sh) = (z1 + 1.5, 3.6);
    out.extend(cube([x0 + 1.0, 0.0, sz], [x1 - 1.0, sh, sz + 6.0], one(Side::Top, mat(ROOF), mat([236, 236, 232])), false));
    out.extend(cube([x0 + 0.8, sh - 0.6, sz - 0.2], [x1 - 0.8, sh + 0.02, sz + 0.1], all(mat([214, 40, 40])), false));
    let shop = Wall::facing_park([0.0, 0.0, sz]);
    shop.fill(&[[x0 + 2.0, 0.3], [x1 - 6.0, 0.3], [x1 - 6.0, 2.5], [x0 + 2.0, 2.5]], 0.02, glow(COOL), out);
    shop.fill(&[[x1 - 4.6, 0.03], [x1 - 3.0, 0.03], [x1 - 3.0, 2.3], [x1 - 4.6, 2.3]], 0.02, glow(COOL), out);
    person([x0 + 5.0, 0.0, sz - 0.2], PI, 29, false, out);
    // Its price sign: the name, and the prices in red.
    let (px, pz) = (x1 + 1.6, ROAD_FAR + WALK + 0.6);
    boxed([px - 0.15, 0.0, pz - 0.15], [px + 0.15, 7.0, pz + 0.15], [70, 70, 76], out);
    out.extend(cube([px - 1.4, 4.0, pz - 0.2], [px + 1.4, 7.2, pz + 0.2], one(Side::Front, mat([20, 20, 24]), mat([214, 40, 40])), false));
    let board = Wall::facing_park([0.0, 0.0, pz - 0.2]);
    board.fill(&[[px - 1.3, 6.2], [px + 1.3, 6.2], [px + 1.3, 7.1], [px - 1.3, 7.1]], 0.02, mat([214, 40, 40]).unlit(), out);
    Set { cap: 0.36, weight: 0.17, gap: 0.1, lean: 0.0 }.words(&board, "LAST HAVEN", [px, 6.47], 0.04, mat([250, 246, 236]).unlit(), out);
    for (k, line) in ["REG 41.99", "SUP 44.29", "DSL 43.09"].into_iter().enumerate() {
        Set { cap: 0.42, weight: 0.17, gap: 0.12, lean: 0.0 }.words(&board, line, [px, 5.4 - k as f32 * 0.62], 0.03, glow(RED), out);
    }
}

/// A bus stop at `at` on the far sidewalk: its shelter, glass back and roof, a bench and someone on it, its sign on a pole, and an
/// ad lit in its end.
fn bus_stop(at: V3, out: &mut Mesh) {
    let [x, y, z] = at;
    for dx in [-1.6f32, 1.6] {
        boxed([x + dx - 0.05, y, z + 1.0], [x + dx + 0.05, y + 2.4, z + 1.1], STEEL, out);
        boxed([x + dx - 0.05, y, z - 0.1], [x + dx + 0.05, y + 2.4, z], STEEL, out);
    }
    boxed([x - 1.8, y + 2.4, z - 0.3], [x + 1.8, y + 2.5, z + 1.3], [60, 64, 72], out);
    boxed([x - 1.6, y + 0.3, z + 1.05], [x + 1.6, y + 2.3, z + 1.07], [110, 140, 160], out);
    boxed([x - 1.2, y + 0.42, z + 0.6], [x + 1.2, y + 0.48, z + 1.0], [214, 160, 40], out);
    let end = Wall { at: [x + 1.66, y, 0.0], across: [0.0, 0.0, 1.0], up: [0.0, 1.0, 0.0], n: [1.0, 0.0, 0.0] };
    ad(&end, [z - 0.05, 0.3], 1.1, 1.9, 6, out);
    person([x - 0.6, y, z + 0.8], 0.0, 31, true, out);
    boxed([x + 2.4, y, z - 0.05], [x + 2.48, y + 3.0, z + 0.03], [70, 70, 76], out);
    out.extend(cube([x + 2.1, y + 2.5, z - 0.08], [x + 2.8, y + 3.1, z + 0.06], one(Side::Front, mat([30, 120, 200]), mat([70, 70, 76])), false));
}

/// A lightbox on the sidewalk at `at`, end on to the road: two-faced, one ad of the world's each side (`which` and the one seven
/// on).
fn lightbox(at: V3, which: usize, out: &mut Mesh) {
    let [x, _, z] = at;
    boxed([x - 0.12, 0.0, z - 0.75], [x + 0.12, 2.5, z + 0.75], [52, 54, 62], out);
    for (side, k) in [(-1.0f32, which), (1.0, which + 7)] {
        let wall = Wall { at: [x + side * 0.125, 0.0, 0.0], across: [0.0, 0.0, side], up: [0.0, 1.0, 0.0], n: [side, 0.0, 0.0] };
        ad(&wall, [side * z - 0.65, 0.35], 1.3, 2.0, k, out);
    }
}

/// How many ads the world has (`ad`).
pub(super) const ADS: usize = 14;

/// An ad on `wall`, its corner at `at` (across, up), `w` by `h`: the `which`th of the world's, from work boots, haulage and mining
/// work to lipstick, perfume and fashion, by way of fizzy drinks, burgers, a bank, a mattress, air, a trip to Earth and a pop
/// group's show, each its own colors, shapes and words. Lit from inside, as a lightbox is (or a big screen, city.rs's).
pub(super) fn ad(wall: &Wall, at: [f32; 2], w: f32, h: f32, which: usize, out: &mut Mesh) {
    let [x0, y0] = at;
    let lit = |c: Rgb| color(c).unlit();
    let fill = |pts: &[[f32; 2]], lift: f32, c: Rgb, out: &mut Mesh| wall.fill(pts, lift, lit(c), out);
    let rect = |a: f32, b: f32, c: f32, d: f32| vec![[x0 + a * w, y0 + b * h], [x0 + c * w, y0 + b * h], [x0 + c * w, y0 + d * h], [x0 + a * w, y0 + d * h]];
    let words = |text: &str, cap: f32, u: f32, v: f32, c: Rgb, lean: f32, out: &mut Mesh| {
        let set = Set { cap: cap * h, weight: 0.16, gap: 0.12, lean };
        let (_, wide) = set.lines(text);
        let set = if wide > w * 0.9 { Set { cap: set.cap * w * 0.9 / wide, ..set } } else { set };
        set.words(wall, text, [x0 + u * w, y0 + v * h], 0.03, lit(c), out);
    };
    match which % ADS {
        // Work boots: rust and black, a boot, hard words.
        0 => {
            fill(&rect(0.0, 0.0, 1.0, 1.0), 0.01, [52, 40, 32], out);
            fill(&rect(0.0, 0.78, 1.0, 1.0), 0.015, [214, 110, 30], out);
            fill(&[[x0 + 0.25 * w, y0 + 0.3 * h], [x0 + 0.5 * w, y0 + 0.3 * h], [x0 + 0.5 * w, y0 + 0.62 * h], [x0 + 0.25 * w, y0 + 0.62 * h]], 0.02, [150, 96, 50], out);
            fill(&[[x0 + 0.2 * w, y0 + 0.22 * h], [x0 + 0.8 * w, y0 + 0.22 * h], [x0 + 0.8 * w, y0 + 0.3 * h], [x0 + 0.25 * w, y0 + 0.36 * h]], 0.02, [150, 96, 50], out);
            words("GRITSTONE", 0.1, 0.5, 0.84, [30, 24, 20], 0.0, out);
            words("BUILT FOR VACUUM", 0.06, 0.5, 0.08, [214, 110, 30], 0.0, out);
        }
        // Fashion: blush and gold, a long gown's shape, a thin name.
        1 => {
            fill(&rect(0.0, 0.0, 1.0, 1.0), 0.01, [246, 214, 214], out);
            fill(&[[x0 + 0.5 * w, y0 + 0.72 * h], [x0 + 0.62 * w, y0 + 0.5 * h], [x0 + 0.7 * w, y0 + 0.14 * h], [x0 + 0.3 * w, y0 + 0.14 * h], [x0 + 0.38 * w, y0 + 0.5 * h]], 0.02, [30, 26, 30], out);
            fill(&disc([x0 + 0.5 * w, y0 + 0.78 * h], 0.05 * h), 0.02, [30, 26, 30], out);
            words("MAISON LUNE", 0.07, 0.5, 0.88, [184, 140, 70], 0.0, out);
            words("PARIS - TRANQUILITY", 0.035, 0.5, 0.05, [140, 100, 100], 0.0, out);
        }
        // Mining work: hazard stripes, yellow on black.
        2 => {
            fill(&rect(0.0, 0.0, 1.0, 1.0), 0.01, [24, 24, 26], out);
            for k in 0..5 {
                let u = k as f32 * 0.22;
                fill(&[[x0 + u * w, y0], [x0 + (u + 0.11) * w, y0], [x0 + (u + 0.21) * w, y0 + 0.12 * h], [x0 + (u + 0.1) * w, y0 + 0.12 * h]], 0.015, [246, 200, 30], out);
            }
            words("MINE HE-3", 0.12, 0.5, 0.6, [246, 200, 30], 0.0, out);
            words("NOW HIRING", 0.07, 0.5, 0.38, [236, 236, 236], 0.0, out);
        }
        // A soft drink: red, a bottle, a swash.
        3 => {
            fill(&rect(0.0, 0.0, 1.0, 1.0), 0.01, [200, 24, 36], out);
            fill(&rounded(x0 + 0.4 * w, y0 + 0.12 * h, x0 + 0.6 * w, y0 + 0.55 * h, 0.04 * w), 0.02, [60, 30, 24], out);
            fill(&rect(0.46, 0.55, 0.54, 0.68), 0.02, [60, 30, 24], out);
            words("FIZZ-O", 0.13, 0.5, 0.74, [250, 246, 236], 0.12, out);
        }
        // A bank: navy, a silver arc, calm words.
        4 => {
            fill(&rect(0.0, 0.0, 1.0, 1.0), 0.01, [24, 40, 80], out);
            fill(&disc([x0 + 0.5 * w, y0 + 0.58 * h], 0.2 * w), 0.015, [200, 206, 220], out);
            fill(&disc([x0 + 0.56 * w, y0 + 0.62 * h], 0.18 * w), 0.02, [24, 40, 80], out);
            words("TRANQUILITY", 0.06, 0.5, 0.3, [220, 226, 240], 0.0, out);
            words("SAVINGS + LOAN", 0.04, 0.5, 0.18, [150, 170, 210], 0.0, out);
        }
        // A mattress: lavender, a cloud.
        5 => {
            fill(&rect(0.0, 0.0, 1.0, 1.0), 0.01, [190, 170, 230], out);
            for (u, v, r) in [(0.38f32, 0.55f32, 0.12f32), (0.55, 0.6, 0.15), (0.68, 0.52, 0.1), (0.5, 0.48, 0.12)] {
                fill(&disc([x0 + u * w, y0 + v * h], r * w), 0.02, [250, 250, 255], out);
            }
            words("SOFT LANDING", 0.06, 0.5, 0.2, [80, 60, 130], 0.0, out);
        }
        // Air: teal, a breath's curl.
        6 => {
            fill(&rect(0.0, 0.0, 1.0, 1.0), 0.01, [30, 150, 150], out);
            fill(&disc([x0 + 0.5 * w, y0 + 0.6 * h], 0.22 * w), 0.015, [230, 250, 250], out);
            fill(&disc([x0 + 0.5 * w, y0 + 0.6 * h], 0.14 * w), 0.02, [30, 150, 150], out);
            words("OXYGEN+", 0.1, 0.5, 0.28, [250, 250, 250], 0.0, out);
            words("BREATHE EASY", 0.045, 0.5, 0.14, [200, 240, 240], 0.0, out);
        }
        // Lipstick: deep red, lips, a soft name.
        7 => {
            fill(&rect(0.0, 0.0, 1.0, 1.0), 0.01, [130, 8, 28], out);
            for (u, v, r) in [(0.42f32, 0.6f32, 0.13f32), (0.58, 0.6, 0.13), (0.5, 0.5, 0.17)] {
                fill(&disc([x0 + u * w, y0 + v * h], r * w), 0.015, [236, 40, 74], out);
            }
            fill(&rect(0.28, 0.535, 0.72, 0.555), 0.02, [110, 6, 24], out);
            words("VELVET ROUGE", 0.065, 0.5, 0.2, [250, 222, 226], 0.0, out);
        }
        // Haulage: steel grey, a hauler and its trailer, hard words.
        8 => {
            fill(&rect(0.0, 0.0, 1.0, 1.0), 0.01, [84, 90, 98], out);
            fill(&rect(0.1, 0.3, 0.32, 0.5), 0.015, [236, 180, 36], out);
            fill(&rect(0.34, 0.3, 0.9, 0.55), 0.015, [214, 216, 222], out);
            for u in [0.18f32, 0.45, 0.62, 0.8] {
                fill(&disc([x0 + u * w, y0 + 0.28 * h], 0.05 * w), 0.02, [24, 24, 26], out);
            }
            words("TITAN", 0.14, 0.5, 0.7, [236, 180, 36], 0.0, out);
            words("HAULS HE-3", 0.05, 0.5, 0.1, [236, 236, 236], 0.0, out);
        }
        // Burgers: orange, a burger stacked.
        9 => {
            fill(&rect(0.0, 0.0, 1.0, 1.0), 0.01, [246, 140, 30], out);
            fill(&rounded(x0 + 0.25 * w, y0 + 0.5 * h, x0 + 0.75 * w, y0 + 0.64 * h, 0.08 * w), 0.015, [222, 160, 80], out);
            fill(&rect(0.24, 0.45, 0.76, 0.5), 0.016, [90, 190, 60], out);
            fill(&rect(0.26, 0.38, 0.74, 0.45), 0.017, [100, 50, 30], out);
            fill(&rounded(x0 + 0.25 * w, y0 + 0.3 * h, x0 + 0.75 * w, y0 + 0.38 * h, 0.04 * w), 0.015, [222, 160, 80], out);
            words("BURGER ORBIT", 0.07, 0.5, 0.78, [250, 246, 236], 0.08, out);
        }
        // Perfume: black and gold, a bottle, a ring.
        10 => {
            fill(&rect(0.0, 0.0, 1.0, 1.0), 0.01, [14, 12, 16], out);
            fill(&disc([x0 + 0.5 * w, y0 + 0.55 * h], 0.3 * w), 0.012, [196, 160, 80], out);
            fill(&disc([x0 + 0.5 * w, y0 + 0.55 * h], 0.27 * w), 0.014, [14, 12, 16], out);
            fill(&rounded(x0 + 0.4 * w, y0 + 0.36 * h, x0 + 0.6 * w, y0 + 0.62 * h, 0.03 * w), 0.016, [226, 196, 120], out);
            fill(&rect(0.46, 0.62, 0.54, 0.7), 0.016, [226, 196, 120], out);
            words("ECLIPSE", 0.075, 0.5, 0.17, [226, 196, 120], 0.0, out);
            words("NO. 9", 0.04, 0.5, 0.07, [180, 150, 90], 0.0, out);
        }
        // A trip to Earth: night blue, the Earth, its land.
        11 => {
            fill(&rect(0.0, 0.0, 1.0, 1.0), 0.01, [16, 30, 90], out);
            fill(&disc([x0 + 0.5 * w, y0 + 0.58 * h], 0.26 * w), 0.015, [60, 130, 220], out);
            for (u, v, r) in [(0.42f32, 0.64f32, 0.08f32), (0.58, 0.52, 0.07), (0.5, 0.7, 0.05)] {
                fill(&disc([x0 + u * w, y0 + v * h], r * w), 0.02, [80, 176, 96], out);
            }
            words("VISIT EARTH", 0.07, 0.5, 0.22, [240, 244, 255], 0.0, out);
            words("3 DAYS AWAY", 0.04, 0.5, 0.1, [150, 180, 240], 0.0, out);
        }
        // A pop group's show: hot pink, sparkles.
        12 => {
            fill(&rect(0.0, 0.0, 1.0, 1.0), 0.01, [236, 76, 166], out);
            for (u, v, r) in [(0.25f32, 0.7f32, 0.1f32), (0.7, 0.62, 0.14), (0.45, 0.45, 0.08)] {
                let (cx, cy, rr) = (x0 + u * w, y0 + v * h, r * w);
                fill(&[[cx - rr, cy], [cx, cy - rr * 0.25], [cx + rr, cy], [cx, cy + rr * 0.25]], 0.015, [255, 250, 255], out);
                fill(&[[cx, cy - rr], [cx + rr * 0.25, cy], [cx, cy + rr], [cx - rr * 0.25, cy]], 0.016, [255, 250, 255], out);
            }
            words("STARGIRLS", 0.09, 0.5, 0.22, [255, 250, 255], 0.1, out);
            words("LIVE AT THE DOME", 0.04, 0.5, 0.1, [90, 20, 70], 0.0, out);
        }
        // A sports drink: black, a green slash, a can.
        _ => {
            fill(&rect(0.0, 0.0, 1.0, 1.0), 0.01, [16, 18, 16], out);
            fill(&[[x0, y0 + 0.2 * h], [x0 + w, y0 + 0.55 * h], [x0 + w, y0 + 0.68 * h], [x0, y0 + 0.33 * h]], 0.012, [110, 246, 56], out);
            fill(&rounded(x0 + 0.38 * w, y0 + 0.3 * h, x0 + 0.62 * w, y0 + 0.72 * h, 0.04 * w), 0.016, [200, 206, 214], out);
            words("REGOLITH", 0.08, 0.5, 0.82, [110, 246, 56], 0.1, out);
            words("GRIND HARDER", 0.045, 0.5, 0.1, [236, 236, 236], 0.0, out);
        }
    }
}

