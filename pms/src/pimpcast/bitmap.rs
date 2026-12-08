//! The pop-out's two fonts of dots, for the PC inside the box: the console's (vga.rs), as a VGA card's text mode had them, and
//! the xterms' (fixed.rs), as X's "fixed" had them. Every letter fills a cell, gap and all, and is drawn a dot to a pixel, never
//! smoothed: they're what the box's screen showed.
//!
//! Each is drawn as art in its file, a band of letters side by side: a line naming the letters, each over its cell's width and a
//! space, then the cell's rows, `#` a dot.

use std::collections::HashMap;

use super::pic::{Pic, Rgb};

pub(super) struct Bitmap {
    pub w: usize,
    pub h: usize,
    /// Each letter's rows, its leftmost dot the highest bit of `w`.
    glyphs: HashMap<char, Vec<u16>>,
}

impl Bitmap {
    /// The letters drawn in `art`, cells `w` by `h`.
    pub fn parse(art: &str, w: usize, h: usize) -> Bitmap {
        let lines: Vec<&str> = art.lines().filter(|l| !l.trim().is_empty()).collect();
        let mut glyphs = HashMap::new();
        for band in lines.chunks(h + 1) {
            let (head, rows) = (band[0], &band[1..]);
            let names: Vec<char> = head.chars().collect();
            for (i, c) in names.iter().enumerate().filter(|(i, _)| i % (w + 1) == 0).map(|(i, c)| (i / (w + 1), *c)) {
                let bits = rows
                    .iter()
                    .map(|row| row.get(i * (w + 1)..i * (w + 1) + w).unwrap_or("").bytes().fold(0u16, |acc, b| (acc << 1) | u16::from(b == b'#')))
                    .collect();
                glyphs.insert(c, bits);
            }
        }
        Bitmap { w, h, glyphs }
    }

    /// The rows of `c`'s letter: a question mark's for what there's none of, and none for a space.
    pub fn rows(&self, c: char) -> Option<&[u16]> {
        if c == ' ' {
            return None;
        }
        self.glyphs.get(&c).or_else(|| self.glyphs.get(&'?')).map(Vec::as_slice)
    }

    /// Whether there's a letter for `c`.
    #[cfg(test)]
    pub fn has(&self, c: char) -> bool {
        c == ' ' || self.glyphs.contains_key(&c)
    }

    /// `c`'s dots, in `color`, in the cell with its corner at (`x`, `y`): what's between them is left as it is.
    pub fn letter(&self, p: &mut Pic, c: char, x: i32, y: i32, color: Rgb) {
        let Some(rows) = self.rows(c) else { return };
        for (ry, bits) in rows.iter().enumerate() {
            if *bits == 0 {
                continue;
            }
            for rx in 0..self.w {
                if bits >> (self.w - 1 - rx) & 1 != 0 {
                    p.set(x + rx as i32, y + ry as i32, color);
                }
            }
        }
    }

    /// `text`, a cell a letter, from (`x`, `y`); in bold, struck twice a pixel apart, as X made a bold of a font that had none.
    pub fn text(&self, p: &mut Pic, text: &str, x: i32, y: i32, color: Rgb, bold: bool) {
        for (i, c) in text.chars().enumerate() {
            let at = x + (i * self.w) as i32;
            self.letter(p, c, at, y, color);
            if bold {
                self.letter(p, c, at + 1, y, color);
            }
        }
    }
}
