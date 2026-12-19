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
//! - cast.rs: the mice, built for a pose (`Squeak`) at a level of detail.
//! - scene.rs: a moment of it drawn: the sets (pms-livinginabox's `musical`), the people, the mice and the light, on the graphics
//!   card or the processor.
//!
//! The box's light is baked on the viewer's PC, by NOVIDEO, as its room is (novideo.rs); till it is, the box is drawn as RAY SEX
//! OFF draws its room.


pub(super) mod captions;
pub(super) mod cast;
pub(super) mod fx;
pub(super) mod scene;
pub(super) mod timeline;

use super::draw::{Img, Rgb};
use super::package::Lay;
use super::show::{Episode, Look};
use super::studio::Studio;
use pms_draw::solid::{Cam, Mesh, Spot, V3};

/// A beat, a bar, the whole of it, and when the box's walls fall, in ms.
pub(super) const BEAT: i64 = 500;
pub(super) const BAR: i64 = 4 * BEAT;
pub(super) const LONG: i64 = 152_000;
pub(super) const TURN: i64 = 100_000;

/// A mouse's pose (`Squeak`), in its own space as the people's: feet at y 0, facing -z, +x its left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Squeak {
    /// Where it stands, which way it faces (0, the camera's -z; pi, upstage), how far it's tipped back and listed sideways.
    pub at: V3,
    pub facing: f32,
    pub tip: f32,
    pub list: f32,
    /// Off the floor (m), and squashed (1 at rest, under 1 wide, over 1 tall; x and z by 1 / its square root).
    pub hop: f32,
    pub squash: f32,
    /// The body about the waist: forward, sideways, turned.
    pub bend: f32,
    pub sway: f32,
    pub twist: f32,
    /// The head about the neck.
    pub nod: f32,
    pub yaw: f32,
    pub tilt: f32,
    /// Ears (+1 pricked, -1 drooped), jaw open (0 to 1), eyes shut (0 to 1).
    pub ears: f32,
    pub jaw: f32,
    pub blink: f32,
    /// Each hand's target from its shoulder, and the pole its elbow bends toward (IK); left, right.
    pub arms: [(V3, V3); 2],
    pub grips: [Grip; 2],
    pub legs: [Leg; 2],
    /// The tail's sway, and the whole mouse's size (1: 1.10 m to the ears).
    pub tail: f32,
    pub scale: f32,
}

/// A leg, by forward kinematics: swung forward, splayed out, the knee bent, the toes tapped down (radians).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Leg {
    pub swing: f32,
    pub splay: f32,
    pub knee: f32,
    pub tap: f32,
}

/// What a hand's doing: as the people's, and the mouse's own call (thumb and little finger out).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) enum Grip {
    #[default]
    Open,
    Fist,
    Point,
    /// Fingers up, its broad side facing this way.
    Palm(V3),
    Call,
}

/// How much of a mouse is built: a hero all of it, the crowd's back rows a cut-out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Detail {
    Hero,
    Chorus,
    Front,
    Crowd,
    CutOut,
}

/// What a mouse has on or in its hands (cast.rs may add to these).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Prop {
    Mic,
    Baton,
    Bass,
    Headphones,
    HardHat,
    BowTie,
    /// Its top hat, and how far off its head it is, in cm: tossed up, it turns over as it goes.
    TopHat(u8),
    /// The deacon's little black waistcoat; the conductor's tailcoat and shirt front.
    Waistcoat,
    Tailcoat,
    /// H2's lime cap; the organ mouse's round dark glasses.
    Cap,
    Glasses,
    /// An usher's collection plate (in its right hand), and the coal it comes back full of.
    Plate,
    Coal,
    /// The crowd's: a hand-fan, a phone filming (its screen lit), LATE's backpack, SLEEPER's nightcap, BIG's sweatband, PHONE's
    /// mini black jacket and quiff.
    Fan,
    Phone,
    Backpack,
    Nightcap,
    Sweatband,
    Jacket,
    /// A miner's pick, held in its right hand (the crowd mimes with it at COAL MINES).
    Pickaxe,
}

/// A mouse at a moment: its pose, its fur (the usual grey, or an odd one out's), how much of it's built, and what it has.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Mouse {
    pub pose: Squeak,
    pub fur: Rgb,
    pub detail: Detail,
    pub props: Vec<Prop>,
}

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

/// How often it's drawn, `s` ms in: the people move at 20 a second, as the strut's do; the stamps slam at 30.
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
