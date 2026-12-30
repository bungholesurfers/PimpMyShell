//! THE LAST ACT: whatever the song is, it's given here as the end of a grand opera. She's been dying since the curtain went up, in strict time and
//! in no hurry, with a sword held under her arm. The house has perfect manners: a few hundred mice in evening dress who move nothing but their
//! ears, the left one on the kick and the right one on the snare, a row at a time from the front.
//!
//! The board over the stage says what's happening on it. What's behind it is wood and rope: three rollers for a sea, a yellow flat for lightning,
//! and two stagehands with a mattress, who are always nearly under her.
//!
//! The boxes are the meter: the bass is in the middle of the horseshoe and the hiss beside the stage, and a tier that's reached has its lamps up.
//!
//! The stage's front edge is at z 0, the audience on this side of it. She's as tall as her dress makes her.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use pms_draw::solid::{Cam, Face, Mat, Mesh, Rgb, Sheet, Spot, V3, add, color, cross, dot, lerp as lerp3, mul, shade, sub, turn};

use super::live::{self, Camera, Cuts, Dot, Shot, blob, lamp, looks, quad, rod, slab};
use super::look::{self, CREAM, INK, fitted, logo, wrapped};
use super::place::{Go, Place, dennis, dot as drummer, walt};
use crate::feed::fonts::{Cast, Cut, NORMAL};
use crate::feed::motion::ease::{chance, hop, lerp, out, past, rung, smooth, span};
use crate::feed::motion::ink::{Path, put};
use crate::feed::motion::letters::Set;
use crate::feed::motion::{Paint, Stage, light, lit};
use crate::feed::pic::mix;
use crate::feed::shape::{Map, P};
use crate::lang::ph1 as t;
use crate::mice::cast::{Level, built};
use crate::mice::paws::{self, DOWNISH, FIST, OPEN, Paw, REST, both, paw};
use crate::mice::{Detail, Leg, Mouse, Prop, Squeak, rest};

// --- The house, in metres --------------------------------------------------------------------------------------------------------------------

/// The stage's floor; the arch: half as wide as it is, where it starts to bend, and its crown; and how wide its frame is.
const DECK: f32 = 1.25;
const HALF: f32 = 2.2;
const SPRING: f32 = 3.80;
const CROWN: f32 = 4.30;
const FRAME: f32 = 0.34;
/// How deep the stage is, to its sky.
const SKY: f32 = 5.9;
/// What the stagehands keep behind: a wave of painted wood.
const WAVE: f32 = 3.0;
/// The three rollers: how far back, and how high their middles are.
const ROLLERS: [(f32, f32); 3] = [(3.65, DECK + 0.42), (4.35, DECK + 0.62), (5.05, DECK + 0.82)];
/// The board: its middle, half as wide as it is, and half as high.
const BOARD: V3 = [0.0, 3.86, 0.12];
const BOARD_HALF: P = (1.42, 0.205);
/// The boxes: how many tiers, how high the first is and how high each; and how many bays there are round the horseshoe, on each side.
const TIERS: usize = 4;
const FIRST: f32 = 0.95;
const TIER: f32 = 0.98;
const BAYS: usize = 16;
const RAIL: f32 = 0.36;

const CRIMSON: Rgb = [150, 18, 34];
const WINE: Rgb = [74, 12, 24];
const GILT: Rgb = [226, 170, 66];
const BRIGHT_GILT: Rgb = [255, 226, 142];
const DEEP_GILT: Rgb = [128, 78, 24];
const IVORY: Rgb = [252, 243, 228];
const ROSE: Rgb = [206, 34, 62];

/// The curtain's letters, the artist's under them, and the board's.
static GILDED: Cast = Cast { role: "the opera's gilded letters", cuts: &[Cut::new("Palatino Linotype", 700, NORMAL), Cut::new("Georgia", 700, NORMAL), Cut::new("Times New Roman", 700, NORMAL)], track: 0.0 };
static SLOPING: Cast = Cast { role: "the opera's italics", cuts: &[Cut::new("Palatino Linotype", 700, NORMAL).italic(), Cut::new("Georgia", 700, NORMAL).italic(), Cut::new("Times New Roman", 700, NORMAL).italic()], track: 0.0 };
static BOARDED: Cast = Cast { role: "the opera's board", cuts: &[Cut::new("Bahnschrift", 600, 4), Cut::new("Bahnschrift", 700, NORMAL), Cut::new("Segoe UI", 700, NORMAL), Cut::new("Arial", 700, NORMAL)], track: 0.0 };

/// What the board can say.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Line {
    Title,
    Artist,
    Dying,
    Still,
    NotYet,
    Better,
    Waiting,
    Over,
    Tomorrow,
}

const LINES: [Line; 9] = [Line::Title, Line::Artist, Line::Dying, Line::Still, Line::NotYet, Line::Better, Line::Waiting, Line::Over, Line::Tomorrow];

/// What's painted, on one sheet: the curtain, the board's lines, the sky and a programme.
const SHEET: (usize, usize) = (1024, 1024);
const ON_CURTAIN: [u16; 4] = [0, 0, 768, 540];
const ON_SKY: [u16; 4] = [512, 544, 512, 400];
const ON_PAGE: [u16; 4] = [776, 0, 240, 340];
const fn on_board(i: usize) -> [u16; 4] {
    [0, 544 + 52 * i as u16, 360, 52]
}

/// When each shot ends, in seconds: the curtain, dying, the manners, the works, the house, not yet; and the last one doesn't.
static ENDS: [f32; 6] = [4.2, 7.8, 10.8, 13.2, 16.4, 19.6];

// --- What there is ---------------------------------------------------------------------------------------------------------------------------

pub(super) struct LastAct {
    small: bool,
    /// The place as the audience has it; as she has it; from close to the first row; and from over the stage.
    front: Hall,
    house: Hall,
    row: Hall,
    works: Mesh,
    painted: Option<Sheet>,
    cuts: Cuts,
    /// When the last four kicks fell, and snares, the latest first; how many kicks there'd been; and how hard the last snare was.
    kicks: [f32; 4],
    snaps: [f32; 4],
    /// And when an ear was last to fold: the left ones, and the right ones.
    folds: [[f32; 4]; 2],
    kicked: Option<u32>,
    snapped: f32,
    /// How many counts into its shot it was when the song stopped dead.
    held: Option<f32>,
    /// Each band as the boxes show it: up at once, and down over a third of a second. And when that was.
    level: [f32; 20],
    was: f32,
    /// When the shot that's on began, and how long a count is in it.
    paced: Option<(f32, f32)>,
    /// When the chandelier last came down.
    fell: f32,
    /// Which faces of somebody's, seen close, are their ears': by who it is and how many there are.
    ears_of: Vec<(usize, usize, Vec<bool>)>,
}

/// What never changes of the place as it's seen from somewhere, the ears of whoever's in it, and the boxes' lamps.
#[derive(Default)]
struct Hall {
    fixed: Mesh,
    sitters: Vec<Sitter>,
    cells: Vec<Cell>,
}

/// Somebody in the audience: only their ears move. How many rows back they are, which is how late.
struct Sitter {
    who: u32,
    row: f32,
    ears: [Flap; 2],
}

/// An ear: its faces, up; where it's hinged, and about what it folds.
struct Flap {
    faces: Vec<Face>,
    hinge: V3,
    about: V3,
}

/// A box, from behind whoever's in it: its lamp's light. Which of the twenty bands lights it, and which tier it's on.
struct Cell {
    pts: [V3; 4],
    toward: V3,
    band: usize,
    tier: usize,
    lamp: V3,
    /// Its front, below the rail: it's lit too.
    rail: [V3; 4],
}

/// How near a kick and a snare have to be to fall together, in seconds.
const TOGETHER: f32 = 0.07;

/// Which shot it is.
const CURTAIN: usize = 0;
const DIES: usize = 1;
const MANNERS: usize = 2;
const WORKS: usize = 3;
const ANSWER: usize = 4;
const NOT_YET: usize = 5;
const THE_END: usize = 6;
/// Wherever the song stops dead: her, and the two in the pit, waiting for it.
const WAITS: usize = 7;

/// A picture's own: where it is in the song and in the shot.
struct Now<'a> {
    go: &'a Go<'a>,
    shot: usize,
    /// Seconds into the shot.
    into: f32,
    /// Counts into the shot: beats, but every other one of a fast song's, and halves of a slow one's; how long one is, in seconds; and how many
    /// there'll be in it.
    c: f32,
    per: f32,
    all: f32,
    small: bool,
    /// Seconds since the last kick and the last snare, and how much heart there is in it all: little, without a beat.
    kick: f32,
    snap: f32,
    heart: f32,
}

impl Now<'_> {
    /// The count that's nearest to `k` of the way through the shot.
    fn count(&self, k: f32) -> f32 {
        (self.all * k).round()
    }

    /// Seconds since count `n`.
    fn since(&self, n: f32) -> f32 {
        (self.c - n) * self.per
    }

    fn stopped(&self) -> bool {
        self.go.stopped.is_some()
    }
}

pub(super) fn new(small: bool) -> LastAct {
    LastAct {
        small,
        front: from_the_house(small),
        house: from_the_stage(small),
        row: from_the_pit(small),
        works: from_above(small),
        painted: None,
        cuts: Cuts::new(&ENDS),
        kicks: [-9.0; 4],
        snaps: [-9.0; 4],
        folds: [[-9.0; 4]; 2],
        kicked: None,
        snapped: 0.0,
        held: None,
        level: [0.0; 20],
        was: 0.0,
        paced: None,
        fell: -9.0,
        ears_of: Vec::new(),
    }
}

impl Place for LastAct {
    fn begin(&mut self, _: u32) {
        self.painted = None;
        self.cuts = Cuts::new(&ENDS);
        self.paced = None;
        (self.kicks, self.snaps, self.folds, self.kicked, self.held, self.fell, self.was) = ([-9.0; 4], [-9.0; 4], [[-9.0; 4]; 2], None, None, -9.0, 0.0);
    }

    fn draw(&mut self, s: &mut Stage, camera: &mut Camera, go: &Go) -> f32 {
        if self.painted.is_none() {
            self.painted = Some(paint(go, self.small));
        }
        self.felt(go);
        let now = self.now(go);
        match now.shot {
            CURTAIN | DIES | NOT_YET | WAITS => self.head_on(s, camera, &now),
            MANNERS => self.manners(s, camera, &now),
            WORKS => self.above(s, camera, &now),
            ANSWER => self.answered(s, camera, &now),
            _ => self.the_end(s, camera, &now),
        }
        // The feet, and whoever's behind them: that's to be seen as it is.
        if now.shot == NOT_YET { smooth(span(now.into, 0.0, 0.2)) } else { 0.0 }
    }
}

impl LastAct {
    /// What's been heard: when the kicks and the snares fell, how high the boxes are lit, and which shot it is by now.
    fn felt(&mut self, go: &Go) {
        let (cue, at) = (go.cue, go.at);
        if at < self.cuts.began - 0.5 || at < self.was - 0.5 {
            // Back to an earlier part of it.
            self.cuts = Cuts { long: self.cuts.long, ..Cuts::new(&ENDS) };
            (self.kicks, self.snaps, self.folds, self.held, self.fell) = ([-9.0; 4], [-9.0; 4], [[-9.0; 4]; 2], None, -9.0);
        }
        while self.cuts.shot < ENDS.len() && at > ENDS[self.cuts.shot] + 2.0 {
            // And on past the end of this one.
            self.cuts.shot += 1;
            self.cuts.began = ENDS[self.cuts.shot - 1];
        }
        let every = if self.cuts.long > 0.62 { 1 } else if self.cuts.long < 0.36 { 4 } else { 2 };
        if self.cuts.goes(cue.beat, at, every) {
            self.held = None;
        }
        // Of a fast song's kicks, every other one: nobody could fold an ear to them all.
        let fast = go.beat < 0.375;
        if self.kicked != Some(cue.kicks) {
            if self.kicked.is_some() && (!fast || cue.kicks % 2 == 0) {
                if at - self.kicks[0] > go.beat * 5.5 && self.kicks[0] > 0.0 {
                    self.fell = at;
                }
                self.kicks = [at, self.kicks[0], self.kicks[1], self.kicks[2]];
                if at - self.snaps[0] > TOGETHER {
                    let [a, b, c, _] = self.folds[0];
                    self.folds[0] = [at, a, b, c];
                }
            }
            self.kicked = Some(cue.kicks);
        }
        if cue.snap > self.snapped + 0.3 && at - self.snaps[0] > 0.30 {
            self.snaps = [at, self.snaps[0], self.snaps[1], self.snaps[2]];
            // One ear at a time: a snare's has it over a kick's that it falls with.
            if at - self.folds[0][0] < TOGETHER {
                let [_, a, b, c] = self.folds[0];
                self.folds[0] = [a, b, c, -9.0];
            }
            let [a, b, c, _] = self.folds[1];
            self.folds[1] = [at, a, b, c];
        }
        self.snapped = cue.snap;
        let gone = (at - self.was).clamp(0.0, 0.5);
        for (l, b) in self.level.iter_mut().zip(cue.bands) {
            *l = b.max(*l - 3.0 * gone);
        }
        self.was = at;
    }

    fn now<'a>(&mut self, go: &'a Go<'a>) -> Now<'a> {
        let into = (go.at - self.cuts.began).max(0.0);
        let long = go.beat.clamp(0.2, 2.0);
        // The beat's found again all the time, and never quite the same: what's to come in a shot is counted as its first picture had it, or
        // it'd be at another count now and then. Unless it's really another tempo.
        let same = |per: f32| [0.5, 1.0, 2.0].iter().any(|k| (long * k / per - 1.0).abs() < 0.03);
        let per = match self.paced {
            Some((began, per)) if began == self.cuts.began && same(per) => per,
            _ => if long < 0.36 { long * 2.0 } else if long > 0.95 { long / 2.0 } else { long },
        };
        self.paced = Some((self.cuts.began, per));
        let ends = ENDS.get(self.cuts.shot).copied().unwrap_or(24.0);
        let mut c = into / per;
        // It goes on at the end, whether there's a song or not: that's when there mightn't be.
        self.held = match (go.stopped.filter(|_| self.cuts.shot < THE_END), self.held) {
            (Some(_), None) => Some(c),
            (Some(_), held) => held,
            (None, _) => None,
        };
        c = self.held.unwrap_or(c);
        let ago = |v: f32| if (0.0..9.0).contains(&(go.at - v)) { go.at - v } else { 9.0 };
        let kick = ago(self.kicks[0]);
        let heart = lerp(0.35, 1.0, 1.0 - span(kick, go.beat * 2.5, 0.6));
        let shot = if go.stopped.is_some() && self.cuts.shot < THE_END { WAITS } else { self.cuts.shot.min(THE_END) };
        let into = go.stopped.filter(|_| shot == WAITS).unwrap_or(into);
        Now { go, shot, into, c, per, all: ((ends - self.cuts.began) / per).max(3.0), small: self.small, kick, snap: ago(self.snaps[0]), heart }
    }

    /// How far an ear's folded, `late` seconds after whatever folds it: down in two pictures, there for a moment, and up in seven.
    fn folded(all: &[f32; 4], at: f32, late: f32) -> f32 {
        all.iter().map(|k| {
            let since = at - k - late - 0.034;
            if since < 0.0 || since > 1.2 { 0.0 } else { span(since, -0.034, 0.066) * (1.0 - past(span(since, 0.16, 0.24), 2.2)) }
        }).fold(0.0f32, |a, b| if b.abs() > a.abs() { b } else { a })
    }

    /// The audience's ears as they are now.
    fn ears(&self, hall: &Hall, now: &Now, eye: V3, out: &mut Mesh) {
        let at = now.go.at;
        // When she comes down it's too much for anybody: both.
        let shock = if now.shot == ANSWER { span(now.since(falls(now)) - 0.42, 0.0, 0.05) * (1.0 - smooth(span(now.since(falls(now)) - 0.42, 0.35, 0.3))) } else { 0.0 };
        for sit in &hall.sitters {
            let late = sit.row / 30.0;
            let (l, r) = if now.stopped() { (0.0, 0.0) } else { (LastAct::folded(&self.folds[0], at, late), LastAct::folded(&self.folds[1], at, late)) };
            // There's one who has them the wrong way round, and late.
            let (l, r) = if sit.who == DENNIS_IS { (LastAct::folded(&self.folds[1], at, late + 0.20), LastAct::folded(&self.folds[0], at, late + 0.20)) } else { (l, r) };
            sit.ears[0].fold(l.max(shock), eye, out);
            sit.ears[1].fold(r.max(shock), eye, out);
        }
    }

    /// The boxes' lamps, lit as far up as the song is there.
    fn lit(&self, hall: &Hall, now: &Now, out: &mut Mesh, dots: &mut Vec<Dot>) {
        for c in &hall.cells {
            let k = (self.level[c.band.min(19)] * 4.7 - c.tier as f32).clamp(0.0, 1.0);
            let k = if now.stopped() { 0.0 } else { k * k };
            out.push(quad(c.pts, c.toward, color(mix([40, 7, 14], [255, 206, 116], k)).unlit()));
            dots.push(Dot { at: c.lamp, r: 0.034, c: mix([96, 30, 18], [255, 240, 190], k) });
            if k > 0.03 && !now.small {
                moving_rail(out, c, k);
            }
        }
    }

    /// The curtain, her dying, and her not being dead: from the audience.
    fn head_on(&mut self, s: &mut Stage, camera: &mut Camera, now: &Now) {
        let go = now.go;
        let up = curtain_up(now);
        let her = act(now, now.c);
        let slide = now.into * 0.16;
        let cam = match (now.shot, self.small) {
            (CURTAIN, false) => looks([0.0, 2.75, lerp(-8.45, -8.15, smooth(now.into / 4.4))], [0.0, 2.17, 0.0], 41.0),
            (CURTAIN, true) => looks([0.0, 2.6, -8.0], [0.0, 2.45, 0.0], 38.0),
            (DIES, false) => looks([-0.40 + slide * 1.4, 2.35, -3.05], [0.03, 3.02, 0.5], 41.0),
            (DIES, true) => looks([0.0, 2.2, -3.8], [0.0, 2.72, 0.9], 41.0),
            // From down in the pit, and up out of it as she comes up.
            (_, false) => { let k = if now.shot == WAITS { 0.8 } else { smooth(now.into / 3.0) }; looks([0.08 - slide * 0.25, lerp(1.78, 2.05, k), lerp(-3.34, -3.26, k)], [0.0, lerp(2.80, 2.84, k), 0.5], 47.0) }
            _ => looks([0.0, 2.2, -4.6], [0.0, 2.45, 0.9], 41.0),
        };
        s.ground([10, 5, 10]);
        let mut moving = Mesh::new();
        let mut dots = Vec::new();
        rollers(&mut moving, now, self.small);
        ship(&mut moving, now);
        lightning(&mut moving, now);
        if up < 1.0 {
            curtain(&mut moving, now, up);
        }
        if up > 0.0 {
            let far = live::length(sub(her.q.at, cam.basis().0));
            her.build(&mut moving, if HER_SIZE * 1.17 * 640.0 / far > 185.0 { Level::Face } else { Level::Hero }, cam.basis().0, self.small);
        }
        board(&mut moving, says(now));
        self.ears(&self.front, now, cam.basis().0, &mut moving);
        self.lit(&self.front, now, &mut moving, &mut dots);
        let mut mice = Vec::new();
        self.pit(now, &mut moving, &mut mice);
        hands(now, &mut moving, &mut mice);
        let to = act(now, now.c - 0.1 / now.per).middle();
        let kick = (-now.kick * 6.0).exp() * now.heart;
        let mut lamps = vec![
            lamp([0.0, 5.4, -9.0], if up > 0.4 { to } else { [0.0, 2.5, 0.0] }, [255, 244, 222], 0.60 + 0.45 * go.cue.loud, 6.6, 40.0),
        ];
        lamps.extend(wash(now));
        lamps.extend([
            lamp([-1.0, 0.95, -0.9], [-0.5, 2.8, 1.6], [255, 160, 74], 0.22 + 0.55 * kick, 62.0, 7.0),
            lamp([1.0, 0.95, -0.9], [0.5, 2.8, 1.6], [255, 160, 74], 0.22 + 0.55 * kick, 62.0, 7.0),
            // What there is of all that on whoever's watching.
            lamp([0.0, 2.6, 1.0], [0.0, 1.6, -6.0], [190, 226, 236], 0.9 * up.max(0.35), 62.0, 14.0),
            lamp([0.0, 5.4, -4.5], [0.0, 3.4, 0.0], [255, 206, 138], 0.85, 46.0, 12.0),
        ]);
        let shot = Shot {
            cam,
            fixed: &self.front.fixed,
            moving,
            mice,
            around: BY_NIGHT,
            sun: None,
            front: [0.20, 0.16, 0.14],
            floor: None,
            shadow: None,
            lamps,
            beams: 1,
            haze: 0.035,
            fog: None,
            screens: [self.painted.as_ref(), None],
            dots,
        };
        camera.film(s, &shot);
        self.shines(s, &cam, now);
        if !self.small {
            s.corners(0.35);
        }
    }

    /// What shines of the stage: its footlights, and her stones on the snare.
    fn shines(&self, s: &mut Stage, cam: &Cam, now: &Now) {
        let kick = (-now.kick * 6.0).exp() * now.heart;
        for i in 0..if self.small { 0 } else { SHELLS } {
            if let Some((p, m)) = live::onto(cam, s, [shell_x(i), DECK + 0.10, 0.02]) {
                s.glow.spot(p, m * (0.22 + 0.10 * kick), light([255, 176, 84], 0.25 + 0.55 * kick));
            }
        }
        if !self.small && curtain_up(now) >= 1.0 {
            let her = act(now, now.c);
            let stone = Stood::of(&her.hopped(), true).at([0.0, 0.955, -0.225]);
            if let Some((p, m)) = live::onto(cam, s, stone).filter(|_| her.q.tip.abs() < 0.6) {
                let k = (-now.snap * 7.0).exp();
                s.glint(p, m * (0.10 + 0.34 * k), 4, 0.25, [1.0 * k, 0.85 * k, 0.75 * k]);
            }
        }
        s.develop();
    }

    /// The first row, from close to and in front: nothing in their faces moves, whatever their ears do. There's one who has it wrong, and whoever's
    /// beside him sees to it without looking.
    fn manners(&mut self, s: &mut Stage, camera: &mut Camera, now: &Now) {
        let go = now.go;
        let slide = smooth(now.into / 3.2);
        let cam = if self.small { looks([-0.02, 1.52, -2.0], [0.02, 1.29, -3.5], 41.0) } else { looks([lerp(-0.12, 0.05, slide), 1.53, -1.93], [lerp(-0.05, 0.04, slide), 1.28, -3.5], 41.0) };
        let eye = cam.basis().0;
        s.ground([16, 5, 9]);
        let mut moving = Mesh::new();
        let mut dots = Vec::new();
        self.ears(&self.row, now, eye, &mut moving);
        self.lit(&self.row, now, &mut moving, &mut dots);
        // When he's had enough of it.
        let holds = smooth(span(now.since(now.count(0.45)), 0.0, 0.30));
        let (z, y) = row_at(0);
        let t = go.clock();
        let mut den = dennis([0.0, y - 0.02, z + 0.08], PI).moved(super::moves::Move::Stand, 0.0, t, Detail::Face);
        // Keen: he nods to it as well.
        (den.pose.nod, den.pose.ears) = (0.03 + 0.13 * (-now.kick * 5.0).exp() * now.heart, 0.35);
        den.pose.hop = 0.02 * (-now.kick * 6.0).exp();
        den.pose.yaw = 0.22 * holds * (1.0 - smooth(span(now.since(now.count(0.45)), 0.75, 0.2)));
        den.pose.tilt = -0.07 * holds;
        let still = |x: f32, scale: f32, fur: Rgb, props: Vec<Prop>| {
            let mut q = rest([x, y - 0.04, z], PI);
            (q.scale, q.ears) = (scale, 0.35);
            Mouse { pose: q, fur, detail: Detail::Face, props }
        };
        let blinks = |who: u32| { let k = (t * 0.45 + who as f32 * 0.37).fract(); if k < 0.05 { hop(k / 0.05) } else { 0.0 } };
        let mut gent = still(0.545, 1.10, [104, 92, 96], Vec::new());
        let mut lady = still(-0.535, 1.0, [196, 164, 140], Vec::new());
        gent.pose.blink = blinks(1);
        lady.pose.blink = blinks(2);
        den.pose.blink = blinks(5).max(if holds > 0.95 && (now.since(now.count(0.45)) * 2.2).fract() < 0.16 { 1.0 } else { 0.0 });
        // His ear, between finger and thumb.
        let held = Stood::of(&den.pose, true).at([-0.155, 1.05, -0.02]);
        let mine = within(&gent.pose, held);
        paws::arms_of(&mut gent.pose, [paw([0.20, 0.34, -0.20], DOWNISH, OPEN).toward(paw(mine, [-0.6, -0.4, 0.5], FIST), holds), paw([0.20, 0.34, -0.20], DOWNISH, OPEN)]);
        let page = paw([0.13, 0.56, -0.31], [-1.0, 0.2, 0.2], FIST);
        paws::arms_of(&mut lady.pose, both(page));
        let (k, n) = (LastAct::folded(&self.folds[0], go.at, 0.0), LastAct::folded(&self.folds[1], go.at, 0.0));
        let (dk, dn) = (LastAct::folded(&self.folds[0], go.at, 0.13), LastAct::folded(&self.folds[1], go.at, 0.13));
        let (k, n, dk, dn) = if now.stopped() { (0.0, 0.0, 0.0, 0.0) } else { (k, n, dk, dn) };
        // On the kick everybody's left ear goes, and his right; until it can't.
        let his = [dn.max(dk * holds), dk * (1.0 - holds)];
        for (i, (m, ears)) in [(&gent, [k, n]), (&den, his), (&lady, [k, n])].into_iter().enumerate() {
            self.close(m, ears, 700 + 3 * i as u16, i, eye, &mut moving);
        }
        worn(&mut moving, &gent.pose, [22, 20, 32], Some([250, 246, 236]), 712, self.small);
        worn(&mut moving, &lady.pose, [132, 22, 96], None, 714, self.small);
        if !self.small {
            pearls(&mut moving, &Stood::of(&lady.pose, false));
        }
        programme(&mut moving, &Stood::of(&lady.pose, false));
        let kick = (-now.kick * 6.0).exp() * now.heart;
        let [a, b] = wash(now);
        let from = |l: Spot, x: f32, k: f32| Spot { rgb: l.rgb.map(|c| c * k), ..lamp([x, 2.6, -1.4], [0.0, 1.4, -3.5], [255; 3], 1.0, 60.0, 9.0) };
        let lamps = vec![
            // It's bright where they are, and not much further.
            lamp([0.5, 2.6, -1.2], [0.0, 1.3, -3.5], [255, 236, 208], 0.62, 46.0, 5.2),
            lamp([0.0, 0.9, -1.5], [0.0, 1.4, -3.5], [255, 158, 74], 0.30 + 0.40 * kick, 60.0, 5.0),
            from(a, -2.6, 0.42),
            from(b, 2.6, 0.42),
            lamp([0.0, 5.6, -5.4], [0.0, 1.0, -5.4], [255, 176, 92], 0.20, 70.0, 12.0),
        ];
        let shot = Shot {
            cam,
            fixed: &self.row.fixed,
            moving,
            mice: Vec::new(),
            around: BY_LAMPS,
            sun: None,
            front: [0.0; 3],
            floor: None,
            shadow: None,
            lamps,
            beams: 0,
            haze: 0.0,
            fog: None,
            screens: [self.painted.as_ref(), None],
            dots,
        };
        camera.film(s, &shot);
        if !self.small {
            s.corners(0.4);
        }
    }

    /// `m` as faces of its own in the place's light, with ears that fold one at a time.
    fn close(&mut self, m: &Mouse, ears: [f32; 2], id: u16, which: usize, eye: V3, out: &mut Mesh) {
        let level = if self.small { Level::Mid } else { Level::Face };
        let mesh = built(m, level, true);
        // Which of its faces are its ears': the ones that go when they do.
        let known = self.ears_of.iter().position(|(w, n, _)| (*w, *n) == (which, mesh.len()));
        let known = known.unwrap_or_else(|| {
            let mut down = m.clone();
            down.pose.ears = if m.pose.ears > -0.5 { -1.0 } else { 1.0 };
            let down = built(&down, level, true);
            let head = Stood::of(&m.pose, true);
            let same = down.len() == mesh.len();
            let is = mesh.iter().enumerate().map(|(i, f)| {
                let mid = mul(add(f.pts[0], f.pts[2]), 0.5);
                same && down.get(i).is_some_and(|d| (0..4).any(|k| live::length(sub(d.pts[k], f.pts[k])) > 1e-3))
                    && [0.15f32, -0.15].iter().any(|x| live::length(sub(mid, head.at([*x, 0.985, 0.01]))) < 0.16 * m.pose.scale)
            }).collect();
            if self.ears_of.len() > 11 {
                self.ears_of.clear();
            }
            self.ears_of.push((which, mesh.len(), is));
            self.ears_of.len() - 1
        });
        let is = &self.ears_of[known].2;
        out.extend(mesh.into_iter().zip(is).filter(|(f, ear)| !**ear && faces_us(f, eye)).map(|(f, _)| Face { id, ..f }));
        let head = Stood::of(&m.pose, true);
        for (i, side) in [1.0f32, -1.0].into_iter().enumerate() {
            Flap::new(&head, side, m.fur, id + 1 + i as u16, if self.small { 8 } else { 28 }, false).fold(ears[i], eye, out);
        }
    }

    /// From straight over it, where the ropes are: she goes round, the two with the mattress go to and fro after her, and the sea's turned by hand.
    fn above(&mut self, s: &mut Stage, camera: &mut Camera, now: &Now) {
        let go = now.go;
        let d = smooth(now.into / 2.6);
        let eye = [0.0, if self.small { 7.6 } else { lerp(8.7, 8.2, d) }, 1.42];
        let cam = Cam::up(eye, [0.0, 0.0, 1.44], [0.0, 0.0, 1.0], 41.0, 640, 480);
        s.ground([12, 7, 12]);
        let mut moving = Mesh::new();
        rolled(&mut moving, now, self.small, true);
        let her = act(now, now.c);
        her.build(&mut moving, Level::Face, eye, self.small);
        let mut mice = Vec::new();
        self.pit(now, &mut moving, &mut mice);
        hands(now, &mut moving, &mut mice);
        cranks(now, &mut moving, &mut mice);
        let to = act(now, now.c - 0.1 / now.per).middle();
        let mut lamps = vec![lamp([0.0, 9.5, 1.2], to, [255, 246, 226], 1.15 + 0.4 * go.cue.loud, 10.5, 30.0)];
        lamps.extend(wash(now).map(|l| Spot { rgb: l.rgb.map(|c| c * 1.5), ..lamp([l.at[0], 6.4, 2.2], [0.0, DECK, 1.9], [255; 3], 1.0, 60.0, 30.0) }));
        lamps.push(lamp([0.0, 1.5, -1.6], [0.0, 1.2, 1.0], [255, 160, 74], 0.35, 70.0, 3.6));
        lamps.push(lamp([0.0, 5.0, -1.4], [0.0, 0.0, -1.0], [255, 196, 120], 1.3, 50.0, 9.0));
        let shot = Shot {
            cam,
            fixed: &self.works,
            moving,
            mice,
            around: BY_NIGHT,
            sun: None,
            front: [0.10, 0.08, 0.08],
            floor: None,
            shadow: None,
            lamps,
            beams: 0,
            haze: 0.0,
            fog: None,
            screens: [self.painted.as_ref(), None],
            dots: Vec::new(),
        };
        camera.film(s, &shot);
        if !self.small {
            s.corners(0.45);
        }
    }

    /// From behind her: the whole house, lit as far up as the song is, and every ear in it. Over she goes.
    fn answered(&mut self, s: &mut Stage, camera: &mut Camera, now: &Now) {
        let go = now.go;
        let since = now.since(falls(now));
        let thump = since - 0.42;
        let shake = if thump > 0.0 { 0.05 * (-thump * 7.0).exp() * (thump * 60.0).sin() } else { 0.0 };
        let d = smooth(now.into / 3.4);
        let cam = looks([lerp(1.70, 1.35, d), 3.75 + shake, lerp(4.9, 4.6, d)], [lerp(-0.55, -0.35, d), 1.75 + shake, -6.0], if self.small { 46.0 } else { 51.0 });
        let eye = cam.basis().0;
        s.ground([22, 6, 10]);
        let mut moving = Mesh::new();
        let mut dots = Vec::new();
        self.ears(&self.house, now, eye, &mut moving);
        self.lit(&self.house, now, &mut moving, &mut dots);
        let her = act(now, now.c);
        her.build(&mut moving, Level::Hero, eye, self.small);
        // It hangs by what it hangs by.
        let since_fall = if thump > 0.0 { thump } else { 9.0 };
        let since_back = go.at - self.fell;
        let drop = [since_fall, if since_back > 0.0 { since_back } else { 9.0 }].into_iter().map(|t| if t < 6.0 { 1.0 * span(t, 0.0, 0.09).powi(2) * (-t * 0.8).exp() * (0.55 + 0.45 * (t * 7.0).cos()) } else { 0.0 }).fold(0.0, f32::max);
        chandelier(&mut moving, &mut dots, drop, go.clock(), now.small);
        let mut mice = Vec::new();
        self.pit(now, &mut moving, &mut mice);
        catchers(now, &her, &mut moving, &mut mice);
        let kick = (-now.kick * 6.0).exp() * now.heart;
        let to = act(now, now.c - 0.1 / now.per).middle();
        let all = self.level.iter().sum::<f32>() / 20.0;
        let mut lamps = vec![
            // In our eyes, nearly: it's from up at the back.
            lamp([0.0, 5.6, -10.4], to, [255, 244, 222], 1.0 + 0.5 * go.cue.loud, 6.8, 40.0),
            lamp([0.0, 3.4, 0.4], [0.0, 0.7, -6.0], [255, 206, 176], 2.0 + 0.6 * kick, 42.0, 30.0),
            lamp([0.0, 5.6 - drop, -5.2], [0.0, 9.0, -5.2], [255, 176, 92], 0.6 + 1.0 * all, 74.0, 9.0),
        ];
        // What's upstage is on her back.
        lamps.extend(wash(now).map(|l| Spot { rgb: l.rgb.map(|c| c * 1.5), ..lamp([l.at[0] * 1.2, 5.2, 5.4], [0.0, 1.6, 0.6], [255; 3], 1.0, 50.0, 12.0) }));
        let shot = Shot {
            cam,
            fixed: &self.house.fixed,
            moving,
            mice,
            around: BY_LAMPS,
            sun: None,
            front: [0.06, 0.05, 0.07],
            floor: None,
            shadow: None,
            lamps,
            beams: 1,
            haze: 0.045,
            fog: None,
            screens: [self.painted.as_ref(), None],
            dots,
        };
        camera.film(s, &shot);
        if !self.small {
            // The boxes that are lit shine.
            for c in &self.house.cells {
                let k = (self.level[c.band.min(19)] * 4.7 - c.tier as f32).clamp(0.0, 1.0);
                if k > 0.1 && !now.stopped() && let Some((p, m)) = live::onto(&cam, s, mul(add(c.pts[0], c.pts[2]), 0.5)) {
                    s.glow.spot(p, m * 0.95, light([255, 160, 62], 0.26 * k * k));
                }
            }
            for i in 0..SHELLS {
                if let Some((p, m)) = live::onto(&cam, s, [shell_x(i), DECK + 0.08, -0.05]) {
                    s.glow.spot(p, m * (0.30 + 0.12 * kick), light([255, 176, 84], 0.45 + 0.5 * kick));
                }
            }
            s.develop();
            s.corners(0.35);
        }
    }

    /// Her chin on the edge of the stage, and all that dress behind her. Her eyes are shut. If it's over, they open.
    fn the_end(&mut self, s: &mut Stage, camera: &mut Camera, now: &Now) {
        let go = now.go;
        let cam = if self.small { looks([0.0, 1.56, -1.95], [0.0, 1.46, 0.2], 41.0) } else { looks([0.10 - 0.02 * now.into, 1.62, lerp(-2.05, -1.76, smooth(now.into / 3.6))], [0.0, lerp(1.50, 1.45, smooth(now.into / 3.6)), 0.2], 41.0) };
        let eye = cam.basis().0;
        s.ground([10, 5, 10]);
        let mut moving = Mesh::new();
        let k = smooth(span(now.since(now.count(0.25)), 0.0, 0.7));
        dropped(&mut moving, now, 1.0 - k, 2.1, true);
        let her = act(now, now.c);
        let warm = if go.over { smooth(span(now.since(now.count(0.45)), 0.0, 0.5)) } else { 0.0 };
        self.prone(&her, warm, eye, &mut moving);
        roses(&mut moving, now, &Stood::of(&her.q, true));
        let line = if go.over { Line::Over } else { Line::Tomorrow };
        let said = now.since(now.count(0.45)) > if go.over { 0.1 } else { -0.1 };
        board_at(&mut moving, said.then_some(line), [0.0, 1.035, -0.22], [0.72, 0.105]);
        let kick = (-now.kick * 6.0).exp() * now.heart;
        let lamps = vec![
            lamp([0.55, 3.2, -3.6], [0.0, 1.5, 0.1], [255, 244, 226], 0.88 + 0.06 * warm, 24.0, 12.0),
            lamp([-0.75, 1.15, -0.75], [0.0, 1.6, 0.2], [255, 160, 74], 0.28 + 0.22 * kick + 0.08 * warm, 62.0, 5.0),
            lamp([0.75, 1.15, -0.75], [0.0, 1.6, 0.2], [255, 160, 74], 0.28 + 0.22 * kick + 0.08 * warm, 62.0, 5.0),
            lamp([-2.0, 4.2, -0.2], [0.0, 1.4, 1.2], [120, 90, 214], 0.9, 50.0, 12.0),
            lamp([2.0, 4.2, -0.2], [0.0, 1.4, 1.2], [46, 170, 176], 0.9, 50.0, 12.0),
        ];
        let shot = Shot {
            cam,
            fixed: &self.front.fixed,
            moving,
            mice: Vec::new(),
            around: BY_NIGHT,
            sun: None,
            front: [0.0; 3],
            floor: None,
            shadow: None,
            lamps,
            beams: 0,
            haze: 0.0,
            fog: None,
            screens: [self.painted.as_ref(), None],
            dots: Vec::new(),
        };
        camera.film(s, &shot);
        self.shines(s, &cam, now);
        if !self.small {
            s.corners(0.45);
        }
    }

    /// Her, on her front: her face as close as it's going to be, and her dress stood up behind it.
    fn prone(&mut self, her: &Diva, warm: f32, eye: V3, out: &mut Mesh) {
        let mut her = Diva { q: her.q, props: Vec::new(), ..*her };
        if warm > 0.0 {
            her.props = vec![Prop::Smile, Prop::Lids(35), Prop::Cheeks((90.0 * warm) as u8)];
        }
        let q = her.q;
        let who = Mouse { pose: q, fur: HER_FUR, detail: Detail::Face, props: std::mem::take(&mut her.props) };
        let mut all = Mesh::new();
        // All of her that's not under the dress.
        let (body, head) = (Stood::of(&q, false), Stood::of(&q, true));
        let feet = body.at([0.0, 0.30, 0.0]);
        let up = live::unit(sub(body.at([0.0, 1.0, 0.0]), body.at([0.0; 3])));
        all.extend(built(&who, if self.small { Level::Hero } else { Level::Face }, true).into_iter().filter(|f| dot(sub(f.pts[0], feet), up) > 0.0).map(|f| Face { id: 900, ..f }));
        her.gown(&mut all, &q, self.small);
        bodice(&mut all, &body, self.small);
        tiara(&mut all, &head);
        out.extend(all.into_iter().filter(|f| faces_us(f, eye)));
    }
}

/// Whether a face is to be seen from `eye` at all.
fn faces_us(f: &Face, eye: V3) -> bool {
    dot(f.n, sub(eye, f.pts[0])) > 0.0
}

/// Where a place is, as whoever stands as `q` does has it: out from their left, up, and behind them.
fn within(q: &Squeak, p: V3) -> V3 {
    let Stood([o, a, b, c]) = Stood::of(q, false);
    let d = sub(p, o);
    // They aren't square to each other when it's squashed, but near enough for an arm.
    [a, b, c].map(|w| dot(d, w) / dot(w, w).max(1e-6))
}

/// A box's front, `k` of the way lit.
fn moving_rail(out: &mut Mesh, c: &Cell, k: f32) {
    out.push(quad(c.rail, c.toward, color(mix([70, 34, 30], [255, 196, 92], k)).unlit()));
}

/// The light there is anyway, seen from the house.
const BY_NIGHT: [[f32; 3]; 6] = [[0.27, 0.20, 0.25], [0.27, 0.20, 0.25], [0.26, 0.21, 0.26], [0.22, 0.13, 0.12], [0.10, 0.08, 0.10], [0.33, 0.25, 0.28]];

/// And seen from the stage.
const BY_LAMPS: [[f32; 3]; 6] = [[0.24, 0.13, 0.13], [0.24, 0.13, 0.13], [0.30, 0.17, 0.13], [0.14, 0.08, 0.09], [0.30, 0.17, 0.15], [0.10, 0.07, 0.10]];

/// The two colors the stage is lit in from its sides: they change places every four counts, over half of one.
fn wash(now: &Now) -> [Spot; 2] {
    let b = now.go.beats() / 4.0;
    let k = smooth(span(b.fract(), 0.0, 0.12));
    let k = if b as u32 % 2 == 0 { k } else { 1.0 - k };
    let (teal, violet) = ([46, 170, 176], [138, 84, 214]);
    [lamp([-2.6, 5.6, -0.6], [0.8, 1.6, 4.0], mix(violet, teal, k), 1.25, 56.0, 30.0), lamp([2.6, 5.6, -0.6], [-0.8, 1.6, 4.0], mix(teal, violet, k), 1.25, 56.0, 30.0)]
}

// --- What happens ----------------------------------------------------------------------------------------------------------------------------

/// How far up the curtain is.
fn curtain_up(now: &Now) -> f32 {
    if now.shot != CURTAIN { 1.0 } else { span(now.since(now.count(0.44)), 0.0, 0.85) }
}

/// The count she goes over on, in the shot from behind her.
fn falls(now: &Now) -> f32 {
    now.count(0.45)
}

/// What the board says, as it happens.
fn says(now: &Now) -> Option<Line> {
    if now.stopped() {
        return Some(Line::Waiting);
    }
    match now.shot {
        CURTAIN if now.since(now.count(0.44) + 1.0) < 0.0 => Some(Line::Artist),
        CURTAIN => Some(Line::Dying),
        DIES => Some(if now.c < 2.0 { Line::Dying } else { Line::Still }),
        NOT_YET => {
            let up = gets_up(now);
            if now.c < peeps(now) + 0.8 { None } else if now.c < up { Some(Line::NotYet) } else { Some(Line::Better) }
        }
        _ => Some(Line::Still),
    }
}

/// When she looks over the top of herself, and when she's up again.
fn peeps(now: &Now) -> f32 {
    now.count(0.28)
}

fn gets_up(now: &Now) -> f32 {
    now.count(0.72)
}

/// Where a stagger leaves her: never where she was.
fn stagger(n: f32) -> f32 {
    const TO: [f32; 8] = [-0.10, 0.52, -0.34, 0.62, 0.05, -0.58, 0.30, -0.46];
    TO[n.rem_euclid(8.0) as usize % 8]
}

const CLUTCH: Paw = paw([0.34, 0.40, -0.16], [1.0, -0.2, 0.4], FIST);
const BROW: Paw = paw([0.11, 0.95, -0.13], [1.0, 0.4, 0.0], OPEN);
const FLUNG: Paw = paw([0.56, 0.74, -0.10], [0.0, -1.0, 0.3], OPEN);
const HIGH: Paw = paw([0.40, 0.95, -0.08], [1.0, 0.0, 0.0], OPEN);
const HEART: Paw = paw([0.04, 0.56, -0.27], DOWNISH, OPEN);

/// Her, `c` counts into the shot.
fn act(now: &Now, c: f32) -> Diva {
    let c = c.max(0.0);
    let from = match now.shot {
        CURTAIN | ANSWER => 2.0,
        DIES => 5.0,
        _ => 0.0,
    };
    let n = (c + from).floor();
    let since = (c + from - n) * now.per;
    // A stagger's four pictures long, and a little too far.
    let k = past(span(since, 0.0, 0.15), 1.9);
    let (a, b) = (stagger(n - 1.0), stagger(n));
    let mut her = Diva::standing([lerp(a, b, k) * now.heart, DECK, 0.85]);
    let way = (b - a).signum();
    let far = (b - a).abs().min(1.0) * now.heart;
    let q = &mut her.q;
    // Her head and her hem get there after she does.
    her.swing = (-way * 0.24 * far * rung(since - 0.05, 1.7, 3.6) * span(since, 0.0, 0.05), 0.05 * rung(since, 2.1, 4.0));
    q.list = -way * 0.13 * far * rung(since, 1.5, 4.2);
    q.sway = -way * 0.16 * far * rung(since - 0.05, 1.6, 4.0);
    q.tilt = way * (0.10 + 0.22 * far * rung(since - 0.08, 1.4, 3.5));
    q.squash = 1.0 - 0.10 * now.heart * (-since * 8.0).exp();
    let wail = singing(now);
    q.jaw = wail;
    q.nod = -0.10 - 0.20 * wail;
    q.ears = 0.35 - 0.8 * (-since * 6.0).exp() * now.heart;
    // One hand's for the sword. The other's for her brow, her heart, and whoever's up in the top tier.
    let pose = |n: f32| match n.rem_euclid(4.0) as u32 { 0 => FLUNG, 1 => BROW, 2 => HIGH, _ => HEART };
    let right = pose(n - 1.0).toward(pose(n), out(span(since, 0.02, 0.24)));
    paws::arms_of(q, [CLUTCH, right]);
    q.blink = if n.rem_euclid(4.0) as u32 == 1 { smooth(span(since, 0.05, 0.12)) } else { 0.0 };
    match now.shot {
        // There's a curtain where she's going to be.
        CURTAIN => {
            let come = smooth(span((c - now.count(0.44)) * now.per, 0.55, 0.60));
            her.q.at[2] = lerp(1.78, 0.85, come);
            her.swing.1 += 0.10 * hop(come);
        }
        // Round and round, her face to the ropes.
        WORKS => {
            let (s, k) = (c * 0.9).sin_cos();
            her.q.at = [0.42 * s, DECK, 1.05 + 0.24 * k];
            (her.q.facing, her.q.list, her.q.sway) = (-c * PI * 0.62, 0.0, 0.10);
            (her.q.nod, her.q.bend, her.q.tilt, her.q.jaw) = (-1.05, -0.22, 0.0, singing(now).max(0.5));
            her.swing = (0.05 * (c * PI).sin(), 0.0);
            paws::arms_of(&mut her.q, [FLUNG, FLUNG]);
        }
        // Not dying, there being nothing to die to: she looks to one of them, and to the other.
        WAITS => {
            let t = now.into;
            her.q = Squeak { scale: HER_SIZE, ears: 0.5, ..rest([0.0, DECK, 0.85], 0.0) };
            (her.swing, her.q.nod) = ((0.0, 0.0), 0.16);
            her.q.yaw = 0.42 * (smooth(span(t, 0.5, 0.25)) - 2.0 * smooth(span(t, 1.6, 0.30)) + smooth(span(t, 2.9, 0.25)));
            her.q.blink = [0.35f32, 1.5, 2.8, 4.1].iter().map(|b| hop(span(t, *b, 0.16))).fold(0.0, f32::max);
            // Her fingers drum on her hip.
            let drums = 0.014 * (t * 21.0).sin() * if (t * 0.9).fract() < 0.45 { 1.0 } else { 0.0 };
            paws::arms_of(&mut her.q, [CLUTCH, CLUTCH.up([0.0, drums, 0.0])]);
        }
        THE_END => {
            // Down on her front, and her face up.
            her.q = rest([0.0, DECK + 0.02, 1.04], 0.0);
            (her.q.scale, her.q.tip, her.q.nod, her.q.ears) = (HER_SIZE, -FRAC_PI_2, -FRAC_PI_2 - 0.02, 0.35);
            let breath = (now.go.clock() * 1.5).sin();
            (her.swing, her.sink, her.flat) = ((0.0, 0.0), 1.0, 0.0);
            her.q.at[1] += 0.006 * breath;
            her.q.tilt = 0.06;
            let open = now.since(now.count(0.45));
            // If it isn't over, only to see who's still there.
            let look = smooth(span(open, 0.75, 0.16)) - smooth(span(open, 1.75, 0.10));
            her.q.blink = if now.go.over { 1.0 - smooth(span(open, 0.0, 0.12)) } else { 1.0 - 0.62 * look };
            her.q.yaw = if now.go.over { 0.0 } else { 0.20 * (smooth(span(open, 1.05, 0.12)) - 2.0 * smooth(span(open, 1.38, 0.14)) + smooth(span(open, 1.72, 0.12))) };
            her.q.jaw = if now.go.over { 0.0 } else { 0.05 };
            paws::arms_of(&mut her.q, both(paw([0.34, 0.80, 0.10], DOWNISH, OPEN)));
        }
        // Down on her knees, and it takes her a while.
        DIES => her.sink = past(span((c - now.count(0.74)) * now.per, 0.0, 0.30), 1.6),
        ANSWER => {
            her.q.at[2] = 0.40;
            falling(&mut her, (c - falls(now)) * now.per);
        }
        NOT_YET => {
            let up = (c - gets_up(now)) * now.per;
            let k = past(span(up, 0.0, 0.34), 1.7);
            if up < 0.0 {
                over(&mut her, 1.0, now, (c - peeps(now)) * now.per);
            } else {
                her.q.at = [0.0, DECK, 0.85];
                (her.q.list, her.swing) = (0.0, (0.05 * (up * 5.0).sin() * (-up).exp(), 0.0));
                over(&mut her, 1.0 - k, now, 9.0);
                paws::arms_of(&mut her.q, [HIGH.toward(FLUNG, 0.5 + 0.5 * (up * 3.0).sin()), HIGH]);
                (her.q.jaw, her.q.blink, her.q.nod, her.q.tilt, her.q.bend) = (1.0, 0.0, -0.22, 0.10 * (up * 6.0).sin(), lerp(her.q.bend, 0.0, span(up, 0.0, 0.2)));
            }
        }
        _ => {}
    }
    her
}

/// How far her mouth's open: as loud as it is, and with a shake in it.
fn singing(now: &Now) -> f32 {
    if now.stopped() {
        return 0.25;
    }
    let t = now.go.clock();
    ((0.35 + 0.75 * now.go.cue.loud) * (0.80 + 0.20 * (t * 34.0).sin()) * (0.55 + 0.45 * (t * 2.1).sin().abs())).clamp(0.0, 1.0)
}

/// Over she goes, backward, `since` seconds after she began to.
fn falling(her: &mut Diva, since: f32) {
    if since < 0.0 {
        return;
    }
    // Slowly at first: there's time to see it coming.
    let k = span(since, 0.0, 0.42).powf(2.2);
    let bounce = if since > 0.42 { 0.10 * hop(span(since, 0.42, 0.22)) } else { 0.0 };
    laid(her, k - bounce);
    her.q.sway *= 1.0 - k;
    her.q.list *= 1.0 - k;
    paws::arms_of(&mut her.q, [CLUTCH.toward(HIGH, k), HIGH]);
    (her.q.jaw, her.q.blink) = (1.0 - 0.8 * span(since, 0.5, 0.3), span(since, 0.6, 0.1));
}

/// Tipped back `k` of the way from standing to lying: her hem's to the audience, and her dress as flat as it goes.
fn laid(her: &mut Diva, k: f32) {
    her.q.tip = FRAC_PI_2 * k;
    her.flat = k.clamp(0.0, 1.0);
    let hem = HEM * HER_SIZE * (1.0 - 0.42 * her.flat);
    her.q.at[1] = DECK + hem * her.q.tip.sin().max(0.0) - 0.05 * k;
    her.q.at[2] = lerp(her.q.at[2], her.q.at[2] - 0.30, k);
}

/// On her back with her feet to us, `k` of the way there: they keep time, one on the kick and the other on the snare. `looks` is how long she's
/// been coming up to see whether anybody's looking.
fn over(her: &mut Diva, k: f32, now: &Now, looks: f32) {
    if k > 0.9 {
        her.q.at[0] = 0.0;
        (her.q.list, her.q.sway, her.swing, her.q.squash, her.q.tilt) = (0.0, 0.0, (0.0, 0.0), 1.0, 0.0);
    }
    laid(her, k);
    let up = smooth(span(looks, 0.0, 0.55));
    // Her ears first. Then the rest of her down as far as the eyes; she looks one way and the other; and nobody says anything.
    let more = smooth(span(looks, 0.75, 0.25));
    her.q.bend = lerp(-0.25, lerp(1.10, 1.42, more), up) * k;
    her.q.nod = lerp(-0.5, 0.10, up) * k;
    her.q.yaw = 0.42 * (smooth(span(looks, 1.15, 0.14)) - 2.0 * smooth(span(looks, 1.55, 0.18)) + smooth(span(looks, 2.0, 0.16)));
    (her.q.jaw, her.q.blink, her.q.ears) = (0.0, if up > 0.3 { 0.0 } else { 1.0 }, lerp(-0.6, 0.9, up));
    her.armed = k < 0.5;
    // Her paws come over the edge of it with her, as they would over a wall.
    if k > 0.9 {
        let top = her.q.at[1] + HEM * HER_SIZE * (1.0 - 0.42 * her.flat);
        let (q, z) = (her.hopped(), her.q.at[2]);
        let over = |side: f32| { let p = within(&q, [side * 0.40, top + 0.05 - 0.35 * (1.0 - up), z + 0.02]); paw([p[0] * side, p[1], p[2]], [0.0, -0.3, 1.0], OPEN) };
        paws::arms_of(&mut her.q, [over(1.0), over(-1.0)]);
    }
    let foot = |since: f32| if now.stopped() { 0.0 } else { (-since * 7.0).exp() };
    her.feet = [foot(now.kick), foot(now.snap)];
}

/// The pit: the conductor, three fiddles, two horns, Walt's bass and Dot's drums.
impl LastAct {
    fn pit(&self, now: &Now, moving: &mut Mesh, mice: &mut Vec<Mouse>) {
        let stopped = now.stopped();
        let b = now.go.beats();
        let small = self.small;
        // The rail round it, and its desks' lamps.
        if !small {
            for i in 0..7 {
                let x = (i as f32 - 3.0) * 0.62;
                if i != 3 {
                    moving.extend(slab([x - 0.16, 0.60, -1.52], [x + 0.16, 0.86, -1.50], color([60, 34, 24])));
                    moving.push(quad([[x - 0.14, 0.64, -1.49], [x + 0.14, 0.64, -1.49], [x + 0.14, 0.84, -1.47], [x - 0.14, 0.84, -1.47]], [0.0, 0.2, 1.0], color([255, 236, 190]).unlit()));
                }
            }
        }
        // The conductor, his back to us: down on the beat, and out, and up.
        let mut q = rest([0.0, 0.42, -2.15], PI);
        let beat = if stopped { 0.75 } else { b.fract() };
        let up = if beat < 0.5 { smooth(beat * 2.0) } else { 1.0 - ((beat - 0.5) * 2.0).powi(3) };
        let reach = 0.10 + 0.20 * now.go.cue.loud;
        let arm = |side: f32| paw([0.34 + reach * (0.6 + 0.4 * up * side), 0.60 + (0.22 + reach) * up, -0.24], [0.4, -1.0, 0.2], FIST);
        paws::arms_of(&mut q, [arm(-1.0), arm(1.0)]);
        (q.nod, q.ears, q.sway) = (-0.10 + 0.10 * up, 0.5, 0.06 * (b * PI / 2.0).sin());
        mice.push(Mouse { pose: q, fur: [118, 108, 104], detail: Detail::Hero, props: vec![Prop::Tailcoat, Prop::Baton] });
        // The fiddles' bows are all at one angle, and change every half beat.
        let stroke = (b * 2.0).floor();
        let along = if stopped { 0.5 } else { let k = smooth((b * 2.0).fract() * 1.3); if stroke.rem_euclid(2.0) < 1.0 { k } else { 1.0 - k } };
        for (i, x) in [-1.12f32, -0.72, -0.34].into_iter().enumerate() {
            let at = [x, 0.10 + 0.05 * (i % 2) as f32, -0.95 - 0.12 * (i % 2) as f32];
            let mut q = rest(at, 0.12 * x);
            q.scale = 0.95;
            (q.sway, q.tilt, q.ears) = (0.10 * (along - 0.5), 0.22, 0.2 + 0.5 * (b * PI + i as f32).sin());
            paws::arms_of(&mut q, [paw([0.34, 0.70, -0.24], DOWNISH, FIST), paw([lerp(0.16, 0.46, along), lerp(0.66, 0.56, along), -0.30], [0.6, -1.0, 0.3], FIST)]);
            fiddle(moving, &q, along);
            mice.push(Mouse { pose: q, fur: [[150, 138, 128], [104, 98, 96], [128, 112, 102]][i], detail: Detail::Chorus, props: vec![Prop::Tailcoat] });
        }
        // The horns go up when it's loud.
        let lift = smooth(span(now.go.cue.loud, 0.45, 0.35));
        for (i, x) in [0.42f32, 0.86].into_iter().enumerate() {
            let mut q = rest([x, 0.10, -0.95 - 0.10 * i as f32], 0.12 * x);
            q.scale = 0.95;
            (q.nod, q.squash) = (-0.10 - 0.30 * lift, 1.0 + 0.05 * (b * TAU).cos());
            paws::arms_of(&mut q, [paw([0.10, 0.62 + 0.12 * lift, -0.30], DOWNISH, FIST), paw([0.24, 0.52 + 0.12 * lift, -0.24], DOWNISH, FIST)]);
            horn(moving, &q, lift);
            mice.push(Mouse { pose: q, fur: [[142, 98, 66], [118, 112, 112]][i], detail: Detail::Chorus, props: vec![Prop::Tailcoat] });
        }
        // Walt: only his hands.
        // From in among them these two are nearer, and they're looking at what there is to see.
        let near = matches!(now.shot, NOT_YET | WAITS) && !small;
        let mut w = if near { walt([0.90, 0.36, -1.02], 0.75) } else { walt([1.62, 0.0, -1.0], 0.20) };
        w.props = vec![Prop::Bass, Prop::BowTie];
        let mut m = w.moved(super::moves::Move::Stand, 0.0, now.go.clock(), if near { Detail::Face } else { Detail::Hero });
        let pluck = if stopped { 0.0 } else { (-now.kick * 8.0).exp() };
        paws::arms_of(&mut m.pose, [paws::NECK.up([0.0, 0.05 * (b / 2.0).floor().rem_euclid(3.0) - 0.05, 0.0]), paws::PLUCK_A.toward(paws::PLUCK_B, pluck)]);
        if near {
            (m.pose.yaw, m.pose.nod) = (0.95, -0.22);
        }
        mice.push(m);
        // Dot, on her crate, and her two copper drums: one's the kick's and the other's the snare's.
        let at: V3 = if near { [-0.98, 1.16, -1.02] } else { [-1.72, 0.72, -0.85] };
        let mut m = drummer(at, if near { -0.75 } else { -0.20 }).moved(super::moves::Move::Stand, 0.0, now.go.clock(), Detail::Hero);
        if stopped {
            let shake = if now.go.stopped.is_some_and(|s| s > now.go.beat * 4.0) { 0.02 * (now.go.clock() * 46.0).sin() } else { 0.0 };
            paws::arms_of(&mut m.pose, both(paw([0.28, 0.96 + shake, -0.10], [1.0, 0.0, 0.0], FIST)));
            m.pose.ears = 1.0;
        } else {
            let hit = |since: f32| 1.0 - (-since * 9.0).exp();
            let down = |k: f32| paw([0.26, lerp(0.46, 0.90, k), -0.26], DOWNISH, FIST);
            paws::arms_of(&mut m.pose, [down(hit(now.kick)), down(hit(now.snap))]);
            m.pose.nod = 0.15 * (-now.kick * 8.0).exp();
            if near {
                (m.pose.yaw, m.pose.nod) = (-0.95, m.pose.nod - 0.24);
            }
        }
        for side in 0..2 {
            let h = hand(&m.pose, side);
            moving.extend(rod(h, add(h, [0.0, if stopped { 0.26 } else { 0.02 }, -0.26]), 0.010, color(CREAM)));
        }
        let (s, c) = m.pose.facing.sin_cos();
        mice.push(m);
        moving.extend(slab([at[0] - 0.26, 0.0, at[2] - 0.20], [at[0] + 0.26, at[1], at[2] + 0.23], color([150, 108, 66])));
        // In front of her, whichever way that is.
        for x in [-0.29f32, 0.29] {
            let (dx, dz) = (x * c - 0.42 * s, -x * s - 0.42 * c);
            moving.extend(live::drum([at[0] + dx, at[1] - 0.12, at[2] + dz], 0.25, 0.36, if small { 6 } else { 16 }, color([206, 112, 60]), color(CREAM)));
        }
    }
}

/// A fiddle under its chin, out over its left arm, and the bow across it, `along` of the way down its stroke.
fn fiddle(out: &mut Mesh, q: &Squeak, along: f32) {
    let on = Stood::of(q, false);
    let (chin, scroll): (V3, V3) = ([0.10, 0.665, -0.18], [0.42, 0.72, -0.34]);
    let at = |k: f32| lerp3(chin, scroll, k);
    let wood: Rgb = [206, 104, 34];
    out.extend(rod(on.at(at(0.0)), on.at(at(0.58)), 0.058 * q.scale, color(wood)));
    out.extend(rod(on.at(at(0.5)), on.at(at(1.15)), 0.014, color([60, 34, 20])));
    let across = live::unit([-0.80, -0.42, 0.12]);
    let mid = add(at(0.55), [0.0, 0.075, -0.03]);
    let slide = lerp(-0.22, 0.22, along);
    out.extend(rod(on.at(add(mid, mul(across, slide - 0.42))), on.at(add(mid, mul(across, slide + 0.42))), 0.0075, color(IVORY)));
}

/// A horn: a ring of brass, and its bell.
fn horn(out: &mut Mesh, q: &Squeak, lift: f32) {
    let on = Stood::of(q, false);
    let c: V3 = [0.10, 0.56 + 0.12 * lift, -0.33];
    let p = |i: usize| { let (s, k) = (TAU * i as f32 / 8.0).sin_cos(); on.at(add(c, [0.13 * s, 0.13 * k, 0.02 * s])) };
    for i in 0..8 {
        out.extend(rod(p(i), p(i + 1), 0.022, color(GILT)));
    }
    let ring = |r: f32, z: f32, i: usize| { let (s, k) = (TAU * i as f32 / 10.0).sin_cos(); on.at(add(c, [-0.17 + r * s, -0.02 + r * k * 0.95, z - 0.4 * r * k * lift])) };
    let mid = on.at(add(c, [-0.17, 0.0, 0.1]));
    for i in 0..10 {
        for (r0, z0, r1, z1, c) in [(0.03f32, 0.12f32, 0.07f32, 0.0f32, GILT), (0.07, 0.0, 0.17, -0.09, BRIGHT_GILT)] {
            let pts = [ring(r0, z0, i), ring(r0, z0, i + 1), ring(r1, z1, i + 1), ring(r1, z1, i)];
            let away = sub(mul(add(pts[0], pts[2]), 0.5), mid);
            out.push(quad(pts, away, color(c)));
            out.push(quad(pts, mul(away, -1.0), color(shade(c, 0.55))));
        }
    }
}

/// The two with the mattress: doubled over behind the wave, a count behind wherever she's gone.
fn hands(now: &Now, moving: &mut Mesh, mice: &mut Vec<Mouse>) {
    let x = |c: f32| act(now, c).q.at[0];
    let late = now.c - 1.0;
    let (a, b) = (x(late.floor()), x(late.floor() + 0.98));
    let k = smooth(span(late.rem_euclid(1.0), 0.0, 0.85));
    let mid = if late < 0.0 { x(0.0) } else { lerp(a, b, k) };
    let run = if now.stopped() { 0.0 } else { (now.c * TAU).sin() };
    let going = (b - a).signum();
    mattress(moving, [mid, DECK + 0.30 + 0.03 * run.abs(), 3.30], now.small);
    for (i, side) in [-1.0f32, 1.0].into_iter().enumerate() {
        let mut q = rest([mid + side * 0.86, DECK, 3.30], -side * FRAC_PI_2);
        (q.bend, q.nod) = (0.85, -0.55);
        let leg = |s: f32| Leg { swing: 0.7 * s * run * going * -side, splay: 0.1, knee: 0.5 + 0.4 * (s * run).max(0.0), tap: 0.0 };
        q.legs = [leg(1.0), leg(-1.0)];
        q.hop = 0.04 * run.abs();
        q.ears = -0.3 + 0.6 * run;
        paws::arms_of(&mut q, both(paw([0.20, 0.42, -0.34], DOWNISH, FIST)));
        mice.push(Mouse { pose: q, fur: [[118, 112, 112], [150, 138, 128]][i], detail: Detail::Chorus, props: vec![Prop::FlatCap([[44, 58, 92], [96, 66, 44]][i])] });
    }
}

/// Whoever turns the sea, one at each end of each roller that's seen, a handle in both hands.
fn cranks(now: &Now, moving: &mut Mesh, mice: &mut Vec<Mouse>) {
    let t = if now.stopped() { 0.0 } else { now.go.clock() };
    for (i, (z, y)) in ROLLERS.into_iter().take(2).enumerate() {
        for side in [-1.0f32, 1.0] {
            let way = if i % 2 == 0 { 1.0 } else { -1.0 };
            let (s, c) = (way * t * 1.9 + side).sin_cos();
            let mut q = rest([side * (2.72 + 0.36 * i as f32), DECK, z - 0.30], if side > 0.0 { -0.4 } else { 0.4 } + PI);
            let grip = [side * 2.62, y + 0.13 * s, z - 0.05 + 0.13 * c];
            let to = within(&q, grip);
            (q.nod, q.bend) = (0.1 - 0.25 * s, 0.10 + 0.10 * c);
            paws::arms_of(&mut q, [paw([to[0].max(0.02), to[1], to[2]], DOWNISH, FIST), paw([(-to[0]).max(0.02), to[1], to[2]], DOWNISH, FIST)]);
            moving.extend(rod([side * 2.50, y, z], [side * 2.62, y, z], 0.03, color(DEEP_GILT)));
            moving.extend(rod([side * 2.62, y, z], [side * 2.62, grip[1], grip[2]], 0.025, color(GILT)));
            mice.push(Mouse { pose: q, fur: [[150, 138, 128], [118, 112, 112]][i], detail: Detail::Chorus, props: vec![Prop::FlatCap([[120, 40, 40], [58, 84, 70]][i])] });
        }
    }
}

/// The same two and their mattress, from behind her: this once they're in time.
fn catchers(now: &Now, her: &Diva, moving: &mut Mesh, mice: &mut Vec<Mouse>) {
    let since = now.since(falls(now));
    let come = smooth(span(since, -now.per * 1.5, now.per * 1.5 + 0.30));
    let run = if come < 1.0 && !now.stopped() { (now.c * TAU).sin() } else { 0.0 };
    let dip = if since > 0.42 { 0.10 * (-(since - 0.42) * 5.0).exp() } else { 0.0 };
    let x = lerp(3.4, her.q.at[0], come);
    let z = 1.75;
    mattress(moving, [x, DECK + 0.16 - dip * 0.5, z], now.small);
    for (i, side) in [-1.0f32, 1.0].into_iter().enumerate() {
        let mut q = rest([x + side * 0.92, DECK, z], -side * FRAC_PI_2);
        (q.bend, q.nod) = (0.55, -0.25);
        let leg = |s: f32| Leg { swing: 0.7 * s * run, splay: 0.1, knee: 0.4, tap: 0.0 };
        q.legs = [leg(1.0), leg(-1.0)];
        q.hop = 0.04 * run.abs() + dip * 0.6;
        q.ears = if since > 0.42 { 0.8 } else { -0.3 + 0.6 * run };
        paws::arms_of(&mut q, both(paw([0.20, 0.26, -0.30], DOWNISH, FIST)));
        mice.push(Mouse { pose: q, fur: [[118, 112, 112], [150, 138, 128]][i], detail: Detail::Chorus, props: vec![Prop::FlatCap([[44, 58, 92], [96, 66, 44]][i])] });
    }
}

/// The chandelier: three rings of brass and candles, `drop` metres lower than it should be.
fn chandelier(out: &mut Mesh, dots: &mut Vec<Dot>, drop: f32, t: f32, small: bool) {
    let swing = 0.10 * drop * (t * 5.0).sin();
    let at: V3 = [swing, 5.35 - drop, -5.2];
    out.extend(rod(add(at, [0.0, 0.7, 0.0]), [0.0, 9.0, -5.2], 0.022, color(GILT)));
    out.extend(blob(add(at, [0.0, -0.32, 0.0]), [0.16, 0.20, 0.16], if small { 4 } else { 8 }, BRIGHT_GILT));
    for (r, y, n) in [(1.15f32, 0.0f32, 16usize), (0.78, 0.30, 12), (0.42, 0.56, 8)] {
        let p = |i: usize, dy: f32| { let (s, c) = (TAU * i as f32 / n as f32).sin_cos(); add(at, [r * s, y + dy, r * c]) };
        for i in 0..n {
            let mut both_ways = |pts: [V3; 4], c: Rgb| for toward in [sub(pts[0], at), sub(at, pts[0])] { out.push(quad(pts, [toward[0], 0.0, toward[2]], color(c))) };
            both_ways([p(i, -0.05), p(i + 1, -0.05), p(i + 1, 0.05), p(i, 0.05)], GILT);
            if !small {
                // Strings of glass, from each to the next one in.
                let next = add(at, [0.0, y + 0.42, 0.0]);
                out.extend(rod(p(i, 0.0), lerp3(p(i, 0.0), next, 0.55), 0.010, color([255, 236, 190])));
            }
            dots.push(Dot { at: p(i, 0.13), r: 0.052, c: [255, 240, 196] });
        }
    }
}

/// Evening dress, for somebody seen close: a coat with a shirt front and a white tie, or a gown to the shoulder.
fn worn(out: &mut Mesh, q: &Squeak, c: Rgb, shirt: Option<Rgb>, id: u16, small: bool) {
    let body = Stood::of(q, false);
    let n = if small { 10 } else { 28 };
    const ROWS: [P; 7] = [(0.12, 0.225), (0.20, 0.290), (0.30, 0.317), (0.40, 0.310), (0.49, 0.282), (0.555, 0.240), (0.605, 0.180)];
    let rows = if shirt.is_some() { ROWS.len() } else { 6 };
    let at = |i: usize, (y, r): P| { let (s, c) = (TAU * i as f32 / n as f32).sin_cos(); body.at([r * s, y, -r * c * 0.95]) };
    let mid = body.at([0.0, 0.36, 0.0]);
    let tau = [TAU / n as f32, 0.28];
    for two in ROWS[..rows].windows(2) {
        for i in 0..n {
            let pts = [at(i, two[0]), at(i + 1, two[0]), at(i + 1, two[1]), at(i, two[1])];
            out.push(Face { id, ..quad(pts, sub(mul(add(pts[0], pts[2]), 0.5), mid), color(c).bent(tau)) });
        }
    }
    if let Some(white) = shirt {
        // The shirt, wider the higher it goes, and a lapel down each side of it.
        for (j, two) in ROWS.windows(2).enumerate().skip(1) {
            let k = |j: usize| (j as f32 - 1.0) / 5.0;
            let p = |j: usize, (y, r): P, u: f32, off: f32| { let a = (0.20 + 0.62 * k(j)) * u; body.at([(r + off) * a.sin(), y, -(r + off) * a.cos() * 0.95]) };
            let m = if small { 2 } else { 8 };
            for i in 0..m {
                let (u0, u1) = (i as f32 / m as f32 * 2.0 - 1.0, (i + 1) as f32 / m as f32 * 2.0 - 1.0);
                let pts = [p(j, two[0], u0, 0.006), p(j, two[0], u1, 0.006), p(j + 1, two[1], u1, 0.006), p(j + 1, two[1], u0, 0.006)];
                out.push(Face { id: id + 1, ..quad(pts, sub(mul(add(pts[0], pts[2]), 0.5), mid), color(white).bent([0.2, 0.28])) });
            }
            for side in [-1.0f32, 1.0] {
                let w = |j: usize| 1.0 + 0.42 * k(j);
                let pts = [p(j, two[0], side, 0.009), p(j, two[0], side * w(j), 0.009), p(j + 1, two[1], side * w(j + 1), 0.009), p(j + 1, two[1], side, 0.009)];
                out.push(Face { id, ..quad(pts, sub(mul(add(pts[0], pts[2]), 0.5), mid), color(lit(c, 0.20))) });
            }
        }
        // And two studs.
        for y in [0.36f32, 0.46] {
            out.extend(ided(blob(body.at([0.0, y, -0.312]), [0.012; 3], 6, GILT), id + 1));
        }
    }
    if shirt.is_none() {
        return;
    }
    for side in 0..2 {
        // The sleeves, to the wrists, with a bit of cuff.
        let (from, to) = (body.at([if side == 0 { 0.215 } else { -0.215 }, 0.585, 0.0]), hand(q, side));
        for (k0, k1, r0, r1, c) in [(0.0f32, 0.74f32, 0.086f32, 0.064f32, c), (0.74, 0.82, 0.058, 0.058, [250, 246, 236])] {
            tube(out, lerp3(from, to, k0), lerp3(from, to, k1), r0 * q.scale, r1 * q.scale, if small { 5 } else { 12 }, c, id);
        }
    }
    for side in [-1.0f32, 1.0] {
        let p = |x: f32, y: f32| body.at([x * side, 0.605 + y, -0.225]);
        out.push(Face { id: id + 1, ..quad([p(0.0, -0.012), p(0.085, -0.042), p(0.085, 0.042), p(0.0, 0.012)], sub(body.at([0.0, 0.0, -1.0]), body.at([0.0; 3])), color([255, 252, 244])) });
    }
}

/// A round length of something, thicker at one end than the other.
#[allow(clippy::too_many_arguments)]
fn tube(out: &mut Mesh, a: V3, b: V3, ra: f32, rb: f32, n: usize, c: Rgb, id: u16) {
    let way = live::unit(sub(b, a));
    let u = live::unit(cross(way, if way[1].abs() > 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] }));
    let v = cross(way, u);
    let at = |o: V3, r: f32, i: usize| { let (s, c) = (TAU * i as f32 / n as f32).sin_cos(); add(o, add(mul(u, r * c), mul(v, r * s))) };
    for i in 0..n {
        let pts = [at(a, ra, i), at(a, ra, i + 1), at(b, rb, i + 1), at(b, rb, i)];
        let mid = mul(add(a, b), 0.5);
        out.push(Face { id, ..quad(pts, sub(mul(add(pts[0], pts[2]), 0.5), mid), color(c).bent([TAU / n as f32, 0.0])) });
    }
}

/// Three strings of them.
fn pearls(out: &mut Mesh, body: &Stood) {
    for (n, y, r, low) in [(15usize, 0.600f32, 0.190f32, 0.02f32), (17, 0.560, 0.232, 0.03), (19, 0.515, 0.270, 0.04)] {
        for i in 0..n {
            let a = lerp(-1.15, 1.15, i as f32 / (n - 1) as f32);
            let at = body.at([r * a.sin(), y - low * a.cos(), -(r + 0.03) * a.cos()]);
            out.extend(ided(blob(at, [0.017; 3], 6, [255, 246, 232]), 718));
        }
    }
}

/// What's on tonight, held up in front of whoever stands there.
fn programme(out: &mut Mesh, body: &Stood) {
    let p = |x: f32, y: f32, z: f32| body.at([x, y, z]);
    let toward = sub(p(0.0, 0.0, -1.0), p(0.0, 0.0, 0.0));
    let z = |y: f32| -0.345 - 0.10 * (0.70 - y);
    // Its left is our left: it's the other way round for whoever has it.
    out.push(Face { id: 720, ..quad([p(-0.135, 0.32, z(0.32)), p(0.135, 0.32, z(0.32)), p(0.135, 0.66, z(0.66)), p(-0.135, 0.66, z(0.66))], toward, color([255; 3]).shows(0, ON_PAGE, false)) });
    for i in 0..2 {
        let side = if i == 0 { -1.0 } else { 1.0 };
        out.extend(ided(blob(p(0.137 * side, 0.45, z(0.45) - 0.012), [0.034, 0.042, 0.026], 8, [226, 170, 172]), 721));
    }
}

/// What's thrown from the house, two a count: they land where they land, but for the one that her crown catches.
fn roses(out: &mut Mesh, now: &Now, head: &Stood) {
    let n = (now.c * 2.0).floor().clamp(0.0, 27.0) as u32;
    for i in 0..=n {
        let t = (now.c - i as f32 / 2.0) * now.per / 0.66;
        let r = |k: u32| chance(i * 7 + 3, k);
        let side = if i % 2 == 0 { 1.0 } else { -1.0 };
        let caught = i == 7;
        let to: V3 = if caught { head.at([-0.115, 1.09, -0.17]) } else { [side * (0.36 + 0.95 * r(1)), DECK + 0.05, 0.02 + 0.5 * r(2)] };
        let from: V3 = [side * (0.1 + 1.2 * r(3)), 0.9, -2.6];
        let k = t.clamp(0.0, 1.0);
        let at = add(lerp3(from, to, k), [0.0, (0.9 + 0.7 * r(5)) * hop(k), 0.0]);
        // It turns over as it comes, and once it's on her crown it hangs there and swings.
        let a = if caught && t >= 1.0 { -1.9 + 0.5 * rung(t - 1.0, 1.4, 1.6) } else { r(4) * TAU + (1.0 - k) * 9.0 };
        let way = if caught { [a.cos(), a.sin(), -0.15] } else { [a.cos(), if k < 1.0 { (a * 1.7).sin() } else { 0.06 }, a.sin()] };
        let foot = if caught && t >= 1.0 { add(at, mul(way, 0.26)) } else { sub(at, mul(way, 0.30)) };
        out.extend(rod(at, foot, 0.009, color([40, 130, 62])));
        out.extend(ided(blob(at, [0.062, 0.055, 0.062], 8, [214, 22, 48]), 950));
        out.extend(ided(blob(add(at, [0.0, 0.028, -0.030]), [0.038, 0.034, 0.036], 6, [255, 92, 110]), 951));
    }
}

/// Ticking: blue and white, with a sag in it.
fn mattress(out: &mut Mesh, at: V3, small: bool) {
    let n = if small { 4 } else { 12 };
    let (w, d, h) = (0.72f32, 0.36f32, 0.075f32);
    for i in 0..n {
        let (a, b) = (-w + 2.0 * w * i as f32 / n as f32, -w + 2.0 * w * (i + 1) as f32 / n as f32);
        let sag = |x: f32| -0.08 * (1.0 - (x / w).powi(2));
        let c = color(if i % 2 == 0 { [238, 240, 244] } else { [82, 112, 176] });
        let p = |x: f32, y: f32, z: f32| add(at, [x, y + sag(x), z]);
        out.push(Face { id: 80, ..quad([p(a, h, -d), p(b, h, -d), p(b, h, d), p(a, h, d)], [0.0, 1.0, 0.0], c) });
        for z in [-d, d] {
            out.push(Face { id: 80, ..quad([p(a, -h, z), p(b, -h, z), p(b, h, z), p(a, h, z)], [0.0, 0.0, z], c) });
        }
    }
}

/// The curtain, `k` of the way up: a strip for each of its folds, the middle ones first; the kicks stir it before it goes.
fn curtain(out: &mut Mesh, now: &Now, k: f32) {
    dropped(out, now, k, 0.36, false);
}

/// The same, as far back as `z`, and without the song's name where most of it would be hidden.
fn dropped(out: &mut Mesh, now: &Now, k: f32, z: f32, plain: bool) {
    let n = if now.small { 12 } else { 36 };
    let [x0, y0, w, h] = ON_CURTAIN;
    let stir = 0.03 * (-now.kick * 5.0).exp();
    let edge = |i: usize| {
        let u = i as f32 / n as f32 * 2.0 - 1.0;
        let up = smooth(span(k, 0.22 * u.abs(), 0.78)) * 3.5;
        let sway = 0.05 * (now.go.clock() * 1.7 + u * 3.0).sin() * span(k, 0.0, 0.1);
        (2.32 * u + sway, up, z + if i % 2 == 0 { 0.055 + stir } else { -0.055 - stir })
    };
    for i in 0..n {
        let (a, b) = (edge(i), edge(i + 1));
        let (u0, u1) = (w as usize * i / n, w as usize * (i + 1) / n);
        let rect = [x0 + u0 as u16, y0, (u1 - u0) as u16, if plain { 60 } else { h }];
        let (foot, top) = (DECK + 0.01, DECK + 3.30);
        out.push(quad([[a.0, foot + a.1, a.2], [b.0, foot + b.1, b.2], [b.0, top + b.1, b.2], [a.0, top + a.1, a.2]], [0.0, 0.0, -1.0], color([255; 3]).shows(0, rect, false)));
    }
}

/// A ship, for the storm to be about: a flat on a stick that goes down as the song goes along.
fn ship(out: &mut Mesh, now: &Now) {
    let (z, x) = (4.0, -0.95);
    let down = 0.62 * smooth(span(now.go.at, 1.0, 19.0));
    let t = now.go.clock();
    let roll = 0.16 * (t * 1.9).sin() + 0.5 * down;
    let base: V3 = [x, DECK + 0.98 - down + 0.05 * (t * 2.3).sin(), z];
    let (s, c) = roll.sin_cos();
    let p = |u: f32, v: f32| [base[0] + u * c - v * s, base[1] + v * c + u * s, z];
    let mut flat = |pts: [P; 4], col: Rgb| out.push(Face { id: 85, ..quad(pts.map(|q| p(q.0, q.1)), [0.0, 0.0, -1.0], color(col)) });
    flat([(-0.36, -0.02), (0.34, -0.02), (0.46, 0.17), (-0.46, 0.13)], [120, 62, 34]);
    flat([(-0.46, 0.13), (0.46, 0.17), (0.47, 0.21), (-0.46, 0.18)], GILT);
    flat([(-0.02, 0.16), (0.02, 0.16), (0.02, 0.95), (-0.02, 0.95)], [90, 50, 30]);
    flat([(-0.30, 0.30), (0.26, 0.26), (0.22, 0.56), (-0.24, 0.58)], IVORY);
    flat([(-0.23, 0.61), (0.20, 0.59), (0.15, 0.82), (-0.17, 0.83)], IVORY);
    flat([(0.0, 0.95), (0.0, 0.95), (-0.22, 0.90), (0.0, 0.84)], ROSE);
}

/// Lightning: a yellow flat on two ropes. It's dropped, it stops with a jerk, and it's pulled up again.
fn lightning(out: &mut Mesh, now: &Now) {
    let on = match now.shot {
        DIES => now.count(0.36),
        NOT_YET => gets_up(now),
        _ => return,
    };
    let since = now.since(on);
    if since < 0.0 {
        return;
    }
    let gone = smooth(span(since, now.per * 1.8, 0.7));
    let y = DECK + 2.75 + 2.6 * (1.0 - span(since, 0.0, 0.10).powi(2)) + 2.6 * gone + 0.10 * rung(since - 0.10, 4.0, 5.0) * span(since, 0.09, 0.02);
    let (x, z) = (1.02, 2.0);
    let turn = 0.10 * (since * 4.0).sin() * (-since * 0.8).exp();
    const BOLT: [[P; 4]; 3] = [[(-0.10, 0.0), (0.30, 0.0), (0.10, -0.62), (-0.24, -0.62)], [(-0.02, -0.48), (0.30, -0.48), (0.12, -1.08), (-0.14, -1.08)], [(0.0, -0.94), (0.26, -0.94), (-0.12, -1.85), (-0.12, -1.85)]];
    let (s, c) = turn.sin_cos();
    let p = |u: f32, v: f32, z: f32| [x + u * c - v * s, y + v * c + u * s, z];
    for (i, four) in BOLT.into_iter().enumerate() {
        let z = z - 0.004 * i as f32;
        out.push(Face { id: 88, ..quad(four.map(|q| p(q.0, q.1, z)), [0.0, 0.0, -1.0], color([255, 222, 60]).unlit()) });
    }
    for u in [0.0f32, 0.2] {
        out.extend(rod(p(u, 0.0, z), p(u, 3.0, z), 0.010, color([176, 150, 110])));
    }
}

// --- Building --------------------------------------------------------------------------------------------------------------------------------

/// Round the horseshoe, `a` from straight ahead at the stage, in degrees: 30 beside the arch, 180 the middle of the back.
fn plan(a: f32) -> P {
    let (s, c) = a.to_radians().sin_cos();
    (5.3 * s, -5.2 + 5.95 * c)
}

/// What of a place is ever seen, from anywhere it's looked at from: the rest needn't be kept.
fn seen_by(eyes: &[V3], fixed: &mut Mesh) {
    fixed.retain(|f| eyes.iter().any(|eye| faces_us(f, *eye)));
    fixed.shrink_to_fit();
}

/// The place, as the audience has it.
fn from_the_house(small: bool) -> Hall {
    let mut out = Hall::default();
    stage(&mut out.fixed, small);
    arch(&mut out.fixed, small);
    // They're there to be seen: they've their faces to the house as much as to the stage.
    boxes(&mut out, 0..if small { 3 } else { 5 }, (0.0, -3.4), small);
    stalls(&mut out, small);
    seen_by(&[[0.0, 2.75, -8.4], [-0.5, 2.4, -3.0], [0.6, 2.4, -3.0], [0.0, 1.7, -3.4], [0.0, 2.2, -4.6], [0.1, 1.6, -1.7]], &mut out.fixed);
    out
}

fn ided(mesh: Mesh, id: u16) -> impl Iterator<Item = Face> {
    mesh.into_iter().map(move |f| Face { id, ..f })
}

/// The stage and all that's on it that stays where it is: planks, its front with the footlights, the painted cliffs, a wave, and the sky.
fn stage(out: &mut Mesh, small: bool) {
    let front: V3 = [0.0, 0.0, -1.0];
    planks(out);
    // Its front, bowed out a little to the pit.
    for (y0, y1, z, c) in [(0.0, 0.92, -0.10, shade(WINE, 0.8)), (0.92, 1.0, -0.13, GILT), (1.0, DECK - 0.05, -0.12, CRIMSON), (DECK - 0.05, DECK + 0.02, -0.16, BRIGHT_GILT)] {
        out.push(quad([[-3.4, y0, z], [3.4, y0, z], [3.4, y1, z], [-3.4, y1, z]], front, color(c)));
    }
    for i in 0..if small { 0 } else { SHELLS } {
        shell(out, [shell_x(i), DECK, -0.10]);
    }
    out.push(quad([[-3.4, DECK, SKY], [3.4, DECK, SKY], [3.4, DECK + 5.3, SKY], [-3.4, DECK + 5.3, SKY]], front, color([210, 210, 210]).shows(0, ON_SKY, false)));
    // Three pairs of cliffs, each further forward darker.
    for (i, (z, edge, c)) in [(2.55f32, 1.42f32, [44, 104, 116]), (1.55, 1.66, [30, 70, 88]), (0.55, 1.90, [22, 40, 62])].into_iter().enumerate() {
        for side in [-1.0f32, 1.0] {
            cliff(out, side, z, edge, c, i as u32 * 2 + u32::from(side > 0.0), small);
        }
    }
    wave(out, small);
}

/// Its floor: a cloth painted as more sea, row after row of the same wave, and the boards at the front of it.
fn planks(out: &mut Mesh) {
    let up = [0.0, 1.0, 0.0];
    let p = |x: f32, y: f32, z: f32| [x, DECK + y, z];
    out.push(quad([p(-3.4, 0.0, -0.12), p(3.4, 0.0, -0.12), p(3.4, 0.0, 0.10), p(-3.4, 0.0, 0.10)], up, color([124, 80, 54])));
    out.push(quad([p(-3.4, 0.0, 0.10), p(3.4, 0.0, 0.10), p(3.4, 0.0, SKY), p(-3.4, 0.0, SKY)], up, color([18, 62, 82])));
    let (n, long) = (156, 0.48f32);
    for row in 0..9 {
        let z = 0.34 + 0.36 * row as f32;
        let x = |i: usize| -3.4 + 6.8 * i as f32 / n as f32;
        let off = if row % 2 == 0 { 0.0 } else { long / 2.0 };
        let rise = |x: f32| { let u = ((x + off) / long).rem_euclid(1.0) * 2.0 - 1.0; 0.17 * u.abs().powf(1.7) };
        for i in 0..n {
            let (a, b) = (x(i), x(i + 1));
            for (lo, hi, y, c) in [(-0.052f32, 0.0f32, 0.0010f32, [26, 96, 112]), (0.0, 0.030, 0.0012, [120, 186, 180])] {
                out.push(quad([p(a, y, z + rise(a) + lo), p(b, y, z + rise(b) + lo), p(b, y, z + rise(b) + hi), p(a, y, z + rise(a) + hi)], up, color(c)));
            }
        }
    }
}

/// How many footlights there are, and where each is.
const SHELLS: usize = 11;

fn shell_x(i: usize) -> f32 {
    lerp(-HALF + 0.12, HALF - 0.12, i as f32 / (SHELLS - 1) as f32)
}

/// A footlight's shell, its back to us.
fn shell(out: &mut Mesh, at: V3) {
    const N: usize = 6;
    let p = |i: usize, r: f32, z: f32| { let (s, c) = (PI * i as f32 / N as f32).sin_cos(); add(at, [-r * c, 0.02 + r * 0.95 * s, z]) };
    for i in 0..N {
        let c = if i % 2 == 0 { GILT } else { BRIGHT_GILT };
        out.push(Face { id: 40, ..quad([p(i, 0.135, -0.02), p(i + 1, 0.135, -0.02), p(i + 1, 0.03, -0.09), p(i, 0.03, -0.09)], [0.0, 0.0, -1.0], color(c)) });
        out.push(quad([p(i, 0.125, 0.0), p(i + 1, 0.125, 0.0), p(i + 1, 0.0, -0.05), p(i, 0.0, -0.05)], [0.0, 0.0, 1.0], color([255, 214, 128]).unlit()));
    }
}

/// A cliff that's a flat of painted wood: an edge of crags, a line of light down it, and its darks.
fn cliff(out: &mut Mesh, side: f32, z: f32, edge: f32, c: Rgb, who: u32, small: bool) {
    let n = if small { 5 } else { 11 };
    let crag = |i: usize| -> P {
        let k = i as f32 / n as f32;
        let jut = if i % 2 == 0 { 0.0 } else { 0.10 + 0.12 * chance(who, i as u32) };
        (edge - 0.42 * (1.0 - k).powi(3) + jut - 0.30 * smooth(k * 1.3 - 0.45), DECK + 3.5 * k)
    };
    let id = 10 + who as u16;
    let front = [0.0, 0.0, -1.0];
    for i in 0..n {
        let (a, b) = (crag(i), crag(i + 1));
        let at = |p: P, off: f32, z: f32| [side * (p.0 + off).min(3.4), p.1, z];
        let rows = [(0.0f32, 0.035f32, lit(c, 0.40)), (0.035, 0.24, lit(c, 0.06)), (0.24, 0.52, shade(c, 0.80)), (0.52, 3.0, shade(c, 0.58))];
        for (from, to, c) in rows {
            let way = if i % 2 == 0 { 0.4 } else { -0.4 };
            let (lean, lean_to) = (way * from.min(0.24), if to < 1.0 { way * to.min(0.24) } else { 0.0 });
            out.push(Face { id, ..quad([at(a, from + lean, z), at(a, to + lean_to, z), at(b, to - lean_to, z), at(b, from - lean, z)], front, color(c)) });
        }
    }
}

/// How high the wooden wave is at `x`.
fn crest(x: f32) -> f32 {
    0.42 + 0.13 * (x * 5.2).sin().abs()
}

/// The wave that's there to be hidden behind.
fn wave(out: &mut Mesh, small: bool) {
    let n = if small { 16 } else { 56 };
    let x = |i: usize| -3.0 + 6.0 * i as f32 / n as f32;
    for i in 0..n {
        let (a, b) = (x(i), x(i + 1));
        let (ha, hb) = (crest(a), crest(b));
        for (lo, hi, c) in [(1.0f32, 0.80f32, CREAM), (0.80, 0.50, [40, 160, 160]), (0.50, 0.0, [16, 98, 110])] {
            out.push(Face { id: 30, ..quad([[a, DECK + ha * hi, WAVE], [b, DECK + hb * hi, WAVE], [b, DECK + hb * lo, WAVE], [a, DECK + ha * lo, WAVE]], [0.0, 0.0, -1.0], color(c)) });
        }
        out.push(quad([[a, DECK, WAVE + 0.03], [b, DECK, WAVE + 0.03], [b, DECK + hb, WAVE + 0.03], [a, DECK + ha, WAVE + 0.03]], [0.0, 0.0, 1.0], color([176, 138, 92])));
    }
}

/// The sea: three columns with a twist in them, turned at the wings, each the other way.
fn rollers(out: &mut Mesh, now: &Now, small: bool) {
    rolled(out, now, small, false);
}

/// The same, the side of them that's seen from in front, or from over them.
fn rolled(out: &mut Mesh, now: &Now, small: bool, above: bool) {
    let t = if now.stopped() { 0.0 } else { now.go.clock() };
    let (n, m) = if small { (4, 10) } else { (10, 30) };
    for (k, (z, y)) in ROLLERS.into_iter().enumerate() {
        let way = if k % 2 == 0 { 1.0 } else { -1.0 };
        let r = |a: f32| 0.25 + 0.055 * (a * 2.0).cos();
        let at = |i: usize, j: usize| {
            let x = -3.0 + 6.0 * j as f32 / m as f32;
            let own = TAU * i as f32 / n as f32;
            let (s, c) = (own + way * (x * 2.6 + t * 1.9)).sin_cos();
            [x, y + r(own) * s, z + r(own) * c]
        };
        for j in 0..m {
            for i in 0..n {
                let pts = [at(i, j), at(i, j + 1), at(i + 1, j + 1), at(i + 1, j)];
                let mid = mul(add(pts[0], pts[2]), 0.5);
                let away = sub(mid, [mid[0], y, z]);
                if (if above { -away[1] } else { away[2] }) > 0.12 {
                    continue;
                }
                let c = if (i * 10 / n) % 5 < 2 { CREAM } else { [[20, 150, 150], [16, 118, 132], [14, 92, 112]][k] };
                out.push(Face { id: 50 + k as u16, ..quad(pts, away, color(shade(c, 1.0 - 0.10 * k as f32))) });
            }
        }
    }
}

/// The arch: a frame swept round the opening, beads along it, and the wall it's in.
fn arch(out: &mut Mesh, small: bool) {
    let n = if small { 8 } else { 24 };
    // Up one side, over, and down the other: where it goes, and which way's out.
    let mut run: Vec<(P, P)> = vec![((-HALF, DECK), (-1.0, 0.0)), ((-HALF, SPRING), (-1.0, 0.0))];
    for i in 0..=n {
        let k = i as f32 / n as f32 * 2.0 - 1.0;
        let y = SPRING + (CROWN - SPRING) * (1.0 - k.abs().powf(2.6)).max(0.0).powf(0.55);
        run.push(((HALF * k, y), (0.0, 0.0)));
    }
    run.extend([((HALF, SPRING), (1.0, 0.0)), ((HALF, DECK), (1.0, 0.0))]);
    let pts: Vec<P> = run.iter().map(|r| r.0).collect();
    let ways: Vec<P> = (0..pts.len()).map(|i| {
        if run[i].1 != (0.0, 0.0) && (i == 0 || i + 1 == pts.len()) {
            return run[i].1;
        }
        let (a, b) = (pts[i.saturating_sub(1)], pts[(i + 1).min(pts.len() - 1)]);
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let l = dx.hypot(dy).max(1e-4);
        (-dy / l, dx / l)
    }).collect();
    // How far out, how far forward, and what it is from there on.
    let profile = [(0.0f32, 0.30f32, DEEP_GILT), (0.0, -0.12, BRIGHT_GILT), (0.05, -0.20, GILT), (0.12, -0.13, DEEP_GILT), (0.15, -0.14, CRIMSON), (0.23, -0.14, BRIGHT_GILT), (0.28, -0.22, GILT), (FRAME, -0.12, DEEP_GILT), (FRAME, 0.0, GILT)];
    let at = |i: usize, (off, z): P| [pts[i].0 + ways[i].0 * off, pts[i].1 + ways[i].1 * off, z];
    for (i, w) in ways.iter().enumerate().take(pts.len() - 1) {
        for two in profile.windows(2) {
            let (p, q) = ((two[0].0, two[0].1), (two[1].0, two[1].1));
            // Faces the way the outline's square is.
            let (doff, dz) = (q.0 - p.0, q.1 - p.1);
            let toward = [w.0 * dz, w.1 * dz, -doff];
            out.push(Face { id: 60, ..quad([at(i, p), at(i + 1, p), at(i + 1, q), at(i, q)], toward, color(two[0].2)) });
        }
    }
    if !small {
        crest_of(out);
        // Beads all the way round.
        for i in 0..pts.len() - 1 {
            let long = (pts[i].0 - pts[i + 1].0).hypot(pts[i].1 - pts[i + 1].1);
            let m = (long / 0.15).round().max(1.0) as usize;
            for j in 0..m {
                let k = (j as f32 + 0.5) / m as f32;
                let (p, w) = ((lerp(pts[i].0, pts[i + 1].0, k), lerp(pts[i].1, pts[i + 1].1, k)), ways[i]);
                out.extend(blob([p.0 + w.0 * 0.19, p.1 + w.1 * 0.19, -0.15], [0.042; 3], 6, BRIGHT_GILT));
            }
        }
    }
    // The wall round it, up to the ceiling: beside it, and over each bit of the bend.
    let wall = |a: P, b: P, c: P, d: P, m: Rgb| quad([[a.0, a.1, 0.0], [b.0, b.1, 0.0], [c.0, c.1, 0.0], [d.0, d.1, 0.0]], [0.0, 0.0, -1.0], color(m));
    let e = FRAME - 0.02;
    for side in [-1.0f32, 1.0] {
        out.push(wall((side * (HALF + e), DECK), (side * 3.5, DECK), (side * 3.5, SPRING), (side * (HALF + e), SPRING), WINE));
    }
    for i in 0..pts.len() - 1 {
        let (a, b) = (at(i, (e, 0.0)), at(i + 1, (e, 0.0)));
        if a[1] > SPRING - 0.01 || b[1] > SPRING - 0.01 {
            out.push(wall((a[0], a[1]), (b[0], b[1]), (b[0], 7.0), (a[0], 7.0), WINE));
        }
    }
    for side in [-1.0f32, 1.0] {
        out.push(wall((side * (HALF + e), SPRING), (side * 3.5, SPRING), (side * 3.5, 7.0), (side * (HALF + e), 7.0), WINE));
    }
}

/// On top of it: a cartouche with the channel's name, its drop of red glass.
fn crest_of(out: &mut Mesh) {
    let c: V3 = [0.0, CROWN + FRAME + 0.06, -0.24];
    let n = 28;
    let front = [0.0, 0.0, -1.0];
    let p = |i: usize, k: f32, z: f32| { let (s, co) = (TAU * i as f32 / n as f32).sin_cos(); [c[0] + 0.52 * k * s, c[1] + 0.27 * k * co, c[2] + z] };
    for i in 0..n {
        for (k0, z0, k1, z1, m) in [(1.16f32, 0.06f32, 1.10f32, -0.03f32, DEEP_GILT), (1.10, -0.03, 0.96, -0.02, BRIGHT_GILT), (0.96, -0.02, 0.90, 0.0, GILT), (0.90, 0.0, 0.0, 0.0, IVORY)] {
            out.push(Face { id: 62, ..quad([p(i, k0, z0), p(i + 1, k0, z0), p(i + 1, k1, z1), p(i, k1, z1)], front, color(m)) });
        }
    }
    let mark = logo();
    let [x0, y0, x1, y1] = mark.all.bounds();
    let k = (0.72 / (x1 - x0).max(1e-3)).min(0.36 / (y1 - y0).max(1e-3));
    let at = |q: P, z: f32| [(q.0 - (x0 + x1) / 2.0) * k, c[1] - (q.1 - (y0 + y1) / 2.0) * k, c[2] - z];
    for (path, z, m) in mark.letters.iter().map(|l| (l, 0.006, color([92, 8, 22]))).chain([(&mark.drop, 0.012, color([255, 40, 60]).unlit())]) {
        for four in filled(path, 12) {
            out.push(Face { id: 62, ..quad(four.map(|q| at(q, z)), front, m) });
        }
    }
}

/// `path` cut into bands across, and each band into what's inside it: fours, their tops and feet level.
fn filled(path: &Path, bands: usize) -> Vec<[P; 4]> {
    let [_, top, _, low] = path.bounds();
    let tall = low - top;
    if !(tall > 1e-4 && tall < 1e6) {
        return Vec::new();
    }
    let edges = || path.runs.iter().flat_map(|run| (0..run.len()).map(move |i| (run[i], run[(i + 1) % run.len()])));
    let level: Vec<f32> = edges().filter(|(a, b)| (a.1 - b.1).abs() < tall * 1e-3 && (a.0 - b.0).abs() > tall * 0.02).map(|(a, _)| a.1).collect();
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
        let e = (two[1] - two[0]) * 0.01;
        let (mut a, mut b) = (across(two[0] + e), across(two[1] - e));
        if a.len() != b.len() {
            a = across((two[0] + two[1]) / 2.0);
            b = a.clone();
        }
        for (a, b) in a.as_chunks::<2>().0.iter().zip(b.as_chunks::<2>().0) {
            out.push([(a[0], two[0]), (a[1], two[0]), (b[1], two[1]), (b[0], two[1])]);
        }
    }
    out
}

/// The boxes, so many bays on each side, counted from the stage: their fronts, what's between them, who's in them and what they look at, and
/// their lamps.
fn boxes(out: &mut Hall, bays: std::ops::Range<usize>, look: P, small: bool) {
    let a = |i: f32| 30.0 + 150.0 * i / BAYS as f32;
    for bay in bays {
        for side in [-1.0f32, 1.0] {
            let p = |k: f32, back: f32| -> P {
                let (x, z) = plan(a(bay as f32 + k));
                let (x1, z1) = plan(a(bay as f32 + k) + 0.5);
                let l = (x1 - x).hypot(z1 - z).max(1e-4);
                (side * (x - (z1 - z) / l * back), z + (x1 - x) / l * back)
            };
            let toward = { let (a, b) = (p(0.5, 0.0), p(0.5, 0.3)); [a.0 - b.0, 0.0, a.1 - b.1] };
            let wall = |k0: f32, k1: f32, y0: f32, y1: f32, b0: f32, b1: f32| {
                let q = |k: f32, y: f32, b: f32| { let (x, z) = p(k, b); [x, y, z] };
                [q(k0, y0, b0), q(k1, y0, b0), q(k1, y1, b1), q(k0, y1, b1)]
            };
            for tier in 0..TIERS {
                let y = FIRST + TIER * tier as f32;
                let mut face = |pts: [V3; 4], c: Rgb| out.fixed.push(quad(pts, toward, color(c)));
                face(wall(0.0, 1.0, y - 0.08, y, 0.0, -0.05), GILT);
                face(wall(0.0, 1.0, y, y + RAIL * 0.55, -0.05, -0.11), IVORY);
                face(wall(0.0, 1.0, y + RAIL * 0.55, y + RAIL * 0.86, -0.11, -0.04), shade(IVORY, 0.9));
                face(wall(0.0, 1.0, y + RAIL * 0.86, y + RAIL, -0.07, -0.07), CRIMSON);
                if !small {
                    // A swag of gilt on each front, and a rose where they meet.
                    for i in 0..6 {
                        let k = |i: usize| 0.08 + 0.84 * i as f32 / 6.0;
                        let dip = |i: usize| { let u = i as f32 / 3.0 - 1.0; 0.13 * (1.0 - u * u) };
                        let (k0, k1, d0, d1) = (k(i), k(i + 1), dip(i), dip(i + 1));
                        let q = |k: f32, y: f32| { let (x, z) = p(k, -0.125); [x, y, z] };
                        let top = y + RAIL * 0.78;
                        face([q(k0, top - d0 - 0.045), q(k1, top - d1 - 0.045), q(k1, top - d1), q(k0, top - d0)], GILT);
                    }
                }
                // What's between it and the next: a slim post, and a drape each side.
                let top = y + TIER - 0.08;
                face(wall(-0.05, 0.05, y + RAIL, top, -0.06, -0.06), GILT);
                face(wall(0.0, 0.16, top - 0.30, top, 0.02, 0.02), CRIMSON);
                face(wall(0.84, 1.0, top - 0.30, top, 0.02, 0.02), CRIMSON);
                face(wall(0.0, 1.0, top - 0.10, top, 0.01, 0.01), shade(CRIMSON, 0.8));
                let (x, z) = p(0.0, -0.10);
                let lamp = [x, y + RAIL + 0.16, z];
                // How far round from the stage it is says which band it goes by: the hiss is nearest that.
                let band = 19 - ((bay * 20) / BAYS).min(19);
                out.cells.push(Cell { rail: wall(0.05, 0.95, y + 0.01, y + RAIL * 0.80, -0.085, -0.135), pts: wall(0.0, 1.0, y + RAIL - 0.1, top, 0.55, 0.55), toward, band, tier, lamp });
                for (n, k) in [0.30f32, 0.72].into_iter().enumerate() {
                    let who = 4000 + (bay * 64 + tier * 8 + n * 2) as u32 + u32::from(side > 0.0);
                    let (x, z) = p(k, 0.20);
                    let mut m = guest(who, [x, y + RAIL - 0.50, z], 0.0);
                    m.pose.facing = { let (tx, tz) = (look.0 - x, look.1 - z); (-tx).atan2(-tz) };
                    m.pose.scale = 0.80;
                    m.props.clear();
                    let level = if small { Level::Speck } else if bay < 6 { Level::Mid } else { Level::Low };
                    // (A rim round an ear is more than can be seen of one that far.)
                    out.sit(&m, level, who, 5.0 + bay as f32 * 0.5, 0, if small { 4 } else if look.1 < 0.0 { 8 } else { 6 }, false);
                }
            }
        }
    }
}

/// Somebody in evening dress, by number.
fn guest(who: u32, at: V3, facing: f32) -> Mouse {
    const FURS: [Rgb; 6] = [[92, 84, 88], [70, 64, 72], [116, 106, 104], [54, 48, 58], [132, 120, 114], [84, 70, 66]];
    let mut q = rest(at, facing);
    q.scale = 0.95 + 0.10 * chance(who, 11);
    q.yaw = 0.10 * (chance(who, 12) - 0.5);
    q.ears = 0.35;
    let fur = FURS[(chance(who, 13) * 6.0) as usize % 6];
    Mouse { pose: q, fur, detail: Detail::Face, props: vec![Prop::Tails([24, 22, 30])] }
}

/// Dennis has a seat in the third row.
const DENNIS_IS: u32 = 7;

impl Hall {
    /// `m`, in a seat: what of them never moves, and their ears, `round` as many corners (none, if they're a set's). `lit` is whether the light's
    /// behind them, and comes through.
    #[allow(clippy::too_many_arguments)]
    fn sit(&mut self, m: &Mouse, level: Level, who: u32, row: f32, id: u16, round: usize, lit: bool) {
        let mut down = m.clone();
        down.pose.ears = -1.0;
        let (up, down) = (built(m, level, true), built(&down, level, true));
        let head = Stood::of(&m.pose, true);
        let same = up.len() == down.len();
        let size = m.pose.scale;
        for (i, f) in up.into_iter().enumerate() {
            let mid = mul(add(f.pts[0], f.pts[2]), 0.5);
            let moved = same && down.get(i).is_some_and(|d| (0..4).any(|k| live::length(sub(d.pts[k], f.pts[k])) > 1e-3 * size));
            let ear = moved && [1.0f32, -1.0].iter().any(|side| live::length(sub(mid, head.at([0.15 * side, 0.985, 0.01]))) < 0.16 * size);
            if !ear && mid[1] > m.pose.at[1] + 0.22 * size {
                self.fixed.push(Face { id, ..f });
            }
        }
        let ears = [1.0, -1.0].map(|side| Flap::new(&head, side, m.fur, id, round, lit));
        self.sitters.push(Sitter { who, row, ears });
    }
}

impl Flap {
    /// An ear on that side (+1 its left): a rim, pink inside it, and its back; pinker still with a light behind it.
    fn new(head: &Stood, side: f32, fur: Rgb, id: u16, round: usize, lit_through: bool) -> Flap {
        let mut faces = Vec::new();
        let (cx, cy) = (0.152 * side, 0.992);
        let p = |r: f32, z: f32, i: usize| { let (s, c) = (TAU * i as f32 / round as f32).sin_cos(); head.at([cx + r * s, cy + r * c, 0.01 + z]) };
        let way = |z: f32| sub(head.at([0.0, 0.0, z]), head.at([0.0; 3]));
        let mut push = |pts: [V3; 4], toward: V3, m: Mat| faces.push(Face { id, ..quad(pts, toward, m) });
        let through = [226, 92, 98];
        let back = if lit_through { color(through).unlit() } else { color(shade(fur, 0.9)) };
        let inside = if lit_through { shade(EAR_PINK, 0.5) } else { EAR_PINK };
        for i in 0..round / 2 {
            let j = round - i;
            // Across it, in slices.
            push([p(0.090, 0.008, i), p(0.090, 0.008, i + 1), p(0.090, 0.008, j - 1), p(0.090, 0.008, j)], way(1.0), back);
            push([p(0.092, -0.010, i), p(0.092, -0.010, i + 1), p(0.092, -0.010, j - 1), p(0.092, -0.010, j)], way(-1.0), color(inside));
        }
        for i in 0..if round > 6 { round } else { 0 } {
            let edge = if lit_through { mix(fur, [40, 18, 26], 0.55) } else { fur };
            push([p(0.084, 0.012, i), p(0.084, 0.012, i + 1), p(0.118, 0.004, i + 1), p(0.118, 0.004, i)], way(1.0), color(edge));
            push([p(0.086, -0.014, i), p(0.086, -0.014, i + 1), p(0.118, 0.004, i + 1), p(0.118, 0.004, i)], way(-1.0), color(edge));
        }
        // It flops out to its side, and forward.
        let about = live::unit(sub(head.at([-0.55 * side, 0.0, -1.0]), head.at([0.0; 3]))).map(|v| v * side);
        Flap { faces, hinge: head.at([0.10 * side, 0.905, 0.01]), about }
    }

    /// It, folded `k` of the way down, as much of it as `eye` sees.
    fn fold(&self, k: f32, eye: V3, out: &mut Mesh) {
        if k.abs() < 0.004 {
            out.extend(self.faces.iter().filter(|f| faces_us(f, eye)).copied());
            return;
        }
        let (s, c) = (k * 1.60).sin_cos();
        let w = self.about;
        let spun = |v: V3| add(add(mul(v, c), mul(cross(w, v), s)), mul(w, dot(w, v) * (1.0 - c)));
        out.extend(self.faces.iter().map(|f| {
            let pts = f.pts.map(|p| add(self.hinge, spun(sub(p, self.hinge))));
            Face { pts, obj: pts, n: spun(f.n), ..*f }
        }).filter(|f| faces_us(f, eye)));
    }
}

const EAR_PINK: Rgb = [238, 178, 184];

/// How far back each row is, and how high its floor.
fn row_at(i: usize) -> (f32, f32) {
    (-3.5 - 0.95 * i as f32, 0.58 + 0.17 * i as f32)
}

/// Where seat `i` of a row is, from the middle.
fn seat_x(row: usize, i: usize, n: usize) -> f32 {
    (i as f32 - (n - 1) as f32 / 2.0) * 0.62 + if row % 2 == 0 { 0.155 } else { -0.155 }
}

fn stalls(out: &mut Hall, small: bool) {
    for row in 0..4 {
        let (z, y) = row_at(row);
        let n = [10, 8, 6, 5][row];
        for i in 0..n {
            let x = seat_x(row, i, n);
            let who = (row * 100 + i) as u32;
            let mut m = guest(who, [x, y, z], PI);
            // Against the light they're next to nothing.
            m.fur = mix(m.fur, [18, 14, 24], 0.72);
            let level = if small { Level::Low } else if row == 3 { Level::Face } else { Level::Hero };
            out.sit(&m, level, who, row as f32, 200 + who as u16, if small { 8 } else { 14 + 2 * row }, true);
            chair(&mut out.fixed, [x, y, z - 0.28], false, small);
        }
    }
}

/// A seat's back, from behind it or from in front.
fn chair(out: &mut Mesh, at: V3, front: bool, small: bool) {
    let way = if front { 1.0 } else { -1.0 };
    let n = if small { 2 } else { 8 };
    let top = |i: usize| { let k = i as f32 / n as f32 * 2.0 - 1.0; (0.27 * k, 0.46 + 0.10 * (1.0 - k * k)) };
    for i in 0..n {
        let (a, b) = (top(i), top(i + 1));
        let p = |x: f32, y: f32, z: f32| add(at, [x, y, z]);
        out.push(quad([p(a.0, 0.0, 0.0), p(b.0, 0.0, 0.0), p(b.0, b.1, 0.0), p(a.0, a.1, 0.0)], [0.0, 0.0, way], color(CRIMSON)));
        out.push(quad([p(a.0, a.1, 0.0), p(b.0, b.1, 0.0), p(b.0, b.1 + 0.035, -0.06 * way), p(a.0, a.1 + 0.035, -0.06 * way)], [0.0, 0.6, way], color(GILT)));
    }
}

/// The house, as it is from the stage: the horseshoe, the stalls, and what there is of the stage itself.
fn from_the_stage(small: bool) -> Hall {
    let mut out = Hall::default();
    planks(&mut out.fixed);
    for i in 0..if small { 0 } else { SHELLS } {
        shell(&mut out.fixed, [shell_x(i), DECK, -0.10]);
    }
    boxes(&mut out, 2..BAYS, (0.0, 1.0), small);
    crowd(&mut out, 0, small);
    walls(&mut out.fixed);
    seen_by(&[[1.7, 3.75, 4.9], [1.3, 3.75, 4.6]], &mut out.fixed);
    out
}

/// What's behind the first row, from in front of it.
fn from_the_pit(small: bool) -> Hall {
    let mut out = Hall::default();
    boxes(&mut out, 8..BAYS, (0.0, 1.0), small);
    crowd(&mut out, 1, small);
    walls(&mut out.fixed);
    seen_by(&[[-0.15, 1.53, -1.9], [0.1, 1.53, -1.9]], &mut out.fixed);
    out
}

/// The floor under them all, and what's over the boxes: a gilt edge, and dark red to the roof.
fn walls(out: &mut Mesh) {
    out.push(quad([[-6.0, 0.3, 0.0], [6.0, 0.3, 0.0], [6.0, 1.2, -12.0], [-6.0, 1.2, -12.0]], [0.0, 1.0, 0.0], color([70, 10, 20])));
    let top = FIRST + TIER * TIERS as f32 - 0.08;
    for i in 0..32 {
        let a = |i: usize| 34.0 + (360.0 - 68.0) * i as f32 / 32.0;
        let ((x0, z0), (x1, z1)) = (plan(a(i)), plan(a(i + 1)));
        let mid = ((x0 + x1) / 2.0, (z0 + z1) / 2.0);
        let toward = [-mid.0, 0.0, -5.2 - mid.1];
        for (y0, y1, c) in [(top, top + 0.16, GILT), (top + 0.16, top + 0.62, shade(IVORY, 0.8)), (top + 0.62, top + 0.72, GILT), (top + 0.72, 9.0, [66, 10, 20])] {
            out.push(quad([[x0, y0, z0], [x1, y0, z1], [x1, y1, z1], [x0, y1, z0]], toward, color(c)));
        }
    }
}

/// The stalls from in front, from row `first` back: as many in each as the horseshoe has room for.
fn crowd(out: &mut Hall, first: usize, small: bool) {
    for row in first..if small { 5 } else { 9 } {
        let (z, y) = row_at(row);
        let room = 5.3 * (1.0 - ((z + 5.2) / 5.95).powi(2)).max(0.0).sqrt() - 0.75;
        let n = ((room * 2.0 / 0.62) as usize).clamp(3, 14);
        for i in 0..n {
            let x = seat_x(row, i, n);
            let who = (row * 100 + i) as u32;
            let m = guest(who, [x, y, z], PI);
            let level = if small { Level::Speck } else if row <= first + 1 { Level::Hero } else if row < first + 4 { Level::Mid } else { Level::Low };
            out.sit(&m, level, who, row as f32, if row < first + 3 { 200 + who as u16 } else { 0 }, if small { 4 } else if row < first + 2 { 14 } else if row < first + 4 { 8 } else { 6 }, false);
            if row < first + 3 {
                chair(&mut out.fixed, [x, y, z - 0.24], true, small);
            }
        }
    }
}

/// The stage from over it: no arch, and no board.
fn from_above(small: bool) -> Mesh {
    let mut out = Mesh::new();
    stage(&mut out, small);
    out.push(quad([[-4.0, 0.0, -3.0], [4.0, 0.0, -3.0], [4.0, 0.0, 0.0], [-4.0, 0.0, 0.0]], [0.0, 1.0, 0.0], color([44, 22, 22])));
    // The marks where she's meant to be, in tape.
    let y = DECK + 0.006;
    for (x, z) in [(0.0f32, 0.85f32), (1.5, 0.5), (-1.6, 1.4)] {
        for (a, b) in [((-0.16f32, -0.13f32), (0.16f32, 0.13f32)), ((-0.16, 0.13), (0.16, -0.13))] {
            let (dx, dz) = (b.0 - a.0, b.1 - a.1);
            let l = dx.hypot(dz).max(1e-3);
            let (nx, nz) = (-dz / l * 0.022, dx / l * 0.022);
            out.push(quad([[x + a.0 + nx, y, z + a.1 + nz], [x + b.0 + nx, y, z + b.1 + nz], [x + b.0 - nx, y, z + b.1 - nz], [x + a.0 - nx, y, z + a.1 - nz]], [0.0, 1.0, 0.0], color([255, 214, 60])));
        }
    }
    out
}

/// The board, on its chains, saying `line`, or nothing.
fn board(out: &mut Mesh, line: Option<Line>) {
    board_at(out, line, BOARD, [BOARD_HALF.0, BOARD_HALF.1]);
}

/// The same, let down as far as `at`.
fn board_at(out: &mut Mesh, line: Option<Line>, [x, y, z]: V3, [w, h]: [f32; 2]) {
    let shown = match line.and_then(|line| LINES.iter().position(|l| *l == line)) {
        Some(i) => color([255; 3]).unlit().shows(0, on_board(i), false),
        None => color([20, 12, 10]).unlit(),
    };
    let front = [0.0, 0.0, -1.0];
    out.extend(ided(slab([x - w - 0.05, y - h - 0.05, z], [x + w + 0.05, y + h + 0.05, z + 0.06], color(GILT)), 70));
    out.push(Face { id: 70, ..quad([[x - w, y - h, z - 0.012], [x + w, y - h, z - 0.012], [x + w, y + h, z - 0.012], [x - w, y + h, z - 0.012]], front, shown) });
    for side in [-1.0f32, 1.0] {
        out.extend(ided(rod([x + side * w * 0.8, y + h, z + 0.03], [x + side * w * 0.8, CROWN + 0.3, z + 0.03], 0.012, color(GILT)), 70));
    }
}

// --- Her --------------------------------------------------------------------------------------------------------------------------------------

/// Where a hand is: 0 its left, 1 its right.
fn hand(q: &Squeak, side: usize) -> V3 {
    let to = q.arms[side].0;
    let far = live::length(to);
    let to = if far > 0.385 { mul(to, 0.385 / far) } else { to };
    on(q, false, add([if side == 0 { 0.22 } else { -0.22 }, 0.60, 0.0], mul(to, 1.10)))
}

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
#[derive(Clone, Copy)]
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

/// The soprano, at a moment: how she stands, how far her hem's behind her, how far she's sunk into it, and how far it's flattened.
struct Diva {
    q: Squeak,
    swing: P,
    sink: f32,
    flat: f32,
    /// How far down each of her feet has come: seen only when she's on her back.
    feet: [f32; 2],
    /// Whether the sword's to be seen: it'd come through the dress when she's lying on it.
    armed: bool,
    props: Vec<Prop>,
}

/// What she is under it all, how big, and how much higher than her feet would have her the dress is.
const HER_FUR: Rgb = [156, 112, 86];
const HER_SIZE: f32 = 1.45;
const LIFT: f32 = 0.27;
/// How far out her hem goes, in her own measure.
const HEM: f32 = 0.80;

impl Diva {
    fn standing(at: V3) -> Diva {
        let mut q = rest(at, 0.0);
        (q.scale, q.hop, q.ears) = (HER_SIZE, LIFT, 0.4);
        paws::arms_of(&mut q, [CLUTCH, REST]);
        Diva { q, swing: (0.0, 0.0), sink: 0.0, flat: 0.0, feet: [0.0; 2], armed: true, props: Vec::new() }
    }

    /// How she stands inside the dress: off the floor, as nobody can tell.
    fn hopped(&self) -> Squeak {
        Squeak { hop: LIFT * (1.0 - self.sink), ..self.q }
    }

    /// The middle of her, for a light to be on.
    fn middle(&self) -> V3 {
        on(&self.hopped(), false, [0.0, 0.40, 0.0])
    }

    /// All of her that's to be seen from `eye`.
    fn build(&self, to: &mut Mesh, level: Level, eye: V3, small: bool) {
        let mut all = Mesh::new();
        let out = &mut all;
        let level = if small { Level::Low } else { level };
        let q = self.hopped();
        // Her own feet are never seen.
        let who = Mouse { pose: q, fur: HER_FUR, detail: Detail::Face, props: self.props.clone() };
        let body = Stood::of(&q, false);
        let head = Stood::of(&q, true);
        let feet = body.at([0.0, 0.24, 0.0]);
        let up = live::unit(sub(body.at([0.0, 1.0, 0.0]), body.at([0.0; 3])));
        out.extend(built(&who, level, true).into_iter().filter(|f| dot(sub(f.pts[0], feet), up) > 0.0).map(|f| Face { id: 900, ..f }));
        self.gown(out, &q, small);
        bodice(out, &body, small);
        if !small {
            tiara(out, &head);
        }
        if self.armed {
            sword(out, &body, small);
        }
        to.extend(all.into_iter().filter(|f| faces_us(f, eye)));
    }

    /// Her dress: a bell of three flounces, each with a red hem, and what's under it.
    fn gown(&self, out: &mut Mesh, q: &Squeak, small: bool) {
        let n = if small { 12 } else { 44 };
        // It hangs from her, not from her waist's bend; and it's on the floor however she squashes.
        let mut still = *q;
        (still.bend, still.twist, still.sway, still.hop, still.squash) = (0.0, 0.0, 0.0, 0.0, 1.0);
        still.legs = [Leg::default(); 2];
        let on = |p: V3| {
            let p = [p[0] * HER_SIZE, p[1] * HER_SIZE, p[2] * HER_SIZE * (1.0 - 0.42 * self.flat)];
            add(still.at, turn(turn(p, [still.tip, 0.0, still.list]), [0.0, still.facing, 0.0]))
        };
        let waist = 0.40 + LIFT * (1.0 - self.sink);
        let hem = HEM * (1.0 + 0.16 * self.sink);
        let lean = self.q.sway;
        // How far up it (0 the hem, 1 the waist), and how much further out than the bell there.
        let ring = |k: f32, more: f32, dip: f32| -> Vec<V3> {
            let r = 0.245 + (hem - 0.245) * (1.0 - k).max(0.0).powf(0.62) + more;
            (0..=n).map(|i| {
                let a = TAU * i as f32 / n as f32;
                let (s, c) = a.sin_cos();
                let fold = 1.0 + if i % 2 == 0 { 0.030 } else { -0.030 } * (1.0 - k * 0.6);
                let scallop = dip * (0.5 + 0.5 * (a * 11.0).cos());
                let off = (1.0 - k).powf(1.4);
                [r * fold * s + self.swing.0 * off - lean * 0.10 * k, waist * k + scallop + 0.012, -r * fold * c + self.swing.1 * off]
            }).map(on).collect()
        };
        let middle = |k: f32| on([self.swing.0 * (1.0 - k), waist * k, self.swing.1 * (1.0 - k)]);
        let mut woven = |a: &[V3], b: &[V3], inside: V3, c: Rgb, down: bool| {
            for i in 0..n {
                let pts = [a[i], a[i + 1], b[i + 1], b[i]];
                let mid = mul(add(pts[0], pts[2]), 0.5);
                let toward = if down { sub(on([0.0, -1.0, 0.0]), on([0.0; 3])) } else { sub(mid, inside) };
                out.push(Face { id: 901, ..quad(pts, toward, color(c)) });
            }
        };
        let flounces = [(0.0f32, 0.30f32), (0.28, 0.60), (0.58, 1.0)];
        for (i, (lo, hi)) in flounces.into_iter().enumerate() {
            let puff = 0.045 - 0.008 * i as f32;
            let (edge, band, mid, top) = (ring(lo, puff, 0.028), ring(lo + 0.055, puff + 0.004, 0.022), ring((lo + hi) / 2.0, puff * 0.9, 0.0), ring(hi, 0.0, 0.0));
            let inside = middle((lo + hi) / 2.0);
            woven(&edge, &band, inside, ROSE, false);
            woven(&band, &mid, inside, IVORY, false);
            woven(&mid, &top, inside, shade(IVORY, 0.96), false);
            if i > 0 {
                // The dark under its edge.
                woven(&edge, &ring(lo, 0.0, 0.0), inside, [150, 104, 104], true);
            }
        }
        // Petticoats, for whoever sees them.
        let below: V3 = sub(on([0.0, -1.0, 0.0]), on([0.0; 3]));
        if below[1] > -HER_SIZE * 0.97 {
            let rings: Vec<Vec<V3>> = (0..=6).map(|j| {
                let r = hem * (1.0 - j as f32 / 6.6);
                (0..=n).map(|i| {
                    let (s, c) = (TAU * i as f32 / n as f32).sin_cos();
                    let y = 0.02 + 0.016 * j as f32 + if i % 2 == 0 { 0.03 } else { 0.0 };
                    on([r * s + self.swing.0, y, -r * c + self.swing.1])
                }).collect()
            }).collect();
            for (j, two) in rings.windows(2).enumerate() {
                woven(&two[0], &two[1], [0.0; 3], if j % 2 == 0 { [255, 250, 244] } else { [246, 160, 178] }, true);
            }
            let hub = on([self.swing.0, 0.14, self.swing.1]);
            if let Some(last) = rings.last() {
                for i in 0..n {
                    out.push(Face { id: 901, ..quad([last[i], last[i + 1], hub, hub], below, color([190, 70, 96])) });
                }
            }
            // Her stockings, and the soles of her shoes: one has a hole in it.
            for (i, side) in [1.0f32, -1.0].into_iter().enumerate() {
                let down = self.feet[i];
                let ankle = [0.20 * side, -0.26, 0.10];
                out.extend(ided(rod(on([0.16 * side, 0.20, 0.03]), on(ankle), if small { 0.085 } else { 0.068 } * HER_SIZE, color([250, 214, 206])), 906 + i as u16));
                // It tips at the ankle: its toe comes down to the beat.
                let (s, c) = (0.18 + 0.75 * down).sin_cos();
                let (ts, tc) = (0.22 * side).sin_cos();
                let put = |u: f32, along: f32, deep: f32| {
                    let (z, y) = (-(along * c) + deep * s, -(along * s) - deep * c);
                    on(add(ankle, [u * tc - z * ts, y - 0.02, z * tc + u * ts]))
                };
                // Its outline, from the heel round by the toe.
                let round = if small { 8 } else { 18 };
                let edge = |j: usize, more: f32| {
                    let (s, c) = (TAU * j as f32 / round as f32).sin_cos();
                    let along = 0.12 - 0.20 * c;
                    let half = 0.082 + 0.022 * smooth(along / 0.3) - 0.016 * hop(span(along, 0.0, 0.16));
                    ((half + more) * s, 0.12 - (0.20 + more) * c)
                };
                for j in 0..round {
                    let ((u0, a0), (u1, a1)) = (edge(j, 0.0), edge(j + 1, 0.0));
                    let ((v0, b0), (v1, b1)) = (edge(j, 0.018), edge(j + 1, 0.018));
                    let id = 908 + i as u16;
                    out.push(Face { id, ..quad([put(u0, a0, 0.06), put(u1, a1, 0.06), put(0.0, 0.12, 0.06), put(0.0, 0.12, 0.06)], below, color([226, 178, 120])) });
                    out.push(Face { id, ..quad([put(u0, a0, 0.06), put(u1, a1, 0.06), put(v1, b1, 0.0), put(v0, b0, 0.0)], below, color(ROSE)) });
                    let away = sub(put(v0, b0, 0.0), put(0.0, 0.12, 0.0));
                    out.push(Face { id, ..quad([put(v0, b0, 0.0), put(v1, b1, 0.0), put(v1 * 0.8, b1, -0.09), put(v0 * 0.8, b0, -0.09)], away, color(shade(ROSE, 0.75))) });
                    if i == 0 && !small {
                        let hole = |j: usize, r: f32| { let (s, c) = (TAU * j as f32 / round as f32).sin_cos(); put(r * s, 0.215 + r * c, 0.066) };
                        out.push(quad([hole(j, 0.036), hole(j + 1, 0.036), put(0.0, 0.215, 0.066), put(0.0, 0.215, 0.066)], below, color([250, 214, 206])));
                    }
                }
                out.extend(ided(slab_on(&put, [-0.05, -0.075, 0.06], [0.05, 0.02, 0.13], color(shade(ROSE, 0.6))), 910 + i as u16));
            }
        }
    }
}

/// A block between two corners, wherever `put` puts them.
fn slab_on(put: &impl Fn(f32, f32, f32) -> V3, lo: V3, hi: V3, mat: Mat) -> Mesh {
    let mid = put((lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, (lo[2] + hi[2]) / 2.0);
    let p = |x: usize, y: usize, z: usize| put([lo[0], hi[0]][x], [lo[1], hi[1]][y], [lo[2], hi[2]][z]);
    let sides = [
        [p(0, 0, 0), p(1, 0, 0), p(1, 1, 0), p(0, 1, 0)],
        [p(0, 0, 1), p(1, 0, 1), p(1, 1, 1), p(0, 1, 1)],
        [p(0, 0, 0), p(1, 0, 0), p(1, 0, 1), p(0, 0, 1)],
        [p(0, 1, 0), p(1, 1, 0), p(1, 1, 1), p(0, 1, 1)],
        [p(0, 0, 0), p(0, 1, 0), p(0, 1, 1), p(0, 0, 1)],
        [p(1, 0, 0), p(1, 1, 0), p(1, 1, 1), p(1, 0, 1)],
    ];
    sides.map(|pts| quad(pts, sub(mul(add(pts[0], pts[2]), 0.5), mid), mat)).into()
}

/// A ball at `c` of whatever stands at `on`, `n` round.
fn ball(out: &mut Mesh, on: &Stood, c: V3, r: V3, n: usize, col: Rgb, id: u16) {
    let rows = (n / 2).max(2);
    let p = |i: usize, j: usize| {
        let ((sl, cl), (sa, ca)) = ((PI * j as f32 / rows as f32 - FRAC_PI_2).sin_cos(), (TAU * i as f32 / n as f32).sin_cos());
        on.at(add(c, [r[0] * cl * sa, r[1] * sl, r[2] * cl * ca]))
    };
    let mid = on.at(c);
    for j in 0..rows {
        for i in 0..n {
            let pts = [p(i, j), p(i + 1, j), p(i + 1, j + 1), p(i, j + 1)];
            out.push(Face { id, ..quad(pts, sub(mul(add(pts[0], pts[2]), 0.5), mid), color(col).bent([TAU / n as f32, PI / rows as f32])) });
        }
    }
}

/// Over her chest: red, laced with gold, and a sleeve like a cloud at each shoulder.
fn bodice(out: &mut Mesh, body: &Stood, small: bool) {
    let n = if small { 6 } else { 16 };
    const ROWS: [P; 5] = [(0.36, 0.262), (0.42, 0.292), (0.50, 0.278), (0.565, 0.240), (0.60, 0.205)];
    let ring = |(y, r): P| -> Vec<V3> { (0..=n).map(|i| { let (s, c) = (TAU * i as f32 / n as f32).sin_cos(); body.at([r * s, y + 0.018 * c, -r * c * 0.93]) }).collect() };
    let mid = body.at([0.0, 0.46, 0.0]);
    let each = if small { 2 } else { 1 };
    for j in (0..ROWS.len() - 1).step_by(each) {
        let (a, b) = (ring(ROWS[j]), ring(ROWS[j + each]));
        for i in 0..n {
            let pts = [a[i], a[i + 1], b[i + 1], b[i]];
            out.push(Face { id: 902, ..quad(pts, sub(mul(add(pts[0], pts[2]), 0.5), mid), color(if j + each == ROWS.len() - 1 { GILT } else { ROSE }).bent([TAU / n as f32, 0.3])) });
        }
    }
    if !small {
        // Its laces.
        for i in 0..4 {
            let y = 0.395 + 0.040 * i as f32;
            for (a, b) in [(-0.075f32, 0.075f32), (0.075, -0.075)] {
                out.extend(ided(rod(body.at([a, y, -0.272]), body.at([b, y + 0.040, -0.272]), 0.0075 * HER_SIZE, color(BRIGHT_GILT)), 902));
            }
        }
    }
    for side in [-1.0f32, 1.0] {
        ball(out, body, [0.245 * side, 0.595, 0.0], [0.115, 0.095, 0.110], if small { 5 } else { 10 }, IVORY, 903);
    }
}

/// Gold, five points of it between her ears, and one red stone.
fn tiara(out: &mut Mesh, head: &Stood) {
    const N: usize = 5;
    let at = |k: f32, up: f32, more: f32| {
        let a = lerp(-0.62, 0.62, k);
        head.at([(0.165 + more) * a.sin(), 0.925 + up, -0.02 - (0.150 + more) * a.cos()])
    };
    let mid = head.at([0.0, 0.93, 0.0]);
    for i in 0..N {
        let (a, b) = (i as f32 / N as f32, (i + 1) as f32 / N as f32);
        let k = (a + b) / 2.0;
        let tall = 0.10 + 0.09 * (1.0 - (k * 2.0 - 1.0).abs());
        for (pts, c) in [([at(a, 0.0, 0.0), at(b, 0.0, 0.0), at(b, 0.04, 0.008), at(a, 0.04, 0.008)], GILT), ([at(a, 0.04, 0.008), at(b, 0.04, 0.008), at(k, tall, 0.02), at(k, tall, 0.02)], BRIGHT_GILT)] {
            let out_of = sub(pts[0], mid);
            out.push(Face { id: 904, ..quad(pts, out_of, color(c)) });
            out.push(Face { id: 904, ..quad(pts, mul(out_of, -1.0), color(shade(c, 0.6))) });
        }
    }
    ball(out, head, [0.0, 0.955, -0.190], [0.028, 0.032, 0.018], 6, [236, 26, 50], 904);
}

/// The sword that's killed her: under her arm, where everybody can see it.
fn sword(out: &mut Mesh, body: &Stood, small: bool) {
    let (hilt, tip) = ([0.255f32, 0.50, -0.38], [0.47f32, 0.40, 0.62]);
    let at = |k: f32| lerp3(hilt, tip, k);
    let steel: Rgb = [206, 220, 236];
    let blade = |a: V3, b: V3, half: f32, c: Rgb| rod(body.at(a), body.at(b), half * HER_SIZE, color(c));
    out.extend(ided(blade(at(0.0), at(1.0), if small { 0.03 } else { 0.014 }, steel), 905));
    if !small {
        let along = live::unit(sub(tip, hilt));
        let up = live::unit(cross(along, [1.0, 0.0, 0.0]));
        out.extend(ided(blade(add(at(0.0), mul(up, -0.11)), add(at(0.0), mul(up, 0.11)), 0.014, GILT), 905));
        out.extend(ided(blade(at(0.0), at(-0.13), 0.013, DEEP_GILT), 905));
        ball(out, body, at(-0.15), [0.026; 3], 6, BRIGHT_GILT, 905);
    }
}

// --- What's painted --------------------------------------------------------------------------------------------------------------------------

/// The sheet: the curtain with the song's name on it, everything the board has to say, the sky, and a programme.
fn paint(go: &Go, small: bool) -> Sheet {
    let mut px = vec![[0u8; 3]; SHEET.0 * SHEET.1];
    let mut lay = |r: [u16; 4], s: &Stage| {
        let [x, y, w, h] = r.map(usize::from);
        for (j, row) in s.pixels().as_chunks::<4>().0.chunks_exact(w).take(h).enumerate() {
            for (i, p) in row.iter().enumerate() {
                if let Some(to) = px.get_mut((y + j) * SHEET.0 + x + i) {
                    *to = [p[2], p[1], p[0]];
                }
            }
        }
    };
    let made = |r: [u16; 4]| Stage::new(usize::from(r[2]), usize::from(r[3]));
    let mut s = made(ON_CURTAIN);
    curtain_cloth(&mut s, go, small);
    lay(ON_CURTAIN, &s);
    let mut s = made(ON_SKY);
    sky(&mut s);
    lay(ON_SKY, &s);
    let mut s = made(ON_PAGE);
    page(&mut s, go);
    lay(ON_PAGE, &s);
    for (i, line) in LINES.into_iter().enumerate() {
        let r = on_board(i);
        let mut s = made(r);
        let text = match line {
            Line::Title => go.title,
            Line::Artist => go.artist,
            Line::Dying => t::SHE_IS_DYING.t(),
            Line::Still => t::STILL_DYING.t(),
            Line::NotYet => t::NOT_YET.t(),
            Line::Better => t::FEELS_BETTER.t(),
            Line::Waiting => t::SHE_IS_WAITING.t(),
            Line::Over => t::ITS_OVER.t(),
            Line::Tomorrow => t::TOMORROW.t(),
        };
        said(&mut s, text);
        lay(r, &s);
    }
    live::sheet(SHEET.0, SHEET.1, px)
}

/// A line on the board: lamps behind letters cut in black glass.
fn said(s: &mut Stage, text: &str) {
    let wide = s.wide();
    s.ground(Paint::Along((0.0, 0.0), (0.0, 480.0), &[(0.0, [30, 18, 14]), (0.5, [16, 9, 8]), (1.0, [24, 13, 10])]));
    let text = text.to_uppercase();
    let (w, cap) = fitted(&BOARDED, &text, 268.0, 150.0, wide - 200.0, 0.06);
    s.say(&w, (wide / 2.0, 240.0 - cap / 2.0), cap, Set::Middle, [255, 232, 168]);
}

/// The front curtain: velvet, a gold hem, and the song's name on it as big as it goes.
fn curtain_cloth(s: &mut Stage, go: &Go, small: bool) {
    let wide = s.wide();
    s.ground(Paint::Along((0.0, 0.0), (0.0, 480.0), &[(0.0, [112, 10, 24]), (0.6, [176, 20, 38]), (1.0, [150, 14, 32])]));
    let gold = [(0.0, [255, 238, 168]), (0.45, [240, 188, 74]), (1.0, [168, 104, 30])];
    s.fill(&Path::rect(0.0, 430.0, wide, 34.0), &Map::ID, Paint::Along((0.0, 430.0), (0.0, 464.0), &gold));
    s.fill(&Path::rect(0.0, 418.0, wide, 5.0), &Map::ID, [240, 188, 74]);
    let title = go.title.to_uppercase();
    let (most, tall) = (wide * 0.80, 212.0);
    let set = [5.0f32, 7.0, 9.0, 12.0, 16.0, 22.0, 30.0].into_iter().map(|w| wrapped(&GILDED, &title, w, 0.03)).filter(|l| !l.is_empty()).map(|l| {
        let widest = l.iter().map(|w| w.wide).fold(0.1, f32::max);
        let cap = (most / widest).min(tall / (l.len() as f32 * 1.42 - 0.42)).min(110.0);
        (l, cap)
    }).max_by(|a, b| a.1.total_cmp(&b.1));
    if let Some((lines, cap)) = set {
        let all = cap * (lines.len() as f32 * 1.42 - 0.42);
        let top = 268.0 - all / 2.0;
        for (i, l) in lines.iter().enumerate() {
            let y = top + cap * 1.42 * i as f32;
            let x = (wide - l.wide * cap) / 2.0;
            let path = l.path().moved(&put(x, y, cap, 0.0));
            if !small {
                s.fill(&look::pulled(&path, cap * 0.055, cap * 0.075), &Map::ID, [70, 4, 14]);
                s.fill(&look::pulled(&path, cap * 0.022, cap * 0.030), &Map::ID, [150, 88, 24]);
            }
            s.fill(&path, &Map::ID, Paint::Along((0.0, y), (0.0, y + cap), &gold));
        }
    }
}

/// A programme's cover: cream, two gold lines round it, what's on and who's to blame.
fn page(s: &mut Stage, go: &Go) {
    let wide = s.wide();
    s.ground([248, 236, 210]);
    for (inset, thick, c) in [(12.0f32, 7.0f32, CRIMSON), (25.0, 2.5, [190, 132, 44])] {
        for r in [[inset, inset, wide - inset * 2.0, thick], [inset, 480.0 - inset - thick, wide - inset * 2.0, thick], [inset, inset, thick, 480.0 - inset * 2.0], [wide - inset - thick, inset, thick, 480.0 - inset * 2.0]] {
            s.fill(&Path::rect(r[0], r[1], r[2], r[3]), &Map::ID, c);
        }
    }
    s.fill(&Path::circle((wide / 2.0, 104.0), 46.0), &Map::ID, CRIMSON);
    let mark = &logo().all;
    let [x0, y0, x1, y1] = mark.bounds();
    let k = 58.0 / (x1 - x0).max(y1 - y0).max(1e-3);
    s.fill(&mark.moved(&Map([k, 0.0, wide / 2.0 - (x0 + x1) / 2.0 * k, 0.0, k, 104.0 - (y0 + y1) / 2.0 * k])), &Map::ID, [255, 226, 142]);
    let title = go.title.to_uppercase();
    let set = [5.0f32, 7.0, 9.0, 12.0, 16.0].into_iter().map(|w| wrapped(&GILDED, &title, w, 0.02)).filter(|l| !l.is_empty()).map(|l| {
        let widest = l.iter().map(|w| w.wide).fold(0.1, f32::max);
        let cap = ((wide - 78.0) / widest).min(190.0 / (l.len() as f32 * 1.45 - 0.45)).min(62.0);
        (l, cap)
    }).max_by(|a, b| a.1.total_cmp(&b.1));
    if let Some((lines, cap)) = set {
        let top = 268.0 - cap * (lines.len() as f32 * 1.45 - 0.45) / 2.0;
        for (i, l) in lines.iter().enumerate() {
            s.say(l, (wide / 2.0, top + cap * 1.45 * i as f32), cap, Set::Middle, INK);
        }
    }
    let (w, cap) = fitted(&SLOPING, go.artist, 30.0, 14.0, wide - 80.0, 0.02);
    s.say(&w, (wide / 2.0, 410.0), cap, Set::Middle, CRIMSON);
}

/// The sky: a cloth of storm, painted by somebody who liked clouds.
fn sky(s: &mut Stage) {
    let wide = s.wide();
    s.ground(Paint::Along((0.0, 0.0), (0.0, 480.0), &[(0.0, [24, 26, 66]), (0.45, [30, 96, 118]), (0.72, [120, 196, 176]), (1.0, [214, 226, 178])]));
    // Each a heap of rounds, its foot flat: an inked edge, a body, and the light on top of it.
    for (i, (x, y, k, c)) in [(0.16f32, 120.0f32, 1.25f32, [66, 52, 104]), (0.80, 96.0, 1.5, [58, 46, 98]), (0.50, 60.0, 1.1, [48, 40, 90]), (0.36, 214.0, 0.8, [92, 84, 136]), (0.94, 220.0, 0.95, [92, 84, 136]), (0.02, 246.0, 0.8, [108, 104, 150])].into_iter().enumerate() {
        let puffs: Vec<(P, f32)> = (0..7).map(|j| {
            let u = j as f32 / 6.0 * 2.0 - 1.0;
            ((x * wide + u * 92.0 * k, y - 34.0 * k * (1.0 - u * u) - 14.0 * k * chance(i as u32, j)), (26.0 + 20.0 * (1.0 - u.abs()) + 8.0 * chance(i as u32, j + 20)) * k)
        }).collect();
        for (grow, dx, c) in [(5.0f32, 0.0f32, INK), (0.0, 0.0, lit(c, 0.42)), (-6.0, 6.0, c)] {
            for (p, r) in &puffs {
                s.fill(&Path::circle((p.0 + dx, p.1 + dx * 1.3), (r + grow).max(1.0)), &Map::ID, c);
            }
        }
    }
}
