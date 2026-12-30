//! A Twatch TV's remote: the same idea as remote.rs, for a newer set. What's on and how well, what the set will do next and how it
//! decides that, power, sound, channel up and down, the highest quality, and the favorites to go straight to. All of what it shows
//! comes from the screen's `info`, which the set keeps up to date. For a button beside the sets, it's only the logo and what the
//! button's for; and for the A, how many TwaTVs may come by themselves, with keys for more and fewer, and a switch for whether
//! they do, every word of it from the A's `info` too.

use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use pms_screen::Button;
use pms_xaml::{Border, CornerRadius, DoubleTappedEventHandler, ElementCompositionPreview, HorizontalAlignment, Orientation, PointerEventHandler, Popup, SolidColorBrush, StackPanel, TappedEventHandler, TextBlock, TextTrimming, TextWrapping, Thickness, UIElement, VerticalAlignment, Visibility, XamlRoot};
use windows::Foundation::TimeSpan;
use windows::UI::Color;
use windows::UI::Composition::{AnimationIterationBehavior, ScalarKeyFrameAnimation, Visual};
use windows_core::{HSTRING, Interface};

use crate::commands::R;
use crate::said::{Said, t};

const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color { A: 0xFF, R: r, G: g, B: b }
}

const BODY: Color = rgb(0x15, 0x17, 0x1C);
const EDGE: Color = rgb(0x34, 0x38, 0x42);
const KEY: Color = rgb(0x25, 0x28, 0x30);
const KEY_OVER: Color = rgb(0x32, 0x36, 0x40);
const KEY_DOWN: Color = rgb(0x1B, 0x1D, 0x23);
const TEXT: Color = rgb(0xF2, 0xF3, 0xF5);
const QUIET: Color = rgb(0x9A, 0xA0, 0xAC);
const ACCENT: Color = rgb(0xFF, 0x96, 0x28);
const ACCENT_OVER: Color = rgb(0xFF, 0xAA, 0x50);
const ACCENT_DOWN: Color = rgb(0xE0, 0x80, 0x18);
const LIVE: Color = rgb(0xE5, 0x3A, 0x3A);
/// Something's missing: a dark amber box, with the words in a lighter one.
const WARN: Color = rgb(0x3A, 0x2C, 0x12);
const WARN_EDGE: Color = rgb(0x8A, 0x63, 0x1E);
const WARN_TEXT: Color = rgb(0xFF, 0xD6, 0x8A);
const NOT_LIVE: Color = rgb(0x4A, 0x4E, 0x58);
/// The light a set shows while its quality's lowered (pms's twatch/look.rs), for the words that say why.
const LOWERED: Color = rgb(0xFF, 0xB0, 0x20);
/// The light a set shows while Windows' own player plays it, Windows' Media Engine having failed to (pms's twatch/look.rs).
const FALLBACK: Color = rgb(0x40, 0x9C, 0xFF);
const CLEAR: Color = Color { A: 0, R: 0, G: 0, B: 0 };
const WIDTH: f64 = 257.0;
/// What's inside its edge (1) and padding (12) on each side, which the widest rows fill exactly: four 54-wide keys with three
/// gaps of 5, and a name, its value and two small keys (120 + 50 + 28 + 5 + 28). A row any wider is cut off at the right.
const INSIDE: f64 = WIDTH - 2.0 * (1.0 + 12.0);
/// How many favorites it lists.
/// How tall the picture of what a set's playing is, in the remote: 16 to 9.
const PREVIEW_HEIGHT: f64 = INSIDE * 9.0 / 16.0;
/// How big a favorite's own picture is: left of the name of who's on, as tall as that name's line, and left of a name in the
/// list, as tall as that one's, so that a line is as tall with a picture as without. And the room between it and the name.
const HEAD_FACE: f64 = 20.0;
const ROW_FACE: f64 = 16.0;
const FACE_GAP: f64 = 7.0;
const ROWS: usize = 12;
const REFRESH: Duration = Duration::from_millis(1500);
/// How long a value a key asked for is shown, pulsing, before the set has said it's so: after that, what the set says.
const ASKED_FOR: Duration = Duration::from_secs(3);
/// One breath of that pulse, in ms.
const PULSE_MS: i64 = 700;

/// The logo, in pixels and on screen.
const LOGO_PIXELS: (u32, u32) = (176, 72);
const LOGO_SIZE: (f64, f64) = (88.0, 36.0);

const POWER: &str = "\u{E7E8}";
const SOUND_ON: &str = "\u{E767}";
const SOUND_OFF: &str = "\u{E74F}";
const UP: &str = "\u{E70E}";
const DOWN: &str = "\u{E70D}";
const PLUS: &str = "\u{E710}";
const MINUS: &str = "\u{E738}";

/// What each of the three ways does, said under them: for the one that's chosen, or the one the pointer's on.
const WAYS: [t::Id; 3] = [t::FOLLOW_SAYS, t::STAY_SAYS, t::ONLY_SAYS];
/// The key that takes this set off the taskbar (`t::NUKE`): it asks first (`t::SURE`), for a few seconds.
const STAYS_SURE: Duration = Duration::from_secs(3);

struct Remote {
    popup: Popup,
    /// What's on, and the controls: all a button beside the sets does without.
    head: StackPanel,
    controls: StackPanel,
    handle: TextBlock,
    /// Where the picture of who's on goes, left of their name (`show_face`).
    face: Border,
    state: TextBlock,
    light: Border,
    title: TextBlock,
    about: TextBlock,
    /// Why the quality's lowered, if it is.
    lowered: TextBlock,
    /// That Windows' own player is playing it, and why, if it is.
    fallback: TextBlock,
    /// What the set's playing, bigger, while it's playing video: where the picture goes.
    preview: Border,
    /// Where the picture comes from, and what's missing, if anything is.
    via: TextBlock,
    warn: Border,
    warn_words: TextBlock,
    /// What it'll do next.
    plan: TextBlock,
    power: Border,
    follow: Border,
    stay: Border,
    only: Border,
    /// What the way that's chosen, or pointed at, does.
    way_hint: TextBlock,
    nuke: TextBlock,
    top: TextBlock,
    volume: TextBlock,
    /// The values of the rows with keys for less and more (the highest quality, the volume, how many TwaTVs come by
    /// themselves), by `Stepped`: their visuals, to pulse while a press is on its way, and the pulse.
    values: [Visual; 3],
    pulse: ScalarKeyFrameAnimation,
    sound: TextBlock,
    heading: TextBlock,
    /// The heading and its key for another favorite; or, with none yet, the big key for the first.
    heading_row: StackPanel,
    first: Border,
    /// The list's rows: the line, its light, where the favorite's picture goes, and the name.
    rows: Vec<(Border, Border, Border, TextBlock)>,
    /// The A's: how many TwaTVs may come by themselves, the keys for fewer and more, and the switch for whether they do (what it's
    /// called, the track and its knob, and the word for on or off).
    sets: StackPanel,
    sets_name: TextBlock,
    /// The words built in, said again when the language changes.
    said: Said,
    sets_value: TextBlock,
    fewer: Border,
    more: Border,
    switch_name: TextBlock,
    track: Border,
    knob: Border,
    switch_state: TextBlock,
    source: String,
    /// Where it was put, to put it there again when it changes height: the root, and the cell's left, top and width.
    placed: Option<(XamlRoot, f64, f64, f64)>,
}

thread_local! {
    static REMOTE: RefCell<Option<Remote>> = const { RefCell::new(None) };
    /// What each row of the list does: tune to that favorite (its place in the list, from 1), or (None) fold or unfold the offline.
    static ROWS_DO: RefCell<Vec<Option<u32>>> = const { RefCell::new(Vec::new()) };
    /// The offline favorites are showing.
    static UNFOLDED: Cell<bool> = const { Cell::new(false) };
    /// Which of the three ways is chosen, and whether the pointer's on one.
    static CHOSEN: Cell<usize> = const { Cell::new(0) };
    static POINTED: Cell<Option<usize>> = const { Cell::new(None) };
    /// What the key the pointer's on does, said in the ways' place meanwhile.
    static EXPLAINING: Cell<Option<t::Id>> = const { Cell::new(None) };
    /// The remove key has been pressed once, and is asking.
    static ARMED: Cell<bool> = const { Cell::new(false) };
    /// What each row with keys for less and more (by `Stepped`) last said, and what presses have asked of it since.
    static STEPPED: RefCell<[(Steps, Asked); 3]> = RefCell::new(Default::default());
    /// The A's switch is on, as the A last said, and whether the pointer's on it.
    static SETS_ON: Cell<bool> = const { Cell::new(false) };
    static ON_SWITCH: Cell<bool> = const { Cell::new(false) };
}

/// Which time the remove key has asked: an older wait lets it be.
static ASKING: AtomicU32 = AtomicU32::new(0);

/// Which time it's been opened: its refreshing stops when this moves on.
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

fn corners(r: f64) -> CornerRadius {
    CornerRadius { TopLeft: r, TopRight: r, BottomRight: r, BottomLeft: r }
}

fn label(text: &str, size: f64, color: Color, font: &str) -> R<TextBlock> {
    let t = TextBlock::new().map_err(w)?;
    t.SetText(&HSTRING::from(text)).map_err(w)?;
    t.SetFontSize(size).map_err(w)?;
    t.SetFontFamily(&crate::stage::font(font)?).map_err(w)?;
    t.SetForeground(&brush(color)?).map_err(w)?;
    t.SetTextTrimming(TextTrimming::CharacterEllipsis).map_err(w)?;
    Ok(t)
}

fn words(text: &str, size: f64, color: Color) -> R<TextBlock> {
    label(text, size, color, "Segoe UI Variable Text, Segoe UI")
}

fn light(size: f64) -> R<Border> {
    let b = Border::new().map_err(w)?;
    b.SetWidth(size).map_err(w)?;
    b.SetHeight(size).map_err(w)?;
    b.SetCornerRadius(corners(size / 2.0)).map_err(w)?;
    b.SetVerticalAlignment(VerticalAlignment::Center).map_err(w)?;
    b.SetMargin(thickness(0.0, 0.0, 7.0, 0.0)).map_err(w)?;
    Ok(b)
}

/// Where a favorite's own picture goes, `size` across and round: empty, and not there at all, until `show_face` says.
fn face_place(size: f64) -> R<Border> {
    let b = Border::new().map_err(w)?;
    b.SetWidth(size).map_err(w)?;
    b.SetHeight(size).map_err(w)?;
    b.SetCornerRadius(corners(size / 2.0)).map_err(w)?;
    b.SetVerticalAlignment(VerticalAlignment::Center).map_err(w)?;
    b.SetMargin(thickness(0.0, 0.0, FACE_GAP, 0.0)).map_err(w)?;
    b.SetVisibility(Visibility::Collapsed).map_err(w)?;
    Ok(b)
}

/// A favorite's picture as it is on disk: whose it is, and its file's size and time (one that's been fetched again is another
/// picture).
type Face = (String, u64, Option<std::time::SystemTime>);

thread_local! {
    /// The picture in each place for one, the one beside who's on first and then the list's rows': a picture's made only when
    /// what's wanted there isn't what's there, and never each time the remote's looked over.
    static FACES: RefCell<Vec<Option<Face>>> = const { RefCell::new(Vec::new()) };
}

/// Favorite `handle`'s picture, if there's one saved (`crate::face_file` says where): which it is, and its file.
fn face_of(handle: &str) -> Option<(Face, String)> {
    let file = crate::face_file(handle)?;
    let meta = std::fs::metadata(&file).ok().filter(|m| m.is_file())?;
    Some(((handle.to_string(), meta.len(), meta.modified().ok()), file.to_string_lossy().into_owned()))
}

/// Has `place`, the remote's place number `slot` for a picture, `size` across, show `face`; or, with none, nothing, and then the
/// place isn't there, unless `keep_room`: a list whose other rows have pictures keeps its names in line. The picture that was
/// there is taken apart when it leaves, and one that's there already is left as it is.
fn show_face(place: &Border, slot: usize, face: Option<(Face, String)>, keep_room: bool, size: f64, px: f64) -> R<()> {
    let was = FACES.with_borrow(|f| f.get(slot).cloned().flatten());
    let now = face.as_ref().map(|(which, _)| which.clone());
    if now != was {
        if was.is_some() {
            crate::stage::unbuild(&ui(place)?);
        }
        if let Some((_, file)) = &face {
            match crate::toast::picture(file, size, size, crate::toast::Clip::Circle, px) {
                Ok(picture) => place.SetChild(&ui(&picture)?).map_err(w)?,
                // Without what went wrong: that has the file's name in it, which is the favorite's.
                Err(_) => crate::log("remote: a favorite's picture couldn't be shown"),
            }
        }
        FACES.with_borrow_mut(|f| {
            if f.len() <= slot {
                f.resize(slot + 1, None);
            }
            f[slot] = now.clone();
        });
    }
    place.SetVisibility(if now.is_some() || keep_room { Visibility::Visible } else { Visibility::Collapsed }).map_err(w)
}

fn across(items: &[UIElement]) -> R<StackPanel> {
    let row = crate::stage::stack_panel()?;
    row.SetOrientation(Orientation::Horizontal).map_err(w)?;
    for item in items {
        row.Children().map_err(w)?.Append(item).map_err(w)?;
    }
    Ok(row)
}

/// Shows what the set says a moment after a press, when it has acted on it; and again a little later, for one that took longer
/// (a change to the settings is written, then read again, before the set says it).
fn soon() {
    // 120 ms after the press, then 180 more, 300 more, 400 more and 600 more.
    for wait in [120, 300, 600, 1000, 1600] {
        crate::later::after(Duration::from_millis(wait), || crate::meters::on_ui(refresh));
    }
}

/// Says `button` was pressed, to the set the remote's for. A key for less or more shows what it asked for at once.
fn press(button: Button) {
    if let Some(source) = source() {
        crate::screen::press(&source, button);
    }
    let asked = match button {
        Button::QualityDown => Some((Stepped::Top, -1)),
        Button::QualityUp => Some((Stepped::Top, 1)),
        Button::VolumeDown => Some((Stepped::Volume, -1)),
        Button::VolumeUp => Some((Stepped::Volume, 1)),
        Button::FewerSets => Some((Stepped::Sets, -1)),
        Button::MoreSets => Some((Stepped::Sets, 1)),
        _ => None,
    };
    if let Some((row, by)) = asked {
        STEPPED.with_borrow_mut(|rows| {
            let (said, asked) = &mut rows[row as usize];
            asked.press(said, by, Instant::now());
        });
        REMOTE.with_borrow(|r| {
            if let Some(r) = r
                && let Err(e) = show_stepped(r, row)
            {
                crate::log(format!("remote: {e}"));
            }
        });
    }
    soon();
}

/// The rows with keys for less and more.
#[derive(Clone, Copy)]
enum Stepped {
    Top,
    Volume,
    Sets,
}

/// What a row with keys for less and more shows, as the set last said: its value, and what one press after another of the key
/// for less, and of the key for more, would make it, nearest first.
#[derive(Default, PartialEq, Debug, Clone)]
struct Steps {
    now: String,
    lower: Vec<String>,
    higher: Vec<String>,
}

impl Steps {
    /// From the set's words: the value, then the two lists, comma-separated.
    fn read(now: &str, lower: &str, higher: &str) -> Steps {
        let list = |l: &str| l.split(',').filter(|v| !v.is_empty()).map(String::from).collect();
        Steps { now: now.to_string(), lower: list(lower), higher: list(higher) }
    }

    /// What `steps` presses (of the key for less, under 0) from here make it, stopping at the ends.
    fn after(&self, steps: i32) -> &str {
        let way = if steps < 0 { &self.lower } else { &self.higher };
        match (steps.unsigned_abs() as usize).min(way.len()) {
            0 => &self.now,
            n => &way[n - 1],
        }
    }
}

/// What presses of a row's keys have asked for, while the set hasn't said it's done: where they started from and how many steps
/// they've gone, what that makes it, and when the last was.
#[derive(Default, PartialEq, Debug)]
struct Asked {
    from: Steps,
    steps: i32,
    wants: Option<String>,
    at: Option<Instant>,
}

impl Asked {
    /// One more press, `by` one step, while the set says `said`.
    fn press(&mut self, said: &Steps, by: i32, now: Instant) {
        if self.wants.is_none() {
            (self.from, self.steps) = (said.clone(), 0);
        }
        let ends = (-(self.from.lower.len() as i32), self.from.higher.len() as i32);
        self.steps = (self.steps + by).clamp(ends.0, ends.1);
        let wants = self.from.after(self.steps).to_string();
        // Back where it was, or pressed at an end: nothing to wait for.
        self.wants = (wants != said.now).then_some(wants);
        self.at = Some(now);
    }

    /// What the set says, and what was asked for while it's still on its way. That's over when the set says so, or when it's been
    /// too long since the last press, after which the set's word is the one shown.
    fn show<'a>(&mut self, said: &'a Steps, now: Instant) -> (&'a str, Option<String>) {
        let late = self.at.is_none_or(|at| now.duration_since(at) > ASKED_FOR);
        if late || self.wants.as_deref() == Some(said.now.as_str()) {
            self.wants = None;
        }
        (said.now.as_str(), self.wants.clone())
    }
}

/// The remote's closed. What the sets said goes: they say it again when it opens. What a press asked for that's still on its way
/// stays, for as long as it would have: the press went to the set at once, and closing the remote doesn't take it back, so one
/// opened again before the set says it's done shows what was chosen. Forgotten, it showed what was there before, as if the press
/// had been lost, and a press to make up for it went a step too far.
fn put_away(rows: &mut [(Steps, Asked); 3]) {
    for (said, _) in rows {
        *said = Steps::default();
    }
}

/// Shows row `row`'s value: what a press asked for, pulsing, while it's on its way; else what the set says.
fn show_stepped(r: &Remote, row: Stepped) -> R<()> {
    let text = [&r.top, &r.volume, &r.sets_value][row as usize];
    let visual = &r.values[row as usize];
    let (said, wants) = STEPPED.with_borrow_mut(|rows| {
        let (said, asked) = &mut rows[row as usize];
        let (said, wants) = asked.show(said, Instant::now());
        (said.to_string(), wants)
    });
    text.SetText(&HSTRING::from(wants.as_deref().unwrap_or(&said))).map_err(w)?;
    if wants.is_some() {
        visual.StartAnimation(&HSTRING::from("Opacity"), &r.pulse).map_err(w)
    } else {
        visual.StopAnimation(&HSTRING::from("Opacity")).map_err(w)?;
        visual.SetOpacity(1.0).map_err(w)
    }
}

/// A second tap quick on the first is a double tap to XAML, and no tap at all: on key `k`, where every press counts, it's
/// `tapped` again.
pub(crate) fn every_tap_counts(k: &Border, tapped: impl Fn() + Send + 'static) -> R<()> {
    ui(k)?
        .DoubleTapped(&DoubleTappedEventHandler::new(move |_, _| crate::guard(|| {
            tapped();
            Ok(())
        })))
        .map_err(w)?;
    Ok(())
}

fn source() -> Option<String> {
    REMOTE.with_borrow(|r| r.as_ref().map(|r| r.source.clone()))
}

/// A flat key showing `glyph`.
fn key(glyph: &TextBlock, press: Button) -> R<Border> {
    colored_key(glyph, press, [KEY, KEY_OVER, KEY_DOWN])
}

/// A key showing `glyph`, in `colors`: as it is, pointed at, and pressed.
fn colored_key(glyph: &TextBlock, button: Button, colors: [Color; 3]) -> R<Border> {
    tap_key(glyph, colors, move || press(button))
}

/// The same, doing `tapped` when it's tapped.
fn tap_key(glyph: &TextBlock, colors: [Color; 3], tapped: impl Fn() + Send + 'static) -> R<Border> {
    let [rest, over, down] = colors;
    glyph.SetHorizontalAlignment(HorizontalAlignment::Center).map_err(w)?;
    glyph.SetVerticalAlignment(VerticalAlignment::Center).map_err(w)?;
    let b = Border::new().map_err(w)?;
    b.SetBackground(&brush(rest)?).map_err(w)?;
    b.SetCornerRadius(corners(6.0)).map_err(w)?;
    b.SetWidth(40.0).map_err(w)?;
    b.SetHeight(32.0).map_err(w)?;
    b.SetMargin(thickness(0.0, 0.0, 5.0, 0.0)).map_err(w)?;
    b.SetChild(&ui(glyph)?).map_err(w)?;
    let el = ui(&b)?;
    for (color, event) in [(over, 0), (rest, 1), (down, 2), (over, 3)] {
        let face = b.clone();
        let handler = PointerEventHandler::new(move |_, _| crate::guard(|| {
            if let Ok(fill) = brush(color) {
                let _ = face.SetBackground(&fill);
            }
            Ok(())
        }));
        match event {
            0 => el.PointerEntered(&handler),
            1 => el.PointerExited(&handler),
            2 => el.PointerPressed(&handler),
            _ => el.PointerReleased(&handler),
        }
        .map_err(w)?;
    }
    el.Tapped(&TappedEventHandler::new(move |_, _| crate::guard(|| {
        tapped();
        Ok(())
    })))
    .map_err(w)?;
    Ok(b)
}

/// While the pointer's on way `i`, `hint` says what it does; after, what the chosen one does.
fn hints(k: &Border, i: usize, hint: &TextBlock) -> R<()> {
    let el = ui(k)?;
    for entering in [true, false] {
        let hint = hint.clone();
        let handler = PointerEventHandler::new(move |_, _| crate::guard(|| {
            POINTED.set(entering.then_some(i));
            let _ = hint.SetText(&HSTRING::from(WAYS[if entering { i } else { CHOSEN.get() }].t()));
            Ok(())
        }));
        if entering { el.PointerEntered(&handler) } else { el.PointerExited(&handler) }.map_err(w)?;
    }
    Ok(())
}

/// While the pointer's on key `k`, `hint` says what it does (`says`); after, what the chosen way does.
fn explains(k: &Border, says: t::Id, hint: &TextBlock) -> R<()> {
    let el = ui(k)?;
    for entering in [true, false] {
        let hint = hint.clone();
        let handler = PointerEventHandler::new(move |_, _| crate::guard(|| {
            EXPLAINING.set(entering.then_some(says));
            let _ = hint.SetText(&HSTRING::from(hint_text()));
            Ok(())
        }));
        if entering { el.PointerEntered(&handler) } else { el.PointerExited(&handler) }.map_err(w)?;
    }
    Ok(())
}

/// What the hint under the ways says: what the key the pointer's on does, or the way it's on, or the way that's chosen.
fn hint_text() -> &'static str {
    EXPLAINING.get().unwrap_or(WAYS[POINTED.get().unwrap_or(CHOSEN.get())]).t()
}

/// The remove key: the first press only asks, and stops asking after a few seconds.
fn nuke_pressed() {
    if !ARMED.replace(true) {
        let mine = ASKING.fetch_add(1, Ordering::Relaxed) + 1;
        REMOTE.with_borrow(|r| {
            if let Some(r) = r {
                let _ = r.nuke.SetText(&HSTRING::from(t::SURE.t()));
            }
        });
        crate::later::after(STAYS_SURE, move || {
            crate::meters::on_ui(move || {
                if ASKING.load(Ordering::Relaxed) == mine {
                    calm_down();
                }
            })
        });
        return;
    }
    calm_down();
    if let Some(source) = source() {
        crate::screen::press(&source, Button::NukeTv);
    }
    close();
}

fn calm_down() {
    ARMED.set(false);
    ASKING.fetch_add(1, Ordering::Relaxed);
    REMOTE.with_borrow(|r| {
        if let Some(r) = r {
            let _ = r.nuke.SetText(&HSTRING::from(t::NUKE.t()));
        }
    });
}

/// One of the three ways a set can go.
fn way(said: &mut Said, name: t::Id, press: Button, width: f64, last: bool) -> R<Border> {
    let words = words("", 11.0, TEXT)?;
    said.keep(&words, name)?;
    let k = key(&words, press)?;
    k.SetWidth(width).map_err(w)?;
    k.SetHeight(28.0).map_err(w)?;
    if last {
        k.SetMargin(thickness(0.0, 0.0, 0.0, 0.0)).map_err(w)?;
    }
    Ok(k)
}

/// A small key beside the highest quality.
fn stepper(glyph: &str, press: Button) -> R<Border> {
    let k = key(&icon(glyph)?, press)?;
    k.SetWidth(28.0).map_err(w)?;
    k.SetHeight(24.0).map_err(w)?;
    Ok(k)
}

fn logo() -> R<UIElement> {
    const SIDE: usize = 4;
    let (width, height) = (LOGO_PIXELS.0 as usize, LOGO_PIXELS.1 as usize);
    let mut bgra = vec![255u8; width * height * SIDE];
    pms_screen::logo(width, height, 1.0, [BODY.R, BODY.G, BODY.B], |x, y, [r, g, b]| bgra[(y * width + x) * SIDE..][..3].copy_from_slice(&[b, g, r]));
    let image = crate::screen::still_image(&bgra, LOGO_PIXELS, LOGO_SIZE)?;
    let el = ui(&image)?;
    image.SetHorizontalAlignment(HorizontalAlignment::Center).map_err(w)?;
    image.SetMargin(thickness(0.0, 0.0, 0.0, 6.0)).map_err(w)?;
    Ok(el)
}

fn panel(parts: &[UIElement]) -> R<StackPanel> {
    let p = crate::stage::stack_panel()?;
    for part in parts {
        p.Children().map_err(w)?.Append(part).map_err(w)?;
    }
    Ok(p)
}

fn icon(glyph: &str) -> R<TextBlock> {
    label(glyph, 14.0, TEXT, "Segoe Fluent Icons, Segoe MDL2 Assets")
}

/// The A's switch, as Windows' own are: on, filled in the accent with the knob to the right; off, an outline with the knob to the
/// left. Lighter while the pointer's on it.
fn paint_switch(track: &Border, knob: &Border) -> R<()> {
    let (on, over) = (SETS_ON.get(), ON_SWITCH.get());
    track.SetBackground(&brush(match (on, over) {
        (true, false) => ACCENT,
        (true, true) => ACCENT_OVER,
        (false, false) => CLEAR,
        (false, true) => KEY_OVER,
    })?)
    .map_err(w)?;
    track.SetBorderBrush(&brush(if on { ACCENT } else if over { TEXT } else { QUIET })?).map_err(w)?;
    knob.SetBackground(&brush(if on { BODY } else if over { TEXT } else { QUIET })?).map_err(w)?;
    knob.SetHorizontalAlignment(if on { HorizontalAlignment::Right } else { HorizontalAlignment::Left }).map_err(w)
}

/// The A's own: how many TwaTVs may come by themselves, with keys for fewer and more, and under it the switch for whether they do,
/// which is the same as selecting the A. Their words are the A's to say, in `show_status`.
fn sets_part() -> R<(StackPanel, [TextBlock; 4], [Border; 4])> {
    let name = words("", 11.0, QUIET)?;
    name.SetWidth(120.0).map_err(w)?;
    name.SetVerticalAlignment(VerticalAlignment::Center).map_err(w)?;
    let value = words("", 12.0, TEXT)?;
    value.SetWidth(50.0).map_err(w)?;
    value.SetVerticalAlignment(VerticalAlignment::Center).map_err(w)?;
    let (fewer, more) = (stepper(MINUS, Button::FewerSets)?, stepper(PLUS, Button::MoreSets)?);
    more.SetMargin(thickness(0.0, 0.0, 0.0, 0.0)).map_err(w)?;
    every_tap_counts(&fewer, || press(Button::FewerSets))?;
    every_tap_counts(&more, || press(Button::MoreSets))?;
    let how_many = across(&[ui(&name)?, ui(&value)?, ui(&fewer)?, ui(&more)?])?;

    let switch_name = words("", 11.0, QUIET)?;
    switch_name.SetWidth(120.0).map_err(w)?;
    switch_name.SetTextWrapping(TextWrapping::Wrap).map_err(w)?;
    switch_name.SetVerticalAlignment(VerticalAlignment::Center).map_err(w)?;
    let knob = Border::new().map_err(w)?;
    knob.SetWidth(12.0).map_err(w)?;
    knob.SetHeight(12.0).map_err(w)?;
    knob.SetCornerRadius(corners(6.0)).map_err(w)?;
    knob.SetMargin(thickness(3.0, 0.0, 3.0, 0.0)).map_err(w)?;
    knob.SetVerticalAlignment(VerticalAlignment::Center).map_err(w)?;
    let track = Border::new().map_err(w)?;
    track.SetWidth(40.0).map_err(w)?;
    track.SetHeight(20.0).map_err(w)?;
    track.SetCornerRadius(corners(10.0)).map_err(w)?;
    track.SetBorderThickness(thickness(1.0, 1.0, 1.0, 1.0)).map_err(w)?;
    track.SetVerticalAlignment(VerticalAlignment::Center).map_err(w)?;
    track.SetChild(&ui(&knob)?).map_err(w)?;
    let state = words("", 12.0, TEXT)?;
    state.SetMargin(thickness(8.0, 0.0, 0.0, 0.0)).map_err(w)?;
    state.SetVerticalAlignment(VerticalAlignment::Center).map_err(w)?;
    // All of the line is the switch, as a checkbox's words are; a clear background, so that it takes the pointer between them too.
    let switch = Border::new().map_err(w)?;
    switch.SetBackground(&brush(CLEAR)?).map_err(w)?;
    switch.SetMinHeight(28.0).map_err(w)?;
    switch.SetMargin(thickness(0.0, 6.0, 0.0, 0.0)).map_err(w)?;
    switch.SetChild(&ui(&across(&[ui(&switch_name)?, ui(&track)?, ui(&state)?])?)?).map_err(w)?;
    paint_switch(&track, &knob)?;
    let el = ui(&switch)?;
    for entering in [true, false] {
        let (track, knob) = (track.clone(), knob.clone());
        let handler = PointerEventHandler::new(move |_, _| crate::guard(|| {
            ON_SWITCH.set(entering);
            let _ = paint_switch(&track, &knob);
            Ok(())
        }));
        if entering { el.PointerEntered(&handler) } else { el.PointerExited(&handler) }.map_err(w)?;
    }
    // A click on the A itself, which switches them.
    let switched = || {
        if let Some(source) = source() {
            crate::screen::click(&source);
        }
        soon();
    };
    el.Tapped(&TappedEventHandler::new(move |_, _| crate::guard(|| {
        switched();
        Ok(())
    })))
    .map_err(w)?;
    every_tap_counts(&switch, switched)?;

    let part = panel(&[ui(&how_many)?, ui(&switch)?])?;
    part.SetMargin(thickness(0.0, 10.0, 0.0, 0.0)).map_err(w)?;
    part.SetVisibility(Visibility::Collapsed).map_err(w)?;
    Ok((part, [name, value, switch_name, state], [fewer, more, track, knob]))
}

/// Words that say `text`, kept in `said`.
fn kept(said: &mut Said, text: t::Id, size: f64, color: Color) -> R<TextBlock> {
    let block = words("", size, color)?;
    said.keep(&block, text)?;
    Ok(block)
}

fn build(root: &XamlRoot) -> R<Remote> {
    let mut said = Said::default();
    let state = words("", 11.0, QUIET)?;
    let dot = light(8.0)?;
    let top = across(&[ui(&dot)?, ui(&state)?])?;
    let handle = words("", 15.0, TEXT)?;
    handle.SetFontWeight(windows::UI::Text::FontWeight { Weight: 600 }).map_err(w)?;
    handle.SetMargin(thickness(0.0, 3.0, 0.0, 0.0)).map_err(w)?;
    handle.SetVerticalAlignment(VerticalAlignment::Center).map_err(w)?;
    // Their own picture, left of the name, when there's one. The room over the line is each one's own, so that with neither
    // there the line takes none.
    let face = face_place(HEAD_FACE)?;
    face.SetMargin(thickness(0.0, 3.0, FACE_GAP, 0.0)).map_err(w)?;
    let who = across(&[ui(&face)?, ui(&handle)?])?;
    let title = words("", 12.0, TEXT)?;
    title.SetTextWrapping(TextWrapping::Wrap).map_err(w)?;
    title.SetMaxLines(2).map_err(w)?;
    title.SetMargin(thickness(0.0, 2.0, 0.0, 0.0)).map_err(w)?;
    let about = words("", 11.0, QUIET)?;
    about.SetTextWrapping(TextWrapping::Wrap).map_err(w)?;
    about.SetMargin(thickness(0.0, 3.0, 0.0, 0.0)).map_err(w)?;
    let lowered = words("", 11.0, LOWERED)?;
    lowered.SetTextWrapping(TextWrapping::Wrap).map_err(w)?;
    lowered.SetMargin(thickness(0.0, 2.0, 0.0, 0.0)).map_err(w)?;
    let fallback = words("", 11.0, FALLBACK)?;
    fallback.SetTextWrapping(TextWrapping::Wrap).map_err(w)?;
    fallback.SetMargin(thickness(0.0, 2.0, 0.0, 0.0)).map_err(w)?;
    let via = words("", 11.0, QUIET)?;
    via.SetTextWrapping(TextWrapping::Wrap).map_err(w)?;
    via.SetMargin(thickness(0.0, 2.0, 0.0, 0.0)).map_err(w)?;
    // Live video wanted and no Streamlink: what's wrong, and the way to the settings that fix it.
    let warn_words = words("", 12.0, WARN_TEXT)?;
    warn_words.SetTextWrapping(TextWrapping::Wrap).map_err(w)?;
    let fix_words = kept(&mut said, t::GET_STREAMLINK, 12.0, BODY)?;
    fix_words.SetFontWeight(windows::UI::Text::FontWeight { Weight: 600 }).map_err(w)?;
    let fix = colored_key(&fix_words, Button::AddFavorite, [ACCENT, ACCENT_OVER, ACCENT_DOWN])?;
    fix.SetWidth(f64::NAN).map_err(w)?;
    fix.SetHorizontalAlignment(HorizontalAlignment::Stretch).map_err(w)?;
    fix.SetMargin(thickness(0.0, 8.0, 0.0, 0.0)).map_err(w)?;
    let warn = Border::new().map_err(w)?;
    warn.SetBackground(&brush(WARN)?).map_err(w)?;
    warn.SetBorderBrush(&brush(WARN_EDGE)?).map_err(w)?;
    warn.SetBorderThickness(thickness(1.0, 1.0, 1.0, 1.0)).map_err(w)?;
    warn.SetCornerRadius(corners(6.0)).map_err(w)?;
    warn.SetPadding(thickness(8.0, 6.0, 8.0, 8.0)).map_err(w)?;
    warn.SetMargin(thickness(0.0, 8.0, 0.0, 0.0)).map_err(w)?;
    warn.SetChild(&ui(&panel(&[ui(&warn_words)?, ui(&fix)?])?)?).map_err(w)?;
    warn.SetVisibility(Visibility::Collapsed).map_err(w)?;

    let plan = words("", 11.0, TEXT)?;
    plan.SetTextWrapping(TextWrapping::Wrap).map_err(w)?;
    plan.SetMargin(thickness(0.0, 6.0, 0.0, 0.0)).map_err(w)?;

    let power_glyph = icon(POWER)?;
    let sound = icon(SOUND_OFF)?;
    let power = key(&power_glyph, Button::TvPower)?;
    let mute = key(&sound, Button::Mute)?;
    let up = key(&icon(UP)?, Button::ChannelUp)?;
    let down = key(&icon(DOWN)?, Button::ChannelDown)?;
    for k in [&power, &mute, &up, &down] {
        k.SetWidth(54.0).map_err(w)?;
    }
    down.SetMargin(thickness(0.0, 0.0, 0.0, 0.0)).map_err(w)?;
    let keys = across(&[ui(&power)?, ui(&mute)?, ui(&up)?, ui(&down)?])?;
    keys.SetMargin(thickness(0.0, 10.0, 0.0, 0.0)).map_err(w)?;
    // Under them, the TwaTV big, in Twaterama, and what it's playing on Twitch: a click on the set itself does neither.
    let rama_words = kept(&mut said, t::TWATERAMA, 12.0, BODY)?;
    rama_words.SetFontWeight(windows::UI::Text::FontWeight { Weight: 600 }).map_err(w)?;
    let rama = colored_key(&rama_words, Button::Twaterama, [ACCENT, ACCENT_OVER, ACCENT_DOWN])?;
    let page = key(&kept(&mut said, t::TWITCH_PAGE, 12.0, TEXT)?, Button::TwitchPage)?;
    for k in [&rama, &page] {
        k.SetWidth((INSIDE - 5.0) / 2.0).map_err(w)?;
    }
    page.SetMargin(thickness(0.0, 0.0, 0.0, 0.0)).map_err(w)?;
    let big = across(&[ui(&rama)?, ui(&page)?])?;
    big.SetMargin(thickness(0.0, 5.0, 0.0, 0.0)).map_err(w)?;

    let (follow, stay, only) = (way(&mut said, t::FOLLOW, Button::Follow, 66.0, false)?, way(&mut said, t::STAY, Button::Stay, 74.0, false)?, way(&mut said, t::ONLY, Button::Only, INSIDE - 66.0 - 74.0 - 2.0 * 5.0, true)?);
    let ways = across(&[ui(&follow)?, ui(&stay)?, ui(&only)?])?;
    ways.SetMargin(thickness(0.0, 2.0, 0.0, 0.0)).map_err(w)?;
    // Read across, it's a sentence: this TwaTV plays favorites, this stream, or this channel. Under it, what that means.
    let plays = kept(&mut said, t::PLAYS, 11.0, QUIET)?;
    plays.SetMargin(thickness(0.0, 10.0, 0.0, 0.0)).map_err(w)?;
    let way_hint = words(WAYS[0].t(), 11.0, QUIET)?;
    way_hint.SetTextWrapping(TextWrapping::Wrap).map_err(w)?;
    way_hint.SetMargin(thickness(0.0, 4.0, 0.0, 0.0)).map_err(w)?;
    for (i, k) in [&follow, &stay, &only].into_iter().enumerate() {
        hints(k, i, &way_hint)?;
    }
    for (k, says) in [(&power, t::POWER_SAYS), (&mute, t::SOUND_SAYS), (&up, t::UP_SAYS), (&down, t::DOWN_SAYS), (&rama, t::TWATERAMA_SAYS), (&page, t::TWITCH_PAGE_SAYS)] {
        explains(k, says, &way_hint)?;
    }

    let every = kept(&mut said, t::ALL_TWATVS, 11.0, QUIET)?;
    every.SetMargin(thickness(0.0, 10.0, 0.0, 2.0)).map_err(w)?;
    let name = kept(&mut said, t::TOP_QUALITY, 11.0, QUIET)?;
    name.SetWidth(120.0).map_err(w)?;
    name.SetVerticalAlignment(VerticalAlignment::Center).map_err(w)?;
    let top_value = words("", 12.0, TEXT)?;
    top_value.SetWidth(50.0).map_err(w)?;
    top_value.SetVerticalAlignment(VerticalAlignment::Center).map_err(w)?;
    let (lower, higher) = (stepper(MINUS, Button::QualityDown)?, stepper(PLUS, Button::QualityUp)?);
    higher.SetMargin(thickness(0.0, 0.0, 0.0, 0.0)).map_err(w)?;
    every_tap_counts(&lower, || press(Button::QualityDown))?;
    every_tap_counts(&higher, || press(Button::QualityUp))?;
    let quality = across(&[ui(&name)?, ui(&top_value)?, ui(&lower)?, ui(&higher)?])?;
    quality.SetMargin(thickness(0.0, 2.0, 0.0, 0.0)).map_err(w)?;

    let loud_name = kept(&mut said, t::VOLUME, 11.0, QUIET)?;
    loud_name.SetWidth(120.0).map_err(w)?;
    loud_name.SetVerticalAlignment(VerticalAlignment::Center).map_err(w)?;
    let loud_value = words("", 12.0, TEXT)?;
    loud_value.SetWidth(50.0).map_err(w)?;
    loud_value.SetVerticalAlignment(VerticalAlignment::Center).map_err(w)?;
    let (quieter, louder) = (stepper(MINUS, Button::VolumeDown)?, stepper(PLUS, Button::VolumeUp)?);
    louder.SetMargin(thickness(0.0, 0.0, 0.0, 0.0)).map_err(w)?;
    every_tap_counts(&quieter, || press(Button::VolumeDown))?;
    every_tap_counts(&louder, || press(Button::VolumeUp))?;
    let loudness = across(&[ui(&loud_name)?, ui(&loud_value)?, ui(&quieter)?, ui(&louder)?])?;
    loudness.SetMargin(thickness(0.0, 4.0, 0.0, 0.0)).map_err(w)?;

    let heading = words(t::FAVORITES.t(), 11.0, QUIET)?;
    heading.SetWidth(INSIDE - 28.0).map_err(w)?;
    heading.SetTextWrapping(TextWrapping::Wrap).map_err(w)?;
    heading.SetVerticalAlignment(VerticalAlignment::Center).map_err(w)?;
    let another = stepper(PLUS, Button::AddFavorite)?;
    another.SetMargin(thickness(0.0, 0.0, 0.0, 0.0)).map_err(w)?;
    let heading_row = across(&[ui(&heading)?, ui(&another)?])?;
    heading_row.SetMargin(thickness(0.0, 10.0, 0.0, 3.0)).map_err(w)?;
    // With no favorites, there's nothing for it to show: this is what it needs first, so it's the biggest thing there.
    let first_words = kept(&mut said, t::FIRST_FAVORITE, 12.0, BODY)?;
    first_words.SetFontWeight(windows::UI::Text::FontWeight { Weight: 600 }).map_err(w)?;
    let first = colored_key(&first_words, Button::AddFavorite, [ACCENT, ACCENT_OVER, ACCENT_DOWN])?;
    first.SetWidth(f64::NAN).map_err(w)?;
    first.SetHorizontalAlignment(HorizontalAlignment::Stretch).map_err(w)?;
    first.SetHeight(36.0).map_err(w)?;
    first.SetMargin(thickness(0.0, 12.0, 0.0, 0.0)).map_err(w)?;
    let nuke = kept(&mut said, t::NUKE, 11.0, QUIET)?;
    let nuke_key = tap_key(&nuke, [KEY, KEY_OVER, KEY_DOWN], nuke_pressed)?;
    nuke_key.SetWidth(f64::NAN).map_err(w)?;
    nuke_key.SetHorizontalAlignment(HorizontalAlignment::Stretch).map_err(w)?;
    nuke_key.SetHeight(28.0).map_err(w)?;
    nuke_key.SetMargin(thickness(0.0, 10.0, 0.0, 0.0)).map_err(w)?;
    let list = crate::stage::stack_panel()?;
    let mut rows = Vec::new();
    // One more row than there are favorites shown: the one that folds the offline away.
    for i in 0..=ROWS {
        let (dot, name) = (light(6.0)?, words("", 12.0, TEXT)?);
        name.SetVerticalAlignment(VerticalAlignment::Center).map_err(w)?;
        // A row with no picture, among rows that have one, shows the place for it, so that it doesn't look left out by mistake.
        let face = face_place(ROW_FACE)?;
        face.SetBackground(&brush(KEY)?).map_err(w)?;
        let line = Border::new().map_err(w)?;
        line.SetCornerRadius(corners(4.0)).map_err(w)?;
        line.SetPadding(thickness(6.0, 3.0, 6.0, 3.0)).map_err(w)?;
        line.SetBackground(&brush(CLEAR)?).map_err(w)?;
        line.SetChild(&ui(&across(&[ui(&dot)?, ui(&face)?, ui(&name)?])?)?).map_err(w)?;
        ui(&line)?
            .Tapped(&TappedEventHandler::new(move |_, _| crate::guard(|| {
                match ROWS_DO.with_borrow(|rows| rows.get(i).copied()) {
                    Some(Some(pick)) => {
                        if let Some(source) = source() {
                            crate::screen::tune(&source, pick);
                        }
                        soon();
                    }
                    Some(None) => {
                        UNFOLDED.set(!UNFOLDED.get());
                        refresh();
                    }
                    None => {}
                }
                Ok(())
            })))
            .map_err(w)?;
        list.Children().map_err(w)?.Append(&ui(&line)?).map_err(w)?;
        rows.push((line, dot, face, name));
    }

    // The picture: as wide as the remote's inside, 16 to 9, black until there's something on it, and not there at all
    // until there's video to show.
    let preview = Border::new().map_err(w)?;
    preview.SetWidth(INSIDE).map_err(w)?;
    preview.SetHeight(PREVIEW_HEIGHT).map_err(w)?;
    preview.SetBackground(&brush(rgb(0, 0, 0))?).map_err(w)?;
    preview.SetCornerRadius(corners(4.0)).map_err(w)?;
    preview.SetMargin(thickness(0.0, 8.0, 0.0, 4.0)).map_err(w)?;
    preview.SetVisibility(Visibility::Collapsed).map_err(w)?;
    let head = panel(&[ui(&top)?, ui(&who)?, ui(&title)?, ui(&about)?, ui(&lowered)?, ui(&fallback)?, ui(&preview)?, ui(&via)?, ui(&warn)?])?;
    let controls = panel(&[ui(&keys)?, ui(&big)?, ui(&plays)?, ui(&ways)?, ui(&way_hint)?, ui(&every)?, ui(&quality)?, ui(&loudness)?, ui(&first)?, ui(&heading_row)?, ui(&list)?, ui(&nuke_key)?])?;
    let (sets, [sets_name, sets_value, switch_name, switch_state], [fewer, more, track, knob]) = sets_part()?;
    let body = panel(&[logo()?, ui(&head)?, ui(&plan)?, ui(&sets)?, ui(&controls)?])?;
    let whole = Border::new().map_err(w)?;
    whole.SetBackground(&brush(BODY)?).map_err(w)?;
    whole.SetBorderBrush(&brush(EDGE)?).map_err(w)?;
    whole.SetBorderThickness(thickness(1.0, 1.0, 1.0, 1.0)).map_err(w)?;
    whole.SetCornerRadius(corners(10.0)).map_err(w)?;
    whole.SetPadding(thickness(12.0, 10.0, 12.0, 12.0)).map_err(w)?;
    whole.SetWidth(WIDTH).map_err(w)?;
    whole.SetChild(&ui(&body)?).map_err(w)?;
    let el = ui(&whole)?;
    crate::remote::follow_pointer(&el)?;

    let popup = Popup::new().map_err(w)?;
    popup.SetChild(&el).map_err(w)?;
    popup.SetShouldConstrainToRootBounds(false).map_err(w)?;
    popup.SetXamlRoot(root).map_err(w)?;
    // The values of the rows with keys for less and more breathe while what a press asked for is on its way: their visuals, asked
    // for once (each is slow to get), and one pulse for them all, made once too.
    let visual = |t: &TextBlock| ElementCompositionPreview::GetElementVisual(&ui(t)?).map_err(w);
    let values = [visual(&top_value)?, visual(&loud_value)?, visual(&sets_value)?];
    let pulse = values[0].Compositor().and_then(|c| c.CreateScalarKeyFrameAnimation()).map_err(w)?;
    pulse.InsertKeyFrame(0.0, 1.0).map_err(w)?;
    pulse.InsertKeyFrame(0.5, 0.3).map_err(w)?;
    pulse.InsertKeyFrame(1.0, 1.0).map_err(w)?;
    pulse.SetDuration(TimeSpan { Duration: PULSE_MS * 10_000 }).map_err(w)?;
    pulse.SetIterationBehavior(AnimationIterationBehavior::Forever).map_err(w)?;
    Ok(Remote { values, pulse, popup, head, controls, handle, face, state, light: dot, title, about, lowered, fallback, preview, via, warn, warn_words, plan, power, follow, stay, only, way_hint, nuke, top: top_value, volume: loud_value, sound, heading, heading_row, first, rows, sets, sets_name, said, sets_value, fewer, more, switch_name, track, knob, switch_state, source: String::new(), placed: None })
}

thread_local! {
    /// The set whose bigger picture is asked for, the offer of it that's showing (0: none yet), and the sprite it's shown
    /// on, made once and kept (stage.rs: a visual that's been on screen is never freed).
    static PREVIEWING: RefCell<(String, u64)> = const { RefCell::new((String::new(), 0)) };
    static PREVIEW_SPRITE: RefCell<Option<windows::UI::Composition::SpriteVisual>> = const { RefCell::new(None) };
}

/// The bigger picture of what `r`'s set is playing: asked for while there's `video` and the remote's up, and shown once
/// its player offers it (a second or so after). Another set's, or none, is no longer asked for.
fn show_preview(r: &Remote, video: bool) -> R<()> {
    let (was, showing) = PREVIEWING.with_borrow(|p| p.clone());
    if !was.is_empty() && (was != r.source || !video) {
        crate::screen::want_preview(&was, None);
        PREVIEWING.with_borrow_mut(|p| *p = (String::new(), 0));
    }
    if !video {
        return r.preview.SetVisibility(Visibility::Collapsed).map_err(w);
    }
    // In the display's own pixels: a picture made the size it's shown.
    let scale = r.placed.as_ref().and_then(|(root, ..)| root.RasterizationScale().ok()).unwrap_or(1.0);
    crate::screen::want_preview(&r.source, Some(((INSIDE * scale).round() as u32, (PREVIEW_HEIGHT * scale).round() as u32)));
    let showing = if was == r.source { showing } else { 0 };
    // A brush only for an offer that isn't on show already: one made at every refresh of the remote was a surface, a brush, a
    // process opened and a handle copied, a few million cycles of the taskbar's thread each time, for nothing.
    let Some((offer, made)) = crate::screen::preview_if_new(&r.source, &r.preview, showing) else {
        PREVIEWING.with_borrow_mut(|p| *p = (r.source.clone(), 0));
        // Not offered yet (its player's only just been asked), or not to be had (a set Windows' own player plays): no
        // picture until there is one, and a look again soon, not at the next of the remote's own.
        if showing == 0 && was != r.source {
            soon();
        }
        return r.preview.SetVisibility(Visibility::Collapsed).map_err(w);
    };
    if let Some(brush) = made {
        let sprite = match PREVIEW_SPRITE.with_borrow(Clone::clone) {
            Some(sprite) => sprite,
            None => {
                let sprite = crate::stage::sprite(&crate::meters::compositor(&r.preview)?)?;
                ElementCompositionPreview::SetElementChildVisual(&ui(&r.preview)?, &sprite.cast::<Visual>().map_err(w)?).map_err(w)?;
                PREVIEW_SPRITE.with_borrow_mut(|kept| *kept = Some(sprite.clone()));
                sprite
            }
        };
        sprite.SetSize(windows_numerics::Vector2 { X: INSIDE as f32, Y: PREVIEW_HEIGHT as f32 }).map_err(w)?;
        sprite.SetBrush(&brush?).map_err(w)?;
        PREVIEWING.with_borrow_mut(|p| *p = (r.source.clone(), offer));
    }
    r.preview.SetVisibility(Visibility::Visible).map_err(w)
}

/// The remote's closed: no bigger picture is wanted of anything.
fn end_preview() {
    let (was, _) = PREVIEWING.with_borrow_mut(std::mem::take);
    if !was.is_empty() {
        crate::screen::want_preview(&was, None);
    }
}

/// What a set says about itself.
#[derive(Default, PartialEq, Debug)]
struct Info {
    handle: String,
    title: String,
    category: String,
    quality: String,
    /// Why the quality's lowered, if it is.
    low: String,
    /// That Windows' own player is playing it, and why, if it is.
    old: String,
    state: String,
    plan: String,
    /// Where the picture comes from, and what's missing.
    via: String,
    warn: String,
    /// The highest quality, for every set, and how loud they are, with what their keys would make them.
    top: Steps,
    volume: Steps,
    /// How many seconds ago it last looked at who's live.
    seen: Option<u64>,
    favorites: Vec<(String, bool)>,
    /// The A's: how many TwaTVs may come by themselves, whether they do, and the fewest and most there can be; and what it calls
    /// the number and the switch, and on and off.
    sets: Option<(u32, bool, u32, u32)>,
    sets_words: [String; 4],
    /// It's showing a channel live, as its light says.
    live: bool,
    /// The favorites' own pictures are shown, where there are any.
    faces: bool,
}

fn read(info: &str) -> Info {
    let mut out = Info::default();
    for line in info.lines() {
        match line.split('\t').collect::<Vec<_>>().as_slice() {
            ["now", handle, title, category, quality, state] => {
                (out.handle, out.title, out.category, out.quality, out.state) = (handle.to_string(), title.to_string(), category.to_string(), quality.to_string(), state.to_string());
            }
            // A line separator is where a new line starts: the info's lines can't hold one.
            ["how", plan] => out.plan = plan.replace('\u{2028}', "\n"),
            ["low", why] => out.low = why.to_string(),
            ["old", why] => out.old = why.to_string(),
            ["via", via] => out.via = via.to_string(),
            ["warn", warn] => out.warn = warn.to_string(),
            ["top", top, lower, higher] => out.top = Steps::read(top, lower, higher),
            ["vol", volume, quieter, louder] => out.volume = Steps::read(volume, quieter, louder),
            ["seen", ago] => out.seen = ago.parse().ok(),
            ["live", live] => out.live = *live == "1",
            ["faces", on] => out.faces = *on == "1",
            ["fav", handle, live] => out.favorites.push((handle.to_string(), *live != "0")),
            ["sets", more, on, fewest, most] => {
                // A list's made of what's between them: numbers no screen of ours says are no numbers.
                let said = more.parse().ok().zip(fewest.parse().ok()).zip(most.parse().ok()).map(|((more, fewest), most): ((u32, u32), u32)| (more, *on != "0", fewest, most));
                out.sets = said.filter(|(more, _, fewest, most)| fewest <= more && more <= most && *most <= SETS_MOST);
            }
            ["sets_words", how_many, switch, yes, no] => out.sets_words = [how_many, switch, yes, no].map(|t| t.to_string()),
            _ => {}
        }
    }
    out
}

/// More sets than any taskbar has room for.
const SETS_MOST: u32 = 64;

/// A line that isn't there takes no room.
fn say(t: &TextBlock, text: &str) -> R<()> {
    t.SetText(&HSTRING::from(text)).map_err(w)?;
    t.SetVisibility(if text.is_empty() { Visibility::Collapsed } else { Visibility::Visible }).map_err(w)
}

/// The heading over the favorites, with how fresh they are.
fn heading_text(seen: Option<u64>) -> String {
    match seen {
        Some(ago) if ago < 5 => t::CHECKED_NOW.t().into(),
        Some(ago) if ago < 90 => t::CHECKED_SECONDS.with(&[("n", &ago)]),
        Some(ago) => t::CHECKED_MINUTES.with(&[("n", &(ago / 60))]),
        None => t::FAVORITES.t().into(),
    }
}

fn show_status(r: &Remote) -> R<()> {
    let Some(screen) = crate::screen::status(&r.source) else { return Ok(()) };
    // A key asking whether it's sure goes on asking, in the new words: what it asks doesn't go back to what it was.
    if r.said.follow()? && ARMED.get() {
        r.nuke.SetText(&HSTRING::from(t::SURE.t())).map_err(w)?;
    }
    let info = read(&crate::screen::info(&r.source).unwrap_or_default());
    let shown = |on: bool| if on { Visibility::Visible } else { Visibility::Collapsed };
    r.head.SetVisibility(shown(!screen.note)).map_err(w)?;
    r.controls.SetVisibility(shown(!screen.note)).map_err(w)?;
    let sets = info.sets.filter(|_| screen.note);
    r.sets.SetVisibility(shown(sets.is_some())).map_err(w)?;
    if let Some((more, on, fewest, most)) = sets {
        let [how_many, switch, yes, no] = &info.sets_words;
        r.sets_name.SetText(&HSTRING::from(how_many.as_str())).map_err(w)?;
        let steps = Steps { now: more.to_string(), lower: (fewest..more).rev().map(|n| n.to_string()).collect(), higher: (more + 1..=most).map(|n| n.to_string()).collect() };
        STEPPED.with_borrow_mut(|rows| rows[Stepped::Sets as usize].0 = steps);
        show_stepped(r, Stepped::Sets)?;
        // A key that can go no further is dimmed; pressing it does nothing.
        ui(&r.fewer)?.SetOpacity(if more > fewest { 1.0 } else { 0.4 }).map_err(w)?;
        ui(&r.more)?.SetOpacity(if more < most { 1.0 } else { 0.4 }).map_err(w)?;
        r.switch_name.SetText(&HSTRING::from(switch.as_str())).map_err(w)?;
        r.switch_state.SetText(&HSTRING::from(if on { yes.as_str() } else { no.as_str() })).map_err(w)?;
        SETS_ON.set(on);
        paint_switch(&r.track, &r.knob)?;
    }
    if screen.note {
        return say(&r.plan, &info.plan);
    }
    let live = info.live;
    r.light.SetBackground(&brush(if live { LIVE } else { NOT_LIVE })?).map_err(w)?;
    say(&r.state, &info.state)?;
    say(&r.handle, &info.handle)?;
    // Their own picture, left of the name; and a name too long for what's left of the line ends in dots rather than being cut.
    let px = r.placed.as_ref().and_then(|(root, ..)| root.RasterizationScale().ok()).unwrap_or(1.0);
    let face = info.faces.then_some(info.handle.as_str()).and_then(face_of);
    r.handle.SetMaxWidth(if face.is_some() { INSIDE - HEAD_FACE - FACE_GAP } else { INSIDE }).map_err(w)?;
    show_face(&r.face, 0, face, false, HEAD_FACE, px)?;
    say(&r.title, &info.title)?;
    let about: Vec<&str> = [info.category.as_str(), info.quality.as_str()].into_iter().filter(|t| !t.is_empty()).collect();
    say(&r.about, &about.join("  ·  "))?;
    say(&r.lowered, &info.low)?;
    say(&r.fallback, &info.old)?;
    // Live video (its line says what plays it): the picture, bigger.
    show_preview(r, live && !info.via.is_empty())?;
    say(&r.via, &info.via)?;
    say(&r.warn_words, &info.warn)?;
    r.warn.SetVisibility(if info.warn.is_empty() { Visibility::Collapsed } else { Visibility::Visible }).map_err(w)?;
    say(&r.plan, if screen.tv_on { &info.plan } else { "" })?;
    r.follow.SetBackground(&brush(if screen.shuffle { KEY } else { ACCENT })?).map_err(w)?;
    r.stay.SetBackground(&brush(if screen.shuffle && !screen.only { ACCENT } else { KEY })?).map_err(w)?;
    r.only.SetBackground(&brush(if screen.only { ACCENT } else { KEY })?).map_err(w)?;
    CHOSEN.set(if screen.only { 2 } else if screen.shuffle { 1 } else { 0 });
    r.way_hint.SetText(&HSTRING::from(hint_text())).map_err(w)?;
    STEPPED.with_borrow_mut(|rows| (rows[Stepped::Top as usize].0, rows[Stepped::Volume as usize].0) = (info.top, info.volume));
    show_stepped(r, Stepped::Top)?;
    show_stepped(r, Stepped::Volume)?;
    r.heading.SetText(&HSTRING::from(heading_text(info.seen))).map_err(w)?;
    r.sound.SetText(&HSTRING::from(if screen.muted { SOUND_OFF } else { SOUND_ON })).map_err(w)?;
    r.power.SetBackground(&brush(if screen.tv_on { KEY } else { ACCENT })?).map_err(w)?;
    let none = info.favorites.is_empty();
    r.heading_row.SetVisibility(if none { Visibility::Collapsed } else { Visibility::Visible }).map_err(w)?;
    r.first.SetVisibility(if none { Visibility::Visible } else { Visibility::Collapsed }).map_err(w)?;
    let shown = listed(&info.favorites, UNFOLDED.get(), ROWS);
    ROWS_DO.with_borrow_mut(|rows| *rows = shown.iter().map(|row| row.pick).collect());
    // Each favorite's own picture, left of its name. With one on any row, every favorite's row keeps the place for one.
    let mut faces: Vec<Option<(Face, String)>> = shown.iter().map(|row| row.pick.filter(|_| info.faces).and_then(|_| face_of(&row.words))).collect();
    let any = faces.iter().any(Option::is_some);
    for (i, (line, dot, face, name)) in r.rows.iter().enumerate() {
        show_face(face, i + 1, faces.get_mut(i).and_then(Option::take), any && shown.get(i).is_some_and(|row| row.pick.is_some()), ROW_FACE, px)?;
        match shown.get(i) {
            Some(row) => {
                let on = row.pick.is_some() && row.words == info.handle;
                line.SetVisibility(Visibility::Visible).map_err(w)?;
                line.SetBackground(&brush(if on { KEY } else { CLEAR })?).map_err(w)?;
                dot.SetVisibility(if row.pick.is_some() { Visibility::Visible } else { Visibility::Collapsed }).map_err(w)?;
                dot.SetBackground(&brush(if row.live { LIVE } else { NOT_LIVE })?).map_err(w)?;
                name.SetText(&HSTRING::from(row.words.as_str())).map_err(w)?;
                name.SetForeground(&brush(if on { ACCENT } else if row.live { TEXT } else { QUIET })?).map_err(w)?;
            }
            None => line.SetVisibility(Visibility::Collapsed).map_err(w)?,
        }
    }
    Ok(())
}

/// A row of the favorites as the remote lists them.
#[derive(PartialEq, Debug)]
struct Row {
    words: String,
    live: bool,
    /// Its place among your favorites, from 1, to tune to; None: the row that folds the offline ones away, or shows them.
    pick: Option<u32>,
}

/// Your favorites as the remote lists them: the live ones in your order, then the offline ones folded into one row, or, `unfolded`,
/// listed after it. At most `room` favorites.
fn listed(favorites: &[(String, bool)], unfolded: bool, room: usize) -> Vec<Row> {
    let fav = |(i, (handle, live)): (usize, &(String, bool))| Row { words: handle.clone(), live: *live, pick: Some(i as u32 + 1) };
    let mut rows: Vec<Row> = favorites.iter().enumerate().filter(|(_, f)| f.1).map(fav).take(room).collect();
    let offline: Vec<Row> = favorites.iter().enumerate().filter(|(_, f)| !f.1).map(fav).collect();
    if !offline.is_empty() && rows.len() < room {
        let words = if unfolded { t::HIDE_OFFLINE.t().to_string() } else { t::OFFLINE.with(&[("n", &offline.len())]) };
        rows.push(Row { words, live: false, pick: None });
        if unfolded {
            let left = room - (rows.len() - 1);
            rows.extend(offline.into_iter().take(left));
        }
    }
    rows
}

fn refresh() {
    REMOTE.with_borrow(|r| {
        let Some(r) = r else { return };
        // The loop that asks for this sleeps between its looks, so one more can be on its way when the remote closes: and
        // showing a closed remote what's on would ask its set for the bigger picture again, with nothing to say stop.
        if !r.popup.IsOpen().unwrap_or(false) {
            return;
        }
        // What's in it can make it taller or shorter: it stays above the set either way.
        let done = show_status(r).and_then(|()| match &r.placed {
            Some((root, left, top, width)) => crate::remote::place(&r.popup, root, *left, *top, *width),
            None => Ok(()),
        });
        if let Err(e) = done {
            crate::log(format!("remote: {e}"));
        }
    });
}

/// Whether it's open, for any screen.
pub(crate) fn any_up() -> bool {
    REMOTE.with_borrow(|r| r.as_ref().is_some_and(|r| r.popup.IsOpen().unwrap_or(false)))
}

/// Whether it's open, for the screen called `source`.
pub(crate) fn is_up(source: &str) -> bool {
    REMOTE.with_borrow(|r| r.as_ref().is_some_and(|r| r.source == source && r.popup.IsOpen().unwrap_or(false)))
}

/// Opens it for the screen called `source`, whose cell starts at `left` and `top` and is `width` wide.
pub(crate) fn show(root: &XamlRoot, source: &str, left: f64, top: f64, width: f64) -> R<()> {
    if REMOTE.with_borrow(Option::is_none) {
        let built = build(root)?;
        REMOTE.with_borrow_mut(|r| *r = Some(built));
    }
    let was_open = REMOTE.with_borrow_mut(|r| -> R<bool> {
        let r = r.as_mut().ok_or("no remote")?;
        r.source = source.to_string();
        r.placed = Some((root.clone(), left, top, width));
        show_status(r)?;
        crate::remote::place(&r.popup, root, left, top, width)?;
        let open = r.popup.IsOpen().map_err(w)?;
        r.popup.SetIsOpen(true).map_err(w)?;
        Ok(open)
    })?;
    if !was_open {
        crate::remote::float_popups();
        crate::remote::watch_pointer();
        // What's on and who's live change while it's up.
        let mine = OPENED.fetch_add(1, Ordering::Relaxed) + 1;
        crate::later::every(REFRESH, move || {
            if OPENED.load(Ordering::Relaxed) != mine {
                return false;
            }
            crate::meters::on_ui(refresh);
            true
        });
    }
    Ok(())
}

pub(crate) fn close() {
    OPENED.fetch_add(1, Ordering::Relaxed);
    end_preview();
    UNFOLDED.set(false);
    POINTED.set(None);
    EXPLAINING.set(None);
    ON_SWITCH.set(false);
    STEPPED.with_borrow_mut(put_away);
    if ARMED.get() {
        calm_down();
    }
    REMOTE.with_borrow(|r| {
        if let Some(r) = r {
            let _ = r.popup.SetIsOpen(false);
        }
    });
}

/// For reset/detach.
pub(crate) fn off() {
    close();
    if let Some(r) = REMOTE.with_borrow_mut(Option::take) {
        crate::stage::unbuild_popup(&r.popup);
    }
    // Its pictures went with it: the next one starts with none.
    FACES.with_borrow_mut(Vec::clear);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_set_says_is_read() {
        let info = read("now\tcrab\tpinching things\tJust Chatting\t720p60\tLive\nlive\t1\nhow\tSwitches if lobster goes live\ntop\t480p\t360p,160p\t720p\nseen\t40\nfav\tcrab\t1\nfav\tlobster\t0\n");
        assert!(info.live, "the light's own line, whatever the words say");
        assert_eq!(info.top.now, "480p");
        assert_eq!(info.plan, "Switches if lobster goes live");
        assert_eq!(info.seen, Some(40));
        assert_eq!(info.handle, "crab");
        assert_eq!(info.state, "Live");
        assert_eq!(info.favorites, [("crab".to_string(), true), ("lobster".to_string(), false)]);
        assert!(!info.faces && read("faces\t1\nfav\tcrab\t1\n").faces && !read("faces\t0\n").faces, "pictures only when the set says so");
        assert_eq!(read(""), Info::default());
        assert_eq!(read("low\tLowered: this PC is busy\nold\tWindows' own player is playing this\n").old, "Windows' own player is playing this");
        assert_eq!(read("now\tcut sho").handle, "", "half a line is no line");
        assert_eq!(read("sets\t3\t1\t1\t6\n").sets, Some((3, true, 1, 6)));
        for wild in ["sets\t4294967295\t1\t0\t4294967295\n", "sets\t0\t1\t1\t6\n", "sets\t7\t1\t1\t6\n"] {
            assert_eq!(read(wild).sets, None, "no list's made of {wild:?}");
        }
        let missing = read("via\t\nwarn\tLive video needs Streamlink, which isn't installed\n");
        assert_eq!((missing.via.as_str(), missing.warn.as_str()), ("", "Live video needs Streamlink, which isn't installed"));
        assert_eq!(read("via\tLive video through Streamlink 8.6.3-1\nwarn\t\n").via, "Live video through Streamlink 8.6.3-1");
    }

    #[test]
    fn a_press_shows_what_it_asked_for_until_the_set_says_so() {
        let said = Steps::read("480p", "360p,160p", "720p,720p60,1080p60");
        assert_eq!(read("top\t480p\t360p,160p\t720p,720p60,1080p60\n").top, said);
        let t0 = Instant::now();
        let mut asked = Asked::default();
        assert_eq!(asked.show(&said, t0), ("480p", None), "nothing asked");
        asked.press(&said, 1, t0);
        assert_eq!(asked.show(&said, t0).1.as_deref(), Some("720p"), "shown at once");
        asked.press(&said, 1, t0);
        assert_eq!(asked.show(&said, t0).1.as_deref(), Some("720p60"), "a second press before the first is done");
        let partway = Steps::read("720p", "480p,360p,160p", "720p60,1080p60");
        assert_eq!(asked.show(&partway, t0).1.as_deref(), Some("720p60"), "the set's done one of them");
        let done = Steps::read("720p60", "720p,480p,360p,160p", "1080p60");
        assert_eq!(asked.show(&done, t0), ("720p60", None), "the set says so");

        asked.press(&said, -1, t0);
        assert_eq!(asked.show(&said, t0).1.as_deref(), Some("360p"), "one press is one step");
        for _ in 0..5 {
            asked.press(&said, -1, t0);
        }
        assert_eq!(asked.show(&said, t0).1.as_deref(), Some("160p"), "no further than the end");
        assert_eq!(asked.show(&said, t0 + ASKED_FOR + Duration::from_millis(1)), ("480p", None), "too long: what the set says");

        let top = Steps::read("1080p60", "720p60,720p", "");
        asked.press(&top, 1, t0);
        assert_eq!(asked.show(&top, t0), ("1080p60", None), "at the end, nothing to wait for");
        asked.press(&said, 1, t0);
        asked.press(&said, -1, t0);
        assert_eq!(asked.show(&said, t0), ("480p", None), "and back again");

        // What the set does with the same presses (pms's twatch, `Asked`): each stops at its end, so one at an end takes
        // nothing off the next one the other way.
        asked.press(&top, 1, t0);
        asked.press(&top, -1, t0);
        assert_eq!(asked.show(&top, t0).1.as_deref(), Some("720p60"), "the key for more at the top, then the one for less");
    }

    #[test]
    fn what_a_press_asked_for_outlasts_the_remote_closing() {
        let said = Steps::read("160p", "", "360p,480p,720p");
        let t0 = Instant::now();
        let mut rows: [(Steps, Asked); 3] = Default::default();
        rows[Stepped::Top as usize].0 = said.clone();
        let (top, asked) = &mut rows[Stepped::Top as usize];
        asked.press(top, 1, t0);
        put_away(&mut rows);
        assert_eq!(rows[Stepped::Top as usize].0, Steps::default(), "what the set said is said again when it opens");
        // Opened again a second later, the set not having got to it yet: what was chosen, and a press more goes on from there.
        let (top, asked) = &mut rows[Stepped::Top as usize];
        *top = said.clone();
        let soon = t0 + Duration::from_secs(1);
        assert_eq!(asked.show(top, soon), ("160p", Some("360p".to_string())));
        asked.press(top, 1, soon);
        assert_eq!(asked.show(top, soon).1.as_deref(), Some("480p"));
        *top = Steps::read("480p", "360p,160p", "720p");
        assert_eq!(asked.show(top, soon), ("480p", None), "the set says so");
        // And no longer than it would have with the remote left open.
        *top = said.clone();
        asked.press(top, 1, t0);
        put_away(&mut rows);
        let (top, asked) = &mut rows[Stepped::Top as usize];
        *top = said;
        assert_eq!(asked.show(top, t0 + ASKED_FOR + Duration::from_millis(1)), ("160p", None));
    }

    #[test]
    fn what_the_a_says_is_read() {
        let info = read("how\tUp to 3 more come\nsets\t3\t1\t1\t9\nsets_words\tHow many\tCome by themselves\tOn\tOff\n");
        assert_eq!((info.plan.as_str(), info.sets), ("Up to 3 more come", Some((3, true, 1, 9))));
        assert_eq!(info.sets_words, ["How many", "Come by themselves", "On", "Off"].map(String::from));
        assert_eq!(read("sets\t3\t0\t1\t9\n").sets, Some((3, false, 1, 9)));
        assert_eq!(read("sets\tlots\t1\t1\t9\n").sets, None, "a number that isn't one is no number");
        assert_eq!(read("how\tSelect to add a TwaTV for good\n").sets, None, "the plus beside the sets has none of it");
    }

    #[test]
    fn live_favorites_come_first_and_the_offline_fold_away() {
        let favs: Vec<(String, bool)> = [("a", false), ("b", true), ("c", false), ("d", true)].iter().map(|(h, l)| (h.to_string(), *l)).collect();
        let words = |rows: &[Row]| rows.iter().map(|r| r.words.clone()).collect::<Vec<_>>();
        let folded = listed(&favs, false, 12);
        assert_eq!(words(&folded), ["b", "d", "2 offline"]);
        assert_eq!(folded.iter().map(|r| r.pick).collect::<Vec<_>>(), [Some(2), Some(4), None], "each tunes to its own place");
        assert_eq!(words(&listed(&favs, true, 12)), ["b", "d", "Hide offline", "a", "c"]);
        assert_eq!(words(&listed(&favs, true, 3)), ["b", "d", "Hide offline", "a"], "no more than there's room for");
        let all_live: Vec<(String, bool)> = favs.iter().map(|(h, _)| (h.clone(), true)).collect();
        assert_eq!(words(&listed(&all_live, false, 12)), ["a", "b", "c", "d"], "nothing to fold");
    }

    #[test]
    fn the_heading_says_how_fresh_it_is() {
        assert_eq!(heading_text(None), "Live Twatchlist channels");
        assert_eq!(heading_text(Some(2)), "Live Twatchlist channels, checked just now");
        assert_eq!(heading_text(Some(40)), "Live Twatchlist channels, checked 40 s ago");
        assert_eq!(heading_text(Some(200)), "Live Twatchlist channels, checked 3 min ago");
    }
}
