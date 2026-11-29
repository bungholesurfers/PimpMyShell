//! Number One between the bumps: what moves on the main program, and when. The rule is "pay for motion, not for time": each new
//! picture costs Explorer a frame of XAML for the whole taskbar (~1–2 M cycles on its thread), so the picture holds still, costs
//! nothing, and now and then something small happens on it, a frame or a few, and it holds still again.
//!
//! - **A beat** about every half minute (20 to 52 s apart, a hash of which beat it is, never a random number): in each round of
//!   ten, three lower thirds (two cards each, flipped), the bug's P dripping once, and six of the astronaut's fidgets (his watch,
//!   a salute, a look at us, a hop, a tap on the pole that ripples the flag); nearly full, mostly the pee dance.
//! - **The ISS goes over** every 92.7 minutes, its real orbit: seven and a half seconds across the sky at four steps a second,
//!   the glint on his visor following it.
//! - **What drifts** (look.rs's `Drift`: a star twinkling, Earth turning and its phase as seen from the Moon, the bubbles
//!   rising) changes only when the picture's drawn anyway, and is never a reason to draw it.
//!
//! About 300 frames an hour, all told (`an_hour_of_it_costs_about_three_hundred_frames` counts them), only while somebody's at
//! the PC, it isn't on battery, and the bumps aren't switched off.

use super::look::{Card, Drift, PASS_STEPS, Pose, STAR_COUNT};
use super::{DISTILLING, Now, hash};
use crate::lang::ptv as t;

/// The beats: one in each stretch of this long, somewhere in its first `BEAT_SPREAD`, so 20 to 52 s apart, 36 on average.
const BEAT_MS: i64 = 36_000;
const BEAT_SPREAD: i64 = 16_000;

/// What a beat is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Beat {
    Lower,
    Drip,
    Fidget,
}

/// A round of beats, dealt in an order of its own each time round: about six minutes.
const ROUND: [Beat; 10] = [Beat::Lower, Beat::Lower, Beat::Lower, Beat::Drip, Beat::Fidget, Beat::Fidget, Beat::Fidget, Beat::Fidget, Beat::Fidget, Beat::Fidget];

/// What the astronaut does on a beat.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Fidget {
    Wrist,
    Salute,
    Look,
    Hop,
    Tap,
    Dance,
}

const FIDGETS: [Fidget; 5] = [Fidget::Wrist, Fidget::Salute, Fidget::Look, Fidget::Hop, Fidget::Tap];
/// The tank's nearly full, and so's he: the dance, more often than not.
const BURSTING: [Fidget; 5] = [Fidget::Dance, Fidget::Dance, Fidget::Wrist, Fidget::Hop, Fidget::Look];
/// From this full, his legs are crossed, and he dances.
pub(crate) const BURSTING_AT: f32 = 80.0;

/// The ISS's orbit, in ms (92.7 minutes), and how long it takes to cross, a step every `PASS_MS / PASS_STEPS`. Its passes are
/// counted from a moment of no importance, so that they don't fall on the hour.
const ORBIT_MS: i64 = 5_562_000;
const PASS_MS: i64 = 7_500;
const PASSES_FROM: i64 = 1_000_037_000;
/// How long a lower third's card is up; and the drop that falls when the tank's gone up, a stage every this long.
const CARD_MS: i64 = 2_800;
pub(crate) const DROP_STAGE_MS: i64 = 120;

/// What's happening at a moment, on the main program.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub(crate) struct Moment {
    pub pose: Pose,
    /// The flag's ripple, from a tap on the pole.
    pub ripple: Option<(f32, f32)>,
    /// A lower third: which beat it is (for which cards), and which of its two.
    pub lower: Option<(i64, usize)>,
    pub drip: Option<u8>,
    pub pass: Option<u8>,
}

/// When beat `k` comes, in ms since 1970, and what it is.
fn beat(k: i64) -> (i64, Beat) {
    let at = k * BEAT_MS + i64::from(hash(&[k, 31]) % BEAT_SPREAD as u32);
    let (round, place) = (k.div_euclid(ROUND.len() as i64), k.rem_euclid(ROUND.len() as i64));
    let mut order: Vec<(u32, usize)> = (0..ROUND.len()).map(|i| (hash(&[round, i as i64, 32]), i)).collect();
    order.sort_unstable();
    (at, ROUND[order[place as usize].1])
}

/// What fidget `f` looks like, `ms` into it; None once it's over.
fn fidget(f: Fidget, ms: i64) -> Option<(Pose, Option<(f32, f32)>)> {
    match f {
        Fidget::Wrist => (ms < 1_800).then_some((Pose::Wrist, None)),
        Fidget::Salute => (ms < 1_500).then_some((Pose::Salute, None)),
        Fidget::Look => (ms < 2_000).then_some((Pose::Look, None)),
        Fidget::Hop => (ms < 900).then_some((Pose::Hop(3), None)),
        // The tap, then the flag's ripple, a picture every 150 ms: lighter than a new value's.
        Fidget::Tap if ms < 300 => Some((Pose::Tap, None)),
        Fidget::Tap if ms < 750 => {
            let t = ((ms - 300) / 150 * 150) as f32;
            Some((Pose::Stand, Some((t * 0.0055, 0.6 * (1.0 - t / 450.0)))))
        }
        Fidget::Dance if ms < 1_050 => Some((Pose::Dance((ms / 350) % 2 == 0), None)),
        _ => None,
    }
}

/// What's happening at `at_ms`, with the tank `bursting` (nearly full) or not.
pub(crate) fn moment(at_ms: i64, bursting: bool) -> Moment {
    let mut m = Moment::default();
    let phase = (at_ms - PASSES_FROM).rem_euclid(ORBIT_MS);
    if phase < PASS_MS {
        m.pass = Some((phase * i64::from(PASS_STEPS) / PASS_MS) as u8);
    }
    let k = at_ms.div_euclid(BEAT_MS);
    let (start, what) = beat(k);
    let ms = at_ms - start;
    if ms < 0 {
        return m;
    }
    match what {
        Beat::Lower if ms < 2 * CARD_MS => m.lower = Some((k, (ms / CARD_MS) as usize)),
        Beat::Drip if ms < 900 => m.drip = Some(if ms < 500 { 0 } else { 1 }),
        Beat::Fidget => {
            let deck: &[Fidget] = if bursting { &BURSTING } else { &FIDGETS };
            if let Some((pose, ripple)) = fidget(deck[hash(&[k, 33]) as usize % deck.len()], ms) {
                m.pose = pose;
                m.ripple = ripple;
            }
        }
        _ => {}
    }
    m
}

/// How long from `at_ms` until what's happening (`moment`) may next be different, in ms: the next step of what's happening, or
/// when the next beat or pass begins. The steps are all on 50 ms from a beat's start (a fidget's turns, the ripple's 150, the
/// dance's 350), a lower third's on its cards, a pass on its own.
pub(crate) fn due(at_ms: i64) -> i64 {
    let phase = (at_ms - PASSES_FROM).rem_euclid(ORBIT_MS);
    let step = PASS_MS / i64::from(PASS_STEPS);
    let pass = if phase < PASS_MS { step - phase % step } else { ORBIT_MS - phase };
    let k = at_ms.div_euclid(BEAT_MS);
    let (start, what) = beat(k);
    let ms = at_ms - start;
    let until_beat = match what {
        _ if ms < 0 => -ms,
        Beat::Lower if ms < 2 * CARD_MS => CARD_MS - ms % CARD_MS,
        Beat::Drip if ms < 900 => if ms < 500 { 500 - ms } else { 900 - ms },
        Beat::Fidget if ms < 2_000 => 50 - ms % 50,
        _ => beat(k + 1).0 - at_ms,
    };
    pass.min(until_beat).max(1)
}

/// What drifts, at `at_ms`: a star swapped every 6 s, Earth turned with the day (UTC: it's Earth's), its phase as seen from the
/// Moon (full at new moon; the Moon's age from the new moon of 6 January 2000, 18:14 UTC), and the bubbles a unit a second.
pub(crate) fn drift(at_ms: i64) -> Drift {
    const MONTH: f64 = 29.530_588_853;
    let age = ((at_ms - 947_182_440_000) as f64 / 86_400_000.0).rem_euclid(MONTH) / MONTH;
    let slot = at_ms.div_euclid(6_000);
    Drift {
        twinkle: (!hash(&[slot, 34]).is_multiple_of(3)).then(|| hash(&[slot, 35]) as usize % STAR_COUNT),
        turn: at_ms.rem_euclid(86_400_000) as f32 / 86_400_000.0 * std::f32::consts::TAU,
        phase: (age * std::f64::consts::TAU) as f32,
        rise: at_ms.rem_euclid(3_600_000) as f32 / 1000.0,
    }
}

/// How long, as a lower third says it: 40M, 5H.
fn span(seconds: i64) -> String {
    let minutes = (seconds.max(0) + 30) / 60;
    if minutes < 90 { t::MINUTES.with(&[("n", &minutes.max(1))]) } else { t::HOURS.with(&[("n", &((minutes + 30) / 60))]) }
}

/// A time of day, `clock` seconds into it: 16:40.
pub(crate) fn time_of_day(clock: i64) -> String {
    let m = clock.rem_euclid(86_400) / 60;
    format!("{:02}:{:02}", m / 60, m % 60)
}

fn card(line: String) -> Card {
    Card { kicker: None, line }
}

/// The lower thirds there are to show, as `now` has it, `at` (seconds since 1970) and `clock` seconds into the local day: the
/// channel, the other tanks, the urine processor, when it'll be empty, and what's on next (`next`: when, and its name). Lost,
/// only that it is.
pub(crate) fn cards(now: &Now, at: i64, clock: i64, fresh: bool, next: Option<(i64, String)>) -> Vec<Card> {
    let Some(r) = now.reading.as_ref() else { return Vec::new() };
    if r.signal == Some(false) {
        return vec![card(t::STAND_BY.t().into()), card(t::LOST.t().into())];
    }
    let mut cards = Vec::new();
    if fresh {
        cards.push(Card { kicker: Some(t::NUMBER_ONE.t().into()), line: t::FROM_ORBIT.t().into() });
    }
    let level = |v: f32| v.round() as i64;
    if let Some(v) = r.waste {
        cards.push(card(t::WASTE.with(&[("level", &level(v))])));
    }
    if let Some(v) = r.drinking {
        cards.push(card(t::DRINK.with(&[("level", &level(v))])));
    }
    let state = match r.processor {
        Some(DISTILLING) => Some(t::DISTILLING),
        Some(2 | 4) => Some(t::STOPPED),
        Some(8) => Some(t::FIXING),
        Some(32) => Some(t::STANDBY),
        Some(64) => Some(t::IDLE),
        Some(128) => Some(t::STARTING),
        _ => None,
    };
    if let (Some(state), Some(since)) = (state, r.processor_at) {
        cards.push(card(state.with(&[("time", &span(at - since))])));
    }
    if let Some(empty) = now.empty_at.filter(|e| *e > at) {
        cards.push(card(t::EMPTY.with(&[("time", &time_of_day(clock + empty - at))])));
    }
    if let Some((when, name)) = next {
        cards.push(Card { kicker: Some(t::AT.with(&[("time", &time_of_day(when))])), line: name });
    }
    cards
}

/// The heavy rotation's credit, over the main program after a bump: the channel's one video, all day, like 1983. Two lines at a
/// time, `page` 0 or 1, over the ground and clear of the flag.
pub(crate) fn rotation(level: Option<f32>, page: usize) -> Vec<String> {
    let level = level.map_or_else(|| "??".to_string(), |v| (v.round() as i64).to_string());
    if page == 0 { vec![t::ROTATION_ARTIST.t().into(), t::ROTATION_TITLE.with(&[("level", &level)])] } else { vec![t::ROTATION_ALBUM.t().into(), t::ROTATION_LABEL.t().into()] }
}

/// A homage's credit: Dire Strains, a title of its own, the album, the label.
pub(crate) fn credit(kind: super::bumps::Kind) -> Vec<String> {
    use super::bumps::Kind;
    let title = match kind {
        Kind::Spacewalk => t::TITLE_SPACEWALK,
        Kind::Throne => t::TITLE_THRONE,
        Kind::Orbit => t::TITLE_ORBIT,
        _ => t::TITLE_SHOWROOM,
    };
    vec![t::ARTIST.t().into(), title.t().into(), t::ALBUM.t().into(), t::LABEL.t().into()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_caption_fits_and_has_its_letters_in_every_language() {
        // Filled in with the longest there'll be: a time of day where it's one, otherwise how long.
        let filled = |id: t::Id, language: usize| {
            let time = if [t::EMPTY, t::AT].contains(&id) { "16:40" } else { "99H" };
            crate::lang::fill(id.of(language), &[("level", &"100"), ("time", &time), ("n", &"99")])
        };
        for language in 0..crate::lang::LANGUAGES.len() {
            for id in t::all() {
                let said = filled(id, language);
                assert!(super::super::look::fits(&said), "{} [ptv] {}: {said:?} is more than {} or has a letter the font hasn't", crate::lang::LANGUAGES[language].code, id.key(), super::super::look::LINE);
                assert!(!said.trim().is_empty(), "{}", id.key());
            }
            // The box over the sky has room for ten.
            for id in [t::LIVE, t::DELAY, t::LOS] {
                assert!(id.of(language).chars().count() <= 10, "{}", id.of(language));
            }
        }
    }

    #[test]
    fn beats_come_twenty_to_fifty_seconds_apart_and_each_round_has_its_share() {
        let starts: Vec<i64> = (1000..1100).map(|k| beat(k).0).collect();
        for w in starts.windows(2) {
            assert!((20_000..=52_000).contains(&(w[1] - w[0])), "{}", w[1] - w[0]);
        }
        for round in 100..103 {
            let mut kinds: Vec<Beat> = (0..10).map(|i| beat(round * 10 + i).1).collect();
            assert_eq!(kinds.iter().filter(|b| **b == Beat::Lower).count(), 3);
            assert_eq!(kinds.iter().filter(|b| **b == Beat::Drip).count(), 1);
            kinds.dedup();
            assert!(kinds.len() > 3, "shuffled, not in a row");
        }
        assert_eq!(moment(123_456_789, false), moment(123_456_789, false), "and the same every time");
    }

    #[test]
    fn the_iss_goes_over_every_ninety_two_point_seven_minutes() {
        let passes: Vec<i64> = (0..3 * ORBIT_MS / 1000).map(|s| s * 1000 + PASSES_FROM).filter(|ms| moment(*ms, false).pass == Some(0)).collect();
        assert_eq!(passes.len(), 3);
        assert_eq!(passes[1] - passes[0], ORBIT_MS);
        assert_eq!(moment(passes[0] + PASS_MS - 1, false).pass, Some(PASS_STEPS - 1));
        assert_eq!(moment(passes[0] + PASS_MS, false).pass, None);
    }

    #[test]
    fn nothing_moves_before_it_is_due_and_between_beats_it_rests() {
        // Over a pass and a few hours of beats, looked at as often as a set ever would: what's due is never later than what
        // changes, full or not.
        let from = PASSES_FROM + 3 * ORBIT_MS - 60_000;
        let (mut at, mut wakes) = (from, 0);
        while at < from + 3 * 3_600_000 {
            let due = due(at);
            assert!(due >= 1);
            for bursting in [false, true] {
                assert_eq!(moment(at + due - 1, bursting), moment(at, bursting), "changed before it was due, at {at} (+{due})");
            }
            // Woken at the next tick of 60 a second once it's due, as a set is.
            at = pms_screen::tick(at as u64, 60, due as u64) as i64;
            wakes += 1;
        }
        // A beat's few seconds at 20 a second, its cards at two, a pass at four: a few thousand in three hours, where every frame
        // at 60 would be 648,000.
        assert!(wakes < 15_000, "{wakes} wakes");
    }

    #[test]
    fn nearly_full_he_does_the_pee_dance() {
        let dances = |bursting| (0..2000i64).filter(|k| (0..1000).step_by(100).any(|ms| moment(beat(*k).0 + ms, bursting).pose == Pose::Dance(true))).count();
        assert_eq!(dances(false), 0);
        assert!(dances(true) > 2000 * 6 / 10 / 4, "{}", dances(true));
    }

    #[test]
    fn the_cards_say_what_the_station_says() {
        let r = super::super::Reading { urine: Some(29.0), processor: Some(16), processor_at: Some(1_000 - 5 * 3600), waste: Some(71.2), drinking: Some(73.0), signal: Some(true), ..Default::default() };
        let now = Now { online: true, reading: Some(r.clone()), empty_at: Some(1_000 + 40 * 60), ..Now::default() };
        let lines: Vec<String> = cards(&now, 1_000, 16 * 3600, true, Some((16 * 3600 + 25 * 60, "PTV NEWS".into()))).into_iter().map(|c| c.line).collect();
        let want = [t::FROM_ORBIT.t().to_string(), t::WASTE.with(&[("level", &71)]), t::DRINK.with(&[("level", &73)]), t::DISTILLING.with(&[("time", &t::HOURS.with(&[("n", &5)]))]), t::EMPTY.with(&[("time", &"16:40")]), "PTV NEWS".into()];
        assert_eq!(lines, want);
        let lost = Now { reading: Some(super::super::Reading { signal: Some(false), ..r }), ..now };
        assert_eq!(cards(&lost, 1_000, 0, true, None).len(), 2, "please stand by");
        assert_eq!(time_of_day(86_400 + 9 * 3600 + 5 * 60 + 59), "09:05");
        assert_eq!(span(40 * 60), t::MINUTES.with(&[("n", &40)]));
    }

    #[test]
    fn every_homage_has_a_title_of_its_own() {
        use super::super::bumps::Kind;
        let titles: Vec<String> = Kind::HOMAGES.iter().map(|k| credit(*k)[1].clone()).collect();
        for (i, a) in titles.iter().enumerate() {
            assert!(!titles[i + 1..].contains(a), "{a}");
        }
        assert!(credit(Kind::Showroom).iter().chain(&rotation(Some(29.4), 0)).chain(&rotation(None, 1)).all(|l| super::super::look::fits(l)));
        assert!(rotation(Some(29.4), 0)[1].contains("29"));
    }
}
