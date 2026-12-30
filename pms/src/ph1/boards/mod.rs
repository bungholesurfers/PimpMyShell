//! What's on while nothing plays: fourteen boards, nine seconds each. The first after a song has stopped is the one that says so; then the others
//! come round, one after another, from wherever that is. Six are in slates.rs; the rest have a file each (show.rs).
//!
//! In the pop-out they move the whole time. A set's draws itself up in a second or so and then holds still, so that a channel nobody's
//! playing anything to costs nothing.

mod bell;
mod hostage;
mod intro;
mod over;
mod ready;
mod stand;
mod tonight;
mod van;

use super::live::Camera;
use super::show::{Board, SET_UP, Today, UP};
use super::slates::{self, Slates};
use crate::feed::motion::Stage;
use crate::lang::ph1 as t;

/// How long each is up, and how long a set's takes to draw itself up, in ms.
pub(super) const UP_MS: i64 = (UP * 1000.0) as i64;
pub(super) const SET_UP_MS: i64 = (SET_UP * 1000.0) as i64;

/// Which board there is, and which of the times one's been up.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Turn {
    which: Which,
    nth: u32,
}

/// The six in slates.rs, by their numbers there, and those with a file of their own.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Which {
    Slate(i64),
    Bell,
    Ready,
    Hostage,
    Tonight,
    Intro,
    Over,
    Van,
    Stand,
}

/// How many there are.
#[cfg(test)]
pub(super) const ALL: usize = ROUND.len() + 1;

/// The order they come round in: all but the one that says a song's over.
const ROUND: [Which; 13] = [
    Which::Bell,
    Which::Slate(4),
    Which::Van,
    Which::Slate(1),
    Which::Hostage,
    Which::Slate(0),
    Which::Tonight,
    Which::Slate(3),
    Which::Ready,
    Which::Slate(2),
    Which::Intro,
    Which::Stand,
    Which::Slate(5),
];

impl Turn {
    /// The one that's up at `now`, and for how long it's been, in ms: `since` is when the last song stopped, or 0 if there's been none.
    pub fn at(now: i64, since: i64) -> (Turn, i64) {
        let gone = (now - since).max(0);
        let (nth, up) = (gone / UP_MS, gone % UP_MS);
        // Where they come round from is the moment's, so that whoever stops songs often doesn't always get the same few.
        let from = (since / 1000).max(0) + nth;
        let which = if since > 0 && nth == 0 { Which::Over } else { ROUND[(from % ROUND.len() as i64) as usize] };
        (Turn { which, nth: (since / 1000 + nth) as u32 }, up)
    }

    /// A number for it, of its own.
    pub fn number(self) -> u64 {
        u64::from(self.nth) << 1 | u64::from(self.which == Which::Over)
    }
}

/// What it says, where there's nothing but a set's own letters to say it in.
pub(super) fn said(turn: Turn) -> String {
    match turn.which {
        Which::Slate(n) => slates::said(n).0.to_string(),
        Which::Bell => format!("{} {}", t::BELL_1.t(), t::BELL_2.t()),
        Which::Ready => format!("{} {}", t::READY_1.t(), t::READY_2.t()),
        Which::Hostage => t::HOSTAGE.t().to_string(),
        Which::Tonight => format!("{} {}", t::TONIGHT.t(), t::TONIGHT_STAR.t()),
        Which::Intro => t::LONG_INTRO.t().to_string(),
        Which::Over => t::ITS_OVER.t().to_string(),
        Which::Van => t::VAN.t().to_string(),
        Which::Stand => t::STILL_AVAILABLE.t().to_string(),
    }
}

/// One that's up: whose turn it is, what draws it if it isn't a slate, and the date it was when it came.
type Up = (Turn, Option<Box<dyn Board>>, String);

/// What they're drawn with, and the one that's up.
#[derive(Default)]
pub(super) struct Boards {
    slates: Slates,
    up: Option<Up>,
}

impl Boards {
    /// A picture of `turn`'s, `t` seconds after it came up.
    pub fn draw(&mut self, s: &mut Stage, camera: &mut Camera, turn: Turn, t: f32) {
        let small = s.small();
        let t = if small { t.min(SET_UP) } else { t };
        if self.up.as_ref().is_none_or(|(was, ..)| *was != turn) {
            let board: Option<Box<dyn Board>> = match turn.which {
                Which::Slate(_) => None,
                Which::Bell => Some(Box::new(bell::new(small))),
                Which::Ready => Some(Box::new(ready::new(small))),
                Which::Hostage => Some(Box::new(hostage::new(small))),
                Which::Tonight => Some(Box::new(tonight::new(small))),
                Which::Intro => Some(Box::new(intro::new(small))),
                Which::Over => Some(Box::new(over::new(small))),
                Which::Van => Some(Box::new(van::new(small))),
                Which::Stand => Some(Box::new(stand::new(small))),
            };
            let date = if turn.which == Which::Hostage { crate::lastrun::todays_date() } else { String::new() };
            camera.anew();
            self.up = Some((turn, board, date));
        }
        match (turn.which, &mut self.up) {
            (Which::Slate(n), _) => slates::draw(s, &mut self.slates, n, t),
            (_, Some((_, Some(board), date))) => board.draw(s, camera, t, &Today { date, turn: turn.nth }),
            _ => {}
        }
    }
}
