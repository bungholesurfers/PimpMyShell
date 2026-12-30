//! How much of the PC other programs want, and how far what's here only to be looked at makes way for them (`Way`): the TwaTVs' streams,
//! Twaterama's, and the TV's channels.
//!
//! Two things tell. The program in front, when somebody's at it and it keeps the graphics card's 3D engine at work: a game, in a window
//! or filling the screen, or anything else that draws in three dimensions, all of which want to answer quickly. And how busy the
//! processors are with programs that aren't PimpMyShell's. Either is enough for them to go first, on the processors and on the card
//! (`Behind`), which costs nobody anything they'd see. When the program in front has little to spare besides, or the card's memory is
//! filling up (pressure.rs), the pictures come as small as they come (`Small`). Only memory running out stops them, which is pressure.rs's
//! to say.
//!
//! It takes two looks in a row, five seconds apart, to make way or more of it, and twenty seconds of less being wanted to take it
//! back: a loading screen, or a compile's pause, changes nothing (`Ease`).
//!
//! While Twaterama or the Media Pimper's window is in front, it's what somebody's looking at: nobody goes ahead of it.

use std::cmp::Ordering;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::FILETIME;
use windows::Win32::System::Threading::GetSystemTimes;

/// How far they make way.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default)]
pub enum Way {
    /// Nobody else needs the PC: everything's as good as the settings have it.
    #[default]
    Clear,
    /// Others go first. Nothing's drawn or played any differently.
    Behind,
    /// Others want about all there is: as small and as few frames as will do.
    Small,
}

impl Way {
    pub fn number(self) -> u8 {
        self as u8
    }

    pub fn of(number: u8) -> Way {
        [Way::Clear, Way::Behind, Way::Small].get(usize::from(number)).copied().unwrap_or_default()
    }
}

/// How much of a card's 3D engine the program in front has to keep busy to be one that's drawing in earnest.
pub const DRAWS: f32 = 0.2;
/// How much of it is at work, whoever with, when there's little left; and how much of the processors, with other programs.
const CARD_FULL: f32 = 0.7;
/// The same once they've made way for it: some of what was at work was theirs, and with that gone it isn't as if there were room again.
const CARD_STILL_FULL: f32 = 0.5;
const PROCESSORS_FULL: f32 = 0.45;
/// How much of the processors other programs have to be at for them to go first, whatever's in front.
const PROCESSORS_BUSY: f32 = 0.4;

/// What there was to see at a look.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Seen {
    /// How much of the 3D engine the program in front keeps busy, with somebody at it.
    pub front: f32,
    /// How much of it everybody does: only asked when the one in front does a good deal of it.
    pub card: f32,
    /// How much of the processors the programs that aren't PimpMyShell's are at.
    pub processors: f32,
    /// PimpMyShell's own is in front: Twaterama, or the Media Pimper's window.
    pub ours_in_front: bool,
}

impl Seen {
    /// How far that asks them to make way, who've made way as far as `at`.
    fn asks(self, at: Way) -> Way {
        let draws = self.front >= DRAWS;
        let full = if at == Way::Small { CARD_STILL_FULL } else { CARD_FULL };
        if self.ours_in_front {
            Way::Clear
        } else if draws && (self.card >= full || self.processors >= PROCESSORS_FULL) {
            Way::Small
        } else if draws || self.processors >= PROCESSORS_BUSY {
            Way::Behind
        } else {
            Way::Clear
        }
    }
}

const MORE_AFTER: Duration = Duration::from_secs(4);
const LESS_AFTER: Duration = Duration::from_secs(20);

/// What's asked for, followed no quicker than it should be.
#[derive(Default)]
pub struct Ease {
    at: Way,
    /// Since when it's been asked for otherwise, and whether that's more or less.
    since: Option<(Ordering, Instant)>,
}

impl Ease {
    pub fn step(&mut self, seen: Seen, now: Instant) -> Way {
        // What's in front now is known at once: there's no making somebody wait for what they've come back to.
        if seen.ours_in_front {
            *self = Ease::default();
            return self.at;
        }
        let asks = seen.asks(self.at);
        let which = asks.cmp(&self.at);
        if which == Ordering::Equal {
            self.since = None;
            return self.at;
        }
        let since = match self.since {
            Some((was, since)) if was == which => since,
            _ => {
                self.since = Some((which, now));
                now
            }
        };
        if now.duration_since(since) >= if which == Ordering::Greater { MORE_AFTER } else { LESS_AFTER } {
            (self.at, self.since) = (asks, None);
        }
        self.at
    }
}

/// How busy the processors are with other people's programs.
#[derive(Default)]
pub struct Processors {
    /// Their time idle and in all, at the last look; and PimpMyShell's programs', if that was looked at.
    last: Option<(u64, u64, Option<u64>)>,
}

impl Processors {
    /// Since the last look, out of all of them. PimpMyShell's own part is only worth asking after when they're busy, as it takes the
    /// list of every process there is; until it's been asked twice, it's as if there were none busy with anything.
    pub fn others(&mut self) -> f32 {
        let (mut idle, mut kernel, mut user) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
        if unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)) }.is_err() {
            return 0.0;
        }
        let ticks = |t: FILETIME| u64::from(t.dwHighDateTime) << 32 | u64::from(t.dwLowDateTime);
        // Kernel time has the idle time in it.
        let (idle, all) = (ticks(idle), ticks(kernel) + ticks(user));
        let Some((was_idle, was_all, was_ours)) = self.last else {
            self.last = Some((idle, all, None));
            return 0.0;
        };
        let passed = all.saturating_sub(was_all).max(1) as f32;
        let busy = 1.0 - idle.saturating_sub(was_idle) as f32 / passed;
        let ours = (busy >= PROCESSORS_BUSY).then(ours);
        self.last = Some((idle, all, ours));
        ours.zip(was_ours).map_or(0.0, |(now, was)| (busy - now.saturating_sub(was) as f32 / passed).max(0.0))
    }
}

/// How long PimpMyShell's programs that are running now have been at work, all together, in tenths of a microsecond.
fn ours() -> u64 {
    let ours = |name: &str| name.get(..3).is_some_and(|start| start.eq_ignore_ascii_case("pms"));
    crate::procs::Look::new().all().iter().filter(|p| ours(&p.name)).map(|p| p.times.0 + p.times.1).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(front: f32, card: f32, processors: f32) -> Seen {
        Seen { front, card, processors, ours_in_front: false }
    }

    #[test]
    fn how_far_they_make_way_goes_by_who_wants_the_pc_and_for_what() {
        assert_eq!(Seen::default().asks(Way::Clear), Way::Clear);
        assert_eq!(seen(0.05, 0.9, 0.1).asks(Way::Clear), Way::Clear, "the card's busy, but not with what's in front");
        assert_eq!(seen(0.0, 0.0, 0.9).asks(Way::Clear), Way::Behind, "a compile goes first, and that's all it needs");
        assert_eq!(seen(0.3, 0.4, 0.1).asks(Way::Clear), Way::Behind, "a game with plenty to spare");
        assert_eq!(seen(0.5, 0.95, 0.2).asks(Way::Clear), Way::Small, "one that has all the card gives");
        assert_eq!(seen(0.3, 0.4, 0.6).asks(Way::Clear), Way::Small, "one that has the processors");
        // Some of what the card was at was theirs, which has gone since: that's no sign of room.
        assert_eq!((seen(0.4, 0.6, 0.1).asks(Way::Behind), seen(0.4, 0.6, 0.1).asks(Way::Small)), (Way::Behind, Way::Small));
        assert_eq!(Seen { ours_in_front: true, ..seen(0.0, 0.0, 0.9) }.asks(Way::Small), Way::Clear, "Twaterama is what's being looked at");
    }

    #[test]
    fn its_quick_to_make_way_and_slow_to_come_back() {
        let (mut ease, t) = (Ease::default(), Instant::now());
        let at = |s: u64| t + Duration::from_secs(s);
        let (game, light, nothing) = (seen(0.6, 0.9, 0.3), seen(0.3, 0.4, 0.1), Seen::default());
        assert_eq!(ease.step(game, at(0)), Way::Clear, "one look is nothing yet");
        assert_eq!(ease.step(nothing, at(5)), Way::Clear);
        assert_eq!(ease.step(game, at(10)), Way::Clear);
        assert_eq!(ease.step(game, at(15)), Way::Small);
        assert_eq!(ease.step(nothing, at(20)), Way::Small, "a loading screen");
        assert_eq!(ease.step(game, at(25)), Way::Small);
        assert_eq!(ease.step(light, at(30)), Way::Small);
        assert_eq!(ease.step(nothing, at(45)), Way::Small);
        assert_eq!(ease.step(light, at(50)), Way::Behind, "less for twenty seconds: what's asked now");
        assert_eq!(ease.step(nothing, at(55)), Way::Behind);
        assert_eq!(ease.step(Seen { ours_in_front: true, ..nothing }, at(56)), Way::Clear, "Twaterama's back in front: at once");
    }

    #[test]
    fn a_way_is_the_same_once_its_been_told_as_a_number() {
        for way in [Way::Clear, Way::Behind, Way::Small] {
            assert_eq!(Way::of(way.number()), way);
        }
        assert_eq!(Way::of(9), Way::Clear);
    }

    /// `cargo test -p pms others::tests::this_pc -- --exact --ignored --nocapture`: what it sees here, for half a minute.
    #[test]
    #[ignore = "watches this PC"]
    fn this_pc() {
        let (mut processors, mut games, mut ease) = (Processors::default(), crate::games::Watch::default(), Ease::default());
        for _ in 0..10 {
            std::thread::sleep(Duration::from_secs(3));
            let began = Instant::now();
            let others = processors.others();
            let front = games.step(began);
            let took = began.elapsed();
            let seen = Seen { front: front.draws, card: front.card, processors: others, ours_in_front: front.ours };
            println!("{seen:?} asks {:?}, is {:?}; a game: {}; {:.2} ms", seen.asks(Way::Clear), ease.step(seen, began), front.game, took.as_secs_f64() * 1000.0);
        }
    }
}
