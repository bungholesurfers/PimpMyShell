//! The Media Pimper: the card beside a TV's remote while the TV's on, whatever channel it's on, as the PIMPBOX's and Number One's
//! are beside theirs on their channels (and it beside them, then). It plays the channel's whole programme as a media player of the
//! day played a TV tuner card's video, or, on the console's channel, a capture card's component input: one card for every channel,
//! as it's one PC watching whichever, and following the set as it goes from one to the next. Its window is in the remote's plastic: a title bar
//! (what's on, as a clip), a row of menus, an address bar (the tuner card the feed comes in on), the picture, a seek bar (a live
//! feed's, which nothing seeks), the keys to play, pause and stop it, and a status bar saying what it's doing, at what bit rate, and
//! that it's live. Every word of it is the set's (its screen's `info`, `pimper` lines), so it's in the language of the daemon's
//! [pimper] (and the clip in [thc]'s or [money]'s).
//!
//! The picture is a feed (pms's crate::feed: FEED_W by FEED_H, the whole of each line as a tuner card captured it, its pixels
//! NTSC's narrow ones), drawn by the daemon (pimpcast/feed.rs, money/feed.rs, and crate::feed's signal) in step with the set's own
//! picture, and shown here at 4:3 (`VIDEO`), scaled smoothly, as a capture card's player showed it; presented straight to a surface
//! of its own, which the screen offers as
//! its bigger picture (`offer_preview`) and which is shown here on a sprite: nothing here runs for any frame of it, and it costs
//! the taskbar no frame of XAML. It's asked for only while the card's up, and every half second while it is (`Screen::watch`), so
//! that the daemon draws it only then, and stops if this TAP goes; the sprite lets go of the surface when it closes.
//!
//! Its View menu really opens, as the day's menus did: a raised drop-down under its title, the title set in while it's open, the
//! signal that's on marked, the one under the pointer navy with white words. What's picked goes to the set (its screen's
//! `ask_signal`), whose feed takes it at once and the settings when the daemon next looks (pms's feed/analog.rs); and what's on comes
//! back in the set's words (`pimper\tview`). On the console's channel, which comes in on a component cable (`pimper\tinput`), none
//! of them applies, and they're grayed out, as a menu's items that can't be had were.
//!
//! The pin on its title bar, and its maximize key, have it stay: in a window of its own, which is another program's (pms-twaterama's
//! pimper.rs), started by the daemon where this card was. While there's one for a set, its card stays away
//! (`crate::screen::in_a_window`).
//!
//! Built once, the first time it's wanted, and kept: shown and hidden after that, never built again, the menu's list too (its lines
//! made as the set first names them, and kept). UI thread only.

use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use pms_xaml::{Border, Canvas, ColumnDefinition, ElementCompositionPreview, FrameworkElement, GradientStop, Grid, GridLength, GridUnitType, HorizontalAlignment, LinearGradientBrush, Orientation, PointerEventHandler, Popup, SolidColorBrush, TappedEventHandler, TextBlock, Thickness, UIElement, VerticalAlignment, Visibility, XamlRoot};
use windows::Foundation::Point;
use windows::UI::Color;
use windows::UI::Composition::{CompositionBitmapInterpolationMode, CompositionBrush, SpriteVisual, Visual};
use windows_core::{HSTRING, Interface};

use crate::commands::R;

const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color { A: 0xFF, R: r, G: g, B: b }
}

const FACE: Color = rgb(0xC0, 0xC0, 0xC0);
const LIGHT: Color = rgb(0xFF, 0xFF, 0xFF);
const SHADE: Color = rgb(0x80, 0x80, 0x80);
const DARK: Color = rgb(0x00, 0x00, 0x00);
const TITLE: Color = rgb(0x00, 0x00, 0x80);
const TITLE_END: Color = rgb(0x10, 0x84, 0xD0);
const NOTE: Color = rgb(0x40, 0xFF, 0x60);

/// What's asked of the set: the feed at its own size, the capture's (pms's crate::feed's FEED_W by FEED_H).
const FEED: (u32, u32) = (720, 480);
/// The picture, in DIPs: the capture at 4:3, as its player showed it, its 720 samples a line the 640 a 4:3 picture is across
/// (its lines one to one at 100%).
const VIDEO: (f64, f64) = (FEED.1 as f64 * 4.0 / 3.0, FEED.1 as f64);
/// How wide the whole window is: the picture, its sunken edge, the room round it and the window's own edge.
pub(crate) const WIDTH: f64 = VIDEO.0 + 4.0 + 8.0 + 4.0;
/// How soon after it opens the card looks for the picture again, beyond the remote's own looks: the daemon makes the surface in
/// a moment, and half a second of a black picture is long.
const SOON: [u64; 3] = [120, 300, 700];

struct Card {
    popup: Popup,
    title: TextBlock,
    menus: Vec<TextBlock>,
    /// The address bar's name, and what's in it: where the feed comes in.
    address_name: TextBlock,
    address: TextBlock,
    /// Where the picture's sprite hangs, and the words over it while there's no picture.
    host: Border,
    note: TextBlock,
    state: TextBlock,
    rate: TextBlock,
    time: TextBlock,
    sprite: Option<SpriteVisual>,
    /// The offer of the picture that's on the sprite (0: none).
    shown: u64,
    /// The set it's for.
    source: String,
    /// Its View menu.
    view: Menu,
}

/// The View menu: its title in the menu bar (its edge, set in while it's open), its list on the layer over the window, and that
/// list's lines; which line's lit, which is on, and whether any can be had.
struct Menu {
    title: (Border, Border),
    over: Canvas,
    list: Border,
    lines: pms_xaml::StackPanel,
    items: Vec<Line>,
    open: bool,
    hot: Option<usize>,
    /// The one that's on, as the set says, and one picked here that the set hasn't said yet (and when).
    on: usize,
    picked: Option<(usize, std::time::Instant)>,
    /// Not on the component input.
    enabled: bool,
    inks: Inks,
}

/// A line of the menu's list: its ground, its mark (the one that's on), its words, and their shadow, for when it's grayed out.
struct Line {
    ground: Border,
    mark: TextBlock,
    words: TextBlock,
    shadow: TextBlock,
    /// As it was last painted: lit, marked, enabled.
    painted: Cell<Option<(bool, bool, bool)>>,
}

/// The menu's brushes, made once.
struct Inks {
    face: SolidColorBrush,
    navy: SolidColorBrush,
    dark: SolidColorBrush,
    light: SolidColorBrush,
    shade: SolidColorBrush,
    clear: SolidColorBrush,
}

thread_local! {
    static CARD: RefCell<Option<Card>> = const { RefCell::new(None) };
    /// Stopped or paused with its keys: the picture isn't asked for until play's pressed (or the card closes).
    static HELD: Cell<Option<bool>> = const { Cell::new(None) };
    /// Up by `pimper show`, not by a remote: it stays until `pimper hide`.
    static PINNED: Cell<bool> = const { Cell::new(false) };
    /// The pointer's on a key that keeps it: the status bar says what that does.
    static HINTING: Cell<bool> = const { Cell::new(false) };
    /// It's on hydraulics (pms's shop), as the set last said.
    static HYDRAULICS: Cell<bool> = const { Cell::new(false) };
}

/// Which time it's been opened: a look for its picture from an older opening lets it be.
static OPENED: AtomicU32 = AtomicU32::new(0);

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

/// The two-tone raised edge of the day's windows and buttons, on the face's gray.
fn raised(child: &UIElement) -> R<(Border, [Border; 4])> {
    let face = Border::new().map_err(w)?;
    face.SetBackground(&brush(FACE)?).map_err(w)?;
    face.SetChild(child).map_err(w)?;
    let (shade, light) = edge(LIGHT, SHADE, &ui(&face)?)?;
    let (outer, top) = edge(FACE, DARK, &ui(&shade)?)?;
    Ok((outer.clone(), [outer, top, shade, light]))
}

/// The same edge the other way in: a thing set into the panel.
fn sunken(child: &UIElement) -> R<Border> {
    let (inner, _) = edge(DARK, FACE, child)?;
    let (outer, _) = edge(SHADE, LIGHT, &ui(&inner)?)?;
    Ok(outer)
}

fn set_edge(parts: &[Border; 4], pushed: bool) -> R<()> {
    let [outer, top, shade, light] = parts;
    let (o, t, s, l) = if pushed { (LIGHT, DARK, FACE, SHADE) } else { (DARK, FACE, SHADE, LIGHT) };
    outer.SetBorderBrush(&brush(o)?).map_err(w)?;
    top.SetBorderBrush(&brush(t)?).map_err(w)?;
    shade.SetBorderBrush(&brush(s)?).map_err(w)?;
    light.SetBorderBrush(&brush(l)?).map_err(w)
}

/// A little picture of the day's, drawn here: `#` the ink, `w` white, `g` the face's gray, `s` its shadow, `b` blue, `y` yellow,
/// anything else clear. `dim`: grayed out, as a key that does nothing was, its ink the shadow over a white copy of itself a pixel
/// down and right.
fn art(rows: &[&str], dim: bool) -> R<pms_xaml::Image> {
    let (wide, tall) = (rows[0].len() + usize::from(dim), rows.len() + usize::from(dim));
    let mut px = vec![0u8; wide * tall * 4];
    let mut put = |x: usize, y: usize, c: Color| px[(y * wide + x) * 4..][..4].copy_from_slice(&[c.B, c.G, c.R, 0xFF]);
    let ink = |b: u8| match b {
        b'#' => Some(DARK),
        b'w' => Some(LIGHT),
        b'g' => Some(FACE),
        b's' => Some(SHADE),
        b'b' => Some(rgb(0x18, 0x48, 0xC8)),
        b'y' => Some(rgb(0xFF, 0xE0, 0x30)),
        _ => None,
    };
    if dim {
        for (y, row) in rows.iter().enumerate() {
            for (x, b) in row.bytes().enumerate() {
                if ink(b).is_some() {
                    put(x + 1, y + 1, LIGHT);
                }
            }
        }
    }
    for (y, row) in rows.iter().enumerate() {
        for (x, b) in row.bytes().enumerate() {
            if let Some(c) = ink(b) {
                put(x, y, if dim { SHADE } else { c });
            }
        }
    }
    crate::screen::still_image(&px, (wide as u32, tall as u32), (wide as f64, tall as f64))
}

const PLAY: [&str; 9] = ["#....", "##...", "###..", "####.", "#####", "####.", "###..", "##...", "#...."];
const PAUSE: [&str; 9] = ["##.##", "##.##", "##.##", "##.##", "##.##", "##.##", "##.##", "##.##", "##.##"];
const STOP: [&str; 7] = ["#######", "#######", "#######", "#######", "#######", "#######", "#######"];
const SKIP_BACK: [&str; 7] = ["#...#...#", "#..##..##", "#.###.###", "#########", "#.###.###", "#..##..##", "#...#...#"];
const REWIND: [&str; 7] = ["...#...#", "..##..##", ".###.###", "########", ".###.###", "..##..##", "...#...#"];
const FORWARD: [&str; 7] = ["#...#...", "##..##..", "###.###.", "########", "###.###.", "##..##..", "#...#..."];
const SKIP_ON: [&str; 7] = ["#...#...#", "##..##..#", "###.###.#", "#########", "###.###.#", "##..##..#", "#...#...#"];
const SPEAKER: [&str; 7] = ["...#....", "..##..#.", "####...#", "####.#.#", "####...#", "..##..#.", "...#...."];
/// A pushpin, lying down as one not pushed in was drawn. (Pushed in, it's the window's: pms-twaterama's pimper.rs.)
const PIN: [&str; 7] = [".....#...", ".....####", ".....#..#", "######..#", ".....####", ".....####", ".....#..."];
const MINIMIZE: [&str; 7] = ["......", "......", "......", "......", "......", "######", "######"];
const MAXIMIZE: [&str; 9] = ["#########", "#########", "#.......#", "#.......#", "#.......#", "#.......#", "#.......#", "#.......#", "#########"];
const CLOSE: [&str; 7] = ["##....##", ".##..##.", "..####..", "...##...", "..####..", ".##..##.", "##....##"];
/// A drop-down's arrow.
const DROP: [&str; 4] = ["#######", ".#####.", "..###..", "...#..."];
/// Its icon: a little TV, the sun on it.
const ICON: [&str; 13] = [
    "..#.....#.....",
    "...#...#......",
    "....#.#.......",
    "##############",
    "#ssssssssssss#",
    "#sbbbbbbbbbbg#",
    "#sbbbbyybbbbg#",
    "#sbbbyyyybbbg#",
    "#sbbbbyybbbbg#",
    "#sbbbbbbbbbbg#",
    "#sggggggggggg#",
    "##############",
    ".##........##.",
];

/// A key with a picture on it, `width` by `tall` with its raised edge (two pixels each side), which goes in when it's pressed, and
/// does `then` if there's anything for it to do. The face inside the edge is the key's size less those four, the picture whole in
/// the middle of it. (The title bar's keys were made 16 tall round a face 18 tall, so the bottom of each picture was cut off: the
/// maximize box had no bottom, the minimize bar one of its two rows, and the X its last.)
fn key(picture: &[&str], dim: bool, (width, tall): (f64, f64), then: Option<fn()>) -> R<Border> {
    let image = art(picture, dim)?;
    image.SetHorizontalAlignment(HorizontalAlignment::Center).map_err(w)?;
    image.SetVerticalAlignment(VerticalAlignment::Center).map_err(w)?;
    let padded = Border::new().map_err(w)?;
    padded.SetWidth(width - 4.0).map_err(w)?;
    padded.SetHeight(tall - 4.0).map_err(w)?;
    padded.SetChild(&ui(&image)?).map_err(w)?;
    let (b, parts) = raised(&ui(&padded)?)?;
    b.SetMargin(thickness(0.0, 0.0, 1.0, 0.0)).map_err(w)?;
    if let Some(then) = then {
        let el = ui(&b)?;
        let down = parts.clone();
        el.PointerPressed(&PointerEventHandler::new(move |_, _| crate::guard(|| {
            let _ = set_edge(&down, true);
            Ok(())
        })))
        .map_err(w)?;
        for release in [true, false] {
            let up = parts.clone();
            let handler = PointerEventHandler::new(move |_, _| crate::guard(|| {
                let _ = set_edge(&up, false);
                Ok(())
            }));
            if release {
                el.PointerReleased(&handler).map_err(w)?;
            } else {
                el.PointerExited(&handler).map_err(w)?;
            }
        }
        el.Tapped(&TappedEventHandler::new(move |_, _| crate::guard(|| {
            then();
            Ok(())
        })))
        .map_err(w)?;
    }
    Ok(b)
}

/// A row of things, side by side.
fn row(items: &[UIElement]) -> R<pms_xaml::StackPanel> {
    let r = crate::stage::stack_panel()?;
    r.SetOrientation(Orientation::Horizontal).map_err(w)?;
    for item in items {
        r.Children().map_err(w)?.Append(item).map_err(w)?;
    }
    Ok(r)
}

/// Things side by side in `g`, a column each: as wide as each needs (`false`), or the room that's left (`true`).
fn side_by_side(g: &Grid, items: &[(UIElement, bool)]) -> R<()> {
    for (i, (item, rest)) in items.iter().enumerate() {
        let column = ColumnDefinition::new().map_err(w)?;
        column.SetWidth(GridLength { Value: 1.0, GridUnitType: if *rest { GridUnitType::Star } else { GridUnitType::Auto } }).map_err(w)?;
        g.ColumnDefinitions().map_err(w)?.Append(&column).map_err(w)?;
        Grid::SetColumn(&item.cast::<FrameworkElement>().map_err(w)?, i as i32).map_err(w)?;
        g.Children().map_err(w)?.Append(item).map_err(w)?;
    }
    Ok(())
}

/// A panel of the status bar, so wide, set in.
fn status_panel(width: f64) -> R<(UIElement, TextBlock)> {
    let words = label("", 11.0, DARK)?;
    words.SetTextTrimming(pms_xaml::TextTrimming::CharacterEllipsis).map_err(w)?;
    let inside = Border::new().map_err(w)?;
    inside.SetPadding(thickness(3.0, 1.0, 3.0, 1.0)).map_err(w)?;
    inside.SetWidth(width).map_err(w)?;
    inside.SetChild(&ui(&words)?).map_err(w)?;
    let panel = sunken(&ui(&inside)?)?;
    panel.SetMargin(thickness(0.0, 0.0, 2.0, 0.0)).map_err(w)?;
    Ok((ui(&panel)?, words))
}

fn build(root: &XamlRoot) -> R<Card> {
    // The title bar: its icon, its title, and the window's three keys at its right.
    let title = label("", 11.0, LIGHT)?;
    title.SetFontWeight(windows::UI::Text::FontWeight { Weight: 700 }).map_err(w)?;
    title.SetVerticalAlignment(VerticalAlignment::Center).map_err(w)?;
    title.SetMargin(thickness(4.0, 0.0, 0.0, 0.0)).map_err(w)?;
    let icon = art(&ICON, false)?;
    icon.SetVerticalAlignment(VerticalAlignment::Center).map_err(w)?;
    let named = row(&[ui(&icon)?, ui(&title)?])?;
    named.SetHorizontalAlignment(HorizontalAlignment::Left).map_err(w)?;
    let mut caption = Vec::new();
    // As Windows 9x had them: 16 by 14, minimize and maximize side by side, and two pixels between those and close. The pin before
    // them, by itself. It and maximize keep it, in a window of its own; and say so in the status bar while the pointer's on them.
    for (picture, then, gap, keeps) in [(&PIN[..], pinned as fn(), 2.0, true), (&MINIMIZE[..], closed as fn(), 0.0, false), (&MAXIMIZE[..], pinned as fn(), 2.0, true), (&CLOSE[..], closed as fn(), 0.0, false)] {
        let k = key(picture, false, (16.0, 14.0), Some(then))?;
        k.SetMargin(thickness(0.0, 0.0, gap, 0.0)).map_err(w)?;
        if keeps {
            for on in [true, false] {
                let hint = PointerEventHandler::new(move |_, _| crate::guard(|| {
                    if HINTING.replace(on) != on {
                        refresh();
                    }
                    Ok(())
                }));
                if on { ui(&k)?.PointerEntered(&hint).map_err(w)? } else { ui(&k)?.PointerExited(&hint).map_err(w)? };
            }
        }
        caption.push(ui(&k)?);
    }
    let keys = row(&caption)?;
    keys.SetHorizontalAlignment(HorizontalAlignment::Right).map_err(w)?;
    let bar_inside = crate::stage::grid()?;
    for part in [ui(&named)?, ui(&keys)?] {
        bar_inside.Children().map_err(w)?.Append(&part).map_err(w)?;
    }
    let gradient = LinearGradientBrush::new().map_err(w)?;
    gradient.SetStartPoint(Point { X: 0.0, Y: 0.5 }).map_err(w)?;
    gradient.SetEndPoint(Point { X: 1.0, Y: 0.5 }).map_err(w)?;
    for (color, at) in [(TITLE, 0.0), (TITLE_END, 1.0)] {
        let stop = GradientStop::new().map_err(w)?;
        stop.SetColor(color).map_err(w)?;
        stop.SetOffset(at).map_err(w)?;
        gradient.GradientStops().map_err(w)?.Append(&stop).map_err(w)?;
    }
    let bar = Border::new().map_err(w)?;
    bar.SetBackground(&gradient.cast::<pms_xaml::Brush>().map_err(w)?).map_err(w)?;
    bar.SetPadding(thickness(2.0, 2.0, 2.0, 2.0)).map_err(w)?;
    bar.SetChild(&ui(&bar_inside)?).map_err(w)?;

    // The menus, as words, each in an edge of its own that's set in while it's open: the View menu's (the second) opens.
    let mut menus = Vec::new();
    let mut menu_items = Vec::new();
    let mut titles = Vec::new();
    for _ in 0..6 {
        let m = label("", 11.0, DARK)?;
        m.SetMargin(thickness(5.0, 1.0, 5.0, 2.0)).map_err(w)?;
        let clear = brush(Color { A: 0, ..FACE })?;
        let (outer, inner) = edge(Color { A: 0, ..FACE }, Color { A: 0, ..FACE }, &ui(&m)?)?;
        outer.SetBackground(&clear).map_err(w)?;
        outer.SetMargin(thickness(0.0, 1.0, 0.0, 1.0)).map_err(w)?;
        menu_items.push(ui(&outer)?);
        titles.push((outer, inner));
        menus.push(m);
    }
    let menu = row(&menu_items)?;
    menu.SetMargin(thickness(2.0, 0.0, 0.0, 0.0)).map_err(w)?;
    let over = crate::stage::canvas()?;
    let view = view_menu(titles.swap_remove(1), over.clone())?;

    // The address bar: its name, and a drop-down's white field, set in, with where the feed comes in; its arrow drops nothing.
    let address_name = label("", 11.0, DARK)?;
    address_name.SetVerticalAlignment(VerticalAlignment::Center).map_err(w)?;
    address_name.SetMargin(thickness(2.0, 0.0, 5.0, 0.0)).map_err(w)?;
    let address = label("", 11.0, DARK)?;
    address.SetTextTrimming(pms_xaml::TextTrimming::CharacterEllipsis).map_err(w)?;
    address.SetVerticalAlignment(VerticalAlignment::Center).map_err(w)?;
    address.SetMargin(thickness(3.0, 0.0, 3.0, 0.0)).map_err(w)?;
    let arrow = key(&DROP, false, (16.0, 17.0), None)?;
    arrow.SetMargin(thickness(0.0, 0.0, 0.0, 0.0)).map_err(w)?;
    let field = crate::stage::grid()?;
    field.SetBackground(&brush(LIGHT)?).map_err(w)?;
    side_by_side(&field, &[(ui(&address)?, true), (ui(&arrow)?, false)])?;
    let combo = sunken(&ui(&field)?)?;
    let address_bar = crate::stage::grid()?;
    address_bar.SetMargin(thickness(4.0, 0.0, 4.0, 4.0)).map_err(w)?;
    side_by_side(&address_bar, &[(ui(&address_name)?, false), (ui(&combo)?, true)])?;

    // The picture: black, with the sprite hung on it, and words over it while there's no picture.
    let host = Border::new().map_err(w)?;
    host.SetWidth(VIDEO.0).map_err(w)?;
    host.SetHeight(VIDEO.1).map_err(w)?;
    host.SetBackground(&brush(DARK)?).map_err(w)?;
    let note = label("", 13.0, NOTE)?;
    note.SetFontFamily(&crate::stage::font("Cascadia Mono, Consolas")?).map_err(w)?;
    note.SetHorizontalAlignment(HorizontalAlignment::Center).map_err(w)?;
    note.SetVerticalAlignment(VerticalAlignment::Center).map_err(w)?;
    let screen = crate::stage::grid()?;
    screen.SetWidth(VIDEO.0).map_err(w)?;
    screen.SetHeight(VIDEO.1).map_err(w)?;
    for part in [ui(&host)?, ui(&note)?] {
        screen.Children().map_err(w)?.Append(&part).map_err(w)?;
    }
    look_round(&ui(&screen)?)?;
    let video = sunken(&ui(&screen)?)?;

    // The seek bar: a live feed's, its thumb at the end, where now is.
    let track = Border::new().map_err(w)?;
    track.SetHeight(2.0).map_err(w)?;
    track.SetBackground(&brush(FACE)?).map_err(w)?;
    let groove = sunken(&ui(&track)?)?;
    groove.SetVerticalAlignment(VerticalAlignment::Center).map_err(w)?;
    groove.SetMargin(thickness(6.0, 0.0, 6.0, 0.0)).map_err(w)?;
    let thumb_face = Border::new().map_err(w)?;
    thumb_face.SetWidth(7.0).map_err(w)?;
    thumb_face.SetHeight(16.0).map_err(w)?;
    let (thumb, _) = raised(&ui(&thumb_face)?)?;
    thumb.SetHorizontalAlignment(HorizontalAlignment::Right).map_err(w)?;
    thumb.SetMargin(thickness(0.0, 0.0, 4.0, 0.0)).map_err(w)?;
    let seek = crate::stage::grid()?;
    seek.SetHeight(22.0).map_err(w)?;
    for part in [ui(&groove)?, ui(&thumb)?] {
        seek.Children().map_err(w)?.Append(&part).map_err(w)?;
    }

    // The keys: play, pause, stop; then the ones a live feed can't use; and the sound, which it hasn't.
    let gap = || -> R<UIElement> {
        let g = Border::new().map_err(w)?;
        g.SetWidth(8.0).map_err(w)?;
        ui(&g)
    };
    let transport = row(&[
        ui(&key(&PLAY, false, (26.0, 22.0), Some(play as fn()))?)?,
        ui(&key(&PAUSE, false, (26.0, 22.0), Some(pause as fn()))?)?,
        ui(&key(&STOP, false, (26.0, 22.0), Some(stop as fn()))?)?,
        gap()?,
        ui(&key(&SKIP_BACK, true, (26.0, 22.0), None)?)?,
        ui(&key(&REWIND, true, (26.0, 22.0), None)?)?,
        ui(&key(&FORWARD, true, (26.0, 22.0), None)?)?,
        ui(&key(&SKIP_ON, true, (26.0, 22.0), None)?)?,
    ])?;
    transport.SetHorizontalAlignment(HorizontalAlignment::Left).map_err(w)?;
    let volume_track = Border::new().map_err(w)?;
    volume_track.SetWidth(70.0).map_err(w)?;
    volume_track.SetHeight(2.0).map_err(w)?;
    let volume_groove = sunken(&ui(&volume_track)?)?;
    volume_groove.SetVerticalAlignment(VerticalAlignment::Center).map_err(w)?;
    volume_groove.SetMargin(thickness(6.0, 0.0, 4.0, 0.0)).map_err(w)?;
    let speaker = art(&SPEAKER, true)?;
    speaker.SetVerticalAlignment(VerticalAlignment::Center).map_err(w)?;
    let sound = row(&[ui(&speaker)?, ui(&volume_groove)?])?;
    sound.SetHorizontalAlignment(HorizontalAlignment::Right).map_err(w)?;
    let controls = crate::stage::grid()?;
    controls.SetMargin(thickness(0.0, 0.0, 0.0, 4.0)).map_err(w)?;
    for part in [ui(&transport)?, ui(&sound)?] {
        controls.Children().map_err(w)?.Append(&part).map_err(w)?;
    }

    // The status bar.
    let (state_panel, state) = status_panel(250.0)?;
    let (rate_panel, rate) = status_panel(130.0)?;
    let (time_panel, time) = status_panel(VIDEO.0 - 250.0 - 130.0 - 26.0)?;
    time.SetTextAlignment(pms_xaml::TextAlignment::Right).map_err(w)?;
    let status = row(&[state_panel, rate_panel, time_panel])?;

    let body = crate::stage::stack_panel()?;
    body.SetMargin(thickness(4.0, 0.0, 4.0, 4.0)).map_err(w)?;
    for part in [ui(&video)?, ui(&seek)?, ui(&controls)?, ui(&status)?] {
        body.Children().map_err(w)?.Append(&part).map_err(w)?;
    }
    let window = crate::stage::stack_panel()?;
    bar.SetMargin(thickness(2.0, 2.0, 2.0, 0.0)).map_err(w)?;
    for part in [ui(&bar)?, ui(&menu)?, ui(&address_bar)?, ui(&body)?] {
        window.Children().map_err(w)?.Append(&part).map_err(w)?;
    }
    // The window, and over it the layer its menu's list opens on: over the picture's sprite too.
    let layers = crate::stage::grid()?;
    for part in [ui(&window)?, ui(&over)?] {
        layers.Children().map_err(w)?.Append(&part).map_err(w)?;
    }
    // A press anywhere on the window but the menu shuts it, as a menu of the day shut.
    ui(&layers)?
        .PointerPressed(&PointerEventHandler::new(|_, _| crate::guard(|| {
            with_menu(|m| m.close());
            Ok(())
        })))
        .map_err(w)?;
    let (whole, _) = raised(&ui(&layers)?)?;
    whole.SetWidth(WIDTH).map_err(w)?;
    let el = ui(&whole)?;
    crate::remote::follow_pointer(&el)?;
    let popup = Popup::new().map_err(w)?;
    popup.SetChild(&el).map_err(w)?;
    popup.SetShouldConstrainToRootBounds(false).map_err(w)?;
    popup.SetXamlRoot(root).map_err(w)?;
    Ok(Card { popup, title, menus, address_name, address, host, note, state, rate, time, sprite: None, shown: 0, source: String::new(), view })
}

/// Sets `t`'s words, if they aren't what it says already: a new text is a new layout of the taskbar's XAML.
fn say(t: &TextBlock, words: &str) -> R<()> {
    if t.Text().map_err(w)? != *words {
        t.SetText(&HSTRING::from(words)).map_err(w)?;
    }
    Ok(())
}

/// What the set says for the card, `what`: the rest of its `pimper` line, its parts split at the tabs.
fn said<'a>(info: &'a str, what: &str) -> Vec<&'a str> {
    info.lines().filter_map(|l| l.strip_prefix("pimper\t")).find_map(|l| l.strip_prefix(what).and_then(|r| r.strip_prefix('\t'))).map(|r| r.split('\t').collect()).unwrap_or_default()
}

/// The card, for the set showing `source`, as its remote has it now: shown beside it while it's up and the set's on, whatever the
/// channel, and hidden otherwise. `placed` is where the remote went (its left, its bottom, the room across), `remote` how wide it
/// is, and `beside` where another card beside it is (its left, and how wide), the console's or Number One's, if one is.
#[allow(clippy::too_many_arguments)]
pub(crate) fn follow(root: &XamlRoot, source: &str, status: &pms_screen::Status, info: &str, up: bool, placed: (f64, f64, f64), remote: f64, beside: Option<(f64, f64)>) {
    ON_ISS.set(status.tv_on && status.channel == pms_screen::ISS_CHANNEL);
    if PINNED.get() {
        return;
    }
    if !(up && status.tv_on) || crate::screen::in_a_window(source) {
        hide();
        return;
    }
    if let Err(e) = show(root, source, info, |tall, wide| {
        // Beside the remote, its bottom with the remote's, and clear of the other card: to the right of the remote if there's
        // room, or of the other card; else to the left of the remote, or of the other card.
        let (left, bottom, room) = placed;
        (spot(left, remote, wide, room, beside), bottom - tall)
    }) {
        crate::log(format!("the Media Pimper's card: {e}"));
    }
}

/// Where across the card goes, `wide` across, beside a remote at `left`, `remote` across, with `room` across in all, and clear of
/// `beside` (another card's left, and how wide it is), if there's one: the first of right of the remote, right of the other card,
/// left of the remote and left of the other card that's in the room and clear of both; the left edge if none is.
pub(crate) fn spot(left: f64, remote: f64, wide: f64, room: f64, beside: Option<(f64, f64)>) -> f64 {
    const GAP: f64 = 4.0;
    let mut tries = vec![left + remote + GAP];
    if let Some((x, w)) = beside {
        tries.push(x + w + GAP);
    }
    tries.push(left - GAP - wide);
    if let Some((x, _)) = beside {
        tries.push(x - GAP - wide);
    }
    // Clear of the remote too: left of a card that went right of it is over it.
    let clear = |at: f64| (at + wide <= left || at >= left + remote) && beside.is_none_or(|(x, w)| at + wide <= x || at >= x + w);
    tries.into_iter().find(|at| *at >= 0.0 && at + wide + GAP <= room && clear(*at)).unwrap_or(0.0).floor()
}

/// Shows the card for `source`, where `place` puts it (given its height and width), and brings it up to date.
fn show(root: &XamlRoot, source: &str, info: &str, place: impl Fn(f64, f64) -> (f64, f64)) -> R<()> {
    if CARD.with_borrow(Option::is_none) {
        let built = build(root)?;
        CARD.with_borrow_mut(|c| *c = Some(built));
    }
    let opened = CARD.with_borrow_mut(|c| -> R<bool> {
        let c = c.as_mut().ok_or("no card")?;
        if c.source != source {
            // Another set's: its picture isn't this one's. (Asked for no more only if this asked: a window of its own may be.)
            if !c.source.is_empty() && c.popup.IsOpen().unwrap_or(false) {
                crate::screen::want_preview(&c.source, None);
            }
            c.source = source.to_string();
            SOURCE.with_borrow_mut(|s| *s = source.to_string());
            c.shown = 0;
            HELD.set(None);
        }
        words(c, info)?;
        let child = c.popup.Child().map_err(w)?.cast::<pms_xaml::FrameworkElement>().map_err(w)?;
        child.Measure(windows::Foundation::Size { Width: f32::INFINITY, Height: f32::INFINITY }).map_err(w)?;
        let size = child.DesiredSize().map_err(w)?;
        let (x, y) = place(f64::from(size.Height), f64::from(size.Width));
        c.popup.SetHorizontalOffset(x.floor()).map_err(w)?;
        c.popup.SetVerticalOffset(y.floor()).map_err(w)?;
        let was = c.popup.IsOpen().unwrap_or(false);
        if !was {
            c.popup.SetIsOpen(true).map_err(w)?;
        }
        picture(c)?;
        // On hydraulics, it hits a few switches as it comes up; and when they're put in.
        let fitted = !said(info, "hydraulics").is_empty();
        if fitted && (!was || !HYDRAULICS.replace(fitted)) && let Err(e) = hop(&child, size) {
            crate::log(format!("moving the Media Pimper as it comes up: {e}"));
        }
        HYDRAULICS.set(fitted);
        Ok(!was)
    })?;
    if opened {
        crate::remote::float_popups();
        let mine = OPENED.fetch_add(1, Ordering::Relaxed) + 1;
        for wait in SOON {
            crate::later::after(Duration::from_millis(wait), move || {
                crate::meters::on_ui(move || {
                    if OPENED.load(Ordering::Relaxed) == mine {
                        refresh();
                    }
                })
            });
        }
    }
    Ok(())
}

/// How it goes on its hydraulics: how far down from where it stands (in DIPs), how far round (degrees), and how big, by when in all, `HOPS` of
/// it. Down; its right side up, and that bounces; its left; all of it, off the ground; and back down.
const HOPS: f32 = 0.8;
const HOP: [(f32, f32, f32, f32); 11] = [
    (0.0, 0.0, 0.0, 1.0),
    (0.10, 5.0, 0.0, 0.97),
    (0.17, 0.0, -1.1, 0.985),
    (0.26, 1.0, -0.7, 0.985),
    (0.34, 0.0, -1.0, 0.985),
    (0.42, 0.0, 0.2, 0.985),
    (0.52, 0.0, 1.1, 0.985),
    (0.66, 0.0, 0.8, 0.985),
    (0.78, -8.0, 0.0, 1.0),
    (0.90, 1.5, 0.0, 0.995),
    (1.0, 0.0, 0.0, 1.0),
];

/// A few switches hit: the whole of the window goes with it, by the compositor's hand. Not where Windows' windows don't move.
fn hop(child: &FrameworkElement, size: windows::Foundation::Size) -> R<()> {
    let el: UIElement = child.cast().map_err(w)?;
    let v = ElementCompositionPreview::GetElementVisual(&el).map_err(w)?;
    let compositor = v.Compositor().map_err(w)?;
    ElementCompositionPreview::SetIsTranslationEnabled(&el, true).map_err(w)?;
    // It stands on its bottom edge.
    v.SetCenterPoint(windows_numerics::Vector3 { X: size.Width / 2.0, Y: size.Height, Z: 0.0 }).map_err(w)?;
    let quick = compositor.CreateCubicBezierEasingFunction(windows_numerics::Vector2 { X: 0.2, Y: 0.7 }, windows_numerics::Vector2 { X: 0.4, Y: 1.0 }).map_err(w)?;
    let long = windows::Foundation::TimeSpan { Duration: (f64::from(HOPS) * 1e7) as i64 };
    let (at, turn, big) = (compositor.CreateVector3KeyFrameAnimation().map_err(w)?, compositor.CreateScalarKeyFrameAnimation().map_err(w)?, compositor.CreateVector3KeyFrameAnimation().map_err(w)?);
    for (k, down, round, scale) in HOP {
        at.InsertKeyFrameWithEasingFunction(k, windows_numerics::Vector3 { X: 0.0, Y: down, Z: 0.0 }, &quick).map_err(w)?;
        turn.InsertKeyFrameWithEasingFunction(k, round, &quick).map_err(w)?;
        big.InsertKeyFrameWithEasingFunction(k, windows_numerics::Vector3 { X: scale, Y: scale, Z: 1.0 }, &quick).map_err(w)?;
    }
    at.SetDuration(long).map_err(w)?;
    turn.SetDuration(long).map_err(w)?;
    big.SetDuration(long).map_err(w)?;
    v.StartAnimation(&HSTRING::from("Translation"), &at).map_err(w)?;
    v.StartAnimation(&HSTRING::from("RotationAngleInDegrees"), &turn).map_err(w)?;
    v.StartAnimation(&HSTRING::from("Scale"), &big).map_err(w)
}

/// The card's words, from what the set says.
fn words(c: &mut Card, info: &str) -> R<()> {
    let one = |what: &str| said(info, what).first().copied().unwrap_or_default();
    let clip = one("clip");
    let title = if clip.is_empty() { one("title").to_string() } else { format!("{clip} - {}", one("title")) };
    say(&c.title, &title)?;
    let menus = said(info, "menu");
    for (i, m) in c.menus.iter().enumerate() {
        say(m, menus.get(i).copied().unwrap_or_default())?;
        let shown = if menus.len() > i { Visibility::Visible } else { Visibility::Collapsed };
        if m.Visibility().map_err(w)? != shown {
            m.SetVisibility(shown).map_err(w)?;
        }
    }
    say(&c.address_name, one("address"))?;
    say(&c.address, one("source"))?;
    // The View menu: the signals, the one that's on, and whether any applies (not on the component input).
    let view = said(info, "view");
    let names: Vec<&str> = view.iter().skip(1).copied().collect();
    let on = view.first().and_then(|n| n.parse().ok()).unwrap_or(0);
    c.view.said(&names, on, one("input") != "component")?;
    let playing = c.shown != 0 && HELD.get().is_none();
    let state = match HELD.get() {
        Some(true) => one("stopped"),
        Some(false) => one("paused"),
        None if playing => one("playing"),
        None => one("connecting"),
    };
    say(&c.state, if HINTING.get() { one("pin") } else { state })?;
    // No clock ticking along in it: every change of its words is a layout of the taskbar's XAML (its bit rate changes once a second
    // at the most). A live feed has no length anyway.
    say(&c.rate, if playing { one("rate") } else { "" })?;
    say(&c.time, if playing { one("live") } else { "" })?;
    say(&c.note, if playing { "" } else { state })
}

/// The picture: asked for while the card's up and playing, and hung on the sprite once the set offers it.
fn picture(c: &mut Card) -> R<()> {
    if HELD.get().is_some() {
        crate::screen::want_preview(&c.source, None);
        return let_go(c);
    }
    crate::screen::want_preview(&c.source, Some(FEED));
    crate::screen::watch(&c.source);
    let Some((offer, made)) = crate::screen::preview_if_new(&c.source, &c.host, c.shown) else {
        return let_go(c);
    };
    let Some(made) = made else { return Ok(()) };
    let surface = made?;
    let sprite = match &c.sprite {
        Some(s) => s.clone(),
        None => {
            let s = crate::stage::sprite(&crate::meters::compositor(&c.host)?)?;
            ElementCompositionPreview::SetElementChildVisual(&c.host, &s.cast::<Visual>().map_err(w)?).map_err(w)?;
            s.SetSize(windows_numerics::Vector2 { X: VIDEO.0 as f32, Y: VIDEO.1 as f32 }).map_err(w)?;
            c.sprite = Some(s.clone());
            s
        }
    };
    // Scaled to 4:3 smoothly, as a capture card's player scaled it: its samples are narrower than the screen's pixels.
    surface.SetBitmapInterpolationMode(CompositionBitmapInterpolationMode::Linear).map_err(w)?;
    surface.SetStretch(windows::UI::Composition::CompositionStretch::Fill).map_err(w)?;
    sprite.SetBrush(&surface).map_err(w)?;
    c.shown = offer;
    Ok(())
}

/// No picture: the sprite lets go of the surface (which goes when the set takes it back), and the words show.
fn let_go(c: &mut Card) -> R<()> {
    if let Some(s) = &c.sprite {
        s.SetBrush(None::<&CompositionBrush>).map_err(w)?;
    }
    c.shown = 0;
    Ok(())
}

/// Looks at the set again, if the card's up: its words, and its picture.
fn refresh() {
    let source = CARD.with_borrow(|c| c.as_ref().filter(|c| c.popup.IsOpen().unwrap_or(false)).map(|c| c.source.clone()));
    let Some(source) = source else { return };
    let info = crate::screen::info(&source).unwrap_or_default();
    CARD.with_borrow_mut(|c| {
        if let Some(c) = c.as_mut() {
            let _ = picture(c);
            let _ = words(c, &info);
        }
    });
}

fn play() {
    HELD.set(None);
    refresh();
}

fn pause() {
    HELD.set(Some(false));
    refresh();
}

fn stop() {
    HELD.set(Some(true));
    refresh();
}

/// Its pin, or its maximize key: it's to stay, in a window of its own, where this is now; and the remote goes, and this with it.
fn pinned() {
    let asked = CARD.with_borrow(|c| -> Option<R<()>> {
        let c = c.as_ref()?;
        let at = (c.popup.HorizontalOffset().ok()?, c.popup.VerticalOffset().ok()?);
        Some(c.popup.XamlRoot().map_err(w).and_then(|root| crate::screen::pin(&c.source, &root, at)))
    });
    if let Some(Err(e)) = asked {
        crate::log(format!("the Media Pimper's card: it couldn't be kept in a window: {e}"));
    }
    closed();
}

/// Its window's keys to close it: the remote goes with it, as the pointer leaving would take them.
fn closed() {
    if PINNED.get() {
        PINNED.set(false);
        hide();
    } else {
        crate::remote::close();
    }
}

/// Hidden: its picture's no longer asked for, and the sprite lets go of it.
pub(crate) fn hide() {
    if PINNED.get() {
        return;
    }
    OPENED.fetch_add(1, Ordering::Relaxed);
    CARD.with_borrow_mut(|c| {
        if let Some(c) = c.as_mut() {
            let _ = c.view.close();
            // Its picture's wanted no more; but only as it goes, once: it's a window of its own that may be asking after that.
            if c.popup.IsOpen().unwrap_or(false) {
                let _ = c.popup.SetIsOpen(false);
                crate::screen::want_preview(&c.source, None);
            }
            HINTING.set(false);
            let _ = let_go(c);
            HELD.set(None);
        }
    });
}

/// For reset/detach: hidden, and taken apart.
pub(crate) fn off() {
    PINNED.set(false);
    hide();
    if let Some(c) = CARD.with_borrow_mut(Option::take) {
        crate::stage::unbuild_popup(&c.popup);
    }
}

/// `pimper show <set>` (or `thc show`, as it was first): the card, up over the set's TV by itself, as if its remote were open (with
/// no remote), until `pimper hide`: for looking at it without the pointer, on whichever of the channels with a feed the set's on.
/// `pimper hide` puts it away; `pimper play`, `pause` and `stop` press its keys.
pub(crate) fn command(args: &[String]) -> R<String> {
    match args.first().map(String::as_str) {
        Some("show") => {
            let source = args.get(1).ok_or("pimper show <set>")?.clone();
            let shown = source.clone();
            crate::run_on_ui(move |_| -> R<()> {
                let (root, left, top, width) = crate::tooltip::tile_of(&source).ok_or_else(|| format!("no TV called `{source}` on the taskbar"))?;
                PINNED.set(false);
                let info = crate::screen::info(&source).unwrap_or_default();
                show(&root, &source, &info, |tall, wide| {
                    let room = root.Size().map_or(f32::MAX, |s| s.Width) as f64;
                    ((left + width / 2.0 - wide / 2.0).min(room - wide - 4.0).max(0.0), top - tall - 6.0)
                })?;
                PINNED.set(true);
                keep_fresh();
                Ok(())
            })??;
            Ok(format!("pimper: up over `{shown}`"))
        }
        Some("hide") => {
            crate::run_on_ui(|_| {
                PINNED.set(false);
                hide();
            })?;
            Ok("pimper: hidden".into())
        }
        // Its pin, from here, for the set called that: in a window of its own, where its card is if that's up.
        Some("window") => {
            let source = args.get(1).ok_or("pimper window <set>")?.clone();
            crate::run_on_ui(move |_| {
                if CARD.with_borrow(|c| c.as_ref().is_some_and(|c| c.source == source)) { pinned() } else { crate::screen::press(&source, pms_screen::Button::PimperWindow) }
            })
            .map(|()| "pimper: asked for in a window of its own".into())
        }
        // Its keys, from here.
        Some("play") => crate::run_on_ui(|_| play()).map(|()| "pimper: playing".into()),
        Some("pause") => crate::run_on_ui(|_| pause()).map(|()| "pimper: paused".into()),
        Some("stop") => crate::run_on_ui(|_| stop()).map(|()| "pimper: stopped".into()),
        // Its View menu, from here: opened or shut as its title's press does, a line lit as the pointer would, and one picked.
        Some("view") => {
            let (what, at) = (args.get(1).cloned().unwrap_or_default(), args.get(2).and_then(|a| a.parse::<usize>().ok()));
            crate::run_on_ui(move |_| -> R<String> {
                let done = match (what.as_str(), at) {
                    ("open", _) => with_menu(|m| m.open()),
                    ("close", _) => with_menu(|m| m.close()),
                    ("hot", Some(at)) => with_menu(|m| m.light(Some(at))),
                    ("pick", Some(at)) => with_menu(|m| m.choose(at)),
                    _ => return Err("pimper view open | close | hot <n> | pick <n>".into()),
                };
                done.ok_or("the card isn't built")??;
                Ok(with_menu(|m| format!("pimper: the View menu's {}, {:?} lit, {} on{}", if m.open { "open" } else { "shut" }, m.hot, m.picked.map_or(m.on, |p| p.0), if m.enabled { "" } else { ", grayed out" })).unwrap_or_default())
            })?
        }
        _ => Err("pimper show <set> | hide | window <set> | play | pause | stop | view open|close|hot <n>|pick <n>".into()),
    }
}

/// While it's up by `pimper show`, it looks at the set twice a second, as a remote would have it; until it's hidden, which opens it
/// anew, as far as `OPENED` goes.
fn keep_fresh() {
    let mine = OPENED.load(Ordering::Relaxed);
    crate::later::every(Duration::from_millis(500), move || {
        if OPENED.load(Ordering::Relaxed) != mine {
            return false;
        }
        crate::meters::on_ui(move || {
            if OPENED.load(Ordering::Relaxed) == mine && PINNED.get() {
                refresh();
            }
        });
        true
    });
}

/// The View menu, if the card's built: `act` on it (and what came of that).
fn with_menu<T>(act: impl FnOnce(&mut Menu) -> T) -> Option<T> {
    CARD.try_with(|c| c.try_borrow_mut().ok().and_then(|mut c| c.as_mut().map(|c| act(&mut c.view)))).ok().flatten()
}

/// The View menu, built once: `title`, its title in the bar, opens it, and its list goes on `over`, shut. Its lines come when the
/// set names its signals.
fn view_menu(title: (Border, Border), over: Canvas) -> R<Menu> {
    let inks = Inks { face: brush(FACE)?, navy: brush(TITLE)?, dark: brush(DARK)?, light: brush(LIGHT)?, shade: brush(SHADE)?, clear: brush(Color { A: 0, ..FACE })? };
    let lines = crate::stage::stack_panel()?;
    lines.SetMargin(thickness(1.0, 1.0, 1.0, 1.0)).map_err(w)?;
    let (list, _) = raised(&ui(&lines)?)?;
    list.SetMinWidth(150.0).map_err(w)?;
    list.SetVisibility(Visibility::Collapsed).map_err(w)?;
    over.Children().map_err(w)?.Append(&ui(&list)?).map_err(w)?;
    let el = ui(&title.0)?;
    // Its title opens it, or shuts it; and the press is its own, not the window's, which would shut it again.
    el.PointerPressed(&PointerEventHandler::new(|_, args| crate::guard(|| {
        if let Some(a) = args.as_ref() {
            let _ = a.SetHandled(true);
        }
        with_menu(|m| if m.open { m.close() } else { m.open() });
        Ok(())
    })))
    .map_err(w)?;
    Ok(Menu { title, over, list, lines, items: Vec::new(), open: false, hot: None, on: 0, picked: None, enabled: true, inks })
}

/// A line of the View menu's list, the `at`th: lit while the pointer's on it, and picked when it's let go of on it.
fn menu_line(inks: &Inks, at: usize) -> R<Line> {
    let mark = label("", 11.0, DARK)?;
    mark.SetWidth(18.0).map_err(w)?;
    mark.SetTextAlignment(pms_xaml::TextAlignment::Center).map_err(w)?;
    let words = label("", 11.0, DARK)?;
    let shadow = label("", 11.0, LIGHT)?;
    shadow.SetMargin(thickness(1.0, 1.0, 0.0, 0.0)).map_err(w)?;
    shadow.SetVisibility(Visibility::Collapsed).map_err(w)?;
    let text = crate::stage::grid()?;
    for part in [ui(&shadow)?, ui(&words)?] {
        text.Children().map_err(w)?.Append(&part).map_err(w)?;
    }
    let inside = row(&[ui(&mark)?, ui(&text)?])?;
    let ground = Border::new().map_err(w)?;
    ground.SetBackground(&inks.face).map_err(w)?;
    ground.SetPadding(thickness(0.0, 2.0, 20.0, 3.0)).map_err(w)?;
    ground.SetChild(&ui(&inside)?).map_err(w)?;
    let el = ui(&ground)?;
    el.PointerEntered(&PointerEventHandler::new(move |_, _| crate::guard(|| {
        with_menu(|m| m.light(Some(at)));
        Ok(())
    })))
    .map_err(w)?;
    el.PointerExited(&PointerEventHandler::new(move |_, _| crate::guard(|| {
        with_menu(|m| if m.hot == Some(at) { m.light(None) } else { Ok(()) });
        Ok(())
    })))
    .map_err(w)?;
    // Pressed here, it's the menu's: the window, which shuts it for a press anywhere else, doesn't hear of it.
    el.PointerPressed(&PointerEventHandler::new(|_, args| crate::guard(|| {
        if let Some(a) = args.as_ref() {
            let _ = a.SetHandled(true);
        }
        Ok(())
    })))
    .map_err(w)?;
    el.PointerReleased(&PointerEventHandler::new(move |_, args| crate::guard(|| {
        if let Some(a) = args.as_ref() {
            let _ = a.SetHandled(true);
        }
        with_menu(|m| m.choose(at));
        Ok(())
    })))
    .map_err(w)?;
    Ok(Line { ground, mark, words, shadow, painted: Cell::new(None) })
}

/// How long a signal picked here is shown as on before the set's said so, at the most.
const PICKING: Duration = Duration::from_secs(3);

impl Menu {
    /// What the set says of its signals: their names, in order, the one that's on, and whether any applies. Lines are made for
    /// names it hasn't had so many of before, and kept.
    fn said(&mut self, names: &[&str], on: usize, enabled: bool) -> R<()> {
        while self.items.len() < names.len() {
            let line = menu_line(&self.inks, self.items.len())?;
            self.lines.Children().map_err(w)?.Append(&ui(&line.ground)?).map_err(w)?;
            self.items.push(line);
        }
        for (line, name) in self.items.iter().zip(names) {
            say(&line.words, name)?;
            say(&line.shadow, name)?;
        }
        for (i, line) in self.items.iter().enumerate() {
            let shown = if i < names.len() { Visibility::Visible } else { Visibility::Collapsed };
            if line.ground.Visibility().map_err(w)? != shown {
                line.ground.SetVisibility(shown).map_err(w)?;
            }
        }
        if self.picked.is_some_and(|(p, when)| p == on || when.elapsed() >= PICKING) {
            self.picked = None;
        }
        (self.on, self.enabled) = (on, enabled);
        self.paint()
    }

    /// Opened under its title, the one that's on marked and nothing lit.
    fn open(&mut self) -> R<()> {
        if self.open || self.items.is_empty() {
            return Ok(());
        }
        let tall = self.title.0.ActualHeight().map_err(w)?;
        let at = self.title.0.TransformToVisual(&self.over).and_then(|t| t.TransformPoint(Point { X: 0.0, Y: tall as f32 })).map_err(w)?;
        Canvas::SetLeft(&self.list, f64::from(at.X)).map_err(w)?;
        Canvas::SetTop(&self.list, f64::from(at.Y)).map_err(w)?;
        (self.open, self.hot) = (true, None);
        self.list.SetVisibility(Visibility::Visible).map_err(w)?;
        // Its title set in, as an open menu's was: shadow above and left, light below and right.
        self.title.0.SetBorderBrush(&self.inks.light).map_err(w)?;
        self.title.1.SetBorderBrush(&self.inks.shade).map_err(w)?;
        self.paint()
    }

    /// Shut, if it's open.
    fn close(&mut self) -> R<()> {
        if !self.open {
            return Ok(());
        }
        (self.open, self.hot) = (false, None);
        self.list.SetVisibility(Visibility::Collapsed).map_err(w)?;
        self.title.0.SetBorderBrush(&self.inks.clear).map_err(w)?;
        self.title.1.SetBorderBrush(&self.inks.clear).map_err(w)?;
        self.paint()
    }

    /// The line `at` lit (none: none), as the pointer on it lights it.
    fn light(&mut self, at: Option<usize>) -> R<()> {
        if !self.open || self.hot == at {
            return Ok(());
        }
        self.hot = at.filter(|a| *a < self.items.len());
        self.paint()
    }

    /// The line `at` picked: the menu shuts, and, if it's another signal and one can be had, the set's asked for it.
    fn choose(&mut self, at: usize) -> R<()> {
        let was = self.picked.map_or(self.on, |p| p.0);
        if self.enabled
            && at < self.items.len()
            && at != was
            && let Some(source) = source_now()
        {
            crate::screen::ask_signal(&source, at as u32);
            self.picked = Some((at, std::time::Instant::now()));
        }
        self.close()
    }

    /// Each line as it is now: lit navy with white words, marked if it's on, grayed out if it can't be had. Only what's changed.
    fn paint(&self) -> R<()> {
        let on = self.picked.map_or(self.on, |p| p.0);
        for (i, line) in self.items.iter().enumerate() {
            let now = (self.open && self.enabled && self.hot == Some(i), i == on, self.enabled);
            if line.painted.get() == Some(now) {
                continue;
            }
            line.painted.set(Some(now));
            let (lit, marked, enabled) = now;
            line.ground.SetBackground(if lit { &self.inks.navy } else { &self.inks.face }).map_err(w)?;
            let ink = if lit { &self.inks.light } else if enabled { &self.inks.dark } else { &self.inks.shade };
            line.words.SetForeground(ink).map_err(w)?;
            line.mark.SetForeground(ink).map_err(w)?;
            say(&line.mark, if marked { "\u{25CF}" } else { "" })?;
            line.shadow.SetVisibility(if enabled { Visibility::Collapsed } else { Visibility::Visible }).map_err(w)?;
        }
        Ok(())
    }
}

/// The set the card's for, while a menu's line is being picked (the card's borrowed then: it's the menu's own field that's read).
/// On Number One's channel, the picture's Number One's free camera's to look round with (pms-screen's `look`, the daemon's
/// iss/skate/control.rs): dragged across and down, it turns round him and up and down; its wheel brings it in or takes it out.
/// Dragged with the mouse's other button held, it's `slide`'s: the flying camera across and up. The pointer's held while it's
/// dragged, so that the drag goes on off the picture; never the keyboard.
fn look_round(el: &UIElement) -> R<()> {
    fn at(el: &UIElement, a: Option<&pms_xaml::PointerRoutedEventArgs>) -> Option<(f64, f64)> {
        let p = a?.GetCurrentPoint(el).ok()?;
        p.IsInContact().ok()?.then_some(())?;
        p.Position().ok().map(|p| (f64::from(p.X), f64::from(p.Y)))
    }
    let send = |dx: i32, dy: i32, wheel: i32| {
        if let Some(source) = source_now().filter(|_| ON_ISS.get()) {
            if SLIDING.get() && wheel == 0 {
                crate::screen::slide(&source, dx, dy);
            } else {
                crate::screen::look(&source, dx, dy, wheel);
            }
        }
    };
    let me = el.downgrade().map_err(w)?;
    el.PointerPressed(&PointerEventHandler::new(move |_, a| crate::guard(|| {
        let Some(el) = me.upgrade() else { return Ok(()) };
        if let (Some(p), Some(pointer), true) = (at(&el, a.as_ref()), a.as_ref().and_then(|a| a.Pointer().ok()), ON_ISS.get())
            && el.CapturePointer(&pointer).unwrap_or(false)
        {
            let right = a.as_ref().and_then(|a| a.GetCurrentPoint(&el).ok()).and_then(|p| p.Properties().ok()).and_then(|p| p.IsRightButtonPressed().ok());
            SLIDING.set(right == Some(true));
            DRAG.set(Some(p));
            HELD_POINTER.set(Some(pointer));
        }
        Ok(())
    })))
    .map_err(w)?;
    let me = el.downgrade().map_err(w)?;
    el.PointerMoved(&PointerEventHandler::new(move |_, a| crate::guard(|| {
        let (Some(el), Some(was)) = (me.upgrade(), DRAG.get()) else { return Ok(()) };
        let Some(now) = at(&el, a.as_ref()) else { return Ok(()) };
        let (dx, dy) = ((now.0 - was.0).round() as i32, (now.1 - was.1).round() as i32);
        if dx != 0 || dy != 0 {
            DRAG.set(Some((was.0 + f64::from(dx), was.1 + f64::from(dy))));
            send(dx, dy, 0);
        }
        Ok(())
    })))
    .map_err(w)?;
    let me = el.downgrade().map_err(w)?;
    let up = PointerEventHandler::new(move |_, _| crate::guard(|| {
        DRAG.set(None);
        if let (Some(el), Some(pointer)) = (me.upgrade(), HELD_POINTER.take()) {
            let _ = el.ReleasePointerCapture(&pointer);
        }
        Ok(())
    }));
    el.PointerReleased(&up).map_err(w)?;
    el.PointerCanceled(&up).map_err(w)?;
    el.PointerCaptureLost(&up).map_err(w)?;
    let me = el.downgrade().map_err(w)?;
    el.PointerWheelChanged(&PointerEventHandler::new(move |_, a| crate::guard(|| {
        let Some(el) = me.upgrade() else { return Ok(()) };
        let turned = a.as_ref().and_then(|a| a.GetCurrentPoint(&el).ok()).and_then(|p| p.Properties().ok()).and_then(|p| p.MouseWheelDelta().ok());
        if let Some(by) = turned.filter(|by| *by != 0 && ON_ISS.get()) {
            send(0, 0, by);
            if let Some(a) = a.as_ref() {
                let _ = a.SetHandled(true);
            }
        }
        Ok(())
    })))
    .map_err(w)?;
    Ok(())
}

fn source_now() -> Option<String> {
    SOURCE.with_borrow(|s| (!s.is_empty()).then(|| s.clone()))
}

thread_local! {
    /// Whether the card's set is on Number One's channel (`follow`): its picture's the free camera's then (`look_round`).
    static ON_ISS: Cell<bool> = const { Cell::new(false) };
    /// Where the picture's being dragged from, while it is, and the pointer held for it.
    static DRAG: Cell<Option<(f64, f64)>> = const { Cell::new(None) };
    /// Whether that drag's with the mouse's other button.
    static SLIDING: Cell<bool> = const { Cell::new(false) };
    static HELD_POINTER: RefCell<Option<pms_xaml::Pointer>> = const { RefCell::new(None) };
    /// The set the card's for, as `show` last left it: for its menu, which can't look at the card while it's acting for it.
    static SOURCE: RefCell<String> = const { RefCell::new(String::new()) };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cards_words_come_from_the_sets_pimper_lines() {
        let info = "alone\t0\npimper\ttitle\tMedia Pimper\npimper\tmenu\tFile\tView\tPlay\npimper\tclip\tLOCAL FORECAST\npimper\tsource\t@device:pnp:\\\\?\\pci#ven_109e&dev_036e#{65e8773d-8f56-11d0-a3b9-00a0c9223196}\\global\niss\tnot this\n";
        assert_eq!(said(info, "title"), ["Media Pimper"]);
        assert_eq!(said(info, "source"), [r"@device:pnp:\\?\pci#ven_109e&dev_036e#{65e8773d-8f56-11d0-a3b9-00a0c9223196}\global"], "a device's name, its backslashes and all");
        assert_eq!(said(info, "menu"), ["File", "View", "Play"]);
        assert_eq!(said(info, "clip"), ["LOCAL FORECAST"]);
        assert!(said(info, "rate").is_empty());
        assert!(said(info, "titl").is_empty(), "a whole name, not the start of one");
    }

    #[test]
    fn the_card_goes_beside_the_remote_clear_of_the_other_card() {
        // Room to the right: there.
        assert_eq!(spot(100.0, 200.0, 650.0, 2000.0, None), 304.0);
        // The console's card there already: right of that.
        assert_eq!(spot(100.0, 200.0, 650.0, 2000.0, Some((304.0, 330.0))), 638.0);
        // No room right of either: left of the remote, or, if the other card went there, left of it.
        assert_eq!(spot(1300.0, 200.0, 650.0, 1600.0, None), 646.0);
        assert_eq!(spot(1300.0, 200.0, 650.0, 1600.0, Some((966.0, 330.0))), 312.0);
        // No room anywhere: the left edge.
        assert_eq!(spot(10.0, 200.0, 650.0, 700.0, None), 0.0);
    }

    #[test]
    fn every_picture_is_one_width_all_the_way_down() {
        for rows in [&PLAY[..], &PAUSE, &STOP, &SKIP_BACK, &REWIND, &FORWARD, &SKIP_ON, &SPEAKER, &PIN, &MINIMIZE, &MAXIMIZE, &CLOSE, &DROP, &ICON] {
            assert!(rows.iter().all(|r| r.len() == rows[0].len()), "{rows:?}");
        }
    }

    #[test]
    fn every_key_s_picture_fits_its_face_whole() {
        // A key's face is its size less its edge's four pixels (`key`): the title bar's 16 by 14, the transport's 26 by 22, the
        // address bar's arrow 16 by 17.
        let fits = |rows: &[&str], (wide, tall): (f64, f64)| rows[0].len() as f64 <= wide - 4.0 && rows.len() as f64 <= tall - 4.0;
        for rows in [&PIN[..], &MINIMIZE, &MAXIMIZE, &CLOSE] {
            assert!(fits(rows, (16.0, 14.0)), "{rows:?}");
        }
        for rows in [&PLAY[..], &PAUSE, &STOP, &SKIP_BACK, &REWIND, &FORWARD, &SKIP_ON] {
            assert!(fits(rows, (26.0, 22.0)), "{rows:?}");
        }
        assert!(fits(&DROP, (16.0, 17.0)));
        // Windows 9x's: the maximize box nine square with its top two thick, the minimize bar two rows at the foot.
        assert_eq!((MAXIMIZE.len(), MAXIMIZE[0].len(), MAXIMIZE[1].contains('.')), (9, 9, false));
        assert_eq!(MINIMIZE.iter().filter(|r| r.contains('#')).count(), 2);
    }
}
