//! The ticker, along the bottom, as 2000s business news had it, only STUPIDLY FAST: whole pixels a frame at 60 frames a second,
//! so that it never stutters. One band on a small set (a gold rule, then white with black symbols, as the business channels had
//! it); two on one that's 72 or more of the letters' dots tall, the upper white and faster, the lower navy and slower, as the
//! real thing was. Its entries' letters are wider than the package's, to be read going by: on a set, the TVs' letters a dot
//! wider; on a feed, a bold of its normal width (draw.rs's `Role::Tape`).
//!
//! The entries are drawn once a loop of the show onto a strip, the lap, which a frame only copies from (and a smeared copy of it,
//! for when it revs). Where the strip is comes from the clock alone, the loop's 60ths of a second, so it's the same at any frame
//! rate (at 30 a second, two steps at a time; where pictures go through Explorer, 20, three) and on every set. Every twenty
//! seconds or so it revs to three times its speed, smeared, TURBO on its rule; brakes, with a jolt; and stops dead for 400 ms on
//! one of the day's big movers (whichever's nearest), which pops out at twice the size with a glint. The biggest has a FoxTrax
//! comet all the way round: a glow, and a red tail when it's moved more than 5%. A halted stock says HALTED where its change
//! would be; Max's calls ride in orange, said a different way each time; and the headlines (calls.rs) go by in yellow, in a navy
//! box in the one band between the stocks, and in the lower band where there are two.
//!
//! The feed's ticker (feed.rs) is the set's, in step with it (`follow`): the same entries, going by, revving, braking and stopping
//! at the same frames, with what's in the middle of the set's in the middle of the feed's. Its letters are drawn for its size, so
//! its lap is laid out a whole number of times as long as the set's, each entry in the middle of where the set's is; and it goes
//! that many of its pixels for each of the set's, as evenly as the set's does. Its words go by inside the feed's title safe area,
//! fading out at its sides, and its band goes on out to the edges.

use super::draw::{Img, Rgb, Role, Sprite, mix, role, text, width};
use super::market::{Quote, Snapshot, Way, change_text, price_text};
use super::mograph::{comet, glint};

pub(super) const NAVY: Rgb = [12, 26, 78];
pub(super) const NAVY_TOP: Rgb = [28, 52, 128];
pub(super) const GOLD: Rgb = [232, 182, 40];
pub(super) const ORANGE: Rgb = [242, 92, 24];
const LIGHT: Rgb = [236, 238, 243];
const LIGHT_TOP: Rgb = [255, 255, 255];
const INK: Rgb = [8, 12, 30];
/// The headlines' yellow.
const YELLOW: Rgb = [255, 226, 90];
/// The green of a stock that's up, on the ticker's dark band: BAD MONEY's money green.
pub(super) const UP: Rgb = [40, 230, 80];

/// A band's colors: its body, its top row, the symbol, the price, up, down, unchanged, the dot between entries; and the box a
/// headline's yellow goes in on it, if it needs one to be read.
struct Colors {
    body: Rgb,
    top: Rgb,
    sym: Rgb,
    price: Rgb,
    up: Rgb,
    down: Rgb,
    unch: Rgb,
    dot: Rgb,
    headline: Option<Rgb>,
}

/// The main band, white with black letters, as the business channels of the 2000s had it, its ups and downs a dark green and a
/// dark red that read on it; and the lower one, where there are two, navy, its symbols white and its ups and downs bright.
const LIGHT_BAND: Colors = Colors { body: LIGHT, top: LIGHT_TOP, sym: INK, price: [30, 34, 48], up: [0, 122, 40], down: [196, 0, 0], unch: [96, 100, 112], dot: NAVY_TOP, headline: Some(NAVY) };
const DARK_BAND: Colors = Colors { body: NAVY, top: NAVY_TOP, sym: [255, 255, 255], price: [200, 210, 230], up: UP, down: [255, 70, 60], unch: [160, 166, 180], dot: GOLD, headline: None };

/// What the strip says.
pub(super) enum Item {
    /// A stock or an index; and the size of the last trade in front of its price, now and then, as a block trade was shown.
    Quote(Quote, Option<&'static str>),
    /// Max's call, in orange.
    Call(String),
    /// A headline, in yellow.
    Headline(String),
}

/// A lap of the ticker, drawn: the band's rows, the lap's width, and where the stocks it may stop on are in it (each one's left,
/// and its width), in the order they were asked for.
struct Strip {
    plain: Img,
    smeared: Img,
    stops: Vec<(i32, i32)>,
}

/// Where an entry goes in a lap: its left, the room its words are in the middle of, and where its gold dot is after it.
#[derive(Clone, Copy)]
struct Slot {
    left: i32,
    room: i32,
    dot: i32,
}

/// Where each of `items` goes in a lap at `d` pixels a dot, one after another; and how long the lap is. Each entry's share is a
/// whole number of the band's steps (two dots: it goes two a frame), so that it starts where the band's middle is at some frame,
/// on a set and on its feed alike, however wide the letters make it.
fn slots(items: &[Item], c: &Colors, d: i32) -> (Vec<Slot>, i32) {
    let mut x = 0;
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let w = item_width(item, c, d);
        let w = w + (2 * d - w.rem_euclid(2 * d)) % (2 * d);
        out.push(Slot { left: x, room: w - GAP * d, dot: x + w - GAP * d / 2 - d / 2 });
        x += w;
    }
    (out, x.max(1))
}

/// The sizes of the last trade the block-trade gag shows.
const BLOCKS: [&str; 4] = ["69K@", "420@", "1.3K@", "6.9K@"];

/// The main band's lap: the indexes' leader, every stock, a block trade now and then, and Max's calls among them; and with
/// `headlines` (where there's no lower band for them), one every nine stocks.
pub(super) fn main_items(snap: &Snapshot, calls: &[(usize, bool)], seed: u32, headlines: bool) -> Vec<Item> {
    let mut out = vec![Item::Quote(snap.indices[0], None)];
    let news = if headlines { super::calls::headlines(snap, seed) } else { Vec::new() };
    let mut said = 0;
    for (i, q) in snap.quotes.iter().enumerate() {
        if i % 9 == 4
            && let Some(h) = news.get(i / 9)
        {
            out.push(Item::Headline(h.clone()));
        }
        let block = (!q.halted && super::market::hash2(seed, i as u32).is_multiple_of(4)).then(|| BLOCKS[(super::market::hash2(seed ^ 1, i as u32) % 4) as usize]);
        out.push(Item::Quote(*q, block));
        if let Some((stock, buy)) = calls.iter().find(|(s, _)| *s == i) {
            out.push(Item::Call(super::calls::tick_call(snap.quotes[*stock].sym, *buy, seed, said)));
            said += 1;
        }
    }
    out
}

/// The lower band's lap: the stocks the other way round, the other indexes, and the headlines between, one every five.
pub(super) fn lower_items(snap: &Snapshot, seed: u32) -> Vec<Item> {
    let news = super::calls::headlines(snap, seed);
    let mut out = Vec::new();
    for (i, q) in snap.quotes.iter().rev().enumerate() {
        if i % 5 == 0 {
            out.push(Item::Headline(news[i / 5 % news.len().max(1)].clone()));
        }
        out.push(Item::Quote(*q, None));
    }
    out.extend(snap.indices[1..].iter().map(|q| Item::Quote(*q, None)));
    out
}

/// How each piece of an item is written: (its text, its color, a gap after it in dots).
fn pieces(item: &Item, c: &Colors) -> Vec<(String, Rgb, i32)> {
    match item {
        Item::Quote(q, block) => {
            let (way, color) = match q.way() {
                _ if q.halted => (crate::lang::money::HALTED.t().to_string(), ORANGE),
                Way::Up => (format!("▲{}", change_text(q.change)), c.up),
                Way::Down => (format!("▼{}", change_text(q.change)), c.down),
                Way::Unch => (crate::lang::money::UNCH.t().to_string(), c.unch),
            };
            let price = if q.price >= 1000.0 { super::market::index_level(q.price) } else { price_text(q.price) };
            vec![(q.sym.to_string(), c.sym, 4), (format!("{}{price}", block.unwrap_or("")), c.price, 2), (way, color, 0)]
        }
        Item::Call(said) => vec![(said.clone(), [255, 255, 255], 0)],
        Item::Headline(said) => vec![(said.clone(), YELLOW, 0)],
    }
}

/// The box an item's words go in on a band, if they go in one: a call's orange; a headline's, on a band its yellow won't read on.
fn boxed(item: &Item, c: &Colors) -> Option<Rgb> {
    match item {
        Item::Call(_) => Some(ORANGE),
        Item::Headline(_) => c.headline,
        Item::Quote(..) => None,
    }
}

/// The gap after an item, with the gold dot in its middle, in dots.
const GAP: i32 = 9;

fn item_width(item: &Item, c: &Colors, d: i32) -> i32 {
    let _tape = role(Role::Tape);
    let pad = if boxed(item, c).is_some() { 2 * d } else { 0 };
    pieces(item, c).iter().map(|(t, _, gap)| width(t, d) + (gap + 1) * d).sum::<i32>() - d + pad + GAP * d
}

/// Draws a lap of `items` on a band `d` pixels a dot, at least `least` wide (it's gone round again until it is), the item at
/// `mover` (if it's there) with its comet; and says where the items at `stops` are.
fn strip(items: &[Item], c: &Colors, d: i32, least: i32, mover: Option<(usize, bool)>, stops: &[usize]) -> Strip {
    let (at, one) = slots(items, c, d);
    let laps = ((least + one - 1) / one).max(1);
    lay_strip(items, c, d, &at, one, laps, mover, stops)
}

/// Draws `laps` laps of `items`, each `one` long, on a band `d` pixels a dot, each in its slot (`at`); the item at `mover` with
/// its comet; and says where the items at `stops` are.
#[allow(clippy::too_many_arguments)]
fn lay_strip(items: &[Item], c: &Colors, d: i32, at: &[Slot], one: i32, laps: i32, mover: Option<(usize, bool)>, stops: &[usize]) -> Strip {
    let _tape = role(Role::Tape);
    let long = (one * laps.max(1)) as usize;
    let tall = (7 * d) as usize;
    let mut plain = Img::new(long, tall);
    plain.rect(0, 0, long as i32, d, c.top);
    plain.rect(0, d, long as i32, tall as i32 - d, c.body);
    let mut smeared = plain.clone();
    let mut found: Vec<Option<(i32, i32)>> = vec![None; stops.len()];
    for lap in 0..laps.max(1) {
        for (n, item) in items.iter().enumerate() {
            let slot = at[n];
            let body = item_width(item, c, d) - GAP * d;
            let x = lap * one + slot.left + (slot.room - body) / 2;
            if let Some(fill) = boxed(item, c) {
                for img in [&mut plain, &mut smeared] {
                    img.rect(x, d, body, 6 * d, fill);
                }
            }
            if let Some((_, tail)) = mover.filter(|(at, _)| *at == n) {
                comet(&mut plain, x, d, body, 5 * d, tail, d);
                // On the white band its glow is the FoxTrax blue laid over it, as light added to white would be lost.
                if c.body == LIGHT {
                    for yy in 0..7 * d {
                        for xx in x - 2 * d..x + body + 2 * d {
                            if !(x..x + body).contains(&xx) || !(d..6 * d).contains(&yy) {
                                plain.mix(xx, yy, [40, 110, 240], 0.55);
                            }
                        }
                    }
                }
            }
            if let Some(k) = stops.iter().position(|s| *s == n)
                && found[k].is_none()
            {
                found[k] = Some((x, body));
            }
            let mut px = x + if boxed(item, c).is_some() { d } else { 0 };
            for (said, color, gap) in pieces(item, c) {
                // Smeared: each dot again one and two dots behind it, darker.
                text(&mut smeared, &said, px + 2 * d, d, d, mix(c.body, color, 0.35));
                text(&mut smeared, &said, px + d, d, d, mix(c.body, color, 0.6));
                text(&mut smeared, &said, px, d, d, color);
                text(&mut plain, &said, px, d, d, color);
                px += width(&said, d) + (gap + 1) * d;
            }
            let dot = lap * one + slot.dot;
            for img in [&mut plain, &mut smeared] {
                img.rect(dot, 3 * d, d, d, c.dot);
            }
        }
    }
    Strip { plain, smeared, stops: found.into_iter().flatten().collect() }
}

/// What the main band is doing at a frame.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Phase {
    Cruise,
    Rev,
    Brake,
    /// Stopped on the mover, so long (in frames) into the stop.
    Stop(i32),
    Resume,
}

/// Its steps, in dots a frame: the rev, the brake, how long it stops, and the way off again. (Cruising, it's two.)
const REV: [i32; 54] = {
    let mut steps = [6; 54];
    let ramp = [3, 3, 4, 4, 5, 5];
    let mut i = 0;
    while i < ramp.len() {
        steps[i] = ramp[i];
        i += 1;
    }
    steps
};
const BRAKE: [i32; 11] = [6, 5, 5, 4, 4, 3, 3, 2, 2, 1, 1];
const STOP: i32 = 24;
const RESUME: [i32; 4] = [1, 1, 1, 1];
/// The cruise before the first rev, and before each one after, at the least, in frames.
const FIRST_CRUISE: i64 = 300;
const CRUISE: i64 = 840;
/// How fast the fine print goes, in dots a frame: faster still.
const FINE_SPEED: i64 = 3;
/// How long the screen jolts as it brakes, in ms.
pub(super) const JOLT: i64 = 150;

/// The ticker for a loop of the show, at a size.
pub(super) struct Ticker {
    d: i32,
    w: i32,
    two: bool,
    main: Strip,
    lower: Option<Strip>,
    fine: Sprite,
    /// From the frame it starts: where the main band is, and what it's doing, for each frame of the loop after that; and each
    /// stop's first frame, with which of the stops it's on.
    start: i64,
    at: Vec<i32>,
    phase: Vec<Phase>,
    stopped_on: Vec<(usize, usize)>,
    /// The stops' quotes, for their pops, the main band's color behind them, and the TURBO tag.
    pops: Vec<Sprite>,
    body: Rgb,
    turbo: Sprite,
    /// How the lower band and the fine print go by: the lower band's place at the start and its pixels a frame; the fine
    /// print's pixels a frame.
    lower_from: i64,
    lower_step: i64,
    fine_step: f64,
    /// Where its words go by, across, fading out at either side: the whole width on a set, the title safe area's on a feed.
    words: (i32, i32),
    /// Where each entry goes in a lap of the main band, and of the lower one, as it was laid out (by the TVs' letters on a set),
    /// and how long a lap is: for a feed to follow it, and to say what's in the middle of the screen.
    lap: Vec<Slot>,
    one: i32,
    lower_lap: Vec<Slot>,
    lower_one: i32,
}

/// How many of the day's movers the ticker may stop on.
const STOPS: usize = 12;

impl Ticker {
    /// `w` wide, `d` pixels a dot, two bands or one; starting at frame `start` of a loop `frames` long.
    #[allow(clippy::too_many_arguments)]
    pub fn new(snap: &Snapshot, calls: &[(usize, bool)], seed: u32, w: i32, d: i32, two: bool, start: i64, frames: i64) -> Ticker {
        let band = &LIGHT_BAND;
        let items = main_items(snap, calls, seed, !two);
        let (lap, one) = slots(&items, band, d);
        let (lower_lap, lower_one) = if two { slots(&lower_items(snap, seed), &DARK_BAND, d) } else { (Vec::new(), 1) };
        // Where each stock is in the items: past the index in front, the calls and the headlines before it.
        let item = |i: usize| items.iter().position(|it| matches!(it, Item::Quote(q, _) if q.sym == snap.quotes[i].sym)).unwrap_or(0);
        // It stops on the big movers, the biggest first; and, should they all be bunched up in one stretch of the lap, on
        // whatever's nearest.
        let movers = snap.movers();
        let moved = snap.quotes[movers[0]];
        let stops: Vec<usize> = movers.iter().map(|i| item(*i)).collect();
        let main = strip(&items, band, d, 2 * w, Some((item(movers[0]), moved.pct().abs() > 5.0)), &stops);
        let lower = two.then(|| strip(&lower_items(snap, seed), &DARK_BAND, d, 2 * w, None, &[]));
        let fine = Sprite::plain(crate::lang::money::FINE_PRINT.t(), d, [255, 255, 255], [90, 10, 14]);
        let pops = movers.iter().map(|i| pop(&snap.quotes[*i], d)).collect();
        let turbo = Sprite::plain(crate::lang::money::TURBO.t(), d, [255, 255, 255], [200, 16, 16]);
        let (at, phase, stopped_on) = run(main.plain.w as i64, &main.stops, w, d, start, frames);
        let fine_step = (FINE_SPEED * i64::from(d)) as f64;
        Ticker { d, w, two, main, lower, fine, start, at, phase, stopped_on, pops, body: band.body, turbo, lower_from: 0, lower_step: i64::from(d), fine_step, words: (0, w), lap, one, lower_lap, lower_one }
    }

    /// The feed's ticker, `w` wide, `d` pixels a dot of its letters (drawn for its size), its words going by between `words`
    /// (left, right): in step with `set`, the ticker on the set it's for, which was made from the same `snap`, `calls` and
    /// `seed`. Each of its entries is where the set's is, `k` times as far along, `k` whole and as small as has every entry's
    /// words fit; what's in the middle of the set's is in the middle of this one; and at every frame it's where the set's is,
    /// doing what the set's is.
    pub fn follow(set: &Ticker, snap: &Snapshot, calls: &[(usize, bool)], seed: u32, w: i32, d: i32, words: (i32, i32)) -> Ticker {
        let band = &LIGHT_BAND;
        let items = main_items(snap, calls, seed, !set.two);
        // Where the set has its entries, as it laid them out.
        let (set_slots, one) = (&set.lap[..], set.one);
        let under = set.lower.as_ref().map(|l| (l.plain.w as i32 / set.lower_one, lower_items(snap, seed), &set.lower_lap[..], set.lower_one));
        // Room for its words and a gold dot, at least, with a little room either side of it, in each entry's share of the lap, in
        // both bands.
        let least = |items: &[Item], c: &Colors, s: &[Slot]| items.iter().zip(s).map(|(it, s)| (item_width(it, c, d) - GAP * d + 4 * d + s.room + GAP * set.d - 1) / (s.room + GAP * set.d)).max().unwrap_or(1);
        let k = least(&items, band, set_slots).max(under.as_ref().map_or(1, |(_, items, s, _)| least(items, &DARK_BAND, s))).max(1);
        let scaled = |s: &[Slot]| s.iter().map(|s| Slot { left: k * s.left, room: k * s.room, dot: k * s.dot + (k * set.d - d) / 2 }).collect::<Vec<_>>();
        let laps = set.main.plain.w as i32 / one;
        let movers = snap.movers();
        let item = |i: usize| items.iter().position(|it| matches!(it, Item::Quote(q, _) if q.sym == snap.quotes[i].sym)).unwrap_or(0);
        let stops: Vec<usize> = movers.iter().map(|i| item(*i)).collect();
        let main = lay_strip(&items, band, d, &scaled(set_slots), k * one, laps, Some((item(movers[0]), snap.quotes[movers[0]].pct().abs() > 5.0)), &stops);
        let lower = under.as_ref().map(|(laps, items, s, one)| lay_strip(items, &DARK_BAND, d, &scaled(s), k * one, *laps, None, &[]));
        // The middle of the set's screen, `k` times as far along, is the middle of this one.
        let off = i64::from(k * set.w - w) / 2;
        let long = main.plain.w as i64;
        let at = set.at.iter().map(|a| (i64::from(k) * i64::from(*a) + off).rem_euclid(long.max(1)) as i32).collect();
        let fine = Sprite::plain(crate::lang::money::FINE_PRINT.t(), d, [255, 255, 255], [90, 10, 14]);
        // The fine print comes in at the right as the set's does, and is gone at the left when the set's is.
        let fine_step = f64::from(w + fine.w) / set.fine_frames() as f64;
        let pops = movers.iter().map(|i| pop(&snap.quotes[*i], d)).collect();
        let turbo = Sprite::plain(crate::lang::money::TURBO.t(), d, [255, 255, 255], [200, 16, 16]);
        Ticker {
            d,
            w,
            two: set.two,
            main,
            lower,
            fine,
            start: set.start,
            at,
            phase: set.phase.clone(),
            stopped_on: set.stopped_on.clone(),
            pops,
            body: band.body,
            turbo,
            lower_from: off,
            lower_step: i64::from(k * set.d),
            fine_step,
            words,
            lap: scaled(set_slots),
            one: k * one,
            lower_lap: scaled(&set.lower_lap),
            lower_one: k * set.lower_one,
        }
    }

    /// Which entry of the main band is in the middle of the screen at `frame`, and how far into its share of the lap.
    #[cfg(test)]
    pub fn middle(&self, frame: i64) -> (usize, i32) {
        let pos = (self.at(frame) + i64::from(self.w / 2)).rem_euclid(i64::from(self.one.max(1))) as i32;
        let i = self.lap.iter().rposition(|s| s.left <= pos).unwrap_or(0);
        (i, pos - self.lap[i].left)
    }

    /// How long an entry's share of the lap is.
    #[cfg(test)]
    pub fn share(&self, i: usize) -> i32 {
        self.lap.get(i + 1).map_or(self.one, |s| s.left) - self.lap[i].left
    }

    /// Which of the stops the ticker's on, or last was, at `frame`.
    fn stop_at(&self, frame: i64) -> Option<usize> {
        let i = self.index(frame);
        self.stopped_on.iter().rev().find(|(from, _)| *from <= i).map(|(_, k)| *k)
    }

    /// Which of the loop's frames from the start `frame` is, for the tables: the first before it, the last after.
    fn index(&self, frame: i64) -> usize {
        (frame - self.start).min(self.at.len() as i64 - 1).max(0) as usize
    }

    pub fn phase(&self, frame: i64) -> Phase {
        self.phase.get(self.index(frame)).copied().unwrap_or(Phase::Cruise)
    }

    pub(super) fn at(&self, frame: i64) -> i64 {
        self.at.get(self.index(frame)).copied().map_or(0, i64::from)
    }

    /// How far the screen's jolted at `frame`, as it brakes: (0, 0) the rest of the time.
    pub fn jolt(&self, frame: i64, seed: u32) -> (i32, i32) {
        // The jolt starts the frame it stops.
        match self.phase(frame) {
            Phase::Stop(n) => super::mograph::shake((f64::from(n) * 1000.0 / 60.0) as i64, 2 * self.d, JOLT, seed),
            _ => (0, 0),
        }
    }

    /// Draws it with its top at `y`, at `frame` of the loop; the fine print going by, from `fine` (a frame), if it's that time.
    pub fn draw(&self, img: &mut Img, y: i32, frame: i64, fine: Option<i64>) {
        let d = self.d;
        let phase = self.phase(frame);
        let rule = match phase {
            Phase::Rev if frame % 6 < 3 => [255, 255, 255],
            _ => GOLD,
        };
        img.rect(0, y, self.w, d, rule);
        let fast = phase == Phase::Rev;
        let main = if fast { &self.main.smeared } else { &self.main.plain };
        blit(img, main, self.at(frame), y + d);
        if let Some(lower) = &self.lower {
            blit(img, &lower.plain, self.lower_from + (frame - self.start).max(0) * self.lower_step, y + 8 * d);
        }
        // The fine print, on its own band, right over the entries as it goes by.
        if let Some(from) = fine {
            let x = (f64::from(self.w) - (frame - from) as f64 * self.fine_step).round() as i64;
            if x < i64::from(self.w) && x + i64::from(self.fine.w) > 0 {
                let row = if self.two { y + 8 * d } else { y + d };
                img.rect(x as i32, row, self.fine.w, 7 * d, [90, 10, 14]);
                self.fine.draw(img, x as i32, row + d - (d / 2).max(1));
            }
        }
        // Inside a feed's safe area: what's outside it at either side fades into the band.
        if self.words != (0, self.w) {
            self.fade(img, y, if self.two { 15 * d } else { 8 * d });
        }
        if fast {
            let x = self.words.1 - self.turbo.w - d;
            self.turbo.draw(img, x, y + d + d / 2);
            img.rect(x - d, y + d, d, 7 * d, [200, 16, 16]);
        }
        // Stopped: the mover pops up out of its band, twice the size, with a glint across it.
        if let (Phase::Stop(n), Some(k)) = (phase, self.stop_at(frame))
            && let (Some((left, wide)), Some(pop)) = (self.main.stops.get(k).copied(), self.pops.get(k))
        {
            let screen = (i64::from(left) - self.at(frame)).rem_euclid(self.main.plain.w as i64) as i32;
            img.rect(screen, y + d, wide, 7 * d, self.body);
            let cx = (screen + wide / 2).clamp(0, self.w);
            let px = (cx - pop.w / 2).clamp(0, (self.w - pop.w).max(0));
            let py = y + 8 * d - pop.h;
            pop.draw(img, px, py);
            glint(img, pop, px, py, n as f32 / STOP as f32);
        }
    }

    /// How long the fine print takes to go by, in frames.
    pub fn fine_frames(&self) -> i64 {
        (i64::from(self.w) + i64::from(self.fine.w)) / (FINE_SPEED * i64::from(self.d)) + 1
    }

    /// The words outside the feed's safe area, `tall` rows from `y`, faded into the band they're on: gone at the edges, and
    /// wholly there from a little inside the safe area's sides. The bands themselves go on to the edges as they are.
    fn fade(&self, img: &mut Img, y: i32, tall: i32) {
        let (left, right) = self.words;
        let d = self.d;
        let reach = (3 * d).max(1);
        let main = &LIGHT_BAND;
        for row in y + d..(y + tall).min(img.h as i32) {
            // The band's own color at this row: its top row's, or its body's, the upper band's or the lower's.
            let r = row - y;
            let band = match r {
                _ if r < 2 * d => main.top,
                _ if r < 8 * d => main.body,
                _ if r < 9 * d => DARK_BAND.top,
                _ => DARK_BAND.body,
            };
            // Wholly the band outside the safe area, and the words coming up out of it over `reach` inside.
            let k = |inside: i32| 1.0 - (inside as f32 / reach as f32).clamp(0.0, 1.0);
            for x in 0..(left + reach).min(self.w) {
                img.mix(x, row, band, k(x - left));
            }
            for x in (right - reach).max(0)..self.w {
                img.mix(x, row, band, k(right - 1 - x));
            }
        }
    }
}

/// The mover, popped out at twice the size: its symbol, and its arrow in green or red.
fn pop(q: &Quote, d: i32) -> Sprite {
    let sym = Sprite::plain(q.sym, 2 * d, [255, 255, 255], INK);
    let (arrow, color) = match q.way() {
        Way::Up => ("▲", DARK_BAND.up),
        Way::Down => ("▼", DARK_BAND.down),
        Way::Unch => ("", DARK_BAND.unch),
    };
    let arrow = Sprite::plain(arrow, 2 * d, color, INK);
    let gap = 2 * d;
    let mut both = Sprite::new(sym.w + gap + arrow.w, sym.h.max(arrow.h));
    both.over(&sym, 0, 0);
    both.over(&arrow, sym.w + gap, 0);
    both
}

/// Copies a band from `strip`, `at` pixels along it (round and round), to the rows from `y`.
fn blit(img: &mut Img, strip: &Img, at: i64, y: i32) {
    if strip.w == 0 || img.w == 0 {
        return;
    }
    let long = strip.w as i64;
    for row in 0..strip.h as i32 {
        let to = y + row;
        if to < 0 || to >= img.h as i32 {
            continue;
        }
        let mut x = 0usize;
        let mut from = at.rem_euclid(long) as usize;
        while x < img.w {
            let n = (strip.w - from).min(img.w - x);
            let (s, t) = ((row as usize * strip.w + from) * 4, (to as usize * img.w + x) * 4);
            img.px[t..t + n * 4].copy_from_slice(&strip.px[s..s + n * 4]);
            x += n;
            from = 0;
        }
    }
}

/// Where the main band is at each frame from `start` to `frames`, and what it's doing: cruising; and each time it's cruised long
/// enough, revving, braking and stopping with a mover (of `stops`, in a lap `long` wide: the first `STOPS` the big ones, then
/// the rest, for when those are too far) in the middle of a screen `w` wide; and each stop's first frame, and which it's on.
fn run(long: i64, stops: &[(i32, i32)], w: i32, d: i32, start: i64, frames: i64) -> (Vec<i32>, Vec<Phase>, Vec<(usize, usize)>) {
    let n = (frames - start).max(0) as usize;
    let (mut at, mut phase, mut on) = (Vec::with_capacity(n), Vec::with_capacity(n), Vec::new());
    let d64 = i64::from(d);
    let before_stop: i64 = (REV.iter().sum::<i32>() + BRAKE.iter().sum::<i32>()) as i64 * d64;
    let mut pos: i64 = 0;
    let mut first = true;
    // The last few it stopped on: not again so soon, so that it goes round the movers.
    let mut recent: Vec<usize> = Vec::new();
    while at.len() < n {
        let least = if first { FIRST_CRUISE } else { CRUISE };
        first = false;
        // Cruise long enough that the stop leaves a mover in the middle: whichever of the big ones comes first (and wasn't one
        // of the last few), unless that's more than ten seconds on, when it's whatever's nearest.
        let extra = |(left, wide): (i32, i32)| (i64::from(left) - i64::from((w - wide) / 2) - pos - 2 * d64 * least - before_stop).rem_euclid(long.max(1)) / (2 * d64);
        let best = |to: usize| (0..to.min(stops.len())).filter(|k| !recent.contains(k)).min_by_key(|k| extra(stops[*k]));
        let pick = best(STOPS).filter(|k| extra(stops[*k]) <= 600).or_else(|| best(stops.len()));
        let cruise = least + pick.map_or(0, |k| extra(stops[k]));
        if let Some(k) = pick {
            on.push((at.len() + cruise as usize + REV.len() + BRAKE.len(), k));
            recent.push(k);
            if recent.len() > 3 {
                recent.remove(0);
            }
        }
        let mut steps: Vec<(i32, Phase)> = Vec::new();
        steps.extend(std::iter::repeat_n((2, Phase::Cruise), cruise as usize));
        steps.extend(REV.iter().map(|s| (*s, Phase::Rev)));
        steps.extend(BRAKE.iter().map(|s| (*s, Phase::Brake)));
        steps.extend((0..STOP).map(|i| (0, Phase::Stop(i))));
        steps.extend(RESUME.iter().map(|s| (*s, Phase::Resume)));
        for (step, what) in steps {
            if at.len() >= n {
                break;
            }
            at.push((pos % long.max(1)) as i32);
            phase.push(what);
            pos += i64::from(step) * d64;
        }
    }
    (at, phase, on)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snap() -> Snapshot {
        super::super::market::snapshot(1_764_340_200_000)
    }

    #[test]
    fn it_cruises_at_two_pixels_a_frame_and_stops_with_the_mover_in_the_middle() {
        let s = snap();
        let t = Ticker::new(&s, &[(3, false)], 7, 64, 1, false, 480, 12_000);
        let long = t.main.plain.w as i64;
        let step = |f: i64| (t.at(f + 1) - t.at(f)).rem_euclid(long);
        assert_eq!(step(500), 2, "stupidly fast");
        let stops: Vec<i64> = (480..11_999).filter(|f| t.phase(*f) == Phase::Stop(0)).collect();
        assert!((7..=14).contains(&stops.len()), "every twenty seconds or so: {}", stops.len());
        for w in stops.windows(2) {
            assert!((14 * 60..30 * 60).contains(&(w[1] - w[0])), "{}", w[1] - w[0]);
        }
        let mut on = std::collections::HashSet::new();
        for f in &stops {
            let k = t.stop_at(*f).expect("stopped on something");
            on.insert(k);
            let (left, wide) = t.main.stops[k];
            let x = i64::from(left) - t.at(*f).rem_euclid(long);
            // Round the lap: one wider than the screen starts left of it.
            let off = (x - i64::from((64 - wide) / 2)).rem_euclid(long);
            assert!(off <= 1 || off >= long - 1, "the mover at {x}, {wide} wide");
            assert_eq!(step(*f), 0, "stopped dead");
        }
        assert!(on.len() >= 3, "on more than one mover: {on:?}");
        assert!((480..11_999).any(|f| step(f) == 6), "and it revs");
    }

    #[test]
    fn it_draws_one_band_or_two_and_moves_every_frame() {
        let s = snap();
        let mut a = Img::new(64, 48);
        let one = Ticker::new(&s, &[], 7, 64, 1, false, 480, 9720);
        assert_eq!(one.main.stops.len(), s.quotes.len(), "every stock's somewhere on the lap");
        one.draw(&mut a, 40, 1000, None);
        assert_eq!(a.get(0, 40), GOLD);
        assert_eq!(a.get(0, 41), LIGHT_TOP);
        let before = a.px.clone();
        one.draw(&mut a, 40, 1001, None);
        assert_ne!(before, a.px);
        let mut b = Img::new(96, 72);
        let two = Ticker::new(&s, &[], 7, 96, 1, true, 480, 9720);
        two.draw(&mut b, 57, 1000, Some(990));
        assert_eq!(b.get(0, 58), LIGHT_TOP);
    }

    #[test]
    fn its_letters_on_a_set_are_the_tvs_a_dot_wider_and_its_band_white() {
        // O, three dots across in the TVs' letters, is four: its middle column twice.
        let row = |y: i32| super::super::draw::wide_dots("O").into_iter().filter(|(_, ry)| *ry == y).map(|(x, _)| x).collect::<Vec<_>>();
        assert_eq!((row(0), row(1)), (vec![1, 2], vec![0, 3]));
        {
            let _tape = role(Role::Tape);
            assert_eq!((width("MOON", 1), width("MOON", 2)), (19, 38), "four dots a letter and one between");
        }
        assert_eq!(width("MOON", 1), 15, "only the ticker's");
        // Its entries in black on white; a headline's yellow in a navy box, as a call's white is in an orange one.
        let s = snap();
        let t = Ticker::new(&s, &[], 7, 64, 1, false, 480, 9720);
        // (Now and then a headline's box fills the screen.)
        let (mut white, mut inked) = (0, 0);
        for frame in (1000..1600).step_by(40) {
            let mut img = Img::new(64, 48);
            t.draw(&mut img, 40, frame, None);
            white += usize::from((0..64).filter(|x| img.get(*x, 47) == LIGHT).count() > 32);
            inked += usize::from((42..47).any(|y| (0..64).any(|x| img.get(x, y) == INK)));
        }
        assert!(white > 10 && inked > 10, "white under black letters: {white}, {inked} of 15");
        assert_eq!(boxed(&Item::Headline("BUY".into()), &LIGHT_BAND), Some(NAVY));
        assert_eq!(boxed(&Item::Headline("BUY".into()), &DARK_BAND), None);
    }

    /// The ticker's previews, for looking at, as raw RGB in `PMS_TICKER_PREVIEW` (a folder): the set (`PMS_TICKER_SET`, 64x48
    /// unless it says) and its feed (and the feed through the signal, `raster-`) at a moment of each kind the ticker's next to:
    /// the rant's headline bar, a caller's lower third, a stop on a mover, a rev, the break's frame; and the feed going by a frame
    /// at a time for a tenth of a second (`run-`), cruising. Nothing without the folder.
    #[test]
    #[ignore = "writes pictures, for looking at"]
    fn previews() {
        use super::super::show::{self, Episode, Seg};
        use super::super::{Feeder, LOOP_TICKS, Money, TICKER_FROM, tick_ms};
        use crate::tv::Canvas;
        let Some(dir) = std::env::var_os("PMS_TICKER_PREVIEW").map(std::path::PathBuf::from) else { return };
        let (w, h) = std::env::var("PMS_TICKER_SET").ok().and_then(|s| s.split_once('x').and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?)))).unwrap_or((64, 48));
        const NOON: u64 = 1_764_349_200_000;
        let base = NOON.div_ceil(show::LOOP_MS as u64) * show::LOOP_MS as u64;
        let n = (base / show::LOOP_MS as u64) as i64;
        let ep = Episode::new(n);
        let set = super::super::package::Lay::new(w, h);
        let t = Ticker::new(&ep.snap, &ep.ticker_calls(), ep.seed, set.w, set.u, set.two, TICKER_FROM, LOOP_TICKS);
        // Frames of the loop: the first stop on a mover after the rant's first minute, the middle of a rev, cruising.
        let from = show::starts(Seg::Rant) * 60 / 1000 + 600;
        let stop = (from..LOOP_TICKS).find(|f| t.phase(*f) == Phase::Stop(8)).unwrap_or(from);
        let rev = (from..LOOP_TICKS).find(|f| t.phase(*f) == Phase::Rev && t.phase(f - 20) == Phase::Rev).unwrap_or(from);
        let cruise = (from..LOOP_TICKS).find(|f| (0..12).all(|k| t.phase(f + k) == Phase::Cruise)).unwrap_or(from);
        let at_ms = |ms: i64| ms * 60 / 1000;
        let shots: Vec<(String, i64)> = vec![
            ("headline".into(), at_ms(show::starts(Seg::Rant) + 15_000)),
            ("lower-third".into(), at_ms(show::starts(Seg::Fright) + 4500)),
            ("stop".into(), stop),
            ("rev".into(), rev),
            ("break".into(), at_ms(show::starts(Seg::Break(0)) + super::super::breaks::IN + 2500)),
        ];
        let rgb = |px: &[u8]| px.chunks(4).flat_map(|p| [p[2], p[1], p[0]]).collect::<Vec<u8>>();
        let mut m = Money { straight: true, ..Money::default() };
        let mut feeder = Feeder::new(crate::feed::SCREEN_W, crate::feed::SCREEN_H);
        let mut signal = crate::feed::signal::Signal::new();
        let mut px = vec![0u8; w * h * 4];
        let mut shoot = |f: i64, name: &str, raster: bool| {
            // From a little before, as a set would come to it.
            for back in [6, 3, 1, 0] {
                m.frame(base + tick_ms(f - back) as u64, &mut Canvas { w, h, px: &mut px }, false);
                if let Some(mo) = m.moment() {
                    feeder.draw(mo);
                }
            }
            std::fs::write(dir.join(format!("set-{name}.rgb")), rgb(&px)).unwrap();
            std::fs::write(dir.join(format!("feed-{name}.rgb")), rgb(feeder.pixels())).unwrap();
            if raster {
                signal.encode(feeder.pixels(), &[crate::feed::Rect::new(0, 0, crate::feed::SCREEN_W, crate::feed::SCREEN_H)]);
                std::fs::write(dir.join(format!("raster-{name}.rgb")), rgb(signal.raster())).unwrap();
            }
        };
        for (name, f) in &shots {
            shoot(*f, name, true);
        }
        for k in 0..6 {
            shoot(cruise + k, &format!("run-{k}"), false);
        }
        let k = feeder.feed().ticker().map_or(0, |f| f.one / t.one);
        println!("set {w}x{h}: stop at {stop}, rev at {rev}, cruise from {cruise}; the feed's lap {k} times the set's, going {} pixels a frame", 2 * k * t.d);
    }
}
