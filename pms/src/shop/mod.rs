//! Channel 99: H$N, the Hood Shopping Network, which sells things all day. Everything's $0.00, and all of it's true: what's in the boxes is
//! PimpMyShell's own settings, ones that hardly anybody would find by themselves, and BUY NOW on the remote turns one on; the rest is for
//! PTV's skate park, where it's then standing (iss/skate/bought.rs), or does what it says to the taskbar, the channels or the host himself.
//! RETURN IT puts back what was there before (shelf.rs).
//!
//! What's on is by the wall clock, each thing a while (`SLOT_MS`), so every set and the pop-out show the same one, with nothing passed between
//! them. The host's the crab from channel 3: he has the hands for it.
//!
//! The channel only shows what's sold and asks for it. It's the daemon that sells it: the studio, sandboxed, says which thing and which key,
//! and the daemon does that if it's one of these, and says back what's been bought (`stocked`).

mod bling;
pub(crate) mod bug;
pub(crate) mod film;
mod goods;
pub(crate) mod gray;
mod host;
mod panels;
pub(crate) mod reader;
pub(crate) mod shelf;
mod stage;
mod wares;
mod wares2;
mod wheel;

use std::sync::atomic::{AtomicI64, AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::Instant;

use pms_screen::Till;

use crate::feed::Rect;
use crate::feed::pace::Keeping;
use crate::lang::shop::{self as t, Id};
use crate::tv::Canvas;

pub(crate) const CHANNEL: u32 = pms_screen::SHOP_CHANNEL;

/// What's sold for the skate park.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Thing {
    TubeMan,
    HotTub,
    GoldCrab,
    Flamingos,
    /// The hot tub's duck, as big as it comes.
    Duck,
    /// How long it is since anybody fell.
    Sign,
    /// What there is to sit on when a meteor's been.
    LawnChair,
}

impl Thing {
    pub const ALL: [Thing; 7] = [Thing::TubeMan, Thing::HotTub, Thing::GoldCrab, Thing::Flamingos, Thing::Duck, Thing::Sign, Thing::LawnChair];

    /// Its name in the settings file (`[iss] bought`).
    pub fn name(self) -> &'static str {
        match self {
            Thing::TubeMan => "tube_man",
            Thing::HotTub => "hot_tub",
            Thing::GoldCrab => "gold_crab",
            Thing::Flamingos => "flamingos",
            Thing::Duck => "duck",
            Thing::Sign => "safety_sign",
            Thing::LawnChair => "lawn_chair",
        }
    }
}

/// Everything there is to buy.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Item {
    /// The Media Pimper's picture taken apart by a comb filter, not the notch of the tuner it comes with.
    Comb,
    Microwave,
    /// More rings round a pimped card's logo.
    Rings,
    /// All of PimpMyShell in Redneck.
    Redneck,
    /// Twaterama from anywhere, by a key.
    Keys,
    /// The host stays in: he goes for no more walks (crab.rs).
    Pot,
    /// The taskbar as Windows has it, for a minute.
    Peace,
    /// Whoever buys it's on hold from then on.
    Hold,
    /// A pot of chili on the taskbar, that's been on as long as Windows has (cooker.rs).
    Cooker,
    /// Channel 1's crowd in the shirts of whoever's playing.
    Shirts,
    /// A medallion the host can't stand up in.
    Chain,
    /// A moth round the taskbar.
    Bug,
    /// The channels in black and white.
    Before,
    /// A second meter for the same RAM.
    MoreRam,
    /// The Media Pimper's window opens as a lowrider does.
    Hydraulics,
    /// Notifications come in gold.
    Toaster,
    /// Somebody tall in front of you on channel 1 (tall.rs).
    TallRat,
    /// The film's back on the Media Pimper's screen (film.rs).
    Film,
    /// Somebody comes and reads the meters (reader.rs).
    Reader,
    /// What the station's tank does in miles is put down to you.
    Miles,
    /// The pagefile's pie, which is for when memory's short, is out all the time.
    Pie,
    /// One pixel of the taskbar, stuck on green.
    Pixel,
    For(Thing),
}

/// What's said of one: its name, before and after, why anybody would, and what's said once they have.
struct Pitch {
    name: Id,
    before: Id,
    after: Id,
    why: Id,
    yours: Id,
}

impl Item {
    /// In the order they're gone through (`on_at`): what's for the park every third one, the two for the host himself nine apart, and the two
    /// for channel 1 twelve, so that whatever the day's step, no two of any of them come one after the other.
    pub const ALL: [Item; 29] = [
        Item::For(Thing::TubeMan),
        Item::Pot,
        Item::Microwave,
        Item::For(Thing::HotTub),
        Item::Redneck,
        Item::Hold,
        Item::For(Thing::Flamingos),
        Item::TallRat,
        Item::Bug,
        Item::For(Thing::Duck),
        Item::Chain,
        Item::Rings,
        Item::For(Thing::GoldCrab),
        Item::Cooker,
        Item::Keys,
        Item::For(Thing::Sign),
        Item::Before,
        Item::Toaster,
        Item::For(Thing::LawnChair),
        Item::Shirts,
        Item::MoreRam,
        Item::Film,
        Item::Reader,
        Item::Comb,
        Item::Miles,
        Item::Hydraulics,
        Item::Pie,
        Item::Pixel,
        Item::Peace,
    ];

    pub fn number(self) -> usize {
        Item::ALL.iter().position(|i| *i == self).unwrap_or_default()
    }

    pub fn of_number(n: usize) -> Option<Item> {
        Item::ALL.get(n).copied()
    }

    fn pitch(self) -> Pitch {
        let (name, before, after, why, yours) = match self {
            Item::Comb => (t::COMB, t::COMB_BEFORE, t::COMB_AFTER, t::COMB_WHY, t::SAYS_YOURS),
            Item::Microwave => (t::MICROWAVE, t::MICROWAVE_BEFORE, t::MICROWAVE_AFTER, t::MICROWAVE_WHY, t::SAYS_YOURS),
            Item::Rings => (t::RINGS, t::RINGS_BEFORE, t::RINGS_AFTER, t::RINGS_WHY, t::SAYS_YOURS),
            Item::Redneck => (t::REDNECK, t::REDNECK_BEFORE, t::REDNECK_AFTER, t::REDNECK_WHY, t::SAYS_YOURS),
            Item::Keys => (t::RAMA_KEY, t::RAMA_KEY_BEFORE, t::RAMA_KEY_AFTER, t::RAMA_KEY_WHY, t::SAYS_YOURS),
            Item::Pot => (t::CRAB_POT, t::CRAB_POT_BEFORE, t::CRAB_POT_AFTER, t::CRAB_POT_WHY, t::CRAB_POT_YOURS),
            Item::Peace => (t::PEACE, t::PEACE_BEFORE, t::PEACE_AFTER, t::PEACE_WHY, t::SAYS_YOURS),
            Item::Hold => (t::ON_HOLD, t::ON_HOLD_BEFORE, t::ON_HOLD_AFTER, t::ON_HOLD_WHY, t::ON_HOLD_YOURS),
            Item::Cooker => (t::COOKER, t::COOKER_BEFORE, t::COOKER_AFTER, t::COOKER_WHY, t::COOKER_YOURS),
            Item::Shirts => (t::SHIRTS, t::SHIRTS_BEFORE, t::SHIRTS_AFTER, t::SHIRTS_WHY, t::SHIRTS_YOURS),
            Item::Chain => (t::CHAIN, t::CHAIN_BEFORE, t::CHAIN_AFTER, t::CHAIN_WHY, t::CHAIN_YOURS),
            Item::Bug => (t::BUG, t::BUG_BEFORE, t::BUG_AFTER, t::BUG_WHY, t::BUG_YOURS),
            Item::Before => (t::GRAY, t::GRAY_BEFORE, t::GRAY_AFTER, t::GRAY_WHY, t::GRAY_YOURS),
            Item::MoreRam => (t::MORE_RAM, t::MORE_RAM_BEFORE, t::MORE_RAM_AFTER, t::MORE_RAM_WHY, t::MORE_RAM_YOURS),
            Item::Hydraulics => (t::HYDRAULICS, t::HYDRAULICS_BEFORE, t::HYDRAULICS_AFTER, t::HYDRAULICS_WHY, t::HYDRAULICS_YOURS),
            Item::Toaster => (t::TOASTER, t::TOASTER_BEFORE, t::TOASTER_AFTER, t::TOASTER_WHY, t::TOASTER_YOURS),
            Item::TallRat => (t::TALL_RAT, t::TALL_RAT_BEFORE, t::TALL_RAT_AFTER, t::TALL_RAT_WHY, t::TALL_RAT_YOURS),
            Item::Film => (t::FILM, t::FILM_BEFORE, t::FILM_AFTER, t::FILM_WHY, t::FILM_YOURS),
            Item::Reader => (t::READER, t::READER_BEFORE, t::READER_AFTER, t::READER_WHY, t::READER_YOURS),
            Item::Miles => (t::MILES, t::MILES_BEFORE, t::MILES_AFTER, t::MILES_WHY, t::MILES_YOURS),
            Item::Pie => (t::PIE, t::PIE_BEFORE, t::PIE_AFTER, t::PIE_WHY, t::PIE_YOURS),
            Item::Pixel => (t::PIXEL, t::PIXEL_BEFORE, t::PIXEL_AFTER, t::PIXEL_WHY, t::PIXEL_YOURS),
            Item::For(Thing::TubeMan) => (t::TUBE_MAN, t::TUBE_MAN_BEFORE, t::TUBE_MAN_AFTER, t::TUBE_MAN_WHY, t::SAYS_YOURS),
            Item::For(Thing::HotTub) => (t::HOT_TUB, t::HOT_TUB_BEFORE, t::HOT_TUB_AFTER, t::HOT_TUB_WHY, t::SAYS_YOURS),
            Item::For(Thing::GoldCrab) => (t::GOLD_CRAB, t::GOLD_CRAB_BEFORE, t::GOLD_CRAB_AFTER, t::GOLD_CRAB_WHY, t::SAYS_YOURS),
            Item::For(Thing::Flamingos) => (t::FLAMINGOS, t::FLAMINGOS_BEFORE, t::FLAMINGOS_AFTER, t::FLAMINGOS_WHY, t::SAYS_YOURS),
            Item::For(Thing::Duck) => (t::DUCK, t::DUCK_BEFORE, t::DUCK_AFTER, t::DUCK_WHY, t::DUCK_YOURS),
            Item::For(Thing::Sign) => (t::SAFETY, t::SAFETY_BEFORE, t::SAFETY_AFTER, t::SAFETY_WHY, t::SAFETY_YOURS),
            Item::For(Thing::LawnChair) => (t::COVER, t::COVER_BEFORE, t::COVER_AFTER, t::COVER_WHY, t::COVER_YOURS),
        };
        Pitch { name, before, after, why, yours }
    }

    /// Why there's none to be had, when there isn't.
    fn how_out(self) -> Id {
        match self {
            Item::Peace => t::HOW_OUT_BUSY,
            Item::Chain => t::HOW_OUT_POT,
            _ => t::HOW_OUT,
        }
    }

    /// Its name in the settings (`[shop] bought`), where it's one that's only bought: the rest are settings that were there already, or the
    /// park's, or nothing that's kept.
    pub fn setting(self) -> Option<&'static str> {
        Some(match self {
            Item::Hold => "on_hold",
            Item::Cooker => "slow_cooker",
            Item::Shirts => "tour_shirts",
            Item::Chain => "big_chain",
            Item::Bug => "one_bug",
            Item::Before => "the_before",
            Item::MoreRam => "more_ram",
            Item::Hydraulics => "hydraulics",
            Item::TallRat => "tall_rat",
            Item::Film => "factory_film",
            Item::Reader => "meter_reader",
            Item::Miles => "tank_miles",
            Item::Pixel => "stuck_pixel",
            _ => return None,
        })
    }
}

/// The names there are for `[shop] bought`.
pub fn settings() -> Vec<&'static str> {
    Item::ALL.into_iter().filter_map(Item::setting).collect()
}

/// Whether `config` says there's one of `item`, of those that are only bought.
pub(crate) fn bought(config: &crate::config::Config, item: Item) -> bool {
    item.setting().is_some_and(|name| config.shop.as_ref().is_some_and(|s| s.bought.iter().any(|b| b == name)))
}

/// How long each thing's on; and how long after the next has come on a key's still for the one before: somebody was reaching for it.
const SLOT_MS: i64 = 24_000;
const LATE_MS: i64 = 1_300;
/// How long SOLD is up.
const DEAL_MS: i64 = 5_000;
/// From when to when the wheel rolls by as one thing gives way to the next, in ms from that.
const WIPE_MS: (i64, i64) = (-550, 1_000);

/// What's on at `now` (ms on the wall clock), and how long it's been: all of them in turn, in an order of the day's own.
fn on_at(now: i64) -> (Item, i64) {
    let n = now.div_euclid(SLOT_MS);
    // How many there are is a prime, so any step goes through them all; these steps keep what's for the park apart (`Item::ALL`).
    const STEPS: [i64; 10] = [1, 10, 4, 19, 7, 13, 2, 16, 22, 21];
    let step = STEPS[now.div_euclid(86_400_000).rem_euclid(STEPS.len() as i64) as usize];
    (Item::ALL[(n * step).rem_euclid(Item::ALL.len() as i64) as usize], now.rem_euclid(SLOT_MS))
}

/// When a set that means to stay till `at` goes, for what's on by then not to be cut off: as its time's up, just before the wheel rolls by. One
/// that means to stay as long as a thing's on (`SLOT_MS`) has seen all of one by then, wherever it came in.
pub(crate) fn seen_out(at: i64) -> i64 {
    let ends = |n: i64| n * SLOT_MS + WIPE_MS.0;
    let n = at.div_euclid(SLOT_MS);
    ends(if ends(n) >= at { n } else if ends(n + 1) >= at { n + 1 } else { n + 2 })
}

/// Whether what came of a key that was pressed is still up at `now`.
pub(crate) fn dealing(now: i64) -> bool {
    deal(now).is_some()
}

/// Which one a key pressed at `now` is for.
fn meant(now: i64) -> Item {
    on_at(now - LATE_MS).0
}

/// What there's one of already, and what can't be had just now, as the daemon last said: a bit each, by its number.
static STOCK: AtomicU64 = AtomicU64::new(0);

/// Since when some of it's been going on, or till when, as the daemon last said: ms on the wall clock, and 0 where it isn't.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum When {
    /// On hold since.
    Hold,
    /// Covered for meteors since.
    Cover,
    /// The minute of peace and quiet was over at.
    Peace,
    /// Miles have been put down to you since.
    Miles,
    /// Not when, but how many times: that the meters have been read.
    Read,
}

const WHENS: [When; 5] = [When::Hold, When::Cover, When::Peace, When::Miles, When::Read];
static WHEN: [AtomicI64; 5] = [const { AtomicI64::new(0) }; 5];

pub(crate) fn since(what: When) -> Option<i64> {
    Some(WHEN[what as usize].load(Ordering::Relaxed)).filter(|ms| *ms > 0)
}

/// How the shelf is: what's been bought (`has`) and what's sold out (`out`), a bit each by its number; and since when (`When`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) struct Stock {
    pub has: u32,
    pub out: u32,
    pub when: [i64; 5],
}

/// How the shelf is, as the daemon has it (`shelf::stock`). What a key's just been pressed for stays as the key left it while that's being
/// told of: the daemon says how its settings were a moment ago, before it had done it.
pub(crate) fn stocked(stock: Stock) {
    let said = u64::from(stock.out) << 32 | u64::from(stock.has);
    let pressed = match deal(pms_screen::now_ms() as i64) {
        Some((item, Deal::Sold | Deal::Returned | Deal::Had | Deal::NotYours, _)) => Some(item),
        _ => None,
    };
    let bit = pressed.map_or(0, |item| 1u64 << item.number());
    let _ = STOCK.try_update(Ordering::Relaxed, Ordering::Relaxed, |now| Some(said & !bit | now & bit));
    for what in WHENS {
        if pressed.is_none() || pressed != what.of() {
            WHEN[what as usize].store(stock.when[what as usize], Ordering::Relaxed);
        }
    }
}

impl When {
    /// Which thing that's of, if it's since it was bought.
    fn of(self) -> Option<Item> {
        match self {
            When::Hold => Some(Item::Hold),
            When::Cover => Some(Item::For(Thing::LawnChair)),
            When::Miles => Some(Item::Miles),
            When::Peace | When::Read => None,
        }
    }
}

fn has(item: Item) -> bool {
    STOCK.load(Ordering::Relaxed) >> item.number() & 1 != 0
}

/// Channel 1's crowd in shirts, or somebody tall in front of it, for a film of it.
#[cfg(test)]
pub(crate) fn dresses_them() {
    STOCK.fetch_or(1 << Item::Shirts.number(), Ordering::Relaxed);
}

#[cfg(test)]
pub(crate) fn stands_in_front() {
    STOCK.fetch_or(1 << Item::TallRat.number(), Ordering::Relaxed);
}

fn sold_out(item: Item) -> bool {
    STOCK.load(Ordering::Relaxed) >> (32 + item.number()) & 1 != 0
}

/// Whether `thing` stands in the park.
pub(crate) fn stands(thing: Thing) -> bool {
    has(Item::For(thing))
}

/// Whether the channels are in black and white.
pub(crate) fn before() -> bool {
    has(Item::Before)
}

/// Whether the Media Pimper's window is on hydraulics; which it's as good as not, where Windows' windows are to keep still.
pub(crate) fn lowered() -> bool {
    has(Item::Hydraulics) && !sold_out(Item::Hydraulics)
}

/// Whether there's film on the Media Pimper's screen.
pub(crate) fn filmed() -> bool {
    has(Item::Film)
}

/// Whether there's somebody tall in front of you on channel 1.
pub(crate) fn tall() -> bool {
    has(Item::TallRat)
}

/// Whether channel 1's crowd is in shirts.
pub(crate) fn shirted() -> bool {
    has(Item::Shirts)
}

/// How a key pressed went.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Deal {
    Sold,
    Returned,
    /// There's one already.
    Had,
    /// There's none to send back.
    NotYours,
    SoldOut,
}

/// The last one: what of, how it went, and when.
static DEAL: Mutex<Option<(Item, Deal, i64)>> = Mutex::new(None);

fn deal(now: i64) -> Option<(Item, Deal, i64)> {
    last_deal(now).filter(|(.., ago)| (0..DEAL_MS).contains(ago))
}

/// The same, however long ago.
fn last_deal(now: i64) -> Option<(Item, Deal, i64)> {
    let last = *DEAL.lock().unwrap_or_else(PoisonError::into_inner);
    last.map(|(item, how, at)| (item, how, now - at))
}

/// What's been bought for the park and not been seen there yet, and from when it's been shown, in ms; 0, till it is.
static UNSEEN: Mutex<Option<(Thing, i64)>> = Mutex::new(None);
/// How long it's shown for.
const SHOWN_MS: i64 = 4_000;

/// What's just been bought for the park, if nobody's seen it there yet, and how long ago it began to be shown: asked for each picture of the
/// park, the first of them after the sale is when.
pub(crate) fn unseen(now: i64) -> Option<(Thing, i64)> {
    let mut new = UNSEEN.lock().unwrap_or_else(PoisonError::into_inner);
    let (what, from) = new.as_mut()?;
    if *from == 0 {
        *from = now;
    }
    let shown = (*what, (now - *from).max(0));
    if shown.1 >= SHOWN_MS {
        *new = None;
        return None;
    }
    Some(shown)
}

/// A key on a remote, for what's on now: the daemon's asked, and it's said to be done, which it will be by the time anybody's looked.
pub(crate) fn press(key: Till) {
    let now = pms_screen::now_ms() as i64;
    // While one's being told of, it's that one that's on.
    let item = deal(now).map_or_else(|| meant(now), |(item, ..)| item);
    let how = match key {
        Till::Buy if has(item) => Deal::Had,
        Till::Buy if sold_out(item) => Deal::SoldOut,
        Till::Buy => Deal::Sold,
        Till::Return if has(item) => Deal::Returned,
        Till::Return => Deal::NotYours,
    };
    if matches!(how, Deal::Sold | Deal::Returned) {
        // There's never one of these to have: it's over in a minute.
        if item != Item::Peace {
            STOCK.fetch_xor(1 << item.number(), Ordering::Relaxed);
        }
        if let Item::For(what) = item {
            *UNSEEN.lock().unwrap_or_else(PoisonError::into_inner) = (how == Deal::Sold).then_some((what, 0));
        }
        if let Some(what) = WHENS.into_iter().find(|w| w.of() == Some(item)) {
            WHEN[what as usize].store(if how == Deal::Sold { now } else { 0 }, Ordering::Relaxed);
        }
        if crate::studio::inside() {
            crate::studio::till(item.number(), how == Deal::Sold);
        } else {
            shelf::ask(item, how == Deal::Sold);
        }
    }
    *DEAL.lock().unwrap_or_else(PoisonError::into_inner) = Some((item, how, now));
}

/// What's up, on a set and in the pop-out alike.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Show {
    item: Item,
    /// How long it's been on, and how long there is of it, in ms.
    into: i64,
    left: i64,
    has: bool,
    out: bool,
    deal: Option<(Deal, i64)>,
    /// The host's out for a walk (crab.rs).
    alone: bool,
    /// He's in the pot, or has his medallion on, whatever it is that's up.
    potted: bool,
    chained: bool,
    /// How long ago he began to ask how the peace and quiet was, in ms, while he does.
    asks: Option<i64>,
    /// How long it is since one thing gave way to another, or till it does (less than none), in ms: while the wheel's rolling by.
    wipe: Option<i64>,
}

impl Show {
    fn at(now: i64) -> Show {
        let (item, into) = on_at(now);
        let deal = deal(now);
        let item = deal.map_or(item, |(of, ..)| of);
        Show { item, into, left: SLOT_MS - into, has: has(item), out: sold_out(item), deal: deal.map(|(_, how, ago)| (how, ago)), alone: crate::crab::now().is_some(), potted: has(Item::Pot), chained: has(Item::Chain), asks: asks(now), wipe: wipe(now, last_deal(now)) }
    }
}

/// How long he asks for.
const ASKS_MS: i64 = 4_000;

/// How long ago he began to ask how the peace and quiet was: from when anybody's next on the channel after there's been some.
fn asks(now: i64) -> Option<i64> {
    /// Which minute's been asked about, and from when.
    static ASKED: Mutex<(i64, i64)> = Mutex::new((0, 0));
    let over = since(When::Peace)?;
    let mut asked = ASKED.lock().unwrap_or_else(PoisonError::into_inner);
    if asked.0 != over {
        *asked = (over, now);
    }
    Some(now - asked.1).filter(|ago| (0..ASKS_MS).contains(ago))
}

/// How far the wheel's rolling by is at `now`, given the `last` deal there was: it goes by whenever what's up changes, which is at the end of a
/// thing's time, or at the end of a deal that went on past that.
fn wipe(now: i64, last: Option<(Item, Deal, i64)>) -> Option<i64> {
    let passing = |at: i64| (WIPE_MS.0..WIPE_MS.1).contains(&at).then_some(at);
    let (item, into) = on_at(now);
    // From when a deal's over: what was it for, and is that what's on then?
    if let Some((of, _, ago)) = last
        && (0..DEAL_MS + WIPE_MS.1).contains(&ago)
    {
        let over = ago - DEAL_MS;
        if on_at(now - over).0 != of {
            return passing(over);
        }
        // Still on when it's over: and then its own time's as ever, unless that's up while it's told of.
        if over < 0 && item == of && SLOT_MS - into <= -over {
            return None;
        }
    }
    passing(into).or_else(|| passing(into - SLOT_MS))
}

/// What a set on the channel shows, for the pop-out: that it's on. The rest's the clock's, and the shelf's.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Moment {
    item: Item,
}

/// The channel on a set.
#[derive(Default)]
pub(crate) struct Shop {
    at: Option<i64>,
}

/// How long each picture's up on a set: what's on the wheel goes round slowly.
const PICTURE_MS: i64 = 50;

impl Shop {
    pub fn restart(&mut self) {
        self.at = None;
    }

    pub fn moment(&self, now: i64) -> Moment {
        Moment { item: Show::at(now).item }
    }

    /// How long until it's another moment, as far as it's the clock's to say.
    pub fn feed_due(&self, now: i64) -> i64 {
        (SLOT_MS - now.rem_euclid(SLOT_MS)).min(1000)
    }

    pub fn due(&self, now: i64) -> i64 {
        PICTURE_MS - now.rem_euclid(PICTURE_MS)
    }

    /// The channel at `now` (ms on the wall clock), with its number about to go over it or not. Whether anything changed.
    pub fn frame(&mut self, now: i64, c: &mut Canvas, number: bool) -> bool {
        let at = now.div_euclid(PICTURE_MS);
        if self.at.replace(at) == Some(at) && !number {
            return false;
        }
        stage::on_a_set(c, &Show::at(now), now, number);
        true
    }
}

/// The channel in the pop-out, on the feeds' thread.
pub(crate) struct Feeder {
    stage: stage::Stage,
    keeping: Keeping,
}

impl Feeder {
    pub fn new() -> Feeder {
        Feeder { stage: stage::Stage::new(), keeping: Keeping::default() }
    }

    pub fn pixels(&self) -> &[u8] {
        self.stage.pixels()
    }

    /// Whether it's to be drawn again on the clock's tick `k`: every one, or every other where they take too long.
    pub fn moves_on(&self, k: u64) -> bool {
        self.keeping.on(k)
    }

    /// The channel as it is now: what of it changed.
    pub fn draw(&mut self) -> Vec<Rect> {
        let (now, began) = (pms_screen::now_ms() as i64, Instant::now());
        let changed = self.stage.draw(&Show::at(now), now);
        self.keeping.drew(began.elapsed().as_secs_f32() * 1000.0);
        changed
    }
}

// --- What's filled in ----------------------------------------------------------------------------------------------------------------

/// How long `ms` is, in words.
pub(crate) fn long(ms: i64) -> String {
    let minutes = ms.max(0) / 60_000;
    let (one, many, n) = match minutes {
        0 => return t::TIME_MOMENT.t().to_string(),
        1..60 => (t::TIME_MINUTE, t::TIME_MINUTES, minutes),
        60..1440 => (t::TIME_HOUR, t::TIME_HOURS, minutes / 60),
        _ => (t::TIME_DAY, t::TIME_DAYS, minutes / 1440),
    };
    if n == 1 { one.t().to_string() } else { many.with(&[("n", &n)]) }
}

/// How much RAM the PC has, in GB, as it's sold.
fn ram_gb() -> u64 {
    static GB: std::sync::LazyLock<u64> = std::sync::LazyLock::new(|| {
        use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
        let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
        // What Windows can use is a little less than there is.
        if unsafe { GlobalMemoryStatusEx(&mut m) }.is_ok() { (m.ullTotalPhys as f64 / f64::from(1 << 30)).round() as u64 } else { 0 }
    });
    *GB
}

/// `id`, said of `item` at `now` (ms on the wall clock), with what's to be filled in.
fn filled(id: Id, item: Item, now: i64) -> String {
    let n = match item {
        _ if id == t::HURRY_3 => Some(Item::ALL.len() as i64 * SLOT_MS / 60_000),
        Item::MoreRam => Some(ram_gb() as i64),
        Item::For(Thing::LawnChair) => Some(crate::iss::skate::claims(now)),
        Item::For(Thing::Sign) => Some(crate::iss::skate::cleanest()),
        Item::Shirts => Some(crate::ph1::dates() as i64),
        Item::Reader => Some(since(When::Read).unwrap_or(0)),
        _ => crate::iss::tank_heard(&crate::iss::now()).map(|v| v.round() as i64),
    };
    // As the station's own display says a level it hasn't heard.
    let mut n = n.map_or_else(|| "??".to_string(), |n| n.to_string());
    let mut tier_now = "";
    if item == Item::Miles && id != t::HURRY_3 {
        let gone = miles(since(When::Miles).map_or(0, |at| now - at));
        (n, tier_now) = (grouped(gone), tier(gone).1.t());
    }
    let time = match item {
        Item::Hold => long(since(When::Hold).map_or(0, |at| now - at)),
        Item::Cooker => long(crate::cooker::on_for()),
        _ => String::new(),
    };
    id.with(&[("n", &n), ("time", &time), ("tier", &tier_now)])
}

// --- The tank's miles ----------------------------------------------------------------------------------------------------------------

/// How far the station's tank goes in `ms`: 17,100 miles in an hour.
pub(crate) fn miles(ms: i64) -> i64 {
    ms.max(0) * 171 / 36_000
}

/// The members' tiers: from how many miles, what each is called, and its color.
const TIERS: [(i64, Id, [u8; 3]); 4] = [(0, t::MILES_PALE, [0xf8, 0xf2, 0xc0]), (100_000, t::MILES_STRAW, [0xf0, 0xdc, 0x70]), (1_000_000, t::MILES_AMBER, [0xe0, 0xa0, 0x20]), (10_000_000, t::MILES_HONEY, [0xb0, 0x6a, 0x10])];

/// Which of them so many miles make: its place, its name and its color.
pub(crate) fn tier(miles: i64) -> (usize, Id, [u8; 3]) {
    let i = TIERS.iter().rposition(|(from, ..)| miles >= *from).unwrap_or(0);
    (i, TIERS[i].1, TIERS[i].2)
}

/// How many are yours, where they're being counted.
pub(crate) fn your_miles() -> Option<i64> {
    has(Item::Miles).then(|| since(When::Miles)).flatten().map(|at| miles(pms_screen::now_ms() as i64 - at))
}

/// The card that says you've come to tier `i`.
pub(crate) fn tier_card(i: usize) -> crate::notices::Notice {
    let (from, name, _) = TIERS[i.min(TIERS.len() - 1)];
    crate::notices::from_the_shop(crate::notices::MILES, t::MILES_TITLE.with(&[("tier", &name.t())]), t::MILES_TEXT.with(&[("n", &grouped(from))]))
}

/// A figure with its thousands marked: 28,796.
pub(crate) fn grouped(n: i64) -> String {
    let digits = n.max(0).to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// How many are on hold.
fn on_hold() -> i64 {
    i64::from(has(Item::Hold))
}

/// What the Media Pimper's title bar says is on (crate::feed's `about`).
pub(crate) fn about(m: Moment) -> String {
    crate::feed::about(&t::CLIP.with(&[("what", &m.item.pitch().name.t())]))
}

#[cfg(test)]
mod tests;
