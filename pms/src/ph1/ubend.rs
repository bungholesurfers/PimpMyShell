//! U-BEND: a techno basement with a steel ceiling, pipes and one bare red bulb, filmed dead straight. It's the cupboard under a kitchen sink, and
//! nobody says so till the last shot, when we've backed out of it and its doors have shut.
//!
//! The bulb's the only lamp there is (`Night`: red; or the spare, which is ultraviolet; or it's Sunday, and a door's been left open). What changes is what
//! hangs round it: a colander, a grater, a lid with the song's name punched in it, a saucepan; and those turn a notch at every snare.
//!
//! Everything's in centimetres here (`at`), since it's a cupboard's: x to the right, y up, z back from its doors. A mouse is 20 tall.

use std::f32::consts::{PI, TAU};

use pms_draw::solid::{Cam, Face, Mat, Mesh, Rgb, Sheet, V3, add, color, dot, mul, sub};

use super::cue::Cue;
use super::live::{self, Camera, Cuts, Dot, Shot, blob, drum, lamp, looks, quad, rod, slab};
use super::look::{CREAM, DYES, HAND, INK, LOUD, cast_for, logo};
use super::moves::{Dancer, Move, dance};
use super::place::{Go, Place, dennis, dot as drummer, walt};
use crate::feed::motion::ease::{chance, lerp, smooth, span};
use crate::feed::motion::ink::{Path, put};
use crate::feed::motion::letters::{Set, word};
use crate::feed::motion::{How, Paint, Stage, light, lit};
use crate::feed::pic::mix;
use crate::feed::shape::{Map, P};
use crate::lang::ph1 as t;
use crate::mice::paws::{self, FIST, paw};
use crate::mice::{Detail, Mouse, Prop, rest};

/// Metres in a centimetre, as the mice have them.
const CM: f32 = 0.055;
/// The cupboard: half as wide, as high, and as deep; how low the sink hangs in it, and where.
const HALF: f32 = 70.0;
const HIGH: f32 = 62.0;
const DEEP: f32 = 90.0;
const SINK: (f32, f32, f32, f32) = (31.0, 48.0, 28.0, 72.0);
/// Where the bulb hangs, and how far out a colander's holes are from it.
const BULB: V3 = [0.0, 34.0, 48.0];
const BOWL: f32 = 13.0;
/// The dish rack's wires, the booth's front, the balcony's height and its edge.
const RACK: f32 = 57.0;
const BALCONY: (f32, f32) = (33.0, -40.0);
/// When each shot ends: from behind the crowd; him at the decks; the floor, looking up; the name; the tins, and faces; and out.
static ENDS: [f32; 5] = [3.8, 7.2, 10.4, 13.4, 16.8];
const NAME: usize = 3;
const OUT: usize = 5;
/// The kitchen, from the doors out.
const PLINTH: f32 = 9.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Night {
    /// By the red bulb.
    Red,
    /// By the spare, which is ultraviolet: bodies are gone, and what's white isn't.
    Spare,
    /// Eleven on a Sunday morning, a door open, and still going.
    Sunday,
}

impl Night {
    /// The bulb's light, and its glass.
    fn lit(self) -> Rgb {
        match self {
            Night::Red => [255, 44, 30],
            Night::Spare => [104, 62, 255],
            Night::Sunday => [255, 96, 84],
        }
    }

    fn glass(self) -> Rgb {
        match self {
            Night::Red => [255, 176, 130],
            Night::Spare => [206, 190, 255],
            Night::Sunday => [255, 170, 160],
        }
    }

    /// How strong it is beside whatever else there is.
    fn much(self) -> f32 {
        match self {
            Night::Red => 1.0,
            Night::Spare => 1.15,
            Night::Sunday => 0.42,
        }
    }
}

/// What's round the bulb.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Rig {
    Bare,
    Colander,
    Grater,
    Lid,
    Pan,
}

pub(super) struct Ubend {
    fixed: Mesh,
    crowd: Vec<Dancer>,
    up: Vec<Dancer>,
    cuts: Cuts,
    written: Option<Sheet>,
    /// The name, as holes in a lid: where each is on the wall.
    holes: Vec<P>,
    /// Which word of it that is, on a set.
    said: Option<usize>,
    /// How far round what's on the bulb has turned: a notch for every snare; when the last fell, and whether it's been let go of since.
    notch: f32,
    snapped: f32,
    ready: bool,
}

pub(super) fn new(small: bool) -> Ubend {
    let mut crowd = Vec::new();
    let mut one = |n: u32, x: f32, z: f32| {
        let mut d = Dancer::new(n + 7100, at(x, 0.0, z), PI);
        d.scale = d.scale.min(1.06);
        d.facing = PI + (chance(n, 71) - 0.5) * 0.4;
        if chance(n, 72) < 0.16 {
            d.props.push([Prop::Glasses, Prop::Cap, Prop::Headphones][(chance(n, 73) * 3.0) as usize % 3]);
        }
        crowd.push(d);
    };
    if small {
        for n in 0..12u32 {
            one(n, (n % 6) as f32 * 11.0 - 27.5 + if n >= 6 { 5.0 } else { 0.0 }, if n < 6 { 22.0 } else { 34.0 });
        }
    } else {
        for n in 0..80u32 {
            let (i, j) = (n % 10, n / 10);
            let (x, z) = ((i as f32 - 4.5) * 9.4 + if j % 2 == 0 { 2.4 } else { -2.4 } + (chance(n, 74) - 0.5) * 3.0, 15.0 + j as f32 * 5.3 + (chance(n, 75) - 0.5) * 2.2);
            // Where we lie on the floor, nobody stands.
            if (x * x + (z - 44.0) * (z - 44.0)) > 70.0 {
                one(n, x, z);
            }
        }
    }
    let up = if small { 0 } else { 12 };
    let up = (0..up).map(|n: u32| Dancer::new(n + 7300, at(-65.0 + (n % 3) as f32 * 9.0, BALCONY.0, 14.0 + (n / 3) as f32 * 15.0 + (chance(n, 76) - 0.5) * 5.0), -PI * 0.62 - 0.5 * chance(n, 77))).collect();
    Ubend { fixed: built(small), crowd, up, cuts: Cuts::new(&ENDS), written: None, holes: Vec::new(), said: None, notch: 0.0, snapped: -9.0, ready: true }
}

/// A place in the cupboard, in the camera's metres.
fn at(x: f32, y: f32, z: f32) -> V3 {
    [x * CM, y * CM, z * CM]
}

/// The same, for a point that has all three.
fn cm(p: V3) -> V3 {
    mul(p, CM)
}

/// A box, in centimetres.
fn case(lo: V3, hi: V3, c: Rgb) -> Mesh {
    slab(cm(lo), cm(hi), color(c))
}

/// Where a ray from `from` lands inside the cupboard, and which way what it lands on faces.
fn lands(from: V3, way: V3) -> (V3, V3) {
    let (lo, hi) = ([-HALF, 0.0, 0.0], [HALF, HIGH, DEEP]);
    let mut best = (f32::MAX, [0.0, 1.0, 0.0]);
    for i in 0..3 {
        if way[i].abs() < 1e-4 {
            continue;
        }
        let far = ((if way[i] > 0.0 { hi[i] } else { lo[i] }) - from[i]) / way[i];
        if far > 0.0 && far < best.0 {
            let mut n = [0.0; 3];
            n[i] = -way[i].signum();
            best = (far, n);
        }
    }
    (add(from, mul(way, best.0.min(400.0))), best.1)
}

/// A flat round of light on a wall: `r` across from its middle.
fn spot_on(p: V3, n: V3, r: f32, c: Rgb, to: &mut Mesh) {
    let u = if n[1].abs() > 0.5 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
    let v = live::unit([n[1] * u[2] - n[2] * u[1], n[2] * u[0] - n[0] * u[2], n[0] * u[1] - n[1] * u[0]]);
    let p = add(p, mul(n, 0.35));
    let edge = |k: usize| {
        let (s, c) = (k as f32 / 6.0 * TAU).sin_cos();
        cm(add(p, add(mul(u, r * c), mul(v, r * s))))
    };
    for k in [0, 3] {
        to.push(quad([edge(k), edge(k + 1), edge(k + 2), edge(k + 3)], n, color(c).unlit()));
    }
}

impl Place for Ubend {
    fn begin(&mut self, _: u32) {
        (self.cuts, self.written, self.said, self.notch, self.snapped, self.ready) = (Cuts::new(&ENDS), None, None, 0.0, -9.0, true);
    }

    fn draw(&mut self, s: &mut Stage, camera: &mut Camera, go: &Go) -> f32 {
        let (cue, small, clock, b) = (go.cue, s.small(), go.clock(), go.beats());
        let night = match go.seed % 6 {
            4 => Night::Spare,
            5 => Night::Sunday,
            _ => Night::Red,
        };
        if self.written.is_none() {
            self.write(go);
        }
        self.cuts.goes(cue.beat, go.at, 4);
        let shot = self.cuts.shot.min(OUT);
        let into = go.at - self.cuts.began;
        // Somebody wants a glass of water: the light goes on in the kitchen, and nobody breathes.
        let hush = go.stopped.filter(|_| go.at > 1.0).map(|s| (smooth(span(s, 0.0, 0.15)), s));
        let still = hush.is_some();
        if cue.snap > 0.6 && self.ready {
            (self.snapped, self.ready) = (go.at, false);
            self.notch += 1.0;
        } else if cue.snap < 0.3 {
            self.ready = true;
        }
        let rig = match shot {
            _ if still => Rig::Pan,
            0 if into < 1.9 => Rig::Bare,
            0 | 2 => Rig::Colander,
            4 if into <= self.cuts.long * 4.0 => Rig::Bare,
            1 | 4 => Rig::Grater,
            NAME => Rig::Lid,
            _ => Rig::Colander,
        };
        // Two pictures to a notch, and it stays there.
        let turned = self.notch - 1.0 + smooth(span(go.at - self.snapped, 0.0, 0.07));
        // The bulb: seven tenths of what it can, and all of it on a kick. Before the first, it's dark.
        let on = if self.cuts.shot == 0 { span(go.at, if cue.kick > 0.5 { 0.0 } else { 0.9 }, 0.05) } else { 1.0 };
        let level = night.much() * on * (0.55 + 0.75 * cue.kick) * (0.6 + 0.4 * go.heat.min(1.0)) * if still { 0.0 } else { 1.0 };
        // It swings, over two beats, as far as the song's loud.
        let swing = (b * PI).sin() * if still { 0.6 } else { 5.0 * go.heat.clamp(0.15, 1.0) };
        let bulb = add(BULB, [swing, 0.02 * swing * swing + if shot == NAME { 9.0 } else { 0.0 }, 0.0]);
        // How far its doors are open: all through, not at all, but for the last shot, as we go out by them.
        let open = if shot < OUT { 0.0 } else { 1.0 - smooth(span(into, 0.9, 1.7)) };
        let (cam, outside) = self.camera(into, shot, small, b, night);
        s.ground(if outside > 0.0 { [8, 11, 20] } else { [5, 4, 5] });
        let half = if shot == 4 && into > self.cuts.long * 4.0 { (b * 2.0).floor() / 2.0 + 0.24 } else { b };
        let mut mice = self.mice(half, clock, go, shot, still, night, small, into);
        // Nobody's in the lens; and those nearest are all there, from whichever side they're seen.
        let tins = shot == 4 && into <= self.cuts.long * 4.0;
        mice.retain(|m| !(tins && m.pose.at[0] > 24.0 * CM && m.pose.at[2] < 55.0 * CM));
        mice.retain(|m| m.detail == Detail::Face || live::length(cam.to(add(m.pose.at, [0.0, 0.6, 0.0]))) > if shot == 2 { 7.0 * CM } else { 13.0 * CM });
        let near = 34.0 * CM;
        for m in &mut mice {
            if m.detail == Detail::Front && live::length(cam.to(m.pose.at)) < near {
                m.detail = Detail::Hero;
            }
        }
        let mut moving = Mesh::new();
        let mut rays = Vec::new();
        if shot != NAME {
            rack(&mut moving);
        }
        self.tins(cue, level, night, &mut moving);
        self.hung(rig, bulb, turned, level, night, &mut moving, &mut rays, small);
        shades(bulb, level, shot, &mice, &mut moving);
        doors(open, still, hush.map_or(0.0, |h| h.0), level, night, small, &mut moving);
        if shot == NAME {
            if small {
                self.word(go.title, into);
            }
            self.name(into, b, night, small, &mut moving);
        }
        if shot == OUT {
            drip(b, &mut moving);
        }
        if night == Night::Spare && shot < OUT {
            taped(&mut moving);
        }
        if night == Night::Sunday && outside > 0.0 {
            // It's morning out there.
            moving.push(quad([at(-60.0, 82.0, 58.4), at(44.0, 82.0, 58.4), at(44.0, 160.0, 58.4), at(-60.0, 160.0, 58.4)], [0.0, 0.0, -1.0], color([172, 212, 240]).unlit()));
        }
        let shown = if shot < OUT { 1.0 } else { smooth(open * 2.0).min(1.0) };
        // The bulb itself, every way at once; but with something on it, only what gets out.
        let tint = night.lit();
        let glare = match rig {
            Rig::Bare => 5.2,
            Rig::Colander => 1.5,
            Rig::Grater => 1.9,
            Rig::Lid => 1.6,
            Rig::Pan => 0.0,
        };
        let mut lamps = Vec::new();
        let card = camera.on_card() && !small;
        for (n, r) in rays.iter().take(if card { 16 } else { 3 }).enumerate() {
            let to = add(bulb, *r);
            lamps.push(lamp(cm(bulb), cm(to), tint, if rig == Rig::Grater { 3.4 } else { 7.5 } * level * shown, if rig == Rig::Grater { 9.0 } else { 4.6 + (n % 3) as f32 * 0.6 }, 7.0));
        }
        let beams = lamps.len().min(12);
        // Without the lamps for all its rays, it's the rounder.
        let glare = if card || rig == Rig::Bare { glare } else { glare * 2.2 };
        let mut round = lamp(cm(bulb), at(0.0, 0.0, 40.0), tint, glare * level * shown, 45.0, 6.6);
        (round.edge, round.full, round.fall) = (-1.02, -1.01, 0.10);
        lamps.push(round);
        if night == Night::Sunday && shot < OUT {
            // What comes in by the door: a slab of it, from its top to its foot.
            for y in [10.0f32, 26.0, 42.0, 54.0] {
                lamps.push(lamp(at(-30.0, y + 34.0, -60.0), at(16.0, y * 0.5 - 4.0, 70.0), [255, 226, 176], 2.0, 5.0, 14.0));
            }
        }
        if outside > 0.0 {
            // The Moon, by the window over the sink; and what comes out from under the doors.
            let (moon, floor) = if night == Night::Sunday { ([255, 240, 206], 5.6) } else { ([120, 156, 236], 3.4) };
            lamps.push(lamp(at(-130.0, 190.0, -260.0), at(0.0, 30.0, 0.0), moon, floor * 0.42 * outside, 46.0, 34.0));
            let leak = (1.0 - open) * level;
            for x in [-44.0f32, 0.0, 44.0] {
                lamps.push(lamp(at(x, 1.5, -1.0), at(x * 1.1, 0.0, -20.0), tint, 5.0 * leak, 70.0, 2.6));
            }
        }
        if let Some((k, _)) = hush && shot < OUT {
            // The kitchen's light, round the doors.
            lamps.push(lamp(at(0.0, 3.0, 1.0), at(0.0, 0.0, 40.0), [236, 244, 255], 1.6 * k, 75.0, 4.0));
        }
        let dim = |a: f32, b: f32, c: f32| [a, b, c];
        let around = match (night, outside > 0.5) {
            (Night::Sunday, false) => [dim(0.20, 0.17, 0.14), dim(0.13, 0.12, 0.11), dim(0.18, 0.16, 0.13), dim(0.15, 0.12, 0.10), dim(0.22, 0.20, 0.17), dim(0.10, 0.09, 0.09)],
            (Night::Sunday, true) => [dim(0.80, 0.75, 0.66), dim(0.66, 0.63, 0.60), dim(0.98, 0.92, 0.80), dim(0.44, 0.40, 0.36), dim(0.72, 0.69, 0.63), dim(0.92, 0.87, 0.78)],
            (_, true) => [dim(0.13, 0.17, 0.27), dim(0.10, 0.13, 0.22), dim(0.17, 0.21, 0.33), dim(0.05, 0.06, 0.11), dim(0.11, 0.14, 0.23), dim(0.15, 0.19, 0.31)],
            (Night::Spare, _) => [dim(0.022, 0.014, 0.055); 6],
            _ => [dim(0.040, 0.013, 0.016); 6],
        };
        let front = match night {
            _ if outside > 0.5 => [0.05, 0.06, 0.09],
            Night::Spare => [0.50 * on, 0.62 * on, 0.72 * on],
            Night::Sunday => [0.10, 0.08, 0.07],
            // A little of the bulb comes back off the doors.
            Night::Red => [0.20 * level, 0.024 * level, 0.022 * level],
        };
        let mut dots = if outside > 0.5 || small { Vec::new() } else { dust(clock, bulb, tint, level, (night == Night::Spare).then_some(go.at - self.snapped)) };
        if night == Night::Spare && shot < OUT && !still {
            // By that bulb, a crowd's what's white about it: mittens. They're drawn just this side of the hands they're on.
            let o = cam.to([0.0; 3])[2];
            let toward = mul([cam.to([1.0, 0.0, 0.0])[2] - o, cam.to([0.0, 1.0, 0.0])[2] - o, cam.to([0.0, 0.0, 1.0])[2] - o], -0.10);
            for m in mice.iter().filter(|m| m.pose.bend < 0.4 && live::length(cam.to(m.pose.at)) > 1.5) {
                let (sn, cs) = m.pose.facing.sin_cos();
                for (side, (hand, _)) in m.pose.arms.iter().enumerate() {
                    let p = mul(add([0.22 - 0.44 * side as f32, 0.60, 0.0], *hand), m.pose.scale);
                    dots.push(Dot { at: add(add(m.pose.at, toward), [p[0] * cs + p[2] * sn, p[1] * m.pose.squash + m.pose.hop, p[2] * cs - p[0] * sn]), r: 0.075 * m.pose.scale, c: mix([20, 20, 60], [214, 244, 255], (0.4 + 0.6 * level).min(1.0)) });
                }
            }
        }
        let filmed = Shot {
            cam,
            fixed: &self.fixed,
            moving,
            mice,
            around,
            sun: None,
            front,
            floor: None,
            shadow: (outside > 0.5 && !small).then_some(([12, 16, 28], &|_: V3| 0.0)),
            lamps,
            beams: if outside > 0.5 { 0 } else { beams },
            haze: match rig {
                Rig::Grater => 0.020,
                Rig::Lid => 0.012,
                _ => 0.034,
            },
            fog: (outside < 0.5 && !small).then_some(if night == Night::Sunday { (0.030, [70, 58, 48]) } else { (0.055, mix([10, 6, 8], tint, 0.10 * level.min(1.2))) }),
            screens: [self.written.as_ref(), None],
            dots,
        };
        camera.film(s, &filmed);
        self.air(s, &filmed, bulb, rig, turned, level * shown, night, still);
        if outside > 0.0 {
            moonlit(s, &filmed.cam, outside * if night == Night::Sunday { 1.7 } else { 1.0 }, night);
        }
        if outside > 0.5 && !still {
            leaks(s, &filmed.cam, (1.0 - open) * level, night);
        }
        if let Some((k, since)) = hush {
            self.hushed(s, &filmed, k, since, shot);
        }
        s.develop();
        s.corners(if outside > 0.5 { 0.24 } else { 0.40 });
        // The kitchen by moonlight's what it's all for.
        if shot == OUT { smooth(span(into, 1.4, 0.2)) } else { 0.0 }
    }
}

impl Ubend {
    /// Where it's seen from; and whether that's from the kitchen.
    fn camera(&self, into: f32, shot: usize, small: bool, b: f32, night: Night) -> (Cam, f32) {
        let k = into / (self.cuts.long * 8.0).max(2.0);
        let cam = match shot {
            0 if small => looks(at(2.0, 19.0, 2.0), at(0.0, 27.0, 60.0), 58.0),
            0 => looks(at(6.0, if night == Night::Spare { 27.0 } else { 22.0 }, 3.0 + 7.0 * k), at(1.0, 30.0, 66.0), 58.0),
            1 => {
                let x = lerp(-13.0, 13.0, smooth(k));
                looks(at(x, 19.4, 47.0), at(x * 0.10, 19.8, 76.0), if small { 40.0 } else { 36.0 })
            }
            2 => looks(at(0.0, 2.6, 43.6), at(0.0, 40.0, 44.6), 80.0).rolled(0.16 * k - 0.08),
            NAME if small => looks(at(0.0, 36.0, 34.0), at(0.0, 36.4, 90.0), 50.0),
            NAME => looks(at(0.0, 30.0, 20.0 + 4.0 * k), at(0.0, 34.5, 90.0), 50.0),
            4 if into > self.cuts.long * 4.0 => {
                // Round to who's dancing: a face, then the one beside it, half a beat each.
                let n = ((b * 0.5).floor() as i32).rem_euclid(2) as f32;
                looks(at(11.0 - 5.0 * n, 17.5, 50.0), at(6.5 - 12.0 * n, 15.6, 36.0), 40.0).rolled(0.05 - 0.10 * n)
            }
            4 => looks(at(24.0 + 6.0 * k, 13.0, 26.0 + 8.0 * k), at(62.0, 16.5, 57.0), 50.0),
            _ => {
                let out = smooth(span(into, 0.0, 3.6));
                let z = lerp(6.0, -146.0, out);
                let cam = looks(at(lerp(4.0, -11.0, out), lerp(22.0, 84.0, out), z), at(0.0, lerp(28.0, 43.0, out), lerp(70.0, 0.0, smooth(span(into, 0.4, 1.8)))), lerp(56.0, if small { 44.0 } else { 52.0 }, out));
                return (cam, span(-z, -1.0, 10.0));
            }
        };
        (cam, 0.0)
    }

    #[allow(clippy::too_many_arguments)]
    fn mice(&self, b: f32, clock: f32, go: &Go, shot: usize, still: bool, night: Night, small: bool, into: f32) -> Vec<Mouse> {
        let mut out = Vec::new();
        let quiet = go.cue.loud < 0.05 && !still;
        // Nobody moves while the kitchen light's on: they've turned round to look at it.
        let hold = |m: &mut Mouse| {
            m.pose = rest(m.pose.at, 0.0);
            m.pose.ears = 1.0;
        };
        let dark = |m: &mut Mouse| {
            if night == Night::Spare {
                m.fur = [13, 10, 24];
            }
        };
        if shot < OUT || into < 2.6 {
            for (n, d) in self.crowd.iter().chain(&self.up).enumerate() {
                // By the spare bulb hands are all there is to see, so they're up.
                let kind = if night == Night::Spare { 0.45 + 0.42 * chance(n as u32, 78) } else { chance(n as u32, 78) };
                let mv = if quiet { Move::Stand } else if kind < 0.60 { Move::Bob } else if kind < 0.82 { Move::Fists } else if kind < 0.87 { Move::Pogo } else if kind < 0.90 { Move::Popcorn } else { Move::Sway };
                let mut m = d.moved(mv, b, clock, if n < 24 { Detail::Hero } else { Detail::Front });
                if mv == Move::Sway {
                    m.pose.blink = 1.0;
                }
                if night == Night::Spare && n % 3 == 0 && !quiet {
                    let sway = 0.12 * (b * PI + n as f32).sin();
                    paws::arms_of(&mut m.pose, [paw([0.16 + sway, 0.36, -0.04], [1.0, 0.0, 0.0], paws::STOP), paw([0.16 - sway, 0.36, -0.04], [1.0, 0.0, 0.0], paws::STOP)]);
                }
                m.pose.scale = d.scale * if mv == Move::Pogo { 0.96 } else { 1.0 };
                // Half of them at the front, when it's faces we've come for.
                if shot == 4 && self.cuts.long * 4.0 < into && d.at[2] < 40.0 * CM && d.at[2] > 24.0 * CM {
                    m.detail = Detail::Face;
                    m.props.push(Prop::Lids(34));
                }
                if night == Night::Sunday && n % 3 != 0 && n > 11 {
                    // A Sunday's crowd is a third of a Saturday's.
                    continue;
                }
                if still {
                    hold(&mut m);
                }
                dark(&mut m);
                out.push(m);
            }
            // Him at the decks. He never looks up; every fourth bar he has a fist in the air for three beats, and brings it down on a key.
            let mut q = rest(at(0.0, 3.4, 76.5), 0.0);
            dance(&mut q, if quiet { Move::Stand } else { Move::Bob }, b, 0.55);
            q.nod = 0.34 - 0.12 * go.cue.kick;
            let bar = b.rem_euclid(16.0) - 12.0;
            let up = if quiet { 0.0 } else { smooth(span(bar, 0.0, 0.3)) * (1.0 - smooth(span(bar, 3.0, 0.12))) };
            let key = paw([0.12, 0.42, -0.30], [0.6, -1.0, 0.0], FIST);
            paws::arms_of(&mut q, [key.toward(paws::UP, up), paw([0.18, 0.44 + 0.02 * (b * TAU).sin(), -0.30], [0.6, -1.0, 0.0], paws::OPEN)]);
            q.ears = 0.8;
            let mut dj = Mouse { pose: q, fur: [92, 88, 92], detail: Detail::Face, props: vec![Prop::Headphones, Prop::Lids(38), Prop::Cheeks(20)] };
            if still {
                dj.pose.nod = 0.0;
            }
            dark(&mut dj);
            out.push(dj);
            if !small {
                // Dennis has found the speaker. All of his head's in it.
                let mut d = dennis(at(58.0, 0.0, 56.0), PI).moved(Move::Stand, b, clock, Detail::Hero);
                d.pose.scale = 0.94;
                d.pose.bend = 0.62;
                d.pose.tail = if go.cue.kick > 0.35 { 0.0 } else { 0.9 * (b * TAU).sin() };
                d.pose.squash = 1.0 - 0.05 * go.cue.kick;
                paws::arms_of(&mut d.pose, [paw([0.30, 0.72, -0.24], [1.0, 0.0, 0.0], paws::STOP), paw([0.30, 0.72, -0.24], [1.0, 0.0, 0.0], paws::STOP)]);
                dark(&mut d);
                out.push(d);
            }
        }
        if shot == OUT {
            // On the door: a big one in a jacket. And a queue, that isn't moving.
            let door = |x: f32, z: f32, scale: f32, fur: Rgb, facing: f32, props: Vec<Prop>| {
                let mut q = rest(at(x, 0.0, z), facing);
                q.scale = scale;
                Mouse { pose: q, fur, detail: Detail::Hero, props }
            };
            let mut boss = door(17.0, -8.0, 1.34, [74, 68, 72], 0.0, vec![Prop::Jacket, Prop::Glasses]);
            paws::arms_of(&mut boss.pose, [paws::CROSS, paws::CROSS]);
            boss.pose.yaw = 0.35 * (clock * 0.7).sin();
            out.push(boss);
            let line: [(Dancer, f32); 3] = [(Dancer::new(7401, at(29.0, 0.0, -9.0), PI * 0.5), 0.3), (drummer(at(37.5, 0.0, -9.6), PI * 0.5), 0.5), (walt(at(48.0, 0.0, -9.0), PI * 0.5), 0.0)];
            for (d, heart) in line.into_iter().chain([(Dancer::new(7402, at(60.0, 0.0, -10.0), PI * 0.5), 0.35), (Dancer::new(7404, at(70.0, 0.0, -9.0), PI * 0.55), 0.25)]) {
                let mut m = d.moved(Move::Stand, b, clock, Detail::Hero);
                // They can hear it from here.
                m.pose.nod = 0.16 * heart * go.cue.kick;
                m.pose.squash = 1.0 - 0.05 * heart * go.cue.kick;
                m.pose.yaw = 0.3 * (clock * 0.4 + d.blink).sin();
                out.push(m);
            }
        }
        out
    }

    /// The speakers: food tins on their sides, their lids still on by a hinge, and each column's flapping as one of the song's bands does.
    fn tins(&self, cue: &Cue, level: f32, night: Night, to: &mut Mesh) {
        let bright = mix([120, 116, 112], night.lit(), 0.25);
        for (i, (foot, way)) in columns().enumerate() {
            let band = cue.bands[(i * 2 + 1).min(cue.bands.len() - 1)];
            let side = [way[2], 0.0, -way[0]];
            for j in 0..4 {
                let mid = add(foot, [0.0, 4.6 + 9.2 * j as f32, 0.0]);
                let open = (1.25 * band * (0.75 + 0.35 * chance(i as u32 * 4 + j, 79))).min(1.3);
                let (sn, cs) = open.sin_cos();
                // From its hinge at the top, out and up.
                let hinge = add(add(mid, [0.0, 4.4, 0.0]), mul(way, 0.3));
                let p = |k: usize| {
                    let (a, b) = (k as f32 / 8.0 * TAU).sin_cos();
                    let (x, down) = (4.4 * a, 4.4 - 4.4 * b);
                    cm(add(hinge, add(mul(side, x), add([0.0, -down * cs, 0.0], mul(way, down * sn)))))
                };
                let out_way = add(mul(way, cs), [0.0, sn, 0.0]);
                for (n, c) in [(out_way, bright), (mul(out_way, -1.0), mix(bright, night.lit(), 0.6 * level.min(1.0)))] {
                    to.push(quad([p(0), p(1), p(2), p(3)], n, color(c)));
                    to.push(quad([p(3), p(4), p(5), p(6)], n, color(c)));
                    to.push(quad([p(6), p(7), p(0), p(3)], n, color(c)));
                }
            }
        }
    }

    /// The bulb on its cord, what's round it, and the ways its light gets out of that (`rays`, each a way from it).
    #[allow(clippy::too_many_arguments)]
    fn hung(&self, rig: Rig, bulb: V3, turned: f32, level: f32, night: Night, to: &mut Mesh, rays: &mut Vec<V3>, small: bool) {
        let top = [BULB[0], SINK.1, BULB[2]];
        let glass = mix(mix([60, 20, 20], night.lit(), level.min(1.0)), night.glass(), (0.25 + 0.6 * level).min(1.0));
        let steel = [54, 54, 58];
        to.extend(rod(cm(top), cm(add(bulb, [0.0, 4.6, 0.0])), 0.35 * CM, color([22, 20, 22])));
        to.extend(drum(cm(add(bulb, [0.0, 2.4, 0.0])), 1.3 * CM, 2.4 * CM, 8, color([30, 26, 28]), color([30, 26, 28])));
        if matches!(rig, Rig::Bare | Rig::Lid) {
            let ball = blob(cm(bulb), [3.0 * CM, 3.2 * CM, 3.0 * CM], if small { 6 } else { 10 }, glass);
            to.extend(ball.into_iter().map(|f| Face { mat: color(glass).unlit(), ..f }));
        }
        if night == Night::Spare && rig != Rig::Lid {
            // The red one, that's gone, on its own bit of cord.
            to.extend(rod(at(-9.0, SINK.1, 48.0), at(-9.0, 40.0, 48.0), 0.3 * CM, color([22, 20, 22])));
            to.extend(blob(at(-9.0, 37.0, 48.0), [2.8 * CM; 3], 8, [96, 22, 24]));
        }
        match rig {
            Rig::Bare => {}
            Rig::Colander => {
                let hot = mix(night.lit(), night.glass(), (0.35 + 0.5 * level).min(1.0));
                let point = |down: f32, round: f32, r: f32| -> V3 {
                    let ((sd, cd), (sa, ca)) = (down.sin_cos(), round.sin_cos());
                    add(bulb, [r * sd * sa, -r * cd, r * sd * ca])
                };
                let n = if small { 8 } else { 14 };
                for j in 0..5 {
                    for i in 0..n {
                        let (a, b) = (i as f32 / n as f32 * TAU, (i + 1) as f32 / n as f32 * TAU);
                        let (d, e) = (j as f32 / 5.0 * PI * 0.5, (j + 1) as f32 / 5.0 * PI * 0.5);
                        let pts = [point(d, a, BOWL), point(d, b, BOWL), point(e, b, BOWL), point(e, a, BOWL)];
                        to.push(quad(pts.map(cm), sub(point((d + e) / 2.0, (a + b) / 2.0, 1.0), bulb), color(steel).bent([TAU / n as f32, PI / 10.0])));
                    }
                }
                // Its rim, its two handles, and the ropes it's hung by.
                for side in [-1.0f32, 1.0] {
                    let h = add(bulb, [side * (BOWL + 0.5), 0.0, 0.0]);
                    to.extend(case(add(h, [-1.6, -0.5, -3.4]), add(h, [1.6 + side, 0.5, 3.4]), steel));
                    to.extend(rod(cm(h), at(side * 15.0, SINK.1, BULB[2]), 0.22 * CM, color([92, 78, 60])));
                }
                for (ring, (down, many)) in [(0.20f32, 4u32), (0.48, 9), (0.76, 13), (1.04, 16), (1.30, 16)].into_iter().enumerate() {
                    for i in 0..many {
                        let a = (i as f32 + 0.5 * (ring % 2) as f32) / many as f32 * TAU + turned * 0.196;
                        let way = live::unit(sub(point(down, a, 1.0), bulb));
                        let hole = add(bulb, mul(way, BOWL + 0.1));
                        spot_facing(hole, way, 0.75, hot, to);
                        // Where it lands: a round of light, longer the more it's aslant.
                        if !small || i % 3 == 0 {
                            let (p, n) = lands(bulb, way);
                            if n[2] >= -0.5 {
                                spot_on(p, n, 1.5 + 0.012 * live::length(sub(p, bulb)), mix([16, 8, 10], night.lit(), (0.75 * level).min(1.0)), to);
                            }
                        }
                        rays.push(way);
                    }
                }
                // The ones that light the crowd first, and not all on one side.
                let n = rays.len();
                let mut all: Vec<V3> = (0..n).map(|i| rays[(i * 11 + 3) % n]).collect();
                std::mem::swap(rays, &mut all);
            }
            Rig::Grater => {
                let a = turned * PI / 4.0;
                let (sn, cs) = a.sin_cos();
                let turn = |x: f32, y: f32, z: f32| add(bulb, [x * cs + z * sn, y, z * cs - x * sn]);
                let hot = mix(night.lit(), night.glass(), (0.2 + 0.5 * level).min(1.0));
                for side in 0..4 {
                    let (s2, c2) = (side as f32 * PI / 2.0).sin_cos();
                    let on = |x: f32, y: f32, out: f32| turn(x * c2 + out * s2, y, out * c2 - x * s2);
                    let way = sub(on(0.0, 0.0, 1.0), bulb);
                    // A plate of it, wider at the foot; its slots, a row at a time; and what comes out of each.
                    to.push(quad([on(-6.6, -11.0, 6.6), on(6.6, -11.0, 6.6), on(4.6, 9.0, 4.6), on(-4.6, 9.0, 4.6)].map(cm), way, color([70, 70, 74])));
                    for (row, y) in [-8.6f32, -5.4, -2.2, 1.0].into_iter().enumerate() {
                        let out = 5.85 - 0.1 * y;
                        for i in 0..4 {
                            let x = (i as f32 - 1.5) * 2.5 + if row % 2 == 0 { 0.4 } else { -0.4 };
                            to.push(quad([on(x - 0.95, y - 0.42, out), on(x + 0.95, y - 0.42, out), on(x + 0.95, y + 0.42, out - 0.05), on(x - 0.95, y + 0.42, out - 0.05)].map(cm), way, color(hot).unlit()));
                        }
                        // The line it draws where it lands.
                        let mut last: Option<(V3, V3)> = None;
                        for i in 0..=8 {
                            let x = lerp(-5.2, 5.2, i as f32 / 8.0);
                            let (p, n) = lands(bulb, live::unit(sub(on(x, y * 0.55, out), bulb)));
                            if let Some((q, m)) = last && m == n && n[2] >= -0.5 {
                                let up = if n[1].abs() > 0.5 { live::unit([p[2] - q[2], 0.0, q[0] - p[0]]) } else { [0.0, 1.0, 0.0] };
                                let (p, q) = (add(p, mul(n, 0.3)), add(q, mul(n, 0.3)));
                                to.push(quad([sub(p, mul(up, 0.55)), add(p, mul(up, 0.55)), add(q, mul(up, 0.55)), sub(q, mul(up, 0.55))].map(cm), n, color(mix([16, 8, 10], night.lit(), (0.62 * level).min(1.0))).unlit()));
                            }
                            last = Some((p, n));
                        }
                    }
                    for x in [-3.4f32, 0.0, 3.4] {
                        rays.push(live::unit(sub(on(x, -4.4, 6.2), bulb)));
                    }
                }
                to.extend(rod(cm(add(bulb, [0.0, 9.0, 0.0])), at(0.0, SINK.1, BULB[2]), 1.0 * CM, color([24, 22, 24])));
            }
            // It hangs behind the bulb, over the top of the picture: what's seen of it's the name.
            Rig::Lid => {}
            Rig::Pan => {
                let (r, foot) = (10.0, add(bulb, [0.0, -9.0, 0.0]));
                to.extend(drum(cm(foot), r * CM, 13.0 * CM, if small { 8 } else { 14 }, color([40, 40, 44]), color([30, 30, 34])));
                to.extend(rod(cm(add(foot, [r, 10.0, 0.0])), cm(add(foot, [r + 16.0, 12.0, 0.0])), 0.8 * CM, color([20, 20, 22])));
            }
        }
    }

    /// A set hasn't the room for all of a name: a word of it at a time, then.
    fn word(&mut self, title: &str, into: f32) {
        let words = title.split_whitespace().count().max(1);
        let n = ((into / (self.cuts.long * 1.5).max(0.4)) as usize).min(words - 1);
        if self.said != Some(n) {
            self.holes = punched(title.split_whitespace().nth(n).unwrap_or(title));
            self.said = Some(n);
        }
    }

    /// The song's name, in dots of light on the wall, from the left over a beat.
    fn name(&self, into: f32, b: f32, night: Night, small: bool, to: &mut Mesh) {
        let c = if night == Night::Spare { [200, 240, 255] } else { [255, 138, 92] };
        let come = if small { 1.0 } else { span(into, 0.08, self.cuts.long.max(0.3)) };
        for (n, (x, y)) in self.holes.iter().enumerate() {
            let k = (x + 38.0) / 76.0;
            if k > come {
                continue;
            }
            // One's hotter for a moment as it lands; and they shiver, as light through a tin that's swinging does.
            let hot = 1.0 - span(come - k, 0.0, 0.22);
            let (dx, dy) = (0.16 * (b * PI).sin(), 0.10 * (b * TAU + n as f32).sin());
            spot_on([x + dx, y + dy, DEEP], [0.0, 0.0, -1.0], if small { 0.62 } else { 0.36 + 0.10 * hot }, mix(c, [255, 250, 240], 0.75 * hot), to);
        }
    }

    /// What there is in the air, over the picture: the bulb's halo, and the thin light from everything that's on it.
    #[allow(clippy::too_many_arguments)]
    fn air(&self, s: &mut Stage, shot: &Shot, bulb: V3, rig: Rig, turned: f32, level: f32, night: Night, still: bool) {
        let c = night.lit();
        if let Some((p, m)) = live::onto(&shot.cam, s, cm(bulb)) && !still && level > 0.0 {
            let m = m * CM;
            let k = if rig == Rig::Bare { 1.0 } else { 0.45 };
            s.glow.spot(p, (m * 9.0).clamp(10.0, 190.0), light(c, 0.62 * level * k));
            s.glow.spot(p, (m * 4.2).clamp(5.0, 90.0), light(night.glass(), 0.60 * level * k));
        }
        if s.small() {
            return;
        }
        match rig {
            Rig::Colander => {
                for (i, l) in shot.lamps.iter().skip(shot.beams).take(4).enumerate() {
                    let way = l.way;
                    let (p, _) = lands(bulb, way);
                    ray(s, &shot.cam, add(bulb, mul(way, BOWL)), p, (0.5, 1.2), c, (0.16 + 0.04 * (i % 2) as f32) * level);
                }
            }
            Rig::Grater => {
                // Sheets of it: from each row of slots to the line they draw.
                for side in 0..4 {
                    for (row, y) in [-8.6f32, -5.4, -2.2, 1.0].into_iter().enumerate() {
                        let a = turned * PI / 4.0 + side as f32 * PI / 2.0;
                        let way = |x: f32| {
                            let (sn, cs) = (a + x).sin_cos();
                            live::unit([sn, y * 0.55 / 6.0, cs])
                        };
                        let from = live::onto(&shot.cam, s, cm(bulb));
                        let ends: Vec<Option<P>> = (0..=6).map(|i| live::onto(&shot.cam, s, cm(lands(bulb, way(lerp(-0.72, 0.72, i as f32 / 6.0))).0)).map(|(p, _)| p)).collect();
                        let Some((from, _)) = from else { continue };
                        for two in ends.windows(2) {
                            if let [Some(p), Some(q)] = two {
                                let far = ((p.0 - from.0).hypot(p.1 - from.1)).max(1.0);
                                let k = 0.105 * level * if row % 2 == 0 { 1.0 } else { 0.7 };
                                s.fill(&Path::of(vec![from, *p, *q]), &Map::ID, Paint::Round(from, far, &[(0.0, scaled(c, k * 1.6)), (0.3, scaled(c, k)), (1.0, scaled(c, k * 0.4))]).how(How::Add));
                            }
                        }
                    }
                }
            }
            Rig::Lid => {
                for (n, (x, y)) in self.holes.iter().enumerate() {
                    if n % 9 == 0 && self.cuts.beats > 0 {
                        ray(s, &shot.cam, bulb, [*x, *y, DEEP], (0.2, 0.5), if night == Night::Spare { [150, 170, 255] } else { [255, 90, 60] }, 0.085 * level);
                    }
                }
            }
            _ => {}
        }
    }

    /// With the kitchen light on: a white line all round the doors, somebody's feet going by it, and ninety pairs of eyes.
    fn hushed(&self, s: &mut Stage, shot: &Shot, k: f32, since: f32, which: usize) {
        let small = s.small();
        if which == OUT {
            return;
        }
        for m in &shot.mice {
            let up = m.pose.scale;
            let shut = m.pose.blink > 0.5 || (since * 0.4 + m.pose.at[0]).fract() < 0.05;
            for side in [-1.0f32, 1.0] {
                let (sn, cs) = m.pose.facing.sin_cos();
                let (x, y, z) = (side * 0.085 * up, 0.80 * up, -0.17 * up);
                if let Some((p, d)) = live::onto(&shot.cam, s, add(m.pose.at, [x * cs + z * sn, y, z * cs - x * sn])) && !shut {
                    let r = (d * 0.030 * up).clamp(1.3, 9.0);
                    s.fill(&Path::circle(p, if small { 5.0 } else { r }), &Map::ID, Paint::Flat([232, 240, 252]).much(k));
                }
            }
        }
        s.glow.spot((s.wide() / 2.0, 470.0), 200.0, light([210, 226, 255], 0.10 * k));
    }

    /// What's written on things, once for a song: the bottle's label, who it's by on a strip of tape, the shelf's sticker, and the name cast
    /// in the pipe; and the song's name as holes in a lid.
    fn write(&mut self, go: &Go) {
        let mut s = Stage::new(SHEET.0, SHEET.1);
        s.ground([232, 236, 234]);
        let r = |r: [u16; 4]| r.map(f32::from);
        // The bottle's: what the channel isn't.
        let [x, y, w, h] = r(ON_BOTTLE);
        s.fill(&Path::rect(x, y, w, h * 0.62), &Map::ID, DYES[5]);
        s.fill(&Path::rect(x, y + h * 0.62, w, h * 0.10), &Map::ID, DYES[1]);
        let ph = word(&LOUD, "pH", 0.0);
        s.say(&ph, (x + w / 2.0, y + 26.0), 44.0, Set::Middle, CREAM);
        s.say(&word(&LOUD, "14", 0.0), (x + w / 2.0, y + 92.0), 92.0, Set::Middle, CREAM);
        for i in 0..5 {
            s.fill(&Path::rect(x + 16.0, y + h * 0.77 + i as f32 * 12.0, w - 32.0 - (i % 3) as f32 * 14.0, 4.0), &Map::ID, [120, 130, 140]);
        }
        // The tape along the rack: whose it is, in marker.
        let [x, y, w, h] = r(ON_TAPE);
        s.fill(&Path::rect(x, y, w, h), &Map::ID, [232, 220, 184]);
        for i in 0..14 {
            s.fill(&Path::rect(x + w * (i as f32 + chance(i, 80)) / 14.0, y, 1.4, h), &Map::ID, [218, 204, 164]);
        }
        let who = if go.artist.trim().is_empty() { go.title } else { go.artist };
        let l = word(cast_for(who, &HAND), who, 0.02);
        let cap = (h * 0.56).min((w - 24.0) / l.wide.max(0.1));
        s.say(&l, (x + w / 2.0, y + h / 2.0 - cap / 2.0), cap, Set::Middle, INK);
        // The shelf's sticker, and the pipe's own name.
        let [x, y, w, h] = r(ON_SHELF);
        s.fill(&Path::rect(x, y, w, h), &Map::ID, DYES[2]);
        let l = word(cast_for(t::MAX_WEIGHT.t(), &LOUD), t::MAX_WEIGHT.t(), 0.04);
        let cap = (h * 0.62).min((w - 16.0) / l.wide.max(0.1));
        s.say(&l, (x + w / 2.0, y + h / 2.0 - cap / 2.0), cap, Set::Middle, INK);
        let [x, y, w, h] = r(ON_STAMP);
        s.fill(&Path::rect(x, y, w, h), &Map::ID, [185, 180, 170]);
        s.fill(&logo().all, &put(x + 10.0, y + 8.0, h * 0.62, 0.0), [120, 116, 108]);
        self.written = Some(live::screen(&s));
        self.holes = punched(go.title);
    }
}

/// `c`, as light `k` as strong.
fn scaled(c: Rgb, k: f32) -> Rgb {
    c.map(|v| (f32::from(v) * k.clamp(0.0, 1.0)) as u8)
}

/// A hole with light behind it, `r` across from its middle, facing `way`.
fn spot_facing(p: V3, way: V3, r: f32, c: Rgb, to: &mut Mesh) {
    let u = live::unit(if way[1].abs() > 0.92 { [1.0, 0.0, 0.0] } else { [way[2], 0.0, -way[0]] });
    let v = [way[1] * u[2] - way[2] * u[1], way[2] * u[0] - way[0] * u[2], way[0] * u[1] - way[1] * u[0]];
    let e = |x: f32, y: f32| cm(add(p, add(mul(u, x * r), mul(v, y * r))));
    to.push(quad([e(-1.0, 0.0), e(0.0, -1.0), e(1.0, 0.0), e(0.0, 1.0)], way, color(c).unlit()));
}

/// Thin light from `a` to `b` (centimetres), as wide as `wide` says at each end, as light on the picture.
fn ray(s: &mut Stage, cam: &Cam, a: V3, b: V3, wide: (f32, f32), c: Rgb, k: f32) {
    let Some((p, m)) = live::onto(cam, s, cm(a)) else { return };
    // As much of it as is in front of us.
    let mut to = None;
    for i in 0..6 {
        to = live::onto(cam, s, cm(add(a, mul(sub(b, a), 1.0 - i as f32 * 0.17))));
        if to.is_some() {
            break;
        }
    }
    let Some((q, n)) = to else { return };
    let (dx, dy) = (q.0 - p.0, q.1 - p.1);
    let long = dx.hypot(dy).max(1.0);
    let (nx, ny) = (-dy / long, dx / long);
    let (w0, w1) = ((wide.0 * m * CM).clamp(0.4, 8.0), (wide.1 * n * CM).clamp(0.6, 26.0));
    // Brighter toward its middle: a wide one, a narrower, and a thread.
    for (wide, k) in [(1.0, k * 0.34), (0.62, k * 0.36), (0.26, k * 0.5)] {
        let (w0, w1) = (w0 * wide, w1 * wide);
        let path = Path::of(vec![(p.0 + nx * w0, p.1 + ny * w0), (q.0 + nx * w1, q.1 + ny * w1), (q.0 - nx * w1, q.1 - ny * w1), (p.0 - nx * w0, p.1 - ny * w0)]);
        s.fill(&path, &Map::ID, Paint::Along(p, q, &[(0.0, scaled(c, k * 2.0)), (0.35, scaled(c, k)), (1.0, scaled(c, k * 0.35))]).how(How::Add));
    }
}

/// The song's name as holes: where each lands on the wall, in centimetres. On one line, or two, or as much of it as goes on three.
fn punched(title: &str) -> Vec<P> {
    const ACROSS: usize = 72;
    const DOWN: usize = 24;
    let title = title.trim().to_uppercase();
    let n = title.chars().count();
    let lines = if n <= 10 { vec![title] } else if n <= 28 { live::split(&title, n / 2 + 2, 2) } else { live::split(&title, 14, 3) };
    let mut s = Stage::new(ACROSS * 2, DOWN * 2);
    let (wide, k) = (s.wide(), 480.0 / lines.len().max(1) as f32);
    for (i, l) in lines.iter().enumerate() {
        let w = word(cast_for(l, &super::look::LABEL), l, 0.06);
        let cap = (k * 0.78).min((wide - 20.0) / w.wide.max(0.1));
        s.say(&w, (wide / 2.0, k * (i as f32 + 0.5) - cap / 2.0), cap, Set::Middle, [255, 255, 255]);
    }
    let px = s.pixels();
    let mut out = Vec::new();
    for y in 0..DOWN {
        for x in 0..ACROSS {
            let sum: u32 = [(0, 0), (1, 0), (0, 1), (1, 1)].iter().map(|(i, j)| u32::from(px[((y * 2 + j) * s.w + x * 2 + i) * 4])).sum();
            if sum > 520 {
                out.push(((x as f32 + 0.5 - ACROSS as f32 / 2.0) * 1.0, 47.6 - y as f32 * 0.95));
            }
        }
    }
    out
}

/// The sheet everything's written on, and where on it each thing is.
const SHEET: (usize, usize) = (640, 480);
const ON_BOTTLE: [u16; 4] = [0, 0, 170, 330];
const ON_TAPE: [u16; 4] = [180, 0, 460, 52];
const ON_SHELF: [u16; 4] = [180, 60, 230, 44];
const ON_STAMP: [u16; 4] = [420, 60, 220, 70];

/// Where each column of tins stands, and the way their mouths look: three along each side wall, and one at the back on each side.
fn columns() -> impl Iterator<Item = (V3, V3)> {
    let wall = |side: f32, z: f32| ([side * 69.0, 0.0, z], [-side, 0.0, 0.0]);
    let back = |x: f32| ([x, 0.0, 63.0], [0.0, 0.0, -1.0]);
    [wall(-1.0, 34.0), wall(-1.0, 44.0), wall(-1.0, 54.0), back(-58.0), back(58.0), wall(1.0, 54.0), wall(1.0, 44.0), wall(1.0, 34.0)].into_iter()
}

/// The dish rack in front of the decks: wires on end, and who it's by along the top of them.
fn rack(to: &mut Mesh) {
    let wire = color([150, 150, 154]);
    for i in 0..11 {
        let x = (i as f32 - 5.0) * 4.6;
        to.extend(rod(at(x, 0.0, RACK), at(x, 38.0, RACK), 0.26 * CM, wire));
    }
    for y in [12.6f32, 38.0] {
        to.extend(rod(at(-24.0, y, RACK), at(24.0, y, RACK), 0.36 * CM, wire));
    }
    let [x, y, w, h] = ON_TAPE;
    to.push(quad([at(-19.0, 35.7, RACK - 0.8), at(19.0, 35.9, RACK - 0.8), at(19.0, 40.2, RACK - 0.8), at(-19.0, 40.0, RACK - 0.8)], [0.0, 0.0, -1.0], color([232, 220, 184]).shows(0, [x, y, w, h], false)));
}

/// Shadows, thrown from the bulb: the rack's and his on the wall behind him, and everybody's away from it on the floor.
fn shades(bulb: V3, level: f32, shot: usize, mice: &[Mouse], to: &mut Mesh) {
    if level < 0.05 || shot >= OUT {
        return;
    }
    let black = color([9, 5, 6]);
    let wall = |p: V3| {
        let k = (DEEP - 0.5 - bulb[2]) / (p[2] - bulb[2]).max(1.0);
        let q = add(bulb, mul(sub(p, bulb), k));
        at(q[0].clamp(-HALF, HALF), q[1].clamp(0.0, HIGH), DEEP - 0.5)
    };
    if shot != NAME {
        for i in 0..11 {
            let x = (i as f32 - 5.0) * 4.6;
            to.push(quad([wall([x - 0.3, 2.0, RACK]), wall([x + 0.3, 2.0, RACK]), wall([x + 0.3, 38.0, RACK]), wall([x - 0.3, 38.0, RACK])], [0.0, 0.0, -1.0], black));
        }
    }
    // Him: a round head, two ears and his shoulders.
    let him = [0.0, 0.0, 76.5];
    for (x, y, r) in [(0.0f32, 19.0f32, 3.7f32), (-3.9, 23.0, 2.1), (3.9, 23.0, 2.1), (0.0, 12.0, 4.4)] {
        let p = |k: usize| {
            let (s, c) = (k as f32 / 8.0 * TAU).sin_cos();
            wall(add(him, [x + r * s, y + r * c, 0.0]))
        };
        for k in [0, 2, 4, 6] {
            to.push(quad([wall(add(him, [x, y, 0.0])), p(k), p(k + 1), p(k + 2)], [0.0, 0.0, -1.0], black));
        }
    }
    for m in mice {
        let foot = mul(m.pose.at, 1.0 / CM);
        if foot[1] > 1.0 || foot[2] > 60.0 {
            continue;
        }
        let away = sub([foot[0], 0.0, foot[2]], [bulb[0], 0.0, bulb[2]]);
        let far = live::length(away).max(1.0);
        let (way, long) = (mul(away, 1.0 / far), (far * 0.9).min(20.0) + 3.0);
        let side = [way[2] * 3.4, 0.0, -way[0] * 3.4];
        let on = |p: V3| at(p[0].clamp(-HALF, HALF), 0.25, p[2].clamp(0.5, DEEP));
        let (a, b) = (sub(foot, mul(way, 2.0)), add(foot, mul(way, long)));
        to.push(quad([on(add(a, side)), on(sub(a, side)), on(sub(b, mul(side, 1.3))), on(add(b, mul(side, 1.3)))], [0.0, 1.0, 0.0], black));
    }
}

/// The doors, as far open as `open` says, and what's to be seen round them: from inside, the kitchen's light; from outside, ours.
#[allow(clippy::too_many_arguments)]
fn doors(open: f32, still: bool, white: f32, level: f32, night: Night, small: bool, to: &mut Mesh) {
    let swing = open * 1.95;
    for side in [-1.0f32, 1.0] {
        let ajar = if night == Night::Sunday && side < 0.0 && open < 0.01 { 0.42 } else { swing };
        let (sn, cs) = ajar.sin_cos();
        // From its hinge, at the side, across to the middle, and outward.
        let p = |along: f32, y: f32, thick: f32| at(side * (HALF - along * cs - thick * sn), y, -along * sn - 0.4 + thick * cs - 1.8);
        let (long, foot, top) = (HALF - 0.45, PLINTH - 7.0, HIGH - 0.8);
        let (outer, inner) = ([92, 108, 136], [120, 116, 108]);
        let n = [side * -sn, 0.0, -cs];
        to.push(quad([p(0.0, foot, 0.0), p(long, foot, 0.0), p(long, top, 0.0), p(0.0, top, 0.0)], n, color(outer)));
        to.push(quad([p(0.0, foot, 1.8), p(long, foot, 1.8), p(long, top, 1.8), p(0.0, top, 1.8)], mul(n, -1.0), color(inner)));
        to.push(quad([p(long, foot, 0.0), p(long, foot, 1.8), p(long, top, 1.8), p(long, top, 0.0)], [side * -cs, 0.0, -sn], color(outer)));
        // A panel's edge, and a handle.
        for (a, b, c, d) in [(8.0, 12.0, long - 8.0, 13.2), (8.0, top - 9.2, long - 8.0, top - 8.0), (8.0, 12.0, 9.2, top - 8.0), (long - 9.2, 12.0, long - 8.0, top - 8.0)] {
            to.push(quad([p(a, b, -0.2), p(c, b, -0.2), p(c, d, -0.2), p(a, d, -0.2)], n, color([66, 80, 106])));
        }
        to.extend(rod(p(long - 4.6, 34.0, -1.6), p(long - 4.6, 46.0, -1.6), 0.6 * CM, color([176, 184, 200])));
    }
    if open > 0.02 {
        return;
    }
    // Light where the doors don't quite meet: between them, along their feet, and round the rest of them more thinly.
    let (c, z, much) = if still && white > 0.0 { ([244, 248, 255], 0.6, white) } else { (night.lit(), -2.7, (0.35 + 0.65 * level).min(1.0)) };
    let c = mix([14, 8, 12], mix(c, night.glass(), 0.25 * level.min(1.0)), much);
    let n = [0.0, 0.0, if z > 0.0 { 1.0 } else { -1.0 }];
    if z > 0.0 && !still {
        return;
    }
    // As thick as a set can show, for a set.
    let more = if small { 0.9 } else { 0.0 };
    let mut line = |a: P, b: P| {
        let (dx, dy) = if b.0 - a.0 > b.1 - a.1 { (0.0, more) } else { (more, 0.0) };
        to.push(quad([at(a.0 - dx, a.1 - dy, z), at(b.0 + dx, a.1 - dy, z), at(b.0 + dx, b.1 + dy, z), at(a.0 - dx, b.1 + dy, z)], n, color(c).unlit()));
    };
    line((-0.45, 1.6), (0.45, HIGH - 1.0));
    line((-HALF, 0.9), (HALF, 1.9));
    line((-HALF, HIGH - 1.0), (HALF, HIGH - 0.55));
    line((-HALF - 0.1, 1.6), (-HALF + 0.35, HIGH - 1.0));
    line((HALF - 0.35, 1.6), (HALF + 0.1, HIGH - 1.0));
}

/// The glow of those lines, from the kitchen.
fn leaks(s: &mut Stage, cam: &Cam, k: f32, night: Night) {
    if k <= 0.02 {
        return;
    }
    let c = light(night.lit(), 0.20 * k);
    let mut spots = Vec::new();
    for i in 0..=8 {
        let u = i as f32 / 8.0;
        spots.push(([0.0, lerp(2.0, HIGH - 2.0, u), -2.7], 7.0));
        spots.push(([lerp(-HALF, HALF, u), 1.0, -3.0], 9.0));
    }
    for (p, r) in spots {
        if let Some((q, m)) = live::onto(cam, s, cm(p)) {
            s.glow.spot(q, (m * CM * r).max(4.0), c);
        }
    }
}

/// The window over the sink, as it lies on the floor: two panes of it, longer than they're wide.
fn moonlit(s: &mut Stage, cam: &Cam, k: f32, night: Night) {
    let c = if night == Night::Sunday { [110, 98, 70] } else { [58, 82, 140] };
    for (a, b) in [(-46.0f32, -10.0), (-6.0, 30.0)] {
        let corners = [(a, -20.0), (b, -20.0), (b + 18.0, -84.0), (a + 18.0, -84.0)].map(|(x, z)| live::onto(cam, s, at(x, 0.0, z)).map(|p| p.0));
        if let [Some(p), Some(q), Some(r), Some(t)] = corners {
            s.fill(&Path::of(vec![p, q, r, t]), &Map::ID, Paint::Flat(scaled(c, k)).how(How::Add));
        }
    }
}

/// By the spare bulb the pipes have stripes on, in tape that nobody'd noticed.
fn taped(to: &mut Mesh) {
    const NEON: [Rgb; 3] = [[68, 214, 44], [255, 233, 0], [255, 62, 181]];
    let mut ring = |p: V3, r: f32, c: Rgb| to.extend(drum(cm(p), r * CM, 1.5 * CM, 10, color(c).unlit(), color(c).unlit()));
    for i in 0..4 {
        ring([27.0, 44.0 - 3.6 * i as f32, 62.0], 3.3, NEON[i % 3]);
    }
    for (n, x) in [-56.0f32, -48.0].into_iter().enumerate() {
        for i in 0..5 {
            ring([x, 57.0 - 4.4 * i as f32, 86.0], 1.2, NEON[(i + n) % 3]);
        }
    }
}

/// The tap drips on the one.
fn drip(b: f32, to: &mut Mesh) {
    let k = b.rem_euclid(4.0);
    if k < 0.5 {
        let y = 83.0 - 60.0 * k * k;
        to.extend(blob(at(0.0, y.max(66.0), 27.0), [0.7 * CM, 1.1 * CM, 0.7 * CM], 6, [210, 224, 255]));
    }
}

/// What hangs in the light round the bulb.
///
/// By the spare bulb, there's washing powder on the floor: a puff of it at every snare (`since`, the last).
fn dust(clock: f32, bulb: V3, c: Rgb, level: f32, since: Option<f32>) -> Vec<Dot> {
    let puffs = since.filter(|s| *s < 1.4).into_iter().flat_map(|s| {
        (0..160u32).map(move |i| {
            let (a, r) = (TAU * chance(i, 98), (2.0 + 26.0 * chance(i, 99)) * (1.0 - (-3.0 * s).exp()));
            let at = [r * a.sin() * 1.6, 1.0 + 26.0 * chance(i, 100) * (1.0 - (-4.0 * s).exp()) - 6.0 * s * s, 40.0 + r * a.cos()];
            Dot { at: cm(at), r: 0.010, c: mix([190, 226, 255], [30, 22, 80], (s / 1.4).min(1.0)) }
        })
    });
    let hung = (0..90u32)
        .map(|i| {
            let (x, z) = ((chance(i, 91) - 0.5) * 110.0, 12.0 + 74.0 * chance(i, 92));
            let y = (chance(i, 93) * 46.0 + clock * (0.4 + chance(i, 94))).rem_euclid(46.0) + 1.0;
            let p = [x + 3.0 * (clock * 0.3 + i as f32).sin(), y, z];
            let near = 1.0 - (live::length(sub(p, bulb)) / 60.0).min(1.0);
            Dot { at: cm(p), r: 0.004, c: mix([12, 6, 8], c, (near * near * level * 0.9).min(1.0)) }
        });
    hung.chain(puffs).collect()
}

/// All that stays where it is: the cupboard, and the kitchen it's in.
fn built(small: bool) -> Mesh {
    let mut out = Mesh::new();
    let chip = [150, 118, 82];
    let white = [196, 190, 178];
    let plaster = [168, 159, 146];
    let face = |a: V3, b: V3, c: V3, d: V3, n: V3, m: Mat| quad([cm(a), cm(b), cm(c), cm(d)], n, m);
    // The cupboard's own walls. Its back one's bare plaster, with a patch where somebody's been at the pipes.
    let (w, h, d) = (HALF, HIGH, DEEP);
    out.push(face([-w, 0.0, 0.0], [w, 0.0, 0.0], [w, 0.0, d], [-w, 0.0, d], [0.0, 1.0, 0.0], color(chip)));
    out.push(face([-w, 0.0, d], [w, 0.0, d], [w, h, d], [-w, h, d], [0.0, 0.0, -1.0], color(plaster)));
    for side in [-1.0f32, 1.0] {
        out.push(face([side * w, 0.0, 0.0], [side * w, 0.0, d], [side * w, h, d], [side * w, h, 0.0], [-side, 0.0, 0.0], color(white)));
    }
    out.push(face([-w, h, 0.0], [w, h, 0.0], [w, h, d], [-w, h, d], [0.0, -1.0, 0.0], color(chip)));
    out.push(face([20.0, 14.0, d - 0.2], [46.0, 16.0, d - 0.2], [44.0, 40.0, d - 0.2], [23.0, 37.0, d - 0.2], [0.0, 0.0, -1.0], color([126, 110, 96])));
    // The sink, from underneath.
    let steel = [128, 130, 136];
    out.extend(case([-SINK.0, SINK.1, SINK.2], [SINK.0, h - 0.1, SINK.3], steel));
    for i in 0..4 {
        let x = -24.0 + i as f32 * 16.0;
        out.extend(case([x - 0.5, SINK.1 - 0.5, SINK.2 + 3.0], [x + 0.5, SINK.1, SINK.3 - 3.0], [104, 106, 112]));
    }
    let n = if small { 6 } else { 12 };
    out.extend(drum(at(27.0, SINK.1 - 2.0, 62.0), 4.6 * CM, 2.0 * CM, n, color([150, 152, 158]), color(steel)));
    // Its waste: down, round the bend, and off into the wall.
    let pipe = [185, 180, 170];
    let bend: Vec<V3> = {
        let mut run = vec![[27.0, SINK.1 - 1.0, 62.0], [27.0, 30.0, 62.0]];
        run.extend((0..=6).map(|i| {
            let (s, c) = (i as f32 / 6.0 * PI).sin_cos();
            [34.0 - 7.0 * c, 28.0 - 7.0 * s, 62.0 + 6.0 * i as f32 / 6.0]
        }));
        run.extend([[41.0, 32.0, 69.0], [41.5, 35.0, 74.0], [41.5, 36.0, d]]);
        run
    };
    for two in bend.windows(2) {
        tube(two[0], two[1], 3.0, n, pipe, &mut out);
    }
    for (p, r) in [([27.0, 31.0, 62.0], 3.9f32), ([41.0, 31.0, 68.6], 3.9)] {
        out.extend(drum(cm(p), r * CM, 3.0 * CM, n, color([150, 146, 138]), color([150, 146, 138])));
    }
    // Two feeds for the taps, and a wheel on each.
    for (x, c) in [(-56.0f32, DYES[5]), (-48.0, DYES[0])] {
        tube([x, 0.0, 86.0], [x, h, 86.0], 0.9, 8, [206, 116, 66], &mut out);
        out.extend(wheel([x, 41.0, 84.0], 3.4, c));
    }
    // The bottle: as far from pH 1 as there is.
    let bottle = [232, 236, 234];
    out.extend(case([-51.0, 0.0, 70.0], [-35.0, 32.0, 80.0], bottle));
    out.extend(drum(at(-43.0, 32.0, 75.0), 3.4 * CM, 7.0 * CM, 10, color(DYES[1]), color(DYES[1])));
    let shows = |r: [u16; 4]| color([255, 255, 255]).shows(0, r, false);
    out.push(face([-50.0, 3.0, 69.8], [-36.0, 3.0, 69.8], [-36.0, 30.5, 69.8], [-50.0, 30.5, 69.8], [0.0, 0.0, -1.0], shows(ON_BOTTLE)));
    // The booth: a bread tin upside down, two jar lids, and a remote for a mixer.
    out.extend(case([-24.0, 0.0, 61.0], [24.0, 12.0, 73.0], [70, 66, 64]));
    for x in [-15.0f32, 15.0] {
        out.extend(drum(at(x, 12.0, 67.0), 5.2 * CM, 1.1 * CM, n, color([170, 128, 50]), color([206, 160, 74])));
        out.extend(drum(at(x, 13.1, 67.0), 1.6 * CM, 0.3 * CM, 8, color(CREAM), color(CREAM)));
    }
    out.extend(case([-6.5, 12.0, 63.0], [6.5, 13.6, 71.0], [30, 30, 34]));
    for (i, c) in DYES.into_iter().enumerate() {
        let (x, z) = (-4.8 + (i % 4) as f32 * 3.2, if i < 4 { 65.2 } else { 68.4 });
        out.push(face([x - 0.9, 13.8, z - 0.9], [x + 0.9, 13.8, z - 0.9], [x + 0.9, 13.8, z + 0.9], [x - 0.9, 13.8, z + 0.9], [0.0, 1.0, 0.0], color(lit(c, 0.2))));
    }
    // What he stands on.
    out.extend(case([-9.0, 0.0, 73.0], [9.0, 3.4, 82.0], [188, 160, 116]));
    // The tins.
    let papers = [[206, 60, 48], [236, 214, 150], [70, 128, 96], [226, 226, 220], [58, 92, 160]];
    for (i, (foot, way)) in columns().enumerate() {
        for j in 0..4 {
            let mid = add(foot, [0.0, 4.6 + 9.2 * j as f32, 0.0]);
            let back = sub(mid, mul(way, 11.0));
            let n = if small { 6 } else { 10 };
            tube(mid, back, 4.5, n, papers[(i * 3 + j) % 5], &mut out);
            // Its lip, and the dark in it.
            let side = [way[2], 0.0, -way[0]];
            let p = |k: usize, r: f32, out: f32| {
                let (s, c) = (k as f32 / n as f32 * TAU).sin_cos();
                cm(add(add(mid, mul(way, out)), add(mul(side, r * s), [0.0, r * c, 0.0])))
            };
            for k in 0..n {
                out.push(quad([p(k, 4.6, 0.1), p(k + 1, 4.6, 0.1), p(k + 1, 3.9, 0.1), p(k, 3.9, 0.1)], way, color([190, 186, 178])));
            }
            for k in (0..n).step_by(2) {
                out.push(quad([cm(add(mid, mul(way, -0.4))), p(k, 4.0, -0.4), p(k + 1, 4.0, -0.4), p(k + 2, 4.0, -0.4)], way, color([16, 14, 16])));
            }
        }
    }
    // The balcony, and what it says it'll bear.
    out.extend(case([-w, BALCONY.0 - 2.0, 8.0], [BALCONY.1, BALCONY.0, 82.0], [158, 124, 84]));
    out.push(face([-62.0, BALCONY.0 - 2.6, 7.8], [-48.0, BALCONY.0 - 2.6, 7.8], [-48.0, BALCONY.0 - 0.1, 7.8], [-62.0, BALCONY.0 - 0.1, 7.8], [0.0, 0.0, -1.0], shows(ON_SHELF)));
    if !small {
        out.extend(kitchen());
    } else {
        out.extend(kitchen().into_iter().filter(|f| f.mat.lit));
    }
    out
}

/// A pipe from `a` to `b` (centimetres), `r` across from its middle.
fn tube(a: V3, b: V3, r: f32, n: usize, c: Rgb, to: &mut Mesh) {
    let along = live::unit(sub(b, a));
    let side = live::unit(if along[1].abs() > 0.9 { [1.0, 0.0, 0.0] } else { [along[2], 0.0, -along[0]] });
    let side = live::unit(sub(side, mul(along, dot(side, along))));
    let up = [along[1] * side[2] - along[2] * side[1], along[2] * side[0] - along[0] * side[2], along[0] * side[1] - along[1] * side[0]];
    // A little past each end, so that a bend closes.
    let (a, b) = (sub(a, mul(along, r * 0.12)), add(b, mul(along, r * 0.12)));
    let ring = |p: V3, k: usize| {
        let (s, c) = (k as f32 / n as f32 * TAU).sin_cos();
        (cm(add(p, add(mul(side, r * s), mul(up, r * c)))), add(mul(side, s), mul(up, c)))
    };
    for k in 0..n {
        let ((p, m), (q, l)) = (ring(a, k), ring(a, k + 1));
        to.push(quad([p, q, ring(b, k + 1).0, ring(b, k).0], add(m, l), color(c).bent([TAU / n as f32, 0.0])));
    }
}

/// A valve's wheel, facing us: its rim, and two bars across it.
fn wheel(mid: V3, r: f32, c: Rgb) -> Mesh {
    let mut out = Mesh::new();
    let p = |k: usize, r: f32| {
        let (s, c) = (k as f32 / 10.0 * TAU).sin_cos();
        cm(add(mid, [r * s, r * c, 0.0]))
    };
    for k in 0..10 {
        out.push(quad([p(k, r), p(k + 1, r), p(k + 1, r * 0.72), p(k, r * 0.72)], [0.0, 0.0, -1.0], color(c)));
    }
    for (x, y) in [(1.0f32, 0.0f32), (0.0, 1.0)] {
        out.extend(case(sub(mid, [r * 0.8 * x + 0.4, r * 0.8 * y + 0.4, 0.0]), add(mid, [r * 0.8 * x + 0.4, r * 0.8 * y + 0.4, 0.5]), c));
    }
    out
}

/// The kitchen, spotless: what's either side of the cupboard and over it, and the floor.
fn kitchen() -> Mesh {
    let mut out = Mesh::new();
    let (door, frame, top) = ([92, 108, 136], [70, 84, 110], [150, 158, 176]);
    let face = |a: V3, b: V3, c: V3, d: V3, n: V3, m: Mat| quad([cm(a), cm(b), cm(c), cm(d)], n, m);
    for i in 0..18 {
        for j in 0..10 {
            let (x, z) = (-180.0 + i as f32 * 20.0, -4.0 - j as f32 * 20.0);
            out.push(face([x, 0.0, z], [x + 20.0, 0.0, z], [x + 20.0, 0.0, z - 20.0], [x, 0.0, z - 20.0], [0.0, 1.0, 0.0], color(if (i + j) % 2 == 0 { [70, 80, 100] } else { [128, 140, 164] })));
        }
    }
    // The foot of the units, set back a little; and theirs either side: a machine for washing, and drawers.
    for (a, b) in [(-180.0f32, -HALF - 1.0), (HALF + 1.0, 180.0)] {
        out.extend(case([a, 0.0, 2.0], [b, PLINTH - 2.0, 6.0], frame));
        out.extend(case([a, PLINTH - 2.0, 0.0], [b, HIGH, 60.0], frame));
    }
    out.extend(case([-HALF - 1.0, 0.0, -0.6], [-HALF, HIGH, 2.0], frame));
    out.extend(case([HALF, 0.0, -0.6], [HALF + 1.0, HIGH, 2.0], frame));
    let white = [204, 210, 222];
    out.extend(case([-138.0, 1.5, -2.4], [-76.0, HIGH - 1.0, 0.0], white));
    for (r, z, c) in [(20.0f32, -3.0f32, [120, 130, 150]), (16.0, -3.4, [34, 42, 60])] {
        let p = |k: usize| {
            let (s, co) = (k as f32 / 16.0 * TAU).sin_cos();
            at(-107.0 + r * s, 27.0 + r * co, z)
        };
        for k in (0..16).step_by(2) {
            out.push(quad([at(-107.0, 27.0, z), p(k), p(k + 1), p(k + 2)], [0.0, 0.0, -1.0], color(c)));
        }
    }
    out.extend(case([-134.0, 52.0, -2.8], [-112.0, 58.0, -2.4], [170, 178, 194]));
    out.extend(drum(at(-84.0, 55.0, -3.2), 2.6 * CM, 0.8 * CM, 8, color([150, 158, 176]), color([150, 158, 176])));
    for i in 0..3 {
        let y = PLINTH + i as f32 * 17.6;
        out.extend(case([76.0, y, -1.8], [138.0, y + 16.6, 0.0], door));
        out.extend(rod(at(98.0, y + 11.0, -3.4), at(116.0, y + 11.0, -3.4), 0.6 * CM, color([176, 184, 200])));
    }
    for (a, b) in [(-180.0f32, -142.0f32), (142.0, 180.0)] {
        out.extend(case([a, PLINTH - 2.0, -1.8], [b, HIGH - 1.0, 0.0], door));
    }
    // The worktop, the wall over it, and the tap.
    out.extend(case([-180.0, HIGH, -4.0], [180.0, HIGH + 4.0, 60.0], top));
    out.push(face([-180.0, HIGH, 60.0], [180.0, HIGH, 60.0], [180.0, 170.0, 60.0], [-180.0, 170.0, 60.0], [0.0, 0.0, -1.0], color([96, 108, 132])));
    let chrome = [198, 206, 222];
    tube([0.0, HIGH + 4.0, 52.0], [0.0, 88.0, 52.0], 1.5, 8, chrome, &mut out);
    for i in 0..6 {
        let p = |k: usize| {
            let (s, c) = (k as f32 / 6.0 * PI).sin_cos();
            [0.0, 88.0 + 9.0 * s, 39.5 + 12.5 * c]
        };
        tube(p(i), p(i + 1), 1.5, 8, chrome, &mut out);
    }
    tube([0.0, 88.0, 27.0], [0.0, 84.0, 27.0], 1.5, 8, chrome, &mut out);
    for (x, c) in [(-9.0f32, DYES[5]), (9.0, DYES[0])] {
        out.extend(drum(at(x, HIGH + 4.0, 52.0), 2.4 * CM, 6.0 * CM, 8, color(chrome), color(c)));
    }
    // The window over it all, and the Moon.
    out.push(face([-60.0, 82.0, 59.0], [44.0, 82.0, 59.0], [44.0, 160.0, 59.0], [-60.0, 160.0, 59.0], [0.0, 0.0, -1.0], color([34, 48, 92]).unlit()));
    for i in 0..14u32 {
        let (x, y) = (-56.0 + 96.0 * chance(i, 95), 86.0 + 40.0 * chance(i, 96));
        out.push(face([x, y, 58.6], [x + 0.7, y, 58.6], [x + 0.7, y + 0.7, 58.6], [x, y + 0.7, 58.6], [0.0, 0.0, -1.0], color([190, 206, 240]).unlit()));
    }
    out.extend(case([-64.0, 78.0, 54.0], [48.0, 82.0, 60.0], [190, 198, 216]));
    for x in [-61.0f32, -9.5, 44.0] {
        out.extend(case([x, 82.0, 57.0], [x + 3.0, 160.0, 59.0], [150, 158, 178]));
    }
    // What's by it: the washing-up liquid, a plant that's managing, and a mug.
    out.extend(case([-24.0, HIGH + 4.0, 48.0], [-17.0, HIGH + 20.0, 53.0], DYES[3]));
    out.extend(drum(at(-20.5, HIGH + 20.0, 50.5), 1.8 * CM, 3.4 * CM, 6, color(CREAM), color(CREAM)));
    out.extend(drum(at(34.0, 82.0, 55.0), 5.0 * CM, 8.0 * CM, 8, color([176, 92, 60]), color([70, 48, 36])));
    for i in 0..5 {
        let (a, l) = (i as f32 * 1.3 - 2.6, 12.0 + 4.0 * chance(i as u32, 97));
        let (sn, cs) = (a * 0.42).sin_cos();
        let (tip, mid) = ([34.0 + l * sn * 1.3, 90.0 + l * cs, 55.0], [34.0 + l * 0.5 * sn, 90.0 + l * 0.62 * cs, 55.0]);
        out.push(face([33.6, 90.0, 54.6], sub(mid, [1.7, 0.0, 0.0]), tip, add(mid, [1.7, 0.0, 0.0]), [0.0, 0.0, -1.0], color([72, 132, 84])));
    }
    out.extend(drum(at(60.0, HIGH + 4.0, 30.0), 4.4 * CM, 9.0 * CM, 10, color(DYES[0]), color([60, 40, 36])));
    out
}
