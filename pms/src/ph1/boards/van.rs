//! Pack The Van: a board that's a game. There's a van, seen from above with its roof off, a band's gear to go in it, and one place left over.
//!
//! The rules of it are the machine's:
//!
//! - 160 dots by 120, each of them four pixels, and nothing's ever between two dots: what moves does it by whole ones, and what turns is another
//!   drawing;
//! - one card of colors (`CARD`), in rows from dark to light. Light's a step along a row and shade's a step back, never a mix and never dots of
//!   both;
//! - everything in it is drawn by hand, a letter a dot;
//! - whoever's playing is good at it. They only ever stop to think once.
//!
//! A set has 64 dots by 48, and drawings of its own for them.

use std::collections::HashMap;

use super::super::show::{Board, Today, UP};
use super::super::live::Camera;
use crate::feed::fonts::{Cast, Cut, NORMAL};
use crate::feed::motion::Stage;
use crate::feed::motion::ease::{chance, lerp, smooth, span, wiggle};
use crate::feed::motion::ink::{Path, put};
use crate::feed::motion::letters::word;
use crate::feed::pic::{Rect, Rgb, mix};
use crate::feed::safe;
use crate::feed::sans::fold;
use crate::lang::ph1 as t;

// --- The card -------------------------------------------------------------------------------------------------------------------------------

/// Every color there is, by the letter it has in the drawings. What's under another in a row is a step lighter.
const CARD: &[(u8, Rgb)] = &[
    (b'.', [0, 0, 0]),
    (b'#', [0x0d, 0x0c, 0x1c]),
    // The ground, from out of the lamp's light to right under it; and the paint on it.
    (b'0', [0x11, 0x12, 0x2a]),
    (b'1', [0x1a, 0x1c, 0x3a]),
    (b'2', [0x26, 0x26, 0x4a]),
    (b'3', [0x36, 0x32, 0x58]),
    (b'4', [0x4c, 0x42, 0x64]),
    (b'5', [0x68, 0x56, 0x6c]),
    (b'6', [0x86, 0x6e, 0x74]),
    (b'7', [0xa6, 0x8a, 0x7a]),
    (b'a', [0x26, 0x28, 0x4c]),
    (b'b', [0x34, 0x36, 0x5e]),
    (b'c', [0x4a, 0x48, 0x74]),
    (b'd', [0x6a, 0x62, 0x8a]),
    (b'e', [0x92, 0x84, 0x9c]),
    (b'f', [0xbc, 0xaa, 0xaa]),
    (b'g', [0xe0, 0xce, 0xb4]),
    (b'h', [0xfc, 0xee, 0xc8]),
    // The van's floor.
    (b'(', [0x16, 0x13, 0x2a]),
    (b')', [0x22, 0x1c, 0x3a]),
    (b'=', [0x34, 0x2a, 0x50]),
    // The van.
    (b'i', [0x6a, 0x62, 0x80]),
    (b'j', [0xa2, 0x98, 0xa6]),
    (b'k', [0xca, 0xc2, 0xbc]),
    (b'l', [0xe8, 0xe4, 0xd0]),
    (b'm', [0xff, 0xfc, 0xec]),
    // Black things, and bright metal.
    (b'A', [0x14, 0x14, 0x20]),
    (b'B', [0x26, 0x26, 0x32]),
    (b'C', [0x3a, 0x3a, 0x44]),
    (b'D', [0x5a, 0x5a, 0x68]),
    (b'E', [0x86, 0x86, 0x94]),
    (b'F', [0xb6, 0xbc, 0xcc]),
    (b'G', [0xe6, 0xec, 0xf4]),
    // Red, and what's lit of it.
    (b'Q', [0x66, 0x16, 0x34]),
    (b'R', [0x9e, 0x20, 0x3a]),
    (b'S', [0xd8, 0x34, 0x3c]),
    (b'T', [0xf6, 0x6c, 0x52]),
    (b'U', [0xff, 0xb0, 0x88]),
    (b'&', [0xf2, 0x62, 0x18]),
    // The lamp.
    (b'w', [0x9c, 0x4a, 0x1e]),
    (b'x', [0xd6, 0x84, 0x22]),
    (b'y', [0xf2, 0xb6, 0x32]),
    (b'z', [0xff, 0xe0, 0x7a]),
    (b'Z', [0xff, 0xf6, 0xc4]),
    // Leather and wood.
    (b'n', [0x38, 0x1c, 0x28]),
    (b'o', [0x5c, 0x32, 0x2a]),
    (b'p', [0x8a, 0x52, 0x30]),
    (b'q', [0xb8, 0x7a, 0x42]),
    (b'r', [0xe0, 0xa8, 0x64]),
    // Teal, blue, violet, green.
    (b'H', [0x0c, 0x38, 0x48]),
    (b'I', [0x10, 0x68, 0x68]),
    (b'J', [0x10, 0x92, 0x80]),
    (b'K', [0x42, 0xc8, 0x9c]),
    (b'L', [0xaa, 0xf0, 0xc4]),
    (b'M', [0x1c, 0x24, 0x62]),
    (b'N', [0x24, 0x54, 0xb2]),
    (b'O', [0x48, 0x92, 0xe4]),
    (b'P', [0xa4, 0xdc, 0xfa]),
    (b'W', [0x5e, 0x30, 0x92]),
    (b'X', [0x98, 0x62, 0xcc]),
    (b'8', [0x3a, 0x6c, 0x30]),
    (b'9', [0x78, 0xb4, 0x36]),
    (b'+', [0xbc, 0xe6, 0x68]),
    // Skin.
    (b's', [0xa4, 0x56, 0x4a]),
    (b't', [0xdc, 0x8e, 0x66]),
    (b'u', [0xf8, 0xc0, 0x92]),
    // The drummer's own, which are others of these: hair, a shirt, skin, shorts.
    (b'{', [0; 3]),
    (b'|', [0; 3]),
    (b'}', [0; 3]),
    (b'<', [0; 3]),
    (b'~', [0; 3]),
    (b'>', [0; 3]),
    (b'[', [0; 3]),
    (b']', [0; 3]),
    (b'_', [0; 3]),
    (b'-', [0; 3]),
    (b',', [0; 3]),
];

/// The color that has this letter.
const fn c(letter: u8) -> u8 {
    let mut i = 0;
    while i < CARD.len() {
        if CARD[i].0 == letter {
            return i as u8;
        }
        i += 1;
    }
    1
}

const NONE: u8 = 0;
const INK: u8 = c(b'#');
const TAR: u8 = c(b'0');
const PAINT: u8 = c(b'a');
const FLOOR: u8 = c(b'(');
/// The channel's seven dyes, as near as the card has them.
const DYES: [u8; 7] = [c(b'S'), c(b'&'), c(b'y'), c(b'9'), c(b'J'), c(b'N'), c(b'W')];

/// Who drums tonight: what of the card their hair is, their shirt, their skin and their shorts.
const DRUMMERS: [&[u8; 11]; 4] = [b"w&y89+stuMN", b"MWXwyzstuno", b"ABDjlmopqMN", b"HJKQSTstuBC"];

/// `color`, `by` steps further into the light or out of it, if it's the ground, or paint on it, or the van's floor.
fn lift(color: u8, by: i32) -> u8 {
    for (from, long) in [(TAR, 8), (PAINT, 8), (FLOOR, 3)] {
        if (from..from + long).contains(&color) {
            return (i32::from(color) + by).clamp(i32::from(from), i32::from(from + long) - 1) as u8;
        }
    }
    color
}

// --- Dots -----------------------------------------------------------------------------------------------------------------------------------

/// A drawing: a color a dot, or nothing.
#[derive(Clone, Default)]
struct Sprite {
    w: i32,
    h: i32,
    px: Vec<u8>,
}

impl Sprite {
    fn new(w: i32, h: i32, of: impl Fn(i32, i32) -> u8) -> Sprite {
        Sprite { w, h, px: (0..w * h).map(|i| of(i % w, i / w)).collect() }
    }

    /// From a letter a dot.
    fn drawn(rows: &[&str]) -> Sprite {
        let w = rows.iter().map(|r| r.len()).max().unwrap_or(0) as i32;
        Sprite::new(w, rows.len() as i32, |x, y| rows.get(y as usize).and_then(|r| r.as_bytes().get(x as usize)).map_or(NONE, |l| if *l == b'.' || *l == b' ' { NONE } else { c(*l) }))
    }

    /// The left half of one that's the same on both sides.
    fn halved(rows: &[&str]) -> Sprite {
        let half = Sprite::drawn(rows);
        Sprite::new(half.w * 2, half.h, |x, y| half.at(if x < half.w { x } else { half.w * 2 - 1 - x }, y))
    }

    fn at(&self, x: i32, y: i32) -> u8 {
        if x < 0 || y < 0 || x >= self.w || y >= self.h { NONE } else { self.px.get((y * self.w + x) as usize).copied().unwrap_or(NONE) }
    }

    fn put(&mut self, x: i32, y: i32, color: u8) {
        if x >= 0 && y >= 0 && x < self.w && y < self.h && let Some(p) = self.px.get_mut((y * self.w + x) as usize) {
            *p = color;
        }
    }

    /// `other` laid on it.
    fn lay(&mut self, other: &Sprite, x: i32, y: i32) {
        for v in 0..other.h {
            for u in 0..other.w {
                let color = other.at(u, v);
                if color != NONE {
                    self.put(x + u, y + v, color);
                }
            }
        }
    }

    /// So many quarter turns, clockwise.
    fn turned(&self, quarters: i32) -> Sprite {
        match quarters.rem_euclid(4) {
            0 => self.clone(),
            1 => Sprite::new(self.h, self.w, |x, y| self.at(y, self.h - 1 - x)),
            2 => Sprite::new(self.w, self.h, |x, y| self.at(self.w - 1 - x, self.h - 1 - y)),
            _ => Sprite::new(self.h, self.w, |x, y| self.at(self.w - 1 - y, x)),
        }
    }

    /// The drummer's own colors put in.
    fn worn(mut self, who: &[u8; 11]) -> Sprite {
        let first = c(b'{');
        for p in &mut self.px {
            if *p >= first {
                *p = who.get(usize::from(*p - first)).map_or(INK, |l| c(*l));
            }
        }
        self
    }
}

/// The picture: dots, counted from the corner of the 160 by 120 that everything's drawn in, wherever that is on the screen.
#[derive(Default)]
struct Dots {
    w: i32,
    h: i32,
    from: (i32, i32),
    px: Vec<u8>,
}

impl Dots {
    fn at(&mut self, x: i32, y: i32) -> Option<&mut u8> {
        let (x, y) = (x + self.from.0, y + self.from.1);
        if x < 0 || y < 0 || x >= self.w || y >= self.h { None } else { self.px.get_mut((y * self.w + x) as usize) }
    }

    fn put(&mut self, x: i32, y: i32, color: u8) {
        if let Some(p) = self.at(x, y) {
            *p = color;
        }
    }

    fn block(&mut self, [x, y, w, h]: [i32; 4], color: u8) {
        for v in y..y + h {
            for u in x..x + w {
                self.put(u, v, color);
            }
        }
    }

    /// A box with an edge.
    fn edged(&mut self, [x, y, w, h]: [i32; 4], color: u8) {
        self.block([x, y, w, h], INK);
        self.block([x + 1, y + 1, w - 2, h - 2], color);
    }

    fn lift(&mut self, x: i32, y: i32, by: i32) {
        if let Some(p) = self.at(x, y) {
            *p = lift(*p, by);
        }
    }

    fn lay(&mut self, s: &Sprite, x: i32, y: i32) {
        self.laid(s, x, y, |color| color);
    }

    fn laid(&mut self, s: &Sprite, x: i32, y: i32, of: impl Fn(u8) -> u8) {
        for v in 0..s.h {
            for u in 0..s.w {
                let color = s.at(u, v);
                if color != NONE {
                    self.put(x + u, y + v, of(color));
                }
            }
        }
    }

    /// The shade of it.
    fn shade(&mut self, s: &Sprite, x: i32, y: i32, by: i32) {
        for v in 0..s.h {
            for u in 0..s.w {
                if s.at(u, v) != NONE {
                    self.lift(x + u, y + v, -by);
                }
            }
        }
    }
}

/// The dots whose middles are inside `path`.
fn inside(path: &Path, w: i32, h: i32) -> Sprite {
    let mut out = Sprite::new(w, h, |_, _| NONE);
    let mut crossed: Vec<(f32, i32)> = Vec::new();
    for y in 0..h {
        let v = y as f32 + 0.5;
        crossed.clear();
        for run in &path.runs {
            for (i, a) in run.iter().enumerate() {
                let b = run[(i + 1) % run.len()];
                if (a.1 <= v) != (b.1 <= v) {
                    crossed.push((a.0 + (v - a.1) / (b.1 - a.1) * (b.0 - a.0), if a.1 < b.1 { 1 } else { -1 }));
                }
            }
        }
        crossed.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut round = 0;
        for two in crossed.windows(2) {
            round += two[0].1;
            if round != 0 {
                for x in ((two[0].0 - 0.5).ceil() as i32).max(0)..((two[1].0 - 0.5).ceil() as i32).min(w) {
                    out.put(x, y, INK);
                }
            }
        }
    }
    out
}

// --- The gear -------------------------------------------------------------------------------------------------------------------------------

/// A speaker, looked into.
const SPEAKER: [&str; 14] = [
    ".....####.....",
    "...##CCCC##...",
    "..#CBBBBBBC#..",
    ".#CBBAAAABBD#.",
    ".#BBAAAAAABD#.",
    "#CBAAACCAAABD#",
    "#CBAACGECAABD#",
    "#CBAACECDAABD#",
    "#CBAAACDAAABD#",
    ".#BBAAAAAABD#.",
    ".#CBBAAAABBD#.",
    "..#CBBBBBBD#..",
    "...##DDDD##...",
    ".....####.....",
];

const BASS_AMP: [&str; 24] = [
    "########################",
    "#GFEEEEEEEEEEEEEEEEEEFE#",
    "#FDCCCCCCCCCCCCCCCCCCDD#",
    "#ECGGGGGGGGGGGGGGGGGGCB#",
    "#ECGCAGCAGCAGCAGGGTTGCB#",
    "#ECFAAFAAFAAFAAFFFSRFCB#",
    "#ECEEEEEEEEEEEEEEEEEECB#",
    "#EC##################CB#",
    "#ECEEEEEEEEEEEEEEEEEDCB#",
    "#ECEEEEEEEEEEEEEEEEEDCB#",
    "#ECEEEEEEEEEEEEEEEEEDCB#",
    "#ECEEEEEEEEEEEEEEEEEDCB#",
    "#ECEEEEEEEEEEEEEEEEEDCB#",
    "#ECEEEEEEEEEEEEEEEEEDCB#",
    "#ECEEEEEEEEEEEEEEEEEDCB#",
    "#ECEEEEEEEEEEEEEEEEEDCB#",
    "#ECEEEEEEEEEEEEEEEEEDCB#",
    "#ECEEEEEEEEEEEEEEEEEDCB#",
    "#ECEEEEEEEEEEEEEEEEEDCB#",
    "#ECEEEEEEEEEEEEEEEEEDCB#",
    "#ECEEEEEEEEEEEEEEEEEDCB#",
    "#ECDDDDDDDDDDDDDDDDDDCB#",
    "#EDBBBBBBBBBBBBBBBBBBDD#",
    "########################",
];

const GUITAR_AMP: [&str; 24] = [
    "################",
    "#LKKKKKKKKKKKKJ#",
    "#KJJJJJJJJJJJJI#",
    "#KGGGGGGGGGGGGI#",
    "#KGAGAGAGAGGTGI#",
    "#KFFFFFFFFFFFFI#",
    "#JIIIIIIIIIIIIH#",
    "################",
    "#LKKKKKKKKKKKKJ#",
    "#KyyyyyyyyyyyyI#",
    "#KymmllllllllyI#",
    "#KymlljjjjllkyI#",
    "#KylljkkkkjlkyI#",
    "#KyljkkkkkkjkyI#",
    "#KyljkkjikkjkyI#",
    "#KyljkkiikkjkyI#",
    "#KyljkkkkkkjkyI#",
    "#KylljkkkkjlkyI#",
    "#KyllljjjjllkyI#",
    "#KylkkkkkkkkkyI#",
    "#KyyyyyyyyyyyyI#",
    "#JIIIIIIIIIIIIH#",
    "#JIIIIIIIIIIIIH#",
    "################",
];

/// A microphone on its stand, and its cable hung on that.
const MIC_STAND: [&str; 24] = [
    "..####..",
    ".#GFFE#.",
    "#GFEFED#",
    "#FEFEDE#",
    "#EFEDED#",
    ".#EDED#.",
    ".#yzyx#.",
    "..#DB#..",
    "..#CB#..",
    "..#CB#..",
    "..####..",
    "..#GE#..",
    ".######.",
    "#POOONN#",
    "#O#GE#M#",
    "#N#GE#M#",
    "#N#GE#M#",
    "#N#GE#M#",
    "#NNNMMM#",
    ".######.",
    ".######.",
    "#GGFFFE#",
    "#EDDDDC#",
    "########",
];

/// A guitar, and one that's electric.
const GUITAR: [&str; 24] = [
    "..####..",
    ".G#po#G.",
    "..#po#..",
    ".G#po#G.",
    "..#po#..",
    "..#GF#..",
    "..#on#..",
    "..#EE#..",
    "..#on#..",
    "..#EE#..",
    "..#on#..",
    ".##EE##.",
    "#rqonqp#",
    "#rqEEqp#",
    "#rq##qp#",
    ".#q##p#.",
    ".#rqqp#.",
    "#rqqqqp#",
    "#rqooqp#",
    "#rqGGqp#",
    "#qqqqpo#",
    "#qqqppo#",
    ".#pppo#.",
    "..####..",
];
const ELECTRIC: [&str; 24] = [
    "..####..",
    "..#XWW#.",
    ".G#XWW#.",
    "..#XW#..",
    ".G#XW#..",
    "..#GF#..",
    "..#on#..",
    "..#EE#..",
    "..#on#..",
    "..#EE#..",
    "##.on.##",
    "#X#EE#W#",
    "#XXonWW#",
    "#XXEEWW#",
    ".#XonWW#",
    ".#mABkW#",
    "#XmmmkW#",
    "#XmABkW#",
    "#XWmkWW#",
    "#XWGFWy#",
    "#XWWWWM#",
    "#WWWWMM#",
    ".#WWMM#.",
    "..####..",
];

/// The drummer, arms at his sides and a stick in each hand. His hair's in his eyes, as long as he's the right way up.
const DRUMMER: [&str; 32] = [
    "..####..",
    ".#|}}|#.",
    "#|}||||#",
    "#|||||{#",
    "#||{||{#",
    "#|{||{|#",
    "#_{_{_]#",
    "#__[__]#",
    "#__##]]#",
    ".##]]##.",
    "#>~~~~<#",
    "#>~>~~<#",
    "#~~SS~<#",
    "#<~SS~<#",
    "#_~~~<]#",
    "#_~~~<]#",
    "#_~~~<]#",
    "#]<<<<[#",
    "#_,,,-]#",
    "#_,,,-]#",
    "#],,--[#",
    "#r,-,-r#",
    "#r,-,-q#",
    "#q_]_]q#",
    "#q_]_]q#",
    "#q_]_]q#",
    "#qGFGFq#",
    "#rGFGFr#",
    "##GFGF##",
    "#TS##TS#",
    "#SR##SR#",
    "#GG##GG#",
];

/// His head once his hair's hanging off the other end of it.
const HEAD_DOWN: [&str; 9] = [
    "#|#|#{#|",
    "#|{||{|#",
    "#||{||{#",
    "#|{__{|#",
    "#____]]#",
    "#*#_*#]#",
    "#____]]#",
    "#__[__]#",
    "#__##]]#",
];

/// Half of his face, closer to; and of the hair that's over it.
const FACE: [&str; 24] = [
    "....................",
    "............########",
    "..........##||||||||",
    ".........#||||||||||",
    "........#||{________",
    "........#|{_________",
    "........#|{_________",
    "........#{__________",
    "........#{__________",
    "......###___________",
    ".....#_]#___________",
    ".....#_]#___________",
    ".....#]]#__________]",
    "......#]#__________]",
    ".......##]________]]",
    "........#]________]_",
    "........#]________][",
    ".........#_________[",
    ".........#]_________",
    "..........#]__######",
    "...........#]_____[[",
    ".....########]]]]]]]",
    "..###<~~>>>>#[[[[[[[",
    "##<~~~~~~>>>>#[[[[[[",
];
const FRINGE: [&str; 15] = [
    "............########",
    ".........###|||||}}}",
    ".......##|||||}}}}||",
    "......#||||||}}|||||",
    ".....#|||||}}|||||||",
    ".....#||||||||||||||",
    "....#|||{||||||||{||",
    "....#|||{||||{|||{||",
    "....#||{|||||{||||{|",
    "....#||{|||{|||{||{|",
    ".....#|{||{|||{|||{|",
    ".....#{{||{|{|{||{||",
    "......#{{|#{|#{|{#{|",
    ".......#{|#.{|#.|#.{",
    "........#{#..{#..#..",
];
const HANGING: [&str; 5] = [
    ".....#|#.#||#.#|{#||",
    "......#||#||{#||{|||",
    ".......#||{||{||{|||",
    "........#||{||{|||{|",
    "........#||{__{_____",
];

/// Eleven white keys and the black ones between them.
fn keyboard() -> Sprite {
    const TOP: &str = "SCCCCEECEECEECCCCKKKKKKCCCyyCTTCOOCCCS";
    Sprite::new(40, 8, |x, y| {
        if x == 0 || x == 39 || y == 0 || y == 7 {
            return INK;
        }
        if y == 1 {
            return TOP.as_bytes().get(x as usize - 1).map_or(INK, |l| c(*l));
        }
        if !(3..=36).contains(&x) {
            return c(if x == 1 || x == 37 { b'S' } else { b'R' });
        }
        let (key, dot) = ((x - 3) / 3, (x - 3) % 3);
        // Between which two there's none: E and F, B and C.
        let black = |n: i32| ![0, 3, 7].contains(&(n.rem_euclid(7))) || n == 7;
        if y < 5 && ((dot == 0 && black(key)) || (dot == 1 && black(key))) {
            return c(if dot == 0 { b'A' } else { b'B' });
        }
        c(if dot == 0 { b'j' } else if y == 6 { b'k' } else { b'm' })
    })
}

/// A bass drum, from the front, with the channel's drop on it.
fn drum(wide: i32) -> Sprite {
    let middle = wide as f32 / 2.0;
    let k = wide as f32 / 24.0;
    let mut out = Sprite::new(wide, wide, |x, y| {
        let (dx, dy) = (x as f32 + 0.5 - middle, y as f32 + 0.5 - middle);
        let r = dx.hypot(dy) / k;
        let lit = (-dx - dy) / (r * k).max(0.1);
        let c8 = ((dy.atan2(dx) / std::f32::consts::FRAC_PI_4 + 8.5).rem_euclid(1.0) - 0.5).abs();
        match r {
            r if r > 12.0 => NONE,
            r if r > 11.0 => INK,
            r if r > 8.8 && c8 < 0.13 => c(if r > 10.0 { b'G' } else { b'E' }),
            r if r > 8.8 => c(if lit > 0.7 { b'T' } else if lit > -0.8 { b'S' } else { b'R' }),
            r if r > 7.9 => INK,
            r if r > 6.4 => c(if lit > 0.4 { b'm' } else if lit < -0.4 { b'j' } else { b'k' }),
            _ => c(b'l'),
        }
    });
    let drop = Sprite::drawn(if wide > 16 { &DROP } else { &DROP_SMALL });
    out.lay(&drop, (wide - drop.w) / 2, (wide - drop.h) / 2 - 1);
    out
}

/// The channel's drop, painted.
const DROP: [&str; 11] = [
    "...SS...",
    "...SS...",
    "..SSSS..",
    "..SSSS..",
    ".STSSSS.",
    ".TSSSSS.",
    "STSSSSSR",
    "SSSSSSSR",
    "SSSSSSRR",
    ".SSSRRR.",
    "..RRRR..",
];
const DROP_SMALL: [&str; 5] = [
    ".S..",
    ".SS.",
    "SSSS",
    "SSSS",
    ".SS.",
];

/// The driver's arm, out of the window.
const ARM: [&str; 8] = [
    "####.",
    "#ONN#",
    "#NMM#",
    "#uut#",
    "#uts#",
    "#uut#",
    "#u#t#",
    ".####",
];

/// A shape, colored by where in it each dot is.
fn dyed(shape: &Sprite, of: impl Fn(i32, i32) -> u8) -> Sprite {
    Sprite::new(shape.w, shape.h, |x, y| if shape.at(x, y) == NONE { NONE } else { of(x, y) })
}

// --- Letters --------------------------------------------------------------------------------------------------------------------------------

/// The big words, seven dots tall: all the letters on one sheet, with a bar between two.
const HEAVY_LETTERS: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789!?.,'-:&";
const HEAVY: [&str; 7] = [
    ".####.|#####.|.#####|#####.|######|######|.#####|##..##|##|...##|##..##|##...|##...##|##..##|.####.|#####.|.####.|#####.|.#####|######|##..##|##..##|##...##|##..##|##..##|######|.####.|.##|.####.|#####.|...##.|######|..###.|######|.####.|.####.|##|.####.|..|...|##|.....|..|.###..",
    "##..##|##..##|##....|##..##|##....|##....|##....|##..##|##|...##|##..##|##...|###.###|###.##|##..##|##..##|##..##|##..##|##....|..##..|##..##|##..##|##...##|##..##|##..##|....##|##..##|###|##..##|....##|..###.|##....|.##...|....##|##..##|##..##|##|##..##|..|...|##|.....|##|##.##.",
    "##..##|##..##|##....|##..##|##....|##....|##....|##..##|##|...##|##.##.|##...|#######|######|##..##|##..##|##..##|##..##|##....|..##..|##..##|##..##|##...##|.####.|##..##|...##.|##.###|.##|....##|....##|.#.##.|#####.|##....|...##.|##..##|##..##|##|....##|..|...|#.|.....|##|.###..",
    "######|#####.|##....|##..##|#####.|#####.|##.###|######|##|...##|####..|##...|##.#.##|##.###|##..##|##..##|##..##|##..##|.####.|..##..|##..##|##..##|##.#.##|..##..|.####.|..##..|###.##|.##|..###.|..###.|##.##.|....##|#####.|..##..|.####.|.#####|##|..###.|..|...|..|#####|..|.##...",
    "##..##|##..##|##....|##..##|##....|##....|##..##|##..##|##|...##|##.##.|##...|##...##|##..##|##..##|#####.|##..##|#####.|....##|..##..|##..##|.####.|#######|.####.|..##..|.##...|##..##|.##|.##...|....##|######|....##|##..##|..##..|##..##|....##|##|..##..|..|.##|..|.....|##|##.###",
    "##..##|##..##|##....|##..##|##....|##....|##..##|##..##|##|##.##|##..##|##...|##...##|##..##|##..##|##....|##.##.|##.##.|....##|..##..|##..##|.####.|###.###|##..##|..##..|##....|##..##|.##|##....|....##|...##.|##..##|##..##|..##..|##..##|...##.|..|......|##|.##|..|.....|##|##.##.",
    "##..##|#####.|.#####|#####.|######|##....|.#####|##..##|##|.###.|##..##|#####|##...##|##..##|.####.|##....|.###.#|##..##|#####.|..##..|.####.|..##..|##...##|##..##|..##..|######|.####.|.##|######|#####.|...##.|.####.|.####.|..##..|.####.|.###..|##|..##..|##|##.|..|.....|..|.###.#",
];
/// The small ones, on lines nine dots tall, the last two for what hangs under.
const SMALL_LETTERS: &str = "abcdefghijklmnopqrstuvwxyz";
const SMALL: [&str; 9] = [
    "....|#...|...|...#|....|..#|....|#...|#|.#|#...|#|.....|....|....|....|....|...|....|.#.|....|.....|.....|....|....|....",
    "....|#...|...|...#|....|.#.|....|#...|.|..|#...|#|.....|....|....|....|....|...|....|.#.|....|.....|.....|....|....|....",
    ".##.|###.|.##|.###|.##.|###|.###|###.|#|.#|#..#|#|####.|###.|.##.|###.|.###|#.#|.###|###|#..#|#...#|#.#.#|#..#|#..#|####",
    "...#|#..#|#..|#..#|#..#|.#.|#..#|#..#|#|.#|#.#.|#|#.#.#|#..#|#..#|#..#|#..#|##.|#...|.#.|#..#|#...#|#.#.#|#..#|#..#|...#",
    ".###|#..#|#..|#..#|####|.#.|#..#|#..#|#|.#|##..|#|#.#.#|#..#|#..#|#..#|#..#|#..|.##.|.#.|#..#|.#.#.|#.#.#|.##.|#..#|.##.",
    "#..#|#..#|#..|#..#|#...|.#.|#..#|#..#|#|.#|#.#.|#|#.#.#|#..#|#..#|#..#|#..#|#..|...#|.#.|#..#|.#.#.|#.#.#|#..#|#..#|#...",
    ".###|###.|.##|.###|.###|.#.|.###|#..#|#|.#|#..#|#|#.#.#|#..#|.##.|###.|.###|#..|###.|..#|.###|..#..|.#.#.|#..#|.###|####",
    "....|....|...|....|....|...|...#|....|.|.#|....|.|.....|....|....|#...|...#|...|....|...|....|.....|.....|....|...#|....",
    "....|....|...|....|....|...|.##.|....|.|#.|....|.|.....|....|....|#...|...#|...|....|...|....|.....|.....|....|.##.|....",
];
const CAPITALS_LETTERS: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789.,'\"!?-:;()&";
const CAPITALS: [&str; 9] = [
    ".##.|###.|.###|###.|####|####|.###|#..#|#|..#|#..#|#..|#...#|#..#|.##.|###.|.##.|###.|.###|#####|#..#|#...#|#...#|#..#|#...#|####|.##.|.#|.##.|###.|..#.|####|.##.|####|.##.|.##.|.|..|#|#.#|#|.##.|...|.|..|.#|#.|.#..",
    "#..#|#..#|#...|#..#|#...|#...|#...|#..#|#|..#|#..#|#..|##.##|##.#|#..#|#..#|#..#|#..#|#...|..#..|#..#|#...#|#...#|#..#|#...#|...#|#..#|##|#..#|...#|.##.|#...|#...|...#|#..#|#..#|.|..|#|#.#|#|#..#|...|.|..|#.|.#|#.#.",
    "#..#|#..#|#...|#..#|#...|#...|#...|#..#|#|..#|#.#.|#..|#.#.#|##.#|#..#|#..#|#..#|#..#|#...|..#..|#..#|#...#|#...#|.##.|.#.#.|..#.|#.##|.#|...#|...#|#.#.|###.|###.|..#.|#..#|#..#|.|..|.|...|#|...#|...|#|.#|#.|.#|#.#.",
    "####|###.|#...|#..#|###.|###.|#.##|####|#|..#|##..|#..|#.#.#|#.##|#..#|###.|#..#|###.|.##.|..#..|#..#|#...#|#.#.#|.##.|..#..|.#..|##.#|.#|..#.|.##.|#.#.|...#|#..#|..#.|.##.|.###|.|..|.|...|#|..#.|###|.|..|#.|.#|.#..",
    "#..#|#..#|#...|#..#|#...|#...|#..#|#..#|#|..#|#.#.|#..|#...#|#.##|#..#|#...|#..#|#.#.|...#|..#..|#..#|.#.#.|#.#.#|.##.|..#..|#...|#..#|.#|.#..|...#|####|...#|#..#|.#..|#..#|...#|.|..|.|...|#|..#.|...|.|..|#.|.#|#.##",
    "#..#|#..#|#...|#..#|#...|#...|#..#|#..#|#|#.#|#..#|#..|#...#|#..#|#..#|#...|#.#.|#..#|...#|..#..|#..#|.#.#.|##.##|#..#|..#..|#...|#..#|.#|#...|...#|..#.|#..#|#..#|.#..|#..#|...#|.|..|.|...|.|....|...|.|..|#.|.#|#.#.",
    "#..#|###.|.###|###.|####|#...|.###|#..#|#|.#.|#..#|###|#...#|#..#|.##.|#...|.#.#|#..#|###.|..#..|.##.|..#..|#...#|#..#|..#..|####|.##.|.#|####|###.|..#.|.##.|.##.|.#..|.##.|.##.|#|.#|.|...|#|..#.|...|#|.#|.#|#.|.#.#",
    "....|....|....|....|....|....|....|....|.|...|....|...|.....|....|....|....|....|....|....|.....|....|.....|.....|....|.....|....|....|..|....|....|....|....|....|....|....|....|.|#.|.|...|.|....|...|.|#.|..|..|....",
    "....|....|....|....|....|....|....|....|.|...|....|...|.....|....|....|....|....|....|....|.....|....|.....|.....|....|.....|....|....|..|....|....|....|....|....|....|....|....|.|..|.|...|.|....|...|.|..|..|..|....",
];

/// The letters on a sheet of them, by what's between its bars.
fn letters(names: &str, sheet: &[&str]) -> HashMap<char, Sprite> {
    let mut out = HashMap::new();
    let first = sheet.first().copied().unwrap_or("");
    let mut from = 0;
    for (name, wide) in names.chars().zip(first.split('|').map(str::len)) {
        let rows: Vec<&str> = sheet.iter().map(|r| r.get(from..from + wide).unwrap_or("")).collect();
        out.insert(name, Sprite::drawn(&rows));
        from += wide + 1;
    }
    out
}

/// Twice the size, its slopes smoothed as they'd be drawn at that: where the edge goes on a row up and a dot along, the corner between the two's
/// halved. What's square stays square.
fn doubled(s: &Sprite) -> Sprite {
    Sprite::new(s.w * 2, s.h * 2, |x, y| {
        let (dx, dy) = (x % 2 * 2 - 1, y % 2 * 2 - 1);
        let near = |u: i32, v: i32| s.at(x / 2 + u * dx, y / 2 + v * dy);
        let here = near(0, 0);
        let (side, end) = (near(1, 0), near(0, 1));
        let (past, before) = (near(1, -1) != NONE, near(-1, 1) != NONE);
        if here != NONE && side == NONE && end == NONE && (past || before) {
            NONE
        } else if here == NONE && side != NONE && end != NONE && !past && !before {
            side
        } else {
            here
        }
    })
}

/// A tall letter with a row fewer, `TALL` of them: one from between its middle and its foot.
fn trimmed(s: &Sprite) -> Sprite {
    Sprite::new(s.w, s.h - 1, |x, y| s.at(x, if y < 9 { y } else { y + 1 }))
}

/// Whether it's one of the East's letters.
fn far_off(l: char) -> bool {
    l as u32 >= 0x1100
}

/// How tall the big words' letters are, twice as tall as they're drawn or as near that as there's room for.
const TALL: i32 = 13;

/// How big the big words are: so many times as wide and as tall as they're drawn.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Big {
    Twice,
    Tall,
    Once,
}

/// Letters that are in neither alphabet, in no more weight than so few dots can hold.
static FAR: Cast = Cast { role: "Pack The Van's words in other letters", cuts: &[Cut::new("Yu Gothic UI", 400, NORMAL), Cut::new("Microsoft YaHei UI", 400, NORMAL), Cut::new("Malgun Gothic", 400, NORMAL), Cut::new("Segoe UI", 600, NORMAL)], track: 0.0 };

/// What a small letter has over it, in two rows: an acute, a grave, a circumflex, two dots, a tilde, a ring; or under it.
fn accent(l: char) -> Option<[&'static str; 2]> {
    Some(match l {
        'á' | 'é' | 'í' | 'ó' | 'ú' | 'ý' => ["..#", ".#."],
        'à' | 'è' | 'ì' | 'ò' | 'ù' => ["#..", ".#."],
        'â' | 'ê' | 'î' | 'ô' | 'û' => [".#.", "#.#"],
        'ä' | 'ë' | 'ï' | 'ö' | 'ü' | 'ÿ' => ["#.#", "..."],
        'ã' | 'ñ' | 'õ' => ["###", "..."],
        'å' => [".#.", "..."],
        'ç' => ["..#", ".#."],
        _ => return None,
    })
}

/// Both alphabets, and whatever other letters have been asked for, made of Windows' own.
struct Type {
    heavy: HashMap<char, Sprite>,
    small: HashMap<char, Sprite>,
    others: HashMap<(char, i32), Sprite>,
}

impl Type {
    fn new() -> Type {
        let mut small = letters(SMALL_LETTERS, &SMALL);
        small.extend(letters(CAPITALS_LETTERS, &CAPITALS));
        Type { heavy: letters(HEAVY_LETTERS, &HEAVY), small, others: HashMap::new() }
    }

    /// `l` in dots, `tall` of them, where it's in neither alphabet: every dot that has nearly half of it in it.
    fn other(&mut self, l: char, tall: i32) -> Sprite {
        if self.others.len() > 200 {
            self.others.clear();
        }
        self.others
            .entry((l, tall))
            .or_insert_with(|| {
                const FINE: i32 = 4;
                let w = word(&FAR, l.encode_utf8(&mut [0; 4]), 0.0);
                let cap = tall as f32 * 0.86;
                let wide = ((w.wide * cap).ceil() as i32).clamp(1, tall * 2);
                let fine = inside(&w.path().moved(&put(0.0, tall as f32 * 0.09 * FINE as f32, cap * FINE as f32, 0.0)), wide * FINE, (tall + 3) * FINE);
                let much = |x: i32, y: i32| (0..FINE * FINE).filter(|i| fine.at(x * FINE + i % FINE, y * FINE + i / FINE) != NONE).count();
                Sprite::new(wide, tall + 3, |x, y| if much(x, y) >= 7 { INK } else { NONE })
            })
            .clone()
    }

    fn big(&mut self, l: char, big: Big) -> Sprite {
        let Some(s) = self.heavy.get(&fold(l)) else {
            return self.other(l, if big == Big::Once { 8 } else { TALL });
        };
        match big {
            Big::Twice => trimmed(&doubled(s)),
            Big::Tall => trimmed(&Sprite::new(s.w, s.h * 2, |x, y| s.at(x, y / 2))),
            Big::Once => s.clone(),
        }
    }

    fn little(&mut self, whole: char) -> Sprite {
        let (l, plain) = (whole, fold(whole));
        let l = if l.is_lowercase() { plain.to_ascii_lowercase() } else { plain };
        let over = accent(whole);
        match self.small.get(&l) {
            Some(s) => {
                let Some(over) = over else { return s.clone() };
                // An i's wider for it, and it's in its dot's place.
                let mut out = Sprite::new(s.w.max(3), s.h, |_, _| NONE);
                out.lay(s, (out.w - s.w) / 2, 0);
                let top = if l == 'c' { 7 } else { 0 };
                if l == 'i' {
                    out.put(1, 0, NONE);
                }
                out.lay(&Sprite::drawn(&over), (out.w - 2) / 2, top);
                out
            }
            // The East's have too much in them for so few.
            None => self.other(l, if far_off(l) { 11 } else { 8 }),
        }
    }
}

/// Where each letter of a line goes, and how long that makes it.
fn line(text: &str, gap: i32, space: i32, mut of: impl FnMut(char) -> Sprite) -> (Vec<(Sprite, i32)>, i32) {
    let (mut out, mut x) = (Vec::new(), 0);
    for l in text.chars() {
        if l.is_whitespace() {
            x += space;
            continue;
        }
        let s = of(l);
        let wide = s.w;
        out.push((s, x));
        x += wide + gap;
    }
    (out, (x - gap).max(0))
}

/// `text` in lines no longer than `room`, by how long `long` says one is, and whether it all went in: a word a line, if that's what's wanted and
/// there are no more of them than `most`. A word that's longer than a line by itself is cut where the line ends, and so's what's past the last.
fn broken(text: &str, room: i32, most: usize, a_word_each: bool, mut long: impl FnMut(&str) -> i32) -> (Vec<String>, bool) {
    let words: Vec<&str> = text.split_whitespace().take(40).collect();
    let (mut out, mut whole) = (Vec::<String>::new(), true);
    for w in &words {
        if let Some(last) = out.last_mut()
            && !(a_word_each && words.len() <= most)
            && long(&format!("{last} {w}")) <= room
        {
            *last = format!("{last} {w}");
            continue;
        }
        let mut piece = String::new();
        for l in w.chars() {
            let longer = format!("{piece}{l}");
            if !piece.is_empty() && long(&longer) > room {
                // The East's go on from line to line as they like.
                whole &= far_off(l);
                out.push(std::mem::take(&mut piece));
                piece.push(l);
            } else {
                piece = longer;
            }
        }
        out.push(piece);
    }
    whole &= out.len() <= most;
    out.truncate(most);
    (out, whole)
}

/// The words, set: each letter's drawing, how far along it goes, and how far down.
#[derive(Default)]
struct Words {
    /// From the first line's top.
    title: Vec<(Sprite, i32, i32)>,
    /// From the picture's; and where the first of them begins.
    line: Vec<(Sprite, i32, i32)>,
    top: i32,
    /// What they were set from.
    said: (String, String),
}

/// Title safe, in dots: the words and the window are in the left of it, one over another.
const SAFE: Rect = safe::title(160, 120);
const LEFT_X: i32 = SAFE.x as i32;
const TOP_Y: i32 = SAFE.y as i32;
const FOOT_Y: i32 = SAFE.bottom() as i32;
/// How much room the words have, across.
const ROOM: i32 = 62;

fn set_words(kit: &mut Type, title: &str, under: &str) -> Words {
    let mut out = Words { said: (title.to_string(), under.to_string()), ..Words::default() };
    // As big as they go in: the last goes in whatever they are.
    for (big, most, pitch) in [(Big::Twice, 3, 15), (Big::Tall, 3, 15), (Big::Once, 5, 9)] {
        let (gap, space) = if big == Big::Twice { (2, 6) } else { (1, 4) };
        let (rows, whole) = broken(title, ROOM, most, big != Big::Once, |l| line(l, gap, space, |c| kit.big(c, big)).1);
        if whole || big == Big::Once {
            for (i, row) in rows.iter().enumerate() {
                let (letters, _) = line(row, gap, space, |c| kit.big(c, big));
                out.title.extend(letters.into_iter().map(|(s, x)| (s, x, i as i32 * pitch)));
            }
            break;
        }
    }
    let tall = under.chars().any(far_off);
    // As many lines as it takes, the last of them on the foot of what's safe.
    for (most, high, pitch) in [(2, if tall { 12 } else { 9 }, if tall { 12 } else { 9 }), (3, 9, 8)] {
        let (rows, whole) = broken(under, if most == 3 { ROOM + 2 } else { ROOM }, most, false, |l| line(l, 1, 3, |c| kit.little(c)).1);
        if whole || tall || most == 3 {
            let top = FOOT_Y - high - (most as i32 - 1) * pitch;
            out.top = top;
            for (i, row) in rows.iter().enumerate() {
                let (letters, _) = line(row, 1, 3, |c| kit.little(c));
                out.line.extend(letters.into_iter().map(|(s, x)| (s, x, top + i as i32 * pitch)));
            }
            break;
        }
    }
    out
}

// --- The game -------------------------------------------------------------------------------------------------------------------------------

/// A cell of the van's: it's 6 of them by 7.
const CELL: i32 = 8;
/// Where its floor's top left corner is.
const WELL: (i32, i32) = (93, 35);

/// A thing to go in: how many cells it is, which one its corner ends up in, which column it comes in at, and whether it has to be turned first.
struct Gear {
    size: (i32, i32),
    to: (i32, i32),
    from: i32,
    turned: bool,
}

const fn gear(size: (i32, i32), to: (i32, i32), from: i32, turned: bool) -> Gear {
    Gear { size, to, from, turned }
}

/// In the order it's packed: the bass amp, the guitar amp, the microphone; the keyboard; the bass drum, and the guitars.
const PACK: [Gear; 7] = [
    gear((3, 3), (0, 4), 2, false),
    gear((2, 3), (3, 4), 1, false),
    gear((1, 3), (5, 4), 3, true),
    gear((5, 1), (0, 3), 1, true),
    gear((3, 3), (0, 0), 1, false),
    gear((1, 3), (3, 0), 5, false),
    gear((1, 3), (4, 0), 2, true),
];

/// When each comes, in seconds: a little sooner after the last than that one was. It's down `DOWN` after that.
const COMES: [f32; 7] = [0.75, 1.33, 1.87, 2.37, 2.83, 3.26, 3.67];
const DOWN: f32 = 0.36;

/// Then nothing does. The place that's left is pointed out, a line's written, and here comes the drummer: he's over the van, over his place,
/// on his side, on his head, let go of, and in.
const LEFT: f32 = 4.1;
const LINE: f32 = 4.2;
const COMES_TOO: f32 = 4.85;
const OVER: f32 = 5.35;
const SIDE: f32 = 5.85;
const HEAD: f32 = 6.3;
const FALLS: f32 = 6.78;
const IN: f32 = 6.86;
/// The doors shut, it starts, it goes, and it's gone.
const SHUTS: f32 = 7.3;
const STARTS: f32 = 7.48;
const GOES: f32 = 7.62;

/// The van's left side, and how wide it is.
const SIDE_X: i32 = WELL.0 - 5;
const WIDE: i32 = 58;
/// Where its load ends and its cab begins, and how long that is: with its doors open it's just inside action safe at both ends.
const CAB: i32 = WELL.1 + 56;
const NOSE: i32 = 23;
/// How high over the well the drummer's held, for as much of him to be.
const HELD: i32 = 29;

/// How far down the road it's got.
fn gone(t: f32) -> i32 {
    let t = t - GOES;
    if t <= 0.0 { 0 } else { ((t * t * 430.0 + t * 14.0) as i32).min(200) }
}

/// How far what lands has pushed it, in dots.
fn pushed(t: f32) -> i32 {
    let by = |at: f32, much: i32| if (at..at + 0.05).contains(&t) { much } else if (at + 0.05..at + 0.1).contains(&t) { -1 } else { 0 };
    COMES.iter().map(|at| by(at + DOWN, 1)).sum::<i32>() + by(IN, 2) + by(SHUTS + 0.12, 1) + if (STARTS..GOES).contains(&t) { ((t * 30.0) as i32).rem_euclid(2) } else { 0 }
}

/// About every other time it's packed the other way round, with the place that's left on the left: each drummer gets both.
fn mirrored(turn: u32) -> bool {
    (turn ^ (turn >> 2)) & 1 == 1
}

/// Which column that makes it, for what's `wide` of them.
fn across(column: i32, wide: i32, turn: u32) -> i32 {
    if mirrored(turn) { 6 - wide - column } else { column }
}

/// Where a thing that's come `at` seconds ago is, from the well's corner, and by how many quarter turns it's not yet turned.
fn coming(g: &Gear, at: f32, turn: u32) -> (i32, i32, i32) {
    let not_yet = i32::from(g.turned && at < 0.17);
    let size = if not_yet == 1 { (g.size.1, g.size.0) } else { g.size };
    // A cell at a time across, once it's all there.
    let way = (g.to.0 - g.from).signum();
    let column = g.from + way * (((at - 0.09) / 0.05).max(0.0) as i32).min((g.to.0 - g.from).abs());
    let x = across(column.min(6 - size.0), size.0, turn) * CELL;
    let over = -(size.1 * CELL) - 3;
    let y = if at < 0.07 {
        over - 24 + ((at / 0.07) * 24.0) as i32
    } else if at < 0.29 {
        over
    } else {
        // Let go of: it's there before it's seen to go.
        let k = ((at - 0.29) / (DOWN - 0.29)).clamp(0.0, 1.0);
        over + (k * k * (g.to.1 * CELL - over) as f32) as i32
    };
    (x, y, not_yet)
}

/// The same for the drummer: quarter turns, then where.
fn drumming(t: f32, turn: u32) -> Option<(i32, i32, i32)> {
    if t < COMES_TOO {
        None
    } else if t < SIDE {
        let y = -HELD - 40 + (((t - COMES_TOO) / 0.075) as i32 * CELL).min(40);
        Some((0, across(2 + (((t - OVER) / 0.1).max(0.0).ceil() as i32).min(3), 1, turn) * CELL, y))
    } else if t < HEAD {
        Some((1, across(2, 4, turn) * CELL, -21))
    } else {
        let k = ((t - FALLS) / (IN - FALLS)).clamp(0.0, 1.0);
        Some((2, across(5, 1, turn) * CELL, -HELD + (k * k * HELD as f32) as i32))
    }
}

/// How far out his feet kick, in dots.
const KICK: i32 = 4;

/// All the drawings, with the drummer who's on tonight.
struct Kit {
    who: u32,
    gear: [Sprite; 7],
    /// The right way up, on his side, and on his head; and on his head with one foot or the other `KICK` dots further out.
    drummer: [Sprite; 3],
    kicks: [Sprite; 2],
    /// His face the same three ways, by where he looks: ahead, one way, the other, nowhere.
    looks: [[Sprite; 3]; 4],
    roof: Sprite,
    /// Each color a few steps nearer the lamp.
    lighter: Vec<u8>,
}

impl Kit {
    fn new(turn: u32) -> Kit {
        let who = DRUMMERS[turn as usize % DRUMMERS.len()];
        let mut bass = Sprite::drawn(&BASS_AMP);
        bass.lay(&Sprite::drawn(&SPEAKER), 5, 8);
        let gear = [bass, Sprite::drawn(&GUITAR_AMP), Sprite::drawn(&MIC_STAND), keyboard(), drum(24), Sprite::drawn(&GUITAR), Sprite::drawn(&ELECTRIC).turned(2)];
        let up = Sprite::drawn(&DRUMMER);
        let mut down = up.clone();
        for y in 0..9 {
            for x in 0..8 {
                down.put(x, y, NONE);
            }
        }
        down.lay(&Sprite::drawn(&HEAD_DOWN), 0, 0);
        // On his side, his hair's off one eye.
        let side = Sprite::new(8, 32, |x, y| if y < 9 && x < 4 { down.at(x, y) } else { up.at(x, y) });
        // Which way he's looking, a dot either way; or not.
        let face = |look: Option<i32>| {
            let mut base = Sprite::halved(&FACE);
            for from in [10, 23] {
                for y in 0..5 {
                    for x in 0..7 {
                        let edge = y == 0 || y == 4 || x == 0 || x == 6;
                        let corner = (y == 0 || y == 4) && (x == 0 || x == 6);
                        let eye = match look {
                            _ if corner => b'_',
                            None => if y == 3 { b'#' } else { b']' },
                            Some(_) if edge => b'#',
                            Some(_) if y == 1 => b']',
                            Some(look) => if (x - 3 - look).abs() <= 1 { b'#' } else { b'm' },
                        };
                        base.put(from + x, 9 + y, c(eye));
                    }
                }
            }
            let (fringe, hanging) = (Sprite::halved(&FRINGE), Sprite::halved(&HANGING));
            let (mut up, mut down) = (base.clone(), base.clone());
            up.lay(&fringe, 0, 0);
            down.lay(&hanging, 0, 0);
            let side = Sprite::new(40, 24, |x, y| if x < 20 { base.at(x, y) } else { up.at(x, y) });
            [up.worn(who), side.turned(1).worn(who), down.turned(2).worn(who)]
        };
        let lighter = CARD
            .iter()
            .map(|(_, rgb)| {
                let want = mix(*rgb, [255, 244, 214], 0.55);
                let far = |c: Rgb| (0..3).map(|i| (i32::from(c[i]) - i32::from(want[i])).pow(2)).sum::<i32>();
                (1..CARD.len()).min_by_key(|i| far(CARD[*i].1)).unwrap_or(1) as u8
            })
            .collect();
        let drummer = [up.worn(who), side.turned(1).worn(who), down.turned(2).worn(who)];
        // His shins are what's made longer.
        let kicks = [0, 1].map(|foot| {
            let on_his_head = &drummer[2];
            Sprite::new(8, 32 + KICK, |x, y| on_his_head.at(x, if x / 4 != foot || y > 7 + KICK { y - KICK } else { y.min(7) }))
        });
        Kit { who: turn, gear, drummer, kicks, looks: [Some(0), Some(-1), Some(1), None].map(face), roof: roof(), lighter }
    }

    fn lighter(&self, color: u8) -> u8 {
        self.lighter.get(usize::from(color)).copied().unwrap_or(color)
    }
}

/// How wide the eye of the p is, a row of it a time: a drop.
const EYE: [i32; 11] = [2, 2, 4, 4, 6, 6, 8, 8, 8, 6, 4];

/// The channel's name in dots, its capitals 24 tall.
fn name() -> Sprite {
    const BOWL: [i32; 18] = [13, 15, 16, 17, 18, 18, 19, 19, 19, 19, 19, 19, 18, 18, 17, 16, 15, 13];
    const FLAG: [i32; 9] = [46, 45, 44, 43, 43, 42, 41, 41, 41];
    Sprite::new(53, 33, |x, y| {
        let row = |of: &[i32], from: i32| usize::try_from(y - from).ok().and_then(|i| of.get(i).copied());
        let eye = row(&EYE, 9).is_some_and(|wide| (x * 2 - 21).abs() < wide);
        let p = !eye && row(&BOWL, 6).map_or(y >= 24 && x < 7, |wide| x < wide);
        let h = y < 24 && ((21..28).contains(&x) || (33..40).contains(&x) || ((21..40).contains(&x) && (8..15).contains(&y)));
        let one = y < 24 && x >= row(&FLAG, 0).unwrap_or(46);
        if p || h || one { INK } else { NONE }
    })
}

/// The van's roof, which comes off: ribs, and the channel's name.
fn roof() -> Sprite {
    let mut out = Sprite::new(WIDE, 60, |x, y| {
        let corner = x.min(WIDE - 1 - x) + y.min(59 - y);
        if corner < 2 {
            NONE
        } else if x == 0 || y == 0 || x == WIDE - 1 || y == 59 || corner < 3 {
            INK
        } else if x < 3 || y < 2 {
            c(b'm')
        } else if x > WIDE - 4 || y > 56 {
            c(b'j')
        } else if y % 7 == 5 && (6..WIDE - 6).contains(&x) {
            c(b'k')
        } else {
            c(b'l')
        }
    });
    let name = name();
    out.lay(&dyed(&name, |_, _| c(b'k')), 3, 15);
    out.lay(&dyed(&name, |x, y| if name.at(x, y - 1) == NONE { c(b'T') } else if name.at(x, y + 1) == NONE { c(b'R') } else { c(b'S') }), 2, 13);
    out
}

/// The road behind the hall at night, for a picture `w` by `h` dots whose corner's `from` back from ours: a lamp's light on it in steps, the
/// lines of a place to park, the channel's name in that; and what's dripped off the van, which is the drop in its p.
fn road(w: i32, h: i32, from: (i32, i32), lamp: (f32, f32, f32), paint: impl Fn(i32, i32) -> bool, oil: &Sprite, oil_at: (i32, i32)) -> Vec<u8> {
    let mut out = Dots { w, h, from, px: vec![TAR; (w * h) as usize] };
    let n = |x: i32, y: i32, what: u32| chance((x + 500) as u32 * 1009 + (y + 500) as u32, what);
    for y in -from.1..h - from.1 {
        for x in -from.0..w - from.0 {
            // The edge of each step goes by the grit it falls on.
            let grit = n(x / 2, y / 2, 1) * 3.0 + n(x, y, 2) * 1.6;
            let far = ((x as f32 - lamp.0).hypot((y as f32 - lamp.1) * 1.06) + grit) / lamp.2;
            let step = [0.60, 0.74, 0.88, 1.04, 1.24, 1.60].iter().filter(|to| far < **to).count() as i32;
            let speck = match n(x, y, 3) {
                s if s < 0.030 => -1,
                s if s > 0.978 => 1,
                _ => 0,
            } + if n(x / 2, y, 4) < 0.012 { -1 } else { 0 };
            let step = step + speck;
            let painted = paint(x, y) && n(x, y, 5) > 0.02 && n(x / 2, y / 2, 6) > 0.012;
            out.put(x, y, lift(if painted { PAINT } else { TAR }, step.max(0) + i32::from(painted && step < 6)));
        }
    }
    out.lay(oil, oil_at.0, oil_at.1);
    out.px
}

/// How the van is: how far down it's got, whether its lights are on, and what time it is, for whoever's driving.
struct Now {
    down: i32,
    lit: bool,
    t: f32,
}

/// The van from above, with no roof on and nothing in it.
fn van(d: &mut Dots, now: &Now) {
    let (x0, y0, cab) = (SIDE_X, WELL.1 + now.down, CAB + now.down);
    for y in [y0 + 12, cab + NOSE - 17] {
        for x in [x0 - 2, x0 + WIDE - 2] {
            d.edged([x, y, 4, 13], c(b'B'));
            for i in 0..3 {
                d.block([x + 1, y + 2 + i * 4 - now.down.rem_euclid(4) / 2, 2, 1], c(b'D'));
            }
        }
    }
    // The load: its floor in ribs, and the cut edge of its walls.
    d.block([x0, y0, WIDE, 57], INK);
    for (i, l) in b"mlk".iter().enumerate() {
        d.block([x0 + 1 + i as i32, y0 + 1, 1, 55], c(*l));
    }
    for (i, l) in b"lkj".iter().enumerate() {
        d.block([x0 + WIDE - 4 + i as i32, y0 + 1, 1, 55], c(*l));
    }
    for v in 0..56 {
        for u in 0..48 {
            let l = if u % 8 == 0 && v % 8 == 0 { b'=' } else if u % 4 == 0 || v % 8 == 0 { b')' } else { b'(' };
            d.put(WELL.0 + u, y0 + v, c(l));
        }
    }
    // The mirrors, and the cab: its roof, its glass, its hood.
    d.edged([x0 - 5, cab + 10, 6, 4], c(b'k'));
    d.edged([x0 + WIDE - 1, cab + 10, 6, 4], c(b'k'));
    const IN_BY: [i32; NOSE as usize + 1] = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 2, 3, 5, 9, 60];
    for r in 0..NOSE {
        let (by, next) = (IN_BY[r as usize], IN_BY[r as usize + 1]);
        for u in by..WIDE - by {
            let side = u.min(WIDE - 1 - u);
            let glass = (10..=14).contains(&r) && side > 6 - (r - 10);
            let l = if side == by || side < next || r == 0 {
                b'#'
            } else if r == 9 || r == 15 {
                if side > 4 { b'#' } else { b'k' }
            } else if glass {
                let sheen = (u + r * 2).rem_euclid(29);
                if side == 7 - (r - 10) { b'#' } else if sheen < 5 { b'P' } else if sheen == 6 || sheen == 7 { b'O' } else if r == 10 { b'M' } else { b'N' }
            } else if (18..=20).contains(&r) && (4..11).contains(&side) {
                if r == 18 || side == 4 || side == 10 { b'#' } else if now.lit { b'Z' } else { b'F' }
            } else if (19..=20).contains(&r) && (11..13).contains(&side) {
                b'&'
            } else if r == 21 {
                if side > 20 { b'C' } else { b'E' }
            } else if (34..46).contains(&u) && r != 10 {
                b"S&y"[((u - 34) / 4) as usize]
            } else if r == 1 || r == 16 || u < 3 {
                b'm'
            } else if (r == 3 || r == 6) && side > 6 {
                b'k'
            } else if u > WIDE - 4 || r == 8 {
                b'j'
            } else if u > WIDE - 9 || (r > 16 && side == 16) {
                b'k'
            } else {
                b'l'
            };
            d.put(x0 + u, cab + r, c(l));
        }
    }
    // Whoever's driving has an arm out of the window, and keeps time on the door.
    let tap = i32::from((now.t * 4.0).fract() < 0.3);
    let arm = Sprite::drawn(&ARM);
    for v in 0..arm.h {
        for u in 0..arm.w {
            // It's only the hand that moves.
            let l = arm.at(u, v);
            if l != NONE {
                d.put(x0 + WIDE - 2 + u + if v > 3 { tap } else { 0 }, cab + 1 + v, l);
            }
        }
    }
}

/// A door at the back, hung at (`x`, `y`) and reaching inwards by `way` once it's shut: `open` is by how much of a quarter turn.
fn door(d: &mut Dots, (x, y): (i32, i32), way: i32, open: f32, lit: bool) {
    let (sin, cos) = (open * std::f32::consts::FRAC_PI_2).sin_cos();
    for v in -36..6 {
        for u in -6..36 {
            let (px, py) = (u as f32 + 0.5, v as f32 + 0.5);
            let (along, out) = (px * cos - py * sin, -px * sin - py * cos);
            if !(0.0..29.0).contains(&along) || !(0.0..4.0).contains(&out) {
                continue;
            }
            let l = match (along as i32, out as i32) {
                (0 | 28, _) | (_, 0 | 3) => b'#',
                (1..=2, _) => if lit { b'T' } else { b'R' },
                (13 | 21, _) => b'#',
                (14..=20, 1) => b'N',
                (14..=20, _) => b'M',
                (25, _) => b'E',
                (_, 1) => b'k',
                _ => b'l',
            };
            d.put(if way > 0 { x + u } else { x - 1 - u }, y + v, c(l));
        }
    }
}

/// A star of so many dots each way.
fn star(d: &mut Dots, x: i32, y: i32, r: i32, color: u8, middle: u8) {
    for i in 1..=r {
        for (u, v) in [(i, 0), (-i, 0), (0, i), (0, -i)] {
            d.put(x + u, y + v, color);
        }
    }
    if r > 2 {
        for (u, v) in [(1, 1), (-1, 1), (1, -1), (-1, -1)] {
            d.put(x + u, y + v, color);
        }
    }
    d.put(x, y, middle);
}

/// A puff of dust or of smoke, round, and lit from the lamp's side.
fn puff(d: &mut Dots, x: i32, y: i32, r: i32, [dark, mid, light]: [u8; 3]) {
    let far = r * r + r / 2;
    for v in -r..=r {
        for u in -r..=r {
            if u * u + v * v <= far {
                let lit = -u - v;
                d.put(x + u, y + v, if lit > r / 2 { light } else if lit < -r { dark } else { mid });
            }
        }
    }
}

pub(in super::super) struct Van {
    small: bool,
    kit: Option<Kit>,
    small_kit: Option<SmallKit>,
    letters: Type,
    words: Words,
    road: Option<((i32, i32), Vec<u8>)>,
    dots: Dots,
}

pub(in super::super) fn new(small: bool) -> Van {
    Van { small, kit: None, small_kit: None, letters: Type::new(), words: Words::default(), road: None, dots: Dots::default() }
}

impl Board for Van {
    fn draw(&mut self, s: &mut Stage, _camera: &mut Camera, t: f32, today: &Today) {
        let t = if t.is_finite() { t.clamp(0.0, UP) } else { 0.0 };
        let small = self.small || s.small();
        let (across, down) = if small { (64, 48) } else { (160, 120) };
        let each = (s.h / down as usize).max(1);
        let (w, h) = (s.w.div_ceil(each).max(1) as i32, s.h.div_ceil(each).max(1) as i32);
        let from = ((w - across) / 2, (h - down) / 2);
        if self.road.as_ref().is_none_or(|(size, _)| *size != (w, h)) {
            self.road = Some(((w, h), if small { small_road(w, h, from) } else { big_road(w, h, from) }));
        }
        if let Some((_, road)) = &self.road {
            self.dots.px.clone_from(road);
        }
        (self.dots.w, self.dots.h, self.dots.from) = (w, h, from);
        if small {
            if self.small_kit.as_ref().is_none_or(|k| k.who != today.turn) {
                self.small_kit = Some(SmallKit::new(today.turn));
            }
            if let Some(kit) = &self.small_kit {
                small_game(&mut self.dots, kit, t, today.turn);
            }
            show(s, &self.dots, each);
            return;
        }
        if self.kit.as_ref().is_none_or(|k| k.who != today.turn) {
            self.kit = Some(Kit::new(today.turn));
        }
        if self.words.said.0 != t::VAN.t() || self.words.said.1 != t::VAN_UNDER.t() {
            self.words = set_words(&mut self.letters, t::VAN.t(), t::VAN_UNDER.t());
        }
        if let Some(kit) = &self.kit {
            game(&mut self.dots, kit, &self.words, t, today.turn);
        }
        show(s, &self.dots, each);
    }
}

/// Each dot as many pixels as it is on the screen.
fn show(s: &mut Stage, d: &Dots, each: usize) {
    let w = s.w.max(1);
    let card: Vec<[u8; 4]> = CARD.iter().map(|(_, [r, g, b])| [*b, *g, *r, 255]).collect();
    let px = s.pixels_mut().as_chunks_mut::<4>().0;
    for (rows, dots) in px.chunks_mut(w * each).zip(d.px.chunks_exact(d.w.max(1) as usize)) {
        let (first, others) = rows.split_at_mut(w.min(rows.len()));
        for (out, dot) in first.chunks_mut(each).zip(dots) {
            out.fill(card.get(usize::from(*dot)).copied().unwrap_or([0, 0, 0, 255]));
        }
        for row in others.chunks_mut(w) {
            row.copy_from_slice(&first[..row.len()]);
        }
    }
}

/// Where the name is on the road: the van's over all of it, till it goes.
const NAME: (i32, i32) = (90, 40);

fn big_road(w: i32, h: i32, from: (i32, i32)) -> Vec<u8> {
    let name = name();
    // Seven colors, as oil has: they're the channel's own.
    let oil = Sprite::new(8, 11, |x, y| if (x * 2 - 7).abs() < EYE[y as usize] { if y == 6 && (2..4).contains(&x) { c(b'm') } else { DYES[(y * 7 / 11) as usize] } } else { NONE });
    let paint = |x: i32, y: i32| name.at(x - NAME.0, y - NAME.1) != NONE || ([81, 82, 153, 154].contains(&x) && y > 21) || ((22..24).contains(&y) && (81..=154).contains(&x));
    road(w, h, from, (108.0, 50.0, 74.0), paint, &oil, (NAME.0 + 7, NAME.1 + 9))
}

/// The picture, `t` seconds in.
fn game(d: &mut Dots, kit: &Kit, words: &Words, t: f32, turn: u32) {
    let down = gone(t) + pushed(t);
    let open = if t < 0.62 { ((t - 0.44) / 0.16 * 3.0).floor().clamp(0.0, 3.0) / 3.0 } else { 1.0 - ((t - SHUTS) / 0.12 * 3.0).ceil().clamp(0.0, 3.0) / 3.0 };
    let lit = t >= STARTS;
    let (x0, y0, cab) = (SIDE_X, WELL.1 + down, CAB + down);
    // What it leaves of its tires.
    if t >= GOES {
        for x in [x0 - 1, x0, x0 + WIDE - 2, x0 + WIDE - 1] {
            for y in WELL.1 + 22..WELL.1 + 22 + gone(t).min(70) {
                if chance(x as u32, y as u32) > 0.25 {
                    d.lift(x, y, -2);
                }
            }
        }
    }
    rays(d, t);
    // Its shade, away from the lamp; and its own light.
    for y in y0 + 3..cab + NOSE + 2 {
        for x in x0 + WIDE..x0 + WIDE + 4 {
            d.lift(x, y, -2);
        }
    }
    for x in x0 + 5..x0 + WIDE {
        for y in cab + NOSE..cab + NOSE + 3 {
            d.lift(x, y, -2);
        }
    }
    if lit {
        for x in [x0 + 7, x0 + WIDE - 8] {
            for y in 0..60 {
                let wide = 4 + y / 3;
                for u in -wide..=wide {
                    d.lift(x + u, cab + NOSE - 1 + y, if y < 30 { 3 } else { 2 });
                }
            }
        }
    }
    van(d, &Now { down, lit, t });
    // The place that's left.
    if (LEFT..IN).contains(&t) && ((t - LEFT) / 0.3) as i32 % 2 == 0 {
        let (x, y) = (WELL.0 + across(5, 1, turn) * CELL, y0);
        for i in 0..32 {
            if i % 4 < 2 {
                d.put(x, y + i, c(b'y'));
                d.put(x + 7, y + i, c(b'y'));
            }
        }
        for i in 0..8 {
            if i % 4 < 2 {
                d.put(x + i, y, c(b'y'));
                d.put(x + i, y + 31, c(b'y'));
            }
        }
    }
    // What's in, and what's on its way.
    for ((g, art), at) in PACK.iter().zip(&kit.gear).zip(COMES.iter().map(|from| t - from)) {
        if at < 0.0 {
            continue;
        }
        let (x, y, not_yet) = coming(g, at, turn);
        let down = if at >= DOWN { down } else { 0 };
        let art = if not_yet == 1 { &art.turned(1) } else { art };
        fly(d, kit, art, (WELL.0 + x, WELL.1 + y + down), at - DOWN, if at > 0.29 { y + g.size.1 * CELL + 3 } else { 0 });
    }
    if let Some((quarters, x, y)) = drumming(t, turn)
        && let Some(art) = kit.drummer.get(quarters as usize)
    {
        let turned = if t >= HEAD { t - HEAD } else { t - SIDE };
        if (0.0..0.12).contains(&turned) {
            swish(d, (WELL.0 + x + art.w / 2, WELL.1 + y + art.h / 2), if t >= HEAD { 0.0 } else { 0.25 }, turned / 0.12);
        }
        // His feet have something to say about it, until there are doors.
        let kick = (t - IN - 0.1) / 0.085;
        let kicks = if (0.0..5.0).contains(&kick) && t < SHUTS + 0.03 { kit.kicks.get(kick as usize % 2) } else { None };
        let down = if t >= IN { down } else { 0 };
        match kicks {
            Some(art) => d.lay(art, WELL.0 + x, WELL.1 + y + down - KICK),
            None => fly(d, kit, art, (WELL.0 + x, WELL.1 + y + down), t - IN, if t > FALLS { y + HELD } else { 0 }),
        }
    }
    alive(d, t, y0, turn);
    // It all fits: the light goes over it once.
    if (IN + 0.12..IN + 0.45).contains(&t) {
        let at = ((t - IN - 0.12) / 0.33 * 120.0) as i32 - 10;
        for v in 0..56 {
            for u in 0..48 {
                if ((at - 9..at - 3).contains(&(u + v)) || (at - 1..at + 1).contains(&(u + v))) && let Some(p) = d.at(WELL.0 + u, y0 + v) {
                    *p = kit.lighter(*p);
                }
            }
        }
    }
    door(d, (x0, y0), 1, open, lit);
    door(d, (x0 + WIDE, y0), -1, open, lit);
    // The roof's off as soon as anybody's read it.
    if t < 0.62 {
        let k = ((t - 0.34) / 0.26).clamp(0.0, 1.0);
        let off = (k * k * 90.0) as i32;
        d.shade(&kit.roof, x0 + off + 3 + off / 8, y0 - 2 + 3 + off / 8, 2);
        d.lay(&kit.roof, x0 + off, y0 - 2);
    }
    burst(d, t, turn);
    smoke(d, t);
    if t > GOES + 0.16 {
        stick(d, t - GOES - 0.16, turn);
    }
    moths(d, t);
    written(d, words, t);
    next(d, kit, words.top, t);
}

/// A thing in the air, or landed `since` ago: its shade, what it leaves in the air behind it once it's `fallen` so far, and how it's lit as it
/// lands.
fn fly(d: &mut Dots, kit: &Kit, art: &Sprite, (x, y): (i32, i32), since: f32, fallen: i32) {
    if since < 0.0 {
        d.shade(art, x + 3, y + 4, 2);
    }
    if fallen > 0 && since < 0.08 {
        for u in 0..art.w {
            // Each column of it's drawn out upwards, in the color it has at its top, as far as it's come: all of them, then every other one.
            let Some(color) = (0..6).map(|v| art.at(u, v)).find(|l| *l != NONE && *l != INK) else { continue };
            let long = (14.0 + chance(u as u32, art.h as u32) * 22.0) * (1.0 - since.max(0.0) / 0.08);
            for v in 1..=(long as i32).min(fallen) {
                if (v as f32) < long * 0.4 || u % 2 == 0 {
                    d.put(x + u, y - v, color);
                }
            }
        }
    }
    if (0.0..0.045).contains(&since) {
        d.laid(art, x, y, |color| kit.lighter(color));
    } else {
        d.lay(art, x, y);
    }
    // Dust, out from under it.
    if (0.0..0.26).contains(&since) {
        let step = (since / 0.05) as i32;
        for way in [-1, 1] {
            let at = if way < 0 { x } else { x + art.w - 1 };
            puff(d, at + way * (step + 1), y - 1 - step, [1, 2, 2, 1, 0, 0][step.clamp(0, 5) as usize], [c(b'i'), c(b'j'), c(b'l')]);
            puff(d, at - way * 4, y - 2 - step * 2, [1, 1, 1, 0, 0, 0][step.clamp(0, 5) as usize], [c(b'i'), c(b'j'), c(b'k')]);
        }
    }
}

/// The road lit in rays from under the van, going round, as the last of it goes in.
fn rays(d: &mut Dots, t: f32) {
    let since = t - IN;
    if !(0.0..0.75).contains(&since) {
        return;
    }
    rays_from(d, (117.0, 62.0), 30.0 + since * 620.0, 0.5 - (since - 0.3).max(0.0) * 1.2, since * 1.6);
}

/// Rays from `at`, as far out as they've come, and as much of the road as they take: half of it, down to none.
fn rays_from(d: &mut Dots, at: (f32, f32), outer: f32, much: f32, round: f32) {
    for y in -d.from.1..d.h - d.from.1 {
        for x in -d.from.0..d.w - d.from.0 {
            let (dx, dy) = (x as f32 + 0.5 - at.0, y as f32 + 0.5 - at.1);
            let far = dx.hypot(dy);
            if far < outer && ((dy.atan2(dx) / std::f32::consts::TAU * 14.0 + round).rem_euclid(1.0) - 0.5).abs() * 2.0 < much {
                d.lift(x, y, 2);
            }
        }
    }
}

/// What the gear does when something lands on it: a few of the keys go down, and the bass amp hears that.
fn alive(d: &mut Dots, t: f32, y0: i32, turn: u32) {
    let lands = COMES.iter().map(|at| at + DOWN).chain([IN, SHUTS + 0.12]);
    let Some((i, since)) = lands.map(|at| t - at).enumerate().filter(|(_, since)| *since >= 0.0).last() else { return };
    let (y, keys, amp) = (y0 + 3 * CELL, WELL.0 + across(0, 5, turn) * CELL, WELL.0 + across(0, 3, turn) * CELL);
    if i > 3 && since < if i == 7 { 0.44 } else { 0.16 } {
        for n in 0..3u32 {
            // The last time it's all of them, one after another.
            let key = if i == 7 { ((since * 27.0) as i32 - n as i32).clamp(0, 10) } else { (chance(turn.wrapping_mul(10).wrapping_add(i as u32), n) * 11.0) as i32 };
            d.block([keys + 4 + key * 3, y + 5, 2, 2], DYES[(key % 7) as usize]);
        }
    }
    if i > 0 && since < 0.12 {
        let r = 3.0 + (since / 0.04).floor() * 1.3;
        for v in 0..14 {
            for u in 0..14 {
                if ((u as f32 - 6.5).hypot(v as f32 - 6.5) - r).abs() < 0.6 {
                    d.put(amp + 5 + u, y + CELL + 8 + v, c(b'E'));
                }
            }
        }
    }
}

/// What a quarter of a turn leaves in the air at both ends of what's turned, `k` of the way gone: from `from` of a turn, back the way it came.
fn swish(d: &mut Dots, at: (i32, i32), from: f32, k: f32) {
    for i in (k * 20.0) as i32..20 {
        let (sin, cos) = ((from - (20 - i) as f32 / 20.0 * 0.21 - 0.02) * std::f32::consts::TAU).sin_cos();
        for way in [-1.0, 1.0] {
            for (r, l) in [(17.0, b'Z'), (15.0, b'z')] {
                if r > 16.0 || i > 9 {
                    d.put(at.0 + (cos * r * way) as i32, at.1 + (sin * r * way) as i32, c(l));
                }
            }
        }
    }
}

/// Stars, for a van that's full.
fn burst(d: &mut Dots, t: f32, turn: u32) {
    let since = t - IN;
    if !(0.0..0.8).contains(&since) {
        return;
    }
    for i in 0..36u32 {
        let way = i as f32 / 36.0 * std::f32::consts::TAU + chance(turn, i) * 0.3;
        let quick = 60.0 + chance(turn, i + 40) * 70.0;
        let far = 6.0 + quick * (1.0 - (-since * 4.0).exp()) / 1.6;
        let (x, y) = ((WELL.0 + across(5, 1, turn) * CELL) as f32 + 4.0 + way.cos() * far, WELL.1 as f32 + 6.0 + way.sin() * far + since * since * 30.0);
        let size = if since < 0.12 { 1 } else if since < 0.42 { 2 + (i % 2) as i32 } else if since < 0.62 { 1 } else { 0 };
        let color = DYES[(i % 7) as usize];
        star(d, x as i32, y as i32, size, if (since * 14.0 + i as f32) as i32 % 4 == 0 { c(b'Z') } else { color }, c(b'm'));
    }
}

/// What comes out of the back of it: one cloud, which is eaten away puff by puff, from the side that's in the shade.
fn smoke(d: &mut Dots, t: f32) {
    const MANY: u32 = 13;
    const EACH: f32 = 0.033;
    const LASTS: f32 = 0.56;
    if !(STARTS..STARTS + EACH * MANY as f32 + LASTS).contains(&t) {
        return;
    }
    // The corner of what it's drawn on, to begin with.
    let (left, top) = (SIDE_X - 24, -12);
    let mut cloud = Sprite::new(72, 120, |_, _| NONE);
    for i in 0..MANY {
        let from = STARTS + i as f32 * EACH;
        let since = t - from;
        if !(0.0..LASTS).contains(&since) {
            continue;
        }
        let r = (2.6 + chance(i, 8) * 1.6) * (1.0 - (-since * 12.0).exp()) + 1.5;
        let way = [-1.0, 0.5, -0.35, 1.0, 0.0][i as usize % 5];
        let far = 1.0 - (-since * 3.5).exp();
        let x = (SIDE_X + 11 - left) as f32 + (way * (2.0 + far * 17.0)).round();
        let y = (WELL.1 - 5 + gone(from) - top) as f32 - (far * (13.0 + chance(i, 7) * 12.0)).round();
        let eaten = ((since - 0.16) / (LASTS - 0.16)).max(0.0);
        let (bite, by) = (r * eaten * 1.7, r * 0.9 * (1.0 - eaten));
        // Three rounds of it, one bigger than the others.
        let turned = chance(i, 9) * std::f32::consts::TAU;
        let rounds = [(0.0, 0.0, r), ((turned.cos() * r * 0.85).round(), (turned.sin() * r * 0.7).round(), r * 0.68), ((-turned.sin() * r * 0.9).round(), (turned.cos() * r * 0.7).round(), r * 0.6)];
        let lit = [c(b'j'), c(b'k'), c(b'm')];
        for v in -10..=10 {
            for u in -10..=10 {
                let (dx, dy) = (u as f32, v as f32);
                if rounds.iter().any(|(x, y, r)| (dx - x).hypot(dy - y) <= *r) && (eaten <= 0.0 || (dx - by).hypot(dy - by) > bite) {
                    // The lamp's side of it is round too.
                    let off = (dx + r * 0.4).hypot(dy + r * 0.4) / r;
                    cloud.put(x as i32 + u, y as i32 + v, lit[if off < 0.85 { 2 } else if off < 1.3 { 1 } else { 0 }]);
                }
            }
        }
    }
    for v in 0..cloud.h {
        for u in 0..cloud.w {
            let color = cloud.at(u, v);
            if color != NONE {
                d.put(left + u, top + v, color);
            } else if [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(du, dv)| cloud.at(u + du, v + dv) != NONE) {
                d.put(left + u, top + v, c(b'3'));
            }
        }
    }
}

/// The one that's fallen off: end over end, twice up off the road, and still. It comes to lie under the name.
fn stick(d: &mut Dots, since: f32, turn: u32) {
    let k = (since / 0.55).min(1.0);
    let up = if k < 0.55 { (k / 0.55 * std::f32::consts::PI).sin() * 14.0 } else { ((k - 0.55) / 0.45 * std::f32::consts::PI).sin() * 4.0 } as i32;
    let (x, y) = (if mirrored(turn) { 97 + (k * 33.0) as i32 } else { 138 - (k * 8.0) as i32 }, 44 + (k * 30.0) as i32);
    let eighth = if k >= 1.0 { 0 } else { 8 - (k * 11.0) as i32 };
    let art = stick_at(eighth.rem_euclid(4));
    let (w, h) = (art.w / 2, art.h / 2);
    d.shade(&art, x - w + 1 + up / 2, y - h + 1 + up / 3, 3);
    d.lay(&art, x - w, y - h - up);
}

/// A drumstick, by eighths of a turn.
fn stick_at(eighth: i32) -> Sprite {
    let (sin, cos) = (eighth as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
    Sprite::new(25, 25, |x, y| {
        let (px, py) = (x as f32 - 12.0, y as f32 - 12.0);
        let (u, v) = (px * cos + py * sin, -px * sin + py * cos);
        if u.abs() < 9.6 && (-0.6..1.4).contains(&v) && !((-7.4..-5.4).contains(&u) && v > 0.5) {
            c(if u < -7.4 { b'm' } else if v < 0.5 { b'r' } else { b'q' })
        } else if u.abs() < 10.8 && (-1.6..2.5).contains(&v) {
            INK
        } else {
            NONE
        }
    })
}

/// Two moths, who like the lamp. One's looking for somewhere to sit.
fn moths(d: &mut Dots, t: f32) {
    for i in 0..2u32 {
        let down = if i == 0 { smooth(span(t, 8.05, 0.6)) } else { 0.0 };
        let x = lerp(116.0 + wiggle(i * 2 + 50, t, 1.3) * 34.0, 135.0, down) as i32;
        let y = lerp(18.0 + wiggle(i * 2 + 51, t, 1.7) * 14.0, 71.0, down) as i32;
        let shut = down >= 1.0 || (t * 14.0 + i as f32 * 0.5) as i32 % 2 == 0;
        d.shade(&Sprite::new(3, 2, |_, _| INK), x + 7, y + 9, 1);
        for (u, v) in if shut { [(0, 0), (0, 1), (0, 0)] } else { [(-1, 0), (0, 1), (1, 0)] } {
            d.put(x + u, y + v, c(if v == 1 { b'k' } else { b'm' }));
        }
    }
}

/// The words. The big ones hop when anything lands; the small ones are typed.
fn written(d: &mut Dots, words: &Words, t: f32) {
    const AT: (i32, i32) = (LEFT_X, TOP_Y);
    for (i, (s, x, y)) in words.title.iter().enumerate() {
        let since = t - 0.05 - i as f32 * 0.035;
        if since < 0.0 {
            continue;
        }
        // Each comes down onto its line, past it, and up.
        let mut up = [16, 9, 3, -1, -2, -1][((since * 30.0) as usize).min(5)] * i32::from(since < 0.2);
        for at in COMES.iter().map(|a| a + DOWN).chain([IN, SHUTS + 0.12]) {
            let since = t - at - *x as f32 * 0.0011 - *y as f32 * 0.0016;
            let tall = if at == IN { 4 } else { 2 };
            if (0.0..0.14).contains(&since) {
                up += [tall, tall, tall / 2][((since / 0.047) as usize).min(2)];
            }
        }
        let (x, y) = (AT.0 + x, AT.1 + y - up);
        let tall = s.h;
        d.shade(s, x + 3, y + 5 + up, 2);
        for v in -1..=3 {
            for u in -1..=1 {
                d.laid(s, x + u, y + v, |_| INK);
            }
        }
        d.laid(s, x, y + 2, |_| c(b'Q'));
        d.laid(s, x, y + 1, |_| c(b'R'));
        // Once the last of it's in, there's a light goes along them.
        let shine = ((t - IN - 0.16) * 260.0) as i32 - (x - AT.0) - (y - AT.1) / 2;
        for v in 0..tall {
            let l = if (0..20).contains(&shine) { b'm' } else { b"mZZzzzyyyyxx&&"[(v * 14 / tall.max(1)).clamp(0, 13) as usize] };
            for u in 0..s.w {
                if s.at(u, v) != NONE {
                    d.put(x + u, y + v, c(l));
                }
            }
        }
    }
    let many = ((t - LINE) * 34.0).max(0.0) as usize;
    for (s, x, y) in words.line.iter().take(many) {
        let (x, y) = (AT.0 + x, *y);
        for (u, v) in [(1, 0), (0, 1), (1, 1), (-1, 0), (0, -1), (-1, 1), (1, -1), (-1, -1), (0, 2), (1, 2), (-1, 2)] {
            d.laid(s, x + u, y + v, |_| INK);
        }
        d.laid(s, x, y, |_| c(b'm'));
    }
}

/// How far the blood's run to his head, `t` seconds in: it's there first, it comes on with a jolt as he lands, and it goes on coming. From 0 to 1.
fn blood(t: f32) -> f32 {
    span(t, HEAD + 0.1, 0.4) * 0.2 + span(t, IN, 0.08) * 0.14 + span(t, IN + 0.3, UP - IN - 0.6) * 0.66
}

/// His skin's color with that in it; and any other, as it is.
fn flushed(color: u8) -> u8 {
    match CARD.get(usize::from(color)).map_or(b'.', |l| l.0) {
        b'u' => c(b'T'),
        b't' => c(b'S'),
        b's' => c(b'R'),
        b'q' => c(b's'),
        b'p' => c(b'R'),
        b'o' => c(b'Q'),
        _ => color,
    }
}

/// What's behind his face, so far across: two of the card's that his hair isn't, going by.
fn pane_behind(turn: u32, across: i32, t: f32) -> u8 {
    let two = [b"JI", b"KJ", b"SR", b"XW"][turn as usize % DRUMMERS.len()];
    c(two[usize::from((across + (t * 12.0) as i32).rem_euclid(12) >= 6)])
}

/// The window that shows what's next: a thing a time, and then his face, which goes the way he does. It's between the big words and the small ones,
/// whose first line's at `under`: as tall as what goes in it, unless there are more of those than there's room for.
fn next(d: &mut Dots, kit: &Kit, under: i32, t: f32) {
    let [x, y, w] = [LEFT_X, TOP_Y + 49, 40];
    let h = (under - 5 - y).clamp(12, 24);
    let open = (((t - 0.45) * 30.0) as i32 * 4).clamp(0, h / 2 + 1);
    if open == 0 {
        return;
    }
    let (top, tall) = (y + h / 2 - open, open * 2);
    d.block([x - 2, top - 1, w + 4, tall + 2], INK);
    d.block([x - 1, top, w + 2, tall], c(b'l'));
    d.block([x - 1, top + tall - 1, w + 2, 1], c(b'j'));
    d.block([x + w, top, 1, tall], c(b'j'));
    let n = COMES.iter().filter(|at| t >= **at).count();
    let since = n.checked_sub(1).and_then(|i| COMES.get(i)).map_or(9.0, |at| t - at);
    let mut pane = Sprite::new(w, h, |_, _| INK);
    if let Some(art) = kit.gear.get(n) {
        for v in 0..h {
            for u in 0..w {
                pane.put(u, v, c(if u % 8 == 0 || v % 8 == 0 { b'b' } else { b'1' }));
            }
        }
        let up = ((0.12 - since) / 0.12 * 24.0).max(0.0) as i32;
        pane.lay(art, (w - art.w) / 2, (h - art.h) / 2 + up);
    } else {
        for v in 0..h {
            for u in 0..w {
                pane.put(u, v, pane_behind(kit.who, u + v, t));
            }
        }
        let quarters = drumming(t, kit.who).map_or(0, |(q, ..)| q) as usize;
        let shut = [4.6, 5.55, 6.1, 6.62, 7.2, 8.2].iter().any(|at| (*at..at + 0.12).contains(&t));
        // The van's to his right: that's his left, once he's on his head. In the end so's his stick.
        let look = if shut { 3 } else if (SIDE..6.1).contains(&t) { 2 } else if (HEAD..6.55).contains(&t) || t > 8.3 { 1 } else { 0 };
        if let Some(art) = kit.looks.get(look).and_then(|l| l.get(quarters)) {
            let up = ((0.16 - since) / 0.16 * 24.0).max(0.0) as i32;
            let jolt = if (IN..IN + 0.1).contains(&t) { 2 } else if t > GOES { ((t * 20.0) as i32 % 3 == 0) as i32 } else { 0 };
            pane.lay(art, (w - art.w) / 2, (h - art.h) / 2 + up + jolt);
            if quarters == 2 {
                let full = (blood(t) * h as f32) as i32;
                for p in pane.px.iter_mut().skip(((h - full) * w).max(0) as usize) {
                    *p = flushed(*p);
                }
            }
        }
    }
    for v in 0..h {
        for u in 0..w {
            if (top + 1..top + tall - 1).contains(&(y + v)) {
                d.put(x + u, y + v, pane.at(u, v));
            }
        }
    }
}

// --- The same on a set ----------------------------------------------------------------------------------------------------------------------

/// The gear at half the size, a cell four dots wide: what tells one from another, and nothing else.
const SMALL_BASS_AMP: [&str; 12] = [
    "############",
    "#FEEEEEEEED#",
    "#EGAGAGAGTD#",
    "#EFFFFFFFSD#",
    "#EEE####EED#",
    "#EE#BAAB#ED#",
    "#E#BACCAB#D#",
    "#E#AACGAA#D#",
    "#E#BAAAAB#D#",
    "#EE#BAAB#ED#",
    "#DDD####DDD#",
    "############",
];
const SMALL_GUITAR_AMP: [&str; 12] = [
    "########",
    "#LKKKKJ#",
    "#KGAGTI#",
    "#JIIIIH#",
    "########",
    "#yyyyyx#",
    "#yllllx#",
    "#yljjlx#",
    "#yljjlx#",
    "#yllllx#",
    "#xxxxxx#",
    "########",
];
const SMALL_MIC_STAND: [&str; 12] = [
    ".##.",
    "GFGE",
    "FGFE",
    "GFED",
    ".yx.",
    ".CA.",
    ".GE.",
    "NGEO",
    "ONNN",
    ".GE.",
    "GFFE",
    "####",
];
const SMALL_KEYBOARD: [&str; 4] = [
    "####################",
    "#SmAmAmmAmAmAmmAmAR#",
    "#SmjmjmjmjmjmjmjmjR#",
    "####################",
];
const SMALL_GUITAR: [&str; 12] = [
    ".po.",
    ".po.",
    ".GF.",
    ".po.",
    ".po.",
    ".po.",
    "rpoo",
    "rqqp",
    ".##.",
    "rqqp",
    "rqpp",
    "qppo",
];
const SMALL_ELECTRIC: [&str; 12] = [
    "XXW.",
    ".XW.",
    ".GF.",
    ".po.",
    ".po.",
    ".po.",
    "X..W",
    "XXWW",
    ".mm.",
    "XXWW",
    "XWWM",
    "WWMM",
];
const SMALL_DRUMMER: [&str; 16] = [
    ".||.",
    "|}||",
    "|{|{",
    "_{]{",
    "_##]",
    ">~~<",
    ">~~<",
    "_~~]",
    "_~<]",
    "_,-]",
    "_,-]",
    "r,-r",
    "r_]r",
    "r_]r",
    "GFGF",
    "SRSR",
];
const SMALL_HEAD_DOWN: [&str; 5] = [
    "|.|{",
    "||{|",
    "_]_]",
    "#_#]",
    "_##]",
];
const SMALL_FACE: [&str; 20] = [
    "......######",
    "....##||||||",
    "...#||||||||",
    "...#||{_____",
    "...#|{______",
    "...#{_______",
    "...#________",
    "..##__####__",
    ".#]#_#m##m#_",
    ".#]]_#m##m#_",
    "..##__####__",
    "...#_______]",
    "...#______]]",
    "...#_______[",
    "....#]______",
    "....#]___###",
    ".....#]_____",
    "......#]]]]]",
    "...###>#[[[[",
    ".##>~~~>#[[[",
];
const SMALL_FRINGE: [&str; 10] = [
    "......######",
    "...###|||}}}",
    "..#||||}}|||",
    ".#|||}}|||||",
    ".#|||||||||{",
    "#||{||||{|||",
    "#||{|||{||{|",
    "#|{||{||{||{",
    ".#{|#{|#{|#{",
    "..#{.#{.#|.#",
];
const SMALL_HANGING: [&str; 2] = [
    "..#|#|{#|{||",
    "...#||{||{||",
];

/// Where the well's corner is on a set.
const SMALL_WELL: (i32, i32) = (35, 11);

struct SmallKit {
    who: u32,
    gear: [Sprite; 7],
    drummer: [Sprite; 3],
    face: [Sprite; 3],
}

impl SmallKit {
    fn new(turn: u32) -> SmallKit {
        let who = DRUMMERS[turn as usize % DRUMMERS.len()];
        let gear = [Sprite::drawn(&SMALL_BASS_AMP), Sprite::drawn(&SMALL_GUITAR_AMP), Sprite::drawn(&SMALL_MIC_STAND), Sprite::drawn(&SMALL_KEYBOARD), drum(12), Sprite::drawn(&SMALL_GUITAR), Sprite::drawn(&SMALL_ELECTRIC).turned(2)];
        let up = Sprite::drawn(&SMALL_DRUMMER);
        let mut down = up.clone();
        for i in 0..20 {
            down.put(i % 4, i / 4, NONE);
        }
        down.lay(&Sprite::drawn(&SMALL_HEAD_DOWN), 0, 0);
        let base = Sprite::halved(&SMALL_FACE);
        let (mut fringe, mut hanging) = (base.clone(), base);
        fringe.lay(&Sprite::halved(&SMALL_FRINGE), 0, 0);
        hanging.lay(&Sprite::halved(&SMALL_HANGING), 0, 0);
        let side = Sprite::new(24, 20, |x, y| if x < 12 { hanging.at(x, y) } else { fringe.at(x, y) });
        SmallKit { who: turn, gear, drummer: [up.clone().worn(who), up.turned(1).worn(who), down.turned(2).worn(who)], face: [fringe.worn(who), side.turned(1).worn(who), hanging.turned(2).worn(who)] }
    }
}

fn small_road(w: i32, h: i32, from: (i32, i32)) -> Vec<u8> {
    let paint = |x: i32, y: i32| (x == 30 && y > 7) || (y == 7 && x >= 30);
    road(w, h, from, (44.0, 20.0, 34.0), paint, &Sprite::default(), (0, 0))
}

/// The picture on a set, `t` seconds in: it's all packed at once, and it stops where it's his legs that are left.
fn small_game(d: &mut Dots, kit: &SmallKit, t: f32, turn: u32) {
    const EACH: f32 = 0.105;
    let (wx, wy) = SMALL_WELL;
    let landed = |i: usize| t - 0.12 - i as f32 * EACH;
    let push = i32::from((0..7).any(|i| (0.0..0.03).contains(&landed(i)))) + 2 * i32::from((1.42..1.46).contains(&t));
    if t > 1.42 {
        rays_from(d, (wx as f32 + 12.0, wy as f32 + 12.0), 10.0 + (t - 1.42) * 420.0, 0.5, 0.27);
    }
    let y0 = wy + push;
    // The van: wheels, walls, floor, cab.
    for y in [y0 + 5, y0 + 31] {
        d.block([wx - 4, y, 32, 5], INK);
    }
    d.block([wx - 3, y0 - 1, 30, 32], INK);
    d.block([wx - 2, y0, 1, 28], c(b'm'));
    d.block([wx + 25, y0, 1, 28], c(b'k'));
    d.block([wx, y0, 24, 28], c(b'('));
    d.block([wx - 3, y0 + 28, 30, 10], INK);
    d.block([wx - 2, y0 + 29, 28, 3], c(b'l'));
    d.block([wx - 2, y0 + 29, 28, 1], c(b'm'));
    d.block([wx - 1, y0 + 32, 26, 2], c(b'N'));
    d.block([wx + 8, y0 + 32, 5, 1], c(b'P'));
    d.block([wx + 7, y0 + 33, 5, 1], c(b'P'));
    d.block([wx - 2, y0 + 34, 28, 3], c(b'l'));
    for (i, l) in b"S&y".iter().enumerate() {
        let x = wx + 15 + i as i32 * 2;
        d.block([x, y0 + 29, 2, 3], c(*l));
        d.block([x, y0 + 34, 2, 3], c(*l));
    }
    let doors = if t < 0.06 { 0 } else { 13 };
    for (x, l) in [(wx - 5, b'l'), (wx + 26, b'k')] {
        d.block([x, y0 - doors, 3, doors], INK);
        d.block([x + 1, y0 - doors + 1, 1, (doors - 2).max(0)], c(l));
        d.block([x + 1, y0 - 9, 1, doors.min(4)], c(b'N'));
    }
    for (i, (g, art)) in PACK.iter().zip(&kit.gear).enumerate() {
        let since = landed(i);
        if since < -EACH {
            continue;
        }
        let k = (1.0 + since / EACH).clamp(0.0, 1.0);
        let (x, to) = (wx + across(g.to.0, g.size.0, turn) * 4, g.to.1 * 4);
        let y = -14 + (k * k * (to + 14) as f32) as i32;
        d.lay(art, x, if since >= 0.0 { y0 + to } else { wy + y });
    }
    // Him: on his feet, on his side, on his head, and as far in as it says.
    let slot = wx + across(5, 1, turn) * 4;
    let (q, x, y) = match t {
        t if t < 0.92 => return,
        t if t < 1.1 => (0, slot, wy - 17),
        t if t < 1.26 => (1, (slot - 6).clamp(wx + 1, wx + 7), wy - 9),
        t => (2, slot, wy - 17 + (((t - 1.38) / 0.05).clamp(0.0, 1.0) * 9.0) as i32),
    };
    if let (Some(art), Some(face)) = (kit.drummer.get(q), kit.face.get(q)) {
        let y = if t > 1.43 { y + push } else { y };
        for (u, v) in [(-1, 0), (1, 0), (0, -1)] {
            d.laid(art, x + u, y + v, |_| INK);
        }
        d.lay(art, x, y);
        // And his face.
        let mut pane = Sprite::new(24, 20, |u, v| pane_behind(turn, u + v, t));
        pane.lay(face, (24 - face.w) / 2, (20 - face.h) / 2);
        if q == 2 {
            // The blood's run to his head as far as his nose.
            for p in pane.px.iter_mut().skip(24 * 7) {
                *p = flushed(*p);
            }
        }
        d.block([1, 3, 28, 24], INK);
        d.block([2, 4, 26, 22], c(b'l'));
        d.lay(&pane, 3, 5);
    }
}
