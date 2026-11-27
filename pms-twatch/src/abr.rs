//! Which rendition to fetch, for the player that fetches its own segments (engine.rs): what Windows' adaptive source did by
//! itself. Within the daemon's limits (`cap` and `floor`, which its Pace sets: the settings' best, one lower while the PC's
//! busy or the stream keeps stalling), it goes by how fast segments come.
//!
//! Segments are fetched one after another, so a rendition keeps up while a segment comes in less time than it lasts. What a
//! segment takes is a round trip (through a proxy, that can be most of a second on its own) and then its size over the speed:
//! the round trip is what a playlist takes (they're small), and the speed what's left of a segment's time. So: down at once,
//! as far as it has to, when segments stop fitting (two in a row, or one that took twice its length), before what's in hand
//! runs out and the picture stops; up a step after a quiet while, when the next one up fits with room to spare.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// A segment that took longer than it lasts is one the fetching fell behind with.
const KEEPS_UP: f32 = 1.0;
/// How much of a segment's length its fetch may take, for a rendition chosen after one fell behind: room to spare.
const FITS: f32 = 0.8;
/// How much the next one up may take of it, for a step up.
const ROOM: f32 = 0.6;
/// A segment that took this many times its length is too slow on its own.
const WAY_TOO_SLOW: f32 = 2.0;
/// A segment shorter than this, in seconds, isn't gone by.
const SHORTEST: f32 = 1.0;
/// How many of the last segments' speeds it goes by.
const LOOKS: usize = 3;
/// How long after a change it stays put before going up.
const QUIET: Duration = Duration::from_secs(30);

pub struct Abr {
    /// The renditions' bandwidths, lowest first.
    bandwidths: Vec<u32>,
    cap: u32,
    floor: u32,
    pub at: usize,
    moved: Instant,
    /// What the last playlists took to come, in seconds: the shortest is the round trip (the rest had a connection to make,
    /// or something lost on the way). The very first isn't kept: it always has a connection to make.
    trips: VecDeque<f32>,
    first_trip: bool,
    /// The last segments' speeds, in bits a second, with whether each fitted.
    speeds: VecDeque<(f32, bool)>,
}

impl Abr {
    /// Over `bandwidths` (lowest first), between `cap` (0: none) and `floor`: the best that's allowed.
    pub fn new(bandwidths: Vec<u32>, cap: u32, floor: u32, now: Instant) -> Abr {
        let mut abr = Abr { bandwidths, cap, floor, at: 0, moved: now, trips: VecDeque::new(), first_trip: true, speeds: VecDeque::new() };
        abr.at = abr.top();
        abr
    }

    /// The highest allowed: the best at or under the cap; the lowest there is if none is.
    fn top(&self) -> usize {
        self.bandwidths.iter().rposition(|b| self.cap == 0 || *b <= self.cap).unwrap_or(0).max(self.bottom())
    }

    /// The lowest allowed: the first at or over the floor.
    fn bottom(&self) -> usize {
        self.bandwidths.iter().position(|b| *b >= self.floor).unwrap_or(0)
    }

    /// New limits: where it goes, if it has to move now. A cap raised (a better quality chosen, or the PC no longer busy) goes
    /// to the best it allows at once, as a new stream would start; segments that don't fit bring it down again. Otherwise it
    /// only keeps within them.
    pub fn limits(&mut self, cap: u32, floor: u32, now: Instant) -> Option<usize> {
        let raised = (cap == 0 && self.cap != 0) || (self.cap != 0 && cap > self.cap);
        (self.cap, self.floor) = (cap, floor);
        let to = if raised { self.top() } else { self.at.clamp(self.bottom(), self.top()) };
        self.go(to, now)
    }

    /// A playlist took `took` to come: about a round trip.
    pub fn trip(&mut self, took: Duration) {
        if std::mem::take(&mut self.first_trip) {
            return;
        }
        self.trips.push_back(took.as_secs_f32());
        while self.trips.len() > 5 {
            self.trips.pop_front();
        }
    }

    /// The round trip, in seconds.
    fn round_trip(&self) -> f32 {
        if self.trips.is_empty() { 0.0 } else { self.trips.iter().copied().fold(f32::MAX, f32::min).clamp(0.0, 5.0) }
    }

    /// What a segment of `seconds` at rendition `i` should take to fetch, at `speed`.
    fn takes(&self, i: usize, seconds: f32, speed: f32) -> f32 {
        self.round_trip() + self.bandwidths[i] as f32 * seconds / speed.max(1.0)
    }

    /// A segment of `seconds` came, `bytes` of it in `took`: where it goes next, if it should change.
    pub fn fetched(&mut self, bytes: usize, took: Duration, seconds: f32, now: Instant) -> Option<usize> {
        // The last segment of an ad can be a fraction of a second long: the round trip alone takes longer than it lasts,
        // which says nothing about the network.
        if seconds < SHORTEST {
            return None;
        }
        let took_s = took.as_secs_f32();
        let moving = (took_s - self.round_trip()).max(0.05);
        let fitted = took_s <= KEEPS_UP * seconds.max(0.1);
        self.speeds.push_back((bytes as f32 * 8.0 / moving, fitted));
        while self.speeds.len() > LOOKS {
            self.speeds.pop_front();
        }
        // The speed it can count on: the slowest of the last few.
        let speed = self.speeds.iter().map(|(s, _)| *s).fold(f32::MAX, f32::min);
        let last_two_missed = self.speeds.len() >= 2 && self.speeds.iter().rev().take(2).all(|(_, fitted)| !fitted);
        if seconds > 0.0 && self.at > self.bottom() && (took_s > WAY_TOO_SLOW * seconds || last_two_missed) {
            // Down to the best that would fit at the speed there is; at least one step.
            let fits = (self.bottom()..self.at).rev().find(|i| self.takes(*i, seconds, speed) <= FITS * seconds).unwrap_or(self.bottom());
            return self.go(fits, now);
        }
        let up = self.at + 1;
        if up <= self.top() && now.duration_since(self.moved) >= QUIET && self.speeds.len() == LOOKS && self.takes(up, seconds, speed) <= ROOM * seconds {
            return self.go(up, now);
        }
        None
    }

    fn go(&mut self, to: usize, now: Instant) -> Option<usize> {
        if to == self.at {
            return None;
        }
        (self.at, self.moved) = (to, now);
        self.speeds.clear();
        Some(to)
    }

    #[cfg(test)]
    fn bandwidth(&self) -> u32 {
        self.bandwidths.get(self.at).copied().unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 160p, 360p, 480p, 720p60.
    const RATES: [u32; 4] = [216_299, 627_900, 1_327_200, 3_322_199];

    /// A round trip of `ms`, seen by the playlists after the first.
    fn trip(abr: &mut Abr, ms: u64) {
        for _ in 0..2 {
            abr.trip(Duration::from_millis(ms));
        }
    }

    /// A 2 s segment of the rendition it's on, coming at `bits_a_second` after a round trip of `trip` s.
    fn segment(abr: &mut Abr, bits_a_second: f32, trip: f32, now: Instant) -> Option<usize> {
        let bytes = abr.bandwidth() as f32 * 2.0 / 8.0;
        abr.fetched(bytes as usize, Duration::from_secs_f32(trip + bytes * 8.0 / bits_a_second), 2.0, now)
    }

    #[test]
    fn it_starts_at_the_best_the_cap_allows_and_the_lowest_if_none_is() {
        let t = Instant::now();
        assert_eq!(Abr::new(RATES.to_vec(), 1_400_000, 216_299, t).at, 2);
        assert_eq!(Abr::new(RATES.to_vec(), 0, 216_299, t).at, 3, "no cap");
        assert_eq!(Abr::new(RATES.to_vec(), 100_000, 216_299, t).at, 0, "nothing as low: the lowest there is");
        assert_eq!(Abr::new(vec![6_000_000], 1_400_000, 0, t).at, 0, "a stream with only its source plays it");
    }

    #[test]
    fn a_long_round_trip_isnt_taken_for_a_slow_network() {
        let t = Instant::now();
        let mut abr = Abr::new(RATES.to_vec(), 1_400_000, 216_299, t);
        // Through a proxy: most of a second to get anywhere, then 4 Mb/s. A 480p segment takes 0.9 + 0.66 s of its 2.
        trip(&mut abr, 900);
        for s in 0..10 {
            assert_eq!(segment(&mut abr, 4_000_000.0, 0.9, t + Duration::from_secs(2 * s)), None, "it keeps up: it stays");
        }
    }

    #[test]
    fn segments_that_stop_fitting_take_it_down_at_once_as_far_as_it_has_to() {
        let t = Instant::now();
        let mut abr = Abr::new(RATES.to_vec(), 0, 216_299, t);
        trip(&mut abr, 300);
        assert_eq!(segment(&mut abr, 20_000_000.0, 0.3, t), None, "plenty");
        // 720p60 coming at 2.5 Mb/s: 0.3 + 2.66 s for a 2 s segment, once is a hiccup, twice a trend.
        assert_eq!(segment(&mut abr, 2_500_000.0, 0.3, t), None);
        assert_eq!(segment(&mut abr, 2_500_000.0, 0.3, t), Some(2), "down to 480p, which fits at 2.5 Mb/s");
        // Then the network all but goes: one segment taking more than twice its length is enough.
        assert_eq!(segment(&mut abr, 200_000.0, 0.3, t), Some(0), "never below the floor");
        assert_eq!(segment(&mut abr, 100_000.0, 0.3, t), None);
    }

    #[test]
    fn it_goes_back_up_one_step_after_a_quiet_while_with_room_to_spare() {
        let t = Instant::now();
        let mut abr = Abr::new(RATES.to_vec(), 0, 216_299, t);
        trip(&mut abr, 500);
        abr.at = 1;
        let fast = 10_000_000.0;
        assert_eq!(segment(&mut abr, fast, 0.5, t + Duration::from_secs(10)), None, "too soon");
        assert_eq!(segment(&mut abr, fast, 0.5, t + Duration::from_secs(20)), None);
        assert_eq!(segment(&mut abr, fast, 0.5, t + Duration::from_secs(31)), Some(2), "a quiet half minute, three fast segments");
        assert_eq!(segment(&mut abr, fast, 0.5, t + Duration::from_secs(33)), None, "one step at a time, and quiet again first");
        // 720p60 would take 0.5 + 2 x 3.3 / 4 = 2.2 s at 4 Mb/s: no room for it.
        let mut abr = Abr::new(RATES.to_vec(), 0, 216_299, t);
        trip(&mut abr, 500);
        abr.at = 2;
        for s in [40, 42, 44] {
            assert_eq!(segment(&mut abr, 4_000_000.0, 0.5, t + Duration::from_secs(s)), None);
        }
    }

    #[test]
    fn an_ads_stub_of_a_segment_says_nothing_about_the_network() {
        let t = Instant::now();
        let mut abr = Abr::new(RATES.to_vec(), 0, 216_299, t);
        trip(&mut abr, 400);
        // 0.168 s of video that took 0.45 s to come, twice: nearly all of it the round trip.
        for _ in 0..2 {
            assert_eq!(abr.fetched(60_000, Duration::from_millis(450), 0.168, t), None);
        }
        assert_eq!(abr.at, 3, "it stays");
    }

    #[test]
    fn the_round_trip_is_the_shortest_a_playlist_took() {
        let mut abr = Abr::new(RATES.to_vec(), 0, 0, Instant::now());
        assert_eq!(abr.round_trip(), 0.0, "none yet");
        abr.trip(Duration::from_millis(9000));
        assert_eq!(abr.round_trip(), 0.0, "the very first had a connection to make");
        for ms in [2500, 400, 900, 450] {
            abr.trip(Duration::from_millis(ms));
        }
        assert!((abr.round_trip() - 0.4).abs() < 1e-6, "the shortest of the rest");
    }

    #[test]
    fn the_daemons_limits_are_kept_to_at_once() {
        let t = Instant::now();
        let mut abr = Abr::new(RATES.to_vec(), 0, 216_299, t);
        assert_eq!(abr.limits(1_400_000, 216_299, t), Some(2), "a cap: down to it");
        assert_eq!(abr.limits(700_000, 216_299, t), Some(1));
        assert_eq!(abr.limits(1_400_000, 216_299, t), Some(2), "raised: up to it");
        assert_eq!(abr.limits(1_400_000, 627_900, t), None, "a floor it's over already");
        abr.at = 0;
        assert_eq!(abr.limits(1_400_000, 627_900, t), Some(1), "under the floor: up to it");
        assert_eq!(abr.limits(1_400_000, 627_900, t), None, "the same limits again: it stays where the network put it");
        assert_eq!(abr.limits(0, 216_299, t), Some(3), "no cap at all: the best there is");
    }
}
