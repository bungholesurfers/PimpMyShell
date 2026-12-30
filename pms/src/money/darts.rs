//! THE DARTBOARD: the old saw that a dart picks stocks as well as an expert does, taken at its word. A dartboard of the day's
//! stocks, ten of them round it; three darts thrown, two landing on stocks (each popped out, how it did), the third straight at
//! the camera, which cracks: MISS! Then the scoreboard, DARTS against EXPERTS (the stocks the experts said to buy, this loop), the
//! numbers rolling up; who won, stamped; and Max at the desk, with his new fund manager. Everything's said by the cues (cue.rs).

use super::calls::shuffled;
use super::cue::{self, Cue, Hit, cue};
use super::draw::{Img, Role, role, text, width};
use super::market::{Quote, Way, hash2};
use super::mograph::{WHITE, angle, crack, ease_out, pen, sunburst, through};
use super::package::{self as pk, Lay};
use super::show::{self, Ctx, Episode, Look, Said};
use super::studio::{Arms, Mouth, Pose};
use crate::lang::money as t;

/// How long it is.
pub(super) const LONG: i64 = 15_000;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Shot {
    Card,
    Board,
    Score,
    Verdict,
    Max,
}

const CUES: [Cue<Shot>; 20] = [
    cue(0, Shot::Card, 60, Hit::Cut),
    cue(100, Shot::Card, 60, Hit::Slam),
    cue(400, Shot::Card, 60, Hit::Slam),
    cue(1200, Shot::Card, 15, Hit::Calm),
    cue(2500, Shot::Board, 15, Hit::Flash),
    cue(3000, Shot::Board, 60, Hit::Cut),
    cue(3300, Shot::Board, 15, Hit::Slam),
    cue(4800, Shot::Board, 60, Hit::Cut),
    cue(5100, Shot::Board, 15, Hit::Slam),
    cue(6600, Shot::Board, 60, Hit::Cut),
    cue(6900, Shot::Board, 15, Hit::Slam),
    cue(8400, Shot::Score, 15, Hit::Flash),
    cue(8600, Shot::Score, 60, Hit::Calm),
    cue(9800, Shot::Score, 15, Hit::Calm),
    cue(11_000, Shot::Verdict, 15, Hit::Flash),
    cue(11_200, Shot::Verdict, 15, Hit::Slam),
    cue(12_600, Shot::Max, 30, Hit::Flash),
    cue(12_700, Shot::Max, 60, Hit::Cut),
    cue(12_800, Shot::Max, 30, Hit::Calm),
    cue(14_900, Shot::Max, 60, Hit::Cut),
];

/// When the scoreboard's numbers roll, from its start, and how long; when the strap's up over Max (its cues' first cut, to the
/// end).
const ROLL: (i64, i64) = (200, 1200);
const STRAP: (i64, i64) = (12_700, LONG - 12_700);

/// How many stocks the board has round it.
const WEDGES: usize = 10;

/// The loop's board: its stocks, round it from the top, and which two the darts land on.
fn board_of(ep: &Episode) -> (Vec<usize>, [usize; 2]) {
    let stocks: Vec<usize> = shuffled((0..ep.snap.quotes.len()).collect(), ep.seed ^ 0xda27).into_iter().take(WEDGES).collect();
    let a = (hash2(ep.seed, 0xda) as usize) % WEDGES;
    let b = (a + 1 + (hash2(ep.seed, 0xdb) as usize) % (WEDGES - 1)) % WEDGES;
    (stocks, [a, b])
}

/// How the darts did and how the experts did: each an average of their stocks' changes, in percent. The experts' are the stocks
/// their sources said to buy in the loop's round, or the TV guy's pick if they said to buy none.
fn scores(ep: &Episode) -> (f32, f32) {
    let (stocks, hits) = board_of(ep);
    let darts = hits.iter().map(|h| ep.snap.quotes[stocks[*h]].pct()).sum::<f32>() / 2.0;
    let buys: Vec<f32> = ep.calls.iter().filter(|c| c.said == Said::Buy).map(|c| ep.snap.quotes[c.stock].pct()).collect();
    let experts = if buys.is_empty() { ep.snap.quotes[ep.inverse.0].pct() } else { buys.iter().sum::<f32>() / buys.len() as f32 };
    (darts, experts)
}

pub(super) fn pace(ms: i64) -> u32 {
    cue::pace(&CUES, ms)
}

pub(super) fn look(ms: i64, ep: &Episode, lay: &Lay) -> Look {
    let (shot, _) = cue::shot(&CUES, ms);
    let max = shot == Shot::Max;
    Look { ticker: true, top_bar: max && lay.two, live: false, bug: max, shake: cue::jolt(&CUES, ms, 2 * lay.u, ep.seed), sink: 0 }
}

/// Where the board is in the rows above `rows`: its middle and how far its edge is.
fn where_board(lay: &Lay, rows: i32) -> (f32, f32, f32) {
    let r = rows as f32 * 0.42;
    let left = if lay.fine() { lay.left as f32 } else { lay.u as f32 };
    (left + r, rows as f32 * 0.52, r)
}

/// The board, turned by `spin`: its wedges red and green on cream, its bull's eye, and on a feed its stocks round its rim.
fn board(img: &mut Img, lay: &Lay, (cx, cy, r): (f32, f32, f32), spin: f32, names: &[&str]) {
    let n = WEDGES as f32;
    let (x0, x1) = ((cx - r).floor() as i32, (cx + r).ceil() as i32);
    let (y0, y1) = ((cy - r).floor() as i32, (cy + r).ceil() as i32);
    for y in y0..=y1 {
        for x in x0..=x1 {
            let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
            let d = (dx * dx + dy * dy).sqrt() / r;
            if d >= 1.0 {
                continue;
            }
            let a = (angle(dy, dx) + std::f32::consts::FRAC_PI_2 - spin).rem_euclid(std::f32::consts::TAU);
            let wedge = (a / std::f32::consts::TAU * n) as usize % WEDGES;
            let c = match d {
                _ if d < 0.08 => [200, 20, 20],
                _ if d < 0.16 => [30, 140, 60],
                _ if d > 0.92 => [20, 20, 20],
                _ if (0.55..0.63).contains(&d) || d > 0.84 => {
                    if wedge.is_multiple_of(2) { [200, 30, 30] } else { [30, 140, 60] }
                }
                _ => {
                    if wedge.is_multiple_of(2) { [20, 20, 24] } else { [236, 226, 196] }
                }
            };
            img.set(x, y, c);
        }
    }
    // The stocks round it, where there's room to read them.
    if lay.fine() {
        let _ticker = role(Role::Ticker);
        let d = lay.t;
        for (i, name) in names.iter().enumerate() {
            let a = (i as f32 + 0.5) / n * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2 + spin;
            let (tx, ty) = (cx + r * 0.74 * a.cos(), cy + r * 0.74 * a.sin());
            let w = width(name, d);
            img.rect_mix(tx as i32 - w / 2 - d, ty as i32 - 3 * d, w + 2 * d, 6 * d, [0, 0, 0], 0.55);
            text(img, name, tx as i32 - w / 2, ty as i32 - 5 * d / 2, d, WHITE);
        }
    }
}

/// Where on the board wedge `i` is hit, a little way out from its middle.
fn spot(board: (f32, f32, f32), i: usize) -> (f32, f32) {
    let (cx, cy, r) = board;
    let a = (i as f32 + 0.5) / WEDGES as f32 * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
    (cx + r * 0.45 * a.cos(), cy + r * 0.45 * a.sin())
}

/// A dart, its tip at (`x`, `y`), `long` from tip to its flights, coming in from the lower right.
fn dart(img: &mut Img, (x, y): (f32, f32), long: f32, u: i32) {
    let tail = (x + long * 0.8, y + long * 0.6);
    pen(img, &[(x, y), tail], 1.0, (u as f32 * 0.4).max(0.6), [190, 196, 210]);
    let (fx, fy) = (x + long * 0.7, y + long * 0.52);
    super::draw::fill(img, &[(fx, fy), (tail.0 + long * 0.1, tail.1 - long * 0.25), (tail.0, tail.1)], [230, 30, 40]);
    super::draw::fill(img, &[(fx, fy), (tail.0 - long * 0.25, tail.1 + long * 0.08), (tail.0, tail.1)], [230, 30, 40]);
}

/// A quote as the darts' list has it, `d` pixels a dot: its symbol, and its change in its color, on two lines from `y`, at `x`.
fn hit_line(img: &mut Img, q: &Quote, x: i32, y: i32, d: i32) {
    let _ticker = role(Role::Ticker);
    let pct = q.pct().abs();
    let (said, c) = match q.way() {
        Way::Up => (format!("▲{pct:.1}%"), [40, 230, 80]),
        Way::Down => (format!("▼{pct:.1}%"), [255, 70, 60]),
        Way::Unch => (t::UNCH.t().to_string(), [160, 166, 180]),
    };
    img.rect(x - d, y - d, (width(q.sym, d).max(width(&said, d)) + 2 * d).max(1), 14 * d, [8, 12, 30]);
    text(img, q.sym, x, y, d, WHITE);
    text(img, &said, x, y + 7 * d, d, c);
}

pub(super) fn draw(c: &mut Ctx, img: &mut Img, ms: i64, rows: i32) {
    let lay = c.lay;
    let ep = c.ep;
    let (shot, at) = cue::shot(&CUES, ms);
    let (stocks, hits) = board_of(ep);
    let names: Vec<&str> = stocks.iter().map(|s| ep.snap.quotes[*s].sym).collect();
    match shot {
        Shot::Card => {
            img.rect_v(0, 0, lay.w, rows, [20, 50, 30], [4, 14, 8]);
            let r = rows as f32 * 0.55;
            board(img, &lay, (lay.w as f32 / 2.0, rows as f32 / 2.0, r), at as f32 * 0.002, &[]);
            img.rect_mix(0, 0, lay.w, rows, [0, 0, 0], 0.4);
            cue::title_card(img, &lay, rows, at, [(t::DARTS_1.t(), 2), (t::DARTS_2.t(), 3)], &cue::hits(&CUES, ms, Hit::Slam));
        }
        Shot::Board => {
            img.rect_v(0, 0, lay.w, rows, [24, 60, 36], [6, 20, 10]);
            let b = where_board(&lay, rows);
            board(img, &lay, b, 0.0, &names);
            let throws = cue::hits(&CUES, ms, Hit::Cut);
            let lands = cue::hits(&CUES, ms, Hit::Slam);
            let long = b.2 * 0.5;
            // The list of what's been hit, at the right.
            let list_x = (b.0 + b.2) as i32 + 3 * lay.t;
            let d = if lay.fine() { 2 * lay.t } else { lay.u };
            for (i, h) in hits.iter().enumerate() {
                let Some(land) = lands.get(i).copied() else { continue };
                if at >= land {
                    dart(img, spot(b, *h), long, lay.u);
                    hit_line(img, &ep.snap.quotes[stocks[*h]], list_x, rows / 5 + i as i32 * 17 * d, d);
                } else if let Some(throw) = throws.get(i).copied().filter(|th| at >= *th) {
                    // In flight: from the lower right, bigger as it's nearer the camera.
                    let k = ease_out(through(at - throw, land - throw));
                    let to = spot(b, *h);
                    let from = (lay.w as f32 * 1.1, rows as f32 * 1.2);
                    dart(img, (from.0 + (to.0 - from.0) * k, from.1 + (to.1 - from.1) * k), long * (3.0 - 2.0 * k), lay.u);
                }
            }
            // The third: at the camera.
            if let (Some(throw), Some(land)) = (throws.get(2).copied(), lands.get(2).copied()) {
                if (throw..land).contains(&at) {
                    let k = through(at - throw, land - throw);
                    dart(img, (b.0 + (lay.w as f32 / 2.0 - b.0) * k, b.1 - rows as f32 * 0.1 * k), long * (0.6 + 6.0 * k * k), lay.u);
                } else if at >= land {
                    crack(img, lay.w / 2, rows / 2, rows as f32 * 0.8, 1.0, ep.seed ^ 0xc7);
                    cue::stamps(img, &lay, cue::clear(&lay), rows, t::DARTS_MISS.t(), rows / 2, 2, at - land, 0);
                }
            }
        }
        Shot::Score => {
            show::board(img, lay.w, rows, lay.u);
            show::lamps(img, lay.w, rows, lay.u, at, [255, 180, 30]);
            let (darts, experts) = scores(ep);
            let k = through(at - ROLL.0, ROLL.1);
            let _ticker = role(Role::Ticker);
            let half = lay.w / 2;
            let (left_half, right_half) = (half - lay.left, if lay.fine() { lay.right - half } else { half });
            let at_left = |s: &str, d: i32| lay.left + (left_half - width(s, d)) / 2;
            let at_right = |s: &str, d: i32| half + (right_half - width(s, d)) / 2;
            let top = (lay.top + lay.u).max(3 * lay.u);
            let (la, lb) = (t::DARTS_DARTS.t(), t::DARTS_EXPERTS.t());
            text(img, la, at_left(la, lay.u), top, lay.u, [255, 236, 80]);
            text(img, lb, at_right(lb, lay.u), top, lay.u, [160, 200, 255]);
            // Each in its half with room either side, in its color: its sign too, where that goes.
            let room = left_half.min(right_half) - 4 * lay.u;
            let big = if lay.two { 3 } else { 2 } * lay.u;
            let signed = |v: f32| if v >= 0.0 { format!("+{:.1}", v.abs()) } else { format!("-{:.1}", v.abs()) };
            let fits = |s: &str| width(s, big) <= room;
            let (a, b) = if fits(&signed(darts)) && fits(&signed(experts)) { (signed(darts), signed(experts)) } else { (format!("{:.1}", darts.abs()), format!("{:.1}", experts.abs())) };
            let step = if lay.fine() { 1 } else { lay.u };
            let mut d = big;
            while d > step && width(&a, d).max(width(&b, d)) > room {
                d -= step;
            }
            let y = top + 7 * lay.u;
            let color = |v: f32| if v >= 0.0 { [40, 230, 80] } else { [255, 70, 60] };
            show::rolled(img, &a, at_left(&a, d), y, d, color(darts), k);
            show::rolled(img, &b, at_right(&b, d), y, d, color(experts), k);
            img.rect(half, 3 * lay.u, lay.u.max(1), rows - 6 * lay.u, [60, 60, 70]);
        }
        Shot::Verdict => {
            let (darts, experts) = scores(ep);
            let won = darts > experts;
            let (c1, c2) = if won { ([40, 200, 80], [10, 90, 30]) } else { ([120, 124, 140], [50, 52, 64]) };
            sunburst(img, lay.w as f32 / 2.0, rows as f32 / 2.0, 14.0, super::show::steps(at) * 0.03, c1, c2, 0, rows);
            if let Some(slam_at) = cue::hits(&CUES, ms, Hit::Slam).first() {
                let said = if won { t::DARTS_WIN.t() } else { t::DARTS_LOSE.t() };
                cue::stamps(img, &lay, cue::clear(&lay), rows, said, rows / 2, 2, at - slam_at, 300);
            }
        }
        Shot::Max => {
            let key = |t: i64| {
                let beat = t.div_euclid(240);
                let arms = [Arms::WindUp, Arms::PointYou, Arms::Up, Arms::Wide][beat.rem_euclid(4) as usize];
                Pose { lean: (beat.rem_euclid(3) as i8) - 1, ..Pose::of(arms, if (t / 133) % 2 == 0 { Mouth::Grin } else { Mouth::Yell }) }
            };
            show::desk(c, img, rows, at, 2400, 1.35, key);
            if let Some(k) = pk::slide(ms - STRAP.0, STRAP.1) {
                pk::headline(img, &lay, rows - pk::headline_tall(&lay) - lay.t, [t::DARTS_STRAP_1.t(), t::DARTS_STRAP_2.t()], k, ep.seed);
            }
        }
    }
    cue::wash(img, &CUES, ms);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_dartboard_is_its_cues_and_its_darts_land_on_two_of_its_stocks() {
        cue::check::cues("darts", &CUES, LONG);
        for n in 700..720 {
            let ep = Episode::new(n);
            let (stocks, hits) = board_of(&ep);
            assert_eq!(stocks.len(), WEDGES);
            assert_eq!(stocks.iter().collect::<std::collections::HashSet<_>>().len(), WEDGES, "no stock twice on the board");
            assert_ne!(hits[0], hits[1]);
            let (a, b) = scores(&ep);
            assert!(a.is_finite() && b.is_finite());
        }
        // Three throws and three landings in the board's shot, in turn.
        let throws = cue::hits(&CUES, 2600, Hit::Cut);
        let lands = cue::hits(&CUES, 2600, Hit::Slam);
        assert_eq!((throws.len(), lands.len()), (3, 3));
        assert!(throws.iter().zip(&lands).all(|(a, b)| a < b));
    }
}
