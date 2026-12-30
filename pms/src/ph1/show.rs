//! What's on pH1 that's neither a video nor a house's: a show, now and then, in an ident's place between two videos (shows/); and a board, while
//! nothing plays (boards/). Each is one file with a look of its own, and shares nothing with the others or with a house.
//!
//! A show is about the song that's on, as television is about anything: its weather, its halftime, its headlines. Every figure in one's true;
//! where it hasn't got its figures it isn't on.

use std::rc::Rc;

use pms_ears::BANDS;

use super::cue::Cue;
use super::house::Span;
use super::live::Camera;
use crate::feed::motion::Stage;
use crate::feed::motion::ease::chance;
use crate::feed::motion::sheet::Sheet;

/// What a show goes by, for a picture: what's known of the song. All of it's in memory only, and gone with PimpMyShell.
pub(super) struct News<'a> {
    pub cue: &'a Cue,
    /// How long a beat is, in seconds; and how much has been going on lately, 0 to 1.
    pub beat: f32,
    pub heat: f32,
    /// This play of this song, for whatever varies.
    pub seed: u32,
    /// It can be empty, long, or in letters of any kind.
    pub title: &'a str,
    /// How far into the song it is, in seconds, and how long that is, where its player says.
    pub into: f32,
    pub long: Option<f32>,
    /// Its beats a minute, where there's a beat to speak of.
    pub tempo: Option<f32>,
    /// How loud each band's been over the last 24 seconds, the lowest first, 0 to 1.
    pub bands: [f32; BANDS],
    /// When each of its kicks fell, in seconds into the song: empty where it wasn't heard from its start.
    pub kicks: &'a [f32],
    /// A picture out of the middle of each of its videos so far, the first of them first, and how far into the song that was. Some in the middle
    /// are left out of a very long song's; how many it's really had is `takes`.
    pub stills: &'a [(Rc<Sheet>, f32)],
    pub takes: usize,
    /// How long it was quiet before the song began, in seconds, if it was.
    pub silence: Option<f32>,
    /// The names of the days, today's first.
    pub days: [&'a str; 5],
}

impl News<'_> {
    /// From 0 up to 1, by the play and `what`: the same all through it.
    pub fn chance(&self, what: u32) -> f32 {
        chance(self.seed, what)
    }
}

pub(super) trait Show {
    /// Whether there's enough known for it to be on.
    fn can(&self, news: &News) -> bool;
    /// When it is, in seconds from the cut, the moment one video gives way to the next: 1.6 before that at the most, and 7.6 after. (Halftime's
    /// moment is the middle of the song, with the same video on either side; the headlines', the song's end, six seconds before which they
    /// begin.)
    fn span(&self, news: &News) -> Span;
    /// A picture of it, `t` seconds after the cut. While it covers the picture, every pixel's to be drawn; otherwise the video's under it.
    fn draw(&mut self, s: &mut Stage, camera: &mut Camera, t: f32, news: &News);
}

/// How long a board's up, and how far into it a set's (`Stage::small`) has drawn itself up and holds still, in seconds.
pub(super) const UP: f32 = 9.0;
pub(super) const SET_UP: f32 = 1.6;

/// What a board goes by.
pub(super) struct Today<'a> {
    /// The date, in figures, the way Windows is set to write it.
    pub date: &'a str,
    /// Which of the times it's been up this is, for whatever varies.
    pub turn: u32,
}

pub(super) trait Board {
    /// All of the picture, `t` seconds since it came up, of its nine. On a set it's drawn until `SET_UP`, and what it is then is what it is
    /// until the next: at its best by then, and without its words, which go over it in the set's own pixel letters, low on the left.
    fn draw(&mut self, s: &mut Stage, camera: &mut Camera, t: f32, today: &Today);
}
