//! Words as shapes, a letter at a time: in the faces the feeds' words are set in (fonts.rs), as the outlines they're drawn from, so that a
//! letter can be as big as the screen, turn, stand up in a room or come apart. In our own stroke letters where there's no such face.
//!
//! A word's measured in its own capitals: they're 1 tall, their tops at 0 and the line they stand on at 1.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use super::ink::{Path, put};
use super::{Look, Stage};
use crate::feed::fonts::{self, Cast, Cut, NORMAL};
use crate::feed::shape::Map;

#[derive(Clone, Debug)]
pub(crate) struct Letter {
    pub path: Path,
    /// Where it starts along the word, and how wide it is.
    pub x: f32,
    pub wide: f32,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Word {
    /// The letters there's anything of: not its spaces.
    pub letters: Vec<Letter>,
    pub wide: f32,
}

impl Word {
    /// All of it as one shape.
    pub fn path(&self) -> Path {
        let mut all = Path::default();
        for l in &self.letters {
            all = all.and(l.path.moved(&Map::shift(l.x, 0.0)));
        }
        all
    }
}

/// How many words are kept, before they're all let go and made again as they're drawn.
const KEPT: usize = 160;

type Key = (&'static str, String, i32);

thread_local! {
    static WORDS: RefCell<HashMap<Key, Rc<Word>>> = RefCell::new(HashMap::new());
}

/// `text` in the face `cast` picks, `track` of a capital's height between its letters besides their own.
pub(crate) fn word(cast: &'static Cast, text: &str, track: f32) -> Rc<Word> {
    let key = (cast.role, text.to_string(), (track * 1000.0) as i32);
    if let Some(w) = WORDS.with_borrow(|w| w.get(&key).cloned()) {
        return w;
    }
    let made = Rc::new(made(cast, text, track));
    WORDS.with_borrow_mut(|w| {
        if w.len() >= KEPT {
            w.clear();
        }
        w.insert(key, made.clone());
    });
    made
}

/// The words made so far, let go of.
pub(crate) fn forget() {
    WORDS.with_borrow_mut(HashMap::clear);
}

/// Faces with other writing than a cast's own has: Arabic and Hebrew, Thai, Japanese, Chinese, Korean, India's, Africa's, and signs.
static OTHERS: [Cast; 8] = [
    other("the feeds' words from the right", &[Cut::new("Segoe UI", 700, NORMAL), Cut::new("Arial", 700, NORMAL)]),
    other("the feeds' Thai", &[Cut::new("Leelawadee UI", 700, NORMAL), Cut::new("Tahoma", 700, NORMAL)]),
    other("the feeds' Japanese", &[Cut::new("Yu Gothic UI", 700, NORMAL), Cut::new("Yu Gothic", 700, NORMAL)]),
    other("the feeds' Chinese", &[Cut::new("Microsoft YaHei UI", 700, NORMAL), Cut::new("Microsoft JhengHei UI", 700, NORMAL)]),
    other("the feeds' Korean", &[Cut::new("Malgun Gothic", 700, NORMAL)]),
    other("the feeds' Hindi", &[Cut::new("Nirmala UI", 700, NORMAL), Cut::new("Nirmala Text", 700, NORMAL)]),
    other("the feeds' Amharic", &[Cut::new("Ebrima", 700, NORMAL)]),
    other("the feeds' signs", &[Cut::new("Segoe UI Symbol", 400, NORMAL)]),
];

const fn other(role: &'static str, cuts: &'static [Cut]) -> Cast {
    Cast { role, cuts, track: 0.0 }
}

/// Whether the face `cast` picks has all of `text`'s letters.
pub(crate) fn has(cast: &'static Cast, text: &str) -> bool {
    fonts::pick(cast).is_some_and(|f| in_order(text).chars().all(|c| c.is_whitespace() || fonts::advance(f, c).is_some()))
}

/// Whether `c`'s read from the right.
pub(crate) fn from_the_right(c: char) -> bool {
    matches!(c as u32, 0x590..=0x8ff | 0xfb1d..=0xfdff | 0xfe70..=0xfeff)
}

/// `text` in the order it's drawn in, left to right: what's read from the right the other way round, each of Arabic's letters as it is beside
/// its neighbors. `word` does this itself: it's for who sets a letter at a time.
pub(crate) fn in_order(text: &str) -> String {
    if !text.chars().any(from_the_right) {
        return text.to_string();
    }
    /// How many shapes each has, in the standard's list of them: by itself, last, first and between.
    const FIRST: [u8; 26] = [1, 2, 2, 2, 2, 4, 2, 4, 2, 4, 4, 4, 4, 4, 2, 2, 2, 2, 4, 4, 4, 4, 4, 4, 4, 4];
    const NEXT: [u8; 10] = [4, 4, 4, 4, 4, 4, 4, 2, 2, 4];
    /// Persian's and Urdu's own.
    const MORE: [(u32, u32, u8); 14] = [
        (0x679, 0xfb66, 4), (0x67e, 0xfb56, 4), (0x686, 0xfb7a, 4), (0x688, 0xfb88, 2), (0x691, 0xfb8c, 2), (0x698, 0xfb8a, 2), (0x6a9, 0xfb8e, 4),
        (0x6af, 0xfb92, 4), (0x6ba, 0xfb9e, 2), (0x6be, 0xfbaa, 4), (0x6c1, 0xfba6, 4), (0x6cc, 0xfbfc, 4), (0x6d2, 0xfbae, 2), (0x640, 0x640, 0),
    ];
    let shapes = |c: char| -> Option<(u32, u8)> {
        let n = c as u32;
        let (list, i, from) = match n {
            0x621..=0x63a => (&FIRST[..], (n - 0x621) as usize, 0xfe80),
            0x641..=0x64a => (&NEXT[..], (n - 0x641) as usize, 0xfed1),
            _ => return MORE.iter().find(|(c, ..)| *c == n).map(|(_, from, many)| (*from, *many)),
        };
        Some((from + list.iter().take(i).map(|v| u32::from(*v)).sum::<u32>(), *list.get(i)?))
    };
    // The marks over and under them are left out. A line with none of its own (0 shapes) joins either side as it is.
    let chars: Vec<char> = text.chars().filter(|c| !matches!(*c as u32, 0x64b..=0x65f | 0x670 | 0x591..=0x5bd | 0x5bf..=0x5c7 | 0x200b..=0x200f)).collect();
    let on = |i: usize| chars.get(i).and_then(|c| shapes(*c)).is_some_and(|(_, n)| n == 4 || n == 0);
    let mut out: Vec<char> = Vec::with_capacity(chars.len());
    let mut i = 0;
    while let Some(c) = chars.get(i) {
        let before = i > 0 && on(i - 1);
        // An L and an A after it are one letter.
        let both = (*c as u32 == 0x644).then(|| chars.get(i + 1)).flatten().and_then(|a| match *a as u32 {
            0x622 => Some(0xfef5),
            0x623 => Some(0xfef7),
            0x625 => Some(0xfef9),
            0x627 => Some(0xfefb),
            _ => None,
        });
        let shaped = match (both, shapes(*c)) {
            (Some(from), _) => char::from_u32(from + u32::from(before)),
            (None, Some((from, many))) if many > 1 => {
                let after = many == 4 && chars.get(i + 1).and_then(|c| shapes(*c)).is_some_and(|(_, n)| n != 1);
                char::from_u32(from + u32::from(before) + 2 * u32::from(after))
            }
            (None, Some((from, 1))) => char::from_u32(from),
            _ => None,
        };
        out.push(shaped.unwrap_or(*c));
        i += if both.is_some() { 2 } else { 1 };
    }
    out.reverse();
    // It's all been turned round, and what's read from the left is turned back, but for what's either side of it.
    let mut from = 0;
    while from < out.len() {
        let run = out[from..].iter().take_while(|c| !from_the_right(**c)).count();
        let part = &mut out[from..from + run];
        let (a, b) = (part.iter().take_while(|c| !c.is_alphanumeric()).count(), part.iter().rev().take_while(|c| !c.is_alphanumeric()).count());
        let (a, b) = if a + b < run { (a, run - b) } else { (run, run) };
        part[a..b].reverse();
        for c in part.iter_mut().enumerate().filter_map(|(i, c)| (!(a..b).contains(&i)).then_some(c)) {
            *c = match *c { '(' => ')', ')' => '(', '[' => ']', ']' => '[', '«' => '»', '»' => '«', c => c };
        }
        from += run + 1;
    }
    out.into_iter().collect()
}

fn made(cast: &'static Cast, text: &str, track: f32) -> Word {
    let font = fonts::pick(cast);
    let mut out = Word::default();
    let (mut pen, mut before) = (0.0, None);
    for c in in_order(text).chars() {
        let own = font.and_then(|f| fonts::outline(f, c).map(|(runs, wide)| (f, runs, wide)));
        let set = own.or_else(|| {
            if (c as u32) < 0x250 || c.is_whitespace() {
                return None;
            }
            OTHERS.iter().filter_map(fonts::pick).find_map(|f| fonts::outline(f, c).map(|(runs, wide)| (f, runs, wide)))
        });
        let (path, wide) = match set {
            Some((f, runs, wide)) => {
                if let Some(b) = before {
                    pen += fonts::kern(f, b, c) / f.cap;
                }
                let runs = runs.into_iter().map(|run| run.into_iter().map(|(x, y)| (x / f.cap, 1.0 + y / f.cap)).collect()).collect();
                (Path { runs }, wide / f.cap + cast.track / f.cap)
            }
            None => stroked(c),
        };
        before = set_in(font, c);
        if !path.runs.is_empty() {
            out.letters.push(Letter { path, x: pen, wide });
        }
        // A mark that goes over the letter before it takes no room.
        pen += if wide > 0.0 { wide + track } else { 0.0 };
    }
    out.wide = (pen - track).max(0.0);
    out
}

fn set_in(font: Option<fonts::Font>, c: char) -> Option<char> {
    font.and_then(|f| fonts::advance(f, c)).map(|_| c)
}

/// A letter in our own strokes, as wide a line as a bold face's.
fn stroked(c: char) -> (Path, f32) {
    let Some((wide, strokes)) = crate::feed::sans::pen(c) else { return (Path::default(), 0.34) };
    let mut path = Path::default();
    for (points, fill) in strokes {
        let at: Vec<_> = points.iter().map(|(x, y)| (x / 10.0 + 0.09, y / 10.0)).collect();
        path = path.and(if fill { Path::of(at) } else { Path::ribbon(&at, |_| 0.18) });
    }
    (path, wide / 10.0 + 0.28)
}

/// Where words go along their line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Set {
    Left,
    Middle,
}

impl Stage {
    /// `word`, its capitals `cap` units tall and their tops at `y`, all of it still.
    pub fn say<'a>(&mut self, word: &Word, (x, y): (f32, f32), cap: f32, set: Set, look: impl Into<Look<'a>>) {
        let x = match set {
            Set::Left => x,
            Set::Middle => x - word.wide * cap / 2.0,
        };
        let mut all = Vec::with_capacity(word.letters.len());
        for l in &word.letters {
            all.push((l, put(x + l.x * cap, y, cap, 0.0)));
        }
        let mut path = Path::default();
        for (l, m) in all {
            path = path.and(l.path.moved(&m));
        }
        self.fill(&path, &Map::ID, look);
    }
}
