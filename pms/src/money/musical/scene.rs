//! A moment of the musical drawn: the sets (pms-livinginabox's `musical`) where the moment's `Set` puts them, the people, the mice
//! and the light, on the graphics card where there is one (studio.rs's `staged`) and on the processor otherwise, the two alike.
//!
//! The light, by era. While the box stands its faces are lit by the stage's bake (pms-livinginabox's `Stage`: six layers, each as `Light::layers`
//! has it, summed into the lightmap sheet each frame), and whatever moves by its probes; till NOVIDEO has baked it, the box is
//! drawn as RAY SEX OFF draws its room (lit from one way, flat), tagged in its corner. In the arena everything's in the dark
//! (`NAVY`) and lit by the rig's spots: the set where it stands, pixel by pixel; the people and the mice each as a whole, by the
//! light where they stand (solid's `Lamps::onto`), with the LED walls' spill on their backs. Up to `BEAMS` of the spots show in
//! the haze.
//!
//! On the processor alone it's drawn cheaper: the set lit pixel by pixel by its brightest `CPU_SPOTS` (the bodies by them all),
//! `CPU_BEAMS` in the haze, the mice no finer than the low level, and the pop-out at its own size, not twice it. What's made
//! the same for every TV at a moment (his face on the LED walls, the mice) is kept from one TV to the next.
//!
//! What faces show is on solid's sheets: Lena's (her picture, or the missing texture's checks), the LED walls' (the main wall,
//! the columns and the booth's strip side by side, and what's lettered: the pulpits' names, GEMM's digits), and the stage's
//! light.

use super::cast::{self, Level};
use super::{BEAT, LedShow, Moment, Mouse};
use pms_draw::gpu3d::Step;
use pms_draw::solid::{BEAMS, Beams, Cam, Ctx, Effect, Face, Frame, Lamps, Mat, Mesh, Rgb, Sheet, Sheets, Spot, V3, add, color, dot, shade, sub};
use crate::lang::money as t;
use crate::money::draw::{Img, Role, role, text, width};
use crate::money::package::Lay;
use crate::money::studio::Studio;
use pms_livinginabox::musical::stage::Stage;
use pms_livinginabox::musical::{self as sets, Glow, Id, Motion, Paint, Screen};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{LazyLock, OnceLock};

/// The sheets' places: Lena's picture, and the LED walls' (with what's lettered); the stage's light is solid's `LIGHT_SHEET`.
const LENA: u8 = 0;
const LEDS: u8 = 1;
const LENA_PIXELS: usize = pms_livinginabox::LENA_PIXELS;

/// Where things are on the LED sheet (x, y, across, down): each screen's LEDs, Lena's board on a set (her picture 4 by 4), the
/// pulpits' names, GEMM's digits.
const WALL: [u16; 4] = [0, 0, 40, 32];
const COLUMNS: [[u16; 4]; 2] = [[40, 0, 16, 64], [56, 0, 16, 64]];
const STRIP: [u16; 4] = [0, 64, 36, 12];
const BOARD: [u16; 4] = [36, 64, 4, 4];
const NAMES: [[u16; 4]; 2] = [[0, 76, 40, 7], [0, 83, 40, 7]];
const DIGITS: [u16; 4] = [0, 90, 48, 36];
const LED_W: usize = 72;
const LED_H: usize = 126;

/// The arena's dark, every way. What's behind everything.
const NAVY: [f32; 3] = [0.03, 0.035, 0.06];
const DARK: Rgb = [8, 8, 12];
/// How much of the LED walls' light falls on the backs of what's in front of them.
const SPILL: f32 = 0.25;
/// How much of the bake's light the box is drawn with: NOVIDEO's bake lights the back wall's middle about 1.2 at the key's full
/// level, which leaves Cornell's white walls white all over; the look wanted has it about 0.55.
const EXPOSURE: f32 = 0.5;
/// How much more of the bake's light whatever moves has than the set, and the light from the camera's side on its fronts, as much
/// as the brightest light up has of it: a music video lights its faces, whatever Cornell measured.
const BODIES: f32 = 1.7;
const FRONT: [f32; 3] = [0.34, 0.32, 0.30];
const FRONT_LIVE: [f32; 3] = [0.13, 0.13, 0.15];
/// RAY SEX OFF's light everywhere on the set; the people's, as the interview has it.
const PLAIN: f32 = 0.5;
const PEOPLE: f32 = 0.6;
/// On the processor, how many spots light the set pixel by pixel (the brightest), and how many beams show in the haze.
const CPU_SPOTS: usize = 6;
const CPU_BEAMS: usize = 4;
/// A mouse's height to its ears' tips, for how big it is on the picture.
const MOUSE_TALL: f32 = 1.17;
/// Where the mice's outline numbers start, past the sets' and the people's.
const MICE_ID: u16 = 1000;
/// The missing texture's colors; the LEDs' white; NOVID's lime.
const MAGENTA: Rgb = [255, 0, 255];
const BLACK: Rgb = [0, 0, 0];
const LED_WHITE: Rgb = [255, 250, 236];
const LIME: Rgb = sets::LIME;

/// The stage's light, once NOVIDEO's baked it.
fn bake() -> Option<&'static Stage> {
    crate::novideo::stage()
}

/// How the set's faces are lit: RAY SEX OFF's way (the box unbaked), by the stage's bake, or live (the arena).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Lit {
    Plain,
    Baked,
    Live,
}

/// What's kept from one picture to the next: the sheets, and what they were made from; his face as the IMAG camera last had
/// it, and what of the people it was made from (`faces_key`); the mice last built, each with which it was, at what level, and as
/// what it was (another TV at the same moment takes them as they are).
#[derive(Default)]
struct Kept {
    leds: Option<Sheet>,
    light: Option<(u64, Sheet)>,
    face: Option<(u64, Vec<Rgb>)>,
    mice: Vec<(usize, Level, Mouse, Rc<Mesh>)>,
}

impl Kept {
    /// The sheets as `lit` draws with them.
    fn sheets(&self, lit: Lit) -> Sheets<'_> {
        [Some(lena()), self.leds.as_ref(), self.light.as_ref().map(|(_, s)| s).filter(|_| lit == Lit::Baked)]
    }
}

thread_local! {
    static KEPT: RefCell<Kept> = RefCell::new(Kept::default());
}

/// `m` drawn over the rows 0 to `rows` of `img`.
pub(in crate::money) fn render(img: &mut Img, lay: &Lay, rows: i32, m: &Moment, plates: &mut Studio) {
    render_with(img, lay, rows, m, plates, bake());
}

/// The same, the box lit by `baked`.
fn render_with(img: &mut Img, lay: &Lay, rows: i32, m: &Moment, plates: &mut Studio, baked: Option<&Stage>) {
    let (w, h) = (img.w, rows.clamp(0, img.h as i32) as usize);
    if w == 0 || h == 0 {
        return;
    }
    let small = w <= 160;
    crate::money::spent::three_d(|| {
        KEPT.with_borrow_mut(|kept| {
            img.rect(0, 0, w as i32, h as i32, DARK);
            let staged = plates.gpu_now() && {
                let scene = Scene::of(m, w, h, small, true, baked, kept);
                scene.on_gpu(img, h, plates, &kept.sheets(scene.lit))
            };
            // The graphics card couldn't (late with nothing to stand in, or gone): staged again, as the processor draws it.
            if !staged {
                let scene = Scene::of(m, w, h, small, false, baked, kept);
                scene.on_cpu(img, h, &kept.sheets(scene.lit));
            }
        });
    });
    if baked.is_none() && m.ms < i64::from(sets::TURN) && lay.fine() {
        tag(img, lay);
    }
}

/// What's drawn, as solid's faces: each run with its light, the camera, and the beams in the haze.
struct Scene {
    /// Drawn at twice the screen's size and halved; or, the pop-out on the processor alone, at its size (a quarter of the work).
    fine: bool,
    cam: Cam,
    lit: Lit,
    draws: Vec<(Rc<Mesh>, Ctx, f32)>,
    beams: Option<Beams>,
    /// What's done over it all after: fog for depth, then (after the beams) the fisheye.
    fog: f32,
    lens: f32,
}

impl Scene {
    fn of(m: &Moment, w: usize, h: usize, small: bool, gpu: bool, baked: Option<&Stage>, kept: &mut Kept) -> Scene {
        let ms = m.ms;
        let arena = ms >= i64::from(sets::TURN);
        let fine = gpu || small;
        let cam = if fine { m.cam.sized(w * 2, h * 2) } else { m.cam.sized(w, h) };
        let lit = if arena {
            Lit::Live
        } else if baked.is_some() {
            Lit::Baked
        } else {
            Lit::Plain
        };
        let eye = cam.basis().0;
        // The spots that are on; on the processor, the set's lit by the brightest `CPU_SPOTS` of them, pixel by pixel (the bodies
        // by them all).
        let mut lamps = Lamps::default();
        for s in m.light.spots.iter().filter(|s| s.rgb.iter().any(|c| *c > 0.0)).take(pms_draw::solid::SPOTS) {
            lamps.add(*s);
        }
        let mut set_lamps = lamps;
        if !gpu && set_lamps.n > CPU_SPOTS {
            let bright = |s: &Spot| s.rgb.iter().fold(0.0f32, |a, b| a.max(*b));
            set_lamps.spots[..set_lamps.n].sort_by(|a, b| bright(b).total_cmp(&bright(a)));
            set_lamps.n = CPU_SPOTS;
        }
        // The pictures: the LED walls', and the stage's light as this moment's levels have it.
        let leds = led_sheet(m, small, &mut kept.face);
        let spill = leds.spill;
        kept.leds = Some(leds.sheet);
        let layers = m.light.layers.map(|l| l.map(|c| c * EXPOSURE));
        if let (Lit::Baked, Some(b)) = (lit, baked) {
            let key = layers_key(&layers);
            if kept.light.as_ref().is_none_or(|(k, _)| *k != key) {
                kept.light = Some((key, light_sheet(b, &layers, key)));
            }
        }
        let mut draws = Vec::new();
        // The sets.
        let faces = set_faces(m, lit, small);
        let ctx = match lit {
            Lit::Plain => Ctx { eye, lamps: (set_lamps.n > 0).then_some(set_lamps), ..Ctx::default() },
            Lit::Baked => Ctx { eye, probe: baked.map(|b| b.probe([0.0, 1.4, sets::DEEP / 2.0], &layers)), lamps: (set_lamps.n > 0).then_some(set_lamps), ..Ctx::default() },
            Lit::Live => Ctx { eye, probe: Some([NAVY; 6]), lamps: (set_lamps.n > 0).then_some(set_lamps), ..Ctx::default() },
        };
        draws.push((Rc::new(faces), ctx, PLAIN));
        // Whatever moves, each body lit as a whole where it stands; and from in front, by what light there is (none, in the black).
        let lit_by = |of: &mut dyn Iterator<Item = [f32; 3]>| of.flatten().fold(0.0f32, f32::max).min(1.0);
        let up = if arena { lit_by(&mut m.light.spots.iter().map(|s| s.rgb)) } else { lit_by(&mut m.light.layers.iter().copied()) };
        let body = |at: V3| -> Ctx {
            match lit {
                Lit::Plain => Ctx { eye, ..Ctx::default() },
                Lit::Baked => {
                    let mut cube = baked.map_or([[0.5; 3]; 6], |b| b.probe(at, &layers)).map(|c| c.map(|v| v * BODIES));
                    lamps.onto(at, &mut cube);
                    for (o, f) in cube[5].iter_mut().zip(FRONT) {
                        *o += f * up;
                    }
                    Ctx { eye, probe: Some(cube), ..Ctx::default() }
                }
                Lit::Live => {
                    let mut cube = [NAVY; 6];
                    lamps.onto(at, &mut cube);
                    for (o, s) in cube[4].iter_mut().zip(spill) {
                        *o += s;
                    }
                    for (o, f) in cube[5].iter_mut().zip(FRONT_LIVE) {
                        *o += f * up;
                    }
                    Ctx { eye, probe: Some(cube), ..Ctx::default() }
                }
            }
        };
        for (at, faces) in people(m.people) {
            draws.push((Rc::new(faces), body(at), PEOPLE));
        }
        for (at, faces) in mice(m.mice, &m.cam.sized(w * 2, h * 2), small, gpu, &mut kept.mice) {
            draws.push((faces, body(at), PEOPLE));
        }
        // The beams in the haze: on a set, two at most; on the processor, `CPU_BEAMS`.
        let most = if small { 2 } else if gpu { BEAMS } else { CPU_BEAMS };
        let shown: Vec<Spot> = m.light.beams.iter().filter_map(|k| m.light.spots.get(*k).copied()).take(most).collect();
        let beams = (!shown.is_empty() && m.light.haze > 0.0).then(|| Beams::through(&cam, &shown, m.light.haze)).map(|b| if gpu || !fine { b } else { b.coarse() });
        // Everything's in the one depth pass already (the set, the people, the mice), as a shot that wants it all so (`fx.all`) has it.
        Scene { fine, cam, lit, draws, beams, fog: m.fx.fog, lens: m.fx.lens }
    }

    /// What's done over the faces, in order: the outlines, the fog, the beams, the lens.
    fn passes(&self) -> Vec<Effect> {
        let mut out = Vec::new();
        if self.fog > 0.0 {
            out.push(Effect::Fog { thick: self.fog, col: DARK });
        }
        out.extend(self.beams.map(Effect::Beams));
        if self.lens != 0.0 {
            out.push(Effect::Lens { k: self.lens });
        }
        out
    }

    /// Drawn on the graphics card; whether it was.
    fn on_gpu(&self, img: &mut Img, h: usize, plates: &mut Studio, sheets: &Sheets<'_>) -> bool {
        if !self.fine {
            return false;
        }
        let mut steps: Vec<Step<'_>> = self.draws.iter().filter(|(f, ..)| !f.is_empty()).map(|(faces, ctx, ambient)| Step::Faces { faces, cam: &self.cam, ambient: *ambient, ctx: Box::new(*ctx), kept: false }).collect();
        steps.push(Step::Outline { t: 2, col: [0, 0, 0] });
        steps.extend(self.passes().into_iter().map(Step::Effect));
        plates.staged(img, 0, h, steps, sheets)
    }

    /// Drawn by solid, at twice the size and halved.
    fn on_cpu(&self, img: &mut Img, h: usize, sheets: &Sheets<'_>) {
        let w = img.w;
        let k = if self.fine { 2 } else { 1 };
        let (rw, rh) = (w * k, h * k);
        let back: Vec<Rgb> = (0..rw * rh).map(|i| img.get(((i % rw) / k) as i32, ((i / rw) / k) as i32)).collect();
        let mut fr = Frame::of(rw, rh, back, vec![f32::MAX; rw * rh], vec![0; rw * rh]);
        for (faces, ctx, ambient) in &self.draws {
            fr.draw_with(faces, &self.cam, *ambient, ctx, sheets);
        }
        // A pixel of the screen's thick, either way.
        fr.outline(k as f32 / 2.0);
        for e in self.passes() {
            fr.effect(e);
        }
        let px = if self.fine { fr.halved(w, h) } else { fr.c };
        for (i, c) in px.into_iter().enumerate() {
            img.set((i % w) as i32, (i / w) as i32, c);
        }
    }
}

// --- The sets -----------------------------------------------------------------------------------------------------------------

/// The sets' faces for `m`, each piece where `m.set` puts it, painted as `lit` has them.
fn set_faces(m: &Moment, lit: Lit, small: bool) -> Mesh {
    let s = m.set;
    let motion = Motion { sides: s.sides, back: s.back, ceiling: s.ceiling, blocks: s.blocks, booth: s.booth, pulpits: s.pulpits, cracks: s.cracks };
    let ms = m.ms.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
    let mut out = Vec::with_capacity(4096);
    for piece in sets::sets() {
        // On a set the rig's lamps go; the teapot, once it's in his hands (the people's mesh has it).
        if !piece.era.at(ms) || (small && piece.id == Id::Lamps) || (piece.id == Id::Teapot && s.teapot >= 0.5) {
            continue;
        }
        let id = piece.id as u16;
        let mut add_face = |f: &sets::SetFace| {
            if let Some(mat) = mat(f.paint, lit, small, m) {
                out.push(Face { pts: f.pts, n: f.n, mat, obj: f.pts, id });
            }
        };
        if small && piece.id == Id::Teapot {
            // On a set the teapot's cut coarser, where its piece is: cut once, from its patches, its piece's colour.
            static COARSE: LazyLock<Vec<sets::SetFace>> = LazyLock::new(|| {
                let rgb = sets::sets().iter().find(|p| p.id == Id::Teapot).and_then(|p| p.faces.first()).map_or(sets::WHITE, |f| f.paint.rgb());
                sets::teapot(2, rgb)
            });
            let pose = piece.pose(&motion);
            for f in COARSE.iter() {
                add_face(&sets::SetFace { pts: f.pts.map(|p| pose.at(p)), n: pose.way(f.n), ..*f });
            }
            continue;
        }
        for f in piece.placed(&motion) {
            add_face(&f);
        }
    }
    out
}

/// What a face painted `paint` is made of, lit as `lit` has it; none, if it's not there yet.
fn mat(paint: Paint, lit: Lit, small: bool, m: &Moment) -> Option<Mat> {
    Some(match paint {
        Paint::Baked { rgb, map } if lit == Lit::Baked => color(rgb).mapped(mapped(&map)),
        Paint::Baked { rgb, .. } | Paint::Lit(rgb) => color(rgb),
        Paint::Hazard => color(sets::HAZARD),
        Paint::Glow { rgb, of } => color(glow(rgb, of, m)).unlit(),
        Paint::Led { screen, x, y, w, h } => {
            let at = match screen {
                Screen::Wall => WALL,
                Screen::Column(k) => COLUMNS[usize::from(k.min(1))],
                Screen::Strip => STRIP,
            };
            color(BLACK).unlit().shows(LEDS, [at[0] + x, at[1] + y, w, h], !small)
        }
        Paint::Lena { .. } if small => color(BLACK).shows(LEDS, BOARD, false),
        Paint::Lena { .. } => color(BLACK).shows(LENA, [0, 0, LENA_PIXELS as u16, LENA_PIXELS as u16], false),
        Paint::Crack { layer, at } if m.ms >= i64::from(at) => {
            let level = m.light.layers.get(usize::from(layer)).map_or(0.0, |l| l.iter().fold(0.0f32, |a, b| a.max(*b)));
            color(shade(LIME, (0.35 + 0.65 * level).min(1.0))).unlit()
        }
        Paint::Matrix { at, .. } if m.ms >= i64::from(at) && small => color(if (m.ms / BEAT) % 2 == 0 { LIME } else { shade(LIME, 0.4) }).unlit(),
        Paint::Matrix { at, .. } if m.ms >= i64::from(at) => color(BLACK).unlit().shows(LEDS, DIGITS, false),
        Paint::Crack { .. } | Paint::Matrix { .. } => return None,
        Paint::Name { rgb, .. } if small => color(rgb),
        Paint::Name { who, rgb, .. } => color(rgb).shows(LEDS, NAMES[usize::from(who.min(1))], false),
        Paint::Eye => color(LIME).unlit(),
    })
}

/// Where a face's light is on the light sheet: its part of its tile.
fn mapped(map: &sets::Map) -> [u16; 4] {
    let tiles = sets::tiles();
    let k = usize::from(map.tile).min(tiles.len().saturating_sub(1));
    let (Some(t), Some(o)) = (tiles.get(k), LAYOUT.at.get(k)) else { return [0, 0, 1, 1] };
    let (w, h) = (f32::from(t.w), f32::from(t.h));
    let (x0, y0) = ((map.from[0] * w).round() as u16, (map.from[1] * h).round() as u16);
    let (x1, y1) = ((map.to[0] * w).round() as u16, (map.to[1] * h).round() as u16);
    [o[0] + x0.min(t.w - 1), o[1] + y0.min(t.h - 1), x1.saturating_sub(x0).max(1), y1.saturating_sub(y0).max(1)]
}

/// How bright a light that glows is drawn at `m`: as its own light's level, or as it flickers or chases.
fn glow(rgb: Rgb, of: Glow, m: &Moment) -> Rgb {
    let level = |k: usize| m.light.layers[k].iter().fold(0.0f32, |a, b| a.max(*b)).min(1.0);
    let beats = m.ms.div_euclid(BEAT);
    let into = m.ms.rem_euclid(BEAT) as f32 / BEAT as f32;
    match of {
        Glow::Key => shade(rgb, level(0)),
        Glow::Foot(k) => shade(rgb, level(2 + usize::from(k.min(1)))),
        Glow::Lens(k) => match m.light.spots.get(usize::from(k)) {
            Some(s) if s.rgb.iter().any(|c| *c > 0.01) => {
                let top = s.rgb.iter().fold(0.0f32, |a, b| a.max(*b));
                s.rgb.map(|c| (c / top * 255.0) as u8)
            }
            _ => [24, 24, 28],
        },
        Glow::Bulb(who, k) => {
            let up = m.set.pulpits.get(usize::from(who)).is_some_and(|p| *p > 0.0);
            if up && (i64::from(k) + beats) % 2 == 0 { rgb } else { shade(rgb, 0.3) }
        }
        Glow::Ember(k) => shade(rgb, 0.8 + 0.2 * ((m.ms as f32 / 130.0) + f32::from(k)).sin()),
        Glow::Lime | Glow::Banker => rgb,
        Glow::Meter(side, k) => {
            let up = 6.0 * (1.0 - into) * (0.7 + 0.15 * ((beats + i64::from(side)) % 3) as f32);
            if f32::from(k) < up { rgb } else { shade(rgb, 0.15) }
        }
    }
}

// --- The light --------------------------------------------------------------------------------------------------------------

/// Where each of the stage's lightmap tiles is on the light sheet, and how big that is: the tiles in rows, as they come.
struct Layout {
    at: Vec<[u16; 2]>,
    w: usize,
    h: usize,
}

static LAYOUT: LazyLock<Layout> = LazyLock::new(|| {
    const ACROSS: usize = 1024;
    let (mut at, mut x, mut y, mut row) = (Vec::new(), 0usize, 0usize, 0usize);
    for t in sets::tiles() {
        let (w, h) = (usize::from(t.w), usize::from(t.h));
        if x + w > ACROSS {
            (x, y, row) = (0, y + row, 0);
        }
        at.push([x as u16, y as u16]);
        x += w;
        row = row.max(h);
    }
    Layout { at, w: ACROSS, h: (y + row).max(1) }
});

/// What the light's levels are, as a number: the light sheet's made again when it changes.
fn layers_key(layers: &[[f32; 3]; 6]) -> u64 {
    layers.iter().flatten().fold(0xcbf2_9ce4_8422_2325u64, |h, v| (h ^ u64::from(v.to_bits())).wrapping_mul(0x100_0000_01b3)) | 1 << 63
}

/// The light sheet: every texel's six layers, each times its weight and tint in `layers`, summed.
fn light_sheet(b: &Stage, layers: &[[f32; 3]; 6], key: u64) -> Sheet {
    let lay = &*LAYOUT;
    let mut blended = Vec::new();
    b.blend(layers, &mut blended);
    let mut px = vec![[0.0f32; 3]; lay.w * lay.h];
    let mut i = 0;
    for (t, o) in sets::tiles().iter().zip(&lay.at) {
        for y in 0..usize::from(t.h) {
            let row = (usize::from(o[1]) + y) * lay.w + usize::from(o[0]);
            for x in 0..usize::from(t.w) {
                if let Some(l) = blended.get(i) {
                    px[row + x] = *l;
                }
                i += 1;
            }
        }
    }
    Sheet::of_light(key, lay.w, lay.h, &px)
}

// --- Bodies -------------------------------------------------------------------------------------------------------------------

/// The people, each (or each knot of them) apart: where they stand, and their faces. Faces whose middles are more than a hand
/// apart across the stage are somebody else's.
fn people(all: &[Face]) -> Vec<(V3, Mesh)> {
    let mid = |f: &Face| f.pts.iter().fold([0.0; 3], |s, p| add(s, *p)).map(|v| v / 4.0);
    let mut order: Vec<(f32, usize)> = all.iter().enumerate().map(|(i, f)| (mid(f)[0], i)).collect();
    order.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out: Vec<(V3, Mesh)> = Vec::new();
    let mut last = f32::MIN;
    for (x, i) in order {
        if x - last > 0.25 || out.is_empty() {
            out.push(([0.0; 3], Vec::new()));
        }
        last = x;
        if let Some((_, faces)) = out.last_mut() {
            faces.push(all[i]);
        }
    }
    for (at, faces) in &mut out {
        let n = faces.len().max(1) as f32;
        let sum = faces.iter().fold([0.0; 3], |s, f| add(s, mid(f)));
        *at = sum.map(|v| v / n);
    }
    out
}

/// The mice the camera sees, each built as finely as it's big on the picture (no finer than its detail; on a set, the low level
/// at most; on the processor, no finer than that either), with where its middle is: taken from `kept` where it was built before
/// as it is now, at its level.
fn mice(all: &[Mouse], cam: &Cam, small: bool, gpu: bool, kept: &mut Vec<(usize, Level, Mouse, Rc<Mesh>)>) -> Vec<(V3, Rc<Mesh>)> {
    let (eye, r, u, f, big_f) = cam.basis();
    let (rw, rh) = cam.size();
    let mut out = Vec::new();
    let mut used: Vec<(usize, Level, Mouse, Rc<Mesh>)> = Vec::new();
    for (i, m) in all.iter().enumerate() {
        let s = m.pose.scale.max(0.05);
        let mid = add(m.pose.at, [0.0, 0.55 * s, 0.0]);
        let to = sub(mid, eye);
        let d = dot(to, f);
        if d < 0.3 {
            continue;
        }
        let (x, y, rad) = (dot(to, r) * big_f / d, dot(to, u) * big_f / d, 0.9 * s * big_f / d);
        if x.abs() - rad > rw / 2.0 || y.abs() - rad > rh / 2.0 {
            continue;
        }
        let tall = MOUSE_TALL * s * big_f / d / 2.0;
        let mut level = Level::of(m.detail).max(Level::for_height(tall));
        if small || !gpu {
            level = level.max(Level::Low);
        }
        let faces = match kept.iter().find(|(k, l, was, _)| *k == i && *l == level && was == m) {
            Some((.., faces)) => faces.clone(),
            None => {
                let mut faces = if level == Level::of(m.detail) { cast::mouse(m) } else { cast::built(m, level, true) };
                let id = MICE_ID.saturating_add(i as u16);
                for face in &mut faces {
                    face.id = id;
                }
                Rc::new(faces)
            }
        };
        used.push((i, level, m.clone(), faces.clone()));
        out.push((mid, faces));
    }
    // What's kept: these, and those built for another TV that are still as they were.
    kept.retain(|(k, l, was, _)| all.get(*k) == Some(was) && !used.iter().any(|(uk, ul, ..)| uk == k && ul == l));
    kept.append(&mut used);
    out
}

// --- The sheets ---------------------------------------------------------------------------------------------------------------

/// Lena's sheet: her picture, as NOVIDEO's shown her, or the missing texture's checks till she's here.
fn lena() -> &'static Sheet {
    static CHECKS: LazyLock<Sheet> = LazyLock::new(|| {
        let n = LENA_PIXELS;
        Sheet::of_colors(1, n, n, (0..n * n).map(|i| if ((i % n) * 4 / n + (i / n) * 4 / n).is_multiple_of(2) { MAGENTA } else { BLACK }))
    });
    static HER: OnceLock<Sheet> = OnceLock::new();
    match crate::novideo::lena_shown() {
        Some(px) if px.len() >= LENA_PIXELS * LENA_PIXELS * 3 => HER.get_or_init(|| Sheet::of_colors(2, LENA_PIXELS, LENA_PIXELS, px.chunks(3).map(|c| [c[0], c[1], c[2]]))),
        _ => &CHECKS,
    }
}

/// Lena 4 by 4, each her picture's average there (or the checks'), for a set.
fn board() -> [Rgb; 16] {
    let sheet = lena();
    let n = LENA_PIXELS;
    std::array::from_fn(|k| {
        let (bx, by) = (k % 4, k / 4);
        let mut sum = [0u32; 3];
        let step = 8;
        let mut count = 0;
        for y in (by * n / 4..(by + 1) * n / 4).step_by(step) {
            for x in (bx * n / 4..(bx + 1) * n / 4).step_by(step) {
                let c = sheet.color(x, y);
                for i in 0..3 {
                    sum[i] += u32::from(c[i]);
                }
                count += 1;
            }
        }
        sum.map(|v| (v / count.max(1)) as u8)
    })
}

/// The LED sheet for `m`, and what the main wall spills onto what's in front of it.
struct Leds {
    sheet: Sheet,
    spill: [f32; 3],
}

/// `face` is his face as it was last made, and what from: made again only if the people have changed.
fn led_sheet(m: &Moment, small: bool, face: &mut Option<(u64, Vec<Rgb>)>) -> Leds {
    let mut px = vec![BLACK; LED_W * LED_H];
    let mut put = |rect: [u16; 4], pic: &[Rgb]| {
        let (x0, y0, w, h) = (usize::from(rect[0]), usize::from(rect[1]), usize::from(rect[2]), usize::from(rect[3]));
        for y in 0..h {
            px[(y0 + y) * LED_W + x0..(y0 + y) * LED_W + x0 + w].copy_from_slice(&pic[y * w..(y + 1) * w]);
        }
    };
    let led = &m.light.led;
    let level = led.level.clamp(0.0, 1.0);
    let lit = |c: Rgb| shade(c, level);
    let (wall, column, strip): (Vec<Rgb>, Vec<Rgb>, Vec<Rgb>) = match &led.show {
        LedShow::Off => (vec![BLACK; 40 * 32], vec![BLACK; 16 * 64], vec![BLACK; 36 * 12]),
        LedShow::Face => {
            let key = faces_key(m.people);
            if face.as_ref().is_none_or(|(k, _)| *k != key) {
                *face = Some((key, imag(m.people)));
            }
            let face = face.as_ref().map_or_else(Vec::new, |(_, f)| f.clone());
            let col16 = resampled(&face, 40, 32, [4, 0, 32, 32], 16, 16);
            let strip12 = resampled(&face, 40, 32, [5, 1, 30, 30], 12, 12);
            (face, col16.repeat(4), (0..12).flat_map(|y| (0..36).map(move |x| (x, y))).map(|(x, y)| strip12[y * 12 + x % 12]).collect())
        }
        LedShow::Words(s) => {
            let ink = if led.tint == BLACK { LED_WHITE } else { led.tint };
            (words(s, 40, 32, m.ms, ink), words(s, 16, 64, m.ms, ink), words(s, 36, 12, m.ms, ink))
        }
        LedShow::Matrix => (rain(40, 32, m.ms, 0), rain(16, 64, m.ms, 1), rain(36, 12, m.ms, 2)),
    };
    let wall: Vec<Rgb> = wall.into_iter().map(lit).collect();
    let spill = wall.iter().fold([0.0f32; 3], |s, c| [s[0] + f32::from(c[0]), s[1] + f32::from(c[1]), s[2] + f32::from(c[2])]).map(|v| v / (40.0 * 32.0 * 255.0) * SPILL);
    put(WALL, &wall);
    let column: Vec<Rgb> = column.into_iter().map(lit).collect();
    put(COLUMNS[0], &column);
    put(COLUMNS[1], &column);
    put(STRIP, &strip.into_iter().map(lit).collect::<Vec<_>>());
    if small {
        put(BOARD, &board());
    }
    for (who, rect) in NAMES.iter().enumerate() {
        put(*rect, &name(who));
    }
    put(DIGITS, &digits(m.ms));
    let stamp = px.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, c| (h ^ u64::from(c[0]) << 16 ^ u64::from(c[1]) << 8 ^ u64::from(c[2])).wrapping_mul(0x100_0000_01b3)) | 1;
    Leds { sheet: Sheet::of_colors(stamp, LED_W, LED_H, px), spill }
}

/// His face as the IMAG camera has it, 40 by 32: 1.3 m in front of it at his eyes' height, 24 degrees across its height. His head
/// is the highest of what's nearest the decks.
fn imag(people: &[Face]) -> Vec<Rgb> {
    let dj = [sets::J_DJ[0], 0.0, sets::J_DJ[1]];
    let near = |f: &Face| {
        let p = f.pts[0];
        (p[0] - dj[0]).abs() < 0.6 && (p[2] - dj[2]).abs() < 0.6
    };
    let top = people.iter().filter(|f| near(f)).flat_map(|f| f.pts.iter().map(|p| p[1])).fold(f32::MIN, f32::max);
    let eyes = if top > 1.0 { top - 0.13 } else { 1.62 };
    let at = [dj[0], eyes, dj[2]];
    let cam = Cam::new(add(at, [0.0, 0.0, -1.3]), at, 24.0, 80, 64);
    let mut fr = Frame::of(80, 64, vec![[10, 10, 16]; 80 * 64], vec![f32::MAX; 80 * 64], vec![0; 80 * 64]);
    fr.draw(people, &cam, PEOPLE, &Ctx { eye: cam.basis().0, ..Ctx::default() });
    fr.halved(40, 32)
}

/// What `faces` are, as a number: where their corners are and their colours.
fn faces_key(faces: &[Face]) -> u64 {
    let mix = |h: u64, v: u64| (h ^ v).wrapping_mul(0x100_0000_01b3);
    faces.iter().fold(mix(0xcbf2_9ce4_8422_2325, faces.len() as u64), |h, f| {
        let h = f.pts.iter().flatten().fold(h, |h, v| mix(h, u64::from(v.to_bits())));
        mix(h, u64::from(f.mat.color[0]) << 16 | u64::from(f.mat.color[1]) << 8 | u64::from(f.mat.color[2]))
    })
}

/// `src` (`sw` by `sh`)'s part `crop`, averaged down to `dw` by `dh`.
fn resampled(src: &[Rgb], sw: usize, sh: usize, crop: [usize; 4], dw: usize, dh: usize) -> Vec<Rgb> {
    let mut out = Vec::with_capacity(dw * dh);
    for y in 0..dh {
        for x in 0..dw {
            let (x0, x1) = (crop[0] + x * crop[2] / dw, crop[0] + ((x + 1) * crop[2]).div_ceil(dw));
            let (y0, y1) = (crop[1] + y * crop[3] / dh, crop[1] + ((y + 1) * crop[3]).div_ceil(dh));
            let (mut sum, mut n) = ([0u32; 3], 0u32);
            for yy in y0..y1.min(sh) {
                for xx in x0..x1.min(sw) {
                    for c in 0..3 {
                        sum[c] += u32::from(src[yy * sw + xx][c]);
                    }
                    n += 1;
                }
            }
            out.push(sum.map(|v| (v / n.max(1)) as u8));
        }
    }
    out
}

/// P&D's 3x5 letters at an LED a dot, `w` by `h`, in `ink`: `s`'s lines one under another, in the middle; a line longer than
/// there's room for crawls right to left, 8 LEDs a beat.
fn words(s: &str, w: usize, h: usize, ms: i64, ink: Rgb) -> Vec<Rgb> {
    let mut px = vec![BLACK; w * h];
    let lines: Vec<&str> = s.lines().collect();
    let room = (h + 1) / 6;
    let shown = &lines[..lines.len().min(room.max(1))];
    let tall = shown.len() * 6 - 1;
    let top = h.saturating_sub(tall) / 2;
    for (k, line) in shown.iter().enumerate() {
        let chars: Vec<char> = line.chars().collect();
        let long = chars.len() * 4 - 1;
        let left = if long <= w {
            ((w - long) / 2) as i64
        } else {
            let run = (long + w) as i64;
            w as i64 - (ms * 8 / BEAT).rem_euclid(run)
        };
        for (i, c) in chars.iter().enumerate() {
            let g = crate::tv::glyph(c.to_ascii_uppercase());
            for (gy, bits) in g.iter().enumerate() {
                for gx in 0..3 {
                    if bits & (4 >> gx) != 0 {
                        let x = left + (i * 4 + gx) as i64;
                        let y = top + k * 6 + gy;
                        if (0..w as i64).contains(&x) && y < h {
                            px[y * w + x as usize] = ink;
                        }
                    }
                }
            }
        }
    }
    px
}

/// GEMM's matrices raining, `w` by `h`: columns of lime digits falling, each from its own place, white at its head.
fn rain(w: usize, h: usize, ms: i64, seed: u64) -> Vec<Rgb> {
    let mut px = vec![BLACK; w * h];
    let hash = |a: u64| {
        let mut x = a.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ seed;
        x ^= x >> 29;
        x = x.wrapping_mul(0xbf58_476d_1ce4_e5b9);
        x ^ (x >> 32)
    };
    for col in 0..w.div_ceil(4) {
        let speed = 6 + (hash(col as u64) % 6) as i64;
        let run = (h + 30) as i64;
        let head = (ms * speed / BEAT + (hash(col as u64 + 99) % 64) as i64).rem_euclid(run) - 10;
        for k in 0..5i64 {
            let y0 = head - k * 6;
            let digit = (hash((col as u64) << 20 ^ ((y0 + 1000) as u64 / 6) ^ (ms / 250) as u64) % 10) as u8;
            let c = if k == 0 { LED_WHITE } else { shade(LIME, 1.0 - k as f32 * 0.18) };
            let g = crate::tv::glyph(char::from(b'0' + digit));
            for (gy, bits) in g.iter().enumerate() {
                for gx in 0..3 {
                    let (x, y) = (col * 4 + gx, y0 + gy as i64);
                    if bits & (4 >> gx) != 0 && x < w && (0..h as i64).contains(&y) {
                        px[y as usize * w + x] = c;
                    }
                }
            }
        }
    }
    px
}

/// A pulpit's name, lettered on its panel's color, 40 by 7: ten letters (`the_pulpits_names_fit`).
fn name(who: usize) -> Vec<Rgb> {
    static PAINT: LazyLock<[(Rgb, Rgb); 2]> = LazyLock::new(|| {
        let mut out = [([60, 60, 70], [240, 240, 240]); 2];
        for id in [Id::PulpitSamuel, Id::PulpitDarius] {
            for f in &sets::piece(id).faces {
                if let Paint::Name { who, rgb, ink } = f.paint {
                    out[usize::from(who.min(1))] = (rgb, ink);
                }
            }
        }
        out
    });
    let (rgb, ink) = PAINT[who.min(1)];
    let word = if who == 0 { t::SERMON_FROM_1.t() } else { t::SERMON_FROM_2.t() };
    words(word, 40, 7, 0, ink).into_iter().map(|c| if c == BLACK { rgb } else { c }).collect()
}

/// GEMM's digits, 48 by 36: twelve across and six down, lime on the dark, changing each beat.
fn digits(ms: i64) -> Vec<Rgb> {
    let (w, h) = (48usize, 36usize);
    let mut px = vec![[6, 10, 4]; w * h];
    let beat = (ms.div_euclid(BEAT)) as u64;
    for cy in 0..6 {
        for cx in 0..12 {
            let x = (cx as u64 * 7919 + cy as u64 * 104_729 + beat * 31) % 10;
            let g = crate::tv::glyph(char::from(b'0' + x as u8));
            for (gy, bits) in g.iter().enumerate() {
                for gx in 0..3 {
                    if bits & (4 >> gx) != 0 {
                        px[(cy * 6 + gy) * w + cx * 4 + gx] = LIME;
                    }
                }
            }
        }
    }
    px
}

/// The tag in the corner while the stage isn't baked: RAY SEX OFF, till NOVIDEO's traced its light.
fn tag(img: &mut Img, lay: &Lay) {
    let _caption = role(Role::Caption);
    let d = (lay.u / 3).max(1);
    let words = t::STAGE_UNBAKED.t();
    let lines: Vec<&str> = words.lines().collect();
    let wide = lines.iter().map(|l| width(l, d)).max().unwrap_or(0);
    let pad = d * 2;
    let (x, y) = (lay.w - wide - 2 * pad - lay.u, lay.u);
    img.rect_mix(x, y, wide + 2 * pad, lines.len() as i32 * 6 * d - d + 2 * pad, BLACK, 0.6);
    for (k, line) in lines.iter().enumerate() {
        text(img, line, x + pad + (wide - width(line, d)), y + pad + k as i32 * 6 * d, d, [200, 200, 200]);
    }
}

#[cfg(test)]
mod tests {
    use super::super::cast::rest;
    use super::super::{Detail, Led, Light, Prop, Set};
    use pms_draw::solid::norm;
    use super::*;

    /// Each pulpit's name fits its panel, 40 wide, in every language: ten letters at most. A longer one would be lettered from past
    /// the panel's edge, and never show.
    #[test]
    fn the_pulpits_names_fit() {
        for lang in 0..crate::lang::LANGUAGES.len() {
            for id in [t::SERMON_FROM_1, t::SERMON_FROM_2] {
                let said = id.of(lang);
                assert!(said.lines().count() == 1 && said.chars().count() * 4 - 1 <= 40, "{said:?} doesn't fit its pulpit");
            }
        }
    }

    /// A lamp of the arena's rig as solid's spot, its light `rgb` (its color times its level).
    fn rig_spot(k: usize, rgb: [f32; 3]) -> Spot {
        let f = &sets::RIG[k.min(sets::RIG.len() - 1)];
        Spot { at: f.at, way: norm(sub(f.aim, f.at)), rgb, reach: f.reach, edge: f.edge.to_radians().cos(), full: f.full.to_radians().cos(), fall: f.fall }
    }

    /// A moment of it, as a test stages it.
    struct Shot {
        ms: i64,
        cam: Cam,
        set: Set,
        light: Light,
        people: Mesh,
        mice: Vec<Mouse>,
        fx: super::super::timeline::Fx,
    }

    impl Shot {
        fn moment(&self) -> Moment<'_> {
            Moment { ms: self.ms, cam: self.cam, set: self.set, light: self.light.clone(), people: &self.people, mice: &self.mice, fx: self.fx }
        }
    }

    /// Jetsung, as the interview has him, standing at `at` facing the house.
    fn jetsung(at: V3) -> Mesh {
        use crate::money::interview::{JETSUNG, person, walk};
        let all = person(&JETSUNG, &walk(0.3, 1.0, 0.0), 1, 1.0, true);
        let (lo, hi) = all.iter().flat_map(|f| f.pts).fold(([f32::MAX; 3], [f32::MIN; 3]), |(lo, hi), p| ([0, 1, 2].map(|i| lo[i].min(p[i])), [0, 1, 2].map(|i| hi[i].max(p[i]))));
        let by = [at[0] - (lo[0] + hi[0]) / 2.0, at[1] - lo[1], at[2] - (lo[2] + hi[2]) / 2.0];
        all.into_iter().map(|f| Face { pts: f.pts.map(|p| add(p, by)), ..f }).collect()
    }

    /// The box at verse 1, from Cornell's own camera (theirs at ten times the size): its light on, Jetsung by the tall block, two
    /// singing mice.
    fn the_box(w: usize, h: usize) -> Shot {
        let cam = Cam::new([0.0, 2.73, -8.0], [0.0, 2.73, 1.0], 39.3, w * 2, h * 2);
        let mut light = Light::default();
        light.layers[0] = [1.0, 0.96, 0.9];
        light.layers[1] = [0.5, 0.5, 0.5];
        light.layers[2] = [0.3, 0.25, 0.2];
        light.layers[3] = [0.3, 0.25, 0.2];
        let mut a = rest([1.9, 0.0, 0.5], 0.3);
        a.jaw = 0.7;
        let mut b = rest([-0.4, 0.0, 0.9], -0.2);
        (b.jaw, b.ears) = (0.4, 1.0);
        let mice = vec![Mouse { pose: a, fur: cast::FUR, detail: Detail::Chorus, props: vec![Prop::BowTie] }, Mouse { pose: b, fur: cast::FUR, detail: Detail::Chorus, props: vec![Prop::Mic] }];
        Shot { ms: 30_000, cam, set: Set::default(), light, people: jetsung([-0.9, 0.0, 1.6]), mice, fx: Default::default() }
    }

    /// The arena, wide from the house: the walls down, the rig on, the beams in the haze, his face on the LED walls, the crowd.
    fn the_arena(w: usize, h: usize) -> Shot {
        let cam = Cam::new([0.0, 4.2, -13.0], [0.0, 3.0, 3.0], 55.0, w * 2, h * 2);
        let colors = [[0.2, 0.5, 1.6], [1.6, 0.3, 0.8], [1.2, 1.1, 1.0], [0.4, 1.4, 0.5]];
        let mut spots: Vec<Spot> = (0..24).map(|k| rig_spot(k, colors[k % 4])).collect();
        // The beams down on the crowd, fanned.
        for (k, s) in spots.iter_mut().take(8).enumerate() {
            s.way = norm(sub([(k as f32 - 3.5) * 2.5, -1.0, -6.0], s.at));
        }
        let light = Light { layers: [[0.0; 3]; 6], spots, beams: (0..8).collect(), haze: 0.045, led: Led { level: 1.0, show: LedShow::Face, tint: [0, 0, 0] } };
        let set = Set { sides: 1.0, back: 1.0, ceiling: 1.0, blocks: 1.0, booth: 1.0, pulpits: [1.0, 1.0], cracks: 1.0, teapot: 0.0 };
        let mut mice = Vec::new();
        for (row, k, at) in sets::crowd() {
            let mut pose = rest(at, std::f32::consts::PI);
            pose.arms = if (row + k) % 3 == 0 { [([0.1, 0.36, -0.08], [1.0, 0.0, 0.5]), ([-0.1, 0.36, -0.08], [-1.0, 0.0, 0.5])] } else { pose.arms };
            let detail = if row < 4 { Detail::Crowd } else { Detail::CutOut };
            mice.push(Mouse { pose, fur: cast::FUR, detail, props: vec![] });
        }
        for (k, x) in [-2.2f32, -1.4, 1.4, 2.2].into_iter().enumerate() {
            let mut pose = rest([x, 0.0, 3.2], 0.0);
            pose.jaw = 0.6;
            mice.push(Mouse { pose, fur: cast::FUR, detail: Detail::Chorus, props: if k % 2 == 0 { vec![Prop::Headphones] } else { vec![Prop::Cap] } });
        }
        Shot { ms: 120_000, cam, set, light, people: jetsung([sets::J_DJ[0], 0.0, sets::J_DJ[1]]), mice, fx: Default::default() }
    }

    /// A stand-in for NOVIDEO's bake: each texel lit straight by the box's ceiling light (KD) and its footlights (FL, FR) as they'd
    /// light it with nothing in the way, and a little of everywhere (KB); its probes so.
    fn stand_in() -> Stage {
        use pms_livinginabox::musical::stage::{AXES, LAYERS, PROBES, probe_at};
        let panel = [0.0, sets::HIGH - 0.01, sets::DEEP / 2.0];
        let feet = [[-1.5, 0.1, 0.2], [1.5, 0.1, 0.2]];
        let from = |p: V3, n: V3, at: V3, down: V3, k: f32| {
            let d = sub(at, p);
            let far2 = dot(d, d).max(0.05);
            let l = norm(d);
            (dot(n, l).max(0.0) * (-dot(norm(down), l)).max(0.0) * k / (1.0 + 0.12 * far2)).min(4.0)
        };
        let texel = |p: V3, n: V3| -> [[f32; 3]; LAYERS] {
            let kd = from(p, n, panel, [0.0, -1.0, 0.0], 2.6);
            let fl = from(p, n, feet[0], [0.3, 0.3, 1.0], 1.2);
            let fr = from(p, n, feet[1], [-0.3, 0.3, 1.0], 1.2);
            [[kd; 3], [0.22; 3], [fl; 3], [fr; 3], [0.0; 3], [0.0; 3]]
        };
        let mut layers: [Vec<[f32; 3]>; LAYERS] = Default::default();
        for t in sets::tiles() {
            for y in 0..t.h {
                for x in 0..t.w {
                    for (k, l) in texel(t.texel(x, y), t.n).into_iter().enumerate() {
                        layers[k].push(l);
                    }
                }
            }
        }
        let probes = (0..PROBES)
            .map(|k| {
                let mut cube = [[[0.0f32; 3]; 6]; LAYERS];
                for (w, n) in AXES.iter().enumerate() {
                    for (l, light) in texel(probe_at(k), *n).into_iter().enumerate() {
                        cube[l][w] = light;
                    }
                }
                cube
            })
            .collect();
        Stage { layers, probes }
    }

    fn drawn(shot: &Shot, w: usize, h: usize, plates: &mut Studio, baked: Option<&Stage>) -> Img {
        let mut img = Img::new(w, h);
        let lay = Lay::boxed(w, h, w > 160);
        render_with(&mut img, &lay, h as i32, &shot.moment(), plates, baked);
        img
    }

    fn compare(a: &Img, b: &Img, much: i32) -> (f64, f64) {
        let (mut over, mut sum) = (0usize, 0i64);
        for (x, y) in a.px.chunks(4).zip(b.px.chunks(4)) {
            let d = (0..3).map(|i| (i32::from(x[i]) - i32::from(y[i])).abs()).max().unwrap_or(0);
            over += usize::from(d > much);
            sum += i64::from(d);
        }
        let n = (a.px.len() / 4).max(1) as f64;
        (over as f64 / n, sum as f64 / n)
    }

    /// The same scene (as it's staged for the graphics card, or for the processor alone) drawn by solid and on the graphics card.
    fn both(shot: &Shot, w: usize, h: usize, on: &mut Studio, baked: Option<&Stage>, gpu: bool) -> (Img, Img) {
        let m = shot.moment();
        let mut kept = Kept::default();
        let scene = Scene::of(&m, w, h, w <= 160, gpu, baked, &mut kept);
        let sheets = kept.sheets(scene.lit);
        let (mut cpu, mut card) = (Img::new(w, h), Img::new(w, h));
        cpu.rect(0, 0, w as i32, h as i32, DARK);
        card.rect(0, 0, w as i32, h as i32, DARK);
        scene.on_cpu(&mut cpu, h, &sheets);
        assert!(scene.on_gpu(&mut card, h, on, &sheets), "the graphics card drew it");
        (cpu, card)
    }

    #[test]
    fn the_graphics_card_draws_the_musical_as_solid_does() {
        let Ok(warp) = pms_draw::straight::warp() else { return };
        let mut on = Studio::on(warp);
        let bake = stand_in();
        for (w, h) in [(320usize, 240usize), (128, 96)] {
            for (name, shot, baked) in [("the box", the_box(w, h), None), ("the box baked", the_box(w, h), Some(&bake)), ("the arena", the_arena(w, h), None)] {
                for gpu in [true, false] {
                    // The pop-out staged for the processor alone is drawn at its own size, which the graphics card doesn't.
                    if !gpu && w > 160 {
                        continue;
                    }
                    let (cpu, card) = both(&shot, w, h, &mut on, baked, gpu);
                    let (over, mean) = compare(&cpu, &card, 60);
                    println!("{name} at {w}x{h} (staged for the {}): {:.3}% of its pixels off by more than 60, {mean:.3} on average", if gpu { "graphics card" } else { "processor" }, over * 100.0);
                    assert!(over < 0.005 && mean < 1.0, "{name} at {w}x{h}: {:.2}% of its pixels are off by more than 60, {mean:.2} on average", over * 100.0);
                }
            }
        }
        // And the whole of it, through the studio: on the graphics card.
        let shot = the_arena(160, 120);
        let _ = drawn(&shot, 160, 120, &mut on, None);
        assert!(on.drew_stage(), "the graphics card drew it");
    }

    #[test]
    fn the_box_unbaked_is_ray_sex_offs_and_lena_is_the_checks() {
        let (w, h) = (320, 240);
        let img = drawn(&the_box(w, h), w, h, &mut Studio::default(), None);
        // Lena's frames, on the side walls about her height, show the checks (she isn't here in a test).
        let checks = img.px.chunks(4).filter(|p| [p[2], p[1], p[0]] == MAGENTA || (p[0] < 4 && p[1] < 4 && p[2] < 4)).count();
        assert!(checks > 200, "{checks} pixels of the checks");
        // The box's red and green walls.
        let reddish = img.px.chunks(4).filter(|p| p[2] > 80 && p[2] > 2 * p[1].max(p[0])).count();
        let greenish = img.px.chunks(4).filter(|p| p[1] > 80 && f32::from(p[1]) > 1.4 * f32::from(p[2].max(p[0]))).count();
        assert!(reddish > 1000 && greenish > 1000, "{reddish} red, {greenish} green");
    }

    #[test]
    fn the_led_walls_show_his_face_words_and_rain() {
        let mut shot = the_arena(160, 120);
        let m = shot.moment();
        let face = led_sheet(&m, false, &mut None);
        let lit = (0..40 * 32).filter(|i| face.sheet.color(i % 40, i / 40) != BLACK).count();
        assert!(lit > 300, "his face fills the wall: {lit} LEDs lit");
        assert!(face.spill.iter().any(|c| *c > 0.0));
        shot.light.led.show = LedShow::Words("PROPHET\nWARNING".into());
        let words = led_sheet(&shot.moment(), false, &mut None);
        let lit = (0..40 * 32).filter(|i| words.sheet.color(i % 40, i / 40) == LED_WHITE).count();
        assert!((60..400).contains(&lit), "{lit} LEDs lettered");
        shot.light.led = Led { level: 0.0, show: LedShow::Off, tint: [0, 0, 0] };
        let off = led_sheet(&shot.moment(), false, &mut None);
        assert!((0..40 * 32).all(|i| off.sheet.color(i % 40, i / 40) == BLACK));
        assert_ne!(face.sheet.stamp, words.sheet.stamp);
    }

    /// What a frame costs, on the processor and (if there is one) the graphics card: the pop-out's 640x480 and a set's 128x96,
    /// the box and the arena, each the mean of a few frames after one to warm up.
    #[test]
    #[ignore = "measures, for reading"]
    fn what_a_frame_costs() {
        let gpu = pms_draw::straight::hardware().ok();
        for (w, h) in [(640usize, 480usize), (128, 96)] {
            let staged = |s: i64| {
                let st = super::super::timeline::at(s, 1, w, h, w > 160);
                Shot { ms: s, cam: st.cam, set: st.set, light: st.light, people: st.people, mice: st.mice, fx: st.fx }
            };
            for (name, shot) in [("the box", the_box(w, h)), ("the arena, its whole rig on", the_arena(w, h)), ("the timeline at 118 s", staged(118_000)), ("the timeline at 131 s", staged(131_000))] {
                let mut plates: Vec<(&str, Studio)> = vec![("processor", Studio::default())];
                if let Some(g) = &gpu {
                    plates.push(("graphics card", Studio::on(g.clone())));
                }
                for (by, mut studio) in plates {
                    let _ = drawn(&shot, w, h, &mut studio, None);
                    let (c0, t0) = (crate::money::spent::cycles(), std::time::Instant::now());
                    let n = 10;
                    for k in 0..n {
                        let mut s = Shot { ms: shot.ms + k * 50, cam: shot.cam, set: shot.set, light: shot.light.clone(), people: shot.people.clone(), mice: shot.mice.clone(), fx: shot.fx };
                        s.ms += 1;
                        let _ = drawn(&s, w, h, &mut studio, None);
                    }
                    let (c, t) = ((crate::money::spent::cycles() - c0) / n as u64, t0.elapsed().as_secs_f64() * 1000.0 / n as f64);
                    println!("{name} at {w}x{h} on the {by}: {:.1} M cycles, {t:.2} ms a frame", c as f64 / 1e6);
                }
            }
        }
        // One moment on four sets after one another, as the taskbar's are drawn: the first makes what the others take as it is.
        let (w, h) = (128usize, 96usize);
        let st = super::super::timeline::at(118_000, 1, w, h, false);
        let shot = Shot { ms: 118_000, cam: st.cam, set: st.set, light: st.light, people: st.people, mice: st.mice, fx: st.fx };
        let mut rows: Vec<(&str, Vec<Studio>)> = vec![("processor", (0..4).map(|_| Studio::default()).collect())];
        if let Some(g) = &gpu {
            rows.push(("graphics card", (0..4).map(|_| Studio::on(g.clone())).collect()));
        }
        for (by, mut sets) in rows {
            for s in &mut sets {
                let _ = drawn(&shot, w, h, s, None);
            }
            KEPT.with_borrow_mut(|k| *k = Kept::default());
            let costs: Vec<String> = sets
                .iter_mut()
                .map(|s| {
                    let c0 = crate::money::spent::cycles();
                    let _ = drawn(&shot, w, h, s, None);
                    format!("{:.1}", (crate::money::spent::cycles() - c0) as f64 / 1e6)
                })
                .collect();
            println!("the timeline at 118 s on four sets at {w}x{h} on the {by}: {} M cycles", costs.join(", "));
        }
    }

    /// Stills, for looking at, in `PMS_MUSICAL_PREVIEW`: the box from Cornell's camera (as it's drawn unbaked, and lit by a
    /// quick bake of NOVIDEO's), the arena wide, a few moments as the timeline stages them, and the same on a set.
    #[test]
    #[ignore = "writes pictures, for looking at"]
    fn previews() {
        use pms_livinginabox::musical::stage::{self as baking, Numbers};
        let Some(dir) = std::env::var_os("PMS_MUSICAL_PREVIEW") else { return };
        let save = |name: &str, w: usize, h: usize, px: &[Rgb]| {
            let file = std::io::BufWriter::new(std::fs::File::create(std::path::Path::new(&dir).join(name)).unwrap());
            let mut e = png::Encoder::new(file, w as u32, h as u32);
            e.set_color(png::ColorType::Rgb);
            e.set_depth(png::BitDepth::Eight);
            e.write_header().unwrap().write_image_data(&px.concat()).unwrap();
        };
        let rgb = |img: &Img| -> Vec<Rgb> { img.px.chunks(4).map(|p| [p[2], p[1], p[0]]).collect() };
        let plates = &mut pms_draw::straight::hardware().map_or_else(|_| Studio::default(), Studio::on);
        let t0 = std::time::Instant::now();
        let bake = baking::bake(Numbers::SMALL, 4, &pms_livinginabox::Progress::default()).expect("baked");
        println!("baked in {:.1} s", t0.elapsed().as_secs_f64());
        let staged = |s: i64, w: usize, h: usize| {
            let st = super::super::timeline::at(s, 1, w, h, w > 160);
            Shot { ms: s, cam: st.cam, set: st.set, light: st.light, people: st.people, mice: st.mice, fx: st.fx }
        };
        let (w, h) = (480, 360);
        save("box-unbaked.png", w, h, &rgb(&drawn(&the_box(w, h), w, h, plates, None)));
        save("box-baked.png", w, h, &rgb(&drawn(&the_box(w, h), w, h, plates, Some(&bake))));
        save("arena-wide.png", w, h, &rgb(&drawn(&the_arena(w, h), w, h, plates, None)));
        for s in [24_000i64, 62_000, 118_000, 131_000] {
            save(&format!("staged-{:03}s.png", s / 1000), w, h, &rgb(&drawn(&staged(s, w, h), w, h, plates, Some(&bake))));
        }
        // On a set, 128x96 each, twice the size, one under another.
        let (sw, sh) = (128, 96);
        let mut px = Vec::new();
        for shot in [the_box(sw, sh), staged(62_000, sw, sh), staged(118_000, sw, sh)] {
            let small = rgb(&drawn(&shot, sw, sh, plates, Some(&bake)));
            for y in 0..sh * 2 {
                for x in 0..sw * 2 {
                    px.push(small[(y / 2) * sw + x / 2]);
                }
            }
        }
        save("sets.png", sw * 2, sh * 6, &px);
    }
}
