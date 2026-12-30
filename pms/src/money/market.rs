//! The PIMPMYSHELL EXCHANGE: made-up stocks on a made-up market, open when New York's is (9:30 to 16:00 its time, Monday to
//! Friday). Every price is a hash of the time, never a random number: each stock's price is a few layers of smooth noise
//! over the minutes the market's been open, so every set, and every run, agrees on what anything was at any moment, and
//! nothing is kept. Shut, it shows the last close. No real company is on it: the symbols are ours, parodies at most (NOVID; a
//! few of them may well be somebody's ticker somewhere, as short words are; nothing here is about them), and the indexes are
//! look-alikes with names of their own. The corner box says it's simulated.
//!
//! Over the noise, each trading day has a mood, dealt by a hash of the day: a rally, a crash, a flat day, a sector's day up or
//! down, a rotation from one sector to another, a meme stock squeezed, or nothing much. A day's move comes in over its session
//! and goes again over the next five, so nothing jumps at the open. Six times a session a stock jumps on news; once a session
//! one's halted, news pending, and a squeezed stock is halted twice on its way up, as the real circuit breakers do. However
//! the days pile up, a stock's no more than about 40% from where its noise has it.

/// What a stock is in: Max's statements go by it.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub(super) enum Sector {
    Chips,
    Meme,
    Coin,
    Food,
    Oil,
    Car,
    Pill,
    Tube,
    Bank,
}

pub(super) const SECTORS: [Sector; 9] = [Sector::Chips, Sector::Meme, Sector::Coin, Sector::Food, Sector::Oil, Sector::Car, Sector::Pill, Sector::Tube, Sector::Bank];

/// A stock: its symbol (five letters at most), its sector, what it trades around, and how wildly.
pub(super) struct Stock {
    pub sym: &'static str,
    pub sector: Sector,
    base: f32,
    vol: f32,
}

const fn stock(sym: &'static str, sector: Sector, base: f32, vol: f32) -> Stock {
    Stock { sym, sector, base, vol }
}

use Sector::{Bank, Car, Chips, Coin, Food, Meme, Oil, Pill, Tube};

/// What's listed, in the order the ticker runs them: sectors mixed, as an exchange's list is alphabetical and a ticker's isn't.
pub(super) const STOCKS: [Stock; 45] = [
    stock("NOVID", Chips, 141.0, 0.30),
    stock("PIMP", Tube, 4.20, 0.35),
    stock("STNK", Meme, 420.69, 0.30),
    stock("OINK", Food, 9.99, 0.35),
    stock("APPUL", Chips, 230.0, 0.18),
    stock("DOLR", Coin, 1.0, 0.40),
    stock("OILY", Oil, 77.0, 0.22),
    stock("THC", Tube, 69.0, 0.22),
    stock("CRAB", Meme, 13.37, 0.45),
    stock("PILLZ", Pill, 44.0, 0.25),
    stock("KACH", Bank, 51.0, 0.20),
    stock("WRCK", Car, 3.33, 0.42),
    stock("BOOGL", Chips, 175.0, 0.20),
    stock("MOOO", Food, 31.0, 0.25),
    stock("COYN", Coin, 0.42, 0.45),
    stock("PTV", Tube, 37.0, 0.25),
    stock("YOLO", Meme, 6.90, 0.40),
    stock("GASSY", Oil, 15.0, 0.30),
    stock("SUX", Bank, 60.0, 0.18),
    stock("MACRO", Chips, 420.0, 0.16),
    stock("SNEEZ", Pill, 9.0, 0.30),
    stock("BURGR", Food, 18.0, 0.20),
    stock("LEMON", Car, 5.55, 0.40),
    stock("POOM", Tube, 6.66, 0.40),
    stock("GAEM", Meme, 23.0, 0.40),
    stock("BRRR", Coin, 11.0, 0.40),
    stock("MEHH", Chips, 69.0, 0.28),
    stock("GRLZ", Bank, 24.0, 0.30),
    stock("SUNNY", Oil, 8.80, 0.35),
    stock("GRAVY", Food, 7.77, 0.30),
    stock("PISS", Tube, 0.37, 0.45),
    stock("MOON", Meme, 0.69, 0.45),
    stock("NAPZ", Pill, 27.0, 0.22),
    stock("CHIPZ", Chips, 33.0, 0.35),
    stock("LOANZ", Bank, 14.0, 0.25),
    stock("MUFFL", Car, 21.0, 0.25),
    stock("RUGPL", Coin, 0.13, 0.45),
    stock("CHEEZ", Food, 12.50, 0.25),
    stock("BLNG", Meme, 88.88, 0.20),
    stock("HAT", Tube, 42.0, 0.15),
    stock("COALZ", Oil, 3.30, 0.40),
    stock("ITCHY", Pill, 3.90, 0.35),
    stock("FOMO", Meme, 2.22, 0.40),
    stock("TACO", Food, 2.50, 0.35),
    stock("DEBT", Bank, 1.11, 0.40),
];

/// The one Max has on over video link (interview.rs), and buys, and that tanks.
pub(super) const NOVID: usize = 0;

/// The indexes, in the top bar and the market wrap: the Doh Jones, the S&Pee and our own composite, look-alikes and no more.
pub(super) const INDICES: [Stock; 3] = [stock("DOH", Bank, 43_120.0, 0.05), stock("S&PEE", Bank, 6042.0, 0.06), stock("PMX", Bank, 420.69, 0.12)];

/// What kind of day a trading day is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Mood {
    /// Nothing much: a bit of everything.
    Mixed,
    Rally,
    Crash,
    /// Nothing moves: the noise held down.
    Flat,
    /// A sector's day, up or down.
    Up(Sector),
    Down(Sector),
    /// Out of the first sector and into the second.
    Rotation(Sector, Sector),
    /// A meme stock squeezed: up a quarter or so by the close, halted twice on its way.
    Squeeze(usize),
}

/// The mood of trading day `day` (the sessions since 1970, weekends left out).
pub(super) fn mood(day: i64) -> Mood {
    let h = hash2(0x0d0d_0401, day as u32 ^ (day >> 32) as u32);
    let sector = |k: u32| SECTORS[(hash2(h, k) % SECTORS.len() as u32) as usize];
    match h % 100 {
        0..20 => Mood::Mixed,
        20..30 => Mood::Rally,
        30..40 => Mood::Crash,
        40..48 => Mood::Flat,
        48..63 => Mood::Up(sector(1)),
        63..75 => Mood::Down(sector(2)),
        75..87 => {
            let (a, b) = (sector(3), sector(4));
            let b = if a == b { SECTORS[(SECTORS.iter().position(|s| *s == a).unwrap_or(0) + 1) % SECTORS.len()] } else { b };
            Mood::Rotation(a, b)
        }
        _ => {
            let memes: Vec<usize> = (0..STOCKS.len()).filter(|i| STOCKS[*i].sector == Meme).collect();
            Mood::Squeeze(memes[(hash2(h, 5) % memes.len() as u32) as usize])
        }
    }
}

/// A trading session's length, in minutes.
const LONG: f64 = 390.0;
/// How long a day's move takes to go again, after its session, in minutes: five sessions.
const FADE: f64 = 5.0 * LONG;

/// From -1 to 1, and from 0 to 1, for a key: the same every time.
fn signed(h: u32) -> f32 {
    (h % 2001) as f32 / 1000.0 - 1.0
}

fn unit(h: u32) -> f32 {
    (h % 1001) as f32 / 1000.0
}

fn ease(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How much of a move that starts `from` minutes into its session and takes `rise` minutes to come in is in, `x` minutes
/// from that session's open: none before, all of it by `from + rise` to the close, and less and less over the five sessions
/// after.
fn shape(x: f64, from: f64, rise: f64) -> f32 {
    if x < from {
        0.0
    } else if x < LONG {
        ease((x - from) / rise) as f32
    } else if x < LONG + FADE {
        ease(1.0 - (x - LONG) / FADE) as f32
    } else {
        0.0
    }
}

/// Where a squeeze starts in its session, in minutes.
fn squeeze_at(day: i64) -> f64 {
    30.0 + f64::from(hash2(0x005e_ee2e, day as u32) % 200)
}

/// How a day moves stock `i` (or an index, None), in its log: the day's mood, as much of it as is in `x` minutes from the
/// day's open.
fn mood_move(day: i64, i: Option<usize>, x: f64) -> f32 {
    let Some(i) = i else {
        // An index moves as its stocks do, on the whole.
        return (0..STOCKS.len()).map(|s| mood_move(day, Some(s), x)).sum::<f32>() / STOCKS.len() as f32 * 0.7;
    };
    let st = &STOCKS[i];
    let h = hash2(day as u32 ^ 0x6d6f_6f64, i as u32);
    let (j, u) = (signed(h), unit(hash(h)));
    let wild = (st.vol / 0.3).clamp(0.6, 1.6);
    let full = shape(x, 0.0, LONG);
    match mood(day) {
        Mood::Mixed => 0.03 * j * full,
        Mood::Rally => (0.035 + 0.025 * u + 0.01 * j) * wild * full,
        Mood::Crash => -(0.045 + 0.03 * u + 0.01 * j) * wild * full,
        Mood::Flat => 0.004 * j * full,
        Mood::Up(s) if st.sector == s => (0.08 + 0.06 * u) * full,
        Mood::Down(s) if st.sector == s => -(0.07 + 0.06 * u) * full,
        Mood::Rotation(out, _) if st.sector == out => -(0.06 + 0.04 * u) * full,
        Mood::Rotation(_, into) if st.sector == into => (0.06 + 0.04 * u) * full,
        Mood::Squeeze(k) if k == i => {
            // Straight up in 25 minutes, then a fifth of it given back by the close.
            let at = squeeze_at(day);
            let up = shape(x, at, 25.0);
            let back = if x < LONG { ((x - at - 25.0) / (LONG - at - 25.0)).clamp(0.0, 1.0) as f32 } else { 1.0 };
            (0.3 + 0.08 * u) * up * (1.0 - 0.2 * back)
        }
        Mood::Squeeze(_) if st.sector == Meme => (0.03 + 0.03 * u) * full,
        _ => 0.012 * j * full,
    }
}

/// The news of a session: six times, a stock jumps, up or down: which, when (minutes into it), and how far, in its log.
fn news(day: i64) -> [(usize, f64, f32); 6] {
    std::array::from_fn(|k| {
        let h = hash2(day as u32 ^ 0x6e65_7773, k as u32);
        let at = 20.0 + 60.0 * k as f64 + f64::from(h % 30);
        let far = (0.035 + 0.045 * unit(hash(h ^ 1))) * if hash(h ^ 2).is_multiple_of(2) { 1.0 } else { -1.0 };
        ((hash(h ^ 3) % STOCKS.len() as u32) as usize, at, far)
    })
}

/// The halts of a session: which stock, and from and to when, in minutes into it. One, news pending (and the news after it);
/// and a squeezed stock, twice, on its way up.
pub(super) fn halts(day: i64) -> Vec<(usize, f64, f64)> {
    let h = hash2(day as u32 ^ 0x6861_6c74, 1);
    let at = 60.0 + f64::from(h % 270);
    let mut out = vec![((hash(h) % STOCKS.len() as u32) as usize, at, at + 8.0)];
    if let Mood::Squeeze(k) = mood(day) {
        let s = squeeze_at(day);
        out.push((k, s + 12.0, s + 17.0));
        out.push((k, s + 31.0, s + 36.0));
    }
    out
}

/// The news a halt was for: how far the stock goes when it's back, in its log.
fn halt_news(day: i64) -> f32 {
    let h = hash2(day as u32 ^ 0x6e65_7773, 99);
    (0.05 + 0.04 * unit(h)) * if hash(h).is_multiple_of(2) { 1.0 } else { -1.0 }
}

/// Everything the days have done to stock `i` (an index, None) at market minute `tau`, in its log: the moods and the news of
/// this session and the five before.
fn moves(i: Option<usize>, tau: f64) -> f32 {
    let today = (tau / LONG).floor() as i64;
    let mut sum = 0.0;
    for day in today - 6..=today {
        let x = tau - day as f64 * LONG;
        sum += mood_move(day, i, x);
        if let Some(i) = i {
            for (s, at, far) in news(day) {
                if s == i {
                    sum += far * shape(x, at, 4.0);
                }
            }
            if let Some((_, _, to)) = halts(day).first().filter(|(s, ..)| *s == i) {
                sum += halt_news(day) * shape(x, *to, 3.0);
            }
        }
    }
    sum
}

/// How far a flat day holds the noise down at `tau`: 1 not at all, and less toward its middle, eased in and out over half an
/// hour at either end so that nothing jumps.
fn calm(tau: f64) -> f32 {
    let day = (tau / LONG).floor() as i64;
    if mood(day) != Mood::Flat {
        return 1.0;
    }
    let x = tau - day as f64 * LONG;
    (1.0 - 0.75 * ease(x / 30.0) * ease((LONG - x) / 30.0)) as f32
}

/// Whether stock `i` is halted at `tau`, and if it is, since when: its price is what it was then.
fn halted(i: usize, tau: f64) -> Option<f64> {
    let day = (tau / LONG).floor() as i64;
    let x = tau - day as f64 * LONG;
    halts(day).into_iter().find(|(s, from, to)| *s == i && (*from..*to).contains(&x)).map(|(_, from, _)| day as f64 * LONG + from)
}

/// A price, and how far it's gone since the last close.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Quote {
    pub sym: &'static str,
    pub price: f32,
    pub change: f32,
    /// Trading's stopped in it: its price is what it was when it stopped.
    pub halted: bool,
}

impl Quote {
    /// The change, in percent of the last close.
    pub fn pct(&self) -> f32 {
        let before = self.price - self.change;
        if before > 0.0 { self.change / before * 100.0 } else { 0.0 }
    }

    /// Whether it's gone up, down, or nowhere, as a price is shown: two places.
    pub fn way(&self) -> Way {
        if (self.change * 100.0).round() == 0.0 {
            Way::Unch
        } else if self.change > 0.0 {
            Way::Up
        } else {
            Way::Down
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Way {
    Up,
    Down,
    Unch,
}

/// The market at a moment: every stock, every index, whether it's open, and New York's clock.
#[derive(Clone, Debug)]
pub(super) struct Snapshot {
    pub quotes: Vec<Quote>,
    pub indices: Vec<Quote>,
    pub open: bool,
    /// New York's time of day, in minutes, and its day of the week (0 is Monday).
    pub minute: i64,
    pub weekday: i64,
    /// The session it's about (the sessions since 1970), and what kind of day that is.
    pub day: i64,
    pub mood: Mood,
    /// What the PC's own programs have been up to with its memory (deals.rs): nothing here, and a loop of the show's own there
    /// (`Episode::new`).
    pub deals: Vec<super::deals::Deal>,
}

impl Snapshot {
    /// The stock that's moved furthest today, as a share of its price: where the ticker stops.
    pub fn mover(&self) -> usize {
        (0..self.quotes.len()).max_by(|a, b| self.quotes[*a].pct().abs().total_cmp(&self.quotes[*b].pct().abs())).unwrap_or(0)
    }

    /// The cheapest: what Max would buy for a dollar.
    pub fn cheapest(&self) -> usize {
        (0..self.quotes.len()).min_by(|a, b| self.quotes[*a].price.total_cmp(&self.quotes[*b].price)).unwrap_or(0)
    }

    /// What's under five dollars, cheapest first (the cheapest, at least): what Max would buy for a dollar, a different one
    /// each loop.
    pub fn cheap(&self) -> Vec<usize> {
        let mut out: Vec<usize> = (0..self.quotes.len()).filter(|i| self.quotes[*i].price < 5.0).collect();
        if out.is_empty() {
            out.push(self.cheapest());
        }
        out.sort_by(|a, b| self.quotes[*a].price.total_cmp(&self.quotes[*b].price));
        out
    }

    /// Every stock, the furthest moved first, as a share of its price.
    pub fn movers(&self) -> Vec<usize> {
        let mut out: Vec<usize> = (0..self.quotes.len()).collect();
        out.sort_by(|a, b| self.quotes[*b].pct().abs().total_cmp(&self.quotes[*a].pct().abs()));
        out
    }

    /// The `n` furthest up (or down), the furthest first; only those that went that way.
    pub fn leaders(&self, n: usize, up: bool) -> Vec<usize> {
        let mut out: Vec<usize> = (0..self.quotes.len()).filter(|i| if up { self.quotes[*i].way() == Way::Up } else { self.quotes[*i].way() == Way::Down }).collect();
        out.sort_by(|a, b| if up { self.quotes[*b].pct().total_cmp(&self.quotes[*a].pct()) } else { self.quotes[*a].pct().total_cmp(&self.quotes[*b].pct()) });
        out.truncate(n);
        out
    }

    /// What's halted.
    pub fn halted(&self) -> Vec<usize> {
        (0..self.quotes.len()).filter(|i| self.quotes[*i].halted).collect()
    }

    /// How many went up, and how many down: the bulls' score and the bears'.
    pub fn score(&self) -> (usize, usize) {
        (self.quotes.iter().filter(|q| q.way() == Way::Up).count(), self.quotes.iter().filter(|q| q.way() == Way::Down).count())
    }

    /// The clock as New York has it, on twelve hours: 4:20.
    pub fn clock(&self) -> String {
        let (h, m) = (self.minute / 60, self.minute % 60);
        format!("{}:{m:02}", (h + 11) % 12 + 1)
    }

    /// Friday: the rant is the week ahead.
    pub fn friday(&self) -> bool {
        self.weekday == 4
    }
}

/// A number from a number, the same every time.
pub(super) fn hash(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^ (x >> 16)
}

pub(super) fn hash2(a: u32, b: u32) -> u32 {
    hash(a.wrapping_mul(0x9e37_79b9) ^ hash(b))
}

/// From -1 to 1, smoothly, along `x`: a value at each whole number, eased between.
fn noise(seed: u32, x: f64) -> f32 {
    let i = x.floor();
    let f = (x - i) as f32;
    let at = |n: f64| (hash2(seed, n as i64 as u32) as f32 / u32::MAX as f32) * 2.0 - 1.0;
    let k = f * f * (3.0 - 2.0 * f);
    at(i) + (at(i + 1.0) - at(i)) * k
}

/// Days since 1970 to a date (Howard Hinnant's way).
fn civil(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

/// A date to days since 1970.
fn days(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = if m > 2 { m - 3 } else { m + 9 };
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The first Sunday on or after day `d` (1970-01-04 was one).
fn sunday_from(d: i64) -> i64 {
    d + (7 - (d - 3).rem_euclid(7)) % 7
}

/// New York's offset from UTC at `ms`, in minutes: daylight time from the second Sunday of March at 2:00 (7:00 UTC) to the
/// first Sunday of November at 2:00 (6:00 UTC), as it's been since 2007.
pub(super) fn ny_offset(ms: i64) -> i64 {
    const DAY: i64 = 86_400_000;
    const HOUR: i64 = 3_600_000;
    let (y, ..) = civil(ms.div_euclid(DAY));
    let start = (sunday_from(days(y, 3, 1)) + 7) * DAY + 7 * HOUR;
    let end = sunday_from(days(y, 11, 1)) * DAY + 6 * HOUR;
    if (start..end).contains(&ms) { -240 } else { -300 }
}

/// Where the market is at `ms`: its clock (the minutes it's been open since 1970, counting only the session's), the clock at
/// the last close before that, whether it's open, New York's minute of the day and its weekday (0 Monday).
fn session(ms: i64) -> (f64, f64, bool, i64, i64) {
    const OPEN: i64 = 570;
    const LONG: i64 = 390;
    let local = ms + ny_offset(ms) * 60_000;
    let day = local.div_euclid(86_400_000);
    let minute = local.rem_euclid(86_400_000) / 60_000;
    let seconds = local.rem_euclid(60_000) as f64 / 60_000.0;
    // Weeks from the Monday before 1970 (29 December 1969).
    let (weeks, weekday) = ((day + 3).div_euclid(7), (day + 3).rem_euclid(7));
    let traded = weeks * 5 + weekday.min(5);
    let at = |d: i64| (d * LONG) as f64;
    let (now, before, open) = if weekday >= 5 || minute < OPEN {
        (at(traded), at(traded - 1), false)
    } else if minute >= OPEN + LONG {
        (at(traded + 1), at(traded), false)
    } else {
        (at(traded) + (minute - OPEN) as f64 + seconds, at(traded), true)
    };
    (now, before, open, minute, weekday)
}

/// A stock's price at market minute `tau`: its base, moved by weeks, days, hours and minutes of noise (held down on a flat day),
/// and by what the days have done to it (`i`, None for an index).
fn price(stock: &Stock, i: Option<usize>, seed: u32, tau: f64) -> f32 {
    let layers = [(2730.0, 0.55), (390.0, 0.3), (60.0, 0.15), (8.0, 0.06), (1.5, 0.02)];
    let k = calm(tau);
    let wander: f32 = layers.iter().enumerate().map(|(n, (period, weight))| weight * if n > 0 { k } else { 1.0 } * noise(hash2(seed, n as u32), tau / period)).sum();
    // What the days did, eased off toward 0.35 either way: no pile of them takes a stock off the chart.
    let moved = 0.35 * (moves(i, tau) / 0.35).tanh();
    (stock.base * (stock.vol * wander + moved).exp()).max(0.01)
}

fn quote(stock: &Stock, i: Option<usize>, seed: u32, now: f64, before: f64) -> Quote {
    let stopped = i.and_then(|i| halted(i, now));
    let (p, b) = (price(stock, i, seed, stopped.unwrap_or(now)), price(stock, i, seed, before));
    // As a price is shown: two places, so that the change is what the two shown prices make.
    let round = |v: f32| (v * 100.0).round() / 100.0;
    Quote { sym: stock.sym, price: round(p), change: round(p) - round(b), halted: stopped.is_some() }
}

/// The market at `ms` since 1970.
pub(super) fn snapshot(ms: i64) -> Snapshot {
    let (now, before, open, minute, weekday) = session(ms);
    let seeded = |s: &Stock| s.sym.bytes().fold(0x5eed_u32, |h, b| hash2(h, u32::from(b)));
    // The session it's about: today's while it's open, and the last one while it's shut.
    let day = ((now - 0.5) / LONG).floor() as i64;
    Snapshot {
        quotes: STOCKS.iter().enumerate().map(|(i, s)| quote(s, Some(i), seeded(s), now, before)).collect(),
        indices: INDICES.iter().map(|s| quote(s, None, seeded(s), now, before)).collect(),
        open,
        minute,
        weekday,
        day,
        mood: mood(day),
        deals: Vec::new(),
    }
}

/// A price as the ticker shows it: two places.
pub(super) fn price_text(p: f32) -> String {
    format!("{p:.2}")
}

/// A change as the ticker shows it, without its sign (the arrow is that), and without a nought before the point: .69, 1.25.
pub(super) fn change_text(c: f32) -> String {
    let s = format!("{:.2}", c.abs());
    s.strip_prefix('0').map_or(s.clone(), str::to_string)
}

/// An index's change, as wide as it needs and no wider: 312, 42, 6.9.
pub(super) fn index_change(c: f32) -> String {
    let a = c.abs();
    if a >= 10.0 { format!("{a:.0}") } else { format!("{a:.1}") }
}

/// An index's level, whole, with its thousands marked: 43,120.
pub(super) fn index_level(p: f32) -> String {
    let n = p.round() as i64;
    if n >= 1000 { format!("{},{:03}", n / 1000, n % 1000) } else { format!("{p:.2}") }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MINUTE: i64 = 60_000;

    /// A UTC time.
    fn utc(y: i64, m: i64, d: i64, h: i64, min: i64) -> i64 {
        days(y, m, d) * 86_400_000 + h * 3_600_000 + min * MINUTE
    }

    #[test]
    fn new_york_keeps_daylight_time_from_march_to_november() {
        // 2026: from Sunday 8 March, 7:00 UTC, to Sunday 1 November, 6:00 UTC.
        assert_eq!(ny_offset(utc(2026, 3, 8, 6, 59)), -300);
        assert_eq!(ny_offset(utc(2026, 3, 8, 7, 0)), -240);
        assert_eq!(ny_offset(utc(2026, 11, 1, 5, 59)), -240);
        assert_eq!(ny_offset(utc(2026, 11, 1, 6, 0)), -300);
        assert_eq!(ny_offset(utc(2026, 7, 4, 12, 0)), -240);
        assert_eq!(ny_offset(utc(2026, 12, 25, 12, 0)), -300);
        // And other years: 2027's begins on 14 March.
        assert_eq!(ny_offset(utc(2027, 3, 14, 6, 59)), -300);
        assert_eq!(ny_offset(utc(2027, 3, 14, 7, 0)), -240);
        assert_eq!(civil(days(2026, 11, 28)), (2026, 11, 28));
    }

    #[test]
    fn the_market_is_open_on_weekdays_from_half_past_nine_to_four_new_york_time() {
        // Friday 27 November 2026: EST, so 14:30 UTC is 9:30.
        let open = |ms: i64| snapshot(ms).open;
        assert!(!open(utc(2026, 11, 27, 14, 29)));
        assert!(open(utc(2026, 11, 27, 14, 30)));
        assert!(open(utc(2026, 11, 27, 20, 59)));
        assert!(!open(utc(2026, 11, 27, 21, 0)));
        assert!(!open(utc(2026, 11, 28, 16, 0)), "Saturday");
        let s = snapshot(utc(2026, 11, 27, 21, 20));
        assert_eq!((s.clock(), s.friday()), ("4:20".to_string(), true));
    }

    #[test]
    fn prices_move_in_session_and_hold_when_it_is_shut() {
        let friday = snapshot(utc(2026, 11, 27, 21, 5));
        let saturday = snapshot(utc(2026, 11, 28, 18, 0));
        let monday_early = snapshot(utc(2026, 11, 30, 13, 0));
        assert_eq!(friday.quotes, saturday.quotes, "the weekend shows Friday's close");
        assert_eq!(friday.quotes, monday_early.quotes, "and so does Monday until the bell");
        let a = snapshot(utc(2026, 11, 30, 15, 0));
        let b = snapshot(utc(2026, 11, 30, 15, 30));
        assert_ne!(a.quotes, b.quotes, "open, it moves");
        assert_eq!(a.quotes, snapshot(utc(2026, 11, 30, 15, 0)).quotes, "and the same moment is always the same");
        // Monday's change is from Friday's close.
        for (q, f) in a.quotes.iter().zip(&friday.quotes) {
            assert!((q.price - q.change - f.price).abs() < 0.011, "{q:?} against {f:?}");
        }
    }

    #[test]
    fn prices_stay_sensible_over_a_year() {
        let start = utc(2026, 1, 5, 15, 0);
        let mut moved_far = 0;
        for day in 0..365 {
            let s = snapshot(start + day * 86_400_000);
            for (q, stock) in s.quotes.iter().zip(&STOCKS) {
                assert!(q.price >= 0.01 && q.price < stock.base * 4.0 && q.price > stock.base / 4.0, "{q:?}");
                assert!(q.pct().abs() < 60.0, "{q:?}");
            }
            moved_far += usize::from(s.quotes[s.mover()].pct().abs() > 5.0);
            assert!(s.score().0 + s.score().1 <= STOCKS.len());
        }
        assert!(moved_far > 30, "something moves more than 5% on a good few days: {moved_far}");
    }

    #[test]
    fn a_year_has_every_kind_of_day_and_its_halts_and_squeezes_do_what_they_say() {
        let mut kinds = std::collections::HashSet::new();
        let (mut flat, mut crash) = (Vec::new(), Vec::new());
        for day in 14_000..14_260 {
            let mood = mood(day);
            kinds.insert(std::mem::discriminant(&mood));
            // At the close: how far everything went.
            let tau = (day + 1) as f64 * LONG - 0.5;
            let moved: f32 = (0..STOCKS.len()).map(|i| (moves(Some(i), tau) - moves(Some(i), day as f64 * LONG)).abs()).sum::<f32>() / STOCKS.len() as f32;
            match mood {
                Mood::Flat => flat.push(moved),
                Mood::Crash => crash.push(moved),
                Mood::Squeeze(k) => {
                    assert_eq!(STOCKS[k].sector, Meme);
                    let gone = moves(Some(k), tau) - moves(Some(k), day as f64 * LONG);
                    assert!(gone > 0.12, "squeezed: {gone}");
                    let h = halts(day);
                    assert_eq!(h.len(), 3, "the day's halt, and the squeeze's two");
                    let (_, from, to) = h[1];
                    let at = day as f64 * LONG;
                    assert_eq!(halted(k, at + from + 1.0), Some(at + from));
                    assert_eq!(halted(k, at + to + 0.5), None);
                }
                _ => {}
            }
        }
        assert_eq!(kinds.len(), 8, "every kind of day in a year");
        let mean = |v: &[f32]| v.iter().sum::<f32>() / v.len().max(1) as f32;
        assert!(mean(&flat) * 3.0 < mean(&crash), "a flat day's flat: {} against {}", mean(&flat), mean(&crash));
        // A halted stock's price holds, and the ticker's told.
        let day = 14_100;
        let (s, from, _) = halts(day)[0];
        let at = day as f64 * LONG + from;
        let st = &STOCKS[s];
        let seed = st.sym.bytes().fold(0x5eed_u32, |h, b| hash2(h, u32::from(b)));
        let q = quote(st, Some(s), seed, at + 5.0, at - 100.0);
        assert!(q.halted);
        assert_eq!(q.price, (price(st, Some(s), seed, at) * 100.0).round() / 100.0);
    }

    #[test]
    fn what_the_ticker_says_is_short() {
        assert_eq!(change_text(0.69), ".69");
        assert_eq!(change_text(-1.25), "1.25");
        assert_eq!(price_text(4.2), "4.20");
        assert_eq!(index_change(312.4), "312");
        assert_eq!(index_change(-6.94), "6.9");
        assert_eq!(index_level(43_120.4), "43,120");
        assert_eq!(index_level(420.69), "420.69");
        let q = Quote { sym: "X", price: 10.0, change: 0.004, halted: false };
        assert_eq!(q.way(), Way::Unch);
    }
}
