//! The daemon's main loop, watched from a thread of its own: everything on the taskbar waits on that one loop, and so do Stop and the
//! tray's Exit, which it only looks at between two jobs. A job that never ends (a service of Windows' that doesn't answer, a driver
//! that hangs) would leave the meters as they were for good, and nothing in PimpMyShell able to stop it.
//!
//! - The loop says that it's getting on (`turn`, `on`), and at what (`at`). Nothing's timed by the clock: the watcher counts its own
//!   looks, a second apart, so that a PC that sleeps, or a process that's held up whole, isn't a loop that's stuck.
//! - `SLOW` looks without getting on: a line in the log, with what it's at and the main thread's stack, and another when it gets on.
//! - `STUCK` looks: it's recorded as a crash is (crash.txt, for the next start to tell of), and the process ends itself with `CODE`,
//!   which any supervisor, an older one too, takes for a crash, so the daemon's started again.
//! - Asked to stop (the event, the tray's Exit), and not getting on for `ASKED` looks, or still here after `STOPPING`: it puts back what
//!   it can from here (the banners, the taskbar), and ends as if it had stopped.
//!
//! What ends it is TerminateProcess: ExitProcess waits on locks that the stuck thread may hold.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use windows::Win32::Foundation::{DUPLICATE_SAME_ACCESS, DuplicateHandle, HANDLE, WAIT_OBJECT_0};
use windows::Win32::System::Threading::{GetCurrentProcess, GetCurrentThread, TerminateProcess, WaitForSingleObject};

use crate::log;

/// What the process ends with when it was stuck: to the supervisor, a crash like any other.
pub const CODE: u32 = 77;
const LOOK: Duration = Duration::from_secs(1);
/// Looks without getting on before it's said, before it's given up on, and the same once it's been asked to stop. The longest a job
/// may take by itself is some 22 s: a new TAP's pipe waited for, and its first answer. (A build that's gathering its profile gives its
/// helpers a minute to write theirs down.)
const SLOW: u32 = 10;
const STUCK: u32 = if cfg!(pms_pgo) { 600 } else { 60 };
const ASKED: u32 = if cfg!(pms_pgo) { 300 } else { 20 };
/// Looks since it was asked to stop, however well it's getting on.
const STOPPING: u32 = if cfg!(pms_pgo) { 600 } else { 30 };
/// How long putting things back may take before the process ends regardless.
const PUT_BACK: Duration = Duration::from_secs(14);
/// How long after it was asked to stop it's gone at the latest, whatever it was at: what whoever asked gives it (daemon.rs).
pub(crate) const GONE_IN: Duration = Duration::from_secs(STOPPING as u64 + PUT_BACK.as_secs() + 2);

/// How often the loop has got on, ever.
static TURNS: AtomicU64 = AtomicU64::new(0);
static AT: Mutex<&str> = Mutex::new("starting");
/// The tray's Exit was chosen, or the loop's ending as it was asked to.
static EXIT: AtomicBool = AtomicBool::new(false);

/// The main loop has got on: a job of it is done.
pub fn turn() {
    TURNS.fetch_add(1, Ordering::Relaxed);
}

/// It begins on `what`, a word or two for the log.
pub fn at(what: &'static str) {
    *AT.lock().unwrap_or_else(PoisonError::into_inner) = what;
    turn();
}

/// The tray's Exit, which only the loop answers; or the loop has seen the event, which it closes as it ends.
pub fn exit_asked() {
    EXIT.store(true, Ordering::Release);
}

/// What the watcher has seen so far.
#[derive(Default, Debug)]
struct Seen {
    turns: u64,
    /// Looks in a row without getting on, and since it was asked to stop.
    still: u32,
    asked: u32,
}

#[derive(Debug, PartialEq)]
enum Act {
    Nothing,
    /// It's been a while: worth a line.
    Slow,
    /// It got on after that, this many looks later.
    GotOn(u32),
    Stuck,
    /// It was asked to stop, and doesn't.
    WontStop,
}

impl Seen {
    fn look(&mut self, turns: u64, asked: bool) -> Act {
        let still = self.still;
        self.still = if turns == self.turns { still + 1 } else { 0 };
        self.turns = turns;
        if asked {
            self.asked += 1;
        }
        if asked && (self.still >= ASKED || self.asked >= STOPPING) {
            Act::WontStop
        } else if self.still >= STUCK {
            Act::Stuck
        } else if self.still == SLOW {
            Act::Slow
        } else if self.still == 0 && still >= SLOW {
            Act::GotOn(still)
        } else {
            Act::Nothing
        }
    }
}

/// Watches the thread that calls this, the daemon's main one, from now on. `stop`: the event that asks the daemon to stop, which stays set.
pub fn watch(stop: HANDLE) {
    let mut main = HANDLE::default();
    if let Err(e) = unsafe { DuplicateHandle(GetCurrentProcess(), GetCurrentThread(), GetCurrentProcess(), &mut main, 0, false, DUPLICATE_SAME_ACCESS) } {
        log(format!("the main loop isn't watched: {e}"));
        return;
    }
    let (stop, main) = (stop.0 as usize, main.0 as usize);
    let watcher = std::thread::Builder::new().name("the main loop's watcher".into()).spawn(move || {
        let mut seen = Seen { turns: TURNS.load(Ordering::Relaxed), ..Seen::default() };
        loop {
            std::thread::sleep(LOOK);
            let asked = EXIT.load(Ordering::Acquire) || unsafe { WaitForSingleObject(HANDLE(stop as *mut _), 0) } == WAIT_OBJECT_0;
            let act = seen.look(TURNS.load(Ordering::Relaxed), asked);
            if act == Act::Nothing || unsafe { IsDebuggerPresent() } != 0 {
                continue;
            }
            let what = *AT.lock().unwrap_or_else(PoisonError::into_inner);
            match act {
                Act::Nothing => {}
                Act::Slow => {
                    // (It's held still for that: should reading its stack wait on what it holds, neither would ever get on.)
                    let read = end_within(PUT_BACK, CODE);
                    let stack = stack_of(HANDLE(main as *mut _));
                    read.store(true, Ordering::Release);
                    log(format!("the main loop's been at one thing for {SLOW} s ({what}); its stack: {stack}"));
                }
                Act::GotOn(looks) => log(format!("the main loop got on again after {looks} s")),
                Act::Stuck => {
                    end_within(PUT_BACK, CODE);
                    let stack = stack_of(HANDLE(main as *mut _));
                    log(format!("the main loop's been stuck for {STUCK} s ({what}): ending, to be started again; its stack: {stack}"));
                    crate::crash::record_stuck(&format!("the main loop was stuck for {STUCK} s: {what}"), &format!("stuck: {what}"), &stack);
                    end(CODE);
                }
                Act::WontStop => {
                    end_within(PUT_BACK, 0);
                    log(format!("asked to stop, and it isn't getting there ({what}): ending regardless; its stack: {}", stack_of(HANDLE(main as *mut _))));
                    put_back();
                    crate::lastrun::stopped();
                    end(0);
                }
            }
        }
    });
    if let Err(e) = watcher {
        log(format!("the main loop isn't watched: {e}"));
    }
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn IsDebuggerPresent() -> i32;
}

/// What a daemon that can't do it itself leaves on the PC, put back: the banners it turned off, and the taskbar.
pub(crate) fn put_back() {
    crate::toasts::Banners::load().restore();
    match crate::send("reset") {
        Ok(_) => log("the taskbar's as Windows has it"),
        Err(e) if crate::no_tap(&e) => {}
        // It takes itself down once it's heard nothing for two minutes.
        Err(e) => log(format!("the taskbar couldn't be put back now ({e}): it's put back within two minutes")),
    }
}

/// Ends this process, at once and whatever's locked.
fn end(code: u32) -> ! {
    let _ = unsafe { TerminateProcess(GetCurrentProcess(), code) };
    std::process::abort()
}

/// Ends it in `time` at the latest: what's done until then may wait on the very thing that's stuck. Not if what it gives back says true
/// by then.
fn end_within(time: Duration, code: u32) -> Arc<AtomicBool> {
    let done = Arc::new(AtomicBool::new(false));
    let off = done.clone();
    let _ = std::thread::Builder::new().spawn(move || {
        std::thread::sleep(time);
        if !off.load(Ordering::Acquire) {
            end(code)
        }
    });
    done
}

/// How many frames of the stack are kept.
const FRAMES: usize = 32;

/// `thread`'s stack, innermost first, each frame as a crash's are (`module+0xoffset`): the thread's held still while it's read.
#[cfg(target_arch = "x86_64")]
fn stack_of(thread: HANDLE) -> String {
    use std::ffi::c_void;

    /// Windows' CONTEXT, by where what's needed of it is.
    #[repr(C, align(16))]
    struct Context([u64; 154]);
    const FLAGS: usize = 0x30;
    const RSP: usize = 0x98 / 8;
    const RIP: usize = 0xF8 / 8;
    /// CONTEXT_FULL.
    const FULL: u32 = 0x10_000B;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn SuspendThread(thread: HANDLE) -> u32;
        fn ResumeThread(thread: HANDLE) -> u32;
        fn GetThreadContext(thread: HANDLE, context: *mut Context) -> i32;
        fn RtlLookupFunctionEntry(at: u64, base: *mut u64, history: *mut c_void) -> *mut c_void;
        fn RtlVirtualUnwind(kind: u32, base: u64, at: u64, entry: *mut c_void, context: *mut Context, data: *mut *mut c_void, frame: *mut u64, pointers: *mut c_void) -> *mut c_void;
    }

    let mut context = Context([0; 154]);
    let mut frames = [0u64; FRAMES];
    let mut n = 0;
    unsafe {
        context.0.as_mut_ptr().cast::<u8>().add(FLAGS).cast::<u32>().write(FULL);
        if SuspendThread(thread) == u32::MAX {
            return "not to be had".into();
        }
        // Nothing's allocated or locked from here till it goes on: it may hold the heap's lock.
        if GetThreadContext(thread, &mut context) != 0 {
            while n < FRAMES && context.0[RIP] != 0 {
                let at = context.0[RIP];
                frames[n] = at;
                n += 1;
                let mut base = 0;
                let entry = RtlLookupFunctionEntry(at, &mut base, std::ptr::null_mut());
                if !entry.is_null() {
                    let (mut data, mut frame) = (std::ptr::null_mut(), 0);
                    RtlVirtualUnwind(0, base, at, entry, &mut context, &mut data, &mut frame, std::ptr::null_mut());
                } else if n == 1 {
                    // A function that keeps nothing on the stack: what it goes back to is at its top.
                    context.0[RIP] = *(context.0[RSP] as *const u64);
                    context.0[RSP] += 8;
                } else {
                    break;
                }
            }
        }
        ResumeThread(thread);
    }
    let mut out = Vec::new();
    for (i, at) in frames[..n].iter().enumerate() {
        if i > 0 {
            out.push(b' ');
        }
        crate::crash::describe(*at as usize, &mut out);
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(not(target_arch = "x86_64"))]
fn stack_of(_: HANDLE) -> String {
    "not to be had".into()
}

/// Trying it out: `PMS_STUCK_DRILL=<seconds>` has the main loop stop for good that long after it began, once. (Started again after it,
/// it isn't stuck a second time, or it would only be given up on.)
pub fn drill(began: std::time::Instant) {
    let Some(after) = std::env::var("PMS_STUCK_DRILL").ok().and_then(|s| s.parse().ok()).map(Duration::from_secs) else { return };
    if began.elapsed() >= after && !crate::crash::RESTARTED.load(Ordering::Relaxed) {
        at("a drill");
        log("PMS_STUCK_DRILL: the main loop stops here");
        loop {
            std::thread::sleep(Duration::from_secs(3600));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What comes of `looks` looks at a loop that gets on when `gets_on` says, asked to stop from `asked` on.
    fn after(looks: u32, gets_on: impl Fn(u32) -> bool, asked: u32) -> Vec<(u32, Act)> {
        let (mut seen, mut turns) = (Seen::default(), 0);
        (1..=looks)
            .map(|i| {
                turns += u64::from(gets_on(i));
                (i, seen.look(turns, i >= asked))
            })
            .filter(|(_, act)| *act != Act::Nothing)
            .collect()
    }

    #[test]
    fn a_loop_that_gets_on_is_left_be_and_one_that_doesnt_is_ended() {
        assert_eq!(after(10_000, |_| true, u32::MAX), []);
        // Every 9 s, or 22 s, as a TAP that's slow to answer makes it.
        assert_eq!(after(500, |i| i % 9 == 0, u32::MAX), []);
        assert!(after(500, |i| i % 23 == 0, u32::MAX).iter().all(|(_, act)| matches!(act, Act::Slow | Act::GotOn(22))));
        // Stuck from the fifth look on: said once, then ended.
        let stuck = after(5 + STUCK, |i| i <= 5, u32::MAX);
        assert_eq!(stuck[..2], [(5 + SLOW, Act::Slow), (5 + STUCK, Act::Stuck)]);
        // One that gets on just before that isn't.
        assert_eq!(after(STUCK, |i| i == STUCK - 1, u32::MAX), [(SLOW, Act::Slow), (STUCK - 1, Act::GotOn(STUCK - 2))]);
    }

    #[test]
    fn one_thats_asked_to_stop_gets_less_time() {
        let wont = |acts: Vec<(u32, Act)>| acts.into_iter().find(|(_, act)| *act == Act::WontStop).map(|(i, _)| i);
        assert_eq!(wont(after(40, |i| i < 3, 5)), Some(2 + ASKED));
        // Stuck for a while by the time it's asked: at once.
        assert_eq!(wont(after(40, |i| i < 3, 30)), Some(30));
        // Getting on, but never there.
        assert_eq!(wont(after(100, |_| true, 10)), Some(9 + STOPPING));
    }

    #[test]
    fn another_threads_stack_can_be_read_while_it_waits() {
        let (tx, rx) = std::sync::mpsc::channel();
        let waits = std::thread::spawn(move || {
            let mut me = HANDLE::default();
            unsafe { DuplicateHandle(GetCurrentProcess(), GetCurrentThread(), GetCurrentProcess(), &mut me, 0, false, DUPLICATE_SAME_ACCESS) }.unwrap();
            tx.send(me.0 as usize).unwrap();
            std::thread::park();
        });
        let handle = rx.recv().unwrap();
        std::thread::sleep(Duration::from_millis(100));
        let stack = stack_of(HANDLE(handle as *mut _));
        assert!(stack.starts_with("ntdll.dll+0x"), "it waits in Windows: {stack}");
        assert!(stack.contains("kernel32.dll+0x") || stack.contains("KERNEL32.DLL+0x"), "all the way to where threads begin: {stack}");
        assert!(stack.split(' ').count() >= 5 && !stack.contains('\\'), "{stack}");
        waits.thread().unpark();
        waits.join().unwrap();
    }
}
