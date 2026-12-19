//! What he's done and what it's worth, as the games counted it: tricks strung together without a stop are one combo, worth all
//! their points times how many there are, banked when he rolls away from it and lost if he falls.

use crate::body::{DT, Event, Skater, State, What, feel};
use crate::tricks::{Sort, Trick, again, spun};

/// A trick in a combo: how far round he turned doing it, in half turns; how long he held it; and what it's come to.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Item {
    pub trick: Trick,
    pub halves: i32,
    pub held: f32,
    pub points: i64,
}

/// What came of a combo: how many tricks, what it was worth, and whether he rolled away.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Banked {
    pub tricks: usize,
    pub points: i64,
    pub landed: bool,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Score {
    pub total: i64,
    pub combo: Vec<Item>,
    /// The special gauge, 0 to 1; lit from when it's full till it's run down or he falls.
    pub gauge: f32,
    pub lit: bool,
    /// How many times he's landed each trick this run.
    landed: [u16; Trick::ALL.len()],
    /// Where in the combo this air began.
    air: usize,
}

impl Default for Score {
    fn default() -> Score {
        Score { total: 0, combo: Vec::new(), gauge: 0.0, lit: false, landed: [0; Trick::ALL.len()], air: 0 }
    }
}

impl Score {
    /// What the combo's worth so far: its tricks' points, and how many of them count.
    pub fn worth(&self) -> (i64, i64) {
        (self.combo.iter().map(|i| i.points).sum(), self.combo.len() as i64)
    }

    /// How often he's landed it this run.
    pub fn times(&self, t: Trick) -> u32 {
        u32::from(self.landed[t as usize]) + self.combo.iter().filter(|i| i.trick == t).count() as u32
    }

    /// A trick, done: what isn't done on the move is counted so too, by whoever has him do it.
    pub fn add(&mut self, trick: Trick) {
        let points = (trick.points() as f32 * again(self.times(trick))) as i64;
        self.combo.push(Item { trick, halves: 0, held: 0.0, points });
        self.gauge = (self.gauge + if self.lit { 0.02 } else { 0.035 + points.min(1500) as f32 / 9000.0 }).min(1.0);
        self.lit |= self.gauge >= 1.0;
    }

    /// A step of him, and what happened in it; what came of his combo, if it ended.
    pub fn tick(&mut self, s: &Skater, said: &[Event]) -> Option<Banked> {
        let mut came = None;
        self.gauge = (self.gauge - DT * if self.lit { 0.045 } else { 0.012 }).max(0.0);
        self.lit &= self.gauge > 0.3;
        for e in said {
            match e.what {
                What::Pop { .. } | What::Off | What::Vert | What::Over => self.air = self.combo.len(),
                What::Did(Trick::Ollie) => {}
                What::Did(t) | What::On(t) => self.add(t),
                What::Reverted => self.add(Trick::Revert),
                What::Landed { spun: by, .. } => {
                    // A bare ollie's one too, if it's all there was.
                    if self.air >= self.combo.len() {
                        self.add(Trick::Ollie);
                        self.air = self.combo.len() - 1;
                    }
                    let halves = (by.abs() / std::f32::consts::PI).round() as i32;
                    for i in &mut self.combo[self.air..] {
                        if matches!(i.trick.sort(), Sort::Flip | Sort::Grab | Sort::Pop) {
                            (i.halves, i.points) = (halves, (i.points as f32 * spun(by)) as i64);
                        }
                    }
                }
                What::Fell(_) => came = self.lose(),
                _ => {}
            }
        }
        // What's being held is worth more the longer it is.
        let holding = s.balance().map(|(t, _)| t).or(s.doing.filter(|d| d.trick.sort() == Sort::Grab && d.off.is_none()).map(|d| d.trick));
        if let Some(t) = holding {
            self.hold(t);
        }
        // Rolled away from it: banked.
        if let State::Ground { since, manual: None, revert: None } = s.state
            && since > feel::LINK + 0.02
        {
            came = came.or(self.bank());
        }
        came
    }

    /// A step more of what's being held, which is worth more the longer it is.
    pub fn hold(&mut self, t: Trick) {
        if let Some(i) = self.combo.last_mut().filter(|i| i.trick == t) {
            i.held += DT;
            if i.held > t.counts_after().max(t.takes() * 0.5) {
                i.points = i.points.max(1) + i64::from((i.held * 60.0) as i32 != ((i.held - DT) * 60.0) as i32) * (t.a_second() / 60).max(1);
            }
        }
    }

    /// The combo's his: rolled away from. None, if there isn't one.
    pub fn bank(&mut self) -> Option<Banked> {
        let (points, n) = self.worth();
        if n == 0 {
            return None;
        }
        for i in std::mem::take(&mut self.combo) {
            self.landed[i.trick as usize] = self.landed[i.trick as usize].saturating_add(1);
        }
        self.total += points * n;
        self.gauge = (self.gauge + 0.02 * n as f32).min(1.0);
        Some(Banked { tricks: n as usize, points: points * n, landed: true })
    }

    /// The combo's gone, and most of the gauge with it. None, if there wasn't one.
    pub fn lose(&mut self) -> Option<Banked> {
        let (points, n) = self.worth();
        (self.combo, self.gauge, self.lit) = (Vec::new(), self.gauge * 0.2, false);
        (n > 0).then_some(Banked { tricks: n as usize, points: points * n, landed: false })
    }
}
