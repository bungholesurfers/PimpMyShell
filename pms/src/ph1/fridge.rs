//! The fridge, with its door shut: a concert, on a shelf. Whether the light goes out when the door's shut is a thing people wonder about. It
//! does, and then the show starts. There's one set and two lights on it: by the show's it's a stage, a big screen, a pair of subwoofers and a
//! sun; by the bulb's it's cheese, milk, two jellies and a thermostat, and more than a hundred mice standing perfectly still.
//!
//! The thermostat goes from 7 down to 1, as pH does, and the show's lit by whatever it's at: it's turned down at the top of every bar, and the
//! louder the song the further. At 1 it's red, and that's when somebody opens the door. They look, they shut it, and they look again, as
//! anybody does; and the second time there's nobody there but Dennis.
//!
//! A mouse is 1.1 m tall, as it is in every place, and 4 cm in the kitchen: the shelf's 12 m wide, and the fridge as tall as a house. The door's
//! at z 0, the stage at the back. It's either what's left over at two in the morning, or the night before somebody's birthday.

use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::rc::Rc;

use pms_draw::solid::{Cam, Ctx, Face, Lamps, Mat, Mesh, Rgb, Sheet, V3, add, color, dot, lit3, mul, sub, turn};

use super::live::{self, Camera, Cuts, Dot, Shot, blob, lamp, looks, quad, rod, slab};
use super::look::{CREAM, DYES, FIGURE, HAND, INK, LOUD, WHITE, cast_for, dye, logo};
use super::moves::{Dancer, Move, dance};
use super::place::{Go, Place, dennis, dot as drummer, walt};
use crate::feed::motion::ease::{chance, hop, lerp, rung, smooth, span, wiggle};
use crate::feed::motion::ink::{Eye, Path, put};
use crate::feed::motion::letters::{Set, word};
use crate::feed::motion::relief::{Finish, Relief};
use crate::feed::motion::{Stage, faint, light, lit};
use crate::feed::pic::mix;
use crate::feed::shape::{Map, P};
use crate::lang::ph1 as t;
use crate::mice::paws::{self, DOWNISH, FIST, OPEN, paw};
use crate::mice::{Detail, Mouse, Prop, Squeak, cast as model, rest};

// --- The shelf, in metres of theirs ----------------------------------------------------------------------------------------------------------

/// The shelf: half as wide as it is, how high the next one is, how deep, and how round its corners are.
const HALF: f32 = 6.2;
const HIGH: f32 = 8.8;
const DEEP: f32 = 11.0;
const ROUND: f32 = 1.3;
/// The stage, a block of cheese or a cake: from where to where it goes across, its top, and its front.
const STAGE: (f32, f32) = (-2.9, 5.7);
const DECK: f32 = 1.35;
const EDGE: f32 = 7.3;
/// The thermostat, in the middle over it, and how big.
const SUN: V3 = [1.4, 5.55, 10.7];
const DISC: f32 = 1.80;
/// The carton: its near left corner, how wide and deep, and how tall it is to its shoulder and to its top.
const CARTON: V3 = [-5.95, 0.0, 8.0];
const CARTON_WIDE: f32 = 2.8;
const CARTON_TALL: (f32, f32) = (5.7, 7.35);
/// The jellies' middles.
const JELLIES: [(f32, f32); 2] = [(-4.25, 5.6), (4.65, 5.8)];
/// Where the singer stands, and how big a star is.
const STAR: V3 = [1.4, DECK, 8.35];
const STAR_TALL: f32 = 1.15;
/// The egg rack in the door, which is the balcony.
const RACK: f32 = 5.0;
/// The fridge from outside: half its width, its foot and its top; its door's back and front.
const WIDE: f32 = 7.7;
const LOW: f32 = -14.0;
const TOP: f32 = 15.0;
const DOOR: (f32, f32) = (-0.85, -2.8);
/// How far it opens, in radians.
const OPEN_TO: f32 = 1.71;
/// The kitchen's floor, and its wall.
const FLOOR: f32 = -14.7;
const WALL: f32 = 16.5;
/// Where the tomato's left, on the shelf's edge, and how big it is.
const LEFT_AT: V3 = [1.95, 0.5, 0.40];
const TOMATO: f32 = 0.5;
/// Where Dennis is while it's dark, at the front; and where he's got to when the light goes on.
const DENNIS: V3 = [-0.35, 0.0, 5.30];
const CAUGHT: V3 = [0.15, 0.0, 0.95];

/// Where the salami is by then, over everybody's heads.
const SALAMI: V3 = [-1.7, 1.42, 4.3];

const CHEESE: Rgb = [252, 188, 32];
const HOLES: Rgb = [201, 138, 16];
const PINK: Rgb = [244, 166, 184];
const SHELL: Rgb = [242, 220, 192];
const RED: Rgb = [222, 30, 44];
/// The bulb.
const BULB: Rgb = [255, 246, 224];

/// When each shot ends, in seconds: the kitchen, the show, the singer, the other way, the tomato; and the door's has a clock of its own
/// (`Looks`). The second is for when somebody has something to tell you.
static ENDS: [f32; 5] = [4.0, 8.0, 10.0, 12.0, 14.0];
static ENDS_OVER: [f32; 5] = [4.0, 8.0, 10.0, 12.0, 16.0];
const AT_DOOR: usize = 5;

/// What's written: the carton's front, the thermostat's figures, dark and lit, and the drum's skin.
const SHEET: (usize, usize) = (1024, 1024);
const ON_CARTON: [u16; 4] = [0, 0, 420, 854];
const ON_SKIN: [u16; 4] = [440, 160, 240, 240];
fn on_dial(i: usize, lit: bool) -> [u16; 4] {
    [440 + 72 * i as u16, if lit { 72 } else { 0 }, 64, 64]
}

/// Whose night it is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Night {
    Leftovers,
    Birthday,
}

/// Which of two lights a thing's seen by.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum By {
    Show,
    Bulb,
}

/// One of the title's letters, on the door: what it's shaped like, its color, and where it's stuck.
struct Magnet {
    cut: Relief,
    dye: usize,
    at: P,
    cap: f32,
    tilt: f32,
}

/// The door's clock, in seconds from its shot's beginning: when it's opened and shut, twice, when we're near for a moment, and when the show's
/// back. All of it's on the song's beats.
#[derive(Clone, Copy, Debug)]
struct Looks {
    long: f32,
    open: f32,
    near: (f32, f32),
    shut: f32,
    again: f32,
    gone: f32,
    back: f32,
}

impl Looks {
    fn new(long: f32) -> Looks {
        let long = long.clamp(0.25, 1.6);
        let beats = |s: f32| (s / long).round().max(1.0);
        let back = beats(3.5) * 2.0;
        let again = back - beats(2.0);
        let shut = again - beats(1.5);
        let near = shut - beats(1.5);
        Looks { long, open: 0.20, near: (near * long, ((near + beats(1.0)) * long).min(shut * long - 0.45)), shut: shut * long, again: again * long, gone: back * long - 0.20, back: back * long }
    }

    /// How far open it is at `t`, 0 to 1: thrown open in eight pictures, and slammed in ten.
    fn wide(&self, t: f32) -> f32 {
        let opened = |at: f32| {
            let k = span(t, at, 0.27);
            smooth(k * 0.5 + 0.5 * k * k) - 0.035 * rung(t - at - 0.27, 3.2, 9.0) * span(t, at + 0.26, 0.02)
        };
        let shut = |at: f32| span(t, at - 0.33, 0.33).powf(1.9);
        if t < self.shut { opened(self.open) * (1.0 - shut(self.shut)) } else { opened(self.again) * (1.0 - shut(self.gone)) }.clamp(0.0, 1.0)
    }
}

pub(super) struct Fridge {
    small: bool,
    night: Night,
    /// The kitchen, with nobody up; the shelf by the show's light, from the door and from the stage; and by the bulb's, with everybody's
    /// shadows, and without.
    kitchen: Mesh,
    show: Mesh,
    back: Mesh,
    caught: Mesh,
    empty: Mesh,
    crowd: Vec<Dancer>,
    /// The far ones of them as they were last, and which 15th of a second that was in.
    posed: Vec<Option<(i64, Rc<Mesh>)>>,
    /// Those at the front, up on the stage and out on the door, as they were when the light went on; the rest are in `caught`.
    still: Vec<Mouse>,
    written: Option<Sheet>,
    magnets: Vec<Magnet>,
    cuts: Cuts,
    looks: Looks,
    /// What the thermostat's at, 1 to 7; what it was at, and when it was turned.
    dial: (f32, f32, f32),
    bar: Option<u32>,
    /// How many kicks there've been, and when the last was.
    kicked: (u32, f32),
    /// The beat the song stopped on.
    held: Option<f32>,
    built: Option<Night>,
}

pub(super) fn new(small: bool) -> Fridge {
    let mut out = Fridge {
        small,
        night: Night::Leftovers,
        kitchen: kitchen(small),
        show: Mesh::new(),
        back: Mesh::new(),
        caught: Mesh::new(),
        empty: Mesh::new(),
        crowd: crowd(small),
        posed: Vec::new(),
        still: Vec::new(),
        written: None,
        magnets: Vec::new(),
        cuts: Cuts::new(&ENDS),
        looks: Looks::new(0.5),
        dial: (6.0, 6.0, -9.0),
        bar: None,
        kicked: (0, -9.0),
        held: None,
        built: None,
    };
    out.stock();
    out
}

impl Place for Fridge {
    fn begin(&mut self, seed: u32) {
        self.night = if chance(seed, 9001) < 0.62 { Night::Leftovers } else { Night::Birthday };
        (self.cuts, self.written, self.dial, self.bar, self.kicked, self.held) = (Cuts::new(&ENDS), None, (6.0, 6.0, -9.0), None, (0, -9.0), None);
        self.posed.clear();
        self.stock();
    }

    fn draw(&mut self, s: &mut Stage, camera: &mut Camera, go: &Go) -> f32 {
        let (cue, at) = (go.cue, go.at);
        if self.written.is_none() {
            self.write(go);
            self.cuts.ends = if go.over { &ENDS_OVER } else { &ENDS };
        }
        if at < self.cuts.began - 0.5 {
            // Back to an earlier part of it: what shot that's in is found again from the first.
            self.cuts = Cuts { long: self.cuts.long, ..Cuts::new(self.cuts.ends) };
        }
        // Slow songs have long bars: half of one's enough to cut on.
        let every = if self.cuts.long > 0.62 { 2 } else { 4 };
        if self.cuts.shot < AT_DOOR && self.cuts.goes(cue.beat, at, every) && self.cuts.shot == AT_DOOR {
            self.looks = Looks::new(self.cuts.long);
        } else if self.cuts.shot >= AT_DOOR {
            self.cuts.shot = AT_DOOR;
        }
        if cue.kicks != self.kicked.0 {
            self.kicked = (cue.kicks, at);
        }
        self.turned(go);
        self.held = match (go.stopped, self.held) {
            (Some(since), None) => Some(go.beats() - since / go.beat.max(0.1)),
            (Some(_), held) => held,
            (None, _) => None,
        };
        let into = at - self.cuts.began;
        match self.cuts.shot {
            0 => self.outside(s, camera, go, into, false),
            AT_DOOR if into < self.looks.back => {
                let open = self.looks.wide(into);
                // When it's been slammed we're thrown back across the kitchen.
                if open > 0.0 { self.opened(s, camera, go, into, open) } else { self.outside(s, camera, go, into, into < self.looks.shut) }
            }
            _ => self.inside(s, camera, go, into),
        }
        if self.cuts.shot == AT_DOOR && into < self.looks.gone { smooth(span(into, 0.0, 0.2)) } else { 0.0 }
    }
}

// --- Its light -------------------------------------------------------------------------------------------------------------------------------

impl Fridge {
    /// The thermostat's turned at the top of every bar: down, as the show goes on, and by how loud it is.
    fn turned(&mut self, go: &Go) {
        let bar = go.cue.beat / 4;
        if self.bar == Some(bar) {
            return;
        }
        let first = self.bar.is_none();
        self.bar = Some(bar);
        let loud = (0.6 * go.heat + 0.4 * go.cue.loud).clamp(0.0, 1.0);
        let along = if self.cuts.shot >= AT_DOOR { 1.0 } else { span(go.at, 0.0, 11.5) };
        let to = (7.4 - along * (1.0 + 6.6 * loud)).round().clamp(1.0, 7.0);
        if first {
            self.dial = (to, to, -9.0);
        } else if to != self.dial.0 {
            self.dial = (to, self.dial.0, go.at);
        }
    }

    /// Where its pointer is, on the way there in five pictures and a little past it.
    fn pointer(&self, at: f32) -> f32 {
        let since = at - self.dial.2;
        let k = smooth(span(since, 0.0, 5.0 / 30.0));
        lerp(self.dial.1, self.dial.0, k) + (self.dial.0 - self.dial.1).signum() * 0.22 * rung(since - 0.16, 5.0, 11.0) * span(since, 0.15, 0.02)
    }

    /// The dye the show's lit in.
    fn hue(&self, at: f32) -> Rgb {
        dye((7.0 - self.pointer(at).clamp(1.0, 7.0)) / 6.0)
    }

    /// How much of a beat the light's to show: all of it, but when there are more than three a second.
    fn steady(&self) -> f32 {
        lerp(0.35, 1.0, span(self.cuts.long, 0.25, 0.09))
    }

    /// Seconds since the last kick.
    fn since(&self, at: f32) -> f32 {
        let s = at - self.kicked.1;
        if s < 0.0 { 9.0 } else { s }
    }

    /// The beat everything moves by: held, while the song's stopped.
    fn beats(&self, go: &Go) -> f32 {
        self.held.unwrap_or_else(|| go.beats())
    }
}

// --- The kitchen -----------------------------------------------------------------------------------------------------------------------------

/// Where whoever opened the door has their eyes.
const LOOKING: V3 = [-4.2, 7.9, -16.2];

/// Where we are when we've come up to the shelf's edge.
const CLOSE: V3 = [-0.35, 0.98, -3.6];

/// The camera as it is outside: across the kitchen, or near the door.
fn from_kitchen(near: bool, small: bool, k: f32) -> Cam {
    match (near, small) {
        (false, false) => looks([-4.0, 3.4, lerp(-63.5, -57.5, smooth(k))], [-0.6, 1.5, 0.0], 33.6),
        (false, true) => looks([0.0, 1.0, -60.0], [0.0, 0.6, 0.0], 33.0),
        (true, false) => looks(LOOKING, [1.99, 3.25, 2.0], 36.5),
        (true, true) => looks([-1.8, 5.4, -17.2], [0.35, 3.75, 2.0], 33.0),
    }
}

impl Fridge {
    /// The kitchen by night, the door shut, and what gets out round it.
    fn outside(&mut self, s: &mut Stage, camera: &mut Camera, go: &Go, into: f32, near: bool) {
        let (cue, small) = (go.cue, s.small());
        let slammed = (self.cuts.shot == AT_DOOR && into >= self.looks.shut).then_some(into - self.looks.shut);
        let cam = from_kitchen(near, small, slammed.map_or(self.cuts.along(go.at), |s| 0.25 + 0.2 * s));
        s.ground([7, 9, 18]);
        let stopped = go.stopped.is_some();
        // Nothing at all after it's been slammed, as far as the next kick: and then they're off again.
        let hush = slammed.map_or(1.0, |s| if s < self.looks.long - 0.05 { 0.0 } else { 1.0 });
        let leak = if stopped { 0.0 } else { (0.20 + 0.14 * cue.loud + cue.kick * self.steady()) * hush };
        let hue = lit(vivid(self.hue(go.at)), 0.10);
        // It's a strong song: the whole fridge jumps.
        let jump = 0.10 * hush * go.heat * if stopped { 0.0 } else { hop(span(self.since(go.at), 0.0, 0.16)) };
        let b = self.beats(go);
        let mut moving = gap(hue, leak, small);
        lifted(&mut moving, jump);
        let mut front = door_front(small);
        lifted(&mut front, jump);
        moving.extend(front);
        if !near || !small {
            let mut c = cat(b, go.clock(), stopped || slammed.is_some_and(|s| s > 0.12), small);
            lifted(&mut c, jump * 1.4);
            moving.extend(c);
        }
        let out = |x: f32, y: f32, z: f32, to: V3, much: f32, wide: f32| lamp([x, y, z], to, hue, much * leak + 0.006, wide, 60.0);
        let lamps = vec![
            lamp([46.0, 40.0, -60.0], [2.0, -4.0, 0.0], [120, 150, 220], 1.5, 26.0, 160.0),
            out(-WIDE - 0.6, 0.0, -0.8, [-40.0, 0.0, -6.0], 8.0, 75.0),
            out(WIDE + 0.6, 0.0, -0.8, [40.0, 0.0, 6.0], 8.0, 75.0),
            // Under it, and out over the floor.
            out(0.0, LOW + 4.0, -2.7, [0.0, FLOOR - 4.0, -20.0], 14.0, 82.0),
            out(-6.0, LOW + 2.6, -2.7, [-20.0, FLOOR - 4.0, -20.0], 9.0, 78.0),
            out(6.0, LOW + 2.6, -2.7, [20.0, FLOOR - 4.0, -20.0], 9.0, 78.0),
            out(0.0, TOP + 0.4, -1.0, [0.0, 40.0, 10.0], 6.0, 75.0),
            // And round it, onto the tiles.
            out(-9.0, 5.0, 3.0, [-19.0, 6.0, WALL], 5.0, 80.0),
            out(9.0, 1.0, 3.0, [19.0, 1.0, WALL], 5.0, 80.0),
        ];
        let shot = Shot {
            cam,
            fixed: &self.kitchen,
            moving,
            mice: Vec::new(),
            around: KITCHEN,
            sun: None,
            front: [0.0; 3],
            floor: None,
            shadow: None,
            lamps,
            beams: 0,
            haze: 0.0,
            fog: None,
            screens: [None, None],
            dots: Vec::new(),
        };
        camera.film(s, &shot);
        self.stuck(s, &cam, go, 0.0, leak, hue, jump, slammed);
        // Light that gets round a door goes everywhere: a line of it, and streaks out from the line.
        if leak > 0.02 {
            let ring = outline(WIDE + 0.05, LOW - 0.05, TOP + 0.05, 2.2, 5);
            let put = |r: &[P], z: f32| -> Vec<P> { r.iter().filter_map(|p| live::onto(&cam, s, [p.0, p.1 + jump, z]).map(|(p, _)| p)).collect() };
            let line = put(&ring, DOOR.0);
            let k = s.k.min(1.0);
            let mut edge = Path::default();
            for i in 0..line.len() {
                edge = edge.and(Path::ribbon(&[line[i], line[(i + 1) % line.len()]], |_| 3.4 / k));
            }
            let dark = Path::of(put(&outline(WIDE - 0.25, LOW + 0.25, TOP - 0.25, 2.2, 5), DOOR.1));
            s.glow.fill(&edge, &Map::ID, light(hue, 4.4 * leak));
            if !small && let Some((mid, _)) = live::onto(&cam, s, [0.0, 1.0, DOOR.1]) {
                s.glow.rays(mid, 0.55, 0.05, 1.7);
            }
            s.glow.block(&dark, &Map::ID, 0.10);
        }
        s.develop();
        if !small {
            s.corners(0.34);
        }
    }

    /// The door, opening or open or shutting, and the bulb on.
    fn opened(&mut self, s: &mut Stage, camera: &mut Camera, go: &Go, into: f32, open: f32) {
        let small = s.small();
        let first = into < self.looks.shut;
        let near = first && !small && (self.looks.near.0..self.looks.near.1).contains(&into);
        let cam = if near { let k = smooth(span(into, self.looks.near.0 + 0.15, self.looks.near.1 - self.looks.near.0 - 0.3)); looks(CLOSE, [lerp(0.62, 0.24, k), lerp(0.62, 0.40, k), 0.9], lerp(40.0, 25.0, k)) } else { from_kitchen(true, small, 0.0) };
        s.ground([7, 9, 18]);
        let angle = open * OPEN_TO;
        // The bulb's switch is in the hinge: fifteen degrees, and it's on.
        let on = angle > 0.26;
        let since = into - if first { self.looks.open } else { self.looks.again };
        let mut moving = Mesh::new();
        if open < 0.9999 || !on {
            moving.extend(swung(&door(By::Bulb, self.night, first, small), angle));
        }
        moving.extend(swung(&door_front(small), angle));
        let (mice, at) = if first { (self.stood(go, since, near), self.dropped(since)) } else { (self.alone(go, since), (LEFT_AT, [0.4, 0.0, 0.2])) };
        moving.extend(tomato(at.0, at.1, By::Bulb, 24, -1.0));
        moving.extend(jellies(self, go, By::Bulb, [0.0, 0.25, -1.0], small));
        moving.extend(dial(self.pointer(go.at), By::Bulb, 0.0));
        // Until the bulb's on, what's to be seen round the door is the show.
        if !on {
            moving.push(quad([[-WIDE, -8.0, 0.3], [WIDE, -8.0, 0.3], [WIDE, TOP - 1.0, 0.3], [-WIDE, TOP - 1.0, 0.3]], [0.0, 0.0, -1.0], color(lit(self.hue(go.at), 0.05)).unlit()));
        } else if first && self.night == Night::Birthday && !small {
            moving.extend(smoke(since));
        }
        let shot = Shot {
            cam,
            fixed: match (on, first) {
                (false, _) => &[],
                (_, true) => &self.caught,
                _ => &self.empty,
            },
            moving,
            mice: if on { mice } else { Vec::new() },
            around: if on { BY_BULB } else { KITCHEN.map(|c| c.map(|v| v * 1.05)) },
            sun: on.then(|| (live::unit(FROM_BULB), 0.30)),
            front: [0.0; 3],
            floor: None,
            shadow: None,
            lamps: Vec::new(),
            beams: 0,
            haze: 0.0,
            fog: None,
            screens: [self.written.as_ref(), None],
            dots: Vec::new(),
        };
        camera.film(s, &shot);
        if angle < 1.45 && !near {
            self.stuck(s, &cam, go, angle, 0.0, WHITE, 0.0, (!first).then_some(99.0));
        }
        // Not while the door's between it and us.
        let clear = smooth(span(angle, 1.15, 0.35));
        if clear > 0.0 && !near {
            // The bulb itself, and the cold rolling out over the edge.
            if let Some((p, m)) = live::onto(&cam, s, [0.4, HIGH - 0.35, 3.0]) {
                s.glow.spot(p, m * 3.4, light(BULB, 0.8 * clear));
                s.glow.spot(p, m * 1.1, light(BULB, 1.5 * clear));
            }
            if !small {
                for i in 0..26u32 {
                    let age = (go.clock() * (0.22 + 0.1 * chance(i, 91)) + chance(i, 92)).fract();
                    let x = lerp(-HALF, HALF, chance(i, 93)) + 0.6 * wiggle(i, go.clock(), 0.4);
                    if let Some((p, m)) = live::onto(&cam, s, [x, 0.2 - 3.4 * age * age, -0.5 - 1.6 * age]) {
                        s.glow.spot(p, m * (0.9 + 1.4 * age), light([170, 206, 232], 0.16 * clear * hop(age)));
                    }
                }
            }
        }
        s.develop();
    }

    /// Where the list's top left corner is, on the door.
    const LIST: P = (2.3, 1.7);

    /// What's stuck on the door: the title in magnets, and what there is to get. `turn` is how far open it is.
    #[allow(clippy::too_many_arguments)]
    fn stuck(&self, s: &mut Stage, cam: &Cam, go: &Go, turn: f32, leak: f32, hue: Rgb, up: f32, slammed: Option<f32>) {
        let small = s.small();
        let (eye, _, _, ahead, _) = cam.basis();
        let zoom = cam.sized(4 * 480 / 3, 480).big_f;
        let far = add(eye, ahead);
        let eye = Eye::new([eye[0], -eye[1], eye[2]], [far[0], -far[1], far[2]], 0.0, zoom, s.middle());
        // The hinge is at its right: where something on the door is, once it's turned.
        let hinged = |p: V3| {
            let q = about(p, -turn);
            [q[0], -q[1], q[2]]
        };
        if !small {
            // The list, under one of its own.
            let (w, h) = (4.6f32, 5.9f32);
            let m = eye.card(hinged([Self::LIST.0, Self::LIST.1 + up, DOOR.1 - 0.05]), [0.0, -turn, 0.045], 1.0);
            let dim = |c: Rgb| mix(c, [24, 34, 66], 0.52 - 0.12 * leak);
            s.fill(&Path::rect(0.12, 0.16, w, h), &m, faint([4, 6, 16], 0.45));
            s.fill(&Path::of(vec![(0.0, 0.0), (w, 0.0), (w, h - 0.9), (w - 0.9, h), (0.0, h)]), &m, dim([255, 243, 176]));
            s.fill(&Path::of(vec![(w, h - 0.9), (w - 0.9, h), (w - 0.82, h - 0.82)]), &m, dim([222, 200, 120]));
            for (i, line) in [t::MILK.t(), t::CHEESE.t(), t::EGGS.t(), t::CHEESE.t(), t::CHEESE.t()].into_iter().enumerate() {
                let l = word(cast_for(line, &HAND), line, 0.0);
                let cap = 0.56f32.min((w - 0.9) / l.wide.max(0.1));
                let m = eye.card(hinged([Self::LIST.0 + 0.5, Self::LIST.1 + up - 0.95 - 0.94 * i as f32, DOOR.1 - 0.06]), [0.0, -turn, 0.045 + 0.02 * wiggle(i as u32, 0.0, 1.0)], cap);
                s.fill(&l.path(), &m, dim([30, 52, 128]));
            }
            let c = eye.card(hinged([Self::LIST.0 + w / 2.0, Self::LIST.1 - 0.15 + up, DOOR.1 - 0.2]), [0.0, -turn, 0.0], 1.0);
            s.fill(&Path::circle((0.10, 0.14), 0.42), &c, faint([4, 6, 16], 0.5));
            s.fill(&Path::circle((0.0, 0.0), 0.42), &c, dim(RED));
            s.fill(&Path::circle((-0.13, -0.15), 0.12), &c, dim([255, 180, 170]));
        }
        let since = self.since(go.at);
        for (n, m) in self.magnets.iter().enumerate() {
            let who = n as u32;
            // They hop on a kick, and a slam has the last of them off.
            let knock = if leak > 0.0 { go.heat * hop(span(since, 0.015 * chance(who, 51), 0.17)) } else { 0.0 };
            let mut at = [m.at.0, m.at.1 + 0.26 * knock + up, DOOR.1 - 0.16];
            let mut tilt = m.tilt + 0.10 * knock * (chance(who, 52) - 0.5);
            if let Some(since) = slammed.filter(|_| n + 1 == self.magnets.len()) {
                // It's what knocks it off: down it goes, and lies there.
                let far = at[1] - FLOOR - 0.62 * m.cap;
                let t = (since - 0.06).clamp(0.0, (far.max(0.0) / 34.0).sqrt());
                at[1] -= 34.0 * t * t;
                at[0] += 1.1 * t;
                at[2] -= 1.6 * t;
                tilt += 2.2 * t;
                at[1] += 1.1 * hop(span(since - 0.06 - t, 0.0, 0.26)) * span(since, 0.3, 0.05);
            }
            let c = DYES[m.dye];
            // They turn about their own middles.
            let turned = |dx: f32, dy: f32, dz: f32| {
                let (sn, cs) = tilt.sin_cos();
                hinged([at[0] + dx * cs + dy * sn, at[1] + dy * cs - dx * sn, at[2] + dz])
            };
            let [l, top, r, low] = m.cut.path().bounds();
            let (hx, hy) = ((l + r) / 2.0 * m.cap, (top + low) / 2.0 * m.cap);
            if small {
                let card = eye.card(turned(-hx, hy, 0.0), [0.0, -turn, 0.0], 1.0);
                s.fill(&Path::rect(0.0, 0.0, (r - l) * m.cap, (low - top) * m.cap), &card, lit(c, 0.15 + 0.35 * leak));
                continue;
            }
            let shadow = eye.card(turned(-hx + 0.16, hy - 0.20, 0.14), [0.0, -turn, tilt], m.cap);
            s.fill(m.cut.path(), &shadow, faint([2, 4, 14], 0.55));
            let (coat, side) = (candy(m.dye), sides(m.dye));
            let glow = lit(hue, 0.2);
            s.stand(&m.cut, &eye, (turned(-hx, hy, 0.0), [0.0, -turn, tilt], m.cap), 0.2, side, |p| {
                let c = mix(coat.at(p), [26, 34, 74], 0.16);
                // What gets round the door catches their edges.
                mix(c, glow, 0.5 * leak * (1.0 - p.deep) * p.n[0].abs().max(p.n[1].abs()))
            });
        }
    }
}

/// Every dye as plastic: a letter's front, and its sides.
fn candy(i: usize) -> &'static Finish {
    static ALL: std::sync::OnceLock<Vec<Finish>> = std::sync::OnceLock::new();
    &ALL.get_or_init(|| DYES.iter().map(|c| Finish::candy(lit(*c, 0.08))).collect())[i % 7]
}

fn sides(i: usize) -> &'static Finish {
    static ALL: std::sync::OnceLock<Vec<Finish>> = std::sync::OnceLock::new();
    &ALL.get_or_init(|| DYES.iter().map(|c| { let c = *c; Finish::new(move |_, y| lit(c, -0.45 - 0.25 * y)) }).collect())[i % 7]
}

/// The light in the kitchen: the Moon's, mostly, from the right.
const KITCHEN: [[f32; 3]; 6] = [[0.88, 0.94, 1.02], [0.34, 0.38, 0.52], [0.66, 0.72, 0.84], [0.25, 0.26, 0.34], [0.5, 0.52, 0.6], [0.64, 0.70, 0.78]];
/// And in the fridge with the bulb on: from everywhere, and none of it kind.
const BY_BULB: [[f32; 3]; 6] = [[1.00, 1.00, 0.97], [0.96, 0.97, 0.96], [0.98, 0.955, 0.90], [0.66, 0.66, 0.64], [0.80, 0.81, 0.80], [0.96, 0.94, 0.90]];
const FROM_BULB: V3 = [-0.14, 0.86, -0.42];

/// A mesh, moved up.
fn lifted(m: &mut Mesh, by: f32) {
    for f in m {
        f.pts.iter_mut().chain(&mut f.obj).for_each(|p| p[1] += by);
    }
}

/// Where a point of the shut door is once it's `turn`ed on its hinge.
fn about(p: V3, turn: f32) -> V3 {
    let (sn, cs) = turn.sin_cos();
    let (x, z) = (p[0] - WIDE, p[2] - DOOR.0);
    [WIDE + x * cs + z * sn, p[1], DOOR.0 + z * cs - x * sn]
}

/// `faces` of the door, `turn`ed open that far.
fn swung(faces: &[Face], turn: f32) -> Mesh {
    faces.iter().map(|f| {
        let pts = f.pts.map(|p| about(p, -turn));
        let n = sub(about(add([WIDE, 0.0, DOOR.0], f.n), -turn), [WIDE, 0.0, DOOR.0]);
        Face { pts, n, obj: pts, ..*f }
    }).collect()
}

/// A box with round corners, `hx` to each side of the middle and from `lo` up to `hi`: its outline, `each` steps to a corner, anticlockwise from
/// its low right.
fn outline(hx: f32, lo: f32, hi: f32, r: f32, each: usize) -> Vec<P> {
    let mut out = Vec::with_capacity(4 * (each + 1));
    for (i, (x, y)) in [(hx - r, lo + r), (hx - r, hi - r), (-hx + r, hi - r), (-hx + r, lo + r)].into_iter().enumerate() {
        for k in 0..=each {
            let (sn, cs) = ((i as f32 - 1.0 + k as f32 / each as f32) * FRAC_PI_2).sin_cos();
            out.push((x + r * cs, y + r * sn));
        }
    }
    out
}

/// How far from its middle a box like that goes at height `y`.
fn across(hx: f32, lo: f32, hi: f32, r: f32, y: f32) -> f32 {
    let d = (lo + r - y).max(y - hi + r).clamp(0.0, r);
    hx - r + (r * r - d * d).max(0.0).sqrt()
}

/// A round-cornered box's front at `z`, in strips from `lo` to `hi`, each as `of` has it at its height.
#[allow(clippy::too_many_arguments)]
fn face_of(hx: f32, lo: f32, hi: f32, r: f32, z: f32, rows: usize, way: f32, of: impl Fn(f32) -> Mat) -> Mesh {
    // Closer together where it's round.
    let mut ys: Vec<f32> = (0..=6).flat_map(|i| { let a = i as f32 / 6.0 * FRAC_PI_2; [lo + r * (1.0 - a.cos()), hi - r * (1.0 - a.cos())] }).collect();
    ys.extend((1..rows).map(|i| lerp(lo + r, hi - r, i as f32 / rows as f32)));
    ys.sort_by(f32::total_cmp);
    ys.windows(2).filter(|w| w[1] - w[0] > 1e-3).map(|w| {
        let (a, b) = (across(hx, lo, hi, r, w[0]), across(hx, lo, hi, r, w[1]));
        quad([[-a, w[0], z], [a, w[0], z], [b, w[1], z], [-b, w[1], z]], [0.0, 0.0, way], of((w[0] + w[1]) / 2.0))
    }).collect()
}

/// The door from the kitchen: enamel, a handle, and a badge.
fn door_front(small: bool) -> Mesh {
    let (top, foot) = ([102, 124, 166], [50, 64, 100]);
    let of = |y: f32| mix(foot, top, span(y, LOW, TOP - LOW));
    let mut out = face_of(WIDE - 0.5, LOW + 0.5, TOP - 0.5, 1.8, DOOR.1, 26, -1.0, |y| color(of(y)));
    let each = if small { 2 } else { 6 };
    let rings = [(0.0f32, DOOR.0), (0.0, DOOR.1 + 0.62), (0.14, DOOR.1 + 0.24), (0.5, DOOR.1)];
    for two in rings.windows(2) {
        let ring = |(i, z): (f32, f32)| -> Vec<V3> { outline(WIDE - i, LOW + i, TOP - i, 2.2 - 0.8 * i, each).into_iter().map(|(x, y)| [x, y, z]).collect() };
        let (a, b) = (ring(two[0]), ring(two[1]));
        for i in 0..a.len() {
            let j = (i + 1) % a.len();
            let mid = mul(add(a[i], b[j]), 0.5);
            let toward = [mid[0], mid[1] - 0.5, if two[1].0 > 0.0 { -7.0 } else { 0.0 }];
            out.push(quad([a[i], a[j], b[j], b[i]], toward, color(lit(of(mid[1]), if two[1].0 > 0.3 { 0.10 } else { -0.05 }))));
        }
    }
    if small {
        return out;
    }
    // The handle: a chrome bar on two feet.
    let chrome = [150, 166, 196];
    for (dz, half, c) in [(-0.95f32, 0.30f32, chrome), (-1.16, 0.14, [226, 236, 252])] {
        out.extend(rod([-6.9, -8.2, DOOR.1 + dz], [-6.9, 0.6, DOOR.1 + dz], half, color(c)));
    }
    for y in [-7.5f32, -0.1] {
        out.extend(slab([-7.2, y - 0.4, DOOR.1 - 0.9], [-6.6, y + 0.4, DOOR.1], color(lit(chrome, -0.3))));
    }
    // Moonlight, through the window's four panes.
    for (x0, x1) in [(1.4f32, 4.2f32), (4.7, 7.5)] {
        for (y0, y1) in [(-9.6f32, -5.4f32), (-4.9, -0.7)] {
            let p = |x: f32, y: f32| [x, y + (x - 4.5) * 0.42, DOOR.1 - 0.015];
            out.push(quad([p(x0, y0), p(x1, y0), p(x1, y1), p(x0, y1)], [0.0, 0.0, -1.0], color(lit(of(y0), 0.22))));
        }
    }
    out
}

/// What gets round it: a line all the way, as bright as `k`.
fn gap(c: Rgb, k: f32, small: bool) -> Mesh {
    let each = if small { 2 } else { 6 };
    let (a, b) = (outline(WIDE + if small { 0.75 } else { 0.10 }, LOW - 0.10, TOP + 0.10, 2.3, each), outline(WIDE - 0.3, LOW + 0.3, TOP - 0.3, 2.0, each));
    let z = DOOR.0 + 0.1;
    let c = color(mix([10, 12, 24], lit(c, 0.35 * k.min(1.0)), k.min(1.0))).unlit();
    (0..a.len()).map(|i| {
        let j = (i + 1) % a.len();
        quad([[a[i].0, a[i].1, z], [a[j].0, a[j].1, z], [b[j].0, b[j].1, z], [b[i].0, b[i].1, z]], [0.0, 0.0, -1.0], c)
    }).collect()
}

/// A bend of tube along `run`, as thick at each as it says.
fn hose(run: &[(V3, f32)], n: usize, c: Rgb) -> Mesh {
    let mut out = Mesh::new();
    let ring = |i: usize| -> Vec<V3> {
        let (p, r) = run[i];
        let along = live::unit(sub(run[(i + 1).min(run.len() - 1)].0, run[i.saturating_sub(1)].0));
        let side = live::unit(pms_draw::solid::cross(along, if along[2].abs() > 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 0.0, 1.0] }));
        let up = pms_draw::solid::cross(side, along);
        (0..n).map(|k| { let (sn, cs) = (k as f32 / n as f32 * TAU).sin_cos(); add(p, add(mul(side, r * cs), mul(up, r * sn))) }).collect()
    };
    for i in 0..run.len().saturating_sub(1) {
        let (a, b) = (ring(i), ring(i + 1));
        let mid = mul(add(run[i].0, run[i + 1].0), 0.5);
        for k in 0..n {
            let j = (k + 1) % n;
            let four = [a[k], a[j], b[j], b[k]];
            out.push(quad(four, sub(mul(add(a[k], b[j]), 0.5), mid), color(c).bent([TAU / n as f32, 0.0])));
        }
    }
    out
}

/// On top of the fridge, asleep: its tail hangs down the door, and its tip keeps time. It opens an eye when the music stops.
fn cat(b: f32, t: f32, awake: bool, small: bool) -> Mesh {
    const COAT: Rgb = [54, 58, 86];
    let breath = 0.10 * (t * 1.3).sin();
    let n = if small { 6 } else { 14 };
    let mut out = blob([1.6, TOP + 2.0 + breath * 0.5, 4.0], [5.4, 2.3 + breath, 3.4], n, COAT);
    out.extend(blob([4.2, TOP + 2.1 + breath * 0.5, 3.6], [3.0, 2.5 + breath, 3.0], n, COAT));
    let head = [-3.6, TOP + 1.75, 1.2];
    out.extend(blob(head, [1.9, 1.6, 1.7], n, COAT));
    out.extend(blob(add(head, [-0.7, -0.55, -0.9]), [0.9, 0.6, 0.8], n.min(10), COAT));
    for side in [-1.0f32, 1.0] {
        let foot = add(head, [side * 1.05 - 0.1, 1.05, 0.0]);
        let ear = [add(foot, [-0.62, 0.0, -0.1]), add(foot, [0.62, 0.0, 0.1]), add(foot, [side * 0.35, 1.5, 0.1])];
        out.push(quad([ear[0], ear[1], ear[2], ear[2]], [0.0, 0.0, -1.0], color(lit(COAT, 0.05))));
        if !small {
            // Shut, but for the near one when it's gone quiet.
            let eye = add(head, [side * 0.72 - 0.25, 0.12, -1.62 + 0.10 * side.abs()]);
            let (h, c) = if awake && side < 0.0 { (0.30, color([120, 180, 54]).unlit()) } else { (0.05, color([6, 7, 14]).unlit()) };
            out.push(quad([add(eye, [-0.42, -h, 0.0]), add(eye, [0.42, -h, 0.0]), add(eye, [0.36, h, 0.0]), add(eye, [-0.36, h, 0.0])], [0.0, 0.0, -1.0], c));
            if awake && side < 0.0 {
                out.push(quad([add(eye, [-0.09, -0.28, -0.04]), add(eye, [0.09, -0.28, -0.04]), add(eye, [0.09, 0.28, -0.04]), add(eye, [-0.09, 0.28, -0.04])], [0.0, 0.0, -1.0], color([4, 6, 10]).unlit()));
            }
        }
    }
    out.extend(blob([-4.6, TOP + 0.45, -0.4], [1.5, 0.45, 0.6], n.min(10), COAT));
    // The tail: off its back, over the edge, and down; its last third lifts between beats and comes down on them.
    let up = (1.0 - (b.fract() * 1.0).clamp(0.0, 1.0)).powi(3);
    let curl = 0.95 - 1.15 * up;
    let mut run = vec![([6.0, TOP + 1.5, 3.6], 0.56), ([6.5, TOP + 1.0, 1.0], 0.50), ([6.5, TOP + 0.55, -1.6], 0.45)];
    let mut p: V3 = [6.45, TOP - 0.1, -3.30];
    let mut way = 0.02f32;
    for i in 0..if small { 6 } else { 14 } {
        let k = i as f32 / 13.0;
        run.push((p, 0.42 - 0.14 * k));
        way += if k > 0.55 { curl * 0.22 } else { 0.012 * (t * 0.9 + k * 3.0).sin() };
        let step = if small { 1.5 } else { 0.72 };
        p = add(p, [-step * way.sin(), -step * way.cos(), 0.0]);
    }
    run.push((p, 0.10));
    out.extend(hose(&run, if small { 4 } else { 9 }, COAT));
    out
}

/// The kitchen: tiles, a worktop with what's been left on it, and the fridge's own sides.
fn kitchen(small: bool) -> Mesh {
    let mut out = Mesh::new();
    if small {
        out.extend(slab([-90.0, FLOOR - 0.1, -80.0], [90.0, FLOOR, WALL], color([30, 38, 62])));
        out.push(quad([[-90.0, FLOOR, WALL], [90.0, FLOOR, WALL], [90.0, 60.0, WALL], [-90.0, 60.0, WALL]], [0.0, 0.0, -1.0], color([14, 20, 36])));
        return out;
    }
    // The floor, a tile of it 15 cm.
    const TILE: f32 = 4.2;
    for j in 0..19 {
        for i in 0..28 {
            let (x, z) = ((i as f32 - 14.0) * TILE, WALL - (j + 1) as f32 * TILE);
            let c = if (i + j) % 2 == 0 { [38, 48, 76] } else { [24, 31, 52] };
            out.push(quad([[x, FLOOR, z], [x + TILE, FLOOR, z], [x + TILE, FLOOR, z + TILE], [x, FLOOR, z + TILE]], [0.0, 1.0, 0.0], color(lit(c, 0.05 * (chance((j * 28 + i) as u32, 61) - 0.5)))));
        }
    }
    // The wall: tiled as high as anybody splashes, and paint over that.
    let wall = |x0: f32, y0: f32, x1: f32, y1: f32, c: Rgb| quad([[x0, y0, WALL], [x1, y0, WALL], [x1, y1, WALL], [x0, y1, WALL]], [0.0, 0.0, -1.0], color(c));
    out.push(wall(-64.0, 21.0, 64.0, 64.0, [15, 21, 38]));
    out.push(wall(-64.0, 20.0, 64.0, 21.0, [36, 46, 74]));
    const EACH: f32 = 3.4;
    for j in 0..10 {
        for i in 0..36 {
            let (x, y) = ((i as f32 - 18.0) * EACH + if j % 2 == 0 { 0.0 } else { EACH / 2.0 }, 20.0 - (j + 1) as f32 * EACH);
            let c = lit([26, 36, 62], 0.10 * (chance((j * 36 + i) as u32, 62) - 0.4));
            out.push(wall(x + 0.09, y + 0.09, x + EACH - 0.09, y + EACH - 0.09, c));
        }
    }
    out.push(quad([[-64.0, FLOOR, WALL + 0.1], [64.0, FLOOR, WALL + 0.1], [64.0, 21.0, WALL + 0.1], [-64.0, 21.0, WALL + 0.1]], [0.0, 0.0, -1.0], color([12, 16, 30])));
    // The Moon, through the window: on the wall.
    for (x0, x1) in [(14.0f32, 21.5f32), (23.0, 30.5)] {
        for (y0, y1) in [(-4.0f32, 5.6f32), (7.0, 16.6)] {
            let p = |x: f32, y: f32| [x, y + (x - 22.0) * 0.42, WALL - 0.05];
            out.push(quad([p(x0, y0), p(x1, y0), p(x1, y1), p(x0, y1)], [0.0, 0.0, -1.0], color([58, 78, 124])));
        }
    }
    // The worktop beside it, its doors, and a mug and a kettle.
    let (from, to, high) = (-64.0f32, -11.2f32, 9.4f32);
    out.extend(slab([from, high - 1.1, -1.6], [to, high, WALL], color([66, 76, 104])));
    out.extend(slab([from, FLOOR + 2.4, 0.0], [to, high - 1.1, WALL], color([34, 44, 72])));
    out.extend(slab([from, FLOOR, 2.0], [to, FLOOR + 2.4, WALL], color([12, 15, 28])));
    for i in 0..4 {
        let x = to - 0.6 - (i + 1) as f32 * 12.0;
        for (y0, y1) in [(FLOOR + 3.0, 2.6f32), (3.4, high - 1.7)] {
            out.extend(slab([x, y0, -0.5], [x + 11.4, y1, 0.0], color([42, 54, 86])));
            out.extend(slab([x + 4.0, y1 - 1.3, -1.0], [x + 7.4, y1 - 0.9, -0.5], color([120, 134, 164])));
        }
    }
    let mug = [-17.0, high, 5.0];
    out.extend(lathe(mug, &[(1.35, 0.0), (1.4, 0.2), (1.4, 3.0), (1.25, 3.0), (1.2, 2.4)], 16, |_, _| color([128, 60, 74])));
    out.extend(hose(&(0..=8).map(|i| { let (sn, cs) = (i as f32 / 8.0 * PI).sin_cos(); (add(mug, [1.35 + 0.8 * sn, 1.5 + 0.85 * cs, 0.0]), 0.18) }).collect::<Vec<_>>(), 6, [128, 60, 74]));
    let kettle = [-27.0, high, 7.0];
    out.extend(lathe(kettle, &[(3.0, 0.0), (3.2, 0.5), (2.9, 3.0), (2.0, 4.8), (0.9, 5.5), (0.5, 5.6), (0.5, 6.2), (0.0, 6.4)], 20, |_, _| color([92, 106, 136])));
    out.extend(hose(&(0..=10).map(|i| { let (sn, cs) = (i as f32 / 10.0 * PI).sin_cos(); (add(kettle, [2.6 * cs, 4.6 + 3.2 * sn, 0.0]), 0.28) }).collect::<Vec<_>>(), 6, [30, 34, 52]));
    out.extend(hose(&[(add(kettle, [2.6, 1.8, 0.0]), 0.7), (add(kettle, [4.2, 3.4, 0.0]), 0.5), (add(kettle, [4.9, 4.9, 0.0]), 0.36)], 8, [92, 106, 136]));
    out.extend(case());
    out
}

/// The fridge's own sides, its feet, and the dark of its top.
fn case() -> Mesh {
    let mut out = Mesh::new();
    let ring = outline(WIDE, LOW, TOP, 2.2, 6);
    for i in 0..ring.len() {
        let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
        out.push(quad([[a.0, a.1, DOOR.0 + 0.35], [b.0, b.1, DOOR.0 + 0.35], [b.0, b.1, WALL - 0.5], [a.0, a.1, WALL - 0.5]], [a.0 + b.0, a.1 + b.1 - 1.0, 0.0], color([62, 78, 112])));
    }
    for x in [-7.0f32, 6.0] {
        out.extend(slab([x, FLOOR, 0.0], [x + 1.0, LOW, 1.0], color([16, 18, 28])));
    }
    out
}

/// Something turned on a lathe: `run` is how far out it is and how high, from its foot up; `of` what each part's of, by which row and how far
/// round (0 to 1) it is.
fn lathe(at: V3, run: &[(f32, f32)], n: usize, of: impl Fn(usize, f32) -> Mat) -> Mesh {
    let mut out = Mesh::with_capacity(n * run.len());
    for (row, w) in run.windows(2).enumerate() {
        let p = |i: usize, (r, y): (f32, f32)| { let (sn, cs) = (i as f32 / n as f32 * TAU).sin_cos(); add(at, [r * sn, y, r * cs]) };
        let (dr, dy) = (w[1].0 - w[0].0, w[1].1 - w[0].1);
        for i in 0..n {
            let (sn, cs) = ((i as f32 + 0.5) / n as f32 * TAU).sin_cos();
            // Out, by the slope of it there.
            let toward = [dy * sn, -dr, dy * cs];
            let pts = if w[0].0 > 1e-4 { [p(i, w[0]), p(i + 1, w[0]), p(i + 1, w[1]), p(i, w[1])] } else { [p(i, w[1]), p(i + 1, w[1]), p(i, w[0]), p(i, w[0])] };
            out.push(quad(pts, toward, { let m = of(row, (i as f32 + 0.5) / n as f32); if m.lit { m.bent([TAU / n as f32, 0.0]) } else { m } }));
        }
    }
    out
}

// --- What's on the shelf ---------------------------------------------------------------------------------------------------------------------

/// How the bulb lights the fridge's own white: at `p`, facing `n`, 0 to 1.
fn by_bulb(p: V3, n: V3) -> f32 {
    let to = sub([0.4, HIGH - 0.4, 3.0], p);
    let far = live::length(to).max(0.3);
    let facing = (dot(n, to) / far).max(0.0);
    // Darker in its corners, where less gets in.
    let corner = |d: f32, wide: f32| 1.0 - 0.30 * (-(d.max(0.0) / wide).powi(2)).exp();
    let shut = |i: usize| if n[i].abs() > 0.7 { 1.0 } else { 0.0 };
    let mut k = 0.60 + 0.52 * facing / (1.0 + 0.010 * far * far);
    k *= lerp(corner(DEEP - p[2], 1.5), 1.0, shut(2));
    k *= lerp(corner(HALF - p[0].abs(), 1.0), 1.0, shut(0));
    k *= lerp(corner(p[1], 0.9) * corner(HIGH - p[1], 0.7), 1.0, shut(1));
    k.clamp(0.0, 1.0)
}

fn white(k: f32) -> Rgb {
    mix([168, 188, 190], [255, 254, 246], k)
}

/// The shelf's walls, floor and ceiling: what a fridge is all of one piece of.
fn liner(by: By, small: bool, shade: &dyn Fn(f32, f32) -> f32) -> Mesh {
    let mut out = Mesh::new();
    let plastic = |p: V3, n: V3, k: f32| match by {
        By::Bulb => color(white(by_bulb(p, n) * k)).unlit(),
        By::Show => color(if n[1] > 0.7 { [120, 130, 146] } else { mix([110, 122, 134], [150, 162, 172], k) }),
    };
    let each = if small { 2 } else { 6 };
    let mut ring = outline(HALF, 0.0, HIGH, ROUND, each);
    ring.push(ring[0]);
    let deep = if small { 1 } else { 14 };
    for w in ring.windows(2) {
        let (a, b) = (w[0], w[1]);
        let flat = live::unit([-(b.1 - a.1), b.0 - a.0, 0.0]);
        let floor = (b.1 - a.1).abs() < 1e-3 && a.1 < 1.0;
        let long = (a.0 - b.0).hypot(a.1 - b.1);
        let (n, m) = if small { (1, 1) } else if floor { (44, 40) } else { ((long / 0.6).ceil().max(1.0) as usize, deep) };
        for i in 0..n {
            let at = |k: usize| (lerp(a.0, b.0, k as f32 / n as f32), lerp(a.1, b.1, k as f32 / n as f32));
            let (p, q) = (at(i), at(i + 1));
            for j in 0..m {
                let (z0, z1) = (if j == 0 { -0.03 } else { DEEP * j as f32 / m as f32 }, DEEP * (j + 1) as f32 / m as f32);
                let mid = [(p.0 + q.0) / 2.0, (p.1 + q.1) / 2.0, (z0 + z1) / 2.0];
                let k = if floor { shade(mid[0], mid[2]) } else { 1.0 };
                out.push(quad([[p.0, p.1, z0], [q.0, q.1, z0], [q.0, q.1, z1], [p.0, p.1, z1]], flat, plastic(mid, flat, k)));
            }
        }
    }
    if !small {
        // And what it's set in, for its seams.
        let seam = match by { By::Bulb => color(white(0.72)).unlit(), By::Show => color([90, 100, 108]) };
        let (x, y) = (HALF + 0.03, HIGH + 0.03);
        out.push(quad([[-x, -0.03, DEEP + 0.03], [x, -0.03, DEEP + 0.03], [x, y, DEEP + 0.03], [-x, y, DEEP + 0.03]], [0.0, 0.0, -1.0], seam));
    }
    // The back, ribbed.
    let (ribs, rows) = if small { (1, 1) } else { (46, 14) };
    for i in 0..ribs {
        let (x0, x1) = (lerp(-HALF, HALF, i as f32 / ribs as f32), lerp(-HALF, HALF, (i + 1) as f32 / ribs as f32));
        let foot = |x: f32| if small { 0.0 } else { let d = (x.abs() - HALF + ROUND).max(0.0); ROUND - (ROUND * ROUND - d * d).max(0.0).sqrt() };
        let lean = if small { 0.0 } else if i % 2 == 0 { 0.35 } else { -0.35 };
        let n = live::unit([lean, 0.0, -1.0]);
        for j in 0..rows {
            let y = |x: f32, j: usize| lerp(foot(x), HIGH - foot(x), j as f32 / rows as f32);
            let pts = [[x0, y(x0, j), DEEP], [x1, y(x1, j), DEEP], [x1, y(x1, j + 1), DEEP], [x0, y(x0, j + 1), DEEP]];
            let mid = mul(add(pts[0], pts[2]), 0.5);
            let mut f = quad(pts, [0.0, 0.0, -1.0], plastic(mid, [0.0, 0.0, -1.0], if i % 2 == 0 { 1.0 } else { 0.94 }));
            f.n = n;
            out.push(f);
        }
    }
    out
}

/// Where the cheese has holes: along the edge of its top, in its front, and on it.
const BITES: [(V3, f32); 15] = [
    ([-2.1, DECK + 0.05, EDGE - 0.02], 0.62),
    ([-0.3, DECK + 0.20, EDGE - 0.10], 0.50),
    ([3.35, DECK + 0.10, EDGE + 0.02], 0.70),
    ([5.05, DECK + 0.05, EDGE - 0.15], 0.52),
    ([-1.35, 0.48, EDGE - 0.10], 0.40),
    ([0.65, 0.40, EDGE - 0.05], 0.34),
    ([1.55, 0.86, EDGE - 0.10], 0.24),
    ([2.30, 0.34, EDGE - 0.12], 0.30),
    ([4.55, 0.50, EDGE - 0.08], 0.42),
    ([-2.6, 0.36, EDGE - 0.10], 0.28),
    ([5.35, 0.42, EDGE - 0.10], 0.26),
    ([-1.6, DECK + 0.16, 9.9], 0.46),
    ([5.1, DECK + 0.14, 9.3], 0.42),
    ([0.2, DECK + 0.10, 10.2], 0.30),
    ([3.3, DECK + 0.12, 10.3], 0.36),
];

/// The stage: a block of cheese, with its holes in it; or a cake, sponge and jam and icing that's run.
fn stage(night: Night, small: bool) -> Mesh {
    let mut out = Mesh::new();
    if small {
        let (top, front) = if night == Night::Leftovers { (CHEESE, CHEESE) } else { (PINK, [206, 150, 96]) };
        out.extend(pms_draw::solid::cube([STAGE.0, 0.0, EDGE], [STAGE.1, DECK, DEEP], pms_draw::solid::one(pms_draw::solid::Side::Top, color(lit(top, -0.06)).unlit(), color(lit(front, -0.30)).unlit()), false));
        return out;
    }
    let cheese = night == Night::Leftovers;
    let bites: &[(V3, f32)] = if cheese { &BITES } else { &[] };
    // How far down from its top, or in from its front, it's gone at a place.
    let down = |x: f32, z: f32| bites.iter().map(|(c, r)| { let d = r * r - (x - c[0]).powi(2) - (z - c[2]).powi(2); if d > 0.0 && c[1] + d.sqrt() > DECK { DECK - (c[1] - d.sqrt()) } else { 0.0 } }).fold(0.0, f32::max);
    let in_by = |x: f32, y: f32| bites.iter().map(|(c, r)| { let d = r * r - (x - c[0]).powi(2) - (y - c[1]).powi(2); if d > 0.0 { c[2] + d.sqrt() - EDGE } else { 0.0 } }).fold(0.0, f32::max);
    // A corner that's near a hole's rim is moved onto it, or the rim would go up and down in steps.
    let onto = |a: f32, b: f32, (ca, cb): P, r2: f32, near: f32| -> P {
        let (da, db) = (a - ca, b - cb);
        let far = da.hypot(db);
        if r2 > 0.0 && far > 1e-3 && (far - r2.sqrt()).abs() < near { let k = r2.sqrt() / far; (ca + da * k, cb + db * k) } else { (a, b) }
    };
    let on_top = |x: f32, z: f32, near: f32| bites.iter().fold((x, z), |(x, z), (c, r)| onto(x, z, (c[0], c[2]), r * r - (DECK - c[1]).powi(2), near));
    let on_front = |x: f32, y: f32| bites.iter().fold((x, y), |(x, y), (c, r)| onto(x, y, (c[0], c[1]), r * r - (EDGE - c[2]).powi(2), 0.045));
    // And along the edge between the two, only along it.
    let on_edge = |x: f32| bites.iter().fold(x, |x, (c, r)| {
        let half = r * r - (DECK - c[1]).powi(2) - (EDGE - c[2]).powi(2);
        if half > 0.0 && ((x - c[0]).abs() - half.sqrt()).abs() < 0.036 { c[0] + half.sqrt().copysign(x - c[0]) } else { x }
    });
    let across = 124;
    let xs: Vec<f32> = (0..=across).map(|i| on_edge(lerp(STAGE.0, STAGE.1, i as f32 / across as f32))).collect();
    let deep: Vec<f32> = (0..=12).map(|i| i as f32 * 0.085).chain((1..=22).map(|i| 1.02 + (DEEP - EDGE - 1.02) * i as f32 / 22.0)).collect();
    let hole = |d: f32| if cheese { mix(CHEESE, HOLES, (d * 2.6).min(1.0)) } else { PINK };
    for w in xs.windows(2) {
        for z in deep.windows(2) {
            let p = |x: f32, z: f32| {
                let (x, z) = if z > 0.0 && z < DEEP - EDGE - 0.01 && x > STAGE.0 && x < STAGE.1 { on_top(x, EDGE + z, if z > 1.0 { 0.062 } else { 0.046 }) } else { (x, EDGE + z) };
                [x, DECK - down(x, z).min(DECK - 0.1), z]
            };
            let four = [p(w[0], z[0]), p(w[1], z[0]), p(w[1], z[1]), p(w[0], z[1])];
            let d = four.iter().map(|p| DECK - p[1]).sum::<f32>() / 4.0;
            out.push(quad(four, [0.0, 1.0, 0.0], color(hole(d))));
        }
        let rows = if cheese { 16 } else { 1 };
        for j in 0..rows {
            let p = |x: f32, k: usize| {
                let y = (DECK - down(x, EDGE).min(DECK - 0.1)) * k as f32 / rows as f32;
                let (x, y) = if k > 0 && k < rows && x > STAGE.0 && x < STAGE.1 { on_front(x, y) } else { (x, y) };
                [x, y, EDGE + if k < rows { in_by(x, y) } else { 0.0 }]
            };
            if cheese {
                let four = [p(w[0], j), p(w[1], j), p(w[1], j + 1), p(w[0], j + 1)];
                let d = four.iter().map(|p| p[2] - EDGE).sum::<f32>() / 4.0;
                out.push(quad(four, [0.0, 0.0, -1.0], color(lit(hole(d), -0.04))));
                continue;
            }
            // The icing, and how far it's run; the sponge, and its jam.
            let run = |x: f32| { let k = (x * 1.9).sin() * 0.5 + 0.5; 0.30 + 0.34 * k * k * (0.6 + 0.4 * (x * 0.77 + 1.0).sin()) };
            let strip = |a: (f32, f32), b: (f32, f32), z: f32, c: Rgb| quad([[w[0], a.0, z], [w[1], a.1, z], [w[1], b.1, z], [w[0], b.0, z]], [0.0, 0.0, -1.0], color(c));
            for (y0, y1, c) in [(0.0f32, 0.42f32, [222, 172, 108]), (0.42, 0.56, [186, 30, 52]), (0.56, DECK, [226, 178, 114])] {
                out.push(strip((y0, y0), (y1, y1), EDGE, c));
            }
            out.push(strip((DECK - run(w[0]), DECK - run(w[1])), (DECK, DECK), EDGE - 0.09, PINK));
            out.push(quad([[w[0], DECK, EDGE - 0.09], [w[1], DECK, EDGE - 0.09], [w[1], DECK, EDGE], [w[0], DECK, EDGE]], [0.0, 1.0, 0.0], color(lit(PINK, 0.2))));
        }
    }
    let side = color(if cheese { lit(CHEESE, -0.12) } else { [214, 164, 102] });
    for (x, way) in [(STAGE.0, -1.0f32), (STAGE.1, 1.0)] {
        out.push(quad([[x, 0.0, EDGE], [x, 0.0, DEEP], [x, DECK, DEEP], [x, DECK, EDGE]], [way, 0.0, 0.0], side));
    }
    out
}

/// The carton: what's on the big screen.
fn carton(small: bool) -> Mesh {
    let ([x, _, z], (w, h, top)) = (CARTON, (CARTON_WIDE, CARTON_TALL.0, CARTON_TALL.1));
    let (paper, blue) = (color([246, 238, 218]), color([26, 92, 178]));
    let mut out = pms_draw::solid::cube([x, 0.0, z], [x + w, h, z + w], pms_draw::solid::all(paper), false);
    let peak = [x, top - 0.55, z + w / 2.0];
    // Its roof, and the fin along it.
    out.push(quad([[x, h, z], [x + w, h, z], [x + w, peak[1], peak[2]], peak], [0.0, 0.5, -1.0], blue));
    out.push(quad([[x, h, z + w], [x + w, h, z + w], [x + w, peak[1], peak[2]], peak], [0.0, 0.5, 1.0], blue));
    for (side, way) in [(x, -1.0f32), (x + w, 1.0)] {
        out.push(quad([[side, h, z], [side, h, z + w], [side - way * 0.02, peak[1], peak[2]], [side - way * 0.02, peak[1], peak[2]]], [way, 0.3, 0.0], color(lit([26, 92, 178], -0.2))));
    }
    out.extend(slab([x, peak[1] - 0.1, peak[2] - 0.09], [x + w, top, peak[2] + 0.09], color([232, 228, 214])));
    if !small {
        out.push(quad([[x, 0.0, z - 0.02], [x + w, 0.0, z - 0.02], [x + w, h, z - 0.02], [x, h, z - 0.02]], [0.0, 0.0, -1.0], color(WHITE).shows(0, ON_CARTON, false)));
    }
    out
}

/// The shelf overhead, of white wire: what the lamps hang from.
fn wires(small: bool) -> Mesh {
    let mut out = Mesh::new();
    if small {
        return out;
    }
    let wire = color([206, 218, 224]);
    for i in 0..27 {
        let x = lerp(-HALF + 0.2, HALF - 0.2, i as f32 / 26.0);
        out.extend(rod([x, HIGH - 1.05, 0.7], [x, HIGH - 1.05, DEEP - 0.1], 0.035, wire));
    }
    for z in [0.7f32, 4.2, 7.6, DEEP - 0.1] {
        out.extend(rod([-HALF, HIGH - 1.13, z], [HALF, HIGH - 1.13, z], 0.07, wire));
    }
    out
}

/// Where a lamp hangs: six crown caps, under the wire.
fn cap(i: usize) -> V3 {
    [lerp(-4.9, 5.2, i as f32 / 5.0), HIGH - 1.75, if i % 2 == 0 { 6.3 } else { 5.5 }]
}

const CAPS: [Rgb; 6] = [[206, 48, 46], [226, 230, 234], [42, 122, 74], [232, 176, 54], [44, 88, 170], [222, 106, 44]];

/// The caps: each a lamp, its light in what's inside it.
fn caps(aims: &[V3; 6], shine: Option<Rgb>) -> Mesh {
    let mut out = Mesh::new();
    for (i, aim) in aims.iter().enumerate() {
        let at = cap(i);
        let way = live::unit(sub(*aim, at));
        let side = live::unit(pms_draw::solid::cross(way, [0.0, 0.0, 1.0]));
        let up = pms_draw::solid::cross(side, way);
        // Crimped all round, twenty-one times.
        let p = |k: usize, r: f32, d: f32| { let (sn, cs) = (k as f32 / 21.0 * TAU).sin_cos(); let r = if k % 2 == 0 { r } else { r * 0.93 }; add(add(at, mul(way, d)), add(mul(side, r * cs), mul(up, r * sn))) };
        let metal = color(CAPS[i]);
        for k in 0..21 {
            let mid = sub(p(k, 1.0, 0.0), at);
            out.push(quad([p(k, 0.36, -0.12), p(k + 1, 0.36, -0.12), p(k + 1, 0.50, 0.14), p(k, 0.50, 0.14)], mid, metal));
            out.push(quad([p(k, 0.36, -0.12), p(k + 1, 0.36, -0.12), add(at, mul(way, -0.15)), add(at, mul(way, -0.15))], mul(way, -1.0), metal));
            let inner = add(at, mul(way, -0.02));
            out.push(quad([p(k, 0.46, 0.10), p(k + 1, 0.46, 0.10), inner, inner], way, shine.map_or(color([206, 206, 198]), |c| color(c).unlit())));
        }
        out.extend(rod(add(at, mul(way, -0.12)), [at[0], HIGH - 1.1, at[2]], 0.03, color([120, 126, 134])));
    }
    out
}

/// How dark the dyes are that it isn't at.
const OFF: f32 = -0.52;

/// The thermostat at `n` (1 to 7): a wheel of the seven dyes, the one it's at lit up, and its pointer. By the bulb it's plastic.
fn dial(n: f32, by: By, kick: f32) -> Mesh {
    let mut out = Mesh::new();
    // 1 is low on the left and 7 low on the right, the long way round, over the top.
    let angle = |n: f32| (n - 4.0) / 7.0 * 5.3;
    let p = |a: f32, r: f32, z: f32| add(SUN, [r * a.sin(), r * a.cos(), z]);
    let at = n.round().clamp(1.0, 7.0) as usize;
    let show = by == By::Show;
    let plain = |c: Rgb| if show { color(c).unlit() } else { color(c) };
    const EACH: usize = 6;
    for i in 1..=7usize {
        let on = show && i == at;
        let c = if on { lit(DYES[i - 1], 0.16 + 0.30 * kick) } else if show { lit(DYES[i - 1], OFF) } else { DYES[i - 1] };
        let (a, b) = (angle(i as f32 - 0.47), angle(i as f32 + 0.47));
        let z = if on { -0.05 } else { 0.0 };
        for k in 0..EACH {
            let (a0, a1) = (lerp(a, b, k as f32 / EACH as f32), lerp(a, b, (k + 1) as f32 / EACH as f32));
            out.push(quad([p(a0, 0.62, z), p(a1, 0.62, z), p(a1, DISC, z), p(a0, DISC, z)], [0.0, 0.0, -1.0], plain(c)));
        }
        let mid = p(angle(i as f32), 1.36, z - 0.02);
        let r = 0.30;
        out.push(quad([add(mid, [-r, -r, 0.0]), add(mid, [r, -r, 0.0]), add(mid, [r, r, 0.0]), add(mid, [-r, r, 0.0])], [0.0, 0.0, -1.0], plain(c).shows(0, on_dial(i - 1, !show || on), false)));
    }
    // Its rim, and what's behind it all.
    let rim = if show { lit(DYES[at - 1], 0.35 + 0.3 * kick) } else { [214, 220, 218] };
    let back = if show { [8, 8, 16] } else { [228, 232, 228] };
    for k in 0..40 {
        let (a0, a1) = (k as f32 / 40.0 * TAU, (k + 1) as f32 / 40.0 * TAU);
        out.push(quad([p(a0, DISC + 0.03, -0.12), p(a1, DISC + 0.03, -0.12), p(a1, DISC + 0.19, -0.12), p(a0, DISC + 0.19, -0.12)], [0.0, 0.0, -1.0], plain(rim)));
        out.push(quad([p(a0, DISC + 0.19, -0.12), p(a1, DISC + 0.19, -0.12), p(a1, DISC + 0.26, 0.25), p(a0, DISC + 0.26, 0.25)], sub(p(a0, 1.0, 0.0), SUN), color([150, 158, 162])));
        out.push(quad([p(a0, DISC + 0.1, 0.04), p(a1, DISC + 0.1, 0.04), add(SUN, [0.0, 0.0, 0.04]), add(SUN, [0.0, 0.0, 0.04])], [0.0, 0.0, -1.0], plain(back)));
        out.push(quad([p(a0, 0.56, -0.30), p(a1, 0.56, -0.30), add(SUN, [0.0, 0.0, -0.34]), add(SUN, [0.0, 0.0, -0.34])], [0.0, 0.0, -1.0], plain(if show { [226, 216, 194] } else { CREAM })));
        out.push(quad([p(a0, 0.56, -0.30), p(a1, 0.56, -0.30), p(a1, 0.60, 0.0), p(a0, 0.60, 0.0)], sub(p(a0, 1.0, 0.0), SUN), plain(if show { [120, 110, 100] } else { [196, 188, 170] })));
    }
    let a = angle(n.clamp(0.8, 7.2));
    let side = [0.17 * a.cos(), -0.17 * a.sin(), 0.0];
    out.push(quad([add(p(a, 0.2, -0.36), side), sub(p(a, 0.2, -0.36), side), p(a, 1.06, -0.36), p(a, 1.06, -0.36)], [0.0, 0.0, -1.0], plain(if show { WHITE } else { [214, 52, 48] })));
    out
}

/// The jellies, as they're wobbling: out of a mold, lit from in them by the show, and by nothing but the bulb when it's on. `view` is the way to
/// who's looking.
fn jellies(me: &Fridge, go: &Go, by: By, view: V3, small: bool) -> Mesh {
    let mut out = Mesh::new();
    let since = me.since(go.at);
    let stopped = go.stopped.is_some() || by == By::Bulb;
    let kick = if stopped { 0.0 } else { go.cue.kick };
    let view = live::unit(view);
    let n = if small { 10 } else { 48 };
    // Up its side: how far out and how high, and whether it's fluted there.
    const UP: [(f32, f32, f32); 13] = [(1.42, 0.0, 1.0), (1.40, 0.30, 1.0), (1.33, 0.75, 1.0), (1.22, 1.12, 1.0), (1.08, 1.22, 0.8), (1.02, 1.30, 0.8), (0.98, 1.70, 0.9), (0.90, 2.02, 0.9), (0.72, 2.20, 0.5), (0.60, 2.26, 0.3), (0.52, 2.46, 0.2), (0.34, 2.60, 0.0), (0.0, 2.66, 0.0)];
    for (which, (x, z)) in JELLIES.into_iter().enumerate() {
        // Down on the kick, and then every way but still.
        let amp = if by == By::Bulb { 0.05 * (-(go.at - me.cuts.began) * 0.8).max(-3.0).exp() } else { 0.25 + 0.75 * go.heat };
        let squash = 1.0 - 0.18 * kick * go.heat.max(0.4) + 0.05 * rung(since - 0.06, 5.5, 4.5) * amp;
        let sway = 0.16 * amp * rung(since - 0.02, 4.2, 3.6) * if which == 0 { 1.0 } else { -1.0 };
        let wide = 1.0 / squash.sqrt();
        let p = |i: usize, (r, y, flute): (f32, f32, f32)| -> V3 {
            let a = i as f32 / n as f32 * TAU;
            let r = r * wide * (1.0 + if small { 0.0 } else { 0.055 * flute * (a * 12.0).cos() });
            let y1 = y * squash;
            [x + r * a.sin() + sway * (y / 2.66).powi(2), 0.12 + y1, z + r * a.cos()]
        };
        for w in UP.windows(2) {
            for i in 0..n {
                let pts = [p(i, w[0]), p(i + 1, w[0]), p(i + 1, w[1]), p(i, w[1])];
                let a = (i as f32 + 0.5) / n as f32 * TAU;
                let f = quad(pts, [(w[1].1 - w[0].1).max(0.02) * a.sin(), w[0].0 - w[1].0, (w[1].1 - w[0].1).max(0.02) * a.cos()], color(RED));
                let facing = dot(f.n, view);
                if facing < -0.25 && !small {
                    continue;
                }
                // Light comes through the thick of it, and not at its edges; the lamp in it's at its foot.
                let thick = facing.max(0.0).powf(0.8);
                let high = (w[0].1 + w[1].1) / 5.32;
                let c = match by {
                    By::Show => {
                        let much = 0.30 + 0.45 * go.cue.loud * if stopped { 0.4 } else { 1.0 } + 0.55 * kick;
                        mix(mix([58, 2, 20], [206, 14, 34], thick), [255, 62, 26], (much * thick * (1.15 - 0.95 * high)).clamp(0.0, 1.0) * 0.80)
                    }
                    By::Bulb => mix([150, 8, 28], mix([232, 34, 44], [255, 112, 84], 0.55 * (1.0 - high)), 0.25 + 0.75 * thick),
                };
                // The bulb, or the caps, in its wet side.
                let shine = dot(f.n, live::unit([-0.35, 0.75, view[2] * 0.6])).max(0.0).powi(if small { 8 } else if by == By::Show { 48 } else { 26 });
                out.push(Face { mat: color(mix(c, [255, 214, 196], shine * if by == By::Bulb { 0.80 } else { 0.40 })).unlit(), ..f });
            }
        }
        // The plate it's on.
        out.extend(lathe([x, 0.0, z], &[(1.2, 0.02), (1.85, 0.10), (1.95, 0.20), (1.86, 0.18), (1.3, 0.10), (0.0, 0.10)], if small { 8 } else { 28 }, |_, _| color([236, 240, 240])));
    }
    out
}

/// The tomato at `at`, turned (`spin`, about x, y and z), `n` facets round, lit from the `side` we see: -1 from the door, 1 from the stage.
fn tomato(at: V3, spin: V3, by: By, n: usize, side: f32) -> Mesh {
    let mut out = Mesh::new();
    let place = |m: Mesh, out: &mut Mesh| out.extend(m.into_iter().map(|f| {
        let pts = f.pts.map(|p| add(at, turn(p, spin)));
        Face { pts, n: turn(f.n, spin), obj: pts, ..f }
    }));
    place(blob([0.0; 3], [TOMATO, TOMATO * 0.95, TOMATO], n, [226, 28, 32]), &mut out);
    if by == By::Show {
        // It's never so dark that you'd not see it coming.
        let from = live::unit([0.25, 0.85, 0.5 * side]);
        // And the band's light comes round its edge.
        out.iter_mut().for_each(|f| {
            let edge = 0.55 * (1.0 - f.n[2].abs()).powi(4) * (0.5 + 0.5 * f.n[1]);
            f.mat = color(mix(mix([66, 2, 20], [248, 38, 28], smooth(0.34 + 0.70 * dot(f.n, from))), [255, 138, 84], edge)).unlit();
        });
    }
    // Five leaves, folded down their middles and turned up at their tips, and its stalk.
    let mut leaves = Mesh::new();
    let green = |k: f32| color(lit([92, 168, 50], k)).unlit();
    for i in 0..5 {
        let a = i as f32 / 5.0 * TAU;
        let p = |a: f32, r: f32, y: f32| [TOMATO * r * a.sin(), TOMATO * y, TOMATO * r * a.cos()];
        let (root, fold, tip) = (p(a, 0.04, 1.03), p(a, 0.40, 0.97), p(a + 0.08, 0.86, 0.66));
        for (side, k) in [(-0.36f32, 0.04f32), (0.36, -0.30)] {
            let edge = p(a + side, 0.38, 0.89);
            leaves.push(quad([root, edge, fold, fold], [0.0, 1.0, 0.0], green(k)));
            leaves.push(quad([fold, edge, tip, tip], [0.0, 1.0, 0.0], green(k - 0.06)));
        }
    }
    leaves.extend(rod([0.0, TOMATO * 0.9, 0.0], [0.07, TOMATO * 1.36, 0.03], 0.034, green(-0.35)));
    place(leaves, &mut out);
    // The lamp in its side stays where the lamp is: brightest in its middle.
    let way = live::unit(if by == By::Bulb { [-0.35, 0.72, 0.62 * side] } else { [0.30, 0.80, 0.45 * side] });
    let side = live::unit(pms_draw::solid::cross(way, [0.0, 1.0, 0.0]));
    let up = pms_draw::solid::cross(side, way);
    for (size, c) in [(1.0f32, [250, 104, 84]), (0.72, [255, 168, 146]), (0.45, [255, 236, 226])] {
        let off = TOMATO * (1.018 - 0.006 * size);
        let mid = add(at, mul(way, off));
        let p = |i: usize| { let (sn, cs) = (i as f32 / 16.0 * TAU).sin_cos(); add(at, mul(live::unit(add(way, add(mul(side, 0.34 * size * cs), mul(up, 0.19 * size * sn)))), off)) };
        for i in 0..8 {
            out.push(quad([mid, p(2 * i), p(2 * i + 1), p(2 * i + 2)], way, color(c).unlit()));
        }
    }
    out
}

/// A bottle's side: how far out and how high, of the four kinds there are.
const BOTTLES: [&[(f32, f32)]; 4] = [
    &[(0.54, 0.0), (0.58, 0.15), (0.58, 2.6), (0.47, 3.05), (0.22, 3.5), (0.19, 4.25), (0.25, 4.29), (0.25, 4.48)],
    &[(0.55, 0.0), (0.60, 0.2), (0.56, 1.3), (0.62, 2.4), (0.44, 3.05), (0.32, 3.45), (0.32, 3.75), (0.38, 3.79), (0.38, 4.0)],
    &[(0.46, 0.0), (0.50, 0.2), (0.50, 3.2), (0.25, 3.65), (0.18, 4.0), (0.18, 4.45), (0.23, 4.49), (0.23, 4.64)],
    &[(0.60, 0.0), (0.64, 0.2), (0.64, 2.1), (0.57, 2.6), (0.40, 3.0), (0.40, 3.3), (0.46, 3.34), (0.46, 3.62)],
];

fn bottle_at(i: usize) -> f32 {
    lerp(-5.3, 5.3, i as f32 / 7.0)
}

/// The dyes in their order, as the stage has them: 1 on the left, and milk after 7.
fn bottle_dye(i: usize) -> Rgb {
    if (1..=7).contains(&i) { DYES[7 - i] } else { [246, 232, 196] }
}

/// The bottles in the door, each as full as one of the song's bands, and lit from in them: church glass. `view` is the way to who's looking, and
/// `glow` how much light there is in them.
fn bottles(levels: [f32; 8], view: V3, glow: f32, small: bool) -> Mesh {
    let mut out = Mesh::new();
    let view = live::unit(view);
    let n = if small { 6 } else { 20 };
    for (i, level) in levels.into_iter().enumerate() {
        let kind = BOTTLES[[0, 3, 1, 2, 0, 1, 3, 2][i]];
        let c = bottle_dye(i);
        let full = 0.25 + (kind[kind.len() - 3].1 - 0.4) * level.clamp(0.0, 1.0);
        // Cut where what's in it stops.
        let mut run: Vec<(f32, f32)> = Vec::new();
        for w in kind.windows(2) {
            run.push(w[0]);
            if w[0].1 < full && full < w[1].1 {
                run.push((lerp(w[0].0, w[1].0, (full - w[0].1) / (w[1].1 - w[0].1)), full));
            }
        }
        run.extend(kind.last());
        let at = [bottle_at(i), 0.12, -0.12];
        for (row, w) in run.windows(2).enumerate() {
            let mid = (w[0].1 + w[1].1) / 2.0;
            let cork = row + 2 >= run.len();
            for k in 0..n {
                let p = |k: usize, (r, y): (f32, f32)| { let (sn, cs) = (k as f32 / n as f32 * TAU).sin_cos(); add(at, [r * sn, y, r * cs]) };
                let (sn, cs) = ((k as f32 + 0.5) / n as f32 * TAU).sin_cos();
                let facing = sn * view[0] + cs * view[2];
                if facing < -0.1 {
                    continue;
                }
                // Glass is dark at its edges and has a window in its shoulder.
                let core = facing.max(0.0).powf(0.7);
                let wet = mid < full;
                let c = if cork {
                    mix([40, 34, 30], [216, 208, 196], 0.15 + 0.45 * core)
                } else if wet {
                    // Deepest where there's most of it, and brightest at its foot, where the lamp is.
                    let k = (0.25 + 0.75 * core) * (0.55 + 0.45 * glow);
                    let hot = glow * core * core * (1.0 - 0.55 * mid / full.max(0.1));
                    mix(lit(c, -0.70), mix(mix(c, vivid(c), 0.45 * glow), [255, 250, 232], 0.62 * hot), k)
                } else {
                    mix(lit(c, -0.88), lit(c, -0.52), core * (0.4 + 0.6 * glow))
                };
                let across = sn * view[2] - cs * view[0];
                let streak = (1.0 - ((across - 0.52) / 0.13).abs()).max(0.0);
                let c = if cork { c } else { mix(c, [255, 252, 244], streak * if wet { 0.62 } else { 0.40 }) };
                out.push(quad([p(k, w[0]), p(k + 1, w[0]), p(k + 1, w[1]), p(k, w[1])], [sn, 0.0, cs], color(c).unlit()));
            }
        }
    }
    out
}

/// What the bottles throw on the wall behind them, each as high as what's in it, `power` of it: over whatever color that has.
fn stained(levels: [f32; 8], power: f32) -> Mesh {
    let mut out = Mesh::new();
    const RINGS: [(f32, f32); 5] = [(0.0, 0.60), (0.45, 0.46), (0.80, 0.24), (1.10, 0.08), (1.45, 0.0)];
    for (i, level) in levels.into_iter().enumerate() {
        let (c, high) = (vivid(bottle_dye(i)), 0.9 + 1.5 * level);
        let p = |k: usize, r: f32| { let (sn, cs) = (k as f32 / 12.0 * TAU).sin_cos(); [bottle_at(i) + 0.76 * r * sn, high + 1.25 * r * cs, DOOR.0 + 0.262 + 0.001 * i as f32] };
        for (w, k) in RINGS.windows(2).flat_map(|w| (0..12).map(move |k| (w, k))) {
            // Nothing of it goes under the shelf's edge, or over the one above.
            let four = [p(k, w[0].0), p(k + 1, w[0].0), p(k + 1, w[1].0), p(k, w[1].0)].map(|p| [p[0], p[1].clamp(0.13, RACK - 0.23), p[2]]);
            out.push(quad(four, [0.0, 0.0, 1.0], color(mix(BEHIND, c, (w[0].1 + w[1].1) * 0.62 * (0.35 + 0.65 * level) * power)).unlit()));
        }
    }
    out
}

/// The wall behind the bottles, by the show.
const BEHIND: Rgb = [20, 20, 34];

/// The door's inside: its lining, the egg rack, the shelf the bottles stand on; and the bottles and the eggs, when they're by the bulb, nine of
/// them hatched or none.
fn door(by: By, night: Night, hatched: bool, small: bool) -> Mesh {
    let mut out = Mesh::new();
    let plastic = |k: f32| match by {
        By::Bulb => color(mix([176, 194, 198], [250, 250, 244], k)),
        By::Show => color(mix([52, 58, 74], [96, 104, 122], k)),
    };
    out.extend(face_of(WIDE - 0.05, LOW + 0.05, TOP - 0.05, 2.1, DOOR.0, if small { 4 } else { 20 }, 1.0, |_| plastic(0.55)));
    // The seal, and a panel standing in from it.
    out.extend(face_of(HALF + 0.2, LOW + 1.4, TOP - 1.4, 1.4, DOOR.0 + 0.25, if small { 4 } else { 20 }, 1.0, |y| plastic(0.80 + 0.012 * (y * 0.4).sin())));
    let shelf = |y: f32, lip: f32, out: &mut Mesh| {
        out.extend(slab([-HALF + 0.1, y - 0.22, DOOR.0 + 0.2], [HALF - 0.1, y, 0.62], plastic(0.95)));
        out.extend(slab([-HALF + 0.1, y - 0.22, 0.56], [HALF - 0.1, y + lip, 0.70], plastic(1.0)));
    };
    shelf(RACK, 0.34, &mut out);
    shelf(0.12, 1.05, &mut out);
    if small {
        return out;
    }
    for y in [-6.6f32, 11.6] {
        shelf(y, 1.2, &mut out);
    }
    if by == By::Bulb {
        let levels = std::array::from_fn(|i| 0.45 + 0.5 * chance(i as u32, if night == Night::Birthday { 32 } else { 31 }));
        out.extend(bottles(levels, [-0.8, 0.0, 1.0], 0.75, small));
        for i in 0..12 {
            out.extend(if !hatched || EGGS.contains(&i) { egg([seat(i), RACK, -0.05], 0.0) } else { half_shell([seat(i), RACK, -0.05], i as u32) });
        }
    }
    out
}

/// The rack's twelve places: where each is, and the three that aren't hatched.
fn seat(i: usize) -> f32 {
    lerp(-5.4, 5.4, i as f32 / 11.0)
}

const EGGS: [usize; 3] = [2, 6, 9];

/// An egg, leaning over a little.
fn egg(at: V3, lean: f32) -> Mesh {
    let (sn, cs) = lean.sin_cos();
    lathe([0.0; 3], &[(0.0, 0.0), (0.22, 0.05), (0.39, 0.22), (0.45, 0.46), (0.42, 0.72), (0.31, 0.96), (0.16, 1.10), (0.0, 1.14)], 14, |_, _| color(SHELL)).into_iter().map(|f| {
        let way = |p: V3| [p[0] * cs + p[1] * sn, p[1] * cs - p[0] * sn, p[2]];
        let pts = f.pts.map(|p| add(at, way(p)));
        Face { pts, n: way(f.n), obj: pts, ..f }
    }).collect()
}

/// Half a shell, jagged round its rim, for somebody to stand in.
fn half_shell(at: V3, who: u32) -> Mesh {
    let mut out = Mesh::new();
    const N: usize = 14;
    let up = [(0.20f32, 0.0f32), (0.38, 0.12), (0.47, 0.34)];
    let p = |i: usize, (r, y): (f32, f32)| { let (sn, cs) = (i as f32 / N as f32 * TAU).sin_cos(); add(at, [r * sn, y, r * cs]) };
    let rim = |i: usize| (0.475, 0.50 + 0.14 * if i.is_multiple_of(2) { chance(who * 31 + (i % N) as u32, 41) } else { -0.6 });
    for i in 0..N {
        let (sn, cs) = ((i as f32 + 0.5) / N as f32 * TAU).sin_cos();
        for w in up.windows(2) {
            out.push(quad([p(i, w[0]), p(i + 1, w[0]), p(i + 1, w[1]), p(i, w[1])], [sn, -0.3, cs], color(SHELL).bent([TAU / N as f32, 0.0])));
        }
        let top = [p(i, up[2]), p(i + 1, up[2]), p(i + 1, rim(i + 1)), p(i, rim(i))];
        out.push(quad(top, [sn, 0.0, cs], color(SHELL).bent([TAU / N as f32, 0.0])));
        out.push(quad(top.map(|p| add(p, [-0.03 * sn, 0.0, -0.03 * cs])), [-sn, 0.0, -cs], color(lit(SHELL, 0.45))));
    }
    out
}

/// The front of the shelf, the ones over and under it, and the edge of the fridge: what's round the picture when the door's open.
fn front(small: bool) -> Mesh {
    let mut out = Mesh::new();
    let lip = |k: f32| color(white(k)).unlit();
    let z = 0.0;
    // Beside the hole, down both sides of it.
    let (hole, round) = (outline(HALF, 0.0, HIGH, ROUND, if small { 2 } else { 6 }), outline(HALF + 0.62, -0.05, HIGH + 0.4, 0.12, if small { 2 } else { 6 }));
    for i in 0..hole.len() {
        let j = (i + 1) % hole.len();
        let p = |q: P| [q.0, q.1, z];
        out.push(quad([p(round[i]), p(round[j]), p(hole[j]), p(hole[i])], [0.0, 0.0, -1.0], lip(0.80)));
    }
    let band = |y0: f32, y1: f32, z: f32, k: f32, out: &mut Mesh| out.push(quad([[-HALF - 0.62, y0, z], [HALF + 0.62, y0, z], [HALF + 0.62, y1, z], [-HALF - 0.62, y1, z]], [0.0, 0.0, -1.0], lip(k)));
    // The shelf's edge: glass, green where it's cut.
    out.push(quad([[-HALF - 0.62, -0.34, -0.12], [HALF + 0.62, -0.34, -0.12], [HALF + 0.62, 0.02, -0.12], [-HALF - 0.62, 0.02, -0.12]], [0.0, 0.0, -1.0], color([148, 206, 190]).unlit()));
    out.push(quad([[-HALF - 0.62, -0.02, -0.13], [HALF + 0.62, -0.02, -0.13], [HALF + 0.62, 0.03, -0.13], [-HALF - 0.62, 0.03, -0.13]], [0.0, 0.0, -1.0], color([236, 252, 246]).unlit()));
    out.push(quad([[-HALF - 0.62, 0.02, -0.12], [HALF + 0.62, 0.02, -0.12], [HALF + 0.62, 0.02, 0.1], [-HALF - 0.62, 0.02, 0.1]], [0.0, 1.0, 0.0], lip(0.98)));
    band(HIGH, TOP - 0.7, z, 0.82, &mut out);
    // Under it: the drawer, and what's in it.
    band(LOW + 0.8, -8.4, z, 0.55, &mut out);
    for side in [-1.0f32, 1.0] {
        let x = side * HALF;
        out.push(quad([[x, -8.4, z], [x + side * 0.62, -8.4, z], [x + side * 0.62, -0.3, z], [x, -0.3, z]], [0.0, 0.0, -1.0], lip(0.66)));
        out.push(quad([[x, -8.4, z], [x, -8.4, DEEP], [x, -0.3, DEEP], [x, -0.3, z]], [-side, 0.0, 0.0], lip(0.40)));
    }
    out.push(quad([[-HALF, -8.4, DEEP], [HALF, -8.4, DEEP], [HALF, -0.3, DEEP], [-HALF, -0.3, DEEP]], [0.0, 0.0, -1.0], lip(0.36)));
    out.push(quad([[-HALF, -0.35, z], [HALF, -0.35, z], [HALF, -0.35, DEEP], [-HALF, -0.35, DEEP]], [0.0, -1.0, 0.0], lip(0.30)));
    if !small {
        for (x, y, r, c) in [(-4.4f32, -4.4f32, 2.3f32, [128, 178, 92]), (-0.4, -4.9, 1.5, [226, 128, 52]), (1.9, -4.6, 1.7, [232, 142, 60]), (4.8, -4.2, 2.1, [146, 60, 96])] {
            out.extend(blob([x, y, 4.0], [r, r * 0.92, r], 16, c).into_iter().map(|mut f| { let k = 0.60 + 0.34 * f.n[1]; f.mat = color(f.mat.color.map(|v| (f32::from(v) * k) as u8)).unlit(); f }));
        }
        // Its front's frosted: only its edges, its handle, and less of everything behind it.
        out.extend(slab([-HALF + 0.1, -3.05, 0.6], [HALF - 0.1, -2.75, 1.0], lip(0.72)));
        out.extend(slab([-2.2, -3.75, 0.45], [2.2, -3.05, 0.9], lip(0.86)));
    }
    // The seal, and the enamel round it, dark.
    let (a, b) = (outline(WIDE, LOW, TOP, 2.2, 6), outline(HALF + 0.5, LOW + 0.9, TOP - 0.9, 1.5, 6));
    let c = outline(HALF + 1.05, LOW + 0.5, TOP - 0.5, 1.8, 6);
    for i in 0..a.len() {
        let j = (i + 1) % a.len();
        let ring = |p: &[P], q: &[P], z: (f32, f32), c: Mat| quad([[p[i].0, p[i].1, z.0], [p[j].0, p[j].1, z.0], [q[j].0, q[j].1, z.1], [q[i].0, q[i].1, z.1]], [0.0, 0.0, -1.0], c);
        out.push(ring(&c, &b, (-0.18, -0.05), lip(0.42)));
        out.push(ring(&a, &c, (-0.1, -0.1), color([66, 82, 116]).unlit()));
        out.push(quad([[a[i].0, a[i].1, -0.1], [a[j].0, a[j].1, -0.1], [a[j].0, a[j].1, WALL], [a[i].0, a[i].1, WALL]], [a[i].0 + a[j].0, a[i].1 + a[j].1 - 1.0, 0.0], color([34, 44, 70]).unlit()));
    }
    // The kitchen, past it.
    out.push(quad([[-80.0, -40.0, WALL], [80.0, -40.0, WALL], [80.0, 60.0, WALL], [-80.0, 60.0, WALL]], [0.0, 0.0, -1.0], color([14, 19, 35]).unlit()));
    out
}

impl Fridge {
    /// The shelf's stocked: what there is by each light, for the night it is.
    fn stock(&mut self) {
        if self.built == Some(self.night) {
            return;
        }
        self.built = Some(self.night);
        let (small, night) = (self.small, self.night);
        self.still = self.freeze();
        let base: Vec<(f32, f32)> = self.still.iter().filter(|m| m.pose.at[1] < 0.1).map(|m| (m.pose.at[0], m.pose.at[2])).collect();
        let round = |x: f32, z: f32, who: &[(f32, f32)]| -> f32 {
            let near: f32 = who.iter().map(|p| (x - p.0).powi(2) + (z - p.1).powi(2)).filter(|d| *d < 1.4).map(|d| 0.30 * (-d / 0.16).exp()).sum();
            let stage = if (STAGE.0 - 0.4..STAGE.1 + 0.4).contains(&x) { 0.34 * (-((EDGE - z).max(0.0) / 0.5)).exp() } else { 0.0 };
            let plates: f32 = JELLIES.iter().map(|p| (x - p.0).hypot(z - p.1)).map(|d| 0.30 * (-((d - 1.8).max(0.0) / 0.35)).exp()).sum();
            (1.0 - near.min(0.5) - stage - plates).max(0.30)
        };
        let set = |by: By, crowd: &[(f32, f32)]| {
            let mut m = liner(by, small, &|x, z| if by == By::Bulb { round(x, z, crowd) } else { 1.0 });
            m.extend(stage(night, small));
            m.extend(carton(small));
            m.extend(wires(small));
            m.extend(kit(small));
            if night == Night::Birthday {
                m.extend(candles());
            }
            m
        };
        self.show = set(By::Show, &[]);
        self.back = liner(By::Show, small, &|_, _| 1.0);
        self.back.extend(wires(small));
        self.back.extend(door(By::Show, night, true, small));
        self.back.extend(stage(night, small));
        let caps = caps(&std::array::from_fn(|i| add(cap(i), [0.0, -3.0, if i % 2 == 0 { 1.4 } else { -0.6 }])), None);
        for (to, crowd, there) in [(&mut self.caught, base.as_slice(), true), (&mut self.empty, &[][..], false)] {
            let mut m = set(By::Bulb, crowd);
            m.extend(front(small));
            m.extend(swung(&door(By::Bulb, night, there, small), OPEN_TO));
            if !small {
                m.extend(caps.iter().copied());
                // Everybody's shadow, once and for all: nobody's going anywhere.
                let dark = [160, 176, 184];
                let sun = live::unit(FROM_BULB);
                if there {
                    m.extend(salami(SALAMI, 0.0));
                    for one in self.still.iter().filter(|m| m.pose.at[1] < 0.1) {
                        m.extend(live::cast(&model::built(one, model::Level::Low, false), sun, 0.0, dark).filter(|f| f.pts.iter().all(|p| p[2] < EDGE)).map(|mut f| { f.mat = f.mat.unlit(); f }));
                    }
                    // And everybody from the third row back, what's to be seen of them from the kitchen or from the shelf's edge.
                    for (n, one) in self.still.iter().filter(|m| stays(m)).enumerate() {
                        let mut faces = model::built(one, if one.pose.at[2] < 3.2 { model::Level::Mid } else { model::Level::Low }, false);
                        faces.extend(ears(&one.pose));
                        m.extend(faces.into_iter().filter(|f| [LOOKING, CLOSE].iter().any(|eye| dot(f.n, sub(f.pts[0], *eye)) < 0.0)).map(|mut f| { f.id = 2000 + n as u16; f }));
                    }
                }
            }
            *to = m;
        }
        if !small {
            self.still.retain(|m| !stays(m));
        }
    }
}

/// What the band plays that stays where it is: a pat of butter for the drummer to sit on, a tin of tuna on its side, two yoghurt pots, two
/// jars' lids on sticks; and the singer's microphone, on a cocktail stick with an olive for its foot.
fn kit(small: bool) -> Mesh {
    let mut out = Mesh::new();
    if small {
        return out;
    }
    let [x, y, z] = DRUMS;
    out.extend(slab([x - 0.75, y, z + 0.20], [x + 0.75, y + 0.66, z + 1.10], color([250, 226, 138])));
    out.extend(slab([x - 0.77, y, z + 0.18], [x + 0.1, y + 0.68, z + 1.12], color([214, 220, 226])));
    // The tin: its skin to the front, and the house's hand on it.
    let mid = [x, y + 0.58, z - 0.30];
    const N: usize = 30;
    let p = |i: usize, r: f32, dz: f32| { let (sn, cs) = (i as f32 / N as f32 * TAU).sin_cos(); add(mid, [r * sn, r * cs, dz]) };
    for i in 0..N {
        for (r0, z0, r1, z1, c) in [(0.54f32, -0.40f32, 0.58f32, -0.42f32, [226, 230, 236]), (0.58, -0.42, 0.58, -0.34, [196, 202, 210]), (0.54, -0.34, 0.54, 0.34, [54, 116, 190]), (0.58, 0.34, 0.58, 0.42, [196, 202, 210])] {
            let way = if r0 == r1 { sub(p(i, 1.0, 0.0), mid) } else { [0.0, 0.0, -1.0] };
            out.push(quad([p(i, r0, z0), p(i + 1, r0, z0), p(i + 1, r1, z1), p(i, r1, z1)], way, color(c)));
        }
    }
    let r = 0.54 * std::f32::consts::FRAC_1_SQRT_2;
    for i in 0..N {
        let (a, b) = (p(i, 0.54, -0.38), p(i + 1, 0.54, -0.38));
        out.push(quad([a, b, add(mid, [0.0, 0.0, -0.38]), add(mid, [0.0, 0.0, -0.38])], [0.0, 0.0, -1.0], color(WHITE)));
    }
    let at = |dx: f32, dy: f32| add(mid, [dx, dy, -0.39]);
    out.push(quad([at(-r, -r), at(r, -r), at(r, r), at(-r, r)], [0.0, 0.0, -1.0], color(WHITE).shows(0, ON_SKIN, false)));
    for (dx, c) in [(-0.98f32, [236, 116, 150]), (0.98, [120, 176, 226])] {
        out.extend(lathe([x + dx, y, z - 0.1], &[(0.25, 0.0), (0.36, 0.78), (0.40, 0.80), (0.40, 0.86), (0.0, 0.86)], 18, move |row, _| color(if row == 0 { c } else { [250, 248, 240] })));
    }
    for (dx, h, c) in [(-1.35f32, 1.52f32, [214, 60, 54]), (1.35, 1.42, [226, 184, 76])] {
        out.extend(rod([x + dx, y, z + 0.25], [x + dx, y + h, z + 0.25], 0.025, color([222, 190, 140])));
        out.extend(lathe([x + dx, y + h - 0.02, z + 0.25], &[(0.52, -0.10), (0.54, 0.0), (0.46, 0.05), (0.0, 0.07)], 20, move |_, _| color(c)));
    }
    let [x, y, z] = STICK;
    out.extend(blob([x, y + 0.13, z], [0.20, 0.15, 0.20], 14, [126, 146, 44]));
    out.extend(blob([x - 0.19, y + 0.14, z - 0.02], [0.05, 0.06, 0.06], 8, [214, 60, 40]));
    out.extend(rod([x, y + 0.1, z], [x, y + MIC, z], 0.017, color([230, 202, 150])));
    out.extend(blob([x, y + MIC + 0.05, z], [0.062, 0.075, 0.062], 12, [40, 40, 46]));
    out
}

const DRUMS: V3 = [3.9, DECK, 9.15];
/// The microphone's stick, before the singer, and how high it is.
const STICK: V3 = [STAR[0], DECK, STAR[2] - 0.47];
const MIC: f32 = 0.67;
/// And the bass.
const BASS: V3 = [-1.15, DECK, 9.2];

/// Eight candles, along the back of the cake.
fn candle(i: usize) -> V3 {
    [lerp(-2.4, 5.2, i as f32 / 7.0), DECK, 10.35]
}

fn candles() -> Mesh {
    let mut out = Mesh::new();
    for i in 0..8 {
        let c = DYES[i % 7];
        out.extend(lathe(candle(i), &[(0.13, 0.0), (0.13, 0.35), (0.13, 0.7), (0.13, 1.05), (0.13, 1.4), (0.0, 1.42)], 10, move |row, _| color(if row % 2 == 0 { c } else { CREAM })));
        out.extend(rod(add(candle(i), [0.0, 1.4, 0.0]), add(candle(i), [0.0, 1.52, 0.0]), 0.014, color([40, 36, 40])));
    }
    out
}

// --- Everybody -------------------------------------------------------------------------------------------------------------------------------

/// The crowd: rows of them from the door to the stage, room left round the jellies and where the tomato comes down.
fn crowd(small: bool) -> Vec<Dancer> {
    let mut out = Vec::new();
    if small {
        for n in 0..14u32 {
            let mut d = Dancer::new(n + 5000, [((n % 7) as f32 - 3.0) * 1.62 + if n >= 7 { 0.75 } else { -0.15 }, 0.0, 1.2 + (n / 7) as f32 * 2.3], PI);
            d.scale *= 1.6;
            out.push(d);
        }
        return out;
    }
    for j in 0..10u32 {
        for i in 0..20u32 {
            let n = j * 20 + i;
            let x = (i as f32 - 9.0) * 0.625 + if j % 2 == 1 { 0.32 } else { 0.0 } + (chance(n, 11) - 0.5) * 0.20;
            let z = 1.05 + j as f32 * 0.60 + (chance(n, 12) - 0.5) * 0.18;
            let clear = JELLIES.iter().any(|p| (x - p.0).hypot(z - p.1) < 2.15) || (x - LEFT_AT[0]).abs() < 0.95 && z < 2.6 || (x - CAUGHT[0]).hypot(z - CAUGHT[2]) < 0.5 || (x - DENNIS[0]).abs() < 0.50 && z > DENNIS[2] - 0.45;
            if x.abs() > 5.35 || clear {
                continue;
            }
            let mut d = Dancer::new(n + 5000, [x, 0.0, z], PI);
            // They eat well.
            d.scale *= 1.10;
            if chance(n, 13) < 0.10 {
                d.props.push([Prop::Cap, Prop::Glasses, Prop::Nightcap, Prop::Headphones][(chance(n, 14) * 4.0) as usize % 4]);
            }
            out.push(d);
        }
    }
    out
}

/// The way something at `at` faces to have its nose at `to`.
fn toward(at: V3, to: V3) -> f32 {
    (at[0] - to[0]).atan2(at[2] - to[2])
}

/// An angle, the short way round.
fn wrapped(a: f32) -> f32 {
    (a + PI).rem_euclid(TAU) - PI
}

/// One of them, seen: ears up, eyes wide, and looking at us.
fn caught(q: &mut Squeak, who: u32) {
    (q.ears, q.blink, q.jaw) = (0.75 + 0.25 * chance(who, 74), 0.0, 0.0);
    stares(q, LOOKING);
}

/// Whether it's one of those who stay as they are, however near we are, once the light's on.
fn stays(m: &Mouse) -> bool {
    m.pose.at[1] < 0.1 && m.pose.at[2] >= 2.2
}

/// `q`, its nose turned at `to`: its head as far as it goes, and the rest of it for what's left.
fn stares(q: &mut Squeak, to: V3) {
    let way = toward(q.at, to);
    let left = wrapped(way - q.facing - q.twist);
    q.yaw = left.clamp(-1.15, 1.15);
    q.facing += left - q.yaw;
    let far = (to[0] - q.at[0]).hypot(to[2] - q.at[2]);
    q.nod = -((to[1] - q.at[1] - 0.9 * q.scale) / far.max(0.5)).atan() - q.bend * 0.9;
    q.tilt *= 0.4;
}

/// Where the tomato is in the air at beat `b`, over whose hands: from one pair to the next in two beats, and how it's turned.
fn thrown(b: f32) -> (V3, V3) {
    let n = (b / 2.0).floor();
    let u = (b / 2.0).fract();
    let hands = |n: f32| {
        let n = n.rem_euclid(4096.0) as u32;
        [lerp(-3.2, 3.6, chance(n, 21)), 1.75, lerp(2.7, 5.9, chance(n, 22))]
    };
    let (from, to) = (hands(n), hands(n + 1.0));
    let p = add(from, mul(sub(to, from), u));
    ([p[0], p[1] + 3.3 * 4.0 * u * (1.0 - u), p[2]], [b * 2.1, b * 0.7, 0.4])
}

/// A point of a mouse's own space, on its head, as it's posed: where it is.
fn on_head(q: &Squeak, p: V3) -> V3 {
    const NECK: V3 = [0.0, 0.64, 0.0];
    on_body(q, add(NECK, turn(sub(p, NECK), [-q.nod, q.yaw, q.tilt])))
}

/// The same, on the rest of it.
fn on_body(q: &Squeak, p: V3) -> V3 {
    const WAIST: V3 = [0.0, 0.30, 0.0];
    let p = add(WAIST, turn(sub(p, WAIST), [-q.bend, q.twist, q.sway]));
    // As high as its lower foot's on the ground.
    let ankle = q.legs.iter().zip([1.0f32, -1.0]).map(|(l, out)| 0.20 + 0.09 * turn([0.0, -1.0, 0.0], [l.swing, 0.0, l.splay * out])[1] + 0.08 * turn([0.0, -1.0, 0.0], [l.swing - l.knee, 0.0, l.splay * out])[1] - 0.045).fold(f32::MAX, f32::min);
    let wide = 1.0 / q.squash.max(0.3).sqrt();
    let p = [p[0] * wide * q.scale, (p[1] - ankle + q.hop) * q.squash * q.scale, p[2] * wide * q.scale];
    add(q.at, turn(turn(p, [q.tip, 0.0, q.list]), [0.0, q.facing, 0.0]))
}

/// The pinks of its ears, rounder than one that's far off has them.
fn ears(q: &Squeak) -> Mesh {
    let e = q.ears.clamp(-1.0, 1.0);
    let (back, out) = if e < 0.0 { (-0.6 * e, -0.5 * e) } else { (-0.15 * e, -0.15 * e) };
    let mut all = Mesh::with_capacity(8);
    for side in [1.0f32, -1.0] {
        let base = [0.11 * side, 0.90, 0.01];
        let p = |x: f32, y: f32, z: f32| on_head(q, add(base, turn(sub([0.15 * side + x, 0.985 + y, 0.01 + z], base), [back, 0.0, -out * side])));
        let mid = p(0.0, 0.0, -0.024);
        let round = |i: usize| { let (sn, cs) = ((i % 8) as f32 / 8.0 * TAU).sin_cos(); p(0.092 * sn, 0.092 * cs, -0.020) };
        let way = sub(mid, p(0.0, 0.0, 0.0));
        all.extend([0, 2, 4, 6].map(|i| quad([mid, round(i), round(i + 1), round(i + 2)], way, color([238, 184, 188]))));
    }
    all
}

/// Where its hand is, the left (0) or the right.
fn hand_of(q: &Squeak, side: usize) -> V3 {
    let to = q.arms[side].0;
    let far = live::length(to).max(1e-3);
    let shoulder = [if side == 0 { 0.22 } else { -0.22 }, 0.60, 0.0];
    on_body(q, add(shoulder, mul(to, (far.min(0.385) + 0.04) / far)))
}

/// A slice of salami, for somebody to be carried on.
fn salami(at: V3, turn_by: f32) -> Mesh {
    let mut out = lathe(at, &[(0.70, -0.10), (0.72, -0.05), (0.72, 0.0), (0.0, 0.0)], 22, |row, _| color(if row < 2 { [120, 26, 34] } else { [188, 58, 58] }));
    for i in 0..17u32 {
        let (a, r) = (i as f32 * 2.4 + turn_by, 0.64 * ((i as f32 + 0.5) / 17.0).sqrt());
        let mid = add(at, [r * a.sin(), 0.006, r * a.cos()]);
        let k = 0.045 + 0.04 * chance(i, 23);
        out.push(quad([add(mid, [-k, 0.0, 0.0]), add(mid, [0.0, 0.0, -k]), add(mid, [k, 0.0, 0.0]), add(mid, [0.0, 0.0, k])], [0.0, 1.0, 0.0], color([244, 214, 200])));
    }
    out
}

/// Whoever's on it: flat on their back, arms behind their head.
fn carried(at: V3, facing: f32, wave: f32) -> Mouse {
    let mut q = rest([at[0] - 0.55 * facing.sin(), at[1] + 0.24, at[2] - 0.55 * facing.cos()], facing);
    (q.tip, q.scale, q.ears) = (FRAC_PI_2, 1.0, 0.8);
    q.legs = [crate::mice::Leg { swing: 0.5 + 0.2 * wave, splay: 0.2, knee: 0.9, tap: 0.0 }, crate::mice::Leg { swing: 0.15, splay: 0.25, knee: 0.3, tap: 0.0 }];
    paws::arms_of(&mut q, [paws::UP_OPEN, paws::UP]);
    Mouse { pose: q, fur: [160, 152, 148], detail: Detail::Chorus, props: Vec::new() }
}

/// How the band's playing: their beat, whether they've stopped (for how long), and how loud they are.
struct Playing {
    b: f32,
    t: f32,
    kick: f32,
    snap: f32,
    loud: f32,
    far: f32,
    rest: Option<f32>,
}

/// The band, and what's in the drummer's hands. The singer; Walt, of whom only the hands move; and Dot.
fn band(at: &Playing, small: bool) -> (Vec<Mouse>, Mesh) {
    let mut out = Vec::new();
    let (b, t) = (at.b, at.t);
    let quiet = at.rest.map_or(0.0, |s| smooth(span(s, 0.05, 0.25)));
    // The singer has one hand on the microphone, and the other says how it goes.
    let mut q = rest(STAR, 0.0);
    q.scale = STAR_TALL;
    dance(&mut q, Move::Stand, b, 1.0);
    let down = (-b.fract() * 5.0).exp() * (1.0 - quiet);
    (q.squash, q.bend, q.sway) = (1.0 - 0.05 * down, 0.10, 0.10 * (b * PI / 4.0).sin());
    (q.nod, q.tilt, q.yaw) = (0.02 - 0.16 * (b * PI / 4.0).cos().powi(2) + 0.08 * down, 0.12 * (b * PI / 8.0).sin(), 0.12 * (b * PI / 8.0).cos());
    let sung = (0.5 + 0.5 * (t * 7.7).sin()) * (0.55 + 0.45 * (t * 1.9).sin());
    (q.jaw, q.ears) = (sung * (0.35 + 0.65 * at.loud) * (1.0 - quiet), 0.25 + 0.3 * down + 0.5 * quiet);
    let bar = (b / 2.0).floor();
    let gestures = [paw([0.52, 0.72, -0.16], [0.6, -1.0, 0.0], OPEN), paws::UP_OPEN, paw([0.36, 0.66, -0.34], DOWNISH, paws::POINT), paws::HIPS];
    let pick = |n: f32| gestures[(chance(n.rem_euclid(4096.0) as u32, 27) * 4.0) as usize % 4];
    let arm = pick(bar - 1.0).toward(pick(bar), smooth(span(b.rem_euclid(2.0), 0.0, 0.35))).toward(paws::REST, quiet);
    paws::arms_of(&mut q, [arm, paw([0.03, 0.52, -0.36], DOWNISH, FIST)]);
    out.push(Mouse { pose: q, fur: [204, 180, 150], detail: Detail::Face, props: vec![Prop::Glasses] });
    let mut held = Mesh::new();
    // Walt.
    let mut q = walt(BASS, 0.12).moved(Move::Stand, b, t, Detail::Hero);
    let pluck = |n: f32| if (n as i64).rem_euclid(2) == 0 { paws::PLUCK_A } else { paws::PLUCK_B };
    let half = b * 2.0;
    let p = pluck(half.floor() - 1.0).toward(pluck(half.floor()), smooth(span(half.fract(), 0.0, 0.4)));
    let slide = 0.07 * chance((b / 2.0).floor().rem_euclid(4096.0) as u32, 28);
    paws::arms_of(&mut q.pose, [paws::NECK.up([0.0, -slide, 0.0]), if at.rest.is_some() { paws::PLUCK_B } else { p }]);
    q.pose.ears = lerp(q.pose.ears, 1.0, quiet);
    q.props = vec![Prop::Bass];
    out.push(q);
    // Dot, on her butter: the right stick's for the kick and the left's for the snare. They lift by the beat, and land when they're heard.
    let mut q = drummer([DRUMS[0], DECK + 0.60, DRUMS[2] + 0.52], 0.0).moved(Move::Stand, b, t, Detail::Hero);
    let sit = crate::mice::Leg { swing: 1.35, splay: 0.35, knee: 1.1, tap: 0.0 };
    q.pose.legs = [sit, sit];
    let up = smooth(span(at.far, 0.30, 0.45));
    let shiver = at.rest.filter(|s| *s > 2.0).map_or(0.0, |_| 0.012 * (t * 60.0).sin());
    let stick = |hit: f32| if at.rest.is_some() { 1.0 } else { (0.25 + 0.75 * up) * (1.0 - hit.powf(0.4)) };
    let high = |k: f32, x: f32| paw([x, lerp(0.50, 0.90, k) + shiver, lerp(-0.34, -0.14, k)], DOWNISH, FIST);
    paws::arms_of(&mut q.pose, [high(stick(at.snap), 0.30), high(stick(at.kick), 0.22)]);
    q.pose.nod = 0.10 + 0.20 * down;
    q.pose.ears = lerp(0.5 * (b * TAU).cos(), 1.0, quiet);
    if !small {
        for side in 0..2 {
            let hand = hand_of(&q.pose, side);
            let k = if side == 0 { stick(at.snap) } else { stick(at.kick) };
            let way = live::unit([if side == 0 { -0.25 } else { 0.20 }, lerp(-0.10, 1.1, k), lerp(-1.0, -0.35, k)]);
            held.extend(rod(add(hand, mul(way, -0.10)), add(hand, mul(way, 0.50)), 0.017, color([236, 206, 150])));
            held.extend(blob(add(hand, mul(way, 0.52)), [0.034; 3], 6, [236, 206, 150]));
        }
    }
    out.push(q);
    (out, held)
}

impl Fridge {
    /// Everybody as the light finds them: in the middle of whatever they were at, on the ground, ears up, and every nose at us.
    fn freeze(&self) -> Vec<Mouse> {
        let mut out = Vec::new();
        for (n, d) in self.crowd.iter().enumerate() {
            let n = n as u32;
            const AT: [Move; 10] = [Move::Fists, Move::Fists, Move::Clap, Move::Point, Move::Sway, Move::Clap, Move::Fists, Move::Twist, Move::Sway, Move::Kick];
            let mut m = d.moved(AT[(chance(n, 71) * 10.0) as usize % 10], chance(n, 72) * 8.0, 0.0, Detail::Chorus);
            m.pose.at = d.at;
            m.pose.facing = toward(d.at, LOOKING) + (chance(n, 73) - 0.5) * 3.0;
            (m.pose.hop, m.pose.jaw) = (0.0, 0.0);
            m.pose.squash = m.pose.squash.clamp(0.94, 1.06);
            caught(&mut m.pose, n);
            out.push(m);
        }
        if self.small {
            return out;
        }
        // The band: the singer with a paw in the air, and the other on the stand.
        let (mut players, _) = band(&Playing { b: 2.4, t: 0.4, kick: 0.0, snap: 0.0, loud: 0.4, far: 0.6, rest: None }, true);
        paws::arms_of(&mut players[0].pose, [paws::UP_OPEN, paw([0.03, 0.62, -0.36], DOWNISH, FIST)]);
        for (i, m) in players.iter_mut().enumerate() {
            caught(&mut m.pose, 900 + i as u32);
            m.detail = Detail::Chorus;
        }
        if self.night == Night::Birthday {
            // They'd only just blown them out.
            players[0].props.push(Prop::Cheeks(90));
            players[0].pose.jaw = 0.12;
        }
        out.extend(players);
        let mut up = carried(SALAMI, 1.2, 0.0);
        up.pose.nod = 0.4;
        out.push(up);
        // And the balcony, out on the door.
        for i in (0..12).filter(|i| !EGGS.contains(i)) {
            let mut m = self.hatched(i).moved(Move::Fists, chance(i as u32, 74) * 4.0, 0.0, Detail::Chorus);
            m.pose.at = about(m.pose.at, -OPEN_TO);
            m.pose.facing = toward(m.pose.at, LOOKING) + (chance(i as u32, 75) - 0.5);
            m.pose.hop = 0.0;
            caught(&mut m.pose, 950 + i as u32);
            out.push(m);
        }
        out
    }

    /// One of the nine who've hatched, up on the rack.
    fn hatched(&self, i: usize) -> Dancer {
        let mut d = Dancer::new(5400 + i as u32, [seat(i), RACK + 0.06, -0.05], PI);
        (d.scale, d.late) = (0.84, 0.0);
        d
    }

    /// They stand still, but for Dennis's foot.
    fn stood(&self, go: &Go, since: f32, near: bool) -> Vec<Mouse> {
        let mut out = self.still.clone();
        let mut d = dennis(CAUGHT, 0.0);
        d.late = 0.0;
        let mut m = d.moved(Move::Stand, 0.0, 1.0, Detail::Hero);
        m.pose.facing = toward(CAUGHT, LOOKING) - 0.35;
        paws::arms_of(&mut m.pose, [paws::UP, paw([0.34, 0.62, -0.20], [0.7, -1.0, 0.2], FIST)]);
        let eye = if near { CLOSE } else { LOOKING };
        caught(&mut m.pose, 990);
        stares(&mut m.pose, eye);
        // His foot keeps tapping until he hears it.
        let hears = self.looks.near.1 - self.looks.open - 0.30;
        if since < hears && go.stopped.is_none() {
            let down = (-go.cue.far * 7.0).exp() + smooth(span(go.cue.far, 0.78, 0.22));
            let up = 1.0 - down.min(1.0);
            m.pose.legs[1] = crate::mice::Leg { swing: 0.16 + 0.30 * up, splay: 0.22, knee: 0.10, tap: -0.95 * up };
            m.pose.ears = 0.35;
        }
        out.push(m);
        if near {
            // It's one picture, and everybody's looking at the one who's taking it.
            for m in out.iter_mut().filter(|m| m.pose.at[2] < 2.2 && m.pose.at[1] < 0.1) {
                stares(&mut m.pose, eye);
                m.detail = Detail::Hero;
            }
        }
        out
    }

    /// The second time: everybody's gone but one, who's still at it. He goes on for as long as it takes him to see that it's light.
    fn alone(&self, go: &Go, since: f32) -> Vec<Mouse> {
        let mut d = dennis([0.2, 0.0, 2.4], 0.0);
        d.late = 0.0;
        let still = (since - 0.80).max(0.0);
        let b = self.beats(go) - still / self.looks.long.max(0.2);
        let mut m = d.moved(Move::Fists, b, 1.0, Detail::Hero);
        m.pose.facing = toward(d.at, LOOKING);
        if still > 0.0 {
            m.pose.hop = 0.0;
            caught(&mut m.pose, 991);
        }
        vec![m]
    }

    /// Where the tomato is, `since` the light went on: down, three bounces, and a roll as far as the edge.
    fn dropped(&self, since: f32) -> (V3, V3) {
        // Each fall's end, how high it went before it, and how far along its way it is by then.
        const FALLS: [(f32, f32, f32); 4] = [(0.70, 0.0, 0.0), (1.22, 2.3, 0.36), (1.60, 1.05, 0.62), (1.84, 0.36, 0.76)];
        let from = [LEFT_AT[0] - 0.25, 0.0, 2.3];
        let (mut along, mut high) = (0.0f32, 0.0f32);
        if since < FALLS[0].0 {
            let k = (since / FALLS[0].0).max(0.0);
            high = 9.5 * (1.0 - k * k);
        } else if let Some(i) = (1..4).find(|i| since < FALLS[*i].0) {
            let (a, b) = (FALLS[i - 1], FALLS[i]);
            let u = (since - a.0) / (b.0 - a.0);
            along = lerp(a.2, b.2, u);
            high = b.1 * 4.0 * u * (1.0 - u);
        } else {
            // It looks over, and thinks better of it.
            let u = since - FALLS[3].0;
            along = 0.76 + 0.24 * (1.0 - (1.0 - span(u, 0.0, 0.7)).powi(2)) + 0.05 * rung(u - 0.7, 1.1, 3.2) * span(u, 0.68, 0.04);
        }
        let at = [lerp(from[0], LEFT_AT[0], along), TOMATO * 0.95 + high, lerp(from[2], LEFT_AT[2], along)];
        (at, [-(at[2] - LEFT_AT[2]) / TOMATO + 0.5, 0.0, 0.25])
    }

    /// What's written, once for a song: the carton's front, the thermostat's figures, the drum's skin; and the title, in magnets.
    fn write(&mut self, go: &Go) {
        let mut s = Stage::new(SHEET.0, SHEET.1);
        let px = 1.0 / s.k;
        let rect = |r: [u16; 4]| r.map(|v| f32::from(v) * px);
        s.ground(INK);
        // Milk: a splash that's the channel's drop, and whose it is over the top.
        let [x, y, w, h] = rect(ON_CARTON);
        let blue = [26, 92, 178];
        s.fill(&Path::rect(x, y, w, h), &Map::ID, CREAM);
        s.fill(&Path::rect(x, y, w, h * 0.50), &Map::ID, blue);
        let wave: Vec<P> = (0..=24).map(|i| (x + w * i as f32 / 24.0, y + h * (0.50 + 0.022 * (i as f32 * 0.9).sin()))).chain([(x + w, y + h * 0.40), (x, y + h * 0.40)]).collect();
        s.fill(&Path::of(wave), &Map::ID, blue);
        let [artist, title] = [go.artist, go.title].map(|t| lines(t, t.split_whitespace().map(|w| w.chars().count()).max().unwrap_or(0).clamp(9, 16), 3));
        let lines = if artist.is_empty() { title } else { artist };
        let each = h * 0.42 / lines.len().max(2) as f32;
        for (i, line) in lines.iter().enumerate() {
            let l = word(cast_for(line, &LOUD), line, 0.01);
            let cap = (each * 0.74).min((w - 24.0) / l.wide.max(0.1));
            let at = (x + w / 2.0, y + h * 0.05 + each * (i as f32 + 0.5) - cap / 2.0);
            s.say(&l, (at.0 + 1.5, at.1 + 2.0), cap, Set::Middle, lit(blue, -0.45));
            s.say(&l, at, cap, Set::Middle, WHITE);
        }
        // The drop, falling into it, and what it throws up.
        let mid = (x + w / 2.0, y + h * 0.70);
        s.fill(&logo().drop, &put(mid.0 - 0.46 * 170.0, mid.1 - 0.60 * 170.0, 170.0, 0.0), blue);
        s.fill(&logo().drop, &put(mid.0 - 0.46 * 140.0 , mid.1 - 0.585 * 140.0, 140.0, 0.0), WHITE);
        for i in 0..2 {
            s.fill(&Path::ring((mid.0, y + h * 0.86), w * (0.20 + 0.14 * i as f32), 5.0, 0.0, TAU).moved(&Map([1.0, 0.0, 0.0, 0.0, 0.26, (y + h * 0.86) * 0.74])), &Map::ID, blue);
        }
        // The figures, on their dyes, dark and lit.
        for (i, dye) in DYES.into_iter().enumerate() {
            for on in [false, true] {
                let [x, y, w, h] = rect(on_dial(i, on));
                let back = if on { dye } else { lit(dye, OFF) };
                s.fill(&Path::rect(x, y, w, h), &Map::ID, back);
                let text = (i + 1).to_string();
                let l = word(&FIGURE, &text, 0.0);
                s.say(&l, (x + w / 2.0, y + h * 0.14), h * 0.72, Set::Middle, if on { WHITE } else { lit(DYES[i], 0.22) });
            }
        }
        // The skin: the name, in the hand of the house whose song it is.
        let [x, y, w, h] = rect(ON_SKIN);
        s.fill(&Path::rect(x, y, w, h), &Map::ID, WHITE);
        s.fill(&Path::circle((x + w / 2.0, y + h / 2.0), w * 0.485), &Map::ID, go.mark.paper);
        s.fill(&logo().all, &put(x + w * 0.5 - 1.11 * w * 0.36, y + h * 0.5 - 0.66 * w * 0.36, w * 0.36, 0.0), go.mark.ink);
        s.develop();
        self.written = Some(live::screen(&s));
        self.magnets = stick(go);
    }
}

// --- The show ----------------------------------------------------------------------------------------------------------------------------------

/// Where the caps' light goes: a fan over the crowd, everything at the singer, leaning over, and out at the balcony; or, at the end, all of it on
/// the crowd.
fn aim(i: usize, n: i64, crowd: bool) -> V3 {
    let x = cap(i)[0];
    match n.rem_euclid(4) {
        0 => [x * 1.15, 0.0, 3.4],
        1 if !crowd => [STAR[0] + (i as f32 - 2.5) * 0.30, DECK + 0.7, STAR[2]],
        1 => [x * 0.8 + 1.8, 0.0, 4.4],
        2 => [x * 0.8 - 1.8, 0.0, if i % 2 == 0 { 2.0 } else { 4.6 }],
        _ if !crowd => [x * 1.4, 4.6, -1.0],
        _ => [x * 1.2, 0.0, 1.6],
    }
}

/// The light there is anyway, with the door shut.
const IN_THE_DARK: [[f32; 3]; 6] = [[0.08, 0.08, 0.15], [0.08, 0.08, 0.15], [0.10, 0.10, 0.18], [0.05, 0.05, 0.10], [0.09, 0.09, 0.15], [0.09, 0.10, 0.19]];

/// A dye as light: as strong as it goes, and nothing in it that isn't it.
fn vivid(c: Rgb) -> Rgb {
    let (most, least) = c.iter().fold((1.0f32, 255.0f32), |(m, l), v| (m.max(f32::from(*v)), l.min(f32::from(*v))));
    c.map(|v| (((f32::from(v) - 0.75 * least) / (most - 0.75 * least).max(1.0)).clamp(0.0, 1.0) * 255.0) as u8)
}

impl Fridge {
    /// Everybody on the floor, at whatever they're at by what the thermostat says. If there are to be `few` of them there's a third gone; and if
    /// somebody's to have `room`, those who'd be in their way, or between them and the stage, aren't there.
    fn dancing(&mut self, go: &Go, b: f32, tomato: V3, cam: &Cam, few: bool, room: Option<V3>) -> (Vec<Mouse>, Vec<Rc<Mesh>>) {
        let (mut out, mut back) = (Vec::new(), Vec::new());
        let mut posed = std::mem::take(&mut self.posed);
        posed.resize(self.crowd.len(), None);
        let hot = (7.0 - self.dial.0) / 6.0;
        let moves: [Move; 5] = if go.heat < 0.12 {
            [Move::Sway, Move::Sway, Move::Sway, Move::Stand, Move::Sway]
        } else if hot < 0.3 {
            [Move::Sway, Move::Bob, Move::Step, Move::Bob, Move::Sway]
        } else if hot < 0.6 {
            [Move::Bob, Move::Clap, Move::Step, Move::Bob, Move::Fists]
        } else if hot < 0.8 {
            [Move::Fists, Move::Clap, Move::Point, Move::Bob, Move::Fists]
        } else {
            [Move::Fists, Move::Pogo, Move::Pogo, Move::Fists, Move::Pogo]
        };
        let t = go.clock();
        // The nearest ten are seen close to.
        let (from, _, _, ahead, _) = cam.basis();
        let away = |d: &Dancer| room.is_some_and(|p| (d.at[0] - p[0]).hypot(d.at[2] - p[2]) < 0.66 || d.at[2] > p[2] + 0.12);
        let far = |d: &Dancer| {
            let to = sub([d.at[0], 0.9, d.at[2]], from);
            let far = live::length(to);
            if dot(to, ahead) < far * 0.76 || away(d) { 99.0 } else { far }
        };
        let mut order: Vec<f32> = self.crowd.iter().map(far).collect();
        order.sort_by(f32::total_cmp);
        let close = order.get(9).copied().unwrap_or(0.0).min(6.0);
        for (n, d) in self.crowd.iter().enumerate() {
            if away(d) || few && n % 3 == 1 {
                continue;
            }
            let who = n as u32;
            // They're moved on twos, half of them at a time, but for the nearest: nobody sees, and it's half the work.
            let off = far(d);
            if off > 90.0 && live::length(sub(d.at, from)) > 2.5 {
                continue;
            }
            // Nor is one who's half out of the picture beside us.
            let close = self.small || off <= close || off > 90.0;
            let turn = (t * 15.0 + 0.5 * (n % 2) as f32).floor() as i64;
            if !close && let Some((_, was)) = posed[n].as_ref().filter(|(at, _)| *at == turn) {
                back.push(was.clone());
                continue;
            }
            // From the stage back it's a picture later a row.
            let late = (EDGE - d.at[2]) / 0.6 / 30.0;
            let m = moves[(chance(who, 23 + (b / 16.0) as u32) * 5.0) as usize % 5];
            let mut m = d.moved(m, b - late / self.cuts.long.max(0.2), t, if close { Detail::Face } else { Detail::Front });
            // It's coming down on them.
            let to = (tomato[0] - d.at[0]).hypot(tomato[2] - d.at[2]);
            if to < 1.5 && tomato[1] < 4.4 {
                let k = smooth(span(4.4 - tomato[1], 0.0, 1.6)) * (1.0 - span(to, 0.9, 0.6));
                paws::arms_of(&mut m.pose, [paws::REST.toward(paws::UP_OPEN, k), paws::REST.toward(paws::UP_OPEN, k)]);
                m.pose.nod = -0.5 * k;
            }
            self.hush(&mut m.pose, go, who);
            if close {
                out.push(m);
                continue;
            }
            // At the back a head's no more than a dozen pixels, and behind somebody who fills the picture there's nobody to look at.
            let mut faces = model::built(&m, if off > if room.is_some() { 3.6 } else { 6.4 } { model::Level::Low } else { model::Level::Mid }, false);
            faces.extend(ears(&m.pose));
            faces.iter_mut().for_each(|f| f.id = 2000 + n as u16);
            let faces = Rc::new(faces);
            posed[n] = Some((turn, faces.clone()));
            back.push(faces);
        }
        self.posed = posed;
        (out, back)
    }

    /// The song's stopped, and everybody's noticed: they've gone still, ears up, and they're looking at the door.
    fn hush(&self, q: &mut Squeak, go: &Go, who: u32) {
        let Some(since) = go.stopped else { return };
        let k = smooth(span(since, 0.05 + 0.25 * chance(who, 76), 0.22));
        let was = *q;
        let mut to = *q;
        (to.hop, to.ears, to.jaw) = (0.0, 1.0, 0.0);
        stares(&mut to, [0.4, 1.6, -6.0]);
        (q.hop, q.ears, q.jaw) = (lerp(was.hop, 0.0, k), lerp(was.ears, 1.0, k), lerp(was.jaw, 0.0, k));
        (q.yaw, q.facing, q.nod) = (lerp(was.yaw, to.yaw, k), lerp(was.facing, to.facing, k), lerp(was.nod, to.nod, k));
    }

    /// The show.
    fn inside(&mut self, s: &mut Stage, camera: &mut Camera, go: &Go, into: f32) {
        let (cue, small) = (go.cue, s.small());
        s.ground([6, 6, 14]);
        let b = self.beats(go);
        let (shot, k) = (self.cuts.shot, self.cuts.along(go.at));
        // Somebody at the front has the last of the milk, and something to tell you.
        let telling = shot == 4 && go.over;
        let finale = shot >= AT_DOOR;
        let hue = self.hue(go.at);
        // What's in the shade is in the shade of the other half of the dyes: blue by a warm light, and red by a cold one.
        let shade = mix([54, 40, 255], [255, 24, 120], smooth(span(self.pointer(go.at), 3.6, 1.2)));
        let stopped = go.stopped.map_or(0.0, |s| smooth(span(s, 0.0, 0.3)));
        // A stop doesn't hold up what's in the air: it comes down in the hands it was going to.
        let falling = go.stopped.map_or(b, |since| (b + since / self.cuts.long.max(0.2)).min((b / 2.0).floor() * 2.0 + 1.98));
        let (tomato_at, spin) = thrown(falling);
        let cam = match shot {
            1 | AT_DOOR if small => looks([0.5, lerp(4.6, 3.5, k), lerp(-3.4, -1.6, k)], [0.75, 3.0, 8.0], 46.0),
            // From behind the balcony, over their heads, and down.
            1 => {
                let (over, down) = (smooth(k / 0.72), smooth((k - 0.40) / 0.60));
                looks([lerp(-0.9, 0.25, smooth(k)), lerp(7.45, 3.15, down), lerp(-3.4, 0.95, over)], [lerp(0.5, 1.15, smooth(k)), lerp(2.5, 2.75, down), 8.4], lerp(52.0, 58.0, down))
            }
            // Up at the singer from the front row, with the thermostat for a halo.
            2 => looks([STAR[0] - 0.66 + 0.34 * k, DECK + 0.46, STAR[2] - 1.42 + 0.08 * k], [STAR[0] + 0.02, DECK + 1.10, STAR[2]], 50.0),
            // From behind them, and past them, to what they see.
            3 => looks([lerp(0.55, -1.35, smooth(k)), DECK + 1.40, 10.55], [lerp(0.15, -0.35, smooth(k)), 2.05, 0.0], 50.0),
            4 if telling => looks([TELLS[0] + 0.42 - 0.12 * k, 0.98, EDGE - 0.02 - 0.16 * smooth(k)], [TELLS[0] + 0.02, 0.73, TELLS[2]], 39.0),
            4 => looks([tomato_at[0], (tomato_at[1] + 0.5).min(5.6), (tomato_at[2] - 2.4).max(0.75)], tomato_at, 52.0),
            // Out of the crowd, up, and back over the balcony.
            _ => {
                let k = span(into - self.looks.back, 0.0, 3.0);
                // Under the front of the wire, and over their heads: there's a mouse's height between them.
                let (up, back) = (smooth(span(k, 0.0, 0.50)), smooth(span(k, 0.16, 0.84)));
                looks([lerp(0.7, -0.7, k), lerp(lerp(2.0, 6.95, up), 7.7, smooth(span(k, 0.66, 0.34))), lerp(3.1, -3.4, back)], [1.1, lerp(2.9, 2.0, up), 8.6], lerp(56.0, 54.0, k))
            }
        };
        let eye = cam.basis().0;
        // It never comes between them and us.
        let (off, room) = (sub(tomato_at, eye), if shot == 4 && !telling { 0.0 } else { 3.4 });
        let tomato_at = if live::length(off) < room { add(eye, mul(live::unit(add(off, [0.0, -0.8, 0.0])), room)) } else { tomato_at };
        let other = shot == 3 || telling;
        // The caps: on to the next of their four aims at every beat, in four pictures; and cream, for a moment, on a snare.
        let n = b.floor() as i64;
        let step = smooth(span(b.fract() * self.cuts.long, 0.0, 4.0 / 30.0));
        let aims: [V3; 6] = std::array::from_fn(|i| add(aim(i, n - 1, finale), mul(sub(aim(i, n, finale), aim(i, n - 1, finale)), step)));
        let power = (0.50 + 0.50 * go.heat) * (1.0 - 0.94 * stopped);
        // The faster the song, the less the light jumps on a beat: it's never to flicker.
        let (kick, snap) = (cue.kick * self.steady(), cue.snap * self.steady());
        // On a snare they're all cream for a moment.
        let of = |i: usize| mix(if finale { vivid(DYES[(i + n.rem_euclid(7) as usize) % 7]) } else { vivid(hue) }, CREAM, 0.6 * snap);
        // Six on one spot would burn a hole in it.
        let mid = aims.iter().map(|a| a[0]).sum::<f32>() / 6.0;
        let gathered = (aims.iter().map(|a| (a[0] - mid).abs()).sum::<f32>() / 6.0 / 2.6).powi(2).clamp(0.12, 1.0);
        let much = (1.9 + 1.5 * kick + 0.5 * snap) * gathered * power * match shot {
            AT_DOOR if small => 1.5,
            _ if small => 1.2,
            AT_DOOR => 2.3,
            1 => 1.4,
            2 => 0.6,
            // Out at the balcony they're on a wall right behind it.
            3 => if n.rem_euclid(4) == 3 { 0.25 } else { 0.7 },
            _ => 1.0,
        };
        let warm = if self.night == Night::Birthday { [255, 176, 92] } else { [255, 226, 180] };
        let away = if other { 0.35 } else { 1.0 };
        let caps_on = |i: usize| lamp(cap(i), aims[i], of(i), much + 0.02, 9.5, 18.0);
        // A warm one on the band; the thermostat's own, on the wall it's on; and its light over everybody, from behind the band: all there is to
        // see of most of them is the edge it gives them.
        let key = lamp([1.2, HIGH - 0.6, 3.4], [STAR[0], DECK - 0.1, STAR[2] + 0.2], warm, away * 1.45 * (0.25 + 0.75 * power), 23.0, 16.0);
        let halo = lamp([SUN[0], SUN[1] - 0.6, 8.2], [SUN[0], SUN[1], DEEP], vivid(hue), away * if shot == 2 { 1.25 + 0.4 * kick } else { 0.85 + 0.55 * kick } * (0.4 + 0.6 * power), 74.0, 9.0);
        let over = lamp([SUN[0], SUN[1], 10.3], [SUN[0] * 0.5, 0.0, 1.0], vivid(hue), if telling { 0.5 } else { 1.9 + 1.0 * kick } * (0.35 + 0.65 * power), 80.0, 17.0);
        // Two behind the band, high up in the corners: whoever's before them has an edge of light.
        let behind = |i: usize| lamp([[-4.6, 6.9][i], 8.0, 10.6], [STAR[0], DECK + 0.9, STAR[2]], if shot == 2 && i == 1 { shade } else { mix(vivid(hue), CREAM, 0.25) }, match shot { 2 => if i == 0 { 0.35 } else { 1.6 }, 3 => 0.0, _ => 1.1 + 0.9 * kick } * power, 10.0, 15.0);
        // Without a graphics card it's the first four that light the place, and the first three that show in the air.
        let mut lamps = if camera.on_card() {
            vec![caps_on(0), caps_on(1), caps_on(2), caps_on(3), caps_on(4), caps_on(5), behind(0), behind(1), key, halo, over]
        } else {
            vec![caps_on(1), caps_on(4), key, halo, caps_on(0), caps_on(2), caps_on(3), caps_on(5), over]
        };
        // Which of them show in the air: the caps, and those behind the band, but for across a face.
        let beams = match shot { _ if !camera.on_card() => 2, 2 => 6, _ => 8 };
        if matches!(shot, 1 | AT_DOOR) {
            // Enough on the balcony to see who's in it, and on the carton to read it.
            // A little of it's on their backs, and more on their heads.
            lamps.push(lamp([-1.6, 7.6, -6.4], [0.0, RACK, 0.0], mix(vivid(hue), [90, 110, 190], 0.6), 0.42 * power + 0.1, 60.0, 9.5));
            lamps.push(lamp([0.0, 10.6, 1.6], [0.0, RACK, -0.05], vivid(hue), (1.5 + 0.8 * kick) * power, 50.0, 8.0));
        }
        if !other {
            lamps.push(lamp([CARTON[0] + 3.4, 7.4, 2.4], [CARTON[0] + CARTON_WIDE / 2.0, 3.6, CARTON[2]], mix(vivid(hue), [255, 240, 220], 0.55), 1.15 * power, 24.0, 12.0));
        }
        if shot == 2 {
            // From the front, on the face that fills the picture.
            lamps.push(lamp([STAR[0] - 2.2, DECK + 2.4, STAR[2] - 3.2], [STAR[0], DECK + 0.95, STAR[2]], [255, 236, 214], 0.55 * (0.3 + 0.7 * power), 16.0, 9.0));
        }
        for (x, z) in JELLIES {
            lamps.push(lamp([x, 1.3, z - 0.2], [x, 6.0, z], [255, 34, 30], (0.20 + 0.75 * cue.kick * go.heat) * (1.0 - 0.7 * stopped), 179.0, 4.2));
        }
        if telling {
            lamps.push(lamp([TELLS[0] - 1.9, 3.9, TELLS[2] + 3.0], [TELLS[0] + 0.1, 0.72, TELLS[2]], [255, 242, 220], 1.9, 9.0, 8.0));
        } else if shot == 4 {
            // Somebody's on the follow spot, and it's a tomato they're following.
            lamps.push(lamp(add(eye, [-1.2, 1.9, -1.0]), tomato_at, [255, 240, 214], 1.5 * power, 8.0, 9.0));
        }
        if other {
            // There's one every night the spot finds.
            lamps.push(lamp([-1.2, 5.2, 10.4], add(DENNIS, [0.0, 0.8, 0.0]), [255, 244, 224], 1.5 * power, 7.0, 10.0));
            for i in 0..8 {
                let band = cue.bands[(i * 2 + 1).min(cue.bands.len() - 1)].min(1.0);
                lamps.push(lamp([bottle_at(i), 0.8 + 2.0 * band, 0.2], [bottle_at(i), 0.6, 8.0], vivid(bottle_dye(i)), (0.25 + 1.25 * band) * if telling { 0.45 } else { 1.0 }, 62.0, 9.0));
            }
        }
        let mut dots = Vec::new();
        // What's behind us isn't made.
        let mut moving = if other { Mesh::new() } else { dial(self.pointer(go.at), By::Show, cue.kick * power) };
        moving.extend(caps(&aims, Some(mix([30, 30, 40], mix(hue, WHITE, 0.55 + 0.45 * cue.snap), power))));
        if !telling {
            moving.extend(jellies(self, go, By::Show, if other { [0.0, 0.2, 1.0] } else { [0.0, 0.35, -1.0] }, small));
        }
        moving.extend(tomato(tomato_at, spin, By::Show, if small { 16 } else if shot == 4 && !telling { 64 } else { 32 }, if shot == 3 { 1.0 } else { -1.0 }));
        let (mut mice, mut back) = self.dancing(go, b, tomato_at, &cam, !small && !camera.on_card(), telling.then_some(TELLS));
        let (mut players, sticks) = band(&Playing { b, t: go.clock(), kick: cue.kick, snap: cue.snap, loud: cue.loud, far: cue.far, rest: go.stopped }, small);
        if shot == 2 && let Some(singer) = players.first() {
            if small {
                // In so few lines a lens is a dot, and a dot's an eye: they've one long one there.
                let four = [(-0.17f32, 0.815f32), (0.17, 0.815), (0.17, 0.915), (-0.17, 0.915)].map(|(x, y)| on_head(&singer.pose, [x, y, -0.225]));
                moving.push(quad(four, sub(eye, four[0]), color(INK).unlit()));
            }
            // What they see out there: eight bottles, in both their lenses, the wrong way round.
            for side in if small { &[][..] } else { &[-1.0f32, 1.0][..] } {
                for i in 0..8 {
                    let level = cue.bands[(i * 2 + 1).min(cue.bands.len() - 1)].min(1.0) * power;
                    // On the front of a lens, which is turned out a little and up.
                    let p = |x: f32, y: f32| {
                        let u = -0.0330 + 0.0084 * (i as f32 + x);
                        on_head(&singer.pose, [0.0995 * side + 0.954 * u, 0.869 + 0.98 * y + 0.06 * u * side, -0.2035 + 0.301 * u * side + 0.20 * y])
                    };
                    let foot = -(0.036f32.powi(2) - (-0.0290 + 0.0084 * i as f32).powi(2)).max(0.0).sqrt() * 0.80;
                    let head = foot + (0.010 + 0.052 * level).min(-1.9 * foot);
                    let four = [p(0.0, foot), p(0.70, foot), p(0.70, head), p(0.0, head)];
                    moving.push(quad(four, sub(eye, four[0]), color(lit(bottle_dye(i), 0.05 + 0.25 * level)).unlit()));
                }
            }
        }
        if other {
            // We're over their shoulder: that's all of them there is.
            players.truncate(1);
        }
        if small && matches!(shot, 1 | AT_DOOR) {
            players.iter_mut().for_each(|m| m.pose.scale *= 1.35);
        }
        mice.extend(players);
        moving.extend(sticks);
        if !small {
            let at = add(SALAMI, [1.6 * (b * 0.10).sin(), 0.05 * hop(b.fract()), 1.0 * (b * 0.07).cos()]);
            moving.extend(salami(at, b * 0.1));
            mice.push(carried(at, 1.2 + b * 0.10, (b * PI).sin()));
            for i in 0..12 {
                if EGGS.contains(&i) {
                    moving.extend(egg([seat(i), RACK, -0.05], 0.10 * (b * PI + i as f32).sin() * go.heat));
                    continue;
                }
                // Those on the left have their ears up on the kick, and those on the right on the snare.
                let mut m = self.hatched(i).moved(Move::Bob, b, go.clock(), Detail::Hero);
                m.pose.ears = 0.15 + 0.85 * if i < 6 { cue.kick } else { cue.snap };
                m.pose.facing = PI;
                self.hush(&mut m.pose, go, 700 + i as u32);
                moving.extend(half_shell([seat(i), RACK, -0.05], i as u32));
                if other {
                    // From the stage they're as far off as anybody.
                    let mut faces = model::built(&m, model::Level::Low, false);
                    faces.extend(ears(&m.pose));
                    faces.iter_mut().for_each(|f| f.id = 1900 + i as u16);
                    back.push(Rc::new(faces));
                } else {
                    mice.push(m);
                }
            }
        }
        if self.night == Night::Birthday && !other {
            // Each of the candles is as high as one of the song's bands.
            for i in 0..8 {
                let level = cue.bands[(i * 2 + 1).min(cue.bands.len() - 1)].min(1.0) * (1.0 - 0.7 * stopped);
                moving.extend(flame(add(candle(i), [0.0, 1.46, 0.0]), 0.30 + 0.62 * level, 0.05 * wiggle(i as u32 + 60, go.clock(), 3.0), eye));
            }
        }
        if other {
            if telling {
                let (who, what) = tells(into);
                mice.push(who);
                moving.extend(what);
            }
            let mut d = dennis(DENNIS, PI);
            d.late = 0.0;
            let mut m = d.moved(Move::Fists, b, go.clock(), Detail::Hero);
            m.pose.facing = PI;
            self.hush(&mut m.pose, go, 699);
            if !telling {
                mice.push(m);
            }
            // The tops blow off the bottles, and what's in them goes up as far as the balcony.
            if go.heat > 0.55 && !small && go.stopped.is_none() {
                moving.extend(plumes(b, self.cuts.long, &mut dots));
            }
            let levels: [f32; 8] = std::array::from_fn(|i| cue.bands[(i * 2 + 1).min(cue.bands.len() - 1)].min(1.0) * (1.0 - 0.8 * stopped));
            for (i, level) in levels.into_iter().enumerate() {
                if let Some((p, m)) = live::onto(&cam, s, [bottle_at(i), 1.2 + 1.3 * level, 0.3]) {
                    s.glow.spot(p, m * 2.0, light(vivid(bottle_dye(i)), (0.06 + 0.26 * level) * power));
                }
            }
            moving.extend(stained(levels, power));
            moving.extend(bottles(levels, [0.0, 0.0, 1.0], 0.35 + 0.65 * power, small));
        }
        if !small {
            for i in 0..220u32 {
                let c = |w: u32| chance(i, w);
                let at = [lerp(-HALF, HALF, c(94)) + 0.4 * wiggle(i, go.clock(), 0.3), (HIGH * c(95) - go.clock() * (0.12 + 0.2 * c(96))).rem_euclid(HIGH), lerp(0.3, 10.0, c(97))];
                if live::length(sub(at, eye)) < 3.0 {
                    // A speck right in front of us would be as big as a plate.
                    continue;
                }
                dots.push(Dot { at, r: 0.010 + 0.010 * c(98), c: mix(lit(hue, -0.3), [226, 240, 248], 0.35 * c(99)) });
            }
        }
        // On the little sets there's more light about: there's nothing to be had from the dark in 48 lines.
        let wash = live::glow(lit(hue, 0.1), if finale { 0.38 } else { 0.30 } * (0.25 + 0.75 * power));
        let around = if small { IN_THE_DARK.map(|c| [c[0] * 1.3 + wash[0], c[1] * 1.3 + wash[1], c[2] * 1.1 + wash[2]]) } else if !camera.on_card() { IN_THE_DARK.map(|c| c.map(|v| v * 2.6)) } else if shot == 3 { IN_THE_DARK.map(|c| c.map(|v| v * 1.5)) } else { IN_THE_DARK };
        // The far ones are all drawn at once, which is less work: each lit as a whole, by the light there is where they are.
        let front = live::glow(if telling { mix(vivid(hue), CREAM, 0.8) } else { shade }, if telling { 0.16 } else if other { 0.55 } else { 0.34 } * (0.3 + 0.7 * power));
        lit_up(&mut moving, &back, &lamps, around, front, &cam);
        let shot = Shot {
            cam,
            fixed: if other { &self.back } else { &self.show },
            moving,
            mice,
            around,
            sun: None,
            front,
            floor: None,
            shadow: (!small).then_some((if telling { [58, 46, 60] } else { mix(lit(hue, -0.72), [10, 8, 22], 0.45) }, &|p: V3| if p[1] > RACK - 0.5 { RACK } else if p[1] > 1.1 { DECK } else { 0.0 })),
            lamps,
            beams,
            haze: if small { 0.030 } else { 0.10 },
            fog: None,
            screens: [self.written.as_ref(), None],
            dots,
        };
        camera.film(s, &shot);
        for i in 0..if other { 0 } else { 6 } {
            if let Some((p, m)) = live::onto(&shot.cam, s, cap(i)) {
                s.glow.spot(p, (m * 1.1).min(120.0), light(of(i), if small { 0.45 } else { 0.9 } * power));
            }
        }
        if small && finale {
            // Where the six come down is below a set's picture: there they go round the thermostat, a place on at every beat.
            for i in 0..6usize {
                let (sn, cs) = ((i as f32 + (n % 6) as f32 + step) / 6.0 * TAU).sin_cos();
                if let Some((p, m)) = live::onto(&shot.cam, s, [SUN[0] + 4.1 * sn, SUN[1] - 0.3 + 3.0 * cs, DEEP - 0.2]) {
                    s.glow.spot(p, m * 2.0, light(vivid(DYES[i + usize::from(i > 3)]), (0.65 + 0.45 * cue.kick) * power));
                }
            }
        }
        if !other && let Some((p, m)) = live::onto(&shot.cam, s, SUN) {
            s.glow.spot(p, m * (4.0 + 0.8 * cue.kick), light(lit(hue, 0.1), (0.30 + 0.30 * cue.kick) * (0.3 + 0.7 * power)));
        }
        s.develop();
        if !small {
            s.corners(0.30);
        }
        if telling && into > 1.7 {
            told(s);
        }
    }
}

/// `crowd`, in the light there is where each of them is, onto `out`: the lamps', what's `around`, and what they get from the front, as `cam` sees
/// them, which is only the side of them that's turned to it.
fn lit_up(out: &mut Mesh, crowd: &[Rc<Mesh>], lamps: &[pms_draw::solid::Spot], around: [[f32; 3]; 6], front: [f32; 3], cam: &Cam) {
    let (eye, _, _, ahead, _) = cam.basis();
    let mut all = Lamps::default();
    lamps.iter().for_each(|l| all.add(*l));
    out.reserve(crowd.iter().map(|m| m.len() / 2).sum());
    for one in crowd {
        let mid = one.iter().fold([0.0f32; 3], |m, f| add(m, mul(add(f.pts[0], f.pts[2]), 0.5 / one.len() as f32)));
        let mut cube = around;
        all.onto(mid, &mut cube);
        for (way, c) in cube.iter_mut().enumerate() {
            let toward = if way % 2 == 0 { -ahead[way / 2] } else { ahead[way / 2] }.max(0.0);
            (0..3).for_each(|i| c[i] += front[i] * toward);
        }
        let ctx = Ctx { probe: Some(cube), ..Ctx::default() };
        out.extend(one.iter().filter(|f| dot(f.n, sub(f.pts[0], eye)) < 0.0).map(|f| {
            let mut f = *f;
            if f.mat.lit {
                let light = lit3(f.n, 0.0, &ctx);
                let c = f.mat.color;
                f.mat = color(std::array::from_fn(|i| (f32::from(c[i]) * light[i]).min(255.0) as u8)).unlit();
            }
            f
        }));
    }
}

/// Who tells you it's over, down at the front.
const TELLS: V3 = [0.75, 0.0, 5.65];

/// They tip the carton for its last drop, wait, put it down, and look at us.
fn tells(into: f32) -> (Mouse, Mesh) {
    let mut q = rest(TELLS, PI + 0.16);
    q.scale = 1.05;
    let up = smooth(span(into, 0.0, 0.35)) * (1.0 - smooth(span(into, 1.25, 0.35)));
    let shake = 0.03 * (into * 34.0).sin() * hop(span(into, 0.95, 0.30));
    let held = |x: f32| paw([x, 0.50, -0.36], [if x > 0.0 { -1.0 } else { 1.0 }, 0.0, 0.0], FIST);
    let high = |x: f32| paw([x, 0.98 + shake, -0.26], [if x > 0.0 { -1.0 } else { 1.0 }, 0.0, 0.0], FIST);
    let glad = smooth(span(into, 1.55, 0.22));
    let aside = paw([0.46, 0.46, -0.24], [-1.0, 0.0, 0.0], FIST);
    paws::arms_of(&mut q, [held(0.15).toward(high(0.15), up).toward(aside, glad), held(-0.15).toward(high(-0.15), up).toward(paws::HIPS, glad)]);
    (q.nod, q.jaw) = (0.03 - 0.66 * up + 0.02 * smooth(span(into, 1.55, 0.3)), 0.75 * up);
    (q.ears, q.tilt, q.hop) = (lerp(0.2, 1.0, glad), 0.10 * glad, 0.05 * glad * hop(span(into, 1.6, 0.25)));
    // The smile comes slower than the hands, and once it's there it stays.
    let smile = smooth(span(into, 1.62, 0.5));
    let mut out = Mesh::new();
    let hands = (hand_of(&q, 0), hand_of(&q, 1));
    let mid = add(hands.0, mul(sub(hands.1, hands.0), 0.5 * (1.0 - glad)));
    // A carton of a size to hold, tipped by how high it is.
    let tip = 2.35 * up + 0.06;
    let place = |m: Mesh, out: &mut Mesh| out.extend(m.into_iter().map(|f| {
        let way = |p: V3| turn(turn(p, [-tip, 0.0, 0.0]), [0.0, q.facing, 0.0]);
        let pts = f.pts.map(|p| add(mid, way(p)));
        Face { pts, n: way(f.n), obj: pts, ..f }
    }));
    let (w, h) = (0.115f32, 0.17f32);
    let blue = color([26, 92, 178]);
    let mut m = pms_draw::solid::cube([-w, -h, -w], [w, h, w], pms_draw::solid::all(color([246, 238, 218])), false);
    m.push(quad([[-w, h * 0.1, -w - 0.003], [w, h * 0.1, -w - 0.003], [w, h, -w - 0.003], [-w, h, -w - 0.003]], [0.0, 0.0, -1.0], blue));
    m.push(quad([[-w, h * 0.1, w + 0.003], [w, h * 0.1, w + 0.003], [w, h, w + 0.003], [-w, h, w + 0.003]], [0.0, 0.0, 1.0], blue));
    for way in [-1.0f32, 1.0] {
        m.push(quad([[-w, h, way * w], [w, h, way * w], [w, h + 0.10, 0.0], [-w, h + 0.10, 0.0]], [0.0, 0.6, way], blue));
        m.push(quad([[way * w, h, -w], [way * w, h, w], [way * w, h + 0.10, 0.0], [way * w, h + 0.10, 0.0]], [way, 0.2, 0.0], color([20, 72, 142])));
    }
    m.extend(slab([-w, h + 0.09, -0.008], [w, h + 0.15, 0.008], color([232, 228, 214])));
    place(m, &mut out);
    // The drop.
    let fall = into - 0.55;
    let mouth = on_head(&q, [0.0, 0.74, -0.26]);
    if (0.0..0.26).contains(&fall) {
        let from = add(mouth, [0.0, 0.42, 0.0]);
        out.extend(blob([from[0], from[1] - 6.2 * fall * fall, from[2]], [0.026, 0.036, 0.026], 8, WHITE).into_iter().map(|mut f| { f.mat = f.mat.unlit(); f }));
    }
    (Mouse { pose: q, fur: [196, 188, 180], detail: Detail::Face, props: if smile > 0.0 { vec![Prop::Smile, Prop::Lids((40.0 * smile) as u8), Prop::Cheeks((80.0 * smile) as u8)] } else { Vec::new() } }, out)
}

/// What they had to say.
fn told(s: &mut Stage) {
    let text = t::ITS_OVER.t();
    let w = word(cast_for(text, &LOUD), text, 0.02);
    // Its edge is a dot wide on a set, where there's nothing narrower.
    let (cap, mid, edge) = if s.small() { (62.0, s.middle().0, 10.0) } else { (52.0, s.middle().0, 3.0) };
    for i in 0..8 {
        let (dy, dx) = (i as f32 / 8.0 * TAU).sin_cos();
        s.say(&w, (mid + edge * dx, 402.0 + edge * dy), cap, Set::Middle, INK);
    }
    s.say(&w, (mid, 402.0), cap, Set::Middle, WHITE);
}

/// A candle's flame at `at`, that high, leaning: seen from `eye`.
fn flame(at: V3, tall: f32, lean: f32, eye: V3) -> Mesh {
    let toward = sub(eye, at);
    let across = live::unit([toward[2], 0.0, -toward[0]]);
    let mut out = Mesh::new();
    for (k, near, c) in [(1.0f32, 0.0f32, [255, 150, 44]), (0.66, 0.02, [255, 214, 110]), (0.36, 0.04, [255, 252, 226])] {
        let p = |x: f32, y: f32| add(add(at, mul(live::unit(toward), near)), add(mul(across, x * 0.15 * k + lean * y * y), [0.0, y * tall * k, 0.0]));
        let c = color(c).unlit();
        // Up its side: round at the foot, and drawn out to a point.
        const SIDE: [P; 8] = [(0.0, 0.0), (0.62, 0.05), (0.94, 0.16), (1.0, 0.29), (0.82, 0.46), (0.50, 0.65), (0.22, 0.83), (0.0, 1.0)];
        for w in SIDE.windows(2) {
            out.push(quad([p(-w[0].0, w[0].1), p(w[0].0, w[0].1), p(w[1].0, w[1].1), p(-w[1].0, w[1].1)], toward, c));
        }
    }
    out
}

/// Eight threads of smoke, from eight candles that were lit until just now.
fn smoke(since: f32) -> Mesh {
    let mut out = Mesh::new();
    for i in 0..8 {
        let at = add(candle(i), [0.0, 1.55, 0.0]);
        let high = 0.8 + 3.2 * span(since, 0.0, 3.0);
        let p = |k: f32| {
            let y = k * high;
            [at[0] + 0.16 * k * (y * 2.6 - since * 2.0 + i as f32 * 1.7).sin(), at[1] + y, at[2]]
        };
        for j in 0..14 {
            let (a, b) = (p(j as f32 / 14.0), p((j + 1) as f32 / 14.0));
            let half = |k: f32| 0.045 * (1.0 - k) + 0.012;
            let (g, h) = (half(j as f32 / 14.0), half((j + 1) as f32 / 14.0));
            out.push(quad([add(a, [-g, 0.0, 0.0]), add(a, [g, 0.0, 0.0]), add(b, [h, 0.0, 0.0]), add(b, [-h, 0.0, 0.0])], [0.0, 0.0, -1.0], color(mix([150, 158, 166], [232, 236, 232], j as f32 / 14.0)).unlit()));
        }
    }
    out
}

/// The bottles' tops, off, and the foam after them: every four beats, one after another along the row.
fn plumes(b: f32, long: f32, dots: &mut Vec<Dot>) -> Mesh {
    let mut out = Mesh::new();
    for i in 0..8usize {
        let kind = BOTTLES[[0, 3, 1, 2, 0, 1, 3, 2][i]];
        let neck = [bottle_at(i), 0.12 + kind[kind.len() - 1].1, -0.12];
        let since = (b - i as f32 * 0.25).rem_euclid(4.0) * long;
        for n in 0..44u32 {
            let who = i as u32 * 64 + n;
            let t = since - 0.45 * chance(who, 101);
            if !(0.0..0.8).contains(&t) {
                continue;
            }
            let (vx, vz) = ((chance(who, 102) - 0.5) * 1.7, 0.5 + 1.6 * chance(who, 103));
            let at = add(neck, [vx * t, 5.6 * t - 7.0 * t * t, vz * t]);
            dots.push(Dot { at, r: (0.07 + 0.12 * chance(who, 104)) * (1.0 - t / 0.9), c: mix(bottle_dye(i), WHITE, 0.55 + 0.45 * chance(who, 105)) });
        }
        if since < 0.9 {
            let t = since;
            out.extend(blob(add(neck, [0.7 * t * if i % 2 == 0 { 1.0 } else { -1.0 }, 6.4 * t - 7.0 * t * t, 2.4 * t]), [0.26, 0.11, 0.26], 8, [232, 226, 214]));
        }
    }
    out
}

/// `text` on up to `most` lines of about `each` letters, a word that's longer than that gone on with on the next; or nothing, if it's in letters
/// there are none of.
fn lines(text: &str, each: usize, most: usize) -> Vec<String> {
    let known = |c: char| matches!(c as u32, 0..0x530 | 0x1e00..0x2100 | 0x3000..0xa000 | 0xac00..0xd7a4 | 0xff00..0xfff0);
    if text.chars().filter(|c| !known(*c)).count() * 3 > text.chars().count() {
        return Vec::new();
    }
    // Two of the Latin letters go in the room of one of the others.
    let wide = text.chars().any(|c| c as u32 >= 0x3000);
    let each = if wide { each / 2 + 1 } else { each }.max(2);
    let mut short = String::new();
    for w in text.split_whitespace() {
        // One that's longer than that is cut in even pieces, but for a letter or two over in what's spelled out.
        let count = w.chars().count();
        let piece = if count > each + if wide { 0 } else { 2 } { count.div_ceil(count.div_ceil(each)) } else { count };
        for (i, c) in w.chars().enumerate() {
            if i > 0 && i % piece == 0 {
                short.push(' ');
            }
            short.push(c);
        }
        short.push(' ');
    }
    let mut out = live::split(&short, each, most);
    // What's over goes at a word, and there are three dots for it.
    if let Some(l) = out.last_mut() && l.chars().count() > each + 3 {
        let some: String = l.chars().take(each + 1).collect();
        *l = some.rsplit_once(' ').map_or(some.clone(), |(a, _)| a.to_string()) + "...";
    }
    out
}

/// The title in magnets, stuck on by hand: up to two dozen letters big and on three lines, and smaller past that. With no title it's the channel's.
fn stick(go: &Go) -> Vec<Magnet> {
    let title = go.title.trim();
    let mut out = Vec::new();
    // Where they go: under the top, from the left.
    let (left, top, wide) = (-7.0f32, 13.2f32, 12.9f32);
    let count = title.chars().filter(|c| !c.is_whitespace()).count();
    let (each, most) = match count { 0..=24 => (9, 3), 25..=44 => (13, 4), _ => (16, 5) };
    let lines = lines(title, each, most);
    if lines.is_empty() {
        for (i, l) in logo().letters.iter().enumerate() {
            let [a, _, b, _] = l.bounds();
            let cap = 5.0;
            out.push(Magnet { cut: Relief::new(l.clone(), 0.07, 60.0), dye: [0, 2, 5][i], at: (-0.8 + ((a + b) / 2.0 - 1.11) * cap, 9.0 - if i == 0 { 0.8 } else { 0.0 }), cap, tilt: (chance(go.seed, 81 + i as u32) - 0.5) * 0.24 });
        }
        return out;
    }
    let tall = 10.4 / most as f32;
    let mut n = 0u32;
    for (row, line) in lines.iter().enumerate() {
        let l = word(cast_for(line, &FIGURE), line, 0.10);
        let cap = (tall * 0.72).min(wide / l.wide.max(0.1));
        let y = top - tall * (row as f32 + 0.5);
        for one in &l.letters {
            let [a, b, c, d] = one.path.bounds();
            n += 1;
            let c1 = |w: u32| chance(go.seed.wrapping_add(n), w);
            out.push(Magnet {
                cut: Relief::new(one.path.clone(), 0.085, 46.0),
                dye: (n as usize * 3 + (c1(82) * 2.0) as usize) % 7,
                at: (left + (one.x + (a + c) / 2.0) * cap, y + (0.5 - (b + d) / 2.0) * cap + (c1(83) - 0.5) * 0.28),
                cap,
                tilt: (c1(84) - 0.5) * 0.31,
            });
        }
    }
    out
}
