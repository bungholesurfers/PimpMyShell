//! Hover tooltips for the meter strip.
//!
//! Meters live on the stage, below the taskbar's own layers, where the pointer never reaches
//! them. So hover zones (transparent rectangles) sit in the top layer, in the Grid that holds the
//! TaskbarFrame and the tray, laid over each meter and the space around it (meters.rs places
//! them; a GPU, disk or network meter gets one per GPU or device). A zone may be split into bars
//! (per CPU, per GPU engine): the tooltip says which one the pointer is over. The
//! tooltip is a windowed Popup, so it can stand above the taskbar; it follows the pointer and
//! closes as soon as the pointer leaves the zone. UI thread only.
//!
//! Who's using it: a built-in meter's tooltip, once the pointer has rested on it (`REST`), has two more boxes above it, the
//! programs using that device most, and over a CPU thread's or a GPU engine's bar that part's own. The daemon works them out
//! (pms's tops.rs), and only while one shows: the TAP tells it what's looked at by setting a named event of the daemon's and
//! answering `looking` from the pipe's thread, and the daemon sends `meters tops` about once a second. The boxes are in the one
//! popup with the tooltip, a StackPanel of the three made once with it and kept: their texts are set, nothing's built for a
//! look, and what isn't wanted is collapsed. Above the tooltip, or below it on a taskbar at the screen's top.

use std::cell::{Cell, RefCell};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use pms_xaml::{
    Border, Canvas, CornerRadius, FrameworkElement, HorizontalAlignment, PointerEventHandler, Rectangle, SolidColorBrush, StackPanel, TextBlock, TextWrapping, Thickness, UIElement, Visibility,
};
use pms_xaml::Popup;
use windows::Foundation::{Point, Rect, Size};
use windows::UI::Color;
use windows::UI::Text::FontWeight;
use windows_core::{HSTRING, Interface};

use crate::commands::{R, resolve_elem};
use crate::layout::bounds;
use crate::{CTX, Ctx, lock};

const BACKGROUND: Color = Color { A: 0xF0, R: 0x2B, G: 0x2B, B: 0x2B };
const BORDER: Color = Color { A: 0x40, R: 0xFF, G: 0xFF, B: 0xFF };
const TEXT: Color = Color { A: 0xFF, R: 0xFF, G: 0xFF, B: 0xFF };
/// The line under a box's rows that says what its figures are and aren't.
const NOTE: Color = Color { A: 0x9C, R: 0xFF, G: 0xFF, B: 0xFF };
const OFFSET: Point = Point { X: 14.0, Y: 10.0 };
/// Between the boxes, so that they read as tooltips of their own.
const GAP: f64 = 4.0;
/// How long the pointer rests on a meter before who's using it is asked for: about as long as the taskbar's own previews wait.
const REST: Duration = Duration::from_millis(400);
/// And on another bar of the same, with the boxes up already.
const BAR_REST: Duration = Duration::from_millis(150);
/// A note wraps at the box's width, and no narrower than this.
const NOTE_WIDTH: f64 = 240.0;
/// What a box says until the daemon's answer comes.
const WAITING: &str = "…";

/// A zone as meters.rs describes it: which meter, where (taskbar-window DIPs), the bars' [start, end) x ranges
/// relative to the zone's left edge and the meter's index of the first of them, and which of the meter's GPUs or
/// devices it covers (if it covers just one).
pub struct ZoneSpec {
    pub meter: usize,
    pub rect: Rect,
    pub bars: Vec<(f64, f64)>,
    pub bar0: usize,
    pub device: Option<usize>,
}

struct Zone {
    rect: Rectangle,
    meter: usize,
    left: f64,
    top: f64,
    width: f64,
    bars: Vec<(f64, f64)>,
    bar0: usize,
    device: Option<usize>,
}

/// What's looked at: (meter, bar, device).
pub(crate) type Target = (usize, Option<usize>, Option<usize>);

/// Whether the pointer has rested on a meter long enough for who's using it, and on which: the boxes are for what's `committed`.
#[derive(Debug, Default)]
pub(crate) struct Rest {
    pending: Option<(Target, Instant)>,
    committed: Option<Target>,
    /// Goes up with every change of what's committed (and nothing): an answer's for the look it carries the number of.
    seq: u64,
}

/// What a rest's come to.
#[derive(Debug, PartialEq)]
pub(crate) enum Check {
    /// Nothing waits.
    Idle,
    /// Something does, for so much longer.
    Wait(Duration),
    /// Rested on long enough: look number `seq`, at this.
    Commit(u64, Target),
}

impl Rest {
    /// The pointer's over `t`. True if something now waits to be committed.
    pub(crate) fn over(&mut self, t: Target, now: Instant) -> bool {
        if self.committed == Some(t) {
            self.pending = None;
            return false;
        }
        if self.pending.is_none_or(|(p, _)| p != t) {
            self.pending = Some((t, now));
        }
        true
    }

    pub(crate) fn check(&mut self, now: Instant) -> Check {
        let Some((t, at)) = self.pending else { return Check::Idle };
        let wait = if self.committed.is_some() { BAR_REST } else { REST };
        let rested = now.saturating_duration_since(at);
        if rested < wait {
            return Check::Wait(wait - rested);
        }
        self.pending = None;
        self.committed = Some(t);
        self.seq += 1;
        Check::Commit(self.seq, t)
    }

    /// The pointer's left, or the boxes are off: the number of the look that says nothing's looked at now, if something was.
    pub(crate) fn left(&mut self) -> Option<u64> {
        self.pending = None;
        self.committed.take()?;
        self.seq += 1;
        Some(self.seq)
    }
}

/// One of the boxes above the tooltip: a heading, rows of programs, and a dim line under them. `said` is what each shows, so
/// that a text the same as before isn't set again (which would still cost a layout pass).
struct TopBox {
    border: Border,
    head: TextBlock,
    rows: TextBlock,
    note: TextBlock,
    said: RefCell<[String; 3]>,
}

struct Tips {
    overlay: Canvas,
    popup: Popup,
    text: TextBlock,
    /// The three boxes: [the part's, the device's, the tooltip] reading down, or the other way on a taskbar at the top.
    stack: StackPanel,
    boxes: [TopBox; 2],
    below: Cell<bool>,
    /// What the popup may take of the screen, as of its opening: (from, to), in the taskbar's DIPs from its top.
    room: Cell<(f64, f64)>,
    zones: Vec<Zone>,
    /// (zone, bar) under the pointer, and the pointer position.
    hover: Option<(usize, Option<usize>, Point)>,
    rest: Rest,
}

thread_local! {
    static TIPS: RefCell<Option<Tips>> = const { RefCell::new(None) };
    static LAST_ERROR: RefCell<Option<String>> = const { RefCell::new(None) };
    /// Who's using it, above the built-in meters' tooltips (`meters toptips`).
    static TOPS_ON: Cell<bool> = const { Cell::new(false) };
    /// A wait for a rest to be up: one at a time.
    static RESTING: Cell<bool> = const { Cell::new(false) };
}

/// What's looked at, for the pipe's thread to say without a hop to the taskbar's (`looking`): the look's number, and what.
static LOOKING: Mutex<(u64, Option<Target>)> = Mutex::new((0, None));

/// `looking`: what the boxes are for just now. `looking <seq> <meter> <bar|-> <device|->`, or `looking <seq> -`.
pub(crate) fn looking() -> String {
    let (seq, target) = *lock(&LOOKING);
    let word = |v: Option<usize>| v.map_or("-".to_string(), |v| v.to_string());
    match target {
        Some((meter, bar, device)) => format!("looking {seq} {meter} {} {}", word(bar), word(device)),
        None => format!("looking {seq} -"),
    }
}

/// The number of the last look, for the status line: a daemon whose event didn't reach it asks when that changes.
pub(crate) fn looking_seq() -> u64 {
    lock(&LOOKING).0
}

/// Tells the daemon what's looked at has changed: the event it made for that, if there's one.
fn poke() {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn OpenEventW(access: u32, inherit: i32, name: *const u16) -> *mut core::ffi::c_void;
        fn SetEvent(event: *mut core::ffi::c_void) -> i32;
        fn CloseHandle(handle: *mut core::ffi::c_void) -> i32;
    }
    const EVENT_MODIFY_STATE: u32 = 0x0002;
    unsafe {
        let event = OpenEventW(EVENT_MODIFY_STATE, 0, windows_core::w!(r"Local\PimpMyShellLooking").as_ptr());
        if !event.is_null() {
            SetEvent(event);
            CloseHandle(event);
        }
    }
}

fn say(seq: u64, target: Option<Target>) {
    *lock(&LOOKING) = (seq, target);
    poke();
}

fn w(e: windows_core::Error) -> String {
    e.to_string()
}

fn ui<T: Interface>(e: &T) -> R<UIElement> {
    e.cast().map_err(w)
}

fn brush(c: Color) -> R<SolidColorBrush> {
    SolidColorBrush::CreateInstanceWithColor(c).map_err(w)
}

/// A tooltip's box: its background, edge and corners, holding `child`.
fn framed(child: &UIElement, background: &SolidColorBrush, edge: &SolidColorBrush) -> R<Border> {
    let border = Border::new().map_err(w)?;
    border.SetBackground(background).map_err(w)?;
    border.SetBorderBrush(edge).map_err(w)?;
    border.SetBorderThickness(Thickness { Left: 1.0, Top: 1.0, Right: 1.0, Bottom: 1.0 }).map_err(w)?;
    border.SetCornerRadius(CornerRadius { TopLeft: 4.0, TopRight: 4.0, BottomRight: 4.0, BottomLeft: 4.0 }).map_err(w)?;
    border.SetPadding(Thickness { Left: 8.0, Top: 5.0, Right: 8.0, Bottom: 6.0 }).map_err(w)?;
    border.SetChild(child).map_err(w)?;
    border.SetIsHitTestVisible(false).map_err(w)?;
    Ok(border)
}

/// A box for who's using it, collapsed until it has something to say.
fn top_box(background: &SolidColorBrush, edge: &SolidColorBrush, ink: &SolidColorBrush, dim: &SolidColorBrush) -> R<TopBox> {
    let head = TextBlock::new().map_err(w)?;
    head.SetFontSize(12.0).map_err(w)?;
    head.SetFontWeight(FontWeight { Weight: 600 }).map_err(w)?;
    head.SetForeground(ink).map_err(w)?;
    let rows = TextBlock::new().map_err(w)?;
    rows.SetFontSize(12.0).map_err(w)?;
    rows.SetFontFamily(&crate::stage::font("Cascadia Mono, Consolas")?).map_err(w)?;
    rows.SetForeground(ink).map_err(w)?;
    let note = TextBlock::new().map_err(w)?;
    note.SetFontSize(11.0).map_err(w)?;
    note.SetForeground(dim).map_err(w)?;
    note.SetTextWrapping(TextWrapping::Wrap).map_err(w)?;
    note.SetMargin(Thickness { Left: 0.0, Top: 3.0, Right: 0.0, Bottom: 0.0 }).map_err(w)?;
    note.SetHorizontalAlignment(HorizontalAlignment::Left).map_err(w)?;
    let inside = crate::stage::stack_panel()?;
    let children = inside.Children().map_err(w)?;
    for t in [&head, &rows, &note] {
        t.SetVisibility(Visibility::Collapsed).map_err(w)?;
        children.Append(&ui(t)?).map_err(w)?;
    }
    let border = framed(&ui(&inside)?, background, edge)?;
    border.SetVisibility(Visibility::Collapsed).map_err(w)?;
    Ok(TopBox { border, head, rows, note, said: RefCell::new(Default::default()) })
}

impl TopBox {
    /// Shows what it's given (head, rows, note), or nothing: collapsed, when all three are empty.
    fn set(&self, said: [&str; 3]) -> R<()> {
        let mut was = self.said.borrow_mut();
        if was.iter().map(String::as_str).eq(said) {
            return Ok(());
        }
        for ((block, now), before) in [&self.head, &self.rows, &self.note].into_iter().zip(said).zip(was.iter_mut()) {
            if *before != now {
                block.SetText(&HSTRING::from(now)).map_err(w)?;
                block.SetVisibility(if now.is_empty() { Visibility::Collapsed } else { Visibility::Visible }).map_err(w)?;
                *before = now.to_string();
            }
        }
        let shown = said.iter().any(|s| !s.is_empty());
        self.border.SetVisibility(if shown { Visibility::Visible } else { Visibility::Collapsed }).map_err(w)?;
        Ok(())
    }

    fn shown(&self) -> bool {
        self.said.borrow().iter().any(|s| !s.is_empty())
    }
}

/// The notes wrap at the width of the widest of what's in the boxes and the tooltip, which is what the boxes are as wide as.
fn fit_notes(t: &Tips) -> R<()> {
    let mut blocks = vec![&t.text];
    for b in t.boxes.iter().filter(|b| b.shown()) {
        blocks.extend([&b.head, &b.rows]);
    }
    let wide = blocks.into_iter().map(natural_width).fold(NOTE_WIDTH, f64::max);
    for b in &t.boxes {
        b.note.SetMaxWidth(wide).map_err(w)?;
    }
    Ok(())
}

fn natural_width(t: &TextBlock) -> f64 {
    let Ok(e) = ui(t) else { return 0.0 };
    if e.Measure(Size { Width: f32::INFINITY, Height: f32::INFINITY }).is_err() {
        return 0.0;
    }
    e.DesiredSize().map_or(0.0, |s| s.Width as f64)
}

fn build(ctx: &Ctx) -> R<Tips> {
    let tray = resolve_elem("SystemTrayFrame")?;
    let parent = crate::layout::grid_above(ctx, tray)?;
    // No background: only the zones in it catch the pointer.
    let overlay = crate::stage::canvas()?;
    parent.Children().map_err(w)?.Append(&ui(&overlay)?).map_err(w)?;

    let (background, edge, ink, dim) = (brush(BACKGROUND)?, brush(BORDER)?, brush(TEXT)?, brush(NOTE)?);
    let text = TextBlock::new().map_err(w)?;
    text.SetFontSize(12.0).map_err(w)?;
    // Fixed-width: readings are padded to line up and to stay put as they change.
    text.SetFontFamily(&crate::stage::font("Cascadia Mono, Consolas")?).map_err(w)?;
    text.SetForeground(&ink).map_err(w)?;
    let tooltip = framed(&ui(&text)?, &background, &edge)?;
    // Who's using it, above: the part's box on top, then the device's, then the tooltip nearest the pointer.
    let boxes = [top_box(&background, &edge, &ink, &dim)?, top_box(&background, &edge, &ink, &dim)?];
    let stack = crate::stage::stack_panel()?;
    stack.SetSpacing(GAP).map_err(w)?;
    let children = stack.Children().map_err(w)?;
    for e in [&boxes[1].border, &boxes[0].border, &tooltip] {
        children.Append(&ui(e)?).map_err(w)?;
    }
    stack.SetIsHitTestVisible(false).map_err(w)?;

    let popup = Popup::new().map_err(w)?;
    popup.SetChild(&ui(&stack)?).map_err(w)?;
    // Windowed, so it may stand outside (above) the taskbar.
    popup.SetShouldConstrainToRootBounds(false).map_err(w)?;
    popup.SetIsHitTestVisible(false).map_err(w)?;
    popup.SetXamlRoot(&ui(&overlay)?.XamlRoot().map_err(w)?).map_err(w)?;
    Ok(Tips { overlay, popup, text, stack, boxes, below: Cell::new(false), room: Cell::new((f64::MIN, f64::MAX)), zones: Vec::new(), hover: None, rest: Rest::default() })
}

/// Replace the hover zones (called whenever the strip is positioned).
pub fn set_zones(specs: Vec<ZoneSpec>) {
    let Some(ctx) = CTX.get() else { return };
    let r = (|| -> R<()> {
        if TIPS.with_borrow(Option::is_none) {
            let t = build(ctx)?;
            TIPS.with_borrow_mut(|s| *s = Some(t));
        }
        TIPS.with_borrow_mut(|s| -> R<()> {
            let t = s.as_mut().ok_or("tooltips vanished")?;
            let origin = bounds(&ui(&t.overlay)?, 0.0, 0.0)?;
            let children = t.overlay.Children().map_err(w)?;
            // Grow the pool of rectangles as needed; spare ones are parked at zero size.
            while t.zones.len() < specs.len() {
                let i = t.zones.len();
                let rect = Rectangle::new().map_err(w)?;
                rect.SetFill(&brush(Color { A: 0, R: 0, G: 0, B: 0 })?).map_err(w)?;
                let el = ui(&rect)?;
                let moved = PointerEventHandler::new(move |_, args| crate::guard(|| {
                    if let Some(p) = args.as_ref().and_then(|a| a.GetCurrentPoint(None::<&UIElement>).ok()).and_then(|p| p.Position().ok()) {
                        hover(i, p);
                    }
                    Ok(())
                }));
                el.PointerEntered(&moved).map_err(w)?;
                el.Tapped(&pms_xaml::TappedEventHandler::new(move |_, _| crate::guard(|| {
                    tapped(i);
                    Ok(())
                })))
                .map_err(w)?;
                el.DoubleTapped(&pms_xaml::DoubleTappedEventHandler::new(move |_, _| crate::guard(|| {
                    double_tapped(i);
                    Ok(())
                })))
                .map_err(w)?;
                el.PointerMoved(&moved).map_err(w)?;
                el.PointerExited(&PointerEventHandler::new(move |_, _| crate::guard(|| {
                    leave(i);
                    Ok(())
                })))
                .map_err(w)?;
                children.Append(&el).map_err(w)?;
                t.zones.push(Zone { rect, meter: usize::MAX, left: 0.0, top: 0.0, width: 0.0, bars: Vec::new(), bar0: 0, device: None });
            }
            for (i, z) in t.zones.iter_mut().enumerate() {
                let el = ui(&z.rect)?;
                match specs.get(i) {
                    Some(s) => {
                        Canvas::SetLeft(&el, (s.rect.X - origin.X) as f64).map_err(w)?;
                        Canvas::SetTop(&el, (s.rect.Y - origin.Y) as f64).map_err(w)?;
                        z.rect.SetWidth(s.rect.Width as f64).map_err(w)?;
                        z.rect.SetHeight(s.rect.Height as f64).map_err(w)?;
                        (z.top, z.width) = (s.rect.Y as f64, s.rect.Width as f64);
                        (z.meter, z.left, z.bars, z.bar0, z.device) = (s.meter, s.rect.X as f64, s.bars.clone(), s.bar0, s.device);
                    }
                    None => {
                        z.rect.SetWidth(0.0).map_err(w)?;
                        z.meter = usize::MAX;
                    }
                }
            }
            Ok(())
        })
    })();
    // This runs at every layout: a lasting problem is worth one line, not a line each time.
    match r {
        Err(e) if LAST_ERROR.replace(Some(e.clone())).as_ref() != Some(&e) => crate::log(format!("tooltip zones: {e}")),
        Err(_) => {}
        Ok(()) => LAST_ERROR.set(None),
    }
}

/// The last click on a zone, by number: it's said to its screen once a double click's had its time to come, and not if one has.
static CLICK: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// A click in zone `i`: a screen wants to know, once it's sure it isn't the first of a double click (which opens Twaterama: a TV's
/// click changes its channel, and mustn't as Twaterama opens on it). So a click's said the double-click time late.
fn tapped(i: usize) {
    use std::sync::atomic::Ordering;
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetDoubleClickTime() -> u32;
    }
    let meter = TIPS.with_borrow(|s| s.as_ref().and_then(|t| t.zones.get(i)).map(|z| z.meter));
    if let Some(source) = meter.and_then(crate::meters::screen_source) {
        // Every click on the microwave's one more, however quick, and its card stays: there's nothing for it to wait on.
        if crate::oven::is_oven(&source) {
            return crate::screen::click(&source);
        }
        crate::remote::clicked();
        let this = CLICK.fetch_add(1, Ordering::Relaxed).wrapping_add(1);
        let wait = Duration::from_millis(u64::from(unsafe { GetDoubleClickTime() }).clamp(100, 900));
        let said = source.clone();
        let waits = crate::later::after(wait, move || {
            crate::meters::on_ui(move || {
                if CLICK.load(Ordering::Relaxed) == this {
                    crate::screen::click(&said);
                }
            });
        });
        // With nothing to wait on, at once, as a click always was.
        if !waits {
            crate::screen::click(&source);
        }
    }
}

/// A double click in zone `i`: its screen's TWATERAMA key, which what draws it may take as it will (a Twatch TV opens Twaterama
/// on itself). Its first click (`tapped`) is taken back: it's no click.
fn double_tapped(i: usize) {
    CLICK.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let meter = TIPS.with_borrow(|s| s.as_ref().and_then(|t| t.zones.get(i)).map(|z| z.meter));
    if let Some(source) = meter.and_then(crate::meters::screen_source) {
        if crate::oven::is_oven(&source) {
            return crate::screen::click(&source);
        }
        crate::screen::press(&source, pms_screen::Button::Twaterama);
    }
}

/// Zones stop catching the pointer while the strip is out of sight (a toast covers it).
pub fn set_enabled(on: bool) {
    TIPS.with_borrow(|s| {
        if let Some(t) = s {
            let _ = t.overlay.SetIsHitTestVisible(on);
            if !on {
                let _ = t.popup.SetIsOpen(false);
            }
        }
    });
    if !on {
        stop_looking();
    }
}

/// `meters toptips on|off`: whether the built-in meters' tooltips have who's using it above them. Off, whatever's up goes.
pub(crate) fn set_tops(on: bool) {
    TOPS_ON.set(on);
    if !on {
        stop_looking();
    }
}

/// Nothing's looked at any more: the boxes go, and the daemon's told.
pub(crate) fn stop_looking() {
    let left = TIPS.with_borrow_mut(|s| {
        let t = s.as_mut()?;
        for b in &t.boxes {
            let _ = b.set(["", "", ""]);
        }
        t.rest.left()
    });
    if let Some(seq) = left {
        say(seq, None);
    }
}

/// Where the TV showing `source` is: the taskbar's root, and its cell's left, top and width (taskbar-window DIPs), as its remote
/// would be put by it. For `pimper show`.
pub(crate) fn tile_of(source: &str) -> Option<(pms_xaml::XamlRoot, f64, f64, f64)> {
    TIPS.with_borrow(|s| {
        let t = s.as_ref()?;
        let z = t.zones.iter().find(|z| z.meter != usize::MAX && crate::meters::screen_source(z.meter).as_deref() == Some(source))?;
        Some((t.popup.XamlRoot().ok()?, z.left, z.top, z.width))
    })
}

fn hover(zone: usize, p: Point) {
    // A screen's tooltip is its remote.
    let tile = TIPS.with_borrow(|s| {
        let t = s.as_ref()?;
        let z = t.zones.get(zone).filter(|z| z.meter != usize::MAX)?;
        let source = crate::meters::screen_source(z.meter)?;
        Some((t.popup.XamlRoot().ok()?, source, z.left, z.top, z.width))
    });
    if let Some((root, source, left, top, width)) = tile {
        crate::remote::over_tile(&root, &source, left, top, width);
        return;
    }
    let target = TIPS.with_borrow_mut(|s| {
        let t = s.as_mut()?;
        let z = t.zones.get(zone).filter(|z| z.meter != usize::MAX)?;
        let x = p.X as f64 - z.left;
        // The bar under the pointer, or the nearest one in the gaps between bars.
        let bar = (!z.bars.is_empty()).then(|| {
            z.bars
                .iter()
                .enumerate()
                .min_by(|a, b| dist(x, *a.1).total_cmp(&dist(x, *b.1)))
                .map(|(i, _)| i)
                .unwrap_or(0)
                + z.bar0
        });
        t.hover = Some((zone, bar, p));
        Some((z.meter, bar, z.device))
    });
    if let Some((meter, bar, device)) = target {
        crate::meters::highlight(Some((meter, bar)));
        rest_on((meter, bar, device));
        show(crate::meters::tip_text(meter, bar, device));
    }
}

/// The pointer's on `target`: if it's a built-in meter's, who's using it is asked for once it has rested there. What the boxes
/// showed for another part goes at once, so that nothing they say is of something else.
fn rest_on(target: Target) {
    let tops = TOPS_ON.get() && crate::meters::tops_of(target.0, target.1, target.2).is_some();
    if !tops {
        stop_looking();
        return;
    }
    let waits = TIPS.with_borrow_mut(|s| {
        let t = s.as_mut()?;
        let before = t.rest.committed;
        let waits = t.rest.over(target, Instant::now()).then_some(if before.is_some() { BAR_REST } else { REST });
        if let Some((meter, bar, device)) = before.filter(|b| *b != target) {
            let other_device = meter != target.0 || device != target.2;
            if other_device {
                let _ = t.boxes[0].set(["", WAITING, ""]);
            }
            let part = crate::meters::tops_of(target.0, target.1, target.2) == Some(true);
            if other_device || bar != target.1 {
                let _ = t.boxes[1].set(if part { ["", WAITING, ""] } else { ["", "", ""] });
            }
        }
        Some(waits)
    });
    if let Some(Some(wait)) = waits {
        wait_rest(wait);
    }
}

/// Sees, in `d`, whether the pointer's rested long enough. Only one wait at a time: one already waiting looks again when it's up.
fn wait_rest(d: Duration) {
    if RESTING.replace(true) {
        return;
    }
    let waiting = crate::later::after(d, || {
        crate::meters::on_ui(|| {
            RESTING.set(false);
            rested();
        })
    });
    // No wait to be had: none's on, and the next rest of the pointer asks again.
    if !waiting {
        RESTING.set(false);
    }
}

/// The time's up for something waiting: committed, or waited for some more.
fn rested() {
    let check = TIPS.with_borrow_mut(|s| s.as_mut().map(|t| t.rest.check(Instant::now())));
    match check {
        Some(Check::Commit(seq, target)) => commit(seq, target),
        Some(Check::Wait(d)) => wait_rest(d),
        Some(Check::Idle) | None => {}
    }
}

/// Rested on `target`: its boxes wait for the daemon's answer, which it's told to give.
fn commit(seq: u64, target: Target) {
    let part = crate::meters::tops_of(target.0, target.1, target.2) == Some(true);
    TIPS.with_borrow(|s| {
        if let Some(t) = s {
            if !t.boxes[0].shown() {
                let _ = t.boxes[0].set(["", WAITING, ""]);
            }
            if !part {
                let _ = t.boxes[1].set(["", "", ""]);
            } else if !t.boxes[1].shown() {
                let _ = t.boxes[1].set(["", WAITING, ""]);
            }
        }
    });
    say(seq, Some(target));
    relayout();
}

/// `meters tops <seq> <head> <rows> <note> <head> <rows> <note>`: the daemon's answer for look `seq`, the device's box and then the
/// part's. One for a look that's over is too late, and changes nothing.
pub(crate) fn tops(args: &[String]) -> R<String> {
    let seq: u64 = args.first().ok_or("missing <seq>")?.parse().map_err(|e| format!("bad seq: {e}"))?;
    let said = |i: usize| args.get(i).map_or("", String::as_str);
    let fresh = TIPS.with_borrow(|s| -> R<bool> {
        let Some(t) = s else { return Ok(false) };
        // Nor one that comes while the pointer's on its way to another bar.
        if t.rest.committed.is_none() || t.rest.seq != seq || t.rest.pending.is_some() {
            return Ok(false);
        }
        t.boxes[0].set([said(1), said(2), said(3)])?;
        t.boxes[1].set([said(4), said(5), said(6)])?;
        fit_notes(t)?;
        Ok(true)
    })?;
    if fresh {
        relayout();
    }
    Ok(String::new())
}

fn dist(x: f64, (a, b): (f64, f64)) -> f64 {
    if x < a { a - x } else if x >= b { x - b } else { 0.0 }
}

fn leave(zone: usize) {
    crate::remote::off_tile();
    let left = TIPS.with_borrow_mut(|s| {
        let t = s.as_mut().filter(|t| t.hover.is_some_and(|h| h.0 == zone))?;
        t.hover = None;
        let _ = t.popup.SetIsOpen(false);
        for b in &t.boxes {
            let _ = b.set(["", "", ""]);
        }
        t.rest.left()
    });
    if let Some(seq) = left {
        say(seq, None);
    }
    crate::meters::highlight(None);
}

/// The meter under the pointer got new values: rewrite the tooltip in place.
pub fn refresh(meter: usize) {
    let target = TIPS.with_borrow(|s| {
        let t = s.as_ref()?;
        let (zone, bar, _) = t.hover?;
        let z = t.zones.get(zone)?;
        (z.meter == meter).then_some((bar, z.device))
    });
    if let Some((bar, device)) = target {
        show(crate::meters::tip_text(meter, bar, device));
    }
}

/// The boxes changed: the popup's placed again around what it holds now.
fn relayout() {
    let target = TIPS.with_borrow(|s| {
        let t = s.as_ref()?;
        let (zone, bar, _) = t.hover?;
        Some((t.zones.get(zone)?.meter, bar, t.zones.get(zone)?.device))
    });
    if let Some((meter, bar, device)) = target {
        show(crate::meters::tip_text(meter, bar, device));
    }
}

/// Where the taskbar is, for where the popup goes: whether it's at the screen's top, and the room there is above it and below its
/// top, in its own DIPs from its top. None if Windows won't say.
fn taskbar_edge(scale: f64) -> Option<(bool, (f64, f64))> {
    use windows::Win32::UI::Shell::{ABE_TOP, ABM_GETTASKBARPOS, APPBARDATA, SHAppBarMessage};
    use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CYSCREEN};
    let mut bar = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, ..Default::default() };
    if unsafe { SHAppBarMessage(ABM_GETTASKBARPOS, &mut bar) } == 0 || scale <= 0.0 {
        return None;
    }
    // The taskbar this is in is the main screen's, whose top is at 0.
    let screen = f64::from(unsafe { GetSystemMetrics(SM_CYSCREEN) });
    let top = f64::from(bar.rc.top);
    Some((bar.uEdge == ABE_TOP, (-top / scale, (screen - top) / scale)))
}

/// Open (or update) the tooltip just above the pointer, to its right (left, near the screen's right edge), with the boxes above
/// it; below it all, the other way up, on a taskbar at the screen's top.
fn show(text: Option<String>) {
    TIPS.with_borrow(|s| {
        let Some(t) = s else { return };
        let r = (|| -> R<()> {
            let Some(text) = text else { return t.popup.SetIsOpen(false).map_err(w) };
            let Some((_, _, p)) = t.hover else { return Ok(()) };
            t.text.SetText(&HSTRING::from(text)).map_err(w)?;
            let was_open = t.popup.IsOpen().unwrap_or(false);
            let root = t.popup.XamlRoot().map_err(w)?;
            if !was_open {
                let (below, room) = taskbar_edge(root.RasterizationScale().unwrap_or(1.0)).unwrap_or((false, (f64::MIN, f64::MAX)));
                t.room.set(room);
                if below != t.below.replace(below) {
                    // The tooltip goes nearest the taskbar, and the boxes away from it: the stack's the other way up.
                    let children = t.stack.Children().map_err(w)?;
                    children.Move(2, 0).map_err(w)?;
                    children.Move(2, 1).map_err(w)?;
                }
            }
            let child: FrameworkElement = t.popup.Child().map_err(w)?.cast().map_err(w)?;
            let measure = || -> R<Size> {
                child.Measure(Size { Width: f32::INFINITY, Height: f32::INFINITY }).map_err(w)?;
                child.DesiredSize().map_err(w)
            };
            let mut size = measure()?;
            // On a screen too short for all of it, the part's box goes first, then the device's.
            let (from, to) = t.room.get();
            for b in [&t.boxes[1], &t.boxes[0]] {
                if (size.Height as f64) <= to - from || !b.shown() {
                    continue;
                }
                b.set(["", "", ""])?;
                size = measure()?;
            }
            // Right of the pointer, unless that would run off the screen's (the taskbar's) right edge: then left of it.
            let room = root.Size().map_or(f32::MAX, |s| s.Width);
            let x = if p.X + OFFSET.X + size.Width + 4.0 > room { (p.X - OFFSET.X - size.Width).max(0.0) } else { p.X + OFFSET.X };
            let y = if t.below.get() { (p.Y + OFFSET.Y) as f64 + 18.0 } else { (p.Y - OFFSET.Y - size.Height) as f64 - 18.0 };
            let y = y.min(to - size.Height as f64).max(from);
            t.popup.SetHorizontalOffset(x as f64).map_err(w)?;
            t.popup.SetVerticalOffset(y).map_err(w)?;
            t.popup.SetIsOpen(true).map_err(w)?;
            // Over every window, as a tooltip should be (remote.rs says why it might not be).
            if !was_open {
                crate::remote::float_popups();
            }
            Ok(())
        })();
        if let Err(e) = r {
            crate::log(format!("tooltip: {e}"));
        }
    });
}

/// For reset/detach.
pub(crate) fn off() {
    crate::remote::off();
    if let Some(mut t) = TIPS.with_borrow_mut(Option::take) {
        let _ = t.popup.SetIsOpen(false);
        if let Some(seq) = t.rest.left() {
            say(seq, None);
        }
        crate::stage::unbuild_popup(&t.popup);
        if let Ok(parent) = t.overlay.Parent().and_then(|p| p.cast::<pms_xaml::Panel>())
            && let (Ok(children), Ok(el)) = (parent.Children(), ui(&t.overlay)) {
                let mut i = 0;
                if children.IndexOf(&el, &mut i).unwrap_or(false) {
                    crate::stage::unbuild(&el);
                    let _ = children.RemoveAt(i);
                }
            }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_boxes_wait_for_the_pointer_to_rest() {
        let t0 = Instant::now();
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        let mut r = Rest::default();
        assert_eq!(r.check(t0), Check::Idle, "nothing's hovered: nothing waits");
        // Over a CPU's thread: nothing until it's rested there.
        assert!(r.over((0, Some(3), None), t0));
        assert_eq!(r.check(at(100)), Check::Wait(Duration::from_millis(300)));
        // Moving about the same bar doesn't start it again.
        assert!(r.over((0, Some(3), None), at(200)));
        assert_eq!(r.check(at(400)), Check::Commit(1, (0, Some(3), None)));
        assert_eq!(r.check(at(500)), Check::Idle);
        // There already: nothing more to wait for.
        assert!(!r.over((0, Some(3), None), at(600)));
        // Another bar of it, with the boxes up: a shorter rest, and a new look.
        assert!(r.over((0, Some(4), None), at(700)));
        assert_eq!(r.check(at(800)), Check::Wait(Duration::from_millis(50)));
        assert_eq!(r.check(at(850)), Check::Commit(2, (0, Some(4), None)));
        // Swept across: each bar's pending only while it's under the pointer, and none's committed until one is rested on.
        assert!(r.over((0, Some(5), None), at(900)));
        assert!(r.over((0, Some(6), None), at(950)));
        assert!(r.over((0, Some(7), None), at(1000)));
        assert_eq!(r.check(at(1100)), Check::Wait(Duration::from_millis(50)));
        // The pointer leaves: a look that says nothing's looked at, and nothing waiting any more.
        assert_eq!(r.left(), Some(3));
        assert_eq!(r.check(at(2000)), Check::Idle);
        assert_eq!(r.left(), None, "said once");
        // A pointer that passes over without resting never commits anything.
        assert!(r.over((1, None, Some(0)), at(3000)));
        assert_eq!(r.left(), None);
        assert_eq!(r.check(at(4000)), Check::Idle);
    }

    #[test]
    fn what_the_pipe_says_is_looked_at() {
        *lock(&LOOKING) = (7, Some((2, Some(3), None)));
        assert_eq!(looking(), "looking 7 2 3 -");
        *lock(&LOOKING) = (8, Some((4, None, Some(1))));
        assert_eq!(looking(), "looking 8 4 - 1");
        *lock(&LOOKING) = (9, None);
        assert_eq!((looking().as_str(), looking_seq()), ("looking 9 -", 9));
    }
}
