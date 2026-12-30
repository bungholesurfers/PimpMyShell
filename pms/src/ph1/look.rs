//! How everything of pH1's looks: its colors, which are the ones test paper goes; its name, drawn for it; and the letters it's set in.
//!
//! All of it's a laboratory's: dye, drops, strips of paper, glass. Its color's what says how acid something is, so red is pH 1, and what's
//! louder is redder everywhere on the channel.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::OnceLock;

use crate::feed::fonts::{CONDENSED, Cast, Cut, NORMAL};
use crate::feed::motion::ink::Path;
use crate::feed::motion::letters::{self, Word, word};
use crate::feed::pic::{Rgb, mix};
use crate::feed::shape::Map;

/// What an indicator goes, from pH 1 up to pH 7 and past it.
pub(super) const DYES: [Rgb; 7] = [[222, 30, 44], [242, 98, 24], [252, 188, 32], [120, 180, 54], [16, 146, 128], [26, 92, 178], [94, 48, 146]];
pub(super) const RED: Rgb = DYES[0];
/// Paper that nothing's been dropped on yet, and what's written on it with.
pub(super) const CREAM: Rgb = [246, 238, 218];
pub(super) const INK: Rgb = [20, 16, 28];
pub(super) const WHITE: Rgb = [252, 251, 246];

/// The dye for how acid it is: 0 is pH 7, 1 is pH 1.
pub(super) fn dye(acid: f32) -> Rgb {
    let at = (1.0 - acid.clamp(0.0, 1.0)) * (DYES.len() - 1) as f32;
    let i = (at as usize).min(DYES.len() - 2);
    mix(DYES[i], DYES[i + 1], at - i as f32)
}

/// Words that are the picture: heavy, narrow, and set tight.
pub(super) static LOUD: Cast = Cast { role: "pH1's big words", cuts: &[Cut::new("Impact", 400, CONDENSED), Cut::new("Impact", 400, NORMAL), Cut::new("Bahnschrift", 700, CONDENSED), Cut::new("Arial", 900, NORMAL), Cut::new("Arial", 700, NORMAL)], track: 0.0 };
/// Words that say what something is: a machine's lettering.
pub(super) static LABEL: Cast = Cast { role: "pH1's labels", cuts: &[Cut::new("Bahnschrift", 700, NORMAL), Cut::new("Segoe UI", 700, NORMAL), Cut::new("Arial", 700, NORMAL)], track: 0.0 };
/// Its figures, beside its name.
pub(super) static FIGURE: Cast = Cast { role: "pH1's figures", cuts: &[Cut::new("Arial", 900, NORMAL), Cut::new("Segoe UI", 900, NORMAL), Cut::new("Arial", 700, NORMAL)], track: 0.0 };
/// Somebody's best handwriting; and a sign's.
pub(super) static HAND: Cast = Cast { role: "pH1's handwriting", cuts: &[Cut::new("Segoe Print", 700, NORMAL), Cut::new("Ink Free", 400, NORMAL), Cut::new("Comic Sans MS", 700, NORMAL), Cut::new("Arial", 700, NORMAL)], track: 0.0 };
pub(super) static SCRIPT: Cast = Cast { role: "pH1's signwriting", cuts: &[Cut::new("Segoe Script", 700, NORMAL), Cut::new("Segoe Print", 700, NORMAL), Cut::new("Arial", 700, NORMAL)], track: 0.0 };
/// The same as the big words, for a name in letters those haven't got.
pub(super) static FAR: Cast = Cast { role: "pH1's words in other letters", cuts: &[Cut::new("Yu Gothic UI", 700, NORMAL), Cut::new("Microsoft YaHei UI", 700, NORMAL), Cut::new("Malgun Gothic", 700, NORMAL), Cut::new("Segoe UI", 700, NORMAL)], track: 0.0 };

/// Which of the casts can set `text`.
pub(super) fn cast_for(text: &str, usual: &'static Cast) -> &'static Cast {
    if text.chars().any(|c| c as u32 > 0x24f) && !letters::has(usual, text) { &FAR } else { usual }
}

/// Its name: a "p" whose eye's a drop, an "H" that's two tubes and the pipe between them, and a "1". A capital's 1 tall, from 0 down to 1; the
/// "p" hangs under that.
pub(super) struct Logo {
    pub letters: [Path; 3],
    /// The drop itself, for something to be in it.
    pub drop: Path,
    /// All three.
    pub all: Path,
}

/// How wide the name is, and where its drop is.
pub(super) const WIDE: f32 = 2.22;
pub(super) const DROP: (f32, f32) = (0.46, 0.64);

pub(super) fn logo() -> &'static Logo {
    static LOGO: OnceLock<Logo> = OnceLock::new();
    LOGO.get_or_init(|| {
        let drop = Path::svg("M.46 .36C.50 .47 .595 .56 .595 .67A.135 .135 0 0 1 .325 .67C.325 .56 .42 .47 .46 .36Z");
        let mut p = Path::svg("M0 .24H.41A.38 .38 0 0 1 .41 1H.30V1.36H0Z");
        p.runs.extend(drop.runs.iter().map(|run| run.iter().rev().copied().collect()));
        let h = Path::svg("M.86 0H1.16V.35H1.35V0H1.65V1H1.35V.63H1.16V1H.86Z");
        let one = Path::svg("M1.72 .37V.25L1.93 0H2.22V1H1.92V.37Z");
        let all = p.clone().and(h.clone()).and(one.clone());
        Logo { letters: [p, h, one], drop, all }
    })
}

/// `path` pulled out to (`dx`, `dy`): it, where it ends up, and all there is between.
pub(super) fn pulled(path: &Path, dx: f32, dy: f32) -> Path {
    let mut out = path.clone();
    let area: f32 = path.runs.iter().map(|r| area(r)).sum();
    let way = if area < 0.0 { -1.0 } else { 1.0 };
    out = out.and(path.moved(&Map::shift(dx, dy)));
    for run in &path.runs {
        for i in 0..run.len() {
            let (a, b) = (run[i], run[(i + 1) % run.len()]);
            let mut four = vec![a, b, (b.0 + dx, b.1 + dy), (a.0 + dx, a.1 + dy)];
            if area_of(&four) * way < 0.0 {
                four.reverse();
            }
            out.runs.push(four);
        }
    }
    out
}

fn area(run: &[(f32, f32)]) -> f32 {
    area_of(run)
}

fn area_of(run: &[(f32, f32)]) -> f32 {
    (0..run.len()).map(|i| (run[i], run[(i + 1) % run.len()])).map(|(a, b)| a.0 * b.1 - b.0 * a.1).sum()
}

// --- Words that fit --------------------------------------------------------------------------------------------------------------------------

/// `text` as a word no wider than `wide` at `cap`: smaller if it has to be, down to `least`, and cut short past that.
pub(super) fn fitted(cast: &'static Cast, text: &str, cap: f32, least: f32, wide: f32, track: f32) -> (Rc<Word>, f32) {
    let cast = cast_for(text, cast);
    let w = word(cast, text, track);
    let size = (wide / w.wide.max(1e-3)).min(cap);
    if size >= least {
        return (w, size);
    }
    let chars: Vec<char> = text.chars().collect();
    let cut = |n: usize| word(cast, &(chars[..n].iter().collect::<String>().trim_end().to_string() + "…"), track);
    // Halved, as each it's tried at is another word made: `fits` go in, `over` don't.
    let (mut fits, mut over) = (0usize, chars.len());
    while over - fits > 1 {
        let n = fits.midpoint(over);
        if cut(n).wide * least <= wide {
            fits = n;
        } else {
            over = n;
        }
    }
    (if fits > 0 { cut(fits) } else { w }, least)
}

/// The last few things made of a text for a room of some size. A long name's tried at one size after another, each of them more words than are
/// kept (`letters::word`): done once, and not at every picture that it's up.
pub(super) struct Kept<T>(RefCell<Vec<(Room, T)>>);

/// A text, and the sizes it's for.
type Room = (String, [f32; 3]);

impl<T: Clone> Kept<T> {
    pub(super) const fn new() -> Kept<T> {
        Kept(RefCell::new(Vec::new()))
    }

    pub(super) fn of(&self, text: &str, sizes: [f32; 3], make: impl FnOnce() -> T) -> T {
        if let Some((_, made)) = self.0.borrow().iter().find(|((t, s), _)| t == text && *s == sizes) {
            return made.clone();
        }
        let made = make();
        let mut all = self.0.borrow_mut();
        if all.len() >= 8 {
            all.remove(0);
        }
        all.push(((text.to_string(), sizes), made.clone()));
        made
    }
}

/// `text` in lines no wider than `wide` capitals, as near one length as they go; `track` is the room between its letters.
pub(super) fn wrapped(cast: &'static Cast, text: &str, wide: f32, track: f32) -> Vec<Rc<Word>> {
    let cast = cast_for(text, cast);
    let words: Vec<&str> = text.split_whitespace().collect();
    let lines = |wide: f32| -> Vec<String> {
        let mut out: Vec<String> = vec![String::new()];
        for w in &words {
            let last = out.last().unwrap();
            let longer = if last.is_empty() { w.to_string() } else { format!("{last} {w}") };
            if !last.is_empty() && word(cast, &longer, track).wide > wide {
                out.push(w.to_string());
            } else {
                *out.last_mut().unwrap() = longer;
            }
        }
        out
    };
    let mut best = lines(wide);
    let mut narrow = wide;
    while best.len() > 1 && narrow > 6.0 {
        narrow -= 0.7;
        let next = lines(narrow);
        if next.len() > best.len() || next.iter().any(|l| word(cast, l, track).wide > narrow) {
            break;
        }
        best = next;
    }
    best.iter().map(|l| word(cast, l, track)).collect()
}
