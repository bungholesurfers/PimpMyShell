//! Number One between the bumps: what the channel's own graphics do over the main program, and when. The picture's the skater's
//! (skate/ deals what he does, by the clock as this does; mod.rs's `SKATE_STEPS` says how often a set shows it); over it, now and
//! then, something of the channel's happens, a frame or a few, and it's gone again.
//!
//! - **A beat** about every minute and a quarter (40 to 104 s apart, a hash of which beat it is, never a random number): in each
//!   round of five (six minutes), three lower thirds (two cards each, flipped: the station's readings, a card at a time, as a
//!   2000s channel's bottom line flipped its stats), one of the bug's moves (look.rs's `Move`: a shine, a flip to the tank's level,
//!   filling with pee, a hop, a float, skins, a drip, a quarter of a minute of PTV ♥ WORM; dealt round so that all come before any
//!   comes again, about 48 minutes; late
//!   at night the float's a headbang, and at 90% and over the first of an hour's a walk off the picture), and the sky's, on which
//!   nearly always nothing happens.
//! - **The mystery ship**, once every three hours, on the sky's beat of a round dealt by the hours' hash: Space Invaders' saucer,
//!   ours, across the top of the sky, beaming up a drop of the pee (SAMPLE TAKEN, a lower third that's up only if the bottom left's
//!   free for it: the main program says). About 18 pictures; never with the ISS going over, nor with the signal lost.
//! - **The ISS goes over** every 92.7 minutes, its real orbit: seven and a half seconds across the sky at four steps a second,
//!   the skater's helmet following it if he's at rest, and its light on the bug.
//!
//! Before the skater these beats were all that moved, and the astronaut's fidgets and gags were dealt here with them, five and one
//! to a round of ten: 350 to 400 pictures an hour, all told. Those went with him (the skater has his own versions of what's kept
//! of them); the lower thirds and the bug's moves come as often as they did, three and one in six minutes. Only while somebody's at
//! the PC, it isn't on battery, and the bumps aren't switched off.

use super::look::{Card, Move, PASS_STEPS, Span, Stat, UFO_STEPS, UFO_TAKEN};
use super::{DISTILLING, Now, deal_of, hash};
use crate::lang::ptv as t;

/// The beats: one in each stretch of this long, somewhere in its first `BEAT_SPREAD`, so 40 to 104 s apart, 72 on average.
const BEAT_MS: i64 = 72_000;
const BEAT_SPREAD: i64 = 32_000;

/// What a beat is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Beat {
    Lower,
    /// One of the bug's moves.
    Bug,
    /// The sky's: nothing, but once in a while the mystery ship.
    Sky,
}

/// A round of beats, dealt in an order of its own each time round: six minutes.
const ROUND: [Beat; 5] = [Beat::Lower, Beat::Lower, Beat::Lower, Beat::Bug, Beat::Sky];

/// The bug's moves, one a round, dealt round without repeats: about 48 minutes before any comes again. One's a quarter of a
/// minute of PTV and WORM, partners.
const MOVES: [Move; 8] = [Move::Shine, Move::Flip, Move::Fill, Move::Hop, Move::Float, Move::Skins, Move::Drip, Move::Worm];
/// From this full, the bug walks off the picture, the first of its moves in an hour.
pub(crate) const WALK_OFF_AT: f32 = 90.0;
/// From this full, the bug's legs are crossed: it needs to go.
pub(crate) const BURSTING_AT: f32 = 80.0;

/// The mystery ship comes once in this many rounds (three hours), on the sky's beat of a round dealt by the hash of the three
/// hours; not while the ISS is going over, nor with the signal lost.
const SHIP_ROUNDS: i64 = 30;

/// A lower third that comes of what's on the picture: the mystery ship's, once it has its sample; the mug's, while the skater
/// drinks what the urine processor's distilling (he says when: skate/'s `brewing`); and his waving at the station as it goes over the
/// house of whoever's watching (`waving`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Caption {
    Ufo,
    Brew,
    Wave,
    /// Earth's in front of the Sun: some of it, or all.
    Eclipse(bool),
}

impl Caption {
    pub(crate) fn line(self) -> &'static str {
        match self {
            Caption::Ufo => t::UFO.t(),
            Caption::Brew => t::BREW.t(),
            Caption::Wave => t::WAVE_BACK.t(),
            Caption::Eclipse(all) => if all { t::ECLIPSE_ALL.t() } else { t::ECLIPSE_SOME.t() },
        }
    }
}

/// The ISS's orbit, in ms (92.7 minutes), and how long it takes to cross, a step every `PASS_MS / PASS_STEPS`. Its passes are
/// counted from a moment of no importance, so that they don't fall on the hour.
const ORBIT_MS: i64 = 5_562_000;
const PASS_MS: i64 = 7_500;
const PASSES_FROM: i64 = 1_000_037_000;
/// How long a lower third's card is up; and the drop into the HUD's sight glass when the tank's gone up, a stage every this long.
const CARD_MS: i64 = 2_800;
pub(crate) const DROP_STAGE_MS: i64 = 120;

/// What's happening at a moment, over the main program.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub(crate) struct Moment {
    /// A lower third: which beat it is (for which cards), and which of its two.
    pub lower: Option<(i64, usize)>,
    /// One of the bug's moves, and its frame.
    pub bug: Option<(Move, u8)>,
    pub pass: Option<u8>,
    /// The mystery ship, visiting: which of its steps.
    pub ufo: Option<u8>,
    /// The mystery ship's lower third, and when its beat began, in ms since 1970: up only if the bottom left's free (the main
    /// program says).
    pub caption: Option<(Caption, i64)>,
}

/// What the moments go by besides the time: how full the tank is, whether it's late at night on the station's clock, UTC (the metal show's hours), and
/// whether the signal's lost.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub(crate) struct Mood {
    pub level: f32,
    pub late: bool,
    pub lost: bool,
}

/// Round `round`'s beats, in its order: which of `ROUND` each of its places is. (On the stack: a set asks it some dozens of times a
/// wake.)
fn order(round: i64) -> [usize; ROUND.len()] {
    let mut order: [(u32, usize); ROUND.len()] = std::array::from_fn(|i| (hash(&[round, i as i64, 32]), i));
    order.sort_unstable();
    order.map(|(_, i)| i)
}

/// When beat `k` comes, in ms since 1970, and what it is.
fn beat(k: i64) -> (i64, Beat) {
    let at = k * BEAT_MS + i64::from(hash(&[k, 31]) % BEAT_SPREAD as u32);
    let (round, place) = (k.div_euclid(ROUND.len() as i64), k.rem_euclid(ROUND.len() as i64));
    (at, ROUND[order(round)[place as usize]])
}

/// Which beat is round `round`'s first of `kind`.
fn first(round: i64, kind: Beat) -> i64 {
    let n = ROUND.len() as i64;
    (round * n..round * n + n).find(|k| beat(*k).1 == kind).unwrap_or(round * n)
}

/// Which beat is round `round`'s bug's.
fn bug_beat(round: i64) -> i64 {
    first(round, Beat::Bug)
}

/// Whether the ISS goes over at any time from `from` to `to` (ms since 1970).
fn passing(from: i64, to: i64) -> bool {
    // The first pass to begin after `from - PASS_MS`, which would still be on at `from`.
    let a = from - PASS_MS;
    a - (a - PASSES_FROM).rem_euclid(ORBIT_MS) + ORBIT_MS < to
}

/// Whether round `round`'s sky has the mystery ship in it: one round of each three hours, dealt by their hash, unless the ISS goes
/// over while it would be on.
fn ship(round: i64) -> bool {
    let block = round.div_euclid(SHIP_ROUNDS);
    let start = beat(first(round, Beat::Sky)).0;
    round == block * SHIP_ROUNDS + i64::from(hash(&[block, 41]) % SHIP_ROUNDS as u32) && !passing(start, start + UFO_STEPS.iter().sum::<i64>())
}

/// Whether the mystery ship visits on the sky's beat `k`, in the `mood` it's in: its round's the one, and the signal isn't lost.
fn visit(k: i64, mood: Mood) -> bool {
    !mood.lost && ship(k.div_euclid(ROUND.len() as i64))
}

/// Which step of something whose steps are `lengths` long it is `ms` into it, and how long till the next; None once it's over.
fn step_of(lengths: &[i64], ms: i64) -> Option<(u8, i64)> {
    let mut end = 0;
    for (i, len) in lengths.iter().enumerate() {
        end += len;
        if ms < end {
            return Some((i as u8, end - ms));
        }
    }
    None
}

/// Which move the bug's beat `k` is: dealt round; the walk-off, the first of an hour, while the tank's 90% or more; a headbang
/// for the float, late at night.
fn move_of(k: i64, mood: Mood) -> Move {
    let round = k.div_euclid(ROUND.len() as i64);
    let hour = |k: i64| beat(k).0.div_euclid(3_600_000);
    if mood.level >= WALK_OFF_AT && hour(bug_beat(round)) != hour(bug_beat(round - 1)) {
        return Move::WalkOff;
    }
    match MOVES[deal_of(MOVES.len(), 0, round, 38)] {
        Move::Float if mood.late => Move::Headbang,
        m => m,
    }
}

/// Which frame of `mv` it is `ms` into it, and how long till the next; None once it's over.
fn frame_of(mv: Move, ms: i64, level: f32) -> Option<(u8, i64)> {
    step_of(&mv.lengths(level), ms)
}

/// What's happening at `at_ms`, in the `mood` it's in.
pub(crate) fn moment(at_ms: i64, mood: Mood) -> Moment {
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
        Beat::Bug => m.bug = frame_of(move_of(k, mood), ms, mood.level).map(|(f, _)| (move_of(k, mood), f)),
        Beat::Sky if visit(k, mood) => {
            if let Some((step, _)) = step_of(&UFO_STEPS, ms) {
                m.ufo = Some(step);
                m.caption = (step >= UFO_TAKEN).then_some((Caption::Ufo, start));
            }
        }
        _ => {}
    }
    m
}

/// How long from `at_ms` until what's happening (`moment`) may next be different, in ms: the next step of what's happening, or
/// when the next beat or pass begins. A lower third's on its cards, the bug's and the ship's on their own steps, a pass on its own.
pub(crate) fn due(at_ms: i64, mood: Mood) -> i64 {
    let phase = (at_ms - PASSES_FROM).rem_euclid(ORBIT_MS);
    let step = PASS_MS / i64::from(PASS_STEPS);
    let pass = if phase < PASS_MS { step - phase % step } else { ORBIT_MS - phase };
    let k = at_ms.div_euclid(BEAT_MS);
    let (start, what) = beat(k);
    let ms = at_ms - start;
    let left = match what {
        _ if ms < 0 => Some(-ms),
        Beat::Lower => (ms < 2 * CARD_MS).then(|| CARD_MS - ms % CARD_MS),
        Beat::Bug => frame_of(move_of(k, mood), ms, mood.level).map(|(_, left)| left),
        Beat::Sky if visit(k, mood) => step_of(&UFO_STEPS, ms).map(|(_, left)| left),
        Beat::Sky => None,
    };
    pass.min(left.unwrap_or_else(|| beat(k + 1).0 - at_ms)).max(1)
}

/// How the bug's dressed on `day` (days since 1970, UTC): Santa's hat from the first of December to Boxing Day, a jack-o'-lantern
/// on Halloween.
pub(crate) fn season(day: i64) -> Option<super::look::Season> {
    // Days to a date (Howard Hinnant's), for the month and the day of it.
    let z = day + 719_468;
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    match (m, d) {
        (12, ..=26) => Some(super::look::Season::Santa),
        (10, 31) => Some(super::look::Season::Pumpkin),
        _ => None,
    }
}

/// How long, as a lower third says it: 40M, 5H.
pub(crate) fn span(seconds: i64) -> String {
    Span::of(seconds).said()
}

/// What PTV calls the urine processor's state (tlcp.rs's numbers), with how long it's been so: those it has a word for.
pub(crate) fn processor_word(state: u32) -> Option<t::Id> {
    match state {
        DISTILLING => Some(t::DISTILLING),
        2 | 4 => Some(t::STOPPED),
        8 => Some(t::FIXING),
        32 => Some(t::STANDBY),
        64 => Some(t::IDLE),
        128 => Some(t::STARTING),
        _ => None,
    }
}

/// A time of day, `clock` seconds into it: 16:40.
pub(crate) fn time_of_day(clock: i64) -> String {
    let m = clock.rem_euclid(86_400) / 60;
    format!("{:02}:{:02}", m / 60, m % 60)
}

/// That there's an eclipse over the park next, which begins `clock` seconds into the day.
pub(crate) fn eclipse_card(clock: i64) -> Card {
    Card { kicker: Some(t::AT.with(&[("time", &time_of_day(clock))])), line: t::ECLIPSE_NEXT.t().into(), bug: false }
}

fn card(line: String) -> Card {
    Card { kicker: None, line, bug: false }
}

/// The lower thirds there are to show, as `now` has it, `at` (seconds since 1970) and `clock` seconds into the day, UTC, each with
/// the bottom line's reading it says, if it's one: the channel, the other tanks, the urine processor, when it'll be empty (or, not
/// draining, when it was last flushed), and what's on next (`next`: when, and its name). Lost, only that it is.
pub(crate) fn cards(now: &Now, at: i64, clock: i64, fresh: bool, next: Option<(i64, String)>) -> Vec<(Card, Option<Stat>)> {
    let Some(r) = now.reading.as_ref() else { return Vec::new() };
    if r.signal == Some(false) {
        return vec![(card(t::STAND_BY.t().into()), Some(Stat::Signal)), (card(t::LOST.t().into()), Some(Stat::Signal))];
    }
    let mut cards = Vec::new();
    if fresh {
        cards.push((Card { kicker: Some(t::NUMBER_ONE.t().into()), line: t::FROM_ORBIT.t().into(), bug: false }, None));
    }
    let level = |v: f32| v.round() as i64;
    if let Some(v) = r.waste {
        cards.push((card(t::WASTE.with(&[("level", &level(v))])), Some(Stat::Waste)));
    }
    if let Some(v) = r.drinking {
        cards.push((card(t::DRINK.with(&[("level", &level(v))])), Some(Stat::Drink)));
    }
    if let (Some(state), Some(since)) = (r.processor.and_then(processor_word), r.processor_at) {
        cards.push((card(state.with(&[("time", &span(at - since))])), Some(Stat::Processor)));
    }
    match now.empty_at.filter(|e| *e > at) {
        Some(empty) => cards.push((card(t::EMPTY.with(&[("time", &time_of_day(clock + empty - at))])), Some(Stat::Flush))),
        None => {
            if let Some(flushed) = now.flushed {
                cards.push((card(t::FLUSHED_AGO.with(&[("time", &span(at - flushed))])), Some(Stat::Flush)));
            }
        }
    }
    if let Some((when, name)) = next {
        cards.push((Card { kicker: Some(t::AT.with(&[("time", &time_of_day(when))])), line: name, bug: false }, None));
    }
    cards
}

/// The heavy rotation's credit, over the main program after a bump: the channel's one video, all day, like 1983. Two lines at a
/// time, `page` 0 or 1, in the bottom left.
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
        Kind::Movers => t::TITLE_MOVERS,
        Kind::Funnel => t::TITLE_FUNNEL,
        Kind::Spray => t::TITLE_SPRAY,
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
            crate::lang::fill(id.of(language), &[("level", &"100"), ("time", &time), ("n", &"99"), ("of", &"99")])
        };
        // The line under the light's meter is the card's alone, in its own small letters (glow.rs), with room for 26.
        let card_only = [t::LIGHT_DEVICE, t::LIGHT_CARD, t::LIGHT_PROCESSOR];
        for language in 0..crate::lang::LANGUAGES.len() {
            for device in [t::LIGHT_CARD.of(language).to_string(), crate::lang::fill(t::LIGHT_PROCESSOR.of(language), &[("n", &99), ("of", &99)])] {
                let said = crate::lang::fill(t::LIGHT_DEVICE.of(language), &[("device", &device)]);
                assert!(said.chars().count() <= 26, "{} [ptv] {said:?} is more than 26", crate::lang::LANGUAGES[language].code);
            }
            for id in t::all().filter(|id| !card_only.contains(id)) {
                let said = filled(id, language);
                assert!(super::super::look::fits(&said), "{} [ptv] {}: {said:?} is more than {} or has a letter the font hasn't", crate::lang::LANGUAGES[language].code, id.key(), super::super::look::LINE);
                // WE'LL BE RIGHT BACK may be said in three lines, and a blank.
                assert!(!said.trim().is_empty() || id == t::RIGHT_BACK_4, "{}", id.key());
            }
            // The box over the sky has room for ten.
            for id in [t::LIVE, t::DELAY, t::LOS] {
                assert!(id.of(language).chars().count() <= 10, "{}", id.of(language));
            }
        }
    }

    #[test]
    fn beats_come_forty_seconds_to_a_hundred_apart_and_each_round_has_its_share() {
        let starts: Vec<i64> = (1000..1100).map(|k| beat(k).0).collect();
        for w in starts.windows(2) {
            assert!((40_000..=104_000).contains(&(w[1] - w[0])), "{}", w[1] - w[0]);
        }
        // As often as before the skater: three lower thirds and one of the bug's moves in six minutes; and the sky's.
        let n = ROUND.len() as i64;
        assert_eq!(n * BEAT_MS, 6 * 60_000);
        let mut orders = Vec::new();
        for round in 100..110 {
            let kinds: Vec<Beat> = (0..n).map(|i| beat(round * n + i).1).collect();
            assert_eq!([Beat::Lower, Beat::Bug, Beat::Sky].map(|kind| kinds.iter().filter(|b| **b == kind).count()), [3, 1, 1], "round {round}");
            orders.push(kinds);
        }
        orders.dedup();
        assert!(orders.len() > 3, "each round in an order of its own");
        assert_eq!(moment(123_456_789, Mood::default()), moment(123_456_789, Mood::default()), "and the same every time");
        // Nothing but a lower third, a move of the bug's, the ship or a pass ever happens: on most of an hour's moments, nothing.
        let calm = Mood { level: 40.0, ..Mood::default() };
        let quiet = (0..3600).filter(|s| moment(1_795_000_000_000 + s * 1000, calm) == Moment::default()).count();
        assert!(quiet > 3600 * 9 / 10, "{quiet} of an hour's seconds with nothing on");
    }

    #[test]
    fn the_bug_has_a_move_a_round_all_of_them_before_any_again() {
        let day = Mood { level: 40.0, ..Mood::default() };
        // Dealt all of them at a time, as the bumps are.
        let n = MOVES.len() as i64;
        for from in [n * 71_429, n * 71_430] {
            let mut moves: Vec<Move> = (from..from + n).map(|round| move_of(bug_beat(round), day)).collect();
            moves.sort_by_key(|m| MOVES.iter().position(|n| n == m));
            assert_eq!(moves, MOVES, "rounds {from} on");
        }
        // Each plays out frame by frame, from the bug's beat, and it's over.
        let round = (500_000..).find(|r| move_of(bug_beat(*r), day) == Move::Shine).unwrap();
        let start = beat(bug_beat(round)).0;
        assert_eq!(moment(start, day).bug, Some((Move::Shine, 0)));
        assert_eq!(moment(start + 85, day).bug, Some((Move::Shine, 1)));
        assert_eq!(moment(start + 7 * 80, day).bug, None);
        // Late at night, the float's a headbang; at 90% and over, the first of each hour's a walk-off, and only that.
        let late = Mood { late: true, ..day };
        assert!((500_000..500_030).all(|r| move_of(bug_beat(r), late) != Move::Float) && (500_000..500_030).any(|r| move_of(bug_beat(r), late) == Move::Headbang));
        let full = Mood { level: 94.0, ..Mood::default() };
        let walks: Vec<i64> = (500_000..500_100).filter(|r| move_of(bug_beat(*r), full) == Move::WalkOff).map(|r| beat(bug_beat(r)).0 / 3_600_000).collect();
        assert!(walks.len() >= 8 && walks.windows(2).all(|w| w[0] < w[1]), "once an hour: {walks:?}");
        assert!((500_000..500_100).all(|r| move_of(bug_beat(r), day) != Move::WalkOff));
    }

    #[test]
    fn the_bug_dresses_for_the_day() {
        let day = |y, m, d| super::super::tlcp::days(y, m, d);
        assert_eq!(season(day(2026, 12, 1)), Some(super::super::look::Season::Santa));
        assert_eq!(season(day(2026, 12, 26)), Some(super::super::look::Season::Santa));
        assert_eq!(season(day(2026, 12, 27)), None);
        assert_eq!(season(day(2028, 10, 31)), Some(super::super::look::Season::Pumpkin));
        assert_eq!(season(day(2026, 11, 1)), None);
        assert_eq!(season(day(2027, 3, 1)), None);
    }

    #[test]
    fn the_iss_goes_over_every_ninety_two_point_seven_minutes() {
        let calm = Mood::default();
        let passes: Vec<i64> = (0..3 * ORBIT_MS / 1000).map(|s| s * 1000 + PASSES_FROM).filter(|ms| moment(*ms, calm).pass == Some(0)).collect();
        assert_eq!(passes.len(), 3);
        assert_eq!(passes[1] - passes[0], ORBIT_MS);
        assert_eq!(moment(passes[0] + PASS_MS - 1, calm).pass, Some(PASS_STEPS - 1));
        assert_eq!(moment(passes[0] + PASS_MS, calm).pass, None);
    }

    /// From `from` to `to`, looked at as often as a set ever would, in each of `moods`: what's due is never later than what changes.
    /// How many times it woke.
    fn rests_right(from: i64, to: i64, moods: &[Mood]) -> usize {
        let (mut at, mut wakes) = (from, 0);
        while at < to {
            let due = moods.iter().map(|m| due(at, *m)).min().unwrap_or(1);
            assert!(due >= 1);
            for mood in moods {
                assert_eq!(moment(at + due - 1, *mood), moment(at, *mood), "changed before it was due, at {at} (+{due}), {mood:?}");
            }
            // Woken at the next tick of 60 a second once it's due, as a set is.
            at = pms_screen::tick(at as u64, 60, due as u64) as i64;
            wakes += 1;
        }
        wakes
    }

    #[test]
    fn nothing_moves_before_it_is_due_and_between_beats_it_rests() {
        // Over a pass and a few hours of beats: full or not, late or not, lost or not.
        let from = PASSES_FROM + 3 * ORBIT_MS - 60_000;
        let moods = [Mood::default(), Mood { level: 85.0, ..Mood::default() }, Mood { level: 95.0, late: true, ..Mood::default() }, Mood { lost: true, ..Mood::default() }];
        let wakes = rests_right(from, from + 3 * 3_600_000, &moods);
        // A lower third's two cards, the bug's few frames, a pass at four steps a second: some hundreds in three hours, where every
        // frame at 60 would be 648,000.
        println!("{wakes} wakes in three hours");
        assert!(wakes < 2_000, "{wakes} wakes");
        // And over a mystery ship's visit.
        let round = (from / BEAT_MS / ROUND.len() as i64..).find(|r| ship(*r)).unwrap();
        let start = beat(first(round, Beat::Sky)).0;
        rests_right(start - 2_000, start + 10_000, &moods);
    }

    #[test]
    fn the_mystery_ship_comes_once_in_three_hours_and_never_with_the_iss() {
        let calm = Mood { level: 40.0, ..Mood::default() };
        let blocks = 200;
        let from = 50_010 * SHIP_ROUNDS;
        let mut visits = 0;
        for block in 0..blocks {
            let ships: Vec<i64> = (from + block * SHIP_ROUNDS..from + (block + 1) * SHIP_ROUNDS).filter(|r| ship(*r)).collect();
            assert!(ships.len() <= 1);
            for round in ships {
                visits += 1;
                let start = beat(first(round, Beat::Sky)).0;
                let steps: Vec<Option<u8>> = (0..8_000).step_by(50).map(|ms| moment(start + ms, calm).ufo).collect();
                assert!(steps.iter().all(|s| s.is_some_and(|s| usize::from(s) < UFO_STEPS.len()) || s.is_none()));
                assert_eq!(steps.iter().flatten().copied().max(), Some(UFO_STEPS.len() as u8 - 1));
                assert!((0..8_000).step_by(50).map(|ms| moment(start + ms, calm)).filter(|m| m.ufo.is_some()).all(|m| m.pass.is_none()), "not with the ISS going over");
                // SAMPLE TAKEN once the drop's up, to the end.
                let taken: Vec<bool> = (0..8_000).step_by(50).map(|ms| moment(start + ms, calm)).filter(|m| m.ufo.is_some()).map(|m| m.caption.is_some()).collect();
                assert!(!taken[0] && *taken.last().unwrap() && taken.windows(2).all(|w| w[0] <= w[1]));
                assert_eq!(moment(start + 1000, Mood { lost: true, ..calm }).ufo, None, "nor with the signal lost");
            }
        }
        // Every three hours, but where the ISS would be going over at the time, which is seldom.
        assert!(visits > blocks * 8 / 10, "{visits} visits in {blocks} blocks");
        // Its visit's over, its lower third with it, within what the main program keeps the bottom left free for.
        assert!(UFO_STEPS.iter().sum::<i64>() <= super::super::CAPTION_SPAN * 1000);
    }

    #[test]
    fn the_ships_and_the_mugs_lower_thirds_fit_the_smallest_band_in_every_language() {
        // A lower third's words begin two dots in: fifteen letters fit a picture 64 wide, sixteen don't.
        for l in 0..crate::lang::LANGUAGES.len() {
            for id in [t::UFO, t::BREW, t::WAVE_BACK, t::ECLIPSE_SOME, t::ECLIPSE_ALL, t::ECLIPSE_NEXT] {
                assert!(super::super::look::text_width(id.of(l), 1) + 2 <= 64, "{}: {}", crate::lang::LANGUAGES[l].code, id.of(l));
            }
        }
        assert_eq!([Caption::Ufo, Caption::Brew, Caption::Wave].map(Caption::line), [t::UFO.t(), t::BREW.t(), t::WAVE_BACK.t()]);
    }

    #[test]
    fn the_cards_say_what_the_station_says() {
        let r = super::super::Reading { urine: Some(29.0), processor: Some(16), processor_at: Some(1_000 - 5 * 3600), waste: Some(71.2), drinking: Some(73.0), signal: Some(true), ..Default::default() };
        let now = Now { online: true, reading: Some(r.clone()), empty_at: Some(1_000 + 40 * 60), ..Now::default() };
        let said = cards(&now, 1_000, 16 * 3600, true, Some((16 * 3600 + 25 * 60, "PTV NEWS".into())));
        let lines: Vec<String> = said.iter().map(|c| c.0.line.clone()).collect();
        let want = [t::FROM_ORBIT.t().to_string(), t::WASTE.with(&[("level", &71)]), t::DRINK.with(&[("level", &73)]), t::DISTILLING.with(&[("time", &t::HOURS.with(&[("n", &5)]))]), t::EMPTY.with(&[("time", &"16:40")]), "PTV NEWS".into()];
        assert_eq!(lines, want);
        // Each with the reading it says, for the bottom line to light.
        assert_eq!(said.iter().map(|c| c.1).collect::<Vec<_>>(), [None, Some(Stat::Waste), Some(Stat::Drink), Some(Stat::Processor), Some(Stat::Flush), None]);
        // Not draining, when it was last flushed, if that's known.
        let filled = Now { empty_at: None, flushed: Some(1_000 - 3 * 3600), ..now.clone() };
        let lines: Vec<String> = cards(&filled, 1_000, 16 * 3600, false, None).into_iter().map(|c| c.0.line).collect();
        assert_eq!(lines.last(), Some(&t::FLUSHED_AGO.with(&[("time", &t::HOURS.with(&[("n", &3)]))])));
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
