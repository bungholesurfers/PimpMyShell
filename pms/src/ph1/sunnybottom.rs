//! SUNNYBOTTOM: a festival in a field of mud, at night. The stage is exactly one beat away: a kick lights it, a ring leaves it through
//! the mud, and the ring gets to us on the next kick. Wherever it passes, everybody goes up with it, and comes down a little lower than they were.
//!
//! In twenty-four seconds a field of rats is a field of ears, with a light still on under each; and the stage has gone down with them, playing. The
//! only one still on top is whoever's been on somebody's shoulders all the while, and hasn't looked down.
//!
//! One night differs from the next by its seed (`Night`): the weather, the capes, which way about the field is, which of the two Dennis is, what comes up out of the mud
//! where the one below went in, and the order of the shots between.
//!
//! What's wet is painted: the mud and the sky over it are worked out a point at a time behind everything that's built (`Field::ground`), by where the
//! light of the stage's two tubes goes when it's thrown back at us. What stands in it is cut off where it goes in.

use std::arch::x86_64::*;
use std::f32::consts::{PI, TAU};
use std::ops::{Add, Div, Mul, Sub};
use std::sync::LazyLock;

use pms_draw::solid::{Cam, Face, Mat, Mesh, Rgb, Sheet, V3, add, color, cross, dot, lerp as lerp3, mul, shade, sub};

use super::live::{self, Camera, Cuts, Dot, Shot, blob, looks, quad, rod, slab};
use super::look::{CREAM, DYES, HAND, INK, LOUD, WHITE, cast_for, wrapped};
use super::moves::Move;
use super::place::{BAND, Go, Place, dennis, dot as drummer, walt};
use crate::feed::motion::ease::{chance, hop, lerp, smooth, span};
use crate::feed::motion::ink::Path;
use crate::feed::motion::letters::{Set, word};
use crate::feed::motion::sheet::clouds;
use crate::feed::motion::{Stage, faint, light, lit};
use crate::feed::pic::mix;
use crate::feed::shape::Map;
use crate::lang::ph1 as t;
use crate::mice::cast::{Level, built};
use crate::mice::paws::{self, DOWNISH, FIST, OPEN, UP, both, paw};
use crate::mice::{Detail, FUR, Leg, Mouse, Prop, Squeak, rest};

/// How far off the stage is, and how it's built: an H, two tubes and the pipe between. How far out the middle of each tube is, how big round, how tall,
/// and where the pipe's middle is and how big round that is; and what the band stand on, in front of it.
const STAGE: f32 = 52.0;
const TUBE: f32 = 3.3;
const ROUND: f32 = 1.55;
const TALL: f32 = 12.0;
const PIPE: (f32, f32) = (6.1, 1.35);
const DECK: f32 = 1.5;
/// What's in them.
const LEFT: [Rgb; 2] = [[222, 30, 44], [255, 120, 40]];
const RIGHT: [Rgb; 2] = [[16, 160, 150], [40, 110, 235]];
const ACROSS: Rgb = [255, 196, 48];
const FOOT: Rgb = [255, 233, 176];
const MUD: Rgb = [104, 62, 38];
const BROWN: Rgb = [142, 98, 66];
const WELLIES: Rgb = [104, 176, 62];
/// How far from us the ring sets off, and where it's as near as we are, a beat on.
const SETS_OFF: f32 = 50.0;
const GETS_HERE: f32 = 7.0;
/// Where the pair are, the one on the other's shoulders; how big the one below is, and how high he carries whoever's up there.
const PAIR: V3 = [0.0, 0.0, 13.0];
const CARRIES: f32 = 1.30;
const PERCH: f32 = 0.70 * CARRIES - 0.17;

/// When each shot ends, in seconds. The field's first; then the two of them, from the stage, and from over it, in the night's own order; then the one
/// below; and the field again.
static ENDS: [f32; 5] = [4.0, 8.0, 11.0, 15.0, 19.0];
const FIELD: usize = 0;
const PAIRED: usize = 1;
const SHOWN: usize = 2;
const OVER: usize = 3;
const CHIN: usize = 4;
const EARS: usize = 5;

/// What one play has that the next hasn't: all of it by its seed.
#[derive(Clone, Copy)]
struct Night {
    /// 1, or -1 for the field the other way about: the signs, the sheet, whoever's either side.
    side: f32,
    weather: Weather,
    capes: Capes,
    /// Whether it's Dennis who does the carrying.
    carries: bool,
    /// What comes up out of the mud in the end.
    up: Up,
    /// Which shots there are, in order.
    shots: [usize; 6],
}

#[derive(Clone, Copy, PartialEq)]
enum Weather {
    Rain,
    Stars,
    Fog,
}

/// Every color there is; everybody in the yellow ones they were selling at the gate; or one half of the field against the other.
#[derive(Clone, Copy, PartialEq)]
enum Capes {
    Any,
    Yellow,
    Halves,
}

#[derive(Clone, Copy, PartialEq)]
enum Up {
    Thumb,
    Lighter,
    Boot,
}

impl Night {
    fn of(seed: u32) -> Night {
        let one = |what: u32, n: usize| ((chance(seed, what) * n as f32) as usize).min(n - 1);
        Night {
            side: [1.0, -1.0][one(901, 2)],
            weather: [Weather::Rain, Weather::Stars, Weather::Fog][one(902, 3)],
            capes: [Capes::Any, Capes::Any, Capes::Yellow, Capes::Halves][one(903, 4)],
            carries: one(904, 5) < 2,
            up: [Up::Thumb, Up::Lighter, Up::Boot][one(905, 3)],
            shots: [[FIELD, PAIRED, SHOWN, OVER, CHIN, EARS], [FIELD, SHOWN, PAIRED, OVER, CHIN, EARS], [FIELD, PAIRED, OVER, SHOWN, CHIN, EARS]][one(906, 3)],
        }
    }

    fn dye(&self, r: &Raver) -> Rgb {
        match self.capes {
            Capes::Any => r.dye,
            // Not one of them quite the same as the next.
            Capes::Yellow => mix([255, 206, 30], [255, 156, 22], r.die[1]),
            Capes::Halves => if r.at[0] * self.side < 0.0 { mix([240, 40, 120], [255, 84, 60], r.die[1]) } else { mix([30, 200, 190], [40, 130, 250], r.die[1]) },
        }
    }
}

/// One of the crowd: where they stand, what they've got on, and what's theirs alone.
#[derive(Clone, Copy)]
struct Raver {
    at: V3,
    turn: f32,
    dye: Rgb,
    fur: Rgb,
    tall: f32,
    die: [f32; 4],
    /// In the way that's kept clear, until there's nobody to keep it.
    last: bool,
}

/// How one of them is at a moment: how deep they're in, how far up they've gone with the ring, how long they're drawn out, how far their arms are up,
/// how far they lean, and how the ring has them (1 as it's there).
#[derive(Clone, Copy, Default)]
struct How {
    deep: f32,
    up: f32,
    long: f32,
    arms: f32,
    lean: f32,
    ring: f32,
}

/// The place as it is for one picture.
struct Now<'a> {
    go: &'a Go<'a>,
    night: Night,
    shot: usize,
    /// Seconds into the video and into this shot, and how far through it, 0 to 1.
    at: f32,
    into: f32,
    k: f32,
    /// Seconds on a clock that goes on; and the beats.
    t: f32,
    b: f32,
    beat: f32,
    /// How much of the last kick's still in the lights, and how high each tube stands, and the pipe.
    kick: f32,
    full: [f32; 3],
    /// The rings: when each set off, and how strong it is. The latest first.
    rings: [(f32, f32); 3],
    /// How far the stage has gone down.
    down: f32,
    /// How bright the cloud is with lightning, and which way.
    flash: (f32, f32),
    small: bool,
}

impl Now<'_> {
    /// How far from the stage a ring's got, `k` of the way through its beat: as evenly down the picture as it can be, so it slows as it comes to us.
    fn reach(&self, k: f32) -> f32 {
        if self.shot == OVER {
            return lerp(1.0, 42.0, k);
        }
        let u = k.max(0.0).powf(1.5);
        STAGE - 1.0 / (1.0 / SETS_OFF + u * (1.0 / GETS_HERE - 1.0 / SETS_OFF))
    }

    /// And the other way about: how much of a beat it takes to get as far as `from`.
    fn takes(&self, from: f32) -> f32 {
        if self.shot == OVER {
            return (from - 1.0) / 41.0;
        }
        let near = (STAGE - from).clamp(3.0, SETS_OFF);
        ((1.0 / near - 1.0 / SETS_OFF) / (1.0 / GETS_HERE - 1.0 / SETS_OFF)).max(0.0).powf(1.0 / 1.5)
    }

    /// How long ago each of the rings got `from` the stage, in seconds.
    fn since(&self, from: f32) -> [(f32, f32); 3] {
        let late = self.beat * self.takes(from);
        self.rings.map(|(when, much)| (self.at - when - late, much))
    }

    /// How deep somebody's in who goes down by `by` seconds: a notch as each ring gets to them, and if none does, slowly.
    fn notched(&self, from: f32, by: impl Fn(f32) -> f32) -> f32 {
        self.notch(&self.since(from), by)
    }

    fn notch(&self, since: &[(f32, f32); 3], by: impl Fn(f32) -> f32) -> f32 {
        let last = since.iter().position(|(s, _)| *s >= 0.0);
        let creeps = by(self.at - 1.9);
        let Some(i) = last else { return creeps };
        let to = by(self.at - since[i].0);
        let was = since.get(i + 1).map_or(creeps, |s| by(self.at - s.0));
        lerp(was, to, smooth(span(since[i].0, 0.09, 0.10))).max(creeps)
    }

    /// How deep the one who carries the other is: as long as it's him that we're looking at, he goes when he's to.
    fn carried(&self) -> f32 {
        match self.shot {
            CHIN => by(self.k * 4.0, &[(0.0, 0.74), (0.9, 0.84), (1.9, 0.97), (2.5, 1.10), (2.9, 1.62), (4.0, 1.70)]),
            EARS => 1.70,
            _ => self.notched(STAGE - PAIR[2], carried),
        }
    }

    /// What a ring does to somebody `from` the stage: how far up it has them, and how much it's just let them drop.
    fn heaved(&self, from: f32) -> (f32, f32) {
        heaved(&self.since(from))
    }
}

fn heaved(since: &[(f32, f32); 3]) -> (f32, f32) {
    since.iter().fold((0.0, 0.0), |(up, drop), (s, much)| {
        let u = if *s < 0.0 { smooth(1.0 + s / 0.10) } else { 1.0 - smooth(s / 0.20) };
        (f32::max(up, u * much), f32::max(drop, hop(span(*s, 0.14, 0.26)) * much))
    })
}


pub(super) struct Field {
    crowd: Vec<Raver>,
    mud: Vec<[i8; 4]>,
    /// What never moves: the hills, and the tents on them; and the same in fog.
    fixed: [Mesh; 2],
    night: Night,
    cuts: Cuts,
    at: f32,
    rings: [(f32, f32); 3],
    kicks: u32,
    beat: u32,
    /// The song's name on a bedsheet: from behind it, with the light coming through; and from the stage.
    sheets: Option<[Sheet; 2]>,
    /// What the signs say, one over the other.
    signs: Sheet,
    wet: Vec<[u8; 4]>,
    under: Vec<[f32; 4]>,
    air: Air,
    cast: Cast,
    /// How each of the crowd is, this picture.
    hows: Vec<How>,
}

pub(super) fn new(small: bool) -> Field {
    Field { crowd: crowd(small), mud: mud(), fixed: [false, true].map(|fog| hills(small, fog)), night: Night::of(0), cuts: Cuts::new(&ENDS), at: 0.0, rings: NONE, kicks: 0, beat: 0, sheets: None, signs: signs(small), wet: Vec::new(), under: Vec::new(), air: Air::default(), cast: Cast::default(), hows: Vec::new() }
}

const NONE: [(f32, f32); 3] = [(-90.0, 0.0); 3];

/// How far down everybody is by `at` seconds; and the one who carries the other, who has more to carry.
fn sunk(at: f32) -> f32 {
    by(at, &[(0.0, 0.05), (4.0, 0.17), (8.0, 0.33), (11.0, 0.45), (15.0, 0.64), (19.0, 0.82), (21.0, 0.87), (24.0, 0.91)])
}

fn carried(at: f32) -> f32 {
    by(at, &[(0.0, 0.05), (4.0, 0.20), (8.0, 0.42), (11.0, 0.55), (15.0, 0.80)])
}

fn by(at: f32, steps: &[(f32, f32)]) -> f32 {
    for two in steps.windows(2) {
        if at < two[1].0 {
            return lerp(two[0].1, two[1].1, span(at, two[0].0, two[1].0 - two[0].0));
        }
    }
    steps.last().map_or(0.0, |s| s.1)
}

impl Place for Field {
    fn begin(&mut self, seed: u32) {
        (self.cuts, self.at, self.rings, self.sheets, self.night) = (Cuts::new(&ENDS), 0.0, NONE, None, Night::of(seed));
    }

    fn draw(&mut self, s: &mut Stage, camera: &mut Camera, go: &Go) -> f32 {
        let now = self.now(s, go);
        if self.sheets.is_none() {
            // A song with no name: whoever's it is; and if that's nobody, where we are.
            let says = [go.title, go.artist, t::MUD_HERE.t()].into_iter().find(|t| !t.trim().is_empty()).unwrap_or_default();
            self.sheets = Some([false, true].map(|front| bedsheet(says, front, s.small())));
        }
        let cam = self.camera(&now);
        let l = Lens::of(&cam, s);
        self.hows = self.crowd.iter().map(|r| self.how(r, &now)).collect();
        self.ground(s, &l, &now);
        let mut moving = Mesh::new();
        let mut dots = Vec::new();
        tubes(&mut moving, &now);
        self.cast.pictures = self.cast.pictures.wrapping_add(1);
        rigging(&mut self.cast, &mut moving, &mut dots, &l, &now);
        for (r, how) in self.crowd.iter().zip(&self.hows).filter(|(r, _)| !r.last || now.shot == EARS) {
            raver(&mut moving, &mut dots, &l, r, how, &now);
        }
        if now.night.weather == Weather::Fog && now.shot != OVER {
            let kick = 0.35 + 0.9 * now.kick;
            moving.iter_mut().for_each(|f| f.mat.color = in_fog(f.mat.color, mul(add(f.pts[0], f.pts[2]), 0.5), l.eye, kick));
            dots.iter_mut().for_each(|d| d.c = in_fog(d.c, d.at, l.eye, kick));
        }
        pair(&mut self.cast, &mut moving, &now);
        let sheet = now.shot == SHOWN || now.shot == FIELD || now.shot == EARS;
        if sheet {
            self.banner(&mut moving, &now);
        }
        self.boards(&mut moving, &now);
        splashes(&mut dots, &l, &now);
        if now.night.weather == Weather::Stars {
            stars(&mut dots, &l, &now);
        }
        bulbs(&mut moving, &mut dots, &now, self.notched_far(&now));
        moving.retain(|f| dot(f.n, sub(f.pts[0], l.eye)) < 0.0);
        let shown = self.sheets.as_ref().map(|s| &s[usize::from(now.shot == SHOWN)]);
        let shot = Shot { cam, fixed: &self.fixed[usize::from(now.night.weather == Weather::Fog)], moving, mice: Vec::new(), around: around(&now), sun: None, front: [0.0; 3], floor: None, shadow: None, lamps: Vec::new(), beams: 0, haze: 0.0, fog: None, screens: [shown, Some(&self.signs)], dots };
        camera.film(s, &shot);
        self.air.clear(s);
        if now.night.weather == Weather::Stars {
            let [x, y, z] = l.at(moon(&now.night));
            if z > 1.0 {
                self.air.spot((x, y), 62.0 * l.k / z, light([176, 190, 255], 0.30));
            }
        }
        if now.shot != SHOWN {
            self.air.beams(&l, &now);
        }
        for (x, c) in [(-TUBE, LEFT[1]), (TUBE, RIGHT[0])] {
            let [x, y, z] = l.at([x, 6.0 - now.down, STAGE]);
            if z > 8.0 {
                let m = l.k / z;
                let much = if now.shot == EARS { 0.55 } else { 1.0 };
                self.air.spot((x, y), 9.0 * m, light(c, 0.30 * much));
                self.air.spot((x, y), 26.0 * m, light(c, 0.20 * much));
            }
        }
        if now.night.up == Up::Lighter && let Some((at, k)) = held(&now) && k > 0.8 {
            let [x, y, z] = l.at(add(flame(at, &now), [0.0, 0.05, 0.0]));
            if z > 0.5 {
                self.air.spot((x, y), 0.55 * l.k / z, light([255, 150, 60], 0.55 + 0.06 * (now.t * 23.0).sin()));
                self.air.spot((x, y), 0.15 * l.k / z, light([255, 210, 130], 0.8));
            }
        }
        if now.night.weather == Weather::Rain {
            rain(s, &l, &now);
        }
        self.air.bloom(s, 0.7);
        self.air.over(s);
        if go.over && now.shot == CHIN && now.into > 1.1 && !now.small {
            let text = t::ITS_OVER.t();
            let w = word(cast_for(text, &LOUD), text, 0.02);
            let x = s.middle().0;
            for (dx, dy) in [(-3.0, 0.0), (3.0, 0.0), (0.0, -3.0), (0.0, 3.0), (-2.0, -2.0), (2.0, 2.0), (-2.0, 2.0), (2.0, -2.0)] {
                s.say(&w, (x + dx, 408.0 + dy), 52.0, Set::Middle, INK);
            }
            s.say(&w, (x, 408.0), 52.0, Set::Middle, CREAM);
        }
        if now.shot == EARS { smooth(span(now.into, 1.2, 0.8)) } else { 0.0 }
    }
}

/// The light there is on whoever's built whole: the left tube's on one side of them, the right one's on the other, and what's between them from the
/// stage.
fn around(now: &Now) -> [[f32; 3]; 6] {
    let k = 0.80 + 0.35 * now.kick;
    let of = |c: [f32; 3], much: f32| c.map(|v| v * much);
    let behind = if now.shot == PAIRED || now.shot == CHIN { 0.95 } else { 1.0 };
    [of([0.12, 0.72, 0.80], k), of([1.05, 0.24, 0.16], k), of([0.55, 0.42, 0.46], k), [0.10, 0.06, 0.05], of([1.0, 0.80, 0.62], k * behind), if now.small { [0.20, 0.10, 0.12] } else if now.shot == FIELD || now.shot == EARS { [0.66, 0.42, 0.42] } else { [0.30, 0.21, 0.27] }]
}

impl Field {
    /// What this picture goes by; and the shots and the rings gone on with.
    fn now<'a>(&mut self, s: &Stage, go: &'a Go<'a>) -> Now<'a> {
        let (at, cue) = (go.at, go.cue);
        // Back at the start: as if it hadn't begun.
        if at + 0.5 < self.at {
            self.begin(go.seed);
        }
        // And time that's gone on without us: straight to what's on by now.
        if ENDS.get(self.cuts.shot).is_some_and(|end| at > end + 2.2) {
            let shot = ENDS.iter().position(|end| at < *end).unwrap_or(ENDS.len());
            (self.cuts.shot, self.cuts.began) = (shot, shot.checked_sub(1).and_then(|i| ENDS.get(i)).copied().unwrap_or(0.0));
        }
        self.at = at;
        self.cuts.goes(cue.beat, at, 4);
        // Each kick's a ring; and where there's a beat and nothing's hit on it, there's a faint one.
        let beat = go.beat.clamp(0.2, 2.0);
        let gone = at - self.rings[0].0;
        let quiet = cue.beat != self.beat && gone > 2.2 * beat && go.stopped.is_none() && cue.loud > 0.05;
        if (cue.kicks != self.kicks && gone > 0.28) || quiet {
            self.rings = [(at, if quiet { 0.4 } else { 0.65 + 0.35 * cue.loud.min(1.0) }), self.rings[0], self.rings[1]];
        }
        (self.kicks, self.beat) = (cue.kicks, cue.beat);
        let n = cue.bands.len();
        let of = |a: usize, z: usize| cue.bands[a.min(n - 1)..=z.min(n - 1)].iter().sum::<f32>() / (z.min(n - 1) + 1 - a.min(n - 1)) as f32;
        let night = self.night;
        let shot = night.shots[self.cuts.shot.min(5)];
        // Lightning: it flickers once as it goes.
        let struck = |when: f32| { let s = at - when; if s < 0.0 { 0.0 } else { (-s * 4.0).exp() * (0.7 + 0.3 * (s * 23.0).cos()) } };
        Now {
            go, night, shot, at, into: (at - self.cuts.began).max(0.0), k: self.cuts.along(at).min(1.0), t: go.clock(), b: go.beats(), beat,
            kick: (-gone.max(0.0) * 5.0).exp() * self.rings[0].1,
            full: [of(0, 1), of(6, 7), cue.loud.clamp(0.0, 1.0)],
            rings: self.rings,
            down: by(at, &[(0.0, 0.0), (4.0, 0.5), (8.0, 1.1), (11.0, 1.7), (15.0, 2.6), (19.0, 3.7), (24.0, 4.5)]),
            flash: (if night.weather == Weather::Rain { struck(5.6).max(struck(7.0)).max(struck(20.6)) } else { 0.0 }, if shot == EARS { -0.5 * night.side } else { 0.12 }),
            small: s.small(),
        }
    }

    fn camera(&self, now: &Now) -> Cam {
        let k = now.k;
        // As the ring gets to us, we go up on it too.
        let near = |from: f32| now.heaved(from).0;
        let side = now.night.side;
        match now.shot {
            FIELD => looks([0.0, 5.0 + 0.12 * near(STAGE - 6.0), lerp(-0.3, 0.5, k)], [0.0, -0.2, 26.0], 50.0),
            PAIRED => {
                let tip = near(STAGE - PAIR[2] - 2.0);
                let y = -now.carried();
                looks([side * lerp(1.05, 0.50, k), 0.34, PAIR[2] + 2.72], [side * 0.08, 1.05 + 0.85 * y + 0.05 * tip, PAIR[2]], 41.0).rolled(0.035 * tip)
            }
            SHOWN => looks([lerp(0.35, -0.35, k), (DECK + 1.75 - now.down).max(1.05), STAGE + 3.7], [lerp(0.10, -0.10, k), (DECK + 1.9 - now.down).max(1.35), 45.0], 56.0),
            OVER => {
                looks([0.0, 27.0, lerp(29.0, 19.0, smooth(k))], [0.0, 0.0, lerp(38.0, 30.0, smooth(k))], 52.0).rolled(lerp(-0.10, 0.10, k))
            }
            CHIN => looks([side * 0.35, 0.66, PAIR[2] + 2.75], [0.0, lerp(0.50, 0.44, smooth(span(k, 0.5, 0.3))), PAIR[2]], 27.5),
            _ => {
                let e = smooth(span(now.into, 0.25, 2.2));
                looks(lerp3([0.0, 5.0, 0.0], [side * 0.25, 1.12, if now.small { 9.3 } else { 7.6 }], e), lerp3([0.0, -0.2, 26.0], [0.0, 0.95, 26.0], e), lerp(50.0, 29.0, e))
            }
        }
    }

    /// How far down what's stuck in the field is.
    fn notched_far(&self, now: &Now) -> f32 {
        1.6 * now.notched(STAGE - 12.0, sunk)
    }

    fn how(&self, r: &Raver, now: &Now) -> How {
        let since = now.since(live::length([r.at[0], 0.0, r.at[2] - STAGE]));
        let (up, drop) = heaved(&since);
        let deep = now.notch(&since, sunk) + 0.05 * (r.die[0] - 0.5);
        // The deeper, the less they can do about it.
        let free = 1.0 - smooth(span(deep, 0.35, 0.50));
        let keeps = now.go.stopped.is_none() && now.go.cue.loud > 0.05;
        // Some have a fist up all the time, and shake it.
        let fist = if r.die[2] > 0.62 && keeps { 0.62 + 0.16 * ((now.b + r.die[3]) * TAU).cos() } else { 0.0 };
        let sway = if keeps { 0.07 * ((now.b * 0.5 + r.die[1] * 0.25) * TAU).sin() } else { 0.02 * (now.t * 0.8 + r.die[1] * 6.0).sin() };
        How { deep, up: (0.07 + 0.20 * free) * up, long: 1.0 + (0.13 * up - 0.10 * drop) * (0.3 + 0.7 * free), arms: (up.max(fist)) * free, lean: sway * (0.3 + 0.7 * free), ring: up }
    }

    /// The signs there are, on their posts.
    fn boards(&self, out: &mut Mesh, now: &Now) {
        if now.shot != FIELD && now.shot != EARS {
            return;
        }
        let half = self.signs.h / 2;
        for (i, (at, wide, tall, lean)) in [([-5.9f32, 0.0, 12.6], 3.5f32, 1.55f32, 0.05f32), ([-2.85, 0.0, 20.0], 1.9, 0.95, -0.09)].into_iter().enumerate() {
            let (at, lean) = ([at[0] * now.night.side, at[1], at[2]], lean * now.night.side);
            let from = STAGE - at[2];
            let deep = now.notched(from, sunk);
            let top = 3.35 - [1.9, 2.15][i] * deep + 0.10 * now.heaved(from).0;
            let p = |x: f32, y: f32| [at[0] + x + lean * y, (top + y + lean * x).max(0.0), at[2]];
            let rect = [0, half * i, self.signs.w, half].map(|v| v as u16);
            // As much of it as is out of the mud: cut there, not squashed.
            let shown = (top / tall).clamp(0.0, 1.0);
            if shown < 0.05 {
                continue;
            }
            let rect = [rect[0], rect[1], rect[2], ((f32::from(rect[3]) * shown) as u16).max(1)];
            let f = quad([p(-wide / 2.0, -tall * shown), p(wide / 2.0, -tall * shown), p(wide / 2.0, 0.0), p(-wide / 2.0, 0.0)], [0.0, 0.0, -1.0], color(WHITE).unlit().shows(1, rect, false));
            out.push(Face { n: [0.0, 0.0, -1.0], ..f });
            for x in [-0.3 * wide, 0.3 * wide] {
                let foot = p(x, -tall);
                out.extend(rod([foot[0], 0.0, at[2] + 0.06], [p(x, 0.0)[0], (top + 0.12).max(0.01), at[2] + 0.06], 0.05, color([64, 42, 36]).unlit()));
            }
        }
    }

    /// The song's name, on a bedsheet between two poles.
    fn banner(&self, out: &mut Mesh, now: &Now) {
        let front = now.shot == SHOWN;
        let side = now.night.side;
        let (at, wide, high) = if front { ([side * 0.85, 0.0, 45.0], 7.7, 2.7) } else { ([side * 5.3, 0.0, 15.0], 7.4, 2.6) };
        let from = STAGE - at[2];
        let up = 0.18 * now.heaved(from).0 - if front { 0.5 } else { 1.05 } * now.notched(from, sunk) * 2.4;
        let foot = if front { 2.95 } else { 2.3 } + up - if now.shot == EARS { 3.1 * smooth(span(now.into, 0.1, 1.9)) } else { 0.0 };
        const N: usize = 14;
        if foot + high < 0.02 {
            return;
        }
        let Some(sheets) = &self.sheets else { return };
        let sheet = &sheets[usize::from(front)];
        let shades = 3;
        let (tw, th) = (sheet.w, sheet.h / shades);
        // It fills, and slackens; and hangs between its corners.
        let put = |i: usize, v: f32| -> V3 {
            let u = i as f32 / N as f32;
            let hung = hop(u);
            let billow = (0.20 * (now.t * 2.1 + u * 7.0).sin() + 0.12 * (now.t * 3.7 - u * 11.0 + v * 2.0).sin()) * (0.35 + 0.65 * hung);
            let x = (u - 0.5) * wide;
            [at[0] + x, foot + v * high - 0.16 * hung * (0.4 + 0.6 * v), at[2] + billow]
        };
        let way = if front { 1.0 } else { -1.0 };
        for i in 0..N {
            let (a, b) = (put(i, 0.5), put(i + 1, 0.5));
            let lean = (b[2] - a[2]) / (b[0] - a[0]);
            let shaded = ((0.5 - lean * 1.6).clamp(0.0, 0.99) * shades as f32) as usize;
            // From behind the stage, its left's on our right.
            let j = if front { N - 1 - i } else { i };
            let (x0, x1) = (tw * j / N, tw * (j + 1) / N);
            // What's in the mud isn't seen: cut there, not squashed.
            let shown = ((a[1] + b[1]) / (2.0 * high) + 0.5).clamp(0.02, 1.0);
            let rect = [x0, th * shaded, x1 - x0, ((th as f32 * shown) as usize).max(1)].map(|v| v as u16);
            let pts = [put(i, 0.0), put(i + 1, 0.0), put(i + 1, 1.0), put(i, 1.0)].map(|p| [p[0], p[1].max(0.0), p[2]]);
            // Its first corner's its picture's left, as we have it.
            let pts = if front { [pts[1], pts[0], pts[3], pts[2]] } else { pts };
            let f = quad(pts, [0.0, 0.0, way], color(CREAM).unlit().shows(0, rect, false));
            out.push(Face { n: [0.0, 0.0, way], ..f });
        }
        for x in [0usize, N] {
            let (a, b) = (put(x, 1.0), put(x, 0.0));
            out.extend(rod([a[0], 0.0, at[2]], [a[0], a[1].max(b[1]) + 0.25, at[2]], 0.045, color([70, 46, 40]).unlit()));
            // Whoever has hold of it: all there is of them in the end's their hand.
            let y = (0.95 - now.notched(from, sunk)).max(0.10);
            out.extend(ball([a[0], y, at[2] - 0.05 * way], 0.10, shade([246, 226, 218], 0.75)));
        }
    }

    /// The sky, and the mud with it thrown back in it; and the light there is down in it.
    fn ground(&mut self, s: &mut Stage, l: &Lens, now: &Now) {
        // It's looked along, mostly, so a point of it's four of the picture's pixels wide and two high.
        let (ex, ey) = if now.small { (1, 1) } else { (4, 2) };
        // A few more than there are, for them to be done four at a time.
        let (w, h) = ((s.w / ex).next_multiple_of(4), s.h / ey);
        let (kx, ky) = (l.k / ex as f32, l.k / ey as f32);
        let (mx, my) = (l.mid.0 / ex as f32, l.mid.1 / ey as f32);
        // What's lit from under is as coarse one way as the other.
        let deep = ex / ey;
        self.lit_under(l, now, (w, h.div_ceil(deep)), ex);
        self.wet.clear();
        self.wet.resize(w * h, [0; 4]);
        let drift = now.t * 1.7;
        let mut lamps = vec![
            Bar::new(-TUBE, ROUND, 0.0, TALL * (0.35 + 0.65 * now.full[0]) - now.down, light(mix(LEFT[0], LEFT[1], 0.30), 2.6)),
            Bar::new(TUBE, ROUND, 0.0, TALL * (0.35 + 0.65 * now.full[1]) - now.down, light(mix(RIGHT[0], RIGHT[1], 0.35), 3.0)),
            Bar::new(0.0, 2.0, PIPE.0 - PIPE.1 - now.down, PIPE.0 + PIPE.1 - now.down, light(ACROSS, 1.5)),
        ];
        if now.night.weather == Weather::Stars {
            // The Moon's in it too: as if it were over the stage, which is as near as makes no difference.
            let [x, y, z] = moon(&now.night).map(|v| v * STAGE / 378.0);
            lamps.push(Bar { x, wide: 1.8 * z / STAGE, low: y - 1.6, high: y + 1.6, c: light([214, 222, 255], 1.8) });
        }
        // How thick the fog is on it: less, looked straight down through.
        let fog = if now.night.weather != Weather::Fog { 0.0 } else if now.shot == OVER { 0.45 } else { 1.0 };
        let foot = light(FOOT, 0.35 + 0.9 * now.kick);
        // Where each ring's got to; one that's gone past us is gone.
        let rings = [now.rings[0], now.rings[1]].map(|(when, much)| { let k = (now.at - when) / now.beat; (now.reach(k), if (0.0..1.7).contains(&k) { much * (1.0 - smooth(span(k, 1.3, 0.4))) } else { 0.0 }) });
        let step = f(1.0 / kx);
        // Rows that are sky from end to end: every other one of them's what's between its neighbors.
        let skyward = |y: usize| ex > 1 && y < h && l.f[1] + l.u[1] * (my - y as f32 - 0.5) / ky - l.r[1].abs() * mx / kx > LEVEL;
        for y in 0..h {
            if y % 2 == 1 && skyward(y + 1) {
                continue;
            }
            let up = (my - y as f32 - 0.5) / ky;
            let base = add(l.f, mul(l.u, up));
            let row = &mut self.wet[y * w..][..w];
            let under = &self.under[(y / deep) * w..][..w];
            for ((x4, out), under) in row.as_chunks_mut::<4>().0.iter_mut().enumerate().zip(under.as_chunks::<4>().0) {
                let side = (Four::from([0.5, 1.5, 2.5, 3.5]) + f((x4 * 4) as f32 - mx)) * step;
                let d = [0, 1, 2].map(|i| f(base[i]) + f(l.r[i]) * side);
                // Which of them look up, and which down: one row's both only if the picture's tipped.
                let (first, last) = (base[1] + l.r[1] * side.first(), base[1] + l.r[1] * side.last());
                let mut c = if first > LEVEL && last > LEVEL {
                    sky(d, drift, &self.mud, now)
                } else {
                    let g = [0, 1, 2].map(|i| Four::from(under.map(|u| u[i])));
                    mire(&self.mud, d, l, &rings, &lamps, foot, g, (fog, drift))
                };
                // Less than a step, so that its steps don't show.
                let odd = if y & 1 == 0 { Four::from([0.1, 0.6, 0.3, 0.85]) } else { Four::from([0.75, 0.25, 0.95, 0.45]) };
                for v in &mut c {
                    *v = (*v / (f(1.0) + *v * f(0.30))).most(f(1.0)).least(f(0.0)) * f(254.0) + odd;
                }
                *out = bytes(c);
            }
        }
        for y in (1..h).step_by(2).filter(|y| skyward(y + 1)) {
            let (over, rest) = self.wet.split_at_mut(y * w);
            let (row, below) = rest.split_at_mut(w);
            for ((to, a), b) in row.as_flattened_mut().iter_mut().zip(over[(y - 1) * w..].as_flattened()).zip(below.as_flattened()) {
                *to = ((u16::from(*a) + u16::from(*b) + 1) >> 1) as u8;
            }
        }
        lay(s, &self.wet, w, h, ex);
    }

    /// What's lit from under the mud, `w` by `h` of it, each `each` pixels across: whoever's down in it has a light on still.
    fn lit_under(&mut self, l: &Lens, now: &Now, (w, h): (usize, usize), each: usize) {
        self.under.clear();
        self.under.resize(w * h, [0.0; 4]);
        for (r, how) in self.crowd.iter().zip(&self.hows).filter(|(r, _)| !r.last || now.shot == EARS) {
            let much = smooth(span(how.deep, 0.20, 0.45)) * (0.60 + 0.9 * how.ring);
            let [x, y, z] = l.at([r.at[0], 0.0, r.at[2]]);
            if z < 0.8 || much < 0.02 {
                continue;
            }
            let m = l.k / z / each as f32;
            let flat = (l.eye[1] / z).clamp(0.10, 1.0);
            splat(&mut self.under, w, h, (x / each as f32, y / each as f32), (1.15 * m).max(0.9), (1.15 * m * flat).max(0.8), light(lit(now.night.dye(r), 0.06), 4.2 * much));
        }
        if now.night.up == Up::Lighter && let Some((at, k)) = held(now) && k > 0.8 {
            let [x, y, z] = l.at([at[0], 0.0, at[2]]);
            if z > 0.8 {
                let m = l.k / z / each as f32;
                splat(&mut self.under, w, h, (x / each as f32, y / each as f32), 1.5 * m, 1.5 * m * (l.eye[1] / z).clamp(0.10, 1.0), light([255, 140, 50], 2.0));
            }
        }
    }
}

/// Four points of mud, that `d` goes to.
#[inline(always)]
#[allow(clippy::too_many_arguments)]
fn mire(mud: &[[i8; 4]], d: [Four; 3], l: &Lens, rings: &[(f32, f32); 2], lamps: &[Bar], foot: V3, under: [Four; 3], (fog, drift): (f32, f32)) -> [Four; 3] {
    let one = f(1.0);
    let far = f(l.eye[1]) / (f(0.0) - d[1]).least(f(0.004));
    let (px, pz) = (f(l.eye[0]) + d[0] * far, f(l.eye[2]) + d[2] * far);
    let (sx, sz) = (px, pz - f(STAGE));
    let from = (sx * sx + sz * sz).root().least(f(0.5));
    let (lx, lz) = (f(0.0) - sx / from, f(0.0) - sz / from);
    // The ring's a wall of mud on its way: how high, and how steep, away from the stage. It's as wide on the picture near to as far off, nearly.
    let wide = one / (f(0.5) + (far * far * f(0.0030)).most(f(3.2)));
    let (mut lip, mut steep) = (f(0.0), f(0.0));
    for (at, much) in rings {
        if *much == 0.0 {
            continue;
        }
        let q = (from - f(*at)) * wide;
        let e = (one - q * q).least(f(0.0));
        lip = lip + e * e * f(*much);
        steep = steep + q * e * f(-1.5 * much);
    }
    // The mud's own shape: big hummocks, and all that's been trodden in it, less the further off it is.
    // On a set, where a pixel's a yard of it, only what's near has any.
    let calm = if l.k < 100.0 { one / (one + far * far * f(0.025)) } else { one };
    let a = looked(mud, px * f(13.0), pz * f(13.0)).map(|v| v * calm);
    let b = looked(mud, px * f(71.0), pz * f(71.0) + f(40.0)).map(|v| v * calm);
    let fine = one / (one + far * far * f(0.006));
    let high = a[2] * f(0.0079) + b[2] * f(0.0026) * fine;
    let pool = ((f(-0.24) - high) * f(5.0)).least(f(0.0)).most(one) * (one - lip).least(f(0.0));
    let rough = (one - pool * f(0.80)) * f(0.0034);
    let nx = (a[0] * f(0.8) + b[0] * f(1.2) * fine) * rough - steep * lx;
    let nz = (a[1] * f(0.8) + b[1] * f(1.2) * fine) * rough - steep * lz;
    let long = one / (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).root();
    let up = one / (one + nx * nx + nz * nz).root();
    let into = (d[0] * nx + d[1] + d[2] * nz) * up * long;
    // Where what it throws back at us comes from.
    let twice = into * up * f(2.0);
    let (rx, ry, rz) = (d[0] * long - twice * nx, d[1] * long - twice, d[2] * long - twice * nz);
    let graze = one + into.most(f(0.0));
    let shine = f(0.12) + f(0.88) * graze * graze * graze;
    let near = one / (one + from * from * f(0.0008));
    let ours = one / (one + far * far * f(0.014));
    // Its own brown: by the stage on the slopes that face it, red from the left and blue from the right, and a little from where we are.
    let facing = ((nx * lx + nz * lz) * up).least(f(0.0));
    let own = (f(0.74) + high * f(0.85)).least(f(0.10)) * (one - pool * f(0.34));
    let (left, right) = ((f(0.0) - nx).least(f(0.0)) * near, nx.least(f(0.0)) * near);
    let warm = near * (facing + f(0.07));
    let shape = f(1.0) - (nx * f(0.9) + nz * f(1.6));
    let dull = (f(0.42) + ours * f(0.95)) * shape.least(f(0.15));
    let mut c = [
        own * f(0.50) * (dull + warm * f(0.7 + 1.5 * foot[0]) + left * f(1.5) + right * f(0.1)),
        own * f(0.29) * (dull * f(0.95) + warm * f(0.6 + 1.4 * foot[1]) + left * f(0.35) + right * f(1.0)),
        own * f(0.17) * (dull * f(1.15) + warm * f(0.6 + 1.2 * foot[2]) + left * f(0.4) + right * f(2.0)),
    ];
    // The sky's in it, where it's wet.
    let e = (ry * f(2.4)).least(f(0.0)).most(one);
    let wet = shine * (f(0.22) + pool * f(0.65)) + pool * f(0.14);
    for (c, (low, high)) in c.iter_mut().zip([(0.27, 0.19), (0.12, 0.11), (0.23, 0.21)]) {
        *c = *c + (f(low) + e * f(high - low)) * wet;
    }
    // And the stage: what goes back past a tube, near enough and low enough, is as bright as the tube.
    let soft = f(0.035) + (one - pool) * f(0.085);
    for bar in lamps {
        let (tx, tz) = (f(bar.x) - px, f(STAGE) - pz);
        let along = (rx * tx + rz * tz).least(f(1e-3));
        let off = (rx * tz - rz * tx) / along;
        let there = tx * tx + tz * tz;
        let dist = there.root();
        let high = ry * there / along;
        let wide = f(bar.wide) / dist;
        let s2 = (wide + soft) * (wide + soft);
        let k = s2 / (s2 + off * off * f(2.5));
        let blur = one / (dist * (soft * f(2.6) + f(0.02)) + f(0.5));
        let within = ((high - f(bar.low)) * blur + f(0.5)).least(f(0.0)).most(one) * ((f(bar.high) - high) * blur + f(0.5)).least(f(0.0)).most(one);
        let k = k * k * within * (f(0.30) + f(0.70) * shine) * wide / (wide + soft * f(0.25));
        (0..3).for_each(|i| c[i] = c[i] + k * f(bar.c[i]));
    }
    // The ring's got the kick's light on it.
    let crest = lip * (f(0.62) + near * f(0.70)) * (f(0.80) + high * f(0.6));
    let to_left = (f(0.5) - sx * f(0.055)).least(f(0.0)).most(one);
    let tint = [f(0.62) + to_left * f(0.55), f(0.78) - to_left * f(0.10), f(1.05) - to_left * f(0.72)];
    let g = f(0.55) + high * f(1.1);
    let air = (one - one / (one + far * f(0.010))) * f(0.5);
    for (i, sky) in [0.20, 0.09, 0.20].into_iter().enumerate() {
        // What's lit from under shows where the mud's thin; and far off, it's all the air's color.
        let v = c[i] + crest * tint[i] + under[i] * g.least(f(0.10));
        c[i] = v + (f(sky) - v) * air;
    }
    if fog > 0.0 {
        // Low on it, in banks that go by; and what's lit from under comes up into it.
        let bank = looked(mud, px * f(5.0) + f(drift * 2.0), pz * f(9.0) + f(drift * 0.7))[3] * f(1.0 / 254.0) + f(0.5);
        let k = (far - f(4.0)).least(f(0.0)) * f(0.10);
        let k = (k / (one + k) * (f(0.55) + bank * f(1.05))).most(f(0.95)) * f(fog);
        let of = fogged(near, to_left, foot[0]);
        for i in 0..3 {
            c[i] = c[i] + (of[i] * (f(0.80) + bank * f(0.45)) + under[i] * f(0.30) - c[i]) * k;
        }
    }
    c
}

/// What color fog is, by how `near` the stage it is and how much to the left of it, with as much of a kick's light as there is.
#[inline(always)]
fn fogged(near: Four, to_left: Four, kick: f32) -> [Four; 3] {
    let much = near * f(0.55 + 0.35 * kick);
    [f(0.22) + much * (f(0.22) + to_left * f(0.62)), f(0.15) + much * (f(0.34) - to_left * f(0.10)), f(0.28) + much * (f(0.62) - to_left * f(0.42))]
}

/// The same for what's built, `c` at `at`, seen from `eye`: the higher, the less.
fn in_fog(c: Rgb, at: V3, eye: V3, kick: f32) -> Rgb {
    let far = (live::length(sub(at, eye)) - 4.0).max(0.0) * 0.10;
    let k = (far / (1.0 + far) * 1.02 / (1.0 + 0.16 * at[1] * at[1])).min(0.93);
    let from = at[0] * at[0] + (at[2] - STAGE) * (at[2] - STAGE);
    let of = fogged(f(1.0 / (1.0 + from * 0.0008)), f((0.5 - at[0] * 0.055).clamp(0.0, 1.0)), kick).map(|v| (v.first() / (1.0 + 0.3 * v.first()) * 255.0).min(255.0) as u8);
    mix(c, of, k)
}

/// Higher than this, it's the sky.
const LEVEL: f32 = -0.004;

/// An upright bar of light at the stage, as the mud has it: how far to the side, half as wide as it is, from how high to how high, and its light.
struct Bar {
    x: f32,
    wide: f32,
    low: f32,
    high: f32,
    c: [f32; 3],
}

impl Bar {
    fn new(x: f32, wide: f32, low: f32, high: f32, c: [f32; 3]) -> Bar {
        Bar { x, wide, low, high, c }
    }
}

/// What's over us the way `d` goes: cloud, low, and lit from under by the stage.
#[inline(always)]
fn sky(d: [Four; 3], drift: f32, tile: &[[i8; 4]], now: &Now) -> [Four; 3] {
    let one = f(1.0);
    let flat = (d[0] * d[0] + d[2] * d[2]).root();
    let e = d[1] / flat;
    let over = one / (e + f(0.10));
    let (u, v) = (d[0] / flat * over, d[2] / flat * over);
    let n = looked(tile, u * f(15.0) + f(drift), v * f(15.0))[3] * f(0.65) + looked(tile, u * f(41.0) + f(drift * 1.6 + 80.0), v * f(41.0))[3] * f(0.35);
    let n = n * f(1.0 / 254.0) + f(0.5);
    let low = one / (one + e * f(5.0));
    let lump = ((n - f(0.30)) * f(2.0)).least(f(0.0)).most(one);
    let lump = lump * lump * (f(3.0) - lump * f(2.0));
    // On a clear night, there's next to none of it.
    let clear = now.night.weather == Weather::Stars;
    let lump = if clear { lump * f(0.16) } else { lump };
    // How near the stage it is.
    let side = d[0] / d[2].least(f(0.05));
    let ahead = (d[2] * f(8.0)).least(f(0.0)).most(one);
    let toward = ahead / (one + (side * side + e * e * f(1.6)) * f(9.0));
    let red = (f(0.5) - side * f(1.8)).least(f(0.0)).most(one);
    let lit = toward * f(0.35 + 0.35 * now.kick + 0.3 * now.full[2]) * (f(0.12) + lump * f(1.1));
    let body = low * low * (f(0.35) + lump * f(0.75)) + lump * f(0.30);
    // Lightning, in the cloud and not out of it.
    let (struck, way) = now.flash;
    let off = d[0] / flat - f(way);
    let blue = if clear { one / (one + e * f(3.0)) } else { f(0.0) };
    let bolt = f(struck * 0.9) * (lump * lump + f(0.10)) / (one + off * off * f(10.0) + (e - f(0.30)) * (e - f(0.30)) * f(6.0));
    let mut c = [
        f(0.022) + blue * f(0.012) + body * f(0.27) + bolt * f(0.80) + lit * (f(0.32) + red * f(0.55)),
        f(0.020) + blue * f(0.035) + body * f(0.095) + bolt * f(0.74) + lit * (f(0.23) - red * f(0.02)),
        f(0.050) + blue * f(0.105) + body * f(0.33) + bolt * f(1.05) + lit * (f(0.46) - red * f(0.20)),
    ];
    if now.night.weather == Weather::Fog {
        let k = one / (one + e * e * f(38.0)) * f(0.88);
        let near = toward * f(0.55);
        let of = fogged(near, red, 0.35 + 0.9 * now.kick);
        (0..3).for_each(|i| c[i] = c[i] + (of[i] - c[i]) * k);
    }
    c
}

/// A soft round light on something flat, into `to`, `w` by `h`.
fn splat(to: &mut [[f32; 4]], w: usize, h: usize, (cx, cy): (f32, f32), rx: f32, ry: f32, c: [f32; 3]) {
    if !(cx + cy).is_finite() || cx + rx < 0.0 || cy + ry < 0.0 {
        return;
    }
    let (x0, x1) = ((cx - rx).max(0.0) as usize, ((cx + rx).ceil().max(0.0) as usize).min(w));
    let (y0, y1) = ((cy - ry).max(0.0) as usize, ((cy + ry).ceil().max(0.0) as usize).min(h));
    for y in y0..y1 {
        let dy = (y as f32 + 0.5 - cy) / ry;
        for x in x0..x1 {
            let dx = (x as f32 + 0.5 - cx) / rx;
            let k = (1.0 - dx * dx - dy * dy).max(0.0);
            let k = k * k;
            let p = &mut to[y * w + x];
            (0..3).for_each(|i| p[i] += c[i] * k);
        }
    }
}

/// `from`, `w` by `h`, onto the picture: each of its points `wide` pixels wide, one or four, and one high or two.
fn lay(s: &mut Stage, from: &[[u8; 4]], w: usize, h: usize, wide: usize) {
    let (sw, px) = (s.w, s.pixels_mut().as_chunks_mut::<4>().0);
    if wide == 1 {
        for (to, from) in px.chunks_exact_mut(sw).zip(from.chunks_exact(w)) {
            to.copy_from_slice(&from[..sw]);
        }
        return;
    }
    // Between two rows, in quarters, and then along them, in eighths.
    let mut line = vec![[0u16; 4]; w + 2];
    for (y, row) in px.chunks_exact_mut(sw).enumerate() {
        let near = (y / 2).min(h - 1);
        let next = if y % 2 == 0 { near.saturating_sub(1) } else { (near + 1).min(h - 1) };
        for ((l, a), b) in line[1..].iter_mut().zip(&from[near * w..][..w]).zip(&from[next * w..][..w]) {
            *l = std::array::from_fn(|c| u16::from(a[c]) * 3 + u16::from(b[c]));
        }
        (line[0], line[w + 1]) = (line[1], line[w]);
        let (fours, rest) = row.as_chunks_mut::<4>();
        for (four, three) in fours.iter_mut().zip(line.windows(3)) {
            let of = |a: usize, ka: u16, b: usize, kb: u16| -> [u8; 4] { std::array::from_fn(|c| ((three[a][c] * ka + three[b][c] * kb + 16) >> 5) as u8) };
            *four = [of(0, 3, 1, 5), of(0, 1, 1, 7), of(1, 7, 2, 1), of(1, 5, 2, 3)];
        }
        rest.fill(line[w].map(|v| (v >> 2) as u8));
        row.iter_mut().for_each(|p| p[3] = 255);
    }
}

// --- Four at a time ----------------------------------------------------------------------------------------------------------------------

/// Four numbers that the same's done to.
#[derive(Clone, Copy)]
struct Four(__m128);

/// The same number four times.
#[inline(always)]
fn f(v: f32) -> Four {
    Four::from([v; 4])
}

// SAFETY, of all of these: SSE2 is every 64-bit PC's, and what's loaded or stored is four numbers of our own.
impl From<[f32; 4]> for Four {
    #[inline(always)]
    fn from(v: [f32; 4]) -> Four {
        unsafe { Four(_mm_loadu_ps(v.as_ptr())) }
    }
}

impl Four {
    #[inline(always)]
    fn array(self) -> [f32; 4] {
        let mut out = [0.0; 4];
        unsafe { _mm_storeu_ps(out.as_mut_ptr(), self.0) };
        out
    }

    #[inline(always)]
    fn first(self) -> f32 {
        self.array()[0]
    }

    #[inline(always)]
    fn last(self) -> f32 {
        self.array()[3]
    }

    #[inline(always)]
    fn root(self) -> Four {
        unsafe { Four(_mm_sqrt_ps(self.0)) }
    }

    /// No less than `v`, and no more.
    #[inline(always)]
    fn least(self, v: Four) -> Four {
        unsafe { Four(_mm_max_ps(self.0, v.0)) }
    }

    #[inline(always)]
    fn most(self, v: Four) -> Four {
        unsafe { Four(_mm_min_ps(self.0, v.0)) }
    }
}

impl Add for Four {
    type Output = Four;
    #[inline(always)]
    fn add(self, o: Four) -> Four {
        unsafe { Four(_mm_add_ps(self.0, o.0)) }
    }
}

impl Sub for Four {
    type Output = Four;
    #[inline(always)]
    fn sub(self, o: Four) -> Four {
        unsafe { Four(_mm_sub_ps(self.0, o.0)) }
    }
}

impl Mul for Four {
    type Output = Four;
    #[inline(always)]
    fn mul(self, o: Four) -> Four {
        unsafe { Four(_mm_mul_ps(self.0, o.0)) }
    }
}

impl Div for Four {
    type Output = Four;
    #[inline(always)]
    fn div(self, o: Four) -> Four {
        unsafe { Four(_mm_div_ps(self.0, o.0)) }
    }
}

/// What a tile, 256 by 256, has at four places: each of its four numbers there.
#[inline(always)]
fn looked(tile: &[[i8; 4]], u: Four, v: Four) -> [Four; 4] {
    unsafe {
        // Rounded down, whichever side of nothing they are, but for a hair.
        let (u, v) = (_mm_cvtps_epi32(u.0), _mm_cvtps_epi32(v.0));
        let at = _mm_or_si128(_mm_slli_epi32::<8>(_mm_and_si128(v, _mm_set1_epi32(255))), _mm_and_si128(u, _mm_set1_epi32(255)));
        let mut i = [0i32; 4];
        _mm_storeu_si128(i.as_mut_ptr().cast(), at);
        let four = i.map(|i| tile.get(i as usize & 0xffff).map_or(0, |b| i32::from_le_bytes(b.map(|v| v as u8))));
        let all = _mm_loadu_si128(four.as_ptr().cast());
        [
            Four(_mm_cvtepi32_ps(_mm_srai_epi32::<24>(_mm_slli_epi32::<24>(all)))),
            Four(_mm_cvtepi32_ps(_mm_srai_epi32::<24>(_mm_slli_epi32::<16>(all)))),
            Four(_mm_cvtepi32_ps(_mm_srai_epi32::<24>(_mm_slli_epi32::<8>(all)))),
            Four(_mm_cvtepi32_ps(_mm_srai_epi32::<24>(all))),
        ]
    }
}

/// Four colors, 0 to 255 in red, green and blue, as a picture has them.
#[inline(always)]
fn bytes(c: [Four; 3]) -> [[u8; 4]; 4] {
    unsafe {
        let [r, g, b] = c.map(|v| _mm_cvttps_epi32(v.0));
        let all = _mm_or_si128(_mm_or_si128(b, _mm_slli_epi32::<8>(g)), _mm_or_si128(_mm_slli_epi32::<16>(r), _mm_set1_epi32(0xff00_0000u32 as i32)));
        let mut out = [[0u8; 4]; 4];
        _mm_storeu_si128(out.as_mut_ptr().cast(), all);
        out
    }
}

/// Dennis, and who's under him; or who's on Dennis.
fn pair(cast: &mut Cast, out: &mut Mesh, now: &Now) {
    let from = STAGE - PAIR[2];
    let (up, drop) = now.heaved(from);
    let deep = now.carried();
    let alone = deep > 1.25;
    let level = match now.shot {
        _ if now.small => Level::Low,
        FIELD | SHOWN | OVER => Level::Low,
        _ => Level::Face,
    };
    let y = 0.16 * up * if alone { 0.35 } else { 1.0 } - deep;
    // The one underneath: he looks where he's going, which is down.
    if !alone && now.shot != EARS {
        let mut q = rest([PAIR[0], y, PAIR[2]], PI);
        q.scale = CARRIES;
        q.squash = 1.0 + 0.05 * up - 0.07 * drop;
        q.ears = -0.2 - 0.6 * drop;
        // He has him by the ankles.
        paws::arms_of(&mut q, both(paw([0.20, 0.56, -0.24], [1.0, -0.6, 0.0], FIST)));
        let mut lids = 28;
        if now.shot == CHIN {
            let gone = span(deep, 0.78, 0.30);
            (q.nod, q.jaw) = (-0.12 * gone, 0.0);
            q.yaw = 0.10 * (now.t * 0.7).sin();
            lids = lerp(20.0, 34.0, gone) as u8;
            q.blink = smooth(span(deep, 0.98, 0.08));
        }
        q.blink = q.blink.max(if (now.t * 0.31).fract() < 0.03 { 1.0 } else { 0.0 });
        let mut props = vec![Prop::Lids(lids)];
        let fur = if now.night.carries { FUR } else { BROWN };
        if now.go.over && now.shot == CHIN {
            let much = smooth(span(now.into, 0.3, 0.5));
            props = vec![Prop::Smile, Prop::Lids(35), Prop::Cheeks((90.0 * much) as u8)];
            (q.tilt, q.nod) = (0.08, -0.04);
        }
        if now.night.carries {
            props.push(Prop::Sweatband(BAND));
        }
        bank(out, PAIR, CARRIES * if deep > 0.62 { 0.27 } else { 0.31 }, now);
        cast.whole(out, UNDER, &Mouse { pose: q, fur, detail: Detail::Face, props }, level, now);
    }
    // And him. He's a beat out.
    let mut d = dennis([PAIR[0], (y + PERCH).max(0.0) + if alone { 0.10 * now.heaved(from + 6.0).0 } else { 0.0 }, PAIR[2] - 0.05], PI);
    if now.night.carries {
        // Somebody who came in a top hat, and has kept it dry.
        (d.fur, d.props) = ([206, 196, 184], vec![Prop::TopHat(0), Prop::BowTie]);
    }
    d.props.push(Prop::Boots);
    let his = now.b - 0.55;
    let mut m = d.moved(Move::Stand, his, now.t, Detail::Face);
    let q = &mut m.pose;
    let sat = span(deep, 1.0, 0.25);
    q.legs = [Leg { swing: lerp(1.15, 1.56, sat), splay: lerp(0.62, 0.40, sat), knee: lerp(0.9, 0.1, sat), tap: 0.0 }; 2];
    let f = his.rem_euclid(1.0);
    let pump = if now.go.stopped.is_some() || now.go.cue.loud < 0.05 { 0.3 } else { (-f * 4.0).exp().max(smooth(span(f, 0.75, 0.25))) };
    let high = UP.up([0.04 + 0.03 * pump, lerp(-0.10, 0.06, pump), 0.0]);
    paws::arms_of(q, both(high));
    (q.bend, q.nod, q.jaw) = (0.02 - 0.06 * pump, -0.10 * pump, 0.35 + 0.4 * pump);
    (q.squash, q.ears) = (1.0 + 0.04 * pump, 0.2 + 0.7 * pump);
    q.sway = 0.05 * (his * PI).sin();
    if now.shot == EARS {
        // He looks one way, and the other; and it can't be helped.
        let i = now.into;
        let look = |from: f32, to: f32| smooth(span(i, from, 0.2)) * (1.0 - smooth(span(i, to, 0.2)));
        let puzzled = look(1.7, 3.1);
        q.yaw = 0.85 * look(1.8, 2.3) - 0.85 * look(2.45, 3.0);
        let low = paw([0.36, 0.60, -0.16], [0.8, -1.0, 0.2], FIST);
        paws::arms_of(q, both(high.toward(low, puzzled)));
        q.ears = lerp(q.ears, 1.0, puzzled);
        q.jaw *= 1.0 - puzzled;
    }
    if alone {
        bank(out, PAIR, 0.27, now);
    }
    let from = out.len();
    cast.whole(out, ON_TOP, &m, level, now);
    if now.small && now.shot == EARS {
        // On a set he's what's dark against all that; but for what's round his head.
        out[from..].iter_mut().for_each(|f| f.mat = if f.mat.color == BAND { color(BAND) } else { color([20, 10, 16]) }.unlit());
    }
    if let Some((at, k)) = held(now) {
        comes_up(out, at, k, now);
    }
}

/// Where the hand is that comes up beside whoever's left, and how far up it is, once it's to.
fn held(now: &Now) -> Option<(V3, f32)> {
    let up = 0.02 + 0.05 * now.heaved(STAGE - PAIR[2]).0;
    let deep = now.carried();
    match now.shot {
        EARS => Some(([PAIR[0] + 0.86 * now.night.side, up, PAIR[2] - 0.55], 1.0)),
        CHIN if deep > 1.25 => Some(([PAIR[0] + 0.60 * now.night.side, up, PAIR[2] + 0.10], out_of(span(deep, 1.42, 0.18)))),
        _ => None,
    }
}

/// A little past it, and back.
fn out_of(k: f32) -> f32 {
    crate::feed::motion::ease::past(k, 1.7)
}

/// A ball, a few faces of it, that shines by itself.
fn ball(at: V3, r: f32, c: Rgb) -> Mesh {
    blob(at, [r; 3], 6, c).into_iter().map(|f| Face { mat: color(shade(c, 0.70 + 0.30 * f.n[1])).unlit(), ..f }).collect()
}

/// Whoever went under's hand, up out of the mud as far as `k`: its thumb up, or with a light in it, or the boot he's found.
fn comes_up(out: &mut Mesh, at: V3, k: f32, now: &Now) {
    let y = at[1] + 0.40 * (k - 1.0);
    let paw = [246, 226, 218];
    let side = now.night.side;
    let fur = if now.night.carries { FUR } else { BROWN };
    let put = |x: f32, up: f32, z: f32| [at[0] + x * side, y + up, at[2] + z];
    let mut all = blob(put(0.0, 0.10, 0.0), [0.066, 0.26, 0.066], 10, fur);
    let fingers = |all: &mut Mesh| for i in 0..3 {
        all.extend(blob(put(0.03, 0.335 + 0.040 * i as f32, -0.075), [0.065, 0.024, 0.035], 8, shade(paw, 0.92)));
    };
    match now.night.up {
        Up::Thumb => {
            all.extend(blob(put(0.0, 0.37, 0.0), [0.095, 0.085, 0.095], 12, paw));
            all.extend(blob(put(-0.035, 0.50, 0.0), [0.036, 0.10, 0.040], 10, paw));
            fingers(&mut all);
        }
        Up::Lighter => {
            all.extend(blob(put(0.0, 0.37, 0.0), [0.095, 0.085, 0.095], 12, paw));
            fingers(&mut all);
            // His thumb's still on the wheel.
            all.extend(blob(put(-0.070, 0.455, -0.01), [0.030, 0.072, 0.034], 10, paw));
            let [x, y, z] = put(0.0, 0.43, 0.0);
            let steel = [112, 116, 140];
            all.extend(slab([x - 0.058, y - 0.02, z - 0.030], [x + 0.058, y + 0.075, z + 0.030], color(steel)));
            all.extend(slab([x - 0.030, y + 0.075, z - 0.018], [x + 0.030, y + 0.110, z + 0.018], color(shade(steel, 0.55))));
            // Its lid, open.
            let hinge = x + 0.058 * side;
            all.extend(slab([hinge.min(hinge + 0.075 * side), y + 0.062, z - 0.030], [hinge.max(hinge + 0.075 * side), y + 0.118, z + 0.030], color(shade(steel, 0.85))));
        }
        Up::Boot => {
            // Flat, and the boot stood on it.
            all.extend(blob(put(0.0, 0.36, 0.0), [0.115, 0.045, 0.095], 12, paw));
            all.extend(blob(put(-0.075, 0.395, 0.0), [0.085, 0.022, 0.082], 12, shade(WELLIES, 0.35)));
            all.extend(blob(put(-0.080, 0.440, 0.0), [0.135, 0.062, 0.072], 12, WELLIES));
            let (foot, top) = (put(0.0, 0.42, 0.0), put(0.0, 0.70, 0.0));
            all.extend(leg(foot, top, 0.068, WELLIES));
            all.extend(leg(sub(top, [0.0, 0.035, 0.0]), add(top, [0.0, 0.006, 0.0]), 0.077, shade(WELLIES, 0.6)));
        }
    }
    out.extend(all.into_iter().filter(|f| f.pts.iter().any(|p| p[1] > 0.0)).map(|mut f| {
        f.pts.iter_mut().for_each(|p| p[1] = p[1].max(0.0));
        muddy(&mut f, 0.0);
        Face { obj: f.pts, id: 910, ..f }
    }));
    if now.night.up == Up::Lighter && k > 0.8 {
        // It leans as the wind has it, and doesn't go out.
        let tall = 0.060 + 0.009 * (now.t * 17.0).sin() + 0.006 * (now.t * 29.0).sin();
        let [x, y, z] = flame(at, now);
        for (r, c, k) in [(0.027, [255, 150, 44], 1.0), (0.015, [255, 240, 190], 0.62)] {
            out.extend(blob([x, y + tall * k * 0.8, z - 0.012 * (1.0 - k)], [r, tall * k, r], 8, c).into_iter().map(|f| Face { mat: color(c).unlit(), ..f }));
        }
    }
}

/// A boot's leg, upright, `r` round.
fn leg(foot: V3, top: V3, r: f32, c: Rgb) -> Mesh {
    let [at, between] = circle(14);
    let p = |i: usize, o: V3| [o[0] + r * at[i].0, o[1], o[2] + r * at[i].1];
    (0..14).map(|i| quad([p(i, foot), p(i + 1, foot), p(i + 1, top), p(i, top)], [between[i].0, 0.0, between[i].1], color(c))).collect()
}

/// Where the lighter's flame is, for the hand that's at `at`.
fn flame(at: V3, now: &Now) -> V3 {
    [at[0] + 0.012 * (now.t * 5.3).sin(), at[1] + 0.535, at[2]]
}

/// What's pushed up round somebody who's going in, or sitting on it: a low bank of it, wet, `r` out from `at`.
fn bank(out: &mut Mesh, at: V3, r: f32, now: &Now) {
    const N: usize = 18;
    let p = |i: usize, k: f32, y: f32| { let i = i % N; let (s, c) = (i as f32 / N as f32 * TAU).sin_cos(); let r = r * k * (1.0 + 0.10 * chance(i as u32, 71)); [at[0] + r * s, y * (0.7 + 0.6 * chance(i as u32, 72)), at[2] + r * c] };
    for i in 0..N {
        let (s, c) = ((i as f32 + 0.5) / N as f32 * TAU).sin_cos();
        let to = (STAGE - at[2]).signum() * c;
        let lit = 0.62 + 0.45 * to + 0.25 * now.kick;
        let tint = mix(MUD, if s < 0.0 { LEFT[1] } else { [96, 52, 88] }, if s < 0.0 { 0.16 } else { 0.55 } * s.abs());
        for (a, b, k) in [((1.34, 0.0), (1.10, 0.036), 0.62), ((1.10, 0.036), (0.86, 0.018), 0.90)] {
            let way = [s, 0.8, c];
            out.push(quad([p(i, a.0, a.1), p(i + 1, a.0, a.1), p(i + 1, b.0, b.1), p(i, b.0, b.1)], way, color(shade(tint, (lit * k).max(0.25))).unlit()));
        }
    }
}

/// Where it goes in, it's got mud on it.
fn muddy(f: &mut Face, mud: f32) {
    let low = f.pts.iter().map(|p| p[1]).fold(f32::MAX, f32::min) - mud;
    f.mat.color = mix(f.mat.color, MUD, 0.85 * (1.0 - smooth(span(low, 0.015, 0.09))));
}

/// The hills behind, and everybody's tents, with a light on in some of them.
fn hills(small: bool, fog: bool) -> Mesh {
    let mut out = Mesh::new();
    let seen = |c: Rgb| color(if fog { mix(c, [92, 66, 112], 0.68) } else { c }).unlit();
    let high = |a: f32, row: f32| 3.0 + row * 2.6 + 2.2 * (a * 3.1 + row * 2.0).sin() + 1.1 * (a * 7.3 + row).sin();
    const N: usize = 90;
    for row in [1.0f32, 0.0] {
        let far = 120.0 + 24.0 * row;
        let c = if row > 0.5 { [38, 18, 48] } else { [21, 12, 28] };
        let at = |i: usize, y: f32| { let a = i as f32 / N as f32 * TAU; [far * a.sin(), y, 26.0 + far * a.cos()] };
        for i in 0..N {
            let of = |i: usize| high((i % N) as f32 / N as f32 * TAU, row).max(0.6);
            let pts = [at(i, -2.0), at(i + 1, -2.0), at(i + 1, of(i + 1)), at(i, of(i))];
            out.push(quad(pts, sub([0.0, 0.0, 26.0], pts[0]), seen(c)));
        }
    }
    for i in 0..if small { 40 } else { 230u32 } {
        let a = TAU * chance(i, 301);
        let far = 86.0 + 30.0 * chance(i, 302);
        let at = [far * a.sin(), 0.10 + (far - 86.0) * 0.07, 26.0 + far * a.cos()];
        let big = 1.1 + 0.7 * chance(i, 303);
        let on = chance(i, 304);
        let c = DYES[(chance(i, 305) * 6.99) as usize % 7];
        let c = if on > 0.45 { mix(lit(c, 0.10), [255, 214, 130], 0.35) } else { mix(shade(c, 0.22), [24, 14, 34], 0.5) };
        let side = [big * a.cos(), 0.0, -big * a.sin()];
        let top = add(at, [0.0, big * 1.25, 0.0]);
        let to = sub([0.0, 1.0, 26.0], at);
        out.push(quad([sub(at, side), at, top, top], to, seen(shade(c, 0.72))));
        out.push(quad([at, add(at, side), top, top], to, seen(c)));
    }
    out
}

/// What's round the tubes: what the band stand on, with its lamps along it; a mast each side, and the band.
fn rigging(cast: &mut Cast, out: &mut Mesh, dots: &mut Vec<Dot>, l: &Lens, now: &Now) {
    if now.shot == OVER || l.at([0.0, 3.0, STAGE])[2] < 1.0 {
        return;
    }
    let low = -now.down;
    let from = out.len();
    let deck = DECK + low;
    let dark = [16, 11, 22];
    if deck > 0.0 {
        out.extend(slab([-10.5, deck - DECK, STAGE - 4.6], [10.5, deck, STAGE + 1.4], color(dark).unlit()));
        out.push(quad([[-10.5, deck - 0.14, STAGE - 4.62], [10.5, deck - 0.14, STAGE - 4.62], [10.5, deck, STAGE - 4.62], [-10.5, deck, STAGE - 4.62]], [0.0, 0.0, -1.0], color(mix([70, 44, 40], FOOT, 0.10 + 0.9 * now.kick)).unlit()));
        for i in 0..14 {
            let x = (i as f32 - 6.5) * 1.5;
            dots.push(Dot { at: [x, deck - 0.30, STAGE - 4.75], r: 0.10 + 0.13 * now.kick, c: mix([150, 92, 60], FOOT, now.kick) });
        }
    }
    for side in [-1.0f32, 1.0] {
        let (x, z) = (side * 9.4, STAGE - 0.5);
        let c = color([30, 20, 38]).unlit();
        for (dx, dz) in [(-0.55, 0.0), (0.55, 0.0)] {
            out.extend(rod([x + dx, 0.0, z + dz], [x + dx, 10.4 + low, z + dz], 0.09, c));
        }
        for j in 0..7 {
            let (y0, y1) = (j as f32 * 1.48 + low, (j + 1) as f32 * 1.48 + low);
            if y0 > 0.0 {
                let s = if j % 2 == 0 { 0.55 } else { -0.55 };
                out.extend(rod([x - s, y0, z], [x + s, y1, z], 0.06, c));
            }
        }
        // What it holds up's most of what's heard.
        out.extend(slab([x - 1.0, 5.2 + low, z - 0.7], [x + 1.0, 9.8 + low, z - 0.2], color([24, 16, 30]).unlit()));
        for j in 0..4 {
            let y = 5.8 + j as f32 * 1.13 + low;
            out.push(quad([[x - 0.86, y - 0.45, z - 0.72], [x + 0.86, y - 0.45, z - 0.72], [x + 0.86, y + 0.45, z - 0.72], [x - 0.86, y + 0.45, z - 0.72]], [0.0, 0.0, -1.0], color(mix([46, 32, 54], if side < 0.0 { LEFT[1] } else { RIGHT[1] }, 0.12 + 0.30 * now.kick)).unlit()));
        }
        dots.push(Dot { at: [x, 10.7 + low, z], r: 0.16, c: if (now.t * 0.8).fract() < 0.5 { [255, 60, 50] } else { [90, 20, 30] } });
    }
    band(cast, out, l, now, deck);
    out[from..].iter_mut().for_each(|f| {
        f.pts.iter_mut().for_each(|p| p[1] = p[1].max(0.0));
        f.obj = f.pts;
    });
}

/// The band: bigger than they'd be, to be seen from here. They play on, whatever's round their feet.
fn band(cast: &mut Cast, out: &mut Mesh, l: &Lens, now: &Now, deck: f32) {
    const BIG: f32 = 1.55;
    let plays = now.go.stopped.is_none() && now.go.cue.loud > 0.02;
    let (b, z) = (now.b, STAGE - 2.6);
    let near = l.at([0.0, 1.0, z])[2] < 14.0;
    let level = if now.small { Level::Speck } else if near { Level::Face } else { Level::Low };
    let fine = if near { Detail::Face } else { Detail::Hero };
    let mut all: Vec<Mouse> = Vec::new();
    // Walt: only his hands move. His bass is on his left, so it's further in that he stands on that side.
    let side = now.night.side;
    let mut w = walt([if side > 0.0 { -3.35 } else { 2.15 }, deck, z - 1.0], 0.10 * side).moved(Move::Stand, b, now.t, Detail::Hero);
    let half = b.rem_euclid(1.0) < 0.5;
    paws::arms_of(&mut w.pose, [paws::NECK, if half && plays { paws::PLUCK_A } else { paws::PLUCK_B }]);
    w.props.push(Prop::Bass);
    all.push(w);
    // Whoever's singing.
    let mut q = rest([2.9 * side, deck, z - 1.0], -0.05 * side);
    super::moves::dance(&mut q, Move::Bob, b, 1.0);
    let point = 0.5 + 0.5 * (b * PI / 4.0).sin();
    paws::arms_of(&mut q, [paws::REST.toward(paw([0.46, 0.92, -0.10], [1.0, -0.2, 0.0], OPEN), smooth(point)), paws::MIC]);
    q.jaw = if plays { (0.5 + 0.5 * (now.t * 8.0).sin()) * 0.9 } else { 0.0 };
    all.push(Mouse { pose: q, fur: [236, 232, 228], detail: Detail::Hero, props: vec![Prop::Mic, Prop::Glasses, Prop::Cap] });
    // And Dot, on her crate.
    let mut d = drummer([0.0, deck + 1.0, z + 1.5], 0.0).moved(Move::Stand, b, now.t, fine);
    let hit = |far: f32| { let k = far.rem_euclid(1.0); if k < 0.5 { smooth(k * 2.0) } else { 1.0 - ((k - 0.5) * 2.0).powi(3) } };
    let arm = |k: f32| paw([0.22, lerp(0.44, 0.90, k), -0.24], DOWNISH, FIST);
    let arms = match now.go.stopped {
        Some(s) => both(paw([0.30, 0.98 + if s > now.beat * 4.0 { 0.02 * (now.t * 46.0).sin() } else { 0.0 }, -0.08], [1.0, 0.0, 0.0], FIST)),
        None if plays => [arm(hit(b)), arm(hit(b + 0.5))],
        None => both(arm(0.0)),
    };
    paws::arms_of(&mut d.pose, arms);
    let q = d.pose;
    all.push(d);
    for (i, m) in all.iter_mut().enumerate() {
        m.pose.scale *= BIG;
        let before = out.len();
        cast.whole(out, BAND_OF + i, m, level, now);
        // Against all that light, what they are's their outline.
        out[before..].iter_mut().for_each(|f| f.mat.color = shade(f.mat.color, 0.55));
    }
    // Her drums, and her sticks.
    let dark = color([40, 24, 44]);
    out.extend(slab([-0.55, deck, z + 1.0], [0.55, deck + 1.0, z + 2.0], dark));
    for (x, y, dz, r, h) in [(-1.15f32, 0.62f32, 0.1f32, 0.42f32, 0.5f32), (0.0, 0.95, -0.1, 0.34, 0.34), (1.15, 0.62, 0.1, 0.42, 0.5), (-0.62, 0.95, 0.0, 0.32, 0.34)] {
        out.extend(live::drum([x, deck + y, z + dz], r, h, 8, color([150, 24, 40]), color([220, 210, 220])));
    }
    for side in 0..2 {
        let at = hand(&q, side, BIG);
        let to = add(at, [if side == 0 { -0.18 } else { 0.18 }, if now.go.stopped.is_some() { 0.62 } else { 0.10 }, -0.55]);
        out.extend(rod(at, to, 0.022, color([236, 210, 160]).unlit()));
    }
}

/// Where a hand is of somebody who stands straight up and is `big` times as big: 0 the left, 1 the right.
fn hand(q: &Squeak, side: usize, big: f32) -> V3 {
    let to = q.arms[side].0;
    let far = live::length(to);
    let to = if far > 0.385 { mul(to, 0.385 / far) } else { to };
    let p = mul(add([if side == 0 { 0.22 } else { -0.22 }, 0.60, 0.0], mul(to, 1.10)), q.scale * big);
    let (s, c) = q.facing.sin_cos();
    [q.at[0] + p[0] * c + p[2] * s, q.at[1] + p[1], q.at[2] - p[0] * s + p[2] * c]
}

/// Bulbs, on wires from pole to pole and up to the stage: some of them have gone, and the wet's got into the rest.
fn bulbs(out: &mut Mesh, dots: &mut Vec<Dot>, now: &Now, deep: f32) {
    if now.shot == OVER {
        return;
    }
    let wires: [[V3; 2]; 6] = [[[-9.4, 9.6, 51.0], [-11.0, 6.0, 31.0]], [[-11.0, 6.0, 31.0], [-9.5, 6.0, 7.0]], [[9.4, 9.6, 51.0], [12.0, 6.0, 31.0]], [[12.0, 6.0, 31.0], [9.5, 6.0, 7.0]], [[-9.5, 6.0, 7.0], [0.0, 7.0, 6.0]], [[0.0, 7.0, 6.0], [9.5, 6.0, 7.0]]];
    for (n, [a, b]) in wires.into_iter().enumerate() {
        for i in 0..14u32 {
            let who = n as u32 * 14 + i;
            if chance(who, 801) < 0.14 {
                continue;
            }
            let u = (i as f32 + 0.5) / 14.0;
            let mut at = lerp3(a, b, u);
            at[1] -= 1.3 * hop(u) + deep + 0.08 * (now.t * 2.0 + u * 5.0).sin();
            at[0] += 0.10 * (now.t * 1.7 + u * 4.0).sin();
            let c = [[255, 196, 90], [255, 92, 70], [110, 220, 130], [110, 170, 255], [255, 130, 190]][who as usize % 5];
            let on = if chance(who, 802) < 0.10 { 0.35 + 0.65 * ((now.t * 11.0 + who as f32).sin() * 0.5 + 0.5) } else { 0.85 };
            dots.push(Dot { at, r: if a[2] < 8.0 && now.shot != PAIRED { 0.050 } else { 0.080 }, c: shade(mix(c, WHITE, 0.45), on) });
        }
    }
    for [x, y, z] in [[-11.0, 6.0, 31.0], [12.0, 6.0, 31.0], [-9.5, 6.0, 7.0], [9.5, 6.0, 7.0]] {
        out.extend(rod([x, 0.0, z], [x, y - deep, z], 0.05, color([36, 24, 34]).unlit()));
    }
}

/// Where the Moon is, on a night it's out: on the side where the sheet isn't.
fn moon(night: &Night) -> V3 {
    [-96.0 * night.side, 74.0, 378.0]
}

/// The stars, and the Moon.
fn stars(dots: &mut Vec<Dot>, l: &Lens, now: &Now) {
    if now.shot == OVER {
        return;
    }
    for i in 0..if now.small { 70 } else { 420u32 } {
        let (a, up) = (TAU * chance(i, 951), 0.05 + 0.75 * chance(i, 952).powf(1.4));
        let at = add([0.0, 0.0, 26.0], mul(live::unit([a.sin(), up, a.cos()]), 440.0));
        // The Moon's too bright for those beside it.
        if live::length(sub(at, moon(&now.night))) < 84.0 {
            continue;
        }
        let big = chance(i, 953).powi(5);
        let on = (0.50 + 0.60 * big + 0.30 * chance(i, 954)) * (1.0 + 0.25 * (now.t * (2.0 + 5.0 * chance(i, 955)) + a * 9.0).sin());
        dots.push(Dot { at, r: 440.0 / l.k * (0.75 + 1.15 * big) * if now.small { 0.45 } else { 1.0 }, c: shade(mix([190, 206, 255], [255, 232, 206], chance(i, 956)), on.min(1.0)) });
    }
    let at = moon(&now.night);
    dots.push(Dot { at, r: 13.0, c: [255, 244, 220] });
    for (x, y, r) in [(-4.0, 3.5, 3.6), (3.2, 5.4, 2.2), (2.4, -2.8, 3.0), (-5.2, -4.6, 1.9), (6.8, 0.6, 1.6)] {
        dots.push(Dot { at: add(at, [x, y, -14.0]), r, c: [226, 212, 194] });
    }
}

/// What the ring throws up as it comes: drops, off the top of it, with the stage's light in them.
fn splashes(dots: &mut Vec<Dot>, l: &Lens, now: &Now) {
    if now.small {
        return;
    }
    let (when, much) = now.rings[0];
    let k = (now.at - when) / now.beat;
    if !(0.0..1.6).contains(&k) {
        return;
    }
    let who = (when * 60.0) as i32 as u32;
    for i in 0..260u32 {
        let id = i.wrapping_add(who.wrapping_mul(977));
        // Thrown up when it was there, and down again since.
        let born = chance(i, 401) * 1.05;
        let age = (k - born) * now.beat;
        if !(0.0..0.42).contains(&age) {
            continue;
        }
        let from = now.reach(born);
        let wide = (26.0 / from.max(6.0)).min(1.2);
        let a = (chance(id, 402) * 2.0 - 1.0) * wide;
        let up = (1.2 + 2.0 * chance(id, 403)) * much;
        let y = 0.18 + up * age - 6.0 * age * age;
        if y < 0.0 {
            continue;
        }
        let out = from + age * 2.0;
        let at = [out * a.sin(), y, STAGE - out * a.cos()];
        let near = l.at(at)[2];
        if near < 3.0 {
            continue;
        }
        let c = mix(if at[0] < 0.0 { LEFT[1] } else { RIGHT[1] }, FOOT, 0.55);
        dots.push(Dot { at, r: (0.016 + 0.030 * chance(id, 404)) * (near / 9.0).min(1.0), c: shade(c, 0.9) });
    }
}

/// The rain: it's there where there's light in it.
fn rain(s: &mut Stage, l: &Lens, now: &Now) {
    let much = if now.small { 26 } else { 340 };
    let bright = 0.45 + 0.55 * now.go.cue.bands.get(6).copied().unwrap_or(0.5);
    let flat = live::unit([l.f[0], 0.0, l.f[2]]);
    let flat = if now.shot == OVER { [0.0, 0.0, 1.0] } else { flat };
    let side = [flat[2], 0.0, -flat[0]];
    let (w, h) = (s.w, s.h);
    let px = s.pixels_mut().as_chunks_mut::<4>().0;
    for i in 0..much {
        let far = 1.4 + 15.0 * chance(i, 501).powi(2);
        let falls = 9.0 + 3.0 * chance(i, 502);
        let tall = 3.0 + far * 0.8;
        let turn = now.t * falls / tall + chance(i, 503);
        let id = i.wrapping_add((turn as u32).wrapping_mul(761));
        let across = (chance(id, 504) - 0.5) * far * 1.7;
        let y = l.eye[1] + tall * (0.5 - turn.fract());
        let at = add([l.eye[0], y, l.eye[2]], add(mul(flat, far), mul(side, across)));
        if y < 0.05 {
            continue;
        }
        let ([x0, y0, z], [x1, y1, _]) = (l.at(at), l.at(add(at, add([0.0, 0.42, 0.0], mul(side, 0.08)))));
        if z < 0.8 {
            continue;
        }
        // Red on the left of the stage, and blue on the right of it.
        let k = at[0] / 6.0;
        let c = mix(mix(LEFT[1], RIGHT[1], (0.5 + k).clamp(0.0, 1.0)), WHITE, 0.45);
        let lit = bright * (0.10 + 0.30 * chance(id, 505)) * (1.0 + 0.5 * now.kick);
        streak(px, (w, h), (x0, y0), (x1, y1), c, lit);
    }
}

/// A thin line of light from `a` up to `b`, brightest at its foot.
fn streak(px: &mut [[u8; 4]], (w, h): (usize, usize), a: (f32, f32), b: (f32, f32), c: Rgb, much: f32) {
    let steps = (a.0 - b.0).abs().max((a.1 - b.1).abs()).clamp(1.0, 90.0) as usize;
    let c = [c[2], c[1], c[0]].map(|v| f32::from(v) * much);
    for i in 0..steps {
        let u = i as f32 / steps as f32;
        let (x, y) = (lerp(a.0, b.0, u), lerp(a.1, b.1, u));
        if x < 0.0 || y < 0.0 || x + 1.0 >= w as f32 || y >= h as f32 {
            continue;
        }
        let (ix, fx) = (x as usize, x.fract());
        for (j, k) in [(0, 1.0 - fx), (1, fx)] {
            if let Some(p) = px.get_mut(y as usize * w + ix + j) {
                let k = k * (1.0 - u);
                (0..3).for_each(|i| p[i] = (f32::from(p[i]) + c[i] * k).min(255.0) as u8);
            }
        }
    }
}

/// What the signs say: one to keep off what there was, and one for the cars, which are under it.
fn signs(small: bool) -> Sheet {
    let (w, h) = if small { (48, 22) } else { (256, 116) };
    let one = |text: &str, arrow: bool| {
        let mut s = Stage::new(w, h);
        let wide = s.wide();
        s.ground([226, 214, 190]);
        s.fill(&Path::rect(18.0, 18.0, wide - 36.0, 444.0), &Map::ID, if arrow { [28, 62, 140] } else { [30, 104, 62] });
        let room = wide - if arrow { 330.0 } else { 100.0 };
        let mut best = (Vec::new(), 0.0f32);
        for across in [30.0, 14.0, 9.0, 6.0, 4.0] {
            let lines = wrapped(&LOUD, text, across, 0.03);
            let most = lines.iter().map(|l| l.wide).fold(0.1, f32::max);
            let cap = (room / most).min(380.0 / (lines.len() as f32 * 1.35 - 0.35));
            if cap > best.1 {
                best = (lines, cap);
            }
        }
        let (lines, cap) = best;
        let all = cap * (lines.len() as f32 * 1.35 - 0.35);
        for (i, line) in lines.iter().enumerate() {
            s.say(line, (50.0 + room / 2.0, 240.0 - all / 2.0 + i as f32 * cap * 1.35), cap, Set::Middle, WHITE);
        }
        if arrow {
            let x = wide - 160.0;
            s.fill(&Path::rect(x - 32.0, 80.0, 64.0, 200.0), &Map::ID, WHITE);
            s.fill(&Path::of(vec![(x - 100.0, 260.0), (x + 100.0, 260.0), (x, 410.0)]), &Map::ID, WHITE);
        }
        s.pixels().as_chunks::<4>().0.iter().map(|p| shade(mix([p[2], p[1], p[0]], [255, 150, 110], 0.10), 0.62)).collect::<Vec<Rgb>>()
    };
    let all = [one(t::MUD_GRASS.t(), false), one(t::MUD_PARK.t(), true)].concat();
    live::sheet(w, h * 2, all)
}

/// `title` as somebody's painted it on a bedsheet, in the rain: three times, in less light each time, for what's in a fold. From in front, or from
/// behind with the light through it.
fn bedsheet(title: &str, front: bool, small: bool) -> Sheet {
    let (w, h) = if small { (64, 24) } else if front { (560, 196) } else { (384, 136) };
    let mut s = Stage::new(w, h);
    let wide = s.wide();
    let (cloth, paint) = if front { ([250, 236, 214], [206, 22, 38]) } else { ([224, 150, 128], [112, 8, 34]) };
    s.ground(cloth);
    if !small {
        // Damp, and not all over.
        for i in 0..26u32 {
            let (x, y, r) = (wide * chance(i, 601), 480.0 * chance(i, 602), 60.0 + 150.0 * chance(i, 603));
            s.fill(&Path::ellipse((x, y), r, r * 0.6), &Map::ID, faint(shade(cloth, 0.80), 0.16));
        }
        for i in 1..14 {
            let x = wide * i as f32 / 14.0;
            s.fill(&Path::rect(x - 3.0, 0.0, 6.0, 480.0), &Map::ID, faint(shade(cloth, 0.7), 0.25));
        }
    }
    let text = title.trim();
    if !text.is_empty() {
        // As many lines as let it be biggest.
        let (room, tall) = (wide * 0.91, 400.0);
        let set = |across: f32| {
            let lines = wrapped(&HAND, text, across, 0.02);
            let most = lines.iter().map(|l| l.wide).fold(0.1, f32::max);
            let cap = (room / most).min(tall / (lines.len() as f32 * 1.62 - 0.40)).min(230.0);
            (lines, cap)
        };
        let (mut lines, mut cap) = set(200.0);
        for across in [32.0, 24.0, 19.0, 15.0, 12.0, 9.0, 7.0, 5.5] {
            let (l, c) = set(across);
            if c > cap && l.len() <= 5 {
                (lines, cap) = (l, c);
            }
        }
        let all = cap * (lines.len() as f32 * 1.62 - 0.62);
        for (i, line) in lines.iter().enumerate() {
            let y = 240.0 - all / 2.0 + i as f32 * cap * 1.62;
            let x = wide / 2.0 - line.wide * cap / 2.0;
            for (n, l) in line.letters.iter().enumerate() {
                let who = (i * 40 + n) as u32;
                let m = crate::feed::motion::ink::put(x + l.x * cap, y + cap * 0.10 * (chance(who, 611) - 0.5), cap, 0.06 * (chance(who, 612) - 0.5));
                // It was put on thick, and it's running.
                if !small && chance(who, 613) < 0.55 {
                    let (rx, long) = (x + (l.x + l.wide * (0.25 + 0.5 * chance(who, 614))) * cap, cap * (0.35 + 0.9 * chance(who, 615)));
                    s.fill(&Path::ribbon(&[(rx, y + cap * 0.85), (rx, y + cap + long * 0.6), (rx, y + cap + long)], |k| cap * lerp(0.085, 0.05, k)), &Map::ID, faint(paint, 0.80));
                    s.fill(&Path::circle((rx, y + cap + long), cap * 0.045), &Map::ID, faint(paint, 0.9));
                }
                s.fill(&l.path, &m, paint);
            }
        }
    }
    // The stage's light: red on its left and blue on its right, whichever side of it we are; in 256ths, for each column.
    let by: Vec<[u32; 3]> = (0..w).map(|x| {
        let u = x as f32 / w as f32;
        mix([255, 176, 140], [170, 214, 255], if front { 1.0 - u } else { u }).map(|v| (f32::from(v) * if front { 1.0 } else { 0.86 }) as u32)
    }).collect();
    let mut lit: Vec<Rgb> = Vec::with_capacity(w * h * 3);
    for fold in [256u32, 215, 169] {
        for row in s.pixels().as_chunks::<4>().0.chunks_exact(w) {
            lit.extend(row.iter().zip(&by).map(|(p, by)| [(p[2], by[0]), (p[1], by[1]), (p[0], by[2])].map(|(v, by)| ((u32::from(v) * by * fold) >> 16) as u8)));
        }
    }
    live::sheet(w, h * 3, lit)
}

/// Mud, 256 by 256 and the same past its edges: how it leans each way, and how high it is.
fn mud() -> Vec<[i8; 4]> {
    let c = clouds();
    let at = |x: usize, y: usize| c[(y & 255) << 8 | (x & 255)];
    let high = |x: usize, y: usize| {
        let ridge = 1.0 - (at(x + 60, y + 130) * 2.0 - 1.0).abs() * 1.6;
        at(x, y) * 0.75 + ridge * 0.25 + (at(x * 3 + 9, y * 3 + 71) - 0.5) * 0.22
    };
    (0..65536).map(|i| {
        let (x, y) = (i & 255, i >> 8);
        let lean = |a: f32, b: f32| ((a - b) * 1500.0).clamp(-127.0, 127.0) as i8;
        [lean(high(x + 255, y), high(x + 1, y)), lean(high(x, y + 255), high(x, y + 1)), ((high(x, y) - 0.5) * 220.0).clamp(-127.0, 127.0) as i8, ((at(x, y) - 0.5) * 254.0) as i8]
    }).collect()
}

/// Everybody, where they stand: in rows that aren't, with a way through the middle.
fn crowd(small: bool) -> Vec<Raver> {
    let (step, big) = if small { (2.1, 1.35) } else { (1.65, 1.0) };
    let mut out = Vec::new();
    let rows = (42.0 / step) as i32;
    for j in 0..rows {
        let z = 5.4 + j as f32 * step;
        let n = (52.0 / step) as i32;
        for i in 0..n {
            let who = (j * n + i) as u32 + 700;
            let x = (i as f32 - n as f32 / 2.0 + 0.5 * (j % 2) as f32) * step + (chance(who, 1) - 0.5) * 0.8;
            let z = z + (chance(who, 2) - 0.5) * 0.9;
            if x.abs() < 1.35 + 0.25 * chance(who, 9) || chance(who, 3) < 0.16 {
                continue;
            }
            const FURS: [Rgb; 4] = [FUR, [118, 104, 100], [150, 132, 118], [96, 86, 90]];
            out.push(Raver { at: [x, 0.0, z], turn: (x / (STAGE - z).max(6.0)).atan() + (chance(who, 4) - 0.5) * 0.5, dye: DYES[(chance(who, 5) * 6.99) as usize % 7], fur: FURS[(chance(who, 6) * 3.99) as usize % 4], tall: big * (0.92 + 0.22 * chance(who, 7)), die: std::array::from_fn(|k| chance(who, 20 + k as u32)), last: false });
        }
    }
    for (x, z, tall, dye) in [(-1.25, 9.7, 1.0, 4), (1.42, 10.3, 1.05, 0), (-0.78, 11.9, 0.95, 6), (0.95, 12.2, 1.0, 5), (1.0, 8.6, 1.0, 3), (-1.7, 12.6, 1.0, 1), (1.9, 13.4, 1.0, 1), (-1.0, 14.8, 1.0, 0), (0.9, 15.6, 1.0, 4), (-0.5, 17.4, 1.0, 5), (0.4, 19.0, 1.0, 1), (-1.2, 19.6, 1.0, 3), (1.3, 21.2, 1.0, 6), (-0.4, 8.35, 0.95, 5)] {
        out.push(Raver { at: [x, 0.0, z], turn: 0.1 * x, dye: DYES[dye], fur: FUR, tall, die: [0.5, chance(z as u32, 31), 0.5, 0.5], last: true });
    }
    out
}

/// Points round a circle, six, nine, ten or fourteen of them and the first again, and what's between each and the next.
fn circle(n: usize) -> [&'static [(f32, f32)]; 2] {
    type Round = [Vec<(f32, f32)>; 2];
    static ALL: LazyLock<[Round; 4]> = LazyLock::new(|| [6, 9, 10, 14].map(|n| [0.0, 0.5].map(|off| (0..=n).map(|i| ((i as f32 + off) / n as f32 * TAU).sin_cos()).collect())));
    ALL[match n { 0..=6 => 0, 7..=9 => 1, 10..=13 => 2, _ => 3 }].each_ref().map(Vec::as_slice)
}

/// One of them, as finely as they're big on the picture: a cape of something thin with the light through it, a head and two ears.
fn raver(out: &mut Mesh, dots: &mut Vec<Dot>, l: &Lens, r: &Raver, how: &How, now: &Now) {
    let [x, y, z] = l.at(add(r.at, [0.0, 0.5, 0.0]));
    let tall = 1.17 * r.tall * l.k / z.max(0.3);
    // From the stage, there's only what's between the tubes.
    if now.shot == SHOWN && (r.at[0] - l.eye[0]).abs() > 0.54 * (l.eye[2] - r.at[2]) + 0.5 {
        return;
    }
    if z < 0.6 || x < -tall || x > l.w as f32 + tall || y < -tall || y > l.h as f32 + tall {
        return;
    }
    let (si, co) = r.turn.sin_cos();
    let foot = -how.deep * r.tall + how.up;
    // It faces the stage: +z's ahead of it, +x to its right as we see it from behind.
    let put = |p: V3| -> V3 {
        let (x, y, z) = (p[0] * r.tall + how.lean * p[1], p[1] * r.tall * how.long, p[2] * r.tall);
        [r.at[0] + x * co + z * si, (foot + y).max(0.0), r.at[2] - x * si + z * co]
    };
    let from = [r.at[0], 0.0, r.at[2] - STAGE];
    let far = live::length(from);
    let tint = { let k = (0.5 - r.at[0] / 9.0).clamp(0.0, 1.0); mix([120, 226, 236], [255, 128, 92], k) };
    let to = mul(from, -1.0 / far.max(0.1));
    let bright = 0.80 + 0.25 * now.kick + 0.65 * how.ring;
    let look = live::unit(sub(l.eye, add(r.at, [0.0, 0.6, 0.0])));
    let against = (-dot(look, to)).max(0.0);
    let dye = mix(now.night.dye(r), tint, 0.22);
    let above = if now.shot == OVER { 0.50 } else { 0.10 };
    // Thin stuff: brightest at its edges, against the light, and where the light falls straight on it.
    let cloth = |n: V3, down: f32| {
        let edge = 1.0 - dot(n, look).abs();
        let k = 0.17 + above * n[1].max(0.0) + bright * ((dot(n, to)).max(0.0) * 0.85 + against * (0.16 + 0.95 * edge * edge)) * (0.6 + 0.4 * down);
        color(shade(dye, k.min(1.25))).unlit()
    };
    let skin = |c: Rgb, n: V3, ear: f32| {
        let edge = 1.0 - dot(n, look).abs();
        let k = 0.12 + above * n[1].max(0.0) + bright * ((dot(n, to)).max(0.0) * 0.8 + against * (0.05 + 0.75 * edge * edge * edge) + ear * against * 0.75);
        color(shade(mix(c, tint, 0.35), k.min(1.2))).unlit()
    };
    let n = if tall > 60.0 { 14 } else if tall > 40.0 { 9 } else { 6 };
    // Far off, a cape and three round things.
    let far_off = tall < if now.shot == SHOWN { 34.0 } else { 30.0 };
    let faces_us = dot(look, to) > 0.15;
    let [points, between] = circle(n);
    let ring = |y: f32, w: f32, d: f32| -> [V3; 15] { std::array::from_fn(|i| points.get(i).map_or([0.0; 3], |(s, c)| put([w * s, y, d * c]))) };
    let top = |y: f32| foot + y * r.tall * how.long > 0.0;
    let cape: &[(f32, f32)] = if far_off { &[(0.20, 0.40), (0.68, 0.12)] } else if tall > 60.0 { &[(0.20, 0.40), (0.36, 0.36), (0.52, 0.29), (0.61, 0.20), (0.68, 0.11)] } else { &[(0.20, 0.40), (0.52, 0.29), (0.68, 0.11)] };
    for two in cape.windows(2) {
        if !top(two[1].0) {
            continue;
        }
        let (a, b) = (ring(two[0].0, two[0].1, two[0].1 * 0.9), ring(two[1].0, two[1].1, two[1].1 * 0.9));
        for i in 0..n {
            let (s, c) = between[i];
            let way = live::unit([s * co + c * si, 0.35, -s * si + c * co]);
            if dot(way, look) < -0.12 {
                continue;
            }
            out.push(Face { n: way, ..quad([a[i], a[i + 1], b[i + 1], b[i]], way, cloth(way, two[0].0 / 0.6)) });
        }
    }
    let round = |out: &mut Vec<Dot>, p: V3, r1: f32, m: Mat| {
        let at = put(p);
        if at[1] > 0.0 || foot + (p[1] + r1) * r.tall * how.long > 0.0 {
            out.push(Dot { at, r: r1 * r.tall, c: m.color });
        }
    };
    if far_off {
        round(dots, [0.0, 0.81, 0.0], 0.20, skin(r.fur, look, 0.05));
        for side in [-0.165f32, 0.165] {
            round(dots, [side, 0.985 + 0.03 * how.ring, -0.01], 0.115, skin(mix(r.fur, [244, 120, 128], 0.62), [0.0, 0.2, -1.0], 0.75));
        }
    } else if faces_us {
        for (x, y, z, r1, c) in [(-0.082f32, 0.86f32, 0.198f32, 0.030f32, INK), (0.082, 0.86, 0.198, 0.030, INK), (0.0, 0.785, 0.220, 0.036, [240, 116, 130])] {
            round(dots, [x, y, z], r1, color(c));
        }
    }
    // Its head.
    let head: &[(f32, f32)] = if tall > 60.0 { &[(0.62, 0.05), (0.68, 0.145), (0.76, 0.195), (0.85, 0.20), (0.93, 0.165), (0.99, 0.09), (1.01, 0.0)] } else { &[(0.62, 0.08), (0.76, 0.19), (0.90, 0.18), (1.01, 0.0)] };
    for two in head.windows(2) {
        if far_off || !top(two[1].0) {
            continue;
        }
        let (a, b) = (ring(two[0].0, two[0].1, two[0].1 * 1.05), ring(two[1].0, two[1].1, two[1].1 * 1.05));
        let lean = (two[0].1 - two[1].1) / (two[1].0 - two[0].0).max(0.01);
        for i in 0..n {
            let (s, c) = between[i];
            let way = live::unit([s * co + c * si, lean, -s * si + c * co]);
            if dot(way, look) < -0.12 {
                continue;
            }
            out.push(Face { n: way, ..quad([a[i], a[i + 1], b[i + 1], b[i]], way, skin(r.fur, way, 0.0)) });
        }
    }
    // Two ears, that the light comes through.
    let m = if tall > 60.0 { 14 } else { 10 };
    // As long as they're clear of the mud they needn't be cut off by it: small, they're four round things.
    let whole = tall < 60.0 && foot + 0.84 * r.tall * how.long > 0.0;
    for side in [-0.165f32, 0.165] {
        if far_off {
            break;
        }
        let y = 0.985 + 0.03 * how.ring;
        if whole {
            let near = if faces_us { 0.024 } else { -0.024 };
            let (fur, pink) = if faces_us { (skin(r.fur, to, 0.0), skin([244, 120, 128], to, 0.0)) } else { (skin(r.fur, [0.0, 0.2, -1.0], 0.18), skin([244, 120, 128], [0.0, 0.2, -1.0], 0.75)) };
            round(dots, [side, y, 0.0], 0.125, fur);
            round(dots, [side, y, near], 0.088, pink);
            continue;
        }
        let [round, _] = circle(m);
        let p = |i: usize, r: f32, z: f32| { let (s, c) = round[i]; put([side + r * s, y + r * c, z]) };
        let back = [-si, 0.0, -co];
        for (rad, z, c, ear) in [(0.125, 0.0, r.fur, 0.18), (0.088, -0.012, [244, 120, 128], 0.75)] {
            let behind = dot(back, look) > 0.0;
            for i in (0..m).step_by(2) {
                if behind {
                    out.push(quad([p(0, 0.0, z), p(i, rad, z), p(i + 1, rad, z), p(i + 2, rad, z)], back, skin(c, [0.0, 0.2, -1.0], ear)));
                } else {
                    out.push(quad([p(0, 0.0, 0.02 - z), p(i, rad, 0.02 - z), p(i + 1, rad, 0.02 - z), p(i + 2, rad, 0.02 - z)], mul(back, -1.0), skin(c, to, 0.0)));
                }
            }
        }
    }
    // Its fists, as the ring goes by.
    if how.arms > 0.15 && tall > 16.0 {
        for side in [-1.0f32, 1.0] {
            let (a, b) = (put([side * 0.17, 0.60, 0.02]), put([side * lerp(0.30, 0.34, how.arms), lerp(0.62, 1.10, how.arms), 0.05]));
            if b[1] > 0.02 {
                let across = mul(live::unit(cross(sub(b, a), sub(l.eye, a))), 0.042);
                out.push(quad([sub(a, across), add(a, across), add(b, across), sub(b, across)], look, skin(r.fur, look, 0.1)));
                dots.push(Dot { at: b, r: 0.060 * r.tall, c: shade(mix([246, 226, 218], tint, 0.4), 0.35 + 0.5 * bright) });
            }
        }
    }
}

/// The stage: two tubes and a pipe, as full of light as the song has it.
fn tubes(out: &mut Mesh, now: &Now) {
    let n = 16;
    let low = -now.down;
    let mut tube = |x: f32, full: f32, [c0, c1]: [Rgb; 2]| {
        let level = TALL * (0.30 + 0.68 * full.clamp(0.0, 1.0));
        let at = |i: usize, y: f32, r: f32| { let (s, c) = (i as f32 / n as f32 * TAU).sin_cos(); [x + r * s, (y + low).max(0.0), STAGE - r * c] };
        for i in 0..n {
            let (s, c) = ((i as f32 + 0.5) / n as f32 * TAU).sin_cos();
            let way = [s, 0.0, -c];
            let shine = c.max(0.0);
            const ROWS: usize = 6;
            for j in 0..ROWS {
                let (a, b) = (level * j as f32 / ROWS as f32, level * (j + 1) as f32 / ROWS as f32);
                if b + low <= 0.0 {
                    continue;
                }
                let c = mix(shade(mix(c0, c1, (j as f32 + 0.5) / ROWS as f32), 0.55 + 0.45 * shine), [255, 250, 230], 0.42 * (1.0 - ((shine - 0.72) / 0.14).abs()).max(0.0));
                out.push(quad([at(i, a, ROUND), at(i + 1, a, ROUND), at(i + 1, b, ROUND), at(i, b, ROUND)], way, color(c).unlit()));
            }
            let c = mix(shade(mix(c1, INK, 0.50), 0.45 + 0.45 * shine), [255, 246, 250], 0.35 * (1.0 - (shine * 1.05).min(1.0)).powi(3) + 0.25 * (1.0 - ((shine - 0.80) / 0.10).abs()).max(0.0));
            out.push(quad([at(i, level, ROUND), at(i + 1, level, ROUND), at(i + 1, TALL, ROUND), at(i, TALL, ROUND)], way, color(c).unlit()));
            for (y, h) in [(TALL, 0.35), (level - 0.12, 0.14)] {
                let c = if h > 0.2 { [214, 206, 236] } else { mix(c1, WHITE, 0.7) };
                out.push(quad([at(i, y, ROUND + 0.1), at(i + 1, y, ROUND + 0.1), at(i + 1, y + h, ROUND + 0.1), at(i, y + h, ROUND + 0.1)], way, color(shade(c, 0.55 + 0.45 * shine)).unlit()));
            }
        }
    };
    tube(-TUBE, now.full[0], LEFT);
    tube(TUBE, now.full[1], RIGHT);
    for i in 0..n {
        let at = |i: usize, x: f32| { let (s, c) = (i as f32 / n as f32 * TAU).sin_cos(); [x, (PIPE.0 + PIPE.1 * s + low).max(0.0), STAGE - PIPE.1 * c] };
        let (s, c) = ((i as f32 + 0.5) / n as f32 * TAU).sin_cos();
        let c = mix(shade(ACROSS, (0.5 + 0.5 * now.full[2]) * (0.55 + 0.45 * c.max(0.0))), [255, 252, 236], 0.6 * c.max(0.0).powi(4));
        out.push(quad([at(i, -TUBE + ROUND * 0.9), at(i, TUBE - ROUND * 0.9), at(i + 1, TUBE - ROUND * 0.9), at(i + 1, -TUBE + ROUND * 0.9)], [0.0, s, -1.0], color(c).unlit()));
    }
}

/// Whoever's built whole. Each is built again every other picture, turn about, and only moved in between: nobody sees it, sixty times a second, and
/// it's half of what they cost.
#[derive(Default)]
struct Cast {
    kept: [Option<Kept>; 5],
    pictures: usize,
}

/// Somebody as they were built, when and where they stood, and for which shot.
struct Kept {
    when: f32,
    at: V3,
    shot: usize,
    faces: Mesh,
}

/// Who they are.
const UNDER: usize = 0;
const ON_TOP: usize = 1;
const BAND_OF: usize = 2;

impl Cast {
    /// One of them, as a part of the place: what's of them above the mud.
    fn whole(&mut self, out: &mut Mesh, who: usize, m: &Mouse, level: Level, now: &Now) {
        let Some(kept) = self.kept.get_mut(who) else { return };
        let turn = self.pictures % 2 == who % 2;
        let stale = kept.as_ref().is_none_or(|k| k.shot != now.shot || !(if turn { 0.0..0.012 } else { 0.0..0.030 }).contains(&(now.at - k.when)));
        if stale {
            *kept = Some(Kept { when: now.at, at: m.pose.at, shot: now.shot, faces: built(m, level.max(Level::of(m.detail)), true) });
        }
        if let Some(k) = kept {
            whole(out, &k.faces, sub(m.pose.at, k.at), 901 + who as u16);
        }
    }
}

/// Somebody's faces, moved `by`: what's of them above the mud.
fn whole(out: &mut Mesh, faces: &[Face], by: V3, id: u16) {
    let mud = 0.0;
    out.extend(faces.iter().map(|f| Face { pts: f.pts.map(|p| add(p, by)), ..*f }).filter(|f| f.pts.iter().any(|p| p[1] > mud)).map(|mut f| {
        // Boots are rubber ones.
        match f.mat.color {
            [122, 62, 32] => f.mat.color = WELLIES,
            [67, 34, 17] | [61, 31, 16] => f.mat.color = shade(WELLIES, 0.5),
            _ => {}
        }
        if f.mat.lit {
            muddy(&mut f, mud);
        }
        f.pts.iter_mut().for_each(|p| p[1] = p[1].max(mud));
        f.obj = f.pts;
        f.id = id;
        f
    }));
}

/// Light in the air, over all the rest: the stage's beams, and what's bright bled into what's round it. A point of it's `each` pixels across.
#[derive(Default)]
struct Air {
    w: usize,
    h: usize,
    each: usize,
    now: Vec<[f32; 4]>,
    next: Vec<[f32; 4]>,
    /// How much it leaves of what's dark, by the byte, as wide as the picture; and what's left toward the corners.
    dark: Vec<u8>,
    corners: (Vec<u16>, Vec<u16>),
}

impl Air {
    fn clear(&mut self, s: &Stage) {
        self.each = if s.small() { 1 } else { 8 };
        (self.w, self.h) = (s.w.div_ceil(self.each), s.h.div_ceil(self.each));
        self.now.clear();
        self.now.resize(self.w * self.h, [0.0; 4]);
        if self.corners.0.len() != s.w * 4 || self.corners.1.len() != s.h {
            let side = |n: usize, by: f32| (0..n).map(|i| (i as f32 + 0.5) / n as f32 * 2.0 - 1.0).map(|v| 1.0 - v * v * v * v * by).collect::<Vec<f32>>();
            self.corners = (side(s.w, 0.35).into_iter().flat_map(|a| [(a * 255.0) as u16; 4]).collect(), side(s.h, 0.28).into_iter().map(|a| (a * 255.0) as u16).collect());
        }
    }

    /// A round light at a place on the picture, brightest in its middle and none at `r` pixels.
    fn spot(&mut self, (x, y): (f32, f32), r: f32, c: [f32; 3]) {
        let n = self.each as f32;
        let far = (r / n).max(1.0);
        let less = (r / n / far).powi(2);
        splat(&mut self.now, self.w, self.h, (x / n, y / n), far, far, c.map(|v| v * less));
    }

    /// The lights at the foot of the stage, up into the rain: red ones from the left and blue ones from the right.
    fn beams(&mut self, l: &Lens, now: &Now) {
        const LONG: f32 = 48.0;
        let bar = now.go.beats() / 4.0;
        let step = bar.floor() + smooth(span(bar.fract(), 0.0, 0.2));
        let n = self.each as f32;
        for i in 0..10u32 {
            let x = (i as f32 - 4.5) * 2.1;
            let a = step * 1.7 + i as f32 * 0.9;
            let from = [x, 1.0 - now.down.min(1.0), STAGE + 1.5];
            let way = live::unit([x * 5.0 + 9.0 * a.sin(), 34.0, -14.0 + 10.0 * a.cos()]);
            let ([ax, ay, az], [bx, by, bz]) = (l.at(from), l.at(add(from, mul(way, LONG))));
            // Behind us, there's nothing of it to see.
            if az < 1.0 || bz < 1.0 || (by - ay).abs() < n {
                continue;
            }
            let c = light(mix([LEFT[0], LEFT[1], ACROSS, RIGHT[0], RIGHT[1]][i as usize / 2 % 5], WHITE, 0.15), 0.42);
            let much = 0.25 + 0.75 * now.go.cue.bands[i as usize * now.go.cue.bands.len() / 10];
            let slant = (bx - ax).hypot(by - ay) / (by - ay).abs();
            let rows = ((ay.min(by) / n).max(0.0) as usize)..((ay.max(by) / n).max(0.0) as usize + 1).min(self.h);
            for y in rows {
                let t = ((y as f32 + 0.5) * n - ay) / (by - ay);
                if !(0.0..1.0).contains(&t) {
                    continue;
                }
                // As far up it as that is, things being smaller further off.
                let u = t * az / (bz - t * (bz - az));
                let half = (0.22 + 0.035 * LONG * u) * l.k / (az + u * (bz - az)) / n * slant;
                let k = much * (1.0 - u.powf(0.77)).max(0.0).powf(1.4);
                let cx = lerp(ax, bx, t) / n;
                let (x0, x1) = ((cx - half - 1.0).max(0.0) as usize, ((cx + half + 2.0).max(0.0) as usize).min(self.w));
                for x in x0..x1 {
                    let k = k * (half + 0.5 - (x as f32 + 0.5 - cx).abs()).clamp(0.0, (2.0 * half).min(1.0));
                    let p = &mut self.now[y * self.w + x];
                    (0..3).for_each(|i| p[i] += c[i] * k);
                }
            }
        }
    }

    /// What's bright on the picture, and then all of it spread out.
    fn bloom(&mut self, s: &Stage, much: f32) {
        let n = self.each;
        if n == 1 {
            return;
        }
        let px = s.pixels().as_chunks::<4>().0;
        for (by, row) in self.now.chunks_exact_mut(self.w).enumerate().take(s.h / n) {
            for (bx, to) in row.iter_mut().enumerate().take(s.w / n) {
                let mut sum = [0u32; 4];
                for y in (0..n).step_by(2) {
                    for p in px[(by * n + y) * s.w + bx * n..][..n].iter().step_by(2) {
                        (0..4).for_each(|i| sum[i] += u32::from(p[i]) * u32::from(p[i]));
                    }
                }
                let c = [sum[2], sum[1], sum[0]].map(|v| v as f32 / (n * n / 4) as f32 / 65025.0);
                if c[0] + c[1] + c[2] > 0.16 {
                    (0..3).for_each(|i| to[i] += c[i] * much);
                }
            }
        }
        // Each what it and the two beside it are, three times each way.
        let (w, h) = (self.w, self.h);
        let third = |a: [f32; 4], b: [f32; 4], c: [f32; 4]| -> [f32; 4] { std::array::from_fn(|i| (a[i] + b[i] + c[i]) * (1.0 / 3.0)) };
        self.next.resize(w * h, [0.0; 4]);
        for _ in 0..3 {
            for (from, to) in self.now.chunks_exact(w).zip(self.next.chunks_exact_mut(w)) {
                for (x, to) in to.iter_mut().enumerate() {
                    *to = third(from[x.saturating_sub(1)], from[x], from[(x + 1).min(w - 1)]);
                }
            }
            for (y, to) in self.now.chunks_exact_mut(w).enumerate() {
                let row = |y: usize| &self.next[y * w..][..w];
                for (((to, a), b), c) in to.iter_mut().zip(row(y.saturating_sub(1))).zip(row(y)).zip(row((y + 1).min(h - 1))) {
                    *to = third(*a, *b, *c);
                }
            }
        }
    }

    /// Onto the picture, and the picture's corners darker.
    fn over(&mut self, s: &mut Stage) {
        let (n, w, h, sw) = (self.each, self.w, self.h, s.w);
        let left = |v: f32| (255.0 * (-1.25 * v).exp() + 0.5) as u16;
        // Along each of its rows first, in parts of twice `n`.
        let all = 2 * n;
        self.dark.resize(w * n * 4 * h, 255);
        let mut line = vec![[255u16; 4]; w + 2];
        for (from, to) in self.now.chunks_exact(w).zip(self.dark.chunks_exact_mut(w * n * 4)) {
            for (l, p) in line[1..].iter_mut().zip(from) {
                *l = [left(p[2]), left(p[1]), left(p[0]), 255];
            }
            (line[0], line[w + 1]) = (line[1], line[w]);
            for (i, out) in to.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                let at = 2 * i + 1 + n;
                let (a, b, k) = (line[at / all], line[at / all + 1], (at % all * 16 / all) as u16);
                *out = std::array::from_fn(|c| ((a[c] * (16 - k) + b[c] * k) >> 4) as u8);
            }
        }
        // Then from row to row of the picture's, a byte at a time and the same to each, for them to be done many at once.
        for (y, row) in s.pixels_mut().chunks_exact_mut(sw * 4).enumerate() {
            let at = (2 * y + 1).saturating_sub(n).min((h - 1) * all);
            let (j, k) = (at / all, (at % all * 16 / all) as u16);
            let (a, b) = (&self.dark[j * w * n * 4..][..sw * 4], &self.dark[(j + 1).min(h - 1) * w * n * 4..][..sw * 4]);
            let down = self.corners.1[y];
            for (((p, a), b), side) in row.iter_mut().zip(a).zip(b).zip(&self.corners.0) {
                let dark = (u16::from(*a) * (16 - k) + u16::from(*b) * k) >> 4;
                let left = (255 - u16::from(*p)) * dark + 128;
                let lit = 255 - ((left + (left >> 8)) >> 8);
                *p = ((lit * ((side * down) >> 8) + 128) >> 8) as u8;
            }
            row.as_chunks_mut::<4>().0.iter_mut().for_each(|p| p[3] = 255);
        }
    }
}

/// The camera as sums: where a point is on the picture, in its pixels.
#[derive(Clone, Copy)]
struct Lens {
    eye: V3,
    r: V3,
    u: V3,
    f: V3,
    k: f32,
    mid: (f32, f32),
    w: usize,
    h: usize,
}

impl Lens {
    fn of(cam: &Cam, s: &Stage) -> Lens {
        let (eye, r, u, f, k) = cam.sized(s.w, s.h).basis();
        Lens { eye, r, u, f, k, mid: (s.w as f32 / 2.0, s.h as f32 / 2.0), w: s.w, h: s.h }
    }

    /// Where `p` is, and how far ahead.
    #[inline(always)]
    fn at(&self, p: V3) -> V3 {
        let d = sub(p, self.eye);
        let z = dot(d, self.f);
        let k = self.k / z.max(0.01);
        [self.mid.0 + dot(d, self.r) * k, self.mid.1 - dot(d, self.u) * k, z]
    }
}
