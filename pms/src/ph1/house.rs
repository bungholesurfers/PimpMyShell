//! What a design house does for pH1: everything on the channel that isn't a video, in its own hand. There are fourteen (houses/), and a song has
//! one of them from its first picture to its last: its idents, what it does to the videos, the song's credits, the facts, the mark in the
//! corner, and what's up while the song's paused.
//!
//! Each is one file and keeps its own colors, letters and way of moving in it: nothing of one's is another's. What they share is this: what
//! they're told (`Air`), and what they have to do (`House`).

use super::cue::Cue;
use crate::feed::fonts::Cast;
use crate::feed::motion::Stage;
use crate::feed::motion::ease::chance;
use crate::feed::motion::sheet::Sheet;
use crate::feed::pic::Rgb;
use crate::feed::shape::P;

/// What a house goes by, for a picture.
#[derive(Clone, Copy)]
pub(super) struct Air<'a> {
    pub cue: &'a Cue,
    /// How long a beat is, in seconds.
    pub beat: f32,
    /// How much has been going on lately, 0 to 1: the loudness, slowly.
    pub heat: f32,
    /// This play of this song: whatever varies goes by it (`Air::chance`), so that a set and the pop-out vary alike.
    pub seed: u32,
    /// The last picture there was before the song, for its first ident to begin on. None where there's a video under it, as there is under
    /// every other ident.
    pub still: Option<&'a Sheet>,
    /// Where faces are in the video, up to six, the biggest first, and how big across each is: a fact's never laid over one.
    pub heads: &'a [(P, f32)],
    /// How much the video wants leaving alone, for the one picture it's all for: at 0 not at all, and past that `treat` lets go of it as far as
    /// this says. At 1 it isn't asked for, and nor are the credits or a fact.
    pub bare: f32,
    /// How far into the song it is, and how long the song is, in seconds, where that's known.
    pub song: Option<(f32, f32)>,
}

impl Air<'_> {
    /// From 0 up to 1, by the play and `what`: the same all through it.
    pub fn chance(&self, what: u32) -> f32 {
        chance(self.seed, what)
    }
}

/// When an ident is, in seconds from the cut, the moment one video gives way to the next: how long before it begins, and how long after it's
/// gone; and from when till when nothing of what's under it shows, the cut among it.
#[derive(Clone, Copy, Debug)]
pub(super) struct Span {
    pub before: f32,
    pub after: f32,
    pub covers: (f32, f32),
}

impl Span {
    /// Whether nothing under it shows, `t` seconds after the cut.
    pub fn covered(&self, t: f32) -> bool {
        (self.covers.0..self.covers.1).contains(&t)
    }
}

/// The longest one may be on either side of the cut.
pub(super) const BEFORE: f32 = 1.6;
pub(super) const AFTER: f32 = 2.4;
/// How many idents each has.
pub(super) const IDENTS: usize = 4;

/// A song's lines: its name, who it's by, what it's from and what plays it, and whose video it is. `closing` is whether they're the ones at
/// its end.
pub(super) struct Lines<'a> {
    pub title: &'a str,
    pub artist: &'a str,
    pub source: &'a str,
    pub by: &'a str,
    pub closing: bool,
}

/// A house's hand, for a sign or a drum skin in a video: its ink, its paper and its letters.
#[derive(Clone, Copy)]
pub(super) struct Mark {
    pub ink: Rgb,
    pub paper: Rgb,
    pub cast: &'static Cast,
}

/// A design house. Every time's in seconds, every place in the stage's units (480 tall, 640 wide in the pop-out). `t` is since a thing began
/// to come, `left` until it's gone: it comes, stays and goes by those two.
pub(super) trait House {
    /// The number its next idents go by (`Air::seed`), before any of them's asked for, for one whose idents' times go by it.
    fn begin(&mut self, _seed: u32) {}
    /// When its ident `n` is, 0 to 3.
    fn ident(&self, n: usize) -> Span;
    /// That ident, `t` seconds after the cut: from `-before` to `after`. While it covers the picture, every pixel's to be drawn.
    fn lay(&mut self, s: &mut Stage, n: usize, t: f32, air: &Air);
    /// What it does to a video, which is what's on the stage: before anything's laid over it, on every picture.
    fn treat(&mut self, s: &mut Stage, air: &Air);
    /// The song's lines. Not asked for on a set.
    fn credits(&mut self, s: &mut Stage, lines: &Lines, t: f32, left: f32, air: &Air);
    /// Something true, in up to 96 letters. Not asked for on a set.
    fn fact(&mut self, s: &mut Stage, text: &str, t: f32, left: f32, air: &Air);
    /// The channel's mark, low on the right, `much` of it there. Not asked for on a set.
    fn bug(&mut self, s: &mut Stage, much: f32, air: &Air);
    /// Over the picture a paused song stopped on: a word of up to 11 letters says so. On a set, only what it does to the picture.
    fn paused(&mut self, s: &mut Stage, text: &str, air: &Air);
    fn mark(&self) -> Mark;
}

// --- What's done to a picture's pixels --------------------------------------------------------------------------------------------------------

/// How light a color is, 0 to 255.
#[inline(always)]
fn light_of(p: [u8; 4]) -> usize {
    (usize::from(p[2]) * 77 + usize::from(p[1]) * 150 + usize::from(p[0]) * 29) >> 8
}

/// The picture in the colors `of` has for how light each of its pixels is (0 dark, 1 light), `much` of the way there.
pub(super) fn dyed(s: &mut Stage, much: f32, of: impl Fn(f32) -> Rgb) {
    let table: [Rgb; 256] = std::array::from_fn(|i| of(i as f32 / 255.0));
    let k = (much.clamp(0.0, 1.0) * 256.0) as u16;
    for p in s.pixels_mut().as_chunks_mut::<4>().0 {
        let [r, g, b] = table[light_of(*p)];
        *p = [(p[0], b), (p[1], g), (p[2], r), (255, 255)].map(|(a, c)| ((u16::from(a) * (256 - k) + u16::from(c) * k) >> 8) as u8);
    }
}

/// Each of the picture's reds, greens and blues by a curve of its own: `of` says what each becomes, 0 to 1 (which is it: 0 red, 1 green, 2
/// blue; and what it was).
pub(super) fn curved(s: &mut Stage, of: impl Fn(usize, f32) -> f32) {
    let table: [[u8; 256]; 3] = std::array::from_fn(|c| std::array::from_fn(|i| (of(c, i as f32 / 255.0).clamp(0.0, 1.0) * 255.0 + 0.5) as u8));
    for p in s.pixels_mut().as_chunks_mut::<4>().0 {
        *p = [table[2][usize::from(p[0])], table[1][usize::from(p[1])], table[0][usize::from(p[2])], 255];
    }
}
