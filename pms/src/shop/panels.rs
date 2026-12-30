//! What's to be read in H$N's pop-out: the panel down its left with what's for sale and what it costs, however that's put; what it was like
//! before it and after; and how it's had. They hold still, whatever goes on behind them, and all of it's worked out once for each thing.
//!
//! They're of black glass, so that what's behind shows through: each is drawn twice, on black and on white, and how far those two differ is how
//! much of what's behind is left (`Glass`).

use super::{Show, filled, on_hold};
use super::bling::{GOLD, INK};
use crate::feed::motion::ease::chance;
use crate::feed::fonts::{CONDENSED, Cast, Cut, NORMAL};
use crate::feed::pic::{Pic, Rgb, mix};
use crate::feed::sans::{Face, Paint};
use crate::feed::{Rect, SCREEN_H, SCREEN_W};
use crate::lang::shop as t;

pub(super) static BLACK_LETTERS: Cast = Cast { role: "H$N's names and prices", cuts: &[Cut::new("Arial Black", 900, NORMAL), Cut::new("Segoe UI", 900, NORMAL), Cut::new("Arial", 700, NORMAL)], track: 0.0 };
static LETTERS: Cast = Cast { role: "H$N's words", cuts: &[Cut::new("Segoe UI", 600, NORMAL), Cut::new("Arial", 700, NORMAL)], track: 0.0 };
static NARROW: Cast = Cast { role: "H$N's figures", cuts: &[Cut::new("Bahnschrift", 700, CONDENSED), Cut::new("Arial Narrow", 700, NORMAL), Cut::new("Arial", 700, NORMAL)], track: 0.0 };

const WHITE: Rgb = [250, 250, 246];
const PALE: Rgb = [206, 206, 218];

const NAME: Face = Face::new(14.0, 3.0).cast(&BLACK_LETTERS).cased();
pub(super) const WORDS: Face = Face::new(9.5, 1.7).cast(&LETTERS).cased();
const LABEL: Face = Face::new(8.5, 1.6).cast(&NARROW).cased();
const FIGURES: Face = Face::new(11.0, 2.0).cast(&NARROW).cased();
const PRICE: Face = Face::new(15.0, 2.8).cast(&NARROW).cased();

/// The panel; and what's under the stage.
pub(super) const PANEL: Rect = Rect::new(46, 32, 168, 294);
pub(super) const UNDER: i32 = 344;
/// And where how it's had begins.
pub(super) const HOW: i32 = 402;
/// Where words begin and end in the panel, and across the picture: inside what a set of the day was sure to show.
const LEFT: i32 = 64;
const PANEL_RIGHT: i32 = 200;
const RIGHT: i32 = 576;
/// How long a line of a strip under the stage can be.
const STRIP: usize = 240;
/// The clock's cell.
const CLOCK: i32 = 262;

/// Something that's laid over a picture and lets some of it through: what it adds itself, and how much of what's behind is left, of 256.
pub(super) struct Glass {
    at: Rect,
    px: Vec<[u8; 4]>,
}

impl Glass {
    /// What `black` and `white` have in common, `at` in both: the same thing drawn on each.
    pub fn between(black: &[u8], white: &[u8], at: Rect) -> Glass {
        let (black, white) = (black.as_chunks::<4>().0, white.as_chunks::<4>().0);
        let px = (at.y..at.bottom()).flat_map(|y| (at.x..at.right()).map(move |x| y * SCREEN_W + x)).map(|i| [black[i][0], black[i][1], black[i][2], white[i][1].saturating_sub(black[i][1])]).collect();
        Glass { at, px }
    }

    pub fn over(&self, to: &mut [u8]) {
        let to = to.as_chunks_mut::<4>().0;
        for (y, row) in self.px.chunks_exact(self.at.w).enumerate() {
            for (p, g) in to[(self.at.y + y) * SCREEN_W + self.at.x..].iter_mut().zip(row) {
                let left = u16::from(g[3]) + u16::from(g[3] >> 7);
                *p = [g[0] + ((u16::from(p[0]) * left) >> 8) as u8, g[1] + ((u16::from(p[1]) * left) >> 8) as u8, g[2] + ((u16::from(p[2]) * left) >> 8) as u8, 255];
            }
        }
    }
}

/// What there is under the stage: where it's drawn and how, and its two lines.
type Under = (usize, usize, bool, bool, [String; 2]);

/// The two of them, each with what it was drawn for: while that's the same, so is it.
#[derive(Default)]
pub(super) struct Panels {
    beside: Option<((usize, usize, i64), Glass)>,
    under: Option<(Under, Glass)>,
}

impl Panels {
    /// As they are for `show`: only the first of them that isn't, if there's time to do them one at a time.
    pub fn read(&mut self, show: &Show, now: i64, slowly: bool) {
        // The language too: one of the things on sale changes it.
        let item = (show.item.number(), crate::lang::current(), on_hold());
        if self.beside.as_ref().is_none_or(|b| b.0 != item) {
            self.beside = Some((item, glass(PANEL, |p| beside(p, show))));
            if slowly {
                return;
            }
        }
        let pitch = show.item.pitch();
        // With how it is now in them, where there's something to count.
        let said = [pitch.before, pitch.after].map(|said| filled(said, show.item, now));
        let key = (item.0, item.1, show.has, show.out, said);
        if self.under.as_ref().is_none_or(|u| u.0 != key) {
            let drawn = glass(Rect::new(0, UNDER as usize, SCREEN_W, SCREEN_H - UNDER as usize), |p| under(p, show, &key.4));
            self.under = Some((key, drawn));
        }
    }

    pub fn over(&self, to: &mut [u8]) {
        for g in self.beside.iter().map(|b| &b.1).chain(self.under.iter().map(|u| &u.1)) {
            g.over(to);
        }
    }
}

/// What `draw` draws `at` in the picture, as something to lay over others.
fn glass(at: Rect, draw: impl Fn(&mut Pic)) -> Glass {
    let [black, white] = [0u8, 255].map(|ground| {
        let mut p = Pic::new(SCREEN_W, SCREEN_H);
        p.px.as_chunks_mut::<4>().0.fill([ground, ground, ground, 255]);
        draw(&mut p);
        p
    });
    Glass::between(&black.px, &white.px, at)
}

fn beside(p: &mut Pic, show: &Show) {
    let (x, y, w, h) = (PANEL.x as i32, PANEL.y as i32, PANEL.w as i32, PANEL.h as i32);
    let pitch = show.item.pitch();
    for row in 0..h {
        p.shade(x, y + row, w, 1, mix([34, 26, 46], [6, 5, 12], row as f32 / h as f32 * 1.6), 0.84);
    }
    // Light along the glass's top, cut off slantwise.
    for row in 0..66 {
        p.shade(x, y + row, w - 40 - row / 2, 1, [255, 255, 255], 0.055);
    }
    p.bevel(x, y, w, h, 2, ([255, 232, 150], [176, 116, 28]));
    p.frame(x + 2, y + 2, w - 4, h - 4, [40, 22, 6]);
    let wide = (PANEL_RIGHT - LEFT) as usize;
    let network = LABEL.shrunk_to(t::NETWORK.t(), wide, 6.0);
    network.draw(p, t::NETWORK.t(), LEFT, 99, WHITE);
    p.rect(LEFT, 112, PANEL_RIGHT - LEFT, 1, [176, 128, 44]);
    LABEL.draw(p, &t::NUMBER.with(&[("n", &format!("99-{:04}", (show.item.number() + 1) * 417))]), LEFT, 119, GOLD);
    let lines = NAME.wrap(pitch.name.t(), wide);
    let two = lines.len() > 1;
    for (i, line) in lines.iter().take(2).enumerate() {
        NAME.shrunk_to(line, wide, 8.0).shadowed(p, line, LEFT, if two { 133 } else { 141 } + i as i32 * 19, WHITE, INK);
    }
    // What it costs, however it's put.
    for (what, y) in [(t::VALUE, 175), (t::SAVE, 218), (t::SHIPPING, 232)] {
        LABEL.shrunk_to(what.t(), 92, 6.0).draw(p, what.t(), LEFT, y + 2, PALE);
        FIGURES.right(p, "$0.00", PANEL_RIGHT, y, WHITE, None);
    }
    p.vgradient(x + 3, 191, w - 6, 22, [196, 40, 34], [116, 12, 18]);
    p.rect(x + 3, 191, w - 6, 1, [255, 150, 120]);
    let price = LABEL.shrunk_to(t::PRICE.t(), 74, 6.0);
    price.draw(p, t::PRICE.t(), LEFT, 198, WHITE);
    PRICE.right(p, "$0.00", PANEL_RIGHT, 195, Paint::Down([255, 250, 214], GOLD), Some([60, 4, 8]));
    LABEL.shrunk_to(t::EASY.t(), wide, 5.5).draw(p, t::EASY.t(), LEFT, 247, GOLD);
    // How long there is, how many there are, and who else wants one.
    p.vgradient(x + 3, CLOCK, w - 6, 22, [26, 46, 108], [10, 18, 52]);
    p.rect(x + 3, CLOCK, w - 6, 1, [120, 150, 230]);
    LABEL.shrunk_to(t::LEFT.t(), 84, 6.0).draw(p, t::LEFT.t(), LEFT, CLOCK + 7, WHITE);
    LABEL.shrunk_to(t::STOCK.t(), wide, 5.5).draw(p, t::STOCK.t(), LEFT, 291, PALE);
    let (callers, some) = (t::CALLERS.with(&[("n", &on_hold())]), on_hold() > 0);
    LABEL.shrunk_to(&callers, wide, 5.5).draw(p, &callers, LEFT, 304, if some { GOLD } else { PALE });
}

/// The time there is left, in its cell.
pub(super) fn clock(p: &mut Pic, left: i64) {
    let secs = left.max(0) / 1000;
    PRICE.right(p, &format!("0:{secs:02}"), PANEL_RIGHT, CLOCK + 4, if secs < 9 { [255, 120, 96] } else { WHITE }, None);
}

fn under(p: &mut Pic, show: &Show, [before, after]: &[String; 2]) {
    let (wide, half) = (SCREEN_W as i32, SCREEN_W as i32 / 2);
    // Two panes of the same glass, in one frame.
    for row in 0..HOW - UNDER {
        p.shade(0, UNDER + row, wide, 1, mix([40, 32, 54], [6, 5, 12], row as f32 / 40.0), 0.88);
    }
    p.shade(0, UNDER + 2, wide, 15, [255, 255, 255], 0.06);
    p.rect(0, UNDER, wide, 1, [255, 236, 164]);
    p.rect(0, UNDER + 1, wide, 1, [176, 116, 28]);
    p.vgradient(half - 1, UNDER + 2, 2, HOW - UNDER, [255, 226, 138], [128, 78, 16]);
    for (x, label, said, ink, ground, tag_ink) in [(LEFT, t::BEFORE, before, PALE, [92, 92, 108], WHITE), (half + 16, t::AFTER, after, WHITE, GOLD, INK)] {
        let tag = LABEL.width(label.t()) as i32 + 12;
        p.vgradient(x, UNDER + 7, tag, 13, mix(ground, [255; 3], 0.25), mix(ground, [0; 3], 0.15));
        LABEL.draw(p, label.t(), x + 6, UNDER + 9, tag_ink);
        for (i, line) in WORDS.wrap(said, STRIP).iter().take(2).enumerate() {
            WORDS.draw(p, line, x, UNDER + 24 + i as i32 * 14, ink);
        }
    }
    // And how it's had: candy paint, over flake.
    let deep = SCREEN_H as i32 - HOW;
    let (lit, body, dark) = if show.has { ([120, 255, 170], [8, 128, 66], [2, 30, 18]) } else { ([255, 120, 96], [190, 14, 26], [40, 0, 8]) };
    for y in 0..deep {
        let k = y as f32 / deep as f32;
        // It's round, so there's a light along it, and it shows the floor again at its foot.
        let c = mix(mix(body, lit, (1.0 - (k - 0.16).abs() / 0.13).max(0.0).powi(2) * 0.62), dark, ((k - 0.24) * 1.5).clamp(0.0, 1.0));
        let c = mix(c, body, ((k - 0.80) * 3.0).clamp(0.0, 0.5));
        for x in 0..wide {
            let flake = chance((x + y * wide) as u32, 11);
            p.set(x, HOW + y, if flake > 0.93 { mix(c, lit, (flake - 0.93) * 7.0) } else { c });
        }
    }
    let line = if show.has { t::HOW_BACK } else if show.out { show.item.how_out() } else { t::HOW };
    let face = Face::new(14.0, 2.8).cast(&BLACK_LETTERS).cased().shrunk_to(line.t(), (RIGHT - LEFT) as usize, 7.0);
    face.centred(p, line.t(), half, HOW + 17, WHITE, Some(INK));
}

/// A bubble's width for what's said in it, and the lines that makes.
fn said_in(said: &str) -> (i32, Vec<String>) {
    let of = |wide: i32| (wide, WORDS.wrap(said, wide as usize - 16));
    let usual = of(118);
    if usual.1.len() < 6 { usual } else { of(142) }
}

/// Whether a thing's name, what's said of it before and after, and what the host says each go where they're put.
#[cfg(test)]
pub(super) fn fits(name: &str, strips: [&str; 2], said: &str) -> bool {
    NAME.wrap(name, (PANEL_RIGHT - LEFT) as usize).len() <= 2 && strips.iter().all(|s| WORDS.wrap(s, STRIP).len() <= 2) && said_in(said).1.len() <= 6
}

/// What the host says, over his head: `cx` is where that is, and `foot` where its tail ends.
pub(super) fn bubble(p: &mut Pic, said: &str, cx: i32, foot: i32) {
    // A long one's wider, for it not to reach what hangs over it.
    let (wide, lines) = said_in(said);
    let tall = lines.len() as i32 * 14 + 13;
    let x = RIGHT + 8 - wide;
    let y = (foot - 14 - tall).max(40);
    p.shadow(x, y, wide, tall, INK);
    p.rect(x - 2, y - 2, wide + 4, tall + 4, INK);
    p.bevel(x - 1, y - 1, wide + 2, tall + 2, 1, (GOLD, GOLD));
    p.rect(x, y, wide, tall, [252, 249, 236]);
    for i in 0..14 {
        let w = 14 - i;
        p.rect(cx - 8 + i / 3, y + tall + i, w + 2, 1, GOLD);
        if w > 2 {
            p.rect(cx - 7 + i / 3, y + tall + i - 1, w, 1, [252, 249, 236]);
        }
    }
    for (i, line) in lines.iter().enumerate() {
        WORDS.draw(p, line, x + 8, y + 8 + i as i32 * 14, INK);
    }
}

/// A card where the host would be, when he isn't.
pub(super) fn note(p: &mut Pic, said: &str, cx: i32, foot: i32) {
    let lines = WORDS.wrap(said, 88);
    let (w, tall) = (106, lines.len() as i32 * 15 + 16);
    let (x, y) = (cx - w / 2, foot - tall);
    p.shadow(x, y, w, tall, INK);
    p.rect(x, y, w, tall, [252, 249, 236]);
    p.bevel(x + 2, y + 2, w - 4, tall - 4, 1, (GOLD, [176, 116, 28]));
    for (i, line) in lines.iter().enumerate() {
        WORDS.centred(p, line, cx, y + 10 + i as i32 * 15, INK, None);
    }
}
