//! PTV's 3D on the graphics card, for the Media Pimper's feed (feed.rs): the bumps', shows' and ads' frames that solid.rs would
//! draw on the feeds' thread at twice the feed's 640 by 480, drawn by gpu3d.rs (the drawing P&D's studio has too) as solid draws
//! them, and read back halved, where solid's halved picture would have been. What's done to the picture after that (the letters,
//! the bug, the crawls, the signal) stays as it is. The sets stay on solid: their pictures are too small for a graphics card to
//! save anything on.
//!
//! While the feed draws (`drawing_with`), a frame keeps what it's asked to do over its background (solid.rs's `Op`): faces, spots
//! and balls, outlines, and passes over the whole picture (a fisheye, a whip's blur, a window's wall, fog). It's all handed to the
//! graphics card at once when the frame's halved, as gpu3d's `Step`s: the background as solid painted it (still on the processor,
//! so it looks the same), or as the shaders paint it themselves for the busiest (bumps.rs's `Paint`, gpu/paint.hlsl), then each in
//! order. This is PTV's part of the shaders: every texture of PTV's has a twin there (`twins`, gpu/*.hlsl); a frame with one that
//! hasn't is solid's.
//!
//! solid draws, for the same moment, whatever the graphics card can't: with no device or a software one, while its shaders compile,
//! a frame it isn't done with in time, and for a while after anything fails, or after three frames in a row it wasn't done with
//! (gpu.rs's `Life`). `PMS_SOLID=cpu` has solid draw it always.

use std::cell::{Cell, RefCell};

use super::bumps::Paint;
#[cfg(test)]
use super::solid::Face;
use super::solid::{Frame, Op, Rgb, Tex};
use crate::gpu3d::{Back, Backdrop, Drawn, Gpu3d, Job, Out, Program, Step};

/// How far a face may be and still be drawn: further than anything PTV has.
const FAR: f32 = 10_000.0;
/// How many frames late in a row is a failure.
const LATE_MOST: u32 = 3;

/// The texture twins, each solid's texture and the shader's function for it (named for its module and itself): gpu/<module>.hlsl.
macro_rules! twins {
    ($($m:ident :: $f:ident),* $(,)?) => {
        vec![$((super::$m::$f as Tex, concat!(stringify!($m), "_", stringify!($f)))),*]
    };
}

/// Every texture PTV's 3D has, and its twin in the shaders.
pub(crate) fn twins() -> Vec<(Tex, &'static str)> {
    twins![
        bumps::p_front, bumps::pad_top, bumps::zebra, bumps::checks, bumps::rainbow, bumps::tv_static, bumps::leopard, bumps::polka,
        bumps::drops, bumps::moon_top, bumps::tank_wall, bumps::tv_screen, bumps::tv_screen_fine, bumps::wallpaper, bumps::checker, bumps::solar_panel,
        bumps::visor, bumps::chest, bumps::tank_face, bumps::paper_tex, bumps::seat_top, bumps::windows, bumps::street,
        throne::busted, throne::candy, throne::gold_seat, throne::gauge, throne::loo_floor, throne::loo_wall, throne::bay_floor,
        throne::bay_wall, throne::candy_suit, throne::flames,
        metal::grille, metal::stage_top, metal::facet,
        news::desk_front, news::sleeves,
        crib::module_wall, crib::tiles, crib::checks, crib::hatch_face, crib::water_bag, crib::fridge_door, crib::solar, crib::poster,
        crib::bag, crib::crypt_tiles, crib::pads,
        ads::books, ads::law_desk, ads::cloth, ads::plaid, ads::pouch_front, ads::bottle, ads::board, ads::lid, ads::lid_fine, ads::pouch_fine,
        skate::worm,
    ]
}

/// One of the TVs' letters as the shaders have it: its five rows of three dots, each row's bits after the one above's.
fn packed(glyph: [u8; 5]) -> u32 {
    glyph.iter().enumerate().fold(0, |all, (row, dots)| all | u32::from(*dots & 7) << (3 * row))
}

/// PTV's part of the shaders (gpu3d.rs's `HEADER` before it, the drawing after): the glyphs its textures spell with, the helpers,
/// every texture's twin, which is which by number (`texel`, numbered as `twins` lists them, from 1), and what it paints behind
/// everything itself (`backdrop`).
fn source(twins: &[(Tex, &str)]) -> String {
    let mut s = format!("static const uint GLYPH_DOLLAR = {}u;\nstatic const uint GLYPH_1 = {}u;\n", packed(crate::tv::glyph('$')), packed(crate::tv::glyph('1')));
    // What the feed sets in type on PTV's 3D (ads.rs's `Typed`), as its textures sample it.
    s += &super::ads::typed_with(super::ads::Typed::hlsl);
    for part in [
        include_str!("gpu/helpers.hlsl"),
        include_str!("gpu/bumps.hlsl"),
        include_str!("gpu/throne.hlsl"),
        include_str!("gpu/metal.hlsl"),
        include_str!("gpu/news.hlsl"),
        include_str!("gpu/crib.hlsl"),
        include_str!("gpu/ads.hlsl"),
        include_str!("gpu/skate.hlsl"),
        include_str!("gpu/earth.hlsl"),
    ] {
        s += part;
        s.push('\n');
    }
    s += "float3 texel(uint tex, int2 p, float u, float v, float3 o) {\n    switch (tex) {\n";
    for (i, (_, name)) in twins.iter().enumerate() {
        s += &format!("    case {}: return {name}(p, u, v, o);\n", i + 1);
    }
    s += "    default: return float3(255, 0, 255);\n    }\n}\n";
    s += include_str!("gpu/paint.hlsl");
    s
}

/// What gpu3d draws PTV's 3D with.
fn program() -> Program {
    let twins = twins();
    let textures = twins.iter().enumerate().map(|(i, (t, _))| (*t, i as u32 + 1)).collect();
    Program { name: "ptv", who: "PTV's 3D on the feed", hlsl: source(&twins), textures }
}

// --- The feed's renderer ------------------------------------------------------------------------------------------------------

/// PTV's 3D on the graphics card, for one feed, or not: whatever it holds of the device goes when this does.
pub(crate) struct Renderer {
    gpu: Gpu3d,
    /// How many frames in a row it wasn't done with in time.
    late: u32,
    /// How many frames it's drawn, and how many solid drew instead while it was asked to.
    drawn: u64,
    fell: u64,
}

impl Default for Renderer {
    fn default() -> Self {
        Renderer::new()
    }
}

impl Renderer {
    /// PTV's renderer, its shaders kept in `%LOCALAPPDATA%\PimpMyShell\shaders` (in a test, nowhere).
    pub fn new() -> Renderer {
        Renderer { gpu: Gpu3d::new(program()).with_maps(super::earth::maps()).with_live(super::clouds::now), late: 0, drawn: 0, fell: 0 }
    }

    /// Whether it can draw now (and if not, whatever it needs is seen to for a later frame).
    fn ready(&mut self) -> bool {
        self.gpu.ready()
    }

    /// `fr` drawn by the graphics card and halved to `w` by `h`: None if it can't be, for solid to draw.
    fn halved(&mut self, fr: &Frame, w: usize, h: usize) -> Option<Vec<Rgb>> {
        let ops = fr.ops()?;
        let drew = match words() {
            Ok(words) => {
                let back = match fr.paint() {
                    Some(paint) => Back::Backdrop(backdrop(paint)),
                    None => Back::Painted(&fr.c),
                };
                // Earth in its sky is drawn from the maps (earth.rs).
                let maps = matches!(fr.paint(), Some(Paint::Sky { earth: Some(_), .. }));
                let job = Job { rw: fr.rw, rh: fr.rh, w, h, back, steps: ops.iter().map(step).collect(), bend: 0.0, words, far: FAR, maps };
                let mut px = Vec::new();
                match self.gpu.job(&job, Out::Rgb(&mut px)) {
                    Drawn::Fresh => {
                        self.late = 0;
                        self.drawn += 1;
                        return Some(px);
                    }
                    drew => drew,
                }
            }
            Err(too) => {
                self.gpu.say("too", || format!("TV: a picture of PTV's 3D on the feed is drawn by the processor: {too}"));
                Drawn::No
            }
        };
        if drew == Drawn::Late {
            self.late += 1;
            if self.late >= LATE_MOST {
                self.late = 0;
                self.gpu.fail(&format!("{LATE_MOST} frames in a row weren't done in time"));
            }
        }
        // Gone (it failed): solid draws the rest of this moment's frames too.
        if !self.gpu.is_ready() {
            READY.set(false);
        }
        self.fell += 1;
        None
    }
}

#[cfg(test)]
impl Renderer {
    /// One drawing on `gpu` (a test's), its shaders compiled, and ready to draw if it can be.
    pub fn on(gpu: std::sync::Arc<crate::straight::Gpu>) -> Renderer {
        Renderer { gpu: Gpu3d::on(program(), gpu, None).with_maps(super::earth::maps()).with_live(super::clouds::now), late: 0, drawn: 0, fell: 0 }
    }

    pub fn is_ready(&self) -> bool {
        self.gpu.is_ready()
    }

    /// How many frames it's drawn, and how many solid drew while it was asked to.
    pub fn counts(&self) -> (u64, u64) {
        (self.drawn, self.fell)
    }

    /// Its next frame fails, as a driver's going would have it.
    pub fn fail_next(&mut self) {
        self.gpu.fail_next();
    }

    pub fn backing_off(&self) -> bool {
        self.gpu.backing_off()
    }

    /// How much of the graphics card's memory it holds, in bytes.
    pub fn memory(&self) -> usize {
        self.gpu.memory()
    }

    /// Ready to draw, waiting for its shaders as long as they take (two minutes at most): whether it is.
    pub fn warm(&mut self) -> bool {
        self.gpu.warm()
    }
}

thread_local! {
    /// The renderer the feed draws with on this thread, while it draws (`drawing_with`); and whether it's ready to.
    static ON: RefCell<Option<Box<Renderer>>> = const { RefCell::new(None) };
    static READY: Cell<bool> = const { Cell::new(false) };
}

/// `draw`, with the frames it makes drawn on the graphics card by `renderer` where they can be (and by solid where they can't).
pub(crate) fn drawing_with<T>(renderer: &mut Option<Box<Renderer>>, draw: impl FnOnce() -> T) -> T {
    let Some(mut r) = renderer.take() else { return draw() };
    READY.set(r.ready());
    ON.set(Some(r));
    let out = draw();
    READY.set(false);
    *renderer = ON.take();
    out
}

/// Whether a frame made now is the graphics card's to draw (solid.rs's `Frame::new`).
pub(crate) fn wanted() -> bool {
    READY.get()
}

/// `fr`, the graphics card's to draw, drawn and halved to `w` by `h`: None if it can't be.
pub(crate) fn halved(fr: &Frame, w: usize, h: usize) -> Option<Vec<Rgb>> {
    ON.with(|on| on.borrow_mut().as_mut().and_then(|r| r.halved(fr, w, h)))
}

/// A frame's background being painted (solid.rs's `Frame::new`): in a test, its cost counted (`painted`).
pub(crate) fn background(paint: impl FnOnce()) {
    #[cfg(test)]
    let began = cycles();
    paint();
    #[cfg(test)]
    PAINTED.set(PAINTED.get() + cycles() - began);
}

#[cfg(test)]
thread_local! {
    static PAINTED: Cell<u64> = const { Cell::new(0) };
    static SEEN: RefCell<Option<Vec<Tex>>> = const { RefCell::new(None) };
}

/// This thread's cycles.
#[cfg(test)]
pub(crate) fn cycles() -> u64 {
    use windows::Win32::System::{Threading::GetCurrentThread, WindowsProgramming::QueryThreadCycleTime};
    let mut c = 0u64;
    let _ = unsafe { QueryThreadCycleTime(GetCurrentThread(), &mut c) };
    c
}

/// The cycles this thread's spent painting frames' backgrounds, so far.
#[cfg(test)]
pub(crate) fn painted() -> u64 {
    PAINTED.get()
}

/// The textures of faces drawn on this thread, while a test's counting them (`seeing`).
#[cfg(test)]
pub(crate) fn seen(faces: &[Face]) {
    SEEN.with(|s| {
        if let Some(seen) = s.borrow_mut().as_mut() {
            for t in faces.iter().filter_map(|f| f.mat.tex) {
                if !seen.iter().any(|o| std::ptr::fn_addr_eq(*o, t)) {
                    seen.push(t);
                }
            }
        }
    });
}

/// `draw`, and every texture the faces it draws have.
#[cfg(test)]
fn seeing(draw: impl FnOnce()) -> Vec<Tex> {
    SEEN.set(Some(Vec::new()));
    draw();
    SEEN.take().unwrap_or_default()
}

// --- What's handed over -------------------------------------------------------------------------------------------------------

/// What a frame was asked to do, as gpu3d draws it.
fn step(op: &Op) -> Step<'_> {
    match op {
        Op::Draw { faces, cam, ambient, ctx } => Step::Faces { faces, cam, ambient: *ambient, ctx: ctx.clone(), kept: false },
        Op::Spot { x, y, r, col, hidden, each } => Step::Spot { x: *x, y: *y, r: *r, col: *col, hidden: *hidden, each: *each },
        Op::Outline { t, col } => Step::Outline { t: *t, col: *col },
        Op::Effect(e) => Step::Effect(*e),
    }
}

fn rgb(c: Rgb) -> u32 {
    u32::from(c[0]) << 16 | u32::from(c[1]) << 8 | u32::from(c[2])
}

/// The words the textures spell, as the shaders have them: how many letters each has, and each of its letters. Too long: why.
fn words() -> Result<[[u32; 4]; 9], String> {
    let mut out = [[0u32; 4]; 9];
    for (w, word) in [crate::lang::ptv_ads::GO_BIG_1.t(), crate::lang::ptv_ads::GO_BIG_2.t()].into_iter().enumerate() {
        let letters: Vec<char> = word.chars().collect();
        if letters.len() > 16 {
            return Err(format!("a word of {} letters", letters.len()));
        }
        out[0][w] = letters.len() as u32;
        for (i, c) in letters.iter().enumerate() {
            out[1 + w * 4 + i / 4][i % 4] = packed(crate::tv::glyph(*c));
        }
    }
    Ok(out)
}

/// `paint`, as gpu/paint.hlsl's `backdrop` takes it.
fn backdrop(paint: Paint) -> Backdrop {
    let c = |c: Rgb| rgb(c) as i32;
    let mut b = Backdrop::default();
    match paint {
        Paint::Flat(col) => b.i = [1, c(col), 0, 0],
        Paint::Gradient { rh, top, bottom } => {
            b.i = [2, c(top), c(bottom), 0];
            b.f = [(rh.max(2) - 1) as f32, 0.0, 0.0, 0.0];
        }
        Paint::Sunburst { rw, rh, c1, c2, spin, rays } => {
            b.i = [3, c(c1), c(c2), 0];
            b.f = [spin, rays, rw as f32 / 2.0, rh as f32 / 2.0];
        }
        Paint::Sky { cam, earth, fine, stars } => {
            let (_, r, u, f, big_f) = cam.basis();
            let (cw, ch) = cam.size();
            b.i = [4, i32::from(fine), i32::from(!stars), i32::from(earth.is_some())];
            b.r = [r[0], r[1], r[2], cw];
            b.u = [u[0], u[1], u[2], ch];
            b.a = [f[0], f[1], f[2], big_f];
            // Earth (gpu/earth.hlsl): the way to its middle and how big it is, the Sun in its own frame, and how the scene's
            // directions turn into that.
            if let Some(g) = earth {
                let row = |v: [f32; 3]| [v[0], v[1], v[2], 0.0];
                b.e = [g.e[0], g.e[1], g.e[2], g.erad];
                b.f = row(g.sun);
                (b.g, b.h, b.j) = (row(g.turn[0]), row(g.turn[1]), row(g.turn[2]));
            }
        }
        Paint::Synthwave { rw, rh, t, fine } => {
            b.i = [5, i32::from(fine), 0, 0];
            b.f = [t, rw as f32, rh as f32, 0.0];
        }
        Paint::Bowl { rw, rh, s, spin, calm } => {
            b.i = [6, 0, 0, 0];
            b.f = [rw as f32, rh as f32, 12.0 * s, 0.0];
            b.r = [spin, calm, 0.0, 0.0];
        }
        Paint::Radial { rw, rh, c1, c2, ox, oy, ax, ay, k } => {
            b.i = [7, c(c1), c(c2), 0];
            b.f = [ox, oy, ax, ay];
            b.r = [k, rw as f32, rh as f32, 0.0];
        }
        Paint::Glow { rw, rh, c1, c2 } => {
            b.i = [8, c(c1), c(c2), 0];
            b.f = [rw as f32 / 2.0, rh as f32 * 0.32, rh as f32 * 0.75, 0.0];
        }
        Paint::Haze { rw, rh, c1, c2 } => {
            b.i = [9, c(c1), c(c2), 0];
            b.f = [rw as f32, rh as f32, 0.0, 0.0];
        }
        Paint::Plaid { s } => {
            b.i = [10, 0, 0, 0];
            b.f = [s * 2.0 * 40.0, 0.0, 0.0, 0.0];
        }
        Paint::Rays { cx, cy, reach, c1, c2 } => {
            b.i = [11, c(c1), c(c2), 0];
            b.f = [cx, cy, reach, 0.0];
        }
    }
    b
}

#[cfg(test)]
mod tests {
    use super::super::{Bump, Now, Playing, SHOWS, ads, bumps, crib, show, throne};
    use super::*;
    use crate::tv::Canvas;
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    type Make = Box<dyn Fn() -> Box<dyn Bump>>;

    /// Every bump, show (each episode of those that have them) and ad, each made as it plays: what's compared.
    fn everything(now: &Now) -> Vec<(String, Make)> {
        let mut all: Vec<(String, Make)> = Vec::new();
        for kind in bumps::Kind::ALL {
            all.push((kind.name().to_string(), Box::new(move || Box::new(Playing::new(kind, 0.4)))));
        }
        for s in SHOWS.iter().filter(|s| s.name != super::super::BREAK) {
            let now = now.clone();
            all.push((s.name.to_string(), Box::new(move || show(s.name, &now).expect("a show"))));
        }
        for i in 0..3 {
            let now1 = now.clone();
            all.push((format!("crib {i}"), Box::new(move || crib::every_episode(&now1).remove(i))));
            let now2 = now.clone();
            all.push((format!("throne {i}"), Box::new(move || throne::every_episode(&now2).remove(i))));
        }
        for ad in &ads::ADS {
            let now = now.clone();
            all.push((ad.name.to_string(), Box::new(move || (ad.play)(&ads::Spot::of(&now)))));
        }
        all
    }

    /// How many of two pictures' pixels (BGRA) differ by more than `much` in any channel, as a part of all, and the mean difference.
    fn compare(a: &[u8], b: &[u8], much: i32) -> (f64, f64) {
        let (mut over, mut sum) = (0usize, 0i64);
        for (x, y) in a.chunks(4).zip(b.chunks(4)) {
            let d = (0..3).map(|i| (i32::from(x[i]) - i32::from(y[i])).abs()).max().unwrap_or(0);
            over += usize::from(d > much);
            sum += i64::from(d);
        }
        let n = (a.len() / 4).max(1) as f64;
        (over as f64 / n, sum as f64 / n)
    }

    /// `make`'s bump played twice, `step` ms a frame, by solid and by `gpu`, `w` by `h`: each picture both drew, compared. The worst
    /// part of a picture off by more than 60, the worst mean, and how many pictures were compared.
    fn both(make: &dyn Fn() -> Box<dyn Bump>, gpu: &mut Option<Box<Renderer>>, (w, h): (usize, usize), step: i64, fine: bool) -> (f64, f64, usize) {
        let (mut cpu, mut on) = (make(), make());
        let (mut a, mut b) = (vec![0u8; w * h * 4], vec![0u8; w * h * 4]);
        let (mut worst, mut worst_mean, mut n) = (0.0f64, 0.0f64, 0);
        let mut ms = 0;
        loop {
            let dt = if ms == 0 { 0 } else { step };
            // As the feed draws it (fine.rs), or as a set does.
            let as_drawn = |draw: &mut dyn FnMut() -> Option<bool>| if fine { super::super::fine::drawing(Some((170, 96)), || bumps::graphics_within(80, draw)) } else { draw() };
            let da = as_drawn(&mut || cpu.frame(dt, &mut Canvas { w, h, px: &mut a }));
            let db = as_drawn(&mut || drawing_with(gpu, || on.frame(dt, &mut Canvas { w, h, px: &mut b })));
            ms += step;
            match (da, db) {
                (Some(x), Some(y)) => {
                    if x && y {
                        let (over, mean) = compare(&a, &b, 60);
                        (worst, worst_mean, n) = (worst.max(over), worst_mean.max(mean), n + 1);
                    }
                }
                _ => break,
            }
            assert!(ms < 200_000, "it ends");
        }
        (worst, worst_mean, n)
    }

    /// Every bump, show and ad `pick` picks, drawn by the graphics card (WARP, made for the test, so it runs where there's none) as
    /// solid draws it: within the studio's tolerance, under 0.5% of a picture's pixels off by more than 60, and under 1 off on
    /// average.
    fn the_graphics_card_draws_as_solid_does(pick: impl Fn(&str) -> bool) {
        the_graphics_card_draws_as_solid_does_on(pick, false);
    }

    fn the_graphics_card_draws_as_solid_does_on(pick: impl Fn(&str) -> bool, fine: bool) {
        let Ok(warp) = crate::straight::warp() else { return };
        let mut gpu = Some(Box::new(Renderer::on(warp)));
        assert!(gpu.as_ref().is_some_and(|g| g.is_ready()), "the shaders compiled");
        let now = Now { online: true, ..Now::default() };
        let mut bad = Vec::new();
        for (name, make) in everything(&now).iter().filter(|(n, _)| pick(n)) {
            let step = if bumps::Kind::from_name(name).is_some() { 500 } else { 2500 };
            let (over, mean, n) = both(make.as_ref(), &mut gpu, (320, 240), step, fine);
            println!("{name:18} {n:3} pictures: at worst {:.3}% of a picture's pixels off by more than 60, {mean:.3} on average", over * 100.0);
            if !(over < 0.005 && mean < 1.0 && n > 0) {
                bad.push(format!("{name}: {:.2}% off by more than 60, {mean:.2} on average, {n} pictures", over * 100.0));
            }
        }
        let (drawn, fell) = gpu.as_ref().map_or((0, 0), |g| g.counts());
        println!("the graphics card drew {drawn} frames, solid {fell}");
        assert!(drawn > 0 && fell == 0, "drawn by the graphics card: {drawn}, by solid: {fell}");
        assert!(bad.is_empty(), "{bad:#?}");
    }

    fn is_bump(name: &str) -> bool {
        bumps::Kind::ALL.iter().any(|k| k.name() == name)
    }

    #[test]
    fn the_graphics_card_draws_the_bumps_as_solid_does() {
        the_graphics_card_draws_as_solid_does(is_bump);
    }

    /// The same as the feed draws them (fine.rs): its sky, its TVs' screens and its letters drawn for its size.
    #[test]
    fn the_graphics_card_draws_the_feeds_bumps_as_solid_does() {
        the_graphics_card_draws_as_solid_does_on(|name| is_bump(name) || name.starts_with("crib") || name == "sal", true);
    }

    #[test]
    fn the_graphics_card_draws_the_shows_as_solid_does() {
        the_graphics_card_draws_as_solid_does(|name| !is_bump(name) && !ads::ADS.iter().any(|a| a.name == name));
    }

    #[test]
    fn the_graphics_card_draws_the_ads_as_solid_does() {
        the_graphics_card_draws_as_solid_does(|name| ads::ADS.iter().any(|a| a.name == name));
    }

    /// What the feed sets in type on PTV's 3D (ads.rs's `Typed`: DON'T GO!'s lid, Sal's prices) is drawn by the graphics card as solid
    /// draws it, on the feed, where it's typed.
    #[test]
    fn the_feeds_type_on_ptvs_3d_is_drawn_by_the_graphics_card_as_by_solid() {
        let Ok(warp) = crate::straight::warp() else { return };
        let mut gpu = Some(Box::new(Renderer::on(warp)));
        let now = Now { online: true, ..Now::default() };
        let (w, h) = (320, 240);
        let mut compared = 0;
        for (name, until) in [("dont-go", 8000), ("sal", 4200)] {
            let ad = ads::ADS.iter().find(|a| a.name == name).expect("the ad");
            let (mut cpu, mut on) = ((ad.play)(&ads::Spot::of(&now)), (ad.play)(&ads::Spot::of(&now)));
            let (mut a, mut b) = (vec![0u8; w * h * 4], vec![0u8; w * h * 4]);
            let fine = |draw: &mut dyn FnMut() -> Option<bool>| super::super::fine::drawing(Some((85, 48)), || bumps::graphics_within(80, draw));
            let mut ms = 0;
            while ms <= until {
                let dt = if ms == 0 { 0 } else { 400 };
                let da = fine(&mut || cpu.frame(dt, &mut Canvas { w, h, px: &mut a }));
                let db = drawing_with(&mut gpu, || fine(&mut || on.frame(dt, &mut Canvas { w, h, px: &mut b })));
                if da == Some(true) && db == Some(true) && ms >= until - 1200 {
                    let (over, mean) = compare(&a, &b, 60);
                    assert!(over < 0.005 && mean < 1.0, "{name} at {ms} ms: {:.2}% off by more than 60, {mean:.2} on average", over * 100.0);
                    compared += 1;
                }
                ms += 400;
            }
        }
        let (drawn, fell) = gpu.as_ref().map_or((0, 0), |g| g.counts());
        assert!(compared > 0 && drawn > 0 && fell == 0, "compared {compared}, drawn by the graphics card {drawn}, by solid {fell}");
    }

    /// Every background the graphics card paints itself (bumps.rs's `Paint`), as solid paints it: whatever shot they're in.
    #[test]
    fn the_graphics_card_paints_every_background_as_solid_does() {
        let Ok(warp) = crate::straight::warp() else { return };
        let mut gpu = Some(Box::new(Renderer::on(warp)));
        let sc = bumps::Sc::new(320, 240);
        let cam = sc.cam([0.3, 0.2, -3.0], [0.0; 3], 50.0);
        let paints = [
            Paint::Flat([12, 200, 30]),
            bumps::gradient(&sc, [40, 80, 190], [170, 210, 245]),
            bumps::sunburst(&sc, [255, 70, 170], [140, 40, 210], 0.7, 14.0),
            bumps::sky(&cam, Some(super::super::solid::norm([0.1, -0.3, 0.9])), 0.4),
            bumps::sky(&cam, None, 0.0),
            // As the feed has it: soft stars, and Earth smooth, near and far, and seen from over its pole.
            super::super::fine::drawing(None, || bumps::sky(&cam, Some(super::super::solid::norm([0.1, -0.3, 0.9])), 0.4)),
            super::super::fine::drawing(None, || bumps::sky(&cam, Some(super::super::solid::norm([0.3, -0.9, 0.3])), 0.95)),
            super::super::fine::drawing(None, || bumps::sky(&sc.cam([0.0, 2.0, -0.6], [0.0, -1.0, 0.0], 70.0), Some([0.0, -1.0, 0.0]), 0.8)),
            super::super::fine::drawing(None, || bumps::sky(&cam, None, 0.0)),
            bumps::synthwave(&sc, 1.3),
            super::super::fine::drawing(None, || bumps::synthwave(&sc, 1.3)),
            Paint::Bowl { rw: sc.rw, rh: sc.rh, s: sc.s, spin: 3.0, calm: 0.3 },
            Paint::Radial { rw: sc.rw, rh: sc.rh, c1: [96, 98, 116], c2: [0, 0, 0], ox: 0.5, oy: 0.25, ax: 1.4, ay: 1.0, k: 1.9 },
            Paint::Glow { rw: sc.rw, rh: sc.rh, c1: [210, 30, 40], c2: [6, 3, 8] },
            Paint::Haze { rw: sc.rw, rh: sc.rh, c1: [40, 10, 60], c2: [6, 2, 12] },
            Paint::Plaid { s: sc.s },
            Paint::Rays { cx: 300.0, cy: 200.0, reach: 38.0 * sc.s, c1: [120, 90, 20], c2: [0, 0, 0] },
        ];
        let bytes = |px: Vec<Rgb>| -> Vec<u8> { px.iter().flat_map(|c| [c[2], c[1], c[0], 255]).collect() };
        for (i, paint) in paints.iter().enumerate() {
            let cpu = bytes(Frame::new(sc.rw, sc.rh, *paint).halved(sc.w, sc.h));
            let on = bytes(drawing_with(&mut gpu, || Frame::new(sc.rw, sc.rh, *paint).halved(sc.w, sc.h)));
            let (over, mean) = compare(&cpu, &on, 60);
            assert!(over < 0.005 && mean < 1.0, "background {i}: {:.2}% off by more than 60, {mean:.2} on average", over * 100.0);
        }
        assert_eq!(gpu.as_ref().map(|g| g.counts()), Some((paints.len() as u64, 0)), "each painted by the graphics card");
    }

    /// Earth in the sky (earth.rs, gpu/earth.hlsl), by the graphics card as by solid: far off and close under the station, as
    /// the sets have it and as the feed does, by day over land and over the Sun's glint in the sea, at the day's edge, and by
    /// night over a continent's lights; within the same tolerance.
    #[test]
    fn the_graphics_card_paints_earth_as_solid_does() {
        let Ok(warp) = crate::straight::warp() else { return };
        earth_by(warp);
    }

    /// The same by this PC's own graphics card, if it has one (through a surface made for the test, as the feed's is): its way
    /// with a block-compressed map's last bit is its own. `cargo test -p pms --lib -- --ignored
    /// this_pcs_graphics_card_paints_earth --nocapture`.
    #[test]
    #[ignore = "this PC's graphics card"]
    fn this_pcs_graphics_card_paints_earth_as_solid_does() {
        let surface = crate::straight::Straight::new(720, 480).map_err(|e| println!("no surface: {e}")).ok();
        let Some(card) = surface.as_ref().and_then(|_| crate::straight::held()) else { return println!("no graphics card") };
        earth_by(card);
        drop(surface);
    }

    fn earth_by(device: Arc<crate::straight::Gpu>) {
        use super::super::earth;
        let mut gpu = Some(Box::new(Renderer::on(device)));
        let sc = bumps::Sc::new(320, 240);
        let moments = [
            ("Africa by day", earth::when_over(20.0, 15.0, true)),
            ("the Pacific by day", earth::when_over(5.0, -150.0, true)),
            ("the day's edge", earth::when_at_the_edge()),
            ("Europe by night", earth::when_over(46.0, 8.0, false)),
            ("India by night", earth::when_over(22.0, 79.0, false)),
            ("the Himalaya by day", earth::when_over(30.0, 85.0, true)),
            // Ringworld over Illinois, a third of the way round from where the station is, and face on over it.
            ("Ringworld from the Atlantic", earth::when_over(30.0, -40.0, true)),
            ("Ringworld from over Illinois", earth::when_over(40.0, -89.0, true)),
        ];
        // Far off over the moon, close under the station (the orbit shots' camera), and straight down from the Cupola.
        let cams = [
            (sc.cam([0.5, 0.0, -4.4], [0.05, -0.15, 0.0], 45.0), [-0.38, 0.22, 0.9], 0.2),
            (sc.cam([0.0, 0.9, -3.4], [0.0, 0.55, 0.0], 50.0), [0.1, -0.9, 0.45], 0.95),
            (sc.cam([0.0, 2.0, -0.6], [0.35, -1.0, 0.9], 60.0), [0.0, -1.0, 0.0], 1.15),
        ];
        let bytes = |px: Vec<Rgb>| -> Vec<u8> { px.iter().flat_map(|c| [c[2], c[1], c[0], 255]).collect() };
        let mut painted = 0;
        let (mut worst_over, mut worst_mean) = (0.0f64, 0.0f64);
        for (name, moment) in moments {
            assert!(moment > 0, "{name}");
            for (cam, e, erad) in cams {
                for fine in [false, true] {
                    let sky = || bumps::sky(&cam, Some(super::super::solid::norm(e)), erad);
                    let paint = earth::at(moment, || if fine { super::super::fine::drawing(None, sky) } else { sky() });
                    let cpu = bytes(Frame::new(sc.rw, sc.rh, paint).halved(sc.w, sc.h));
                    let on = bytes(drawing_with(&mut gpu, || Frame::new(sc.rw, sc.rh, paint).halved(sc.w, sc.h)));
                    // Earth is in the picture, and not all one color.
                    let lit = cpu.chunks(4).filter(|p| u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2]) > 120).count();
                    assert!(lit > 100 || name.contains("night"), "{name}, {erad}: {lit} pixels of it lit");
                    let (over, mean) = compare(&cpu, &on, 60);
                    (worst_over, worst_mean) = (worst_over.max(over), worst_mean.max(mean));
                    if name.starts_with("Ringworld") {
                        // The ring is a few hundred pixels of the picture at most: closer, there.
                        let (near, _) = compare(&cpu, &on, 24);
                        println!("{name}, {erad}, fine {fine}: {:.3}% off by more than 24", near * 100.0);
                        assert!(near < 0.003, "{name}, Earth {erad} across: {:.2}% off by more than 24", near * 100.0);
                    }
                    assert!(over < 0.005 && mean < 1.0, "{name}, Earth {erad} across{}: {:.2}% off by more than 60, {mean:.2} on average", if fine { ", as the feed has it" } else { "" }, over * 100.0);
                    painted += 1;
                }
            }
        }
        println!("Earth, {painted} skies: at worst {:.3}% of a picture's pixels off by more than 60, {worst_mean:.3} on average", worst_over * 100.0);
        assert_eq!(gpu.as_ref().map(|g| g.counts()), Some((painted, 0)), "each painted by the graphics card");
    }

    #[test]
    fn a_frame_the_graphics_card_fails_is_drawn_by_solid_and_it_waits_a_while() {
        let Ok(warp) = crate::straight::warp() else { return };
        let mut gpu = Some(Box::new(Renderer::on(warp)));
        let (w, h) = (160, 120);
        let (mut cpu, mut on) = (Playing::new(bumps::Kind::Squash, 0.4), Playing::new(bumps::Kind::Squash, 0.4));
        let (mut a, mut b) = (vec![0u8; w * h * 4], vec![0u8; w * h * 4]);
        // One drawn by the graphics card first, to be sure it draws.
        cpu.frame(0, &mut Canvas { w, h, px: &mut a });
        drawing_with(&mut gpu, || on.frame(0, &mut Canvas { w, h, px: &mut b }));
        assert_eq!(gpu.as_ref().map(|g| g.counts()), Some((1, 0)));
        if let Some(g) = gpu.as_mut() {
            g.fail_next();
        }
        for _ in 0..2 {
            cpu.frame(1500, &mut Canvas { w, h, px: &mut a });
            drawing_with(&mut gpu, || on.frame(1500, &mut Canvas { w, h, px: &mut b }));
            assert!(a == b, "solid's, to the pixel");
        }
        assert!(gpu.as_ref().is_some_and(|g| g.backing_off() && !g.is_ready() && g.counts() == (1, 1)), "and solid's for a while");
    }

    /// Every texture PTV's bumps, shows and ads are drawn with has its twin in the shaders, each its own number and name.
    #[test]
    fn every_texture_ptv_draws_with_has_its_twin_on_the_graphics_card() {
        let now = Now { online: true, ..Now::default() };
        let mut seen: Vec<Tex> = Vec::new();
        for (_, make) in everything(&now) {
            let (w, h) = (64, 48);
            let mut px = vec![0u8; w * h * 4];
            let mut b = make();
            let more = seeing(|| while b.frame(67, &mut Canvas { w, h, px: &mut px }).is_some() {});
            for t in more {
                if !seen.iter().any(|o| std::ptr::fn_addr_eq(*o, t)) {
                    seen.push(t);
                }
            }
        }
        let twins = twins();
        assert!(seen.len() >= 40, "{} textures", seen.len());
        for t in &seen {
            assert!(twins.iter().any(|(known, _)| std::ptr::fn_addr_eq(*known, *t)), "a texture the shaders haven't: give gpu/<module>.hlsl a twin of it, and `twins` its name");
        }
        let mut names: Vec<&str> = twins.iter().map(|(_, n)| *n).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), twins.len(), "each its own name");
        assert!(twins.iter().enumerate().all(|(i, (t, _))| twins[..i].iter().all(|(o, _)| !std::ptr::fn_addr_eq(*o, *t))), "each once");
        let all = source(&twins);
        for (_, name) in &twins {
            assert!(all.contains(&format!("float3 {name}(int2 param, float u, float v, float3 o)")), "{name} in the shaders");
        }
        assert!(words().is_ok(), "the lid's words fit");
        assert_eq!(packed([7, 5, 7, 5, 5]), 7 | 5 << 3 | 7 << 6 | 5 << 9 | 5 << 12);
    }

    fn write_png(path: &std::path::Path, w: usize, h: usize, rgb: &[u8]) {
        let file = std::fs::File::create(path).unwrap();
        let mut e = png::Encoder::new(file, w as u32, h as u32);
        e.set_color(png::ColorType::Rgb);
        e.write_header().unwrap().write_image_data(rgb).unwrap();
    }

    /// For looking at: a few bumps, shows and ads as the feed has them, solid's above the graphics card's at half size (320 by
    /// 480), and a crop of each at the feed's own size, into `PMS_PREVIEW_OUT` as `ptv-gpu-<name>.png` and `ptv-gpu-<name>-crop.png`.
    #[test]
    #[ignore = "writes pictures somewhere to look at"]
    fn ptv_on_the_graphics_card_beside_solid() {
        let Some(out) = std::env::var_os("PMS_PREVIEW_OUT").map(std::path::PathBuf::from) else { return };
        let mut gpu = Some(Box::new(Renderer::on(crate::straight::warp().expect("WARP"))));
        let now = Now { online: true, ..Now::default() };
        let all = everything(&now);
        // Which, how far in, and where the crop goes (its top left, at the feed's size).
        let picks: [(&str, i64, (usize, usize)); 9] = [
            ("ident-tumble", 2500, (200, 140)),
            ("ident-squash", 3000, (200, 180)),
            ("ident-kaiju", 3300, (200, 160)),
            ("homage-funnel", 5000, (200, 120)),
            ("homage-spacewalk", 6000, (200, 120)),
            ("news", 9000, (200, 160)),
            ("crib 0", 6000, (200, 120)),
            ("throne 1", 12000, (200, 120)),
            ("law", 4000, (200, 120)),
        ];
        let (w, h) = (640, 480);
        for (name, at, (cx, cy)) in picks {
            let Some((_, make)) = all.iter().find(|(n, _)| n == name) else { continue };
            let (mut cpu, mut on) = (make(), make());
            let (mut a, mut b) = (vec![0u8; w * h * 4], vec![0u8; w * h * 4]);
            cpu.frame(at, &mut Canvas { w, h, px: &mut a });
            drawing_with(&mut gpu, || on.frame(at, &mut Canvas { w, h, px: &mut b }));
            let (hw, hh) = (w / 2, h / 2);
            let mut sheet = vec![0u8; hw * hh * 2 * 3];
            for (k, px) in [&a, &b].into_iter().enumerate() {
                for y in 0..hh {
                    for x in 0..hw {
                        let o = ((k * hh + y) * hw + x) * 3;
                        for ch in 0..3 {
                            let sum: u32 = [(0, 0), (1, 0), (0, 1), (1, 1)].iter().map(|(dx, dy)| u32::from(px[((y * 2 + dy) * w + x * 2 + dx) * 4 + 2 - ch])).sum();
                            sheet[o + ch] = (sum / 4) as u8;
                        }
                    }
                }
            }
            write_png(&out.join(format!("ptv-gpu-{}.png", name.replace(' ', "-"))), hw, hh * 2, &sheet);
            let (cw, ch_) = (240, 120);
            let mut crop = vec![0u8; cw * ch_ * 2 * 3];
            for (k, px) in [&a, &b].into_iter().enumerate() {
                for y in 0..ch_ {
                    for x in 0..cw {
                        let i = ((cy + y).min(h - 1) * w + (cx + x).min(w - 1)) * 4;
                        let o = ((k * ch_ + y) * cw + x) * 3;
                        crop[o..o + 3].copy_from_slice(&[px[i + 2], px[i + 1], px[i]]);
                    }
                }
            }
            write_png(&out.join(format!("ptv-gpu-{}-crop.png", name.replace(' ', "-"))), cw, ch_ * 2, &crop);
            let (over, mean) = compare(&a, &b, 60);
            println!("{name}: {:.3}% off by more than 60, {mean:.3} on average", over * 100.0);
        }
    }

    /// This thread's CPU time so far, in ms.
    fn cpu_ms() -> f64 {
        use windows::Win32::Foundation::FILETIME;
        use windows::Win32::System::Threading::{GetCurrentThread, GetThreadTimes};
        let (mut a, mut b, mut k, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
        let _ = unsafe { GetThreadTimes(GetCurrentThread(), &mut a, &mut b, &mut k, &mut u) };
        let t = |f: FILETIME| (u64::from(f.dwHighDateTime) << 32 | u64::from(f.dwLowDateTime)) as f64 / 10_000.0;
        t(k) + t(u)
    }

    /// What PTV's 3D costs the feeds' thread, by solid and by the graphics card (this PC's own, through a surface made for the test as
    /// the feed's is; or WARP, where there's none): a picture's ms by the clock and the thread's own cycles, over 75 moments a
    /// fifteenth of a second apart, and the backgrounds' share; then 4 s played in real time, the latest moment drawn whenever the
    /// last is done and sent through the broadcast signal, as the feeds' thread does: pictures a second, and the thread's CPU.
    /// `cargo test -p pms --lib -- --ignored what_ptv_costs_the_feed --nocapture --test-threads=1`.
    #[test]
    #[ignore = "measures"]
    fn what_ptv_costs_the_feed() {
        use super::super::feed::{Feeder, Moment, tests_dues, tests_recipe};
        use crate::feed::signal::Signal;
        let surface = crate::straight::Straight::new(720, 480).map_err(|e| println!("no surface: {e}")).ok();
        let hardware = surface.as_ref().and_then(|_| crate::straight::held());
        let device = hardware.clone().or_else(|| crate::straight::warp().ok());
        println!("graphics card: {}", if hardware.is_some() { "this PC's" } else { "WARP" });
        if let Some(d) = device.clone() {
            let began = Instant::now();
            let r = Renderer::on(d);
            println!("its shaders compiled afresh in {} ms (ready: {})", began.elapsed().as_millis(), r.is_ready());
        }
        let only = std::env::var("PMS_PTV_ONLY").unwrap_or_default();
        let now = Now { online: true, ..Now::default() };
        for (label, dev) in [("solid", None), ("GPU", device.clone())].into_iter().filter(|(l, _)| only.is_empty() || only.eq_ignore_ascii_case(l)) {
            crate::gpu::give(dev.clone());
            let fresh = || {
                let mut f = Feeder::new();
                if dev.is_some() {
                    assert!(f.warm(), "the graphics card's ready");
                }
                f
            };
            for due in tests_dues() {
                let recipe = Arc::new(tests_recipe(due, &now));
                let mut f = fresh();
                for i in 0..3 {
                    f.draw(&Moment::Bump { serial: 1, recipe: recipe.clone(), ms: i * 67, set: (85, 48) });
                }
                let mut f = fresh();
                let (t, c, p) = (Instant::now(), cycles(), painted());
                let drawn = (0..75).filter(|i| f.draw(&Moment::Bump { serial: 1, recipe: recipe.clone(), ms: *i as i64 * 67, set: (85, 48) }).is_some()).count().max(1);
                let (ms, mc, bg) = (t.elapsed().as_secs_f64() * 1000.0 / drawn as f64, (cycles() - c) as f64 / 1e6 / drawn as f64, (painted() - p) as f64 / 1e6 / drawn as f64);
                println!("{label:5} {:16} {drawn:3} pictures: {ms:6.2} ms, {mc:6.2} M cycles a picture ({bg:5.2} M of it backgrounds); {:.1} MB on the graphics card", due.name(), f.gpu_memory() as f64 / 1e6);
                let mut f = fresh();
                let mut s = Signal::new();
                let (t, c) = (Instant::now(), cpu_ms());
                let (mut pictures, mut last) = (0, -1);
                while t.elapsed() < Duration::from_secs(4) {
                    let ms = t.elapsed().as_millis() as i64;
                    if ms == last {
                        std::thread::sleep(Duration::from_millis(1));
                        continue;
                    }
                    last = ms;
                    if let Some(p) = f.draw(&Moment::Bump { serial: 1, recipe: recipe.clone(), ms, set: (85, 48) }) {
                        s.encode(f.pixels(), &[p]);
                        pictures += 1;
                    }
                }
                let secs = t.elapsed().as_secs_f64();
                println!("{label:5} {:16} in real time: {:5.1} pictures a second, the thread's CPU {:4.0} ms a second", due.name(), pictures as f64 / secs, (cpu_ms() - c) / secs);
            }
            // Every bump, show and ad at the feed's size, a picture every half second of a bump and every second and a half of the
            // rest: what a picture costs the thread, and the backgrounds solid still paints.
            let mut gpu = dev.clone().map(|d| Box::new(Renderer::on(d)));
            for (name, make) in everything(&now) {
                let (w, h) = (640, 480);
                let mut px = vec![0u8; w * h * 4];
                let mut b = make();
                let step = if bumps::Kind::ALL.iter().any(|k| k.name() == name) { 500 } else { 1500 };
                let (c, p) = (cycles(), painted());
                let mut n = 0;
                let mut first = true;
                // As the feed draws it: its graphics in title safe, drawn for its size (fine.rs).
                let mut frame = |ms: i64| super::super::fine::drawing(Some((85, 48)), || bumps::graphics_within(80, || b.frame(ms, &mut Canvas { w, h, px: &mut px })));
                while let Some(drew) = drawing_with(&mut gpu, || frame(if first { 0 } else { step })) {
                    first = false;
                    n += usize::from(drew);
                }
                let n = n.max(1) as f64;
                println!("{label:5} {name:18} {n:4} pictures: {:6.1} M cycles a picture, {:5.1} M of it backgrounds", (cycles() - c) as f64 / 1e6 / n, (painted() - p) as f64 / 1e6 / n);
            }
        }
        crate::gpu::give(None);
        drop(surface);
    }
}
