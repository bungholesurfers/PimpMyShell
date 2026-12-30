//! The PIMPBOX's own notifications: a slab low across the picture, over whatever's playing, for a few seconds, saying something
//! about the console itself (ATTRACT going off because you're playing, say). The console's mark comes up first, past its size
//! and back; the slab grows out of it to the right, black and green as the console's own colors are, with a green rim; its
//! words come in from under the mark; a beam of light crosses it once, as one crosses the PIMPBOX card beside the remote; and
//! after a few seconds the words go, the slab goes back into the mark, and the mark goes. The idea is the system notifications
//! a console of a later day drew over its games; the art is the PIMPBOX's.
//!
//! Drawn here, onto the picture as it's shown: the window's at its video mode's size, and the taskbar's at the stamp's, which
//! has no room for words, and shows only the slab coming and going with the mark on it.
//!
//! An achievement unlocked (the daemon's achievements.rs) is its own kind: the rim and the heading gold, the mark struck in a gold
//! coin, and its points and name under the heading. Several unlocked at once wait their turn, each said whole (`queue`).

use std::collections::{HashMap, VecDeque};
use std::time::Instant;

use pimpbox_boot::Lettering;
use pimpbox_boot::icon;

/// What it says.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum What {
    /// ATTRACT's on: the games take turns.
    AttractOn,
    /// ATTRACT's off, by its key on the PIMPBOX card.
    AttractOff,
    /// ATTRACT's off: you're playing.
    Played,
    /// ATTRACT's off: you picked a game.
    Picked,
    /// An achievement's been unlocked: its points, and its name, as the daemon said them (in the language PimpMyShell speaks).
    Achievement { points: u32, name: String },
}

impl What {
    /// Its heading, and the line under it, in the language PimpMyShell speaks.
    fn words(&self) -> (String, String) {
        use pms_lang::pimpbox as t;
        let (heading, line) = match self {
            What::AttractOn => (t::ATTRACT_ON.t(), t::ATTRACT_ON_BODY.t()),
            What::AttractOff => (t::ATTRACT_OFF.t(), t::ATTRACT_OFF_BODY.t()),
            What::Played => (t::ATTRACT_OFF.t(), t::ATTRACT_PLAYED.t()),
            What::Picked => (t::ATTRACT_OFF.t(), t::ATTRACT_PICKED.t()),
            What::Achievement { points, name } => return (t::ACHIEVEMENT.t().to_string(), t::ACHIEVEMENT_LINE.with(&[("points", points), ("name", name)])),
        };
        (heading.to_string(), line.to_string())
    }

    fn achievement(&self) -> bool {
        matches!(self, What::Achievement { .. })
    }
}

/// What the daemon says on the console's screen of an achievement unlocked: `achievement\t<number>\t<points>\t<name>`, numbered
/// from 1 as they're unlocked, so that each is said once however many times the screen's read. Its number, and what's to be said;
/// None for anything else, or a name that can't be one of ours.
pub fn achievement(line: &str) -> Option<(u64, What)> {
    let mut parts = line.strip_prefix("achievement\t")?.splitn(3, '\t');
    let n = parts.next()?.trim().parse().ok()?;
    let points = parts.next()?.trim().parse().ok()?;
    let name = parts.next()?.trim();
    (!name.is_empty() && name.chars().count() <= 80 && !name.chars().any(char::is_control)).then(|| (n, What::Achievement { points, name: name.to_string() }))
}

/// When each part of it happens, in seconds from when it's first seen: the mark comes up; the slab grows out of it; the words
/// come in; the beam crosses; it all stays; the words go; the slab goes back into the mark; and the mark goes.
const POPS: f32 = 0.28;
const GROWS: (f32, f32) = (0.24, 0.62);
const WORDS: (f32, f32) = (0.44, 0.80);
const BEAM: (f32, f32) = (0.85, 1.45);
const WORDS_GO: (f32, f32) = (4.55, 4.75);
const SHRINKS: (f32, f32) = (4.65, 5.0);
const GOES: (f32, f32) = (5.0, 5.25);
/// How long it's there in all.
pub const TAKES: f32 = GOES.1;

/// Its colors: the slab's, from its top to its bottom; its rim; the beam; the heading; the line under it.
const SLAB_TOP: [f32; 3] = [0x22 as f32, 0x3C as f32, 0x16 as f32];
const SLAB_BOTTOM: [f32; 3] = [0x05 as f32, 0x0C as f32, 0x04 as f32];
const RIM: [f32; 3] = [0x9B as f32, 0xE4 as f32, 0x00 as f32];
const LIGHT: [f32; 3] = [0xF0 as f32, 0xFF as f32, 0xD0 as f32];
const HEADING: [f32; 3] = [0x9B as f32, 0xE4 as f32, 0x00 as f32];
const LINE: [f32; 3] = [0xF4 as f32, 0xFF as f32, 0xE8 as f32];
/// An achievement's: its rim and heading gold; and its coin, lit from the top left, darker at its edge, the mark struck in it.
const GOLD: [f32; 3] = [0xFF as f32, 0xC8 as f32, 0x3D as f32];
const COIN_LIT: [f32; 3] = [0xFF as f32, 0xE6 as f32, 0x8A as f32];
const COIN: [f32; 3] = [0xE8 as f32, 0xA3 as f32, 0x17 as f32];
const COIN_EDGE: [f32; 3] = [0x9C as f32, 0x62 as f32, 0x08 as f32];
const STRUCK: [f32; 3] = [0x5A as f32, 0x34 as f32, 0x00 as f32];

/// Its words, lettered for a size: the heading, the line under it, and the size of letter they were drawn at.
struct Letters {
    tall: usize,
    what: What,
    heading: Option<Lettering>,
    line: Option<Lettering>,
    px: (i32, i32),
}

/// The notification: what it's saying, if it is, what's waiting its turn, and its parts made ready at the sizes it's been drawn.
#[derive(Default)]
pub struct Notify {
    /// What it's saying, and since when it's been seen (None: not yet, and its clock hasn't started).
    now: Option<(What, Option<Instant>)>,
    /// Achievements waiting their turn, the first next.
    waiting: VecDeque<What>,
    letters: Vec<Letters>,
    /// The mark at each size it's been drawn, RGBA; and the mark alone at each size it's been struck in a coin, how much of each
    /// pixel it covers.
    marks: HashMap<usize, Vec<[u8; 4]>>,
    struck: HashMap<usize, Vec<u8>>,
}

fn blend(px: &mut u32, color: [f32; 3], alpha: f32) {
    let a = alpha.clamp(0.0, 1.0);
    if a <= 0.0 {
        return;
    }
    let mix = |shift: u32, c: f32| ((((*px >> shift) & 0xFF) as f32 * (1.0 - a) + c * a) as u32).min(255) << shift;
    *px = mix(16, color[0]) | mix(8, color[1]) | mix(0, color[2]);
}

/// 0 to 1 between `from` and `to`, quick at first and settling.
fn settling(x: f32, (from, to): (f32, f32)) -> f32 {
    1.0 - (1.0 - ((x - from) / (to - from)).clamp(0.0, 1.0)).powi(3)
}

/// How far a rounded rectangle (`left`, `top`, `right`, `bottom`, its corners `radius` round) is from the point `x`, `y`: less
/// than 0 inside it.
fn distance(x: f32, y: f32, (left, top, right, bottom): (f32, f32, f32, f32), radius: f32) -> f32 {
    let (cx, cy, hw, hh) = ((left + right) / 2.0, (top + bottom) / 2.0, (right - left) / 2.0, (bottom - top) / 2.0);
    let r = radius.min(hw).min(hh);
    let (qx, qy) = ((x - cx).abs() - (hw - r), (y - cy).abs() - (hh - r));
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
}

impl Notify {
    /// Says `what` from now on, in place of whatever it was saying. An achievement it was saying waits to be said again, whole.
    pub fn say(&mut self, what: What) {
        if let Some((was, _)) = self.now.take().filter(|(was, _)| was.achievement()) {
            self.waiting.push_front(was);
        }
        self.now = Some((what, None));
    }

    /// Says `what` once it's said what it's saying, and what's waiting before it: an achievement, in its turn.
    pub fn queue(&mut self, what: What) {
        if self.now.is_none() {
            self.now = Some((what, None));
        } else {
            self.waiting.push_back(what);
        }
    }

    /// What it's saying, if anything.
    pub fn saying(&self) -> Option<&What> {
        self.now.as_ref().map(|(what, _)| what)
    }

    /// How far into it, in seconds: its clock starts the first time this is asked, which is when it's first drawn, so that
    /// one said while nothing's showing is seen whole. None once it's over, and then it's gone, and what's waiting is next.
    pub fn at(&mut self) -> Option<f32> {
        let (_, since) = self.now.as_mut()?;
        let t = since.get_or_insert_with(Instant::now).elapsed().as_secs_f32();
        if t >= TAKES {
            self.now = self.waiting.pop_front().map(|next| (next, None));
            if self.now.is_none() {
                self.marks.clear();
                self.struck.clear();
            }
            return None;
        }
        Some(t)
    }

    /// The same over the taskbar's picture: its pixels B, G, R and A, `w` by `h`.
    pub fn over_bytes(&mut self, bgra: &mut [u8], size: (usize, usize), t: f32) {
        let mut picture: Vec<u32> = bgra.chunks(4).map(|p| u32::from_le_bytes([p[0], p[1], p[2], 0])).collect();
        self.over(&mut picture, size, t);
        for (to, p) in bgra.chunks_mut(4).zip(picture) {
            let [b, g, r, _] = p.to_le_bytes();
            to[..3].copy_from_slice(&[b, g, r]);
        }
    }

    /// Puts it on `picture` (its pixels 0x00RRGGBB, `w` by `h`), as it is `t` seconds in.
    pub fn over(&mut self, picture: &mut [u32], (w, h): (usize, usize), t: f32) {
        let Some(what) = self.now.as_ref().map(|(what, _)| what.clone()) else { return };
        if !(0.0..TAKES).contains(&t) || w == 0 || h == 0 || picture.len() < w * h {
            return;
        }
        let gold = what.achievement();
        let (rim_color, heading_color) = if gold { (GOLD, GOLD) } else { (RIM, HEADING) };
        let (wf, hf) = (w as f32, h as f32);
        let tall = (hf * 0.15).max(5.0);
        let pad = tall * 0.14;
        let mark = tall - 2.0 * pad;
        let bottom = hf - (hf * 0.07).max(1.0);
        let top = bottom - tall;
        // Words only where there's room for them to be read.
        let words = tall >= 26.0;
        if words && !self.letters.iter().any(|l| l.tall == h && l.what == what) {
            let (heading, line) = what.words();
            let px = ((tall * 0.27) as i32, (tall * 0.33) as i32);
            self.letters.retain(|l| l.tall != h);
            self.letters.push(Letters { tall: h, what: what.clone(), heading: pimpbox_boot::fonts::lettering(&heading, "Segoe UI", 700, false, px.0), line: pimpbox_boot::fonts::lettering(&line, "Segoe UI", 400, false, px.1), px });
        }
        let letters = self.letters.iter().find(|l| l.tall == h && l.what == what).filter(|_| words);
        let text_wide = letters.map_or(0.0, |l| {
            let wide = |lettered: &Option<Lettering>, px: i32| lettered.as_ref().map_or(0.0, |l| (l.w as i32 - px) as f32);
            wide(&l.heading, l.px.0).max(wide(&l.line, l.px.1))
        });
        let full = if words { tall + tall * 0.12 + text_wide + tall * 0.5 } else { wf * 0.62 }.min(wf * 0.94).max((tall * 2.0).min(wf));
        let left = ((wf - full) / 2.0).max(0.0);
        // The mark's size as it comes up and goes; how far the slab's grown out of it; how much of it all there is.
        let pop = if t < POPS {
            let x = t / POPS;
            // Past its size, and back.
            1.0 + 2.2 * (x - 1.0).powi(3) + 1.2 * (x - 1.0).powi(2)
        } else {
            1.0 - settling(t, GOES).powi(2)
        }
        .max(0.0);
        let grown = settling(t, GROWS) * (1.0 - settling(t, SHRINKS));
        let shown = (t / 0.1).clamp(0.0, 1.0) * (1.0 - settling(t, GOES));
        let (cx, cy) = (left + tall / 2.0, top + tall / 2.0);
        let wide = tall + (full - tall) * grown;
        let (slab, radius) = if grown <= 0.001 {
            let half = tall * pop / 2.0;
            ((cx - half, cy - half, cx + half, cy + half), tall * 0.3 * pop)
        } else {
            ((left, top, left + wide, bottom), tall * 0.3)
        };
        if slab.2 - slab.0 < 0.5 {
            return;
        }
        let rim = (tall / 40.0).max(1.0);
        let soft = tall * 0.2;
        let drop = tall * 0.07;
        // The beam goes from beyond its left to beyond its right, seen only where it's over the slab.
        let beam = (BEAM.0..BEAM.1).contains(&t).then_some(slab.0 - tall + (slab.2 - slab.0 + 2.0 * tall) * (t - BEAM.0) / (BEAM.1 - BEAM.0));
        let (x0, x1) = (((slab.0 - soft).floor().max(0.0)) as usize, ((slab.2 + soft).ceil() as usize).min(w));
        let (y0, y1) = (((slab.1 - soft).floor().max(0.0)) as usize, ((slab.3 + soft + drop).ceil() as usize).min(h));
        for y in y0..y1 {
            let fy = y as f32 + 0.5;
            let down = ((fy - slab.1) / (slab.3 - slab.1)).clamp(0.0, 1.0);
            let body: [f32; 3] = std::array::from_fn(|i| SLAB_TOP[i] + (SLAB_BOTTOM[i] - SLAB_TOP[i]) * down);
            // A line across every other row of it, a little darker, as a picture tube has.
            let body = if y % 2 == 1 { body.map(|c| c * 0.86) } else { body };
            for x in x0..x1 {
                let fx = x as f32 + 0.5;
                let px = &mut picture[y * w + x];
                // Its shadow, soft, a little under it.
                let under = distance(fx, fy - drop, slab, radius);
                if under > 0.0 {
                    blend(px, [0.0; 3], 0.5 * shown * (1.0 - under / soft).clamp(0.0, 1.0).powi(2));
                }
                let d = distance(fx, fy, slab, radius);
                let cover = (0.5 - d).clamp(0.0, 1.0) * shown;
                if cover <= 0.0 {
                    continue;
                }
                blend(px, body, 0.92 * cover);
                // Its rim, brightest along the top.
                if d > -rim - 0.5 {
                    blend(px, rim_color, cover * (d + rim + 0.5).clamp(0.0, 1.0) * (1.0 - 0.55 * down));
                }
                // A glow of glass across its upper part.
                if down < 0.45 {
                    blend(px, LIGHT, cover * 0.07 * (1.0 - down / 0.45));
                }
                // The beam, leaning, going across it.
                if let Some(beam) = beam {
                    let off = ((fx - beam) + (fy - cy) * 0.45).abs() / (tall * 0.24);
                    if off < 1.0 {
                        blend(px, LIGHT, cover * 0.38 * (1.0 - off));
                    }
                }
            }
        }
        // The mark, as big as it's come up: for an achievement, struck in a gold coin.
        let side = (mark * pop).round() as usize;
        if side >= 1 && gold {
            coin(&mut self.struck, picture, (w, h), (cx, cy), side, shown);
        } else if side >= 1 {
            let pixels = self.marks.entry(side).or_insert_with(|| icon::pixels(side as u32, icon::colors(icon::Look::Mark), icon::shape()));
            let (mx, my) = ((cx - side as f32 / 2.0).round() as i32, (cy - side as f32 / 2.0).round() as i32);
            for (row, line) in pixels.chunks(side).enumerate() {
                let y = my + row as i32;
                if y < 0 || y >= h as i32 {
                    continue;
                }
                for (col, [r, g, b, a]) in line.iter().enumerate() {
                    let x = mx + col as i32;
                    if x >= 0 && x < w as i32 && *a > 0 {
                        blend(&mut picture[y as usize * w + x as usize], [*r, *g, *b].map(f32::from), shown * f32::from(*a) / 255.0);
                    }
                }
            }
        }
        // Its words: in from under the mark, each a moment after the one above it, seen only as far as the slab's grown.
        let Some(letters) = letters else { return };
        let gone = 1.0 - settling(t, WORDS_GO);
        let clip = slab.2 - radius * 0.6;
        let start = left + tall + tall * 0.12;
        let mut write = |lettered: &Option<Lettering>, px: i32, nth: f32, down: f32, color: [f32; 3]| {
            let Some(l) = lettered else { return };
            let come = settling(t, (WORDS.0 + 0.08 * nth, WORDS.1 + 0.08 * nth));
            let alpha = come * gone * shown;
            if alpha <= 0.0 {
                return;
            }
            // Lettered with room to its left of half its size, which isn't part of where it starts.
            let x0 = (start - (1.0 - come) * tall * 0.45) as i32 - px / 2;
            let y0 = (top + tall * down) as i32;
            for (ly, covers) in l.cover.chunks(l.w).enumerate() {
                let y = y0 + ly as i32;
                if y < 0 || y >= h as i32 || (y as f32) >= slab.3 {
                    continue;
                }
                for (lx, cover) in covers.iter().enumerate().filter(|(_, c)| **c > 0) {
                    let x = x0 + lx as i32;
                    if x >= 0 && x < w as i32 && (x as f32) < clip && (x as f32) > cx + mark / 2.0 {
                        blend(&mut picture[y as usize * w + x as usize], color, alpha * f32::from(*cover) / 255.0);
                    }
                }
            }
        };
        write(&letters.heading, letters.px.0, 0.0, 0.12, heading_color);
        write(&letters.line, letters.px.1, 1.0, 0.44, LINE);
    }

}

/// An achievement's coin, `side` across, round (`cx`, `cy`): gold, lit from the top left, darker at its edge, with the PIMPBOX's
/// mark struck in it (`struck`: the mark alone at each size it's been struck at); as much of it as `shown`.
fn coin(struck: &mut HashMap<usize, Vec<u8>>, picture: &mut [u32], (w, h): (usize, usize), (cx, cy): (f32, f32), side: usize, shown: f32) {
    let r = side as f32 / 2.0;
    let edge = (r * 0.16).max(1.0);
    // The mark alone, white on black, at the size it's struck at: how much of each pixel it covers.
    let inner = ((side as f32) * 0.78).round().max(1.0) as usize;
    let mask = struck.entry(inner).or_insert_with(|| {
        let white = icon::Colors { ink: [255, 255, 255], paper: [0, 0, 0] };
        icon::pixels(inner as u32, white, icon::shape()).iter().map(|[r, _, _, a]| ((u16::from(*r) * u16::from(*a)) / 255) as u8).collect()
    });
    let (left, top) = ((cx - r).floor() as i32, (cy - r).floor() as i32);
    let (inner_left, inner_top) = ((cx - inner as f32 / 2.0).round() as i32, (cy - inner as f32 / 2.0).round() as i32);
    for y in top.max(0)..(top + side as i32 + 2).min(h as i32) {
        for x in left.max(0)..(left + side as i32 + 2).min(w as i32) {
            let (fx, fy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
            let d = fx.hypot(fy);
            let cover = (r - d + 0.5).clamp(0.0, 1.0) * shown;
            if cover <= 0.0 {
                continue;
            }
            // Lit from the top left: lighter there, the coin's own gold across its middle.
            let lit = (0.5 - (fx + fy) / (4.0 * r)).clamp(0.0, 1.0);
            let face: [f32; 3] = std::array::from_fn(|i| COIN[i] + (COIN_LIT[i] - COIN[i]) * lit);
            let px = &mut picture[y as usize * w + x as usize];
            blend(px, if d > r - edge { COIN_EDGE } else { face }, cover);
            let (mx, my) = (x - inner_left, y - inner_top);
            if mx >= 0 && my >= 0 && (mx as usize) < inner && (my as usize) < inner && d < r - edge {
                let struck = f32::from(mask[my as usize * inner + mx as usize]) / 255.0;
                if struck > 0.0 {
                    blend(px, STRUCK, cover * struck * 0.9);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GREY: u32 = 0x0040_4040;

    fn drawn(what: What, (w, h): (usize, usize), t: f32) -> Vec<u32> {
        let mut picture = vec![GREY; w * h];
        let mut n = Notify::default();
        n.say(what);
        n.over(&mut picture, (w, h), t);
        picture
    }

    /// Whether any pixel is the mark's paper, or near it (its orange square).
    fn has_mark(picture: &[u32]) -> bool {
        let [r, g, b] = icon::colors(icon::Look::Mark).paper.map(i32::from);
        picture.iter().any(|p| ((p >> 16 & 0xFF) as i32 - r).abs() < 8 && ((p >> 8 & 0xFF) as i32 - g).abs() < 8 && ((p & 0xFF) as i32 - b).abs() < 8)
    }

    #[test]
    fn it_comes_with_its_mark_stays_and_goes() {
        let size = (640, 480);
        // Before it and after it, the picture's left alone.
        assert!(drawn(What::Played, size, -0.1).iter().all(|p| *p == GREY));
        assert!(drawn(What::Played, size, TAKES).iter().all(|p| *p == GREY));
        // At first, the mark alone; the slab's grown out of it a second in, low on the picture, in the middle; it stays.
        let first = drawn(What::Played, size, 0.15);
        assert!(has_mark(&first));
        let changed = |picture: &[u32]| picture.iter().enumerate().filter(|(_, p)| **p != GREY).map(|(i, _)| (i % size.0, i / size.0)).collect::<Vec<_>>();
        let (early, there) = (changed(&first), changed(&drawn(What::Played, size, 2.0)));
        assert!(there.len() > early.len() * 3, "{} then {}", early.len(), there.len());
        let (left, right) = (there.iter().map(|p| p.0).min().unwrap(), there.iter().map(|p| p.0).max().unwrap());
        let (top, bottom) = (there.iter().map(|p| p.1).min().unwrap(), there.iter().map(|p| p.1).max().unwrap());
        assert!(top > size.1 * 3 / 4 && bottom < size.1, "low on it: {top}..{bottom}");
        assert!((left as i32 + right as i32 - size.0 as i32).abs() < 4, "in the middle: {left}..{right}");
        // Its words are lettered for the picture, and it's as wide as what it says takes.
        let mut n = Notify::default();
        n.say(What::Played);
        n.over(&mut vec![GREY; size.0 * size.1], size, 2.0);
        assert!(n.letters.iter().any(|l| l.heading.is_some() && l.line.is_some()), "lettered");
        let width = |what| {
            let changed = changed(&drawn(what, size, 2.0));
            changed.iter().map(|p| p.0).max().unwrap() - changed.iter().map(|p| p.0).min().unwrap()
        };
        assert_ne!(width(What::Played), width(What::AttractOn));
        // At the end, back to the mark, and then nothing.
        assert!(changed(&drawn(What::Played, size, 5.05)).len() < there.len() / 3);
    }

    #[test]
    fn on_a_stamp_there_are_no_words_but_the_slab_and_the_mark() {
        let mut stamp = vec![0u8; 64 * 48 * 4];
        stamp.chunks_mut(4).for_each(|p| p.copy_from_slice(&[0x40, 0x40, 0x40, 255]));
        let mut n = Notify::default();
        n.say(What::Picked);
        n.over_bytes(&mut stamp, (64, 48), 2.0);
        assert!(n.letters.is_empty(), "nothing lettered");
        assert!(stamp.chunks(4).all(|p| p[3] == 255), "still opaque");
        let changed = stamp.chunks(4).filter(|p| p[..3] != [0x40, 0x40, 0x40]).count();
        assert!(changed > 64 * 48 / 20, "the slab's there: {changed}");
    }

    #[test]
    fn its_clock_starts_when_its_first_seen_and_it_goes_when_its_over() {
        let mut n = Notify::default();
        assert_eq!(n.at(), None);
        n.say(What::AttractOn);
        std::thread::sleep(std::time::Duration::from_millis(30));
        assert!(n.at().is_some_and(|t| t < 0.02), "not from when it was said");
        assert_eq!(n.saying(), Some(&What::AttractOn));
        n.now = Some((What::AttractOn, Some(Instant::now() - std::time::Duration::from_secs_f32(TAKES + 0.1))));
        assert_eq!(n.at(), None);
        assert_eq!(n.saying(), None);
    }

    fn unlocked(name: &str) -> What {
        What::Achievement { points: 25, name: name.to_string() }
    }

    /// Achievements unlocked together are each said whole, in turn; one cut short by ATTRACT's news is said again after it.
    #[test]
    fn achievements_wait_their_turn() {
        let mut n = Notify::default();
        n.queue(unlocked("first"));
        n.queue(unlocked("second"));
        assert_eq!(n.saying(), Some(&unlocked("first")));
        assert!(n.at().is_some());
        n.say(What::Picked);
        assert_eq!(n.saying(), Some(&What::Picked));
        let over = |n: &mut Notify| {
            n.now.as_mut().unwrap().1 = Some(Instant::now() - std::time::Duration::from_secs_f32(TAKES + 0.1));
            assert_eq!(n.at(), None);
        };
        over(&mut n);
        assert_eq!(n.saying(), Some(&unlocked("first")), "said again, whole");
        assert!(n.now.as_ref().unwrap().1.is_none(), "its clock not started");
        over(&mut n);
        assert_eq!(n.saying(), Some(&unlocked("second")));
        over(&mut n);
        assert_eq!(n.saying(), None);
    }

    #[test]
    fn an_achievement_is_gold_with_its_coin_and_its_words() {
        let size = (640, 480);
        let picture = drawn(unlocked("Taskbar Violence"), size, 2.0);
        // Gold, not the mark's orange.
        let gold = |p: &&u32| (*p >> 16 & 0xFF) > 0xD0 && (0xB0..0xF0).contains(&(*p >> 8 & 0xFF)) && (*p & 0xFF) < 0x90;
        assert!(picture.iter().filter(gold).count() > 200, "a gold coin and rim");
        assert!(!has_mark(&picture), "the mark's in the coin, not on its orange square");
        assert!(drawn(What::Played, size, 2.0).iter().filter(gold).count() < 20, "ATTRACT's news is green");
        let mut n = Notify::default();
        n.queue(unlocked("Taskbar Violence"));
        n.over(&mut vec![GREY; size.0 * size.1], size, 2.0);
        assert!(n.letters.iter().any(|l| l.heading.is_some() && l.line.is_some()), "lettered");
        // And on a stamp: the slab and the coin.
        let mut stamp = vec![0u8; 64 * 48 * 4];
        n.over_bytes(&mut stamp, (64, 48), 2.0);
        assert!(stamp.chunks(4).any(|p| p[2] > 0xD0 && (0xB0..0xF0).contains(&p[1]) && p[0] < 0x90));
    }

    #[test]
    fn what_the_daemon_says_of_one_is_read() {
        assert_eq!(achievement("achievement\t3\t25\tTaskbar Violence"), Some((3, unlocked("Taskbar Violence"))));
        assert_eq!(achievement("achievement\t3\t25\tA name\u{7}that rings"), None, "no control characters");
        assert_eq!(achievement("achievement\t3\tlots\tX"), None);
        assert_eq!(achievement("achievement\t3\t25\t"), None);
        assert_eq!(achievement("game\trock"), None);
    }
}
