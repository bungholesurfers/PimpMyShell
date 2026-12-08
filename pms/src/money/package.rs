//! P&D's graphics package, after business news of 2003 to 2009, twisted further: the top bar (the indexes, rolling, and the
//! clock in New York time), LIVE? (with a question mark), the lower thirds (a red-orange tab and a white bar, slid in behind a
//! whoosh and wiped out), the two-line headline bar, the corner bug (P&D in chrome on navy, a gold rule, now and then SIM), the
//! source's call struck out, and Max's verdicts, stamped. Sizes are in the letters' dots: a pixel each below 200%, two at 200%;
//! on the feed, the package's own (`Lay::t`), its words inside the title safe area and its bars out to the edges.

use super::draw::{Img, Rgb, Role, Sprite, chrome_extent, chrome_text, chrome_width, role, strike, text, width, width_as};
use super::mograph::{INK, WHITE, ease_out, flash, glint, slam, whoosh};
use super::ticker::{GOLD, NAVY, NAVY_TOP, ORANGE};
use crate::lang::money as t;

const YELLOW: Rgb = [255, 222, 40];
const BAR: Rgb = [240, 242, 248];
const BAR_SHADE: Rgb = [150, 160, 190];
const BLUE: Rgb = [20, 90, 210];
const BLUE_TOP: Rgb = [90, 150, 240];
const RED: Rgb = [214, 20, 24];
const GREY: Rgb = [176, 180, 194];

/// How a picture of a size is laid out: a set's, or a feed's (feed.rs).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Lay {
    pub w: i32,
    pub h: i32,
    /// Pixels a dot of what's composed on the screen: the titles and the slams, the herds, how far a jolt shakes it.
    pub u: i32,
    /// Pixels a dot of the graphics package: the ticker, the top bar, the lower thirds, the bug, their letters and their bars.
    /// On a set it's `u`, as its letters are the TVs' dots; on a feed it's smaller, as its letters are drawn for its size.
    pub t: i32,
    /// Two bands of ticker: 72 or more dots tall.
    pub two: bool,
    /// The ticker's height, the picture's above it, and a bar's.
    pub tick: i32,
    pub view: i32,
    pub bar: i32,
    /// Where words go: all of a set, which is seen whole; a feed's title safe area (crate::feed::safe), which a TV of the day
    /// showed all of, however its tube was set up. The bars and the pictures behind the words go out to the picture's edges.
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Lay {
    pub fn new(w: usize, h: usize) -> Lay {
        let (w, h) = (w as i32, h as i32);
        let u = (h / 48).max(1);
        let two = h / u >= 72;
        let tick = if two { 15 * u } else { 8 * u };
        Lay { w, h, u, t: u, two, tick, view: (h - tick).max(0), bar: 7 * u, left: 0, top: 0, right: w, bottom: h }
    }

    /// A feed's, `w` by `h`, with as many bands of ticker as the set it's in step with (`two`): the same picture composed at its
    /// size, and its package at its own, the ticker's words and the top bar's in its title safe area, their bars out to the edges.
    pub fn feed(w: usize, h: usize, two: bool) -> Lay {
        let safe = crate::feed::safe::title(w, h);
        let (w, h) = (w as i32, h as i32);
        let u = (h / 48).max(1);
        let t = (h / 120).max(1);
        let tick = if two { 15 * t } else { 8 * t };
        let (left, top, right, bottom) = (safe.x as i32, safe.y as i32, safe.right() as i32, safe.bottom() as i32);
        // The ticker's rows end at the safe area's foot, and its band goes on under them to the bottom; the top bar's band comes
        // down from the top to its foot.
        Lay { w, h, u, t, two, tick, view: (bottom - tick).max(0), bar: top + 7 * t, left, top, right, bottom }
    }

    /// A box `w` by `h` inside a picture, for what's drawn in it as a screen of its own (an ad, squeezed into a break's frame:
    /// breaks.rs): composed in dots as a set's screen is, a dot as big as its height has room for; on a feed (`fine`), its
    /// package's letters drawn for its size. Its words go anywhere in it: the frame round it is in the safe areas already.
    pub fn boxed(w: usize, h: usize, fine: bool) -> Lay {
        let lay = Lay::new(w, h);
        if fine { Lay { t: (lay.h / 120).max(1), ..lay } } else { lay }
    }

    /// Whether its letters are drawn for its size (a feed's), rather than in the TVs' dots (a set's).
    pub fn fine(&self) -> bool {
        self.t != self.u || self.left != 0
    }

    /// How wide words may be: the set's whole width, or the feed's title safe area's.
    pub fn room(&self) -> i32 {
        self.right - self.left
    }

    /// Where `text` at `d` dots a dot starts, to be in the middle.
    pub fn centered(&self, text: &str, d: i32) -> i32 {
        self.centered_px(text, d * self.u)
    }

    /// Where `text` at `du` pixels a dot starts, to be in the middle.
    pub fn centered_px(&self, text: &str, du: i32) -> i32 {
        (self.left + self.right - width(text, du)) / 2
    }

    /// How big a title's letters go, in pixels a dot, to at most `most` of the screen's dots: a whole number of dots on a set,
    /// leaving a dot either side of it; on a feed, as big as its face fits, to a pixel, edge and all inside where words go (and
    /// no smaller than the package's).
    pub fn fits(&self, word: &str, most: i32) -> i32 {
        self.fits_with(word, most, 0)
    }

    /// The same for a word stamped (`stamp`): on a feed, its box round it inside where words go as well.
    pub fn stamp_fits(&self, word: &str, most: i32) -> i32 {
        self.fits_with(word, most, 4 * self.u)
    }

    fn fits_with(&self, word: &str, most: i32, boxed: i32) -> i32 {
        if self.fine() {
            return (self.t..=most * self.u).rev().find(|du| chrome_extent(word, *du) + boxed <= self.room()).unwrap_or(self.t);
        }
        (1..=most).rev().find(|d| chrome_width(word, d * self.u) + 2 * self.u <= self.room()).unwrap_or(1) * self.u
    }

    /// How big words go, in pixels a dot, to `most`, for each of `said` to leave a dot either side of where words go, in the
    /// letters drawn now: `most` on a set, which is laid out in its dots; on a feed, smaller to a pixel where they're wider.
    pub fn fit(&self, said: &[&str], most: i32) -> i32 {
        let least = self.t.min(most);
        if !self.fine() {
            return most;
        }
        (least..=most).rev().find(|du| said.iter().all(|s| width(s, *du) + 2 * self.u <= self.room())).unwrap_or(least)
    }

    /// Where `text` at the package's size starts, to be in the middle.
    pub fn centered_t(&self, text: &str) -> i32 {
        (self.left + self.right - width(text, self.t)) / 2
    }

    /// Pixels a dot of what's said over the picture (who's saying what in the call, what Max makes of it): a set's dots; on a
    /// feed, half again the package's, between its words and its titles.
    pub fn said(&self) -> i32 {
        if self.fine() { self.t * 3 / 2 } else { self.u }
    }

    /// Where `text` at the size of what's said starts, to be in the middle.
    pub fn centered_said(&self, text: &str) -> i32 {
        (self.left + self.right - width(text, self.said())) / 2
    }
}

/// What a page of the top bar says: a name in yellow, and a level and a change in white and in the change's color.
pub(super) struct Item {
    pub name: String,
    pub rest: Vec<(String, Rgb)>,
}

impl Item {
    fn wide(&self, u: i32) -> i32 {
        let name = if self.name.is_empty() { 0 } else { width(&self.name, u) + 4 * u };
        name + self.rest.iter().map(|(s, _)| width(s, u) + 4 * u).sum::<i32>() - 4 * u
    }
}

/// The top bar, `frame` (of 60 a second) into the loop: as many of `items` as fit to a page, a page every three seconds, each
/// rolling up into the next in four frames.
pub(super) fn top_bar(img: &mut Img, lay: &Lay, items: &[Item], frame: i64) {
    let _ticker = role(Role::Ticker);
    let u = lay.t;
    img.rect(0, 0, lay.w, lay.bar, NAVY);
    img.rect(0, 0, lay.w, u, NAVY_TOP);
    // Pages: as many items as fit across.
    let mut pages: Vec<Vec<&Item>> = vec![Vec::new()];
    let mut used = 2 * u;
    for item in items {
        let w = item.wide(u) + 4 * u;
        if used + w > lay.room() && !pages.last().is_some_and(Vec::is_empty) {
            pages.push(Vec::new());
            used = 2 * u;
        }
        used += w;
        if let Some(page) = pages.last_mut() {
            page.push(item);
        }
    }
    const PAGE: i64 = 180;
    let n = pages.len() as i64;
    let at = (frame / PAGE).rem_euclid(n);
    let roll = frame.rem_euclid(PAGE);
    let draw_page = |img: &mut Img, page: &[&Item], dy: i32| {
        let mut x = lay.left + 2 * u;
        for item in page {
            let y = u + dy;
            if !item.name.is_empty() {
                text(img, &item.name, x, y, u, YELLOW);
                x += width(&item.name, u) + 4 * u;
            }
            for (s, c) in &item.rest {
                text(img, s, x, y, u, *c);
                x += width(s, u) + 4 * u;
            }
        }
    };
    let mut page_img = Img::new(lay.w.max(0) as usize, (5 * u) as usize);
    if roll < 4 && n > 1 {
        let off = (5 * u + u) * (roll as i32 + 1) / 5;
        let before = &pages[(at - 1).rem_euclid(n) as usize];
        page_img.fill(NAVY);
        draw_page(&mut page_img, before, -u - off);
        draw_page(&mut page_img, &pages[at as usize], -u - off + 6 * u);
    } else {
        page_img.fill(NAVY);
        draw_page(&mut page_img, &pages[at as usize], -u);
    }
    for y in 0..5 * u {
        for x in 0..lay.w {
            let c = page_img.get(x, y);
            img.set(x, lay.top + u + y, c);
        }
    }
    img.rect(0, lay.bar - u, lay.w, u, GOLD);
}

/// LIVE?, top left, at `y`: white on red, with (TAPE) under it on a set big enough.
pub(super) fn live(img: &mut Img, lay: &Lay, y: i32) {
    let _words = role(Role::Words);
    let u = lay.t;
    let x = lay.left + u;
    let said = t::LIVE.t();
    let w = width(said, u) + 4 * u;
    img.rect(x, y, w, 7 * u, RED);
    img.rect(x, y, w, u, [255, 110, 100]);
    text(img, said, x + 2 * u, y + u, u, WHITE);
    if lay.two || lay.fine() {
        let tape = t::TAPE.t();
        img.rect(x, y + 7 * u, width(tape, u) + 4 * u, 7 * u, INK);
        text(img, tape, x + 2 * u, y + 8 * u, u, WHITE);
    }
}

/// The corner bug, top right at `y`: P&D in chrome on navy under a gold rule, flipping to SIM for a second in every six; and on
/// a set big enough, New York's clock under it.
pub(super) fn bug(img: &mut Img, lay: &Lay, y: i32, frame: i64, clock: &str) {
    let u = lay.t;
    let sim = frame.rem_euclid(360) >= 300;
    let word = if sim { t::SIM.t() } else { "P&D" };
    let big = lay.two || lay.fine();
    // The name, and SIM in its place, in the titles' letters on a feed; the clock in the ticker's.
    let clock_w = if big { width_as(Role::Ticker, clock, u) } else { 0 };
    let w = chrome_width("P&D", u).max(chrome_width(word, u)).max(clock_w) + 4 * u;
    let x = lay.right - w - u;
    let tall = if big { 13 * u } else { 7 * u };
    img.rect(x, y, w, tall, INK);
    img.rect(x, y, w, u, GOLD);
    let wx = x + (w - chrome_width(word, u)) / 2;
    if sim {
        let _title = role(Role::Title);
        text(img, word, wx, y + u + u / 2, u, YELLOW);
    } else {
        chrome_text(img, word, wx, y + u + u / 2, u, INK);
    }
    if big {
        let _ticker = role(Role::Ticker);
        text(img, clock, x + (w - clock_w) / 2, y + 7 * u, u, GREY);
    }
}

/// What's on a lower third's tab: the lightning bolt the round has.
#[derive(Clone, Copy)]
pub(super) enum Tab {
    Bolt,
}

/// How far in and out something that slides in and wipes out is, `ms` into a stay of `long`: in over six frames, out over six.
pub(super) fn slide(ms: i64, long: i64) -> Option<(f32, f32)> {
    if !(0..long).contains(&ms) {
        return None;
    }
    let k_in = (ms as f32 / 100.0).min(1.0);
    let k_out = ((ms - (long - 100)) as f32 / 100.0).clamp(0.0, 1.0);
    Some((k_in, k_out))
}

/// Draws `draw` into a picture of its own `tall` rows, then onto `img` at `y`, slid in from the left (`k_in` of the way) behind
/// a whoosh and wiped from the left (`k_out`).
fn slid(img: &mut Img, lay: &Lay, y: i32, tall: i32, (k_in, k_out): (f32, f32), seed: u32, draw: impl FnOnce(&mut Img)) {
    let mut own = Img::new(lay.w.max(0) as usize, tall.max(0) as usize);
    draw(&mut own);
    let shift = -((lay.w as f32) * (1.0 - ease_out(k_in))) as i32;
    let wiped = (lay.w as f32 * k_out) as i32;
    for yy in 0..tall {
        for x in wiped.max(0)..lay.w {
            let from = x - shift;
            if from >= 0 && from < lay.w {
                let c = own.get(from, yy);
                img.set(x, y + yy, c);
            }
        }
    }
    if k_in < 1.0 {
        whoosh(img, lay.w + shift, y, tall, 1, 1.0 - k_in, seed);
    }
}

/// A lower third at `y`: the tab, and the white bar with `line` on it in navy.
pub(super) fn lower_third(img: &mut Img, lay: &Lay, y: i32, tab: Tab, line: &str, k: (f32, f32), seed: u32) {
    let _words = role(Role::Words);
    let u = lay.t;
    slid(img, lay, y, 7 * u, k, seed, |own| {
        // The tab comes in from the picture's edge to the safe area's, and a dot's room past it.
        let tab_w = match tab {
            Tab::Bolt => lay.left + 7 * u,
        };
        own.rect(0, 0, tab_w, 7 * u, ORANGE);
        own.rect(0, 0, tab_w, u, [255, 160, 90]);
        match tab {
            Tab::Bolt => {
                let bolt = bolt(u);
                bolt.draw(own, lay.left + (7 * u - bolt.w) / 2, u);
            }
        }
        own.rect(tab_w, 0, lay.w - tab_w, 7 * u, BAR);
        own.rect(tab_w, 6 * u, lay.w - tab_w, u, BAR_SHADE);
        text(own, line, tab_w + 2 * u, u, u, NAVY);
    });
}

/// How tall the headline bar is.
pub(super) fn headline_tall(lay: &Lay) -> i32 {
    14 * lay.t
}

/// The two-line headline bar at `y`: a navy box with P&D, and a bright blue bar with two lines in white capitals.
pub(super) fn headline(img: &mut Img, lay: &Lay, y: i32, lines: [&str; 2], k: (f32, f32), seed: u32) {
    let _words = role(Role::Words);
    let u = lay.t;
    let tall = headline_tall(lay);
    slid(img, lay, y, tall, k, seed, |own| {
        let logo = chrome_width("P&D", u) + 4 * u;
        // A narrow set drops the logo box: the words need the room.
        let logo = if lay.room() - logo - 3 * u >= width(lines[0], u).max(width(lines[1], u)) { lay.left + logo } else { 0 };
        own.rect(0, 0, logo, tall, NAVY);
        own.rect(0, 0, logo, u, GOLD);
        if logo > 0 {
            chrome_text(own, "P&D", lay.left + 2 * u, (tall - 5 * u) / 2, u, INK);
        }
        own.rect(logo, 0, lay.w - logo, tall, BLUE);
        own.rect(logo, 0, lay.w - logo, u, BLUE_TOP);
        own.rect(logo, tall - u, lay.w - logo, u, [10, 40, 120]);
        // A dot or two in, or none for a line that needs the room.
        let x = logo.max(lay.left) + ((lay.right - logo.max(lay.left) - width(lines[0], u).max(width(lines[1], u))) / 2).clamp(0, 2 * u);
        text(own, lines[0], x, u + u / 2, u, WHITE);
        text(own, lines[1], x, 7 * u + u / 2, u, WHITE);
    });
}

/// The source's call across the top: `said` in gray, then `call`, struck out in red `k` of the way across it.
pub(super) fn struck(img: &mut Img, lay: &Lay, y: i32, said: &str, call: &str, k: f32) {
    let _words = role(Role::Words);
    let u = lay.t;
    img.rect(0, y, lay.w, 7 * u, INK);
    img.rect(0, y + 6 * u, lay.w, u, [60, 64, 90]);
    let whole = format!("{said} {call}");
    let x = lay.centered_t(&whole);
    text(img, said, x, y + u, u, GREY);
    let cx = x + width(said, u) + 4 * u;
    text(img, call, cx, y + u, u, [236, 236, 240]);
    if k > 0.0 {
        strike(img, call, cx, y + u, u, [255, 40, 40], k);
    }
}

/// A word stamped: chrome on a red box, `du` pixels a dot (`Lay::fits`), its middle at (`cx`, `cy`), `ms` after it was slammed (as
/// `slam` grows it). The flash is the caller's.
pub(super) fn stamp(img: &mut Img, lay: &Lay, word: &str, du: i32, cx: i32, cy: i32, ms: i64) {
    let Some(k) = slam(ms) else { return };
    let u = lay.u;
    let letters = Sprite::chrome(word, du, INK);
    let pad = 2 * u;
    let mut boxed = Sprite::new(letters.w + 2 * pad, letters.h + 2 * pad);
    for y in 0..boxed.h {
        for x in 0..boxed.w {
            boxed.put(x, y, if y < u { [255, 120, 120] } else if y >= boxed.h - u { [110, 0, 0] } else { [176, 10, 12] });
        }
    }
    boxed.over(&letters, pad, pad);
    boxed.draw_scaled(img, cx, cy, k);
    if (300..600).contains(&ms) {
        glint(img, &boxed, cx - boxed.w / 2, cy - boxed.h / 2, (ms - 300) as f32 / 300.0);
    }
}

/// A title's word slammed: chrome, edged, `du` pixels a dot (`Lay::fits`), its middle at (`cx`, `cy`); then a glint across it
/// from `glint_ms` after. Nothing before it's slammed.
pub(super) fn slam_title(img: &mut Img, word: &str, du: i32, cx: i32, cy: i32, ms: i64, glint_at: i64) {
    let Some(k) = slam(ms) else { return };
    let s = Sprite::chrome(word, du, INK);
    s.draw_scaled(img, cx, cy, k);
    if (0..300).contains(&(ms - glint_at)) {
        glint(img, &s, cx - s.w / 2, cy - s.h / 2, (ms - glint_at) as f32 / 300.0);
    }
}

/// How white a slam's flash makes the screen, for the slams at `at` (ms), `ms` into whatever has them.
pub(super) fn flashes(at: &[i64], ms: i64) -> f32 {
    at.iter().map(|a| flash(ms - a)).fold(0.0, f32::max)
}

/// The words of a caption, a line each.
pub(super) fn lines(said: &str) -> Vec<&str> {
    said.split('\n').collect()
}

/// The lower third's lightning bolt, `u` pixels a dot: the TVs' own dots on a set, and smooth on a feed.
fn bolt(u: i32) -> Sprite {
    if u > 1 && super::draw::fine_now() {
        let mut s = Sprite::new(4 * u, 5 * u);
        let k = u as f32;
        let pts = [(2.6, 0.0), (4.0, 0.0), (2.7, 2.0), (3.9, 2.0), (0.9, 5.0), (1.7, 2.8), (0.3, 2.8)].map(|(x, y)| (x * k, y * k));
        super::draw::poly_sprite(&mut s, &pts, YELLOW);
        return s;
    }
    Sprite::art(&["..##", ".##.", "####", ".##.", "##.."], &[(b'#', YELLOW)], u)
}

/// Two lines, white and edged, in the middle of the rows from `y`, `most` pixels a dot (or smaller, on a feed, as fits), a line
/// every seven.
pub(super) fn caption(img: &mut Img, lay: &Lay, y: i32, said: &[&str], c: Rgb, most: i32) {
    let _caption = role(Role::Caption);
    let d = lay.fit(said, most);
    for (i, line) in said.iter().enumerate() {
        super::draw::text_edged(img, line, lay.centered_px(line, d), y + i as i32 * 7 * most + 5 * (most - d) / 2, d, c, INK);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_layout_follows_the_size() {
        let small = Lay::new(64, 48);
        assert_eq!((small.u, small.two, small.tick, small.view), (1, false, 8, 40));
        let big = Lay::new(96, 72);
        assert_eq!((big.u, big.two, big.tick, big.view), (1, true, 15, 57));
        let double = Lay::new(128, 96);
        assert_eq!((double.u, double.two, double.tick, double.view), (2, false, 16, 80));
        let tiny = Lay::new(1, 1);
        assert_eq!(tiny.view, 0);
    }

    #[test]
    fn the_top_bar_rolls_from_page_to_page() {
        let lay = Lay::new(64, 48);
        let items: Vec<Item> = ["ONE", "TWO", "SIX"].iter().map(|n| Item { name: n.to_string(), rest: vec![("1,234,567".to_string(), WHITE)] }).collect();
        let shot = |frame| {
            let mut img = Img::new(64, 48);
            top_bar(&mut img, &lay, &items, frame);
            img.px
        };
        assert_eq!(shot(10), shot(100), "a page holds");
        assert_ne!(shot(100), shot(190), "and the next comes");
        assert_ne!(shot(181), shot(190), "rolling in");
    }
}
