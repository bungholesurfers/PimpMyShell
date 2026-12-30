//! What the daemon died of, and getting it going again.
//!
//! - A panic, on any thread, is a line in daemon.log: the thread's name, the message, where it was, and the stack as
//!   `module+0xoffset` frames (a release's PDB turns those into names), so no folder of the user's and nothing of the data.
//!   It's also written to `logs\crash.txt`, for the next start, should it end the daemon: on the main thread it does (the process
//!   aborts, which Windows counts as a crash), and so it does where it can't unwind (a window procedure). Elsewhere the thread
//!   ends, and those that would otherwise go quietly are started again (`keep_running`).
//! - A crash that isn't a panic (an access violation, say) is written to crash.txt by the unhandled-exception filter, its code
//!   and where, the same way, and Windows has it from there.
//! - `report_crashes`: crashes go to Windows (its event log names the module), whoever started the daemon. Starting it again
//!   is pmsd's supervisor's (supervisor.rs): Windows' own restart (RegisterApplicationRestart) can't be relied on.
//! - `keep_running`: a thread of its own that's started again after a panic, for the ones that would otherwise go quietly.
//!
//! No minidump: a dump holds memory, and with it notifications' text and SOCKS logins.
//!
//! The run marker (lastrun.rs) reads crash.txt at the next start, to say what happened.

use std::ffi::c_void;
use std::io::Write as _;
use std::panic::AssertUnwindSafe;
use std::path::PathBuf;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use windows::Win32::Foundation::{CloseHandle, HMODULE};
use windows::Win32::Storage::FileSystem::{CREATE_ALWAYS, CreateFileW, FILE_APPEND_DATA, FILE_ATTRIBUTE_NORMAL, FILE_GENERIC_WRITE, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_ALWAYS, WriteFile};
use windows::Win32::System::LibraryLoader::{GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, GetModuleFileNameW, GetModuleHandleExW};
use windows_core::{HSTRING, PCWSTR};

use crate::log;

/// The record's name, in the logs' folder.
const RECORD: &str = "crash.txt";
/// How many frames of the stack a record keeps.
const FRAMES: usize = 24;
/// How many times `keep_running` starts a thread again before it lets it go.
const GIVE_UP: u32 = 5;

/// Started again by the supervisor after a crash (`--restarted`).
pub static RESTARTED: AtomicBool = AtomicBool::new(false);

/// Where the last crash is recorded.
pub fn record_path() -> PathBuf {
    pms_tap::logfile::dir().join(RECORD)
}

/// The record's and the daemon log's paths, as Windows takes them, worked out before anything goes wrong: the exception filter
/// mustn't need the heap.
static PATHS: OnceLock<(HSTRING, HSTRING)> = OnceLock::new();

#[repr(C)]
struct ExceptionRecord {
    code: u32,
    flags: u32,
    next: *const ExceptionRecord,
    address: *const c_void,
}

#[repr(C)]
struct ExceptionPointers {
    record: *const ExceptionRecord,
    context: *const c_void,
}

type Filter = unsafe extern "system" fn(*const ExceptionPointers) -> i32;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn SetUnhandledExceptionFilter(filter: Option<Filter>) -> Option<Filter>;
    fn RtlCaptureStackBackTrace(skip: u32, count: u32, frames: *mut *mut c_void, hash: *mut u32) -> u16;
    fn GetErrorMode() -> u32;
    fn SetErrorMode(mode: u32) -> u32;
}

/// SEM_NOGPFAULTERRORBOX: crashes aren't reported (and so not restarted).
const NO_FAULT_REPORT: u32 = 2;

/// Whether this is a helper of the daemon's (the studio), whose panics and crashes go to the daemon's log on its stderr, and
/// nowhere else: crash.txt is the daemon's, for its next start, and a sandboxed helper can't reach the logs' folder anyway.
static APART: AtomicBool = AtomicBool::new(false);

/// A helper's panics and crashes are said on its stderr, for the daemon's log, from now on. First thing in its `main`.
pub fn install_apart() {
    APART.store(true, Ordering::Release);
    std::panic::set_hook(Box::new(on_panic));
    unsafe { SetUnhandledExceptionFilter(Some(on_exception)) };
}

/// The daemon's panics and crashes are recorded from now on. First thing in `main`.
pub fn install() {
    let _ = std::fs::create_dir_all(pms_tap::logfile::dir());
    PATHS.get_or_init(|| (HSTRING::from(record_path().as_os_str()), HSTRING::from(pms_tap::logfile::Log::Daemon.path().as_os_str())));
    std::panic::set_hook(Box::new(on_panic));
    unsafe { SetUnhandledExceptionFilter(Some(on_exception)) };
}

/// Crashes go to Windows whoever started us: a shell can pass its error mode on, and Git Bash's has them go nowhere, not even to
/// the event log, which says what crashed (lastrun.rs).
pub fn report_crashes() {
    unsafe { SetErrorMode(GetErrorMode() & !NO_FAULT_REPORT) };
}

/// `module+0xoffset` for an address in this process: the module's file name only, never its folder.
pub(crate) fn describe(address: usize, out: &mut impl std::io::Write) {
    let mut module = HMODULE::default();
    let flags = GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT;
    if unsafe { GetModuleHandleExW(flags, PCWSTR(address as *const u16), &mut module) }.is_err() {
        let _ = write!(out, "0x{address:x}");
        return;
    }
    let mut name = [0u16; 260];
    let n = unsafe { GetModuleFileNameW(Some(module), &mut name) } as usize;
    let name = &name[..n.min(name.len())];
    let file = name.rsplit(|&c| c == u16::from(b'\\') || c == u16::from(b'/')).next().unwrap_or(name);
    for c in char::decode_utf16(file.iter().copied()) {
        let _ = write!(out, "{}", c.unwrap_or('?'));
    }
    let _ = write!(out, "+0x{:x}", address.wrapping_sub(module.0 as usize));
}

/// The stack here, `skip` frames up, as `describe` has each frame, a space between.
fn stack(skip: u32, out: &mut impl std::io::Write) {
    let mut frames = [std::ptr::null_mut::<c_void>(); FRAMES];
    let n = unsafe { RtlCaptureStackBackTrace(skip + 1, FRAMES as u32, frames.as_mut_ptr(), std::ptr::null_mut()) } as usize;
    for (i, frame) in frames[..n].iter().enumerate() {
        if i > 0 {
            let _ = write!(out, " ");
        }
        describe(*frame as usize, out);
    }
}

fn unix_now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// A record's lines: whose, when, what, where (for the notice), and the stack.
fn record(what: &str, place: &str, stack: &str) -> String {
    format!("pid={}\nversion={}\ntime={}\nwhat={what}\nwhere={place}\nstack={stack}\n", std::process::id(), crate::version::CURRENT, unix_now())
}

/// The main loop was stuck, and the daemon's about to be ended for it (stuck.rs): recorded as a crash is.
pub(crate) fn record_stuck(what: &str, place: &str, stack: &str) {
    let _ = std::fs::write(record_path(), record(what, place, stack));
}

fn on_panic(info: &std::panic::PanicHookInfo) {
    let thread = std::thread::current();
    let name = thread.name().unwrap_or("unnamed").to_string();
    let message = info.payload().downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| info.payload().downcast_ref::<String>().cloned()).unwrap_or_else(|| "(no message)".into());
    let (at, place) = match info.location() {
        Some(l) => {
            let file = l.file().rsplit(['\\', '/']).next().unwrap_or(l.file());
            (format!("{}:{}", l.file(), l.line()), format!("{file}:{}", l.line()))
        }
        None => ("an unknown place".into(), String::new()),
    };
    let mut frames = Vec::new();
    stack(1, &mut frames);
    let frames = String::from_utf8_lossy(&frames).into_owned();
    let what = pms_tap::logfile::redact(&format!("panic on thread {name}: {} at {at}", message.replace(['\r', '\n'], " ")));
    log(&what);
    log(format!("  stack: {frames}"));
    // Kept for the next start to tell of, should this end the daemon: a panic of the main thread does, and so does one in a
    // window procedure or another callback of Windows', which can't unwind. One that a thread survives is overwritten by the next,
    // and the next start only takes a record written just before the run stopped (lastrun.rs).
    if !APART.load(Ordering::Acquire) {
        let _ = std::fs::write(record_path(), record(&what, &place, &frames));
    }
    if name == "main" {
        log("the daemon stops: that panic was on its main thread (crash.txt has it)");
        // As a crash: Windows records it, and the supervisor starts the daemon again.
        std::process::abort();
    }
}

/// A fixed buffer to write into without the heap, which may be what's broken.
struct Fixed<const N: usize> {
    bytes: [u8; N],
    len: usize,
}

impl<const N: usize> std::io::Write for Fixed<N> {
    fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
        let n = data.len().min(N - self.len);
        self.bytes[self.len..self.len + n].copy_from_slice(&data[..n]);
        self.len += n;
        Ok(n)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Writes `bytes` to the file at `path`: over what's there, or after it.
fn put(path: &HSTRING, bytes: &[u8], append: bool) {
    let (access, disposition) = if append { (FILE_APPEND_DATA.0, OPEN_ALWAYS) } else { (FILE_GENERIC_WRITE.0, CREATE_ALWAYS) };
    let Ok(file) = (unsafe { CreateFileW(path, access, FILE_SHARE_READ | FILE_SHARE_WRITE, None, disposition, FILE_ATTRIBUTE_NORMAL, None) }) else { return };
    let _ = unsafe { WriteFile(file, Some(bytes), None, None) };
    let _ = unsafe { CloseHandle(file) };
}

/// A crash that wasn't a panic: recorded, then left to Windows, which reports it (event 1000) and restarts the daemon.
unsafe extern "system" fn on_exception(pointers: *const ExceptionPointers) -> i32 {
    /// EXCEPTION_CONTINUE_SEARCH.
    const ON_TO_WINDOWS: i32 = 0;
    static ONCE: AtomicBool = AtomicBool::new(false);
    let apart = APART.load(Ordering::Acquire);
    let paths = PATHS.get();
    if (paths.is_none() && !apart) || ONCE.swap(true, Ordering::AcqRel) {
        return ON_TO_WINDOWS;
    }
    let (code, address) = match unsafe { pointers.as_ref().and_then(|p| p.record.as_ref()) } {
        Some(r) => (r.code, r.address as usize),
        None => (0, 0),
    };
    let mut what = Fixed::<256> { bytes: [0; 256], len: 0 };
    let _ = write!(what, "exception 0x{code:08X} at ");
    describe(address, &mut what);
    let mut place = Fixed::<256> { bytes: [0; 256], len: 0 };
    describe(address, &mut place);
    let module_end = place.bytes[..place.len].iter().position(|&b| b == b'+').unwrap_or(place.len);
    place.len = module_end;
    let _ = write!(place, ", 0x{code:08X}");
    let mut frames = Fixed::<1536> { bytes: [0; 1536], len: 0 };
    stack(0, &mut frames);
    let mut out = Fixed::<2304> { bytes: [0; 2304], len: 0 };
    fn as_str(f: &[u8]) -> &str {
        std::str::from_utf8(f).unwrap_or("?")
    }
    let _ = write!(
        out,
        "pid={}\nversion={}\ntime={}\nwhat={}\nwhere={}\nstack={}\n",
        std::process::id(),
        crate::version::CURRENT,
        unix_now(),
        as_str(&what.bytes[..what.len]),
        as_str(&place.bytes[..place.len]),
        as_str(&frames.bytes[..frames.len])
    );
    // A helper's goes on its stderr, a line as the daemon's log has them, which the daemon reads into it.
    if apart {
        let mut line = Fixed::<2304> { bytes: [0; 2304], len: 0 };
        let t = unsafe { windows::Win32::System::SystemInformation::GetSystemTime() };
        let _ = writeln!(
            line,
            "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:03}Z pms-studio crashed: {}, stack: {}",
            t.wYear,
            t.wMonth,
            t.wDay,
            t.wHour,
            t.wMinute,
            t.wSecond,
            t.wMilliseconds,
            as_str(&what.bytes[..what.len]),
            as_str(&frames.bytes[..frames.len])
        );
        if let Ok(err) = unsafe { windows::Win32::System::Console::GetStdHandle(windows::Win32::System::Console::STD_ERROR_HANDLE) } {
            let _ = unsafe { WriteFile(err, Some(&line.bytes[..line.len]), None, None) };
        }
        return ON_TO_WINDOWS;
    }
    let Some((record_path, log_path)) = paths else { return ON_TO_WINDOWS };
    put(record_path, &out.bytes[..out.len], false);
    if crate::LOG_TO_FILE.load(Ordering::Acquire) {
        let mut line = Fixed::<512> { bytes: [0; 512], len: 0 };
        let t = unsafe { windows::Win32::System::SystemInformation::GetSystemTime() };
        let _ = writeln!(
            line,
            "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:03}Z the daemon crashed: {} (crash.txt has its stack)",
            t.wYear,
            t.wMonth,
            t.wDay,
            t.wHour,
            t.wMinute,
            t.wSecond,
            t.wMilliseconds,
            as_str(&what.bytes[..what.len])
        );
        put(log_path, &line.bytes[..line.len], true);
    }
    ON_TO_WINDOWS
}

/// Runs `body` on a thread of its own called `name`, and starts it again when it panics (the hook has said what and where): after
/// a pause that grows each time, unless `stopped` says it's no longer wanted, and not after the fifth. Over when `body` returns.
pub fn keep_running(name: &str, stopped: impl Fn() -> bool + Send + 'static, body: impl Fn() + Send + 'static) -> std::thread::JoinHandle<()> {
    let label = name.to_string();
    let kept = move || {
        for panics in 1.. {
            if std::panic::catch_unwind(AssertUnwindSafe(&body)).is_ok() {
                return;
            }
            if panics >= GIVE_UP {
                return log(format!("thread {label} panicked {panics} times: it isn't started again"));
            }
            let pause = Duration::from_secs(1 << panics);
            log(format!("thread {label} panicked: starting it again in {} s", pause.as_secs()));
            let until = std::time::Instant::now() + pause;
            while std::time::Instant::now() < until {
                if stopped() {
                    return;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            if stopped() {
                return;
            }
        }
    };
    // As std::thread::spawn does: without a thread, there's no carrying on anyway.
    std::thread::Builder::new().name(name.into()).spawn(kept).unwrap_or_else(|e| panic!("no thread for {name}: {e}"))
}

/// A crash, on cue, for drills: `PMS_PANIC_DRILL=<seconds>` panics on the main thread that long into a run, `PMS_CRASH_DRILL=<seconds>`
/// crashes it with an access violation. Never in a run started again after a crash, which would otherwise crash again, and again.
pub struct Drill {
    panic_at: Option<std::time::Instant>,
    crash_at: Option<std::time::Instant>,
}

impl Drill {
    pub fn from_env() -> Drill {
        let at = |var: &str| {
            let secs: f64 = std::env::var(var).ok()?.trim().parse().ok()?;
            (!RESTARTED.load(Ordering::Relaxed)).then(|| std::time::Instant::now() + Duration::from_secs_f64(secs))
        };
        let drill = Drill { panic_at: at("PMS_PANIC_DRILL"), crash_at: at("PMS_CRASH_DRILL") };
        if drill.panic_at.is_some() || drill.crash_at.is_some() {
            log("crash drill: this run will crash on cue");
        }
        drill
    }

    /// Crashes, when it's time.
    pub fn check(&self) {
        let now = std::time::Instant::now();
        if self.panic_at.is_some_and(|t| now >= t) {
            panic!("PMS_PANIC_DRILL: a panic, as asked");
        }
        if self.crash_at.is_some_and(|t| now >= t) {
            log("PMS_CRASH_DRILL: an access violation, as asked");
            // An address no process maps: the access violation is the whole point.
            unsafe { std::ptr::without_provenance_mut::<u32>(8).write_volatile(1) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_is_a_module_and_an_offset() {
        let mut out = Vec::new();
        describe(a_frame_is_a_module_and_an_offset as *const () as usize, &mut out);
        let out = String::from_utf8(out).unwrap();
        let (module, offset) = out.split_once("+0x").expect(&out);
        assert!(module.to_ascii_lowercase().ends_with(".exe") && !module.contains('\\'), "{out}");
        assert!(u64::from_str_radix(offset, 16).is_ok(), "{out}");
        let mut out = Vec::new();
        stack(0, &mut out);
        let out = String::from_utf8(out).unwrap();
        assert!(out.split(' ').count() > 2 && !out.contains(":\\"), "{out}");
    }

    #[test]
    fn a_fixed_buffer_takes_what_fits() {
        let mut f = Fixed::<4> { bytes: [0; 4], len: 0 };
        let _ = write!(f, "abcdef");
        assert_eq!(&f.bytes[..f.len], b"abcd");
    }

    #[test]
    fn a_kept_thread_comes_back_after_a_panic_and_ends_with_its_body() {
        use std::sync::Arc;
        use std::sync::atomic::AtomicU32;
        let runs = Arc::new(AtomicU32::new(0));
        let counted = runs.clone();
        let t = keep_running("test kept", || false, move || {
            if counted.fetch_add(1, Ordering::AcqRel) == 0 {
                panic!("the first time");
            }
        });
        t.join().unwrap();
        assert_eq!(runs.load(Ordering::Acquire), 2);
        // Not wanted any more: not started again.
        let t = keep_running("test stopped", || true, || panic!("every time"));
        t.join().unwrap();
    }
}
