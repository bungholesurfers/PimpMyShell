//! A watch on how much memory PimpMyShell's own programs hold, for the day one of them leaks: a player, the console or the
//! daemon itself with twenty gigabytes to its name, and the PC short of memory for it. Not for a program that's merely big.
//!
//! Every few seconds each of PimpMyShell's processes (procs.rs's `ours`) is asked what it has committed: memory that's its
//! alone, in RAM or paged out, which is what a leak grows. One that stays, for half a minute, over the limit is said once
//! (`Leak`), for the daemon to tell you, or to start again if you've said it may.
//!
//! The limit (`limit`) goes by what the program has needed before, so that somebody with twenty streams at 1080p isn't nagged
//! about the gigabytes those take: five times the most it's held without going over, and never less than 3 GB; but no more
//! than four tenths of the PC's memory, whatever it's needed before. The most each program has held is kept between runs
//! (`memory.txt`, beside the logs' folder), fading a little each start, so that what was needed once isn't the measure for
//! ever; what a program held while it was over the limit never counts.
//!
//! And an eye on Windows' own notification service (WpnUserService), which isn't ours but which PimpMyShell asks things of
//! (toasts.rs), and which users have reported writing to its database without end, and growing: what it's written and how
//! big it is are looked at as well, and said (`Busy`) when they're out of the ordinary, with how many notifications came
//! meanwhile, so that the next report has figures. It's only ever looked at.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX};
use windows::Win32::System::Services::{CloseServiceHandle, ENUM_SERVICE_STATUS_PROCESSW, EnumServicesStatusExW, OpenSCManagerW, SC_ENUM_PROCESS_INFO, SC_MANAGER_ENUMERATE_SERVICE, SERVICE_ACTIVE, SERVICE_WIN32};
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::{GetProcessIoCounters, IO_COUNTERS, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE, TerminateProcess};

/// How often it looks, and how long a process has to stay over its limit.
const EVERY: Duration = Duration::from_secs(10);
const STAYS: Duration = Duration::from_secs(30);
/// The least the limit ever is, and how many times the most a program's held before.
const AT_LEAST: u64 = 3 << 30;
const TIMES_USUAL: u64 = 5;
/// The most the limit ever is: this share of the PC's memory, in hundredths.
const OF_THE_PC: u64 = 40;
/// How much of what a program held before still counts at the next start, in hundredths.
const FADES_TO: u64 = 95;

/// The notification service is out of the ordinary when it's written this much in `WINDOW`, or holds this much: Windows
/// itself writes some 50 KB a notification (measured 2026-11-27), so this is thousands of them a minute, or something else.
const WROTE_MUCH: u64 = 150 << 20;
const HOLDS_MUCH: u64 = 1 << 30;
const WINDOW: Duration = Duration::from_secs(60);
/// And it's said again no sooner than this.
const SAID_AGAIN: Duration = Duration::from_secs(60 * 60);

/// How much a program may have committed before it's taken for a leak: `usual` being the most it's held before, and `ram` the
/// PC's memory (0: unknown).
pub fn limit(usual: u64, ram: u64) -> u64 {
    let by_its_own = AT_LEAST.max(usual.saturating_mul(TIMES_USUAL));
    if ram == 0 { by_its_own } else { by_its_own.min(ram / 100 * OF_THE_PC) }
}

/// A process that's over its limit, and has stayed there.
#[derive(Clone, Debug, PartialEq)]
pub struct Leak {
    pub pid: u32,
    pub program: String,
    /// What it has committed, and the most its program held before, in bytes.
    pub bytes: u64,
    pub usual: u64,
}

/// The notification service, out of the ordinary: what it wrote in the last minute, what it holds, and how many
/// notifications arrived in that minute.
#[derive(Clone, Debug, PartialEq)]
pub struct Busy {
    pub wrote: u64,
    pub holds: u64,
    pub arrived: u64,
}

#[derive(Default)]
pub struct Found {
    pub leaks: Vec<Leak>,
    pub service: Option<Busy>,
}

pub struct Watch {
    next: Instant,
    ram: u64,
    /// For trying it out (`PMS_LEAK_LIMIT`, in megabytes): the limit, whatever a program has needed before.
    tryout: Option<u64>,
    /// Since when each process has been over its limit, and the ones already said.
    over: HashMap<u32, Instant>,
    said: HashSet<u32>,
    /// The most each program has held, without being over.
    usual: HashMap<String, u64>,
    unsaved: bool,
    saved: Instant,
    service: Service,
}

/// What's known of the notification service: the process it's in, and what it had written at each look in the last minute,
/// with how many notifications had arrived by then.
#[derive(Default)]
struct Service {
    pid: Option<u32>,
    looks: VecDeque<(Instant, u64, u64)>,
    said: Option<Instant>,
}

fn file() -> PathBuf {
    pms_tap::data_dir().join("memory.txt")
}

/// What `memory.txt` says: a program and the most it's held on each line.
fn read(text: &str) -> HashMap<String, u64> {
    text.lines().filter_map(|l| l.split_once('\t')).filter_map(|(program, bytes)| Some((program.to_string(), bytes.trim().parse().ok()?))).collect()
}

/// What a process has committed: its alone, in RAM or not. None if it can't be asked.
fn committed(pid: u32) -> Option<u64> {
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut memory = PROCESS_MEMORY_COUNTERS_EX::default();
        let asked = K32GetProcessMemoryInfo(process, (&raw mut memory).cast::<PROCESS_MEMORY_COUNTERS>(), size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32).as_bool();
        let _ = CloseHandle(process);
        asked.then_some(memory.PrivateUsage as u64)
    }
}

/// What a process has written in all, in bytes. None if it can't be asked.
fn written(pid: u32) -> Option<u64> {
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut io = IO_COUNTERS::default();
        let asked = GetProcessIoCounters(process, &mut io).is_ok();
        let _ = CloseHandle(process);
        asked.then_some(io.WriteTransferCount)
    }
}

/// The process Windows' notification service for this user is in (`WpnUserService_<number>`). None if it isn't running, or
/// the services can't be listed.
fn notification_service() -> Option<u32> {
    unsafe {
        let manager = OpenSCManagerW(None, None, SC_MANAGER_ENUMERATE_SERVICE).ok()?;
        // Every running service, in a buffer as big as it says it needs: the first ask says how big.
        let (mut needed, mut count, mut resume) = (0u32, 0u32, 0u32);
        let _ = EnumServicesStatusExW(manager, SC_ENUM_PROCESS_INFO, SERVICE_WIN32, SERVICE_ACTIVE, None, &mut needed, &mut count, Some(&mut resume), None);
        let mut room = vec![0u64; (needed as usize).div_ceil(8) + 512];
        let bytes = std::slice::from_raw_parts_mut(room.as_mut_ptr().cast::<u8>(), room.len() * 8);
        resume = 0;
        let listed = EnumServicesStatusExW(manager, SC_ENUM_PROCESS_INFO, SERVICE_WIN32, SERVICE_ACTIVE, Some(bytes), &mut needed, &mut count, Some(&mut resume), None).is_ok();
        let found = listed
            .then(|| std::slice::from_raw_parts(room.as_ptr().cast::<ENUM_SERVICE_STATUS_PROCESSW>(), count as usize))
            .and_then(|services| services.iter().find(|s| s.lpServiceName.to_string().is_ok_and(|name| name.starts_with("WpnUserService"))).map(|s| s.ServiceStatusProcess.dwProcessId));
        let _ = CloseServiceHandle(manager);
        found.filter(|pid| *pid != 0)
    }
}

impl Default for Watch {
    fn default() -> Watch {
        Watch::new()
    }
}

impl Watch {
    pub fn new() -> Watch {
        let mut memory = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
        let ram = if unsafe { GlobalMemoryStatusEx(&mut memory) }.is_ok() { memory.ullTotalPhys } else { 0 };
        // What was needed before counts for a little less each start.
        let usual = read(&std::fs::read_to_string(file()).unwrap_or_default()).into_iter().map(|(program, bytes)| (program, bytes / 100 * FADES_TO)).collect();
        let now = Instant::now();
        let tryout = std::env::var("PMS_LEAK_LIMIT").ok().and_then(|megabytes| megabytes.parse::<u64>().ok()).map(|megabytes| megabytes << 20);
        Watch { next: now + EVERY, ram, tryout, over: HashMap::new(), said: HashSet::new(), usual, unsaved: true, saved: now, service: Service::default() }
    }

    /// Looks, if it's time: what's newly a leak, and the notification service if it's out of the ordinary. `arrived`: how
    /// many notifications have arrived in all (toasts.rs counts).
    pub fn look(&mut self, now: Instant, arrived: u64) -> Found {
        if now < self.next {
            return Found::default();
        }
        self.next = now + EVERY;
        let holding: Vec<(u32, String, u64)> = crate::procs::ours().into_iter().filter_map(|p| Some((p.pid, p.name, committed(p.pid)?))).collect();
        let leaks = self.weigh(&holding, now);
        if self.unsaved && now.duration_since(self.saved) >= WINDOW {
            let mut lines: Vec<String> = self.usual.iter().map(|(program, bytes)| format!("{program}\t{bytes}\n")).collect();
            lines.sort();
            let _ = std::fs::write(file(), lines.concat());
            (self.unsaved, self.saved) = (false, now);
        }
        Found { leaks, service: self.service(now, arrived) }
    }

    /// What's newly a leak among `holding` (each process, its program and what it has committed); and what each program
    /// has needed is kept up.
    fn weigh(&mut self, holding: &[(u32, String, u64)], now: Instant) -> Vec<Leak> {
        self.over.retain(|pid, _| holding.iter().any(|(p, ..)| p == pid));
        self.said.retain(|pid| holding.iter().any(|(p, ..)| p == pid));
        let mut leaks = Vec::new();
        for (pid, program, bytes) in holding {
            let usual = self.usual.get(program).copied().unwrap_or(0);
            if *bytes <= self.tryout.unwrap_or_else(|| limit(usual, self.ram)) {
                self.over.remove(pid);
                // The most it's held: what the next limit goes by. Saved now and then, not for every megabyte.
                if *bytes > usual {
                    self.unsaved |= *bytes > usual + usual / 10;
                    self.usual.insert(program.clone(), *bytes);
                }
                continue;
            }
            let since = *self.over.entry(*pid).or_insert(now);
            if now.duration_since(since) >= STAYS && self.said.insert(*pid) {
                leaks.push(Leak { pid: *pid, program: program.clone(), bytes: *bytes, usual });
            }
        }
        leaks
    }

    /// The notification service, if it's out of the ordinary and that hasn't been said lately.
    fn service(&mut self, now: Instant, arrived: u64) -> Option<Busy> {
        let s = &mut self.service;
        // The process it's in is found once, and again when that one's gone.
        let wrote = s.pid.and_then(written).or_else(|| {
            s.looks.clear();
            s.pid = notification_service();
            s.pid.and_then(written)
        })?;
        s.looks.push_back((now, wrote, arrived));
        while s.looks.front().is_some_and(|(at, ..)| now.duration_since(*at) > WINDOW) {
            s.looks.pop_front();
        }
        let (_, first, first_arrived) = *s.looks.front()?;
        let busy = Busy { wrote: wrote.saturating_sub(first), holds: s.pid.and_then(committed).unwrap_or(0), arrived: arrived.saturating_sub(first_arrived) };
        let out_of_the_ordinary = busy.wrote > WROTE_MUCH || busy.holds > HOLDS_MUCH;
        if !out_of_the_ordinary || s.said.is_some_and(|at| now.duration_since(at) < SAID_AGAIN) {
            return None;
        }
        s.said = Some(now);
        Some(busy)
    }
}

/// Ends process `pid`, if it's still `program` and still one of PimpMyShell's: whoever started it starts it again, as after
/// any end it didn't ask for. Not this process, which has its own way out.
pub fn end(pid: u32, program: &str) -> Result<(), String> {
    if pid == std::process::id() {
        return Err("it's this one".into());
    }
    if !crate::procs::ours().iter().any(|p| p.pid == pid && p.name.eq_ignore_ascii_case(program)) {
        return Err(format!("{program} (pid {pid}) isn't running any more"));
    }
    unsafe {
        let process = OpenProcess(PROCESS_TERMINATE, false, pid).map_err(|e| e.to_string())?;
        let ended = TerminateProcess(process, 1).map_err(|e| e.to_string());
        let _ = CloseHandle(process);
        ended
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GB: u64 = 1 << 30;

    #[test]
    fn the_limit_goes_by_what_a_program_has_needed_and_by_the_pc() {
        assert_eq!(limit(0, 32 * GB), 3 * GB, "never less than 3 GB");
        assert_eq!(limit(400 << 20, 32 * GB), 3 * GB, "a player of eight sets");
        assert_eq!(limit(2 * GB, 64 * GB), 10 * GB, "twenty streams at 1080p: five times what they took");
        assert_eq!(limit(5 * GB, 64 * GB), 25 * GB);
        assert_eq!(limit(5 * GB, 16 * GB), 16 * GB / 100 * 40, "but never past four tenths of the PC's memory");
        assert_eq!(limit(0, 0), 3 * GB, "a PC that doesn't say how much it has");
    }

    fn watch(ram: u64) -> Watch {
        let now = Instant::now();
        Watch { next: now, ram, tryout: None, over: HashMap::new(), said: HashSet::new(), usual: HashMap::new(), unsaved: false, saved: now, service: Service::default() }
    }

    #[test]
    fn a_program_far_over_what_it_has_needed_for_half_a_minute_is_a_leak_said_once() {
        let (mut w, t) = (watch(32 * GB), Instant::now());
        let holds = |bytes: u64| vec![(7u32, "pms-twatch.exe".to_string(), bytes), (8, "pmsd.exe".to_string(), 60 << 20)];
        assert_eq!(w.weigh(&holds(400 << 20), t), []);
        assert_eq!(w.usual["pms-twatch.exe"], 400 << 20, "what it's needed is learned");
        // It grows past its limit: nothing's said until it's stayed there.
        assert_eq!(w.weigh(&holds(20 * GB), t + Duration::from_secs(10)), []);
        assert_eq!(w.weigh(&holds(21 * GB), t + Duration::from_secs(30)), []);
        let leak = w.weigh(&holds(22 * GB), t + Duration::from_secs(41));
        assert_eq!(leak, [Leak { pid: 7, program: "pms-twatch.exe".into(), bytes: 22 * GB, usual: 400 << 20 }]);
        assert_eq!(w.weigh(&holds(23 * GB), t + Duration::from_secs(60)), [], "said once");
        assert_eq!(w.usual["pms-twatch.exe"], 400 << 20, "and what it held while over is no measure of what it needs");
        // Another process of the same program is another matter; one that dips under and back starts its half minute again.
        let another = vec![(9u32, "pms-twatch.exe".to_string(), 20 * GB)];
        assert_eq!(w.weigh(&another, t + Duration::from_secs(70)), []);
        assert_eq!(w.weigh(&[(9, "pms-twatch.exe".to_string(), GB)], t + Duration::from_secs(80)), []);
        assert_eq!(w.weigh(&another, t + Duration::from_secs(90)), []);
        assert_eq!(w.weigh(&another, t + Duration::from_secs(115)), []);
        assert_eq!(w.weigh(&another, t + Duration::from_secs(121)).len(), 1);
    }

    #[test]
    fn a_program_that_is_only_big_is_not_a_leak() {
        let (mut w, t) = (watch(64 * GB), Instant::now());
        // Twenty streams' worth, got to by steps: each is within five times the one before.
        for (i, gigabytes) in [1, 2, 4, 6, 8].into_iter().enumerate() {
            assert_eq!(w.weigh(&[(7, "pms-twatch.exe".to_string(), gigabytes * GB)], t + Duration::from_secs(60 * i as u64)), []);
        }
        assert_eq!(w.usual["pms-twatch.exe"], 8 * GB);
    }

    #[test]
    fn what_each_program_has_needed_is_read_back() {
        let kept = read("pms-twatch.exe\t419430400\npmsd.exe\t62914560\nnonsense\n");
        assert_eq!(kept.len(), 2);
        assert_eq!(kept["pmsd.exe"], 60 << 20);
    }

    #[test]
    fn the_notification_service_can_be_found_and_asked() {
        // Whatever's running: it's found or it isn't, and what it's written can be asked without falling over.
        if let Some(pid) = notification_service() {
            let _ = (written(pid), committed(pid));
        }
        assert!(committed(std::process::id()).is_some_and(|bytes| bytes > 0));
    }
}
