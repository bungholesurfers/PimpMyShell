//! PTV's bumps: what Number One shows between its pictures of the tank, as a channel's idents ran between its programmes. Eleven
//! idents (the P as a thing in the world, after MTV's early IDs, a few seconds each) and seven homages to a 1985 music video, 10 s
//! each, with the same astronaut. The newer ones move the camera as that video's crew did (reel.rs): reverse tracking at knee
//! height, a face in the lens, cranes, orbits, a dolly zoom, a banking chase. Scenes as code, frame by frame, drawn
//! by pms-draw's solid.rs at the screen's real size: a bigger display scale gets more detail, not bigger pixels. The letters and PTV's bug
//! are in whole pixels, one a dot below 200%, two from there; on the feed, drawn for its size (fine.rs). 15 frames a second.
//!
//! Nothing's random: what looks it (the flames, the smoke, the static, the blocks flying in) is `noise` of where and when.

use std::f32::consts::PI;
use std::sync::LazyLock;

use pms_draw::gpu3d::Backdrop;
use pms_draw::solid::{Cam, Ctx, Frame, Mat, Mesh, Painter, Rgb, Side, V3, add, all, at, clamp01, color, cube, dot, ease, hue, lerp, mix, mul, noise, norm, one, only, place, shade, sub, textured, turn};

pub(crate) const FPS: usize = 15;

pub(super) const PEE: Rgb = [246, 210, 46];
pub(super) const PEE_DARK: Rgb = [196, 150, 18];
const EMPTY: Rgb = [232, 232, 238];
pub(super) const SIDE: Rgb = [30, 143, 214];
pub(super) const RED: Rgb = [200, 32, 42];
pub(super) const INK: Rgb = [0, 0, 0];
pub(super) const NAVY: Rgb = [28, 34, 82];
pub(super) const WHITE: Rgb = [255, 255, 255];
const SPACE_BG: Rgb = [4, 6, 16];
pub(super) const SUIT: Rgb = [232, 232, 238];
pub(super) const BOOT: Rgb = [110, 110, 122];
const PACK: Rgb = [170, 172, 186];
pub(super) const GOLD: Rgb = [214, 152, 36];
const GLINT: Rgb = [255, 240, 200];
const SHADES: Rgb = [14, 14, 18];
pub(super) const CABINET: Rgb = [86, 94, 130];
const TEAL: Rgb = [38, 128, 124];
const DROP: Rgb = [236, 200, 60];
const CEILING: Rgb = [22, 66, 74];
const CHECK_DARK: Rgb = [34, 34, 40];
const CHECK_LIGHT: Rgb = [214, 214, 222];
const PORCELAIN: Rgb = [240, 242, 246];
/// Powder blue, as an 80s bathroom's: a white toilet would vanish behind his suit. And a black seat.
pub(super) const SEAT: Rgb = [26, 26, 30];
const BLUE_PORCELAIN: Rgb = [140, 196, 236];

const TAG: &str = "I WANT MY PTV";
/// The tagline on the card, as MTV's 2003 IDs ended on their words: a bold serif with bracketed serifs (a Clarendon), for which
/// Windows has Georgia's bold.
static TAG_FACE: crate::feed::fonts::Cast = crate::feed::fonts::Cast { role: "PTV's tagline", cuts: &[crate::feed::fonts::Cut::new("Georgia", 700, crate::feed::fonts::NORMAL)], track: 0.02 };
const BUG: [&str; 6] = ["XXX.......", "X.X.......", "XXX.X.....", "X..XXX.X.X", "X...X..X.X", "X...XX..X."];

/// Every bump.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Tumble,
    Liftoff,
    Flush,
    Pieces,
    Skins,
    Squash,
    Stencil,
    Showroom,
    Spacewalk,
    Throne,
    Orbit,
    Rain,
    Vertigo,
    Roll,
    Kaiju,
    Movers,
    Funnel,
    Spray,
}

impl Kind {
    pub const ALL: [Kind; 18] = [
        Kind::Tumble,
        Kind::Liftoff,
        Kind::Flush,
        Kind::Pieces,
        Kind::Skins,
        Kind::Squash,
        Kind::Stencil,
        Kind::Showroom,
        Kind::Spacewalk,
        Kind::Throne,
        Kind::Orbit,
        Kind::Rain,
        Kind::Vertigo,
        Kind::Roll,
        Kind::Kaiju,
        Kind::Movers,
        Kind::Funnel,
        Kind::Spray,
    ];
    pub const IDENTS: [Kind; 11] = [Kind::Tumble, Kind::Liftoff, Kind::Flush, Kind::Pieces, Kind::Skins, Kind::Squash, Kind::Stencil, Kind::Rain, Kind::Vertigo, Kind::Roll, Kind::Kaiju];
    pub const HOMAGES: [Kind; 7] = [Kind::Showroom, Kind::Spacewalk, Kind::Throne, Kind::Orbit, Kind::Movers, Kind::Funnel, Kind::Spray];
    /// The homages on a toilet, for a flush.
    pub const TOILETS: [Kind; 3] = [Kind::Throne, Kind::Orbit, Kind::Funnel];

    /// Its name: `ident-tumble`, `homage-orbit`.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Tumble => "ident-tumble",
            Kind::Liftoff => "ident-liftoff",
            Kind::Flush => "ident-flush",
            Kind::Pieces => "ident-pieces",
            Kind::Skins => "ident-skins",
            Kind::Squash => "ident-squash",
            Kind::Stencil => "ident-stencil",
            Kind::Showroom => "homage-showroom",
            Kind::Spacewalk => "homage-spacewalk",
            Kind::Throne => "homage-throne",
            Kind::Orbit => "homage-orbit",
            Kind::Rain => "ident-rain",
            Kind::Vertigo => "ident-vertigo",
            Kind::Roll => "ident-roll",
            Kind::Kaiju => "ident-kaiju",
            Kind::Movers => "homage-movers",
            Kind::Funnel => "homage-funnel",
            Kind::Spray => "homage-spray",
        }
    }

    /// By its name, or the end of it: `tumble`, `ident-tumble`.
    pub fn from_name(name: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|k| k.name() == name || k.name().split_once('-').is_some_and(|(_, short)| short == name))
    }

    /// How many frames it has, at 15 a second.
    pub fn frames(self) -> usize {
        match self {
            Kind::Tumble | Kind::Flush | Kind::Pieces | Kind::Rain | Kind::Vertigo => 69,
            Kind::Liftoff => 78,
            Kind::Skins | Kind::Roll => 72,
            Kind::Squash | Kind::Stencil | Kind::Kaiju => 75,
            Kind::Showroom | Kind::Spacewalk | Kind::Throne | Kind::Orbit | Kind::Movers | Kind::Funnel | Kind::Spray => 150,
        }
    }

    pub fn is_homage(self) -> bool {
        Kind::HOMAGES.contains(&self)
    }

    /// Which it is, counting from 0: for asking for it by number.
    pub fn index(self) -> usize {
        Kind::ALL.iter().position(|k| *k == self).unwrap_or(0)
    }
}

/// The screen: how many times the mock's size it is, its size, the size drawn (twice), and how many pixels a dot of the letters is:
/// of what's composed on the picture (`dot`), of PTV's graphics package (`t`: the bug, the bands, YOU ARE WATCHING, the credits),
/// and of the captions over it (`said`). On a set they're all a dot of its letters; on the feed, the package and the captions are
/// at its own sizes (fine.rs).
pub(crate) struct Sc {
    pub(crate) s: f32,
    pub(crate) w: usize,
    pub(crate) h: usize,
    pub(crate) rw: usize,
    pub(crate) rh: usize,
    pub(crate) dot: i64,
    pub(crate) t: i64,
    pub(crate) said: i64,
}

impl Sc {
    pub(crate) fn new(w: usize, h: usize) -> Sc {
        let s = (w as f32 / 64.0).min(h as f32 / 48.0).max(0.05);
        let dot = ((s + 1e-4).floor() as i64).max(1);
        Sc { s, w, h, rw: w * 2, rh: h * 2, dot, t: super::fine::package(h, dot), said: super::fine::said(h, dot) }
    }

    pub(crate) fn cam(&self, eye: V3, target: V3, fov: f32) -> Cam {
        Cam::new(eye, target, fov, self.rw, self.rh)
    }

    pub(crate) fn frame(&self, bg: impl pms_draw::solid::Background) -> Frame {
        Frame::new(self.rw, self.rh, bg)
    }
}

// --- The P ------------------------------------------------------------------------------------------------------------------------
// In the logo's units (its SVG's pixels), as four boxes: its stem, its top, the right of its bowl, the bottom of its bowl. In
// object units with the whole logo (P and tv) centred.
const U: f32 = 580.0;

fn lx(x: f32) -> f32 {
    (x - 120.0) / U - 0.675
}

fn ly(y: f32) -> f32 {
    (640.0 - y) / U - 0.5
}

pub(super) const P_BOXES: [[f32; 4]; 4] = [[120.0, 60.0, 330.0, 640.0], [330.0, 60.0, 640.0, 166.0], [496.0, 166.0, 640.0, 410.0], [330.0, 304.0, 496.0, 410.0]];

pub(super) fn p_front(c: &Ctx, _: [i32; 2], _u: f32, _v: f32, o: V3) -> Rgb {
    let surface = c.fill + 0.035 * (o[0] * 15.0 + c.t * 11.0).sin();
    if o[1] < surface - 0.03 {
        PEE
    } else if o[1] < surface {
        PEE_DARK
    } else {
        EMPTY
    }
}

/// The P: each of its boxes' fronts, backs and sides, outlined.
fn p_mesh(front: Mat, back: Mat, side: Mat) -> Mesh {
    let mut out = Vec::new();
    for [x0, y0, x1, y1] in P_BOXES {
        out.extend(cube([lx(x0), ly(y1), -0.11], [lx(x1), ly(y0), 0.11], move |s| Some(match s {
            Side::Front => front,
            Side::Back => back,
            _ => side,
        }), true));
    }
    out
}

/// Filling up as it's told (`Ctx::fill`).
static P_MESH: LazyLock<Mesh> = LazyLock::new(|| p_mesh(textured(p_front).unlit(), color(PEE), color(SIDE)));
/// Full.
pub(super) static P_FULL: LazyLock<Mesh> = LazyLock::new(|| p_mesh(color(PEE).unlit(), color(PEE), color(SIDE)));

/// The tv's three strokes, as points along them.
static TV_POINTS: LazyLock<Vec<Vec<V3>>> = LazyLock::new(|| {
    type Curve = ([f32; 2], [f32; 2], [f32; 2]);
    let paths: [(&[f32; 2], &[Curve]); 3] = [
        (&[562.0, 318.0], &[([556.0, 420.0], [548.0, 560.0], [566.0, 636.0]), ([574.0, 668.0], [604.0, 670.0], [634.0, 648.0])]),
        (&[424.0, 474.0], &[([494.0, 452.0], [576.0, 432.0], [664.0, 418.0])]),
        (&[664.0, 498.0], &[([690.0, 556.0], [704.0, 612.0], [722.0, 652.0]), ([764.0, 556.0], [824.0, 430.0], [902.0, 318.0])]),
    ];
    paths
        .iter()
        .map(|(start, curves)| {
            let (mut p, mut pts) = (**start, vec![**start]);
            for (c1, c2, p3) in curves.iter() {
                for i in 1..=20 {
                    let t = i as f32 / 20.0;
                    let s = 1.0 - t;
                    pts.push(std::array::from_fn(|k| s * s * s * p[k] + 3.0 * s * s * t * c1[k] + 3.0 * s * t * t * c2[k] + t * t * t * p3[k]));
                }
                p = *p3;
            }
            pts.iter().map(|q| [lx(q[0]), ly(q[1]), -0.12]).collect()
        })
        .collect()
});

/// How the tv's written: its color, its outline (if it has one), how fat, and how much it wobbles.
#[derive(Clone, Copy)]
pub(super) struct Pen {
    pub col: Rgb,
    pub ink: Option<Rgb>,
    pub fat: f32,
    pub wobble: f32,
}

pub(super) const SIGNED: Pen = Pen { col: RED, ink: Some(INK), fat: 1.0, wobble: 0.0 };

/// The tv, written on as far as `frac` of the way: each stroke in turn, its outline under it.
#[allow(clippy::too_many_arguments)]
pub(super) fn scrawl(fr: &mut Frame, cam: &Cam, sc: &Sc, c: &Ctx, frac: f32, scale: V3, to: V3, pen: Pen) {
    let total: usize = TV_POINTS.iter().map(Vec::len).sum();
    let mut left = (total as f32 * frac) as i64;
    let mut shown: Vec<&[V3]> = Vec::new();
    for p in TV_POINTS.iter() {
        shown.push(&p[..left.clamp(0, p.len() as i64) as usize]);
        left -= p.len() as i64;
    }
    let layers: Vec<(Rgb, f32)> = match pen.ink {
        Some(ink) => vec![(ink, 1.6 * sc.s), (pen.col, 0.0)],
        None => vec![(pen.col, 0.0)],
    };
    // On the feed, three discs between each two of the set's, so that its edge is a line and not a string of beads at that size.
    let between = if super::fine::fine() { 3 } else { 1 };
    for (col, extra) in layers {
        for stroke in &shown {
            let mut last: Option<(f32, f32, f32)> = None;
            for (n, p) in stroke.iter().enumerate() {
                let [x, y, z] = cam.screen(add([p[0] * scale[0], p[1] * scale[1], p[2]], to));
                if z <= 0.05 {
                    last = None;
                    continue;
                }
                let r = (27.0 / U) / z * cam.big_f * pen.fat * (1.0 + pen.wobble * (n as f32 * 1.7 + c.t * 9.0).sin());
                if let Some((lx, ly, lr)) = last {
                    for k in 1..between {
                        let f = k as f32 / between as f32;
                        fr.disc(lx + (x - lx) * f, ly + (y - ly) * f, lr + (r - lr) * f + extra, col);
                    }
                }
                fr.disc(x, y, r + extra, col);
                last = Some((x, y, r));
            }
        }
    }
}

/// The P as it comes to rest, seen straight on.
pub(super) fn rest_cam(sc: &Sc) -> Cam {
    sc.cam([0.0, 0.0, -2.05], [0.0, -0.02, 0.0], 45.0)
}

/// A drop of pee from the P's foot, `d` seconds after it left.
pub(super) fn drop_from_foot(fr: &mut Frame, cam: &Cam, sc: &Sc, d: f32, scale: V3, to: V3) {
    let [x, y, _] = cam.screen(add([lx(225.0) * scale[0], ly(640.0) * scale[1], -0.11], to));
    let (s, y) = (sc.s, y + 6.0 * sc.s + 140.0 * sc.s * d * d);
    fr.disc(x, y - 3.0 * s, 2.2 * s, INK);
    fr.disc(x, y, 3.6 * s, INK);
    fr.disc(x, y - 3.0 * s, 1.2 * s, PEE);
    fr.disc(x, y, 2.6 * s, PEE);
}

// --- Backgrounds ------------------------------------------------------------------------------------------------------------------
// Each a `Paint`: what the processor paints a pixel at a time (`Paint::at`), and what the graphics card paints itself on the feed
// (gpu.rs; gpu/paint.hlsl's `backdrop`), the same.

/// A background the graphics card can paint too.
#[derive(Clone, Copy)]
pub(crate) enum Paint {
    /// All one color.
    Flat(Rgb),
    /// From `top` down to `bottom`, over `rh` rows.
    Gradient { rh: usize, top: Rgb, bottom: Rgb },
    /// Rays of two colors round the middle of a picture `rw` by `rh`, `rays` of them, turned `spin`.
    Sunburst { rw: usize, rh: usize, c1: Rgb, c2: Rgb, spin: f32, rays: f32 },
    /// Space through `cam`: stars fixed in their directions, and Earth, if it's in this sky (earth.rs's: the real one, as it is
    /// this minute); `fine`, as the feed draws it (`FineSky`); without its stars where `stars` says not (the main program's, whose
    /// stars are the real ones, drawn over it: moon.rs's).
    Sky { cam: Cam, earth: Option<super::earth::Globe>, fine: bool, stars: bool },
    /// A striped sunset over a neon grid rolling toward us, `t` along.
    Synthwave { rw: usize, rh: usize, t: f32, fine: bool },
    /// Looking down into a toilet bowl, its water swirling, `s` the screen's scale.
    Bowl { rw: usize, rh: usize, s: f32, spin: f32, calm: f32 },
    /// From `c1` out to `c2`, round (`ox`, `oy`) of a picture `rw` by `rh` (its width and height 1), its reach stretched `ax`
    /// across and `ay` down, `k` of it: a spotlight, a crystal ball's haze.
    Radial { rw: usize, rh: usize, c1: Rgb, c2: Rgb, ox: f32, oy: f32, ax: f32, ay: f32, k: f32 },
    /// A stage's glow (metal.rs's), from `c1` at its middle, high on the picture, to `c2`.
    Glow { rw: usize, rh: usize, c1: Rgb, c2: Rgb },
    /// From `c1` in the top left to `c2`, 0.6 of the way at the far corner.
    Haze { rw: usize, rh: usize, c1: Rgb, c2: Rgb },
    /// Sal's tartan all over (ads.rs's `plaid`), at the screen's scale `s`.
    Plaid { s: f32 },
    /// Rays of `c1` out from (`cx`, `cy`), `reach` long, on `c2`: the elixir held up.
    Rays { cx: f32, cy: f32, reach: f32, c1: Rgb, c2: Rgb },
}

impl pms_draw::solid::Background for Paint {
    fn fill(&self, rw: usize, rh: usize, out: &mut Vec<Rgb>) {
        self.fill_open(rw, rh, &[], out);
    }

    fn painter(&self) -> Option<Box<dyn Painter>> {
        Some(Box::new(*self))
    }
}

impl Painter for Paint {
    fn on_card(&self) -> (Backdrop, bool) {
        // Earth in its sky is drawn from the maps (earth.rs).
        (super::gpu::backdrop(*self), matches!(self, Paint::Sky { earth: Some(_), .. }))
    }

    /// What's worked out once a picture, once. Where something's in front, a set's sky is left black.
    fn fill_open(&self, rw: usize, rh: usize, z: &[f32], out: &mut Vec<Rgb>) {
        use pms_draw::solid::Background;
        match *self {
            Paint::Flat(c) => (move |_: usize, _: usize| -> Rgb { c }).fill(rw, rh, out),
            Paint::Gradient { rh: n, top, bottom } => {
                let rows: Vec<Rgb> = (0..n).map(|y| mix(top, bottom, y as f32 / (n.max(2) - 1) as f32)).collect();
                (move |_: usize, y: usize| -> Rgb { rows[y] }).fill(rw, rh, out);
            }
            Paint::Sunburst { rw: w, rh: h, c1, c2, spin, rays } => {
                let (cx, cy) = (w as f32 / 2.0, h as f32 / 2.0);
                (move |x: usize, y: usize| -> Rgb {
                    let a = (y as f32 - cy).atan2(x as f32 - cx) + spin;
                    if ((a / (2.0 * PI)) * rays + 100.0) as i64 % 2 != 0 { c1 } else { c2 }
                })
                .fill(rw, rh, out);
            }
            Paint::Sky { cam, earth, fine: true, stars } => {
                // On the processor, a pixel of the feed's for each two by two of the frame's, as the frame's halved to the feed's size:
                // a quarter of the work, where the graphics card's twin draws it whenever there's one.
                let sky = FineSky::new(&cam);
                let mut earth = earth.map(|g| g.drawing(sky.px, 2.0, false));
                let (hw, hh) = (rw.div_ceil(2), rh.div_ceil(2));
                let mut half: Vec<Rgb> = Vec::with_capacity(hw * hh);
                for y in 0..hh {
                    for x in 0..hw {
                        let d = sky.ray((2 * x) as f32 + 1.0, (2 * y) as f32 + 1.0);
                        // The stars, where Earth isn't in front of them.
                        let (keep, add) = earth.as_mut().map_or((1.0, [0.0; 3]), |e| e.through(d));
                        let c = if keep <= 0.0 {
                            [0.0; 3]
                        } else if stars {
                            sky.stars(d).map(|v| v * keep)
                        } else {
                            SPACE_BG.map(|v| f32::from(v) * keep)
                        };
                        // To the nearest whole number, as the graphics card's own picture keeps each of its looks.
                        half.push(std::array::from_fn(|i| (c[i] + add[i] + 0.5).clamp(0.0, 255.0).floor() as u8));
                    }
                }
                out.extend((0..rh).flat_map(|y| (0..rw).map(move |x| (x, y))).map(|(x, y)| half[(y / 2) * hw + x / 2]));
            }
            Paint::Sky { cam, earth, fine: false, stars } => {
                // Earth, a look for each two by two of the frame's pixels, which are halved to one of the screen's: what of the
                // sky behind it still shows there, and what Earth adds. (Where it's only a handful of a set's pixels across, as
                // in the main program's sky, it's told in a set's own colors: earth.rs's `Drawing::small`.)
                let (_, r, u, f, big_f) = cam.basis();
                let (cw, ch) = cam.size();
                let (hw, hh) = (rw.div_ceil(2), rh.div_ceil(2));
                let mut looks: Vec<(f32, [f32; 3])> = Vec::new();
                if let Some(globe) = earth {
                    let mut earth = globe.drawing(1.0 / big_f, 2.0, true);
                    looks.resize(hw * hh, (1.0, [0.0; 3]));
                    // Most of most skies has no Earth in it, and is told so eight looks by eight at a time: none of them can
                    // meet it where the look through their middle is further from it than they are from that one (half the
                    // eight by eight's diagonal, and as an angle no more than a quarter turn's worth of that, in any picture
                    // big enough to be one).
                    const BLOCK: usize = 8;
                    let apart = std::f32::consts::SQRT_2 * BLOCK as f32 / big_f;
                    let wide = earth.wider(if apart < 1.0 { std::f32::consts::FRAC_PI_2 * apart } else { PI });
                    for by in (0..hh).step_by(BLOCK) {
                        for bx in (0..hw).step_by(BLOCK) {
                            let (across, up) = (((2 * bx + BLOCK) as f32 - cw / 2.0) / big_f, (ch / 2.0 - (2 * by + BLOCK) as f32) / big_f);
                            if earth.misses(add(add(f, mul(r, across)), mul(u, up)), wide) {
                                continue;
                            }
                            for y in by..(by + BLOCK).min(hh) {
                                for x in bx..(bx + BLOCK).min(hw) {
                                    let (across, up) = (((2 * x) as f32 + 1.0 - cw / 2.0) / big_f, (ch / 2.0 - (2 * y) as f32 - 1.0) / big_f);
                                    looks[y * hw + x] = earth.toward(add(add(f, mul(r, across)), mul(u, up)));
                                }
                            }
                        }
                    }
                }
                let px = 1.0 / big_f;
                (move |x: usize, y: usize| -> Rgb {
                    if z.get(y * rw + x).is_some_and(|z| *z < f32::MAX) {
                        return [0; 3];
                    }
                    let (keep, over) = looks.get((y / 2) * hw + x / 2).copied().unwrap_or((1.0, [0.0; 3]));
                    if keep <= 0.0 {
                        return over.map(|v| (v + 0.5).clamp(0.0, 255.0) as u8);
                    }
                    let d = cam.ray(x, y);
                    let n = noise(&[(d[0] * 70.0 + 300.0) as i64, (d[1] * 70.0 + 300.0) as i64, (d[2] * 70.0 + 300.0) as i64]);
                    let n = if stars && set_star(d, px, n > 252) { n } else { 0 };
                    let sky = if n > 252 {
                        [230, 230, 245]
                    } else if n > 249 {
                        [110, 112, 140]
                    } else {
                        SPACE_BG
                    };
                    if keep >= 1.0 { sky } else { std::array::from_fn(|i| (f32::from(sky[i]) * keep + over[i] + 0.5).clamp(0.0, 255.0) as u8) }
                })
                .fill(rw, rh, out);
            }
            Paint::Synthwave { rw: w, rh: h, t, fine: true } => {
                // On the processor, the grid a pixel of the feed's for each two by two of the frame's, as for the sky (`FineSky`),
                // each averaging it over all four; the sunset over it, which costs little, a pixel at a time.
                let (w, h) = (w as f32, h as f32);
                let (hw, ground) = (rw.div_ceil(2), (h * 0.58).ceil() as usize);
                let half: Vec<Rgb> = (ground / 2..rh.div_ceil(2)).flat_map(|y| (0..hw).map(move |x| (x, y))).map(|(x, y)| fine_synthwave(w, h, t, (2 * x) as f32 + 0.5, (2 * y) as f32 + 0.5, 2.0)).collect();
                out.extend((0..rh).flat_map(|y| (0..rw).map(move |x| (x, y))).map(|(x, y)| if y < ground + 2 { fine_synthwave(w, h, t, x as f32, y as f32, 1.0) } else { half[(y / 2 - ground / 2) * hw + x / 2] }));
            }
            Paint::Synthwave { rw: w, rh: h, t, fine: false } => {
                let (w, h) = (w as f32, h as f32);
                let (hz, sun_r) = (h * 0.58, h * 0.3);
                (move |x: usize, y: usize| -> Rgb {
                    let (fx, fy) = (x as f32, y as f32);
                    if fy < hz {
                        let (dx, dy) = (fx + 0.5 - w / 2.0, fy + 0.5 - hz);
                        if dx * dx + dy * dy < sun_r * sun_r {
                            let band = (hz - fy) / sun_r;
                            if band < 0.55 && (fy / (h * 0.035)) as i64 % 2 == 0 {
                                return [40, 10, 70];
                            }
                            return mix([255, 70, 150], [255, 220, 60], band);
                        }
                        return mix([70, 10, 110], [20, 4, 40], 1.0 - fy / hz);
                    }
                    let depth = (h * 0.6) / (fy - hz + 1.0);
                    let gz = (depth + t * 3.0).rem_euclid(1.0);
                    let gx = ((fx + 0.5 - w / 2.0) / w * depth * 1.8).rem_euclid(1.0);
                    let line = 0.06 * depth.min(3.0);
                    if gz < 0.08 * depth.powf(0.3) || gx < line || gx > 1.0 - line { [255, 60, 200] } else { [24, 6, 44] }
                })
                .fill(rw, rh, out);
            }
            Paint::Bowl { rw: w, rh: h, s, spin, calm } => {
                let (w, h, tile) = (w as f32, h as f32, 12.0 * s);
                (move |x: usize, y: usize| -> Rgb {
                    let (fx, fy) = (x as f32, y as f32);
                    let (dx, dy) = ((fx + 0.5 - w / 2.0) / (w * 0.47), (fy + 0.5 - h / 2.0) / (h * 0.47));
                    let r = dx.hypot(dy);
                    if r > 1.0 {
                        return if ((fx / tile) as i64 + (fy / tile) as i64) % 2 != 0 { [196, 218, 230] } else { [168, 192, 208] };
                    }
                    if r > 0.9 {
                        return PORCELAIN;
                    }
                    if r > 0.84 {
                        return [196, 198, 208];
                    }
                    let swirl = (dy.atan2(dx) * 3.0 + r * 10.0 * (1.0 - calm) - spin).sin();
                    if r < 0.1 * (1.0 - calm) {
                        return [150, 110, 10];
                    }
                    if swirl > 0.6 { PEE_DARK } else { PEE }
                })
                .fill(rw, rh, out);
            }
            Paint::Radial { rw: w, rh: h, c1, c2, ox, oy, ax, ay, k } => {
                let (w, h) = (w as f32, h as f32);
                (move |x: usize, y: usize| -> Rgb { mix(c1, c2, ((x as f32 / w - ox) * ax).hypot((y as f32 / h - oy) * ay) * k) }).fill(rw, rh, out);
            }
            Paint::Glow { rw: w, rh: h, c1, c2 } => {
                let (cx, cy, r) = (w as f32 / 2.0, h as f32 * 0.32, h as f32 * 0.75);
                (move |x: usize, y: usize| -> Rgb { mix(c1, c2, (x as f32 - cx).hypot((y as f32 - cy) * 1.2) / r) }).fill(rw, rh, out);
            }
            Paint::Haze { rw: w, rh: h, c1, c2 } => {
                let (w, h) = (w as f32, h as f32);
                (move |x: usize, y: usize| -> Rgb { mix(c1, c2, (y as f32 / h + x as f32 / w) * 0.6) }).fill(rw, rh, out);
            }
            Paint::Plaid { s } => {
                let (k, c) = (s * 2.0 * 40.0, Ctx::default());
                (move |x: usize, y: usize| -> Rgb { super::ads::plaid(&c, [0, 0], 0.0, 0.0, [x as f32 / k, y as f32 / k, 0.0]) }).fill(rw, rh, out);
            }
            Paint::Rays { cx, cy, reach, c1, c2 } => {
                (move |x: usize, y: usize| -> Rgb {
                    let (dx, dy) = (x as f32 - cx, y as f32 - cy);
                    if (dy.atan2(dx) * 6.0).sin() > 0.3 && dx.hypot(dy) < reach { c1 } else { c2 }
                })
                .fill(rw, rh, out);
            }
        }
    }
}

pub(crate) fn sunburst(sc: &Sc, c1: Rgb, c2: Rgb, spin: f32, rays: f32) -> Paint {
    Paint::Sunburst { rw: sc.rw, rh: sc.rh, c1, c2, spin, rays }
}

pub(crate) fn solid(c: Rgb) -> Paint {
    Paint::Flat(c)
}

pub(crate) fn gradient(sc: &Sc, top: Rgb, bottom: Rgb) -> Paint {
    Paint::Gradient { rh: sc.rh, top, bottom }
}

/// A striped sunset over a neon grid rolling toward us.
pub(super) fn synthwave(sc: &Sc, t: f32) -> Paint {
    Paint::Synthwave { rw: sc.rw, rh: sc.rh, t, fine: super::fine::fine() }
}

/// How much of the span from `a` to `b` is in a stripe, the stripes from each whole number to `duty` past it: averaged over the span,
/// as a pixel covers it.
fn striped(a: f32, b: f32, duty: f32) -> f32 {
    let base = a.floor();
    let (a, b) = (a - base, b - base);
    let upto = |x: f32| x.floor() * duty + (x - x.floor()).min(duty);
    if b - a < 1e-6 { f32::from(u8::from(a - a.floor() < duty)) } else { ((upto(b) - upto(a)) / (b - a)).clamp(0.0, 1.0) }
}

/// The synthwave sunset as the feed draws it, for its size, at (`fx`, `fy`) over `k` pixels each way: the sun's edge smooth, and the
/// grid each pixel's share of its lines (`striped`), so that toward the horizon, where they're finer than a pixel, they melt into a
/// glow rather than a crawl. The graphics card paints the same a pixel at a time (gpu/paint.hlsl's `fine_synthwave_at`).
fn fine_synthwave(w: f32, h: f32, t: f32, fx: f32, fy: f32, k: f32) -> Rgb {
    let (hz, sun_r) = (h * 0.58, h * 0.3);
    if fy < hz {
        let sky = mixf([70.0, 10.0, 110.0], [20.0, 4.0, 40.0], 1.0 - fy / hz);
        let (dx, dy) = (fx + 0.5 - w / 2.0, fy + 0.5 - hz);
        let inside = (sun_r - dx.hypot(dy) + 0.5).clamp(0.0, 1.0);
        let band = (hz - fy) / sun_r;
        let sun = if band < 0.55 && (fy / (h * 0.035)) as i64 % 2 == 0 { [40.0, 10.0, 70.0] } else { mixf([255.0, 70.0, 150.0], [255.0, 220.0, 60.0], band.clamp(0.0, 1.0)) };
        return mixf(sky, sun, inside).map(|v| v.clamp(0.0, 255.0).floor() as u8);
    }
    let depth = (h * 0.6) / (fy - hz + 1.0);
    // How far a pixel spans down the grid's depth, and across it.
    let (down, across) = (k * depth * depth / (h * 0.6), k * depth * 1.8 / w);
    let z = depth + t * 3.0;
    let along = striped(z - down / 2.0, z + down / 2.0, (0.08 * depth.powf(0.3)).min(1.0));
    let line = (0.06 * depth.min(3.0)).min(0.5);
    // The rails run to the middle of the horizon: a pixel spans as much of them as it's wide, and as they move under it a pixel down.
    let off = (fx + 0.5 - w / 2.0) / w * 1.8;
    let (x, span) = (off * depth + line, across + (off * down).abs());
    let rails = striped(x - span / 2.0, x + span / 2.0, 2.0 * line);
    let k = 1.0 - (1.0 - along) * (1.0 - rails);
    mixf([24.0, 6.0, 44.0], [255.0, 60.0, 200.0], k).map(|v| v.clamp(0.0, 255.0).floor() as u8)
}

/// Space: stars fixed in their directions, and Earth, if it's in this sky: which way its middle is, and `erad` its angle from
/// there to its limb (so how near it is). The real Earth (earth.rs), turned to where the station is over it this minute, north
/// toward the scene's up, lit by where the Sun is. On the feed, drawn for its size (`FineSky`).
pub(super) fn sky(cam: &Cam, earth: Option<V3>, erad: f32) -> Paint {
    Paint::Sky { cam: *cam, earth: earth.map(|e| super::earth::Globe::seen(&super::earth::face(), e, erad)), fine: super::fine::fine(), stars: true }
}

/// How many cells a face of the sky's cube is cut into across, for its stars on the feed (a degree and a half each, a star at most
/// in each); and the noise over which a cell has one, and a bright one.
const STAR_CELLS: f32 = 60.0;
const STAR_SOME: i64 = 238;
const STAR_BRIGHT: i64 = 250;

/// Whether a star of the sets' sky (a cell of 1/70 across, of the ways a camera looks) shows along `d`, in a picture whose pixel
/// is `px` of the sky across: wherever the cell is, where a cell's three pixels across or less (as the sets and the bumps draw
/// it), but only within a pixel of the cell's middle where pixels are finer, as on a picture of a wide camera's (or a narrow one's
/// at a big size): there a cell is many pixels across, and would draw as a flake of the sky's grid. `bright`, a pixel and a half,
/// for a little glint. The graphics card does the same (gpu/paint.hlsl's `sky_at`).
fn set_star(d: V3, px: f32, bright: bool) -> bool {
    let near = 70.0 * px * if bright { 1.5 } else { 1.0 };
    if near >= 0.34 {
        return true;
    }
    // From the cell's middle to where the look meets it, in cells, across the look (how far along it doesn't matter).
    let g = d.map(|v| {
        let c = v * 70.0 + 300.0;
        c - c.floor() - 0.5
    });
    let off = sub(g, mul(d, dot(g, d)));
    dot(off, off) < near * near
}

fn mixf(a: [f32; 3], b: [f32; 3], k: f32) -> [f32; 3] {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k)
}

/// Space through a camera as the feed draws it, for its size rather than the set's: stars as soft points of light, each at its own
/// place in its cell of the sky (a cube's faces cut into `STAR_CELLS`) and as bright as its own. What's the same for every pixel
/// worked out once. Earth goes over them (earth.rs). The graphics card paints the same (gpu/paint.hlsl's `fine_sky_at`).
struct FineSky {
    r: V3,
    u: V3,
    f: V3,
    big_f: f32,
    half: (f32, f32),
    /// How much of the sky a pixel is, across.
    px: f32,
}

impl FineSky {
    fn new(cam: &Cam) -> FineSky {
        let (_, r, u, f, big_f) = cam.basis();
        let (cw, ch) = cam.size();
        FineSky { r, u, f, big_f, half: (cw / 2.0, ch / 2.0), px: 1.0 / big_f }
    }

    /// Which way a point of the picture looks, (`x`, `y`) from its top left corner, in pixels.
    fn ray(&self, x: f32, y: f32) -> V3 {
        norm(add(add(self.f, mul(self.r, (x - self.half.0) / self.big_f)), mul(self.u, (self.half.1 - y) / self.big_f)))
    }

    /// The stars along `d`, on the black of space.
    fn stars(&self, d: V3) -> [f32; 3] {
        let px = self.px;
        let mut c = [4.0f32, 6.0, 16.0];
        // The star in this pixel's cell, if it has one: its face of the cube, and where on it.
        let (ax, ay, az) = (d[0].abs(), d[1].abs(), d[2].abs());
        let (face, u, v) = if ax >= ay && ax >= az {
            (i64::from(d[0] <= 0.0), d[1] / ax, d[2] / ax)
        } else if ay >= az {
            (2 + i64::from(d[1] <= 0.0), d[0] / ay, d[2] / ay)
        } else {
            (4 + i64::from(d[2] <= 0.0), d[0] / az, d[1] / az)
        };
        let (cu, cv) = (((u + 1.0) * 0.5 * STAR_CELLS).floor().min(STAR_CELLS - 1.0), ((v + 1.0) * 0.5 * STAR_CELLS).floor().min(STAR_CELLS - 1.0));
        let (iu, iv) = (cu as i64, cv as i64);
        let n = noise(&[face, iu, iv, 61]);
        if n > STAR_SOME {
            // Its place in the middle three fifths of the cell, so that all of its light is in it.
            let at = |k: i64| noise(&[face, iu, iv, k]) as f32 / 255.0;
            let (su, sv) = ((cu + 0.2 + 0.6 * at(62)) / STAR_CELLS * 2.0 - 1.0, (cv + 0.2 + 0.6 * at(63)) / STAR_CELLS * 2.0 - 1.0);
            let out = if face % 2 == 0 { 1.0 } else { -1.0 };
            let s = norm(match face / 2 {
                0 => [out, su, sv],
                1 => [su, out, sv],
                _ => [su, sv, out],
            });
            let bright = n > STAR_BRIGHT;
            let r = (if bright { 2.6 } else { 1.8 } * px).min(0.15 / STAR_CELLS);
            let gap = sub(d, s);
            let k = (-dot(gap, gap) / (r * r)).exp() * if bright { 1.0 } else { 0.65 } * (0.65 + 0.35 * at(64));
            c = mixf(c, if bright { [236.0, 238.0, 252.0] } else { [176.0, 182.0, 214.0] }, k);
        }
        c
    }
}

/// Looking down into a toilet bowl, its water swirling (`calm`, 0 to 1, as it settles).
fn bowl(sc: &Sc, spin: f32, calm: f32) -> Paint {
    Paint::Bowl { rw: sc.rw, rh: sc.rh, s: sc.s, spin, calm }
}

// --- Letters, the bug -------------------------------------------------------------------------------------------------------------
/// What's shown: the picture, halved, at the screen's size.
pub(crate) struct Rows {
    pub(crate) px: Vec<Rgb>,
    pub(crate) w: i64,
    pub(crate) h: i64,
}

thread_local! {
    /// How much of a picture PTV's graphics keep to, in percent of its width and height, centred: none on the sets, whose
    /// pictures are seen whole; title safe on the feed's (crate::feed's safe.rs), while it draws (`graphics_within`).
    static GRAPHICS: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
}

/// `draw`, with PTV's graphics kept to the middle `percent` of whatever's drawn, as a broadcast keeps them to its title safe
/// area: the bug, the bands, the captions and the credits; what's behind them still goes to the edges.
pub(crate) fn graphics_within<T>(percent: usize, draw: impl FnOnce() -> T) -> T {
    let was = GRAPHICS.replace(Some(percent));
    let out = draw();
    GRAPHICS.set(was);
    out
}

/// Where PTV's graphics go on a picture `w` by `h`: left, top, right and bottom. All of it, but on the feed (`graphics_within`).
pub(crate) fn graphics(w: i64, h: i64) -> (i64, i64, i64, i64) {
    match GRAPHICS.get() {
        Some(percent) => {
            let r = crate::feed::safe::inset(w.max(0) as usize, h.max(0) as usize, percent);
            (r.x as i64, r.y as i64, r.right() as i64, r.bottom() as i64)
        }
        None => (0, 0, w, h),
    }
}

/// The same box, as look.rs's painting takes it (left, top, width, height), if there's one.
pub(crate) fn graphics_box(w: usize, h: usize) -> Option<(usize, usize, usize, usize)> {
    GRAPHICS.get().map(|percent| {
        let r = crate::feed::safe::inset(w, h, percent);
        (r.x, r.y, r.w, r.h)
    })
}

impl Rows {
    pub(crate) fn set(&mut self, x: i64, y: i64, c: Rgb) {
        if x >= 0 && y >= 0 && x < self.w && y < self.h {
            self.px[(y * self.w + x) as usize] = c;
        }
    }

    pub(crate) fn get(&self, x: i64, y: i64) -> Rgb {
        self.px[(y.clamp(0, self.h - 1) * self.w + x.clamp(0, self.w - 1)) as usize]
    }

    /// `text`, `d` pixels a dot, with an edge round it, across the middle unless `x` says where.
    pub(crate) fn text(&mut self, text: &str, y: i64, col: Rgb, d: i64, x: Option<i64>, ink: Option<Rgb>) {
        // On the feed, smooth (fine.rs); a line across the middle no wider than where the graphics go, its letters smaller if need be.
        if super::fine::fine() {
            let (left, _, right, _) = graphics(self.w, self.h);
            let d = if x.is_none() { super::fine::fitted(text, d, right - left) } else { d };
            let x = x.unwrap_or((self.w - super::fine::width(text, d)) / 2);
            return super::fine::text(self, text, (x, y), d, col, ink, super::fine::WHOLE);
        }
        let x = x.unwrap_or((self.w - (text.chars().count() as i64 * 4 - 1) * d) / 2);
        let put = |rows: &mut Rows, ox: i64, oy: i64, c: Rgb| {
            for (i, ch) in text.chars().enumerate() {
                for (ry, bits) in crate::tv::glyph(ch).iter().enumerate() {
                    for rx in 0..3 {
                        if bits & (4 >> rx) == 0 {
                            continue;
                        }
                        for sy in 0..d {
                            for sx in 0..d {
                                rows.set(x + ox + (i as i64 * 4 + rx) * d + sx, y + oy + ry as i64 * d + sy, c);
                            }
                        }
                    }
                }
            }
        };
        if let Some(ink) = ink {
            for (ox, oy) in [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, 1), (-1, 1), (1, -1)] {
                put(self, ox * d, oy * d, ink);
            }
        }
        put(self, 0, 0, col);
    }

    /// PTV's bug, in the bottom left: white, seen through, with a shadow.
    pub(crate) fn bug(&mut self, d: i64) {
        // On the card, PTV's logo itself, in the bottom right (badge.rs).
        if super::fine::own_sizes() {
            return super::badge::on_rows(self, d);
        }
        let (left, _, _, foot) = graphics(self.w, self.h);
        let (ox, oy) = (left + 2 * d, foot - 8 * d);
        let cells: Vec<(i64, i64)> = BUG.iter().enumerate().flat_map(|(y, r)| r.bytes().enumerate().filter(|(_, b)| *b == b'X').map(move |(x, _)| (x as i64, y as i64))).collect();
        // On the feed, its blocks glass, rounded and smooth, their shadow soft, as the main program's bug is drawn there (glow.rs).
        if super::fine::fine() {
            let blocks: Vec<super::fine::Block> = cells.iter().map(|&(x, y)| (x, y, WHITE, 0.78)).collect();
            return super::fine::glass_blocks(self, (ox, oy), d, &blocks, Some((0.5, 0.55)), 0.32);
        }
        for (x, y) in &cells {
            if !cells.contains(&(x + 1, y + 1)) {
                for sy in 0..d {
                    for sx in 0..d {
                        let (px, py) = (ox + (x + 1) * d + sx, oy + (y + 1) * d + sy);
                        if px < self.w && py < self.h {
                            let c = self.get(px, py);
                            self.set(px, py, shade(c, 0.45));
                        }
                    }
                }
            }
        }
        for (x, y) in &cells {
            for sy in 0..d {
                for sx in 0..d {
                    let (px, py) = (ox + x * d + sx, oy + y * d + sy);
                    let c = self.get(px, py);
                    self.set(px, py, c.map(|v| (f32::from(v) * 0.22 + 255.0 * 0.78) as u8));
                }
            }
        }
    }
}

impl super::fine::Surface for Rows {
    fn size(&self) -> (i64, i64) {
        (self.w, self.h)
    }

    fn get(&self, x: i64, y: i64) -> Rgb {
        Rows::get(self, x, y)
    }

    fn put(&mut self, x: i64, y: i64, c: Rgb) {
        self.set(x, y, c);
    }
}

pub(crate) fn halved(fr: &Frame, sc: &Sc) -> Rows {
    Rows { px: fr.halved(sc.w, sc.h), w: sc.w as i64, h: sc.h as i64 }
}

/// A homage's last touches: the tagline, once it's time, and the bug.
pub(super) fn finish(fr: &Frame, sc: &Sc, t: f32, tag_from: f32) -> Rows {
    let mut rows = halved(fr, sc);
    if t >= tag_from {
        let top = graphics(rows.w, rows.h).1;
        super::fine::set_in(&TAG_FACE, || rows.text(TAG, top + 3 * sc.dot, WHITE, sc.dot, None, Some(INK)));
    }
    rows.bug(sc.t);
    rows
}

// --- The idents -------------------------------------------------------------------------------------------------------------------
fn tumble(sc: &Sc, f: usize) -> Rows {
    let t = f as f32 / FPS as f32;
    let cam = rest_cam(sc);
    let mut fr = if (1.2..1.27).contains(&t) {
        sc.frame(solid(WHITE))
    } else if t < 2.6 {
        sc.frame(sunburst(sc, [255, 70, 170], [140, 40, 210], t * 1.6, 14.0))
    } else {
        sc.frame(sunburst(sc, [40, 200, 220], [30, 110, 210], -t * 1.6, 14.0))
    };
    let (to, rot, scale) = if t < 1.2 {
        let s = 1.0 - (1.0 - t / 1.2).powi(3);
        ([0.0, 0.0, 7.0 * (1.0 - s)], [(1.0 - s) * 1.3, (1.0 - s) * 4.0 * PI, (1.0 - s) * 0.6], [1.0; 3])
    } else {
        let d = t - 1.2;
        let sy = 1.0 - 0.32 * (-d * 6.0).exp() * (d * 22.0).cos();
        ([0.0, -(1.0 - sy) * 0.5, 0.0], [0.0; 3], [1.0 / sy.sqrt(), sy, 1.0])
    };
    let c = Ctx { t, f: f as i64, fill: if t < 2.6 { -0.7 } else { (-0.55 + (t - 2.6) * 1.1).min(0.6) }, ..Ctx::default() };
    fr.draw(&place(&P_MESH, scale, rot, to), &cam, 0.7, &c);
    fr.outline(sc.s);
    if t >= 1.7 {
        scrawl(&mut fr, &cam, sc, &c, ((t - 1.7) / 1.0).min(1.0), scale, to, SIGNED);
    }
    if t >= 3.7 {
        drop_from_foot(&mut fr, &cam, sc, t - 3.7, scale, to);
    }
    halved(&fr, sc)
}

pub(super) fn pad_top(_: &Ctx, _: [i32; 2], _u: f32, _v: f32, o: V3) -> Rgb {
    if o[0].abs() > 0.78 || o[2].abs() > 0.33 {
        return if ((o[0] + o[2]) * 9.0).floor() as i64 % 2 != 0 { [235, 190, 30] } else { [30, 30, 34] };
    }
    [140, 140, 150]
}

static PAD: LazyLock<Mesh> = LazyLock::new(|| cube([-0.95, -0.66, -0.45], [0.95, -0.5, 0.45], one(Side::Top, textured(pad_top), color([120, 120, 130])), false));

/// 3, 2, 1: the P lifts off its pad, gone; it skywrites its tv; it falls back on its pad, and the smoke turns red.
fn liftoff(sc: &Sc, f: usize) -> Rows {
    let t = f as f32 / FPS as f32;
    let c = Ctx { t, f: f as i64, ..Ctx::default() };
    let landed = 3.8 + 0.32f32.sqrt();
    let (mut y, mut scale) = (Some(0.0), [1.0; 3]);
    if (1.5..2.7).contains(&t) {
        y = Some(3.0 * (t - 1.5).powi(2));
    } else if (2.7..3.8).contains(&t) {
        y = None;
    } else if t >= 3.8 {
        let d = t - 3.8;
        let fall = (3.2 - 10.0 * d * d).max(0.0);
        if fall == 0.0 {
            let e = d - 0.32f32.sqrt();
            let sy = 1.0 - 0.3 * (-e * 6.0).exp() * (e * 22.0).cos();
            scale = [1.0 / sy.sqrt(), sy, 1.0];
        }
        y = Some(fall);
    }
    let follow = if t < 2.7 { y.unwrap_or(0.0).min(1.4) } else { 0.0 };
    let cam = sc.cam([0.0, follow * 0.6, -2.3], [0.0, -0.05 + follow * 0.8, 0.0], 45.0);
    let mut fr = if (landed..landed + 0.07).contains(&t) { Frame::new(sc.rw, sc.rh, solid(WHITE)) } else { Frame::new(sc.rw, sc.rh, gradient(sc, [40, 80, 190], [170, 210, 245])) };
    fr.draw(&PAD, &cam, 0.6, &c);
    if let Some(y) = y {
        let to = [0.0, y - (1.0 - scale[1]) * 0.5, 0.0];
        fr.draw(&place(&P_FULL, scale, [0.0; 3], to), &cam, 0.7, &c);
        fr.outline(sc.s);
        if (1.3..2.7).contains(&t) {
            for i in 0..7 {
                let fl = noise(&[i, f as i64]) as f32 / 255.0;
                let p = [lx(380.0) + (i as f32 - 3.0) * 0.09, y - 0.55 - fl * 0.25 - (i % 3) as f32 * 0.06, -0.05];
                fr.blob(&cam, p, 0.06 + fl * 0.05, if fl > 0.5 { [255, 230, 90] } else { [255, 120, 30] });
            }
        }
    }
    // The smoke thins before it comes back down.
    let clear = 1.0 - ease((t - 3.4) / 0.9);
    for i in 0..12 {
        let born = 0.9 + i as f32 * 0.13;
        if born <= t && clear > 0.0 {
            let age = t - born;
            let p = [(noise(&[i, 1]) as f32 / 255.0 - 0.5) * 2.4 * age.min(1.0), -0.55 + age * 0.18, (noise(&[i, 2]) as f32 / 255.0 - 0.5) * 0.6];
            fr.blob(&cam, p, (0.07 + 0.11 * age.min(1.0)) * clear, shade([210, 210, 218], 1.0 - 0.1 * (i % 3) as f32));
        }
    }
    if t >= 2.7 {
        let red = t >= 4.6;
        let pen = if red { SIGNED } else { Pen { col: [236, 236, 242], ink: None, fat: 1.5, wobble: 0.25 } };
        scrawl(&mut fr, &cam, sc, &c, ((t - 2.7) / 0.9).min(1.0), [1.0; 3], [0.0; 3], pen);
    }
    let mut rows = halved(&fr, sc);
    if t < 1.5 {
        let n = ["3", "2", "1"][((t / 0.5) as usize).min(2)];
        let (_, top, right, _) = graphics(rows.w, rows.h);
        rows.text(n, top + 3 * sc.dot, WHITE, sc.dot * 3, Some(right - 14 * sc.dot), Some(INK));
    }
    rows
}

/// Round the bowl and down the drain it goes; up it comes again in a splash.
fn flush(sc: &Sc, f: usize) -> Rows {
    let t = f as f32 / FPS as f32;
    let c = Ctx { t, f: f as i64, ..Ctx::default() };
    let cam = rest_cam(sc);
    let spin = if t < 2.2 { 6.0 * t * t } else { 6.0 * 2.2 * 2.2 + (t - 2.2) * 2.0 };
    let mut fr = sc.frame(bowl(sc, spin, if t < 2.4 { 0.0 } else { ((t - 2.4) / 1.2).min(1.0) }));
    let s = sc.s;
    if t < 1.7 {
        let k = t / 1.7;
        let (r, a) = (0.7 * (1.0 - k), t * 9.0);
        let size = (1.0 - k.powf(1.4)).max(0.0);
        if size > 0.03 {
            fr.draw(&place(&P_FULL, [size; 3], [0.0, 0.0, t * t * 7.0], [r * a.cos(), r * a.sin() * 0.7, 0.0]), &cam, 0.7, &c);
            fr.outline(s);
        }
    } else if t >= 2.2 {
        let k = (t - 2.2) / 0.5;
        let size = if k > 1.0 {
            1.0 + 0.15 * (-(k - 1.0) * 3.0).exp() * ((k - 1.0) * 9.0).cos()
        } else if k >= 1.0 {
            1.0
        } else {
            1.18 * ease(k)
        };
        fr.draw(&place(&P_FULL, [size; 3], [0.0; 3], [0.0; 3]), &cam, 0.7, &c);
        fr.outline(s);
        if t < 3.4 {
            let d = t - 2.2;
            for i in 0..18 {
                let a = noise(&[i, 3]) as f32 / 255.0 * 2.0 * PI;
                let v = 60.0 + noise(&[i, 4]) as f32 / 2.0;
                let (x, y) = (sc.rw as f32 / 2.0 + a.cos() * v * d * s, sc.rh as f32 / 2.0 + (a.sin() * v * d - 30.0 * d + 90.0 * d * d) * s);
                fr.disc(x, y, ((3.0 - d * 2.2) * s).max(0.5), if i % 3 == 0 { PEE_DARK } else { PEE });
            }
        }
        if t >= 2.8 {
            scrawl(&mut fr, &cam, sc, &c, ((t - 2.8) / 0.9).min(1.0), [1.0; 3], [0.0; 3], SIGNED);
        }
    } else {
        // A gulp of bubbles.
        for i in 0..5 {
            let d = t - 1.7 - i as f32 * 0.09;
            if d > 0.0 {
                fr.disc(sc.rw as f32 / 2.0 + (i as f32 - 2.0) * 4.0 * s, sc.rh as f32 / 2.0 - d * 30.0 * s, (1.2 + (i % 2) as f32) * s, WHITE);
            }
        }
    }
    halved(&fr, sc)
}

/// The P, as blocks: twelve across, fifteen down.
const VOX: [&str; 15] =
    ["XXXXXXXXXXXX", "XXXXXXXXXXXX", "XXXXXXXXXXXX", "XXXXX...XXXX", "XXXXX...XXXX", "XXXXX...XXXX", "XXXXXXXXXXXX", "XXXXXXXXXXXX", "XXXXXXXXXXX.", "XXXXX.......", "XXXXX.......", "XXXXX.......", "XXXXX.......", "XXXXX.......", "XXXXX......."];

static CELLS: LazyLock<Vec<(usize, usize)>> = LazyLock::new(|| VOX.iter().enumerate().flat_map(|(y, r)| r.bytes().enumerate().filter(|(_, b)| *b == b'X').map(move |(x, _)| (x, y))).collect());

fn block_w() -> f32 {
    (lx(640.0) - lx(120.0)) / 12.0
}

const BLOCK_H: f32 = 1.0 / 15.0;

static BLOCK: LazyLock<Mesh> = LazyLock::new(|| cube([-block_w() / 2.0, -BLOCK_H / 2.0, -0.1], [block_w() / 2.0, BLOCK_H / 2.0, 0.1], one(Side::Front, color(PEE).unlit(), color(SIDE)), false));

/// In from everywhere, a block at a time, over a neon grid: the P builds itself, flashes solid, and is signed.
fn pieces(sc: &Sc, f: usize) -> Rows {
    let t = f as f32 / FPS as f32;
    let c = Ctx { t, f: f as i64, ..Ctx::default() };
    let cam = rest_cam(sc);
    let mut fr = if (2.3..2.37).contains(&t) { sc.frame(solid(WHITE)) } else { sc.frame(synthwave(sc, t)) };
    if t < 2.3 {
        let yaw = (1.0 - ease(t / 2.3)) * 1.4;
        let mut mesh = Vec::with_capacity(CELLS.len() * 6);
        let n = |i: usize, k: i64| noise(&[i as i64, k]) as f32;
        for (i, (cx, cy)) in CELLS.iter().enumerate() {
            let target = [lx(120.0) + (*cx as f32 + 0.5) * block_w(), 0.5 - (*cy as f32 + 0.5) * BLOCK_H, 0.0];
            let d = norm([(n(i, 1) - 128.0) / 128.0, (n(i, 2) - 128.0) / 128.0, (n(i, 3) - 160.0) / 128.0]);
            let start = add(target, mul(d, 3.5));
            let p = ease((t - 0.1 - n(i, 4) / 255.0 * 1.1) / 0.9);
            let spin = [(n(i, 5) - 128.0) / 20.0, (n(i, 6) - 128.0) / 20.0, (n(i, 7) - 128.0) / 20.0];
            mesh.extend(place(&BLOCK, [1.0; 3], mul(spin, 1.0 - p), lerp(start, target, p)));
        }
        fr.draw(&place(&mesh, [1.0; 3], [0.0, yaw, 0.0], [0.0; 3]), &cam, 0.7, &c);
    } else {
        let d = t - 2.3;
        let s = 1.0 + 0.12 * (-d * 5.0).exp() * (d * 20.0).cos();
        fr.draw(&place(&P_FULL, [s; 3], [0.0; 3], [0.0; 3]), &cam, 0.7, &c);
        fr.outline(sc.s);
        if t >= 2.6 {
            scrawl(&mut fr, &cam, sc, &c, ((t - 2.6) / 0.9).min(1.0), [s; 3], [0.0; 3], SIGNED);
        }
    }
    halved(&fr, sc)
}

pub(super) fn zebra(_: &Ctx, _: [i32; 2], _u: f32, _v: f32, o: V3) -> Rgb {
    if (o[0] * 30.0 + (o[1] * 9.0).sin() * 2.4).sin() > 0.15 { [18, 18, 18] } else { [245, 245, 245] }
}

pub(super) fn checks(_: &Ctx, _: [i32; 2], _u: f32, _v: f32, o: V3) -> Rgb {
    if ((o[0] * 11.0).floor() as i64 + (o[1] * 11.0).floor() as i64) % 2 != 0 { [255, 40, 180] } else { [40, 230, 240] }
}

pub(super) fn rainbow(c: &Ctx, _: [i32; 2], _u: f32, _v: f32, o: V3) -> Rgb {
    hue(o[1] * 1.2 + o[0] * 0.4 + c.t * 0.9)
}

pub(super) fn tv_static(c: &Ctx, _: [i32; 2], _u: f32, _v: f32, o: V3) -> Rgb {
    let g = noise(&[(o[0] * 40.0 + 99.0) as i64, (o[1] * 40.0 + 99.0) as i64, c.f]) as u8;
    [g, g, g]
}

pub(super) fn leopard(_: &Ctx, _: [i32; 2], _u: f32, _v: f32, o: V3) -> Rgb {
    let (gx, gy) = ((o[0] / 0.13).floor(), (o[1] / 0.13).floor());
    let cx = (gx + 0.3 + noise(&[gx as i64, gy as i64, 1]) as f32 / 255.0 * 0.4) * 0.13;
    let cy = (gy + 0.3 + noise(&[gx as i64, gy as i64, 2]) as f32 / 255.0 * 0.4) * 0.13;
    let d = (o[0] - cx).hypot(o[1] - cy);
    if d > 0.026 && d < 0.042 {
        [70, 36, 12]
    } else if d <= 0.026 {
        [170, 100, 30]
    } else {
        [236, 176, 76]
    }
}

pub(super) fn polka(_: &Ctx, _: [i32; 2], _u: f32, _v: f32, o: V3) -> Rgb {
    let gy = (o[1] / 0.11).floor() as i64;
    let off = if gy % 2 != 0 { 0.055 } else { 0.0 };
    let d = ((o[0] - off).rem_euclid(0.11) - 0.055).hypot(o[1].rem_euclid(0.11) - 0.055);
    if d < 0.03 { WHITE } else { [220, 30, 50] }
}

/// Drops on teal, as the showroom's wallpaper: across `a`, up `b`, each `size` apart.
fn droplets(a: f32, b: f32, size: f32) -> Rgb {
    let (tz, ty) = (a / size, b / size);
    let row = ty.floor() as i64;
    let (fu, fv) = ((tz + if row % 2 != 0 { 0.5 } else { 0.0 }).rem_euclid(1.0), ty.rem_euclid(1.0));
    let (dx, dy) = (fu - 0.5, fv - 0.36);
    if dx * dx + dy * dy < 0.016 || ((0.36..0.64).contains(&fv) && dx.abs() < 0.127 * (0.64 - fv) / 0.28) { DROP } else { TEAL }
}

pub(super) fn drops(_: &Ctx, _: [i32; 2], _u: f32, _v: f32, o: V3) -> Rgb {
    droplets(o[0], o[1], 0.16)
}

/// A skin, the background that clashes with it, and its sides' color.
pub(super) const SKINS: [(pms_draw::solid::Tex, Rgb, Rgb); 7] = [
    (zebra, [255, 60, 160], [60, 60, 60]),
    (leopard, [40, 170, 90], [150, 80, 20]),
    (checks, [255, 230, 40], [120, 30, 170]),
    (tv_static, [220, 40, 40], [90, 90, 90]),
    (rainbow, [20, 20, 30], [240, 240, 240]),
    (polka, [40, 200, 230], [150, 20, 30]),
    (drops, [255, 140, 30], [20, 90, 90]),
];

/// A new skin every four frames, as MTV's logo always had one: zebra, leopard, checks, static, rainbow, polka dots, the
/// wallpaper; then ours, and the tv.
fn skins(sc: &Sc, f: usize) -> Rows {
    const EVERY: usize = 4;
    let t = f as f32 / FPS as f32;
    let c = Ctx { t, f: f as i64, ..Ctx::default() };
    let cam = rest_cam(sc);
    let (mesh, pulse, rot, mut fr) = if t < 3.2 {
        let (tex, bgc, side) = SKINS[(f / EVERY) % SKINS.len()];
        let mesh = p_mesh(textured(tex).unlit(), textured(tex).unlit(), color(side));
        let pulse = 1.0 + 0.14 * (-((f % EVERY) as f32) * 1.2).exp();
        let rot = [0.15 * (t * 3.1).sin(), 0.6 * (t * 2.4).sin(), 0.08 * (t * 4.7).sin()];
        let fr = if !(f / EVERY).is_multiple_of(2) { sc.frame(solid(bgc)) } else { sc.frame(sunburst(sc, bgc, shade(bgc, 0.7), t * 2.0, 10.0)) };
        (mesh, pulse, rot, fr)
    } else {
        let k = ease((t - 3.2) / 0.4);
        (P_FULL.clone(), 1.0, [0.15 * (t * 3.1).sin() * (1.0 - k), 0.6 * (t * 2.4).sin() * (1.0 - k), 0.0], sc.frame(sunburst(sc, [40, 200, 220], [30, 110, 210], -t * 1.6, 14.0)))
    };
    fr.draw(&place(&mesh, [pulse; 3], rot, [0.0; 3]), &cam, 0.75, &c);
    fr.outline(sc.s);
    if t >= 3.4 {
        scrawl(&mut fr, &cam, sc, &c, ((t - 3.4) / 0.8).min(1.0), [1.0; 3], [0.0; 3], SIGNED);
    }
    halved(&fr, sc)
}

pub(super) fn moon_top(c: &Ctx, _: [i32; 2], _u: f32, _v: f32, o: V3) -> Rgb {
    if let Some((cx, r)) = c.shadow
        && ((o[0] - cx) / (r * 1.6)).powi(2) + (o[2] / r).powi(2) < 1.0
    {
        return [60, 60, 68];
    }
    let (gx, gz) = ((o[0] / 0.5).floor(), (o[2] / 0.5).floor());
    let n = noise(&[gx as i64, gz as i64, 9]);
    let d = (o[0] - (gx + 0.5) * 0.5).hypot(o[2] - (gz + 0.5) * 0.5);
    if n > 200 && d < 0.16 {
        return if d < 0.12 { [96, 96, 106] } else { [160, 160, 170] };
    }
    if n & 1 != 0 { [128, 128, 138] } else { [136, 136, 146] }
}

pub(super) static MOON: LazyLock<Mesh> = LazyLock::new(|| cube([-9.0, -1.2, -5.0], [9.0, -1.0, 14.0], only(Side::Top, textured(moon_top)), false));

/// After MTV's 1982 "Construction Worker", where the logo flattens a man: the P falls out of the sky on the astronaut, who ends up
/// squashed under its bowl, flailing, as it's signed.
fn squash(sc: &Sc, f: usize) -> Rows {
    const LAND: f32 = 1.4;
    let t = f as f32 / FPS as f32;
    let earth = norm([-0.38, 0.22, 0.9]);
    let shake = if t >= LAND { 0.05 * (-(t - LAND) * 7.0).exp() * (t * 80.0).sin() } else { 0.0 };
    let cam = sc.cam([0.5, shake, -4.4], [0.05, -0.15 + shake, 0.0], 45.0);
    let mut fr = if (LAND..LAND + 0.07).contains(&t) { sc.frame(solid(WHITE)) } else { sc.frame(sky(&cam, Some(earth), 0.2)) };
    let y = if (0.5..LAND).contains(&t) {
        Some(8.0 * (1.0 - ((t - 0.5) / (LAND - 0.5)).powi(2)))
    } else if t >= LAND {
        Some(0.0)
    } else {
        None
    };
    let shadow = y.filter(|y| *y > 0.0).map(|y| (lx(380.0) * 2.0, 0.35 + 0.5 * (1.0 - y / 8.0)));
    let c = Ctx { t, f: f as i64, shadow, ..Ctx::default() };
    let guy = if t < LAND {
        let look = if t < 0.6 { 0.0 } else { 0.45 };
        let arms = if t < 0.9 { [(0.1, 0.1), (0.1, 0.1)] } else { [(2.9, 0.5 + 0.3 * (t * 30.0).sin()), (2.9, 0.5 - 0.3 * (t * 30.0).sin())] };
        astronaut([0.0, -1.0, 0.0], &Pose { arms, prop: Prop::None, nod: look, ..Pose::default() })
    } else {
        let d = t - LAND;
        let sy = 0.42 + 0.06 * (-d * 5.0).exp() * (d * 30.0).cos();
        let flail = (t * 22.0).sin();
        let pose = Pose { arms: [(1.4, 1.3 + 0.3 * flail), (1.4, 1.3 - 0.3 * flail)], prop: Prop::None, legs: Some([(0.3 * flail, 0.0), (-0.3 * flail, 0.0)]), ..Pose::default() };
        place(&astronaut([0.0; 3], &pose), [1.15, sy, 1.15], [0.0; 3], [0.0, -1.0, 0.0])
    };
    let mut scene = MOON.clone();
    scene.extend(guy);
    fr.draw(&scene, &cam, 0.6, &c);
    if let Some(y) = y {
        fr.draw(&place(&P_FULL, [2.0; 3], [0.0; 3], [0.0, y, 0.0]), &cam, 0.7, &c);
        fr.outline(sc.s);
    }
    if t >= LAND {
        let d = t - LAND;
        for i in 0..14 {
            let a = noise(&[i, 11]) as f32 / 255.0 * PI * 2.0;
            let r = (0.6 + noise(&[i, 12]) as f32 / 255.0) * (d * 2.5).min(1.0) * 1.6;
            fr.blob(&cam, [lx(380.0) * 2.0 + a.cos() * r * 1.4, -0.95 + d * 0.2, a.sin() * r * 0.6], 0.16 * (1.0 - d / 1.6).max(0.0), [190, 190, 198]);
        }
    }
    if t >= 2.2 {
        scrawl(&mut fr, &cam, sc, &c, ((t - 2.2) / 0.9).min(1.0), [2.0; 3], [0.0; 3], SIGNED);
    }
    halved(&fr, sc)
}

fn in_p(x: f32, y: f32) -> bool {
    P_BOXES.iter().any(|[x0, y0, x1, y1]| lx(*x0) <= x && x <= lx(*x1) && ly(*y1) <= y && y <= ly(*y0))
}

pub(super) fn tank_wall(c: &Ctx, _: [i32; 2], _u: f32, _v: f32, o: V3) -> Rgb {
    let (x, y) = (o[0], o[1]);
    if in_p(x, y) && (noise(&[(x * 80.0) as i64 + 500, (y * 80.0) as i64 + 500]) as f32) < c.spray * 256.0 {
        return PEE;
    }
    if c.drips > 0.0 && y < ly(640.0) && lx(120.0) <= x && x <= lx(330.0) {
        let col = ((x - lx(120.0)) * 30.0) as i64;
        if noise(&[col, 7]) > 140 && ((x - lx(120.0)) * 30.0).rem_euclid(1.0) < 0.55 && y > ly(640.0) - (noise(&[col, 8]) as f32 / 255.0 * 0.35 + 0.05) * c.drips {
            return PEE;
        }
    }
    if y.abs() > 0.82 {
        return [196, 198, 208];
    }
    // Rivets, near enough.
    if (x.abs() * 10.0).rem_euclid(1.0) < 0.06 && y.abs() > 0.7 {
        return [150, 152, 160];
    }
    [230, 232, 238]
}

static TANK_WALL: LazyLock<Mesh> = LazyLock::new(|| cube([-1.5, -1.05, -0.2], [1.5, 1.05, 0.4], one(Side::Front, textured(tank_wall).unlit(), color([200, 202, 210])), false));
pub(super) static CAN: LazyLock<Mesh> = LazyLock::new(|| {
    let mut can = cube([-0.07, -0.17, -0.07], [0.07, 0.17, 0.07], all(color([176, 178, 188])), false);
    can.extend(cube([-0.045, 0.17, -0.045], [0.045, 0.25, 0.045], all(color(RED)), false));
    can
});

/// After MTV's 1983 "Suburbia", its logo sprayed through a stencil onto houses (and a cow): PTV sprayed onto the station's urine
/// tank, back and forth, then the tv in red; and the paint runs.
fn stencil(sc: &Sc, f: usize) -> Rows {
    let t = f as f32 / FPS as f32;
    let c = Ctx { t, f: f as i64, spray: clamp01((t - 0.3) / 1.7), drips: ease((t - 3.4) / 1.0), ..Ctx::default() };
    let cam = sc.cam([0.3 - 0.06 * t, 0.05, -2.35], [0.0; 3], 45.0);
    let mut fr = sc.frame(gradient(sc, [24, 28, 44], [60, 66, 90]));
    fr.draw(&TANK_WALL, &cam, 0.6, &c);
    let pts: Vec<V3> = TV_POINTS.iter().flatten().copied().collect();
    let (mut can, mut spot, mut mist) = (None, None, PEE);
    if (0.3..2.0).contains(&t) {
        let k = (t - 0.3) / 1.7;
        let row = k * 5.0;
        let along = if (row as i64) % 2 == 0 { row.fract() } else { 1.0 - row.fract() };
        let s = [lx(120.0) + (lx(640.0) - lx(120.0)) * along, 0.42 - row / 5.0 * 0.9, -0.21];
        (can, spot) = (Some(add(s, [0.12, 0.05, -0.45])), Some(s));
    } else if (2.2..3.2).contains(&t) {
        let p = pts[(((t - 2.2) / 0.9 * pts.len() as f32) as usize).min(pts.len() - 1)];
        let s = [p[0], p[1], -0.21];
        (can, spot, mist) = (Some(add(s, [0.12, 0.05, -0.45])), Some(s), RED);
    } else if (2.0..2.2).contains(&t) || (3.2..3.8).contains(&t) {
        let d = t - if t < 2.2 { 2.0 } else { 3.2 };
        can = Some([0.6 + d * 3.0, 0.1, -0.66]);
    }
    if let Some(can) = can {
        fr.draw(&place(&CAN, [1.0; 3], [-0.5, 0.3, 0.0], can), &cam, 0.6, &c);
        if let Some(spot) = spot
            && f % 3 != 2
        {
            for i in 0..5 {
                fr.blob(&cam, lerp(add(can, [0.0, -0.1, 0.05]), spot, (i as f32 + 1.0) / 6.0), 0.02 + 0.012 * i as f32, mist);
            }
        }
    }
    if t >= 2.2 {
        scrawl(&mut fr, &cam, sc, &c, ((t - 2.2) / 0.9).min(1.0), [1.0; 3], [0.0; 3], Pen { col: RED, ink: None, fat: 1.0, wobble: 0.18 });
    }
    halved(&fr, sc)
}

// --- The homages: the cast, the sets ----------------------------------------------------------------------------------------------
/// A little P, for the TVs once they've turned to PTV.
pub(super) const P_SMALL: [&str; 7] = ["XXXX.", "XX.XX", "XX.XX", "XXXX.", "XX...", "XX...", "XX..."];

/// A TV's screen, at `param` (its column and row in the wall): static, until the wave of PTV gets to its column.
pub(super) fn tv_screen(c: &Ctx, param: [i32; 2], u: f32, v: f32, _o: V3) -> Rgb {
    let [col, row] = param;
    if !(0.1..=0.9).contains(&u) || !(0.12..=0.88).contains(&v) {
        return CABINET;
    }
    let (su, sv) = ((u - 0.1) / 0.8, (v - 0.12) / 0.76);
    if c.t >= c.wave + col as f32 * 0.07 {
        let (gx, gy) = ((su * 9.0) as i64 - 2, ((1.0 - sv) * 9.0) as i64 - 1);
        if (0..7).contains(&gy) && (0..5).contains(&gx) && P_SMALL[gy as usize].as_bytes()[gx as usize] == b'X' {
            return PEE;
        }
        return NAVY;
    }
    let g = 40 + noise(&[(su * 10.0) as i64, (sv * 8.0) as i64, c.f, i64::from(col * 7 + row * 13)]) * 3 / 4;
    let g = g as u8;
    [g, g, g.saturating_add(12)]
}

/// The same on the feed (`fine_twin`), for its size: the static's grain four times as fine and a screen's glow toward its middle;
/// and the P the logo's own (`P_BOXES`), yellow on navy, inked, the tube a little brighter at its middle. The graphics card draws
/// the same (gpu/bumps.hlsl's `bumps_tv_screen_fine`).
pub(super) fn tv_screen_fine(c: &Ctx, param: [i32; 2], u: f32, v: f32, _o: V3) -> Rgb {
    let [col, row] = param;
    if !(0.1..=0.9).contains(&u) || !(0.12..=0.88).contains(&v) {
        return CABINET;
    }
    let (su, sv) = ((u - 0.1) / 0.8, (v - 0.12) / 0.76);
    let glow = 1.0 - 0.35 * ((su - 0.5) * 2.0).powi(2) - 0.35 * ((sv - 0.5) * 2.0).powi(2);
    if c.t >= c.wave + col as f32 * 0.07 {
        // The logo's units across the middle five ninths and down seven: its foot at the bottom, as the set's little P stands.
        let (x, y) = (120.0 + (su - 2.0 / 9.0) / (5.0 / 9.0) * 520.0, 60.0 + ((1.0 - sv) - 1.0 / 9.0) / (7.0 / 9.0) * 580.0);
        let out = P_BOXES.iter().map(|b| (b[0] - x).max(x - b[2]).max(b[1] - y).max(y - b[3])).fold(f32::MAX, f32::min);
        let k = glow.clamp(0.0, 1.0);
        return if out <= 0.0 {
            shade(PEE, 0.8 + 0.2 * k)
        } else if out <= 22.0 {
            [12, 14, 30]
        } else {
            shade(NAVY, 0.75 + 0.45 * k)
        };
    }
    let g = 40.0 + noise(&[(su * 40.0) as i64, (sv * 32.0) as i64, c.f, i64::from(col * 7 + row * 13)]) as f32 * 0.75;
    let g = (g * (0.7 + 0.3 * glow)).min(255.0) as u8;
    [g, g, g.saturating_add(12)]
}

/// A texture's twin drawn for the feed's size, if it has one (solid.rs draws with it while the feed draws, fine.rs's `drawing`).
pub(crate) fn fine_twin(tex: pms_draw::solid::Tex) -> pms_draw::solid::Tex {
    if std::ptr::fn_addr_eq(tex, tv_screen as pms_draw::solid::Tex) {
        tv_screen_fine
    } else if std::ptr::fn_addr_eq(tex, super::skate::container as pms_draw::solid::Tex) {
        super::skate::container_fine
    } else if std::ptr::fn_addr_eq(tex, super::skate::city_facade as pms_draw::solid::Tex) {
        super::skate::city_facade_fine
    } else {
        tex
    }
}

pub(super) fn screen_mat(col: i32, row: i32) -> Mat {
    textured(tv_screen).unlit().with([col, row])
}

pub(super) fn wallpaper(_: &Ctx, _: [i32; 2], _u: f32, _v: f32, o: V3) -> Rgb {
    droplets(o[2], o[1], 0.42)
}

pub(super) fn checker(_: &Ctx, _: [i32; 2], _u: f32, _v: f32, o: V3) -> Rgb {
    if ((o[0] / 0.45).floor() as i64 + (o[2] / 0.45).floor() as i64) % 2 != 0 { CHECK_DARK } else { CHECK_LIGHT }
}

/// The showroom: a checked floor, wallpaper, and a wall of TVs down the aisle.
pub(super) static ROOM: LazyLock<Mesh> = LazyLock::new(|| {
    let mut room = cube([-1.75, -0.1, -4.0], [1.45, 0.0, 10.0], only(Side::Top, textured(checker)), false);
    room.extend(cube([-1.75, 2.7, -4.0], [1.45, 2.8, 10.0], only(Side::Bottom, color(CEILING)), false));
    room.extend(cube([1.35, 0.0, -4.0], [1.45, 2.7, 10.0], only(Side::Left, textured(wallpaper)), false));
    room.extend(cube([-1.75, 0.0, -4.0], [-1.65, 2.7, 10.0], only(Side::Right, color(TEAL)), false));
    for ci in 0..16 {
        for ri in 0..5 {
            let (z0, y0) = (-2.4 + ci as f32 * 0.6, 0.05 + ri as f32 * 0.47);
            room.extend(cube([-1.65, y0, z0], [-1.15, y0 + 0.44, z0 + 0.57], one(Side::Right, screen_mat(ci, ri), color(CABINET)), false));
        }
    }
    room
});

/// TVs adrift in orbit, facing us.
pub(super) static SPACE_TVS: LazyLock<Mesh> = LazyLock::new(|| {
    let mut tvs = Vec::new();
    for ci in 0..4 {
        for ri in 0..3 {
            let (x0, y0) = (0.6 + ci as f32 * 0.62, -0.7 + ri as f32 * 0.48);
            tvs.extend(cube([x0, y0, 3.2], [x0 + 0.57, y0 + 0.44, 3.7], one(Side::Front, screen_mat(ci, ri), color(CABINET)), false));
        }
    }
    tvs
});

pub(super) fn solar_panel(_: &Ctx, _: [i32; 2], u: f32, v: f32, _o: V3) -> Rgb {
    if (u * 6.0).rem_euclid(1.0) < 0.07 || (v * 16.0).rem_euclid(1.0) < 0.08 { [190, 160, 70] } else { [30, 44, 116] }
}

/// The station: its truss, eight arrays, its modules and radiators.
pub(super) static STATION: LazyLock<Mesh> = LazyLock::new(|| {
    let mut iss = cube([-3.3, -0.09, -0.09], [3.3, 0.09, 0.09], all(color([180, 182, 190])), false);
    for x in [-3.0f32, -2.4, 2.4, 3.0] {
        for (y0, y1) in [(0.15, 2.2), (-2.2, -0.15)] {
            iss.extend(cube([x - 0.24, y0, -0.015], [x + 0.24, y1, 0.015], move |s| Some(if matches!(s, Side::Front | Side::Back) { textured(solar_panel) } else { color([90, 90, 100]) }), false));
        }
    }
    iss.extend(cube([-0.34, -0.9, -1.9], [0.34, -0.22, 1.5], all(color([226, 226, 230])), false));
    iss.extend(cube([-1.5, -0.86, -0.3], [1.5, -0.26, 0.3], all(color([214, 214, 220])), false));
    for x in [-1.1f32, 1.1] {
        iss.extend(cube([x - 0.4, -0.2, -0.01], [x + 0.4, -0.18, 1.6], all(color([236, 236, 240])), false));
    }
    iss
});

pub(super) fn visor(_: &Ctx, _: [i32; 2], u: f32, v: f32, _o: V3) -> Rgb {
    if 0.14 < u && u < 0.86 && 0.2 < v && v < 0.8 {
        return if 0.6 < u && u < 0.74 && 0.58 < v && v < 0.7 { GLINT } else { GOLD };
    }
    SUIT
}

pub(super) fn chest(_: &Ctx, _: [i32; 2], u: f32, v: f32, _o: V3) -> Rgb {
    if 0.24 < u && u < 0.76 && 0.52 < v && v < 0.8 {
        return if u < 0.5 { [60, 90, 170] } else { [200, 50, 50] };
    }
    // PTV's patch.
    if 0.6 < u && u < 0.82 && 0.2 < v && v < 0.4 {
        return PEE;
    }
    SUIT
}

pub(super) fn tank_face(c: &Ctx, _: [i32; 2], u: f32, v: f32, _o: V3) -> Rgb {
    if 0.34 < u && u < 0.66 && 0.14 < v && v < 0.86 {
        return if v < 0.14 + 0.72 * c.tank { PEE } else { [206, 210, 220] };
    }
    [242, 242, 246]
}

pub(super) fn paper_tex(_: &Ctx, _: [i32; 2], u: f32, v: f32, _o: V3) -> Rgb {
    if v > 0.8 && 0.08 < u && u < 0.92 {
        return if (u * 9.0).rem_euclid(1.0) < 0.8 { [30, 30, 30] } else { [236, 232, 220] };
    }
    // A photo of the tank, on the front page.
    if 0.08 < u && u < 0.42 && 0.36 < v && v < 0.74 {
        return PEE;
    }
    if 0.08 < u && u < 0.92 && 0.1 < v && v < 0.76 && (v * 16.0).rem_euclid(1.0) < 0.45 && !(u < 0.46 && v > 0.34) {
        return [130, 130, 130];
    }
    [236, 232, 220]
}

pub(super) static TANK: LazyLock<Mesh> = LazyLock::new(|| cube([-0.22, -0.17, -0.12], [0.22, 0.17, 0.12], one(Side::Front, textured(tank_face), color([236, 236, 240])), false));
static PAPER: LazyLock<Mesh> = LazyLock::new(|| cube([-0.3, -0.24, -0.012], [0.3, 0.24, 0.012], all(textured(paper_tex)), false));

pub(super) fn seat_top(_: &Ctx, _: [i32; 2], _u: f32, _v: f32, o: V3) -> Rgb {
    if (o[0] / 0.16).powi(2) + ((o[2] + 0.1) / 0.21).powi(2) < 1.0 { PEE } else { SEAT }
}

/// A throne, not a toilet: wider than he is, and its cistern standing up behind him, so it shows round him from the front.
static TOILET: LazyLock<Mesh> = LazyLock::new(|| {
    let blue = all(color(BLUE_PORCELAIN));
    let mut t = cube([-0.16, 0.0, -0.1], [0.16, 0.14, 0.18], &blue, false);
    t.extend(cube([-0.3, 0.14, -0.4], [0.3, 0.4, 0.2], &blue, false));
    t.extend(cube([-0.33, 0.4, -0.43], [0.33, 0.45, 0.2], one(Side::Top, textured(seat_top), color(SEAT)), false));
    t.extend(cube([-0.4, 0.42, 0.2], [0.4, 1.3, 0.38], &blue, false));
    t.extend(cube([-0.43, 1.3, 0.17], [0.43, 1.36, 0.41], &blue, false));
    t.extend(cube([0.28, 1.16, 0.12], [0.4, 1.21, 0.2], all(color([210, 212, 220])), false));
    t
});

/// What's in his hands.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Prop {
    None,
    Tank,
    Paper,
}

/// How the astronaut is: which way he faces, his stride, his head, his arms (each forward and out), what he holds, sitting or
/// not, his sway and lean, his shades (how far above his eyes, or none), turned head over heels or sideways, and his legs (hip
/// and knee), if they're not what walking or standing makes them.
#[derive(Clone, Copy)]
pub(super) struct Pose {
    pub yaw: f32,
    pub walk: Option<f32>,
    pub look: f32,
    pub nod: f32,
    pub arms: [(f32, f32); 2],
    pub prop: Prop,
    pub sit: bool,
    pub sway: f32,
    pub lean: f32,
    pub shades: Option<f32>,
    pub spin: (f32, f32),
    pub legs: Option<[(f32, f32); 2]>,
}

impl Default for Pose {
    fn default() -> Pose {
        Pose { yaw: 0.0, walk: None, look: 0.0, nod: 0.0, arms: [(1.2, 0.0), (1.2, 0.0)], prop: Prop::Tank, sit: false, sway: 0.0, lean: 0.0, shades: None, spin: (0.0, 0.0), legs: None }
    }
}

fn helmet(look: f32, nod: f32, tilt: f32, shades: Option<f32>) -> Mesh {
    let mut h = cube([-0.21, 0.0, -0.21], [0.21, 0.44, 0.21], one(Side::Front, textured(visor), color(SUIT)), false);
    if let Some(s) = shades {
        let black = all(color(SHADES).unlit());
        for (x0, x1) in [(-0.18, -0.02), (0.02, 0.18)] {
            h.extend(cube([x0, 0.22 + s, -0.25], [x1, 0.31 + s, -0.21], &black, false));
        }
        h.extend(cube([-0.02, 0.27 + s, -0.24], [0.02, 0.3 + s, -0.21], &black, false));
    }
    place(&h, [1.0; 3], [nod, look, tilt], [0.0, 1.34, 0.0])
}

fn arm(rot: (f32, f32), side: f32) -> Mesh {
    let mut a = cube([-0.07, -0.44, -0.07], [0.07, 0.0, 0.07], all(color(SUIT)), false);
    a.extend(cube([-0.08, -0.54, -0.08], [0.08, -0.44, 0.08], all(color(BOOT)), false));
    // A stripe on each arm, as a spacewalker's.
    a.extend(cube([-0.075, -0.12, -0.075], [0.075, -0.06, 0.075], all(color(RED)), false));
    place(&a, [1.0; 3], [rot.0, 0.0, rot.1 * side], [0.32 * side, 1.26, 0.0])
}

fn leg(hip: f32, knee: f32, side: f32) -> Mesh {
    let mut shin = cube([-0.085, -0.3, -0.085], [0.085, 0.0, 0.085], all(color(SUIT)), false);
    shin.extend(cube([-0.1, -0.43, -0.17], [0.1, -0.3, 0.1], all(color(BOOT)), false));
    let mut thigh = cube([-0.09, -0.32, -0.09], [0.09, 0.0, 0.09], all(color(SUIT)), false);
    thigh.extend(place(&shin, [1.0; 3], [knee, 0.0, 0.0], [0.0, -0.3, 0.0]));
    place(&thigh, [1.0; 3], [hip, 0.0, 0.0], [0.12 * side, 0.73, 0.0])
}

/// Where what he holds is, his arms `a` forward.
pub(super) fn held(a: f32) -> V3 {
    let d = 0.56;
    [0.0, 1.26 - a.cos() * d, -a.sin() * d - 0.04]
}

/// Low-poly, as everybody was in 1985: boxes, a gold visor, knees. Standing at `pos`, facing -z at yaw 0.
pub(super) fn astronaut(pos: V3, p: &Pose) -> Mesh {
    let mut upper = cube([-0.25, 0.72, -0.17], [0.25, 1.32, 0.17], one(Side::Front, textured(chest), color(SUIT)), false);
    upper.extend(cube([-0.22, 0.8, 0.17], [0.22, 1.28, 0.38], all(color(PACK)), false));
    // The neck ring stands 5 mm proud of the chest it sits on: flush, the two fought over which was nearer.
    upper.extend(cube([-0.17, 1.3, -0.175], [0.17, 1.36, 0.17], all(color(BOOT)), false));
    upper.extend(cube([-0.26, 0.7, -0.18], [0.26, 0.78, 0.18], all(color(BOOT)), false));
    upper.extend(helmet(p.look, p.nod, -p.sway * 0.7, p.shades));
    upper.extend(arm(p.arms[0], -1.0));
    upper.extend(arm(p.arms[1], 1.0));
    let a = (p.arms[0].0 + p.arms[1].0) / 2.0;
    match p.prop {
        Prop::Tank => upper.extend(at(&TANK, held(a))),
        Prop::Paper => upper.extend(at(&PAPER, add(held(a), [0.0, 0.1, 0.0]))),
        Prop::None => {}
    }
    let mut body = place(&at(&upper, [0.0, -0.72, 0.0]), [1.0; 3], [p.lean, 0.0, p.sway], [0.0, 0.72, 0.0]);
    for (i, side) in [-1.0f32, 1.0].into_iter().enumerate() {
        let (hip, knee) = if p.sit {
            (PI / 2.0, -PI / 2.0)
        } else if let Some(legs) = p.legs {
            legs[i]
        } else if let Some(w) = p.walk {
            (0.5 * w.sin() * side, -0.8 * (w.cos() * side).max(0.0))
        } else {
            (0.0, 0.0)
        };
        body.extend(leg(hip, knee, side));
    }
    let bob = p.walk.map_or(0.0, |w| w.sin().abs() * 0.03);
    place(&at(&body, [0.0, -0.9, 0.0]), [1.0; 3], [p.spin.0, p.yaw, p.spin.1], [pos[0], pos[1] + 0.9 + bob, pos[2]])
}

/// The astronaut on the toilet: the toilet's its origin.
fn throne(rot: V3, to: V3, pose: &Pose) -> Mesh {
    let mut mesh = TOILET.clone();
    mesh.extend(astronaut([0.0, -0.29, -0.18], &Pose { sit: true, ..*pose }));
    place(&mesh, [1.0; 3], rot, to)
}

/// The scene's `Ctx`, for a homage: the TVs turn at `wave`, and the tank he carries is as full as the real one.
fn homage_ctx(f: usize, wave: f32, tank: f32) -> Ctx {
    Ctx { t: f as f32 / FPS as f32, f: f as i64, wave, tank, ..Ctx::default() }
}

pub(super) fn with(mut a: Mesh, b: Mesh) -> Mesh {
    a.extend(b);
    a
}

/// The aisle of TVs; in he struts with the tank, sets it down, the shades come down, he points at us; and every TV's PTV.
fn showroom(sc: &Sc, f: usize, tank: f32) -> Rows {
    let c = homage_ctx(f, 7.3, tank);
    let t = c.t;
    let tank_floor = [0.5, 0.17, -0.1];
    let mut extra = Vec::new();
    let (cam, guy) = if t < 3.0 {
        let z = -2.6 + 1.1 * t;
        (sc.cam([0.55, 1.5, z], [-1.15, 1.15, z + 2.4], 55.0), Vec::new())
    } else if t < 7.2 {
        let cam = sc.cam([0.15 - 0.04 * (t - 3.0), 1.42, 0.15], [0.0, 1.25, 2.4], 50.0);
        let guy = if t < 5.0 {
            let (s, w) = ((t - 3.0) / 2.0, (t - 3.0) * 8.0);
            astronaut([1.15 - 1.1 * s, 0.0, 2.4], &Pose { yaw: PI / 2.0, walk: Some(w), sway: 0.16 * w.sin(), nod: 0.08 * (2.0 * w).sin(), ..Pose::default() })
        } else {
            let yaw = PI / 2.0 * (1.0 - ease((t - 5.0) / 0.4));
            let down = ease((t - 5.4) / 0.4);
            let shades = (t >= 5.8).then(|| 0.7 * (1.0 - ease((t - 5.8) / 0.5)));
            let (arms, nod) = if t < 6.5 {
                let a = (1.2 - 1.1 * down, 0.1 * down);
                ([a, a], 0.0)
            } else {
                let k = ease((t - 6.5) / 0.3);
                ([(0.3 * k + 0.1, 0.65 * k), (0.1 + 1.35 * k, -0.15 * k)], if t >= 6.8 { -0.18 * (((t - 6.8) / 0.4).min(1.0) * PI).sin() } else { 0.0 })
            };
            let lean = if shades.is_some() { -0.08 } else { 0.0 };
            let prop = if down == 0.0 { Prop::Tank } else { Prop::None };
            if down > 0.0 {
                let start = add(turn(held(1.2), [0.0, yaw, 0.0]), [0.05, 0.0, 2.4]);
                extra = at(&TANK, lerp(start, add(tank_floor, [0.05, 0.0, 2.4]), down));
            }
            astronaut([0.05, 0.0, 2.4], &Pose { yaw, arms, prop, shades, nod, lean, ..Pose::default() })
        };
        (cam, guy)
    } else {
        let s = ease((t - 7.2) / 2.6);
        let cam = sc.cam([0.3, 1.55 + 0.35 * s, 0.6 - 2.6 * s], [-0.2, 1.3 + 0.2 * s, 3.5], 50.0);
        let pump = (t * 10.0).sin();
        let raise = (2.6 + 0.3 * pump, 0.4);
        extra = at(&TANK, add(tank_floor, [0.05, 0.0, 2.4]));
        (cam, astronaut([0.05, 0.0, 2.4], &Pose { arms: [raise, raise], prop: Prop::None, shades: Some(0.0), sway: 0.18 * (t * 10.0).sin(), nod: 0.1 * pump, ..Pose::default() }))
    };
    let mut fr = sc.frame(solid(CEILING));
    fr.draw(&with(with(ROOM.clone(), guy), extra), &cam, 0.6, &c);
    finish(&fr, sc, t, 8.0)
}

/// Past the station's arrays to TVs adrift in orbit: he moonwalks by in zero g, shades on, lets the tank go, points at us, and
/// backflips as the TVs turn to PTV.
fn spacewalk(sc: &Sc, f: usize, tank: f32) -> Rows {
    let c = homage_ctx(f, 7.1, tank);
    let t = c.t;
    let earth = norm([0.15, -0.8, 0.58]);
    let tank_v = [0.22, 0.14, 0.06];
    let mut extra = Vec::new();
    let (cam, guy) = if t < 3.2 {
        let k = t / 3.2;
        (sc.cam(lerp([-5.2, 1.6, -4.2], [-2.2, 0.9, -4.6], k), [0.4, -0.2, 0.2], 55.0), Vec::new())
    } else {
        let pos = [1.35 - 0.12 * (t - 3.2), -0.6 + 0.05 * (t * 2.0).sin(), 1.4];
        let made = if t < 7.0 {
            let cam = sc.cam([0.9, 0.3, -1.1], [1.15, 0.25, 1.4], 50.0);
            let shades = (t >= 5.0).then(|| 0.7 * (1.0 - ease((t - 5.0) / 0.5)));
            let (arms, prop) = if t < 5.6 {
                ([(1.2, 0.0), (1.2, 0.0)], Prop::Tank)
            } else if t < 5.9 {
                ([(0.6, 0.4), (0.6, 0.4)], Prop::None)
            } else {
                let k = ease((t - 5.9) / 0.3);
                ([(0.3 + 0.1 * k, 0.6), (0.6 + 0.85 * k, -0.15 * k)], Prop::None)
            };
            let walk = (t < 5.6).then_some(-(t - 3.2) * 6.0);
            (cam, astronaut(pos, &Pose { walk, arms, prop, shades, spin: (0.0, 0.2 * (t * 1.3).sin()), sway: 0.1 * (t * 6.0).sin(), ..Pose::default() }))
        } else {
            let s = ease((t - 7.0) / 2.8);
            let cam = sc.cam(lerp([0.9, 0.3, -1.1], [0.4, 1.3, -5.0], s), [1.5, 0.1, 2.0], 50.0);
            let flip = 2.0 * PI * ease((t - 7.2) / 1.6);
            let legs = (7.2 < t && t < 8.8).then_some([(0.4, -0.8), (0.4, -0.8)]);
            (cam, astronaut(pos, &Pose { arms: [(2.7, 0.3), (2.7, 0.3)], prop: Prop::None, shades: Some(0.0), spin: (-flip, 0.0), legs, ..Pose::default() }))
        };
        if t >= 5.6 {
            let d = t - 5.6;
            let start = add(held(1.2), [1.35 - 0.12 * 2.4, -0.6, 1.4]);
            extra = place(&TANK, [1.0; 3], [d * 0.8, d * 1.3, d * 0.5], add(start, mul(tank_v, d)));
        }
        made
    };
    let mut fr = sc.frame(sky(&cam, Some(earth), 0.8));
    // After the cut, the station's behind them, not between us and them.
    let station = if t < 3.2 { STATION.clone() } else { place(&STATION, [1.0; 3], [0.0, 0.5, 0.0], [-2.0, -1.6, 7.0]) };
    fr.draw(&with(with(with(station, SPACE_TVS.clone()), guy), extra), &cam, 0.6, &c);
    finish(&fr, sc, t, 7.9)
}

/// Down the aisle to a toilet, and him on it, reading the paper. Down it comes; off goes the paper; on go the shades; he spreads
/// out, flushes, and every TV's PTV.
fn throne_room(sc: &Sc, f: usize, tank: f32) -> Rows {
    let c = homage_ctx(f, 5.9, tank);
    let t = c.t;
    let to = [0.05, 0.0, 2.7];
    let mut extra = Vec::new();
    let shades = (t >= 3.3).then(|| 0.7 * (1.0 - ease((t - 3.3) / 0.5)));
    let (cam, arms, prop, nod) = if t < 2.4 {
        (sc.cam([0.35, 1.4, -2.0 + 1.0 * t], [0.05, 0.95, 2.7], 50.0), [(1.9, 0.05), (1.9, 0.05)], Prop::Paper, 0.0)
    } else if t < 3.2 {
        let k = ease((t - 2.4) / 0.6);
        let a = (1.9 - 1.1 * k, 0.05);
        (sc.cam([0.95, 1.2, 1.1], [0.05, 0.85, 2.7], 50.0), [a, a], Prop::Paper, -0.15 * k)
    } else if t < 5.9 {
        let cam = sc.cam([0.95 - 0.05 * (t - 3.2), 1.2, 1.1], [0.05, 0.85, 2.7], 50.0);
        let d = t - 3.2;
        if d < 1.2 {
            extra = place(&PAPER, [1.0; 3], [d * 3.0, d * 5.0, d * 2.0], [0.05 + 1.2 * d, 0.9 + 1.6 * d - 2.5 * d * d, 2.2 - 0.2 * d]);
        }
        let k = ease((t - 3.9) / 0.4);
        let (arms, nod) = if t < 5.2 {
            let a = (0.2 + 0.1 * (1.0 - k), 1.25 * k);
            ([a, a], 0.12 * (t * 9.0).sin() * k)
        } else {
            let r = ease((t - 5.2) / 0.4);
            ([(0.2, 1.25), (0.2 - 0.6 * r, 1.25 - 0.8 * r)], 0.0)
        };
        (cam, arms, Prop::None, nod)
    } else {
        let s = ease((t - 5.9) / 3.0);
        let cam = sc.cam(lerp([0.8, 1.2, 1.1], [0.6, 2.0, -1.6], s), [0.0, 1.0 + 0.2 * s, 3.4], 50.0);
        let p = ease((t - 6.2) / 0.3) * (1.0 - ease((t - 7.4) / 0.4));
        (cam, [(0.2, 1.25), (0.2 + 1.25 * p, 1.25 - 1.4 * p)], Prop::None, 0.1 * (t * 9.0).sin())
    };
    let guy = throne([0.0; 3], to, &Pose { arms, prop, nod, shades, lean: if t > 3.9 { -0.12 } else { 0.0 }, ..Pose::default() });
    let mut fr = sc.frame(solid(CEILING));
    fr.draw(&with(with(ROOM.clone(), guy), extra), &cam, 0.6, &c);
    finish(&fr, sc, t, 7.0)
}

/// A toilet in orbit, him on it, shades on, drops of pee adrift; he waves, points, flushes, and it's a rocket.
fn orbit(sc: &Sc, f: usize, tank: f32) -> Rows {
    let c = homage_ctx(f, 5.6, tank);
    let t = c.t;
    let earth = norm([0.1, -0.9, 0.45]);
    let wide = sc.cam([0.0, 0.9, -3.4], [0.0, 0.55, 0.0], 50.0);
    let (pos, rot, cam, arms) = if t < 3.5 {
        let k = ease(t / 3.5);
        ([3.2 * (1.0 - k), 0.0, 0.0], [0.0, 0.5 * (1.0 - k), 0.6 * (1.0 - k) + 0.05 * t.sin()], wide, [(0.25, 1.2), (0.25, 1.2)])
    } else if t < 5.6 {
        let cam = if t < 5.0 { sc.cam([0.25, 1.15, -1.55], [0.0, 0.85, 0.0], 50.0) } else { wide };
        let arms = if t < 4.3 {
            [(0.25, 1.2), (2.6, 0.35 + 0.35 * (t * 12.0).sin())]
        } else if t < 5.0 {
            [(0.25, 1.2), (1.45, -0.15)]
        } else {
            [(0.25, 1.2), (-0.5, 0.5)]
        };
        ([0.0; 3], [0.0, 0.0, 0.05 * t.sin()], cam, arms)
    } else {
        let d = t - 5.6;
        ([0.0, 4.0 * d * d, 0.0], [-0.3 * d.min(1.0), 0.0, 0.0], sc.cam([0.0, 0.9, -3.4], [0.0, 0.55 + d.min(1.2), 0.0], 50.0), [(0.25, 1.2), (0.25, 1.2)])
    };
    // Turned a little, so the toilet shows.
    let rot = [rot[0], rot[1] + 0.7, rot[2]];
    let mesh = throne(rot, pos, &Pose { arms, shades: Some(0.0), lean: -0.12, prop: Prop::None, ..Pose::default() });
    let mut fr = sc.frame(sky(&cam, Some(earth), 0.95));
    fr.draw(&with(SPACE_TVS.clone(), mesh), &cam, 0.6, &c);
    for i in 0..14i64 {
        let g = [(noise(&[i, 1]) - 128) as f32 / 70.0, (noise(&[i, 2]) - 100) as f32 / 90.0, (noise(&[i, 3]) - 128) as f32 / 90.0];
        let p = add(g, [0.05 * (t * 0.7 + i as f32).sin(), 0.04 * t, 0.05 * (t * 0.9 + i as f32).cos()]);
        fr.blob(&cam, p, 0.035 + (i % 3) as f32 * 0.01, PEE);
    }
    if t >= 5.3 {
        let d = (t - 5.6).max(0.0);
        for i in 0..9i64 {
            let fl = noise(&[i, f as i64]) as f32 / 255.0;
            let p = add(turn([((i % 3) - 1) as f32 * 0.07, -0.05 - fl * 0.35 - (i / 3) as f32 * 0.08, 0.05], rot), pos);
            fr.blob(&cam, p, 0.07 + fl * 0.06, if fl > 0.6 { [255, 235, 120] } else { [255, 140, 30] });
        }
        for i in 0..12 {
            let age = i as f32 * 0.12;
            if d - age > 0.0 {
                let yy = 4.0 * (d - age).powi(2);
                fr.blob(&cam, [0.0, yy - 0.2, 0.05], 0.12 + age * 0.15, shade([220, 220, 228], 1.0 - age * 0.3));
            }
        }
    }
    finish(&fr, sc, t, 7.6)
}

// --- The new homages: the camera crew's moves (reel.rs), and more of the station ---------------------------------------------------

/// A TV wall down the right of the station's hall: ten columns by four rows, their screens turning to PTV with the wave.
static HALL_TVS: LazyLock<Mesh> = LazyLock::new(|| {
    let mut tvs = Vec::new();
    for ci in 0..10 {
        for ri in 0..4 {
            let (z0, y0) = (-2.5 + ci as f32 * 0.62, 0.1 + ri as f32 * 0.5);
            tvs.extend(cube([1.0, y0, z0], [1.4, y0 + 0.46, z0 + 0.58], one(Side::Left, screen_mat(ci, ri), color(CABINET)), false));
        }
    }
    tvs
});

/// The hall, and its TV wall.
fn hall() -> Mesh {
    with(super::crib::HALL.clone(), HALL_TVS.clone())
}

/// Where a hand of his is, arm `side` (0, his left; 1, his right), as `astronaut` poses him at `pos`.
pub(super) fn hand(p: &Pose, pos: V3, side: usize) -> V3 {
    let s = if side == 0 { -1.0 } else { 1.0 };
    let (fwd, out) = p.arms[side];
    let upper = add([0.32 * s, 1.26, 0.0], turn([0.0, -0.54, 0.0], [fwd, 0.0, out * s]));
    let body = add(turn(sub(upper, [0.0, 0.72, 0.0]), [p.lean, 0.0, p.sway]), [0.0, 0.72, 0.0]);
    let bob = p.walk.map_or(0.0, |w| w.sin().abs() * 0.03);
    add(turn(sub(body, [0.0, 0.9, 0.0]), [p.spin.0, p.yaw, p.spin.1]), [pos[0], pos[1] + 0.9 + bob, pos[2]])
}

/// Where his visor's middle is, standing at `pos` facing -z, as `p` poses his head.
fn visor_at(p: &Pose, pos: V3) -> V3 {
    let head = add([0.0, 1.34, 0.0], turn([0.0, 0.22, -0.21], [p.nod, p.look, -p.sway * 0.7]));
    let body = add(turn(sub(head, [0.0, 0.72, 0.0]), [p.lean, 0.0, p.sway]), [0.0, 0.72, 0.0]);
    add(turn(sub(body, [0.0, 0.9, 0.0]), [p.spin.0, p.yaw, p.spin.1]), [pos[0], pos[1] + 0.9, pos[2]])
}

/// The movers' load: the station's tank, big, its face at the real level.
fn load(at_: V3) -> Mesh {
    place(&TANK, [2.0; 3], [0.0; 3], at_)
}

/// An eye going round `center` in an oval, `rx` across and `rz` along, `h` up, `a` radians round (as `reel::orbit`): round a
/// subject in a module too narrow for a circle.
fn oval(center: V3, rx: f32, rz: f32, h: f32, a: f32) -> V3 {
    add(center, [rx * a.sin(), h, -rz * a.cos()])
}

/// After the 1985 video's heroes, who move appliances: he and the PIMP MY THRONE host carry the urine tank down the station, at
/// us, at knee height through a wide lens; the host's face in the lens; the tank set down, craned over; he turns, shades, points;
/// and both raise the roof as the camera flies back down the hall, every TV PTV.
fn movers(sc: &Sc, f: usize, tank: f32) -> Rows {
    let c = homage_ctx(f, 6.8, tank);
    let t = c.t;
    let (us, buddy) = (-0.78, 0.78);
    let carry = |z: f32, walk: Option<f32>, y: f32| {
        let w = walk.unwrap_or(0.0);
        let sway = 0.1 * w.sin();
        let a = Pose { walk, arms: [(1.0, 0.3), (1.0, -0.3)], prop: Prop::None, sway, ..Pose::default() };
        let b = Pose { walk: walk.map(|w| w + PI), arms: [(1.0, -0.3), (1.0, 0.3)], prop: Prop::None, sway: -sway, ..Pose::default() };
        let bob = walk.map_or(0.0, |w| 0.05 * (2.0 * w).sin());
        let mut m = astronaut([us, 0.0, z], &a);
        m.extend(super::throne::host([buddy, 0.0, z], &b));
        m.extend(load([0.0, y + bob, z - 0.36]));
        m
    };
    let fr = if t < 2.4 {
        // Reverse tracking at knee height, through a wide lens: the tank looms.
        let z = 2.6 - 0.5 * t;
        let w = super::reel::handheld(t, 1.4);
        let eye = add([0.0, 0.55, -2.6 + 0.9 * t], w);
        let cam = sc.cam(eye, [w[1], 1.15, eye[2] + 3.0], 78.0);
        let mut fr = sc.frame(solid(CEILING));
        fr.draw(&with(hall(), carry(z, Some(t * 7.0), 0.82)), &cam, 0.6, &c);
        super::reel::fisheye(&mut fr, 0.38);
        fr
    } else if t < 4.2 {
        // The lurch: the host's visor in the lens, nodding, his glove thrust at us.
        let k = ease((t - 2.4) / 0.6);
        let p = Pose { nod: 0.15 * (t * 9.0).sin(), arms: [(0.4, 0.3), (1.55, 0.2)], prop: Prop::None, ..Pose::default() };
        let at_ = [0.0, 0.0, 0.8];
        let (eye, target) = super::reel::lurch(visor_at(&p, at_), 0.6 - 0.15 * k);
        let cam = sc.cam(eye, target, super::reel::LURCH_FOV).rolled(super::reel::sway(t, 1.5));
        let mut fr = sc.frame(solid(CEILING));
        fr.draw(&with(hall(), super::throne::host(at_, &p)), &cam, 0.6, &c);
        super::reel::fisheye(&mut fr, 0.48);
        fr
    } else if t < 6.0 {
        // Set down; the camera cranes from the floor to the ceiling, looking down on it.
        let k = ease((t - 4.2) / 1.8);
        let down = ease((t - 4.2) / 0.9);
        let cam = sc.cam([0.9, 0.3 + 1.9 * k, -0.8], [0.0, 0.3, 1.3], 60.0);
        let mut fr = sc.frame(solid(CEILING));
        fr.draw(&with(hall(), carry(1.6, None, 0.82 - 0.65 * down)), &cam, 0.6, &c);
        super::reel::fisheye(&mut fr, 0.25);
        fr
    } else if t < 7.8 {
        // He turns to us, the shades come down, he points; behind him the wall of TVs turns.
        let yaw = PI / 2.0 * (1.0 - ease((t - 6.0) / 0.4));
        let shades = (t >= 6.4).then(|| 0.7 * (1.0 - ease((t - 6.4) / 0.5)));
        let k = ease((t - 7.0) / 0.3);
        let p = Pose { yaw, shades, arms: [(0.3 * k + 0.1, 0.65 * k), (0.1 + 1.35 * k, -0.15 * k)], prop: Prop::None, ..Pose::default() };
        let at_ = [0.35, 0.0, 1.0];
        let cam = sc.cam([-0.9 + 0.15 * (t - 6.0), 0.9, -0.6 + 0.2 * (t - 6.0)], [0.35, 1.45, 1.0], 55.0);
        let mut fr = sc.frame(solid(CEILING));
        let mut scene = with(hall(), astronaut(at_, &p));
        scene.extend(load([-0.4, 0.17, 1.2]));
        fr.draw(&scene, &cam, 0.6, &c);
        fr
    } else {
        // Both raise the roof, the chain swinging, as the camera flies back down the hall.
        let k = ease((t - 7.8) / 2.2);
        let w = super::reel::handheld(t, 0.8);
        let pump = (t * 10.0).sin();
        let raise = (2.6 + 0.3 * pump, 0.4);
        let a = Pose { arms: [raise, raise], prop: Prop::None, shades: Some(0.0), sway: 0.15 * pump, nod: 0.1 * pump, ..Pose::default() };
        let b = Pose { arms: [(2.6 - 0.3 * pump, 0.4), (2.6 - 0.3 * pump, 0.4)], prop: Prop::None, sway: -0.15 * pump, ..Pose::default() };
        let cam = sc.cam(add([0.0, 1.0 + 0.6 * k, 0.0 - 2.8 * k], w), [0.0, 1.0, 2.5], 60.0 - 10.0 * k);
        let mut fr = sc.frame(solid(CEILING));
        let mut scene = with(hall(), astronaut([-0.6, 0.0, 1.4], &a));
        scene.extend(super::throne::host([0.6, 0.0, 1.4], &b));
        scene.extend(load([0.0, 0.17, 0.9]));
        fr.draw(&scene, &cam, 0.6, &c);
        fr
    };
    finish(&fr, sc, t, 8.0)
}

/// The station's toilet takes urine through a funnel on a hose: the funnel, four narrowing boxes, its mouth at the origin, facing -z.
static FUNNEL: LazyLock<Mesh> = LazyLock::new(|| {
    let mut m = Vec::new();
    for (i, half) in [0.16f32, 0.12, 0.08, 0.05].into_iter().enumerate() {
        let z = i as f32 * 0.06;
        m.extend(cube([-half, -half, z], [half, half, z + 0.06], all(color(shade([236, 206, 120], 1.0 - 0.1 * i as f32))), false));
    }
    m.extend(cube([-0.1, -0.1, -0.006], [0.1, 0.1, 0.0], all(color([70, 56, 24]).unlit()), false));
    m
});

/// Its hose, ribbed and grey, from where it's coiled on the wall to the funnel at `to`: `bow` how far it sags or swings out.
fn hose(from: V3, to: V3, bow: V3) -> Mesh {
    let mut m = Vec::new();
    for i in 0..10 {
        let k = (i as f32 + 0.5) / 10.0;
        let p = add(lerp(from, to, k), mul(bow, 4.0 * k * (1.0 - k)));
        let shade_k = if i % 2 == 0 { 1.0 } else { 0.8 };
        m.extend(cube(sub(p, [0.05; 3]), add(p, [0.05; 3]), all(color(shade([96, 98, 110], shade_k))), false));
    }
    m
}

/// The funnel at `at_`, its mouth turned `yaw` from facing -z.
fn funnel_at(at_: V3, yaw: f32) -> Mesh {
    place(&FUNNEL, [1.0; 3], [0.0, yaw, 0.0], at_)
}

/// He sings into the funnel off the station's toilet: from inside the bowl he leans in over the rim, sees us, jerks back; he takes
/// the funnel up as a microphone; croons, the camera circling him, the border flashing pee; holds it out to us, a crash zoom; and
/// swings it round his head on its hose, a cut to the TV wall all PTV.
fn funnel(sc: &Sc, f: usize, tank: f32) -> Rows {
    let mut c = homage_ctx(f, 7.0, tank);
    let t = c.t;
    let loo = [-0.2, 0.0, 0.35];
    let coil = [-1.38, 0.9, 0.5];
    let throne = at(&super::throne::commode(&super::throne::Kit::plain(color(super::crib::ROSE))), loo);
    let him = [0.25, 0.0, 0.05];
    let room = || with(super::crib::BATHROOM.clone(), throne.clone());
    if t < 2.0 {
        // The bowl-cam: up from inside it, at the ceiling; his helmet leans in over the rim, huge, and jerks back.
        let back = ease((t - 1.4) / 0.25);
        // (A lean over 0 is back, and a nod over 0 up: he's leaning in, further and further, looking down, peering.)
        let lean = -0.55 - 0.4 * ease(t / 1.4);
        let p = Pose { yaw: PI, lean: lean * (1.0 - back) - 0.1 * back, nod: (-0.6 + 0.06 * (t * 9.0).sin()) * (1.0 - back), look: 0.1 * (t * 5.0).sin(), arms: [(0.6, 0.2), (0.6, 0.2)], prop: Prop::None, ..Pose::default() };
        let cam = sc.cam([-0.2, 0.47, 0.3], [-0.2, 2.3, 0.0], 88.0);
        let mut fr = sc.frame(solid([40, 40, 44]));
        fr.draw(&with(room(), astronaut([-0.2, 0.0, -0.5], &p)), &cam, 0.6, &c);
        super::reel::fisheye(&mut fr, 0.5);
        let mut rows = finish(&fr, sc, t, 99.0);
        super::reel::porthole(&mut rows, sc, 0.92, PORCELAIN);
        rows.bug(sc.t);
        return rows;
    }
    let (cam, p, mouth, bow, room_cut) = if t < 4.0 {
        // He unhooks it, the hose uncoiling, and holds it to his visor like a microphone.
        let k = ease((t - 2.0) / 0.8);
        let p = Pose { yaw: -0.3, arms: [(0.3, 0.2), (0.4 + 1.9 * k, -0.2 * k)], prop: Prop::None, ..Pose::default() };
        let w = super::reel::handheld(t, 1.0);
        (sc.cam(add([0.7, 0.6, -1.2], w), [0.1 + w[1], 1.2, 0.3], 72.0), p, None, [0.0, -0.3, 0.0], false)
    } else if t < 6.2 {
        // He croons into it, swaying, the border flashing pee; the camera goes round him, as a rock video's does.
        c.spray = if ((t * 4.0) as i64) % 2 == 0 { 1.0 } else { 0.0 };
        let p = Pose { yaw: -0.3, arms: [(0.3, 0.2), (2.3, -0.2)], prop: Prop::None, nod: 0.1 * (t * 8.0 * PI).sin(), sway: 0.12 * (t * 3.0).sin(), shades: (t >= 5.0).then(|| 0.7 * (1.0 - ease((t - 5.0) / 0.5))), ..Pose::default() };
        let a = (-60.0 + 180.0 * (t - 4.0) / 2.2).to_radians();
        (sc.cam(oval(him, 1.05, 1.6, 1.3, a), add(him, [0.0, 1.3, 0.0]), 60.0), p, None, [0.0, -0.3, 0.0], false)
    } else if t < 7.6 {
        // He holds it out to us: sing along. A crash zoom on it.
        let p = Pose { arms: [(0.3, 0.2), (1.5, 0.0)], prop: Prop::None, shades: Some(0.0), nod: -0.1, ..Pose::default() };
        let fov = super::reel::crash(60.0, 22.0, t - 6.2);
        let tip = hand(&p, him, 1);
        (sc.cam([tip[0], tip[1] + 0.1, -1.8], tip, fov), p, None, [0.0, -0.3, 0.0], false)
    } else {
        // Round his head it goes on its hose, a lasso; and a cut to the showroom's wall of TVs, every one PTV.
        let a = t * 9.0;
        let p = Pose { arms: [(0.3, 0.2), (2.9, 0.2)], prop: Prop::None, shades: Some(0.0), sway: 0.1 * a.sin(), ..Pose::default() };
        let swing = add(hand(&p, him, 1), [0.55 * a.cos(), 0.1, 0.55 * a.sin()]);
        (sc.cam([0.0, 1.4, -2.4], [0.0, 1.05, 0.4], 62.0), p, Some((swing, a)), [0.0, 0.2, 0.0], (8.4..9.0).contains(&t))
    };
    if room_cut {
        let cam = sc.cam([0.55, 1.5, -1.0], [-1.15, 1.15, 1.8], 55.0);
        let mut fr = sc.frame(solid(CEILING));
        fr.draw(&ROOM, &cam, 0.6, &c);
        return finish(&fr, sc, t, 8.0);
    }
    let (at_, yaw) = match mouth {
        Some((swing, a)) => (swing, -a),
        None if t < 2.3 => (add(coil, [0.06, 0.0, 0.0]), PI / 2.0),
        None => (hand(&p, him, 1), if t < 6.2 { PI } else { 0.0 }),
    };
    let mut scene = with(room(), astronaut(him, &p));
    scene.extend(funnel_at(at_, yaw));
    scene.extend(hose(coil, at_, bow));
    let mut fr = sc.frame(solid([40, 40, 44]));
    fr.draw(&scene, &cam, 0.6, &c);
    super::reel::fisheye(&mut fr, if t < 7.6 { 0.32 } else { 0.2 });
    finish(&fr, sc, t, 8.0)
}

/// SPRAYAWAY's story clock: real time to the burst, then bullet time at 4% to 6 s, then 1.6 times over.
fn story(t: f32) -> f32 {
    if t < 1.5 {
        t
    } else if t < 6.0 {
        1.5 + 0.04 * (t - 1.5)
    } else {
        (1.68 + 1.6 * (t - 6.0)).min(t)
    }
}

/// Where the pipe bursts.
const JOINT: V3 = [0.0, 2.0, 1.0];

/// 1999's bullet time: a pipe bursts and sprays pee across the module, and he leans back under it while the camera circles the
/// frozen moment; then time snaps back, the drops splat on the TV wall, which turns PTV, and he's upright, brushing himself off.
fn spray(sc: &Sc, f: usize, tank: f32) -> Rows {
    let c = homage_ctx(f, 6.2, tank);
    let t = c.t;
    let s = story(t);
    let him = [0.0, 0.0, 1.0];
    let pipe = with(cube([-1.4, 2.04, 0.96], [1.4, 2.12, 1.04], all(color([150, 152, 160])), false), cube([-0.07, 1.98, 0.93], [0.07, 2.16, 1.07], all(color([110, 112, 122])), false));
    let (cam, p) = if t < 1.5 {
        let w = super::reel::handheld(t, 1.0);
        let p = Pose { look: if t > 1.1 { -0.6 } else { 0.0 }, nod: if t > 1.1 { -0.4 } else { 0.0 }, arms: [(0.2, 0.1), (0.2, 0.1)], prop: Prop::None, ..Pose::default() };
        (sc.cam(add([0.8, 1.3, -1.4], w), [0.0 + w[1], 1.45, 1.0], 58.0), p)
    } else if t < 6.0 {
        // Bullet time: the camera circles the moment, smoothly, and he leans back and back under it.
        let k = (t - 1.5) / 4.5;
        let a = -0.6 + 4.7 * k;
        let wind = (t * 2.2).sin();
        let p = Pose { lean: 1.15 * ease(k * 2.0), legs: Some([(0.25, -0.3), (0.25, -0.3)]), arms: [(2.0 + 0.8 * wind, 0.6), (2.0 - 0.8 * wind, 0.6)], prop: Prop::None, nod: 0.3, ..Pose::default() };
        (sc.cam(oval(him, 0.85, 2.0, 1.0 + 0.3 * (k * PI).sin(), a), add(him, [0.0, 0.85, 0.0]), 58.0), p)
    } else if t < 7.2 {
        let p = Pose { lean: 1.15 * (1.0 - ease((t - 6.0) / 0.3)), legs: Some([(0.25, -0.3), (0.25, -0.3)]), arms: [(2.0, 0.6), (2.0, 0.6)], prop: Prop::None, ..Pose::default() };
        (sc.cam([-1.0, 1.4, -1.6], [0.6, 1.2, 1.6], 60.0), p)
    } else {
        // Upright, overshooting and settling; a brush off a shoulder; the shades; the point.
        let settle = -0.25 * (-(t - 7.2) * 5.0).exp() * ((t - 7.2) * 14.0).cos();
        let brush = ((t - 7.3) / 0.4).clamp(0.0, 1.0);
        let k = ease((t - 8.6) / 0.3);
        let arms = if t < 8.6 { [(0.2, 0.1), (1.0 + 0.4 * (brush * 9.0).sin(), -0.9)] } else { [(0.3 * k + 0.1, 0.65 * k), (0.1 + 1.35 * k, -0.15 * k)] };
        let p = Pose { lean: settle, arms, prop: Prop::None, shades: (t >= 7.8).then(|| 0.7 * (1.0 - ease((t - 7.8) / 0.5))), ..Pose::default() };
        let w = super::reel::handheld(t, 0.8);
        (sc.cam(add([0.5, 1.35, -1.6 + 0.3 * (t - 7.2)], w), [0.0, 1.3, 1.0], 55.0), p)
    };
    let mut fr = if (6.0..6.07).contains(&t) { sc.frame(solid(WHITE)) } else { sc.frame(solid(CEILING)) };
    if !(6.0..6.07).contains(&t) {
        fr.draw(&with(with(hall(), pipe), astronaut(him, &p)), &cam, 0.6, &c);
        for i in 0..40i64 {
            let leave = 1.0 + i as f32 * 0.03;
            if s < leave {
                continue;
            }
            let v = [(noise(&[i, 81]) as f32 - 128.0) / 128.0 * 1.3, (noise(&[i, 82]) as f32 - 200.0) / 128.0, (noise(&[i, 83]) as f32 - 140.0) / 128.0 * 1.2];
            let d = s - leave;
            let p = add(JOINT, mul(v, d));
            // Splat on the walls, past them: gone.
            if p[0].abs() > 1.0 || p[1] < 0.0 || p[2] < -2.9 || p[2] > 3.9 {
                continue;
            }
            fr.blob(&cam, p, 0.035, PEE);
            if (1.5..6.0).contains(&t) {
                for k in 1..5 {
                    let back = sub(p, mul(norm(v), 0.06 * k as f32));
                    fr.blob(&cam, back, 0.03 - 0.005 * k as f32, mix(PEE, WHITE, k as f32 / 5.0));
                }
            }
        }
    }
    finish(&fr, sc, t, 8.0)
}

// --- The new idents ---------------------------------------------------------------------------------------------------------------

/// The P's boxes as `cam` sees them at `scale` and `to`, on the shown picture's pixels: for what's inside its silhouette.
fn p_on_screen(cam: &Cam, scale: f32, to: V3) -> Vec<(f32, f32, f32, f32)> {
    P_BOXES
        .iter()
        .map(|[x0, y0, x1, y1]| {
            let a = cam.screen(add([lx(*x0) * scale, ly(*y1) * scale, -0.11], to));
            let b = cam.screen(add([lx(*x1) * scale, ly(*y0) * scale, -0.11], to));
            (a[0].min(b[0]) / 2.0, a[1].min(b[1]) / 2.0, a[0].max(b[0]) / 2.0, a[1].max(b[1]) / 2.0)
        })
        .collect()
}

/// After the falling code of 1999's film, in pee yellow: a terminal says wake up; the code rains; the columns in the P's shape stay
/// lit and the rest go dark; a flash, and the P, signed.
/// The terminal's letters, and the rain's, on the feed: a fixed-width face, as the film's terminal and its code were.
static TERMINAL: crate::feed::fonts::Cast = crate::feed::fonts::Cast {
    role: "PTV's terminal",
    cuts: &[crate::feed::fonts::Cut::new("Consolas", 700, crate::feed::fonts::NORMAL), crate::feed::fonts::Cut::new("Lucida Console", 400, crate::feed::fonts::NORMAL), crate::feed::fonts::Cut::new("Courier New", 700, crate::feed::fonts::NORMAL)],
    track: 0.0,
};

fn rain(sc: &Sc, f: usize) -> Rows {
    super::fine::set_in(&TERMINAL, || rain_in(sc, f))
}

fn rain_in(sc: &Sc, f: usize) -> Rows {
    let t = f as f32 / FPS as f32;
    let d = sc.dot;
    if t >= 3.0 {
        // A white frame, then the P at rest on black with the rain dim behind, signed, dripping.
        if t < 3.07 {
            return halved(&sc.frame(solid(WHITE)), sc);
        }
        let cam = rest_cam(sc);
        let mut fr = sc.frame(solid([0, 0, 0]));
        let c = Ctx { t, f: f as i64, ..Ctx::default() };
        fr.draw(&P_FULL, &cam, 0.7, &c);
        fr.outline(sc.s);
        if t >= 3.2 {
            scrawl(&mut fr, &cam, sc, &c, ((t - 3.2) / 0.8).min(1.0), [1.0; 3], [0.0; 3], SIGNED);
        }
        if t >= 4.0 {
            drop_from_foot(&mut fr, &cam, sc, t - 4.0, [1.0; 3], [0.0; 3]);
        }
        let mut rows = halved(&fr, sc);
        // The rain, dim, behind: where the picture's black.
        code_rain(&mut rows, sc, f, 0.25, None);
        return rows;
    }
    let mut rows = halved(&sc.frame(solid([0, 0, 0])), sc);
    if t < 1.2 {
        let words = crate::lang::ptv::IDENT_RAIN.t();
        let n = ((f + 1) * 2).min(words.chars().count());
        let shown: String = words.chars().take(n).collect();
        // From the top left; on the feed, title safe's, its letters smaller if the line and its cursor would go past it.
        let (left, top, right, _) = graphics(rows.w, rows.h);
        let d = super::fine::fitted(words, d, right - left - 6 * d);
        rows.text(&shown, top + 3 * d, [200, 230, 60], d, Some(left + 2 * d), None);
        if n == words.chars().count() && (f / 3).is_multiple_of(2) {
            let x = left + 2 * d + super::fine::advance(&shown, d);
            for y in top + 3 * d..top + 8 * d {
                for xx in x..x + 3 * d {
                    rows.set(xx, y, [200, 230, 60]);
                }
            }
        }
        return rows;
    }
    let p = (t >= 2.6).then(|| p_on_screen(&rest_cam(sc), 1.0, [0.0; 3]));
    code_rain(&mut rows, sc, f, if t >= 2.6 { 1.0 - ease((t - 2.6) / 0.4) } else { 1.0 }, p.as_deref());
    rows
}

/// The falling code over `rows` where it's black: a column every glyph, each with its own speed and start, its head white and its
/// tail fading; `bright` of it; and, if `keep` says where the P is, the columns inside it lit whatever `bright` says.
fn code_rain(rows: &mut Rows, sc: &Sc, f: usize, bright: f32, keep: Option<&[(f32, f32, f32, f32)]>) {
    const CODE: [char; 16] = ['P', 'T', 'V', '%', '0', '1', '2', '3', '4', '5', '6', '7', '8', '9', '$', '#'];
    let d = sc.dot;
    let (cw, ch) = (4 * d, 6 * d);
    let cols = rows.w / cw + 1;
    let lines = rows.h / ch + 1;
    for col in 0..cols {
        let speed = 0.5 + noise(&[col, 91]) as f32 / 255.0;
        let head = (noise(&[col, 92]) as f32 / 255.0 * lines as f32 * 2.0 + f as f32 * speed).floor() as i64 % (lines * 2);
        for row in 0..lines {
            let (x, y) = (col * cw, row * ch);
            let behind = head - row;
            let inside = keep.is_some_and(|boxes| boxes.iter().any(|(x0, y0, x1, y1)| (x as f32 + 1.5 * d as f32) >= *x0 && (x as f32 + 1.5 * d as f32) <= *x1 && (y as f32 + 2.5 * d as f32) >= *y0 && (y as f32 + 2.5 * d as f32) <= *y1));
            let lit = if inside {
                1.0
            } else if (0..7).contains(&behind) {
                (1.0 - behind as f32 / 7.0) * bright
            } else {
                0.0
            };
            if lit <= 0.05 || rows.get(x + d, y + 2 * d) != [0, 0, 0] {
                continue;
            }
            let ch_ = CODE[(noise(&[col, row, f as i64 / 2]) % 16) as usize];
            let col_ = if behind == 0 && !inside { WHITE } else { shade(PEE, lit) };
            rows.text(&ch_.to_string(), y, col_, d, Some(x), None);
        }
    }
}

/// The dolly zoom of 1958's film: the P at the end of the station's hall stays its size as the hall rushes out round it, and a
/// drop swells at its foot and falls in slow motion; it lands, a flash, and the P's signed.
fn vertigo(sc: &Sc, f: usize) -> Rows {
    let t = f as f32 / FPS as f32;
    let c = Ctx { t, f: f as i64, ..Ctx::default() };
    let p_at = [0.0, 1.0, 3.2];
    if (3.0..3.07).contains(&t) {
        return halved(&sc.frame(solid(WHITE)), sc);
    }
    if t >= 3.07 {
        let cam = rest_cam(sc);
        let mut fr = sc.frame(sunburst(sc, [40, 200, 220], [30, 110, 210], -t * 1.6, 14.0));
        fr.draw(&P_FULL, &cam, 0.7, &c);
        fr.outline(sc.s);
        if t >= 3.2 {
            scrawl(&mut fr, &cam, sc, &c, ((t - 3.2) / 0.7).min(1.0), [1.0; 3], [0.0; 3], SIGNED);
        }
        if t >= 3.95 {
            drop_from_foot(&mut fr, &cam, sc, t - 3.95, [1.0; 3], [0.0; 3]);
        }
        return halved(&fr, sc);
    }
    let fov = 30.0 + 55.0 * ease((t - 0.8) / 2.2);
    let eye = super::reel::dolly_zoom(p_at, [0.0, 0.0, 1.0], 2.3, fov);
    let cam = sc.cam(eye, p_at, fov);
    let mut fr = sc.frame(solid(CEILING));
    fr.draw(&with(super::crib::HALL.clone(), at(&P_FULL, p_at)), &cam, 0.6, &c);
    fr.outline(sc.s);
    if t >= 1.8 {
        drop_from_foot(&mut fr, &cam, sc, (t - 1.8) * 0.3, [1.0; 3], p_at);
    }
    halved(&fr, sc)
}

/// The P's starfighter wings, swept, and its engine's nozzle.
static WINGS: LazyLock<Mesh> = LazyLock::new(|| {
    let blue = all(color(SIDE));
    let mut m = Vec::new();
    for side in [-1.0f32, 1.0] {
        let (x0, x1) = if side > 0.0 { (0.3, 1.25) } else { (-1.25, -0.3) };
        m.extend(place(&cube([x0, -0.03, -0.1], [x1, 0.03, 0.35], &blue, true), [1.0; 3], [0.0, -0.35 * side, 0.0], [0.0, -0.15, 0.1]));
    }
    m.extend(cube([-0.14, -0.3, 0.11], [0.14, 0.0, 0.3], all(color([90, 92, 104])), false));
    m
});

/// A gold ring to fly through: four thin boxes, a square `r` across, at `z`.
fn ring(z: f32, r: f32) -> Mesh {
    let gold = all(color(GOLD));
    let w = 0.06;
    let mut m = cube([-r, r - w, z], [r, r, z + 0.05], &gold, false);
    m.extend(cube([-r, -r, z], [r, -r + w, z + 0.05], &gold, false));
    m.extend(cube([-r, -r, z], [-r + w, r, z + 0.05], &gold, false));
    m.extend(cube([r - w, -r, z], [r, r, z + 0.05], &gold, false));
    m
}

/// The P as a starfighter over a synthwave grid: it slaloms through gold rings, does what it's told and rolls, the camera swings
/// round to its front as its wings fold, and it's the P again, signed.
fn roll(sc: &Sc, f: usize) -> Rows {
    let t = f as f32 / FPS as f32;
    let c = Ctx { t, f: f as i64, ..Ctx::default() };
    if t >= 3.4 {
        let cam = rest_cam(sc);
        let mut fr = sc.frame(synthwave(sc, t * 8.0));
        fr.draw(&P_FULL, &cam, 0.7, &c);
        fr.outline(sc.s);
        if t >= 3.5 {
            scrawl(&mut fr, &cam, sc, &c, ((t - 3.5) / 0.8).min(1.0), [1.0; 3], [0.0; 3], SIGNED);
        }
        if t >= 4.2 {
            drop_from_foot(&mut fr, &cam, sc, t - 4.2, [1.0; 3], [0.0; 3]);
        }
        return halved(&fr, sc);
    }
    let tt = t.min(2.6);
    let x = 0.5 * (2.0 * tt).sin();
    let mut bank = -0.4 * (2.0 * tt).cos();
    if t >= 1.4 {
        bank += 2.0 * PI * ease((t - 1.4) / 0.8);
    }
    let fold = if t >= 2.6 { 1.0 - ease((t - 2.6) / 0.8) } else { 1.0 };
    let ship_at = [x, 0.0, 0.0];
    let mut ship = place(&WINGS, [fold.max(0.01), 1.0, 1.0], [0.0, 0.0, 0.0], [0.0; 3]);
    ship.extend(P_FULL.iter().copied());
    let ship = place(&ship, [0.85; 3], [0.0, 0.0, bank], ship_at);
    let cam = if t < 2.6 {
        sc.cam([x * 0.6, 0.45, -2.2], [x * 0.8, 0.05, 1.0], 58.0).rolled(-0.25 * (2.0 * tt).sin())
    } else {
        let a = PI * ease((t - 2.6) / 0.8);
        let eye = super::reel::orbit(ship_at, 2.6, 0.5 * (1.0 - a / PI) + 0.0, PI - a);
        sc.cam(eye, ship_at, 60.0 - 15.0 * (a / PI))
    };
    let mut fr = sc.frame(synthwave(sc, t * 8.0));
    let mut scene = ship;
    for (k, pass) in [1.0f32, 2.3].into_iter().enumerate() {
        let z = (pass - t) * 4.0;
        if z > -2.0 && z < 9.0 {
            scene.extend(ring(z, 0.75 + 0.05 * k as f32));
        }
    }
    fr.draw(&scene, &cam, 0.7, &c);
    fr.outline(sc.s);
    // The engine's flame, and the sparkles off the wingtips as it rolls.
    for i in 0..5 {
        let fl = noise(&[i, f as i64, 97]) as f32 / 255.0;
        fr.blob(&cam, add(ship_at, turn([0.0, -0.09, 0.22 + 0.1 * i as f32 + 0.08 * fl], [0.0, 0.0, bank])), 0.06 * (1.0 - 0.15 * i as f32), if fl > 0.5 { [255, 230, 90] } else { [255, 120, 30] });
    }
    if (1.4..2.4).contains(&t) {
        for side in [-1.0f32, 1.0] {
            for k in 0..4 {
                let back = k as f32 * 0.12;
                let p = add(ship_at, turn([side * 0.75 * fold, -0.09, 0.1 + back], [0.0, 0.0, bank - back * 3.0]));
                fr.blob(&cam, p, 0.025, if (f + k as usize).is_multiple_of(2) { WHITE } else { PEE });
            }
        }
    }
    let mut rows = halved(&fr, sc);
    if (1.4..2.6).contains(&t) {
        let words = [crate::lang::ptv::IDENT_ROLL_1.t(), crate::lang::ptv::IDENT_ROLL_2.t()].join("\n");
        super::reel::top(&mut rows, sc, &words, 2);
    }
    rows
}

/// Downtown at night: dark blue towers, their windows lit by `noise` and flickering when the P lands; a river of pee down the
/// street once it's `Ctx::drips` long.
pub(super) fn windows(c: &Ctx, param: [i32; 2], _u: f32, _v: f32, o: V3) -> Rgb {
    let (fx, fy) = ((o[0] + o[2]) * 9.0, o[1] * 9.0);
    if fx.rem_euclid(1.0) < 0.35 || fy.rem_euclid(1.0) < 0.35 {
        return [16, 20, 46];
    }
    let n = noise(&[i64::from(param[0]), fy.floor() as i64, fx.floor() as i64, c.f / 3 * i64::from(c.spray > 0.0)]);
    if n > 150 { [255, 214, 90] } else { [26, 32, 70] }
}

pub(super) fn street(c: &Ctx, _: [i32; 2], _u: f32, _v: f32, o: V3) -> Rgb {
    if o[0].abs() < 0.55 && o[2] < c.drips {
        return if (o[2] * 3.0 + o[0] * 5.0 + c.t * 6.0).sin() > 0.7 { [255, 236, 120] } else { PEE };
    }
    if o[0].abs() < 0.03 && o[2].rem_euclid(0.6) < 0.3 {
        return [200, 190, 120];
    }
    if o[0].abs() < 0.8 { [34, 34, 40] } else { [22, 22, 28] }
}

/// The city: thirty towers either side of a street, on a dark ground.
static CITY: LazyLock<Mesh> = LazyLock::new(|| {
    let mut m = cube([-6.0, -0.1, -4.0], [6.0, 0.0, 14.0], only(Side::Top, textured(street).unlit()), false);
    for i in 0..30i64 {
        let side = if i % 2 == 0 { -1.0 } else { 1.0 };
        let x = side * (1.1 + (noise(&[i, 101]) % 3) as f32 * 0.7);
        let z = 1.0 + (i / 2) as f32 * 0.55 + noise(&[i, 102]) as f32 / 255.0 * 0.2;
        let h = 0.4 + noise(&[i, 103]) as f32 / 255.0 * 1.2;
        let w = 0.22 + noise(&[i, 104]) as f32 / 255.0 * 0.15;
        m.extend(cube([x - w, 0.0, z - w], [x + w, h, z + w], one(Side::Top, color([20, 24, 50]), textured(windows).unlit().with([i as i32, 0])), false));
    }
    m
});

/// After the 1950s films of a giant monster downtown (none of one of them): the P stomps up the street at us in three hops, the
/// towers shaking and tiny astronauts running; it rears back and breathes the tv in fire, which turns to its signature; and a
/// river of pee runs down the street as the camera cranes back over the city.
fn kaiju(sc: &Sc, f: usize) -> Rows {
    let t = f as f32 / FPS as f32;
    let hops = [(0.0f32, 8.0f32, 6.0f32), (0.85, 6.0, 4.2), (1.7, 4.2, 2.6)];
    let (mut z, mut y, mut squash, mut landed) = (8.0, 0.0, 1.0, None);
    for (start, from, to) in hops {
        if t >= start {
            let k = ((t - start) / 0.6).min(1.0);
            z = from + (to - from) * k;
            y = if k < 1.0 { 1.2 * 4.0 * k * (1.0 - k) } else { 0.0 };
            if k >= 1.0 {
                landed = Some(start + 0.6);
            }
        }
    }
    let since = landed.map_or(9.0, |l| t - l);
    if since < 0.4 {
        squash = 1.0 - 0.25 * (-since * 8.0).exp() * (since * 25.0).cos();
    }
    let shake = if since < 0.5 { 0.06 * (-since * 7.0).exp() * (t * 70.0).sin() } else { 0.0 };
    let c = Ctx { t, f: f as i64, spray: if since < 0.3 { 1.0 } else { 0.0 }, drips: if t >= 3.6 { -4.0 + 9.0 * ease((t - 3.6) / 1.4) + z } else { -9.0 }, ..Ctx::default() };
    let scale = 2.6;
    let rear = if (2.6..3.6).contains(&t) { -0.3 * ease((t - 2.6) / 0.2) } else { 0.0 };
    let to = [0.0, y + 0.5 * scale * squash + 0.02, z];
    let p = place(&P_FULL, [scale / squash.sqrt(), scale * squash, scale], [rear, 0.0, 0.0], to);
    let cam = if t < 3.6 {
        let w = super::reel::handheld(t, 1.5);
        let up = 0.8 + 1.2 * ease(t / 2.6);
        sc.cam(add([0.25, 0.25 + shake, -0.6], w), [0.0, up + shake, z], 70.0)
    } else {
        let k = ease((t - 3.6) / 1.4);
        sc.cam([0.4, 0.25 + 3.2 * k, -0.6 - 2.0 * k], [0.0, 1.0 - 0.6 * k, 3.5], 70.0)
    };
    let mut fr = sc.frame(gradient(sc, [6, 8, 24], [40, 30, 70]));
    let mut scene = with(CITY.clone(), p);
    // Tiny astronauts running at us from each landing.
    if let Some(l) = landed {
        let run = t - l;
        for i in 0..5 {
            let x = (i as f32 - 2.0) * 0.18;
            let pz = z - 0.8 - run * 1.6;
            if pz > -0.3 {
                scene.extend(place(&astronaut([0.0; 3], &Pose { walk: Some(t * 22.0 + i as f32), arms: [(2.6, 0.4), (2.6, 0.4)], prop: Prop::None, ..Pose::default() }), [0.12; 3], [0.0; 3], [x, 0.0, pz]));
            }
        }
    }
    fr.draw(&scene, &cam, 0.55, &c);
    fr.outline(sc.s);
    if since < 0.6 {
        for i in 0..10i64 {
            let a = noise(&[i, 105]) as f32 / 255.0 * PI * 2.0;
            let r = 0.4 + since * 2.5;
            fr.blob(&cam, [a.cos() * r, 0.05 + since * 0.3, z + a.sin() * r * 0.6], 0.09 * (1.0 - since / 0.6), [120, 120, 140]);
        }
    }
    if t >= 2.7 {
        // The tv, breathed in fire, written as it comes; signed once it's done.
        let pen = if t >= 3.6 { SIGNED } else { Pen { col: [255, 140, 30], ink: Some(RED), fat: 1.4, wobble: 0.3 } };
        scrawl(&mut fr, &cam, sc, &c, ((t - 2.7) / 0.8).min(1.0), [scale, scale * squash, 1.0], [to[0], to[1], to[2] - 0.15], pen);
    }
    if t >= 3.6 {
        drop_from_foot(&mut fr, &cam, sc, (t - 3.6) * 0.6, [scale, scale * squash, 1.0], [to[0], to[1], to[2] - 0.15]);
    }
    halved(&fr, sc)
}

/// Frame `f` of `kind`, `w` by `h`, with the tank he carries `tank` full (0 to 1): the picture, top row first.
pub(crate) fn picture(kind: Kind, f: usize, w: usize, h: usize, tank: f32) -> Vec<Rgb> {
    let sc = Sc::new(w.max(1), h.max(1));
    let f = f.min(kind.frames().saturating_sub(1));
    let rows = match kind {
        Kind::Tumble => tumble(&sc, f),
        Kind::Liftoff => liftoff(&sc, f),
        Kind::Flush => flush(&sc, f),
        Kind::Pieces => pieces(&sc, f),
        Kind::Skins => skins(&sc, f),
        Kind::Squash => squash(&sc, f),
        Kind::Stencil => stencil(&sc, f),
        Kind::Showroom => showroom(&sc, f, tank),
        Kind::Spacewalk => spacewalk(&sc, f, tank),
        Kind::Throne => throne_room(&sc, f, tank),
        Kind::Orbit => orbit(&sc, f, tank),
        Kind::Rain => rain(&sc, f),
        Kind::Vertigo => vertigo(&sc, f),
        Kind::Roll => roll(&sc, f),
        Kind::Kaiju => kaiju(&sc, f),
        Kind::Movers => movers(&sc, f, tank),
        Kind::Funnel => funnel(&sc, f, tank),
        Kind::Spray => spray(&sc, f, tank),
    };
    rows.px
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_bump_draws_every_frame_at_every_scale() {
        for kind in Kind::ALL {
            for (w, h) in [(64, 48), (128, 96), (3, 2)] {
                for f in (0..kind.frames()).step_by(7) {
                    assert_eq!(picture(kind, f, w, h, 0.3).len(), w * h, "{kind:?} {f}");
                }
            }
        }
    }

    #[test]
    fn names_and_lengths() {
        assert_eq!(Kind::from_name("ident-tumble"), Some(Kind::Tumble));
        assert_eq!(Kind::from_name("orbit"), Some(Kind::Orbit));
        assert_eq!(Kind::from_name("nonsense"), None);
        assert!(Kind::IDENTS.iter().all(|k| (4.5..5.3).contains(&(k.frames() as f32 / FPS as f32)) && !k.is_homage()));
        assert!(Kind::HOMAGES.iter().all(|k| k.frames() == 10 * FPS && k.is_homage()));
        for (i, k) in Kind::ALL.iter().enumerate() {
            assert_eq!(k.index(), i);
        }
    }

    fn colors(px: &[Rgb]) -> usize {
        px.iter().collect::<std::collections::HashSet<_>>().len()
    }

    #[test]
    fn they_move_and_end_signed() {
        // Each frame isn't the last: something moves.
        for kind in Kind::ALL {
            let (a, b) = (picture(kind, 20, 64, 48, 0.3), picture(kind, 21, 64, 48, 0.3));
            assert_ne!(a, b, "{kind:?}");
            assert!(colors(&a) > 4, "{kind:?}");
        }
        // The idents end with the P signed: pee-yellow and the tv's red both there.
        for kind in Kind::IDENTS {
            let last = picture(kind, kind.frames() - 1, 64, 48, 0.3);
            assert!(last.iter().any(|c| c[0] > 180 && c[1] < 80 && c[2] < 80), "{kind:?}: the tv's red");
        }
        // The homages have the bug, and end with the tagline: white letters at the top.
        for kind in Kind::HOMAGES {
            let last = picture(kind, kind.frames() - 1, 64, 48, 0.3);
            assert!(last[3 * 64..8 * 64].iter().filter(|c| **c == WHITE).count() > 20, "{kind:?}");
        }
    }

    /// For looking at them: a sheet of every other half second of each, 3x, at 100% and 200%, into the folder `ISS_SHEETS` names.
    /// `cargo test --release -p pms --lib -- --ignored bump_sheets`.
    #[test]
    #[ignore]
    fn bump_sheets() {
        let Some(out) = std::env::var_os("ISS_SHEETS").map(std::path::PathBuf::from) else { return };
        for kind in Kind::ALL {
            for (w, h, scale) in [(64usize, 48usize, 3usize), (128, 96, 2)] {
                let picks: Vec<usize> = (0..kind.frames()).step_by(FPS / 2).collect();
                let per_row = 8;
                let rows_n = picks.len().div_ceil(per_row);
                let gap = 6;
                let (sw, sh) = (per_row * (w * scale + gap) + gap, rows_n * (h * scale + gap) + gap);
                let mut px = vec![24u8; sw * sh * 3];
                for (n, f) in picks.iter().enumerate() {
                    let pic = picture(kind, *f, w, h, 0.29);
                    let (ox, oy) = (gap + (n % per_row) * (w * scale + gap), gap + (n / per_row) * (h * scale + gap));
                    for y in 0..h * scale {
                        for x in 0..w * scale {
                            let at = ((oy + y) * sw + ox + x) * 3;
                            px[at..at + 3].copy_from_slice(&pic[(y / scale) * w + x / scale]);
                        }
                    }
                }
                let file = std::fs::File::create(out.join(format!("rust-{}-{w}x{h}.png", kind.name()))).unwrap();
                let mut e = png::Encoder::new(file, sw as u32, sh as u32);
                e.set_color(png::ColorType::Rgb);
                e.write_header().unwrap().write_image_data(&px).unwrap();
            }
        }
    }

    /// What each costs to draw, a frame, on this thread: its time and its cycles, at 100% and 200%.
    /// `cargo test --release -p pms --lib -- --ignored bump_costs --nocapture`.
    #[test]
    #[ignore]
    fn bump_costs() {
        use windows::Win32::System::{Threading::GetCurrentThread, WindowsProgramming::QueryThreadCycleTime};
        let cycles = || {
            let mut c = 0u64;
            let _ = unsafe { QueryThreadCycleTime(GetCurrentThread(), &mut c) };
            c
        };
        for (w, h) in [(64usize, 48usize), (128, 96)] {
            for kind in Kind::ALL {
                // Once through first, for the scenes that are made the first time they're wanted.
                let _ = picture(kind, 0, w, h, 0.29);
                let (began, c0) = (std::time::Instant::now(), cycles());
                let mut worst = 0u64;
                for f in 0..kind.frames() {
                    let c = cycles();
                    let _ = picture(kind, f, w, h, 0.29);
                    worst = worst.max(cycles() - c);
                }
                let n = kind.frames() as u64;
                println!("{w}x{h} {:18} {:6.2} ms a frame, {:6.2} M cycles a frame (worst {:6.2} M)", kind.name(), began.elapsed().as_secs_f64() * 1000.0 / n as f64, (cycles() - c0) as f64 / n as f64 / 1e6, worst as f64 / 1e6);
            }
        }
    }
}

