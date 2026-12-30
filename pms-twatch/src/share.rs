//! Which streams the card decodes, and which the processor (soft.rs).
//!
//! The card decodes them for next to nothing, up to what its video decoder gets through; past that, every stream on it falls behind at
//! once. How much that is differs several times over between cards, and none says, so it's found out: the card's given what most can
//! take, then more while its decoder has time to spare, and less if it's ever at work all the time, whoever's streams those are. The
//! processor decodes the rest, up to about half of what there is of it, less while something else keeps it busy. What neither has room
//! for comes smaller, which the daemon sees to (`crowded`, and `spare` when there's room again); with all as small as they come and
//! still too much, there have to be fewer (`fits`).
//!
//! With no figure from the card, or one that says it's idle while frames are missing, it goes by the frames shown: a full decoder is late
//! with every stream, a slow network with some.
//!
//! The daemon keeps what's found out (`managed`) and tells it the next time (`room`), but not what it came to beside another program:
//! that's had back once the other's done.
//!
//! What goes first, either way, is what's seen smallest; never the one that's heard.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use windows::Wdk::Graphics::Direct3D::*;
use windows::Win32::Foundation::{FILETIME, LUID};
use windows::Win32::Graphics::Direct3D11::{D3D11_DECODER_PROFILE_H264_VLD_FGT, D3D11_DECODER_PROFILE_H264_VLD_NOFGT, ID3D11Device, ID3D11VideoDevice};
use windows::Win32::Graphics::Dxgi::IDXGIDevice;
use windows::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes, GetSystemTimes};
use windows_core::Interface;

/// How often it's looked at.
pub(crate) const EVERY: Duration = Duration::from_secs(1);
/// How much the card's given before it's known what it can take, in millions of pixels a second: 16 streams of 720p60.
const AT_FIRST: f32 = 885.0;
/// How much a processor's given, of as many of them as streams may take up: about two streams of 720p60 and a half.
const A_PROCESSOR: f32 = 140.0;
/// One stream of 720p60: what there has to be room for, for there to be room.
const ONE: f32 = 55.3;
/// However little there turns out to be room for, that much there is.
const LEAST: f32 = ONE / 2.0;
/// How much of the time the card's decoder's at work when it has no more to give, and when it still has.
const FULL: f32 = 0.97;
const ROOM: f32 = 0.85;
/// How much of its streams' frames a card shows, at the most, when it can't keep up: by that alone, with no figure for its decoder;
/// and against its figure, which says it can.
const BEHIND: f32 = 0.93;
const FAR_BEHIND: f32 = 0.8;
/// A decoder with three streams on it or more that's at work less than this says nothing true.
const NOTHING: f32 = 0.01;
/// How much of the time the processors are at work, all of them, when there's no more to be had of them, and when there is; and how
/// much of the frames their streams show when there isn't.
const NO_PROCESSOR: f32 = 0.92;
const PROCESSOR_ROOM: f32 = 0.68;
const PROCESSOR_BEHIND: f32 = 0.85;
/// Another program has that much of the card's decoder, or of the processors, when it's that one's doing that there's too little.
const OTHERS_CARD: f32 = 0.1;
const OTHERS_PROCESSOR: f32 = 0.4;
/// How long a change is given to take before the next look, longer for a stream that's to come smaller, as what's in hand of it is played
/// first. And how long after one had too much before it's tried with more: longer for a card that doesn't say, and twice as long each time
/// the trying was what was too much, up to the last.
const SETTLES: Duration = Duration::from_secs(6);
const COMES_SMALLER: Duration = Duration::from_secs(10);
const NOT_AGAIN: Duration = Duration::from_secs(90);
const UNTOLD_NOT_AGAIN: Duration = Duration::from_secs(5 * 60);
const PROCESSOR_NOT_AGAIN: Duration = Duration::from_secs(30);
const AT_MOST: Duration = Duration::from_secs(30 * 60);
/// How many looks in a row there has to be too much, with nothing to be done about any stream, for there to be too many of them: more
/// of them when it's another program's doing, which mostly passes.
const TOO_MANY: u32 = 3;
const TOO_MANY_BESIDE: u32 = 30;
/// How many times a stream's asked to come smaller: one that's as big as ever then can't, or isn't going to, and is counted as it is.
const ASKED: u32 = 3;
/// How long after there were too many streams it's tried with more of them.
const MORE_AGAIN: Duration = Duration::from_secs(120);
/// How long what's been found out has to have stood, to be worth keeping.
const STOOD: Duration = Duration::from_secs(60);
/// A stream isn't asked to come any smaller than this for want of room, in lines: there'd be little left to see.
pub(crate) const LEAST_LINES: u32 = 360;

/// How much there is to decode in a rendition `wide` by `tall` pixels with `frames` a second, in millions of pixels a second.
pub(crate) fn work(wide: u32, tall: u32, frames: f32) -> f32 {
    wide as f32 * tall as f32 * frames / 1e6
}

/// A stream that's decoding somewhere.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Stream {
    pub(crate) slot: usize,
    pub(crate) work: f32,
    pub(crate) on_card: bool,
    /// Whether it may be moved: it's of a kind the processor does, and isn't heard, nor on its way already, and moving it hasn't
    /// failed lately. And whether it may be asked to come smaller: it isn't heard, nor on its way.
    pub(crate) moves: bool,
    pub(crate) shrinks: bool,
    /// How big it's seen: the smallest go first.
    pub(crate) seen: u32,
    /// How much of its frames has been shown since the last look: None if that says nothing of what decodes it, as it's only just
    /// got going, or has no video to show.
    pub(crate) shown: Option<f32>,
    /// It's only just started: till it's got going, how busy anything is says nothing of what there's room for.
    pub(crate) new: bool,
    /// How much there'd be to decode in it a size smaller: None if it's as small as it comes.
    pub(crate) less: Option<f32>,
}

/// What's to be done about one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Order {
    ToCard(usize),
    ToProcessor(usize),
    /// There's no room for it as it is: it's to come smaller.
    Smaller(usize),
}

/// How much of the time something's at work, and how much of it for others than these streams.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Load {
    pub(crate) all: f32,
    pub(crate) others: f32,
}

impl From<f32> for Load {
    fn from(all: f32) -> Load {
        Load { all, others: 0.0 }
    }
}

/// How much one of the two may be given, as it's turned out.
struct Side {
    most: f32,
    /// What it's been found to take with nobody else at it, which is worth keeping; and what it was given before another program had
    /// a share of it, while one does.
    kept: Option<f32>,
    lent: Option<f32>,
    /// How many looks in a row nobody else has been at it.
    alone: u32,
    /// Not tried with more before then; how long that is, the next time; and when it last was.
    again: Option<Instant>,
    wait: Duration,
    grew: Option<Instant>,
    /// When it last changed.
    changed: Option<Instant>,
}

impl Side {
    fn new(most: f32, wait: Duration) -> Side {
        Side { most, kept: None, lent: None, alone: 0, again: None, wait, grew: None, changed: None }
    }

    /// It had too much: `to` from now on, or what it's known to take, if that's less. If being tried with more did it, the next time's
    /// further off, or `wait` again if it had been well for longer than that.
    fn cut(&mut self, to: f32, wait: Duration, others: bool, now: Instant) {
        let to = if self.kept.is_some() { to.min(self.most) } else { to }.max(LEAST);
        if others {
            self.lent = self.lent.or(Some(self.most));
        } else {
            (self.kept, self.lent) = (Some(to), None);
        }
        if self.grew.take().is_some_and(|at| now.duration_since(at) < wait) {
            self.wait = (self.wait * 2).min(AT_MOST);
        } else if self.again.is_none_or(|at| now > at) {
            self.wait = wait;
        }
        (self.most, self.again, self.changed) = (to, Some(now + self.wait), Some(now));
    }

    /// Tried with `by` times as much, up to `limit`, if it's time.
    fn grow(&mut self, by: f32, limit: f32, now: Instant) {
        if self.again.is_none_or(|at| now >= at) && self.most < limit && self.most > 0.0 {
            (self.most, self.grew, self.changed) = ((self.most * by).min(limit), Some(now), Some(now));
            self.kept = self.kept.map(|kept| kept.max(self.most));
        }
    }

    /// Whether anybody `others` is at it: once they've been done for three looks, what they had is had back.
    fn beside(&mut self, others: bool, now: Instant) {
        self.alone = if others { 0 } else { self.alone + 1 };
        if self.alone >= 3
            && let Some(lent) = self.lent.take()
        {
            (self.most, self.again, self.changed) = (self.most.max(lent), None, Some(now));
        }
    }

    /// Whether there's room for one more stream beside `given`.
    fn one_more(&self, given: f32) -> bool {
        given + ONE <= self.most
    }
}

/// How much each may be given, as it's turned out.
pub(crate) struct Share {
    card: Side,
    processor: Side,
    /// The most the processors are ever given.
    processors: f32,
    /// How many looks in a row the card's been full, been behind, had room, and shown all there was to show.
    full: u32,
    behind: u32,
    room: u32,
    steady: u32,
    /// How many the processors have been full, and had room.
    hot: u32,
    cool: u32,
    /// How many there's been too much for either with nothing to be done about it, and whether beside another program; and none at
    /// all.
    over: u32,
    beside: bool,
    calm: u32,
    /// How many streams there may be, once there have been too many; what that was before another program had its share, while it does;
    /// when to try more, and how long that is.
    fits: Option<usize>,
    lent: Option<Option<usize>>,
    more: Option<Instant>,
    more_wait: Duration,
    /// The streams that have been asked to come smaller and haven't yet: which, how much there was to decode in it, and how many times.
    asked: Vec<(usize, f32, u32)>,
    /// Not looked at before then, for what was last done to take.
    settled: Option<Instant>,
}

/// How much of their frames the streams on one side show, by the better of them: a decoder that's behind is late with them all. None if
/// there are none to tell by, or fewer than three on the card.
fn shows(streams: &[Stream], card: bool) -> Option<f32> {
    let mut all: Vec<f32> = streams.iter().filter(|s| s.on_card == card).filter_map(|s| s.shown).map(|s| s.min(1.0)).collect();
    all.sort_by(f32::total_cmp);
    if card && all.len() < 3 { None } else { all.get(all.len() * 3 / 4).copied() }
}

impl Share {
    fn new(processors: usize) -> Share {
        let most = processors as f32 / 2.0 * A_PROCESSOR;
        Share {
            card: Side::new(AT_FIRST, NOT_AGAIN),
            processor: Side::new(most, PROCESSOR_NOT_AGAIN),
            processors: most,
            full: 0,
            behind: 0,
            room: 0,
            steady: 0,
            hot: 0,
            cool: 0,
            over: 0,
            beside: false,
            calm: 0,
            fits: None,
            lent: None,
            more: None,
            more_wait: MORE_AGAIN,
            asked: Vec::new(),
            settled: None,
        }
    }

    /// As it was found out an earlier time: how much the card took, and the processors. It's tried with more in a while, as ever: it
    /// may have been less than there is, with something else at work then.
    fn told(&mut self, card: f32, processor: f32, now: Instant) {
        // Nothing, for one that nothing was found out about.
        if card.is_finite() && card > 0.0 {
            self.card.most = card.clamp(LEAST, 100.0 * AT_FIRST);
            (self.card.kept, self.card.again) = (Some(self.card.most), Some(now + UNTOLD_NOT_AGAIN));
        }
        if processor.is_finite() && processor > 0.0 {
            self.processor.most = processor.clamp(LEAST, self.processors.max(LEAST));
            self.processor.kept = Some(self.processor.most);
        }
    }

    /// The card doesn't decode these streams at all: they're all the processor's, wherever it was meant for them to go.
    fn no_card(&mut self) {
        self.card = Side::new(0.0, NOT_AGAIN);
    }

    /// Whether what the card's given is what it's been found to take, and not only what it's given at first.
    fn known(&self) -> bool {
        self.card.kept.is_some() || self.card.lent.is_some() || self.card.most <= 0.0
    }

    /// Where a stream that's starting goes beside `streams`, and as which of `sizes`, its renditions' work, the biggest it may have
    /// first: on the card if there's room, or else the processor if that does it (`either`). With no room for it as it is, it starts
    /// smaller, if it's known that there isn't; or else on the card, and it's looked at again soon enough.
    fn place(&self, sizes: &[f32], either: bool, streams: &[Stream]) -> (bool, usize) {
        let on = |card: bool| streams.iter().filter(|s| s.on_card == card).map(|s| s.work).sum::<f32>();
        let (on_card, on_processor) = (on(true), on(false));
        for (i, work) in sizes.iter().enumerate().take(if self.known() { sizes.len() } else { 1 }) {
            if on_card + work <= self.card.most {
                return (true, i);
            }
            if either && on_processor + work <= self.processor.most {
                return (false, i);
            }
        }
        (self.card.most > 0.0 || !either, if self.known() { sizes.len().saturating_sub(1) } else { 0 })
    }

    /// What's to be done, with the card's decoder at work `busy` of the time (None if there's no telling: then it goes by the
    /// frames that are shown), and all the processors `processors` of it.
    fn look(&mut self, streams: &[Stream], busy: Option<Load>, processors: Load, now: Instant) -> Vec<Order> {
        let others = (busy.is_some_and(|b| b.others > OTHERS_CARD), processors.others > OTHERS_PROCESSOR);
        self.card.beside(others.0, now);
        self.processor.beside(others.1, now);
        if self.card.alone >= 3 && self.processor.alone >= 3 && let Some(lent) = self.lent.take() {
            // The other program's done: as many as before.
            (self.fits, self.more) = (lent, Some(now + self.more_wait));
        }
        let (busy, processors) = (busy.map(|b| b.all), processors.all);
        self.asked.retain(|(slot, work, _)| streams.iter().any(|s| s.slot == *slot && s.work == *work && !s.new));
        if self.settled.is_some_and(|at| now < at) {
            return Vec::new();
        }
        let given = |card: bool| streams.iter().filter(|s| s.on_card == card).map(|s| s.work).sum::<f32>();
        let (mut on_card, mut on_processor) = (given(true), given(false));
        let (card_shows, processor_shows) = (shows(streams, true), shows(streams, false));
        let starting = streams.iter().any(|s| s.new);
        let busy = busy.filter(|b| *b >= NOTHING || on_card < 3.0 * ONE);
        let more = |looks: &mut u32, so: bool| *looks = if so { *looks + 1 } else { 0 };

        // Too much for the card: its decoder's at work all the time, or it's been given more than it's known to take.
        let at_work = on_card > 0.0 && busy.is_some_and(|b| b >= FULL);
        let too_much = self.known() && on_card > 1.03 * self.card.most && busy.is_none_or(|b| b > ROOM);
        // Or its streams are all behind, and not for want of processors, which everything would be late for.
        let least = if busy.is_some() { FAR_BEHIND } else { BEHIND };
        let behind = processors < NO_PROCESSOR && card_shows.is_some_and(|s| s < least);
        // With the card full, every picture waits for its: how few the processors' streams show then says nothing of them.
        let hot = on_processor > 0.0 && (processors >= NO_PROCESSOR || (!at_work && !behind && processor_shows.is_some_and(|s| s < PROCESSOR_BEHIND)));
        more(&mut self.full, at_work || too_much);
        more(&mut self.behind, behind);
        more(&mut self.hot, hot);
        let fine = !at_work && !behind && !too_much;
        more(&mut self.room, fine && !starting && busy.is_some_and(|b| b <= ROOM) && !self.card.one_more(on_card));
        more(&mut self.steady, fine && !starting && card_shows.is_none_or(|s| s >= 0.97));
        more(&mut self.cool, !hot && processors <= PROCESSOR_ROOM);

        let mut least: Vec<&Stream> = streams.iter().filter(|s| s.moves || s.shrinks).collect();
        least.sort_by_key(|s| s.seen);
        let deaf: Vec<usize> = self.asked.iter().filter(|asked| asked.2 >= ASKED).map(|asked| asked.0).collect();
        let smaller = |s: &Stream| s.less.filter(|_| s.shrinks && !deaf.contains(&s.slot));
        let mut orders = Vec::new();
        let card_full = self.full >= 2 || self.behind >= if busy.is_some() { 6 } else { 3 };
        if card_full {
            if at_work || behind {
                // Nobody says how much too much it was, but how few frames came of it does, roughly.
                self.card.cut(on_card * if card_shows.is_some_and(|s| s < 0.6) { 0.7 } else { 0.88 }, if at_work { NOT_AGAIN } else { UNTOLD_NOT_AGAIN }, others.0, now);
            }
            for s in least.iter().filter(|s| s.on_card) {
                if on_card <= self.card.most {
                    break;
                }
                if s.moves && !hot && on_processor + s.work <= self.processor.most {
                    on_processor += s.work;
                    on_card -= s.work;
                    orders.push(Order::ToProcessor(s.slot));
                } else if let Some(less) = smaller(s) {
                    on_card -= s.work - less;
                    orders.push(Order::Smaller(s.slot));
                }
            }
        } else if self.hot >= 3 {
            self.processor.cut(on_processor * 0.8, PROCESSOR_NOT_AGAIN, others.1, now);
            for s in least.iter().filter(|s| !s.on_card) {
                if on_processor <= self.processor.most {
                    break;
                }
                if s.moves && fine && busy.is_none_or(|b| b <= ROOM) && on_card + s.work <= self.card.most {
                    on_card += s.work;
                    on_processor -= s.work;
                    orders.push(Order::ToCard(s.slot));
                } else if let Some(less) = smaller(s) {
                    on_processor -= s.work - less;
                    orders.push(Order::Smaller(s.slot));
                }
            }
        } else {
            if self.room >= 3 {
                self.card.grow(1.12, f32::MAX, now);
                self.room = 0;
            } else if busy.is_none() && self.steady >= 20 && !self.card.one_more(on_card) {
                // With no figure for it, back up to what it's given at first, and no more: it'd be found out by what's seen.
                self.card.grow(1.12, AT_FIRST, now);
                self.steady = 0;
            }
            if self.cool >= 3 && !self.processor.one_more(on_processor) {
                self.processor.grow(1.25, self.processors, now);
                self.cool = 0;
            }
            // The biggest seen first, back to the card, two at a time, while that leaves it time to spare, as far as can be told: with
            // none on it, by how busy others have it.
            if fine && !starting && (busy.is_some() || self.steady >= 5) {
                let had = on_card;
                for s in least.iter().rev().filter(|s| !s.on_card && s.moves).take(2) {
                    if on_card + s.work <= self.card.most && busy.is_none_or(|busy| if had > 0.0 { busy * (on_card + s.work) <= ROOM * had } else { busy <= ROOM }) {
                        on_card += s.work;
                        orders.push(Order::ToCard(s.slot));
                    }
                }
            }
        }
        // Too much still, and nothing to be done about any: there are too many. Said once: whoever has them may not have any to spare.
        // With another program at it, that may only be till it's done.
        let trouble = (card_full && on_card > self.card.most) || (self.hot >= 3 && on_processor > self.processor.most);
        let beside = others.0 || others.1;
        if std::mem::replace(&mut self.beside, beside) != beside {
            self.over = 0;
        }
        more(&mut self.over, trouble && orders.is_empty());
        more(&mut self.calm, fine && !hot);
        if self.over >= if beside { TOO_MANY_BESIDE } else { TOO_MANY } && self.fits.is_none_or(|fits| streams.len() <= fits) {
            self.lent = if beside { self.lent.or(Some(self.fits)) } else { None };
            let mut gone = 0;
            for s in &least {
                let (side, on) = if s.on_card { (&self.card, &mut on_card) } else { (&self.processor, &mut on_processor) };
                if *on > side.most {
                    *on -= s.work;
                    gone += 1;
                }
            }
            self.more_wait = if self.fits.is_none() || beside { MORE_AGAIN } else { (self.more_wait * 2).min(AT_MOST) };
            (self.fits, self.more) = (Some(streams.len().saturating_sub(gone.max(1)).max(1)), Some(now + self.more_wait));
            (self.over, self.settled) = (0, Some(now + SETTLES));
        } else if let Some(fits) = self.fits
            && self.calm >= 10
            && streams.len() >= fits
            && self.more.is_none_or(|at| now >= at)
            && (on_card < 0.9 * self.card.most || on_processor < 0.9 * self.processor.most)
        {
            (self.fits, self.more) = (Some(fits + (fits / 4).max(1)), Some(now + self.more_wait));
        }
        for s in streams.iter().filter(|s| orders.contains(&Order::Smaller(s.slot))) {
            match self.asked.iter_mut().find(|asked| asked.0 == s.slot) {
                Some(asked) => asked.2 += 1,
                None => self.asked.push((s.slot, s.work, 1)),
            }
        }
        if !orders.is_empty() {
            let settles = if orders.iter().any(|o| matches!(o, Order::Smaller(_))) { COMES_SMALLER } else { SETTLES };
            (self.full, self.behind, self.room, self.steady, self.hot, self.cool, self.settled) = (0, 0, 0, 0, 0, 0, Some(now + settles));
        }
        orders
    }

    /// How many streams may come a size bigger, for all there's room for.
    fn spare(&self, streams: &[Stream]) -> u32 {
        if self.full + self.behind + self.hot > 0 {
            return 0;
        }
        let left = |side: &Side, card: bool| side.most - streams.iter().filter(|s| s.on_card == card).map(|s| s.work).sum::<f32>();
        [left(&self.card, true), left(&self.processor, false)].map(|left| (left.max(0.0) / ONE) as u32).iter().sum()
    }

    /// What's been found out, if anything has, and it's stood long enough to be worth keeping: how much the card takes, and the
    /// processors, nothing being that there's nothing to say of it.
    fn found(&self, now: Instant) -> Option<(f32, f32)> {
        let sides = [&self.card, &self.processor];
        let stood = sides.iter().all(|side| side.changed.is_none_or(|at| now.duration_since(at) >= STOOD));
        (stood && sides.iter().any(|side| side.kept.is_some())).then(|| (self.card.kept.unwrap_or(0.0), self.processor.kept.unwrap_or(0.0)))
    }
}

/// The wall's share, and the streams that are decoding, as they stand.
struct Shared {
    share: Share,
    streams: Vec<Stream>,
    /// Those that are on their way, as they've been placed.
    placed: Vec<Stream>,
    /// What the daemon has: on which card, and how much that took, and the processors, as it was told the last time, or told us.
    kept: Option<(u64, f32, f32)>,
    /// Which card this is, once there's a device on it (`card_of`).
    card: Option<u64>,
}

static SHARED: Mutex<Option<Shared>> = Mutex::new(None);

fn shared<T>(does: impl FnOnce(&mut Shared) -> T) -> Option<T> {
    let mut all = SHARED.lock().ok()?;
    Some(does(all.get_or_insert_with(|| Shared { share: Share::new(std::thread::available_parallelism().map_or(4, |n| n.get())), streams: Vec::new(), placed: Vec::new(), kept: None, card: None })))
}

/// `room`'s words, from the daemon: what an earlier time found out.
pub(crate) fn told(words: &str) {
    let mut words = words.split_whitespace();
    if let (Some(card), Some(takes), Some(processor)) = (words.next().and_then(|n| n.parse().ok()), words.next().and_then(|n| n.parse().ok()), words.next().and_then(|n| n.parse().ok())) {
        shared(|all| all.kept = Some((card, takes, processor)));
    }
}

/// The streams are decoded on `device`'s card: if that's the one an earlier time found out about, it's gone by from here on. Whether
/// it is.
pub(crate) fn on(device: &ID3D11Device) -> bool {
    let Some(card) = card_of(device) else { return false };
    shared(|all| {
        // The first of its devices says which card it is; a group on another, if there ever is one, doesn't change what's gone by.
        if all.card.is_some() {
            return false;
        }
        all.card = Some(card);
        let kept = all.kept.filter(|kept| kept.0 == card);
        if let Some((_, takes, processor)) = kept {
            all.share.told(takes, processor, Instant::now());
        }
        if !does_h264(device) {
            all.share.no_card();
        }
        kept.is_some()
    })
    .unwrap_or(false)
}

/// Whether the card `device` is on decodes these streams at all: Windows' engine has the processor do it where it doesn't (Windows' own
/// basic driver, a virtual machine's).
fn does_h264(device: &ID3D11Device) -> bool {
    let Ok(video) = device.cast::<ID3D11VideoDevice>() else { return false };
    let is_h264 = |kind| kind == D3D11_DECODER_PROFILE_H264_VLD_NOFGT || kind == D3D11_DECODER_PROFILE_H264_VLD_FGT;
    unsafe { (0..video.GetVideoDecoderProfileCount()).any(|i| video.GetVideoDecoderProfile(i).is_ok_and(is_h264)) }
}

/// Whether the card decodes any of them.
pub(crate) fn card_decodes() -> bool {
    shared(|all| all.share.card.most > 0.0).unwrap_or(true)
}

/// Which card `device` is on, and how many processors there are beside it: a number that says neither, for telling whether it's the
/// same ones the next time.
fn card_of(device: &ID3D11Device) -> Option<u64> {
    let d = unsafe { device.cast::<IDXGIDevice>().ok()?.GetAdapter().ok()?.GetDesc().ok()? };
    let processors = std::thread::available_parallelism().map_or(0, |n| n.get() as u32);
    // FNV-1a: it's to be the same number from one version to the next.
    let bytes = [d.VendorId, d.DeviceId, d.SubSysId, d.Revision, processors].into_iter().flat_map(u32::to_le_bytes);
    Some(bytes.fold(0xcbf2_9ce4_8422_2325, |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3)))
}

/// Whether the card decodes the stream that's starting in `slot`, and as which of `sizes` it starts, its renditions' work, the
/// biggest it may have first: it's counted, from now on. `either`: it's of a kind the processor does too.
pub(crate) fn place(slot: usize, sizes: &[f32], either: bool) -> (bool, usize) {
    shared(|all| {
        all.streams.retain(|s| s.slot != slot);
        all.placed.retain(|s| s.slot != slot);
        let there: Vec<Stream> = all.streams.iter().chain(&all.placed).copied().collect();
        let (on_card, at) = all.share.place(sizes, either, &there);
        all.placed.push(Stream { slot, work: sizes.get(at).copied().unwrap_or(0.0), on_card, moves: false, shrinks: false, seen: 0, shown: None, new: true, less: None });
        (on_card, at)
    })
    .unwrap_or((true, 0))
}

/// `streams` are all there are that are playing, and those in the slots `starting` are on their way.
pub(crate) fn there(streams: Vec<Stream>, starting: &[usize]) {
    shared(|all| {
        all.streams = streams;
        all.placed.retain(|s| starting.contains(&s.slot));
    });
}

/// What a look came to.
#[derive(Default)]
pub(crate) struct Looked {
    pub(crate) orders: Vec<Order>,
    /// How many streams may come a size bigger, and how many there may be (None: as many as there are places).
    pub(crate) spare: u32,
    pub(crate) fits: Option<usize>,
    /// What's been found out that the daemon hasn't got, for it to keep: which card, how much it takes, and the processors.
    pub(crate) found: Option<(u64, f32, f32)>,
}

/// What's to be done about those that are playing (`there`).
pub(crate) fn look(busy: Option<Load>, processors: Load) -> Looked {
    shared(|all| {
        let now = Instant::now();
        let orders = all.share.look(&all.streams, busy, processors, now);
        let spare = if orders.is_empty() { all.share.spare(&all.streams) } else { 0 };
        // Only what's different enough to matter: it's written to the disk.
        let differs = |a: f32, b: f32| (a - b).abs() > 0.05 * b;
        let found = all.card.zip(all.share.found(now)).map(|(card, (takes, processor))| (card, takes, processor));
        let found = found.filter(|now| all.kept.is_none_or(|was| was.0 != now.0 || differs(now.1, was.1) || differs(now.2, was.2)));
        all.kept = found.or(all.kept);
        Looked { orders, spare, fits: all.share.fits, found }
    })
    .unwrap_or_default()
}

/// Whether an engine of a card's that isn't said to be a decoder, or any other kind there's a word for, is one by its name: some
/// makers have one engine that decodes and encodes, and give it one of their own.
fn decodes(name: &[u16]) -> bool {
    let end = name.iter().position(|c| *c == 0).unwrap_or(name.len());
    let name = String::from_utf16_lossy(&name[..end]).to_ascii_lowercase();
    name.contains("codec") || name.contains("decod")
}

/// A card's video decoders, for how busy they are: everybody's work on them, not this process's alone.
pub(crate) struct Decoders {
    card: LUID,
    nodes: Vec<u32>,
    last: Option<(Instant, Vec<(i64, i64)>)>,
}

impl Decoders {
    /// Those of the card `device` is on: None if it has none, or Windows won't say.
    pub(crate) fn of(device: &ID3D11Device) -> Option<Decoders> {
        unsafe {
            let card = device.cast::<IDXGIDevice>().ok()?.GetAdapter().ok()?.GetDesc().ok()?.AdapterLuid;
            let mut open = D3DKMT_OPENADAPTERFROMLUID { AdapterLuid: card, hAdapter: 0 };
            D3DKMTOpenAdapterFromLuid(&mut open).ok().ok()?;
            // A card has a dozen engines or so; the first there isn't ends them.
            let nodes = (0..64u32)
                .map_while(|node| {
                    let mut about = D3DKMT_NODEMETADATA { NodeOrdinalAndAdapterIndex: node, ..Default::default() };
                    let mut ask = D3DKMT_QUERYADAPTERINFO { hAdapter: open.hAdapter, Type: KMTQAITYPE_NODEMETADATA, pPrivateDriverData: (&raw mut about).cast(), PrivateDriverDataSize: size_of::<D3DKMT_NODEMETADATA>() as u32 };
                    let there = D3DKMTQueryAdapterInfo(&mut ask).is_ok();
                    let (kind, name) = ({ about.NodeData.EngineType }, { about.NodeData.FriendlyName });
                    there.then_some((node, kind == DXGK_ENGINE_TYPE_VIDEO_DECODE || (kind == DXGK_ENGINE_TYPE_OTHER && decodes(&name))))
                })
                .filter_map(|(node, decodes)| decodes.then_some(node))
                .collect::<Vec<_>>();
            let _ = D3DKMTCloseAdapter(&D3DKMT_CLOSEADAPTER { hAdapter: open.hAdapter });
            (!nodes.is_empty()).then_some(Decoders { card, nodes, last: None })
        }
    }

    /// How long decoder `node` has been at work since Windows started, in tenths of a microsecond, and how much of that for this
    /// process: all of it, if there's no telling.
    fn worked(&self, node: u32) -> Option<(i64, i64)> {
        let mut ask = D3DKMT_QUERYSTATISTICS { Type: D3DKMT_QUERYSTATISTICS_NODE, AdapterLuid: self.card, ..Default::default() };
        ask.Anonymous.QueryNode.NodeId = node;
        unsafe {
            // What it finds out goes in there too, whatever its type says.
            D3DKMTQueryStatistics(&raw mut ask).ok().ok()?;
            let all = ask.QueryResult.NodeInformation.GlobalInformation.RunningTime;
            let mut ask = D3DKMT_QUERYSTATISTICS { Type: D3DKMT_QUERYSTATISTICS_PROCESS_NODE, AdapterLuid: self.card, hProcess: GetCurrentProcess(), ..Default::default() };
            ask.Anonymous.QueryProcessNode.NodeId = node;
            let ours = D3DKMTQueryStatistics(&raw mut ask).ok().map_or(all, |()| ask.QueryResult.ProcessNodeInformation.RunningTime);
            Some((all, ours))
        }
    }

    /// How much of the time since the last look the busiest of them was at work: None at the first, or if Windows won't say.
    pub(crate) fn busy(&mut self) -> Option<Load> {
        let (now, worked) = (Instant::now(), self.nodes.iter().map(|node| self.worked(*node)).collect::<Option<Vec<_>>>()?);
        let (since, was) = self.last.replace((now, worked.clone()))?;
        let took = now.duration_since(since).as_secs_f32() * 1e7;
        let part = |now: i64, was: i64| ((now - was) as f32 / took).clamp(0.0, 1.0);
        let loads = worked.iter().zip(&was).map(|(now, was)| (part(now.0, was.0), part(now.1, was.1)));
        loads.max_by(|a, b| a.0.total_cmp(&b.0)).map(|(all, ours)| Load { all, others: (all - ours).max(0.0) })
    }
}

/// How busy the processors are, all of them, whoever with.
#[derive(Default)]
pub(crate) struct Processors {
    idle: u64,
    all: u64,
    ours: u64,
}

impl Processors {
    /// How much of the time since the last look they were at work.
    pub(crate) fn busy(&mut self) -> Load {
        let (mut idle, mut kernel, mut user) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
        let (mut from, mut to, mut our_kernel, mut our_user) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
        if unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)).and_then(|()| GetProcessTimes(GetCurrentProcess(), &mut from, &mut to, &mut our_kernel, &mut our_user)) }.is_err() {
            return Load::from(0.0);
        }
        let n = |t: FILETIME| u64::from(t.dwHighDateTime) << 32 | u64::from(t.dwLowDateTime);
        // The kernel's time has the idle time in it.
        let now = Processors { idle: n(idle), all: n(kernel) + n(user), ours: n(our_kernel) + n(our_user) };
        let was = std::mem::replace(self, now);
        let passed = self.all.saturating_sub(was.all) as f32;
        if was.all == 0 || passed == 0.0 {
            return Load::from(0.0);
        }
        let all = 1.0 - self.idle.saturating_sub(was.idle) as f32 / passed;
        Load { all, others: (all - self.ours.saturating_sub(was.ours) as f32 / passed).max(0.0) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HD: f32 = 55.296;

    /// As the renditions here are: 16 to 9, `tall` lines high.
    fn work(tall: u32, frames: f32) -> f32 {
        let tall = tall as f32;
        tall * tall * 16.0 / 9.0 * frames / 1e6
    }

    fn streams(card: usize, processor: usize, shown: f32) -> Vec<Stream> {
        (0..card + processor).map(|slot| Stream { slot, work: work(720, 60.0), on_card: slot < card, moves: true, shrinks: true, seen: 100 + slot as u32, shown: Some(shown), new: false, less: Some(work(480, 30.0)) }).collect()
    }

    #[test]
    fn a_stream_s_work_is_its_pixels() {
        let work = super::work;
        assert!((work(1280, 720, 60.0) - HD).abs() < 0.01);
        assert!((work(1920, 1080, 60.0) / work(1280, 720, 60.0) - 2.25).abs() < 0.01);
        assert_eq!(work(1080, 1920, 60.0), work(1920, 1080, 60.0), "upright, it's no more than lying down");
    }

    #[test]
    fn the_first_go_on_the_card_and_the_rest_on_the_processor_while_that_has_room() {
        let mut share = Share::new(16);
        let place = |share: &Share, n: usize| {
            let mut there: Vec<Stream> = Vec::new();
            for slot in 0..n {
                let (on_card, at) = share.place(&[HD, work(480, 30.0), work(360, 30.0)], true, &there);
                there.push(Stream { slot, work: [HD, work(480, 30.0), work(360, 30.0)][at], on_card, moves: true, shrinks: true, seen: 0, shown: None, new: true, less: None });
            }
            there
        };
        let there = place(&share, 40);
        let on = |card| there.iter().take(36).filter(|s| s.on_card == card).count();
        assert_eq!((on(true), on(false)), (16, 20));
        assert!(there[36..].iter().all(|s| s.on_card && s.work == HD), "with no room on either that's known of, the card, as it is");
        // Known from before to take four: past that and the processors, they start smaller, none too much for either.
        share.told(4.0 * HD + 1.0, 4.0 * HD + 1.0, Instant::now());
        let there = place(&share, 12);
        assert!(there[..8].iter().all(|s| s.work == HD));
        assert!(there[8..].iter().all(|s| s.work < HD));
        // One the processor doesn't do goes on the card, whatever's there.
        assert!(share.place(&[HD], false, &streams(20, 0, 1.0)).0);
    }

    #[test]
    fn a_card_with_time_to_spare_gets_more_and_a_full_one_less_and_isnt_tried_again_soon() {
        let (mut share, mut now) = (Share::new(16), Instant::now());
        // One that's only just started: nothing's to be told from that.
        let mut starting = streams(16, 16, 1.0);
        starting[5].new = true;
        for _ in 0..10 {
            now += EVERY;
            assert!(share.look(&starting, Some(0.2.into()), 0.4.into(), now).is_empty());
        }
        // Room, three looks in a row: it's to have more, and the biggest of the processor's go to it.
        let mut moved = Vec::new();
        for _ in 0..10 {
            now += EVERY;
            moved = share.look(&streams(16, 16, 1.0), Some(0.7.into()), 0.4.into(), now);
            if !moved.is_empty() {
                break;
            }
        }
        assert_eq!(moved, [Order::ToCard(31)], "one fits");
        assert!(share.look(&streams(17, 15, 1.0), Some(0.99.into()), 0.4.into(), now + EVERY).is_empty(), "not while that's settling");
        // Full, two looks in a row, and barely a frame shown: a good deal off it, the smallest first.
        now += SETTLES;
        assert!(share.look(&streams(28, 4, 0.55), Some(0.99.into()), 0.4.into(), now).is_empty());
        let off = share.look(&streams(28, 4, 0.55), Some(0.99.into()), 0.4.into(), now + EVERY);
        assert_eq!(off, (0..9).map(Order::ToProcessor).collect::<Vec<_>>());
        // With time to spare again, it's left at that for a while: longer than usual, being tried with more having done it.
        now += SETTLES + EVERY;
        for _ in 0..170 {
            now += EVERY;
            assert!(share.look(&streams(19, 13, 1.0), Some(0.8.into()), 0.4.into(), now).is_empty());
        }
        assert!((0..30).any(|n| !share.look(&streams(19, 13, 1.0), Some(0.8.into()), 0.4.into(), now + n * EVERY).is_empty()));
    }

    #[test]
    fn what_neither_has_room_for_comes_smaller() {
        let (mut share, now) = (Share::new(4), Instant::now());
        // Four processors: five streams at the most, and there are four.
        let all = streams(20, 4, 0.7);
        share.look(&all, Some(1.0.into()), 0.6.into(), now);
        let orders = share.look(&all, Some(1.0.into()), 0.6.into(), now + EVERY);
        assert_eq!(orders, [Order::ToProcessor(0), Order::Smaller(1), Order::Smaller(2)]);
        // The processors all busy, and the card with none to spare; one that's as small as it comes is passed over.
        let (mut share, mut all) = (Share::new(16), streams(16, 10, 1.0));
        all[16].less = None;
        for n in 0..2 {
            assert!(share.look(&all, Some(0.9.into()), 0.95.into(), now + n * EVERY).is_empty());
        }
        assert_eq!(share.look(&all, Some(0.9.into()), 0.95.into(), now + 2 * EVERY), [Order::Smaller(17), Order::Smaller(18), Order::Smaller(19)]);
    }

    #[test]
    fn streams_that_dont_come_smaller_are_asked_a_few_times_and_then_there_are_too_many_of_them() {
        let (mut share, now) = (Share::new(4), Instant::now());
        let mut all = streams(20, 0, 0.7);
        for s in &mut all {
            s.moves = false;
        }
        let orders: Vec<Order> = (0..600).flat_map(|n| share.look(&all, Some(1.0.into()), 0.5.into(), now + n * EVERY)).collect();
        assert!((0..20).all(|slot| orders.iter().filter(|o| **o == Order::Smaller(slot)).count() <= ASKED as usize), "{orders:?}");
        assert!(share.fits.is_some_and(|fits| fits < 20), "{:?}", share.fits);
        // One that has come smaller after all starts afresh; those as big as ever don't.
        let asked: Vec<usize> = share.asked.iter().map(|asked| asked.0).collect();
        assert!(asked.contains(&0) && asked.contains(&1));
        (all[0].work, all[0].less) = (work(480, 30.0), None);
        share.look(&all, Some(1.0.into()), 0.5.into(), now + 600 * EVERY);
        assert!(share.asked.iter().all(|asked| asked.0 != 0) && share.asked.iter().any(|asked| asked.0 == 1));
    }

    #[test]
    fn one_that_s_heard_stays_and_with_no_telling_how_busy_the_card_is_it_goes_by_the_frames() {
        let (mut share, now) = (Share::new(16), Instant::now());
        let mut all = streams(6, 0, 0.5);
        (all[0].moves, all[0].shrinks) = (false, false);
        for n in 0..2 {
            assert!(share.look(&all, None, 0.3.into(), now + n * EVERY).is_empty());
        }
        assert_eq!(share.look(&all, None, 0.3.into(), now + 2 * EVERY), [Order::ToProcessor(1), Order::ToProcessor(2)]);
        // Smooth, it's left alone, and never given more.
        let (mut share, all) = (Share::new(16), streams(16, 4, 1.0));
        assert!((0..300).all(|n| share.look(&all, None, 0.3.into(), now + n * EVERY).is_empty()));
    }

    #[test]
    fn they_come_back_to_a_card_that_has_none_left() {
        // Every one of them moved off it, and somebody else with a little of it still.
        let (mut share, now) = (Share::new(16), Instant::now());
        let all = streams(0, 6, 1.0);
        let busy = Load { all: 0.05, others: 0.05 };
        assert_eq!(share.look(&all, Some(busy), 0.3.into(), now), [Order::ToCard(5), Order::ToCard(4)]);
        let busy = Load { all: 0.9, others: 0.9 };
        assert!((1..60).all(|n| Share::new(16).look(&all, Some(busy), 0.3.into(), now + n * EVERY).is_empty()), "not while that's all of it");
    }

    #[test]
    fn a_slow_network_isnt_a_full_card() {
        // Half of them late, and the rest fine: whatever decodes them, it isn't that.
        let (mut share, now) = (Share::new(16), Instant::now());
        let mut all = streams(12, 0, 1.0);
        for s in &mut all[..7] {
            s.shown = Some(0.3);
        }
        assert!((0..60).all(|n| share.look(&all, None, 0.3.into(), now + n * EVERY).is_empty()));
        // None of them with any video to show: the same.
        for s in &mut all {
            s.shown = None;
        }
        assert!((60..120).all(|n| share.look(&all, None, 0.3.into(), now + n * EVERY).is_empty()));
        assert!(!share.known());
    }

    #[test]
    fn a_decoder_is_known_by_its_name_where_its_kind_doesnt_say() {
        let name = |s: &str| s.encode_utf16().chain([0, 0]).collect::<Vec<u16>>();
        assert!(decodes(&name("Video Codec 0")) && decodes(&name("Video Decode 1")) && decodes(&name("H264 decoder")));
        assert!(!decodes(&name("Compute_0")) && !decodes(&name("Video Encode")) && !decodes(&name("")));
    }

    /// A PC that isn't there, with TVs on it that do as they're told as the daemon's do.
    struct Pc {
        /// How many streams of 720p60 its card decodes, and what it says of how busy that has it: the truth, half of it, nothing, or that
        /// it isn't.
        card: f32,
        says: Says,
        processors: usize,
    }

    #[derive(Clone, Copy, PartialEq, Debug)]
    enum Says {
        Busy,
        Half,
        Nothing,
        Idle,
    }

    /// How a while with `n` TVs went on it.
    #[derive(Debug)]
    struct Went {
        /// How many seconds it was behind, on whichever side did worse, by more than can be told; and the last of them.
        bad: u32,
        last_bad: u32,
        /// How many TVs were left at the end, and at the fewest; and how many of them smaller than they might be.
        left: usize,
        least: usize,
        small: usize,
    }

    const SIZES: [(u32, f32); 3] = [(720, 60.0), (480, 30.0), (360, 30.0)];

    /// `secs` of it, with another program taking most of the processors for a spell, or of the card's decoder for another.
    fn goes(pc: &Pc, share: &mut Share, n: usize, secs: u32, processors_taken: std::ops::Range<u32>, card_taken: std::ops::Range<u32>) -> Went {
        // Where each is, what size it is, when it last came smaller or bigger, and what it's to do and when.
        struct Tv {
            on_card: bool,
            size: usize,
            moved: u32,
            then: Option<(u32, bool, usize)>,
        }
        let (start, works) = (Instant::now(), SIZES.map(|(lines, frames)| work(lines, frames)));
        let mut tvs: Vec<(usize, Tv)> = Vec::new();
        let mut went = Went { bad: 0, last_bad: 0, left: 0, least: n, small: 0 };
        let stream = |slot: usize, tv: &Tv, t: u32, shown: f32| Stream { slot, work: works[tv.size], on_card: tv.on_card, moves: slot != 0 && tv.then.is_none(), shrinks: slot != 0 && tv.then.is_none(), seen: 1000 - slot as u32, shown: (t >= 8).then_some(shown), new: t < 8, less: works.get(tv.size + 1).copied() };
        for slot in 0..n {
            let there: Vec<Stream> = tvs.iter().map(|(slot, tv)| stream(*slot, tv, 0, 1.0)).collect();
            let (on_card, size) = share.place(&works, true, &there);
            tvs.push((slot, Tv { on_card, size, moved: 0, then: None }));
        }
        for t in 0..secs {
            for (_, tv) in &mut tvs {
                if let Some((_, on_card, size)) = tv.then.take_if(|then| t >= then.0) {
                    (tv.on_card, tv.size) = (on_card, size);
                }
            }
            let on = |card: bool| tvs.iter().filter(|(_, tv)| tv.on_card == card).map(|(_, tv)| works[tv.size]).sum::<f32>();
            let taken = if card_taken.contains(&t) { 0.7 } else { 0.0 };
            let asked = on(true) / (pc.card * (1.0 - taken) * HD);
            let card_shows = if asked > 1.0 { 1.0 / asked } else { 1.0 };
            // A third of a processor for each stream of 720p60, and a few for the rest there is to do.
            let others = if processors_taken.contains(&t) { 0.9 } else { 0.12 };
            let load = on(false) / HD * 0.35 / pc.processors as f32 + others;
            let processor_shows = if load > 1.0 { 1.0 / load } else { 1.0 };
            let least = if pc.says == Says::Half { FAR_BEHIND } else { BEHIND };
            if (on(true) > 0.0 && card_shows < least) || (on(false) > 0.0 && processor_shows < least) {
                (went.bad, went.last_bad) = (went.bad + 1, t);
            }
            let busy = match pc.says {
                Says::Busy => Some(Load { all: (taken + asked * (1.0 - taken)).min(1.0), others: taken }),
                Says::Half => Some((asked.min(1.0) / 2.0).into()),
                Says::Nothing => None,
                Says::Idle => Some(0.0.into()),
            };
            let all: Vec<Stream> = tvs.iter().map(|(slot, tv)| stream(*slot, tv, t, if tv.on_card { card_shows } else { processor_shows })).collect();
            let now = start + t * EVERY;
            for order in share.look(&all, busy, Load { all: load.min(1.0), others }, now) {
                let (Order::ToCard(slot) | Order::ToProcessor(slot) | Order::Smaller(slot)) = order;
                let tv = &mut tvs.iter_mut().find(|(s, _)| *s == slot).unwrap().1;
                match order {
                    Order::ToCard(_) => tv.then = Some((t + 3, true, tv.size)),
                    Order::ToProcessor(_) => tv.then = Some((t + 3, false, tv.size)),
                    Order::Smaller(_) => (tv.then, tv.moved) = (Some((t + 4, tv.on_card, tv.size + 1)), t),
                }
            }
            // As many as there's room for come a size bigger, once they've been smaller for a minute.
            let spare = share.spare(&all) as usize;
            for (_, tv) in tvs.iter_mut().filter(|(_, tv)| tv.size > 0 && tv.then.is_none() && t >= tv.moved + 60).take(spare) {
                (tv.then, tv.moved) = (Some((t + 4, tv.on_card, tv.size - 1)), t);
            }
            if let Some(fits) = share.fits {
                tvs.truncate(fits.max(1));
            }
            went.least = went.least.min(tvs.len());
        }
        (went.left, went.small) = (tvs.len(), tvs.iter().filter(|(_, tv)| tv.size > 0).count());
        went
    }

    const NEVER: std::ops::Range<u32> = 0..0;

    #[test]
    fn whatever_the_card_and_the_processors_they_soon_keep_up_and_go_on_keeping_up() {
        for n in [16, 32] {
            for card in [3.0, 4.0, 8.0, 12.0, 22.0, 60.0] {
                for processors in [4, 8, 16] {
                    for says in [Says::Busy, Says::Half, Says::Nothing, Says::Idle] {
                        let pc = Pc { card, says, processors };
                        let mut share = Share::new(processors);
                        let first = goes(&pc, &mut share, n, 900, NEVER, NEVER);
                        println!("{n} TVs, a card for {card}, {processors} processors, {says:?}: {first:?}, card {:.1}, processor {:.1}", share.card.most / HD, share.processor.most / HD);
                        assert!(first.bad <= 130, "bad for long: {n} on {card}, {processors} processors, {says:?}: {first:?}");
                        assert!(first.left >= n / 2, "too few left: {n} on {card}, {processors} processors, {says:?}: {first:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn another_program_s_busy_spell_passes_and_isnt_kept() {
        // On the processors, and on the card's decoder; and on a card with none of them on the processor before.
        for (n, processors_taken, card_taken) in [(28, 100..106, NEVER), (28, 100..160, NEVER), (28, NEVER, 100..115), (8, NEVER, 100..160)] {
            let pc = Pc { card: 14.0, says: Says::Busy, processors: 16 };
            let mut share = Share::new(16);
            // What it takes by itself is found out first, if there's that much to do.
            let before = goes(&pc, &mut share, n, 90, NEVER, NEVER);
            let kept = share.card.kept;
            let ends = processors_taken.end.max(card_taken.end);
            let went = goes(&pc, &mut share, n, 600, processors_taken.clone(), card_taken.clone());
            println!("{n} TVs, {processors_taken:?} {card_taken:?}: {before:?}, then {went:?}; {kept:?} {:?}", share.card.kept);
            assert_eq!((went.left, went.small), (n, 0), "every one as big as it was before");
            assert!(went.last_bad < ends + 5, "{went:?}");
            assert!(share.card.kept.is_none_or(|now| kept.is_some_and(|kept| now >= kept)), "nothing's made of what another left it");
            assert_eq!(share.processor.kept, None);
        }
    }

    #[test]
    fn another_program_that_s_at_it_for_long_doesnt_have_the_tvs_turned_off_one_by_one() {
        // Three minutes of another program on every processor, and then on the card's decoder.
        for (processors_taken, card_taken) in [(100..280, NEVER), (NEVER, 100..280)] {
            let pc = Pc { card: 14.0, says: Says::Busy, processors: 16 };
            let mut share = Share::new(16);
            goes(&pc, &mut share, 24, 90, NEVER, NEVER);
            let went = goes(&pc, &mut share, 24, 300, processors_taken.clone(), card_taken.clone());
            println!("{processors_taken:?} {card_taken:?}: {went:?}, may be {:?}", share.fits);
            assert!(went.least >= 18, "{went:?}");
            assert_eq!(share.fits, None, "as many as before, once it's done");
        }
        // Nor does one small stream that shows little, whatever's the matter with it, with all the rest as they should be.
        let (mut share, now) = (Share::new(16), Instant::now());
        let mut all = streams(16, 1, 1.0);
        (all[16].work, all[16].shown, all[16].less) = (work(360, 30.0), Some(0.3), None);
        for n in 0..600 {
            share.look(&all, Some(0.6.into()), 0.3.into(), now + n * EVERY);
        }
        assert_eq!(share.fits, None);
    }

    #[test]
    fn with_a_card_that_decodes_none_of_them_they_re_all_the_processor_s() {
        let mut share = Share::new(8);
        share.no_card();
        let mut there: Vec<Stream> = Vec::new();
        for slot in 0..16 {
            let sizes = [HD, work(480, 30.0), work(360, 30.0)];
            let (on_card, at) = share.place(&sizes, true, &there);
            assert!(!on_card);
            there.push(Stream { slot, work: sizes[at], on_card, moves: true, shrinks: true, seen: 0, shown: Some(1.0), new: false, less: sizes.get(at + 1).copied() });
        }
        assert!(there[0].work == HD && there[15].work < HD, "those there's no room for start smaller");
        // Whatever the card's said to be doing, none's sent there; and there's still something to be done about too many.
        let now = Instant::now();
        let orders: Vec<Order> = (0..900).flat_map(|n| share.look(&there, Some(0.0.into()), 0.97.into(), now + n * EVERY)).collect();
        assert!(orders.iter().any(|o| matches!(o, Order::Smaller(_))) && !orders.iter().any(|o| matches!(o, Order::ToCard(_))));
    }

    #[test]
    fn what_was_found_out_is_known_the_next_time() {
        for says in [Says::Busy, Says::Half, Says::Nothing, Says::Idle] {
            for card in [4.0, 8.0, 12.0] {
                let pc = Pc { card, says, processors: 8 };
                let mut share = Share::new(8);
                let first = goes(&pc, &mut share, 16, 300, NEVER, NEVER);
                assert!(share.found(Instant::now()).is_none(), "a change that's still to come isn't one that's stood");
                let (takes, processor) = share.found(Instant::now() + Duration::from_secs(3600)).unwrap();
                let mut again = Share::new(8);
                again.told(takes, processor, Instant::now());
                let next = goes(&pc, &mut again, 16, 60, NEVER, NEVER);
                println!("a card for {card}, {says:?}: {first:?}, then {next:?}");
                assert!(first.bad > 0);
                assert_eq!(next.bad, 0, "a card for {card}, {says:?}");
            }
        }
        // Whatever the file says, there's room for something, and no more than there could be.
        let mut share = Share::new(8);
        share.told(f32::NAN, 0.0, Instant::now());
        assert!(!share.known() && share.found(Instant::now()).is_none());
        share.told(-5.0, 1e9, Instant::now());
        assert_eq!((share.known(), share.processor.most), (false, share.processors));
        share.told(1.0, 0.0, Instant::now());
        assert_eq!((share.card.most, share.processor.most), (LEAST, share.processors));
    }
}
