//! `pmsd.exe` keeps the daemon going: started without `--worker`, it's a small supervisor that starts `pmsd.exe --worker`, the
//! daemon itself, and waits on it. Windows' own restart after a crash (RegisterApplicationRestart) was tried first, and it
//! didn't start a crashed pmsd again, after a panic or an access violation: so this does it.
//!
//! - The daemon ends with 0 (Exit, `pms daemon stop`, the installer, a daemon already running): the supervisor ends too.
//! - With 1, which is what Task Manager's End task and taskkill leave, or what PowerShell or the end of the session does: ended on
//!   purpose, so it's left ended, as the watchdog does for Explorer.
//! - With 75: the daemon asked to be started again (leaks.rs: it was holding far more memory than it should). Started again at
//!   once, and no crash.
//! - Anything else (a crash's code, a panic's): started again, `--restarted`, after 2 s, then 30 s. A third time within 10 minutes it
//!   gives up: the banners go back to Windows, the taskbar back as Windows has it, and a notification says so.
//!
//! It also starts the right version. Where updates install themselves, the version that runs may be in a folder of its own (versions.rs);
//! this switches to it and goes back from it, only between two runs of the daemon. On trial, a
//! version is gone back from if it crashes, says it doesn't work here, can't start (76), hasn't been well half an hour after its start, or
//! is ended right as it starts (likelier an antivirus than a person). Proven, only where this would give up; and one Windows won't start
//! makes way, that once, for the one before it.
//!
//! What's started is always the installed copy's. No update that installs itself writes over that; but once a version's proven, the
//! installed one hands all this over to that version's own, and is there for when that fails (handover.rs).
//!
//! The daemon is in a job of the supervisor's, so that ending the supervisor ends it too; what the daemon starts isn't (Explorer,
//! the settings: the job lets them go), and its helpers are in jobs of its own. `pms daemon` in a console isn't supervised: it's for
//! working on.

use std::os::windows::io::AsRawHandle as _;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE};
use windows::Win32::System::JobObjects::*;
use windows::Win32::System::Threading::{CreateMutexW, SetProcessShutdownParameters, WaitForSingleObject};
use windows_core::PCWSTR;

use crate::handover::{Came, Installed, Told};
use crate::lang::daemon as says;
use crate::log;
use crate::versions::{Place, State, WENT_BACK, Why};

pub(crate) const MUTEX: &str = r"Local\PimpMyShellSupervisor";
/// Ended from Task Manager, or by taskkill; by PowerShell's Stop-Process; and by Windows, with the session (DBG_TERMINATE_PROCESS).
pub(crate) const ENDED: [u32; 3] = [1, u32::MAX, 0x4001_0004];
/// On trial, a version that's ended sooner than this has been ended by something that won't have it.
const EARLY: Duration = Duration::from_secs(if TRIAL { 5 } else { 60 });
/// The daemon's own way of asking to be started again.
pub const AGAIN: u32 = 75;
/// A daemon on trial saying that it isn't working here (Explorer crashed in its code, say): go back from it.
pub const NOT_HERE: u32 = 76;
/// A later version's supervisor saying that it couldn't start a daemon, or has lost it: the installed one goes on (handover.rs).
const NO_DAEMON: u32 = 78;
/// A build for trying updates out, which is in more of a hurry (update.rs).
const TRIAL: bool = cfg!(feature = "trial");
/// How long a version on trial has to be well, in time the PC's awake; how often that's looked at; and how long one that never was
/// gets to stop by itself.
const WELL_BY: Duration = Duration::from_secs(if TRIAL { 90 } else { 30 * 60 });
const LOOK: Duration = Duration::from_secs(if TRIAL { 2 } else { 20 });
const TO_STOP: Duration = Duration::from_secs(20);
/// The pauses before starting it again, and how many crashes within `WINDOW` are one too many.
const AGAIN_AFTER: [Duration; 2] = if TRIAL { [Duration::from_millis(100), Duration::from_millis(200)] } else { [Duration::from_secs(2), Duration::from_secs(30)] };
/// How often putting the settings back is tried, something else having one of them open, before it's left for the next start.
const TRIES: u32 = 15;
const BETWEEN: Duration = Duration::from_millis(200);
const WINDOW: Duration = Duration::from_secs(10 * 60);
/// How often in a row it's tried again when Windows starts no daemon at all, as it may not for a moment (an antivirus, no memory), and after
/// how long.
const NONE_AT_ALL: u32 = 3;
const TILL_THEN: Duration = Duration::from_secs(if TRIAL { 1 } else { 10 });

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
        _ if ENDED.contains(&code) => Next::LeaveEnded,
        AGAIN => Next::Asked,
        // (76 too: on trial, `run` has gone back from it by now. Otherwise it couldn't even start, which is no better than a crash.)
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
pub(crate) fn job() -> Option<HANDLE> {
    unsafe {
        let job = CreateJobObjectW(None, PCWSTR::null()).ok()?;
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE | JOB_OBJECT_LIMIT_SILENT_BREAKAWAY_OK;
        let size = size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32;
        SetInformationJobObject(job, JobObjectExtendedLimitInformation, (&raw const limits).cast(), size).ok()?;
        Some(job)
    }
}

/// How long the PC's been awake since it started.
pub(crate) fn awake() -> Duration {
    let mut ticks = 0u64;
    let _ = unsafe { windows::Win32::System::WindowsProgramming::QueryUnbiasedInterruptTime(&mut ticks) };
    Duration::from_nanos(ticks.saturating_mul(100))
}

/// How long something's been up, added up look by look: more than there can be between two looks is time in which nothing ran, the PC asleep
/// or Windows holding its programs still.
pub(crate) struct Up {
    looked: Duration,
    up: Duration,
}

impl Up {
    pub(crate) fn new() -> Up {
        Up { looked: awake(), up: Duration::ZERO }
    }

    pub(crate) fn look(&mut self) -> Duration {
        let now = awake();
        self.up += now.saturating_sub(std::mem::replace(&mut self.looked, now)).min(LOOK * 2);
        self.up
    }
}

/// Whether Windows is ending the session: nothing that ends then has crashed.
pub(crate) fn session_ending() -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_SHUTTINGDOWN};
    unsafe { GetSystemMetrics(SM_SHUTTINGDOWN) != 0 }
}

/// Puts the settings back, if `state` says that's owed, what was gone back from having converted them; whether it had. The file says
/// so till it's done: one that can't be now is done before another start.
fn put_back(place: &Place, state: &mut State, settings: &std::path::Path, installed: &Installed) -> bool {
    if !state.owed {
        return false;
    }
    // What the installed one can read is known; a version in a folder of its own can read what was kept as it was switched from.
    // (Without a word of that, they stay as they are: what's newer than a version knows, it only reads.)
    let knows = if state.current.is_none() { installed.reads } else { state.kept.unwrap_or(i64::MAX) };
    let mut tries = 0;
    let done = loop {
        match crate::config::put_settings_back(settings, knows) {
            Err(_) if tries < TRIES => std::thread::sleep(BETWEEN),
            done => break done,
        }
        tries += 1;
    };
    let had = match done {
        Ok(had) => had,
        Err(e) => {
            log(format!("supervisor: couldn't put the settings back yet: {e}"));
            return false;
        }
    };
    if had {
        log("supervisor: the settings are as they were before it, as it had converted them");
    }
    state.owed = false;
    if let Err(e) = place.save(state) {
        log(format!("supervisor: couldn't write that they are: {e}"));
    }
    had
}

/// `from` was gone back from: the log has it, and the daemon's told, and whether the settings were put back. `again`: it gets another go,
/// which the daemon isn't told of, as what it says is that there's none. Settings that were put back it's told of all the same.
fn tell(place: &Place, from: &str, why: Why, settings: bool, again: bool) {
    let next = if again { "It gets another go, once a look for an update from here has been answered" } else { "It isn't switched to by itself again" };
    log(format!("supervisor: went back from {from}: {}. {next}", why.english()));
    if again && !settings {
        return;
    }
    let _ = std::fs::write(place.versions().join(WENT_BACK), format!("{from}{}", if settings { " settings" } else { "" }));
}

/// What was gone back from since the daemon last asked, for it to say; and whether the settings were put back, as it had converted
/// them.
pub fn went_back() -> Option<(String, bool)> {
    let path = Place::here()?.versions().join(WENT_BACK);
    let said = std::fs::read_to_string(&path).ok()?;
    let _ = std::fs::remove_file(&path);
    let (from, settings) = said.split_once(' ').map_or((said.as_str(), false), |(from, what)| (from, what == "settings"));
    crate::version::parse(from).map(|(a, b, c)| (format!("{a}.{b}.{c}"), settings))
}

/// Whether `version`'s files are there: all of them, or those there's no PimpMyShell without.
fn whole(place: &Place, version: &str, all: bool) -> bool {
    let dir = place.folder(Some(version));
    if all { crate::unpack::whole(&dir, version) } else { crate::unpack::runs(&dir, version) }
}

/// The version to start now, None for the installed one, with the file saying so. `may_switch`: nothing's running, and nothing
/// crashed, so one that's ready can take over, if the settings still say that it may.
fn version_to_start(place: &Place, may_switch: bool, settings: &std::path::Path, installed: &Installed) -> Option<String> {
    let was = match place.state_in_time() {
        Ok(was) => was,
        // The installed one can always run. What the file says stays as it is, for another start.
        Err(e) => {
            log(format!("supervisor: couldn't read which version runs, so it's the installed one, this once: {e}"));
            return None;
        }
    };
    let base = installed.version.as_str();
    let mut state = place.settled(was.clone(), base);
    // (What's owed the settings comes before anything that would keep them as they are now.)
    put_back(place, &mut state, settings, installed);
    if may_switch && state.ready.is_some() && state.trial.is_none() && !state.owed && crate::config::updates_itself(settings) {
        let settled = state.clone();
        let through = |v: &str| match crate::unpack::whole_through(&place.folder(Some(v)), v) {
            Ok(()) => true,
            Err(e) => {
                log(format!("supervisor: {v} was ready, but isn't whole: {e}"));
                false
            }
        };
        if let Some(to) = state.switch(base, through) {
            let from = settled.current.as_deref().unwrap_or(base);
            match crate::config::keep_before(settings) {
                Ok(version) => {
                    log(format!("supervisor: switching from {from} to {to}"));
                    state.kept = Some(version);
                }
                Err(e) => {
                    // No way back for the settings: no way there. It's tried again another time.
                    log(format!("supervisor: not switching to {to} now, as the settings couldn't be kept as they are: {e}"));
                    state = settled;
                }
            }
        }
    }
    let gone = state.start(|v, all| whole(place, v, all));
    match if state == was { Ok(()) } else { place.save(&state) } {
        Ok(()) => place.settled_up(),
        Err(e) => {
            log(format!("supervisor: couldn't write which version runs: {e}"));
            // A start that can't be counted isn't one to make on trial: what ran before it, without the file knowing.
            if state.trial.is_some() {
                return state.previous.filter(|p| whole(place, p, false));
            }
        }
    }
    let had = !gone.is_empty() && put_back(place, &mut state, settings, installed);
    for (from, why) in gone {
        tell(place, &from, why, had, false);
    }
    state.current
}

/// The version that runs failed: goes back from it if it's on trial, or if it's `too_often`. Whether it did.
fn went_wrong(place: &Place, why: Why, too_often: bool, settings: &std::path::Path, installed: &Installed) -> bool {
    let mut state = match place.state_in_time() {
        Ok(state) => state,
        // Then it's a crash like any other, for now: its starts are still counted, if it's on trial.
        Err(e) => {
            log(format!("supervisor: couldn't read what there is to go back to: {e}"));
            return false;
        }
    };
    let whole = |v: &str, all: bool| whole(place, v, all);
    // (Before it's gone back from, which ends its trial.)
    let why = if why == Why::SaidSo { state.said_so() } else { why };
    let Some(from) = (if too_often { state.back(whole) } else { state.failed(whole) }) else { return false };
    let again = why == Why::Unanswered && state.another_go(&from);
    if let Err(e) = place.save(&state) {
        log(format!("supervisor: couldn't write that {from} was gone back from: {e}"));
        // On trial, its starts are still counted, so it's gone back from all the same, in a start or two. Otherwise it would only be
        // started again, and again.
        if too_often {
            return false;
        }
    }
    let had = put_back(place, &mut state, settings, installed);
    tell(place, &from, why, had, again);
    true
}

/// The start under way was cut short on purpose: it doesn't count against `version`, if that's on trial.
fn uncount(place: &Place, version: Option<&str>) {
    let Ok(mut state) = place.state() else { return };
    if version.is_some() && state.current.as_deref() == version && state.uncount() {
        let _ = place.save(&state);
    }
}

/// How a run of the daemon ended.
#[derive(Debug, PartialEq)]
enum Ended {
    Code(u32),
    /// On trial, and never well: it was stopped.
    NeverWell,
}

/// Waits for the daemon to end; on trial, no longer than it has to be well by.
fn wait(child: &mut std::process::Child, place: &Place, on_trial: bool) -> std::io::Result<Ended> {
    let code = |status: std::process::ExitStatus| Ended::Code(status.code().map_or(u32::MAX, |c| c as u32));
    let mut up = Up::new();
    // (A file that can't be read doesn't say that it's well.)
    while on_trial && !place.state().is_ok_and(|s| s.trial.is_none_or(|t| t.well)) {
        let _ = unsafe { WaitForSingleObject(HANDLE(child.as_raw_handle()), LOOK.as_millis() as u32) };
        if let Some(status) = child.try_wait()? {
            return Ok(code(status));
        }
        if up.look() >= WELL_BY {
            log("supervisor: the new version still isn't well; stopping it");
            let _ = crate::daemon::stop();
            let _ = unsafe { WaitForSingleObject(HANDLE(child.as_raw_handle()), TO_STOP.as_millis() as u32) };
            if child.try_wait()?.is_none() {
                let _ = child.kill();
                child.wait()?;
            }
            return Ok(Ended::NeverWell);
        }
    }
    child.wait().map(code)
}

/// Supervises the daemon, started with `args` (its config, if one's given), until it ends as it should, or keeps crashing: or has a later
/// version's supervisor do it, if there's one.
pub fn run(args: &[std::ffi::OsString]) {
    let Some(place) = Place::here() else { return log("supervisor: no path to pmsd.exe") };
    // A version's own, started by hand: it's the installed one that looks after PimpMyShell, whichever version runs.
    if std::env::current_exe().is_ok_and(|exe| exe.parent().is_some_and(|dir| dir != place.base)) {
        if let Err(e) = std::process::Command::new(place.folder(None).join("pmsd.exe")).args(args).spawn() {
            log(format!("supervisor: couldn't start the installed one: {e}"));
        }
        return;
    }
    // One to a PC; for trying updates out, one to a folder, for several tries side by side.
    let mut name = MUTEX.to_string();
    if TRIAL {
        name += &place.base.to_string_lossy().replace('\\', "/");
    }
    let mutex = unsafe { CreateMutexW(None, false, &windows_core::HSTRING::from(name)) };
    if mutex.is_err() || unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        return log("supervisor: one's running already");
    }
    loop {
        match crate::handover::over(&place, args) {
            Came::Again => continue,
            Came::Done => {}
            came => {
                look_after(&place, args, &Installed::this(), came == Came::Failed, None);
            }
        }
        break;
    }
    if let Ok(m) = mutex {
        let _ = unsafe { CloseHandle(m) };
    }
}

/// Supervises the daemon for the installed supervisor, which has handed it over (`args`: what's after handover.rs's `SUPERVISE`).
pub fn run_for_the_installed(args: &[std::ffi::OsString]) {
    let Some(place) = Place::here() else { return log("supervisor: no path to pmsd.exe") };
    match Told::of(args) {
        Some((told, rest)) => {
            if !look_after(&place, rest, &told.installed, false, Some(&told)) {
                std::process::exit(NO_DAEMON as i32);
            }
        }
        None => log("supervisor: nobody's handed anything over to this one"),
    }
}

/// Looks after the daemon. `installed`: what's in the installed folder, which this version may not be. `restarted`: what ran before failed.
/// `told`: who's to be told that the daemon's started. False if there was none to look after, or it was lost.
fn look_after(place: &Place, args: &[std::ffi::OsString], installed: &Installed, mut restarted: bool, told: Option<&Told>) -> bool {
    let settings = crate::config::given(args.first().cloned());
    let job = job();
    // As the session ends, Windows ends this after the daemon (which has the usual level, 0x280), so that it isn't this that ends it.
    let _ = unsafe { SetProcessShutdownParameters(0x27F, 0) };
    let mut crashes = Vec::new();
    let mut none = 0;
    loop {
        let version = version_to_start(place, !restarted, &settings, installed);
        // (The installed one's never on trial, and has none before it.)
        let state = version.as_ref().and_then(|_| place.state_in_time().ok()).unwrap_or_default();
        let on_trial = version.is_some() && state.trial.is_some() && state.current == version;
        let start = |v: Option<&str>| {
            let mut command = std::process::Command::new(place.folder(v).join("pmsd.exe"));
            command.arg("--worker").args(args);
            if restarted {
                command.arg("--restarted");
            }
            command.spawn().map_err(|e| log(format!("supervisor: Windows wouldn't start {}: {e}", v.unwrap_or("the installed version")))).ok()
        };
        let mut child = match start(version.as_deref()) {
            Some(child) => child,
            // A version Windows won't start (an antivirus, say) is gone back from, and the one before started.
            None if on_trial && went_wrong(place, Why::Crashed, false, &settings, installed) => continue,
            // Proven, it makes way for the one before it, or the installed one, this once: what kept Windows from it may pass.
            None => {
                let before = state.previous.filter(|p| version.is_some() && whole(place, p, false)).and_then(|p| start(Some(&p)));
                match before.or_else(|| version.as_ref().and_then(|_| start(None))) {
                    Some(child) => child,
                    None if none < NONE_AT_ALL && !session_ending() => {
                        none += 1;
                        std::thread::sleep(TILL_THEN);
                        continue;
                    }
                    None => {
                        log("supervisor: there's no daemon to start");
                        return false;
                    }
                }
            }
        };
        if let Some(job) = job {
            let _ = unsafe { AssignProcessToJobObject(job, HANDLE(child.as_raw_handle())) };
        }
        none = 0;
        if let Some(told) = told {
            told.say();
        }
        let began = awake();
        let why = match wait(&mut child, place, on_trial) {
            Ok(Ended::Code(code)) => match code {
                0 | AGAIN => Ok(code),
                _ if ENDED.contains(&code) && on_trial && awake().saturating_sub(began) < EARLY && !session_ending() => Err((code, Why::Crashed)),
                _ if ENDED.contains(&code) || session_ending() => {
                    uncount(place, version.as_deref());
                    Ok(ENDED[0])
                }
                NOT_HERE => Err((code, Why::SaidSo)),
                _ => Err((code, Why::Crashed)),
            },
            Ok(Ended::NeverWell) => Err((NOT_HERE, Why::NeverWell)),
            Err(e) => {
                log(format!("supervisor: lost the daemon: {e}"));
                return false;
            }
        };
        let code = match why {
            Ok(code) => code,
            Err((code, why)) => {
                if on_trial && went_wrong(place, why, false, &settings, installed) {
                    log(format!("supervisor: it had ended with exit code 0x{code:08X}"));
                    crashes.clear();
                    restarted = code != NOT_HERE;
                    continue;
                }
                code
            }
        };
        match next(code, &mut crashes, Instant::now()) {
            Next::Stop => break,
            Next::LeaveEnded => {
                log("supervisor: the daemon was ended on purpose (as Task Manager, taskkill or the end of the session leave it); not starting it again");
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
            // There's one before it that may do better.
            Next::GiveUp if version.is_some() && went_wrong(place, Why::Crashed, true, &settings, installed) => {
                log(format!("supervisor: it had stopped unexpectedly (exit code 0x{code:08X}) {} times in {} minutes", crashes.len(), WINDOW.as_secs() / 60));
                crashes.clear();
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
    true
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
        for code in [1, 0xFFFF_FFFF, 0x4001_0004] {
            assert_eq!(next(code, &mut crashes, Instant::now()), Next::LeaveEnded);
        }
        assert_eq!(next(AGAIN, &mut crashes, Instant::now()), Next::Asked);
        assert!(crashes.is_empty());
        // One that can't start isn't started for ever.
        let codes = [(); 3].map(|()| next(NOT_HERE, &mut crashes, Instant::now()));
        assert_eq!(codes[2], Next::GiveUp);
    }

    use crate::unpack::tests::Base;
    use crate::versions::{State, Trial};

    const FILES: &[(&str, &[u8])] = &[("pmsd.exe", b"a daemon"), ("LICENSE.txt", b"yes")];

    /// A version newer than this one, in `base`, ready to be switched to; and the settings to keep.
    fn ready(base: &Base) -> (String, std::path::PathBuf) {
        let (a, b, c) = crate::version::parse(crate::version::CURRENT).unwrap();
        let version = format!("{a}.{b}.{}", c + 1);
        base.unpack(&version, FILES).unwrap();
        base.0.save(&State { ready: Some(version.clone()), ..State::default() }).unwrap();
        let settings = base.0.base.join("pms.toml");
        std::fs::write(&settings, "config_version = 2\nupdate_check = true\nupdate_itself = true\n").unwrap();
        (version, settings)
    }

    #[test]
    fn whats_ready_is_switched_to_between_runs_and_gone_back_from_when_it_fails() {
        let base = Base::new("switch");
        let (version, settings) = ready(&base);
        // Not after a crash of the one before.
        assert_eq!(version_to_start(&base.0, false, &settings, &Installed::this()), None);
        // Nor once you've said not to.
        for text in ["config_version = 2\n", "config_version = 2\nupdate_check = true\n", "config_version = 2\nupdate_check = false\n", "config_version = 2\nupdate_check = false\nupdate_itself = true\n", "config_version = 2\nupdate_check = true\nupdate_itself = false\n", "update_check = tr"] {
            std::fs::write(&settings, text).unwrap();
            assert_eq!(version_to_start(&base.0, true, &settings, &Installed::this()), None, "{text}");
        }
        std::fs::write(&settings, "config_version = 2\nupdate_check = true\nupdate_itself = true\n").unwrap();
        assert_eq!(version_to_start(&base.0, true, &settings, &Installed::this()).as_deref(), Some(version.as_str()));
        assert_eq!(base.0.state().unwrap().trial, Some(Trial { starts: 1, ..Trial::default() }));
        // Somebody ended it: that start's not held against it.
        uncount(&base.0, Some(&version));
        assert_eq!(base.0.state().unwrap().trial, Some(Trial::default()));
        // It converts the settings, and crashes: both are as they were.
        std::fs::write(&settings, "config_version = 3\n").unwrap();
        assert!(went_wrong(&base.0, Why::Crashed, false, &settings, &Installed::this()));
        assert_eq!(std::fs::read_to_string(&settings).unwrap(), "config_version = 2\nupdate_check = true\nupdate_itself = true\n");
        assert_eq!(std::fs::read_to_string(base.0.versions().join(WENT_BACK)).unwrap(), format!("{version} settings"));
        assert_eq!(version_to_start(&base.0, true, &settings, &Installed::this()), None);
        assert_eq!((base.0.state().unwrap().refused, base.0.state().unwrap().owed), (vec![version], false));
        // The installed one has nothing to go back to, however often it fails.
        assert!(!went_wrong(&base.0, Why::Crashed, false, &settings, &Installed::this()) && !went_wrong(&base.0, Why::Crashed, true, &settings, &Installed::this()));
    }

    #[test]
    fn one_whose_looks_werent_answered_is_switched_to_once_more() {
        let base = Base::new("unanswered-again");
        let (version, settings) = ready(&base);
        let told = base.0.versions().join(WENT_BACK);
        // Switched to, and its looks for an update have gone wrong `times`; then it says that it isn't working here.
        let fails = |times: u32| {
            assert_eq!(version_to_start(&base.0, true, &settings, &Installed::this()).as_deref(), Some(version.as_str()));
            let mut state = base.0.state().unwrap();
            state.trial.iter_mut().for_each(|t| t.unanswered = times);
            base.0.save(&state).unwrap();
            assert!(went_wrong(&base.0, Why::SaidSo, false, &settings, &Installed::this()));
            let state = base.0.state().unwrap();
            assert_eq!((state.current, state.owed), (None, false));
            (state.refused, state.missed)
        };
        let again = || base.0.save(&State { ready: Some(version.clone()), ..base.0.state().unwrap() }).unwrap();
        assert_eq!(fails(crate::versions::UNANSWERED), (vec![], Some(version.clone())));
        // Nobody's told that it won't be tried again, as it will.
        assert!(!told.exists());
        again();
        assert_eq!(fails(crate::versions::UNANSWERED).0, vec![version.clone()]);
        assert_eq!(std::fs::read_to_string(&told).unwrap(), version);
        again();
        assert_eq!(version_to_start(&base.0, true, &settings, &Installed::this()), None);
        // One that says so for a reason of its own gets no other go.
        ready(&base);
        assert_eq!(fails(1), (vec![version.clone()], None));
    }

    #[test]
    fn a_proven_one_is_gone_back_from_once_it_crashes_too_often() {
        let base = Base::new("toooften");
        let (version, settings) = ready(&base);
        assert!(version_to_start(&base.0, true, &settings, &Installed::this()).is_some());
        base.0.save(&State { trial: None, ..base.0.state().unwrap() }).unwrap();
        assert!(!went_wrong(&base.0, Why::Crashed, false, &settings, &Installed::this()));
        assert!(went_wrong(&base.0, Why::Crashed, true, &settings, &Installed::this()));
        assert_eq!((version_to_start(&base.0, true, &settings, &Installed::this()), base.0.state().unwrap().refused), (None, vec![version]));
    }

    #[test]
    fn going_back_to_a_version_of_its_own_brings_back_no_settings_older_than_its_own() {
        let base = Base::new("kept");
        let (first, settings) = ready(&base);
        // What was kept long ago, from before the version that runs now converted them.
        std::fs::write(&settings, "config_version = 1\nupdate_check = true\nupdate_itself = true\n").unwrap();
        assert_eq!(crate::config::keep_before(&settings), Ok(1));
        std::fs::write(&settings, "config_version = 2\nupdate_check = true\nupdate_itself = true\nlanguage = \"en_RN\"\n").unwrap();
        // The one that runs in a folder of its own gives way to a next one, which leaves the settings as they are, and fails.
        let mut state = State { current: Some("9.9.10".into()), previous: Some(first), kept: Some(2), trial: Some(crate::versions::Trial::default()), ..State::default() };
        assert_eq!(state.failed(|_, _| true).as_deref(), Some("9.9.10"));
        assert!(state.current.is_some() && state.owed);
        assert!(!put_back(&base.0, &mut state, &settings, &Installed::this()) && !state.owed);
        assert!(std::fs::read_to_string(&settings).unwrap().contains("en_RN"));
        // One that did convert them: as they were for the one there is now.
        assert_eq!(crate::config::keep_before(&settings), Ok(2));
        std::fs::write(&settings, "config_version = 3\n").unwrap();
        state.owed = true;
        assert!(put_back(&base.0, &mut state, &settings, &Installed::this()));
        assert!(std::fs::read_to_string(&settings).unwrap().contains("en_RN"));
    }

    #[test]
    fn settings_that_cant_be_put_back_now_are_put_back_later() {
        let base = Base::new("owed");
        let (version, settings) = ready(&base);
        let was = std::fs::read_to_string(&settings).unwrap();
        assert!(version_to_start(&base.0, true, &settings, &Installed::this()).is_some());
        std::fs::write(&settings, "config_version = 3\nupdate_check = true\nupdate_itself = true\n").unwrap();
        // The power went between the two: the file says it's owed, and it hasn't been done.
        let mut state = base.0.state().unwrap();
        assert_eq!(state.failed(|_, _| true).as_ref(), Some(&version));
        base.0.save(&state).unwrap();
        // An installer put an older one there by hand: it comes to the same.
        for by_hand in [false, true] {
            if by_hand {
                std::fs::write(&settings, "config_version = 3\nupdate_check = true\nupdate_itself = true\n").unwrap();
                base.0.save(&State { current: Some(version.clone()), ..State::default() }).unwrap();
                std::fs::write(base.0.versions().join("installed.txt"), "").unwrap();
            }
            assert_eq!(version_to_start(&base.0, true, &settings, &Installed::this()), None);
            assert_eq!(std::fs::read_to_string(&settings).unwrap(), was);
            assert_eq!(base.0.state().unwrap(), State { refused: vec![version.clone()], ..State::default() });
            assert!(!base.0.versions().join("installed.txt").exists());
        }
    }

    #[test]
    fn one_that_isnt_whole_is_never_started() {
        let base = Base::new("notwhole");
        let (version, settings) = ready(&base);
        let daemon = base.0.folder(Some(&version)).join("pmsd.exe");
        // As long as it should be, but not what it should be: found before it's switched to.
        std::fs::write(&daemon, b"a demon!").unwrap();
        assert_eq!(version_to_start(&base.0, true, &settings, &Installed::this()), None);
        assert_eq!(base.0.state().unwrap(), State::default());
        // Gone once it's running: the next start is the installed one's.
        let (version, settings) = ready(&base);
        assert!(version_to_start(&base.0, true, &settings, &Installed::this()).is_some());
        std::fs::remove_file(&daemon).unwrap();
        assert_eq!(version_to_start(&base.0, false, &settings, &Installed::this()), None);
        assert_eq!(base.0.state().unwrap().refused, [version]);
    }

    #[test]
    fn a_state_that_cant_be_written_starts_what_ran_before() {
        use std::os::windows::fs::OpenOptionsExt;
        let base = Base::new("held");
        let (version, settings) = ready(&base);
        let held = std::fs::OpenOptions::new().read(true).share_mode(1).open(base.0.versions().join("state.txt")).unwrap();
        assert_eq!(version_to_start(&base.0, true, &settings, &Installed::this()), None);
        drop(held);
        assert_eq!(version_to_start(&base.0, true, &settings, &Installed::this()), Some(version));
    }

    #[test]
    fn a_state_that_cant_be_read_is_left_as_it_is() {
        use std::os::windows::fs::OpenOptionsExt;
        let base = Base::new("unread");
        let (version, settings) = ready(&base);
        assert_eq!(version_to_start(&base.0, true, &settings, &Installed::this()), Some(version.clone()));
        let was = base.0.state().unwrap();
        // Held by something that lets nobody else read it: the installed one runs, and nothing's written over it, or taken away.
        let held = std::fs::OpenOptions::new().read(true).share_mode(0).open(base.0.versions().join("state.txt")).unwrap();
        assert_eq!(version_to_start(&base.0, true, &settings, &Installed::this()), None);
        assert!(!went_wrong(&base.0, Why::Crashed, false, &settings, &Installed::this()));
        uncount(&base.0, Some(&version));
        crate::unpack::sweep(&base.0);
        drop(held);
        assert_eq!(base.0.state().unwrap(), was);
        assert!(whole(&base.0, &version, true));
        // Once it can be, it's that version again.
        assert_eq!(version_to_start(&base.0, true, &settings, &Installed::this()), Some(version));
    }

    #[test]
    fn a_later_versions_supervisor_knows_what_is_installed_from_its_own() {
        // This version isn't the installed one: it came by itself, and it's what runs.
        let base = Base::new("later");
        let (next, settings) = ready(&base);
        let this = crate::version::CURRENT.to_string();
        base.unpack(&this, FILES).unwrap();
        let running = State { current: Some(this.clone()), ..State::default() };
        base.0.save(&running).unwrap();
        let installed = Installed { version: "0.0.1".into(), reads: 1 };
        assert_eq!(version_to_start(&base.0, true, &settings, &installed), Some(this.clone()));
        assert_eq!(base.0.state().unwrap(), running);
        // It switches to the next, and goes back to itself.
        base.0.save(&State { ready: Some(next.clone()), ..running }).unwrap();
        assert_eq!(version_to_start(&base.0, true, &settings, &installed), Some(next.clone()));
        assert!(went_wrong(&base.0, Why::Crashed, false, &settings, &installed));
        assert_eq!(version_to_start(&base.0, true, &settings, &installed), Some(this));
        // Gone back from to the installed one, the settings are as that one can read them, not as this one could.
        std::fs::write(&settings, "config_version = 1\nupdate_check = true\nupdate_itself = true\n").unwrap();
        crate::config::keep_before(&settings).unwrap();
        std::fs::write(&settings, "config_version = 2\nupdate_check = true\nupdate_itself = true\n").unwrap();
        assert!(went_wrong(&base.0, Why::Crashed, true, &settings, &installed));
        assert!(std::fs::read_to_string(&settings).unwrap().starts_with("config_version = 1"));
        assert_eq!(version_to_start(&base.0, true, &settings, &installed), None);
    }
}
