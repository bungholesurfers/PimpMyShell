//! The traffic: hover cars of our own (a bubble top, fins, a glow under them, three shapes and a garage of colours) going by on
//! the road behind the park both ways, some turning off up the side road or coming down it and round onto the road, and up in
//! the sky: lanes across at their own heights each way, one that comes in from far off and banks round at a junction in the
//! air, one that climbs away off the side road and one that comes down to it, and now and then one low and close over the park,
//! across the picture; and high over all of it the Moon's busy sky, cars going every which way at heights of their own (`SWARM`).
//! Not many at once on the road, never none for long; plenty overhead.
//!
//! Each route's a lane, and nothing on it ever runs into what's ahead of it: a car dealt faster than the one in front comes up
//! behind it and keeps its distance (`GAP`), easing off to its speed. The sky's lanes go in pairs side by side, a slow one and a
//! fast one, and each pair's at a height of its own, well clear of the others and of the routes that climb and come down
//! through them; and each route of the swarm over them is at a height of its own too, eight metres from the next.
//!
//! Everything's a pure function of the hour's clock (mod.rs's `Shot::t`): each route has its slots, a car or none in each, dealt
//! by a hash of the slot (its shape, colours, speed, how high it hovers, when in its slot it sets off), and a slot's as long as a
//! whole number of them in an hour, so that the hour going round changes nothing.

use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::sync::LazyLock;

use super::super::solid::{Lamps, Mesh, Rgb, SPOTS, Side, Spot, V3, add, all, color, cube, mul, norm, one, sub};
use super::park::{self, LANES, SIDE_X};
use super::rig::{Xf, put};

/// The shapes of car: three that hover, and four on wheels, which keep to the road (petrol's banned or hard to come by most places
/// on Earth by now; the Moon's the last place it's sold).
#[derive(Clone, Copy, PartialEq, Debug)]
enum Shape {
    /// Low and wide, a long bubble, two fins swept back.
    Coupe,
    /// Long and pointed, one fin on its back, two jets.
    Rocket,
    /// Short and tall, nearly all bubble, stubby fins out the sides.
    Pod,
    /// A low wedge of a supercar, a big wing on its tail, its headlights popping up at night.
    Wedge,
    /// A little boxy hatchback coupe, two-tone, its headlights popping up too.
    Hatch,
    /// A military four-by-four on big tyres, open, a roll bar and a gun on a post behind.
    Hog,
    /// A pickup that's sheets of steel folded into a wedge, a bar of light right across each end.
    Slab,
}

const HOVERS: [Shape; 3] = [Shape::Coupe, Shape::Rocket, Shape::Pod];
const WHEELED: [Shape; 4] = [Shape::Wedge, Shape::Hatch, Shape::Hog, Shape::Slab];

/// A shape's lights: its headlights' color, how bright (as a face square on a metre off in the middle of their beam is lit, the
/// light by day being 1), how far they reach and how wide they spread (the angle off the middle where it ends, in degrees), from
/// where (the middle of the two, in its own space); its tail lights' strength, from where.
struct Beams {
    head: [f32; 3],
    bright: f32,
    reach: f32,
    wide: f32,
    at: V3,
    tail: f32,
    back: V3,
}

impl Shape {
    fn wheeled(self) -> bool {
        WHEELED.contains(&self)
    }

    fn beams(self) -> Beams {
        match self {
            // Cool blue-white, a long beam.
            Shape::Coupe => Beams { head: [0.78, 0.9, 1.0], bright: 6.0, reach: 22.0, wide: 20.0, at: [1.95, 0.0, 0.0], tail: 0.5, back: [-1.95, 0.11, 0.0] },
            // Icy blue, the longest and narrowest.
            Shape::Rocket => Beams { head: [0.62, 0.8, 1.0], bright: 8.0, reach: 30.0, wide: 13.0, at: [2.73, -0.01, 0.0], tail: 0.7, back: [-2.04, 0.22, 0.0] },
            // Warm white, short and wide.
            Shape::Pod => Beams { head: [1.0, 0.94, 0.84], bright: 4.0, reach: 14.0, wide: 30.0, at: [1.36, -0.1, 0.0], tail: 0.35, back: [-1.36, 0.02, 0.0] },
            // Xenon, a little blue.
            Shape::Wedge => Beams { head: [0.86, 0.93, 1.0], bright: 6.5, reach: 24.0, wide: 18.0, at: [1.63, 0.73, 0.0], tail: 0.9, back: [-2.27, 0.62, 0.0] },
            // Old halogen, yellowish.
            Shape::Hatch => Beams { head: [1.0, 0.86, 0.64], bright: 4.5, reach: 16.0, wide: 24.0, at: [1.78, 0.76, 0.0], tail: 0.45, back: [-2.16, 0.57, 0.0] },
            // Floodlights, bright white and wide.
            Shape::Hog => Beams { head: [1.0, 0.99, 0.94], bright: 8.5, reach: 26.0, wide: 32.0, at: [2.52, 0.9, 0.0], tail: 0.6, back: [-2.34, 0.89, 0.0] },
            // A bar of cold white LEDs right across it.
            Shape::Slab => Beams { head: [0.9, 0.95, 1.0], bright: 6.5, reach: 22.0, wide: 36.0, at: [2.91, 0.93, 0.0], tail: 0.8, back: [-2.9, 1.13, 0.0] },
        }
    }
}

/// The garage's paints for what hovers: a body's and its trim's.
const PAINTS: [(Rgb, Rgb); 8] = [
    ([214, 46, 58], [244, 236, 220]),
    ([92, 206, 176], [244, 236, 220]),
    ([46, 160, 214], [236, 236, 244]),
    ([244, 226, 186], [214, 46, 58]),
    ([246, 140, 52], [52, 56, 82]),
    ([176, 132, 222], [246, 210, 46]),
    ([196, 200, 214], [46, 160, 214]),
    ([246, 210, 46], [52, 56, 82]),
];
/// And for what has wheels, a few of each: the supercar's red (or now and then yellow, or black), the hatchback's two tones, the
/// four-by-four's olive, sand or grey, the pickup's bare steel (or a black wrap).
fn wheeled_paint(shape: Shape, k: u32) -> (Rgb, Rgb) {
    let pick = |all: &[(Rgb, Rgb)]| all[k as usize % all.len()];
    match shape {
        Shape::Wedge => pick(&[([196, 22, 26], [30, 30, 34]), ([196, 22, 26], [30, 30, 34]), ([240, 196, 30], [30, 30, 34]), ([30, 30, 34], [70, 72, 78])]),
        Shape::Hatch => pick(&[([236, 236, 230], [28, 28, 32]), ([196, 32, 38], [28, 28, 32]), ([226, 226, 220], [74, 78, 92])]),
        Shape::Hog => pick(&[([92, 100, 62], [50, 52, 46]), ([176, 156, 112], [62, 60, 54]), ([104, 114, 122], [46, 50, 54])]),
        _ => pick(&[([168, 172, 176], [70, 72, 76]), ([168, 172, 176], [70, 72, 76]), ([44, 46, 50], [30, 30, 34])]),
    }
}
/// What glows under them, and their jets.
const GLOWS: [Rgb; 3] = [[130, 236, 255], [255, 130, 220], [255, 214, 120]];
const GLASS: Rgb = [150, 214, 236];
const GLASS_DARK: Rgb = [70, 110, 140];
const JET: Rgb = [255, 170, 70];
/// The wheeled ones' tinted glass, tyres and wheels.
const TINT: Rgb = [38, 44, 54];
const TYRE: Rgb = [24, 24, 28];
const RIM: Rgb = [150, 152, 158];

/// A car's lamps: its headlights' and tail lights' lenses, lit from dusk to dawn (its headlights' color, a red as bright as its
/// tail lights are) and by day glass and dark red.
struct Lenses {
    head: super::super::solid::Mat,
    tail: super::super::solid::Mat,
}

fn lenses(shape: Shape, night: bool) -> Lenses {
    let b = shape.beams();
    if !night {
        return Lenses { head: color([206, 212, 220]), tail: color([128, 26, 24]) };
    }
    let k = (b.tail / 0.9).min(1.0);
    let head = b.head.map(|c| (c * 255.0) as u8);
    let tail = [(150.0 + 105.0 * k) as u8, (18.0 + 26.0 * k) as u8, (14.0 + 16.0 * k) as u8];
    Lenses { head: color(head).unlit(), tail: color(tail).unlit() }
}

/// A wheel `r` round and `w` wide, its axle along z at `at`, turned `spin` about it: eight-sided, its tyre and its wheel's face.
fn wheel(at: V3, r: f32, w: f32, spin: f32, rim: Rgb, out: &mut Mesh) {
    let rim_ring: Vec<[f32; 2]> = (0..8).map(|i| {
        let a = spin + i as f32 * TAU / 8.0;
        [r * a.cos(), r * a.sin()]
    }).collect();
    let mut m = Vec::new();
    park::prism(&rim_ring, w, TYRE, rim, &mut m);
    put(&m, &Xf::at(at), out);
}

/// A car of `shape`, its nose toward +x, in `paint` and `glow`: one that hovers with its middle at the origin, over its glow; one
/// on wheels on the ground there, its wheels turned `spin`. Its lamps lit if it's `night` (and the pop-up headlights up).
fn car(shape: Shape, paint: (Rgb, Rgb), glow: Rgb, spin: f32, night: bool, out: &mut Mesh) {
    let (body, trim) = (all(color(paint.0)), all(color(paint.1)));
    let glass = one(Side::Top, color(GLASS), color(GLASS_DARK));
    let lit = one(Side::Bottom, color(glow).unlit(), color(paint.0));
    let l = lenses(shape, night);
    let (head, tail) = (all(l.head), all(l.tail));
    match shape {
        Shape::Coupe => {
            out.extend(cube([-1.9, -0.25, -0.95], [1.9, 0.2, 0.95], &lit, false));
            out.extend(cube([-1.7, 0.2, -0.85], [1.6, 0.34, 0.85], &body, false));
            out.extend(cube([-2.0, -0.08, -1.0], [2.0, 0.04, 1.0], &trim, false));
            out.extend(cube([-0.8, 0.34, -0.62], [0.9, 0.78, 0.62], &glass, false));
            out.extend(cube([-0.5, 0.78, -0.45], [0.6, 0.88, 0.45], &glass, false));
            for z in [-0.78f32, 0.78] {
                out.extend(cube([-2.1, 0.2, z - 0.05], [-1.3, 0.62, z + 0.05], &trim, false));
                out.extend(cube([-2.25, 0.5, z - 0.05], [-1.9, 0.9, z + 0.05], &trim, false));
            }
            for (z0, z1) in [(-0.7f32, -0.35f32), (0.35, 0.7)] {
                out.extend(cube([1.88, -0.1, z0], [1.95, 0.1, z1], &head, false));
                out.extend(cube([-1.95, 0.06, z0 - 0.12], [-1.88, 0.16, z1 + 0.1], &tail, false));
            }
        }
        Shape::Rocket => {
            out.extend(cube([-2.0, -0.3, -0.7], [1.6, 0.3, 0.7], &lit, false));
            out.extend(cube([1.6, -0.2, -0.5], [2.3, 0.18, 0.5], &body, false));
            out.extend(cube([2.3, -0.1, -0.25], [2.7, 0.08, 0.25], &trim, false));
            out.extend(cube([2.68, -0.06, -0.2], [2.73, 0.04, 0.2], &head, false));
            out.extend(cube([-2.05, -0.06, -0.75], [1.7, 0.06, 0.75], &trim, false));
            out.extend(cube([-0.4, 0.3, -0.5], [1.1, 0.72, 0.5], &glass, false));
            out.extend(cube([-2.0, 0.3, -0.05], [-1.0, 1.15, 0.05], &trim, false));
            out.extend(cube([-2.3, 0.75, -0.05], [-1.7, 1.25, 0.05], &trim, false));
            for z in [-0.35f32, 0.35] {
                out.extend(cube([-2.3, -0.2, z - 0.18], [-2.0, 0.16, z + 0.18], all(color([90, 94, 110])), false));
                out.extend(cube([-2.33, -0.14, z - 0.12], [-2.3, 0.1, z + 0.12], all(color(JET).unlit()), false));
            }
            for (z0, z1) in [(-0.66f32, -0.42f32), (0.42, 0.66)] {
                out.extend(cube([-2.04, 0.18, z0], [-1.98, 0.27, z1], &tail, false));
            }
        }
        Shape::Pod => {
            out.extend(cube([-1.3, -0.35, -0.85], [1.3, 0.15, 0.85], &lit, false));
            out.extend(cube([-1.35, -0.1, -0.9], [1.35, 0.0, 0.9], &trim, false));
            out.extend(cube([-1.0, 0.15, -0.75], [1.1, 0.95, 0.75], &glass, false));
            out.extend(cube([-0.75, 0.95, -0.55], [0.85, 1.15, 0.55], &glass, false));
            for (z0, z1) in [(-1.3f32, -0.85f32), (0.85, 1.3)] {
                out.extend(cube([-1.2, -0.2, z0], [-0.4, 0.0, z1], &trim, false));
            }
            out.extend(cube([1.28, -0.2, -0.3], [1.36, 0.0, 0.3], &head, false));
            for (z0, z1) in [(-0.75f32, -0.4f32), (0.4, 0.75)] {
                out.extend(cube([-1.36, -0.04, z0], [-1.3, 0.08, z1], &tail, false));
            }
        }
        Shape::Wedge => {
            park::prism(&[[-2.2, 0.28], [2.2, 0.28], [2.25, 0.5], [1.0, 0.78], [-2.1, 0.82], [-2.25, 0.75]], 1.97, paint.0, paint.0, out);
            park::prism(&[[-1.0, 0.8], [0.95, 0.77], [0.15, 1.12], [-0.75, 1.12]], 1.5, TINT, TINT, out);
            out.extend(cube([-0.72, 1.1, -0.66], [0.12, 1.14, 0.66], &body, false));
            // Its wing, on two posts.
            out.extend(cube([-2.32, 1.02, -0.98], [-1.86, 1.07, 0.98], &body, false));
            for z in [-0.82f32, 0.82] {
                out.extend(cube([-2.2, 0.8, z - 0.03], [-1.98, 1.03, z + 0.03], &body, false));
            }
            // Its air scoops down each side, and its lower lip.
            for (z0, z1) in [(-0.995f32, -0.975f32), (0.975, 0.995)] {
                out.extend(cube([-1.25, 0.42, z0], [-0.45, 0.66, z1], &trim, false));
            }
            out.extend(cube([1.9, 0.26, -0.95], [2.28, 0.34, 0.95], &trim, false));
            for (z0, z1) in [(-0.82f32, -0.68f32), (-0.64, -0.5), (0.5, 0.64), (0.68, 0.82)] {
                out.extend(cube([-2.27, 0.55, z0], [-2.2, 0.68, z1], &tail, false));
            }
            if night {
                for (z0, z1) in [(-0.85f32, -0.5f32), (0.5, 0.85)] {
                    out.extend(cube([1.25, 0.62, z0], [1.6, 0.84, z1], &body, false));
                    out.extend(cube([1.6, 0.66, z0 + 0.03], [1.63, 0.8, z1 - 0.03], &head, false));
                }
            }
            for x in [-1.35f32, 1.35] {
                for z in [-0.84f32, 0.84] {
                    wheel([x, 0.33, z], 0.33, if x < 0.0 { 0.34 } else { 0.28 }, spin / 0.33, [60, 62, 68], out);
                }
            }
        }
        Shape::Hatch => {
            park::prism(&[[-2.1, 0.25], [2.1, 0.25], [2.15, 0.6], [1.05, 0.76], [-2.05, 0.8], [-2.12, 0.62]], 1.63, paint.0, paint.0, out);
            out.extend(cube([-2.14, 0.25, -0.83], [2.17, 0.47, 0.83], &trim, false));
            park::prism(&[[-1.95, 0.78], [1.0, 0.76], [0.25, 1.32], [-1.05, 1.32], [-1.95, 0.82]], 1.45, TINT, TINT, out);
            out.extend(cube([-1.02, 1.3, -0.7], [0.22, 1.34, 0.7], &body, false));
            out.extend(cube([-2.05, 0.82, -0.6], [-1.85, 0.86, 0.6], &trim, false));
            for (z0, z1) in [(-0.78f32, -0.18f32), (0.18, 0.78)] {
                out.extend(cube([-2.16, 0.5, z0], [-2.1, 0.64, z1], &tail, false));
            }
            if night {
                for (z0, z1) in [(-0.75f32, -0.42f32), (0.42, 0.75)] {
                    out.extend(cube([1.45, 0.66, z0], [1.75, 0.86, z1], &body, false));
                    out.extend(cube([1.75, 0.69, z0 + 0.03], [1.78, 0.83, z1 - 0.03], &head, false));
                }
            }
            for x in [-1.2f32, 1.2] {
                for z in [-0.765f32, 0.765] {
                    wheel([x, 0.29, z], 0.29, 0.16, spin / 0.29, RIM, out);
                }
            }
        }
        Shape::Hog => {
            park::prism(&[[-2.3, 0.55], [2.2, 0.55], [2.5, 0.8], [2.3, 1.05], [0.6, 1.2], [-2.3, 1.1]], 2.1, paint.0, paint.0, out);
            out.extend(cube([2.35, 0.5, -0.95], [2.6, 0.72, 0.95], &trim, false));
            for x in [-1.55f32, 1.55] {
                for z in [-1.0f32, 1.0] {
                    out.extend(cube([x - 0.62, 1.0, z - 0.25], [x + 0.62, 1.12, z + 0.25], &trim, false));
                }
            }
            // Its windscreen's frame, and a bar of lamps on top; its roll bar, two seats.
            for z in [-0.98f32, 0.98] {
                out.extend(cube([0.42, 1.18, z - 0.04], [0.5, 1.72, z + 0.04], &trim, false));
            }
            out.extend(cube([0.42, 1.68, -0.98], [0.5, 1.74, 0.98], &trim, false));
            out.extend(cube([0.5, 1.75, -0.6], [0.55, 1.82, 0.6], &head, false));
            for z in [-0.92f32, 0.92] {
                out.extend(cube([-0.62, 1.1, z - 0.05], [-0.52, 1.95, z + 0.05], &trim, false));
            }
            out.extend(cube([-0.62, 1.9, -0.92], [-0.52, 1.98, 0.92], &trim, false));
            for z in [-0.45f32, 0.45] {
                out.extend(cube([-0.3, 1.18, z - 0.25], [0.1, 1.5, z + 0.25], all(color([40, 40, 38])), false));
            }
            // The gun on its post behind, its shield and three barrels.
            out.extend(cube([-1.72, 1.1, -0.12], [-1.48, 1.78, 0.12], &trim, false));
            out.extend(cube([-1.95, 1.78, -0.18], [-1.05, 2.06, 0.18], &trim, false));
            out.extend(cube([-1.2, 1.72, -0.5], [-1.13, 2.32, 0.5], &body, false));
            for (y, z) in [(1.98f32, 0.0f32), (1.88, -0.07), (1.88, 0.07)] {
                out.extend(cube([-1.05, y - 0.03, z - 0.03], [0.25, y + 0.03, z + 0.03], all(color([40, 42, 44])), false));
            }
            for (z0, z1) in [(-0.85f32, -0.55f32), (0.55, 0.85)] {
                out.extend(cube([2.44, 0.82, z0], [2.52, 0.98, z1], &head, false));
            }
            for (z0, z1) in [(-0.98f32, -0.82f32), (0.82, 0.98)] {
                out.extend(cube([-2.34, 0.82, z0], [-2.29, 0.96, z1], &tail, false));
            }
            for x in [-1.55f32, 1.55] {
                for z in [-1.06f32, 1.06] {
                    wheel([x, 0.5, z], 0.5, 0.42, spin / 0.5, [70, 72, 66], out);
                }
            }
        }
        Shape::Slab => {
            park::prism(&[[-2.85, 0.45], [2.85, 0.45], [2.88, 0.95], [0.3, 1.9], [-2.85, 1.2]], 2.1, paint.0, paint.0, out);
            // Its glass: a band over the peak, on the steel's own slopes.
            park::prism(&[[-1.2, 1.582], [1.55, 1.455], [0.3, 1.915]], 2.12, TINT, TINT, out);
            for x in [-1.95f32, 1.95] {
                for (z0, z1) in [(-1.075f32, -1.05f32), (1.05, 1.075)] {
                    out.extend(cube([x - 0.56, 0.45, z0], [x + 0.56, 0.95, z1], &trim, false));
                }
            }
            out.extend(cube([2.86, 0.9, -1.02], [2.91, 0.96, 1.02], &head, false));
            out.extend(cube([-2.9, 1.1, -1.02], [-2.84, 1.16, 1.02], &tail, false));
            for x in [-1.95f32, 1.95] {
                for z in [-0.9f32, 0.9] {
                    wheel([x, 0.42, z], 0.42, 0.34, spin / 0.42, [190, 192, 196], out);
                }
            }
        }
    }
}

/// A route: where it goes, a point every so far along it (`ROUTE_STEP`), each with how far it is along; dealt slots of this many
/// seconds, a car in this many of a thousand of them, at this many m/s at the least and the most; how high a car on it hovers
/// over its own height (a road's, from nothing), and whether it's on the road (a glow on the ground under it).
struct Route {
    pts: Vec<V3>,
    slot: f32,
    some: u32,
    speed: (f32, f32),
    hover: (f32, f32),
    road: bool,
    long: f32,
}

const ROUTE_STEP: f32 = 2.0;
/// How many routes the busy sky high over everything has, the lowest how high, and how far each is over the one under it (a car
/// hovers no more than a metre off its route: nothing on one ever comes near anything on another).
const SWARM: usize = 48;
const SWARM_LOW: f32 = 156.0;
const SWARM_STEP: f32 = 8.0;
/// How far off a car's too small to make out, and is a dot (`Dot`): on a set, and on the card.
const FAR_CAR: [f32; 2] = [200.0, 600.0];

/// A car too far off to make out, as it's seen: a dot (solid's `blob`, a pixel at the least, hidden behind whatever's in front of
/// it): where, how big, and its color (its paint in the Sun by day, its glow at night).
pub(super) type Dot = (V3, f32, Rgb);
/// How far behind the car in front a car on its lane keeps, at the least, on the road and in the sky.
const GAP: (f32, f32) = (11.0, 28.0);

impl Route {
    /// A route through `keys` (on a curve through them), each slot so long.
    fn new(keys: &[V3], slot: f32, some: u32, speed: (f32, f32), hover: (f32, f32), road: bool) -> Route {
        // A curve through the keys, finely, then a point every ROUTE_STEP along it: at each key it goes the way from the key before
        // to the key after, as Catmull-Rom's does, but as fast as the stretch it's on is long, so that a long straight into a tight
        // turn doesn't overshoot the turn and come back.
        let mut fine = Vec::new();
        let toward = |a: V3, b: V3, len: f32| {
            let d = sub(b, a);
            mul(d, len / far(a, b).max(1e-4))
        };
        for i in 0..keys.len() - 1 {
            let (p0, p1, p2, p3) = (keys[i.saturating_sub(1)], keys[i], keys[i + 1], keys[(i + 2).min(keys.len() - 1)]);
            let len = far(p1, p2);
            let (m1, m2) = (toward(p0, p2, len), toward(p1, p3, len));
            for k in 0..40 {
                let u = k as f32 / 40.0;
                let (u2, u3) = (u * u, u * u * u);
                let (h00, h10, h01, h11) = (2.0 * u3 - 3.0 * u2 + 1.0, u3 - 2.0 * u2 + u, -2.0 * u3 + 3.0 * u2, u3 - u2);
                fine.push(std::array::from_fn(|c| h00 * p1[c] + h10 * m1[c] + h01 * p2[c] + h11 * m2[c]));
            }
        }
        fine.push(keys[keys.len() - 1]);
        let mut pts = vec![fine[0]];
        let (mut gone, mut next) = (0.0f32, ROUTE_STEP);
        for w in fine.windows(2) {
            let d = far(w[0], w[1]);
            while gone + d >= next {
                let u = (next - gone) / d.max(1e-6);
                pts.push(add(w[0], mul(sub(w[1], w[0]), u)));
                next += ROUTE_STEP;
            }
            gone += d;
        }
        let long = (pts.len() - 1) as f32 * ROUTE_STEP;
        Route { pts, slot, some, speed, hover, road, long }
    }

    /// Where along it `d` metres is, and which way it's going there.
    fn at(&self, d: f32) -> (V3, V3) {
        let f = (d / ROUTE_STEP).clamp(0.0, (self.pts.len() - 1) as f32);
        let i = (f as usize).min(self.pts.len() - 2);
        let u = f - i as f32;
        let p = add(self.pts[i], mul(sub(self.pts[i + 1], self.pts[i]), u));
        (p, sub(self.pts[i + 1], self.pts[i]))
    }
}

fn far(a: V3, b: V3) -> f32 {
    let d = sub(a, b);
    (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
}

/// An arc on the flat at height `y`, from heading `h0` round to `h1` about `c`, `r` round: points along it.
fn arc(c: [f32; 2], r: f32, a0: f32, a1: f32, y: f32) -> Vec<V3> {
    (0..=6).map(|k| {
        let a = a0 + (a1 - a0) * k as f32 / 6.0;
        [c[0] + r * a.cos(), y, c[1] + r * a.sin()]
    }).collect()
}

/// Every route there is.
static ROUTES: LazyLock<Vec<Route>> = LazyLock::new(|| {
    let far_x = 330.0;
    let mut routes = Vec::new();
    // The road: along each lane, the near four toward +x and the far three toward -x, the inside ones faster. The outside far
    // lane is the side road's: what turns up it comes along there from +x, and what comes down it goes off along there to -x.
    for (i, &z) in LANES.iter().enumerate().take(7) {
        let (a, b) = if i < 4 { (-far_x, far_x) } else { (far_x, -far_x) };
        let inside = (i % 4) as f32;
        let speed = (20.0 - 2.5 * inside, 30.0 - 3.0 * inside);
        routes.push(Route::new(&[[a, 0.0, z], [b, 0.0, z]], [6.0, 8.0, 9.0, 10.0][i % 4], 470, speed, (0.5, 1.1), true));
    }
    // Along the outside far lane from +x, up the side road (its lane out from the road on the right), and up off it into the sky,
    // climbing away; and down out of the sky onto the side road's other lane, along it to the road, and off along the far lane to
    // -x. Each on a lane of its own all the way, so nothing meets it.
    let lane = LANES[7];
    let (out_x, in_x) = (SIDE_X + 1.75, SIDE_X - 1.75);
    let mut up_side = vec![[far_x, 0.0, lane], [out_x + 14.0, 0.0, lane]];
    up_side.extend(arc([out_x + 6.0, lane + 6.0], 6.0, -FRAC_PI_2, -PI, 0.0));
    up_side.extend([[out_x, 0.0, lane + 16.0], [out_x, 0.0, 200.0], [out_x, 0.0, 290.0], [out_x, 2.5, 330.0], [out_x + 8.0, 18.0, 390.0], [out_x + 60.0, 46.0, 470.0], [out_x + 200.0, 70.0, 600.0]]);
    routes.push(Route::new(&up_side, 16.0, 560, (14.0, 22.0), (0.5, 1.0), true));
    let mut down_side = vec![[-400.0, 84.0, 520.0], [-120.0, 52.0, 400.0], [in_x - 10.0, 18.0, 290.0], [in_x, 3.0, 240.0], [in_x, 0.0, 205.0], [in_x, 0.0, lane + 16.0]];
    down_side.extend(arc([in_x - 6.0, lane + 6.0], 6.0, 0.0, -FRAC_PI_2, 0.0));
    down_side.extend([[in_x - 14.0, 0.0, lane], [-far_x, 0.0, lane]]);
    routes.push(Route::new(&down_side, 20.0, 560, (14.0, 22.0), (0.5, 1.0), true));
    // The sky: skyways across each way, each two lanes side by side (the slow one, then the fast), at heights of their own.
    // (Each slot a whole number of them to the hour.)
    for (y, z, east_, slot, slow, fast) in [(42.0f32, 170.0f32, true, (12.0f32, 18.0f32), (26.0f32, 36.0f32), (38.0f32, 52.0f32)), (64.0, 240.0, false, (15.0, 20.0), (28.0, 38.0), (40.0, 56.0)), (96.0, 300.0, true, (16.0, 24.0), (30.0, 40.0), (44.0, 60.0)), (128.0, 360.0, false, (18.0, 25.0), (30.0, 42.0), (46.0, 64.0)), (144.0, 430.0, true, (24.0, 30.0), (34.0, 46.0), (50.0, 70.0))] {
        let (a, b) = if east_ { (-700.0, 700.0) } else { (700.0, -700.0) };
        // The fast lane's on the near side going east, the far side going west: the left of the way it's going.
        let side = if east_ { -8.0 } else { 8.0 };
        routes.push(Route::new(&[[a, y, z], [b, y, z]], slot.0, 560, slow, (0.0, 1.5), false));
        routes.push(Route::new(&[[a, y + 3.0, z + side], [b, y + 3.0, z + side]], slot.1, 480, fast, (0.0, 1.5), false));
    }
    // In from far off, toward us, and banked round at the junction in the air to go off to the right.
    routes.push(Route::new(&[[-90.0, 72.0, 900.0], [-90.0, 80.0, 300.0], [-84.0, 80.0, 240.0], [-78.0, 60.0, 190.0], [-50.0, 53.0, 150.0], [0.0, 52.0, 140.0], [700.0, 54.0, 140.0]], 20.0, 650, (30.0, 40.0), (0.0, 4.0), false));
    // Low and close over the park, across the picture, now and then: one way, and the other.
    routes.push(Route::new(&[[160.0, 26.0, 70.0], [40.0, 15.0, 30.0], [-10.0, 12.0, 18.0], [-60.0, 16.0, 24.0], [-180.0, 30.0, 60.0]], 90.0, 600, (26.0, 34.0), (0.0, 0.0), false));
    routes.push(Route::new(&[[-200.0, 42.0, 120.0], [-60.0, 28.0, 50.0], [0.0, 25.0, 36.0], [60.0, 27.0, 40.0], [200.0, 40.0, 100.0]], 72.0, 600, (24.0, 32.0), (0.0, 0.0), false));
    // The busy sky high over all of it: routes every which way, each straight across, bowed a little, at a height of its own,
    // passing anywhere from close by to far off; each its own slot (a whole number of them to the hour), how often it has a car,
    // how fast they go.
    for k in 0..SWARM {
        let h = |j: i64| (super::super::hash(&[k as i64, j, 404]) % 10_000) as f32 / 10_000.0;
        let y = SWARM_LOW + SWARM_STEP * k as f32;
        let heading = TAU * h(1);
        let (dx, dz) = (heading.cos(), heading.sin());
        let off = (40.0 + 640.0 * h(2) * h(2)) * if h(3) < 0.5 { -1.0 } else { 1.0 };
        let (cx, cz) = (-dz * off, 120.0 + dx * off);
        let bow = (h(4) - 0.5) * 300.0;
        let half = 1100.0;
        let keys = [[cx - dx * half, y, cz - dz * half], [cx - dz * bow, y, cz + dx * bow], [cx + dx * half, y, cz + dz * half]];
        let slot = [12.0, 15.0, 16.0, 18.0, 20.0, 24.0, 25.0, 30.0][(h(5) * 8.0) as usize % 8];
        let slow = 40.0 + 25.0 * h(6);
        routes.push(Route::new(&keys, slot, 620 + (h(7) * 220.0) as u32, (slow, slow + 15.0 + 20.0 * h(8)), (0.0, 1.0), false));
    }
    routes
});

/// A hash of a slot, for dealing it.
fn deal(route: usize, slot: i64, k: i64) -> u32 {
    super::super::hash(&[route as i64, slot, k, 83])
}

/// A car going by: where it is and which way it's going (and how fast it's turning, for its bank), its shape, paint and glow, how
/// high it hovers; whether it's on the road; how far it's gone (for its wheels).
struct Going {
    at: V3,
    way: V3,
    turn: f32,
    speed: f32,
    shape: Shape,
    paint: (Rgb, Rgb),
    glow: Rgb,
    road: bool,
    gone: f32,
}

/// The lesser of `a` and `b`, rounded off where they meet (over about `k`), never more than either: where a car catching up with
/// the one in front eases off to its speed rather than all at once.
fn soft_min(a: f32, b: f32, k: f32) -> f32 {
    a.min(b) - k * (-(a - b).abs() / k).exp().ln_1p()
}

/// The cars on every route at `t` (seconds into the hour).
fn going(t: f32) -> Vec<Going> {
    let mut cars = Vec::new();
    for (r, route) in ROUTES.iter().enumerate() {
        let slots = (3600.0 / route.slot).round() as i64;
        let now = (t / route.slot).floor() as i64;
        let back = (route.long / route.speed.0 / route.slot).ceil() as i64 + 2;
        let gap = if route.road { GAP.0 } else { GAP.1 };
        // How far along the car in front is (each slot's car set off after the last's, so it's the one before it on the lane).
        let mut ahead: Option<f32> = None;
        for n in now - back..=now {
            let k = n.rem_euclid(slots);
            if deal(r, k, 1) % 1000 >= route.some {
                continue;
            }
            let u = |j: i64| (deal(r, k, j) % 1000) as f32 / 1000.0;
            let speed = route.speed.0 + (route.speed.1 - route.speed.0) * u(2);
            let start = n as f32 * route.slot + route.slot * 0.8 * u(3);
            let free = (t - start) * speed;
            let d = ahead.map_or(free, |a| soft_min(free, a - gap, gap * 0.3));
            ahead = Some(d);
            if d < 0.0 || d > route.long {
                continue;
            }
            let (p, way) = route.at(d);
            let (_, ahead) = route.at(d + 8.0);
            let flat = |v: V3| v[2].atan2(v[0]);
            let mut turn = flat(ahead) - flat(way);
            if turn > PI {
                turn -= TAU;
            } else if turn < -PI {
                turn += TAU;
            }
            let hover = route.hover.0 + (route.hover.1 - route.hover.0) * u(4);
            // A little bob as it hovers, of its own.
            let bob = 0.06 * (t * (1.5 + u(5)) + u(6) * TAU).sin();
            // On the road's own lanes (not the side road's, which climbs into the sky), as many on wheels as hover.
            let wheels = r < 7 && deal(r, k, 10).is_multiple_of(2);
            let shape = if wheels { WHEELED[(deal(r, k, 7) % 4) as usize] } else { HOVERS[(deal(r, k, 7) % 3) as usize] };
            let paint = if wheels { wheeled_paint(shape, deal(r, k, 8)) } else { PAINTS[(deal(r, k, 8) % PAINTS.len() as u32) as usize] };
            cars.push(Going {
                at: if wheels { p } else { [p[0], p[1] + hover + bob + if route.road { 0.5 } else { 0.0 }, p[2]] },
                way,
                turn: turn * speed / 8.0,
                speed,
                shape,
                paint,
                glow: GLOWS[(deal(r, k, 9) % 3) as usize],
                road: route.road,
                gone: d,
            });
        }
    }
    cars
}

/// A car on wheels parked at `at` (on the ground there), its nose `yaw` round from +x (as `Xf::ry` turns): the `k`th of the
/// four, in the `paint`th of its paints, its lamps off. For the strip's lots (shops.rs).
pub(super) fn parked(k: usize, paint: u32, at: V3, yaw: f32, out: &mut Mesh) {
    let shape = WHEELED[k % WHEELED.len()];
    let mut m = Vec::new();
    car(shape, wheeled_paint(shape, paint), GLOWS[0], 0.0, false, &mut m);
    put(&m, &Xf::at(at).then(Xf::ry(yaw)), out);
}

/// Where a car is and how it's turned: the way it's going, nosed up or down as it climbs or comes down, and banked into its turns
/// if it hovers (one on wheels leans out of them a little).
fn placed(c: &Going) -> Xf {
    let level = c.way[0].hypot(c.way[2]).max(1e-4);
    let yaw = (-c.way[2]).atan2(c.way[0]);
    let pitch = (c.way[1] / level).atan().clamp(-0.5, 0.5);
    let bank = (c.turn * c.speed / park::FALL).atan().clamp(-0.6, 0.6);
    let bank = if c.shape.wheeled() { -0.06 * bank } else { bank };
    Xf::at(c.at).then(Xf::ry(yaw)).then(Xf::rz(pitch)).then(Xf::rx(-bank))
}

/// The traffic at `t` (seconds into the hour), onto `out`: each car where it is (`placed`), its lamps lit if it's `night`; and
/// under each that hovers on the road, its glow on the ground. Only those `seen` says the camera can see something of (a ball
/// about each); those further from `eye` than `FAR_CAR` onto `dots` instead, lit by day as much as `sunlit`.
pub(super) fn traffic(t: f32, night: bool, sunlit: f32, eye: V3, seen: &dyn Fn(V3, f32) -> bool, out: &mut Mesh, dots: &mut Vec<Dot>) {
    let too_far = FAR_CAR[usize::from(super::super::fine::fine())];
    for c in going(t).into_iter().filter(|c| seen(c.at, 3.0)) {
        if far(c.at, eye) > too_far {
            let col = if night { c.glow } else { c.paint.0.map(|v| (f32::from(v) * sunlit).min(255.0) as u8) };
            // At night its strobe, a white flash about once a second (each car's own beat), as a light going over is seen.
            let strobe = night && (t * 0.85 + (c.speed * 7.31).fract()).fract() < 0.07;
            dots.push((c.at, if strobe { 2.0 } else if night { 1.5 } else { 1.8 }, if strobe { [255, 255, 255] } else { col }));
            continue;
        }
        let mut m = Vec::new();
        car(c.shape, c.paint, c.glow, -c.gone, night, &mut m);
        put(&m, &placed(&c), out);
        if c.road && !c.shape.wheeled() && c.at[1] < 4.0 {
            park::glow(c.at[0], c.at[2], 1.9, 1.1, dim(c.glow), out);
        }
    }
}

/// The head and tail lights of the cars nearest `eye` low enough to light anything (on the road, and coming down onto it), as
/// spots onto `lamps` while there's room: each car's headlights one spot (its two, so far off, as one), its tail lights another;
/// fading out between 160 and 220 m off, so that one going out of reach doesn't go out all at once.
pub(super) fn lights(t: f32, eye: V3, lamps: &mut Lamps) {
    let mut near: Vec<(f32, Going)> = going(t).into_iter().filter(|c| c.at[1] < 12.0).map(|c| (far(c.at, eye), c)).filter(|(d, _)| *d < 220.0).collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (d, c) in near {
        if lamps.n + 2 > SPOTS {
            break;
        }
        let xf = placed(&c);
        let b = c.shape.beams();
        let fade = 1.0 - ((d - 160.0) / 60.0).clamp(0.0, 1.0);
        let (wide, half) = (b.wide.to_radians(), b.wide.to_radians() * 0.5);
        lamps.add(Spot { at: xf.pt(b.at), way: norm(xf.dir([1.0, -0.07, 0.0])), rgb: b.head.map(|v| v * b.bright * fade), reach: b.reach, edge: wide.cos(), full: half.cos(), fall: 3.0 / (b.reach * b.reach) });
        lamps.add(Spot { at: xf.pt(b.back), way: norm(xf.dir([-1.0, -0.45, 0.0])), rgb: [1.0, 0.07, 0.03].map(|v| v * b.tail * 3.0 * fade), reach: 7.0, edge: 65f32.to_radians().cos(), full: 30f32.to_radians().cos(), fall: 0.12 });
    }
}

/// A glow on the dark road: its colour, much darker.
fn dim(c: Rgb) -> Rgb {
    c.map(|v| (u32::from(v) * 2 / 5 + 20) as u8)
}

/// How many cars are going by at `t`: on the road, and in the sky. For the tests, and for looking at.
#[cfg(test)]
pub(super) fn counts(t: f32) -> (usize, usize) {
    let cars = going(t);
    (cars.iter().filter(|c| c.road).count(), cars.iter().filter(|c| !c.road).count())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Never none on the road for long, never a crowd there; the sky busy all the time, but not thick with them; and the hour going
    /// round changes nothing.
    #[test]
    fn the_traffic_comes_and_goes() {
        let (mut road_none, mut sky_few, mut road_most, mut sky_most, mut sky_least) = (0, 0, 0, 0, usize::MAX);
        for i in 0..3600 {
            let (road, sky) = counts(i as f32);
            road_none += usize::from(road == 0);
            sky_few += usize::from(sky < 60);
            road_most = road_most.max(road);
            sky_most = sky_most.max(sky);
            sky_least = sky_least.min(sky);
        }
        assert!(road_none < 60 && road_most <= 30 && sky_few < 60 && sky_least >= 50 && sky_most <= 150, "{road_none} {road_most} {sky_few} {sky_least} {sky_most}");
        let (a, b) = (going(3599.999), going(0.0));
        assert_eq!(a.len(), b.len());
        for (x, y) in a.iter().zip(&b) {
            assert!(far(x.at, y.at) < 0.2, "{:?} {:?}", x.at, y.at);
        }
    }

    /// The cars, for looking at: each shape (the three that hover, then the four on wheels) by day from the front left, by day from
    /// the back right, and at night from the front left with its lamps lit, a column each, into `PMS_SKATE_OUT` as `cars.png`.
    #[test]
    #[ignore = "for looking at"]
    fn car_pictures() {
        use super::super::super::bumps::{Sc, halved};
        use super::super::super::solid::Ctx;
        let Some(out) = std::env::var_os("PMS_SKATE_OUT").map(std::path::PathBuf::from) else { return };
        let (w, h) = (200usize, 120usize);
        let shapes = [Shape::Coupe, Shape::Rocket, Shape::Pod, Shape::Wedge, Shape::Hatch, Shape::Hog, Shape::Slab];
        let mut rows: Vec<Vec<Rgb>> = vec![Vec::new(); 3 * h];
        for (i, &shape) in shapes.iter().enumerate() {
            let paint = if shape.wheeled() { wheeled_paint(shape, 0) } else { PAINTS[i] };
            for (k, (eye, night)) in [([6.0f32, 2.6f32, 5.0f32], false), ([-6.5, 2.4, -4.5], false), ([6.0, 2.6, 5.0], true)].into_iter().enumerate() {
                let sc = Sc::new(w, h);
                let mut fr = sc.frame(|_: usize, _: usize| if night { [8, 10, 18] } else { [70, 76, 90] });
                let mut m = Vec::new();
                car(shape, paint, GLOWS[0], 0.3, night, &mut m);
                let mid = if shape.wheeled() { 0.75 } else { 0.25 };
                fr.draw(&m, &sc.cam(eye, [0.0, mid, 0.0], 42.0), if night { 0.25 } else { 0.55 }, &Ctx::default());
                let px = halved(&fr, &sc).px;
                for y in 0..h {
                    rows[k * h + y].extend_from_slice(&px[y * w..(y + 1) * w]);
                }
            }
        }
        let file = std::fs::File::create(out.join("cars.png")).unwrap();
        let mut e = png::Encoder::new(file, (w * shapes.len()) as u32, (3 * h) as u32);
        e.set_color(png::ColorType::Rgb);
        e.write_header().unwrap().write_image_data(&rows.concat().iter().flatten().copied().collect::<Vec<u8>>()).unwrap();
    }

    /// No two cars in the sky ever come within a car's length or two of each other, every tenth of a second through the hour; nor on
    /// a lane of the road.
    #[test]
    fn nothing_ever_runs_into_anything() {
        let mut closest = (f32::MAX, 0.0f32, [0.0f32; 3], [0.0f32; 3]);
        for i in 0..36000 {
            let t = i as f32 / 10.0;
            let cars = going(t);
            for (a, x) in cars.iter().enumerate() {
                for y in &cars[a + 1..] {
                    // On the road (or coming down onto it), two lanes side by side are three and a half metres apart: only those in one lane
                    // count there.
                    let (d, w) = (sub(y.at, x.at), x.way);
                    let across = (d[0] * w[2] - d[2] * w[0]).abs() / w[0].hypot(w[2]).max(1e-4);
                    if x.at[1] < 6.0 && y.at[1] < 6.0 && across > 1.5 {
                        continue;
                    }
                    let d = far(x.at, y.at);
                    if d < closest.0 {
                        closest = (d, t, x.at, y.at);
                    }
                }
            }
        }
        assert!(closest.0 > 6.0, "{closest:?}");
    }
}
