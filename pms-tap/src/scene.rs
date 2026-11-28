//! PTV's own notification cards (toast.rs, `style=ptv-fill` and `style=ptv-drain`): the card is a window on space, black, with
//! stars that blink and a few planets drifting by (Saturn, whose ring glints; one that's an eight ball), and it's a tank. When
//! somebody's gone, it fills: a yellow sea rises from its floor to its top over exactly as long as the card stays, which is
//! the card's countdown. When the tank's been flushed, it starts full and drains to nothing, as exactly. A red and white beach
//! ball is thrown in from the right, lands with a splash that spreads along the sea and dies away, and rides the sea up or down.
//!
//! None of it is drawn from here as it goes: it's all the compositor's, set going once as the card's made (keyframes and
//! expressions), so Explorer's UI thread does nothing for it afterwards. The sea is a row of columns, each riding two motions:
//! a swell that travels along the row, and the splash, which is worked out here beforehand (`splash`: the wave equation along
//! the row, struck where the ball lands) and handed over as each column's keyframes. Its level is one number, `Level`, that
//! the rest hang from by expressions. The planets and the ball are pictures (pms-art's space.rs draws them; the daemon puts
//! them in PimpMyShell's data folder), shown by XAML, which frees what it shows; everything else is sprites from stage.rs's
//! pool, given back when the card's taken apart. Nothing's left to chance: every card of a kind is the same card.
//!
//!   outer (toast.rs)
//!     sky      Canvas: the stars, a layer hung on it
//!     planets  Canvas: the pictures, each where an expression has it
//!     sea      Canvas: the sea's columns, its bubbles and the splash's drops, a layer hung on it
//!     float    Canvas: the ball
//!     ...the card's own insides, over all of it

use pms_xaml::{Border, Canvas, ElementCompositionPreview, UIElement};
use windows::Foundation::TimeSpan;
use windows::UI::Color;
use windows::UI::Composition::*;
use windows_core::{HSTRING, Interface};
use windows_numerics::{Vector2, Vector3};

use crate::commands::R;

/// The pictures, by their files' names in PimpMyShell's data folder: the daemon puts them there (its tray.rs has the same
/// names), from what pms-art's space.rs drew.
pub const ART: [&str; 5] = ["ptv-saturn.png", "ptv-eight.png", "ptv-rock.png", "ptv-ice.png", "ptv-ball.png"];

/// Which way the sea goes.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Kind {
    /// Somebody went: it fills.
    Fill,
    /// The tank's been flushed: it drains.
    Drain,
}

impl Kind {
    /// The kind a card's `style=` asks for, if it's one of these.
    pub(crate) fn of(style: &str) -> Option<Kind> {
        match style {
            "ptv-fill" => Some(Kind::Fill),
            "ptv-drain" => Some(Kind::Drain),
            _ => None,
        }
    }

    /// How full it is as the card comes and as it goes, 0 to 1.
    fn levels(self) -> (f32, f32) {
        match self {
            Kind::Fill => (0.10, 1.0),
            Kind::Drain => (0.92, 0.0),
        }
    }
}

/// Space, behind it all; and the card's rim.
pub(crate) const SPACE: Color = Color { A: 0xF4, R: 0x04, G: 0x05, B: 0x10 };
pub(crate) const SPACE_HOVER: Color = Color { A: 0xF8, R: 0x0A, G: 0x0C, B: 0x20 };
pub(crate) const RIM: Color = Color { A: 0xD0, R: 0x3A, G: 0x4C, B: 0x96 };

/// How many columns the sea's in.
const COLUMNS: usize = 36;
/// When the ball lands, in seconds after the card comes, and where, across the card (0 to 1).
const LANDS_AT: f32 = 0.95;
const LANDS: f32 = 0.80;
/// The ball's side, and each planet: its picture (which of `ART`), its size, where its middle is across the card and down it
/// as the card comes, and how far across it drifts to the left in `DRIFT_S`.
const BALL: f32 = 20.0;
const PLANETS: [(usize, f32, f32, f32, f32, f32); 4] = [(0, 40.0, 24.0, 0.70, 0.46, 0.10), (1, 15.0, 15.0, 0.45, 0.30, 0.17), (2, 10.0, 10.0, 0.91, 0.74, 0.07), (3, 14.0, 14.0, 0.25, 0.64, 0.13)];
const DRIFT_S: i64 = 40;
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

/// How the sea moves when the ball lands on column `k` of `n`: each column's height above where it lay, in DIPs (down is
/// more), `SPLASH_HZ` times a second for `SPLASH_S` seconds, the first when it lands. The wave equation along the row, with
/// the row's ends as walls, struck downwards where the ball lands, losing a little all the time, and brought to rest by the
/// end, so that what follows it starts from still water.
pub(crate) fn splash(n: usize, k: usize) -> Vec<Vec<f32>> {
    // Columns a second the waves travel, how fast they die, and how hard it's struck (DIPs a second, at the middle of it).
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

/// What XAML shows of a scene, made with the card: the four layers, bottom first, and what's in them that'll be set going.
pub(crate) struct Parts {
    pub(crate) kind: Kind,
    /// The layers, for the card to put under its own insides, in this order.
    pub(crate) layers: Vec<UIElement>,
    sky: UIElement,
    sea: UIElement,
    /// Each planet's picture, and which of `PLANETS` it is.
    planets: Vec<(UIElement, usize)>,
    /// The ball's holder, which goes where the ball goes and rocks; and the ball in it, which spins.
    ball: Option<(UIElement, UIElement)>,
}

fn layer() -> R<Canvas> {
    let c = crate::stage::canvas()?;
    c.SetIsHitTestVisible(false).map_err(w)?;
    Ok(c)
}

/// The scene's elements, for a display of `px` pixels a DIP. A picture that isn't there (the daemon hasn't put it there) is
/// left out, and the rest goes on.
pub(crate) fn parts(kind: Kind, px: f64) -> R<Parts> {
    let folder = crate::data_dir();
    let picture = |which: usize, wide: f32, tall: f32| -> Option<Border> {
        let path = folder.join(ART[which]);
        match crate::toast::picture(&path.to_string_lossy(), f64::from(wide), f64::from(tall), crate::toast::Clip::None, px) {
            Ok(p) => Some(p),
            Err(e) => {
                crate::log(format!("toast scene: {e}"));
                None
            }
        }
    };
    let (sky, planets_layer, sea, float) = (layer()?, layer()?, layer()?, layer()?);
    let mut planets = Vec::new();
    for (i, (which, wide, tall, ..)) in PLANETS.iter().enumerate() {
        if let Some(p) = picture(*which, *wide, *tall) {
            let e: UIElement = p.cast().map_err(w)?;
            planets_layer.Children().map_err(w)?.Append(&e).map_err(w)?;
            planets.push((e, i));
        }
    }
    let ball = match picture(4, BALL, BALL) {
        Some(p) => {
            let holder = layer()?;
            holder.SetWidth(f64::from(BALL)).map_err(w)?;
            holder.SetHeight(f64::from(BALL)).map_err(w)?;
            let (holder_e, ball_e): (UIElement, UIElement) = (holder.cast().map_err(w)?, p.cast().map_err(w)?);
            holder.Children().map_err(w)?.Append(&ball_e).map_err(w)?;
            float.Children().map_err(w)?.Append(&holder_e).map_err(w)?;
            Some((holder_e, ball_e))
        }
        None => None,
    };
    let e = |c: &Canvas| -> R<UIElement> { c.cast().map_err(w) };
    Ok(Parts { kind, layers: vec![e(&sky)?, e(&planets_layer)?, e(&sea)?, e(&float)?], sky: e(&sky)?, sea: e(&sea)?, planets, ball })
}

/// A scene that's going: its numbers, which the card's countdown starts and stops (`run`, `hold`).
pub(crate) struct Scene {
    kind: Kind,
    props: CompositionPropertySet,
    compositor: Compositor,
}

impl Scene {
    /// The sea goes from where it starts to where it ends over `ms_`: as the card's countdown does.
    pub(crate) fn run(&self, ms_: i64) -> R<()> {
        let (from, to) = self.kind.levels();
        let level = self.compositor.CreateScalarKeyFrameAnimation().map_err(w)?;
        level.InsertKeyFrame(0.0, from).map_err(w)?;
        level.InsertKeyFrameWithEasingFunction(1.0, to, &self.compositor.CreateLinearEasingFunction().map_err(w)?).map_err(w)?;
        level.SetDuration(ms(ms_.max(1))).map_err(w)?;
        self.props.StartAnimation(&HSTRING::from("Level"), &level).map_err(w)
    }

    /// The sea stays where it starts: the card's waiting (it's behind another, or has no time limit).
    pub(crate) fn hold(&self) -> R<()> {
        let _ = self.props.StopAnimation(&HSTRING::from("Level"));
        self.props.InsertScalar(&HSTRING::from("Level"), self.kind.levels().0).map_err(w)
    }
}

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

/// Sets the scene going on the card whose visual is `card`.
pub(crate) fn animate(parts: &Parts, card: &Visual) -> R<Scene> {
    let c = card.Compositor().map_err(w)?;
    let linear = c.CreateLinearEasingFunction().map_err(w)?;
    let (from, _) = parts.kind.levels();
    let props = c.CreatePropertySet().map_err(w)?;
    for (name, value) in [("Level", from), ("Time", 0.0), ("BallX", 1.12), ("BallDrop", -10.0), ("BallBob", 0.0)] {
        props.InsertScalar(&HSTRING::from(name), value).map_err(w)?;
    }
    let expression = |text: &str| -> R<ExpressionAnimation> {
        let e = c.CreateExpressionAnimationWithExpression(&HSTRING::from(text)).map_err(w)?;
        e.SetReferenceParameter(&HSTRING::from("card"), card).map_err(w)?;
        e.SetReferenceParameter(&HSTRING::from("p"), &props).map_err(w)?;
        Ok(e)
    };

    // --- The sky: stars that blink, most of them a point, a few a cross of light.
    let sky = hung(&c, &parts.sky, card)?;
    let colors = [rgb(0xFF_FF_FF, 0xFF), rgb(0xBF_D8_FF, 0xFF), rgb(0xFF_F1_B8, 0xFF), rgb(0xFF_C8_C0, 0xFF)];
    for i in 0..34u32 {
        let color = colors[(dealt(i * 7 + 3) * 3.99) as usize];
        let side = [1.0, 1.0, 1.0, 1.5, 2.0][(dealt(i * 7 + 4) * 4.99) as usize];
        let big = i < 4;
        let star: Visual = if big {
            // Two bars crossed, each fading to its ends.
            let cross = crate::stage::container(&c)?;
            for upright in [false, true] {
                let bar = crate::stage::sprite(&c)?;
                let fade = c.CreateLinearGradientBrush().map_err(w)?;
                fade.SetEndPoint(if upright { Vector2 { X: 0.0, Y: 1.0 } } else { Vector2 { X: 1.0, Y: 0.0 } }).map_err(w)?;
                for (at, a) in [(0.0, 0), (0.5, 0xFF), (1.0, 0)] {
                    fade.ColorStops().map_err(w)?.Append(&c.CreateColorGradientStopWithOffsetAndColor(at, Color { A: a, ..color }).map_err(w)?).map_err(w)?;
                }
                bar.SetBrush(&fade).map_err(w)?;
                let (long, thin) = (7.0, 1.0);
                bar.SetSize(if upright { Vector2 { X: thin, Y: long } } else { Vector2 { X: long, Y: thin } }).map_err(w)?;
                bar.SetOffset(if upright { Vector3 { X: -thin / 2.0, Y: -long / 2.0, Z: 0.0 } } else { Vector3 { X: -long / 2.0, Y: -thin / 2.0, Z: 0.0 } }).map_err(w)?;
                cross.Children().map_err(w)?.InsertAtTop(&bar).map_err(w)?;
            }
            cross.cast().map_err(w)?
        } else {
            let point = crate::stage::sprite(&c)?;
            point.SetBrush(&solid(&c, color)?).map_err(w)?;
            point.SetSize(Vector2 { X: side, Y: side }).map_err(w)?;
            point.cast().map_err(w)?
        };
        star.SetRelativeOffsetAdjustment(Vector3 { X: 0.02 + 0.96 * dealt(i * 7 + 1), Y: 0.08 + 0.84 * dealt(i * 7 + 2), Z: 0.0 }).map_err(w)?;
        // Dim, bright, dim: each at its own pace, and not together.
        let (dim, period) = (0.18 + 0.4 * dealt(i * 7 + 5), 1300 + (dealt(i * 7 + 6) * 3100.0) as i64);
        let blink = c.CreateScalarKeyFrameAnimation().map_err(w)?;
        blink.InsertKeyFrame(0.0, dim).map_err(w)?;
        blink.InsertKeyFrameWithEasingFunction(0.5, 1.0, &linear).map_err(w)?;
        blink.InsertKeyFrameWithEasingFunction(1.0, dim, &linear).map_err(w)?;
        blink.SetDuration(ms(period)).map_err(w)?;
        blink.SetIterationBehavior(AnimationIterationBehavior::Forever).map_err(w)?;
        blink.SetDelayTime(ms((dealt(i * 7) * period as f32) as i64)).map_err(w)?;
        star.SetOpacity(dim).map_err(w)?;
        star.StartAnimation(&HSTRING::from("Opacity"), &blink).map_err(w)?;
        sky.Children().map_err(w)?.InsertAtTop(&star).map_err(w)?;
    }

    // --- The planets: each where it starts, drifting to the left as `Time` goes from 0 to 1.
    let time = c.CreateScalarKeyFrameAnimation().map_err(w)?;
    time.InsertKeyFrame(0.0, 0.0).map_err(w)?;
    time.InsertKeyFrameWithEasingFunction(1.0, 1.0, &linear).map_err(w)?;
    time.SetDuration(ms(DRIFT_S * 1000)).map_err(w)?;
    props.StartAnimation(&HSTRING::from("Time"), &time).map_err(w)?;
    for (planet, i) in &parts.planets {
        let (which, wide, tall, across, down, drifts) = PLANETS[*i];
        ElementCompositionPreview::SetIsTranslationEnabled(planet, true).map_err(w)?;
        let v = ElementCompositionPreview::GetElementVisual(planet).map_err(w)?;
        let at = expression(&format!("Vector3(card.Size.X * ({across} - {drifts} * p.Time) - {}, card.Size.Y * {down} - {}, 0)", wide / 2.0, tall / 2.0))?;
        v.StartAnimation(&HSTRING::from("Translation"), &at).map_err(w)?;
        // Saturn's ring catches the light, at its tip, now and then.
        if which == 0 {
            let glint = crate::stage::container(&c)?;
            glint.SetOffset(Vector3 { X: wide * 0.93, Y: tall * 0.33, Z: 0.0 }).map_err(w)?;
            for upright in [false, true] {
                let bar = crate::stage::sprite(&c)?;
                let fade = c.CreateLinearGradientBrush().map_err(w)?;
                fade.SetEndPoint(if upright { Vector2 { X: 0.0, Y: 1.0 } } else { Vector2 { X: 1.0, Y: 0.0 } }).map_err(w)?;
                for (at, a) in [(0.0, 0), (0.5, 0xFF), (1.0, 0)] {
                    fade.ColorStops().map_err(w)?.Append(&c.CreateColorGradientStopWithOffsetAndColor(at, rgb(0xFF_FA_E0, a)).map_err(w)?).map_err(w)?;
                }
                bar.SetBrush(&fade).map_err(w)?;
                let (long, thin) = (11.0, 1.4);
                bar.SetSize(if upright { Vector2 { X: thin, Y: long } } else { Vector2 { X: long, Y: thin } }).map_err(w)?;
                bar.SetOffset(if upright { Vector3 { X: -thin / 2.0, Y: -long / 2.0, Z: 0.0 } } else { Vector3 { X: -long / 2.0, Y: -thin / 2.0, Z: 0.0 } }).map_err(w)?;
                glint.Children().map_err(w)?.InsertAtTop(&bar).map_err(w)?;
            }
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
            ElementCompositionPreview::SetElementChildVisual(planet, &glint).map_err(w)?;
        }
    }

    // --- The sea. Its layer's top is the sea's level: all that's in it is placed from the surface down.
    let frame = hung(&c, &parts.sea, card)?;
    let sea = crate::stage::container(&c)?;
    sea.SetRelativeSizeAdjustment(Vector2 { X: 1.0, Y: 1.0 }).map_err(w)?;
    sea.StartAnimation(&HSTRING::from("Offset"), &expression("Vector3(0, card.Size.Y * (1 - p.Level), 0)")?).map_err(w)?;
    frame.Children().map_err(w)?.InsertAtTop(&sea).map_err(w)?;
    // In bands, as a game of the day would have drawn it: a line of foam, and four yellows going down to amber, each with a
    // hard edge. Measured in DIPs from each column's top, so that the foam's the same line whatever the level.
    let water = c.CreateLinearGradientBrush().map_err(w)?;
    water.SetMappingMode(CompositionMappingMode::Absolute).map_err(w)?;
    water.SetStartPoint(Vector2 { X: 0.0, Y: 0.0 }).map_err(w)?;
    water.SetEndPoint(Vector2 { X: 0.0, Y: 44.0 }).map_err(w)?;
    for (at, color) in [(0.0, 0xFF_FC_E0), (0.034, 0xFF_FC_E0), (0.035, 0xFF_EC_55), (0.16, 0xFF_EC_55), (0.161, 0xFF_D4_22), (0.42, 0xFF_D4_22), (0.421, 0xF7_BE_0C), (0.72, 0xF7_BE_0C), (0.721, 0xE6_A6_00), (1.0, 0xDA_98_00)] {
        water.ColorStops().map_err(w)?.Append(&c.CreateColorGradientStopWithOffsetAndColor(at, rgb(color, 0xEE)).map_err(w)?).map_err(w)?;
    }
    let struck = (LANDS * COLUMNS as f32) as usize;
    let waves = splash(COLUMNS, struck.min(COLUMNS - 1));
    const SWELL_MS: i64 = 2400;
    for (i, series) in waves.iter().enumerate() {
        // The column's place, riding the swell, which is two wavelengths along the row and travels to the left.
        let column = crate::stage::container(&c)?;
        column.SetRelativeOffsetAdjustment(Vector3 { X: i as f32 / COLUMNS as f32, Y: 0.0, Z: 0.0 }).map_err(w)?;
        column.SetRelativeSizeAdjustment(Vector2 { X: 1.0 / COLUMNS as f32, Y: 1.0 }).map_err(w)?;
        // A DIP over its neighbor, so that no seam shows between them.
        column.SetSize(Vector2 { X: 1.0, Y: 0.0 }).map_err(w)?;
        let late = (SWELL_MS as f32 * (i as f32 * 2.0 / COLUMNS as f32).fract()) as i64;
        column.StartAnimation(&HSTRING::from("Offset.Y"), &swaying(&c, 1.3, SWELL_MS, late)?).map_err(w)?;
        // And the water in it, riding the splash: taller than the card by more than any wave is deep.
        let column_of_water = crate::stage::sprite(&c)?;
        column_of_water.SetBrush(&water).map_err(w)?;
        column_of_water.SetRelativeSizeAdjustment(Vector2 { X: 1.0, Y: 1.0 }).map_err(w)?;
        column_of_water.SetSize(Vector2 { X: 0.0, Y: 28.0 }).map_err(w)?;
        let rides = c.CreateScalarKeyFrameAnimation().map_err(w)?;
        for (j, height) in series.iter().enumerate() {
            rides.InsertKeyFrameWithEasingFunction(j as f32 / (series.len() - 1) as f32, *height, &linear).map_err(w)?;
        }
        rides.SetDuration(ms((SPLASH_S * 1000.0) as i64)).map_err(w)?;
        rides.SetDelayTime(ms((LANDS_AT * 1000.0) as i64)).map_err(w)?;
        column_of_water.StartAnimation(&HSTRING::from("Offset.Y"), &rides).map_err(w)?;
        column.Children().map_err(w)?.InsertAtTop(&column_of_water).map_err(w)?;
        sea.Children().map_err(w)?.InsertAtTop(&column).map_err(w)?;
    }
    // Bubbles, coming up through it and gone at the top.
    let bubble = round(&c, rgb(0xFF_FB_D8, 0xB0), 0.55)?;
    for i in 0..7u32 {
        let b = crate::stage::sprite(&c)?;
        let side = 2.0 + 2.0 * dealt(900 + i);
        b.SetBrush(&bubble).map_err(w)?;
        b.SetSize(Vector2 { X: side, Y: side }).map_err(w)?;
        b.SetRelativeOffsetAdjustment(Vector3 { X: 0.05 + 0.9 * dealt(910 + i), Y: 0.0, Z: 0.0 }).map_err(w)?;
        let period = 2100 + (dealt(920 + i) * 2200.0) as i64;
        let up = c.CreateScalarKeyFrameAnimation().map_err(w)?;
        up.InsertKeyFrame(0.0, 40.0).map_err(w)?;
        up.InsertKeyFrameWithEasingFunction(1.0, 3.0, &linear).map_err(w)?;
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
    // The splash's drops: thrown up from where the ball lands, each its own way, and fallen back by the time it's over.
    let drop_brush = round(&c, rgb(0xFF_EC_55, 0xFF), 0.7)?;
    for (i, (sideways, up, side)) in [(-26.0f32, 15.0f32, 3.0f32), (-13.0, 22.0, 2.5), (-3.0, 26.0, 3.5), (9.0, 20.0, 2.5), (21.0, 13.0, 3.0), (30.0, 8.0, 2.0)].into_iter().enumerate() {
        let d = crate::stage::sprite(&c)?;
        d.SetBrush(&drop_brush).map_err(w)?;
        d.SetSize(Vector2 { X: side, Y: side }).map_err(w)?;
        d.SetRelativeOffsetAdjustment(Vector3 { X: LANDS, Y: 0.0, Z: 0.0 }).map_err(w)?;
        // Up and over, as anything thrown goes: evenly sideways, and up by a parabola that's back at the surface at the end.
        let flies = c.CreateVector3KeyFrameAnimation().map_err(w)?;
        const STEPS: usize = 8;
        for s in 0..=STEPS {
            let t = s as f32 / STEPS as f32;
            flies.InsertKeyFrameWithEasingFunction(t, Vector3 { X: sideways * t, Y: -4.0 * up * t * (1.0 - t), Z: 0.0 }, &linear).map_err(w)?;
        }
        let seen = c.CreateScalarKeyFrameAnimation().map_err(w)?;
        for (when, opacity) in [(0.0, 1.0), (0.8, 1.0), (1.0, 0.0)] {
            seen.InsertKeyFrameWithEasingFunction(when, opacity, &linear).map_err(w)?;
        }
        d.SetOpacity(0.0).map_err(w)?;
        for (property, animation) in [("Offset", flies.cast::<KeyFrameAnimation>().map_err(w)?), ("Opacity", seen.cast().map_err(w)?)] {
            animation.SetDuration(ms(520 + 60 * i as i64)).map_err(w)?;
            animation.SetDelayTime(ms((LANDS_AT * 1000.0) as i64)).map_err(w)?;
            // Not to be seen until it's thrown.
            animation.SetDelayBehavior(AnimationDelayBehavior::SetInitialValueAfterDelay).map_err(w)?;
            d.StartAnimation(&HSTRING::from(property), &animation).map_err(w)?;
        }
        sea.Children().map_err(w)?.InsertAtTop(&d).map_err(w)?;
    }

    // --- The ball: in from the right, over and down onto the sea, under and up again, and then it rides it.
    if let Some((holder, ball)) = &parts.ball {
        let seconds = |s: f32, of: f32| (s / of).clamp(0.0, 1.0);
        // Across: evenly while it flies, then drifting on for as long as a card's likely to stay.
        const ACROSS_S: f32 = 24.0;
        let across = c.CreateScalarKeyFrameAnimation().map_err(w)?;
        across.InsertKeyFrame(0.0, 1.12).map_err(w)?;
        across.InsertKeyFrameWithEasingFunction(seconds(LANDS_AT, ACROSS_S), LANDS, &linear).map_err(w)?;
        across.InsertKeyFrameWithEasingFunction(1.0, LANDS - 0.10, &c.CreateCubicBezierEasingFunction(Vector2 { X: 0.1, Y: 0.6 }, Vector2 { X: 0.4, Y: 1.0 }).map_err(w)?).map_err(w)?;
        across.SetDuration(ms((ACROSS_S * 1000.0) as i64)).map_err(w)?;
        props.StartAnimation(&HSTRING::from("BallX"), &across).map_err(w)?;
        // Up and down, from where it would float: over the top of its throw, down faster and faster, and then the sea
        // takes it: under, up past where it'll lie, and settling.
        const DROP_S: f32 = LANDS_AT + 1.0;
        let rising = c.CreateCubicBezierEasingFunction(Vector2 { X: 0.0, Y: 0.0 }, Vector2 { X: 0.4, Y: 1.0 }).map_err(w)?;
        let falling = c.CreateCubicBezierEasingFunction(Vector2 { X: 0.6, Y: 0.0 }, Vector2 { X: 1.0, Y: 1.0 }).map_err(w)?;
        let drop = c.CreateScalarKeyFrameAnimation().map_err(w)?;
        drop.InsertKeyFrame(0.0, -10.0).map_err(w)?;
        drop.InsertKeyFrameWithEasingFunction(seconds(LANDS_AT * 0.42, DROP_S), -25.0, &rising).map_err(w)?;
        drop.InsertKeyFrameWithEasingFunction(seconds(LANDS_AT, DROP_S), 0.0, &falling).map_err(w)?;
        for (after, deep) in [(0.13, 5.5), (0.34, -2.4), (0.56, 1.1), (0.80, -0.4), (1.0, 0.0)] {
            drop.InsertKeyFrameWithEasingFunction(seconds(LANDS_AT + after, DROP_S), deep, &rising).map_err(w)?;
        }
        drop.SetDuration(ms((DROP_S * 1000.0) as i64)).map_err(w)?;
        props.StartAnimation(&HSTRING::from("BallDrop"), &drop).map_err(w)?;
        props.StartAnimation(&HSTRING::from("BallBob"), &swaying(&c, 1.0, 2300, (LANDS_AT * 1000.0) as i64)?).map_err(w)?;
        // It floats with a little under two thirds of it out of the water; never lower than the card's floor; and, once it's
        // landed, never higher than its ceiling (a sea that's filled the card has it bobbing against the top).
        ElementCompositionPreview::SetIsTranslationEnabled(holder, true).map_err(w)?;
        let holder_v = ElementCompositionPreview::GetElementVisual(holder).map_err(w)?;
        let at = expression(&format!(
            "Vector3(card.Size.X * p.BallX - {half}, Max(Min(card.Size.Y * (1 - p.Level) + p.BallDrop + p.BallBob - {out}, card.Size.Y - {floor}), p.BallDrop + p.BallBob + 1), 0)",
            half = BALL / 2.0,
            out = BALL * 0.64,
            floor = BALL - 1.0
        ))?;
        holder_v.StartAnimation(&HSTRING::from("Translation"), &at).map_err(w)?;
        // Rocking, about a point below its middle, as what floats does.
        holder_v.SetCenterPoint(Vector3 { X: BALL / 2.0, Y: BALL * 0.75, Z: 0.0 }).map_err(w)?;
        holder_v.StartAnimation(&HSTRING::from("RotationAngle"), &swaying(&c, 0.20, 2700, (LANDS_AT * 1000.0) as i64)?).map_err(w)?;
        // And spinning as it comes: twice round, backwards (it's thrown from the right), slowing as the sea takes it.
        let ball_v = ElementCompositionPreview::GetElementVisual(ball).map_err(w)?;
        ball_v.SetCenterPoint(Vector3 { X: BALL / 2.0, Y: BALL / 2.0, Z: 0.0 }).map_err(w)?;
        let spin = c.CreateScalarKeyFrameAnimation().map_err(w)?;
        spin.InsertKeyFrame(0.0, 0.0).map_err(w)?;
        spin.InsertKeyFrameWithEasingFunction(1.0, -4.0 * std::f32::consts::PI, &rising).map_err(w)?;
        spin.SetDuration(ms(((LANDS_AT + 0.7) * 1000.0) as i64)).map_err(w)?;
        ball_v.StartAnimation(&HSTRING::from("RotationAngle"), &spin).map_err(w)?;
    }
    Ok(Scene { kind: parts.kind, props, compositor: c })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_splash_starts_where_the_ball_lands_spreads_and_comes_to_rest() {
        let k = 28;
        let s = splash(COLUMNS, k);
        assert_eq!(s.len(), COLUMNS);
        let frames = s[0].len();
        assert_eq!(frames, (SPLASH_S * SPLASH_HZ as f32) as usize + 1);
        assert!(s.iter().all(|series| series.len() == frames));
        // Still water as the ball arrives, and still again at the end.
        assert!(s.iter().all(|series| series[0] == 0.0 && series[frames - 1].abs() < 1e-3));
        // Pushed down under the ball first, and deepest there.
        let deepest = |f: usize| (0..COLUMNS).max_by(|a, b| s[*a][f].total_cmp(&s[*b][f])).unwrap();
        assert_eq!(deepest(1), k);
        assert!(s[k][1] > 0.3, "{}", s[k][1]);
        // It gets to the far end later than to the next column, and nowhere does it get out of hand.
        let reaches = |i: usize| s[i].iter().position(|h| h.abs() > 0.05).unwrap_or(frames);
        assert!(reaches(k - 1) < reaches(4) && reaches(4) < frames, "{} then {}", reaches(k - 1), reaches(4));
        let most = s.iter().flatten().fold(0.0f32, |m, h| m.max(h.abs()));
        assert!((2.0..12.0).contains(&most), "{most}");
        // The same every time.
        assert_eq!(s, splash(COLUMNS, k));
    }

    #[test]
    fn what_is_dealt_is_the_same_every_time_and_a_card_knows_its_kind() {
        let once: Vec<f32> = (0..300).map(dealt).collect();
        assert_eq!(once, (0..300).map(dealt).collect::<Vec<_>>());
        assert!(once.iter().all(|v| (0.0..=1.0).contains(v)));
        let (low, high) = (once.iter().filter(|v| **v < 0.5).count(), once.iter().filter(|v| **v >= 0.5).count());
        assert!(low > 100 && high > 100, "{low} low, {high} high");
        assert_eq!((Kind::of("ptv-fill"), Kind::of("ptv-drain"), Kind::of("pimped")), (Some(Kind::Fill), Some(Kind::Drain), None));
        assert!(Kind::Fill.levels().0 < Kind::Fill.levels().1 && Kind::Drain.levels().0 > Kind::Drain.levels().1);
    }
}
