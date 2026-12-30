//! THC's crawl: what goes along it, and in what order, the same on the set's strip and on the feed's bar, so that both have the
//! same item coming in at the same moment.
//!
//! Its items are the weather service's bulletins while there are any, in their order, round and round, as nothing else went along
//! a weather channel's crawl while one was out. Otherwise each pass round is the forecast's own first (that it's made up, while it
//! is; what it's like where you are; when the space station goes over), and then all the rest, the cable company's ads, the hood's news and THC's own, shuffled anew
//! each pass by hashes of the pass and of the run's `deal` (picked by the set as its forecast comes on, and given to its feed), and
//! never the same one twice running.
//!
//! Each item has a slot of time, as long as its letters take to go by on the set (four of its pixels a letter, a pixel every
//! `SET_STEP` ms) and a few more for the gap after it: the set's crawl and the feed's each go at their own pace and bring an item
//! in at the start of its slot, so they agree on what's coming in whatever either's letters are like. The feed's are about as wide
//! a letter as the set's go by, so its gaps are about as wide as its letters let them be.

use crate::lang::thc as t;
use crate::weather::{Sky, Units, Weather};

use super::feed::{compass, deg, over_when, sky_name};
use super::{hash2, W};

/// How long the set's crawl takes to move a pixel, in ms; a letter's four of them.
pub(super) const SET_STEP: i64 = 45;
pub(super) const LETTER: i64 = 4 * SET_STEP;
/// The gap after each item, in letters.
const GAP: usize = 5;

/// THC's own items, the cable company's ads and the hood's news: what each pass shuffles.
const ITEMS: [t::Id; 41] = [
    t::CRAWL_1,
    t::CRAWL_2,
    t::CRAWL_3,
    t::CRAWL_4,
    t::CRAWL_5,
    t::CRAWL_6,
    t::CRAWL_7,
    t::CRAWL_8,
    t::CRAWL_9,
    t::CRAWL_10,
    t::CRAWL_11,
    t::CRAWL_12,
    t::CRAWL_13,
    t::CRAWL_14,
    t::CRAWL_15,
    t::CRAWL_16,
    t::CRAWL_17,
    t::CRAWL_18,
    t::CRAWL_19,
    t::CRAWL_20,
    t::CRAWL_21,
    t::CRAWL_22,
    t::CRAWL_23,
    t::CRAWL_24,
    t::CRAWL_25,
    t::CRAWL_26,
    t::CRAWL_27,
    t::CRAWL_28,
    t::CRAWL_29,
    t::CRAWL_30,
    t::CRAWL_31,
    t::CRAWL_32,
    t::CRAWL_33,
    t::CRAWL_34,
    t::CRAWL_35,
    t::CRAWL_36,
    t::CRAWL_37,
    t::CRAWL_38,
    t::CRAWL_39,
    t::CRAWL_40,
    t::CRAWL_41,
];

/// The crawl's items for the weather it's showing, and their slots.
pub(super) struct Crawl {
    /// Each item as the feed says it, and as the set does (its capitals, only the letters it has).
    items: Vec<String>,
    set: Vec<String>,
    /// How many come first every pass, in their order; and whether the rest are shuffled (not while there are bulletins).
    heads: usize,
    shuffled: bool,
    /// Each one's slot, in ms; and a pass's, all of them.
    slots: Vec<i64>,
    pass: i64,
}

/// How long an item that says `said` has to go by in, in ms: its letters, and the gap after.
pub(super) fn slot_for(said: &str) -> i64 {
    (said.chars().count() + GAP) as i64 * LETTER
}

/// What it's like where you are, as the crawl says it.
fn place_line(place: &str, temp: i32, units: Units, sky: Sky, day: bool) -> String {
    format!("{} {}{} {}", place.to_uppercase(), temp, deg(units), sky_name(sky, day))
}

impl Crawl {
    /// The crawl for `w`, the weather where you are; None, THC's own made-up forecast (feed.rs's `made_up`: 69 and raining).
    pub fn new(w: Option<&Weather>) -> Crawl {
        let alerts = w.map(|w| w.alerts.as_slice()).unwrap_or_default();
        let (items, heads, shuffled) = if alerts.is_empty() {
            let mut heads = Vec::new();
            match w {
                None => {
                    heads.push(t::MADE_UP.t().to_string());
                    heads.push(place_line(t::HOOD.t(), 69, Units::Imperial, Sky::Rain, true));
                }
                Some(w) => {
                    heads.extend(w.current.as_ref().map(|c| place_line(&w.place, c.temp, w.units, c.sky, c.day)));
                    // The space station's going over: when, and which way to look.
                    heads.extend(w.over.map(|(p, said)| {
                        let line = if p.clouded(w) == Some(true) { t::OVER_LINE_CLOUDED } else { t::OVER_LINE };
                        line.with(&[("when", &over_when(w, p.begins, said)), ("way", &compass(p.from.round() as u16)), ("n", &p.minutes())])
                    }));
                }
            }
            let n = heads.len();
            heads.extend(ITEMS.iter().map(|id| id.t().to_string()));
            (heads, n, true)
        } else {
            (alerts.iter().map(|a| format!("{}: {}", a.event.to_uppercase(), a.headline)).collect(), 0, false)
        };
        let set = items.iter().map(|s| s.to_uppercase().chars().filter(|c| *c == ' ' || crate::tv::glyph(*c) != [0; 5]).collect()).collect();
        let slots: Vec<i64> = items.iter().map(|s| slot_for(s)).collect();
        let pass = slots.iter().sum::<i64>().max(1);
        Crawl { items, set, heads, shuffled, slots, pass }
    }

    /// Item `i`, as the feed says it.
    pub fn item(&self, i: usize) -> &str {
        &self.items[i]
    }

    /// How many items there are.
    pub fn slot_count(&self) -> usize {
        self.slots.len()
    }

    /// Item `i`'s slot, in ms.
    pub fn slot(&self, i: usize) -> i64 {
        self.slots[i]
    }

    /// The order of the items in the `pass`th pass round, dealt from `deal`: the first ones as they are, and the rest shuffled, the
    /// pass's first never the one the pass before ended with.
    fn order(&self, deal: u32, pass: i64) -> Vec<usize> {
        let n = self.items.len();
        let mut d: Vec<usize> = (0..n).collect();
        if !self.shuffled || n - self.heads < 2 {
            return d;
        }
        let shuffle = |d: &mut Vec<usize>, pass: i64| {
            for i in (self.heads + 1..n).rev() {
                let j = self.heads + hash2(deal ^ 0xc4a7_1e55, (pass as u32).wrapping_mul(n as u32).wrapping_add(i as u32)) as usize % (i - self.heads + 1);
                d.swap(i, j);
            }
        };
        shuffle(&mut d, pass);
        if self.heads == 0 && pass > 0 {
            let mut before: Vec<usize> = (0..n).collect();
            shuffle(&mut before, pass - 1);
            if d[0] == before[n - 1] {
                d.swap(0, 1);
            }
        }
        d
    }

    /// What's going by `ms` into the forecast, on a crawl where an item's on screen for at most `seen` ms from when it comes in:
    /// each item, and when it came in (ms), the newest first.
    pub fn going(&self, deal: u32, ms: i64, seen: i64) -> Vec<(usize, i64)> {
        if ms < 0 || self.items.is_empty() {
            return Vec::new();
        }
        let (mut pass, within) = (ms / self.pass, ms % self.pass);
        let mut order = self.order(deal, pass);
        // The slot it's in: where it began, and where in the pass it is.
        let (mut at, mut pos) = (pass * self.pass, 0);
        while pos + 1 < order.len() && at + self.slots[order[pos]] <= pass * self.pass + within {
            at += self.slots[order[pos]];
            pos += 1;
        }
        let mut out = vec![(order[pos], at)];
        // Back through the ones before, as far as can still be on.
        loop {
            if pos == 0 {
                if pass == 0 {
                    break;
                }
                pass -= 1;
                order = self.order(deal, pass);
                pos = order.len();
            }
            pos -= 1;
            at -= self.slots[order[pos]];
            if ms - at >= seen {
                break;
            }
            out.push((order[pos], at));
        }
        out
    }

    /// The set's crawl, `ms` into the forecast, along row `y` of its 64 pixels: each item coming in at the right at the start of its
    /// slot and going by a pixel every `SET_STEP`, in `ink`.
    pub fn draw_set(&self, c: &mut crate::tv::Canvas, deal: u32, ms: i64, y: usize, ink: [u8; 3]) {
        let longest = self.set.iter().map(|s| s.chars().count()).max().unwrap_or(0) as i64;
        let seen = (W as i64 + 4 * longest) * SET_STEP;
        for (i, from) in self.going(deal, ms, seen) {
            let x0 = W as i64 - (ms - from) / SET_STEP;
            for (j, ch) in self.set[i].chars().enumerate() {
                let x = x0 + j as i64 * 4;
                if ch != ' ' && (0..W as i64 - 3).contains(&x) {
                    c.text(&ch.to_string(), x as usize, y, 1, ink, false);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_pass_has_every_item_once_shuffled_anew_and_never_one_twice_running() {
        let crawl = Crawl::new(None);
        let n = crawl.items.len();
        assert_eq!(crawl.heads, 2, "that it's made up, and the hood's weather, first");
        for deal in [0, 1, 0xdead_beef] {
            let passes: Vec<Vec<usize>> = (0..40).map(|p| crawl.order(deal, p)).collect();
            for p in &passes {
                assert_eq!(&p[..2], &[0, 1]);
                let mut seen = p.clone();
                seen.sort_unstable();
                assert_eq!(seen, (0..n).collect::<Vec<_>>());
            }
            assert!(passes.windows(2).all(|w| w[0] != w[1]), "shuffled anew each pass");
            let all: Vec<usize> = passes.concat();
            assert!(all.windows(2).all(|w| w[0] != w[1]), "{deal:#x}: the same twice running");
            assert_eq!(passes, (0..40).map(|p| crawl.order(deal, p)).collect::<Vec<_>>(), "a hash, not a roll of the dice");
        }
        assert_ne!(crawl.order(1, 0), crawl.order(2, 0), "another run, another order");
        // With no place's weather to lead, the rest never repeats across a pass either.
        let bare = Crawl::new(Some(&Weather { alerts: Vec::new(), current: None, over: None, ..Weather::fixture() }));
        assert_eq!(bare.heads, 0);
        let all: Vec<usize> = (0..60).flat_map(|p| bare.order(7, p)).collect();
        assert!(all.windows(2).all(|w| w[0] != w[1]));
    }

    #[test]
    fn bulletins_go_by_alone_and_in_their_order() {
        let w = Weather::fixture();
        assert!(!w.alerts.is_empty());
        let crawl = Crawl::new(Some(&w));
        assert!(!crawl.shuffled && crawl.items.len() == w.alerts.len());
        assert_eq!(crawl.order(5, 3), (0..w.alerts.len()).collect::<Vec<_>>());
        assert!(crawl.item(0).starts_with(&w.alerts[0].event.to_uppercase()));
    }

    #[test]
    fn what_comes_in_comes_in_at_the_start_of_its_slot_and_the_ones_before_follow_it_off() {
        let crawl = Crawl::new(None);
        let deal = 69;
        let mut last = None;
        let mut came = Vec::new();
        for ms in (0..3 * crawl.pass).step_by(45) {
            let going = crawl.going(deal, ms, 20_000);
            let (now, from) = going[0];
            assert!(from <= ms && ms < from + crawl.slot(now));
            // Each one before it began where the one after it ended.
            for w in going.windows(2) {
                assert_eq!(w[1].1 + crawl.slot(w[1].0), w[0].1);
            }
            assert!(going.iter().skip(1).all(|(_, f)| ms - f < 20_000));
            if last != Some((now, from)) {
                came.push(now);
                last = Some((now, from));
            }
        }
        assert_eq!(came.len(), 3 * crawl.items.len(), "every item, every pass");
        assert!(came.windows(2).all(|w| w[0] != w[1]));
    }

    #[test]
    fn the_sets_letters_have_every_item_in_every_language() {
        for language in 0..crate::lang::LANGUAGES.len() {
            for id in ITEMS.iter().chain([&t::MADE_UP]) {
                let said = id.of(language);
                for ch in said.chars().filter(|c| *c != ' ') {
                    assert_ne!(crate::tv::glyph(ch.to_ascii_uppercase()), [0; 5], "{} {}: {ch:?} in {said:?}", crate::lang::LANGUAGES[language].code, id.key());
                }
                assert!(said.chars().count() <= 80, "{said}");
            }
        }
    }
}
