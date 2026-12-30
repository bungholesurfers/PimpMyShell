//! How the microwave behaves: what's typed on it, what it's cooking and till when, and when it says so. No clock of its own and no
//! picture: every time here is the wall clock's, in ms, so a timer that's set goes on through a restart of PimpMyShell or a sleeping PC.

use pms_screen::{OVEN_SECS, OvenKey};

/// What's on the plate. The first four are what goes in for a time that's typed, or half a minute more of whatever.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Food {
    Burrito,
    Noodles,
    Leftovers,
    Fish,
    /// A compact disc, now and then. Not food.
    Disc,
    Popcorn,
    Tea,
    Egg,
    Pizza,
    Tomato,
    Pillow,
}

/// Every one, by the name it's kept by.
pub const FOODS: [(Food, &str); 11] = [
    (Food::Burrito, "burrito"),
    (Food::Noodles, "noodles"),
    (Food::Leftovers, "leftovers"),
    (Food::Fish, "fish"),
    (Food::Disc, "disc"),
    (Food::Popcorn, "popcorn"),
    (Food::Tea, "tea"),
    (Food::Egg, "egg"),
    (Food::Pizza, "pizza"),
    (Food::Tomato, "tomato"),
    (Food::Pillow, "pillow"),
];

/// What goes in with each of the keys that have something's name on them, in their order on the card (`OVEN_SECS` has how long for).
const PRESETS: [Food; 6] = [Food::Popcorn, Food::Tea, Food::Egg, Food::Pizza, Food::Pillow, Food::Tomato];

/// What a click or its key puts on, in ms.
const MORE: i64 = 30_000;
/// The longest it goes: what four digits can say.
const LONGEST: i64 = (99 * 60 + 99) * 1000;
/// When it says it's done, in ms after it is: at once, and twice more if nobody comes.
const SAYS: [i64; 3] = [0, 60_000, 240_000];
/// How long its End blinks.
const BLINKS: i64 = 5 * 60_000;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Doing {
    Nothing,
    /// Till `ends`, on the wall clock; `all` is how long it was on for.
    Cooking { food: Food, ends: i64, all: i64 },
    /// Stopped, with this much `left`.
    Held { food: Food, left: i64, all: i64 },
    /// Done since `at`, and said so `said` times.
    Done { food: Food, at: i64, said: usize },
}

/// It's done, and says so: what's done, and which time it's said (0, 1, 2).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Ding {
    pub food: Food,
    pub nth: usize,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Oven {
    /// Its clock's right: it blinks 12:00 until it's been used, as they all do.
    pub clock: bool,
    typed: Vec<u8>,
    pub doing: Doing,
}

impl Default for Oven {
    fn default() -> Self {
        Oven { clock: false, typed: Vec::new(), doing: Doing::Nothing }
    }
}

impl Oven {
    /// A key, at `now`. (`Away` isn't its business.)
    pub fn press(&mut self, key: OvenKey, now: i64) {
        match key {
            OvenKey::Digit(d) => match self.doing {
                // One that's running or held takes none.
                Doing::Cooking { .. } | Doing::Held { .. } => {}
                Doing::Nothing | Doing::Done { .. } => {
                    self.doing = Doing::Nothing;
                    if self.typed.len() < 4 && !(self.typed.is_empty() && d == 0) {
                        self.typed.push(d.min(9));
                    }
                }
            },
            OvenKey::Preset(n) => {
                if let Some((food, secs)) = PRESETS.get(usize::from(n)).zip(OVEN_SECS.get(usize::from(n))) {
                    self.cook(*food, i64::from(*secs) * 1000, now);
                }
            }
            OvenKey::More => self.more(now),
            OvenKey::Start => match self.doing {
                Doing::Held { food, left, all } => self.doing = Doing::Cooking { food, ends: now + left, all },
                Doing::Nothing if !self.typed.is_empty() => self.cook(any(now), self.typed_ms(), now),
                _ => self.more(now),
            },
            OvenKey::Stop => match self.doing {
                Doing::Cooking { food, ends, all } => self.doing = Doing::Held { food, left: (ends - now).max(0), all },
                _ if !self.typed.is_empty() => self.typed.clear(),
                _ => self.doing = Doing::Nothing,
            },
            OvenKey::Away => {}
        }
    }

    /// A click on it: half a minute, or half a minute more; what's typed or held is started; and what's done is taken out.
    pub fn click(&mut self, now: i64) {
        match self.doing {
            Doing::Done { .. } => self.doing = Doing::Nothing,
            Doing::Held { .. } => self.press(OvenKey::Start, now),
            Doing::Nothing if !self.typed.is_empty() => self.press(OvenKey::Start, now),
            _ => self.more(now),
        }
    }

    /// What's done is taken out; anything else goes on.
    pub fn empty(&mut self) {
        if matches!(self.doing, Doing::Done { .. }) {
            self.doing = Doing::Nothing;
        }
    }

    /// Whether a time's being typed.
    pub fn typing(&self) -> bool {
        !self.typed.is_empty()
    }

    /// Cooks for `ms`, whatever it was doing.
    pub fn cook(&mut self, food: Food, ms: i64, now: i64) {
        let all = ms.clamp(1000, LONGEST);
        self.typed.clear();
        self.clock = true;
        self.doing = Doing::Cooking { food, ends: now + all, all };
    }

    /// For so many seconds, with something or other in it.
    pub fn cook_any(&mut self, secs: i64, now: i64) {
        self.cook(any(now), secs * 1000, now);
    }

    fn more(&mut self, now: i64) {
        match self.doing {
            Doing::Cooking { food, ends, all } => {
                let left = (ends - now + MORE).min(LONGEST);
                self.doing = Doing::Cooking { food, ends: now + left, all: all.max(left) };
            }
            Doing::Held { food, left, all } => {
                let left = (left + MORE).min(LONGEST);
                self.doing = Doing::Cooking { food, ends: now + left, all: all.max(left) };
            }
            // Not hot enough: the same thing goes back in.
            Doing::Done { food, .. } => self.cook(food, MORE, now),
            Doing::Nothing => self.cook(any(now), self.typed_ms() + MORE, now),
        }
    }

    /// What's typed, as they take it: the last two digits are seconds, up to 99 of them.
    fn typed_ms(&self) -> i64 {
        let n = self.typed.iter().fold(0, |n, d| n * 10 + i64::from(*d));
        (n / 100 * 60 + n % 100) * 1000
    }

    /// Where it's got to at `now`: whether it's time to say it's done.
    pub fn tick(&mut self, now: i64) -> Option<Ding> {
        // The clock may have been set back since: there's never longer to go than it was on for, and what's done was done by now.
        match &mut self.doing {
            Doing::Cooking { ends, all, .. } => *ends = (*ends).min(now + *all),
            Doing::Done { at, .. } => *at = (*at).min(now),
            Doing::Nothing | Doing::Held { .. } => {}
        }
        if let Doing::Cooking { food, ends, .. } = self.doing
            && now >= ends
        {
            self.doing = Doing::Done { food, at: ends, said: 0 };
        }
        let Doing::Done { food, at, said } = &mut self.doing else { return None };
        if SAYS.get(*said).is_none_or(|after| now < *at + after) {
            return None;
        }
        // One that was done while the PC slept says so once, not three times running.
        let nth = *said;
        *said = SAYS.iter().filter(|after| now >= *at + **after).count().max(nth + 1);
        Some(Ding { food: *food, nth })
    }

    /// What its display says at `now`, of digits, ':', and the letters its segments can make; `local` is the time of day, in minutes.
    /// Blank while it blinks.
    pub fn display(&self, now: i64, local: i64) -> String {
        let lit = now.rem_euclid(1000) < 600;
        let clock = |ms: i64| {
            let secs = (ms + 999) / 1000;
            if secs >= 100 * 60 { format!("99:{:02}", secs - 99 * 60) } else { format!("{}:{:02}", secs / 60, secs % 60) }
        };
        if !self.typed.is_empty() {
            let n = self.typed.iter().fold(0, |n, d| n * 10 + u32::from(*d));
            return format!("{}:{:02}", n / 100, n % 100);
        }
        match self.doing {
            Doing::Cooking { ends, .. } => clock((ends - now).max(0)),
            Doing::Held { left, .. } => if lit { clock(left) } else { String::new() },
            // It gives up blinking when it's given up saying so.
            Doing::Done { at, .. } => if lit || now - at > BLINKS { "End".into() } else { String::new() },
            Doing::Nothing if !self.clock => if lit { "12:00".into() } else { String::new() },
            Doing::Nothing => format!("{}:{:02}", (local / 60 + 11) % 12 + 1, local % 60),
        }
    }

    /// As it's kept, a line for each thing.
    pub fn keep(&self) -> String {
        let doing = match self.doing {
            Doing::Nothing => String::new(),
            Doing::Cooking { food, ends, all } => format!("cooking\t{}\t{ends}\t{all}\n", name(food)),
            Doing::Held { food, left, all } => format!("held\t{}\t{left}\t{all}\n", name(food)),
            Doing::Done { food, at, said } => format!("done\t{}\t{at}\t{said}\n", name(food)),
        };
        format!("clock\t{}\n{doing}", u8::from(self.clock))
    }

    /// From what was kept; anything that isn't right is nothing.
    pub fn kept(text: &str) -> Oven {
        let mut oven = Oven::default();
        for line in text.lines() {
            let mut parts = line.split('\t');
            let (what, first) = (parts.next().unwrap_or_default(), parts.next().unwrap_or_default());
            if what == "clock" {
                oven.clock = first == "1";
                continue;
            }
            let Some(&(food, _)) = FOODS.iter().find(|(_, n)| *n == first) else { continue };
            let mut number = || parts.next().and_then(|n| n.parse::<i64>().ok());
            let (Some(a), Some(b)) = (number(), number()) else { continue };
            match what {
                "cooking" => oven.doing = Doing::Cooking { food, ends: a, all: b.clamp(1000, LONGEST) },
                "held" => oven.doing = Doing::Held { food, left: a.clamp(0, LONGEST), all: b.clamp(1000, LONGEST) },
                "done" => oven.doing = Doing::Done { food, at: a, said: b.clamp(0, 99) as usize },
                _ => {}
            }
        }
        oven
    }
}

pub fn name(food: Food) -> &'static str {
    FOODS.iter().find(|(f, _)| *f == food).map_or("burrito", |(_, n)| n)
}

/// Something to put in, by the time: and one time in a dozen, what shouldn't be.
fn any(now: i64) -> Food {
    let n = (now as u64 ^ (now as u64 >> 7)).wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 33;
    if n.is_multiple_of(12) { Food::Disc } else { FOODS[(n / 12 % 4) as usize].0 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use OvenKey::*;

    const NOON: i64 = 1_800_000_000_000;

    fn left(o: &Oven, now: i64) -> i64 {
        match o.doing {
            Doing::Cooking { ends, .. } => (ends - now) / 1000,
            _ => -1,
        }
    }

    #[test]
    fn it_blinks_twelve_until_its_been_used() {
        let mut o = Oven::default();
        assert_eq!((o.display(NOON, 100), o.display(NOON + 700, 100)), ("12:00".into(), String::new()));
        o.click(NOON);
        assert_eq!(o.display(NOON, 100), "0:30");
        o.press(Stop, NOON + 1000);
        o.press(Stop, NOON + 1000);
        assert_eq!(o.display(NOON + 2000, 13 * 60 + 5), "1:05", "its clock's right now");
        assert_eq!(o.display(NOON + 3700, 5), "12:05", "past midnight, and it doesn't blink any more");
    }

    #[test]
    fn a_click_is_half_a_minute_and_another_is_half_a_minute_more() {
        let mut o = Oven::default();
        o.click(NOON);
        o.click(NOON);
        o.click(NOON + 10_000);
        assert_eq!(left(&o, NOON + 10_000), 80);
        assert_eq!(o.display(NOON + 10_000, 0), "1:20");
        assert_eq!(o.display(NOON + 10_001, 0), "1:20", "a second's shown till it's over");
    }

    #[test]
    fn a_time_is_typed_as_they_take_it() {
        let mut o = Oven::default();
        for d in [0, 1, 3, 0] {
            o.press(Digit(d), NOON);
        }
        assert_eq!(o.display(NOON, 0), "1:30");
        o.press(Start, NOON);
        assert_eq!(left(&o, NOON), 90);
        // 0:90 is a minute and a half as well.
        let mut o = Oven::default();
        o.press(Digit(9), NOON);
        o.press(Digit(0), NOON);
        assert_eq!(o.display(NOON, 0), "0:90");
        o.click(NOON);
        assert_eq!(left(&o, NOON), 90);
        // Digits that come while it's on do nothing; and the most four can say.
        o.press(Digit(7), NOON);
        assert_eq!(left(&o, NOON), 90);
        let mut o = Oven::default();
        for _ in 0..6 {
            o.press(Digit(9), NOON);
        }
        o.press(Start, NOON);
        assert_eq!((left(&o, NOON), o.display(NOON, 0)), (99 * 60 + 99, "99:99".into()));
        o.press(More, NOON);
        assert_eq!(left(&o, NOON), 99 * 60 + 99);
    }

    #[test]
    fn stop_holds_it_and_again_clears_it() {
        let mut o = Oven::default();
        o.press(Preset(1), NOON);
        assert_eq!(left(&o, NOON), 240);
        o.press(Stop, NOON + 40_000);
        assert_eq!(o.doing, Doing::Held { food: Food::Tea, left: 200_000, all: 240_000 });
        o.press(Start, NOON + 900_000);
        assert_eq!(left(&o, NOON + 900_000), 200);
        o.press(Stop, NOON + 900_000);
        o.press(Stop, NOON + 900_000);
        assert_eq!(o.doing, Doing::Nothing);
        assert_eq!(o.tick(NOON + 9_000_000), None);
    }

    #[test]
    fn it_says_its_done_three_times_at_the_most() {
        let mut o = Oven::default();
        o.press(Preset(2), NOON);
        assert_eq!(o.tick(NOON + 419_999), None);
        let done = NOON + 420_000;
        assert_eq!(o.tick(done), Some(Ding { food: Food::Egg, nth: 0 }));
        assert_eq!(o.tick(done + 1000), None);
        assert_eq!(o.tick(done + 60_000), Some(Ding { food: Food::Egg, nth: 1 }));
        assert_eq!(o.tick(done + 240_000), Some(Ding { food: Food::Egg, nth: 2 }));
        assert_eq!((1..100).find_map(|n| o.tick(done + 240_000 + n * 60_000)), None);
        // Not hot enough: the same goes in again. And a click takes out what's done.
        o.press(More, done + 300_000);
        assert_eq!(o.doing, Doing::Cooking { food: Food::Egg, ends: done + 330_000, all: 30_000 });
        o.tick(done + 330_000);
        o.click(done + 331_000);
        assert_eq!(o.doing, Doing::Nothing);
    }

    #[test]
    fn one_that_was_done_while_the_pc_slept_says_so_once() {
        let mut o = Oven::default();
        o.press(Preset(1), NOON);
        assert_eq!(o.tick(NOON + 5_000_000), Some(Ding { food: Food::Tea, nth: 0 }));
        assert_eq!(o.tick(NOON + 5_000_100), None);
    }

    #[test]
    fn a_clock_set_back_doesnt_keep_it_on_for_longer_than_it_was_to_be() {
        const HOUR: i64 = 3_600_000;
        let mut o = Oven::default();
        o.press(Preset(1), NOON);
        assert_eq!(o.tick(NOON + 60_000), None);
        assert_eq!((o.tick(NOON - HOUR), left(&o, NOON - HOUR)), (None, 240));
        assert_eq!(o.tick(NOON - HOUR + 240_000), Some(Ding { food: Food::Tea, nth: 0 }));
        // Done, and set back again before it's said so a second time.
        assert_eq!(o.tick(NOON - 2 * HOUR), None);
        assert_eq!(o.tick(NOON - 2 * HOUR + 60_000), Some(Ding { food: Food::Tea, nth: 1 }));
    }

    #[test]
    fn its_kept_as_it_was() {
        let mut o = Oven::default();
        assert_eq!(Oven::kept(&o.keep()), o);
        for (n, (food, _)) in FOODS.into_iter().enumerate() {
            o.cook(food, 90_000, NOON);
            assert_eq!(Oven::kept(&o.keep()), o, "{n}");
        }
        o.press(Stop, NOON + 1000);
        assert_eq!(Oven::kept(&o.keep()), o);
        o.press(Start, NOON + 2000);
        o.tick(NOON + 900_000);
        assert_eq!(Oven::kept(&o.keep()), o);
        for nonsense in ["", "cooking", "cooking\tshoe\t1\t2", "held\tfish\tx\t9\n", "\t\t\n\0", "done\tfish\t5"] {
            assert_eq!(Oven::kept(nonsense), Oven::default(), "{nonsense:?}");
        }
    }

    #[test]
    fn what_goes_in_by_itself_is_one_of_five() {
        let seen: Vec<Food> = (0..4000).map(|n| any(NOON + n * 777)).collect();
        let discs = seen.iter().filter(|f| **f == Food::Disc).count();
        assert!((150..600).contains(&discs), "{discs}");
        for (food, _) in &FOODS[..4] {
            assert!(seen.iter().filter(|f| *f == food).count() > 500, "{food:?}");
        }
        assert!(!seen.contains(&Food::Pillow));
    }
}
