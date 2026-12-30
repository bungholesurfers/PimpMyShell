//! What channel 1's crowd has on once the Tour Shirts are sold (channel 37's): who's playing on the front, and on the back when they've all
//! played, and where. Everybody has the new one by the time the first video's on; but for one, who's in the last act's.

use std::rc::Rc;

use pms_draw::solid::{Rgb, Sheet};

use crate::feed::motion::Stage;
use crate::feed::motion::letters::{Set, Word};
use crate::feed::motion::ink::Path;
use crate::feed::shape::Map;
use crate::lang::shop as t;
use crate::mice::print;

use super::Date;
use super::live::Dressed;
use super::look::{LOUD, cast_for, fitted, wrapped};

const PRINT: Rgb = [240, 236, 220];
const RED: Rgb = [226, 40, 60];
/// How many dates go on a back: the last of them.
const DATES: usize = 6;

/// The shirts there are: this act's, and the last one's.
#[derive(Default)]
pub(super) struct Merch {
    act: String,
    /// How many dates there'd been when this one was printed.
    dates: u32,
    /// Each's front and back.
    prints: [Option<[Stage; 2]>; print::SHIRTS],
}

impl Merch {
    /// `act` is on, and `dates` have been played, in all: what's to be worn, if that's another than it was. `tour`: who, the last of them last.
    pub fn plays(&mut self, act: &str, dates: u32, tour: impl FnOnce() -> Vec<Date>) -> Option<Dressed> {
        if act.trim().is_empty() || (self.act == act && self.dates == dates) {
            return None;
        }
        let was = self.prints[0].replace([front(act), back(&tour())]);
        if self.act != act {
            self.prints[1] = was;
        }
        (self.act, self.dates) = (act.to_string(), dates);
        Some(Dressed::new(Rc::new(sheet(&self.prints)), self.prints[1].is_some()))
    }
}

/// A picture to print: as wide for its height as it is on a shirt.
fn cloth() -> Stage {
    let (w, h) = print::SIZES[0];
    let mut s = Stage::new(w * 2, h * 2);
    s.ground(print::CLOTH);
    s
}

/// `word` with its middle at `x`, its foot at `y` and its capitals `cap` tall.
fn say(s: &mut Stage, word: &Word, (x, y): (f32, f32), cap: f32, c: Rgb) {
    s.say(word, (x, y - cap), cap, Set::Middle, c);
}

/// The front: who it is, as big as goes on, in as few lines as that takes.
fn front(act: &str) -> Stage {
    let mut s = cloth();
    let (wide, act) = (s.wide(), act.to_uppercase());
    let cast = cast_for(&act, &LOUD);
    let room = wide * 0.90;
    // The more lines there are, the smaller; the fewer, the wider: whichever comes out biggest.
    let (lines, cap) = (1..=4).map(|n| {
        let cap = (300.0 / (n as f32 * 1.22)).min(150.0);
        let lines = wrapped(cast, &act, room / cap, 0.02);
        let cap = lines.iter().map(|l| room / l.wide.max(0.1)).fold(300.0 / (lines.len() as f32 * 1.22), f32::min).min(150.0);
        (lines, cap)
    }).max_by(|a, b| a.1.total_cmp(&b.1)).unwrap_or_default();
    let tall = lines.len() as f32 * cap * 1.22 - cap * 0.22;
    for (i, l) in lines.iter().enumerate() {
        say(&mut s, l, (wide / 2.0, 240.0 - tall / 2.0 + cap + i as f32 * cap * 1.22), cap, PRINT);
    }
    for y in [240.0 - tall / 2.0 - 44.0, 240.0 + tall / 2.0 + 30.0] {
        s.fill(&Path::rect(wide * 0.08, y, wide * 0.84, 14.0), &Map::ID, RED);
    }
    s
}

/// The back: every date there's been, each when it was. They're all at the same place.
fn back(tour: &[Date]) -> Stage {
    let mut s = cloth();
    let wide = s.wide();
    let (head, cap) = fitted(&LOUD, t::ON_TOUR.t(), 86.0, 40.0, wide * 0.84, 0.06);
    say(&mut s, &head, (wide / 2.0, 108.0), cap, RED);
    let n = tour.len().clamp(1, DATES) as f32;
    let step = (330.0 / n).min(92.0);
    for (i, date) in tour.iter().rev().take(DATES).enumerate() {
        let line = format!("{:02}:{:02}  {}", date.at / 60, date.at % 60, t::THIS_PC.t());
        let (line, cap) = fitted(&LOUD, &line, step * 0.70, 20.0, wide * 0.84, 0.03);
        say(&mut s, &line, (wide / 2.0, 138.0 + step * (i as f32 + 0.80)), cap, PRINT);
    }
    s
}

/// The sheet with `prints` on it, each at every size there's a place for.
fn sheet(prints: &[Option<[Stage; 2]>; print::SHIRTS]) -> Sheet {
    let mut px = vec![print::CLOTH; print::WIDE * print::TALL];
    for (n, both) in prints.iter().enumerate() {
        for (k, s) in both.iter().flatten().enumerate() {
            let from = s.pixels().as_chunks::<4>().0;
            for size in 0..print::SIZES.len() {
                let [x, y, w, h] = print::place(n, k == 1, size);
                for v in 0..h {
                    for u in 0..w {
                        // What's under it, evened out.
                        let (x0, x1, y0, y1) = (u * s.w / w, (u + 1) * s.w / w, v * s.h / h, (v + 1) * s.h / h);
                        let mut sum = [0u32; 3];
                        for row in y0..y1 {
                            for p in &from[row * s.w + x0..row * s.w + x1] {
                                (0..3).for_each(|i| sum[i] += u32::from(p[2 - i]));
                            }
                        }
                        let all = ((x1 - x0) * (y1 - y0)).max(1) as u32;
                        px[(y + v) * print::WIDE + x + u] = sum.map(|c| (c / all) as u8);
                    }
                }
            }
        }
    }
    let (w, h) = (print::WIDE, print::TALL);
    super::live::sheet(w, h, px)
}
