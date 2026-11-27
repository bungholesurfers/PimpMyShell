//! `pmsd.exe` keeps the daemon going: started without `--worker`, it's a small supervisor that starts `pmsd.exe --worker`, the
//! daemon itself, and waits on it. Windows' own restart after a crash (RegisterApplicationRestart) was tried first, and on this
//! Windows (26300) it didn't start a crashed pmsd again, after a panic or an access violation: so this does it.
//!
//! - The daemon ends with 0 (Exit, `pms daemon stop`, the installer, a daemon already running): the supervisor ends too.
//! - With 1, which is what Task Manager's End task and taskkill leave: ended on purpose, so it's left ended, as the watchdog does for
//!   Explorer.
//! - With 75: the daemon asked to be started again (leaks.rs: it was holding far more memory than it should). Started again at
//!   once, and no crash.
//! - Anything else (a crash's code, a panic's): started again, `--restarted`, after 2 s, then 30 s. A third time within 10 minutes it
//!   gives up: the banners go back to Windows, the taskbar back as Windows has it, and a notification says so.
//!
//! The daemon is in a job of the supervisor's, so that ending the supervisor ends it too; what the daemon starts isn't (Explorer,
//! the settings: the job lets them go), and its helpers are in jobs of its own. `pms daemon` in a console isn't supervised: it's for
//! working on.

use std::os::windows::io::AsRawHandle as _;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE};
use windows::Win32::System::JobObjects::*;
use windows::Win32::System::Threading::CreateMutexW;
use windows_core::{PCWSTR, w};

use crate::lang::daemon as says;
use crate::log;

const MUTEX: PCWSTR = w!(r"Local\PimpMyShellSupervisor");
/// Exit 1: ended from Task Manager, or by taskkill.
const ENDED: u32 = 1;
/// The daemon's own way of asking to be started again.
pub const AGAIN: u32 = 75;
/// The pauses before starting it again, and how many crashes within `WINDOW` are one too many.
const AGAIN_AFTER: [Duration; 2] = [Duration::from_secs(2), Duration::from_secs(30)];
const WINDOW: Duration = Duration::from_secs(10 * 60);

/// What to do once the daemon has ended with `code`, its crashes lately being `crashes`.
#[derive(Debug, PartialEq)]
enum Next {
    Stop,
    LeaveEnded,
    /// It asked to be started again.
    Asked,
    Again(Duration),
    GiveUp,
}

fn next(code: u32, crashes: &mut Vec<Instant>, now: Instant) -> Next {
    match code {
        0 => Next::Stop,
        ENDED => Next::LeaveEnded,
        AGAIN => Next::Asked,
        _ => {
            crashes.retain(|t| now.saturating_duration_since(*t) < WINDOW);
            crashes.push(now);
            match AGAIN_AFTER.get(crashes.len() - 1) {
                Some(&pause) => Next::Again(pause),
                None => Next::GiveUp,
            }
        }
    }
}

/// The job the daemon goes in: it ends with the supervisor, and what it starts doesn't go in with it.
fn job() -> Option<HANDLE> {
    unsafe {
        let job = CreateJobObjectW(None, PCWSTR::null()).ok()?;
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE | JOB_OBJECT_LIMIT_SILENT_BREAKAWAY_OK;
        let size = size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32;
        SetInformationJobObject(job, JobObjectExtendedLimitInformation, (&raw const limits).cast(), size).ok()?;
        Some(job)
    }
}

/// Supervises the daemon, started with `args` (its config, if one's given), until it ends as it should, or keeps crashing.
pub fn run(args: &[std::ffi::OsString]) {
    let mutex = unsafe { CreateMutexW(None, false, MUTEX) };
    if mutex.is_err() || unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        return log("supervisor: one's running already");
    }
    let Ok(exe) = std::env::current_exe() else { return log("supervisor: no path to pmsd.exe") };
    let job = job();
    let mut crashes = Vec::new();
    let mut restarted = false;
    loop {
        let mut command = std::process::Command::new(&exe);
        command.arg("--worker").args(args);
        if restarted {
            command.arg("--restarted");
        }
        let mut child = match command.spawn() {
            Ok(child) => child,
            Err(e) => return log(format!("supervisor: couldn't start the daemon: {e}")),
        };
        if let Some(job) = job {
            let _ = unsafe { AssignProcessToJobObject(job, HANDLE(child.as_raw_handle())) };
        }
        let code = match child.wait() {
            Ok(status) => status.code().map_or(u32::MAX, |c| c as u32),
            Err(e) => return log(format!("supervisor: lost the daemon: {e}")),
        };
        match next(code, &mut crashes, Instant::now()) {
            Next::Stop => break,
            Next::LeaveEnded => {
                log("supervisor: the daemon was ended (exit code 1, as Task Manager or taskkill leave it); not starting it again");
                break;
            }
            Next::Asked => {
                log("supervisor: the daemon asked to be started again");
                restarted = false;
            }
            Next::Again(pause) => {
                log(format!("supervisor: the daemon stopped unexpectedly (exit code 0x{code:08X}); starting it again in {} s", pause.as_secs()));
                std::thread::sleep(pause);
                restarted = true;
            }
            Next::GiveUp => {
                log(format!("supervisor: the daemon stopped unexpectedly (exit code 0x{code:08X}), {} times in {} minutes; giving up until it's started again", crashes.len(), WINDOW.as_secs() / 60));
                give_up(args);
                break;
            }
        }
    }
    if let Some(job) = job {
        let _ = unsafe { CloseHandle(job) };
    }
    if let Ok(m) = mutex {
        let _ = unsafe { CloseHandle(m) };
    }
}

/// It keeps crashing: what it leaves behind goes back to Windows (the banners it turned off, our part of the taskbar), and you're
/// told, in the settings' language.
fn give_up(args: &[std::ffi::OsString]) {
    crate::toasts::Banners::load().restore();
    match crate::send("reset") {
        Ok(_) => log("supervisor: the taskbar's as Windows has it"),
        Err(e) if crate::no_tap(&e) => {}
        Err(e) => log(format!("supervisor: couldn't reset the taskbar: {e}")),
    }
    let path = crate::config::given(args.first().cloned());
    if let Ok(config) = crate::config::load(&path) {
        crate::speak(&config.language);
    }
    let _ = unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED) };
    if let Err(e) = crate::tray::toast(says::KEEPS_STOPPING_TITLE.t(), says::KEEPS_STOPPING_TEXT.t()) {
        log(format!("supervisor: no notification: {e}"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_crash_is_started_again_twice_and_a_third_in_ten_minutes_gives_up() {
        let (t, mut crashes) = (Instant::now(), Vec::new());
        assert_eq!(next(0xC000_0409, &mut crashes, t), Next::Again(Duration::from_secs(2)));
        assert_eq!(next(101, &mut crashes, t + Duration::from_secs(70)), Next::Again(Duration::from_secs(30)));
        assert_eq!(next(0xC000_0005, &mut crashes, t + Duration::from_secs(200)), Next::GiveUp);
        // Spread out, they don't add up.
        let mut crashes = Vec::new();
        for i in 0..5 {
            assert_eq!(next(0xC000_0005, &mut crashes, t + i * WINDOW), Next::Again(Duration::from_secs(2)));
        }
    }

    #[test]
    fn a_stop_and_an_end_on_purpose_are_left_be() {
        let mut crashes = Vec::new();
        assert_eq!(next(0, &mut crashes, Instant::now()), Next::Stop);
        assert_eq!(next(1, &mut crashes, Instant::now()), Next::LeaveEnded);
        assert!(crashes.is_empty());
    }
}
