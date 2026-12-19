//! The park made ready to draw, on a thread of its own, before anybody's shown it: the level, where there's to walk in it, its faces
//! and the city's, and the game played from where it begins up to now. It takes a third of a second on a quiet PC, and a second or
//! more on one that's just started: on the set's own thread, the static it tuned in with stood still that long. A set that's ahead
//! of it shows how it's getting on (`done`, look.rs's `making`), and what's made is kept for as long as PimpMyShell runs.

use std::sync::LazyLock;
use std::sync::atomic::{AtomicU8, Ordering};

/// How far it is: not begun; so many of `STEPS` done, and one; or made.
static FAR: AtomicU8 = AtomicU8::new(0);
const MADE: u8 = u8::MAX;

/// What's made, in order, and how much of it all each is, in hundredths, about.
const STEPS: [(fn(), u8); 5] = [
    (|| { LazyLock::force(&pms_skate::park::GROUND); }, 50),
    (|| { LazyLock::force(&super::park::PARK); }, 8),
    (|| { LazyLock::force(&super::city::CITY_SET); }, 2),
    (|| { LazyLock::force(&super::city::MOSAICS); }, 10),
    // Played up to now last, so that it's the least behind when it's first shown.
    (|| drop(super::frame_at(super::super::When::now().now_ms as i64, &super::Ask::default())), 30),
];

/// Begun, if it hasn't been: as soon as there's a set that's tuning in to it.
pub(crate) fn begin() {
    if FAR.compare_exchange(0, 1, Ordering::AcqRel, Ordering::Acquire).is_err() {
        return;
    }
    let make = || {
        // Made, however it ends: what panics here panics again where it's drawn, and says so there.
        struct Done;
        impl Drop for Done {
            fn drop(&mut self) {
                FAR.store(MADE, Ordering::Release);
            }
        }
        let _done = Done;
        let began = std::time::Instant::now();
        for (i, (step, _)) in STEPS.iter().enumerate() {
            step();
            FAR.store(i as u8 + 2, Ordering::Release);
        }
        crate::log(format!("Number One: the skate park made ready in {} ms", began.elapsed().as_millis()));
    };
    if std::thread::Builder::new().name("ptv-park".into()).spawn(make).is_err() {
        // No thread to be had: made where it's drawn, as it's wanted.
        FAR.store(MADE, Ordering::Release);
    }
}

/// How much of it's made, in hundredths, while it's being made (and it's begun, if it wasn't); none once it's all there.
pub(crate) fn done() -> Option<u8> {
    // A test draws it as it is, whatever else has been.
    if cfg!(test) {
        return None;
    }
    begin();
    match FAR.load(Ordering::Acquire) {
        MADE => None,
        far => Some(STEPS[..usize::from(far.max(1) - 1).min(STEPS.len())].iter().map(|(_, much)| much).sum()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What's made comes to all of it.
    #[test]
    fn the_steps_come_to_a_hundred() {
        assert_eq!(STEPS.iter().map(|(_, much)| u32::from(*much)).sum::<u32>(), 100);
    }
}
