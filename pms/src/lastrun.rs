//! The run marker, `run.txt`: how the daemon's last run ended, so that the next can tell a crash from a stop.
//!
//! It holds this run's pid, version, when it started, when it was last seen alive (every minute), and its state: `running`,
//! `stopped` (it ended as it should: Exit, `pms daemon stop`, the installer) or `ended` (Windows ended the session: a sign-out,
//! a shutdown). And, while the watchdog has benched it for a crash, why, so that a daemon Windows restarts doesn't hook the
//! taskbar again.
//!
//! At the next start, `running` means it didn't end as it should. Then crash.txt (crash.rs) says what it died of, if it was a
//! panic or a crash it saw; or Windows' event log does, for a crash it didn't; or the PC went down without shutting down (a
//! power cut), which needs no telling; or it just stopped (ended from Task Manager, say), around when it was last seen.

use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::log;

const NAME: &str = "run.txt";
/// How often `alive` is written.
const ALIVE_EVERY: Duration = Duration::from_secs(60);
/// How long before the run was last seen alive a crash record can be from, to be what ended it: one from earlier was a panic a
/// thread survived.
const RECORD_LATE: u64 = 90;

#[derive(Clone, Debug, Default, PartialEq)]
struct Marker {
    pid: u32,
    version: String,
    started: u64,
    alive: u64,
    state: String,
    /// Benched for a crash: why, in English and as it was said.
    bench: Option<(String, String)>,
}

impl Marker {
    fn text(&self) -> String {
        let mut text = format!("pid={}\nversion={}\nstarted={}\nalive={}\nstate={}\n", self.pid, self.version, self.started, self.alive, self.state);
        if let Some((english, said)) = &self.bench {
            text += &format!("bench={}\nbench_said={}\n", one_line(english), one_line(said));
        }
        text
    }

    fn parse(text: &str) -> Marker {
        let mut m = Marker::default();
        let (mut english, mut said) = (None, None);
        for (key, value) in text.lines().filter_map(|l| l.split_once('=')) {
            match key {
                "pid" => m.pid = value.parse().unwrap_or(0),
                "version" => m.version = value.into(),
                "started" => m.started = value.parse().unwrap_or(0),
                "alive" => m.alive = value.parse().unwrap_or(0),
                "state" => m.state = value.into(),
                "bench" => english = Some(value.to_string()),
                "bench_said" => said = Some(value.to_string()),
                _ => {}
            }
        }
        if let (Some(english), Some(said)) = (english, said) {
            m.bench = Some((english, said));
        }
        m
    }
}

fn one_line(s: &str) -> String {
    s.replace(['\r', '\n'], " ")
}

/// What crash.txt says, of the run it's about.
#[derive(Clone, Debug, Default, PartialEq)]
struct Record {
    pid: u32,
    time: u64,
    place: String,
}

impl Record {
    fn parse(text: &str) -> Record {
        let mut r = Record::default();
        for (key, value) in text.lines().filter_map(|l| l.split_once('=')) {
            match key {
                "pid" => r.pid = value.parse().unwrap_or(0),
                "time" => r.time = value.parse().unwrap_or(0),
                "where" => r.place = value.into(),
                _ => {}
            }
        }
        r
    }
}

/// How the last run ended, when it didn't end as it should.
#[derive(Clone, Debug, PartialEq)]
pub struct Incident {
    /// When it stopped, or was last seen (unix seconds).
    pub at: u64,
    /// What stopped it, in a few words of Windows' or the code's: `pmsd.exe, 0xC0000005`, `daemon.rs:2050`.
    pub cause: Option<String>,
    /// It had been benched for a crash of Explorer's: why (English, said).
    pub bench: Option<(String, String)>,
}

#[derive(Debug, PartialEq)]
enum Verdict {
    /// It stopped as it should, or the session ended.
    Fine,
    /// The PC went down without shutting down: nothing to tell.
    PowerLoss,
    Unexpected(Incident),
}

/// How the run `last` ended: `record`, crash.txt; `event`, what Windows' event log says crashed in it; `boot`, when the PC started
/// (unix seconds).
fn judge(last: &Marker, record: Option<&Record>, event: Option<&str>, boot: u64) -> Verdict {
    if last.state != "running" || last.pid == 0 {
        return Verdict::Fine;
    }
    let bench = last.bench.clone();
    if let Some(r) = record.filter(|r| ended_by(r, last)) {
        return Verdict::Unexpected(Incident { at: r.time, cause: (!r.place.is_empty()).then(|| r.place.clone()), bench });
    }
    if let Some(e) = event {
        return Verdict::Unexpected(Incident { at: last.alive, cause: Some(e.into()), bench });
    }
    if boot > last.alive {
        return Verdict::PowerLoss;
    }
    Verdict::Unexpected(Incident { at: last.alive, cause: None, bench })
}

/// Whether the crash record `r` is of the run `last`, and from when it stopped.
fn ended_by(r: &Record, last: &Marker) -> bool {
    r.pid == last.pid && r.time >= last.started && r.time + RECORD_LATE >= last.alive
}

fn path() -> PathBuf {
    pms_tap::data_dir().join(NAME)
}

fn unix_now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// This run's marker, and when it was last written.
static NOW: Mutex<Option<(Marker, Instant)>> = Mutex::new(None);

fn write(m: &Marker) {
    let (to, temp) = (path(), pms_tap::data_dir().join("run.txt.tmp"));
    let _ = std::fs::create_dir_all(pms_tap::data_dir());
    if let Err(e) = std::fs::write(&temp, m.text()).and_then(|()| std::fs::rename(&temp, &to)) {
        log(format!("run marker: {e}"));
    }
}

fn change(f: impl FnOnce(&mut Marker)) {
    let mut now = NOW.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((m, at)) = now.as_mut() {
        f(m);
        m.alive = unix_now();
        *at = Instant::now();
        write(m);
    }
}

/// This run starts (with the daemon's instance mutex held, so the last run is over): returns how the last one ended, if not as it
/// should, and from now on says this one's running.
pub fn begin() -> Option<Incident> {
    let last = std::fs::read_to_string(path()).ok().map(|t| Marker::parse(&t));
    let now = unix_now();
    let verdict = last.as_ref().map(|last| {
        let record = std::fs::read_to_string(crate::crash::record_path()).ok().map(|t| Record::parse(&t));
        let unrecorded = last.state == "running" && !record.as_ref().is_some_and(|r| ended_by(r, last));
        let event = unrecorded.then(|| fault_of(last)).flatten();
        let boot = now.saturating_sub(unsafe { windows::Win32::System::SystemInformation::GetTickCount64() } / 1000);
        judge(last, record.as_ref(), event.as_deref(), boot)
    });
    let marker = Marker { pid: std::process::id(), version: crate::version::CURRENT.to_string(), started: now, alive: now, state: "running".into(), bench: None };
    write(&marker);
    *NOW.lock().unwrap_or_else(|e| e.into_inner()) = Some((marker, Instant::now()));
    match verdict? {
        Verdict::Fine => None,
        Verdict::PowerLoss => {
            log("the last run ended with the PC going off without shutting down (a power cut, or held power button)");
            None
        }
        Verdict::Unexpected(i) => {
            log(format!("the last run (pid {}) stopped unexpectedly{}", last.as_ref().map_or(0, |l| l.pid), i.cause.as_ref().map(|c| format!(": {c}")).unwrap_or_default()));
            Some(i)
        }
    }
}

/// What the event log says crashed in the run `last`, as `module, 0xCODE`.
fn fault_of(last: &Marker) -> Option<String> {
    let exe = std::env::current_exe().ok()?.file_name()?.to_string_lossy().into_owned();
    let within = unix_now().saturating_sub(last.started).saturating_add(60) * 1000;
    let (module, code) = crate::watchdog::fault(&exe, last.pid, within)?;
    Some(format!("{module}, 0x{}", code.trim_start_matches("0x").to_ascii_uppercase()))
}

/// Still running: written once a minute (call it every tick).
pub fn alive() {
    let due = NOW.lock().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|(_, at)| at.elapsed() >= ALIVE_EVERY);
    if due {
        change(|_| {});
    }
}

/// The run ended as it should.
pub fn stopped() {
    crate::switching::ended_well();
    change(|m| m.state = "stopped".into());
}

/// Which process the daemon that's running is: its number, and when its run started (unix seconds), as its marker says.
pub(crate) fn who() -> Option<(u32, u64)> {
    let m = Marker::parse(&std::fs::read_to_string(path()).ok()?);
    (m.state == "running" && m.pid != 0).then_some((m.pid, m.started))
}

/// The run of the process `pid`, another's than this one's, was ended as you asked for it to stop: there's nothing to tell of it.
pub(crate) fn ended_for_you(pid: u32) {
    let Some(mut m) = std::fs::read_to_string(path()).ok().map(|t| Marker::parse(&t)).filter(|m| m.pid == pid) else { return };
    m.state = "stopped".into();
    write(&m);
}

/// Windows is ending the session (WM_ENDSESSION): a sign-out or a shutdown, not a crash.
pub fn ended() {
    crate::switching::ended_well();
    change(|m| m.state = "ended".into());
}

/// Benched for a crash of Explorer's (`Some`), or not any more.
pub fn benched(why: Option<(&str, &str)>) {
    change(|m| m.bench = why.map(|(english, said)| (english.to_string(), said.to_string())));
}

/// `unix` (seconds) as Windows says the time of day where you are, with the date before it if it isn't today.
pub fn local_time(unix: u64) -> String {
    let (date, time) = said_locally(unix);
    if date == said_locally(unix_now()).0 { time } else { format!("{date} {time}") }
}

/// Today's date where you are, in figures, as Windows is set to write it.
pub(crate) fn todays_date() -> String {
    said_locally(unix_now()).0
}

/// `unix` (seconds) as Windows writes the date and the time of day where you are: nothing if it can't.
fn said_locally(unix: u64) -> (String, String) {
    use windows::Win32::Foundation::{FILETIME, SYSTEMTIME};
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn FileTimeToSystemTime(file: *const FILETIME, system: *mut SYSTEMTIME) -> i32;
        fn SystemTimeToTzSpecificLocalTime(zone: *const std::ffi::c_void, utc: *const SYSTEMTIME, local: *mut SYSTEMTIME) -> i32;
        fn GetTimeFormatEx(locale: *const u16, flags: u32, time: *const SYSTEMTIME, format: *const u16, out: *mut u16, room: i32) -> i32;
        fn GetDateFormatEx(locale: *const u16, flags: u32, date: *const SYSTEMTIME, format: *const u16, out: *mut u16, room: i32, calendar: *const u16) -> i32;
    }
    /// TIME_NOSECONDS, DATE_SHORTDATE.
    const NO_SECONDS: u32 = 2;
    const SHORT_DATE: u32 = 1;
    let ticks = (unix + 11_644_473_600) * 10_000_000;
    let file = FILETIME { dwLowDateTime: ticks as u32, dwHighDateTime: (ticks >> 32) as u32 };
    let (mut utc, mut at) = (SYSTEMTIME::default(), SYSTEMTIME::default());
    if unsafe { FileTimeToSystemTime(&file, &mut utc) } == 0 || unsafe { SystemTimeToTzSpecificLocalTime(std::ptr::null(), &utc, &mut at) } == 0 {
        return Default::default();
    }
    let mut buf = [0u16; 128];
    let n = unsafe { GetTimeFormatEx(std::ptr::null(), NO_SECONDS, &at, std::ptr::null(), buf.as_mut_ptr(), buf.len() as i32) };
    let time = String::from_utf16_lossy(&buf[..(n.max(1) - 1) as usize]);
    let n = unsafe { GetDateFormatEx(std::ptr::null(), SHORT_DATE, &at, std::ptr::null(), buf.as_mut_ptr(), buf.len() as i32, std::ptr::null()) };
    (String::from_utf16_lossy(&buf[..(n.max(1) - 1) as usize]), time)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn running(pid: u32) -> Marker {
        Marker { pid, version: "0.1.9".into(), started: 1000, alive: 5000, state: "running".into(), bench: None }
    }

    #[test]
    fn a_marker_reads_back_as_it_was_written() {
        let mut m = running(42);
        assert_eq!(Marker::parse(&m.text()), m);
        m.bench = Some(("Explorer stopped\nworking".into(), "explorer quit".into()));
        let back = Marker::parse(&m.text());
        assert_eq!(back.bench, Some(("Explorer stopped working".into(), "explorer quit".into())), "one line each");
    }

    #[test]
    fn a_stop_and_a_sign_out_are_fine() {
        for state in ["stopped", "ended"] {
            let m = Marker { state: state.into(), ..running(42) };
            assert_eq!(judge(&m, None, Some("pmsd.exe, 0xC0000005"), 0), Verdict::Fine);
        }
    }

    #[test]
    fn a_crash_says_where_it_was() {
        let record = Record { pid: 42, time: 4990, place: "daemon.rs:2050".into() };
        let Verdict::Unexpected(i) = judge(&running(42), Some(&record), None, 0) else { panic!() };
        assert_eq!((i.at, i.cause.as_deref()), (4990, Some("daemon.rs:2050")));
        // Another run's record, an older one of this pid's, or one of this run's from long before it stopped (a panic a thread
        // survived) isn't what stopped it: the event log's word, then.
        for stale in [Record { pid: 7, ..record.clone() }, Record { time: 900, ..record.clone() }, Record { time: 3000, ..record.clone() }] {
            let Verdict::Unexpected(i) = judge(&running(42), Some(&stale), Some("ntdll.dll, 0xC0000374"), 0) else { panic!() };
            assert_eq!((i.at, i.cause.as_deref()), (5000, Some("ntdll.dll, 0xC0000374")));
        }
    }

    #[test]
    fn a_power_cut_needs_no_telling_and_anything_else_is_unexpected() {
        assert_eq!(judge(&running(42), None, None, 6000), Verdict::PowerLoss);
        let Verdict::Unexpected(i) = judge(&running(42), None, None, 100) else { panic!() };
        assert_eq!((i.at, i.cause), (5000, None));
        // What it was benched for goes on to the next run.
        let benched = Marker { bench: Some(("why".into(), "said".into())), ..running(42) };
        let Verdict::Unexpected(i) = judge(&benched, None, None, 100) else { panic!() };
        assert_eq!(i.bench, Some(("why".into(), "said".into())));
    }

    #[test]
    fn a_crash_record_is_read() {
        let r = Record::parse("pid=42\nversion=0.1.9\ntime=4000\nwhat=panic on thread main: x at a.rs:1\nwhere=a.rs:1\nstack=pmsd.exe+0x10\n");
        assert_eq!(r, Record { pid: 42, time: 4000, place: "a.rs:1".into() });
    }

    #[test]
    fn the_time_is_said_as_windows_says_it() {
        let now = unix_now();
        let today = local_time(now);
        assert!(!today.is_empty() && today.chars().any(|c| c.is_ascii_digit()), "{today}");
        assert!(local_time(now - 3 * 24 * 3600).len() > today.len(), "another day has its date");
    }
}
