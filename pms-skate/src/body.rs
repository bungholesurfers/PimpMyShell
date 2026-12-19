//! A skater, as a skate game of 2000 has one: where he is, how he's going, and what state he's in; moved on a step at a time by
//! the ground under him and by what's pressed on his pad (`Pad`). Nobody here knows where he's going: whoever holds the pad does
//! (player.rs), and all they can do is press things.
//!
//! - **On the ground** he's held to it: what he's on tells which way is up for him, and his speed goes the way his board points.
//!   Slopes speed him up and slow him down; a foot on the ground speeds him up, a kick at a time, to a cruising speed; crouched he
//!   gathers more; and all past that is got from ramps, edges and drops, and runs out again slowly.
//! - **In the air** nothing steers him but his spin: his path's his own from the moment he leaves.
//! - **Vert.** Over the lip of a ramp that's steep enough, he goes up in the plane of its face and comes back down into it, however
//!   he came at it, drifting along it as he was going. Gravity's less there, as the games had it: it's a long way up.
//! - **An edge** near enough as he comes by it, with the button held, takes him: his speed goes along it.
//! - **Balance** (an edge, two wheels, a coping) is a stick stood on end: the further over, the faster it goes, and the longer
//!   it's held the harder it gets.
//! - **A landing** is judged by what it is: the board in line with the way he's going, near enough; and nothing still turning.
//!
//! Everything's the same each time from the same start and the same pad: there's no chance in here at all.

use std::f32::consts::{FRAC_PI_2, PI};

use crate::level::{Hit, Level, Of, level as flat_way};
use crate::math::{UP, V3, add, cross, dot, ease, flat, len, lerp, mul, near, norm_or, on, sub, turn};
use crate::tricks::{Sort, Trick};

/// The step the skating's worked out in.
pub const DT: f32 = 1.0 / 120.0;
/// How far under a lip a pop still takes him up out of it.
pub const LIP_REACH: f32 = 1.6;

/// How it all feels.
pub mod feel {
    /// What pulls him down, in m/s²: in the air; over a vert ramp; and along a slope.
    pub const FALL: f32 = 13.5;
    pub const FALL_VERT: f32 = 10.0;
    pub const SLOPE: f32 = 8.0;
    /// As fast as kicks take him, which is all that he gets for himself: a little more with the gauge lit.
    pub const CRUISE: f32 = 12.5;
    pub const LIT: f32 = 1.07;
    /// What one kick gives him at a standstill, all of it while his boot's on the ground; how long that takes to get there from the
    /// board; how far by the ground goes while it's there, and how long that can be; and how long from one kick to the next, at
    /// first and nearly up to speed.
    pub const KICK: f32 = 3.4;
    pub const KICK_SWING: f32 = 0.15;
    pub const KICK_FAR: f32 = 0.95;
    pub const KICK_DOWN: (f32, f32) = (0.09, 0.26);
    pub const KICK_EACH: (f32, f32) = (0.58, 0.85);
    /// The fastest he ever goes; and what he loses of whatever he has past what he gets for himself, m/s each second. Coasting under
    /// that, his wheels'.
    pub const MOST: f32 = 16.5;
    pub const DECAY: f32 = 0.8;
    pub const ROLL: f32 = 0.3;
    pub const BRAKE: f32 = 9.0;
    /// How fast he turns, in radians a second: standing, crouched, braking round; how long the board takes to answer; and what a
    /// turn costs him stood up, of his speed a radian.
    pub const TURN: f32 = 2.1;
    pub const TURN_LOW: f32 = 1.5;
    pub const TURN_HARD: f32 = 3.5;
    pub const ANSWER: f32 = 0.09;
    pub const SCRUB: f32 = 0.04;
    /// The pop: how fast up, hardly crouched and all the way; and how long all the way is.
    pub const POP: (f32, f32) = (4.2, 6.0);
    pub const WIND: f32 = 0.5;
    /// On a vert ramp's lip a pop's this much of itself.
    pub const POP_VERT: f32 = 0.28;
    /// Spinning, in radians a second: at first, and after `SPIN_LONG` seconds of it; and how long it takes to answer.
    pub const SPIN: (f32, f32) = (6.6, 9.4);
    pub const SPIN_LONG: f32 = 0.8;
    pub const SPIN_UP: f32 = 0.08;
    /// How far off straight he can land, in radians: perfectly, well enough, and at all.
    pub const PERFECT: f32 = 0.26;
    pub const CLEAN: f32 = 0.7;
    pub const ROUGH: f32 = 1.05;
    /// An edge takes him from this far to its side, this far over it and this far under.
    pub const CATCH: f32 = 0.32;
    pub const CATCH_OVER: f32 = 0.28;
    pub const CATCH_UNDER: f32 = 0.22;
    /// The slowest he goes along an edge, if he'd that much to come to it with; what it costs him, m/s each second; how much of a pop
    /// gets him off it, and how fast to the side.
    pub const GRIND_LEAST: f32 = 4.0;
    pub const GRIND_DRAG: f32 = 0.5;
    pub const POP_GRIND: f32 = 0.85;
    pub const HOP_OFF: f32 = 1.8;
    /// On two wheels, what it costs him; and a revert, of his speed.
    pub const MANUAL_DRAG: f32 = 0.55;
    pub const REVERT_KEEPS: f32 = 0.92;
    /// A balance: how fast it runs away, how much faster each second, what a thumb does about it, and how it's slowed.
    pub const TIPPY: f32 = 3.0;
    pub const TIPPIER: f32 = 0.12;
    pub const THUMB: f32 = 4.2;
    pub const STEADY: f32 = 0.9;
    /// How long he's down after a fall, sliding, and getting up.
    pub const DOWN: f32 = 1.2;
    pub const UP_AGAIN: f32 = 1.1;
    /// How long before or after he's down a revert or a manual still carries the combo on.
    pub const LINK: f32 = 0.2;
    /// How fast straight down onto the flat is a fall.
    pub const HARD: f32 = 13.5;
    /// How fast into a wall is a fall, and not just a stop.
    pub const SLAM: f32 = 9.0;
}
use feel::*;

/// What his thumbs are doing.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Pad {
    /// The stick, side to side: 1 turns him to his left (his heading grows), and -1 to his right; and spins him so.
    pub turn: f32,
    /// The stick, for a balance: which way he leans.
    pub lean: f32,
    /// Crouched while it's held; let go, he pops.
    pub jump: bool,
    /// Held, the next edge takes him.
    pub grind: bool,
    /// A trick: in the air, a flip or a grab; by an edge, which way to take it; landing, a manual.
    pub trick: Option<Trick>,
    /// The grab's held on to.
    pub hold: bool,
    /// Held up a vert ramp: over its lip onto the deck, and not up out of it.
    pub over: bool,
    /// Not kicking, though he could.
    pub coast: bool,
    pub brake: bool,
    pub revert: bool,
}

/// A kick: how far into it he is, how long his boot's on the ground in it (from `KICK_SWING`), and how long it all is.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Kick {
    pub t: f32,
    pub down: f32,
    pub long: f32,
}

impl Kick {
    /// The next one, at `speed` of the `most` that kicks can take him to.
    fn at(speed: f32, most: f32) -> Kick {
        let k = (speed / most).clamp(0.0, 1.0);
        Kick { t: 0.0, down: (KICK_FAR / speed.max(0.5)).clamp(KICK_DOWN.0, KICK_DOWN.1), long: KICK_EACH.0 + (KICK_EACH.1 - KICK_EACH.0) * k }
    }

    /// Whether his boot's on the ground.
    pub fn down(&self) -> bool {
        (KICK_SWING..KICK_SWING + self.down).contains(&self.t)
    }

    /// Whether there's nothing left of it but his boot coming back.
    pub fn done(&self) -> bool {
        self.t >= KICK_SWING + self.down
    }
}

/// What kicking gives him at `speed`, one kick after another, m/s each second; or what he loses, past what it can.
pub fn kicked(speed: f32) -> f32 {
    if speed > CRUISE { -DECAY } else { KICK * (1.0 - 0.55 * speed / CRUISE) / (KICK_EACH.0 + (KICK_EACH.1 - KICK_EACH.0) * speed / CRUISE) - ROLL }
}

/// A trick in the air he's in the middle of: which, how far into it, and when he let go, for a grab.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Doing {
    pub trick: Trick,
    pub t: f32,
    pub off: Option<f32>,
}

/// How long a grab takes to let go of.
pub const LET_GO: f32 = 0.16;

impl Doing {
    /// Whether it's over: the board's back under him.
    pub fn over(&self) -> bool {
        match self.trick.sort() {
            Sort::Grab => self.off.is_some_and(|o| self.t >= o + LET_GO),
            _ => self.t >= self.trick.takes(),
        }
    }

    /// Whether landing now is landing: it's over, or so nearly that nobody'd see.
    pub fn lands(&self) -> bool {
        match self.trick.sort() {
            Sort::Grab => self.off.is_some_and(|o| self.t >= o + LET_GO * 0.5),
            _ => self.t >= self.trick.takes() - 0.06,
        }
    }
}

/// A balance: how far over it is (-1 and 1 are over), how fast it's going, and how long it's been held.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Balance {
    pub x: f32,
    pub v: f32,
    pub t: f32,
}

impl Balance {
    /// Moved on, with a thumb leaning on it `lean`; whether it's still up.
    fn go(&mut self, lean: f32, harder: f32) -> bool {
        self.t += DT;
        let run = TIPPY * (1.0 + TIPPIER * self.t) * harder;
        // Never quite still: something small always sets it off, a different way as it goes.
        let nudge = 0.5 * (self.t * 5.1 + self.x * 3.0).sin() + 0.35 * (self.t * 2.3).cos();
        self.v += (run * self.x + nudge * 0.6 * harder - lean.clamp(-1.0, 1.0) * THUMB - self.v * STEADY) * DT;
        self.x += self.v * DT;
        self.x.abs() < 1.0
    }
}

/// Why he fell.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fell {
    /// Came down across the way he was going; with the board still turning; from too far up.
    Crooked,
    Turning,
    Hard,
    /// Lost his balance on an edge, or on two wheels.
    Balance,
    /// Into a wall, or into somebody.
    Wall,
    Somebody,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum State {
    Ground {
        /// How long since he came down, or the last thing he did ended.
        since: f32,
        /// On two wheels, if he is: on the tail's, or the nose's.
        manual: Option<(Trick, Balance)>,
        /// Swung round half a turn on his wheels: how far into it.
        revert: Option<f32>,
    },
    Air {
        since: f32,
        /// Up out of a vert ramp: which lip.
        vert: Option<usize>,
        /// How far round he's turned, in radians, since he left the ground; and how fast he is.
        spun: f32,
        spin: f32,
    },
    Grind {
        rail: usize,
        /// How far along it, and how fast (toward its far end, more than nothing).
        s: f32,
        v: f32,
        trick: Trick,
        balance: Balance,
    },
    /// Stood on a ramp's coping.
    Lip { lip: usize, trick: Trick, balance: Balance },
    /// Down: sliding, then getting up.
    Down { since: f32, why: Fell },
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum What {
    Kick,
    Pop { how: f32 },
    /// Up out of a vert ramp; and over into the one behind it.
    Vert,
    Over,
    /// Off the edge of something, with no pop; and off a ramp's deck, in over its lip.
    Off,
    In,
    Did(Trick),
    On(Trick),
    OffEdge,
    /// Down on his wheels: how far round he'd turned (in radians), how far off straight (the same), how long he'd been up, how high
    /// he'd gone over where he left, and how fast down.
    Landed { spun: f32, off: f32, hang: f32, high: f32, hard: f32 },
    Reverted,
    Fell(Fell),
    Up,
    /// Off a wall, or along it.
    Bump,
}

/// Something that happened, where.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Event {
    pub what: What,
    pub at: V3,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Skater {
    /// Where his wheels are.
    pub p: V3,
    pub v: V3,
    /// Which way's up for him, out of what he's on; and which way his board's nose points, along it.
    pub up: V3,
    pub nose: V3,
    pub state: State,
    pub doing: Option<Doing>,
    /// How far he's crouched, 0 to 1; how long he's been winding up a pop; and how far his turn's come round to the stick's.
    pub crouch: f32,
    pub wound: f32,
    pub lean: f32,
    /// The kick he's in.
    pub kick: Option<Kick>,
    /// How high he was when he left the ground, and the highest since.
    pub from: f32,
    pub top: f32,
    /// What's been pressed lately, for what comes next (a button a moment early still counts): how long ago the grind's button
    /// was down, with which trick; a manual; a revert.
    grind_at: f32,
    grind_as: Option<Trick>,
    manual_at: f32,
    manual_as: Trick,
    revert_at: f32,
    /// Carrying over a spine: what he's tipping about, how fast, and how far he has left to.
    pub carry: Option<(V3, f32, f32)>,
    /// How far what's drawn is from where he is: an edge takes him at once, and what's seen of him catches up.
    pub slip: V3,
    /// How long since he left an edge, and which: it doesn't take him straight back.
    left: (usize, f32),
    /// Up out of a vert ramp and back in: how long since, for a revert.
    pub from_vert: f32,
    /// With the gauge lit he's a little faster and pops a little higher.
    pub lit: bool,
}

/// A moment long enough ago to be forgotten.
pub const LONG_AGO: f32 = 9.0;

impl Skater {
    pub fn new(p: V3, h: f32) -> Skater {
        Skater {
            p,
            v: [0.0; 3],
            up: UP,
            nose: crate::level::way(h),
            state: State::Ground { since: LONG_AGO, manual: None, revert: None },
            doing: None,
            crouch: 0.0,
            wound: 0.0,
            lean: 0.0,
            kick: None,
            from: p[1],
            top: p[1],
            grind_at: LONG_AGO,
            grind_as: None,
            manual_at: LONG_AGO,
            manual_as: Trick::Manual,
            revert_at: LONG_AGO,
            carry: None,
            slip: [0.0; 3],
            left: (usize::MAX, LONG_AGO),
            from_vert: LONG_AGO,
            lit: false,
        }
    }

    pub fn speed(&self) -> f32 {
        len(self.v)
    }

    /// Which way he's going (or facing, if he's stood still).
    pub fn going(&self) -> V3 {
        if len(self.v) > 0.3 { norm_or(self.v, self.nose) } else { self.nose }
    }

    /// Whether he's going nose first.
    pub fn nose_first(&self) -> bool {
        dot(self.v, self.nose) >= 0.0 || len(self.v) < 0.3
    }

    pub fn in_air(&self) -> bool {
        matches!(self.state, State::Air { .. })
    }

    pub fn rolling(&self) -> bool {
        matches!(self.state, State::Ground { .. })
    }

    /// His balance, if he's balancing.
    pub fn balance(&self) -> Option<(Trick, Balance)> {
        match self.state {
            State::Ground { manual, .. } => manual,
            State::Grind { trick, balance, .. } | State::Lip { trick, balance, .. } => Some((trick, balance)),
            _ => None,
        }
    }

    /// Moved on one step, with his pad as it is.
    pub fn step(&mut self, l: &Level, pad: &Pad, out: &mut Vec<Event>) {
        for t in [&mut self.grind_at, &mut self.manual_at, &mut self.revert_at, &mut self.left.1, &mut self.from_vert] {
            *t = (*t + DT).min(LONG_AGO);
        }
        if pad.grind {
            self.grind_at = 0.0;
            if pad.trick.is_some_and(|t| matches!(t.sort(), Sort::Grind | Sort::Slide | Sort::Lip)) {
                self.grind_as = pad.trick;
            }
        }
        if let Some(t) = pad.trick.filter(|t| t.sort() == Sort::Manual) {
            (self.manual_at, self.manual_as) = (0.0, t);
        }
        if pad.revert {
            self.revert_at = 0.0;
        }
        self.slip = mul(self.slip, 1.0 - ease(DT, 0.05));
        match self.state {
            State::Ground { .. } => self.ground(l, pad, out),
            State::Air { .. } => self.air(l, pad, out),
            State::Grind { .. } => self.grind(l, pad, out),
            State::Lip { .. } => self.lip(l, pad, out),
            State::Down { .. } => self.down(l, out),
        }
        debug_assert!(self.p.iter().chain(&self.v).all(|x| x.is_finite()), "{self:?}");
    }

    // --- On the ground ------------------------------------------------------------------------------------------------------

    fn ground(&mut self, l: &Level, pad: &Pad, out: &mut Vec<Event>) {
        let State::Ground { mut since, mut manual, mut revert } = self.state else { return };
        since += DT;
        let lit = if self.lit { LIT } else { 1.0 };
        // A manual or a revert asked for as he came down, or just after.
        if revert.is_none() && self.revert_at < LINK && self.from_vert < LINK && self.speed() > 2.0 {
            self.revert_at = LONG_AGO;
            revert = Some(0.0);
            self.nose = mul(self.nose, -1.0);
            self.v = mul(self.v, REVERT_KEEPS);
            out.push(Event { what: What::Reverted, at: self.p });
        }
        if manual.is_none() && self.manual_at < LINK && self.up[1] > 0.8 && self.speed() > 1.5 && revert.is_none_or(|r| r > 0.2) {
            self.manual_at = LONG_AGO;
            let way = if (self.p[0] * 7.0 + self.p[2] * 3.0).sin() > 0.0 { 1.0 } else { -1.0 };
            manual = Some((self.manual_as, Balance { x: 0.14 * way, v: 0.0, t: 0.0 }));
            out.push(Event { what: What::On(self.manual_as), at: self.p });
        }
        revert = revert.map(|r| r + DT).filter(|r| *r < 0.36);

        // Crouched, and popped when the button's let go.
        if pad.jump {
            self.wound = (self.wound + DT).min(WIND);
            self.crouch += (1.0 - self.crouch) * ease(DT, 0.06);
        } else if self.wound > 0.03 {
            return self.pop(l, pad, out);
        } else {
            self.wound = 0.0;
            self.crouch *= 1.0 - ease(DT, 0.1);
        }

        // The slope; then what he loses, the more of it past what he gets for himself.
        self.v = on(self.v, flat([0.0, -SLOPE, 0.0], self.up), DT);
        let speed = self.speed();
        let way = norm_or(self.v, self.nose);
        let level_ground = self.up[1] > 0.96;
        let most = CRUISE * lit;
        let mut now = speed;
        if pad.brake {
            now -= BRAKE * DT;
        } else if let Some((_, b)) = manual {
            now -= MANUAL_DRAG * (1.0 + 0.3 * b.t) * DT;
        } else if now > most {
            now = (now - if level_ground { DECAY * DT } else { 0.0 }).max(most);
        } else {
            now -= ROLL * DT;
        }
        self.v = mul(way, now.clamp(0.0, MOST));

        // A kick: his boot off the board, down for a while, and back, and the next not before he's had time to. Only on the flat, stood
        // up, and slower than a kick can make him. Nothing else he does speeds him up along the ground.
        let able = !pad.jump && !pad.brake && manual.is_none() && revert.is_none() && level_ground && since > 0.2;
        match &mut self.kick {
            Some(k) if able && k.t < k.long => {
                k.t += DT;
                if k.down() && speed < most {
                    let gives = KICK * (1.0 - 0.55 * speed / most);
                    self.v = on(self.v, if speed > 0.3 { way } else { self.nose }, gives / k.down * DT);
                }
            }
            _ if able && !pad.coast && speed < most - 0.3 => {
                self.kick = Some(Kick::at(speed, most));
                out.push(Event { what: What::Kick, at: self.p });
            }
            // Over, or interrupted: his boot's back on the board.
            _ => self.kick = None,
        }

        // Turned: the board comes round to the stick, and his speed goes the way the board does.
        self.lean += (pad.turn.clamp(-1.0, 1.0) - self.lean) * ease(DT, ANSWER);
        let rate = if pad.brake { TURN_HARD } else if pad.jump { TURN_LOW } else { TURN };
        // A little slower round at speed, and hardly at all when he's hardly going.
        let speed = self.speed();
        let rate = rate * (1.0 - 0.2 * (speed / 12.0).min(1.0)) * (speed / 1.5).min(1.0) * if manual.is_some() { 0.45 } else { 1.0 };
        let by = self.lean * rate * DT;
        if by != 0.0 {
            let scrub = if pad.jump { 0.0 } else { SCRUB };
            self.v = mul(turn(self.v, self.up, by), 1.0 - scrub * by.abs());
            self.nose = turn(self.nose, self.up, by);
        }
        // The board stays along the way he's going, whichever end's first.
        let way = norm_or(flat(self.v, self.up), self.nose);
        if speed > 0.5 {
            let side = if dot(way, self.nose) >= 0.0 { 1.0 } else { -1.0 };
            self.nose = norm_or(flat(lerp(self.nose, mul(way, side), ease(DT, 0.05)), self.up), mul(way, side));
        }

        // On two wheels: lost, if it goes.
        if let Some((trick, b)) = &mut manual {
            let up = b.go(pad.lean, 1.0);
            let (back, trick) = (b.x < 0.0, *trick);
            if !up {
                manual = None;
                if back == (trick == Trick::Manual) {
                    self.state = State::Ground { since, manual, revert };
                    return self.fall(Fell::Balance, out);
                }
                // The other way over, all four wheels are down again, and that's the end of it.
                since = 0.0;
            } else if self.speed() < 0.8 {
                manual = None;
                since = 0.0;
            }
        }
        self.state = State::Ground { since, manual, revert };
        self.roll(l, pad, out);
    }

    /// Put down from his two wheels onto all four.
    pub fn put_down(&mut self) {
        if let State::Ground { since, manual, .. } = &mut self.state
            && manual.take().is_some()
        {
            *since = 0.0;
        }
    }

    /// On over the ground by his speed, for a step: into what he meets, round what curves, off what ends.
    fn roll(&mut self, l: &Level, pad: &Pad, out: &mut Vec<Event>) {
        let speed = self.speed();
        if speed < 0.02 {
            return;
        }
        let way = mul(self.v, 1.0 / speed);
        // What's in front of him, a hand over the ground: a wall, or the foot of something too steep to ride up.
        let knee = on(self.p, self.up, 0.22);
        let far = speed * DT + 0.28;
        if let Some(h) = l.look(knee, on(knee, way, far)).filter(|h| dot(h.n, self.up) < 0.45) {
            return self.meet(&h, out);
        }
        if let Some(h) = l.barred(self.p, self.v) {
            self.beside(&h);
            return self.meet(&h, out);
        }
        let next = on(self.p, self.v, DT);
        let stick = 0.05 + speed * DT * 0.6;
        match l.under(next, self.up, 0.45, stick) {
            Some(h) if dot(h.n, self.up) > 0.75 => {
                // Round with it: as fast as he was, the way it goes now.
                let v = flat(self.v, h.n);
                self.v = mul(norm_or(v, way), speed);
                (self.p, self.up) = (h.at, h.n);
                self.nose = norm_or(flat(self.nose, h.n), norm_or(self.v, way));
            }
            _ => {
                // Along the very edge of something, with one side of him still over it: a little in from it, and on.
                let side = mul(cross(self.up, way), 0.1);
                if let Some(h) = [side, mul(side, -1.0)].into_iter().find_map(|d| l.under(add(next, d), self.up, 0.2, stick).filter(|h| dot(h.n, self.up) > 0.95)) {
                    (self.p, self.up) = (h.at, h.n);
                    self.v = mul(norm_or(flat(self.v, h.n), way), speed);
                    return;
                }
                // Nothing there any more: over a lip, or off an edge.
                self.p = next;
                self.leave(l, pad, out);
            }
        }
    }

    /// Off the ground with no pop: up out of a vert ramp, if that's where he was; or off the end of something.
    fn leave(&mut self, l: &Level, pad: &Pad, out: &mut Vec<Event>) {
        let vert = self.lip_near(l, 0.7);
        (self.from, self.top) = (self.p[1], self.p[1]);
        self.state = State::Air { since: 0.0, vert: None, spun: 0.0, spin: 0.0 };
        self.doing = None;
        match vert {
            Some(i) if pad.over && l.lips[i].over.is_none() => self.over_lip(l, i, out),
            Some(i) => self.up_vert(l, i, pad.over, out),
            None => self.drop_in(l, out),
        }
    }

    /// Off an edge with no pop: in over a ramp's lip, from its deck, if that's what it was; and down its face.
    fn drop_in(&mut self, l: &Level, out: &mut Vec<Event>) {
        let lip = l.lips.iter().find(|lip| {
            let d = sub(self.p, lip.a);
            (0.0..=lip.long()).contains(&dot(d, lip.way())) && d[1].abs() < 0.15 && (-0.1..0.45).contains(&dot(d, lip.inward)) && dot(self.v, lip.inward) > 0.3
        });
        let Some(lip) = lip else { return out.push(Event { what: What::Off, at: self.p }) };
        let (along, speed) = (dot(self.v, lip.way()), self.speed());
        let first = self.nose_first();
        self.v = add(mul(lip.way(), along), [0.0, -(speed * speed - along * along).max(4.0).sqrt(), 0.0]);
        self.p = on(self.p, lip.inward, 0.002 - dot(sub(self.p, lip.a), lip.inward));
        self.p[1] = lip.a[1] - 0.08;
        self.up = lip.inward;
        self.nose = mul(norm_or(self.v, [0.0, -1.0, 0.0]), if first { 1.0 } else { -1.0 });
        self.state = State::Ground { since: 0.2, manual: None, revert: None };
        out.push(Event { what: What::In, at: self.p });
    }

    /// The lip he's going up to on the face under it, if he is, and it's no more than `under` over him.
    pub(crate) fn lip_near(&self, l: &Level, under: f32) -> Option<usize> {
        if self.v[1] < 1.0 || self.up[1] > 0.6 {
            return None;
        }
        (0..l.lips.len()).find(|&i| {
            let lip = &l.lips[i];
            let d = sub(self.p, lip.a);
            let s = dot(d, lip.way());
            dot(self.up, lip.inward) > 0.75 && (-0.15..lip.long() + 0.15).contains(&s) && d[1] > -under && d[1] < 0.6 && (-0.6..1.2).contains(&dot(d, lip.inward))
        })
    }

    /// Up out of a vert ramp, in the plane of its face: what there was of his speed out of it or into it goes up. `over`: across to the
    /// one it's back to back with, if there is one, tipping over on the way so as to come down its face.
    fn up_vert(&mut self, l: &Level, i: usize, over: bool, out: &mut Vec<Event>) {
        let lip = &l.lips[i];
        let along = dot(self.v, lip.way());
        let up = (dot(self.v, self.v) - along * along).max(0.0).sqrt();
        self.v = add(mul(lip.way(), along), [0.0, up, 0.0]);
        let off = dot(sub(self.p, lip.a), lip.inward);
        self.p = on(self.p, lip.inward, 0.06 - off);
        self.up = lip.inward;
        self.nose = norm_or(flat(self.nose, self.up), UP);
        (self.from, self.top) = (lip.a[1], self.p[1]);
        self.carry = None;
        let mut to = i;
        if over && let Some(j) = lip.over {
            let far = l.lips[j];
            let away = -dot(sub(on(far.a, far.inward, 0.06), self.p), lip.inward);
            let hang = (up + (up * up + 2.0 * FALL_VERT * (self.p[1] - far.a[1]).max(0.0)).sqrt()) / FALL_VERT;
            self.v = on(self.v, lip.inward, -away / hang.max(0.1));
            self.carry = Some((norm_or(cross(lip.inward, UP), UP), PI / (hang * 0.92).max(0.1), PI));
            to = j;
        }
        self.state = State::Air { since: 0.0, vert: Some(to), spun: 0.0, spin: 0.0 };
        out.push(Event { what: if to == i { What::Vert } else { What::Over }, at: self.p });
    }

    /// Over a vert ramp's lip onto its deck, as he asked: a hop, with what he had.
    fn over_lip(&mut self, l: &Level, i: usize, out: &mut Vec<Event>) {
        let lip = &l.lips[i];
        let along = dot(self.v, lip.way());
        let up = self.v[1].min(4.5);
        self.p[1] = self.p[1].max(lip.a[1] + 0.02);
        self.v = add(add(mul(lip.way(), along), mul(lip.inward, -3.2)), [0.0, up, 0.0]);
        self.up = norm_or(lerp(UP, lip.inward, 0.5), UP);
        self.nose = norm_or(flat(mul(lip.inward, -1.0), self.up), UP);
        out.push(Event { what: What::Off, at: self.p });
    }

    /// Popped off the ground.
    fn pop(&mut self, l: &Level, pad: &Pad, out: &mut Vec<Event>) {
        let how = (self.wound / WIND).clamp(0.0, 1.0);
        let up = (POP.0 + (POP.1 - POP.0) * how) * if self.lit { LIT } else { 1.0 };
        (self.wound, self.crouch) = (0.0, 0.0);
        (self.from, self.top) = (self.p[1], self.p[1]);
        out.push(Event { what: What::Pop { how }, at: self.p });
        out.push(Event { what: What::Did(Trick::Ollie), at: self.p });
        // At a vert ramp's lip, or a little under it, it's the ramp's air, and higher for it: he's thrown up its face.
        if let Some(i) = self.lip_near(l, LIP_REACH) {
            self.v = mul(norm_or(self.v, UP), self.speed() + up * POP_VERT);
            let was = self.p;
            self.p[1] = self.p[1].max(l.lips[i].a[1]);
            self.slip = add(self.slip, sub(was, self.p));
            return self.up_vert(l, i, pad.over, out);
        }
        // Mostly straight up, and a little out of a slope: a bank throws him, but never sends him back the way he came.
        let out_of = norm_or(lerp(UP, self.up, 0.35), UP);
        self.v = add(self.v, mul(out_of, up));
        self.p = on(self.p, self.up, 0.02);
        self.state = State::Air { since: 0.0, vert: None, spun: 0.0, spin: pad.turn * SPIN.0 * 0.2 };
        self.doing = None;
    }

    /// Beside a rail he's up against, and not in it: at once, and what's seen of him a little after.
    fn beside(&mut self, h: &Hit) {
        self.slip = add(self.slip, sub(self.p, h.at));
        self.p = h.at;
    }

    /// Into something in front of him.
    fn meet(&mut self, h: &Hit, out: &mut Vec<Event>) {
        let into = -dot(self.v, h.n);
        if into <= 0.0 {
            return;
        }
        let speed = self.speed();
        let along = flat(flat(self.v, h.n), self.up);
        if into > SLAM && into > 0.8 * speed {
            self.v = on(mul(along, 0.5), h.n, into * 0.25);
            return self.fall(Fell::Wall, out);
        }
        out.push(Event { what: What::Bump, at: h.at });
        // Along it, if he came at it along it; back off it, the board swung round, if he didn't.
        let side = norm_or(along, self.nose);
        self.v = if into < 0.7 * speed { add(mul(side, speed * (1.0 - 0.35 * into / speed)), mul(h.n, 0.4)) } else { add(mul(h.n, into * 0.35), mul(along, 0.6)) };
        self.v = flat(self.v, self.up);
        let way = norm_or(self.v, self.nose);
        self.nose = if dot(way, self.nose) > -0.3 { way } else { mul(way, -1.0) };
        self.lean = 0.0;
        self.put_down();
    }

    // --- In the air -------------------------------------------------------------------------------------------------------------

    fn air(&mut self, l: &Level, pad: &Pad, out: &mut Vec<Event>) {
        let State::Air { mut since, vert, mut spun, mut spin } = self.state else { return };
        since += DT;
        self.v[1] -= if vert.is_some() { FALL_VERT } else { FALL } * DT;
        let most = SPIN.0 + (SPIN.1 - SPIN.0) * (since / SPIN_LONG).min(1.0);
        spin += (pad.turn.clamp(-1.0, 1.0) * most - spin) * ease(DT, SPIN_UP);
        spun += spin * DT;
        self.nose = turn(self.nose, self.up, spin * DT);
        self.crouch *= 1.0 - ease(DT, 0.1);

        // A trick, if he's not in one: and not in the first instant, when the board's still on its way up with him.
        if let Some(d) = &mut self.doing {
            d.t += DT;
            if d.trick.sort() == Sort::Grab && d.off.is_none() && !pad.hold && d.t > d.trick.takes() - LET_GO {
                d.off = Some(d.t);
            }
            if d.over() {
                self.doing = None;
            }
        }
        if self.doing.is_none()
            && let Some(t) = pad.trick.filter(|t| matches!(t.sort(), Sort::Flip | Sort::Grab))
            && since > 0.04
        {
            self.doing = Some(Doing { trick: t, t: 0.0, off: None });
            out.push(Event { what: What::Did(t), at: self.p });
        }
        self.state = State::Air { since, vert, spun, spin };

        let next = on(self.p, self.v, DT);
        if self.grind_at < 0.1 && since > 0.06 && self.doing.is_none_or(|d| d.lands()) && self.take_edge(l, next, out) {
            return;
        }
        if let Some(i) = vert {
            return self.vert_air(l, i, next, since, spun, out);
        }
        // A rail he's not over: it stops him as the side of anything does.
        if let Some(h) = l.barred(self.p, self.v) {
            self.beside(&h);
            let into = -dot(self.v, h.n);
            if into > 0.0 {
                self.v = on(self.v, h.n, into * 1.25);
                if into > SLAM {
                    return self.fall(Fell::Wall, out);
                }
                out.push(Event { what: What::Bump, at: h.at });
            }
            return;
        }
        // Upright again, slowly, whatever he left; and round to what he's about to come down on, as he nears it.
        let ahead = l.look(self.p, on(self.p, self.v, 0.25));
        self.tip_to(ahead.filter(|h| h.n[1] > 0.3).map_or(UP, |h| h.n), 0.13);
        match l.look(on(self.p, UP, 0.03), next) {
            Some(h) if h.n[1] > 0.25 || dot(h.n, self.up) > 0.6 => self.land(&h, since, spun, out),
            Some(h) => {
                // The side of something, in the air: he's stopped by it, and drops; or, fast, he's had it.
                let into = -dot(self.v, h.n);
                if into > SLAM {
                    self.v = on(self.v, h.n, into * 1.25);
                    return self.fall(Fell::Wall, out);
                }
                self.v = on(self.v, h.n, into * 1.1);
                self.p = on(h.at, h.n, 0.05);
                out.push(Event { what: What::Bump, at: h.at });
            }
            None => self.p = next,
        }
        self.top = self.top.max(self.p[1]);
        if self.p[1] < -3.0 {
            self.p[1] = 0.0;
            self.fall(Fell::Hard, out);
        }
    }

    /// The way up for him come round toward `to`, over about `tau` seconds, and his board with it.
    fn tip_to(&mut self, to: V3, tau: f32) {
        let up = norm_or(lerp(self.up, to, ease(DT, tau)), UP);
        let axis = cross(self.up, up);
        let s = len(axis);
        if s > 1e-6 {
            self.nose = turn(self.nose, mul(axis, 1.0 / s), s.min(1.0).asin());
        }
        self.up = up;
        self.nose = norm_or(flat(self.nose, up), flat_way(self.v));
    }

    /// Over a vert ramp: up and down in the plane of its face, till he's back at its lip.
    fn vert_air(&mut self, l: &Level, i: usize, next: V3, since: f32, spun: f32, out: &mut Vec<Event>) {
        let lip = l.lips[i];
        let State::Air { spin, .. } = self.state else { return };
        // Out past its end, with something else there: an air like any other from here, and he meets it as he would in one.
        if !(0.0..=lip.long()).contains(&dot(sub(next, lip.a), lip.way())) && l.look(self.p, next).is_some() {
            (self.state, self.carry) = (State::Air { since, vert: None, spun, spin: 0.0 }, None);
            return;
        }
        self.p = next;
        self.top = self.top.max(self.p[1]);
        if let Some((axis, rate, left)) = self.carry {
            let by = (rate * DT).min(left);
            (self.up, self.nose) = (turn(self.up, axis, by), turn(self.nose, axis, by));
            self.carry = (left > by).then_some((axis, rate, left - by));
        }
        let s = dot(sub(self.p, lip.a), lip.way());
        if self.v[1] > 0.0 || self.p[1] > lip.a[1] {
            // Past the ramp's end: along round its corner onto the next lip, if there's one.
            if !(0.0..=lip.long()).contains(&s)
                && let Some(j) = (0..l.lips.len()).find(|&j| {
                    let o = &l.lips[j];
                    let d = sub(self.p, o.a);
                    j != i && (-0.05..o.long() + 0.05).contains(&dot(d, o.way())) && (o.a[1] - lip.a[1]).abs() < 0.2 && dot(d, o.inward).abs() < 0.5 && dot(o.inward, lip.inward) > 0.5
                })
            {
                let o = l.lips[j];
                let along = dot(self.v, lip.way());
                let way = if dot(o.way(), lip.way()) > 0.0 { o.way() } else { mul(o.way(), -1.0) };
                self.v = add(mul(way, along), [0.0, self.v[1], 0.0]);
                self.p = on(self.p, o.inward, 0.06 - dot(sub(self.p, o.a), o.inward));
                // Turned with the corner.
                let by = near(crate::level::heading(o.inward) - crate::level::heading(lip.inward));
                (self.up, self.nose) = (o.inward, turn(self.nose, UP, by));
                self.state = State::Air { since, vert: Some(j), spun, spin };
            }
            return;
        }
        // Back at the lip: onto the face under it.
        let from = on(self.p, lip.inward, 0.5);
        match l.look(from, on(self.p, lip.inward, -0.6)).filter(|_| (-0.2..=lip.long() + 0.2).contains(&s)) {
            Some(h) if dot(h.n, lip.inward) > 0.5 => {
                (self.up, self.carry) = (lip.inward, None);
                self.from_vert = 0.0;
                self.land(&h, since, spun, out);
            }
            // Off its end: an air like any other from here.
            _ => (self.state, self.carry) = (State::Air { since, vert: None, spun, spin: 0.0 }, None),
        }
    }

    /// Down on something: on his wheels, if the board's under him and in line with the way he's going; if not, down.
    fn land(&mut self, h: &Hit, since: f32, spun: f32, out: &mut Vec<Event>) {
        let hard = -dot(self.v, h.n);
        let speed_in = len(self.v);
        let along = flat(self.v, h.n);
        self.p = h.at;
        let turning = self.doing.is_some_and(|d| !d.lands());
        let nose = norm_or(flat(self.nose, h.n), flat_way(self.v));
        let way = norm_or(along, nose);
        let off = dot(nose, way).clamp(-1.0, 1.0).acos();
        let off = off.min(PI - off);
        (self.up, self.nose) = (h.n, nose);
        if turning {
            self.v = along;
            return self.fall(Fell::Turning, out);
        }
        if hard > HARD && h.n[1] > 0.9 {
            self.v = along;
            return self.fall(Fell::Hard, out);
        }
        if off > ROUGH && len(along) > 1.0 {
            self.v = along;
            return self.fall(Fell::Crooked, out);
        }
        // Down a slope, most of the drop's kept; onto the flat, what he had along it. A crooked one costs him.
        let keep = if h.n[1] < 0.95 { (speed_in * speed_in - hard * hard * 0.4).max(0.0).sqrt().max(len(along)) } else { len(along) };
        self.v = mul(way, (keep * if off > CLEAN { 0.75 } else { 1.0 }).min(MOST));
        self.nose = if dot(nose, way) >= 0.0 { way } else { mul(way, -1.0) };
        let high = (self.top - self.from).max(0.0);
        self.doing = None;
        (self.lean, self.wound, self.kick) = (0.0, 0.0, None);
        self.state = State::Ground { since: 0.0, manual: None, revert: None };
        out.push(Event { what: What::Landed { spun, off, hang: since, high, hard }, at: self.p });
    }

    // --- On an edge ---------------------------------------------------------------------------------------------------------------

    /// Onto an edge, if there's one to take him where he's going this step.
    fn take_edge(&mut self, l: &Level, next: V3, out: &mut Vec<Event>) -> bool {
        let way = flat_way(self.v);
        let fast = len(flat(self.v, UP));
        let vert = matches!(self.state, State::Air { vert: Some(_), .. });
        let mut best: Option<(f32, usize, f32)> = None;
        for (i, r) in l.rails.iter().enumerate() {
            if (self.left.0 == i && self.left.1 < 0.3) || r.a[1].min(r.b[1]) > next[1] + CATCH_UNDER || r.a[1].max(r.b[1]) < next[1] - CATCH_OVER {
                continue;
            }
            let (s, _) = r.nearest(next);
            let d = sub(next, r.at(s));
            if !(-CATCH_UNDER..CATCH_OVER).contains(&d[1]) || d[0].hypot(d[2]) > CATCH || (self.v[1] > if vert { -0.5 } else { 2.0 }) {
                continue;
            }
            // Not one he's going straight across, nor the last inch of one.
            let along = dot(way, flat_way(r.way()));
            let left = if along >= 0.0 { r.long() - s } else { s };
            if (along.abs() < 0.25 && !vert) || (left < 0.5 && r.on[usize::from(along < 0.0)].is_none()) {
                continue;
            }
            let far = d[0].hypot(d[2]) + d[1].abs() * 0.7;
            if best.is_none_or(|b| far < b.0) {
                best = Some((far, i, s));
            }
        }
        let Some((_, i, s)) = best else { return false };
        let r = &l.rails[i];
        let to = r.at(s);
        // Straight down onto a coping, he stands on it.
        if vert
            && r.of == Of::Coping
            && fast < 2.2
            && let State::Air { vert: Some(lip), .. } = self.state
        {
            self.slip = add(self.slip, sub(self.p, to));
            (self.p, self.v, self.doing, self.grind_at) = (to, [0.0; 3], None, LONG_AGO);
            self.grind_as = None;
            // Stood up on it, the board along it.
            let way = l.lips[lip].way();
            self.up = norm_or(lerp(UP, l.lips[lip].inward, 0.12), UP);
            self.nose = norm_or(flat(if dot(self.nose, way) >= 0.0 { way } else { mul(way, -1.0) }, self.up), way);
            self.state = State::Lip { lip, trick: Trick::Stall, balance: Balance { x: 0.1, v: 0.0, t: 0.0 } };
            out.push(Event { what: What::On(Trick::Stall), at: to });
            return true;
        }
        let along = dot(way, flat_way(r.way()));
        let dir = if along.abs() > 0.05 { along.signum() } else { 1.0 };
        // Across the edge on the deck, or along it on the trucks: as he asked, or as the board is to it.
        let across = dot(norm_or(flat(self.nose, UP), way), flat_way(r.way())).abs() < 0.6;
        let trick = self.grind_as.take().unwrap_or(if across { Trick::Boardslide } else { Trick::FiftyFifty });
        // What he had along it, and some of what he had across; or of what he came down with, if that's hardly anything.
        let v = (fast * (0.55 + 0.45 * along.abs())).max(GRIND_LEAST.min(len(self.v)));
        self.slip = add(self.slip, sub(self.p, to));
        self.p = to;
        self.v = mul(r.way(), v * dir);
        self.up = UP;
        self.nose = if dot(self.nose, self.v) >= 0.0 { norm_or(self.v, way) } else { mul(norm_or(self.v, way), -1.0) };
        (self.doing, self.grind_at) = (None, LONG_AGO);
        let set = 0.1 + 0.2 * (1.0 - along.abs());
        let side = if dot(cross(way, r.way()), UP) >= 0.0 { 1.0 } else { -1.0 };
        self.state = State::Grind { rail: i, s, v: v * dir, trick, balance: Balance { x: set * side, v: 0.0, t: 0.0 } };
        out.push(Event { what: What::On(trick), at: self.p });
        true
    }

    fn grind(&mut self, l: &Level, pad: &Pad, out: &mut Vec<Event>) {
        let State::Grind { mut rail, mut s, mut v, trick, mut balance } = self.state else { return };
        let r = l.rails[rail];
        let way = r.way();
        // Down a handrail he speeds up; and however slow he gets along one, he never quite stops.
        let least = (GRIND_LEAST * 0.7).min(v.abs());
        v += (-SLOPE * 0.7 * way[1] - GRIND_DRAG * v.signum()) * DT;
        if v.abs() < least {
            v = least * v.signum();
        }
        s += v * DT;
        self.v = mul(way, v);
        self.crouch += (if pad.jump { 1.0 } else { 0.35 } - self.crouch) * ease(DT, 0.08);
        if pad.jump {
            self.wound = (self.wound + DT).min(WIND);
        } else if self.wound > 0.03 {
            // Off it, up, and to the side he's leaning.
            let how = (self.wound / WIND).clamp(0.0, 1.0);
            let up = (POP.0 + (POP.1 - POP.0) * how) * POP_GRIND;
            self.p = r.at(s.clamp(0.0, r.long()));
            let side = turn(flat_way(self.v), UP, FRAC_PI_2 * pad.turn.signum());
            self.v = add(add(self.v, [0.0, up, 0.0]), mul(side, HOP_OFF * pad.turn.abs().min(1.0)));
            out.push(Event { what: What::OffEdge, at: self.p });
            out.push(Event { what: What::Pop { how }, at: self.p });
            return self.off_edge(rail);
        }
        if s < 0.0 || s > r.long() {
            let k = usize::from(s < 0.0);
            let over = if s < 0.0 { -s } else { s - r.long() };
            let Some(j) = r.on[k] else {
                // Off its end: a hop, so that he comes off it and not down it.
                self.p = r.at(s);
                self.v[1] += 1.6;
                out.push(Event { what: What::OffEdge, at: self.p });
                return self.off_edge(rail);
            };
            let n = l.rails[j];
            let end = if k == 0 { r.b } else { r.a };
            let forward = len(sub(n.a, end)) < len(sub(n.b, end));
            (rail, s) = (j, if forward { over } else { n.long() - over });
            v = if forward { v.abs() } else { -v.abs() };
            self.v = mul(n.way(), v);
        }
        let r = l.rails[rail];
        self.p = r.at(s);
        let to = norm_or(self.v, self.nose);
        self.nose = if dot(self.nose, to) >= 0.0 { to } else { mul(to, -1.0) };
        if !balance.go(pad.lean, 1.0) {
            // Over: down on whichever side it went.
            let side = turn(flat_way(self.v), UP, FRAC_PI_2 * balance.x.signum());
            self.v = add(mul(self.v, 0.7), mul(side, 1.2));
            self.p = on(self.p, side, 0.25);
            out.push(Event { what: What::OffEdge, at: self.p });
            return self.fall(Fell::Balance, out);
        }
        self.state = State::Grind { rail, s, v, trick, balance };
    }

    fn off_edge(&mut self, rail: usize) {
        self.left = (rail, 0.0);
        (self.wound, self.crouch) = (0.0, 0.0);
        (self.from, self.top) = (self.p[1], self.p[1]);
        self.doing = None;
        self.state = State::Air { since: 0.0, vert: None, spun: 0.0, spin: 0.0 };
    }

    /// Stood on a coping, till he drops back in.
    fn lip(&mut self, l: &Level, pad: &Pad, out: &mut Vec<Event>) {
        let State::Lip { lip, trick, mut balance } = self.state else { return };
        let there = l.lips[lip];
        if !balance.go(pad.lean, 1.25) {
            self.v = mul(there.inward, 1.0);
            self.p = on(self.p, there.inward, 0.1);
            out.push(Event { what: What::OffEdge, at: self.p });
            return self.fall(Fell::Balance, out);
        }
        self.state = State::Lip { lip, trick, balance };
        if !pad.grind && balance.t > 0.3 {
            // Back in, nose first.
            out.push(Event { what: What::OffEdge, at: self.p });
            (self.v, self.up, self.nose) = ([0.0, -1.5, 0.0], there.inward, [0.0, -1.0, 0.0]);
            self.p = on(self.p, there.inward, 0.06);
            (self.from, self.top) = (there.a[1], there.a[1]);
            self.state = State::Air { since: 0.0, vert: Some(lip), spun: 0.0, spin: 0.0 };
        }
    }

    // --- Down -----------------------------------------------------------------------------------------------------------------------

    /// Down he goes.
    pub fn fall(&mut self, why: Fell, out: &mut Vec<Event>) {
        (self.doing, self.carry) = (None, None);
        (self.wound, self.crouch, self.lean, self.kick) = (0.0, 0.0, 0.0, None);
        // His board, and he on it, along the way he was going, whichever end's first.
        let way = flat(self.v, self.up);
        if len(way) > 1.0 {
            self.nose = mul(norm_or(way, self.nose), if dot(way, self.nose) >= 0.0 { 1.0 } else { -1.0 });
        }
        self.state = State::Down { since: 0.0, why };
        out.push(Event { what: What::Fell(why), at: self.p });
    }

    fn down(&mut self, l: &Level, out: &mut Vec<Event>) {
        let State::Down { since, why } = self.state else { return };
        let since = since + DT;
        self.state = State::Down { since, why };
        // Sliding and slowing, down whatever he's on; or falling, if he was in the air.
        self.v[1] -= FALL * DT;
        if let Some(h) = l.barred(self.p, self.v) {
            self.beside(&h);
            self.v = on(self.v, h.n, -dot(self.v, h.n).min(0.0) * 1.3);
        }
        let next = on(self.p, self.v, DT);
        if let Some(h) = l.look(on(self.p, self.up, 0.25), on(next, UP, -0.02)) {
            let into = dot(self.v, h.n).min(0.0);
            self.v = on(self.v, h.n, -into * if into < -4.0 { 1.2 } else { 1.0 });
            self.p = on(h.at, h.n, 0.004);
            self.up = norm_or(lerp(self.up, h.n, ease(DT, 0.08)), UP);
            let speed = len(self.v);
            self.v = mul(self.v, ((speed - 7.5 * DT) / speed.max(1e-3)).max(0.0));
        } else {
            self.p = next;
        }
        self.nose = norm_or(flat(self.nose, self.up), flat_way(self.v));
        if since > DOWN + UP_AGAIN {
            // Up, where he stopped; on his board again.
            let h = l.under(self.p, UP, 1.5, 3.0);
            (self.p, self.up) = h.map_or((self.p, UP), |h| (h.at, h.n));
            self.v = [0.0; 3];
            self.nose = norm_or(flat(self.nose, self.up), [1.0, 0.0, 0.0]);
            self.state = State::Ground { since: 0.0, manual: None, revert: None };
            out.push(Event { what: What::Up, at: self.p });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level::{Kind, Outline, Piece, QUARTER};

    fn lot() -> Level {
        let mut l = Level::new([-60.0, 60.0, -40.0, 40.0]);
        l.put(Piece::wide("quarter", Kind::Ramp, [20.0, 0.0, 0.0], 0.0, Outline::quarter(3.0, QUARTER, 0.4, 2.0), 8.0));
        l.put(Piece::wide("bank", Kind::Ramp, [-12.0, 0.0, 0.0], 0.0, Outline::banks(2.5, 2.0, 2.5, 1.0), 2.0));
        l.rail("rail", [-8.0, 0.5, 20.0], [4.0, 0.5, 20.0]);
        l.done()
    }

    fn open() -> Level {
        Level::new([-500.0, 500.0, -10.0, 10.0]).done()
    }

    fn run(l: &Level, s: &mut Skater, secs: f32, pad: impl Fn(f32, &Skater) -> Pad) -> Vec<(f32, What)> {
        let mut all = Vec::new();
        for k in 0..(secs / DT) as usize {
            let t = k as f32 * DT;
            let mut out = Vec::new();
            let p = pad(t, s);
            s.step(l, &p, &mut out);
            all.extend(out.into_iter().map(|e| (t, e.what)));
        }
        all
    }

    fn landed(said: &[(f32, What)]) -> (f32, f32, f32, f32) {
        match said.iter().find(|(_, w)| matches!(w, What::Landed { .. })) {
            Some((_, What::Landed { spun, off, hang, high, .. })) => (*spun, *off, *hang, *high),
            _ => panic!("never came down: {said:?}"),
        }
    }

    /// He kicks up to cruising speed, a kick at a time, in a few seconds, and no faster; crouched or coasting, he slows slowly. And all
    /// he gets on the flat he gets from a boot that's on the ground.
    #[test]
    fn he_gets_his_speed_from_his_foot() {
        let l = open();
        let mut s = Skater::new([-400.0, 0.0, 0.0], 0.0);
        let (mut kicks, mut out) = (0, Vec::new());
        for k in 0..(7.0 / DT) as usize {
            let (was, pad) = (s.speed(), Pad { jump: (k / 60) % 5 == 4, ..Pad::default() });
            out.clear();
            s.step(&l, &pad, &mut out);
            s.wound = 0.0;
            kicks += out.iter().filter(|e| e.what == What::Kick).count();
            assert!(s.speed() <= was + 1e-5 || s.kick.is_some_and(|k| k.down()), "{was} to {} with no boot down: {:?}", s.speed(), s.kick);
        }
        assert!((6..=12).contains(&kicks), "{kicks} kicks");
        run(&l, &mut s, 3.0, |_, _| Pad::default());
        assert!((CRUISE - 1.2..CRUISE + 0.3).contains(&s.speed()), "{}", s.speed());
        let was = s.speed();
        run(&l, &mut s, 3.0, |_, _| Pad { jump: true, ..Pad::default() });
        assert!((was - 2.0..was).contains(&s.speed()), "{} crouched, from {was}", s.speed());
        s.wound = 0.0;
        run(&l, &mut s, 3.0, |_, _| Pad { coast: true, ..Pad::default() });
        assert!((was - 3.6..was - 1.0).contains(&s.speed()), "{} after coasting, from {was}", s.speed());
    }

    /// A rail's in his way, rolling or in the air, whichever way he comes at it and however fast: he's never on the other side of it
    /// with it between his board and his head; but over it he can jump.
    #[test]
    fn he_doesnt_go_through_a_rail() {
        let l = lot();
        let side = |p: V3| p[2] - 20.0;
        for k in 0..160 {
            // From one side of it, toward somewhere on it, at every slant; every other time with a hop too low to get him over.
            let (to, slant, fast) = (-7.0 + (k % 11) as f32, 0.15 + (k % 16) as f32 * 0.18, 3.0 + (k % 7) as f32 * 2.2);
            let h = -slant;
            let d = crate::level::way(h);
            let from = if d[2] > 0.0 { -1.0 } else { 1.0 };
            let back = 4.0 / d[2].abs().max(0.14);
            let mut s = Skater::new([to - d[0] * back, 0.0, 20.0 - d[2] * back], h);
            s.v = mul(d, fast);
            let (mut was, mut out) = (s.p, Vec::new());
            assert!(side(was) * from > 0.0);
            for i in 0..(6.0 / DT) as usize {
                s.step(&l, &Pad { jump: k % 2 == 0 && i % 40 < 8, coast: true, ..Pad::default() }, &mut out);
                let on_it = (-7.9..3.9).contains(&s.p[0]);
                assert!(side(was) * side(s.p) > 0.0 || !on_it || !(0.2..1.5).contains(&(0.5 - s.p[1])), "{k}: through it at {:?}, going {:?}", s.p, s.v);
                was = s.p;
            }
        }
        // A whole pop takes him over.
        let mut s = Skater::new([-2.0, 0.0, 14.0], crate::level::heading([0.0, 0.0, 1.0]));
        s.v = [0.0, 0.0, 9.0];
        let said = run(&l, &mut s, 2.0, |t, _| Pad { jump: (0.0..0.42).contains(&t), coast: true, ..Pad::default() });
        assert!(s.p[2] > 21.0 && !said.iter().any(|(_, w)| matches!(w, What::Bump | What::Fell(_))), "{:?}: {said:?}", s.p);
    }

    /// A pop's as high as it's wound up, and comes down rolling as fast as it left.
    #[test]
    fn he_pops_and_lands() {
        let l = open();
        for (wind, least, most) in [(0.06, 0.6, 0.8), (0.6, 1.2, 1.5)] {
            let mut s = Skater::new([0.0; 3], 0.0);
            s.v = [8.0, 0.0, 0.0];
            let said = run(&l, &mut s, 2.0, |t, _| Pad { jump: t < wind, coast: true, ..Pad::default() });
            let (spun, _, hang, high) = landed(&said);
            assert!((least..most).contains(&high) && hang < 1.0 && spun == 0.0, "{high} m, {hang} s");
            assert!(s.speed() > 7.0);
        }
    }

    /// Up a vert ramp he goes up over its lip, and comes back down into it, and rolls back out of it; turned half round, nose first.
    #[test]
    fn vert_gives_him_back() {
        let l = lot();
        let mut s = Skater::new([5.0, 0.0, 0.0], 0.0);
        s.v = [11.4, 0.0, 0.8];
        let said = run(&l, &mut s, 5.5, |t, s| {
            let turn = if matches!(s.state, State::Air { vert: Some(_), spun, .. } if spun < 2.5) { 1.0 } else { 0.0 };
            Pad { turn, jump: s.rolling() && s.v[0] > 0.0 && s.p[1] < 2.6 && t > 0.5, coast: true, ..Pad::default() }
        });
        let (spun, off, hang, high) = landed(&said);
        assert!(said.iter().any(|(_, w)| *w == What::Vert), "{said:?}");
        assert!((2.5..7.0).contains(&high) && hang > 1.2, "{high} m over the lip, {hang} s");
        assert!((spun / PI).round() == 1.0 && off < CLEAN, "{spun} round, {off} off");
        assert!(s.v[0] < -8.0 && s.p[1] < 0.1, "back out of it: {:?}", (s.p, s.v));
        assert!(s.nose_first());
    }

    /// Up a vert ramp without turning, he comes back down tail first, and that's a landing too; and then a revert puts his nose first.
    #[test]
    fn vert_unturned_is_fakie_and_a_revert_turns_him() {
        let l = lot();
        for revert in [false, true] {
            let mut s = Skater::new([5.0, 0.0, 0.0], 0.0);
            s.v = [11.0, 0.0, 0.0];
            let said = run(&l, &mut s, 4.5, |_, s| Pad { coast: true, revert: revert && s.in_air() && s.v[1] < -3.0, ..Pad::default() });
            assert!(!said.iter().any(|(_, w)| matches!(w, What::Fell(_))), "{said:?}");
            assert_eq!(said.iter().any(|(_, w)| *w == What::Reverted), revert, "{said:?}");
            assert!(s.nose_first() == revert && s.v[0] < -5.0);
        }
    }

    /// Over a spine he carries across it and comes down the other side of it, nose first, without a turn.
    #[test]
    fn he_carries_over_a_spine() {
        let mut l = Level::new([-60.0, 60.0, -40.0, 40.0]);
        l.put(Piece::wide("spine", Kind::Ramp, [0.0; 3], 0.0, Outline::spine(1.9, 1.4, 0.0, 0.5), 6.0));
        let l = l.done();
        let mut s = Skater::new([-5.0, 0.0, 0.0], 0.0);
        s.v = [10.0, 0.0, 0.5];
        let said = run(&l, &mut s, 4.0, |_, s| Pad { jump: s.rolling() && s.p[1] < 1.2 && s.p[0] < 1.8, over: true, coast: true, ..Pad::default() });
        assert!(said.iter().any(|(_, w)| *w == What::Over) && !said.iter().any(|(_, w)| matches!(w, What::Fell(_))), "{said:?}");
        assert!(s.p[0] > 6.0 && s.v[0] > 6.0 && s.nose_first(), "{:?}", (s.p, s.v));
    }

    /// An edge takes him if he asks, as he comes down by it, and lets him off at its end; not if he doesn't.
    #[test]
    fn an_edge_takes_him_if_he_asks() {
        let l = lot();
        for ask in [true, false] {
            let mut s = Skater::new([-16.0, 0.0, 20.3], 0.0);
            s.v = [8.0, 0.0, 0.0];
            let said = run(&l, &mut s, 3.5, |t, s| Pad { jump: t < 0.45, grind: ask && s.in_air(), lean: s.balance().map_or(0.0, |(_, b)| b.x * 2.0 + b.v * 0.8), coast: true, ..Pad::default() });
            assert_eq!(said.iter().any(|(_, w)| matches!(w, What::On(_))), ask, "{said:?}");
            landed(&said);
            assert!(!said.iter().any(|(_, w)| matches!(w, What::Fell(_))), "{said:?}");
        }
    }

    /// A flip that isn't round yet when he comes down is a fall, and he's up again after it, in about two seconds.
    #[test]
    fn too_late_a_flip_is_a_fall() {
        let l = lot();
        let mut s = Skater::new([-50.0, 0.0, 10.0], 0.0);
        s.v = [8.0, 0.0, 0.0];
        let said = run(&l, &mut s, 5.0, |t, s| Pad { jump: t < 0.5, trick: matches!(s.state, State::Air { since, .. } if since > 0.6).then_some(Trick::Kickflip), ..Pad::default() });
        let fell = said.iter().find(|(_, w)| *w == What::Fell(Fell::Turning)).unwrap_or_else(|| panic!("{said:?}")).0;
        let up = said.iter().find(|(_, w)| *w == What::Up).unwrap_or_else(|| panic!("{said:?}")).0;
        assert!((1.5..2.6).contains(&(up - fell)) && s.rolling());
    }

    /// Left alone, a balance goes over; with a thumb on it, it stays up a good while.
    #[test]
    fn a_balance_wants_a_thumb() {
        let mut alone = Balance { x: 0.1, ..Balance::default() };
        let mut t = 0.0;
        while alone.go(0.0, 1.0) {
            t += DT;
        }
        assert!((0.5..3.0).contains(&t), "{t} s alone");
        let mut held = Balance { x: 0.1, ..Balance::default() };
        assert!((0..(12.0 / DT) as usize).all(|_| {
            let lean = held.x * 2.2 + held.v * 0.9;
            held.go(lean, 1.0)
        }));
    }

    /// Over a bank, off its far end and into walls at every angle, nothing gets under the ground or out of hand.
    #[test]
    fn nothing_gets_out_of_hand() {
        let l = lot();
        for k in 0..240 {
            let h = k as f32 / 240.0 * std::f32::consts::TAU;
            let mut s = Skater::new([(k % 13) as f32 * 2.0 - 8.0, 0.0, (k % 7) as f32 * 2.0 - 6.0], h);
            s.p[1] = l.high_at(s.p[0], s.p[2]);
            s.v = mul(crate::level::way(h), 9.0);
            let mut out = Vec::new();
            for i in 0..(8.0 / DT) as usize {
                let t = i as f32 * DT;
                let pad = Pad { turn: (t * 1.3 + h).sin(), jump: (t * 0.7 + h).fract() < 0.5, grind: k % 2 == 0, over: k % 5 == 0, trick: (k % 3 == 0).then_some(Trick::Kickflip), ..Pad::default() };
                s.step(&l, &pad, &mut out);
                let (deep, ..) = l.apart(s.p);
                assert!(deep > -0.12, "{k} at {t}: {deep} under, {s:?}");
                assert!(s.speed() < 30.0, "{k} at {t}: {} m/s", s.speed());
            }
        }
    }
}
