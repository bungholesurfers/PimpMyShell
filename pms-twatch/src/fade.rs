//! A stream's sound coming and going, never at once: it comes up quickly and settles (`rise`, easing out along a circle), and goes slowly
//! at first and then quickly (`fall`, easing in exponentially). It comes up from when the player's playing, not from when it was asked for,
//! as it's a moment in between; and again whenever what's played starts anew with its sound on.
//!
//! What asks may ask again before it's done: whatever's asked last goes on from the loudness it's got to.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// How long it takes to come, and to go.
const COMES: Duration = Duration::from_millis(1200);
const GOES: Duration = Duration::from_millis(600);
/// How often it's a little louder, or less so.
const EVERY: Duration = Duration::from_millis(10);

/// easeOutCirc.
fn rise(t: f32) -> f32 {
    (1.0 - (t.clamp(0.0, 1.0) - 1.0).powi(2)).max(0.0).sqrt()
}

/// How much is left as it goes: one less easeInExpo.
fn fall(t: f32) -> f32 {
    if t <= 0.0 { 1.0 } else { 1.0 - (10.0 * t.min(1.0) - 10.0).exp2() }
}

pub(crate) struct Fade {
    /// Whether it's to be heard, as was last asked.
    on: AtomicBool,
    /// Goes up with each thing asked: whoever's at an earlier one leaves off.
    turn: AtomicU32,
    /// How far it's come, 0 to 1, and how loud that is of all it could be: `f32`s, as bits.
    level: AtomicU32,
    volume: AtomicU32,
    /// Held while it's being let be heard, or silenced for good: not both at once.
    pub(crate) hands: Mutex<()>,
}

impl Fade {
    pub(crate) fn new() -> Fade {
        Fade { on: AtomicBool::new(false), turn: AtomicU32::new(0), level: AtomicU32::new(0), volume: AtomicU32::new(1.0f32.to_bits()), hands: Mutex::new(()) }
    }

    /// How loud the player's to be just now, 0 to 1.
    pub(crate) fn loudness(&self) -> f64 {
        f64::from(f32::from_bits(self.level.load(Ordering::Acquire)) * f32::from_bits(self.volume.load(Ordering::Acquire)))
    }

    /// How loud it's to be, 0 to 100, with its sound on.
    pub(crate) fn set_volume(&self, percent: u32) {
        self.volume.store((percent.min(100) as f32 / 100.0).to_bits(), Ordering::Release);
    }

    pub(crate) fn is_on(&self) -> bool {
        self.on.load(Ordering::Acquire)
    }

    /// To be heard from now on, or no longer: which turn that is, for `follow`.
    pub(crate) fn ask(&self, on: bool) -> u32 {
        self.on.store(on, Ordering::Release);
        self.turn.fetch_add(1, Ordering::AcqRel).wrapping_add(1)
    }

    /// The same again, from nothing, if it's still to be heard: which turn that is. Whatever's asked at the same moment goes before it.
    pub(crate) fn again(&self) -> Option<u32> {
        let turn = self.turn.load(Ordering::Acquire);
        if !self.is_on() || self.turn.compare_exchange(turn, turn.wrapping_add(1), Ordering::AcqRel, Ordering::Acquire).is_err() {
            return None;
        }
        self.start_silent();
        Some(turn.wrapping_add(1))
    }

    /// Something else has been asked since `turn`.
    pub(crate) fn is_past(&self, turn: u32) -> bool {
        self.turn.load(Ordering::Acquire) != turn
    }

    /// From nothing again.
    fn start_silent(&self) {
        self.level.store(0.0f32.to_bits(), Ordering::Release);
    }

    /// Goes where `turn` asked, a step at a time, `set` having each done, once it's `ready`: false if something else was asked
    /// meanwhile, or it's `over`.
    pub(crate) fn follow(&self, turn: u32, set: impl Fn(f64), ready: impl Fn() -> bool, over: impl Fn() -> bool) -> bool {
        let on = self.is_on();
        while on && !ready() {
            if self.is_past(turn) || over() {
                return false;
            }
            std::thread::sleep(EVERY);
        }
        let (from, began, takes) = (f32::from_bits(self.level.load(Ordering::Acquire)), Instant::now(), if on { COMES } else { GOES });
        loop {
            let t = began.elapsed().as_secs_f32() / takes.as_secs_f32();
            if self.is_past(turn) || over() {
                return false;
            }
            let level = if on { from + (1.0 - from) * rise(t) } else { from * fall(t) };
            self.level.store(level.to_bits(), Ordering::Release);
            set(self.loudness());
            // (Nothing's left to be heard of one that was silent already.)
            if t >= 1.0 || (!on && from <= 0.0) {
                return true;
            }
            std::thread::sleep(EVERY);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[test]
    fn it_comes_up_at_once_and_settles_and_goes_slowly_and_then_at_once() {
        assert_eq!((rise(0.0), rise(1.0), fall(0.0), fall(1.0)), (0.0, 1.0, 1.0, 0.0));
        assert!((rise(0.5) - 0.866).abs() < 0.001 && (fall(0.5) - 0.969).abs() < 0.001, "{} {}", rise(0.5), fall(0.5));
        for i in 0..100 {
            let (t, next) = (i as f32 / 100.0, (i + 1) as f32 / 100.0);
            assert!(rise(next) >= rise(t) && fall(next) <= fall(t));
        }
    }

    #[test]
    fn a_new_start_of_the_stream_never_has_a_silenced_one_heard() {
        let fade = Fade::new();
        assert_eq!(fade.again(), None);
        let up = fade.ask(true);
        assert!(fade.follow(up, |_| {}, || true, || false));
        let again = fade.again().unwrap();
        assert!(fade.is_past(up) && !fade.is_past(again) && fade.loudness() == 0.0, "it comes up from nothing");
        let down = fade.ask(false);
        assert!(fade.again().is_none() && !fade.is_past(down), "and what silences it goes on");
    }

    #[test]
    fn it_ends_as_loud_as_its_told_and_then_silent() {
        let (fade, heard) = (Fade::new(), RefCell::new(Vec::new()));
        fade.set_volume(50);
        let up = fade.ask(true);
        assert!(fade.follow(up, |v| heard.borrow_mut().push(v), || true, || false));
        let louder = heard.take();
        assert!(louder[0] < 0.25 && louder.last() == Some(&0.5) && louder.is_sorted(), "{louder:?}");
        let down = fade.ask(false);
        assert!(fade.follow(down, |v| heard.borrow_mut().push(v), || true, || false));
        assert_eq!(heard.take().last(), Some(&0.0));
    }

    #[test]
    fn what_was_asked_before_leaves_off() {
        let fade = Fade::new();
        let first = fade.ask(true);
        let second = fade.ask(false);
        assert!(fade.is_past(first) && !fade.is_past(second));
        assert!(!fade.follow(first, |_| panic!("not its turn"), || true, || false));
    }
}
