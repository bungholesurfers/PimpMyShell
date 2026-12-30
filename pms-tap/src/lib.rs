//! PimpMyShell TAP ("Tool/Test Attach Point"): a COM object that explorer.exe instantiates
//! when we call `InitializeXamlDiagnosticsEx` on it. XAML hands us an `IXamlDiagnostics`
//! site, from which we subscribe to the visual tree of every XAML island in the process.
//!
//! We mirror the tree (dumped to `%LOCALAPPDATA%\PimpMyShell\tree.txt` on change) and serve
//! commands from the `pms` daemon and CLI over a named pipe (see `server`, `commands`).

#![allow(non_snake_case)]

mod alert;
mod backdrop;
mod commands;
mod crab;
mod moth;
mod pixel;
mod dwm;
mod glow;
mod later;
mod layout;
mod meters;
mod remote;
mod remote_modern;
mod scene;
/// The pictures PTV's own cards show, by their files' names: for the daemon, which puts them there.
pub use scene::{ART as SCENE_ART, star as scene_star};
mod screen;
mod pace;
mod pimpbox;
pub mod ipc;
pub mod logfile;
mod props;
mod rings;
mod ripple;
mod said;
mod server;
mod stage;
mod toast;
mod pimper;
mod motif;
mod ph1;
mod oven;
mod thumb;
mod tooltip;
pub mod vendors;
pub mod xamlom;

use std::collections::HashMap;
use std::ffi::c_void;
use std::fmt::Write as _;
use std::panic::AssertUnwindSafe;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, Once, OnceLock, mpsc};
use std::time::Duration;

use windows::UI::Core::{CoreDispatcher, CoreDispatcherPriority, DispatchedHandler};
use windows::Win32::Foundation::{CLASS_E_CLASSNOTAVAILABLE, CLASS_E_NOAGGREGATION, E_FAIL, S_FALSE, S_OK};
use windows::Win32::System::Com::{IClassFactory, IClassFactory_Impl};
use windows::Win32::System::Ole::{IObjectWithSite, IObjectWithSite_Impl};
use windows_core::{BOOL, GUID, HRESULT, IUnknown, IUnknownImpl, Interface, PCWSTR, Ref, implement};

use xamlom::*;

pub const CLSID_PMS_TAP: GUID = GUID::from_u128(0x6755c7be_20d5_4200_a265_be2b78bc0c45);

// ---------------------------------------------------------------------------------------------
// Logging

/// Where a process that was told keeps PimpMyShell's files: told, as a sandboxed helper's `LOCALAPPDATA` is its container's own.
static DATA_DIR: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

/// `%LOCALAPPDATA%\PimpMyShell`, where PimpMyShell keeps what's this PC's: or where this process was told it is (`data_in`).
pub fn data_dir() -> PathBuf {
    if let Some(dir) = DATA_DIR.get() {
        return dir.clone();
    }
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    base.join("PimpMyShell")
}

/// Says where `data_dir` is, from now on, for a process that can't tell from its environment: the studio, in its sandbox, is told
/// as it starts. Once: what's said after that is ignored.
pub fn data_in(dir: PathBuf) {
    let _ = DATA_DIR.set(dir);
}

/// The folder the pictures of Twatch TV's favorites are kept in, each a PNG the daemon made itself from plain pixels (pms's
/// twatch/faces.rs), so that what Explorer and the settings open from it was never anybody else's file.
pub fn faces_dir() -> PathBuf {
    data_dir().join("faces")
}

/// What favorite `handle`'s files in `faces_dir()` are called, without what they end in: the handle, in small letters. None for
/// one that can't be a Twitch channel's name (only letters, digits and underlines make a file's name here, and no more than 25
/// of them), or that Windows keeps for a device, whatever comes after its dot (`con.png` is the console).
pub fn face_name(handle: &str) -> Option<String> {
    let name = handle.to_ascii_lowercase();
    let kept = ["con", "prn", "aux", "nul"].contains(&name.as_str()) || name.len() == 4 && (name.starts_with("com") || name.starts_with("lpt")) && name.ends_with(|c: char| c.is_ascii_digit());
    ((1..=25).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_') && !kept).then_some(name)
}

/// Where favorite `handle`'s picture is kept, whether there's one there or not: `<handle>.png` in `faces_dir()`. None for a
/// handle `face_name` has no name for.
pub fn face_file(handle: &str) -> Option<PathBuf> {
    Some(faces_dir().join(format!("{}.png", face_name(handle)?)))
}

/// Favorite `handle`'s picture, if there's one now: its file. The one place the daemon, the taskbar and the settings all look
/// for it.
pub fn face(handle: &str) -> Option<PathBuf> {
    face_file(handle).filter(|file| file.is_file())
}

/// A line of tap.log, timed as daemon.log's are, so that the two can be read side by side. Not from a test: that would be a
/// line in the log of the PimpMyShell that's really running.
fn log(msg: impl AsRef<str>) {
    if cfg!(test) {
        return;
    }
    logfile::append(logfile::Log::Tap, &format!("{} [pid {}] {}", logfile::stamp(), std::process::id(), msg.as_ref()));
}

pub(crate) fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    // A panic here would abort explorer; never let poisoning escalate.
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Runs what a handler does. XAML calls a handler through an `extern "system"` function, and a panic that got back out of
/// one would end Explorer there and then. So the body of every handler goes through here (`cargo xtask check` sees that it
/// does): a panic stops here, the log says where the handler is, and the event's told that all went well.
#[track_caller]
pub(crate) fn guard(body: impl FnOnce() -> windows_core::Result<()>) -> windows_core::Result<()> {
    let at = std::panic::Location::caller();
    std::panic::catch_unwind(AssertUnwindSafe(body)).unwrap_or_else(|_| {
        log(format!("the handler at {}:{} panicked; Explorer carries on", at.file(), at.line()));
        Ok(())
    })
}

/// Has a panic say what it was in tap.log, and where. One that's caught (`guard`, `run_on_ui`, a command) is only known
/// to have happened otherwise: what a panic prints goes nowhere, inside Explorer.
fn log_panics() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| std::panic::set_hook(Box::new(|info| log(format!("panic: {}", info.to_string().replace('\n', " "))))));
}

// ---------------------------------------------------------------------------------------------
// Mirrored visual tree

pub(crate) struct Node {
    pub ty: String,
    pub name: String,
    pub parent: InstanceHandle,
    pub index: u32,
}

pub(crate) static TREE: LazyLock<Mutex<HashMap<InstanceHandle, Node>>> = LazyLock::new(Default::default);
static DIRTY: AtomicBool = AtomicBool::new(false);
/// How many times `TREE` has changed: what's worked out from it can be kept until this moves on (layout.rs's occupants).
pub(crate) static TREE_CHANGES: AtomicU64 = AtomicU64::new(0);

fn children_map(tree: &HashMap<InstanceHandle, Node>) -> HashMap<InstanceHandle, Vec<(u32, InstanceHandle)>> {
    let mut children: HashMap<InstanceHandle, Vec<(u32, InstanceHandle)>> = HashMap::new();
    for (&h, n) in tree.iter() {
        children.entry(n.parent).or_default().push((n.index, h));
    }
    for v in children.values_mut() {
        v.sort();
    }
    children
}

/// Every element reachable from a root, depth-first in child order.
pub(crate) fn dfs_order(tree: &HashMap<InstanceHandle, Node>) -> Vec<InstanceHandle> {
    let children = children_map(tree);
    let mut out = Vec::with_capacity(tree.len());
    let mut stack: Vec<InstanceHandle> = children.get(&0).into_iter().flatten().rev().map(|&(_, h)| h).collect();
    while let Some(h) = stack.pop() {
        out.push(h);
        stack.extend(children.get(&h).into_iter().flatten().rev().map(|&(_, c)| c));
    }
    out
}

pub(crate) fn render_tree(root: Option<InstanceHandle>) -> String {
    let tree = lock(&TREE);
    let children = children_map(&tree);
    let orphans = tree.values().filter(|n| n.parent != 0 && !tree.contains_key(&n.parent)).count();

    fn walk(
        out: &mut String,
        tree: &HashMap<InstanceHandle, Node>,
        children: &HashMap<InstanceHandle, Vec<(u32, InstanceHandle)>>,
        h: InstanceHandle,
        depth: usize,
    ) {
        let Some(n) = tree.get(&h) else { return };
        let _ = write!(out, "{:indent$}{}", "", n.ty, indent = depth * 2);
        if !n.name.is_empty() {
            let _ = write!(out, " #{}", n.name);
        }
        let _ = writeln!(out, "  [{:#x}]", h);
        for &(_, c) in children.get(&h).map(Vec::as_slice).unwrap_or_default() {
            walk(out, tree, children, c, depth + 1);
        }
    }

    let mut out = String::new();
    match root {
        Some(h) => walk(&mut out, &tree, &children, h, 0),
        None => {
            let _ = writeln!(out, "{} elements, {} orphans\n", tree.len(), orphans);
            for &(_, root) in children.get(&0).map(Vec::as_slice).unwrap_or_default() {
                walk(&mut out, &tree, &children, root, 0);
                out.push('\n');
            }
        }
    }
    out
}

fn start_tree_writer() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        std::thread::spawn(|| {
            while !DETACHED.load(Ordering::Acquire) {
                std::thread::sleep(Duration::from_millis(500));
                if DIRTY.swap(false, Ordering::AcqRel) {
                    let _ = std::fs::write(data_dir().join("tree.txt"), render_tree(None));
                }
                mind_the_daemon();
            }
        });
    });
}

// ---------------------------------------------------------------------------------------------
// A daemon gone quiet

/// The daemon asks for `status` every second, and its longest wait on anything is about 20 s (putting a TAP in). Hearing nothing
/// for `QUIET_TIDY`, it's gone (a crash, Task Manager): what only it would take down comes down, the cards (the clock and the tray
/// back) and the hot-mic alert. After `QUIET_RESET`, the rest, for the taskbar as Windows has it. A daemon that comes back finds
/// that in `status`, and dresses the taskbar again.
const QUIET_TIDY: Duration = Duration::from_secs(30);
const QUIET_RESET: Duration = Duration::from_secs(120);

/// What's been done about the quiet: nothing (0), tidied (1), reset (2); and whether that took anything down.
static QUIET_DONE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
static QUIET_TOOK: AtomicBool = AtomicBool::new(false);

/// Something of the daemon's is on the taskbar: set by what it sends (`commands::execute`), cleared by `reset`.
pub(crate) static DRESSED: AtomicBool = AtomicBool::new(false);

/// Milliseconds since Windows started, for timing the quiet.
pub(crate) fn ticks() -> u64 {
    unsafe { windows::Win32::System::SystemInformation::GetTickCount64() }
}

/// How much should have been done about `quiet` (0, 1 or 2, as `QUIET_DONE`).
fn quiet_due(quiet: Duration) -> u8 {
    if quiet >= QUIET_RESET {
        2
    } else if quiet >= QUIET_TIDY {
        1
    } else {
        0
    }
}

/// Every half second, on the tree writer's thread: has the daemon gone quiet?
fn mind_the_daemon() {
    let last = server::LAST_REQUEST.load(Ordering::Acquire);
    if last == 0 {
        // Nothing's been asked of this TAP yet, so nothing of anybody's is up.
        return;
    }
    let quiet = Duration::from_millis(ticks().saturating_sub(last));
    let (due, done) = (quiet_due(quiet), QUIET_DONE.load(Ordering::Acquire));
    if due == 0 {
        if done > 0 {
            QUIET_DONE.store(0, Ordering::Release);
            if QUIET_TOOK.swap(false, Ordering::AcqRel) {
                log("the daemon's talking again: it puts back what it wants");
            }
        }
        return;
    }
    if due <= done {
        return;
    }
    QUIET_DONE.store(due, Ordering::Release);
    let secs = quiet.as_secs();
    if due == 1 {
        // The cards slide out and the tray comes back, and the alert's put away: both are kept, hidden, for the next time (stage.rs).
        let tidied = run_on_ui(|ctx| {
            let (card, alert) = (toast::is_shown(), alert::is_on());
            let card = if card { toast::hide().map(|()| "cards down").unwrap_or("cards: couldn't") } else { "" };
            let alert = if alert { alert::off(ctx).map(|_| "hot-mic alert off").unwrap_or("hot-mic alert: couldn't") } else { "" };
            [card, alert].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ")
        });
        match tidied {
            Ok(done) if done.is_empty() => {}
            Ok(done) => {
                QUIET_TOOK.store(true, Ordering::Release);
                log(format!("nothing from the daemon for {secs} s: {done}, the tray back"));
            }
            Err(e) => log(format!("nothing from the daemon for {secs} s, and the taskbar's thread wouldn't tidy up: {e}")),
        }
    } else if DRESSED.load(Ordering::Acquire) {
        match run_on_ui(reset) {
            Ok(r) => {
                QUIET_TOOK.store(true, Ordering::Release);
                log(format!("nothing from the daemon for {secs} s: the taskbar's as Windows has it until it's back ({r})"));
            }
            Err(e) => log(format!("nothing from the daemon for {secs} s, and the taskbar's thread wouldn't reset: {e}")),
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Live context, shared with the command server

/// COM pointers from windows-rs `#[interface]` aren't `Send`; these are free-threaded in practice.
struct SendPtr<T>(T);
unsafe impl<T> Send for SendPtr<T> {}
impl<T> SendPtr<T> {
    /// Method call so closures capture the whole wrapper, not its (non-Send) fields.
    fn get(self) -> T {
        self.0
    }
}

pub(crate) struct Ctx {
    pub service: IVisualTreeService3,
    #[allow(dead_code)]
    pub diag: IXamlDiagnostics,
    callback: IVisualTreeServiceCallback2,
    pub(crate) dispatcher: CoreDispatcher,
}
unsafe impl Send for Ctx {}
unsafe impl Sync for Ctx {}

pub(crate) static CTX: OnceLock<Ctx> = OnceLock::new();
pub(crate) static DETACHED: AtomicBool = AtomicBool::new(false);

thread_local! {
    /// Set while a dispatched job runs, so nested run_on_ui calls (a `batch`) run inline instead
    /// of waiting on themselves.
    static ON_UI: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// How long a job waits for the UI thread to run it. After that it never runs: what asked has been told it failed, and may since
/// have asked again, or given up on this TAP.
const UI_WAIT: Duration = Duration::from_secs(5);

/// Run `f` on the XAML UI thread and wait for its result, up to UI_WAIT.
pub(crate) fn run_on_ui<R: Send + 'static>(f: impl FnOnce(&Ctx) -> R + Send + 'static) -> Result<R, String> {
    let ctx = CTX.get().ok_or("TAP not initialised yet")?;
    if ON_UI.get() {
        return std::panic::catch_unwind(AssertUnwindSafe(|| f(ctx))).map_err(|_| "panicked on UI thread".to_string());
    }
    let (tx, rx) = mpsc::channel::<Result<R, String>>();
    // Shared with the handler, so that a wait that gives up can take the job back: the handler then finds nothing to run, rather
    // than a burst of stale jobs running on the UI thread once it's free again.
    let job = Arc::new(Mutex::new(Some((f, tx))));
    let queued = job.clone();
    let handler = DispatchedHandler::new(move || crate::guard(|| {
        if let (Some((f, tx)), Some(ctx)) = (lock(&queued).take(), CTX.get()) {
            // A panic unwinding into XAML would take explorer down with it.
            ON_UI.set(true);
            let r = std::panic::catch_unwind(AssertUnwindSafe(|| f(ctx))).map_err(|_| "panicked on UI thread".to_string());
            ON_UI.set(false);
            let _ = tx.send(r);
        }
        Ok(())
    }));
    ctx.dispatcher.RunAsync(CoreDispatcherPriority::Normal, &handler).map_err(|e| format!("RunAsync: {e}"))?;
    match rx.recv_timeout(UI_WAIT) {
        Ok(r) => r,
        Err(_) => {
            // Taken back (and dropped here, on the thread that made it), unless the UI thread has just started on it: then it
            // runs to its end, as nothing can stop it partway, and its result goes nowhere.
            let started = lock(&job).take().is_none();
            if started && let Ok(r) = rx.try_recv() {
                return r;
            }
            Err(format!("UI thread didn't run the command within {}s{}", UI_WAIT.as_secs(), if started { " (it started just as the wait ended)" } else { "; it won't run now" }))
        }
    }
}

/// A build's fingerprint: FNV-1a (64-bit) of its TAP DLL's bytes, in hex. The daemon compares the one the TAP in explorer
/// reports (`status` ... `build=`) with its own `pms_tap.dll`'s: an update replaces the files, but explorer keeps the
/// TAP it loaded, which may not speak the new daemon's protocol.
pub fn build_of(dll: &std::path::Path) -> Option<String> {
    let bytes = std::fs::read(dll).ok()?;
    let hash = bytes.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, &b| (h ^ b as u64).wrapping_mul(0x0000_0100_0000_01b3));
    Some(format!("{hash:016x}"))
}

/// This TAP's build (`build_of` its own DLL file, a copy of the `pms_tap.dll` it was injected from).
pub(crate) static BUILD: LazyLock<String> = LazyLock::new(|| {
    use windows::Win32::Foundation::HMODULE;
    use windows::Win32::System::LibraryLoader::{
        GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, GetModuleFileNameW, GetModuleHandleExW,
    };
    let path = unsafe {
        let mut module = HMODULE::default();
        let flags = GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT;
        GetModuleHandleExW(flags, PCWSTR(&BUILD as *const _ as *const u16), &mut module).ok().map(|()| {
            let mut buf = [0u16; 1024];
            let n = GetModuleFileNameW(Some(module), &mut buf) as usize;
            PathBuf::from(String::from_utf16_lossy(&buf[..n]))
        })
    };
    path.as_deref().and_then(build_of).unwrap_or_else(|| "unknown".into())
});

/// Identifies this loaded copy, so a client can tell a re-injected TAP from the one it configured.
pub(crate) static TAP_ID: LazyLock<String> = LazyLock::new(|| {
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    format!("{}-{:x}", std::process::id(), t.as_millis())
});

/// Take down everything we put in the taskbar, best effort: after a taskbar rebuild the old
/// elements are already gone and individual steps fail, but all our references get dropped.
/// UI thread only.
pub(crate) fn reset(ctx: &Ctx) -> String {
    layout::stop_tracking();
    let steps = [
        ("meters", meters::command(ctx, &["clear".to_string()])),
        ("toast", toast::off()),
        ("tooltips", { tooltip::off(); Ok("off".into()) }),
        ("alert", alert::tear_down(ctx)),
        ("ripple", ripple::off(ctx).map(|()| "ripple off".into())),
        ("buttonglow", glow::off(ctx)),
        ("backdrop", backdrop::disable(ctx)),
    ];
    stage::forget();
    DRESSED.store(false, Ordering::Release);
    steps.into_iter().map(|(what, r)| format!("{what}: {}", r.unwrap_or_else(|e| format!("error: {e}")))).collect::<Vec<_>>().join("; ")
}

pub(crate) fn detach() -> Result<String, String> {
    let ctx = CTX.get().ok_or("TAP not initialised yet")?;
    if DETACHED.load(Ordering::Acquire) {
        return Ok("already detached".into());
    }
    // Undo what lives on the UI thread while our tree mirror still resolves names.
    let teardown = run_on_ui(|ctx| {
        let done = reset(ctx);
        meters::drop_spare_bars();
        stage::drop_spares();
        backdrop::forget();
        done
    });
    DETACHED.store(true, Ordering::Release);
    log(match &teardown { Ok(s) => format!("detaching: {s}"), Err(e) => format!("detaching: error: {e}") });
    let hr = unsafe { ctx.service.UnadviseVisualTreeChange(ctx.callback.as_raw()) };
    lock(&TREE).clear();
    TREE_CHANGES.fetch_add(1, Ordering::Release);
    log(format!("detached (Unadvise -> {hr:?})"));
    Ok(format!("detached (Unadvise -> {hr:?}); this TAP copy stays loaded but inert"))
}

// ---------------------------------------------------------------------------------------------
// The TAP object

#[implement(IObjectWithSite, IVisualTreeServiceCallback2)]
struct Tap {
    site: Mutex<Option<IUnknown>>,
}

impl IObjectWithSite_Impl for Tap_Impl {
    fn SetSite(&self, site: Ref<IUnknown>) -> windows_core::Result<()> {
        let Some(site) = site.as_ref() else {
            log("let go of Explorer's XAML (SetSite(null))");
            *lock(&self.site) = None;
            return Ok(());
        };
        log_panics();
        log("attached to Explorer's XAML (SetSite)");
        let service: IVisualTreeService3 = site.cast()?;
        let diag: IXamlDiagnostics = site.cast()?;
        *lock(&self.site) = Some(site.clone());
        start_tree_writer();

        // AdviseVisualTreeChange synchronously replays the whole existing tree through our
        // callback on the UI thread; calling it from SetSite (also on the UI thread) deadlocks.
        let callback: IVisualTreeServiceCallback2 = self.to_interface();
        let args = SendPtr((service, callback, diag));
        std::thread::spawn(move || {
            let (service, callback, diag) = args.get();
            let hr = unsafe { service.AdviseVisualTreeChange(callback.as_raw()) };
            log(format!("watching the taskbar's visual tree (AdviseVisualTreeChange -> {hr:?})"));
            let dispatcher = (|| {
                let mut d = None;
                unsafe { diag.GetDispatcher(&mut d).ok()? };
                d.ok_or(windows_core::Error::from(E_FAIL))?.cast::<CoreDispatcher>()
            })();
            match dispatcher {
                Ok(dispatcher) => {
                    let _ = CTX.set(Ctx { service, diag, callback, dispatcher });
                    server::start();
                }
                Err(e) => log(format!("couldn't get the taskbar's UI thread (CoreDispatcher): {e}")),
            }
        });
        Ok(())
    }

    fn GetSite(&self, riid: *const GUID, ppvsite: *mut *mut c_void) -> windows_core::Result<()> {
        match &*lock(&self.site) {
            Some(site) => unsafe { site.query(riid, ppvsite).ok() },
            None => {
                unsafe { *ppvsite = std::ptr::null_mut() };
                Err(E_FAIL.into())
            }
        }
    }
}

impl IVisualTreeServiceCallback_Impl for Tap_Impl {
    unsafe fn OnVisualTreeChange(
        &self,
        relation: ParentChildRelation,
        element: VisualElement,
        mutation_type: VisualMutationType,
    ) -> HRESULT {
        if DETACHED.load(Ordering::Acquire) {
            return S_OK;
        }
        let mut tree = lock(&TREE);
        if mutation_type == VisualMutationType::Add {
            tree.insert(
                element.Handle,
                Node {
                    ty: element.Type.to_string(),
                    name: element.Name.to_string(),
                    parent: relation.Parent,
                    index: relation.ChildIndex,
                },
            );
        } else {
            tree.remove(&element.Handle);
        }
        TREE_CHANGES.fetch_add(1, Ordering::Release);
        DIRTY.store(true, Ordering::Release);
        S_OK
    }
}

impl IVisualTreeServiceCallback2_Impl for Tap_Impl {
    unsafe fn OnElementStateChanged(&self, _: InstanceHandle, _: VisualElementState, _: PCWSTR) -> HRESULT {
        S_OK
    }
}

// ---------------------------------------------------------------------------------------------
// COM server plumbing

#[implement(IClassFactory)]
struct Factory;

impl IClassFactory_Impl for Factory_Impl {
    fn CreateInstance(
        &self,
        outer: Ref<IUnknown>,
        riid: *const GUID,
        ppv: *mut *mut c_void,
    ) -> windows_core::Result<()> {
        unsafe { *ppv = std::ptr::null_mut() };
        if outer.is_some() {
            return Err(CLASS_E_NOAGGREGATION.into());
        }
        let tap: IUnknown = Tap { site: Mutex::new(None) }.into();
        unsafe { tap.query(riid, ppv).ok() }
    }

    fn LockServer(&self, _: BOOL) -> windows_core::Result<()> {
        Ok(())
    }
}

/// The DLL's `DllGetClassObject` (pms-tap/dll): the factory XAML makes the TAP with.
///
/// # Safety
/// The pointers are as COM hands them over: two GUIDs to read, and somewhere to put an interface.
pub unsafe fn class_object(rclsid: *const GUID, riid: *const GUID, ppv: *mut *mut c_void) -> HRESULT {
    unsafe {
        *ppv = std::ptr::null_mut();
        if *rclsid != CLSID_PMS_TAP {
            return CLASS_E_CLASSNOTAVAILABLE;
        }
        let factory: IClassFactory = Factory.into();
        factory.query(riid, ppv)
    }
}

/// The DLL's `DllCanUnloadNow`.
pub fn can_unload_now() -> HRESULT {
    // We leave threads running inside explorer; never let COM unload us.
    S_FALSE
}

/// The shell is in light mode: our "ink" (white text, tracks, separators) turns dark.
pub(crate) static LIGHT: AtomicBool = AtomicBool::new(false);

/// Pure white (any alpha) is ink: near-black in light mode. Other colors are left alone.
pub(crate) fn themed(c: windows::UI::Color) -> windows::UI::Color {
    if LIGHT.load(Ordering::Relaxed) && (c.R, c.G, c.B) == (0xFF, 0xFF, 0xFF) {
        windows::UI::Color { R: 0x1C, G: 0x1C, B: 0x1C, ..c }
    } else {
        c
    }
}

#[cfg(test)]
mod guard_tests {
    use super::*;

    #[test]
    fn a_favorites_picture_is_named_for_its_handle_and_nothing_else() {
        assert_eq!(face_name("crab_99").as_deref(), Some("crab_99"));
        assert_eq!(face_name("Crab").as_deref(), Some("crab"), "in small letters, however it was written");
        for bad in ["", "a b", "a.b", "..", r"..\x", "a/b", "c:", "a*", "caf\u{e9}", "a\0", &"a".repeat(26)] {
            assert_eq!(face_name(bad), None, "{bad:?}");
        }
        // Names Windows keeps for devices, whatever follows their dot.
        for kept in ["con", "NUL", "aux", "prn", "com1", "lpt9", "COM0"] {
            assert_eq!(face_name(kept), None, "{kept}");
        }
        assert!(face_name("console").is_some() && face_name("com10").is_some() && face_name("comx").is_some());
        let file = face_file("Crab").unwrap();
        assert!(file.ends_with(r"PimpMyShell\faces\crab.png"), "{}", file.display());
        assert_eq!(file.parent(), Some(faces_dir().as_path()), "straight in the folder, never under or beside it");
        assert_eq!((face_file(r"..\crab"), face(r"..\crab"), face("con")), (None, None, None));
    }

    #[test]
    fn a_quiet_daemon_is_tidied_after_then_reset_after() {
        let s = Duration::from_secs;
        assert_eq!([s(0), s(29), s(30), s(119), s(120), s(3600)].map(quiet_due), [0, 0, 1, 1, 2, 2]);
    }

    #[test]
    fn a_handler_that_panics_tells_xaml_all_went_well() {
        assert!(guard(|| panic!("as a handler might")).is_ok(), "the panic stops here");
        assert!(guard(|| Err(E_FAIL.into())).is_err(), "an error is still the handler's own to give");
        assert!(guard(|| Ok(())).is_ok());
    }
}
