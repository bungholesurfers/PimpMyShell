//! A tiny software 3D renderer, of the kind a 1985 music video was made with: boxes, flat shading with one light, a z-buffer,
//! clipping at the near plane, outlines where faces of an outlined thing meet, and balls (a drop, a puff, a flame) hidden by
//! what's nearer at their middle. Drawn at twice the screen's size and halved, so edges don't crawl. Made for Number One's bumps
//! (pms's iss/bumps.rs). Nothing here but arithmetic.
//!
//! The scene's units are its own; the camera looks down +z with +y up. A face's texture, when it has one, is a function asked
//! for each pixel with its u and v (0 to 1 across the face) and its point in the thing's own space, before it was placed.
//!
//! On the Media Pimper's feed a frame can be drawn by the graphics card instead (card.rs): while the feed draws, a frame only
//! keeps what it's asked to do (`Op`), over its background, and has it all done at once by the graphics card when it's halved.
//! If the graphics card can't, solid does the same then: the same picture, but for an edge pixel here and there.

use std::cell::Cell;

use crate::gpu3d::Backdrop;
use crate::light::{self, FaceLight, Light, cubed, straight};

pub type Rgb = [u8; 3];
pub type V3 = [f32; 3];

#[inline]
pub fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

#[inline]
pub fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

#[inline]
pub fn mul(a: V3, k: f32) -> V3 {
    [a[0] * k, a[1] * k, a[2] * k]
}

#[inline]
pub fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[inline]
pub fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

#[inline]
pub fn norm(a: V3) -> V3 {
    let l = dot(a, a).sqrt();
    mul(a, if l > 0.0 { 1.0 / l } else { 1.0 })
}

#[inline]
pub fn lerp(a: V3, b: V3, t: f32) -> V3 {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

/// `p` turned about x, then y, then z.
#[inline]
pub fn turn(p: V3, rot: V3) -> V3 {
    let (c, s) = (rot[0].cos(), rot[0].sin());
    let p = [p[0], c * p[1] - s * p[2], s * p[1] + c * p[2]];
    let (c, s) = (rot[1].cos(), rot[1].sin());
    let p = [c * p[0] + s * p[2], p[1], -s * p[0] + c * p[2]];
    let (c, s) = (rot[2].cos(), rot[2].sin());
    [c * p[0] - s * p[1], s * p[0] + c * p[1], p[2]]
}

/// A color, `k` as bright (and no brighter than white).
#[inline]
pub fn shade(c: Rgb, k: f32) -> Rgb {
    c.map(|v| (f32::from(v) * k).clamp(0.0, 255.0) as u8)
}

/// From `a` to `b`, `t` of the way (held to 0..1).
#[inline]
pub fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let t = clamp01(t);
    std::array::from_fn(|i| (f32::from(a[i]) + (f32::from(b[i]) - f32::from(a[i])) * t) as u8)
}

#[inline]
pub fn clamp01(t: f32) -> f32 {
    t.clamp(0.0, 1.0)
}

/// Slow in, slow out, from 0 to 1.
#[inline]
pub fn ease(t: f32) -> f32 {
    let t = clamp01(t);
    t * t * (3.0 - 2.0 * t)
}

/// A number from 0 to 255 for `k`: the same every time, and nothing like its neighbours'. In place of a random number generator.
#[inline]
pub fn noise(k: &[i64]) -> i64 {
    let mut h: u32 = 2_166_136_261;
    for v in k {
        h = (h ^ (*v as u32)).wrapping_mul(16_777_619);
    }
    h ^= h >> 13;
    h = h.wrapping_mul(0x5BD1_E995);
    i64::from((h ^ (h >> 15)) & 255)
}

/// A hue, 0 to 1 round the wheel.
#[inline]
pub fn hue(h: f32) -> Rgb {
    let h = h.rem_euclid(1.0) * 6.0;
    let (i, f) = (h as usize, h.fract());
    let (up, down) = ((255.0 * f) as u8, (255.0 * (1.0 - f)) as u8);
    [[255, up, 0], [down, 255, 0], [0, 255, up], [0, down, 255], [up, 0, 255], [255, 0, down]][i.min(5)]
}

/// What a texture is told besides where on its face it is: the time in the bump, and what each bump's scenes need.
#[derive(Clone, Copy, Default)]
pub struct Ctx {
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
    pub light: Option<Light>,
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
pub struct Lamps {
    pub spots: [Spot; SPOTS],
    pub n: usize,
}

/// How many spots the lamps light by at once: the helmet's two and the nearest cars' heads and tails.
pub const SPOTS: usize = 24;

/// A spot: where it is, which way it points; its light, as bright as it lights what faces it square on from a metre off in its
/// middle (its color times its strength); how far it reaches; the cosines of the angle off its middle where its light ends and
/// where it's full; and how fast it fades with how far it's gone (as 1 / (1 + this times the distance squared)).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spot {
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
pub const LAMP_REACH: f32 = 9.0;
pub const LAMP_EDGE: f32 = 0.906;
pub const LAMP_FULL: f32 = 0.97;
pub const LAMP_FALL: f32 = 0.16;
pub const LAMP_BRIGHT: f32 = 2.4;
pub const LAMP_WARM: [f32; 3] = [1.0, 0.86, 0.62];

fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Lamps {
    /// Another spot, if there's room.
    #[inline]
    pub fn add(&mut self, s: Spot) {
        if self.n < SPOTS {
            self.spots[self.n] = s;
            self.n += 1;
        }
    }

    /// Their light at `p`, on a face facing `n`, in each of red, green and blue: of the spots in `mask` (a bit each, `reach`'s).
    #[inline]
    pub fn light(&self, p: V3, n: V3, mask: u32) -> [f32; 3] {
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
            // Out of its cone, known without a root: most points a narrow spot's mask lets through are.
            let along = dot(d, s.way);
            if along * along.abs() <= s.edge * s.edge.abs() * far2 {
                continue;
            }
            let far = far2.sqrt();
            let dn = mul(d, 1.0 / far);
            let c = along / far;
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

    /// Their light at `p` onto a probe's six ways (`cube`, as `lit3` takes it): each spot's that reaches `p` in its cone, onto the
    /// ways it comes from, as much as it comes from each. So a body standing at `p` (a person, a mouse: not drawn where it stands,
    /// which `reach` leaves out) is lit by them, its faces toward a spot the more.
    pub fn onto(&self, p: V3, cube: &mut [[f32; 3]; 6]) {
        for s in &self.spots[..self.n] {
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
            let k = smoothstep(s.edge, s.full, c) * (1.0 - smoothstep(0.6 * s.reach, s.reach, far)) / (1.0 + s.fall * far2);
            // The way back to the spot, onto each of the six it's toward.
            let from = [-dn[0], dn[0], -dn[1], dn[1], -dn[2], dn[2]];
            for (way, w) in cube.iter_mut().zip(from) {
                if w > 0.0 {
                    for (o, l) in way.iter_mut().zip(s.rgb) {
                        *o += l * k * w;
                    }
                }
            }
        }
    }

    /// Which of them can light anything of `face` at all (a bit each; none, 0): the face lit and where it stands, in front of the
    /// spot and within its reach.
    pub fn reach(&self, face: &Face) -> u32 {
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
pub fn lit(n: V3, ambient: f32, ctx: &Ctx) -> f32 {
    match &ctx.light {
        None => ambient + (1.0 - ambient) * dot(n, LIGHT).max(0.0),
        Some(l) => l.ambient + (1.0 - l.ambient) * (l.sun.1 * dot(n, l.sun.0).max(0.0) + l.earth.1 * dot(n, l.earth.0).max(0.0)),
    }
}

/// As `lit`, in color: with global illumination's probe (`Ctx::probe`), the light round it from each way as much as it faces that
/// way, and the Sun's and Earth's own as global illumination has them (skate/gi.rs's `direct`, but nothing in their way); without
/// one, `lit` in each.
#[inline]
pub fn lit3(n: V3, ambient: f32, ctx: &Ctx) -> [f32; 3] {
    match (&ctx.probe, &ctx.light) {
        (Some(cube), Some(l)) => {
            let round = cubed(cube, n);
            let own = straight(l, n);
            round.map(|c| c + own)
        }
        // A probe and nothing else: a body lit by a bake that isn't the park's (money/musical), or by a cube made of spots'.
        (Some(cube), None) => cubed(cube, n),
        _ => [lit(n, ambient, ctx); 3],
    }
}

/// How a face is lit, for each of its pixels: the same all over, in color; or by its lightmap (skate/gi.rs), a texel at a time.
#[derive(Clone, Copy)]
pub enum Shine<'a> {
    Flat([f32; 3]),
    Map(FaceLight<'a>),
}

/// What a face's pixels take besides its color, texture and light (`Takes`), worked out once for the face: its color from a
/// sheet's rectangle (and whether as LEDs); its light from the lightmap sheet's tile; its normal bent (its own, the ways it
/// leans across u and v) and the light round it.
#[derive(Clone, Copy)]
struct Taking<'a> {
    pic: Option<(&'a Sheet, [usize; 4], bool)>,
    light: Option<(&'a Sheet, [usize; 4])>,
    bent: Option<(V3, V3, V3, Rig)>,
}

impl<'a> Taking<'a> {
    /// What `face` takes of `sheets` and of the light round it (`rig`, asked only if it's bent); none, if nothing.
    fn of(face: &Face, sheets: &Sheets<'a>, rig: impl FnOnce() -> Rig) -> Option<Taking<'a>> {
        let rect = param_rect(face.mat.param);
        let t = match face.mat.takes {
            Takes::Plain => return None,
            Takes::Shows { sheet, dots } => Taking { pic: sheets.get(usize::from(sheet)).copied().flatten().map(|s| (s, rect, dots)), light: None, bent: None },
            Takes::Mapped if face.mat.lit => Taking { pic: None, light: sheets[LIGHT_SHEET].map(|s| (s, rect)), bent: None },
            Takes::Bent(_) if face.mat.lit => {
                let (tu, tv) = bend_of(face);
                Taking { pic: None, light: None, bent: Some((face.n, tu, tv, rig())) }
            }
            Takes::Mapped | Takes::Bent(_) => return None,
        };
        (t.pic.is_some() || t.light.is_some() || t.bent.is_some()).then_some(t)
    }
}

/// A color as lit by `k`, in each of its three (and no brighter than white).
#[inline]
pub fn shade3(c: Rgb, k: [f32; 3]) -> Rgb {
    [0, 1, 2].map(|i| (f32::from(c[i]) * k[i]).clamp(0.0, 255.0) as u8)
}

/// A texture: asked with the bump's `Ctx`, its material's own two numbers, u, v, and the point in the thing's own space.
pub type Tex = fn(&Ctx, [i32; 2], f32, f32, V3) -> Rgb;

/// What a face is made of: a color, or a texture, lit by the light, or not (as bright as it is); and how it takes its light, or
/// its color, besides (`Takes`).
#[derive(Clone, Copy)]
pub struct Mat {
    pub color: Rgb,
    pub tex: Option<Tex>,
    pub lit: bool,
    pub param: [i32; 2],
    pub takes: Takes,
}

#[inline]
pub const fn color(c: Rgb) -> Mat {
    Mat { color: c, tex: None, lit: true, param: [0, 0], takes: Takes::Plain }
}

#[inline]
pub const fn textured(t: Tex) -> Mat {
    Mat { color: [0, 0, 0], tex: Some(t), lit: true, param: [0, 0], takes: Takes::Plain }
}

impl Mat {
    #[inline]
    pub const fn unlit(self) -> Mat {
        Mat { lit: false, ..self }
    }

    #[inline]
    pub const fn with(self, param: [i32; 2]) -> Mat {
        Mat { param, ..self }
    }

    /// Lit as if it were round (`Takes::Bent`): its normal bent toward its edges as far as `bulge` says, across its u and its v.
    #[inline]
    pub const fn bent(self, bulge: [f32; 2]) -> Mat {
        Mat { takes: Takes::Bent(bulge), ..self }
    }

    /// Lit by the lightmap sheet (`LIGHT_SHEET`), its tile there `tile` (its first texel across and down, how many each way).
    #[inline]
    pub const fn mapped(self, tile: [u16; 4]) -> Mat {
        Mat { takes: Takes::Mapped, param: rect_param(tile), ..self }
    }

    /// Its color sheet `sheet`'s, from its rectangle `rect` there (its first texel across and down, how many each way): with
    /// `dots`, each texel an LED.
    #[inline]
    pub const fn shows(self, sheet: u8, rect: [u16; 4], dots: bool) -> Mat {
        Mat { takes: Takes::Shows { sheet, dots }, param: rect_param(rect), ..self }
    }
}

/// A rectangle of a sheet's texels as a material's two numbers: where across and down its first is, then how many each way,
/// sixteen bits each.
const fn rect_param(r: [u16; 4]) -> [i32; 2] {
    [r[0] as i32 | (r[1] as i32) << 16, r[2] as i32 | (r[3] as i32) << 16]
}

/// `rect_param` the other way about.
#[inline]
pub fn param_rect(p: [i32; 2]) -> [usize; 4] {
    [(p[0] & 0xFFFF) as usize, ((p[0] >> 16) & 0xFFFF) as usize, (p[1] & 0xFFFF) as usize, ((p[1] >> 16) & 0xFFFF) as usize]
}

/// How a face takes its light and color, besides as its normal, its color and its texture have them all over it (`Plain`).
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Takes {
    #[default]
    Plain,
    /// Lit as if it were round, a ball's or a sausage's facet: at each point its normal's bent toward the face's edges, as far
    /// across its u and its v as these say (twice the tangent of half the angle between it and the facets beside it), so that the
    /// light runs on smooth from one facet to the next and only the outline's left with corners. A ball's six facets round take
    /// 2 tan(30 degrees), 1.15. It takes the draw's light as `Rig` has it, worked out for each pixel.
    Bent([f32; 2]),
    /// Lit by the lightmap sheet (`LIGHT_SHEET`), between the four texels nearest, never past its tile (its material's numbers,
    /// `rect_param`): u across it, v down it. A face the stage's bake lights.
    Mapped,
    /// Its color sheet `sheet`'s, from the rectangle its material's numbers say (`rect_param`): u across it, v up it (its top row
    /// first in the sheet), the texel each pixel's in; lit as the face is. With `dots`, each texel an LED: a dot of its color with
    /// round corners, `LED_DOT` of the texel, and `LED_GAP` round it.
    Shows { sheet: u8, dots: bool },
}

/// An LED's dot, as much of its pitch as it takes each way, and how round its corners are (of its half); and the dark between.
pub const LED_DOT: f32 = 0.8;
pub const LED_ROUND: f32 = 0.45;
pub const LED_GAP: Rgb = [6, 6, 8];

/// How many sheets a draw can have, and which is the lightmap's (`Takes::Mapped`).
pub const SHEETS: usize = 3;
pub const LIGHT_SHEET: usize = 2;
/// A lightmap's light as a sheet keeps it: this times 65535 is as much as it holds.
pub const SHEET_LIGHT: f32 = 4.0;

/// A picture faces take their color or light from (`Takes`): `w` by `h` texels, a row after another from the top, sixteen bits
/// a channel (a color's 0 to 255 as 257 times it, a light's as `SHEET_LIGHT` is 65535). Each draw is given its sheets; the
/// graphics card keeps its copy of one till its `stamp` changes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sheet {
    pub stamp: u64,
    pub w: usize,
    pub h: usize,
    pub px: Vec<[u16; 4]>,
}

/// A draw's sheets, by number (`SHEETS`): none, where it has none.
pub type Sheets<'a> = [Option<&'a Sheet>; SHEETS];

impl Sheet {
    /// A picture `w` by `h` of these colors, a row after another from the top.
    pub fn of_colors(stamp: u64, w: usize, h: usize, px: impl IntoIterator<Item = Rgb>) -> Sheet {
        let mut px: Vec<[u16; 4]> = px.into_iter().take(w * h).map(|c| [0, 1, 2, 0].map(|i| if i < 3 { u16::from(c[i]) * 257 } else { 0 })).collect();
        px.resize(w * h, [0; 4]);
        Sheet { stamp, w, h, px }
    }

    /// A lightmap `w` by `h` of this light (1, a white face as lit as it gets), a row after another.
    pub fn of_light(stamp: u64, w: usize, h: usize, light: &[[f32; 3]]) -> Sheet {
        let to16 = |k: f32| ((k / SHEET_LIGHT).clamp(0.0, 1.0) * 65535.0).round() as u16;
        let mut px: Vec<[u16; 4]> = light.iter().take(w * h).map(|k| [to16(k[0]), to16(k[1]), to16(k[2]), 0]).collect();
        px.resize(w * h, [0; 4]);
        Sheet { stamp, w, h, px }
    }

    fn texel(&self, x: usize, y: usize) -> [u16; 4] {
        self.px.get(y.min(self.h.saturating_sub(1)) * self.w + x.min(self.w.saturating_sub(1))).copied().unwrap_or_default()
    }

    /// The color at (`x`, `y`).
    #[inline]
    pub fn color(&self, x: usize, y: usize) -> Rgb {
        let t = self.texel(x, y);
        [(t[0] >> 8) as u8, (t[1] >> 8) as u8, (t[2] >> 8) as u8]
    }

    /// The light at (`x`, `y`).
    fn light(&self, x: usize, y: usize) -> [f32; 3] {
        let t = self.texel(x, y);
        [0, 1, 2].map(|i| f32::from(t[i]) / 65535.0 * SHEET_LIGHT)
    }

    /// What a face showing `rect` of it (`Takes::Shows`) shows at (`u`, `v`): with `dots`, as an LED wall has it.
    #[inline]
    pub fn shown(&self, rect: [usize; 4], u: f32, v: f32, dots: bool) -> Rgb {
        let (fx, fy) = (u.clamp(0.0, 0.99999) * rect[2] as f32, (1.0 - v).clamp(0.0, 0.99999) * rect[3] as f32);
        let (x, y) = (fx as usize, fy as usize);
        if dots {
            // How far from the dot's middle, each way, as a share of the dot's half; out past its rounded corners, the dark.
            let half = LED_DOT / 2.0;
            let (dx, dy) = (((fx - x as f32 - 0.5).abs() / half), ((fy - y as f32 - 0.5).abs() / half));
            let (ex, ey) = ((dx - (1.0 - LED_ROUND)).max(0.0), (dy - (1.0 - LED_ROUND)).max(0.0));
            if dx > 1.0 || dy > 1.0 || ex * ex + ey * ey > LED_ROUND * LED_ROUND {
                return LED_GAP;
            }
        }
        self.color(rect[0] + x, rect[1] + y)
    }

    /// The light on a face lit by its tile `rect` of it (`Takes::Mapped`) at (`u`, `v`): between the four texels nearest, never
    /// past the tile's edge (as skate/gi.rs's `FaceLight::at`).
    #[inline]
    pub fn lit_at(&self, rect: [usize; 4], u: f32, v: f32) -> [f32; 3] {
        let (w, h) = (rect[2].max(1), rect[3].max(1));
        let x = (u.clamp(0.0, 1.0) * w as f32 - 0.5).clamp(0.0, (w - 1) as f32);
        let y = (v.clamp(0.0, 1.0) * h as f32 - 0.5).clamp(0.0, (h - 1) as f32);
        let (x0, y0) = (x as usize, y as usize);
        let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
        let (kx, ky) = (x - x0 as f32, y - y0 as f32);
        let at = |x: usize, y: usize| self.light(rect[0] + x, rect[1] + y);
        let (p, q, r, s) = (at(x0, y0), at(x1, y0), at(x0, y1), at(x1, y1));
        std::array::from_fn(|c| (p[c] * (1.0 - kx) + q[c] * kx) * (1.0 - ky) + (r[c] * (1.0 - kx) + s[c] * kx) * ky)
    }
}

/// The light round a draw as a bent face (`Takes::Bent`) takes it at each of its points: from each of six ways, as a probe has
/// it, and from up to two ways straight on (the one light from above, or the Sun and Earth), each as bright as its number. The
/// same as `lit3` has it, for any normal: the graphics card's bent faces are lit by the same numbers (gpu3d.hlsl's `rigged`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rig {
    pub cube: [[f32; 3]; 6],
    pub keys: [(V3, f32); 2],
}

impl Rig {
    /// The light on a face facing `n`.
    #[inline]
    pub fn at(&self, n: V3) -> [f32; 3] {
        let round = cubed(&self.cube, n);
        let own: f32 = self.keys.iter().map(|(d, k)| k * dot(n, *d).max(0.0)).sum();
        round.map(|c| c + own)
    }
}

/// The light round a draw with `ambient` of it everywhere and `ctx`'s, as `lit3` has it, as a `Rig`.
pub fn rig(ambient: f32, ctx: &Ctx) -> Rig {
    let even = |k: f32| [[k; 3]; 6];
    match (&ctx.probe, &ctx.light) {
        (Some(cube), Some(l)) => {
            // `straight` is the Sun's and Earth's light, each as much as a face faces it: how bright each is, from what it gives a
            // face square to each (where they're near one way, as one).
            let (a, b) = (straight(l, l.sun.0), straight(l, l.earth.0));
            let c = dot(l.sun.0, l.earth.0).max(0.0);
            let keys = if c < 0.999 { [(l.sun.0, (a - c * b) / (1.0 - c * c)), (l.earth.0, (b - c * a) / (1.0 - c * c))] } else { [(l.sun.0, a), (l.earth.0, 0.0)] };
            Rig { cube: *cube, keys }
        }
        (Some(cube), None) => Rig { cube: *cube, keys: [([0.0, 1.0, 0.0], 0.0); 2] },
        (None, Some(l)) => Rig { cube: even(l.ambient), keys: [(l.sun.0, (1.0 - l.ambient) * l.sun.1), (l.earth.0, (1.0 - l.ambient) * l.earth.1)] },
        (None, None) => Rig { cube: even(ambient), keys: [(LIGHT, 1.0 - ambient), ([0.0, 1.0, 0.0], 0.0)] },
    }
}

/// A bent face's normal at (`u`, `v`): its own (`n`), leaned toward its edges by `tu` across its u and `tv` across its v (each its
/// way along the face, as long as its bulge).
#[inline]
pub fn bent_normal(n: V3, tu: V3, tv: V3, u: f32, v: f32) -> V3 {
    norm(add(n, add(mul(tu, u - 0.5), mul(tv, v - 0.5))))
}

/// The ways a bent face leans its normal (`bent_normal`), as long as its bulges: its u's way (from its first corner to its
/// second, square to its normal) and its v's (square to both, toward its last corner). Nothing, for a face that isn't bent.
#[inline]
pub fn bend_of(f: &Face) -> (V3, V3) {
    let Takes::Bent([bu, bv]) = f.mat.takes else { return ([0.0; 3], [0.0; 3]) };
    let n = f.n;
    let along = sub(f.pts[1], f.pts[0]);
    let t = norm(sub(along, mul(n, dot(along, n))));
    let mut b = cross(n, t);
    if dot(b, sub(f.pts[3], f.pts[0])) < 0.0 {
        b = mul(b, -1.0);
    }
    (mul(t, bu), mul(b, bv))
}

/// A box's sides.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Side {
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
pub struct Face {
    pub pts: [V3; 4],
    pub n: V3,
    pub mat: Mat,
    pub obj: [V3; 4],
    pub id: u16,
}

pub type Mesh = Vec<Face>;

/// What a texture's drawn with in place of itself: another, or itself.
pub type Twin = fn(Tex) -> Tex;

impl Face {
    /// The same, its texture what `twin` has in place of it.
    pub fn twinned(&self, twin: Twin) -> Face {
        Face { mat: Mat { tex: self.mat.tex.map(twin), ..self.mat }, ..*self }
    }
}

thread_local! {
    /// What textures are drawn with in place of themselves on this thread now (`with_twins`), if they're not drawn as they are.
    static TWINS: Cell<Option<Twin>> = const { Cell::new(None) };
}

/// `draw`, with each texture drawn as the one `twin` has in place of it: a feed's, a texture with a twin drawn for its size.
pub fn with_twins<T>(twin: Twin, draw: impl FnOnce() -> T) -> T {
    let was = TWINS.replace(Some(twin));
    let out = draw();
    TWINS.set(was);
    out
}

/// Whether textures are drawn with their twins on this thread now.
fn finely() -> bool {
    TWINS.get().is_some()
}

/// Faces that are the same in every picture of a place (the skate park's): handed to the graphics card once and kept there, and on
/// the processor, looked past a run of them at a time where none of a run can be seen.
pub struct Fixed {
    faces: Mesh,
    /// The same as the feed draws them, their textures' twins in place of them: none, where they're drawn only one way (`only`).
    fine: Mesh,
    /// Each run of `RUN` faces, as a ball round all of them.
    balls: Vec<(V3, f32)>,
}

/// How many faces are looked past at once. (What's built together is together in the mesh, so a run's all in one place.)
const RUN: usize = 24;
/// A run as big round as this is of the ground, or as good as.
const WHOLE: f32 = 40.0;

impl Fixed {
    /// `faces`, fixed; `twin` is what the feed draws each of their textures with (`with_twins`).
    pub fn of(faces: Mesh, twin: Twin) -> Fixed {
        let fine = faces.iter().map(|f| f.twinned(twin)).collect();
        Fixed { balls: Self::balls(&faces), faces, fine }
    }

    /// `faces`, fixed, for drawing only as they are, for the feed or for sets but not both: kept once.
    pub fn only(faces: Mesh) -> Fixed {
        Fixed { balls: Self::balls(&faces), faces, fine: Vec::new() }
    }

    fn balls(faces: &[Face]) -> Vec<(V3, f32)> {
        faces
            .chunks(RUN)
            .map(|run| {
                let pts = || run.iter().flat_map(|f| f.pts);
                let (lo, hi) = pts().fold(([f32::MAX; 3], [f32::MIN; 3]), |(lo, hi), p| (std::array::from_fn(|k| f32::min(lo[k], p[k])), std::array::from_fn(|k| f32::max(hi[k], p[k]))));
                let mid = mul(add(lo, hi), 0.5);
                (mid, pts().map(|p| { let d = sub(p, mid); dot(d, d).sqrt() }).fold(0.0, f32::max))
            })
            .collect()
    }

    /// How far along from `a` to `b` (0 to 1) the first of its faces is that the line between them goes through, if one is.
    pub fn first_hit(&self, a: V3, b: V3) -> Option<f32> {
        let d = sub(b, a);
        let long = dot(d, d).max(1e-12);
        let mut best: Option<f32> = None;
        for (run, (mid, r)) in self.faces.chunks(RUN).zip(&self.balls) {
            // How near the line comes to the run's middle.
            let to = sub(*mid, a);
            let off = sub(to, mul(d, (dot(to, d) / long).clamp(0.0, 1.0)));
            if dot(off, off) > r * r {
                continue;
            }
            for f in run {
                let n = norm(cross(sub(f.pts[1], f.pts[0]), sub(f.pts[2], f.pts[0])));
                let across = dot(n, d);
                if across.abs() < 1e-7 {
                    continue;
                }
                let s = dot(n, sub(f.pts[0], a)) / across;
                if !(0.0..=1.0).contains(&s) || best.is_some_and(|b| b <= s) {
                    continue;
                }
                let p = add(a, mul(d, s));
                // Inside the face: on the same side of each of its edges.
                let sides: [f32; 4] = std::array::from_fn(|i| dot(n, cross(sub(f.pts[(i + 1) % 4], f.pts[i]), sub(p, f.pts[i]))));
                if sides.iter().all(|v| *v >= -1e-5) || sides.iter().all(|v| *v <= 1e-5) {
                    best = Some(s);
                }
            }
        }
        best
    }

    /// Its faces as the feed draws them, or as a set does.
    pub fn of_the(&self, fine: bool) -> &[Face] {
        if fine && !self.fine.is_empty() { &self.fine } else { &self.faces }
    }
}

impl std::ops::Deref for Fixed {
    type Target = [Face];

    fn deref(&self) -> &[Face] {
        &self.faces
    }
}

/// A box from `lo` to `hi`, each side of `mats` (None: no side there); outlined if `ids`.
pub fn cube(lo: V3, hi: V3, mats: impl Fn(Side) -> Option<Mat>, ids: bool) -> Mesh {
    let mut out = Vec::with_capacity(6);
    for (i, (n, idx, side)) in SIDES.iter().enumerate() {
        let Some(mat) = mats(*side) else { continue };
        let pts = idx.map(|c| [if c & 1 != 0 { hi[0] } else { lo[0] }, if c & 2 != 0 { hi[1] } else { lo[1] }, if c & 4 != 0 { hi[2] } else { lo[2] }]);
        out.push(Face { pts, n: *n, mat, obj: pts, id: if ids { i as u16 + 1 } else { 0 } });
    }
    out
}

/// Every side the same.
#[inline]
pub fn all(m: Mat) -> impl Fn(Side) -> Option<Mat> {
    move |_| Some(m)
}

/// One side one way, and the rest another.
#[inline]
pub fn one(side: Side, m: Mat, rest: Mat) -> impl Fn(Side) -> Option<Mat> {
    move |s| Some(if s == side { m } else { rest })
}

/// Only one side.
#[inline]
pub fn only(side: Side, m: Mat) -> impl Fn(Side) -> Option<Mat> {
    move |s| (s == side).then_some(m)
}

/// `mesh` scaled, turned and moved.
pub fn place(mesh: &[Face], scale: V3, rot: V3, at: V3) -> Mesh {
    mesh.iter().map(|f| Face { pts: f.pts.map(|p| add(turn([p[0] * scale[0], p[1] * scale[1], p[2] * scale[2]], rot), at)), n: turn(f.n, rot), ..*f }).collect()
}

/// `mesh` moved.
pub fn at(mesh: &[Face], to: V3) -> Mesh {
    place(mesh, [1.0; 3], [0.0; 3], to)
}

/// A camera at `eye`, looking at a target, with a field of view, for a picture `rw` by `rh`.
#[derive(Clone, Copy)]
pub struct Cam {
    eye: V3,
    f: V3,
    r: V3,
    u: V3,
    /// How far the picture is from the eye, in its pixels.
    pub big_f: f32,
    rw: f32,
    rh: f32,
    /// How far all of the picture's moved over, in its pixels (`nudged`).
    over: [f32; 2],
}

impl Cam {
    pub fn new(eye: V3, target: V3, fov: f32, rw: usize, rh: usize) -> Cam {
        Cam::up(eye, target, [0.0, 1.0, 0.0], fov, rw, rh)
    }

    /// The same with its picture's up as near `up` as looking where it does lets it (a camera riding a ramp's wall, its up the
    /// wall's): the world's up if it's looking straight along `up`.
    pub fn up(eye: V3, target: V3, up: V3, fov: f32, rw: usize, rh: usize) -> Cam {
        let f = norm(sub(target, eye));
        let across = cross(up, f);
        let r = if dot(across, across) > 1e-8 { norm(across) } else { norm(cross([0.0, 1.0, 0.0], f)) };
        let u = cross(f, r);
        Cam { eye, f, r, u, big_f: (rh as f32 / 2.0) / (fov.to_radians() / 2.0).tan(), rw: rw as f32, rh: rh as f32, over: [0.0; 2] }
    }

    /// The same camera, for a picture `rw` by `rh`: as much of the scene across its height in it.
    pub fn sized(self, rw: usize, rh: usize) -> Cam {
        let k = rh as f32 / self.rh.max(1.0);
        Cam { big_f: self.big_f * k, rw: rw as f32, rh: rh as f32, ..self }
    }

    /// The same camera turned `a` radians about the way it looks, so that its picture turns as far clockwise: a Dutch angle, a
    /// chase camera banking with what it chases, a hand-held's roll.
    pub fn rolled(self, a: f32) -> Cam {
        let (c, s) = (a.cos(), a.sin());
        Cam { r: add(mul(self.r, c), mul(self.u, s)), u: sub(mul(self.u, c), mul(self.r, s)), ..self }
    }

    /// The same camera, all that the processor draws with it `x` of a pixel further right and `y` further down: four pictures, each a quarter
    /// of a pixel off its own way, are one of twice the size, as somebody each could draw them.
    pub fn nudged(self, x: f32, y: f32) -> Cam {
        Cam { over: [x, y], ..self }
    }

    /// Where it is, which ways its picture's across, up and ahead, and how far the picture is from it in its pixels: for drawing
    /// what it sees on the graphics card (gpu3d.rs).
    #[inline]
    pub fn basis(&self) -> (V3, V3, V3, V3, f32) {
        (self.eye, self.r, self.u, self.f, self.big_f)
    }

    /// The size of the picture it was made for.
    #[inline]
    pub fn size(&self) -> (f32, f32) {
        (self.rw, self.rh)
    }

    /// A point, as the camera has it: across, up, and how far ahead.
    #[inline]
    pub fn to(&self, p: V3) -> V3 {
        let d = sub(p, self.eye);
        [dot(d, self.r), dot(d, self.u), dot(d, self.f)]
    }

    fn project(&self, q: V3) -> V3 {
        [self.rw / 2.0 + q[0] / q[2] * self.big_f + self.over[0], self.rh / 2.0 - q[1] / q[2] * self.big_f + self.over[1], q[2]]
    }

    /// Where a point is in the picture, and how far.
    #[inline]
    pub fn screen(&self, p: V3) -> V3 {
        self.project(self.to(p))
    }

    /// Which way the pixel (`x`, `y`) looks.
    #[inline]
    pub fn ray(&self, x: usize, y: usize) -> V3 {
        let across = (x as f32 + 0.5 - self.rw / 2.0) / self.big_f;
        let up = (self.rh / 2.0 - y as f32 - 0.5) / self.big_f;
        norm(add(add(self.f, mul(self.r, across)), mul(self.u, up)))
    }
}

/// Nothing nearer than this is drawn.
pub const NEAR: f32 = 0.05;
/// The light, from above, to the left and in front.
pub const LIGHT: V3 = [-0.420_542, 0.747_631, -0.513_996];
const INK: Rgb = [0, 0, 0];

/// A picture being drawn, at twice the screen's size: its colors, how far each pixel's surface is, and which outlined face it is.
/// One the graphics card's to draw (card.rs) has only its background in `c`, and what it's been asked to do since in `ops`.
pub struct Frame {
    pub rw: usize,
    pub rh: usize,
    pub c: Vec<Rgb>,
    pub z: Vec<f32>,
    pub id: Vec<u16>,
    ops: Option<Vec<Op>>,
    /// What the graphics card's to paint behind it all, itself, on a frame it draws: `c` is empty, then.
    painter: Option<Box<dyn Painter>>,
}

/// What's behind everything in a frame: each pixel's color; and, for one the graphics card can paint itself, what paints it.
pub trait Background {
    /// Each pixel of a picture `rw` by `rh`, a row after the one above, onto `out`.
    fn fill(&self, rw: usize, rh: usize, out: &mut Vec<Rgb>);

    fn painter(&self) -> Option<Box<dyn Painter>> {
        None
    }
}

/// A background the graphics card can paint as well as the processor, the same (PTV's: bumps.rs's `Paint`).
pub trait Painter {
    /// Each pixel of a picture `rw` by `rh` by the processor, a row after the one above, onto `out`. Given how far off what's in
    /// front of each is (`z`; none of them, if it's empty), those with something there may be left black.
    fn fill_open(&self, rw: usize, rh: usize, z: &[f32], out: &mut Vec<Rgb>);

    /// What the program's `backdrop` is told, to paint it on the graphics card; and whether it samples the program's maps.
    fn on_card(&self) -> (Backdrop, bool);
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
    crate::card::background(|| bg.fill(rw, rh, &mut c));
    c
}

/// What a frame the graphics card draws is asked to do, in order: done all at once when it's halved, by the graphics card, or by
/// solid if it can't.
#[derive(Clone)]
#[allow(clippy::large_enum_variant)]
pub enum Op {
    /// Faces as `cam` sees them, lit with `ambient` of the light everywhere, their textures told `ctx`.
    Draw { faces: Vec<Face>, cam: Cam, ambient: f32, ctx: Box<Ctx> },
    /// The same of what's fixed, as the feed has it or not (`fine`).
    Fixed { what: &'static Fixed, fine: bool, cam: Cam, ambient: f32, ctx: Box<Ctx> },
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
#[allow(clippy::large_enum_variant)]
pub enum Effect {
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
    /// As `Haze`, for a rig's worth of beams (`Beams`: an arena's), worked out a square of pixels at a time.
    Beams(Beams),
    /// Bodies' shadows on what's drawn so far (`Shades`).
    Shades(Shades),
}

/// How many lights and bodies a picture's shadows are cast from at once (`Shades`), and how many limbs all of them come to: the
/// skaters', and the rails' and floodlights' masts near the camera.
pub const CASTS: usize = 28;
pub const LIMBS: usize = 284;
/// The power that makes a picture's numbers of light: what's left of a shadowed pixel's light, as light, raised to one over it, is
/// what's left of its numbers.
pub const SHADE_GAMMA: f32 = 2.2;

/// Bodies' shadows on what's drawn so far (skate/shade.rs's): each of up to `CASTS` (`n` of them) a light and a body that hides
/// some of it (`Cast`), the body in limbs as the light sees it (`limbs`, `nl` of them); each pixel darkened by as much of each
/// light's share of the light round the body (as light, not a picture's numbers) as the limbs hide of it there, what's left as a
/// picture has it (`SHADE_GAMMA`), never below `floor` of what it was. The camera as
/// `Haze` has it. Worked out once a square of `block` by `block` pixels, through the nearest of them (the picture's halved after);
/// each cast only where its shadow can be (`shade_box`). The graphics card the same (gpu3d.hlsl's effect 8).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Shades {
    pub eye: V3,
    pub r: V3,
    pub u: V3,
    pub f: V3,
    pub big_f: f32,
    pub floor: f32,
    pub block: usize,
    pub casts: [Cast; CASTS],
    pub n: usize,
    pub limbs: [Limb; LIMBS],
    pub nl: usize,
}

/// A light and a body that hides some of it: a lamp at `at` (`point`), its head `size` from its middle to its edge; or a light as
/// far off as the Sun, `at` the way to it, `size` how far across it looks from its middle to its edge (as a tangent). The light's
/// picture of the body: `ex` across it and `ey` up, `ez` the way from the lamp toward the body, or toward the light. How much of the
/// light round the body is this light's (`share`); its limbs, `count` from the `first`; a circle round them in the light's picture
/// (`round`: one end of its spine and how far round that, `spine` its other end; a long body's, a rail's, is a capsule along it), how
/// far from the light its nearest is (`depth`, as `Limb` has it) and how far past that its shadow
/// goes (`reach`); and a box round all its shadow can be on (its least and most corners). Whether the body's drawn in what its shadow
/// falls on (`drawn`: a rail, and not somebody drawn after it), so that it's none on the body itself.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Cast {
    pub at: V3,
    pub point: bool,
    pub size: f32,
    pub ex: V3,
    pub ey: V3,
    pub ez: V3,
    pub share: f32,
    pub first: usize,
    pub count: usize,
    pub round: [f32; 3],
    pub spine: [f32; 2],
    pub depth: f32,
    pub reach: f32,
    pub space: [V3; 2],
    pub drawn: bool,
}

/// A limb as a light sees it: from `a` to `b` in the light's picture, `r` round that (a capsule's), and how far each end is from the
/// light (`da`, `db`): a lamp's, along its `ez` (and its picture's in tangents, so many metres across for each metre along); the Sun's,
/// metres away from it. How far its middle is (`depth`).
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Limb {
    pub a: [f32; 2],
    pub b: [f32; 2],
    pub r: f32,
    pub da: f32,
    pub db: f32,
}

impl Limb {
    /// How far its middle is from the light.
    pub fn depth(&self) -> f32 {
        (self.da + self.db) / 2.0
    }
}

impl Cast {
    /// Where `p` is in the light's picture, and how far from the light.
    #[inline]
    pub fn seen(&self, p: V3) -> ([f32; 2], f32) {
        if self.point {
            let v = sub(p, self.at);
            let along = dot(v, self.ez);
            let k = 1.0 / along.max(1e-3);
            ([dot(v, self.ex) * k, dot(v, self.ey) * k], along)
        } else {
            ([dot(p, self.ex), dot(p, self.ey)], -dot(p, self.ez))
        }
    }

    /// How wide the light's edge is in its picture, at a limb `depth` from it, for what's `gap` behind the limb.
    #[inline]
    fn soft(&self, depth: f32, gap: f32, at: f32) -> f32 {
        if self.point { self.size * gap / (at * depth).max(1e-3) } else { self.size * gap }
    }

    /// How much of the light `p` has, of what it would with the body away: each limb hiding as much of the light as it covers of
    /// it, seen from `p` (soft at its shadow's edge as the light's size and how far behind the limb `p` is have it).
    pub fn light_at(&self, p: V3, limbs: &[Limb]) -> f32 {
        let (q, at) = self.seen(p);
        let behind = at - self.depth;
        if !(0.02..self.reach).contains(&behind) {
            return 1.0;
        }
        let near = self.round[2] + 1.5 * self.soft(self.depth, behind, at);
        if segment_near(q, [self.round[0], self.round[1]], self.spine).0 > near {
            return 1.0;
        }
        let mut lit = 1.0;
        for l in &limbs[self.first..self.first + self.count] {
            let (off, k) = segment_near(q, l.a, l.b);
            let depth = l.da + (l.db - l.da) * k;
            let round = if self.point { l.r * depth } else { l.r };
            // On what casts it (a rail's post under its bar, a limb's own far side, both turned from the light already): none of it.
            // In metres round the light's picture and away from it (a lamp's in tangents, so many metres for each metre away).
            if self.drawn {
                let m = |q: [f32; 2], d: f32| if self.point { [q[0] * d, q[1] * d, d] } else { [q[0], q[1], d] };
                let (p, a, b) = (m(q, at), m(l.a, l.da), m(l.b, l.db));
                let ab = sub(b, a);
                let t = (dot(sub(p, a), ab) / dot(ab, ab).max(1e-12)).clamp(0.0, 1.0);
                let near = sub(p, add(a, mul(ab, t)));
                if dot(near, near) <= (round * ON_IT + 0.01) * (round * ON_IT + 0.01) {
                    return 1.0;
                }
            }
            // Past the limb where it's nearest: a long limb (a rail) is further from the light at one end than at the other.
            let gap = at - depth;
            if gap > 0.02 + round {
                lit *= 1.0 - cover(off, l.r, self.soft(depth, gap, at));
            }
        }
        lit
    }
}

/// How much further from a limb's middle than its radius a point may be in the light's picture and still be on it: a capsule's
/// round, and what it stands for (a rail's bar, its posts) square.
pub const ON_IT: f32 = 1.25;

/// How far `q` is from the segment `a` to `b`, and how far along it (0 to 1) the nearest of it is.
#[inline]
fn segment_near(q: [f32; 2], a: [f32; 2], b: [f32; 2]) -> (f32, f32) {
    let (ab, aq) = ([b[0] - a[0], b[1] - a[1]], [q[0] - a[0], q[1] - a[1]]);
    let t = ((aq[0] * ab[0] + aq[1] * ab[1]) / (ab[0] * ab[0] + ab[1] * ab[1]).max(1e-12)).clamp(0.0, 1.0);
    ((aq[0] - ab[0] * t).hypot(aq[1] - ab[1] * t), t)
}

/// How much of a light's disc, `rho` round, a limb `r` round and `d` off its middle covers: all of it, inside, and none, clear of
/// it, soft between; and a limb thinner than the light never all of it.
#[inline]
fn cover(d: f32, r: f32, rho: f32) -> f32 {
    let rho = rho.max(1e-5);
    (1.27 * r / rho).min(1.0) * smoothstep(r + rho, (r - rho).max(0.0), d)
}

/// The part of a picture `rw` by `rh` that `c`'s shadow can be on, through a camera at `eye` (its picture across `r`, up `u`, ahead
/// `f`, `big_f` pixels off): as `beam_box` has it.
#[allow(clippy::too_many_arguments)]
pub fn shade_box(c: &Cast, eye: V3, r: V3, u: V3, f: V3, big_f: f32, rw: usize, rh: usize) -> [usize; 4] {
    let (lo, hi) = (c.space[0], c.space[1]);
    let (mut x0, mut y0, mut x1, mut y1) = (rw as f32, rh as f32, 0.0f32, 0.0f32);
    for k in 0..8 {
        let p = [if k & 1 == 0 { lo[0] } else { hi[0] }, if k & 2 == 0 { lo[1] } else { hi[1] }, if k & 4 == 0 { lo[2] } else { hi[2] }];
        let q = sub(p, eye);
        let z = dot(q, f);
        if z < NEAR {
            return [0, 0, rw, rh];
        }
        let (x, y) = (rw as f32 / 2.0 + dot(q, r) / z * big_f, rh as f32 / 2.0 - dot(q, u) / z * big_f);
        (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
    }
    let xa = x0.floor().max(0.0) as usize;
    let ya = y0.floor().max(0.0) as usize;
    let xb = (x1.ceil() as i64 + 1).clamp(0, rw as i64) as usize;
    let yb = (y1.ceil() as i64 + 1).clamp(0, rh as i64) as usize;
    if xa >= xb || ya >= yb { [0, 0, 0, 0] } else { [xa, ya, xb, yb] }
}

/// Where nothing's been drawn, as far as a pixel goes: no shadow's on it.
pub const UNDRAWN: f32 = 1e6;

/// How many beams `Effect::Beams` takes.
pub const BEAMS: usize = 12;

/// A rig's beams seen in the haze they light: as `Haze`, the camera, up to `BEAMS` beams (`n` of them), how thick the haze is.
/// Each beam's worked out only on the part of the picture its cone can be on (`beam_box`), and each square of `block` by `block`
/// pixels (2, or 4 where it must cost less) takes one look through its middle, as far as the furthest of them it may go before it
/// meets their nearest surface: the haze is soft, and the picture's halved after, so it costs a quarter (or a sixteenth) and looks
/// the same, but along an edge.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Beams {
    pub eye: V3,
    pub r: V3,
    pub u: V3,
    pub f: V3,
    pub big_f: f32,
    pub beams: [Spot; BEAMS],
    pub n: usize,
    pub thick: f32,
    pub block: usize,
}

impl Beams {
    /// `spots`' beams (the first `BEAMS` of them) through `cam`, in haze `thick`.
    pub fn through(cam: &Cam, spots: &[Spot], thick: f32) -> Beams {
        let (eye, r, u, f, big_f) = cam.basis();
        let mut beams = [Spot::default(); BEAMS];
        let n = spots.len().min(BEAMS);
        beams[..n].copy_from_slice(&spots[..n]);
        Beams { eye, r, u, f, big_f, beams, n, thick, block: 2 }
    }

    /// The same, worked out in squares twice as wide.
    pub fn coarse(self) -> Beams {
        Beams { block: 4, ..self }
    }
}

/// The part of a picture `rw` by `rh` that spot `s`'s cone can be on, through a camera at `eye` (its picture across `r`, up `u`,
/// ahead `f`, `big_f` pixels off): from (x0, y0) to before (x1, y1), all of it if any of the cone's behind the eye; none if none.
#[allow(clippy::too_many_arguments)]
pub fn beam_box(s: &Spot, eye: V3, r: V3, u: V3, f: V3, big_f: f32, rw: usize, rh: usize) -> [usize; 4] {
    let across = norm(if s.way[1].abs() < 0.95 { cross(s.way, [0.0, 1.0, 0.0]) } else { cross(s.way, [1.0, 0.0, 0.0]) });
    let up = cross(across, s.way);
    let wide = s.reach * (1.0 - s.edge * s.edge).max(0.0).sqrt() / s.edge.max(0.05);
    let end = add(s.at, mul(s.way, s.reach));
    let (mut x0, mut y0, mut x1, mut y1) = (rw as f32, rh as f32, 0.0f32, 0.0f32);
    for i in 0..9 {
        let p = if i == 8 {
            s.at
        } else {
            let a = i as f32 * std::f32::consts::TAU / 8.0;
            add(end, add(mul(across, 1.09 * wide * a.cos()), mul(up, 1.09 * wide * a.sin())))
        };
        let q = sub(p, eye);
        let z = dot(q, f);
        if z < NEAR {
            return [0, 0, rw, rh];
        }
        let (x, y) = (rw as f32 / 2.0 + dot(q, r) / z * big_f, rh as f32 / 2.0 - dot(q, u) / z * big_f);
        (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
    }
    let xa = x0.floor().max(0.0) as usize;
    let ya = y0.floor().max(0.0) as usize;
    let xb = (x1.ceil() as i64 + 1).clamp(0, rw as i64) as usize;
    let yb = (y1.ceil() as i64 + 1).clamp(0, rh as i64) as usize;
    if xa >= xb || ya >= yb { [0, 0, 0, 0] } else { [xa, ya, xb, yb] }
}

/// Spotlights' beams seen in the dust they light: the camera (where it is, which ways its picture's across, up and ahead, how
/// far its picture is in pixels), the beams (spots, as `Lamps` has them), and how thick the dust is (how much of a beam's light a
/// metre of it gives back toward the eye). Worked out for each pixel without steps (`beam_haze`): soft, no grain, brightest near
/// the lamp; the graphics card the same (gpu3d.hlsl's `beam_haze`).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Haze {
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
pub fn beam_haze(s: &Spot, o: V3, d: V3, far: f32) -> f32 {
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
            Effect::Beams(h) => {
                let boxes: Vec<[usize; 4]> = h.beams[..h.n].iter().map(|s| beam_box(s, h.eye, h.r, h.u, h.f, h.big_f, rw, rh)).collect();
                let k = h.block.max(1);
                let (bw, bh) = (rw.div_ceil(k), rh.div_ceil(k));
                let mut glow = vec![[0.0f32; 3]; bw * bh];
                for (s, b) in h.beams[..h.n].iter().zip(&boxes) {
                    for by in b[1] / k..b[3].div_ceil(k).min(bh) {
                        for bx in b[0] / k..b[2].div_ceil(k).min(bw) {
                            let (x, y) = (bx * k, by * k);
                            // Through the square's middle, as far as the furthest it may go: its nearest surface.
                            let half = k as f32 / 2.0;
                            let d = norm(add(add(h.f, mul(h.r, (x as f32 + half - rw as f32 / 2.0) / h.big_f)), mul(h.u, (rh as f32 / 2.0 - y as f32 - half) / h.big_f)));
                            let z = (0..k * k).map(|i| fr.z[(y + i / k).min(rh - 1) * rw + (x + i % k).min(rw - 1)]).fold(f32::MAX, f32::min);
                            let g = beam_haze(s, h.eye, d, z / dot(d, h.f).max(1e-4)) * h.thick * 255.0;
                            if g > 0.0 {
                                for (o, c) in glow[by * bw + bx].iter_mut().zip(s.rgb) {
                                    *o += c * g;
                                }
                            }
                        }
                    }
                }
                for y in 0..rh {
                    for x in 0..rw {
                        let g = glow[(y / k) * bw + x / k];
                        if g != [0.0; 3] {
                            let p = &mut fr.c[y * rw + x];
                            *p = std::array::from_fn(|c| (f32::from(p[c]) + g[c]).min(255.0) as u8);
                        }
                    }
                }
            }
            Effect::Shades(s) => {
                let n = s.n.min(CASTS);
                let boxes: Vec<[usize; 4]> = s.casts[..n].iter().map(|c| shade_box(c, s.eye, s.r, s.u, s.f, s.big_f, rw, rh)).collect();
                let k = s.block.max(1);
                let (xa, ya) = boxes.iter().filter(|b| b[0] < b[2]).fold((rw, rh), |(x, y), b| (x.min(b[0]), y.min(b[1])));
                let (xb, yb) = boxes.iter().filter(|b| b[0] < b[2]).fold((0, 0), |(x, y), b| (x.max(b[2]), y.max(b[3])));
                let limbs = &s.limbs[..s.nl.min(LIMBS)];
                for by in ya / k..yb.div_ceil(k) {
                    for bx in xa / k..xb.div_ceil(k) {
                        let (x, y) = (bx * k, by * k);
                        let z = (0..k * k).map(|i| fr.z[(y + i / k).min(rh - 1) * rw + (x + i % k).min(rw - 1)]).fold(f32::MAX, f32::min);
                        if z >= UNDRAWN {
                            continue;
                        }
                        // Through the square's middle, as far as its nearest surface.
                        let half = k as f32 / 2.0;
                        let d = add(add(s.f, mul(s.r, (x as f32 + half - rw as f32 / 2.0) / s.big_f)), mul(s.u, (rh as f32 / 2.0 - y as f32 - half) / s.big_f));
                        let p = add(s.eye, mul(d, z));
                        let mut dark = 0.0;
                        for (c, b) in s.casts[..n].iter().zip(&boxes) {
                            if x + k > b[0] && x < b[2] && y + k > b[1] && y < b[3] {
                                dark += c.share * (1.0 - c.light_at(p, limbs));
                            }
                        }
                        if dark < 0.002 {
                            continue;
                        }
                        let keep = (1.0 - dark).max(0.0).powf(1.0 / SHADE_GAMMA).max(s.floor);
                        for yy in y..(y + k).min(rh) {
                            for xx in x..(x + k).min(rw) {
                                let p = &mut fr.c[yy * rw + xx];
                                *p = p.map(|c| (f32::from(c) * keep) as u8);
                            }
                        }
                    }
                }
            }
        }
    }
}

/// A corner, in the camera's space, with what's carried across the face: u, v, and the point in the thing's own space.
type Corner = (V3, [f32; 5]);

/// The pixels, of `n` in a row, whose middles are between `lo` and `hi`, the first and the last (with a hair's room): the last
/// before the first, if there's none.
fn middles(lo: f32, hi: f32, n: usize) -> (i64, i64) {
    (((lo - 0.501).ceil() as i64).max(0), ((hi - 0.499).floor() as i64).min(n as i64 - 1))
}

/// Which of a row's pixels, from the first to the last of the box round it, a triangle (`p`, one over twice its area `ia`) can be at, the row's middle at
/// `fy`: where its edges cross the row, with a pixel's room either side, for each pixel's own test to settle. All of them, where a
/// corner's too far off for that to be sure.
fn across(p: [V3; 3], ia: f32, fy: f32, (first, last): (usize, usize)) -> Option<(usize, usize)> {
    if last - first < 3 || p.iter().any(|q| q[0].abs() > 1e5 || q[1].abs() > 1e5) {
        return Some((first, last));
    }
    let (mut lo, mut hi) = (first as f32, last as f32);
    for (a, b) in [(1, 2), (2, 0), (0, 1)] {
        // How far inside this edge a point of the row is: `at` and `by` for each pixel across.
        let by = (p[a][1] - p[b][1]) * ia;
        let at = (p[a][0] * (p[b][1] - fy) - p[b][0] * (p[a][1] - fy)) * ia;
        if by > 1e-9 {
            lo = lo.max(-at / by - 1.5);
        } else if by < -1e-9 {
            hi = hi.min(-at / by + 0.5);
        }
    }
    // (Neither's less than nothing by now, but for a row it's nowhere in.)
    if lo > hi { None } else { Some((lo as usize, (hi.ceil() as usize).min(last))) }
}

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
    /// draws there (card.rs).
    pub fn new(rw: usize, rh: usize, bg: impl Background) -> Frame {
        let on_gpu = crate::card::wanted();
        // One the graphics card can paint itself, it does.
        if on_gpu && let Some(painter) = bg.painter() {
            return Frame { rw, rh, c: Vec::new(), z: Vec::new(), id: Vec::new(), ops: Some(Vec::new()), painter: Some(painter) };
        }
        let c = painted(rw, rh, &bg);
        if on_gpu {
            return Frame { rw, rh, c, z: Vec::new(), id: Vec::new(), ops: Some(Vec::new()), painter: None };
        }
        Frame { rw, rh, c, z: vec![f32::MAX; rw * rh], id: vec![0; rw * rh], ops: None, painter: None }
    }

    /// A frame of these colors, distances and outlined faces, `rw` by `rh`: solid's to draw on.
    pub fn of(rw: usize, rh: usize, c: Vec<Rgb>, z: Vec<f32>, id: Vec<u16>) -> Frame {
        Frame { rw, rh, c, z, id, ops: None, painter: None }
    }

    /// What it's been asked to do over its background, if the graphics card's to draw it.
    pub fn ops(&self) -> Option<&[Op]> {
        self.ops.as_deref()
    }

    /// What's behind it, if the graphics card's to paint it itself (and `c` is empty).
    pub fn painter(&self) -> Option<&dyn Painter> {
        self.painter.as_deref()
    }

    /// Done by solid, as the graphics card would have done it.
    pub fn by_solid(&self) -> Frame {
        let c = match &self.painter {
            Some(painter) => {
                let mut c = Vec::with_capacity(self.rw * self.rh);
                crate::card::background(|| painter.fill_open(self.rw, self.rh, &[], &mut c));
                c
            }
            None => self.c.clone(),
        };
        let mut fr = Frame { rw: self.rw, rh: self.rh, c, z: vec![f32::MAX; self.rw * self.rh], id: vec![0; self.rw * self.rh], ops: None, painter: None };
        for op in self.ops.iter().flatten() {
            match op {
                Op::Draw { faces, cam, ambient, ctx } => fr.draw(faces, cam, *ambient, ctx),
                Op::Fixed { what, cam, ambient, ctx, .. } => fr.draw_fixed(what, cam, *ambient, ctx),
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

    /// A frame to be drawn on before what's behind it all is painted (`behind`), so that only what's seen of that is: the graphics
    /// card's, which paints it for nothing, is begun with it.
    pub fn open(rw: usize, rh: usize, paint: impl Background) -> Frame {
        if crate::card::wanted() { Frame::new(rw, rh, paint) } else { Frame::of(rw, rh, vec![[0; 3]; rw * rh], vec![f32::MAX; rw * rh], vec![0; rw * rh]) }
    }

    /// `paint` where nothing's been drawn, on a frame begun with `open`.
    pub fn behind(&mut self, paint: &impl Painter) {
        if self.ops.is_some() {
            return;
        }
        let mut sky = Vec::with_capacity(self.rw * self.rh);
        crate::card::background(|| paint.fill_open(self.rw, self.rh, &self.z, &mut sky));
        for ((c, z), s) in self.c.iter_mut().zip(&self.z).zip(sky) {
            if *z == f32::MAX {
                *c = s;
            }
        }
    }

    /// `e` done to it, over what's drawn on it so far.
    pub fn effect(&mut self, e: Effect) {
        match &mut self.ops {
            Some(ops) => ops.push(Op::Effect(e)),
            None => e.apply(self),
        }
    }

    /// A triangle: its corners on the picture (x, y, and how far), what's carried across it, and how lit.
    #[allow(clippy::too_many_arguments)]
    fn tri(&mut self, p: [V3; 3], a: [[f32; 5]; 3], mat: &Mat, shine: Shine<'_>, id: u16, ctx: &Ctx, lamps: Option<(&Lamps, u32, V3)>, taking: Option<&Taking<'_>>) {
        if let Some(t) = taking {
            self.tri_taking(p, a, mat, shine, id, ctx, lamps, t);
            return;
        }
        let ([x0, y0, z0], [x1, y1, z1], [x2, y2, z2]) = (p[0], p[1], p[2]);
        let area = (x1 - x0) * (y2 - y0) - (x2 - x0) * (y1 - y0);
        if area.abs() < 1e-9 {
            return;
        }
        let ia = 1.0 / area;
        let ((minx, maxx), (miny, maxy)) = (middles(x0.min(x1).min(x2), x0.max(x1).max(x2), self.rw), middles(y0.min(y1).min(y2), y0.max(y1).max(y2), self.rh));
        if minx > maxx || miny > maxy {
            return;
        }
        let (minx, maxx, miny, maxy) = (minx as usize, maxx as usize, miny as usize, maxy as usize);
        let (q0, q1, q2) = (1.0 / z0, 1.0 / z1, 1.0 / z2);
        let flat = match shine {
            Shine::Flat(k) => shade3(mat.color, k),
            Shine::Map(_) => mat.color,
        };
        let (a0, a1, a2) = (a[0].map(|v| v * q0), a[1].map(|v| v * q1), a[2].map(|v| v * q2));
        for py in miny..=maxy {
            let fy = py as f32 + 0.5;
            let row = py * self.rw;
            let Some((from, to)) = across(p, ia, fy, (minx, maxx)) else { continue };
            for px in from..=to {
                let fx = px as f32 + 0.5;
                let w0 = ((x1 - fx) * (y2 - fy) - (x2 - fx) * (y1 - fy)) * ia;
                let w1 = ((x2 - fx) * (y0 - fy) - (x0 - fx) * (y2 - fy)) * ia;
                let w2 = 1.0 - w0 - w1;
                if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 {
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

    /// `tri` for a face that takes more than its color, texture and light (`Takes`), all of it worked out at each pixel.
    #[allow(clippy::too_many_arguments)]
    fn tri_taking(&mut self, p: [V3; 3], a: [[f32; 5]; 3], mat: &Mat, shine: Shine<'_>, id: u16, ctx: &Ctx, lamps: Option<(&Lamps, u32, V3)>, t: &Taking<'_>) {
        let ([x0, y0, z0], [x1, y1, z1], [x2, y2, z2]) = (p[0], p[1], p[2]);
        let area = (x1 - x0) * (y2 - y0) - (x2 - x0) * (y1 - y0);
        if area.abs() < 1e-9 {
            return;
        }
        let ia = 1.0 / area;
        let ((minx, maxx), (miny, maxy)) = (middles(x0.min(x1).min(x2), x0.max(x1).max(x2), self.rw), middles(y0.min(y1).min(y2), y0.max(y1).max(y2), self.rh));
        if minx > maxx || miny > maxy {
            return;
        }
        let (minx, maxx, miny, maxy) = (minx as usize, maxx as usize, miny as usize, maxy as usize);
        let (q0, q1, q2) = (1.0 / z0, 1.0 / z1, 1.0 / z2);
        let (a0, a1, a2) = (a[0].map(|v| v * q0), a[1].map(|v| v * q1), a[2].map(|v| v * q2));
        for py in miny..=maxy {
            let fy = py as f32 + 0.5;
            let row = py * self.rw;
            let Some((from, to)) = across(p, ia, fy, (minx, maxx)) else { continue };
            for px in from..=to {
                let fx = px as f32 + 0.5;
                let w0 = ((x1 - fx) * (y2 - fy) - (x2 - fx) * (y1 - fy)) * ia;
                let w1 = ((x2 - fx) * (y0 - fy) - (x0 - fx) * (y2 - fy)) * ia;
                let w2 = 1.0 - w0 - w1;
                if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 {
                    continue;
                }
                let z = 1.0 / (w0 * q0 + w1 * q1 + w2 * q2);
                let i = row + px;
                if z >= self.z[i] {
                    continue;
                }
                self.z[i] = z;
                let at: [f32; 5] = std::array::from_fn(|j| (w0 * a0[j] + w1 * a1[j] + w2 * a2[j]) * z);
                let c = match t.pic {
                    Some((sheet, rect, dots)) => sheet.shown(rect, at[0], at[1], dots),
                    None => mat.tex.map_or(mat.color, |tex| tex(ctx, mat.param, at[0], at[1], [at[2], at[3], at[4]])),
                };
                let n = t.bent.map(|(n, tu, tv, _)| bent_normal(n, tu, tv, at[0], at[1]));
                let mut k = match (t.bent, t.light, shine) {
                    (Some((.., rig)), ..) => rig.at(n.unwrap_or([0.0, 1.0, 0.0])),
                    (None, Some((sheet, rect)), _) => sheet.lit_at(rect, at[0], at[1]),
                    (None, None, Shine::Flat(k)) => k,
                    (None, None, Shine::Map(map)) => map.at(at[0], at[1]),
                };
                if let Some((l, mask, flat)) = &lamps {
                    let more = l.light([at[2], at[3], at[4]], n.unwrap_or(*flat), *mask);
                    k = [k[0] + more[0], k[1] + more[1], k[2] + more[2]];
                }
                self.c[i] = shade3(c, k);
                self.id[i] = id;
            }
        }
    }

    /// Draws `faces` as `cam` sees them, lit by the light with `ambient` of it everywhere.
    pub fn draw(&mut self, faces: &[Face], cam: &Cam, ambient: f32, ctx: &Ctx) {
        self.draw_with(faces, cam, ambient, ctx, &[None; SHEETS]);
    }

    /// `draw`, its faces taking what they take (`Takes`) from `sheets`. A face that takes from a sheet it isn't given is drawn as
    /// if it didn't (its color, lit as it's lit). A frame the graphics card's to draw for PTV's feed keeps none of them.
    pub fn draw_with(&mut self, faces: &[Face], cam: &Cam, ambient: f32, ctx: &Ctx, sheets: &Sheets<'_>) {
        #[cfg(any(test, feature = "testing"))]
        crate::card::seen(faces);
        if let Some(ops) = &mut self.ops {
            let faces = TWINS.get().map_or_else(|| faces.to_vec(), |twin| faces.iter().map(|f| f.twinned(twin)).collect());
            ops.push(Op::Draw { faces, cam: *cam, ambient, ctx: Box::new(*ctx) });
            return;
        }
        self.draw_run(faces, 0, cam, ambient, ctx, sheets);
    }

    /// What's fixed, drawn as `draw` draws it: what the camera can't see any of, a run at a time, is looked past.
    pub fn draw_fixed(&mut self, what: &'static Fixed, cam: &Cam, ambient: f32, ctx: &Ctx) {
        #[cfg(any(test, feature = "testing"))]
        crate::card::seen(what.of_the(finely()));
        if let Some(ops) = &mut self.ops {
            ops.push(Op::Fixed { what, fine: finely(), cam: *cam, ambient, ctx: Box::new(*ctx) });
            return;
        }
        let (rw, rh) = cam.size();
        // How far off the edges of the picture a ball's middle can be, for each metre it's ahead and each it's round.
        let (hw, hh) = (rw / 2.0 / cam.big_f, rh / 2.0 / cam.big_f);
        let (sw, sh) = ((1.0 + hw * hw).sqrt(), (1.0 + hh * hh).sqrt());
        let mut seen: Vec<(f32, usize)> = Vec::new();
        for (k, (mid, r)) in what.balls.iter().enumerate() {
            let q = cam.to(*mid);
            if q[2] < -r || q[0].abs() > q[2] * hw + r * sw || q[1].abs() > q[2] * hh + r * sh {
                continue;
            }
            let far = dot(q, q).sqrt();
            seen.push((if *r > WHOLE { far + r } else { far - r }, k));
        }
        // The nearest first, so that little that something nearer hides is textured and lit only to be drawn over: and the ground,
        // which is near and under everything, after what stands on it.
        seen.sort_by(|a, b| a.0.total_cmp(&b.0));
        let faces = what.of_the(finely());
        for (_, k) in seen {
            self.draw_run(&faces[k * RUN..((k + 1) * RUN).min(faces.len())], k * RUN, cam, ambient, ctx, &[None; SHEETS]);
        }
    }

    /// Faces, the first of them `from` into what they're of (the park, where its light's baked).
    fn draw_run(&mut self, faces: &[Face], from: usize, cam: &Cam, ambient: f32, ctx: &Ctx, sheets: &Sheets<'_>) {
        let twins = TWINS.get();
        // The park's global illumination, if it's asked for: the faces drawn begin with the park's, in its order.
        let gi = if ctx.gi != 0 { light::current() } else { None };
        // The light round the draw as a bent face takes it, worked out for the first that wants it.
        let mut rigged: Option<Rig> = None;
        for (i, face) in faces.iter().enumerate().map(|(i, f)| (from + i, f)) {
            if dot(face.n, sub(face.pts[0], cam.eye)) >= 0.0 {
                continue;
            }
            if gi.as_ref().is_some_and(|g| g.hidden(i)) {
                continue;
            }
            // One that's in front of the camera whole, and has none of the picture's pixels' middles in the box round it, is nothing
            // to light and texture: most of what's far off.
            let to = face.pts.map(|p| cam.to(p));
            let whole = to.iter().all(|q| q[2] >= NEAR);
            if !whole && to.iter().all(|q| q[2] < NEAR) {
                continue;
            }
            if whole {
                let (lo, hi) = to.iter().map(|q| cam.project(*q)).fold(([f32::MAX; 2], [f32::MIN; 2]), |(lo, hi), p| ([lo[0].min(p[0]), lo[1].min(p[1])], [hi[0].max(p[0]), hi[1].max(p[1])]));
                let ((x0, x1), (y0, y1)) = (middles(lo[0], hi[0], self.rw), middles(lo[1], hi[1], self.rh));
                if x0 > x1 || y0 > y1 {
                    continue;
                }
            }
            let face = &twins.map_or(*face, |twin| face.twinned(twin));
            let shine = match (face.mat.lit, gi.as_ref().and_then(|g| g.face(i))) {
                (true, Some(map)) => Shine::Map(map),
                (true, None) => Shine::Flat(lit3(face.n, ambient, ctx)),
                (false, _) => Shine::Flat([1.0; 3]),
            };
            let corners: [Corner; 4] = std::array::from_fn(|i| (to[i], [UV[i][0], UV[i][1], face.obj[i][0], face.obj[i][1], face.obj[i][2]]));
            let cut;
            let poly: &[Corner] = if whole {
                &corners
            } else {
                cut = clip_near(&corners);
                &cut
            };
            if poly.len() < 3 {
                continue;
            }
            let mut sp = [[0.0f32; 3]; 8];
            for (s, (q, _)) in sp.iter_mut().zip(poly) {
                *s = cam.project(*q);
            }
            let lamps = ctx.lamps.as_ref().map(|l| (l, l.reach(face), face.n)).filter(|(_, mask, _)| *mask != 0);
            let taking = Taking::of(face, sheets, || *rigged.get_or_insert_with(|| rig(ambient, ctx)));
            for i in 1..poly.len() - 1 {
                self.tri([sp[0], sp[i], sp[i + 1]], [poly[0].1, poly[i].1, poly[i + 1].1], &face.mat, shine, face.id, ctx, lamps, taking.as_ref());
            }
        }
    }

    /// Ink where one outlined face meets another, or what isn't outlined: `s` (the display's scale) times two pixels thick, so
    /// one at the screen's size at 100%.
    pub fn outline(&mut self, s: f32) {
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
    pub fn disc(&mut self, cx: f32, cy: f32, r: f32, col: Rgb) {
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
    pub fn blob(&mut self, cam: &Cam, p: V3, r: f32, col: Rgb) {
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
    pub fn sun(&mut self, cam: &Cam, p: V3, r: f32, col: Rgb) {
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
    pub fn halved(&self, w: usize, h: usize) -> Vec<Rgb> {
        if self.ops.is_some() {
            if let Some(px) = crate::card::halved(self, w, h) {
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
    pub fn draw_wire(&mut self, faces: &[Face], cam: &Cam, col: Rgb) {
        let wire: Mesh = faces.iter().enumerate().map(|(i, f)| Face { mat: color(col).unlit(), id: (i % 65_000) as u16 + 1, ..*f }).collect();
        self.draw(&wire, cam, 1.0, &Ctx::default());
    }

    /// As `outline`, in `col`: white on blue, for a blueprint.
    pub fn outline_in(&mut self, s: f32, col: Rgb) {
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
    fn four_nudged_pictures_are_one_of_twice_the_size() {
        let stripes = |_: &Ctx, _: [i32; 2], u: f32, v: f32, _: V3| [(u * 200.0) as u8, (v * 200.0) as u8, ((u * 9.0).fract() * 255.0) as u8];
        let mesh = place(&cube([-0.5, -0.5, -0.5], [0.5, 0.5, 0.5], all(textured(stripes)), false), [1.0; 3], [0.3, 0.7, 0.1], [0.0; 3]);
        let cam = Cam::new([0.4, 0.9, -2.2], [0.0, 0.0, 0.0], 45.0, 64, 48);
        let mut twice = Frame::new(128, 96, |_, _| [0; 3]);
        twice.draw(&mesh, &cam.sized(128, 96), 0.6, &Ctx::default());
        let mut other = 0;
        for (x, y) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            let mut part = Frame::new(64, 48, |_, _| [0; 3]);
            part.draw(&mesh, &cam.nudged(0.25 - 0.5 * x as f32, 0.25 - 0.5 * y as f32), 0.6, &Ctx::default());
            other += (0..64 * 48).filter(|i| part.c[*i].iter().zip(twice.c[(i / 64 * 2 + y) * 128 + i % 64 * 2 + x]).any(|(a, b)| a.abs_diff(b) > 2)).count();
        }
        // But for where an edge runs through a pixel's very middle, or a stripe does.
        assert!(other < 12, "{other} of {}", 128 * 96);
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
    fn an_led_walls_sheet_shows_dots_and_the_dark_between() {
        let sheet = Sheet::of_colors(1, 4, 2, [RED, [10, 200, 30], [0, 0, 0], [255, 255, 255], [1, 2, 3], [4, 5, 6], [7, 8, 9], [10, 11, 12]]);
        assert_eq!(sheet.color(1, 0), [10, 200, 30]);
        // In the middle of an LED, its color; between two, the dark; without dots, the color right to its edge. The sheet's top
        // row is the face's top (v up).
        assert_eq!(sheet.shown([0, 0, 4, 2], 0.125, 0.75, true), RED);
        assert_eq!(sheet.shown([0, 0, 4, 2], 0.249, 0.75, true), LED_GAP);
        assert_eq!(sheet.shown([0, 0, 4, 2], 0.249, 0.75, false), RED);
        assert_eq!(sheet.shown([0, 0, 4, 2], 0.375, 0.25, true), [4, 5, 6]);
        assert_eq!(sheet.shown([1, 0, 2, 1], 0.75, 0.5, true), [0, 0, 0], "a part of it");
        // Light, between its texels, never past its tile.
        let light = Sheet::of_light(2, 2, 1, &[[0.0, 0.0, 0.0], [2.0, 1.0, 0.5]]);
        let mid = light.lit_at([0, 0, 2, 1], 0.5, 0.5);
        assert!((mid[0] - 1.0).abs() < 0.01 && (mid[1] - 0.5).abs() < 0.01, "{mid:?}");
        assert!((light.lit_at([0, 0, 2, 1], 1.0, 0.5)[0] - 2.0).abs() < 0.01);
        assert!(light.lit_at([0, 0, 1, 1], 1.0, 0.5)[0].abs() < 0.01);
    }

    #[test]
    fn a_bent_face_is_shaded_smoothly_and_a_spot_lights_a_body_where_it_stands() {
        // A face facing the camera, its normal bent across it: lit by a probe that's bright from the right only, its right side
        // brighter than its left, and its middle as a flat face's.
        let pts = [[-1.0, -1.0, 0.0], [1.0, -1.0, 0.0], [1.0, 1.0, 0.0], [-1.0, 1.0, 0.0]];
        let face = |mat| Face { pts, n: [0.0, 0.0, -1.0], mat, obj: pts, id: 1 };
        let mut cube = [[0.2; 3]; 6];
        cube[0] = [1.5; 3];
        let ctx = Ctx { probe: Some(cube), ..Ctx::default() };
        let cam = Cam::new([0.0, 0.0, -4.0], [0.0, 0.0, 0.0], 45.0, 64, 48);
        let (mut flat, mut bent) = (frame(), frame());
        flat.draw(&[face(color([200, 200, 200]))], &cam, 0.5, &ctx);
        bent.draw(&[face(color([200, 200, 200]).bent([1.0, 1.0]))], &cam, 0.5, &ctx);
        let at = |fr: &Frame, x: usize| fr.c[24 * 64 + x][0];
        assert!(at(&bent, 44) > at(&bent, 20) + 20, "{} against {}", at(&bent, 44), at(&bent, 20));
        assert!(at(&flat, 44).abs_diff(at(&flat, 20)) <= 1);
        assert!(at(&bent, 32).abs_diff(at(&flat, 32)) <= 2, "{} against {}", at(&bent, 32), at(&flat, 32));
        // A spot overhead lights the ways up toward it, at the body under it, and nothing out of its cone.
        let mut lamps = Lamps::default();
        lamps.add(Spot { at: [0.0, 5.0, 0.0], way: [0.0, -1.0, 0.0], rgb: [1.0, 0.5, 0.25], reach: 10.0, edge: 0.9, full: 0.95, fall: 0.0 });
        let mut under = [[0.0; 3]; 6];
        lamps.onto([0.0, 1.0, 0.0], &mut under);
        assert!(under[2][0] > 0.9 && under[2][1] > 0.45 && under[3] == [0.0; 3] && under[0][0] < 0.01, "{under:?}");
        let mut aside = [[0.0; 3]; 6];
        lamps.onto([4.0, 1.0, 0.0], &mut aside);
        assert_eq!(aside, [[0.0; 3]; 6]);
    }

    #[test]
    fn the_beams_light_the_haze_only_in_their_cones() {
        let cam = Cam::new([0.0, 1.0, -6.0], [0.0, 1.0, 0.0], 50.0, 64, 48);
        let mut fr = Frame::new(64, 48, |_, _| [0, 0, 0]);
        let spot = Spot { at: [-2.0, 4.0, 0.0], way: norm([0.0, -1.0, 0.0]), rgb: [1.0, 1.0, 1.0], reach: 10.0, edge: 0.97, full: 0.99, fall: 0.01 };
        fr.effect(Effect::Beams(Beams::through(&cam, &[spot], 0.2)));
        // The beam's column, left of the middle, is lit; the right of the picture isn't.
        let lit = |x: usize| (0..48).map(|y| u32::from(fr.c[y * 64 + x][0])).sum::<u32>();
        let col = (0..32).max_by_key(|x| lit(*x)).unwrap_or(0);
        assert!(lit(col) > 100 && (8..28).contains(&col), "the beam at {col}: {}", lit(col));
        assert_eq!(lit(56), 0);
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
