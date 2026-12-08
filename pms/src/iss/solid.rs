//! A tiny software 3D renderer, of the kind a 1985 music video was made with: boxes, flat shading with one light, a z-buffer,
//! clipping at the near plane, outlines where faces of an outlined thing meet, and balls (a drop, a puff, a flame) hidden by
//! what's nearer at their middle. Drawn at twice the screen's size and halved, so edges don't crawl. For Number One's bumps
//! (bumps.rs); after the design's Python prototype. No dependencies: nothing here but arithmetic.
//!
//! The scene's units are its own; the camera looks down +z with +y up. A face's texture, when it has one, is a function asked
//! for each pixel with its u and v (0 to 1 across the face) and its point in the thing's own space, before it was placed.
//!
//! On the Media Pimper's feed a frame can be drawn by the graphics card instead (gpu.rs): while the feed draws, a frame only
//! keeps what it's asked to do (`Op`), over its background, and has it all done at once by the graphics card when it's halved.
//! If the graphics card can't, solid does the same then: the same picture, but for an edge pixel here and there.

use super::bumps::Paint;

pub(crate) type Rgb = [u8; 3];
pub(crate) type V3 = [f32; 3];

pub(crate) fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

pub(crate) fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub(crate) fn mul(a: V3, k: f32) -> V3 {
    [a[0] * k, a[1] * k, a[2] * k]
}

pub(crate) fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub(crate) fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

pub(crate) fn norm(a: V3) -> V3 {
    let l = dot(a, a).sqrt();
    mul(a, if l > 0.0 { 1.0 / l } else { 1.0 })
}

pub(crate) fn lerp(a: V3, b: V3, t: f32) -> V3 {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

/// `p` turned about x, then y, then z.
pub(crate) fn turn(p: V3, rot: V3) -> V3 {
    let (c, s) = (rot[0].cos(), rot[0].sin());
    let p = [p[0], c * p[1] - s * p[2], s * p[1] + c * p[2]];
    let (c, s) = (rot[1].cos(), rot[1].sin());
    let p = [c * p[0] + s * p[2], p[1], -s * p[0] + c * p[2]];
    let (c, s) = (rot[2].cos(), rot[2].sin());
    [c * p[0] - s * p[1], s * p[0] + c * p[1], p[2]]
}

/// A color, `k` as bright (and no brighter than white).
pub(crate) fn shade(c: Rgb, k: f32) -> Rgb {
    c.map(|v| (f32::from(v) * k).clamp(0.0, 255.0) as u8)
}

/// From `a` to `b`, `t` of the way (held to 0..1).
pub(crate) fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let t = clamp01(t);
    std::array::from_fn(|i| (f32::from(a[i]) + (f32::from(b[i]) - f32::from(a[i])) * t) as u8)
}

pub(crate) fn clamp01(t: f32) -> f32 {
    t.clamp(0.0, 1.0)
}

/// Slow in, slow out, from 0 to 1.
pub(crate) fn ease(t: f32) -> f32 {
    let t = clamp01(t);
    t * t * (3.0 - 2.0 * t)
}

/// A number from 0 to 255 for `k`: the same every time, and nothing like its neighbours'. In place of a random number generator.
pub(crate) fn noise(k: &[i64]) -> i64 {
    let mut h: u32 = 2_166_136_261;
    for v in k {
        h = (h ^ (*v as u32)).wrapping_mul(16_777_619);
    }
    h ^= h >> 13;
    h = h.wrapping_mul(0x5BD1_E995);
    i64::from((h ^ (h >> 15)) & 255)
}

/// A hue, 0 to 1 round the wheel.
pub(crate) fn hue(h: f32) -> Rgb {
    let h = h.rem_euclid(1.0) * 6.0;
    let (i, f) = (h as usize, h.fract());
    let (up, down) = ((255.0 * f) as u8, (255.0 * (1.0 - f)) as u8);
    [[255, up, 0], [down, 255, 0], [0, 255, up], [0, down, 255], [up, 0, 255], [255, 0, down]][i.min(5)]
}

/// What a texture is told besides where on its face it is: the time in the bump, and what each bump's scenes need.
#[derive(Clone, Copy, Default)]
pub(crate) struct Ctx {
    /// Seconds into the bump, and its frame.
    pub t: f32,
    pub f: i64,
    /// How full the P is: the pee's level in its own units.
    pub fill: f32,
    /// When the TVs turn to PTV.
    pub wave: f32,
    /// How much of the stencil's been sprayed, and how far its paint has run.
    pub spray: f32,
    pub drips: f32,
    /// The falling P's shadow on the moon: where, and how big.
    pub shadow: Option<(f32, f32)>,
    /// How full the tank he carries is, 0 to 1.
    pub tank: f32,
    /// The light, where it isn't the one light from above (`LIGHT`): the skate park's, the Sun's and Earth's as the sky over it
    /// has them (moon.rs). Its own share of the light everywhere then, in place of what the drawing's given.
    pub light: Option<super::moon::Light>,
    /// Where the camera is, for a texture that reflects what's round it (money/interview.rs's `sheen`, Jetsung's jacket). The
    /// graphics card's faces know it already (gpu3d.hlsl's `Eye`).
    pub eye: V3,
    /// The skate park's global illumination, where the faces drawn begin with the park's own, in its order (skate/gi.rs): which
    /// bake's, its number (0, none). Each of those faces is lit by its lightmap.
    pub gi: u32,
    /// The light round what moves, from global illumination's probes (skate/gi.rs's `probe_at`): each of the six ways', on top of
    /// which a face has the Sun's and Earth's own (`lit3`).
    pub probe: Option<[[f32; 3]; 6]>,
    /// Lights that move, where there are any (`Lamps`): the skater's helmet lamps, the cars' head and tail lights. What's lit by
    /// its lightmap is lit by them too.
    pub lamps: Option<Lamps>,
}

/// Lights that move (skate/'s helmet lamps, its cars' head and tail lights): up to `SPOTS` spots, each a cone of light of its own
/// (`Spot`). They light what's lit and drawn where it stands (a face whose own space is the world's: the park's, the road's, the
/// outskirts'; not a body, nor anything moved into place), soft at each cone's edge, fading with how far it's gone and gone at its
/// reach. The graphics card lights its faces by the same numbers (gpu3d.rs's `draw_consts`, gpu3d.hlsl's `lamp_light`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Lamps {
    pub spots: [Spot; SPOTS],
    pub n: usize,
}

/// How many spots the lamps light by at once: the helmet's two and the nearest cars' heads and tails.
pub(crate) const SPOTS: usize = 24;

/// A spot: where it is, which way it points; its light, as bright as it lights what faces it square on from a metre off in its
/// middle (its color times its strength); how far it reaches; the cosines of the angle off its middle where its light ends and
/// where it's full; and how fast it fades with how far it's gone (as 1 / (1 + this times the distance squared)).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Spot {
    pub at: V3,
    pub way: V3,
    pub rgb: [f32; 3],
    pub reach: f32,
    pub edge: f32,
    pub full: f32,
    pub fall: f32,
}

impl Default for Lamps {
    fn default() -> Lamps {
        Lamps { spots: [Spot::default(); SPOTS], n: 0 }
    }
}

/// The helmet lamps' numbers: how far their light goes; the cos of the angle off its middle where it ends (25 degrees), and where
/// it's full (14); how fast it fades; how bright at its brightest (as a face is lit by day); its warm white.
pub(crate) const LAMP_REACH: f32 = 9.0;
pub(crate) const LAMP_EDGE: f32 = 0.906;
pub(crate) const LAMP_FULL: f32 = 0.97;
pub(crate) const LAMP_FALL: f32 = 0.16;
pub(crate) const LAMP_BRIGHT: f32 = 2.4;
pub(crate) const LAMP_WARM: [f32; 3] = [1.0, 0.86, 0.62];

fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Lamps {
    /// Another spot, if there's room.
    pub(crate) fn add(&mut self, s: Spot) {
        if self.n < SPOTS {
            self.spots[self.n] = s;
            self.n += 1;
        }
    }

    /// Their light at `p`, on a face facing `n`, in each of red, green and blue: of the spots in `mask` (a bit each, `reach`'s).
    #[inline]
    pub(crate) fn light(&self, p: V3, n: V3, mask: u32) -> [f32; 3] {
        let mut sum = [0.0f32; 3];
        let mut m = mask;
        while m != 0 {
            let s = &self.spots[m.trailing_zeros() as usize];
            m &= m - 1;
            let d = sub(p, s.at);
            let far2 = dot(d, d);
            if !(1e-6..s.reach * s.reach).contains(&far2) {
                continue;
            }
            let far = far2.sqrt();
            let dn = mul(d, 1.0 / far);
            let c = dot(dn, s.way);
            if c <= s.edge {
                continue;
            }
            let cone = smoothstep(s.edge, s.full, c);
            let facing = (-dot(n, dn)).max(0.0);
            let end = 1.0 - smoothstep(0.6 * s.reach, s.reach, far);
            let k = cone * facing * end / (1.0 + s.fall * far2);
            for (o, c) in sum.iter_mut().zip(s.rgb) {
                *o += c * k;
            }
        }
        sum
    }

    /// Which of them can light anything of `face` at all (a bit each; none, 0): the face lit and where it stands, in front of the
    /// spot and within its reach.
    pub(crate) fn reach(&self, face: &Face) -> u32 {
        if !face.mat.lit || face.obj != face.pts {
            return 0;
        }
        let mid = mul(face.pts.iter().fold([0.0; 3], |s, p| add(s, *p)), 0.25);
        let r = face.pts.iter().map(|p| dot(sub(*p, mid), sub(*p, mid))).fold(0.0f32, f32::max).sqrt();
        let mut mask = 0;
        for (i, s) in self.spots[..self.n].iter().enumerate() {
            let to = sub(s.at, mid);
            if dot(to, to).sqrt() - r < s.reach && dot(face.n, to) > -r {
                mask |= 1 << i;
            }
        }
        mask
    }
}

/// How lit a face facing `n` is (its color times this), `ambient` of the light everywhere and the rest as much as it faces the
/// light: `LIGHT`, or `ctx`'s Sun and Earth. The graphics card's faces are lit by the same (gpu3d.rs).
#[inline]
pub(crate) fn lit(n: V3, ambient: f32, ctx: &Ctx) -> f32 {
    match &ctx.light {
        None => ambient + (1.0 - ambient) * dot(n, LIGHT).max(0.0),
        Some(l) => l.ambient + (1.0 - l.ambient) * (l.sun.1 * dot(n, l.sun.0).max(0.0) + l.earth.1 * dot(n, l.earth.0).max(0.0)),
    }
}

/// As `lit`, in color: with global illumination's probe (`Ctx::probe`), the light round it from each way as much as it faces that
/// way, and the Sun's and Earth's own as global illumination has them (skate/gi.rs's `direct`, but nothing in their way); without
/// one, `lit` in each.
#[inline]
pub(crate) fn lit3(n: V3, ambient: f32, ctx: &Ctx) -> [f32; 3] {
    match (&ctx.probe, &ctx.light) {
        (Some(cube), Some(l)) => {
            let round = super::skate::gi::cubed(cube, n);
            let own = super::skate::gi::straight(l, n);
            round.map(|c| c + own)
        }
        _ => [lit(n, ambient, ctx); 3],
    }
}

/// How a face is lit, for each of its pixels: the same all over, in color; or by its lightmap (skate/gi.rs), a texel at a time.
#[derive(Clone, Copy)]
pub(crate) enum Shine<'a> {
    Flat([f32; 3]),
    Map(super::skate::gi::FaceLight<'a>),
}

/// A color as lit by `k`, in each of its three (and no brighter than white).
#[inline]
pub(crate) fn shade3(c: Rgb, k: [f32; 3]) -> Rgb {
    [0, 1, 2].map(|i| (f32::from(c[i]) * k[i]).clamp(0.0, 255.0) as u8)
}

/// A texture: asked with the bump's `Ctx`, its material's own two numbers, u, v, and the point in the thing's own space.
pub(crate) type Tex = fn(&Ctx, [i32; 2], f32, f32, V3) -> Rgb;

/// What a face is made of: a color, or a texture, lit by the light, or not (as bright as it is).
#[derive(Clone, Copy)]
pub(crate) struct Mat {
    pub color: Rgb,
    pub tex: Option<Tex>,
    pub lit: bool,
    pub param: [i32; 2],
}

pub(crate) const fn color(c: Rgb) -> Mat {
    Mat { color: c, tex: None, lit: true, param: [0, 0] }
}

pub(crate) const fn textured(t: Tex) -> Mat {
    Mat { color: [0, 0, 0], tex: Some(t), lit: true, param: [0, 0] }
}

impl Mat {
    pub(crate) const fn unlit(self) -> Mat {
        Mat { lit: false, ..self }
    }

    pub(crate) const fn with(self, param: [i32; 2]) -> Mat {
        Mat { param, ..self }
    }
}

/// A box's sides.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Side {
    Front,
    Back,
    Left,
    Right,
    Top,
    Bottom,
}

/// Each side: which way it faces, its corners (bit 0 is x's high end, 1 y's, 2 z's), and which side it is.
const SIDES: [(V3, [usize; 4], Side); 6] = [
    ([0.0, 0.0, -1.0], [0, 1, 3, 2], Side::Front),
    ([0.0, 0.0, 1.0], [5, 4, 6, 7], Side::Back),
    ([-1.0, 0.0, 0.0], [4, 0, 2, 6], Side::Left),
    ([1.0, 0.0, 0.0], [1, 5, 7, 3], Side::Right),
    ([0.0, 1.0, 0.0], [2, 3, 7, 6], Side::Top),
    ([0.0, -1.0, 0.0], [4, 5, 1, 0], Side::Bottom),
];
const UV: [[f32; 2]; 4] = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];

/// A face: its corners, which way it faces, what it's made of, its corners in its thing's own space, and which outlined face it
/// is (0, none).
#[derive(Clone, Copy)]
pub(crate) struct Face {
    pub pts: [V3; 4],
    pub n: V3,
    pub mat: Mat,
    pub obj: [V3; 4],
    pub id: u16,
}

pub(crate) type Mesh = Vec<Face>;

/// A box from `lo` to `hi`, each side of `mats` (None: no side there); outlined if `ids`.
pub(crate) fn cube(lo: V3, hi: V3, mats: impl Fn(Side) -> Option<Mat>, ids: bool) -> Mesh {
    let mut out = Vec::with_capacity(6);
    for (i, (n, idx, side)) in SIDES.iter().enumerate() {
        let Some(mat) = mats(*side) else { continue };
        let pts = idx.map(|c| [if c & 1 != 0 { hi[0] } else { lo[0] }, if c & 2 != 0 { hi[1] } else { lo[1] }, if c & 4 != 0 { hi[2] } else { lo[2] }]);
        out.push(Face { pts, n: *n, mat, obj: pts, id: if ids { i as u16 + 1 } else { 0 } });
    }
    out
}

/// Every side the same.
pub(crate) fn all(m: Mat) -> impl Fn(Side) -> Option<Mat> {
    move |_| Some(m)
}

/// One side one way, and the rest another.
pub(crate) fn one(side: Side, m: Mat, rest: Mat) -> impl Fn(Side) -> Option<Mat> {
    move |s| Some(if s == side { m } else { rest })
}

/// Only one side.
pub(crate) fn only(side: Side, m: Mat) -> impl Fn(Side) -> Option<Mat> {
    move |s| (s == side).then_some(m)
}

/// `mesh` scaled, turned and moved.
pub(crate) fn place(mesh: &[Face], scale: V3, rot: V3, at: V3) -> Mesh {
    mesh.iter().map(|f| Face { pts: f.pts.map(|p| add(turn([p[0] * scale[0], p[1] * scale[1], p[2] * scale[2]], rot), at)), n: turn(f.n, rot), ..*f }).collect()
}

/// `mesh` moved.
pub(crate) fn at(mesh: &[Face], to: V3) -> Mesh {
    place(mesh, [1.0; 3], [0.0; 3], to)
}

/// A camera at `eye`, looking at a target, with a field of view, for a picture `rw` by `rh`.
#[derive(Clone, Copy)]
pub(crate) struct Cam {
    eye: V3,
    f: V3,
    r: V3,
    u: V3,
    /// How far the picture is from the eye, in its pixels.
    pub big_f: f32,
    rw: f32,
    rh: f32,
}

impl Cam {
    pub(crate) fn new(eye: V3, target: V3, fov: f32, rw: usize, rh: usize) -> Cam {
        Cam::up(eye, target, [0.0, 1.0, 0.0], fov, rw, rh)
    }

    /// The same with its picture's up as near `up` as looking where it does lets it (a camera riding a ramp's wall, its up the
    /// wall's): the world's up if it's looking straight along `up`.
    pub(crate) fn up(eye: V3, target: V3, up: V3, fov: f32, rw: usize, rh: usize) -> Cam {
        let f = norm(sub(target, eye));
        let across = cross(up, f);
        let r = if dot(across, across) > 1e-8 { norm(across) } else { norm(cross([0.0, 1.0, 0.0], f)) };
        let u = cross(f, r);
        Cam { eye, f, r, u, big_f: (rh as f32 / 2.0) / (fov.to_radians() / 2.0).tan(), rw: rw as f32, rh: rh as f32 }
    }

    /// The same camera turned `a` radians about the way it looks, so that its picture turns as far clockwise: a Dutch angle, a
    /// chase camera banking with what it chases, a hand-held's roll.
    pub(crate) fn rolled(self, a: f32) -> Cam {
        let (c, s) = (a.cos(), a.sin());
        Cam { r: add(mul(self.r, c), mul(self.u, s)), u: sub(mul(self.u, c), mul(self.r, s)), ..self }
    }

    /// Where it is, which ways its picture's across, up and ahead, and how far the picture is from it in its pixels: for drawing
    /// what it sees on the graphics card (gpu3d.rs).
    pub(crate) fn basis(&self) -> (V3, V3, V3, V3, f32) {
        (self.eye, self.r, self.u, self.f, self.big_f)
    }

    /// The size of the picture it was made for.
    pub(crate) fn size(&self) -> (f32, f32) {
        (self.rw, self.rh)
    }

    /// A point, as the camera has it: across, up, and how far ahead.
    pub(crate) fn to(&self, p: V3) -> V3 {
        let d = sub(p, self.eye);
        [dot(d, self.r), dot(d, self.u), dot(d, self.f)]
    }

    fn project(&self, q: V3) -> V3 {
        [self.rw / 2.0 + q[0] / q[2] * self.big_f, self.rh / 2.0 - q[1] / q[2] * self.big_f, q[2]]
    }

    /// Where a point is in the picture, and how far.
    pub(crate) fn screen(&self, p: V3) -> V3 {
        self.project(self.to(p))
    }

    /// Which way the pixel (`x`, `y`) looks.
    pub(crate) fn ray(&self, x: usize, y: usize) -> V3 {
        let across = (x as f32 + 0.5 - self.rw / 2.0) / self.big_f;
        let up = (self.rh / 2.0 - y as f32 - 0.5) / self.big_f;
        norm(add(add(self.f, mul(self.r, across)), mul(self.u, up)))
    }
}

/// Nothing nearer than this is drawn.
pub(crate) const NEAR: f32 = 0.05;
/// The light, from above, to the left and in front.
pub(crate) const LIGHT: V3 = [-0.420_542, 0.747_631, -0.513_996];
const INK: Rgb = [0, 0, 0];

/// A picture being drawn, at twice the screen's size: its colors, how far each pixel's surface is, and which outlined face it is.
/// One the graphics card's to draw (gpu.rs) has only its background in `c`, and what it's been asked to do since in `ops`.
pub(crate) struct Frame {
    pub rw: usize,
    pub rh: usize,
    pub c: Vec<Rgb>,
    pub(crate) z: Vec<f32>,
    pub(crate) id: Vec<u16>,
    ops: Option<Vec<Op>>,
    /// The graphics card's to paint behind it all, itself, on a frame it draws: `c` is empty, then, unless solid has to draw it.
    paint: Option<Paint>,
}

/// What's behind everything in a frame: each pixel's color; and, for one the graphics card can paint itself (bumps.rs's `Paint`),
/// what it is.
pub(crate) trait Background {
    /// Each pixel of a picture `rw` by `rh`, a row after the one above, onto `out`.
    fn fill(&self, rw: usize, rh: usize, out: &mut Vec<Rgb>);

    fn paint(&self) -> Option<Paint> {
        None
    }
}

impl<F: Fn(usize, usize) -> Rgb> Background for F {
    fn fill(&self, rw: usize, rh: usize, out: &mut Vec<Rgb>) {
        for y in 0..rh {
            for x in 0..rw {
                out.push(self(x, y));
            }
        }
    }
}

/// A picture `rw` by `rh` of `bg`, a pixel at a time.
fn painted(rw: usize, rh: usize, bg: &impl Background) -> Vec<Rgb> {
    let mut c = Vec::with_capacity(rw * rh);
    super::gpu::background(|| bg.fill(rw, rh, &mut c));
    c
}

/// What a frame the graphics card draws is asked to do, in order: done all at once when it's halved, by the graphics card, or by
/// solid if it can't.
#[derive(Clone)]
pub(crate) enum Op {
    /// Faces as `cam` sees them, lit with `ambient` of the light everywhere, their textures told `ctx`.
    Draw { faces: Vec<Face>, cam: Cam, ambient: f32, ctx: Box<Ctx> },
    /// A round spot, `r` across from its middle (`x`, `y`), over everything; a ball's (`blob`) hidden if what's at the pixel its
    /// middle's in is nearer than it is (`hidden`: that pixel, and how far the ball is); and with `each`, each of its pixels hidden
    /// where what's there is nearer (the Sun's, `sun`).
    Spot { x: f32, y: f32, r: f32, col: Rgb, hidden: Option<(usize, usize, f32)>, each: bool },
    /// `col` where one outlined face meets another, `t` pixels thick.
    Outline { t: usize, col: Rgb },
    /// A pass over the whole picture.
    Effect(Effect),
}

/// What's done to a whole picture before it's halved, over what's drawn on it so far.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Effect {
    /// Seen through a fisheye (reel.rs's): the middle swollen, `k` of it, the corners as they were and darkened.
    Lens { k: f32 },
    /// A whip pan's blur: each pixel the average of the `px` up to it from the left.
    Smear { px: usize },
    /// A whip tilt's: each pixel the average of the `px` up to it from above.
    SmearDown { px: usize },
    /// The station's wall round a window (crib.rs's): outside a box with round corners, its middle at (`cx`, `cy`), `hw` and `hh`
    /// from there to its sides, its corners `r` round, a rim and then the wall's panels at the screen's scale `s`, a shade darker.
    Window { cx: f32, cy: f32, hw: f32, hh: f32, r: f32, s: f32, seam: Rgb, panel: Rgb },
    /// Fog of `col`, by how far each pixel's surface is (unflushed.rs's): thicker further off, `thick` of it a unit.
    Fog { thick: f32, col: Rgb },
    /// Spotlights' light in the dust they shine through, seen (skate/lamps.rs's helmet lamps): each pixel lit by as much of each
    /// beam as its way from the eye passes through before its surface, as a game's volumetric light is (`Haze`).
    Haze(Haze),
}

/// Spotlights' beams seen in the dust they light: the camera (where it is, which ways its picture's across, up and ahead, how
/// far its picture is in pixels), the beams (spots, as `Lamps` has them), and how thick the dust is (how much of a beam's light a
/// metre of it gives back toward the eye). Worked out for each pixel without steps (`beam_haze`): soft, no grain, brightest near
/// the lamp; the graphics card the same (gpu3d.hlsl's `beam_haze`).
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Haze {
    pub eye: V3,
    pub r: V3,
    pub u: V3,
    pub f: V3,
    pub big_f: f32,
    pub beams: [Spot; 2],
    pub thick: f32,
}

/// How much of spot `s`'s light a way from `o` along `d` (of length 1) gathers before `far`: the length of it inside the beam's
/// cone and short of its reach, each bit of it as bright as the light there falls off with how far it's come (the sum of
/// 1 / (1 + fall times the distance squared) along it, which has a closed form), soft at the cone's edge (as bright there as the
/// light is at the middle of what's inside) and fading toward its reach.
pub(crate) fn beam_haze(s: &Spot, o: V3, d: V3, far: f32) -> f32 {
    let co = sub(o, s.at);
    let (dw, cw, dc, cc) = (dot(d, s.way), dot(co, s.way), dot(d, co), dot(co, co));
    let k2 = s.edge * s.edge;
    // Inside the double cone where a t^2 + 2 b t + c >= 0; ahead of the lamp and short of its reach where 0 <= cw + t dw <= reach.
    let (a, b, c) = (dw * dw - k2, dw * cw - k2 * dc, cw * cw - k2 * cc);
    let big = 1e30f32;
    let mut pieces = [(0.0f32, -1.0f32); 2];
    if a.abs() < 1e-6 {
        if b.abs() < 1e-9 {
            return 0.0;
        }
        let r = -c / (2.0 * b);
        pieces[0] = if b > 0.0 { (r, big) } else { (-big, r) };
    } else {
        let disc = b * b - a * c;
        if disc < 0.0 {
            if a < 0.0 {
                return 0.0;
            }
            pieces[0] = (-big, big);
        } else {
            let q = disc.sqrt();
            let (r1, r2) = ((-b - q) / a, (-b + q) / a);
            let (lo, hi) = (r1.min(r2), r1.max(r2));
            if a < 0.0 {
                pieces[0] = (lo, hi);
            } else {
                pieces = [(-big, lo), (hi, big)];
            }
        }
    }
    let (mut from, mut to) = (0.0f32, far);
    if dw.abs() > 1e-6 {
        let (ta, tb) = (-cw / dw, (s.reach - cw) / dw);
        from = from.max(ta.min(tb));
        to = to.min(ta.max(tb));
    } else if !(0.0..=s.reach).contains(&cw) {
        return 0.0;
    }
    let k = (cc - dc * dc + 1.0 / s.fall).max(1e-6).sqrt();
    let mut sum = 0.0;
    for (p0, p1) in pieces {
        let (t0, t1) = (p0.max(from), p1.min(to));
        if t1 <= t0 {
            continue;
        }
        let gathered = (((t1 + dc) / k).atan() - ((t0 + dc) / k).atan()) / (s.fall * k);
        let mid = add(co, mul(d, 0.5 * (t0 + t1)));
        let dist = dot(mid, mid).sqrt().max(1e-4);
        let cone = smoothstep(s.edge, s.full, dot(mid, s.way) / dist);
        let end = 1.0 - smoothstep(0.6 * s.reach, s.reach, dist);
        sum += gathered * cone * end;
    }
    sum
}

impl Effect {
    /// Done to `fr`, by solid.
    fn apply(self, fr: &mut Frame) {
        let (rw, rh) = (fr.rw, fr.rh);
        match self {
            Effect::Lens { k } => {
                let (cx, cy) = (rw as f32 / 2.0, rh as f32 / 2.0);
                let r0 = cx.hypot(cy);
                let src = fr.c.clone();
                for y in 0..rh {
                    for x in 0..rw {
                        let (dx, dy) = ((x as f32 + 0.5 - cx) / r0, (y as f32 + 0.5 - cy) / r0);
                        let r2 = dx * dx + dy * dy;
                        let m = 1.0 - k + k * r2;
                        let (sx, sy) = ((cx + dx * m * r0) as i64, (cy + dy * m * r0) as i64);
                        let c = src[sy.clamp(0, rh as i64 - 1) as usize * rw + sx.clamp(0, rw as i64 - 1) as usize];
                        fr.c[y * rw + x] = shade(c, 1.0 - 0.55 * r2 * r2);
                    }
                }
            }
            Effect::Smear { px } => {
                let n = px.max(1);
                for y in 0..rh {
                    let row = &mut fr.c[y * rw..(y + 1) * rw];
                    let src = row.to_vec();
                    let mut sum = [0u32; 3];
                    for x in 0..src.len() {
                        for (k, s) in sum.iter_mut().enumerate() {
                            *s += u32::from(src[x][k]);
                            if x >= n {
                                *s -= u32::from(src[x - n][k]);
                            }
                        }
                        let over = (x + 1).min(n) as u32;
                        row[x] = sum.map(|s| (s / over) as u8);
                    }
                }
            }
            Effect::SmearDown { px } => {
                let n = px.max(1);
                let src = fr.c.clone();
                for x in 0..rw {
                    let mut sum = [0u32; 3];
                    for y in 0..rh {
                        for (k, s) in sum.iter_mut().enumerate() {
                            *s += u32::from(src[y * rw + x][k]);
                            if y >= n {
                                *s -= u32::from(src[(y - n) * rw + x][k]);
                            }
                        }
                        let over = (y + 1).min(n) as u32;
                        fr.c[y * rw + x] = sum.map(|s| (s / over) as u8);
                    }
                }
            }
            Effect::Window { cx, cy, hw, hh, r, s, seam, panel } => {
                for y in 0..rh {
                    for x in 0..rw {
                        let (dx, dy) = (((x as f32 + 0.5 - cx).abs() - (hw - r)).max(0.0), ((y as f32 + 0.5 - cy).abs() - (hh - r)).max(0.0));
                        let d = dx.hypot(dy) - r;
                        if d > 0.0 {
                            let c = if d < 3.0 * s {
                                [60, 62, 72]
                            } else if d < 7.0 * s {
                                [150, 152, 162]
                            } else if ((y as f32 / s) as i64 % 30) < 2 || ((x as f32 / s) as i64 % 44) < 2 {
                                seam
                            } else {
                                panel
                            };
                            fr.c[y * rw + x] = shade(c, 0.85);
                        }
                    }
                }
            }
            Effect::Fog { thick, col } => {
                for (c, z) in fr.c.iter_mut().zip(&fr.z) {
                    let k = 1.0 - (-z.min(40.0) * thick).exp();
                    *c = mix(*c, col, k);
                }
            }
            Effect::Haze(h) => {
                // Only where a beam can be in the picture: the box round each one's ends on it (all of it, if any of a beam's
                // behind the eye).
                let (mut x0, mut y0, mut x1, mut y1) = (rw as f32, rh as f32, 0.0f32, 0.0f32);
                for s in &h.beams {
                    let across = norm(if s.way[1].abs() < 0.95 { cross(s.way, [0.0, 1.0, 0.0]) } else { cross(s.way, [1.0, 0.0, 0.0]) });
                    let up = cross(across, s.way);
                    let wide = s.reach * (1.0 - s.edge * s.edge).sqrt() / s.edge;
                    let end = add(s.at, mul(s.way, s.reach));
                    let mut pts = vec![s.at];
                    pts.extend((0..8).map(|i| {
                        let a = i as f32 * std::f32::consts::TAU / 8.0;
                        add(end, add(mul(across, 1.09 * wide * a.cos()), mul(up, 1.09 * wide * a.sin())))
                    }));
                    for p in pts {
                        let q = sub(p, h.eye);
                        let z = dot(q, h.f);
                        if z < NEAR {
                            (x0, y0, x1, y1) = (0.0, 0.0, rw as f32, rh as f32);
                            continue;
                        }
                        let (x, y) = (rw as f32 / 2.0 + dot(q, h.r) / z * h.big_f, rh as f32 / 2.0 - dot(q, h.u) / z * h.big_f);
                        (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
                    }
                }
                let (xa, ya) = (x0.floor().max(0.0) as usize, y0.floor().max(0.0) as usize);
                let (xb, yb) = ((x1.ceil() as i64 + 1).clamp(0, rw as i64) as usize, (y1.ceil() as i64 + 1).clamp(0, rh as i64) as usize);
                for y in ya..yb {
                    for x in xa..xb {
                        let i = y * rw + x;
                        let d = norm(add(add(h.f, mul(h.r, (x as f32 + 0.5 - rw as f32 / 2.0) / h.big_f)), mul(h.u, (rh as f32 / 2.0 - y as f32 - 0.5) / h.big_f)));
                        let far = fr.z[i] / dot(d, h.f).max(1e-4);
                        let mut add_ = [0.0f32; 3];
                        for s in &h.beams {
                            let g = beam_haze(s, h.eye, d, far) * h.thick * 255.0;
                            for (o, c) in add_.iter_mut().zip(s.rgb) {
                                *o += c * g;
                            }
                        }
                        let p = &mut fr.c[i];
                        *p = std::array::from_fn(|k| (f32::from(p[k]) + add_[k]).min(255.0) as u8);
                    }
                }
            }
        }
    }
}

/// A corner, in the camera's space, with what's carried across the face: u, v, and the point in the thing's own space.
type Corner = (V3, [f32; 5]);

fn clip_near(poly: &[Corner]) -> Vec<Corner> {
    let mut out = Vec::with_capacity(poly.len() + 2);
    for i in 0..poly.len() {
        let ((p, a), (q, b)) = (poly[i], poly[(i + 1) % poly.len()]);
        let (pin, qin) = (p[2] >= NEAR, q[2] >= NEAR);
        if pin {
            out.push((p, a));
        }
        if pin != qin {
            let t = (NEAR - p[2]) / (q[2] - p[2]);
            out.push((lerp(p, q, t), std::array::from_fn(|j| a[j] + (b[j] - a[j]) * t)));
        }
    }
    out
}

impl Frame {
    /// A frame `rw` by `rh`, each pixel what `bg` says, with nothing in front of it: the graphics card's to draw, while the feed
    /// draws there (gpu.rs).
    pub(crate) fn new(rw: usize, rh: usize, bg: impl Background) -> Frame {
        let on_gpu = super::gpu::wanted();
        // One the graphics card can paint itself, it does.
        if on_gpu && let Some(paint) = bg.paint() {
            return Frame { rw, rh, c: Vec::new(), z: Vec::new(), id: Vec::new(), ops: Some(Vec::new()), paint: Some(paint) };
        }
        let c = painted(rw, rh, &bg);
        if on_gpu {
            return Frame { rw, rh, c, z: Vec::new(), id: Vec::new(), ops: Some(Vec::new()), paint: None };
        }
        Frame { rw, rh, c, z: vec![f32::MAX; rw * rh], id: vec![0; rw * rh], ops: None, paint: None }
    }

    /// A frame of these colors, distances and outlined faces, `rw` by `rh`: solid's to draw on.
    pub(crate) fn of(rw: usize, rh: usize, c: Vec<Rgb>, z: Vec<f32>, id: Vec<u16>) -> Frame {
        Frame { rw, rh, c, z, id, ops: None, paint: None }
    }

    /// What it's been asked to do over its background, if the graphics card's to draw it.
    pub(crate) fn ops(&self) -> Option<&[Op]> {
        self.ops.as_deref()
    }

    /// What the graphics card's to paint behind it, if it paints it itself (and `c` is empty).
    pub(crate) fn paint(&self) -> Option<Paint> {
        self.paint
    }

    /// Done by solid, as the graphics card would have done it.
    pub(crate) fn by_solid(&self) -> Frame {
        let c = match self.paint {
            Some(paint) => painted(self.rw, self.rh, &paint),
            None => self.c.clone(),
        };
        let mut fr = Frame { rw: self.rw, rh: self.rh, c, z: vec![f32::MAX; self.rw * self.rh], id: vec![0; self.rw * self.rh], ops: None, paint: None };
        for op in self.ops.iter().flatten() {
            match op {
                Op::Draw { faces, cam, ambient, ctx } => fr.draw(faces, cam, *ambient, ctx),
                Op::Spot { x, y, r, col, hidden, each } => {
                    if *each && let Some((_, _, z)) = hidden {
                        fr.disc_behind(*x, *y, *r, *col, *z);
                    } else if !hidden.is_some_and(|(hx, hy, z)| fr.z[hy * fr.rw + hx] < z) {
                        fr.disc(*x, *y, *r, *col);
                    }
                }
                Op::Outline { t, col } => fr.ink(*t, *col),
                Op::Effect(e) => e.apply(&mut fr),
            }
        }
        fr
    }

    /// `e` done to it, over what's drawn on it so far.
    pub(crate) fn effect(&mut self, e: Effect) {
        match &mut self.ops {
            Some(ops) => ops.push(Op::Effect(e)),
            None => e.apply(self),
        }
    }

    /// A triangle: its corners on the picture (x, y, and how far), what's carried across it, and how lit.
    #[allow(clippy::too_many_arguments)]
    #[allow(clippy::too_many_arguments)]
    fn tri(&mut self, p: [V3; 3], a: [[f32; 5]; 3], mat: &Mat, shine: Shine<'_>, id: u16, ctx: &Ctx, lamps: Option<(&Lamps, u32, V3)>) {
        let ([x0, y0, z0], [x1, y1, z1], [x2, y2, z2]) = (p[0], p[1], p[2]);
        let area = (x1 - x0) * (y2 - y0) - (x2 - x0) * (y1 - y0);
        if area.abs() < 1e-9 {
            return;
        }
        let ia = 1.0 / area;
        let minx = x0.min(x1).min(x2).floor().max(0.0) as usize;
        let maxx = (x0.max(x1).max(x2).floor()).min(self.rw as f32 - 1.0);
        let miny = y0.min(y1).min(y2).floor().max(0.0) as usize;
        let maxy = (y0.max(y1).max(y2).floor()).min(self.rh as f32 - 1.0);
        if maxx < 0.0 || maxy < 0.0 || minx as f32 > maxx || miny as f32 > maxy {
            return;
        }
        let (maxx, maxy) = (maxx as usize, maxy as usize);
        let (q0, q1, q2) = (1.0 / z0, 1.0 / z1, 1.0 / z2);
        let flat = match shine {
            Shine::Flat(k) => shade3(mat.color, k),
            Shine::Map(_) => mat.color,
        };
        let (a0, a1, a2) = (a[0].map(|v| v * q0), a[1].map(|v| v * q1), a[2].map(|v| v * q2));
        for py in miny..=maxy {
            let fy = py as f32 + 0.5;
            let row = py * self.rw;
            for px in minx..=maxx {
                let fx = px as f32 + 0.5;
                let w0 = ((x1 - fx) * (y2 - fy) - (x2 - fx) * (y1 - fy)) * ia;
                if w0 < 0.0 {
                    continue;
                }
                let w1 = ((x2 - fx) * (y0 - fy) - (x0 - fx) * (y2 - fy)) * ia;
                if w1 < 0.0 {
                    continue;
                }
                let w2 = 1.0 - w0 - w1;
                if w2 < 0.0 {
                    continue;
                }
                let z = 1.0 / (w0 * q0 + w1 * q1 + w2 * q2);
                let i = row + px;
                if z >= self.z[i] {
                    continue;
                }
                self.z[i] = z;
                if let Some((l, mask, n)) = &lamps {
                    // In the reach of lights that move: the light worked out here, theirs on top.
                    let at: [f32; 5] = std::array::from_fn(|j| (w0 * a0[j] + w1 * a1[j] + w2 * a2[j]) * z);
                    let c = mat.tex.map_or(mat.color, |tex| tex(ctx, mat.param, at[0], at[1], [at[2], at[3], at[4]]));
                    let k = match shine {
                        Shine::Flat(k) => k,
                        Shine::Map(map) => map.at(at[0], at[1]),
                    };
                    let more = l.light([at[2], at[3], at[4]], *n, *mask);
                    self.c[i] = shade3(c, [k[0] + more[0], k[1] + more[1], k[2] + more[2]]);
                    self.id[i] = id;
                    continue;
                }
                self.c[i] = match (mat.tex, shine) {
                    (None, Shine::Flat(_)) => flat,
                    (Some(tex), Shine::Flat(k)) => {
                        let at: [f32; 5] = std::array::from_fn(|j| (w0 * a0[j] + w1 * a1[j] + w2 * a2[j]) * z);
                        shade3(tex(ctx, mat.param, at[0], at[1], [at[2], at[3], at[4]]), k)
                    }
                    (tex, Shine::Map(map)) => {
                        let at: [f32; 5] = std::array::from_fn(|j| (w0 * a0[j] + w1 * a1[j] + w2 * a2[j]) * z);
                        let c = tex.map_or(mat.color, |tex| tex(ctx, mat.param, at[0], at[1], [at[2], at[3], at[4]]));
                        shade3(c, map.at(at[0], at[1]))
                    }
                };
                self.id[i] = id;
            }
        }
    }

    /// Draws `faces` as `cam` sees them, lit by the light with `ambient` of it everywhere.
    pub(crate) fn draw(&mut self, faces: &[Face], cam: &Cam, ambient: f32, ctx: &Ctx) {
        #[cfg(test)]
        super::gpu::seen(faces);
        // While PTV's feed draws (fine.rs), a texture with a twin drawn for its size is drawn in that (bumps.rs's `fine_twin`).
        let fine = super::fine::fine();
        let mat_of = |face: &Face| if fine { Mat { tex: face.mat.tex.map(super::bumps::fine_twin), ..face.mat } } else { face.mat };
        if let Some(ops) = &mut self.ops {
            let faces = if fine { faces.iter().map(|f| Face { mat: mat_of(f), ..*f }).collect() } else { faces.to_vec() };
            ops.push(Op::Draw { faces, cam: *cam, ambient, ctx: Box::new(*ctx) });
            return;
        }
        // The park's global illumination, if it's asked for: the faces drawn begin with the park's, in its order.
        let gi = if ctx.gi != 0 { super::skate::gi::current() } else { None };
        for (i, face) in faces.iter().enumerate() {
            if dot(face.n, sub(face.pts[0], cam.eye)) >= 0.0 {
                continue;
            }
            if gi.as_ref().is_some_and(|g| g.hidden(i)) {
                continue;
            }
            let mat = mat_of(face);
            let face = &Face { mat, ..*face };
            let shine = match (face.mat.lit, gi.as_ref().and_then(|g| g.face(i))) {
                (true, Some(map)) => Shine::Map(map),
                (true, None) => Shine::Flat(lit3(face.n, ambient, ctx)),
                // A lamp's head, its lamp off by day.
                (false, _) if gi.as_ref().is_some_and(|g| g.dark(i)) => Shine::Flat([super::skate::gi::OFF_GLOW; 3]),
                (false, _) => Shine::Flat([1.0; 3]),
            };
            let corners: Vec<Corner> = (0..4).map(|i| (cam.to(face.pts[i]), [UV[i][0], UV[i][1], face.obj[i][0], face.obj[i][1], face.obj[i][2]])).collect();
            let poly = clip_near(&corners);
            if poly.len() < 3 {
                continue;
            }
            let sp: Vec<V3> = poly.iter().map(|(q, _)| cam.project(*q)).collect();
            let lamps = ctx.lamps.as_ref().map(|l| (l, l.reach(face), face.n)).filter(|(_, mask, _)| *mask != 0);
            for i in 1..poly.len() - 1 {
                self.tri([sp[0], sp[i], sp[i + 1]], [poly[0].1, poly[i].1, poly[i + 1].1], &face.mat, shine, face.id, ctx, lamps);
            }
        }
    }

    /// Ink where one outlined face meets another, or what isn't outlined: `s` (the display's scale) times two pixels thick, so
    /// one at the screen's size at 100%.
    pub(crate) fn outline(&mut self, s: f32) {
        self.outline_in(s, INK);
    }

    /// `col` where one outlined face meets another, or what isn't outlined, `t` pixels thick.
    fn ink(&mut self, t: usize, col: Rgb) {
        let (rw, rh) = (self.rw, self.rh);
        let mut edge = Vec::new();
        for y in 0..rh.saturating_sub(1) {
            for x in 0..rw.saturating_sub(1) {
                let i = y * rw + x;
                if self.id[i] != self.id[i + 1] || self.id[i] != self.id[i + rw] {
                    edge.push(i);
                }
            }
        }
        for i in edge {
            let (x0, y0) = (i % rw, i / rw);
            for dy in 0..t.min(rh - y0) {
                for dx in 0..t.min(rw - x0) {
                    self.c[(y0 + dy) * rw + x0 + dx] = col;
                }
            }
        }
    }

    /// A round spot, `r` across from its middle, over everything.
    pub(crate) fn disc(&mut self, cx: f32, cy: f32, r: f32, col: Rgb) {
        if let Some(ops) = &mut self.ops {
            ops.push(Op::Spot { x: cx, y: cy, r, col, hidden: None, each: false });
            return;
        }
        self.disc_behind(cx, cy, r, col, f32::MIN);
    }

    /// `disc`'s pixels but those where what's drawn is nearer than `z`.
    fn disc_behind(&mut self, cx: f32, cy: f32, r: f32, col: Rgb, z: f32) {
        let y0 = (cy - r).floor().max(0.0) as usize;
        let y1 = ((cy + r).floor() as i64 + 2).clamp(0, self.rh as i64) as usize;
        let x0 = (cx - r).floor().max(0.0) as usize;
        let x1 = ((cx + r).floor() as i64 + 2).clamp(0, self.rw as i64) as usize;
        for y in y0..y1 {
            for x in x0..x1 {
                let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
                if dx * dx + dy * dy <= r * r && self.z[y * self.rw + x] >= z {
                    self.c[y * self.rw + x] = col;
                }
            }
        }
    }

    /// A ball (a drop, a puff, a flame) at `p`, `r` across, hidden by whatever's nearer at its middle; and not drawn behind the camera.
    pub(crate) fn blob(&mut self, cam: &Cam, p: V3, r: f32, col: Rgb) {
        let q = cam.to(p);
        if q[2] < NEAR {
            return;
        }
        let [x, y, z] = cam.project(q);
        let middle = (x >= 0.0 && y >= 0.0 && (x as usize) < self.rw && (y as usize) < self.rh).then_some((x as usize, y as usize, z));
        let r = (r / z * cam.big_f).max(0.7);
        if let Some(ops) = &mut self.ops {
            ops.push(Op::Spot { x, y, r, col, hidden: middle, each: false });
            return;
        }
        if middle.is_some_and(|(mx, my, z)| self.z[my * self.rw + mx] < z) {
            return;
        }
        self.disc(x, y, r, col);
    }

    /// The Sun (or anything as far off): a ball at `p`, `r` across, each of its pixels hidden where what's drawn there is nearer, so
    /// that what stands in front of it cuts into it (and the lens's flare can tell how much of it's seen, flare.rs's `shown`).
    pub(crate) fn sun(&mut self, cam: &Cam, p: V3, r: f32, col: Rgb) {
        let q = cam.to(p);
        if q[2] < NEAR {
            return;
        }
        let [x, y, z] = cam.project(q);
        let r = (r / z * cam.big_f).max(0.7);
        if let Some(ops) = &mut self.ops {
            ops.push(Op::Spot { x, y, r, col, hidden: Some((0, 0, z)), each: true });
            return;
        }
        self.disc_behind(x, y, r, col, z);
    }

    /// The picture at half its size, each pixel the four it was: what's shown. One the graphics card's to draw is drawn now: by
    /// it, or by solid if it can't.
    pub(crate) fn halved(&self, w: usize, h: usize) -> Vec<Rgb> {
        if self.ops.is_some() {
            if let Some(px) = super::gpu::halved(self, w, h) {
                return px;
            }
            return self.by_solid().halved(w, h);
        }
        let mut out = Vec::with_capacity(w * h);
        for y in 0..h {
            for x in 0..w {
                let i = (y * 2).min(self.rh - 1) * self.rw + (x * 2).min(self.rw - 1);
                let (right, below) = (usize::from(x * 2 + 1 < self.rw), if y * 2 + 1 < self.rh { self.rw } else { 0 });
                let p = [self.c[i], self.c[i + right], self.c[i + below], self.c[i + below + right]];
                out.push(std::array::from_fn(|k| ((p.iter().map(|c| u32::from(c[k])).sum::<u32>()) / 4) as u8));
            }
        }
        out
    }
}

// --- A blueprint's wireframe --------------------------------------------------------------------------------------------------

impl Frame {
    /// Draws `faces` all in `col`, unlit, each an outlined face of its own: with `outline_in` after, every edge that's seen, and
    /// none that's hidden, as a blueprint's wireframe.
    pub(crate) fn draw_wire(&mut self, faces: &[Face], cam: &Cam, col: Rgb) {
        let wire: Mesh = faces.iter().enumerate().map(|(i, f)| Face { mat: color(col).unlit(), id: (i % 65_000) as u16 + 1, ..*f }).collect();
        self.draw(&wire, cam, 1.0, &Ctx::default());
    }

    /// As `outline`, in `col`: white on blue, for a blueprint.
    pub(crate) fn outline_in(&mut self, s: f32, col: Rgb) {
        let t = ((2.0 * s).round() as usize).max(1);
        match &mut self.ops {
            Some(ops) => ops.push(Op::Outline { t, col }),
            None => self.ink(t, col),
        }
    }
}

#[cfg(test)]
mod wire_tests {
    use super::*;

    #[test]
    fn a_wireframe_is_its_edges_and_not_its_hidden_ones() {
        let cam = Cam::new([1.5, 1.2, -3.0], [0.0, 0.0, 0.0], 45.0, 64, 48);
        let blue = [20, 60, 150];
        let mut fr = Frame::new(64, 48, |_, _| blue);
        fr.draw_wire(&cube([-0.5, -0.5, -0.5], [0.5, 0.5, 0.5], all(color([0, 0, 0])), false), &cam, blue);
        fr.outline_in(1.0, [255, 255, 255]);
        let white = fr.c.iter().filter(|c| **c == [255, 255, 255]).count();
        assert!(white > 40 && fr.c.iter().all(|c| *c == blue || *c == [255, 255, 255]), "{white}");
        assert!(fr.c.iter().zip(&fr.z).any(|(c, z)| *c == blue && *z < f32::MAX), "inside its faces, the blue");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: Rgb = [200, 32, 42];

    fn frame() -> Frame {
        Frame::new(64, 48, |_, _| [0, 0, 255])
    }

    fn unit_box(m: Mat, ids: bool) -> Mesh {
        cube([-0.5, -0.5, -0.5], [0.5, 0.5, 0.5], all(m), ids)
    }

    #[test]
    fn a_box_seen_from_the_front_is_its_color() {
        let mut fr = frame();
        let cam = Cam::new([0.0, 0.0, -3.0], [0.0, 0.0, 0.0], 45.0, 64, 48);
        fr.draw(&unit_box(color(RED).unlit(), false), &cam, 1.0, &Ctx::default());
        assert_eq!(fr.c[24 * 64 + 32], RED, "its middle");
        assert_eq!(fr.c[0], [0, 0, 255], "and the background round it");
        // Lit, its front faces away from the light a little: darker than it is, but not black.
        let mut lit = frame();
        lit.draw(&unit_box(color(RED), false), &cam, 0.6, &Ctx::default());
        let c = lit.c[24 * 64 + 32];
        assert!(c[0] < RED[0] && c[0] > 100, "{c:?}");
    }

    #[test]
    fn nearer_hides_further() {
        let mut fr = frame();
        let cam = Cam::new([0.0, 0.0, -3.0], [0.0, 0.0, 0.0], 45.0, 64, 48);
        let far = at(&unit_box(color([0, 255, 0]).unlit(), false), [0.0, 0.0, 2.0]);
        let near = unit_box(color(RED).unlit(), false);
        fr.draw(&near, &cam, 1.0, &Ctx::default());
        fr.draw(&far, &cam, 1.0, &Ctx::default());
        assert_eq!(fr.c[24 * 64 + 32], RED, "drawn after, but further");
    }

    #[test]
    fn the_near_plane_cuts_and_nothing_behind_the_camera_is_drawn() {
        // A box behind the camera: nothing.
        let cam = Cam::new([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 45.0, 64, 48);
        let mut fr = frame();
        fr.draw(&at(&unit_box(color(RED).unlit(), false), [0.0, 0.0, -3.0]), &cam, 1.0, &Ctx::default());
        fr.blob(&cam, [0.0, 0.0, -2.0], 0.5, RED);
        assert!(fr.c.iter().all(|c| *c == [0, 0, 255]));
        // A floor running from behind the camera to far ahead: cut at the near plane, and what's in front of it drawn.
        let mut fr = frame();
        let floor = cube([-5.0, -1.1, -5.0], [5.0, -1.0, 20.0], only(Side::Top, color(RED).unlit()), false);
        fr.draw(&floor, &cam, 1.0, &Ctx::default());
        assert_eq!(fr.c[47 * 64 + 32], RED, "the floor right under us");
        assert_eq!(fr.c[0], [0, 0, 255], "and the sky");
        assert!(fr.z.iter().all(|z| *z >= NEAR), "nothing nearer than the near plane");
        // Corners on both sides of it come back on the plane.
        let cut = clip_near(&[([0.0, 0.0, -1.0], [0.0; 5]), ([1.0, 0.0, 1.0], [1.0; 5]), ([0.0, 1.0, 1.0], [1.0; 5])]);
        assert_eq!(cut.len(), 4);
        assert!(cut.iter().all(|(p, _)| p[2] >= NEAR - 1e-6));
    }

    #[test]
    fn outlines_are_where_outlined_faces_meet() {
        let cam = Cam::new([1.5, 1.2, -3.0], [0.0, 0.0, 0.0], 45.0, 64, 48);
        let mut plain = frame();
        plain.draw(&unit_box(color(RED).unlit(), false), &cam, 1.0, &Ctx::default());
        plain.outline(1.0);
        assert!(plain.c.iter().all(|c| *c != INK), "nothing outlined, no ink");
        let mut inked = frame();
        inked.draw(&unit_box(color(RED).unlit(), true), &cam, 1.0, &Ctx::default());
        inked.outline(1.0);
        let ink = inked.c.iter().filter(|c| **c == INK).count();
        assert!(ink > 40, "round it, and between its faces: {ink}");
        let mut thick = frame();
        thick.draw(&unit_box(color(RED).unlit(), true), &cam, 1.0, &Ctx::default());
        thick.outline(2.0);
        assert!(thick.c.iter().filter(|c| **c == INK).count() > ink, "thicker at a bigger scale");
    }

    #[test]
    fn a_texture_is_asked_with_its_own_point() {
        fn halves(_: &Ctx, _: [i32; 2], _u: f32, _v: f32, o: V3) -> Rgb {
            if o[0] < 0.0 { [255, 0, 0] } else { [0, 255, 0] }
        }
        let mut fr = frame();
        let cam = Cam::new([0.0, 0.0, -3.0], [0.0, 0.0, 0.0], 45.0, 64, 48);
        // Moved and turned half round: its own left is on our right.
        fr.draw(&place(&unit_box(textured(halves).unlit(), false), [1.0; 3], [0.0, std::f32::consts::PI, 0.0], [0.0; 3]), &cam, 1.0, &Ctx::default());
        assert_eq!(fr.c[24 * 64 + 26], [0, 255, 0]);
        assert_eq!(fr.c[24 * 64 + 38], [255, 0, 0]);
    }

    #[test]
    fn a_rolled_camera_turns_the_picture() {
        let cam = || Cam::new([0.0, 0.0, -3.0], [0.0, 0.0, 0.0], 45.0, 64, 48);
        let above = [0.0, 0.5, 0.0];
        assert_eq!(cam().rolled(0.0).screen(above), cam().screen(above), "by nothing, the same camera");
        let (up, down) = (cam().screen(above), cam().rolled(std::f32::consts::PI).screen(above));
        assert!(up[1] < 24.0 && down[1] > 24.0 && (up[1] - 24.0 + (down[1] - 24.0)).abs() < 1e-3, "half round, what was up is down: {up:?} {down:?}");
        // A quarter round clockwise: what was above the middle is to its right.
        let right = cam().rolled(std::f32::consts::FRAC_PI_2).screen(above);
        assert!(right[0] > 40.0 && (right[1] - 24.0).abs() < 1e-3, "{right:?}");
    }

    #[test]
    fn halving_averages_four() {
        let mut fr = Frame::new(4, 2, |x, _| if x % 2 == 0 { [0, 0, 0] } else { [200, 100, 50] });
        fr.disc(-10.0, -10.0, 1.0, RED);
        assert_eq!(fr.halved(2, 1), [[100, 50, 25], [100, 50, 25]]);
        assert_eq!(noise(&[1, 2]), noise(&[1, 2]));
        assert_ne!((0..20).map(|i| noise(&[i])).collect::<Vec<_>>(), vec![noise(&[0]); 20]);
        assert_eq!(hue(0.0), [255, 0, 0]);
    }
}
