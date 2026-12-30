//! The Dish: the biggest place there is, a round stadium with twenty-five thousand in it. It's the crowd that's the light: everybody has a stick, and
//! every stick there's one color, but one. That one's yellow, it's Dennis's, and he'd rather nobody saw.
//!
//! Then everything goes out, and his is all there is. The singer comes down to it with another and touches it, and that goes yellow too; and from
//! there it goes by touch, through the crowd and up the stands to the rim. One drop turns the whole dish: it's a litmus test, and nobody says so.
//!
//! So nothing else in it is yellow until then: not a lamp, not a sign, not a face on a screen.

use std::f32::consts::{PI, TAU};
use std::rc::Rc;

use pms_draw::solid::{Cam, Ctx, Face, Frame, Mesh, Rgb, Sheet, Spot, V3, add, color, cross, dot, lerp as lerp3, mul, shade, sub, turn};

use super::cue::Cue;
use super::house::Mark;
use super::live::{self, Camera, Cuts, Shot, looks, quad, rod, slab};
use super::look::{INK, LABEL, LOUD, WHITE, cast_for, logo};
use super::moves::{Dancer, Move, dance};
use super::place::{BAND, Go, Place, dot as dot_, walt};
use crate::feed::motion::ease::{chance, hop, lerp, out, smooth, span};
use crate::feed::motion::ink::Path;
use crate::feed::motion::letters::{Set, Word, word};
use crate::feed::motion::{Paint, Stage, light, lit};
use crate::feed::pic::mix;
use crate::feed::shape::{Map, P};
use crate::lang::ph1 as t;
use crate::mice::cast::{Level, built};
use crate::mice::paws::{self, DOWNISH, FIST, HIPS, OPEN, Paw, REST, STOP, both, paw};
use crate::mice::{Detail, FUR, Leg, Mouse, Prop, Squeak, rest};

/// What his is, and what everything is in the end.
const YELLOW: Rgb = [255, 216, 58];
const GOLD: Rgb = [255, 158, 40];
/// The floor's edge; and each of the two tiers: how far out and how high it begins, how far out and how high it ends.
const FLOOR: f32 = 36.0;
const LOWER: [f32; 4] = [38.0, 2.6, 53.0, 9.2];
const UPPER: [f32; 4] = [55.0, 13.0, 84.0, 33.0];
/// How far round they go, each way from straight across from the stage, and in how many blocks.
const HALF: f32 = 150.0 * PI / 180.0;
const BLOCKS: usize = 20;
/// The stage: its top, its front and back, and half its width.
const DECK: f32 = 1.25;
const FRONT: f32 = 26.0;
const BACK: f32 = 38.0;
const WIDE: f32 = 18.0;
/// The runway's the channel's "p", a unit of it this big, its top at the stage; and where its own corner is.
const LETTER: f32 = 24.0;
const CORNER: P = (-0.15 * LETTER, FRONT + 0.24 * LETTER);
/// The two screens: how far out their middles are, half their width, their feet, their heads, and how far back they stand.
const SCREEN: [f32; 5] = [15.4, 5.4, 4.2, 23.2, 39.0];
/// What's on them, in pixels.
const SHOWN: (usize, usize) = (144, 254);
/// The tubes: how far back, their feet and how high they go.
const TUBES: [f32; 3] = [36.6, 3.0, 10.0];
/// Where Dennis is, in the hole in the "p"; and where the singer comes to him.
const HIS: V3 = [4.86, 0.0, 16.05];
const HERS: V3 = [3.90, DECK, 16.02];
/// When each shot ends, in seconds: from over the rim, in the crowd, along the runway, Dennis, the dark, straight up; and the screens.
static ENDS: [f32; 6] = [4.0, 8.0, 12.0, 15.0, 19.0, 22.0];
const RUNWAY: usize = 2;
const DENNIS: usize = 3;
const DARK: usize = 4;
const TURN: usize = 5;

/// What a night's got up as: the sticks, and the color that goes with them; the sky from its top down to the rim; and whether it's raining.
struct Night {
    stick: Rgb,
    second: Rgb,
    sky: [Rgb; 4],
    wet: bool,
}

static NIGHTS: [Night; 3] = [
    Night { stick: [138, 79, 224], second: [255, 111, 181], sky: [[8, 8, 34], [30, 16, 74], [98, 30, 112], [214, 62, 140]], wet: false },
    Night { stick: [52, 118, 240], second: [120, 214, 250], sky: [[6, 10, 20], [10, 22, 40], [20, 46, 70], [44, 88, 112]], wet: true },
    Night { stick: [22, 190, 160], second: [255, 112, 122], sky: [[16, 14, 52], [58, 28, 92], [156, 50, 100], [244, 112, 112]], wet: false },
];

/// Somebody with a light: where it is, the way along their row, which row that is, how far round and how far up the tier they are, and what's
/// theirs alone.
#[derive(Clone, Copy)]
struct Seat {
    at: V3,
    along: [f32; 2],
    row: u16,
    round: f32,
    up: f32,
    die: f32,
    /// How far they are from where it begins to turn.
    far: f32,
    /// How much of how high it's held is only theirs.
    lift: f32,
    /// On the stairs, where nobody stands but to be a piece of a letter.
    stairs: bool,
}

/// The place as it is for one picture.
struct Now<'a> {
    cue: &'a Cue,
    shot: usize,
    /// Seconds into the video, into this shot, and how far through it, 0 to 1.
    at: f32,
    into: f32,
    k: f32,
    /// Seconds on a clock that goes on; the beats, which hold where they are while the song's stopped; and how long one is.
    t: f32,
    b: f32,
    beat: f32,
    stopped: Option<f32>,
    night: &'static Night,
    /// How much of the light's on; and how far the yellow's got from where it began, once it has, and how fast it's going.
    power: f32,
    ring: Option<(f32, f32)>,
    small: bool,
    /// The processor's picture, or a set's: four lamps light all there is.
    few: bool,
}

impl Now<'_> {
    /// How it is as far as `far` from where it turns: how much light, how far it's turned, and how much of it's the flash as it does.
    fn there(&self, far: f32) -> (f32, f32, f32) {
        match self.ring {
            None => (self.power, 0.0, 0.0),
            Some((r, _)) if far > r => (0.0, 0.0, 0.0),
            Some((r, fast)) => (1.0, 1.0, (1.0 - (r - far) / (fast * 0.12).max(0.5)).clamp(0.0, 1.0)),
        }
    }

    /// `c`, in its place `far` off: what it is, or gold.
    fn dyed(&self, c: Rgb, gold: Rgb, far: f32) -> Rgb {
        let (on, turned, flash) = self.there(far);
        shade(mix(mix(c, gold, turned), [255, 255, 255], flash * 0.8), on)
    }
}

pub(super) struct Dish {
    seats: Vec<Seat>,
    crowd: Vec<Seat>,
    /// Everything that stays where it is, those of the crowd last that stand where somebody finer does in one shot or another; and where one lot
    /// ends and the next begins: what's built; everybody but those by the runway and in front of the lens; those by the runway.
    fixed: Mesh,
    parts: [usize; 3],
    runway: Runway,
    /// The lights of the city outside: where each is, how bright, and how blue.
    city: Vec<(V3, f32, f32)>,
    cuts: Cuts,
    name: Option<Mesh>,
    title: Option<Title>,
    screen: Stage,
    shown: Option<(u32, Sheet)>,
    /// When the last two kicks were, and how many there've been.
    kicked: [f32; 2],
    kicks: u32,
    /// The beat it stopped on.
    held: Option<f32>,
}

/// The runway's top in fours, and its edges, each with the way out from it.
struct Runway {
    top: Vec<[P; 4]>,
    edges: Vec<(P, P, P)>,
}

/// The song's name as the far stand writes it, as many of these after one another as it takes; and on a set, a word or two at a time.
struct Title {
    pages: Vec<Page>,
    /// For each seat, for the page that's up (its number), how far along it each of their two lights is, and how much of it's the name's; past the
    /// end of it, for one that isn't in it at all.
    placed: (usize, Vec<[P; 2]>),
    cards: Vec<Rc<Word>>,
}

/// Two lines of it at the most: how much of each place is lit, how many places along and down, and how far round it goes each way.
struct Page {
    lit: Vec<u8>,
    w: usize,
    h: usize,
    half: f32,
}

pub(super) fn new(small: bool) -> Dish {
    Dish::new(small)
}

impl Place for Dish {
    fn begin(&mut self, _: u32) {
        (self.cuts, self.name, self.title, self.shown, self.kicked, self.held) = (Cuts::new(&ENDS), None, None, None, [-9.0; 2], None);
    }

    fn draw(&mut self, s: &mut Stage, camera: &mut Camera, go: &Go) -> f32 {
        let now = Now { few: s.small() || !camera.on_card(), ..self.now(s, go) };
        if self.name.is_none() {
            self.name = Some(name(if go.artist.trim().is_empty() { go.title } else { go.artist }));
            self.title = Some(title(go.title));
        }
        self.televise(&now, go);
        if now.shot == RUNWAY && !now.small && let Some(t) = &mut self.title {
            let i = (now.k.clamp(0.0, 0.999) * t.pages.len() as f32) as usize;
            if t.placed.0 != i {
                t.placed = (i, t.pages.get(i).map_or(Vec::new(), |p| self.seats.iter().map(|s| [p.at(s, -0.15), p.at(s, 0.15)]).collect()));
            }
        }
        let cam = self.camera(&now);
        let lens = Lens::of(&cam, s);
        self.sky(s, &lens, &now);
        self.stands(s, &lens, &now);
        if now.shot == DARK {
            self.eyes(s, &lens, &now, smooth(span(now.k, 0.38, 0.28)));
        }
        let mut lamps = self.lamps(&now, &cam);
        let mut moving = self.lights(&now);
        moving.extend(self.name.iter().flatten().map(|f| {
            let c = if f.mat.lit { f.mat } else { color(now.dyed(f.mat.color, [255, 240, 190], 40.0)).unlit() };
            Face { mat: c, ..*f }
        }));
        let mut near: Vec<(V3, f32)> = Vec::new();
        let mut mice = Vec::new();
        let mut glows: Vec<(V3, f32, Rgb)> = Vec::new();
        let mut before: Option<(Squeak, f32)> = None;
        let mut touch: Option<V3> = None;
        self.band(&now, &lens, go.mark, &mut moving, &mut mice);
        self.fans(&now, &lens, &mut moving, &mut mice, &mut near, &mut glows);
        let actors = self.actors(&now, &lens, &mut moving, &mut near, &mut glows, &mut before, &mut touch);
        if let Some(l) = actors {
            lamps.insert(0, l);
        }
        // What faces away's not worth handing over.
        moving.retain(|f| dot(f.n, sub(f.pts[0], lens.eye)) < 0.0);
        let [a, b, c] = self.parts;
        let fixed = match now.shot {
            1 | 6 => &self.fixed[..c],
            RUNWAY => &self.fixed[..b],
            // Down there the runway hides them all; and the hole's are somebody finer.
            DENNIS | DARK => &self.fixed[..a],
            TURN if now.k < 0.35 => &self.fixed[..a],
            _ => &self.fixed[..],
        };
        let beams = if now.power > 0.02 && now.shot != DENNIS { lamps.iter().take_while(|l| l.fall == HAZY).count() } else { 0 };
        let shot = Shot {
            cam,
            fixed,
            moving,
            mice,
            around: AROUND,
            sun: None,
            front: match now.shot {
                0 | 1 | 6 => live::glow(now.dyed(mix(now.night.stick, WHITE, 0.2), GOLD, 20.0), 0.07),
                RUNWAY => live::glow(mix(now.night.second, WHITE, 0.4), 0.25),
                _ => [0.0; 3],
            },
            floor: None,
            shadow: None,
            lamps,
            beams,
            haze: 0.020 + 0.012 * now.cue.loud,
            fog: None,
            screens: [self.shown.as_ref().map(|s| &s.1), None],
            dots: Vec::new(),
        };
        camera.film(s, &shot);
        self.floor(s, &lens, &now, &near);
        if now.night.wet && !matches!(now.shot, 0 | TURN) {
            rain(s, &lens, &now, glows.last().map(|g| g.0));
        }
        bloom(s, 0.9);
        for (at, r, c) in glows {
            let [x, y, z] = lens.at(at);
            if z > 0.2 && !near.iter().any(|(p, r)| { let [px, py, pz] = lens.at(*p); pz > 0.3 && pz < z - 0.5 && (px - x).hypot(py - y) < r * lens.k / pz }) {
                let m = lens.k / z / s.k;
                s.glow.spot((x / s.k, y / s.k), r * m, light(c, 0.30));
                s.glow.spot((x / s.k, y / s.k), r * m * 0.34, light(c, 0.40));
            }
        }
        // As they touch, the lens has it: once, and it's gone in half a second.
        if let Some([x, y, z]) = touch.map(|p| lens.at(p)) && z > 0.3 {
            let k = hop(span(now.k, 0.815, 0.15).powf(0.6));
            s.glint((x / s.k, y / s.k), 190.0 * k, 4, 0.18, light([255, 236, 160], k));
            s.glint((x / s.k, y / s.k), 80.0 * k, 4, 0.18 + PI / 4.0, light([255, 220, 120], k * 0.7));
        }
        // He's in its way: it's round him, and none of it's on him.
        if let Some((q, much)) = before {
            s.glow.block(&lens.shape(s, &q, if now.shot == DARK { 1.0 } else { 0.86 }), &Map::ID, 1.0 - 0.92 * much);
        }
        s.develop();
        // Nothing's to be over the dark, nor over the two of them in it.
        if now.shot == DARK { smooth(span(now.k, 0.03, 0.08)) } else { 0.0 }
    }
}

/// The light there is anyway: next to none, so that it's as dark as it has to be. All of it's from lamps.
const AROUND: [[f32; 3]; 6] = [[0.030, 0.022, 0.050], [0.026, 0.020, 0.050], [0.040, 0.030, 0.070], [0.016, 0.010, 0.026], [0.030, 0.022, 0.050], [0.030, 0.022, 0.050]];
/// And what a face has on it once everything's yellow.
const IN_GOLD: [[f32; 3]; 6] = [[1.15, 0.86, 0.40], [0.55, 0.36, 0.16], [0.95, 0.74, 0.36], [0.52, 0.34, 0.12], [0.5, 0.4, 0.2], [1.12, 0.94, 0.62]];
/// How fast a beam that shows in the haze fades: nothing else does it by this.
const HAZY: f32 = 0.0012;

impl Dish {
    fn new(small: bool) -> Dish {
        // A set hasn't the pixels for them all: a quarter as many each way.
        let much = if small { 4.0 } else { 1.0 };
        let far = |x: f32, y: f32, z: f32| (x - HIS[0]).hypot(z - HIS[2]) + y * 0.5;
        let mut seats = Vec::new();
        let mut row = 0u16;
        for tier in [LOWER, UPPER] {
            let rows = ((tier[2] - tier[0]) / (0.84 * much)) as usize;
            for j in 0..rows {
                let up = j as f32 / (rows.max(2) - 1) as f32;
                let (r, y) = (lerp(tier[0], tier[2], up), lerp(tier[1], tier[3], up));
                let n = (2.0 * HALF * r / (0.64 * much)) as usize;
                for i in 0..n {
                    let who = seats.len() as u32;
                    let round = (i as f32 + 0.5) / n as f32;
                    // The stairs between one block and the next.
                    let within = (round * BLOCKS as f32).fract();
                    let gap = 0.70 * BLOCKS as f32 / (2.0 * HALF * r);
                    let stairs = !(gap..1.0 - gap).contains(&within);
                    if stairs && (small || tier[0] == LOWER[0]) {
                        continue;
                    }
                    let (si, co) = ((round * 2.0 - 1.0) * HALF).sin_cos();
                    let r = r + 0.24 * (chance(who, 1) - 0.5);
                    let lift = 0.35 * chance(who, 2);
                    let at = [r * si, y + 1.35 + lift, -r * co];
                    seats.push(Seat { at, along: [co, si], row, round, up: if tier[0] == UPPER[0] { up } else { -1.0 }, die: chance(who, 3), far: far(at[0], at[1], at[2]), lift, stairs });
                }
                row += 1;
            }
        }
        let runway = runway();
        let mut crowd = Vec::new();
        let step = if small { 2.4 } else { 1.18 };
        let n = (2.0 * FLOOR / step) as i32;
        for j in 0..n {
            for i in 0..n {
                let who = (j * n + i) as u32 + 60_000;
                let x = (i as f32 - n as f32 / 2.0 + 0.5 * (j % 2) as f32) * step + (chance(who, 1) - 0.5) * 0.6;
                let z = (j as f32 - n as f32 / 2.0) * step + (chance(who, 2) - 0.5) * 0.5;
                if x.hypot(z) > FLOOR - 0.8 || z > FRONT - 1.0 || runway.under(x, z, 0.45) || (x - HIS[0]).hypot(z - HIS[2]) < 0.9 {
                    continue;
                }
                crowd.push(Seat { at: [x, 0.0, z], along: [1.0, 0.0], row: 0, round: 0.0, up: 0.0, die: chance(who, 3), far: far(x, 0.0, z), lift: 0.0, stairs: false });
            }
        }
        // In the order they're drawn or left out in.
        crowd.sort_by_key(|c| part(c.at));
        let mut fixed = ground();
        fixed.extend(standing(&runway));
        let mut parts = [fixed.len(); 3];
        if !small {
            for p in 0..4usize {
                crowd.iter().filter(|c| part(c.at) == p).for_each(|c| fixed.extend(far_off(c)));
                if let Some(end) = parts.get_mut(p.max(1)).filter(|_| p < 3) {
                    *end = fixed.len();
                }
            }
        }
        let screen = if small { Stage::new(20, 36) } else { Stage::new(SHOWN.0, SHOWN.1) };
        let city = (0..if small { 0 } else { 1500u32 }).map(|i| {
            let ((s, c), r) = ((TAU * chance(i, 201)).sin_cos(), 100.0 + 380.0 * chance(i, 202).powf(0.7));
            ([r * s, 1.0, r * c], 0.25 + 0.55 * chance(i, 203), chance(i, 204))
        }).collect();
        Dish { seats, crowd, fixed, parts, runway, city, cuts: Cuts::new(&ENDS), name: None, title: None, screen, shown: None, kicked: [-9.0; 2], kicks: 0, held: None }
    }

    /// What this picture goes by; and the shots gone on with.
    fn now<'a>(&mut self, s: &Stage, go: &'a Go) -> Now<'a> {
        let (cue, at) = (go.cue, go.at);
        // Back at the start: as if it hadn't begun.
        if at + 0.5 < self.cuts.began {
            self.begin(go.seed);
        }
        // And time that's gone on without us: straight to what's on by now, as if it had come on when it should.
        if ENDS.get(self.cuts.shot).is_some_and(|end| at > end + 2.2) {
            let shot = ENDS.iter().position(|end| at < *end).unwrap_or(ENDS.len());
            (self.cuts.shot, self.cuts.began) = (shot, shot.checked_sub(1).and_then(|i| ENDS.get(i)).copied().unwrap_or(0.0));
        }
        // The dark holds for as long as the song does; the next kick lets it go.
        let holds = self.cuts.shot == DARK && go.stopped.is_some() && at < 20.0;
        let every = if self.cuts.shot == DENNIS || self.cuts.shot == DARK { 2 } else { 4 };
        if holds {
            self.cuts.beat = Some((cue.beat, at));
        } else {
            self.cuts.goes(cue.beat, at, every);
        }
        // A song that stops while he's hiding it is the dark come early.
        if self.cuts.shot == DENNIS && go.stopped.is_some() && self.cuts.along(at) > 0.4 {
            (self.cuts.shot, self.cuts.began) = (DARK, at);
        }
        // What the whole stadium does on a kick, it does three times a second at the most.
        if cue.kicks != self.kicks && !(0.0..0.34).contains(&(at - self.kicked[0])) {
            self.kicked = [at, self.kicked[0]];
        }
        self.kicks = cue.kicks;
        self.held = go.stopped.map(|_| self.held.unwrap_or(go.beats()));
        let into = (at - self.cuts.began).max(0.0);
        let k = self.cuts.along(at);
        let shot = self.cuts.shot.min(6);
        let power = match shot {
            DARK => 1.0 - smooth(span(into, 0.0, 0.16)),
            _ => 1.0,
        };
        let ring = match shot {
            TURN => {
                let (r, was) = (spread(k), spread(k - 0.01));
                Some((r, (r - was) / 0.01 / 3.0))
            }
            6 => Some((400.0, 50.0)),
            _ => None,
        };
        Now { cue, shot, at, into, k, t: go.clock(), b: self.held.unwrap_or(go.beats()), beat: go.beat, stopped: go.stopped, night: &NIGHTS[(go.seed as usize + 2) % NIGHTS.len()], power, ring, small: s.small(), few: false }
    }

    /// How hard the last kick's still felt, `late` seconds further on than here.
    fn felt(&self, at: f32, late: f32) -> f32 {
        let since = at - late - self.kicked[usize::from(at - late < self.kicked[0])];
        (-since.max(0.0) * 5.0).exp()
    }

    fn camera(&self, now: &Now) -> Cam {
        let k = now.k;
        match now.shot {
            // From behind the last row there is, up over their heads till it's all there.
            0 => {
                let e = smooth(span(k, 0.06, 0.92));
                looks([0.0, lerp(35.0, 74.0, e), lerp(-88.4, -95.0, e)], [0.0, lerp(16.0, -3.0, e), lerp(10.0, 1.0, e)], lerp(44.0, 46.0, e))
            }
            1 => looks([lerp(1.1, -0.9, k), 1.34, -9.4], [lerp(0.3, -0.2, k), 10.4, 39.0], 40.0),
            RUNWAY => {
                let z = singer_at(k)[2] + 5.0;
                let eye = [1.05, DECK + 0.70, z];
                looks(eye, add(eye, [0.0, 0.135, -1.0]), 28.0)
            }
            DENNIS => {
                let aside = smooth(span(k, 0.45, 0.35));
                looks([6.05 - 0.12 * k, 1.12, 19.75], [lerp(5.08, 4.62, aside), lerp(1.06, 1.21, aside), 16.0], 21.0)
            }
            DARK => {
                // All there is of it, and him in the middle; then nearer, as she comes down to him, till it's two faces.
                let near = smooth(span(k, 0.33, 0.37));
                let nearer = smooth(span(k, 0.60, 0.42));
                let eye = lerp3([6.75, 1.34, 20.9 - 0.5 * k], [6.0, 1.30, 19.5], near);
                looks(eye, lerp3([4.62, 1.70, 16.0], [4.34, lerp(1.36, 1.40, nearer), 16.0], near), lerp(lerp(37.0, 27.0, near), 20.0, nearer))
            }
            TURN => {
                // Straight up out of the hole, and the yellow's as wide on the picture all the way; till it gets away.
                let at = [lerp(HIS[0] + 1.2, 0.0, smooth(span(k, 0.10, 0.60))), 0.0, lerp(HIS[2] + 1.0, -5.0, smooth(span(k, 0.10, 0.60)))];
                looks(add(at, [0.0, climbed(k), 0.0]), add(at, [0.0, 0.0, 0.012]), 60.0)
            }
            _ => looks([lerp(-0.6, 0.6, k), 1.34 + 1.4 * smooth(k), -9.4], [0.0, 10.4, 39.0], 40.0),
        }
    }

    fn lamps(&self, now: &Now, cam: &Cam) -> Vec<Spot> {
        let mut out = Vec::new();
        let (on, turned, _) = now.there(45.0);
        let n = now.night;
        if now.shot == DARK && now.power < 0.02 {
            return out;
        }
        let (one, two) = (mix(n.stick, mix(GOLD, YELLOW, 0.5), turned), mix(n.second, YELLOW, turned));
        // One's white, and stays where she is.
        if matches!(now.shot, 0 | 1 | 6) && !now.few {
            out.push(Spot { fall: HAZY, reach: 140.0, ..live::lamp([9.0, 36.0, -86.0], [0.0, DECK + 0.6, FRONT + 0.4], mix(WHITE, YELLOW, turned * 0.5), on * 5.0, 0.8, 140.0) });
        }
        // The rig over the stage steps once a bar, and holds.
        if now.shot != DENNIS && now.shot != TURN {
            let bar = now.b / 4.0;
            let step = bar.floor() + smooth(span(bar.fract(), 0.0, 0.16));
            for i in (0..11u32).skip(if now.few { 10 } else { 0 }) {
                let x = (i as f32 - 5.0) * 2.0;
                let a = step * 1.9 + i as f32 * 1.05;
                let to = [x * 4.4 + 16.0 * a.sin(), 16.0 + 22.0 * (a * 0.7).cos(), -30.0];
                let c = mix(if i % 2 == 0 { one } else { two }, WHITE, 0.12);
                out.push(Spot { fall: HAZY, reach: 130.0, ..live::lamp([x, 24.2, 37.4], to, c, on * (2.4 + 1.2 * now.cue.loud), 1.5, 130.0) });
            }
        }
        let flood = |at: V3, way: V3, c: Rgb, bright: f32, edge: f32| Spot { at, way: live::unit(way), rgb: live::glow(c, bright), reach: 170.0, edge, full: edge + (1.0 - edge) * 0.6, fall: 0.00012 };
        if now.shot == TURN {
            // As much of it lit as has turned.
            let (eye, ..) = cam.basis();
            let r = now.ring.map_or(0.0, |r| r.0);
            let edge = (r / eye[1].max(1.0)).atan().cos();
            out.push(Spot { edge, full: edge + (1.0 - edge) * 0.75, reach: 900.0, fall: 0.0, ..flood([HIS[0], eye[1] + 1.0, HIS[2]], [0.0, -1.0, 0.0], mix(YELLOW, GOLD, 0.25), lerp(0.16, 1.15, smooth(span(now.k, 0.45, 0.35))), edge) });
            return out;
        }
        // From up on the rim down on the floor; from the stage out over everybody's heads; and on the stage itself.
        if now.few {
            out.push(flood([0.0, 70.0, 0.0], [0.0, -1.0, 0.0], one, 1.1 * on, 0.60));
        }
        for (x, z) in [(-30.0f32, -20.0), (30.0, -20.0), (-34.0, 22.0), (34.0, 22.0)].into_iter().filter(|_| !now.few) {
            out.push(flood([x, 40.0, z], [-x * 0.6, -40.0, -z * 0.5], one, 0.55 * on, 0.45));
        }
        if !(now.few && now.shot >= RUNWAY && now.shot < 6) {
            out.push(flood([0.0, 19.0, 12.0], [0.0, -0.62, 1.0], mix(two, WHITE, 0.45), on * (0.75 + 0.35 * now.cue.snap) * match now.shot { 0 => 0.5, 1 => 1.0, _ => 0.35 }, 0.76));
        }
        if !now.few {
            out.push(flood([0.0, 13.0, 36.0], [0.0, -0.42, -1.0], two, on * if matches!(now.shot, 1 | 6) { 1.9 } else { 0.65 }, 0.40));
        }
        if matches!(now.shot, 0 | 1 | 6) {
            out.push(Spot { reach: 26.0, fall: 0.004, ..flood([0.0, 10.0, 17.0], [0.0, -0.85, 1.0], mix(two, WHITE, 0.6), on * 1.1, 0.70) });
        }
        if now.shot == DENNIS {
            // A key from over the lens, white enough for a yellow to be yellow by it, and what the runway's edges give.
            out.push(Spot { reach: 8.4, fall: 0.0, ..flood([9.4, 4.2, 21.0], sub([5.0, 0.8, 16.0], [9.4, 4.2, 21.0]), [255, 250, 236], 1.9, 0.90) });
            out.push(Spot { reach: 9.0, fall: 0.02, ..flood([3.0, 3.4, 12.5], sub(HIS, [3.0, 3.0, 12.5]), one, 1.8, 0.6) });
        }
        if now.shot == RUNWAY {
            let at = singer_at(now.k);
            out.push(Spot { reach: 60.0, fall: 0.0004, ..flood([-9.0, 24.0, 38.0], sub(add(at, [0.0, 0.7, 0.0]), [-9.0, 24.0, 38.0]), mix(two, WHITE, 0.6), 0.75, 0.997) });
            out.push(Spot { reach: 60.0, fall: 0.0004, ..flood([16.0, 30.0, -40.0], sub(add(at, [0.0, 0.7, 0.0]), [16.0, 30.0, -40.0]), WHITE, 0.42, 0.997) });
        }
        out
    }

    // --- What's behind everything: the sky, and the stands --------------------------------------------------------------------------------

    fn sky(&self, s: &mut Stage, l: &Lens, now: &Now) {
        let n = now.night;
        let (on, turned) = match now.ring {
            Some((r, _)) => { let k = smooth(span(r, 60.0, 50.0)); (k, k) }
            None => (now.power, 0.0),
        };
        const AFTER: [Rgb; 4] = [[52, 22, 34], [150, 78, 28], [222, 134, 34], [255, 208, 72]];
        const OUT: [Rgb; 4] = [[7, 6, 16], [12, 10, 24], [17, 14, 34], [21, 17, 42]];
        let c: [Rgb; 4] = std::array::from_fn(|i| mix(OUT[i], mix(n.sky[i], AFTER[i], turned), on));
        let land = mix(c[0], [4, 3, 10], 0.5);
        let pitch = l.f[1].clamp(-1.0, 1.0).asin();
        let y = |up: f32| (l.mid.1 - l.k * (up.to_radians() - pitch).clamp(-1.45, 1.45).tan()) / s.k;
        let (top, low) = (y(32.0), y(-8.0));
        let k = |up: f32| ((y(up) - top) / (low - top).max(1.0)).clamp(0.0, 1.0);
        s.ground(Paint::Along((0.0, top), (0.0, low), &[(0.0, c[0]), (k(30.0), c[0]), (k(13.0), c[1]), (k(3.4), c[2]), (k(0.4), c[3]), (k(0.0), mix(c[3], land, 0.5)), (k(-1.0), mix(c[2], land, 0.7)), (k(-7.0), land), (1.0, land)]));
        if s.small() {
            return;
        }
        // The city there is outside, against what's left of the day.
        if now.shot == 0 {
            let k = s.k;
            let far = |a: f32, up: f32| { let [x, y, z] = l.at(add(l.eye, [900.0 * a.sin(), 900.0 * up, 900.0 * a.cos()])); (x / k, y / k, z) };
            let (back, front) = (mix(c[2], land, 0.55), mix(c[2], land, 0.86));
            for (row, c) in [back, front].into_iter().enumerate() {
                for i in 0..64u32 {
                    let who = i + 64 * row as u32;
                    // The middle's where the towers are.
                    let a = (i as f32 - 31.5) * 0.0215 + 0.012 * chance(who, 221);
                    let tall = (0.008 + 0.020 * chance(who, 222) + 0.055 * chance(who, 223).powi(5)) * (1.25 - (a / 0.7).abs()) * if row == 0 { 1.5 } else { 1.0 };
                    let ((x0, y0, z0), (x1, y1, z1)) = (far(a, -0.02), far(a + 0.012 + 0.016 * chance(who, 224), tall));
                    if z0 > 1.0 && z1 > 1.0 && x1 > 0.0 && x0 < s.wide() && y0 > 0.0 {
                        s.fill(&Path::rect(x0, y1, x1 - x0, y0 - y1), &Map::ID, c);
                    }
                }
            }
        }
        // It's asleep.
        let px = s.pixels_mut().as_chunks_mut::<4>().0;
        for (at, bright, blue) in &self.city {
            let [x, y, z] = l.at(*at);
            if z > 1.0 {
                speck(px, l, x, y, tint(mix(n.second, [190, 200, 255], *blue), bright * (0.35 + 0.65 * on)));
            }
        }
        for i in 0..260u32 {
            let (a, up) = (TAU * chance(i, 211), 0.25 + 1.2 * chance(i, 212));
            let [x, y, z] = l.at(add(l.eye, [900.0 * a.sin() * up.cos(), 900.0 * up.sin(), 900.0 * a.cos() * up.cos()]));
            if z > 1.0 {
                speck(px, l, x, y, tint([200, 200, 255], 0.12 + 0.35 * chance(i, 213)));
            }
        }
    }

    /// The stands, and everybody in them: nothing that's built is behind them, so they're painted first, each light a point.
    fn stands(&self, s: &mut Stage, l: &Lens, now: &Now) {
        let n = now.night;
        const PIECES: usize = 60;
        let p = |i: f32, r: f32, y: f32| { let (si, co) = ((i / PIECES as f32 * 2.0 - 1.0) * HALF).sin_cos(); [r * si, y, -r * co] };
        let deep = mix(n.stick, INK, 0.78);
        // From the top down, the wall under each tier after it: how far out and how high each begins and ends, and what color it is by night and in gold.
        let mut bands: Vec<(f32, f32, f32, f32, Rgb, Rgb)> = vec![(UPPER[2], UPPER[3], UPPER[2] + 0.4, UPPER[3] + 1.6, mix(n.second, INK, 0.72), [120, 66, 24])];
        // As it turns, it goes up it a part at a time.
        let parts = if now.ring.is_some() { 4 } else { 1 };
        for i in (0..parts).rev() {
            let at = |i: usize| (lerp(UPPER[0], UPPER[2], i as f32 / parts as f32), lerp(UPPER[1], UPPER[3], i as f32 / parts as f32));
            let ((r0, y0), (r1, y1)) = (at(i), at(i + 1));
            bands.push((r0, y0, r1, y1, deep, [74, 44, 12]));
        }
        bands.push((53.0, 9.15, 55.05, 13.05, mix(n.stick, INK, 0.62), [92, 48, 22]));
        bands.push((LOWER[0], LOWER[1], LOWER[2], LOWER[3], mix(deep, INK, 0.2), [62, 36, 10]));
        bands.push((37.4, 0.0, 38.05, 2.65, mix(n.stick, INK, 0.70), [80, 42, 20]));
        for (r0, y0, r1, y1, c, gold) in bands {
            let far = |i: usize| { let mid = p(i as f32 + 0.5, (r0 + r1) / 2.0, 0.0); (mid[0] - HIS[0]).hypot(mid[2] - HIS[2]) + (y0 + y1) / 4.0 };
            let shown = |i: usize, c: Rgb, gold: Rgb| {
                let (on, turned) = now.ring.map_or((now.power, 0.0), |(r, _)| (smooth(span(r - far(i), -5.0, 9.0)), 1.0));
                mix([5, 4, 11], mix(c, gold, turned), on)
            };
            // Each goes a little under the next, so that there's nothing to see between them.
            l.strip(s, PIECES, |i| (p(i as f32, r0, y0), p(i as f32, r1, y1 + 0.03)), |i| shown(i, c, gold));
            // A line of light along the front of the upper one, that the kick runs round.
            if r0 == 53.0 {
                l.strip(s, PIECES, |i| (p(i as f32, 54.24, 11.5), p(i as f32, 54.57, 12.15)), |i| {
                    let k = 0.35 + 0.65 * self.felt(now.at, (i as f32 - PIECES as f32 / 2.0).abs() / 90.0);
                    shown(i, mix(shade(n.stick, 0.5), mix(n.second, WHITE, 0.25), k), mix([110, 60, 20], mix(YELLOW, WHITE, 0.3), k))
                });
            }
            // And a thin one along the top of each wall.
            if r0 == 53.0 || r0 == 37.4 {
                l.strip(s, PIECES, |i| (p(i as f32, r1 - 0.07, y1 - 0.24), p(i as f32, r1, y1)), |i| shown(i, mix(n.second, n.stick, 0.35), GOLD));
            }
        }
        // How each row sways, and how bright it is: the kick reaches it a picture later than the one before it.
        const SLOW: usize = 4;
        let rows = usize::from(self.seats.last().map_or(0, |s| s.row)) + 1;
        let still = now.stopped.is_some();
        let wave: Vec<(f32, f32)> = (0..rows * SLOW).map(|i| {
            let late = (i / SLOW) as f32 / 30.0 + (i % SLOW) as f32 * 0.035;
            let sway = ((now.b - late / now.beat.max(0.2)) * PI).sin() * 0.34;
            (sway, if still { 0.70 } else { 0.58 + 0.55 * self.felt(now.at, late) })
        }).collect();
        let title = self.title.as_ref().filter(|t| now.shot == RUNWAY && !now.small && t.placed.1.len() == self.seats.len());
        let pages = title.map_or(1, |t| t.pages.len());
        let each = (now.k.clamp(0.0, 0.999) * pages as f32).fract() * 4.0 / pages as f32;
        let drawn = if pages > 1 { span(each, 0.0, 0.5) } else { span(now.into, 0.35, 1.1) } * 1.25;
        let dab = Dab::of(1.7, mix(mix(n.stick, WHITE, 0.20), WHITE, 0.62));
        let (c, gold) = (mix(n.stick, WHITE, 0.20), YELLOW);
        // And once in two bars it goes all the way round them, the way they'd pass it on themselves.
        let round: [f32; 64] = std::array::from_fn(|i| { let d = (i as f32 / 64.0 - (now.b / 8.0).rem_euclid(1.0) * 1.3 + 0.15).abs(); 0.75 * smooth(1.0 - d / 0.13) * if still { 0.0 } else { 1.0 } });
        let (kw, kh) = (l.w as f32, l.h as f32);
        let own = [n.stick, gold].map(|c| c.map(f32::from));
        let px = s.pixels_mut().as_chunks_mut::<4>().0;
        for (i, seat) in self.seats.iter().enumerate() {
            let (on, turned, flash) = now.there(seat.far);
            if on < 0.02 || (seat.stairs && title.is_none()) {
                continue;
            }
            let [x, y, z] = l.at(seat.at);
            if z < 1.5 || !(-2.0..kw + 2.0).contains(&x) || !(-2.0..kh + 2.0).contains(&y) {
                continue;
            }
            let (sway, bright) = wave[usize::from(seat.row) * SLOW + (seat.die * (SLOW as f32 - 0.01)) as usize];
            let bright = bright + round[((seat.round * 64.0) as usize).min(63)];
            let m = l.k / z;
            // How far a metre along the row is on the picture.
            let (dx, dy) = ((seat.along[0] * l.r[0] + seat.along[1] * l.r[2]) * m, (seat.along[0] * l.u[0] + seat.along[1] * l.u[2]) * -m);
            let k = on * bright * (m * if now.small { 1.5 } else { 0.50 }).min(1.7) * (0.30 + 0.95 * seat.die * seat.die);
            if let Some(two) = title.and_then(|t| t.placed.1.get(i)) {
                // Off the page, one point of light's as good as two.
                if two[0].0 > 1.0 && two[1].0 > 1.0 {
                    if !seat.stairs {
                        speck(px, l, x + dx * sway * 0.6, y + dy * sway * 0.6, tint(c, k * 1.4));
                    }
                    continue;
                }
                // Each of them has two, held apart.
                for (side, (u, much)) in [-0.15f32, 0.15].into_iter().zip(two) {
                    let there = *u <= drawn;
                    // The end that's being written is white all the way up.
                    let much = if there { smooth(span(much.max(span(*u, drawn - 0.02, 0.02) * f32::from(drawn < 1.0) * 0.7), 0.25, 0.4)) } else { 0.0 };
                    let by = side + sway * if there { 0.12 } else { 0.6 };
                    if there && much > 0.3 {
                        dab.put(px, l, x + dx * by, y + dy * by + (seat.lift - 0.17) * m, much);
                    } else if !seat.stairs {
                        speck(px, l, x + dx * by, y + dy * by, tint(c, k * if there { 0.42 } else { 0.8 }));
                    }
                }
                continue;
            }
            // The brighter it is, the whiter.
            let white = if turned > 0.5 { flash } else { (bright - 0.5) * 0.45 }.clamp(0.0, 1.0);
            let c: [f32; 3] = std::array::from_fn(|i| own[usize::from(turned > 0.5)][i] + (255.0 - own[usize::from(turned > 0.5)][i]) * white);
            let much = k * (1.0 + 1.6 * flash) * if turned > 0.5 { 1.7 } else { 1.0 };
            // Near to, one's more than a point.
            if m > 6.5 && !now.small {
                // And along the stand, there are more of them to a point of the picture.
                let d = sub(seat.at, l.eye);
                let thick = (dot(d, [-0.565 * seat.along[1], 0.825, 0.565 * seat.along[0]]).abs() * 3.0 / z).clamp(0.12, 1.0);
                blur(px, l, x + dx * sway, y + dy * sway, (m * 0.20).min(5.0), tint_of(c, much * thick * 0.9));
            } else {
                speck(px, l, x + dx * sway, y + dy * sway, tint_of(c, much));
            }
        }
        // A set hasn't the pixels to spell it all out: they do it a word at a time.
        if now.small && now.shot == RUNWAY && let Some(t) = &self.title && let Some(w) = t.cards.get((now.k.clamp(0.0, 0.999) * t.cards.len() as f32) as usize) {
            let wide = s.wide();
            let cap = (wide * 0.94 / w.wide.max(0.1)).min(130.0);
            s.say(w, (wide / 2.0, 118.0 - cap / 2.0), cap, Set::Middle, mix(n.stick, WHITE, 0.85));
        }
    }

    /// When there's only the one light, what it's in is everybody's eyes: a pair for each of as many of them as there's room for, that open one
    /// after another from the nearest out, and all of them look at him. `soft` is how far out of focus they are.
    fn eyes(&self, s: &mut Stage, l: &Lens, now: &Now, soft: f32) {
        let (kw, kh) = (l.w as f32, l.h as f32);
        let c = mix(YELLOW, WHITE, 0.30);
        let px = s.pixels_mut().as_chunks_mut::<4>().0;
        for seat in self.seats.iter().filter(|s| !s.stairs) {
            let [x, y, z] = l.at([seat.at[0], seat.at[1] - 0.6, seat.at[2]]);
            if z < 1.5 || !(-4.0..kw + 4.0).contains(&x) || !(-4.0..kh + 4.0).contains(&y) {
                continue;
            }
            let m = l.k / z;
            // The rest of them have somebody's head in the way.
            let who = (seat.die * 65_521.0) as u32;
            if chance(who, 71) > if now.small { 0.35 } else { 0.105 } {
                continue;
            }
            let open = smooth(span(now.into, 0.16 + 0.0042 * seat.far + 0.34 * chance(who, 72), 0.12));
            // Nobody blinks for long; not at this.
            let shut = (now.t * (0.24 + 0.16 * chance(who, 73)) + chance(who, 74)).fract() < 0.035;
            if open < 0.02 || shut {
                continue;
            }
            let k = open * (0.45 + 0.75 * chance(who, 75)) * lerp(1.0, 0.34, soft);
            if now.small {
                speck(px, l, x, y, tint(c, k * 0.6));
                continue;
            }
            let apart = (m * 0.10).max(1.9 + 0.8 * chance(who, 76)) * (1.0 + 1.3 * soft);
            for x in [x - apart, x + apart] {
                blur(px, l, x, y, 1.35 + 3.4 * soft, tint(c, k));
            }
        }
    }

    /// The lights on the floor, over what's filmed: but not over anybody who's nearer.
    fn floor(&self, s: &mut Stage, l: &Lens, now: &Now, near: &[(V3, f32)]) {
        let n = now.night;
        let hides: Vec<(P, f32, f32)> = near.iter().filter_map(|(at, r)| { let [x, y, z] = l.at(*at); (z > 0.3).then(|| ((x, y), (r * l.k / z).powi(2), z)) }).collect();
        // From down in the hole, the runway's in the way of whatever isn't over it.
        let deep = now.shot == DENNIS || now.shot == DARK;
        let gone = match now.shot {
            1 | 6 => 3,
            TURN if now.k < 0.35 => 0,
            DENNIS | DARK => 0,
            _ => 9,
        };
        let (c, gold) = (mix(n.stick, WHITE, 0.12), mix(YELLOW, GOLD, 0.22));
        // From behind the last row, there's their wall in the way of it.
        let wall = (now.shot == 0 && l.eye[2] < -UPPER[2] - 1.0).then(|| l.at([0.0, UPPER[3] + 0.42, -UPPER[2] - 0.75])[1]);
        let s_small = s.small();
        let px = s.pixels_mut().as_chunks_mut::<4>().0;
        for seat in &self.crowd {
            let mine = part(seat.at);
            if !s_small && (mine == gone || now.shot == RUNWAY && mine >= 2 && l.at(seat.at)[2] <= 13.0) {
                continue;
            }
            let (on, turned, flash) = now.there(seat.far);
            if on < 0.02 {
                continue;
            }
            let sway = 0.30 * ((now.b - seat.die * 0.22) * PI).sin();
            let at = [seat.at[0] + sway, 1.42 + 0.22 * seat.die, seat.at[2]];
            let [x, y, z] = l.at(at);
            if z < 1.0 || (deep && l.eye[1] + (at[1] - l.eye[1]) * (4.0 / z).min(1.0) < DECK + 0.05) {
                continue;
            }
            if wall.is_some_and(|w| y > w) || hides.iter().any(|((hx, hy), r2, hz)| *hz < z && (x - hx).powi(2) + (y - hy).powi(2) < *r2) {
                continue;
            }
            let m = l.k / z;
            // Along the floor there are more of them to each point of the picture.
            let thick = ((l.eye[1] - 1.4).abs() * 7.0 / z).clamp(0.22, 1.0);
            let k = thick * on * (0.45 + 0.60 * self.felt(now.at, seat.far * 0.006)) * (0.55 + 0.6 * seat.die) * (1.0 + turned);
            let c = if turned > 0.5 { mix(gold, WHITE, flash) } else { c };
            if s_small {
                if z > 9.0 {
                    speck(px, l, x, y, tint(c, (m * 0.9).min(1.0) * k * if turned > 0.5 { 0.55 } else { 1.5 }));
                }
                continue;
            }
            blur(px, l, x, y, (m * 0.26).clamp(1.3, 5.5), tint(c, (m * 0.40).min(1.5) * k * (1.0 + flash)));
        }
        // On a set those in front of us are rows of lights, and that's all.
        if s_small && matches!(now.shot, 1 | 6) {
            let (turned, sway) = (now.ring.is_some(), (now.b * PI).sin());
            for row in 0..3i32 {
                for i in 0..9i32 {
                    let who = (row * 9 + i) as u32;
                    let x = (i as f32 + 0.5 + 0.5 * (row % 2) as f32) * 7.4 + 1.3 * sway + chance(who, 51);
                    speck(px, l, x, l.h as f32 - 7.5 + 3.0 * row as f32, tint(if turned { YELLOW } else { mix(n.stick, WHITE, 0.10) }, 0.75 + 0.35 * self.felt(now.at, 0.05 * row as f32)));
                }
            }
        }
        // And his.
        if matches!(now.shot, 0 | 1) {
            let [x, y, z] = l.at(add(HIS, [0.0, 1.45, 0.0]));
            if z > 1.0 {
                let r = (l.k / z * if now.shot == 0 { 0.16 } else { 0.09 }).max(if s.small() { 1.0 } else { 1.7 });
                // Big enough to be found, however far off it is.
                let (x, y) = if s.small() { (x.round(), y.round() - 1.0) } else { (x, y) };
                let px = s.pixels_mut().as_chunks_mut::<4>().0;
                ball(px, l, x, y, r, YELLOW, 1.6);
                s.glow.spot((x / s.k, y / s.k), if now.shot == 0 { 16.0 } else { 24.0 }, light(YELLOW, 0.5));
            }
        }
    }

    // --- What's built ---------------------------------------------------------------------------------------------------------------------

    /// What shines by itself: the runway's edges, the stage's lip, the tubes and the screens.
    fn lights(&self, now: &Now) -> Mesh {
        let mut out = Mesh::new();
        let n = now.night;
        // From right beside it, a line of light's a line.
        let (deep, across) = if matches!(now.shot, DENNIS | DARK) { (0.05, 0.05) } else { (0.22, 0.26) };
        for (a, b, way) in &self.runway.edges {
            let (mx, mz) = ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
            // The kick runs along it from the stage in six pictures.
            let k = 0.30 + 0.70 * self.felt(now.at, (FRONT - mz).max(0.0) / 130.0);
            let c = now.dyed(shade(mix(n.second, WHITE, 0.15 + 0.45 * k), 0.40 + 0.60 * k), mix([206, 108, 26], mix(YELLOW, WHITE, 0.5), k), (mx - HIS[0]).hypot(mz - HIS[2]));
            let p = |q: &P, y: f32, o: f32| [q.0 + way.0 * o, y, q.1 + way.1 * o];
            let m = color(c).unlit();
            out.push(quad([p(a, DECK - deep, 0.02), p(b, DECK - deep, 0.02), p(b, DECK, 0.02), p(a, DECK, 0.02)], [way.0, 0.0, way.1], m));
            out.push(quad([p(a, DECK + 0.02, 0.02), p(b, DECK + 0.02, 0.02), p(b, DECK + 0.02, -across), p(a, DECK + 0.02, -across)], [0.0, 1.0, 0.0], m));
        }
        // Its top's glass with light under it, and the kick goes along that too: under every third pane, from near to; from up there, under them all.
        if !matches!(now.shot, 1 | DENNIS | DARK) {
            let above = matches!(now.shot, 0 | TURN);
            for four in &self.runway.top {
                let z = (four[0].1 + four[2].1) / 2.0;
                let k = self.felt(now.at, (FRONT - z).max(0.0) / if above { 60.0 } else { 110.0 });
                let (c, gold) = if above {
                    (mix(shade(mix(n.second, n.stick, 0.35), 0.62), mix(n.second, WHITE, 0.55), k), mix(mix(YELLOW, GOLD, 0.35), mix(YELLOW, WHITE, 0.4), k))
                } else if ((z - CORNER.1) / 0.5).floor().rem_euclid(3.0) < 1.0 {
                    (mix(shade(mix(n.stick, n.second, 0.35), 0.34), mix(n.second, WHITE, 0.30), k), mix([170, 100, 20], mix(YELLOW, WHITE, 0.35), k))
                } else {
                    (mix(shade(n.stick, 0.18), n.stick, 0.22 * k), mix([70, 36, 12], [170, 100, 20], 0.35 * k))
                };
                // As it's lit by touch, it's a pane at a time.
                let panes = if now.shot == TURN && now.k < 0.8 { ((four[1].0 - four[0].0).abs() / 0.55).ceil().clamp(1.0, 32.0) as usize } else { 1 };
                let across = |i: usize, a: P, b: P| (lerp(a.0, b.0, i as f32 / panes as f32), a.1);
                for i in 0..panes {
                    let pts = [across(i, four[0], four[1]), across(i + 1, four[0], four[1]), across(i + 1, four[3], four[2]), across(i, four[3], four[2])];
                    let c = now.dyed(c, gold, ((pts[0].0 + pts[2].0) / 2.0 - HIS[0]).hypot(z - HIS[2]));
                    out.push(quad(pts.map(|(x, z)| [x, DECK + 0.012, z]), [0.0, 1.0, 0.0], color(c).unlit()));
                }
            }
        }
        // Water in glass: as high as each band is loud, a lit face to it, and bubbles.
        let [z, foot, tall] = TUBES;
        for i in 0..8usize {
            let x = (i as f32 - 3.5) * 2.25;
            let band = now.cue.bands[(i * now.cue.bands.len() / 8).min(now.cue.bands.len() - 1)].clamp(0.0, 1.0);
            let full = tall * (0.10 + 0.84 * band);
            let c = now.dyed(mix(n.stick, n.second, i as f32 / 7.0), mix(GOLD, YELLOW, i as f32 / 7.0), 34.0);
            const N: usize = 8;
            let at = |k: usize, y: f32, r: f32| { let (s, c) = ((k as f32 / N as f32 - 0.5) * PI).sin_cos(); [x + r * s, y, z - r * c] };
            for k in 0..N {
                let shine = 1.0 - ((k as f32 + 0.5) / N as f32 * 2.0 - 1.0).abs();
                let c = mix(shade(mix(c, WHITE, 0.10 + 0.35 * shine * shine), 0.62 + 0.38 * shine), GOLD, if now.ring.is_some() { 0.75 * (1.0 - shine) } else { 0.0 });
                let mid = sub(at(k, 0.0, 1.0), [x, 0.0, z]);
                // The foot of it's round.
                for (y0, r0, y1, r1) in [(-0.78f32, 0.0f32, -0.55, 0.52), (-0.55, 0.52, 0.0, 0.72), (0.0, 0.72, full, 0.72)] {
                    out.push(quad([at(k, foot + y0, r0), at(k + 1, foot + y0, r0), at(k + 1, foot + y1, r1), at(k, foot + y1, r1)], mid, color(c).unlit()));
                }
            }
            for j in 0..3u32 {
                let who = i as u32 * 7 + j;
                let up = (chance(who, 31) + now.t * (0.12 + 0.12 * chance(who, 32))).fract();
                let (bx, r) = (x + 0.8 * (chance(who, 33) - 0.5), 0.07 + 0.08 * chance(who, 34));
                let y = foot + up * (full - 0.2);
                out.push(quad([[bx - r, y, z - 0.76], [bx, y - r, z - 0.76], [bx + r, y, z - 0.76], [bx, y + r, z - 0.76]], [0.0, 0.0, -1.0], color(mix(c, WHITE, 0.55)).unlit()));
            }
        }
        let [x, half, foot, head, z] = SCREEN;
        let (on, ..) = now.there(45.0);
        for side in [-1.0f32, 1.0] {
            let (l, r) = (side * x - half, side * x + half);
            let m = if on > 0.05 { color(WHITE).unlit().shows(0, [0, 0, self.screen.w as u16, self.screen.h as u16], false) } else { color([4, 4, 8]) };
            out.push(quad([[l, foot, z - 0.02], [r, foot, z - 0.02], [r, head, z - 0.02], [l, head, z - 0.02]], [0.0, 0.0, -1.0], m));
        }
        out
    }

    // --- Who's in it -----------------------------------------------------------------------------------------------------------------------

    /// What's on the screens: whoever a mouse with a camera has found, as they are, near to.
    fn televise(&mut self, now: &Now, go: &Go) {
        let turn = (now.t * if now.shot == 0 { 10.0 } else { 16.0 }) as u32;
        if self.shown.as_ref().is_some_and(|(was, _)| *was == turn) || (matches!(now.shot, RUNWAY | DENNIS | DARK) || now.shot == TURN && now.there(40.0).0 < 0.5) && self.shown.is_some() {
            return;
        }
        let n = now.night;
        let over = go.over && now.shot == 6;
        let (w, h) = (self.screen.w, self.screen.h);
        let s = &mut self.screen;
        let wide = s.wide();
        let mut around = [[0.30, 0.24, 0.42]; 6];
        let mut lights = Mesh::new();
        let (m, cam) = if now.shot >= TURN && !over {
            let (m, way) = dennis_found(now);
            lights = stick([0.26, 0.86, -1.62], hand(&m.pose, 1), way, 1.0, YELLOW, 12);
            s.ground(Paint::Along((0.0, 0.0), (0.0, 480.0), &[(0.0, [150, 74, 20]), (0.6, GOLD), (1.0, [255, 206, 96])]));
            around = IN_GOLD;
            (m, Cam::new([0.20, 0.86, -1.66], [-0.05, 0.79, 0.0], 35.0, w, h))
        } else {
            let (c, far) = if over { ([255, 178, 60], [120, 50, 20]) } else { (mix(n.second, WHITE, 0.10), mix(n.stick, INK, 0.35)) };
            s.ground(Paint::Round((wide / 2.0, 190.0), 420.0, &[(0.0, mix(c, WHITE, 0.25)), (0.45, c), (1.0, far)]));
            let glow = |c: Rgb, k: f32| live::glow(c, k);
            (around[0], around[1], around[5], around[2]) = (glow(mix(n.second, WHITE, 0.35), 1.15), glow(mix(n.stick, WHITE, 0.15), 1.05), [0.86, 0.79, 0.86], [0.62, 0.54, 0.74]);
            if over {
                around = IN_GOLD;
            }
            (singing(now, over), Cam::new([0.30, 0.86, -1.72], [0.02, if now.shot == 1 { 0.775 } else { 0.83 }, 0.0], 33.0, w, h))
        };
        let back: Vec<Rgb> = s.pixels().as_chunks::<4>().0.iter().map(|p| [p[2], p[1], p[0]]).collect();
        let mut fr = Frame::of(w, h, back, vec![f32::MAX; w * h], vec![0; w * h]);
        let mut faces = dressed(close(&m, 7, match now.shot { _ if now.small => Level::Mid, 0 | TURN => Level::Hero, _ => Level::Face }));
        faces.extend(lights);
        if m.props.contains(&Prop::Boots) {
            faces.extend(jacket(&m.pose, if over { YELLOW } else { mix(n.stick, WHITE, 0.25) }, 7));
        }
        fr.draw(&flat(&faces, around, cam.basis().0), &cam, 0.0, &Ctx::default());
        if !now.small {
            fr.outline(0.5);
        }
        for (to, c) in s.pixels_mut().as_chunks_mut::<4>().0.iter_mut().zip(&fr.c) {
            *to = [c[2], c[1], c[0], 255];
        }
        if over && now.k > 0.45 {
            let words: Vec<_> = t::ITS_OVER.t().split_whitespace().map(|w| word(cast_for(w, &LOUD), w, 0.02)).collect();
            let cap = words.iter().map(|w| (wide - 28.0) / w.wide.max(0.1)).fold(72.0, f32::min);
            let tall = cap * (1.16 * words.len() as f32 + 0.24);
            s.fill(&Path::rect(0.0, 480.0 - tall, wide, tall), &Map::ID, INK);
            for (i, w) in words.iter().enumerate() {
                s.say(w, (wide / 2.0, 480.0 - tall + cap * (0.20 + 1.16 * i as f32)), cap, Set::Middle, YELLOW);
            }
        }
        // They've somebody waiting for his dad.
        if now.shot == 1 && !now.small {
            let text = if now.k < 0.5 { t::LOST_DAD.t() } else { t::LOST_YOU.t() };
            let lines: Vec<_> = even(text, 8, 3).iter().map(|l| word(cast_for(l, &LABEL), l, 0.02)).collect();
            let cap = lines.iter().map(|w| (wide - 24.0) / w.wide.max(0.1)).fold(if lines.len() > 2 { 42.0 } else { 52.0 }, f32::min);
            let tall = cap * (1.35 * lines.len() as f32 + 0.35);
            let come = smooth(span((now.k * 2.0).fract(), 0.02, 0.10));
            let top = 436.0 - tall;
            s.fill(&Path::rect(0.0, top, wide * come, tall), &Map::ID, INK);
            for (i, w) in lines.iter().enumerate().filter(|_| come > 0.95) {
                s.say(w, (wide / 2.0, top + cap * (0.45 + 1.35 * i as f32)), cap, Set::Middle, WHITE);
            }
        }
        self.shown = Some((turn, live::screen(s)));
    }

    /// Those on the stage: six who dance, Walt, and Dot on her crate; and the singer, while that's where she is.
    fn band(&self, now: &Now, l: &Lens, mark: Mark, moving: &mut Mesh, mice: &mut Vec<Mouse>) {
        if matches!(now.shot, RUNWAY | DENNIS | DARK) || (now.shot == TURN && now.k < 0.3) {
            return;
        }
        let z = FRONT + 1.6;
        if matches!(now.shot, 0 | 1 | 6) {
            // The big drum in front of the crate: its skin's the house's, with a drop on it.
            let skin = |r: f32, tip: f32, z: f32, c: Rgb| -> Mesh {
                const N: usize = 12;
                let at = |i: usize| { let (s, c) = (i as f32 / N as f32 * TAU).sin_cos(); [6.8 + r * s, DECK + 0.50 + r * c + if i.is_multiple_of(N) { tip } else { 0.0 }, z] };
                (0..N / 2).map(|i| quad([at(i), at(i + 1), at(N - i - 1), at(N - i)], [0.0, 0.0, -1.0], color(c).unlit())).collect()
            };
            let far = FRONT + 2.4 - 0.05 * now.cue.kick;
            let (on, ..) = now.there(20.0);
            for (r, tip, z, c) in [(0.52, 0.0, far, shade(mark.ink, 0.8)), (0.45, 0.0, far - 0.02, mark.paper), (0.19, 0.16, far - 0.04, mark.ink)] {
                moving.extend(skin(r, tip, z, shade(c, 0.9 * on)));
            }
            let mut m = singing(now, false);
            (m.pose.at, m.pose.facing) = ([0.0, DECK, z - 1.2], 0.0);
            let level = level_for(l, &m);
            moving.extend(dressed(close(&m, 3000, level)));
            moving.extend(stick(l.eye, hand(&m.pose, 1), [-0.2, 1.0, -0.1], 1.1, now.dyed(now.night.stick, YELLOW, 10.0), 5));
        }
        for i in 0..6u32 {
            let (row, side) = ((i / 2) as f32, if i % 2 == 0 { -1.0 } else { 1.0 });
            let mut d = Dancer::new(3100 + i, [side * (1.9 + 1.7 * row), DECK, z + 1.0 + 1.0 * row], 0.0);
            (d.late, d.heart, d.facing, d.scale) = (0.0, 1.0, 0.0, 1.05);
            // Each row's one picture behind the row in front of it.
            let mut m = d.moved(Move::Bob, now.b, now.t, Detail::Front);
            the_drop(&mut m.pose, now.b - row / 30.0 / now.beat.max(0.2));
            mice.push(m);
        }
        let mut w = walt([-6.8, DECK, z + 2.2], 0.1);
        w.props = vec![Prop::Bass];
        let w = w.moved(if now.stopped.is_some() { Move::Stand } else { Move::Bob }, now.b, now.t, Detail::Chorus);
        // His bass is pale: from here, amber's a yellow.
        let level = level_for(l, &w);
        moving.extend(close(&w, 3010, level).into_iter().map(|f| Face { mat: if f.mat.color == [222, 140, 40] { color([226, 214, 232]) } else { f.mat }, ..f }));
        let mut m = dot_([6.8, DECK + 0.8, z + 2.6], 0.0).moved(Move::Stand, now.b, now.t, Detail::Chorus);
        drumming(&mut m.pose, now);
        m.props.push(Prop::Baton);
        mice.push(m);
    }

    /// Those near enough to the lens to be somebody, and their sticks.
    fn fans(&self, now: &Now, l: &Lens, moving: &mut Mesh, mice: &mut Vec<Mouse>, near: &mut Vec<(V3, f32)>, glows: &mut Vec<(V3, f32, Rgb)>) {
        if now.small && now.shot != DENNIS {
            return;
        }
        // Beside the runway, those far enough off are as the rest of them are.
        const NEAR: f32 = 13.0;
        if now.shot == RUNWAY {
            moving.extend(self.crowd.iter().filter(|c| part(c.at) >= 2 && l.at(c.at)[2] > NEAR).flat_map(far_off));
        }
        let mut one = |who: u32, at: V3, facing: f32, far: f32| {
            let [x, y, z] = l.at(add(at, [0.0, 0.7, 0.0]));
            let m = l.k / z.max(0.1);
            if z < 0.4 || x < -m || x > l.w as f32 + m || y < -m || y > l.h as f32 + m {
                return;
            }
            let mut d = Dancer::new(who, at, facing);
            d.heart *= 0.8;
            let how = chance(who, 46);
            let how = if now.stopped.is_some() { Move::Bob } else if now.shot == 6 { Move::Pogo } else if how < 0.56 { Move::Bob } else if how < 0.76 { Move::Shuffle } else if how < 0.88 { Move::Popcorn } else { Move::Jump };
            let mut m = d.moved(how, now.b, now.t, if z < 4.6 || matches!(now.shot, RUNWAY | DENNIS | DARK) { Detail::Hero } else if z < 9.0 { Detail::Chorus } else { Detail::Front });
            let sway = ((now.b - d.late) * PI).sin();
            let q = &mut m.pose;
            // Up, and from side to side; the other one's up as well, or on its hip.
            let up = |s: f32| paw([0.30 + 0.09 * s, 0.93, -0.10], [1.0, -0.1, 0.0], FIST);
            let two = chance(who, 41) > 0.55;
            // It went out: down it comes.
            let down = if now.shot == DARK { smooth(span(now.into, 0.1 + 0.5 * chance(who, 43), 0.4)) } else { 0.0 };
            const HANGS: Paw = paw([0.24, 0.40, -0.20], DOWNISH, FIST);
            paws::arms_of(q, [if two { up(sway).toward(HANGS, down) } else { REST }, up(-sway).toward(HANGS, down)]);
            q.sway = 0.05 * sway;
            if now.stopped.is_some() {
                q.ears = 1.0;
            }
            for side in 0..=usize::from(two) {
                let side = 1 - side;
                let (h, way) = (hand(q, side), lerp3([-0.35 * sway * facing.cos(), 1.0, 0.1], [-0.3 * facing.sin(), -0.75, -0.5 * facing.cos()], down));
                let (on, turned, flash) = now.there(far);
                let c = shade(mix(mix(now.night.stick, YELLOW, turned), WHITE, flash), on.max(0.10));
                moving.extend(stick(l.eye, h, way, 1.0, c, if z < 3.4 { 12 } else if z < 6.0 { 6 } else { 4 }));
                if on > 0.1 {
                    glows.push((add(h, mul(live::unit(way), 0.27)), 0.55, shade(c, 0.6)));
                }
            }
            near.push((on(q, true, [0.0, 0.82, -0.03]), 0.24));
            near.push((on(q, false, [0.0, 0.42, 0.0]), 0.29));
            // Those right in front, all the way round.
            if now.shot == 0 || matches!(now.shot, 1 | 6) && z < 5.0 {
                near.push((on(q, false, [0.0, 0.62, 0.0]), 0.23));
                near.extend([-0.15f32, 0.15].map(|x| (on(q, true, [x, 1.0, 0.0]), 0.13)));
                for side in 0..2 {
                    let (from, to) = (on(q, false, [if side == 0 { 0.26 } else { -0.26 }, 0.58, 0.0]), hand(q, side));
                    near.extend([0.2f32, 0.6, 1.0].map(|k| (lerp3(from, to, k), 0.10)));
                }
            }
            // Right beside him they're as near as he is.
            if matches!(now.shot, 0 | 1 | 6) {
                moving.extend(back_of(&m.pose, l.eye, who as u16, if z < 3.6 { 18 } else if z < 5.6 { 12 } else { 8 }, now.shot == 0));
            } else if (who == 4060 || who == 4061 && now.shot == DARK) && !now.small {
                m.detail = Detail::Face;
                moving.extend(close(&m, who as u16, Level::Face));
            } else {
                mice.push(m);
            }
        };
        match now.shot {
            0 if now.k < 0.75 => {
                // The last row there is.
                for i in 0..15u32 {
                    let a = (i as f32 - 7.5 + 0.3 * (chance(i, 42) - 0.5)) * 0.0118;
                    let r = UPPER[2] - 0.5 + 1.1 * (i % 2) as f32;
                    one(4000 + i, [r * a.sin(), UPPER[3] - 0.6 + 0.6 * (i % 2) as f32, -r * a.cos()], PI, 100.0);
                }
                // The wall they've got behind them.
                for i in 0..8 {
                    let p = |i: usize, r: f32, y: f32| { let (s, c) = ((i as f32 - 4.0) * 0.028).sin_cos(); [r * s, y, -r * c] };
                    let (r, y) = (UPPER[2] + 0.75, UPPER[3] + 0.42);
                    moving.push(quad([p(i, r, y - 6.0), p(i + 1, r, y - 6.0), p(i + 1, r, y), p(i, r, y)], [0.0, 0.0, -1.0], color([20, 16, 34]).unlit()));
                    moving.push(quad([p(i, r, y), p(i + 1, r, y), p(i + 1, r - 0.10, y + 0.02), p(i, r - 0.10, y + 0.02)], [0.0, 1.0, 0.0], color(shade(mix(now.night.second, now.night.stick, 0.3), 0.8)).unlit()));
                }
            }
            1 | 6 => {
                self.crowd.iter().enumerate().filter(|(_, c)| part(c.at) == 3 && c.at[2] > -5.6).for_each(|(i, c)| one(4100 + i as u32, c.at, PI, c.far));
                // Those right in front of us are where they don't hide anybody's face.
                for (i, (x, z)) in [(-1.16f32, -7.6f32), (1.22, -7.3), (-0.42, -6.3), (0.60, -6.0), (-1.75, -6.0), (1.80, -5.9)].into_iter().enumerate() {
                    one(4090 + i as u32, [x, if i > 1 { -0.10 } else { 0.0 }, z], PI, 26.0);
                }
            }
            RUNWAY => {
                for (i, c) in self.crowd.iter().enumerate().filter(|(_, c)| part(c.at) >= 2 && l.at(c.at)[2] <= NEAR) {
                    one(4100 + i as u32, c.at, (c.at[0]).atan2(c.at[2] - singer_at(now.k)[2]), c.far);
                }
            }
            DENNIS | DARK | TURN if now.shot != TURN || now.k < 0.35 => {
                // Those behind him; and when his is the only light there is, they look.
                for (i, (x, z)) in [(5.62f32, 15.05f32), (6.35, 14.75), (5.35, 14.15), (5.98, 13.85), (6.75, 13.75), (7.15, 14.9), (6.45, 13.05), (5.5, 13.35), (7.9, 13.9), (7.4, 13.1)].into_iter().enumerate().filter(|(i, _)| now.shot == DARK || !matches!(i, 2 | 3)) {
                    let at = [x, 0.0, z];
                    let looks = if now.shot == DARK { smooth(span(now.k, 0.10 + 0.03 * i as f32, 0.08)) } else { 0.0 };
                    one(4060 + i as u32, at, lerp(PI + 0.2, toward(at, HIS) + if x > HIS[0] && z > HIS[2] { TAU } else { 0.0 }, looks), (x - HIS[0]).hypot(z - HIS[2]));
                }
            }
            _ => {}
        }
    }

    /// Dennis and the singer, near to; and the light there is by his stick, if it's all there is.
    #[allow(clippy::too_many_arguments)]
    fn actors(&self, now: &Now, l: &Lens, moving: &mut Mesh, near: &mut Vec<(V3, f32)>, glows: &mut Vec<(V3, f32, Rgb)>, before: &mut Option<(Squeak, f32)>, touch: &mut Option<V3>) -> Option<Spot> {
        match now.shot {
            RUNWAY => {
                let mut m = singing(now, false);
                walking(&mut m.pose, now);
                (m.pose.at, m.pose.facing) = (singer_at(now.k), 0.0);
                let h = hand(&m.pose, 1);
                moving.extend(dressed(close(&m, 3000, if now.small { level_for(l, &m) } else { Level::Face })));
                moving.extend(jacket(&m.pose, mix(now.night.stick, WHITE, 0.22 * self.felt(now.at, 0.0)), 3000));
                glows.push((on_back(&m.pose), 0.5, now.night.stick));
                moving.extend(stick(l.eye, h, [-0.25, 1.0, 0.0], 1.1, now.night.stick, 8));
                glows.push((add(h, [-0.06, 0.28, 0.0]), 0.6, now.night.stick));
                near.push((add(m.pose.at, [0.0, 0.94, 0.0]), 0.28));
                near.push((add(m.pose.at, [0.0, 0.45, 0.0]), 0.30));
                None
            }
            DENNIS | DARK | TURN => {
                let (m, way) = dennis(now);
                let h = hand(&m.pose, 1);
                let flame = add(h, mul(live::unit(way), 0.27));
                if now.shot != TURN || now.k < 0.35 {
                    moving.extend(close(&m, 3001, if now.small || now.shot == TURN { level_for(l, &m) } else { Level::Face }));
                    moving.extend(stick(l.eye, h, way, 1.0, YELLOW, 16));
                    // Behind him, what there is of it's what gets round him.
                    let hid = smooth(span(l.at(flame)[2] - l.at(add(m.pose.at, [0.0, 0.7, 0.0]))[2], 0.0, 0.14));
                    *before = (hid > 0.01).then_some((m.pose, hid));
                    let c = if now.shot == DARK { mix(YELLOW, GOLD, 0.45) } else { YELLOW };
                    glows.push((flame, lerp(if now.shot == DARK { 0.8 } else { 0.7 }, 1.25, hid), c));
                    if now.shot == DARK && hid > 0.5 {
                        glows.push((flame, 0.8, c));
                    }
                    near.push((add(m.pose.at, [0.0, 0.8, 0.0]), 0.25));
                    near.push((add(m.pose.at, [0.0, 0.4, 0.0]), 0.28));
                }
                if let Some((m, way, touched)) = singer_down(now, flame) {
                    let mut hers = dressed(close(&m, 3002, if now.small || now.shot == TURN { level_for(l, &m) } else { Level::Face }));
                    hers.extend(jacket(&m.pose, mix(shade(mix(now.night.stick, WHITE, 0.25), lerp(0.10, 1.0, now.power)), YELLOW, touched), 3002));
                    if now.shot == DARK {
                        // Nobody sees her till he's stopped hiding it.
                        let seen = smooth(span(now.k, 0.38, 0.12)).max(now.power);
                        hers.iter_mut().filter(|f| f.mat.lit).for_each(|f| f.mat.color = shade(f.mat.color, seen));
                        eyes_lit(&mut hers, seen);
                    }
                    moving.extend(hers);
                    let h = hand(&m.pose, 0);
                    let c = mix(mix(shade(now.night.stick, lerp(0.16, 1.0, now.power)), YELLOW, touched), WHITE, hop(touched) * 0.8);
                    moving.extend(stick(l.eye, h, way, 1.0, c, 16));
                    if now.shot == DARK && touched > 0.0 {
                        *touch = Some(add(h, mul(live::unit(way), 0.40)));
                    }
                    if touched > 0.0 {
                        glows.push((add(h, mul(live::unit(way), 0.27)), 0.8 * touched, mix(YELLOW, GOLD, 0.45)));
                    }
                }
                (now.shot == DARK).then(|| Spot { at: add(flame, [-0.10, 0.16, 0.10]), way: [0.0, -1.0, 0.0], rgb: live::glow(mix(YELLOW, GOLD, 0.18), 2.0), reach: 8.0, edge: -1.1, full: -1.0, fall: 2.0 })
            }
            _ => None,
        }
    }
}

/// Which lot one of the crowd's in, by where they stand: the hole's; most of them; along the runway; and in front of the lens that's in the crowd.
fn part(at: V3) -> usize {
    let [x, _, z] = at;
    if (4.0..11.0).contains(&x) && (12.4..23.4).contains(&z) {
        0
    } else if (-10.6..-1.5).contains(&z) && x.abs() < 1.6 + (z + 10.0).max(0.0) * 0.60 {
        3
    } else if (-8.0..8.0).contains(&x) && (2.5..13.0).contains(&z) {
        2
    } else {
        1
    }
}

/// How high it's got, straight up, `k` of the way through that shot.
fn climbed(k: f32) -> f32 {
    8.5 * 22.0f32.powf(smooth(span(k, 0.0, 0.86)))
}

/// How far the yellow's got by then: as far as fills a third of the picture, whatever that is; and then all of it.
fn spread(k: f32) -> f32 {
    let k = k.clamp(0.0, 1.0);
    0.8 + climbed(k) * 0.26 * smooth(span(k, -0.05, 0.22)) + 96.0 * smooth(span(k, 0.56, 0.36))
}

/// Where the singer's got to along the runway.
fn singer_at(k: f32) -> V3 {
    [0.0, DECK, lerp(16.0, 10.5, k)]
}

// --- A camera's picture, a point at a time ---------------------------------------------------------------------------------------------------

/// What a camera makes of a place on a stage, in its pixels.
#[derive(Clone, Copy)]
struct Lens {
    eye: V3,
    r: V3,
    u: V3,
    f: V3,
    k: f32,
    mid: P,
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

    /// Somebody who stands as `q` does, as what's behind them has them: a head, two ears and a body, `big` times as big.
    fn shape(&self, s: &Stage, q: &Squeak, big: f32) -> Path {
        let mut out = Path::default();
        // Laid back, they're lower and further apart.
        let e = q.ears.clamp(-1.0, 1.0);
        let (x, y) = (0.16 - 0.025 * e.min(0.0), 0.985 + if e < 0.0 { 0.055 * e } else { 0.03 * e });
        for (head, p, r) in [(false, [0.0, 0.40, 0.0], 0.26), (true, [0.0, 0.78, -0.03], 0.19), (true, [x, y - 0.02, 0.01], 0.105), (true, [-x, y - 0.02, 0.01], 0.105)] {
            let [x, y, z] = self.at(on(q, head, p));
            if z > 0.3 {
                out = out.and(Path::circle((x / s.k, y / s.k), big * r * q.scale * self.k / z / s.k));
            }
        }
        out
    }

    /// A strip of `n` pieces of something flat, end to end, `two` its low and its high corner at the end of each, `c` what color each is: as many
    /// as are of one color, and all in front of us, are drawn as one.
    fn strip(&self, s: &mut Stage, n: usize, two: impl Fn(usize) -> (V3, V3), c: impl Fn(usize) -> Rgb) {
        let ends: Vec<_> = (0..=n).map(|i| { let (a, b) = two(i); (a, b, self.at(a), self.at(b)) }).collect();
        let mut run: Vec<P> = Vec::with_capacity(n * 2 + 2);
        let mut i = 0;
        while i < n {
            let of = c(i);
            let ((a, d, sa, sd), (b, e, ..)) = (&ends[i], &ends[i + 1]);
            let fine = |j: usize| ends.get(j).is_some_and(|(_, _, a, b)| a[2] > 0.5 && b[2] > 0.5);
            let ahead = |j: usize| { let ((a, d, ..), (b, ..)) = (&ends[j], &ends[j + 1]); dot(cross(sub(*b, *a), sub(*d, *a)), sub(self.eye, *a)) >= 0.0 };
            if !ahead(i) {
                i += 1;
                continue;
            }
            if !(fine(i) && fine(i + 1)) {
                self.sheet(s, [*a, *b, *e, *d], of);
                i += 1;
                continue;
            }
            let on = |p: &V3| (p[0] / s.k, p[1] / s.k);
            let from = i;
            run.clear();
            run.push(on(sa));
            let mut high = vec![on(sd)];
            while i < n && fine(i + 1) && ahead(i) && (i == from || c(i) == of) {
                i += 1;
                run.push(on(&ends[i].2));
                high.push(on(&ends[i].3));
            }
            run.extend(high.into_iter().rev());
            s.fill(&Path::of(std::mem::take(&mut run)), &Map::ID, of);
        }
    }

    /// Four corners of something flat, all one color, if it's all in front of us.
    fn sheet(&self, s: &mut Stage, four: [V3; 4], c: Rgb) {
        // Seen from behind, it isn't.
        if dot(cross(sub(four[1], four[0]), sub(four[3], four[0])), sub(self.eye, four[0])) < 0.0 {
            return;
        }
        // What's nearer than half a metre's cut off there.
        let mut run: Vec<P> = Vec::with_capacity(6);
        let z = four.map(|p| dot(sub(p, self.eye), self.f));
        for i in 0..4 {
            let j = (i + 1) % 4;
            let show = |p: V3| { let [x, y, _] = self.at(p); (x / s.k, y / s.k) };
            if z[i] > 0.5 {
                run.push(show(four[i]));
            }
            if (z[i] > 0.5) != (z[j] > 0.5) {
                run.push(show(lerp3(four[i], four[j], (0.501 - z[i]) / (z[j] - z[i]))));
            }
        }
        if run.len() > 2 {
            s.fill(&Path::of(run), &Map::ID, c);
        }
    }
}

/// A color as light, `k` of it: blue first, as a picture has it.
#[inline(always)]
fn tint(c: Rgb, k: f32) -> [u16; 4] {
    tint_of(c.map(f32::from), k)
}

#[inline(always)]
fn tint_of(c: [f32; 3], k: f32) -> [u16; 4] {
    let k = k.max(0.0);
    let of = |v: f32| (v * k).min(511.0) as u16;
    [of(c[2]), of(c[1]), of(c[0]), 0]
}

/// A point of light: as much of it on each of the four pixels round it as it's near them, so that what moves less than a pixel still moves.
#[inline(always)]
fn speck(px: &mut [[u8; 4]], l: &Lens, x: f32, y: f32, c: [u16; 4]) {
    let (x, y) = (x - 0.5, y - 0.5);
    if !(x >= 0.0 && y >= 0.0 && x < (l.w - 1) as f32 && y < (l.h - 1) as f32) {
        return;
    }
    let (ix, iy) = (x as usize, y as usize);
    let (fx, fy) = (((x - ix as f32) * 16.0) as u32, ((y - iy as f32) * 16.0) as u32);
    let at = iy * l.w + ix;
    for (at, k) in [(at, (16 - fx) * (16 - fy)), (at + 1, fx * (16 - fy)), (at + l.w, (16 - fx) * fy), (at + l.w + 1, fx * fy)] {
        if let Some(p) = px.get_mut(at) {
            for i in 0..4 {
                p[i] = p[i].saturating_add(((u32::from(c[i]) * k) >> 8).min(255) as u8);
            }
        }
    }
}

/// A point of light that's `r` across and soft, as one is that a lens isn't sharp on.
fn blur(px: &mut [[u8; 4]], l: &Lens, x: f32, y: f32, r: f32, c: [u16; 4]) {
    let (x0, x1) = ((x - r).max(0.0) as usize, ((x + r + 1.0).max(0.0) as usize).min(l.w));
    let (y0, y1) = ((y - r).max(0.0) as usize, ((y + r + 1.0).max(0.0) as usize).min(l.h));
    for yy in y0..y1 {
        for xx in x0..x1 {
            let (dx, dy) = (xx as f32 + 0.5 - x, yy as f32 + 0.5 - y);
            let k = (1.0 - (dx * dx + dy * dy) / (r * r)).max(0.0);
            let k = (k * 256.0) as u32;
            if k > 0 && let Some(p) = px.get_mut(yy * l.w + xx) {
                for i in 0..4 {
                    p[i] = p[i].saturating_add(((u32::from(c[i]) * k) >> 8).min(255) as u8);
                }
            }
        }
    }
}

/// A light `r` across, all of one color, that there are thousands of on a picture: worked out once, for each quarter of a pixel it could be past
/// a whole one.
struct Dab([[[u8; 4]; 36]; 16]);

impl Dab {
    fn of(r: f32, c: Rgb) -> Dab {
        Dab(std::array::from_fn(|phase| std::array::from_fn(|i| {
            let (x, y) = ((i % 6) as f32 - 2.0 - (phase % 4) as f32 / 4.0, (i / 6) as f32 - 2.0 - (phase / 4) as f32 / 4.0);
            let d = x.hypot(y);
            let [r_, g, b] = mix(c, WHITE, (1.0 - d / r).max(0.0) * 0.6);
            [b, g, r_, ((r + 0.5 - d).clamp(0.0, 1.0) * 255.0) as u8]
        })))
    }

    /// `k` of it, at (`x`, `y`).
    #[inline(always)]
    fn put(&self, px: &mut [[u8; 4]], l: &Lens, x: f32, y: f32, k: f32) {
        let (x, y) = (x - 0.375, y - 0.375);
        if !(x >= 2.0 && y >= 2.0 && x < l.w as f32 - 4.0 && y < l.h as f32 - 4.0) {
            return;
        }
        let (ix, iy) = (x as usize, y as usize);
        let phase = ((x - ix as f32) * 4.0) as usize % 4 + ((y - iy as f32) * 4.0) as usize % 4 * 4;
        let k = (k.clamp(0.0, 1.0) * 257.0) as i32;
        for (row, of) in self.0[phase].as_chunks::<6>().0.iter().enumerate() {
            let from = (iy + row - 2) * l.w + ix - 2;
            let Some(to) = px.get_mut(from..from + 6) else { return };
            for (p, d) in to.iter_mut().zip(of) {
                let a = (i32::from(d[3]) * k) >> 8;
                for i in 0..3 {
                    p[i] = (i32::from(p[i]) + (((i32::from(d[i]) - i32::from(p[i])) * a) >> 8)) as u8;
                }
            }
        }
    }
}

/// The same, `r` across: a point, till it's more than one.
fn ball(px: &mut [[u8; 4]], l: &Lens, x: f32, y: f32, r: f32, c: Rgb, k: f32) {
    if r < 0.8 {
        speck(px, l, x, y, tint(c, k));
        return;
    }
    let (x0, x1) = ((x - r - 1.0).max(0.0) as usize, ((x + r + 2.0).max(0.0) as usize).min(l.w));
    let (y0, y1) = ((y - r - 1.0).max(0.0) as usize, ((y + r + 2.0).max(0.0) as usize).min(l.h));
    for yy in y0..y1 {
        for xx in x0..x1 {
            let d = (xx as f32 + 0.5 - x).hypot(yy as f32 + 0.5 - y);
            let a = (r + 0.5 - d).clamp(0.0, 1.0);
            if a > 0.0 && let Some(p) = px.get_mut(yy * l.w + xx) {
                let c = shade(mix(c, WHITE, (1.0 - d / r).max(0.0) * 0.6), k.clamp(0.5, 1.2));
                let a = (a * 256.0) as i32;
                for (p, c) in p.iter_mut().zip([c[2], c[1], c[0]]) {
                    *p = (i32::from(*p) + (i32::from(c) - i32::from(*p)) * a / 256) as u8;
                }
            }
        }
    }
}

/// It's raining: what of it's near the lens, each drop as long as it falls in a picture's time, in the light there is where it is.
fn rain(s: &mut Stage, l: &Lens, now: &Now, flame: Option<V3>) {
    let (many, long) = if now.small { (40, 0.5) } else { (420, 0.34) };
    let (c, gold) = (mix(now.night.second, WHITE, 0.4), mix(YELLOW, WHITE, 0.2));
    let fore = live::unit([l.f[0], 0.0, l.f[2]]);
    let side = [fore[2], 0.0, -fore[0]];
    let on = if now.ring.is_some() { 1.0 } else { now.power };
    let px = s.pixels_mut().as_chunks_mut::<4>().0;
    for i in 0..many {
        let far = 1.6 + 9.0 * chance(i, 61);
        let across = (chance(i, 62) - 0.5) * far * 1.3;
        let up = 4.6 - ((chance(i, 63) + now.t * (1.5 + 0.4 * chance(i, 64))).fract()) * 5.6;
        let foot = add([l.eye[0], 0.0, l.eye[2]], add(mul(fore, far), mul(side, across)));
        let at = add(foot, [0.0, up, 0.0]);
        // By his stick, if that's all there is.
        let near = if now.shot == DARK { flame.map_or(0.0, |f| { let d = sub(at, f); 1.0 / (1.0 + 2.5 * dot(d, d)) }) } else { 0.0 };
        let k = 0.26 * on + 0.9 * near;
        if k < 0.03 {
            continue;
        }
        let c = if now.ring.is_some() { gold } else { mix(c, gold, (near * 4.0).min(1.0)) };
        let ([x0, y0, z], [x1, y1, _]) = (l.at(at), l.at(add(at, [0.03, long, 0.0])));
        if z < 1.0 {
            continue;
        }
        let steps = (y0 - y1).abs().clamp(1.0, 60.0) as usize;
        for j in 0..steps {
            let u = j as f32 / steps as f32;
            speck(px, l, lerp(x0, x1, u), lerp(y0, y1, u), tint(c, k * (1.0 - u)));
        }
    }
}

/// What's bright on a picture, bled into what's round it.
fn bloom(s: &mut Stage, much: f32) {
    const EACH: usize = 8;
    if s.small() {
        return;
    }
    let (w, h, k) = (s.w, s.h, s.k);
    let mut spots: Vec<(P, [f32; 3])> = Vec::with_capacity(w * h / EACH / EACH);
    let px = s.pixels().as_chunks::<4>().0;
    for by in 0..h / EACH {
        for bx in 0..w / EACH {
            // A quarter of its pixels say what it's like.
            let mut sum = [0u32; 4];
            for y in (0..EACH).step_by(2) {
                for p in px[(by * EACH + y) * w + bx * EACH..][..EACH].iter().step_by(2) {
                    for i in 0..4 {
                        sum[i] += u32::from(p[i]) * u32::from(p[i]);
                    }
                }
            }
            let c = [sum[2], sum[1], sum[0]].map(|v| v as f32 / (EACH * EACH / 4) as f32 / 65025.0);
            if c[0] + c[1] + c[2] > 0.02 {
                spots.push((((bx as f32 + 0.5) * EACH as f32 / k, (by as f32 + 0.5) * EACH as f32 / k), c.map(|v| v * much)));
            }
        }
    }
    for (p, c) in spots {
        s.glow.spot(p, 7.0, c);
    }
    s.glow.blur(18.0);
}

// --- What's built, once ------------------------------------------------------------------------------------------------------------------------

impl Runway {
    /// Whether (`x`, `z`) is under it, or nearer it than `near`.
    fn under(&self, x: f32, z: f32, near: f32) -> bool {
        self.top.iter().any(|f| {
            let (z0, z1) = (f[0].1.min(f[2].1), f[0].1.max(f[2].1));
            z > z0 - near && z < z1 + near && x > f[0].0.min(f[3].0) - near && x < f[1].0.max(f[2].0) + near
        })
    }
}

/// The runway: the "p", lying on the ground with its top toward the stage.
fn runway() -> Runway {
    let path = Path { runs: logo().letters[0].runs.iter().map(|run| run.iter().map(|(x, y)| (CORNER.0 + x * LETTER, CORNER.1 - y * LETTER)).collect()).collect() };
    let top = filled(&path, 44);
    let mut edges = Vec::new();
    for run in &path.runs {
        for i in 0..run.len() {
            let (a, b) = (run[i], run[(i + 1) % run.len()]);
            let (dx, dz) = (b.0 - a.0, b.1 - a.1);
            let long = dx.hypot(dz);
            // In short pieces, for the light to run along.
            let n = (long / 1.2).ceil().clamp(1.0, 60.0) as usize;
            let at = |i: usize| (a.0 + dx * i as f32 / n as f32, a.1 + dz * i as f32 / n as f32);
            if long > 1e-3 {
                edges.extend((0..n).map(|i| (at(i), at(i + 1), (dz / long, -dx / long))));
            }
        }
    }
    // Out's the side that isn't it.
    let inside = |x: f32, z: f32| {
        let mut odd = false;
        for run in &path.runs {
            for i in 0..run.len() {
                let (a, b) = (run[i], run[(i + 1) % run.len()]);
                odd ^= (a.1 > z) != (b.1 > z) && x < a.0 + (b.0 - a.0) * (z - a.1) / (b.1 - a.1);
            }
        }
        odd
    };
    for (a, b, way) in &mut edges {
        if inside((a.0 + b.0) / 2.0 + way.0 * 0.05, (a.1 + b.1) / 2.0 + way.1 * 0.05) {
            *way = (-way.0, -way.1);
        }
    }
    Runway { top, edges }
}

/// `path` cut into bands across, and each band into what's inside it: fours, their tops and feet level. A band ends wherever an edge is level.
fn filled(path: &Path, bands: usize) -> Vec<[P; 4]> {
    let [_, top, _, low] = path.bounds();
    let tall = low - top;
    if !(tall > 1e-4 && tall < 1e6) {
        return Vec::new();
    }
    let edges = || path.runs.iter().flat_map(|run| (0..run.len()).map(move |i| (run[i], run[(i + 1) % run.len()])));
    let level: Vec<f32> = edges().filter(|(a, b)| (a.1 - b.1).abs() < tall * 1e-3 && (a.0 - b.0).abs() > tall * 0.02).map(|(a, _)| a.1).collect();
    // One near a level edge gives way to it.
    let mut cuts: Vec<f32> = (0..=bands).map(|i| top + tall * i as f32 / bands as f32).filter(|c| level.iter().all(|l| (c - l).abs() > tall * 0.012)).collect();
    cuts.extend(level);
    cuts.sort_by(f32::total_cmp);
    cuts.dedup_by(|a, b| (*a - *b).abs() < tall * 1e-3);
    let across = |y: f32| -> Vec<f32> {
        let mut xs: Vec<f32> = edges().filter(|(a, b)| (a.1 > y) != (b.1 > y)).map(|(a, b)| a.0 + (b.0 - a.0) * (y - a.1) / (b.1 - a.1)).collect();
        xs.sort_by(f32::total_cmp);
        xs
    };
    let mut out = Vec::new();
    for two in cuts.windows(2) {
        let (y0, y1) = (two[0], two[1]);
        let e = (y1 - y0) * 0.01;
        let (mut a, mut b) = (across(y0 + e), across(y1 - e));
        if a.len() != b.len() {
            a = across((y0 + y1) / 2.0);
            b = a.clone();
        }
        for (a, b) in a.as_chunks::<2>().0.iter().zip(b.as_chunks::<2>().0) {
            out.push([(a[0], y0), (a[1], y0), (b[1], y1), (b[0], y1)]);
        }
    }
    out
}

/// The ground everybody stands on.
fn ground() -> Mesh {
    let mut out = Mesh::new();
    const N: usize = 40;
    let p = |i: usize, r: f32| { let (s, c) = (i as f32 / N as f32 * TAU).sin_cos(); [r * s, 0.0, r * c] };
    for i in 0..N {
        for (a, b) in [(0.0, 12.0), (12.0, 24.0), (24.0, 37.6)] {
            out.push(quad([p(i, a), p(i + 1, a), p(i + 1, b), p(i, b)], [0.0, 1.0, 0.0], color([38, 34, 54])));
        }
    }
    out
}

/// What's lit by lamps: the runway, the stage, the screens' frames and the rig.
fn standing(r: &Runway) -> Mesh {
    let mut out = Mesh::new();
    let deck = color([176, 166, 192]);
    for four in &r.top {
        out.push(quad(four.map(|(x, z)| [x, DECK, z]), [0.0, 1.0, 0.0], deck));
    }
    for (a, b, way) in &r.edges {
        out.push(quad([[a.0, 0.0, a.1], [b.0, 0.0, b.1], [b.0, DECK, b.1], [a.0, DECK, a.1]], [way.0, 0.0, way.1], color([122, 102, 116])));
    }
    // The stage's front is a fat round lip.
    out.extend(slab([-WIDE, 0.0, FRONT + 0.3], [WIDE, DECK, BACK], color([236, 230, 246])));
    const LIP: usize = 6;
    for i in 0..LIP {
        let at = |i: usize| { let (s, c) = (i as f32 / LIP as f32 * PI).sin_cos(); (FRONT + 0.3 - 0.55 * s, DECK - 0.45 + 0.48 * c) };
        let ((z0, y0), (z1, y1)) = (at(i), at(i + 1));
        for side in 0..6 {
            let (x0, x1) = (-WIDE + side as f32 * WIDE / 3.0, -WIDE + (side + 1) as f32 * WIDE / 3.0);
            // The runway joins it in the middle.
            if x1 > -3.6 + 0.01 && (-6.0..15.3).contains(&x0) && x1 <= 6.01 && i < 2 {
                continue;
            }
            out.push(quad([[x0, y0, z0], [x1, y0, z0], [x1, y1, z1], [x0, y1, z1]], [0.0, y0 + y1 - 2.0 * (DECK - 0.45), z0 + z1 - 2.0 * (FRONT + 0.3)], color([255, 150, 200])));
        }
    }
    let [x, half, foot, head, z] = SCREEN;
    for side in [-1.0f32, 1.0] {
        let (l, r) = (side * x - half, side * x + half);
        out.extend(slab([l - 0.35, foot - 0.35, z], [r + 0.35, head + 0.35, z + 1.2], color([58, 48, 80])));
        for leg in [l + 0.8, r - 0.8] {
            out.extend(slab([leg - 0.3, 0.0, z + 0.2], [leg + 0.3, foot, z + 0.8], color([58, 48, 80])));
        }
        out.extend(slab([l - 0.35, head + 0.35, z], [r + 0.35, head + 0.53, z + 1.2], color([190, 170, 220])));
    }
    // The rack the tubes stand in, the glass over the water, and what the lamps hang from.
    let [z, foot, tall] = TUBES;
    for y in [foot + 0.6, foot + tall - 0.7] {
        out.extend(slab([-9.4, y, z + 0.5], [9.4, y + 0.34, z + 1.0], color([150, 134, 190])));
    }
    for x in [-9.4f32, 9.4] {
        out.extend(slab([x - 0.2, DECK, z + 0.4], [x + 0.2, foot + tall + 0.5, z + 1.1], color([150, 134, 190])));
    }
    for i in 0..8 {
        let x = (i as f32 - 3.5) * 2.25;
        const N: usize = 6;
        let at = |k: usize, y: f32| { let (s, c) = ((k as f32 / N as f32 - 0.5) * PI).sin_cos(); [x + 0.74 * s, y, z + 0.06 - 0.74 * c] };
        for k in 0..N {
            let c = if k == 1 { [214, 220, 255] } else { [70, 58, 112] };
            let mid = sub(at(k, 0.0), [x, 0.0, z]);
            out.push(quad([at(k, foot), at(k + 1, foot), at(k + 1, foot + tall), at(k, foot + tall)], mid, color(c)));
        }
        out.extend(live::drum([x, foot + tall, z], 0.86, 0.22, 10, color([214, 220, 255]), color([30, 24, 54])));
    }
    for y in [23.8f32, 25.0] {
        out.extend(rod([-10.2, y, 37.6], [10.2, y, 37.6], 0.10, color([170, 160, 200])));
    }
    for i in 0..17 {
        let x = -10.0 + i as f32 * 1.25;
        let (a, b) = if i % 2 == 0 { (23.8, 25.0) } else { (25.0, 23.8) };
        out.extend(rod([x, a, 37.6], [x + 1.25, b, 37.6], 0.06, color([150, 140, 184])));
    }
    // The drums, on a crate.
    out.extend(slab([5.7, DECK, FRONT + 3.0], [7.9, DECK + 0.8, FRONT + 5.2], color([150, 134, 190])));
    for (x, r) in [(6.42f32, 0.26f32), (7.18, 0.30)] {
        out.extend(live::drum([x, DECK + 0.8, FRONT + 3.5], r, 0.26, 10, color([236, 226, 244]), color([250, 248, 252])));
    }
    out
}

/// One of the crowd from far off: all there is to see is a round back and two ears.
fn far_off(c: &Seat) -> Mesh {
    let mut out = Mesh::with_capacity(7);
    let fur = lit([150, 142, 150], 0.5 * (c.die - 0.5));
    let s = 0.9 + 0.2 * c.die;
    let (si, co) = ((c.die - 0.5) * 0.9).sin_cos();
    let at = |x: f32, y: f32, z: f32| add(c.at, [(x * co - z * si) * s, y * s, (x * si + z * co) * s]);
    let ring = |y: f32, r: f32| [at(r, y, 0.0), at(0.0, y, r), at(-r, y, 0.0), at(0.0, y, -r)];
    let (foot, top) = (ring(0.05, 0.30), ring(0.96, 0.15));
    for i in 0..4 {
        let j = (i + 1) % 4;
        let way = sub(mul(add(foot[i], foot[j]), 0.5), at(0.0, 0.0, 0.0));
        out.push(quad([foot[i], foot[j], top[j], top[i]], way, color(fur)));
    }
    out.push(quad(top, [0.0, 1.0, 0.0], color(lit(fur, 0.15))));
    // Seen from over them, whichever way that is.
    for x in [-0.17f32, 0.17] {
        let mut f = quad([at(x, 0.84, 0.0), at(x + 0.12, 0.98, 0.0), at(x, 1.12, 0.0), at(x - 0.12, 0.98, 0.0)], [0.0, 0.0, 1.0], color(shade(mix(fur, [230, 170, 186], 0.25), 0.62)));
        f.n = [0.0, 1.0, 0.0];
        out.push(f);
    }
    out
}

/// `text`, with whatever in it has no spaces for longer than two lines of `least` letters parted into about as many: Japanese has none.
fn parted(text: &str, least: usize) -> String {
    let part = |w: &str| {
        let letters: Vec<char> = w.chars().collect();
        let whole = if letters.iter().any(|c| *c as u32 > 0x24f) { least + 2 } else { 24 };
        let each = letters.len().div_ceil(letters.len().div_ceil(whole).max(1)).max(1);
        letters.chunks(each).map(|c| c.iter().collect::<String>()).collect::<Vec<_>>().join(" ")
    };
    text.split_whitespace().map(part).collect::<Vec<_>>().join(" ")
}

/// `text` on as many lines as it takes, `most` at the most, of as near the same length as its words let them be: `least` letters at least.
fn even(text: &str, least: usize, most: usize) -> Vec<String> {
    let text = &parted(text, least);
    let long = text.chars().count();
    let wide = (least.max(long / most.max(1))..=long).find(|w| live::split(text, *w, most + 2).len() <= most);
    live::split(text, wide.unwrap_or(least), most)
}

/// Whose song it is, in letters three times as tall as anybody, stood on the tubes.
fn name(text: &str) -> Mesh {
    let mut out = Mesh::new();
    let text = text.to_uppercase();
    let lines = even(&text, 14, 3);
    let tall = [3.6f32, 2.5, 1.75][lines.len().clamp(1, 3) - 1];
    let foot = TUBES[1] + TUBES[2] + 0.7;
    let (front, back) = (TUBES[0] - 0.5, TUBES[0] + 0.4);
    for (i, line) in lines.iter().enumerate() {
        let w = word(cast_for(line, &LOUD), line, 0.04);
        let cap = tall.min(18.4 / w.wide.max(0.1));
        let y = foot + (lines.len() - 1 - i) as f32 * tall * 1.18;
        for l in &w.letters {
            let place = |(x, down): P, z: f32| [(l.x - w.wide / 2.0 + x) * cap, y + (1.0 - down) * cap, z];
            out.extend(filled(&l.path, 14).into_iter().map(|four| quad(four.map(|p| place(p, front)), [0.0, 0.0, -1.0], color([250, 244, 255]).unlit())));
            for run in &l.path.runs {
                for i in 0..run.len() {
                    let (a, b) = (run[i], run[(i + 1) % run.len()]);
                    out.push(quad([place(a, front), place(b, front), place(b, back), place(a, back)], [a.1 - b.1, a.0 - b.0, 0.0], color([255, 130, 190])));
                }
            }
        }
    }
    out
}

/// The song's name, as places in the far stand.
fn title(text: &str) -> Title {
    let text = text.to_uppercase();
    let long = text.chars().count();
    let lines = if long <= 30 { even(&text, 12, 2) } else { even(&text, 14, 6) };
    let cards = live::split(&parted(&text, 6), 6, 8).iter().map(|l| word(cast_for(l, &LABEL), l, 0.06)).collect();
    Title { pages: lines.chunks(2).map(page).collect(), placed: (usize::MAX, Vec::new()), cards }
}

fn page(lines: &[String]) -> Page {
    // As many places along as there are seats in as much of the stand as the picture has, and as many down as there are rows.
    const PLACES: (usize, usize) = (176, 34);
    let words: Vec<_> = lines.iter().map(|l| word(cast_for(l, &LABEL), l, 0.10)).collect();
    let mut s = Stage::new(PLACES.0, PLACES.1);
    s.ground([0, 0, 0]);
    let wide = s.wide();
    let each = 480.0 / words.len().max(1) as f32;
    let caps: Vec<f32> = words.iter().map(|w| (each * 0.80).min(wide * 0.97 / w.wide.max(0.1))).collect();
    let widest = words.iter().zip(&caps).map(|(w, cap)| w.wide * cap / wide).fold(0.1, f32::max);
    for (i, (w, cap)) in words.iter().zip(caps).enumerate() {
        s.say(w, (wide / 2.0, each * (i as f32 + 0.5) - cap / 2.0), cap, Set::Middle, [255, 255, 255]);
    }
    // Drawn out along the stand, if it's short: it's the more easily read.
    Page { lit: s.pixels().as_chunks::<4>().0.iter().map(|p| p[1]).collect(), w: PLACES.0, h: PLACES.1, half: 0.344 * (0.97 / widest).clamp(1.0, 1.7) }
}

impl Page {
    /// How far along the page a light is that's at a seat, `side` of a metre along from its middle, and how much of it is the name's; far past its
    /// end, if it isn't on it.
    fn at(&self, seat: &Seat, side: f32) -> P {
        let a = (seat.round * 2.0 - 1.0) * HALF + side / seat.at[0].hypot(seat.at[2]);
        // It's read from the stage, so it goes the other way round from how they're counted.
        let u = 0.5 - a / (2.0 * self.half);
        if seat.up < 0.0 || !(0.0..1.0).contains(&u) {
            return (9.0, 0.0);
        }
        let (x, y) = ((u * self.w as f32) as usize, ((1.0 - seat.up) * (self.h - 1) as f32 + 0.5) as usize);
        (u, self.lit.get(y * self.w + x).map_or(0.0, |v| f32::from(*v) / 255.0))
    }
}

// --- How they stand and what they hold -----------------------------------------------------------------------------------------------------------

/// Where a point of a mouse at rest is on one that stands as `q` does: one of its head's, or its body's.
fn on(q: &Squeak, head: bool, p: V3) -> V3 {
    let about = |p: V3, pivot: V3, rot: V3| add(pivot, turn(sub(p, pivot), rot));
    let p = if head { about(p, [0.0, 0.64, 0.0], [-q.nod, q.yaw, q.tilt]) } else { p };
    let p = about(p, [0.0, 0.30, 0.0], [-q.bend, q.twist, q.sway]);
    let ankle = |l: &Leg| 0.20 - (0.09 * l.swing.cos() + 0.08 * (l.swing - l.knee).cos()) * l.splay.cos();
    let lift = q.hop - q.legs.iter().map(|l| ankle(l) - 0.045).fold(f32::MAX, f32::min);
    let tall = q.squash.max(0.3);
    let wide = q.scale / tall.sqrt();
    let p = [p[0] * wide, (p[1] + lift) * tall * q.scale, p[2] * wide];
    add(q.at, turn(turn(p, [q.tip, 0.0, q.list]), [0.0, q.facing, 0.0]))
}

/// The same, for as many points of one mouse as there are: all it does to a point's a turn, a stretch and a step.
struct Stood([V3; 4]);

impl Stood {
    fn of(q: &Squeak, head: bool) -> Stood {
        let from = on(q, head, [0.0; 3]);
        let way = |p: V3| sub(on(q, head, p), from);
        Stood([from, way([1.0, 0.0, 0.0]), way([0.0, 1.0, 0.0]), way([0.0, 0.0, 1.0])])
    }

    #[inline(always)]
    fn at(&self, [x, y, z]: V3) -> V3 {
        let [o, a, b, c] = &self.0;
        std::array::from_fn(|i| o[i] + a[i] * x + b[i] * y + c[i] * z)
    }
}

/// Where a hand is: 0 its left, 1 its right.
fn hand(q: &Squeak, side: usize) -> V3 {
    let to = q.arms[side].0;
    let far = live::length(to);
    let to = if far > 0.385 { mul(to, 0.385 / far) } else { to };
    on(q, false, add([if side == 0 { 0.22 } else { -0.22 }, 0.60, 0.0], mul(to, 1.10)))
}

/// Which way something at `from` faces to face `to`.
fn toward(from: V3, to: V3) -> f32 {
    (from[0] - to[0]).atan2(from[2] - to[2])
}

/// A light stick held at `at`, its light the way `way` is: a grip, and a drop of light on it.
fn stick(eye: V3, at: V3, way: V3, big: f32, c: Rgb, round: usize) -> Mesh {
    let way = live::unit(way);
    let mut out = rod(sub(at, mul(way, 0.05 * big)), add(at, mul(way, 0.17 * big)), 0.018 * big, color([236, 232, 246]));
    let side = live::unit(cross(way, if way[1].abs() > 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] }));
    let fore = cross(side, way);
    // How far up, and how wide.
    const DROP: [P; 9] = [(0.155, 0.022), (0.17, 0.044), (0.195, 0.062), (0.23, 0.071), (0.265, 0.066), (0.30, 0.052), (0.34, 0.032), (0.38, 0.013), (0.41, 0.0)];
    let p = |i: usize, (up, r): P| { let (s, k) = (i as f32 / round as f32 * TAU).sin_cos(); add(at, mul(add(mul(way, up), add(mul(side, r * s), mul(fore, r * k))), big)) };
    let bright = f32::from(c[0].max(c[1]).max(c[2])) / 255.0;
    let to = live::unit(sub(eye, at));
    // Far off, every other ring of it does.
    let each = if round > 8 { 1 } else { 2 };
    for j in (0..DROP.len() - 1).step_by(each) {
        let (a, b) = (DROP[j], DROP[j + each]);
        for i in 0..round {
            let (si, co) = ((i as f32 + 0.5) / round as f32 * TAU).sin_cos();
            let n = live::unit(add(mul(way, (a.1 - b.1) / (b.0 - a.0)), add(mul(side, si), mul(fore, co))));
            // It's glass with a light in it: white through the middle, and its own color round the edge.
            let through = dot(n, to).max(0.0).powi(3);
            let c = mix(shade(c, 0.86 + 0.14 * through), [255, 255, 255], 0.88 * through * bright * bright);
            out.push(quad([p(i, a), p(i + 1, a), p(i + 1, b), p(i, b)], n, color(c).unlit()));
        }
    }
    out
}

/// What's left of anybody's fur, against the light.
const SHADE: Rgb = [64, 52, 82];

/// A round piece of something, `r` thick, from `a` to `b`, and shut at that end.
fn limb(a: V3, b: V3, r: f32, round: usize, c: Rgb) -> Mesh {
    let way = live::unit(sub(b, a));
    let side = live::unit(cross(way, if way[1].abs() > 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] }));
    let fore = cross(side, way);
    let round = round.max(3);
    let bulge = 2.0 * (PI / round as f32).tan();
    let at = |mid: V3, r: f32, i: usize| { let (s, k) = (i as f32 / round as f32 * TAU).sin_cos(); add(mid, add(mul(side, r * s), mul(fore, r * k))) };
    let end = add(b, mul(way, r * 0.8));
    let mut out = Mesh::with_capacity(round * 2);
    for i in 0..round {
        let pts = [at(a, r, i), at(a, r, i + 1), at(b, r, i + 1), at(b, r, i)];
        out.push(quad(pts, sub(mul(add(pts[0], pts[1]), 0.5), a), color(c).bent([bulge, 0.0])));
        let pts = [at(b, r, i), at(b, r, i + 1), at(end, r * 0.45, i + 1), at(end, r * 0.45, i)];
        out.push(quad(pts, sub(mul(add(pts[0], pts[2]), 0.5), a), color(c)));
    }
    out
}

/// Somebody with their back to us and the light in front of them: all that's seen of them is how they stand, so that's what's round and the rest
/// isn't there. Nor is what `eye` hasn't in sight.
fn back_of(q: &Squeak, eye: V3, id: u16, round: usize, tail: bool) -> Mesh {
    let mut out = Mesh::with_capacity(round * 16);
    let bulge = 2.0 * (PI / round as f32).tan();
    let (body, head) = (Stood::of(q, false), Stood::of(q, true));
    let ways: Vec<(f32, f32)> = (0..=round).map(|i| (i as f32 / round as f32 * TAU).sin_cos()).collect();
    let mut push = |pts: [V3; 4], toward: V3, mat| {
        let f = quad(pts, toward, mat);
        if dot(f.n, sub(eye, f.pts[0])) > 0.0 {
            out.push(Face { id, ..f });
        }
    };
    // What's round about an upright line: how high and how wide, from its foot up. The further off, the fewer of them.
    const BODY: [P; 7] = [(0.10, 0.16), (0.19, 0.245), (0.32, 0.285), (0.46, 0.265), (0.57, 0.205), (0.65, 0.13), (0.70, 0.06)];
    const HEAD: [P; 8] = [(0.61, 0.03), (0.655, 0.125), (0.73, 0.185), (0.82, 0.205), (0.90, 0.185), (0.96, 0.135), (1.0, 0.075), (1.013, 0.0)];
    let each = if round < 12 { 2 } else { 1 };
    for (stood, rows, deep, back) in [(&body, &BODY[..], 0.94, 0.0), (&head, &HEAD[..], 1.08, -0.03)] {
        let ring = |(y, r): P| -> Vec<V3> { ways.iter().map(|(s, k)| stood.at([r * s, y, r * k * deep + back])).collect() };
        let mut low = ring(rows[0]);
        let mut i = 0;
        while i + 1 < rows.len() {
            i = (i + each).min(rows.len() - 1);
            let high = ring(rows[i]);
            let core = stood.at([0.0, if back == 0.0 { 0.40 } else { 0.81 }, back]);
            for (a, b) in low.windows(2).zip(high.windows(2)) {
                push([a[0], a[1], b[1], b[0]], sub(mul(add(a[0], b[1]), 0.5), core), color(SHADE).bent([bulge, 0.5 * each as f32]));
            }
            low = high;
        }
    }
    // Two ears, as thick as an ear.
    let up = 0.985 + 0.03 * q.ears.clamp(-1.0, 1.0);
    for side in [-0.165f32, 0.165] {
        let ring = |r: f32, z: f32| -> Vec<V3> { ways.iter().map(|(s, k)| head.at([side + r * s, up + r * k, z])).collect() };
        let (near, far, mid) = (ring(0.115, 0.03), ring(0.122, -0.015), head.at([side, up, 0.03]));
        let back = sub(mid, head.at([side, up, 0.0]));
        for i in 0..round / 2 {
            push([near[i], near[i + 1], near[round - i - 1], near[round - i]], back, color(shade(SHADE, 0.8)));
        }
        for i in 0..round {
            push([near[i], near[i + 1], far[i + 1], far[i]], sub(near[i], mid), color(mix(SHADE, WHITE, 0.25)));
        }
    }
    // An arm's bent where it's slack; and a paw.
    for side in 0..2 {
        let (from, to) = (body.at([if side == 0 { 0.20 } else { -0.20 }, 0.57, 0.0]), hand(q, side));
        let slack = (0.46 * q.scale - live::length(sub(to, from))).clamp(0.0, 0.2);
        let elbow = add(lerp3(from, to, 0.5), mul(live::unit(sub(from, body.at([0.0, 0.62, 0.0]))), slack * 0.9));
        for (a, b, r) in [(from, elbow, 0.052), (elbow, to, 0.043)] {
            limb(a, b, r * q.scale, round / 2, SHADE).into_iter().for_each(|f| push(f.pts, f.n, f.mat));
        }
    }
    // Its tail hangs, and swings.
    let mut from = body.at([0.0, 0.17, 0.25]);
    for i in 0..if tail { 6 } else { 0 } {
        let k = (i + 1) as f32 / 6.0;
        let to = body.at([0.16 * (q.tail + k * 2.6).sin() * k, 0.17 - 0.34 * k + 0.10 * k * k, 0.25 + 0.16 * (k * PI).sin()]);
        limb(from, to, lerp(0.026, 0.012, k), 4, mix(SHADE, [220, 150, 170], 0.25)).into_iter().for_each(|f| push(f.pts, f.n, f.mat));
        from = to;
    }
    out
}

/// How finely a mouse has to be built for how big it is on the picture.
fn level_for(l: &Lens, m: &Mouse) -> Level {
    let z = l.at(add(m.pose.at, [0.0, 0.6, 0.0]))[2].max(0.3);
    let level = Level::for_height(1.17 * m.pose.scale * l.k / z);
    if l.h < 200 { level.max(Level::Low) } else { level }
}

/// A mouse as faces of the place's own, each of them lit where it is, so that a light close by falls off across it.
fn close(m: &Mouse, id: u16, level: Level) -> Mesh {
    let mut out = built(m, level.max(Level::of(m.detail)), true);
    out.iter_mut().for_each(|f| f.id = id);
    out
}

/// What a light that's all there is does in somebody's eyes, `k` of it.
fn eyes_lit(faces: &mut Mesh, k: f32) {
    for f in faces.iter_mut().filter(|f| !f.mat.lit && f.mat.color[0] > 180) {
        let mid = mul(add(add(f.pts[0], f.pts[1]), add(f.pts[2], f.pts[3])), 0.25);
        f.pts = f.pts.map(|p| add(mid, mul(sub(p, mid), 1.3)));
        f.mat = color(shade([255, 236, 150], k)).unlit();
    }
}

/// `faces` in the light `around`, as `eye` has them, each smooth one as a few flat ones: on a picture this small it looks the same, for a fifth
/// of the work.
fn flat(faces: &[Face], around: [[f32; 3]; 6], eye: V3) -> Mesh {
    let round = pms_draw::solid::rig(0.0, &Ctx { probe: Some(around), ..Ctx::default() });
    let each = if faces.len() > 2000 { 2 } else { 3 };
    let mut out = Mesh::with_capacity(faces.len() * 4);
    for f in faces.iter().filter(|f| dot(f.n, sub(f.pts[0], eye)) < 0.0) {
        if !f.mat.lit {
            out.push(*f);
            continue;
        }
        let (tu, tv) = pms_draw::solid::bend_of(f);
        let n = if tu == [0.0; 3] && tv == [0.0; 3] { 1 } else { each };
        let at = |u: usize, v: usize| { let (u, v) = (u as f32 / n as f32, v as f32 / n as f32); lerp3(lerp3(f.pts[0], f.pts[1], u), lerp3(f.pts[3], f.pts[2], u), v) };
        for v in 0..n {
            for u in 0..n {
                let way = pms_draw::solid::bent_normal(f.n, tu, tv, (u as f32 + 0.5) / n as f32, (v as f32 + 0.5) / n as f32);
                let c = pms_draw::solid::shade3(f.mat.color, round.at(way));
                out.push(Face { pts: [at(u, v), at(u + 1, v), at(u + 1, v + 1), at(u, v + 1)], mat: color(c).unlit(), ..*f });
            }
        }
    }
    out
}

/// The singer's boots are silver, and her sleeves are her jacket's.
fn dressed(mut faces: Mesh) -> Mesh {
    for f in &mut faces {
        f.mat.color = match f.mat.color {
            [122, 62, 32] => [206, 212, 226],
            [67, 34, 17] => [120, 124, 140],
            [64, 158, 176] | [252, 250, 244] => JACKET,
            c => c,
        };
    }
    faces
}

const JACKET: Rgb = [244, 240, 250];

/// What she has on over that: a white jacket, short, open in front, its collar up and its shoulders out, with a drop on its back that's lit
/// (`lamp`).
fn jacket(q: &Squeak, lamp: Rgb, id: u16) -> Mesh {
    let mut out = Mesh::new();
    let stood = Stood::of(q, false);
    const N: usize = 14;
    const OPEN: f32 = 0.46;
    // How high, how far out to a side and how far to the front and back: from its hem up to the top of its collar.
    const ROWS: [V3; 8] = [[0.325, 0.292, 0.262], [0.350, 0.306, 0.276], [0.42, 0.306, 0.274], [0.50, 0.290, 0.258], [0.575, 0.250, 0.220], [0.635, 0.185, 0.165], [0.665, 0.176, 0.160], [0.750, 0.215, 0.205]];
    let at = |[y, w, d]: V3, a: f32| [w * a.sin(), y, -d * a.cos()];
    let round = |i: usize| OPEN + (TAU - 2.0 * OPEN) * i as f32 / N as f32;
    let mid = stood.at([0.0, 0.46, 0.0]);
    let bulge = 2.0 * ((TAU - 2.0 * OPEN) / N as f32 / 2.0).tan();
    for (j, two) in ROWS.windows(2).enumerate() {
        for i in 0..N {
            let pts = [at(two[0], round(i)), at(two[0], round(i + 1)), at(two[1], round(i + 1)), at(two[1], round(i))].map(|p| stood.at(p));
            // The hem's ribbed, and it's lined.
            let c = if j == 0 { shade(JACKET, 0.72) } else { JACKET };
            let out_of = sub(mul(add(pts[0], pts[2]), 0.5), mid);
            out.push(quad(pts, out_of, color(c).bent([bulge, 0.35])));
            if j >= 5 || i == 0 || i + 1 == N {
                out.push(quad(pts, mul(out_of, -1.0), color(shade(lamp, 0.55))));
            }
        }
    }
    // What it has on its shoulders: a pad out over each, and a fringe of light off it.
    for side in [-1.0f32, 1.0] {
        let p = |x: f32, y: f32, z: f32| stood.at([side * x, y, z]);
        let (a, b, c, d) = (p(0.13, 0.665, -0.085), p(0.13, 0.665, 0.085), p(0.325, 0.640, 0.070), p(0.325, 0.640, -0.070));
        let low = |v: V3| add(v, mul(stood.0[2], -0.014));
        out.push(quad([a, b, c, d], sub(a, mid), color(JACKET)));
        for (a, b, k) in [(b, c, 0.9), (c, d, 1.0), (d, a, 0.9)] {
            out.push(quad([a, b, low(b), low(a)], sub(mul(add(a, b), 0.5), p(0.22, 0.60, 0.0)), color(shade(lamp, k)).unlit()));
        }
    }
    // The drop, on the curve of its back.
    let drop = &logo().drop;
    let [l, t, r, b] = drop.bounds();
    let tall = 0.235;
    for four in filled(drop, 14) {
        let pts = four.map(|(x, y)| {
            let (x, up) = ((x - (l + r) / 2.0) / (b - t) * tall, 0.362 + (b - y) / (b - t) * tall);
            let i = ROWS.iter().position(|r| r[0] > up).unwrap_or(ROWS.len() - 1).max(1);
            let (from, to) = (ROWS[i - 1], ROWS[i]);
            let row = lerp3(from, to, ((up - from[0]) / (to[0] - from[0])).clamp(0.0, 1.0));
            stood.at(at([up, row[1] + 0.012, row[2] + 0.012], PI - x / row[1]))
        });
        out.push(quad(pts, sub(pts[0], mid), color(lamp).unlit()));
    }
    out.iter_mut().for_each(|f| f.id = id);
    out
}

/// Where that drop is.
fn on_back(q: &Squeak) -> V3 {
    on(q, false, [0.0, 0.46, 0.29])
}

/// The singer, singing; or saying it.
fn singing(now: &Now, over: bool) -> Mouse {
    let mut q = rest([0.0; 3], 0.0);
    dance(&mut q, Move::Bob, now.b, 0.5);
    let (t, b) = (now.t, now.b);
    q.scale = 1.12;
    (q.yaw, q.tilt, q.nod) = (0.30 * (b * PI / 8.0).sin(), 0.13 * (b * PI / 4.0).sin(), -0.10 + 0.07 * (b * PI).cos());
    q.ears = 0.6;
    let sings = if now.stopped.is_some() || now.cue.loud < 0.02 { 0.0 } else { 1.0 };
    q.jaw = (0.55 + 0.45 * (t * 8.3).sin()) * (0.55 + 0.45 * (t * 2.3).sin()).max(0.0) * sings;
    q.blink = if (t * 0.37).fract() < 0.035 { 1.0 } else { q.blink.min(0.0) };
    let up = 0.5 + 0.5 * (b * PI / 4.0).sin();
    paws::arms_of(&mut q, [HIPS.toward(paw([0.50, 0.72, -0.16], [0.2, -1.0, 0.3], OPEN), smooth(up)), paw([0.34, 0.90, -0.12], [1.0, -0.2, 0.0], FIST)]);
    let mut props = vec![Prop::Shirt(1), Prop::Boots];
    if over {
        (q.jaw, q.yaw, q.tilt, q.nod, q.blink) = (0.0, 0.0, 0.10, -0.02, 0.0);
        props.extend([Prop::Smile, Prop::Lids(35), Prop::Cheeks(80)]);
    }
    Mouse { pose: q, fur: FUR, detail: Detail::Face, props }
}

/// Its legs, as it walks: two steps a beat's too quick, and one's a stroll.
fn walking(q: &mut Squeak, now: &Now) {
    let a = now.b * PI;
    let leg = |a: f32| Leg { swing: 0.55 * a.sin(), splay: 0.05, knee: 0.35 + 0.35 * (a + 0.9).cos().max(0.0), tap: 0.0 };
    q.legs = [leg(a), leg(a + PI)];
    (q.sway, q.twist, q.list) = (0.05 * a.sin(), 0.16 * a.cos(), 0.03 * a.sin());
    q.tail = 0.7 * a.sin();
}

/// The dance there is to it, four beats long: hands together over the head, and it's a drop; open; one palm; the other.
fn the_drop(q: &mut Squeak, b: f32) {
    const JOINED: Paw = paw([0.05, 0.99, -0.06], [1.0, 0.25, 0.0], OPEN);
    const WIDE_OPEN: Paw = paw([0.56, 0.74, -0.06], [0.0, -1.0, 0.3], OPEN);
    const PALM: Paw = paw([0.26, 0.68, -0.36], DOWNISH, STOP);
    const POSES: [[Paw; 2]; 4] = [[JOINED, JOINED], [WIDE_OPEN, WIDE_OPEN], [HIPS, PALM], [PALM, HIPS]];
    let at = b.rem_euclid(4.0);
    let i = at as usize % 4;
    let k = out(span(at.fract(), 0.0, 0.30));
    let (from, to) = (POSES[(i + 3) % 4], POSES[i]);
    paws::arms_of(q, [from[0].toward(to[0], k), from[1].toward(to[1], k)]);
    q.sway = [0.0, 0.0, -0.10, 0.10][i] * k;
    q.twist = [0.0, 0.0, 0.25, -0.25][i] * k;
}

/// Dot's sticks: one and then the other; and up, and no further, while there's nothing to play. After four beats of that they shake.
fn drumming(q: &mut Squeak, now: &Now) {
    let hit = |far: f32| { let k = far.rem_euclid(1.0); if k < 0.5 { smooth(k * 2.0) } else { 1.0 - ((k - 0.5) * 2.0).powi(3) } };
    let up = |k: f32, x: f32| paw([x, lerp(0.44, 0.82, k), -0.28], DOWNISH, FIST);
    match now.stopped {
        Some(s) => {
            let shake = if s > now.beat * 4.0 { 0.02 * (now.t * 46.0).sin() } else { 0.0 };
            paws::arms_of(q, both(paw([0.26, 0.96 + shake, -0.10], [1.0, 0.0, 0.0], FIST)));
            q.ears = 1.0;
        }
        None => {
            paws::arms_of(q, [up(hit(now.b), 0.16), up(hit(now.b + 0.5), 0.14)]);
            q.nod = 0.12 * (now.b * TAU).cos();
        }
    }
}

/// How somebody is at a moment of what they do, for what's between two of them to be worked out.
#[derive(Clone, Copy)]
struct Act {
    /// How far through the shot.
    k: f32,
    nod: f32,
    yaw: f32,
    ears: f32,
    bend: f32,
    twist: f32,
    squash: f32,
    left: Paw,
    right: Paw,
    /// The way his stick points, as he has it: right, up and ahead of him.
    way: V3,
}

fn acted(q: &mut Squeak, acts: &[Act], k: f32) -> V3 {
    let i = acts.iter().rposition(|a| a.k <= k).unwrap_or(0);
    let Some(from) = acts.get(i) else { return [0.0, 1.0, 0.0] };
    let to = acts.get(i + 1).unwrap_or(from);
    // Quick to go, and there before the next.
    let u = smooth(span(k, from.k, (to.k - from.k) * 0.85));
    let of = |a: f32, b: f32| lerp(a, b, u);
    (q.nod, q.yaw, q.ears, q.bend, q.twist, q.squash) = (of(from.nod, to.nod), of(from.yaw, to.yaw), of(from.ears, to.ears), of(from.bend, to.bend), of(from.twist, to.twist), of(from.squash, to.squash));
    paws::arms_of(q, [from.left.toward(to.left, u), from.right.toward(to.right, u)]);
    let way = lerp3(from.way, to.way, u);
    turn([-way[0], way[1], -way[2]], [0.0, q.facing, 0.0])
}

const HELD_UP: Paw = paw([0.34, 0.92, -0.10], [1.0, 0.0, 0.0], FIST);
const HELD_BEFORE: Paw = paw([0.16, 0.58, -0.33], [0.8, -1.0, 0.1], FIST);
const BEHIND: Paw = paw([-0.02, 0.44, 0.33], [1.0, 0.1, 0.5], FIST);
const TAPPED: Paw = paw([0.10, 0.52, -0.33], DOWNISH, OPEN);
const HAND_OUT: Paw = paw([0.30, 0.34, -0.10], [1.0, 0.0, 0.4], OPEN);

/// Dennis, and which way his stick points: he's waving it; he sees what color it is; he knocks it on his hand; he puts it behind him. And
/// in the dark, where that's no use at all, he brings it out again.
fn dennis(now: &Now) -> (Mouse, V3) {
    let eye = [6.0, 1.2, 19.7];
    let mut q = rest(HIS, toward(HIS, eye) + 0.12);
    let act = |k: f32, nod: f32, yaw: f32, ears: f32, bend: f32, squash: f32, left: Paw, right: Paw, way: V3| Act { k, nod, yaw, ears, bend, twist: 0.0, squash, left, right, way };
    let up = [0.05, 1.0, 0.0];
    let way = if now.shot == DENNIS {
        // He waves it a beat behind everybody.
        let wave = ((now.b - 1.0) * PI).sin();
        let tilt = [0.35 * wave, 1.0, 0.0];
        let up_now = Paw { h: add(HELD_UP.h, [-0.08 * wave, 0.0, 0.0]), ..HELD_UP };
        let knock = Paw { h: add(TAPPED.h, [0.10, 0.17, 0.0]), ..HELD_BEFORE };
        let down = Paw { h: add(TAPPED.h, [0.10, 0.07, 0.0]), ..HELD_BEFORE };
        let flat = [-0.9, 0.35, 0.3];
        acted(&mut q, &[
            act(0.0, -0.1, 0.1, 0.7, 0.0, 1.0, HAND_OUT, up_now, tilt),
            act(0.18, -0.2, 0.0, 0.8, 0.0, 1.02, HAND_OUT, up_now, tilt),
            act(0.30, 0.12, 0.10, 0.2, 0.06, 0.98, HAND_OUT, HELD_BEFORE, up),
            act(0.38, 0.0, -0.75, 0.6, 0.0, 1.0, HAND_OUT, HELD_BEFORE, up),
            act(0.46, 0.18, 0.05, -0.1, 0.10, 0.98, TAPPED, knock, flat),
            act(0.51, 0.22, 0.05, -0.2, 0.12, 0.95, TAPPED, down, flat),
            act(0.57, 0.18, 0.05, -0.1, 0.10, 0.99, TAPPED, knock, flat),
            act(0.62, 0.22, 0.05, -0.3, 0.12, 0.95, TAPPED, down, flat),
            act(0.70, 0.10, 0.08, -0.4, 0.04, 1.0, HAND_OUT, HELD_BEFORE, up),
            act(0.80, 0.0, 0.0, -0.9, -0.05, 0.92, HAND_OUT, BEHIND, up),
            act(0.90, -0.05, -0.35, -1.0, -0.05, 0.90, HAND_OUT, BEHIND, up),
            act(1.00, -0.15, -0.45, -1.0, -0.06, 0.88, HAND_OUT, BEHIND, up),
        ], now.k)
    } else {
        // Round to her, once he's seen her.
        q.facing = lerp(q.facing, toward(HIS, HERS) - TAU + 0.80, smooth(span(if now.shot == TURN { 1.0 } else { now.k }, 0.47, 0.13)));
        let offered = paw([0.13, 0.86, -0.34], [0.8, -1.0, 0.1], FIST);
        acted(&mut q, &[
            act(0.0, -0.05, -0.30, -1.0, -0.06, 0.88, HAND_OUT, BEHIND, up),
            act(0.15, 0.0, 0.0, -1.0, -0.06, 0.87, HAND_OUT, BEHIND, up),
            act(0.23, 0.0, 0.55, -1.0, -0.06, 0.87, HAND_OUT, BEHIND, up),
            act(0.34, 0.0, -0.50, -1.0, -0.06, 0.86, HAND_OUT, BEHIND, up),
            act(0.46, 0.10, -0.10, -0.8, 0.02, 0.92, HAND_OUT, HELD_BEFORE, up),
            act(0.58, -0.30, -0.10, -0.5, -0.04, 0.97, HAND_OUT, HELD_BEFORE, [0.0, 1.0, 0.1]),
            act(0.76, -0.40, -0.16, 0.3, -0.06, 1.0, HAND_OUT, offered, [0.0, 1.0, 0.25]),
            act(1.10, -0.40, -0.16, 0.6, -0.06, 1.02, HAND_OUT, offered, [0.0, 1.0, 0.25]),
        ], if now.shot == TURN { 1.1 } else { now.k })
    };
    q.blink = if matches!((now.k * 100.0) as i32, 24..=26 | 66..=68) { 1.0 } else { 0.0 };
    (Mouse { pose: q, fur: FUR, detail: Detail::Face, props: vec![Prop::Sweatband(BAND)] }, way)
}

/// And him on the screens, with it in his hand: he looks for who it is, one way and the other, and it's him.
fn dennis_found(now: &Now) -> (Mouse, V3) {
    let mut q = rest([0.0; 3], -0.10);
    const HELD: Paw = paw([0.18, 0.58, -0.26], [0.8, -1.0, 0.1], FIST);
    const HIGH: Paw = paw([0.20, 0.68, -0.22], [0.8, -1.0, 0.1], FIST);
    let act = |k: f32, nod: f32, yaw: f32, ears: f32, left: Paw, right: Paw| Act { k, nod, yaw, ears, bend: 0.0, twist: 0.0, squash: 1.0, left, right, way: [0.10, 1.0, 0.0] };
    let me = paw([0.04, 0.55, -0.29], DOWNISH, OPEN);
    let way = acted(&mut q, &[
        act(0.0, -0.05, 0.05, 0.1, REST, HELD),
        act(0.16, -0.05, 0.70, 0.4, REST, HELD),
        act(0.36, -0.05, -0.75, 0.5, REST, HELD),
        act(0.52, 0.02, 0.0, 0.8, me, HELD),
        act(0.74, 0.02, 0.0, 1.0, me, HELD),
        act(0.84, -0.10, 0.0, 1.0, REST, HIGH),
        act(1.2, -0.10, 0.0, 1.0, REST, HIGH),
    ], if now.shot == TURN { 0.0 } else { now.k });
    // And up he goes with everybody else, or a little after.
    if now.shot == 6 && now.stopped.is_none() {
        q.hop = 0.13 * smooth(span(now.k, 0.82, 0.06)) * (now.b * PI + 1.9).sin().max(0.0);
    }
    q.blink = if (0.60..0.64).contains(&now.k) { 1.0 } else { 0.0 };
    (Mouse { pose: q, fur: FUR, detail: Detail::Face, props: vec![Prop::Sweatband(BAND)] }, way)
}

/// The singer over him: two boots, to begin with; then down on her heels, out of the dark, with a stick that's out. Which way it points, and how
/// far it's caught.
fn singer_down(now: &Now, flame: V3) -> Option<(Mouse, V3, f32)> {
    let k = now.k;
    let from = add(HERS, [-1.6, 0.0, -0.9]);
    let mut q = rest(HERS, toward(HERS, HIS) + 0.30);
    q.scale = 1.12;
    q.ears = 0.6;
    if now.shot == DENNIS {
        // They walk in, and stop.
        let come = span(k, 0.58, 0.20);
        if come <= 0.0 {
            return None;
        }
        q.at = lerp3(from, HERS, come);
        if come < 1.0 {
            walking(&mut q, now);
        }
        paws::arms_of(&mut q, [REST, REST]);
        return Some((Mouse { pose: q, fur: FUR, detail: Detail::Face, props: vec![Prop::Shirt(1), Prop::Boots] }, [0.0, -1.0, 0.0], 0.0));
    }
    if now.shot == TURN && k > 0.35 {
        return None;
    }
    let k = if now.shot == TURN { 1.0 } else { k };
    let low = smooth(span(k, 0.44, 0.24));
    (q.bend, q.tip, q.nod, q.yaw) = (0.82 * low, -0.30 * low, lerp(0.10, -0.16, low), -0.40 * low);
    q.legs = [Leg { swing: 0.1 + 0.9 * low, splay: 0.2, knee: 0.25 + 1.3 * low, tap: 0.0 }; 2];
    let reach = smooth(span(k, 0.60, 0.20));
    paws::arms_of(&mut q, [paw([0.27, 0.40, -0.10], [1.0, 0.0, 0.5], FIST).toward(paw([0.20, 0.36, -0.34], DOWNISH, FIST), reach), paw([0.24, 0.34, -0.20], DOWNISH, OPEN)]);
    q.jaw = 0.0;
    let h = hand(&q, 0);
    let to = sub(add(flame, [-0.02, 0.13, 0.0]), h);
    // As far out over the edge as it takes for the one to rest on the other.
    let lean = mul(live::unit([to[0], 0.0, to[2]]), (live::length(to) - 0.40).clamp(-0.1, 0.3) * reach);
    q.at = add(q.at, lean);
    let to = sub(to, lean);
    let way = lerp3([0.3, 0.9, 0.0], live::unit(to), reach);
    let m = Mouse { pose: q, fur: FUR, detail: Detail::Face, props: vec![Prop::Shirt(1), Prop::Boots] };
    Some((m, way, span(k, 0.82, 0.05)))
}
