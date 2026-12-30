//! pH1's words: a song's credits at its start and its end, what pops up in between with something true about it (facts.rs), the channel's mark,
//! and what's on when nothing plays. In the pop-out they're the song's house's to draw (house.rs); on a set they're in its pixel letters.

use std::collections::VecDeque;

use super::Song;
use super::boards;
use super::facts::{Fact, Of};
use super::house::{Air, House, Lines};
use super::houses;
use super::look::{INK, WHITE};
use super::programme::{Brief, CREDITS_FOR};
use crate::feed::motion::Stage;
use crate::feed::motion::ease::chance;
use crate::feed::sans::fold;
use crate::feed::shape::P;
use crate::lang::ph1 as t;
use crate::tv::{Canvas, glyph, text_width};

/// When a fact comes up, in seconds into a video, and for how long it's up; and from when till when one may that's only true for a moment.
const FACT_AT: f32 = 13.0;
const FACT_FOR: f32 = 6.5;
const CUED_FROM: f32 = 5.0;
/// How many facts go by before one's said again.
const SAID: usize = 14;

/// `text` as a set's pixel letters can say it, if they can say most of it: a song with a name in letters they haven't got has none there.
fn in_pixels(text: &str) -> Option<String> {
    let said: String = text.chars().map(fold).map(|c| if c == ' ' || glyph(c) != [0; 5] { c } else { ' ' }).collect();
    let (had, has) = (text.chars().filter(|c| c.is_alphanumeric()).count(), said.chars().filter(|c| *c != ' ').count());
    (has > 0 && has * 3 >= had * 2).then(|| said.split_whitespace().collect::<Vec<_>>().join(" "))
}

/// `text` on a set's picture at (`x`, `y`), in white with a dark edge, or in dark by itself where it's nearly white behind it: `dark` is which it
/// was, so that it isn't one and then the other where it's in between.
fn written(c: &mut Canvas, text: &str, (x, y): (usize, usize), scale: usize, dark: &mut bool) {
    let (mut sum, mut many) = (0u64, 0u64);
    for row in y..(y + 5 * scale).min(c.h) {
        for p in c.px.as_chunks::<4>().0.iter().skip(row * c.w + x).take(text_width(text, scale).min(c.w.saturating_sub(x))) {
            sum += 114 * u64::from(p[0]) + 587 * u64::from(p[1]) + 299 * u64::from(p[2]);
            many += 1;
        }
    }
    let behind = sum / (many.max(1) * 1000);
    *dark = behind > if *dark { 160 } else { 200 };
    c.text(text, x, y, scale, if *dark { INK } else { WHITE }, !*dark);
}

/// What's over a set's video: `credits` is for how long they've been up, in ms, if they are; `dark` is each line's, from one picture to the next.
pub(super) fn on_a_set(c: &mut Canvas, song: &Song, credits: Option<i64>, dark: &mut [bool; 2]) {
    let scale = (c.h / 48).max(1);
    let edge = 2 * scale;
    if !song.playing {
        c.text(t::PAUSE.t(), edge, edge, scale, WHITE, true);
        return;
    }
    let Some(up) = credits else {
        // The bug, low on the right.
        let x = c.w.saturating_sub(text_width("PH1", scale) + edge);
        written(c, "PH1", (x, c.h.saturating_sub(7 * scale)), scale, &mut dark[1]);
        return;
    };
    let lines: Vec<String> = [&song.title, &song.artist].into_iter().filter_map(|l| in_pixels(l)).collect();
    let across = (c.w.saturating_sub(2 * edge) / (4 * scale)).max(1);
    for ((i, line), dark) in lines.iter().enumerate().zip(dark) {
        let y = c.h.saturating_sub((lines.len() - i) * 7 * scale + scale);
        // A line too long for the set goes along, a letter at a time, once it's been seen from the start, as far as its end.
        let over = line.chars().count().saturating_sub(across);
        let gone = ((up - 1_500).max(0) / 160) as usize;
        let shown: String = line.chars().skip(gone.min(over)).take(across).collect();
        written(c, &shown, (edge, y), scale, dark);
    }
}

/// What's over the pop-out's video, from one picture to the next.
#[derive(Default)]
pub(super) struct Words {
    /// The fact that's up: which play and which of its videos it's in, when it came, in seconds into that, and what it says.
    up: Option<(u32, i64, f32, Fact, String)>,
    /// Where the faces were as it came: it's been put clear of those, and stays there, though the figure in it changes.
    clear_of: Vec<(P, f32)>,
    /// Which video has had its fact, or gone without.
    had: Option<(u32, i64)>,
    said: VecDeque<Fact>,
    /// Whose video the song's was, as its credits say; and who that was, for the next one's.
    signed: Option<(u32, String)>,
    director: Option<usize>,
}

impl Words {
    /// The mark, the credits and a fact, by `house`: `credits` is for how long they've been up, in ms, if they are; `mark`, how much of the
    /// mark's there.
    #[allow(clippy::too_many_arguments, reason = "each is one thing about the picture")]
    pub fn lay(&mut self, s: &mut Stage, house: &mut dyn House, song: &Song, b: &Brief, credits: Option<i64>, mark: f32, air: &Air) {
        if mark > 0.0 {
            house.bug(s, mark, air);
        }
        if air.bare >= 1.0 {
            return;
        }
        if let Some(at) = credits {
            let closing = b.closing.is_some();
            let by = if closing { self.signature(b) } else { String::new() };
            let source = source(song);
            let lines = Lines { title: &song.title, artist: &song.artist, source: &source, by: &by, closing };
            house.credits(s, &lines, at as f32 / 1000.0, (CREDITS_FOR - at) as f32 / 1000.0, air);
            return;
        }
        // IT'S OVER wants nothing beside it.
        let Some((n, _, at)) = b.video.filter(|(_, turn, _)| !turn.over) else { return };
        if self.up.as_ref().is_some_and(|(play, on, came, ..)| (*play, *on) != (b.play, n) || !(0.0..FACT_FOR).contains(&(at - came))) {
            self.up = None;
        }
        if self.up.is_none() && self.had != Some((b.play, n)) && air.bare <= 0.0 && mark >= 1.0 && clear(song, b) {
            let of = Of::now(song, b);
            let seed = b.play ^ (n as u32).wrapping_mul(0x9e37_79b1);
            let before = |f: Fact| self.said.contains(&f);
            let fact = match at {
                at if (FACT_AT..FACT_AT + 1.0).contains(&at) => {
                    // Two videos in three have one.
                    self.had = Some((b.play, n));
                    Fact::cued(&of, before, seed).or_else(|| if chance(seed, 30) < 0.67 { Fact::next(&of, before, seed) } else { None })
                }
                at if (CUED_FROM..FACT_AT + 2.0).contains(&at) => Fact::cued(&of, before, seed),
                _ => None,
            };
            if let Some(fact) = fact && let Some(text) = fact.says(&of) {
                self.had = Some((b.play, n));
                self.said.push_back(fact);
                self.said.drain(..self.said.len().saturating_sub(SAID));
                self.up = Some((b.play, n, at, fact, text));
                self.clear_of = air.heads.to_vec();
            }
        }
        if let Some((_, _, came, fact, text)) = &mut self.up {
            if fact.counts() && let Some(now) = fact.says(&Of::now(song, b)) {
                *text = now;
            } else if *fact == Fact::NoKick && b.facts.since_kick.is_some_and(|s| s < 1.0) {
                *text = t::KICK_BACK.t().to_string();
            }
            house.fact(s, text, at - *came, FACT_FOR - (at - *came), &Air { heads: &self.clear_of, ..*air });
        }
    }

    /// Whose video this is, in their own words: the same all through the credits.
    fn signature(&mut self, b: &Brief) -> String {
        if let Some((_, by)) = self.signed.as_ref().filter(|(play, _)| *play == b.play) {
            return by.clone();
        }
        let step = b.facts.ended % 9;
        let by = if let Some((from, to)) = b.facts.taken {
            t::BEGUN_BY.with(&[("a", &houses::name(from)), ("b", &houses::name(to))])
        } else if step == 8 || chance(b.play, 40) < 0.5 {
            [t::DENNIS_1, t::DENNIS_2, t::DENNIS_3, t::DENNIS_4, t::DENNIS_5, t::DENNIS_6, t::DENNIS_7, t::DENNIS_8, t::DENNIS_9][step as usize].t().to_string()
        } else {
            const ALL: usize = 11;
            let who = (chance(b.play, 41) * ALL as f32) as usize % ALL;
            if self.director.replace(who) == Some(who) {
                t::SAME_DIRECTOR.t().to_string()
            } else {
                let plays = b.facts.plays;
                match who {
                    0 => t::BY_TELEPHONE.t().to_string(),
                    1 => t::UNDER_BUDGET.t().to_string(),
                    2 => t::PRECIOUS_MEMORY.t().to_string(),
                    3 => t::THESIS.t().to_string(),
                    4 => t::DIRECTED_TAKE.with(&[("n", &plays)]),
                    5 => t::SORRY.t().to_string(),
                    6 => t::SANDWICHES.t().to_string(),
                    7 => t::OBSERVED.t().to_string(),
                    8 => t::FOR_HER_MOTHER.t().to_string(),
                    9 => t::ELEVEN_CAMERAS.t().to_string(),
                    _ => t::CRANE.t().to_string(),
                }
            }
        };
        self.signed = Some((b.play, by.clone()));
        by
    }
}

/// Whether nothing else comes up while a fact that came now would be: the closing credits, halftime, the headlines at the end.
fn clear(song: &Song, b: &Brief) -> bool {
    let near = |since: Option<f32>, before: f32, after: f32| since.is_some_and(|t| (-before..after).contains(&t));
    // The credits come at least ten and a half seconds before the end, or sixteen, if there's more after them.
    let end = (b.into - song.long) as f32 / 1000.0;
    !(near(b.half, 9.0, 5.0) || near(b.end, 25.0, 10.0) || song.long > 0 && near(Some(end), 17.5, 60.0))
}

/// What it's from, and what plays it.
fn source(song: &Song) -> String {
    [&song.album, &song.player].into_iter().filter(|l| !l.is_empty()).map(String::as_str).collect::<Vec<_>>().join("  /  ")
}

/// What a board says, on a set, in the set's own letters: cut between words into the lines there's room for.
pub(super) fn board_on_a_set(c: &mut Canvas, turn: boards::Turn) {
    let (w, h) = (c.w, c.h);
    let scale = (h / 48).max(1);
    let across = (w.saturating_sub(2 * scale) / (4 * scale)).max(1);
    let mut lines: Vec<String> = vec![String::new()];
    for word in boards::said(turn).split_whitespace() {
        let last = lines.last_mut().unwrap();
        if !last.is_empty() && last.chars().count() + 1 + word.chars().count() > across {
            lines.push(word.to_uppercase());
        } else {
            if !last.is_empty() {
                last.push(' ');
            }
            last.push_str(&word.to_uppercase());
        }
    }
    // Low on the left, a line on top of the next, each on a strip of ink.
    let room = h / (7 * scale);
    let n = lines.len().min(room);
    let top = h.saturating_sub(n * 7 * scale + scale);
    for (i, line) in lines.iter().take(n).enumerate() {
        let (y, wide) = (top + i * 7 * scale, text_width(line, scale) + 2 * scale);
        for py in y..(y + 7 * scale).min(h) {
            for px in 0..(wide + scale).min(w) {
                c.set(px, py, INK);
            }
        }
        c.text(line, scale, y + scale, scale, WHITE, false);
    }
}
