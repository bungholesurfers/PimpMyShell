//! What a place does for pH1: a video in three dimensions, 24 seconds of it, with mice (live.rs films it). What it's told is `Go`, what it has
//! to do is `Place`; and the three mice who are in all of them are here, to be the same three wherever they turn up.

use pms_draw::solid::{Rgb, V3};

use super::cue::Cue;
use super::house::Mark;
use super::live::Camera;
use super::moves::Dancer;
use crate::feed::motion::Stage;
use crate::feed::motion::ease::chance;
use crate::mice::{FUR, Prop};

/// What a place goes by, for a picture.
pub(super) struct Go<'a> {
    pub cue: &'a Cue,
    /// The song's name, and who it's by: either can be long, in letters of any kind, or missing.
    pub title: &'a str,
    pub artist: &'a str,
    /// How many seconds into the video it is, of its 24.
    pub at: f32,
    /// How long a beat is, in seconds.
    pub beat: f32,
    /// How much has been going on lately, 0 to 1: the loudness, slowly.
    pub heat: f32,
    /// How long ago the song stopped dead, in seconds, if it did: there was a kick on most of its beats, and then none for two. None again as
    /// the next one falls.
    pub stopped: Option<f32>,
    /// This play: whatever varies from one to the next goes by it (`Go::chance`), so that a set and the pop-out vary alike.
    pub seed: u32,
    /// Whether this is the one that may say IT'S OVER.
    pub over: bool,
    /// The hand of the house whose song it is, for a sign that's its own: a drum's skin, a banner.
    pub mark: Mark,
}

impl Go<'_> {
    /// From 0 up to 1, by the play and `what`: the same all through it.
    pub fn chance(&self, what: u32) -> f32 {
        chance(self.seed, what)
    }

    /// The song's beats, as one number that goes on.
    pub fn beats(&self) -> f32 {
        (self.cue.beat % 4096) as f32 + self.cue.far
    }

    /// Seconds, on a clock that goes on whatever the song does.
    pub fn clock(&self) -> f32 {
        (self.cue.t % 3600.0) as f32
    }
}

pub(super) trait Place {
    /// Its video begins again, from the top: another play.
    fn begin(&mut self, seed: u32);
    /// A picture of it, onto `s`; and how much the house is to leave it alone (0, not at all; 1, altogether, for its one best picture).
    fn draw(&mut self, s: &mut Stage, camera: &mut Camera, go: &Go) -> f32;
}

/// The color of the sweatband that's nobody's but Dennis's.
pub(super) const BAND: Rgb = [252, 188, 32];

/// Dennis: gray, always in a sweatband, keen, and a beat out. Whoever in a crowd does something else than the rest is him.
pub(super) fn dennis(at: V3, facing: f32) -> Dancer {
    Dancer { at, facing, fur: FUR, scale: 1.0, late: 1.0, heart: 1.15, blink: 2.3, props: vec![Prop::Sweatband(BAND)] }
}

/// Walt: charcoal, half as big again as anybody, and on bass. Only his hands move.
pub(super) fn walt(at: V3, facing: f32) -> Dancer {
    Dancer { at, facing, fur: [58, 54, 60], scale: 1.45, late: 0.0, heart: 0.12, blink: 4.4, props: Vec::new() }
}

/// Dot: white, small, and on the drums. When the song stops her sticks go up, and stay up until it's back.
pub(super) fn dot(at: V3, facing: f32) -> Dancer {
    Dancer { at, facing, fur: [242, 240, 236], scale: 0.72, late: 0.0, heart: 1.2, blink: 1.1, props: Vec::new() }
}
