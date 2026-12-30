//! The cable guy: the internet's out (outage.rs), so a set goes to snow, and his van pulls up on it, "BETWEEN 8 AND 5". What's wrong and
//! how long it's been come up by turns with that; and the Media Pimper has his clipboard, with the work order, whose boxes he ticks
//! from the PC out until he comes to what's wrong.
//!
//! The set's picture is drawn a dot at a time, as its other channels' are, in a set's own small letters; the clipboard at the feed's
//! size, in Windows' faces (feed/sans.rs). When he comes and who sends him away is the set's to say (tv.rs's `visit`).

use super::{Canvas, next_number, text_width};
use crate::feed::fonts::{Cast, Cut, NORMAL};
use crate::feed::pic::{Pic, Rgb, mix};
use crate::feed::sans::Face;
use crate::feed::{Rect, SCREEN_H, SCREEN_W, safe};
use crate::lang::cable_guy as t;
use crate::outage::{Out, Why};

/// From when a set goes to snow: how long that's all there is, how long he takes to pull in, and how long each line's up (ms).
const SNOW_FIRST: i64 = 1200;
const PULLS_IN: i64 = 1900;
const LINE_FOR: i64 = 4000;
/// And how long his nose is down as he stops.
const BRAKES: i64 = 160;
/// Parked, how often the snow behind him and the light on his roof move: no more than they need to.
const PARKED_STEP: i64 = 100;
/// How long he takes over each box on his work order.
const A_BOX: i64 = 650;

/// His visit to a set: how long it's been, when it next has something to draw, and when he'd found what's wrong.
#[derive(Clone, Copy, Default, Debug)]
pub(super) struct Visit {
    pub on: i64,
    pub next: i64,
    found: Option<(Why, i64)>,
}

impl Visit {
    /// `dt` ms on, with what's known of the outage.
    pub fn go_on(&mut self, dt: i64, out: Out) {
        self.on += dt;
        if let Some(why) = out.why.filter(|w| self.found.is_none_or(|(was, _)| was != *w)) {
            self.found = Some((why, self.on));
        }
    }

    /// Whether he's pulled in.
    pub fn parked(&self) -> bool {
        self.on >= SNOW_FIRST + PULLS_IN + BRAKES
    }

    /// When it next moves, after a frame.
    pub fn step(&mut self) {
        self.next = if self.parked() { self.on + PARKED_STEP } else { self.on };
    }

    /// How many of his boxes he's done: none till he's there, and what's wrong is known.
    pub fn done(&self) -> u8 {
        let Some((_, at)) = self.found else { return 0 };
        ((self.on - at.max(SNOW_FIRST + PULLS_IN)) / A_BOX).clamp(0, ROWS.len() as i64) as u8
    }
}

const WHITE: Rgb = [236, 238, 242];
const SHADE: Rgb = [178, 184, 196];
const EDGE: Rgb = [20, 24, 34];
const BLUE: Rgb = [24, 70, 170];
const ORANGE: Rgb = [255, 140, 0];
const GLASS: Rgb = [70, 110, 150];
const LADDER: Rgb = [214, 170, 60];

/// The van, in dots: how wide and how tall, and how many of the picture's rows the words under it have.
const VAN: (i32, i32) = (46, 21);
const BAND: i32 = 9;
/// What's on its side: the company THC's box is from too, which is a name, the same in every language.
const NAME: &str = "PIMPCAST";

/// How long it's been, in a set's letters.
fn how_long(seconds: i64) -> String {
    let (minutes, hours) = (seconds / 60, seconds / 3600);
    match () {
        () if minutes < 1 => t::OUT_JUST_NOW.t().into(),
        () if hours < 1 => t::OUT_MINUTES.with(&[("n", &minutes)]),
        () if hours < 24 => t::OUT_HOURS.with(&[("h", &hours), ("m", &(minutes % 60))]),
        () => t::OUT_DAYS.with(&[("d", &(hours / 24)), ("h", &(hours % 24))]),
    }
}

/// What's wrong, in a set's letters.
fn said(why: Why) -> &'static str {
    match why {
        Why::Cable => t::SAYS_CABLE,
        Why::Wifi => t::SAYS_WIFI,
        Why::Address => t::SAYS_ADDRESS,
        Why::Router => t::SAYS_ROUTER,
        Why::SignIn => t::SAYS_SIGN_IN,
        Why::Dns => t::SAYS_DNS,
        Why::Theirs => t::SAYS_THEIRS,
    }
    .t()
}

/// A set's picture `visit.on` ms after it went to snow, `now` (seconds since 1970): over snow the set's just drawn.
pub(super) fn draw(c: &mut Canvas, visit: &Visit, out: Out, now: i64) {
    let Some(here) = Some(visit.on - SNOW_FIRST).filter(|h| *h >= 0) else { return };
    let s = (c.h / 48).max(1) as i32;
    let (w, h) = (c.w as i32, c.h as i32);
    let mut dots = |x: i32, y: i32, wide: i32, tall: i32, color: Rgb| {
        for py in y.max(0)..(y + tall * s).min(h) {
            for px in x.max(0)..(x + wide * s).min(w) {
                c.set(px as usize, py as usize, color);
            }
        }
    };
    let band = h - BAND * s;
    // The road, and what he has to say under it.
    dots(0, band - 2 * s, w / s + 1, 2, [58, 60, 66]);
    dots(0, band, w / s + 1, BAND, [6, 8, 18]);

    // In from the right, slower and slower, and a nod on the brakes as he stops.
    let k = (here as f32 / PULLS_IN as f32).min(1.0);
    let stop = (w - VAN.0 * s) / 2;
    let left = stop + ((w - stop) as f32 * (1.0 - k).powi(2)).round() as i32;
    let nod = i32::from((PULLS_IN..PULLS_IN + BRAKES).contains(&here)) * s;
    let top = band - (VAN.1 + 1) * s;
    van(&mut dots, (left, top), s, nod, here);

    // The lines, by turns, once he's there: what's wrong only once it's known.
    let Some(parked) = Some(here - PULLS_IN).filter(|p| *p >= 0) else { return };
    let mut lines = vec![(t::BETWEEN.t().to_string(), WHITE)];
    lines.extend(out.why.map(|why| (said(why).to_string(), ORANGE)));
    lines.push((how_long(now - out.since), SHADE));
    // It was to be one day.
    if now - out.since >= 24 * 3600 {
        lines.push((t::WHICH_DAY.t().to_string(), WHITE));
    }
    let (text, color) = &lines[(parked / LINE_FOR) as usize % lines.len()];
    let scale = s as usize;
    c.text(text, c.w.saturating_sub(text_width(text, scale)) / 2, (band + 2 * s) as usize, scale, *color, false);
}

/// The van, its corner at (`x`, `y`), `s` pixels a dot, its body `nod` pixels down on its springs, `here` ms after it came into the
/// picture: its wheels turn, and the light on its roof goes round.
fn van(dots: &mut impl FnMut(i32, i32, i32, i32, Rgb), (x, y): (i32, i32), s: i32, nod: i32, here: i64) {
    let mut body = |dx: i32, dy: i32, wide: i32, tall: i32, color: Rgb| dots(x + dx * s, y + dy * s + nod, wide, tall, color);
    // The ladder on its rack.
    for row in [0, 2] {
        body(16, row, 27, 1, LADDER);
    }
    for rung in 0..9 {
        body(17 + rung * 3, 1, 1, 1, LADDER);
    }
    // The light, which flashes.
    body(11, 1, 2, 2, if here / 400 % 2 == 0 { [255, 190, 40] } else { [120, 70, 10] });
    // The cab: a row further forward for each row down the windscreen, then the hood; with an edge round it all.
    for row in 3..18 {
        let front = match row {
            3..=9 => 10 - (row - 3),
            10 => 2,
            _ => 1,
        };
        body(front - 1, row, 1, 1, EDGE);
        body(front, row, 45 - front, 1, if row > 14 { SHADE } else { WHITE });
        body(45, row, 1, 1, EDGE);
        if (5..=9).contains(&row) {
            body(front + 1, row, 10 - front, 1, GLASS);
        }
    }
    body(11, 4, 1, 13, SHADE);
    // Whose van it is, over a stripe.
    for (i, letter) in NAME.chars().enumerate() {
        for (ry, row) in super::glyph(letter).iter().enumerate() {
            for rx in (0..3).filter(|rx| row & (4 >> rx) != 0) {
                body(13 + i as i32 * 4 + rx, 5 + ry as i32, 1, 1, BLUE);
            }
        }
    }
    body(2, 12, 43, 1, ORANGE);
    body(2, 13, 43, 1, BLUE);
    body(1, 11, 1, 2, [255, 240, 150]);
    body(44, 11, 1, 2, [220, 30, 30]);
    // The wheels stay on the road, whatever the body does.
    for wheel in [6, 33] {
        for (row, (inset, wide)) in [(1, 4), (0, 6), (0, 6), (0, 6), (0, 6), (1, 4)].into_iter().enumerate() {
            dots(x + (wheel + inset) * s, y + (15 + row as i32) * s, wide, 1, EDGE);
        }
        dots(x + (wheel + 2) * s, y + 17 * s, 2, 2, SHADE);
        let (nx, ny) = [(2, 17), (3, 17), (3, 18), (2, 18)][if here < PULLS_IN { (here / 70) as usize % 4 } else { 0 }];
        dots(x + (wheel + nx) * s, y + ny * s, 1, 1, [110, 116, 128]);
    }
}

/// His work order's boxes, from the PC out, in the order what's wrong is looked for (outage.rs's `Found::why`).
const ROWS: [t::Id; 6] = [t::BOX_LINE, t::BOX_SIGN_IN, t::BOX_ADDRESS, t::BOX_ROUTER, t::BOX_DNS, t::BOX_THEIRS];

/// Which of them it is that's wrong.
fn row_of(why: Why) -> usize {
    match why {
        Why::Cable | Why::Wifi => 0,
        Why::SignIn => 1,
        Why::Address => 2,
        Why::Router => 3,
        Why::Dns => 4,
        Why::Theirs => 5,
    }
}

/// What he writes at the bottom: what's wrong and what to do, and what he thinks of it.
fn finding(why: Why) -> (t::Id, t::Id) {
    match why {
        Why::Cable => (t::FOUND_CABLE, t::NOTE_CABLE),
        Why::Wifi => (t::FOUND_WIFI, t::NOTE_WIFI),
        Why::Address => (t::FOUND_ADDRESS, t::NOTE_ADDRESS),
        Why::Router => (t::FOUND_ROUTER, t::NOTE_ROUTER),
        Why::SignIn => (t::FOUND_SIGN_IN, t::NOTE_SIGN_IN),
        Why::Dns => (t::FOUND_DNS, t::NOTE_DNS),
        Why::Theirs => (t::FOUND_THEIRS, t::NOTE_THEIRS),
    }
}

static PRINT: Cast = Cast { role: "the cable guy's form", cuts: &[Cut::new("Segoe UI", 700, NORMAL), Cut::new("Tahoma", 700, NORMAL), Cut::new("Arial", 700, NORMAL)], track: 0.01 };
static SMALL: Cast = Cast { role: "the cable guy's small print", cuts: &[Cut::new("Segoe UI", 600, NORMAL), Cut::new("Tahoma", 400, NORMAL), Cut::new("Arial", 400, NORMAL)], track: 0.01 };
pub(super) static PEN: Cast = Cast { role: "the cable guy's handwriting", cuts: &[Cut::new("Segoe Print", 700, NORMAL), Cut::new("Comic Sans MS", 700, NORMAL), Cut::new("Segoe UI", 600, NORMAL)], track: 0.0 };
const LOGO: Face = Face::new(20.0, 4.0).cast(&PRINT);
const HEADING: Face = Face::new(11.0, 2.0).cast(&PRINT);
const FORM: Face = Face::new(12.0, 1.8).cast(&SMALL).cased();
const INK: Face = Face::new(13.0, 2.0).cast(&PEN).cased();

const INK_BLUE: Rgb = [28, 52, 150];
const INK_RED: Rgb = [200, 24, 30];
const PRINTED: Rgb = [58, 62, 74];
/// Where his words go on the paper, which is inside title safe, as everything that's read is.
const WORDS: Rect = safe::title(SCREEN_W, SCREEN_H);

/// What his clipboard has on it at a moment: what's wrong, how many boxes he's done, and how many minutes it's been.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Order {
    pub why: Option<Why>,
    pub done: u8,
    pub minutes: i64,
}

/// The clipboard, whole.
pub(super) fn clipboard(p: &mut Pic, order: Order) {
    let (w, h) = (SCREEN_W as i32, SCREEN_H as i32);
    // The door of his van behind it, with its stripe.
    p.vgradient(0, 0, w, h, [214, 218, 226], [150, 156, 170]);
    p.rect(0, 300, w, 26, ORANGE);
    p.rect(0, 326, w, 34, BLUE);
    // The board, the paper on it and the clip.
    let (left, right) = (WORDS.x as i32 - 26, WORDS.right() as i32 + 26);
    p.shadow(left, 22, right - left, h, [60, 64, 74]);
    p.vgradient(left, 22, right - left, h - 22, [150, 98, 52], [112, 70, 36]);
    p.bevel(left, 22, right - left, h, 2, ([186, 132, 80], [84, 50, 24]));
    p.rect(left + 12, 40, right - left - 24, h - 40, [250, 249, 242]);
    coffee(p, (right - 92, 246));
    let middle = w / 2;
    p.vgradient(middle - 62, 12, 124, 26, [226, 230, 238], [138, 144, 158]);
    p.bevel(middle - 62, 12, 124, 26, 2, ([250, 250, 255], [92, 96, 110]));
    p.rect(middle - 16, 4, 32, 14, [120, 126, 140]);

    let (x, end) = (WORDS.x as i32, WORDS.right() as i32);
    let mut y = WORDS.y as i32 + 6;
    LOGO.draw(p, NAME, x, y, BLUE);
    let title = t::ORDER_TITLE.t();
    HEADING.draw(p, title, end - HEADING.width(title) as i32, y + 8, PRINTED);
    y += 30;
    p.rect(x, y, end - x, 3, ORANGE);
    y += 14;

    // Who, when, and for how long: the form's words small, what he's filled in by hand.
    let out = match order.minutes {
        ..1 => t::ORDER_JUST_NOW.t().to_string(),
        n @ 1..60 => t::ORDER_MINUTES.with(&[("n", &n)]),
        n => t::ORDER_HOURS.with(&[("h", &(n / 60)), ("m", &(n % 60))]),
    };
    let half = (end - x) / 2;
    for (at, label, value) in [(x, t::ORDER_WINDOW, t::ORDER_WINDOW_IS.t().to_string()), (x + half + 8, t::ORDER_OUT, out)] {
        HEADING.draw(p, label.t(), at, y, PRINTED);
        INK.draw(p, &value, at + 2, y + 21, INK_BLUE);
        p.rect(at, y + 41, half - 8, 1, [150, 156, 170]);
    }
    y += 54;

    let wrong = order.why.map(row_of);
    for (i, row) in ROWS.iter().enumerate() {
        let done = i < usize::from(order.done);
        p.rect(x, y, 17, 17, [255, 255, 255]);
        p.frame(x, y, 17, 17, PRINTED);
        let is_wrong = wrong == Some(i);
        FORM.draw(p, row.t(), x + 28, y + 3, if done && is_wrong { INK_RED } else { PRINTED });
        if done && is_wrong {
            stroke(p, (x as f32 - 1.0, y as f32 - 1.0), (x as f32 + 18.0, y as f32 + 18.0), 1.8, INK_RED);
            stroke(p, (x as f32 + 18.0, y as f32 - 2.0), (x as f32 - 2.0, y as f32 + 18.0), 1.8, INK_RED);
        } else if done && wrong.is_some_and(|w| i < w) {
            stroke(p, (x as f32 + 2.0, y as f32 + 8.0), (x as f32 + 7.0, y as f32 + 15.0), 1.7, INK_BLUE);
            stroke(p, (x as f32 + 7.0, y as f32 + 15.0), (x as f32 + 20.0, y as f32 - 4.0), 1.7, INK_BLUE);
        }
        y += 26;
    }

    // What he makes of it, once he's come to the box that's wrong.
    y += 4;
    p.rect(x, y, end - x, 1, [150, 156, 170]);
    y += 11;
    HEADING.draw(p, t::ORDER_FOUND.t(), x, y, PRINTED);
    y += 21;
    match order.why.filter(|why| usize::from(order.done) > row_of(*why)) {
        Some(why) => {
            let (found, note) = finding(why);
            for (text, color) in [(found.t(), INK_RED), (note.t(), INK_BLUE)] {
                for line in wrapped(INK, text, (end - x) as usize) {
                    INK.draw(p, &line, x + 2, y, color);
                    y += 22;
                }
            }
        }
        None => {
            INK.draw(p, t::ORDER_LOOKING.t(), x + 2, y, INK_BLUE);
        }
    }

    // Signed, at the foot of what can be read.
    let foot = WORDS.bottom() as i32 - 14;
    let signed = t::ORDER_SIGNED.t();
    let name = t::ORDER_SIGNATURE.t();
    let hand = INK.leaning(0.25);
    let at = end - hand.width(name) as i32 - 24;
    HEADING.draw(p, signed, at - HEADING.width(signed) as i32 - 10, foot, PRINTED);
    p.rect(at, foot + 15, end - at, 1, [150, 156, 170]);
    hand.draw(p, name, at + 8, foot - 4, INK_BLUE);
}

/// Where his cup stood: a ring round `at`, darker where it was wettest.
fn coffee(p: &mut Pic, at: (i32, i32)) {
    for y in at.1 - 48..=at.1 + 48 {
        for x in at.0 - 48..=at.0 + 48 {
            let (dx, dy) = ((x - at.0) as f32, (y - at.1) as f32);
            let (off, round) = ((dx.hypot(dy) - 40.0).abs(), dy.atan2(dx));
            let wet = 0.24 + 0.12 * (round * 2.0 + 0.6).sin() + 0.05 * (round * 7.0).sin();
            p.blend(x, y, [140, 92, 44], wet * (1.0 - off / 3.2).max(0.0) + 0.03 * f32::from(u8::from(dx.hypot(dy) < 40.0)));
        }
    }
}

/// `text` in as many lines as it takes in `face`, none wider than `room`.
fn wrapped(face: Face, text: &str, room: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        match lines.last_mut() {
            Some(line) if face.width(&format!("{line} {word}")) <= room => {
                line.push(' ');
                line.push_str(word);
            }
            _ => lines.push(word.into()),
        }
    }
    lines
}

/// A stroke of his pen from `a` to `b`, `r` pixels each side of its middle.
pub(super) fn stroke(p: &mut Pic, a: (f32, f32), b: (f32, f32), r: f32, color: Rgb) {
    let (x0, x1) = ((a.0.min(b.0) - r - 1.0).floor() as i32, (a.0.max(b.0) + r + 1.0).ceil() as i32);
    let (y0, y1) = ((a.1.min(b.1) - r - 1.0).floor() as i32, (a.1.max(b.1) + r + 1.0).ceil() as i32);
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let long = (dx * dx + dy * dy).max(1e-6);
    for y in y0..=y1 {
        for x in x0..=x1 {
            let (px, py) = (x as f32 + 0.5 - a.0, y as f32 + 0.5 - a.1);
            let k = ((px * dx + py * dy) / long).clamp(0.0, 1.0);
            let off = ((px - k * dx).powi(2) + (py - k * dy).powi(2)).sqrt();
            p.blend(x, y, color, (r + 0.5 - off).clamp(0.0, 1.0));
        }
    }
}

/// Snow as a set has it when nothing's coming in: grays, and darker than channel 4's, for the van to stand out against it.
pub(super) fn snow(c: &mut Canvas, seed: &mut u32) {
    for y in 0..c.h {
        for x in 0..c.w {
            c.set(x, y, mix([0; 3], [255; 3], next_number(seed, 256) as f32 / 255.0 * 0.62));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OUT: Out = Out { since: 1000, why: Some(Why::Router) };

    fn at(on: i64, out: Out, now: i64, (w, h): (usize, usize)) -> Vec<u8> {
        let mut px = vec![0u8; w * h * 4];
        let mut c = Canvas { w, h, px: &mut px };
        c.fill([90; 3]);
        draw(&mut c, &Visit { on, ..Visit::default() }, out, now);
        px
    }

    #[test]
    fn he_comes_after_the_snow_and_stops_in_the_middle() {
        let size = (64, 48);
        let whites = |px: &[u8]| -> Vec<usize> { px.chunks(4).enumerate().filter(|(i, p)| i / 64 < 38 && **p == [WHITE[2], WHITE[1], WHITE[0], 255]).map(|(i, _)| i % 64).collect() };
        assert!(at(SNOW_FIRST - 1, OUT, 1100, size).chunks(4).all(|p| p[0] == 90), "only snow at first");
        assert!(whites(&at(SNOW_FIRST, OUT, 1100, size)).is_empty(), "then he's still out of the picture");
        let lefts: Vec<usize> = (1..=10).map(|i| whites(&at(SNOW_FIRST + PULLS_IN * i / 10, OUT, 1100, size)).into_iter().min().unwrap_or(64)).collect();
        assert!(lefts.windows(2).all(|w| w[1] <= w[0]) && lefts[0] > 40, "he comes in from the right, and never backs up: {lefts:?}");
        let parked = whites(&at(SNOW_FIRST + PULLS_IN + 500, OUT, 1100, size));
        let (first, last) = (*parked.iter().min().unwrap(), *parked.iter().max().unwrap());
        assert!(first.abs_diff(63 - last) <= 2, "in the middle: {first} to {last} of 64");
    }

    #[test]
    fn he_draws_on_a_set_of_any_size_and_shape() {
        for size in [(1, 1), (20, 12), (48, 48), (64, 48), (85, 48), (171, 96), (30, 96)] {
            for on in [0, SNOW_FIRST, SNOW_FIRST + 700, SNOW_FIRST + PULLS_IN + 50, 20_000] {
                at(on, OUT, 90_000, size);
            }
        }
    }

    #[test]
    fn his_lines_fit_a_set_in_every_language() {
        // A 4:3 set as tall as a taskbar is 64 dots wide, and its letters are capitals and figures: none may be a blank.
        let blank = super::super::glyph('\u{1}');
        for language in 0..crate::lang::LANGUAGES.len() {
            let fixed = [t::BETWEEN, t::SAYS_CABLE, t::SAYS_WIFI, t::SAYS_ADDRESS, t::SAYS_ROUTER, t::SAYS_SIGN_IN, t::SAYS_DNS, t::SAYS_THEIRS, t::OUT_JUST_NOW, t::WHICH_DAY].map(|id| id.of(language).to_string());
            let filled = [t::OUT_MINUTES.of(language).replace("{n}", "59"), t::OUT_HOURS.of(language).replace("{h}", "23").replace("{m}", "59"), t::OUT_DAYS.of(language).replace("{d}", "12").replace("{h}", "23")];
            for line in fixed.iter().chain(&filled) {
                assert!(text_width(line, 1) <= 63, "{line}: {} dots", text_width(line, 1));
                assert!(line.chars().all(|c| c == ' ' || super::super::glyph(c) != blank), "{line}: a letter there isn't");
            }
        }
    }

    #[test]
    fn how_long_its_been_is_said_as_a_person_would() {
        let said: Vec<String> = [30, 60, 14 * 60, 3600 + 5 * 60, 50 * 3600].map(how_long).into();
        assert_eq!(said, [t::OUT_JUST_NOW.t().to_string(), t::OUT_MINUTES.with(&[("n", &1)]), t::OUT_MINUTES.with(&[("n", &14)]), t::OUT_HOURS.with(&[("h", &1), ("m", &5)]), t::OUT_DAYS.with(&[("d", &2), ("h", &2)])]);
    }

    #[test]
    fn he_ticks_a_box_at_a_time_once_he_knows_and_starts_over_when_its_something_else() {
        let mut v = Visit::default();
        v.go_on(SNOW_FIRST + PULLS_IN + 10_000, Out { why: None, ..OUT });
        assert_eq!(v.done(), 0, "he doesn't know yet");
        v.go_on(100, OUT);
        assert_eq!(v.done(), 0);
        v.go_on(A_BOX, OUT);
        assert_eq!(v.done(), 1);
        v.go_on(A_BOX * 50, OUT);
        assert_eq!(usize::from(v.done()), ROWS.len());
        v.go_on(10, Out { why: Some(Why::Theirs), ..OUT });
        assert_eq!(v.done(), 0, "it's something else: he goes through them again");
        // Known before he's parked: he starts on them once he is.
        let mut v = Visit::default();
        v.go_on(10, OUT);
        v.go_on(SNOW_FIRST + PULLS_IN - 10, OUT);
        assert_eq!(v.done(), 0);
    }

    /// His words on the paper stay on it, in every language, whatever's wrong.
    #[test]
    fn his_findings_fit_the_paper_in_every_language() {
        let room = WORDS.w;
        for language in 0..crate::lang::LANGUAGES.len() {
            for why in Why::ALL {
                let (found, note) = finding(why);
                let lines = wrapped(INK, found.of(language), room).len() + wrapped(INK, note.of(language), room).len();
                assert!(lines <= 3, "{}: {lines} lines", found.of(language));
            }
            for row in ROWS {
                assert!(FORM.width(row.of(language)) + 28 <= room, "{}", row.of(language));
            }
        }
    }

    /// Him on a set and his clipboard, for looking at, as raw RGB in `PMS_CABLE_GUY` (a folder): `set-<n>.rgb`, 85 by 48, and
    /// `board-<why>.rgb`, 640 by 480.
    #[test]
    #[ignore = "writes pictures, for looking at"]
    fn previews() {
        let Some(dir) = std::env::var_os("PMS_CABLE_GUY").map(std::path::PathBuf::from) else { return };
        let rgb = |px: &[u8]| px.chunks(4).flat_map(|p| [p[2], p[1], p[0]]).collect::<Vec<u8>>();
        let mut seed = 7;
        let after = SNOW_FIRST + PULLS_IN;
        for (n, on) in [600, SNOW_FIRST + 500, SNOW_FIRST + 900, after + 500, after + LINE_FOR + 500, after + 2 * LINE_FOR + 900].into_iter().enumerate() {
            let mut px = vec![0u8; 85 * 48 * 4];
            let mut c = Canvas { w: 85, h: 48, px: &mut px };
            snow(&mut c, &mut seed);
            draw(&mut c, &Visit { on, ..Visit::default() }, OUT, 1000 + 14 * 60);
            std::fs::write(dir.join(format!("set-{n}.rgb")), rgb(&px)).unwrap();
        }
        for why in Why::ALL {
            let mut p = Pic::new(SCREEN_W, SCREEN_H);
            clipboard(&mut p, Order { why: Some(why), done: ROWS.len() as u8, minutes: 14 });
            std::fs::write(dir.join(format!("board-{}.rgb", why.name())), rgb(&p.px)).unwrap();
        }
        let mut p = Pic::new(SCREEN_W, SCREEN_H);
        clipboard(&mut p, Order { why: Some(Why::Theirs), done: 2, minutes: 65 });
        std::fs::write(dir.join("board-looking.rgb"), rgb(&p.px)).unwrap();
    }
}
