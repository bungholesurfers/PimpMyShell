//! The sign channel 3 has up while its crab's out for a walk (crate::crab): a card on a string, on the set in its pixel letters, and in
//! the pop-out by hand.

use super::cable_guy::PEN;
use super::{Canvas, text_width};
use crate::feed::pic::{Pic, Rgb};
use crate::feed::sans::Face;
use crate::feed::{SCREEN_H, SCREEN_W};
use crate::lang::crab as t;

const CARD: Rgb = [244, 238, 214];
const SHADE: Rgb = [196, 186, 152];
const STRING: Rgb = [150, 140, 110];
const INK: Rgb = [196, 20, 20];

/// On a set, `c` cleared to black, once it's `down` by that much (0 to 1) from over the top.
pub(super) fn on_a_set(c: &mut Canvas, down: f32) {
    if down <= 0.0 {
        return;
    }
    let scale = (c.h / 48).max(1);
    let lines: Vec<&str> = t::SIGN.t().split('\n').collect();
    let wide = lines.iter().map(|l| text_width(l, scale)).max().unwrap_or(0) + 8 * scale;
    let tall = lines.len() * 8 * scale + 5 * scale;
    let (left, top) = (c.w.saturating_sub(wide) / 2, (c.h.saturating_sub(tall)) / 2 + 4 * scale);
    // How many rows it's still to come: what's over the top isn't seen.
    let up = ((1.0 - down.min(1.0)) * (top + tall) as f32) as usize;
    // The nail, and the string down to the card's corners.
    let (nail, middle) = (top.saturating_sub(10 * scale), c.w / 2);
    for y in nail..top {
        let out = (y - nail) * (wide / 2 - 4 * scale) / (top - nail).max(1);
        for x in (0..scale).filter(|_| y >= up) {
            c.set(middle.saturating_sub(out) + x, y - up, STRING);
            c.set((middle + out).saturating_sub(x), y - up, STRING);
        }
    }
    for y in top.max(up)..(top + tall).min(c.h) {
        for x in left..(left + wide).min(c.w) {
            let edge = y + scale >= top + tall || x + scale >= left + wide;
            c.set(x, y - up, if edge { SHADE } else { CARD });
        }
    }
    for (i, line) in lines.iter().enumerate() {
        let (x, y) = (c.w.saturating_sub(text_width(line, scale)) / 2, top + 4 * scale + i * 8 * scale);
        if y >= up {
            c.text(line, x, y - up, scale, INK, false);
        }
    }
}

const WORDS: Face = Face::new(40.0, 5.0).cast(&PEN).cased();
const NAME: Face = Face::new(19.0, 2.6).cast(&PEN).cased();

/// In the pop-out, the same way.
pub(super) fn on_a_feed(p: &mut Pic, down: f32) {
    let (w, h) = (SCREEN_W as i32, SCREEN_H as i32);
    p.rect(0, 0, w, h, [0, 0, 0]);
    if down <= 0.0 {
        return;
    }
    let lines: Vec<&str> = t::SIGN.t().split('\n').collect();
    let by = t::SIGNED.t();
    let wide = lines.iter().map(|l| WORDS.width(l)).chain([NAME.width(by)]).max().unwrap_or(0) as i32 + 84;
    let wide = wide.min(w - 120);
    let tall = lines.len() as i32 * 58 + 74;
    let (left, top) = ((w - wide) / 2, (h - tall) / 2 + 34);
    let top = top - ((1.0 - down.min(1.0)) * (top + tall) as f32) as i32;
    let nail = (w / 2, top - 84);
    for end in [left + 26, left + wide - 26] {
        super::cable_guy::stroke(p, (nail.0 as f32, nail.1 as f32), (end as f32, top as f32 + 12.0), 1.4, STRING);
    }
    p.vgradient(left, top, wide, tall, CARD, [228, 220, 190]);
    p.bevel(left, top, wide, tall, 3, ([255, 252, 236], SHADE));
    for end in [left + 26, left + wide - 26] {
        p.rect(end - 4, top + 8, 8, 8, [70, 62, 44]);
    }
    p.rect(nail.0 - 5, nail.1 - 5, 10, 10, [186, 190, 200]);
    p.rect(nail.0 - 5, nail.1 - 5, 10, 3, [236, 240, 248]);
    let mut y = top + 30;
    for line in &lines {
        WORDS.draw(p, line, (w - WORDS.width(line) as i32) / 2, y, INK);
        y += 58;
    }
    let hand = NAME.leaning(0.2);
    hand.draw(p, by, left + wide - hand.width(by) as i32 - 34, y - 2, [40, 44, 60]);
}
