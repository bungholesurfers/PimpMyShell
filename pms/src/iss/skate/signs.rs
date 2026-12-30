//! Words on things in the park, cut out of flat stock as a sign painter would: faces of one color, so that they need no texture and no twin
//! on the graphics card. Each word's cut once, and kept.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use super::park::quad;
use crate::feed::fonts::{Cast, Cut, NORMAL};
use crate::feed::pic::Pic;
use crate::feed::sans::Face;
use pms_draw::solid::{Mesh, Rgb};

static HEAVY: Cast = Cast { role: "the park's signs", cuts: &[Cut::new("Arial", 700, NORMAL), Cut::new("Segoe UI", 700, NORMAL)], track: 0.0 };

/// How many rows of the picture they're cut from a capital is.
const CAP: f32 = 22.0;

/// A word: how wide it is and what it's cut into, each from its left, its foot, to its right, its top; a capital's one tall.
struct Word {
    wide: f32,
    parts: Vec<[f32; 4]>,
}

fn cut(text: &str) -> Word {
    let face = Face::new(CAP, CAP * 0.2).cast(&HEAVY).cased();
    let wide = face.width(text) + 4;
    // What hangs under the line, too.
    let (w, h, top) = (wide, CAP as usize + 16, 6);
    let mut p = Pic { w, h, px: vec![0; w * h * 4] };
    face.draw(&mut p, text, 2, top, [255, 255, 255]);
    let on = |x: usize, y: usize| p.px[(y * w + x) * 4 + 1] > 120;
    // Runs along each row, those under one another that match being one piece.
    let mut parts: Vec<[usize; 4]> = Vec::new();
    let mut open: Vec<[usize; 4]> = Vec::new();
    for y in 0..h {
        let mut runs = Vec::new();
        let mut x = 0;
        while x < w {
            if !on(x, y) {
                x += 1;
                continue;
            }
            let from = x;
            while x < w && on(x, y) {
                x += 1;
            }
            let above = open.iter().find(|r| (r[0], r[2]) == (from, x)).map_or(y, |r| r[1]);
            runs.push([from, above, x, y + 1]);
        }
        parts.extend(open.iter().filter(|r| !runs.iter().any(|n| (n[0], n[1], n[2]) == (r[0], r[1], r[2]))));
        open = runs;
    }
    parts.extend(open);
    let foot = top as f32 + CAP;
    let parts = parts.into_iter().map(|[x0, y0, x1, y1]| [(x0 as f32 - 2.0) / CAP, (foot - y1 as f32) / CAP, (x1 as f32 - 2.0) / CAP, (foot - y0 as f32) / CAP]).collect();
    Word { wide: (wide - 4) as f32 / CAP, parts }
}

fn word(text: &str) -> Arc<Word> {
    static CUTS: Mutex<Option<HashMap<String, Arc<Word>>>> = Mutex::new(None);
    let mut kept = CUTS.lock().unwrap_or_else(PoisonError::into_inner);
    let all = kept.get_or_insert_default();
    // The crowd's shirts have who's playing on them, and at what time of day others did: there are always more of those.
    if all.len() >= 200 && !all.contains_key(text) {
        all.clear();
    }
    all.entry(text.to_string()).or_insert_with(|| Arc::new(cut(text))).clone()
}

/// `text` on something that faces -z at `z`, its capitals `tall`, about `mid` with its foot at `foot`, no wider than `most`.
pub(crate) fn letters(text: &str, [mid, foot]: [f32; 2], tall: f32, most: f32, z: f32, c: Rgb, out: &mut Mesh) {
    let word = word(text);
    let k = tall.min(most / word.wide.max(0.01));
    let x = |v: f32| mid + (v - word.wide / 2.0) * k;
    let y = |v: f32| foot + (tall - k) / 2.0 + v * k;
    out.extend(word.parts.iter().map(|&[l, b, r, t]| quad([[x(l), y(b), z], [x(r), y(b), z], [x(r), y(t), z], [x(l), y(t), z]], [0.0, 0.0, -1.0], c)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_is_cut_into_as_much_as_it_covers() {
        let w = cut("LIL");
        let area: f32 = w.parts.iter().map(|[l, b, r, t]| (r - l) * (t - b)).sum();
        assert!((0.3..0.9).contains(&(area / w.wide)), "{area} of {}", w.wide);
        assert!(w.parts.len() < 14, "upright strokes are a piece each, or nearly: {}", w.parts.len());
        assert!(w.parts.iter().all(|[l, b, r, t]| r > l && t > b && *b > -0.4 && *t < 1.2));
    }
}
