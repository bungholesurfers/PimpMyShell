//! Everybody in the park, moment after moment, and the camera that's on Number One.
//!
//! - **Number One's time** goes by the clock: two minutes' skating, as a game's run is; then to his spot by the flag, where he does
//!   what he does there (moves.rs), or off his board and over to where people are; and off again. Anybody who looks in finds him
//!   at what the clock has him at.
//! - **The crew** skate the whole time, but for a rest now and then. **The others** are on foot: they sit, eat, talk, look on, and
//!   go from one place to another.
//! - **Nobody goes through anybody.** A skater leaves a rail or a ramp to whoever's on it or nearer to it, if he looks (player.rs's
//!   `taken`); and he sees who he's going to run into and goes round them if he can. Now and then he doesn't, or can't.
//! - **It's a world, not a film of one:** each moment's made from the one before (`Show::at`), and the last few seconds are kept,
//!   for whoever's looking a little behind. After a while with nobody looking it begins again, a few seconds before they do.

use std::collections::VecDeque;
use std::f32::consts::{FRAC_PI_2, PI};
use std::sync::Arc;

use crate::acting::{Actor, after, carrying, facing, fall_dust, middle, walking};
use crate::body::{DT, Event, Fell, Skater, State, What};
use crate::camera::{Chase, Eye, HOME, Stroll};
use crate::foot::{Ground, RUN, WALK, Walk, far};
use crate::level::{Level, heading, way};
use crate::luck::Luck;
use crate::math::{UP, V3, add, cross, dot, ease, len, lerp, mul, near, on, sub};
use crate::moves::{self, Clip, Kind, Stance, When, afoot, crouch, hover, pop, ride, squat, touch, tuck, within};
use crate::park::plan;
use crate::player::{Player, Style, TRIES};
use crate::rig::ch::*;
use crate::rig::{Pose, Xf};
use crate::score::{Banked, Item, Score};
use crate::tricks::{Sort, Trick};

/// How many moments a second there are, and how many of the skating's steps each is.
pub const RATE: i64 = 60;
const STEPS: usize = 2;
const TICK: f32 = STEPS as f32 * DT;

/// What he's in, as the station has it.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Mood {
    #[default]
    Fine,
    /// The urine processor's distilling: now and then, a mug of it.
    Distilling,
    /// The tank's nearly full, and so's he.
    Bursting,
    /// The signal's lost: no skating; he stands with the board and tries for reception.
    Lost,
}

/// What's going on that he answers to: when the tank last went up, when it was flushed, when nothing had played for a while, when the
/// station came up over your house (ms since 1970, if lately); and how many times he's been told to skate, and to do something where he stands.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Ask {
    pub mood: Mood,
    pub went: Option<i64>,
    pub flush: Option<i64>,
    pub bored: Option<i64>,
    pub over: Option<i64>,
    pub skate: u32,
    pub trick: u32,
}

// --- What's seen of it ------------------------------------------------------------------------------------------------------------

/// Somebody, as they are at a moment. The first's Number One.
#[derive(Clone, Copy, Debug)]
pub struct Figure {
    pub who: u8,
    pub pose: Pose,
    pub at: Xf,
    /// Whether they've a board; whether it's under them, and on flat ground.
    pub board: bool,
    pub riding: bool,
    pub grounded: bool,
    /// Not here at all: in the porta-pod.
    pub hidden: bool,
}

/// Dust, or sparks: how old, where, how much; and for sparks, which way they go.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Puff {
    pub age: f32,
    pub at: V3,
    pub much: f32,
    pub way: Option<V3>,
}

/// How he's riding, when it's not his own way.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ridden {
    Switch,
    Fakie,
}

/// What the picture's words say of his skating.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Said {
    /// The combo: each trick, and how long ago it was called. The one he's in; or the last, for a little after it ended.
    pub combo: Vec<(Item, f32)>,
    /// How it ended, and how long ago.
    pub ended: Option<(Banked, f32)>,
    pub gauge: f32,
    pub lit: bool,
    /// His balance, -1 to 1, and whether it's lengthways (two wheels).
    pub balance: Option<(f32, bool)>,
    pub ridden: Option<Ridden>,
    /// What's left of his two minutes, while he's on them.
    pub left: Option<f32>,
    /// Since the last flush.
    pub total: i64,
    /// He's in the porta-pod: how far through it.
    pub away: Option<f32>,
    /// How long ago somebody ran into him and he went down, for a little after.
    pub bumped: Option<f32>,
}

/// Which of the cameras it is.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Shot {
    #[default]
    Home,
    Chase,
    Stroll,
}

/// A moment of it.
#[derive(Clone, Debug)]
pub struct Frame {
    pub people: Vec<Figure>,
    /// The camera that's on; the one behind him, whether it's on or not; and which shot it is, and how many times it's cut.
    pub eye: Eye,
    pub chase: Eye,
    pub shot: Shot,
    pub cuts: u32,
    pub puffs: Vec<Puff>,
    pub said: Said,
    /// What he's doing where he stands, if it's one of the moves: which, and how far into it.
    pub doing: Option<(&'static str, f32)>,
    /// Where he's going, and how fast.
    pub going: V3,
    /// Whether the home shot's on him, and settled; and how much of the camera's is the home shot, as it eases to it and from it.
    pub home: bool,
    pub homely: f32,
    /// How long it's been since anybody last fell, in seconds: since it began, where nobody has.
    pub clean: f32,
}

// --- Where things are done ---------------------------------------------------------------------------------------------------------

/// What's done by people who aren't skating.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Act {
    Look,
    Eat,
    Talk,
    Phone,
    Wait,
    Vend,
}

/// Somewhere to be, on foot: where they stand for it and which way they face; where they sit, if they do, and how high; and what's
/// done there.
struct Place {
    at: [f32; 2],
    h: f32,
    seat: Option<([f32; 2], f32)>,
    acts: &'static [Act],
}

const fn stood(x: f32, z: f32, h: f32, acts: &'static [Act]) -> Place {
    Place { at: [x, z], h, seat: None, acts }
}

const fn sat(x: f32, z: f32, h: f32, seat: [f32; 2], high: f32, acts: &'static [Act]) -> Place {
    Place { at: [x, z], h, seat: Some((seat, high)), acts }
}

const SOUTH: f32 = FRAC_PI_2;
const NORTH: f32 = -FRAC_PI_2;
const PLACES: [Place; 14] = [
    // At the kiosk's counter; by the cart.
    stood(-5.6, 44.9, NORTH, &[Act::Talk, Act::Phone]),
    stood(-4.3, 44.9, NORTH, &[Act::Eat, Act::Talk]),
    stood(3.2, 45.8, NORTH, &[Act::Eat, Act::Talk]),
    // On the bench, and on the picnic tables' seats, looking on.
    sat(-0.1, 45.7, SOUTH, [-0.1, 46.36], 0.46, &[Act::Look, Act::Phone]),
    sat(0.9, 45.7, SOUTH, [0.9, 46.36], 0.46, &[Act::Look, Act::Eat, Act::Talk]),
    sat(-12.1, 43.7, SOUTH + 0.2, [-11.95, 44.48], 0.45, &[Act::Look, Act::Eat]),
    sat(-11.3, 43.6, SOUTH + 0.2, [-11.17, 44.38], 0.45, &[Act::Look, Act::Talk]),
    sat(-14.9, 45.6, SOUTH - 0.1, [-15.0, 46.3], 0.45, &[Act::Look, Act::Eat, Act::Phone]),
    // Waiting for the porta-pod.
    stood(-16.7, 47.4, PI, &[Act::Wait, Act::Phone]),
    // Stood about, along the edge of it all, looking on.
    stood(-8.6, 43.6, SOUTH + 0.2, &[Act::Look]),
    stood(-2.4, 43.9, SOUTH - 0.1, &[Act::Look, Act::Talk]),
    stood(5.6, 44.2, SOUTH + 0.1, &[Act::Look, Act::Phone]),
    // On the sofa.
    sat(27.7, 11.5, PI, [28.5, 11.5], 0.42, &[Act::Look, Act::Phone, Act::Eat]),
    sat(27.7, 12.4, PI, [28.5, 12.4], 0.42, &[Act::Look, Act::Talk]),
];
/// Those of them he goes to himself: at the counter, by the cart, and in front of it all.
const VISITS: [usize; 4] = [0, 1, 2, 10];
/// Behind the cart.
const VENDOR: Place = stood(3.7, 48.75, SOUTH, &[Act::Vend]);
/// The porta-pod's door, and the way in at it.
const POD: ([f32; 2], f32) = ([-18.2, 47.3], NORTH);
/// Where he leaves his wheels, to walk over to it all; and nearer the porta-pod.
const KERB: ([f32; 2], f32) = ([-3.2, 41.4], 0.0);
const BY_POD: ([f32; 2], f32) = ([-14.4, 41.8], 0.0);
/// His spot.
pub const SPOT: ([f32; 2], f32) = ([0.0, 0.0], 0.0);
/// How near counts as there.
const THERE: f32 = 1.5;
/// Where the crew take a breather, out of everybody's way.
const BREATHERS: [([f32; 2], f32); 8] = [([-6.8, 41.6], 0.1), ([9.8, 41.2], -0.2), ([-12.0, 8.2], 0.4), ([6.2, 1.6], 0.5), ([19.0, 23.2], PI), ([-29.5, -23.0], 0.6), ([27.0, -14.0], 2.6), ([-24.5, -32.5], 0.9)];

/// The clock's round: so long, of which so much is skating; and one in how many of them he goes to see people at the end, rather
/// than to his spot.
const ROUND: f32 = 165.0;
const SKATING: f32 = 120.0;
const OUT_IN: i64 = 3;

// --- A thing to do --------------------------------------------------------------------------------------------------------------------

/// A move: one that's always there, or one made to the length that's wanted.
#[derive(Clone)]
enum Of {
    Kept(&'static Clip),
    Made(Arc<Clip>),
}

impl std::ops::Deref for Of {
    type Target = Clip;
    fn deref(&self) -> &Clip {
        match self {
            Of::Kept(c) => c,
            Of::Made(c) => c,
        }
    }
}

/// One thing after another: what somebody's doing, and what's next.
#[derive(Clone)]
enum Step {
    /// On his board, as he likes, till then (seconds on the world's clock), and the end of what he's in the middle of.
    Skate(f64),
    /// On his board to somewhere, to stop there; his board's nose so, as it'll be.
    Over([f32; 2], f32),
    /// The last little way, with a hop: from how far off it, and how far round.
    Hop(V3, f32),
    Move(Of),
    /// On foot to somewhere, to face so; how fast.
    Walk([f32; 2], f32, f32),
    /// There: doing what, for how long, sat on what.
    Do(Act, f32, Option<([f32; 2], f32)>),
    Away(f32),
}

fn kept(name: &str) -> Step {
    Step::Move(Of::Kept(named(name)))
}

fn made(c: Clip) -> Step {
    Step::Move(Of::Made(Arc::new(c)))
}

const HOP: f32 = 1.0;
const HOP_UP: f32 = 0.26;
const HOP_AIR: f32 = 0.36;

/// Somebody.
struct Person {
    who: u8,
    /// Whether he's one who skates.
    skates: bool,
    s: Skater,
    player: Player,
    score: Score,
    actor: Actor,
    walk: Walk,
    /// What he's doing, how far into it, and what's after.
    step: Step,
    t: f32,
    next: VecDeque<Step>,
    luck: Luck,
    pose: Pose,
    high: f32,
    /// How far he's sat down.
    sitting: f32,
    /// Which place he's at, or off to; and how much longer he's cheering.
    place: Option<usize>,
    cheer: f32,
    /// How long he's been trying to get somewhere on his board.
    sent: f32,
    /// How long he's been out of the park on it.
    astray: f32,
}

impl Person {
    fn new(who: u8, skates: bool, style: Style, g: &'static Ground, at: [f32; 2], h: f32, seed: u64) -> Person {
        let s = Skater::new([at[0], 0.0, at[1]], h);
        Person {
            who,
            skates,
            s,
            player: Player::new(style, g, seed ^ 0x51).trying(TRIES[usize::from(who > 0)]),
            score: Score::default(),
            actor: Actor::new(&s, seed as u32),
            walk: Walk::at(at, h + FRAC_PI_2),
            step: Step::Skate(0.0),
            t: 0.0,
            next: VecDeque::new(),
            luck: Luck::new(seed),
            pose: if skates { ride() } else { afoot() },
            high: 0.0,
            sitting: 0.0,
            place: None,
            cheer: 0.0,
            sent: 0.0,
            astray: 0.0,
        }
    }

    /// Whether his board's under him and the skating has him.
    fn rides(&self) -> bool {
        matches!(self.step, Step::Skate(_) | Step::Over(..))
    }

    fn on_foot(&self) -> bool {
        matches!(self.step, Step::Walk(..) | Step::Do(..) | Step::Away(_))
    }

    /// Where he is, and how he's going.
    fn p(&self) -> V3 {
        if self.rides() { self.s.p } else { [self.walk.p[0], self.high, self.walk.p[1]] }
    }

    fn flat_p(&self) -> [f32; 2] {
        let p = self.p();
        [p[0], p[2]]
    }

    fn v(&self) -> V3 {
        if self.rides() {
            return self.s.v;
        }
        let [x, z] = self.walk.going();
        [x, 0.0, z]
    }

    /// Where his board's nose points, or would if he put it down.
    fn nose(&self) -> f32 {
        if self.rides() { heading(self.s.nose) } else { self.walk.h - FRAC_PI_2 }
    }

    /// On to what's next, from what he was at: where he is stays the same, whichever has him.
    fn take_up(&mut self, step: Step) {
        let (p, nose, rode) = (self.p(), self.nose(), self.rides());
        (self.t, self.sent, self.step) = (0.0, 0.0, step);
        match (self.rides(), rode) {
            (true, false) => {
                self.s = Skater::new(p, nose);
                self.actor = Actor::new(&self.s, self.luck.draw() as u32);
                self.actor.pose = self.pose;
                (self.player.hands, self.player.sent) = (None, None);
            }
            (true, true) => self.player.sent = None,
            (false, true) => {
                self.walk = Walk::at([p[0], p[2]], nose + FRAC_PI_2);
                self.high = p[1];
                self.pose = self.actor.pose;
            }
            (false, false) => {}
        }
    }
}

// --- The park, going on ---------------------------------------------------------------------------------------------------------------

struct World {
    l: &'static Level,
    g: &'static Ground,
    /// Which moment it is; and how many steps it's gone since it began, its clock (`now`).
    k: i64,
    steps: u64,
    people: Vec<Person>,
    ask: Ask,
    /// What he's answered already.
    answered: Ask,
    chase: Chase,
    stroll: Stroll,
    shot: Shot,
    /// The shot before this one, as it was left; how far it's come from it, and how long that takes.
    from: Eye,
    homely: (f32, f32),
    come: f32,
    over: f32,
    eye: Eye,
    /// The one behind him, on or not.
    last: Eye,
    cuts: u32,
    puffs: Vec<Puff>,
    said: Said,
    /// When each trick in his combo was called.
    calls: Vec<f64>,
    /// The last few things he did at his spot.
    did: [&'static str; 4],
    /// When anybody last fell, or it began: a moment.
    fell: i64,
    out: Vec<Event>,
}

/// The crew's ways of skating: one for the ramps; one for edges; one for manuals and the flat, who isn't very good yet; one old
/// hand who goes anywhere and takes it slow; one who throws himself at everything and falls a lot; one for ledges and the lips of
/// things, smooth. Then as many again: a vert skater, high and clean; two who go about the flat and the low things, one just
/// learning; one for rails; one who's always on something, edge to edge; and one who'll try anything once.
const CREW: [Style; 12] = [
    Style { skill: 0.9, bold: 0.8, vert: 1.8, edge: 0.6, manual: 0.7, flat: 0.5, best: [Trick::Method, Trick::Melon, Trick::Impossible, Trick::Indy] },
    Style { skill: 0.82, bold: 0.6, vert: 0.6, edge: 1.8, manual: 1.0, flat: 0.8, best: [Trick::Kickflip, Trick::TreFlip, Trick::Heelflip, Trick::Grab] },
    Style { skill: 0.62, bold: 0.5, vert: 0.8, edge: 1.0, manual: 1.5, flat: 1.5, best: [Trick::ShoveIt, Trick::Kickflip, Trick::Fingerflip, Trick::Indy] },
    Style { skill: 0.88, bold: 0.35, vert: 1.1, edge: 1.1, manual: 1.0, flat: 0.9, best: [Trick::Ollie, Trick::Indy, Trick::FiftyFifty, Trick::Boardslide] },
    Style { skill: 0.58, bold: 0.95, vert: 1.3, edge: 1.2, manual: 0.5, flat: 1.0, best: [Trick::TreFlip, Trick::Impossible, Trick::Melon, Trick::BodyVarial] },
    Style { skill: 0.84, bold: 0.6, vert: 0.7, edge: 1.6, manual: 1.3, flat: 0.7, best: [Trick::Heelflip, Trick::NoComply, Trick::Grab, Trick::ShoveIt] },
    Style { skill: 0.92, bold: 0.7, vert: 2.0, edge: 0.4, manual: 0.5, flat: 0.4, best: [Trick::Indy, Trick::Method, Trick::BodyVarial, Trick::Melon] },
    Style { skill: 0.72, bold: 0.45, vert: 0.4, edge: 0.9, manual: 1.4, flat: 1.8, best: [Trick::NoComply, Trick::ShoveIt, Trick::Heelflip, Trick::Fingerflip] },
    Style { skill: 0.8, bold: 0.75, vert: 0.5, edge: 2.0, manual: 0.6, flat: 0.7, best: [Trick::Boardslide, Trick::FiftyFifty, Trick::Kickflip, Trick::Grab] },
    Style { skill: 0.55, bold: 0.3, vert: 0.4, edge: 0.6, manual: 1.0, flat: 2.0, best: [Trick::Ollie, Trick::ShoveIt, Trick::Ollie, Trick::Kickflip] },
    Style { skill: 0.86, bold: 0.65, vert: 0.9, edge: 1.4, manual: 1.8, flat: 0.8, best: [Trick::TreFlip, Trick::Fingerflip, Trick::NoComply, Trick::Melon] },
    Style { skill: 0.68, bold: 0.85, vert: 1.5, edge: 1.0, manual: 0.8, flat: 1.1, best: [Trick::Impossible, Trick::Grab, Trick::Kickflip, Trick::HoldingIt] },
];
const ONE: Style = Style { skill: 0.94, bold: 0.75, vert: 1.25, edge: 1.0, manual: 1.15, flat: 0.8, best: [Trick::Kickflip, Trick::Method, Trick::TreFlip, Trick::HoldingIt] };
/// How many others there are, on foot: the one behind the cart first.
const FOLKS: u8 = 6;
/// What a combo of his has to come to for whoever sees it to cheer.
const CHEERED: i64 = 20_000;

/// Which of the clock's rounds moment `k` is in, and how far into it, in seconds.
fn round_at(k: i64) -> (i64, f32) {
    let long = ROUND as i64 * RATE;
    (k.div_euclid(long), k.rem_euclid(long) as f32 / RATE as f32)
}

impl World {
    /// Begun at moment `k`: everybody where they might well be.
    fn begin(l: &'static Level, g: &'static Ground, k: i64, ask: Ask) -> World {
        World::begin_with(l, g, k, ask, &CREW)
    }

    /// The same, with `crew` for the crew.
    fn begin_with(l: &'static Level, g: &'static Ground, k: i64, ask: Ask, crew: &[Style]) -> World {
        let mut luck = Luck::new(k as u64 ^ 0x15_5135);
        let (_, into) = round_at(k);
        let starts = &plan().starts;
        let first = (luck.draw() % starts.len() as u64) as usize;
        let riding = into < SKATING - 4.0 && ask.mood != Mood::Lost;
        let (at, h) = if riding { starts[first] } else { SPOT };
        let mut one = Person::new(0, true, ONE, g, at, h, luck.draw());
        if riding {
            one.step = Step::Skate(f64::from(SKATING - into));
            one.s.v = mul(way(h), 6.0);
        } else {
            one.step = made(moves::rest(2.0));
        }
        let mut people = vec![one];
        // Nobody where somebody else is: as many as there are places for.
        for (i, style) in crew.iter().take(starts.len() - usize::from(riding)).enumerate() {
            let (at, h) = starts[(first + i + 1) % starts.len()];
            let mut p = Person::new(i as u8 + 1, true, *style, g, at, h, luck.draw());
            p.step = Step::Skate(f64::from(p.luck.between(15.0, 90.0)));
            p.s.v = mul(way(h), 5.0);
            people.push(p);
        }
        for i in 0..FOLKS {
            let free: Vec<usize> = (0..PLACES.len()).filter(|n| people.iter().all(|p| p.place != Some(*n))).collect();
            let n = free[(luck.draw() % free.len() as u64) as usize];
            let spot = if i == 0 { &VENDOR } else { &PLACES[n] };
            let mut p = Person::new(crew.len() as u8 + 1 + i, false, ONE, g, spot.at, spot.h - FRAC_PI_2, luck.draw());
            let act = spot.acts[(p.luck.draw() % spot.acts.len() as u64) as usize];
            p.step = Step::Do(act, if i == 0 { f32::MAX } else { p.luck.between(6.0, 50.0) }, spot.seat);
            p.sitting = f32::from(spot.seat.is_some());
            p.place = (i > 0).then_some(n);
            people.push(p);
        }
        // What happened before he was here to see it, he's nothing to say about; but with the signal lost, he does something.
        let answered = Ask { mood: if ask.mood == Mood::Lost { Mood::Fine } else { ask.mood }, ..ask };
        World {
            l,
            g,
            k,
            steps: 0,
            ask,
            answered,
            chase: Chase::new(people[0].s.p, h),
            stroll: Stroll::new(people[0].s.p, h),
            people,
            shot: if riding { Shot::Chase } else { Shot::Home },
            from: HOME,
            homely: if riding { (0.0, 0.0) } else { (1.0, 1.0) },
            come: 1.0,
            over: 1.0,
            eye: HOME,
            last: HOME,
            cuts: 0,
            puffs: Vec::new(),
            said: Said::default(),
            calls: Vec::new(),
            did: [""; 4],
            fell: k,
            out: Vec::new(),
        }
    }

    /// How many seconds it's been since it began. Counted in steps, and in an f64 from them: added up in an f32, a step at a time,
    /// after a few hours it would keep time worse and worse, and after a couple of days stop, and a TV on the taskbar is watched for as
    /// long as the PC's on.
    fn now(&self) -> f64 {
        self.steps as f64 * f64::from(DT)
    }

    /// On to the next moment.
    fn tick(&mut self, ask: &Ask) {
        self.ask = *ask;
        self.answer();
        for i in 0..self.people.len() {
            self.plan(i);
        }
        for _ in 0..STEPS {
            self.steps += 1;
            for i in 0..self.people.len() {
                self.go(i);
            }
            self.meet();
        }
        self.k += 1;
        self.puffs.retain_mut(|p| {
            p.age += TICK;
            p.age < if p.way.is_some() { 0.3 } else { 2.5 }
        });
        for i in 0..self.people.len() {
            self.pose(i);
        }
        self.film();
        self.say();
    }

    /// What he's to answer: for some of it he's interrupted; for the rest, it's when he's done with what he's doing.
    fn answer(&mut self) {
        let (ask, was, now) = (self.ask, self.answered, self.now());
        let one = &mut self.people[0];
        let spot = matches!(one.step, Step::Move(_));
        // Done skating, as soon as what he's in the middle of is.
        let stop = |one: &mut Person| {
            one.next.clear();
            if let Step::Skate(until) = &mut one.step {
                *until = now.min(*until);
            }
        };
        if ask.went.is_some() && ask.went != was.went && ask.mood != Mood::Lost {
            // He has to go: off his board when he's near enough, over there in a hurry, and back easier.
            self.answered.went = ask.went;
            let holding = matches!(&one.step, Step::Move(c) if c.to == Stance::Holding) || one.on_foot();
            stop(one);
            if !holding {
                one.next.extend([Step::Over(BY_POD.0, BY_POD.1), kept("pick-up")]);
            }
            let wait = one.luck.between(9.0, 14.0);
            one.next.extend([Step::Walk(POD.0, POD.1, RUN), Step::Away(wait), Step::Walk([BY_POD.0[0] + 0.6, BY_POD.0[1]], BY_POD.1 + FRAC_PI_2, WALK), kept("put-down")]);
        }
        if ask.flush.is_some() && ask.flush != was.flush {
            self.answered.flush = ask.flush;
            self.said.total = 0;
            if spot && one.next.is_empty() {
                one.next.push_back(kept("flush"));
            }
        }
        if ask.bored.is_some() && ask.bored != was.bored {
            self.answered.bored = ask.bored;
            if spot && one.next.is_empty() {
                one.next.push_back(kept("impatient"));
            }
        }
        if ask.over.is_some() && ask.over != was.over {
            // It's going over the house of whoever's watching: whatever he's at, he stops, and waves at it, and again.
            self.answered.over = ask.over;
            if spot || matches!(one.step, Step::Skate(_)) {
                let holding = matches!(&one.step, Step::Move(c) if c.to == Stance::Holding);
                stop(one);
                // On his board to wave: with it under his arm, he puts it down first.
                if holding {
                    one.next.push_back(kept("put-down"));
                }
                one.next.extend([kept("flush"), kept("flush")]);
            }
        }
        if ask.skate != was.skate {
            self.answered.skate = ask.skate;
            if !one.rides() {
                one.next.push_back(Step::Skate(now + 45.0));
            }
        }
        if ask.trick != was.trick {
            self.answered.trick = ask.trick;
            if spot {
                let all = dealt(Kind::Trick, Stance::OnBoard, When::Any);
                one.next.push_back(Step::Move(Of::Kept(all[ask.trick as usize % all.len()])));
            }
        }
        if ask.mood != was.mood {
            self.answered.mood = ask.mood;
            if ask.mood == Mood::Lost {
                stop(one);
            }
        }
    }

    /// What's next for somebody who's nothing to do.
    fn plan(&mut self, i: usize) {
        // Rolled up to where he was going, he's still to hop the last of the way there: what's after that is thought of then.
        if !self.people[i].next.is_empty() || matches!(self.people[i].step, Step::Over(..)) || !self.done(i) {
            return;
        }
        if i == 0 {
            self.plan_one();
        } else if self.people[i].skates {
            let now = self.now();
            let taken: Vec<[f32; 2]> = self.people.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, p)| if let Step::Over(at, _) = p.step { at } else { p.flat_p() }).collect();
            let p = &mut self.people[i];
            let free: Vec<_> = BREATHERS.iter().filter(|(at, _)| taken.iter().all(|t| far(*t, *at) > 3.0)).collect();
            if matches!(p.step, Step::Skate(_)) && !free.is_empty() {
                let (at, h) = *free[(p.luck.draw() % free.len() as u64) as usize];
                let (rest, hold) = (p.luck.between(4.0, 12.0), p.luck.between(5.0, 12.0));
                p.next.extend([Step::Over(at, h), made(moves::rest(rest))]);
                if p.luck.one_in(2.0) {
                    p.next.extend([kept("pick-up"), made(moves::hold(hold)), kept("put-down")]);
                }
            } else {
                let until = now + f64::from(p.luck.between(50.0, 120.0));
                p.next.push_back(Step::Skate(until));
            }
        } else {
            // Somewhere else, and something to do there.
            let taken: Vec<usize> = self.people.iter().filter_map(|p| p.place).collect();
            let p = &mut self.people[i];
            let Some(n) = p.luck.pick(PLACES.len(), |n| if taken.contains(&n) { 0.0 } else { 1.0 }) else { return };
            let there = &PLACES[n];
            p.place = Some(n);
            let act = there.acts[(p.luck.draw() % there.acts.len() as u64) as usize];
            let (secs, pace) = (p.luck.between(18.0, 70.0), WALK * p.luck.between(0.85, 1.12));
            p.next.extend([Step::Walk(there.at, there.h, pace), Step::Do(act, secs, there.seat)]);
        }
    }

    /// What's next for him, by the clock and by how things are.
    fn plan_one(&mut self) {
        let (n, into) = round_at(self.k);
        let (mood, now, lit) = (self.ask.mood, self.now(), self.said.lit);
        // Where he'd go to see them, whichever of it nobody's in.
        self.people[0].place = None;
        let free: Vec<usize> = VISITS.into_iter().filter(|n| self.people.iter().all(|p| p.place != Some(*n))).collect();
        let p = &mut self.people[0];
        let holding = matches!(&p.step, Step::Move(c) if c.to == Stance::Holding) || p.on_foot();
        let home = far(p.flat_p(), SPOT.0) < 0.1;
        // One of them, not one of the last few he did.
        let did = &mut self.did;
        let special = dealt(Kind::Wacky, Stance::OnBoard, When::Special);
        let fresh = special.iter().any(|c| !did.contains(&c.name));
        let mut one_of = |p: &mut Person, all: &[&'static Clip]| {
            let new: Vec<_> = all.iter().filter(|c| !did.contains(&c.name)).copied().collect();
            let from = if new.is_empty() { all } else { &new };
            let c = from[(p.luck.draw() % from.len() as u64) as usize];
            did.rotate_right(1);
            did[0] = c.name;
            Step::Move(Of::Kept(c))
        };
        if mood == Mood::Lost {
            // Off the board at his spot, and whatever might bring it back, round and round.
            if p.rides() {
                p.next.extend([Step::Over(SPOT.0, SPOT.1), kept("pick-up")]);
            } else if !home {
                if !holding {
                    p.next.push_back(kept("pick-up"));
                }
                p.next.push_back(Step::Walk(SPOT.0, SPOT.1 + FRAC_PI_2, WALK));
            } else if !holding {
                p.next.push_back(kept("pick-up"));
            } else {
                let mut tries = dealt(Kind::Hold, Stance::Holding, When::Lost);
                tries.push(named("wrist"));
                let wait = p.luck.between(1.5, 4.0);
                let next = one_of(p, &tries);
                p.next.extend([made(moves::hold(wait)), next]);
            }
            return;
        }
        if into < SKATING - 12.0 {
            // His two minutes. Back on his board first, if he's off it.
            if holding {
                p.next.push_back(kept("put-down"));
            }
            p.next.push_back(Step::Skate(now + f64::from(SKATING - into)));
            return;
        }
        if p.rides() {
            if n.rem_euclid(OUT_IN) != OUT_IN - 1 || free.is_empty() {
                p.next.push_back(Step::Over(SPOT.0, SPOT.1));
                return;
            }
            // Over to where the people are, on foot, and back to his board.
            let at = free[(p.luck.draw() % free.len() as u64) as usize];
            let there = &PLACES[at];
            p.place = Some(at);
            let (wait, aside) = (p.luck.between(2.0, 4.0), p.luck.between(2.0, 5.0));
            let there_for = if mood == Mood::Distilling { kept("brew") } else { one_of(p, &dealt(Kind::Hold, Stance::Holding, When::Any)) };
            p.next.extend([Step::Over(KERB.0, KERB.1), kept("pick-up"), Step::Walk(there.at, there.h, WALK), made(moves::hold(wait)), there_for]);
            p.next.extend([Step::Walk([KERB.0[0] + aside, KERB.0[1]], KERB.1 + FRAC_PI_2, WALK), kept("put-down")]);
            return;
        }
        if !home && into < ROUND - 25.0 {
            // Somewhere else, with time left: home.
            if holding {
                p.next.push_back(kept("put-down"));
            }
            p.next.push_back(Step::Over(SPOT.0, SPOT.1));
            return;
        }
        if holding {
            if p.luck.one_in(2.0) && into < ROUND - 12.0 {
                let wait = p.luck.between(1.0, 3.0);
                let next = one_of(p, &dealt(Kind::Hold, Stance::Holding, When::Any));
                p.next.extend([made(moves::hold(wait)), next]);
            } else {
                p.next.push_back(kept("put-down"));
            }
            return;
        }
        // At his spot, on his board: a breath, and something.
        let wait = p.luck.between(0.8, 2.0);
        let squirms = mood == Mood::Bursting && p.luck.one_in(2.0);
        p.next.push_back(made(if squirms { moves::squirm(wait + 1.5) } else { moves::rest(wait) }));
        let left = ROUND - into - wait;
        if left < 3.0 {
            return;
        }
        let pick = p.luck.unit();
        let all = if lit && fresh && pick < 0.5 {
            special
        } else if pick < 0.2 {
            dealt(Kind::Rest, Stance::OnBoard, When::Any)
        } else if pick < if mood == Mood::Bursting { 0.6 } else { 0.45 } {
            dealt(Kind::Wacky, Stance::OnBoard, When::Any)
        } else if pick < 0.75 || left < 9.0 {
            dealt(Kind::Trick, Stance::OnBoard, When::Any)
        } else {
            // Off it, and something with it in his hand.
            let wait = p.luck.between(0.5, 1.6);
            let there_for = if mood == Mood::Distilling && p.luck.one_in(1.6) { kept("brew") } else { one_of(p, &dealt(Kind::Hold, Stance::Holding, When::Any)) };
            p.next.extend([kept("pick-up"), made(moves::hold(wait)), there_for]);
            return;
        };
        let all: Vec<_> = all.into_iter().filter(|c| c.len < left - 0.8).collect();
        if !all.is_empty() {
            let next = one_of(p, &all);
            p.next.push_back(next);
        }
    }

    /// Whether somebody's done with what they're doing.
    fn done(&self, i: usize) -> bool {
        let p = &self.people[i];
        match &p.step {
            // His time's up, and the combo he's in has come to something.
            Step::Skate(until) => self.now() > *until && matches!(p.s.state, State::Ground { since, manual: None, revert: None } if since > 0.3) && p.s.up[1] > 0.95 && p.score.combo.is_empty(),
            Step::Over(at, _) => p.s.speed() < 0.5 && p.s.rolling() && p.s.up[1] > 0.98 && (far(p.flat_p(), *at) < THERE || p.sent > 45.0),
            Step::Hop(..) => p.t >= HOP,
            Step::Move(c) => p.t >= c.len,
            Step::Walk(..) => p.walk.there() || p.t > 90.0,
            Step::Do(_, secs, _) | Step::Away(secs) => p.t >= *secs,
        }
    }

    /// Somebody, a step on.
    fn go(&mut self, i: usize) {
        if self.done(i) {
            // Stopped where he was going, up on two wheels maybe: what he was in the middle of is his.
            if matches!(self.people[i].step, Step::Over(..))
                && let Some(b) = self.people[i].score.bank().filter(|_| i == 0)
            {
                self.ended(b);
            }
            let p = &mut self.people[i];
            if let Step::Over(at, h) = p.step {
                // Stopped near enough: the rest of the way in a hop, round to face as he should.
                let (from, nose) = (p.s.p, p.nose());
                p.take_up(Step::Hop(sub(from, [at[0], from[1], at[1]]), near(nose - h)));
                p.walk = Walk::at(at, h + FRAC_PI_2);
            } else if let Some(next) = p.next.pop_front() {
                p.take_up(next);
                if let Step::Walk(to, face, pace) = p.step
                    && !p.walk.go(self.g, to, Some(face), pace)
                {
                    p.walk.go(self.g, p.walk.p, Some(face), pace);
                }
            } else if !matches!(p.step, Step::Skate(_)) {
                // Nothing yet: as he was.
                return;
            }
        }
        self.people[i].t += DT;
        match self.people[i].step {
            Step::Skate(_) | Step::Over(..) => {
                self.skate(i);
                self.astray(i);
            }
            Step::Walk(..) => {
                let others: Vec<([f32; 2], [f32; 2])> = self.people.iter().enumerate().filter(|(j, q)| *j != i && !matches!(q.step, Step::Away(_)) && q.p()[1] < 1.4).map(|(_, q)| (q.flat_p(), [q.v()[0], q.v()[2]])).collect();
                let p = &mut self.people[i];
                p.walk.step(DT, &others);
                p.high += (self.l.high_at(p.walk.p[0], p.walk.p[1]) - p.high) * ease(DT, 0.06);
            }
            Step::Move(_) if i == 0 => self.count(),
            _ => {}
        }
    }

    /// His own moves' tricks are called and counted as any are, and raise their dust.
    fn count(&mut self) {
        let now = self.now();
        let p = &mut self.people[0];
        let Step::Move(c) = &p.step else { return };
        let c = c.clone();
        let (was, t) = (p.t - DT, p.t);
        let on = |at: f32| was < at && at <= t;
        for call in c.calls.iter().filter(|c| on(c.t)) {
            p.score.add(call.trick);
            self.calls.push(now);
            self.said.ended = None;
        }
        if let Some(call) = c.calls.iter().rfind(|c| c.t < t && t < c.until) {
            p.score.hold(call.trick);
        }
        let at = facing([p.walk.p[0], p.high, p.walk.p[1]], p.walk.h);
        for puff in c.puffs.iter().filter(|q| on(q.t)) {
            let then = c.pose(puff.t);
            self.puffs.push(Puff { age: 0.0, at: at.pt([then.0[ROOT_X] + puff.x, then.0[ROOT_Y].max(0.0) + 0.03, then.0[ROOT_Z]]), much: puff.much, way: None });
        }
        let came = if c.bailed.is_some_and(on) {
            p.score.lose()
        } else if c.landed.is_some_and(on) {
            p.score.bank()
        } else {
            None
        };
        if let Some(b) = came {
            self.ended(b);
        }
    }

    /// What came of his combo.
    fn ended(&mut self, b: Banked) {
        self.said.ended = Some((b, 0.0));
        if !b.landed {
            return;
        }
        self.said.total += b.points;
        if b.points > CHEERED {
            // Whoever's near enough to have seen it says so.
            let at = self.people[0].p();
            for p in self.people.iter_mut().skip(1).filter(|p| !p.rides()) {
                if len(sub(p.p(), at)) < 32.0 {
                    p.cheer = CHEER;
                }
            }
        }
    }

    /// Somebody on their board, a step on.
    fn skate(&mut self, i: usize) {
        let (l, g, now) = (self.l, self.g, self.now());
        let others: Vec<(usize, V3, V3)> = self.people.iter().enumerate().filter(|(j, q)| *j != i && !matches!(q.step, Step::Away(_))).map(|(j, q)| (j, q.p(), q.v())).collect();
        let theirs = self.people.iter().enumerate().filter(|(j, q)| *j != i && q.rides()).filter_map(|(j, q)| q.player.making_for(&q.s).map(|(aim, t)| (aim, if j == 0 { t - 1.0 } else { t }))).collect();
        let skating: Vec<bool> = self.people.iter().map(|q| q.rides() && matches!(q.s.state, State::Ground { .. }) && q.s.speed() > 0.6).collect();
        let p = &mut self.people[i];
        if let Step::Over(at, _) = p.step {
            p.sent += DT;
            if p.player.sent.as_ref().is_none_or(|lie| lie.to != at) {
                p.player.sent = Some(Arc::new(g.lie(at)));
                if p.s.rolling() {
                    p.player.hands = None;
                }
            }
        }
        // (He who's followed goes first: they let him have it, near enough.)
        p.player.theirs = theirs;
        let mut pad = p.player.pad(l, &p.s, &p.score, now);
        // Side by side with somebody, and hardly faster or slower: one of the two lets the other go, whoever's behind (or comes after
        // him, if neither is). Else they'd both steer off, and both come back for what they were both going to.
        let mut waits = false;
        if p.s.rolling() && p.s.up[1] > 0.9 && p.s.speed() < 4.0 {
            waits = others.iter().filter(|(j, ..)| skating[*j]).any(|(j, q, w)| {
                let (d, ahead) = (sub(*q, p.s.p), dot(sub(*q, p.s.p), p.s.going()));
                let first = if ahead.abs() > 0.4 && dot(p.s.v, *w) > 0.0 { ahead > 0.0 } else { *j < i };
                len(d) < 1.8 && len(sub(p.s.v, *w)) < 2.5 && first
            });
            if waits {
                (pad.coast, pad.brake, pad.jump, pad.trick) = (true, p.s.speed() > 0.3, false, None);
            }
        }
        // Somebody in the way: round them, to the side there's more room.
        if !waits
            && matches!(p.s.state, State::Ground { .. })
            && p.s.speed() > 1.0
        {
            for (_, q, w) in &others {
                let (d, rel) = (sub(*q, p.s.p), sub(p.s.v, *w));
                if d[1].abs() > 1.5 || len(d) > 9.0 {
                    continue;
                }
                let when = (d[0] * rel[0] + d[2] * rel[2]) / (rel[0] * rel[0] + rel[2] * rel[2]).max(0.01);
                let miss = [d[0] - rel[0] * when, 0.0, d[2] - rel[2] * when];
                if (0.0..0.95).contains(&when) && len(miss) < 0.95 {
                    let side = dot(if len(miss) > 0.15 { miss } else { d }, cross(UP, p.s.going()));
                    pad.turn = if side > 0.0 { -1.0 } else { 1.0 };
                    pad.brake |= when < 0.22 && len(miss) < 0.6;
                }
            }
        }
        self.out.clear();
        p.s.step(l, &pad, &mut self.out);
        let was = p.score.combo.len();
        let came = p.score.tick(&p.s, &self.out);
        p.s.lit = p.score.lit;
        for e in &self.out {
            let much = match e.what {
                What::Landed { hard, .. } => {
                    p.actor.landed(hard);
                    if hard > 3.0 { (hard / 12.0).min(1.0) } else { 0.0 }
                }
                What::Pop { how } if how > 0.5 => 0.25,
                What::Fell(_) => {
                    self.fell = self.k;
                    0.3
                }
                _ => 0.0,
            };
            if much > 0.0 {
                self.puffs.push(Puff { age: 0.0, at: e.at, much, way: None });
            }
        }
        // A fall's dust, as it comes down on each part of him.
        if let State::Down { since, why } = p.s.state {
            for q in fall_dust(why, p.actor.seed()).iter().filter(|q| since - DT < q.t && q.t <= since) {
                self.puffs.push(Puff { age: 0.0, at: on(p.s.p, p.s.nose, q.x), much: q.much, way: None });
            }
        }
        p.actor.step(l, &p.s, &pad, DT);
        if let State::Grind { v, trick, .. } = p.s.state
            && p.luck.one_in(3.0)
        {
            // Sparks, off the trucks.
            let back = if trick.sort() == Sort::Slide { 0.0 } else { -0.2 };
            let go = add(mul(p.s.going(), -0.25 * v.abs().min(8.0)), [p.luck.between(-0.8, 0.8), p.luck.between(0.6, 2.2), p.luck.between(-0.8, 0.8)]);
            self.puffs.push(Puff { age: 0.0, at: on(p.s.p, p.s.nose, back), much: 0.3, way: Some(go) });
        }
        if i == 0 {
            let grew = p.score.combo.len().saturating_sub(was);
            if grew > 0 {
                if was == 0 {
                    self.calls.clear();
                    self.said.ended = None;
                }
                self.calls.resize(self.calls.len() + grew, now);
            }
            if let Some(b) = came {
                self.ended(b);
            }
        }
    }

    /// Over a fence and out of the park: a moment later he's back on, at one of the starts with nobody by it, as a skate game has it,
    /// and what he was in the middle of is lost.
    fn astray(&mut self, i: usize) {
        let p = &mut self.people[i];
        p.astray = if crate::park::inside(p.s.p) { 0.0 } else { p.astray + DT };
        if p.astray < 1.0 {
            return;
        }
        let here = p.flat_p();
        let clear = |at: [f32; 2]| self.people.iter().enumerate().all(|(j, q)| j == i || far(q.flat_p(), at) > 5.0);
        let Some((at, h)) = plan().starts.iter().copied().filter(|(at, _)| clear(*at)).min_by(|a, b| far(a.0, here).total_cmp(&far(b.0, here))) else { return };
        let p = &mut self.people[i];
        p.astray = 0.0;
        p.s = Skater::new([at[0], 0.0, at[1]], h);
        p.s.v = mul(way(h), 5.0);
        p.actor = Actor::new(&p.s, p.luck.draw() as u32);
        p.player.begin_again();
        let lost = p.score.lose();
        if i == 0 {
            if let Some(b) = lost {
                self.ended(b);
            }
            self.chase = Chase::new([at[0], 0.0, at[1]], h);
            self.cuts += 1;
        }
    }

    /// Two who've met: down, if they met hard; else apart.
    fn meet(&mut self) {
        for i in 0..self.people.len() {
            for j in i + 1..self.people.len() {
                let (a, b) = (&self.people[i], &self.people[j]);
                let out_of_it = |p: &Person| matches!(p.step, Step::Away(_)) || p.rides() && matches!(p.s.state, State::Down { .. });
                if !(a.rides() || b.rides()) || out_of_it(a) || out_of_it(b) {
                    continue;
                }
                let d = sub(b.p(), a.p());
                let apart = d[0].hypot(d[2]);
                if apart > APART || d[1].abs() > 1.2 {
                    continue;
                }
                let way = if apart > 0.01 { [d[0] / apart, 0.0, d[2] / apart] } else { [1.0, 0.0, 0.0] };
                let into = dot(sub(a.v(), b.v()), way);
                for (n, away) in [(i, -1.0f32), (j, 1.0f32)] {
                    let p = &mut self.people[n];
                    if !p.rides() {
                        continue;
                    }
                    if into > 5.0 {
                        p.s.v = add(mul(p.s.v, 0.5), mul(way, away * into * 0.3));
                        self.out.clear();
                        p.s.fall(Fell::Somebody, &mut self.out);
                        if n == 0 {
                            self.said.bumped = Some(0.0);
                        }
                        if let Some(b) = p.score.lose().filter(|_| n == 0) {
                            self.said.ended = Some((b, 0.0));
                        }
                    } else if matches!(p.s.state, State::Ground { .. }) {
                        p.s.p = on(p.s.p, way, away * (APART - apart) * 0.5);
                        let toward = -dot(p.s.v, way) * away;
                        if toward > 0.0 {
                            p.s.v = on(p.s.v, way, toward * away);
                        }
                    }
                }
            }
        }
    }

    /// How somebody's stood at this moment.
    fn pose(&mut self, i: usize) {
        let (now, him) = (self.now(), self.people[0].p());
        let p = &mut self.people[i];
        p.cheer = (p.cheer - TICK).max(0.0);
        if p.rides() {
            p.pose = p.actor.pose;
            return;
        }
        let sits = matches!(p.step, Step::Do(_, secs, Some(_)) if p.t < secs - 0.8);
        p.sitting = (p.sitting + if sits { TICK / 0.8 } else { -TICK / 0.7 }).clamp(0.0, 1.0);
        let (target, quick) = match &p.step {
            Step::Hop(from, _) => (hopping(p.t, from[0].hypot(from[2])), 3.0),
            // Into a move's own keys, and then just as they are.
            Step::Move(c) => (c.pose(p.t), 1.0 + 40.0 * p.t),
            Step::Walk(..) | Step::Away(_) => (if p.skates { carrying(walking(&p.walk)) } else { walking(&p.walk) }, 2.0),
            Step::Do(act, _, seat) => {
                let d = sub(him, [p.walk.p[0], 0.0, p.walk.p[1]]);
                let look = near(heading(d) - p.walk.h);
                let sees = (len(d) < 40.0 && look.abs() < 1.5).then_some(look);
                (about_it(*act, seat.map(|s| s.1), p.sitting, (now % FIDGET) as f32, p.who, within(CHEER - p.cheer, 0.0, CHEER, 0.3), sees), 1.0)
            }
            Step::Skate(_) | Step::Over(..) => (p.pose, 1.0),
        };
        p.pose = after(&p.pose, &target, quick, TICK);
    }

    /// Where somebody's pose is, in the park.
    fn stands(p: &Person) -> Xf {
        if p.rides() {
            return p.actor.seen(&p.s).1;
        }
        let (mut at, mut h) = ([p.walk.p[0], p.high, p.walk.p[1]], p.walk.h);
        if let Step::Do(_, _, Some((seat, _))) = p.step {
            at = lerp(at, [seat[0], at[1], seat[1]], p.sitting * p.sitting * (3.0 - 2.0 * p.sitting));
        }
        if let Step::Hop(from, round) = p.step {
            let u = 1.0 - ((p.t - HOP_UP) / HOP_AIR).clamp(0.0, 1.0);
            at = on(at, from, u);
            h += round * u * u * (3.0 - 2.0 * u);
        }
        facing(at, h)
    }

    /// Where the camera is.
    fn film(&mut self) {
        let one = &self.people[0];
        let s = if one.rides() {
            one.s
        } else {
            // Off it, as if he were rolling on it: what follows him follows him still.
            let mut s = Skater::new(one.p(), one.nose());
            s.v = one.v();
            s
        };
        let chase = self.chase.step(self.l, &s, TICK);
        let off = far(one.flat_p(), SPOT.0);
        let want = match one.step {
            Step::Over(at, _) if at == SPOT.0 && off < 3.2 && one.s.speed() < 4.5 => Shot::Home,
            Step::Skate(_) if self.shot == Shot::Home && off < 1.0 => Shot::Home,
            Step::Skate(_) | Step::Over(..) => Shot::Chase,
            Step::Walk(..) | Step::Do(..) | Step::Away(_) => Shot::Stroll,
            Step::Hop(..) | Step::Move(_) => if off < 0.3 { Shot::Home } else { Shot::Stroll },
        };
        if want != self.shot {
            if want == Shot::Stroll {
                self.stroll = Stroll::new(one.p(), one.walk.h);
            }
            (self.from, self.come, self.shot) = (self.eye, 0.0, want);
            self.homely.0 = self.homely.1;
            self.over = if want == Shot::Chase { 1.3 } else { 1.9 };
        }
        let to = match self.shot {
            Shot::Home => HOME,
            Shot::Chase => chase,
            Shot::Stroll => self.stroll.step(self.l, &self.people[1..].iter().filter(|p| !p.rides()).map(Person::p).collect::<Vec<_>>(), one.p(), (one.walk.h, one.walk.v), if matches!(one.step, Step::Away(_)) { 4.8 } else { 4.3 }, TICK),
        };
        // Too far to go: cut.
        if self.come == 0.0 && len(sub(self.from.eye, to.eye)) > 16.0 {
            self.come = 1.0;
            self.cuts += 1;
        }
        self.come = (self.come + TICK / self.over).min(1.0);
        let u = self.come;
        let smooth = |u: f32| u * u * u * (u * (u * 6.0 - 15.0) + 10.0);
        // It turns to him first, if he's off somewhere, and goes after him then.
        let look = match self.shot {
            Shot::Chase => (u * self.over / 0.4).min(1.0),
            Shot::Stroll => (u * self.over / 0.7).min(1.0),
            Shot::Home => u,
        };
        self.eye = if u >= 1.0 { to } else { self.from.mix(&to, smooth(u), smooth(look)) };
        self.homely.1 = self.homely.0 + (f32::from(self.shot == Shot::Home) - self.homely.0) * smooth(u);
        self.last = chase;
    }

    /// What's said of him.
    fn say(&mut self) {
        let now = self.now();
        let (one, said) = (&self.people[0], &mut self.said);
        let combo = &one.score.combo;
        if let Some((_, age)) = &mut said.ended {
            *age += TICK;
        }
        said.bumped = said.bumped.map(|age| age + TICK).filter(|age| *age < STAYS);
        if !combo.is_empty() {
            let from = self.calls.len().saturating_sub(combo.len());
            said.combo = combo.iter().enumerate().map(|(n, i)| (*i, (now - self.calls.get(from + n).copied().unwrap_or(now)) as f32)).collect();
        } else {
            self.calls.clear();
            for (_, age) in &mut said.combo {
                *age += TICK;
            }
            if said.ended.is_none_or(|(_, age)| age > STAYS) {
                (said.ended, said.combo) = (None, Vec::new());
            }
        }
        (said.gauge, said.lit) = (one.score.gauge, one.score.lit);
        said.balance = match &one.step {
            Step::Move(c) => c.balance(one.t).filter(|b| b.1 > 0.5).map(|b| ((b.0 / moves::WOBBLE_MOST).clamp(-1.0, 1.0), b.2 != moves::Tips::Sideways)),
            _ if one.rides() => one.s.balance().map(|(_, b)| (b.x, matches!(one.s.state, State::Ground { .. }))),
            _ => None,
        };
        said.ridden = (one.rides() && one.s.rolling() && one.s.speed() > 2.0 && !one.s.nose_first()).then_some(Ridden::Fakie);
        said.left = if let Step::Skate(until) = one.step { Some((until - now).max(0.0) as f32) } else { None };
        said.away = if let Step::Away(secs) = one.step { Some((one.t / secs).min(1.0)) } else { None };
    }

    fn frame(&self) -> Frame {
        let one = &self.people[0];
        Frame {
            people: self
                .people
                .iter()
                .map(|p| {
                    let pose = if p.rides() { p.actor.seen(&p.s).0 } else { p.pose };
                    Figure { who: p.who, pose, at: World::stands(p), board: p.skates, riding: !p.on_foot(), grounded: !p.rides() || p.s.rolling() && p.s.up[1] > 0.97, hidden: matches!(p.step, Step::Away(_)) }
                })
                .collect(),
            eye: self.eye,
            chase: self.last,
            shot: self.shot,
            cuts: self.cuts,
            puffs: self.puffs.clone(),
            said: self.said.clone(),
            doing: if let Step::Move(c) = &one.step { Some((c.name, one.t)) } else { None },
            going: one.v(),
            home: self.shot == Shot::Home && self.come >= 1.0,
            homely: self.homely.1,
            clean: (self.k - self.fell) as f32 / RATE as f32,
        }
    }
}

/// How near two can be; how long a cheer goes on; and how long what a combo came to stays up.
const APART: f32 = 0.55;
const CHEER: f32 = 2.4;
const STAYS: f32 = 1.6;

/// The move called `name`: one of those that are always there.
fn named(name: &str) -> &'static Clip {
    moves::named(name).unwrap_or(&moves::MOVES[0])
}

/// The moves of a kind that begin so, for when.
fn dealt(kind: Kind, from: Stance, when: When) -> Vec<&'static Clip> {
    moves::MOVES.iter().filter(|c| c.kind == kind && c.from == from && c.when == when).collect()
}

/// The last little way, in a hop: down, up, and down into it. A smaller one, the less of a way there is to go.
fn hopping(t: f32, off: f32) -> Pose {
    let flat = |p: Pose| p.with(&[(ROOT_PIVOT, 0.0)]);
    let high = 0.12 + 0.1 * off.min(1.2);
    if t < HOP_UP - 0.06 {
        flat(ride()).mix(&flat(crouch()), (t / 0.16).min(1.0))
    } else if t < HOP_UP + 0.03 {
        flat(pop())
    } else if t < HOP_UP + HOP_AIR {
        let u = (t - HOP_UP) / HOP_AIR;
        flat(hover(tuck(high), high * 0.5)).mix(&flat(touch()), (u * 2.0 - 1.0).max(0.0)).plus(&[(ROOT_Y, high * 4.0 * u * (1.0 - u))])
    } else {
        flat(squat()).mix(&flat(ride()), ((t - HOP_UP - HOP_AIR - 0.06) / 0.28).clamp(0.0, 1.0))
    }
}

/// The people on foot fidget by a clock of their own, which starts again every hour (what that changes at once of how they stand is
/// eased away): an f32 of the world's clock would keep time no better than a frame's once the world's been watched for days.
const FIDGET: f64 = 3600.0;

/// Somebody on foot, at what they're at: stood, or sat `down` of the way on a seat so high; cheering `k` of the way; looking toward
/// `him`, if he's to be seen from there.
fn about_it(act: Act, seat: Option<f32>, down: f32, t: f32, who: u8, k: f32, him: Option<f32>) -> Pose {
    let s = f32::from(who) * 1.3;
    let free = afoot();
    let look = match him {
        Some(h) if act == Act::Look => (h * 0.8).clamp(-1.1, 1.1) + 0.06 * (t * 0.45 + s * 1.7).sin(),
        _ => 0.35 * (t * 0.45 + s * 1.7).sin(),
    };
    let side = (t * 0.9 + s).sin();
    let mut p = free.with(&[(HIP_X, 0.03 * side), (HIP_ROLL, 0.05 * side), (HEAD_LOOK, look)]).arms(0.05, 0.14, 0.3);
    if let Some(high) = seat {
        let on_it = free.with(&[(HIP_Y, high + 0.14), (HIP_Z, 0.12), (HIP_PITCH, -0.1), (CHEST_PITCH, 0.25), (KNEES, 0.5), (HEAD_LOOK, look)]).foot(0, [-0.18, 0.0, -0.42]).foot(1, [0.18, 0.0, -0.38]).arms(0.6, 0.3, 0.9);
        // Bent forward on the way down, and up.
        p = p.mix(&on_it, down * down * (3.0 - 2.0 * down)).plus(&[(CHEST_PITCH, 0.5 * (down * PI).sin())]);
    }
    // Now and then, for a moment.
    let now_and_then = |every: f32, long: f32| within((t + s * 2.9).rem_euclid(every), 0.0, long, 0.3);
    if seat.is_none() || down > 0.9 {
        p = match act {
            Act::Look => p,
            Act::Eat => {
                let bite = now_and_then(5.0, 1.4);
                p.arm(1, 0.7 + 0.45 * bite, 0.25, 1.0 + 1.3 * bite).arm(0, 0.6, 0.3, 1.2).with(&[(HEAD_NOD, 0.12 - 0.1 * bite), (HEAD_LOOK, look * (1.0 - bite))])
            }
            Act::Talk => p.arm(0, 0.6 + 0.25 * (t * 2.1 + s).sin(), 0.35, 1.3 + 0.35 * (t * 3.3 + s).sin()).with(&[(HEAD_NOD, 0.08 * (t * 2.7 + s).sin()), (HEAD_LOOK, 0.1 * (t * 0.6).sin())]),
            Act::Phone => {
                let up = now_and_then(9.0, 1.6);
                p.arms(0.85, 0.12, 2.0).with(&[(HEAD_NOD, 0.5 * (1.0 - up)), (HEAD_LOOK, 0.5 * up * (t * 0.3 + s).sin())])
            }
            Act::Wait => p.arms(0.45, 0.18, 1.7).with(&[(HIP_X, 0.06 * (t * 3.1 + s).sin()), (HIP_ROLL, 0.08 * (t * 3.1 + s).sin()), (HEAD_LOOK, 0.25 * (t * 0.8).sin()), (HEAD_NOD, 0.1)]),
            Act::Vend => p.arms(0.75, 0.15, 0.85).with(&[(HEAD_LOOK, 0.45 * (t * 0.35 + s).sin()), (HEAD_NOD, 0.15)]),
        };
    }
    if k > 0.0 {
        let pump = (t * 9.0 + s).sin() * 0.15;
        let hop = if seat.is_none() { 0.06 * (t * 9.0 + s).sin().abs() } else { 0.0 };
        let cheering = if who.is_multiple_of(2) { p.arm(1, 0.3, 2.5 + pump, 0.6).with(&[(HEAD_NOD, -0.15)]) } else { p.arm(0, 0.2, 2.7 + pump, 0.3).arm(1, 0.2, 2.7 - pump, 0.3).with(&[(HEAD_NOD, -0.25)]) };
        p = p.mix(&cheering.plus(&[(ROOT_Y, hop)]), k);
    }
    p
}

// --- For whoever's looking ------------------------------------------------------------------------------------------------------------

/// How much is kept, for whoever's behind; how far on from where it is it's caught up with, rather than begun again; and how long
/// before it's looked at it begins.
const KEPT: usize = 4 * RATE as usize;
const CATCH_UP: i64 = 3 * RATE;
const BEFORE: i64 = 7 * RATE;

/// The park, for whoever's looking, at whatever moment.
#[derive(Default)]
pub struct Show {
    world: Option<World>,
    kept: VecDeque<(i64, Arc<Frame>)>,
}

/// Which moment `ms` (since 1970) is in: a sixtieth's own ms, rounded down, is in that one.
pub fn moment(ms: i64) -> i64 {
    (ms * RATE + RATE - 1).div_euclid(1000)
}

impl Show {
    /// How it is at `ms`, with what there is to answer then.
    pub fn at(&mut self, ms: i64, ask: &Ask) -> Arc<Frame> {
        let k = moment(ms);
        if let Some((_, f)) = self.kept.iter().rev().find(|(j, _)| *j == k) {
            return f.clone();
        }
        let now = self.world.as_ref().map(|w| w.k);
        // A little before what's kept: the first that is.
        if let Some((first, f)) = self.kept.front()
            && k < *first
            && k > first - RATE
        {
            return f.clone();
        }
        let mut w = match self.world.take() {
            Some(w) if now.is_some_and(|now| k > now && k <= now + CATCH_UP) => w,
            was => {
                // Begun again, from a moment that's the same for whoever begins near it; what he's made since the flush is still his.
                let from = (k - BEFORE).div_euclid(2 * RATE) * 2 * RATE;
                let mut w = World::begin(&crate::park::PARK, &crate::park::GROUND, from, *ask);
                w.said.total = was.map_or(0, |w| w.said.total);
                self.kept.clear();
                w
            }
        };
        while w.k < k {
            w.tick(ask);
            if self.kept.len() >= KEPT {
                self.kept.pop_front();
            }
            self.kept.push_back((w.k, Arc::new(w.frame())));
        }
        let f = self.kept.back().map_or_else(|| Arc::new(w.frame()), |(_, f)| f.clone());
        self.world = Some(w);
        f
    }
}

/// Where to look at somebody: the middle of them.
pub fn mid(f: &Figure) -> V3 {
    middle(&f.pose, &f.at)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::norm_or;

    /// Two rounds and more of it, from any start: he skates his two minutes, is home at his spot between them, and goes off on foot;
    /// nobody's ever in a wall, nor jumps from one place to another; and whoever looks a little behind sees what was seen.
    #[test]
    fn it_goes_on_by_itself() {
        let mut show = Show::default();
        let began = 1_797_000_000_000i64.div_euclid(495_000) * 495_000;
        let ask = Ask::default();
        let (mut home, mut rode, mut walked) = (0, 0, 0);
        let mut was: Option<Arc<Frame>> = None;
        for k in 0..540 * RATE {
            let ms = began + k * 1000 / RATE;
            let f = show.at(ms, &ask);
            match f.shot {
                Shot::Home => home += 1,
                Shot::Chase => rode += 1,
                Shot::Stroll => walked += 1,
            }
            if let Some(was) = &was {
                for (a, b) in was.people.iter().zip(&f.people) {
                    let d = len(sub(mid(a), mid(b)));
                    assert!(d < 0.75, "{} jumped {d} at {:.2} s, {:?} to {:?}", a.who, k as f32 / 60.0, mid(a), mid(b));
                }
            }
            was = Some(f);
        }
        println!("home {home} rode {rode} walked {walked}");
        assert!(home > 45 * RATE && rode > 300 * RATE && walked > 15 * RATE, "home {home} rode {rode} walked {walked}");
        let behind = began + 539_000;
        let (a, b) = (show.at(behind, &ask), show.at(behind, &ask));
        assert!(Arc::ptr_eq(&a, &b));
    }

    /// What he's in the middle of as he stops rolling has come to something by the time he's stopped: it isn't left up, unfinished, for as
    /// long as he's stood there.
    #[test]
    fn a_combos_over_once_hes_stopped() {
        let (ask, mut stops) = (Ask::default(), 0);
        for n in 0..12i64 {
            let mut w = World::begin(&crate::park::PARK, &crate::park::GROUND, (3_600_000 + n * 7) * ROUND as i64 * RATE, ask);
            for k in 0..ROUND as i64 * RATE {
                w.tick(&ask);
                if matches!(w.people[0].step, Step::Hop(..)) {
                    stops += 1;
                    assert!(w.people[0].score.combo.is_empty(), "round {n}, {:.1} s in: {:?}", k as f32 / RATE as f32, w.said.combo);
                }
            }
        }
        assert!(stops > 0);
    }

    /// The station comes up over your house: wherever he is in his round, skating or stood there, he stops and waves at it, soon enough to
    /// be seen to while it's up, and then he's back to what he does.
    #[test]
    fn he_stops_and_waves_when_its_going_over() {
        let round = |n: i64| {
            let mut w = World::begin(&crate::park::PARK, &crate::park::GROUND, (3_600_000 + n * 7) * ROUND as i64 * RATE, Ask::default());
            // Before his two minutes have begun, and here and there among them.
            for _ in 0..(2 + n * 14) * RATE {
                w.tick(&Ask::default());
            }
            let ask = Ask { over: Some(1), ..Ask::default() };
            let waves = |w: &World| matches!(&w.people[0].step, Step::Move(c) if c.name == "flush");
            let riding = matches!(w.people[0].step, Step::Skate(_));
            let took = (0..15 * RATE).find(|_| {
                w.tick(&ask);
                waves(&w)
            });
            assert!(took.is_some() || !riding, "round {n}: he never waved");
            // Asked the same again, he doesn't: it's one pass.
            let (mut waved, mut was) = (i32::from(took.is_some()), waves(&w));
            for _ in 0..8 * RATE {
                w.tick(&ask);
                let now = waves(&w);
                waved += i32::from(now && !was);
                was = now;
            }
            assert!(waved <= 2, "round {n}: {waved} times");
            took.filter(|_| riding)
        };
        let took: Vec<Option<i64>> = std::thread::scope(|s| (0..6).map(|n| s.spawn(move || round(n))).collect::<Vec<_>>().into_iter().map(|t| t.join().unwrap()).collect());
        println!("how long it took him, in 60ths: {took:?}");
        assert!(took.iter().flatten().count() >= 3, "he was hardly skating: {took:?}");
    }

    /// With his board under his arm, he puts it down before he waves: the wave's on it.
    #[test]
    fn he_puts_his_board_down_to_wave() {
        let mut found = 0;
        for n in 0..12 {
            let mut w = World::begin(&crate::park::PARK, &crate::park::GROUND, (3_600_000 + n * 7) * ROUND as i64 * RATE, Ask::default());
            let holding = |w: &World| matches!(&w.people[0].step, Step::Move(c) if c.to == Stance::Holding);
            if !(0..150 * RATE).any(|_| { w.tick(&Ask::default()); holding(&w) }) {
                continue;
            }
            let ask = Ask { over: Some(1), ..Ask::default() };
            let mut down = false;
            for _ in 0..12 * RATE {
                w.tick(&ask);
                match &w.people[0].step {
                    Step::Move(c) if c.name == "put-down" => down = true,
                    Step::Move(c) if c.name == "flush" => {
                        assert!(down, "round {n}: he waved with it under his arm");
                        found += 1;
                        break;
                    }
                    _ => {}
                }
            }
        }
        assert!(found > 0, "he never held it");
    }

    /// He's well in the picture, whichever the shot and between them, not at its edge, and nothing of the park's in front of him, but for a
    /// moment now and then.
    #[test]
    fn hes_in_the_picture() {
        let ask = Ask::default();
        let (mut out, mut all, mut spell, mut worst) = (0, 0, 0, (0, 0.0f32, Shot::Home));
        let (mut hidden, mut behind, mut longest) = (0, 0, (0, 0.0f32, Shot::Home));
        for n in 0..5i64 {
            let mut w = World::begin(&crate::park::PARK, &crate::park::GROUND, (3_500_000 + n * 7) * ROUND as i64 * RATE, ask);
            // Into the next round: from his spot, and off again.
            for k in 0..(ROUND as i64 + 20) * RATE {
                w.tick(&ask);
                let f = w.frame();
                if f.people[0].hidden {
                    continue;
                }
                // How far from the picture's middle the middle of him is, for a picture four by three and `fov` degrees high.
                let (look, him) = (norm_or(sub(f.eye.at, f.eye.eye), UP), sub(mid(&f.people[0]), f.eye.eye));
                let right = norm_or(cross(look, UP), [1.0, 0.0, 0.0]);
                let (d, half) = (dot(him, look), (f.eye.fov.to_radians() * 0.5).tan());
                let (x, y) = (dot(him, right) / d.max(0.01) / half / (4.0 / 3.0), dot(him, cross(right, look)) / d.max(0.01) / half);
                all += 1;
                // What's between it and the middle of him, and his head: hidden, if something's in front of both.
                let seen = |up: f32| crate::park::PARK.look(f.eye.eye, on(mid(&f.people[0]), f.people[0].at.y, up)).is_none();
                behind = if seen(0.0) || seen(0.45) { 0 } else { behind + 1 };
                hidden += i32::from(behind > 0);
                if behind > longest.0 {
                    longest = (behind, k as f32 / RATE as f32, f.shot);
                }
                if d < 0.3 || x.abs() > 0.7 || y.abs() > 0.8 {
                    (out, spell) = (out + 1, spell + 1);
                    if spell > worst.0 {
                        worst = (spell, k as f32 / RATE as f32, f.shot);
                    }
                } else {
                    spell = 0;
                }
            }
        }
        println!("at its edge {:.2}% of the time, the longest {:.2} s, till {:.1} s into a round ({:?})", out as f32 * 100.0 / all as f32, worst.0 as f32 / RATE as f32, worst.1, worst.2);
        println!("behind something {:.2}% of the time, the longest {:.2} s, till {:.1} s ({:?})", hidden as f32 * 100.0 / all as f32, longest.0 as f32 / RATE as f32, longest.1, longest.2);
        // (Over 60 rounds he's behind something 0.08% of the time, and 0.43 s at the longest: along the side of a kiosk, say.)
        assert!(worst.0 < RATE / 5 && out * 500 < all && longest.0 < RATE / 2 && hidden * 500 < all);
    }

    /// How long the park ever goes with nobody falling, over `PMS_ROUNDS` rounds (6): for the sign that says how long it has.
    #[test]
    #[ignore = "measures"]
    fn how_long_nobody_falls() {
        let rounds: i64 = std::env::var("PMS_ROUNDS").ok().and_then(|r| r.parse().ok()).unwrap_or(6);
        let began = (1_797_000_000_000i64 / 1000 * RATE).div_euclid(ROUND as i64 * RATE) * ROUND as i64 * RATE;
        let mut w = World::begin(&crate::park::PARK, &crate::park::GROUND, began, Ask::default());
        let (mut gaps, mut was) = (Vec::new(), 0.0f32);
        for _ in 0..rounds * ROUND as i64 * RATE {
            w.tick(&Ask::default());
            let clean = (w.k - w.fell) as f32 / RATE as f32;
            if clean < was {
                gaps.push(was);
            }
            was = clean;
        }
        gaps.sort_by(f32::total_cmp);
        let of = |k: f32| gaps[((gaps.len() - 1) as f32 * k) as usize];
        println!("{} on boards; {} falls in {rounds} rounds of {ROUND} s; between two, half are under {:.1} s, nine in ten under {:.1}, and the longest {:.1}; {} of a minute or more", w.people.iter().filter(|p| p.skates).count(), gaps.len(), of(0.5), of(0.9), of(1.0), gaps.iter().filter(|g| **g >= 60.0).count());
    }

    /// What he does, a thing after another, over a few of the clock's rounds.
    #[test]
    #[ignore = "prints what he does"]
    fn what_he_does() {
        let ask = Ask { mood: if std::env::var_os("PMS_SKATE_MUG").is_some() { Mood::Distilling } else { Mood::Fine }, ..Ask::default() };
        let began = (1_797_000_000_000i64 / 1000 * RATE).div_euclid(ROUND as i64 * RATE) * ROUND as i64 * RATE;
        let mut w = World::begin(&crate::park::PARK, &crate::park::GROUND, began, ask);
        let (mut was, mut fell, mut down) = (String::new(), 0, false);
        for _ in 0..6 * ROUND as i64 * RATE {
            w.tick(&ask);
            let (round, into) = round_at(w.k);
            let is = matches!(w.people[0].s.state, State::Down { .. });
            let why = w.people[0].s.state;
            if is && !down {
                fell += 1;
                println!("{:2} {into:6.1}    falls, {why:?} {:?}", round.rem_euclid(100), w.people[0].s.p);
            }
            down = is;
            let now = match &w.people[0].step {
                Step::Move(c) => format!("{} {:.1}", c.name, c.len),
                Step::Skate(_) => "skates".into(),
                Step::Over(at, _) => format!("over to {at:?}"),
                Step::Hop(..) => "hops".into(),
                Step::Walk(at, ..) => format!("walks to {at:?}"),
                Step::Do(act, ..) => format!("{act:?}"),
                Step::Away(_) => "away".into(),
            };
            if now != was {
                println!("{:2} {into:6.1}  {now}  ({})", round.rem_euclid(100), w.said.total);
                was = now;
            }
        }
        println!("{fell} falls in six rounds");
    }

    /// Days on, the world's clock still keeps time, and his skating still comes to an end when it's up: in an f32, a step at a time,
    /// the clock would have stopped by then, and he'd have skated on for ever.
    #[test]
    fn the_clock_keeps_time_for_days() {
        let ask = Ask::default();
        let began = (1_797_000_000_000i64 / 1000 * RATE).div_euclid(ROUND as i64 * RATE) * ROUND as i64 * RATE + 100 * RATE;
        let mut w = World::begin(&crate::park::PARK, &crate::park::GROUND, began, ask);
        w.steps = 4 * 24 * 3600 * RATE as u64 * STEPS as u64;
        let from = w.now();
        w.people[0].step = Step::Skate(from + 15.0);
        for _ in 0..40 * RATE {
            w.tick(&ask);
        }
        assert!((w.now() - from - 40.0).abs() < 1e-4, "{} s on", w.now() - from);
        assert!(!matches!(w.people[0].step, Step::Skate(_)), "still skating");
    }

    /// With the signal lost he's off his board at his spot before long, whatever he was at, and stays there; and when he has to go, he
    /// goes, and comes back.
    #[test]
    fn he_answers() {
        let mut show = Show::default();
        let began = 1_797_000_000_000i64.div_euclid(495_000) * 495_000 + 20_000;
        let mut ask = Ask::default();
        let mut at = |s: f32, ask: &Ask| show.at(began + (s * 1000.0) as i64, ask);
        let mut k = 0;
        let mut until = |secs: f32, ask: &Ask, want: &dyn Fn(&Frame) -> bool| {
            let from = k;
            loop {
                k += 1;
                let f = at(k as f32 / 60.0, ask);
                if want(&f) {
                    return Some((k - from) as f32 / 60.0);
                }
                if (k - from) as f32 / 60.0 > secs {
                    return None;
                }
            }
        };
        assert!(until(5.0, &ask, &|f| f.said.left.is_some()).is_some(), "he isn't skating");
        ask.went = Some(began + 5000);
        assert!(until(60.0, &ask, &|f| f.people[0].hidden).is_some(), "he never went");
        assert!(until(60.0, &ask, &|f| !f.people[0].hidden && f.said.left.is_some()).is_some(), "he never came back to skate");
        ask.mood = Mood::Lost;
        let took = until(60.0, &ask, &|f| f.home && f.doing.is_some_and(|d| d.0 == "hold"));
        assert!(took.is_some(), "he never came home for the signal");
        assert!(until(30.0, &ask, &|f| !f.home).is_none(), "he didn't stay");
    }

    /// When he goes to see people, he stands by them, not in them.
    #[test]
    fn nobody_stands_in_anybody() {
        let ask = Ask::default();
        let long = ROUND as i64 * RATE;
        let mut visits = 0;
        for n in 0..10 {
            let k = (3_600_000 + n * OUT_IN + OUT_IN - 1) * long + 105 * RATE;
            let mut w = World::begin(&crate::park::PARK, &crate::park::GROUND, k, ask);
            let (mut was, mut stood) = (w.people[0].flat_p(), 0);
            for _ in 0..58 * RATE {
                w.tick(&ask);
                let at = w.people[0].flat_p();
                let still = !w.people[0].rides() && far(at, was) < 0.002 && far(at, SPOT.0) > 5.0;
                was = at;
                stood = if still { stood + 1 } else { 0 };
                if stood < RATE {
                    continue;
                }
                visits += i32::from(stood == RATE);
                for (i, p) in w.people.iter().enumerate().skip(1) {
                    let apart = far(p.flat_p(), at);
                    assert!(p.place.is_none() || !matches!(p.step, Step::Do(..)) || apart > 0.7, "round {n}: {i} is {apart:.2} m from him, at {at:?}");
                }
            }
        }
        assert!(visits >= 8, "he only went to see them {visits} times");
    }

    /// How fast he goes, and how high, over a good many of his two minutes (`PMS_SKATE_ROUNDS`):
    /// `cargo test --release -p pms-skate how_fast_and_how_high -- --ignored --nocapture`.
    #[test]
    #[ignore = "prints how fast he goes and how high"]
    fn how_fast_and_how_high() {
        let ask = Ask::default();
        let rounds = std::env::var("PMS_SKATE_ROUNDS").ok().and_then(|s| s.parse().ok()).unwrap_or(24i64);
        let long = ROUND as i64 * RATE;
        let (mut rolling, mut highs, mut feet, mut did) = (Vec::new(), Vec::new(), Vec::new(), std::collections::BTreeMap::new());
        let (mut secs, mut spent, mut points) = (0.0f32, [0.0f32; 5], 0);
        // Hardly moving: how long at a time, and beside somebody.
        let (mut slow, mut beside) = (Vec::new(), Vec::new());
        for n in 0..rounds {
            let mut w = World::begin(&crate::park::PARK, &crate::park::GROUND, (3_500_000 + n * 7) * long, ask);
            let (mut up, mut steep, mut had) = (false, false, 0.0);
            let mut spell = [0.0f32; 2];
            for _ in 0..SKATING as i64 * RATE {
                w.tick(&ask);
                let one = &w.people[0];
                if !matches!(one.step, Step::Skate(_)) {
                    continue;
                }
                secs += TICK;
                let s = &one.s;
                spent[match s.state {
                    State::Air { .. } => 0,
                    State::Grind { .. } | State::Lip { .. } => 1,
                    State::Ground { manual: Some(_), .. } => 2,
                    State::Ground { .. } => 3,
                    State::Down { .. } => 4,
                }] += TICK;
                let crawls = matches!(s.state, State::Ground { .. }) && s.speed() < 2.5;
                let by = w.people[1..].iter().any(|q| q.rides() && len(sub(q.p(), s.p)) < 1.5);
                for (k, (is, all)) in [(crawls, &mut slow), (crawls && by, &mut beside)].into_iter().enumerate() {
                    if is {
                        spell[k] += TICK;
                    } else if spell[k] > 0.0 {
                        all.push(std::mem::take(&mut spell[k]));
                    }
                }
                let vert = matches!(s.state, State::Air { vert: Some(_), .. });
                if up && !vert {
                    highs.push(had);
                }
                (up, had) = (vert, if vert { s.top - s.from } else { 0.0 });
                if s.rolling() && s.up[1] > 0.96 {
                    rolling.push(s.speed());
                }
                // As he starts up something steep.
                let now = s.rolling() && s.up[1] < 0.9 && s.v[1] > 0.5;
                if now && !steep {
                    feet.push(s.speed());
                }
                steep = now;
                if let State::Down { since, why } = s.state
                    && since < TICK
                {
                    *did.entry(format!("{why:?}")).or_insert(0) += 1;
                }
            }
            points += w.said.total;
        }
        let of = |all: &mut Vec<f32>| {
            all.sort_by(f32::total_cmp);
            let at = |q: f32| all.get((all.len() as f32 * q) as usize).copied().unwrap_or(0.0);
            format!("{:.1} on the whole; a tenth under {:.1}, half {:.1}, a tenth over {:.1}, the most {:.1}", all.iter().sum::<f32>() / all.len().max(1) as f32, at(0.1), at(0.5), at(0.9), all.last().copied().unwrap_or(0.0))
        };
        let runs = rounds as f32;
        println!("{rounds} runs, {:.0} s each", secs / runs);
        println!("on the flat, m/s: {}", of(&mut rolling));
        println!("at a ramp's foot, m/s: {}", of(&mut feet));
        println!("over a lip, m: {}; {:.1} a run, {:.1} of them over 3 m", of(&mut highs), highs.len() as f32 / runs, highs.iter().filter(|h| **h > 3.0).count() as f32 / runs);
        println!("air {:.0}%  edge {:.0}%  two wheels {:.0}%  rolling {:.0}%  down {:.0}%", spent[0] * 100.0 / secs, spent[1] * 100.0 / secs, spent[2] * 100.0 / secs, spent[3] * 100.0 / secs, spent[4] * 100.0 / secs);
        for (what, all) in [("hardly moving", &slow), ("and beside somebody", &beside)] {
            println!("{what}: {:.1} s a run, the longest {:.1} s, {} over 3 s", all.iter().sum::<f32>() / runs, all.iter().copied().fold(0.0, f32::max), all.iter().filter(|t| **t > 3.0).count());
        }
        println!("{:.0} points a run; falls a run: {:?}", points as f32 / runs, did.iter().map(|(k, n)| (k.clone(), (*n as f32 / runs * 10.0).round() / 10.0)).collect::<Vec<_>>());
    }

    /// How a crew of so many gets along in the park: how often one of them meets another (hard enough to fall, or not), and how often
    /// he does; how long somebody's a car's length off somebody else; and what a moment of the park costs.
    /// `cargo test --release -p pms-skate how_many_get_along -- --ignored --nocapture`.
    #[test]
    #[ignore = "measures"]
    fn how_many_get_along() {
        let ask = Ask::default();
        let crews: Vec<usize> = std::env::var("PMS_SKATE_CREWS").ok().map_or(vec![6, 9, 12], |v| v.split(',').filter_map(|n| n.parse().ok()).collect());
        // Each crew's rounds shared out between threads: nothing's timed but the thread's own work.
        for n in crews {
            let one = |round: i64| {
                let crew: Vec<Style> = CREW.iter().cycle().take(n).copied().collect();
                let mut w = World::begin_with(&crate::park::PARK, &crate::park::GROUND, (3_500_000 + round * 7) * ROUND as i64 * RATE, ask, &crew);
                let mut met = [0u32; 4];
                let mut last = vec![vec![-1e9f64; n + 1]; n + 1];
                let mut down = vec![false; n + 1];
                let (mut near, mut on) = (0u64, 0u64);
                let began = std::time::Instant::now();
                for _ in 0..ROUND as i64 * RATE {
                    w.tick(&ask);
                    let now = w.now();
                    for i in 0..=n {
                        let fell = matches!(w.people[i].s.state, State::Down { .. }) && w.people[i].rides();
                        let fresh = fell && !down[i];
                        down[i] = fell;
                        if !w.people[i].rides() {
                            continue;
                        }
                        on += 1;
                        let by: Vec<usize> = (0..=n).filter(|j| *j != i && w.people[*j].rides() && { let d = sub(w.people[*j].p(), w.people[i].p()); d[1].abs() < 1.2 && d[0].hypot(d[2]) < 4.0 }).collect();
                        near += u64::from(!by.is_empty());
                        for j in by {
                            let d = sub(w.people[j].p(), w.people[i].p());
                            let touching = d[0].hypot(d[2]) < APART + 0.12;
                            if !touching {
                                continue;
                            }
                            // Hard: one or the other's down for it.
                            if fresh {
                                met[0] += 1;
                                met[1] += u32::from(i == 0);
                            } else if j > i && now - last[i][j] > 2.0 {
                                met[2] += 1;
                                met[3] += u32::from(i == 0);
                            }
                            last[i][j] = now;
                        }
                    }
                }
                (met, near, on, began.elapsed().as_secs_f64() / (ROUND as f64 * RATE as f64))
            };
            let rounds: Vec<_> = std::thread::scope(|s| {
                let going: Vec<_> = (0..6).map(|t| s.spawn(move || (0..5).map(|r| one(t * 5 + r)).collect::<Vec<_>>())).collect();
                going.into_iter().flat_map(|g| g.join().expect("a crew's rounds")).collect()
            });
            let min = rounds.len() as f64 * ROUND as f64 / 60.0;
            let sum = |k: usize| rounds.iter().map(|r| f64::from(r.0[k])).sum::<f64>() / min;
            let near = rounds.iter().map(|r| r.1).sum::<u64>() as f64 / rounds.iter().map(|r| r.2).sum::<u64>() as f64;
            let cost = rounds.iter().map(|r| r.3).sum::<f64>() / rounds.len() as f64;
            println!("a crew of {n}: in a minute {:.2} fall for meeting ({:.2} of them him), {:.2} meet and don't ({:.2} him); {:.0}% of the time somebody's within 4 m; {:.0} us a moment", sum(0), sum(1), sum(2), sum(3), near * 100.0, cost * 1e6);
        }
    }

    /// How he and the others get about: what they bump into, and how often it's the same thing again inside 15 seconds, doing as they
    /// like and on their way somewhere; how long that takes them; and how often an edge they're going for takes them, and from how far off.
    /// `cargo test --release -p pms-skate how_they_get_about -- --ignored --nocapture`.
    #[test]
    #[ignore = "measures"]
    fn how_they_get_about() {
        let ask = Ask::default();
        // Doing as they like, and on their way: seconds, bumps, the same thing again.
        let mut by = [(0.0f32, 0, 0); 2];
        let (mut trips, mut into, mut onto, mut missed) = (Vec::new(), std::collections::BTreeMap::new(), Vec::new(), 0);
        for n in 0..40i64 {
            let mut w = World::begin(&crate::park::PARK, &crate::park::GROUND, (3_500_000 + n * 7) * ROUND as i64 * RATE, ask);
            let mut lately: [Vec<(f32, V3)>; 4] = Default::default();
            let mut on_way = [(0.0f32, 0); 4];
            let mut going_for = [false; 4];
            for k in 0..(ROUND as i64 + 20) * RATE {
                // A tick, a step at a time, to hear what's said of each of them.
                w.ask = ask;
                w.answer();
                for i in 0..w.people.len() {
                    w.plan(i);
                }
                for _ in 0..STEPS {
                    w.steps += 1;
                    for i in 0..w.people.len() {
                        let over = matches!(w.people[i].step, Step::Over(..));
                        w.out.clear();
                        w.go(i);
                        if i > 3 || !(over || matches!(w.people[i].step, Step::Skate(_))) {
                            continue;
                        }
                        let now = k as f32 / RATE as f32;
                        by[usize::from(over)].0 += DT;
                        for e in &w.out {
                            match e.what {
                                What::Bump => {
                                    lately[i].retain(|(t, _)| now - t < 15.0);
                                    // Sliding along something's one bump.
                                    let again = lately[i].iter().any(|(t, p)| now - t > 0.7 && len(sub(*p, e.at)) < 3.0);
                                    if lately[i].last().is_none_or(|(t, _)| now - t > 0.7) {
                                        by[usize::from(over)].1 += 1;
                                        by[usize::from(over)].2 += i32::from(again);
                                        on_way[i].1 += i32::from(over);
                                        let near = crate::park::PARK.apart(on(e.at, UP, 0.1)).2.map_or("a rail", |i| crate::park::PARK.pieces[i].name);
                                        *into.entry((over, near)).or_insert(0) += 1;
                                    }
                                    lately[i].push((now, e.at));
                                }
                                What::On(t) if matches!(t.sort(), Sort::Grind | Sort::Slide) => onto.push(len(w.people[i].s.slip)),
                                _ => {}
                            }
                        }
                        let goes = w.people[i].player.hands.is_some_and(|h| h.popped && matches!(h.aim.take, crate::player::Take::Edge { .. }));
                        missed += i32::from(going_for[i] && !goes && !matches!(w.people[i].s.state, State::Grind { .. }));
                        going_for[i] = goes;
                        if over {
                            on_way[i].0 += DT;
                        }
                        if over && !matches!(w.people[i].step, Step::Over(..)) {
                            trips.push(std::mem::take(&mut on_way[i]));
                        }
                    }
                    w.meet();
                }
                w.k += 1;
            }
        }
        for (what, (secs, bumps, again)) in ["doing as they like", "on their way"].iter().zip(by) {
            println!("{what}: {secs:.0} s, {:.2} bumps a minute, {:.2} of them into the same thing again", bumps as f32 * 60.0 / secs, again as f32 * 60.0 / secs);
        }
        trips.sort_by(|a, b| a.0.total_cmp(&b.0));
        let at = |q: f32| trips[((trips.len() - 1) as f32 * q) as usize].0;
        println!("{} trips: half of them {:.1} s, a tenth over {:.1} s, the longest {:.1} s; {} with a bump, {} with more than one", trips.len(), at(0.5), at(0.9), at(1.0), trips.iter().filter(|t| t.1 > 0).count(), trips.iter().filter(|t| t.1 > 1).count());
        onto.sort_by(f32::total_cmp);
        println!("{} times onto an edge, from {:.2} m off on the whole, a tenth over {:.2}, the most {:.2}; {missed} missed", onto.len(), onto.iter().sum::<f32>() / onto.len() as f32, onto[onto.len() * 9 / 10], onto[onto.len() - 1]);
        let mut into: Vec<_> = into.into_iter().collect();
        into.sort_by_key(|(_, n)| -n);
        println!("into: {:?}", into.iter().take(24).map(|((over, what), n)| format!("{what}{} {n}", if *over { " (on their way)" } else { "" })).collect::<Vec<_>>());
    }

    /// What's wrong with how he looks, skating: how often, for each thing he can be at, a boot's off the board it should be on, a part of
    /// him's under the ground, or goes from here to there in a moment; how the boot he pushes with slides while it's down; and how he
    /// leans, and how often the other way. `cargo test --release -p pms-skate how_he_looks -- --ignored --nocapture`.
    #[test]
    #[ignore = "measures"]
    fn how_he_looks() {
        use crate::rig::{DECK, Rig, ch};
        let ask = Ask::default();
        let mut by: std::collections::BTreeMap<&str, [f32; 9]> = std::collections::BTreeMap::new();
        let (mut slid, mut down, mut turns, mut flat_for) = (Vec::new(), 0.0f32, 0, 0.0f32);
        let (mut leans, mut worst) = (Vec::new(), Vec::<(f32, String)>::new());
        for n in 0..8i64 {
            let mut w = World::begin(&crate::park::PARK, &crate::park::GROUND, (3_500_000 + n * 7) * ROUND as i64 * RATE, ask);
            let mut was: Option<(&str, [V3; 7])> = None;
            let (mut leant, mut boot) = (0.0f32, None::<V3>);
            for k in 0..SKATING as i64 * RATE {
                w.tick(&ask);
                let one = &w.people[0];
                if !matches!(one.step, Step::Skate(_)) {
                    (was, boot) = (None, None);
                    continue;
                }
                let s = &one.s;
                let even = s.up[1] > 0.97;
                let what = match s.state {
                    State::Air { vert: Some(_), .. } => "up off a ramp",
                    State::Air { .. } if s.doing.is_some() => "in a trick",
                    State::Air { .. } => "in the air",
                    State::Grind { .. } | State::Lip { .. } => "on an edge",
                    State::Ground { manual: Some(_), .. } => "two wheels",
                    State::Ground { since, .. } if since < 0.5 => "just landed",
                    State::Ground { .. } if !even => "on a ramp",
                    State::Ground { .. } if s.kick.is_some_and(|k| !k.done()) => "pushing",
                    State::Ground { .. } if s.crouch > 0.5 => "down low",
                    State::Ground { .. } => "rolling",
                    State::Down { .. } => "down",
                };
                let (pose, at) = one.actor.seen(s);
                let r = Rig::of(&pose).placed(&at);
                let e = by.entry(what).or_default();
                e[0] += 1.0;
                // A boot that should be on the deck and isn't: his leg's too short for where it is.
                let off = (0..2)
                    .filter(|f| pose.0[ch::FOOT[*f] + ch::ON] > 0.99)
                    .map(|f| len(sub(r.legs[f].3, r.board.pt([pose.0[ch::FOOT[f] + ch::SLOT], DECK, pose.0[ch::FOOT[f] + ch::SLOT_Z]]))))
                    .fold(0.0f32, f32::max);
                e[1] += f32::from(u8::from(off > 0.02));
                e[2] = e[2].max(off);
                let parts = [r.head.t, r.arms[0].2, r.arms[1].2, r.legs[0].1.t, r.legs[1].1.t, r.legs[0].3, r.legs[1].3];
                if even && s.rolling() {
                    let low = parts.iter().chain([&r.arms[0].1.t, &r.arms[1].1.t]).map(|p| p[1] - s.p[1]).fold(f32::MAX, f32::min);
                    e[3] += f32::from(u8::from(low < -0.02));
                    e[4] = e[4].min(low);
                    let wheels = [[-1.0f32, -1.0f32], [-1.0, 1.0], [1.0, -1.0], [1.0, 1.0]].map(|[x, z]| r.board.pt([x * crate::rig::AXLE, 0.0, z * crate::rig::HALF_WIDE])[1] - s.p[1]);
                    e[5] += f32::from(u8::from(s.balance().is_none() && wheels.iter().any(|y| y.abs() > 0.025)));
                }
                // Each part of him against his hips, from a moment before.
                let now = parts.map(|p| sub(p, r.pelvis.t));
                if let Some((before, then)) = was {
                    for (i, (a, b)) in then.iter().zip(&now).enumerate() {
                        let fast = len(sub(*b, *a)) / TICK;
                        e[6] = e[6].max(fast);
                        if fast > 9.0 {
                            e[7] += 1.0;
                            worst.push((fast, format!("run {n} at {:.2} s: {} at {fast:.0} m/s, {before} to {what}", k as f32 / RATE as f32, ["his head", "a hand", "a hand", "a knee", "a knee", "a boot", "a boot"][i])));
                        }
                    }
                }
                was = Some((what, now));
                // The boot he pushes with, while it's on the ground.
                let pusher = (0..2).find(|f| pose.0[ch::FOOT[*f] + ch::ON] < 0.05);
                let sole = pusher.filter(|_| what == "pushing").map(|f| r.legs[f].3).filter(|p| p[1] - s.p[1] < 0.015);
                if let (Some(a), Some(b)) = (boot, sole) {
                    slid.push((b[0] - a[0]).hypot(b[2] - a[2]) / TICK / s.speed().max(0.1));
                    down += TICK;
                }
                boot = sole;
                if even && matches!(what, "rolling" | "pushing" | "down low") {
                    let lean = pose.0[ch::ROOT_ROLL];
                    leans.push(lean.abs());
                    flat_for += TICK;
                    if lean.abs() > 0.12 {
                        turns += i32::from(lean * leant < 0.0);
                        leant = lean;
                    }
                }
            }
        }
        println!("{:>14} | {:>6} | boot off the deck, most | under the ground, most | wheels off it | fastest part | over 9 m/s", "", "secs");
        for (what, e) in &by {
            println!("{what:>14} | {:6.1} | {:5.1}% {:13.2} m | {:5.1}% {:12.2} m | {:12.1}% | {:8.1} m/s | {:6}", e[0] * TICK, e[1] * 100.0 / e[0], e[2], e[3] * 100.0 / e[0], -e[4], e[5] * 100.0 / e[0], e[6], e[7]);
        }
        let sort = |all: &mut Vec<f32>| all.sort_by(f32::total_cmp);
        sort(&mut slid);
        sort(&mut leans);
        let at = |all: &[f32], q: f32| all.get((all.len() as f32 * q) as usize).copied().unwrap_or(0.0);
        println!("his pushing boot, down {down:.1} s: slides at {:.0}% of his speed on the whole, {:.0}% a tenth of the time", at(&slid, 0.5) * 100.0, at(&slid, 0.9) * 100.0);
        println!("his lean on the flat: half the time over {:.0} degrees, a tenth over {:.0}, the most {:.0}; from one side to the other {:.1} times a minute", at(&leans, 0.5).to_degrees(), at(&leans, 0.9).to_degrees(), at(&leans, 1.0 - 1e-6).to_degrees(), turns as f32 * 60.0 / flat_for);
        worst.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (_, what) in worst.iter().take(14) {
            println!("{what}");
        }
    }

    /// Which way he leans, for the way he's going round; what of his speed is from where; and what he's gone through that he
    /// shouldn't have: `cargo test --release -p pms-skate how_he_goes -- --ignored --nocapture`.
    #[test]
    #[ignore = "measures"]
    fn how_he_goes() {
        use crate::rig::Rig;
        let ask = Ask::default();
        // Nose first and tail first: how often his weight's inside his turn, outside it, and over his wheels; and where it is when
        // he's going straight, to his left more than nothing.
        let (mut sides, mut straight) = ([[0.0f32; 3]; 2], [Vec::new(), Vec::new()]);
        let (mut gains, mut secs, mut through, mut kicks, mut flat_for, mut bumps, mut falls) = (std::collections::BTreeMap::<&str, f32>::new(), 0.0f32, std::collections::BTreeMap::<&str, u32>::new(), 0, 0.0f32, 0, 0);
        for n in 0..12i64 {
            let mut w = World::begin(&crate::park::PARK, &crate::park::GROUND, (3_500_000 + n * 7) * ROUND as i64 * RATE, ask);
            let mut was: Option<Skater> = None;
            for _ in 0..SKATING as i64 * RATE {
                w.tick(&ask);
                let one = &w.people[0];
                if !matches!(one.step, Step::Skate(_)) {
                    was = None;
                    continue;
                }
                let s = one.s;
                secs += TICK;
                for e in &w.out {
                    bumps += i32::from(e.what == What::Bump);
                    falls += i32::from(matches!(e.what, What::Fell(_)));
                }
                if let Some(b) = was {
                    kicks += i32::from(s.kick.is_some_and(|k| b.kick.is_none_or(|b| k.t < b.t)));
                    // A rail gone by, from one side of it to the other, between his wheels and his head.
                    for r in crate::park::PARK.rails.iter().filter(|r| r.of == crate::level::Of::Rail && !matches!(s.state, State::Grind { .. }) && !matches!(b.state, State::Grind { .. })) {
                        let side = cross(UP, r.way());
                        let off = |p: V3| dot(sub(p, r.a), side);
                        let along = dot(sub(s.p, r.a), r.way());
                        let high = r.nearest(s.p).0;
                        let over = r.at(high)[1] - s.p[1];
                        if off(b.p) * off(s.p) < 0.0 && (0.0..r.long()).contains(&along) && (0.12..1.5).contains(&over) {
                            *through.entry(r.name).or_default() += 1;
                        }
                    }
                    let even = s.up[1] > 0.97 && b.up[1] > 0.97;
                    if even && s.rolling() && b.rolling() && s.speed() > 2.0 {
                        flat_for += TICK;
                        let gain = s.speed() - b.speed();
                        if gain > 0.0 {
                            *gains.entry(if s.kick.is_some() || b.kick.is_some() { "pushing" } else if s.crouch > 0.2 { "crouched" } else { "else" }).or_default() += gain;
                        }
                        let going = s.going();
                        let left = cross(s.up, going);
                        let rate = dot(cross(norm_or(b.v, going), going), s.up) / TICK;
                        let (pose, at) = one.actor.seen(&s);
                        let r = Rig::of(&pose).placed(&at);
                        let weight = add(add(mul(r.head.t, 0.15), mul(on(r.chest.t, r.chest.y, 0.3), 0.5)), mul(r.pelvis.t, 0.35));
                        let off = dot(sub(weight, add(s.p, s.slip)), left);
                        let k = usize::from(!s.nose_first());
                        if rate.abs() > 0.6 {
                            let into = off * rate.signum();
                            sides[k][if into > 0.03 { 0 } else if into < -0.03 { 1 } else { 2 }] += TICK;
                        } else if rate.abs() < 0.05 {
                            straight[k].push(off);
                        }
                    }
                }
                was = Some(s);
            }
        }
        let min = secs / 60.0;
        for (k, name) in ["nose first", "tail first"].into_iter().enumerate() {
            let all: f32 = sides[k].iter().sum();
            let v = &mut straight[k];
            v.sort_by(f32::total_cmp);
            let at = |q: f32| v.get((v.len() as f32 * q) as usize).copied().unwrap_or(0.0) * 100.0;
            println!("{name}: turning {all:.1} s: his weight inside it {:.0}%, outside {:.0}%, over his wheels {:.0}%; going straight {:.1} s, his weight {:.0} cm to his left ({:.0} to {:.0})", sides[k][0] * 100.0 / all, sides[k][1] * 100.0 / all, sides[k][2] * 100.0 / all, v.len() as f32 * TICK, at(0.5), at(0.1), at(0.9));
        }
        println!("gone through: {through:?}; {bumps} bumps and {falls} falls in {min:.1} min");
        println!("{:.1} pushes a minute, {:.1} a minute on the flat; speed got on the flat, m/s a minute: {:?}", kicks as f32 / min, kicks as f32 / (flat_for / 60.0), gains.iter().map(|(n, g)| (*n, (g / min * 10.0).round() / 10.0)).collect::<Vec<_>>());
    }

    /// Where somebody rolls up to and stops is level ground, all round as near as counts as there: on a ramp's foot he'd run out of
    /// speed, roll back and try again, for good.
    #[test]
    fn where_they_stop_is_level() {
        let (l, g) = (&crate::park::PARK, &crate::park::GROUND);
        for ([x, z], _) in BREATHERS.into_iter().chain([SPOT, KERB, BY_POD]) {
            for k in 0..=16 {
                let (way, off) = (k as f32 * PI / 8.0, if k == 16 { 0.0 } else { THERE });
                let high = l.high_at(x + off * way.sin(), z + off * way.cos());
                assert!(high.abs() < 0.02, "{high:.2} m up, {off} m from ({x}, {z})");
            }
            assert!(g.stands([x, z]) && g.way(SPOT.0, [x, z]).is_some(), "({x}, {z}) can't be got to");
        }
    }

    /// And they get there: nobody's minutes on the way, all through a long while of it.
    #[test]
    fn they_get_where_theyre_going() {
        for at in [495_000, 990_000, 1_485_000] {
            let mut w = World::begin(&crate::park::PARK, &crate::park::GROUND, moment(at), Ask::default());
            for _ in 0..300 * RATE {
                w.tick(&Ask::default());
                for (i, p) in w.people.iter().enumerate() {
                    if let Step::Over(to, _) = p.step {
                        assert!(p.sent < 60.0, "{i}'s been {:.0} s on the way to {to:?}, and is at {:?} (from {at})", p.sent, p.s.p);
                    }
                }
            }
        }
    }

    /// How long each part of a tick takes: `cargo test --release -p pms-skate what_it_costs -- --ignored --nocapture`.
    #[test]
    #[ignore = "measures"]
    fn what_it_costs() {
        let ask = Ask::default();
        let n = std::env::var("PMS_SKATE_CREWS").ok().and_then(|v| v.parse().ok()).unwrap_or(CREW.len());
        let mut w = World::begin_with(&crate::park::PARK, &crate::park::GROUND, moment(495_000), ask, &CREW[..n]);
        let mut spent = [0.0f64; 8];
        let (mut many, mut all) = (0.0, Vec::new());
        for _ in 0..330 * RATE {
            let t = std::time::Instant::now();
            let mut last = 0.0;
            let mut lap = |k: usize| {
                let now = t.elapsed().as_secs_f64();
                spent[k] += now - last;
                last = now;
            };
            w.ask = ask;
            w.answer();
            for i in 0..w.people.len() {
                w.plan(i);
            }
            lap(0);
            for _ in 0..STEPS {
                w.steps += 1;
                w.go(0);
                lap(1);
                for i in 1..w.people.len() {
                    w.go(i);
                }
                lap(2);
                w.meet();
                lap(3);
            }
            w.k += 1;
            w.puffs.retain_mut(|p| {
                p.age += TICK;
                p.age < if p.way.is_some() { 0.3 } else { 2.5 }
            });
            for i in 0..w.people.len() {
                w.pose(i);
            }
            lap(4);
            w.film();
            lap(5);
            w.say();
            lap(6);
            std::hint::black_box(w.frame());
            lap(7);
            all.push(last);
            many += 1.0;
        }
        let names = ["plan", "he goes", "the others go", "meeting", "posing", "filming", "saying", "the frame"];
        for (name, s) in names.iter().zip(spent) {
            println!("{name}: {:.1} us a moment", s / many * 1e6);
        }
        all.sort_by(f64::total_cmp);
        println!("in all {:.1} us a moment, one in a hundred {:.1} ms, the longest {:.1} ms", all.iter().sum::<f64>() / many * 1e6, all[all.len() * 99 / 100] * 1e3, all[all.len() - 1] * 1e3);
    }
}
