//! P&D's commercials, played in a break's box above the ticker (breaks.rs): the spots of 2000s business cable, turned up until
//! they come off. Every product is made up, and so is everybody in them.
//!
//! - **GOLDEN YEARS GOLD**: the dollar's doomed; put your IRA in gold, then your house, then the gold.
//! - **TUB TRADER**: the day-trading course on twelve tapes, sold from a hot tub. Quit your job. And your dentist. $999, now $998.
//! - **BACKWARDS MORTGAGE**: the bank pays you; then you pay them; then they pay you; the house upside down, forever.
//! - **BULLRUSH**: the capsule for your portfolio. Proven*. (*In mice.) Its side effects read out faster than anybody can read.
//! - **PICKOTRON 2000**: the stock-picking software on a CD-ROM, Y2K ready, on three floppies. Whatever you ask, it picks PIMP.
//! - **DOOM BUCKET**: when the dollar dies, will you have beans? Twenty-five years of them. Now in gold flavor.
//!
//! Each is nine seconds of cues (cue.rs), one list that says what's drawn, when its words slam, how its box jolts and how often
//! its picture's made. Drawn for its box: at a set's, a box of 40 by 30, a few flat shapes and nine letters a line; at a feed's,
//! the same spot smooth and in the faces such spots were set in, with its phone number and its fine print.

use super::cue::{self, Cue, Hit, cue};
use super::draw::{Img, Rgb, Role, Sprite, fill, mix, oval, role, shouting, strike, text, width};
use super::market::{STOCKS, hash2};
use super::mograph::{Beast, INK, WHITE, beast, burst, coin, ease_back, ease_out, glint, slam, stripes, sunburst, through};
use super::package::{self as pk, Lay};
use crate::lang::money as t;

/// How long a spot is.
pub(super) const LONG: i64 = 9000;

/// The deck.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Ad {
    Gold,
    Tub,
    Backwards,
    Bullrush,
    Pickotron,
    Bucket,
}

pub(super) const DECK: [Ad; 6] = [Ad::Gold, Ad::Tub, Ad::Backwards, Ad::Bullrush, Ad::Pickotron, Ad::Bucket];
pub(super) const ADS: usize = DECK.len();

/// Its name, as the card's title bar has it while it's on.
pub(super) fn name(i: usize) -> String {
    match DECK[i % ADS] {
        Ad::Gold => t::AD_GOLD_NAME,
        Ad::Tub => t::AD_TUB_NAME,
        Ad::Backwards => t::AD_REV_NAME,
        Ad::Bullrush => t::AD_PILL_NAME,
        Ad::Pickotron => t::AD_CPU_NAME,
        Ad::Bucket => t::AD_BEANS_NAME,
    }
    .t()
    .to_string()
}

/// How often spot `i`'s picture changes `ms` into it.
pub(super) fn pace(i: usize, ms: i64) -> u32 {
    match DECK[i % ADS] {
        Ad::Gold => cue::pace(&GOLD, ms),
        Ad::Tub => cue::pace(&TUB, ms),
        Ad::Backwards => cue::pace(&REV, ms),
        Ad::Bullrush => cue::pace(&PILL, ms),
        Ad::Pickotron => cue::pace(&CPU, ms),
        Ad::Bucket => cue::pace(&BEANS, ms),
    }
}

/// Draws spot `i`, `ms` into it, into `img`, its box's picture, laid out as `b` (Lay::boxed); its flashes over it. Where its
/// slams jolt it in its box.
pub(super) fn draw(i: usize, ms: i64, b: &Lay, img: &mut Img, seed: u32) -> (i32, i32) {
    if b.w < 4 || b.h < 3 {
        return (0, 0);
    }
    let amp = 2 * b.u;
    match DECK[i % ADS] {
        Ad::Gold => {
            gold(img, b, ms, seed);
            cue::wash(img, &GOLD, ms);
            cue::jolt(&GOLD, ms, amp, seed)
        }
        Ad::Tub => {
            tub(img, b, ms, seed);
            cue::wash(img, &TUB, ms);
            cue::jolt(&TUB, ms, amp, seed)
        }
        Ad::Backwards => {
            backwards(img, b, ms, seed);
            cue::wash(img, &REV, ms);
            cue::jolt(&REV, ms, amp, seed)
        }
        Ad::Bullrush => {
            bullrush(img, b, ms, seed);
            cue::wash(img, &PILL, ms);
            cue::jolt(&PILL, ms, amp, seed)
        }
        Ad::Pickotron => {
            pickotron(img, b, ms, seed);
            cue::wash(img, &CPU, ms);
            cue::jolt(&CPU, ms, amp, seed)
        }
        Ad::Bucket => {
            bucket_ad(img, b, ms, seed);
            cue::wash(img, &BEANS, ms);
            cue::jolt(&BEANS, ms, amp, seed)
        }
    }
}

// --- The kit ---------------------------------------------------------------------------------------------------------------

/// How big the box's words go, in pixels a dot, to `most` of its dots: as big as every line of `lines` goes across `room` at, its
/// edge and a dot either side. On a feed, to three quarters of that: a set's words are as big as its box lets them be, and as
/// much of a feed's box as that is three quarters of its dots.
fn sized_in(b: &Lay, lines: &[&str], most: i32, room: i32) -> i32 {
    let fits = |d: i32| lines.iter().all(|l| width(l, d) + 2 * (d / 2).max(1) + 2 * b.u <= room);
    if b.fine() && shouting() {
        return shouted(b, lines, most, room);
    }
    if b.fine() {
        (b.t..=(most.max(1) * b.u * 3 / 4).max(b.t)).rev().find(|d| fits(*d)).unwrap_or(b.t)
    } else {
        (1..=most.max(1)).rev().map(|k| k * b.u).find(|d| fits(*d)).unwrap_or(b.u)
    }
}

/// The same, across the whole box.
fn sized(b: &Lay, lines: &[&str], most: i32) -> i32 {
    sized_in(b, lines, most, b.w)
}

thread_local! {
    /// The feed's title safe area as it falls in the box an ad's drawn in (left, top, right, bottom, in the box's pixels), while
    /// it's drawn (`in_safe`); the whole box, otherwise.
    static SAFE: std::cell::Cell<Option<(i32, i32, i32, i32)>> = const { std::cell::Cell::new(None) };
}

/// The ads drawn on this thread are in a box whose part inside the feed's title safe area is `safe` (in the box's pixels), till
/// what this gives back goes.
pub(super) fn in_safe(safe: (i32, i32, i32, i32)) -> impl Drop {
    struct Was(Option<(i32, i32, i32, i32)>);
    impl Drop for Was {
        fn drop(&mut self) {
            SAFE.with(|s| s.set(self.0));
        }
    }
    Was(SAFE.with(|s| s.replace(Some(safe))))
}

/// The feed's title safe area as it falls in the ad's box (left, top, right, bottom, in its pixels): the whole box, but on a feed.
fn safe(b: &Lay) -> (i32, i32, i32, i32) {
    SAFE.with(std::cell::Cell::get).unwrap_or((0, 0, b.w, b.h))
}

/// How big an ad's shouted lines go on a feed, in pixels a dot. They're Impact (`Role::Shout`), which is condensed: at the size the
/// captions' Arial Black went, it left a third of its room, where the ads of the day filled theirs. So: as big as has the widest
/// fill `room` across, round the box's middle and inside the title safe area, its edge and all; to a third bigger than the
/// captions' three quarters of `most` of the box's dots (Impact as wide as Arial Black was there); and no taller, all its lines,
/// than three fifths of the title safe area's height in the box (`say` moves them down into it, rather than making them smaller,
/// where their place was above it).
fn shouted(b: &Lay, lines: &[&str], most: i32, room: i32) -> i32 {
    let (left, top, right, bottom) = safe(b);
    let middle = b.w / 2;
    let across = room.min(2 * (middle - left).min(right - middle)) * 92 / 100;
    let rows = 7 * lines.len().max(1) as i32 - 2;
    let tall = (bottom - top) * 3 / 5;
    let fits = |d: i32| rows * d <= tall && lines.iter().all(|l| width(l, d) + 2 * (d / 2).max(1) <= across);
    // The biggest that fits, by halves: wider and taller as it's bigger.
    let (mut lo, mut hi) = (b.t, (most.max(1) * b.u * 3 * 13 / 40).max(b.t));
    if fits(hi) {
        return hi;
    }
    while hi - lo > 1 {
        let mid = (lo + hi) / 2;
        if fits(mid) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    lo
}

/// `said`'s lines in the middle across the box, the block's middle at `cy`, as big as fits to `most` dots, in `c` edged in ink;
/// slammed `since` ms ago (three times their size down to their own; nothing before), or simply there.
fn say(img: &mut Img, b: &Lay, said: &str, cy: i32, most: i32, c: Rgb, since: Option<i64>) {
    let lines: Vec<&str> = said.split('\n').collect();
    let shout = b.fine() && shouting();
    let d = if shout { shouted(b, &lines, most, b.w) } else { sized(b, &lines, most) };
    let k = match since.map(slam) {
        Some(Some(k)) => k,
        Some(None) => return,
        None => 1.0,
    };
    let block = lines.len() as i32 * 7 * d - 2 * d;
    let top = if shout {
        // Shouted, inside the title safe area.
        let (_, top, _, bottom) = safe(b);
        (cy - block / 2).min(bottom - block - b.t).max(top + b.t)
    } else {
        (cy - block / 2).min(b.h - block - b.u).max(b.u)
    };
    for (i, line) in lines.iter().enumerate() {
        let s = Sprite::plain(line, d, c, INK);
        s.draw_scaled(img, b.w / 2, top + i as i32 * 7 * d + 5 * d / 2, k);
    }
}

/// The lines of the `n`th of `saids` that's landed (by the slams `slams`, `t` into the shot), slammed as it lands.
#[allow(clippy::too_many_arguments)]
fn say_landed(img: &mut Img, b: &Lay, saids: &[&str], slams: &[i64], t: i64, cy: i32, most: i32, c: Rgb) {
    let Some(i) = slams.iter().rposition(|at| *at <= t) else { return };
    if let Some(said) = saids.get(i) {
        say(img, b, said, cy, most, c, Some(t - slams[i]));
    }
}

/// A word stamped in its red box (package.rs's `stamp`), its middle at (`cx`, `cy`), `since` its slam: as big as goes, to
/// `most` dots (three quarters of them on a feed), in `room` across round its middle, and inside the box.
#[allow(clippy::too_many_arguments)]
fn stamped(img: &mut Img, b: &Lay, word: &str, cx: i32, cy: i32, room: i32, most: i32, since: i64) {
    let step = if b.fine() { 1 } else { b.u };
    let most = if b.fine() { (most * b.u * 3 / 4).max(b.t) } else { most * b.u };
    let mut du = b.stamp_fits(word, most / b.u.max(1)).min(most);
    while du > step && super::draw::chrome_extent(word, du) + 4 * b.u > room {
        du -= step;
    }
    let half = (super::draw::chrome_extent(word, du) + 4 * b.u) / 2;
    let tall = (6 * du + 4 * b.u) / 2;
    pk::stamp(img, b, word, du, cx.clamp(half, (b.w - half).max(half)), cy.clamp(tall, (b.h - tall).max(tall)), since);
}

/// What a spot says small, on a feed, along the foot of its box: its fine print, a few lines of it. A set's box hasn't the
/// room: its spot is the simpler.
fn fine_print(img: &mut Img, b: &Lay, said: &str, c: Rgb) {
    if !b.fine() {
        return;
    }
    let _words = role(Role::Words);
    let d = (b.t * 3 / 2).max(2);
    let room = b.w - 6 * b.t;
    let mut lines: Vec<String> = vec![String::new()];
    for word in said.split(' ') {
        let Some(last) = lines.last_mut() else { break };
        let longer = if last.is_empty() { word.to_string() } else { format!("{last} {word}") };
        if width(&longer, d) > room && !last.is_empty() {
            lines.push(word.to_string());
        } else {
            *last = longer;
        }
    }
    let pitch = 6 * d;
    let mut y = b.h - b.t - lines.len() as i32 * pitch;
    img.rect_mix(0, y - d, b.w, b.h - y + d, [0, 0, 0], 0.45);
    for line in &lines {
        text(img, line, (b.w - width(line, d)) / 2, y, d, c);
        y += pitch;
    }
}

/// What a spot says in the middle of its end card, on a feed, big enough to call: its number.
fn call_line(img: &mut Img, b: &Lay, said: &str, cy: i32, c: Rgb) {
    if !b.fine() {
        return;
    }
    let d = sized(b, &[said], 1).min(b.u);
    let s = Sprite::plain(said, d, c, INK);
    s.draw(img, (b.w - s.w) / 2, cy - s.h / 2);
}

/// `pts` turned by `a` about (`cx`, `cy`).
fn turned(pts: &[(f32, f32)], (cx, cy): (f32, f32), a: f32) -> Vec<(f32, f32)> {
    let (s, c) = a.sin_cos();
    pts.iter().map(|(x, y)| (cx + (x - cx) * c - (y - cy) * s, cy + (x - cx) * s + (y - cy) * c)).collect()
}

/// A box's corners, (x, y) to (x + w, y + h).
fn quad(x: f32, y: f32, w: f32, h: f32) -> [(f32, f32); 4] {
    [(x, y), (x + w, y), (x + w, y + h), (x, y + h)]
}

/// A bar of gold seen from the front and a little above, its foot's middle at (`cx`, `foot`), `w` wide: its top face lighter.
fn gold_bar(img: &mut Img, cx: f32, foot: f32, w: f32) {
    let (h, lip) = (w * 0.34, w * 0.14);
    fill(img, &[(cx - w / 2.0, foot), (cx + w / 2.0, foot), (cx + w / 2.0 - lip, foot - h), (cx - w / 2.0 + lip, foot - h)], [214, 156, 24]);
    fill(img, &[(cx - w / 2.0 + lip, foot - h), (cx + w / 2.0 - lip, foot - h), (cx + w / 2.0 - lip * 1.6, foot - h - lip * 0.8), (cx - w / 2.0 + lip * 1.6, foot - h - lip * 0.8)], [255, 226, 120]);
    fill(img, &quad(cx - w / 2.0 + lip, foot - h * 0.55, w - 2.0 * lip, (h * 0.12).max(1.0)), [176, 120, 10]);
}

/// A little house, its middle at (`cx`, `cy`), `s` across, turned by `a`: white walls, a red roof, a door and a window.
fn house(img: &mut Img, cx: f32, cy: f32, s: f32, a: f32) {
    let at = (cx, cy);
    let walls = quad(cx - s * 0.4, cy - s * 0.1, s * 0.8, s * 0.5);
    let roof = [(cx - s * 0.5, cy - s * 0.08), (cx, cy - s * 0.5), (cx + s * 0.5, cy - s * 0.08)];
    let door = quad(cx - s * 0.08, cy + s * 0.14, s * 0.16, s * 0.26);
    let window = quad(cx + s * 0.14, cy + s * 0.02, s * 0.16, s * 0.14);
    fill(img, &turned(&walls, at, a), [240, 236, 222]);
    fill(img, &turned(&roof, at, a), [200, 40, 30]);
    fill(img, &turned(&door, at, a), [110, 64, 30]);
    fill(img, &turned(&window, at, a), [120, 190, 240]);
}

/// A little person, standing on (`x`, `foot`), `s` tall, turned by `a` about (`about`): gray hair, a cardigan, an arm waving.
#[allow(clippy::too_many_arguments)]
fn person(img: &mut Img, x: f32, foot: f32, s: f32, coat: Rgb, wave: bool, about: (f32, f32), a: f32) {
    let body = quad(x - s * 0.16, foot - s * 0.62, s * 0.32, s * 0.62);
    fill(img, &turned(&body, about, a), coat);
    let head: Vec<(f32, f32)> = (0..10).map(|i| i as f32 / 10.0 * std::f32::consts::TAU).map(|t| (x + s * 0.13 * t.cos(), foot - s * 0.78 + s * 0.14 * t.sin())).collect();
    fill(img, &turned(&head, about, a), [236, 196, 160]);
    fill(img, &turned(&quad(x - s * 0.14, foot - s * 0.94, s * 0.28, s * 0.08), about, a), [210, 210, 214]);
    let arm = if wave { quad(x + s * 0.14, foot - s * 0.98, s * 0.08, s * 0.4) } else { quad(x + s * 0.14, foot - s * 0.6, s * 0.08, s * 0.36) };
    fill(img, &turned(&arm, about, a), coat);
}

// --- GOLDEN YEARS GOLD ----------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum GoldShot {
    Doomed,
    Bars,
    House,
    Logo,
}

const GOLD: [Cue<GoldShot>; 11] = [
    cue(0, GoldShot::Doomed, 15, Hit::Cut),
    cue(300, GoldShot::Doomed, 15, Hit::Slam),
    cue(2200, GoldShot::Bars, 60, Hit::Flash),
    cue(2600, GoldShot::Bars, 60, Hit::Slam),
    cue(3600, GoldShot::Bars, 15, Hit::Calm),
    cue(4700, GoldShot::House, 60, Hit::Cut),
    cue(4900, GoldShot::House, 60, Hit::Slam),
    cue(6000, GoldShot::House, 60, Hit::Slam),
    cue(6300, GoldShot::House, 15, Hit::Calm),
    cue(7200, GoldShot::Logo, 15, Hit::Flash),
    cue(7400, GoldShot::Logo, 15, Hit::Slam),
];

fn gold(img: &mut Img, b: &Lay, ms: i64, seed: u32) {
    let _serif = role(Role::Serif);
    let (w, h, u) = (b.w as f32, b.h as f32, b.u);
    let (shot, t) = cue::shot(&GOLD, ms);
    let slams = cue::hits(&GOLD, ms, Hit::Slam);
    match shot {
        GoldShot::Doomed => {
            img.rect_v(0, 0, b.w, b.h, [70, 4, 4], [12, 0, 0]);
            // The dollar, burning away from its foot, smaller and smaller.
            let k = 1.0 - 0.5 * through(t, 2200);
            let (bw, bh) = (w * 0.62 * k, h * 0.3 * k);
            let (cx, cy) = (w / 2.0, h * 0.36);
            fill(img, &quad(cx - bw / 2.0, cy - bh / 2.0, bw, bh), [40, 120, 50]);
            fill(img, &quad(cx - bw / 2.0 + bw * 0.06, cy - bh / 2.0 + bh * 0.14, bw * 0.88, bh * 0.72), [170, 222, 150]);
            oval(img, cx, cy, bw * 0.13, bh * 0.3, [40, 120, 50]);
            let frame = (t / 66) as u32;
            let flames = (bw / (2.0 * u as f32)).max(3.0) as u32;
            for i in 0..flames {
                let x = cx - bw / 2.0 + (i as f32 + 0.5) * bw / flames as f32;
                let tall = bh * (0.35 + (hash2(seed ^ frame, i) % 60) as f32 / 100.0);
                let half = bw / flames as f32 * 0.7;
                let foot = cy + bh / 2.0 + u as f32;
                fill(img, &[(x - half, foot), (x, foot - tall), (x + half, foot)], [255, 150, 20]);
                fill(img, &[(x - half * 0.5, foot), (x, foot - tall * 0.55), (x + half * 0.5, foot)], [255, 236, 100]);
            }
            say_landed(img, b, &[t::AD_GOLD_1.t()], &slams, t, b.h * 3 / 4, 2, [255, 236, 120]);
        }
        GoldShot::Bars => {
            img.rect_v(0, 0, b.w, b.h, [18, 14, 30], [4, 2, 8]);
            // Six bars, dropped one after another into a pile of three, two and one.
            let bw = w * 0.22;
            let rows = [(0.0, 0), (1.0, 0), (2.0, 0), (0.5, 1), (1.5, 1), (1.0, 2)];
            let left = w / 2.0 - 1.5 * bw + bw / 2.0;
            for (i, (col, row)) in rows.iter().enumerate() {
                let drop = t - i as i64 * 180;
                if drop < 0 {
                    continue;
                }
                let k = ease_back(through(drop, 220));
                let foot = h * 0.94 - *row as f32 * bw * 0.34;
                let y = foot - (1.0 - k) * h;
                gold_bar(img, left + col * bw, y, bw * 0.96);
            }
            if t > 1100 {
                let s = Sprite::plain("$", (2 * u).max(1), [255, 236, 140], INK);
                glint(img, &s, (w * 0.5) as i32 - s.w / 2, (h * 0.62) as i32, through(t - 1100, 300));
            }
            say_landed(img, b, &[t::AD_GOLD_2.t()], &slams, t, b.h / 4, 2, [255, 226, 110]);
        }
        GoldShot::House => {
            img.rect_v(0, 0, b.w, b.h, [90, 160, 230], [200, 230, 250]);
            img.rect(0, (h * 0.8) as i32, b.w, b.h, [70, 150, 60]);
            house(img, w * 0.5, h * 0.62, w * 0.3, 0.0);
            // A pyramid of bars coming up round it, a row at a time, until it's under.
            let bw = w * 0.16;
            let rows = (ease_out(through(t, 1500)) * 7.0).ceil() as i32;
            for r in 0..rows {
                let n = 7 - r;
                let foot = h * 0.96 - r as f32 * bw * 0.34;
                for i in 0..n {
                    gold_bar(img, w / 2.0 + (i as f32 - (n - 1) as f32 / 2.0) * bw, foot, bw * 0.96);
                }
            }
            say_landed(img, b, &[t::AD_GOLD_3.t(), t::AD_GOLD_4.t()], &slams, t, b.h / 4, 2, WHITE);
        }
        GoldShot::Logo => {
            img.rect_v(0, 0, b.w, b.h, [10, 40, 24], [2, 12, 6]);
            coin(img, w * 0.5, h * 0.18, h * 0.13, t as f32 * 0.004, u);
            say_landed(img, b, &[t::AD_GOLD_LOGO.t()], &slams, t, (h * 0.44) as i32, 2, [255, 220, 110]);
            call_line(img, b, t::AD_GOLD_CALL.t(), (h * 0.74) as i32, WHITE);
            fine_print(img, b, t::AD_GOLD_FINE.t(), [200, 210, 200]);
        }
    }
}

// --- TUB TRADER --------------------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum TubShot {
    Tub,
    Quit,
    Tapes,
    Logo,
}

const TUB: [Cue<TubShot>; 10] = [
    cue(0, TubShot::Tub, 15, Hit::Cut),
    cue(400, TubShot::Tub, 15, Hit::Slam),
    cue(2400, TubShot::Quit, 15, Hit::Flash),
    cue(2600, TubShot::Quit, 15, Hit::Slam),
    cue(3500, TubShot::Quit, 15, Hit::Slam),
    cue(4600, TubShot::Tapes, 15, Hit::Cut),
    cue(4800, TubShot::Tapes, 15, Hit::Slam),
    cue(5900, TubShot::Tapes, 15, Hit::Slam),
    cue(7000, TubShot::Logo, 15, Hit::Flash),
    cue(7200, TubShot::Logo, 15, Hit::Slam),
];

fn tub(img: &mut Img, b: &Lay, ms: i64, seed: u32) {
    let _shout = role(Role::Shout);
    let (w, h, u) = (b.w as f32, b.h as f32, b.u);
    let (shot, t) = cue::shot(&TUB, ms);
    let slams = cue::hits(&TUB, ms, Hit::Slam);
    let frame = (t / 66) as u32;
    // Bubbles going up through `rows` of the box, a hash of the moment each.
    let bubbles = |img: &mut Img, from: f32, to: f32, n: u32| {
        for i in 0..n {
            let x = (hash2(seed ^ 0x7b, i) % 1000) as f32 / 1000.0 * w;
            let speed = 0.3 + (hash2(seed ^ 0x7c, i) % 100) as f32 / 200.0;
            let y = to - ((frame as f32 * speed * 0.03 + (hash2(seed, i) % 100) as f32 / 100.0) % 1.0) * (to - from);
            oval(img, x, y, (u as f32 * 0.8).max(0.6), (u as f32 * 0.8).max(0.6), [220, 250, 255]);
        }
    };
    match shot {
        TubShot::Tub => {
            img.rect_v(0, 0, b.w, b.h, [250, 170, 90], [250, 110, 120]);
            // The tub: its rim, the water, him in it, his laptop on the rim with a line going up.
            oval(img, w / 2.0, h * 0.8, w * 0.48, h * 0.24, [130, 84, 40]);
            oval(img, w / 2.0, h * 0.78, w * 0.42, h * 0.17, [40, 200, 210]);
            fill(img, &quad(w * 0.36, h * 0.52, w * 0.28, h * 0.24), [236, 186, 150]);
            oval(img, w / 2.0, h * 0.42, w * 0.1, h * 0.13, [236, 186, 150]);
            img.rect((w * 0.42) as i32, (h * 0.39) as i32, (w * 0.16) as i32, (h * 0.05).max(1.0) as i32, [10, 10, 10]);
            fill(img, &quad(w * 0.62, h * 0.56, w * 0.22, h * 0.14), [70, 70, 80]);
            fill(img, &quad(w * 0.64, h * 0.58, w * 0.18, h * 0.1), [10, 30, 10]);
            let pts = [(w * 0.65, h * 0.66), (w * 0.7, h * 0.63), (w * 0.74, h * 0.65), (w * 0.81, h * 0.59)];
            for p in pts.windows(2) {
                fill(img, &[p[0], p[1], (p[1].0, p[1].1 + (u as f32).max(1.0)), (p[0].0, p[0].1 + (u as f32).max(1.0))], [60, 255, 90]);
            }
            bubbles(img, h * 0.66, h * 0.86, 8);
            // Money coming down on him.
            for i in 0..4u32 {
                let bill = beast(Beast::Bill, u, (frame + i) as usize);
                let x = ((hash2(seed ^ 0x51, i) % 1000) as f32 / 1000.0 * (w - bill.w as f32)) as i32;
                let y = (((frame * 3 + i * 23) % 40) as f32 / 40.0 * (h * 0.6)) as i32 - bill.h;
                bill.draw(img, x, y);
            }
            say_landed(img, b, &[t::AD_TUB_1.t()], &slams, t, b.h / 5, 2, [255, 250, 120]);
        }
        TubShot::Quit => {
            stripes(img, 6 * u, (super::show::steps(t) * (2 * u) as f32) as i32, [214, 24, 20], [255, 200, 30], 0, b.h);
            say_landed(img, b, &[t::AD_TUB_2.t(), t::AD_TUB_3.t()], &slams, t, b.h / 2, 2, WHITE);
        }
        TubShot::Tapes => {
            img.rect_v(0, 0, b.w, b.h, [30, 30, 60], [8, 8, 20]);
            // Twelve tapes, in a stack.
            let (tw, th) = (w * 0.3, (h * 0.05).max(2.0));
            for i in 0..12 {
                let y = h * 0.92 - (i + 1) as f32 * th;
                let x = w * 0.08 + ((hash2(seed ^ 0x3a, i) % 7) as f32 - 3.0) * w * 0.006;
                fill(img, &quad(x, y, tw, th * 0.9), [20, 20, 24]);
                fill(img, &quad(x + tw * 0.25, y + th * 0.2, tw * 0.5, th * 0.5), [236, 236, 240]);
            }
            if let Some(at) = slams.first() {
                say(img, b, t::AD_TUB_4.t(), b.h / 5, 2, [255, 230, 80], Some(t - at));
            }
            // $999, struck out, and $998 stamped under it, beside the tapes.
            let room = (w * 0.56) as i32;
            if slams.first().is_some_and(|a| t >= *a + 300) {
                let price = t::AD_TUB_PRICE.t();
                let d = sized_in(b, &[price], 2, room);
                let (x, y) = ((w * 0.7) as i32 - width(price, d) / 2, (h * 0.4) as i32);
                text(img, price, x, y, d, WHITE);
                strike(img, price, x, y, d, [255, 40, 40], through(t - slams[0] - 500, 200));
            }
            if let Some(at) = slams.get(1) {
                stamped(img, b, t::AD_TUB_DEAL.t(), (w * 0.7) as i32, (h * 0.74) as i32, room, 2, t - at);
            }
        }
        TubShot::Logo => {
            img.rect_v(0, 0, b.w, b.h, [20, 120, 200], [10, 40, 110]);
            bubbles(img, 0.0, h, 14);
            say_landed(img, b, &[t::AD_TUB_LOGO.t()], &slams, t, b.h * 2 / 5, 2, [255, 236, 60]);
            call_line(img, b, t::AD_TUB_CALL.t(), (h * 0.74) as i32, WHITE);
            fine_print(img, b, t::AD_TUB_FINE.t(), [210, 230, 255]);
        }
    }
}

// --- BACKWARDS MORTGAGE ------------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum RevShot {
    House,
    Flip,
    Spin,
    Logo,
}

const REV: [Cue<RevShot>; 10] = [
    cue(0, RevShot::House, 10, Hit::Cut),
    cue(300, RevShot::House, 10, Hit::Slam),
    cue(2400, RevShot::Flip, 60, Hit::Flash),
    cue(3000, RevShot::Flip, 10, Hit::Slam),
    cue(4600, RevShot::Spin, 30, Hit::Cut),
    cue(5200, RevShot::Spin, 30, Hit::Slam),
    cue(6400, RevShot::Spin, 30, Hit::Calm),
    cue(7000, RevShot::Logo, 10, Hit::Flash),
    cue(7200, RevShot::Logo, 10, Hit::Slam),
    cue(8000, RevShot::Logo, 10, Hit::Calm),
];

/// The house and the couple beside it, turned by `a` about the house's middle; the couple waving or not.
fn homestead(img: &mut Img, w: f32, h: f32, a: f32, wave: bool) {
    let mid = (w * 0.56, h * 0.62);
    house(img, mid.0, mid.1, w * 0.32, a);
    person(img, w * 0.3, h * 0.82, h * 0.3, [150, 60, 140], wave, mid, a);
    person(img, w * 0.38, h * 0.82, h * 0.27, [60, 110, 160], !wave, mid, a);
}

/// An arrow of money from (`x0`) to (`x1`) across the box at `y`, in `c`.
fn arrow(img: &mut Img, x0: f32, x1: f32, y: f32, thick: f32, c: Rgb) {
    let dir = if x1 > x0 { 1.0 } else { -1.0 };
    let head = thick * 2.2;
    fill(img, &quad(x0.min(x1 - dir * head), y - thick / 2.0, (x1 - x0).abs() - head, thick), c);
    fill(img, &[(x1 - dir * head, y - thick * 1.4), (x1, y), (x1 - dir * head, y + thick * 1.4)], c);
}

/// A bank, its columns and its pediment, at `x`, standing on `foot`, `s` across.
fn bank(img: &mut Img, x: f32, foot: f32, s: f32) {
    fill(img, &[(x, foot - s * 0.7), (x + s / 2.0, foot - s), (x + s, foot - s * 0.7)], [220, 220, 210]);
    for i in 0..4 {
        fill(img, &quad(x + s * (0.08 + i as f32 * 0.24), foot - s * 0.66, s * 0.12, s * 0.58), [236, 236, 228]);
    }
    fill(img, &quad(x, foot - s * 0.1, s, s * 0.1), [200, 200, 190]);
}

fn backwards(img: &mut Img, b: &Lay, ms: i64, _seed: u32) {
    let _serif = role(Role::Serif);
    let (w, h, u) = (b.w as f32, b.h as f32, b.u);
    let (shot, t) = cue::shot(&REV, ms);
    let slams = cue::hits(&REV, ms, Hit::Slam);
    let sky = |img: &mut Img| {
        img.rect_v(0, 0, b.w, b.h, [80, 150, 230], [190, 225, 250]);
        img.rect(0, (h * 0.82) as i32, b.w, b.h, [80, 160, 70]);
    };
    let thick = (h * 0.06).max(1.0);
    match shot {
        RevShot::House => {
            sky(img);
            bank(img, w * 0.02, h * 0.82, w * 0.2);
            homestead(img, w, h, 0.0, (t / 100) % 2 == 0);
            arrow(img, w * 0.2, w * 0.36, h * 0.46, thick, [40, 200, 60]);
            say_landed(img, b, &[t::AD_REV_1.t()], &slams, t, b.h / 5, 2, WHITE);
        }
        RevShot::Flip => {
            sky(img);
            bank(img, w * 0.02, h * 0.82, w * 0.2);
            let a = std::f32::consts::PI * ease_back(through(t, 600));
            homestead(img, w, h, a, false);
            if t >= 600 {
                arrow(img, w * 0.36, w * 0.2, h * 0.46, thick, [220, 40, 40]);
            }
            say_landed(img, b, &[t::AD_REV_2.t()], &slams, t, b.h / 5, 2, WHITE);
        }
        RevShot::Spin => {
            img.rect_v(0, 0, b.w, b.h, [120, 40, 160], [30, 10, 60]);
            let a = t as f32 / 1200.0 * std::f32::consts::TAU;
            let mid = (w * 0.5, h * 0.55);
            // Arrows round it, going round, green and red by turns.
            for i in 0..6 {
                let at = a * 0.5 + i as f32 / 6.0 * std::f32::consts::TAU;
                let (r, s) = (h * 0.4, h * 0.07);
                let p = (mid.0 + r * at.cos(), mid.1 + r * at.sin() * 0.8);
                let tip = turned(&[(p.0 - s, p.1 - s), (p.0 + s, p.1), (p.0 - s, p.1 + s)], p, at + std::f32::consts::FRAC_PI_2);
                fill(img, &tip, if i % 2 == 0 { [60, 230, 90] } else { [255, 70, 60] });
            }
            house(img, mid.0, mid.1, w * 0.3, a);
            if let Some(at) = slams.first() {
                stamped(img, b, t::AD_REV_3.t(), b.w / 2, (h * 0.2) as i32, b.w, 2, t - at);
            }
        }
        RevShot::Logo => {
            img.rect_v(0, 0, b.w, b.h, [14, 30, 80], [4, 10, 30]);
            house(img, w * 0.5, h * 0.62, w * 0.18, std::f32::consts::PI);
            say_landed(img, b, &[t::AD_REV_LOGO.t()], &slams, t, b.h * 3 / 10, 2, WHITE);
            call_line(img, b, t::AD_REV_CALL.t(), (h * 0.8) as i32 - 4 * u, [255, 230, 140]);
            fine_print(img, b, t::AD_REV_FINE.t(), [200, 210, 230]);
        }
    }
}

// --- BULLRUSH ---------------------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum PillShot {
    Pill,
    Mice,
    Side,
    Logo,
}

const PILL: [Cue<PillShot>; 9] = [
    cue(0, PillShot::Pill, 30, Hit::Cut),
    cue(300, PillShot::Pill, 30, Hit::Slam),
    cue(1900, PillShot::Pill, 30, Hit::Slam),
    cue(3200, PillShot::Mice, 15, Hit::Flash),
    cue(3400, PillShot::Mice, 15, Hit::Slam),
    cue(4300, PillShot::Mice, 15, Hit::Slam),
    cue(5200, PillShot::Side, 60, Hit::Cut),
    cue(7500, PillShot::Logo, 15, Hit::Flash),
    cue(7700, PillShot::Logo, 15, Hit::Slam),
];

/// The capsule, its middle at (`cx`, `cy`), `long` from end to end, turned by `a`: red one end, gold the other, a shine on it.
fn capsule(img: &mut Img, cx: f32, cy: f32, long: f32, a: f32) {
    let r = long * 0.22;
    let half = |from: f32, to: f32| -> Vec<(f32, f32)> {
        let mut pts = vec![(cx + from, cy - r), (cx + to, cy - r)];
        let end = if to.abs() > from.abs() { to } else { from };
        let side = end.signum();
        for i in 0..=8 {
            let k = i as f32 / 8.0 * std::f32::consts::PI - std::f32::consts::FRAC_PI_2;
            pts.push((cx + end + side * r * k.cos(), cy + r * k.sin() * side));
        }
        pts.push((cx + from, cy + r));
        pts
    };
    let edge = long / 2.0 - r;
    let red = turned(&half(0.0, -edge), (cx, cy), a);
    let gold = turned(&half(0.0, edge), (cx, cy), a);
    fill(img, &red, [220, 30, 40]);
    fill(img, &gold, [240, 190, 40]);
    let shine = turned(&quad(cx - edge, cy - r * 0.6, 2.0 * edge, r * 0.25), (cx, cy), a);
    fill(img, &shine, [255, 250, 230]);
}

/// A mouse who's done well: gray, pink ears, a top hat.
fn rich_mouse(img: &mut Img, cx: f32, foot: f32, s: f32) {
    oval(img, cx, foot - s * 0.3, s * 0.5, s * 0.3, [150, 150, 160]);
    oval(img, cx + s * 0.45, foot - s * 0.45, s * 0.22, s * 0.2, [150, 150, 160]);
    oval(img, cx + s * 0.38, foot - s * 0.66, s * 0.1, s * 0.1, [255, 160, 180]);
    oval(img, cx + s * 0.6, foot - s * 0.48, s * 0.04, s * 0.04, [10, 10, 10]);
    fill(img, &quad(cx + s * 0.3, foot - s * 1.0, s * 0.3, s * 0.32), [16, 16, 20]);
    fill(img, &quad(cx + s * 0.22, foot - s * 0.7, s * 0.46, s * 0.06), [16, 16, 20]);
    fill(img, &quad(cx - s * 0.9, foot - s * 0.2, s * 0.42, (s * 0.05).max(1.0)), [200, 140, 150]);
}

fn bullrush(img: &mut Img, b: &Lay, ms: i64, seed: u32) {
    let _caption = role(Role::Caption);
    let (w, h, u) = (b.w as f32, b.h as f32, b.u);
    let (shot, t) = cue::shot(&PILL, ms);
    let slams = cue::hits(&PILL, ms, Hit::Slam);
    match shot {
        PillShot::Pill => {
            img.rect_v(0, 0, b.w, b.h, [90, 30, 140], [20, 6, 50]);
            for i in 0..10u32 {
                let x = (hash2(seed ^ 0x5a, i) % 1000) as f32 / 1000.0 * w;
                let y = (hash2(seed ^ 0x5b, i) % 1000) as f32 / 1000.0 * h;
                if hash2(seed ^ 0x5c, i + (t / 100) as u32).is_multiple_of(3) {
                    img.add(x as i32, y as i32, WHITE, 0.9);
                    img.rect_mix(x as i32 - u / 2, y as i32, u.max(1), 1, WHITE, 0.6);
                }
            }
            capsule(img, w / 2.0, h * 0.4, w * 0.42, t as f32 * 0.004);
            say_landed(img, b, &[t::AD_PILL_1.t(), t::AD_PILL_2.t()], &slams, t, b.h * 4 / 5, 2, [255, 240, 120]);
        }
        PillShot::Mice => {
            img.rect_v(0, 0, b.w, b.h, [250, 250, 255], [200, 210, 230]);
            // The lab's chart, going up.
            for gx in 1..6 {
                img.rect((gx as f32 * w / 6.0) as i32, 0, 1, b.h, [210, 216, 230]);
            }
            let pts: Vec<(f32, f32)> = (0..8).map(|i| (w * (0.05 + i as f32 * 0.12), h * (0.8 - 0.09 * i as f32 - (hash2(seed, i) % 10) as f32 * 0.005))).collect();
            for p in pts.windows(2) {
                let th = (u as f32).max(1.0);
                fill(img, &[p[0], p[1], (p[1].0, p[1].1 + th), (p[0].0, p[0].1 + th)], [20, 170, 60]);
            }
            rich_mouse(img, w * 0.66, h * 0.92, h * 0.38);
            if let Some(at) = slams.first() {
                stamped(img, b, t::AD_PILL_3.t(), (w * 0.4) as i32, (h * 0.24) as i32, (w * 0.8) as i32, 2, t - at);
            }
            if let Some(at) = slams.get(1) {
                say(img, b, t::AD_PILL_4.t(), (h * 0.5) as i32, 1, [220, 30, 40], Some(t - at));
            }
        }
        PillShot::Side => {
            img.rect_v(0, 0, b.w, b.h, [120, 190, 250], [210, 236, 255]);
            img.rect(0, (h * 0.66) as i32, b.w, b.h, [90, 180, 70]);
            let bull = beast(Beast::Bull, u, (t / 200) as usize);
            bull.draw(img, (w * 0.62) as i32, (h * 0.8) as i32 - bull.h);
            // The side effects, read out faster than anybody reads.
            let _words = role(Role::Words);
            let said = t::AD_PILL_SIDE.t();
            let d = if b.fine() { (b.t * 2).max(2) } else { u };
            let long = width(said, d);
            let band = (h * 0.3) as i32;
            img.rect_mix(0, band, b.w, 7 * d, WHITE, 0.85);
            let x = b.w - ((long + b.w) as f32 * through(t, 2300)) as i32;
            text(img, said, x, band + d, d, [30, 30, 40]);
        }
        PillShot::Logo => {
            img.rect_v(0, 0, b.w, b.h, [40, 10, 70], [10, 2, 20]);
            capsule(img, w / 2.0, h * 0.24, w * 0.3, -0.3);
            say_landed(img, b, &[t::AD_PILL_END.t()], &slams, t, (h * 0.46) as i32, 2, WHITE);
            if b.fine() {
                say(img, b, t::AD_PILL_NAME.t(), (h * 0.75) as i32, 1, [255, 200, 60], None);
            }
            fine_print(img, b, t::AD_PILL_FINE.t(), [210, 200, 230]);
        }
    }
}

// --- PICKOTRON 2000 ---------------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum CpuShot {
    Box,
    Pick,
    Floppy,
    Logo,
}

const CPU: [Cue<CpuShot>; 11] = [
    cue(0, CpuShot::Box, 15, Hit::Cut),
    cue(300, CpuShot::Box, 15, Hit::Slam),
    cue(2000, CpuShot::Pick, 15, Hit::Flash),
    cue(3100, CpuShot::Pick, 15, Hit::Slam),
    cue(3900, CpuShot::Pick, 15, Hit::Slam),
    cue(4700, CpuShot::Pick, 15, Hit::Slam),
    cue(5400, CpuShot::Floppy, 15, Hit::Flash),
    cue(5600, CpuShot::Floppy, 15, Hit::Slam),
    cue(6500, CpuShot::Floppy, 15, Hit::Slam),
    cue(7400, CpuShot::Logo, 15, Hit::Flash),
    cue(7600, CpuShot::Logo, 15, Hit::Slam),
];

/// What it always picks: the exchange's PIMP.
fn the_pick() -> &'static str {
    STOCKS.iter().find(|s| s.sym == "PIMP").map_or(STOCKS[1].sym, |s| s.sym)
}

/// A beige computer of the day: the tower at `x`, the monitor beside it, standing on `foot`, `s` tall; a CD going into the
/// tower `k` of the way.
fn computer(img: &mut Img, x: f32, foot: f32, s: f32, k: f32) {
    let beige = [214, 206, 182];
    fill(img, &quad(x, foot - s, s * 0.42, s), beige);
    fill(img, &quad(x + s * 0.06, foot - s * 0.86, s * 0.3, s * 0.06), [150, 144, 126]);
    fill(img, &quad(x + s * 0.06, foot - s * 0.7, s * 0.3, s * 0.05), [150, 144, 126]);
    let (mx, mw) = (x + s * 0.52, s * 0.92);
    fill(img, &quad(mx, foot - s * 0.86, mw, s * 0.72), beige);
    fill(img, &quad(mx + mw * 0.08, foot - s * 0.8, mw * 0.84, s * 0.56), [20, 30, 60]);
    fill(img, &quad(mx + mw * 0.3, foot - s * 0.14, mw * 0.4, s * 0.14), [190, 182, 160]);
    // The CD, going in.
    let cx = x + s * 0.21 - (1.0 - k) * s * 0.3;
    oval(img, cx, foot - s * 0.84, s * 0.16 * (1.0 - k * 0.6), s * 0.04, [200, 210, 225]);
}

fn pickotron(img: &mut Img, b: &Lay, ms: i64, _seed: u32) {
    let _mono = role(Role::Mono);
    let (w, h, u) = (b.w as f32, b.h as f32, b.u);
    let (shot, t) = cue::shot(&CPU, ms);
    let slams = cue::hits(&CPU, ms, Hit::Slam);
    match shot {
        CpuShot::Box => {
            img.rect_v(0, 0, b.w, b.h, [0, 60, 90], [0, 10, 30]);
            computer(img, w * 0.12, h * 0.94, h * 0.56, through(t - 900, 600));
            say_landed(img, b, &[t::AD_CPU_LOGO.t()], &slams, t, b.h / 4, 2, [80, 255, 120]);
        }
        CpuShot::Pick => {
            // Its window on the screen: a title bar, PICK, a cursor going to it, a bar filling, and what it picked.
            img.fill([0, 128, 128]);
            let (x0, y0, ww, wh) = (w * 0.06, h * 0.06, w * 0.88, h * 0.88);
            fill(img, &quad(x0, y0, ww, wh), [192, 192, 192]);
            fill(img, &quad(x0, y0, ww, (h * 0.1).max(2.0)), [0, 0, 128]);
            let picks = slams.iter().filter(|a| **a <= t).count();
            let (bx, by, bw, bh) = (w * 0.3, h * 0.24, w * 0.4, h * 0.2);
            let clicks = [300i64, 1500, 2300];
            let pressed = clicks.iter().any(|c| (*c..c + 150).contains(&t));
            fill(img, &quad(bx, by, bw, bh), if pressed { [150, 150, 150] } else { [224, 224, 224] });
            fill(img, &quad(bx, by + bh - (u as f32).max(1.0), bw, (u as f32).max(1.0)), [80, 80, 80]);
            let pick = t::AD_CPU_PICK.t();
            let d = sized(b, &[pick], 1);
            text(img, pick, (bx + bw / 2.0) as i32 - width(pick, d) / 2, (by + bh / 2.0) as i32 - 5 * d / 2, d, [0, 0, 0]);
            // The bar, filling after each click, until its pick's stamped.
            if let Some(c) = clicks.iter().rev().find(|c| t >= **c) {
                let k = through(t - c - 100, 600 - (*c / 6));
                fill(img, &quad(x0 + ww * 0.1, h * 0.52, ww * 0.8, h * 0.06), [255, 255, 255]);
                fill(img, &quad(x0 + ww * 0.1, h * 0.52, ww * 0.8 * k, h * 0.06), [0, 0, 160]);
            }
            let cursor = clicks.iter().find(|c| t < **c + 150).map_or(clicks[2], |c| *c);
            let k = ease_out(through(t - (cursor - 300), 300));
            let (cx, cy) = (w * 0.85 + (bx + bw * 0.6 - w * 0.85) * k, h * 0.85 + (by + bh * 0.6 - h * 0.85) * k);
            let s = h * 0.1;
            fill(img, &[(cx, cy), (cx, cy + s), (cx + s * 0.3, cy + s * 0.75), (cx + s * 0.65, cy + s * 0.72)], WHITE);
            if picks > 0 {
                let at = slams[picks - 1];
                stamped(img, b, the_pick(), b.w / 2, (h * 0.75) as i32, b.w, 2, t - at);
            }
        }
        CpuShot::Floppy => {
            img.rect_v(0, 0, b.w, b.h, [10, 10, 30], [30, 30, 70]);
            for i in 0..3 {
                let k = ease_back(through(t - i * 250, 300));
                let s = w * 0.22;
                let x = w * 0.62 - s / 2.0 + (i as f32 - 1.0) * s * 0.2;
                let y = h * 0.86 - s - i as f32 * s * 0.18 - (1.0 - k) * h;
                fill(img, &quad(x, y, s, s), [30, 40, 110]);
                fill(img, &quad(x + s * 0.25, y, s * 0.5, s * 0.32), [190, 196, 210]);
                fill(img, &quad(x + s * 0.18, y + s * 0.55, s * 0.64, s * 0.4), [236, 236, 240]);
            }
            say_landed(img, b, &[t::AD_CPU_Y2K.t(), t::AD_CPU_FLOP.t()], &slams, t, b.h * 3 / 10, 2, [80, 255, 120]);
        }
        CpuShot::Logo => {
            img.rect_v(0, 0, b.w, b.h, [0, 0, 0], [0, 40, 20]);
            computer(img, w * 0.06, h * 0.9, h * 0.4, 1.0);
            // It's been picking too hard: smoke.
            for i in 0..4 {
                let k = (super::show::steps(t) + i as f32 * 5.0) % 20.0 / 20.0;
                oval(img, w * 0.15 + k * w * 0.05, h * 0.5 - k * h * 0.4, h * 0.05 * (1.0 + k), h * 0.04 * (1.0 + k), mix([90, 90, 90], [30, 30, 30], k));
            }
            say_landed(img, b, &[t::AD_CPU_LOGO.t()], &slams, t, b.h * 3 / 10, 2, [80, 255, 120]);
            let price = t::AD_CPU_PRICE.t();
            if slams.first().is_some_and(|a| t >= *a + 400) {
                say(img, b, price, (h * 0.6) as i32, 2, [255, 230, 60], None);
            }
            fine_print(img, b, t::AD_CPU_FINE.t(), [160, 230, 170]);
        }
    }
}

// --- DOOM BUCKET ------------------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum BeansShot {
    Doom,
    Bucket,
    Years,
    Logo,
}

const BEANS: [Cue<BeansShot>; 10] = [
    cue(0, BeansShot::Doom, 15, Hit::Cut),
    cue(300, BeansShot::Doom, 15, Hit::Slam),
    cue(2300, BeansShot::Bucket, 30, Hit::Flash),
    cue(2600, BeansShot::Bucket, 30, Hit::Slam),
    cue(4300, BeansShot::Bucket, 15, Hit::Calm),
    cue(4600, BeansShot::Years, 15, Hit::Cut),
    cue(4800, BeansShot::Years, 15, Hit::Slam),
    cue(5900, BeansShot::Years, 15, Hit::Slam),
    cue(7200, BeansShot::Logo, 15, Hit::Flash),
    cue(7400, BeansShot::Logo, 15, Hit::Slam),
];

/// A bucket of beans, its foot's middle at (`cx`, `foot`), `s` tall, its lid up `lid` of the way off; gold beans or brown.
fn bucket(img: &mut Img, cx: f32, foot: f32, s: f32, lid: f32) {
    let (top, bottom) = (s * 0.42, s * 0.34);
    fill(img, &[(cx - bottom, foot), (cx + bottom, foot), (cx + top, foot - s), (cx - top, foot - s)], [240, 120, 20]);
    fill(img, &quad(cx - top * 0.9, foot - s * 0.62, top * 1.8, s * 0.2), [250, 240, 220]);
    let ly = foot - s - lid * s * 1.2;
    let tilt = lid * 0.6;
    fill(img, &turned(&quad(cx - top * 1.05, ly - s * 0.08, top * 2.1, s * 0.08), (cx, ly), tilt), [200, 90, 10]);
}

fn bucket_ad(img: &mut Img, b: &Lay, ms: i64, seed: u32) {
    let _shout = role(Role::Shout);
    let (w, h, u) = (b.w as f32, b.h as f32, b.u);
    let (shot, t) = cue::shot(&BEANS, ms);
    let slams = cue::hits(&BEANS, ms, Hit::Slam);
    match shot {
        BeansShot::Doom => {
            img.rect_v(0, 0, b.w, b.h, [150, 20, 10], [30, 0, 0]);
            // The city, black against it, and a red line falling off a cliff across it.
            let mut x = 0.0;
            let mut i = 0u32;
            while x < w {
                let bw = w * (0.06 + (hash2(seed ^ 0xc1, i) % 6) as f32 * 0.015);
                let bh = h * (0.2 + (hash2(seed ^ 0xc2, i) % 30) as f32 * 0.01);
                fill(img, &quad(x, h - bh, bw, bh), [10, 4, 4]);
                (x, i) = (x + bw, i + 1);
            }
            let k = ease_out(through(t, 1200));
            let pts = [(w * 0.05, h * 0.2), (w * 0.4, h * 0.26), (w * 0.55, h * 0.24), (w * (0.6 + 0.3 * k), h * (0.24 + 0.6 * k))];
            let th = (u as f32 * 1.2).max(1.0);
            for p in pts.windows(2) {
                fill(img, &[p[0], p[1], (p[1].0, p[1].1 + th), (p[0].0, p[0].1 + th)], [255, 60, 40]);
            }
            say_landed(img, b, &[t::AD_BEANS_1.t()], &slams, t, b.h / 2, 2, WHITE);
        }
        BeansShot::Bucket => {
            img.rect_v(0, 0, b.w, b.h, [60, 50, 40], [20, 16, 10]);
            let lid = through(t - 300, 300);
            bucket(img, w * 0.5, h * 0.94, h * 0.5, lid);
            // Beans, out over the top, pouring.
            if t > 300 {
                for i in 0..18u32 {
                    let k = ((t - 300) as f32 / 1200.0 + (hash2(seed ^ 0xbe, i) % 100) as f32 / 100.0) % 1.0;
                    let dx = ((hash2(seed ^ 0xbf, i) % 100) as f32 / 100.0 - 0.5) * w * 0.6;
                    let (x, y) = (w * 0.5 + dx * k, h * 0.44 - h * 0.25 * (1.0 - (2.0 * k - 1.0).powi(2)) + k * h * 0.5);
                    oval(img, x, y, (u as f32 * 1.2).max(1.0), (u as f32 * 0.8).max(0.7), [130, 70, 30]);
                }
            }
            say_landed(img, b, &[t::AD_BEANS_2.t()], &slams, t, b.h / 5, 2, [255, 210, 90]);
        }
        BeansShot::Years => {
            let gold_now = slams.get(1).is_some_and(|a| t >= *a);
            if gold_now {
                sunburst(img, w / 2.0, h * 0.6, 12.0, super::show::steps(t) * 0.04, [255, 196, 40], [230, 120, 20], 0, b.h);
            } else {
                img.rect_v(0, 0, b.w, b.h, [60, 50, 40], [20, 16, 10]);
            }
            for i in 0..3 {
                bucket(img, w * (0.25 + 0.25 * i as f32), h * 0.96, h * 0.34, 0.0);
            }
            say_landed(img, b, &[t::AD_BEANS_3.t(), t::AD_BEANS_4.t()], &slams, t, b.h * 3 / 10, 2, WHITE);
        }
        BeansShot::Logo => {
            img.fill([10, 10, 10]);
            img.rect(0, (h * 0.42) as i32, b.w, (h * 0.18) as i32, [200, 20, 10]);
            burst(img, w * 0.82, h * 0.2, h * 0.08, h * 0.16, 10, [255, 220, 40], seed);
            say_landed(img, b, &[t::AD_BEANS_LOGO.t()], &slams, t, b.h * 3 / 10, 2, WHITE);
            if slams.first().is_some_and(|a| t >= *a + 400) {
                say(img, b, t::AD_BEANS_END.t(), (h * 0.66) as i32, 1, [255, 220, 40], None);
            }
            call_line(img, b, t::AD_BEANS_CALL.t(), (h * 0.76) as i32, WHITE);
            fine_print(img, b, t::AD_BEANS_FINE.t(), [200, 200, 200]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_spot_is_nine_seconds_of_cues_and_draws_at_every_size() {
        cue::check::cues("gold", &GOLD, LONG);
        cue::check::cues("tub", &TUB, LONG);
        cue::check::cues("backwards", &REV, LONG);
        cue::check::cues("bullrush", &PILL, LONG);
        cue::check::cues("pickotron", &CPU, LONG);
        cue::check::cues("beans", &BEANS, LONG);
        for (w, h) in [(40, 30), (60, 45), (80, 60), (448, 336), (4, 3), (1, 1)] {
            let b = Lay::boxed(w, h, false);
            let mut img = Img::new(w, h);
            for (i, _) in DECK.iter().enumerate() {
                for ms in (0..LONG).step_by(250) {
                    draw(i, ms, &b, &mut img, 7);
                    assert!(pace(i, ms) >= 4);
                }
            }
        }
        assert!(STOCKS.iter().any(|s| s.sym == the_pick()));
    }

    #[test]
    fn a_spot_moves_and_its_box_is_never_all_one_color() {
        let b = Lay::boxed(40, 30, false);
        for (i, ad) in DECK.iter().enumerate() {
            let mut seen = std::collections::HashSet::new();
            for ms in (0..LONG).step_by(500) {
                let mut img = Img::new(40, 30);
                draw(i, ms, &b, &mut img, 3);
                let colors: std::collections::HashSet<[u8; 3]> = (0..30).flat_map(|y| (0..40).map(move |x| (x, y))).map(|(x, y)| img.get(x, y)).collect();
                assert!(colors.len() >= 2, "{ad:?} at {ms}: one color");
                seen.insert(img.px);
            }
            assert!(seen.len() > 8, "{ad:?}: {} different pictures", seen.len());
        }
    }
}
