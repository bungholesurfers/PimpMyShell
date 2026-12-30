//! THE CORNELL BOX: Jetsung Wang's music video, live on BAD MONEY, after RAY SEX in THE INTERVIEW (interview.rs): "I'M A LIVIN'
//! IN A CORNELL BOX", sung inside a Cornell box built as a stage, whose walls fall away two-thirds in, into a dark arena where he
//! DJs while SAMUEL ALTERNATE (of OPENAIDS) and DARIUS AMADEUS (of MISANTHRO, a non-profit) preach AI's doom from pulpits and a
//! house of mice answers them. A parody: the preachers are caricatures under names of our own, drawn as cartoons, and the mice,
//! the art and every word said or sung are ours. P&D has no sound: the
//! words are karaoke, lit up in time.
//!
//! The clock is the song's: 120 beats a minute, a bar of four (`BAR`), `LONG` in all, the box's walls falling at `TURN`.
//!
//! - timeline.rs: what happens when: the shots, everybody's moves, the captions and the light's cues.
//! - its mice are the channels' own (crate::mice).
//! - scene.rs: a moment of it drawn: the sets (pms-livinginabox's `musical`), the people, the mice and the light, on the graphics
//!   card or the processor.
//!
//! The box's light is baked on the viewer's PC, by NOVIDEO, as its room is (novideo.rs); till it is, the box is drawn as RAY SEX
//! OFF draws its room.


pub(super) mod captions;
pub(super) mod fx;
pub(super) mod scene;
pub(super) mod timeline;

use super::draw::{Img, Rgb};
pub(super) use crate::mice::{Detail, Grip, Leg, Mouse, Prop, Squeak, cast, paws};
use super::package::Lay;
use super::show::{Episode, Look};
use super::studio::Studio;
use pms_draw::solid::{Cam, Mesh, Spot};

/// A beat, a bar, the whole of it, and when the box's walls fall, in ms.
pub(super) const BEAT: i64 = 500;
pub(super) const BAR: i64 = 4 * BEAT;
pub(super) const LONG: i64 = 152_000;
pub(super) const TURN: i64 = 100_000;

/// Where the set's moving parts are, 0 to 1 each: the side walls fallen outward, the back wall and the ceiling flown up, the
/// blocks sunk, the booth risen, each pulpit risen (Samuel's, Darius's), the box's cracks open; and the teapot, on its block (0)
/// or in Jetsung's hands (1: the set's hidden, the people's mesh has the one he holds).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Set {
    pub sides: f32,
    pub back: f32,
    pub ceiling: f32,
    pub blocks: f32,
    pub booth: f32,
    pub pulpits: [f32; 2],
    pub cracks: f32,
    pub teapot: f32,
}

/// The light at a moment: each of the box's six baked layers' color and level (in timeline/light.rs's order, `KD` first; 0, off), the
/// arena's spots (24 at most, solid's `SPOTS`) and which of them shine through the haze, the haze's thickness, and the LED walls.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Light {
    pub layers: [[f32; 3]; 6],
    pub spots: Vec<Spot>,
    pub beams: Vec<usize>,
    pub haze: f32,
    pub led: Led,
}

/// The LED walls: how bright, what they show, and the color words are lettered in ([0, 0, 0]: the walls' own).
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Led {
    pub level: f32,
    pub show: LedShow,
    pub tint: Rgb,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) enum LedShow {
    /// Dark.
    #[default]
    Off,
    /// His face, live, as a camera on him has it (IMAG), at the walls' resolution.
    Face,
    /// Words, ten letters a line at a dot an LED.
    Words(String),
    /// GEMM's matrices raining.
    Matrix,
}

/// A moment of it, for scene.rs to draw: the camera, the set's moving parts, the light, the people (Jetsung, his singers, the
/// preachers: built by timeline.rs) and the mice; and what the shot does besides (scene.rs draws its lens, its fog, and the
/// whole shot in one depth pass).
pub(super) struct Moment<'a> {
    pub ms: i64,
    pub cam: Cam,
    pub set: Set,
    pub light: Light,
    pub people: &'a Mesh,
    pub mice: &'a [Mouse],
    pub fx: timeline::Fx,
}

/// What timeline.rs stages for a moment, owning what `Moment` borrows; and where the shot wants its words.
pub(super) struct Staged {
    pub cam: Cam,
    pub set: Set,
    pub light: Light,
    pub people: Mesh,
    pub mice: Vec<Mouse>,
    pub words: Place,
    pub fx: timeline::Fx,
}

/// Where a shot has the karaoke: at the bottom (the last line's foot `lay.said()` above the picture's), at the top (under the
/// LIVE? bug), centred on a height (a fraction of the rows: on the censor bar's projection, say), or nowhere.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) enum Place {
    #[default]
    Bottom,
    Top,
    At(f32),
    Hidden,
}

impl Staged {
    pub(super) fn moment(&self, ms: i64) -> Moment<'_> {
        Moment { ms, cam: self.cam, set: self.set, light: self.light.clone(), people: &self.people, mice: &self.mice, fx: self.fx }
    }
}

/// How often it's drawn on a set, `s` ms in: the people move at 20 a second, as the strut's do; the stamps slam at 30. In the
/// Media Pimper's card it's all at 60 (show.rs's `pace`).
pub(super) fn pace(s: i64) -> u32 {
    if captions::slamming(s) { 30 } else { 20 }
}

/// It fills the screen, a music video's: no ticker, no bug; the package's LIVE? (TAPE) up as it starts; and the shot's jolts.
pub(super) fn look(s: i64, ep: &Episode, lay: &Lay) -> Look {
    let jolt = timeline::fx(s, ep.seed, lay.fine()).shake.map_or((0, 0), |ago| super::mograph::shake(ago, 2 * lay.u, 140, ep.seed ^ (s as u32 / 140)));
    Look { ticker: false, top_bar: false, live: (4000..16_000).contains(&s), bug: false, shake: jolt, sink: 0 }
}

/// Draws it, `s` ms in, into the rows above `rows`: the moment staged, drawn (on the graphics card where `plates` has one), and
/// the words over it.
pub(super) fn draw(lay: &Lay, ep: &Episode, img: &mut Img, s: i64, rows: i32, plates: &mut Studio) {
    let (w, h) = (lay.w.max(1) as usize, rows.max(1) as usize);
    let staged = timeline::at(s, ep.seed, w, h, lay.fine());
    scene::render(img, lay, rows, &staged.moment(s), plates);
    fx::post(img, rows, s, &staged.fx);
    captions::over(img, lay, s, rows, staged.words);
}
