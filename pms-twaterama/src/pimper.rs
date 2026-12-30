//! The Media Pimper in a window of its own (`--pimper`), as the daemon starts it once it's been pinned from its card on the taskbar
//! (its pimper.rs, which has what it's told and what it says): one set's channel, in a media player's window of the day, like the
//! card's, that stays until it's closed. It's a window as any other, with a button on the taskbar: moved by its title bar or its
//! picture, pulled to any size with the picture kept whole, put away, made as large as the display, or the picture alone over all
//! of it.
//!
//! - Play, pause and stop, or Space. Stopped or paused, the set isn't asked for the picture: it's live, and goes on without it.
//! - Its View menu: the signal the channel comes in through, as the card's; that it's kept on top (its pin does that too); and full
//!   screen (a double click on the picture, or Alt+Enter; Esc leaves it). A right click on the picture opens it there.
//! - Its Favorites menu: the channels. Page Up and Page Down go through them.
//! - Put away, on another desktop or with other windows over all of it, it doesn't ask for the picture either: the last one stays up.
//! - On Number One's channel, the picture's a camera's: dragged, or with the wheel turned, it looks round (`look`), as on the card.
//!
//! The window's own look is GDI's (face.rs); the picture is the set's surface, shown by Windows' compositor over it, scaled there:
//! nothing here runs for any frame of it. All of it is on one thread, and nothing's borrowed while Windows is asked for anything that
//! calls back in here (`Act`).

mod face;

use std::cell::RefCell;
use std::collections::HashMap;
use std::io::BufRead;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::{CompositionBitmapInterpolationMode, CompositionBrush, CompositionStretch, Compositor, SpriteVisual, Visual};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND, DwmGetWindowAttribute, DwmSetWindowAttribute};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, ClientToScreen, CombineRgn, CreateCompatibleBitmap, CreateCompatibleDC, CreateRectRgnIndirect, DeleteDC, DeleteObject, EndPaint, EnumDisplayMonitors, GetDC, GetMonitorInfoW, HDC, HMONITOR, HRGN,
    InvalidateRect, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint, MonitorFromWindow, NULLREGION, PAINTSTRUCT, RGN_AND, RGN_DIFF, RGN_OR, ReleaseDC, SRCCOPY, SelectObject, SetRectRgn,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForWindow, SetProcessDpiAwarenessContext};
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, VK_DOWN, VK_ESCAPE, VK_F11, VK_NEXT, VK_PRIOR, VK_RETURN, VK_SPACE, VK_UP};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows_core::{BOOL, Interface, w};

use crate::button::{icons, its_own};
use crate::window::{say, surface};
use crate::{R, w};
use face::{Area, Fonts, Item, Part, Pen, Places, Words};

/// A line from the daemon is waiting.
const WM_SAID: u32 = WM_APP + 1;
/// The timers of a hop on its hydraulics, and of the pointer's going from over a full screen.
const HOP: usize = 1;
const STILL: usize = 2;
/// The timer that looks whether any of it can be seen, and how often, in ms.
const SEEN: usize = 3;
const SEEN_EVERY: u32 = 500;
/// How long the pointer's still in full screen before it goes, in ms.
const STILL_FOR: u32 = 2_500;
/// How long a signal picked here is shown as on before the set's said so, at the most.
const PICKING: Duration = Duration::from_secs(3);
/// The menus that open, by their place: View, and Favorites.
const VIEW: usize = 1;
const FAVORITES: usize = 3;

/// The window's kind: a window as any other to Windows (it's snapped, and moves as they do), all of it drawn here.
const STYLE: WINDOW_STYLE = WINDOW_STYLE(WS_POPUP.0 | WS_CAPTION.0 | WS_THICKFRAME.0 | WS_SYSMENU.0 | WS_MINIMIZEBOX.0 | WS_MAXIMIZEBOX.0);

/// What's to be done once nothing's borrowed.
enum Act {
    Say(String),
    Repaint,
    Minimize,
    Largest,
    Close,
    Full,
    Top,
    /// Menu opened: which, and where on the screen, if not under its title.
    Open(usize, Option<(i32, i32)>),
    Shut,
    /// The open menu's drawn again.
    List,
    /// Dragged by its picture, as by its title bar.
    Move,
}

/// What a line of an open menu does.
#[derive(Clone, Copy, PartialEq)]
enum Pick {
    Signal(usize),
    Channel(u32),
    OnTop,
    Full,
    Nothing,
}

struct Menu {
    which: usize,
    items: Vec<Item>,
    picks: Vec<Pick>,
    places: Vec<Area>,
    size: (i32, i32),
    /// Its corner on the screen.
    at: (i32, i32),
    hot: Option<usize>,
}

/// The mouse held down on the picture: where it was last, whether it's its right button, and whether it's gone anywhere.
struct Drag {
    at: (i32, i32),
    right: bool,
    moved: bool,
}

struct App {
    hwnd: HWND,
    list: HWND,
    compositor: Compositor,
    sprite: SpriteVisual,
    _target: DesktopWindowTarget,
    said: Receiver<String>,
    s: f32,
    fonts: Fonts,
    places: Places,
    /// What the set says for it, by what it is (as its screen's `pimper` lines have it), and what it says itself, in the user's language.
    says: HashMap<String, String>,
    texts: HashMap<String, String>,
    channels: Vec<(u32, String)>,
    channel: u32,
    power: bool,
    turns: bool,
    /// How wide the picture is, in pixels.
    wide: i32,
    /// Whether it has a picture; stopped (true) or paused with its keys; and whether it's said it's to have one.
    picture: bool,
    held: Option<bool>,
    wants: bool,
    shown: bool,
    /// Other windows are over all of it, or it's on another desktop.
    covered: bool,
    active: bool,
    largest: bool,
    on_top: bool,
    /// In full screen: how it was before.
    full: Option<WINDOWPLACEMENT>,
    pushed: Option<(Part, bool)>,
    /// The pointer's on the pin; and it's gone, still over a full screen, since it was last there.
    hinting: bool,
    hidden: Option<(i32, i32)>,
    menu: Option<Menu>,
    picked: Option<(usize, Instant)>,
    drag: Option<Drag>,
    /// Where it's to be: as it was left, or where its card was.
    place: Option<[i32; 6]>,
    card: Option<(i32, i32)>,
    /// Where it is, as it last said; whether it's being moved or sized by hand; and whether it's opening without coming to the front.
    place_said: String,
    moving: bool,
    quiet: bool,
    /// Going on its hydraulics: since when, and where it stands.
    hop: Option<(Instant, (i32, i32))>,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

/// `act` on the window's state, if it's there and nothing else has it.
fn with<T>(act: impl FnOnce(&mut App) -> T) -> Option<T> {
    APP.with(|a| a.try_borrow_mut().ok().and_then(|mut a| a.as_mut().map(act)))
}

pub fn run() -> R<()> {
    let _ = unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    let _queue = crate::queue()?;
    let compositor = Compositor::new().map_err(w)?;
    let instance = unsafe { GetModuleHandleW(None) }.map_err(w)?;
    let arrow = unsafe { LoadCursorW(None, IDC_ARROW) }.map_err(w)?;
    // The window's class is how the daemon tells it, full screen, from a window that hides the TVs (pms's games.rs `SHELL`).
    let class = WNDCLASSW { style: CS_DBLCLKS, lpfnWndProc: Some(proc), hInstance: instance.into(), lpszClassName: w!("PimpMyShellMediaPimper"), hCursor: arrow, ..Default::default() };
    let list_class = WNDCLASSW { style: CS_DROPSHADOW, lpfnWndProc: Some(list_proc), hInstance: instance.into(), lpszClassName: w!("PimpMyShellMediaPimperMenu"), hCursor: arrow, ..Default::default() };
    unsafe { (RegisterClassW(&class), RegisterClassW(&list_class)) };
    let hwnd = unsafe { CreateWindowExW(WS_EX_APPWINDOW, w!("PimpMyShellMediaPimper"), w!("Media Pimper"), STYLE, 0, 0, 656, 624, None, None, Some(instance.into()), None) }.map_err(w)?;
    let list = unsafe { CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST, w!("PimpMyShellMediaPimperMenu"), None, WS_POPUP, 0, 0, 1, 1, Some(hwnd), None, Some(instance.into()), None) }.map_err(w)?;
    let square = DWMWCP_DONOTROUND;
    let _ = unsafe { DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, (&raw const square).cast(), size_of_val(&square) as u32) };
    // Made with Windows' own frame round it, whatever's said to that: it's asked again, now that it's there.
    let _ = unsafe { SetWindowPos(hwnd, None, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED) };
    icons(hwnd, icon);
    if let Err(e) = its_own(hwnd, "PimpMyShell.MediaPimper") {
        say(&format!("note its button on the taskbar: {e}"));
    }

    let target = unsafe { compositor.cast::<ICompositorDesktopInterop>().map_err(w)?.CreateDesktopWindowTarget(hwnd, true) }.map_err(w)?;
    let sprite = compositor.CreateSpriteVisual().map_err(w)?;
    sprite.SetIsVisible(false).map_err(w)?;
    target.SetRoot(&sprite.cast::<Visual>().map_err(w)?).map_err(w)?;

    let (tx, said) = channel();
    let wake = hwnd.0 as isize;
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            if tx.send(line).is_err() {
                return;
            }
            let _ = unsafe { PostMessageW(Some(HWND(wake as *mut _)), WM_SAID, WPARAM(0), LPARAM(0)) };
        }
        // The daemon's gone, and so does this.
        let _ = tx.send("close".into());
        let _ = unsafe { PostMessageW(Some(HWND(wake as *mut _)), WM_SAID, WPARAM(0), LPARAM(0)) };
    });

    let s = scale(hwnd);
    APP.with_borrow_mut(|a| {
        *a = Some(App {
            hwnd,
            list,
            compositor,
            sprite,
            _target: target,
            said,
            s,
            fonts: Fonts::new(s),
            places: Places::new(656, 624, 1.0, &[], 0),
            says: HashMap::new(),
            texts: HashMap::new(),
            channels: Vec::new(),
            channel: 0,
            power: true,
            turns: false,
            wide: 640,
            picture: false,
            held: None,
            wants: false,
            shown: false,
            covered: false,
            active: false,
            largest: false,
            on_top: false,
            full: None,
            pushed: None,
            hinting: false,
            hidden: None,
            menu: None,
            picked: None,
            drag: None,
            place: None,
            card: None,
            place_said: String::new(),
            moving: false,
            quiet: false,
            hop: None,
        })
    });
    let mut msg = MSG::default();
    while unsafe { GetMessageW(&mut msg, None, 0, 0) }.as_bool() {
        unsafe {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    APP.with_borrow_mut(|a| *a = None);
    Ok(())
}

fn scale(hwnd: HWND) -> f32 {
    unsafe { GetDpiForWindow(hwnd) }.max(96) as f32 / 96.0
}

/// The rectangle of the display `at` is on, or nearest to: all of it, and what the taskbar leaves of it.
fn display(at: POINT) -> (RECT, RECT) {
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    let _ = unsafe { GetMonitorInfoW(MonitorFromPoint(at, MONITOR_DEFAULTTONEAREST), &mut info) };
    (info.rcMonitor, info.rcWork)
}

fn display_of(hwnd: HWND) -> (RECT, RECT) {
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    let _ = unsafe { GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut info) };
    (info.rcMonitor, info.rcWork)
}

/// Every display: all of it, and what the taskbar leaves of it.
fn displays() -> Vec<(RECT, RECT)> {
    unsafe extern "system" fn each(_: HMONITOR, _: HDC, r: *mut RECT, all: LPARAM) -> BOOL {
        let (r, all) = unsafe { (&*r, &mut *(all.0 as *mut Vec<RECT>)) };
        all.push(*r);
        BOOL(1)
    }
    let mut all: Vec<RECT> = Vec::new();
    let _ = unsafe { EnumDisplayMonitors(None, None, Some(each), LPARAM(&raw mut all as isize)) };
    all.into_iter().map(|r| display(POINT { x: r.left, y: r.top })).collect()
}

/// Whether nothing of `window` can be seen: what's of it on `displays` is nothing once each of what's `over` it has been cut out.
fn unseen(window: &RECT, displays: &[RECT], mut over: impl Iterator<Item = RECT>) -> bool {
    let set = |region: HRGN, r: &RECT| {
        let _ = unsafe { SetRectRgn(region, r.left, r.top, r.right, r.bottom) };
    };
    unsafe {
        let (left, part) = (CreateRectRgnIndirect(&RECT::default()), CreateRectRgnIndirect(&RECT::default()));
        for d in displays {
            set(part, d);
            CombineRgn(Some(left), Some(left), Some(part), RGN_OR);
        }
        set(part, window);
        let none = CombineRgn(Some(left), Some(left), Some(part), RGN_AND) == NULLREGION
            || over.any(|r| {
                set(part, &r);
                CombineRgn(Some(left), Some(left), Some(part), RGN_DIFF) == NULLREGION
            });
        let _ = (DeleteObject(left.into()), DeleteObject(part.into()));
        none
    }
}

/// Whether none of it can be seen: it's on another desktop, or what's left of it once the windows over it have been cut out of it is
/// nothing. One that might be seen through, or might not be all it says it is, isn't counted as over it.
fn covered(hwnd: HWND) -> bool {
    let cloaked = |of: HWND| {
        let mut why = 0u32;
        unsafe { DwmGetWindowAttribute(of, DWMWA_CLOAKED, (&raw mut why).cast(), size_of_val(&why) as u32) }.is_ok() && why != 0
    };
    let bounds = |of: HWND| {
        let mut r = RECT::default();
        unsafe { DwmGetWindowAttribute(of, DWMWA_EXTENDED_FRAME_BOUNDS, (&raw mut r).cast(), size_of_val(&r) as u32) }.is_ok().then_some(r)
    };
    if cloaked(hwnd) {
        return true;
    }
    // What's drawn of it: the largest it can be, the window's own edges are past its display's.
    let (mut r, mut corner) = (RECT::default(), POINT::default());
    if unsafe { IsIconic(hwnd) }.as_bool() || unsafe { GetClientRect(hwnd, &mut r) }.is_err() || !unsafe { ClientToScreen(hwnd, &mut corner) }.as_bool() {
        return false;
    }
    let r = RECT { left: corner.x, top: corner.y, right: corner.x + r.right, bottom: corner.y + r.bottom };
    // Behind the taskbar it isn't seen either, but in full screen, which is over that.
    let full = with(|a| a.full.is_some()) == Some(true);
    let displays: Vec<RECT> = displays().into_iter().map(|(all, work)| if full { all } else { work }).collect();
    let through = (WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOREDIRECTIONBITMAP).0;
    let mut at = hwnd;
    let above = std::iter::from_fn(|| {
        at = unsafe { GetWindow(at, GW_HWNDPREV) }.ok()?;
        Some(at)
    });
    // (As many as there might be: the order can change under it.)
    let over = above.take(1_000).filter(|w| unsafe { IsWindowVisible(*w).as_bool() && !IsIconic(*w).as_bool() && GetWindowLongPtrW(*w, GWL_EXSTYLE) as u32 & through == 0 && !cloaked(*w) }).filter_map(bounds);
    unseen(&r, &displays, over)
}

/// Looks whether it can be seen, and has the picture asked for, or not, to suit.
fn look(hwnd: HWND) {
    let now = covered(hwnd);
    let acts = with(|a| {
        if a.covered == now {
            return Vec::new();
        }
        a.covered = now;
        a.settle()
    });
    act(hwnd, acts.unwrap_or_default());
}

/// Its icon, `size` pixels across, for its button on the taskbar and Alt+Tab: the title bar's, as many times its size as go whole.
fn icon(size: i32) -> Vec<u32> {
    let k = (size / face::ICON[0].len() as i32).max(1);
    let (x0, y0) = ((size - face::ICON[0].len() as i32 * k) / 2, (size - face::ICON.len() as i32 * k) / 2);
    (0..size * size)
        .map(|n| {
            let (c, r) = ((n % size - x0).div_euclid(k), (n / size - y0).div_euclid(k));
            let letter = usize::try_from(r).ok().and_then(|r| face::ICON.get(r)).and_then(|row| usize::try_from(c).ok().and_then(|c| row.as_bytes().get(c)));
            letter.and_then(|b| face::ink(*b)).map_or(0, |c| 0xFF00_0000 | c)
        })
        .collect()
}

/// Where a window is, as it's said to the daemon: Windows' own `p` of it, but where it `stands` on the screen if that's neither as large
/// as it can be nor put away, since of one that's snapped `p` has where it was before. Windows counts such places from the corner of
/// what the taskbar leaves of the display (`all` of it, and that, `work`).
fn place_of(p: &WINDOWPLACEMENT, stands: Option<RECT>, (all, work): (RECT, RECT), on_top: bool) -> String {
    let (mut r, by) = (p.rcNormalPosition, (work.left - all.left, work.top - all.top));
    if let Some(s) = stands.filter(|_| p.showCmd == SW_SHOWNORMAL.0 as u32) {
        r = RECT { left: s.left - by.0, top: s.top - by.1, right: s.right - by.0, bottom: s.bottom - by.1 };
    }
    // (Put away, it says what it goes back to; otherwise that may be left from before.)
    let largest = p.showCmd == SW_SHOWMAXIMIZED.0 as u32 || (p.showCmd == SW_SHOWMINIMIZED.0 as u32 && p.flags.contains(WPF_RESTORETOMAXIMIZED));
    format!("placed {} {} {} {} {} {}", r.left, r.top, r.right - r.left, r.bottom - r.top, u8::from(largest), u8::from(on_top))
}

/// What's to be said of where a window is, `now`: nothing if that's what was last `said`, or while it's `on_its_way` somewhere.
fn place_news(said: &mut String, now: String, on_its_way: bool) -> Option<String> {
    if on_its_way || *said == now {
        return None;
    }
    said.clone_from(&now);
    Some(now)
}

/// A word of a line the daemon says, as a number.
fn number(text: &str) -> i32 {
    text.trim().parse().unwrap_or(0)
}

impl App {
    /// The first of what the set says for `what`.
    fn one(&self, what: &str) -> &str {
        self.says.get(what).map_or("", |s| s.split('\t').next().unwrap_or(""))
    }

    fn text(&self, what: &str) -> &str {
        self.texts.get(what).map_or("", String::as_str)
    }

    fn playing(&self) -> bool {
        self.picture && self.held.is_none() && self.power
    }

    fn title(&self) -> String {
        let (clip, name) = (self.one("clip"), self.one("title"));
        let name = if name.is_empty() { "Media Pimper" } else { name };
        if clip.is_empty() || !self.power { name.to_string() } else { format!("{clip} - {name}") }
    }

    /// The signals' names, and the one that's on: as picked here a moment ago, or as the set says.
    fn signals(&self) -> (Vec<String>, usize) {
        let mut said = self.says.get("view").map_or("", String::as_str).split('\t');
        let on = said.next().and_then(|n| n.parse().ok()).unwrap_or(0);
        (said.map(str::to_string).collect(), self.picked.filter(|p| p.1.elapsed() < PICKING).map_or(on, |p| p.0))
    }

    /// Everything's place, at the size it is: and the picture's.
    fn arrange(&mut self) -> R<()> {
        let mut r = RECT::default();
        unsafe { GetClientRect(self.hwnd, &mut r) }.map_err(w)?;
        let (wide, tall) = (r.right.max(1), r.bottom.max(1));
        let (menus, address) = unsafe {
            let dc = GetDC(Some(self.hwnd));
            let menus: Vec<i32> = self.menus().iter().map(|m| self.fonts.wide(dc, m)).collect();
            let address = self.fonts.wide(dc, self.one("address"));
            ReleaseDC(Some(self.hwnd), dc);
            (menus, address)
        };
        self.places = Places::new(wide, tall, self.s, &menus, address);
        let room = if self.full.is_some() { Area::new(0, 0, wide, tall) } else { self.places.room };
        let at = face::picture_in(room);
        self.wide = at.w;
        self.sprite.SetOffset(windows_numerics::Vector3 { X: at.x as f32, Y: at.y as f32, Z: 0.0 }).map_err(w)?;
        self.sprite.SetSize(windows_numerics::Vector2 { X: at.w as f32, Y: at.h as f32 }).map_err(w)
    }

    fn menus(&self) -> Vec<String> {
        self.says.get("menu").map(|m| m.split('\t').map(str::to_string).collect()).unwrap_or_default()
    }

    /// Whether it wants the picture now, said when that changes; and the picture's shown only while it's playing.
    fn settle(&mut self) -> Vec<Act> {
        let put_away = unsafe { IsIconic(self.hwnd) }.as_bool();
        let wants = self.shown && !put_away && !self.covered && self.held.is_none();
        let _ = self.sprite.SetIsVisible(self.playing());
        let mut acts = vec![Act::Repaint];
        if wants != self.wants {
            self.wants = wants;
            acts.push(Act::Say(format!("wants {}", u8::from(wants))));
        }
        acts
    }

    /// Where it is, as the daemon's to keep it: as it is when it's neither as large as it can be nor put away.
    fn placed(&mut self) -> Act {
        self.place_said = self.place_now();
        Act::Say(self.place_said.clone())
    }

    fn place_now(&self) -> String {
        if let Some(p) = &self.full {
            return place_of(p, None, display_of(self.hwnd), self.on_top);
        }
        let (mut p, mut r) = (WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() }, RECT::default());
        let _ = unsafe { GetWindowPlacement(self.hwnd, &mut p) };
        // In the middle of a hop, where that's from.
        let stands = unsafe { GetWindowRect(self.hwnd, &mut r) }.is_ok().then(|| {
            let (x, y) = self.hop.map_or((r.left, r.top), |h| h.1);
            RECT { left: x, top: y, right: x + r.right - r.left, bottom: y + r.bottom - r.top }
        });
        place_of(&p, stands, display_of(self.hwnd), self.on_top)
    }

    /// Where it is, if that isn't what it last said: snapped, made as large as it can be or sent to another display, nothing else
    /// says so. Not while it's on its way somewhere.
    fn placed_since(&mut self) -> Vec<Act> {
        let on_its_way = !self.shown || self.moving || self.hop.is_some() || unsafe { IsIconic(self.hwnd) }.as_bool();
        let now = self.place_now();
        place_news(&mut self.place_said, now, on_its_way).map(Act::Say).into_iter().collect()
    }

    fn press(&mut self, part: Part) -> Vec<Act> {
        match part {
            Part::Pin => vec![Act::Top],
            Part::Minimize => vec![Act::Minimize],
            Part::Maximize => vec![Act::Largest],
            Part::Close => vec![Act::Close],
            Part::Play => {
                self.held = None;
                let mut acts = self.settle();
                if !self.power {
                    acts.push(Act::Say("on".into()));
                }
                acts
            }
            Part::Pause | Part::Stop => {
                self.held = Some(part == Part::Stop);
                self.settle()
            }
            Part::Menu(_) | Part::Picture => Vec::new(),
        }
    }

    /// The line of the open menu at screen point `at`.
    fn line_at(&self, at: (i32, i32)) -> Option<usize> {
        let m = self.menu.as_ref()?;
        let at = (at.0 - m.at.0, at.1 - m.at.1);
        m.places.iter().position(|p| p.has(at)).filter(|i| m.picks[*i] != Pick::Nothing)
    }

    fn pick(&mut self, line: usize) -> Vec<Act> {
        let Some(pick) = self.menu.as_ref().and_then(|m| m.picks.get(line)).copied() else { return Vec::new() };
        let mut acts = vec![Act::Shut];
        match pick {
            Pick::Signal(n) if n != self.signals().1 => {
                self.picked = Some((n, Instant::now()));
                acts.push(Act::Say(format!("signal {n}")));
            }
            Pick::Channel(n) => acts.push(Act::Say(format!("tune {n}"))),
            Pick::OnTop => acts.push(Act::Top),
            Pick::Full => acts.push(Act::Full),
            Pick::Signal(_) | Pick::Nothing => {}
        }
        acts
    }

    /// Menu `which`'s lines, and what each does.
    fn items(&self, which: usize) -> (Vec<Item>, Vec<Pick>) {
        const DOT: &str = "\u{25CF}";
        const TICK: &str = "\u{221A}";
        let line = |words: &str, mark: bool, sign: &'static str, enabled: bool, keys: &'static str| Item::Line { words: words.to_string(), mark: if mark { sign } else { "" }, enabled, keys };
        if which == FAVORITES {
            return self.channels.iter().map(|(n, name)| (line(name, self.power && *n == self.channel, DOT, true, ""), Pick::Channel(*n))).unzip();
        }
        let (names, on) = self.signals();
        // On the console's channel, which comes in on a component cable, no signal applies; and it's what plays that takes one up.
        let any = self.one("input") != "component" && self.playing();
        let (mut items, mut picks): (Vec<Item>, Vec<Pick>) = names.iter().enumerate().map(|(i, name)| (line(name, i == on, DOT, any, ""), if any { Pick::Signal(i) } else { Pick::Nothing })).unzip();
        if !items.is_empty() {
            items.push(Item::Rule);
            picks.push(Pick::Nothing);
        }
        items.push(line(self.text("on_top"), self.on_top, TICK, true, ""));
        picks.push(Pick::OnTop);
        items.push(line(self.text("full_screen"), self.full.is_some(), TICK, true, "Alt+Enter"));
        picks.push(Pick::Full);
        (items, picks)
    }

    /// The left button (or the right, `right`) pressed at `at`, in the window's pixels.
    fn down(&mut self, at: (i32, i32), right: bool) -> Vec<Act> {
        let mut acts = Vec::new();
        let part = if self.full.is_some() { Some(Part::Picture) } else { self.places.at(at) };
        if let Some(m) = &self.menu {
            // On its list, it's picked as the button comes up. Anywhere else shuts it, and that's all a press there does, but for
            // the other menu's title.
            let on = self.on_screen(at);
            if Area::new(m.at.0, m.at.1, m.size.0, m.size.1).has(on) {
                return acts;
            }
            let which = m.which;
            acts.push(Act::Shut);
            if let Some(Part::Menu(i @ (VIEW | FAVORITES))) = part
                && i != which
            {
                acts.push(Act::Open(i, None));
            }
            return acts;
        }
        match part {
            Some(Part::Menu(i @ (VIEW | FAVORITES))) if !right => acts.push(Act::Open(i, None)),
            Some(Part::Picture) => self.drag = Some(Drag { at, right, moved: false }),
            Some(Part::Menu(_)) | None => {}
            Some(key) if !right => {
                self.pushed = Some((key, true));
                acts.push(Act::Repaint);
            }
            Some(_) => {}
        }
        acts
    }

    fn on_screen(&self, at: (i32, i32)) -> (i32, i32) {
        let mut p = POINT { x: at.0, y: at.1 };
        let _ = unsafe { ClientToScreen(self.hwnd, &mut p) };
        (p.x, p.y)
    }

    /// The pointer moved to `at`.
    fn moved(&mut self, at: (i32, i32)) -> Vec<Act> {
        let mut acts = Vec::new();
        if self.menu.is_some() {
            let hot = self.line_at(self.on_screen(at));
            let over = self.places.at(at);
            if let Some(m) = self.menu.as_mut() {
                // Along the bar with one open, the next opens, as they did.
                if let Some(Part::Menu(i @ (VIEW | FAVORITES))) = over
                    && i != m.which
                    && self.full.is_none()
                {
                    return vec![Act::Shut, Act::Open(i, None)];
                }
                if m.hot != hot {
                    m.hot = hot;
                    acts.push(Act::List);
                }
            }
            return acts;
        }
        if let Some((part, on)) = self.pushed {
            let now = self.places.at(at) == Some(part);
            if now != on {
                self.pushed = Some((part, now));
                acts.push(Act::Repaint);
            }
            return acts;
        }
        let turns = self.turns && self.playing();
        if let Some(d) = self.drag.as_mut() {
            let (dx, dy) = (at.0 - d.at.0, at.1 - d.at.1);
            // A hand that isn't quite still isn't a drag.
            if !d.moved && dx.abs().max(dy.abs()) < 4 {
                return acts;
            }
            d.moved = true;
            if turns {
                // As far as on the card, whose picture's 640 across, however big this one is; what's short of one is left for next time.
                let by = |n: i32| (n as f32 * 640.0 / self.wide.max(1) as f32) as i32;
                let (x, y) = (by(dx), by(dy));
                let back = |n: i32| (n as f32 * self.wide.max(1) as f32 / 640.0).round() as i32;
                d.at = (d.at.0 + back(x), d.at.1 + back(y));
                if (x, y) != (0, 0) {
                    acts.push(Act::Say(if d.right { format!("look 0 0 0 {x} {y}") } else { format!("look {x} {y} 0 0 0") }));
                }
            } else if !d.right && self.full.is_none() {
                self.drag = None;
                acts.push(Act::Move);
            }
            return acts;
        }
        let hinting = self.full.is_none() && self.places.at(at) == Some(Part::Pin);
        if hinting != self.hinting {
            self.hinting = hinting;
            acts.push(Act::Repaint);
        }
        acts
    }

    /// The button let go of at `at`.
    fn up(&mut self, at: (i32, i32), right: bool) -> Vec<Act> {
        if self.menu.is_some() {
            return self.line_at(self.on_screen(at)).map(|line| self.pick(line)).unwrap_or_default();
        }
        if let Some((part, on)) = self.pushed.take() {
            let mut acts = vec![Act::Repaint];
            if on {
                acts.extend(self.press(part));
            }
            return acts;
        }
        match self.drag.take() {
            Some(d) if right && d.right && !d.moved => vec![Act::Open(VIEW, Some(self.on_screen(at)))],
            _ => Vec::new(),
        }
    }

    fn key(&mut self, key: u16) -> Vec<Act> {
        if let Some(m) = self.menu.as_mut() {
            let step = |by: isize| {
                let n = m.items.len() as isize;
                let from = m.hot.map_or(if by > 0 { -1 } else { n }, |h| h as isize);
                (1..=n).map(|k| (from + by * k).rem_euclid(n) as usize).find(|i| m.picks[*i] != Pick::Nothing)
            };
            return match key {
                k if k == VK_ESCAPE.0 => vec![Act::Shut],
                k if k == VK_DOWN.0 || k == VK_UP.0 => {
                    m.hot = step(if k == VK_DOWN.0 { 1 } else { -1 });
                    vec![Act::List]
                }
                k if k == VK_RETURN.0 => m.hot.map(|h| self.pick(h)).unwrap_or_default(),
                _ => Vec::new(),
            };
        }
        match key {
            k if k == VK_SPACE.0 => self.press(if self.held.is_none() && self.power { Part::Pause } else { Part::Play }),
            k if k == VK_PRIOR.0 => vec![Act::Say("step 1".into())],
            k if k == VK_NEXT.0 => vec![Act::Say("step -1".into())],
            k if k == VK_F11.0 => vec![Act::Full],
            k if k == VK_ESCAPE.0 && self.full.is_some() => vec![Act::Full],
            _ => Vec::new(),
        }
    }

    /// A line the daemon's said. Opening and going are the caller's, with nothing borrowed.
    fn heard(&mut self, line: &str) -> Vec<Act> {
        let (word, rest) = line.split_once([' ', '\t']).unwrap_or((line, ""));
        match word {
            "says" => {
                let (what, says) = rest.split_once('\t').unwrap_or((rest, ""));
                let had = self.says.contains_key("hydraulics");
                // Off, or as it starts, the set says nothing for the card: its menus and its words for things stay as they were.
                if rest.contains('\t') {
                    self.says.insert(what.to_string(), says.to_string());
                } else if what == "hydraulics" || (matches!(what, "clip" | "rate") && (self.wants || self.held.is_some())) {
                    // (Nothing's said to be on while the picture isn't asked for: unless it's stopped, what was on stays, as the
                    // picture does.)
                    self.says.remove(what);
                }
                if what == "view" && self.picked.is_some_and(|p| says.split('\t').next() == Some(p.0.to_string().as_str())) {
                    self.picked = None;
                }
                if what == "hydraulics" && !had && self.shown {
                    self.start_hopping();
                }
                if matches!(what, "menu" | "address") {
                    let _ = self.arrange();
                }
            }
            "text" => {
                let (what, says) = rest.split_once(' ').unwrap_or((rest, ""));
                self.texts.insert(what.to_string(), says.to_string());
            }
            "channels" => {
                let mut words = rest.split('\t');
                self.channels.clear();
                while let (Some(n), Some(name)) = (words.next(), words.next()) {
                    self.channels.push((number(n) as u32, name.to_string()));
                }
            }
            "channel" => self.channel = number(rest) as u32,
            "power" => self.power = number(rest) != 0,
            "turns" => self.turns = number(rest) != 0,
            "place" => {
                let n: Vec<i32> = rest.split(' ').map(number).collect();
                self.place = n.try_into().ok();
            }
            "card" => self.card = rest.split_once(' ').map(|(x, y)| (number(x), number(y))),
            "picture" => {
                let handle = rest.trim().parse::<usize>().unwrap_or(0);
                if let Err(e) = self.show(handle) {
                    say(&format!("note its picture: {e}"));
                }
            }
            _ => return Vec::new(),
        }
        self.settle()
    }

    /// The set's surface, by its handle here (0: none), as the picture.
    fn show(&mut self, handle: usize) -> R<()> {
        // Not to be had because it isn't asked for: the last one stays up, for when it's seen again (or a small picture of it is).
        if handle == 0 && !self.wants && self.held.is_none() && self.power {
            return Ok(());
        }
        self.picture = false;
        if handle == 0 {
            return self.sprite.SetBrush(None::<&CompositionBrush>).map_err(w);
        }
        let brush = self.compositor.CreateSurfaceBrushWithSurface(&surface(&self.compositor, handle)?).map_err(w)?;
        // Its samples are narrower than the screen's pixels: scaled to 4:3 smoothly, as a capture card's player did.
        brush.SetStretch(CompositionStretch::Fill).map_err(w)?;
        brush.SetBitmapInterpolationMode(CompositionBitmapInterpolationMode::Linear).map_err(w)?;
        self.sprite.SetBrush(&brush).map_err(w)?;
        self.picture = true;
        Ok(())
    }

    fn start_hopping(&mut self) {
        let mut moves = BOOL(1);
        let _ = unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some((&raw mut moves).cast()), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)) };
        let mut r = RECT::default();
        if self.hop.is_none() && moves.as_bool() && !self.largest && self.full.is_none() && !unsafe { IsIconic(self.hwnd) }.as_bool() && unsafe { GetWindowRect(self.hwnd, &mut r) }.is_ok() {
            self.hop = Some((Instant::now(), (r.left, r.top)));
            unsafe { SetTimer(Some(self.hwnd), HOP, 15, None) };
        }
    }

    fn paint(&self, dc: HDC, size: (i32, i32)) {
        let pen = Pen { dc, fonts: &self.fonts, s: self.s };
        let playing = self.playing();
        let state = match self.held {
            _ if !self.power => self.text("off"),
            Some(true) => self.one("stopped"),
            Some(false) => self.one("paused"),
            None if playing => self.one("playing"),
            None => self.one("connecting"),
        };
        let note = if playing { "" } else { state };
        if self.full.is_some() {
            let all = Area::new(0, 0, size.0, size.1);
            pen.fill(all, face::DARK);
            return pen.text_middle(all, note, face::LIGHT);
        }
        let (title, menus) = (self.title(), self.menus());
        let says = Words {
            title: &title,
            menus: &menus,
            open: self.menu.as_ref().map(|m| m.which),
            address_name: self.one("address"),
            address: self.one("source"),
            state: if self.hinting { self.text("on_top") } else { state },
            rate: if playing { self.one("rate") } else { "" },
            live: if playing { self.one("live") } else { "" },
            note,
            pushed: self.pushed.filter(|p| p.1).map(|p| p.0),
            active: self.active,
            largest: self.largest,
            on_top: self.on_top,
        };
        face::draw(&pen, &self.places, &says);
    }
}

/// How it goes on its hydraulics: how far down from where it stands, in DIPs, by when in all of `HOPS`. Down; up, and down, twice; and
/// off the ground, and down again.
const HOPS: f32 = 0.9;
const HOPPING: [(f32, f32); 11] = [(0.0, 0.0), (0.10, 9.0), (0.20, -2.0), (0.30, -15.0), (0.42, 0.0), (0.50, 4.0), (0.60, -12.0), (0.70, 0.0), (0.82, -28.0), (0.93, 5.0), (1.0, 0.0)];

fn hopped(at: f32) -> f32 {
    let i = HOPPING.iter().rposition(|k| k.0 <= at).unwrap_or(0);
    let (Some(a), Some(b)) = (HOPPING.get(i), HOPPING.get(i + 1)) else { return 0.0 };
    let t = (at - a.0) / (b.0 - a.0);
    a.1 + (b.1 - a.1) * t * t * (3.0 - 2.0 * t)
}

/// Does what's to be done, with nothing borrowed.
fn act(hwnd: HWND, acts: Vec<Act>) {
    for a in acts {
        match a {
            Act::Say(line) => say(&line),
            Act::Repaint => {
                let _ = unsafe { InvalidateRect(Some(hwnd), None, false) };
                // Its title's its button's on the taskbar too.
                if let Some(title) = with(|a| a.title()) {
                    let mut had = [0u16; 256];
                    let n = unsafe { GetWindowTextW(hwnd, &mut had) }.max(0) as usize;
                    if String::from_utf16_lossy(&had[..n]) != title.chars().take(250).collect::<String>() {
                        let _ = unsafe { SetWindowTextW(hwnd, &windows_core::HSTRING::from(title.chars().take(250).collect::<String>())) };
                    }
                }
            }
            Act::Minimize => {
                land(hwnd);
                let _ = unsafe { ShowWindow(hwnd, SW_MINIMIZE) };
            }
            Act::Largest => {
                land(hwnd);
                let largest = unsafe { IsZoomed(hwnd) }.as_bool();
                let _ = unsafe { ShowWindow(hwnd, if largest { SW_RESTORE } else { SW_MAXIMIZE }) };
            }
            Act::Close => close(hwnd),
            Act::Full => full(hwnd),
            Act::Top => {
                let Some(on_top) = with(|a| {
                    a.on_top = !a.on_top;
                    a.on_top
                }) else { continue };
                put_on_top(hwnd, on_top);
                let acts = with(|a| vec![Act::Repaint, a.placed()]).unwrap_or_default();
                act(hwnd, acts);
            }
            Act::Open(which, at) => open_menu(hwnd, which, at),
            Act::Shut => shut_menu(hwnd),
            Act::List => {
                if let Some(list) = with(|a| a.list) {
                    let _ = unsafe { InvalidateRect(Some(list), None, false) };
                }
            }
            Act::Move => unsafe {
                let _ = ReleaseCapture();
                let mut at = POINT::default();
                let _ = GetCursorPos(&mut at);
                let _ = PostMessageW(Some(hwnd), WM_NCLBUTTONDOWN, WPARAM(HTCAPTION as usize), LPARAM(packed(at)));
            },
        }
    }
}

fn packed(at: POINT) -> isize {
    ((at.y as u32 & 0xFFFF) << 16 | at.x as u32 & 0xFFFF) as i32 as isize
}

fn put_on_top(hwnd: HWND, on_top: bool) {
    let _ = unsafe { SetWindowPos(hwnd, Some(if on_top { HWND_TOPMOST } else { HWND_NOTOPMOST }), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
}

/// Closed, by whoever's watching: where it was's kept, and that it's not to be back.
fn close(hwnd: HWND) {
    let acts = with(|a| vec![a.placed(), Act::Say("closed".into())]).unwrap_or_default();
    act(hwnd, acts);
    let _ = unsafe { DestroyWindow(hwnd) };
}

/// Done with its hop, if it's in the middle of one: back where that's from, for where it goes next to be from there.
fn land(hwnd: HWND) {
    if let Some((_, (x, y))) = with(|a| a.hop.take()).flatten() {
        let _ = unsafe { SetWindowPos(hwnd, None, x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE) };
    }
}

/// In full screen, over all of the display it's on, if that's another size since, or another display.
fn fill(hwnd: HWND) {
    if with(|a| a.full.is_some()) != Some(true) || unsafe { IsIconic(hwnd) }.as_bool() {
        return;
    }
    let (mut r, all) = (RECT::default(), display_of(hwnd).0);
    if unsafe { GetWindowRect(hwnd, &mut r) }.is_ok() && r != all {
        let _ = unsafe { SetWindowPos(hwnd, None, all.left, all.top, all.right - all.left, all.bottom - all.top, SWP_NOZORDER | SWP_NOACTIVATE) };
    }
}

/// To the picture alone over the whole display, or back.
fn full(hwnd: HWND) {
    shut_menu(hwnd);
    land(hwnd);
    let was = with(|a| a.full.take()).flatten();
    if let Some(p) = was {
        unsafe {
            SetWindowLongPtrW(hwnd, GWL_STYLE, (STYLE | WS_VISIBLE).0 as isize);
            let _ = KillTimer(Some(hwnd), STILL);
            // Twice: going back to a display of another scale changes its size to suit.
            for _ in 0..2 {
                let _ = SetWindowPlacement(hwnd, &p);
            }
            let _ = SetWindowPos(hwnd, None, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_FRAMECHANGED);
        }
        with(|a| a.hidden = None);
    } else {
        let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
        let all = display_of(hwnd).0;
        if unsafe { GetWindowPlacement(hwnd, &mut p) }.is_err() || with(|a| a.full = Some(p)).is_none() {
            return;
        }
        unsafe {
            SetWindowLongPtrW(hwnd, GWL_STYLE, (WS_POPUP | WS_VISIBLE).0 as isize);
            let _ = SetWindowPos(hwnd, Some(HWND_TOP), all.left, all.top, all.right - all.left, all.bottom - all.top, SWP_FRAMECHANGED);
            SetTimer(Some(hwnd), STILL, STILL_FOR, None);
        }
    }
    sized(hwnd);
}

/// Its size has changed, or how it's shown: everything goes in its place.
fn sized(hwnd: HWND) {
    let acts = with(|a| {
        a.largest = a.full.is_none() && unsafe { IsZoomed(hwnd) }.as_bool();
        if let Err(e) = a.arrange() {
            say(&format!("note its layout: {e}"));
        }
        a.settle()
    });
    act(hwnd, acts.unwrap_or_default());
}

fn open_menu(hwnd: HWND, which: usize, at: Option<(i32, i32)>) {
    let opened = with(|a| {
        let (items, picks) = a.items(which);
        let (size, places) = unsafe {
            let dc = GetDC(Some(hwnd));
            let l = face::list(dc, &a.fonts, a.s, &items);
            ReleaseDC(Some(hwnd), dc);
            l
        };
        let (mut x, mut y) = at.or_else(|| a.places.under(which).map(|p| a.on_screen(p)))?;
        // On the display: to the left of where it would go off it, and above rather than below.
        let (all, work) = display(POINT { x, y });
        let room = if a.full.is_some() { all } else { work };
        x = x.min(room.right - size.0).max(room.left);
        if y + size.1 > room.bottom {
            y = (y - size.1 - if at.is_none() { face::px(18.0, a.s) } else { 0 }).max(room.top);
        }
        a.menu = Some(Menu { which, items, picks, places, size, at: (x, y), hot: None });
        a.hidden = None;
        Some((a.list, (x, y), size))
    })
    .flatten();
    if let Some((list, at, size)) = opened {
        unsafe {
            let _ = SetWindowPos(list, Some(HWND_TOPMOST), at.0, at.1, size.0, size.1, SWP_NOACTIVATE | SWP_SHOWWINDOW);
            let _ = InvalidateRect(Some(list), None, false);
            let _ = InvalidateRect(Some(hwnd), None, false);
            SetCapture(hwnd);
        }
    }
}

fn shut_menu(hwnd: HWND) {
    if let Some(list) = with(|a| a.menu.take().map(|_| a.list)).flatten() {
        unsafe {
            let _ = ShowWindow(list, SW_HIDE);
            let _ = ReleaseCapture();
            let _ = InvalidateRect(Some(hwnd), None, false);
        }
    }
}

/// Opened: where it was left, or where its card was; in front, or quietly.
fn open(hwnd: HWND, front: bool) {
    let Some((place, card)) = with(|a| (a.place, a.card)) else { return };
    let (mut show, mut size) = (SW_SHOWNOACTIVATE, None);
    unsafe {
        if let Some([x, y, wide, tall, largest, on_top]) = place {
            // There first, for that display's scale, then its size there: twice, as most of it may be on another display than its corner
            // is, and going to one of another scale changes its size to suit.
            let _ = SetWindowPos(hwnd, None, x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
            let mut r = RECT::default();
            for _ in 0..2 {
                let least = face::least(scale(hwnd));
                r = RECT { left: x, top: y, right: x + wide.max(least.0), bottom: y + tall.max(least.1) };
                // Off every display (one that's been taken away), Windows brings it back onto one.
                let p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, showCmd: SW_HIDE.0 as u32, rcNormalPosition: r, ..Default::default() };
                let _ = SetWindowPlacement(hwnd, &p);
            }
            if largest != 0 {
                show = SW_MAXIMIZE;
            } else {
                size = Some((r.right - r.left, r.bottom - r.top));
            }
            if on_top != 0 {
                with(|a| a.on_top = true);
                put_on_top(hwnd, true);
            }
        } else {
            let (x, y) = card.unwrap_or_default();
            let work = display(POINT { x, y }).1;
            let _ = SetWindowPos(hwnd, None, x.max(work.left), y.max(work.top), 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
            let s = scale(hwnd);
            let mut size = face::usual(s);
            // Smaller, on a display it wouldn't go on whole.
            let room = (work.right - work.left, work.bottom - work.top);
            if size.1 > room.1 {
                size = face::whole(0, room.1, false, s);
            }
            if size.0 > room.0 {
                size = face::whole(room.0, 0, true, s);
            }
            let (x, y) = (x.min(work.right - size.0).max(work.left), y.min(work.bottom - size.1).max(work.top));
            let _ = SetWindowPos(hwnd, None, x, y, size.0, size.1, SWP_NOZORDER | SWP_NOACTIVATE);
        }
        with(|a| a.quiet = !front);
        let _ = ShowWindow(hwnd, show);
        with(|a| a.quiet = false);
        // Its size again, if it's only now that it's up that its display's scale has changed that.
        let mut r = RECT::default();
        if let Some((wide, tall)) = size
            && GetWindowRect(hwnd, &mut r).is_ok()
            && (r.right - r.left, r.bottom - r.top) != (wide, tall)
        {
            let _ = SetWindowPos(hwnd, None, 0, 0, wide, tall, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE);
        }
        if front {
            let _ = SetForegroundWindow(hwnd);
        }
    }
    with(|a| a.shown = true);
    unsafe { SetTimer(Some(hwnd), SEEN, SEEN_EVERY, None) };
    sized(hwnd);
    let acts = with(|a| {
        if front && a.says.contains_key("hydraulics") {
            a.start_hopping();
        }
        vec![a.placed()]
    });
    act(hwnd, acts.unwrap_or_default());
}

fn point(lp: LPARAM) -> (i32, i32) {
    (i32::from(lp.0 as u16 as i16), i32::from((lp.0 >> 16) as u16 as i16))
}

/// Whether it's `key` said again as it's held down (bit 30 of its message's `lp`), and one that goes one way and back: that's done once.
fn held_down(key: u16, lp: LPARAM) -> bool {
    lp.0 & (1 << 30) != 0 && [VK_SPACE, VK_F11, VK_RETURN, VK_ESCAPE].iter().any(|k| k.0 == key)
}

/// Draws a window whole, off screen first, with `draw`.
fn painted(hwnd: HWND, draw: impl FnOnce(HDC, (i32, i32))) {
    unsafe {
        let mut ps = PAINTSTRUCT::default();
        let dc = BeginPaint(hwnd, &mut ps);
        let mut r = RECT::default();
        let _ = GetClientRect(hwnd, &mut r);
        let off = CreateCompatibleDC(Some(dc));
        let bitmap = CreateCompatibleBitmap(dc, r.right.max(1), r.bottom.max(1));
        let was = SelectObject(off, bitmap.into());
        draw(off, (r.right, r.bottom));
        let _ = BitBlt(dc, 0, 0, r.right, r.bottom, Some(off), 0, 0, SRCCOPY);
        SelectObject(off, was);
        let _ = (DeleteObject(bitmap.into()), DeleteDC(off));
        let _ = EndPaint(hwnd, &ps);
    }
}

unsafe extern "system" fn list_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => {
            painted(hwnd, |dc, _| {
                with(|a| {
                    if let Some(m) = &a.menu {
                        face::draw_list(&Pen { dc, fonts: &a.fonts, s: a.s }, m.size, &m.items, &m.places, m.hot);
                    }
                });
            });
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        _ => unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
}

/// How the window's pulled by side `edge` (Windows' WMSZ_*) to `r`: to a size that has the picture whole, the sides not pulled staying.
fn pulled(r: &mut RECT, edge: u32, s: f32) {
    let (left, top) = (matches!(edge, WMSZ_LEFT | WMSZ_TOPLEFT | WMSZ_BOTTOMLEFT), matches!(edge, WMSZ_TOP | WMSZ_TOPLEFT | WMSZ_TOPRIGHT));
    let (wide, tall) = face::whole(r.right - r.left, r.bottom - r.top, !matches!(edge, WMSZ_TOP | WMSZ_BOTTOM), s);
    if left { r.left = r.right - wide } else { r.right = r.left + wide }
    if top { r.top = r.bottom - tall } else { r.bottom = r.top + tall }
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let default = || unsafe { DefWindowProcW(hwnd, msg, wp, lp) };
    match msg {
        WM_SAID => {
            while let Some(line) = with(|a| a.said.try_recv().ok()).flatten() {
                match line.as_str() {
                    "open front" => open(hwnd, true),
                    "open quiet" => open(hwnd, false),
                    "front" => unsafe {
                        if IsIconic(hwnd).as_bool() {
                            let _ = ShowWindow(hwnd, SW_RESTORE);
                        }
                        let _ = SetForegroundWindow(hwnd);
                    },
                    "close" => {
                        let acts = with(|a| vec![a.placed()]).unwrap_or_default();
                        act(hwnd, acts);
                        let _ = unsafe { DestroyWindow(hwnd) };
                        return LRESULT(0);
                    }
                    line => act(hwnd, with(|a| a.heard(line)).unwrap_or_default()),
                }
            }
            LRESULT(0)
        }
        WM_PAINT => {
            painted(hwnd, |dc, size| {
                with(|a| a.paint(dc, size));
            });
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        // All of the window's drawn here: none of it is Windows' frame. The largest it can be, it's what the taskbar leaves of its
        // display (a row short of all of it, where that's everything, so that a taskbar that hides itself can still come up).
        WM_NCCALCSIZE => {
            if wp.0 != 0 && unsafe { IsZoomed(hwnd) }.as_bool() && with(|a| a.full.is_none()).unwrap_or(true) {
                let r = unsafe { &mut *(lp.0 as *mut RECT) };
                let (all, work) = display(POINT { x: (r.left + r.right) / 2, y: (r.top + r.bottom) / 2 });
                *r = work;
                if work == all {
                    r.bottom -= 1;
                }
            }
            LRESULT(0)
        }
        // Drawn by nobody but this, in use or not.
        WM_NCACTIVATE => unsafe { DefWindowProcW(hwnd, msg, wp, LPARAM(-1)) },
        WM_ACTIVATE => {
            let active = (wp.0 & 0xFFFF) as u32 != WA_INACTIVE;
            if !active {
                shut_menu(hwnd);
            }
            with(|a| a.active = active);
            act(hwnd, vec![Act::Repaint]);
            look(hwnd);
            LRESULT(0)
        }
        WM_NCHITTEST => {
            let at = point(lp);
            let mut r = RECT::default();
            let _ = unsafe { GetWindowRect(hwnd, &mut r) };
            let whole = unsafe { IsZoomed(hwnd) }.as_bool();
            let found = with(|a| {
                if a.full.is_some() || a.menu.is_some() {
                    return HTCLIENT;
                }
                let (edge, corner) = (face::px(4.0, a.s), face::px(12.0, a.s));
                let near = |d: i32| (at.0 < r.left + d, at.0 >= r.right - d, at.1 < r.top + d, at.1 >= r.bottom - d);
                let (l, rt, t, b) = near(edge);
                if !whole && (l || rt || t || b) {
                    let (cl, cr, ct, cb) = near(corner);
                    return match () {
                        _ if ct && cl => HTTOPLEFT,
                        _ if ct && cr => HTTOPRIGHT,
                        _ if cb && cl => HTBOTTOMLEFT,
                        _ if cb && cr => HTBOTTOMRIGHT,
                        _ if t => HTTOP,
                        _ if b => HTBOTTOM,
                        _ if l => HTLEFT,
                        _ => HTRIGHT,
                    };
                }
                let mut p = POINT::default();
                let _ = unsafe { ClientToScreen(hwnd, &mut p) };
                let at = (at.0 - p.x, at.1 - p.y);
                match a.places.at(at) {
                    None if a.places.icon.has(at) => HTSYSMENU,
                    None if a.places.bar.has(at) => HTCAPTION,
                    _ => HTCLIENT,
                }
            });
            LRESULT(found.unwrap_or(HTCLIENT) as isize)
        }
        WM_GETMINMAXINFO => {
            let least = face::least(scale(hwnd));
            let info = unsafe { &mut *(lp.0 as *mut MINMAXINFO) };
            info.ptMinTrackSize = POINT { x: least.0, y: least.1 };
            LRESULT(0)
        }
        WM_SIZING => {
            pulled(unsafe { &mut *(lp.0 as *mut RECT) }, wp.0 as u32, scale(hwnd));
            LRESULT(1)
        }
        // Back by itself, it doesn't take the keyboard, which Windows gives a window that's shown as large as it can be.
        WM_WINDOWPOSCHANGING if with(|a| a.quiet) == Some(true) => {
            unsafe { (*(lp.0 as *mut WINDOWPOS)).flags |= SWP_NOACTIVATE };
            default()
        }
        // (Sized by anybody, it's done hopping: that would have it back where it was.)
        WM_SIZE => {
            with(|a| a.hop = None);
            sized(hwnd);
            LRESULT(0)
        }
        WM_DISPLAYCHANGE => {
            fill(hwnd);
            LRESULT(0)
        }
        WM_DPICHANGED => {
            let s = (wp.0 & 0xFFFF) as f32 / 96.0;
            with(|a| (a.s, a.fonts) = (s, Fonts::new(s)));
            let r = unsafe { *(lp.0 as *const RECT) };
            // In full screen it's all of its display, whatever its size would be at the new scale.
            let full = with(|a| a.full.is_some()) == Some(true);
            let r = if full { display(POINT { x: (r.left + r.right) / 2, y: (r.top + r.bottom) / 2 }).0 } else { r };
            let _ = unsafe { SetWindowPos(hwnd, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE) };
            icons(hwnd, icon);
            sized(hwnd);
            LRESULT(0)
        }
        // Taken by hand, it stops hopping where it is; and let go of, that's where it's kept.
        WM_ENTERSIZEMOVE => {
            with(|a| (a.hop, a.moving) = (None, true));
            default()
        }
        WM_EXITSIZEMOVE => {
            with(|a| a.moving = false);
            act(hwnd, with(|a| vec![a.placed()]).unwrap_or_default());
            default()
        }
        WM_TIMER if wp.0 == SEEN => {
            fill(hwnd);
            look(hwnd);
            act(hwnd, with(App::placed_since).unwrap_or_default());
            LRESULT(0)
        }
        WM_TIMER if wp.0 == HOP => {
            let step = with(|a| {
                let (since, at) = a.hop?;
                let t = since.elapsed().as_secs_f32() / HOPS;
                if t >= 1.0 {
                    a.hop = None;
                }
                Some((at.0, at.1 + (hopped(t.min(1.0)) * a.s).round() as i32, t >= 1.0))
            })
            .flatten();
            if let Some((x, y, _)) = step {
                let _ = unsafe { SetWindowPos(hwnd, None, x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE) };
            }
            if step.is_none_or(|s| s.2) {
                let _ = unsafe { KillTimer(Some(hwnd), HOP) };
            }
            LRESULT(0)
        }
        // The pointer's been still over a full screen: it goes, till it moves.
        WM_TIMER if wp.0 == STILL => {
            let mut at = POINT::default();
            let _ = unsafe { GetCursorPos(&mut at) };
            let over = unsafe { WindowFromPoint(at) } == hwnd;
            if with(|a| {
                let go = over && a.full.is_some() && a.menu.is_none();
                a.hidden = go.then_some((at.x, at.y));
                go
            }) == Some(true)
            {
                unsafe { SetCursor(None) };
            }
            LRESULT(0)
        }
        WM_SETCURSOR if with(|a| a.hidden.is_some()).unwrap_or(false) => {
            unsafe { SetCursor(None) };
            LRESULT(1)
        }
        WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_LBUTTONDBLCLK => {
            let at = point(lp);
            // Twice on the picture: over the whole display, and back. (Twice on the title bar is Windows' own.)
            if msg == WM_LBUTTONDBLCLK && with(|a| a.menu.is_none() && (a.full.is_some() || a.places.at(at) == Some(Part::Picture))) == Some(true) {
                with(|a| a.drag = None);
                act(hwnd, vec![Act::Full]);
                return LRESULT(0);
            }
            let acts = with(|a| a.down(at, msg == WM_RBUTTONDOWN)).unwrap_or_default();
            if with(|a| a.pushed.is_some() || a.drag.is_some()) == Some(true) {
                unsafe { SetCapture(hwnd) };
            }
            act(hwnd, acts);
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let at = point(lp);
            let acts = with(|a| {
                let on = a.on_screen(at);
                // Moved at all, it's back; a move to where it was already is Windows' own.
                if a.full.is_some() && a.hidden != Some(on) {
                    a.hidden = None;
                    unsafe { SetTimer(Some(hwnd), STILL, STILL_FOR, None) };
                }
                a.moved(at)
            });
            let mut leave = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
            let _ = unsafe { TrackMouseEvent(&mut leave) };
            act(hwnd, acts.unwrap_or_default());
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            if with(|a| std::mem::take(&mut a.hinting)) == Some(true) {
                act(hwnd, vec![Act::Repaint]);
            }
            LRESULT(0)
        }
        WM_LBUTTONUP | WM_RBUTTONUP => {
            let acts = with(|a| a.up(point(lp), msg == WM_RBUTTONUP)).unwrap_or_default();
            if with(|a| a.menu.is_none()) == Some(true) {
                let _ = unsafe { ReleaseCapture() };
            }
            act(hwnd, acts);
            LRESULT(0)
        }
        // Taken from it (another window came up): whatever was held is let go of, and nothing's pressed.
        WM_CAPTURECHANGED => {
            if HWND(lp.0 as *mut _) != hwnd {
                with(|a| (a.pushed, a.drag) = (None, None));
                shut_menu(hwnd);
                act(hwnd, vec![Act::Repaint]);
            }
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            let by = i32::from((wp.0 >> 16) as u16 as i16);
            if with(|a| a.turns && a.playing() && a.menu.is_none()) == Some(true) {
                say(&format!("look 0 0 {by} 0 0"));
            }
            LRESULT(0)
        }
        WM_KEYDOWN => {
            if !held_down(wp.0 as u16, lp) {
                act(hwnd, with(|a| a.key(wp.0 as u16)).unwrap_or_default());
            }
            LRESULT(0)
        }
        // (On to Windows after: with nothing heard of between, it takes Alt's going down and up for a press of it alone, which goes to
        // the window's menu, and the next key with it.)
        WM_SYSKEYDOWN if wp.0 as u16 == VK_RETURN.0 => {
            if !held_down(VK_RETURN.0, lp) {
                act(hwnd, vec![Act::Full]);
            }
            default()
        }
        // (Alt+Enter's own beep.)
        WM_SYSCHAR if wp.0 as u16 == VK_RETURN.0 => LRESULT(0),
        WM_CLOSE => {
            close(hwnd);
            LRESULT(0)
        }
        // You're signing out, or the PC's shutting down: not closed, so it's back when you are.
        WM_ENDSESSION if wp.0 != 0 => {
            let acts = with(|a| vec![a.placed(), Act::Say("ending".into())]).unwrap_or_default();
            act(hwnd, acts);
            LRESULT(0)
        }
        WM_DESTROY => {
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        _ => default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pulled_by_a_side_the_others_stay_where_they_are() {
        let was = RECT { left: 100, top: 100, right: 100 + 656, bottom: 100 + 624 };
        for (edge, dx, dy) in [(WMSZ_LEFT, -200, 0), (WMSZ_RIGHT, 200, 0), (WMSZ_TOP, 0, -120), (WMSZ_BOTTOM, 0, 120), (WMSZ_TOPLEFT, -200, 10), (WMSZ_TOPRIGHT, 200, 10), (WMSZ_BOTTOMLEFT, -200, 10), (WMSZ_BOTTOMRIGHT, 200, 10)] {
            let mut r = was;
            if matches!(edge, WMSZ_LEFT | WMSZ_TOPLEFT | WMSZ_BOTTOMLEFT) { r.left += dx } else { r.right += dx }
            if matches!(edge, WMSZ_TOP | WMSZ_TOPLEFT | WMSZ_TOPRIGHT) { r.top += dy } else { r.bottom += dy }
            pulled(&mut r, edge, 1.0);
            let (w, h) = (r.right - r.left, r.bottom - r.top);
            assert!(((w - 16) * 3 - (h - 144) * 4).abs() <= 4, "{edge}: {w}x{h} isn't the picture whole");
            let (left, top) = (matches!(edge, WMSZ_LEFT | WMSZ_TOPLEFT | WMSZ_BOTTOMLEFT), matches!(edge, WMSZ_TOP | WMSZ_TOPLEFT | WMSZ_TOPRIGHT));
            assert_eq!(if left { r.right } else { r.left }, if left { was.right } else { was.left }, "{edge}");
            assert_eq!(if top { r.bottom } else { r.top }, if top { was.bottom } else { was.top }, "{edge}");
        }
    }

    #[test]
    fn a_hop_ends_where_it_began() {
        assert_eq!((hopped(0.0), hopped(1.0)), (0.0, 0.0));
        let all: Vec<f32> = (0..=90).map(|i| hopped(i as f32 / 90.0)).collect();
        assert!(all.iter().any(|y| *y < -20.0) && all.iter().any(|y| *y > 5.0));
        assert!(all.windows(2).all(|p| (p[0] - p[1]).abs() < 8.0), "no jump in it");
    }

    #[test]
    fn a_place_on_the_screen_goes_into_a_message_and_out_again() {
        for at in [(0, 0), (1919, 1079), (-1900, -40), (5000, 12)] {
            assert_eq!(point(LPARAM(packed(POINT { x: at.0, y: at.1 }))), at);
        }
    }

    fn rect(left: i32, top: i32, right: i32, bottom: i32) -> RECT {
        RECT { left, top, right, bottom }
    }

    #[test]
    fn a_window_is_seen_only_where_a_display_is_and_nothing_is_over_it() {
        let here = [rect(0, 0, 1920, 1032), rect(1920, 0, 4480, 1392)];
        let none = std::iter::empty;
        // In the open, and with something over some of it.
        let r = rect(100, 100, 756, 724);
        assert!(!unseen(&r, &here, none()));
        assert!(!unseen(&r, &here, [rect(0, 0, 700, 1032)].into_iter()));
        // All of it covered: by one, or by two with half each.
        assert!(unseen(&r, &here, [rect(0, 0, 1920, 1032)].into_iter()));
        assert!(unseen(&r, &here, [rect(0, 0, 400, 1032), rect(400, 0, 1920, 1032)].into_iter()));
        // Half off the display, or down behind the taskbar, with all that's on it covered: nobody sees what's off it.
        assert!(unseen(&rect(-300, 100, 356, 724), &here, [rect(0, 0, 1920, 1032)].into_iter()));
        assert!(unseen(&rect(100, 700, 756, 1324), &here, [rect(0, 0, 1920, 1032)].into_iter()));
        // Across two displays, it's covered on one alone.
        assert!(!unseen(&rect(1600, 100, 2256, 724), &here, [rect(0, 0, 1920, 1032)].into_iter()));
        // The largest it can be, under another that is; and off every display, with nothing over it.
        assert!(unseen(&here[1], &here, [here[1]].into_iter()));
        assert!(unseen(&rect(-900, 100, -244, 724), &here, none()));
    }

    #[test]
    fn a_snapped_window_s_place_is_where_it_was_snapped_to_and_said_once() {
        // The taskbar's along the top, and Windows counts places from under it.
        let display = (rect(0, 0, 1920, 1080), rect(0, 48, 1920, 1080));
        let before = WINDOWPLACEMENT { showCmd: SW_SHOWNORMAL.0 as u32, rcNormalPosition: rect(100, 100, 756, 724), ..Default::default() };
        let mut said = String::new();
        let loose = place_of(&before, Some(rect(100, 148, 756, 772)), display, false);
        assert_eq!(loose, "placed 100 100 656 624 0 0");
        assert_eq!(place_news(&mut said, loose.clone(), false), Some(loose.clone()));
        assert_eq!(place_news(&mut said, loose, false), None, "it's where it was");
        // Snapped to a side, Windows' own place for it is still where it was before.
        let snapped = place_of(&before, Some(rect(0, 48, 960, 1080)), display, false);
        assert_eq!(snapped, "placed 0 0 960 1032 0 0");
        assert_eq!(place_news(&mut said, snapped.clone(), true), None, "not on its way there");
        assert_eq!(place_news(&mut said, snapped.clone(), false), Some(snapped));
        // The largest it can be, put away from that, or in full screen (which stands nowhere of its own): what it goes back to.
        let largest = WINDOWPLACEMENT { showCmd: SW_SHOWMAXIMIZED.0 as u32, ..before };
        assert_eq!(place_of(&largest, Some(display.1), display, true), "placed 100 100 656 624 1 1");
        let away = WINDOWPLACEMENT { showCmd: SW_SHOWMINIMIZED.0 as u32, flags: WPF_RESTORETOMAXIMIZED, ..before };
        assert_eq!(place_of(&away, Some(rect(-32000, -32000, -31840, -31972)), display, false), "placed 100 100 656 624 1 0");
        assert_eq!(place_of(&before, None, display, false), "placed 100 100 656 624 0 0");
    }

    #[test]
    fn a_key_held_down_goes_through_the_channels_and_does_nothing_there_and_back() {
        let (first, again) = (LPARAM(1), LPARAM(1 | (1 << 30)));
        for key in [VK_SPACE, VK_F11, VK_RETURN, VK_ESCAPE] {
            assert!(!held_down(key.0, first) && held_down(key.0, again));
        }
        for key in [VK_PRIOR, VK_NEXT, VK_UP, VK_DOWN] {
            assert!(!held_down(key.0, again));
        }
    }
}
