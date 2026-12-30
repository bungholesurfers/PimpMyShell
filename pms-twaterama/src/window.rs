//! Twaterama for real (`--live`), as the daemon starts it (its twatch/rama.rs, which has what it's told and what it says): a
//! window over every display, with nothing of its own in it (no redirection surface: where the scene has nothing, the desktop
//! shows through), the scene hung on it, and the keys and the mouse.
//!
//! - Left and Right, the wheel, or a click on another TV: the focus goes to the next. In the grid and the mosaic, Up and Down too.
//! - Tab, and Shift+Tab: the next way of seeing them (the row, the grid, the mosaic, floating), and the one before.
//! - Enter, Space, or a click on the focused TV: it fills the display, and back.
//! - Esc: out of full screen, and then out of Twaterama.
//! - A right click on a TV says what's on it: a TV set's own remote comes up there, and a TwaTV has a card (about.rs). Where there's no TV it
//!   puts the card away, or comes out of full screen, and never out of Twaterama: the gaps between them are easy to hit.
//! - M, or another window coming to the front (Alt+Tab, Start): it's put away. The TVs fly home as when it's left, and the window's
//!   minimized, but everything in it goes on, and it comes back as it was: by its button on the taskbar or Alt+Tab, as any window does,
//!   or by whatever opens it.
//! - The mouse moved: the bar comes up (bar.rs), with the ways of seeing them, the favorites switch, putting it away and leaving, to
//!   click; a click on it never reaches the TVs behind it. It goes again once the mouse has been still a while, unless it's on it.
//!
//! Besides what rama.rs lists, it's told `favorites <0|1>`, whether the favorites switch is on (before `open`, and again whenever
//! that changes), and the `text` for the logotype (`logo`), the switch (`favorites`), putting it away (`minimize`) and leaving
//! (`leave`); and a `tv` may have no
//! place (`tv <id> 0 0 0 0 <name>`): a TV with no set on the taskbar, a favorite that's live, which comes out of the void and goes
//! back into it. It may be told `open` before any `tv`, and opens on the void alone. It says `favorites <0|1>` as the switch is
//! clicked. With the switch on, it stays open when the last TV's gone, for more to come.
//!
//! With `--film-to <out.mp4>` (the daemon's `PMS_TWATERAMA_FILM`), it's never shown: it goes along the TVs and out by itself, as
//! somebody might, by `SCRIPT`, the mouse's part by moving only its own idea of where the pointer is, and films that off screen
//! (film.rs's `Camera`), for seeing it on real streams without taking the screen. With `--stand-ins` too, each TV shows a film's
//! stand-in for a stream (ink.rs), for filming it on lines typed in rather than the daemon's. With `--hold <seconds>` (the daemon's
//! `PMS_TWATERAMA_HOLD`), it keeps to the view it opened as for that long, then leaves, instead: for watching how the streams
//! keep up. With `--away <from> <seconds>` too (`PMS_TWATERAMA_AWAY`), it's put away that far into it, and back that long after.

use std::cell::RefCell;
use std::io::BufRead;
use std::sync::mpsc::{Receiver, channel};

use windows::System::{DispatcherQueue, DispatcherQueueTimer};
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::{CompositionDrawingSurface, Compositor, ICompositionSurface, Visual};
use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Dwm::{DWMWA_TRANSITIONS_FORCEDISABLED, DwmSetWindowAttribute};
use windows::Win32::Graphics::Gdi::{EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromPoint};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::WinRT::Composition::{ICompositorDesktopInterop, ICompositorInterop};
use windows::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, SetFocus, VK_DOWN, VK_ESCAPE, VK_LEFT, VK_RETURN, VK_RIGHT, VK_SHIFT, VK_SPACE, VK_TAB, VK_UP};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetCursorPos, GetForegroundWindow, GetMessageW, GetSystemMetrics, IDC_ARROW, IsIconic, LoadCursorW, MA_NOACTIVATEANDEAT, MSG, PostMessageW, PostQuitMessage, RegisterClassW, SC_MINIMIZE, SIZE_MINIMIZED, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN,
    SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SW_MINIMIZE, SW_RESTORE, SW_SHOW, SW_SHOWMINNOACTIVE, SWP_NOACTIVATE, SWP_NOZORDER, SetForegroundWindow, SetWindowPos, ShowWindow, TranslateMessage, WA_INACTIVE, WM_ACTIVATE, WM_APP, WM_CLOSE, WM_DESTROY, WM_DISPLAYCHANGE, WM_KEYDOWN,
    WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_RBUTTONUP, WM_SIZE, WM_SYSCOMMAND, WNDCLASSW, WS_EX_APPWINDOW, WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOPMOST, WS_MINIMIZEBOX, WS_POPUP, WS_SYSMENU,
};
use windows_core::{BOOL, Interface, w};

use crate::about::About;
use crate::bar::{Bar, Beside, Control};
use crate::button::{icons, its_own, twaterama};
use crate::layout::{self, Rect, View};
use crate::stage::{Part, Picture, Stage};
use crate::{R, w};

/// A line from the daemon is waiting.
const WM_SAID: u32 = WM_APP + 1;
/// It's left: the window goes, and the process with it.
const WM_GONE: u32 = WM_APP + 2;
/// Filming: time for the next of the script.
const WM_CUE: u32 = WM_APP + 3;
/// The mouse has been still long enough for the bar to go.
const WM_REST: u32 = WM_APP + 4;
/// It's put away: the TVs are home. Which time that was goes with it (`App::times`).
const WM_AWAY: u32 = WM_APP + 5;

/// The key that puts it away.
const VK_M: u16 = 0x4D;

/// How long the mouse is still before the bar goes, in ms.
const REST: i64 = 3_000;

/// Where the pointer's put, filming: on something of the bar's, or off it, over the TVs.
#[derive(Clone, Copy)]
enum Spot {
    On(Control),
    Away,
    /// The middle of the TV with the focus.
    Focus,
}

/// What's done, filming.
#[derive(Clone, Copy)]
enum Cue {
    Key(u16),
    /// The pointer to there, as if the mouse had moved it.
    Point(Spot),
    /// A click on something of the bar's, the pointer to it first.
    Click(Control),
    /// A right click there.
    Right(Spot),
}

/// What's done when, filming, in seconds from its opening: the logotype and the mosaic's glow left alone (the glow's ten seconds,
/// if it opens as a mosaic); meanwhile the bar's brought up, the favorites switch turned off and on again, and the bar left to go.
/// Then by the bar to the grid and to floating, along, back to the mosaic and along it, a right click on one of its TVs for its
/// card, full screen and back, and out by the bar.
const SCRIPT: [(f64, Cue); 20] = [
    (3.6, Cue::Point(Spot::Away)),
    (4.4, Cue::Point(Spot::On(Control::Favorites))),
    (5.2, Cue::Click(Control::Favorites)),
    (6.8, Cue::Click(Control::Favorites)),
    (7.6, Cue::Point(Spot::On(Control::View(View::Row)))),
    (8.2, Cue::Point(Spot::Away)),
    (11.8, Cue::Point(Spot::On(Control::View(View::Grid)))),
    (12.6, Cue::Click(Control::View(View::Grid))),
    (14.8, Cue::Point(Spot::On(Control::View(View::Float)))),
    (15.4, Cue::Click(Control::View(View::Float))),
    (16.8, Cue::Key(VK_RIGHT.0)),
    (18.0, Cue::Point(Spot::On(Control::View(View::Mosaic)))),
    (18.6, Cue::Click(Control::View(View::Mosaic))),
    (20.4, Cue::Key(VK_RIGHT.0)),
    (21.4, Cue::Point(Spot::Away)),
    (21.8, Cue::Right(Spot::Focus)),
    (25.0, Cue::Key(VK_RETURN.0)),
    (27.2, Cue::Key(VK_RETURN.0)),
    (29.2, Cue::Point(Spot::On(Control::Leave))),
    (30.0, Cue::Click(Control::Leave)),
];

/// Filming: the camera, once it's open, when it opened, the next of `SCRIPT`, and what times it; or how long it holds, and
/// whether it's left, if it's holding rather than going by the script.
struct Film {
    out: String,
    camera: Option<crate::film::Camera>,
    began: std::time::Instant,
    next: usize,
    timer: Option<windows::System::DispatcherQueueTimer>,
    hold: Option<(f64, bool)>,
    /// Holding, when it's put away and when it's back, and how far it's got with that.
    away: Option<(f64, f64, usize)>,
}

/// What's to be done to the window itself once nothing of the app's in hand: each has Windows send it messages before it's done.
#[derive(Clone, Copy)]
enum Act {
    /// Up, in front, with the keys.
    Show,
    /// Minimized.
    Minimize,
    /// Back from that, in front, with the keys.
    Restore,
    /// Over every display, as they are now.
    Fit((i32, i32), (i32, i32)),
}

/// Put away: how it was seen, to come back to, and whether the TVs have got home.
#[derive(Clone, Copy)]
struct Away {
    view: View,
    landed: bool,
}

/// What the window has.
struct App {
    stage: Stage,
    /// Where the window's corner is on the screen: the scene counts from there.
    corner: (i32, i32),
    said: Receiver<String>,
    /// The TVs' numbers as the daemon has them, in the scene's order.
    ids: Vec<u32>,
    opened: bool,
    leaving: bool,
    /// Put away, if it is; and how many times it's been put away or brought back, for telling which of them a message is about.
    away: Option<Away>,
    times: usize,
    acts: Vec<Act>,
    /// The view full screen goes back to.
    before: View,
    /// What the scene's hung on (none, filming), and how big it is: every display.
    target: Option<DesktopWindowTarget>,
    whole: Rect,
    film: Option<Film>,
    hwnd: isize,
    /// The TVs' sizes as last said to the daemon.
    sizes: String,
    /// What it says, as the daemon has it in the user's language: the note that Tab switches views (`hint`), each view's name, the
    /// logotype's word (`logo`), the favorites switch's (`favorites`) and leaving's (`leave`).
    texts: std::collections::HashMap<String, String>,
    /// Whether the favorites switch is on: live favorites shown too, those with no set on the taskbar.
    favorites: bool,
    /// The bar for the mouse, once it's open.
    bar: Option<Bar>,
    /// Where the pointer was last, in the window's pixels: a move to where it was already is Windows' own (as a window comes up
    /// under it), not the mouse's.
    pointer: Option<(f32, f32)>,
    /// What's said of a TwaTV that's been right-clicked, while it's up.
    about: Option<About>,
    /// What puts the bar away once the mouse has been still a while.
    rest: Option<DispatcherQueueTimer>,
    /// Whether the display the TVs are on is known: the first with a set on the taskbar says which.
    placed: bool,
    /// Filming on stand-ins (`--stand-ins`): each TV's stand-in picture, its name and its hue, drawn again as the film goes.
    stand_ins: Option<Vec<(CompositionDrawingSurface, String, f32)>>,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

pub fn say(line: &str) {
    use std::io::Write;
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{line}");
    let _ = out.flush();
}

pub fn run(film: Option<String>, stand_ins: bool, hold: Option<f64>, away: Option<(f64, f64)>) -> R<()> {
    let _ = unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    let _queue = crate::queue()?;
    let c = Compositor::new().map_err(w)?;
    let (corner, size) = every_display();
    let instance = unsafe { GetModuleHandleW(None) }.map_err(w)?;
    // Its class's name is how the daemon tells it from a full-screen window that hides the TVs (pms's games.rs `SHELL`).
    let class = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: instance.into(), lpszClassName: w!("PimpMyShellTwaterama"), hCursor: unsafe { LoadCursorW(None, IDC_ARROW) }.map_err(w)?, ..Default::default() };
    unsafe { RegisterClassW(&class) };
    // With a button on the taskbar, and in Alt+Tab, for coming back to it once it's put away.
    let hwnd = unsafe { CreateWindowExW(WS_EX_TOPMOST | WS_EX_APPWINDOW | WS_EX_NOREDIRECTIONBITMAP, w!("PimpMyShellTwaterama"), w!("Twaterama"), WS_POPUP | WS_SYSMENU | WS_MINIMIZEBOX, corner.0, corner.1, size.0, size.1, None, None, Some(instance.into()), None) }.map_err(w)?;
    icons(hwnd, twaterama);
    if let Err(e) = its_own(hwnd, "PimpMyShell.Twaterama") {
        say(&format!("note its button on the taskbar: {e}"));
    }
    // Its TVs fly out and home by themselves: Windows' own way of minimizing and restoring a window would only be over that.
    let plain = BOOL(1);
    let _ = unsafe { DwmSetWindowAttribute(hwnd, DWMWA_TRANSITIONS_FORCEDISABLED, (&raw const plain).cast(), size_of_val(&plain) as u32) };
    // Filming too: the window's never shown then, but what it would show is made just the same.
    let target = Some(unsafe { c.cast::<ICompositorDesktopInterop>().map_err(w)?.CreateDesktopWindowTarget(hwnd, true) }.map_err(w)?);

    // The daemon's lines, read on a thread of their own and handed to the window's.
    let (tx, said) = channel();
    let wake = hwnd.0 as isize;
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            if tx.send(line).is_err() {
                break;
            }
            let _ = unsafe { PostMessageW(Some(HWND(wake as *mut _)), WM_SAID, WPARAM(0), LPARAM(0)) };
        }
        // The daemon's gone: so does this, as if Esc.
        let _ = tx.send("close".into());
        let _ = unsafe { PostMessageW(Some(HWND(wake as *mut _)), WM_SAID, WPARAM(0), LPARAM(0)) };
    });

    // The TVs are on the taskbar's display: which that is, once the first TV says where it is. Until then, the main one.
    let whole = Rect { x: 0.0, y: 0.0, w: size.0 as f32, h: size.1 as f32 };
    let main = display(corner, None);
    let stage = Stage::new(&c, whole, main, &others(corner, main))?;
    if let Some(t) = &target {
        t.SetRoot(&stage.root.cast::<Visual>().map_err(w)?).map_err(w)?;
    }
    let stand_ins = (film.is_some() && stand_ins).then(Vec::new);
    let film = film.map(|out| Film { out, camera: None, began: std::time::Instant::now(), next: 0, timer: None, hold: hold.map(|h| (h, false)), away: away.map(|(from, long)| (from, from + long, 0)) });
    APP.with_borrow_mut(|a| {
        *a = Some(App {
            stage,
            corner,
            said,
            ids: Vec::new(),
            opened: false,
            leaving: false,
            away: None,
            times: 0,
            acts: Vec::new(),
            before: View::Row,
            target,
            whole,
            film,
            hwnd: hwnd.0 as isize,
            sizes: String::new(),
            texts: std::collections::HashMap::new(),
            favorites: false,
            bar: None,
            about: None,
            pointer: None,
            rest: None,
            placed: false,
            stand_ins,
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

/// The corner of all the displays together, and how big that is.
fn every_display() -> ((i32, i32), (i32, i32)) {
    unsafe { ((GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN)), (GetSystemMetrics(SM_CXVIRTUALSCREEN), GetSystemMetrics(SM_CYVIRTUALSCREEN))) }
}

/// The display that has screen point `at` on it (the main one, with none), in the window's pixels.
fn display(corner: (i32, i32), at: Option<(i32, i32)>) -> Rect {
    let (x, y) = at.unwrap_or((0, 0));
    let monitor = unsafe { MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTOPRIMARY) };
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    let _ = unsafe { GetMonitorInfoW(monitor, &mut info) };
    let r = info.rcMonitor;
    Rect { x: (r.left - corner.0) as f32, y: (r.top - corner.1) as f32, w: (r.right - r.left) as f32, h: (r.bottom - r.top) as f32 }
}

/// Every display but `main`, in the window's pixels.
fn others(corner: (i32, i32), main: Rect) -> Vec<Rect> {
    unsafe extern "system" fn each(_: HMONITOR, _: HDC, r: *mut RECT, all: LPARAM) -> BOOL {
        let (r, all) = unsafe { (&*r, &mut *(all.0 as *mut Vec<RECT>)) };
        all.push(*r);
        BOOL(1)
    }
    let mut all: Vec<RECT> = Vec::new();
    let _ = unsafe { EnumDisplayMonitors(None, None, Some(each), LPARAM(&raw mut all as isize)) };
    all.into_iter().map(|r| Rect { x: (r.left - corner.0) as f32, y: (r.top - corner.1) as f32, w: (r.right - r.left) as f32, h: (r.bottom - r.top) as f32 }).filter(|r| *r != main).collect()
}

/// A surface from its handle, this process's, which is closed: the surface keeps what it needs of it, and a handle that couldn't be
/// made one is of no use.
pub fn surface(c: &Compositor, handle: usize) -> R<ICompositionSurface> {
    let made = c.cast::<ICompositorInterop>().map_err(w).and_then(|interop| unsafe { interop.CreateCompositionSurfaceForHandle(HANDLE(handle as *mut _)) }.map_err(w));
    let _ = unsafe { CloseHandle(HANDLE(handle as *mut _)) };
    made
}

impl App {
    /// What the daemon's said since last time.
    fn heard(&mut self) -> R<()> {
        while let Ok(line) = self.said.try_recv() {
            let (word, rest) = line.split_once(' ').unwrap_or((&line, ""));
            // Numbers first, and for a TV its name after them, which may have spaces in it.
            let mut words = rest.split(' ');
            let mut n = || words.next().and_then(|w| w.parse::<i64>().ok());
            match word {
                "tv" => {
                    let id = n().ok_or("tv: no number")? as u32;
                    let (x, y, wide, tall) = (n().unwrap_or(0), n().unwrap_or(0), n().unwrap_or(80), n().unwrap_or(45));
                    let name = rest.splitn(6, ' ').nth(5).unwrap_or("").to_string();
                    // No width or height: it has no set on the taskbar, and comes out of the void.
                    let placed = wide > 0 && tall > 0;
                    if placed && !self.placed && !self.opened {
                        // The first with a set is on the taskbar's display: that's where they all go, and the scene's made for it,
                        // with any there are already.
                        self.placed = true;
                        let d = display(self.corner, Some(((x + wide / 2) as i32, (y + tall / 2) as i32)));
                        if d != self.stage.display {
                            self.stage = self.stage.moved(self.whole, d, &others(self.corner, d))?;
                            if let Some(t) = &self.target {
                                t.SetRoot(&self.stage.root.cast::<Visual>().map_err(w)?).map_err(w)?;
                            }
                        }
                    }
                    let from = if placed { Rect { x: (x - i64::from(self.corner.0)) as f32, y: (y - i64::from(self.corner.1)) as f32, w: wide as f32, h: tall as f32 } } else { Rect::default() };
                    let picture = self.stand_in(id, &name)?;
                    self.stage.add(id, &name, "", from, picture)?;
                    let first = self.ids.is_empty();
                    self.ids.push(id);
                    // One that's come on while it's up joins the rest; the first into an empty void has the focus, and its sound.
                    // (Put away, it's there with the rest when it's back.)
                    if self.opened && !self.leaving && self.away.is_some() {
                        if first {
                            say(&format!("focus {id}"));
                        }
                    } else if self.opened && !self.leaving {
                        // The focus is said whatever became of the rest, as it's what the sound goes by.
                        let joined = self.stage.join(self.ids.len() - 1);
                        if first {
                            say(&format!("focus {id}"));
                        }
                        joined?;
                    }
                }
                "gone" => {
                    let id = n().ok_or("gone: no number")? as u32;
                    let Some(i) = self.ids.iter().position(|&x| x == id) else { continue };
                    if self.about.as_ref().is_some_and(|a| a.id == id) {
                        let _ = self.nothing_about();
                    }
                    let had = self.ids.get(self.stage.focus).copied();
                    self.ids.remove(i);
                    let removed = self.stage.remove(i, !self.opened || self.leaving || self.away.is_some());
                    // The TV that has the focus now, if it's another, said; but not as it leaves, when the daemon's put each set's
                    // sound back as it was. None left: it's left too, unless favorites are shown, when it waits in the void for
                    // those that come on.
                    if self.ids.is_empty() {
                        if !self.favorites {
                            self.leave()?;
                        }
                    } else if let Some(now) = self.ids.get(self.stage.focus).copied()
                        && Some(now) != had
                        && !self.leaving
                    {
                        say(&format!("focus {now}"));
                    }
                    removed?;
                }
                "place" => {
                    let id = n().ok_or("place: no number")? as u32;
                    if let (Some(x), Some(y), Some(wide), Some(tall)) = (n(), n(), n(), n())
                        && wide > 0
                        && tall > 0
                    {
                        self.stage.placed(id, Rect { x: (x - i64::from(self.corner.0)) as f32, y: (y - i64::from(self.corner.1)) as f32, w: wide as f32, h: tall as f32 });
                    }
                }
                "minimize" => self.put_away()?,
                "restore" => self.called_back(n().map(|id| id as u32)),
                "title" | "name" => {
                    let (id, text) = rest.split_once(' ').unwrap_or((rest, ""));
                    if let Ok(id) = id.parse() {
                        if word == "title" { self.stage.title(id, text)? } else { self.stage.rename(id, text)? }
                    }
                }
                "low" | "high" => {
                    let id = n().ok_or("no number")? as u32;
                    let handle = n().ok_or("no handle")? as usize;
                    if handle == 0 {
                        // None any more: a bigger picture goes, and the set's own shows again; the set's own leaves the TV dark.
                        self.stage.unpicture(id, word == "high")?;
                    } else {
                        // Made a surface (and so closed) first, whatever comes of the rest.
                        let s = surface(&self.stage.c, handle)?;
                        // After the handle: the part of it that's this TV's (six numbers), or its shape, if it isn't 16:9 (two).
                        let more: Vec<u32> = std::iter::from_fn(n).map(|v| v as u32).collect();
                        let (part, shape) = match more.as_slice() {
                            [left, top, width, height, across, down] => (Some(Part { left: *left, top: *top, width: *width, height: *height, across: *across, down: *down }), None),
                            [across, down] if *down > 0 => (None, Some(*across as f32 / *down as f32)),
                            _ => (None, None),
                        };
                        self.stage.picture(id, Picture { surface: s, part, shape }, word == "high")?;
                    }
                }
                "open" => {
                    let mut words = rest.split_whitespace();
                    let id: u32 = words.next().and_then(|w| w.parse().ok()).unwrap_or(0);
                    let view = words.next().and_then(View::of_key).unwrap_or(View::Row);
                    let focus = self.ids.iter().position(|i| *i == id).unwrap_or(0);
                    self.opened = true;
                    self.acts.push(Act::Show);
                    self.before = view;
                    self.film_from_now()?;
                    self.stage.open(focus, view)?;
                    let logo = self.texts.get("logo").cloned().unwrap_or_default();
                    self.stage.logo(&logo)?;
                    // Once they're out and the logotype's gone: how it's showing them, and that Tab shows them another way.
                    self.note(view, 3300, 4200)?;
                    self.bar()?;
                }
                "text" => {
                    let (key, text) = rest.split_once(' ').unwrap_or((rest, ""));
                    self.texts.insert(key.to_string(), text.to_string());
                    self.beside(key)?;
                }
                "about" => {
                    let (id, text) = rest.split_once(' ').unwrap_or((rest, ""));
                    if let Some(about) = self.about.as_mut().filter(|a| id.parse() == Ok(a.id)) {
                        about.say(&self.stage.c, &self.stage.ink, self.stage.display, &self.stage.chrome, text)?;
                    }
                }
                // Filming, for a card to film: a right click at that point of the window.
                "right" if self.film.is_some() => {
                    if let (Some(x), Some(y)) = (n(), n()) {
                        self.right((x as f32, y as f32))?;
                    }
                }
                "favorites" => {
                    self.favorites = n() == Some(1);
                    if let Some(bar) = &mut self.bar {
                        bar.set_favorites(self.favorites, true)?;
                    }
                }
                "close" => self.leave()?,
                _ => {}
            }
        }
        Ok(())
    }

    /// Filming, the camera on from now, and the script going.
    fn film_from_now(&mut self) -> R<()> {
        let Some(f) = &mut self.film else { return Ok(()) };
        f.camera = Some(crate::film::Camera::start(&self.stage.root.cast::<Visual>().map_err(w)?, (self.whole.w as u32, self.whole.h as u32), &f.out)?);
        f.began = std::time::Instant::now();
        let timer = windows::System::DispatcherQueue::GetForCurrentThread().map_err(w)?.CreateTimer().map_err(w)?;
        timer.SetInterval(windows::Foundation::TimeSpan { Duration: 50 * 10_000 }).map_err(w)?;
        let hwnd = self.hwnd;
        timer
            .Tick(&windows::Foundation::TypedEventHandler::<windows::System::DispatcherQueueTimer, windows_core::IInspectable>::new(move |_, _| {
                let _ = unsafe { PostMessageW(Some(HWND(hwnd as *mut _)), WM_CUE, WPARAM(0), LPARAM(0)) };
                Ok(())
            }))
            .map_err(w)?;
        timer.Start().map_err(w)?;
        f.timer = Some(timer);
        Ok(())
    }

    /// Filming, what's due of the script, and the stand-ins drawn again if it's on them.
    fn cue(&mut self) -> R<()> {
        let Some(f) = &mut self.film else { return Ok(()) };
        let t = f.began.elapsed().as_secs_f64();
        let mut due = Vec::new();
        match &mut f.hold {
            Some((hold, left)) => {
                match &mut f.away {
                    Some((from, _, got @ 0)) if t >= *from => {
                        *got = 1;
                        due.push(Cue::Key(VK_M));
                    }
                    Some((_, until, got @ 1)) if t >= *until => {
                        *got = 2;
                        self.acts.push(Act::Restore);
                    }
                    _ => {}
                }
                if t >= *hold && !*left {
                    *left = true;
                    // Twice, as the first's out of a card, if one's up.
                    due.extend([Cue::Key(VK_ESCAPE.0); 2]);
                }
            }
            None => {
                while let Some((_, cue)) = SCRIPT.get(f.next).copied().filter(|(at, _)| t >= *at) {
                    due.push(cue);
                    f.next += 1;
                }
            }
        }
        if let Some(all) = &self.stand_ins {
            for (surface, name, hue) in all {
                self.stage.ink.stand_in(surface, (640.0, 360.0), name, *hue, t as f32)?;
            }
        }
        for cue in due {
            match cue {
                Cue::Key(vk) => self.key(vk)?,
                Cue::Point(spot) => {
                    if let Some(at) = self.spot(spot) {
                        self.pointer(at)?;
                    }
                }
                Cue::Click(control) => {
                    if let Some(at) = self.spot(Spot::On(control)) {
                        self.pointer(at)?;
                        self.click(at)?;
                    }
                }
                Cue::Right(spot) => {
                    if let Some(at) = self.spot(spot) {
                        self.right(at)?;
                    }
                }
            }
        }
        Ok(())
    }

    /// Where `spot` is, filming: the middle of the bar's control, a way above the bar, over the TVs, or the middle of the focused TV.
    fn spot(&self, spot: Spot) -> Option<(f32, f32)> {
        match spot {
            Spot::On(control) => self.bar.as_ref()?.plan.find(control).map(|f| f.1),
            Spot::Away => {
                let d = self.stage.display;
                Some((d.x + d.w * 0.5, d.y + d.h * 0.3))
            }
            Spot::Focus => {
                let s = &self.stage;
                let (l, t, r, b) = layout::seen_box(s.view, s.display, s.focus, s.focus, s.tvs.len());
                (!s.tvs.is_empty()).then_some(((l + r) / 2.0, (t + b) / 2.0))
            }
        }
    }

    /// Filming on stand-ins, a picture for TV `id`, which shows `name`.
    fn stand_in(&mut self, id: u32, name: &str) -> R<Option<Picture>> {
        let Some(all) = &mut self.stand_ins else { return Ok(None) };
        let hue = (id as f32 * 0.161 + 0.02).fract();
        let surface = self.stage.ink.surface(640.0, 360.0)?;
        self.stage.ink.stand_in(&surface, (640.0, 360.0), name, hue, 0.0)?;
        all.push((surface.clone(), name.to_string(), hue));
        Ok(Some(Picture { surface: surface.cast::<ICompositionSurface>().map_err(w)?, part: None, shape: None }))
    }

    /// What's said beside the bar, if `key` is one of those.
    fn beside(&mut self, key: &str) -> R<()> {
        let which = match key {
            "live" => Beside::Live,
            "traffic" => Beside::Traffic,
            "decoding" => Beside::Decoding,
            _ => return Ok(()),
        };
        match (&mut self.bar, self.texts.get(key)) {
            (Some(bar), Some(text)) => bar.say(&self.stage.c, &self.stage.ink, which, text),
            _ => Ok(()),
        }
    }

    /// The bar, as it opens, hidden till the mouse moves; and what puts it away again.
    fn bar(&mut self) -> R<()> {
        let text = |key: &str| self.texts.get(key).cloned().unwrap_or_default();
        let words = [text("row"), text("grid"), text("mosaic"), text("float"), text("favorites"), text("minimize"), text("leave")];
        let bar = Bar::new(&self.stage.c, &self.stage.ink, self.stage.display, &self.stage.chrome, words.each_ref().map(String::as_str), self.favorites, self.stage.view)?;
        self.bar = Some(bar);
        self.beside("live")?;
        self.beside("traffic")?;
        self.beside("decoding")?;
        self.pointer_as_it_is();
        let timer = DispatcherQueue::GetForCurrentThread().map_err(w)?.CreateTimer().map_err(w)?;
        timer.SetInterval(windows::Foundation::TimeSpan { Duration: REST * 10_000 }).map_err(w)?;
        timer.SetIsRepeating(false).map_err(w)?;
        let hwnd = self.hwnd;
        timer
            .Tick(&windows::Foundation::TypedEventHandler::<DispatcherQueueTimer, windows_core::IInspectable>::new(move |_, _| {
                let _ = unsafe { PostMessageW(Some(HWND(hwnd as *mut _)), WM_REST, WPARAM(0), LPARAM(0)) };
                Ok(())
            }))
            .map_err(w)?;
        self.rest = Some(timer);
        Ok(())
    }

    /// Where the pointer is as the window comes up: Windows says it's moved there as the window comes up under it, and it hasn't.
    fn pointer_as_it_is(&mut self) {
        let mut at = POINT::default();
        if self.film.is_none() && unsafe { GetCursorPos(&mut at) }.is_ok() {
            self.pointer = Some(((at.x - self.corner.0) as f32, (at.y - self.corner.1) as f32));
        }
    }

    /// The mouse moved to `at` (filming, the script moved it): the bar comes up, or stays, and lights what's under the pointer, and
    /// it's to go once the mouse has been still a while.
    fn pointer(&mut self, at: (f32, f32)) -> R<()> {
        let still = self.pointer == Some(at);
        self.pointer = Some(at);
        if still || !self.up() {
            return Ok(());
        }
        if self.about.as_ref().is_some_and(|a| a.left(at, self.stage.display)) {
            self.nothing_about()?;
        }
        let Some(bar) = &mut self.bar else { return Ok(()) };
        bar.show(&self.stage.c, &self.stage.ink)?;
        bar.point(at)?;
        if let Some(t) = &self.rest {
            let _ = t.Stop();
            t.Start().map_err(w)?;
        }
        Ok(())
    }

    /// A right click on a TV: what's said of it, by the pointer. The daemon's told which TV, and where the pointer is on the screen: of a TwaTV
    /// it says what goes on the card here (`about`), and for a TV set it has its own remote come up there.
    fn ask_about(&mut self, id: u32, at: (f32, f32)) -> R<()> {
        self.nothing_about()?;
        self.about = Some(About::new(&self.stage.c, id, at));
        say(&format!("about {id} {} {}", self.corner.0 + at.0 as i32, self.corner.1 + at.1 as i32));
        Ok(())
    }

    /// The card goes, if there's one, and the daemon needn't say any more for it.
    fn nothing_about(&mut self) -> R<()> {
        let Some(about) = self.about.take() else { return Ok(()) };
        say("about 0 0 0");
        about.go(&self.stage.chrome)
    }

    /// The mouse has been still a while: the bar goes, unless the pointer's on it.
    fn rest(&mut self) -> R<()> {
        match &mut self.bar {
            Some(bar) if !bar.over => bar.hide(),
            _ => Ok(()),
        }
    }

    /// What's on the bar at `at`, if the bar's up and it's on it: `None`, not on it; `Some(None)`, on it between its controls.
    fn on_bar(&self, at: (f32, f32)) -> Option<Option<Control>> {
        let bar = self.bar.as_ref().filter(|b| b.up && b.on(at))?;
        Some(bar.plan.control(at).map(|i| bar.plan.controls[i].0))
    }

    /// A click on the bar's `control`.
    fn press(&mut self, control: Control) -> R<()> {
        match control {
            Control::View(view) => self.see(view),
            Control::Favorites => {
                self.favorites = !self.favorites;
                if let Some(bar) = &mut self.bar {
                    bar.set_favorites(self.favorites, true)?;
                }
                say(&format!("favorites {}", u8::from(self.favorites)));
                Ok(())
            }
            Control::Minimize => self.put_away(),
            Control::Leave => self.leave(),
        }
    }

    /// The bar's lit view as they're seen: the view full screen goes back to, while it's full screen.
    fn light_bar(&mut self) {
        if self.away.is_some() {
            return;
        }
        let lit = if self.stage.view == View::Full { self.before } else { self.stage.view };
        if let Some(bar) = &mut self.bar {
            let _ = bar.light(lit, true);
        }
    }

    /// Focus on the TV `to` (as near as there is), seen as `view`, and the daemon told if that's another, unless it's leaving:
    /// even if something about showing it went wrong, as the sound goes by it.
    fn go(&mut self, to: usize, view: View) -> R<()> {
        let _ = self.nothing_about();
        let was = self.stage.focus;
        let shown = self.stage.go(to, view);
        if self.stage.focus != was
            && !self.leaving
            && let Some(id) = self.ids.get(self.stage.focus)
        {
            say(&format!("focus {id}"));
        }
        shown
    }

    /// How tall each TV's seen where it comes to rest, in pixels, said to the daemon when that's changed, for the quality of its
    /// stream: `sizes <left> <top> <width> <height>` of the display, then `<id>:<pixels>` for each (0 for one that's not seen).
    fn tell_sizes(&mut self) {
        if !self.up() {
            return;
        }
        let (d, n) = (self.stage.display, self.ids.len());
        let mut line = format!("sizes {} {} {} {}", self.corner.0 + d.x as i32, self.corner.1 + d.y as i32, d.w.round(), d.h.round());
        for (i, id) in self.ids.iter().enumerate() {
            let p = layout::place(self.stage.view, d, i, self.stage.focus, n);
            let (_, top, _, bottom) = layout::seen_box(self.stage.view, d, i, self.stage.focus, n);
            let tall = if p.shown > 0.0 { (bottom - top).max(0.0).round() } else { 0.0 };
            line += &format!(" {id}:{tall}");
        }
        if line != self.sizes {
            say(&line);
            self.sizes = line;
        }
    }

    /// Esc: out of full screen, or out.
    fn back(&mut self) -> R<()> {
        if self.stage.view == View::Full { self.go(self.stage.focus, self.before) } else { self.leave() }
    }

    /// Into full screen on the focused TV, or out of it to the view it came from. With no TVs, there's none to fill it.
    fn full(&mut self) -> R<()> {
        if self.stage.tvs.is_empty() && self.stage.view != View::Full {
            return Ok(());
        }
        if self.stage.view == View::Full {
            self.go(self.stage.focus, self.before)
        } else {
            self.before = self.stage.view;
            self.go(self.stage.focus, View::Full)
        }
    }

    /// Tab: the view `by` along from this one. Full screen stays as it is.
    fn switch(&mut self, by: i32) -> R<()> {
        if self.stage.view == View::Full {
            return Ok(());
        }
        self.see(self.stage.view.next(by))
    }

    /// Seen as `view`, one of those Tab goes through, as Tab has it, and the daemon told, for the next time it opens. The bar's
    /// buttons do it from full screen too.
    fn see(&mut self, view: View) -> R<()> {
        if view == self.stage.view {
            return Ok(());
        }
        let shown = self.go(self.stage.focus, view);
        say(&format!("view {}", view.key()));
        shown?;
        self.note(view, 0, 2600)
    }

    /// The note at the top: `view`'s name and how to see another, in the daemon's words (none said, none shown).
    fn note(&mut self, view: View, after: i64, hold: i64) -> R<()> {
        let text = |key: &str| self.texts.get(key).cloned().unwrap_or_default();
        let (name, hint) = (text(view.key()), text("hint"));
        self.stage.note(&name, &hint, after, hold)
    }

    /// Whether it's up, and not on its way out or home.
    fn up(&self) -> bool {
        self.opened && !self.leaving && self.away.is_none()
    }

    /// Puts it away: the TVs home, as when it's left, and then the window minimized; but the daemon's told it's only that, and has the
    /// streams go on.
    fn put_away(&mut self) -> R<()> {
        if !self.up() {
            return Ok(());
        }
        let _ = self.nothing_about();
        self.away = Some(Away { view: self.stage.view, landed: false });
        self.times += 1;
        say("minimized");
        if let Some(bar) = &mut self.bar {
            let _ = bar.hide();
        }
        let (hwnd, times) = (self.hwnd, self.times);
        let landed = move || {
            let _ = unsafe { PostMessageW(Some(HWND(hwnd as *mut _)), WM_AWAY, WPARAM(times), LPARAM(0)) };
        };
        // As leaving: where they can't be flown home, it goes without.
        self.stage.put_away(landed).inspect_err(|_| landed())
    }

    /// The TVs are home, the time it was put away that `times` says: the window's minimized, unless it's been called back since.
    fn landed(&mut self, times: usize) {
        if let Some(away) = self.away.as_mut().filter(|_| times == self.times) {
            away.landed = true;
            self.acts.push(Act::Minimize);
        }
    }

    /// Called back from outside (whatever opens it): on TV `id`, if it says one.
    fn called_back(&mut self, id: Option<u32>) {
        if self.away.is_none() {
            return;
        }
        if let Some(i) = id.and_then(|id| self.ids.iter().position(|&x| x == id)).filter(|&i| i != self.stage.focus) {
            self.stage.focus = i;
            say(&format!("focus {}", self.ids[i]));
        }
        self.acts.push(Act::Restore);
    }

    /// Back up, as it was, the window restored: over the displays as they are now.
    fn come_back(&mut self) -> R<()> {
        let Some(away) = self.away.take_if(|_| !self.leaving) else { return Ok(()) };
        self.times += 1;
        say("restored");
        let focus = self.stage.focus;
        // Where it can't be made again for other displays, it's better as it was than not there.
        let moved = self.fit().unwrap_or_else(|e| {
            say(&format!("note {e}"));
            false
        });
        self.pointer_as_it_is();
        self.stage.back(focus, away.view, away.landed || moved)
    }

    /// The displays have changed while it's up: the scene again, on them as they are now.
    fn displays(&mut self) -> R<()> {
        let (focus, view) = (self.stage.focus, self.stage.view);
        if self.up() && self.film.is_none() && self.fit()? { self.stage.back(focus, view, true) } else { Ok(()) }
    }

    /// Makes the scene, the bar and the window again for the displays as they are now, if they aren't as they were made for: whether
    /// they were.
    fn fit(&mut self) -> R<bool> {
        let (corner, size) = every_display();
        let was = self.stage.display.middle();
        let d = display(corner, Some((was.0 as i32 + self.corner.0, was.1 as i32 + self.corner.1)));
        if (corner, size) == (self.corner, (self.whole.w as i32, self.whole.h as i32)) && d == self.stage.display {
            return Ok(false);
        }
        // Where their sets were, from the new corner; where they are now, the daemon says.
        let (dx, dy) = ((self.corner.0 - corner.0) as f32, (self.corner.1 - corner.1) as f32);
        let shift = |stage: &mut Stage, by: f32| {
            for tv in &mut stage.tvs {
                (tv.from.x, tv.from.y) = (tv.from.x + dx * by, tv.from.y + dy * by);
            }
        };
        shift(&mut self.stage, 1.0);
        let _ = self.nothing_about();
        let whole = Rect { x: 0.0, y: 0.0, w: size.0 as f32, h: size.1 as f32 };
        let moved = self.stage.moved(whole, d, &others(corner, d)).inspect_err(|_| shift(&mut self.stage, -1.0))?;
        (self.corner, self.whole, self.stage) = (corner, whole, moved);
        if let Some(t) = &self.target {
            t.SetRoot(&self.stage.root.cast::<Visual>().map_err(w)?).map_err(w)?;
        }
        self.acts.push(Act::Fit(corner, size));
        self.bar()?;
        Ok(true)
    }

    fn leave(&mut self) -> R<()> {
        if self.leaving {
            return Ok(());
        }
        self.leaving = true;
        let _ = self.nothing_about();
        say("closing");
        if !self.opened {
            return gone(self.hwnd);
        }
        let hwnd = self.hwnd;
        let left = move || {
            let _ = unsafe { PostMessageW(Some(HWND(hwnd as *mut _)), WM_GONE, WPARAM(0), LPARAM(0)) };
        };
        // Put away, there's nothing to see go.
        if self.away.is_some() {
            left();
            return Ok(());
        }
        // Where the TVs can't be flown home, it goes without: nothing would say when they're there, and it'd be over everything for
        // good. Posted, as the window's going has messages of its own, which are handled with nothing else of it in hand.
        self.stage.close(left).inspect_err(|_| left())
    }

    fn key(&mut self, vk: u16) -> R<()> {
        if !self.up() {
            return Ok(());
        }
        // The first thing Esc is out of is the card.
        let about = self.about.as_ref().map(About::is_up);
        self.nothing_about()?;
        if let Some(card) = about.filter(|_| vk == VK_ESCAPE.0) {
            // Without a card here, it's a TV set's remote.
            if !card {
                say("remote-off");
            }
            return Ok(());
        }
        let (focus, view) = (self.stage.focus, self.stage.view);
        // In the grid, up and down a row: as many as there are across. In a mosaic, to the one above or below as they're seen.
        let n = self.stage.tvs.len();
        let across = if view == View::Grid { layout::grid(self.stage.display, n).0 } else { 0 };
        let toward = |dy: f32| layout::toward(view, self.stage.display, n, focus, (0.0, dy));
        match vk {
            k if k == VK_LEFT.0 => self.go(focus.saturating_sub(1), view),
            k if k == VK_RIGHT.0 => self.go(focus + 1, view),
            k if k == VK_UP.0 && across > 0 && focus >= across => self.go(focus - across, view),
            k if k == VK_DOWN.0 && across > 0 && focus + across < n => self.go(focus + across, view),
            k if (k == VK_UP.0 || k == VK_DOWN.0) && view == View::Mosaic => match toward(if k == VK_UP.0 { -1.0 } else { 1.0 }) {
                Some(i) => self.go(i, view),
                None => Ok(()),
            },
            k if k == VK_TAB.0 => self.switch(if unsafe { GetKeyState(i32::from(VK_SHIFT.0)) } < 0 { -1 } else { 1 }),
            k if k == VK_RETURN.0 || k == VK_SPACE.0 => self.full(),
            k if k == VK_ESCAPE.0 => self.back(),
            VK_M => self.put_away(),
            _ => Ok(()),
        }
    }

    fn click(&mut self, at: (f32, f32)) -> R<()> {
        if !self.up() {
            return Ok(());
        }
        self.nothing_about()?;
        // On the bar, it's the bar's, and never the TVs' behind it.
        if let Some(control) = self.on_bar(at) {
            return control.map_or(Ok(()), |c| self.press(c));
        }
        let n = self.stage.tvs.len();
        match layout::hit(self.stage.view, self.stage.display, n, self.stage.focus, at) {
            Some(i) if i == self.stage.focus => self.full(),
            Some(i) => self.go(i, self.stage.view),
            // Nothing there: in full screen, back to the view it came from.
            None if self.stage.view == View::Full => self.full(),
            None => Ok(()),
        }
    }

    /// A right click: on a TV, what there is to say of it, and none on the bar; where there's nothing, the card away, or out of full screen.
    fn right(&mut self, at: (f32, f32)) -> R<()> {
        if !self.up() || self.on_bar(at).is_some() {
            return Ok(());
        }
        let on = layout::hit(self.stage.view, self.stage.display, self.stage.tvs.len(), self.stage.focus, at);
        match on.and_then(|i| self.ids.get(i).copied()) {
            Some(id) => self.ask_about(id, at),
            None if self.about.is_some() => self.nothing_about(),
            None if self.stage.view == View::Full => self.full(),
            None => Ok(()),
        }
    }
}

/// Where a mouse message says the pointer is, in the window's pixels.
fn at_of(lparam: LPARAM) -> (f32, f32) {
    let (x, y) = ((lparam.0 & 0xFFFF) as u16 as i16, ((lparam.0 >> 16) & 0xFFFF) as u16 as i16);
    (f32::from(x), f32::from(y))
}

/// The window goes, and with it the process.
fn gone(hwnd: isize) -> R<()> {
    let _ = unsafe { DestroyWindow(HWND(hwnd as *mut _)) };
    Ok(())
}

/// Does `f` with what the window has, and then to the window itself what that asked for (`Act`). Nothing, for a message Windows sends
/// while it's in hand already.
fn with_app(f: impl FnOnce(&mut App) -> R<()>) {
    let done = APP.with(|a| {
        let mut a = a.try_borrow_mut().ok()?;
        let a = a.as_mut()?;
        let done = f(a);
        a.tell_sizes();
        a.light_bar();
        Some((done, std::mem::take(&mut a.acts), HWND(a.hwnd as *mut _), a.film.is_some()))
    });
    let Some((done, acts, hwnd, filming)) = done else { return };
    if let Err(e) = done {
        say(&format!("note {e}"));
    }
    for act in acts {
        // Filming, it's never shown, and has nothing to be restored from.
        if filming {
            if let Act::Restore = act {
                with_app(App::come_back);
            }
            continue;
        }
        unsafe {
            match act {
                // In front, with the keys: its window was allowed to come forward by whatever asked for it.
                Act::Show | Act::Restore => {
                    let _ = ShowWindow(hwnd, if IsIconic(hwnd).as_bool() { SW_RESTORE } else { SW_SHOW });
                    let _ = SetForegroundWindow(hwnd);
                    let _ = SetFocus(Some(hwnd));
                    if let Act::Restore = act {
                        // Called back before it was minimized, nothing's said it's restored.
                        with_app(App::come_back);
                    }
                }
                // With the front (its key, or the bar's button), the next window has it now.
                Act::Minimize => {
                    let _ = ShowWindow(hwnd, if GetForegroundWindow() == hwnd { SW_MINIMIZE } else { SW_SHOWMINNOACTIVE });
                }
                Act::Fit((x, y), (wide, tall)) => {
                    let _ = SetWindowPos(hwnd, None, x, y, wide, tall, SWP_NOZORDER | SWP_NOACTIVATE);
                }
            }
        }
    }
}

extern "system" fn proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_SAID => {
            with_app(App::heard);
            LRESULT(0)
        }
        WM_KEYDOWN => {
            with_app(|a| a.key(wparam.0 as u16));
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            let delta = (wparam.0 >> 16) as u16 as i16;
            with_app(|a| {
                let f = a.stage.focus;
                if a.up() {
                    if delta < 0 { a.go(f + 1, a.stage.view) } else { a.go(f.saturating_sub(1), a.stage.view) }
                } else {
                    Ok(())
                }
            });
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            with_app(|a| a.click(at_of(lparam)));
            LRESULT(0)
        }
        WM_RBUTTONUP => {
            with_app(|a| a.right(at_of(lparam)));
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            with_app(|a| a.pointer(at_of(lparam)));
            LRESULT(0)
        }
        WM_REST => {
            with_app(App::rest);
            LRESULT(0)
        }
        // Its TVs on their way home, it's still over everything: a click's meant for what's in front now, and doesn't have it back.
        WM_MOUSEACTIVATE if APP.with(|a| a.try_borrow().is_ok_and(|a| a.as_ref().is_some_and(|a| a.away.is_some()))) => LRESULT(MA_NOACTIVATEANDEAT as isize),
        // Another window's taken over: it's put away, and goes on. Back in front before it was minimized, it comes back up. (Filming, it
        // never has the front.)
        WM_ACTIVATE => {
            if (wparam.0 & 0xFFFF) as u32 == WA_INACTIVE {
                with_app(|a| if a.film.is_none() { a.put_away() } else { Ok(()) });
            } else if !unsafe { IsIconic(hwnd) }.as_bool() {
                with_app(App::come_back);
            }
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        // Minimized, and restored: by Windows (its button on the taskbar, Alt+Tab, every window at once), or as this asked.
        WM_SIZE => {
            if wparam.0 as u32 == SIZE_MINIMIZED {
                with_app(|a| {
                    a.put_away()?;
                    if let Some(away) = &mut a.away {
                        away.landed = true;
                    }
                    Ok(())
                });
            } else {
                with_app(App::come_back);
            }
            LRESULT(0)
        }
        WM_SYSCOMMAND if (wparam.0 & 0xFFF0) as u32 == SC_MINIMIZE => {
            with_app(App::put_away);
            LRESULT(0)
        }
        WM_AWAY => {
            with_app(|a| {
                a.landed(wparam.0);
                Ok(())
            });
            LRESULT(0)
        }
        WM_DISPLAYCHANGE => {
            with_app(App::displays);
            LRESULT(0)
        }
        // Closed, from its button or Alt+F4: left, as Esc would, all the way out.
        WM_CLOSE => {
            with_app(App::leave);
            LRESULT(0)
        }
        WM_CUE => {
            with_app(App::cue);
            LRESULT(0)
        }
        WM_GONE => {
            // Filming, the film's finished first.
            with_app(|a| match a.film.as_mut().and_then(|f| f.camera.take()) {
                Some(camera) => camera.stop(),
                None => Ok(()),
            });
            let _ = gone(hwnd.0 as isize);
            LRESULT(0)
        }
        WM_DESTROY => {
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}
