//! Who's holding the pad: somebody who's played a lot, and presses the same buttons anybody could.
//!
//! There's no path anywhere in here. He looks round from where he is at what's in reach (`look_round`), tries each of the likeliest
//! in his head by skating it out (`play`: the very same physics, ahead of time), and goes for the one that looks best: worth doing,
//! soon, not what he's just done, and with something after it. How he gets there is worked out as he goes, from where he is, by
//! thumb (`Hands::press`): the stick's tapped one way or the other, never eased; he crouches, and lets go when he thinks it's time.
//! His timing's a little off each time (`Shake`), so he misses things, catches them late, and falls; he sees that it's going wrong
//! when it is, and does something else.
//!
//! While he's up he's already choosing what's next, so that he can land into it: a manual across the flat, a revert out of a ramp,
//! and the combo goes on.

use std::f32::consts::PI;
use std::{collections::VecDeque, sync::Arc};

use crate::body::{Balance, DT, Event, Fell, LET_GO, Pad, Skater, State, What, feel, kicked};
use crate::foot::{Ground, Lie};
use crate::level::{Kind, Level, Of, level as flat_way, way};
use crate::luck::Luck;
use crate::math::{UP, V3, add, cross, dot, flat, len, mul, norm_or, on, sub};
use crate::park::{inside, plan};
use crate::score::Score;
use crate::tricks::{Sort, Trick};

/// How he skates: what he likes, and how good he is at it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Style {
    /// How good, 0 to 1: his timing, his balance.
    pub skill: f32,
    /// How near the edge of what he can do he goes: 0 to 1.
    pub bold: f32,
    /// What he's drawn to: ramps, edges, manuals, flips on the flat.
    pub vert: f32,
    pub edge: f32,
    pub manual: f32,
    pub flat: f32,
    /// What he does most.
    pub best: [Trick; 4],
}

impl Style {
    pub const ALL_ROUND: Style = Style { skill: 0.85, bold: 0.6, vert: 1.0, edge: 1.0, manual: 1.0, flat: 1.0, best: [Trick::Kickflip, Trick::Indy, Trick::TreFlip, Trick::Method] };
}

// --- What he's going for --------------------------------------------------------------------------------------------------------

/// What he'll do when he gets there.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Take {
    /// Onto an edge, like so.
    Edge { rail: u16, trick: Trick },
    /// Up out of a vert ramp and back in; over into the one behind it; or up to stand on its coping.
    Lip { lip: u16 },
    Over { lip: u16 },
    Stall { lip: u16 },
    /// Onto a low block's top, on two wheels.
    Top { high: f32 },
    /// Off something: a bank's top, a flight of stairs.
    Off,
    /// Here and now.
    Here,
    /// Just there.
    Go,
}

/// How far from anything where he's making for, when it's only somewhere open: at what height that's looked at, and how far.
const CLEAR_UP: f32 = 1.3;
const CLEAR: f32 = 1.2;

/// How far before the edge of a deck that ends in a drop he pops off it, a gap's far side as high as it (`Take::Off`).
const EDGE_EARLY: f32 = 0.5;

/// Something to go for: what, where, and the way he should be going as he gets there.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Aim {
    pub take: Take,
    pub at: V3,
    pub way: V3,
    /// What it's called, so that he knows what he's done lately.
    pub name: &'static str,
}

/// What he does in the air: how many half turns (which way, by its sign), and which tricks, one after another.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Air {
    pub halves: i32,
    pub tricks: [Option<Trick>; 3],
}

/// What he does as he lands: carries on, on two wheels; swings round; both.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Link {
    pub manual: Option<Trick>,
    pub revert: bool,
}

/// How far off his thumbs are this time: how late he lets go, in seconds; how far round he stops short or goes past, in radians; and
/// how little room he thinks he needs for another trick.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Shake {
    late: f32,
    round: f32,
    greed: f32,
    /// How much later than he should he leans against his balance going: mostly not at all.
    numb: f32,
}

/// What he's in the middle of doing, and how far he's got with it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Hands {
    pub aim: Aim,
    pub air: Air,
    pub link: Link,
    /// How long a crouch he takes before he pops.
    wind: f32,
    /// On an edge: how far before its end he pops off it (nothing: he rides it out), and which way.
    off: Option<f32>,
    aside: f32,
    /// How long he's been at it; whether he's left the ground for it; and whether he's past it.
    t: f32,
    pub popped: bool,
    pub past: bool,
    /// This air: whether he's in it, how long it'll last, how far round he's going, and how many of its tricks he's done.
    up: bool,
    hang: f32,
    round: f32,
    nth: u8,
    /// The stick, as it was: which way it's held.
    stick: f32,
    thumb: f32,
    shake: Shake,
    /// Something low in his way to it: where he pops to go over it; and whether he has.
    hop: Option<V3>,
    hopped: bool,
    /// Sent somewhere, how he goes: where he's to stop, how far along the way there he looks, and whether he brakes round to it.
    stop: Option<V3>,
    ahead: f32,
    tight: bool,
    /// How fast he lets himself go.
    most: f32,
    /// He's thinking better of it: he rolls on that way, but doesn't get down for a pop.
    wait: bool,
    /// Steps till he next looks along the way there (`on_along`).
    look: u8,
}

/// How long till `rise` up from here (or down, less than nothing) going up at `vy` under `g`: on the way down.
fn falls(vy: f32, rise: f32, g: f32) -> f32 {
    (vy + (vy * vy - 2.0 * g * rise).max(0.0).sqrt()) / g
}

/// The turn from `a` round to `b` about `up`, to his left more than nothing.
fn angle(a: V3, b: V3, up: V3) -> f32 {
    dot(cross(a, b), up).atan2(dot(a, b))
}

/// How fast up a pop wound for `wind` goes.
fn pop_speed(wind: f32, lit: bool) -> f32 {
    (feel::POP.0 + (feel::POP.1 - feel::POP.0) * (wind / feel::WIND).clamp(0.0, 1.0)) * if lit { feel::LIT } else { 1.0 }
}

/// Where he'll come down from where he is now, how long that is, and how he'll be going: straight on from here, steered by nothing.
fn comes_down(l: &Level, s: &Skater) -> (f32, V3, V3) {
    let (mut p, mut v, mut t) = (s.p, s.v, 0.0);
    const STEP: f32 = 0.05;
    while t < 3.0 {
        let w = [v[0], v[1] - feel::FALL * STEP, v[2]];
        let next = on(p, mul(add(v, w), 0.5), STEP);
        if let Some(h) = l.look(p, next)
            && h.n[1] > 0.25
        {
            return (t + STEP * (h.far / len(sub(next, p)).max(1e-3)), h.n, w);
        }
        (p, v, t) = (next, w, t + STEP);
    }
    (t, UP, v)
}

impl Hands {
    pub fn new(aim: Aim, air: Air) -> Hands {
        Hands {
            aim,
            air,
            link: Link::default(),
            wind: 0.45,
            off: None,
            aside: 0.0,
            t: 0.0,
            popped: false,
            past: false,
            up: false,
            hang: 0.0,
            round: 0.0,
            nth: 0,
            stick: 0.0,
            thumb: 0.0,
            shake: Shake::default(),
            hop: None,
            hopped: false,
            stop: None,
            ahead: 0.0,
            tight: false,
            most: f32::MAX,
            wait: false,
            look: 0,
        }
    }

    /// How long till he's down, as he reckons it, if he's up.
    pub fn left(&self, s: &Skater) -> f32 {
        match s.state {
            State::Air { since, .. } if self.up => self.hang - since,
            _ => 0.0,
        }
    }

    /// The stick tapped toward `by` radians from where he's going: full over one way or the other, or let be.
    fn tap(&mut self, by: f32) -> f32 {
        // (Onto an edge, he's fussier: a hand's breadth either side is all there is of it.)
        let (go, stop) = if matches!(self.aim.take, Take::Edge { .. }) && self.hop.is_none() { (0.03, 0.006) } else { (0.07, 0.015) };
        if self.stick == 0.0 && by.abs() > go {
            self.stick = by.signum();
        } else if self.stick != 0.0 && by * self.stick < stop {
            self.stick = 0.0;
        }
        self.stick
    }

    /// The stick for a balance: pushed against the way it's going, all the way or not at all, as somebody does who sees it a moment
    /// late.
    fn steady(&mut self, b: &Balance) -> f32 {
        const LATE: f32 = 0.11;
        let late = LATE + self.shake.numb;
        let (x, v) = (b.x - b.v * late, b.v * (1.0 - self.shake.numb * 2.2));
        let want = x * 2.4 + v * 1.15;
        if want.abs() > 0.3 {
            self.thumb = want.signum() * (0.6 + 0.4 * want.abs().min(1.0));
        } else if want * self.thumb <= 0.06 {
            self.thumb = 0.0;
        }
        self.thumb
    }

    /// What he presses this step.
    pub fn press(&mut self, l: &Level, s: &Skater) -> Pad {
        self.t += DT;
        match s.state {
            State::Ground { manual, .. } => {
                self.up = false;
                if std::mem::take(&mut self.hopped) {
                    self.hop = None;
                }
                let mut pad = self.on_ground(l, s, manual.is_some());
                if let Some((_, b)) = manual {
                    pad.lean = self.steady(&b);
                }
                pad
            }
            State::Air { since, vert, spun, spin } => self.in_air(l, s, since, vert, spun, spin),
            State::Grind { rail, s: at, v, balance, .. } => {
                (self.up, self.popped) = (false, true);
                let r = &l.rails[rail];
                // To the end of it, and of what it goes on into.
                let mut left = if v > 0.0 { r.long() - at } else { at };
                let (mut i, mut k) = (rail, usize::from(v < 0.0));
                for _ in 0..3 {
                    let Some(j) = l.rails[i].on[k] else { break };
                    let end = if k == 0 { l.rails[i].b } else { l.rails[i].a };
                    k = usize::from(len(sub(l.rails[j].a, end)) > len(sub(l.rails[j].b, end)));
                    i = j;
                    left += l.rails[j].long();
                }
                let mut pad = Pad { lean: self.steady(&balance), ..Pad::default() };
                // Off it where he meant to; or sooner, if it's going.
                let going = balance.x.abs() > 0.8 && balance.x * balance.v > 0.0;
                if let Some(off) = self.off {
                    let off = off - v.abs() * self.shake.late;
                    pad.jump = left > off && left < off + v.abs() * self.wind.min(0.3) && !(going && s.wound > 0.06);
                }
                pad.jump |= going && s.wound <= 0.06;
                pad.turn = self.aside;
                pad
            }
            State::Lip { balance, .. } => {
                (self.up, self.popped) = (false, true);
                Pad { lean: self.steady(&balance), grind: balance.t < 1.1 && balance.x.abs() < 0.7, ..Pad::default() }
            }
            State::Down { .. } => Pad::default(),
        }
    }

    fn on_ground(&mut self, l: &Level, s: &Skater, manual: bool) -> Pad {
        let mut pad = Pad::default();
        if self.popped || self.past {
            // Come down from it: rolling away, and the board let go round if it was asked to.
            pad.revert = self.link.revert;
            pad.trick = self.link.manual.filter(|_| s.up[1] > 0.8);
            return pad;
        }
        let (aim, going, speed) = (self.aim, s.going(), s.speed());
        let x = dot(sub(s.p, aim.at), aim.way);
        // Toward it: along the line it's to be come at along, from further back the more of it there is left; up a ramp, straight to it.
        let want = match aim.take {
            Take::Here => going,
            Take::Lip { .. } | Take::Over { .. } | Take::Stall { .. } if s.up[1] < 0.95 => sub(on(aim.at, UP, 0.4), s.p),
            _ => {
                let ahead = (-x * 0.55).clamp(2.0, 8.0);
                sub(on(aim.at, aim.way, x + ahead), s.p)
            }
        };
        let by = angle(going, flat(want, s.up), s.up);
        // Let go a little before he's pointing there: the board's still coming round then.
        let coming = s.lean * if s.crouch > 0.5 { feel::TURN_LOW } else { feel::TURN } * 0.85 * feel::ANSWER;
        pad.turn = if s.up[1] < 0.5 && by.abs() > 1.2 { 0.0 } else { self.tap(by - coming) };
        // How long till he should let go.
        let up = pop_speed(self.wind, s.lit);
        let till = match aim.take {
            Take::Here => self.wind - s.wound,
            Take::Go => 9.0,
            Take::Off => -(x + 0.25) / speed.max(1.0),
            // Off the top of it, by how long he's still to rise, a little early or late as he is; but never before he's where going up
            // out of it is to be had: a pop lower down the curve throws him out over it, the deck and its fence.
            Take::Lip { .. } | Take::Over { .. } | Take::Stall { .. } => {
                let rise = aim.at[1] - s.p[1];
                let till = if s.up[1] < 0.8 && s.v[1] > 1.0 { (rise - 0.2) / s.v[1] } else { (-x - 1.0).max(0.5) / speed.max(1.0) } + self.shake.late;
                if rise > 0.3 && s.lip_near(l, crate::body::LIP_REACH).is_none() { till.max(DT) } else { till }
            }
            // Onto it as he comes down to it.
            Take::Edge { .. } | Take::Top { .. } => {
                let over = if matches!(aim.take, Take::Edge { .. }) { 0.14 } else { 0.0 };
                let hang = falls(up, aim.at[1] + over - s.p[1], feel::FALL);
                -x / speed.max(1.0) - hang
            }
        } + if matches!(aim.take, Take::Lip { .. } | Take::Over { .. } | Take::Stall { .. }) { 0.0 } else { self.shake.late };
        // Kicking till it's time to get down for the pop, a moment before he has to wind it up; on two wheels only for the pop. And a
        // kick he'd have to break off he doesn't start.
        let down = if manual { self.wind } else { self.wind + SETTLE };
        let low = match aim.take {
            Take::Go => false,
            Take::Here => true,
            _ => till < down || s.wound > 0.0,
        };
        pad.jump = low && till > 0.0;
        pad.coast = till - down < feel::KICK_SWING + feel::KICK_FAR / speed.max(feel::KICK_FAR / feel::KICK_DOWN.1);
        pad.over = matches!(aim.take, Take::Over { .. });
        // Over what's in the way first.
        if let Some(at) = self.hop {
            let till = dot(sub(at, s.p), going) / speed.max(1.0);
            pad.jump = till > 0.0 && (till < self.wind || s.wound > 0.0) && s.wound < self.wind + 0.08;
            pad.coast = till - self.wind < feel::KICK_SWING + feel::KICK_FAR / speed.max(feel::KICK_FAR / feel::KICK_DOWN.1);
            // Too late for it, or too slow.
            if (till <= 0.0 || speed < 1.0) && s.wound <= 0.0 {
                self.hop = None;
            }
        } else if self.stop.is_some() && s.up[1] > 0.9 {
            pad.brake = self.tight && by.abs() > 0.6 && speed > 2.5 || speed > self.most;
            pad.coast |= speed > self.most - 1.0;
        }
        if self.wait && s.wound <= 0.0 {
            pad.jump = false;
        }
        // Stopping there: let it roll from a way off, then the board across.
        if let Some(to) = self.stop
            && self.hop.is_none()
            && s.up[1] > 0.9
        {
            let (d, v) = (len(flat(sub(to, s.p), UP)), speed);
            let toward = dot(sub(to, s.p), going);
            pad.coast |= d < 7.0 && v > 3.4 || d < 14.0 && v > 7.0 || d < 1.4;
            pad.brake |= v > 0.1 && (d < 1.2 || d < 14.0 && toward > 0.0 && toward < v * v / (2.0 * feel::BRAKE) + 0.35);
        }
        // He's gone by it.
        let gone = match aim.take {
            // (On his way somewhere, there's always more of the way till he's stopped.)
            Take::Go => self.stop.is_none() && (x > -0.8 || len(flat(sub(s.p, aim.at), UP)) < 1.2),
            Take::Here => s.wound >= self.wind,
            _ => x > 0.6,
        };
        if gone {
            self.past = true;
        }
        pad
    }

    fn in_air(&mut self, l: &Level, s: &Skater, since: f32, vert: Option<usize>, spun: f32, spin: f32) -> Pad {
        // Over something on the way, or off to what he's going for.
        let hop = self.hop.is_some() && !self.popped;
        if hop {
            self.hopped = true;
        } else {
            self.popped = true;
        }
        if !self.up {
            // Just off: how long he's got, and how far round that has to be for him to come down along the way he'll be going.
            self.up = true;
            self.nth = 0;
            let (hang, n, v) = match vert {
                Some(i) => {
                    let t = falls(s.v[1], l.lips[i].a[1] - s.p[1], feel::FALL_VERT);
                    (t, s.up, [s.v[0], s.v[1] - feel::FALL_VERT * t, s.v[2]])
                }
                None => comes_down(l, s),
            };
            self.hang = hang;
            if let Take::Edge { rail, .. } = self.aim.take
                && vert.is_none()
                && !hop
            {
                let y = l.rails[usize::from(rail)].a[1].max(l.rails[usize::from(rail)].b[1]).min(self.aim.at[1] + 0.2);
                self.hang = self.hang.min(falls(s.v[1], y + 0.1 - s.p[1], feel::FALL));
            }
            let to = if s.carry.is_some() { s.nose } else { flat(v, n) };
            let off = if s.carry.is_some() { 0.0 } else { angle(flat(s.nose, n), to, n) };
            let want = if hop { 0.0 } else { self.air.halves as f32 * PI };
            // That, and so many half turns.
            let k = ((want - off) / PI).round();
            self.round = off + k * PI + self.shake.round;
        }
        let mut pad = Pad::default();
        let left = self.hang - since;
        // Round as he needs to be, a little before he's down.
        let rest = self.round - spun - spin * feel::SPIN_UP;
        let most = feel::SPIN.0 + (feel::SPIN.1 - feel::SPIN.0) * ((since + left * 0.5) / feel::SPIN_LONG).min(1.0);
        pad.turn = (rest / ((left - 0.12).max(0.1) * most)).clamp(-1.0, 1.0);
        if hop {
            return pad;
        }
        // A trick when the last one's done, while there's time.
        if s.doing.is_none()
            && since > 0.05
            && let Some(t) = self.air.tricks.get(usize::from(self.nth)).copied().flatten()
        {
            if left > t.takes() + 0.07 - self.shake.greed {
                pad.trick = Some(t);
            }
            self.nth += 1;
        }
        pad.hold = left > LET_GO + 0.1 - self.shake.greed * 0.5;
        match self.aim.take {
            Take::Edge { trick, .. } if vert.is_none() => {
                pad.grind = since > 0.15;
                if pad.trick.is_none() {
                    pad.trick = Some(trick);
                }
            }
            Take::Stall { .. } => pad.grind = s.v[1] < 0.0,
            _ => {}
        }
        if left < 0.1 {
            pad.revert = self.link.revert;
            if pad.trick.is_none() && !pad.grind {
                pad.trick = self.link.manual.filter(|_| !self.link.revert);
            }
        }
        pad
    }
}

// --- Trying it out in his head --------------------------------------------------------------------------------------------------

/// How it went, skated out: whether he got there; whether he fell; how long it took; and how he's left.
#[derive(Clone, Copy, Debug)]
pub struct End {
    pub got: bool,
    pub fell: bool,
    pub t: f32,
    pub bumps: u8,
    pub hang: f32,
    /// How high over where he left the ground.
    pub high: f32,
    /// What he ran into first, rolling up to it: where, and which way he was going.
    pub hit: Option<(V3, V3)>,
    /// Onto an edge: how fast he was going over the ground, just before.
    pub onto: f32,
    pub s: Skater,
}

/// How many seconds ahead he plays things out, at the most: to the far end of what he looks round at, a long air there, and down again.
const AHEAD: f32 = 6.0;

/// `hands` played on from `s`, till he's down from what he was going for (or on it, for an edge): if that's not by `AHEAD`, he didn't get
/// there.
pub fn play(l: &Level, s: &Skater, hands: &Hands, said: &mut Vec<Event>) -> End {
    let (mut s, mut h) = (*s, *hands);
    let mut e = End { got: false, fell: false, t: 0.0, bumps: 0, hang: 0.0, high: 0.0, hit: None, onto: 0.0, s };
    let mut done = false;
    while e.t < AHEAD && !done {
        let pad = h.press(l, &s);
        let (way, fast) = (flat_way(s.v), len(flat(s.v, UP)));
        said.clear();
        s.step(l, &pad, said);
        e.t += DT;
        if said.iter().any(|x| matches!(x.what, What::On(t) if matches!(t.sort(), Sort::Grind | Sort::Slide))) {
            e.onto = fast;
        }
        if e.hit.is_none() && !h.popped {
            e.hit = said.iter().find(|x| matches!(x.what, What::Bump | What::Fell(Fell::Wall))).map(|x| (x.at, way));
        }
        for x in said.iter() {
            match x.what {
                What::Fell(_) => e.fell = true,
                What::Bump => e.bumps = e.bumps.saturating_add(1),
                // Onto the edge he went for, not the one beside it.
                What::On(t) if matches!(t.sort(), Sort::Grind | Sort::Slide) => e.got |= matches!((h.aim.take, s.state), (Take::Edge { rail, .. }, State::Grind { rail: on, .. }) if usize::from(rail) == on),
                What::On(t) if t.sort() == Sort::Lip => e.got |= matches!(h.aim.take, Take::Stall { .. }),
                What::Vert => e.got |= matches!(h.aim.take, Take::Lip { .. }),
                What::Over => e.got |= matches!(h.aim.take, Take::Over { .. }),
                What::Landed { hang, high, .. } if h.popped => {
                    (e.hang, e.high) = (hang, high);
                    e.got |= match h.aim.take {
                        Take::Here | Take::Off => true,
                        Take::Top { high } => (s.p[1] - high).abs() < 0.06,
                        _ => false,
                    };
                }
                _ => {}
            }
        }
        let on_edge = e.got && matches!(s.state, State::Grind { balance, .. } if balance.t > 0.08);
        let down = h.popped && matches!(s.state, State::Ground { since, .. } if since > 0.06);
        done = e.fell || on_edge || down || (h.past && !h.popped);
    }
    e.got = done && (e.got || h.aim.take == Take::Go && h.past);
    // Over a fence and out of the park is no way to end up.
    e.fell |= !inside(s.p);
    e.s = s;
    e
}

impl Hands {
    /// Sent somewhere, a step further: he looks along the way there every so often. In his head it's the very same, or what he'd
    /// found fine wouldn't be.
    fn on_along(&mut self, lie: &Lie, s: &Skater) {
        if !s.in_air() && self.stop.is_some() {
            if self.look == 0 {
                self.after(lie, s);
                self.look = 10;
            }
            self.look -= 1;
        }
    }

    /// Sent somewhere, where he's making for now: a way along the way there from where he's got to.
    fn after(&mut self, lie: &Lie, s: &Skater) {
        let here = [s.p[0], s.p[2]];
        let at = lie.along(here, self.ahead);
        let way = [at[0] - here[0], 0.0, at[1] - here[1]];
        if self.aim.take == Take::Go && len(way) > 0.3 {
            (self.aim.at, self.aim.way) = ([at[0], s.p[1], at[1]], flat_way(way));
        }
    }
}

/// `h` played on from `s`, on his way over `lie` with `from` left to go: how much nearer it gets him in the next couple of seconds, less
/// for what goes wrong; and the first thing he runs into.
fn set_off(l: &Level, s: &Skater, lie: &Lie, from: f32, h: &Hands, said: &mut Vec<Event>) -> (f32, Option<(V3, V3)>) {
    let (mut s, mut h) = (*s, *h);
    let (mut t, mut hit, mut lost) = (0.0f32, None, 0.0f32);
    while t < SENT_AHEAD || s.in_air() && t < 3.0 {
        h.on_along(lie, &s);
        let way = flat_way(s.v);
        let pad = h.press(l, &s);
        said.clear();
        s.step(l, &pad, said);
        t += DT;
        for e in said.iter() {
            match e.what {
                What::Bump => lost += 15.0,
                What::Fell(_) => lost += 40.0,
                _ => continue,
            }
            hit = hit.or(Some((e.at, way)));
        }
        if lost > 20.0 || lie.left([s.p[0], s.p[2]]) < 1.0 && s.speed() < 0.4 {
            break;
        }
    }
    let left = lie.left([s.p[0], s.p[2]]);
    // Pointing away from it as he ends up, he's still to come round, the wider the faster he's going.
    let on = lie.along([s.p[0], s.p[2]], 3.0);
    let way = [on[0] - s.p[0], 0.0, on[1] - s.p[2]];
    let off = if left > 1.5 && len(way) > 0.3 { 1.0 - dot(flat_way(way), flat_way(s.going())) } else { 0.0 };
    ((from.min(1e4) - left.min(1e4)) * SENT_AHEAD / t.max(0.5) - off * (0.4 + 0.35 * s.speed()) - lost, hit)
}

// --- Looking round --------------------------------------------------------------------------------------------------------------

/// The ways on he's weighing up on his way somewhere, one a step rather than all in one moment, which would be time enough to miss a
/// frame: from where he'll be when he's about done (`at`), with `from` left to go.
struct Weighing {
    lie: Arc<Lie>,
    at: Skater,
    from: f32,
    /// In how many steps he's there.
    till: usize,
    /// Each with how much of as good as it could be will do.
    todo: VecDeque<(Hands, f32)>,
    /// How many of `SENT_LOOKS` have been tried.
    looks: usize,
    best: Option<(f32, Hands)>,
}

/// What there is to do, still to be played out (how much each draws him, and what it is), and the best so far.
struct Choosing {
    /// Where he'll be when he's played them all out, and in how many steps that is.
    at: Skater,
    till: usize,
    todo: VecDeque<(f32, Aim)>,
    best: Option<(f32, Hands)>,
}

/// What he'll do once he's down: thought through on the way there, a little a step, as he's time for it. From where he was when he
/// began, with the ways of getting down still to try; the one he's trying; and the best so far.
struct Ahead {
    from: Skater,
    hands: Hands,
    links: VecDeque<Link>,
    down: Option<Down>,
    best: Option<(f32, Link, Hands)>,
}

/// Where a way of getting down leaves him, what that's worth in itself, and what he might do from there.
struct Down {
    at: Skater,
    link: Link,
    worth: f32,
    todo: VecDeque<(f32, Aim)>,
}

/// Making for a way along `lie`, from where he is.
fn going(lie: &Lie, s: &Skater, ahead: f32) -> Hands {
    let mut h = Hands::new(Aim { take: Take::Go, at: [lie.to[0], s.p[1], lie.to[1]], way: flat_way(s.going()), name: "" }, Air::default());
    (h.stop, h.ahead, h.wind) = (Some([lie.to[0], 0.0, lie.to[1]]), ahead, 0.35);
    h.after(lie, s);
    h
}

/// What somebody remembers of what they've done: each thing's name, and when.
type Lately = Vec<(&'static str, f64)>;

pub struct Player {
    pub style: Style,
    pub luck: Luck,
    pub hands: Option<Hands>,
    /// What he's chosen to do next, once he's down from this.
    next: Option<Hands>,
    /// Whether he's thought about what's next, in this air or on this edge; and when he last looked at how it's going.
    thought: bool,
    looked: f64,
    /// What sort of state he was in a step ago.
    was: u8,
    lately: Lately,
    spins: Vec<i32>,
    /// How many ramps he's been up one after another with nothing in between; and how many he's a mind to, this time: across and
    /// back, higher each time, as each gives him more than the flat between takes.
    ups: u8,
    session: u8,
    /// How many edges, tops and gaps he'd sooner do now than go up a ramp again, after that.
    street: u8,
    /// The world's clock, in seconds: an f64, as it goes on for as long as the world's watched.
    now: f64,
    /// Where there's a way round, when there's nothing else for it.
    ground: &'static Ground,
    /// Somewhere he's been told to go (and no tricks on the way), rather than what he'd do himself.
    pub sent: Option<Arc<Lie>>,
    /// And what he's weighing up on the way there.
    weighing: Option<Weighing>,
    /// What he's choosing between with nothing on; and what he's thinking of doing once he's down.
    choosing: Option<Choosing>,
    ahead: Option<Ahead>,
    /// How many ways on he plays out in his head before he takes one: with nothing on, when the one he's on won't work, and for what's
    /// next.
    pub tries: [usize; 3],
    /// What the others are on or making for, and how soon they're there; and whether he's looked, this time.
    pub theirs: Vec<(Aim, f32)>,
    minds: bool,
    said: Vec<Event>,
}

/// One time in so many he goes for something without a look at who's on it: they do run into each other now and then.
const UNMINDFUL: f32 = 6.0;
/// How long after somebody's got to an edge, or a vert ramp's lip, it's still theirs; to anything else, and how near that is to be the
/// same thing.
const THEIRS: (f32, f32) = (2.4, 1.0);
const SAME: f32 = 2.5;

/// Whether two edges are too near each other for two people: the same, one on from the other, or a ledge's two sides.
fn beside(l: &Level, i: usize, j: usize) -> bool {
    let (a, b) = (&l.rails[i], &l.rails[j]);
    i == j || a.on.contains(&Some(j)) || b.on.contains(&Some(i)) || [(a, b.a), (a, b.b), (b, a.a), (b, a.b)].iter().any(|(r, p)| r.nearest(*p).1 < 1.1)
}

/// Whether what he'd go for, `t` seconds off, is somebody else's by then: they're on it, or there before him.
fn taken(l: &Level, aim: &Aim, t: f32, theirs: &[(Aim, f32)]) -> bool {
    theirs.iter().any(|(a, when)| {
        let after = t - when;
        match (aim.take, a.take) {
            (Take::Edge { rail: i, .. }, Take::Edge { rail: j, .. }) => (0.0..THEIRS.0).contains(&after) && beside(l, usize::from(i), usize::from(j)),
            (Take::Go | Take::Here, _) => false,
            (_, theirs) => (0.0..if matches!(theirs, Take::Lip { .. } | Take::Over { .. } | Take::Stall { .. }) { THEIRS.0 } else { THEIRS.1 }).contains(&after) && len(flat(sub(aim.at, a.at), UP)) < SAME,
        }
    })
}

/// How long till he's at `at`, as he's going.
fn soon_at(s: &Skater, at: V3) -> f32 {
    len(flat(sub(at, s.p), UP)) / s.speed().max(3.0)
}

/// How many ways on he who's followed plays out (`Player::tries`); and the others, who aren't looked at so closely: it's most of what
/// the game costs.
pub const TRIES: [[usize; 3]; 2] = [[9, 7, 5], [4, 3, 2]];

/// How far he'll look for something to do; and for a ramp, which is worth the run at it.
const REACH: f32 = 26.0;
const REACH_RAMP: f32 = 42.0;
/// How fast he wants to be going onto an edge: hardly worth it under the first, worth all it's worth from the second.
const SLIDES: (f32, f32) = (4.5, 7.2);
/// Onto a ledge from its side: how far round from along it he comes at it, at the least and the most (radians); and, straight
/// on from its end, how far off along it at the most.
const SLANT: (f32, f32) = (0.1, 0.62);
const STRAIGHT_ON: f32 = 0.26;
/// How much more an edge draws him than it did: as much as it's harder now to come at one right.
const EDGES: f32 = 2.6;
/// How long before something low he pops to go over it, on top of `HOP_NEAR` metres: the faster he's going, the further off.
const HOP_BEFORE: [f32; 3] = [0.1, 0.16, 0.05];
const HOP_NEAR: f32 = 0.35;
/// Sent somewhere: how far ahead in his head he goes each way on, in seconds; and how far along the way he looks.
const SENT_AHEAD: f32 = 1.9;
const SENT_LOOKS: [f32; 4] = [3.0, 5.0, 8.0, 1.8];
/// How many ways on he plays out in a step, and the others (there are a lot of them, and one's what a step has time for); and how many
/// steps he takes over those: time for them all.
const AT_A_TIME: [usize; 2] = [3, 1];
const SENT_LEAD: usize = 10;
/// And how fast, where it's tight.
const SENT_MOST: [f32; 3] = [f32::MAX, 6.0, 3.5];
/// How long before he has to wind up a pop he's down for it.
const SETTLE: f32 = 0.2;
/// What a metre over a lip's worth to him, up to how many; and a metre a second as he comes away from something.
const HIGH: f32 = 0.06;
const HIGH_MOST: f32 = 12.0;
const FAST: f32 = 0.06;
/// While he's going from ramp to ramp, higher each time: what one's worth, by the square of how high it'd take him.
const BUILD: f32 = 0.02;
/// And what's left of a ramp's when he's had enough of them for now.
const ENOUGH: f32 = 0.25;

/// How fast he'd be going `far` on, going `v` now: kicking till he has to get down for what's there.
fn by_then(v: f32, far: f32) -> f32 {
    // What he gets, a couple of metres at a time, up to all he can; or loses, of what's over that. No further than twice what's ever
    // in reach: what's further off is never weighed, and so far that 2 m less is no less, it would go on for ever.
    let (mut v, mut left) = (v.max(2.0), far.min(2.0 * REACH_RAMP));
    while left > 0.0 {
        v += if left > 0.6 * v || v > feel::CRUISE { kicked(v) } else { -feel::ROLL } * 2.0 / v;
        left -= 2.0;
    }
    v
}

/// How high over a lip `rise` up he'd go from `far` off, going `v` now, and straight up it.
fn reckon(v: f32, far: f32, rise: f32) -> f32 {
    let v = by_then(v, far);
    let up = (v * v - 2.0 * feel::SLOPE * rise).max(0.0).sqrt() + feel::POP.1 * feel::POP_VERT;
    up * up / (2.0 * feel::FALL_VERT)
}

impl Player {
    pub fn new(style: Style, ground: &'static Ground, seed: u64) -> Player {
        Player { style, ground, luck: Luck::new(seed), hands: None, next: None, thought: false, looked: 0.0, was: 0, lately: Vec::new(), spins: Vec::new(), ups: 0, session: 4, street: 0, now: 0.0, sent: None, weighing: None, choosing: None, ahead: None, tries: TRIES[0], theirs: Vec::new(), minds: true, said: Vec::new() }
    }

    /// The same, playing out so many ways on before he takes one (`tries`).
    pub fn trying(mut self, tries: [usize; 3]) -> Player {
        self.tries = tries;
        self
    }

    /// Somewhere else all at once, with nothing on and nothing planned.
    pub fn begin_again(&mut self) {
        (self.hands, self.next, self.sent, self.ups) = (None, None, None, 0);
    }

    /// What he's on, or making for, and how soon he's there: so that the others can leave him to it.
    pub fn making_for(&self, s: &Skater) -> Option<(Aim, f32)> {
        if let State::Grind { rail, trick, .. } = s.state {
            return Some((Aim { take: Take::Edge { rail: rail as u16, trick }, at: s.p, way: flat_way(s.v), name: "" }, 0.0));
        }
        let h = self.hands.filter(|h| !h.past && !h.wait && !matches!(h.aim.take, Take::Go | Take::Here))?;
        Some((h.aim, if h.popped { 0.0 } else { soon_at(s, h.aim.at) }))
    }

    /// How fresh something is to him: nought if he's only just done it, 1 if he hasn't lately.
    fn fresh(&self, name: &'static str) -> f32 {
        self.lately.iter().rev().filter(|(n, _)| *n == name).map(|(_, t)| 1.0 - 0.85 * (-((self.now - t) as f32) / 22.0).exp()).fold(1.0, |a, b| a * b)
    }

    /// Up a ramp; or something else, and that's the end of going from one to another.
    fn went(&mut self, up: bool) {
        if up {
            self.ups = self.ups.saturating_add(1);
        } else if self.ups > 0 {
            (self.ups, self.session) = (0, 5 + (self.luck.unit() * 7.0 * self.style.vert.min(1.5)) as u8);
            self.street = 1 + (self.luck.unit() * 4.0 * self.style.edge.min(1.5)) as u8;
        } else {
            self.street = self.street.saturating_sub(1);
        }
    }

    fn did(&mut self, name: &'static str) {
        self.lately.push((name, self.now));
        if self.lately.len() > 24 {
            self.lately.remove(0);
        }
    }

    /// Everything in reach of `s`, with how much each draws him.
    fn look_round(&self, l: &Level, s: &Skater) -> Vec<(f32, Aim)> {
        let mut all: Vec<(f32, Aim)> = Vec::new();
        let (p, going, s_now) = (s.p, flat_way(s.going()), s.speed());
        // How far it is to go there and come round to it, as if it were metres; none, if it's behind him.
        let within = |reach: f32, at: V3, u: V3| -> Option<f32> {
            let d = flat(sub(at, p), UP);
            let dist = len(d);
            if !(1.8..reach).contains(&dist) {
                return None;
            }
            let d = mul(d, 1.0 / dist);
            let (a1, a2) = (dot(d, going).clamp(-1.0, 1.0).acos(), dot(d, u).clamp(-1.0, 1.0).acos());
            (a1 < 2.0 && a2 < 1.15).then_some(dist + 4.0 * a1 * a1 + 3.5 * a2)
        };
        let far = |at: V3, u: V3| within(REACH, at, u);
        // Whether none of an edge is so near: most of the park isn't.
        let beyond = |reach: f32, a: V3, b: V3| {
            let (d, w) = (flat(sub(p, a), UP), flat(sub(b, a), UP));
            let s = (dot(d, w) / dot(w, w).max(0.01)).clamp(0.0, 1.0);
            let off = sub(d, mul(w, s));
            dot(off, off) > reach * reach
        };
        let draws = |worth: f32, cost: f32, name: &'static str| worth * self.fresh(name) * (-cost / 22.0).exp();
        for (i, r) in l.rails.iter().enumerate() {
            let on_coping = r.of == Of::Coping;
            if on_coping || beyond(REACH, r.a, r.b) {
                continue;
            }
            for (k, from, dir) in [(1usize, r.a, r.way()), (0, r.b, mul(r.way(), -1.0))] {
                // Up a handrail nobody goes; nor onto the middle of what goes on from another.
                if dir[1] > 0.1 {
                    continue;
                }
                let long = r.long();
                let worth = EDGES * self.style.edge * (0.75 + (long / 14.0).min(0.7) + if dir[1] < -0.1 { 0.5 } else { 0.0 });
                let dir_flat = flat_way(dir);
                let mut entry = |at: V3, u: V3, k: f32, end: bool| {
                    if at[1] - p[1] > 1.1 {
                        return;
                    }
                    // A ledge's edge from the side it's open on, coming in to it, as nobody goes over the top of a ledge to the edge
                    // beyond; or straight on from its end, wherever across its end he is.
                    if let (Of::Ledge, Some(o)) = (r.of, r.open) {
                        let (off, into) = (dot(sub(p, at), o), dot(flat_way(sub(at, p)), o));
                        let square = end && dot(sub(p, from), dir_flat) < -1.0 && into.abs() < STRAIGHT_ON;
                        if !square && (off < 0.15 || into > 0.0) {
                            return;
                        }
                    }
                    if let Some(c) = far(at, u) {
                        // Slow, it's hardly worth getting up on: he'd sooner come at it fast.
                        let fast = by_then(s_now, len(flat(sub(at, p), UP)));
                        let k = k * ((fast - SLIDES.0) / (SLIDES.1 - SLIDES.0)).clamp(0.03, 1.0);
                        all.push((draws(worth * k, c, r.name), Aim { take: Take::Edge { rail: i as u16, trick: Trick::FiftyFifty }, at, way: u, name: r.name }));
                    }
                };
                if r.on[k].is_none() {
                    entry(on(from, dir, (long * 0.2).min(0.6)), dir_flat, 1.0, true);
                }
                // From the side, if he's coming at it at a slant.
                for s in [0.25f32, 0.5] {
                    let at = on(from, dir, long * s);
                    let u = flat_way(sub(at, p));
                    let a = dot(u, dir_flat).clamp(-1.0, 1.0).acos();
                    if long * (1.0 - s) > 2.0 && (SLANT.0..SLANT.1).contains(&a) {
                        entry(at, u, 0.9 - 0.4 * s, false);
                    }
                }
            }
        }
        for (i, lip) in l.lips.iter().enumerate() {
            if beyond(REACH_RAMP, lip.a, lip.b) {
                continue;
            }
            let n = mul(lip.inward, -1.0);
            let off = dot(sub(p, lip.a), lip.inward);
            let long = lip.long();
            if (-2.4..0.1).contains(&off) && (p[1] - lip.a[1]).abs() < 0.3 && s.up[1] > 0.9 {
                // Stood up on its deck: back in, over the lip.
                let s = dot(sub(p, lip.a), lip.way());
                if (-1.0..=long + 1.0).contains(&s) {
                    all.push((2.0, Aim { take: Take::Go, at: on(on(lip.a, lip.way(), s.clamp(0.1, (long - 0.1).max(0.1))), lip.inward, 2.5), way: lip.inward, name: "in" }));
                }
            }
            if off < 1.0 {
                continue;
            }
            let edge = (long * 0.3).min(0.9);
            let name = l.pieces[lip.piece].name;
            // Where the way he's going would take him up it, and a little either side.
            let toward = dot(going, n);
            let s0 = dot(sub(if toward > 0.2 { on(p, going, off / toward) } else { p }, lip.a), lip.way());
            let worth = self.style.vert * (0.85 + 0.1 * (lip.a[1] - 1.5));
            // Straight at it from here, too: what of his speed goes along it doesn't go up.
            let square = dot(sub(p, lip.a), lip.way());
            for s in [s0, s0 - 5.0, s0 + 5.0, square] {
                if s != s0 && (!(edge..=long - edge).contains(&s) || s == square && (s - s0).abs() < 2.0) {
                    continue;
                }
                let at = on(lip.a, lip.way(), s.clamp(edge, long - edge));
                let u = flat_way(add(mul(n, 0.75), flat_way(sub(at, p))));
                if let Some(c) = within(REACH_RAMP, at, u) {
                    let aim = |take| Aim { take, at, way: u, name };
                    let k = if s == s0 { 1.0 } else { 0.85 };
                    // A ramp's worth what it'd give him from here: a run at it isn't so much time lost as speed got. And while he's
                    // going from one to the one across from it and back, one he's only just been up is as good as any.
                    let building = (1..self.session).contains(&self.ups);
                    let worth = if !building && (self.street > 0 || self.ups > 0) { worth * ENOUGH } else { worth };
                    let high = reckon(s_now, len(flat(sub(at, p), UP)) - off.min(3.0), lip.a[1] - p[1]).min(HIGH_MOST);
                    let draw = if building { BUILD * high * high } else { (0.5 + HIGH * high) * self.fresh(name).sqrt() * (-c / 28.0).exp() };
                    all.push((worth * k * draw, aim(Take::Lip { lip: i as u16 })));
                    let Some(c) = far(at, u) else { continue };
                    if lip.over.is_some() && s == s0 {
                        all.push((draws(worth * 1.15, c, "over"), aim(Take::Over { lip: i as u16 })));
                    }
                    if s == s0 && long > 2.0 {
                        all.push((draws(worth * 0.3, c, "stall"), aim(Take::Stall { lip: i as u16 })));
                    }
                }
            }
        }
        for piece in &l.pieces {
            let (x, high, long) = (way(piece.h), piece.outline.high(), piece.outline.long());
            let half = match piece.sweep {
                crate::level::Sweep::Straight { half } => half,
                crate::level::Sweep::Round { .. } => continue,
            };
            match piece.kind {
                // A low one, to manual across: from either end.
                Kind::Block if high < 0.3 && half > 0.7 => {
                    for (at, u) in [(on(piece.at, x, 0.7), x), (on(piece.at, x, long - 0.7), mul(x, -1.0))] {
                        let at = [at[0], high, at[2]];
                        if let Some(c) = far(at, u) {
                            all.push((draws(self.style.manual * 0.95, c, piece.name), Aim { take: Take::Top { high }, at, way: u, name: piece.name }));
                        }
                    }
                }
                // A bank, up and off the top of it: from the foot of a slope up it, at either end (the pyramid's both); off at its top,
                // or, where its top's a deck too deep to carry over and ends in a drop (a container's roof, a gap past it), at the
                // deck's far edge. The stairs, down them.
                Kind::Ramp if piece.outline.0.iter().all(|b| matches!(b, crate::level::Bit::Line(..))) => {
                    let bits = &piece.outline.0;
                    let slope = |b: &crate::level::Bit| (b.end()[0] - b.start()[0]).abs() > 0.3;
                    let up = |b: &crate::level::Bit| slope(b) && b.start()[1] < 0.01 && b.end()[1] > high - 0.01;
                    let down = |b: &crate::level::Bit| slope(b) && b.end()[1] < 0.01 && b.start()[1] > high - 0.01 && b.long() > high * 1.5;
                    // How far along the deck at `k` he pops, if it's too deep to carry over and what's past it (`past`) is a drop: nothing,
                    // or a side straight down. Before its edge, so as to be up before it's gone from under him.
                    let deck = |k: usize, past: Option<&crate::level::Bit>| {
                        let drop = past.is_none_or(|b| (b.start()[0] - b.end()[0]).abs() < 1e-4);
                        bits.get(k).filter(|b| drop && b.start()[1] > high - 0.01 && b.end()[1] > high - 0.01 && b.long() > 1.0).map(|b| b.long() - EDGE_EARLY)
                    };
                    let mut ways = Vec::new();
                    if let Some(first) = bits.first().filter(|b| up(b)) {
                        let off = first.end()[0] + deck(1, bits.get(2)).unwrap_or(0.0);
                        ways.push((on(piece.at, x, off), x, off - first.start()[0]));
                    }
                    if let Some(last) = bits.last().filter(|b| down(b)) {
                        let j = bits.len() - 1;
                        let off = last.start()[0] - j.checked_sub(1).and_then(|k| deck(k, k.checked_sub(1).and_then(|i| bits.get(i)))).unwrap_or(0.0);
                        ways.push((on(piece.at, x, off), mul(x, -1.0), last.end()[0] - off));
                    }
                    for (at, u, run) in ways {
                        // Wherever across it he'd come to it.
                        let side = cross(UP, u);
                        let across = dot(sub(p, at), side).clamp(-half * 0.7, half * 0.7);
                        let at = on([at[0], high, at[2]], side, across);
                        if p[1] < high - 0.2
                            && dot(sub(p, at), u) < -run
                            && let Some(c) = far(at, u)
                        {
                            all.push((draws(0.9, c, piece.name), Aim { take: Take::Off, at, way: u, name: piece.name }));
                        }
                    }
                }
                Kind::Stairs if p[1] > high - 0.1 => {
                    let at = on(piece.at, x, piece.outline.0[0].end()[0]);
                    let side = cross(UP, x);
                    let at = on([at[0], high, at[2]], side, dot(sub(p, at), side).clamp(-half * 0.8, half * 0.8));
                    if let Some(c) = far(at, mul(x, -1.0)) {
                        all.push((draws(1.3, c, piece.name), Aim { take: Take::Off, at, way: mul(x, -1.0), name: piece.name }));
                    }
                }
                _ => {}
            }
        }
        if s.up[1] > 0.95 {
            all.push((0.16 * self.style.flat * self.fresh("flat"), Aim { take: Take::Here, at: p, way: going, name: "flat" }));
        }
        all.sort_by(|a, b| b.0.total_cmp(&a.0));
        all
    }

    /// How promising it is to be left like `s`.
    fn promise(&self, l: &Level, s: &Skater) -> f32 {
        let all = self.look_round(l, s);
        all.iter().take(3).enumerate().map(|(i, (w, _))| w / (1.0 + i as f32)).sum::<f32>() + FAST * s.speed()
    }

    // --- Choosing -----------------------------------------------------------------------------------------------------------------

    /// Tricks for an air of about `hang` seconds: how far round, and what on the way; `flat` if it's off the flat, onto an edge, or
    /// out of one, rather than out of a ramp.
    fn tricks(&mut self, score: &Score, hang: f32, small: bool) -> Air {
        let (st, mut air) = (self.style, Air::default());
        let mut room = hang - 0.1;
        // How far round he can get in that, and how far he does.
        let most = ((room - 0.12) * 7.4 / PI).floor().max(0.0) as i32;
        let spins = [1.0, if small { 0.5 } else { 1.3 }, if small { 0.35 } else { 1.2 }, 1.2, 0.9, 0.5];
        let halves = self.luck.pick(6, |i| if i as i32 <= most { spins[i] * (1.0 + st.bold * i as f32 * 0.5) / (1.0 + self.spins.iter().filter(|h| **h == i as i32).count() as f32) } else { 0.0 }).unwrap_or(0) as i32;
        self.spins.push(halves);
        if self.spins.len() > 4 {
            self.spins.remove(0);
        }
        air.halves = if self.luck.one_in(2.0) { halves } else { -halves };
        let like = |t: Trick| {
            let k = match t.sort() {
                Sort::Flip => if small { 1.2 } else { 0.7 },
                Sort::Grab => if small { 0.25 } else { 1.4 },
                _ => 0.0,
            };
            k * if st.best.contains(&t) { 2.2 } else { 1.0 } * (1.0 + t.points() as f32 / 900.0) / (1.0 + score.times(t) as f32 * 1.4)
        };
        if score.lit && room > 1.0 {
            let all = Trick::SPECIALS;
            if let Some(i) = self.luck.pick(3, |i| if all[i].takes() + 0.12 < room { 1.0 / (1.0 + score.times(all[i]) as f32) } else { 0.0 }) {
                air.tricks[0] = Some(all[i]);
                if all[i].sort() != Sort::Grab {
                    air.halves = air.halves.clamp(-1, 1);
                }
                return air;
            }
        }
        let all: Vec<Trick> = Trick::FLIPS.iter().chain(&Trick::GRABS).copied().collect();
        for n in 0..3 {
            let before = air.tricks;
            let grabbed = before.iter().flatten().any(|t| t.sort() == Sort::Grab);
            // Some airs he leaves at one trick, and some at none.
            if n > 0 && !self.luck.one_in(1.6) || grabbed || n == 0 && small && self.luck.one_in(7.0) {
                break;
            }
            let Some(i) = self.luck.pick(all.len(), |i| {
                let t = all[i];
                let need = t.takes() + 0.1 - st.bold * 0.02;
                if need < room && !before.contains(&Some(t)) && (t != Trick::BodyVarial || halves == 0) { like(t) } else { 0.0 }
            }) else {
                break;
            };
            air.tricks[n] = Some(all[i]);
            room -= all[i].takes() + 0.05;
        }
        air
    }

    /// Which way to take an edge.
    fn grind(&mut self, l: &Level, score: &Score, rail: u16, way_in: V3) -> Trick {
        let r = &l.rails[usize::from(rail)];
        let slant = dot(flat_way(r.way()), way_in).abs().clamp(0.0, 1.0).acos();
        let slide = if slant > 0.25 { 1.6 } else { 0.5 };
        let all: Vec<Trick> = Trick::GRINDS.iter().chain(&Trick::SLIDES).copied().collect();
        self.luck.pick(all.len(), |i| if all[i].sort() == Sort::Slide { slide } else { 1.0 } / (1.0 + 1.5 * score.times(all[i]) as f32)).map_or(Trick::FiftyFifty, |i| all[i])
    }

    fn shake(&mut self) -> Shake {
        // Mostly a little off, and now and then a good deal.
        let k = (1.2 - self.style.skill) * if self.luck.one_in(7.0) { 2.6 } else { 1.0 };
        Shake { late: self.luck.about() * 0.055 * k, round: self.luck.about() * 0.55 * k, greed: self.style.bold * if self.luck.one_in(6.0) { self.luck.between(0.1, 0.3) } else { self.luck.between(0.0, 0.05) }, numb: if self.luck.one_in(1.0 + 6.0 * self.style.skill) { self.luck.between(0.15, 0.45) } else { 0.0 } }
    }

    /// What to do from `s`, once he's on the ground there: the best of what he can see, tried out. With how good it looks.
    fn likeliest(&mut self, l: &Level, s: &Skater, tries: usize) -> VecDeque<(f32, Aim)> {
        let mut all = self.look_round(l, s);
        self.minds = !self.luck.one_in(UNMINDFUL);
        for (w, aim) in &mut all {
            *w *= 0.7 + 0.6 * self.luck.unit();
            if self.minds && taken(l, aim, soon_at(s, aim.at), &self.theirs) {
                *w *= 0.02;
            }
        }
        all.sort_by(|a, b| b.0.total_cmp(&a.0));
        all.truncate(tries);
        all.into()
    }

    /// One of them played out from `s`: how he'd go at it, and what that's worth to him; nothing, if it doesn't work.
    fn consider(&mut self, l: &Level, s: &Skater, score: &Score, (draw, aim): (f32, Aim)) -> Option<(f32, Hands)> {
        let mut said = std::mem::take(&mut self.said);
        let got = self.played(l, s, score, draw, aim, &mut said);
        self.said = said;
        got
    }

    fn played(&mut self, l: &Level, s: &Skater, score: &Score, draw: f32, aim: Aim, said: &mut Vec<Event>) -> Option<(f32, Hands)> {
        let mut h = Hands::new(aim, Air::default());
        if let Take::Edge { rail, .. } = aim.take {
            h.aim.take = Take::Edge { rail, trick: self.grind(l, score, rail, aim.way) };
        }
        h.wind = match aim.take {
            Take::Top { .. } => 0.22,
            Take::Edge { .. } if aim.at[1] - s.p[1] < 0.45 => 0.32,
            Take::Here => 0.4,
            _ => 0.48,
        };
        // Once bare, to see how long an air it is; then with what there's time for in it.
        let mut bare = play(l, s, &h, said);
        // Something low in the way: over it.
        if let Some((hit, way)) = bare.hit.filter(|(at, way)| self.ground.low(*at, *way)) {
            for t in HOP_BEFORE {
                let hop = Hands { hop: Some(on(hit, way, -HOP_NEAR - t * s.speed())), ..h };
                let end = play(l, s, &hop, said);
                if end.got && !end.fell && end.hit.is_none() {
                    (h, bare) = (hop, end);
                    break;
                }
            }
        }
        // Not onto the edge, so: sooner or later off the ground, and higher or lower over it.
        if matches!(aim.take, Take::Edge { .. }) && !bare.got && bare.hit.is_none() {
            for wind in [0.18, 0.48] {
                let other = Hands { wind, ..h };
                let end = play(l, s, &other, said);
                if end.got && !end.fell {
                    (h, bare) = (other, end);
                    break;
                }
            }
        }
        if !bare.got || bare.fell {
            return None;
        }
        let hang = match aim.take {
            Take::Edge { .. } => falls(pop_speed(h.wind, s.lit), aim.at[1] + 0.14 - s.p[1].max(0.0), feel::FALL) - 0.08,
            Take::Top { .. } | Take::Stall { .. } | Take::Go => 0.0,
            _ => bare.hang,
        };
        let mut end = bare;
        if hang > 0.0 {
            let small = !matches!(aim.take, Take::Lip { .. });
            let mut dealt = self.tricks(score, hang, small);
            if matches!(aim.take, Take::Edge { .. }) {
                dealt.halves = 0;
            }
            if matches!(aim.take, Take::Over { .. }) {
                dealt.halves -= dealt.halves % 2;
            }
            h.air = dealt;
            end = play(l, s, &h, said);
            if !end.got || end.fell {
                // Too much: without the turn, or with nothing at all.
                h.air.halves = 0;
                end = play(l, s, &h, said);
                if !end.got || end.fell {
                    (h.air, end) = (Air::default(), bare);
                }
            }
        }
        if matches!(aim.take, Take::Top { .. }) {
            h.link.manual = Some(if self.luck.one_in(2.0) { Trick::Manual } else { Trick::NoseManual });
        }
        // Worth more the more it draws him, the higher it takes him, the sooner it is, and the better it leaves him.
        let high = if matches!(aim.take, Take::Lip { .. }) { HIGH * end.high.min(HIGH_MOST) * if self.ups > 0 { 2.0 } else { 1.0 } } else { 0.0 };
        // Onto an edge, as fast as he really got onto it: slow, it's hardly worth it.
        let draw = if matches!(aim.take, Take::Edge { .. }) { draw * ((end.onto - SLIDES.0) / (SLIDES.1 - SLIDES.0)).clamp(0.03, 1.0) } else { draw };
        let value = draw * 1.6 + high + 0.5 * self.promise(l, &end.s) - 0.09 * (end.t - 1.0).max(0.0) * if s.balance().is_some() { 1.6 } else { 1.0 } - 0.3 * f32::from(end.bumps.min(8)) + 0.1 * self.luck.unit();
        Some((value, h))
    }

    /// While he's up: how he'll be when he's down, for each way he could land; and so which, and what after.
    fn think_ahead(&mut self, s: &Skater) {
        let Some(h) = self.hands else { return };
        // Sent somewhere, he just rolls on from there.
        if self.sent.is_some() {
            return;
        }
        let out_of_ramp = matches!(s.state, State::Air { vert: Some(_), .. });
        let two = if self.luck.one_in(2.0) { Trick::Manual } else { Trick::NoseManual };
        let links: &[Link] = if out_of_ramp {
            &[Link { manual: Some(two), revert: true }, Link { manual: None, revert: true }, Link { manual: None, revert: false }]
        } else {
            &[Link { manual: Some(two), revert: false }, Link { manual: None, revert: false }]
        };
        self.ahead = Some(Ahead { from: *s, hands: h, links: links.iter().copied().collect(), down: None, best: None });
    }

    /// A little more of it: down one of those ways, or one thing to do from there.
    fn think_on(&mut self, l: &Level, score: &Score) {
        let Some(mut a) = self.ahead.take() else { return };
        if let Some(d) = &mut a.down {
            if let Some(next) = d.todo.pop_front() {
                let (at, worth, link) = (d.at, d.worth, d.link);
                if let Some((value, next)) = self.consider(l, &at, score, next)
                    && a.best.is_none_or(|b| value + worth > b.0)
                {
                    a.best = Some((value + worth, link, next));
                }
            } else {
                a.down = None;
            }
        } else if let Some(link) = a.links.pop_front() {
            a.down = self.gets_down(l, score, &a, link);
        } else {
            self.ahead = Some(a);
            self.thought_ahead();
            return;
        }
        self.ahead = Some(a);
    }

    /// What's come of it, by the time he's down or it's all been thought through.
    fn thought_ahead(&mut self) {
        let Some((_, link, next)) = self.ahead.take().and_then(|a| a.best) else { return };
        let next = Hands { shake: self.shake(), ..next };
        if let Some(h) = &mut self.hands {
            (h.link, self.next) = (link, Some(next));
        }
    }

    /// Down, with `link`, and rolling on it for a moment: nothing, if he falls or it doesn't come off.
    fn gets_down(&mut self, l: &Level, score: &Score, a: &Ahead, link: Link) -> Option<Down> {
        let mut h = Hands { link, shake: Shake::default(), ..a.hands };
        let (mut at, mut t, mut fell, mut down) = (a.from, 0.0, false, 0.0);
        let mut said = std::mem::take(&mut self.said);
        while t < 3.0 && down < if link.manual.is_some() && link.revert { 0.8 } else { 0.12 } && !fell {
            said.clear();
            let pad = h.press(l, &at);
            at.step(l, &pad, &mut said);
            fell = said.iter().any(|e| matches!(e.what, What::Fell(_)));
            t += DT;
            down = if at.rolling() { down + DT } else { 0.0 };
            if at.balance().is_some() && !at.in_air() {
                break;
            }
        }
        self.said = said;
        if fell || !at.rolling() || (link.manual.is_some() && at.balance().is_none()) {
            return None;
        }
        // What's already in the combo is worth keeping going; if he isn't nose first, he'd rather be.
        let combo = score.combo.len() as f32;
        let worth = if link.manual.is_some() { self.style.manual * (0.22 + 0.06 * combo.min(8.0)) } else { 0.0 } + if link.revert && link.manual.is_none() { -0.05 } else { 0.0 } - if at.nose_first() { 0.0 } else { 0.1 };
        Some(Down { at, link, worth, todo: self.likeliest(l, &at, self.tries[2]) })
    }

    /// On an edge: how he'll get off it, and with what.
    fn think_off(&mut self, l: &Level, s: &Skater, score: &Score) {
        let Some(h) = self.hands else { return };
        let State::Grind { rail, s: at, v, .. } = s.state else { return };
        let r = &l.rails[rail];
        let left = if v > 0.0 { r.long() - at } else { at };
        let mut best: Option<(f32, Hands)> = None;
        let mut said = std::mem::take(&mut self.said);
        // Ridden out; popped off near the end, straight or aside; or onto something else from it.
        let mut ways: Vec<(Option<f32>, f32, Option<Aim>)> = vec![(None, 0.0, None), (Some(0.35), 0.0, None), (Some(0.35), 1.0, None), (Some(0.35), -1.0, None)];
        if left > 4.0 {
            ways.extend([(Some(left * 0.45), 1.0, None), (Some(left * 0.45), -1.0, None)]);
        }
        for (off, aside, _) in ways {
            let mut h = Hands { off, aside, popped: true, link: Link::default(), air: Air::default(), shake: Shake::default(), ..h };
            h.aim.take = Take::Off;
            let run = |h: &Hands, said: &mut Vec<Event>| {
                let (mut q, mut h, mut t, mut fell, mut hang) = (*s, *h, 0.0f32, false, 0.0);
                while t < 4.0 && !fell && !q.rolling() {
                    said.clear();
                    let pad = h.press(l, &q);
                    q.step(l, &pad, said);
                    for e in said.iter() {
                        match e.what {
                            What::Fell(_) => fell = true,
                            What::Landed { hang: up, .. } => hang = up,
                            _ => {}
                        }
                    }
                    t += DT;
                }
                (q, t, fell || !q.rolling(), hang)
            };
            let (mut q, mut t, fell, hang) = run(&h, &mut said);
            if fell {
                continue;
            }
            let mut extra = 0.0;
            if off.is_some() && hang > 0.5 {
                h.air = self.tricks(score, hang, true);
                let (q2, t2, fell2, _) = run(&h, &mut said);
                if fell2 { h.air = Air::default() } else { (q, t, extra) = (q2, t2, 0.25) }
            }
            let value = self.promise(l, &q) + extra - 0.03 * t + 0.15 * self.luck.unit();
            if best.is_none_or(|b| value > b.0) {
                best = Some((value, h));
            }
        }
        self.said = said;
        if let Some((_, mut h)) = best {
            h.shake = self.shake();
            self.hands = Some(h);
        }
    }

    /// What he presses now, at `now` seconds: looking round, when there's something to decide.
    pub fn pad(&mut self, l: &Level, s: &Skater, score: &Score, now: f64) -> Pad {
        self.now = now;
        let sort = match s.state {
            State::Ground { .. } => 0,
            State::Air { .. } => 1,
            State::Grind { .. } => 2,
            State::Lip { .. } => 3,
            State::Down { .. } => 4,
        };
        if sort != self.was {
            self.thought_ahead();
            (self.was, self.thought, self.weighing, self.choosing) = (sort, false, None, None);
            if sort == 2
                && let Some(h) = self.hands
            {
                self.did(h.aim.name);
                self.went(false);
            }
        }
        match s.state {
            State::Ground { since, .. } => {
                // Down from one thing and on to the next.
                if self.hands.is_some_and(|h| h.popped) && since > 0.0 && (since > 0.03 || s.balance().is_some()) {
                    let link = self.hands.map_or(Link::default(), |h| h.link);
                    if self.next.is_some() && link.revert && link.manual.is_some() && s.balance().is_none() && since < 0.75 {
                        // Round first, then up on two wheels; what's next is from there.
                    } else {
                        self.hands = self.next.take();
                        self.looked = now - 0.3;
                    }
                }
                let wants = match &self.hands {
                    None => since > 0.05,
                    Some(h) if h.popped => false,
                    Some(h) => h.past && s.wound <= 0.0,
                };
                if self.weighing.as_ref().is_some_and(|w| self.sent.as_ref().is_none_or(|lie| lie.to != w.lie.to)) {
                    self.weighing = None;
                }
                if self.sent.is_some() {
                    self.choosing = None;
                }
                if self.choosing.is_some() {
                    self.choose(l, s, score);
                } else if self.weighing.is_some() && s.wound <= 0.0 && self.hands.is_some_and(|h| !h.popped) {
                    self.weigh(l);
                } else if wants {
                    self.think_anew(l, s, self.tries[0]);
                } else if self.sent.is_some() {
                    if now - self.looked > 0.3 && s.wound <= 0.0 {
                        self.think_anew(l, s, self.tries[1]);
                    }
                } else if now - self.looked > 0.4
                    && let Some(h) = self.hands.filter(|h| !h.popped && !h.past)
                {
                    // Is it still going to work, from here? If not, something else, if there's time for it.
                    self.looked = now;
                    let mut said = std::mem::take(&mut self.said);
                    let mut steady = h;
                    steady.shake = Shake { late: h.shake.late * 0.3, ..Shake::default() };
                    let end = play(l, s, &steady, &mut said);
                    self.said = said;
                    if !end.got || end.fell || end.hit.is_some() || self.minds && taken(l, &h.aim, soon_at(s, h.aim.at), &self.theirs) {
                        self.hands = Some(Hands { wait: true, ..h });
                        self.think_anew(l, s, self.tries[1]);
                    }
                }
            }
            State::Air { .. } => {
                let left = self.hands.map_or(0.0, |h| h.left(s));
                if self.hands.is_none() {
                    self.hands = Some(Hands { popped: true, ..Hands::new(Aim { take: Take::Off, at: s.p, way: flat_way(s.v), name: "" }, Air::default()) });
                }
                let hop = self.hands.is_some_and(|h| h.hopped && !h.popped);
                let to_edge = !hop && self.hands.is_some_and(|h| matches!(h.aim.take, Take::Edge { .. }));
                if !self.thought && !to_edge && !hop && left > 0.0 && left < 0.5 {
                    self.thought = true;
                    self.think_ahead(s);
                } else if self.ahead.is_some() {
                    self.think_on(l, score);
                } else if to_edge && left < -0.12 {
                    // It didn't take him: he's only coming down now.
                    if let Some(h) = &mut self.hands {
                        (h.aim.take, h.up) = (Take::Off, true);
                    }
                }
            }
            State::Grind { balance, .. } => {
                if !self.thought && balance.t > 0.12 {
                    self.thought = true;
                    self.think_off(l, s, score);
                    if let Some(h) = &mut self.hands {
                        h.aim.take = Take::Off;
                    }
                }
            }
            State::Lip { .. } => {}
            State::Down { .. } => (self.hands, self.next) = (None, None),
        }
        let Some(h) = &mut self.hands else { return Pad::default() };
        if let Some(lie) = &self.sent {
            h.on_along(lie, s);
        }
        let was = h.popped;
        let pad = h.press(l, s);
        let (up, aim) = (h.popped && !was, h.aim);
        if up {
            match aim {
                Aim { take: Take::Over { .. }, .. } => self.did("over"),
                Aim { take: Take::Stall { .. }, .. } => self.did("stall"),
                Aim { take: Take::Edge { .. }, .. } => {}
                Aim { name, .. } => self.did(name),
            }
            if !matches!(aim.take, Take::Edge { .. }) {
                self.went(matches!(aim.take, Take::Lip { .. } | Take::Over { .. }));
            }
        }
        pad
    }

    /// Where he'll be in so many steps, going on as he is: exactly, if nobody's in his way.
    fn soon(&mut self, l: &Level, s: &Skater, steps: usize) -> Skater {
        let (mut at, mut hands) = (*s, self.hands);
        let mut said = std::mem::take(&mut self.said);
        for _ in 0..steps {
            let pad = hands.as_mut().map_or_else(Pad::default, |h| {
                if let Some(lie) = &self.sent {
                    h.on_along(lie, &at);
                }
                h.press(l, &at)
            });
            said.clear();
            at.step(l, &pad, &mut said);
        }
        self.said = said;
        at
    }

    /// Sent somewhere: if the way he's going won't do, he starts weighing up the ways on (`Weighing`), from where he'll be when he's
    /// done.
    fn weigh_up(&mut self, l: &Level, s: &Skater, lie: &Arc<Lie>) {
        let was = self.hands.filter(|h| h.stop.is_some() && !h.popped && h.ahead > 0.0).map(|h| Hands { shake: Shake::default(), wait: false, ..h });
        if let Some(h) = was {
            let mut said = std::mem::take(&mut self.said);
            let (value, hit) = set_off(l, s, lie, lie.left([s.p[0], s.p[2]]), &h, &mut said);
            self.said = said;
            // He changes his mind for something better, not for something as good.
            if hit.is_none() && value > 0.6 * SENT_AHEAD * s.speed().max(2.0) {
                return;
            }
            if let Some(h) = &mut self.hands {
                h.wait = hit.is_some();
            }
        } else {
            self.take(going(lie, s, SENT_LOOKS[0]));
        }
        let at = self.soon(l, s, SENT_LEAD);
        let todo = was.map(|h| (h, f32::MAX)).into_iter().collect();
        self.weighing = Some(Weighing { lie: lie.clone(), from: lie.left([at.p[0], at.p[2]]), at, till: SENT_LEAD, todo, looks: 0, best: None });
    }

    /// A few more ways on played out. The way that gets him furthest with nothing run into is the one he takes, once they've all been
    /// tried or one's clean and nearly as good as it could be: looking near along the way there or far, braking round or not, and
    /// over what's low.
    fn weigh(&mut self, l: &Level) {
        let Some(mut w) = self.weighing.take() else { return };
        let mut said = std::mem::take(&mut self.said);
        for _ in 0..AT_A_TIME[0] {
            if w.todo.is_empty() && w.looks < SENT_LOOKS.len() {
                w.todo.push_back((going(&w.lie, &w.at, SENT_LOOKS[w.looks]), 0.75));
                w.looks += 1;
            }
            let Some((h, share)) = w.todo.pop_front() else { break };
            let (value, hit) = set_off(l, &w.at, &w.lie, w.from, &h, &mut said);
            if w.best.is_none_or(|b| value > b.0) {
                w.best = Some((value, h));
            }
            if hit.is_none() && value > share * SENT_AHEAD * w.at.speed().max(2.0) {
                (w.best, w.looks) = (Some((value, h)), SENT_LOOKS.len());
                w.todo.clear();
            } else if share == 0.75 {
                // The first along each look: what's in its way gone over, if it's low, and the same more carefully.
                if let Some((hit, way)) = hit.filter(|(at, way)| self.ground.low(*at, *way)) {
                    w.todo.extend(HOP_BEFORE.map(|t| (Hands { hop: Some(on(hit, way, -HOP_NEAR - t * w.at.speed())), ..h }, f32::MAX)));
                }
                if w.at.speed() > 2.5 {
                    w.todo.extend(SENT_MOST.map(|most| (Hands { tight: true, most, ..h }, f32::MAX)));
                }
            }
        }
        self.said = said;
        w.till -= 1;
        if w.till > 0 {
            self.weighing = Some(w);
        } else if let Some((_, h)) = w.best {
            self.take(h);
        }
    }

    /// The way on he's chosen, from where he's got to.
    fn take(&mut self, mut h: Hands) {
        h.shake = Shake { numb: 0.0, ..self.shake() };
        self.hands = Some(h);
        self.looked = self.now;
    }

    fn think_anew(&mut self, l: &Level, s: &Skater, tries: usize) {
        self.looked = self.now;
        if let Some(lie) = self.sent.clone() {
            self.weigh_up(l, s, &lie);
        } else {
            let mut till = tries.div_ceil(AT_A_TIME[usize::from(self.tries != TRIES[0])]);
            let mut at = self.soon(l, s, till);
            // Off the ground by then, he's no time for all that: it's now.
            if at.in_air() {
                (till, at) = (1, self.soon(l, s, 1));
            }
            self.choosing = Some(Choosing { at, till, todo: self.likeliest(l, &at, tries), best: None });
        }
    }

    /// The next of what he might do played out; and once he's where they were played out from, the best is what he does.
    fn choose(&mut self, l: &Level, s: &Skater, score: &Score) {
        let Some(mut c) = self.choosing.take() else { return };
        for _ in 0..c.todo.len().div_ceil(c.till) {
            let Some(next) = c.todo.pop_front() else { break };
            if let Some(got) = self.consider(l, &c.at, score, next)
                && c.best.is_none_or(|b| got.0 > b.0)
            {
                c.best = Some(got);
            }
        }
        c.till -= 1;
        if c.till > 0 {
            self.choosing = Some(c);
            return;
        }
        self.looked = self.now;
        if let Some((_, h)) = c.best {
            self.hands = Some(Hands { shake: self.shake(), ..h });
            return;
        }
        // Nothing from here: round what's in the way, toward somewhere open and not too far, and see from there.
        let here = [s.p[0], s.p[2]];
        let open = &plan().open;
        let i = self.luck.pick(open.len(), |i| { let d = (open[i][0] - here[0]).hypot(open[i][1] - here[1]); if d < 6.0 { 0.0 } else { (-d / 12.0).exp() } }).unwrap_or(0);
        let to = open[i].map(|x| x + self.luck.between(-2.0, 2.0));
        let at = self.ground.way(here, to).and_then(|w| w.into_iter().skip(1).find(|q| (q[0] - s.p[0]).hypot(q[1] - s.p[2]) > 1.5)).unwrap_or(to);
        // Not hard by anything (the way round's corners are as near as a man on foot goes): on his board he'd go along it and catch it.
        let mut at = [at[0], CLEAR_UP, at[1]];
        for _ in 0..4 {
            let (d, n, what) = l.apart(at);
            let away = flat(n, UP);
            if what.is_none() || d >= CLEAR || len(away) < 0.3 {
                break;
            }
            at = on(at, norm_or(away, UP), CLEAR - d + 0.1);
        }
        let at = [at[0], 0.0, at[2]];
        self.hands = Some(Hands::new(Aim { take: Take::Go, at, way: flat_way(sub(at, s.p)), name: "" }, Air::default()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::park::{PARK, plan};

    /// A run skated out: what happened, when, and where he was sixty times a second; his score, and what came of each combo.
    type Skated = (Vec<(f32, Event)>, Vec<Skater>, Score, Vec<crate::score::Banked>, Vec<Option<u16>>);

    fn skate(seed: u64, secs: f32, style: Style) -> Skated {
        let l = &*PARK;
        let starts = &plan().starts;
        let (at, h) = starts[seed as usize % starts.len()];
        let (mut s, mut who, mut score) = (Skater::new([at[0], 0.0, at[1]], h), Player::new(style, &crate::park::GROUND, seed), Score::default());
        let (mut all, mut was, mut banked, mut out, mut aims) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for k in 0..(secs / DT) as usize {
            let t = k as f32 * DT;
            let pad = who.pad(l, &s, &score, k as f64 * f64::from(DT));
            out.clear();
            s.step(l, &pad, &mut out);
            banked.extend(score.tick(&s, &out));
            s.lit = score.lit;
            all.extend(out.iter().map(|e| (t, *e)));
            if k % 2 == 0 {
                was.push(s);
                aims.push(who.hands.as_ref().and_then(|h| if let Take::Edge { rail, .. } = h.aim.take { Some(rail) } else { None }));
            }
        }
        (all, was, score, banked, aims)
    }

    /// How runs go, on the whole: what he falls for, how he spends his time, and what he goes for.
    #[test]
    #[ignore = "prints what a good many runs come to"]
    fn on_the_whole() {
        use std::collections::BTreeMap;
        for (style, name) in [(0.95f32, "good"), (0.8, "middling"), (0.6, "learning")] {
            let mut into = BTreeMap::new();
            let (mut falls, mut did, mut time, mut total, mut combos) = (BTreeMap::new(), BTreeMap::new(), [0usize; 5], Vec::new(), Vec::new());
            let runs = 12;
            let (mut onto, mut ledges) = (Vec::new(), (0usize, 0usize, 0usize));
            for seed in 0..runs {
                let (all, was, score, banked, aims) = skate(seed, 120.0, Style { skill: style, ..Style::ALL_ROUND });
                for (_, e) in &all {
                    if e.what == What::Bump || e.what == What::Fell(crate::body::Fell::Wall) {
                        let i = PARK.apart(e.at).2;
                        *into.entry(format!("{} {:.0} {:.0}", i.map_or("ground", |i| PARK.pieces[i].name), e.at[0] / 4.0, e.at[2] / 4.0)).or_insert(0) += 1;
                    }
                    match e.what {
                        What::Fell(w) => *falls.entry(format!("{w:?}")).or_insert(0) += 1,
                        What::Did(t) | What::On(t) => *did.entry(format!("{t:?}")).or_insert(0) += 1,
                        What::Vert | What::Over | What::Reverted | What::Bump => *did.entry(format!("({:?})", e.what)).or_insert(0) += 1,
                        _ => {}
                    }
                }
                if let Some((i, w)) = was.windows(2).enumerate().find(|(_, w)| inside(w[0].p) && !inside(w[1].p)) {
                    let (_, e) = all.iter().rfind(|(t, e)| *t <= i as f32 / 60.0 && !matches!(e.what, What::Kick | What::Bump)).unwrap();
                    println!("  seed {seed} skill {style}: out of the park at {:.1} s, {:?}, going {:?}, after {:?} at {:?}", i as f32 / 60.0, w[1].p, w[1].v, e.what, e.at);
                }
                for s in &was {
                    time[match s.state {
                        State::Air { .. } => 0,
                        State::Grind { .. } | State::Lip { .. } => 1,
                        State::Ground { manual: Some(_), .. } => 2,
                        State::Ground { .. } => 3,
                        State::Down { .. } => 4,
                    }] += 1;
                }
                // Onto an edge: how fast, and, onto a ledge's, from which side of it.
                for k in 9..was.len() {
                    if let (State::Grind { rail, .. }, false) = (was[k].state, matches!(was[k - 1].state, State::Grind { .. })) {
                        let r = &PARK.rails[rail];
                        onto.push(len(flat(was[k - 1].v, UP)));
                        if r.of == Of::Ledge && let Some(o) = r.open {
                            let before = was[k - 9].p;
                            let (s, _) = r.nearest(before);
                            ledges.0 += 1;
                            let v = flat_way(was[k - 1].v);
                            // Going out across it, or from well over the other side of it.
                            ledges.1 += usize::from(dot(v, o) > 0.17 || dot(sub(before, r.at(s)), o) < -0.3);
                            // And onto the edge beside the one he went for.
                            ledges.2 += usize::from(aims[k - 9].is_some_and(|a| usize::from(a) != rail));
                        }
                    }
                }
                total.push(score.total / 1000);
                if let Some(b) = banked.iter().find(|b| b.tricks > 40) {
                    println!("  seed {seed} skill {style}: {b:?}");
                }
                combos.extend(banked.iter().filter(|b| b.landed).map(|b| b.tricks));
            }
            let all: usize = time.iter().sum();
            println!("{name}: air {}% edge {}% manual {}% rolling {}% down {}%; falls a run {falls:?} of {runs}", time[0] * 100 / all, time[1] * 100 / all, time[2] * 100 / all, time[3] * 100 / all, time[4] * 100 / all);
            println!("  thousands {total:?}; combos {:.1} long, the longest {}", combos.iter().sum::<usize>() as f32 / combos.len() as f32, combos.iter().max().unwrap());
            onto.sort_by(f32::total_cmp);
            let q = |f: f32| onto.get(((onto.len() as f32 - 1.0) * f) as usize).copied().unwrap_or(0.0);
            println!("  onto edges {} times: {:.1} m/s on the whole, a tenth under {:.1}, a quarter under {:.1}, half under {:.1}; under 5 m/s {} times; onto a ledge {} times, from the wrong side of it {}; onto the one beside what he went for {}", onto.len(), onto.iter().sum::<f32>() / onto.len().max(1) as f32, q(0.1), q(0.25), q(0.5), onto.iter().filter(|v| **v < 5.0).count(), ledges.0, ledges.1, ledges.2);
            println!("  {did:?}");
            let mut into: Vec<_> = into.into_iter().collect();
            into.sort_by_key(|(_, n)| -n);
            println!("  into {:?}", &into[..into.len().min(14)]);
        }
    }

    /// How a run goes, said; and drawn from over the park, into `PMS_SKATE_OUT`.
    #[test]
    #[ignore = "prints a run"]
    fn a_run() {
        let seed = std::env::var("PMS_SKATE_SEED").ok().and_then(|s| s.parse().ok()).unwrap_or(1);
        let secs = 120.0;
        let began = std::time::Instant::now();
        let (all, was, score, banked, _) = skate(seed, secs, Style { skill: std::env::var("PMS_SKATE_SKILL").ok().and_then(|s| s.parse().ok()).unwrap_or(0.85), ..Style::ALL_ROUND });
        let took = began.elapsed().as_secs_f32();
        for w in was.windows(2).enumerate().filter(|(_, w)| w[1].p[1] > 3.3 && w[1].rolling() && w[1].up[1] > 0.9 && !(w[0].rolling() && w[0].up[1] > 0.9)) {
            println!("{:6.2} up on a deck at {:?}, from {:?} going {:?}", w.0 as f32 / 60.0, w.1[1].p, w.1[0].state, w.1[0].v);
        }
        for (t, e) in &all {
            if !matches!(e.what, What::Kick) {
                println!("{t:6.2}  {:5.1} {:4.1} {:5.1}  {:?}", e.at[0], e.at[1], e.at[2], e.what);
            }
        }
        let share = |f: &dyn Fn(&Skater) -> bool| 100.0 * was.iter().filter(|s| f(s)).count() as f32 / was.len() as f32;
        println!("air {:.0}%  edge {:.0}%  manual {:.0}%  rolling {:.0}%  down {:.0}%", share(&|s| s.in_air()), share(&|s| matches!(s.state, State::Grind { .. } | State::Lip { .. })), share(&|s| s.rolling() && s.balance().is_some()), share(&|s| s.rolling() && s.balance().is_none()), share(&|s| matches!(s.state, State::Down { .. })));
        println!("speed {:.1} m/s on the whole", was.iter().map(Skater::speed).sum::<f32>() / was.len() as f32);
        println!("{} points; combos {:?}", score.total, banked.iter().map(|b| (b.tricks, b.points, b.landed)).collect::<Vec<_>>());
        println!("{took:.2} s to work out {secs} s");
        let Ok(dir) = std::env::var("PMS_SKATE_OUT") else { return };
        let l = &*PARK;
        let (x0, z0, k, w, h) = (-68.0f32, -60.0f32, 10.0f32, 138 * 10, 116 * 10);
        let mut px = vec![0u8; w * h * 3];
        for j in 0..h {
            for i in 0..w {
                let (x, z) = (x0 + i as f32 / k, z0 + (h - 1 - j) as f32 / k);
                let g = l.look([x, 30.0, z], [x, -1.0, z]).map_or((0.0, 1.0), |h| (h.at[1], h.n[0] * 0.4 + h.n[1] * 0.8 + h.n[2] * 0.3));
                let c = ((40.0 + g.0 * 28.0) * g.1.clamp(0.3, 1.2)).clamp(0.0, 255.0) as u8;
                px[(j * w + i) * 3..][..3].copy_from_slice(&[c, c, c.saturating_add(8)]);
            }
        }
        let mut dot = |p: V3, c: [u8; 3], r: i32| {
            let (i, j) = (((p[0] - x0) * k) as i32, h as i32 - 1 - ((p[2] - z0) * k) as i32);
            for (a, b) in (-r..=r).flat_map(|a| (-r..=r).map(move |b| (a, b))) {
                if i + a >= 0 && i + a < w as i32 && j + b >= 0 && j + b < h as i32 {
                    px[((j + b) as usize * w + (i + a) as usize) * 3..][..3].copy_from_slice(&c);
                }
            }
        };
        for r in l.rails.iter().filter(|r| r.of != Of::Coping) {
            for n in 0..200 {
                dot(r.at(r.long() * n as f32 / 200.0), [200, 200, 90], 0);
            }
        }
        for s in &was {
            let c = match s.state {
                State::Ground { manual: Some(_), .. } => [90, 220, 120],
                State::Ground { .. } => [230, 230, 240],
                State::Air { .. } => [250, 120, 70],
                State::Grind { .. } | State::Lip { .. } => [255, 220, 40],
                State::Down { .. } => [230, 30, 60],
            };
            dot(s.p, c, 0);
        }
        let mut out = format!("P6\n{w} {h}\n255\n").into_bytes();
        out.extend(&px);
        std::fs::write(std::path::Path::new(&dir).join(format!("run-{seed}.ppm")), out).unwrap();
    }
}
