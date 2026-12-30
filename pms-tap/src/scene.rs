//! PTV's own notification cards (toast.rs, `style=ptv-fill`, `style=ptv-drain` and `style=ptv-over`): the card is a window on space, black, with
//! the stars and the planets that are in the sky just now (the daemon says which, and where: those somebody under the station
//! would see, the stars as bright as they are and of their own colors, twinkling; Saturn's ring glints), an eight ball that
//! goes round every two minutes by the clock, and it's a tank.
//! When somebody's gone, it fills: a yellow sea rises from its floor to its top over exactly as long as the card stays, which
//! is the card's countdown. When the tank's been flushed, it starts full and drains to nothing, as exactly.
//!
//! And there's a red and white beach ball, turning. Left to itself it floats in space, in from the left of the card and
//! across it at the pace the countdown's bar runs down. A sea that rises under it picks it up, and carries it the same way
//! more slowly, up and out of the top of the card if it comes to that. Over a sea that's draining it has weight: it drops
//! onto it from above, with a splash, rides it down, and when there's no longer sea enough to float it, it's aground, weight
//! is gone again, and it bounces off the floor and floats on. The card's floor stops it; nothing else does.
//!
//! When the station's about to go over your house there's no sea, and no ball: the station crosses the card in its place, up from
//! one side of it and down to the other, as it's about to cross the sky.
//!
//! None of it is drawn from here as it goes: it's all the compositor's, set going as the card's made and as its countdown
//! starts (keyframes and expressions), so Explorer's UI thread does nothing for it afterwards. What moves by rule is worked
//! out here beforehand and handed over as keyframes: the ball's flight (`flight`: a little mechanics, a step at a time) and
//! the splash where it meets the sea (`splash`: the wave equation along the sea). The sea's surface is a line through
//! `COLUMNS` + 1 points, each riding a swell that travels along it and the splash; each column of the sea is leant so that
//! its top runs from its left point to its right, so the surface is drawn as the line between the points, not as steps. Its
//! level is one number, `Level`, that the rest hang from by expressions. The planets and the ball are pictures (pms-art's
//! space.rs draws them, the ball in `BALL_FRAMES` turns; the daemon puts them in PimpMyShell's data folder), shown by XAML,
//! which frees what it shows; everything else is sprites from stage.rs's pool, given back when the card's taken apart.
//! Nothing's left to chance: a card of a kind, for as long, at the same time of day, is the same card.
//!
//! The ball's behind the sea, not on it: the sea can be half seen through, so what of the ball is under shows through it,
//! dimmed; but the surface itself is a band that nothing shows through, so the ball's seen to be in the sea, cut by its edge.
//!
//!   outer (toast.rs)
//!     sky      Canvas: the stars, a layer hung on it
//!     planets  Canvas: the pictures, each where an expression has it
//!     float    Canvas: the ball
//!     sea      Canvas: the sea's columns, its bubbles and the splash's drops, a layer hung on it
//!     ...the card's own insides, over all of it

use pms_xaml::{Canvas, ElementCompositionPreview, UIElement};
use windows::Foundation::TimeSpan;
use windows::UI::Color;
use windows::UI::Composition::*;
use windows_core::{HSTRING, Interface};
use windows_numerics::{Vector2, Vector3};

use crate::commands::R;

/// The planets: what the daemon calls each (`sky=`), its picture's file, how big it's shown, and where it is, across the card
/// and down it, when the daemon hasn't said which are in the sky (a card made by hand: all of them, in a row).
const PLANETS: [(&str, &str, f32, f32, f32, f32); 7] = [
    ("mercury", "ptv-mercury.png", 8.0, 8.0, 0.13, 0.70),
    ("venus", "ptv-venus.png", 11.0, 11.0, 0.25, 0.30),
    ("mars", "ptv-mars.png", 10.0, 10.0, 0.37, 0.68),
    ("jupiter", "ptv-jupiter.png", 22.0, 22.0, 0.52, 0.40),
    ("saturn", "ptv-saturn.png", 40.0, 24.0, 0.71, 0.50),
    ("uranus", "ptv-uranus.png", 14.0, 14.0, 0.86, 0.28),
    ("neptune", "ptv-neptune.png", 14.0, 14.0, 0.95, 0.72),
];
/// The eight ball's picture, and its side.
const ODDITY: (&str, f32) = ("ptv-eight.png", 16.0);
/// How many pictures the ball's turning is in (`ptv-ball-00.png` on); and the one it is if those aren't there.
const BALL_FRAMES: usize = 16;
const BALL_STILL: &str = "ptv-ball.png";
/// The space station's picture: as big as the ball.
const STATION: &str = "ptv-station.png";

/// Every picture, by its file's name in PimpMyShell's data folder: the daemon puts them there (its tray.rs has the same
/// names), from what pms-art's space.rs drew.
pub const ART: [&str; 26] = [
    "ptv-mercury.png",
    "ptv-venus.png",
    "ptv-mars.png",
    "ptv-jupiter.png",
    "ptv-saturn.png",
    "ptv-uranus.png",
    "ptv-neptune.png",
    "ptv-eight.png",
    "ptv-ball.png",
    "ptv-ball-00.png",
    "ptv-ball-01.png",
    "ptv-ball-02.png",
    "ptv-ball-03.png",
    "ptv-ball-04.png",
    "ptv-ball-05.png",
    "ptv-ball-06.png",
    "ptv-ball-07.png",
    "ptv-ball-08.png",
    "ptv-ball-09.png",
    "ptv-ball-10.png",
    "ptv-ball-11.png",
    "ptv-ball-12.png",
    "ptv-ball-13.png",
    "ptv-ball-14.png",
    "ptv-ball-15.png",
    "ptv-station.png",
];

/// Which way the sea goes.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Kind {
    /// Somebody went: it fills.
    Fill,
    /// The tank's been flushed: it drains.
    Drain,
    /// The station's about to go over: no sea.
    Over,
}

impl Kind {
    /// The kind a card's `style=` asks for, if it's one of these.
    pub(crate) fn of(style: &str) -> Option<Kind> {
        match style {
            "ptv-fill" => Some(Kind::Fill),
            "ptv-drain" => Some(Kind::Drain),
            "ptv-over" => Some(Kind::Over),
            _ => None,
        }
    }

    /// How full it is as the card comes and as it goes, 0 to 1.
    fn levels(self) -> (f32, f32) {
        match self {
            Kind::Fill => (0.10, 1.0),
            Kind::Drain => (0.92, 0.0),
            Kind::Over => (0.0, 0.0),
        }
    }
}

/// Space, behind it all; and the card's rim.
pub(crate) const SPACE: Color = Color { A: 0xF4, R: 0x04, G: 0x05, B: 0x10 };
pub(crate) const SPACE_HOVER: Color = Color { A: 0xF8, R: 0x0A, G: 0x0C, B: 0x20 };
pub(crate) const RIM: Color = Color { A: 0xD0, R: 0x3A, G: 0x4C, B: 0x96 };

/// How many columns the sea's in: its surface is a line through one more point than that.
const COLUMNS: usize = 36;
/// The ball's side, in DIPs; and how much of its height is under when it floats.
const BALL: f32 = 20.0;
const FLOATS: f32 = 0.36;
/// The card's height that the ball's flight is worked out for, in DIPs: the card's own is this or near it, and where the
/// ball is, is handed over as a share of the height.
const TALL: f32 = 44.0;
/// The eight ball's round: how long it is, in seconds, and how much of it is spent crossing the card. On the even minute
/// it's coming in at the left; half a minute on, it's half way across; on the odd minute it's gone, for a minute.
const ROUND_S: f32 = 120.0;
const CROSSING_S: f32 = 60.0;
/// The splash: how long it's worked out for, in seconds, and how many times a second it's handed over.
const SPLASH_S: f32 = 2.6;
const SPLASH_HZ: usize = 15;

fn w(e: windows_core::Error) -> String {
    e.message()
}

fn ms(n: i64) -> TimeSpan {
    TimeSpan { Duration: n * 10_000 }
}

fn rgb(c: u32, a: u8) -> Color {
    Color { A: a, R: (c >> 16) as u8, G: (c >> 8) as u8, B: c as u8 }
}

/// A number from `k`, 0 to 1: the same every time, for where the stars are and when they blink.
fn dealt(k: u32) -> f32 {
    let mut h = k.wrapping_mul(0x9E37_79B9) ^ 0x85EB_CA6B;
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A_2D39);
    h ^= h >> 15;
    (h & 0xFFFF) as f32 / 65535.0
}

/// How the sea moves when it's struck at point `k` of `n`: each point's height above where it lay, in DIPs (down is more),
/// `SPLASH_HZ` times a second for `SPLASH_S` seconds, the first as it's struck. The wave equation along the row, with the
/// row's ends as walls, struck downwards, losing a little all the time, and brought to rest by the end, so that what follows
/// it starts from still water.
pub(crate) fn splash(n: usize, k: usize) -> Vec<Vec<f32>> {
    // Points a second the waves travel, how fast they die, and how hard it's struck (DIPs a second, at the middle of it).
    const SPEED: f32 = 13.0;
    const DIES: f32 = 1.5;
    const STRUCK: f32 = 95.0;
    const STEPS_A_SECOND: usize = 240;
    let dt = 1.0 / STEPS_A_SECOND as f32;
    let mut height = vec![0.0f32; n];
    let mut speed: Vec<f32> = (0..n).map(|i| STRUCK * (-((i as f32 - k as f32) / 1.5).powi(2)).exp()).collect();
    let every = STEPS_A_SECOND / SPLASH_HZ;
    let frames = (SPLASH_S * SPLASH_HZ as f32) as usize + 1;
    let mut out = vec![Vec::with_capacity(frames); n];
    for step in 0..(frames - 1) * every + 1 {
        if step % every == 0 {
            let t = step as f32 * dt / SPLASH_S;
            // To rest by the end, however it's going.
            let fade = (1.0 - t.powi(3)).max(0.0);
            for (series, h) in out.iter_mut().zip(&height) {
                series.push(h * fade);
            }
        }
        let was = height.clone();
        for i in 0..n {
            let (left, right) = (was[i.saturating_sub(1)], was[(i + 1).min(n - 1)]);
            let pull = SPEED * SPEED * (left - 2.0 * was[i] + right);
            speed[i] += (pull - DIES * speed[i]) * dt;
            height[i] += speed[i] * dt;
        }
    }
    out
}

/// The ball's flight over a card that stays `total` seconds: where its middle is, across the card (0 to 1; it starts off
/// the card's left) and down it (as a share of the card's height: under 0 is above the card), and how far it's turned (in
/// turns of its pictures), each `hz` times a second from the card's coming; and when and where it met the sea, and how hard
/// (DIPs a second), if it did.
pub(crate) struct Flight {
    hz: f32,
    across: Vec<f32>,
    down: Vec<f32>,
    turned: Vec<f32>,
    met: Option<(f32, f32, f32)>,
}

/// Works the flight out, a 120th of a second at a time. In space nothing pushes it: it goes as it's going. In the sea, what
/// floats is pushed towards floating (a spring, to where `FLOATS` of it is under) and dragged along with the water, up or
/// down and to the right, at under half its own pace. Over a draining sea it has weight until it's aground.
pub(crate) fn flight(kind: Kind, total: f32) -> Flight {
    const STEPS_A_SECOND: f32 = 120.0;
    let total = total.clamp(0.5, 600.0);
    let dt = 1.0 / STEPS_A_SECOND;
    let half = BALL / 2.0;
    let (from, to) = kind.levels();
    let level = |t: f32| from + (to - from) * (t / total).clamp(0.0, 1.0);
    // How fast the surface is going down the card, in DIPs a second (up, for a sea that's filling).
    let surface_speed = -TALL * (to - from) / total;
    // Its own pace: off the left of the card to off its right in the time the card has. And the sea's.
    let own = 1.12 / total;
    let carried = 0.45 * own;
    let (mut x, mut y, mut vx, mut vy) = match kind {
        Kind::Fill => (-0.06, 0.36 * TALL, own, 0.0),
        Kind::Drain => (-0.02, -half - 18.0, own, 0.0),
        Kind::Over => (-0.06, TALL, own, 0.0),
    };
    let (mut weight, mut freed, mut met, mut turns) = (kind == Kind::Drain, false, None, 0.0f32);
    // Handed over 20 times a second, or as often as comes to 400 times in all, if the card stays long.
    let every = (6.0f32).max((total * STEPS_A_SECOND / 400.0).ceil()) as usize;
    let steps = (total * STEPS_A_SECOND) as usize;
    let mut f = Flight { hz: STEPS_A_SECOND / every as f32, across: Vec::new(), down: Vec::new(), turned: Vec::new(), met: None };
    for step in 0..=steps {
        let t = step as f32 * dt;
        if kind == Kind::Over {
            // Up from the ground on the left, to its highest half way, and down to it on the right.
            let across = t / total;
            (x, y) = (-0.06 + 1.12 * across, TALL * (0.92 - 0.7 * (std::f32::consts::PI * across).sin()));
        }
        if step % every == 0 {
            f.across.push(x);
            f.down.push(y / TALL);
            f.turned.push(turns);
        }
        if kind == Kind::Over {
            continue;
        }
        let surface = TALL * (1.0 - level(t));
        // How much of its height is under the sea.
        let under = ((y + half - surface) / BALL).clamp(0.0, 1.0);
        let afloat = under > 0.0 && !freed && level(t) > 0.0;
        if afloat {
            if met.is_none() {
                met = Some((t, x, (vy - surface_speed).abs()));
            }
            // Bobbing a little as it rides, as anything afloat does.
            let bob = (t * 2.7).sin() * 0.03;
            vy += (-(under - FLOATS - bob) * 520.0 - (vy - surface_speed) * 5.0) * dt;
            vx += (carried - vx) * (dt / 0.5);
        } else if weight {
            vy += 240.0 * dt;
        }
        x += vx * dt;
        y += vy * dt;
        // The card's floor.
        if y + half > TALL {
            y = TALL - half;
            if weight && met.is_some() {
                // Aground: there's no sea left to float it. Weight's gone with it, and it's off the floor and on its way.
                (weight, freed) = (false, true);
                vy = -(vy.abs() * 0.9).max(15.0);
                vx = own;
            } else {
                vy = -vy.abs() * 0.55;
            }
        }
        // It turns as it goes: faster in space, lazily afloat.
        turns += (0.18 + 0.42 * (vx / own).clamp(0.0, 1.5)) * dt;
    }
    f.met = met;
    f
}

/// A planet (or anything else in the sky) as the card has it: its picture, where its middle is across the card and down
/// it, and its size.
struct Placed {
    picture: UIElement,
    across: f32,
    down: f32,
    wide: f32,
    tall: f32,
    saturn: bool,
}

/// What XAML shows of a scene, made with the card: the four layers, bottom first, and what's in them that'll be set going.
pub(crate) struct Parts {
    pub(crate) kind: Kind,
    /// The layers, for the card to put under its own insides, in this order.
    pub(crate) layers: Vec<UIElement>,
    sky: UIElement,
    sea: UIElement,
    /// The stars the daemon's said are up: none, for a card that's to have stars of its own, anywhere.
    stars: Vec<Star>,
    planets: Vec<Placed>,
    oddity: Option<UIElement>,
    /// The ball's holder, which goes where the ball goes; and the ball's pictures in it, one for each turn of it (or the one).
    ball: Option<(UIElement, Vec<UIElement>)>,
}

/// A star the daemon's said is in the sky: where it is across the card and down it, how bright (its magnitude: the less, the
/// brighter), and its color, as one of `STAR_COLORS`.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Star {
    across: f32,
    down: f32,
    magnitude: f32,
    color: u8,
}

/// The colors a star can be, from blue-white to red (pms's iss/stars.rs says which of them a star is, from its B-V).
const STAR_COLORS: [u32; 5] = [0xB4_CC_FF, 0xFF_FF_FF, 0xFF_F2_C4, 0xFF_CC_8C, 0xFF_A2_84];

/// What the daemon calls a star in a card's `sky=`: `*`, its color, and its magnitude with its sign (`*1-1.5` is Sirius).
/// Its color and its magnitude from that; none, for anything that isn't a star's name (a planet's).
pub fn star(name: &str) -> Option<(u8, f32)> {
    let rest = name.strip_prefix('*')?;
    let color = rest.chars().next()?.to_digit(10).filter(|c| (*c as usize) < STAR_COLORS.len())? as u8;
    let magnitude = rest[1..].parse::<f32>().ok().filter(|m| m.is_finite())?;
    Some((color, magnitude))
}

/// How a star of a magnitude is drawn: whether it's a cross of light (the few brightest: Sirius, Vega, and their like), how
/// big across in DIPs, and how bright at its brightest (0 to 1). Down to magnitude 3, which is as faint as the daemon sends.
fn star_look(magnitude: f32) -> (bool, f32, f32) {
    match magnitude {
        m if m < 0.6 => (true, if m < 0.0 { 9.0 } else { 7.0 }, 1.0),
        m if m < 1.4 => (false, 2.0, 1.0),
        m if m < 2.2 => (false, 1.5, 1.0),
        m => (false, 1.0, (1.0 - (m - 2.2) * 0.45).clamp(0.55, 1.0)),
    }
}

fn layer() -> R<Canvas> {
    let c = crate::stage::canvas()?;
    c.SetIsHitTestVisible(false).map_err(w)?;
    Ok(c)
}

/// The scene's elements, for a display of `px` pixels a DIP: with the planets that are in the `sky` (each by its name, and
/// where it is across the card and down it), or all of them in a row if nobody's said; and the stars that are in it (`star`).
/// A picture that isn't there (the daemon hasn't put it there) is left out, and the rest goes on.
pub(crate) fn parts(kind: Kind, px: f64, sky: Option<&[(String, f32, f32)]>) -> R<Parts> {
    let folder = crate::data_dir();
    let picture = |file: &str, wide: f32, tall: f32, tell: bool| -> Option<UIElement> {
        let path = folder.join(file);
        match crate::toast::picture(&path.to_string_lossy(), f64::from(wide), f64::from(tall), crate::toast::Clip::None, px) {
            Ok(p) => p.cast().ok(),
            Err(e) => {
                if tell {
                    crate::log(format!("toast scene: {e}"));
                }
                None
            }
        }
    };
    let (sky_layer, planets_layer, sea, float) = (layer()?, layer()?, layer()?, layer()?);
    let mut planets = Vec::new();
    // The biggest first, so that a small one that's near a big one in the sky (Mars passing Jupiter, say) is in front.
    let mut by_size = PLANETS;
    by_size.sort_by(|a, b| b.2.total_cmp(&a.2));
    for (name, file, wide, tall, across, down) in by_size {
        let (across, down) = match sky {
            Some(sky) => match sky.iter().find(|(n, ..)| n == name) {
                Some((_, across, down)) => (across.clamp(-0.1, 1.1), down.clamp(-0.2, 1.2)),
                // It isn't in the sky.
                None => continue,
            },
            None => (across, down),
        };
        if let Some(p) = picture(file, wide, tall, true) {
            planets_layer.Children().map_err(w)?.Append(&p).map_err(w)?;
            planets.push(Placed { picture: p, across, down, wide, tall, saturn: name == "saturn" });
        }
    }
    let oddity = picture(ODDITY.0, ODDITY.1, ODDITY.1, true);
    if let Some(o) = &oddity {
        planets_layer.Children().map_err(w)?.Append(o).map_err(w)?;
    }
    // The ball: every turn of it, one on another, in a holder that goes where it goes. Without those, the one picture.
    let mut frames: Vec<UIElement> = if kind == Kind::Over { Vec::new() } else { (0..BALL_FRAMES).filter_map(|i| picture(&format!("ptv-ball-{i:02}.png"), BALL, BALL, false)).collect() };
    if frames.len() != BALL_FRAMES {
        frames = picture(if kind == Kind::Over { STATION } else { BALL_STILL }, BALL, BALL, true).into_iter().collect();
    }
    let ball = if frames.is_empty() {
        None
    } else {
        let holder = layer()?;
        holder.SetWidth(f64::from(BALL)).map_err(w)?;
        holder.SetHeight(f64::from(BALL)).map_err(w)?;
        for frame in &frames {
            holder.Children().map_err(w)?.Append(frame).map_err(w)?;
        }
        let holder: UIElement = holder.cast().map_err(w)?;
        float.Children().map_err(w)?.Append(&holder).map_err(w)?;
        Some((holder, frames))
    };
    let e = |c: &Canvas| -> R<UIElement> { c.cast().map_err(w) };
    let stars = sky.unwrap_or_default().iter().filter_map(|(name, across, down)| star(name).map(|(color, magnitude)| Star { across: across.clamp(0.0, 1.0), down: down.clamp(0.0, 1.0), magnitude, color })).collect();
    Ok(Parts { kind, layers: vec![e(&sky_layer)?, e(&planets_layer)?, e(&float)?, e(&sea)?], sky: e(&sky_layer)?, sea: e(&sea)?, stars, planets, oddity, ball })
}

/// A scene that's going: its numbers, which the card's countdown starts and stops (`run`, `hold`), and the splash's drops.
pub(crate) struct Scene {
    kind: Kind,
    props: CompositionPropertySet,
    compositor: Compositor,
    drops: Vec<SpriteVisual>,
}

impl Scene {
    /// The card's countdown starts, over `ms_`: the sea goes from where it starts to where it ends in that time, and the
    /// ball sets off on the flight that's worked out for it.
    pub(crate) fn run(&self, ms_: i64) -> R<()> {
        let c = &self.compositor;
        let linear = c.CreateLinearEasingFunction().map_err(w)?;
        let whole = ms(ms_.max(1));
        let (from, to) = self.kind.levels();
        // A number that goes through `values`, evenly spaced, over `over`, starting `late` ms in.
        let through = |name: &str, values: &[f32], over: TimeSpan, late: i64| -> R<()> {
            let a = c.CreateScalarKeyFrameAnimation().map_err(w)?;
            let last = values.len().saturating_sub(1).max(1) as f32;
            for (j, v) in values.iter().enumerate() {
                a.InsertKeyFrameWithEasingFunction(j as f32 / last, *v, &linear).map_err(w)?;
            }
            a.SetDuration(over).map_err(w)?;
            if late > 0 {
                a.SetDelayTime(ms(late)).map_err(w)?;
            }
            self.props.StartAnimation(&HSTRING::from(name), &a).map_err(w)
        };
        through("Level", &[from, to], whole, 0)?;
        let f = flight(self.kind, ms_ as f32 / 1000.0);
        // As long as its samples go on for, which is the card's time to within one of them.
        let flown = ms(((f.across.len().saturating_sub(1)) as f32 / f.hz * 1000.0) as i64);
        through("BallX", &f.across, flown, 0)?;
        through("BallY", &f.down, flown, 0)?;
        through("Spin", &f.turned, flown, 0)?;
        // Where and when it meets the sea: the sea's struck there, as hard as they met, and drops fly if it was hard.
        if let Some((when, across, hard)) = f.met {
            let hard = (hard / 85.0).clamp(0.22, 1.25);
            let late = (when * 1000.0) as i64;
            let struck = ((across.clamp(0.0, 1.0) * COLUMNS as f32).round() as usize).min(COLUMNS);
            for (i, series) in splash(COLUMNS + 1, struck).iter().enumerate() {
                let scaled: Vec<f32> = series.iter().map(|h| h * hard).collect();
                through(&format!("W{i}"), &scaled, ms((SPLASH_S * 1000.0) as i64), late)?;
            }
            if hard > 0.5 {
                for (i, (drop, (sideways, up, _))) in self.drops.iter().zip(DROPS).enumerate() {
                    drop.SetRelativeOffsetAdjustment(Vector3 { X: across, Y: 0.0, Z: 0.0 }).map_err(w)?;
                    // Up and over, as anything thrown goes: evenly sideways, and up by a parabola that's back at the surface.
                    let flies = c.CreateVector3KeyFrameAnimation().map_err(w)?;
                    const STEPS: usize = 8;
                    for s in 0..=STEPS {
                        let t = s as f32 / STEPS as f32;
                        flies.InsertKeyFrameWithEasingFunction(t, Vector3 { X: sideways * t, Y: -4.0 * up * hard * t * (1.0 - t), Z: 0.0 }, &linear).map_err(w)?;
                    }
                    let seen = c.CreateScalarKeyFrameAnimation().map_err(w)?;
                    for (at, opacity) in [(0.0, 1.0), (0.8, 1.0), (1.0, 0.0)] {
                        seen.InsertKeyFrameWithEasingFunction(at, opacity, &linear).map_err(w)?;
                    }
                    for (property, animation) in [("Offset", flies.cast::<KeyFrameAnimation>().map_err(w)?), ("Opacity", seen.cast().map_err(w)?)] {
                        animation.SetDuration(ms(520 + 60 * i as i64)).map_err(w)?;
                        animation.SetDelayTime(ms(late.max(1))).map_err(w)?;
                        // Not to be seen until it's thrown.
                        animation.SetDelayBehavior(AnimationDelayBehavior::SetInitialValueAfterDelay).map_err(w)?;
                        drop.StartAnimation(&HSTRING::from(property), &animation).map_err(w)?;
                    }
                }
            }
        }
        Ok(())
    }

    /// The card's waiting (it's behind another, or has no time limit): the sea stays where it starts, still, and the ball's
    /// off the card, where it starts from.
    pub(crate) fn hold(&self) -> R<()> {
        let still = |name: &str, value: f32| -> R<()> {
            let _ = self.props.StopAnimation(&HSTRING::from(name));
            self.props.InsertScalar(&HSTRING::from(name), value).map_err(w)
        };
        still("Level", self.kind.levels().0)?;
        still("BallX", -0.3)?;
        still("BallY", 0.4)?;
        still("Spin", 0.0)?;
        for i in 0..=COLUMNS {
            still(&format!("W{i}"), 0.0)?;
        }
        for drop in &self.drops {
            for property in ["Offset", "Opacity"] {
                let _ = drop.StopAnimation(&HSTRING::from(property));
            }
            drop.SetOpacity(0.0).map_err(w)?;
        }
        Ok(())
    }
}

/// The splash's drops: how far each goes sideways and up, in DIPs, and its size.
const DROPS: [(f32, f32, f32); 6] = [(-26.0, 15.0, 3.0), (-13.0, 22.0, 2.5), (-3.0, 26.0, 3.5), (9.0, 20.0, 2.5), (21.0, 13.0, 3.0), (30.0, 8.0, 2.0)];

/// A brush of one color; and a round one, solid to `hard` of the way out and gone by the edge.
fn solid(c: &Compositor, color: Color) -> R<CompositionColorBrush> {
    c.CreateColorBrushWithColor(color).map_err(w)
}

fn round(c: &Compositor, color: Color, hard: f32) -> R<CompositionRadialGradientBrush> {
    let brush = c.CreateRadialGradientBrush().map_err(w)?;
    let stops = brush.ColorStops().map_err(w)?;
    for (at, a) in [(0.0, color.A), (hard, color.A), (1.0, 0)] {
        stops.Append(&c.CreateColorGradientStopWithOffsetAndColor(at, Color { A: a, ..color }).map_err(w)?).map_err(w)?;
    }
    Ok(brush)
}

/// A cross of light: two bars, `long` by `thin`, each fading to its ends, crossed on the layer's own corner.
fn cross(c: &Compositor, color: Color, long: f32, thin: f32) -> R<ContainerVisual> {
    let cross = crate::stage::container(c)?;
    for upright in [false, true] {
        let bar = crate::stage::sprite(c)?;
        let fade = c.CreateLinearGradientBrush().map_err(w)?;
        fade.SetEndPoint(if upright { Vector2 { X: 0.0, Y: 1.0 } } else { Vector2 { X: 1.0, Y: 0.0 } }).map_err(w)?;
        for (at, a) in [(0.0, 0), (0.5, 0xFF), (1.0, 0)] {
            fade.ColorStops().map_err(w)?.Append(&c.CreateColorGradientStopWithOffsetAndColor(at, Color { A: a, ..color }).map_err(w)?).map_err(w)?;
        }
        bar.SetBrush(&fade).map_err(w)?;
        bar.SetSize(if upright { Vector2 { X: thin, Y: long } } else { Vector2 { X: long, Y: thin } }).map_err(w)?;
        bar.SetOffset(if upright { Vector3 { X: -thin / 2.0, Y: -long / 2.0, Z: 0.0 } } else { Vector3 { X: -long / 2.0, Y: -thin / 2.0, Z: 0.0 } }).map_err(w)?;
        cross.Children().map_err(w)?.InsertAtTop(&bar).map_err(w)?;
    }
    Ok(cross)
}

/// A layer hung on `on`, as big as the card (`card`, its visual) and cut to its rounded corners.
fn hung(c: &Compositor, on: &UIElement, card: &Visual) -> R<ContainerVisual> {
    let layer = crate::stage::container(c)?;
    // By the card's own size: what XAML hangs a layer on has none for it to be a share of (toast.rs's `bling` found out).
    let as_big = c.CreateExpressionAnimationWithExpression(&HSTRING::from("card.Size")).map_err(w)?;
    as_big.SetReferenceParameter(&HSTRING::from("card"), card).map_err(w)?;
    layer.StartAnimation(&HSTRING::from("Size"), &as_big).map_err(w)?;
    let shape = c.CreateRoundedRectangleGeometry().map_err(w)?;
    shape.SetCornerRadius(Vector2 { X: 6.0, Y: 6.0 }).map_err(w)?;
    let fits = c.CreateExpressionAnimationWithExpression(&HSTRING::from("card.Size")).map_err(w)?;
    fits.SetReferenceParameter(&HSTRING::from("card"), card).map_err(w)?;
    shape.StartAnimation(&HSTRING::from("Size"), &fits).map_err(w)?;
    layer.SetClip(&c.CreateGeometricClipWithGeometry(&shape).map_err(w)?).map_err(w)?;
    ElementCompositionPreview::SetElementChildVisual(on, &layer).map_err(w)?;
    Ok(layer)
}

/// A number going up and down for ever: 0, `by`, 0, minus `by`, 0, every `period` ms, starting `late` ms in.
fn swaying(c: &Compositor, by: f32, period: i64, late: i64) -> R<ScalarKeyFrameAnimation> {
    let a = c.CreateScalarKeyFrameAnimation().map_err(w)?;
    // Slowing into each turn and quickening out of it, as a swell does.
    let (out, into) = (c.CreateCubicBezierEasingFunction(Vector2 { X: 0.0, Y: 0.0 }, Vector2 { X: 0.58, Y: 1.0 }).map_err(w)?, c.CreateCubicBezierEasingFunction(Vector2 { X: 0.42, Y: 0.0 }, Vector2 { X: 1.0, Y: 1.0 }).map_err(w)?);
    a.InsertKeyFrame(0.0, 0.0).map_err(w)?;
    a.InsertKeyFrameWithEasingFunction(0.25, by, &out).map_err(w)?;
    a.InsertKeyFrameWithEasingFunction(0.5, 0.0, &into).map_err(w)?;
    a.InsertKeyFrameWithEasingFunction(0.75, -by, &out).map_err(w)?;
    a.InsertKeyFrameWithEasingFunction(1.0, 0.0, &into).map_err(w)?;
    a.SetDuration(ms(period)).map_err(w)?;
    a.SetIterationBehavior(AnimationIterationBehavior::Forever).map_err(w)?;
    if late > 0 {
        a.SetDelayTime(ms(late)).map_err(w)?;
    }
    Ok(a)
}

/// How far into the eight ball's round the clock is, in seconds: by the minute's being even or odd, and its second.
fn round_now() -> f32 {
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    f32::from(t.wMinute % 2) * 60.0 + f32::from(t.wSecond) + f32::from(t.wMilliseconds) / 1000.0
}

/// Sets the scene going on the card whose visual is `card`: all of it but what waits for the countdown (`Scene::run`).
pub(crate) fn animate(parts: &Parts, card: &Visual) -> R<Scene> {
    let c = card.Compositor().map_err(w)?;
    let linear = c.CreateLinearEasingFunction().map_err(w)?;
    let (from, _) = parts.kind.levels();
    let props = c.CreatePropertySet().map_err(w)?;
    for (name, value) in [("Level", from), ("Odd", 0.0), ("BallX", -0.3), ("BallY", 0.4), ("Spin", 0.0)] {
        props.InsertScalar(&HSTRING::from(name), value).map_err(w)?;
    }
    // Each point of the sea's surface: its swell, and its share of the splash.
    for i in 0..=COLUMNS {
        props.InsertScalar(&HSTRING::from(format!("S{i}")), 0.0).map_err(w)?;
        props.InsertScalar(&HSTRING::from(format!("W{i}")), 0.0).map_err(w)?;
    }
    let expression = |text: &str| -> R<ExpressionAnimation> {
        let e = c.CreateExpressionAnimationWithExpression(&HSTRING::from(text)).map_err(w)?;
        e.SetReferenceParameter(&HSTRING::from("card"), card).map_err(w)?;
        e.SetReferenceParameter(&HSTRING::from("p"), &props).map_err(w)?;
        Ok(e)
    };

    // --- The sky: stars that blink, most of them a point, a few a cross of light. The real ones, where the daemon's said
    // which are up: each where it is, as big and as bright as it is, and its own color; the faintest first, so that the
    // brightest are in front. Or, where it hasn't (it doesn't know where the station is, or the card's made by hand), 34 of
    // the card's own, put anywhere.
    let sky = hung(&c, &parts.sky, card)?;
    let own = [0xFF_FF_FF, 0xBF_D8_FF, 0xFF_F1_B8, 0xFF_C8_C0];
    // Each: where, its color, whether it's a cross, how big, how bright at its dimmest and its brightest.
    let stars: Vec<(f32, f32, u32, bool, f32, f32, f32)> = if parts.stars.is_empty() {
        (0..34u32)
            .map(|i| {
                let side = [1.0, 1.0, 1.0, 1.5, 2.0][(dealt(i * 7 + 4) * 4.99) as usize];
                (0.02 + 0.96 * dealt(i * 7 + 1), 0.08 + 0.84 * dealt(i * 7 + 2), own[(dealt(i * 7 + 3) * 3.99) as usize], i < 4, if i < 4 { 7.0 } else { side }, 0.18 + 0.4 * dealt(i * 7 + 5), 1.0)
            })
            .collect()
    } else {
        // A real star twinkles: it doesn't go nearly out, as one of the card's own does.
        parts.stars.iter().rev().enumerate().map(|(i, s)| {
            let (crossed, side, bright) = star_look(s.magnitude);
            (s.across, s.down, STAR_COLORS[s.color as usize % STAR_COLORS.len()], crossed, side, bright * (0.45 + 0.3 * dealt(i as u32 * 7 + 5)), bright)
        }).collect()
    };
    for (i, (across, down, color, crossed, side, dim, bright)) in stars.into_iter().enumerate() {
        let i = i as u32;
        let color = rgb(color, 0xFF);
        let star: Visual = if crossed {
            cross(&c, color, side, 1.0)?.cast().map_err(w)?
        } else {
            let point = crate::stage::sprite(&c)?;
            point.SetBrush(&solid(&c, color)?).map_err(w)?;
            point.SetSize(Vector2 { X: side, Y: side }).map_err(w)?;
            point.cast().map_err(w)?
        };
        star.SetRelativeOffsetAdjustment(Vector3 { X: across, Y: down, Z: 0.0 }).map_err(w)?;
        // Dim, bright, dim: each at its own pace, and not together.
        let period = 1300 + (dealt(i * 7 + 6) * 3100.0) as i64;
        let blink = c.CreateScalarKeyFrameAnimation().map_err(w)?;
        blink.InsertKeyFrame(0.0, dim).map_err(w)?;
        blink.InsertKeyFrameWithEasingFunction(0.5, bright, &linear).map_err(w)?;
        blink.InsertKeyFrameWithEasingFunction(1.0, dim, &linear).map_err(w)?;
        blink.SetDuration(ms(period)).map_err(w)?;
        blink.SetIterationBehavior(AnimationIterationBehavior::Forever).map_err(w)?;
        blink.SetDelayTime(ms((dealt(i * 7) * period as f32) as i64)).map_err(w)?;
        star.SetOpacity(dim).map_err(w)?;
        star.StartAnimation(&HSTRING::from("Opacity"), &blink).map_err(w)?;
        sky.Children().map_err(w)?.InsertAtTop(&star).map_err(w)?;
    }

    // --- The planets, each where it is in the sky.
    for p in &parts.planets {
        ElementCompositionPreview::SetIsTranslationEnabled(&p.picture, true).map_err(w)?;
        let v = ElementCompositionPreview::GetElementVisual(&p.picture).map_err(w)?;
        let at = expression(&format!("Vector3(card.Size.X * {} - {}, card.Size.Y * {} - {}, 0)", p.across, p.wide / 2.0, p.down, p.tall / 2.0))?;
        v.StartAnimation(&HSTRING::from("Translation"), &at).map_err(w)?;
        // Saturn's ring catches the light, at its tip, now and then.
        if p.saturn {
            let glint = cross(&c, rgb(0xFF_FA_E0, 0xFF), 11.0, 1.4)?;
            glint.SetOffset(Vector3 { X: p.wide * 0.93, Y: p.tall * 0.33, Z: 0.0 }).map_err(w)?;
            let seen = c.CreateScalarKeyFrameAnimation().map_err(w)?;
            for (when, opacity) in [(0.0, 0.0), (0.30, 0.0), (0.36, 1.0), (0.50, 0.0), (1.0, 0.0)] {
                seen.InsertKeyFrameWithEasingFunction(when, opacity, &linear).map_err(w)?;
            }
            let grown = c.CreateVector3KeyFrameAnimation().map_err(w)?;
            for (when, s) in [(0.0, 0.3), (0.30, 0.3), (0.36, 1.0), (0.50, 0.3), (1.0, 0.3)] {
                grown.InsertKeyFrameWithEasingFunction(when, Vector3 { X: s, Y: s, Z: 1.0 }, &linear).map_err(w)?;
            }
            glint.SetOpacity(0.0).map_err(w)?;
            for (property, animation) in [("Opacity", seen.cast::<KeyFrameAnimation>().map_err(w)?), ("Scale", grown.cast().map_err(w)?)] {
                animation.SetDuration(ms(2600)).map_err(w)?;
                animation.SetIterationBehavior(AnimationIterationBehavior::Forever).map_err(w)?;
                glint.StartAnimation(&HSTRING::from(property), &animation).map_err(w)?;
            }
            ElementCompositionPreview::SetElementChildVisual(&p.picture, &glint).map_err(w)?;
        }
    }
    // And the eight ball, on its round by the clock: across the card in a minute, and gone for a minute.
    if let Some(oddity) = &parts.oddity {
        let now = round_now();
        // Long enough for any card: it goes on from where the clock has it.
        const GOES_ON_S: f32 = 900.0;
        let clock = c.CreateScalarKeyFrameAnimation().map_err(w)?;
        clock.InsertKeyFrame(0.0, now).map_err(w)?;
        clock.InsertKeyFrameWithEasingFunction(1.0, now + GOES_ON_S, &linear).map_err(w)?;
        clock.SetDuration(ms((GOES_ON_S * 1000.0) as i64)).map_err(w)?;
        props.InsertScalar(&HSTRING::from("Odd"), now).map_err(w)?;
        props.StartAnimation(&HSTRING::from("Odd"), &clock).map_err(w)?;
        ElementCompositionPreview::SetIsTranslationEnabled(oddity, true).map_err(w)?;
        let v = ElementCompositionPreview::GetElementVisual(oddity).map_err(w)?;
        // From just off the card's left to just off its right while it crosses; further off the right, the rest of its round.
        let side = ODDITY.1;
        let at = expression(&format!("Vector3((card.Size.X + {side}) * Mod(p.Odd, {ROUND_S}) / {CROSSING_S} - {side}, card.Size.Y * 0.30 - {}, 0)", side / 2.0))?;
        v.StartAnimation(&HSTRING::from("Translation"), &at).map_err(w)?;
    }

    // --- The sea. Its layer's top is the sea's level: all that's in it is placed from the surface down.
    let frame = hung(&c, &parts.sea, card)?;
    let sea = crate::stage::container(&c)?;
    sea.SetRelativeSizeAdjustment(Vector2 { X: 1.0, Y: 1.0 }).map_err(w)?;
    sea.StartAnimation(&HSTRING::from("Offset"), &expression("Vector3(0, card.Size.Y * (1 - p.Level), 0)")?).map_err(w)?;
    frame.Children().map_err(w)?.InsertAtTop(&sea).map_err(w)?;
    // Two waters. The surface: a band `EDGE` deep, a line of foam and bright yellow under it, that nothing shows through.
    // And the sea under it: yellow going down to amber, with no edge in it anywhere, half seen through, so that what's in
    // it (the ball, a planet it's risen over) shows, dimmed. Both measured in DIPs from each column's own top, so the foam
    // and the light follow the surface's line however it leans.
    const EDGE: f32 = 3.0;
    let fall = |deep: f32, stops: &[(f32, u32)], alpha: u8| -> R<CompositionLinearGradientBrush> {
        let brush = c.CreateLinearGradientBrush().map_err(w)?;
        brush.SetMappingMode(CompositionMappingMode::Absolute).map_err(w)?;
        brush.SetStartPoint(Vector2 { X: 0.0, Y: 0.0 }).map_err(w)?;
        brush.SetEndPoint(Vector2 { X: 0.0, Y: deep }).map_err(w)?;
        for (at, color) in stops {
            brush.ColorStops().map_err(w)?.Append(&c.CreateColorGradientStopWithOffsetAndColor(*at, rgb(*color, alpha)).map_err(w)?).map_err(w)?;
        }
        Ok(brush)
    };
    let surface = fall(EDGE, &[(0.0, 0xFF_FD_E4), (0.50, 0xFF_FD_E4), (0.56, 0xFF_EE_60), (1.0, 0xFF_E6_48)], 0xFF)?;
    let water = fall(50.0, &[(0.0, 0xFF_E6_48), (0.16, 0xFF_E0_38), (0.45, 0xFB_C8_14), (0.80, 0xEE_B0_04), (1.0, 0xE0_9E_00)], 0x80)?;
    // The swell: each point up and down, each a little after the one to its right, so it travels to the left; two of it
    // along the card.
    const SWELL_MS: i64 = 2400;
    for i in 0..=COLUMNS {
        let late = (SWELL_MS as f32 * (i as f32 * 2.0 / COLUMNS as f32).fract()) as i64;
        props.StartAnimation(&HSTRING::from(format!("S{i}")), &swaying(&c, 1.3, SWELL_MS, late)?).map_err(w)?;
    }
    // The sea under the surface first, then the surface over it. Each is a column for each stretch of the surface, moved
    // down by its left point's height and leant so that its top's at its right point's height by its right edge: the
    // surface is the line from the one to the other.
    for edge in [false, true] {
        for i in 0..COLUMNS {
            let column = crate::stage::sprite(&c)?;
            column.SetRelativeOffsetAdjustment(Vector3 { X: i as f32 / COLUMNS as f32, Y: 0.0, Z: 0.0 }).map_err(w)?;
            if edge {
                // Nothing shows through it, so each can lap over the next, and no seam shows however its sides are smoothed.
                column.SetBrush(&surface).map_err(w)?;
                column.SetRelativeSizeAdjustment(Vector2 { X: 1.0 / COLUMNS as f32, Y: 0.0 }).map_err(w)?;
                column.SetSize(Vector2 { X: 1.5, Y: EDGE }).map_err(w)?;
                column.SetBorderMode(CompositionBorderMode::Soft).map_err(w)?;
            } else {
                // Half seen through: where two lapped, there'd be a darker line. So each is exactly its share of the card
                // wide, with hard sides, which fall on the same pixels as its neighbors' do; taller than the card by more
                // than any wave is deep; and its top, which is as hard, is a little way down, under the surface's band.
                column.SetBrush(&water).map_err(w)?;
                column.SetRelativeSizeAdjustment(Vector2 { X: 1.0 / COLUMNS as f32, Y: 1.0 }).map_err(w)?;
                column.SetSize(Vector2 { X: 0.0, Y: 30.0 }).map_err(w)?;
                column.SetOffset(Vector3 { X: 0.0, Y: EDGE - 1.0, Z: 0.0 }).map_err(w)?;
                column.SetBorderMode(CompositionBorderMode::Hard).map_err(w)?;
            }
            let (a, b) = (i, i + 1);
            let leant = expression(&format!(
                "Matrix4x4(1, ((p.S{b} + p.W{b}) - (p.S{a} + p.W{a})) * {COLUMNS} / Max(card.Size.X, 1), 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, p.S{a} + p.W{a}, 0, 1)"
            ))?;
            column.StartAnimation(&HSTRING::from("TransformMatrix"), &leant).map_err(w)?;
            sea.Children().map_err(w)?.InsertAtTop(&column).map_err(w)?;
        }
    }
    // Bubbles, coming up through it and gone at the top.
    let bubble = round(&c, rgb(0xFF_FD_E4, 0xB0), 0.55)?;
    for i in 0..7u32 {
        let b = crate::stage::sprite(&c)?;
        let side = 2.0 + 2.0 * dealt(900 + i);
        b.SetBrush(&bubble).map_err(w)?;
        b.SetSize(Vector2 { X: side, Y: side }).map_err(w)?;
        b.SetRelativeOffsetAdjustment(Vector3 { X: 0.05 + 0.9 * dealt(910 + i), Y: 0.0, Z: 0.0 }).map_err(w)?;
        let period = 2100 + (dealt(920 + i) * 2200.0) as i64;
        let up = c.CreateScalarKeyFrameAnimation().map_err(w)?;
        up.InsertKeyFrame(0.0, 40.0).map_err(w)?;
        up.InsertKeyFrameWithEasingFunction(1.0, 4.0, &linear).map_err(w)?;
        let seen = c.CreateScalarKeyFrameAnimation().map_err(w)?;
        for (when, opacity) in [(0.0, 0.0), (0.2, 0.9), (0.85, 0.9), (1.0, 0.0)] {
            seen.InsertKeyFrameWithEasingFunction(when, opacity, &linear).map_err(w)?;
        }
        b.SetOpacity(0.0).map_err(w)?;
        for (property, animation) in [("Offset.Y", up.cast::<KeyFrameAnimation>().map_err(w)?), ("Opacity", seen.cast().map_err(w)?)] {
            animation.SetDuration(ms(period)).map_err(w)?;
            animation.SetIterationBehavior(AnimationIterationBehavior::Forever).map_err(w)?;
            animation.SetDelayTime(ms((dealt(930 + i) * period as f32) as i64)).map_err(w)?;
            b.StartAnimation(&HSTRING::from(property), &animation).map_err(w)?;
        }
        sea.Children().map_err(w)?.InsertAtTop(&b).map_err(w)?;
    }
    // The splash's drops, not to be seen until the ball meets the sea hard enough to throw them (`Scene::run`).
    let drop_brush = round(&c, rgb(0xFF_EE_60, 0xFF), 0.7)?;
    let mut drops = Vec::new();
    for (.., side) in DROPS {
        let d = crate::stage::sprite(&c)?;
        d.SetBrush(&drop_brush).map_err(w)?;
        d.SetSize(Vector2 { X: side, Y: side }).map_err(w)?;
        d.SetOpacity(0.0).map_err(w)?;
        sea.Children().map_err(w)?.InsertAtTop(&d).map_err(w)?;
        drops.push(d);
    }

    // --- The ball: where its flight has it, and whichever of its pictures its turning's come to.
    if let Some((holder, frames)) = &parts.ball {
        ElementCompositionPreview::SetIsTranslationEnabled(holder, true).map_err(w)?;
        let holder_v = ElementCompositionPreview::GetElementVisual(holder).map_err(w)?;
        let at = expression(&format!("Vector3(card.Size.X * p.BallX - {half}, card.Size.Y * p.BallY - {half}, 0)", half = BALL / 2.0))?;
        holder_v.StartAnimation(&HSTRING::from("Translation"), &at).map_err(w)?;
        if frames.len() > 1 {
            let n = frames.len();
            for (i, frame) in frames.iter().enumerate() {
                let v = ElementCompositionPreview::GetElementVisual(frame).map_err(w)?;
                let shown = expression(&format!("Mod(Floor(p.Spin * {n}), {n}) == {i} ? 1 : 0"))?;
                v.StartAnimation(&HSTRING::from("Opacity"), &shown).map_err(w)?;
            }
        }
    }
    let scene = Scene { kind: parts.kind, props, compositor: c, drops };
    scene.hold()?;
    Ok(scene)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_splash_starts_where_it_is_struck_spreads_and_comes_to_rest() {
        let k = 28;
        let s = splash(COLUMNS + 1, k);
        assert_eq!(s.len(), COLUMNS + 1);
        let frames = s[0].len();
        assert_eq!(frames, (SPLASH_S * SPLASH_HZ as f32) as usize + 1);
        assert!(s.iter().all(|series| series.len() == frames));
        // Still water as it's struck, and still again at the end.
        assert!(s.iter().all(|series| series[0] == 0.0 && series[frames - 1].abs() < 1e-3));
        // Pushed down where it's struck first, and deepest there.
        let deepest = |f: usize| (0..=COLUMNS).max_by(|a, b| s[*a][f].total_cmp(&s[*b][f])).unwrap();
        assert_eq!(deepest(1), k);
        assert!(s[k][1] > 0.3, "{}", s[k][1]);
        // It gets to the far end later than to the next point, and nowhere does it get out of hand.
        let reaches = |i: usize| s[i].iter().position(|h| h.abs() > 0.05).unwrap_or(frames);
        assert!(reaches(k - 1) < reaches(4) && reaches(4) < frames, "{} then {}", reaches(k - 1), reaches(4));
        let most = s.iter().flatten().fold(0.0f32, |m, h| m.max(h.abs()));
        assert!((2.0..12.0).contains(&most), "{most}");
        // The same every time.
        assert_eq!(s, splash(COLUMNS + 1, k));
    }

    /// Where the sea's surface is, as a share of the card's height down it, `t` seconds into a card of `total`.
    fn surface(kind: Kind, t: f32, total: f32) -> f32 {
        let (from, to) = kind.levels();
        1.0 - (from + (to - from) * (t / total))
    }

    #[test]
    fn left_to_itself_the_ball_crosses_the_card_in_the_cards_time_and_a_rising_sea_picks_it_up_and_slows_it() {
        let total = 8.0;
        let f = flight(Kind::Fill, total);
        let at = |t: f32| ((t * f.hz).round() as usize).min(f.across.len() - 1);
        // It comes from off the card's left, level, at the pace that would have it off the right as the card goes.
        assert!(f.across[0] < 0.0 && (f.down[0] - f.down[at(1.0)]).abs() < 1e-4, "it starts off the left, and floats level");
        let pace = (f.across[at(1.0)] - f.across[0]) / 1.0;
        assert!((pace * total - 1.12).abs() < 0.02, "{pace}");
        // The sea meets it: gently, part of the way across, a while in.
        let (when, across, hard) = f.met.expect("the sea rises to it");
        assert!((1.5..4.0).contains(&when) && (0.15..0.5).contains(&across) && hard < 12.0, "{when} s, {across}, {hard}");
        // From then it rides the surface, a little under two thirds of it out of the water, carried on at under half the pace.
        let floats = BALL * (0.5 - FLOATS) / TALL;
        for t in [5.0, 6.0, 7.0] {
            let rides = surface(Kind::Fill, t, total) - f.down[at(t)];
            assert!((rides - floats).abs() < 0.06, "at {t} s it's {rides} above the surface, for {floats}");
        }
        let carried = f.across[at(7.0)] - f.across[at(6.0)];
        assert!(carried > 0.0 && carried < pace * 0.6, "{carried} a second afloat, {pace} in space");
        // And it's carried out of the top of the card as the sea fills it: nothing stops it there.
        assert!(*f.down.last().unwrap() < 0.1, "{}", f.down.last().unwrap());
        // Turning all the while, and never backwards.
        assert!(f.turned.windows(2).all(|w| w[1] >= w[0]) && *f.turned.last().unwrap() > 1.5);
        // The same every time.
        assert_eq!((f.across.clone(), f.down.clone()), { let g = flight(Kind::Fill, total); (g.across, g.down) });
    }

    /// However long the settings keep PTV's cards up (`ptv_went_ms`, `ptv_flushed_ms`: 7 and 50 s unless they say), the ball's
    /// flight lasts the card's time, to within one of its samples (the sea's `Level` runs over the whole of it by itself).
    #[test]
    fn the_flight_lasts_as_long_as_the_card_does() {
        for kind in [Kind::Fill, Kind::Drain, Kind::Over] {
            for total in [1.0, 4.0, 7.0, 25.0, 50.0, 120.0, 300.0] {
                let f = flight(kind, total);
                let flown = (f.across.len() - 1) as f32 / f.hz;
                assert!((flown - total).abs() <= 1.0 / f.hz + 1e-3, "{kind:?} over {total} s flies {flown} s");
            }
        }
    }

    #[test]
    fn over_a_draining_sea_the_ball_has_weight_until_it_is_aground_and_then_bounces_off_the_floor_and_floats_on() {
        let total = 8.0;
        let f = flight(Kind::Drain, total);
        let at = |t: f32| ((t * f.hz).round() as usize).min(f.across.len() - 1);
        // It starts above the card, and drops onto the sea, hard, within a second.
        assert!(f.down[0] < -0.2, "{}", f.down[0]);
        let (when, _, hard) = f.met.expect("it lands");
        assert!(when < 1.0 && hard > 40.0, "{when} s, {hard}");
        // It rides the sea down.
        let floats = BALL * (0.5 - FLOATS) / TALL;
        for t in [2.0, 4.0, 6.0] {
            let rides = surface(Kind::Drain, t, total) - f.down[at(t)];
            assert!((rides - floats).abs() < 0.06, "at {t} s it's {rides} above the surface, for {floats}");
        }
        // It never goes through the floor, and it gets to it: before the sea's all gone, as there's too little to float it.
        let floor = 1.0 - BALL / 2.0 / TALL;
        assert!(f.down.iter().all(|d| *d <= floor + 1e-3));
        let aground = f.down.iter().position(|d| *d >= floor - 1e-3).expect("it reaches the floor") as f32 / f.hz;
        assert!((5.5..7.8).contains(&aground), "{aground}");
        // And then it's off the floor, with no weight to bring it back, going on at its own pace.
        let end = f.down.len() - 1;
        assert!(f.down[end] < floor - 0.1, "{} at the end, off a floor at {floor}", f.down[end]);
        assert!(f.down[end] < f.down[end - 3], "still rising as the card goes");
        let (own, carried) = ((f.across[end] - f.across[end - 4]) * f.hz / 4.0, (f.across[at(4.0)] - f.across[at(3.0)]));
        assert!(own > carried * 1.6, "{own} freed, {carried} afloat");
    }

    #[test]
    fn the_station_comes_up_on_one_side_of_the_card_and_goes_down_on_the_other_with_no_sea_to_meet() {
        let f = flight(Kind::Over, 50.0);
        let last = f.across.len() - 1;
        assert!(f.met.is_none() && f.across[0] < 0.0 && f.across[last] > 1.0 && f.across.windows(2).all(|w| w[1] > w[0]));
        // Highest half way over, and never out of the top of the card.
        let highest = (0..=last).min_by(|a, b| f.down[*a].total_cmp(&f.down[*b])).unwrap();
        assert!(highest.abs_diff(last / 2) <= 1 && (0.1..0.3).contains(&f.down[highest]), "{highest} of {last}, {}", f.down[highest]);
        assert!(f.down[0] > 0.85 && f.down[last] > 0.85);
    }

    #[test]
    fn a_card_that_stays_long_has_no_more_of_the_flight_handed_over_and_a_short_one_no_less() {
        for (total, kind) in [(1.3, Kind::Fill), (7.0, Kind::Drain), (60.0, Kind::Fill), (600.0, Kind::Drain), (0.0, Kind::Fill), (50.0, Kind::Over)] {
            let f = flight(kind, total);
            assert!((2..=402).contains(&f.across.len()), "{total} s: {}", f.across.len());
            assert!(f.across.len() == f.down.len() && f.down.len() == f.turned.len());
            assert!(f.across.iter().chain(&f.down).chain(&f.turned).all(|v| v.is_finite()));
        }
    }

    #[test]
    fn what_is_dealt_is_the_same_every_time_and_a_card_knows_its_kind_and_its_pictures() {
        let once: Vec<f32> = (0..300).map(dealt).collect();
        assert_eq!(once, (0..300).map(dealt).collect::<Vec<_>>());
        assert!(once.iter().all(|v| (0.0..=1.0).contains(v)));
        let (low, high) = (once.iter().filter(|v| **v < 0.5).count(), once.iter().filter(|v| **v >= 0.5).count());
        assert!(low > 100 && high > 100, "{low} low, {high} high");
        assert_eq!((Kind::of("ptv-fill"), Kind::of("ptv-drain"), Kind::of("ptv-over"), Kind::of("pimped")), (Some(Kind::Fill), Some(Kind::Drain), Some(Kind::Over), None));
        assert!(Kind::Fill.levels().0 < Kind::Fill.levels().1 && Kind::Drain.levels().0 > Kind::Drain.levels().1);
        // Every picture the scene shows is one the daemon's told to put there.
        for file in PLANETS.iter().map(|p| p.1.to_string()).chain([ODDITY.0.to_string(), BALL_STILL.to_string(), STATION.to_string()]).chain((0..BALL_FRAMES).map(|i| format!("ptv-ball-{i:02}.png"))) {
            assert!(ART.contains(&file.as_str()), "{file}");
        }
        assert_eq!(ART.len(), PLANETS.len() + 3 + BALL_FRAMES);
    }

    #[test]
    fn a_star_is_known_by_its_name_and_drawn_as_bright_as_it_is() {
        assert_eq!(star("*1-1.5"), Some((1, -1.5)));
        assert_eq!(star("*4+0.5"), Some((4, 0.5)));
        assert_eq!(star("*0+3.0"), Some((0, 3.0)));
        // A planet isn't one, nor a color there isn't, nor a magnitude that isn't a number.
        assert_eq!((star("saturn"), star("*"), star("*5+1.0"), star("*1"), star("*1bright"), star("*1NaN"), star("")), (None, None, None, None, None, None, None));
        // No planet's called as a star is.
        assert!(PLANETS.iter().all(|p| star(p.0).is_none()));
        // The brighter, the bigger: and only the faintest are less than fully bright, none so that it's lost.
        let looks: Vec<(bool, f32, f32)> = [-1.46, 0.03, 0.5, 0.98, 1.7, 2.2, 2.6, 3.0].map(star_look).to_vec();
        assert!(looks[0].0 && looks[1].0 && looks[2].0 && looks[3..].iter().all(|l| !l.0), "a cross for the few brightest");
        assert!(looks[0].1 > looks[1].1, "and Sirius's is the biggest");
        assert!(looks[3..].windows(2).all(|two| two[0].1 >= two[1].1 && two[0].2 >= two[1].2));
        assert!(looks.iter().all(|l| (0.55..=1.0).contains(&l.2)) && looks[7].2 < 0.7 && looks[5].2 == 1.0);
    }
}
