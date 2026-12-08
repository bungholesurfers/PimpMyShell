//! The PIMPBOX's own tooltip, beside a TV's remote while the TV's on the console's channel: whether it's on, how to play, and
//! its settings: what it runs (POOM, or ROCK), which game that plays, and how big a picture it puts out; and a warning in yellow
//! while ROCK draws in software because the graphics card's OpenGL fell over (`warn`). It comes up in the remote's plastic. Put the
//! pointer on it, with the console on, and a beam of light goes across it and leaves it in the console's own colors: the
//! same window, another scheme, as a desktop of the day could be given. It stays that way until the console's switched off,
//! when the beam takes it back. There's another of it beside the console's display, when that's out on the desktop
//! (`remote::dock`): that one's in the console's colors whenever the console's on, pointer or none, and the beam's only
//! ever seen, not missed: it waits until the tooltip's there to be looked at.
//!
//! It's the one window built twice, a copy in each scheme, one over the other; the upper is cut off at the beam (a clip on
//! its visual, which the compositor moves: nothing here runs while it does). UI thread only.
//!
//! What it runs, and which of that program's games, are two drop-downs, as the day's windows had them (`Drop`): a sunken field
//! saying which, and a key with an arrow beside it that opens a list over the card, the one that's in lit in the card's colors,
//! and the one the pointer's on as it goes. With only one to choose from, a drop-down's greyed out. They're built with the card
//! and kept: their lists are hidden and shown again, and a list's lines are made as they're first needed, and kept too, so that
//! opening and closing them makes and lets go of nothing (Explorer never gives back some of what's made in it: stage.rs). A pick
//! goes to the set as a channel asked for (pms_screen::Pick), and the field says it at once.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use pms_screen::{Button, Pick};
use pms_xaml::{Border, Canvas, ElementCompositionPreview, FrameworkElement, GradientStop, LinearGradientBrush, Orientation, PointerEventHandler, Popup, SolidColorBrush, StackPanel, TextBlock, Thickness, UIElement, Visibility, XamlRoot};
use windows::Foundation::{EventHandler, Point, Size, TimeSpan};
use windows::UI::Color;
use windows::UI::Composition::{CompositionObject, InsetClip};
use windows_core::{HSTRING, IInspectable, Interface};
use windows_numerics::Vector3;

use crate::commands::R;
use crate::said::{Said, t};

const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color { A: 0xFF, R: r, G: g, B: b }
}

/// A scheme: the colors a window of the day was made of.
struct Look {
    face: Color,
    light: Color,
    shade: Color,
    dark: Color,
    title: Color,
    title_end: Color,
    title_text: Color,
    text: Color,
    glass: Color,
    glass_text: Color,
    led_on: Color,
    led_off: Color,
    /// A drop-down's field and list, and what's said in them; its field when there's nothing to choose, and what that says, with
    /// the arrow's etched shadow; and the line round its list. The one that's lit in a list is in the title bar's colors.
    field: Color,
    field_text: Color,
    off_field: Color,
    off_text: Color,
    etch: Color,
    frame: Color,
    /// A warning's box, what's said in it, and its sign's yellow (outlined in `dark`).
    warn: Color,
    warn_text: Color,
    sign: Color,
}

/// The remote's plastic.
const PLASTIC: Look = Look {
    face: rgb(0xC0, 0xC0, 0xC0),
    light: rgb(0xFF, 0xFF, 0xFF),
    shade: rgb(0x80, 0x80, 0x80),
    dark: rgb(0x00, 0x00, 0x00),
    title: rgb(0x00, 0x00, 0x80),
    title_end: rgb(0x10, 0x84, 0xD0),
    title_text: rgb(0xFF, 0xFF, 0xFF),
    text: rgb(0x00, 0x00, 0x00),
    glass: rgb(0x10, 0x20, 0x10),
    glass_text: rgb(0x40, 0xFF, 0x60),
    led_on: rgb(0x30, 0xE0, 0x50),
    led_off: rgb(0x50, 0x30, 0x30),
    field: rgb(0xFF, 0xFF, 0xFF),
    field_text: rgb(0x00, 0x00, 0x00),
    off_field: rgb(0xC0, 0xC0, 0xC0),
    off_text: rgb(0x80, 0x80, 0x80),
    etch: rgb(0xFF, 0xFF, 0xFF),
    frame: rgb(0x00, 0x00, 0x00),
    // A tooltip's yellow, and the warning sign's, as the day's had them.
    warn: rgb(0xFF, 0xFF, 0xE1),
    warn_text: rgb(0x00, 0x00, 0x00),
    sign: rgb(0xFF, 0xFF, 0x00),
};

/// The console's own: black, and an acid green.
const GREEN: Look = Look {
    face: rgb(0x12, 0x20, 0x0E),
    light: rgb(0x7C, 0xD0, 0x30),
    shade: rgb(0x06, 0x0E, 0x04),
    dark: rgb(0x00, 0x00, 0x00),
    title: rgb(0x0C, 0x5C, 0x0C),
    title_end: rgb(0x9B, 0xE4, 0x00),
    title_text: rgb(0xFF, 0xFF, 0xFF),
    text: rgb(0xC4, 0xF0, 0x90),
    glass: rgb(0x02, 0x08, 0x02),
    glass_text: rgb(0x9B, 0xE4, 0x00),
    led_on: rgb(0xD8, 0xFF, 0x60),
    led_off: rgb(0x1C, 0x30, 0x12),
    field: rgb(0x02, 0x08, 0x02),
    field_text: rgb(0x9B, 0xE4, 0x00),
    off_field: rgb(0x12, 0x20, 0x0E),
    off_text: rgb(0x4A, 0x70, 0x2A),
    etch: rgb(0x00, 0x00, 0x00),
    frame: rgb(0x7C, 0xD0, 0x30),
    // Amber, which is no green: it stands out of the console's colors as the yellow does from the plastic.
    warn: rgb(0x1E, 0x15, 0x00),
    warn_text: rgb(0xFF, 0xC8, 0x30),
    sign: rgb(0xFF, 0xC8, 0x30),
};

/// What runs Doom's games, as the program's little screen says it.
const POOM: &str = "POOM (ROOM)";

/// How wide it is, and how long the beam takes to cross it.
pub(crate) const WIDTH: f64 = 176.0;
const BEAM_MS: i64 = 380;
/// The keys for how big a picture the console puts out: what's on each, the button it presses, and what the console calls it.
const VIDEO: [(&str, Button, &str); 2] = [("480p", Button::Video480, "480p"), ("720p", Button::Video720, "720p")];
/// How wide a drop-down is, all of it, as the speed demo's screen is; and the key with its arrow, as the day's were.
const DROP_WIDTH: f64 = WIDTH - 12.0;
const DROP_KEY: f64 = 16.0;
/// The most lines a drop-down's list has: more games than anybody has WADs.
const MOST_LINES: usize = 64;
/// How long a field says what was just picked on it, waiting for the set to say so too.
const PICKING: Duration = Duration::from_secs(3);

fn w(e: windows_core::Error) -> String {
    e.to_string()
}

fn ui<T: Interface>(e: &T) -> R<UIElement> {
    e.cast().map_err(w)
}

fn brush(c: Color) -> R<SolidColorBrush> {
    SolidColorBrush::CreateInstanceWithColor(c).map_err(w)
}

fn thickness(left: f64, top: f64, right: f64, bottom: f64) -> Thickness {
    Thickness { Left: left, Top: top, Right: right, Bottom: bottom }
}

fn label(text: &str, size: f64, color: Color) -> R<TextBlock> {
    let t = TextBlock::new().map_err(w)?;
    t.SetText(&HSTRING::from(text)).map_err(w)?;
    t.SetFontSize(size).map_err(w)?;
    t.SetFontFamily(&crate::stage::font("Tahoma, Segoe UI")?).map_err(w)?;
    t.SetForeground(&brush(color)?).map_err(w)?;
    Ok(t)
}

/// One pixel of a bevel: `first` above and left, `second` below and right.
fn edge(first: Color, second: Color, child: &UIElement) -> R<(Border, Border)> {
    let inner = Border::new().map_err(w)?;
    inner.SetBorderBrush(&brush(first)?).map_err(w)?;
    inner.SetBorderThickness(thickness(1.0, 1.0, 0.0, 0.0)).map_err(w)?;
    inner.SetChild(child).map_err(w)?;
    let outer = Border::new().map_err(w)?;
    outer.SetBorderBrush(&brush(second)?).map_err(w)?;
    outer.SetBorderThickness(thickness(0.0, 0.0, 1.0, 1.0)).map_err(w)?;
    outer.SetChild(&ui(&inner)?).map_err(w)?;
    Ok((outer, inner))
}

/// The two-tone raised edge of the day's windows and buttons: a light pixel inside a dark one.
fn raised(look: &Look, child: &UIElement) -> R<(Border, [Border; 4])> {
    let face = Border::new().map_err(w)?;
    face.SetBackground(&brush(look.face)?).map_err(w)?;
    face.SetChild(child).map_err(w)?;
    let (shade, light) = edge(look.light, look.shade, &ui(&face)?)?;
    let (outer, top) = edge(look.face, look.dark, &ui(&shade)?)?;
    Ok((outer.clone(), [outer, top, shade, light]))
}

/// The same edge the other way in: a thing set into the panel.
fn sunken(look: &Look, child: &UIElement) -> R<Border> {
    let (inner, _) = edge(look.dark, look.face, child)?;
    let (outer, _) = edge(look.shade, look.light, &ui(&inner)?)?;
    Ok(outer)
}

fn set_edge(colors: [Color; 4], parts: &[Border; 4], pushed: bool) -> R<()> {
    let [face, light, shade, dark] = colors;
    let [outer, top, low, high] = parts;
    let (o, t, s, l) = if pushed { (light, dark, face, shade) } else { (dark, face, shade, light) };
    outer.SetBorderBrush(&brush(o)?).map_err(w)?;
    top.SetBorderBrush(&brush(t)?).map_err(w)?;
    low.SetBorderBrush(&brush(s)?).map_err(w)?;
    high.SetBorderBrush(&brush(l)?).map_err(w)
}

/// Something to press: `inside` on a raised face `width` wide, which goes in when it's pressed, and presses `press` on the
/// set's screen, if there's anything for it to press.
fn pressable(look: &Look, inside: &UIElement, width: f64, press: Option<Button>) -> R<Border> {
    let padded = Border::new().map_err(w)?;
    padded.SetPadding(thickness(4.0, 2.0, 4.0, 2.0)).map_err(w)?;
    padded.SetChild(inside).map_err(w)?;
    let (b, parts) = raised(look, &ui(&padded)?)?;
    b.SetWidth(width).map_err(w)?;
    b.SetMargin(thickness(0.0, 0.0, 3.0, 3.0)).map_err(w)?;
    let el = ui(&b)?;
    let colors = [look.face, look.light, look.shade, look.dark];
    let down = parts.clone();
    el.PointerPressed(&PointerEventHandler::new(move |_, _| crate::guard(|| {
        let _ = set_edge(colors, &down, true);
        Ok(())
    })))
    .map_err(w)?;
    let up = parts.clone();
    // Which remote this tooltip's beside, and so whose set its keys are for.
    let docked = crate::remote::building_docked();
    el.PointerReleased(&PointerEventHandler::new(move |_, _| crate::guard(|| {
        let _ = set_edge(colors, &up, false);
        if let Some(press) = press {
            crate::remote::pressed_from(press, docked);
        }
        Ok(())
    })))
    .map_err(w)?;
    el.PointerExited(&PointerEventHandler::new(move |_, _| crate::guard(|| {
        let _ = set_edge(colors, &parts, false);
        Ok(())
    })))
    .map_err(w)?;
    Ok(b)
}

/// A key with a light on it: the key, its light, and what's on it.
fn key(look: &Look, text: &str, press: Button) -> R<(Border, Border, TextBlock)> {
    let light = Border::new().map_err(w)?;
    light.SetWidth(7.0).map_err(w)?;
    light.SetHeight(7.0).map_err(w)?;
    light.SetBackground(&brush(look.led_off)?).map_err(w)?;
    light.SetBorderBrush(&brush(look.shade)?).map_err(w)?;
    light.SetBorderThickness(thickness(1.0, 1.0, 1.0, 1.0)).map_err(w)?;
    light.SetMargin(thickness(0.0, 0.0, 4.0, 0.0)).map_err(w)?;
    light.SetVerticalAlignment(pms_xaml::VerticalAlignment::Center).map_err(w)?;
    let row = crate::stage::stack_panel()?;
    row.SetOrientation(Orientation::Horizontal).map_err(w)?;
    row.SetHorizontalAlignment(pms_xaml::HorizontalAlignment::Center).map_err(w)?;
    row.Children().map_err(w)?.Append(&ui(&light)?).map_err(w)?;
    let on_it = label(text, 10.0, look.text)?;
    row.Children().map_err(w)?.Append(&ui(&on_it)?).map_err(w)?;
    Ok((pressable(look, &ui(&row)?, 76.0, Some(press))?, light, on_it))
}

/// ATTRACT's key, its light lit while it's on, and beside it whether it's going round the games, or why not: the row, its light,
/// and what's said beside it.
fn attract(look: &Look, words: &mut Said) -> R<(UIElement, Border, TextBlock)> {
    let (b, light, on_it) = key(look, "", Button::Attract)?;
    words.keep(&on_it, t::ATTRACT)?;
    let state = label("", 9.0, look.text)?;
    state.SetTextWrapping(pms_xaml::TextWrapping::Wrap).map_err(w)?;
    state.SetWidth(WIDTH - 16.0 - 79.0).map_err(w)?;
    state.SetMargin(thickness(2.0, 0.0, 0.0, 3.0)).map_err(w)?;
    state.SetVerticalAlignment(pms_xaml::VerticalAlignment::Center).map_err(w)?;
    let row = crate::stage::stack_panel()?;
    row.SetOrientation(Orientation::Horizontal).map_err(w)?;
    row.SetMargin(thickness(0.0, 2.0, 0.0, 0.0)).map_err(w)?;
    row.Children().map_err(w)?.Append(&ui(&b)?).map_err(w)?;
    row.Children().map_err(w)?.Append(&ui(&state)?).map_err(w)?;
    let row = ui(&row)?;
    // Hidden until the set says how it is: a daemon from before it says nothing.
    row.SetVisibility(Visibility::Collapsed).map_err(w)?;
    Ok((row, light, state))
}

/// The day's warning sign, a pixel at a time: a yellow triangle 11 across and 12 down, outlined, with a `!` on it.
fn sign(look: &Look) -> R<UIElement> {
    let sign = crate::stage::canvas()?;
    sign.SetWidth(11.0).map_err(w)?;
    sign.SetHeight(12.0).map_err(w)?;
    let (fill, line) = (brush(look.sign)?, brush(look.dark)?);
    let put = |x: f64, y: f64, wide: f64, tall: f64, ink: &SolidColorBrush| -> R<()> {
        let b = Border::new().map_err(w)?;
        b.SetWidth(wide).map_err(w)?;
        b.SetHeight(tall).map_err(w)?;
        b.SetBackground(ink).map_err(w)?;
        sign.Children().map_err(w)?.Append(&ui(&b)?).map_err(w)?;
        Canvas::SetLeft(&b, x).map_err(w)?;
        Canvas::SetTop(&b, y).map_err(w)
    };
    // Each pair of rows two wider than the pair above, outlined at its ends; the last row all outline.
    for y in 0..11 {
        let half = f64::from(y / 2);
        let (x, wide) = (5.0 - half, 1.0 + 2.0 * half);
        put(x, f64::from(y), wide, 1.0, &line)?;
        if wide > 2.0 {
            put(x + 1.0, f64::from(y), wide - 2.0, 1.0, &fill)?;
        }
    }
    put(0.0, 11.0, 11.0, 1.0, &line)?;
    // The `!`: a bar, and a dot under it.
    put(5.0, 4.0, 1.0, 4.0, &line)?;
    put(5.0, 9.0, 1.0, 1.0, &line)?;
    let sign = ui(&sign)?;
    sign.SetIsHitTestVisible(false).map_err(w)?;
    Ok(sign)
}

/// The card's warning, near its top, hidden until there's something to warn of: a sign and a heading (ROCK drawing in software,
/// for now), in a tooltip's yellow set into the panel, and under them what the set says of it. The part, and what's said in it.
fn warning(look: &Look, words: &mut Said) -> R<(UIElement, TextBlock)> {
    let heading = label("", 9.0, look.warn_text)?;
    words.keep(&heading, t::ROCK_SOFTWARE)?;
    heading.SetFontWeight(windows::UI::Text::FontWeight { Weight: 700 }).map_err(w)?;
    heading.SetVerticalAlignment(pms_xaml::VerticalAlignment::Center).map_err(w)?;
    heading.SetMargin(thickness(4.0, 0.0, 0.0, 0.0)).map_err(w)?;
    let top = crate::stage::stack_panel()?;
    top.SetOrientation(Orientation::Horizontal).map_err(w)?;
    top.Children().map_err(w)?.Append(&sign(look)?).map_err(w)?;
    top.Children().map_err(w)?.Append(&ui(&heading)?).map_err(w)?;
    let says = label("", 9.0, look.warn_text)?;
    says.SetTextWrapping(pms_xaml::TextWrapping::Wrap).map_err(w)?;
    says.SetMargin(thickness(0.0, 2.0, 0.0, 0.0)).map_err(w)?;
    let lines = crate::stage::stack_panel()?;
    lines.Children().map_err(w)?.Append(&ui(&top)?).map_err(w)?;
    lines.Children().map_err(w)?.Append(&ui(&says)?).map_err(w)?;
    let glass = Border::new().map_err(w)?;
    glass.SetBackground(&brush(look.warn)?).map_err(w)?;
    glass.SetPadding(thickness(4.0, 3.0, 4.0, 3.0)).map_err(w)?;
    glass.SetWidth(WIDTH - 16.0).map_err(w)?;
    glass.SetChild(&ui(&lines)?).map_err(w)?;
    let part = sunken(look, &ui(&glass)?)?;
    part.SetMargin(thickness(0.0, 0.0, 3.0, 4.0)).map_err(w)?;
    let part = ui(&part)?;
    part.SetVisibility(Visibility::Collapsed).map_err(w)?;
    Ok((part, says))
}

/// Which of the card's drop-downs: what it runs, or which game.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Which {
    Program,
    Game,
}

impl Which {
    const BOTH: [Which; 2] = [Which::Program, Which::Game];

    fn i(self) -> usize {
        self as usize
    }

    fn other(self) -> Which {
        match self {
            Which::Program => Which::Game,
            Which::Game => Which::Program,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Which::Program => "program",
            Which::Game => "game",
        }
    }
}

/// A scheme's colors as brushes, made once with the card: the drop-downs change color as they open and close and the pointer
/// goes down a list, and this way that makes nothing.
struct Inks {
    face: SolidColorBrush,
    light: SolidColorBrush,
    shade: SolidColorBrush,
    dark: SolidColorBrush,
    field: SolidColorBrush,
    field_text: SolidColorBrush,
    lit: SolidColorBrush,
    lit_text: SolidColorBrush,
    off_field: SolidColorBrush,
    off_text: SolidColorBrush,
    arrow: SolidColorBrush,
}

fn inks(look: &Look) -> R<Inks> {
    Ok(Inks {
        face: brush(look.face)?,
        light: brush(look.light)?,
        shade: brush(look.shade)?,
        dark: brush(look.dark)?,
        field: brush(look.field)?,
        field_text: brush(look.field_text)?,
        lit: brush(look.title)?,
        lit_text: brush(look.title_text)?,
        off_field: brush(look.off_field)?,
        off_text: brush(look.off_text)?,
        arrow: brush(look.text)?,
    })
}

/// A raised key pushed in, or let out, in brushes it has already: `parts` as `raised` gives them.
fn push(k: &Inks, parts: &[Border; 4], pushed: bool) -> R<()> {
    let [outer, top, low, high] = parts;
    let (o, t, s, l) = if pushed { (&k.light, &k.dark, &k.face, &k.shade) } else { (&k.dark, &k.face, &k.shade, &k.light) };
    outer.SetBorderBrush(o).map_err(w)?;
    top.SetBorderBrush(t).map_err(w)?;
    low.SetBorderBrush(s).map_err(w)?;
    high.SetBorderBrush(l).map_err(w)
}

/// A drop-down, one copy of it: the field that says which is picked, the key beside it with the arrow on it, and the list it opens,
/// which is over the card, in its copy's layer for that (`Copy::over`), with the lines it's needed so far, each with its words.
struct Drop {
    whole: Border,
    field: Border,
    value: TextBlock,
    key: [Border; 4],
    /// The arrow on the key, which moves in with it: its four lines, and its etched shadow, there when there's nothing to choose.
    glyph: pms_xaml::Grid,
    arrow: Vec<Border>,
    etch: UIElement,
    list: Border,
    lines: StackPanel,
    rows: RefCell<Vec<(Border, TextBlock)>>,
}

/// The day's arrow for a drop-down: a triangle seven pixels across and four down, a line of pixels at a time. The lines, and
/// what holds them.
fn arrow(ink: &SolidColorBrush) -> R<(StackPanel, Vec<Border>)> {
    let rows = crate::stage::stack_panel()?;
    let mut lines = Vec::new();
    for wide in [7.0, 5.0, 3.0, 1.0] {
        let line = Border::new().map_err(w)?;
        line.SetWidth(wide).map_err(w)?;
        line.SetHeight(1.0).map_err(w)?;
        line.SetBackground(ink).map_err(w)?;
        line.SetHorizontalAlignment(pms_xaml::HorizontalAlignment::Center).map_err(w)?;
        rows.Children().map_err(w)?.Append(&ui(&line)?).map_err(w)?;
        lines.push(line);
    }
    Ok((rows, lines))
}

/// A drop-down, `which`, in one copy of the card: built closed, its list hidden in `over`. It acts for the card beside the console's
/// display when `docked`.
fn drop_down(look: &Look, k: &Inks, over: &Canvas, docked: bool, which: Which) -> R<Drop> {
    let mono = crate::stage::font("Cascadia Mono, Consolas")?;
    let value = label("", 10.0, look.field_text)?;
    value.SetFontFamily(&mono).map_err(w)?;
    value.SetTextTrimming(pms_xaml::TextTrimming::CharacterEllipsis).map_err(w)?;
    value.SetVerticalAlignment(pms_xaml::VerticalAlignment::Center).map_err(w)?;
    let field = Border::new().map_err(w)?;
    field.SetBackground(&k.field).map_err(w)?;
    field.SetPadding(thickness(3.0, 1.0, 2.0, 1.0)).map_err(w)?;
    field.SetWidth(DROP_WIDTH - 4.0 - DROP_KEY).map_err(w)?;
    field.SetChild(&ui(&value)?).map_err(w)?;
    let (main, lines) = arrow(&k.arrow)?;
    let (etch, _) = arrow(&brush(look.etch)?)?;
    main.SetMargin(thickness(0.0, 0.0, 1.0, 1.0)).map_err(w)?;
    etch.SetMargin(thickness(1.0, 1.0, 0.0, 0.0)).map_err(w)?;
    etch.SetVisibility(Visibility::Collapsed).map_err(w)?;
    let glyph = crate::stage::grid()?;
    glyph.SetHorizontalAlignment(pms_xaml::HorizontalAlignment::Center).map_err(w)?;
    glyph.SetVerticalAlignment(pms_xaml::VerticalAlignment::Center).map_err(w)?;
    glyph.Children().map_err(w)?.Append(&ui(&etch)?).map_err(w)?;
    glyph.Children().map_err(w)?.Append(&ui(&main)?).map_err(w)?;
    let (key, parts) = raised(look, &ui(&glyph)?)?;
    key.SetWidth(DROP_KEY).map_err(w)?;
    let row = crate::stage::stack_panel()?;
    row.SetOrientation(Orientation::Horizontal).map_err(w)?;
    row.Children().map_err(w)?.Append(&ui(&field)?).map_err(w)?;
    row.Children().map_err(w)?.Append(&ui(&key)?).map_err(w)?;
    let whole = sunken(look, &ui(&row)?)?;
    whole.SetWidth(DROP_WIDTH).map_err(w)?;
    whole.SetMargin(thickness(0.0, 0.0, 3.0, 3.0)).map_err(w)?;
    // A press on the field or its key opens the list, or closes it; and goes no further, to the card, which would close it.
    ui(&whole)?
        .PointerPressed(&PointerEventHandler::new(move |_, args| crate::guard(|| {
            if let Some(a) = args.as_ref() {
                let _ = a.SetHandled(true);
            }
            with_card(docked, |card| card.toggle(which));
            Ok(())
        })))
        .map_err(w)?;
    let list_lines = crate::stage::stack_panel()?;
    let list = Border::new().map_err(w)?;
    list.SetBorderBrush(&brush(look.frame)?).map_err(w)?;
    list.SetBorderThickness(thickness(1.0, 1.0, 1.0, 1.0)).map_err(w)?;
    list.SetBackground(&k.field).map_err(w)?;
    list.SetWidth(DROP_WIDTH).map_err(w)?;
    list.SetChild(&ui(&list_lines)?).map_err(w)?;
    list.SetVisibility(Visibility::Collapsed).map_err(w)?;
    over.Children().map_err(w)?.Append(&ui(&list)?).map_err(w)?;
    Ok(Drop { whole, field, value, key: parts, glyph, arrow: lines, etch: ui(&etch)?, list, lines: list_lines, rows: RefCell::new(Vec::new()) })
}

/// The `at`th line of a drop-down's list, `which`, in one copy of the card: the pointer on it lights it, and letting go on it
/// picks it, as the day's lists had it (pressed on the field and let go down here, too).
fn list_line(k: &Inks, docked: bool, which: Which, at: usize) -> R<(Border, TextBlock)> {
    let words = TextBlock::new().map_err(w)?;
    words.SetFontSize(10.0).map_err(w)?;
    words.SetFontFamily(&crate::stage::font("Cascadia Mono, Consolas")?).map_err(w)?;
    words.SetForeground(&k.field_text).map_err(w)?;
    words.SetTextTrimming(pms_xaml::TextTrimming::CharacterEllipsis).map_err(w)?;
    let line = Border::new().map_err(w)?;
    line.SetBackground(&k.field).map_err(w)?;
    line.SetPadding(thickness(3.0, 1.0, 3.0, 1.0)).map_err(w)?;
    line.SetChild(&ui(&words)?).map_err(w)?;
    let el = ui(&line)?;
    el.PointerEntered(&PointerEventHandler::new(move |_, _| crate::guard(|| {
        with_card(docked, |card| card.hot(which, at));
        Ok(())
    })))
    .map_err(w)?;
    // Pressed here, it's the list's: the card, which closes it for a press anywhere else, doesn't hear of it.
    el.PointerPressed(&PointerEventHandler::new(move |_, args| crate::guard(|| {
        if let Some(a) = args.as_ref() {
            let _ = a.SetHandled(true);
        }
        with_card(docked, |card| card.hot(which, at));
        Ok(())
    })))
    .map_err(w)?;
    el.PointerReleased(&PointerEventHandler::new(move |_, args| crate::guard(|| {
        if let Some(a) = args.as_ref() {
            let _ = a.SetHandled(true);
        }
        with_card(docked, |card| card.choose(which, at));
        Ok(())
    })))
    .map_err(w)?;
    Ok((line, words))
}

/// A line of a list lit, or not.
fn light(k: &Inks, (line, words): &(Border, TextBlock), lit: bool) -> R<()> {
    line.SetBackground(if lit { &k.lit } else { &k.field }).map_err(w)?;
    words.SetForeground(if lit { &k.lit_text } else { &k.field_text }).map_err(w)
}

/// The window in one scheme: all of it, and the parts of it that change.
struct Copy {
    whole: UIElement,
    look: &'static Look,
    inks: Inks,
    /// What's in it but the layer over it, for how tall it is of itself; and that layer, where its drop-downs' lists open.
    window: StackPanel,
    over: Canvas,
    /// Its drop-downs: what it runs, and which game.
    drops: [Drop; 2],
    state: TextBlock,
    /// The warning under how the console is (there only while there's something to warn of), and what it says.
    warning: UIElement,
    warning_says: TextBlock,
    help: TextBlock,
    lights: Vec<Border>,
    /// ATTRACT's row (there once the set's said how it is), its key's light, and what's said beside it.
    attract: UIElement,
    attract_light: Border,
    attract_state: TextBlock,
    /// The speed demo it's showing: the whole part (there only while there's one), its map, category and time, who played it,
    /// and what with and how much shooting there is in it.
    speedrun: UIElement,
    demo: TextBlock,
    runner: TextBlock,
    demo_about: TextBlock,
    /// The words built in, said again when the language changes.
    said: Said,
}

/// The speed demo being shown, as the card has it: map, category and time; who played it; what with, and how often they fire.
pub(crate) struct Showing<'a> {
    pub(crate) demo: &'a str,
    pub(crate) runner: &'a str,
    pub(crate) about: &'a str,
}

/// The part that says which speed demo's being shown: a heading, a little screen with the run and its runner, and a line
/// under it. Its three changing texts.
fn speedrun(look: &Look, words: &mut Said) -> R<(UIElement, TextBlock, TextBlock, TextBlock)> {
    let said = label("", 9.0, look.text)?;
    words.keep(&said, t::SPEEDRUN)?;
    said.SetMargin(thickness(1.0, 0.0, 0.0, 2.0)).map_err(w)?;
    let mono = crate::stage::font("Cascadia Mono, Consolas")?;
    let (demo, runner) = (label("", 10.0, look.glass_text)?, label("", 10.0, look.glass_text)?);
    for line in [&demo, &runner] {
        line.SetFontFamily(&mono).map_err(w)?;
        line.SetTextTrimming(pms_xaml::TextTrimming::CharacterEllipsis).map_err(w)?;
    }
    let lines = crate::stage::stack_panel()?;
    lines.Children().map_err(w)?.Append(&ui(&demo)?).map_err(w)?;
    lines.Children().map_err(w)?.Append(&ui(&runner)?).map_err(w)?;
    let glass = Border::new().map_err(w)?;
    glass.SetBackground(&brush(look.glass)?).map_err(w)?;
    glass.SetPadding(thickness(4.0, 2.0, 4.0, 2.0)).map_err(w)?;
    glass.SetWidth(WIDTH - 16.0).map_err(w)?;
    glass.SetChild(&ui(&lines)?).map_err(w)?;
    let screen = sunken(look, &ui(&glass)?)?;
    screen.SetMargin(thickness(0.0, 0.0, 3.0, 2.0)).map_err(w)?;
    let about = label("", 9.0, look.text)?;
    about.SetTextWrapping(pms_xaml::TextWrapping::Wrap).map_err(w)?;
    about.SetMargin(thickness(1.0, 0.0, 3.0, 3.0)).map_err(w)?;
    let part = crate::stage::stack_panel()?;
    for piece in [ui(&said)?, ui(&screen)?, ui(&about)?] {
        part.Children().map_err(w)?.Append(&piece).map_err(w)?;
    }
    let part = ui(&part)?;
    part.SetVisibility(Visibility::Collapsed).map_err(w)?;
    Ok((part, demo, runner, about))
}

fn copy(look: &'static Look, docked: bool) -> R<Copy> {
    let mut said = Said::default();
    let k = inks(look)?;
    let title = label("PIMPBOX", 10.0, look.title_text)?;
    title.SetFontWeight(windows::UI::Text::FontWeight { Weight: 700 }).map_err(w)?;
    let gradient = LinearGradientBrush::new().map_err(w)?;
    gradient.SetStartPoint(Point { X: 0.0, Y: 0.5 }).map_err(w)?;
    gradient.SetEndPoint(Point { X: 1.0, Y: 0.5 }).map_err(w)?;
    for (color, at) in [(look.title, 0.0), (look.title_end, 1.0)] {
        let stop = GradientStop::new().map_err(w)?;
        stop.SetColor(color).map_err(w)?;
        stop.SetOffset(at).map_err(w)?;
        gradient.GradientStops().map_err(w)?.Append(&stop).map_err(w)?;
    }
    let bar = Border::new().map_err(w)?;
    bar.SetBackground(&gradient.cast::<pms_xaml::Brush>().map_err(w)?).map_err(w)?;
    bar.SetPadding(thickness(4.0, 2.0, 4.0, 2.0)).map_err(w)?;
    bar.SetMargin(thickness(2.0, 2.0, 2.0, 0.0)).map_err(w)?;
    bar.SetChild(&ui(&title)?).map_err(w)?;

    // What it runs, and which of its games: a drop-down each, under what it is. Their lists open over the card, in a layer of
    // their own.
    let over = crate::stage::canvas()?;
    let (program_said, program) = chooser(look, &k, &over, &mut said, docked, Which::Program, t::PROGRAM)?;
    let (game_said, game) = chooser(look, &k, &over, &mut said, docked, Which::Game, t::GAME)?;

    let state = label("", 10.0, look.text)?;
    state.SetTextWrapping(pms_xaml::TextWrapping::Wrap).map_err(w)?;
    state.SetMargin(thickness(1.0, 0.0, 3.0, 4.0)).map_err(w)?;
    let (warning, warning_says) = warning(look, &mut said)?;

    // Its settings: how big a picture it puts out.
    let video = label("", 9.0, look.text)?;
    said.keep(&video, t::VIDEO)?;
    video.SetMargin(thickness(1.0, 0.0, 0.0, 2.0)).map_err(w)?;
    let keys = crate::stage::stack_panel()?;
    keys.SetOrientation(Orientation::Horizontal).map_err(w)?;
    let mut lights = Vec::new();
    for (text, press, _) in VIDEO {
        let (b, light, _) = key(look, text, press)?;
        keys.Children().map_err(w)?.Append(&ui(&b)?).map_err(w)?;
        lights.push(light);
    }

    let help = label("", 10.0, look.text)?;
    help.SetTextWrapping(pms_xaml::TextWrapping::Wrap).map_err(w)?;
    help.SetMargin(thickness(1.0, 2.0, 3.0, 2.0)).map_err(w)?;

    let (speedrun, demo, runner, demo_about) = speedrun(look, &mut said)?;
    let (attract, attract_light, attract_state) = attract(look, &mut said)?;

    let body = crate::stage::stack_panel()?;
    body.SetMargin(thickness(5.0, 5.0, 2.0, 4.0)).map_err(w)?;
    for part in [ui(&state)?, warning.clone(), program_said, ui(&program.whole)?, game_said, ui(&game.whole)?, attract.clone(), speedrun.clone(), ui(&video)?, ui(&keys)?, ui(&help)?] {
        body.Children().map_err(w)?.Append(&part).map_err(w)?;
    }
    let window = crate::stage::stack_panel()?;
    window.Children().map_err(w)?.Append(&ui(&bar)?).map_err(w)?;
    window.Children().map_err(w)?.Append(&ui(&body)?).map_err(w)?;
    let layers = crate::stage::grid()?;
    layers.Children().map_err(w)?.Append(&ui(&window)?).map_err(w)?;
    layers.Children().map_err(w)?.Append(&ui(&over)?).map_err(w)?;
    let (whole, _) = raised(look, &ui(&layers)?)?;
    whole.SetWidth(WIDTH).map_err(w)?;
    let whole = ui(&whole)?;
    // A press anywhere else on the card closes a list that's open, as a click beside one did.
    whole
        .PointerPressed(&PointerEventHandler::new(move |_, _| crate::guard(|| {
            with_card(docked, Card::close_all);
            Ok(())
        })))
        .map_err(w)?;
    Ok(Copy { whole, look, inks: k, window, over, drops: [program, game], state, warning, warning_says, help, lights, attract, attract_light, attract_state, speedrun, demo, runner, demo_about, said })
}

/// Something to choose one of: what it is, said above it (`what`), and its drop-down (`drop_down`).
fn chooser(look: &Look, k: &Inks, over: &Canvas, words: &mut Said, docked: bool, which: Which, what: t::Id) -> R<(UIElement, Drop)> {
    let heading = label("", 9.0, look.text)?;
    words.keep(&heading, what)?;
    heading.SetMargin(thickness(1.0, 0.0, 0.0, 2.0)).map_err(w)?;
    Ok((ui(&heading)?, drop_down(look, k, over, docked, which)?))
}

/// What one of the drop-downs lists and how it is, the same in both copies.
#[derive(Default, Debug)]
struct Choosing {
    /// What it lists, as the set says it, and which of them is in.
    items: Vec<String>,
    picked: Option<usize>,
    /// Its list is open, and the line that's lit: the pointer's, or the one that's in, until the pointer's been on one.
    open: bool,
    hot: Option<usize>,
    /// Just picked here, and when: what the field says until the set says so too, or for `PICKING`.
    pending: Option<(usize, Instant)>,
}

impl Choosing {
    /// The one the field says.
    fn shown(&self) -> Option<usize> {
        self.pending.map(|(at, _)| at).or(self.picked)
    }
}

/// A drop-down's list as the set's info says it (the daemon's `cartridges::lists`): where in it the one that's in is, if it's
/// one of them, and what's in it.
fn listed(line: &str) -> (Option<usize>, Vec<String>) {
    let mut parts = line.split('\t');
    let at = parts.next().and_then(|a| a.parse::<usize>().ok());
    let items: Vec<String> = parts.filter(|p| !p.is_empty()).take(MOST_LINES).map(str::to_string).collect();
    (at.filter(|a| *a < items.len()), items)
}

/// Whether a drop-down has anything to choose: two or more. The games are the program's that's in, which has to be known; and
/// with another program just picked, the ones it lists are another's.
fn choosable(c: &[Choosing; 2], which: Which) -> bool {
    c[which.i()].items.len() > 1 && (which == Which::Program || c[0].pending.is_none() && c[0].picked.is_some())
}

/// What a drop-down's field says: the one that's picked; nothing, for the games while another program's just been picked; and
/// what the card was told (`told`), with nothing listed.
fn value(c: &[Choosing; 2], told: &[String; 2], which: Which) -> String {
    if which == Which::Game && c[0].pending.is_some() {
        return String::new();
    }
    let this = &c[which.i()];
    this.shown().and_then(|at| this.items.get(at)).map_or_else(|| told[which.i()].clone(), |item| item.to_uppercase())
}

/// The card, all of it: both copies, its beam, and how its drop-downs are. The tooltip keeps it; its drop-downs' handlers and
/// `command` reach it through `CARDS`.
struct Card {
    docked: bool,
    popup: Popup,
    copies: [Copy; 2],
    clip: InsetClip,
    beam: UIElement,
    /// It's in the console's colors.
    greened: Arc<AtomicBool>,
    /// The console's on, as far as it was last told.
    console_on: Arc<AtomicBool>,
    choosing: RefCell<[Choosing; 2]>,
    /// The program and the game it was told, for a field with no list to say it from.
    told: RefCell<[String; 2]>,
    /// What each field says, whether it has anything to choose, and whether its list is open, as it was last shown.
    shown: RefCell<[(String, bool, bool); 2]>,
    /// How much taller it's been made, for a list that didn't fit in it.
    grown: Cell<f64>,
}

thread_local! {
    /// The cards there are, for their drop-downs' handlers: the one over the taskbar, and the one beside the console's display.
    static CARDS: RefCell<[Weak<Card>; 2]> = const { RefCell::new([Weak::new(), Weak::new()]) };
}

/// Does `f` to the card over the taskbar, or the one beside the console's display (`docked`), if it's there.
fn with_card(docked: bool, f: impl FnOnce(&Card) -> R<()>) {
    if let Some(card) = CARDS.with_borrow(|cards| cards[usize::from(docked)].upgrade())
        && let Err(e) = f(&card)
    {
        crate::log(format!("PIMPBOX card: {e}"));
    }
}

impl Card {
    /// A drop-down's field or key pressed: its list opens, or closes.
    fn toggle(&self, which: Which) -> R<()> {
        if self.choosing.borrow()[which.i()].open { self.close(which) } else { self.open(which) }
    }

    /// Opens a drop-down's list, if it has anything to choose, and closes the other's: the one that's in lit.
    fn open(&self, which: Which) -> R<()> {
        if !choosable(&self.choosing.borrow(), which) || self.choosing.borrow()[which.i()].open {
            return Ok(());
        }
        self.close(which.other())?;
        {
            let mut c = self.choosing.borrow_mut();
            let this = &mut c[which.i()];
            this.open = true;
            this.hot = this.shown();
        }
        self.lines(which)?;
        for copy in &self.copies {
            copy.drops[which.i()].list.SetVisibility(Visibility::Visible).map_err(w)?;
        }
        self.place(which)?;
        self.paint()
    }

    /// Closes a drop-down's list, if it's open.
    fn close(&self, which: Which) -> R<()> {
        {
            let mut c = self.choosing.borrow_mut();
            let this = &mut c[which.i()];
            if !this.open {
                return Ok(());
            }
            (this.open, this.hot) = (false, None);
        }
        for copy in &self.copies {
            copy.drops[which.i()].list.SetVisibility(Visibility::Collapsed).map_err(w)?;
        }
        self.grow(0.0)?;
        self.paint()
    }

    fn close_all(&self) -> R<()> {
        Which::BOTH.iter().try_for_each(|which| self.close(*which))
    }

    /// The pointer's on a line of an open list: it's lit, and the one that was isn't.
    fn hot(&self, which: Which, at: usize) -> R<()> {
        let was = {
            let mut c = self.choosing.borrow_mut();
            let this = &mut c[which.i()];
            if !this.open || at >= this.items.len() || this.hot == Some(at) {
                return Ok(());
            }
            this.hot.replace(at)
        };
        for copy in &self.copies {
            let rows = copy.drops[which.i()].rows.borrow();
            if let Some(row) = was.and_then(|was| rows.get(was)) {
                light(&copy.inks, row, false)?;
            }
            if let Some(row) = rows.get(at) {
                light(&copy.inks, row, true)?;
            }
        }
        Ok(())
    }

    /// A line of a drop-down's list picked: the list closes, the field says it, and it goes to the set, which puts it in. The one
    /// that's in already goes too: while ATTRACT's on, it's a pick, and stays. The games go by the program they're of.
    fn choose(&self, which: Which, at: usize) -> R<()> {
        let pick = {
            let mut c = self.choosing.borrow_mut();
            let program = c[0].picked;
            if !choosable(&c, which) || at >= c[which.i()].items.len() {
                None
            } else {
                let this = &mut c[which.i()];
                if this.shown() != Some(at) {
                    this.pending = Some((at, Instant::now()));
                }
                match which {
                    Which::Program => Some(Pick::Program(at as u32)),
                    Which::Game => program.map(|p| Pick::Game { program: p as u32, game: at as u32 }),
                }
            }
        };
        self.close(which)?;
        if let Some(pick) = pick {
            crate::remote::tuned(pick.tune(), self.docked);
        }
        self.paint()
    }

    /// What the drop-downs list, as the set's info says it: `programs`, and the program's `games` (`listed`).
    fn choices(&self, lines: [&str; 2]) -> R<()> {
        let changed = {
            let mut c = self.choosing.borrow_mut();
            let mut changed = [false; 2];
            for (i, line) in lines.iter().enumerate() {
                let (picked, items) = listed(line);
                let this = &mut c[i];
                // What was picked here, once the set says it's in, or when it's had long enough to.
                if let Some((at, when)) = this.pending
                    && (picked == Some(at) || when.elapsed() >= PICKING)
                {
                    this.pending = None;
                }
                changed[i] = this.items != items;
                this.hot = this.hot.filter(|hot| *hot < items.len());
                (this.items, this.picked) = (items, picked);
            }
            changed
        };
        // An open list says what's in it now; with nothing left to choose, it closes.
        for which in Which::BOTH {
            let (open, choosable) = {
                let c = self.choosing.borrow();
                (c[which.i()].open, choosable(&c, which))
            };
            if open && !choosable {
                self.close(which)?;
            } else if open && changed[which.i()] {
                self.lines(which)?;
                self.place(which)?;
            }
        }
        self.paint()
    }

    /// A list's lines, as many as it has, made if there weren't so many before; the one that's lit, lit.
    fn lines(&self, which: Which) -> R<()> {
        let (items, hot) = {
            let c = self.choosing.borrow();
            (c[which.i()].items.clone(), c[which.i()].hot)
        };
        for copy in &self.copies {
            let drop = &copy.drops[which.i()];
            let mut rows = drop.rows.borrow_mut();
            while rows.len() < items.len() {
                let row = list_line(&copy.inks, self.docked, which, rows.len())?;
                drop.lines.Children().map_err(w)?.Append(&ui(&row.0)?).map_err(w)?;
                rows.push(row);
            }
            for (at, row) in rows.iter().enumerate() {
                match items.get(at) {
                    Some(item) => {
                        row.1.SetText(&HSTRING::from(item.to_uppercase())).map_err(w)?;
                        light(&copy.inks, row, hot == Some(at))?;
                        row.0.SetVisibility(Visibility::Visible).map_err(w)?;
                    }
                    None => row.0.SetVisibility(Visibility::Collapsed).map_err(w)?,
                }
            }
        }
        Ok(())
    }

    /// An open list, just under its field, its left edge with the field's, as wide; and the card taller, if it goes past its foot.
    fn place(&self, which: Which) -> R<()> {
        let mut past = 0.0f64;
        for copy in &self.copies {
            let drop = &copy.drops[which.i()];
            let tall = drop.whole.ActualHeight().map_err(w)?;
            let at = drop.whole.TransformToVisual(&copy.over).and_then(|t| t.TransformPoint(Point { X: 0.0, Y: tall as f32 })).map_err(w)?;
            Canvas::SetLeft(&drop.list, f64::from(at.X)).map_err(w)?;
            Canvas::SetTop(&drop.list, f64::from(at.Y)).map_err(w)?;
            drop.list.Measure(Size { Width: f32::INFINITY, Height: f32::INFINITY }).map_err(w)?;
            let list = f64::from(drop.list.DesiredSize().map_err(w)?.Height);
            // How tall the card is of itself, without what it's been made taller by.
            let card = f64::from(copy.window.DesiredSize().map_err(w)?.Height);
            past = past.max(f64::from(at.Y) + list + 2.0 - card);
        }
        self.grow(past.max(0.0).ceil())
    }

    /// Makes the card `more` taller than it is of itself (0: as it is), for a list that goes past its foot. Over the taskbar it's
    /// its foot that stays where it is, beside the remote's: it grows upwards.
    fn grow(&self, more: f64) -> R<()> {
        let was = self.grown.replace(more);
        if was == more {
            return Ok(());
        }
        for copy in &self.copies {
            // Its own height and its edges'.
            let natural = f64::from(copy.window.DesiredSize().map_err(w)?.Height) + 4.0;
            copy.whole.cast::<FrameworkElement>().map_err(w)?.SetMinHeight(if more > 0.0 { natural + more } else { 0.0 }).map_err(w)?;
        }
        if !self.docked {
            let y = self.popup.VerticalOffset().map_err(w)?;
            self.popup.SetVerticalOffset(y - (more - was)).map_err(w)?;
        }
        Ok(())
    }

    /// Both copies' drop-downs as they are now: what each field says, greyed out with nothing to choose, lit and its key pushed in
    /// while its list is open. Only what's changed.
    fn paint(&self) -> R<()> {
        let now: [(String, bool, bool); 2] = {
            let (c, told) = (self.choosing.borrow(), self.told.borrow());
            Which::BOTH.map(|which| (value(&c, &told, which), choosable(&c, which), c[which.i()].open))
        };
        for which in Which::BOTH {
            if self.shown.borrow()[which.i()] == now[which.i()] {
                continue;
            }
            let (text, on, open) = &now[which.i()];
            for copy in &self.copies {
                let (k, drop) = (&copy.inks, &copy.drops[which.i()]);
                drop.value.SetText(&HSTRING::from(text.as_str())).map_err(w)?;
                let (back, ink) = if !on {
                    (&k.off_field, &k.off_text)
                } else if *open {
                    (&k.lit, &k.lit_text)
                } else {
                    (&k.field, &k.field_text)
                };
                drop.field.SetBackground(back).map_err(w)?;
                drop.value.SetForeground(ink).map_err(w)?;
                for line in &drop.arrow {
                    line.SetBackground(if *on { &k.arrow } else { &k.off_text }).map_err(w)?;
                }
                drop.etch.SetVisibility(if *on { Visibility::Collapsed } else { Visibility::Visible }).map_err(w)?;
                push(k, &drop.key, *open)?;
                // The arrow goes in with its key, a pixel down and to the right.
                drop.glyph.SetMargin(if *open { thickness(2.0, 2.0, 0.0, 0.0) } else { thickness(0.0, 0.0, 0.0, 0.0) }).map_err(w)?;
            }
            self.shown.borrow_mut()[which.i()] = now[which.i()].clone();
        }
        Ok(())
    }

    /// The console's colors (`green`), or the plastic: the beam goes across, if it's showing.
    fn scheme(&self, green: bool) -> R<()> {
        self.greened.store(green, Ordering::Relaxed);
        if self.popup.IsOpen().unwrap_or(false) { sweep(&self.clip, &self.beam, green) } else { settle(&self.clip, &self.beam, green) }
    }

    /// How its drop-downs are, for `command`.
    fn says(&self) -> String {
        let (c, shown) = (self.choosing.borrow(), self.shown.borrow());
        let lists: Vec<String> = Which::BOTH
            .iter()
            .map(|which| {
                let (this, (text, on, _)) = (&c[which.i()], &shown[which.i()]);
                let state = if this.open { format!("open, line {} lit", this.hot.map_or("none".into(), |h| h.to_string())) } else { "closed".into() };
                format!("{}: \"{text}\" ({}, {state}) of [{}]{}", which.name(), if *on { "can choose" } else { "nothing to choose" }, this.items.join(" | "), if this.pending.is_some() { ", just picked" } else { "" })
            })
            .collect();
        format!("pimpbox: {}; {} taller; {}", lists.join("; "), self.grown.get(), if self.greened.load(Ordering::Relaxed) { "green" } else { "plastic" })
    }
}

/// The tooltip.
pub(crate) struct Tooltip {
    pub(crate) popup: Popup,
    card: Rc<Card>,
    /// How ATTRACT is, as it was last said.
    attract_was: RefCell<String>,
    /// What its warning says, as it was last said: nothing while it isn't there.
    warned: RefCell<String>,
}

fn ms(n: i64) -> TimeSpan {
    TimeSpan { Duration: n * 10_000 }
}

/// Moves `o`'s `prop` evenly from one value to another, over as long as the beam takes.
fn run<T: Interface>(o: &T, prop: &str, frames: &[(f32, f32)]) -> R<()> {
    let o: CompositionObject = o.cast().map_err(w)?;
    let c = o.Compositor().map_err(w)?;
    let a = c.CreateScalarKeyFrameAnimation().map_err(w)?;
    let even = c.CreateLinearEasingFunction().map_err(w)?;
    for (at, value) in frames {
        a.InsertKeyFrameWithEasingFunction(*at, *value, &even).map_err(w)?;
    }
    a.SetDuration(ms(BEAM_MS)).map_err(w)?;
    o.StartAnimation(&HSTRING::from(prop), &a).map_err(w)
}

/// The beam goes across, left to right, and what's behind it is in the other scheme: the console's, or the plastic again.
fn sweep(clip: &InsetClip, beam: &UIElement, to_green: bool) -> R<()> {
    let wide = WIDTH as f32;
    let o: CompositionObject = clip.cast().map_err(w)?;
    o.StopAnimation(&HSTRING::from("LeftInset")).map_err(w)?;
    o.StopAnimation(&HSTRING::from("RightInset")).map_err(w)?;
    if to_green {
        // The upper copy's there from its left edge as far as the beam has got.
        clip.SetLeftInset(0.0).map_err(w)?;
        run(clip, "RightInset", &[(0.0, wide), (1.0, 0.0)])?;
    } else {
        // And it's gone from its left edge as far as the beam has got.
        clip.SetRightInset(0.0).map_err(w)?;
        run(clip, "LeftInset", &[(0.0, 0.0), (1.0, wide)])?;
    }
    let v = ElementCompositionPreview::GetElementVisual(beam).map_err(w)?;
    run(&v, "Translation.X", &[(0.0, -8.0), (1.0, wide - 8.0)])?;
    run(&v, "Opacity", &[(0.0, 1.0), (0.9, 1.0), (1.0, 0.0)])
}

/// As it is with nothing moving: all in one scheme or the other.
fn settle(clip: &InsetClip, beam: &UIElement, green: bool) -> R<()> {
    let o: CompositionObject = clip.cast().map_err(w)?;
    o.StopAnimation(&HSTRING::from("LeftInset")).map_err(w)?;
    o.StopAnimation(&HSTRING::from("RightInset")).map_err(w)?;
    clip.SetLeftInset(0.0).map_err(w)?;
    clip.SetRightInset(if green { 0.0 } else { WIDTH as f32 }).map_err(w)?;
    let v = ElementCompositionPreview::GetElementVisual(beam).map_err(w)?;
    v.StopAnimation(&HSTRING::from("Opacity")).map_err(w)?;
    v.SetOpacity(0.0).map_err(w)
}

/// The tooltip. `docked`: the one beside the console's display.
pub(crate) fn build(root: &XamlRoot, docked: bool) -> R<Tooltip> {
    let copies = [copy(&PLASTIC, docked)?, copy(&GREEN, docked)?];
    // The beam: a thin upright line of light, and a wider, fainter one round it.
    let line = Border::new().map_err(w)?;
    line.SetWidth(3.0).map_err(w)?;
    line.SetBackground(&brush(rgb(0xF0, 0xFF, 0xD0))?).map_err(w)?;
    let glow = Border::new().map_err(w)?;
    glow.SetWidth(16.0).map_err(w)?;
    glow.SetHorizontalAlignment(pms_xaml::HorizontalAlignment::Left).map_err(w)?;
    glow.SetBackground(&brush(Color { A: 0x50, R: 0x9B, G: 0xE4, B: 0x00 })?).map_err(w)?;
    glow.SetChild(&ui(&line)?).map_err(w)?;
    glow.SetIsHitTestVisible(false).map_err(w)?;
    let beam = ui(&glow)?;

    let layers = crate::stage::grid()?;
    layers.SetWidth(WIDTH).map_err(w)?;
    for layer in [&copies[0].whole, &copies[1].whole, &beam] {
        layers.Children().map_err(w)?.Append(layer).map_err(w)?;
    }
    let green = ElementCompositionPreview::GetElementVisual(&copies[1].whole).map_err(w)?;
    let clip = green.Compositor().and_then(|c| c.CreateInsetClip()).map_err(w)?;
    green.SetClip(&clip).map_err(w)?;
    ElementCompositionPreview::SetIsTranslationEnabled(&beam, true).map_err(w)?;
    ElementCompositionPreview::GetElementVisual(&beam).and_then(|v| v.Properties()).and_then(|p| p.InsertVector3(&HSTRING::from("Translation"), Vector3 { X: -8.0, Y: 0.0, Z: 0.0 })).map_err(w)?;
    settle(&clip, &beam, false)?;
    let (greened, console_on) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)));

    let el = ui(&layers)?;
    crate::remote::follow_pointer(&el)?;
    // The pointer on it, with the console on: the beam, once.
    if !docked {
        let (its_clip, its_beam, its_green, on) = (clip.clone(), beam.clone(), greened.clone(), console_on.clone());
        el.PointerEntered(&PointerEventHandler::new(move |_, _| crate::guard(|| {
            if on.load(Ordering::Relaxed) && !its_green.swap(true, Ordering::Relaxed) {
                let _ = sweep(&its_clip, &its_beam, true);
            }
            Ok(())
        })))
        .map_err(w)?;
    }
    let popup = Popup::new().map_err(w)?;
    popup.SetChild(&el).map_err(w)?;
    popup.SetShouldConstrainToRootBounds(false).map_err(w)?;
    popup.SetXamlRoot(root).map_err(w)?;
    // Put away, it's put away with its lists closed.
    popup
        .Closed(&EventHandler::<IInspectable>::new(move |_, _| crate::guard(|| {
            with_card(docked, Card::close_all);
            Ok(())
        })))
        .map_err(w)?;
    let card = Rc::new(Card {
        docked,
        popup: popup.clone(),
        copies,
        clip,
        beam,
        greened,
        console_on,
        choosing: Default::default(),
        told: Default::default(),
        // Nothing a field could say, so that the first time's painted.
        shown: RefCell::new([("\0".into(), true, true), ("\0".into(), true, true)]),
        grown: Cell::new(0.0),
    });
    CARDS.with_borrow_mut(|cards| cards[usize::from(docked)] = Rc::downgrade(&card));
    card.paint()?;
    Ok(Tooltip { popup, card, attract_was: Default::default(), warned: Default::default() })
}

impl Tooltip {
    /// What it says: the program and the game, how the console is, what to do, which video mode it's in, and the speed demo it's
    /// showing, if it is. `on`: the console's on. Switched off, it goes back to the plastic: with the beam, if it's there to be
    /// seen. A daemon from before there was more than POOM says no program. What the drop-downs list is `choices`'.
    pub(crate) fn say(&self, (program, game): (&str, &str), state: &str, help: &str, video: &str, showing: Option<&Showing>, on: bool) -> R<()> {
        let card = &self.card;
        let program = if program.is_empty() { POOM } else { program };
        *card.told.borrow_mut() = [program.to_string(), game.to_string()];
        for copy in &card.copies {
            copy.said.follow()?;
            copy.state.SetText(&HSTRING::from(state)).map_err(w)?;
            copy.help.SetText(&HSTRING::from(help)).map_err(w)?;
            copy.speedrun.SetVisibility(if showing.is_some() { Visibility::Visible } else { Visibility::Collapsed }).map_err(w)?;
            if let Some(s) = showing {
                copy.demo.SetText(&HSTRING::from(s.demo.to_uppercase())).map_err(w)?;
                copy.runner.SetText(&HSTRING::from(t::RUN_BY.with(&[("name", &s.runner.to_uppercase())]))).map_err(w)?;
                copy.demo_about.SetText(&HSTRING::from(s.about)).map_err(w)?;
            }
            for (light, (_, _, name)) in copy.lights.iter().zip(VIDEO) {
                light.SetBackground(&brush(if name == video { copy.look.led_on } else { copy.look.led_off })?).map_err(w)?;
            }
        }
        card.paint()?;
        card.console_on.store(on, Ordering::Relaxed);
        let open = self.popup.IsOpen().unwrap_or(false);
        if !on && card.greened.swap(false, Ordering::Relaxed) {
            if open {
                sweep(&card.clip, &card.beam, false)?;
            } else {
                settle(&card.clip, &card.beam, false)?;
            }
        } else if on && card.docked && open && !card.greened.swap(true, Ordering::Relaxed) {
            // Beside the display, it's the console being on that does it: but only once it's there to be seen.
            sweep(&card.clip, &card.beam, true)?;
        }
        Ok(())
    }

    /// What its drop-downs list, as the set's info says it (its `programs` and `games` lines, the daemon's `cartridges::lists`):
    /// the programs that have games here, and the games of the one that's in, each with where the one that's in is. A daemon
    /// from before them says nothing, and they're greyed out, saying what `say` was told.
    pub(crate) fn choices(&self, programs: &str, games: &str) -> R<()> {
        self.card.choices([programs, games])
    }

    /// What it says of ATTRACT, as the set has it (`on`, `off`, `played`, `picked`): its key's light lit while it's on, and
    /// beside it whether it's going round the games, or why it isn't. A daemon from before it says nothing, and there's no key.
    pub(crate) fn attract(&self, going: &str) -> R<()> {
        let said = match going {
            "on" => t::ATTRACT_GOING.t(),
            "played" => t::ATTRACT_PLAYED.t(),
            "picked" => t::ATTRACT_PICKED.t(),
            _ => t::ATTRACT_OFF.t(),
        };
        // Only when that's changed, or the language has.
        let now = format!("{going}\t{said}");
        if *self.attract_was.borrow() == now {
            return Ok(());
        }
        for copy in &self.card.copies {
            copy.attract.SetVisibility(if going.is_empty() { Visibility::Collapsed } else { Visibility::Visible }).map_err(w)?;
            copy.attract_light.SetBackground(&brush(if going == "on" { copy.look.led_on } else { copy.look.led_off })?).map_err(w)?;
            copy.attract_state.SetText(&HSTRING::from(said)).map_err(w)?;
        }
        *self.attract_was.borrow_mut() = now;
        Ok(())
    }

    /// Its warning, as the set's info says it (`rock_software`: ROCK draws in software because the graphics card's OpenGL fell
    /// over, since when, until when, and that the settings can try the card again, in the daemon's words): under how the console
    /// is, with its sign and heading over it. Nothing, and there's no warning: and from a daemon from before it.
    pub(crate) fn warn(&self, said: &str) -> R<()> {
        if *self.warned.borrow() == said {
            return Ok(());
        }
        for copy in &self.card.copies {
            copy.warning.SetVisibility(if said.is_empty() { Visibility::Collapsed } else { Visibility::Visible }).map_err(w)?;
            copy.warning_says.SetText(&HSTRING::from(said)).map_err(w)?;
        }
        *self.warned.borrow_mut() = said.to_string();
        Ok(())
    }
}

/// `pimpbox ...`: the card over the taskbar, worked without the pointer, for trying it (commands.rs's help says what each does).
pub(crate) fn command(args: &[String]) -> R<String> {
    let args = args.to_vec();
    crate::run_on_ui(move |_| by_hand(&args))?
}

/// `command`, on the UI thread.
fn by_hand(args: &[String]) -> R<String> {
    let arg = |i: usize| args.get(i).map(String::as_str);
    let which = |i: usize| match arg(i) {
        Some("program") => Ok(Which::Program),
        Some("game") => Ok(Which::Game),
        _ => Err("program or game?".to_string()),
    };
    let line = |i: usize| arg(i).and_then(|n| n.parse::<usize>().ok()).ok_or_else(|| "which line? 0 is the first".to_string());
    match arg(0) {
        Some("show") => {
            let set = arg(1).unwrap_or("TV");
            crate::remote::show_by_hand(set)?;
            return Ok(format!("pimpbox: the remote's up over `{set}`, and this card beside it while it's on the console's channel"));
        }
        Some("hide") => {
            crate::remote::close();
            return Ok("pimpbox: put away".into());
        }
        _ => {}
    }
    let card = CARDS.with_borrow(|cards| cards[0].upgrade()).ok_or("no card yet: `pimpbox show` first")?;
    match arg(0) {
        Some("open") => card.open(which(1)?)?,
        Some("close") => card.close_all()?,
        Some("hot") => card.hot(which(1)?, line(2)?)?,
        Some("pick") => card.choose(which(1)?, line(2)?)?,
        Some("green") => card.scheme(true)?,
        Some("plastic") => card.scheme(false)?,
        Some("state") => {}
        _ => return Err("pimpbox show [<tv>] | hide | open program|game | close | hot program|game <n> | pick program|game <n> | green | plastic | state".into()),
    }
    Ok(card.says())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_is_where_the_one_thats_in_is_and_what_it_lists() {
        assert_eq!(listed("1\tPOOM (ROOM)\tROCK"), (Some(1), vec!["POOM (ROOM)".to_string(), "ROCK".to_string()]));
        assert_eq!(listed("\tPOOM (ROOM)\tROCK"), (None, vec!["POOM (ROOM)".to_string(), "ROCK".to_string()]), "none of them in");
        assert_eq!(listed("2\tDoom II\tFreedoom: Phase 1"), (None, vec!["Doom II".to_string(), "Freedoom: Phase 1".to_string()]), "past the end is none");
        assert_eq!(listed(""), (None, vec![]), "a daemon from before says nothing");
        assert_eq!(listed(&format!("0{}", "\tWAD".repeat(100))).1.len(), MOST_LINES);
    }

    fn choosing(items: &[&str], picked: Option<usize>) -> Choosing {
        Choosing { items: items.iter().map(|s| s.to_string()).collect(), picked, ..Choosing::default() }
    }

    #[test]
    fn a_drop_down_with_one_to_choose_from_is_greyed_out_and_the_games_wait_for_their_program() {
        let told = ["POOM (ROOM)".to_string(), "DOOM II".to_string()];
        let mut c = [choosing(&["POOM (ROOM)", "ROCK"], Some(0)), choosing(&["Doom II", "Freedoom: Phase 1"], Some(1))];
        assert!(choosable(&c, Which::Program) && choosable(&c, Which::Game));
        assert_eq!((value(&c, &told, Which::Program), value(&c, &told, Which::Game)), ("POOM (ROOM)".into(), "FREEDOOM: PHASE 1".into()));
        // ROCK just picked: the games are POOM's still, and wait.
        c[0].pending = Some((1, Instant::now()));
        assert!(!choosable(&c, Which::Game));
        assert_eq!((value(&c, &told, Which::Program), value(&c, &told, Which::Game)), ("ROCK".into(), String::new()));
        // ROCK's in: its one game, and nothing to choose.
        let c = [choosing(&["POOM (ROOM)", "ROCK"], Some(1)), choosing(&["ROCK"], Some(0))];
        assert!(choosable(&c, Which::Program) && !choosable(&c, Which::Game));
        assert_eq!(value(&c, &told, Which::Game), "ROCK");
        // Only POOM, and one WAD: nothing to choose either way.
        let c = [choosing(&["POOM (ROOM)"], Some(0)), choosing(&["Doom II"], Some(0))];
        assert!(!choosable(&c, Which::Program) && !choosable(&c, Which::Game));
        // Nothing listed (no game, or a daemon from before): what it was told.
        let c = [choosing(&[], None), choosing(&[], None)];
        assert_eq!((value(&c, &told, Which::Program), value(&c, &told, Which::Game)), (told[0].clone(), told[1].clone()));
    }
}
