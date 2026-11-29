//! Number One's picture: an astronaut on the moon, facing the flag he's planted, Earth over his shoulder. The flag is the urine
//! tank: pee-yellow from its hem up to the level, the number big across it. PTV's bug in the bottom left, as a channel's logo sits
//! over what it shows. Original pixel art, after the design's Python mock-up, which is 64 by 48.
//!
//! Drawn at the screen's own size, as the TVs ask: the scene's laid out in the mock's units and each of those is as many pixels
//! as fit, so a bigger taskbar gets more detail, not bigger pixels. The letters and the bug are in whole pixels: one a dot below
//! twice the mock's size, two from there.
//!
//! And the channel's own graphics over it, as a TV show has (ambient.rs says when): a box saying how live it is, a lower third
//! on a band over the ground, a video's credit in the bottom left; the astronaut's fidgets, the ISS going over, a drop into the
//! pee, the bug's drip.

use crate::tv::{Canvas, glyph};

/// The mock's size, which the scene is laid out in.
const W: f32 = 64.0;
const H: f32 = 48.0;
/// How many letters a line of the pixel font holds at one dot, across the mock: what every caption keeps to (`fits`, for tests).
#[cfg(test)]
pub(crate) const LINE: usize = 16;

type Rgb = [u8; 3];
const SPACE: Rgb = [6, 8, 20];
const STAR: Rgb = [210, 210, 230];
const STAR_DIM: Rgb = [90, 92, 120];
const GROUND: Rgb = [112, 112, 122];
const GROUND_TOP: Rgb = [150, 150, 160];
const DUST: Rgb = [186, 186, 194];
const CRATER: Rgb = [78, 78, 88];
const SUIT: Rgb = [236, 236, 242];
const SUIT_SHADE: Rgb = [176, 178, 190];
const VISOR: Rgb = [214, 152, 36];
const GLINT: Rgb = [255, 238, 190];
const PACK: Rgb = [150, 152, 164];
const BOOT: Rgb = [100, 100, 112];
const WATCH: Rgb = [90, 230, 130];
const GLOVE: Rgb = [128, 130, 146];
const POLE: Rgb = [176, 176, 186];
const NAVY: Rgb = [28, 34, 82];
pub(crate) const PEE: Rgb = [246, 210, 46];
const PEE_DARK: Rgb = [196, 150, 18];
const BUBBLE: Rgb = [255, 244, 160];
const WHITE: Rgb = [255, 255, 255];
const BLACK: Rgb = [0, 0, 0];
const GREY: Rgb = [64, 66, 76];
const GREY_LIGHT: Rgb = [150, 152, 162];
const EARTH: Rgb = [40, 96, 200];
const LAND: Rgb = [60, 150, 80];
const ICE: Rgb = [226, 232, 240];
const AMBER: Rgb = [255, 120, 40];
const PANEL: Rgb = [92, 112, 190];
/// The channel's graphics: the red of the tv in PTV's logo, a band's black, the grey of a tape.
const RED: Rgb = [200, 32, 42];
const TAPE: Rgb = [92, 94, 108];
const LOST_BOX: Rgb = [150, 92, 24];
/// The tour's other tanks: the waste water, and the drinking water ("tomorrow's coffee").
const WASTE: Rgb = [138, 128, 104];
const WASTE_DARK: Rgb = [98, 90, 72];
const WATER: Rgb = [72, 150, 232];
const WATER_DARK: Rgb = [40, 100, 186];
const LOST_WORDS: Rgb = [200, 202, 210];

const STARS: [(f32, f32, bool); 11] = [(44., 1., false), (49., 7., true), (51., 2., false), (61., 13., true), (62., 24., false), (59., 33., true), (4., 35., false), (15., 37., true), (27., 34., false), (36., 38., true), (0., 1., true)];
/// How many stars there are, for picking one to twinkle.
pub(crate) const STAR_COUNT: usize = STARS.len();

/// The flag: its free end on the left, its hoist at the pole.
const FX: f32 = 2.0;
const FY: f32 = 6.0;
const FW: f32 = 39.0;
const FH: f32 = 26.0;
const POLE_X: f32 = 41.0;

/// PTV's bug: a P and a little tv.
const BUG: [&str; 6] = ["XXX.......", "X.X.......", "XXX.X.....", "X..XXX.X.X", "X...X..X.X", "X...XX..X."];

/// What the cloth is filled with.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Fill {
    #[default]
    Urine,
    Waste,
    Water,
}

/// What the astronaut's doing.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Pose {
    /// A hand on the pole, as he planted it.
    #[default]
    Stand,
    /// Looking at the watch on his wrist.
    Wrist,
    Salute,
    /// His visor turned to us.
    Look,
    /// Off the ground, this many units: a sixth of a g's hop.
    Hop(u8),
    /// His hand down the pole a little: a tap, and the flag ripples.
    Tap,
    /// The pee dance: a hand where it'd help, and bobbing, knees bent (true) or not.
    Dance(bool),
}

/// How live it is, as the box over the sky says.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tone {
    /// A fresh reading: red, with a dot that blinks while something's moving anyway.
    Live,
    /// The last reading's a while old.
    Delay,
    /// The station's out of sight of the ground.
    Lost,
}

/// The box over the sky, top left: LIVE, TAPE DELAY or LOS.
#[derive(Clone, PartialEq, Debug)]
pub struct OnAir {
    pub words: String,
    pub tone: Tone,
    pub dot: bool,
}

/// A lower third: a line on a band over the ground, and, if it has one, a red tab over it saying what it is.
#[derive(Clone, PartialEq, Debug)]
pub struct Card {
    pub kicker: Option<String>,
    pub line: String,
}

/// What changes only when something else does: the stars, Earth's turn and phase, and how far the bubbles have risen. Each a
/// little different every time the picture's drawn anyway, and never a reason to draw it (they're equal whatever they are): a
/// new picture is a frame of XAML for the whole taskbar.
#[derive(Clone, Copy, Debug, Default)]
pub struct Drift {
    /// The star that's swapped bright for dim, or dim for bright.
    pub twinkle: Option<usize>,
    /// How far Earth has turned, and the angle of the Sun from us past it (0: full, as from the Moon at new moon), in radians.
    pub turn: f32,
    pub phase: f32,
    /// How far the bubbles have risen, in units.
    pub rise: f32,
}

impl PartialEq for Drift {
    fn eq(&self, _: &Drift) -> bool {
        true
    }
}

/// Everything the picture shows: what it's drawn from, and what tells one picture from another.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Scene {
    /// How full, 0 to 100.
    pub level: f32,
    pub fill: Fill,
    /// Big across the flag, and small under that.
    pub words: String,
    pub small: Option<String>,
    /// The signal's lost: grey, and no glint on his visor.
    pub lost: bool,
    /// The urine processor's distilling it.
    pub bubbles: bool,
    /// The amber light: nearly full.
    pub full: bool,
    /// The whirlpool of a flush, turned this far.
    pub swirl: Option<f32>,
    /// Freshly planted: the folds' phase, and how much of them is left (1 to 0). The pee sloshes with it.
    pub ripple: Option<(f32, f32)>,
    /// A bar over the moon saying this: SEE SETTINGS.
    pub bar: Option<&'static str>,
    pub pose: Pose,
    /// His legs crossed: the tank's nearly full, and so's he.
    pub crossed: bool,
    /// The ISS going over: how far across, in `PASS_STEPS`.
    pub pass: Option<u8>,
    /// A drop falling into the pee, how far (0 to 4; 5, its splash), as the level's just gone up.
    pub drop: Option<u8>,
    /// The bug's P dripping: how far the drop's got (0 to 2).
    pub drip: Option<u8>,
    pub onair: Option<OnAir>,
    pub lower: Option<Card>,
    /// A video's credit, in the bottom left, a line each.
    pub credit: Option<Vec<String>>,
    pub drift: Drift,
}

/// The ISS crosses in this many steps.
pub(crate) const PASS_STEPS: u8 = 30;

fn shade(c: Rgb, k: f32) -> Rgb {
    c.map(|v| (f32::from(v) * k).clamp(0.0, 255.0) as u8)
}

fn blend(c: Rgb, to: Rgb, a: f32) -> Rgb {
    std::array::from_fn(|i| (f32::from(c[i]) * (1.0 - a) + f32::from(to[i]) * a) as u8)
}

/// The canvas, with the mock's units mapped onto it: `s` pixels a unit, from (`ox`, `oy`).
struct Paint<'c, 'a> {
    c: &'c mut Canvas<'a>,
    s: f32,
    ox: f32,
    oy: f32,
}

impl<'c, 'a> Paint<'c, 'a> {
    /// The scene's units on `c`: as big as fit, in the middle.
    fn on(c: &'c mut Canvas<'a>) -> Paint<'c, 'a> {
        let scale = (c.w as f32 / W).min(c.h as f32 / H).max(0.01);
        let (ox, oy) = (((c.w as f32 - W * scale) / 2.0).floor(), ((c.h as f32 - H * scale) / 2.0).floor());
        Paint { c, s: scale, ox, oy }
    }
}

impl Paint<'_, '_> {
    fn px(&self, x: f32) -> i64 {
        (self.ox + x * self.s).round() as i64
    }

    fn py(&self, y: f32) -> i64 {
        (self.oy + y * self.s).round() as i64
    }

    fn set(&mut self, x: i64, y: i64, col: Rgb) {
        if x >= 0 && y >= 0 {
            self.c.set(x as usize, y as usize, col);
        }
    }

    fn get(&self, x: i64, y: i64) -> Rgb {
        if x < 0 || y < 0 || x as usize >= self.c.w || y as usize >= self.c.h {
            return SPACE;
        }
        let at = (y as usize * self.c.w + x as usize) * 4;
        [self.c.px[at + 2], self.c.px[at + 1], self.c.px[at]]
    }

    /// A rectangle in pixels, `col` laid over what's there `a` of the way.
    fn tint(&mut self, (x0, y0, x1, y1): (i64, i64, i64, i64), col: Rgb, a: f32) {
        for y in y0.max(0)..y1.min(self.c.h as i64) {
            for x in x0.max(0)..x1.min(self.c.w as i64) {
                let c = self.get(x, y);
                self.set(x, y, blend(c, col, a));
            }
        }
    }

    /// A rectangle in units: every pixel it covers, and at least one.
    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, col: Rgb) {
        let (x0, y0) = (self.px(x), self.py(y));
        let (x1, y1) = (self.px(x + w).max(x0 + 1), self.py(y + h).max(y0 + 1));
        for py in y0..y1 {
            for px in x0..x1 {
                self.set(px, py, col);
            }
        }
    }

    fn dot(&mut self, x: f32, y: f32, col: Rgb) {
        self.rect(x, y, 1.0, 1.0, col);
    }

    /// The same, the other way round: the astronaut's drawn facing right, and stands facing left.
    fn rect_m(&mut self, x: f32, y: f32, w: f32, h: f32, col: Rgb) {
        self.rect(W - x - w, y, w, h, col);
    }

    fn dot_m(&mut self, x: f32, y: f32, col: Rgb) {
        self.rect_m(x, y, 1.0, 1.0, col);
    }

    /// Every pixel whose middle, in units, `inside` takes: for round things, smooth at any size.
    fn shape(&mut self, (x0, y0, x1, y1): (f32, f32, f32, f32), inside: impl Fn(f32, f32) -> Option<Rgb>) {
        for py in self.py(y0)..self.py(y1) + 1 {
            for px in self.px(x0)..self.px(x1) + 1 {
                let (u, v) = ((px as f32 + 0.5 - self.ox) / self.s, (py as f32 + 0.5 - self.oy) / self.s);
                if let Some(col) = inside(u, v) {
                    self.set(px, py, col);
                }
            }
        }
    }

    /// How many pixels a dot of the letters is: `big` dots a unit, in whole pixels.
    fn dots(&self, big: f32) -> i64 {
        ((big * self.s).floor() as i64).max(1)
    }

    /// `text` with its top left at pixel (`x`, `y`), `d` pixels a dot, with an edge of `edge` round it if there's one.
    fn text(&mut self, text: &str, x: i64, y: i64, d: i64, col: Rgb, edge: Option<Rgb>) {
        let lit: Vec<(i64, i64)> = text
            .chars()
            .enumerate()
            .flat_map(|(i, ch)| glyph(ch).into_iter().enumerate().flat_map(move |(ry, row)| (0..3).filter(move |rx| row & (4 >> rx) != 0).map(move |rx| ((i as i64 * 4 + rx) * d, ry as i64 * d))))
            .collect();
        let line = (d / 2).max(1);
        if let Some(edge) = edge {
            for (dx, dy) in &lit {
                for ey in -line..d + line {
                    for ex in -line..d + line {
                        self.set(x + dx + ex, y + dy + ey, edge);
                    }
                }
            }
        }
        for (dx, dy) in &lit {
            for ey in 0..d {
                for ex in 0..d {
                    self.set(x + dx + ex, y + dy + ey, col);
                }
            }
        }
    }

    /// The bottom of the mock, in pixels: where the bug, the bands and the credits sit on.
    fn bottom(&self) -> i64 {
        self.c.h as i64 - self.oy.round() as i64
    }
}

pub(crate) fn text_width(text: &str, d: i64) -> i64 {
    (text.chars().count() as i64 * 4 - 1).max(0) * d
}

/// Whether the pixel font can say `text` on a line: no more than `LINE` letters, and a glyph for each.
#[cfg(test)]
pub(crate) fn fits(text: &str) -> bool {
    text.chars().count() <= LINE && text.chars().all(|c| c == ' ' || glyph(c) != [0; 5])
}

/// The sky, Earth, the ground, its craters and his boot prints.
fn scene(p: &mut Paint, s: &Scene) {
    for (i, (x, y, dim)) in STARS.into_iter().enumerate() {
        let dim = dim != (s.drift.twinkle == Some(i));
        p.dot(x, y, if dim { STAR_DIM } else { STAR });
    }
    // Earth, risen over the astronaut's shoulder: turning, its land and its ice, and lit as the Sun has it.
    let (turn, sun) = (s.drift.turn, (s.drift.phase.sin(), s.drift.phase.cos()));
    p.shape((54.0, 1.0, 63.0, 10.0), |u, v| {
        let (x, y) = ((u - 58.5) / 4.06, (v - 5.5) / 4.06);
        let r2 = x * x + y * y;
        if r2 > 1.0 {
            return None;
        }
        let z = (1.0 - r2).sqrt();
        let (lon, lat) = (x.atan2(z) + turn, y.clamp(-1.0, 1.0).asin());
        let land = (3.0 * lon).sin() * (2.0 * lat).cos() + 0.7 * (5.0 * lon + 1.3).sin() * (3.0 * lat + 0.4).sin() > 0.45;
        let col = if lat.abs() > 1.1 {
            ICE
        } else if land {
            LAND
        } else {
            EARTH
        };
        let lit = x * sun.0 + z * sun.1;
        Some(if lit < -0.12 { shade(col, 0.36) } else if lit < 0.12 { shade(col, 0.62) } else { col })
    });
    // The ground, a low hill, out to the screen's edges.
    let (left, right) = (-p.ox / p.s, (p.c.w as f32 - p.ox) / p.s);
    let top = |u: f32| 40.0 + ((u - 36.5) / 34.0).powi(2) * 4.0;
    let edge = 1.0 / p.s;
    p.shape((left, 39.0, right, H + p.oy / p.s), |u, v| {
        let t = top(u);
        (v >= t).then_some(if v < t + edge.max(1.0) { GROUND_TOP } else { GROUND })
    });
    for (x, y) in [(24.0, 45.0), (57.0, 45.0)] {
        p.rect(x, y, 3.0, 1.0, CRATER);
        p.dot(x + 1.0, y - 1.0, CRATER);
    }
    for (x, y) in [(37.0, 42.0), (34.0, 43.0), (44.0, 43.0), (47.0, 42.0)] {
        p.rect(x, y, 2.0, 1.0, CRATER);
    }
}

/// The ISS, going over: a body and its arrays, left to right across the sky.
fn station(p: &mut Paint, step: u8) {
    let (left, right) = (-p.ox / p.s, (p.c.w as f32 - p.ox) / p.s);
    let f = f32::from(step) / f32::from(PASS_STEPS - 1);
    let x = (left - 3.0 + (right - left + 6.0) * f).round();
    let y = (3.4 - (f * std::f32::consts::PI).sin() * 1.4).round();
    p.dot(x - 2.0, y, PANEL);
    p.dot(x - 1.0, y, GREY_LIGHT);
    p.dot(x, y, WHITE);
    p.dot(x + 1.0, y, GREY_LIGHT);
    p.dot(x + 2.0, y, PANEL);
    if p.s >= 1.5 {
        p.dot(x - 2.0, y - 1.0, PANEL);
        p.dot(x + 2.0, y - 1.0, PANEL);
        p.dot(x - 2.0, y + 1.0, PANEL);
        p.dot(x + 2.0, y + 1.0, PANEL);
    }
}

/// A limb, two units thick, from one point to another, in the astronaut's own (mirrored) units.
fn limb(p: &mut Paint, (x0, y0): (f32, f32), (x1, y1): (f32, f32), col: Rgb) {
    let steps = (x1 - x0).abs().max((y1 - y0).abs()).max(1.0) as i32;
    let across = if (y1 - y0).abs() > (x1 - x0).abs() { (1.0, 0.0) } else { (0.0, 1.0) };
    for i in 0..=steps {
        let k = i as f32 / steps as f32;
        let (x, y) = ((x0 + (x1 - x0) * k).round(), (y0 + (y1 - y0) * k).round());
        p.dot_m(x, y, col);
        p.dot_m(x + across.0, y + across.1, col);
    }
}

fn astronaut(p: &mut Paint, s: &Scene) {
    let up = if let Pose::Hop(n) = s.pose { f32::from(n) } else { 0.0 };
    // The dance bends his knees: all of him but his boots a unit down.
    let dy = if s.pose == Pose::Dance(true) { 1.0 } else { 0.0 } - up;
    let feet = -up;
    p.rect_m(6.0, 22.0 + dy, 3.0, 9.0, PACK);
    p.rect_m(9.0, 22.0 + dy, 8.0, 10.0, SUIT);
    p.rect_m(9.0, 22.0 + dy, 1.0, 10.0, SUIT_SHADE);
    let (top, bottom) = (32.0 + dy, 38.0 + feet);
    let rows = (bottom - top).max(1.0) as i32;
    if s.crossed {
        // Knock-kneed: his knees pressed together, his boots apart, the far leg in shade. He needs to go.
        for r in 0..rows {
            let k = r as f32 / (rows - 1).max(1) as f32;
            let inward = (1.0 - (2.0 * k - 1.0).abs()) * 1.6;
            p.rect_m(14.0 - inward, top + r as f32, 3.0, 1.0, SUIT_SHADE);
            p.rect_m(10.0 + inward, top + r as f32, 3.0, 1.0, SUIT);
        }
    } else {
        p.rect_m(10.0, top, 3.0, bottom - top, SUIT);
        p.rect_m(14.0, top, 3.0, bottom - top, SUIT);
        p.rect_m(10.0, top, 1.0, bottom - top, SUIT_SHADE);
    }
    p.rect_m(9.0, 38.0 + feet, 4.0, 2.0, BOOT);
    p.rect_m(14.0, 38.0 + feet, 4.0, 2.0, BOOT);
    if up > 0.0 {
        // Kicked-up dust, where his boots were.
        for (x, y) in [(8.0, 39.0), (19.0, 39.0), (7.0, 38.0), (20.0, 38.0)] {
            p.dot_m(x, y, DUST);
        }
    }
    // His helmet: round, at any size. Its visor turned to us, or tipped down to his watch.
    p.shape((W - 19.0, 13.0 + dy, W - 8.0, 23.0 + dy), |u, v| ((W - u - 13.5).powi(2) + (v - 18.0 - dy).powi(2) <= 22.0).then_some(SUIT));
    let (vx, vy) = match s.pose {
        Pose::Look => (11.0, 15.0),
        Pose::Wrist => (13.0, 16.0),
        _ => (13.0, 15.0),
    };
    p.rect_m(vx, vy + dy, 5.0, 4.0, VISOR);
    // No glint without a signal: nobody's looking. With the ISS going over, it follows it.
    if !s.lost {
        let g = match (s.pose, s.pass) {
            (Pose::Look, _) => 13.0,
            (_, Some(step)) => 16.0 - (f32::from(step) / f32::from(PASS_STEPS - 1) * 3.0).round(),
            _ => 16.0,
        };
        p.dot_m(g, vy + dy, GLINT);
        p.dot_m(g + 1.0, vy + dy + 1.0, GLINT);
    }
    // His arm: up to the pole, as a rule. Its glove a shade darker.
    let at = |x: f32, y: f32| (x, y + dy);
    match s.pose {
        Pose::Wrist => {
            limb(p, at(17.0, 24.0), at(19.0, 24.0), SUIT);
            limb(p, at(19.0, 24.0), at(19.0, 21.0), SUIT);
            p.rect_m(19.0, 20.0 + dy, 2.0, 1.0, SUIT_SHADE);
            p.dot_m(19.0, 22.0 + dy, WATCH);
        }
        Pose::Salute => {
            limb(p, at(17.0, 23.0), at(20.0, 20.0), SUIT);
            limb(p, at(20.0, 20.0), at(18.0, 15.0), SUIT);
            p.rect_m(16.0, 14.0 + dy, 4.0, 1.0, SUIT_SHADE);
        }
        Pose::Dance(_) => {
            // A hand where it'd help.
            limb(p, at(16.0, 24.0), at(17.0, 29.0), SUIT_SHADE);
            p.rect_m(15.0, 30.0 + dy, 3.0, 2.0, GLOVE);
        }
        Pose::Tap => {
            limb(p, at(17.0, 25.0), at(20.0, 22.0), SUIT);
            p.rect_m(20.0, 21.0 + dy, 2.0, 2.0, SUIT_SHADE);
        }
        _ => {
            limb(p, at(17.0, 24.0), at(20.0, 21.0), SUIT);
            p.rect_m(20.0, 20.0 + dy, 2.0, 2.0, SUIT_SHADE);
        }
    }
}

/// The pole, into the ground, and Apollo's bar along the flag's top: there's no wind on the moon.
fn pole(p: &mut Paint) {
    p.rect(POLE_X, 4.0, 1.0, 38.0, POLE);
    bar(p);
}

fn bar(p: &mut Paint) {
    p.rect(FX - 1.0, 5.0, POLE_X - FX + 2.0, 1.0, POLE);
}

/// The flag's pixels: left, top, right and bottom, the bottom and right not in it.
fn flag_box(p: &Paint) -> (i64, i64, i64, i64) {
    (p.px(FX), p.py(FY), p.px(FX + FW), p.py(FY + FH))
}

/// The pee's surface, in pixels, at pixel column `x`: level, and tipped while it sloshes.
fn surface(p: &Paint, s: &Scene, x: i64) -> i64 {
    let (l, t, r, b) = flag_box(p);
    let level = b as f32 - (b - t) as f32 * s.level.clamp(0.0, 100.0) / 100.0;
    let tip = s.ripple.map_or(0.0, |(phase, amount)| (phase * 1.7).sin() * amount * 1.6 * p.s);
    let across = (x - l) as f32 / (r - l).max(1) as f32 * 2.0 - 1.0;
    let at = if s.level > 0.0 && s.level < 100.0 { level + tip * across } else { level };
    (at.round() as i64).clamp(t, b)
}

fn flag(p: &mut Paint, s: &Scene) {
    let (l, t, r, b) = flag_box(p);
    let (fill, dark) = match s.fill {
        Fill::Urine => (PEE, PEE_DARK),
        Fill::Waste => (WASTE, WASTE_DARK),
        Fill::Water => (WATER, WATER_DARK),
    };
    // From the hem up to the level, and its surface a shade darker.
    let line = (p.s.round() as i64).max(1);
    for x in l..r {
        let level = surface(p, s, x);
        for y in t..b {
            let inside = y >= level;
            let col = if s.lost {
                if inside { shade(GREY_LIGHT, 0.8) } else { GREY }
            } else if inside {
                if y < level + line && s.level > 0.0 { dark } else { fill }
            } else {
                NAVY
            };
            p.set(x, y, col);
        }
    }
    // Its free end and its hem, a shade darker.
    for y in t..b {
        for x in l..l + line {
            let c = p.get(x, y);
            p.set(x, y, shade(c, 0.75));
        }
    }
    for y in b - line..b {
        for x in l + line..r {
            let c = p.get(x, y);
            p.set(x, y, shade(c, 0.75));
        }
    }
    if s.bubbles && !s.lost {
        // Rising, a little further each time the picture's drawn.
        let filled = (FH * s.level / 100.0).round() as i32;
        let room = (filled - 4).max(1) as f32;
        for i in 0..6 {
            let bx = FX + 3.0 + ((i * 7 + 6) % (FW as i32 - 6)) as f32;
            let by = FY + FH - 3.0 - ((i * 5 + 4) as f32 + s.drift.rise * (1.0 + i as f32 * 0.15)).rem_euclid(room).floor();
            p.dot(bx, by, WHITE);
            p.dot(bx + 1.0, by, BUBBLE);
        }
    }
    if let Some(turn) = s.swirl {
        let (cx, cy) = (FX + (FW / 2.0).floor(), FY + (FH / 2.0).floor() + 2.0);
        let steps = (220.0 * p.s) as i32;
        for k in 0..steps {
            let k = k as f32 / p.s;
            let (a, r) = (k * 0.09 + turn, 11.0 - k * 0.05);
            if r <= 0.0 {
                break;
            }
            let (x, y) = (cx + a.cos() * r * 1.6, cy + a.sin() * r * 0.8);
            p.dot(x.round(), y.round(), PEE);
            p.dot(x.round(), y.round() + 1.0, PEE_DARK);
        }
    }
    let (big, small) = (p.dots(2.0), p.dots(1.0));
    let tall = 5 * big + s.small.as_ref().map_or(0, |_| 3 * small + 5 * small);
    let top = t + ((b - t) - tall) / 2;
    let words = if s.lost { LOST_WORDS } else { WHITE };
    p.text(&s.words, l + ((r - l) - text_width(&s.words, big)) / 2, top, big, words, Some(BLACK));
    if let Some(under) = &s.small {
        p.text(under, l + ((r - l) - text_width(under, small)) / 2, top + 5 * big + 3 * small, small, if s.lost { [190, 192, 200] } else { WHITE }, Some(BLACK));
    }
    if s.full && !s.lost {
        p.rect(FX + 2.0, FY + 1.0, 3.0, 3.0, AMBER);
    }
}

/// A drop from the bar into the pee, by the pole: the level's just gone up. Then its splash.
fn drop(p: &mut Paint, s: &Scene, stage: u8) {
    let x = FX + FW - 6.0;
    let landed = (surface(p, s, p.px(x)) as f32 - p.oy) / p.s;
    if stage >= 5 {
        p.dot(x - 1.0, landed - 1.0, BUBBLE);
        p.dot(x + 1.0, landed - 1.0, BUBBLE);
        p.dot(x - 2.0, landed - 2.0, PEE);
        p.dot(x + 2.0, landed - 2.0, PEE);
        return;
    }
    let y = FY + 1.0 + (landed - FY - 2.0).max(0.0) * f32::from(stage) / 4.0;
    p.dot(x, y.round(), PEE);
    if stage > 0 {
        p.dot(x, y.round() - 1.0, PEE_DARK);
    }
}

/// Freshly planted: folds of light and shade, more the further from the pole, and the hem rising and falling.
fn ripple(p: &mut Paint, phase: f32, amount: f32) {
    let (l, t, r, b) = flag_box(p);
    let line = (p.s.round() as i64).max(1);
    let span = (r - l - 1).max(1) as f32;
    for x in l..r {
        let from_pole = (r - 1 - x) as f32;
        let reach = from_pole / span;
        let fold = (from_pole / p.s * 0.5 + phase).sin() * reach * amount;
        for y in t..b {
            let c = p.get(x, y);
            p.set(x, y, shade(c, 1.0 + 0.16 * fold));
        }
        if fold > 0.5 {
            let hem = p.get(x, b - 1);
            for y in b..b + line {
                p.set(x, y, hem);
            }
        } else if fold < -0.5 {
            for y in b - line..b {
                p.set(x, y, SPACE);
            }
        }
    }
}

/// PTV's bug: white, seen through, with a shadow down and to the right. Its P drips, now and then, as the logo's does.
fn bug(p: &mut Paint, drip: Option<u8>) {
    let d = p.dots(1.0);
    let (x0, y0) = (p.px(2.0), p.bottom() - 8 * d);
    let lit: Vec<(i64, i64)> = BUG.iter().enumerate().flat_map(|(y, row)| row.bytes().enumerate().filter(|(_, b)| *b != b'.').map(move |(x, _)| (x as i64, y as i64))).collect();
    for (x, y) in &lit {
        if !lit.contains(&(x + 1, y + 1)) {
            for ey in 0..d {
                for ex in 0..d {
                    let (px, py) = (x0 + (x + 1) * d + ex, y0 + (y + 1) * d + ey);
                    let c = p.get(px, py);
                    p.set(px, py, blend(c, BLACK, 0.55));
                }
            }
        }
    }
    for (x, y) in &lit {
        for ey in 0..d {
            for ex in 0..d {
                let (px, py) = (x0 + x * d + ex, y0 + y * d + ey);
                let c = p.get(px, py);
                p.set(px, py, blend(c, WHITE, 0.78));
            }
        }
    }
    // The drop: the P's foot gone yellow, a drop swelling under it, then falling, and gone off the bottom.
    let rows: &[(i64, Rgb)] = match drip {
        Some(0) => &[(4, PEE_DARK), (5, PEE), (6, PEE)],
        Some(_) => &[(5, PEE_DARK), (6, PEE_DARK), (7, PEE)],
        None => &[],
    };
    for (y, col) in rows {
        p.tint((x0, y0 + y * d, x0 + d, y0 + (y + 1) * d), *col, 1.0);
    }
}

/// A bar across the picture, over the moon, saying `words`: as a set says what's wrong.
fn notice(p: &mut Paint, words: &str) {
    let d = p.dots(1.0);
    let (w, h) = (text_width(words, d) + 6 * d, 9 * d);
    let (x, y) = ((p.c.w as i64 - w) / 2, p.py(FY + FH) + 2 * d);
    for py in y..y + h {
        for px in x..x + w {
            p.set(px, py, [14, 72, 178]);
        }
    }
    p.text(words, x + 3 * d, y + 2 * d, d, WHITE, None);
}

/// The box over the sky, top left, saying how live it is: LIVE in red, with its dot; TAPE DELAY in grey; LOS in amber.
fn onair(p: &mut Paint, on: &OnAir) {
    let d = p.dots(1.0);
    let dot = if on.tone == Tone::Live { 3 * d } else { 0 };
    let (x, y) = (p.px(FX - 1.0).max(0), 0);
    let (w, h) = (text_width(&on.words, d) + 2 * d + dot, (p.py(FY) - y).clamp(6 * d, 7 * d));
    let back = match on.tone {
        Tone::Live => RED,
        Tone::Delay => TAPE,
        Tone::Lost => LOST_BOX,
    };
    p.tint((x, y, x + w, y + h), back, 1.0);
    if on.dot && on.tone == Tone::Live {
        p.tint((x + d, y + 3 * d, x + 3 * d, y + 5 * d), WHITE, 1.0);
    }
    p.text(&on.words, x + d + dot, y + d, d, WHITE, None);
}

/// A lower third, on a band over the ground: its tab, its red rule, its line.
fn lower(p: &mut Paint, card: &Card) {
    let d = p.dots(1.0);
    let x = p.px(2.0);
    let top = p.bottom() - 8 * d;
    let w = x + text_width(&card.line, d) + 3 * d;
    p.tint((0, top, w.max(x + 12 * d), p.bottom()), BLACK, 0.82);
    p.tint((0, top, w.max(x + 12 * d), top + d), RED, 1.0);
    p.text(&card.line, x, top + 2 * d, d, WHITE, None);
    if let Some(kicker) = &card.kicker {
        let tab = top - 7 * d;
        p.tint((0, tab, x + text_width(kicker, d) + 2 * d, top), RED, 1.0);
        p.text(kicker, x, tab + d, d, WHITE, None);
    }
}

/// A video's credit, as the 80s' were: white with a black edge, flush left, a line each, its last line's foot at `foot`.
fn credit(p: &mut Paint, lines: &[String], x: i64, foot: i64) {
    let d = p.dots(1.0);
    let pitch = 7 * d;
    let n = lines.len() as i64;
    for (i, line) in lines.iter().enumerate() {
        p.text(line, x, foot - 5 * d - (n - 1 - i as i64) * pitch, d, WHITE, Some(BLACK));
    }
}

/// Draws `s` on the whole of `c`.
pub(crate) fn draw(c: &mut Canvas, s: &Scene) {
    c.fill(SPACE);
    let mut p = Paint::on(c);
    scene(&mut p, s);
    if let Some(step) = s.pass {
        station(&mut p, step);
    }
    astronaut(&mut p, s);
    pole(&mut p);
    flag(&mut p, s);
    if let Some((phase, amount)) = s.ripple {
        ripple(&mut p, phase, amount);
    }
    if let Some(stage) = s.drop.filter(|_| !s.lost) {
        drop(&mut p, s, stage);
    }
    bar(&mut p);
    if let Some(words) = s.bar {
        notice(&mut p, words);
    }
    if let Some(on) = &s.onair {
        onair(&mut p, on);
    }
    // The band or the credit has the bottom left while it's up, as a broadcast's graphics do: the bug steps aside.
    if let Some(lines) = &s.credit {
        let (x, foot) = (p.px(2.0), p.bottom() - 2 * p.dots(1.0));
        credit(&mut p, lines, x, foot);
    } else if let Some(card) = &s.lower {
        lower(&mut p, card);
    } else {
        bug(&mut p, s.drip);
    }
}

/// A homage's credit, over its last picture: in the bottom left, over the bug the homage has, as the bumps draw it there.
pub(crate) fn credit_over(c: &mut Canvas, lines: &[String]) {
    let d = ((c.w as f32 / W).min(c.h as f32 / H) + 1e-4).floor().max(1.0) as i64;
    let mut p = Paint::on(c);
    let foot = p.c.h as i64 - 9 * d;
    credit(&mut p, lines, 2 * d, foot);
}

/// A VHS tape's tracking going, over `still` (the picture as it was, BGRA): rows pushed sideways by a hash of the row and `n`, a
/// band of them torn and lighter, and the bottom rows' head-switching noise.
pub(crate) fn tracking(c: &mut Canvas, still: &[u8], n: u32) {
    let (w, h) = (c.w, c.h);
    if still.len() != w * h * 4 {
        return;
    }
    let noise = |a: u32, b: u32| {
        let mut x = a.wrapping_mul(0x9E37_79B9) ^ b.wrapping_mul(0x85EB_CA6B) ^ n.wrapping_mul(0xC2B2_AE35);
        x ^= x >> 15;
        x = x.wrapping_mul(0x2C1B_3C6D);
        x ^ (x >> 12)
    };
    let band = (h as u32 * (2 + n * 3) / 8) as usize;
    let tall = (h / 6).max(2);
    for y in 0..h {
        let torn = (band..band + tall).contains(&y);
        let jolt = if torn { (noise(y as u32, 1) % (w as u32 / 6 + 2)) as i64 + 2 } else if y + h / 12 >= h { (noise(y as u32, 2) % 5) as i64 - 2 } else { (noise(y as u32 / 3, 3) % 3) as i64 - 1 };
        for x in 0..w {
            let from = (x as i64 - jolt).rem_euclid(w as i64) as usize;
            let at = (y * w + x) * 4;
            let mut px = [still[(y * w + from) * 4], still[(y * w + from) * 4 + 1], still[(y * w + from) * 4 + 2]];
            if torn {
                let lift = (noise(x as u32 / 2, y as u32) % 90) as u8;
                px = px.map(|v| v.saturating_add(lift / 2 + 30));
            }
            c.px[at..at + 4].copy_from_slice(&[px[0], px[1], px[2], 255]);
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn live(level: f32) -> Scene {
        Scene { level, words: format!("{level}%"), ..Scene::default() }
    }

    pub(crate) fn at(px: &[u8], w: usize, x: usize, y: usize) -> Rgb {
        let i = (y * w + x) * 4;
        [px[i + 2], px[i + 1], px[i]]
    }

    pub(crate) fn drawn(s: &Scene, w: usize, h: usize) -> Vec<u8> {
        let mut px = vec![0; w * h * 4];
        draw(&mut Canvas { w, h, px: &mut px }, s);
        px
    }

    #[test]
    fn the_flag_fills_from_its_hem_to_the_level() {
        let px = drawn(&live(29.0), 64, 48);
        // Near its hem it's pee; near its top, navy; the corner by the pole's bar is the bar.
        assert_eq!(at(&px, 64, 38, 29), PEE);
        assert_eq!(at(&px, 64, 38, 8), NAVY);
        assert_eq!(at(&px, 64, 41, 20), POLE);
        assert_eq!(at(&px, 64, 20, 5), POLE, "Apollo's bar");
        let full = drawn(&live(100.0), 64, 48);
        assert_eq!(at(&full, 64, 38, 8), PEE);
        let empty = drawn(&live(0.0), 64, 48);
        assert_eq!((at(&empty, 64, 38, 29), at(&empty, 64, 38, 31)), (NAVY, shade(NAVY, 0.75)), "empty: navy to the hem, a shade darker");
    }

    #[test]
    fn every_state_looks_different() {
        let base = live(61.0);
        let card = Card { kicker: None, line: "WASTE 71%".into() };
        let looks = [
            base.clone(),
            Scene { bubbles: true, ..base.clone() },
            Scene { full: true, level: 94.0, ..base.clone() },
            Scene { lost: true, words: "LOS".into(), small: Some("61%".into()), ..base.clone() },
            Scene { swirl: Some(0.0), small: Some("FLUSH!".into()), level: 4.0, ..base.clone() },
            Scene { ripple: Some((1.1, 1.0)), ..base.clone() },
            Scene { fill: Fill::Waste, ..base.clone() },
            Scene { fill: Fill::Water, ..base.clone() },
            Scene { bar: Some("SEE SETTINGS"), ..base.clone() },
            Scene { pose: Pose::Wrist, ..base.clone() },
            Scene { pose: Pose::Salute, ..base.clone() },
            Scene { pose: Pose::Look, ..base.clone() },
            Scene { pose: Pose::Hop(2), ..base.clone() },
            Scene { pose: Pose::Tap, ..base.clone() },
            Scene { pose: Pose::Dance(true), crossed: true, ..base.clone() },
            Scene { pose: Pose::Dance(false), crossed: true, ..base.clone() },
            Scene { crossed: true, ..base.clone() },
            Scene { pass: Some(12), ..base.clone() },
            Scene { drop: Some(2), ..base.clone() },
            Scene { drip: Some(1), ..base.clone() },
            Scene { onair: Some(OnAir { words: "LIVE".into(), tone: Tone::Live, dot: true }), ..base.clone() },
            Scene { onair: Some(OnAir { words: "LIVE".into(), tone: Tone::Live, dot: false }), ..base.clone() },
            Scene { lower: Some(card.clone()), ..base.clone() },
            Scene { lower: Some(Card { kicker: Some("UP NEXT".into()), ..card }), ..base.clone() },
            Scene { credit: Some(vec!["DIRE STRAINS".into(), "PEE FOR NOTHING".into()]), ..base.clone() },
        ];
        let pictures: Vec<Vec<u8>> = looks.iter().map(|s| drawn(s, 85, 48)).collect();
        for (i, a) in pictures.iter().enumerate() {
            for (j, b) in pictures.iter().enumerate().skip(i + 1) {
                assert_ne!(a, b, "{i} and {j}");
            }
        }
        // Lost, the flag's grey and his visor has no glint.
        let has = |px: &[u8], c: Rgb| px.chunks(4).any(|p| [p[2], p[1], p[0]] == c);
        assert!(!has(&pictures[3], GLINT));
        assert!(has(&pictures[0], GLINT));
        assert!(has(&pictures[2], AMBER), "nearly full: the amber light");
        assert!(has(&pictures[9], WATCH), "his watch");
    }

    #[test]
    fn what_drifts_never_asks_for_a_picture_but_shows_in_the_next() {
        let a = live(40.0);
        let b = Scene { drift: Drift { twinkle: Some(3), turn: 2.0, phase: 2.5, rise: 3.0 }, ..a.clone() };
        assert_eq!(a, b, "the same picture, as far as sending one goes");
        assert_ne!(drawn(&a, 85, 48), drawn(&b, 85, 48), "but a different one when it's drawn");
        // Half an Earth: lit on one side, its night on the other.
        let half = drawn(&Scene { drift: Drift { phase: std::f32::consts::FRAC_PI_2, ..Drift::default() }, ..a.clone() }, 64, 48);
        let bright = |px: &[u8], x: usize| at(px, 64, x, 5).iter().map(|v| u32::from(*v)).sum::<u32>();
        assert!(bright(&half, 61) > 2 * bright(&half, 56), "{} {}", bright(&half, 61), bright(&half, 56));
    }

    #[test]
    fn the_bug_steps_aside_for_a_band_or_a_credit() {
        let plain = drawn(&live(40.0), 85, 48);
        let white = |px: &[u8]| (40..48).flat_map(|y| (12..22).map(move |x| (x, y))).filter(|(x, y)| at(px, 85, *x, *y)[0] > 200).count();
        assert!(white(&plain) > 10, "the bug");
        let banded = drawn(&Scene { lower: Some(Card { kicker: None, line: "DRINK 73%".into() }), ..live(40.0) }, 85, 48);
        assert!(at(&banded, 85, 40, 47)[0] < 60, "the band's black under its words");
        assert_eq!(at(&banded, 85, 1, 40), RED, "its red rule");
    }

    #[test]
    fn it_draws_at_any_size_with_more_detail_not_bigger_pixels() {
        for (w, h) in [(64, 48), (80, 60), (96, 72), (112, 84), (128, 96), (85, 48), (107, 60), (170, 96), (3, 2), (1, 1), (256, 256)] {
            let busy = Scene {
                ripple: Some((0.5, 1.0)),
                swirl: Some(1.0),
                bubbles: true,
                small: Some("FLUSH!".into()),
                bar: Some("SEE SETTINGS"),
                pose: Pose::Hop(3),
                crossed: true,
                pass: Some(PASS_STEPS - 1),
                drop: Some(5),
                drip: Some(2),
                onair: Some(OnAir { words: "TAPE DELAY".into(), tone: Tone::Delay, dot: true }),
                lower: Some(Card { kicker: Some("UP NEXT".into()), line: "HEADBANGERS BOWL".into() }),
                ..live(50.0)
            };
            let px = drawn(&busy, w, h);
            assert_eq!(px.len(), w * h * 4);
            let px = drawn(&Scene { credit: Some(vec!["A".into(), "B".into(), "C".into(), "D".into()]), ..busy }, w, h);
            assert_eq!(px.len(), w * h * 4);
            let mut over = vec![0; w * h * 4];
            credit_over(&mut Canvas { w, h, px: &mut over }, &["DIRE STRAINS".into()]);
            let mut glitched = vec![0; w * h * 4];
            tracking(&mut Canvas { w, h, px: &mut glitched }, &px, 1);
        }
        // At twice the size, the pee is where it was, at twice the place, and the letters are two pixels a dot.
        let big = drawn(&live(29.0), 128, 96);
        assert_eq!(at(&big, 128, 76, 58), PEE);
        assert_eq!(at(&big, 128, 76, 16), NAVY);
        let colors = |px: &[u8]| px.chunks(4).map(|p| [p[0], p[1], p[2]]).collect::<std::collections::HashSet<_>>().len();
        assert!(colors(&drawn(&live(29.0), 112, 84)) >= colors(&drawn(&live(29.0), 64, 48)) - 2);
    }

    #[test]
    fn tracking_pushes_rows_about_and_keeps_the_picture() {
        let still = drawn(&live(40.0), 85, 48);
        let mut a = vec![0; still.len()];
        let mut b = vec![0; still.len()];
        tracking(&mut Canvas { w: 85, h: 48, px: &mut a }, &still, 0);
        tracking(&mut Canvas { w: 85, h: 48, px: &mut b }, &still, 1);
        assert!(a != still && b != still && a != b);
        let same = a.chunks(4).zip(still.chunks(4)).filter(|(x, y)| x == y).count();
        assert!(same > still.len() / 4 / 3, "still the picture, mostly: {same}");
    }

    #[test]
    fn every_word_it_says_has_letters() {
        for word in ["0123456789%", "LOS", "FLUSH!", "??", "...", "OFF", "SEE SETTINGS", "WASTE", "DRINK", "'\"#+><&=*"] {
            for ch in word.chars().filter(|c| *c != ' ') {
                assert_ne!(glyph(ch), [0; 5], "{ch}");
            }
        }
        assert!(text_width("100%", 2) <= FW as i64);
        assert!(text_width("SEE SETTINGS", 1) + 6 <= W as i64);
        assert!(fits("WE'LL BE #1 +2%>") && !fits("SEVENTEEN LETTERS") && !fits("LOWER case"));
    }

    #[test]
    fn the_new_glyphs_are_each_their_own() {
        let new = ['\'', '"', '#', '+', '>', '<', '&', '=', '*'];
        let old: Vec<char> = ('A'..='Z').chain('0'..='9').chain("$.,:/?%!;()_-[]".chars()).collect();
        for (i, a) in new.iter().enumerate() {
            assert_ne!(glyph(*a), [0; 5], "{a}");
            for b in new[i + 1..].iter().chain(&old) {
                assert_ne!(glyph(*a), glyph(*b), "{a} and {b}");
            }
        }
    }
}
