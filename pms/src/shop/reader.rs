//! The meter reader (`Item::Reader`), the daemon's half: he's there once a day, reads what's on the taskbar's meters, and leaves a card. If
//! there's nobody in when he comes, he goes by last time's. The taskbar has his walk (pms-tap's crab.rs).
//!
//! When he's next due, how often he's been and what he read are on his receipt (shelf.rs), and nowhere else: they go back with him.

use std::sync::atomic::{AtomicI64, Ordering};

use super::{Item, shelf};
use crate::lang::shop as t;
use crate::notices::{self, Notice};

/// How soon after he's bought he's there, and how long till the next time, in seconds; and how long till he tries again where he couldn't.
const SOON: i64 = 10;
const NEXT: (u64, u64) = (20 * 3600, 28 * 3600);
const AGAIN: i64 = 5 * 60;
/// How long he's ever about.
const LONGEST: i64 = 3 * 60;

/// How many times he's been.
static TIMES: AtomicI64 = AtomicI64::new(0);

pub(super) fn times() -> i64 {
    TIMES.load(Ordering::Relaxed)
}

/// What he has written down.
#[derive(Clone, Default, PartialEq, Debug)]
struct Round {
    times: i64,
    /// When he's next due, in ms on the wall clock; 0, as soon as he can be.
    due: i64,
    /// Each meter's name, and what it said.
    read: Vec<(String, u32)>,
}

impl Round {
    /// As it's on his receipt: `times due|name 4|name 61`.
    fn written(&self) -> String {
        let read: String = self.read.iter().map(|(name, n)| format!("|{} {n}", name.replace(['|', '\n', '\r'], " "))).collect();
        format!("{} {}{read}", self.times, self.due)
    }

    fn of(text: &str) -> Round {
        let mut parts = text.split('|');
        let mut first = parts.next().unwrap_or_default().split_whitespace().map(|n| n.parse::<i64>().unwrap_or(0).max(0));
        Round { times: first.next().unwrap_or(0), due: first.next().unwrap_or(0), read: readings(parts) }
    }

    /// What he's left a card saying: `est` if he's only guessed.
    fn said(&self) -> String {
        self.read.iter().map(|(name, n)| format!("{name} {n}.")).collect::<Vec<_>>().join(" ")
    }
}

/// `name 61` each: the name, and the figure after its last space.
fn readings<'a>(all: impl Iterator<Item = &'a str>) -> Vec<(String, u32)> {
    all.filter_map(|r| r.trim().rsplit_once(' ')).filter_map(|(name, n)| Some((name.trim().to_string(), n.parse().ok()?))).filter(|(name, _)| !name.is_empty()).take(8).collect()
}

/// How things are, for him.
pub(crate) struct Day<'a> {
    pub bought: bool,
    /// The TV he comes out of, and whether most of the meters are to its right.
    pub set: Option<(&'a str, bool)>,
    /// Whether there's somebody to let him in; and whether the taskbar's to be seen, and nobody else out on it.
    pub home: bool,
    pub clear: bool,
}

#[derive(Default)]
pub(crate) struct Watch {
    round: Option<Round>,
    /// When he went in, while he's about.
    in_since: Option<i64>,
    /// He came while nobody was there.
    missed: bool,
}

impl Watch {
    /// Whether he's about: nobody else goes for a walk meanwhile.
    pub fn about(&self) -> bool {
        self.in_since.is_some()
    }

    /// Has him come, and hears what he read: the card he leaves, if he has. `tell` is the taskbar.
    pub fn look(&mut self, day: &Day, now: i64, tell: impl Fn(&str) -> Result<String, String>) -> Option<Notice> {
        if !day.bought {
            if self.in_since.take().is_some() {
                let _ = tell("crab home");
            }
            if self.round.take().is_some() {
                TIMES.store(0, Ordering::Relaxed);
            }
            self.missed = false;
            return None;
        }
        let round = self.round.get_or_insert_with(|| {
            let mut r = Round::of(&shelf::on_the_receipt(Item::Reader));
            if r.due == 0 {
                r.due = now + SOON * 1000;
            }
            r
        });
        // The clock's been put forward and back again since, say: never longer than it could be.
        round.due = round.due.min(now + NEXT.1 as i64 * 1000);
        TIMES.store(round.times, Ordering::Relaxed);
        if let Some(since) = &mut self.in_since {
            *since = now.min(*since);
            let since = *since;
            if now - since < 2000 || (tell("crab state").is_ok_and(|s| s != "in") && now - since < LONGEST * 1000) {
                return None;
            }
            self.in_since = None;
            let read = tell("crab read").ok().filter(|s| !s.starts_with("error")).map(|s| readings(s.lines())).unwrap_or_default();
            if read.is_empty() {
                // Sent off before he'd got to any.
                round.due = now + AGAIN * 1000;
                return None;
            }
            round.read = read;
            return Some(self.been(now, false));
        }
        if now < round.due {
            return None;
        }
        if !day.home {
            self.missed = true;
            return None;
        }
        if std::mem::take(&mut self.missed) && !round.read.is_empty() {
            return Some(self.been(now, true));
        }
        let (true, Some((set, right))) = (day.clear, day.set) else { return None };
        crate::tray::reader_art();
        match tell(&format!("crab out {} {} 0 reader", pms_tap::ipc::quote(set), if right { "right" } else { "left" })) {
            Ok(said) if !said.starts_with("error") => self.in_since = Some(now),
            // (What's bought isn't said in the logs.)
            Ok(e) | Err(e) => {
                round.due = now + AGAIN * 1000;
                crate::log(format!("H$N: somebody couldn't get in: {}", e.trim_start_matches("error: ")));
            }
        }
        None
    }

    /// That's him done for the day: the card he leaves.
    fn been(&mut self, now: i64, guessed: bool) -> Notice {
        let round = self.round.get_or_insert_default();
        round.times += 1;
        round.due = now + crate::update::random_secs(NEXT) as i64 * 1000;
        TIMES.store(round.times, Ordering::Relaxed);
        shelf::write_on_the_receipt(Item::Reader, round.written());
        let (title, text) = if guessed { (t::READER_MISSED, t::READER_MISSED_TEXT) } else { (t::READER_TITLE, t::READER_TEXT) };
        notices::from_the_shop(notices::METERS_READ, title.t().into(), text.with(&[("read", &round.said())]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[test]
    fn his_receipt_says_what_he_wrote() {
        let r = Round { times: 3, due: 1_800_000_000_000, read: vec![("CPU".into(), 4), ("Disk C:".into(), 61)] };
        assert_eq!(Round::of(&r.written()), r);
        assert_eq!(r.said(), "CPU 4. Disk C: 61.");
        assert_eq!(Round::of(""), Round::default());
        assert_eq!(Round::of("x y|nothing|CPU 7"), Round { read: vec![("CPU".into(), 7)], ..Round::default() });
    }

    #[test]
    fn he_comes_once_a_day_and_goes_by_last_time_where_nobodys_in() {
        let _turn = shelf::tests::RECEIPTS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let said = RefCell::new(Vec::new());
        let state = RefCell::new("out");
        let tell = |line: &str| {
            said.borrow_mut().push(line.to_string());
            Ok(match line { "crab state" => state.borrow().to_string(), "crab read" => "CPU 4\nRAM 61".into(), _ => "there he goes".into() })
        };
        let day = Day { bought: true, set: Some(("TV", true)), home: true, clear: true };
        let mut w = Watch { round: Some(Round { due: 5000, ..Round::default() }), ..Watch::default() };
        assert!(w.look(&day, 4000, tell).is_none() && said.borrow().is_empty(), "not yet");
        assert!(w.look(&Day { clear: false, ..day }, 6000, tell).is_none() && said.borrow().is_empty(), "somebody else is out");
        assert!(w.look(&day, 7000, tell).is_none() && w.about());
        assert_eq!(*said.borrow(), ["crab out TV right 0 reader"]);
        assert!(w.look(&day, 10_000, tell).is_none(), "he's still at it");
        *state.borrow_mut() = "in";
        let card = w.look(&day, 20_000, tell).expect("he's left a card");
        assert!(card.body.contains("CPU 4. RAM 61.") && !w.about(), "{}", card.body);
        let due = w.round.as_ref().unwrap().due;
        assert!((20 * 3600 * 1000..=28 * 3600 * 1000).contains(&(due - 20_000)));
        assert!(w.look(&Day { home: false, ..day }, due, tell).is_none());
        let card = w.look(&day, due + 60_000, tell).expect("he came by");
        assert_eq!(card.title, t::READER_MISSED.t());
        assert_eq!(w.round.as_ref().unwrap().times, 2);
        // The clock's put back a week, before he's due and while he's about: he's no later for it, and not about for longer.
        const WEEK: i64 = 7 * 24 * 3600 * 1000;
        let now = due + 60_000 + WEEK;
        assert!(w.look(&day, now, tell).is_none() && w.about());
        *state.borrow_mut() = "out";
        assert!(w.look(&day, now - WEEK, tell).is_none() && w.about());
        assert!(w.look(&day, now - WEEK + LONGEST * 1000, tell).is_some() && !w.about());
        let now = now - WEEK;
        w.round.as_mut().unwrap().due = now + WEEK;
        assert!(w.look(&day, now, tell).is_none());
        assert_eq!(w.round.as_ref().unwrap().due, now + NEXT.1 as i64 * 1000);
        w.look(&Day { bought: false, ..day }, due + 70_000, tell);
        assert!(w.round.is_none() && !w.about());
        shelf::hand_in(Item::Reader);
    }
}
