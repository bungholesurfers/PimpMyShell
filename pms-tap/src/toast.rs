//! In-taskbar toasts. The tray (and the meter strip) slide away and notification cards take
//! their place, with a thin bar along the front card's bottom counting down to auto-dismiss.
//!
//!   Grid (holds TaskbarFrame and SystemTrayFrame)
//!     |- TaskbarFrame ...
//!     |- SystemTrayFrame               <- faded out + nudged down while a toast shows (with the clock
//!     |                                   showing, just the part left of the clock)
//!     `- host Grid (ours, last = on top, over the tray and the free space left of it)
//!         |- slot Grid per card, oldest first (the deck; the newest is in front, on top)
//!         |   |- the logo's glow
//!         |   `- card Border
//!         |       |- Grid: [logo] [app · attribution / title / body] [image] [buttons] [x]
//!         |       `- countdown Rectangle (bottom edge, scale-x animated to 0)
//!         `- ...
//!
//! A card that comes while another shows goes on top of it, and the one before steps back: shorter, fainter, a
//! little to the left, its insides hidden and all but a sliver of it clipped (the cards are translucent), so the
//! ones behind peek out at the front card's left like a deck seen side-on. When the front card goes, the next one
//! comes forward. The front card can be dragged: let go far enough right, or flicked right, it flies off (dismissed,
//! as with its x); otherwise it springs back.
//!
//! A card can ask before it does what's clicked (`ask=`): its insides become the question, with NO and YES.
//!
//! Clicks and swipes are queued as events (`<id> open`, `<id> action <i>`, `<id> close`, `<id> swipe`) for the
//! daemon, which owns the notifications and knows how to activate their apps; the card leaves right away, and the
//! next one's countdown waits for the daemon's `toast front`. The daemon decides what to show and for how long;
//! this side only draws. UI thread only, except the event queue.

use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use pms_xaml::{
    Border, ColumnDefinition, CornerRadius, ElementCompositionPreview, FrameworkElement, Grid, GridLength, GridUnitType,
    HorizontalAlignment, ImageBrush, LineStackingStrategy, Orientation, Pointer, PointerEventHandler, PointerRoutedEventArgs,
    Rectangle, SolidColorBrush, Stretch, TappedEventHandler, TextBlock, TextTrimming, Thickness, UIElement, VerticalAlignment,
    Visibility,
};
use pms_xaml::BitmapImage;
use windows::Foundation::{IReference, PropertyValue, TimeSpan, TypedEventHandler};
use windows::Storage::Streams::IRandomAccessStream;
use windows::UI::Color;
use windows::UI::Composition::*;
use windows::UI::Text::FontWeight;
use windows::Win32::System::WinRT::{BSOS_DEFAULT, CreateRandomAccessStreamOverStream};
use windows::Win32::UI::Shell::SHCreateMemStream;
use windows::Win32::UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow};
use windows_core::{HSTRING, IInspectable, Interface, Weak};
use windows_numerics::{Vector2, Vector3};

use crate::commands::{R, resolve_elem};
use crate::layout::{SNAPSHOT, Snapshot, bounds, element};
use crate::thumb::Fit;
use crate::{Ctx, lock};

/// Text column's natural width; images and buttons widen the card beyond it.
const TEXT_W: f32 = 380.0;
const MIN_W: f32 = 220.0;
const EDGE_MARGIN: f32 = 8.0;
/// The most cards there can be in the deck: the daemon keeps to 8 (DECK_MAX), and this is for a card it lost track of.
const MOST_CARDS: usize = 10;
const LOGO: f64 = 32.0;
const BADGE: f64 = 14.0;
const IMAGE_W: f64 = 64.0;
const IMAGE_H: f64 = 36.0;
const BUTTON_H: f64 = 28.0;
const BUTTON_MAX_W: f64 = 120.0;
const SLIDE: f32 = 14.0;
const IN_MS: i64 = 260;
const OUT_MS: i64 = 200;

/// The deck: each card behind the front one peeks out at its left this much, the first PEEKS of them (the rest wait
/// out of sight); each step back is PEEK_SHRINK of the height shorter, and fainter. STACK_MS: the cards' moves.
/// Behind, a card's fill is CARD_BACK: brighter than the front's, or its sliver wouldn't show.
const PEEK: f32 = 7.0;
const PEEKS: usize = 2;
const PEEK_SHRINK: f32 = 0.16;
const PEEK_OPACITY: [f32; PEEKS + 1] = [1.0, 0.85, 0.6];
const STACK_MS: i64 = 340;

/// Swiping: a drag starts this far from the press (DIPs). Let go past DISMISS_AT of the card's width, or flicked right
/// faster than FLING (DIPs/ms), the card flies off; otherwise it springs back. Dragged left, it gives a little, up
/// to RUBBER.
const DRAG_START: f32 = 6.0;
const DISMISS_AT: f32 = 0.4;
const FLING: f32 = 0.5;
const RUBBER: f32 = 18.0;
/// How far back the release speed is measured.
const VELOCITY_WINDOW: Duration = Duration::from_millis(90);

const CARD: Color = Color { A: 0x18, R: 0xFF, G: 0xFF, B: 0xFF };
const CARD_HOVER: Color = Color { A: 0x2C, R: 0xFF, G: 0xFF, B: 0xFF };
const CARD_BACK: Color = Color { A: 0x38, R: 0xFF, G: 0xFF, B: 0xFF };
const BUTTON: Color = Color { A: 0x1C, R: 0xFF, G: 0xFF, B: 0xFF };
const BUTTON_HOVER: Color = Color { A: 0x40, R: 0xFF, G: 0xFF, B: 0xFF };
const TEXT: Color = Color { A: 0xFF, R: 0xFF, G: 0xFF, B: 0xFF };
const TEXT_DIM: Color = Color { A: 0xC0, R: 0xFF, G: 0xFF, B: 0xFF };
const TEXT_FAINT: Color = Color { A: 0x90, R: 0xFF, G: 0xFF, B: 0xFF };
const COUNTDOWN: Color = Color { A: 0x90, R: 0xFF, G: 0xFF, B: 0xFF };
const PROGRESS: Color = Color { A: 0xFF, R: 0x60, G: 0xCD, B: 0xFF };
const TRANSPARENT: Color = Color { A: 0, R: 0, G: 0, B: 0 };

/// A pimped card (`style=pimped`): gold where a standard one is white, in a rim that's cut like a bar of it (light from
/// the top left, as on everything else), with a gloss across its top half; every SHEEN_MS a sheen crosses it, with a
/// thin bright one on its heels; and it glints, here and there (`GLINTS`).
const GOLD: Color = Color { A: 0xFF, R: 0xFF, G: 0xDC, B: 0x6E };
const GOLD_DIM: Color = Color { A: 0xC0, R: 0xFF, G: 0xD3, B: 0x5C };
const GOLD_RIM: Color = Color { A: 0xE0, R: 0xE8, G: 0xB0, B: 0x30 };
/// The rim, round from its lit corner to its shaded one.
const GOLD_RIM_LIT: Color = Color { A: 0xFF, R: 0xFF, G: 0xF2, B: 0xB8 };
const GOLD_RIM_SHADE: Color = Color { A: 0xE0, R: 0x9A, G: 0x66, B: 0x12 };
/// The foot of its title's letters.
const GOLD_DEEP: Color = Color { A: 0xFF, R: 0xF0, G: 0xA8, B: 0x1C };
const GOLD_CARD: Color = Color { A: 0x48, R: 0xFF, G: 0xB4, B: 0x28 };
const GOLD_HOVER: Color = Color { A: 0x62, R: 0xFF, G: 0xB8, B: 0x30 };
const GOLD_BACK: Color = Color { A: 0x6C, R: 0xFF, G: 0xB8, B: 0x30 };
const SHEEN_MS: i64 = 3800;
/// How far the shaft of light leans, in radians (its top to the right), and how tall it is, in DIPs: taller than any card,
/// leant or not.
const SHEEN_LEAN: f32 = 0.34;
const SHEEN_TALL: f32 = 260.0;
/// Words on PTV's scene (scene.rs).
const SPACE_TEXT: Color = Color { A: 0xFF, R: 0xFF, G: 0xFF, B: 0xFF };
const SPACE_FAINT: Color = Color { A: 0xFF, R: 0xB8, G: 0xC8, B: 0xFF };
/// The light off it: what the sheens, the gloss and the glints are made of.
const SHINE: Color = Color { A: 0xFF, R: 0xFF, G: 0xF4, B: 0xD0 };
/// Where a pimped card glints: how far across and down it (of its width and height), how long the glint's arms are in
/// DIPs, how often it comes in milliseconds, and when in that time (0 to 1). Each has its own time, so that they never
/// keep step, and nothing's left to chance: the same card always glints the same way.
const GLINTS: [(f32, f32, f32, i64, f32); 5] = [(0.16, 0.24, 10.0, 2900, 0.10), (0.36, 0.80, 7.0, 4700, 0.62), (0.58, 0.22, 8.0, 3700, 0.40), (0.80, 0.70, 12.0, 4300, 0.22), (0.95, 0.26, 7.5, 3300, 0.78)];
/// *Pimp hand!*: the note beside *Shut up, computer*, as in the window that asks.
const PIMP_HAND: Color = Color { A: 0xFF, R: 0xFF, G: 0xD6, B: 0x00 };

/// What `toast show` asks for; every field is optional (the daemon always gives the duration).
#[derive(Default)]
struct Content {
    ms: i64,
    app: String,
    attribution: String,
    title: String,
    body: String,
    /// The app's icon; a small badge next to the app name when a logo override takes the big spot.
    icon: Option<String>,
    logo: Option<String>,
    circle: bool,
    image: Option<String>,
    buttons: Vec<String>,
    /// 0..1 fill for the bottom bar instead of the countdown; negative = indeterminate.
    progress: Option<f64>,
    /// `style=pimped`: gold, with a sheen sweeping across.
    pimped: bool,
    /// `style=ptv-fill` or `style=ptv-drain`: PTV's own, a window on space with a sea in it (scene.rs).
    scene: Option<crate::scene::Kind>,
    /// `sky=`: the planets in that scene's sky, each `name:across:down` (0 to 1 each way), with commas between. None: nobody's
    /// said, and it has them all.
    sky: Option<Vec<(String, f32, f32)>>,
    /// `rings=`: how many rings of light go out from a pimped card's logo: 0 none, 1 some (as it is when nothing's said), 2 many.
    rings: Option<u8>,
    /// What to ask before each thing that can be clicked (`ask=`).
    asks: Vec<Ask>,
}

/// A question the card asks in place of doing `what`, the name a click on it goes by: `open`, `action <i>`.
struct Ask {
    what: String,
    question: String,
    detail: String,
}

/// A card's way of asking: clicking what has an `Ask` turns its insides into the question and its answers. The daemon
/// hears `<id> asking`, so that the card stays, and then the answer as an ordinary click, or `close` for no. Its elements are held
/// weakly: the card's handlers hold it, and its panel's buttons' handlers too, and anything they held strongly that holds them
/// back would keep the card, and all that's in it, for good. The `Card` in the deck holds them strongly (`Asking`), because a
/// weak reference to a XAML object made from code dies when nothing of ours holds it, even while the tree still shows it; and
/// when one has died all the same, the card fails closed: it does nothing rather than what it was meant to ask about.
#[derive(Clone)]
struct Asker {
    id: u32,
    asks: Arc<Vec<Ask>>,
    normal: windows_core::Weak<UIElement>,
    panel: windows_core::Weak<UIElement>,
    question: windows_core::Weak<TextBlock>,
    detail: windows_core::Weak<TextBlock>,
    countdown: windows_core::Weak<Rectangle>,
    /// What's being asked about.
    pending: Arc<Mutex<Option<String>>>,
    quiet: Arc<AtomicBool>,
}

impl Asker {
    fn tapped(&self, what: &str) {
        if lock(&self.pending).is_some() {
            return;
        }
        match self.asks.iter().find(|a| a.what == what) {
            Some(ask) => {
                // Never do unasked what's to be asked about: the tap does nothing, and the card stays as it was, for its x
                // or its countdown.
                if let Err(e) = self.ask(ask) {
                    crate::log(format!("toast question: {e}; the tap does nothing"));
                    self.unask();
                }
            }
            None => clicked(self.id, what),
        }
    }

    fn ask(&self, ask: &Ask) -> R<()> {
        let gone = || "the card's gone".to_string();
        let (question, detail) = (self.question.upgrade().ok_or_else(gone)?, self.detail.upgrade().ok_or_else(gone)?);
        let (normal, panel, countdown) = (self.normal.upgrade().ok_or_else(gone)?, self.panel.upgrade().ok_or_else(gone)?, self.countdown.upgrade().ok_or_else(gone)?);
        question.SetText(&HSTRING::from(&ask.question)).map_err(w)?;
        detail.SetText(&HSTRING::from(&ask.detail)).map_err(w)?;
        normal.SetVisibility(Visibility::Collapsed).map_err(w)?;
        panel.SetVisibility(Visibility::Visible).map_err(w)?;
        let bar = visual(&ui(&countdown)?)?;
        let _ = bar.StopAnimation(&HSTRING::from("Scale"));
        bar.SetScale(Vector3 { X: 0.0, Y: 1.0, Z: 1.0 }).map_err(w)?;
        *lock(&self.pending) = Some(ask.what.clone());
        lock(&EVENTS).push(format!("{} asking", self.id));
        Ok(())
    }

    /// After a question that failed partway: the card's insides back as they were, as far as they can be.
    fn unask(&self) {
        if let Some(normal) = self.normal.upgrade() {
            let _ = normal.SetVisibility(Visibility::Visible);
        }
        if let Some(panel) = self.panel.upgrade() {
            let _ = panel.SetVisibility(Visibility::Collapsed);
        }
    }

    /// The answer: `Some` of what was asked about for yes.
    fn answer(&self, yes: bool) {
        let Some(what) = lock(&self.pending).take() else { return };
        if self.quiet.load(Ordering::Relaxed) {
            lock(&EVENTS).push(format!("{} quiet", self.id));
        }
        clicked(self.id, if yes { &what } else { "close" });
    }
}

/// What a card that asks holds of its question, so that its `Asker`'s weak references stay good while the card's in the deck.
/// Only held: nothing of it holds the card back.
#[allow(dead_code)]
struct Asking {
    normal: UIElement,
    panel: UIElement,
    question: TextBlock,
    detail: TextBlock,
}

/// One notification's card in the deck.
struct Card {
    /// The daemon's id for it, which its events carry.
    id: u32,
    /// The logo's glow and the card: what stacks, drags and flies.
    slot: Grid,
    /// The card's insides (text, images, buttons, countdown), hidden while it's behind another.
    inner: UIElement,
    glow: Option<UIElement>,
    /// On the card: behind the front one, all but the sliver that peeks out is clipped away.
    clip: InsetClip,
    card: Border,
    /// Behind the front card (its fill is CARD_BACK, which hovering leaves alone).
    behind: Arc<AtomicBool>,
    countdown: Rectangle,
    progress: Option<f64>,
    /// Width it would like.
    want: f32,
    /// The logo's color, for the ripple.
    color: Option<Color>,
    /// PTV's scene, going: its sea rises or falls with the countdown.
    scene: Option<crate::scene::Scene>,
    /// Its fill in front, and behind the others.
    fill: Color,
    fill_back: Color,
    /// A card that asks: its question's elements (the countdown is held above).
    _asking: Option<Asking>,
}



struct Toast {
    host: Grid,
    tray: UIElement,
    /// What makes way while a toast shows: the whole tray; or, with the clock showing, the tray left of it.
    faded: Vec<UIElement>,
    /// The clock's button (with the bell), which the cards stop short of, when the clock shows.
    clock: Option<UIElement>,
    /// The taskbar's too full for a card where it usually goes: it covers the whole tray, clock and all, rather than the
    /// buttons of anyone's windows.
    whole_tray: bool,
    /// Meters that make way, when the cards stop at something on the strip (`meters::anchor`): those left of it.
    faded_meters: Option<usize>,
    shown: bool,
    /// The cards on screen, oldest first: the last one is in front.
    deck: Vec<Card>,
    /// Where place() last put the host's left edge, in taskbar-window DIPs (the ripple starts at the front logo; a
    /// glow lies under it), and how wide that leaves each card.
    left: Cell<f32>,
    card_w: Cell<f32>,
    /// A `drop` the daemon sent for a card the pointer was dragging, done when it lets go: (id, next countdown).
    held_drop: Option<(u32, Option<i64>)>,
}

impl Toast {
    /// How many cards peek out behind the front one, and the room they take at its left.
    fn peeking(&self) -> (usize, f32) {
        let n = self.deck.len().saturating_sub(1).min(PEEKS);
        (n, PEEK * n as f32)
    }
}

/// The front card while the pointer holds it.
struct Drag {
    id: u32,
    pointer: Pointer,
    /// Where it was pressed (host DIPs, x).
    x0: f32,
    /// Past DRAG_START: the card follows the pointer.
    moving: bool,
    /// Recent (time, x), for the release speed.
    samples: Vec<(Instant, f32)>,
    /// How far the card is off its place now.
    tx: f32,
}

thread_local! {
    /// What the cards stop short of: `toast position`.
    static POSITION: RefCell<String> = RefCell::new("clock".to_string());
}

thread_local! {
    static TOAST: RefCell<Option<Toast>> = const { RefCell::new(None) };
    static DRAG: RefCell<Option<Drag>> = const { RefCell::new(None) };
    /// The last press turned into a drag: the tap that may follow it isn't a click.
    static DRAGGED: Cell<bool> = const { Cell::new(false) };
    /// Ids for cards shown without one (by hand, from the REPL).
    static NEXT_ID: Cell<u32> = const { Cell::new(u32::MAX) };
}

/// Clicks and swipes waiting for the daemon (`toast events`). Not UI-thread-bound.
static EVENTS: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn w(e: windows_core::Error) -> String {
    e.to_string()
}

fn ui<T: Interface>(e: &T) -> R<UIElement> {
    e.cast().map_err(w)
}

fn visual(e: &UIElement) -> R<Visual> {
    ElementCompositionPreview::GetElementVisual(e).map_err(w)
}

fn brush(c: Color) -> R<SolidColorBrush> {
    SolidColorBrush::CreateInstanceWithColor(crate::themed(c)).map_err(w)
}

fn ms(n: i64) -> TimeSpan {
    TimeSpan { Duration: n * 10_000 }
}

fn radius(r: f64) -> CornerRadius {
    CornerRadius { TopLeft: r, TopRight: r, BottomRight: r, BottomLeft: r }
}

fn bezier(c: &Compositor, a: (f32, f32), b: (f32, f32)) -> R<CompositionEasingFunction> {
    c.CreateCubicBezierEasingFunction(Vector2 { X: a.0, Y: a.1 }, Vector2 { X: b.0, Y: b.1 }).and_then(|e| e.cast()).map_err(w)
}

/// Animate `o`'s scalar `prop` (or a vector's channel, "Scale.Y") to `to`.
fn tween<T: Interface>(o: &T, prop: &str, to: f32, ms_: i64, ease: &CompositionEasingFunction) -> R<()> {
    let o: CompositionObject = o.cast().map_err(w)?;
    let a = o.Compositor().and_then(|c| c.CreateScalarKeyFrameAnimation()).map_err(w)?;
    a.InsertKeyFrameWithEasingFunction(1.0, to, ease).map_err(w)?;
    a.SetDuration(ms(ms_)).map_err(w)?;
    o.StartAnimation(&HSTRING::from(prop), &a).map_err(w)
}

pub fn command(ctx: &Ctx, args: &[String]) -> R<String> {
    let fields = || -> R<Vec<(&str, &str)>> {
        args[1..].iter().map(|kv| kv.split_once('=').ok_or_else(|| format!("expected key=value, got `{kv}`"))).collect()
    };
    let id = |f: &[(&str, &str)]| -> R<u32> {
        let v = f.iter().find(|(k, _)| *k == "id").map(|(_, v)| *v).ok_or("missing id=")?;
        v.parse().map_err(|e| format!("bad id: {e}"))
    };
    let ms_of = |f: &[(&str, &str)]| -> R<Option<i64>> {
        f.iter().find(|(k, _)| *k == "ms").map(|(_, v)| v.parse().map_err(|e| format!("bad ms: {e}"))).transpose()
    };
    match args.first().map(String::as_str) {
        // position clock|tray|tv|mic: what the cards stop short of, from the next toast on.
        Some("position") => {
            let at = args.get(1).map_or("clock", String::as_str).to_string();
            POSITION.with_borrow_mut(|p| *p = at);
            Ok(String::new())
        }
        // show [id=<n>] ms=<n> [app=title= body= attribution= icon= logo= circle=1 image= b=<label>.. progress=]
        Some("show") => {
            let mut c = Content::default();
            let mut card = None;
            for (k, v) in fields()? {
                let path = || Some(v.to_string()).filter(|p| !p.is_empty() && p != "-");
                match k {
                    "id" => card = Some(v.parse().map_err(|e| format!("bad id: {e}"))?),
                    "ms" => c.ms = v.parse().map_err(|e| format!("bad ms: {e}"))?,
                    "app" => c.app = v.into(),
                    "attribution" => c.attribution = v.into(),
                    "title" => c.title = v.into(),
                    "body" => c.body = v.into(),
                    "icon" => c.icon = path(),
                    "logo" => c.logo = path(),
                    "circle" => c.circle = v == "1",
                    "image" => c.image = path(),
                    "b" => c.buttons.push(v.into()),
                    "progress" => c.progress = v.parse().ok(),
                    "style" => (c.pimped, c.scene) = (v == "pimped", crate::scene::Kind::of(v)),
                    "sky" => c.sky = Some(sky(v)),
                    "rings" => c.rings = v.parse().ok(),
                    "ask" => {
                        let mut parts = v.splitn(3, '\u{1f}').map(String::from);
                        if let (Some(what), Some(question), Some(detail)) = (parts.next(), parts.next(), parts.next()) {
                            c.asks.push(Ask { what, question, detail });
                        }
                    }
                    other => return Err(format!("unknown toast field `{other}`")),
                }
            }
            let card = card.unwrap_or_else(|| NEXT_ID.replace(NEXT_ID.get().wrapping_sub(1)));
            show(ctx, card, c)
        }
        // front id=<n> ms=<n>: the card that came forward starts counting down.
        Some("front") => {
            let f = fields()?;
            let (card, ms_) = (id(&f)?, ms_of(&f)?.ok_or("missing ms=")?);
            front(card, ms_).map(|on| if on { "counting down".into() } else { format!("card {card} isn't in front") })
        }
        // drop id=<n> [ms=<n>]: take a card away; the next front one counts down over ms.
        Some("drop") => {
            let f = fields()?;
            drop_card(id(&f)?, ms_of(&f)?).map(|()| "dropped".into())
        }
        Some("hide") => hide().map(|()| "toast hidden".into()),
        Some("status") | None => Ok(if is_shown() { "shown".into() } else { "hidden".into() }),
        Some(other) => Err(format!("unknown toast subcommand `{other}` (show|front|drop|hide|status|events)")),
    }
}

/// `toast events`: drain clicks and swipes since the last call, one per line. Runs on the pipe thread.
pub fn drain_events() -> String {
    std::mem::take(&mut *lock(&EVENTS)).join("\n")
}

/// The pointer clicked something on card `id`: tell the daemon, and the card leaves.
fn clicked(id: u32, what: &str) {
    // We just got user input, so we may hand out foreground rights; the app the daemon is about
    // to activate can then bring its window to the front.
    let _ = unsafe { AllowSetForegroundWindow(ASFW_ANY) };
    lock(&EVENTS).push(format!("{id} {what}"));
    if let Err(e) = std::panic::catch_unwind(|| remove(id, Exit::Fade, None)).unwrap_or(Err("panicked".into())) {
        crate::log(format!("toast click: {e}"));
    }
}

pub fn is_shown() -> bool {
    TOAST.with_borrow(|t| t.as_ref().is_some_and(|t| t.shown))
}

/// Animate `e`'s composition visual to `opacity`, sliding it to `dy` DIPs below its layout spot.
fn glide(e: &UIElement, opacity: f32, dy: f32, ms_: i64) -> R<()> {
    ElementCompositionPreview::SetIsTranslationEnabled(e, true).map_err(w)?;
    let v = visual(e)?;
    let ease = bezier(&v.Compositor().map_err(w)?, (0.1, 0.9), (0.2, 1.0))?;
    tween(&v, "Opacity", opacity, ms_, &ease)?;
    tween(&v, "Translation.Y", dy, ms_, &ease)
}

/// Jump `e` to `opacity` / `dy` without animating.
fn snap_to(e: &UIElement, opacity: f32, dy: f32) -> R<()> {
    ElementCompositionPreview::SetIsTranslationEnabled(e, true).map_err(w)?;
    let v = visual(e)?;
    v.SetOpacity(opacity).map_err(w)?;
    v.Properties().and_then(|p| p.InsertVector3(&HSTRING::from("Translation"), Vector3 { X: 0.0, Y: dy, Z: 0.0 })).map_err(w)
}

/// The persistent part: our host Grid, last child of the Grid above the tray.
fn build_host(ctx: &Ctx) -> R<Toast> {
    let tray_h = resolve_elem("SystemTrayFrame")?;
    let tray: UIElement = element(ctx, tray_h)?.cast().map_err(w)?;
    let parent = crate::layout::grid_above(ctx, tray_h)?;

    let host = crate::stage::grid()?;
    host.SetHorizontalAlignment(HorizontalAlignment::Left).map_err(w)?;
    host.SetVerticalAlignment(VerticalAlignment::Stretch).map_err(w)?;
    host.SetIsHitTestVisible(false).map_err(w)?;
    let host_el = ui(&host)?;
    snap_to(&host_el, 0.0, SLIDE)?;
    parent.Children().map_err(w)?.Append(&host_el).map_err(w)?;
    Ok(Toast {
        host,
        tray,
        faded: Vec::new(),
        clock: None,
        whole_tray: false,
        faded_meters: None,
        shown: false,
        deck: Vec::new(),
        left: Cell::new(0.0),
        card_w: Cell::new(0.0),
        held_drop: None,
    })
}

/// The tray's parts that make way for a toast, and the clock's button if the clock shows: people keep the time in
/// sight, so then a toast covers the tray icons and the network/volume button, not the clock (or the bell beside
/// it). Without a clock, the whole tray.
fn tray_parts(ctx: &Ctx, tray: &UIElement) -> (Vec<UIElement>, Option<UIElement>) {
    let find = |name: &str| -> Option<UIElement> { resolve_elem(name).ok().and_then(|h| element(ctx, h).ok()).and_then(|e| e.cast().ok()) };
    let width = |e: &UIElement| e.cast::<FrameworkElement>().and_then(|f| f.ActualWidth()).unwrap_or(0.0);
    let clock_shows = find("TimeInnerTextBlock").is_some_and(|t| width(&t) > 1.0);
    // Everything in the tray's row before the clock's button (icon stacks, which vary, and the network/volume one).
    let before = |clock: &UIElement| -> Option<Vec<UIElement>> {
        let row: pms_xaml::Panel = clock.cast::<FrameworkElement>().ok()?.Parent().ok()?.cast().ok()?;
        let children = row.Children().ok()?;
        let mut at = 0u32;
        children.IndexOf(clock, &mut at).ok()?.then_some(())?;
        Some((0..at).filter_map(|i| children.GetAt(i).ok()).collect())
    };
    match find("NotificationCenterButton").filter(|_| clock_shows).and_then(|c| before(&c).map(|b| (b, c))) {
        Some((faded, clock)) => (faded, Some(clock)),
        None => (vec![tray.clone()], None),
    }
}

/// A picture for XAML to draw, from the image in `bytes` (a PNG, or anything WIC reads).
pub(crate) fn bitmap(bytes: &[u8]) -> R<BitmapImage> {
    let stream = unsafe { SHCreateMemStream(Some(bytes)) }.ok_or("SHCreateMemStream failed")?;
    let stream: IRandomAccessStream = unsafe { CreateRandomAccessStreamOverStream(&stream, BSOS_DEFAULT) }.map_err(w)?;
    let b = BitmapImage::new().map_err(w)?;
    b.SetSource(&stream).map_err(w)?;
    Ok(b)
}

/// Fills `brush` with the picture at `path`, scaled for a `width`×`height`-pixel frame (thumb.rs), on later.rs's thread for pictures;
/// the picture shows once it's ready, and the brush is kept for cards that show the same picture (`key`). One WIC can't
/// scale goes in as it is, for the brush to scale. Meanwhile the brush waits in FILLING (a weak reference to it won't do: its
/// peer goes as soon as nothing of ours holds it, and the reference with it, though the Border still shows the brush).
fn fill_later(brush: ImageBrush, path: String, width: u32, height: u32, fit: Fit, key: Option<PictureKey>) {
    let ticket = NEXT_FILL.replace(NEXT_FILL.get().wrapping_add(1));
    FILLING.with_borrow_mut(|f| f.push((ticket, brush)));
    let filling = crate::later::picture(move || {
        let scaled = crate::thumb::png(&path, width, height, fit);
        crate::meters::on_ui(move || {
            let Some(brush) = FILLING.with_borrow_mut(|f| f.iter().position(|(t, _)| *t == ticket).map(|i| f.remove(i).1)) else { return };
            let loaded = scaled
                .or_else(|e| {
                    crate::log(format!("toast picture: couldn't scale it, so loading it full size: {e}"));
                    std::fs::read(&path).map_err(|e| format!("{path}: {e}"))
                })
                .and_then(|bytes| bitmap(&bytes));
            match loaded.and_then(|b| brush.SetImageSource(&b).map_err(w)) {
                Ok(()) => {
                    if let Some(key) = key {
                        PICTURES.with_borrow_mut(|p| {
                            if p.len() >= KEPT_PICTURES {
                                p.remove(0);
                            }
                            p.push((key, brush));
                        });
                    }
                }
                Err(e) => crate::log(format!("toast picture: {e}")),
            }
        });
    });
    // No thread to make it on: the brush isn't held for a picture that won't come.
    if !filling {
        FILLING.with_borrow_mut(|f| f.retain(|(t, _)| *t != ticket));
    }
}

/// How many pictures made for cards are kept for the next card that shows the same one.
const KEPT_PICTURES: usize = 32;

/// A picture made for a card: the file (its path, size and time), the pixels it was made for, whether it fills its frame.
type PictureKey = (String, u64, Option<std::time::SystemTime>, u32, u32, bool);

thread_local! {
    /// Brushes whose pictures are being made, by ticket (`fill_later`).
    static FILLING: RefCell<Vec<(u64, ImageBrush)>> = const { RefCell::new(Vec::new()) };
    static NEXT_FILL: Cell<u64> = const { Cell::new(0) };
    /// The pictures' brushes for the last few cards, oldest first: the same picture again (an app's icon, card after card) is
    /// drawn with the same brush. Each picture drawn anew costs the graphics driver a little, for good (NVIDIA's: 184 bytes a
    /// time), and the decoding too.
    static PICTURES: RefCell<Vec<(PictureKey, ImageBrush)>> = const { RefCell::new(Vec::new()) };
}

#[derive(Clone, Copy)]
pub(crate) enum Clip {
    None,
    Circle,
    Rounded(f32),
}

/// A fixed-size element showing an image file, optionally clipped to a circle or rounded rect. `px` is pixels per DIP. XAML draws
/// it, a Border's picture brush, as XAML frees it: a sprite of ours hung on the element, with its brush and surface, stayed in
/// Explorer for good, Close() or not (~12 KB each card with an icon).
pub(crate) fn picture(path: &str, width: f64, height: f64, clip: Clip, px: f64) -> R<Border> {
    // A file that isn't there leaves its column out (the picture itself comes later).
    // What went wrong goes to the log: without the file's name where that's somebody's (a Twatch favorite's picture is named
    // after them, and the logs leave the favorites out).
    let said = if std::path::Path::new(path).parent().is_some_and(|folder| folder == crate::faces_dir()) { "a favorite's picture" } else { path };
    let meta = std::fs::metadata(path).map_err(|e| format!("{said}: {e}"))?;
    if !meta.is_file() {
        return Err(format!("{said}: not a file"));
    }
    let b = Border::new().map_err(w)?;
    b.SetWidth(width).map_err(w)?;
    b.SetHeight(height).map_err(w)?;
    b.SetVerticalAlignment(VerticalAlignment::Center).map_err(w)?;
    b.SetCornerRadius(radius(match clip {
        Clip::None => 0.0,
        Clip::Circle => width.min(height) / 2.0,
        Clip::Rounded(r) => f64::from(r),
    }))
    .map_err(w)?;
    // Thumbnails fill their frame; logos and icons fit inside it.
    let fit = if width != height { Fit::Cover } else { Fit::Contain };
    let (pw, ph) = ((width * px).round() as u32, (height * px).round() as u32);
    let key: PictureKey = (path.to_owned(), meta.len(), meta.modified().ok(), pw, ph, matches!(fit, Fit::Cover));
    if let Some(made) = PICTURES.with_borrow(|p| p.iter().find(|(k, _)| *k == key).map(|(_, brush)| brush.clone())) {
        b.SetBackground(&made).map_err(w)?;
        return Ok(b);
    }
    let brush = ImageBrush::new().map_err(w)?;
    brush
        .SetStretch(match fit {
            Fit::Cover => Stretch::UniformToFill,
            Fit::Contain => Stretch::Uniform,
        })
        .map_err(w)?;
    b.SetBackground(&brush).map_err(w)?;
    fill_later(brush, path.to_owned(), pw, ph, fit, Some(key));
    Ok(b)
}

/// The most of them `sky` takes, each being something to make for the card: over the planets and stars there are.
const SKY_MOST: usize = 250;

/// What `sky=` says: each planet's name, and where it is across the card and down it. What can't be read is left out.
fn sky(said: &str) -> Vec<(String, f32, f32)> {
    said.split(',')
        .filter_map(|one| {
            let mut parts = one.split(':');
            let (name, across, down) = (parts.next()?.trim(), parts.next()?.trim().parse::<f32>().ok()?, parts.next()?.trim().parse::<f32>().ok()?);
            (!name.is_empty() && across.is_finite() && down.is_finite()).then(|| (name.to_string(), across, down))
        })
        .take(SKY_MOST)
        .collect()
}

/// Words over PTV's scene, and their shadow, a DIP down and to the right: they're read over stars, and over a sea that's
/// nearly as light as they are.
fn shadowed(s: &str, size: f64, line: f64, weight: u16, color: Color) -> R<UIElement> {
    let both = crate::stage::grid()?;
    let shadow = text(s, size, line, weight, Color { A: 0xE0, R: 0x10, G: 0x08, B: 0x00 })?;
    shadow.SetMargin(Thickness { Left: 1.0, Top: 1.0, Right: -1.0, Bottom: -1.0 }).map_err(w)?;
    both.Children().map_err(w)?.Append(&ui(&shadow)?).map_err(w)?;
    both.Children().map_err(w)?.Append(&ui(&text(s, size, line, weight, color)?)?).map_err(w)?;
    ui(&both)
}

fn text(s: &str, size: f64, line: f64, weight: u16, color: Color) -> R<TextBlock> {
    let t = TextBlock::new().map_err(w)?;
    t.SetText(&HSTRING::from(s)).map_err(w)?;
    t.SetFontSize(size).map_err(w)?;
    t.SetLineHeight(line).map_err(w)?;
    t.SetLineStackingStrategy(LineStackingStrategy::BlockLineHeight).map_err(w)?;
    t.SetFontWeight(FontWeight { Weight: weight }).map_err(w)?;
    t.SetForeground(&brush(color)?).map_err(w)?;
    t.SetTextTrimming(TextTrimming::CharacterEllipsis).map_err(w)?;
    t.SetMaxLines(1).map_err(w)?;
    Ok(t)
}

/// Run `f(entered)` when the pointer enters (true) or leaves (false) `e`.
fn on_hover(e: &UIElement, f: impl Fn(bool) + Clone + Send + 'static) -> R<()> {
    for entered in [true, false] {
        let f = f.clone();
        let h = PointerEventHandler::new(move |_, _| crate::guard(|| {
            f(entered);
            Ok(())
        }));
        if entered { e.PointerEntered(&h) } else { e.PointerExited(&h) }.map_err(w)?;
    }
    Ok(())
}

/// Background swaps on hover, for the card and its buttons.
fn hoverable(b: &Border, normal: Color, hover: Color) -> R<()> {
    // Weak, here and wherever a handler on an element needs that element or one inside it: each would otherwise hold the other
    // for good, and the card with them.
    let target = b.downgrade().map_err(w)?;
    on_hover(&ui(b)?, move |entered| {
        if let (Some(b), Ok(br)) = (target.upgrade(), brush(if entered { hover } else { normal })) {
            let _ = b.SetBackground(&br);
        }
    })
}

/// Tapped -> queue `<id> <name>` for the daemon; stops the tap from also reaching the card. Not after a drag.
fn on_tap(e: &UIElement, id: u32, name: &str) -> R<()> {
    let name = name.to_string();
    e.Tapped(&TappedEventHandler::new(move |_, args| crate::guard(|| {
        if let Some(a) = args.as_ref() {
            let _ = a.SetHandled(true);
        }
        if !DRAGGED.get() {
            clicked(id, &name);
        }
        Ok(())
    })))
    .map(drop)
    .map_err(w)
}

/// As `on_tap`, for what the card may ask about first.
fn on_tap_asking(e: &UIElement, asker: &Asker, what: &str) -> R<()> {
    let (asker, what) = (asker.clone(), what.to_string());
    e.Tapped(&TappedEventHandler::new(move |_, args| crate::guard(|| {
        if let Some(a) = args.as_ref() {
            let _ = a.SetHandled(true);
        }
        if !DRAGGED.get() {
            asker.tapped(&what);
        }
        Ok(())
    })))
    .map(drop)
    .map_err(w)
}

/// A tap on `e`, for what isn't a click on the card.
fn on_press(e: &UIElement, f: impl Fn() + Send + 'static) -> R<()> {
    e.Tapped(&TappedEventHandler::new(move |_, args| crate::guard(|| {
        if let Some(a) = args.as_ref() {
            let _ = a.SetHandled(true);
        }
        if !DRAGGED.get() {
            f();
        }
        Ok(())
    })))
    .map(drop)
    .map_err(w)
}

/// What a card turns into to ask: the question and what it's about, *Shut up, computer*, NO and YES. Hidden until then.
fn ask_panel(id: u32, c: &Content, normal: UIElement, countdown: Rectangle) -> R<(Option<Grid>, Asker, Option<Asking>)> {
    // Only a card that asks has one. Built and never put in the tree, with handlers on its buttons, a panel is never freed: XAML
    // keeps an element whose peer has handlers until it leaves the tree, and this one never entered it (Explorer's
    // heap: every card's panel was still there, YES button and all).
    if c.asks.is_empty() {
        let none = Asker { id, asks: Arc::default(), normal: Weak::new(), panel: Weak::new(), question: Weak::new(), detail: Weak::new(), countdown: Weak::new(), pending: Arc::default(), quiet: Arc::default() };
        return Ok((None, none, None));
    }
    let panel = crate::stage::grid()?;
    panel.SetColumnSpacing(10.0).map_err(w)?;
    for star in [true, false, false, false] {
        column(&panel, star)?;
    }
    let lines = crate::stage::stack_panel()?;
    lines.SetVerticalAlignment(VerticalAlignment::Center).map_err(w)?;
    lines.SetMargin(Thickness { Left: 0.0, Top: 0.0, Right: 0.0, Bottom: 3.0 }).map_err(w)?;
    let question = text("", 12.5, 15.0, 600, if c.pimped { GOLD } else { TEXT })?;
    let detail = text("", 11.0, 13.5, 400, TEXT_DIM)?;
    lines.Children().map_err(w)?.Append(&ui(&question)?).map_err(w)?;
    lines.Children().map_err(w)?.Append(&ui(&detail)?).map_err(w)?;
    put(&panel, &ui(&lines)?, 0)?;

    let quiet = Arc::new(AtomicBool::new(false));
    let hush = crate::stage::stack_panel()?;
    hush.SetVerticalAlignment(VerticalAlignment::Center).map_err(w)?;
    let hushed = crate::said::t::QUIET.t();
    let label = text(&format!("\u{2610} {hushed}"), 9.5, 12.0, 600, TEXT_DIM)?;
    let note = text(crate::said::t::QUIET_NOTE.t(), 9.0, 11.0, 700, PIMP_HAND)?;
    note.SetHorizontalAlignment(HorizontalAlignment::Right).map_err(w)?;
    ui(&note)?.SetOpacity(0.0).map_err(w)?;
    hush.Children().map_err(w)?.Append(&ui(&label)?).map_err(w)?;
    hush.Children().map_err(w)?.Append(&ui(&note)?).map_err(w)?;
    let (on, shown, tick) = (quiet.clone(), ui(&note)?.downgrade().map_err(w)?, label.downgrade().map_err(w)?);
    let hush_el = ui(&hush)?;
    on_press(&hush_el, move || {
        let now = !on.fetch_xor(true, Ordering::Relaxed);
        if let Some(tick) = tick.upgrade() {
            let _ = tick.SetText(&HSTRING::from(format!("{} {hushed}", if now { '\u{2611}' } else { '\u{2610}' })));
        }
        if let Some(shown) = shown.upgrade() {
            let _ = shown.SetOpacity(if now { 1.0 } else { 0.0 });
        }
    })?;
    put(&panel, &hush_el, 1)?;

    let no = button(crate::said::t::NO.t())?;
    let yes = button(crate::said::t::YES.t())?;
    yes.SetBackground(&brush(if c.pimped { GOLD_RIM } else { PROGRESS })?).map_err(w)?;
    if let Ok(t) = yes.Child().and_then(|t| t.cast::<TextBlock>()) {
        t.SetForeground(&brush(Color { A: 0xFF, R: 0, G: 0, B: 0 })?).map_err(w)?;
    }
    put(&panel, &ui(&no)?, 2)?;
    put(&panel, &ui(&yes)?, 3)?;
    let panel_el = ui(&panel)?;
    panel_el.SetVisibility(Visibility::Collapsed).map_err(w)?;
    let asks = c.asks.iter().map(|a| Ask { what: a.what.clone(), question: a.question.clone(), detail: a.detail.clone() }).collect();
    let asker = Asker {
        id,
        asks: Arc::new(asks),
        normal: normal.downgrade().map_err(w)?,
        panel: panel_el.downgrade().map_err(w)?,
        question: question.downgrade().map_err(w)?,
        detail: detail.downgrade().map_err(w)?,
        countdown: countdown.downgrade().map_err(w)?,
        pending: Arc::default(),
        quiet,
    };
    let answering = asker.clone();
    on_press(&ui(&no)?, move || answering.answer(false))?;
    let answering = asker.clone();
    on_press(&ui(&yes)?, move || answering.answer(true))?;
    let asking = Asking { normal, panel: panel_el, question, detail };
    Ok((Some(panel), asker, Some(asking)))
}

fn column(g: &Grid, star: bool) -> R<()> {
    let col = ColumnDefinition::new().map_err(w)?;
    let unit = if star { GridUnitType::Star } else { GridUnitType::Auto };
    col.SetWidth(GridLength { Value: 1.0, GridUnitType: unit }).map_err(w)?;
    g.ColumnDefinitions().map_err(w)?.Append(&col).map_err(w)
}

fn put(g: &Grid, e: &UIElement, col: i32) -> R<()> {
    Grid::SetColumn(&e.cast::<FrameworkElement>().map_err(w)?, col).map_err(w)?;
    g.Children().map_err(w)?.Append(e).map_err(w)
}

fn button(label: &str) -> R<Border> {
    let b = Border::new().map_err(w)?;
    b.SetHeight(BUTTON_H).map_err(w)?;
    b.SetMaxWidth(BUTTON_MAX_W).map_err(w)?;
    b.SetCornerRadius(radius(4.0)).map_err(w)?;
    b.SetBackground(&brush(BUTTON)?).map_err(w)?;
    b.SetPadding(Thickness { Left: 10.0, Top: 0.0, Right: 10.0, Bottom: 0.0 }).map_err(w)?;
    let t = text(label, 11.5, 14.0, 400, TEXT)?;
    t.SetVerticalAlignment(VerticalAlignment::Center).map_err(w)?;
    b.SetChild(&ui(&t)?).map_err(w)?;
    hoverable(&b, BUTTON, BUTTON_HOVER)?;
    Ok(b)
}

/// What build_card makes: the card, its insides, its countdown bar, the width it wants, and the color its logo
/// glows in (None without a logo).
struct Built {
    /// PTV's scene, if the card has one: its elements, to be set going once the card's visual is there.
    scene: Option<crate::scene::Parts>,
    fill: Color,
    fill_back: Color,
    card: Border,
    behind: Arc<AtomicBool>,
    inner: UIElement,
    countdown: Rectangle,
    want: f32,
    glow: Option<Color>,
    asking: Option<Asking>,
}

fn build_card(id: u32, c: &Content, px: f64) -> R<Built> {
    let (fill, fill_hover, fill_back) = match (c.scene.is_some(), c.pimped) {
        (true, _) => (crate::scene::SPACE, crate::scene::SPACE_HOVER, crate::scene::SPACE),
        (false, true) => (GOLD_CARD, GOLD_HOVER, GOLD_BACK),
        (false, false) => (CARD, CARD_HOVER, CARD_BACK),
    };
    let card = Border::new().map_err(w)?;
    card.SetCornerRadius(radius(6.0)).map_err(w)?;
    card.SetBackground(&brush(fill)?).map_err(w)?;
    if c.scene.is_some() {
        card.SetBorderBrush(&brush(crate::scene::RIM)?).map_err(w)?;
        card.SetBorderThickness(Thickness { Left: 1.0, Top: 1.0, Right: 1.0, Bottom: 1.0 }).map_err(w)?;
    } else if c.pimped {
        card.SetBorderBrush(&gold_rim()?).map_err(w)?;
        card.SetBorderThickness(Thickness { Left: 1.5, Top: 1.5, Right: 1.5, Bottom: 1.5 }).map_err(w)?;
    }
    // PTV's scene: what there is of it, or none if it couldn't be made (the card's still a card).
    let scene = match c.scene.map(|kind| crate::scene::parts(kind, px, c.sky.as_deref())) {
        Some(Ok(parts)) => Some(parts),
        Some(Err(e)) => {
            crate::log(format!("toast scene: {e}"));
            None
        }
        None => None,
    };
    // Its words are read over stars, and over a yellow sea: white, with a shadow under them.
    let spaced = scene.is_some();
    card.SetMargin(Thickness { Left: 0.0, Top: 2.0, Right: 0.0, Bottom: 2.0 }).map_err(w)?;
    card.SetPadding(Thickness { Left: 8.0, Top: 0.0, Right: 6.0, Bottom: 0.0 }).map_err(w)?;
    let card_el = ui(&card)?;
    // Hover brightens the card, unless it has stepped behind another (the pointer leaves it as one comes on top).
    let behind = Arc::new(AtomicBool::new(false));
    // Weak, as hoverable's: the card holds this handler.
    let (target, back) = (card.downgrade().map_err(w)?, behind.clone());
    on_hover(&card_el, move |entered| {
        let now = if back.load(Ordering::Relaxed) { fill_back } else if entered { fill_hover } else { fill };
        if let (Some(card), Ok(b)) = (target.upgrade(), brush(now)) {
            let _ = card.SetBackground(&b);
        }
    })?;
    let grid = crate::stage::grid()?;
    grid.SetColumnSpacing(10.0).map_err(w)?;
    let countdown = Rectangle::new().map_err(w)?;
    let (panel, asker, asking) = ask_panel(id, c, ui(&grid)?, countdown.clone())?;
    on_tap_asking(&card_el, &asker, "open")?;
    for star in [false, true, false, false, false] {
        column(&grid, star)?;
    }
    let mut want = 8.0 + 6.0 + TEXT_W;

    // Column 0: the logo override, else the app icon.
    let big = match (&c.logo, &c.icon) {
        (Some(logo), _) => Some((logo, if c.circle { Clip::Circle } else { Clip::Rounded(4.0) })),
        (None, Some(icon)) => Some((icon, Clip::None)),
        (None, None) => None,
    };
    let mut glow = None;
    if let Some((path, clip)) = big {
        match picture(path, LOGO, LOGO, clip, px) {
            Ok(p) => {
                // The logo's color glows behind it and ripples out across the taskbar (show()); a logo that isn't
                // a PNG we can read lends the app icon's color.
                glow = crate::ripple::prominent(path).or_else(|| c.icon.as_deref().and_then(crate::ripple::prominent));
                put(&grid, &ui(&p)?, 0)?;
                want += LOGO as f32 + 10.0;
            }
            Err(e) => crate::log(format!("toast logo: {e}")),
        }
    }

    // Column 1: header (badge + app · attribution), title, body.
    let lines = crate::stage::stack_panel()?;
    lines.SetVerticalAlignment(VerticalAlignment::Center).map_err(w)?;
    // Keep the bottom 3 DIPs for the countdown bar.
    lines.SetMargin(Thickness { Left: 0.0, Top: 0.0, Right: 0.0, Bottom: 3.0 }).map_err(w)?;
    let header = crate::stage::stack_panel()?;
    header.SetOrientation(Orientation::Horizontal).map_err(w)?;
    header.SetSpacing(5.0).map_err(w)?;
    if let (Some(_), Some(icon)) = (&c.logo, &c.icon)
        && let Ok(badge) = picture(icon, BADGE, BADGE, Clip::None, px) {
            header.Children().map_err(w)?.Append(&ui(&badge)?).map_err(w)?;
        }
    let caption = match (c.app.is_empty(), c.attribution.is_empty()) {
        (_, true) => c.app.clone(),
        (true, false) => c.attribution.clone(),
        (false, false) => format!("{} · {}", c.app, c.attribution),
    };
    if !caption.is_empty() {
        let small = if spaced { shadowed(&caption, 10.5, 12.0, 600, SPACE_FAINT)? } else { ui(&text(&caption, 10.5, 12.0, 400, if c.pimped { GOLD_DIM } else { TEXT_FAINT })?)? };
        header.Children().map_err(w)?.Append(&small).map_err(w)?;
        lines.Children().map_err(w)?.Append(&ui(&header)?).map_err(w)?;
    }
    if spaced {
        lines.Children().map_err(w)?.Append(&shadowed(&c.title, 12.0, 14.5, 700, SPACE_TEXT)?).map_err(w)?;
    } else {
        let title = text(&c.title, 12.0, 14.5, 600, if c.pimped { GOLD } else { TEXT })?;
        if c.pimped {
            title.SetForeground(&gold_letters()?).map_err(w)?;
        }
        lines.Children().map_err(w)?.Append(&ui(&title)?).map_err(w)?;
    }
    if !c.body.is_empty() {
        let body = if spaced { shadowed(&c.body, 11.5, 13.5, 600, SPACE_TEXT)? } else { ui(&text(&c.body, 11.5, 13.5, 400, TEXT_DIM)?)? };
        lines.Children().map_err(w)?.Append(&body).map_err(w)?;
    }
    put(&grid, &ui(&lines)?, 1)?;

    // Column 2: hero/inline image thumbnail.
    if let Some(path) = &c.image {
        match picture(path, IMAGE_W, IMAGE_H, Clip::Rounded(4.0), px) {
            Ok(p) => {
                put(&grid, &ui(&p)?, 2)?;
                want += IMAGE_W as f32 + 10.0;
            }
            Err(e) => crate::log(format!("toast image: {e}")),
        }
    }

    // Column 3: buttons.
    if !c.buttons.is_empty() {
        let row = crate::stage::stack_panel()?;
        row.SetOrientation(Orientation::Horizontal).map_err(w)?;
        row.SetSpacing(6.0).map_err(w)?;
        row.SetVerticalAlignment(VerticalAlignment::Center).map_err(w)?;
        for (i, label) in c.buttons.iter().enumerate() {
            let b = button(label)?;
            on_tap_asking(&ui(&b)?, &asker, &format!("action {i}"))?;
            row.Children().map_err(w)?.Append(&ui(&b)?).map_err(w)?;
            // Rough: ~6.5 DIPs per character at 11.5px, plus padding and spacing.
            want += ((label.chars().count() as f64 * 6.5 + 20.0).min(BUTTON_MAX_W) + 6.0) as f32;
        }
        put(&grid, &ui(&row)?, 3)?;
        want += 4.0;
    }

    // Column 4: close, visible while the pointer is over the card.
    let close = Border::new().map_err(w)?;
    close.SetWidth(24.0).map_err(w)?;
    close.SetHeight(24.0).map_err(w)?;
    close.SetCornerRadius(radius(4.0)).map_err(w)?;
    close.SetBackground(&brush(TRANSPARENT)?).map_err(w)?;
    close.SetVerticalAlignment(VerticalAlignment::Center).map_err(w)?;
    let glyph = text("\u{E8BB}", 10.0, 12.0, 400, TEXT_DIM)?;
    glyph.SetFontFamily(&crate::stage::font("Segoe Fluent Icons, Segoe MDL2 Assets")?).map_err(w)?;
    glyph.SetHorizontalAlignment(HorizontalAlignment::Center).map_err(w)?;
    close.SetChild(&ui(&glyph)?).map_err(w)?;
    hoverable(&close, TRANSPARENT, BUTTON_HOVER)?;
    let close_el = ui(&close)?;
    on_tap(&close_el, id, "close")?;
    close_el.SetOpacity(0.0).map_err(w)?;
    let target = close_el.downgrade().map_err(w)?;
    on_hover(&card_el, move |entered| {
        if let Some(close) = target.upgrade() {
            let _ = close.SetOpacity(if entered { 1.0 } else { 0.0 });
        }
    })?;
    put(&grid, &close_el, 4)?;
    want += 24.0 + 10.0;

    countdown.SetHeight(if c.progress.is_some() { 2.5 } else { 2.0 }).map_err(w)?;
    countdown.SetFill(&brush(match (c.progress.is_some(), c.pimped) {
        (true, _) => PROGRESS,
        (false, true) => GOLD,
        (false, false) => COUNTDOWN,
    })?)
    .map_err(w)?;
    countdown.SetVerticalAlignment(VerticalAlignment::Bottom).map_err(w)?;
    countdown.SetMargin(Thickness { Left: -2.0, Top: 0.0, Right: 0.0, Bottom: 0.5 }).map_err(w)?;
    countdown.SetRadiusX(1.0).map_err(w)?;
    countdown.SetRadiusY(1.0).map_err(w)?;

    let outer = crate::stage::grid()?;
    // The scene's layers under the card's own insides; out to the card's edges, which its padding keeps its insides from.
    for layer in scene.iter().flat_map(|s| &s.layers) {
        let framed: FrameworkElement = layer.cast().map_err(w)?;
        framed.SetMargin(Thickness { Left: -8.0, Top: 0.0, Right: -6.0, Bottom: 0.0 }).map_err(w)?;
        outer.Children().map_err(w)?.Append(layer).map_err(w)?;
    }
    outer.Children().map_err(w)?.Append(&ui(&grid)?).map_err(w)?;
    if let Some(panel) = &panel {
        outer.Children().map_err(w)?.Append(&ui(panel)?).map_err(w)?;
    }
    outer.Children().map_err(w)?.Append(&ui(&countdown)?).map_err(w)?;
    card.SetChild(&ui(&outer)?).map_err(w)?;
    // A pimped card's logo glows, and ripples out, in gold.
    let glow = if c.pimped { Some(GOLD) } else { glow };
    Ok(Built { scene, card, behind, inner: ui(&outer)?, countdown, want, glow, fill, fill_back, asking })
}

/// A card for the deck: the card in its slot, with the logo's glow behind it (rather than in it, where the card's
/// rounded corners would clip it to an edge), draggable.
fn make_card(id: u32, c: &Content, host: &Grid) -> R<Card> {
    // Pictures are scaled for the pixels they cover.
    let px = host.XamlRoot().and_then(|r| r.RasterizationScale()).unwrap_or(1.0).max(0.5);
    let b = build_card(id, c, px)?;
    let slot = crate::stage::grid()?;
    let mut glow = None;
    if let Some(color) = b.glow {
        let g: FrameworkElement = crate::ripple::glow(LOGO, color, px)?.cast().map_err(w)?;
        g.SetHorizontalAlignment(HorizontalAlignment::Left).map_err(w)?;
        g.SetVerticalAlignment(VerticalAlignment::Center).map_err(w)?;
        g.SetMargin(Thickness { Left: 8.0, Top: 0.0, Right: 0.0, Bottom: 0.0 }).map_err(w)?;
        let g = ui(&g)?;
        slot.Children().map_err(w)?.Append(&g).map_err(w)?;
        glow = Some(g);
    }
    let card_el = ui(&b.card)?;
    slot.Children().map_err(w)?.Append(&card_el).map_err(w)?;
    ElementCompositionPreview::SetIsTranslationEnabled(&ui(&slot)?, true).map_err(w)?;
    let card_v = visual(&card_el)?;
    let clip = card_v.Compositor().and_then(|c| c.CreateInsetClip()).map_err(w)?;
    card_v.SetClip(&clip).map_err(w)?;
    if c.pimped {
        bling(&card_el, &card_v, c.rings.unwrap_or(1), c.logo.is_some() || c.icon.is_some())?;
    }
    // PTV's scene's set going: without it (it couldn't be), the card's a black one with its words on it.
    let scene = match b.scene.as_ref().map(|parts| crate::scene::animate(parts, &card_v)) {
        Some(Ok(scene)) => Some(scene),
        Some(Err(e)) => {
            crate::log(format!("toast scene: {e}"));
            None
        }
        None => None,
    };
    draggable(&card_el, host, id)?;
    Ok(Card {
        id,
        slot,
        inner: b.inner,
        glow,
        clip,
        card: b.card,
        behind: b.behind,
        countdown: b.countdown,
        progress: c.progress,
        want: b.want,
        color: b.glow,
        scene,
        fill: b.fill,
        fill_back: b.fill_back,
        _asking: b.asking,
    })
}

/// A pimped card's rim: lit at its top left, shaded at its bottom right, like the edge of something cast.
fn gold_rim() -> R<pms_xaml::LinearGradientBrush> {
    gold(1.0, &[(GOLD_RIM_LIT, 0.0), (GOLD_RIM, 0.35), (GOLD_RIM_SHADE, 0.8), (GOLD_RIM, 1.0)])
}

/// A pimped card's title: gold lettering, pale where the light's on it and deep under.
fn gold_letters() -> R<pms_xaml::LinearGradientBrush> {
    gold(0.0, &[(GOLD_RIM_LIT, 0.15), (GOLD, 0.5), (GOLD_DEEP, 0.95)])
}

/// A brush of XAML's that goes down what it fills through `stops`, and as far `across` it (1: corner to corner).
fn gold(across: f64, stops: &[(Color, f64)]) -> R<pms_xaml::LinearGradientBrush> {
    let gradient = pms_xaml::LinearGradientBrush::new().map_err(w)?;
    gradient.SetStartPoint(windows::Foundation::Point { X: 0.0, Y: 0.0 }).map_err(w)?;
    gradient.SetEndPoint(windows::Foundation::Point { X: across as f32, Y: 1.0 }).map_err(w)?;
    let all = gradient.GradientStops().map_err(w)?;
    for (color, at) in stops {
        let stop = pms_xaml::GradientStop::new().map_err(w)?;
        stop.SetColor(crate::themed(*color)).map_err(w)?;
        stop.SetOffset(*at).map_err(w)?;
        all.Append(&stop).map_err(w)?;
    }
    Ok(gradient)
}

/// `SHINE`, as see-through as `alpha` says.
fn shine(alpha: u8) -> Color {
    Color { A: alpha, ..SHINE }
}

/// A brush that goes from one colour to the next, from `start` to `end` (of what it fills, 0 to 1 each way).
fn fading(c: &Compositor, start: Vector2, end: Vector2, stops: &[(f32, Color)]) -> R<CompositionLinearGradientBrush> {
    let gradient = c.CreateLinearGradientBrush().map_err(w)?;
    gradient.SetStartPoint(start).map_err(w)?;
    gradient.SetEndPoint(end).map_err(w)?;
    let all = gradient.ColorStops().map_err(w)?;
    for (at, color) in stops {
        all.Append(&c.CreateColorGradientStopWithOffsetAndColor(*at, *color).map_err(w)?).map_err(w)?;
    }
    Ok(gradient)
}

/// The rings of a pimped card, `n` of them: thin circles of gold light out of its logo, all at one speed (`RING_MS` from the logo to the
/// far edge, however wide the card is or comes to be), the line never thicker. Each sets out some way off its turn and waits a while of its
/// own before it goes again, so they bunch and thin out. Each has its own brightness, line and fade, to about 15% of solid gold at the far
/// edge: never gone before it.
fn gold_rings(c: &Compositor, card: &Visual, n: u32) -> R<ShapeVisual> {
    const RING_MS: i64 = 2600;
    /// The longest one waits, once it's across, before it goes again.
    const REST_MS: f32 = 900.0;
    /// How thick its line is; how solid it is once it's up, and by the far edge; and half way, of what's half way between those: from, to.
    const LINE: (f32, f32) = (1.0, 1.9);
    const LIT: (f32, f32) = (0.34, 0.52);
    const FAR: (f32, f32) = (0.11, 0.19);
    const HALF: (f32, f32) = (0.88, 1.12);
    let from = LOGO as f32 / 2.0 - LINE.1;
    // Chance, 0 to 1 (xorshift), begun by the clock.
    let mut state = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.subsec_nanos() ^ d.as_secs() as u32) | 1;
    let mut chance = || {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        (state >> 8) as f32 / (1 << 24) as f32
    };
    let between = |(a, b): (f32, f32), at: f32| a + (b - a) * at;
    let all = crate::stage::shapes(c)?;
    all.SetRelativeSizeAdjustment(Vector2 { X: 1.0, Y: 1.0 }).map_err(w)?;
    // About the logo's middle: it's 8 DIPs in from the card's left, and half way down it.
    let group = c.CreateContainerShape().map_err(w)?;
    let by_card = |says: &str| -> R<ExpressionAnimation> {
        let e = c.CreateExpressionAnimationWithExpression(&HSTRING::from(says)).map_err(w)?;
        e.SetReferenceParameter(&HSTRING::from("card"), card).map_err(w)?;
        Ok(e)
    };
    group.StartAnimation(&HSTRING::from("Offset"), &by_card(&format!("Vector2({}, card.Size.Y / 2)", 8.0 + LOGO as f32 / 2.0))?).map_err(w)?;
    all.Shapes().map_err(w)?.Append(&group).map_err(w)?;
    let linear = c.CreateLinearEasingFunction().map_err(w)?;
    let gold = |alpha: u8| Color { A: alpha, ..GOLD_RIM_LIT };
    for i in 0..n {
        let ring = c.CreateEllipseGeometry().map_err(w)?;
        let light = c.CreateColorBrushWithColor(gold(0)).map_err(w)?;
        let shape = c.CreateSpriteShapeWithGeometry(&ring).map_err(w)?;
        shape.SetStrokeBrush(&light).map_err(w)?;
        shape.SetStrokeThickness(between(LINE, chance())).map_err(w)?;
        // How far it's got, 0 at the logo to 1 a logo's width past the far edge, and how big that is on this card.
        let far = ring.Properties().map_err(w)?;
        far.InsertScalar(&HSTRING::from("Out"), 0.0).map_err(w)?;
        let size = by_card(&format!("Vector2({from} + (card.Size.X - {from}) * ring.Out, {from} + (card.Size.X - {from}) * ring.Out)"))?;
        size.SetReferenceParameter(&HSTRING::from("ring"), &far).map_err(w)?;
        ring.StartAnimation(&HSTRING::from("Radius"), &size).map_err(w)?;
        // One turn: across, always in `RING_MS`, then its wait, out of sight.
        let turn = RING_MS as f32 + REST_MS * chance();
        let across = RING_MS as f32 / turn;
        let goes = c.CreateScalarKeyFrameAnimation().map_err(w)?;
        goes.InsertKeyFrame(0.0, 0.0).map_err(w)?;
        goes.InsertKeyFrameWithEasingFunction(across, 1.0, &linear).map_err(w)?;
        goes.InsertKeyFrame(1.0, 1.0).map_err(w)?;
        let (lit, far_off) = (between(LIT, chance()), between(FAR, chance()));
        let half = (lit + far_off) / 2.0 * between(HALF, chance());
        let comes = between((80.0, 330.0), chance()) / turn;
        let seen = c.CreateColorKeyFrameAnimation().map_err(w)?;
        for (at, alpha) in [(0.0, 0.0), (comes, lit), (0.5 * across, half), (across, far_off), (1.0, 0.0)] {
            seen.InsertKeyFrameWithEasingFunction(at, gold((alpha * 255.0) as u8), &linear).map_err(w)?;
        }
        // Its turn among the first ones out, and up to most of a turn either side of it.
        let sets_out = (RING_MS as f32 * (i as f32 + between((-0.8, 0.8), chance())) / n as f32).max(0.0);
        for (on, property, animation) in [(far.cast::<CompositionObject>().map_err(w)?, "Out", goes.cast::<KeyFrameAnimation>().map_err(w)?), (light.cast().map_err(w)?, "Color", seen.cast().map_err(w)?)] {
            animation.SetDuration(ms(turn as i64)).map_err(w)?;
            animation.SetIterationBehavior(AnimationIterationBehavior::Forever).map_err(w)?;
            animation.SetDelayTime(ms(sets_out as i64)).map_err(w)?;
            animation.SetDelayBehavior(AnimationDelayBehavior::SetInitialValueAfterDelay).map_err(w)?;
            on.StartAnimation(&HSTRING::from(property), &animation).map_err(w)?;
        }
        group.Shapes().map_err(w)?.Append(&shape).map_err(w)?;
    }
    Ok(all)
}

/// All that shines on a pimped card, in a layer over it: a child of the card's visual, so inside its clip, and over its
/// content without taking its clicks. Every visual's one used before, if there's one (a visual once on screen is never
/// freed), and `unbuild` gives the layer and all that's in it back as the card goes; so only what it knows to stop is
/// animated here (stage.rs's `give_back`).
fn bling(card: &UIElement, v: &Visual, rings: u8, logo: bool) -> R<()> {
    let c = v.Compositor().map_err(w)?;
    let layer = crate::stage::container(&c)?;
    // As big as the card, whatever size that comes to be: by the card's own visual, since what XAML hangs this on has no
    // size of its own for it to be a share of (a layer that's all of its parent, as elsewhere, is nothing at all here: the
    // sheen never showed).
    let as_big = c.CreateExpressionAnimationWithExpression(&HSTRING::from("card.Size")).map_err(w)?;
    as_big.SetReferenceParameter(&HSTRING::from("card"), v).map_err(w)?;
    layer.StartAnimation(&HSTRING::from("Size"), &as_big).map_err(w)?;
    let on_it = layer.Children().map_err(w)?;
    // The gloss: light on its top half, as on anything polished.
    let gloss = crate::stage::sprite(&c)?;
    gloss.SetBrush(&fading(&c, Vector2 { X: 0.0, Y: 0.0 }, Vector2 { X: 0.0, Y: 1.0 }, &[(0.0, shine(0x34)), (0.42, shine(0x0E)), (0.5, shine(0x00)), (1.0, shine(0x00))])?).map_err(w)?;
    gloss.SetRelativeSizeAdjustment(Vector2 { X: 1.0, Y: 1.0 }).map_err(w)?;
    on_it.InsertAtTop(&gloss).map_err(w)?;
    // The rings, under the sweep and the glints, and so faint that the words read through them.
    if rings > 0 && logo {
        on_it.InsertAtTop(&gold_rings(&c, v, if rings >= 2 { 90 } else { 46 })?).map_err(w)?;
    }
    // The sweep: light crossing polished metal, every SHEEN_MS. Not a band laid flat on the card but a shaft of it, leaning
    // as light off a bevel leans: a broad soft glow, a bright core down its middle, and a hairline of light either side of
    // the core, as a cut edge throws. The shaft is one layer, turned, far taller than the card, with every bar in it fading
    // to nothing at both its sides, so that nothing of it ever shows an edge (a band with corners did: a box of light with
    // hard edges crossed the card). It gathers speed and eases to rest, as a thing swung past a lamp does,
    // where it used to slide at one speed.
    let linear = c.CreateLinearEasingFunction().map_err(w)?;
    let swung = c.CreateCubicBezierEasingFunction(Vector2 { X: 0.45, Y: 0.0 }, Vector2 { X: 0.2, Y: 1.0 }).map_err(w)?;
    let straight = |alpha: u8| fading(&c, Vector2 { X: 0.0, Y: 0.0 }, Vector2 { X: 1.0, Y: 0.0 }, &[(0.0, shine(0x00)), (0.5, shine(alpha)), (1.0, shine(0x00))]);
    // From off its left to off its right, with a wait before it sets off and a long one after: where each thing is, across.
    let crossing = |lead: f32, down: f32| -> R<Vector3KeyFrameAnimation> {
        let (off, over) = (Vector3 { X: -0.4 + lead, Y: down, Z: 0.0 }, Vector3 { X: 1.4 + lead, Y: down, Z: 0.0 });
        let across = c.CreateVector3KeyFrameAnimation().map_err(w)?;
        across.InsertKeyFrame(0.0, off).map_err(w)?;
        across.InsertKeyFrameWithEasingFunction(0.06, off, &linear).map_err(w)?;
        across.InsertKeyFrameWithEasingFunction(0.50, over, &swung).map_err(w)?;
        across.InsertKeyFrameWithEasingFunction(1.0, over, &linear).map_err(w)?;
        across.SetDuration(ms(SHEEN_MS)).map_err(w)?;
        across.SetIterationBehavior(AnimationIterationBehavior::Forever).map_err(w)?;
        Ok(across)
    };
    let shaft = crate::stage::container(&c)?;
    shaft.SetRotationAngle(SHEEN_LEAN).map_err(w)?;
    // Each bar of it: how wide in DIPs, how bright at its middle, and how far from the shaft's own middle.
    for (wide, alpha, from_middle) in [(130.0f32, 0x34u8, 0.0f32), (18.0, 0xB8, 0.0), (3.0, 0xE8, 19.0), (2.0, 0x98, -14.0)] {
        let bar = crate::stage::sprite(&c)?;
        bar.SetBrush(&straight(alpha)?).map_err(w)?;
        bar.SetSize(Vector2 { X: wide, Y: SHEEN_TALL }).map_err(w)?;
        bar.SetOffset(Vector3 { X: from_middle - wide / 2.0, Y: -SHEEN_TALL / 2.0, Z: 0.0 }).map_err(w)?;
        shaft.Children().map_err(w)?.InsertAtTop(&bar).map_err(w)?;
    }
    shaft.SetRelativeOffsetAdjustment(Vector3 { X: -0.4, Y: 0.5, Z: 0.0 }).map_err(w)?;
    shaft.StartAnimation(&HSTRING::from("RelativeOffsetAdjustment"), &crossing(0.0, 0.5)?).map_err(w)?;
    on_it.InsertAtTop(&shaft).map_err(w)?;
    // And the rim catches it as it passes: a run of light along the top edge, a little ahead of the shaft (which leans that
    // way), and one along the bottom, a little behind.
    const RUN: f32 = 96.0;
    for (down, lead) in [(0.0f32, 0.035f32), (1.0, -0.035)] {
        let run = crate::stage::sprite(&c)?;
        run.SetBrush(&straight(0xFF)?).map_err(w)?;
        run.SetSize(Vector2 { X: RUN, Y: 1.5 }).map_err(w)?;
        run.SetOffset(Vector3 { X: -RUN / 2.0, Y: -1.5 * down, Z: 0.0 }).map_err(w)?;
        run.SetRelativeOffsetAdjustment(Vector3 { X: -0.4 + lead, Y: down, Z: 0.0 }).map_err(w)?;
        run.StartAnimation(&HSTRING::from("RelativeOffsetAdjustment"), &crossing(lead, down)?).map_err(w)?;
        on_it.InsertAtTop(&run).map_err(w)?;
    }
    // The glints: four-pointed, each two bars of light crossed on its spot over a soft light, that swell up out of nothing
    // as they turn, and are gone again.
    for (across, down, arm, every, when) in GLINTS {
        let glint = crate::stage::container(&c)?;
        glint.SetRelativeOffsetAdjustment(Vector3 { X: across, Y: down, Z: 0.0 }).map_err(w)?;
        let bars = glint.Children().map_err(w)?;
        const THICK: f32 = 2.0;
        let heart = crate::stage::sprite(&c)?;
        let round = c.CreateRadialGradientBrush().map_err(w)?;
        for (at, alpha) in [(0.0, 0xD0), (0.35, 0x50), (1.0, 0x00)] {
            round.ColorStops().map_err(w)?.Append(&c.CreateColorGradientStopWithOffsetAndColor(at, shine(alpha)).map_err(w)?).map_err(w)?;
        }
        heart.SetBrush(&round).map_err(w)?;
        heart.SetSize(Vector2 { X: arm, Y: arm }).map_err(w)?;
        heart.SetOffset(Vector3 { X: -arm / 2.0, Y: -arm / 2.0, Z: 0.0 }).map_err(w)?;
        bars.InsertAtTop(&heart).map_err(w)?;
        for upright in [false, true] {
            let bar = crate::stage::sprite(&c)?;
            let end = if upright { Vector2 { X: 0.0, Y: 1.0 } } else { Vector2 { X: 1.0, Y: 0.0 } };
            bar.SetBrush(&fading(&c, Vector2 { X: 0.0, Y: 0.0 }, end, &[(0.0, shine(0x00)), (0.5, shine(0xFF)), (1.0, shine(0x00))])?).map_err(w)?;
            let (long, short) = (2.0 * arm, THICK);
            bar.SetSize(if upright { Vector2 { X: short, Y: long } } else { Vector2 { X: long, Y: short } }).map_err(w)?;
            bar.SetOffset(if upright { Vector3 { X: -short / 2.0, Y: -arm, Z: 0.0 } } else { Vector3 { X: -arm, Y: -short / 2.0, Z: 0.0 } }).map_err(w)?;
            bars.InsertAtTop(&bar).map_err(w)?;
        }
        // There for about a seventh of its time: up fast, down slower.
        let (comes, full, goes) = (when, when + 0.045, (when + 0.15).min(0.999));
        let seen = c.CreateScalarKeyFrameAnimation().map_err(w)?;
        for (at, opacity) in [(0.0, 0.0), (comes, 0.0), (full, 1.0), (goes, 0.0), (1.0, 0.0)] {
            seen.InsertKeyFrameWithEasingFunction(at, opacity, &linear).map_err(w)?;
        }
        let grown = c.CreateVector3KeyFrameAnimation().map_err(w)?;
        let size = |s: f32| Vector3 { X: s, Y: s, Z: 1.0 };
        for (at, s) in [(0.0, 0.2), (comes, 0.2), (full, 1.0), (goes, 0.2), (1.0, 0.2)] {
            grown.InsertKeyFrameWithEasingFunction(at, size(s), &linear).map_err(w)?;
        }
        let turned = c.CreateScalarKeyFrameAnimation().map_err(w)?;
        for (at, angle) in [(0.0, 0.0), (comes, 0.0), (goes, std::f32::consts::FRAC_PI_4), (1.0, std::f32::consts::FRAC_PI_4)] {
            turned.InsertKeyFrameWithEasingFunction(at, angle, &linear).map_err(w)?;
        }
        glint.SetOpacity(0.0).map_err(w)?;
        for (property, animation) in [("Opacity", seen.cast::<KeyFrameAnimation>().map_err(w)?), ("Scale", grown.cast().map_err(w)?), ("RotationAngle", turned.cast().map_err(w)?)] {
            animation.SetDuration(ms(every)).map_err(w)?;
            animation.SetIterationBehavior(AnimationIterationBehavior::Forever).map_err(w)?;
            glint.StartAnimation(&HSTRING::from(property), &animation).map_err(w)?;
        }
        on_it.InsertAtTop(&glint).map_err(w)?;
    }
    ElementCompositionPreview::SetElementChildVisual(card, &layer).map_err(w)
}

fn show(ctx: &Ctx, id: u32, c: Content) -> R<String> {
    crate::layout::ensure_tracking(ctx)?;
    if TOAST.with_borrow(Option::is_none) {
        let t = build_host(ctx)?;
        TOAST.with_borrow_mut(|s| *s = Some(t));
    }
    let host = TOAST.with_borrow(|s| s.as_ref().map(|t| t.host.clone())).ok_or("toast vanished")?;
    let card = make_card(id, &c, &host)?;
    let slot = ui(&card.slot)?;
    let color = card.color;
    let (was_shown, replaced, overflow) = TOAST.with_borrow_mut(|s| -> R<(bool, Option<Card>, Vec<Card>)> {
        let t = s.as_mut().ok_or("toast vanished")?;
        if !t.shown {
            // Whether the clock shows is decided as each toast comes (it can be switched on and off meanwhile).
            let position = POSITION.with_borrow(Clone::clone);
            t.faded_meters = crate::meters::anchor(&position).map(|a| a.1);
            (t.faded, t.clock) = if position == "clock" { tray_parts(ctx, &t.tray) } else { (Vec::new(), None) };
            // Short of room for a card where it usually ends, it takes the tray and the clock too, never a window's button.
            let snapshot = lock(&SNAPSHOT).clone();
            t.whole_tray = false;
            let (right, free_start) = edges(t, &position, &snapshot)?;
            if right - free_start - 2.0 * EDGE_MARGIN < MIN_W {
                t.whole_tray = true;
                (t.faded, t.clock) = (vec![t.tray.clone()], None);
                crate::log("toast: the taskbar's full, so the card covers the tray and the clock");
            }
            crate::stage::empty(&t.host.cast().map_err(w)?);
            t.deck.clear();
            t.held_drop = None;
        }
        // The same notification again replaces its old card, coming in on top.
        let replaced = t.deck.iter().position(|d| d.id == id).map(|i| t.deck.remove(i));
        t.host.Children().map_err(w)?.Append(&slot).map_err(w)?;
        t.deck.push(card);
        // The daemon keeps the deck to DECK_MAX; but a card it gave up on (its `show` timed out, and ran after) is one it never
        // drops. So the deck has a limit here too, a little above the daemon's: past it, the oldest go.
        let overflow = t.deck.drain(..t.deck.len().saturating_sub(MOST_CARDS)).collect();
        Ok((std::mem::replace(&mut t.shown, true), replaced, overflow))
    })?;
    for old in replaced.iter().chain(&overflow) {
        leave(old, Exit::Fade)?;
    }
    // A card coming in on top ends a drag of the one before, which springs back as it steps behind.
    if let Some(d) = DRAG.with_borrow_mut(Option::take).filter(|d| d.moving) {
        release(d.id, d.tx, 0.0, false);
    }
    place(&lock(&SNAPSHOT).clone());
    TOAST.with_borrow(|s| s.as_ref().map_or(Ok(()), |t| restack(t, Some(id))))?;
    ripple(color);

    TOAST.with_borrow(|s| -> R<()> {
        let t = s.as_ref().ok_or("toast vanished")?;
        t.host.SetIsHitTestVisible(true).map_err(w)?;
        if !was_shown {
            glide(&ui(&t.host)?, 1.0, 0.0, IN_MS)?;
            for e in &t.faded {
                glide(e, 0.0, SLIDE, OUT_MS)?;
            }
            crate::meters::set_hidden(true, t.faded_meters);
        } else {
            // On top of the deck: the new card rises in as the one before steps back.
            snap_to(&slot, 0.0, SLIDE / 2.0)?;
            glide(&slot, 1.0, 0.0, IN_MS)?;
        }
        t.deck.last().map_or(Ok(()), |card| countdown(card, Some(c.ms)))
    })?;
    Ok(if c.ms > 0 { format!("toast {id} shown for {}ms", c.ms) } else { format!("toast {id} shown until it's answered") })
}

/// The ripple from the front card's logo (and the glow under the card), in the logo's color; none without one.
fn ripple(color: Option<Color>) {
    let Some(color) = color else { return crate::ripple::stop() };
    let Some((left, width)) = TOAST.with_borrow(|s| s.as_ref().map(|t| (t.left.get() + t.peeking().1, t.card_w.get()))) else { return };
    let Some(ctx) = crate::CTX.get() else { return };
    // From the logo's center: the card's left edge, its padding, half the logo.
    let y = lock(&SNAPSHOT).height / 2.0;
    let at = Vector2 { X: left + 8.0 + LOGO as f32 / 2.0, Y: y };
    let card = (Vector2 { X: left + width / 2.0, Y: y }, width);
    if let Err(e) = crate::ripple::start(ctx, at, card, color) {
        crate::log(format!("toast ripple: {e}"));
    }
}

/// The bottom bar of the front card: the countdown over `ms_` (none yet: full, waiting), or the progress it shows.
fn countdown(card: &Card, ms_: Option<i64>) -> R<()> {
    // PTV's sea rises or falls as the bar runs down, and waits while it waits.
    if let Some(scene) = &card.scene {
        match ms_ {
            Some(n) if n > 0 && card.progress.is_none() => scene.run(n)?,
            _ => scene.hold()?,
        }
    }
    let v = visual(&ui(&card.countdown)?)?;
    let comp = v.Compositor().map_err(w)?;
    match (card.progress, ms_) {
        (Some(p), _) if p >= 0.0 => v.SetScale(Vector3 { X: p as f32, Y: 1.0, Z: 1.0 }).map_err(w),
        (Some(_), _) => {
            let breathe = comp.CreateScalarKeyFrameAnimation().map_err(w)?;
            breathe.InsertKeyFrame(0.0, 0.25).map_err(w)?;
            breathe.InsertKeyFrame(0.5, 1.0).map_err(w)?;
            breathe.InsertKeyFrame(1.0, 0.25).map_err(w)?;
            breathe.SetDuration(ms(1400)).map_err(w)?;
            breathe.SetIterationBehavior(AnimationIterationBehavior::Forever).map_err(w)?;
            v.StartAnimation(&HSTRING::from("Opacity"), &breathe).map_err(w)
        }
        (None, None) => {
            let _ = v.StopAnimation(&HSTRING::from("Scale"));
            v.SetScale(Vector3 { X: 1.0, Y: 1.0, Z: 1.0 }).map_err(w)
        }
        // No time limit: nothing to count down.
        (None, Some(n)) if n <= 0 => {
            let _ = v.StopAnimation(&HSTRING::from("Scale"));
            v.SetScale(Vector3 { X: 0.0, Y: 1.0, Z: 1.0 }).map_err(w)
        }
        // Shrink toward the left edge (the right end recedes) over the toast's lifetime.
        (None, Some(n)) => {
            let shrink = comp.CreateVector3KeyFrameAnimation().map_err(w)?;
            shrink.InsertKeyFrame(0.0, Vector3 { X: 1.0, Y: 1.0, Z: 1.0 }).map_err(w)?;
            shrink.InsertKeyFrameWithEasingFunction(1.0, Vector3 { X: 0.0, Y: 1.0, Z: 1.0 }, &comp.CreateLinearEasingFunction().map_err(w)?).map_err(w)?;
            shrink.SetDuration(ms(n.max(1))).map_err(w)?;
            v.StartAnimation(&HSTRING::from("Scale"), &shrink).map_err(w)
        }
    }
}

/// Put every card where its place in the deck says: the front one whole; each one behind it shorter, fainter and
/// a step left, its insides and glow faded and all but a sliver clipped; past PEEKS, out of sight. `entering` (a
/// card that brings itself in) keeps its own opacity and translation.
fn restack(t: &Toast, entering: Option<u32>) -> R<()> {
    let Some(front) = t.deck.last() else { return Ok(()) };
    let c = visual(&ui(&front.slot)?)?.Compositor().map_err(w)?;
    let ease = bezier(&c, (0.2, 0.9), (0.25, 1.0))?;
    let h = t.host.ActualHeight().map_err(w)? as f32;
    let sliver = (t.card_w.get() - PEEK).max(0.0);
    let n = t.deck.len();
    for (i, card) in t.deck.iter().enumerate() {
        let k = n - 1 - i;
        let slot = ui(&card.slot)?;
        slot.SetIsHitTestVisible(k == 0).map_err(w)?;
        let back = k > 0;
        if card.behind.swap(back, Ordering::Relaxed) != back {
            card.card.SetBackground(&brush(if back { card.fill_back } else { card.fill })?).map_err(w)?;
        }
        let v = visual(&slot)?;
        let (x, height, opacity) = pose(k as f32);
        v.SetCenterPoint(Vector3 { X: 0.0, Y: h / 2.0, Z: 0.0 }).map_err(w)?;
        tween(&v, "Scale.Y", height, STACK_MS, &ease)?;
        tween(&card.clip, "RightInset", if k == 0 { 0.0 } else { sliver }, STACK_MS, &ease)?;
        // Insides out quickly as a card steps back, in at the stack's pace as it comes forward.
        let (inside, inside_ms) = if k == 0 { (1.0, STACK_MS) } else { (0.0, STACK_MS / 2) };
        tween(&visual(&card.inner)?, "Opacity", inside, inside_ms, &ease)?;
        if let Some(g) = &card.glow {
            tween(&visual(g)?, "Opacity", inside, inside_ms, &ease)?;
        }
        if entering != Some(card.id) {
            tween(&v, "Translation.X", x, STACK_MS, &ease)?;
            tween(&v, "Translation.Y", 0.0, STACK_MS, &ease)?;
            tween(&v, "Opacity", opacity, STACK_MS, &ease)?;
        }
    }
    Ok(())
}

/// Where a card `depth` cards back sits: its shift left, its height (as a scale), its opacity. Fractional while the
/// front card is dragged away and the ones behind come forward.
fn pose(depth: f32) -> (f32, f32, f32) {
    let d = depth.clamp(0.0, PEEKS as f32 + 1.0);
    let steps = d.min(PEEKS as f32);
    let opacity = |k: usize| PEEK_OPACITY.get(k).copied().unwrap_or(0.0);
    let (i, f) = (d.floor() as usize, d.fract());
    (-PEEK * steps, 1.0 - PEEK_SHRINK * steps, opacity(i) + (opacity(i + 1) - opacity(i)) * f)
}

/// While the front card is dragged `tx` right, what's under it shows: the cards behind come forward, the next one
/// whole wherever the front card has moved off it (no further: the cards are translucent), its insides fading in;
/// or, with no card behind, the tray fades back in. `first`: the drag just started, so stop what's animating.
fn reveal(t: &Toast, tx: f32, first: bool) -> R<()> {
    let width = t.card_w.get().max(1.0);
    // All the way once the card is as far as it goes before letting go would throw it off.
    let p = (tx / (width * DISMISS_AT)).clamp(0.0, 1.0);
    let stop = |v: &Visual, props: &[&str]| {
        for prop in props {
            let _ = v.StopAnimation(&HSTRING::from(*prop));
        }
    };
    let n = t.deck.len();
    if n == 1 {
        for e in &t.faded {
            let v = visual(e)?;
            if first {
                stop(&v, &["Opacity", "Translation.Y"]);
            }
            v.SetOpacity(p).map_err(w)?;
            v.Properties().and_then(|s| s.InsertVector3(&HSTRING::from("Translation"), Vector3 { X: 0.0, Y: SLIDE * (1.0 - p), Z: 0.0 })).map_err(w)?;
        }
        return Ok(());
    }
    for (i, card) in t.deck.iter().enumerate().take(n - 1) {
        let k = n - 1 - i;
        let v = visual(&ui(&card.slot)?)?;
        let inner = visual(&card.inner)?;
        let glow = card.glow.as_ref().map(visual).transpose()?;
        if first {
            stop(&v, &["Translation.X", "Translation.Y", "Scale.Y", "Opacity"]);
            if k == 1 {
                let _ = card.clip.StopAnimation(&HSTRING::from("RightInset"));
                stop(&inner, &["Opacity"]);
                if let Some(g) = &glow {
                    stop(g, &["Opacity"]);
                }
                // Coming out from behind: the front card's fill.
                card.behind.store(false, Ordering::Relaxed);
                card.card.SetBackground(&brush(card.fill)?).map_err(w)?;
            }
        }
        let (x, height, opacity) = pose(k as f32 - p);
        v.Properties().and_then(|s| s.InsertVector3(&HSTRING::from("Translation"), Vector3 { X: x, Y: 0.0, Z: 0.0 })).map_err(w)?;
        v.SetScale(Vector3 { X: 1.0, Y: height, Z: 1.0 }).map_err(w)?;
        v.SetOpacity(opacity).map_err(w)?;
        if k == 1 {
            // The front card's left edge, in this card's own coordinates, is where it stops showing.
            card.clip.SetRightInset((width - (tx - x)).clamp(0.0, width)).map_err(w)?;
            inner.SetOpacity(p).map_err(w)?;
            if let Some(g) = &glow {
                g.SetOpacity(p).map_err(w)?;
            }
        }
    }
    Ok(())
}

#[derive(Clone, Copy)]
enum Exit {
    /// Fade and sink, like the whole toast does.
    Fade,
    /// Thrown right from `from` (DIPs off its place) at `speed` (DIPs/ms).
    Fling { from: f32, speed: f32 },
}

/// Animate `card` away, then take its slot out of the host.
fn leave(card: &Card, exit: Exit) -> R<()> {
    let slot = ui(&card.slot)?;
    slot.SetIsHitTestVisible(false).map_err(w)?;
    let v = visual(&slot)?;
    let c = v.Compositor().map_err(w)?;
    let batch = c.CreateScopedBatch(CompositionBatchTypes::Animation).map_err(w)?;
    match exit {
        Exit::Fade => glide(&slot, 0.0, SLIDE, OUT_MS)?,
        Exit::Fling { from, speed } => {
            let to = TOAST.with_borrow(|s| s.as_ref().map_or(400.0, |t| t.card_w.get())) + 40.0;
            let distance = (to - from).max(1.0);
            // Quadratic ease-out leaves at twice its average speed: so it leaves at the speed it was let go at (as
            // near as the bounds on the time allow), and slows as it goes.
            let speed = speed.max(FLING);
            let t = (2.0 * distance / speed).clamp(160.0, 420.0) as i64;
            let ease = bezier(&c, (1.0 / 3.0, 2.0 / 3.0), (2.0 / 3.0, 1.0))?;
            tween(&v, "Translation.X", to, t, &ease)?;
            tween(&v, "Opacity", 0.0, t, &ease)?;
        }
    }
    batch.End().map_err(w)?;
    let slot = card.slot.clone();
    batch
        .Completed(&TypedEventHandler::<IInspectable, CompositionBatchCompletedEventArgs>::new(move |_, _| crate::guard(|| {
            let slot = slot.clone();
            crate::meters::on_ui(move || detach(&slot));
            Ok(())
        })))
        .map_err(w)?;
    Ok(())
}

/// Take `slot` out of the host, if it's still in it.
fn detach(slot: &Grid) {
    let Ok(el) = ui(slot) else { return };
    let Some(parent) = slot.Parent().ok().and_then(|p| p.cast::<pms_xaml::Panel>().ok()) else { return };
    let Ok(children) = parent.Children() else { return };
    let mut i = 0;
    if children.IndexOf(&el, &mut i).unwrap_or(false) {
        crate::stage::unbuild(&el);
        let _ = children.RemoveAt(i);
    }
}

/// Take card `id` out of the deck: it leaves (`exit`) and the ones behind move up. If it was in front, the next one's
/// countdown runs over `next_ms`, or (None) waits for `toast front`. The last card out takes the toast down. False
/// if `id` isn't in the deck.
fn remove(id: u32, exit: Exit, next_ms: Option<i64>) -> R<bool> {
    let gone = TOAST.with_borrow_mut(|s| {
        let t = s.as_mut()?;
        let i = t.deck.iter().position(|c| c.id == id)?;
        let front = i + 1 == t.deck.len();
        Some((t.deck.remove(i), front, t.deck.is_empty()))
    });
    let Some((card, was_front, empty)) = gone else { return Ok(false) };
    leave(&card, exit)?;
    if empty {
        hide()?;
        return Ok(true);
    }
    place(&lock(&SNAPSHOT).clone());
    TOAST.with_borrow(|s| -> R<()> {
        let Some(t) = s.as_ref() else { return Ok(()) };
        restack(t, None)?;
        t.deck.last().filter(|_| was_front).map_or(Ok(()), |f| countdown(f, next_ms))
    })?;
    if was_front {
        // The ripple (and the glow under the card) greeted the card that left.
        crate::ripple::stop();
    }
    Ok(true)
}

/// `toast front`: card `id` is in front now; it counts down over `ms_`.
fn front(id: u32, ms_: i64) -> R<bool> {
    TOAST.with_borrow(|s| match s.as_ref().and_then(|t| t.deck.last()).filter(|c| c.id == id) {
        Some(c) => countdown(c, Some(ms_)).map(|()| true),
        None => Ok(false),
    })
}

/// `toast drop`: the daemon takes card `id` away (its time is up, or the deck is full and it's the oldest); the next front one counts down over `next_ms`.
/// While the pointer holds that card, it waits for the pointer to let go.
fn drop_card(id: u32, next_ms: Option<i64>) -> R<()> {
    if DRAG.with_borrow(|d| d.as_ref().is_some_and(|d| d.id == id && d.moving)) {
        TOAST.with_borrow_mut(|s| s.as_mut().map(|t| t.held_drop = Some((id, next_ms))));
        return Ok(());
    }
    if !remove(id, Exit::Fade, next_ms)? && let Some(n) = next_ms {
        // Already gone (clicked away just before): the front card is the one the daemon means.
        TOAST.with_borrow(|s| s.as_ref().and_then(|t| t.deck.last()).map_or(Ok(()), |c| countdown(c, Some(n))))?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Swiping

/// The front card follows the pointer when dragged sideways; let go, it flies off or springs back.
fn draggable(card: &UIElement, host: &Grid, id: u32) -> R<()> {
    // Where the pointer is (host DIPs, x), if it's down.
    fn at(host: &Grid, a: Option<&PointerRoutedEventArgs>) -> Option<f32> {
        let p = a?.GetCurrentPoint(host).ok()?;
        p.IsInContact().ok()?.then_some(())?;
        p.Position().ok().map(|p| p.X)
    }
    let h = host.clone();
    card.PointerPressed(&PointerEventHandler::new(move |_, a| crate::guard(|| {
        if let (Some(x), Some(pointer)) = (at(&h, a.as_ref()), a.as_ref().and_then(|a| a.Pointer().ok())) {
            DRAGGED.set(false);
            let front = TOAST.with_borrow(|s| s.as_ref().and_then(|t| t.deck.last()).is_some_and(|c| c.id == id));
            if front {
                DRAG.set(Some(Drag { id, pointer, x0: x, moving: false, samples: vec![(Instant::now(), x)], tx: 0.0 }));
            }
        }
        Ok(())
    })))
    .map_err(w)?;
    let (h, el) = (host.clone(), card.downgrade().map_err(w)?);
    card.PointerMoved(&PointerEventHandler::new(move |_, a| crate::guard(|| {
        let Some(x) = at(&h, a.as_ref()) else {
            // Let go somewhere we didn't hear of.
            if let Some(d) = DRAG.with_borrow_mut(|d| d.take_if(|d| d.id == id)).filter(|d| d.moving) {
                release(d.id, d.tx, 0.0, true);
            }
            return Ok(());
        };
        let step = DRAG.with_borrow_mut(|d| {
            let d = d.as_mut().filter(|d| d.id == id)?;
            let dx = x - d.x0;
            let starts = !d.moving && dx.abs() >= DRAG_START;
            if !d.moving && !starts {
                return None;
            }
            d.moving = true;
            let now = Instant::now();
            d.samples.push((now, x));
            d.samples.retain(|(t, _)| now.duration_since(*t) <= VELOCITY_WINDOW);
            d.tx = if dx >= 0.0 { dx } else { -RUBBER * (1.0 - (dx / (3.0 * RUBBER)).exp()) };
            Some((d.tx, starts.then(|| d.pointer.clone())))
        });
        let Some((tx, start)) = step else { return Ok(()) };
        if let Some(pointer) = &start {
            DRAGGED.set(true);
            if let Some(card) = el.upgrade() {
                let _ = card.CapturePointer(pointer);
            }
        }
        follow(id, tx, start.is_some());
        if let Some(a) = a.as_ref() {
            let _ = a.SetHandled(true);
        }
        Ok(())
    })))
    .map_err(w)?;
    let el = card.downgrade().map_err(w)?;
    let up = PointerEventHandler::new(move |_, _| crate::guard(|| {
        let Some(d) = DRAG.with_borrow_mut(|d| d.take_if(|d| d.id == id)) else { return Ok(()) };
        if d.moving {
            if let Some(card) = el.upgrade() {
                let _ = card.ReleasePointerCapture(&d.pointer);
            }
            release(d.id, d.tx, speed(&d.samples), true);
        }
        Ok(())
    }));
    card.PointerReleased(&up).map_err(w)?;
    card.PointerCanceled(&up).map_err(w)?;
    card.PointerCaptureLost(&up).map_err(w)?;
    Ok(())
}

/// Release speed (DIPs/ms, right is positive) over the last moments of a drag.
fn speed(samples: &[(Instant, f32)]) -> f32 {
    match (samples.first(), samples.last()) {
        (Some((t0, x0)), Some((t1, x1))) => {
            let dt = t1.duration_since(*t0).as_secs_f32() * 1000.0;
            if dt < 1.0 { 0.0 } else { (x1 - x0) / dt }
        }
        _ => 0.0,
    }
}

/// Card `id` `tx` DIPs off its place, fading as it goes right. `first`: it was resting (or rising in) until now.
fn follow(id: u32, tx: f32, first: bool) {
    let r = TOAST.with_borrow(|s| -> R<()> {
        let Some(t) = s.as_ref() else { return Ok(()) };
        let Some(card) = t.deck.iter().find(|c| c.id == id) else { return Ok(()) };
        let v = visual(&ui(&card.slot)?)?;
        if first {
            for p in ["Translation.X", "Translation.Y", "Opacity"] {
                let _ = v.StopAnimation(&HSTRING::from(p));
            }
        }
        v.Properties().and_then(|p| p.InsertVector3(&HSTRING::from("Translation"), Vector3 { X: tx, Y: 0.0, Z: 0.0 })).map_err(w)?;
        let width = t.card_w.get().max(1.0);
        v.SetOpacity(1.0 - 0.7 * (tx / width).clamp(0.0, 1.0)).map_err(w)?;
        reveal(t, tx, first)
    });
    if let Err(e) = r {
        crate::log(format!("toast drag: {e}"));
    }
}

/// The pointer let go of card `id`, `tx` DIPs off its place, moving at `speed`. Far enough or fast enough right
/// (and `may_dismiss`), it flies off and the daemon hears `swipe`; otherwise it springs back, carrying on a little
/// the way it was going first.
fn release(id: u32, tx: f32, speed: f32, may_dismiss: bool) {
    let r = (|| -> R<()> {
        let (width, held) = TOAST.with_borrow_mut(|s| {
            let t = s.as_mut()?;
            Some((t.card_w.get(), t.held_drop.take_if(|(h, _)| *h == id).map(|(_, ms)| ms)))
        })
        .ok_or("toast vanished")?;
        if may_dismiss && (tx > width * DISMISS_AT || (speed > FLING && tx > 0.0)) {
            lock(&EVENTS).push(format!("{id} swipe"));
            remove(id, Exit::Fling { from: tx, speed }, held.flatten())?;
            return Ok(());
        }
        TOAST.with_borrow(|s| -> R<()> {
            let Some(t) = s.as_ref() else { return Ok(()) };
            let Some(card) = t.deck.iter().find(|c| c.id == id) else { return Ok(()) };
            // What it had uncovered goes back where it was: the cards behind, or the tray (out again).
            restack(t, Some(id))?;
            for e in &t.faded {
                glide(e, 0.0, SLIDE, OUT_MS)?;
            }
            let v = visual(&ui(&card.slot)?)?;
            let c = v.Compositor().map_err(w)?;
            let spring = c.CreateSpringScalarAnimation().map_err(w)?;
            spring.SetFinalValue(&PropertyValue::CreateSingle(0.0).and_then(|p| p.cast::<IReference<f32>>()).map_err(w)?).map_err(w)?;
            // DIPs per second.
            spring.SetInitialVelocity(speed.clamp(-3.0, 3.0) * 1000.0).map_err(w)?;
            spring.SetDampingRatio(0.72).map_err(w)?;
            spring.SetPeriod(ms(55)).map_err(w)?;
            v.StartAnimation(&HSTRING::from("Translation.X"), &spring).map_err(w)?;
            tween(&v, "Opacity", 1.0, 220, &bezier(&c, (0.2, 0.9), (0.25, 1.0))?)
        })?;
        if let Some(next_ms) = held {
            remove(id, Exit::Fade, next_ms)?;
        }
        Ok(())
    })();
    if let Err(e) = r {
        crate::log(format!("toast release: {e}"));
    }
}

/// Slide the cards out and the tray back. The host stays (transparent, not hit-testable).
pub(crate) fn hide() -> R<()> {
    DRAG.set(None);
    TOAST.with_borrow_mut(|s| -> R<()> {
        let Some(t) = s.as_mut().filter(|t| t.shown) else { return Ok(()) };
        t.shown = false;
        t.deck.clear();
        t.held_drop = None;
        t.host.SetIsHitTestVisible(false).map_err(w)?;
        glide(&ui(&t.host)?, 0.0, SLIDE, OUT_MS)?;
        for e in &t.faded {
            glide(e, 1.0, 0.0, IN_MS)?;
        }
        Ok(())
    })?;
    crate::ripple::stop();
    let before = TOAST.with_borrow(|s| s.as_ref().and_then(|t| t.faded_meters));
    crate::meters::set_hidden(false, before);
    Ok(())
}

/// Remove the host and put the tray back exactly as it was. For `reset`/`detach`.
pub(crate) fn off() -> R<String> {
    DRAG.set(None);
    let Some(t) = TOAST.with_borrow_mut(Option::take) else { return Ok("toast off".into()) };
    lock(&EVENTS).clear();
    crate::meters::set_hidden(false, t.faded_meters);
    // Best effort per element: one that can't be stopped (a visual that never had a Translation to animate
    // says "property not found") must not leave the rest faded, or our host in the tree.
    for e in t.faded.iter().chain([&t.tray]) {
        if let Ok(v) = ElementCompositionPreview::GetElementVisual(e) {
            let _ = v.StopAnimation(&HSTRING::from("Opacity"));
            let _ = v.StopAnimation(&HSTRING::from("Translation.Y"));
        }
        if let Err(e) = snap_to(e, 1.0, 0.0) {
            crate::log(format!("toast off: couldn't put a tray element back: {e}"));
        }
    }
    let host = ui(&t.host)?;
    let parent: pms_xaml::Panel = t.host.Parent().map_err(w)?.cast().map_err(w)?;
    let children = parent.Children().map_err(w)?;
    let mut i = 0;
    if children.IndexOf(&host, &mut i).map_err(w)? {
        crate::stage::unbuild(&host);
        children.RemoveAt(i).map_err(w)?;
    }
    Ok("toast off; tray restored".into())
}

/// The narrowest a card gets when there's no more room than that.
const LEAST_W: f32 = 96.0;

/// Where the cards end on the right, and where the free space they can grow into starts, in taskbar-window DIPs: up to the
/// clock when it shows, else over the whole tray; or as far as something of ours; or, the taskbar being full, over all the tray.
fn edges(t: &Toast, position: &str, snapshot: &Snapshot) -> R<(f32, f32)> {
    let tray: FrameworkElement = t.tray.cast().map_err(w)?;
    let tr = bounds(&t.tray, tray.ActualWidth().map_err(w)?, tray.ActualHeight().map_err(w)?)?;
    let right = match (&t.clock, position) {
        _ if t.whole_tray => tr.X + tr.Width,
        (Some(c), _) => bounds(c, 0.0, 0.0)?.X + EDGE_MARGIN / 2.0,
        (None, "clock") => tr.X + tr.Width,
        (None, kind) => crate::meters::anchor(kind).map_or(tr.X, |a| a.0),
    };
    let free_start = snapshot.free.iter().rev().find(|(_, end)| *end <= tr.X + 1.0).map_or(tr.X, |&(s, _)| s);
    Ok((right, free_start))
}

/// Cover the tray, growing left into the free space as far as the cards want (the widest of them, and room for
/// the ones peeking out behind). Called on layout changes.
pub fn place(snapshot: &Snapshot) {
    TOAST.with(|cell| {
        let Ok(state) = cell.try_borrow() else { return };
        let Some(t) = state.as_ref() else { return };
        let r = (|| -> R<()> {
            let position = POSITION.with_borrow(Clone::clone);
            let (right, free_start) = edges(t, &position, snapshot)?;
            let (_, peek) = t.peeking();
            let want = t.deck.iter().map(|c| c.want).fold(MIN_W, f32::max) + peek;
            // As far left as the cards want, but no further than the free space: past it are the buttons of people's windows,
            // which draw over anything of ours. Short of room, the cards are narrower, never on top of those.
            let left = (right - EDGE_MARGIN - want).max(free_start + EDGE_MARGIN).min(right - EDGE_MARGIN - LEAST_W);
            let host = ui(&t.host)?;
            let origin = bounds(&host.cast::<FrameworkElement>().map_err(w)?.Parent().map_err(w)?.cast().map_err(w)?, 0.0, 0.0)?;
            let width = right - left - EDGE_MARGIN;
            t.host.SetMargin(Thickness { Left: (left - origin.X) as f64, Top: 0.0, Right: 0.0, Bottom: 0.0 }).map_err(w)?;
            t.host.SetWidth(width as f64).map_err(w)?;
            t.left.set(left);
            // Every card the same width, right-aligned; the room at the left is where the ones behind peek out.
            for c in &t.deck {
                c.slot.SetMargin(Thickness { Left: peek as f64, Top: 0.0, Right: 0.0, Bottom: 0.0 }).map_err(w)?;
            }
            let card_w = width - peek;
            if t.card_w.replace(card_w) != card_w {
                // Behind the front card, the sliver that peeks out stays a sliver.
                for c in t.deck.iter().rev().skip(1) {
                    c.clip.SetRightInset((card_w - PEEK).max(0.0)).map_err(w)?;
                }
            }
            Ok(())
        })();
        if let Err(e) = r {
            crate::log(format!("place toast: {e}"));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sky_has_only_so_much_in_it() {
        assert_eq!(sky("mars:0.1:0.2, vega:0.3:0.4,:0.5:0.5,moon:nan:0.1,sun:0.1"), [("mars".to_string(), 0.1, 0.2), ("vega".to_string(), 0.3, 0.4)]);
        assert_eq!(sky(&"mars:0.1:0.2,".repeat(9000)).len(), SKY_MOST);
    }
}
