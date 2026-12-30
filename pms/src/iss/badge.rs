//! PTV's bug on the Media Pimper's card, high fidelity, as a cable channel's of the 2000s was: its own logo, not the set's dots.
//!
//! - **The logo** is PTV's (pms-art's art.rs, `PTV`: a yellow block P standing out in blue, dripping, with "tv" sprayed over it in
//!   red), drawn again here from the same shapes (`logo`), crisp at whatever size it's drawn (crate::feed's shape.rs).
//! - **At rest** it's a see-through gray of itself, the logo's own lights and darks, 50 pixels tall in the bottom right inside title
//!   safe, with a soft shadow down and to the right: the "transparent grey version" the networks ran. What it's dressed in for the
//!   day (Santa's hat, the pumpkin) stays in color on the gray.
//! - **In full color** whenever the set's bug makes a move (look.rs's `Move`), wiped across it from its bottom left by a light in a
//!   quarter of a second, and wiped back over a second once it's at rest again: the color on the feed's own clock, smooth, while the
//!   move's own frames are the set's, frame for frame (`frame`). The moves are laid out for its corner: it walks off to the right,
//!   and back in from it.
//! - **Each picture of it is kept** (`Look`, a few dozen at most): at rest, and each frame of a move once it's drawn, gray and in
//!   color, with its shadow; a picture of the card lays the one it wants, the color between them as the fade has it.
//!
//! It's laid over whatever the card's channel draws (iss/feed.rs): the scene asks for it where the set's bug would be drawn (look.rs's
//! `bug`, bumps.rs's `Rows::bug`), and the feed lays it once the scene's drawn (`held`, `lay`), keeping what's under it, so that while
//! its color fades the feed lays it again there and nowhere else (iss/feed.rs's `fading`). Drawn straight onto what asked for it when
//! nothing's holding it (a picture drawn on its own). Only ever on the card: the sets keep their dots.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Instant;

use super::look::{Bug, Love, Move, Season, fill_rows, love};
use pms_draw::solid::Rgb;
use crate::feed::Rect;
use crate::feed::shape::{Ground, Layer, Map, Shade, Shape, Sprite, mix, render, render_n};

/// One of PTV's pictures, as the shapes' kit draws on it.
struct On<'a, S: ?Sized>(&'a mut S);

impl<S: super::fine::Surface + ?Sized> Ground for On<'_, S> {
    fn size(&self) -> (i64, i64) {
        self.0.size()
    }

    fn get(&self, x: i64, y: i64) -> Rgb {
        self.0.get(x, y)
    }

    fn put(&mut self, x: i64, y: i64, c: Rgb) {
        self.0.put(x, y, c);
    }
}

// --- PTV's logo -------------------------------------------------------------------------------------------------------------------
// pms-art's art.rs's `PTV`, its units its SVG's pixels: seven sides in blue, each edged in black; the P's face over them; two drips,
// each with a patch over where it meets the P's foot; and the tv, a black line under a red one.

/// What a layer of the logo is, for how it's painted.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Part {
    /// One of the P's sides, standing out in blue: its shade, 0 the darkest of three.
    Side(u8),
    /// The P's face.
    Face,
    /// Its drips.
    Drip,
    /// The black round its shapes.
    Edge,
    /// The black round the tv; the tv.
    TvEdge,
    Tv,
    /// Santa's hat: its red, its white.
    Hat,
    Fur,
    /// A jack-o'-lantern's candle, in the P's bowl; its stalk.
    Candle,
    Stalk,
    /// What it leaves about while it's moving, in color whatever it is: pee, dust, and its shadow on the ground under it.
    Pee,
    Dust,
    Ground,
    /// The partnership's (`partner`): the worm's red, the heart, the plus, a sparkle, and the black round them.
    Worm,
    Heart,
    Plus,
    Spark,
    Outline,
}

/// Its groups: the P (its sides, its face, the short drip), its long drip, the t, the v; and what's apart from it (drops, dust).
const G_P: usize = 0;
const G_DRIP: usize = 1;
const G_T: usize = 2;
const G_V: usize = 3;
const G_APART: usize = 4;
const GROUPS: usize = 5;

/// Its box, in its units (the black round it too), and its P's foot.
const LEFT: f32 = 116.0;
const TOP: f32 = 56.0;
const RIGHT: f32 = 941.0;
const BOTTOM: f32 = 763.0;
const FOOT: f32 = 640.0;
/// Its middle, across.
const MID: f32 = (LEFT + RIGHT) / 2.0;
/// A dot of the set's bug, in its units: the P's six rows are 580.
const DOT: f32 = 100.0;

const SIDES: [(&str, u8); 7] = [
    ("M330 166 L496 166 L560 206 L394 206 Z", 0),
    ("M330 304 L330 166 L394 206 L394 344 Z", 2),
    ("M640 60 L640 340 L704 380 L704 100 Z", 2),
    ("M640 340 L570 410 L634 450 L704 380 Z", 1),
    ("M570 410 L330 410 L394 450 L634 450 Z", 0),
    ("M330 410 L330 640 L394 680 L394 450 Z", 2),
    ("M330 640 L120 640 L184 680 L394 680 Z", 0),
];
const FACE: &str = "M120 60 L640 60 L640 340 L570 410 L330 410 L330 640 L120 640 Z M330 166 L496 166 L496 304 L330 304 Z";
const BOWL: &str = "M330 166 L496 166 L496 304 L330 304 Z";
/// The drips, the long one first, each with the patch that joins it to the P.
const DRIPS: [(&str, &str); 2] = [
    ("M142 640 C163 648 163 673.6 163 711 A25 25 0 1 0 181 711 C181 673.6 181 648 202 640 Z", "M145 630 L199 630 L199 644 L145 644 Z"),
    ("M244 640 C259 648 259 658.9 259 677 A17 17 0 1 0 273 677 C273 658.9 273 648 288 640 Z", "M247 630 L285 630 L285 644 L247 644 Z"),
];
/// The t: its stem and its bar.
const T: [&str; 2] = ["M562 318 C556 420 548 560 566 636 C574 668 604 670 634 648", "M424 474 C494 452 576 432 664 418"];

/// How the v stands: as the logo has it; its legs crossed, as it needs to go (the tank's 80% and more); mid-stride, walking.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Legs {
    Straight,
    Crossed,
    Stride,
}

impl Legs {
    fn lines(self) -> &'static [&'static str] {
        match self {
            Legs::Straight => &["M664 498 C690 556 704 612 722 652 C764 556 824 430 902 318"],
            Legs::Crossed => &["M664 498 C694 560 716 610 760 660", "M690 660 C744 560 824 430 902 318"],
            Legs::Stride => &["M664 498 C688 540 704 566 722 586 C764 520 824 420 902 318", "M722 586 L700 664", "M722 586 L752 664"],
        }
    }
}

const BLUES: [Rgb; 3] = [[20, 106, 166], [26, 124, 190], [30, 143, 214]];
const YELLOW: Rgb = [246, 210, 46];
const INK: Rgb = [17, 17, 17];
const RED: Rgb = [200, 32, 42];
const HAT_RED: Rgb = [206, 28, 36];
const FUR: Rgb = [246, 246, 244];
const ORANGE: Rgb = [240, 128, 24];
const ORANGE_DARK: Rgb = [176, 76, 10];
const CANDLE: Rgb = [255, 226, 96];
const STALK: Rgb = [70, 120, 40];
const DUST: Rgb = [196, 190, 180];
/// How wide the black round its shapes is, round the tv, and the tv.
const EDGE: f32 = 8.0;
const TV_EDGE: f32 = 78.0;
const TV: f32 = 54.0;

/// The logo's layers, bottom first: the v standing as `legs` has it, and dressed for `season`.
fn logo(legs: Legs, season: Option<Season>) -> Vec<Layer<Part>> {
    let mut l = Vec::new();
    let mut push = |shape: Shape, tag: Part, group: usize| l.push(Layer { shape, tag, group });
    if season == Some(Season::Pumpkin) {
        push(Shape::fill(BOWL), Part::Candle, G_P);
    }
    for (d, shade) in SIDES {
        push(Shape::fill(d), Part::Side(shade), G_P);
        push(Shape::edge(d, EDGE), Part::Edge, G_P);
    }
    push(Shape::fill(FACE), Part::Face, G_P);
    push(Shape::edge(FACE, EDGE), Part::Edge, G_P);
    for (i, (drip, patch)) in DRIPS.iter().enumerate() {
        let g = if i == 0 { G_DRIP } else { G_P };
        push(Shape::fill(drip), Part::Drip, g);
        push(Shape::edge(drip, EDGE), Part::Edge, g);
        push(Shape::fill(patch), Part::Drip, g);
    }
    if season == Some(Season::Pumpkin) {
        let stalk = "M356 62 L366 6 L404 12 L396 62 Z";
        push(Shape::fill(stalk), Part::Stalk, G_P);
        push(Shape::edge(stalk, EDGE), Part::Edge, G_P);
    }
    let v = legs.lines();
    for d in T {
        push(Shape::line(d, TV_EDGE), Part::TvEdge, G_T);
    }
    for d in v {
        push(Shape::line(d, TV_EDGE), Part::TvEdge, G_V);
    }
    for d in T {
        push(Shape::line(d, TV), Part::Tv, G_T);
    }
    for d in v {
        push(Shape::line(d, TV), Part::Tv, G_V);
    }
    if season == Some(Season::Santa) {
        // A cap over the P's top left corner, flopping right to its bobble, on a band of fur.
        let cap = "M112 52 C150 -110 300 -190 430 -118 C452 -104 462 -80 458 -56 C432 -86 372 -74 366 52 Z";
        push(Shape::fill(cap), Part::Hat, G_P);
        push(Shape::edge(cap, EDGE), Part::Edge, G_P);
        let band = "M96 30 C96 14 108 6 124 6 L360 6 C376 6 388 14 388 30 L388 74 C388 90 376 98 360 98 L124 98 C108 98 96 90 96 74 Z";
        push(Shape::fill(band), Part::Fur, G_P);
        push(Shape::edge(band, EDGE), Part::Edge, G_P);
        push(Shape::ellipse((458.0, -52.0), (46.0, 46.0)), Part::Fur, G_P);
    }
    l
}

// --- How it's drawn -----------------------------------------------------------------------------------------------------------------

/// How tall the logo is, in pixels of the card's 480 lines (its drips too); the gray it rests in, from its black to its white (a little
/// short of white, and its shadow dark, so that it reads over his white boots as well as the dark sky); how much of the picture it
/// covers at rest; and its shadow: how far down and right, how soft, and how dark.
const TALL: f32 = 50.0;
const LIFT: (f32, f32) = (34.0, 226.0);
const ALPHA: f32 = 0.72;
const SHADOW: (f32, f32, f32) = (3.0, 2.0, 0.8);
/// How much less of the picture it covers with the signal lost.
const LOST: f32 = 0.55;
/// Pixels a unit of the logo.
const K: f32 = TALL / (BOTTOM - TOP);
/// How long its color takes to come in, all of it, and to go, in ms.
const RISE_MS: f64 = 250.0;
const FALL_MS: f64 = 1000.0;
/// A dot of the card's graphics package, in its pixels: the set's dot on the card (fine.rs's `package`, 480 lines over 80).
const CARD_DOT: f32 = 6.0;

/// `c` in its gray: the logo's lights and darks, lifted a little off black.
fn gray(c: Rgb) -> Rgb {
    let y = (0.299 * f32::from(c[0]) + 0.587 * f32::from(c[1]) + 0.114 * f32::from(c[2])) / 255.0;
    let v = (LIFT.0 + (LIFT.1 - LIFT.0) * y).round().clamp(0.0, 255.0) as u8;
    [v, v, v]
}

/// How far along it is from its bottom left (0) to its top right (1), at `q` in its units: what its color's wiped across.
fn along(q: (f32, f32)) -> f32 {
    ((q.0 - LEFT) / (RIGHT - LEFT) + (BOTTOM - q.1) / (BOTTOM - TOP)) / 2.0
}

/// Where the wipe's front is with `c` of its color in, along it.
fn front(c: f32) -> f32 {
    -0.1 + c * 1.2
}

/// How much of its color it has at `q` (its units) while it has `c` of it: wiped in from its bottom left, the front a little soft.
fn wiped(c: f32, q: (f32, f32)) -> f32 {
    if c >= 1.0 {
        return 1.0;
    }
    if c <= 0.0 {
        return 0.0;
    }
    let f = front(c);
    1.0 - smooth(f - 0.05, f + 0.05, along(q))
}

fn smooth(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The bug as the set has it at a moment: what it's doing (look.rs's `Bug`), how full the tank is, whether its legs are crossed, the
/// signal's lost, and where the ISS's light is over it (in the card's pixels, across).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Moment {
    pub bug: Bug,
    pub level: f32,
    pub crossed: bool,
    pub lost: bool,
    pub light: Option<f32>,
}

impl Moment {
    /// Whether it's in color now: making a move (all but filling, whose color is the pee it fills with), coming back after a bump,
    /// going down the drain.
    fn colored(&self) -> bool {
        self.bug.back.is_some() || self.bug.flush.is_some() || self.bug.mv.is_some_and(|(mv, _)| mv != Move::Fill)
    }

    /// What it looks like, for keeping its pictures: the same for anything that looks the same, where it is aside, and its light
    /// to the pixel.
    fn key(&self, at: (i64, i64)) -> Key {
        Key { bug: self.bug, level: self.level.round() as i32, crossed: self.crossed, lost: self.lost, light: self.light.map(|x| (x - at.0 as f32).round() as i32) }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
struct Key {
    bug: Bug,
    level: i32,
    crossed: bool,
    lost: bool,
    light: Option<i32>,
}

/// What it's painted in for a moment of the skins it tries on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Skin {
    Chrome,
    Gold,
    Leopard,
    Rainbow,
}

/// A picture of it: where each of its groups is (in its units), and in pixels (`shift`); its legs; what's lit on it (a glint down it,
/// the ISS's light, in its units); how much of the P's filled with pee (to how much of its height, and whether the t and the v have
/// gone red); its skin; whether its drop shadow's on, or a shadow on the ground under it instead (how far off it it is); its other
/// side showing as it turns (how wide it looks, and whether it's the back); nothing of it below its foot (going down the drain);
/// none of the logo, only what it's left about; and what it's left about.
#[derive(Clone, Debug)]
struct Frame {
    maps: [Map; GROUPS],
    shift: (f32, f32),
    legs: Legs,
    glint: Option<f32>,
    column: Option<f32>,
    fill: Option<(f32, bool, bool)>,
    skin: Option<Skin>,
    drop_shadow: bool,
    ground: Option<f32>,
    turn: Option<(f32, bool)>,
    clip: bool,
    hidden: bool,
    bits: Vec<(Shape, Part)>,
}

impl Frame {
    fn rest(m: &Moment) -> Frame {
        Frame {
            maps: [Map::ID; GROUPS],
            shift: (0.0, 0.0),
            legs: if m.crossed { Legs::Crossed } else { Legs::Straight },
            glint: None,
            column: None,
            fill: None,
            skin: None,
            drop_shadow: !m.lost,
            ground: None,
            turn: None,
            clip: false,
            hidden: false,
            bits: Vec::new(),
        }
    }

    /// All of it moved by `m` (in its units).
    fn all(&mut self, m: Map) {
        for g in &mut self.maps {
            *g = g.then(m);
        }
    }

    /// Pee splashed either side of its foot.
    fn splash(&mut self) {
        for x in [60.0, 1000.0] {
            self.bits.push((Shape::ellipse((x, 610.0), (30.0, 26.0)), Part::Pee));
        }
    }
}

/// What the card draws of the bug for `m`, as the set's look.rs reads it (`bug_look`), frame for frame, laid out for the bottom right:
/// None, nothing (walked off).
fn frame(m: &Moment) -> Option<Frame> {
    let mut fr = Frame::rest(m);
    fr.column = m.light;
    let foot = (MID, FOOT);
    if let Some((f, drain)) = m.bug.back {
        match (f, drain) {
            (0, false) => fr.all(Map::shift(0.0, -5.0 * DOT)),
            (1, false) => fr.all(Map::shift(0.0, -2.0 * DOT)),
            (_, false) => {
                fr.all(Map::scale(1.12, 0.8).about(foot));
                fr.splash();
            }
            (0 | 1, true) => {
                fr.all(Map::shift(0.0, if f == 0 { 4.0 } else { 2.0 } * DOT));
                fr.clip = true;
            }
            (_, true) => fr.splash(),
        }
        return Some(fr);
    }
    if let Some(f) = m.bug.flush {
        match f {
            0..6 => {
                let k = f32::from(f) + 1.0;
                fr.all(Map::turn(k * 0.14).about((MID, 400.0)).then(Map::shift(0.0, k * DOT)));
                fr.clip = true;
            }
            // Gone: the drain turning where its foot was, three drops of it going round.
            6..10 => {
                let turn = f32::from(f - 6) * std::f32::consts::FRAC_PI_2;
                fr.bits = (0..3)
                    .map(|i| {
                        let a = turn + i as f32 * std::f32::consts::TAU / 3.0;
                        (Shape::ellipse((MID + 150.0 * a.cos(), FOOT - 10.0 + 40.0 * a.sin()), (26.0, 22.0)), Part::Pee)
                    })
                    .collect();
                fr.hidden = true;
                fr.drop_shadow = false;
            }
            10 | 11 => {
                fr.all(Map::shift(0.0, if f == 10 { 4.0 } else { 2.0 } * DOT));
                fr.clip = true;
            }
            12 => {}
            _ => fr.splash(),
        }
        return Some(fr);
    }
    if let Some(rows) = m.bug.rise {
        fr.fill = Some((f32::from(rows) / 6.0, false, false));
    }
    let Some((mv, f)) = m.bug.mv else { return Some(fr) };
    let f = i64::from(f);
    match mv {
        Move::Shine => fr.glint = Some(f as f32 / 6.0),
        Move::Flip => {
            let k = [0.6, 0.1, 0.6, 1.0, 0.6, 0.1, 0.6][f.clamp(0, 6) as usize];
            fr.turn = Some((k, (2..=4).contains(&f)));
        }
        Move::Fill => {
            let rows = i64::from(fill_rows(m.level));
            let full = m.level.clamp(0.0, 100.0) / 100.0;
            fr.fill = Some((full * (f + 1).min(rows) as f32 / rows as f32, f >= rows, f > rows));
        }
        Move::Hop => match f {
            0 => fr.all(Map::scale(1.1, 0.82).about(foot)),
            1..6 => {
                let up = [0.0, 0.9, 1.7, 2.2, 1.7, 0.9][f as usize] * DOT;
                fr.all(Map::scale(0.96, 1.06).about(foot).then(Map::shift(0.0, -up)));
                fr.drop_shadow = false;
                fr.ground = (!m.lost).then_some(up);
            }
            _ => {
                fr.all(Map::scale(1.1, 0.82).about(foot));
                for x in [40.0, 1020.0] {
                    fr.bits.push((Shape::ellipse((x, 600.0), (70.0, 44.0)), Part::Dust));
                }
            }
        },
        Move::Float => {
            let (t, v) = [(1.0, 0.0), (2.0, 1.0), (2.0, 2.0), (1.0, 2.0), (0.0, 1.0)][f.clamp(0, 4) as usize];
            fr.maps[G_T] = Map::shift(0.0, -t * 0.9 * DOT);
            fr.maps[G_V] = Map::shift(0.0, -v * 0.9 * DOT);
        }
        Move::Skins => fr.skin = Some([Skin::Chrome, Skin::Gold, Skin::Leopard, Skin::Rainbow][f.clamp(0, 3) as usize]),
        Move::Drip => {
            if f == 0 {
                fr.maps[G_DRIP] = Map::scale(1.12, 1.9).about((172.0, 640.0));
            } else {
                fr.maps[G_DRIP] = Map::scale(1.0, 1.15).about((172.0, 640.0));
                fr.bits.push((Shape::fill("M172 830 C156 862 144 884 144 902 A28 28 0 1 0 200 902 C200 884 188 862 172 830 Z"), Part::Pee));
            }
        }
        Move::WalkOff => {
            // As the set's, the other way: it already faces the right, the way off; it braces, goes off to the right, legs crossed
            // and striding by turns; the corner's empty; and it comes back from the right, facing it, and turns round at home.
            let mirrored = Map::scale(-1.0, 1.0).about((MID, 0.0));
            let step = |fr: &mut Frame, k: i64| {
                let tilt = if k % 2 == 0 { 0.07 } else { -0.07 };
                fr.all(Map::turn(tilt).about(foot));
                fr.shift.1 -= if k % 2 == 0 { 2.0 } else { 0.0 };
            };
            match f {
                0..3 => {
                    fr.legs = Legs::Crossed;
                    fr.shift.0 += [1.0, 0.0, 1.0][f as usize] * CARD_DOT * 0.5;
                }
                3 => {
                    fr.legs = Legs::Crossed;
                    fr.all(Map::scale(0.9, 1.05).about(foot));
                }
                4..12 => {
                    fr.legs = if f % 2 == 0 { Legs::Crossed } else { Legs::Stride };
                    step(&mut fr, f);
                    fr.shift.0 += 3.0 * CARD_DOT * (f - 3) as f32;
                }
                12 => return None,
                13..21 => {
                    fr.legs = if (f - 13) % 2 == 0 { Legs::Stride } else { Legs::Straight };
                    fr.all(mirrored);
                    step(&mut fr, f);
                    fr.shift.0 += 3.0 * CARD_DOT * (20 - f) as f32;
                }
                _ => fr.glint = Some(0.5),
            }
        }
        Move::Headbang => {
            if f % 2 == 0 {
                let nod = Map::turn(0.16).about((120.0, 640.0));
                fr.maps[G_P] = nod;
                fr.maps[G_DRIP] = nod;
            }
        }
        Move::Worm => partner(&mut fr, love(f as u8)),
    }
    Some(fr)
}

// --- PTV ♥ WORM -------------------------------------------------------------------------------------------------------------------
// The partnership (look.rs's `Move::Worm`, `Love`), in the logo's units: the logo slid over to the left by `SLIDE`, and in the room it
// leaves, a plus or a heart and then the worm (skate/flag.rs's logotype, from its own lines), its foot on the P's, each edged in
// black so that it reads over whatever's under it.

const WORM_RED: Rgb = [224, 48, 36];
const HEART_PINK: Rgb = [236, 60, 110];
/// How far the logo slides over; the worm's cap height and where its left is; the heart's middle and how big it is; how wide the
/// black round each of them is.
const SLIDE: f32 = 2240.0;
const WORM_CAP: f32 = 330.0;
const WORM_LEFT: f32 = RIGHT - WORM_CAP * super::skate::flag::WORM_WIDE;
const HEART_AT: (f32, f32) = (WORM_LEFT - 240.0, FOOT - 190.0);
const HEART: f32 = 340.0;
const OUTLINE: f32 = 26.0;

/// What of a line (its points in cap heights, up from the baseline) is between the baseline and the cap line, in pieces.
fn between_lines(line: &[[f32; 2]], closed: bool) -> Vec<Vec<[f32; 2]>> {
    let inside = |p: [f32; 2]| (0.0..=1.0).contains(&p[1]);
    let edge = |a: [f32; 2], b: [f32; 2]| {
        let y = if a[1] < 0.0 || b[1] < 0.0 { 0.0 } else { 1.0 };
        let t = (y - a[1]) / (b[1] - a[1]);
        [a[0] + (b[0] - a[0]) * t, y]
    };
    let mut pts = line.to_vec();
    if closed {
        pts.push(line[0]);
    }
    let (mut out, mut now): (Vec<Vec<[f32; 2]>>, Vec<[f32; 2]>) = (Vec::new(), Vec::new());
    for w in pts.windows(2) {
        let (a, b) = (w[0], w[1]);
        match (inside(a), inside(b)) {
            (true, true) => {
                if now.is_empty() {
                    now.push(a);
                }
                now.push(b);
            }
            (true, false) => {
                if now.is_empty() {
                    now.push(a);
                }
                now.push(edge(a, b));
                out.push(std::mem::take(&mut now));
            }
            (false, true) => now = vec![edge(a, b), b],
            (false, false) => {}
        }
    }
    if now.len() > 1 {
        out.push(now);
    }
    out
}

/// A path through `pts`, round if `closed`.
fn path_of(pts: &[(f32, f32)], closed: bool) -> String {
    let mut d = String::new();
    for (i, (x, y)) in pts.iter().enumerate() {
        d.push_str(&format!("{}{x:.1} {y:.1} ", if i == 0 { 'M' } else { 'L' }));
    }
    if closed {
        d.push('Z');
    }
    d
}

/// The worm's letters (W, O, R, M), each its lines in the logo's units, at rest: built once.
fn worm_letters() -> &'static [crate::feed::sans::Strokes; 4] {
    static LETTERS: std::sync::LazyLock<[crate::feed::sans::Strokes; 4]> = std::sync::LazyLock::new(|| {
        let mut out: [crate::feed::sans::Strokes; 4] = Default::default();
        for ((line, closed), letter) in super::skate::flag::worm_lines(8).into_iter().zip([0, 1, 2, 2, 3]) {
            // A round letter keeps going round; one cut at the lines is in pieces.
            let pieces = if closed { vec![line.clone()] } else { between_lines(&line, false) };
            for piece in pieces {
                out[letter].push((piece.iter().map(|p| (WORM_LEFT + p[0] * WORM_CAP, FOOT - p[1] * WORM_CAP)).collect(), closed));
            }
        }
        out
    });
    &LETTERS
}

/// A heart, its middle at `c`, `size` across.
fn heart_path(c: (f32, f32), size: f32) -> String {
    const UNIT: [(f32, f32); 19] = [(0.0, 0.45), (-0.15, 0.32), (-0.5, 0.12), (-0.5, -0.15), (-0.5, -0.38), (-0.3, -0.5), (-0.14, -0.5), (-0.06, -0.5), (0.0, -0.44), (0.0, -0.36), (0.0, -0.44), (0.06, -0.5), (0.14, -0.5), (0.3, -0.5), (0.5, -0.38), (0.5, -0.15), (0.5, 0.12), (0.15, 0.32), (0.0, 0.45)];
    let p = |i: usize| (c.0 + UNIT[i].0 * size, c.1 + UNIT[i].1 * size);
    let mut d = format!("M{:.1} {:.1} ", p(0).0, p(0).1);
    for k in 0..6 {
        let (a, b, e) = (p(1 + 3 * k), p(2 + 3 * k), p(3 + 3 * k));
        d.push_str(&format!("C{:.1} {:.1} {:.1} {:.1} {:.1} {:.1} ", a.0, a.1, b.0, b.1, e.0, e.1));
    }
    d.push('Z');
    d
}

/// A sparkle, four points, `r` from its middle at `c`.
fn spark_path(c: (f32, f32), r: f32) -> String {
    let pts: Vec<(f32, f32)> = (0..8).map(|i| {
        let a = i as f32 * std::f32::consts::FRAC_PI_4 - std::f32::consts::FRAC_PI_2;
        let k = if i % 2 == 0 { r } else { r * 0.28 };
        (c.0 + k * a.cos(), c.1 + k * a.sin())
    }).collect();
    path_of(&pts, true)
}

impl Frame {
    /// A filled shape `d` in `part`, black round it.
    fn edged(&mut self, d: &str, part: Part) {
        self.bits.push((Shape::edge(d, 2.0 * OUTLINE), Part::Outline));
        self.bits.push((Shape::fill(d), part));
    }

    /// The plus, its middle at `HEART_AT`, `k` its size and turned `turn`.
    fn plus(&mut self, k: f32, turn: f32) {
        let (h, w) = (0.5 * HEART * k, 0.13 * HEART * k);
        let m = Map::turn(turn).then(Map::shift(HEART_AT.0, HEART_AT.1));
        for (x0, y0, x1, y1) in [(-h, -w, h, w), (-w, -h, w, h)] {
            let pts: Vec<(f32, f32)> = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)].into_iter().map(|p| m.at(p)).collect();
            self.bits.push((Shape::edge(&path_of(&pts, true), 2.0 * OUTLINE), Part::Outline));
        }
        for (x0, y0, x1, y1) in [(-h, -w, h, w), (-w, -h, w, h)] {
            let pts: Vec<(f32, f32)> = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)].into_iter().map(|p| m.at(p)).collect();
            self.bits.push((Shape::fill(&path_of(&pts, true)), Part::Plus));
        }
    }

    /// The heart, `k` its size.
    fn heart(&mut self, k: f32) {
        self.edged(&heart_path(HEART_AT, HEART * k), Part::Heart);
    }

    /// The worm's letters, each as `placed` has it (moved by, and turned about its foot, or not there), and `squash`ed if one is.
    fn worm(&mut self, placed: impl Fn(usize) -> Option<(f32, f32, f32)>, squash: Option<usize>) {
        let letters = worm_letters();
        let mut strokes: Vec<(String, f32)> = Vec::new();
        for (i, lines) in letters.iter().enumerate() {
            let Some((dx, dy, turn)) = placed(i) else { continue };
            let xs = lines.iter().flat_map(|(l, _)| l.iter().map(|p| p.0));
            let (lo, hi) = xs.fold((f32::MAX, f32::MIN), |(a, b), x| (a.min(x), b.max(x)));
            let foot = ((lo + hi) / 2.0, FOOT);
            let mut m = Map::turn(turn).about(foot);
            if squash == Some(i) {
                m = Map::scale(1.14, 0.8).about(foot).then(m);
            }
            let m = m.then(Map::shift(dx, dy));
            for (line, closed) in lines {
                let pts: Vec<(f32, f32)> = line.iter().map(|p| m.at(*p)).collect();
                strokes.push((path_of(&pts, *closed), if squash == Some(i) { 0.9 } else { 1.0 }));
            }
        }
        let wide = 2.0 * super::skate::flag::WORM_HALF * WORM_CAP;
        for (d, k) in &strokes {
            self.bits.push((Shape::butt(d, wide * k + 2.0 * OUTLINE), Part::Outline));
        }
        for (d, k) in &strokes {
            self.bits.push((Shape::butt(d, wide * k), Part::Worm));
        }
    }

    /// The logo moved by (`dx`, `dy`) and turned `turn` about its foot, and nothing else of it.
    fn logo_at(&mut self, dx: f32, dy: f32, turn: f32) {
        let m = Map::turn(turn).about((MID, FOOT)).then(Map::shift(dx, dy));
        for g in [G_P, G_DRIP, G_T, G_V] {
            self.maps[g] = self.maps[g].then(m);
        }
    }
}

/// How wide the worm is with its capitals `cap` pixels tall (`worm_mark`).
pub(crate) fn worm_mark_wide(cap: f32) -> i64 {
    (cap * super::skate::flag::WORM_WIDE).ceil() as i64
}

thread_local! {
    /// The worm as the graphics have it, at the last few sizes asked for: how tall (eighths of a pixel), and its picture from its
    /// baseline's left.
    static MARK: RefCell<Vec<(u32, Rc<Sprite>)>> = const { RefCell::new(Vec::new()) };
}
const MARKS: usize = 3;

/// The worm (skate/flag.rs's logotype) in its red, edged a little in black, its baseline's left at (`x`, `y`) and its capitals
/// `cap` pixels tall, on `s`: as the card's bottom line credits the station's readings to its partner. Kept while it's that size.
pub(crate) fn worm_mark<S: super::fine::Surface + ?Sized>(s: &mut S, at: (i64, i64), cap: f32) {
    crate::feed::shape::lay(&mut On(s), &worm_at(at, cap), None, None);
}

/// The same, big, filling with its red from its left: `k` of it (0 to 1), and the rest a shade of what's behind it.
pub(crate) fn worm_filling<S: super::fine::Surface + ?Sized>(s: &mut S, at: (i64, i64), cap: f32, k: f32) {
    let mark = worm_at(at, cap);
    let split = at.0 + (worm_mark_wide(cap) as f32 * k).round() as i64;
    for (from, to, much) in [(i64::MIN, split, 1.0), (split, i64::MAX, 0.22)] {
        crate::feed::shape::lay(&mut Across { s, from, to, much }, &mark, None, None);
    }
}

/// `much` of what's laid on it, from `from` to short of `to` across, and nothing anywhere else.
struct Across<'a, S: ?Sized> {
    s: &'a mut S,
    from: i64,
    to: i64,
    much: f32,
}

impl<S: super::fine::Surface + ?Sized> Ground for Across<'_, S> {
    fn size(&self) -> (i64, i64) {
        self.s.size()
    }

    fn get(&self, x: i64, y: i64) -> Rgb {
        self.s.get(x, y)
    }

    fn put(&mut self, x: i64, y: i64, c: Rgb) {
        if (self.from..self.to).contains(&x) {
            self.s.blend(x, y, c, self.much);
        }
    }
}

/// The worm's picture, its capitals `cap` pixels tall and its baseline's left at (`x`, `y`).
fn worm_at((x, y): (i64, i64), cap: f32) -> Sprite {
    let key = (cap * 8.0).round() as u32;
    let sprite = MARK.with_borrow_mut(|m| {
        if let Some((_, sp)) = m.iter().find(|(k, _)| *k == key) {
            return sp.clone();
        }
        let wide = 2.0 * super::skate::flag::WORM_HALF * cap;
        let mut lines = Vec::new();
        for (line, closed) in super::skate::flag::worm_lines(8) {
            let pieces = if closed { vec![line.clone()] } else { between_lines(&line, false) };
            for piece in pieces {
                lines.push(path_of(&piece.iter().map(|p| (p[0] * cap, -p[1] * cap)).collect::<Vec<_>>(), closed));
            }
        }
        let mut layers: Vec<Layer<Part>> = lines.iter().map(|d| Layer { shape: Shape::butt(d, wide + 1.4), tag: Part::Outline, group: G_APART }).collect();
        layers.extend(lines.iter().map(|d| Layer { shape: Shape::butt(d, wide), tag: Part::Worm, group: G_APART }));
        let sp = Rc::new(render(&layers, &[Map::ID; GROUPS], |part, _, _| match part {
            Part::Outline => (INK, 0.55),
            _ => (WORM_RED, 1.0),
        }));
        if m.len() >= MARKS {
            m.remove(0);
        }
        m.push((key, sp.clone()));
        sp
    });
    let mut moved = (*sprite).clone();
    moved.x0 += x;
    moved.y0 += y;
    moved
}

/// Eased in and out, 0 to 1.
fn eased(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The partnership at `at`, as the set's (look.rs's `partners`), frame for frame: smooth, and more of it.
fn partner(fr: &mut Frame, at: Love) {
    let all_in = |_: usize| Some((0.0, 0.0, 0.0));
    match at {
        Love::Slide(k) => {
            let u = f32::from(k + 1) / 4.0;
            fr.logo_at(-SLIDE * eased(u), 0.0, if k < 3 { -0.1 } else { 0.0 });
        }
        Love::Plus(k) => {
            fr.logo_at(-SLIDE, 0.0, 0.0);
            fr.plus([0.3, 1.35, 1.0][usize::from(k.min(2))], 0.0);
        }
        Love::Letters(k) => {
            fr.logo_at(-SLIDE, 0.0, 0.0);
            fr.plus(1.0, 0.0);
            let (now, step) = (usize::from(k / 3), k % 3);
            fr.worm(|i| if i < now { Some((0.0, 0.0, 0.0)) } else if i == now { Some((0.0, if step == 0 { -300.0 } else { 0.0 }, 0.0)) } else { None }, (step == 1).then_some(now));
            if step == 1 {
                let lines = &worm_letters()[now];
                let xs = lines.iter().flat_map(|(l, _)| l.iter().map(|p| p.0));
                let (lo, hi) = xs.fold((f32::MAX, f32::MIN), |(a, b), x| (a.min(x), b.max(x)));
                for x in [lo - 50.0, hi + 50.0] {
                    fr.bits.push((Shape::ellipse((x, FOOT - 20.0), (60.0, 38.0)), Part::Dust));
                }
            }
        }
        Love::Hold => {
            fr.logo_at(-SLIDE, 0.0, 0.0);
            fr.plus(1.0, 0.0);
            fr.worm(all_in, None);
            fr.glint = Some(0.55);
        }
        Love::Heart(k) => {
            fr.logo_at(-SLIDE, 0.0, 0.0);
            match k {
                0 => fr.plus(1.0, std::f32::consts::FRAC_PI_4),
                1 => fr.plus(0.5, std::f32::consts::FRAC_PI_2),
                2 => fr.heart(0.6),
                _ => {
                    fr.heart(1.3);
                    for i in 0..6 {
                        let a = i as f32 / 6.0 * std::f32::consts::TAU + 0.3;
                        fr.edged(&spark_path((HEART_AT.0 + 330.0 * a.cos(), HEART_AT.1 + 300.0 * a.sin()), 90.0), Part::Spark);
                    }
                }
            }
            fr.worm(all_in, None);
        }
        Love::Beat(k) => {
            let k = f32::from(k);
            // A happy hop of the logo's a third of the way in; its tv floating up off its P two thirds in.
            let hop = [0.0, 0.9, 1.7, 2.2, 1.7, 0.9, 0.0];
            let up = if (17.0..24.0).contains(&k) { hop[(k - 17.0) as usize] * 0.5 * DOT } else { 0.0 };
            fr.logo_at(-SLIDE, -up, 0.0);
            if (34.0..39.0).contains(&k) {
                let (t, v) = [(1.0, 0.0), (2.0, 1.0), (2.0, 2.0), (1.0, 2.0), (0.0, 1.0)][(k - 34.0) as usize];
                fr.maps[G_T] = fr.maps[G_T].then(Map::shift(0.0, -t * 0.9 * DOT));
                fr.maps[G_V] = fr.maps[G_V].then(Map::shift(0.0, -v * 0.9 * DOT));
            }
            fr.heart([1.16, 0.98, 1.08, 1.0][k as usize % 4]);
            // Little hearts floating up off it, each a while after the one before, drifting and getting smaller as they go.
            for j in 0..3 {
                let t = (k + j as f32 * 5.0) % 15.0;
                if t < 12.0 {
                    let c = (HEART_AT.0 + 70.0 * (t * 0.7 + j as f32 * 2.0).sin(), HEART_AT.1 - 220.0 - t * 48.0);
                    fr.edged(&heart_path(c, 120.0 * (1.0 - t / 14.0)), Part::Heart);
                }
            }
            // The worm crawls: a wave along its letters, each up and down a little after the one before.
            fr.worm(|i| Some((0.0, -80.0 * (std::f32::consts::TAU * k / 9.0 - i as f32 * 0.9).sin().max(0.0), 0.0)), None);
            // Sparkles round them, coming and going in turn.
            let spots = [(WORM_LEFT + 260.0, FOOT - 470.0), (RIGHT - 60.0, FOOT - 420.0), (WORM_LEFT + 780.0, FOOT + 60.0), (HEART_AT.0 - 220.0, FOOT - 420.0)];
            for (j, c) in spots.into_iter().enumerate() {
                let r = [0.0, 50.0, 95.0, 50.0, 0.0, 0.0][(k as usize + j * 3) % 6];
                if r > 0.0 {
                    fr.edged(&spark_path(c, r), Part::Spark);
                }
            }
        }
        Love::Bye(k) => {
            fr.logo_at(-SLIDE, 0.0, 0.0);
            fr.heart(1.0);
            let (going, step) = (3 - usize::from(k / 2), k % 2);
            fr.worm(|i| if i < going { Some((0.0, 0.0, 0.0)) } else if i == going && step == 0 { Some((180.0, -320.0, 0.35)) } else { None }, None);
        }
        Love::Shrink(k) => {
            fr.logo_at(-SLIDE, 0.0, 0.0);
            fr.heart(if k == 0 { 0.55 } else { 0.2 });
        }
        Love::Back(k) => {
            let u = f32::from(k + 1) / 4.0;
            fr.logo_at(-SLIDE * (1.0 - eased(u)), 0.0, if k < 3 { 0.1 } else { 0.0 });
        }
        Love::Glint => fr.glint = Some(0.5),
    }
}

/// The logo's color at `q` (its units) for `part`, as `fr` paints it: its own, a skin's, the pumpkin's.
fn base(part: Part, q: (f32, f32), fr: &Frame, season: Option<Season>) -> Rgb {
    let down = ((q.1 - TOP) / (FOOT - TOP)).clamp(0.0, 1.0);
    let skin = |s: Skin, side: bool| -> Rgb {
        let c = match s {
            Skin::Chrome => ramp(&[(0.0, [250, 252, 255]), (0.42, [178, 196, 224]), (0.5, [70, 76, 110]), (0.6, [236, 226, 210]), (1.0, [250, 244, 236])], down),
            Skin::Gold => ramp(&[(0.0, [255, 240, 160]), (0.35, [240, 200, 60]), (0.6, [214, 152, 36]), (1.0, [180, 120, 20])], down),
            Skin::Leopard => {
                // Rosettes on a grid, each nudged by a hash of its cell: a dark ring round a tawny middle.
                let cell = 70.0;
                let (cx, cy) = ((q.0 / cell).floor(), (q.1 / cell).floor());
                let h = |a: f32, b: f32, k: i64| pms_draw::solid::noise(&[a as i64, b as i64, k]) as f32 / 255.0;
                let (ox, oy) = ((cx + 0.3 + 0.4 * h(cx, cy, 1)) * cell, (cy + 0.3 + 0.4 * h(cx, cy, 2)) * cell);
                let d = ((q.0 - ox).powi(2) + (q.1 - oy).powi(2)).sqrt() / cell;
                if d < 0.16 {
                    [168, 104, 34]
                } else if d < 0.27 {
                    [64, 36, 12]
                } else {
                    [236, 176, 70]
                }
            }
            Skin::Rainbow => {
                const BOW: [Rgb; 6] = [[255, 64, 129], [255, 112, 0], [255, 214, 0], [0, 230, 118], [64, 160, 255], [170, 90, 255]];
                BOW[((1.0 - along(q)).clamp(0.0, 0.999) * 6.0) as usize]
            }
        };
        if side { pms_draw::solid::shade(c, 0.62) } else { c }
    };
    match (part, fr.skin) {
        (Part::Edge | Part::TvEdge, _) => INK,
        (Part::Pee, _) => YELLOW,
        (Part::Dust, _) => DUST,
        (Part::Ground, _) => [0, 0, 0],
        (Part::Worm, _) => WORM_RED,
        (Part::Heart, _) => HEART_PINK,
        (Part::Plus, _) => [250, 250, 252],
        (Part::Spark, _) => [255, 230, 130],
        (Part::Outline, _) => INK,
        (Part::Hat, _) => HAT_RED,
        (Part::Fur, _) => FUR,
        (Part::Candle, _) => CANDLE,
        (Part::Stalk, _) => STALK,
        (Part::Side(_), Some(s)) => skin(s, true),
        (Part::Face | Part::Drip | Part::Tv, Some(s)) => skin(s, false),
        (Part::Side(k), None) if season == Some(Season::Pumpkin) => pms_draw::solid::shade(ORANGE_DARK, 0.7 + 0.15 * f32::from(k)),
        (Part::Face | Part::Drip, None) if season == Some(Season::Pumpkin) => {
            // Its ribs, down it.
            let rib = 0.5 + 0.5 * ((q.0 - 120.0) / 520.0 * std::f32::consts::TAU * 2.5).cos();
            mix(ORANGE, ORANGE_DARK, 0.4 * rib)
        }
        (Part::Side(k), None) => BLUES[usize::from(k).min(2)],
        (Part::Face | Part::Drip, None) => YELLOW,
        (Part::Tv, None) => RED,
    }
}

/// A color along `stops` (each where, from 0 to 1, and its color) at `t`.
fn ramp(stops: &[(f32, Rgb)], t: f32) -> Rgb {
    let i = stops.iter().rposition(|(at, _)| *at <= t).unwrap_or(0);
    match stops.get(i + 1) {
        Some((to, b)) => mix(stops[i].1, *b, (t - stops[i].0) / (to - stops[i].0).max(1e-6)),
        None => stops[i].1,
    }
}

/// How much of its own color `part` has at `q` whatever the bug's doing, as `fr` paints it: what it's left about, what it's dressed
/// in for the day, its skins, the pee it's filled with and the red the t and the v go then, and where the ISS's light is.
fn own_color(part: Part, q: (f32, f32), fr: &Frame, season: Option<Season>) -> f32 {
    if matches!(part, Part::Pee | Part::Dust | Part::Ground | Part::Hat | Part::Fur | Part::Candle | Part::Stalk | Part::Worm | Part::Heart | Part::Plus | Part::Spark | Part::Outline) || fr.skin.is_some() {
        return 1.0;
    }
    if season == Some(Season::Pumpkin) && matches!(part, Part::Face | Part::Drip | Part::Side(_)) {
        return 1.0;
    }
    let mut c: f32 = 0.0;
    if let Some((up, t_red, v_red)) = fr.fill {
        let on_p = matches!(part, Part::Face | Part::Drip | Part::Side(_) | Part::Edge) && q.0 < 720.0;
        let line = FOOT - up * (FOOT - TOP) + 10.0 * (q.0 / 40.0).sin();
        if on_p && (q.1 >= line || part == Part::Drip) {
            c = 1.0;
        }
        if matches!(part, Part::Tv | Part::TvEdge) && ((t_red && q.0 < 690.0) || (v_red && q.0 >= 640.0)) {
            c = 1.0;
        }
    }
    if let Some(x) = fr.column {
        c = c.max((-((q.0 - x) / 70.0).powi(2)).exp());
    }
    c
}

/// A picture of it kept, to lay again: gray as it rests and in color (each pixel's color times its cover, how much of what's under
/// it it covers, and how much the logo covers), from where it's laid; its shadow, if it has one; and the row nothing of it goes
/// below, if it's going down the drain.
struct Look {
    x0: i64,
    y0: i64,
    w: usize,
    h: usize,
    gray: Vec<[u8; 5]>,
    color: Vec<[u8; 5]>,
    shade: Option<(i64, Vec<u8>)>,
    clip: Option<i64>,
}

impl Look {
    /// The box it's laid in, from where it's laid: the picture and its shadow.
    fn bounds(&self) -> (i64, i64, usize, usize) {
        let pad = self.shade.as_ref().map_or(0, |s| s.0);
        (self.x0 - pad, self.y0 - pad, self.w + 2 * pad as usize, self.h + 2 * pad as usize)
    }
}

fn packed(s: &Sprite) -> Vec<[u8; 5]> {
    s.px.iter().map(|p| p.map(|v| (v * 255.0).round().clamp(0.0, 255.0) as u8)).collect()
}

/// The picture of it for `m`, laid from (0, 0) at its box's right and its P's foot, gray and in color; None, nothing to lay.
fn look_of(m: &Moment, at: (i64, i64)) -> Option<Look> {
    let fr = frame(m)?;
    let fr = Frame { column: m.light.map(|x| RIGHT + (x - at.0 as f32) / K), ..fr };
    let place = Map::scale(K, K).then(Map::shift(-RIGHT * K + fr.shift.0, -FOOT * K + fr.shift.1));
    let maps: Vec<Map> = fr.maps.iter().map(|g| g.then(place)).collect();
    let lost = if m.lost { LOST } else { 1.0 };
    let foot_px = fr.shift.1;
    let season = m.bug.season;
    let mut layers = if fr.hidden || fr.turn.is_some_and(|(_, back)| back) { Vec::new() } else { logo(fr.legs, season) };
    if let Some(up) = fr.ground {
        let wide = 380.0 * (1.0 - up / (6.0 * DOT));
        layers.insert(0, Layer { shape: Shape::ellipse((MID, FOOT + 30.0), (wide, 34.0)), tag: Part::Ground, group: G_APART });
    }
    for (shape, part) in &fr.bits {
        layers.push(Layer { shape: shape.clone(), tag: *part, group: G_APART });
    }
    // Each layer painted for `c` of its color: its own color where it has it whatever, the rest as the draft rests or all of it.
    let paint = |c: f32| {
        let fr = &fr;
        move |part: Part, q: (f32, f32), px: (f32, f32)| -> (Rgb, f32) {
            if fr.clip && px.1 > foot_px && !matches!(part, Part::Pee) {
                return ([0, 0, 0], 0.0);
            }
            let own = base(part, q, fr, season);
            match part {
                Part::Ground => return (own, 0.35),
                Part::Pee | Part::Dust | Part::Worm | Part::Heart | Part::Plus | Part::Spark | Part::Outline => return (own, 0.95),
                _ => {}
            }
            let amount = c.max(own_color(part, q, fr, season));
            let mut col = mix(gray(own), own, amount);
            if let Some(g) = fr.glint {
                // A light down its diagonal, from its top left: white at its heart, gold behind it.
                let along = ((q.0 - LEFT) / (RIGHT - LEFT) + (q.1 - TOP) / (BOTTOM - TOP)) / 2.0;
                let at = -0.12 + g * 1.24;
                let heart = (-((along - at) / 0.05).powi(2)).exp();
                let trail = (-((along - at + 0.09) / 0.06).powi(2)).exp();
                col = mix(mix(col, [255, 214, 90], 0.55 * trail), [255, 252, 236], 0.9 * heart);
            }
            if let Some(x) = fr.column {
                // The ISS's light over it, a column of it lit.
                col = mix(col, [255, 236, 170], 0.75 * (-((q.0 - x) / 70.0).powi(2)).exp());
            }
            (col, (ALPHA + (1.0 - ALPHA) * amount) * lost)
        }
    };
    let (at_rest, colored) = (paint(0.0), paint(1.0));
    let [mut gray_s, mut color_s] = render_n(&layers, &maps, |t, q, p| [at_rest(t, q, p), colored(t, q, p)]);
    if let Some((wide, back)) = fr.turn {
        let cx = (MID - RIGHT) * K + fr.shift.0;
        if back {
            // Its other side's in color whatever: once.
            color_s = level_side(m.level, (cx, foot_px)).turned(cx, wide, -1.0);
            gray_s = color_s.clone();
        } else {
            (gray_s, color_s) = (gray_s.turned(cx, wide, 1.0), color_s.turned(cx, wide, 1.0));
        }
    }
    let shade = fr.drop_shadow.then(|| {
        let s = Shade::of(&gray_s, SHADOW.0, SHADOW.1);
        (s.pad, s.a.iter().map(|v| (v * 255.0).round().clamp(0.0, 255.0) as u8).collect())
    });
    Some(Look { x0: gray_s.x0, y0: gray_s.y0, w: gray_s.w, h: gray_s.h, gray: packed(&gray_s), color: packed(&color_s), shade, clip: fr.clip.then_some(foot_px.round() as i64 + 1) })
}

/// The bug's other side, as it turns over on a flip: the tank's level in the P's own block figures, yellow standing out in blue and
/// edged in black, as tall as most of the P, its middle at `cx` and its foot on `foot`, in pixels.
fn level_side(level: f32, (cx, foot): (f32, f32)) -> Sprite {
    use crate::feed::sans::Face;
    // Its figures big and its percent sign half as tall at their top, as a score bug sets a figure and its unit.
    let figures = format!("{}", level.round() as i64);
    let face = |cap: f32| Face::new(cap, cap * 0.2).cast(&super::fine::NUMBER);
    let wide = |cap: f32| face(cap).width(&figures) as f32 + cap * 0.08 + face(cap * 0.5).width("%") as f32;
    // As tall as most of the P, unless that's much wider than the logo: a score bug's other side may be a little wider than its front.
    let mut cap = (FOOT - TOP) * K * 0.74;
    while wide(cap) > (RIGHT - LEFT) * K * 1.1 && cap > 6.0 {
        cap -= 1.0;
    }
    let (big, small) = (face(cap), face(cap * 0.5));
    let (x, y) = ((cx - wide(cap) / 2.0 - 32.0 * K).round() as i32, (foot - cap - 20.0 * K).round() as i32);
    let sign_x = x + (big.width(&figures) as f32 + cap * 0.08).round() as i32;
    let (dx, dy) = (64.0 * K, 40.0 * K);
    let steps = dx.max(dy).ceil() as i32 + 1;
    let pad = steps + 4;
    let w = wide(cap).ceil() as i32 + 2 * pad + 8;
    let h = cap.ceil() as i32 + 2 * pad;
    let mut sp = Sprite::new(i64::from(x - pad), i64::from(y - pad), w as usize, h as usize);
    let edge = (EDGE * K * 1.4).max(0.8);
    for t in (0..=steps).rev() {
        let (ox, oy) = ((dx * t as f32 / steps as f32).round() as i32, (dy * t as f32 / steps as f32).round() as i32);
        let col = if t == 0 { YELLOW } else { BLUES[if t > steps / 2 { 0 } else { 2 }] };
        for (f, text, at) in [(big, figures.as_str(), x), (small, "%", sign_x)] {
            f.grown(edge).each(text, at + ox, y + oy, |px, py, a| sp.over(i64::from(px), i64::from(py), INK, a));
            f.each(text, at + ox, y + oy, |px, py, a| sp.over(i64::from(px), i64::from(py), col, a));
        }
    }
    sp
}

/// `look` laid on `g` from `at`, with `c` of its color wiped in, and the wipe's light at its front: what of `g` it touched.
fn lay_look<G: Ground + ?Sized>(g: &mut G, look: &Look, at: (i64, i64), c: f32) -> Rect {
    let (bx, by, w, h) = look.bounds();
    let (x0, y0) = (at.0 + bx, at.1 + by);
    let (gw, gh) = g.size();
    let pad = look.shade.as_ref().map_or(0, |s| s.0);
    let dark = SHADOW.2 * (ALPHA + (1.0 - ALPHA) * c);
    let light = c > 0.0 && c < 1.0;
    let fr = front(c);
    for j in 0..h as i64 {
        let y = y0 + j;
        if y < 0 || y >= gh || look.clip.is_some_and(|clip| j + by >= clip) {
            continue;
        }
        let qy = FOOT + (j + by) as f32 / K;
        for i in 0..w as i64 {
            let x = x0 + i;
            if x < 0 || x >= gw {
                continue;
            }
            let (si, sj) = (i - pad, j - pad);
            let inside = si >= 0 && sj >= 0 && si < look.w as i64 && sj < look.h as i64;
            let at_px = |v: &[[u8; 5]]| if inside { v[sj as usize * look.w + si as usize].map(|b| f32::from(b) / 255.0) } else { [0.0; 5] };
            let q = (RIGHT + (i + bx) as f32 / K, qy);
            let (p, k) = (at_px(&look.gray), wiped(c, q));
            let mut px: [f32; 5] = if k > 0.0 {
                let o = at_px(&look.color);
                std::array::from_fn(|n| p[n] + (o[n] - p[n]) * k)
            } else {
                p
            };
            if light && px[3] > 0.0 {
                let l = 0.8 * (-((along(q) - fr) / 0.035).powi(2)).exp();
                for (n, v) in [255.0f32, 250.0, 230.0].iter().enumerate() {
                    px[n] += (v / 255.0 * px[3] - px[n]) * l;
                }
            }
            let sa = look.shade.as_ref().map_or(0.0, |(_, s)| f32::from(s[j as usize * w + i as usize]) / 255.0 * dark * (1.0 - px[4]));
            if px[3] <= 0.0 && sa <= 0.0 {
                continue;
            }
            let under = g.get(x, y);
            let keep = (1.0 - px[3] - sa).clamp(0.0, 1.0);
            g.put(x, y, std::array::from_fn(|n| (f32::from(under[n]) * keep + px[n] * 255.0).round().clamp(0.0, 255.0) as u8));
        }
    }
    // All of its box that's on the picture: what's laid there may have been something else before.
    let (l, t) = (x0.clamp(0, gw), y0.clamp(0, gh));
    let (r, b) = ((x0 + w as i64).clamp(0, gw), (y0 + h as i64).clamp(0, gh));
    Rect::new(l as usize, t as usize, (r - l) as usize, (b - t) as usize)
}

// --- Its color, on the feed's clock ---------------------------------------------------------------------------------------------

/// Its color as it comes and goes: from how much, to how much, from when (ms on the feed's clock).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Fade {
    from: f32,
    to: f32,
    since: f64,
}

/// UP NEXT's tab's logo kept: how tall its cells are and whether its legs are crossed, and its picture from where it's laid.
type Tab = ((i64, bool), Rc<Sprite>);

/// How many pictures of it are kept at most: a walk off's frames and its rest.
const KEEP: usize = 28;

thread_local! {
    static FADE: Cell<Fade> = const { Cell::new(Fade { from: 0.0, to: 0.0, since: 0.0 }) };
    /// The feed's clock: from when its first picture was laid on this thread; a test's own, if it's set one.
    static EPOCH: Cell<Option<Instant>> = const { Cell::new(None) };
    static CLOCK: Cell<Option<f64>> = const { Cell::new(None) };
    /// Its pictures kept, latest last: what it was and where it was laid from, and the picture.
    static KEPT: RefCell<Vec<(Key, Rc<Look>)>> = const { RefCell::new(Vec::new()) };
    /// While a picture's being drawn for the feed to lay the bug over (`held`): the bug it asked for, if it asked.
    static HELD: RefCell<Option<Option<Asked>>> = const { RefCell::new(None) };
    /// UP NEXT's tab's logo kept: how tall and its legs, and its picture from where it's laid.
    static TAB: RefCell<Option<Tab>> = const { RefCell::new(None) };
}

/// The feed's clock now, in ms.
fn now() -> f64 {
    if let Some(t) = CLOCK.get() {
        return t;
    }
    let epoch = EPOCH.get().unwrap_or_else(|| {
        let e = Instant::now();
        EPOCH.set(Some(e));
        e
    });
    epoch.elapsed().as_secs_f64() * 1000.0
}

/// How much of its color it has at `t`, as `f` has it coming in or going: eased in and out, a quarter of a second for all of it to
/// come, a second for all of it to go.
fn amount_at(f: Fade, t: f64) -> f32 {
    let span = (f.to - f.from).abs();
    if span <= 0.0 {
        return f.to;
    }
    let takes = if f.to > f.from { RISE_MS } else { FALL_MS } * f64::from(span);
    let k = ((t - f.since) / takes).clamp(0.0, 1.0) as f32;
    f.from + (f.to - f.from) * k * k * (3.0 - 2.0 * k)
}

/// Its color, from now, going to `to`.
fn want(to: f32) {
    let t = now();
    let f = FADE.get();
    if f.to != to {
        FADE.set(Fade { from: amount_at(f, t), to, since: t });
    }
}

/// How much of its color it has now.
pub(crate) fn amount() -> f32 {
    amount_at(FADE.get(), now())
}

/// The feed's clock set to `ms` (None: the real one), and its color none: for a test of the feeds' thread (feed/thread.rs).
#[cfg(test)]
pub(crate) fn tests_clock(ms: Option<f64>) {
    CLOCK.set(ms);
}

/// Lets go of what it's kept: the card's closed.
pub(crate) fn forget() {
    KEPT.with_borrow_mut(Vec::clear);
    TAB.set(None);
}

/// The picture of it for `m` laid from `at`, kept or made now.
fn kept(m: &Moment, at: (i64, i64)) -> Option<Rc<Look>> {
    let key = m.key(at);
    if let Some(l) = KEPT.with_borrow(|k| k.iter().find(|(kk, _)| *kk == key).map(|(_, l)| l.clone())) {
        return Some(l);
    }
    let look = Rc::new(look_of(m, at)?);
    KEPT.with_borrow_mut(|k| {
        if k.len() >= KEEP {
            // The oldest goes, but never the one at rest.
            if let Some(i) = k.iter().position(|(kk, _)| kk.bug != Bug::default()) {
                k.remove(i);
            } else {
                k.remove(0);
            }
        }
        k.push((key, look.clone()));
    });
    Some(look)
}

/// The bug a picture asked for: where (its box's right and its P's foot, in the picture's pixels) and as what.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Asked {
    pub at: (i64, i64),
    pub m: Moment,
}

/// `draw`, the bug it asks for held back rather than drawn (`here`): what it drew, and the bug it asked for, for the feed to lay over
/// it (`lay`).
pub(crate) fn held<T>(draw: impl FnOnce() -> T) -> (T, Option<Asked>) {
    let was = HELD.replace(Some(None));
    let out = draw();
    let asked = HELD.replace(was).flatten();
    (out, asked)
}

/// `draw`, the bug it asks for drawn now rather than held: a picture of a picture (the main program frozen, iss/feed.rs's fronts).
pub(crate) fn unheld<T>(draw: impl FnOnce() -> T) -> T {
    let was = HELD.replace(None);
    let out = draw();
    HELD.replace(was);
    out
}

/// What of a picture `w` by `h` laying `a` touches, its shadow too.
pub(crate) fn rect(a: &Asked, (w, h): (usize, usize)) -> Option<Rect> {
    let look = kept(&a.m, a.at)?;
    let (bx, by, lw, lh) = look.bounds();
    let (x0, y0) = (a.at.0 + bx, a.at.1 + by);
    let (l, t) = (x0.clamp(0, w as i64), y0.clamp(0, h as i64));
    let (r, b) = ((x0 + lw as i64).clamp(0, w as i64), (y0 + lh as i64).clamp(0, h as i64));
    (r > l && b > t).then(|| Rect::new(l as usize, t as usize, (r - l) as usize, (b - t) as usize))
}

/// `a` laid on `g`, with as much of its color as it has now: what of `g` it touched, and that much.
pub(crate) fn lay<G: Ground + ?Sized>(g: &mut G, a: &Asked) -> (Option<Rect>, f32) {
    let c = amount();
    (kept(&a.m, a.at).map(|look| lay_look(g, &look, a.at, c)), c)
}

/// The bug for `m`, its box's right and its P's foot at `at`, on `g`: asked for, if the picture's held (`held`); laid, if not.
fn here<G: Ground + ?Sized>(g: &mut G, at: (i64, i64), m: Moment) {
    want(if m.colored() { 1.0 } else { 0.0 });
    let asked = Asked { at, m };
    let holding = HELD.with_borrow_mut(|h| match h {
        Some(slot) => {
            *slot = Some(asked);
            true
        }
        None => false,
    });
    if !holding {
        lay(g, &asked);
    }
}

/// The main program's bug on the card (look.rs's `bug`): in the bottom right of where the graphics go, its P's foot where the set's
/// cells' is, two dots in from the right as the set's are from the left; the ISS's light over it at `light` (pixels, across).
pub(super) fn on_main(p: &mut super::look::Paint, s: &super::look::Scene, light: Option<f32>) {
    let d = p.package();
    let at = (p.px(super::look::W - 2.0), p.bottom() - 2 * d);
    let m = Moment { bug: s.bug, level: s.level, crossed: s.crossed, lost: s.lost, light };
    here(&mut On(p), at, m);
}

/// A bump's or a show's bug on the card (bumps.rs's `Rows::bug`): at rest in the bottom right of where its graphics go, `d` pixels a
/// dot of its package, its P's foot two dots up from their foot and its box two in from their right.
pub(crate) fn on_rows(rows: &mut super::bumps::Rows, d: i64) {
    let (_, _, right, foot) = super::bumps::graphics(rows.w, rows.h);
    here(&mut On(rows), (right - 2 * d, foot - 2 * d), Moment::default());
}

/// PTV's logo in a lower third's tab, as UP NEXT has it ("Ptv UP NEXT", look.rs's `Third::bug`): solid white, its edges cut through to
/// the tab under it, no shadow, as a channel's bug was set in its snipes; over the six rows of cells the set's has there, from (`x`,
/// `top`), `d` pixels a cell.
pub(crate) fn in_tab<S: super::fine::Surface + ?Sized>(s: &mut S, (x, top): (i64, i64), d: i64, crossed: bool) {
    // The P as tall as the cells' six rows, its foot on their foot.
    let k = (6 * d) as f32 / (FOOT - TOP);
    let key = ((6 * d), crossed);
    let sprite = TAB.with_borrow_mut(|t| {
        if let Some((_, sp)) = t.as_ref().filter(|(kk, _)| *kk == key) {
            return sp.clone();
        }
        let place = Map::scale(k, k).then(Map::shift(-LEFT * k, -FOOT * k));
        let layers = logo(if crossed { Legs::Crossed } else { Legs::Straight }, None);
        let sp = Rc::new(render(&layers, &[place; GROUPS], |part, _, _| match part {
            Part::Edge | Part::TvEdge => ([0, 0, 0], 0.0),
            _ => ([255, 255, 255], 1.0),
        }));
        *t = Some((key, sp.clone()));
        sp
    });
    let mut moved = (*sprite).clone();
    moved.x0 += x;
    moved.y0 += top + 6 * d;
    crate::feed::shape::lay(&mut On(s), &moved, None, None);
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::super::feed::{Feeder, Moment as Shown, tests_recipe};
    use super::super::look::{self, Scene};
    use super::super::{Due, Now, SHOWS};
    use super::*;
    use crate::feed::pic::Pic;
    use crate::feed::sans::Face;
    use crate::feed::{SCREEN_H, SCREEN_W};

    /// A picture to draw on: RGB, its top row first.
    #[derive(Clone)]
    struct Shot {
        px: Vec<Rgb>,
        w: i64,
        h: i64,
    }

    impl super::super::fine::Surface for Shot {
        fn size(&self) -> (i64, i64) {
            (self.w, self.h)
        }
        fn get(&self, x: i64, y: i64) -> Rgb {
            self.px[(y * self.w + x) as usize]
        }
        fn put(&mut self, x: i64, y: i64, c: Rgb) {
            self.px[(y * self.w + x) as usize] = c;
        }
    }

    impl Shot {
        fn plain(w: i64, h: i64, c: Rgb) -> Shot {
            Shot { px: vec![c; (w * h) as usize], w, h }
        }

        /// Where it isn't `ground`: left, top, right, bottom (one past).
        fn lit(&self, ground: Rgb) -> Option<(i64, i64, i64, i64)> {
            let mut b: Option<(i64, i64, i64, i64)> = None;
            for y in 0..self.h {
                for x in 0..self.w {
                    if self.px[(y * self.w + x) as usize] != ground {
                        b = Some(b.map_or((x, y, x + 1, y + 1), |b| (b.0.min(x), b.1.min(y), b.2.max(x + 1), b.3.max(y + 1))));
                    }
                }
            }
            b
        }
    }

    /// The feed's clock at `ms`.
    fn at(ms: f64) {
        CLOCK.set(Some(ms));
    }

    /// The clock at its start, the bug's color none, nothing kept.
    fn fresh() {
        at(0.0);
        FADE.set(Fade { from: 0.0, to: 0.0, since: 0.0 });
        forget();
    }

    fn moving(mv: Move, f: u8) -> Moment {
        Moment { level: 57.0, bug: Bug { mv: Some((mv, f)), ..Bug::default() }, ..Moment::default() }
    }

    fn rest() -> Moment {
        Moment { level: 57.0, ..Moment::default() }
    }

    const GROUND: Rgb = [20, 30, 60];

    fn drawn(m: Moment) -> Shot {
        let mut s = Shot::plain(640, 480, GROUND);
        here(&mut On(&mut s), (560, 400), m);
        s
    }

    #[test]
    fn at_rest_its_gray_and_see_through_in_its_corner_and_in_a_move_its_color_comes_and_goes() {
        fresh();
        let still = drawn(rest());
        let b = still.lit(GROUND).expect("drawn");
        // In the bottom right: its box's right at 560 (its shadow a few pixels past), 50 tall, its drips a little under its foot.
        assert!((556..=570).contains(&b.2) && b.1 >= 400 - 46 && b.3 <= 400 + 18 && b.2 - b.0 >= 55, "{b:?}");
        let grayish = |c: &Rgb| (i32::from(c[0]) - i32::from(c[2])).abs() < 50 && (i32::from(c[1]) - i32::from(c[2])).abs() < 40;
        assert!(still.px.iter().all(grayish), "gray at rest");
        // A move: its color in a quarter of a second, all of it by then.
        let yellow = |s: &Shot| s.px.iter().filter(|c| c[0] > 200 && c[1] > 160 && c[2] < 120).count();
        drawn(moving(Move::Shine, 0));
        at(120.0);
        let half = yellow(&drawn(moving(Move::Shine, 1)));
        at(300.0);
        let all = yellow(&drawn(moving(Move::Shine, 3)));
        assert!(half > 20 && all > half + 100, "{half} {all}");
        // At rest again: gray again a second later, and part of the way at half a second.
        drawn(rest());
        at(800.0);
        assert!(yellow(&drawn(rest())) > 20);
        at(1400.0);
        assert!(drawn(rest()).px.iter().all(grayish));
        // What it's dressed in for the day stays in color on the gray.
        let santa = drawn(Moment { bug: Bug { season: Some(Season::Santa), ..Bug::default() }, ..rest() });
        assert!(santa.px.iter().filter(|c| c[0] > 150 && c[1] < 60).count() > 30);
    }

    #[test]
    fn it_walks_off_to_the_right_and_back_in_from_it() {
        fresh();
        let x = |f: u8| drawn(moving(Move::WalkOff, f)).lit(GROUND).map(|b| b.0);
        let home = x(0).unwrap();
        assert!(x(6).unwrap() > home + 30 && x(12).is_none() && x(17).unwrap() > home + 20 && x(21).unwrap() <= home + 2);
        // Off the right edge of the picture, at its last step out.
        assert!(drawn(moving(Move::WalkOff, 11)).lit(GROUND).is_none_or(|b| b.0 > 600));
    }

    #[test]
    fn the_sets_keep_their_dots() {
        fresh();
        let scene = Scene { level: 57.0, words: "57%".into(), bug: Bug { mv: Some((Move::Shine, 3)), ..Bug::default() }, ..Scene::default() };
        let _ = look::tests::drawn(&scene, 85, 48);
        assert!(KEPT.with_borrow(Vec::is_empty), "nothing of the card's drawn on a set");
    }

    fn base_scene() -> Scene {
        use crate::lang::ptv as p;
        use look::{Flush, OnAir, Span, Stats, Tone, Trend};
        let stats = Stats { waste: Some(81), drink: Some(67), processor: Some((super::super::DISTILLING, Span::Hours(5))), signal: Some(true), flush: Some(Flush::Ago(Span::Hours(3))), miles: None, clock: Some(16 * 60 + 40), spot: None };
        Scene { level: 57.0, words: "57%".into(), bubbles: true, trend: Some(Trend::Up), onair: Some(OnAir { words: p::LIVE.t().into(), tone: Tone::Live, dot: true }), stats, ..Scene::default() }
    }

    fn show(name: &str) -> Due {
        Due::Show(SHOWS.iter().position(|s| s.name == name).unwrap())
    }

    fn bump(due: Due, ms: i64) -> Shown {
        let now = Now { online: true, reading: None, ..Now::default() };
        Shown::Bump { serial: 1, recipe: Arc::new(tests_recipe(due, &now)), ms, set: (85, 48) }
    }

    /// A picture of the card that only moves the bug's color on is the picture drawn whole at the same moment: the main program and a
    /// show, what it says changed only the bug's box.
    #[test]
    fn a_picture_that_only_moves_the_bugs_color_on_is_the_whole_picture_drawn_then() {
        for moments in [vec![Shown::Main(Box::new(base_scene()), 0)], vec![bump(show("crib"), 0), bump(show("crib"), 16_000)]] {
            fresh();
            // Just out of a move: all its color, going.
            FADE.set(Fade { from: 1.0, to: 1.0, since: 0.0 });
            let mut a = Feeder::new();
            let moment = moments.last().unwrap();
            for m in &moments {
                assert_eq!(a.draw(m).map(|r| r.w), Some(SCREEN_W), "{m:?}");
            }
            at(400.0);
            assert!(a.fading());
            let r = a.draw(moment).expect("its color's moved on");
            assert!(r.w < 120 && r.h < 120 && r.right() > 440 && r.bottom() > 300, "{r:?}");
            let mut b = Feeder::new();
            for m in &moments {
                b.draw(m);
            }
            let off: Vec<usize> = (0..SCREEN_W * SCREEN_H).filter(|i| a.pixels()[i * 4..i * 4 + 3] != b.pixels()[i * 4..i * 4 + 3]).collect();
            assert!(off.is_empty(), "{moment:?}: {} pixels differ, from {:?}", off.len(), off.first().map(|i| (i % SCREEN_W, i / SCREEN_W)));
            // Gray again, and then nothing more to do.
            at(1300.0);
            assert!(a.draw(moment).is_some());
            assert!(!a.fading() && a.draw(moment).is_none());
        }
    }

    /// On the card the lower thirds and the credits keep out of the bug's corner (fine.rs's `bug_corner`), as it stays up while
    /// they're up: every line of PTV's a band or a credit could say (no longer than look.rs's `LINE`), as long as it can be, in every
    /// language, from where they start (two dots in from title safe's left), the band a little past its words.
    #[test]
    fn the_bands_and_the_credits_keep_clear_of_the_bugs_corner() {
        let (d, x) = (6i64, 64 + 2 * 8);
        let corner = 576 - super::super::fine::BUG_CORNER.0 * d;
        super::super::fine::drawing(None, || {
            for language in 0..crate::lang::LANGUAGES.len() {
                for id in crate::lang::ptv::all() {
                    let text = crate::lang::fill(id.of(language), &[("level", &100), ("time", &"23:59"), ("n", &99)]);
                    if text.chars().count() > look::LINE {
                        continue;
                    }
                    let band = x + look::text_width(&text, d) + 3 * d;
                    let words = x + super::super::fine::set_in(super::super::glow::style().label, || super::super::fine::width(&text, d));
                    assert!(band.max(words) < corner, "{}: {}: {text} reaches {}", crate::lang::LANGUAGES[language].code, id.key(), band.max(words));
                }
            }
        });
    }

    /// On the card the bug rests in its corner all through UP NEXT's call, as a channel's bug stayed where it was while a snipe ran:
    /// where the set's crouches and leaps into the tab, the card's corner is at every frame what it is with nothing called.
    #[test]
    fn through_up_nexts_call_the_cards_bug_rests_in_its_corner() {
        use crate::lang::ptv as p;
        let base = base_scene();
        let up_next = look::Card { kicker: Some(p::UP_NEXT.t().into()), line: p::SHOW_NEWS.t().into(), bug: true };
        // The bug's own box and a little round it, well clear of the tab and the band in the bottom left.
        let corner = Rect::new(496, 332, 80, 68);
        let rest = crop(&card(&main_at(base.clone()), 0.0), corner);
        assert!((0..corner.h).any(|y| (0..corner.w).any(|x| rest.get(x, y) != rest.get(0, 0))), "there's a bug in the corner");
        for f in 0..look::CALL_FRAMES {
            let called = crop(&card(&main_at(Scene { lower: Some(up_next.clone()), call: Some(f), ..base.clone() }), 0.0), corner);
            let off = (0..corner.h).flat_map(|y| (0..corner.w).map(move |x| (x, y))).filter(|&(x, y)| called.get(x, y) != rest.get(x, y)).count();
            assert_eq!(off, 0, "frame {f} of the call: {off} pixels of the corner differ from the bug at rest");
        }
    }

    // --- Costs and pictures -----------------------------------------------------------------------------------------------------

    /// What the bug costs the feeds' thread, in its own cycles (`QueryThreadCycleTime`): a picture of it made (at rest; each frame
    /// of each move), and laid from what's kept, at rest and with its color moving. Built optimized:
    /// `cargo test --release -p pms --lib -- --ignored what_the_bug_costs --nocapture --test-threads=1`.
    #[test]
    #[ignore = "measures"]
    fn what_the_bug_costs() {
        let cycles = super::super::gpu::cycles;
        let mut s = Shot::plain(640, 480, GROUND);
        let rounds = 40;
        let made = |m: Moment| {
            forget();
            let c = cycles();
            let _ = kept(&m, (560, 400));
            cycles() - c
        };
        let rest_made = (0..rounds).map(|_| made(rest())).sum::<u64>() as f64 / rounds as f64 / 1e6;
        fresh();
        let _ = kept(&rest(), (560, 400));
        let mut lay_at = |c: f32| {
            FADE.set(Fade { from: c, to: c, since: 0.0 });
            let t = cycles();
            for _ in 0..rounds {
                lay(&mut On(&mut s), &Asked { at: (560, 400), m: rest() });
            }
            (cycles() - t) as f64 / rounds as f64 / 1e6
        };
        let (laid, laid_fading) = (lay_at(0.0), lay_at(0.5));
        let look = kept(&rest(), (560, 400)).unwrap();
        println!("at rest: made {rest_made:.2} M cycles ({} by {} pixels, {} KB kept), laid {laid:.3} M, laid while its color moves {laid_fading:.3} M", look.w, look.h, (look.gray.len() * 10 + look.shade.as_ref().map_or(0, |s| s.1.len())) / 1024);
        let mut worst = 0.0f64;
        for mv in [Move::Shine, Move::Flip, Move::Fill, Move::Hop, Move::Float, Move::Skins, Move::Drip, Move::WalkOff, Move::Headbang, Move::Worm] {
            let n = mv.lengths(57.0).len();
            let each: Vec<f64> = (0..n).map(|f| made(moving(mv, f as u8)) as f64 / 1e6).collect();
            worst = each.iter().copied().fold(worst, f64::max);
            println!("{mv:?}: a frame made {:.2} M cycles on the whole, {:.2} M at most", each.iter().sum::<f64>() / n as f64, each.iter().copied().fold(0.0, f64::max));
        }
        println!("the most a frame of a move costs to make: {worst:.2} M cycles");
    }

    /// A screen of the card as its player shows it: through the subtle signal, and back to square pixels, 640 by 480.
    fn as_card(bgra: &[u8]) -> Pic {
        let mut s = crate::feed::signal::Signal::new();
        s.encode(bgra, &[Rect::new(0, 0, SCREEN_W, SCREEN_H)]);
        let r = s.raster();
        let (rw, rh) = (crate::feed::FEED_W, crate::feed::FEED_H);
        let mut out = Pic::new(SCREEN_W, SCREEN_H);
        for y in 0..SCREEN_H.min(rh) {
            for x in 0..SCREEN_W {
                let fx = (x as f32 + 0.5) * rw as f32 / SCREEN_W as f32 - 0.5;
                let (x0, k) = (fx.floor().max(0.0) as usize, fx - fx.floor());
                let x1 = (x0 + 1).min(rw - 1);
                let at = |x: usize, c: usize| f32::from(r[(y * rw + x) * 4 + c]);
                out.set(x as i32, y as i32, [2, 1, 0].map(|c| (at(x0, c) * (1.0 - k) + at(x1, c) * k).round() as u8));
            }
        }
        out
    }

    fn crop(p: &Pic, r: Rect) -> Pic {
        let mut out = Pic::new(r.w, r.h);
        out.blit(p, r, 0, 0);
        out
    }

    /// `p` made `ow` wide, each pixel the average of what it covers.
    fn shrunk(p: &Pic, ow: usize) -> Pic {
        let k = p.w as f32 / ow as f32;
        let oh = (p.h as f32 / k).round() as usize;
        let mut out = Pic::new(ow, oh);
        for j in 0..oh {
            for i in 0..ow {
                let (x0, y0) = (i as f32 * k, j as f32 * k);
                let (mut sum, mut n) = ([0f32; 3], 0f32);
                for yy in y0.floor() as usize..((y0 + k).ceil() as usize).min(p.h) {
                    for xx in x0.floor() as usize..((x0 + k).ceil() as usize).min(p.w) {
                        let a = (((xx + 1) as f32).min(x0 + k) - (xx as f32).max(x0)).max(0.0) * (((yy + 1) as f32).min(y0 + k) - (yy as f32).max(y0)).max(0.0);
                        let c = p.get(xx, yy);
                        (0..3).for_each(|m| sum[m] += f32::from(c[m]) * a);
                        n += a;
                    }
                }
                out.set(i as i32, j as i32, sum.map(|v| (v / n.max(1e-6)).round() as u8));
            }
        }
        out
    }

    fn zoomed(p: &Pic, k: usize) -> Pic {
        let mut out = Pic::new(p.w * k, p.h * k);
        for y in 0..out.h {
            for x in 0..out.w {
                out.set(x as i32, y as i32, p.get(x / k, y / k));
            }
        }
        out
    }

    const SHEET: Rgb = [30, 30, 34];
    const CAPTION: Face = Face::new(9.0, 1.6);

    /// Pictures side by side, their tops level, under a caption if there's one.
    fn row(parts: &[Pic], caption: Option<&str>) -> Pic {
        let gap = 4;
        let top = if caption.is_some() { 15 } else { 0 };
        let w = parts.iter().map(|p| p.w).sum::<usize>() + gap * parts.len().saturating_sub(1);
        let h = parts.iter().map(|p| p.h).max().unwrap_or(0) + top;
        let mut out = Pic::new(w.max(1), h.max(1));
        out.rect(0, 0, w as i32, h as i32, SHEET);
        if let Some(c) = caption {
            CAPTION.draw(&mut out, c, 2, 3, [220, 220, 210]);
        }
        let mut x = 0;
        for p in parts {
            out.put(p, x as i32, top as i32);
            x += p.w + gap;
        }
        out
    }

    /// Pictures one under another, on the sheet's gray.
    fn stack(parts: &[Pic]) -> Pic {
        let gap = 6;
        let w = parts.iter().map(|p| p.w).max().unwrap_or(1) + 2 * gap;
        let h = parts.iter().map(|p| p.h + gap).sum::<usize>() + gap;
        let mut out = Pic::new(w, h);
        out.rect(0, 0, w as i32, h as i32, SHEET);
        let mut y = gap;
        for p in parts {
            out.put(p, gap as i32, y as i32);
            y += p.h + gap;
        }
        out
    }

    fn save(p: &Pic, path: &std::path::Path) {
        assert!(p.w <= 500, "{} is {} wide", path.display(), p.w);
        let rgb: Vec<u8> = (0..p.h).flat_map(|y| (0..p.w).map(move |x| (x, y))).flat_map(|(x, y)| p.get(x, y)).collect();
        let file = std::fs::File::create(path).unwrap();
        let mut e = png::Encoder::new(file, p.w as u32, p.h as u32);
        e.set_color(png::ColorType::Rgb);
        e.write_header().unwrap().write_image_data(&rgb).unwrap();
    }

    /// The card at `moment`, its bug's color `c` of the way in, as its player shows it.
    fn card(moment: &Shown, c: f32) -> Pic {
        fresh();
        let mut f = Feeder::new();
        // A show from its start, as the set plays it.
        if let Shown::Bump { serial, recipe, set, .. } = moment {
            f.draw(&Shown::Bump { serial: *serial, recipe: recipe.clone(), ms: 0, set: *set });
        }
        f.draw(moment);
        // As much color as asked for, whatever the moment wants: the bug laid again with it.
        FADE.set(Fade { from: c, to: c, since: 0.0 });
        f.draw(moment);
        as_card(f.pixels())
    }

    fn main_at(scene: Scene) -> Shown {
        Shown::Main(Box::new(scene), 0)
    }

    /// For looking at: PTV's bug on the card, high fidelity, in the bottom right, into `PMS_LOGO_MOCKUPS` (a folder):
    /// `logo-ptv-frames.png` (in place on the card's frames: the card small, its corner as it is), `-moves.png` (each of the set's
    /// moves frame by frame), `-fade.png` (its color coming and going), `-holidays.png` (dressed for the day). Built optimized:
    /// `cargo test --release -p pms --lib -- --ignored logo_mockups`.
    #[test]
    #[ignore = "writes pictures, for looking at"]
    fn logo_mockups() {
        let Some(out) = std::env::var_os("PMS_LOGO_MOCKUPS").map(std::path::PathBuf::from) else { return };
        use crate::lang::ptv as p;
        use look::{CALL_FRAMES, Card};
        let base = base_scene();
        let corner = Rect::new(380, 300, 260, 132);
        let framed = |c: &Pic, caption: &str| row(&[shrunk(c, 213), crop(c, corner)], Some(caption));
        let up_next = Card { kicker: Some(p::UP_NEXT.t().into()), line: p::SHOW_NEWS.t().into(), bug: true };
        let tab = card(&main_at(Scene { lower: Some(up_next.clone()), call: Some(CALL_FRAMES - 1), ..base.clone() }), 0.0);
        let still = card(&main_at(base.clone()), 0.0);
        let rows = vec![
            framed(&still, "THE MAIN PROGRAM, AT REST"),
            row(&[zoomed(&crop(&still, Rect::new(470, 316, 120, 96)), 2)], Some("AT REST OVER HIS BOOTS, 2X")),
            framed(&card(&main_at(Scene { bug: Bug { mv: Some((Move::Shine, 3)), ..Bug::default() }, ..base.clone() }), 1.0), "THE MAIN PROGRAM, A SHINE: IN COLOR"),
            framed(&card(&main_at(Scene { bug: Bug { back: Some((2, false)), ..Bug::default() }, ..base.clone() }), 1.0), "BACK FROM A BREAK: THE SPLAT"),
            framed(&card(&main_at(Scene { lower: Some(up_next), call: Some(1), ..base.clone() }), 0.0), "UP NEXT, ITS CALL: AT REST IN ITS CORNER"),
            row(&[shrunk(&tab, 213), crop(&tab, Rect::new(40, 300, 260, 132))], Some("UP NEXT: THE LOGO IN ITS TAB")),
            framed(&card(&bump(show("crib"), 16_000), 0.0), "A SHOW: CRIB"),
            framed(&card(&bump(show("news"), 6000), 0.0), "A SHOW: THE NEWS"),
            framed(&card(&bump(show("crib"), 11_000), 0.0), "YOU ARE WATCHING, OVER A SHOW"),
        ];
        save(&stack(&rows), &out.join("logo-ptv-frames.png"));
        // Up while the bottom left's taken: a lower third, a video's credit, UP NEXT's tab, a homage's credit; the bottom of the card
        // at 1:1, the band's end and the bug.
        let band = Rect::new(100, 292, 480, 140);
        let homage = super::super::bumps::Kind::Showroom;
        let credit_ms = (homage.frames() * 1000 / super::super::bumps::FPS) as i64 + 1500;
        let rows = vec![
            row(&[crop(&card(&main_at(Scene { lower: Some(Card { kicker: None, line: p::WASTE.with(&[("level", &81)]), bug: false }), ..base.clone() }), 0.0), band)], Some("A LOWER THIRD: THE BUG STAYS UP")),
            row(&[crop(&card(&main_at(Scene { credit: Some(vec!["DIRE STRAINS".into(), "PEE FOR NOTHING".into(), "PTV".into()]), ..base.clone() }), 0.0), band)], Some("A VIDEO'S CREDIT: THE BUG STAYS UP")),
            row(&[crop(&tab, band)], Some("UP NEXT: ITS TAB, AND THE BUG IN ITS CORNER")),
            row(&[crop(&card(&bump(Due::Bump(homage), credit_ms), 0.0), band)], Some("A HOMAGE'S CREDIT, OVER ITS LAST PICTURE")),
        ];
        save(&stack(&rows), &out.join("logo-ptv-bands.png"));
        // Each move, frame by frame, its corner of the main program at 1:1, in color.
        let moves: [(&str, Move, &[u8]); 9] = [
            ("SHINE", Move::Shine, &[0, 2, 4, 6]),
            ("FLIP", Move::Flip, &[0, 1, 2, 3]),
            ("FILL", Move::Fill, &[0, 2, 3, 5]),
            ("HOP", Move::Hop, &[0, 2, 3, 6]),
            ("FLOAT", Move::Float, &[0, 1, 2, 4]),
            ("SKINS", Move::Skins, &[0, 1, 2, 3]),
            ("DRIP", Move::Drip, &[0, 1]),
            ("WALK OFF", Move::WalkOff, &[3, 5, 18, 21]),
            ("HEADBANG", Move::Headbang, &[0, 1]),
        ];
        let at_corner = Rect::new(450, 310, 112, 86);
        let mut rows = vec![row(&[crop(&card(&main_at(base.clone()), 0.0), at_corner)], Some("AT REST"))];
        for (name, mv, frames) in moves {
            let parts: Vec<Pic> = frames.iter().map(|f| crop(&card(&main_at(Scene { bug: Bug { mv: Some((mv, *f)), ..Bug::default() }, ..base.clone() }), if mv == Move::Fill { 0.0 } else { 1.0 }), at_corner)).collect();
            let said = format!("{name}: FRAMES {}", frames.iter().map(u8::to_string).collect::<Vec<_>>().join(" "));
            rows.push(row(&parts, Some(&said)));
        }
        let states = [Bug { rise: Some(3), ..Bug::default() }, Bug { flush: Some(2), ..Bug::default() }, Bug { flush: Some(7), ..Bug::default() }];
        let parts: Vec<Pic> = states.iter().map(|b| crop(&card(&main_at(Scene { bug: *b, ..base.clone() }), if b.rise.is_some() { 0.0 } else { 1.0 }), at_corner)).collect();
        rows.push(row(&parts, Some("TANK GOING UP; DOWN THE DRAIN; THE DRAIN")));
        save(&stack(&rows), &out.join("logo-ptv-moves.png"));
        // PTV ♥ WORM, frame by frame: sliding over, the plus, a letter landing, held, the heart, beating, the tv floating, bye.
        let wide_corner = Rect::new(326, 300, 238, 96);
        let frames: [(u8, &str); 10] = [(2, "SLIDING OVER"), (5, "THE PLUS"), (14, "A LETTER LANDING"), (19, "HELD"), (21, "PLUS TO HEART"), (23, "THE HEART"), (29, "BEATING, CRAWLING"), (42, "A HAPPY HOP"), (60, "THE TV FLOATS"), (78, "BYE")];
        let parts: Vec<Pic> = frames.iter().map(|(f, _)| crop(&card(&main_at(Scene { bug: Bug { mv: Some((Move::Worm, *f)), ..Bug::default() }, ..base.clone() }), 1.0), wide_corner)).collect();
        let names: Vec<&str> = frames.iter().map(|(_, n)| *n).collect();
        let rows: Vec<Pic> = parts.chunks(2).zip(names.chunks(2)).map(|(two, said)| row(two, Some(&said.join(" / ")))).collect();
        save(&stack(&rows), &out.join("logo-ptv-worm.png"));
        // Its color coming in over a shine's first frames, on the feed's clock, and going, a second after it.
        let fade_at = |mv: Option<(Move, u8)>, c: f32| crop(&card(&main_at(Scene { bug: Bug { mv, ..Bug::default() }, ..base.clone() }), c), Rect::new(470, 320, 92, 70));
        let rising: Vec<Pic> = [(0u8, 0.0f64), (0, 40.0), (1, 125.0), (2, 210.0), (3, 250.0)].iter().map(|(f, t)| fade_at(Some((Move::Shine, *f)), amount_at(Fade { from: 0.0, to: 1.0, since: 0.0 }, *t))).collect();
        let falling: Vec<Pic> = [0.0f64, 250.0, 500.0, 750.0, 1000.0].iter().map(|t| fade_at(None, amount_at(Fade { from: 1.0, to: 0.0, since: 0.0 }, *t))).collect();
        let rows = vec![row(&rising, Some("COMING IN: 0, 40, 125, 210, 250 MS")), row(&falling, Some("GOING, AT REST: 0, 250, 500, 750, 1000 MS"))];
        save(&stack(&rows), &out.join("logo-ptv-fade.png"));
        // Dressed for the day: at rest, and in a shine.
        let mut rows = Vec::new();
        for (name, season) in [("DECEMBER", Season::Santa), ("HALLOWEEN", Season::Pumpkin)] {
            let parts: Vec<Pic> = [(None, 0.0), (Some((Move::Shine, 3)), 1.0)].iter().map(|(mv, c)| zoomed(&crop(&card(&main_at(Scene { bug: Bug { mv: *mv, season: Some(season), ..Bug::default() }, ..base.clone() }), *c), Rect::new(484, 300, 96, 100)), 2)).collect();
            rows.push(row(&parts, Some(&format!("{name}: AT REST, IN A SHINE (TWICE AS BIG)"))));
        }
        save(&stack(&rows), &out.join("logo-ptv-holidays.png"));
    }
}
