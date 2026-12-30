//! The country hall: the biggest dance floor in the county, and it's the inside of a guitar. Its roof's the guitar's top, its daylight comes
//! in by the soundhole, the song's label is glued to its floor, and everybody dances in lines round that.
//!
//! The one who's singing on its stage is playing that guitar. The last shot goes out through the soundhole, between the strings, and there's
//! the singer, the stage, the hall; and that's the first shot. A guitar's inside is a hundred times as big as the guitar, so out there it's
//! the same hall seen from as much nearer, and nothing's built twice.
//!
//! It's one of three nights, by the song: Saturday, by neon; Sunday morning, with the Sun in; or it's raining, and it leaks.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use pms_draw::solid::{Cam, Mesh, Rgb, Sheet, V3, add, color, cross, dot, mul, sub};

use super::live::{self, Camera, Cuts, Shot, blob, lamp, looks, neon, quad, rod, slab};
use super::look::{CREAM, HAND, INK, LABEL, SCRIPT, cast_for, logo};
use super::moves::{Dancer, Move, dance};
use super::cue::Cue;
use super::place::{Go, Place};
use crate::feed::motion::ease::{chance, lerp, smooth, span};
use crate::feed::motion::ink::{Path, put};
use crate::feed::motion::letters::{Set, word};
use crate::feed::motion::{Stage, light, lit};
use crate::feed::pic::mix;
use crate::feed::shape::{Map, P};
use crate::lang::ph1 as t;
use crate::mice::paws::{self, DOWNISH, FIST, paw};
use crate::mice::{Detail, Mouse, Prop, rest};

const SPRUCE: Rgb = [226, 176, 104];
const ROSEWOOD: Rgb = [112, 54, 36];
const MAHOGANY: Rgb = [138, 70, 42];
const LINING: Rgb = [206, 158, 92];
const EBONY: Rgb = [44, 32, 32];
const PAPER: Rgb = [244, 234, 208];
const BRASS: Rgb = [222, 176, 82];
/// The hand's, that plays it.
const GLOVE: Rgb = [226, 208, 186];
/// The guitar's inside: how high; the soundhole, over the middle of the label; and how thick its top is.
const HIGH: f32 = 14.0;
const HOLE: (f32, f32) = (0.0, 9.0);
const ROUND: f32 = 6.2;
const THICK: f32 = 0.4;
/// The stage's top, and where it begins.
const DECK: f32 = 1.3;
const EDGE: f32 = 17.0;
/// Its bridge's place, and its neck's end.
const BRIDGE: f32 = -10.0;
const NECK_END: f32 = 74.0;
/// How far apart the strings are at the hole.
const APART: f32 = 1.55;
/// The label.
const LABEL_AT: [f32; 4] = [-7.5, 4.0, 7.5, 14.0];
/// How big the singer is, and the guitar to the one we're in.
const STAR: f32 = 1.7;
const SMALL: f32 = 0.0098 * STAR;
/// When each shot ends, in seconds.
static ENDS: [f32; 6] = [4.0, 7.0, 10.0, 14.0, 17.0, 99.0];
/// How high over the top we are as the inside gives way to the outside.
const OUT: f32 = 9.0;
/// What's written: the label, the board over the stage, and the inside of a small guitar.
const SHEET: (usize, usize) = (640, 480);
const ON_LABEL: [u16; 4] = [0, 0, 480, 320];
const ON_BOARD: [u16; 4] = [0, 322, 480, 124];
const ON_HOLE: [u16; 4] = [482, 0, 156, 156];
const ON_CHAIR: [u16; 4] = [482, 160, 156, 60];
/// Whose chair it is, before the stage: where it stands. Nobody's ever in it.
const CHAIR: V3 = [2.55, 0.0, 15.1];
/// The floor's wood: the same as the roof's, and worn.
const BOARDS: Rgb = [172, 124, 78];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Night {
    Saturday,
    Sunday,
    Rain,
}

impl Night {
    /// What everybody wears: hat and shirt.
    fn dress(self) -> (u8, u8) {
        match self {
            Night::Saturday => (0, 0),
            Night::Sunday => (4, 1),
            Night::Rain => (5, 2),
        }
    }

    fn day(self) -> Rgb {
        match self {
            Night::Saturday => [255, 218, 160],
            Night::Sunday => [255, 250, 232],
            Night::Rain => [128, 168, 210],
        }
    }
}

pub(super) struct Soundhole {
    fixed: Mesh,
    /// The guitar from outside: as it's seen from near, and from across the hall.
    guitar: Mesh,
    plain: Mesh,
    dancers: Vec<Dancer>,
    cuts: Cuts,
    written: Option<Sheet>,
    /// What was to be seen through the hole as we came out of it.
    inside: Option<Sheet>,
    out: bool,
}

pub(super) fn new(small: bool) -> Soundhole {
    Soundhole::new(small)
}

impl Place for Soundhole {
    fn begin(&mut self, _: u32) {
        (self.cuts, self.out, self.inside, self.written) = (Cuts::new(&ENDS), false, None, None);
    }

    fn draw(&mut self, s: &mut Stage, camera: &mut Camera, go: &Go) -> f32 {
        let (cue, at, small) = (go.cue, go.at, s.small());
        let night = [Night::Saturday, Night::Sunday, Night::Rain][go.seed as usize % 3];
        if self.written.is_none() {
            self.write(go, night);
        }
        self.cuts.goes(cue.beat, at, 4);
        let (t, b) = (go.clock(), go.beats());
        let k = self.cuts.along(at);
        // A strum, outside, on two and four: the hand crosses the hole.
        let strum = if cue.beat % 2 == 1 { cue.far } else { -1.0 };
        let hand = (0.0..0.36).contains(&strum).then_some(strum / 0.36);
        let shade = hand.map_or(0.0, |k| (k * PI).sin());
        let singer = singer();
        let (cam, small_guitar) = self.camera(at, k, small, &singer);
        if self.out && self.inside.is_none() {
            // The last we saw of the inside, from here on, is what shows through the hole.
            self.inside = Some(live::screen(s));
        }
        let day = night.day();
        self.beyond(s, &cam, cue, day, hand);
        let mut moving = strings(cue, b, night, small);
        if let Some(k) = hand && !small && self.cuts.shot != 4 {
            // Its shadow's in the light; it's the hand itself, out there: a palm, and three fingers curled at the strings.
            let x = lerp(-19.0, 19.0, smooth(k));
            moving.extend(blob([x, HIGH + 5.4, HOLE.1 - 3.6], [3.0, 1.3, 2.9], 8, GLOVE));
            for n in 0..3 {
                let x = x - 2.0 + n as f32 * 1.9;
                moving.extend(blob([x, HIGH + 5.0, HOLE.1 - 0.4], [0.86, 0.84, 1.9], 6, GLOVE));
                moving.extend(blob([x, HIGH + 3.5, HOLE.1 + 1.2], [0.76, 1.6, 0.76], 6, GLOVE));
            }
        }
        if !small {
            moving.extend(self.thrown(at, k, &singer));
        }
        moving.extend(sign(cue, night));
        moving.extend(bunting(cue, night, small));
        if night == Night::Rain {
            moving.extend(drops(b, small));
        }
        if night == Night::Saturday || !small {
            moving.extend(footlights(cue, night));
        }
        let fine = small_guitar || matches!(self.cuts.shot, 3 | 5);
        moving.extend(self.held(&singer, fine, cue, b, night));
        let mice = self.mice(b, t, cue, small, night);
        // What light there is: the soundhole's, less while a hand's across it; six balls of brass, one for each of the strings; and the
        // band's own.
        let mut lamps = vec![lamp([HOLE.0, HIGH + 13.0, HOLE.1 + if night == Night::Sunday { 7.0 } else { 0.0 }], [HOLE.0 - if night == Night::Sunday { 2.0 } else { 0.0 }, 0.0, HOLE.1], day, (match night { Night::Rain => 2.2, Night::Saturday => 2.5, Night::Sunday => 3.2 }) * (1.0 - 0.75 * shade), 25.0, 60.0)];
        for i in 0..6usize {
            let much = 0.4 + 1.3 * cue.bands[(i * 2 + 1).min(cue.bands.len() - 1)];
            lamps.push(lamp(add(ball(i), [0.0, -0.4, 0.0]), [ball(i)[0] * 1.6, 0.0, BRIDGE + 3.0], [255, 184, 122], if night == Night::Sunday { 0.5 } else { 1.0 } * much, 62.0, 26.0));
        }
        lamps.push(lamp([-7.0, 11.5, 6.0], [-1.5, DECK + 0.8, 20.0], [255, 226, 180], 3.2 + 1.6 * cue.snap, 17.0, 34.0));
        lamps.push(lamp([7.0, 11.5, 6.0], [1.5, DECK + 0.8, 20.0], [255, 206, 150], 3.2 + 1.6 * cue.snap, 17.0, 34.0));
        // The footlights, under the hat's brim.
        lamps.push(lamp([0.7, DECK + 0.2, EDGE - 0.3], [0.0, DECK + 1.5, 19.0], [255, 190, 140], 0.7 + 0.5 * cue.snap, 34.0, 7.0));
        if night != Night::Sunday {
            lamps.push(lamp([-13.6, 7.0, 6.4], [-6.0, 0.0, -3.0], [255, 74, 28], 2.2, 58.0, 24.0));
            lamps.push(lamp([13.6, 7.0, 6.4], [6.0, 0.0, -3.0], [120, 180, 255], 2.0, 58.0, 24.0));
        }
        // And what comes back up off the floor.
        for z in [9.0f32, -7.0, -20.0] {
            lamps.push(lamp([0.0, 0.4, z], [0.0, HIGH, z], mix(day, SPRUCE, 0.4), if z > 0.0 { 0.9 } else { 0.55 }, 75.0, 34.0));
        }
        let a = match night {
            Night::Saturday => [[0.46, 0.30, 0.20], [0.38, 0.25, 0.20], [0.40, 0.29, 0.20], [0.30, 0.19, 0.12], [0.42, 0.28, 0.18], [0.44, 0.31, 0.22]],
            Night::Sunday => [[0.60, 0.55, 0.46], [0.54, 0.50, 0.46], [0.64, 0.60, 0.52], [0.52, 0.44, 0.34], [0.56, 0.52, 0.44], [0.58, 0.54, 0.46]],
            Night::Rain => [[0.24, 0.27, 0.36], [0.36, 0.26, 0.24], [0.30, 0.36, 0.46], [0.22, 0.19, 0.20], [0.27, 0.28, 0.36], [0.32, 0.31, 0.36]],
        };
        let floor = mix(BOARDS, [52, 22, 14], 0.60);
        let shot = Shot {
            cam,
            fixed: &self.fixed,
            moving,
            mice,
            around: if small { a.map(|c| c.map(|v| v * 1.3)) } else { a },
            sun: None,
            front: [0.34, 0.29, 0.23],
            floor: None,
            shadow: (!small).then_some((floor, &|p: V3| if p[2] > EDGE { DECK } else { 0.02 })),
            beams: 1,
            lamps,
            haze: if night == Night::Sunday { 0.012 } else { 0.016 },
            fog: (!small).then_some((0.0055, mix([92, 48, 26], mix(day, INK, 0.4), if night == Night::Rain { 0.8 } else { 0.25 }))),
            screens: [self.written.as_ref(), self.inside.as_ref()],
            dots: Vec::new(),
        };
        camera.film(s, &shot);
        self.lights(s, &shot, cue, night, t);
        s.develop();
        s.corners(if night == Night::Sunday { 0.16 } else { 0.30 });
        0.0
    }
}

impl Soundhole {
    fn new(small: bool) -> Soundhole {
        let mut dancers = Vec::new();
        let mut one = |n: u32, x: f32, z: f32| {
            let mut d = Dancer::new(n + 3000, [x, 0.0, z], PI);
            // In step, all but one of them.
            (d.late, d.heart, d.facing) = (0.05 * chance(n, 61), 1.0, PI);
            dancers.push(d);
        };
        if small {
            for n in 0..14u32 {
                one(n, ((n % 7) as f32 - 3.0) * 2.0 + if n >= 7 { 1.0 } else { 0.0 }, 8.4 + (n / 7) as f32 * 2.6);
            }
        } else {
            for n in 0..84u32 {
                let (i, j) = (n % 12, n / 12);
                one(n, (i as f32 - 5.5) * 2.15, 1.6 - j as f32 * 2.1);
            }
            for n in 0..24u32 {
                let (i, j) = (n % 4, n / 4);
                one(100 + n, [-11.6f32, -9.4, 9.4, 11.6][i as usize], 4.2 + j as f32 * 2.0);
            }
        }
        Soundhole { fixed: hall(small), guitar: outside(!small), plain: plain(8), dancers, cuts: Cuts::new(&ENDS), written: None, inside: None, out: false }
    }

    /// Where it's seen from, and whether that's from beside the singer's guitar.
    fn camera(&mut self, at: f32, k: f32, small: bool, g: &Held) -> (Cam, bool) {
        let first = |k: f32| -> (V3, V3) {
            if small { ([0.0, 3.4, lerp(2.0, 4.6, k)], [0.0, 3.1, 20.0]) } else { ([0.0, 4.2, lerp(-19.0, -13.5, smooth(k))], [0.0, 5.2, 20.0]) }
        };
        let cam = match self.cuts.shot {
            0 => {
                let (eye, to) = first(k);
                looks(eye, to, 47.0)
            }
            // Among the boots, along a row; and along their faces.
            1 if small => looks([lerp(-7.6, -6.6, k), 0.5, 5.6], [0.0, 0.7, 8.6], 42.0),
            1 => looks([lerp(-14.0, -12.6, k), 0.30, 0.75], [0.0, 0.62, -0.75], 36.0).rolled(-0.03),
            2 if small => looks([lerp(2.4, -2.4, k), 1.7, 14.4], [lerp(1.6, -1.6, k), 0.7, 9.0], 48.0),
            2 => looks([lerp(6.4, -5.0, k), 1.75, 4.6], [lerp(4.4, -7.0, k), 0.66, 0.4], 46.0),
            // The singer, from under the edge of the stage.
            3 => {
                let to = add(g.at, [0.0, 0.42 * STAR - 0.25 * k, 0.0]);
                if small {
                    return (looks([lerp(1.9, 0.5, smooth(k)), DECK + 0.1 + 0.35 * k, lerp(16.4, 17.4, smooth(k))], to, lerp(50.0, 40.0, smooth(k))), false);
                }
                // Past the chair that's kept for somebody, and up to whoever's singing to it.
                let go = smooth(span(k, 0.12, 0.88));
                looks([lerp(2.2, 0.5, go), lerp(1.95, DECK + 0.42, go), lerp(11.6, 17.4, go)], add(to, [0.75 * (1.0 - go), -0.85 * (1.0 - go), 0.0]), lerp(48.0, 40.0, go))
            }
            // Flat on the label, and straight up.
            4 => looks([0.0, 0.7, HOLE.1 - 0.2], [0.0, HIGH, HOLE.1], 78.0).rolled(0.10 * (k - 0.5)),
            _ => {
                let up = at - self.cuts.began;
                let rise = 4.2 * self.cuts.long;
                if up < rise {
                    // Up and out, between the third string and the fourth.
                    let y = lerp(5.0, HIGH + THICK + OUT, (up / rise).powf(1.35));
                    return (looks([0.0, y, HOLE.1 - 0.01], [0.0, 0.0, HOLE.1], 75.0), false);
                }
                self.out = true;
                // Out here it's a hundredth of the size; twice as far off at every beat, till it's where we came in.
                let far = ((up - rise) / (24.0 - self.cuts.began - rise).max(1.0)).clamp(0.0, 1.0);
                let (eye, to) = first(0.0);
                let near = add(g.at, mul(g.out, OUT * SMALL));
                let (from, last) = (OUT * SMALL, live::length(sub(eye, g.at)));
                let d = from * (last / from).powf(far);
                let way = live::unit(add(mul(g.out, 1.0 - smooth(far * 1.15).min(1.0)), mul(live::unit(sub(eye, g.at)), smooth(far * 1.15).min(1.0))));
                let eye = if far == 0.0 { near } else { add(g.at, mul(way, d)) };
                // The neck was up the picture, and ends across it.
                let lean = FRAC_PI_2 - g.neck[1].atan2(g.neck[0]);
                let settle = smooth(span(far, 0.10, 0.62));
                let at = add(g.at, mul(sub(to, g.at), smooth(span(far, 0.72, 0.28))));
                return (looks(eye, at, lerp(75.0, 47.0, smooth(far))).rolled(-lean * (1.0 - settle)), true);
            }
        };
        (cam, false)
    }

    fn mice(&self, b: f32, t: f32, cue: &Cue, small: bool, night: Night) -> Vec<Mouse> {
        let (hat, shirt) = night.dress();
        let mut out = Vec::new();
        // The band. The singer stands still from the waist down, for the guitar's sake.
        let mut q = rest([0.0, DECK, 19.0], 0.0);
        q.scale = STAR;
        dance(&mut q, Move::Stand, b, 1.0);
        q.squash = 1.0;
        (q.nod, q.tilt, q.yaw) = (-0.10 + 0.10 * (b * PI).cos(), 0.12 * (b * PI / 4.0).sin(), 0.25 * (b * PI / 8.0).sin());
        (q.jaw, q.ears) = ((0.45 + 0.55 * (t * 7.7).sin()) * (0.5 + 0.5 * (t * 1.9).sin()), -0.8);
        q.blink = if (t * 0.31).fract() < 0.03 { 1.0 } else { 0.0 };
        let fret = 0.05 * ((b / 2.0).floor() * 2.4).sin();
        let down = if cue.beat % 2 == 1 { smooth(span(cue.far, 0.0, 0.3)) } else { 1.0 - smooth(span(cue.far, 0.3, 0.6)) };
        paws::arms_of(&mut q, [paw([0.50 - fret, 0.60 - fret * 0.36, -0.29], DOWNISH, FIST), paw([-0.02, lerp(0.56, 0.38, down), -0.40], [1.0, -0.4, 0.3], FIST)]);
        out.push(Mouse { pose: q, fur: [150, 138, 128], detail: Detail::Hero, props: vec![Prop::Stetson(1), Prop::Shirt(3), Prop::Boots] });
        if !small {
            for (n, at, props, m) in [
                (1u32, [-4.0f32, DECK, 21.2], vec![Prop::Stetson(3), Prop::Bass, Prop::Boots], Move::Bob),
                (2, [3.6, DECK, 20.2], vec![Prop::Stetson(2), Prop::Shirt(0), Prop::Boots], Move::Bob),
                (3, [5.6, DECK, 22.4], vec![Prop::Stetson(0), Prop::Baton, Prop::Shirt(3)], Move::Dig),
            ] {
                let mut d = Dancer::new(3200 + n, at, 0.0);
                (d.scale, d.facing, d.late, d.props) = (1.45, 0.0, 0.0, props);
                let mut m = d.moved(m, b, t, Detail::Hero);
                if n == 2 {
                    // The fiddle, under a chin, and its bow.
                    let bow = 0.5 + 0.5 * (b * PI * 2.0).sin();
                    m.pose.tilt = 0.35;
                    paws::arms_of(&mut m.pose, [paw([0.40, 0.66, -0.28], DOWNISH, FIST), paw([lerp(0.30, -0.06, bow), lerp(0.42, 0.60, bow), -0.36], [1.0, -0.2, 0.2], FIST)]);
                }
                out.push(m);
            }
        }
        for (n, d) in self.dancers.iter().enumerate() {
            let mut d = d.clone();
            // One in twenty hasn't quite got it, and faces everybody else when they turn.
            let lost = chance(n as u32, 62) > 0.95;
            d.props = vec![Prop::Stetson(if chance(n as u32, 63) < 0.72 { hat } else { [1u8, 2, 3][(chance(n as u32, 64) * 3.0) as usize % 3] }), Prop::Shirt(shirt)];
            if self.cuts.shot == 1 || self.cuts.shot == 2 {
                d.props.push(Prop::Boots);
            }
            if self.cuts.shot == 2 {
                // Their faces are what that one's for.
                d.facing = PI + 0.25 * (chance(n as u32, 65) - 0.5);
                out.push(d.moved(if n % 3 == 0 { Move::Clap } else { Move::Bob }, b, t, Detail::Hero));
                continue;
            }
            out.push(d.moved(Move::Line, if lost { b + 16.0 } else { b }, t, Detail::Hero));
        }
        // Two couples who don't do lines have the floor before the stage to themselves.
        if !small && self.cuts.shot != 1 {
            for n in 0..2u32 {
                let at = [-4.4 + 9.6 * n as f32, 0.0, 12.4 - 0.7 * n as f32];
                for k in 0..2 {
                    let way = 0.3 + 1.9 * n as f32;
                    let mut d = Dancer::new(3300 + n * 2 + k, if k == 0 { at } else { add(at, [0.9 * way.cos(), 0.0, -0.9 * way.sin()]) }, 0.0);
                    (d.scale, d.late, d.heart, d.facing) = (1.0, 0.03 * n as f32, 1.0, way + PI * k as f32);
                    d.props = vec![Prop::Stetson(if k == 0 { hat } else { 2 }), Prop::Shirt(if k == 0 { shirt } else { (shirt + 1) % 3 }), Prop::Boots];
                    out.push(d.moved(Move::Pair, b, t, Detail::Hero));
                }
            }
        }
        // And the wallflowers, up on the lining, all the way round.
        if !small && self.cuts.shot != 1 {
            for n in 0..26u32 {
                let (x, z) = edge_at(0.06 + 0.40 * (n / 2) as f32 / 13.0);
                let side = if n % 2 == 0 { 1.0 } else { -1.0 };
                let mut d = Dancer::new(3400 + n, [side * (x - 0.8), 0.85, z], if side > 0.0 { FRAC_PI_2 } else { -FRAC_PI_2 });
                d.props = vec![Prop::Stetson((chance(n, 66) * 4.0) as u8)];
                out.push(d.moved(if n % 5 == 0 { Move::Stand } else { Move::Clap }, b, t, Detail::Front));
            }
        }
        out
    }

    /// The singer's guitar, and the fiddle: this one, small.
    fn held(&self, g: &Held, fine: bool, cue: &Cue, b: f32, night: Night) -> Mesh {
        let mut out = Mesh::new();
        g.placed(if fine { &self.guitar } else { &self.plain }, SMALL, &mut out);
        if fine {
            let mut s = strings(cue, b, night, false);
            s.truncate(6 * 6);
            g.placed(&s, SMALL, &mut out);
            // What there is to be seen through its hole.
            let (r, y) = (ROUND * 1.02, HIGH - 0.1);
            let (sheet, rect) = if self.inside.is_some() {
                // The camera that saw it looked down from so high through a lens so long.
                let (wide, tall) = (640.0f32, 480.0f32);
                let half = r / (OUT + THICK + 0.1) * (tall / 2.0 / 37.5f32.to_radians().tan());
                (1, [(wide / 2.0 - half) as u16, (tall / 2.0 - half) as u16, (half * 2.0) as u16, (half * 2.0) as u16])
            } else {
                (0, ON_HOLE)
            };
            let lit = quad([[-r, y, HOLE.1 - r], [r, y, HOLE.1 - r], [r, y, HOLE.1 + r], [-r, y, HOLE.1 + r]], [0.0, 1.0, 0.0], color([255, 255, 255]).unlit().shows(sheet, rect, false));
            g.placed(&[lit], SMALL, &mut out);
        }
        // The fiddle's another of them.
        if !fine || self.cuts.shot == 5 {
            let f = Held::new([4.12, DECK + 0.98, 19.62], [0.80, 0.22, -0.55], [-0.2, 0.86, -0.46]);
            f.placed(&self.plain, 0.0065, &mut out);
        }
        out
    }

    /// What there is on the other side of the hole: the hall it's played in, a long way off and all lit up.
    fn beyond(&self, s: &mut Stage, cam: &Cam, cue: &Cue, day: Rgb, hand: Option<f32>) {
        s.ground(mix(day, [255, 255, 255], 0.25));
        if self.cuts.shot != 4 {
            return;
        }
        // Straight up: hats like hills, all round the edge of it, doing what we're doing.
        let Some((p, m)) = live::onto(cam, s, [HOLE.0, HIGH, HOLE.1]) else { return };
        let r = ROUND * m;
        s.fill(&Path::circle(p, r * 1.05), &Map::ID, crate::feed::motion::Paint::Round(p, r, &[(0.0, mix(day, [255, 255, 255], 0.6)), (0.7, day), (1.0, mix(day, [190, 110, 50], 0.55))]));
        // Everybody who's come to look in: hats and ears, all round, nodding; the crowd's own, a hundred times as big.
        for i in 0..9u32 {
            let a = (i as f32 + 0.25 * (chance(i, 70) - 0.5)) / 9.0 * TAU + 0.3;
            let nod = 0.05 * smooth(cue.far) * if (i + cue.beat % 2).is_multiple_of(2) { 1.0 } else { -1.0 };
            let c = mix([92, 46, 26], day, 0.10 + 0.14 * chance(i, 71));
            let at = (p.0 + r * (0.99 - nod) * a.cos(), p.1 + r * (0.99 - nod) * a.sin());
            let k = r * (0.30 + 0.10 * chance(i, 72));
            let m = put(at.0, at.1, k, a - FRAC_PI_2);
            // Their middle's the hole's edge, and up is toward the hole's middle.
            s.fill(&Path::ellipse((-0.52, -0.30), 0.26, 0.28).and(Path::ellipse((0.52, -0.30), 0.26, 0.28)), &m, mix(c, [240, 130, 110], 0.35));
            s.fill(&Path::ellipse((0.0, 0.1), 0.62, 0.55), &m, c);
            let hat = Path::ellipse((0.0, -0.42), 1.02, 0.17).and(Path::round(-0.42, -1.02, 0.84, 0.66, 0.20));
            s.fill(&hat, &m, mix(c, INK, 0.45));
        }
        if let Some(k) = hand {
            // Down across them, from below: a thumb and a finger with a pick between, two more behind, and the wrist it all hangs from.
            let m = put(lerp(p.0 - r * 1.9, p.0 + r * 1.9, smooth(k)), p.1 + r * 0.10, r, -0.35 + 0.5 * smooth(k));
            let dark = mix(GLOVE, INK, 0.35);
            let finger = |from: P, to: P, half: f32| -> Path {
                let (dx, dy) = (to.0 - from.0, to.1 - from.1);
                let l = dx.hypot(dy).max(0.001);
                let (nx, ny) = (-dy / l * half, dx / l * half);
                Path::of(vec![(from.0 + nx, from.1 + ny), (to.0 + nx, to.1 + ny), (to.0 - nx, to.1 - ny), (from.0 - nx, from.1 - ny)]).and(Path::circle(from, half)).and(Path::circle(to, half))
            };
            s.fill(&finger((0.20, 0.30), (0.75, 1.9), 0.30), &m, mix(GLOVE, [120, 100, 92], 0.6));
            for (from, bend, to) in [((-0.18, 0.02), (-0.52, -0.30), (-0.42, -0.62)), ((0.10, -0.08), (-0.10, -0.52), (0.02, -0.84)), ((0.36, -0.02), (0.36, -0.50), (0.44, -0.80))] {
                for (c, grow) in [(dark, 0.030), (GLOVE, 0.0)] {
                    s.fill(&finger(from, bend, 0.135 + grow), &m, c);
                    s.fill(&finger(bend, to, 0.125 + grow), &m, c);
                }
            }
            s.fill(&Path::ellipse((0.14, 0.18), 0.47, 0.40), &m, dark);
            s.fill(&Path::ellipse((0.14, 0.18), 0.44, 0.37), &m, GLOVE);
            s.fill(&Path::of(vec![(-0.60, -0.56), (-0.24, -0.62), (-0.44, -0.98)]), &m, [206, 52, 40]);
            for (c, grow) in [(dark, 0.030), (GLOVE, 0.0)] {
                s.fill(&finger((-0.12, 0.26), (-0.52, 0.02), 0.13 + grow), &m, c);
                s.fill(&finger((-0.52, 0.02), (-0.54, -0.44), 0.115 + grow), &m, c);
            }
        }
    }

    /// Somebody's thrown a hat up. It goes out by the hole; and out there it's this big, and it's out of the guitar it comes.
    fn thrown(&self, at: f32, k: f32, g: &Held) -> Mesh {
        const FELT: Rgb = [206, 52, 40];
        match self.cuts.shot {
            4 => {
                let k = span(k, 0.22, 0.78);
                if k <= 0.0 || k >= 1.0 {
                    return Mesh::new();
                }
                // Over and over, so that it's seen from the side twice on the way.
                let a = 1.2 + 8.0 * k;
                hat([lerp(2.2, -0.4, k), lerp(2.6, HIGH + 6.0, 1.0 - (1.0 - k) * (1.0 - k)), HOLE.1 + lerp(0.6, 0.2, k)], 0.95, [0.3, a.cos(), a.sin()], FELT)
            }
            5 if self.out => {
                let t = at - self.cuts.began - 4.2 * self.cuts.long - 1.9;
                if !(0.0..1.6).contains(&t) {
                    return Mesh::new();
                }
                // As big against this guitar as it was against that; and then as big as it has to be, to be seen.
                let grown = lerp(0.9, 15.0, smooth(span(t, 0.0, 0.8)));
                let p = add(g.at, add(mul(g.out, 0.02 + 0.30 * t), [-0.95 * t, 3.6 * t - 2.9 * t * t, 0.0]));
                hat(p, 0.95 * SMALL * grown, [0.3, (t * 6.0).cos(), (t * 6.0).sin()], FELT)
            }
            _ => Mesh::new(),
        }
    }

    /// What glows: the balls, the neon, the hole, and what's floating in its light.
    fn lights(&self, s: &mut Stage, shot: &Shot, cue: &Cue, night: Night, t: f32) {
        if self.cuts.shot != 1 {
            for i in 0..6usize {
                if let Some((p, m)) = live::onto(&shot.cam, s, ball(i)) {
                    let much = (0.15 + 0.85 * cue.bands[(i * 2 + 1).min(cue.bands.len() - 1)]) * if night == Night::Sunday { 0.25 } else { 1.0 };
                    s.glow.spot(p, (m * 3.0).min(130.0), light([255, 170, 90], 0.55 * much));
                }
            }
        }
        if night != Night::Sunday && self.cuts.shot != 4 {
            for (side, c) in [(-1.0f32, [255, 84, 36]), (1.0, [150, 210, 255])] {
                if let Some((p, m)) = live::onto(&shot.cam, s, [side * 11.2, 7.2, 6.9]) {
                    s.glow.spot(p, (m * 5.0).min(200.0), light(c, 0.30));
                }
            }
        }
        if s.small() {
            return;
        }
        let day = night.day();
        if matches!(self.cuts.shot, 0 | 4) {
            for i in 0..46u32 {
                // Dust, going round slowly in what comes in.
                let (a, r) = (TAU * chance(i, 81) + t * 0.05 * (chance(i, 82) - 0.4), ROUND * chance(i, 83).sqrt());
                let y = (HIGH * chance(i, 84) - t * (0.15 + 0.2 * chance(i, 85))).rem_euclid(HIGH);
                if let Some((p, m)) = live::onto(&shot.cam, s, [HOLE.0 + r * a.sin(), y, HOLE.1 + r * a.cos()]) {
                    s.glow.spot(p, (m * 0.09).clamp(1.2, 5.0), light(day, 0.30));
                }
            }
        }
        if self.cuts.shot == 0 && let Some((p, m)) = live::onto(&shot.cam, s, [HOLE.0, HIGH, HOLE.1]) {
            s.glow.spot(p, m * 11.0, light(day, 0.16));
        }
    }

    /// What's written, once for a song.
    fn write(&mut self, go: &Go, night: Night) {
        let mut s = Stage::new(SHEET.0, SHEET.1);
        s.ground(INK);
        // The label: whose make it is, and then what it is and who made it, in somebody's best hand.
        let rect = |r: [u16; 4]| r.map(f32::from);
        let [x, y, w, h] = rect(ON_LABEL);
        let brown = [116, 54, 32];
        let blue = [28, 58, 142];
        s.fill(&Path::rect(x, y, w, h), &Map::ID, PAPER);
        for (inset, wide) in [(9.0, 4.0), (16.0, 1.6)] {
            s.fill(&Path::rect(x + inset, y + inset, w - 2.0 * inset, h - 2.0 * inset), &Map::ID, brown);
            s.fill(&Path::rect(x + inset + wide, y + inset + wide, w - 2.0 * (inset + wide), h - 2.0 * (inset + wide)), &Map::ID, PAPER);
        }
        s.fill(&logo().all, &put(x + w / 2.0 - 66.0, y + 32.0, 60.0, 0.0), brown);
        let mut line = |label: &str, text: &str, top: f32, tall: f32| {
            let l = word(cast_for(label, &LABEL), label, 0.10);
            s.say(&l, (x + 36.0, top), 9.5, Set::Left, brown);
            let lines = live::split(text, 17, 2);
            let each = tall / lines.len().max(1) as f32;
            for (i, text) in lines.iter().enumerate() {
                let l = word(cast_for(text, &HAND), text, 0.0);
                let cap = (each * 0.62).min(46.0).min((w - 88.0) / l.wide.max(0.1));
                s.say(&l, (x + w / 2.0, top + 14.0 + each * (i as f32 + 0.5) - cap / 2.0), cap, Set::Middle, blue);
            }
            s.fill(&Path::rect(x + 36.0, top + 18.0 + tall, w - 72.0, 1.6), &Map::ID, brown);
        };
        line(t::MODEL.t(), go.title, y + 122.0, 82.0);
        line(t::MADE_BY.t(), go.artist, y + 228.0, 46.0);
        // The board over the stage: neon by night, and painted by day.
        let [x, y, w, h] = rect(ON_BOARD);
        let dark = night != Night::Sunday;
        s.fill(&Path::rect(x, y, w, h), &Map::ID, if dark { [40, 22, 18] } else { [70, 128, 132] });
        for i in 0..5 {
            s.fill(&Path::rect(x, y + i as f32 * h / 5.0, w, 1.6), &Map::ID, if dark { [24, 12, 12] } else { [52, 104, 110] });
        }
        let who = if go.artist.trim().is_empty() { go.title } else { go.artist };
        let lines = live::split(who, 14, 2);
        let each = (h - 14.0) / lines.len().max(1) as f32;
        for (i, text) in lines.iter().enumerate() {
            let l = word(cast_for(text, &SCRIPT), text, 0.0);
            let cap = (each * 0.60).min(62.0).min((w - 40.0) / l.wide.max(0.1));
            let at = (x + w / 2.0, y + 5.0 + each * (i as f32 + 0.5) - cap / 2.0);
            if dark {
                let m = put(at.0 - l.wide * cap / 2.0, at.1, cap, 0.0);
                s.glow.fill(&l.path().moved(&m), &Map::ID, light([255, 74, 28], 1.5));
                s.say(&l, at, cap, Set::Middle, [255, 196, 160]);
            } else {
                s.say(&l, (at.0 + 2.0, at.1 + 2.5), cap, Set::Middle, [30, 66, 72]);
                s.say(&l, at, cap, Set::Middle, CREAM);
            }
        }
        // The inside, from outside: a lit floor, the label, and hats round it.
        let [x, y, w, h] = rect(ON_HOLE);
        let day = night.day();
        s.fill(&Path::rect(x, y, w, h), &Map::ID, mix(ROSEWOOD, day, 0.35));
        s.fill(&Path::rect(x + w * 0.24, y + h * 0.34, w * 0.52, h * 0.34), &Map::ID, PAPER);
        for i in 0..3 {
            s.fill(&Path::rect(x + w * 0.32, y + h * (0.42 + 0.08 * i as f32), w * 0.36, h * 0.02), &Map::ID, blue);
        }
        for i in 0..22u32 {
            let a = i as f32 / 22.0 * TAU;
            let p: P = (x + w * (0.5 + 0.42 * a.cos()), y + h * (0.5 + 0.36 * a.sin()));
            s.fill(&Path::ellipse(p, 8.0, 7.0), &Map::ID, [236, 200, 128]);
            s.fill(&Path::circle(p, 3.4), &Map::ID, [196, 152, 86]);
        }
        // The chair's: a card tied to its back.
        let [x, y, w, h] = rect(ON_CHAIR);
        s.fill(&Path::rect(x, y, w, h), &Map::ID, PAPER);
        let l = word(cast_for(t::EARLS.t(), &HAND), t::EARLS.t(), 0.02);
        let cap = (h * 0.50).min((w - 18.0) / l.wide.max(0.1));
        s.say(&l, (x + w / 2.0, y + (h - cap) / 2.0), cap, Set::Middle, [176, 40, 34]);
        s.develop();
        self.written = Some(live::screen(&s));
    }
}

/// A hat, `r` out to its brim, with its middle at `p` and its crown toward `up`.
fn hat(p: V3, r: f32, up: V3, c: Rgb) -> Mesh {
    let up = live::unit(up);
    let u = live::unit(cross(up, [0.31, 0.12, 0.94]));
    let v = cross(up, u);
    let mut out = Mesh::new();
    const N: usize = 14;
    let at = |i: usize, wide: f32, high: f32| {
        let (s, k) = (i as f32 / N as f32 * TAU).sin_cos();
        // Its brim's turned up at the sides, and its crown's longer than it's wide.
        let lift = if wide > 0.9 { 0.24 * s * s } else { 0.0 };
        add(p, add(mul(up, r * (high + lift)), add(mul(u, r * wide * s * 0.86), mul(v, r * wide * k * 1.1))))
    };
    for i in 0..N {
        let j = i + 1;
        out.push(quad([at(i, 0.50, 0.0), at(j, 0.50, 0.0), at(j, 1.0, 0.0), at(i, 1.0, 0.0)], up, color(c)));
        out.push(quad([at(i, 0.0, -0.01), at(j, 0.0, -0.01), at(j, 1.0, -0.01), at(i, 1.0, -0.01)], mul(up, -1.0), color(mix(c, INK, 0.35))));
        let side = sub(at(i, 1.0, 0.0), p);
        out.push(quad([at(i, 0.52, 0.0), at(j, 0.52, 0.0), at(j, 0.51, 0.16), at(i, 0.51, 0.16)], side, color(CREAM)));
        out.push(quad([at(i, 0.50, 0.16), at(j, 0.50, 0.16), at(j, 0.40, 0.62), at(i, 0.40, 0.62)], side, color(c)));
        out.push(quad([at(i, 0.0, 0.54), at(j, 0.0, 0.54), at(j, 0.40, 0.62), at(i, 0.40, 0.62)], up, color(mix(c, INK, 0.12))));
    }
    out
}

/// How something's held: where its soundhole is, the way its neck goes, and the way its top faces.
struct Held {
    at: V3,
    neck: V3,
    out: V3,
    across: V3,
}

impl Held {
    fn new(at: V3, neck: V3, out: V3) -> Held {
        let out = live::unit(out);
        let neck = live::unit(sub(neck, mul(out, dot(neck, out))));
        Held { at, neck, out, across: cross(out, neck) }
    }

    /// `faces` of the guitar we're in, made `k` of the size and put where this one is.
    fn placed(&self, faces: &[pms_draw::solid::Face], k: f32, to: &mut Mesh) {
        let way = |v: V3| add(add(mul(self.across, v[0]), mul(self.out, v[1])), mul(self.neck, v[2]));
        let place = |p: V3| add(self.at, mul(way([p[0], p[1] - HIGH - THICK, p[2] - HOLE.1]), k));
        to.extend(faces.iter().map(|f| {
            let pts = f.pts.map(place);
            pms_draw::solid::Face { pts, n: way(f.n), mat: f.mat, obj: pts, id: 900 }
        }));
    }
}

/// The singer's.
fn singer() -> Held {
    Held::new(add([0.0, DECK, 19.0], mul([0.12, 0.44, -0.375], STAR)), [0.93, 0.36, 0.0], [0.0, 0.20, -0.98])
}

/// Half the guitar's outline, from the middle of its neck's end to the middle of its tail: how far out, and where along it.
const BOUT: [P; 17] = [(0.0, 26.0), (7.0, 26.0), (12.5, 24.8), (16.4, 21.5), (17.4, 17.0), (16.6, 12.0), (15.0, 7.0), (14.4, 2.5), (15.2, -2.0), (18.0, -7.5), (21.6, -14.0), (23.8, -20.5), (23.8, -26.0), (21.0, -31.0), (15.5, -34.4), (8.0, -35.8), (0.0, -36.0)];

/// The outline `k` of the way along that half: a smooth line through all of those.
fn edge_at(k: f32) -> P {
    let at = k.clamp(0.0, 1.0) * (BOUT.len() - 1) as f32;
    let i = (at as usize).min(BOUT.len() - 2);
    let u = at - i as f32;
    let p = |j: i32| BOUT[(i as i32 + j).clamp(0, BOUT.len() as i32 - 1) as usize];
    let (a, b, c, d) = (p(-1), p(0), p(1), p(2));
    let through = |a: f32, b: f32, c: f32, d: f32| 0.5 * (2.0 * b + (c - a) * u + (2.0 * a - 5.0 * b + 4.0 * c - d) * u * u + (3.0 * b - a - 3.0 * c + d) * u * u * u);
    (through(a.0, b.0, c.0, d.0).max(0.0), through(a.1, b.1, c.1, d.1))
}

/// All the way round, `each` points to a side.
fn outline(each: usize) -> Vec<P> {
    let mut out: Vec<P> = (0..=each).map(|i| edge_at(i as f32 / each as f32)).collect();
    out.extend((1..each).rev().map(|i| edge_at(i as f32 / each as f32)).map(|(x, z)| (-x, z)));
    out
}

/// The hall: the guitar from inside, and what's been built in it.
fn hall(small: bool) -> Mesh {
    let mut out = Mesh::new();
    let edge = outline(if small { 16 } else { 34 });
    let n = edge.len();
    let hole = |i: usize, r: f32| -> P {
        let (x, z) = (edge[i % n].0 - HOLE.0, edge[i % n].1 - HOLE.1);
        let l = (x * x + z * z).sqrt();
        (HOLE.0 + x / l * r, HOLE.1 + z / l * r)
    };
    let between = |i: usize, k: f32, r: f32| -> P {
        let (a, b) = (hole(i, r), edge[i % n]);
        (lerp(a.0, b.0, k), lerp(a.1, b.1, k))
    };
    // The floor, a sheet of rosewood in two halves; and the roof, spruce, with the hole in it.
    for i in 0..n {
        for j in 0..4 {
            let (k0, k1) = (j as f32 / 4.0, (j + 1) as f32 / 4.0);
            let at = |i: usize, k: f32, r: f32, y: f32| { let (x, z) = between(i, k, r); [x, y, z] };
            out.push(quad([at(i, k0, 0.02, 0.0), at(i + 1, k0, 0.02, 0.0), at(i + 1, k1, 0.02, 0.0), at(i, k1, 0.02, 0.0)], [0.0, 1.0, 0.0], color(BOARDS)));
            out.push(quad([at(i, k0, ROUND, HIGH), at(i + 1, k0, ROUND, HIGH), at(i + 1, k1, ROUND, HIGH), at(i, k1, ROUND, HIGH)], [0.0, -1.0, 0.0], color(SPRUCE)));
        }
        // The edge of the hole; the sides; and the lining, notched, top and bottom, that they're glued by.
        let (a, b) = (hole(i, ROUND), hole(i + 1, ROUND));
        out.push(quad([[a.0, HIGH, a.1], [b.0, HIGH, b.1], [b.0, HIGH + THICK, b.1], [a.0, HIGH + THICK, a.1]], [HOLE.0 - a.0, 0.0, HOLE.1 - a.1], color([250, 222, 160])));
        let (a, b) = (edge[i], edge[(i + 1) % n]);
        let toward = [HOLE.0 - a.0 * 0.6, 0.0, (HOLE.1 - 10.0) - a.1 * 0.6];
        for (y0, y1) in [(0.0, HIGH / 2.0), (HIGH / 2.0, HIGH)] {
            out.push(quad([[a.0, y0, a.1], [b.0, y0, b.1], [b.0, y1, b.1], [a.0, y1, a.1]], toward, color(lit(ROSEWOOD, if i % 2 == 0 { 0.10 } else { 0.04 }))));
        }
        if !small {
            let inward = |p: P, k: f32| { let l = live::unit([HOLE.0 - p.0, 0.0, -4.0 - p.1]); (p.0 + l[0] * k, p.1 + l[2] * k) };
            let pieces = 3;
            for m in 0..pieces {
                let (k0, k1) = ((m as f32 + 0.08) / pieces as f32, (m as f32 + 0.86) / pieces as f32);
                let along = |k: f32| (lerp(a.0, b.0, k), lerp(a.1, b.1, k));
                let (p, q) = (along(k0), along(k1));
                let (pi, qi) = (inward(p, 0.95), inward(q, 0.95));
                for (foot, top, face) in [(0.0, 0.85, 0.85), (HIGH, HIGH - 0.85, HIGH - 0.85)] {
                    out.push(quad([[pi.0, foot, pi.1], [qi.0, foot, qi.1], [qi.0, top, qi.1], [pi.0, top, pi.1]], toward, color(lit(LINING, -0.12))));
                    out.push(quad([[p.0, face, p.1], [q.0, face, q.1], [qi.0, face, qi.1], [pi.0, face, pi.1]], [0.0, if foot == 0.0 { 1.0 } else { -1.0 }, 0.0], color(LINING)));
                }
            }
        }
    }
    let indoors = |x: f32, z: f32| {
        let mut inside = false;
        for i in 0..n {
            let (a, b) = (edge[i], edge[(i + 1) % n]);
            if (a.1 > z) != (b.1 > z) && x < (b.0 - a.0) * (z - a.1) / (b.1 - a.1) + a.0 {
                inside = !inside;
            }
        }
        inside
    };
    let within = |x: f32, z: f32| indoors(x, z) && (x - HOLE.0).hypot(z - HOLE.1) > ROUND + 0.1;
    // The floor's grain: one half's the other's mirrored, as it's one piece opened like a book, with a strip of paler wood between them.
    let mut x = 0.32f32;
    let mut k = 0u32;
    while x < 23.0 {
        let wide = 0.35 + 0.9 * chance(k, 41);
        let (mut a, mut b) = (-35.6f32, 25.6f32);
        while a < b && !(indoors(x, a) && indoors(x + wide, a)) {
            a += 0.4;
        }
        while a < b && !(indoors(x, b) && indoors(x + wide, b)) {
            b -= 0.4;
        }
        // Where its waist goes in, it stops on both sides of that.
        let waist = (0..60).map(|i| a + (b - a) * i as f32 / 59.0).find(|z| !indoors(x + wide, *z));
        let runs = match waist {
            Some(_) => {
                let from = (0..200).map(|i| a + (b - a) * i as f32 / 199.0).find(|z| !indoors(x + wide, *z)).unwrap_or(a);
                let to = (0..200).rev().map(|i| a + (b - a) * i as f32 / 199.0).find(|z| !indoors(x + wide, *z)).unwrap_or(b);
                vec![(a, from - 0.3), (to + 0.3, b)]
            }
            None => vec![(a, b)],
        };
        for (a, b) in runs {
            if b - a > 0.5 {
                for s in [-1.0f32, 1.0] {
                    out.push(quad([[s * x, 0.006, a], [s * (x + wide), 0.006, a], [s * (x + wide), 0.006, b], [s * x, 0.006, b]], [0.0, 1.0, 0.0], color(lit(BOARDS, -0.12 + 0.26 * chance(k, 42)))));
                }
            }
        }
        x += wide + 0.25 + 0.7 * chance(k, 43);
        k += 1;
    }
    for i in 0..62 {
        let z = -35.6 + i as f32;
        out.push(quad([[-0.28, 0.008, z], [0.28, 0.008, z], [0.28, 0.008, z + 1.0], [-0.28, 0.008, z + 1.0]], [0.0, 1.0, 0.0], color(if i % 2 == 0 { LINING } else { EBONY })));
    }
    if !small {
        // The roof's grain, close together in the middle and further apart toward the sides; and the braces under it.
        for i in -26..=26i32 {
            let x = i as f32 * (0.55 + 0.012 * i.abs() as f32);
            let mut from: Option<f32> = None;
            for j in 0..=124 {
                let z = -36.0 + j as f32 * 0.5;
                match (within(x, z), from) {
                    (true, None) => from = Some(z),
                    (false, Some(a)) => {
                        out.push(quad([[x - 0.045, HIGH - 0.012, a], [x + 0.045, HIGH - 0.012, a], [x + 0.045, HIGH - 0.012, z - 0.5], [x - 0.045, HIGH - 0.012, z - 0.5]], [0.0, -1.0, 0.0], color([190, 134, 72])));
                        from = None;
                    }
                    _ => {}
                }
            }
        }
        let brace = |out: &mut Mesh, a: P, b: P, half: f32, deep: f32| {
            let l = live::unit([b.0 - a.0, 0.0, b.1 - a.1]);
            let side = [l[2] * half, 0.0, -l[0] * half];
            let c = color([214, 164, 96]);
            let (a, b) = ([a.0, HIGH, a.1], [b.0, HIGH, b.1]);
            let down = |p: V3, k: f32| add(p, [0.0, -deep * k, 0.0]);
            // Its ends taper away to nothing.
            let (a1, b1) = (lerp3(a, b, 0.14), lerp3(a, b, 0.86));
            for s in [-1.0f32, 1.0] {
                let e = mul(side, s);
                out.push(quad([add(a, e), add(a1, e), down(add(a1, e), 1.0), down(add(a, e), 0.12)], e, c));
                out.push(quad([add(a1, e), add(b1, e), down(add(b1, e), 1.0), down(add(a1, e), 1.0)], e, c));
                out.push(quad([add(b1, e), add(b, e), down(add(b, e), 0.12), down(add(b1, e), 1.0)], e, c));
            }
            for (p, pk, q, qk) in [(a, 0.12, a1, 1.0), (a1, 1.0, b1, 1.0), (b1, 1.0, b, 0.12)] {
                out.push(quad([down(sub(p, side), pk), down(add(p, side), pk), down(add(q, side), qk), down(sub(q, side), qk)], [0.0, -1.0, 0.0], color([232, 186, 116])));
            }
        };
        brace(&mut out, (-13.5, 19.0), (15.5, -21.0), 0.45, 1.7);
        brace(&mut out, (13.5, 19.0), (-15.5, -21.0), 0.45, 1.7);
        brace(&mut out, (-16.0, 17.4), (16.0, 17.4), 0.6, 1.5);
        brace(&mut out, (-2.0, -13.0), (-13.0, -29.0), 0.35, 1.0);
        brace(&mut out, (3.0, -13.0), (12.0, -29.0), 0.35, 1.0);
        out.extend(slab([-6.4, HIGH - 0.4, BRIDGE - 1.6], [6.4, HIGH, BRIDGE + 1.6], color(MAHOGANY)));
    }
    // The label, glued down.
    let [x0, z0, x1, z1] = LABEL_AT;
    out.push(quad([[x0, 0.012, z0], [x1, 0.012, z0], [x1, 0.012, z1], [x0, 0.012, z1]], [0.0, 1.0, 0.0], color([255, 255, 255]).shows(0, ON_LABEL, false)));
    // The chair, before the stage: its legs, its seat, its back, and whose it is.
    let c = color([150, 84, 46]);
    let [x, _, z] = CHAIR;
    for (dx, dz, tall) in [(-0.36f32, -0.34f32, 1.32f32), (0.36, -0.34, 1.32), (-0.36, 0.34, 0.5), (0.36, 0.34, 0.5)] {
        out.extend(slab([x + dx - 0.045, 0.0, z + dz - 0.045], [x + dx + 0.045, tall, z + dz + 0.045], c));
    }
    out.extend(slab([x - 0.42, 0.50, z - 0.40], [x + 0.42, 0.57, z + 0.40], color([188, 116, 64])));
    for y in [0.74f32, 1.16] {
        out.extend(slab([x - 0.36, y, z - 0.37], [x + 0.36, y + 0.10, z - 0.31], c));
    }
    out.push(quad([[x - 0.52, 0.92, z - 0.42], [x + 0.52, 0.92, z - 0.42], [x + 0.52, 1.32, z - 0.42], [x - 0.52, 1.32, z - 0.42]], [0.0, 0.0, -1.0], color([255, 255, 255]).shows(0, ON_CHAIR, false)));
    // The block the neck's let into, and the stage before it.
    out.extend(slab([-5.2, 0.0, 24.4], [5.2, HIGH, 26.0], color(MAHOGANY)));
    for i in 0..8 {
        let x = -7.6 + i as f32 * 1.9;
        out.extend(slab([x, 0.0, EDGE], [x + 1.88, DECK, 24.4], color(lit([176, 116, 66], if i % 2 == 0 { 0.0 } else { -0.10 }))));
    }
    out.extend(slab([-7.6, DECK, EDGE - 0.02], [7.6, DECK + 0.05, EDGE + 0.14], color([120, 70, 40])));
    // The board, hung over it.
    out.push(quad([[-7.0, 7.0, 23.9], [7.0, 7.0, 23.9], [7.0, 10.6, 23.9], [-7.0, 10.6, 23.9]], [0.0, 0.0, -1.0], color([255, 255, 255]).unlit().shows(0, ON_BOARD, false)));
    out.extend(slab([-7.2, 6.8, 23.92], [7.2, 10.8, 24.1], color([96, 58, 34])));
    for x in [-5.6f32, 5.6] {
        out.extend(slab([x - 0.05, 10.8, 23.95], [x + 0.05, HIGH, 24.05], color(EBONY)));
    }
    // Two amplifiers, and the drums.
    for x in [-6.4f32, 6.6] {
        out.extend(slab([x - 0.7, DECK, 21.6], [x + 0.7, DECK + 1.7, 22.6], color([196, 164, 110])));
        out.push(quad([[x - 0.58, DECK + 0.12, 21.58], [x + 0.58, DECK + 0.12, 21.58], [x + 0.58, DECK + 1.3, 21.58], [x - 0.58, DECK + 1.3, 21.58]], [0.0, 0.0, -1.0], color([96, 62, 40])));
    }
    out.extend(live::drum([5.1, DECK, 21.5], 0.5, 0.7, 12, color([196, 40, 34]), color(CREAM)));
    out.extend(live::drum([6.1, DECK + 0.1, 21.3], 0.4, 0.6, 12, color([196, 40, 34]), color(CREAM)));
    out.extend(self::outside(!small));
    out
}

fn lerp3(a: V3, b: V3, k: f32) -> V3 {
    add(a, mul(sub(b, a), k))
}

/// The guitar from outside, as big as it is to us, and `each` points round each side of it: its body, open where its hole is or not, and
/// its neck and head.
fn body(each: usize, holed: bool) -> Mesh {
    let mut out = Mesh::new();
    let top = HIGH + THICK;
    let edge = outline(each);
    let n = edge.len();
    let ring = |p: P, r: f32| -> P { let (x, z) = (p.0 - HOLE.0, p.1 - HOLE.1); let l = x.hypot(z); (HOLE.0 + x / l * r, HOLE.1 + z / l * r) };
    // Darker toward its edge, as they're sprayed: a yellow, and three steps down to brown, each its own way in from the edge.
    let steps = [(10.5f32, [230, 154, 66]), (3.6, [220, 126, 50]), (1.9, [204, 98, 42]), (0.8, [150, 60, 34])];
    let inward = |i: usize, k: f32| -> P {
        let (p, a, b) = (edge[i % n], edge[(i + n - 1) % n], edge[(i + 1) % n]);
        let l = live::unit([b.1 - a.1, 0.0, a.0 - b.0]);
        let way = if l[0] * (HOLE.0 - p.0 * 1.2) + l[2] * (-6.0 - p.1) < 0.0 { -1.0 } else { 1.0 };
        (p.0 + l[0] * k * way, p.1 + l[2] * k * way)
    };
    let up = |p: P, y: f32| [p.0, y, p.1];
    for i in 0..n {
        let j = (i + 1) % n;
        let (mut c, mut d) = if holed { (ring(edge[j], ROUND), ring(edge[i], ROUND)) } else { (HOLE, HOLE) };
        for (s, (_, shade)) in steps.iter().enumerate() {
            let k = steps.get(s + 1).map_or(0.0, |s| s.0);
            let (a, b) = (inward(i, k), inward(j, k));
            out.push(quad([up(d, top), up(c, top), up(b, top), up(a, top)], [0.0, 1.0, 0.0], color(*shade)));
            (c, d) = (b, a);
        }
        let (a, b) = (edge[i], edge[j]);
        out.push(quad([up(a, 0.0), up(b, 0.0), up(b, top), up(a, top)], [a.0, 0.0, a.1 + 5.0], color([104, 44, 30])));
    }
    out.extend(slab([-2.7, top - 1.8, 26.0], [2.7, top + 0.9, NECK_END], color([64, 42, 34])));
    out.extend(slab([-3.6, top - 1.6, NECK_END], [3.6, top + 0.4, NECK_END + 17.0], color([150, 78, 40])));
    out
}

/// It from across the hall: with its hole a dark spot.
fn plain(each: usize) -> Mesh {
    let mut out = body(each, false);
    let y = HIGH + THICK + 0.05;
    for i in 0..4 {
        let at = |i: usize| { let (s, k) = (i as f32 / 8.0 * TAU).sin_cos(); [HOLE.0 + ROUND * s, y, HOLE.1 + ROUND * k] };
        out.push(quad([[HOLE.0, y, HOLE.1], at(i * 2), at(i * 2 + 1), at(i * 2 + 2)], [0.0, 1.0, 0.0], color([60, 30, 24])));
    }
    out
}

/// It from as near as this: `fine`, with the ring round its hole, its bridge and frets.
fn outside(fine: bool) -> Mesh {
    let top = HIGH + THICK;
    let mut near = body(if fine { 34 } else { 10 }, true);
    if fine {
        for (r0, r1, c) in [(ROUND, 6.5f32, [250, 232, 190]), (6.5, 6.9, EBONY), (6.9, 7.5, [196, 44, 34]), (7.5, 7.7, EBONY), (7.7, 8.0, [250, 232, 190])] {
            for i in 0..32 {
                let at = |i: usize, r: f32| { let (s, k) = (i as f32 / 32.0 * TAU).sin_cos(); [HOLE.0 + r * s, top + 0.02, HOLE.1 + r * k] };
                let c = if c == [196, 44, 34] && i % 2 == 0 { [250, 232, 190] } else { c };
                near.push(quad([at(i, r0), at(i + 1, r0), at(i + 1, r1), at(i, r1)], [0.0, 1.0, 0.0], color(c)));
            }
        }
        near.extend(slab([-9.0, top, BRIDGE - 2.0], [9.0, top + 0.9, BRIDGE + 1.6], color(EBONY)));
        near.extend(slab([-5.0, top + 0.9, BRIDGE - 0.2], [5.0, top + 1.3, BRIDGE + 0.2], color(CREAM)));
        near.extend(slab([-2.8, top, HOLE.1 + ROUND + 0.5], [2.8, top + 0.9, 26.0], color([64, 42, 34])));
        // Its guard, under the strings.
        let run: Vec<V3> = [(5.4f32, 6.4f32), (9.6, 7.6), (11.4, 3.0), (10.6, -3.0), (6.8, -4.6), (4.2, -1.0)].iter().map(|(x, z)| [*x, top + 0.03, *z]).collect();
        for i in 1..run.len() - 1 {
            near.push(quad([run[0], run[i], run[i + 1], run[i + 1]], [0.0, 1.0, 0.0], color([70, 26, 18])));
        }
        for i in 0..14 {
            let z = HOLE.1 + ROUND + 2.0 + (NECK_END - HOLE.1 - ROUND - 2.0) * (1.0 - 0.944f32.powi(i * 2)) * 1.42;
            if z < NECK_END - 0.5 {
                near.extend(slab([-2.75, top + 0.9, z], [2.75, top + 1.05, z + 0.24], color([210, 206, 196])));
            }
        }
        for i in 0..6 {
            let (side, z) = (if i < 3 { -1.0 } else { 1.0 }, NECK_END + 3.5 + (i % 3) as f32 * 4.6);
            near.extend(blob([side * 4.6, top - 0.6, z], [1.0, 0.8, 0.9], 6, [226, 214, 190]));
        }
        for i in 0..6 {
            near.extend(blob([(i as f32 - 2.5) * APART, top + 1.0, BRIDGE - 1.2], [0.36, 0.3, 0.36], 6, CREAM));
        }
    }
    near
}

/// Where a string's end is: a ball of brass under the bridge.
fn ball(i: usize) -> V3 {
    [(i as f32 - 2.5) * 2.0, HIGH - 2.4 - if i.is_multiple_of(2) { 0.0 } else { 0.9 }, BRIDGE]
}

/// The strings, over the hole, each shaking as much as its band's loud; and their ends, inside.
fn strings(cue: &Cue, b: f32, night: Night, small: bool) -> Mesh {
    let mut out = Mesh::new();
    for i in 0..6usize {
        let band = cue.bands[(i * 2 + 1).min(cue.bands.len() - 1)];
        let x = (i as f32 - 2.5) * APART;
        let shake = 0.32 * band * (b * TAU * (3.0 + i as f32)).sin();
        let half = 0.15 - 0.017 * i as f32;
        let c = if i < 4 { mix([206, 150, 84], [255, 226, 160], band) } else { [220, 220, 224] };
        out.extend(rod([x + shake, HIGH + THICK + 1.3, BRIDGE], [x + shake * 0.4, HIGH + THICK + 1.3, NECK_END], half, color(c)));
    }
    if !small {
        for i in 0..6usize {
            let band = cue.bands[(i * 2 + 1).min(cue.bands.len() - 1)] * if night == Night::Sunday { 0.4 } else { 1.0 };
            let at = ball(i);
            out.extend(rod([at[0], at[1], at[2]], [at[0], HIGH, at[2]], 0.06, color(BRASS)));
            out.extend(blob(at, [0.62; 3], 10, mix(BRASS, [255, 236, 180], band)).into_iter().map(|mut f| {
                if band > 0.12 {
                    f.mat = f.mat.unlit();
                }
                f
            }));
        }
    }
    out
}

/// Little flags by day, and bulbs by night, on lines across the hall: every other one's lit, and then the others.
fn bunting(cue: &Cue, night: Night, small: bool) -> Mesh {
    let mut out = Mesh::new();
    for (n, z) in [13.6f32, 4.2, -3.4, -10.5, -18.0, -25.0].into_iter().enumerate() {
        if small && n > 1 {
            break;
        }
        let half = (0..34).map(|i| edge_at(i as f32 / 33.0)).min_by(|a, b| (a.1 - z).abs().total_cmp(&(b.1 - z).abs())).map_or(14.0, |p| p.0) - 0.3;
        const EACH: usize = 17;
        let at = |i: f32| -> V3 {
            let k = i / EACH as f32 * 2.0 - 1.0;
            [half * k, 11.2 - 2.0 * (1.0 - k * k), z]
        };
        for i in 0..EACH {
            let (a, b) = (at(i as f32), at(i as f32 + 1.0));
            out.push(quad([a, b, add(b, [0.0, 0.05, 0.0]), add(a, [0.0, 0.05, 0.0])], [0.0, 0.0, -1.0], color(EBONY).unlit()));
            let mid = at(i as f32 + 0.5);
            let c = [[214, 48, 40], [246, 236, 216], [64, 158, 176], [252, 190, 34]][(i + n) % 4];
            if night == Night::Sunday {
                let (l, r) = (lerp3(a, b, 0.12), lerp3(a, b, 0.88));
                let tip = add(mid, [0.0, -1.0, 0.22 * ((cue.t % (10.0 * std::f64::consts::TAU)) as f32 * 1.7 + i as f32 * 0.8 + n as f32).sin()]);
                out.push(quad([l, r, tip, tip], [0.0, 0.0, -1.0], color(c)));
                out.push(quad([l, r, tip, tip], [0.0, 0.0, 1.0], color(c)));
            } else {
                let on = (i + cue.beat as usize).is_multiple_of(2);
                let c = if on { mix([255, 214, 130], [255, 246, 214], 1.0 - cue.far) } else { [142, 92, 48] };
                out.extend(blob(add(mid, [0.0, -0.24, 0.0]), [if on { 0.20 } else { 0.16 }; 3], 4, c).into_iter().map(|mut f| { f.mat = f.mat.unlit(); f }));
            }
        }
    }
    out
}

/// A boot in neon at one waist that taps its toe, and a hat at the other that's tipped on every bar.
fn sign(cue: &Cue, night: Night) -> Mesh {
    let mut out = Mesh::new();
    let on = night != Night::Sunday;
    const BOOT: [P; 15] = [(-0.9, 2.6), (0.5, 2.6), (0.45, 0.9), (0.8, 0.45), (2.0, 0.1), (2.35, -0.35), (2.2, -0.75), (0.5, -0.75), (0.1, -0.5), (-0.2, -0.5), (-0.3, -0.95), (-0.95, -0.95), (-0.85, 0.2), (-1.05, 1.6), (-0.9, 2.6)];
    const HAT: [P; 14] = [(-2.6, 0.3), (-1.9, -0.25), (0.0, -0.5), (1.9, -0.25), (2.6, 0.3), (1.6, 0.0), (1.15, 0.1), (0.95, 1.5), (0.45, 1.8), (0.0, 1.5), (-0.45, 1.8), (-0.95, 1.5), (-1.15, 0.1), (-2.6, 0.3)];
    let glass = [92, 78, 72];
    let turned = |run: &[P], a: f32, (px, py): P| -> Vec<P> {
        let (s, c) = a.sin_cos();
        run.iter().map(|(x, y)| (px + (x - px) * c - (y - py) * s, py + (x - px) * s + (y - py) * c)).collect()
    };
    let toward = [0.0, 0.0, -1.0];
    for (side, run, pivot, hot) in [(-1.0f32, &BOOT[..], (-0.6, -0.9), [255, 84, 36]), (1.0, &HAT[..], (0.0, -0.4), [150, 210, 255])] {
        let at = [side * 11.2, 6.4, 7.0];
        out.extend(slab([at[0] - 3.4, at[1] - 1.9, at[2] + 0.06], [at[0] + 3.4, at[1] + 3.5, at[2] + 0.26], color(if on { [40, 24, 22] } else { [86, 58, 44] })));
        // Two of it, a little apart: one's lit, then the other.
        let first = if side < 0.0 { cue.far < 0.5 } else { !cue.beat.is_multiple_of(4) };
        for (n, a) in [(0, 0.0f32), (1, if side < 0.0 { 0.30 } else { -0.24 })] {
            let lit_now = on && (n == 0) == first;
            let c = if lit_now { hot } else { glass };
            let run = turned(run, a, pivot);
            let z = [at[0], at[1], at[2] - if lit_now { 0.06 } else { 0.0 }];
            out.extend(neon(&run, z, [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], if lit_now { 0.11 } else { 0.05 }, toward, c));
            if lit_now {
                out.extend(neon(&run, add(z, [0.0, 0.0, -0.03]), [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], 0.045, toward, mix(c, [255, 255, 255], 0.7)));
            }
        }
    }
    out
}

/// Tins with a candle in each, along the edge of the stage: out, and back up, on the snare.
fn footlights(cue: &Cue, night: Night) -> Mesh {
    let mut out = Mesh::new();
    for i in 0..9 {
        let x = -6.6 + i as f32 * 1.65;
        // Half a tin, open toward the band.
        for k in 0..5 {
            let at = |k: i32| { let (s, c) = ((k as f32 / 5.0 - 0.5) * PI).sin_cos(); [x + 0.17 * s, EDGE + 0.24 - 0.17 * c] };
            let (a, b) = (at(k), at(k + 1));
            out.push(quad([[a[0], DECK + 0.05, a[1]], [b[0], DECK + 0.05, b[1]], [b[0], DECK + 0.36, b[1]], [a[0], DECK + 0.36, a[1]]], [a[0] + b[0] - 2.0 * x, 0.0, a[1] + b[1] - 2.0 * (EDGE + 0.24)], color(lit([186, 186, 180], -0.12 * (k - 2).abs() as f32))));
        }
        let c = if night == Night::Sunday { [236, 214, 170] } else { mix([240, 150, 60], [255, 244, 200], cue.snap) };
        out.extend(blob([x, DECK + 0.30 + 0.10 * cue.snap, EDGE + 0.24], [0.10, 0.12 + 0.10 * cue.snap, 0.10], 5, c).into_iter().map(|mut f| { f.mat = f.mat.unlit(); f }));
    }
    out
}

/// The rain that gets in: a drop as big as anybody, down through the hole on every other beat, and what it does to the label.
fn drops(b: f32, small: bool) -> Mesh {
    let mut out = Mesh::new();
    let water = [150, 196, 226];
    for back in 0..3 {
        let n = (b / 2.0).floor() as i32 - back;
        let age = (b / 2.0 - n as f32) * 2.0;
        let c = |k: u32| chance(n as u32, 90 + k);
        let (x, z) = (HOLE.0 + (c(0) - 0.5) * 7.0, HOLE.1 + (c(1) - 0.5) * 6.0);
        // It lands on the beat after.
        if age < 1.0 {
            let y = 24.0 * (1.0 - age * age);
            out.extend(blob([x, y + 0.6, z], [0.34, 0.62, 0.34], if small { 5 } else { 8 }, water));
        } else {
            let k = (age - 1.0) / 1.6;
            if k < 1.0 {
                for i in 0..9 {
                    let a = i as f32 / 9.0 * TAU + c(2);
                    let r = 0.3 + 2.4 * k;
                    out.extend(blob([x + r * a.sin(), 3.4 * k * (1.0 - k) + 0.05, z + r * a.cos()], [0.17 * (1.0 - k * 0.6); 3], 4, water));
                }
            }
        }
    }
    out
}
