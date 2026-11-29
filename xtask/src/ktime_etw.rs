//! `cargo xtask ktime --profile` and `--etl`: who's inside the kernel, by driver, with admin.
//!
//! `--profile` starts a private SystemTraceProvider session of its own ("PimpMyShell ktime", EVENT_TRACE_SYSTEM_LOGGER_MODE:
//! Windows 8 on, and not the one global NT Kernel Logger), reads it in real time on a thread of its own, and stops it after the
//! time asked for, on Ctrl+C, or at the start of the next run if this one died. What it asks for:
//!
//! - PROFILE: every processor's instruction pointer, about a thousand times a second, with the thread that was running.
//! - THREAD and PROCESS: for each thread its process (the rundown at the start names those already running).
//! - IMAGE_LOAD: where each process's modules are, to name a user-mode address.
//! - DPC and INTERRUPT: each DPC and ISR as it ends, with its routine and when it began, so how long each driver's take.
//! - SYSTEMCALL (`--syscalls`): each system call's target, by process. A lot of events: only when asked.
//!
//! Kernel addresses are named by the drivers' places (SystemModuleInformation, which gives them to admin only). Each sample is
//! also looked up among the DPCs and ISRs that ran on its processor, so that the time a driver's DPCs took while one of our
//! threads happened to be running is told apart from what that thread asked of the kernel itself.
//!
//! `--etl` instead has Windows Performance Recorder record the same and more (its CPU and GPU profiles) to a file for Windows
//! Performance Analyzer, with call stacks.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{CloseHandle, ERROR_NOT_ALL_ASSIGNED, GetLastError, HANDLE, LUID};
use windows::Win32::Security::{
    AdjustTokenPrivileges, GetTokenInformation, LUID_AND_ATTRIBUTES, LookupPrivilegeValueW, SE_PRIVILEGE_ENABLED, TOKEN_ADJUST_PRIVILEGES, TOKEN_ELEVATION, TOKEN_PRIVILEGES, TOKEN_QUERY,
    TokenElevation,
};
use windows::Win32::System::Console::SetConsoleCtrlHandler;
use windows::Win32::System::Diagnostics::Etw::{
    CONTROLTRACE_HANDLE, CloseTrace, ControlTraceW, EVENT_RECORD, EVENT_TRACE_CONTROL_STOP, EVENT_TRACE_FLAG, EVENT_TRACE_FLAG_DPC, EVENT_TRACE_FLAG_IMAGE_LOAD, EVENT_TRACE_FLAG_INTERRUPT,
    EVENT_TRACE_FLAG_PROCESS, EVENT_TRACE_FLAG_PROFILE, EVENT_TRACE_FLAG_SYSTEMCALL, EVENT_TRACE_FLAG_THREAD, EVENT_TRACE_LOGFILEW, EVENT_TRACE_PROPERTIES, EVENT_TRACE_REAL_TIME_MODE,
    EVENT_TRACE_SYSTEM_LOGGER_MODE, OpenTraceW, PROCESS_TRACE_MODE_EVENT_RECORD, PROCESS_TRACE_MODE_RAW_TIMESTAMP, PROCESS_TRACE_MODE_REAL_TIME, PROCESSTRACE_HANDLE, ProcessTrace, StartTraceW,
    TRACE_PROFILE_INTERVAL, TraceQueryInformation, TraceSampledProfileIntervalInfo, WNODE_FLAG_TRACED_GUID,
};
use windows::Win32::System::Performance::QueryPerformanceFrequency;
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows_core::{BOOL, GUID, PCWSTR, PWSTR, w};

use crate::Result;
use crate::ktime::{KERNEL_SPACE, Modules, Options, Table, heading, kernel_modules, pct, picked, processes, processors, user_modules};

const SESSION: PCWSTR = w!("PimpMyShell ktime");
const SESSION_NAME: &str = "PimpMyShell ktime";
/// The session's own GUID: a system logger names itself, it isn't the kernel's SystemTraceControlGuid.
const SESSION_GUID: GUID = GUID::from_u128(0x6b1f_4f0e_2c4d_4a8e_9d1b_7a3c_5e2f_0d91);

/// The kernel's classic event classes (their MOF GUIDs), as the events carry them.
const PERFINFO: GUID = GUID::from_u128(0xce1dbfb4_137e_4da6_87b0_3f59aa102cbc);
const THREAD: GUID = GUID::from_u128(0x3d6fa8d1_fe05_11d0_9dda_00c04fd7ba7c);
const IMAGE: GUID = GUID::from_u128(0x2cb15d1d_5fc1_11d2_abe1_00a0c911f518);

/// PerfInfo's opcodes: SampledProfile; ThreadedDPC, ISR, DPC, TimerDPC; ISR-MSI; SysClEnter.
const SAMPLE: u8 = 46;
const DPCS: [u8; 3] = [66, 68, 69];
const ISRS: [u8; 2] = [67, 50];
const SYSCALL: u8 = 51;

/// EVENT_HEADER's flags: a 32-bit process's pointers; a processor index rather than number.
const HEADER_32_BIT: u16 = 0x0020;
const HEADER_PROCESSOR_INDEX: u16 = 0x0200;

static STOPPING: AtomicBool = AtomicBool::new(false);
/// Whether our session is running, for Ctrl+C to stop it.
static RUNNING: AtomicBool = AtomicBool::new(false);

/// Whether this runs elevated (an administrator's full token).
pub fn elevated() -> bool {
    let mut token = HANDLE::default();
    if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) }.is_err() {
        return false;
    }
    let mut elevation = TOKEN_ELEVATION::default();
    let mut len = 0;
    let ok = unsafe { GetTokenInformation(token, TokenElevation, Some((&raw mut elevation).cast()), size_of::<TOKEN_ELEVATION>() as u32, &mut len) }.is_ok();
    let _ = unsafe { CloseHandle(token) };
    ok && elevation.TokenIsElevated != 0
}

fn not_elevated(what: &str) -> String {
    format!(
        "ktime {what} needs an elevated terminal: a kernel trace session, and the drivers' addresses, are for administrators only.\n  \
         Open one (Win+X, then Terminal (Admin)), and there either:\n    \
         cd {}; cargo xtask ktime {what}\n  \
         or, without building anything as administrator, the xtask this build already made:\n    \
         {} ktime {what}\n  \
         (cargo xtask ktime, without {what}, needs no admin.)",
        crate::root().display(),
        std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_else(|_| "target\\release\\xtask.exe".into())
    )
}

/// Turns on one of the token's privileges (an administrator has them, off).
pub fn privilege(name: PCWSTR) -> bool {
    let mut token = HANDLE::default();
    if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY, &mut token) }.is_err() {
        return false;
    }
    let mut luid = LUID::default();
    let mut ok = unsafe { LookupPrivilegeValueW(PCWSTR::null(), name, &mut luid) }.is_ok();
    if ok {
        let wanted = TOKEN_PRIVILEGES { PrivilegeCount: 1, Privileges: [LUID_AND_ATTRIBUTES { Luid: luid, Attributes: SE_PRIVILEGE_ENABLED }] };
        ok = unsafe { AdjustTokenPrivileges(token, false, Some(&wanted), 0, None, None) }.is_ok() && unsafe { GetLastError() } != ERROR_NOT_ALL_ASSIGNED;
    }
    let _ = unsafe { CloseHandle(token) };
    ok
}

/// EVENT_TRACE_PROPERTIES with room after it for the session's name (and a log file's, which a real-time one has none of).
fn properties(flags: EVENT_TRACE_FLAG) -> Vec<u64> {
    let bytes = size_of::<EVENT_TRACE_PROPERTIES>() + 2 * 1024;
    let mut buf = vec![0u64; bytes.div_ceil(8)];
    let p = unsafe { &mut *buf.as_mut_ptr().cast::<EVENT_TRACE_PROPERTIES>() };
    p.Wnode.BufferSize = (buf.len() * 8) as u32;
    p.Wnode.Flags = WNODE_FLAG_TRACED_GUID;
    // The QPC: what the DPCs' and ISRs' own start times are counted in, so that they and the events' times are one clock.
    p.Wnode.ClientContext = 1;
    p.Wnode.Guid = SESSION_GUID;
    p.LogFileMode = EVENT_TRACE_REAL_TIME_MODE | EVENT_TRACE_SYSTEM_LOGGER_MODE;
    p.EnableFlags = flags;
    p.BufferSize = 1024;
    p.MinimumBuffers = 4 * processors() as u32 + 16;
    p.MaximumBuffers = p.MinimumBuffers + 128;
    p.FlushTimer = 1;
    p.LoggerNameOffset = size_of::<EVENT_TRACE_PROPERTIES>() as u32;
    buf
}

/// Stops our session if it runs (this run's, or one a run that died left behind): what it lost, if it ran.
fn stop_session() -> Option<(u32, u32)> {
    let mut buf = properties(EVENT_TRACE_FLAG(0));
    let p = buf.as_mut_ptr().cast::<EVENT_TRACE_PROPERTIES>();
    let stopped = unsafe { ControlTraceW(CONTROLTRACE_HANDLE::default(), SESSION, p, EVENT_TRACE_CONTROL_STOP) };
    RUNNING.store(false, Ordering::SeqCst);
    stopped.is_ok().then(|| unsafe { ((*p).EventsLost, (*p).RealTimeBuffersLost) })
}

unsafe extern "system" fn on_ctrl(_kind: u32) -> BOOL {
    STOPPING.store(true, Ordering::SeqCst);
    if RUNNING.load(Ordering::SeqCst) {
        stop_session();
    }
    BOOL(1)
}

/// Waits `secs` seconds, or until Ctrl+C.
fn wait(secs: u64) -> Duration {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(secs) && !STOPPING.load(Ordering::SeqCst) {
        std::thread::sleep(Duration::from_millis(100));
    }
    start.elapsed()
}

// ---------------------------------------------------------------------------------------------
// What the session says

struct Sample {
    ts: i64,
    cpu: u16,
    tid: u32,
    ip: u64,
}

/// A DPC or an ISR: on which processor, from when to when (QPC), whose routine.
struct Span {
    cpu: u16,
    start: i64,
    end: i64,
    routine: u64,
    isr: bool,
}

#[derive(Default)]
struct Collector {
    samples: Vec<Sample>,
    spans: Vec<Span>,
    /// A thread's process, as the Thread events say.
    threads: HashMap<u32, u32>,
    /// (process, base, size, file name), as the Image events say.
    images: Vec<(u32, u64, u64, String)>,
    /// (thread, target) -> how many.
    syscalls: HashMap<(u32, u64), u64>,
    events: u64,
    /// DPCs and ISRs whose times made no sense (began after they ended, or lasted over a second).
    odd: u64,
}

fn read_u32(data: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(data.get(at..at + 4)?.try_into().ok()?))
}

fn read_u64(data: &[u8], at: usize) -> Option<u64> {
    Some(u64::from_le_bytes(data.get(at..at + 8)?.try_into().ok()?))
}

fn read_ptr(data: &[u8], at: usize, size: usize) -> Option<u64> {
    if size == 4 { read_u32(data, at).map(u64::from) } else { read_u64(data, at) }
}

/// The file name at the end of an NT path (\Device\HarddiskVolume3\Windows\System32\ntdll.dll).
fn file_name(path: &str) -> String {
    path.rsplit(['\\', '/']).next().unwrap_or(path).to_string()
}

unsafe extern "system" fn on_event(record: *mut EVENT_RECORD) {
    let Some(r) = (unsafe { record.as_ref() }) else { return };
    let Some(c) = (unsafe { r.UserContext.cast::<Collector>().as_mut() }) else { return };
    c.events += 1;
    let h = &r.EventHeader;
    let data: &[u8] = if r.UserData.is_null() { &[] } else { unsafe { std::slice::from_raw_parts(r.UserData.cast::<u8>(), r.UserDataLength as usize) } };
    let ptr = if h.Flags & HEADER_32_BIT != 0 { 4 } else { 8 };
    let cpu = unsafe { if h.Flags & HEADER_PROCESSOR_INDEX != 0 { r.BufferContext.Anonymous.ProcessorIndex } else { r.BufferContext.Anonymous.Anonymous.ProcessorNumber as u16 } };
    let opcode = h.EventDescriptor.Opcode;
    if h.ProviderId == PERFINFO {
        if opcode == SAMPLE {
            if let (Some(ip), Some(tid)) = (read_ptr(data, 0, ptr), read_u32(data, ptr)) {
                c.samples.push(Sample { ts: h.TimeStamp, cpu, tid, ip });
            }
        } else if DPCS.contains(&opcode) || ISRS.contains(&opcode) {
            if let (Some(start), Some(routine)) = (read_u64(data, 0), read_ptr(data, 8, ptr)) {
                let start = start as i64;
                if start <= h.TimeStamp {
                    c.spans.push(Span { cpu, start, end: h.TimeStamp, routine, isr: ISRS.contains(&opcode) });
                } else {
                    c.odd += 1;
                }
            }
        } else if opcode == SYSCALL
            && let Some(target) = read_ptr(data, 0, ptr)
        {
            *c.syscalls.entry((h.ThreadId, target)).or_default() += 1;
        }
    } else if h.ProviderId == THREAD {
        if let (Some(pid), Some(tid)) = (read_u32(data, 0), read_u32(data, 4)) {
            c.threads.insert(tid, pid);
        }
    } else if h.ProviderId == IMAGE && matches!(opcode, 3 | 10) {
        // ImageBase, ImageSize, ProcessId, CheckSum, TimeDateStamp, Reserved0, DefaultBase, Reserved1-4, FileName.
        let name_at = 3 * ptr + 32;
        if let (Some(base), Some(size), Some(pid)) = (read_ptr(data, 0, ptr), read_ptr(data, ptr, ptr), read_u32(data, 2 * ptr)) {
            let name: Vec<u16> = data.get(name_at..).unwrap_or_default().as_chunks::<2>().0.iter().map(|b| u16::from_le_bytes(*b)).take_while(|&ch| ch != 0).collect();
            c.images.push((pid, base, size, file_name(&String::from_utf16_lossy(&name))));
        }
    }
}

// ---------------------------------------------------------------------------------------------
// The profile

pub fn profile(options: &Options) -> Result {
    if !elevated() {
        return Err(not_elevated("--profile"));
    }
    if !privilege(w!("SeSystemProfilePrivilege")) {
        return Err("couldn't turn on SeSystemProfilePrivilege, which sampling the processors wants".into());
    }
    // To look into every process for its modules, whoever's it is.
    privilege(w!("SeDebugPrivilege"));
    let secs = options.seconds;
    let cpus = processors();
    let mut kernel = kernel_modules();
    let before = processes()?;
    let mut flags = EVENT_TRACE_FLAG_PROFILE | EVENT_TRACE_FLAG_PROCESS | EVENT_TRACE_FLAG_THREAD | EVENT_TRACE_FLAG_IMAGE_LOAD | EVENT_TRACE_FLAG_DPC | EVENT_TRACE_FLAG_INTERRUPT;
    if options.syscalls {
        flags |= EVENT_TRACE_FLAG_SYSTEMCALL;
    }
    if stop_session().is_some() {
        println!("stopped a {SESSION_NAME:?} session an earlier run left behind");
    }
    let mut props = properties(flags);
    let mut session = CONTROLTRACE_HANDLE::default();
    let started = unsafe { StartTraceW(&mut session, SESSION, props.as_mut_ptr().cast()) };
    if started.is_err() {
        return Err(format!("couldn't start the kernel trace session: {:?} (0x{:x})", windows_core::HRESULT::from_win32(started.0).message(), started.0));
    }
    RUNNING.store(true, Ordering::SeqCst);
    let _ = unsafe { SetConsoleCtrlHandler(Some(on_ctrl), true) };
    // How often the processors are sampled, in 100 ns: 1 ms unless something's changed it, for everybody.
    let mut interval = TRACE_PROFILE_INTERVAL::default();
    let queried = unsafe { TraceQueryInformation(CONTROLTRACE_HANDLE::default(), TraceSampledProfileIntervalInfo, (&raw mut interval).cast(), size_of::<TRACE_PROFILE_INTERVAL>() as u32, None) };
    let interval_ms = if queried.is_ok() && interval.Interval > 0 { interval.Interval as f64 / 1e4 } else { 1.0 };

    let collector = Box::into_raw(Box::<Collector>::default());
    let mut name: Vec<u16> = SESSION_NAME.encode_utf16().chain([0]).collect();
    let mut logfile = EVENT_TRACE_LOGFILEW { LoggerName: PWSTR(name.as_mut_ptr()), Context: collector.cast(), ..Default::default() };
    logfile.Anonymous1.ProcessTraceMode = PROCESS_TRACE_MODE_REAL_TIME | PROCESS_TRACE_MODE_EVENT_RECORD | PROCESS_TRACE_MODE_RAW_TIMESTAMP;
    logfile.Anonymous2.EventRecordCallback = Some(on_event);
    let reader = unsafe { OpenTraceW(&mut logfile) };
    if reader.Value == u64::MAX {
        stop_session();
        drop(unsafe { Box::from_raw(collector) });
        return Err(format!("couldn't read the kernel trace session: {}", windows_core::Error::from_thread()));
    }
    println!("ktime --profile: tracing for {secs} s (Ctrl+C stops it sooner); the processors are sampled every {interval_ms} ms");
    let consumer = std::thread::spawn(move || unsafe { ProcessTrace(&[PROCESSTRACE_HANDLE { Value: reader.Value }], None, None) });
    let elapsed = wait(secs).as_secs_f64();
    let lost = stop_session();
    // The reader ends once it's read what was left; if it doesn't, closing the trace ends it.
    let until = Instant::now() + Duration::from_secs(10);
    while !consumer.is_finished() && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(50));
    }
    let _ = unsafe { CloseTrace(reader) };
    let _ = consumer.join();
    let _ = unsafe { SetConsoleCtrlHandler(Some(on_ctrl), false) };
    let c = unsafe { Box::from_raw(collector) };
    let after = processes()?;

    // ---- who's who
    let mut names: HashMap<u32, String> = HashMap::new();
    let mut threads: HashMap<u32, u32> = HashMap::new();
    for p in before.iter().chain(&after) {
        names.insert(p.pid, p.name.clone());
        for t in &p.threads {
            threads.insert(t.tid, p.pid);
        }
    }
    threads.extend(c.threads.iter().map(|(t, p)| (*t, *p)));
    // The idle threads are all thread 0.
    threads.insert(0, 0);
    if kernel.is_empty() {
        for (pid, base, size, name) in &c.images {
            if *pid == 0 || *base >= KERNEL_SPACE {
                kernel.add(*base, *size, name.clone());
            }
        }
        kernel.sort();
    }
    let mut users: HashMap<u32, Modules> = HashMap::new();
    for (pid, base, size, name) in &c.images {
        if *base < KERNEL_SPACE {
            users.entry(*pid).or_default().add(*base, *size, name.clone());
        }
    }
    for m in users.values_mut() {
        m.sort();
    }
    let name_of = |pid: u32| names.get(&pid).cloned().unwrap_or_else(|| format!("pid {pid}"));

    let mut freq = 0i64;
    let _ = unsafe { QueryPerformanceFrequency(&mut freq) };
    let freq = freq.max(1) as f64;
    // One processor's worth of the time, in samples and in QPC ticks.
    let one_samples = elapsed * 1000.0 / interval_ms;
    let one_ticks = elapsed * freq;

    println!(
        "{} events, {} samples ({:.0} a second a processor), {} DPCs and ISRs; lost: {}",
        c.events,
        c.samples.len(),
        c.samples.len() as f64 / elapsed / cpus as f64,
        c.spans.len(),
        match lost {
            Some((0, 0)) => "none".to_string(),
            Some((events, buffers)) => format!("{events} events, {buffers} real-time buffers"),
            None => "? (the session was already stopped)".into(),
        }
    );
    if c.odd > 0 {
        println!("({} DPCs or ISRs had times that made no sense and were left out)", c.odd);
    }
    if kernel.is_empty() {
        println!("(no driver addresses: kernel samples stay unnamed)");
    }
    if c.samples.is_empty() {
        println!("(no samples came at all: something else may hold the profiling source; cargo xtask ktime --etl is the other way)");
    }

    // ---- each sample: whose, and whether it was in a DPC or an ISR
    let mut by_cpu: HashMap<u16, Vec<&Span>> = HashMap::new();
    for s in &c.spans {
        by_cpu.entry(s.cpu).or_default().push(s);
    }
    for spans in by_cpu.values_mut() {
        spans.sort_by_key(|s| s.start);
    }
    // ISRs first: one can interrupt a DPC, and then the sample is the ISR's.
    let inside = |cpu: u16, ts: i64| -> Option<bool> {
        let spans = by_cpu.get(&cpu)?;
        let i = spans.partition_point(|s| s.start <= ts);
        let mut found = None;
        for s in spans[..i].iter().rev().take(8) {
            if s.end >= ts {
                if s.isr {
                    return Some(true);
                }
                found = Some(false);
            }
        }
        found
    };
    #[derive(Default)]
    struct Whose {
        samples: u64,
        user: u64,
        kernel: u64,
        dpc: u64,
        isr: u64,
        kernel_by: HashMap<String, u64>,
        interrupted_by: HashMap<String, u64>,
        user_by: HashMap<String, u64>,
    }
    let mut per_pid: HashMap<u32, Whose> = HashMap::new();
    let mut missing_users: Vec<u32> = Vec::new();
    for s in &c.samples {
        let pid = threads.get(&s.tid).copied().unwrap_or(u32::MAX);
        let w = per_pid.entry(pid).or_default();
        w.samples += 1;
        if s.ip >= KERNEL_SPACE {
            let module = kernel.module(s.ip);
            match inside(s.cpu, s.ts) {
                Some(true) => {
                    w.isr += 1;
                    *w.interrupted_by.entry(module).or_default() += 1;
                }
                Some(false) => {
                    w.dpc += 1;
                    *w.interrupted_by.entry(module).or_default() += 1;
                }
                None => {
                    w.kernel += 1;
                    *w.kernel_by.entry(module).or_default() += 1;
                }
            }
        } else {
            w.user += 1;
            if !users.contains_key(&pid) && !missing_users.contains(&pid) {
                missing_users.push(pid);
            }
            *w.user_by.entry(format!("{:x}", s.ip)).or_default() += 1;
        }
    }
    // User addresses named now: by the Image events, or where those said nothing of a process, by looking into it.
    for pid in missing_users {
        let m = user_modules(pid);
        if !m.is_empty() {
            users.insert(pid, m);
        }
    }
    for (pid, w) in per_pid.iter_mut() {
        let raw = std::mem::take(&mut w.user_by);
        let map = users.get(pid);
        for (ip, n) in raw {
            let ip = u64::from_str_radix(&ip, 16).unwrap_or(0);
            let module = map.map_or("(unknown)".into(), |m| m.module(ip));
            *w.user_by.entry(module).or_default() += n;
        }
    }

    // ---- the whole machine, by mode
    heading("The whole machine, by what the samples caught (% of all processors)");
    let all = (c.samples.len() as f64).max(1.0);
    let idle = per_pid.get(&0).map_or(0, |w| w.samples);
    let sum = |f: fn(&Whose) -> u64| per_pid.iter().filter(|(p, _)| **p != 0).map(|(_, w)| f(w)).sum::<u64>();
    let (user, kern, dpc, isr) = (sum(|w| w.user), sum(|w| w.kernel), sum(|w| w.dpc), sum(|w| w.isr));
    let idle_dpc = per_pid.get(&0).map_or(0, |w| w.dpc + w.isr);
    let mut t = Table::new(&["what", "samples", "% of machine"], "lrr");
    t.row(vec!["user mode".into(), user.to_string(), pct(user as f64, all)]);
    t.row(vec!["kernel mode, in threads".into(), kern.to_string(), pct(kern as f64, all)]);
    t.row(vec!["DPCs (interrupting a thread)".into(), dpc.to_string(), pct(dpc as f64, all)]);
    t.row(vec!["ISRs (interrupting a thread)".into(), isr.to_string(), pct(isr as f64, all)]);
    t.row(vec!["DPCs and ISRs (interrupting idle)".into(), idle_dpc.to_string(), pct(idle_dpc as f64, all)]);
    t.row(vec!["idle".into(), (idle - idle_dpc).to_string(), pct((idle - idle_dpc) as f64, all)]);
    t.print();

    // ---- DPCs and ISRs by driver, timed
    heading("DPCs and ISRs by driver, as timed by their own events (% of one processor)");
    #[derive(Default)]
    struct Timed {
        n: u64,
        ticks: i64,
        max: i64,
    }
    let mut timed: HashMap<(bool, String), Timed> = HashMap::new();
    let mut routines: HashMap<(bool, u64), Timed> = HashMap::new();
    for s in &c.spans {
        let d = s.end - s.start;
        if d as f64 > freq {
            continue;
        }
        for t in [timed.entry((s.isr, kernel.module(s.routine))).or_default(), routines.entry((s.isr, s.routine)).or_default()] {
            t.n += 1;
            t.ticks += d;
            t.max = t.max.max(d);
        }
    }
    let us = |ticks: f64| ticks * 1e6 / freq;
    let mut timed: Vec<_> = timed.into_iter().collect();
    timed.sort_by_key(|(_, t)| -t.ticks);
    let mut t = Table::new(&["kind", "driver", "count", "a second", "ms", "% of one", "avg µs", "max µs"], "llrrrrrr");
    for ((isr, driver), v) in timed.iter().take(20) {
        t.row(vec![
            if *isr { "ISR" } else { "DPC" }.into(),
            driver.clone(),
            v.n.to_string(),
            format!("{:.0}", v.n as f64 / elapsed),
            format!("{:.1}", v.ticks as f64 * 1e3 / freq),
            pct(v.ticks as f64, one_ticks),
            format!("{:.1}", us(v.ticks as f64) / v.n as f64),
            format!("{:.0}", us(v.max as f64)),
        ]);
    }
    t.print();
    let mut routines: Vec<_> = routines.into_iter().collect();
    routines.sort_by_key(|(_, t)| -t.ticks);
    println!("\n  The routines that took longest:");
    let mut t = Table::new(&["kind", "routine", "count", "a second", "% of one", "avg µs"], "llrrrr");
    for ((isr, routine), v) in routines.iter().take(10) {
        t.row(vec![if *isr { "ISR" } else { "DPC" }.into(), kernel.name(*routine), v.n.to_string(), format!("{:.0}", v.n as f64 / elapsed), pct(v.ticks as f64, one_ticks), format!("{:.1}", us(v.ticks as f64) / v.n as f64)]);
    }
    t.print();

    // ---- processes
    let top = |m: &HashMap<String, u64>, of: u64, n: usize| -> String {
        let mut v: Vec<_> = m.iter().collect();
        v.sort_by_key(|(_, n)| std::cmp::Reverse(**n));
        v.iter().take(n).map(|(name, k)| format!("{name} {}%", (100 * **k).checked_div(of).unwrap_or(0))).collect::<Vec<_>>().join(", ")
    };
    heading("Processes, by samples (% of one processor)");
    let mut rows: Vec<(&u32, &Whose)> = per_pid.iter().filter(|(p, _)| **p != 0).collect();
    rows.sort_by_key(|(_, w)| std::cmp::Reverse(w.kernel + w.dpc + w.isr));
    let mut t = Table::new(&["process", "pid", "total", "user", "kernel", "DPC/ISR on it", "kernel, by driver"], "lrrrrrl");
    for (pid, w) in rows.iter().filter(|(p, w)| picked(&name_of(**p), &options.name) || w.kernel + w.dpc + w.isr > 0).take(30) {
        t.row(vec![
            name_of(**pid),
            if **pid == u32::MAX { "?".into() } else { pid.to_string() },
            pct(w.samples as f64, one_samples),
            pct(w.user as f64, one_samples),
            pct(w.kernel as f64, one_samples),
            pct((w.dpc + w.isr) as f64, one_samples),
            top(&w.kernel_by, w.kernel, 4),
        ]);
    }
    t.print();

    // The picked processes together, by name: where in the kernel, where in user mode.
    let mut groups: HashMap<String, (usize, Whose)> = HashMap::new();
    for (pid, w) in &per_pid {
        let name = name_of(*pid);
        if *pid == 0 || !picked(&name, &options.name) {
            continue;
        }
        let g = groups.entry(name).or_default();
        g.0 += 1;
        g.1.samples += w.samples;
        g.1.user += w.user;
        g.1.kernel += w.kernel;
        g.1.dpc += w.dpc;
        g.1.isr += w.isr;
        for (from, to) in [(&w.kernel_by, &mut g.1.kernel_by), (&w.interrupted_by, &mut g.1.interrupted_by), (&w.user_by, &mut g.1.user_by)] {
            for (k, v) in from {
                *to.entry(k.clone()).or_default() += v;
            }
        }
    }
    let mut groups: Vec<_> = groups.into_iter().collect();
    groups.sort_by_key(|(_, (_, w))| std::cmp::Reverse(w.samples));
    for (name, (n, w)) in &groups {
        heading(&format!("{name} ×{n}: {}% of one processor, {}% of it in the kernel", pct(w.samples as f64, one_samples), pct((w.kernel + w.dpc + w.isr) as f64, w.samples as f64)));
        let mut t = Table::new(&["kernel module", "in its threads", "DPC/ISR on them", "% of one"], "lrrr");
        let mut modules: Vec<String> = w.kernel_by.keys().chain(w.interrupted_by.keys()).cloned().collect();
        modules.sort();
        modules.dedup();
        modules.sort_by_key(|m| std::cmp::Reverse(w.kernel_by.get(m).unwrap_or(&0) + w.interrupted_by.get(m).unwrap_or(&0)));
        for m in modules.iter().take(12) {
            let (k, i) = (*w.kernel_by.get(m).unwrap_or(&0), *w.interrupted_by.get(m).unwrap_or(&0));
            t.row(vec![m.clone(), k.to_string(), i.to_string(), pct((k + i) as f64, one_samples)]);
        }
        t.print();
        println!("  user mode: {}", top(&w.user_by, w.user, 8));
    }

    // ---- system calls
    if options.syscalls {
        heading("System calls, by process name and the module they went to");
        let mut by: HashMap<(String, String), u64> = HashMap::new();
        for ((tid, target), n) in &c.syscalls {
            let pid = threads.get(tid).copied().unwrap_or(u32::MAX);
            *by.entry((name_of(pid), kernel.module(*target))).or_default() += n;
        }
        let mut by: Vec<_> = by.into_iter().collect();
        by.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
        let mut t = Table::new(&["process", "into", "a second"], "llr");
        for ((process, module), n) in by.iter().take(30) {
            t.row(vec![process.clone(), module.clone(), format!("{:.0}", *n as f64 / elapsed)]);
        }
        t.print();
    }

    println!(
        "\nHow to read this
  - Samples: each processor's instruction pointer about every {interval_ms} ms, with the thread that was running. A process's
    share of one processor is its samples over one processor's worth ({one_samples:.0} here).
  - \"kernel, in threads\" is a thread's own business in the kernel: its system calls (D3DKMT calls into dxgkrnl, waits),
    its page faults, the GPU driver's kernel half (nvlddmkm) doing what the thread asked.
  - \"DPC/ISR on it\" is drivers' work for the hardware that happened to land while that thread was running. Windows
    counts it as the processor's DPC and interrupt time, not as the thread's (cargo xtask ktime checks that by
    reconciling the sums); it's listed by thread here only to show where it landed.
  - DPC and ISR times come from their own events (their start and end, on the QPC), so the driver table is exact, not
    sampled: dxgkrnl's and nvlddmkm's are the GPU's (a frame done, a fence signalled, a vsync), ndis/tcpip the network's.
  - Without symbols, a kernel module is as far as this goes. For call stacks and functions:
    cargo xtask ktime --etl trace.etl, and open it in Windows Performance Analyzer."
    );
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// A trace for Windows Performance Analyzer

pub fn etl(path: &str, secs: u64) -> Result {
    if !elevated() {
        return Err(not_elevated(&format!("--etl {path}")));
    }
    let wpr = std::env::var_os("SystemRoot").map(|r| std::path::PathBuf::from(r).join("System32").join("wpr.exe")).filter(|p| p.exists()).ok_or("no wpr.exe in System32")?;
    let path = std::path::absolute(path).map_err(|e| format!("{path}: {e}"))?;
    let status = std::process::Command::new(&wpr).args(["-start", "CPU", "-start", "GPU", "-filemode"]).status().map_err(|e| format!("wpr: {e}"))?;
    if !status.success() {
        return Err(format!("wpr -start failed ({status}); if a recording's already going, `wpr -cancel` ends it"));
    }
    let _ = unsafe { SetConsoleCtrlHandler(Some(on_ctrl), true) };
    println!("recording for {secs} s with Windows Performance Recorder (CPU and GPU profiles; Ctrl+C stops it sooner)");
    wait(secs);
    let _ = unsafe { SetConsoleCtrlHandler(Some(on_ctrl), false) };
    let status = std::process::Command::new(&wpr).arg("-stop").arg(&path).arg("PimpMyShell ktime").status().map_err(|e| format!("wpr: {e}"))?;
    if !status.success() {
        return Err(format!("wpr -stop failed ({status})"));
    }
    println!(
        "\nwrote {}
Open it in Windows Performance Analyzer (wpa.exe: \"Windows Performance Analyzer\" in the Microsoft Store, or the Windows
ADK's Windows Performance Toolkit). Worth a look:
  - Computation > CPU Usage (Sampled): by Process, then Module and Stack (load symbols: Trace > Load Symbols).
  - Computation > DPC/ISR Duration: by Module, Function; which driver's work, how long and how often.
  - Computation > CPU Usage (Precise): context switches, who readied whom (ReadyThreadStack).
  - Video > GPU Utilization, and the GPU's queues: what pms-twatch's devices submit and when.",
        path.display()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Hands `on_event` an event of `class` and `opcode` carrying `data`, at `ts`, on processor `cpu`, as a session would.
    fn feed(c: &mut Collector, class: GUID, opcode: u8, ts: i64, cpu: u8, data: &[u8]) {
        let mut data = data.to_vec();
        let mut r = EVENT_RECORD::default();
        r.EventHeader.ProviderId = class;
        r.EventHeader.EventDescriptor.Opcode = opcode;
        r.EventHeader.TimeStamp = ts;
        r.EventHeader.ThreadId = 77;
        r.BufferContext.Anonymous.Anonymous.ProcessorNumber = cpu;
        r.UserData = data.as_mut_ptr().cast();
        r.UserDataLength = data.len() as u16;
        r.UserContext = (c as *mut Collector).cast();
        unsafe { on_event(&mut r) };
    }

    fn bytes(parts: &[&[u8]]) -> Vec<u8> {
        parts.concat()
    }

    #[test]
    fn the_kernels_events_are_read() {
        let mut c = Collector::default();
        // SampledProfile: InstructionPointer, ThreadId, Count, Reserved.
        feed(&mut c, PERFINFO, SAMPLE, 1000, 3, &bytes(&[&0xFFFF_F801_1234_5678u64.to_le_bytes(), &42u32.to_le_bytes(), &1u16.to_le_bytes(), &0u16.to_le_bytes()]));
        // A DPC (InitialTime, Routine) and an ISR (InitialTime, Routine, ReturnValue, Vector, Reserved).
        feed(&mut c, PERFINFO, 68, 2000, 3, &bytes(&[&1900u64.to_le_bytes(), &0xFFFF_F801_0000_1000u64.to_le_bytes()]));
        feed(&mut c, PERFINFO, 67, 2100, 1, &bytes(&[&2090u64.to_le_bytes(), &0xFFFF_F801_0000_2000u64.to_le_bytes(), &[1, 0x60, 0, 0]]));
        // One that ended before it began is no use.
        feed(&mut c, PERFINFO, 66, 100, 0, &bytes(&[&200u64.to_le_bytes(), &1u64.to_le_bytes()]));
        // A system call, whose thread is the header's.
        feed(&mut c, PERFINFO, SYSCALL, 3000, 0, &0xFFFF_F801_0000_3000u64.to_le_bytes());
        // Thread DCStart: ProcessId, TThreadId, and more.
        feed(&mut c, THREAD, 3, 0, 0, &bytes(&[&1234u32.to_le_bytes(), &42u32.to_le_bytes(), &[0; 40]]));
        // Image Load: base, size, pid, checksum, timestamp, reserved, default base, reserved ×4, then the name.
        let name: Vec<u8> = "\\Device\\HarddiskVolume3\\Windows\\System32\\ntdll.dll\0".encode_utf16().flat_map(u16::to_le_bytes).collect();
        let image = bytes(&[&0x7FF8_0000_0000u64.to_le_bytes(), &0x20_0000u64.to_le_bytes(), &1234u32.to_le_bytes(), &[0; 12], &0u64.to_le_bytes(), &[0; 16], &name]);
        feed(&mut c, IMAGE, 10, 0, 0, &image);

        assert_eq!(c.events, 7);
        assert_eq!(c.samples.len(), 1);
        let s = &c.samples[0];
        assert_eq!((s.ts, s.cpu, s.tid, s.ip), (1000, 3, 42, 0xFFFF_F801_1234_5678));
        assert_eq!(c.spans.len(), 2);
        assert_eq!((c.spans[0].cpu, c.spans[0].start, c.spans[0].end, c.spans[0].routine, c.spans[0].isr), (3, 1900, 2000, 0xFFFF_F801_0000_1000, false));
        assert!(c.spans[1].isr && c.spans[1].start == 2090);
        assert_eq!(c.odd, 1);
        assert_eq!(c.syscalls.get(&(77, 0xFFFF_F801_0000_3000)), Some(&1));
        assert_eq!(c.threads.get(&42), Some(&1234));
        assert_eq!(c.images, vec![(1234, 0x7FF8_0000_0000, 0x20_0000, "ntdll.dll".to_string())]);
    }

    #[test]
    fn an_address_is_named_by_its_module() {
        let mut m = Modules::default();
        m.add(0xFFFF_F801_0000_0000, 0x10_0000, "ntoskrnl.exe".into());
        m.add(0xFFFF_F802_0000_0000, 0x1000, "nvlddmkm.sys".into());
        m.sort();
        assert_eq!(m.name(0xFFFF_F802_0000_0123), "nvlddmkm.sys+0x123");
        assert_eq!(m.module(0xFFFF_F801_0000_0000), "ntoskrnl.exe");
        assert_eq!(m.module(0xFFFF_F802_0000_1000), "(kernel, unknown)");
        assert_eq!(m.module(0x1000), "(unknown)");
        assert_eq!(m.module(0), "(start hidden)");
    }
}
