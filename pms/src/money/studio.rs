//! BAD MONEY's studio and its host, MAX BULLION, in 3D, in the manner of a 1985 music video: chunky boxes, flat-shaded in
//! saturated colors, hard edges, checks on the floor (stage.rs has the set, max.rs the man, kit.rs the shapes they're built of).
//! Drawn by the renderer PTV's bumps are drawn with (iss/solid.rs), through a camera that's somewhere in the room (`Lens`): its
//! eye, what it looks at, how much it takes in, its roll (a dutch angle) and a fisheye's bulge. The cameras the show cuts to
//! are `View`s: the front, at the desk; high overhead; his profile through the squeeze-toy bulls; behind him; the floor; and
//! round the room for the cutaways, from behind the monitor cart, low by the desk, up in the grid, over the sound board, past
//! the gold bull, from either wall and beside the studio cameras. A shot moves its camera from there: in, round, up, by hand
//! (show.rs). An archetype, not anybody's likeness; the art is ours.
//!
//! Every picture is drawn at twice the screen's size and halved, so his edges don't crawl as he or the camera moves; never a
//! picture made once and blown up. The room behind everything is painted at the screen's own size (it's flat colors, and the
//! most of the drawing's pixels). What doesn't move, the set without him, is kept for as long as the camera stands still
//! (`Studio`), and so is the picture he was last drawn on: then a new pose costs only him and the part of the picture round him,
//! put back as the set has it, drawn on, edged and halved, the rest as it was. The same picture as drawing it all anew, for
//! less: on a feed's 640 by 480, about two thirds of what it was.
//!
//! A feed's studio (`on_gpu`) is drawn on the graphics card where it can be (pms_draw::gpu3d, gpu.rs), the set and him every
//! picture, and read back: the same pictures, but for an edge pixel here and there, for a fraction of the CPU. Where it can't,
//! solid draws it, as above, for the same moment. A set's studio is always solid's.

mod gpu;
mod kit;
mod max;
mod stage;

use super::draw::Img;
use super::market::hash2;
use pms_draw::gpu3d::{Back, Drawn, EXTRA, Gpu3d, Job, Out, Plate, Step, Under};
use pms_draw::solid::{Cam, Ctx, Face, Frame, Mesh, Rgb, Sheets, V3, add, lerp, mul, place, sub};

pub(super) use max::{Body, MouthShape};
#[cfg(test)]
pub(super) use max::SKIN;

/// From where.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub(super) enum View {
    /// From the front, at the desk: the wide, the dutch angles and the fisheye are all this one.
    Front,
    /// From high overhead, looking down.
    Overhead,
    /// His profile, through the squeeze-toy bulls on the desk.
    Profile,
    /// From behind, past his shoulder to the monitors he faces.
    Behind,
    /// From the floor, looking up.
    Floor,
    /// From behind the cart of monitors on the floor, over their backs.
    Monitors,
    /// Low by the desk's front, looking up at him.
    LowDesk,
    /// Up in the lighting grid, looking down past the lamps.
    Grid,
    /// Through the squeeze-toy bulls, at the desk's height, closer than the profile.
    Bulls,
    /// Over the sound board's buttons.
    Board,
    /// Past the gold bull's horns.
    GoldBull,
    /// From the left of the room, a long lens: the arrow board on the far wall behind him.
    Left,
    /// From the right of the room, a long lens: the gold coin on the far wall behind him.
    Right,
    /// Beside the studio camera on the floor's left.
    Pedestal,
    /// High at the front, on a crane.
    Crane,
}

/// The cameras the cutaways cut between.
pub(super) const ROUND: [View; 12] =
    [View::Monitors, View::LowDesk, View::Grid, View::Bulls, View::Board, View::GoldBull, View::Left, View::Right, View::Pedestal, View::Crane, View::Behind, View::Floor];

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub(super) enum Arms {
    Up,
    PointYou,
    PointLeft,
    Smack,
    WindUp,
    Wide,
    Cross,
    Chop,
    Ear,
    Shrug,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub(super) enum Mouth {
    Shut,
    Talk,
    Yell,
    Grin,
}

/// What's in his hand.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub(super) enum Prop {
    None,
    Bull,
    Cleaver,
}

/// A pose to go to: the show's keyframes, which `Body` makes numbers of to go from one to the next.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub(super) struct Pose {
    pub arms: Arms,
    pub mouth: Mouth,
    /// Sideways, about 4 cm a step; and his head down, a step a nod.
    pub lean: i8,
    pub nod: i8,
    pub prop: Prop,
}

impl Pose {
    pub const fn of(arms: Arms, mouth: Mouth) -> Pose {
        Pose { arms, mouth, lean: 0, nod: 0, prop: Prop::None }
    }
}

/// `pose` as numbers: the hand that smacks comes down on the button, or with the cleaver on the bear.
pub(super) fn body(pose: &Pose) -> Body {
    let smack = if pose.prop == Prop::Cleaver { add(stage::bear_at(), [0.0, 0.12, 0.0]) } else { stage::button_top() };
    Body::of(pose, [smack[0] - stage::MAX_AT[0], smack[1], smack[2] - stage::MAX_AT[2]])
}

/// A moment in the studio as the show keys it: from which camera, Max's pose, the button lit or not, and the stir-fry's bear and
/// wok's flames, as `Scene` has them.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub(super) struct Set {
    pub view: View,
    pub pose: Pose,
    pub lit: bool,
    pub bear: Option<i32>,
    pub wok: Option<u32>,
}

impl Set {
    pub const fn front(pose: Pose) -> Set {
        Set { view: View::Front, pose, lit: false, bear: None, wok: None }
    }
}

/// Everything that moves in the studio: Max, the button lit or not, and the bear stir-fry's bear (how long since the chop, in
/// fifteenths of a second, less than none before it) and the wok's flames (which flicker, a frame of theirs at a time), when
/// they're out.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Scene {
    pub body: Body,
    pub lit: bool,
    pub bear: Option<i32>,
    pub wok: Option<u32>,
}

#[cfg(test)]
impl Scene {
    pub fn of(body: Body) -> Scene {
        Scene { body, lit: false, bear: None, wok: None }
    }
}

/// A camera in the room: its eye, the point it looks at, how much it takes in (degrees, top to bottom), how far it's rolled
/// (radians, clockwise: a dutch angle), and how much its lens bulges in the middle (a fisheye, 0 none).
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Lens {
    pub eye: V3,
    pub at: V3,
    pub fov: f32,
    pub roll: f32,
    pub fish: f32,
}

impl Lens {
    /// Each camera where it stands, looking where it does.
    pub fn of(view: View) -> Lens {
        let (eye, at, fov) = match view {
            View::Front => ([0.0, 1.1, -2.0], [0.0, 1.3, 0.2], 48.0),
            View::Overhead => ([0.0, 3.3, -1.25], [0.0, 1.1, 0.25], 50.0),
            View::Profile => ([-1.25, 1.18, -0.75], [0.05, 1.5, 0.1], 40.0),
            View::Behind => ([0.9, 2.6, 1.5], [-0.15, 1.2, -1.0], 54.0),
            View::Floor => ([0.15, 0.6, -2.1], [0.0, 1.65, 0.2], 54.0),
            View::Monitors => (add(stage::CART, [0.3, 1.36, -0.5]), [0.0, 1.45, 0.1], 34.0),
            View::LowDesk => ([0.5, 0.62, -1.95], [0.0, 1.45, 0.1], 46.0),
            View::Grid => ([-1.1, 3.3, -1.05], [0.0, 1.4, 0.15], 44.0),
            View::Bulls => ([-1.05, 1.06, -0.95], [0.0, 1.45, 0.05], 42.0),
            View::Board => ([-1.55, 1.5, -0.6], [0.0, 1.35, 0.05], 44.0),
            View::GoldBull => ([1.5, 1.2, -1.05], [0.0, 1.45, 0.05], 40.0),
            View::Left => ([-3.3, 1.5, -1.5], [0.0, 1.45, 0.1], 24.0),
            View::Right => ([2.8, 1.65, -2.2], [0.0, 1.45, 0.1], 24.0),
            View::Pedestal => ([-2.35, 1.6, -2.85], [0.0, 1.45, 0.1], 28.0),
            View::Crane => ([0.95, 2.9, -2.55], [0.0, 1.4, 0.2], 38.0),
        };
        Lens { eye, at, fov, roll: 0.0, fish: 0.0 }
    }

    /// Looking `k` of the way from where it looks to `p`.
    pub fn aim(self, p: V3, k: f32) -> Lens {
        Lens { at: lerp(self.at, p, k), ..self }
    }

    /// Its eye moved in toward what it looks at, to `k` as far (a dolly; past 1, back).
    pub fn dolly(self, k: f32) -> Lens {
        Lens { eye: add(self.at, mul(sub(self.eye, self.at), k)), ..self }
    }

    /// Its lens `z` times as long: as much narrower a view (a zoom; less than 1, wider).
    pub fn zoom(self, z: f32) -> Lens {
        let half = (self.fov.to_radians() / 2.0).tan() / z.max(0.05);
        Lens { fov: (2.0 * half.atan()).to_degrees().clamp(4.0, 150.0), ..self }
    }

    /// Its eye round the upright through what it looks at, `a` radians (an orbit; toward +x from in front).
    pub fn orbit(self, a: f32) -> Lens {
        let d = sub(self.eye, self.at);
        let (s, c) = a.sin_cos();
        Lens { eye: add(self.at, [d[0] * c - d[2] * s, d[1], d[0] * s + d[2] * c]), ..self }
    }

    /// Its eye up `dy` (a crane; less than none, down).
    pub fn crane(self, dy: f32) -> Lens {
        Lens { eye: add(self.eye, [0.0, dy, 0.0]), ..self }
    }

    pub fn rolled(self, a: f32) -> Lens {
        Lens { roll: self.roll + a, ..self }
    }

    /// Held by hand, `ms` in: its eye drifting up to `amp` (m) and what it looks at a little less, and its roll, smooth and never
    /// still, the same every time.
    pub fn by_hand(self, ms: i64, amp: f32, seed: u32) -> Lens {
        if amp <= 0.0 {
            return self;
        }
        let x = ms as f32 / 700.0;
        let drift = [wave(seed, x), wave(seed ^ 1, x * 1.17) * 0.7, wave(seed ^ 2, x * 0.9) * 0.5];
        let look = [wave(seed ^ 3, x * 1.3), wave(seed ^ 4, x * 1.1), 0.0];
        Lens { eye: add(self.eye, mul(drift, amp)), at: add(self.at, mul(look, amp * 0.5)), roll: self.roll + wave(seed ^ 5, x * 0.8) * amp * 0.6, ..self }
    }

    /// The renderer's camera, for a picture `w` by `h`.
    fn cam(&self, w: usize, h: usize) -> Cam {
        Cam::new(self.eye, self.at, self.fov, w, h).rolled(self.roll)
    }
}

/// A smooth wave through `x`, -1 to 1, the same every time: a step of `seed`'s hashes, eased from each to the next.
fn wave(seed: u32, x: f32) -> f32 {
    let i = x.floor();
    let f = x - i;
    let at = |n: f32| (hash2(seed, n as i32 as u32) % 1000) as f32 / 500.0 - 1.0;
    let k = f * f * (3.0 - 2.0 * f);
    at(i) + (at(i + 1.0) - at(i)) * k
}

/// Where his face is in the room, as `body` has him: what the cameras look at. Behind him, the back of his head.
pub(super) fn face(body: &Body, view: View) -> V3 {
    let (face, head) = max::face_at(body);
    add(if view == View::Behind { head } else { face }, stage::MAX_AT)
}

/// How much of the light is everywhere: the rest comes from above, to the left and in front.
const AMBIENT: f32 = 0.55;
/// Max's faces, for the line round him.
const MAX_ID: u16 = 1;
/// How many times finer than the screen a picture's drawn, each way, before it's halved.
const FINE: usize = 2;

/// The studio, as it was last drawn: the set without him through the camera that drew it (kept while the camera holds still); the
/// picture he was last drawn on, and the part of it he was drawn on (`Room`), all of it if a fisheye swelled it; and the last
/// picture (kept while nothing in it moves: the graphics over it change faster than the studio does).
#[derive(Default)]
pub(super) struct Studio {
    bare: Option<Bare>,
    work: Option<(Frame, Room)>,
    last: Option<(Scene, Lens, usize, usize, Img)>,
    /// How many times finer than the screen its pictures are drawn, each way: `FINE` (none said), or 1, drawn as they're shown.
    fine: usize,
    /// The graphics card, for a feed's studio (`on_gpu`); none for a set's.
    gpu: Option<Box<Gpu3d>>,
    /// The interview's people as the graphics card last drew them (`people`): over which rows, and the picture, for one it's
    /// late with.
    people: Option<(usize, usize, Vec<u8>)>,
    /// What the graphics card last drew of a stage (`staged`), kept the same way: a picture of its own, so that one late at a
    /// cut never stands in for the other's.
    stage: Option<(usize, usize, Vec<u8>)>,
}

/// The set without him through a camera, at the size it's drawn (twice the screen's): its colors, and how far each pixel is; and
/// once it's drawn on a second time (the camera's holding still), halved, as the screen has it.
struct Bare {
    lens: Lens,
    pw: usize,
    ph: usize,
    c: Vec<Rgb>,
    z: Vec<f32>,
    halved: Option<Vec<Rgb>>,
}

/// A part of the picture as it's drawn, in its pixels: from (`x0`, `y0`) to before (`x1`, `y1`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Room {
    x0: usize,
    y0: usize,
    x1: usize,
    y1: usize,
}

impl Room {
    fn all(pw: usize, ph: usize) -> Room {
        Room { x0: 0, y0: 0, x1: pw, y1: ph }
    }
}

/// The part of a picture `pw` by `ph` through `cam` that `faces` may be drawn on, and `grow` pixels round that: all of it for any
/// that's behind the camera, which projects nowhere sensible.
fn covers(faces: &[pms_draw::solid::Face], cam: &Cam, pw: usize, ph: usize, grow: usize) -> Room {
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for f in faces {
        for p in f.pts {
            let [x, y, z] = cam.screen(p);
            if z < 0.06 {
                return Room::all(pw, ph);
            }
            (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
        }
    }
    if x0 > x1 {
        return Room { x0: 0, y0: 0, x1: 0, y1: 0 };
    }
    let g = grow as f32;
    let clamp = |v: f32, most: usize| v.clamp(0.0, most as f32) as usize;
    Room { x0: clamp(x0.floor() - g, pw), y0: clamp(y0.floor() - g, ph), x1: clamp(x1.ceil() + g + 1.0, pw), y1: clamp(y1.ceil() + g + 1.0, ph) }
}

/// `fr`'s part `r` put back as `bare` has it: its colors and how far each pixel is, and nothing outlined.
fn put_back(fr: &mut Frame, bare: &Bare, r: Room) {
    for y in r.y0..r.y1 {
        let (a, b) = (y * fr.rw + r.x0, y * fr.rw + r.x1);
        fr.c[a..b].copy_from_slice(&bare.c[a..b]);
        fr.z[a..b].copy_from_slice(&bare.z[a..b]);
        fr.id[a..b].fill(0);
    }
}

/// Ink where one outlined face meets another, or what isn't outlined, `t` pixels thick, within `r`: as `Frame::outline`, which
/// would find nothing outside it, as nothing's outlined there.
fn outline(fr: &mut Frame, r: Room, t: usize) {
    let (rw, rh) = (fr.rw, fr.rh);
    let mut edge = Vec::new();
    for y in r.y0.saturating_sub(1)..r.y1.min(rh.saturating_sub(1)) {
        for x in r.x0.saturating_sub(1)..r.x1.min(rw.saturating_sub(1)) {
            let i = y * rw + x;
            if fr.id[i] != fr.id[i + 1] || fr.id[i] != fr.id[i + rw] {
                edge.push(i);
            }
        }
    }
    for i in edge {
        let (x0, y0) = (i % rw, i / rw);
        for dy in 0..t.min(rh - y0) {
            for dx in 0..t.min(rw - x0) {
                fr.c[(y0 + dy) * rw + x0 + dx] = [0, 0, 0];
            }
        }
    }
}

/// The screen's pixels in the part of it over `r` (of `c`, `pw` by `ph`, twice the screen's `w` each way) halved from `c` into
/// `out`, as `Frame::halved` halves all of it: each the four of the picture's it covers, evened out.
fn halve(c: &[Rgb], (pw, ph): (usize, usize), w: usize, r: Room, out: &mut [Rgb]) {
    let (sx0, sy0, sx1, sy1) = (r.x0 / 2, r.y0 / 2, r.x1.div_ceil(2), r.y1.div_ceil(2));
    for y in sy0..sy1.min(out.len() / w.max(1)) {
        for x in sx0..sx1.min(w) {
            let i = (y * 2).min(ph - 1) * pw + (x * 2).min(pw - 1);
            let (right, below) = (usize::from(x * 2 + 1 < pw), if y * 2 + 1 < ph { pw } else { 0 });
            let p = [c[i], c[i + right], c[i + below], c[i + below + right]];
            out[y * w + x] = std::array::from_fn(|k| ((p.iter().map(|c| u32::from(c[k])).sum::<u32>()) / 4) as u8);
        }
    }
}

/// Which maps the jacket reflects: the room's (earth.rs's), and the arena's once NOVIDEO's traced it (novideo.rs's `arena`). New
/// whenever either is.
fn maps_generation() -> u64 {
    let arena = crate::novideo::arena().map_or(0, |a| a.as_ptr() as u64 ^ a.len() as u64);
    crate::iss::earth::room_generation().wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ arena
}

/// The maps as the graphics card takes them, from register t5 on: the room, and after it the arena (gpu.hlsl's `Arena`), if
/// it's there and the room is.
fn jacket_maps() -> Vec<pms_draw::gpu3d::Map> {
    let mut maps = crate::iss::earth::room_maps();
    if maps.len() == 1
        && let Some(arena) = crate::novideo::arena().and_then(cube_map)
    {
        maps.push(arena);
    }
    maps
}

/// A cube map's file (a DDS of six faces of BC1 blocks with all their sizes, as the room's is) as the graphics card takes it;
/// none, if it isn't one.
fn cube_map(file: &'static [u8]) -> Option<pms_draw::gpu3d::Map> {
    const HEADERS: usize = 148;
    const BC1: u32 = 71;
    let word = |at: usize| file.get(at..at + 4).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    let (size, levels, format) = (word(16), word(28), word(128));
    let face: usize = (0..levels.min(16)).map(|l| ((size >> l).max(1).div_ceil(4) as usize).pow(2) * 8).sum();
    let sound = word(0) == 0x2053_4444 && word(84) == u32::from_le_bytes(*b"DX10") && word(12) == size && format == BC1 && size >= 4 && (1..=16).contains(&levels) && file.len() == HEADERS + 6 * face;
    sound.then(|| pms_draw::gpu3d::Map { size, levels, format: windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_BC1_UNORM, bytes: &file[HEADERS..] })
}

impl Studio {
    /// A studio whose pictures are drawn `k` times finer than the screen each way (`FINE`, or 1: as they're shown).
    #[cfg(test)]
    pub fn drawn_finer(k: usize) -> Studio {
        Studio { fine: k.clamp(1, FINE), ..Studio::default() }
    }

    /// A feed's studio on `gpu`, a test's device, its shaders compiled and ready.
    #[cfg(test)]
    pub fn on(gpu: std::sync::Arc<pms_draw::straight::Gpu>) -> Studio {
        Studio { gpu: Some(Box::new(Gpu3d::on(gpu::program(), gpu, None).with_maps_from(maps_generation, jacket_maps))), ..Studio::default() }
    }

    /// Whether its graphics card has drawn the interview's people.
    #[cfg(test)]
    pub fn drew_people(&self) -> bool {
        self.people.is_some()
    }

    /// Whether its graphics card has drawn a stage (`staged`).
    #[cfg(test)]
    pub fn drew_stage(&self) -> bool {
        self.stage.is_some()
    }

    /// Whether it draws on the graphics card now.
    #[cfg(test)]
    pub fn gpu_ready(&self) -> bool {
        self.gpu.as_ref().is_some_and(|g| g.is_ready())
    }

    /// A feed's studio: drawn on the graphics card where it can be (pms_draw::gpu3d), by solid where it can't.
    pub fn on_gpu() -> Studio {
        Studio { gpu: Some(Box::new(Gpu3d::new(gpu::program()).with_maps_from(maps_generation, jacket_maps))), ..Studio::default() }
    }

    /// `scene` through `lens`, in the rows above `rows` of `out`.
    pub fn film(&mut self, scene: &Scene, lens: &Lens, out: &mut Img, rows: i32) {
        let (w, h) = (out.w, rows.clamp(0, out.h as i32) as usize);
        if w == 0 || h == 0 {
            return;
        }
        if !self.last.as_ref().is_some_and(|(s, l, lw, lh, _)| s == scene && l == lens && (*lw, *lh) == (w, h)) {
            super::spent::three_d(|| self.draw(scene, lens, w, h));
        }
        if let Some((.., img)) = &self.last {
            out.px[..w * h * 4].copy_from_slice(&img.px);
        }
    }

    /// Draws `scene` through `lens`, `w` by `h`, as the last picture: on the graphics card, where this studio has one and it
    /// can; by solid where it can't, or where it's late with a picture and there's none before to stand in for it.
    fn draw(&mut self, scene: &Scene, lens: &Lens, w: usize, h: usize) {
        let k = if self.fine == 0 { FINE } else { self.fine };
        let (pw, ph) = (w * k, h * k);
        let cam = lens.cam(pw, ph);
        let cast = cast(scene);
        if k == FINE
            && let Some(gpu) = self.gpu.as_mut()
            && let Some(extra) = gpu::words()
        {
            let plate = Plate { w, h, under: Under::Room { step: 1.0 / lens.cam(w, h).basis().4 }, fixed: stage::STAGE.as_slice(), faces: &cast, cam: &cam, ambient: AMBIENT, ink: k as u32, fish: lens.fish, extra };
            let (of, mut img) = match self.last.take() {
                Some((s, l, lw, lh, img)) if (lw, lh) == (w, h) => (Some((s, l)), img),
                _ => (None, Img::new(w, h)),
            };
            match gpu.draw(&plate, &mut img.px) {
                Drawn::Fresh => {
                    // What solid kept to draw less goes: the graphics card draws all of it every time.
                    (self.bare, self.work) = (None, None);
                    self.last = Some((*scene, *lens, w, h, img));
                    return;
                }
                // The picture before stays, as what it was of: the next is drawn afresh.
                Drawn::Late if let Some((s, l)) = of => {
                    self.last = Some((s, l, w, h, img));
                    return;
                }
                Drawn::Late | Drawn::No => {}
            }
        }
        let img = self.solid(lens, w, h, &cam, &cast);
        self.last = Some((*scene, *lens, w, h, img));
    }

    /// `faces` over the rows `top` to `top + h` of `img`, lit with `ambient` of the light everywhere, through `cam` (made for a
    /// picture twice their size), outlined and halved, as the interview's people are (interview.rs's `render`): on the graphics
    /// card, where this studio has one and it can. Whether it did; or, if it's late, whether the people it last drew there stand in.
    pub fn people(&mut self, img: &mut Img, top: usize, h: usize, faces: &[Face], cam: &Cam, ambient: f32) -> bool {
        let Some(gpu) = self.gpu.as_mut() else { return false };
        let w = img.w;
        let rows = top * w * 4..(top + h) * w * 4;
        if w == 0 || h == 0 || rows.end > img.px.len() {
            return false;
        }
        let (had, mut out) = match self.people.take() {
            Some((t, n, px)) if (t, n) == (top, h) && px.len() == rows.len() => (true, px),
            _ => (false, vec![0; rows.len()]),
        };
        let plate = Plate { w, h, under: Under::Picture(&img.px[rows.clone()]), fixed: &[], faces, cam, ambient, ink: 2, fish: 0.0, extra: [[0; 4]; EXTRA] };
        let drawn = gpu.draw(&plate, &mut out);
        if drawn == Drawn::Fresh || (drawn == Drawn::Late && had) {
            img.px[rows].copy_from_slice(&out);
            self.people = Some((top, h, out));
            return true;
        }
        false
    }

    /// Whether its graphics card can draw now (it may still be late, or fail, a picture at a time): if it can't yet, what it needs
    /// is seen to for a later picture.
    pub fn gpu_now(&mut self) -> bool {
        self.gpu.as_mut().is_some_and(|g| g.ready())
    }

    /// What `steps` ask for (faces, each run with its own light; outlines; passes over it all) over the rows `top` to `top + h` of
    /// `img`, at twice the screen's size and halved, their faces taking what they take from `sheets`: on the graphics card, where
    /// this studio has one and it can (money/musical's scene). Whether it did; or, if it's late, whether the last it drew there
    /// stands in.
    pub fn staged(&mut self, img: &mut Img, top: usize, h: usize, steps: Vec<Step<'_>>, sheets: &Sheets<'_>) -> bool {
        let Some(gpu) = self.gpu.as_mut() else { return false };
        let w = img.w;
        let rows = top * w * 4..(top + h) * w * 4;
        if w == 0 || h == 0 || rows.end > img.px.len() {
            return false;
        }
        let (had, mut out) = match self.stage.take() {
            Some((t, n, px)) if (t, n) == (top, h) && px.len() == rows.len() => (true, px),
            _ => (false, vec![0; rows.len()]),
        };
        let mut words = [[0u32; 4]; 9];
        words[..EXTRA].copy_from_slice(&gpu::words().unwrap_or([[0; 4]; EXTRA]));
        let job = Job { rw: w * 2, rh: h * 2, w, h, back: Back::Picture(&img.px[rows.clone()]), steps, bend: 0.0, words, far: pms_draw::gpu3d::ROOM_FAR, maps: true };
        let drawn = gpu.job_with(&job, sheets, Out::Bgra(&mut out));
        if drawn == Drawn::Fresh || (drawn == Drawn::Late && had) {
            img.px[rows].copy_from_slice(&out);
            self.stage = Some((top, h, out));
            return true;
        }
        false
    }

    /// solid's picture of the set and `cast` through `lens`, `w` by `h`, drawn `cam`'s size and halved: the set kept while the
    /// camera holds still, and only what's round the cast drawn again.
    fn solid(&mut self, lens: &Lens, w: usize, h: usize, cam: &Cam, cast: &Mesh) -> Img {
        let k = if self.fine == 0 { FINE } else { self.fine };
        let (pw, ph) = (w * k, h * k);
        if !self.bare.as_ref().is_some_and(|b| b.lens == *lens && (b.pw, b.ph) == (pw, ph)) {
            (self.bare, self.work) = (None, None);
            // The room at the screen's size, each of its pixels four of the picture's; the set over it, finer.
            let room = stage::room(&lens.cam(w, h), lens.eye, w, h, AMBIENT);
            let mut c = Vec::with_capacity(pw * ph);
            for y in 0..ph {
                let row = &room.c[(y / k) * w..(y / k + 1) * w];
                for x in 0..pw {
                    c.push(row[x / k]);
                }
            }
            let mut fr = Frame::of(pw, ph, c, vec![f32::MAX; pw * ph], vec![0; pw * ph]);
            fr.draw(&stage::STAGE, cam, AMBIENT, &Ctx::default());
            self.bare = Some(Bare { lens: *lens, pw, ph, c: fr.c, z: fr.z, halved: None });
        }
        let Some(bare) = &mut self.bare else { return Img::new(w, h) };
        // The picture he was last drawn on, put back as the set has it where he was; or, the first time, the set.
        let (mut fr, again) = match self.work.take() {
            Some((mut fr, was)) => {
                put_back(&mut fr, bare, was);
                (fr, true)
            }
            None => (Frame::of(pw, ph, bare.c.clone(), bare.z.clone(), vec![0; pw * ph]), false),
        };
        fr.draw(cast, cam, AMBIENT, &Ctx::default());
        // A line round him, a pixel of the screen's thick, where he is.
        let thick = k;
        let mut on = covers(cast, cam, pw, ph, thick + 2);
        outline(&mut fr, on, thick);
        // Halved: where he is, onto the set as the screen has it; and all of it the first time, or with a fisheye, which swells it all.
        if lens.fish > 0.0 {
            fisheye(&mut fr.c, pw, ph, lens.fish);
            on = Room::all(pw, ph);
        }
        let halved = if k == 1 {
            fr.c.clone()
        } else if lens.fish > 0.0 {
            fr.halved(w, h)
        } else if again {
            let mut out = bare.halved.get_or_insert_with(|| fr_halved(&bare.c, pw, ph, w, h)).clone();
            halve(&fr.c, (pw, ph), w, on, &mut out);
            out
        } else {
            fr.halved(w, h)
        };
        let mut img = Img::new(w, h);
        for (px, c) in img.px.as_chunks_mut::<4>().0.iter_mut().zip(halved) {
            px[..3].copy_from_slice(&[c[2], c[1], c[0]]);
        }
        self.work = Some((fr, on));
        img
    }
}

/// What moves in `scene`, drawn over the set: Max, the button, and the stir-fry's bear and wok when they're out.
fn cast(scene: &Scene) -> Mesh {
    let mut cast = place(&max::figure(&scene.body, MAX_ID), [1.0; 3], [0.0; 3], stage::MAX_AT);
    cast.extend(stage::button(scene.lit));
    if let Some(chop) = scene.bear {
        cast.extend(stage::bear(chop));
    }
    if let Some(flames) = scene.wok {
        cast.extend(stage::wok(flames));
    }
    cast
}

/// `c`, `pw` by `ph`, halved to the screen's `w` by `h`.
fn fr_halved(c: &[Rgb], pw: usize, ph: usize, w: usize, h: usize) -> Vec<Rgb> {
    let mut out = vec![[0; 3]; w * h];
    halve(c, (pw, ph), w, Room::all(pw, ph), &mut out);
    out
}

/// A fisheye on a picture `w` by `h`: its middle swollen to `1 / (1 - k)` times as big, its corners where they were.
fn fisheye(c: &mut Vec<Rgb>, w: usize, h: usize, k: f32) {
    let (mx, my) = (w as f32 / 2.0, h as f32 / 2.0);
    let reach2 = (mx * mx + my * my).max(1.0);
    let mut out = Vec::with_capacity(w * h);
    for y in 0..h {
        let dy = y as f32 + 0.5 - my;
        for x in 0..w {
            let dx = x as f32 + 0.5 - mx;
            let bend = 1.0 - k * (1.0 - (dx * dx + dy * dy) / reach2);
            let (sx, sy) = ((mx + dx * bend) as usize, (my + dy * bend) as usize);
            out.push(c[sy.min(h - 1) * w + sx.min(w - 1)]);
        }
    }
    *c = out;
}

/// Where a point of the room is on a picture `w` by `h` through `lens`, before any fisheye: across, down, and how far.
#[cfg(test)]
pub(super) fn on_screen(lens: &Lens, w: usize, h: usize, p: V3) -> V3 {
    lens.cam(w, h).screen(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIEWS: [View; 5] = [View::Front, View::Overhead, View::Profile, View::Behind, View::Floor];

    /// Whether a color is him: his skin, his eyes' red rims or their black, his hair, his shirt.
    fn him(c: Rgb) -> bool {
        [max::SKIN, [120, 84, 64], [236, 50, 50], [16, 12, 20], [206, 212, 232], [132, 138, 160], [250, 250, 255]].iter().any(|m| (0..3).all(|i| (i32::from(c[i]) - i32::from(m[i])).abs() < 90))
    }

    fn shot(view: View, body: &Body, w: usize, h: usize) -> (Img, (i32, i32)) {
        let lens = Lens::of(view).aim(face(body, view), 0.8).dolly(0.6);
        let mut img = Img::new(w, h);
        Studio::default().film(&Scene::of(*body), &lens, &mut img, h as i32);
        let [x, y, _] = on_screen(&lens, w, h, face(body, view));
        (img, (x as i32, y as i32))
    }

    #[test]
    fn every_camera_sees_his_face() {
        let body = body(&Pose::of(Arms::Wide, Mouth::Shut));
        for view in VIEWS.into_iter().chain(ROUND) {
            for (w, h) in [(64, 40), (170, 80)] {
                let (img, (x, y)) = shot(view, &body, w, h);
                assert!(x > 0 && y > 0 && x < w as i32 && y < h as i32, "{view:?}: {x}, {y}");
                let c = img.get(x, y);
                assert!(him(c), "{view:?} at {w}x{h}: {c:?}");
            }
        }
        let mut img = Img::new(1, 1);
        Studio::default().film(&Scene::of(body), &Lens::of(View::Front), &mut img, 1);
    }

    #[test]
    fn a_camera_that_holds_still_keeps_the_set_and_redraws_only_him() {
        let (a, b) = (Scene::of(body(&Pose::of(Arms::Up, Mouth::Yell))), Scene::of(body(&Pose::of(Arms::Cross, Mouth::Shut))));
        let lens = Lens::of(View::Front);
        let mut s = Studio::default();
        let (mut ia, mut ib, mut fresh) = (Img::new(64, 40), Img::new(64, 40), Img::new(64, 40));
        s.film(&a, &lens, &mut ia, 40);
        let kept = s.bare.as_ref().map(|b| b.c.as_ptr());
        s.film(&b, &lens, &mut ib, 40);
        assert_eq!(kept, s.bare.as_ref().map(|b| b.c.as_ptr()), "the set drawn once");
        Studio::default().film(&b, &lens, &mut fresh, 40);
        assert!(ib.px == fresh.px, "and what's drawn on it is what would have been drawn whole");
        // And again, and back: where he was is put back as the set has it, so nothing of a pose before stays.
        for (scene, img) in [(&a, &ia), (&b, &ib), (&a, &ia)] {
            let mut again = Img::new(64, 40);
            s.film(&Scene { lit: !scene.lit, ..*scene }, &lens, &mut again, 40);
            s.film(scene, &lens, &mut again, 40);
            assert!(again.px == img.px, "the same picture as the first time");
        }
        // A fisheye swells all of it: the picture after it is still as if drawn whole.
        let fish = Lens { fish: 0.3, ..lens };
        let (mut after, mut whole) = (Img::new(64, 40), Img::new(64, 40));
        s.film(&a, &fish, &mut after, 40);
        s.film(&b, &fish, &mut after, 40);
        Studio::default().film(&b, &fish, &mut whole, 40);
        assert!(after.px == whole.px, "after a fisheye too");
        let differ = (0..64 * 40).filter(|i| ia.get(i % 64, i / 64) != ib.get(i % 64, i / 64)).count();
        assert!(differ > 40 && differ < 64 * 40 / 2, "{differ} pixels changed");
        // The camera moved: the set's drawn again, and everything's moved.
        let mut moved = Img::new(64, 40);
        s.film(&b, &lens.dolly(0.9), &mut moved, 40);
        let differ = (0..64 * 40).filter(|i| moved.get(i % 64, i / 64) != ib.get(i % 64, i / 64)).count();
        assert!(differ > 64 * 40 / 3, "{differ} pixels changed");
    }

    #[test]
    fn the_camera_moves_as_it_says() {
        let l = Lens::of(View::Front);
        let d = |l: &Lens| pms_draw::solid::dot(sub(l.eye, l.at), sub(l.eye, l.at)).sqrt();
        assert!((d(&l.dolly(0.5)) - d(&l) / 2.0).abs() < 1e-4, "half as far");
        assert!((d(&l.orbit(1.0)) - d(&l)).abs() < 1e-4, "round, as far");
        assert!(l.zoom(2.0).fov < l.fov && l.zoom(0.5).fov > l.fov);
        assert!((l.zoom(2.0).zoom(0.5).fov - l.fov).abs() < 1e-3);
        assert_eq!(l.crane(0.5).eye[1], l.eye[1] + 0.5);
        assert_eq!(l.by_hand(1234, 0.03, 7), l.by_hand(1234, 0.03, 7), "the same every time");
        assert_ne!(l.by_hand(1234, 0.03, 7), l.by_hand(1300, 0.03, 7), "and never still");
        // A fisheye leaves the corners and swells the middle.
        let mut c: Vec<Rgb> = (0..16 * 16).map(|i| [(i % 16) as u8 * 16, (i / 16) as u8 * 16, 0]).collect();
        let was = c.clone();
        fisheye(&mut c, 16, 16, 0.4);
        assert_eq!(c[0], was[0]);
        assert_ne!(c[16 * 4 + 4], was[16 * 4 + 4]);
    }
}
