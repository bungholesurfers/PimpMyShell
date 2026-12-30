//! solid.rs's 3D on the graphics card: what solid draws, drawn the way it draws it (faces culled by the way they say they face,
//! lit flat, perspective-correct, a z-buffer where the first drawn wins a tie, outlines where one outlined thing meets another,
//! balls hidden by what's nearer at their middle, passes over the whole picture, all at twice the screen's size and halved), by
//! shaders (gpu3d.hlsl), and read back where solid's picture would have gone: what's done to the picture after that stays as it is.
//! Its pixels aren't solid's to the bit (edges are filled by Direct3D's rule, not solid's, and floats round as they will), but
//! they look the same.
//!
//! Two programs draw with it, each with its own part of the shaders before the drawing they share: its textures' twins and
//! `texel`, and what it paints behind everything itself, `backdrop`.
//! - **P&D's feed** draws its studio and the interview's people so (money/studio.rs, through a `Plate`): the room painted behind,
//!   the set handed to the device once and kept there, the cast over it, outlined, through the lens's fisheye and halved.
//! - **PTV's bumps, shows and ads** on Number One's feed (iss/gpu.rs): what a frame of solid's was asked to do over its background
//!   (solid.rs's `Op`), handed over whole as `Step`s when it's halved (card.rs), the busiest backgrounds painted by the shaders.
//!
//! The sets stay on solid, their pictures too small for a graphics card to save anything on.
//!
//! It draws on the device the sets and the feed's surface present with, as gpu.rs has every renderer do (`Life`): never one of
//! its own, never waiting with the device's lock held. A picture that isn't ready in time isn't waited for (`Drawn::Late`): the
//! one before stays, or solid draws it. solid draws, for the same moment, what it can't: with no device or a software one, while
//! its shaders compile, with a texture it has no twin of, and for a while after anything fails.

use std::sync::Arc;
use std::time::{Duration, Instant};

use windows::Win32::Graphics::Direct3D::{D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST, D3D_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP};
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_D32_FLOAT, DXGI_FORMAT_R8_UINT, DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_FORMAT_R16_UINT, DXGI_FORMAT_R32_FLOAT, DXGI_FORMAT_R32_UINT, DXGI_FORMAT_R32G32_FLOAT, DXGI_FORMAT_R32G32_SINT, DXGI_FORMAT_R32G32B32_FLOAT, DXGI_FORMAT_R32G32B32A32_FLOAT, DXGI_FORMAT_R32G32B32A32_UINT};
use windows_core::PCSTR;

use crate::gpu::{Life, OnCard, Shaders, Wait, as_bytes, buffer, mapped, pixel_shader, target, texture, vertex_shader, view};
use crate::light::{self, ATLAS_W, Baked};
use crate::solid::{BEAMS, CASTS, Cam, Ctx, Effect, Face, LIGHT_SHEET, LIMBS, NEAR, Rgb, SHEETS, SPOTS, Sheet, Sheets, Takes, Tex, beam_box, bend_of, lit3, rig, shade3, shade_box};
use crate::straight::Gpu;

/// How long a picture's waited for, after it's handed over, before the one before (or solid's) is shown instead.
const WAIT: Duration = Duration::from_millis(40);
/// In a test it's drawn by WARP, on processors every other test is busy on too, where a picture can take longer than a frame: a
/// late one would leave the picture before it to be compared against solid's of this one.
const WAIT_IN_A_TEST: Duration = Duration::from_secs(10);

/// The shaders' entry points and what they're compiled for: Direct3D 10's, which any graphics card Windows 11 runs on has.
const STAGES: [(&str, &str); 9] = [
    ("whole_vs", "vs_4_0"),
    ("start_ps", "ps_4_0"),
    ("face_vs", "vs_4_0"),
    ("face_ps", "ps_4_0"),
    ("spot_vs", "vs_4_0"),
    ("spot_ps", "ps_4_0"),
    ("outline_ps", "ps_4_0"),
    ("effect_ps", "ps_4_0"),
    ("halve_ps", "ps_4_0"),
];

/// What comes before every program's own part of the shaders: the constants (as `DrawConsts`, `FrameConsts` and `PassConsts`
/// have them, which this has to match), and what turns a color's number (0xRRGGBB) into it.
const HEADER: &str = "cbuffer Draw : register(b1) {\n    float4 Eye;\n    float4 Right;\n    float4 Up;\n    float4 Ahead;\n    float4 Proj;\n    float4 Shift;\n    float Ct, Cfill, Cwave, Cspray;\n    float Cdrips, Ctank, Cshadow_x, Cshadow_r;\n    int Cf, Cshadow, Cpad0, Cpad1;\n    float4 Spots[96];\n    int4 SpotN;\n    float4 RigCube[6];\n    float4 RigKey[2];\n};\ncbuffer Frame : register(b2) {\n    float4 Size;\n    uint4 Words[9];\n    int4 PaintI;\n    float4 PaintF;\n    float4 PaintR;\n    float4 PaintU;\n    float4 PaintA;\n    float4 PaintE;\n    int4 Behind;\n    float4 Finish;\n    float4 PaintG;\n    float4 PaintH;\n    float4 PaintJ;\n};\ncbuffer Over : register(b3) {\n    float4 PassF;\n    float4 PassG;\n    int4 PassI;\n    float4 PassH[768];\n};\nfloat3 unpacked(uint c) {\n    return float3((c >> 16) & 255, (c >> 8) & 255, c & 255);\n}\n";

/// solid's numbers the drawing's shaders share: an LED's dot (`LED_DOT` and the rest), how the sheets keep light, and how bodies'
/// shadows are laid out in a pass's rows and drawn (`SHADES_CASTS` and the rest).
fn numbers() -> String {
    let [r, g, b] = crate::solid::LED_GAP;
    format!(
        "static const float LED_DOT = {:?};\nstatic const float LED_ROUND = {:?};\nstatic const float3 LED_GAP = float3({r}, {g}, {b});\nstatic const float SHEET_LIGHT = {:?};\nstatic const uint LIGHT_SHEET = {};\nstatic const int SHADES_CASTS = {SHADES_CASTS};\nstatic const int CAST_ROWS = {CAST_ROWS};\nstatic const int SHADES_ENDS = {SHADES_ENDS};\nstatic const int SHADES_THICK = {SHADES_THICK};\nstatic const float ON_IT = {:?};\nstatic const float SHADE_GAMMA = {:?};\nstatic const float UNDRAWN = {:?};\n",
        crate::solid::LED_DOT,
        crate::solid::LED_ROUND,
        crate::solid::SHEET_LIGHT,
        LIGHT_SHEET,
        crate::solid::ON_IT,
        crate::solid::SHADE_GAMMA,
        crate::solid::UNDRAWN
    )
}

/// How many of the shader's own numbers a plate hands it (four to each): P&D's words.
pub const EXTRA: usize = 8;

/// How a picture went.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Drawn {
    /// It's drawn.
    Fresh,
    /// The graphics card hadn't finished it in time: the picture's as it was.
    Late,
    /// It can't be drawn here now: solid's to draw it.
    No,
}

/// What a renderer draws with: its own part of the shaders (its helpers, its textures' twins, `texel` and `backdrop`), its name
/// (for the file its shaders are kept in), what it draws as the log says it, and which of solid's textures each of the shader's
/// is, by number (0 being none).
pub struct Program {
    pub name: &'static str,
    pub who: &'static str,
    pub hlsl: String,
    pub textures: Vec<(Tex, u32)>,
}

/// What's behind everything in a picture.
#[derive(Clone, Copy)]
pub enum Back<'a> {
    /// What solid painted, each pixel of the picture's.
    Painted(&'a [Rgb]),
    /// A picture the screen's size (BGRA, as money's `Img`), a pixel of it four of the picture's.
    Picture(&'a [u8]),
    /// What the program's `backdrop` paints, told this.
    Backdrop(Backdrop),
}

/// What a program's `backdrop` is told (the shaders' `PaintI` and the rest).
#[derive(Clone, Copy, Default)]
pub struct Backdrop {
    pub i: [i32; 4],
    pub f: [f32; 4],
    pub r: [f32; 4],
    pub u: [f32; 4],
    pub a: [f32; 4],
    pub e: [f32; 4],
    pub g: [f32; 4],
    pub h: [f32; 4],
    pub j: [f32; 4],
}

/// A picture a program's `backdrop` samples (PTV's Earth, iss/earth.rs): a cube map `size` across each face, block-compressed as
/// `format` has it, each face's `levels` sizes after one another from the biggest (`bytes`, as its file has them). Handed to the
/// device as it is, the first time a picture wants it (`Job::maps`), and bound from register t5 on, in the order given, with a
/// sampler that takes between texels and between sizes (s0).
#[derive(Clone, Copy)]
pub struct Map {
    pub size: u32,
    pub levels: u32,
    pub format: DXGI_FORMAT,
    pub bytes: &'static [u8],
}

/// How many maps a picture can have: registers t5 to t8, t9 being the picture that changes.
const MAP_SLOTS: usize = 4;

/// A picture a program's `backdrop` samples that changes now and then (PTV's clouds, iss/clouds.rs): one channel, a byte a texel,
/// each of its sizes after the biggest (width, height, texels). Handed to the device whenever its `stamp` is new, and bound at
/// register t9, with a sampler that wraps round across and stops at the top and bottom (s1).
pub struct Live {
    pub stamp: u64,
    pub levels: Vec<(u32, u32, Vec<u8>)>,
}

/// Where a program's backdrop gets its `Live` picture from, as it is now: none, when there isn't one (yet).
pub type LiveFrom = fn() -> Option<std::sync::Arc<Live>>;

/// What a picture's asked to do over what's behind it, in order: solid's `Op`, borrowed.
#[allow(clippy::large_enum_variant)]
pub enum Step<'a> {
    /// Faces as `cam` sees them (made for a picture its own size, or another, which it's moved to the middle of), lit with
    /// `ambient` of the light everywhere, their textures told `ctx`. `kept`: the same every picture, so handed to the device once
    /// and known again by where they are.
    Faces { faces: &'a [Face], cam: &'a Cam, ambient: f32, ctx: Box<Ctx>, kept: bool },
    /// A round spot, `r` across from its middle (`x`, `y`), over everything; a ball's hidden if what's at the pixel its middle's in
    /// is nearer than it is (`hidden`: that pixel, and how far the ball is).
    Spot { x: f32, y: f32, r: f32, col: Rgb, hidden: Option<(usize, usize, f32)>, each: bool },
    /// Balls by the thousand (dust, snow), each hidden as a `Spot`'s is: a `Step` for each would be megabytes a picture.
    Balls(Vec<Ball>),
    /// `col` where one outlined face meets another, `t` pixels thick.
    Outline { t: usize, col: Rgb },
    /// A pass over the whole picture.
    Effect(Effect),
}

/// A ball on a picture: where its middle is, how far across from there, how far off, and its color.
#[derive(Clone, Copy, Debug)]
pub struct Ball {
    pub x: f32,
    pub y: f32,
    pub r: f32,
    pub far: f32,
    pub col: Rgb,
}

/// A picture to draw: `rw` by `rh`, twice its `w` by `h` each way, what `steps` ask for over `back`, halved through a fisheye
/// that swells its middle `bend` (0, none; P&D's lens), the textures' words (`words`), nothing further than `far`.
pub struct Job<'a> {
    pub rw: usize,
    pub rh: usize,
    pub w: usize,
    pub h: usize,
    pub back: Back<'a>,
    pub steps: Vec<Step<'a>>,
    pub bend: f32,
    pub words: [[u32; 4]; 9],
    pub far: f32,
    /// Its backdrop, or its faces' textures, sample the program's maps (`Gpu3d::with_maps`).
    pub maps: bool,
}

/// Where a picture goes, `w` by `h`: BGRA, rows end to end; or solid's colors, onto the end.
pub enum Out<'a> {
    Bgra(&'a mut [u8]),
    Rgb(&'a mut Vec<Rgb>),
}

// --- P&D's plates -------------------------------------------------------------------------------------------------------------

/// What's behind everything on a plate.
pub enum Under<'a> {
    /// What the studio's `backdrop` paints: the room seen through the plate's camera at the screen's size, a pixel of the screen
    /// four of the plate's, `step` being a pixel's width there, as the camera has it.
    Room { step: f32 },
    /// A picture the screen's size (BGRA, as money's `Img`), a pixel of it four of the plate's.
    Picture(&'a [u8]),
}

/// How far a face of P&D's may be and still be drawn: further than anything in a room.
pub const ROOM_FAR: f32 = 500.0;

/// A picture of P&D's to draw: the screen's `w` by `h`, drawn twice that each way and halved.
pub struct Plate<'a> {
    pub w: usize,
    pub h: usize,
    pub under: Under<'a>,
    /// What doesn't move, drawn first: handed to the device once, and known again by where it is.
    pub fixed: &'static [Face],
    /// What does, drawn over it: handed over every time.
    pub faces: &'a [Face],
    /// The camera, for a picture twice the screen's size each way.
    pub cam: &'a Cam,
    pub ambient: f32,
    /// How thick the outlines are, in the plate's pixels (0, none).
    pub ink: u32,
    /// The fisheye (0, none).
    pub fish: f32,
    /// What the shader's own part is told besides (the words on its textures).
    pub extra: [[u32; 4]; EXTRA],
}

impl Plate<'_> {
    /// As the drawing has it.
    fn job(&self) -> Job<'_> {
        let back = match self.under {
            Under::Room { step } => {
                let (eye, r, u, f, _) = self.cam.basis();
                let four = |v: [f32; 3]| [v[0], v[1], v[2], 0.0];
                Back::Backdrop(Backdrop { i: [1, 0, 0, 0], f: [step, 0.0, 0.0, 0.0], r: four(r), u: four(u), a: four(f), e: four(eye), ..Backdrop::default() })
            }
            Under::Picture(px) => Back::Picture(px),
        };
        let mut steps = Vec::with_capacity(3);
        for (faces, kept) in [(self.fixed, true), (self.faces, false)] {
            if !faces.is_empty() {
                steps.push(Step::Faces { faces, cam: self.cam, ambient: self.ambient, ctx: Box::default(), kept });
            }
        }
        if self.ink > 0 {
            steps.push(Step::Outline { t: self.ink as usize, col: [0, 0, 0] });
        }
        let mut words = [[0u32; 4]; 9];
        words[..EXTRA].copy_from_slice(&self.extra);
        Job { rw: self.w * 2, rh: self.h * 2, w: self.w, h: self.h, back, steps, bend: self.fish.max(0.0), words, far: ROOM_FAR, maps: false }
    }
}

// --- A renderer ---------------------------------------------------------------------------------------------------------------

/// Where a program's maps come from when they can change: which generation of them there is now, and the maps.
type MapsFrom = (fn() -> u64, fn() -> Vec<Map>);

/// solid's 3D on the graphics card, for one program, or not: whatever it holds of the device goes when this does.
pub struct Gpu3d {
    textures: Vec<(Tex, u32)>,
    /// The maps its backdrop samples, if it has any, and where its picture that changes comes from.
    maps: Vec<Map>,
    /// Where its maps come from, when they can change (the room Jetsung's jacket reflects, once it's traced): which generation of
    /// them there is now, and the maps; and which generation `maps` is.
    maps_from: Option<MapsFrom>,
    maps_of: u64,
    live: Option<LiveFrom>,
    life: Life<Drawing>,
    #[cfg(any(test, feature = "testing"))]
    fail_next: bool,
}

impl Gpu3d {
    /// One drawing `program`, its shaders kept in the folder the program gives (lib.rs's `Host`; in a test, nowhere).
    pub fn new(program: Program) -> Gpu3d {
        let (who, shaders, textures) = Gpu3d::parts(program);
        Gpu3d { textures, maps: Vec::new(), maps_from: None, maps_of: 0, live: None, life: Life::new(who, "drawn", shaders), #[cfg(any(test, feature = "testing"))] fail_next: false }
    }

    /// One drawing `program`, its shaders kept in `kept` (none: nowhere).
    #[cfg(any(test, feature = "testing"))]
    pub fn kept_in(program: Program, kept: Option<std::path::PathBuf>) -> Gpu3d {
        let (who, shaders, textures) = Gpu3d::parts(program);
        Gpu3d { textures, maps: Vec::new(), maps_from: None, maps_of: 0, live: None, life: Life::kept_in(who, "drawn", shaders, kept), fail_next: false }
    }

    /// The same, its backdrop sampling `maps` (the shaders' registers t5 on, in this order).
    pub fn with_maps(mut self, maps: Vec<Map>) -> Gpu3d {
        debug_assert!(maps.len() <= MAP_SLOTS);
        self.maps = maps;
        self
    }

    /// The same, its backdrop sampling the maps `maps` gives, taken again (and handed to the device again) whenever `generation`
    /// says they've changed.
    pub fn with_maps_from(mut self, generation: fn() -> u64, maps: fn() -> Vec<Map>) -> Gpu3d {
        (self.maps, self.maps_of, self.maps_from) = (maps(), generation(), Some((generation, maps)));
        self
    }

    /// The same, its backdrop sampling the picture `live` hands over too (register t9).
    pub fn with_live(mut self, live: LiveFrom) -> Gpu3d {
        self.live = Some(live);
        self
    }

    /// What it draws, as the log says it; its shaders (its own part, then the drawing); and its textures.
    fn parts(program: Program) -> (&'static str, Shaders, Vec<(Tex, u32)>) {
        let source = format!("{HEADER}{}{}\n{}", numbers(), program.hlsl, include_str!("gpu3d.hlsl"));
        (program.who, Shaders { name: program.name, source, stages: &STAGES }, program.textures)
    }

    /// Whether it can draw now (and if not, whatever it needs is seen to for later).
    pub fn ready(&mut self) -> bool {
        self.life.ready()
    }

    /// Whether it's made what it draws with on a device.
    pub fn is_ready(&self) -> bool {
        self.life.made_ref().is_some()
    }

    /// Something's gone wrong: solid draws for a while.
    pub fn fail(&mut self, why: &str) {
        self.life.fail(why);
    }

    /// What it draws, as the log says it.
    pub fn who(&self) -> &'static str {
        self.life.who()
    }

    /// Says `what` in the log, if it hasn't said `kind` of thing before.
    pub fn say(&mut self, kind: &'static str, what: impl FnOnce() -> String) {
        self.life.say(kind, what);
    }

    /// How much of the graphics card's memory it holds, in bytes.
    #[cfg(any(test, feature = "testing"))]
    pub fn memory(&self) -> usize {
        self.life.made_ref().map_or(0, OnCard::memory)
    }

    /// Draws `plate` into `out` (BGRA, `w` by `h`, rows end to end), if it can: what came of it. Its textures may sample the
    /// program's maps, if it has any (the studio's, the room Jetsung's jacket reflects).
    pub fn draw(&mut self, plate: &Plate, out: &mut [u8]) -> Drawn {
        if plate.w == 0 || plate.h == 0 || out.len() != plate.w * plate.h * 4 {
            return Drawn::No;
        }
        let job = Job { maps: !self.maps.is_empty(), ..plate.job() };
        self.job(&job, Out::Bgra(out))
    }

    /// Draws `job` into `out`, if it can: what came of it.
    pub fn job(&mut self, job: &Job, out: Out) -> Drawn {
        self.job_with(job, &[None; SHEETS], out)
    }

    /// Draws `job` into `out`, its faces taking what they take from `sheets` (solid's `Takes`), if it can: what came of it. Each
    /// sheet's handed to the device when its stamp's new. BGRA that isn't the picture's size, `w` by `h`, is solid's to draw into.
    pub fn job_with(&mut self, job: &Job, sheets: &Sheets<'_>, out: Out) -> Drawn {
        #[cfg(any(test, feature = "testing"))]
        if std::mem::take(&mut self.fail_next) {
            self.life.fail("as a test would have it");
            return Drawn::No;
        }
        if !self.life.ready() {
            return Drawn::No;
        }
        let who = self.life.who();
        // Its maps again, if they've changed: the device's copy of the old ones goes.
        let mut remap = false;
        if job.maps
            && let Some((generation, maps)) = self.maps_from
            && generation() != self.maps_of
        {
            (self.maps_of, self.maps, remap) = (generation(), maps(), true);
        }
        let Some(drawing) = self.life.made() else { return Drawn::No };
        if remap {
            drawing.maps = None;
        }
        let live = if job.maps { self.live.and_then(|from| from()) } else { None };
        match drawing.draw(job, &self.textures, &self.maps, live.as_deref(), sheets, out) {
            Ok(true) => {
                let mb = drawing.memory() as f64 / 1e6;
                self.life.say("drawn", || format!("TV: {who}: its first picture from the graphics card, which holds {mb:.1} MB of its memory for it"));
                Drawn::Fresh
            }
            Ok(false) => Drawn::Late,
            Err(Failed::Unknown) => {
                self.life.say("unknown", || format!("TV: a picture of {who} is drawn by the processor: it has a texture the graphics card's shader hasn't"));
                Drawn::No
            }
            Err(Failed::Too(what)) => {
                self.life.say("too", || format!("TV: a picture of {who} is drawn by the processor: {what}"));
                Drawn::No
            }
            Err(Failed::Gpu(e)) => {
                self.life.fail(&e);
                Drawn::No
            }
        }
    }
}

#[cfg(any(test, feature = "testing"))]
impl Gpu3d {
    /// One drawing on `gpu` (a test's), compiled into `kept`, if given, and ready to draw: false if it can't be.
    pub fn on(program: Program, gpu: Arc<Gpu>, kept: Option<std::path::PathBuf>) -> Gpu3d {
        let mut g = Gpu3d::kept_in(program, kept);
        g.life.give_device(Some(gpu));
        g.life.settle();
        g
    }

    /// Ready to draw, waiting for its shaders as long as they take: whether it is.
    pub fn warm(&mut self) -> bool {
        self.life.settle()
    }

    /// Its next picture fails, as a driver's going would have it.
    pub fn fail_next(&mut self) {
        self.fail_next = true;
    }

    pub fn backing_off(&self) -> bool {
        self.life.backing_off()
    }
}

// --- Drawing ------------------------------------------------------------------------------------------------------------------

/// Why a picture wasn't drawn.
enum Failed {
    /// A face has a texture the shader hasn't.
    Unknown,
    /// It's more than the shaders take.
    Too(String),
    /// The graphics card, its driver or Direct3D failed.
    Gpu(String),
}

impl From<windows_core::Error> for Failed {
    fn from(e: windows_core::Error) -> Failed {
        Failed::Gpu(e.to_string())
    }
}

impl From<String> for Failed {
    fn from(e: String) -> Failed {
        Failed::Gpu(e)
    }
}

/// A corner of a face, as the shader's handed it: see gpu3d.hlsl's `Corner`, which this has to match.
#[repr(C)]
#[derive(Clone, Copy)]
struct Corner {
    p: [f32; 3],
    uvo: [f32; 4],
    ok: [f32; 2],
    n: [f32; 3],
    first: [f32; 3],
    info: [u32; 4],
    param: [i32; 2],
    /// Its face's light, in each of red, green and blue (solid's `lit3`): what a texture's multiplied by.
    k3: [f32; 3],
    /// A bent face's ways its normal leans across its u and its v (solid's `bend_of`); nothing for another.
    tu: [f32; 3],
    tv: [f32; 3],
}

/// What a face takes besides (solid's `Takes`), as a corner's `info.y` carries it over its texture's number: from bit 16, which
/// (`TAKES_BENT` and the rest); from bit 20, which sheet; bit 24, as LEDs.
const TAKES_BENT: u32 = 1;
const TAKES_MAPPED: u32 = 2;
const TAKES_SHOWS: u32 = 3;

/// A spot or a ball, as the shader's handed it: gpu3d.hlsl's `Spot`.
#[repr(C)]
#[derive(Clone, Copy)]
struct SpotIn {
    mid: [f32; 4],
    info: [u32; 4],
}

/// The top of a face's id in `Corner::info`: it's in the reach of lights that move, and lit in the shader (gpu3d.hlsl's `face_ps`).
const LAMPED: u32 = 1 << 31;
/// How many rows of more a pass has (`PassConsts::h`, the shaders' `PassH`); and where a shadows pass's casts (`CAST_ROWS` rows
/// each), its limbs' ends and their thickness begin in them (gpu3d.hlsl's effect 8).
const PASS_ROWS: usize = 768;
const SHADES_CASTS: usize = 4;
const CAST_ROWS: usize = 7;
const SHADES_ENDS: usize = SHADES_CASTS + CAST_ROWS * CASTS;
const SHADES_THICK: usize = SHADES_ENDS + LIMBS;
const _: () = assert!(SHADES_THICK + LIMBS <= PASS_ROWS && PASS_ROWS == 768, "the shaders' PassH (HEADER) has 768 rows");
// The shaders' `Spots`, four rows a spot.
const _: () = assert!(SPOTS * 4 == 96);

/// What a draw's faces are drawn with: the shaders' `Draw`.
#[repr(C)]
#[derive(Clone, Copy)]
struct DrawConsts {
    eye: [f32; 4],
    right: [f32; 4],
    up: [f32; 4],
    ahead: [f32; 4],
    proj: [f32; 4],
    shift: [f32; 4],
    ctx: [f32; 4],
    ctx2: [f32; 4],
    ctxi: [i32; 4],
    /// Lights that move (solid's `Lamps`): four rows each, where it is and its reach, which way it points and its edge, its light
    /// and where it's full, how fast it fades; and how many there are.
    spots: [[f32; 4]; SPOTS * 4],
    spot_n: [i32; 4],
    /// The light round the draw as its bent faces take it (solid's `Rig`): each of the six ways', and the two straight on, each
    /// its way and how bright.
    rig_cube: [[f32; 4]; 6],
    rig_key: [[f32; 4]; 2],
}

impl Default for DrawConsts {
    fn default() -> DrawConsts {
        DrawConsts { eye: [0.0; 4], right: [0.0; 4], up: [0.0; 4], ahead: [0.0; 4], proj: [0.0; 4], shift: [0.0; 4], ctx: [0.0; 4], ctx2: [0.0; 4], ctxi: [0; 4], spots: [[0.0; 4]; SPOTS * 4], spot_n: [0; 4], rig_cube: [[0.0; 4]; 6], rig_key: [[0.0; 4]; 2] }
    }
}

/// The picture's: its size and the screen's, the words its textures spell, what's painted behind it all, which of the three's
/// behind it (`Back`: 0, what solid painted; 1, the picture; 2, the backdrop), and the fisheye it's halved through.
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct FrameConsts {
    size: [f32; 4],
    words: [[u32; 4]; 9],
    paint_i: [i32; 4],
    paint_f: [f32; 4],
    paint_r: [f32; 4],
    paint_u: [f32; 4],
    paint_a: [f32; 4],
    paint_e: [f32; 4],
    behind: [i32; 4],
    finish: [f32; 4],
    paint_g: [f32; 4],
    paint_h: [f32; 4],
    paint_j: [f32; 4],
}

/// A pass's own numbers: the shaders' `Over`.
#[repr(C)]
#[derive(Clone, Copy)]
struct PassConsts {
    f: [f32; 4],
    g: [f32; 4],
    i: [i32; 4],
    /// More, for a pass that wants them: the camera and beams of a haze (`Effect::Haze`'s, four rows a beam; `Effect::Beams`', five
    /// rows a beam, the last the part of the picture it's worked out on); bodies' shadows (`Effect::Shades`: `SHADES_CASTS` on,
    /// `CAST_ROWS` a cast, the last but one the part of the picture it's worked out on; `SHADES_ENDS` on, a limb's ends a row; from
    /// `SHADES_THICK`, two limbs' thickness and depth a row).
    h: [[f32; 4]; PASS_ROWS],
}

impl Default for PassConsts {
    fn default() -> PassConsts {
        PassConsts { f: [0.0; 4], g: [0.0; 4], i: [0; 4], h: [[0.0; 4]; PASS_ROWS] }
    }
}

/// Each corner's u and v across its face, as solid has them.
const UV: [[f32; 2]; 4] = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];

fn rgb(c: Rgb) -> u32 {
    u32::from(c[0]) << 16 | u32::from(c[1]) << 8 | u32::from(c[2])
}

/// `faces`' corners, four a face, lit with `ambient` of the light everywhere, onto `out`: or not, if one has a texture that isn't
/// in `textures`.
/// With the skate park's global illumination (`Ctx::gi`, the faces beginning with the park's), a face lit by its lightmap has its
/// color unlit and its map in `info.w` (skate/gi.rs's `FaceLight::packed`), and one that's not drawn covers nothing.
/// A face that takes more (solid's `Takes`) from what it has (`sheets`, which of them the draw's given) has its color unlit and
/// what it takes in `info.y`'s top; one that takes from a sheet it isn't given is drawn as if it didn't, as solid draws it.
/// What's kept on the device (`kept`) is lit by the lights that move wherever they are by then, so any there are, all of it's in
/// their reach.
fn corners(faces: &[Face], ambient: f32, ctx: &Ctx, textures: &[(Tex, u32)], sheets: [bool; SHEETS], kept: bool, out: &mut Vec<Corner>) -> Result<(), Failed> {
    out.reserve(faces.len() * 4);
    let gi = if ctx.gi != 0 { light::current() } else { None };
    for (n, f) in faces.iter().enumerate() {
        let map = gi.as_ref().and_then(|g| g.face(n)).filter(|_| f.mat.lit).map(|m| m.packed());
        let k3 = match (f.mat.lit, map) {
            (true, None) => lit3(f.n, ambient, ctx),
            _ => [1.0; 3],
        };
        let k = (k3[0] + k3[1] + k3[2]) / 3.0;
        let tex = match f.mat.tex {
            None => 0,
            Some(t) => textures.iter().find(|(known, _)| std::ptr::fn_addr_eq(*known, t)).map(|(_, id)| *id).ok_or(Failed::Unknown)?,
        };
        let takes = match f.mat.takes {
            _ if map.is_some() => 0,
            Takes::Bent(_) if f.mat.lit => TAKES_BENT << 16,
            Takes::Mapped if f.mat.lit && sheets[LIGHT_SHEET] => TAKES_MAPPED << 16,
            Takes::Shows { sheet, dots } if sheets.get(usize::from(sheet)).copied().unwrap_or(false) => TAKES_SHOWS << 16 | u32::from(sheet) << 20 | u32::from(dots) << 24,
            _ => 0,
        };
        let (tu, tv) = if takes >> 16 == TAKES_BENT { bend_of(f) } else { ([0.0; 3], [0.0; 3]) };
        // In the reach of lights that move, a face's lit in the shader, its color unlit (and the top of its id says so).
        let lamped = ctx.lamps.as_ref().is_some_and(|l| if kept { f.mat.lit && f.obj == f.pts } else { l.reach(f) != 0 });
        let color = if map.is_some() || lamped || takes != 0 { f.mat.color } else { shade3(f.mat.color, k3) };
        let info = [rgb(color), tex | takes, u32::from(f.id) | if lamped { LAMPED } else { 0 }, map.unwrap_or(0)];
        let gone = gi.as_ref().is_some_and(|g| g.hidden(n));
        for (i, uv) in UV.iter().enumerate() {
            let o = f.obj[i];
            let p = if gone { f.pts[0] } else { f.pts[i] };
            out.push(Corner { p, uvo: [uv[0], uv[1], o[0], o[1]], ok: [o[2], k], n: f.n, first: f.pts[0], info, param: f.mat.param, k3, tu, tv });
        }
    }
    Ok(())
}

/// What a draw's faces are drawn with: `cam`, made for a picture its own size, on a picture `rw` by `rh`, nothing further than
/// `far`; and `ctx` for their textures.
fn draw_consts(cam: &Cam, ambient: f32, ctx: &Ctx, rw: u32, rh: u32, far: f32) -> DrawConsts {
    let (eye, r, u, f, big_f) = cam.basis();
    let (cw, ch) = cam.size();
    let four = |v: [f32; 3]| [v[0], v[1], v[2], 0.0];
    let (sx, sr) = ctx.shadow.unwrap_or((0.0, 0.0));
    let mut spots = [[0.0f32; 4]; SPOTS * 4];
    let n = ctx.lamps.as_ref().map_or(0, |l| l.n);
    if let Some(l) = &ctx.lamps {
        for (i, s) in l.spots[..l.n].iter().enumerate() {
            spots[i * 4] = [s.at[0], s.at[1], s.at[2], s.reach];
            spots[i * 4 + 1] = [s.way[0], s.way[1], s.way[2], s.edge];
            spots[i * 4 + 2] = [s.rgb[0], s.rgb[1], s.rgb[2], s.full];
            spots[i * 4 + 3] = [s.fall, 0.0, 0.0, 0.0];
        }
    }
    let rigged = rig(ambient, ctx);
    DrawConsts {
        eye: four(eye),
        right: four(r),
        up: four(u),
        ahead: four(f),
        proj: [2.0 * big_f / rw as f32, 2.0 * big_f / rh as f32, NEAR, far],
        // Where the camera's middle is on the picture, if it was made for another size.
        shift: [cw / rw as f32 - 1.0, 1.0 - ch / rh as f32, 0.0, 0.0],
        ctx: [ctx.t, ctx.fill, ctx.wave, ctx.spray],
        ctx2: [ctx.drips, ctx.tank, sx, sr],
        ctxi: [ctx.f as i32, i32::from(ctx.shadow.is_some()), 0, 0],
        spots,
        spot_n: [n as i32, 0, 0, 0],
        rig_cube: rigged.cube.map(|c| [c[0], c[1], c[2], 0.0]),
        rig_key: rigged.keys.map(|(d, k)| [d[0], d[1], d[2], k]),
    }
}

/// What a picture's drawn on, at the biggest size asked for yet; and what only some pictures want, made the first time one does.
struct Targets {
    size: (u32, u32),
    colour: ID3D11Texture2D,
    colour_rt: ID3D11RenderTargetView,
    colour_view: ID3D11ShaderResourceView,
    ids_rt: ID3D11RenderTargetView,
    ids_view: ID3D11ShaderResourceView,
    depth: ID3D11DepthStencilView,
    halved: ID3D11Texture2D,
    halved_rt: ID3D11RenderTargetView,
    staging: ID3D11Texture2D,
    /// How far each pixel's surface is: for balls hidden by what's nearer, and fog.
    zs: Option<(ID3D11RenderTargetView, ID3D11ShaderResourceView)>,
    /// The colors as they were before a pass over them.
    before: Option<(ID3D11Texture2D, ID3D11ShaderResourceView)>,
    /// What solid painted behind it all, three bytes a pixel.
    bytes: Option<(ID3D11Texture2D, ID3D11ShaderResourceView)>,
    /// A picture the screen's size behind it all.
    picture: Option<(ID3D11Texture2D, ID3D11ShaderResourceView)>,
}

/// What a picture wants of `Targets` besides what every one does.
#[derive(Clone, Copy, Default)]
struct Wants {
    zs: bool,
    before: bool,
    bytes: bool,
    picture: bool,
}

/// A sheet on the device: its stamp and size, its texture and the view the shaders read it by.
struct SheetOn {
    stamp: u64,
    w: usize,
    h: usize,
    tex: ID3D11Texture2D,
    view: ID3D11ShaderResourceView,
}

/// Which faces were kept on the device, and lit how: where they are and how many.
type KeptKey = (usize, usize, KeptLit);

/// Some of them, on the device: which, their corners, how many faces, and which pictures they were handed over for and last in.
struct Kept {
    key: KeptKey,
    made: ID3D11Buffer,
    n: u32,
    since: u64,
    last: u64,
}

impl Kept {
    fn bytes(&self) -> usize {
        self.n as usize * 4 * size_of::<Corner>()
    }
}

/// How many pictures what's kept can be out of before it's let go (some ten seconds of them).
const KEPT_FOR: u64 = 600;

/// How many pictures what's kept is kept for at least: lit another way again before that (a light that comes up, or goes down), it's handed over with
/// what moves, picture by picture, instead of being made anew for each.
const KEPT_LONG: u64 = 30;

/// How much of what was kept can be let go before the driver's told to let go of it as well (`Gpu::trim`): it keeps the room for the next, hundreds of
/// MB of it as one place follows another.
const LET_GO: usize = 64 << 20;

/// How what's kept was lit: the light everywhere, the rest of the light (moon.rs's `Light::key`, or none) and the sheets it was
/// given, the park's lightmaps (`Ctx::gi`), and whether there are lights that move.
#[derive(Clone, Copy, PartialEq)]
struct KeptLit {
    ambient: u32,
    light: u64,
    gi: u32,
    lamps: bool,
}

/// Everything made on a device for drawing pictures, kept for as long as it's that device.
pub struct Drawing {
    gpu: Arc<Gpu>,
    vs: [ID3D11VertexShader; 3],
    ps: [ID3D11PixelShader; 6],
    face_layout: ID3D11InputLayout,
    spot_layout: ID3D11InputLayout,
    draw_cb: ID3D11Buffer,
    frame_cb: ID3D11Buffer,
    pass_cb: ID3D11Buffer,
    raster: ID3D11RasterizerState,
    depth_on: ID3D11DepthStencilState,
    depth_off: ID3D11DepthStencilState,
    /// Faces that are the same every picture, and how many pictures it's drawn.
    kept: Vec<Kept>,
    pictures: u64,
    /// How many bytes of what was kept have been let go since the driver was last told to.
    let_go: usize,
    /// The picture's other corners and spots, written each picture, and how many faces and spots they've room for.
    corners: Option<(ID3D11Buffer, u32)>,
    spots: Option<(ID3D11Buffer, u32)>,
    /// Each face's two triangles, (0, 1, 2) and (0, 2, 3) as solid fans them, for as many faces as are drawn at once.
    order: Option<(ID3D11Buffer, u32)>,
    targets: Option<Targets>,
    /// The program's maps on the device, the sampler they're read with, and how many bytes they are: made when a picture first
    /// wants them.
    maps: Option<(Vec<Option<ID3D11ShaderResourceView>>, ID3D11SamplerState, usize)>,
    /// The program's picture that changes, on the device: which (its stamp), its view, the sampler it's read with, and its bytes.
    live: Option<(u64, ID3D11ShaderResourceView, ID3D11SamplerState, usize)>,
    /// The skate park's global illumination on the device (skate/gi.rs): which bake's (its number), its atlas, its tiles' table, and
    /// the sampler the atlas is read with.
    gi: Option<(u32, ID3D11ShaderResourceView, ID3D11ShaderResourceView, ID3D11SamplerState)>,
    /// The sheets faces take from (solid's `Sheet`), by number: each one's stamp and size, and its texture and view.
    sheets: [Option<SheetOn>; SHEETS],
    wait: Wait,
    /// What was made for the last picture, kept for their room.
    scratch: Vec<Corner>,
    spotted: Vec<SpotIn>,
}

// The shaders, by where they are in `vs` and `ps`.
const WHOLE_VS: usize = 0;
const FACE_VS: usize = 1;
const SPOT_VS: usize = 2;
const START_PS: usize = 0;
const FACE_PS: usize = 1;
const SPOT_PS: usize = 2;
const OUTLINE_PS: usize = 3;
const EFFECT_PS: usize = 4;
const HALVE_PS: usize = 5;

/// What's handed to the graphics card in turn: faces (which, of the picture's corners, or the kept ones) and what they're drawn
/// with; a run of spots; an outline; a pass.
enum Pass {
    Faces { first: u32, n: u32, kept: Option<usize>, consts: Box<DrawConsts> },
    Spots { first: u32, n: u32 },
    Outline(PassConsts),
    Effect { consts: PassConsts, reads: bool },
}

impl OnCard for Drawing {
    fn make(gpu: Arc<Gpu>, blobs: &[Vec<u8>]) -> Result<Drawing, String> {
        let d = gpu.device();
        let made = (|| -> windows_core::Result<Drawing> {
            let none = windows_core::Error::empty;
            let vs = [vertex_shader(d, &blobs[0])?, vertex_shader(d, &blobs[2])?, vertex_shader(d, &blobs[4])?];
            let ps = [pixel_shader(d, &blobs[1])?, pixel_shader(d, &blobs[3])?, pixel_shader(d, &blobs[5])?, pixel_shader(d, &blobs[6])?, pixel_shader(d, &blobs[7])?, pixel_shader(d, &blobs[8])?];
            let element = |name: PCSTR, index: u32, format: DXGI_FORMAT, at: u32, instanced: bool| D3D11_INPUT_ELEMENT_DESC {
                SemanticName: name,
                SemanticIndex: index,
                Format: format,
                InputSlot: 0,
                AlignedByteOffset: at,
                InputSlotClass: if instanced { D3D11_INPUT_PER_INSTANCE_DATA } else { D3D11_INPUT_PER_VERTEX_DATA },
                InstanceDataStepRate: u32::from(instanced),
            };
            let faces = [
                element(windows_core::s!("POSITION"), 0, DXGI_FORMAT_R32G32B32_FLOAT, 0, false),
                element(windows_core::s!("TEXCOORD"), 0, DXGI_FORMAT_R32G32B32A32_FLOAT, 12, false),
                element(windows_core::s!("TEXCOORD"), 1, DXGI_FORMAT_R32G32_FLOAT, 28, false),
                element(windows_core::s!("NORMAL"), 0, DXGI_FORMAT_R32G32B32_FLOAT, 36, false),
                element(windows_core::s!("TEXCOORD"), 2, DXGI_FORMAT_R32G32B32_FLOAT, 48, false),
                element(windows_core::s!("TEXCOORD"), 3, DXGI_FORMAT_R32G32B32A32_UINT, 60, false),
                element(windows_core::s!("TEXCOORD"), 4, DXGI_FORMAT_R32G32_SINT, 76, false),
                element(windows_core::s!("TEXCOORD"), 6, DXGI_FORMAT_R32G32B32_FLOAT, 84, false),
                element(windows_core::s!("TEXCOORD"), 7, DXGI_FORMAT_R32G32B32_FLOAT, 96, false),
                element(windows_core::s!("TEXCOORD"), 8, DXGI_FORMAT_R32G32B32_FLOAT, 108, false),
            ];
            let spots = [element(windows_core::s!("POSITION"), 0, DXGI_FORMAT_R32G32B32A32_FLOAT, 0, true), element(windows_core::s!("TEXCOORD"), 0, DXGI_FORMAT_R32G32B32A32_UINT, 16, true)];
            let (mut face_layout, mut spot_layout) = (None, None);
            unsafe {
                d.CreateInputLayout(&faces, &blobs[2], Some(&mut face_layout))?;
                d.CreateInputLayout(&spots, &blobs[4], Some(&mut spot_layout))?;
            }
            let cb = |size: usize| buffer(d, size as u32, D3D11_USAGE_DEFAULT, D3D11_BIND_CONSTANT_BUFFER, 0, None);
            let mut raster = None;
            let rd = D3D11_RASTERIZER_DESC { FillMode: D3D11_FILL_SOLID, CullMode: D3D11_CULL_NONE, DepthClipEnable: true.into(), ..Default::default() };
            unsafe { d.CreateRasterizerState(&rd, Some(&mut raster))? };
            let (mut depth_on, mut depth_off) = (None, None);
            let on = D3D11_DEPTH_STENCIL_DESC { DepthEnable: true.into(), DepthWriteMask: D3D11_DEPTH_WRITE_MASK_ALL, DepthFunc: D3D11_COMPARISON_GREATER, ..Default::default() };
            let off = D3D11_DEPTH_STENCIL_DESC { DepthEnable: false.into(), DepthWriteMask: D3D11_DEPTH_WRITE_MASK_ZERO, DepthFunc: D3D11_COMPARISON_ALWAYS, ..Default::default() };
            unsafe {
                d.CreateDepthStencilState(&on, Some(&mut depth_on))?;
                d.CreateDepthStencilState(&off, Some(&mut depth_off))?;
            }
            Ok(Drawing {
                gpu: gpu.clone(),
                vs,
                ps,
                face_layout: face_layout.ok_or_else(none)?,
                spot_layout: spot_layout.ok_or_else(none)?,
                draw_cb: cb(size_of::<DrawConsts>())?,
                frame_cb: cb(size_of::<FrameConsts>())?,
                pass_cb: cb(size_of::<PassConsts>())?,
                raster: raster.ok_or_else(none)?,
                depth_on: depth_on.ok_or_else(none)?,
                depth_off: depth_off.ok_or_else(none)?,
                kept: Vec::new(),
                pictures: 0,
                let_go: 0,
                corners: None,
                spots: None,
                order: None,
                targets: None,
                maps: None,
                live: None,
                gi: None,
                sheets: [None, None, None],
                wait: Wait::new(&gpu)?,
                scratch: Vec::new(),
                spotted: Vec::new(),
            })
        })();
        made.map_err(|e| format!("its shaders and states: {e}"))
    }

    fn gpu(&self) -> &Arc<Gpu> {
        &self.gpu
    }

    fn memory(&self) -> usize {
        let targets = self.targets.as_ref().map_or(0, |t| {
            let (w, h) = (t.size.0 as usize, t.size.1 as usize);
            let (hw, hh) = (w.div_ceil(2), h.div_ceil(2));
            // Colors, ids, depth, and what only some pictures want; the halved picture and its readback, and a picture behind.
            let some = if t.zs.is_some() { 4 } else { 0 } + if t.before.is_some() { 4 } else { 0 } + if t.bytes.is_some() { 3 } else { 0 };
            w * h * (4 + 2 + 4 + some) + hw * hh * (4 * 2 + if t.picture.is_some() { 4 } else { 0 })
        });
        let corners = |faces: u32| faces as usize * 4 * size_of::<Corner>();
        targets
            + self.maps.as_ref().map_or(0, |(_, _, bytes)| *bytes)
            + self.live.as_ref().map_or(0, |(.., bytes)| *bytes)
            + self.kept.iter().map(Kept::bytes).sum::<usize>()
            + self.corners.as_ref().map_or(0, |(_, n)| corners(*n))
            + self.spots.as_ref().map_or(0, |(_, n)| *n as usize * size_of::<SpotIn>())
            + self.order.as_ref().map_or(0, |(_, n)| *n as usize * 6 * 4)
            + self.sheets.iter().flatten().map(|s| s.w * s.h * 8).sum::<usize>()
    }
}

impl Drawing {
    /// What's drawn on, at least `size`, made again bigger if it's bigger than it was; and what the picture `wants` besides.
    fn targets(&mut self, (rw, rh): (u32, u32), wants: Wants) -> windows_core::Result<()> {
        let d = self.gpu.device().clone();
        if self.targets.as_ref().is_none_or(|t| t.size.0 < rw || t.size.1 < rh) {
            let size = self.targets.as_ref().map_or((rw, rh), |t| (t.size.0.max(rw), t.size.1.max(rh)));
            self.targets = None;
            let both = D3D11_BIND_FLAG(D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0);
            let colour = texture(&d, size, DXGI_FORMAT_R8G8B8A8_UNORM, D3D11_USAGE_DEFAULT, both, 0)?;
            let ids = texture(&d, size, DXGI_FORMAT_R16_UINT, D3D11_USAGE_DEFAULT, both, 0)?;
            let depth = texture(&d, size, DXGI_FORMAT_D32_FLOAT, D3D11_USAGE_DEFAULT, D3D11_BIND_DEPTH_STENCIL, 0)?;
            let mut depth_view = None;
            unsafe { d.CreateDepthStencilView(&depth, None, Some(&mut depth_view))? };
            let half = (size.0.div_ceil(2), size.1.div_ceil(2));
            let halved = texture(&d, half, DXGI_FORMAT_B8G8R8A8_UNORM, D3D11_USAGE_DEFAULT, D3D11_BIND_RENDER_TARGET, 0)?;
            let staging = texture(&d, half, DXGI_FORMAT_B8G8R8A8_UNORM, D3D11_USAGE_STAGING, D3D11_BIND_FLAG(0), D3D11_CPU_ACCESS_READ.0 as u32)?;
            self.targets = Some(Targets {
                size,
                colour_rt: target(&d, &colour)?,
                colour_view: view(&d, &colour)?,
                colour,
                ids_rt: target(&d, &ids)?,
                ids_view: view(&d, &ids)?,
                depth: depth_view.ok_or_else(windows_core::Error::empty)?,
                halved_rt: target(&d, &halved)?,
                halved,
                staging,
                zs: None,
                before: None,
                bytes: None,
                picture: None,
            });
        }
        let Some(t) = &mut self.targets else { return Err(windows_core::Error::empty()) };
        let made = |size: (u32, u32), format: DXGI_FORMAT| -> windows_core::Result<(ID3D11Texture2D, ID3D11ShaderResourceView)> {
            let tex = texture(&d, size, format, D3D11_USAGE_DEFAULT, D3D11_BIND_SHADER_RESOURCE, 0)?;
            Ok((tex.clone(), view(&d, &tex)?))
        };
        if wants.zs && t.zs.is_none() {
            let both = D3D11_BIND_FLAG(D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0);
            let zs = texture(&d, t.size, DXGI_FORMAT_R32_FLOAT, D3D11_USAGE_DEFAULT, both, 0)?;
            t.zs = Some((target(&d, &zs)?, view(&d, &zs)?));
        }
        if wants.before && t.before.is_none() {
            t.before = Some(made(t.size, DXGI_FORMAT_R8G8B8A8_UNORM)?);
        }
        if wants.bytes && t.bytes.is_none() {
            t.bytes = Some(made((t.size.0 * 3, t.size.1), DXGI_FORMAT_R8_UINT)?);
        }
        if wants.picture && t.picture.is_none() {
            t.picture = Some(made((t.size.0.div_ceil(2), t.size.1.div_ceil(2)), DXGI_FORMAT_B8G8R8A8_UNORM)?);
        }
        Ok(())
    }

    /// `maps` on the device, each a cube map as its bytes have it, and the sampler they're read with.
    fn mapped(&self, maps: &[Map]) -> windows_core::Result<(Vec<Option<ID3D11ShaderResourceView>>, ID3D11SamplerState, usize)> {
        let d = self.gpu.device();
        let mut views = Vec::with_capacity(maps.len());
        let mut held = 0;
        for map in maps {
            let desc = D3D11_TEXTURE2D_DESC {
                Width: map.size,
                Height: map.size,
                MipLevels: map.levels,
                ArraySize: 6,
                Format: map.format,
                SampleDesc: windows::Win32::Graphics::Dxgi::Common::DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Usage: D3D11_USAGE_IMMUTABLE,
                BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
                CPUAccessFlags: 0,
                MiscFlags: D3D11_RESOURCE_MISC_TEXTURECUBE.0 as u32,
            };
            // Each face's sizes, a block of eight bytes for every four texels by four (and for what's left of them).
            let mut parts = Vec::with_capacity(6 * map.levels as usize);
            let mut at = 0usize;
            for _ in 0..6 {
                for level in 0..map.levels {
                    let across = (map.size >> level).max(1).div_ceil(4) as usize;
                    let bytes = across * across * 8;
                    if at + bytes > map.bytes.len() {
                        return Err(windows_core::Error::empty());
                    }
                    parts.push(D3D11_SUBRESOURCE_DATA { pSysMem: map.bytes[at..].as_ptr().cast(), SysMemPitch: (across * 8) as u32, SysMemSlicePitch: 0 });
                    at += bytes;
                }
            }
            held += at;
            let (mut made, mut view) = (None, None);
            unsafe {
                d.CreateTexture2D(&desc, Some(parts.as_ptr()), Some(&mut made))?;
                d.CreateShaderResourceView(&made.ok_or_else(windows_core::Error::empty)?, None, Some(&mut view))?;
            }
            views.push(Some(view.ok_or_else(windows_core::Error::empty)?));
        }
        let smooth = D3D11_SAMPLER_DESC { Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR, AddressU: D3D11_TEXTURE_ADDRESS_CLAMP, AddressV: D3D11_TEXTURE_ADDRESS_CLAMP, AddressW: D3D11_TEXTURE_ADDRESS_CLAMP, MaxLOD: f32::MAX, MaxAnisotropy: 1, ComparisonFunc: D3D11_COMPARISON_NEVER, ..Default::default() };
        let mut sampler = None;
        unsafe { d.CreateSamplerState(&smooth, Some(&mut sampler))? };
        Ok((views, sampler.ok_or_else(windows_core::Error::empty)?, held))
    }

    /// `live` on the device, and the sampler it's read with.
    fn lived(&self, live: &Live) -> windows_core::Result<(u64, ID3D11ShaderResourceView, ID3D11SamplerState, usize)> {
        let d = self.gpu.device();
        let Some((w, h, _)) = live.levels.first() else { return Err(windows_core::Error::empty()) };
        let desc = D3D11_TEXTURE2D_DESC {
            Width: *w,
            Height: *h,
            MipLevels: live.levels.len() as u32,
            ArraySize: 1,
            Format: windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_R8_UNORM,
            SampleDesc: windows::Win32::Graphics::Dxgi::Common::DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: D3D11_USAGE_IMMUTABLE,
            BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
            CPUAccessFlags: 0,
            MiscFlags: 0,
        };
        let mut held = 0;
        let mut parts = Vec::with_capacity(live.levels.len());
        for (level, (lw, lh, texels)) in live.levels.iter().enumerate() {
            if (*lw, *lh) != ((w >> level).max(1), (h >> level).max(1)) || texels.len() != (*lw * *lh) as usize {
                return Err(windows_core::Error::empty());
            }
            parts.push(D3D11_SUBRESOURCE_DATA { pSysMem: texels.as_ptr().cast(), SysMemPitch: *lw, SysMemSlicePitch: 0 });
            held += texels.len();
        }
        let (mut made, mut view) = (None, None);
        unsafe {
            d.CreateTexture2D(&desc, Some(parts.as_ptr()), Some(&mut made))?;
            d.CreateShaderResourceView(&made.ok_or_else(windows_core::Error::empty)?, None, Some(&mut view))?;
        }
        let round = D3D11_SAMPLER_DESC { Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR, AddressU: D3D11_TEXTURE_ADDRESS_WRAP, AddressV: D3D11_TEXTURE_ADDRESS_CLAMP, AddressW: D3D11_TEXTURE_ADDRESS_CLAMP, MaxLOD: f32::MAX, MaxAnisotropy: 1, ComparisonFunc: D3D11_COMPARISON_NEVER, ..Default::default() };
        let mut sampler = None;
        unsafe { d.CreateSamplerState(&round, Some(&mut sampler))? };
        Ok((live.stamp, view.ok_or_else(windows_core::Error::empty)?, sampler.ok_or_else(windows_core::Error::empty)?, held))
    }

    /// The skate park's lightmaps `lm` on the device: its atlas (skate/gi.rs's `Lightmaps::atlas`), its tiles' table, and the
    /// sampler that reads the atlas smoothly, never past its edges.
    fn gi_made(&self, lm: &dyn Baked) -> windows_core::Result<(u32, ID3D11ShaderResourceView, ID3D11ShaderResourceView, ID3D11SamplerState)> {
        use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_R9G9B9E5_SHAREDEXP, DXGI_FORMAT_R32G32B32A32_FLOAT, DXGI_SAMPLE_DESC};
        let d = self.gpu.device();
        let (h, px, table) = lm.atlas();
        let w = ATLAS_W;
        // Packed as light.rs's `pack` has it, read by the card as light.
        let desc = D3D11_TEXTURE2D_DESC { Width: w as u32, Height: h as u32, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_R9G9B9E5_SHAREDEXP, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_IMMUTABLE, BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32, CPUAccessFlags: 0, MiscFlags: 0 };
        let data = D3D11_SUBRESOURCE_DATA { pSysMem: px.as_ptr().cast(), SysMemPitch: (w * 4) as u32, SysMemSlicePitch: 0 };
        let (mut atlas, mut atlas_view) = (None, None);
        unsafe {
            d.CreateTexture2D(&desc, Some(&data), Some(&mut atlas))?;
            d.CreateShaderResourceView(&atlas.ok_or_else(windows_core::Error::empty)?, None, Some(&mut atlas_view))?;
        }
        let tiles = buffer(d, std::mem::size_of_val(table) as u32, D3D11_USAGE_IMMUTABLE, D3D11_BIND_SHADER_RESOURCE, 0, Some(as_bytes(table)))?;
        let view_desc = D3D11_SHADER_RESOURCE_VIEW_DESC {
            Format: DXGI_FORMAT_R32G32B32A32_FLOAT,
            ViewDimension: windows::Win32::Graphics::Direct3D::D3D11_SRV_DIMENSION_BUFFER,
            Anonymous: D3D11_SHADER_RESOURCE_VIEW_DESC_0 { Buffer: D3D11_BUFFER_SRV { Anonymous1: D3D11_BUFFER_SRV_0 { FirstElement: 0 }, Anonymous2: D3D11_BUFFER_SRV_1 { NumElements: table.len() as u32 } } },
        };
        let mut tiles_view = None;
        unsafe { d.CreateShaderResourceView(&tiles, Some(&view_desc), Some(&mut tiles_view))? };
        let smooth = D3D11_SAMPLER_DESC { Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR, AddressU: D3D11_TEXTURE_ADDRESS_CLAMP, AddressV: D3D11_TEXTURE_ADDRESS_CLAMP, AddressW: D3D11_TEXTURE_ADDRESS_CLAMP, MaxLOD: f32::MAX, MaxAnisotropy: 1, ComparisonFunc: D3D11_COMPARISON_NEVER, ..Default::default() };
        let mut sampler = None;
        unsafe { d.CreateSamplerState(&smooth, Some(&mut sampler))? };
        Ok((lm.number(), atlas_view.ok_or_else(windows_core::Error::empty)?, tiles_view.ok_or_else(windows_core::Error::empty)?, sampler.ok_or_else(windows_core::Error::empty)?))
    }

    /// `sheet` on the device, as it is now: sixteen bits a channel, written over in place while its size stays.
    fn sheet_made(&self, sheet: &Sheet) -> windows_core::Result<SheetOn> {
        use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_R16G16B16A16_UNORM, DXGI_SAMPLE_DESC};
        let d = self.gpu.device();
        let desc = D3D11_TEXTURE2D_DESC { Width: sheet.w as u32, Height: sheet.h as u32, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_R16G16B16A16_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32, CPUAccessFlags: 0, MiscFlags: 0 };
        let data = D3D11_SUBRESOURCE_DATA { pSysMem: sheet.px.as_ptr().cast(), SysMemPitch: (sheet.w * 8) as u32, SysMemSlicePitch: 0 };
        let (mut tex, mut view) = (None, None);
        unsafe {
            d.CreateTexture2D(&desc, Some(&data), Some(&mut tex))?;
            let tex = tex.as_ref().ok_or_else(windows_core::Error::empty)?;
            d.CreateShaderResourceView(tex, None, Some(&mut view))?;
        }
        Ok(SheetOn { stamp: sheet.stamp, w: sheet.w, h: sheet.h, tex: tex.ok_or_else(windows_core::Error::empty)?, view: view.ok_or_else(windows_core::Error::empty)? })
    }

    /// A dynamic buffer for at least `n` things of `each` bytes, made again bigger if it's too small.
    fn room(&self, have: &Option<(ID3D11Buffer, u32)>, n: u32, each: usize, least: u32) -> windows_core::Result<Option<(ID3D11Buffer, u32)>> {
        if n == 0 || have.as_ref().is_some_and(|(_, room)| *room >= n) {
            return Ok(None);
        }
        let room = n.next_power_of_two().max(least);
        Ok(Some((buffer(self.gpu.device(), room * each as u32, D3D11_USAGE_DYNAMIC, D3D11_BIND_VERTEX_BUFFER, D3D11_CPU_ACCESS_WRITE.0 as u32, None)?, room)))
    }

    /// Draws `job` and halves it into `out`: whether it's there (false: the graphics card wasn't done in time, and `out` is as it
    /// was).
    fn draw(&mut self, job: &Job, textures: &[(Tex, u32)], maps: &[Map], live: Option<&Live>, sheets: &Sheets<'_>, out: Out) -> Result<bool, Failed> {
        let (rw, rh, w, h) = (job.rw as u32, job.rh as u32, job.w as u32, job.h as u32);
        if job.rw != job.w * 2 || job.rh != job.h * 2 || job.w == 0 || job.h == 0 {
            return Err(Failed::Too(format!("a picture {rw}x{rh} halved to {w}x{h}")));
        }
        // Read back a row at a time into `out`, as many rows as it has room for: never more than the picture has.
        if let Out::Bgra(px) = &out
            && px.len() != job.w * job.h * 4
        {
            return Err(Failed::Too(format!("{} bytes for a picture {w}x{h}", px.len())));
        }
        match job.back {
            Back::Painted(c) if c.len() != job.rw * job.rh => return Err(Failed::Too(format!("{} pixels behind a picture {rw}x{rh}", c.len()))),
            Back::Painted(_) if rw * 3 > 8192 => return Err(Failed::Too(format!("a picture {rw} wide"))),
            Back::Picture(px) if px.len() != job.w * job.h * 4 => return Err(Failed::Too(format!("a picture of {} bytes behind a plate {w}x{h}", px.len()))),
            _ => {}
        }
        // What's handed over, in order: each draw's faces' corners (or the kept ones), runs of spots, and the outlines and passes
        // between.
        let mut passes = Vec::with_capacity(job.steps.len());
        let mut wants = Wants { bytes: matches!(job.back, Back::Painted(_)), picture: matches!(job.back, Back::Picture(_)), ..Wants::default() };
        self.scratch.clear();
        self.spotted.clear();
        self.pictures += 1;
        let now = self.pictures;
        let held: usize = self.kept.iter().map(Kept::bytes).sum();
        self.kept.retain(|k| now - k.last < KEPT_FOR);
        self.let_go += held - self.kept.iter().map(Kept::bytes).sum::<usize>();
        let given: [bool; SHEETS] = std::array::from_fn(|i| sheets[i].is_some_and(|s| s.w > 0 && s.h > 0 && s.px.len() == s.w * s.h));
        // The sheets that are new to the device: made again where their size is new, and written over where it isn't.
        let mut rewrite: Vec<(usize, &Sheet)> = Vec::new();
        for (i, sheet) in sheets.iter().enumerate() {
            let Some(sheet) = sheet.filter(|_| given[i]) else { continue };
            match &self.sheets[i] {
                Some(on) if on.stamp == sheet.stamp && (on.w, on.h) == (sheet.w, sheet.h) => {}
                Some(on) if (on.w, on.h) == (sheet.w, sheet.h) => rewrite.push((i, sheet)),
                _ => {
                    self.sheets[i] = None;
                    self.sheets[i] = Some(self.sheet_made(sheet)?);
                }
            }
        }
        for step in &job.steps {
            match step {
                Step::Faces { faces: [], .. } => {}
                Step::Faces { faces, cam, ambient, ctx, kept: true } => {
                    let given_bits = given.iter().enumerate().fold(0u64, |b, (i, g)| b | u64::from(*g) << (61 + i));
                    let lit = KeptLit { ambient: ambient.to_bits(), light: ctx.light.map_or(0, |l| l.key()) ^ given_bits, gi: ctx.gi, lamps: ctx.lamps.is_some() };
                    let key = (faces.as_ptr() as usize, faces.len(), lit);
                    let mut at = self.kept.iter().position(|k| (k.key.0, k.key.1) == (key.0, key.1));
                    if let Some(k) = at.map(|i| &mut self.kept[i]).filter(|k| k.key != key && now - k.since < KEPT_LONG) {
                        k.last = now;
                        let first = (self.scratch.len() / 4) as u32;
                        corners(faces, *ambient, ctx, textures, given, true, &mut self.scratch)?;
                        passes.push(Pass::Faces { first, n: faces.len() as u32, kept: None, consts: Box::new(draw_consts(cam, *ambient, ctx, rw, rh, job.far)) });
                        continue;
                    }
                    if at.is_none_or(|i| self.kept[i].key != key) {
                        // Here, where a picture's late as it is: most often it's the first of another place.
                        if self.let_go > LET_GO {
                            self.gpu.trim();
                            self.let_go = 0;
                        }
                        let mut all = Vec::new();
                        corners(faces, *ambient, ctx, textures, given, true, &mut all)?;
                        let made = buffer(self.gpu.device(), std::mem::size_of_val(all.as_slice()) as u32, D3D11_USAGE_IMMUTABLE, D3D11_BIND_VERTEX_BUFFER, 0, Some(as_bytes(&all)))?;
                        let new = Kept { key, made, n: faces.len() as u32, since: now, last: now };
                        // In the place of the same faces lit another way, if it's those.
                        match at {
                            Some(i) => {
                                self.let_go += self.kept[i].bytes();
                                self.kept[i] = new;
                            }
                            None => {
                                at = Some(self.kept.len());
                                self.kept.push(new);
                            }
                        }
                    }
                    if let Some(i) = at {
                        self.kept[i].last = now;
                    }
                    passes.push(Pass::Faces { first: 0, n: faces.len() as u32, kept: at, consts: Box::new(draw_consts(cam, *ambient, ctx, rw, rh, job.far)) });
                }
                Step::Faces { faces, cam, ambient, ctx, kept: false } => {
                    let first = (self.scratch.len() / 4) as u32;
                    corners(faces, *ambient, ctx, textures, given, false, &mut self.scratch)?;
                    passes.push(Pass::Faces { first, n: faces.len() as u32, kept: None, consts: Box::new(draw_consts(cam, *ambient, ctx, rw, rh, job.far)) });
                }
                Step::Spot { x, y, r, col, hidden, each } => {
                    let (hx, hy, z) = hidden.map_or((0, 0, -1.0), |(hx, hy, z)| (hx as u32, hy as u32, z));
                    wants.zs |= hidden.is_some();
                    self.spotted.push(SpotIn { mid: [*x, *y, *r, z], info: [rgb(*col), hx, hy, u32::from(*each && hidden.is_some())] });
                    match passes.last_mut() {
                        Some(Pass::Spots { n, .. }) => *n += 1,
                        _ => passes.push(Pass::Spots { first: self.spotted.len() as u32 - 1, n: 1 }),
                    }
                }
                Step::Balls(balls) if balls.is_empty() => {}
                Step::Balls(balls) => {
                    wants.zs = true;
                    passes.push(Pass::Spots { first: self.spotted.len() as u32, n: balls.len() as u32 });
                    self.spotted.extend(balls.iter().map(|b| SpotIn { mid: [b.x, b.y, b.r, b.far], info: [rgb(b.col), b.x as u32, b.y as u32, 1] }));
                }
                Step::Outline { t, col } => passes.push(Pass::Outline(PassConsts { i: [*t as i32, rgb(*col) as i32, 0, 0], ..PassConsts::default() })),
                Step::Effect(e) => {
                    let (consts, reads) = match *e {
                        Effect::Lens { k } => (PassConsts { f: [k, 0.0, 0.0, 0.0], i: [0, 0, 1, 0], ..PassConsts::default() }, true),
                        Effect::Smear { px } => (PassConsts { i: [0, 0, 2, px as i32], ..PassConsts::default() }, true),
                        Effect::SmearDown { px } => (PassConsts { i: [0, 0, 3, px as i32], ..PassConsts::default() }, true),
                        Effect::Window { cx, cy, hw, hh, r, s, seam, panel } => (PassConsts { f: [cx, cy, hw, hh], g: [r, s, 0.0, 0.0], i: [rgb(seam) as i32, rgb(panel) as i32, 4, 0], ..PassConsts::default() }, false),
                        Effect::Fog { thick, col } => {
                            wants.zs = true;
                            (PassConsts { f: [thick, 0.0, 0.0, 0.0], i: [rgb(col) as i32, 0, 5, 0], ..PassConsts::default() }, true)
                        }
                        Effect::Haze(h) => {
                            wants.zs = true;
                            let mut more = [[0.0f32; 4]; PASS_ROWS];
                            more[0] = [h.eye[0], h.eye[1], h.eye[2], h.big_f];
                            more[1] = [h.r[0], h.r[1], h.r[2], h.thick];
                            more[2] = [h.u[0], h.u[1], h.u[2], 0.0];
                            more[3] = [h.f[0], h.f[1], h.f[2], 0.0];
                            for (j, s) in h.beams.iter().enumerate() {
                                more[4 + 4 * j] = [s.at[0], s.at[1], s.at[2], s.reach];
                                more[5 + 4 * j] = [s.way[0], s.way[1], s.way[2], s.edge];
                                more[6 + 4 * j] = [s.rgb[0], s.rgb[1], s.rgb[2], s.full];
                                more[7 + 4 * j] = [s.fall, 0.0, 0.0, 0.0];
                            }
                            (PassConsts { i: [0, 0, 6, 0], h: more, ..PassConsts::default() }, true)
                        }
                        Effect::Beams(h) => {
                            wants.zs = true;
                            let mut more = [[0.0f32; 4]; PASS_ROWS];
                            more[0] = [h.eye[0], h.eye[1], h.eye[2], h.big_f];
                            more[1] = [h.r[0], h.r[1], h.r[2], h.thick];
                            more[2] = [h.u[0], h.u[1], h.u[2], 0.0];
                            more[3] = [h.f[0], h.f[1], h.f[2], 0.0];
                            let n = h.n.min(BEAMS);
                            for (j, s) in h.beams[..n].iter().enumerate() {
                                let b = beam_box(s, h.eye, h.r, h.u, h.f, h.big_f, job.rw, job.rh);
                                more[4 + 5 * j] = [s.at[0], s.at[1], s.at[2], s.reach];
                                more[5 + 5 * j] = [s.way[0], s.way[1], s.way[2], s.edge];
                                more[6 + 5 * j] = [s.rgb[0], s.rgb[1], s.rgb[2], s.full];
                                more[7 + 5 * j] = [s.fall, 0.0, 0.0, 0.0];
                                more[8 + 5 * j] = b.map(|v| v as f32);
                            }
                            (PassConsts { i: [0, h.block.max(1) as i32, 7, n as i32], h: more, ..PassConsts::default() }, true)
                        }
                        Effect::Shades(s) => {
                            wants.zs = true;
                            let mut more = [[0.0f32; 4]; PASS_ROWS];
                            let n = s.n.min(CASTS);
                            more[0] = [s.eye[0], s.eye[1], s.eye[2], s.big_f];
                            more[1] = [s.r[0], s.r[1], s.r[2], s.floor];
                            more[2] = [s.u[0], s.u[1], s.u[2], n as f32];
                            more[3] = [s.f[0], s.f[1], s.f[2], s.block.max(1) as f32];
                            for (j, c) in s.casts[..n].iter().enumerate() {
                                let row = SHADES_CASTS + CAST_ROWS * j;
                                more[row] = [c.at[0], c.at[1], c.at[2], c.size];
                                more[row + 1] = [c.ex[0], c.ex[1], c.ex[2], if c.point { 1.0 } else { 0.0 } + if c.drawn { 2.0 } else { 0.0 }];
                                more[row + 2] = [c.ey[0], c.ey[1], c.ey[2], c.share];
                                more[row + 3] = [c.ez[0], c.ez[1], c.ez[2], c.reach];
                                more[row + 4] = [c.round[0], c.round[1], c.round[2], c.depth];
                                more[row + 5] = shade_box(c, s.eye, s.r, s.u, s.f, s.big_f, job.rw, job.rh).map(|v| v as f32);
                                more[row + 6] = [c.first as f32, c.count as f32, c.spine[0], c.spine[1]];
                            }
                            for (i, l) in s.limbs[..s.nl.min(LIMBS)].iter().enumerate() {
                                more[SHADES_ENDS + i] = [l.a[0], l.a[1], l.b[0], l.b[1]];
                                more[SHADES_THICK + i] = [l.r, l.da, l.db, 0.0];
                            }
                            (PassConsts { i: [0, 0, 8, 0], h: more, ..PassConsts::default() }, true)
                        }
                    };
                    wants.before |= reads;
                    passes.push(Pass::Effect { consts, reads });
                }
            }
        }
        let faces = (self.scratch.len() / 4) as u32;
        if let Some(made) = self.room(&self.corners, faces, 4 * size_of::<Corner>(), 1024)? {
            self.corners = Some(made);
        }
        if let Some(made) = self.room(&self.spots, self.spotted.len() as u32, size_of::<SpotIn>(), 256)? {
            self.spots = Some(made);
        }
        let most = faces.max(passes.iter().map(|p| if let Pass::Faces { kept: Some(_), n, .. } = p { *n } else { 0 }).max().unwrap_or(0));
        if most > 0 && self.order.as_ref().is_none_or(|(_, n)| *n < most) {
            let n = most.next_power_of_two().max(1024);
            let indices: Vec<u32> = (0..n).flat_map(|f| [0, 1, 2, 0, 2, 3].map(|i| f * 4 + i)).collect();
            self.order = Some((buffer(self.gpu.device(), n * 6 * 4, D3D11_USAGE_IMMUTABLE, D3D11_BIND_INDEX_BUFFER, 0, Some(as_bytes(&indices)))?, n));
        }
        self.targets((rw, rh), wants)?;
        if job.maps && self.maps.is_none() && !maps.is_empty() {
            self.maps = Some(self.mapped(maps)?);
        }
        if let Some(live) = live
            && self.live.as_ref().is_none_or(|(stamp, ..)| *stamp != live.stamp)
        {
            self.live = Some(self.lived(live)?);
        }
        // The skate park's global illumination, if a draw of this picture's is lit by it: the bake that's there now.
        let gi_wanted = job.steps.iter().any(|s| matches!(s, Step::Faces { ctx, .. } if ctx.gi != 0));
        let lm = if gi_wanted { light::current() } else { None };
        if let Some(lm) = &lm
            && self.gi.as_ref().is_none_or(|(number, ..)| *number != lm.number())
        {
            self.gi = Some(self.gi_made(&**lm)?);
        }
        let Some(t) = &self.targets else { return Err(Failed::Gpu("nothing to draw on".into())) };
        let mut frame = FrameConsts { size: [rw as f32, rh as f32, w as f32, h as f32], words: job.words, finish: [job.bend, 0.0, 0.0, 0.0], ..FrameConsts::default() };
        match job.back {
            Back::Painted(_) => frame.behind[0] = 0,
            Back::Picture(_) => frame.behind[0] = 1,
            Back::Backdrop(b) => {
                frame.behind[0] = 2;
                (frame.paint_i, frame.paint_f, frame.paint_r, frame.paint_u, frame.paint_a, frame.paint_e) = (b.i, b.f, b.r, b.u, b.a, b.e);
                (frame.paint_g, frame.paint_h, frame.paint_j) = (b.g, b.h, b.j);
            }
        }
        let viewport = |w: u32, h: u32| D3D11_VIEWPORT { TopLeftX: 0.0, TopLeftY: 0.0, Width: w as f32, Height: h as f32, MinDepth: 0.0, MaxDepth: 1.0 };
        let (stride, spot_stride, offset) = (size_of::<Corner>() as u32, size_of::<SpotIn>() as u32, 0u32);
        // What's drawn on: the colors, which outlined thing each pixel is, and how far, where a picture wants that.
        let drawn_on = [Some(t.colour_rt.clone()), Some(t.ids_rt.clone()), t.zs.as_ref().map(|(rt, _)| rt.clone())];
        // Handed over with the device's lock held, and let go of before it's waited for.
        let value = {
            let c = self.gpu.context()?;
            unsafe {
                let unbind = || {
                    c.PSSetShaderResources(0, Some(&[None, None, None, None, None]));
                    c.VSSetShaderResources(2, Some(&[None]));
                };
                c.UpdateSubresource(&self.frame_cb, 0, None, (&raw const frame).cast(), 0, 0);
                for (i, sheet) in &rewrite {
                    if let Some(on) = &mut self.sheets[*i] {
                        c.UpdateSubresource(&on.tex, 0, None, sheet.px.as_ptr().cast(), (sheet.w * 8) as u32, 0);
                        on.stamp = sheet.stamp;
                    }
                }
                match job.back {
                    Back::Painted(px) => {
                        if let Some((bytes, _)) = &t.bytes {
                            let part = D3D11_BOX { left: 0, top: 0, front: 0, right: rw * 3, bottom: rh, back: 1 };
                            c.UpdateSubresource(bytes, 0, Some(&part), px.as_ptr().cast(), rw * 3, 0);
                        }
                    }
                    Back::Picture(px) => {
                        if let Some((picture, _)) = &t.picture {
                            let part = D3D11_BOX { left: 0, top: 0, front: 0, right: w, bottom: h, back: 1 };
                            c.UpdateSubresource(picture, 0, Some(&part), px.as_ptr().cast(), w * 4, 0);
                        }
                    }
                    Back::Backdrop(_) => {}
                }
                for (buf, bytes) in [(&self.corners, as_bytes(&self.scratch)), (&self.spots, as_bytes(&self.spotted))] {
                    if let Some((buf, _)) = buf
                        && !bytes.is_empty()
                    {
                        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
                        c.Map(buf, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut mapped))?;
                        std::ptr::copy_nonoverlapping(bytes.as_ptr(), mapped.pData.cast::<u8>(), bytes.len());
                        c.Unmap(buf, 0);
                    }
                }
                let cbs = [Some(self.draw_cb.clone()), Some(self.frame_cb.clone()), Some(self.pass_cb.clone())];
                c.VSSetConstantBuffers(1, Some(&cbs));
                c.PSSetConstantBuffers(1, Some(&cbs));
                c.RSSetState(&self.raster);
                c.RSSetViewports(Some(&[viewport(rw, rh)]));
                let whole = |ps: usize| {
                    c.IASetInputLayout(None);
                    c.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
                    c.VSSetShader(&self.vs[WHOLE_VS], None);
                    c.PSSetShader(&self.ps[ps], None);
                };
                // What's behind it all: nothing outlined, and nothing in front.
                c.OMSetRenderTargets(Some(&drawn_on), None);
                c.OMSetDepthStencilState(&self.depth_off, 0);
                whole(START_PS);
                c.PSSetShaderResources(3, Some(&[t.bytes.as_ref().map(|(_, v)| v.clone()), t.picture.as_ref().map(|(_, v)| v.clone())]));
                // Every map register is set, the ones this picture hasn't a map for to nothing: the device is shared, and another
                // picture's maps left there would read as this one's (a missing map reads as none, and the shader goes without).
                let mut bound: [Option<ID3D11ShaderResourceView>; MAP_SLOTS] = Default::default();
                if job.maps && let Some((views, sampler, _)) = &self.maps {
                    for (slot, view) in bound.iter_mut().zip(views) {
                        *slot = view.clone();
                    }
                    c.PSSetSamplers(0, Some(&[Some(sampler.clone())]));
                }
                c.PSSetShaderResources(5, Some(&bound));
                // The skate park's lightmaps, if a draw's lit by them.
                if let Some((_, atlas, tiles, sampler)) = self.gi.as_ref().filter(|_| lm.is_some()) {
                    c.PSSetShaderResources(10, Some(&[Some(atlas.clone()), Some(tiles.clone())]));
                    c.PSSetSamplers(2, Some(&[Some(sampler.clone())]));
                }
                // The picture that changes, if there's one now (none bound reads as nothing: no clouds).
                let lived = self.live.as_ref().filter(|_| job.maps && live.is_some());
                c.PSSetShaderResources(9, Some(&[lived.map(|(_, view, ..)| view.clone())]));
                if let Some((_, _, sampler, _)) = lived {
                    c.PSSetSamplers(1, Some(&[Some(sampler.clone())]));
                }
                c.Draw(3, 0);
                c.ClearDepthStencilView(&t.depth, D3D11_CLEAR_DEPTH.0, 0.0, 0);
                // The sheets faces take from, those this picture's given.
                let bound: [Option<ID3D11ShaderResourceView>; SHEETS] = std::array::from_fn(|i| self.sheets[i].as_ref().filter(|_| given[i]).map(|s| s.view.clone()));
                c.PSSetShaderResources(12, Some(&bound));
                for pass in &passes {
                    unbind();
                    match pass {
                        Pass::Faces { first, n, kept, consts } => {
                            c.OMSetRenderTargets(Some(&drawn_on), &t.depth);
                            c.OMSetDepthStencilState(&self.depth_on, 0);
                            c.UpdateSubresource(&self.draw_cb, 0, None, (&raw const **consts).cast(), 0, 0);
                            c.IASetInputLayout(&self.face_layout);
                            c.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
                            let corners = match kept {
                                Some(i) => self.kept.get(*i).map(|k| &k.made),
                                None => self.corners.as_ref().map(|(b, _)| b),
                            };
                            if let (Some(buf), Some((order, _))) = (corners, &self.order) {
                                c.IASetVertexBuffers(0, 1, Some([Some(buf.clone())].as_ptr()), Some(&stride), Some(&offset));
                                c.IASetIndexBuffer(order, DXGI_FORMAT_R32_UINT, 0);
                            }
                            c.VSSetShader(&self.vs[FACE_VS], None);
                            c.PSSetShader(&self.ps[FACE_PS], None);
                            c.DrawIndexed(n * 6, first * 6, 0);
                        }
                        Pass::Spots { first, n } => {
                            c.OMSetRenderTargets(Some(&[Some(t.colour_rt.clone())]), None);
                            c.OMSetDepthStencilState(&self.depth_off, 0);
                            c.IASetInputLayout(&self.spot_layout);
                            c.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP);
                            if let Some((buf, _)) = &self.spots {
                                c.IASetVertexBuffers(0, 1, Some([Some(buf.clone())].as_ptr()), Some(&spot_stride), Some(&offset));
                            }
                            c.VSSetShader(&self.vs[SPOT_VS], None);
                            c.PSSetShader(&self.ps[SPOT_PS], None);
                            c.VSSetShaderResources(2, Some(&[t.zs.as_ref().map(|(_, v)| v.clone())]));
                            // (And to its pixels, for the Sun's, each hidden by what's nearer.)
                            c.PSSetShaderResources(2, Some(&[t.zs.as_ref().map(|(_, v)| v.clone())]));
                            c.DrawInstanced(4, *n, 0, *first);
                        }
                        Pass::Outline(consts) => {
                            c.OMSetRenderTargets(Some(&[Some(t.colour_rt.clone())]), None);
                            c.OMSetDepthStencilState(&self.depth_off, 0);
                            c.UpdateSubresource(&self.pass_cb, 0, None, (&raw const *consts).cast(), 0, 0);
                            whole(OUTLINE_PS);
                            c.PSSetShaderResources(1, Some(&[Some(t.ids_view.clone())]));
                            c.Draw(3, 0);
                        }
                        Pass::Effect { consts, reads } => {
                            c.OMSetRenderTargets(None, None);
                            if *reads && let Some((copy, _)) = &t.before {
                                c.CopyResource(copy, &t.colour);
                            }
                            c.OMSetRenderTargets(Some(&[Some(t.colour_rt.clone())]), None);
                            c.OMSetDepthStencilState(&self.depth_off, 0);
                            c.UpdateSubresource(&self.pass_cb, 0, None, (&raw const *consts).cast(), 0, 0);
                            whole(EFFECT_PS);
                            c.PSSetShaderResources(0, Some(&[t.before.as_ref().map(|(_, v)| v.clone()), None, t.zs.as_ref().map(|(_, v)| v.clone())]));
                            c.Draw(3, 0);
                        }
                    }
                }
                // Halved (through the fisheye, if there's one), into the picture that's read back.
                unbind();
                c.OMSetRenderTargets(Some(&[Some(t.halved_rt.clone())]), None);
                c.OMSetDepthStencilState(&self.depth_off, 0);
                c.RSSetViewports(Some(&[viewport(w, h)]));
                whole(HALVE_PS);
                c.PSSetShaderResources(0, Some(&[Some(t.colour_view.clone())]));
                c.Draw(3, 0);
                unbind();
                c.OMSetRenderTargets(None, None);
                // Nothing of its own left bound: the context is the sets' presents' too, and what's bound there is held, a renderer
                // that's gone (its maps, its sheets, the park's faces) kept in the graphics card's memory with it.
                c.PSSetShaderResources(5, Some(&[const { None }; 10]));
                c.IASetVertexBuffers(0, 1, Some([None].as_ptr()), Some(&0), Some(&0));
                c.IASetIndexBuffer(None, DXGI_FORMAT_R32_UINT, 0);
                c.IASetInputLayout(None);
                c.VSSetShader(None, None);
                c.PSSetShader(None, None);
                c.VSSetConstantBuffers(1, Some(&[None, None, None]));
                c.PSSetConstantBuffers(1, Some(&[None, None, None]));
                c.PSSetSamplers(0, Some(&[None, None, None]));
                let part = D3D11_BOX { left: 0, top: 0, front: 0, right: w, bottom: h, back: 1 };
                c.CopySubresourceRegion(&t.staging, 0, 0, 0, 0, &t.halved, 0, Some(&part));
                let value = self.wait.signal(&c)?;
                c.Flush();
                value
            }
        };
        let waited = Instant::now();
        let most = if crate::trying() { WAIT_IN_A_TEST } else { WAIT };
        if !self.wait.done(&self.gpu, value, most)? {
            return Ok(false);
        }
        // Copied out without the lock (nothing else uses this one), and let go.
        let Some(mapped) = mapped(&self.gpu, &t.staging, waited + most)? else { return Ok(false) };
        let row = job.w * 4;
        // SAFETY: the mapped texture is at least `w` by `h`, a row every RowPitch bytes.
        let from = |y: usize| unsafe { std::slice::from_raw_parts(mapped.pData.cast::<u8>().add(y * mapped.RowPitch as usize), row) };
        match out {
            Out::Bgra(px) => {
                for (y, to) in px.chunks_exact_mut(row).enumerate() {
                    to.copy_from_slice(from(y));
                }
            }
            Out::Rgb(px) => {
                px.reserve(job.w * job.h);
                for y in 0..job.h {
                    px.extend(from(y).as_chunks::<4>().0.iter().map(|p| [p[2], p[1], p[0]]));
                }
            }
        }
        unsafe { self.gpu.context()?.Unmap(&t.staging, 0) };
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::solid::{all, color, cube};

    /// A program with nothing of its own: no textures, and black behind.
    fn bare() -> Program {
        let hlsl = "float3 texel(uint tex, int2 p, float u, float v, float3 o) { return 0; }\nfloat3 backdrop(int2 p) { return 0; }\n".to_string();
        Program { name: "gpu3d-test", who: "a test", hlsl, textures: Vec::new() }
    }

    /// The drawing's shaders compile, solid's numbers and all; a picture's drawn into BGRA its own size, and none other; and nothing
    /// of the renderer's is left bound on the context, which the sets present with.
    #[test]
    fn it_draws_into_its_own_size_only_and_leaves_nothing_bound() {
        let Ok(warp) = crate::straight::warp() else { return };
        let mut g = Gpu3d::on(bare(), warp.clone(), None);
        assert!(g.is_ready(), "the shaders compiled");
        let cam = Cam::new([0.0, 0.0, -3.0], [0.0, 0.0, 0.0], 45.0, 64, 48);
        let faces = cube([-0.5; 3], [0.5; 3], all(color([200, 32, 42])), true);
        let job = |kept| {
            let steps = vec![Step::Faces { faces: &faces, cam: &cam, ambient: 1.0, ctx: Box::default(), kept }, Step::Outline { t: 1, col: [0; 3] }, Step::Effect(Effect::Fog { thick: 0.1, col: [0; 3] })];
            Job { rw: 64, rh: 48, w: 32, h: 24, back: Back::Backdrop(Backdrop::default()), steps, bend: 0.0, words: [[0; 4]; 9], far: 100.0, maps: false }
        };
        let mut longer = vec![0u8; 32 * 24 * 4 + 4];
        assert_eq!(g.job(&job(false), Out::Bgra(&mut longer)), Drawn::No, "more room than the picture has");
        assert!(longer.iter().all(|b| *b == 0) && !g.backing_off());
        let mut px = vec![0u8; 32 * 24 * 4];
        let sheet = Sheet::of_colors(1, 2, 2, [[255, 255, 255]; 4]);
        for kept in [false, true] {
            assert_eq!(g.job_with(&job(kept), &[None, Some(&sheet), None], Out::Bgra(&mut px)), Drawn::Fresh);
            assert!(px.as_chunks::<4>().0.iter().any(|p| p[2] > 100), "the box is there");
        }
        let c = warp.context().unwrap();
        let (mut views, mut buffers, mut index): ([Option<ID3D11ShaderResourceView>; 16], [Option<ID3D11Buffer>; 3], Option<ID3D11Buffer>) = Default::default();
        let (mut vs, mut ps) = (None, None);
        unsafe {
            c.PSGetShaderResources(0, Some(&mut views));
            c.IAGetVertexBuffers(0, 1, Some(&mut buffers[0]), None, None);
            c.IAGetIndexBuffer(Some(&mut index), None, None);
            c.VSGetShader(&mut vs, None, None);
            c.PSGetShader(&mut ps, None, None);
        }
        assert!(views.iter().all(Option::is_none) && buffers[0].is_none() && index.is_none() && vs.is_none() && ps.is_none());
        unsafe { c.PSGetConstantBuffers(1, Some(&mut buffers)) };
        assert!(buffers.iter().all(Option::is_none));
    }
}
