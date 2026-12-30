//! When each of a feed's pictures is put up, so that each is on the screen for as long as the next (thread.rs's `Preview`).
//!
//! The card's clock ticks 60 times a second by a timer, on the sets' clock, not the display's. A picture put up the moment it's
//! ready reaches the screen at the compositor's next frame after that, and the compositor's frames are the display's refreshes:
//! at 240 Hz, a 60th of a second is four of them, and a picture put up a little earlier or later than the one before (a tick whose
//! work took longer, a timer that woke late, the timer and the display going at their own rates) is held for three of them, or five,
//! instead of four. That's the judder a steady ticker shows. So each picture is put up at a moment of the compositor's own: in the
//! middle of one of its frames (`PHASE`), the same number of refreshes after the one before (`Pace::slot`), as the compositor's
//! statistics have its frames (DCompositionGetStatistics, Windows 11's): a picture made early waits for it, and goes up in time for
//! the frame after.
//!
//! A display that isn't a multiple of 60 has the pictures held as evenly as it allows: at 144 Hz, 2.4 refreshes a picture, two and
//! three in turn (2, 3, 2, 3, 2), still 60 a second; at 50 Hz, one in six never shown. And where the display and the card's clock
//! go at a hair's different rates, as they always do, a picture is held one refresh more or less now and then, at the most once each
//! time the two have drifted a refresh apart (at 240 Hz and a display 0.01% off, every 40 s or so).
//!
//! The moment a picture's put up is kept within a window that's a tick long (`Pace::slot`), from a little after the tick it was
//! drawn on, whatever its work took: one that's taken longer than that goes up as soon as it's ready, a refresh late, and the next
//! goes on as before. With no statistics to be had (an older Windows, a session with no compositor), a picture goes up as soon as
//! it's ready, as it always did.

use std::time::Duration;

/// Where between two of the display's refreshes a picture's put up, as a share of one after the refresh the compositor's latest frame
/// was for. Measured on a fast display, each picture held as many refreshes as the next: a little more often so from
/// halfway to three quarters (63 to 67% of them) than nearer a refresh (52 to 60%); a thread woken by a timer is woken a little late.
const PHASE: f64 = 0.6;

/// How long after its tick's time, at the least, a picture's put up: what the origin's drawn is taken in a few ms before (thread.rs's
/// `TAKE_EARLY_US`), and the signal's work and the present are a ms or two; so its window, a tick long from here, ends well before the
/// tick after next, which a later picture would leave the card's clock too late for (measured: with the window a tick later, one tick
/// in twenty dropped on P&D, one in three on THC).
pub(crate) const LEAST_US: u64 = 8_000;

/// Whether a channel that draws all of its screen on each of the clock's ticks keeps up with them: sixty pictures a second, or an even thirty
/// for as long as they take too long to draw, or something else wants all of the PC (others.rs).
#[derive(Default)]
pub(crate) struct Keeping {
    /// How long its pictures have taken lately, in ms.
    took: f32,
    slow: bool,
}

impl Keeping {
    /// How long a picture may take, on average, for there to be sixty a second, in ms; and to be back to that once there weren't: there are
    /// 16.7 from one to the next, and the signal it goes through takes its own (analog.rs).
    const SLOW: f32 = 13.5;
    const QUICK: f32 = 10.0;

    /// Another's been drawn, in `ms`.
    pub(crate) fn drew(&mut self, ms: f32) {
        self.took += (ms - self.took) * 0.03;
        self.slow = self.took > if self.slow { Self::QUICK } else { Self::SLOW };
    }

    /// Whether there's to be one on the clock's tick `k`.
    pub(crate) fn on(&self, k: u64) -> bool {
        !self.slow && crate::pressure::way() < crate::others::Way::Small || k.is_multiple_of(2)
    }
}

/// The compositor's frames as its statistics have them: a refresh's start (in the performance counter's counts) and how long one is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Grid {
    pub start: i64,
    pub period: i64,
}

impl Grid {
    /// The compositor's latest frame it's done, as its statistics say: None where there are none.
    pub(crate) fn now() -> Option<Grid> {
        use windows::Win32::Graphics::DirectComposition::{COMPOSITION_FRAME_ID_COMPLETED, COMPOSITION_FRAME_STATS, DCompositionGetFrameId, DCompositionGetStatistics};
        // SAFETY: plain questions of this session's compositor.
        let done = unsafe { DCompositionGetFrameId(COMPOSITION_FRAME_ID_COMPLETED) }.ok()?;
        let mut s = COMPOSITION_FRAME_STATS::default();
        unsafe { DCompositionGetStatistics(done, &mut s, 0, None, None) }.ok()?;
        (s.framePeriod > 0 && s.targetTime > 0).then_some(Grid { start: s.targetTime as i64, period: s.framePeriod as i64 })
    }

    /// How many refreshes each picture's to be held, `tick` counts being a 60th of a second: where the display's rate is a multiple of
    /// 60 that DXGI holds a picture for (60, 120, 180 and 240 Hz), as many as that is; otherwise none (0), the pictures going up as
    /// soon as they're put up, at their moments.
    pub(crate) fn held(self, tick: i64) -> u32 {
        let per = tick as f64 / self.period as f64;
        if (per - per.round()).abs() < 0.01 && (1.0..=4.0).contains(&per.round()) { per.round() as u32 } else { 0 }
    }

    /// The moment `PHASE` into the compositor's frame `j` from its `start`.
    fn at(self, j: i64) -> i64 {
        self.start + j * self.period + (PHASE * self.period as f64) as i64
    }

    /// Which of its frames' moments (`at`) is nearest `t`.
    fn nearest(self, t: i64) -> i64 {
        ((t - self.at(0)) as f64 / self.period as f64).round() as i64
    }
}

/// A feed's pictures paced onto the display: the last one's tick's time and the moment it was put up at (in the performance
/// counter's counts), and what's owed of a refresh, for a display that isn't a multiple of 60.
#[derive(Default)]
pub(crate) struct Pace {
    last: Option<(i64, i64)>,
    owed: f64,
}

impl Pace {
    /// When the picture whose tick's time was `due` (performance counter counts) is to be put up, on `grid`, a 60th of a second being
    /// `tick` counts: the moment the last was put up at, as many refreshes on as a picture's to be held (`owed`, so that a display
    /// that isn't a multiple of 60 has them in turn), kept within a tick from `due` plus `least`. Each refresh it's had to be moved
    /// by is a picture held one less or one more.
    pub(crate) fn slot(&mut self, grid: Grid, due: i64, least: i64, tick: i64) -> i64 {
        let (lo, hi) = (due + least, due + least + tick);
        // Refreshes a picture: a whole number, where the display's rate is as near a multiple of 60 as displays are (each one's a
        // hair off, which the window sees to); otherwise as it is, given in turn.
        let per = tick as f64 / grid.period as f64;
        let per = if (per - per.round()).abs() < 0.01 { per.round() } else { per };
        let j = match self.last {
            // As many refreshes on from the last as ticks have gone (one, but for a tick dropped), given in turn.
            Some((was, last)) if due > was && due - was <= 60 * tick => {
                let owed = self.owed + ((due - was) as f64 / tick as f64).round() * per;
                let steps = owed.floor();
                self.owed = owed - steps;
                grid.nearest(last) + steps as i64
            }
            // The first, or after a while with none to put up: in the middle of its window, leaving a refresh below it for a display
            // that isn't a multiple of 60, whose pictures given two refreshes and three in turn wander a refresh's width.
            _ => {
                self.owed = 0.0;
                grid.nearest(lo + (tick + grid.period) / 2)
            }
        };
        // Within its window: a refresh at a time, so that a picture's held one more or one less, never more than that at once.
        let mut j = j;
        while grid.at(j) < lo {
            j += 1;
        }
        while grid.at(j) >= hi && grid.at(j - 1) >= lo {
            j -= 1;
        }
        let at = grid.at(j);
        self.last = Some((due, at));
        at
    }
}

/// Waits till the performance counter's `at`, on `timer` (to the hundred microseconds), if it hasn't come.
pub(crate) fn until(at: i64, sleep: impl Fn(u64)) {
    let (now, per_second) = (super::thread::qpc(), super::thread::qpf());
    if at > now && per_second > 0 {
        let us = ((at - now) as i128 * 1_000_000 / per_second as i128) as u64;
        sleep(us.min(Duration::from_millis(40).as_micros() as u64));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A picture that's slow now and then costs nothing; a while of them, and it's every other tick, until they've been quick for as long.
    #[test]
    fn a_channel_that_cant_keep_up_goes_at_an_even_thirty_until_it_can() {
        let mut k = Keeping::default();
        let rate = |k: &Keeping| (0..60).filter(|t| k.on(*t)).count();
        (0..600).for_each(|i| k.drew(if i % 60 == 0 { 40.0 } else { 7.0 }));
        assert_eq!(rate(&k), 60);
        (0..200).for_each(|_| k.drew(18.0));
        assert_eq!(rate(&k), 30);
        (0..200).for_each(|_| k.drew(11.5));
        assert_eq!(rate(&k), 30, "not back and forth");
        (0..200).for_each(|_| k.drew(8.0));
        assert_eq!(rate(&k), 60);
    }

    /// What pacing a picture costs the feeds' thread, in its own cycles: asking the compositor where its frames are, and the thread
    /// put above the sets and back for the wait. (The wait itself is the timer's, and costs a wake.)
    #[test]
    #[ignore = "measures"]
    fn what_pacing_a_picture_costs() {
        use windows::Win32::System::{Threading::GetCurrentThread, WindowsProgramming::QueryThreadCycleTime};
        let cycles = || {
            let mut c = 0u64;
            let _ = unsafe { QueryThreadCycleTime(GetCurrentThread(), &mut c) };
            c
        };
        let n = 2000;
        let began = cycles();
        let mut got = 0;
        for _ in 0..n {
            got += usize::from(Grid::now().is_some());
        }
        let asked = (cycles() - began) as f64 / f64::from(n);
        let began = cycles();
        for _ in 0..n {
            drop(super::super::thread::above_the_sets());
        }
        let above = (cycles() - began) as f64 / f64::from(n);
        println!("the compositor's frames asked: {asked:.0} cycles ({got} of {n} answered); the thread above the sets and back: {above:.0} cycles");
    }

    /// A display at `hz`, a picture made each 60th on a clock going `drift` times as fast as it should, and each picture's work
    /// taking `work(i)` of a 60th: how many refreshes each picture's held.
    fn held(hz: f64, drift: f64, frames: usize, work: impl Fn(usize) -> f64) -> Vec<i64> {
        let per_second = 10_000_000i64;
        let period = (per_second as f64 / hz).round() as i64;
        let tick = (per_second as f64 / 60.0).round() as i64;
        let grid = Grid { start: 123_457, period };
        let mut pace = Pace::default();
        let mut shown = Vec::new();
        for i in 0..frames {
            let due = 1_000_000 + (i as f64 * tick as f64 / drift) as i64;
            let ready = due + (work(i) * tick as f64) as i64;
            let at = pace.slot(grid, due, 80_000, tick).max(ready);
            // Taken in at the compositor's next frame after it's put up.
            shown.push((at - grid.start).div_euclid(period) + 1);
        }
        shown.windows(2).map(|w| w[1] - w[0]).collect()
    }

    #[test]
    fn each_picture_is_held_as_long_as_the_next() {
        // At 240 Hz, four each, however long each tick's work takes within its window.
        let wobbly = |i: usize| [0.05, 0.3, 0.1, 0.33, 0.2][i % 5];
        assert!(held(240.0, 1.0, 600, wobbly).iter().all(|h| *h == 4), "{:?}", held(240.0, 1.0, 40, wobbly));
        // At 60 Hz, one each; at 120, two.
        assert!(held(60.0, 1.0, 600, wobbly).iter().all(|h| *h == 1));
        assert!(held(120.0, 1.0, 600, wobbly).iter().all(|h| *h == 2));
        // At 144 Hz, two and three in turn, twelve every five: still 60 a second.
        let h = held(144.0, 1.0, 600, wobbly);
        assert!(h.iter().all(|h| (2..=3).contains(h)), "{h:?}");
        assert!(h.windows(5).all(|w| w.iter().sum::<i64>() == 12), "{h:?}");
        // A display and a clock a hair apart: now and then one held a refresh more, or less, and never two in a row.
        for drift in [1.0001, 0.9999] {
            let h = held(240.0, drift, 8000, wobbly);
            let odd: Vec<usize> = h.iter().enumerate().filter(|(_, h)| **h != 4).map(|(i, _)| i).collect();
            assert!(!odd.is_empty() && odd.len() <= 4, "{drift}: {odd:?}");
            assert!(h.iter().all(|h| (3..=5).contains(h)), "{drift}");
            assert!(odd.windows(2).all(|w| w[1] - w[0] > 1000), "{drift}: {odd:?}");
        }
        // A tick whose work took too long goes up late, and the next as before: the one before held longer, it held less.
        let h = held(240.0, 1.0, 100, |i| if i == 50 { 1.5 } else { 0.1 });
        let odd: Vec<i64> = h.iter().copied().filter(|h| *h != 4).collect();
        assert!(odd.len() == 2 && odd[0] > 4 && odd.iter().sum::<i64>() == 8, "{h:?}");
    }
}
