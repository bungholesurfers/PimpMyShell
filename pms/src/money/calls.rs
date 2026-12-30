//! What Max says, and about what. The stocks a loop of the show talks about are dealt from a deck of the whole exchange
//! (NOVID aside: that one's the interview's), shuffled anew for each deal by a hash of which deal it is, so a loop never
//! names a stock twice, the next loop goes on with the rest of the deck, and the whole list comes round every three or four
//! loops, dealt differently each time and each day. What he says of them is dealt the same way from pools of statements: by
//! how the stock's moved, by its sector, by the verdict; and the headlines on the ticker come of what the market did (its
//! mood, a squeeze, a halt, the news). Nothing's a random number: every set says the same at the same moment.

use super::market::{Mood, NOVID, Quote, STOCKS, Sector, Snapshot, Way, hash2};
use crate::lang::money as t;

/// `items` in an order of `seed`'s.
pub(super) fn shuffled<T>(mut items: Vec<T>, seed: u32) -> Vec<T> {
    for i in (1..items.len()).rev() {
        items.swap(i, (hash2(seed, i as u32) % (i as u32 + 1)) as usize);
    }
    items
}

/// Card `p` of a deck of `m`, dealt over and over: each deal shuffled anew, by `salt` and which deal it is, and never starting
/// with the card the one before ended on. So no card comes twice in a deal, nor twice running.
pub(super) fn card(m: usize, salt: u32, p: i64) -> usize {
    if m <= 1 {
        return 0;
    }
    if m == 2 {
        // Two cards can only take turns.
        return ((p + i64::from(salt & 1)).rem_euclid(2)) as usize;
    }
    let deal = p.div_euclid(m as i64);
    let order = |d: i64| shuffled((0..m).collect::<Vec<usize>>(), hash2(salt, d as u32 ^ ((d >> 32) as u32).rotate_left(7)));
    let mut this = order(deal);
    if order(deal - 1).last() == this.first() {
        this.swap(0, 1);
    }
    this[p.rem_euclid(m as i64) as usize]
}

/// `k` different cards of a deck of `m`, the `n`th hand of them: dealt from where the last hand left off, a card that's already
/// in the hand passed over. (As many as there are, if `k` is more.)
pub(super) fn hand(m: usize, salt: u32, n: i64, k: usize) -> Vec<usize> {
    let k = k.min(m);
    let mut out = Vec::with_capacity(k);
    let mut p = n * k as i64;
    while out.len() < k {
        let c = card(m, salt, p);
        p += 1;
        if !out.contains(&c) {
            out.push(c);
        }
    }
    out
}

/// How many stocks a loop talks about, besides the dollar stock and NOVID: five calls in the round, the rant's inverse call,
/// the caller's five in AM I DIVERSIFRIED?, and two takes in the rant.
pub(super) const PER_LOOP: usize = 13;

/// A loop's stocks: the round's last (I'D BUY THAT FOR A DOLLAR!), and the rest, in the order they're used.
#[derive(Clone, Debug)]
pub(super) struct Deal {
    pub dollar: usize,
    pub stocks: [usize; PER_LOOP],
}

/// Loop `n`'s stocks, on the market `snap` shows.
pub(super) fn deal(n: i64, snap: &Snapshot) -> Deal {
    let deck: Vec<usize> = (0..STOCKS.len()).filter(|i| *i != NOVID).collect();
    let order = order(n.div_euclid(LOOPS_A_DEAL));
    // Its share of the deal.
    let from = PER_LOOP * n.rem_euclid(LOOPS_A_DEAL) as usize;
    let share: Vec<usize> = order[from..from + PER_LOOP].iter().map(|k| deck[*k]).collect();
    // The dollar stock: one of what's under five dollars, in turn, the next that isn't in the share already.
    let cheap: Vec<usize> = snap.cheap().into_iter().filter(|i| *i != NOVID).collect();
    let pick = |k: i64| cheap.get(card(cheap.len(), 0xd011_a125, n + k)).copied().unwrap_or(1);
    let dollar = (0..cheap.len() as i64).map(pick).find(|s| !share.contains(s)).unwrap_or_else(|| pick(0));
    // Should they all be in it, a spare from the end of the deal for the one that's the dollar.
    let spares = order[PER_LOOP * LOOPS_A_DEAL as usize..].iter().map(|k| deck[*k]);
    let hand: Vec<usize> = share.iter().copied().chain(spares).filter(|s| *s != dollar).take(PER_LOOP).collect();
    Deal { dollar, stocks: std::array::from_fn(|i| hand[i]) }
}

/// How many loops a deal of the deck lasts: three of 13, and five spare.
const LOOPS_A_DEAL: i64 = 3;
/// Every so many deals, one's shuffled from nothing; between, each is shuffled from the one before (`order`).
const FRESH: i64 = 64;

/// Deal `c` of the deck (of the exchange but NOVID), in order: the last loop's share of the deal before it goes to its end,
/// shuffled, and everything else to its start, shuffled, so that a loop never begins with what the last one ended on.
fn order(c: i64) -> Vec<usize> {
    let m = STOCKS.len() - 1;
    let seed = |d: i64, k: u32| hash2(0x0de1_c0de ^ k, d as u32 ^ ((d >> 32) as u32).rotate_left(7));
    let first = c - c.rem_euclid(FRESH);
    let mut order = shuffled((0..m).collect::<Vec<usize>>(), seed(first, 0));
    let last = PER_LOOP * (LOOPS_A_DEAL as usize - 1)..PER_LOOP * LOOPS_A_DEAL as usize;
    for d in first + 1..=c {
        let tail: Vec<usize> = order[last.clone()].to_vec();
        let rest: Vec<usize> = order.iter().copied().filter(|k| !tail.contains(k)).collect();
        order = shuffled(rest, seed(d, 1));
        order.extend(shuffled(tail, seed(d, 2)));
    }
    order
}

/// How a stock's moved, for what's said of it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Move {
    Up,
    Down,
    Flat,
    Halted,
}

pub(super) fn how(q: &Quote) -> Move {
    if q.halted {
        Move::Halted
    } else if q.pct().abs() < 0.3 {
        Move::Flat
    } else {
        match q.way() {
            Way::Up => Move::Up,
            Way::Down => Move::Down,
            Way::Unch => Move::Flat,
        }
    }
}

fn sector_quips(s: Sector) -> [t::Id; 4] {
    match s {
        Sector::Chips => [t::QUIP_CHIPS_1, t::QUIP_CHIPS_2, t::QUIP_CHIPS_3, t::QUIP_CHIPS_4],
        Sector::Meme => [t::QUIP_MEME_1, t::QUIP_MEME_2, t::QUIP_MEME_3, t::QUIP_MEME_4],
        Sector::Coin => [t::QUIP_COIN_1, t::QUIP_COIN_2, t::QUIP_COIN_3, t::QUIP_COIN_4],
        Sector::Food => [t::QUIP_FOOD_1, t::QUIP_FOOD_2, t::QUIP_FOOD_3, t::QUIP_FOOD_4],
        Sector::Oil => [t::QUIP_OIL_1, t::QUIP_OIL_2, t::QUIP_OIL_3, t::QUIP_OIL_4],
        Sector::Car => [t::QUIP_CAR_1, t::QUIP_CAR_2, t::QUIP_CAR_3, t::QUIP_CAR_4],
        Sector::Pill => [t::QUIP_PILL_1, t::QUIP_PILL_2, t::QUIP_PILL_3, t::QUIP_PILL_4],
        Sector::Tube => [t::QUIP_TUBE_1, t::QUIP_TUBE_2, t::QUIP_TUBE_3, t::QUIP_TUBE_4],
        Sector::Bank => [t::QUIP_BANK_1, t::QUIP_BANK_2, t::QUIP_BANK_3, t::QUIP_BANK_4],
    }
}

/// A sector's name, as a headline says it.
pub(super) fn sector_name(s: Sector) -> &'static str {
    match s {
        Sector::Chips => t::SECTOR_CHIPS.t(),
        Sector::Meme => t::SECTOR_MEME.t(),
        Sector::Coin => t::SECTOR_COIN.t(),
        Sector::Food => t::SECTOR_FOOD.t(),
        Sector::Oil => t::SECTOR_OIL.t(),
        Sector::Car => t::SECTOR_CAR.t(),
        Sector::Pill => t::SECTOR_PILL.t(),
        Sector::Tube => t::SECTOR_TUBE.t(),
        Sector::Bank => t::SECTOR_BANK.t(),
    }
}

/// The headline's first line for a move: the stock, and how far.
fn move_lines(m: Move) -> &'static [t::Id] {
    match m {
        Move::Up => &[t::UP_1, t::TAKE_UP_2, t::TAKE_UP_3],
        Move::Down => &[t::DOWN_1, t::TAKE_DOWN_2, t::TAKE_DOWN_3],
        Move::Flat => &[t::TAKE_FLAT_1, t::TAKE_FLAT_2],
        Move::Halted => &[t::TAKE_HALT],
    }
}

/// What Max makes of a move, whatever the stock.
fn move_quips(m: Move) -> &'static [t::Id] {
    match m {
        Move::Up => &[t::UP_2, t::QUIP_UP_2, t::QUIP_UP_3, t::QUIP_UP_4],
        Move::Down => &[t::DOWN_2, t::QUIP_DOWN_2, t::QUIP_DOWN_3, t::QUIP_DOWN_4],
        Move::Flat => &[t::QUIP_FLAT_1, t::QUIP_FLAT_2],
        Move::Halted => &[t::QUIP_HALT_1, t::QUIP_HALT_2],
    }
}

/// What Max says under a verdict: buying, selling, or he can't hold.
pub(super) fn verdict_quips(buys: bool, triple: bool) -> &'static [t::Id] {
    if triple {
        &[t::QUIP_TRIPLE_1, t::QUIP_TRIPLE_2]
    } else if buys {
        &[t::QUIP_BUY_1, t::QUIP_BUY_2, t::QUIP_BUY_3, t::QUIP_BUY_4]
    } else {
        &[t::QUIP_SELL_1, t::QUIP_SELL_2, t::QUIP_SELL_3, t::QUIP_SELL_4]
    }
}

/// A key for a pool: which pool, and which of a kind.
fn salt(kind: u32, of: u32) -> u32 {
    hash2(kind.wrapping_mul(0x9e37_79b9), of)
}

fn sector_no(s: Sector) -> u32 {
    super::market::SECTORS.iter().position(|x| *x == s).unwrap_or(0) as u32
}

fn move_no(m: Move) -> u32 {
    m as u32
}

/// A two-line take on a stock: how it moved, and what Max makes of it (of its sector, or of the move). The `g`th take of the
/// show, for the deal.
pub(super) fn take(q: &Quote, sector: Sector, g: i64) -> [String; 2] {
    let m = how(q);
    let pct = q.pct().abs().round().min(99.0) as i32;
    let lines = move_lines(m);
    let first = lines[card(lines.len(), salt(1, move_no(m)), g)].with(&[("sym", &q.sym), ("pct", &pct)]);
    let mut quips: Vec<t::Id> = sector_quips(sector).to_vec();
    quips.extend_from_slice(move_quips(m));
    let second = quips[card(quips.len(), salt(2, sector_no(sector) * 8 + move_no(m)), g)].t().to_string();
    [first, second]
}

/// What Max says under the `g`th verdict of the show, on a stock of `sector`.
pub(super) fn verdict_quip(buys: bool, triple: bool, sector: Sector, g: i64) -> &'static str {
    let mut pool: Vec<t::Id> = verdict_quips(buys, triple).to_vec();
    pool.extend_from_slice(&sector_quips(sector)[..2]);
    let kind = u32::from(buys) + 2 * u32::from(triple);
    pool[card(pool.len(), salt(3, sector_no(sector) * 4 + kind), g)].t()
}

/// The rant's line over the inverse call, the `n`th loop's.
pub(super) fn call_line(n: i64, sym: &str) -> String {
    let pool = [t::CALL_1, t::CALL_2, t::CALL_3, t::CALL_4];
    pool[card(pool.len(), salt(4, 0), n)].with(&[("sym", &sym)])
}

/// The wrap's goodbye, the `n`th loop's.
pub(super) fn bye(n: i64) -> [&'static str; 2] {
    let pool = [(t::BYE_1, t::BYE_2), (t::BYE_3, t::BYE_4), (t::BYE_5, t::BYE_6), (t::BYE_7, t::BYE_8), (t::BYE_9, t::BYE_10)];
    let (a, b) = pool[card(pool.len(), salt(5, 0), n)];
    [a.t(), b.t()]
}

/// What the ticker says of Max's `k`th call in a loop of `seed`'s: buying or selling `sym`, a different way each time.
pub(super) fn tick_call(sym: &str, buy: bool, seed: u32, k: usize) -> String {
    let pool = if buy { [t::TICK_BUY, t::TICK_BUY_2, t::TICK_BUY_3, t::TICK_BUY_4, t::TICK_BUY_5, t::TICK_BUY_6] } else { [t::TICK_SELL, t::TICK_SELL_2, t::TICK_SELL_3, t::TICK_SELL_4, t::TICK_SELL_5, t::TICK_SELL_6] };
    pool[(seed as usize % pool.len() + k) % pool.len()].with(&[("sym", &sym)])
}

/// The wrap's stamp for the day: what kind of day it was, two lines.
pub(super) fn mood_stamp(mood: Mood) -> String {
    match mood {
        Mood::Mixed => t::MOOD_MIXED.t().to_string(),
        Mood::Rally => t::MOOD_RALLY.t().to_string(),
        Mood::Crash => t::MOOD_CRASH.t().to_string(),
        Mood::Flat => t::MOOD_FLAT.t().to_string(),
        Mood::Up(s) => t::MOOD_UP.with(&[("sector", &sector_name(s))]),
        Mood::Down(s) => t::MOOD_DOWN.with(&[("sector", &sector_name(s))]),
        Mood::Rotation(..) => t::MOOD_ROTATION.t().to_string(),
        Mood::Squeeze(_) => t::MOOD_SQUEEZE.t().to_string(),
    }
}

/// The headlines a loop's ticker runs between the stocks: what kind of day it is, the squeeze, what's halted or was, the
/// biggest movers' news, and the flashes, a few of them in turn.
pub(super) fn headlines(snap: &Snapshot, seed: u32) -> Vec<String> {
    let sym = |i: usize| snap.quotes[i].sym;
    let mut out = vec![match snap.mood {
        Mood::Mixed => t::NEWS_MIXED.t().to_string(),
        Mood::Rally => t::NEWS_RALLY.t().to_string(),
        Mood::Crash => t::NEWS_CRASH.t().to_string(),
        Mood::Flat => t::NEWS_FLAT.t().to_string(),
        Mood::Up(s) => t::NEWS_SECTOR_UP.with(&[("sector", &sector_name(s))]),
        Mood::Down(s) => t::NEWS_SECTOR_DOWN.with(&[("sector", &sector_name(s))]),
        Mood::Rotation(a, b) => t::NEWS_ROTATION.with(&[("from", &sector_name(a)), ("to", &sector_name(b))]),
        Mood::Squeeze(k) => t::NEWS_SQUEEZE.with(&[("sym", &sym(k))]),
    }];
    let halted = snap.halted();
    for i in &halted {
        out.push(t::NEWS_HALT.with(&[("sym", &sym(*i))]));
    }
    // The day's halt, if it's been and gone.
    if let Some((i, _, to)) = super::market::halts(snap.day).first().copied()
        && !halted.contains(&i)
        && (!snap.open || snap.minute - 570 >= to as i64)
    {
        out.push(t::NEWS_RESUMED.with(&[("sym", &sym(i))]));
    }
    let ups = [t::NEWS_UP_1, t::NEWS_UP_2, t::NEWS_UP_3];
    let downs = [t::NEWS_DOWN_1, t::NEWS_DOWN_2, t::NEWS_DOWN_3];
    for (k, i) in snap.movers().into_iter().filter(|i| !halted.contains(i)).take(2).enumerate() {
        let pool = if snap.quotes[i].change >= 0.0 { &ups } else { &downs };
        out.push(pool[(seed as usize + k) % pool.len()].with(&[("sym", &sym(i))]));
    }
    let flashes = [t::FLASH_1, t::FLASH_2, t::FLASH_3, t::FLASH_4, t::FLASH_5, t::FLASH_6, t::FLASH_7, t::FLASH_8, t::FLASH_9, t::FLASH_10, t::FLASH_11, t::FLASH_12];
    let from = seed as usize % flashes.len();
    out.extend((0..4).map(|k| flashes[(from + k) % flashes.len()].t().to_string()));
    // The PC's own programs' deals among them, every other one from the second.
    for (k, deal) in super::takeover::headlines(&snap.deals).into_iter().enumerate() {
        out.insert((1 + 2 * k).min(out.len()), deal);
    }
    out
}

/// What a loop says, besides the calls themselves: the rant's three lower thirds, a line under each verdict of the round, and
/// the goodbye. No two the same running.
#[derive(Clone, Debug)]
pub(super) struct Says {
    pub bars: [[String; 2]; 3],
    pub quips: [String; 6],
    pub bye: [String; 2],
}

/// For a loop: its number, the market, its deal, the inverse call's line (Max's call on it), and the round's verdicts, each
/// a stock, whether he buys and whether it's TRIPLE BUY.
pub(super) fn says(n: i64, snap: &Snapshot, deal: &Deal, inverse: (usize, &str), verdicts: &[(usize, bool, bool); 6]) -> Says {
    let friday = snap.friday();
    let take_of = |i: usize, g: i64| take(&snap.quotes[i], STOCKS[i].sector, g);
    let first: [String; 2] = match (friday, n.rem_euclid(3)) {
        (true, 0) => [t::LAME_1.t().into(), t::LAME_2.t().into()],
        (false, 0) => [t::WHO_1.t().into(), t::WHO_2.t().into()],
        _ => take_of(deal.stocks[11], 3 * n),
    };
    let inverse = [call_line(n, snap.quotes[inverse.0].sym), inverse.1.to_string()];
    let third: [String; 2] = match (friday, n.rem_euclid(2)) {
        (true, 0) => [t::LAME_3.t().into(), t::LAME_4.t().into()],
        // Every other loop, the day's biggest mover, as it's the news; it's said again only if it's a new one.
        (false, 0) => take_of(snap.mover(), 3 * n + 2),
        _ => take_of(deal.stocks[12], 3 * n + 2),
    };
    let mut quips: Vec<String> = Vec::with_capacity(6);
    for (k, (stock, buys, triple)) in verdicts.iter().enumerate() {
        let sector = STOCKS[*stock].sector;
        let mut g = 6 * n + k as i64;
        let mut said = verdict_quip(*buys, *triple, sector, g);
        // Never the same line twice running: the next card, until it isn't.
        while quips.last().is_some_and(|l| l == said) {
            g += 1;
            said = verdict_quip(*buys, *triple, sector, g);
        }
        quips.push(said.to_string());
    }
    let bye = bye(n).map(str::to_string);
    Says { bars: [first, inverse, third], quips: std::array::from_fn(|i| quips[i].clone()), bye }
}

#[cfg(test)]
mod tests {
    use super::super::market::snapshot;
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn a_deck_deals_every_card_once_a_deal_and_never_one_twice_running() {
        for m in [2, 5, 13, 44] {
            let mut last = None;
            for deal in -3..40i64 {
                let cards: HashSet<usize> = (0..m as i64).map(|i| card(m, 7, deal * m as i64 + i)).collect();
                assert_eq!(cards.len(), m, "a deal of {m} has every card");
                for i in 0..m as i64 {
                    let c = card(m, 7, deal * m as i64 + i);
                    assert_ne!(Some(c), last, "{m}: twice running at {deal}, {i}");
                    last = Some(c);
                }
            }
        }
        assert_ne!((0..44).map(|p| card(44, 1, p)).collect::<Vec<_>>(), (0..44).map(|p| card(44, 2, p)).collect::<Vec<_>>());
        assert_ne!((0..44).map(|p| card(44, 1, p)).collect::<Vec<_>>(), (44..88).map(|p| card(44, 1, p)).collect::<Vec<_>>(), "each deal its own order");
    }

    #[test]
    fn a_loop_names_no_stock_twice_and_a_day_of_loops_names_them_all() {
        const LOOP: i64 = 200_000;
        // Monday 30 November 2026, from the open (14:30 UTC) for a whole day of loops: 432 of them.
        let from = 1_796_049_000_000i64 / LOOP;
        let mut named: HashSet<usize> = HashSet::new();
        let mut dollars: HashSet<usize> = HashSet::new();
        let (mut again, mut most) = (0, 0);
        for n in from..from + 432 {
            let snap = snapshot(n * LOOP);
            let d = deal(n, &snap);
            let all: HashSet<usize> = d.stocks.iter().copied().chain([d.dollar]).collect();
            assert_eq!(all.len(), PER_LOOP + 1, "loop {n}: {d:?}");
            assert!(!all.contains(&NOVID), "NOVID's the interview's");
            assert!(snap.quotes[d.dollar].price < 5.0 || d.dollar == snap.cheapest());
            named.extend(all);
            dollars.insert(d.dollar);
            // The next loop goes on with the rest of the deck: what it names again is a stray card, or the new deal's.
            let next = deal(n + 1, &snapshot((n + 1) * LOOP));
            let same = next.stocks.iter().filter(|s| d.stocks.contains(s)).count();
            (again, most) = (again + same, most.max(same));
        }
        println!("a loop names {:.2} of the last loop's {PER_LOOP} again, on average; {most} at most", again as f32 / 432.0);
        assert!(again < 432 / 10 && most <= 6, "{again} named again in 432 loops, {most} at most");
        assert_eq!(named.len(), STOCKS.len() - 1, "every stock but NOVID gets talked about in a day");
        assert!(dollars.len() >= 5, "and the dollar goes round the cheap ones: {}", dollars.len());
    }

    #[test]
    fn a_day_of_loops_calls_most_of_the_exchange_and_says_hundreds_of_things_never_one_twice_running() {
        use super::super::show::{Episode, LOOP_MS};
        let from = 1_796_049_000_000i64 / LOOP_MS;
        let loops = 86_400_000 / LOOP_MS;
        let (mut called, mut shown, mut all) = (HashSet::new(), HashSet::new(), HashSet::new());
        let mut last: Option<String> = None;
        let mut moods = HashSet::new();
        for n in from..from + loops {
            let ep = Episode::new(n);
            // The stocks he makes a call on: the round's, the inverse call, the caller's five.
            called.extend(ep.calls.iter().map(|c| c.stock).chain([ep.inverse.0]).chain(ep.picks));
            // What's said, in the order it's on screen: the rant's lower thirds, a line under each verdict, the goodbye.
            let seq: Vec<String> = ep.says.bars.iter().map(|b| b.join(" ")).chain(ep.says.quips.iter().cloned()).chain([ep.says.bye.join(" ")]).collect();
            for s in seq {
                assert_ne!(Some(&s), last.as_ref(), "loop {n}: the same twice running");
                shown.insert(s.clone());
                all.insert(s.clone());
                last = Some(s);
            }
            // And on the ticker: his calls, and the headlines.
            for (k, (s, buy)) in ep.ticker_calls().iter().enumerate() {
                all.insert(tick_call(ep.snap.quotes[*s].sym, *buy, ep.seed, k));
            }
            all.extend(headlines(&ep.snap, ep.seed));
            moods.insert(format!("{:?}", ep.snap.mood));
        }
        println!("a day of {loops} loops: calls on {} stocks of {}; {} different lower thirds and lines, {} things said in all, on {} kinds of day", called.len(), STOCKS.len(), shown.len(), all.len(), moods.len());
        assert!(called.len() >= STOCKS.len() - 3, "{} stocks called", called.len());
        assert!(shown.len() >= 250, "{} different things said on screen", shown.len());
        assert!(all.len() >= 600, "{} different things said in all", all.len());
    }
}
