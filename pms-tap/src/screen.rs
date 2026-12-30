//! `screen` meters' pictures: live ones, drawn by another process and handed over in shared memory (pms-screen). For each, a
//! thread of ours waits for frames and asks the UI thread to take the newest, once at a time, so a busy taskbar skips frames
//! rather than queueing them; and one job takes them for every screen that has one, so that sets drawing on the same tick cost
//! one frame of XAML between them. All the UI thread does is copy a few KB into a bitmap the size of the cell's pixels.
//!
//! Live video can come another way, under that picture: a Twatch TV's player presents each frame to a DirectComposition
//! surface of its own, straight from its GPU, and the screen offers it here (`offer_surface`). Shown on a sprite, its frames
//! reach the screen with nothing done here for any of them: no copy, and no frame of XAML's for the whole taskbar, which each
//! new bitmap costs (with several sets playing on a fast display, hundreds of millions of cycles a second of this thread). The picture over it is
//! then see-through but for what goes over the video, and changes only when that does. The daemon's own sets (the crab, static,
//! Number One, the console's channel...) present their whole picture the same way (pms-draw's straight.rs), and the picture
//! over it is see-through, full stop.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use pms_screen::{Button, Screen, Status};
use pms_xaml::{Border, Canvas, ElementCompositionPreview, Image, ImageSource, SolidColorBrush, UIElement, WriteableBitmap};
use windows::UI::Composition::{CompositionStretch, CompositionSurfaceBrush, ICompositionSurface, SpriteVisual, Visual};
use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::WinRT::Composition::ICompositorInterop;
use windows::Win32::System::WinRT::IBufferByteAccess;
use windows::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow;
use windows_core::Interface;
use windows_numerics::{Matrix3x2, Vector2};

use crate::commands::R;

/// A screen being shown: what its thread and the UI thread share.
struct Feed {
    source: String,
    stop: AtomicBool,
    /// The picture's size in pixels, for the thread to ask for.
    size: [AtomicU32; 2],
    /// It has a frame for the UI thread, which hasn't taken it yet (`paint_asked`).
    asked: AtomicBool,
    open: Mutex<Option<Arc<Screen>>>,
}

static FEEDS: Mutex<Vec<Arc<Feed>>> = Mutex::new(Vec::new());

struct Target {
    bitmap: WriteableBitmap,
    width: u32,
    height: u32,
    shown: u64,
    /// Under the picture: where live video straight from its player's GPU is hung, and the sprite it's on, while it is.
    host: Border,
    dips: (f64, f64),
    video: Option<SpriteVisual>,
}

thread_local! {
    static TARGETS: RefCell<HashMap<String, Target>> = RefCell::new(HashMap::new());
    /// Each screen's live video, straight from its player (`take_surface`): kept apart from its target, which a rebuilt strip
    /// makes again.
    static SURFACES: RefCell<HashMap<String, Surface>> = RefCell::new(HashMap::new());
}

/// What a screen shows straight from the GPU: its brush, whether it's a player's video (`SURFACES_FROM`), and the part of
/// the surface that's this screen's, where several screens' video is on the one surface (pms-twatch's wall).
struct Surface {
    brush: CompositionSurfaceBrush,
    video: bool,
    part: Option<pms_screen::Part>,
}

/// What makes a brush that fills `dips` with a whole surface fill it with `part` of the surface instead: the surface
/// stretched until the part is the size of the whole, and moved until the part's corner is at the corner.
fn onto_part(part: pms_screen::Part, dips: (f64, f64)) -> Matrix3x2 {
    let (wide, tall) = (part.across as f32 / part.width as f32, part.down as f32 / part.height as f32);
    let (left, top) = (part.left as f32 / part.across as f32, part.top as f32 / part.down as f32);
    Matrix3x2 { M11: wide, M12: 0.0, M21: 0.0, M22: tall, M31: -left * wide * dips.0 as f32, M32: -top * tall * dips.1 as f32 }
}

fn w(e: windows_core::Error) -> String {
    e.to_string()
}

fn feed(source: &str) -> Option<Arc<Feed>> {
    FEEDS.lock().ok()?.iter().find(|f| f.source == source).cloned()
}

fn screen(source: &str) -> Option<Arc<Screen>> {
    feed(source)?.open.lock().ok()?.clone()
}

/// A picture of `pixels` (width, height) filling `dips`, showing the screen called `source`: the screen's own picture, over a
/// place for live video to go straight from its player (`take_surface`).
pub(crate) fn picture(source: &str, pixels: (u32, u32), dips: (f64, f64)) -> R<Canvas> {
    let (width, height) = (pixels.0.clamp(1, pms_screen::MAX_SIDE), pixels.1.clamp(1, pms_screen::MAX_SIDE));
    let bitmap = WriteableBitmap::CreateInstanceWithDimensions(width as i32, height as i32).map_err(w)?;
    let image = Image::new().map_err(w)?;
    image.SetSource(&bitmap.cast::<ImageSource>().map_err(w)?).map_err(w)?;
    image.SetWidth(dips.0).map_err(w)?;
    image.SetHeight(dips.1).map_err(w)?;
    let host = Border::new().map_err(w)?;
    host.SetWidth(dips.0).map_err(w)?;
    host.SetHeight(dips.1).map_err(w)?;
    let both = crate::stage::canvas()?;
    both.SetWidth(dips.0).map_err(w)?;
    both.SetHeight(dips.1).map_err(w)?;
    let children = both.Children().map_err(w)?;
    children.Append(&host.cast::<UIElement>().map_err(w)?).map_err(w)?;
    children.Append(&image.cast::<UIElement>().map_err(w)?).map_err(w)?;
    TARGETS.with_borrow_mut(|t| t.insert(source.to_string(), Target { bitmap, width, height, shown: 0, host, dips, video: None }));
    // The video it was showing goes on showing, in the new one.
    if let Err(e) = hang(source) {
        crate::log(format!("screen `{source}`: its video: {e}"));
    }
    let f = feed(source).unwrap_or_else(|| start(source));
    f.size[0].store(width, Ordering::Relaxed);
    f.size[1].store(height, Ordering::Relaxed);
    // A new picture starts empty, and a channel that's holding still won't send it anything. If the feed isn't open yet, its
    // thread does this once it is.
    paint(&f);
    Ok(both)
}

/// The screen called `source` offers live video straight from its player (`offer_surface`, number `n`): the surface `handle`
/// in process `from` (0, none now). Shown, or let go, and said which. On the UI thread.
fn take_surface(source: &str, screen: &Screen, n: u64, from: u32, handle: u64, part: Option<pms_screen::Part>) {
    if handle == 0 {
        let_go(source);
        return;
    }
    // A screen with nowhere to show it is one whose strip is going: the next one's thread looks again.
    let Some(host) = TARGETS.with_borrow(|t| t.get(source).map(|t| t.host.clone())) else { return };
    let shown = surface_of(&host, from, handle).and_then(|(surface, video)| {
        let compositor = crate::meters::compositor(&host)?;
        let brush = compositor.CreateSurfaceBrushWithSurface(&surface).map_err(w)?;
        brush.SetStretch(CompositionStretch::Fill).map_err(w)?;
        SURFACES.with_borrow_mut(|s| s.insert(source.to_string(), Surface { brush, video, part }));
        hang(source).map(|()| video)
    });
    screen.surface_taken(n, shown.is_ok());
    match shown {
        Ok(true) => crate::log(format!("screen `{source}`: its video straight from its player")),
        Ok(false) => crate::log(format!("screen `{source}`: its picture straight from the daemon")),
        Err(e) => {
            let_go(source);
            crate::log(format!("screen `{source}`: its player's video couldn't be shown straight: {e}"));
        }
    }
}

/// The programs whose surfaces a screen may show (`take_surface`), and whether what's on it is video, a player's (backed in black,
/// as one that's gone leaves its surface empty), or not, the daemon's own sets, whose whole picture it is, see-through where it is.
/// `pms.exe` is the daemon too, run as `pms daemon`; `pms-studio.exe` draws its TVs.
const SURFACES_FROM: [(&str, bool); 4] = [("pms-twatch.exe", true), ("pmsd.exe", false), ("pms.exe", false), ("pms-studio.exe", false)];

/// The surface `handle` of process `from`, as a composition surface here, and whether it's video: only ever one of
/// `SURFACES_FROM`'s, and only ever a DirectComposition surface.
fn surface_of(host: &Border, from: u32, handle: u64) -> R<(ICompositionSurface, bool)> {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut core::ffi::c_void;
        fn GetCurrentProcess() -> *mut core::ffi::c_void;
        fn DuplicateHandle(from: *mut core::ffi::c_void, handle: *mut core::ffi::c_void, to: *mut core::ffi::c_void, copy: *mut *mut core::ffi::c_void, access: u32, inherit: i32, options: u32) -> i32;
        fn CloseHandle(handle: *mut core::ffi::c_void) -> i32;
    }
    const DUP_HANDLE: u32 = 0x0040;
    const QUERY_LIMITED: u32 = 0x1000;
    const SAME_ACCESS: u32 = 0x2;
    unsafe {
        let process = OpenProcess(DUP_HANDLE | QUERY_LIMITED, 0, from);
        if process.is_null() {
            return Err(format!("its player (pid {from}) couldn't be opened: {}", std::io::Error::last_os_error()));
        }
        let program = image_name(process);
        let Some(video) = program.as_deref().and_then(|p| SURFACES_FROM.iter().find(|(name, _)| p.eq_ignore_ascii_case(name))).map(|(_, video)| *video) else {
            CloseHandle(process);
            return Err(format!("pid {from} isn't a player or the daemon but {}", program.unwrap_or_else(|| "who knows what".into())));
        };
        let mut mine = std::ptr::null_mut();
        let copied = DuplicateHandle(process, handle as *mut _, GetCurrentProcess(), &mut mine, 0, 0, SAME_ACCESS);
        CloseHandle(process);
        if copied == 0 {
            return Err(format!("its handle couldn't be had: {}", std::io::Error::last_os_error()));
        }
        let kind = kind_of(mine);
        let surface = if kind == SURFACE_KIND {
            crate::meters::compositor(host).and_then(|c| c.cast::<ICompositorInterop>().map_err(w)?.CreateCompositionSurfaceForHandle(HANDLE(mine)).map_err(w))
        } else {
            Err(format!("its handle isn't a surface but a {kind}"))
        };
        CloseHandle(mine);
        surface.map(|s| (s, video))
    }
}

/// What kind of kernel object a DirectComposition surface's handle is, as Windows 11 names it.
const SURFACE_KIND: &str = "DxgkCompositionObject";

/// What kind of kernel object `handle` is, as Windows names it.
unsafe fn kind_of(handle: *mut core::ffi::c_void) -> String {
    #[link(name = "ntdll")]
    unsafe extern "system" {
        fn NtQueryObject(handle: *mut core::ffi::c_void, class: u32, info: *mut core::ffi::c_void, length: u32, returned: *mut u32) -> i32;
    }
    const OBJECT_TYPE_INFORMATION: u32 = 2;
    // PUBLIC_OBJECT_TYPE_INFORMATION: its name (a UNICODE_STRING: its length in bytes, then a pointer to the name, which is
    // in the same buffer) and more after.
    let mut info = [0u64; 128];
    let mut returned = 0;
    if unsafe { NtQueryObject(handle, OBJECT_TYPE_INFORMATION, info.as_mut_ptr().cast(), size_of_val(&info) as u32, &mut returned) } < 0 {
        return "?".into();
    }
    let length = (info[0] & 0xFFFF) as usize / 2;
    let name = info[1] as *const u16;
    if name.is_null() || length > 64 {
        return "?".into();
    }
    String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(name, length) })
}

/// The file name of the program `process` runs.
unsafe fn image_name(process: *mut core::ffi::c_void) -> Option<String> {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn QueryFullProcessImageNameW(process: *mut core::ffi::c_void, flags: u32, name: *mut u16, size: *mut u32) -> i32;
    }
    let (mut name, mut size) = ([0u16; 1024], 1024u32);
    if unsafe { QueryFullProcessImageNameW(process, 0, name.as_mut_ptr(), &mut size) } == 0 {
        return None;
    }
    let path = String::from_utf16_lossy(&name[..size as usize]);
    path.rsplit(['\\', '/']).next().map(str::to_string)
}

/// Hangs `source`'s live video, if it has some, under its picture: on the sprite already there, or one from the pool.
fn hang(source: &str) -> R<()> {
    let Some((brush, video, part)) = SURFACES.with_borrow(|s| s.get(source).map(|s| (s.brush.clone(), s.video, s.part))) else { return Ok(()) };
    TARGETS.with_borrow_mut(|t| {
        let Some(t) = t.get_mut(source) else { return Ok(()) };
        let sprite = match &t.video {
            Some(s) => s.clone(),
            None => {
                let s = crate::stage::sprite(&crate::meters::compositor(&t.host)?)?;
                ElementCompositionPreview::SetElementChildVisual(&t.host, &s.cast::<Visual>().map_err(w)?).map_err(w)?;
                t.video = Some(s.clone());
                s
            }
        };
        sprite.SetSize(Vector2 { X: t.dips.0 as f32, Y: t.dips.1 as f32 }).map_err(w)?;
        if let Some(part) = part {
            brush.SetTransformMatrix(onto_part(part, t.dips)).map_err(w)?;
        }
        sprite.SetBrush(&brush).map_err(w)?;
        // Black under a player's video, while it's there: a player that's gone leaves its surface empty, and what's over it is
        // see-through, until the set says otherwise a moment later. Better a black screen than a hole in the taskbar meanwhile.
        // The daemon's surface is the set's whole picture, holes and all (one put away is a button on nothing).
        backed(&t.host, video)
    })
}

/// Black behind `host`'s video (`on`), or nothing.
fn backed(host: &Border, on: bool) -> R<()> {
    let black = windows::UI::Color { A: if on { 0xFF } else { 0 }, R: 0, G: 0, B: 0 };
    host.SetBackground(&SolidColorBrush::CreateInstanceWithColor(black).map_err(w)?).map_err(w)
}

/// No more live video for `source`: its sprite goes back to the pool, and its picture is all there is.
fn let_go(source: &str) {
    SURFACES.with_borrow_mut(|s| s.remove(source));
    TARGETS.with_borrow_mut(|t| {
        if let Some(t) = t.get_mut(source)
            && t.video.take().is_some()
            && let Ok(host) = t.host.cast::<UIElement>()
        {
            crate::stage::unbuild(&host);
            let _ = backed(&t.host, false);
        }
    });
}

/// A picture that never changes: `bgra`, `pixels` (width, height), filling `dips`.
pub(crate) fn still_image(bgra: &[u8], pixels: (u32, u32), dips: (f64, f64)) -> R<Image> {
    let bitmap = WriteableBitmap::CreateInstanceWithDimensions(pixels.0 as i32, pixels.1 as i32).map_err(w)?;
    let buffer = bitmap.PixelBuffer().map_err(w)?;
    let bytes = buffer.cast::<IBufferByteAccess>().map_err(w)?;
    let at = unsafe { bytes.Buffer() }.map_err(w)?;
    let room = (pixels.0 * pixels.1 * 4) as usize;
    unsafe { std::slice::from_raw_parts_mut(at, room) }.copy_from_slice(&bgra[..room]);
    bitmap.Invalidate().map_err(w)?;
    let image = Image::new().map_err(w)?;
    image.SetSource(&bitmap.cast::<ImageSource>().map_err(w)?).map_err(w)?;
    image.SetWidth(dips.0).map_err(w)?;
    image.SetHeight(dips.1).map_err(w)?;
    Ok(image)
}

fn start(source: &str) -> Arc<Feed> {
    let f = Arc::new(Feed { source: source.to_string(), stop: AtomicBool::new(false), size: [AtomicU32::new(0), AtomicU32::new(0)], asked: AtomicBool::new(false), open: Mutex::new(None) });
    if let Ok(mut feeds) = FEEDS.lock() {
        feeds.push(f.clone());
    }
    let thread = f.clone();
    std::thread::spawn(move || pump(&thread));
    f
}

/// What draws a screen decides what a click or a press means, and may come to the foreground for it, which only the process
/// the click went to can allow. Which process that is, the screen's memory says: so it's only allowed if it's one of
/// PimpMyShell's own programs, and not whatever wrote a number there.
fn may_come_forward(screen: &Screen, writer: u32) {
    for pid in [writer, screen.also()] {
        if pid != 0 && is_ours(pid) {
            let _ = unsafe { AllowSetForegroundWindow(pid) };
        }
    }
}

/// The programs a screen's writer can be, that may come forward when it's clicked.
/// `pms.exe` is the daemon too, run as `pms daemon`; `pms-studio.exe` draws its TVs.
const OURS: [&str; 5] = ["pmsd.exe", "pms.exe", "pms-studio.exe", "pms-gui.exe", "pms-pimpbox.exe"];

/// The process that started process `pid`, as Windows kept it (it may have gone since, and its number gone to another: `is_ours`
/// says what it is now).
fn parent_of(pid: u32) -> Option<u32> {
    #[repr(C)]
    struct Basic {
        exit_status: i32,
        peb: *mut core::ffi::c_void,
        affinity: usize,
        priority: i32,
        id: usize,
        parent: usize,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut core::ffi::c_void;
        fn CloseHandle(handle: *mut core::ffi::c_void) -> i32;
    }
    #[link(name = "ntdll")]
    unsafe extern "system" {
        fn NtQueryInformationProcess(process: *mut core::ffi::c_void, class: u32, info: *mut core::ffi::c_void, len: u32, got: *mut u32) -> i32;
    }
    const QUERY_LIMITED: u32 = 0x1000;
    if pid == 0 {
        return None;
    }
    unsafe {
        let process = OpenProcess(QUERY_LIMITED, 0, pid);
        if process.is_null() {
            return None;
        }
        let mut basic = Basic { exit_status: 0, peb: std::ptr::null_mut(), affinity: 0, priority: 0, id: 0, parent: 0 };
        let status = NtQueryInformationProcess(process, 0, (&raw mut basic).cast(), std::mem::size_of::<Basic>() as u32, std::ptr::null_mut());
        CloseHandle(process);
        (status >= 0 && basic.parent != 0).then_some(basic.parent as u32)
    }
}

/// Whether process `pid` is running one of PimpMyShell's programs, by its file name.
fn is_ours(pid: u32) -> bool {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut core::ffi::c_void;
        fn CloseHandle(handle: *mut core::ffi::c_void) -> i32;
    }
    const QUERY_LIMITED: u32 = 0x1000;
    unsafe {
        let process = OpenProcess(QUERY_LIMITED, 0, pid);
        if process.is_null() {
            return false;
        }
        let file = image_name(process);
        CloseHandle(process);
        file.is_some_and(|file| OURS.iter().any(|o| o.eq_ignore_ascii_case(&file)))
    }
}

/// Where each screen's picture is on the screen, in its pixels: a line each, `<left> <top> <width> <height> <source>`, for the
/// screens that have a picture of any size. The taskbar's window counts in its own units from its own corner (remote.rs's
/// `docked`): the screen's pixels, scaled, from there. The UI thread.
pub(crate) fn places() -> R<String> {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, GetWindowRect};
    let root = crate::meters::root().ok_or("no taskbar")?;
    let scale = root.RasterizationScale().map_or(1.0, |s| s.max(0.5));
    let mut bar = RECT::default();
    unsafe { GetWindowRect(FindWindowW(windows_core::w!("Shell_TrayWnd"), windows_core::PCWSTR::null()).map_err(w)?, &mut bar) }.map_err(w)?;
    TARGETS.with_borrow(|targets| {
        let mut out = Vec::new();
        for (source, t) in targets {
            let el: UIElement = t.host.cast().map_err(w)?;
            let r = crate::layout::bounds(&el, t.dips.0, t.dips.1)?;
            if r.Width > 0.0 && r.Height > 0.0 {
                let at = |v: f32, from: i32| (f64::from(from) + f64::from(v) * scale).round() as i64;
                let (left, top) = (at(r.X, bar.left), at(r.Y, bar.top));
                let (right, bottom) = (at(r.X + r.Width, bar.left), at(r.Y + r.Height, bar.top));
                out.push(format!("{left} {top} {} {} {source}", right - left, bottom - top));
            }
        }
        Ok(out.join("\n"))
    })
}

/// A click on the picture.
pub(crate) fn click(source: &str) {
    let Some(screen) = screen(source) else { return };
    let writer = screen.click();
    may_come_forward(&screen, writer);
}

pub(crate) fn press(source: &str, button: Button) {
    if let Some(screen) = screen(source) {
        let writer = screen.writer();
        may_come_forward(&screen, writer);
        // Twaterama's started by the daemon, which isn't the writer of a TV's screen (the studio, its child, is): it may come
        // forward too, so that Twaterama has the keyboard as it opens. The Media Pimper's window the same.
        if matches!(button, Button::Twaterama | Button::PimperWindow)
            && let Some(parent) = parent_of(writer)
            && is_ours(parent)
        {
            let _ = unsafe { AllowSetForegroundWindow(parent) };
        }
        screen.press(button);
    }
}

/// The Media Pimper of the screen called `source` is wanted in a window of its own: `at`, where its card is, from the taskbar's
/// corner in its own units. The UI thread.
pub(crate) fn pin(source: &str, root: &pms_xaml::XamlRoot, at: (f64, f64)) -> R<()> {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, GetWindowRect};
    let scale = root.RasterizationScale().map_or(1.0, |s| s.max(0.5));
    let mut bar = RECT::default();
    unsafe { GetWindowRect(FindWindowW(windows_core::w!("Shell_TrayWnd"), windows_core::PCWSTR::null()).map_err(w)?, &mut bar) }.map_err(w)?;
    let on = |v: f64, from: i32| from + (v * scale).round() as i32;
    if let Some(screen) = screen(source) {
        screen.set_card_at(on(at.0, bar.left), on(at.1, bar.top));
    }
    press(source, Button::PimperWindow);
    Ok(())
}

/// Whether the Media Pimper of the screen called `source` is in a window of its own: whoever keeps the window says so several times
/// a second.
pub(crate) fn in_a_window(source: &str) -> bool {
    screen(source).is_some_and(|s| s.windowed_within(3_000))
}

/// The Media Pimper's View menu asks the set called `source` for the signal `which` for its feed.
pub(crate) fn ask_signal(source: &str, which: u32) {
    if let Some(screen) = screen(source) {
        screen.ask_signal(which);
    }
}

pub(crate) fn tune(source: &str, channel: u32) {
    if let Some(screen) = screen(source) {
        may_come_forward(&screen, screen.writer());
        screen.tune(channel);
    }
}

/// The Media Pimper card's picture of the screen called `source` dragged, or its wheel turned (pms-screen's `look`).
pub(crate) fn look(source: &str, dx: i32, dy: i32, wheel: i32) {
    if let Some(screen) = screen(source) {
        screen.look(dx, dy, wheel);
    }
}

/// The same, dragged with the mouse's other button held.
pub(crate) fn slide(source: &str, dx: i32, dy: i32) {
    if let Some(screen) = screen(source) {
        screen.slide(dx, dy);
    }
}

/// The remote of the screen called `source` wants a bigger picture of what it's playing, of so many pixels, or no longer.
pub(crate) fn want_preview(source: &str, pixels: Option<(u32, u32)>) {
    if let Some(screen) = screen(source) {
        let (width, height) = pixels.unwrap_or((0, 0));
        screen.want_preview(width, height);
    }
}

/// The bigger picture on offer for the screen called `source`, if there's one: which offer it is, and a brush of it for
/// `host`'s compositor (or why there's none: only a player's own surface is ever taken, as for the set's video).
pub(crate) fn preview(source: &str, host: &Border) -> Option<(u64, R<CompositionSurfaceBrush>)> {
    let (n, from, handle) = screen(source)?.preview();
    if handle == 0 {
        return None;
    }
    let brush = surface_of(host, from, handle).and_then(|(surface, _)| {
        let brush = crate::meters::compositor(host)?.CreateSurfaceBrushWithSurface(&surface).map_err(w)?;
        brush.SetStretch(CompositionStretch::Uniform).map_err(w)?;
        Ok(brush)
    });
    Some((n, brush))
}

/// Says the screen called `source` is being looked at, now: the Media Pimper's card, while it's up, so that the set draws its feed
/// only then.
pub(crate) fn watch(source: &str) {
    if let Some(screen) = screen(source) {
        screen.watch();
    }
}

/// The same, made only if it's another offer than `shown`: a brush made for an offer that's on show already is a surface, a brush,
/// a process opened and a handle copied, a few million cycles of the taskbar's thread, for nothing. (None for the brush: it's
/// the one that's shown.)
pub(crate) fn preview_if_new(source: &str, host: &Border, shown: u64) -> Option<(u64, Option<R<CompositionSurfaceBrush>>)> {
    let (n, _, handle) = screen(source)?.preview();
    if handle == 0 {
        return None;
    }
    if n == shown {
        return Some((n, None));
    }
    preview(source, host).map(|(n, brush)| (n, Some(brush)))
}

pub(crate) fn status(source: &str) -> Option<Status> {
    Some(screen(source)?.status())
}

pub(crate) fn info(source: &str) -> Option<String> {
    Some(screen(source)?.info())
}

/// No more frames: the strip is going. (Its cells, the video's hosts among them, are taken apart with it, the sprites going
/// back to the pool.)
pub(crate) fn stop() {
    if let Ok(mut feeds) = FEEDS.lock() {
        for f in feeds.drain(..) {
            f.stop.store(true, Ordering::Relaxed);
        }
    }
    TARGETS.with_borrow_mut(HashMap::clear);
    SURFACES.with_borrow_mut(HashMap::clear);
}

/// One set is looking after what goes beside the console's display.
static DOCKING: AtomicBool = AtomicBool::new(false);

/// How often what a screen says of itself, as it changes, may have the thread that draws the taskbar do something: its surface offered,
/// a minute; the rest (put away, wide, what's beside it), a second. Whoever draws the screen writes that, a sandboxed helper it may be,
/// and none that's well comes near.
const OFFERS: (u32, Duration) = (60, Duration::from_secs(60));
const CHANGES: (u32, Duration) = (20, Duration::from_secs(1));

/// So many in a while, as those say. A change that's over them waits for the next while, and what's looked at then is how it is then.
struct Turns {
    most: u32,
    per: Duration,
    since: Instant,
    had: u32,
    logged: bool,
}

impl Turns {
    fn new((most, per): (u32, Duration)) -> Turns {
        Turns { most, per, since: Instant::now(), had: 0, logged: false }
    }

    /// Whether the screen called `source` may have another, now. That it had too many is in the log once.
    fn another(&mut self, source: &str) -> bool {
        let room = self.room(Instant::now());
        if !room && !std::mem::replace(&mut self.logged, true) {
            crate::log(format!("screen `{source}`: what it says of itself changed over {} times in {} s: it's followed only that often", self.most, self.per.as_secs()));
        }
        room
    }

    fn room(&mut self, now: Instant) -> bool {
        if now.saturating_duration_since(self.since) >= self.per {
            (self.since, self.had) = (now, 0);
        }
        let room = self.had < self.most;
        self.had += u32::from(room);
        room
    }
}

fn pump(f: &Arc<Feed>) {
    let running = || !f.stop.load(Ordering::Relaxed);
    let mut looks_after = false;
    let (mut offers, mut changes) = (Turns::new(OFFERS), Turns::new(CHANGES));
    while running() {
        let Ok(screen) = Screen::open(&f.source) else {
            std::thread::sleep(Duration::from_millis(500));
            continue;
        };
        let screen = Arc::new(screen);
        if let Ok(mut open) = f.open.lock() {
            *open = Some(screen.clone());
        }
        crate::log(format!("screen `{}`: showing", f.source));
        let (mut put_away, mut widened) = (None, None);
        // The console's display, out on the desktop, has a remote and the console's tooltip beside it: one set looks after
        // that, the first there is of the kind with such a remote.
        let mut beside: Option<(Option<[i32; 9]>, u32, String)> = None;
        // A picture made before this opened is still empty, and a channel that's holding still sends nothing new: what's there
        // goes up as soon as it can, whether or not anything new comes.
        let mut first = true;
        // The last offer of live video taken up (`take_surface`): none yet, for a screen only just opened, whatever it's had.
        let mut offered = 0;
        while running() {
            screen.want(f.size[0].load(Ordering::Relaxed), f.size[1].load(Ordering::Relaxed));
            let (n, from, handle, part) = screen.surface();
            if n != offered && offers.another(&f.source) {
                offered = n;
                let (source, screen) = (f.source.clone(), screen.clone());
                crate::meters::on_ui(move || take_surface(&source, &screen, n, from, handle, part));
            }
            let fresh = screen.wait(250) | std::mem::replace(&mut first, false);
            let small = screen.status().collapsed;
            if put_away != Some(small) && changes.another(&f.source) {
                put_away = Some(small);
                let source = f.source.clone();
                crate::meters::on_ui(move || crate::meters::screen_small(&source, small));
            }
            let wide = screen.status().wide;
            if widened != Some(wide) && changes.another(&f.source) {
                widened = Some(wide);
                let source = f.source.clone();
                crate::meters::on_ui(move || crate::meters::screen_wide(&source, wide));
            }
            let status = screen.status();
            if !status.modern && !status.note && (looks_after || !DOCKING.swap(true, Ordering::AcqRel)) {
                looks_after = true;
                let now = (crate::remote::display_place(), screen.presses(pms_screen::Button::GamePower).wrapping_add(u32::from(status.game_on) << 31 | status.channel << 8), screen.info());
                let changed = beside.as_ref() != Some(&now) && (now.0.is_some() || beside.as_ref().is_some_and(|b| b.0.is_some()));
                // (The display dragged about the desktop takes them with it, however often it moves.)
                let moved = beside.as_ref().map(|b| b.0) != Some(now.0);
                if !changed || moved || changes.another(&f.source) {
                    if changed {
                        let (source, place) = (f.source.clone(), now.0);
                        crate::meters::on_ui(move || crate::remote::dock(&source, place));
                    }
                    // Once more a moment after it's first there, when the tooltip can be seen: that's when it takes its colors.
                    let settled = beside.as_ref().is_some_and(|b| b.0.is_some()) || now.0.is_none();
                    beside = Some(if settled { now } else { (now.0, u32::MAX, String::new()) });
                }
            }
            if fresh {
                ask_paint(f);
            }
        }
    }
    if looks_after {
        DOCKING.store(false, Ordering::Release);
        crate::meters::on_ui(|| crate::remote::dock("", None));
    }
    if let Ok(mut open) = f.open.lock() {
        *open = None;
    }
}

/// A job's been asked of the UI thread to paint every feed that has something new (`Feed::asked`), and it hasn't begun yet; and
/// when it was asked, in case it's never run. One job for all of them: sets that move together (pms_screen::tick) then cost the
/// taskbar one frame of XAML between them, not a frame each.
static PAINTING: AtomicBool = AtomicBool::new(false);
static PAINT_ASKED: AtomicU64 = AtomicU64::new(0);

fn ask_paint(f: &Feed) {
    f.asked.store(true, Ordering::Release);
    let now = pms_screen::now_ms();
    // A job the dispatcher never ran (it was going away) mustn't hold every picture still for good.
    if !PAINTING.swap(true, Ordering::AcqRel) || now.saturating_sub(PAINT_ASKED.load(Ordering::Relaxed)) > 1000 {
        PAINT_ASKED.store(now, Ordering::Relaxed);
        crate::meters::on_ui(paint_asked);
    }
}

/// Paints every feed that's asked. On the UI thread.
fn paint_asked() {
    // Cleared first: a frame that comes while these are painted asks for a job of its own, rather than being missed.
    PAINTING.store(false, Ordering::Release);
    let feeds: Vec<Arc<Feed>> = FEEDS.lock().map(|f| f.clone()).unwrap_or_default();
    for f in feeds.iter().filter(|f| f.asked.load(Ordering::Acquire)) {
        paint(f);
    }
}

/// Takes the newest frame. On the UI thread.
fn paint(f: &Feed) {
    f.asked.store(false, Ordering::Release);
    let Some(screen) = f.open.lock().ok().and_then(|o| o.clone()) else { return };
    TARGETS.with_borrow_mut(|t| {
        if let Some(t) = t.get_mut(&f.source) {
            let _ = copy(&screen, t);
        }
    });
}

fn copy(screen: &Screen, t: &mut Target) -> R<()> {
    let buffer = t.bitmap.PixelBuffer().map_err(w)?;
    let bytes = buffer.cast::<IBufferByteAccess>().map_err(w)?;
    let at = unsafe { bytes.Buffer() }.map_err(w)?;
    let pixels = unsafe { std::slice::from_raw_parts_mut(at, (t.width * t.height * 4) as usize) };
    if let Some(n) = screen.latest(t.shown, t.width, t.height, pixels) {
        t.shown = n;
        t.bitmap.Invalidate().map_err(w)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_screen_that_never_stops_changing_is_followed_only_so_often() {
        let mut turns = Turns::new((20, Duration::from_secs(1)));
        let began = Instant::now();
        // Ten seconds of a change every millisecond.
        let had = (0..10_000).filter(|ms| turns.room(began + Duration::from_millis(*ms))).count();
        assert!((200..=220).contains(&had), "{had}");
        // One that changes now and then always is.
        assert!((20..60).all(|s| turns.room(began + Duration::from_secs(s))));
    }

    #[test]
    fn a_part_of_a_surface_is_stretched_and_moved_to_fill_the_screen() {
        // The second of five across and the second row of two, on a screen of 85 by 48 DIPs.
        let part = pms_screen::Part { left: 87, top: 50, width: 85, height: 48, across: 435, down: 100 };
        let m = onto_part(part, (85.0, 48.0));
        // Where a point of the surface lands: as a share of the surface, on a brush that fills the screen with all of it.
        let lands = |x: f32, y: f32| (x / 435.0 * 85.0 * m.M11 + m.M31, y / 100.0 * 48.0 * m.M22 + m.M32);
        let (left, top) = lands(87.0, 50.0);
        let (right, bottom) = lands(87.0 + 85.0, 50.0 + 48.0);
        assert!(left.abs() < 1e-3 && top.abs() < 1e-3, "its corner at the screen's: {left} {top}");
        assert!((right - 85.0).abs() < 1e-3 && (bottom - 48.0).abs() < 1e-3, "and its far corner at the far one: {right} {bottom}");
    }
}
