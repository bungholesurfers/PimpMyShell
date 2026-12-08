//! P&D's commercial breaks, taken as a live business channel takes them: the ticker never stops. The show's picture squeezes
//! down into a box in the top right, 4:3 as it was, and the ads play in that box, as big as fits above the ticker beside a column
//! and over a strip, the break's frame: in the column the bug, New York's clock and the indexes, as the top bar has them; in the
//! strip what's on after the break, and how long until it is. All the while the ticker goes on under it all, where it would
//! have been at every frame (its place is the frame's, whatever's above it: ticker.rs), stopping and revving as it does.
//!
//! A break is two ads (ads.rs) with a beat of black between, dealt round the deck by the loop: four of the six a loop, two a
//! break, never the same twice in a loop, every one of them twice in three loops. Into it, the ticker comes up from under the
//! screen as BAD MONEY WILL BE RIGHT BACK squeezes into the box and the frame slides in round it; out of it, the box grows to the
//! whole screen with the ident (idents.rs) in it, as the frame slides off and the ticker goes down under the screen again.
//!
//! The set's and the feed's are laid out by the same rule (`frame`), the feed's inside its safe areas; the ad in its box is
//! drawn for the box's size, simply at a set's (a few dots of words, flat shapes), with more of its words at a feed's.

use super::ads;
use super::cue::{self, Cue, Hit, cue};
use super::draw::{Img, Role, chrome_text, chrome_width, role, text, width};
use super::mograph::{INK, WHITE, ease_out, flash, through, whoosh};
use super::package::Lay;
use super::show::{self, Ctx, Episode, Look, Seg};
use super::ticker::{GOLD, NAVY, NAVY_TOP};
use crate::lang::money as t;

/// How long the squeeze in is, the beat of black between the ads, and the way out.
pub(super) const IN: i64 = 600;
pub(super) const GAP: i64 = 300;
pub(super) const OUT: i64 = 600;
/// A break, all of it.
pub(super) const LONG: i64 = IN + ads::LONG + GAP + ads::LONG + OUT;

/// The moment of BAD MONEY WILL BE RIGHT BACK that squeezes into the box: its last.
const BUMPER_LAST: i64 = 5999;
/// How long the box takes to squeeze down, or to grow back, and the ticker to come up, or go down.
const SQUEEZE: i64 = 450;
const RISE: i64 = 400;
/// How long a page of the strip stays, and how long it takes to roll up into the next.
const PAGE: i64 = 2000;
const ROLL: i64 = 67;

/// What a break has on, one after another.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Part {
    In,
    Ad(usize),
    Gap,
    Out,
}

/// A break's cues. An ad goes at its own pace (ads.rs): its cue here asks for none of its own, only 60 for the flash it comes in
/// on.
const CUES: [Cue<Part>; 5] = [
    cue(0, Part::In, 60, Hit::Cut),
    cue(IN, Part::Ad(0), 1, Hit::Flash),
    cue(IN + ads::LONG, Part::Gap, 4, Hit::Cut),
    cue(IN + ads::LONG + GAP, Part::Ad(1), 1, Hit::Flash),
    cue(LONG - OUT, Part::Out, 60, Hit::Cut),
];

/// Which ad of the deck the `j`th (0 or 1) of the loop `n`'s break `k` (0 or 1) is: four a loop, round the deck.
pub(super) fn dealt(n: i64, k: u8, j: usize) -> usize {
    (n * 4 + i64::from(k) * 2 + j as i64).rem_euclid(ads::ADS as i64) as usize
}

/// Where the break's frame puts things, laid out as `lay`, above the ticker (`lay.view`): the ad's box, 4:3, its top right as
/// far up and over as pictures go (all the way on a set; to the action safe area on a feed); the column beside it, from the
/// left edge; the strip across the screen under them, on the ticker. Each (x, y, w, h).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Frame {
    pub ad: (i32, i32, i32, i32),
    pub column: (i32, i32, i32, i32),
    pub strip: (i32, i32, i32, i32),
}

pub(super) fn frame(lay: &Lay) -> Frame {
    let t = lay.t;
    let gap = if lay.fine() { 2 * t } else { t };
    let strip_h = 8 * t;
    let strip_y = (lay.view - strip_h).max(0);
    // Pictures go to the action safe area on a feed, halfway out from the title safe area to the edges.
    let (top, right) = if lay.fine() { (lay.top / 2, lay.w - (lay.w - lay.right) / 2) } else { (gap, lay.w - gap) };
    let tall = (strip_y - gap - top).max(0);
    // As tall as there's room for, a whole number of threes, and no wider than leaves the column a dot or two.
    let most = (right - lay.left - 6 * t).max(0) * 3 / 4;
    let h = tall.min(most) / 3 * 3;
    let w = h * 4 / 3;
    let (x, y) = (right - w, top + (tall - h) / 2);
    Frame { ad: (x, y, w, h), column: (0, top, (x - gap).max(0), tall), strip: (0, strip_y, lay.w, strip_h) }
}

/// How often the break's picture changes `ms` into it: an ad's own pace, 60 going in and out and as the strip rolls, and the
/// beat between four times a second.
pub(super) fn pace(ms: i64, ep: &Episode, k: u8) -> u32 {
    let (part, at) = cue::shot(&CUES, ms);
    let own = match part {
        Part::Ad(j) => ads::pace(dealt(ep.n, k, j), at),
        Part::In | Part::Out | Part::Gap => cue::pace(&CUES, ms),
    };
    let rolling = ms >= IN && (ms - IN).rem_euclid(PAGE) < ROLL && ms - IN >= PAGE;
    if rolling { 60 } else { own.max(cue::pace(&CUES, ms)) }
}

pub(super) fn look(ms: i64) -> Look {
    let sink = if ms < IN {
        1.0 - ease_out(through(ms, RISE))
    } else if ms >= LONG - RISE {
        let k = through(ms - (LONG - RISE), RISE);
        k * k
    } else {
        0.0
    };
    Look { ticker: true, top_bar: false, live: false, bug: false, shake: (0, 0), sink: (sink * 100.0).round() as u8 }
}

/// Where a box is, `k` of the way from the whole screen (0) to `to` (1).
fn between(lay: &Lay, to: (i32, i32, i32, i32), k: f32) -> (i32, i32, i32, i32) {
    let lerp = |a: i32, b: i32| a + ((b - a) as f32 * k).round() as i32;
    (lerp(0, to.0), lerp(0, to.1), lerp(lay.w, to.2), lerp(lay.h, to.3))
}

/// Draws break `k`, `ms` into it.
pub(super) fn draw(c: &mut Ctx, img: &mut Img, ms: i64, k: u8) {
    let lay = c.lay;
    let ep = c.ep;
    let f = frame(&lay);
    let (part, at) = cue::shot(&CUES, ms);
    // How far in the frame's column and strip are: sliding in as the box squeezes, and off as it grows back.
    let shown = match part {
        Part::In => ease_out(through(ms - 150, 350)),
        Part::Out => 1.0 - ease_out(through(at, 350)),
        Part::Ad(_) | Part::Gap => 1.0,
    };
    dress(img, &lay, &f, ep, ms, k, shown);
    let (x, y, w, h) = f.ad;
    match part {
        Part::In => {
            // BAD MONEY WILL BE RIGHT BACK, as it last was, squeezed down into the box.
            let mut was = Img::new(lay.w.max(0) as usize, lay.h.max(0) as usize);
            show::draw(Seg::Bumper, BUMPER_LAST, c, &mut was, lay.h);
            let b = between(&lay, f.ad, ease_out(through(ms, SQUEEZE)));
            border(img, &lay, b);
            img.fit_from(&was, b.0, b.1, b.2, b.3);
        }
        Part::Ad(j) => {
            border(img, &lay, f.ad);
            let mut spot = Img::new(w.max(0) as usize, h.max(0) as usize);
            let b = Lay::boxed(w.max(0) as usize, h.max(0) as usize, lay.fine());
            // On a feed, where the box reaches out past the title safe area: how far its words may go.
            let _safe = lay.fine().then(|| ads::in_safe(((lay.left - x).clamp(0, w), (lay.top - y).clamp(0, h), (lay.right - x).clamp(0, w), (lay.bottom - y).clamp(0, h))));
            let jolt = ads::draw(dealt(ep.n, k, j), at, &b, &mut spot, ep.seed ^ (u32::from(k) << 4) ^ j as u32);
            spot.wash(WHITE, flash(at));
            img.put_from(&spot, x, y, jolt);
        }
        Part::Gap => {
            border(img, &lay, f.ad);
            img.rect(x, y, w, h, [0, 0, 0]);
        }
        Part::Out => {
            // The ident, as it starts, in the box growing back to the whole screen.
            let mut next = Img::new(lay.w.max(0) as usize, lay.h.max(0) as usize);
            show::draw(Seg::Ident(k), 0, c, &mut next, lay.h);
            let b = between(&lay, f.ad, 1.0 - ease_out(through(at - (OUT - SQUEEZE), SQUEEZE)));
            border(img, &lay, b);
            img.fit_from(&next, b.0, b.1, b.2, b.3);
        }
    }
}

/// A gold rule round a box, just outside it.
fn border(img: &mut Img, lay: &Lay, (x, y, w, h): (i32, i32, i32, i32)) {
    let e = if lay.fine() { (lay.t / 2).max(1) } else { 1 };
    img.rect(x - e, y - e, w + 2 * e, h + 2 * e, GOLD);
}

/// The break's frame, `shown` of the way in: the navy behind it all, the column (sliding in from the left) and the strip (from
/// the left, behind a whoosh).
fn dress(img: &mut Img, lay: &Lay, f: &Frame, ep: &Episode, ms: i64, k: u8, shown: f32) {
    let t = lay.t;
    img.rect_v(0, 0, lay.w, lay.h, NAVY_TOP, NAVY);
    // A faint lattice behind it, as the sets of the day had in their monitors' glow.
    let pitch = 6 * t;
    for gy in (pitch / 2..lay.h).step_by(pitch.max(1) as usize) {
        img.rect_mix(0, gy, lay.w, (t / 2).max(1), [60, 90, 170], 0.25);
    }
    if shown <= 0.0 {
        return;
    }
    let slide = |wide: i32| -((wide as f32) * (1.0 - shown)).round() as i32;
    // The column: the bug, the clock and the indexes, a line each, as many as there's room for, in the middle of it.
    let (cx, cy, cw, ch) = f.column;
    let dx = slide(cw + lay.left);
    let words = (lay.left.max(cx + t) + dx, cx + cw - t + dx);
    img.rect(cx + cw - (t / 2).max(1) + dx, cy, (t / 2).max(1), ch, GOLD);
    let time = ep.snap.clock();
    let clock = t::CLOCK.with(&[("time", &time)]);
    // The top bar's items, but its clock, which is a line of its own.
    let mut lines: Vec<Line> = vec![Line::Bug, Line::Clock(clock.clone(), time)];
    lines.extend(super::bar_items(ep, &clock).into_iter().skip(1).map(Line::Item));
    // Each line's rows, as many lines as there's room for, a line not split.
    let pitch = 7 * t;
    let fits = ((ch - 2 * t) / pitch).max(0) as usize;
    let mut rows: Vec<Row> = Vec::new();
    for line in &lines {
        let more = line.rows(words.1 - words.0, t);
        if rows.len() + more.len() > fits {
            break;
        }
        rows.extend(more);
    }
    let mut y = cy + (ch - rows.len() as i32 * pitch) / 2;
    for row in &rows {
        row.draw(img, words, y, t);
        y += pitch;
    }
    // The strip: a gold rule, the band, and its pages.
    let (sx, sy, sw, sh) = f.strip;
    let shift = slide(sw);
    img.rect(sx + shift, sy, sw, t, GOLD);
    img.rect(sx + shift, sy + t, sw, sh - t, [6, 14, 48]);
    strip_pages(img, lay, (sx + shift, sy + t, sw, sh - t), ms, k);
    if shown < 1.0 {
        whoosh(img, sx + shift + sw, sy, sh, 1, 1.0 - shown, ep.seed ^ 0xb7);
    }
}

/// A line of the column: the bug; New York's clock (and its time alone, where that won't fit); or an item of the top bar's.
enum Line {
    Bug,
    Clock(String, String),
    Item(super::package::Item),
}

/// A row of the column: the bug, or words (each in its color).
enum Row {
    Bug,
    Words(Vec<(String, [u8; 3])>),
}

impl Line {
    /// The rows it takes in a column `room` across, `t` pixels a dot: all of it on one; or an item's name over the last of what
    /// it says, or that alone; the clock without its zone; or none, if nothing of it fits.
    fn rows(&self, room: i32, t: i32) -> Vec<Row> {
        let _ticker = role(Role::Ticker);
        let wide = |ps: &[(String, [u8; 3])]| ps.iter().map(|(s, _)| width(s, t) + 2 * t).sum::<i32>() - 2 * t;
        let fits = |ps: &[(String, [u8; 3])]| !ps.is_empty() && wide(ps) <= room;
        match self {
            Line::Bug => vec![Row::Bug],
            Line::Clock(clock, time) => [clock, time].into_iter().map(|s| vec![(s.clone(), WHITE)]).find(|r| fits(r)).map(Row::Words).into_iter().collect(),
            Line::Item(item) => {
                let all: Vec<(String, [u8; 3])> = std::iter::once((item.name.clone(), [255, 222, 40])).chain(item.rest.iter().cloned()).filter(|(s, _)| !s.is_empty()).collect();
                if fits(&all) {
                    return vec![Row::Words(all)];
                }
                let (name, last) = (vec![all[0].clone()], all.last().cloned().into_iter().collect::<Vec<_>>());
                let both: Vec<(String, [u8; 3])> = name.iter().chain(&last).cloned().collect();
                if all.len() > 2 && !item.name.is_empty() && fits(&both) {
                    return vec![Row::Words(both)];
                }
                if all.len() > 1 && !item.name.is_empty() && fits(&name) && fits(&last) {
                    return vec![Row::Words(name), Row::Words(last)];
                }
                if fits(&last) { vec![Row::Words(last)] } else { Vec::new() }
            }
        }
    }
}

impl Row {
    /// Drawn in the middle between `words` (left, right) with its top at `y`, `t` pixels a dot.
    fn draw(&self, img: &mut Img, (left, right): (i32, i32), y: i32, t: i32) {
        let room = right - left;
        match self {
            Row::Bug => {
                let w = chrome_width("P&D", t);
                chrome_text(img, "P&D", left + (room - w) / 2, y + t, t, INK);
            }
            Row::Words(pieces) => {
                let _ticker = role(Role::Ticker);
                let wide = pieces.iter().map(|(s, _)| width(s, t) + 2 * t).sum::<i32>() - 2 * t;
                let mut x = left + (room - wide) / 2;
                for (s, c) in pieces {
                    text(img, s, x, y + t, t, *c);
                    x += width(s, t) + 2 * t;
                }
            }
        }
    }
}

/// What's on after break `k`: BEAR STIR-FRY, after the first; after the second, the show again.
fn tease(k: u8) -> String {
    match k {
        0 => format!("{} {}", t::BEAR_1.t(), t::BEAR_2.t()),
        _ => t::TEASE_MORE.t().to_string(),
    }
}

/// The strip's pages, in its band (x, y, w, h), `ms` into the break: AFTER THE BREAK, what's on after it, and how long until it
/// is, a page every two seconds, each rolling up into the next.
fn strip_pages(img: &mut Img, lay: &Lay, (x, y, w, h): (i32, i32, i32, i32), ms: i64, k: u8) {
    let t = lay.t + lay.t / 4;
    let left = ((LONG - ms).max(0) + 999) / 1000;
    let page = |p: i64| -> (String, [u8; 3]) {
        match p.rem_euclid(3) {
            0 => (t::AFTER_BREAK.t().to_string(), [255, 222, 40]),
            1 => (tease(k), WHITE),
            _ => (t::BACK_IN.with(&[("time", &format!("0:{left:02}"))]), [255, 190, 120]),
        }
    };
    let since = (ms - IN).max(0);
    let (p, into) = (since / PAGE, since % PAGE);
    let mut band = Img::new(w.max(0) as usize, h.max(0) as usize);
    band.fill([6, 14, 48]);
    let _words = role(Role::Words);
    let draw_page = |band: &mut Img, p: i64, dy: i32| {
        let (said, c) = page(p);
        let words_w = (lay.right - lay.left).max(0);
        let at = lay.left - x + (words_w - width(&said, t)) / 2;
        text(band, &said, at, (h - 5 * t) / 2 + dy, t, c);
    };
    if p > 0 && into < ROLL {
        let off = (h as f32 * ease_out(into as f32 / ROLL as f32)) as i32;
        draw_page(&mut band, p - 1, -off);
        draw_page(&mut band, p, h - off);
    } else {
        draw_page(&mut band, p, 0);
    }
    for yy in 0..band.h as i32 {
        for xx in 0..band.w as i32 {
            let c = band.get(xx, yy);
            img.set(x + xx, y + yy, c);
        }
    }
}

/// What the card's title bar says is on, `ms` into a break of loop `n`'s (`k`): the ad that's on, by its name.
pub(super) fn clip(n: i64, k: u8, ms: i64) -> Option<String> {
    match cue::shot(&CUES, ms).0 {
        Part::Ad(j) => Some(ads::name(dealt(n, k, j))),
        Part::In | Part::Gap | Part::Out => None,
    }
}

/// When what's on `ms` into a break began, from its start: the ad, or the break itself.
pub(super) fn part_start(ms: i64) -> i64 {
    CUES[cue::index(&CUES, ms)].at
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_break_is_two_ads_dealt_round_the_deck() {
        cue::check::cues("break", &CUES, LONG);
        // An ad's picture changes at its own pace, but for its flash and the strip's rolls.
        let ep = Episode::new(1000);
        let mid = IN + 4500;
        assert!((mid - IN).rem_euclid(PAGE) >= ROLL);
        assert_eq!(pace(mid, &ep, 0), ads::pace(dealt(1000, 0, 0), mid - IN));
        assert_eq!(pace(IN + 5, &ep, 0), 60);
        for n in 1000..1012 {
            let all: Vec<usize> = (0..2u8).flat_map(|k| (0..2).map(move |j| dealt(n, k, j))).collect();
            let distinct: std::collections::HashSet<_> = all.iter().collect();
            assert_eq!(distinct.len(), 4, "loop {n}: four different ads");
        }
        // Over three loops, every ad twice.
        let mut seen = [0; ads::ADS];
        for n in 2000..2003 {
            for k in 0..2u8 {
                for j in 0..2 {
                    seen[dealt(n, k, j)] += 1;
                }
            }
        }
        assert!(seen.iter().all(|s| *s == 2), "{seen:?}");
    }

    #[test]
    fn the_ad_is_four_by_three_above_the_ticker_beside_its_column_and_over_its_strip() {
        let feeds = [(false, 640, 480), (true, 640, 480)];
        let sets = [(64, 48), (85, 48), (96, 72), (128, 96), (170, 96)];
        let lays: Vec<Lay> = sets.iter().map(|(w, h)| Lay::new(*w, *h)).chain(feeds.iter().map(|(two, w, h)| Lay::feed(*w, *h, *two))).collect();
        for lay in lays {
            let f = frame(&lay);
            let (x, y, w, h) = f.ad;
            assert!(h > 0 && w * 3 == h * 4, "{lay:?}: {w}x{h} is 4:3");
            assert!(y >= 0 && y + h <= f.strip.1 && f.strip.1 + f.strip.3 <= lay.view, "{lay:?}: the box over the strip, the strip on the ticker");
            assert!(x + w <= lay.w && f.column.0 + f.column.2 <= x, "{lay:?}: the column beside the box");
            // It's as big as fits: a box any taller wouldn't go between the top and the strip (the column's as tall as that).
            assert!(h + 3 > f.column.3, "{lay:?}: {h} tall of {}", f.column.3);
            if lay.fine() {
                let action = crate::feed::safe::action(lay.w as usize, lay.h as usize);
                assert!(x >= action.x as i32 && y >= action.y as i32 && x + w <= action.right() as i32, "{lay:?}: the box in action safe");
            }
        }
        // On the smallest set, the ad's as big as two thirds of it, and the column has five letters' room.
        let f = frame(&Lay::new(64, 48));
        assert_eq!(f.ad, (23, 1, 40, 30));
        assert!(f.column.2 >= 20);
    }

    #[test]
    fn the_ticker_comes_up_going_in_and_goes_down_coming_out() {
        assert_eq!(look(0).sink, 100);
        assert!(look(200).sink > 0 && look(200).sink < 100);
        assert_eq!(look(IN).sink, 0);
        assert_eq!(look(LONG / 2).sink, 0);
        assert_eq!(look(LONG - RISE).sink, 0);
        assert!(look(LONG - 1).sink >= 98);
        assert!((0..LONG).step_by(100).all(|ms| look(ms).ticker));
    }
}
