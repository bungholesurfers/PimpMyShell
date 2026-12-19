//! The skater's HUD, over his picture: what a skate game of the day had on its screen, in PTV's own look and places.
//!
//! - **The tank**, top left under the LIVE box, where the flag's number used to be read: the number big (what a person reads off a
//!   set at a glance), a sight glass under it filled to the level in what the tank holds, amber and pulsing when it's nearly
//!   full, an arrow for which way it last went, and under that whatever the number's small line says (with the signal lost, the
//!   last level).
//! - **The special gauge**, a suit's hose of toy blocks under the sight glass (a bar two pixels tall on a set): it fills as
//!   he lands tricks, a bail empties it, a while without any drains it; full, it's lit, its blocks run through the colours
//!   with a shine going along them, and it says SPECIAL.
//! - **The trick line**, on the card at the top in the middle, over the sky (where nothing of his is, whatever the camera): its
//!   points and `X n` over the names, the names strung with `+`, each name the other colour of two from the one before, onto a
//!   second line for a long combo (its latest two lines); each word worn, edged, leant and a little
//!   off its line, and dropped in as it's called. Yellow for a moment as a combo lands; red and dropping, and SPLASHDOWN, if he
//!   bails. On a set, as many of the latest names as fit, the two colours too.
//! - **The balance meter**, an arc of blocks over his head while he balances (a manual, a grind, a stand, the pogo), its pointer
//!   swinging with the very number he's balancing by; where his head is in the picture, as the camera has it.
//! - **The stance word**, small, under the score: SWITCH or FAKIE, while he rides that way.
//! - **The clock**, top right on the card: what's left of his two minutes, while he's on them.
//! - **The session's score**, on the card, under the tank on the left (the top right is Earth's): every trick landed since the tank
//!   was last flushed, and BANKED as it is.
//!
//! In the TVs' letters on a set, in PTV's round ones on the card (bumps.rs's `Rows::text` is both), the card's inside title safe;
//! on the card a little smaller than the package (`dot`), as small as THC's and P&D's words are, so that he's the picture.
//! Its words are `[ptv]`'s; a trick's name is its own (tricks.rs).
//!
//! On the card his picture comes sixty times a second, and smooth letters cost too much to set afresh in each: every word is set
//! once and kept (`Word`), worn and all, and a number that counts up (a manual's points, the score) is laid a digit at a time from
//! kept digits, so that no picture pays for more than a new word; and the words it's sure to need (the tricks' names, the digits)
//! are set with its first picture (`warm`), not one by one as he first does each trick. The balance meter's arc is drawn once and
//! kept the same way; only its pointer is drawn each picture.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use super::super::bumps::{INK, PEE, RED, Rows, Sc, WHITE};
use pms_skate::world::Ridden;

use super::super::look::{Fill, Scene, Trend};
use pms_draw::solid::{Rgb, hue, mix, noise};
use crate::lang::ptv as t;

const AMBER: Rgb = [255, 120, 40];
const WASTE: Rgb = [138, 128, 104];
const WATER: Rgb = [72, 150, 232];
const GLASS: Rgb = [28, 32, 52];
const GLASS_LOST: Rgb = [34, 34, 34];
const RIM: Rgb = [206, 210, 226];
const UP: Rgb = [70, 226, 96];
const DOWN: Rgb = [236, 56, 56];
/// What the HUD's drawn in with the signal lost: no colour in it at all, as nothing on the picture has then.
const GREY: Rgb = [154, 154, 154];
/// The special gauge's blocks as they fill, before it's lit: orange, not the tank's yellow.
const ZEST: Rgb = [255, 146, 28];
/// The balance meter's blocks: steady in the middle, getting away from him, and lost.
const STEADY: Rgb = [92, 222, 120];
const LOSING: Rgb = [236, 68, 52];

/// A trick as the trick line names it: how far round he turned doing it (in half turns: 180, 360), and what it's called.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Named {
    pub halves: i32,
    pub name: &'static str,
}

impl Named {
    /// How far round it was, as it goes before its name.
    fn round(&self) -> Option<String> {
        (self.halves > 0).then(|| (self.halves * 180).to_string())
    }

    fn width(&self, d: i64) -> i64 {
        width(self.name, d) + self.round().map_or(0, |r| counted_width(&r, d) + advance(" ", d))
    }

    /// Laid from (`x`, `y`).
    fn say(&self, rows: &mut Rows, (x, y): (i64, i64), d: i64, col: Rgb, how: Set) {
        let x = match self.round() {
            Some(r) => count_as(rows, &r, (x, y), d, col, how) + advance(" ", d),
            None => x,
        };
        say_as(rows, self.name, (x, y), d, col, how);
    }
}

/// What the trick line says at a moment: the tricks called so far in the combo, how long ago each was called, what they're worth
/// and how many times over; how long ago the combo was landed, or he bailed, if either.
#[derive(Clone, PartialEq, Debug, Default)]
pub(super) struct Line {
    pub names: Vec<Named>,
    pub ages: Vec<f32>,
    pub points: i64,
    pub landed: Option<f32>,
    pub bailed: Option<f32>,
    /// How long ago somebody ran into him, for a few seconds after: not a fall of his own, so another word for it, said as a bail is.
    pub crash: Option<f32>,
}

/// Where he is in the picture, in its pixels, for what the HUD hangs on him: across his middle, the top of him, his left side, and
/// halfway down him.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub(super) struct Him {
    pub mid: f32,
    pub top: f32,
    pub left: f32,
    pub middle: f32,
}

/// The special gauge: how full it is, and whether it's lit.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub(super) struct Special {
    pub level: f32,
    pub lit: bool,
}

/// The rest of what the HUD says of him at a moment: the special gauge; his balance, if he's balancing (how far it's gone, -1 to 1,
/// and whether it's between nose and tail) with where he is in the picture; how he's riding; and what's left of his two minutes, in
/// seconds.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub(super) struct More {
    pub special: Special,
    pub balance: Option<((f32, bool), Him)>,
    pub ridden: Option<Ridden>,
    pub left: Option<f32>,
    /// He's in the porta-pod: which side of the picture it's on (1, the right), and how long he's been in it, 0 to 1 of it.
    pub away: Option<(f32, f32)>,
    /// He's in the home shot, where the flag's cloth is beside the gauge: the score goes under it.
    pub home: bool,
}

/// How long a landed line stays up, and a bailed one, in seconds.
const STAYS: f32 = 1.3;

fn card() -> bool {
    super::super::fine::fine()
}

/// How wide `text` is at `d` pixels a dot: the TVs' letters on a set, the card's own on the card.
fn width(text: &str, d: i64) -> i64 {
    if card() { super::super::fine::width(text, d) } else { (text.chars().count() as i64 * 4 - 1).max(0) * d }
}

/// How far the pen goes for `text`, to where the next letter would start.
fn advance(text: &str, d: i64) -> i64 {
    if card() { super::super::fine::advance(text, d) } else { text.chars().count() as i64 * 4 * d }
}

fn fill(rows: &mut Rows, (x0, y0, x1, y1): (i64, i64, i64, i64), c: Rgb) {
    for y in y0..y1 {
        for x in x0..x1 {
            rows.set(x, y, c);
        }
    }
}

/// `c` over the pixel at (`x`, `y`), `k` of it.
fn blend(rows: &mut Rows, x: i64, y: i64, c: Rgb, k: f32) {
    if k <= 0.0 || x < 0 || y < 0 || x >= rows.w || y >= rows.h {
        return;
    }
    let at = (y * rows.w + x) as usize;
    rows.px[at] = if k >= 1.0 { c } else { mix(rows.px[at], c, k) };
}

/// How a word's set: plainly, with its ink edge; or worn, for the trick line.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Set {
    Plain,
    Worn,
}

/// A word as it was set for the card, or anything else drawn once and kept (the balance meter's arc), with its ink edge: its box
/// (wider than its letters by `pad` each way), and each pixel's color, already times how much of what's under it it covers, and that.
struct Word {
    w: usize,
    pad: i64,
    px: Vec<[u8; 4]>,
}

impl Word {
    /// `text` at `d` pixels a dot in `col`: set on black and on white, and what's left of the white is what shows through.
    fn of(text: &str, d: i64, col: Rgb) -> Word {
        let pad = 2 * d + 2;
        let (w, h) = (width(text, d) + 2 * pad, 5 * d + 2 * pad);
        Word::set(w, h, pad, |r| r.text(text, pad, col, d, Some(pad), Some(INK)))
    }

    /// What `draw` draws on a `w` by `h` box, kept: drawn on black and on white, and what's left of the white is what shows through.
    fn set(w: i64, h: i64, pad: i64, draw: impl Fn(&mut Rows)) -> Word {
        let on = |ground: u8| {
            let mut r = Rows { px: vec![[ground; 3]; (w * h) as usize], w, h };
            draw(&mut r);
            r.px
        };
        let (black, white) = (on(0), on(255));
        let px = black.iter().zip(&white).map(|(b, wh)| [b[0], b[1], b[2], (0..3).map(|c| 255 - i32::from(wh[c]) + i32::from(b[c])).max().unwrap_or(0).clamp(0, 255) as u8]).collect();
        Word { w: w as usize, pad, px }
    }

    /// `text` worn, for the trick line, after a skate game's grungy letters but PTV's own: each letter a little off the line and the
    /// word leant forward, lighter at the top of its letters and deeper at their foot, flecked and scratched, edged in ink, with a
    /// hard shadow down and to the right. Each word's wear its own, the same every time it's set.
    fn worn(text: &str, d: i64, col: Rgb) -> Word {
        let seed = text.bytes().fold(17i64, |h, b| (h * 31 + i64::from(b)) & 0xff_ffff);
        let jig = (d / 3).max(1);
        let pad = 2 * d + 2 + jig;
        let (w, h) = (width(text, d) + 2 * pad, 5 * d + 2 * pad);
        let plain = Word::set(w, h, pad, |r| {
            let (mut pen, mut one) = (pad, [0u8; 4]);
            for (i, ch) in text.chars().enumerate() {
                let letter: &str = ch.encode_utf8(&mut one);
                let up = (noise(&[seed, i as i64, 3]) % 3 - 1) * jig;
                r.text(letter, pad + up, col, d, Some(pen), Some(INK));
                pen += advance(letter, d);
            }
        });
        let (top, foot) = (mix(col, WHITE, 0.45), mix(col, [col[0] / 2, col[1] / 3, col[2] / 4], 0.55));
        let (cap0, cap1) = (pad as f32, (pad + 5 * d) as f32);
        // Leant: each row this much further right than the one under it, and wider by as much.
        let lean = 0.17f32;
        let more = (h as f32 * lean).ceil() as usize + (d / 2).max(1) as usize;
        let (ow, oh) = (plain.w + more, h as usize + (d / 2).max(1) as usize);
        let mut px = vec![[0u8; 4]; ow * oh];
        let speck = (d / 2).max(1);
        for y in 0..h as usize {
            let shift = ((h as usize - 1 - y) as f32 * lean).round() as usize;
            // A scratch across the word, now and then: a row lighter than it should be.
            let scratch = noise(&[seed, y as i64 / 2, 9]) < 22;
            for x in 0..plain.w {
                let [r, g, b, a] = plain.px[y * plain.w + x];
                if a == 0 {
                    continue;
                }
                let k = f32::from(a) / 255.0;
                let c = [r, g, b].map(|v| (f32::from(v) / k).min(255.0) as u8);
                // The letters' own colour (not their ink edge): shaded down them, flecked and scratched.
                let near = (0..3).map(|i| (i32::from(c[i]) - i32::from(col[i])).abs()).max().unwrap_or(0) < 60;
                let c = if near {
                    let shade = mix(top, foot, (y as f32 - cap0) / (cap1 - cap0));
                    let fleck = noise(&[seed, x as i64 / speck, y as i64 / speck, 1]) > 222;
                    if fleck {
                        mix(shade, INK, 0.6)
                    } else if scratch {
                        mix(shade, WHITE, 0.5)
                    } else {
                        shade
                    }
                } else {
                    c
                };
                px[y * ow + x + shift] = [(f32::from(c[0]) * k) as u8, (f32::from(c[1]) * k) as u8, (f32::from(c[2]) * k) as u8, a];
            }
        }
        // The hard shadow: ink under whatever's left uncovered, down and to the right.
        let off = (d / 2).max(1) as usize;
        let lit: Vec<u8> = px.iter().map(|p| p[3]).collect();
        for y in off..oh {
            for x in off..ow {
                let s = (u32::from(lit[(y - off) * ow + x - off]) * 150 / 255) as u8;
                let p = &mut px[y * ow + x];
                if s > 0 && p[3] < 255 {
                    p[3] = (u32::from(p[3]) + u32::from(s) * (255 - u32::from(p[3])) / 255) as u8;
                }
            }
        }
        Word { w: ow, pad, px }
    }

    /// Laid on `rows`, its letters' top left at (`x`, `y`).
    fn on(&self, rows: &mut Rows, (x, y): (i64, i64)) {
        let (x0, y0) = (x - self.pad, y - self.pad);
        for (j, row) in self.px.chunks(self.w).enumerate() {
            let py = y0 + j as i64;
            if py < 0 || py >= rows.h {
                continue;
            }
            let line = (py * rows.w) as usize;
            for (i, o) in row.iter().enumerate() {
                let px = x0 + i as i64;
                if o[3] == 0 || px < 0 || px >= rows.w {
                    continue;
                }
                let under = &mut rows.px[line + px as usize];
                if o[3] == 255 {
                    under.copy_from_slice(&o[..3]);
                } else {
                    let keep = 255 - u32::from(o[3]);
                    for (u, v) in under.iter_mut().zip(o) {
                        *u = (u32::from(*v) + (u32::from(*u) * keep + 127) / 255).min(255) as u8;
                    }
                }
            }
        }
    }
}

/// What a kept word is: what it says, how big, in what color and how.
type Said = (String, i64, Rgb, Set);

thread_local! {
    /// The words the card's HUD has set, by what they say, how big, in what color and how.
    static WORDS: RefCell<HashMap<Said, Rc<Word>>> = RefCell::new(HashMap::new());
    /// The balance meter's arc, by its size, drawn once, on a set or the card.
    static ARCS: RefCell<HashMap<(i64, bool, bool), Rc<Word>>> = RefCell::new(HashMap::new());
}

/// What's kept on this thread goes.
pub(super) fn forget() {
    WORDS.with_borrow_mut(HashMap::clear);
    ARCS.with_borrow_mut(HashMap::clear);
}

/// The kept word for `text` at `d` in `col`, set `how`: set now, if it's not been.
fn kept(text: &str, d: i64, col: Rgb, how: Set) -> Rc<Word> {
    WORDS.with_borrow_mut(|kept| {
        // More than a session's worth of words is something saying a new one every picture: start again.
        if kept.len() > 320 {
            kept.clear();
        }
        kept.entry((text.to_string(), d, col, how))
            .or_insert_with(|| {
                Rc::new(match how {
                    Set::Plain => Word::of(text, d, col),
                    Set::Worn => Word::worn(text, d, col),
                })
            })
            .clone()
    })
}

/// `text` from (`x`, `y`), `d` pixels a dot, in `col` with an ink edge: on the card, from what's kept of it.
fn say(rows: &mut Rows, text: &str, (x, y): (i64, i64), d: i64, col: Rgb) {
    say_as(rows, text, (x, y), d, col, Set::Plain);
}

/// The same, set `how` on the card (a set has only its dots).
fn say_as(rows: &mut Rows, text: &str, (x, y): (i64, i64), d: i64, col: Rgb, how: Set) {
    if text.is_empty() {
        return;
    }
    if !card() {
        return rows.text(text, y, col, d, Some(x), Some(INK));
    }
    kept(text, d, col, how).on(rows, (x, y));
}

/// A number, or anything else that changes a letter at a time (`690 X 2`), from (`x`, `y`): on the card, a letter at a time from
/// kept letters, so that counting up sets nothing new. Where its last letter ends.
fn count(rows: &mut Rows, text: &str, (x, y): (i64, i64), d: i64, col: Rgb) -> i64 {
    count_as(rows, text, (x, y), d, col, Set::Plain)
}

fn count_as(rows: &mut Rows, text: &str, (x, y): (i64, i64), d: i64, col: Rgb, how: Set) -> i64 {
    if !card() {
        say(rows, text, (x, y), d, col);
        return x + width(text, d);
    }
    let (mut pen, mut end) = (x, x);
    let mut letter = [0u8; 4];
    for ch in text.chars() {
        let one: &str = ch.encode_utf8(&mut letter);
        if ch != ' ' {
            say_as(rows, one, (pen, y), d, col, how);
            end = pen + width(one, d);
        }
        pen += advance(one, d);
    }
    end
}

/// How wide `count` lays `text`.
fn counted_width(text: &str, d: i64) -> i64 {
    if !card() {
        return width(text, d);
    }
    let mut letter = [0u8; 4];
    let n = text.chars().count();
    text.chars().enumerate().map(|(i, ch)| if i + 1 < n { advance(ch.encode_utf8(&mut letter), d) } else { width(ch.encode_utf8(&mut letter), d) }).sum()
}

/// A number with its thousands marked, as the games' scores were: 28,796.
fn grouped(n: i64) -> String {
    let digits = n.abs().to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3 + 1);
    if n < 0 {
        out.push('-');
    }
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

/// The HUD over `rows`, a picture of `s` at `ms`, its graphics kept inside `graphics` (left, top, width, height) if that's given.
pub(super) fn draw(rows: &mut Rows, sc: &Sc, s: &Scene, line: &Line, more: &More, graphics: Option<(usize, usize, usize, usize)>, ms: i64) {
    let (left, top, right, foot) = graphics.map_or((0, 0, rows.w, rows.h), |(x, y, w, h)| (x as i64, y as i64, (x + w) as i64, (y + h) as i64));
    if s.skate.bare {
        return;
    }
    let card = super::super::fine::own_sizes();
    // The package's dots (the LIVE box's, which the left column starts under), and the HUD's own: on the card a little smaller (4
    // pixels on 480 lines to its 5), as THC's and P&D's are; on a set, the same pixel.
    let p = sc.t.max(1);
    let d = if card { dot(sc) } else { p };
    if card && WORDS.with_borrow(HashMap::is_empty) {
        warm(sc, d);
    }
    // The balance meter first, under everything else.
    if let Some((balance, him)) = more.balance.filter(|_| !s.lost) {
        meter(rows, balance, him, (left, top, right, foot), d, card);
    }
    // The tank, under the LIVE box; the trick, low in the middle; the session's score, under the tank; the gauge, under that.
    if !s.words.is_empty() {
        tank(rows, s, (left + p, top + 8 * p), d, card, ms);
    }
    trick(rows, sc, s, line, (left, top, right, foot), d, card, ms);
    // The gauge, under the sight glass; then the small line, when there is one (a flush, a tour of the other tanks); the score
    // under that (the card's), and the stance word under it all.
    let small = s.small.is_some() || s.aside.0.is_some();
    let under = if small { 7 * d } else { 0 };
    let column = top + 8 * p;
    special(rows, s, more.special, (left + p, if card { column + 15 * d } else { top + 23 * p }), d, card, more.home && !small, ms);
    let under = under + if more.home { 13 * d } else { 0 };
    score(rows, s, (left + p, column + 22 * d + under), d, card, ms);
    // On a set, only with no small line: there's no room for both over the trick line.
    if let Some(ridden) = more.ridden.filter(|_| !s.lost && (card || !small)) {
        let word = match ridden {
            Ridden::Switch => t::HUD_SWITCH.t(),
            Ridden::Fakie => t::HUD_FAKIE.t(),
        };
        let y = if card { column + 29 * d + under } else { top + 26 * p };
        say(rows, word, (left + p, y), d, PEE);
    }
    // What's left of his two minutes, top right; the last ten seconds of it red by turns.
    if let Some(secs) = more.left.filter(|_| card && !s.lost) {
        let secs = secs.ceil() as i64;
        let clock = format!("{}:{:02}", secs / 60, secs % 60);
        count(rows, &clock, (right - p - counted_width(&clock, 2 * d), top + p), 2 * d, if secs <= 10 && secs % 2 == 1 { RED } else { WHITE });
    }
    if let Some(away) = more.away.filter(|_| !s.lost) {
        tinkle(rows, away, (left, top, right, foot), d, ms);
    }
}

/// While he's in the porta-pod, what's heard of it from outside: TINKLE, over a gauge that fills from the bottom while he's in
/// there, drops falling into it, till he's out.
fn tinkle(rows: &mut Rows, (side, k): (f32, f32), (left, top, right, foot): (i64, i64, i64, i64), d: i64, ms: i64) {
    let word = t::HUD_TINKLE.t();
    let (gw, gh) = (3 * d, 18 * d);
    let tw = width(word, d);
    // Its column, against the edge the pod's nearer; a little under the middle of the picture.
    let half = tw.max(gw) / 2;
    let cx = if side > 0.0 { right - 3 * d - half } else { left + 3 * d + half };
    let gy = (top + foot) / 2 - gh / 3;
    say(rows, word, (cx - tw / 2, gy - 10 * d), d, PEE);
    let gx = cx - gw / 2;
    fill(rows, (gx - d, gy - d, gx + gw + d, gy + gh + d), INK);
    fill(rows, (gx, gy, gx + gw, gy + gh), GLASS);
    let full = (gh as f32 * k.clamp(0.0, 1.0)).round() as i64;
    fill(rows, (gx, gy + gh - full, gx + gw, gy + gh), PEE);
    // The drops: two at a time, falling from under the word into the top of it.
    if k < 1.0 {
        for n in 0..2 {
            let u = ((ms + n * 330).rem_euclid(660)) as f32 / 660.0;
            let y = gy - 4 * d + (u * 4.0 * d as f32) as i64;
            fill(rows, (cx - d / 2, y, cx - d / 2 + d.max(1), y + 2 * d), PEE);
        }
    }
}

/// The words the card's HUD is sure to say, set now and kept, with its first picture: a word's first setting costs more than the
/// rest of a picture of his does (its letters are cut for its size, then set on two grounds, and worn), and a trick's name would
/// otherwise be set as he first does it, a hitch in the trick. Each name in the trick line's two colours, and red for a bail.
fn warm(sc: &Sc, d: i64) {
    let base = named(sc);
    for trick in super::tricks::Trick::ALL {
        for col in [WHITE, PEE, RED] {
            kept(super::tricks::name(trick), base, col, Set::Worn);
        }
    }
    let mut rows = Rows { px: vec![[0; 3]; 1], w: 1, h: 1 };
    for col in [WHITE, PEE, RED] {
        kept("+", base, col, Set::Worn);
    }
    kept(t::HUD_BAIL.t(), base, RED, Set::Worn);
    say(&mut rows, t::HUD_SESSION.t(), (0, 0), d, WHITE);
    say(&mut rows, t::HUD_BANKED.t(), (0, 0), d, WHITE);
    for col in [WHITE, PEE] {
        say(&mut rows, t::HUD_SPECIAL.t(), (0, 0), d, col);
    }
    say(&mut rows, t::HUD_SWITCH.t(), (0, 0), d, PEE);
    say(&mut rows, t::HUD_FAKIE.t(), (0, 0), d, PEE);
    for col in [WHITE, RED] {
        count(&mut rows, "0123456789:", (0, 0), 2 * d, col);
        count_as(&mut rows, "0123456789", (0, 0), base, col, Set::Worn);
    }
    count(&mut rows, "01", (0, 0), hundred(d), WHITE);
    count(&mut rows, "0123456789X", (0, 0), d, PEE);
    count_as(&mut rows, "0123456789,X", (0, 0), base, PEE, Set::Worn);
    count(&mut rows, "0123456789%ABCDEFGHIJKLMNOPQRSTUVWXYZ", (0, 0), d, WHITE);
}

/// How big the trick line's names are on the card: the HUD's own dots (`dot`); on a set, its dots.
fn named(sc: &Sc) -> i64 {
    if super::super::fine::own_sizes() { dot(sc) } else { sc.t.max(1) }
}

/// The HUD's dots on the card: a pixel for every 120 lines of the picture, a little under the package's (fine.rs's `package`).
fn dot(sc: &Sc) -> i64 {
    (sc.h as i64 / 120).max(1)
}

/// The tank's number as its digits and its sign: a hundred has none, to keep clear of the flag beside it.
fn number(words: &str) -> (&str, &str) {
    match words.strip_suffix('%') {
        Some(n) if n.chars().count() >= 3 => (n, ""),
        Some(n) => (n, "%"),
        None => (words, ""),
    }
}

/// How big the card sets a hundred: an eighth smaller than its two digits, to end short of the flag's cloth beside it.
fn hundred(d: i64) -> i64 {
    2 * d - d / 4
}

/// The tank, from (`x`, `y`): its number, its arrow, its sight glass, a drop on its way in, and its small line.
fn tank(rows: &mut Rows, s: &Scene, (x, y): (i64, i64), d: i64, card: bool, ms: i64) {
    let lost = s.lost;
    let paper = if lost { GREY } else { WHITE };
    // Its digits twice the size of anything else on the picture, its percent sign small.
    let (digits, sign) = number(&s.words);
    let big = if card && digits.chars().count() >= 3 { hundred(d) } else { 2 * d };
    let after = count(rows, digits, (x, y), big, paper) + d;
    say(rows, sign, (after, y), d, paper);
    // Which way it last went: an arrow beside it, as a ticker's.
    if let Some(trend) = s.trend.filter(|_| !lost) {
        let (ax, ay, col) = (after, y + 6 * d, if trend == Trend::Up { UP } else { DOWN });
        for row in 0..3 {
            let half = if trend == Trend::Up { row } else { 2 - row };
            fill(rows, (ax + (2 - half) * d, ay + row * d, ax + (3 + half) * d, ay + (row + 1) * d), col);
        }
    }
    // The sight glass under it.
    let (gx, gy, gw, gh) = (x, y + 11 * d, 18 * d, if card { 3 * d } else { 4 * d });
    let rim = if card { (d / 3).max(1) } else { 1 };
    let (full, inside) = glass(rows, (gx, gy, gw, gh), rim, s, ms, card);
    // A drop on its way in, as the tank's just gone up.
    if let Some(stage) = s.drop.filter(|st| !lost && *st < 5) {
        let dx = gx + rim + full.min(inside - d);
        let dy = gy - (5 - i64::from(stage)) * d;
        fill(rows, (dx, dy, dx + d, dy + d), PEE);
    }
    // The small line: whatever goes under the number; on a set, under the special gauge, which is under the glass.
    if let Some(small) = s.small.as_ref().or(s.aside.0.as_ref()) {
        count(rows, small, (x, gy + gh + 2 * d + if card { 3 * d } else { 3 }), d, paper);
    }
}

/// The trick line, low in the middle: not under a band or a credit on a set, which has no room for both.
#[allow(clippy::too_many_arguments)]
fn trick(rows: &mut Rows, sc: &Sc, s: &Scene, line: &Line, (left, top, right, foot): (i64, i64, i64, i64), d: i64, card: bool, ms: i64) {
    let covered = !card && (s.lower.is_some() || s.credit.is_some());
    if (line.names.is_empty() && line.crash.is_none()) || s.lost || covered {
        return;
    }
    // Going: a landed line blinks out, in its last third of a second.
    if line.landed.is_some_and(|age| age > STAYS - 0.35 && ((age * 12.0) as i64) % 2 == 1) {
        return;
    }
    if !card {
        return set_line(rows, line, foot, d);
    }
    let nd = named(sc);
    // At the top, over the sky, where nothing of his ever is (low in the middle, a chase camera's board was under it): clear of the
    // left column (the tank, the gauge, the score) and as much at the right, so that the lines are in the middle.
    let column = 30 * nd;
    let room = (right - left - 2 * column).max(20 * nd);
    let middle = (left + right) / 2;
    // The names, strung: each line as many as fit, a plus between, and a plus to begin a line that goes on from the one before.
    let plus = advance(" ", nd) + width("+", nd) + advance(" ", nd);
    let mut lines: Vec<Vec<usize>> = vec![Vec::new()];
    let mut wide = 0;
    for (i, name) in line.names.iter().enumerate() {
        let w = name.width(nd);
        let last = lines.len() - 1;
        if !lines[last].is_empty() && wide + plus + w > room {
            lines.push(vec![i]);
            wide = plus + w;
        } else {
            wide += if lines[last].is_empty() { if last > 0 { plus + w } else { w } } else { plus + w };
            lines[last].push(i);
        }
    }
    // A long combo's last two lines.
    let lines = &lines[lines.len().saturating_sub(2)..];
    let pitch = 11 * nd / 2;
    let first_top = top + 2 * nd + pitch;
    let bailed = line.bailed.or(line.crash);
    // A bail: the lot goes red and drops, and SPLASHDOWN where the points were.
    let fall = |age: f32| (age * age * 9.0 * nd as f32) as i64;
    let flash = line.landed.is_some_and(|age| age < 0.3);
    for (k, names) in lines.iter().enumerate() {
        let mut w = names.iter().map(|i| line.names[*i].width(nd)).sum::<i64>() + plus * (names.len() as i64 - 1);
        let continues = names.first().is_some_and(|i| *i > 0);
        if continues {
            w += plus;
        }
        let mut pen = middle - w / 2;
        let y = first_top + k as i64 * pitch + bailed.map_or(0, fall);
        for (n, i) in names.iter().enumerate() {
            let name = line.names[*i];
            let col = if bailed.is_some() {
                RED
            } else if flash || i % 2 == 1 {
                PEE
            } else {
                WHITE
            };
            if n > 0 || continues {
                say_as(rows, "+", (pen + advance(" ", nd), y), nd, if bailed.is_some() { RED } else { WHITE }, Set::Worn);
                pen += plus;
            }
            // Dropped in as it's called: from a little above, past its place and back.
            let age = line.ages.get(*i).copied().unwrap_or(1.0);
            let bounce = if age < 0.3 { (-(2.2 * nd as f32) * (1.0 - age / 0.3).powi(2) + (age / 0.3 * std::f32::consts::PI).sin() * nd as f32 * 0.6) as i64 } else { 0 };
            name.say(rows, (pen, y + bounce), nd, col, Set::Worn);
            pen += name.width(nd);
        }
    }
    // Over the names: the points and how many times over, or SPLASHDOWN.
    let py = first_top - 11 * nd / 2;
    if let Some(age) = bailed {
        let word = if line.crash.is_some() { t::HUD_CRASH.t() } else { t::HUD_BAIL.t() };
        let shake = ((ms / 40) % 3 - 1) * (nd / 3) * i64::from(age < 0.5);
        say_as(rows, word, (middle - width(word, nd) / 2 + shake, py), nd, RED, Set::Worn);
    } else if line.points > 0 {
        let times = line.names.len() as i64;
        let worth = if times > 1 { format!("{} X {times}", grouped(line.points)) } else { grouped(line.points) };
        // It pops as it lands.
        let pop = if line.landed.is_some_and(|age| age < 0.2) { -(nd / 2) } else { 0 };
        count_as(rows, &worth, (middle - counted_width(&worth, nd) / 2, py + pop), nd, PEE, Set::Worn);
    }
}

/// The trick line on a set: low on the left, as many of the latest names as fit its line, each the other colour from the one before,
/// a plus between; yellow as it lands, red SPLASHDOWN if he bails.
fn set_line(rows: &mut Rows, line: &Line, foot: i64, d: i64) {
    let (x, ty, room) = (2 * d, foot - 16 * d, rows.w - 4 * d);
    if line.bailed.or(line.crash).is_some() {
        return say(rows, if line.crash.is_some() { t::HUD_CRASH.t() } else { t::HUD_BAIL.t() }, (x, ty), d, RED);
    }
    let plus = width("+", d) + 2 * advance(" ", d);
    let mut from = line.names.len() - 1;
    let mut wide = line.names[from].width(d);
    while from > 0 && wide + plus + line.names[from - 1].width(d) <= room {
        from -= 1;
        wide += plus + line.names[from].width(d);
    }
    let flash = line.landed.is_some_and(|age| age < 0.3);
    let mut pen = x;
    for (i, name) in line.names.iter().enumerate().skip(from) {
        if i > from {
            say(rows, "+", (pen + advance(" ", d), ty), d, WHITE);
            pen += plus;
        }
        name.say(rows, (pen, ty), d, if flash || i % 2 == 1 { PEE } else { WHITE }, Set::Plain);
        pen += name.width(d);
    }
}

/// The session's score, on the card: a line from (`x`, `y`), in the tank's column on the left, under its glass and whatever's
/// under that, and under the flag's cloth; never at the top right, where Earth is. BANKED, for a few seconds, as a flush banks it.
fn score(rows: &mut Rows, s: &Scene, (x, y): (i64, i64), d: i64, card: bool, ms: i64) {
    if card && !s.lost {
        let (label, score) = match s.skate.banked.filter(|(_, at)| (0..4000).contains(&(ms - at))) {
            Some((banked, _)) => (t::HUD_BANKED.t(), banked),
            None => (t::HUD_SESSION.t(), s.skate.score),
        };
        say(rows, label, (x, y), d, WHITE);
        count(rows, &score.to_string(), (x + width(label, d) + 3 * d, y), d, PEE);
    }
}

/// The special gauge from (`x`, `y`): on the card a suit's hose, a coupling at its end and a tube of toy blocks that fill as `g`
/// is, SPECIAL beside it when it's lit (`under` it, where the flag's beside it); on a set a bar two pixels tall under the sight glass. Lit, its blocks run through the
/// colours and a shine goes along them, a pure function of the time. Where its foot is.
#[allow(clippy::too_many_arguments)]
fn special(rows: &mut Rows, s: &Scene, g: Special, (x, y): (i64, i64), d: i64, card: bool, under: bool, ms: i64) -> i64 {
    let lost = s.lost;
    let level = if lost { 0.0 } else { g.level.clamp(0.0, 1.0) };
    let lit = g.lit && !lost;
    let time = ms.rem_euclid(1_000_000) as f32 / 1000.0;
    // A block's colour, `u` of the way along: orange as it fills; lit, round the colours, running along it.
    let block = |u: f32| if lit { mix(hue(time * 0.7 - u * 0.9), WHITE, 0.15) } else { ZEST };
    if !card {
        let (w, h) = (18, 2);
        let full = (w as f32 * level).round() as i64;
        let shine = ((time * 1.6).fract() * (w + 6) as f32) as i64 - 3;
        for i in 0..w {
            let c = if i < full {
                let c = block(i as f32 / w as f32);
                if lit && (i - shine).abs() <= 1 { mix(c, WHITE, 0.7) } else { c }
            } else if lost {
                GLASS_LOST
            } else {
                GLASS
            };
            fill(rows, (x + i * d, y, x + (i + 1) * d, y + h * d), c);
        }
        return y + h * d;
    }
    // The coupling: a ring, round, at the hose's left end.
    let r = 1.5 * d as f32;
    let (cx, cy) = (x as f32 + r, y as f32 + r);
    let rim = if lost { GREY } else { RIM };
    let ring = (d as f32 * 0.55).max(2.0);
    for py in y - 1..y + 3 * d + 2 {
        for px in x - 1..x + 3 * d + 2 {
            let dist = ((px as f32 + 0.5 - cx).powi(2) + (py as f32 + 0.5 - cy).powi(2)).sqrt();
            blend(rows, px, py, INK, r + 1.5 - dist);
            let c = if dist > r - ring { rim } else if lit { mix(PEE, WHITE, 0.5 + 0.5 * (time * 9.0).sin()) } else { mix(rim, INK, 0.45) };
            blend(rows, px, py, c, r - dist);
        }
    }
    // The tube: round-ended, ink round it, dark inside, and its blocks.
    let (tx0, tx1) = (x + 3 * d + d / 2, x + 28 * d);
    let (ty0, ty1) = (y + d / 2, y + 3 * d - d / 2);
    let rr = (ty1 - ty0) as f32 / 2.0;
    let mid = (ty0 + ty1) as f32 / 2.0;
    let edge = (d as f32 / 3.0).max(1.5);
    let inset = (d / 2).max(2);
    let (ix0, ix1) = (tx0 + inset, tx1 - inset);
    let blocks = 12;
    let bw = (ix1 - ix0) as f32 / blocks as f32;
    let full = (ix1 - ix0) as f32 * level;
    let glow = if lit { mix(PEE, WHITE, 0.5 + 0.5 * (time * 6.0).sin()) } else { INK };
    for py in ty0 - edge as i64 - 1..ty1 + edge as i64 + 1 {
        for px in tx0 - edge as i64 - 1..tx1 + edge as i64 + 1 {
            let (fx, fy) = (px as f32 + 0.5, py as f32 + 0.5);
            let along = fx.clamp(tx0 as f32 + rr, tx1 as f32 - rr);
            let dist = ((fx - along).powi(2) + (fy - mid).powi(2)).sqrt() - rr;
            if dist > edge + 0.5 {
                continue;
            }
            blend(rows, px, py, glow, edge + 0.5 - dist);
            if dist > 0.5 {
                continue;
            }
            let inside = 0.5 - dist;
            let into = fx - ix0 as f32;
            let c = if (ix0..ix1).contains(&px) && into < full && py >= ty0 + inset / 2 && py < ty1 - inset / 2 {
                let k = (into / bw) as i64;
                let at = into - k as f32 * bw;
                let c = block(k as f32 / blocks as f32);
                // Each block a toy brick: a gap before it, lighter along its top and deeper along its foot.
                if at < (d as f32 / 4.0).max(1.0) {
                    mix(c, INK, 0.7)
                } else {
                    let v = (fy - ty0 as f32) / (ty1 - ty0) as f32;
                    let c = if v < 0.3 { mix(c, WHITE, 0.35) } else if v > 0.75 { mix(c, INK, 0.3) } else { c };
                    // Lit, a shine goes along it.
                    let shine = ((into - (fy - ty0 as f32)) / (ix1 - ix0) as f32 - time * 0.8).rem_euclid(1.0);
                    if lit && shine < 0.07 { mix(c, WHITE, 0.75) } else { c }
                }
            } else if lost {
                GLASS_LOST
            } else {
                GLASS
            };
            blend(rows, px, py, c, inside);
        }
    }
    if lit {
        // SPECIAL, flickering from yellow to white.
        let col = if (ms / 120) % 2 == 0 { PEE } else { WHITE };
        say(rows, t::HUD_SPECIAL.t(), if under { (x, y + 5 * d) } else { (tx1 + 2 * d, y - d / 2) }, d, col);
    }
    y + 3 * d
}

/// The balance meter: an arc of blocks, steady green in its middle to red at its ends, kept; and a pointer on it, where his
/// balance is (`lean`, -1 to 1), drawn each picture. Over his head for a balance from side to side (a grind, a stand), and stood
/// upright at his left, a quarter turn round, for one between nose and tail (a manual), as a game's manual meter is. Where `him`
/// is, in the picture's pixels, in the graphics' box.
fn meter(rows: &mut Rows, (lean, upright): (f32, bool), him: Him, (left, top, right, foot): (i64, i64, i64, i64), d: i64, card: bool) {
    // Its size: the card's in its package's dots, a set's in its own.
    let (radius, thick, gap) = if card { (8.0 * d as f32, 1.3 * d as f32, 1.6 * d as f32) } else { (6.0 * d as f32, d as f32, d as f32) };
    let reach = 1.0f32;
    let ph = if card { 2.4 * d as f32 } else { 2.0 * d as f32 };
    // How far it goes either way along its arc, from its middle; and how far its middle bulges past its ends.
    let half = radius * reach.sin() + thick;
    let bulge = radius * (1.0 - reach.cos());
    let arc = ARCS.with_borrow_mut(|kept| kept.entry((d, card, upright)).or_insert_with(|| Rc::new(arc_of(radius, thick, reach, card, upright))).clone());
    let (cx, cy) = if upright {
        // A box too short for it shows none.
        if ((foot - top) as f32) < 2.0 * (half + 2.0) {
            return;
        }
        // Its middle at his left, its ends clear of him too; the arc's own middle a radius to the right of that.
        let apex = (him.left - gap - thick / 2.0 - bulge).max(left as f32 + ph + thick + 2.0).min(right as f32 - radius);
        (apex + radius, him.middle.clamp(top as f32 + half + 2.0, foot as f32 - half - 2.0))
    } else {
        // A box too narrow for it (a set drawn a few pixels wide) shows none.
        if ((right - left) as f32) < 2.0 * (half + 2.0) {
            return;
        }
        // Its top over the top of him, inside the box, its ends clear of the top of him too; its middle under that, a radius down.
        let apex = (him.top - gap - thick / 2.0 - bulge).max(top as f32 + ph + thick + 2.0).min(foot as f32 - radius);
        (him.mid.clamp(left as f32 + half + 2.0, right as f32 - half - 2.0), apex + radius)
    };
    let (ax, ay) = if upright {
        // Turned a quarter round (`arc_of`): the middle's across what was down its picture, and up from its foot what was across.
        let (c, w) = (radius + arc_margin(thick, card), arc.px.len() / arc.w);
        ((cx - c).round() as i64, (cy - (w as f32 - c)).round() as i64)
    } else {
        ((cx - radius - thick - 2.0).round() as i64, (cy - radius - thick - 2.0).round() as i64)
    };
    arc.on(rows, (ax + arc.pad, ay + arc.pad));
    // The pointer: on the arc's outside where his balance has it, pointing in at it (turned with it, the end that was right now up).
    let a = lean.clamp(-1.0, 1.0) * reach * 0.92;
    let (sx, sy) = if upright { (-a.cos(), -a.sin()) } else { (a.sin(), -a.cos()) };
    let base = radius + thick / 2.0 + 0.5;
    if !card {
        for k in 1..=2 {
            let r = base + (k * d) as f32;
            let (x, y) = ((cx + sx * r).round() as i64, (cy + sy * r).round() as i64);
            fill(rows, (x, y, x + d, y + d), PEE);
        }
        return;
    }
    let tip = (cx + sx * base, cy + sy * base);
    let back = (cx + sx * (base + ph), cy + sy * (base + ph));
    let pw = 1.2 * d as f32;
    let (nx, ny) = (-sy, sx);
    let corners = [tip, (back.0 + nx * pw, back.1 + ny * pw), (back.0 - nx * pw, back.1 - ny * pw)];
    let (x0, x1) = (corners.iter().map(|c| c.0).fold(f32::MAX, f32::min) as i64 - 3, corners.iter().map(|c| c.0).fold(f32::MIN, f32::max) as i64 + 3);
    let (y0, y1) = (corners.iter().map(|c| c.1).fold(f32::MAX, f32::min) as i64 - 3, corners.iter().map(|c| c.1).fold(f32::MIN, f32::max) as i64 + 3);
    // How far inside the triangle a point is (negative outside), by its three edges.
    let inside = |px: f32, py: f32| {
        (0..3)
            .map(|i| {
                let (a, b) = (corners[i], corners[(i + 1) % 3]);
                let (ex, ey) = (b.0 - a.0, b.1 - a.1);
                let len = ex.hypot(ey).max(1e-3);
                ((px - a.0) * ey - (py - a.1) * ex) / len
            })
            .fold(f32::MAX, f32::min)
    };
    let sign = if inside((tip.0 + back.0) / 2.0, (tip.1 + back.1) / 2.0) < 0.0 { -1.0 } else { 1.0 };
    let edge = (d as f32 / 3.0).max(1.5);
    for py in y0..y1 {
        for px in x0..x1 {
            let s = sign * inside(px as f32 + 0.5, py as f32 + 0.5);
            blend(rows, px, py, INK, (s + edge + 0.5).min(1.0));
            let v = ((px as f32 - back.0) * sx + (py as f32 - back.1) * sy) / -ph;
            blend(rows, px, py, mix(mix(PEE, WHITE, 0.4), [230, 130, 20], v), (s + 0.5).min(1.0));
        }
    }
}

/// How far the balance meter's arc's picture goes past its radius.
fn arc_margin(thick: f32, card: bool) -> f32 {
    thick + 2.0 + if card { thick } else { 0.0 }
}

/// The balance meter's arc, drawn once: `radius` out from its middle, `thick`, `reach` radians either side of straight up; nine toy
/// blocks along it, green in the middle to red at the ends, an ink edge round it and a ring at each end. On a set, its dots alone.
/// `upright`, turned a quarter round to the left: its middle to the left, its ends up and down.
fn arc_of(radius: f32, thick: f32, reach: f32, card: bool, upright: bool) -> Word {
    let margin = arc_margin(thick, card);
    let w = (2.0 * (radius + margin)).ceil() as i64;
    let h = (radius * (1.0 - reach.cos()) + 2.0 * margin + thick).ceil() as i64 + 2;
    let (cx, cy) = (radius + margin, radius + margin);
    let blocks = 9.0;
    let ends = [(reach.sin() * radius, -reach.cos() * radius), (-reach.sin() * radius, -reach.cos() * radius)];
    let mut px = vec![[0u8; 4]; (w * h) as usize];
    let edge = if card { (thick / 4.0).max(1.5) } else { 0.0 };
    for y in 0..h {
        for x in 0..w {
            let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
            let r = dx.hypot(dy);
            let a = dx.atan2(-dy);
            let mut put = |c: Rgb, k: f32| {
                let k = k.clamp(0.0, 1.0);
                if k <= 0.0 {
                    return;
                }
                let p = &mut px[(y * w + x) as usize];
                let was = f32::from(p[3]) / 255.0;
                let out = k + was * (1.0 - k);
                for i in 0..3 {
                    p[i] = (f32::from(c[i]) * k + f32::from(p[i]) * (1.0 - k)).min(255.0) as u8;
                }
                p[3] = (out * 255.0) as u8;
            };
            let off = (r - radius).abs();
            // Past its ends, the rings' only.
            let along = (a.abs() - reach) * radius;
            let band = if along > 0.0 { off.hypot(along) } else { off };
            if card {
                put(INK, thick / 2.0 + edge + 0.5 - band);
                let u = a.abs() / reach;
                let col = if u < 0.4 { STEADY } else if u < 0.75 { PEE } else { LOSING };
                let k = ((a / reach + 1.0) * blocks / 2.0).fract();
                let col = if k < 0.1 { mix(col, INK, 0.75) } else if off < thick / 2.0 && r > radius + thick * 0.15 { mix(col, WHITE, 0.3) } else { col };
                put(col, (thick / 2.0 + 0.5 - band).min(if along > 0.0 { 0.0 } else { 1.0 }));
                for (ex, ey) in ends {
                    let e = (dx - ex).hypot(dy - ey);
                    let ring = thick * 0.95;
                    put(INK, ring + edge + 0.5 - e);
                    put(RIM, (ring + 0.5 - e).min(e - ring * 0.45 + 0.5));
                }
            } else if along <= 0.0 && off < thick / 2.0 + 0.05 {
                let u = a.abs() / reach;
                put(if u < 0.35 { STEADY } else if u < 0.75 { PEE } else { LOSING }, 1.0);
            }
        }
    }
    // Premultiplied, as a word's are.
    for p in &mut px {
        let k = u32::from(p[3]);
        for c in p.iter_mut().take(3) {
            *c = (u32::from(*c) * k / 255) as u8;
        }
    }
    if upright {
        // A quarter turn to the left: what was at (x, y) goes to (y, w - 1 - x).
        let (w, h) = (w as usize, (h as usize));
        let mut turned = vec![[0u8; 4]; w * h];
        for y in 0..h {
            for x in 0..w {
                turned[(w - 1 - x) * h + y] = px[y * w + x];
            }
        }
        return Word { w: h, pad: 0, px: turned };
    }
    Word { w: w as usize, pad: 0, px }
}

/// The sight glass in its box (left, top, width, height): a rim, the dark of the glass, and what's in the tank up to its level,
/// amber and pulsing when it's nearly full, as a game's special bar when it's full; marks at its quarters where there's room for
/// them. How many pixels of it are full, and how many it has inside its rim.
fn glass(rows: &mut Rows, (gx, gy, gw, gh): (i64, i64, i64, i64), rim: i64, s: &Scene, ms: i64, marks: bool) -> (i64, i64) {
    fill(rows, (gx, gy, gx + gw, gy + gh), if s.lost { GREY } else { RIM });
    // With the signal lost nothing's in colour, the glass's dark neither.
    fill(rows, (gx + rim, gy + rim, gx + gw - rim, gy + gh - rim), if s.lost { GLASS_LOST } else { GLASS });
    let inside = (gw - 2 * rim).max(0);
    let level = (s.level / 100.0).clamp(0.0, 1.0);
    // A pixel at the least of whatever's in it, where there's a pixel to have.
    let full = ((inside as f32 * level).round() as i64).max(i64::from(level > 0.0)).min(inside);
    let what = match s.fill {
        Fill::Urine => PEE,
        Fill::Waste => WASTE,
        Fill::Water => WATER,
    };
    let what = if s.lost {
        GREY
    } else if s.full {
        mix(AMBER, what, if ms.rem_euclid(800) < 400 { 0.0 } else { 0.6 })
    } else {
        what
    };
    fill(rows, (gx + rim, gy + rim, gx + rim + full, gy + gh - rim), what);
    if marks {
        for q in 1..4 {
            let qx = gx + rim + inside * q / 4;
            fill(rows, (qx, gy + rim, qx + rim, gy + rim + (gh - 2 * rim) / 3), RIM);
        }
    }
    (full, inside)
}

/// The tank alone, as a graphic for another picture's own use (the news's box over the shoulder, a crystal ball): its number as
/// big as fits `inside` (left, top, width, height) of `rows`, its percent sign small, and the sight glass under it filled to the
/// level; in the middle of the box, over whatever's there. In the TVs' letters on a set, the card's own on the card, as the HUD is.
pub(in super::super) fn gauge(rows: &mut Rows, (x, y, w, h): (i64, i64, i64, i64), s: &Scene, ms: i64) {
    let (digits, sign) = match s.words.strip_suffix('%') {
        Some(n) => (n, "%"),
        None => (s.words.as_str(), ""),
    };
    // Sixteen dots tall (the digits ten, two between, the glass four), and as wide as its number: the biggest dot that fits,
    // with its sign if that's no smaller a dot, without it if that's a bigger one (a hundred, in a box made for two digits).
    let across = |d: i64, signed: bool| width(digits, 2 * d) + if signed && !sign.is_empty() { d + width(sign, d) } else { 0 };
    let fits = |signed: bool| (1..=(h / 16).max(1)).rev().find(|d| across(*d, signed) + d <= w);
    let (d, signed) = match (fits(true), fits(false)) {
        (Some(a), Some(b)) if b > a => (b, false),
        (Some(a), _) => (a, true),
        (None, Some(b)) => (b, false),
        (None, None) => (1, false),
    };
    let wide = across(d, signed).max(12 * d).min(w);
    let (left, top) = (x + (w - wide) / 2, y + (h - 16 * d) / 2);
    let paper = if s.lost { GREY } else { WHITE };
    let nx = x + (w - across(d, signed)) / 2;
    rows.text(digits, top, paper, 2 * d, Some(nx), Some(INK));
    if signed && !sign.is_empty() {
        rows.text(sign, top, paper, d, Some(nx + width(digits, 2 * d) + d), Some(INK));
    }
    let rim = if card() { (d / 3).max(1) } else { 1 };
    glass(rows, (left, top + 12 * d, wide, 4 * d), rim, s, ms, card() && d >= 3);
}
