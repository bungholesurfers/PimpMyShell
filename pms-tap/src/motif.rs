//! THC's own window, beside a TV's remote while the TV's on channel 5, as the PIMPBOX's is beside it on the console's channel (and
//! the Media Pimper beside it, then): an X client of the box under THC's picture, a PC running PimpBSD and X, as Motif's window
//! manager (mwm) framed one on such a box in the early 2000s. Its one key crashes the box: FLIP BITS IN and a part of the box, a part
//! for each time it's up (pms's pimpcast.rs, `blank`). Pressed, the set's told (pms_screen's `Button::Crash`), and every set showing
//! THC, and the Media Pimper's picture of it, go down together.
//!
//! The look is mwm's and Motif's, matched to screenshots of both: mwm's resize frame round it, seven pixels,
//! raised, its eight pieces cut apart at the corners; its title bar, with the window menu's key at its left, the title in the middle,
//! and minimize and maximize at its right, each a raised piece of its own with its little raised mark; in the colors Open Motif's mwm
//! gave a window with the focus (CadetBlue, its shadows as Motif works them out, white words). Inside it, a Motif dialog in the
//! toolkit's own default colors (#c4c4c4, and its shadows): an icon and what the box is doing, a separator etched in, and the key, an
//! XmPushButton with its two-pixel shadows, mitered at the corners as Motif draws them, and round it the default button's frame, set
//! in. Pressed, its shadows swap and it fills with the arm color; while the box is down or booting it can't be pressed, and its words
//! are stippled, as Motif greys a key out. Every word of it is the set's (its screen's `info`, `thc` lines), in the daemon's [thc_box].
//!
//! Built once, with the remote, and kept: shown and hidden after that, its words changed only when the set's are. UI thread only.

use std::cell::RefCell;
use std::rc::{Rc, Weak};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use pms_screen::{Button, Status};
use pms_xaml::{Border, ColumnDefinition, FrameworkElement, Grid, GridLength, GridUnitType, HorizontalAlignment, ImageBrush, PointerEventHandler, Popup, SolidColorBrush, TextBlock, Thickness, UIElement, VerticalAlignment, Visibility, XamlRoot};
use windows::UI::Color;
use windows_core::{HSTRING, Interface};

use crate::commands::R;

const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color { A: 0xFF, R: r, G: g, B: b }
}

/// mwm's frame on the window with the focus, as Open Motif's mwm has it: CadetBlue, and the shadows Motif works out from it (read
/// off a screenshot of mwm's own); its title white.
const FRAME: Color = rgb(0x5F, 0x9E, 0xA0);
const FRAME_LIGHT: Color = rgb(0xB7, 0xD4, 0xD5);
const FRAME_DARK: Color = rgb(0x2F, 0x4F, 0x50);
const TITLE_TEXT: Color = rgb(0xFF, 0xFF, 0xFF);
/// A Motif client in the toolkit's own default: its background (#c4c4c4, as mwm's root menu has it), the shadows and the arm color
/// Motif works out from that, and black.
const FACE: Color = rgb(0xC4, 0xC4, 0xC4);
const LIGHT: Color = rgb(0xE6, 0xE6, 0xE6);
const DARK: Color = rgb(0x6C, 0x6C, 0x6C);
const ARM: Color = rgb(0xA7, 0xA7, 0xA7);
const INK: Color = rgb(0x00, 0x00, 0x00);

/// How wide it is: room for the longest of the key's words on one line, at the key's size.
pub(crate) const WIDTH: f64 = 248.0;
/// mwm's resize frame: two pixels of shadow outside, four of face, one inside; its title bar, and so its keys, this tall; and how
/// far along each side a corner piece reaches, the frame and the title bar together, as mwm has them.
const FRAME_WIDE: f64 = 7.0;
const TITLE_TALL: f64 = 17.0;
const CORNER: f64 = FRAME_WIDE + TITLE_TALL;
/// Round what's inside the dialog, as an XmMessageBox has it; and between the default button's frame and the key.
const MARGIN: f64 = 10.0;
const DEFAULT_GAP: f64 = 4.0;
/// Two lines of what it says of the box, at its size.
const TWO_LINES: f64 = 28.0;

/// The dialog's icon, ours: a chip, its pins, its notch, and a bolt that's flipped its bits, in Motif's two colors (`#` the ink).
const ICON: [&str; 24] = [
    ".......##..##..##..##..##.......",
    ".......##..##..##..##..##.......",
    ".......##..##..##..##..##.......",
    ".......##..##..##..##..##.......",
    "....################...#####....",
    "....###############..#######....",
    "....##############...#######....",
    "....#############...########....",
    "....############...#########....",
    ".....###########..##########....",
    "......########...###########....",
    ".......#######.......#######....",
    ".......###########...#######....",
    "......############..########....",
    ".....############..#########....",
    "....############..##########....",
    "....###########...##########....",
    "....###########..########..#....",
    "....##########...########..#....",
    "....##########..############....",
    ".......##..##..##..##..##.......",
    ".......##..##..##..##..##.......",
    ".......##..##..##..##..##.......",
    ".......##..##..##..##..##.......",
];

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

/// Its colors as brushes, made once with it: a press changes the key's colors, and this way that makes nothing.
#[derive(Clone)]
struct Inks {
    frame: SolidColorBrush,
    frame_light: SolidColorBrush,
    frame_dark: SolidColorBrush,
    face: SolidColorBrush,
    light: SolidColorBrush,
    dark: SolidColorBrush,
    arm: SolidColorBrush,
}

/// Motif's shadows, `thick` pixels of them round `child`: `first` above and left, `second` below and right, mitered as Motif draws
/// them (each ring a light pixel round a dark one, the light's taking the corners at the top right and the bottom left). The whole,
/// and each ring's two edges, outside in, for a press to swap.
fn shadows(first: &SolidColorBrush, second: &SolidColorBrush, thick: usize, child: &UIElement) -> R<(Border, Vec<(Border, Border)>)> {
    let mut inside = child.clone();
    let mut rings = Vec::new();
    for _ in 0..thick {
        let low = Border::new().map_err(w)?;
        low.SetBorderBrush(second).map_err(w)?;
        low.SetBorderThickness(thickness(0.0, 0.0, 1.0, 1.0)).map_err(w)?;
        low.SetChild(&inside).map_err(w)?;
        let high = Border::new().map_err(w)?;
        high.SetBorderBrush(first).map_err(w)?;
        high.SetBorderThickness(thickness(1.0, 1.0, 0.0, 0.0)).map_err(w)?;
        high.SetChild(&ui(&low)?).map_err(w)?;
        inside = ui(&high)?;
        rings.push((high, low));
    }
    rings.reverse();
    let whole = rings.first().map(|(high, _)| high.clone()).ok_or("no shadow")?;
    Ok((whole, rings))
}

/// `child` on a ground of `ground`, with room round it.
fn on(ground: &SolidColorBrush, padding: Thickness, child: &UIElement) -> R<Border> {
    let b = Border::new().map_err(w)?;
    b.SetBackground(ground).map_err(w)?;
    b.SetPadding(padding).map_err(w)?;
    b.SetChild(child).map_err(w)?;
    Ok(b)
}

fn words(size: f64, color: Color, bold: bool) -> R<TextBlock> {
    let t = TextBlock::new().map_err(w)?;
    t.SetFontSize(size).map_err(w)?;
    // Helvetica, as Motif's fonts were: Arial is its twin here.
    t.SetFontFamily(&crate::stage::font("Arial")?).map_err(w)?;
    t.SetForeground(&brush(color)?).map_err(w)?;
    if bold {
        t.SetFontWeight(windows::UI::Text::FontWeight { Weight: 700 }).map_err(w)?;
    }
    Ok(t)
}

/// A piece of mwm's frame or title bar: raised a pixel, on the frame's face, `wide` across (0: as wide as it's let be) and
/// `TITLE_TALL` down, with `mark` on it, if it has one.
fn piece(k: &Inks, wide: f64, mark: Option<&UIElement>) -> R<Border> {
    let face = Border::new().map_err(w)?;
    face.SetBackground(&k.frame).map_err(w)?;
    if let Some(mark) = mark {
        face.SetChild(mark).map_err(w)?;
    }
    let (b, _) = shadows(&k.frame_light, &k.frame_dark, 1, &ui(&face)?)?;
    if wide > 0.0 {
        b.SetWidth(wide).map_err(w)?;
    }
    b.SetHeight(TITLE_TALL).map_err(w)?;
    Ok(b)
}

/// The little raised mark on a title bar's key, `wide` by `tall`, so far in from its face's top left.
fn mark(k: &Inks, (wide, tall): (f64, f64), (x, y): (f64, f64)) -> R<UIElement> {
    let face = Border::new().map_err(w)?;
    face.SetBackground(&k.frame).map_err(w)?;
    let (b, _) = shadows(&k.frame_light, &k.frame_dark, 1, &ui(&face)?)?;
    b.SetWidth(wide).map_err(w)?;
    b.SetHeight(tall).map_err(w)?;
    b.SetHorizontalAlignment(HorizontalAlignment::Left).map_err(w)?;
    b.SetVerticalAlignment(VerticalAlignment::Top).map_err(w)?;
    b.SetMargin(thickness(x, y, 0.0, 0.0)).map_err(w)?;
    ui(&b)
}

/// Things side by side in `g`, a column each: as wide as each needs (`false`), or the room that's left (`true`).
fn columns(g: &Grid, items: &[(UIElement, bool)]) -> R<()> {
    for (i, (item, rest)) in items.iter().enumerate() {
        let column = ColumnDefinition::new().map_err(w)?;
        column.SetWidth(GridLength { Value: 1.0, GridUnitType: if *rest { GridUnitType::Star } else { GridUnitType::Auto } }).map_err(w)?;
        g.ColumnDefinitions().map_err(w)?.Append(&column).map_err(w)?;
        Grid::SetColumn(&item.cast::<FrameworkElement>().map_err(w)?, i as i32).map_err(w)?;
        g.Children().map_err(w)?.Append(item).map_err(w)?;
    }
    Ok(())
}

/// The title bar: the window menu's key, the title, minimize, maximize. Minimize puts the card away, the remote with it, as the
/// pointer leaving would; the others are there to be seen. The bar, and its title.
fn title_bar(k: &Inks) -> R<(UIElement, TextBlock)> {
    let title = words(11.0, TITLE_TEXT, false)?;
    title.SetHorizontalAlignment(HorizontalAlignment::Center).map_err(w)?;
    title.SetVerticalAlignment(VerticalAlignment::Center).map_err(w)?;
    title.SetTextTrimming(pms_xaml::TextTrimming::CharacterEllipsis).map_err(w)?;
    title.SetMargin(thickness(4.0, 0.0, 4.0, 1.0)).map_err(w)?;
    // Each mark where mwm has it on a key 17 across: in from the key's face (inside its shadow) by so much.
    let menu = piece(k, TITLE_TALL, Some(&mark(k, (9.0, 4.0), (3.0, 5.0))?))?;
    let name = piece(k, 0.0, Some(&ui(&title)?))?;
    let minimize = piece(k, TITLE_TALL, Some(&mark(k, (4.0, 4.0), (5.0, 5.0))?))?;
    let maximize = piece(k, TITLE_TALL, Some(&mark(k, (9.0, 9.0), (3.0, 3.0))?))?;
    ui(&minimize)?
        .PointerReleased(&PointerEventHandler::new(|_, _| crate::guard(|| {
            crate::remote::close();
            Ok(())
        })))
        .map_err(w)?;
    let bar = crate::stage::grid()?;
    columns(&bar, &[(ui(&menu)?, false), (ui(&name)?, true), (ui(&minimize)?, false), (ui(&maximize)?, false)])?;
    Ok((ui(&bar)?, title))
}

/// A cut across mwm's frame: which corner it's measured from, how far from there, how big, and its ink.
type Cut<'a> = (HorizontalAlignment, VerticalAlignment, (f64, f64), (f64, f64), &'a SolidColorBrush);

/// mwm's resize frame round `inside`: raised two pixels, its face, and set in a pixel at its inner edge; cut into its eight pieces
/// at the corners, each corner piece reaching `CORNER` along both sides, the cuts a dark pixel and a light one across the face, as
/// each piece's own shadow.
fn frame(k: &Inks, inside: &UIElement) -> R<UIElement> {
    let (edge, _) = shadows(&k.frame_dark, &k.frame_light, 1, inside)?;
    let face = on(&k.frame, thickness(4.0, 4.0, 4.0, 4.0), &ui(&edge)?)?;
    let (whole, _) = shadows(&k.frame_light, &k.frame_dark, 2, &ui(&face)?)?;
    let layers = crate::stage::grid()?;
    layers.Children().map_err(w)?.Append(&ui(&whole)?).map_err(w)?;
    let (left_, right_, top_, bottom_) = (HorizontalAlignment::Left, HorizontalAlignment::Right, VerticalAlignment::Top, VerticalAlignment::Bottom);
    // Each cut: which corner it's measured from, where (its margin from there), its size, and its ink.
    let (dark, light) = (&k.frame_dark, &k.frame_light);
    let cuts: [Cut; 16] = [
        // Along the top and the bottom: the corner piece's end, dark; the side piece's, light.
        (left_, top_, (CORNER - 1.0, 1.0), (1.0, 6.0), dark),
        (left_, top_, (CORNER, 1.0), (1.0, 6.0), light),
        (right_, top_, (CORNER, 1.0), (1.0, 6.0), dark),
        (right_, top_, (CORNER - 1.0, 1.0), (1.0, 6.0), light),
        (left_, bottom_, (CORNER - 1.0, 1.0), (1.0, 5.0), dark),
        (left_, bottom_, (CORNER, 1.0), (1.0, 6.0), light),
        (right_, bottom_, (CORNER, 1.0), (1.0, 5.0), dark),
        (right_, bottom_, (CORNER - 1.0, 1.0), (1.0, 6.0), light),
        // Down the sides.
        (left_, top_, (1.0, CORNER - 1.0), (6.0, 1.0), dark),
        (left_, top_, (1.0, CORNER), (6.0, 1.0), light),
        (right_, top_, (0.0, CORNER - 1.0), (6.0, 1.0), dark),
        (right_, top_, (1.0, CORNER), (6.0, 1.0), light),
        (left_, bottom_, (1.0, CORNER), (6.0, 1.0), dark),
        (left_, bottom_, (1.0, CORNER - 1.0), (6.0, 1.0), light),
        (right_, bottom_, (0.0, CORNER), (6.0, 1.0), dark),
        (right_, bottom_, (1.0, CORNER - 1.0), (6.0, 1.0), light),
    ];
    for (across, down, (x, y), (wide, tall), ink) in cuts {
        let cut = Border::new().map_err(w)?;
        cut.SetBackground(ink).map_err(w)?;
        cut.SetWidth(wide).map_err(w)?;
        cut.SetHeight(tall).map_err(w)?;
        cut.SetHorizontalAlignment(across).map_err(w)?;
        cut.SetVerticalAlignment(down).map_err(w)?;
        let (left, right) = if across == left_ { (x, 0.0) } else { (0.0, x) };
        let (top, bottom) = if down == top_ { (y, 0.0) } else { (0.0, y) };
        cut.SetMargin(thickness(left, top, right, bottom)).map_err(w)?;
        cut.SetIsHitTestVisible(false).map_err(w)?;
        layers.Children().map_err(w)?.Append(&ui(&cut)?).map_err(w)?;
    }
    ui(&layers)
}

/// A picture of ours, from rows of `#` (the ink) and anything else (clear), a pixel to a pixel.
fn picture(rows: &[&str], ink: Color) -> R<pms_xaml::Image> {
    let (wide, tall) = (rows[0].len(), rows.len());
    let mut px = vec![0u8; wide * tall * 4];
    for (y, row) in rows.iter().enumerate() {
        for (x, b) in row.bytes().enumerate() {
            if b == b'#' {
                px[(y * wide + x) * 4..][..4].copy_from_slice(&[ink.B, ink.G, ink.R, 0xFF]);
            }
        }
    }
    crate::screen::still_image(&px, (wide as u32, tall as u32), (wide as f64, tall as f64))
}

/// Motif's stipple, for words that can't be had: every other pixel of `ground`, the rest clear, laid over them, so that half their
/// pixels go. Big enough for any key's words; a ground drawn by XAML, so that it's cut to its place.
fn stipple(ground: Color) -> R<Border> {
    const SIDE: (usize, usize) = (WIDTH as usize, 48);
    let mut px = vec![0u8; SIDE.0 * SIDE.1 * 4];
    for y in 0..SIDE.1 {
        for x in (y % 2..SIDE.0).step_by(2) {
            px[(y * SIDE.0 + x) * 4..][..4].copy_from_slice(&[ground.B, ground.G, ground.R, 0xFF]);
        }
    }
    let bitmap = pms_xaml::WriteableBitmap::CreateInstanceWithDimensions(SIDE.0 as i32, SIDE.1 as i32).map_err(w)?;
    let bytes = bitmap.PixelBuffer().and_then(|b| b.cast::<windows::Win32::System::WinRT::IBufferByteAccess>()).map_err(w)?;
    let at = unsafe { bytes.Buffer() }.map_err(w)?;
    unsafe { std::slice::from_raw_parts_mut(at, px.len()) }.copy_from_slice(&px);
    bitmap.Invalidate().map_err(w)?;
    let fill = ImageBrush::new().map_err(w)?;
    fill.SetStretch(pms_xaml::Stretch::None).map_err(w)?;
    fill.SetAlignmentX(pms_xaml::AlignmentX::Left).map_err(w)?;
    fill.SetAlignmentY(pms_xaml::AlignmentY::Top).map_err(w)?;
    fill.SetImageSource(&bitmap.cast::<pms_xaml::ImageSource>().map_err(w)?).map_err(w)?;
    let veil = Border::new().map_err(w)?;
    veil.SetBackground(&fill).map_err(w)?;
    veil.SetIsHitTestVisible(false).map_err(w)?;
    veil.SetVisibility(Visibility::Collapsed).map_err(w)?;
    Ok(veil)
}

/// The key, all its parts: its shadows' rings (outside in), its face, and its words, with the stipple over them.
#[derive(Clone)]
struct Key {
    rings: Vec<(Border, Border)>,
    face: Border,
    inks: Inks,
}

impl Key {
    /// Armed (pressed, and not yet let go), its shadows swapped and its face the arm color; or not.
    fn arm(&self, armed: bool) -> R<()> {
        let k = &self.inks;
        let (high, low) = if armed { (&k.dark, &k.light) } else { (&k.light, &k.dark) };
        for (outer, inner) in &self.rings {
            outer.SetBorderBrush(high).map_err(w)?;
            inner.SetBorderBrush(low).map_err(w)?;
        }
        self.face.SetBackground(if armed { &k.arm } else { &k.face }).map_err(w)
    }
}

/// The key, an XmPushButton that's the default, with the default's frame set in round it: `label` its words, the stipple over them.
/// It answers the pointer as Motif's did: armed while it's pressed on it, let go of on it pressed, and nothing while it can't be
/// had (`pressable`). The whole, and the key.
fn crash_key(k: &Inks, label: &TextBlock, veil: &Border, pressable: &Arc<AtomicBool>) -> R<(UIElement, Key)> {
    let inside = crate::stage::grid()?;
    for part in [ui(label)?, ui(veil)?] {
        inside.Children().map_err(w)?.Append(&part).map_err(w)?;
    }
    let face = on(&k.face, thickness(9.0, 3.0, 9.0, 4.0), &ui(&inside)?)?;
    let (button, rings) = shadows(&k.light, &k.dark, 2, &ui(&face)?)?;
    let key = Key { rings, face, inks: k.clone() };
    let armed = Arc::new(AtomicBool::new(false));
    let el = ui(&button)?;
    let (down, can) = (key.clone(), pressable.clone());
    let is_armed = armed.clone();
    el.PointerPressed(&PointerEventHandler::new(move |_, _| crate::guard(|| {
        if can.load(Ordering::Relaxed) {
            is_armed.store(true, Ordering::Relaxed);
            let _ = down.arm(true);
        }
        Ok(())
    })))
    .map_err(w)?;
    let (up, can) = (key.clone(), pressable.clone());
    let was_armed = armed.clone();
    el.PointerReleased(&PointerEventHandler::new(move |_, _| crate::guard(|| {
        if was_armed.swap(false, Ordering::Relaxed) {
            let _ = up.arm(false);
            activate(&can);
        }
        Ok(())
    })))
    .map_err(w)?;
    let gone = key.clone();
    el.PointerExited(&PointerEventHandler::new(move |_, _| crate::guard(|| {
        if armed.swap(false, Ordering::Relaxed) {
            let _ = gone.arm(false);
        }
        Ok(())
    })))
    .map_err(w)?;
    let gap = on(&k.face, thickness(DEFAULT_GAP, DEFAULT_GAP, DEFAULT_GAP, DEFAULT_GAP), &el)?;
    let (default, _) = shadows(&k.dark, &k.light, 1, &ui(&gap)?)?;
    default.SetHorizontalAlignment(HorizontalAlignment::Center).map_err(w)?;
    Ok((ui(&default)?, key))
}

/// The key let go of, armed: the box goes down, if the set says it can. Not again until the set says it can (it can't till it's up).
fn activate(pressable: &AtomicBool) {
    if pressable.swap(false, Ordering::Relaxed) {
        crate::remote::pressed_from(Button::Crash, false);
    }
}

/// What the set says for the card: its title, how the box is, the key's words and whether it can be pressed. None from a set
/// that says nothing of it: not on THC, or a daemon from before it.
#[derive(Clone, PartialEq, Debug, Default)]
struct Said {
    title: String,
    state: String,
    key: String,
    pressable: bool,
}

fn read(info: &str) -> Option<Said> {
    let line = |what: &str| info.lines().filter_map(|l| l.strip_prefix("thc\t")).find_map(|l| l.strip_prefix(what).and_then(|r| r.strip_prefix('\t')));
    let (pressable, key) = line("key")?.split_once('\t')?;
    Some(Said { title: line("title").unwrap_or_default().to_string(), state: line("state").unwrap_or_default().to_string(), key: key.to_string(), pressable: pressable == "1" })
}

/// The card.
pub(crate) struct Card {
    pub(crate) popup: Popup,
    title: TextBlock,
    message: TextBlock,
    label: TextBlock,
    veil: Border,
    key: Key,
    pressable: Arc<AtomicBool>,
    /// What it says, as it was last shown; and where it was put, as it was last.
    shown: RefCell<Said>,
    at: std::cell::Cell<(f64, f64)>,
}

thread_local! {
    /// The card there is, for `command`.
    static CARD: RefCell<Weak<Card>> = const { RefCell::new(Weak::new()) };
}

/// The card, built once with the remote over the taskbar, and hidden.
pub(crate) fn build(root: &XamlRoot) -> R<Rc<Card>> {
    let k = Inks { frame: brush(FRAME)?, frame_light: brush(FRAME_LIGHT)?, frame_dark: brush(FRAME_DARK)?, face: brush(FACE)?, light: brush(LIGHT)?, dark: brush(DARK)?, arm: brush(ARM)? };
    let (bar, title) = title_bar(&k)?;

    // The dialog: its icon and what's said beside it; the separator, etched in; and the key.
    let icon = picture(&ICON, INK)?;
    icon.SetVerticalAlignment(VerticalAlignment::Center).map_err(w)?;
    let message = words(12.0, INK, false)?;
    message.SetTextWrapping(pms_xaml::TextWrapping::Wrap).map_err(w)?;
    message.SetVerticalAlignment(VerticalAlignment::Center).map_err(w)?;
    message.SetMargin(thickness(MARGIN, 0.0, 0.0, 0.0)).map_err(w)?;
    let said = crate::stage::grid()?;
    said.SetMargin(thickness(MARGIN, MARGIN + 2.0, MARGIN, MARGIN)).map_err(w)?;
    // Two lines' room, whatever it says: going down takes two, and the card isn't to jump when it does.
    said.SetMinHeight(TWO_LINES).map_err(w)?;
    columns(&said, &[(ui(&icon)?, false), (ui(&message)?, true)])?;
    let separator = crate::stage::stack_panel()?;
    for ink in [&k.dark, &k.light] {
        let line = Border::new().map_err(w)?;
        line.SetHeight(1.0).map_err(w)?;
        line.SetBackground(ink).map_err(w)?;
        separator.Children().map_err(w)?.Append(&ui(&line)?).map_err(w)?;
    }
    let label = words(11.0, INK, true)?;
    label.SetTextAlignment(pms_xaml::TextAlignment::Center).map_err(w)?;
    label.SetTextWrapping(pms_xaml::TextWrapping::Wrap).map_err(w)?;
    label.SetMaxWidth(WIDTH - 2.0 * (FRAME_WIDE + 1.0 + MARGIN + 1.0 + DEFAULT_GAP + 2.0 + 9.0)).map_err(w)?;
    let veil = stipple(FACE)?;
    let pressable = Arc::new(AtomicBool::new(false));
    let (key_whole, key) = crash_key(&k, &label, &veil, &pressable)?;
    key_whole.cast::<FrameworkElement>().map_err(w)?.SetMargin(thickness(MARGIN, MARGIN - 2.0, MARGIN, MARGIN - 2.0)).map_err(w)?;
    let dialog = crate::stage::stack_panel()?;
    for part in [ui(&said)?, ui(&separator)?, key_whole] {
        dialog.Children().map_err(w)?.Append(&part).map_err(w)?;
    }
    // The client's own shadow, a pixel, inside mwm's frame.
    let client = on(&k.face, thickness(0.0, 0.0, 0.0, 0.0), &ui(&dialog)?)?;
    let (client, _) = shadows(&k.light, &k.dark, 1, &ui(&client)?)?;
    let window = crate::stage::stack_panel()?;
    for part in [bar, ui(&client)?] {
        window.Children().map_err(w)?.Append(&part).map_err(w)?;
    }
    let whole = frame(&k, &ui(&window)?)?;
    whole.cast::<FrameworkElement>().map_err(w)?.SetWidth(WIDTH).map_err(w)?;
    crate::remote::follow_pointer(&whole)?;
    let popup = Popup::new().map_err(w)?;
    popup.SetChild(&whole).map_err(w)?;
    popup.SetShouldConstrainToRootBounds(false).map_err(w)?;
    popup.SetXamlRoot(root).map_err(w)?;
    let card = Rc::new(Card { popup, title, message, label, veil, key, pressable, shown: RefCell::new(Said::default()), at: std::cell::Cell::new((f64::NAN, f64::NAN)) });
    CARD.with_borrow_mut(|c| *c = Rc::downgrade(&card));
    Ok(card)
}

/// Sets `t`'s words, if they aren't what it says already: a new text is a new layout of the taskbar's XAML.
fn say(t: &TextBlock, words: &str) -> R<()> {
    if t.Text().map_err(w)? != *words {
        t.SetText(&HSTRING::from(words)).map_err(w)?;
    }
    Ok(())
}

impl Card {
    /// Shown beside the remote, for the set it's up for, while that set's on THC (`status`, `info`: what the set says); hidden
    /// otherwise. `up`: the remote's up. `placed` is where the remote went (its left, its bottom, the room across), `remote` how
    /// wide it is.
    pub(crate) fn follow(&self, status: &Status, info: &str, up: bool, placed: (f64, f64, f64), remote: f64) -> R<()> {
        let said = read(info).filter(|_| up && status.tv_on && status.channel == 5);
        let Some(said) = said else {
            return self.hide();
        };
        self.show_words(&said)?;
        let child = self.popup.Child().map_err(w)?.cast::<FrameworkElement>().map_err(w)?;
        child.Measure(windows::Foundation::Size { Width: f32::INFINITY, Height: f32::INFINITY }).map_err(w)?;
        let tall = f64::from(child.DesiredSize().map_err(w)?.Height);
        let (left, bottom, room) = placed;
        // Only where it's moved: the remote looks at its set twice a second, and this is the taskbar's own thread.
        let at = (crate::remote::beside(left, remote, WIDTH, room).floor(), crate::remote::above(bottom, tall));
        if self.at.replace(at) != at {
            self.popup.SetHorizontalOffset(at.0).map_err(w)?;
            self.popup.SetVerticalOffset(at.1).map_err(w)?;
        }
        if !self.popup.IsOpen().unwrap_or(false) {
            self.popup.SetIsOpen(true).map_err(w)?;
            crate::remote::float_popups();
        }
        Ok(())
    }

    /// What the set says, shown: only what's changed.
    fn show_words(&self, said: &Said) -> R<()> {
        if *self.shown.borrow() == *said {
            return Ok(());
        }
        say(&self.title, &said.title)?;
        say(&self.message, &said.state)?;
        say(&self.label, &said.key)?;
        self.veil.SetVisibility(if said.pressable { Visibility::Collapsed } else { Visibility::Visible }).map_err(w)?;
        // A key that's armed stays so, if it can still be had; one that can't isn't.
        if !said.pressable {
            self.key.arm(false)?;
        }
        self.pressable.store(said.pressable, Ordering::Relaxed);
        *self.shown.borrow_mut() = said.clone();
        Ok(())
    }

    /// Hidden, its key let go of; nothing at all if it's hidden already, as it is twice a second on every other channel.
    pub(crate) fn hide(&self) -> R<()> {
        if !self.popup.IsOpen().unwrap_or(false) {
            return Ok(());
        }
        self.popup.SetIsOpen(false).map_err(w)?;
        self.key.arm(false)
    }

    /// For reset/detach: hidden, and nothing more to be done with it.
    pub(crate) fn off(&self) {
        let _ = self.hide();
        CARD.with_borrow_mut(|c| *c = Weak::new());
    }

    /// For `command`: what it is and says.
    fn says(&self) -> String {
        let s = self.shown.borrow();
        format!("motif: {}; title \"{}\"; \"{}\"; key \"{}\" ({})", if self.popup.IsOpen().unwrap_or(false) { "up" } else { "hidden" }, s.title, s.state, s.key, if self.pressable.load(Ordering::Relaxed) { "can be pressed" } else { "can't be pressed now" })
    }
}

/// `motif ...`: the card beside the remote, worked without the pointer, for trying it (commands.rs's help says what each does).
pub(crate) fn command(args: &[String]) -> R<String> {
    let args = args.to_vec();
    crate::run_on_ui(move |_| by_hand(&args))?
}

/// `command`, on the UI thread.
fn by_hand(args: &[String]) -> R<String> {
    let card = || CARD.with_borrow(Weak::upgrade).ok_or_else(|| "no card yet: `motif show` first".to_string());
    match args.first().map(String::as_str) {
        Some("show") => {
            let set = args.get(1).map_or("TV", String::as_str);
            // On THC, for its card to be there: the set's asked for it, if it isn't, and the remote opens once it's had a moment.
            if crate::screen::status(set).is_some_and(|s| s.channel != 5) {
                crate::screen::tune(set, 5);
            }
            crate::remote::show_by_hand(set)?;
            return Ok(format!("motif: the remote's up over `{set}`, and this card beside it once it's on THC"));
        }
        Some("hide") => {
            crate::remote::close();
            return Ok("motif: put away".into());
        }
        Some("press") => {
            let card = card()?;
            if !card.pressable.load(Ordering::Relaxed) || !card.popup.IsOpen().unwrap_or(false) {
                return Ok(format!("{}: nothing happens", card.says()));
            }
            // Pressed, held a moment as a click would be, and let go of on it.
            card.key.arm(true)?;
            crate::later::after(Duration::from_millis(150), || {
                crate::meters::on_ui(|| {
                    if let Some(card) = CARD.with_borrow(Weak::upgrade) {
                        let _ = card.key.arm(false);
                        activate(&card.pressable);
                    }
                })
            });
            return Ok(format!("{}: pressed", card.says()));
        }
        Some("arm") => card()?.key.arm(true)?,
        Some("disarm") => card()?.key.arm(false)?,
        Some("state") => {}
        _ => return Err("motif show [<tv>] | hide | press | arm | disarm | state".into()),
    }
    Ok(card()?.says())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_set_says_for_the_card_is_read() {
        let info = "alone\t0\nthc\ttitle\txbitflip - pimpstar.thehood\nthc\tstate\tpimpstar.thehood is up.\nthc\tkey\t1\tFLIP BITS IN THE GART\npimper\ttitle\tMedia Pimper\n";
        assert_eq!(read(info), Some(Said { title: "xbitflip - pimpstar.thehood".into(), state: "pimpstar.thehood is up.".into(), key: "FLIP BITS IN THE GART".into(), pressable: true }));
        let down = read("thc\tkey\t0\tFLIP BITS IN THE GART\n").unwrap();
        assert!(!down.pressable && down.key == "FLIP BITS IN THE GART" && down.title.is_empty());
        assert_eq!(read("pimper\ttitle\tMedia Pimper\n"), None, "not on THC, or a daemon from before: no card");
        assert_eq!(read("thc\tkeyboard\t1\tno\n"), None, "a whole name, not the start of one");
    }

    #[test]
    fn its_pictures_are_one_width_all_the_way_down() {
        assert!(ICON.iter().all(|r| r.len() == ICON[0].len()));
    }

    #[test]
    fn the_longest_key_fits_inside_the_frame() {
        // The key's words' room, inside the frame, the dialog's margins, the default's frame and gap, and the key's own shadow and
        // padding: wide enough for the longest English blank at 11 px, bold (about 172 px).
        let room = WIDTH - 2.0 * (FRAME_WIDE + 1.0 + MARGIN + 1.0 + DEFAULT_GAP + 2.0 + 9.0);
        assert!(room >= 172.0, "{room}");
    }
}
