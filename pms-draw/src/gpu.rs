//! What everything the daemon draws on the graphics card shares: solid's 3D there (gpu3d.rs: P&D's studio and PTV's feed) and a
//! feed's composite signal (feed/composite/gpu.rs).
//!
//! - **The device** is never one of their own: it's the one the sets and the feed's surface present with (straight.rs's `held`),
//!   drawn on only while that's there. Nothing waits on the graphics card with its lock held, which would hold every set's present
//!   up behind it: the work's handed over, the lock let go, a fence (or an event query, where there are no fences) waited on
//!   (`Wait`), and what was made mapped without waiting (`mapped`).
//! - **A renderer's hold on it** (`Life`): whether the device there is is one to draw on (a software one, Windows' Basic Render
//!   Driver, as on a PC with no graphics card or a remote session given none, is refused; a remote session given a real one draws on
//!   it), its shaders, what it makes on the device (made again on a new one, the last one lost), and, for a while after anything
//!   fails (a minute, then twice as long each time, up to an hour), the processor's turn to draw. Each is said in the log, once.
//! - **Shaders** are compiled the first time they're wanted, on a thread of their own, by Windows' own compiler (d3dcompiler_47.dll,
//!   loaded only for that and let go after), and kept compiled in the folder the program it draws in gives it (lib.rs's `Host`:
//!   pms's is the studio's, `studio\shaders` in its data folder), named for their source, their stages and the compiler's version,
//!   as the PIMPBOX's boot animation keeps its own: compiled once a version. What's read from there that the device won't have
//!   (damaged since, or cut short) goes, and they're compiled again. What's compiled, or read from there, is kept in the process
//!   too, for its life (`COMPILED`, ~150 KB for all three): a renderer made again (the card opened again) makes its things on the
//!   device at once, and draws there from its first picture. What it makes on a device goes with it, and with the device.
//!
//! `PMS_SOLID=cpu` has the processor draw it all, always, for comparing.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{CloseHandle, FreeLibrary, HANDLE, WAIT_OBJECT_0};
use windows::Win32::Graphics::Direct3D::{D3D_FEATURE_LEVEL_10_0, ID3DBlob};
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT, DXGI_SAMPLE_DESC};
use windows::Win32::Graphics::Dxgi::{DXGI_ADAPTER_FLAG_SOFTWARE, IDXGIAdapter1, IDXGIDevice};
use windows_core::{Interface, PCSTR};

use crate::straight::Gpu;

/// How long the processor draws after something's failed, at first and at most.
const BACKOFF: Duration = Duration::from_secs(60);
const BACKOFF_MOST: Duration = Duration::from_secs(3600);

// --- A renderer's hold on the graphics card -----------------------------------------------------------------------------------

/// What a renderer makes on a device to draw with: everything, made again on another.
pub trait OnCard: Sized {
    /// Its things made on `gpu`, its shaders being `blobs` (the bytecode of each of its stages, in their order).
    fn make(gpu: Arc<Gpu>, blobs: &[Vec<u8>]) -> Result<Self, String>;

    fn gpu(&self) -> &Arc<Gpu>;

    /// How much of the graphics card's memory it holds, in bytes: near enough (the driver's own padding aside).
    fn memory(&self) -> usize;
}

/// A renderer's shaders: their source, each stage's entry point and what it's compiled for, and their name (for the log, and the
/// file they're kept in).
pub struct Shaders {
    pub name: &'static str,
    pub source: String,
    pub stages: &'static [(&'static str, &'static str)],
}

/// The bytecode of each stage.
type Blobs = Arc<Vec<Vec<u8>>>;

/// Every renderer's shaders compiled (or read from where they're kept) since the process started, by what they were compiled from,
/// and whether they were read from there.
static COMPILED: Mutex<Vec<(u64, Blobs, bool)>> = Mutex::new(Vec::new());

/// The shaders compiled from what `key` says, if they have been, and whether they were read from where they're kept.
fn compiled_already(key: u64) -> Option<(Blobs, bool)> {
    COMPILED.lock().ok()?.iter().find(|(k, ..)| *k == key).map(|(_, b, read)| (b.clone(), *read))
}

/// The process's shaders compiled from what `key` says are `blobs` from now: in the place of any it had (read from where they're
/// kept, which the device wouldn't have), unless these were read from there too.
fn compiled_now(key: u64, blobs: &Blobs, read: bool) {
    if let Ok(mut all) = COMPILED.lock() {
        if !read {
            all.retain(|(k, ..)| *k != key);
        }
        if !all.iter().any(|(k, ..)| *k == key) {
            all.push((key, blobs.clone(), read));
        }
    }
}

/// The process forgets `blobs`, the shaders compiled from what `key` says, if they're what it has: they're compiled again.
fn forget_compiled(key: u64, blobs: &Blobs) {
    if let Ok(mut all) = COMPILED.lock() {
        all.retain(|(k, b, _)| *k != key || !Arc::ptr_eq(b, blobs));
    }
}

/// A renderer's hold on the graphics card: whether it can draw there now, and what it's made on the device to draw with (`D`).
/// Whatever it holds of the device goes when this does.
pub struct Life<D> {
    /// What it draws, and how, as the log says it: "the feed's studio", "drawn".
    who: &'static str,
    verb: &'static str,
    shaders: Shaders,
    /// Where its shaders are kept compiled (none: nowhere, as in a test), and what they're known by in the process.
    kept: Option<PathBuf>,
    key: u64,
    compiling: Option<Receiver<Result<(Blobs, bool), String>>>,
    /// What was read from where its shaders are kept, the device wouldn't have: they're to be compiled again, not read.
    afresh: bool,
    /// Its shaders wouldn't compile: the processor's to draw, for good.
    broken: bool,
    made: Option<D>,
    /// A device it can't draw on (a software one), said once.
    unusable: Weak<Gpu>,
    retry_at: Option<Instant>,
    backoff: Duration,
    /// What it's said in the log already, of what's the same each time.
    said: Vec<&'static str>,
    /// The device to draw on, where a test gives it one: never straight.rs's then.
    #[cfg(any(test, feature = "testing"))]
    given: Option<Arc<Gpu>>,
}

impl<D: OnCard> Life<D> {
    /// One for `who` (`verb`: what's done to it), drawing with `shaders`, kept compiled in the folder the program gives (lib.rs's
    /// `Host`; in a test, nowhere).
    pub fn new(who: &'static str, verb: &'static str, shaders: Shaders) -> Life<D> {
        Life::kept_in(who, verb, shaders, crate::shaders_kept())
    }

    /// One whose shaders are kept compiled in `kept` (none: nowhere).
    pub fn kept_in(who: &'static str, verb: &'static str, shaders: Shaders, kept: Option<PathBuf>) -> Life<D> {
        let mut said = format!("{}\0{}\0{}", shaders.name, shaders.source, kept.as_deref().map(|k| k.to_string_lossy().to_string()).unwrap_or_default());
        for (entry, target) in shaders.stages {
            said += &format!("\0{entry} {target}");
        }
        let key = said.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
        Life { who, verb, shaders, kept, key, compiling: None, afresh: false, broken: false, made: None, unusable: Weak::new(), retry_at: None, backoff: BACKOFF, said: Vec::new(), #[cfg(any(test, feature = "testing"))] given: None }
    }

    /// Whether it can draw now: the device there is is one it can draw on, its shaders are compiled, and nothing's failed lately.
    /// Whatever it needs that isn't so is seen to (shaders begun, a new device's things made) for a later picture.
    pub fn ready(&mut self) -> bool {
        if forced_cpu() {
            return false;
        }
        let Some(gpu) = self.device() else {
            // No device (no surface, or none just now): nothing of one's kept.
            self.made = None;
            return false;
        };
        if self.made.as_ref().is_some_and(|d| !Arc::ptr_eq(d.gpu(), &gpu)) {
            // Another device (the last one was lost): everything's made again on this one.
            self.made = None;
        }
        if self.made.is_some() {
            return true;
        }
        if self.broken || self.backing_off() || Weak::ptr_eq(&self.unusable, &Arc::downgrade(&gpu)) {
            return false;
        }
        #[cfg(any(test, feature = "testing"))]
        let checked = if self.given.is_some() { Ok("a test's device".to_string()) } else { usable(&gpu) };
        #[cfg(not(any(test, feature = "testing")))]
        let checked = usable(&gpu);
        let level = match checked {
            Ok(level) => level,
            Err(why) => {
                crate::log(format!("TV: {} is {} by the processor: {why}", self.who, self.verb));
                self.unusable = Arc::downgrade(&gpu);
                return false;
            }
        };
        let Some((blobs, read)) = self.shaders() else { return false };
        let device = gpu.clone();
        match D::make(gpu, &blobs) {
            Ok(made) => {
                let mb = made.memory() as f64 / 1e6;
                let holds = if mb > 0.0 { format!(", which holds {mb:.1} MB of its memory for it") } else { String::new() };
                crate::log(format!("TV: {} is {} by the graphics card ({level}){holds}", self.who, self.verb));
                self.made = Some(made);
                true
            }
            // What was kept may not be what was compiled (damaged since, or cut short as it was written): with the device still
            // there, the kept file goes and they're compiled again, at once, and that's kept instead. Once: what's compiled afresh
            // and still won't do fails as anything else does.
            Err(e) if read && unsafe { device.device().GetDeviceRemovedReason() }.is_ok() => {
                crate::log(format!("TV: {}: the device wouldn't have its shaders as they were kept ({e}): they're compiled again", self.who));
                forget_compiled(self.key, &blobs);
                self.afresh = true;
                false
            }
            Err(e) => {
                self.fail(&e);
                false
            }
        }
    }

    /// What it's made on the device, if it has.
    pub fn made(&mut self) -> Option<&mut D> {
        self.made.as_mut()
    }

    pub fn made_ref(&self) -> Option<&D> {
        self.made.as_ref()
    }

    /// Lets go of everything it's made on the device (not its shaders, which the process keeps): made again when it's next ready.
    pub fn let_go(&mut self) {
        self.made = None;
    }

    /// Something's gone wrong with the graphics card: the processor draws for a while, longer each time, and the device is told if
    /// it's gone.
    pub fn fail(&mut self, why: &str) {
        if let Some(made) = self.made.take()
            && unsafe { made.gpu().device().GetDeviceRemovedReason() }.is_err()
        {
            made.gpu().lose();
        }
        crate::log(format!("TV: {} is {} by the processor for {} min: {why}", self.who, self.verb, self.backoff.as_secs() / 60));
        self.retry_at = Some(Instant::now() + self.backoff);
        self.backoff = (self.backoff * 2).min(BACKOFF_MOST);
    }

    /// Whether it's the processor's to draw for a while yet, something having failed.
    pub fn backing_off(&self) -> bool {
        self.retry_at.is_some_and(|at| Instant::now() < at)
    }

    /// Says `what` in the log, if it hasn't said `kind` of thing before (and only then are its words put together).
    pub fn say(&mut self, kind: &'static str, what: impl FnOnce() -> String) {
        if !self.said.contains(&kind) {
            self.said.push(kind);
            crate::log(what());
        }
    }

    /// What it draws, as the log says it.
    pub fn who(&self) -> &'static str {
        self.who
    }

    /// The device to draw on: the sets' and the feed's, while there is one. In a test, only the device the test gives it
    /// (`give_device`, or `give` for this thread), never one another test has made.
    fn device(&self) -> Option<Arc<Gpu>> {
        #[cfg(any(test, feature = "testing"))]
        if crate::trying() {
            return self.given.clone().or_else(given);
        }
        crate::straight::held()
    }

    /// Its shaders, compiled, if they are (in this process, by any renderer of the same shaders), and whether they were read from
    /// where they're kept: begun on a thread of their own if they aren't, and taken when they come.
    fn shaders(&mut self) -> Option<(Blobs, bool)> {
        if let Some(compiled) = compiled_already(self.key) {
            self.compiling = None;
            return Some(compiled);
        }
        match &self.compiling {
            None => {
                let (tx, rx) = std::sync::mpsc::channel();
                let (name, source, stages, kept, key, afresh) = (self.shaders.name, self.shaders.source.clone(), self.shaders.stages, self.kept.clone(), self.key, self.afresh);
                let began = std::thread::Builder::new().name("pms-shaders".into()).spawn(move || {
                    // Kept for the process's life even if what asked for them has gone meanwhile (the card closed): the next has them.
                    let made = kept_or_compiled(&source, name, kept.as_deref(), stages, afresh).map(|(blobs, read)| {
                        let blobs = Arc::new(blobs);
                        compiled_now(key, &blobs, read);
                        (blobs, read)
                    });
                    let _ = tx.send(made);
                });
                match began {
                    Ok(_) => (self.compiling, self.afresh) = (Some(rx), false),
                    Err(e) => self.fail(&format!("no thread to compile its shaders on: {e}")),
                }
                None
            }
            Some(rx) => match rx.try_recv() {
                Ok(Ok(compiled)) => {
                    self.compiling = None;
                    Some(compiled)
                }
                Ok(Err(e)) => {
                    crate::log(format!("TV: {} is {} by the processor: its shaders didn't compile: {e}", self.who, self.verb));
                    (self.compiling, self.broken) = (None, true);
                    None
                }
                Err(TryRecvError::Disconnected) => {
                    self.compiling = None;
                    self.fail("its shaders' thread went");
                    None
                }
                Err(TryRecvError::Empty) => None,
            },
        }
    }
}

#[cfg(any(test, feature = "testing"))]
impl<D: OnCard> Life<D> {
    /// It draws on `gpu` (a test's) from now, never on straight.rs's.
    pub fn give_device(&mut self, gpu: Option<Arc<Gpu>>) {
        self.given = gpu;
    }

    /// Ready to draw, waiting for its shaders as long as they take (two minutes at most): whether it is.
    pub fn settle(&mut self) -> bool {
        let began = Instant::now();
        while !self.ready() && !self.broken && self.retry_at.is_none() && began.elapsed() < Duration::from_secs(120) {
            std::thread::sleep(Duration::from_millis(5));
        }
        self.made.is_some()
    }
}

#[cfg(any(test, feature = "testing"))]
thread_local! {
    static GIVEN: std::cell::RefCell<Option<Arc<Gpu>>> = const { std::cell::RefCell::new(None) };
}

/// The device every renderer made on this thread draws on from now (none: the processor draws), for a test or a bench: as the
/// feeds' thread has straight.rs's, checked as that is.
#[cfg(any(test, feature = "testing"))]
pub fn give(gpu: Option<Arc<Gpu>>) {
    GIVEN.with(|g| *g.borrow_mut() = gpu);
}

/// The device `give` gave this thread.
#[cfg(any(test, feature = "testing"))]
pub fn given() -> Option<Arc<Gpu>> {
    GIVEN.with(|g| g.borrow().clone())
}

/// Whether `PMS_SOLID=cpu` has the processor draw everything, for comparing.
pub fn forced_cpu() -> bool {
    static CPU: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| std::env::var("PMS_SOLID").is_ok_and(|v| v.eq_ignore_ascii_case("cpu")));
    *CPU
}

/// Whether anything may be drawn on `gpu`: its feature level, if so; why not, if not.
pub fn usable(gpu: &Gpu) -> Result<String, String> {
    // A remote session isn't refused for being one: one given a real graphics card draws on it, and one given none has only the
    // Basic Render Driver, refused below.
    let level = unsafe { gpu.device().GetFeatureLevel() };
    if level.0 < D3D_FEATURE_LEVEL_10_0.0 {
        return Err(format!("its graphics card is Direct3D {:x} only", level.0));
    }
    let adapter: IDXGIAdapter1 = unsafe { gpu.device().cast::<IDXGIDevice>().and_then(|d| d.GetAdapter()).and_then(|a| a.cast()) }.map_err(|e| format!("its adapter: {e}"))?;
    let desc = unsafe { adapter.GetDesc1() }.map_err(|e| format!("its adapter: {e}"))?;
    // Windows' Basic Render Driver (WARP behind a hardware device's name) says it's software; its ids say so too.
    if desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 || (desc.VendorId, desc.DeviceId) == (0x1414, 0x8c) {
        return Err("the device is a software one (Windows' Basic Render Driver)".into());
    }
    Ok(format!("feature level {}_{}", level.0 >> 12, (level.0 >> 8) & 0xF))
}

// --- Shaders ------------------------------------------------------------------------------------------------------------------

/// D3DCOMPILE_IEEE_STRICTNESS: their arithmetic as the processor's is, as far as a graphics card has it.
const STRICT: u32 = 1 << 13;

/// The compiler's version, for the name its shaders are kept under: another compiler, other bytecode.
fn compiler_version() -> String {
    use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VS_FIXEDFILEINFO, VerQueryValueW};
    use windows::Win32::System::SystemInformation::GetSystemDirectoryW;
    let mut dir = [0u16; 260];
    let n = unsafe { GetSystemDirectoryW(Some(&mut dir)) } as usize;
    let path = windows_core::HSTRING::from(format!("{}\\d3dcompiler_47.dll", String::from_utf16_lossy(&dir[..n.min(dir.len())])));
    let size = unsafe { GetFileVersionInfoSizeW(&path, None) };
    if size == 0 {
        return "unknown".into();
    }
    let mut data = vec![0u8; size as usize];
    if unsafe { GetFileVersionInfoW(&path, None, size, data.as_mut_ptr().cast()) }.is_err() {
        return "unknown".into();
    }
    let (mut info, mut len) = (std::ptr::null_mut(), 0u32);
    if !unsafe { VerQueryValueW(data.as_ptr().cast(), &windows_core::HSTRING::from("\\"), &mut info, &mut len) }.as_bool() || (len as usize) < size_of::<VS_FIXEDFILEINFO>() {
        return "unknown".into();
    }
    let info = unsafe { &*info.cast::<VS_FIXEDFILEINFO>() };
    format!("{}.{}.{}.{}", info.dwFileVersionMS >> 16, info.dwFileVersionMS & 0xFFFF, info.dwFileVersionLS >> 16, info.dwFileVersionLS & 0xFFFF)
}

/// Where shaders compiled from `source`, each of `stages`, are kept in `kept`: a name that's its own, its stages', and the
/// compiler's, and how it compiles.
fn kept_as(source: &str, name: &str, kept: &Path, stages: &[(&str, &str)]) -> PathBuf {
    // FNV-1a: the same name for the same shader, stages and compiler, every time, on every machine.
    let mut said = format!("{source}\0{}\0{STRICT}", compiler_version());
    for (entry, target) in stages {
        said += &format!("\0{entry} {target}");
    }
    let hash = said.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
    kept.join(format!("{name}-{hash:016x}.bin"))
}

/// Whether `called` is one of `name`'s kept files, whatever version it's of: `<name>-<16 hex>.bin`, or one being written
/// (`.<pid>-writing`); not another's whose name begins with this one's (`skate-light`'s, to `skate`).
fn kept_by(called: &str, name: &str) -> bool {
    let Some((hash, tail)) = called.strip_prefix(name).and_then(|rest| rest.strip_prefix('-')).and_then(|rest| rest.split_once('.')) else { return false };
    let pid = |p: &str| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit());
    hash.len() == 16 && hash.bytes().all(|b| b.is_ascii_hexdigit()) && (tail == "bin" || tail.strip_suffix("-writing").is_some_and(pid))
}

/// What a kept file starts with: what it is, and how it's laid out.
const KEPT_MAGIC: &[u8; 8] = b"pms3d-1\0";

/// `source`'s shaders, one for each of `stages` (its entry point and what it's compiled for), named `name`: from where they're
/// kept, if they're there, or compiled, and kept there. `afresh`: what's kept there the device wouldn't have, so it goes first, and
/// they're compiled.
pub fn kept_shaders(source: &str, name: &str, kept: Option<&Path>, stages: &[(&str, &str)], afresh: bool) -> Result<Vec<Vec<u8>>, String> {
    kept_or_compiled(source, name, kept, stages, afresh).map(|(blobs, _)| blobs)
}

/// The same, and whether they were read from where they're kept (not compiled).
fn kept_or_compiled(source: &str, name: &str, kept: Option<&Path>, stages: &[(&str, &str)], afresh: bool) -> Result<(Vec<Vec<u8>>, bool), String> {
    let file = kept.map(|kept| kept_as(source, name, kept, stages));
    if let Some(file) = &file {
        if afresh {
            // By its own name, and nothing else: whatever comes of compiling, it's never read again.
            let _ = std::fs::remove_file(file);
        } else if let Ok(bytes) = std::fs::read(file)
            && let Some(blobs) = unkept(&bytes, stages.len())
        {
            return Ok((blobs, true));
        }
    }
    let began = Instant::now();
    let blobs = compiled(source, stages)?;
    crate::log(format!("TV: {name}'s shaders compiled in {} ms", began.elapsed().as_millis()));
    // Kept for next time, if it can be: it's only time that's lost if it can't. Written whole under another name, and only then
    // given its own: it's never there half written.
    if let (Some(kept), Some(file)) = (kept, &file)
        && std::fs::create_dir_all(kept).is_ok()
    {
        let mut bytes = KEPT_MAGIC.to_vec();
        for blob in &blobs {
            bytes.extend_from_slice(&(blob.len() as u32).to_le_bytes());
            bytes.extend_from_slice(blob);
        }
        let writing = file.with_extension(format!("{}-writing", std::process::id()));
        if std::fs::write(&writing, &bytes).and_then(|()| std::fs::rename(&writing, file)).is_err() {
            let _ = std::fs::remove_file(&writing);
        }
        // What an earlier version kept goes, as it won't be wanted again: this one's own files, by name, and nothing else there.
        for entry in std::fs::read_dir(kept).into_iter().flatten().flatten() {
            let ours = kept_by(&entry.file_name().to_string_lossy(), name);
            if ours && entry.path() != *file && entry.file_type().is_ok_and(|t| t.is_file()) {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
    Ok((blobs, false))
}

/// The `count` shaders in a kept file, if it's whole.
fn unkept(bytes: &[u8], count: usize) -> Option<Vec<Vec<u8>>> {
    let mut rest = bytes.strip_prefix(KEPT_MAGIC)?;
    let mut out = vec![Vec::new(); count];
    for blob in &mut out {
        let (len, after) = rest.split_first_chunk::<4>()?;
        let len = u32::from_le_bytes(*len) as usize;
        if len == 0 || after.len() < len {
            return None;
        }
        *blob = after[..len].to_vec();
        rest = &after[len..];
    }
    rest.is_empty().then_some(out)
}

/// D3DCompile, as d3dcompiler_47.dll has it.
type Compile = unsafe extern "system" fn(*const core::ffi::c_void, usize, PCSTR, *const core::ffi::c_void, *mut core::ffi::c_void, PCSTR, PCSTR, u32, u32, *mut Option<ID3DBlob>, *mut Option<ID3DBlob>) -> windows_core::HRESULT;

/// `source` compiled, each of `stages`: by Windows' own compiler, loaded for this and let go after.
fn compiled(source: &str, stages: &[(&str, &str)]) -> Result<Vec<Vec<u8>>, String> {
    use windows::Win32::System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW};
    let lib = unsafe { LoadLibraryExW(windows_core::w!("d3dcompiler_47.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32) }.map_err(|e| format!("no shader compiler: {e}"))?;
    let made = (|| -> Result<Vec<Vec<u8>>, String> {
        let found = unsafe { GetProcAddress(lib, windows_core::s!("D3DCompile")) }.ok_or("the shader compiler has no D3DCompile")?;
        // SAFETY: D3DCompile is this, as d3dcompiler.h declares it.
        let compile: Compile = unsafe { std::mem::transmute::<unsafe extern "system" fn() -> isize, Compile>(found) };
        let one = |(entry, target): &(&str, &str)| -> Result<Vec<u8>, String> {
            let (entry, target) = (format!("{entry}\0"), format!("{target}\0"));
            let (mut code, mut said): (Option<ID3DBlob>, Option<ID3DBlob>) = (None, None);
            let done = unsafe { compile(source.as_ptr().cast(), source.len(), windows_core::s!("feed3d.hlsl"), std::ptr::null(), std::ptr::null_mut(), PCSTR(entry.as_ptr()), PCSTR(target.as_ptr()), STRICT, 0, &mut code, &mut said) };
            if done.is_err() {
                let why = said.as_ref().map(|s| String::from_utf8_lossy(bytes(s)).trim_end_matches('\0').to_string()).unwrap_or_default();
                // What stopped it, not what it only grumbled about.
                let stopped: Vec<&str> = why.lines().filter(|l| l.contains("error")).collect();
                return Err(format!("{}: {}", entry.trim_end_matches('\0'), if stopped.is_empty() { format!("{done:?}") } else { stopped.join("; ") }));
            }
            Ok(bytes(code.as_ref().ok_or("no code")?).to_vec())
        };
        // A few at once, each thread taking the next there is: one or two of a program's stages are most of the work.
        let next = std::sync::atomic::AtomicUsize::new(0);
        let hands = std::thread::available_parallelism().map_or(1, |n| n.get() - 1).clamp(1, 3).min(stages.len().max(1));
        let mut done: Vec<(usize, Result<Vec<u8>, String>)> = std::thread::scope(|scope| {
            let work = || std::iter::from_fn(|| { let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed); stages.get(i).map(|s| (i, one(s))) }).collect::<Vec<_>>();
            let others: Vec<_> = (1..hands).map(|_| scope.spawn(work)).collect();
            let mut all = work();
            all.extend(others.into_iter().flat_map(|o| o.join().unwrap_or_else(|e| std::panic::resume_unwind(e))));
            all
        });
        done.sort_by_key(|(i, _)| *i);
        done.into_iter().map(|(_, blob)| blob).collect()
    })();
    // Every blob of the compiler's has gone by now: its code's let go.
    let _ = unsafe { FreeLibrary(lib) };
    made
}

fn bytes(blob: &ID3DBlob) -> &[u8] {
    unsafe { std::slice::from_raw_parts(blob.GetBufferPointer().cast(), blob.GetBufferSize()) }
}

/// A vertex shader and a pixel shader made on `d` from their bytecode.
pub fn vertex_shader(d: &ID3D11Device, blob: &[u8]) -> windows_core::Result<ID3D11VertexShader> {
    let mut s = None;
    unsafe { d.CreateVertexShader(blob, None, Some(&mut s))? };
    s.ok_or_else(windows_core::Error::empty)
}

pub fn pixel_shader(d: &ID3D11Device, blob: &[u8]) -> windows_core::Result<ID3D11PixelShader> {
    let mut s = None;
    unsafe { d.CreatePixelShader(blob, None, Some(&mut s))? };
    s.ok_or_else(windows_core::Error::empty)
}

// --- Waiting, without the lock ------------------------------------------------------------------------------------------------

/// How the work's known to be done: a fence (Windows 10 1703 and later, where the driver has them), or an event query.
pub enum Wait {
    Fence { fence: ID3D11Fence, signal: ID3D11DeviceContext4, event: HANDLE, value: u64 },
    Query(ID3D11Query),
}

impl Drop for Wait {
    fn drop(&mut self) {
        if let Wait::Fence { event, .. } = self {
            let _ = unsafe { CloseHandle(*event) };
        }
    }
}

impl Wait {
    /// A fence on `gpu`, where its driver has them; an event query where it hasn't.
    pub fn new(gpu: &Gpu) -> windows_core::Result<Wait> {
        let d = gpu.device();
        let fenced = (|| -> windows_core::Result<Wait> {
            use windows::Win32::System::Threading::CreateEventW;
            let d5: ID3D11Device5 = d.cast()?;
            let mut fence: Option<ID3D11Fence> = None;
            unsafe { d5.CreateFence(0, D3D11_FENCE_FLAG_NONE, &mut fence)? };
            let signal: ID3D11DeviceContext4 = gpu.context().map_err(|_| windows_core::Error::empty())?.cast()?;
            let event = unsafe { CreateEventW(None, false, false, None)? };
            Ok(Wait::Fence { fence: fence.ok_or_else(windows_core::Error::empty)?, signal, event, value: 0 })
        })();
        match fenced {
            Ok(w) => Ok(w),
            Err(_) => {
                let mut query = None;
                unsafe { d.CreateQuery(&D3D11_QUERY_DESC { Query: D3D11_QUERY_EVENT, MiscFlags: 0 }, Some(&mut query))? };
                Ok(Wait::Query(query.ok_or_else(windows_core::Error::empty)?))
            }
        }
    }

    /// Marks what's been handed over on `c` (with the device's lock held): what's to be waited for.
    pub fn signal(&mut self, c: &ID3D11DeviceContext) -> windows_core::Result<u64> {
        match self {
            Wait::Fence { fence, signal, value, .. } => {
                *value += 1;
                unsafe { signal.Signal(&*fence, *value)? };
                Ok(*value)
            }
            Wait::Query(q) => {
                unsafe { c.End(&*q) };
                Ok(0)
            }
        }
    }

    /// Waits, without the device's lock, for the work signalled `value` (or the query's), for at most `most`: whether it's done.
    pub fn done(&self, gpu: &Gpu, value: u64, most: Duration) -> Result<bool, String> {
        match self {
            Wait::Fence { fence, event, .. } => {
                use windows::Win32::System::Threading::WaitForSingleObject;
                unsafe { fence.SetEventOnCompletion(value, *event) }.map_err(|e| e.to_string())?;
                Ok(unsafe { WaitForSingleObject(*event, most.as_millis() as u32) } == WAIT_OBJECT_0)
            }
            Wait::Query(q) => {
                let began = Instant::now();
                loop {
                    let mut done = windows_core::BOOL(0);
                    // Asked with the lock, which is let go of at once: the asking doesn't wait.
                    let asked = unsafe { gpu.context()?.GetData(q, Some((&raw mut done).cast()), size_of::<windows_core::BOOL>() as u32, D3D11_ASYNC_GETDATA_DONOTFLUSH.0 as u32) };
                    if asked.is_ok() && done.as_bool() {
                        return Ok(true);
                    }
                    if began.elapsed() >= most {
                        return Ok(false);
                    }
                    std::thread::sleep(Duration::from_millis(1));
                }
            }
        }
    }
}

/// `staging` mapped for reading, once what was copied to it is done (`Wait::done`): mapped without waiting, and asked again a
/// moment later if Direct3D doesn't know yet that it's done (the fence comes before its own word does); None if it still isn't by
/// `by`. Unmap it after, with the lock.
pub fn mapped(gpu: &Gpu, staging: &ID3D11Texture2D, by: Instant) -> Result<Option<D3D11_MAPPED_SUBRESOURCE>, String> {
    let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
    let mut tries = 0;
    loop {
        let read = unsafe { gpu.context()?.Map(staging, 0, D3D11_MAP_READ, D3D11_MAP_FLAG_DO_NOT_WAIT.0 as u32, Some(&mut mapped)) };
        match read {
            Ok(()) => return Ok(Some(mapped)),
            Err(e) if e.code() == windows::Win32::Graphics::Dxgi::DXGI_ERROR_WAS_STILL_DRAWING => {
                if Instant::now() >= by {
                    return Ok(None);
                }
                // Once is enough, as measured: a few tries at once, then a millisecond each.
                tries += 1;
                if tries < 4 {
                    std::thread::yield_now();
                } else {
                    std::thread::sleep(Duration::from_millis(1));
                }
            }
            Err(e) => return Err(e.to_string()),
        }
    }
}

// --- What's made on a device --------------------------------------------------------------------------------------------------

pub fn texture(device: &ID3D11Device, (w, h): (u32, u32), format: DXGI_FORMAT, usage: D3D11_USAGE, bind: D3D11_BIND_FLAG, cpu: u32) -> windows_core::Result<ID3D11Texture2D> {
    let desc = D3D11_TEXTURE2D_DESC {
        Width: w,
        Height: h,
        MipLevels: 1,
        ArraySize: 1,
        Format: format,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Usage: usage,
        BindFlags: bind.0 as u32,
        CPUAccessFlags: cpu,
        MiscFlags: 0,
    };
    let mut made = None;
    unsafe { device.CreateTexture2D(&desc, None, Some(&mut made))? };
    made.ok_or_else(windows_core::Error::empty)
}

pub fn target(device: &ID3D11Device, t: &ID3D11Texture2D) -> windows_core::Result<ID3D11RenderTargetView> {
    let mut v = None;
    unsafe { device.CreateRenderTargetView(t, None, Some(&mut v))? };
    v.ok_or_else(windows_core::Error::empty)
}

pub fn view(device: &ID3D11Device, t: &ID3D11Texture2D) -> windows_core::Result<ID3D11ShaderResourceView> {
    let mut v = None;
    unsafe { device.CreateShaderResourceView(t, None, Some(&mut v))? };
    v.ok_or_else(windows_core::Error::empty)
}

pub fn buffer(device: &ID3D11Device, bytes: u32, usage: D3D11_USAGE, bind: D3D11_BIND_FLAG, cpu: u32, data: Option<&[u8]>) -> windows_core::Result<ID3D11Buffer> {
    let desc = D3D11_BUFFER_DESC { ByteWidth: bytes, Usage: usage, BindFlags: bind.0 as u32, CPUAccessFlags: cpu, MiscFlags: 0, StructureByteStride: 0 };
    let init = data.map(|d| D3D11_SUBRESOURCE_DATA { pSysMem: d.as_ptr().cast(), SysMemPitch: 0, SysMemSlicePitch: 0 });
    let mut made = None;
    unsafe { device.CreateBuffer(&desc, init.as_ref().map(|i| i as *const _), Some(&mut made))? };
    made.ok_or_else(windows_core::Error::empty)
}

pub fn as_bytes<T: Copy>(of: &[T]) -> &[u8] {
    // SAFETY: plain numbers, laid out as the shader reads them.
    unsafe { std::slice::from_raw_parts(of.as_ptr().cast(), std::mem::size_of_val(of)) }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_kept_shader_is_known_by_its_whole_name() {
        assert!(super::kept_by("skate-0123456789abcdef.bin", "skate"));
        assert!(super::kept_by("skate-0123456789abcdef.4242-writing", "skate"));
        assert!(!super::kept_by("skate-light-0123456789abcdef.bin", "skate"));
        assert!(super::kept_by("skate-light-0123456789abcdef.bin", "skate-light"));
        assert!(!super::kept_by("skate-0123456789abcdef.png", "skate"));
        assert!(!super::kept_by("skate-01234.bin", "skate"));
    }

    use super::*;

    /// Something made on a device that does nothing: for a life of its own.
    struct Nothing(Arc<Gpu>);

    impl OnCard for Nothing {
        fn make(gpu: Arc<Gpu>, blobs: &[Vec<u8>]) -> Result<Nothing, String> {
            vertex_shader(gpu.device(), &blobs[0]).map_err(|e| e.to_string())?;
            Ok(Nothing(gpu))
        }

        fn gpu(&self) -> &Arc<Gpu> {
            &self.0
        }

        fn memory(&self) -> usize {
            0
        }
    }

    fn shaders(salt: u32) -> Shaders {
        Shaders { name: "life-test", source: format!("float4 whole_vs(uint i : SV_VertexID) : SV_Position {{ return float4(i, {salt}, 0, 1); }}\n"), stages: &[("whole_vs", "vs_4_0")] }
    }

    /// The process keeps what it's compiled: a renderer made again draws on the graphics card at once, from its first picture, with
    /// no thread to wait for; on another device too (the last one lost), its things made again there. A failure leaves it to the
    /// processor for a while.
    #[test]
    fn shaders_compiled_once_are_the_processs_and_a_renderer_made_again_is_ready_at_once() {
        let Ok(warp) = crate::straight::warp() else { return };
        let salt = std::process::id();
        let mut first: Life<Nothing> = Life::new("a test", "drawn", shaders(salt));
        first.give_device(Some(warp.clone()));
        assert!(!first.ready(), "the first time, its shaders compile on a thread of their own");
        assert!(first.settle());
        drop(first);
        let mut again: Life<Nothing> = Life::new("a test", "drawn", shaders(salt));
        again.give_device(Some(warp));
        assert!(again.ready(), "made again, it's ready at once");
        assert!(again.compiling.is_none());
        let other = crate::straight::warp().unwrap();
        again.give_device(Some(other.clone()));
        assert!(again.ready() && again.made_ref().is_some_and(|n| Arc::ptr_eq(&n.0, &other)), "and on another device, made again there at once");
        again.fail("as a test would have it");
        assert!(!again.ready() && again.backing_off() && again.made_ref().is_none());
        // Another source is another program: compiled for itself.
        let mut changed: Life<Nothing> = Life::new("a test", "drawn", shaders(salt + 1));
        changed.give_device(Some(other));
        assert!(!changed.ready());
    }

    /// A kept file that's whole as a kept file is laid out, but that the device won't have (damaged since it was written), goes:
    /// the shaders are compiled again at once, with no wait, drawn with, and kept in its place.
    #[test]
    fn a_kept_file_the_device_wont_have_is_compiled_again_and_kept_instead() {
        let Ok(warp) = crate::straight::warp() else { return };
        let kept = std::env::temp_dir().join(format!("pms-draw-kept-test-{}", std::process::id()));
        std::fs::create_dir_all(&kept).unwrap();
        let s = shaders(std::process::id().wrapping_add(7));
        let file = kept_as(&s.source, s.name, &kept, s.stages);
        let mut damaged = KEPT_MAGIC.to_vec();
        damaged.extend_from_slice(&16u32.to_le_bytes());
        damaged.extend_from_slice(&[0x5a; 16]);
        assert!(unkept(&damaged, s.stages.len()).is_some(), "laid out as a kept file is");
        std::fs::write(&file, &damaged).unwrap();
        let mut life: Life<Nothing> = Life::kept_in("a test", "drawn", s, Some(kept.clone()));
        life.give_device(Some(warp));
        let ready = life.settle();
        let now = std::fs::read(&file).unwrap_or_default();
        let _ = std::fs::remove_file(&file);
        let _ = std::fs::remove_dir(&kept);
        assert!(ready && !life.backing_off(), "compiled again, and drawn with at once");
        assert!(now != damaged && unkept(&now, 1).is_some(), "and kept in its place");
    }

    /// Shaders compiled from the same source for other stages are kept under another name.
    #[test]
    fn the_kept_files_name_is_its_stages_too() {
        let kept = Path::new("kept");
        let source = "float4 whole_vs(uint i : SV_VertexID) : SV_Position { return 0; }";
        assert_ne!(kept_as(source, "a", kept, &[("whole_vs", "vs_4_0")]), kept_as(source, "a", kept, &[("whole_vs", "vs_5_0")]));
        assert_eq!(kept_as(source, "a", kept, &[("whole_vs", "vs_4_0")]), kept_as(source, "a", kept, &[("whole_vs", "vs_4_0")]));
    }
}
