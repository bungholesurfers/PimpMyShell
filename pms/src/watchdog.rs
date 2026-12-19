//! Looking out for explorer, while the daemon has it hooked.
//!
//! PimpMyShell never brings back an explorer that was simply ended: people end it on purpose, and Task Manager or
//! taskkill leave it with exit code 1. An explorer we hooked that *crashed* (its exit code an exception's, 0xC...)
//! is another matter. Windows' event log says which module faulted ("Application Error", event 1000), and then:
//!
//! - our TAP faulted: stop hooking explorer, at once, until Retry (or the next run);
//! - XAML / composition faulted (which the TAP drives, but where any of the taskbar's own bugs fail fast too, Windows'
//!   included): the next explorer is hooked once it has been up `SETTLE_FOR`; another such crash within `SUSPECT_WINDOW`
//!   stops us as above;
//! - anything else faulted: once is explorer's own business; twice within `CRASH_WINDOW` and we stop all the same.
//!
//! Hooking that keeps failing gives up too, for a while: `MAX_INJECT_FAILURES` failed injections in a row, or a TAP that has to
//! be replaced more than `MAX_REINJECTS` times in one explorer within `REINJECT_WINDOW`, or something else serving the TAP's
//! pipe. Nothing crashed, so that's tried again by itself (`retry_due`): after `RETRY_AFTER`'s pauses, which grow, and at once
//! for a new explorer. The tray's Retry starts over at any time; meanwhile the daemon leaves the stock taskbar alone.
//!
//! And whether or not it was ours: Windows starts a crashed shell again by itself. If it hasn't within
//! `RESTART_GRACE`, we start explorer.exe - only after a crash, never after it was ended.

use std::os::windows::process::CommandExt as _;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{CloseHandle, HANDLE, STILL_ACTIVE, WAIT_OBJECT_0};
use windows::Win32::System::EventLog::{EVT_HANDLE, EvtClose, EvtNext, EvtQuery, EvtQueryChannelPath, EvtQueryReverseDirection, EvtRender, EvtRenderEventXml};
use windows::Win32::System::Threading::{CREATE_DEFAULT_ERROR_MODE, GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, WaitForSingleObject};
use windows::Win32::UI::WindowsAndMessaging::FindWindowW;
use windows_core::{HSTRING, PCWSTR, w};

use crate::lang::daemon as d;
use crate::log;

/// Why the watchdog gives up: in English for the log, and in the language of now for whoever's told.
pub struct Why {
    pub english: String,
    pub said: String,
}

impl Why {
    pub fn of(text: d::Id, with: &[(&str, &dyn std::fmt::Display)]) -> Why {
        Why { english: text.english(with), said: text.with(with) }
    }
}

const CRASH_WINDOW: Duration = Duration::from_secs(10 * 60);
const MAX_CRASHES: usize = 2;
const MAX_INJECT_FAILURES: u32 = 3;
/// Replacements of the TAP in one explorer that are let pass within `REINJECT_WINDOW`: an explorer stays up for weeks, through
/// sleep, docking and driver updates, and a few replacements over that time say nothing.
const MAX_REINJECTS: usize = 3;
const REINJECT_WINDOW: Duration = Duration::from_secs(10 * 60);
/// After a crash in XAML or what it drives: how long the next explorer has to be up before it's hooked, and how long after
/// that another crash means it's ours after all.
const SETTLE_FOR: Duration = Duration::from_secs(60);
const SUSPECT_WINDOW: Duration = Duration::from_secs(30 * 60);
/// After trouble that wasn't a crash, the pauses before each try again by itself, the last for as long as it goes on; and how long
/// without such trouble before they start over.
const RETRY_AFTER: [Duration; 4] = [Duration::from_secs(60), Duration::from_secs(5 * 60), Duration::from_secs(30 * 60), Duration::from_secs(60 * 60)];
const TROUBLE_FORGOTTEN: Duration = Duration::from_secs(6 * 60 * 60);
/// How long Windows gets to restart a crashed shell before we do.
const RESTART_GRACE: Duration = Duration::from_secs(12);
/// How long to wait for the crash's event log record.
const RECORD_WAIT: Duration = Duration::from_secs(8);
/// How far back to look for it.
const RECORD_AGE_MS: u64 = 5 * 60 * 1000;
/// Faulting modules that count against us: the TAP itself, and what it drives.
const OURS: &str = "pms_tap";
const SUSPECT: [&str; 6] = ["windows.ui.xaml.dll", "windows.ui.dll", "dcomp.dll", "coremessaging.dll", "twinapi.appcore.dll", "windows.ui.composition.dll"];

/// What kind of giving up it is, which says when it's over.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    /// Explorer crashed, and it looks like ours: until Retry, or the next run.
    Crash,
    /// Hooking it kept failing, but nothing crashed: tried again by itself, later (`retry_due`).
    Trouble,
    /// Another program has the taskbar: until Retry.
    Elsewhere,
}

struct Bench {
    why: Why,
    kind: Kind,
    /// The explorer it happened in: a new one is worth a try at once (`Trouble`).
    explorer: Option<u32>,
    /// When it's tried again by itself (`Trouble`).
    retry_at: Option<Instant>,
}

struct Hooked {
    pid: u32,
    process: HANDLE,
    /// Its exe's name, as the event log records it: explorer.exe, or a drill's stand-in.
    app: String,
}

/// A crash whose record we're waiting for.
struct Crash {
    app: String,
    pid: u32,
    code: u32,
    at: Instant,
}

/// What the faulting module says about the crash.
#[derive(PartialEq)]
enum Blame {
    Ours(String),
    Suspect(String),
    Elsewhere(String),
    Unknown,
}

/// After a crash in XAML: the explorer that crashed, and the new one, since when it's been seen.
struct Settling {
    crashed: u32,
    seen: Option<(u32, Instant)>,
}

pub struct Watchdog {
    hooked: Option<Hooked>,
    pending: Option<Crash>,
    /// Crashes of explorers we had hooked, lately.
    crashes: Vec<Instant>,
    inject_failures: u32,
    /// Injections into the same explorer lately, not counting swaps for another build: which explorer, and when.
    reinjects: (u32, Vec<Instant>),
    /// A crashed shell Windows hasn't brought back yet: when we'll start it.
    restart_at: Option<Instant>,
    /// Why we stopped hooking explorer, and until when.
    benched: Option<Bench>,
    /// The last crash in XAML or what it drives, and the explorer after it, which waits a while before it's hooked.
    suspect: Option<Instant>,
    settling: Option<Settling>,
    /// Trouble that wasn't a crash, lately: how long the next pause before trying again is.
    troubles: Vec<Instant>,
    /// Whether a shell is up, and what to start when none came back: explorer, unless a drill stands in for it.
    pub shell_up: fn() -> bool,
    pub shell: std::path::PathBuf,
}

impl Default for Watchdog {
    fn default() -> Watchdog {
        Watchdog {
            hooked: None,
            pending: None,
            crashes: Vec::new(),
            inject_failures: 0,
            reinjects: (0, Vec::new()),
            restart_at: None,
            benched: None,
            suspect: None,
            settling: None,
            troubles: Vec::new(),
            shell_up,
            shell: r"C:\Windows\explorer.exe".into(),
        }
    }
}

/// `at` is one more of `times`, which keeps those within `window` of it: how many that is.
fn strikes(times: &mut Vec<Instant>, at: Instant, window: Duration) -> usize {
    times.retain(|t| at.saturating_duration_since(*t) < window);
    times.push(at);
    times.len()
}

/// The pause before trying again by itself, with `earlier` such troubles lately.
fn retry_after(earlier: usize) -> Duration {
    RETRY_AFTER[earlier.min(RETRY_AFTER.len() - 1)]
}

impl Watchdog {
    pub fn benched(&self) -> Option<&str> {
        self.benched.as_ref().map(|b| b.why.said.as_str())
    }

    /// What kind of bench it is, and why: in English, and as it was said.
    pub fn bench_kind(&self) -> Option<(Kind, &str, &str)> {
        self.benched.as_ref().map(|b| (b.kind, b.why.english.as_str(), b.why.said.as_str()))
    }

    /// How long until it's tried again by itself, if it will be.
    pub fn retry_in(&self, now: Instant) -> Option<Duration> {
        self.benched.as_ref()?.retry_at.map(|at| at.saturating_duration_since(now))
    }

    /// The pid of the process being watched.
    pub fn watching(&self) -> Option<u32> {
        self.hooked.as_ref().map(|h| h.pid)
    }

    /// Nothing watched or pending: no crash awaiting its record, no shell awaiting a restart.
    pub fn settled(&self) -> bool {
        self.hooked.is_none() && self.pending.is_none() && self.restart_at.is_none()
    }

    /// Start over (the tray's Retry): forget the strikes.
    pub fn retry(&mut self) {
        self.benched = None;
        self.crashes.clear();
        self.inject_failures = 0;
        self.reinjects = (0, Vec::new());
        self.suspect = None;
        self.settling = None;
        self.troubles.clear();
    }

    /// Whether it's time to try again by itself after trouble that wasn't a crash: the pause is over, or `shell` (the taskbar's
    /// explorer now) is another than the one it happened in. Then it's no longer benched, and the strikes start over.
    pub fn retry_due(&mut self, shell: Option<u32>, now: Instant) -> bool {
        let Some(b) = self.benched.as_ref().filter(|b| b.kind == Kind::Trouble) else { return false };
        let new_explorer = shell.is_some() && b.explorer.is_some() && shell != b.explorer;
        if !new_explorer && b.retry_at.is_none_or(|at| now < at) {
            return false;
        }
        log(format!("watchdog: trying Explorer again by itself ({}; trouble {} times lately)", if new_explorer { "a new Explorer" } else { "its pause is over" }, self.troubles.len()));
        self.benched = None;
        self.inject_failures = 0;
        self.reinjects = (0, Vec::new());
        true
    }

    /// Whether the taskbar's explorer `pid` may be hooked now: after a crash in XAML, not until it's been up `SETTLE_FOR`.
    pub fn may_hook(&mut self, pid: Option<u32>, now: Instant) -> bool {
        let Some(s) = self.settling.as_mut() else { return true };
        let Some(pid) = pid.filter(|&p| p != s.crashed) else { return false };
        let since = match s.seen {
            Some((seen, at)) if seen == pid => at,
            _ => {
                s.seen = Some((pid, now));
                log(format!("watchdog: a new Explorer (pid {pid}) after the crash; hooking it once it's been up {} s", SETTLE_FOR.as_secs()));
                now
            }
        };
        if now.saturating_duration_since(since) < SETTLE_FOR {
            return false;
        }
        self.settling = None;
        log("watchdog: the new Explorer has settled; hooking it again");
        true
    }

    /// We injected a TAP into explorer `pid`. Returns why we give up, if this is one replacement too many. `counts`:
    /// false for a deliberate swap (a working TAP of another build, after an update), which says nothing of trouble.
    pub fn injected(&mut self, pid: u32, counts: bool) -> Option<String> {
        self.injected_at(pid, counts, Instant::now())
    }

    fn injected_at(&mut self, pid: u32, counts: bool, now: Instant) -> Option<String> {
        self.inject_failures = 0;
        if self.hooked.as_ref().is_none_or(|h| h.pid != pid) {
            self.watch(pid, "explorer.exe");
        }
        if !counts {
            return None;
        }
        if self.reinjects.0 != pid {
            self.reinjects = (pid, Vec::new());
        }
        // The first injection into an explorer isn't a replacement.
        let replacements = strikes(&mut self.reinjects.1, now, REINJECT_WINDOW).saturating_sub(1);
        (replacements > MAX_REINJECTS).then(|| self.bench_at(Why::of(d::LOST_TAP, &[("n", &replacements)]), Kind::Trouble, Some(pid), now))
    }

    /// Watch process `pid` (whose exe is `app`) as the hooked explorer. The daemon watches explorer; a drill
    /// (examples/watchdog_drill.rs, or PMS_WATCHDOG_DRILL) watches a stand-in that crashes on cue.
    pub fn watch(&mut self, pid: u32, app: &str) {
        self.release();
        match unsafe { OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION, false, pid) } {
            Ok(process) => self.hooked = Some(Hooked { pid, process, app: app.into() }),
            Err(e) => log(format!("watchdog: can't watch {app} (pid {pid}): {e}")),
        }
    }

    /// An injection failed. Returns why we give up, after a few in a row.
    pub fn inject_failed(&mut self, error: &str) -> Option<String> {
        self.inject_failures += 1;
        (self.inject_failures >= MAX_INJECT_FAILURES).then(|| self.bench(Why::of(d::NO_TAP, &[("n", &self.inject_failures), ("error", &error)]), Kind::Trouble))
    }

    /// We give up, for `why`, of `kind`: in the log, in English, and to whoever's told (the tray, a notification), in the language
    /// of now, which is what this returns.
    pub fn bench(&mut self, why: Why, kind: Kind) -> String {
        self.bench_at(why, kind, crate::taskbar_pid(), Instant::now())
    }

    fn bench_at(&mut self, why: Why, kind: Kind, explorer: Option<u32>, now: Instant) -> String {
        let retry_at = (kind == Kind::Trouble).then(|| {
            self.troubles.retain(|t| now.saturating_duration_since(*t) < TROUBLE_FORGOTTEN);
            let after = retry_after(self.troubles.len());
            self.troubles.push(now);
            now + after
        });
        let until = match retry_at {
            Some(at) => format!("trying again by itself in {} min, or at once for a new Explorer", at.saturating_duration_since(now).as_secs().div_ceil(60)),
            None => "leaving Explorer alone until Retry or a restart".into(),
        };
        log(format!("watchdog: {}; {until}", why.english));
        let said = why.said.clone();
        self.benched = Some(Bench { why, kind, explorer, retry_at });
        said
    }

    fn release(&mut self) {
        if let Some(h) = self.hooked.take() {
            unsafe { CloseHandle(h.process) }.ok();
        }
    }

    /// Check on explorer; call about once a second. Returns why we give up, the moment we do.
    pub fn poll(&mut self) -> Option<String> {
        let mut gave_up = None;
        if let Some(h) = &self.hooked
            && unsafe { WaitForSingleObject(h.process, 0) } == WAIT_OBJECT_0
        {
            let mut code = STILL_ACTIVE.0 as u32;
            let _ = unsafe { GetExitCodeProcess(h.process, &mut code) };
            let (pid, app) = (h.pid, h.app.clone());
            self.release();
            // An exception's code, not -1, which is what PowerShell's Stop-Process (and others that end a process) leave.
            if code >= 0x8000_0000 && code != u32::MAX {
                log(format!("watchdog: {app} (pid {pid}) crashed, exception 0x{code:08X}"));
                self.pending = Some(Crash { app, pid, code, at: Instant::now() });
                self.restart_at = Some(Instant::now() + RESTART_GRACE);
            } else {
                log(format!("watchdog: {app} (pid {pid}) was closed (exit code {code}); not starting it again"));
            }
        }
        if let Some(c) = &self.pending {
            let blame = blame(&c.app, c.pid, RECORD_AGE_MS);
            if blame != Blame::Unknown || c.at.elapsed() > RECORD_WAIT {
                let (code, pid) = (c.code, c.pid);
                self.pending = None;
                gave_up = self.judge(blame, code, pid, Instant::now());
            }
        }
        if let Some(at) = self.restart_at {
            if (self.shell_up)() {
                self.restart_at = None;
            } else if Instant::now() >= at {
                self.restart_at = None;
                log(format!("watchdog: no shell came back after the crash; starting {}", self.shell.display()));
                // Windows' own error mode, not ours: a daemon started from a shell that turns crash reporting off (Git
                // Bash does) would pass that on, and a crash of the explorer we started would go unrecorded.
                if let Err(e) = pms_spawn::apart(|| std::process::Command::new(&self.shell).creation_flags(CREATE_DEFAULT_ERROR_MODE.0).spawn()) {
                    log(format!("watchdog: couldn't start Explorer: {e}"));
                }
            }
        }
        gave_up
    }

    /// What a crash of explorer `pid` (exception `code`) means, with what faulted in it.
    fn judge(&mut self, blame: Blame, code: u32, pid: u32, now: Instant) -> Option<String> {
        let often = strikes(&mut self.crashes, now, CRASH_WINDOW) >= MAX_CRASHES;
        let code = format!("0x{code:08X}");
        match blame {
            Blame::Ours(m) => Some(self.bench_at(Why::of(d::CRASHED_OURS, &[("module", &m), ("code", &code)]), Kind::Crash, None, now)),
            Blame::Suspect(m) if self.suspect.is_some_and(|t| now.saturating_duration_since(t) < SUSPECT_WINDOW) => {
                Some(self.bench_at(Why::of(d::CRASHED_IN, &[("module", &m), ("code", &code)]), Kind::Crash, None, now))
            }
            Blame::Suspect(m) if !often => {
                self.suspect = Some(now);
                self.settling = Some(Settling { crashed: pid, seen: None });
                log(format!(
                    "watchdog: the crash was in {m}, where Windows' own taskbar bugs end up too; the next Explorer is hooked once it's been up {} s, and if it crashes again within {} minutes, we stop",
                    SETTLE_FOR.as_secs(),
                    SUSPECT_WINDOW.as_secs() / 60
                ));
                None
            }
            Blame::Elsewhere(m) if !often => {
                log(format!("watchdog: the crash was in {m}, not PimpMyShell; carrying on"));
                None
            }
            Blame::Unknown if !often => {
                log("watchdog: no record of what crashed; carrying on");
                None
            }
            _ => Some(self.bench_at(Why::of(d::CRASHED_OFTEN, &[("n", &self.crashes.len()), ("minutes", &(CRASH_WINDOW.as_secs() / 60))]), Kind::Crash, None, now)),
        }
    }
}

impl Drop for Watchdog {
    fn drop(&mut self) {
        self.release();
    }
}

fn shell_up() -> bool {
    unsafe { FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null()) }.is_ok()
}

/// What the event log says faulted in `app` (process `pid`), from its "Application Error" records of the last
/// `within_ms`.
fn blame(app: &str, pid: u32, within_ms: u64) -> Blame {
    let Some((module, _)) = fault(app, pid, within_ms) else { return Blame::Unknown };
    let lower = module.to_ascii_lowercase();
    if lower.starts_with(OURS) {
        Blame::Ours(module)
    } else if SUSPECT.contains(&lower.as_str()) {
        Blame::Suspect(module)
    } else {
        Blame::Elsewhere(module)
    }
}

/// What the event log says faulted in `app` (process `pid`) within the last `within_ms`: the module, and the exception's code as
/// the record has it (`c0000005`).
pub(crate) fn fault(app: &str, pid: u32, within_ms: u64) -> Option<(String, String)> {
    let query = HSTRING::from(format!("*[System[Provider[@Name='Application Error'] and EventID=1000 and TimeCreated[timediff(@SystemTime) <= {within_ms}]]]"));
    let results = unsafe { EvtQuery(None, w!("Application"), &query, EvtQueryChannelPath.0 | EvtQueryReverseDirection.0) }.ok()?;
    let pid_hex = format!("0x{pid:x}");
    let mut found = None;
    'records: loop {
        let mut events = [0isize; 8];
        let mut n = 0u32;
        if unsafe { EvtNext(results, &mut events, 0, 0, &mut n) }.is_err() {
            break;
        }
        for &event in &events[..n as usize] {
            let event = EVT_HANDLE(event);
            let xml = render(event);
            unsafe { EvtClose(event) }.ok();
            let Some(xml) = xml else { continue };
            let field = |name: &str| {
                let tag = format!("<Data Name='{name}'>");
                xml.find(&tag).map(|i| &xml[i + tag.len()..]).and_then(|rest| rest.split('<').next()).unwrap_or("").to_string()
            };
            if !field("AppName").eq_ignore_ascii_case(app) || !field("ProcessId").eq_ignore_ascii_case(&pid_hex) {
                continue;
            }
            found = Some((field("ModuleName"), field("ExceptionCode")));
            break 'records;
        }
    }
    unsafe { EvtClose(results) }.ok();
    found
}

fn render(event: EVT_HANDLE) -> Option<String> {
    let (mut used, mut count) = (0u32, 0u32);
    let _ = unsafe { EvtRender(None, event, EvtRenderEventXml.0, 0, None, &mut used, &mut count) };
    if used == 0 {
        return None;
    }
    let mut buf = vec![0u16; used as usize / 2 + 1];
    unsafe { EvtRender(None, event, EvtRenderEventXml.0, (buf.len() * 2) as u32, Some(buf.as_mut_ptr().cast()), &mut used, &mut count) }.ok()?;
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    Some(String::from_utf16_lossy(&buf[..len]))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Reads the Application log without error (whatever is in it), and finds nothing for a pid that isn't one.
    #[test]
    fn blame_reads_the_log() {
        assert!(blame("explorer.exe", 3, RECORD_AGE_MS) == Blame::Unknown);
    }

    const MINUTE: Duration = Duration::from_secs(60);

    #[test]
    fn strikes_wear_off() {
        let (t, mut times) = (Instant::now(), Vec::new());
        assert_eq!(strikes(&mut times, t, CRASH_WINDOW), 1);
        assert_eq!(strikes(&mut times, t + 9 * MINUTE, CRASH_WINDOW), 2);
        // The first is more than ten minutes before this one: it's forgotten.
        assert_eq!(strikes(&mut times, t + 11 * MINUTE, CRASH_WINDOW), 2);
        assert_eq!(strikes(&mut times, t + 40 * MINUTE, CRASH_WINDOW), 1);
    }

    #[test]
    fn replacements_count_within_a_window_not_for_an_explorers_life() {
        let (t, me) = (Instant::now(), std::process::id());
        // A replacement every five minutes, for weeks: never too many.
        let mut w = Watchdog::default();
        for i in 0..20 {
            assert!(w.injected_at(me, true, t + i * 5 * MINUTE).is_none(), "the {i}th");
        }
        assert!(w.benched().is_none());
        // Four replacements in a few minutes, after the first injection: one too many.
        let mut w = Watchdog::default();
        for i in 0..4 {
            assert!(w.injected_at(me, true, t + i * MINUTE).is_none());
        }
        assert!(w.injected_at(me, true, t + 4 * MINUTE).is_some());
        assert!(matches!(w.bench_kind(), Some((Kind::Trouble, ..))));
        // Swaps for another build don't count; nor does another explorer's first.
        let mut w = Watchdog::default();
        for i in 0..10 {
            assert!(w.injected_at(me, false, t + i * MINUTE).is_none());
        }
        assert!(w.injected_at(me + 1, true, t).is_none());
    }

    #[test]
    fn trouble_is_tried_again_after_pauses_that_grow_and_start_over() {
        let t = Instant::now();
        let mut w = Watchdog::default();
        let mut pauses = Vec::new();
        let mut at = t;
        for _ in 0..5 {
            w.bench_at(Why::of(d::IMPOSTOR, &[]), Kind::Trouble, Some(1), at);
            let pause = w.retry_in(at).unwrap();
            pauses.push(pause.as_secs() / 60);
            assert!(!w.retry_due(Some(1), at + pause - Duration::from_secs(1)), "not before its time");
            assert!(w.retry_due(Some(1), at + pause));
            assert!(w.benched().is_none());
            at += pause + MINUTE;
        }
        assert_eq!(pauses, [1, 5, 30, 60, 60]);
        // Hours without trouble: the pauses start over.
        let later = at + TROUBLE_FORGOTTEN;
        w.bench_at(Why::of(d::IMPOSTOR, &[]), Kind::Trouble, Some(1), later);
        assert_eq!(w.retry_in(later), Some(MINUTE));
    }

    #[test]
    fn a_new_explorer_is_tried_at_once_and_a_crash_waits_for_retry() {
        let t = Instant::now();
        let mut w = Watchdog::default();
        w.bench_at(Why::of(d::IMPOSTOR, &[]), Kind::Trouble, Some(1), t);
        assert!(!w.retry_due(Some(1), t) && !w.retry_due(None, t), "the same one, or none yet: wait");
        assert!(w.retry_due(Some(2), t));
        // A crash that's ours isn't tried again by itself, however long it's been or whichever explorer it is.
        w.judge(Blame::Ours("pms_tap-1.dll".into()), 0xC000_0005, 1, t);
        assert!(matches!(w.bench_kind(), Some((Kind::Crash, ..))));
        assert_eq!(w.retry_in(t), None);
        assert!(!w.retry_due(Some(2), t + 100 * MINUTE));
        w.retry();
        assert!(w.benched().is_none());
    }

    #[test]
    fn a_crash_in_xaml_gets_one_more_go_on_a_settled_explorer() {
        let t = Instant::now();
        let mut w = Watchdog::default();
        assert!(w.judge(Blame::Suspect("Windows.UI.Xaml.dll".into()), 0xC000_027B, 1, t).is_none(), "not benched for the first");
        assert!(!w.may_hook(None, t) && !w.may_hook(Some(1), t), "nothing, or the one that crashed");
        let seen = t + Duration::from_secs(12);
        assert!(!w.may_hook(Some(2), seen), "a new one, just up");
        assert!(!w.may_hook(Some(2), seen + SETTLE_FOR - Duration::from_secs(1)));
        assert!(w.may_hook(Some(2), seen + SETTLE_FOR));
        assert!(w.may_hook(Some(2), seen + SETTLE_FOR), "and from then on");
        // Crashing in XAML again, soon after (but not so soon that it's two crashes in ten minutes): that's us after all.
        let again = t + 20 * MINUTE;
        assert!(w.judge(Blame::Suspect("Windows.UI.Xaml.dll".into()), 0xC000_027B, 2, again).is_some());
        assert!(matches!(w.bench_kind(), Some((Kind::Crash, ..))));
        // Long after, a crash in XAML is a first again.
        let mut w = Watchdog::default();
        w.judge(Blame::Suspect("dcomp.dll".into()), 0xC000_027B, 1, t);
        assert!(w.judge(Blame::Suspect("dcomp.dll".into()), 0xC000_027B, 2, t + SUSPECT_WINDOW + MINUTE).is_none());
    }

    #[test]
    fn two_crashes_anywhere_in_ten_minutes_still_stop_us() {
        let t = Instant::now();
        let mut w = Watchdog::default();
        assert!(w.judge(Blame::Elsewhere("shell32.dll".into()), 0xC000_0005, 1, t).is_none());
        assert!(w.judge(Blame::Unknown, 0xC000_0005, 2, t + 5 * MINUTE).is_some());
        let mut w = Watchdog::default();
        assert!(w.judge(Blame::Elsewhere("shell32.dll".into()), 0xC000_0005, 1, t).is_none());
        assert!(w.judge(Blame::Elsewhere("shell32.dll".into()), 0xC000_0005, 2, t + 15 * MINUTE).is_none());
    }

    /// Against a record a machine happens to have; set PMS_TEST_CRASH=app,pid,module (pid as in the record's
    /// ProcessId, hex) to run it, e.g. explorer.exe,0x1234,Windows.UI.Xaml.dll.
    #[test]
    #[ignore]
    fn blame_finds_a_real_crash() {
        let spec = std::env::var("PMS_TEST_CRASH").expect("PMS_TEST_CRASH=app,pid,module");
        let [app, pid, module] = spec.split(',').collect::<Vec<_>>()[..] else { panic!("app,pid,module") };
        let pid = u32::from_str_radix(pid.trim_start_matches("0x"), 16).unwrap();
        let found = blame(app, pid, 365 * 24 * 3600 * 1000);
        let expected = if module.to_ascii_lowercase().starts_with(OURS) {
            Blame::Ours(module.into())
        } else if SUSPECT.contains(&module.to_ascii_lowercase().as_str()) {
            Blame::Suspect(module.into())
        } else {
            Blame::Elsewhere(module.into())
        };
        assert!(found == expected);
    }
}
