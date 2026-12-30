//! HOSTILE TAKEOVERS: what the PC's own programs have done to its memory lately, as deals between companies (deals.rs). Each is announced as
//! deals were in the papers of the time, on a tombstone: black on cream, a border round it, "a matter of record only", and at its foot what the
//! shareholders were told. Then it's stamped with what it is, in red ink. Max has the last word at the desk, and he's wrong: buy the biggest of them.
//! The figures are true. Nothing's known yet, just after a start: it's a quiet period.

use super::cue::{self, Cue, Hit, cue};
use super::deals::{Deal, How};
use super::draw::{Img, Rgb, Role, role, text, width};
use super::market::hash2;
use super::mograph::{ease_out, through};
use super::package::{self as pk, Lay};
use super::show::{self, Ctx, Episode, Look};
use super::studio::{Arms, Mouth, Pose};
use crate::lang::money as t;

/// How long it is.
pub(super) const LONG: i64 = 19_000;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Shot {
    Card,
    /// The first deal, the second or the third.
    Deal(u8),
    Max,
}

const CUES: [Cue<Shot>; 19] = [
    cue(0, Shot::Card, 60, Hit::Cut),
    cue(100, Shot::Card, 60, Hit::Slam),
    cue(500, Shot::Card, 60, Hit::Slam),
    cue(1300, Shot::Card, 15, Hit::Calm),
    cue(2500, Shot::Deal(0), 60, Hit::Flash),
    cue(4100, Shot::Deal(0), 15, Hit::Calm),
    cue(4700, Shot::Deal(0), 15, Hit::Slam),
    cue(6900, Shot::Deal(1), 60, Hit::Flash),
    cue(8500, Shot::Deal(1), 15, Hit::Calm),
    cue(9100, Shot::Deal(1), 15, Hit::Slam),
    cue(11_300, Shot::Deal(2), 60, Hit::Flash),
    cue(12_900, Shot::Deal(2), 15, Hit::Calm),
    cue(13_500, Shot::Deal(2), 15, Hit::Slam),
    cue(15_700, Shot::Max, 30, Hit::Flash),
    cue(15_900, Shot::Max, 60, Hit::Cut),
    cue(16_100, Shot::Max, 30, Hit::Calm),
    cue(18_800, Shot::Max, 60, Hit::Cut),
    cue(18_900, Shot::Max, 30, Hit::Calm),
    cue(18_950, Shot::Max, 30, Hit::Calm),
];

/// When a deal's figure rolls, from its start, and how long; when the strap's up over Max.
const ROLL: (i64, i64) = (300, 1200);
const STRAP: (i64, i64) = (15_900, LONG - 15_900);

const PAPER: Rgb = [244, 238, 220];
const INK: Rgb = [16, 14, 20];
const FAINT: Rgb = [96, 90, 84];
const NEWSPRINT: Rgb = [168, 162, 148];
const STAMP: Rgb = [226, 24, 34];
/// How big the stamp's letters are in the pop-out, in pixels a dot.
const STAMP_BIG: i32 = 8;

/// What's said of a deal: what the company did, what the shareholders were told, what it's stamped, and what the ticker says.
struct Words {
    did: t::Id,
    told: t::Id,
    stamp: t::Id,
    news: t::Id,
}

fn words(how: How) -> Words {
    match how {
        How::Acquires => Words { did: t::DEAL_ACQUIRES, told: t::TOLD_ACQUIRES, stamp: t::STAMP_ACQUIRES, news: t::NEWS_ACQUIRES },
        How::Divests => Words { did: t::DEAL_DIVESTS, told: t::TOLD_DIVESTS, stamp: t::STAMP_DIVESTS, news: t::NEWS_DIVESTS },
        How::Public => Words { did: t::DEAL_PUBLIC, told: t::TOLD_PUBLIC, stamp: t::STAMP_PUBLIC, news: t::NEWS_PUBLIC },
        How::Liquidated => Words { did: t::DEAL_LIQUIDATED, told: t::TOLD_LIQUIDATED, stamp: t::STAMP_LIQUIDATED, news: t::NEWS_LIQUIDATED },
        How::Holds => Words { did: t::DEAL_HOLDS, told: t::TOLD_HOLDS, stamp: t::STAMP_HOLDS, news: t::NEWS_HOLDS },
    }
}

/// The deals as the ticker has them.
pub(super) fn headlines(deals: &[Deal]) -> Vec<String> {
    deals.iter().map(|d| words(d.how).news.with(&[("who", &d.who), ("n", &d.mb)])).collect()
}

/// Who Max says to buy: the biggest that's still there.
fn buy(deals: &[Deal]) -> Option<&Deal> {
    deals.iter().filter(|d| d.how != How::Liquidated).max_by_key(|d| d.mb)
}

pub(super) fn pace(ms: i64) -> u32 {
    cue::pace(&CUES, ms)
}

pub(super) fn look(ms: i64, ep: &Episode, lay: &Lay) -> Look {
    let (shot, _) = cue::shot(&CUES, ms);
    let max = shot == Shot::Max;
    Look { ticker: true, top_bar: max && lay.two, live: false, bug: max, shake: cue::jolt(&CUES, ms, 2 * lay.u, ep.seed), sink: 0 }
}

/// As big as `said` goes in `room` pixels, in pixels a dot, to at most `most`.
fn fit(lay: &Lay, said: &str, room: i32, most: i32) -> i32 {
    let step = if lay.fine() { 1 } else { lay.u };
    let mut d = most.max(step);
    while d > step && width(said, d) > room {
        d -= step;
    }
    d
}

/// `said` cut to what goes in `room` pixels at `d` pixels a dot.
fn cut(said: &str, room: i32, d: i32) -> String {
    let mut said = said.to_string();
    while width(&said, d) > room && said.pop().is_some() {}
    said.trim_end().to_string()
}

/// So many MB, as a figure of at most four digits.
fn amount(mb: u32) -> String {
    if mb < 10_000 { format!("{mb} MB") } else { format!("{:.1} GB", f64::from(mb) / 1024.0) }
}

/// The page the notice is in: columns of newsprint, too small to read.
fn newspaper(img: &mut Img, lay: &Lay, rows: i32, seed: u32) {
    img.rect(0, 0, lay.w, rows, NEWSPRINT);
    let (wide, gap, line) = (92, 12, 6);
    for col in 0..=lay.w / (wide + gap) {
        for row in 0..rows / line {
            // Some lines are a paragraph's last, and the one after it's left out.
            let h = |row: i32| hash2(seed ^ col as u32, row as u32);
            let last = |row: i32| h(row).is_multiple_of(7);
            let long = if last(row) { wide * (20 + (h(row) >> 8) as i32 % 60) / 100 } else { wide };
            if row == 0 || !last(row - 1) {
                img.rect(4 + col * (wide + gap), row * line + 2, long, 2, [134, 128, 116]);
            }
        }
    }
}

/// `said` stamped on paper, `since` ms ago, its middle at `cx`, `cy`: red ink from a rubber stamp, a box round it, askew, and what's under it
/// read through it. It comes down from close to the eye.
fn inked(img: &mut Img, said: &str, (cx, cy): (i32, i32), d: i32, since: i64) {
    if since < 0 {
        return;
    }
    // The stamp itself, black on white.
    let _shout = role(Role::Shout);
    let (pad, line) = (d * 2, (d / 2).max(2));
    let (w, h) = (width(said, d) + 2 * pad, 5 * d + 2 * pad);
    let mut stamp = Img::new(w as usize, h as usize);
    stamp.fill([255, 255, 255]);
    for (by, wide) in [(0, line), (line + 2, 1)] {
        stamp.rect(by, by, w - 2 * by, h - 2 * by, [0, 0, 0]);
        stamp.rect(by + wide, by + wide, w - 2 * (by + wide), h - 2 * (by + wide), [255, 255, 255]);
    }
    text(&mut stamp, said, pad, pad, d, [0, 0, 0]);
    let k = through(since, 130);
    let (size, ink) = (1.0 + 0.9 * (1.0 - k), 0.95 * k);
    let (s, c) = (-0.16_f32).sin_cos();
    let reach = ((w + h) as f32 * size / 2.0) as i32 + 1;
    let at = |x: i32, y: i32| if x < 0 || y < 0 || x >= w || y >= h { 0.0 } else { 1.0 - f32::from(stamp.get(x, y)[0]) / 255.0 };
    for y in (cy - reach).max(0)..(cy + reach).min(img.h as i32) {
        for x in (cx - reach).max(0)..(cx + reach).min(img.w as i32) {
            let (dx, dy) = ((x - cx) as f32 / size, (y - cy) as f32 / size);
            let (sx, sy) = (dx * c + dy * s + w as f32 / 2.0 - 0.5, dy * c - dx * s + h as f32 / 2.0 - 0.5);
            let (ix, iy, fx, fy) = (sx.floor() as i32, sy.floor() as i32, sx - sx.floor(), sy - sy.floor());
            if ix < -1 || iy < -1 || ix >= w || iy >= h {
                continue;
            }
            let dark = (at(ix, iy) * (1.0 - fx) + at(ix + 1, iy) * fx) * (1.0 - fy) + (at(ix, iy + 1) * (1.0 - fx) + at(ix + 1, iy + 1) * fx) * fy;
            if dark > 0.0 {
                // The ink's thin in places.
                let thin = 1.0 - 0.22 * (hash2(ix as u32 / 3, iy as u32 / 3) % 256) as f32 / 255.0;
                let under = img.get(x, y);
                // Wet ink over the print: mostly its own color, some of what's under it.
                let over = std::array::from_fn(|i| ((u32::from(under[i]) * u32::from(STAMP[i]) / 255 + 3 * u32::from(STAMP[i])) / 4) as u8);
                img.mix(x, y, over, dark * ink * thin);
            }
        }
    }
}

/// How far down a taller set's notice starts, so that it's in the middle: it takes 40 dots, stamp and all.
fn spare(lay: &Lay, rows: i32) -> i32 {
    ((rows / lay.u - 40) / 2).max(0) * lay.u
}

/// A deal's tombstone, `at` ms into it, in the rows above `rows`.
fn tombstone(img: &mut Img, lay: &Lay, rows: i32, deal: &Deal, at: i64, seed: u32) {
    let (u, fine) = (lay.u, lay.fine());
    let said = words(deal.how);
    if fine {
        newspaper(img, lay, rows, seed);
    } else {
        img.fill([40, 34, 30]);
    }
    let edge = if fine { lay.t } else { 0 };
    let (x0, y0, x1, y1) = (lay.left + edge, lay.top + edge, lay.right - edge, rows - edge);
    if fine {
        img.rect_mix(x0 - 6, y0 - 6, x1 - x0 + 12, y1 - y0 + 12, NEWSPRINT, 1.0);
    }
    img.rect(x0, y0, x1 - x0, y1 - y0, PAPER);
    // Its border: a thick line and a thin one inside it; on a set, the one.
    let line = if fine { 3 } else { u };
    let frame = |img: &mut Img, by: i32, wide: i32| {
        let (x, y, w, h) = (x0 + by, y0 + by, x1 - x0 - 2 * by, y1 - y0 - 2 * by);
        for (x, y, w, h) in [(x, y, w, wide), (x, y + h - wide, w, wide), (x, y, wide, h), (x + w - wide, y, wide, h)] {
            img.rect(x, y, w, h, INK);
        }
    };
    frame(img, 0, line);
    if fine {
        frame(img, 7, 1);
    }
    let _serif = role(Role::Serif);
    let room = x1 - x0 - if fine { 40 } else { 2 * u };
    let mid = |s: &str, d: i32| (x0 + x1 - width(s, d)) / 2;
    let line_at = |img: &mut Img, s: &str, y: i32, most: i32, c: Rgb| {
        let d = fit(lay, s, room, most);
        let s = cut(s, room, d);
        text(img, &s, mid(&s, d), y, d, c);
    };
    let figure = amount(deal.mb);
    let c = match deal.how {
        How::Acquires | How::Public => [150, 20, 24],
        How::Divests | How::Liquidated => [10, 104, 50],
        How::Holds => INK,
    };
    let k = through(at - ROLL.0, ROLL.1);
    if fine {
        let down = |k: f32| y0 + ((y1 - y0) as f32 * k) as i32;
        line_at(img, t::RECORD_ONLY.t(), down(0.06), 4, FAINT);
        line_at(img, &deal.who, down(0.165), 11, INK);
        line_at(img, said.did.t(), down(0.39), 5, INK);
        let d = fit(lay, &figure, room, 12);
        show::rolled(img, &figure, mid(&figure, d), down(0.51), d, c, ease_out(k));
        line_at(img, t::OF_YOUR_MEMORY.t(), down(0.765), 4, INK);
        img.rect(x0 + 60, down(0.865), x1 - x0 - 120, 1, FAINT);
        line_at(img, said.told.t(), down(0.89), 4, INK);
    } else {
        let y0 = y0 + spare(lay, rows);
        line_at(img, &deal.who, y0 + 2 * u, u, INK);
        line_at(img, said.did.t(), y0 + 9 * u, u, FAINT);
        let d = fit(lay, &figure, room, 2 * u);
        show::rolled(img, &figure, mid(&figure, d), y0 + 16 * u, d, c, ease_out(k));
    }
}

pub(super) fn draw(c: &mut Ctx, img: &mut Img, ms: i64, rows: i32) {
    let lay = c.lay;
    let ep = c.ep;
    let (shot, at) = cue::shot(&CUES, ms);
    match shot {
        Shot::Card => {
            super::mograph::stripes(img, 6 * lay.u, (at / 33) as i32 * lay.u / 4, [120, 14, 20], [70, 6, 12], 0, rows);
            cue::title_card(img, &lay, rows, at, [(t::TAKEOVER_1.t(), 2), (t::TAKEOVER_2.t(), 2)], &cue::hits(&CUES, ms, Hit::Slam));
        }
        Shot::Deal(i) => {
            let slam = cue::hits(&CUES, ms, Hit::Slam).first().copied().unwrap_or(0);
            match ep.snap.deals.get(usize::from(i)) {
                Some(deal) => {
                    tombstone(img, &lay, rows, deal, at, ep.seed ^ u32::from(i));
                    let stamp = words(deal.how).stamp.t();
                    if lay.fine() {
                        // Over its top corner, and the small print there: never over the figure.
                        let wide = {
                            let _shout = role(Role::Shout);
                            width(stamp, STAMP_BIG) + 4 * STAMP_BIG
                        };
                        inked(img, stamp, (lay.right + 10 - wide / 2, lay.top + 18), STAMP_BIG, at - slam);
                    } else {
                        let down = spare(&lay, rows);
                        cue::stamps(img, &lay, 26 * lay.u + down, rows, stamp, 33 * lay.u + down, 1, at - slam, 0);
                    }
                }
                // Fewer than that known of: nobody's saying.
                None => {
                    img.rect_v(0, 0, lay.w, rows, [30, 34, 52], [8, 10, 20]);
                    let said = [t::QUIET_1, t::QUIET_2, t::QUIET_3][usize::from(i) % 3];
                    cue::stamps(img, &lay, cue::clear(&lay), rows, said.t(), rows / 2, 2, at - 300, 300);
                }
            }
        }
        Shot::Max => {
            let key = |t: i64| {
                let beat = t.div_euclid(220);
                let arms = [Arms::Up, Arms::PointYou, Arms::Wide, Arms::PointYou, Arms::Smack][beat.rem_euclid(5) as usize];
                Pose { lean: (beat.rem_euclid(3) as i8) - 1, ..Pose::of(arms, if (t / 120) % 3 == 0 { Mouth::Grin } else { Mouth::Yell }) }
            };
            show::desk(c, img, rows, at, 2600, 1.5, key);
            if let Some(k) = pk::slide(ms - STRAP.0, STRAP.1) {
                let first = match buy(&ep.snap.deals) {
                    Some(d) => t::TAKEOVER_BUY.with(&[("who", &d.who)]),
                    None => t::TAKEOVER_BUY_ALL.t().to_string(),
                };
                pk::headline(img, &lay, rows - pk::headline_tall(&lay) - lay.t, [&first, t::TAKEOVER_STRAP.t()], k, ep.seed);
            }
        }
    }
    cue::wash(img, &CUES, ms);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_takeovers_are_their_cues_and_every_kind_of_deal_has_its_words() {
        cue::check::cues("takeovers", &CUES, LONG);
        let deals: Vec<Deal> = [How::Acquires, How::Divests, How::Public, How::Liquidated, How::Holds].into_iter().map(|how| Deal { who: "CHROME".into(), how, mb: 412 }).collect();
        let said = headlines(&deals);
        assert_eq!(said.iter().collect::<std::collections::HashSet<_>>().len(), 5);
        assert!(said.iter().all(|h| h.contains("CHROME") && h.contains("412") && !h.contains('{')), "{said:?}");
        assert_eq!(amount(412), "412 MB");
        assert_eq!(amount(20_480), "20.0 GB");
    }

    #[test]
    fn he_never_says_to_buy_what_has_gone() {
        let deal = |who: &str, how, mb| Deal { who: who.into(), how, mb };
        assert_eq!(buy(&[deal("GONE", How::Liquidated, 900), deal("CODE", How::Holds, 700)]).map(|d| d.who.as_str()), Some("CODE"));
        assert!(buy(&[deal("GONE", How::Liquidated, 900)]).is_none() && buy(&[]).is_none());
    }
}
