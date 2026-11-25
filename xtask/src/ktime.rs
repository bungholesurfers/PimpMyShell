//! `cargo xtask ktime`: where the CPU's kernel time goes, and whose it is. Two ways of looking:
//!
//! - Without admin, two snapshots N seconds apart of what the kernel counts anyway (NtQuerySystemInformation): each processor's
//!   idle, user, kernel, DPC and interrupt time; each process's and each thread's user and kernel time, context switches and
//!   where the thread started (Win32StartAddress, given for every thread in one call by SystemExtendedProcessInformation),
//!   mapped to the module it's in. Cheap, and it disturbs nothing.
//! - With admin (`--profile`), a sampling profile by ETW: a private SystemTraceProvider session (a "system logger", Windows 8
//!   on, so the global NT Kernel Logger is left to whoever has it) with the sampled instruction pointer, threads and images for
//!   attributing it, and every DPC and ISR with its routine and how long it ran (ktime_etw.rs).
//!
//! It only ever looks: nothing of PimpMyShell's (or anybody's) is started, stopped or changed, but the ETW session it starts
//! itself, and stops.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use windows::Wdk::System::SystemInformation::{NtQuerySystemInformation, SYSTEM_INFORMATION_CLASS, SystemInterruptInformation, SystemProcessorPerformanceInformation};
use windows::Win32::Foundation::{CloseHandle, HLOCAL, LocalFree};
use windows::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, MODULEENTRY32W, Module32FirstW, Module32NextW, TH32CS_SNAPMODULE, TH32CS_SNAPMODULE32};
use windows::Win32::System::Performance::{PDH_FMT_COUNTERVALUE, PDH_FMT_DOUBLE, PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterValue, PdhOpenQueryW};
use windows::Wdk::System::Threading::{NtQueryInformationThread, ThreadQuerySetWin32StartAddress};
use windows::Win32::System::Threading::{GetThreadDescription, OpenThread, THREAD_QUERY_INFORMATION, THREAD_QUERY_LIMITED_INFORMATION};
use windows_core::PCWSTR;

use crate::Result;

const USAGE: &str = "cargo xtask ktime [--seconds N] [--name PREFIX] [--threads N] [--profile [--syscalls] | --etl PATH]";

/// The processes always shown beside those the name picks, for comparison: what draws the taskbar, composes the screen and
/// mixes the sound, and the kernel's own.
const CONTEXT: &[&str] = &["explorer.exe", "dwm.exe", "audiodg.exe", "System"];

/// SystemModuleInformation: the kernel's modules, the kernel and every driver, with where each is (zero without admin).
const SYSTEM_MODULE_INFORMATION: SYSTEM_INFORMATION_CLASS = SYSTEM_INFORMATION_CLASS(11);
/// SystemExtendedProcessInformation: SystemProcessInformation with each thread's Win32StartAddress too.
const SYSTEM_EXTENDED_PROCESS_INFORMATION: SYSTEM_INFORMATION_CLASS = SYSTEM_INFORMATION_CLASS(57);
/// Where kernel space starts, on x64.
pub const KERNEL_SPACE: u64 = 0xFFFF_8000_0000_0000;

pub struct Options {
    pub seconds: u64,
    pub name: String,
    pub threads: usize,
    pub syscalls: bool,
}

pub fn ktime(rest: &[&str]) -> Result {
    let mut options = Options { seconds: 10, name: "pms".into(), threads: 25, syscalls: false };
    let (mut profile, mut etl) = (false, None);
    let mut args = rest.iter();
    while let Some(arg) = args.next() {
        let mut value = |what: &str| args.next().map(|v| v.to_string()).ok_or(format!("{arg} wants {what}; {USAGE}"));
        match *arg {
            "--seconds" => options.seconds = value("a number of seconds")?.parse().map_err(|_| format!("--seconds wants a whole number; {USAGE}"))?,
            "--name" => options.name = value("the start of a process's name")?,
            "--threads" => options.threads = value("how many")?.parse().map_err(|_| format!("--threads wants a whole number; {USAGE}"))?,
            "--profile" => profile = true,
            "--syscalls" => options.syscalls = true,
            "--etl" => etl = Some(value("a file to write")?),
            other => return Err(format!("{other:?}? {USAGE}")),
        }
    }
    options.seconds = options.seconds.max(1);
    if let Some(path) = etl {
        return crate::ktime_etw::etl(&path, options.seconds);
    }
    if profile {
        return crate::ktime_etw::profile(&options);
    }
    sample(&options)
}

// ---------------------------------------------------------------------------------------------
// What NtQuerySystemInformation says

/// What `class` says, in a buffer that's grown until it fits. A u64 buffer, for the alignment.
pub fn query(class: SYSTEM_INFORMATION_CLASS) -> Result<Vec<u64>> {
    let mut buf = vec![0u64; 64 * 1024];
    for _ in 0..8 {
        let mut needed = 0u32;
        let bytes = (buf.len() * 8) as u32;
        let status = unsafe { NtQuerySystemInformation(class, buf.as_mut_ptr().cast(), bytes, &mut needed) };
        // STATUS_INFO_LENGTH_MISMATCH, STATUS_BUFFER_TOO_SMALL
        if status.0 as u32 == 0xC000_0004 || status.0 as u32 == 0xC000_0023 {
            buf = vec![0u64; (needed.max(bytes * 2) as usize).div_ceil(8) + 4096];
            continue;
        }
        if status.is_err() {
            return Err(format!("NtQuerySystemInformation({}): 0x{:08x}", class.0, status.0 as u32));
        }
        return Ok(buf);
    }
    Err(format!("NtQuerySystemInformation({}): it never fit", class.0))
}

/// SYSTEM_PROCESSOR_PERFORMANCE_INFORMATION, with its reserved fields named (winternl.h hides DpcTime and InterruptTime as
/// Reserved1, InterruptCount as Reserved2). Times in 100 ns.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct ProcessorTimes {
    pub idle: i64,
    /// Includes `idle` (GetSystemTimes says so for the sum of these), and, as the reconciliation in the report checks, the DPCs
    /// and interrupts too.
    pub kernel: i64,
    pub user: i64,
    pub dpc: i64,
    pub interrupt: i64,
    pub interrupts: u32,
    _pad: u32,
}
const _: () = assert!(size_of::<ProcessorTimes>() == 48);

/// SYSTEM_INTERRUPT_INFORMATION, a processor's.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct InterruptCounts {
    pub context_switches: u32,
    pub dpcs: u32,
    pub dpc_rate: u32,
    pub time_increment: u32,
    pub dpc_bypasses: u32,
    pub apc_bypasses: u32,
}
const _: () = assert!(size_of::<InterruptCounts>() == 24);

fn per_processor<T: Copy + Default>(class: SYSTEM_INFORMATION_CLASS, cpus: usize) -> Result<Vec<T>> {
    let buf = query(class)?;
    let all = unsafe { std::slice::from_raw_parts(buf.as_ptr().cast::<T>(), cpus) };
    Ok(all.to_vec())
}

/// How many logical processors the kernel counts times for.
pub fn processors() -> usize {
    let mut info = windows::Win32::System::SystemInformation::SYSTEM_INFO::default();
    unsafe { windows::Win32::System::SystemInformation::GetSystemInfo(&mut info) };
    info.dwNumberOfProcessors as usize
}

#[repr(C)]
struct UnicodeString {
    length: u16,
    maximum: u16,
    buffer: *const u16,
}

/// SYSTEM_PROCESS_INFORMATION, all of it (winternl.h's leaves most out).
#[repr(C)]
struct RawProcess {
    next: u32,
    threads: u32,
    working_set_private: i64,
    hard_faults: u32,
    threads_high: u32,
    cycles: u64,
    create: i64,
    user: i64,
    kernel: i64,
    image: UnicodeString,
    base_priority: i32,
    pid: usize,
    parent: usize,
    handles: u32,
    session: u32,
    key: usize,
    peak_virtual: usize,
    virtual_size: usize,
    page_faults: u32,
    peak_working_set: usize,
    working_set: usize,
    pools: [usize; 4],
    pagefile: usize,
    peak_pagefile: usize,
    private: usize,
    io: [i64; 6],
}
const _: () = assert!(size_of::<RawProcess>() == 256);

/// SYSTEM_EXTENDED_THREAD_INFORMATION: SYSTEM_THREAD_INFORMATION and then where its stack is, where it started as Win32 sees it,
/// its TEB.
#[repr(C)]
struct RawThread {
    kernel: i64,
    user: i64,
    create: i64,
    wait_time: u32,
    start: usize,
    pid: usize,
    tid: usize,
    priority: i32,
    base_priority: i32,
    context_switches: u32,
    state: u32,
    wait_reason: u32,
    stack_base: usize,
    stack_limit: usize,
    win32_start: usize,
    teb: usize,
    reserved: [usize; 3],
}
const _: () = assert!(size_of::<RawThread>() == 136);

#[derive(Clone)]
pub struct Thread {
    pub tid: u32,
    pub create: i64,
    pub kernel: i64,
    pub user: i64,
    pub switches: u32,
    pub start: u64,
    pub state: u32,
    pub wait_reason: u32,
}

#[derive(Clone)]
pub struct Process {
    pub pid: u32,
    pub create: i64,
    pub name: String,
    pub kernel: i64,
    pub user: i64,
    pub cycles: u64,
    pub handles: u32,
    pub page_faults: u32,
    pub threads: Vec<Thread>,
}

/// Every process there is now, with its threads.
pub fn processes() -> Result<Vec<Process>> {
    let buf = query(SYSTEM_EXTENDED_PROCESS_INFORMATION)?;
    let base = buf.as_ptr().cast::<u8>();
    let len = buf.len() * 8;
    let mut out = Vec::new();
    let mut at = 0usize;
    loop {
        if at + size_of::<RawProcess>() > len {
            break;
        }
        let p = unsafe { &*base.add(at).cast::<RawProcess>() };
        let name = if p.pid == 0 {
            "Idle".to_string()
        } else if p.image.buffer.is_null() {
            String::new()
        } else {
            String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(p.image.buffer, p.image.length as usize / 2) })
        };
        let mut threads = Vec::with_capacity(p.threads as usize);
        for i in 0..p.threads as usize {
            let t_at = at + size_of::<RawProcess>() + i * size_of::<RawThread>();
            if t_at + size_of::<RawThread>() > len {
                break;
            }
            let t = unsafe { &*base.add(t_at).cast::<RawThread>() };
            threads.push(Thread { tid: t.tid as u32, create: t.create, kernel: t.kernel, user: t.user, switches: t.context_switches, start: t.win32_start as u64, state: t.state, wait_reason: t.wait_reason });
        }
        out.push(Process { pid: p.pid as u32, create: p.create, name, kernel: p.kernel, user: p.user, cycles: p.cycles, handles: p.handles, page_faults: p.page_faults, threads });
        if p.next == 0 {
            break;
        }
        at += p.next as usize;
    }
    Ok(out)
}

// ---------------------------------------------------------------------------------------------
// Modules: which one an address is in

#[derive(Default, Clone)]
pub struct Modules {
    /// (start, end, name), by start.
    spans: Vec<(u64, u64, String)>,
}

impl Modules {
    pub fn add(&mut self, start: u64, size: u64, name: String) {
        if start != 0 && size != 0 {
            self.spans.push((start, start + size, name));
        }
    }

    pub fn sort(&mut self) {
        self.spans.sort_by_key(|s| s.0);
        self.spans.dedup_by_key(|s| s.0);
    }

    pub fn is_empty(&self) -> bool {
        self.spans.is_empty()
    }

    /// The module `address` is in, and how far in.
    pub fn find(&self, address: u64) -> Option<(&str, u64)> {
        let i = self.spans.partition_point(|s| s.0 <= address);
        let (start, end, name) = self.spans.get(i.checked_sub(1)?)?;
        (address < *end).then(|| (name.as_str(), address - start))
    }

    /// `address` as module+offset, or the bare address.
    pub fn name(&self, address: u64) -> String {
        match self.find(address) {
            Some((name, offset)) => format!("{name}+0x{offset:x}"),
            None if address == 0 => "?".into(),
            None => format!("0x{address:x}"),
        }
    }

    /// The module alone, or what kind of address it is.
    pub fn module(&self, address: u64) -> String {
        match self.find(address) {
            Some((name, _)) => name.to_string(),
            None if address == 0 => "(start hidden)".into(),
            None if address >= KERNEL_SPACE => "(kernel, unknown)".into(),
            None => "(unknown)".into(),
        }
    }
}

/// The kernel and its drivers. Without admin Windows gives their names but not where they are, which leaves this empty.
pub fn kernel_modules() -> Modules {
    let mut modules = Modules::default();
    let Ok(buf) = query(SYSTEM_MODULE_INFORMATION) else { return modules };
    // RTL_PROCESS_MODULES: a count, then RTL_PROCESS_MODULE_INFORMATION each 296 bytes.
    let base = buf.as_ptr().cast::<u8>();
    let count = unsafe { *base.cast::<u32>() } as usize;
    for i in 0..count {
        let at = 8 + i * 296;
        if at + 296 > buf.len() * 8 {
            break;
        }
        let m = unsafe { std::slice::from_raw_parts(base.add(at), 296) };
        let image_base = u64::from_le_bytes(m[16..24].try_into().unwrap());
        let size = u32::from_le_bytes(m[24..28].try_into().unwrap()) as u64;
        let name_at = u16::from_le_bytes(m[38..40].try_into().unwrap()) as usize;
        let path = &m[40..296];
        let end = path.iter().position(|&b| b == 0).unwrap_or(path.len());
        let name = String::from_utf8_lossy(&path[name_at.min(end)..end]).to_string();
        modules.add(image_base, size, name);
    }
    modules.sort();
    modules
}

/// The modules loaded in `pid`, if it may be looked into (one of this user's, or anyone's with admin).
pub fn user_modules(pid: u32) -> Modules {
    let mut modules = Modules::default();
    let Ok(snap) = (unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPMODULE | TH32CS_SNAPMODULE32, pid) }) else { return modules };
    let mut entry = MODULEENTRY32W { dwSize: size_of::<MODULEENTRY32W>() as u32, ..Default::default() };
    let mut more = unsafe { Module32FirstW(snap, &mut entry) }.is_ok();
    while more {
        let end = entry.szModule.iter().position(|&c| c == 0).unwrap_or(entry.szModule.len());
        modules.add(entry.modBaseAddr as u64, entry.modBaseSize as u64, String::from_utf16_lossy(&entry.szModule[..end]));
        more = unsafe { Module32NextW(snap, &mut entry) }.is_ok();
    }
    let _ = unsafe { CloseHandle(snap) };
    modules.sort();
    modules
}

/// Where the thread started, as Win32 sees it (the function given CreateThread), asked of the thread itself: for where
/// SystemExtendedProcessInformation leaves it out, as this Windows does without admin. Any of this user's threads may be asked.
pub fn start_address(tid: u32) -> u64 {
    let Ok(thread) = (unsafe { OpenThread(THREAD_QUERY_INFORMATION, false, tid) }) else { return 0 };
    let mut start = 0usize;
    let status = unsafe { NtQueryInformationThread(thread, ThreadQuerySetWin32StartAddress, (&raw mut start).cast(), size_of::<usize>() as u32, std::ptr::null_mut()) };
    let _ = unsafe { CloseHandle(thread) };
    if status.is_ok() { start as u64 } else { 0 }
}

/// What the thread calls itself (SetThreadDescription), if it says and may be asked.
pub fn description(tid: u32) -> String {
    let Ok(thread) = (unsafe { OpenThread(THREAD_QUERY_LIMITED_INFORMATION, false, tid) }) else { return String::new() };
    let mut out = String::new();
    if let Ok(text) = unsafe { GetThreadDescription(thread) } {
        out = unsafe { text.to_string() }.unwrap_or_default();
        let _ = unsafe { LocalFree(Some(HLOCAL(text.0.cast()))) };
    }
    let _ = unsafe { CloseHandle(thread) };
    out
}

/// Whether the process's name is one asked for: it starts with `prefix`, or it's one always shown.
pub fn picked(name: &str, prefix: &str) -> bool {
    name.to_ascii_lowercase().starts_with(&prefix.to_ascii_lowercase()) || CONTEXT.iter().any(|c| c.eq_ignore_ascii_case(name))
}

// ---------------------------------------------------------------------------------------------
// System-wide rates by PDH, for what's counted nowhere else: system calls

struct Rates {
    query: isize,
    counters: Vec<(&'static str, isize)>,
}

impl Rates {
    fn start() -> Option<Rates> {
        let mut query = Default::default();
        if unsafe { PdhOpenQueryW(PCWSTR::null(), 0, &mut query) } != 0 {
            return None;
        }
        let mut counters = Vec::new();
        for (name, path) in [("system calls/s", windows::core::w!("\\System\\System Calls/sec")), ("context switches/s", windows::core::w!("\\System\\Context Switches/sec"))] {
            let mut counter = Default::default();
            if unsafe { PdhAddEnglishCounterW(query, path, 0, &mut counter) } == 0 {
                counters.push((name, counter.0 as isize));
            }
        }
        unsafe { PdhCollectQueryData(query) };
        Some(Rates { query: query.0 as isize, counters })
    }

    /// Each counter's average over the time since `start`.
    fn finish(self) -> Vec<(&'static str, f64)> {
        use windows::Win32::System::Performance::{PDH_HCOUNTER, PDH_HQUERY};
        let query = PDH_HQUERY(self.query as _);
        unsafe { PdhCollectQueryData(query) };
        let mut out = Vec::new();
        for (name, counter) in self.counters {
            let mut value = PDH_FMT_COUNTERVALUE::default();
            if unsafe { PdhGetFormattedCounterValue(PDH_HCOUNTER(counter as _), PDH_FMT_DOUBLE, None, &mut value) } == 0 {
                out.push((name, unsafe { value.Anonymous.doubleValue }));
            }
        }
        unsafe { PdhCloseQuery(query) };
        out
    }
}

// ---------------------------------------------------------------------------------------------
// Tables

pub struct Table {
    head: Vec<String>,
    rows: Vec<Vec<String>>,
    /// Each column's alignment: true for words, on the left; false for numbers, on the right.
    left: Vec<bool>,
}

impl Table {
    /// A table with `head`, each column aligned as `align` says, a letter a column: 'l' for words, 'r' for numbers.
    pub fn new(head: &[&str], align: &str) -> Table {
        Table { head: head.iter().map(|s| s.to_string()).collect(), rows: Vec::new(), left: align.chars().map(|c| c == 'l').collect() }
    }

    pub fn row(&mut self, cells: Vec<String>) {
        self.rows.push(cells);
    }

    pub fn print(&self) {
        let cols = self.head.len();
        let mut width = vec![0; cols];
        for row in std::iter::once(&self.head).chain(&self.rows) {
            for (i, cell) in row.iter().enumerate().take(cols) {
                width[i] = width[i].max(cell.chars().count());
            }
        }
        for row in std::iter::once(&self.head).chain(&self.rows) {
            let mut line = String::from("  ");
            for (i, cell) in row.iter().enumerate().take(cols) {
                let pad = " ".repeat(width[i] - cell.chars().count());
                if self.left.get(i).copied().unwrap_or(false) {
                    line.push_str(cell);
                    line.push_str(&pad);
                } else {
                    line.push_str(&pad);
                    line.push_str(cell);
                }
                line.push_str("  ");
            }
            println!("{}", line.trim_end());
        }
    }
}

/// `part` of `whole`, as a percentage with one decimal.
pub fn pct(part: f64, whole: f64) -> String {
    if whole <= 0.0 { "-".into() } else { format!("{:.1}", 100.0 * part / whole) }
}

pub fn heading(text: &str) {
    println!("\n{text}\n{}", "-".repeat(text.chars().count()));
}

// ---------------------------------------------------------------------------------------------
// The unelevated sample

/// What changed for a process (or a thread) between the two snapshots, in 100 ns and counts.
#[derive(Default, Clone, Copy)]
struct Delta {
    kernel: i64,
    user: i64,
    switches: i64,
    faults: i64,
    cycles: i64,
}

impl std::ops::AddAssign for Delta {
    fn add_assign(&mut self, o: Delta) {
        self.kernel += o.kernel;
        self.user += o.user;
        self.switches += o.switches;
        self.faults += o.faults;
        self.cycles += o.cycles;
    }
}

/// The context switches of `b`'s threads since `a` (the same process, earlier): a thread's own since then, or all it has if it's
/// new. Those that ended meanwhile are missing, which a process's sum of them would count as negative.
fn thread_switches(b: &Process, a: Option<&Process>) -> i64 {
    let earlier: HashMap<(u32, i64), u32> = a.map(|a| a.threads.iter().map(|t| ((t.tid, t.create), t.switches)).collect()).unwrap_or_default();
    b.threads.iter().map(|t| t.switches as i64 - earlier.get(&(t.tid, t.create)).map_or(0, |s| *s as i64)).sum()
}

fn sample(options: &Options) -> Result {
    let cpus = processors();
    let secs = options.seconds;
    println!("ktime: sampling for {secs} s, {cpus} logical processors; processes starting with {:?}, and {} for comparison", options.name, CONTEXT.join(", "));
    // With admin, every process may be looked into (its modules, its threads' start), the System process's too.
    if crate::ktime_etw::elevated() {
        crate::ktime_etw::privilege(windows::core::w!("SeDebugPrivilege"));
    }
    let kernel = kernel_modules();
    let rates = Rates::start();
    let (cpu_a, int_a, procs_a) = (per_processor::<ProcessorTimes>(SystemProcessorPerformanceInformation, cpus)?, per_processor::<InterruptCounts>(SystemInterruptInformation, cpus)?, processes()?);
    let started = Instant::now();
    std::thread::sleep(Duration::from_secs(secs));
    let (cpu_b, int_b, procs_b) = (per_processor::<ProcessorTimes>(SystemProcessorPerformanceInformation, cpus)?, per_processor::<InterruptCounts>(SystemInterruptInformation, cpus)?, processes()?);
    let elapsed = started.elapsed().as_secs_f64();
    let rates = rates.map(Rates::finish).unwrap_or_default();
    // One CPU's worth of the time, in 100 ns.
    let one = elapsed * 1e7;

    // ---- the processors
    heading("Processors: what each spent its time on (% of that processor)");
    let mut t = Table::new(&["cpu", "busy", "user", "kernel", "DPC", "ISR", "idle", "interrupts/s", "DPCs/s", "switches/s"], "lrrrrrrrrr");
    let mut sum = ProcessorTimes::default();
    let (mut ints, mut dpcs, mut switches) = (0u64, 0u64, 0u64);
    for (i, (a, b)) in cpu_a.iter().zip(&cpu_b).enumerate() {
        let d = ProcessorTimes {
            idle: b.idle - a.idle,
            kernel: b.kernel - a.kernel,
            user: b.user - a.user,
            dpc: b.dpc - a.dpc,
            interrupt: b.interrupt - a.interrupt,
            interrupts: b.interrupts.wrapping_sub(a.interrupts),
            _pad: 0,
        };
        let (ia, ib) = (int_a[i], int_b[i]);
        let (dpc_n, cs_n) = (ib.dpcs.wrapping_sub(ia.dpcs) as u64, ib.context_switches.wrapping_sub(ia.context_switches) as u64);
        let whole = (d.kernel + d.user) as f64;
        let in_kernel = (d.kernel - d.idle - d.dpc - d.interrupt) as f64;
        t.row(vec![
            format!("{i}"),
            pct(whole - d.idle as f64, whole),
            pct(d.user as f64, whole),
            pct(in_kernel, whole),
            pct(d.dpc as f64, whole),
            pct(d.interrupt as f64, whole),
            pct(d.idle as f64, whole),
            format!("{:.0}", d.interrupts as f64 / elapsed),
            format!("{:.0}", dpc_n as f64 / elapsed),
            format!("{:.0}", cs_n as f64 / elapsed),
        ]);
        sum.idle += d.idle;
        sum.kernel += d.kernel;
        sum.user += d.user;
        sum.dpc += d.dpc;
        sum.interrupt += d.interrupt;
        ints += d.interrupts as u64;
        dpcs += dpc_n;
        switches += cs_n;
    }
    let whole = (sum.kernel + sum.user) as f64;
    let in_kernel = (sum.kernel - sum.idle - sum.dpc - sum.interrupt) as f64;
    t.row(vec![
        "all".into(),
        pct(whole - sum.idle as f64, whole),
        pct(sum.user as f64, whole),
        pct(in_kernel, whole),
        pct(sum.dpc as f64, whole),
        pct(sum.interrupt as f64, whole),
        pct(sum.idle as f64, whole),
        format!("{:.0}", ints as f64 / elapsed),
        format!("{:.0}", dpcs as f64 / elapsed),
        format!("{:.0}", switches as f64 / elapsed),
    ]);
    t.print();
    println!("  (\"kernel\" here is kernel mode in threads: the processor's kernel time less idle, DPC and ISR.)");
    for (name, value) in &rates {
        println!("  {name}: {value:.0}");
    }

    // ---- what the kernel time is charged to
    let key = |p: &Process| (p.pid, p.create);
    let before: HashMap<(u32, i64), &Process> = procs_a.iter().map(|p| (key(p), p)).collect();
    let after: HashMap<(u32, i64), &Process> = procs_b.iter().map(|p| (key(p), p)).collect();
    let delta = |b: &Process| -> Delta {
        // The Idle process counts nothing of its own; its threads (one a processor) have the idle time.
        let times = |p: &Process| if p.pid == 0 { (p.threads.iter().map(|t| t.kernel).sum::<i64>(), 0) } else { (p.kernel, p.user) };
        let (kb, ub) = times(b);
        match before.get(&key(b)) {
            Some(a) => {
                let (ka, ua) = times(a);
                Delta { kernel: kb - ka, user: ub - ua, switches: thread_switches(b, Some(a)), faults: b.page_faults as i64 - a.page_faults as i64, cycles: b.cycles as i64 - a.cycles as i64 }
            }
            // Born since: all it has, it spent meanwhile.
            None => Delta { kernel: kb, user: ub, switches: thread_switches(b, None), faults: b.page_faults as i64, cycles: b.cycles as i64 },
        }
    };
    let deltas: Vec<(&Process, Delta)> = procs_b.iter().map(|p| (p, delta(p))).collect();
    let ended = procs_a.iter().filter(|p| !after.contains_key(&key(p))).count();
    let threads_kernel: i64 = deltas.iter().filter(|(p, _)| p.pid != 0).map(|(_, d)| d.kernel).sum();
    let threads_user: i64 = deltas.iter().filter(|(p, _)| p.pid != 0).map(|(_, d)| d.user).sum();
    let busy_kernel = sum.kernel - sum.idle;
    let ms = |t: i64| t as f64 / 1e4;
    heading("Where the processors' kernel time is charged (ms, all processors together)");
    println!("  processors' kernel time, less idle:      {:>9.0} ms", ms(busy_kernel));
    println!("  threads' kernel time (every process):    {:>9.0} ms", ms(threads_kernel));
    println!("  DPCs + ISRs (the processors' own count): {:>9.0} ms", ms(sum.dpc + sum.interrupt));
    let rest_with = busy_kernel - threads_kernel - sum.dpc - sum.interrupt;
    let rest_without = busy_kernel - threads_kernel;
    println!("  left over if DPC/ISR are not in threads: {:>9.0} ms", ms(rest_with));
    println!("  left over if they are:                   {:>9.0} ms", ms(rest_without));
    println!("  processors' user time {:.0} ms, threads' {:.0} ms", ms(sum.user), ms(threads_user));
    let dpc_isr = (sum.dpc + sum.interrupt) as f64;
    if dpc_isr > 0.0 {
        let verdict = if (rest_with as f64).abs() < (rest_without as f64).abs() {
            "the sums balance with DPC and ISR time apart from the threads': it isn't in any thread's (or process's) kernel time, \
             only in the processors'. It's the \"Interrupts\" row below, not anybody's."
        } else {
            "the sums balance with DPC and ISR time inside the threads' kernel time: here it's charged to the thread it interrupted."
        };
        println!("  so {verdict}");
    }
    if ended > 0 {
        println!("  ({ended} processes ended meanwhile; their time since the first snapshot is missing from the threads' sum.)");
    }

    // ---- processes
    let mut groups: HashMap<String, (usize, Delta, u32, i64, usize)> = HashMap::new();
    let mut picked_rows: Vec<(&Process, Delta, i64)> = Vec::new();
    for (p, d) in &deltas {
        if p.pid == 0 || !picked(&p.name, &options.name) {
            continue;
        }
        let handles_before = before.get(&key(p)).map_or(0, |a| a.handles as i64);
        let g = groups.entry(p.name.clone()).or_default();
        g.0 += 1;
        g.1 += *d;
        g.2 += p.handles;
        g.3 += p.handles as i64 - handles_before;
        g.4 += p.threads.len();
        picked_rows.push((p, *d, p.handles as i64 - handles_before));
    }
    picked_rows.sort_by_key(|(_, d, _)| -d.kernel);
    heading("Processes (% of one processor; machine = % of all of them)");
    let head = ["process", "pid", "kernel", "user", "total", "machine", "kernel/total", "switches/s", "faults/s", "handles", "Δhandles", "threads", "Gcycles/s"];
    let mut t = Table::new(&head, "lrrrrrrrrrrrr");
    let row = |name: String, pid: String, d: &Delta, handles: String, dh: String, threads: String| {
        vec![
            name,
            pid,
            pct(d.kernel as f64, one),
            pct(d.user as f64, one),
            pct((d.kernel + d.user) as f64, one),
            pct((d.kernel + d.user) as f64, one * cpus as f64),
            pct(d.kernel as f64, (d.kernel + d.user) as f64),
            format!("{:.0}", d.switches as f64 / elapsed),
            format!("{:.0}", d.faults as f64 / elapsed),
            handles,
            dh,
            threads,
            format!("{:.2}", d.cycles as f64 / elapsed / 1e9),
        ]
    };
    for (p, d, dh) in &picked_rows {
        t.row(row(p.name.clone(), p.pid.to_string(), d, p.handles.to_string(), format!("{dh:+}"), p.threads.len().to_string()));
    }
    let pseudo = |time: i64| Delta { kernel: time, ..Default::default() };
    t.row(row("Interrupts (DPC+ISR)".into(), "-".into(), &pseudo(sum.dpc + sum.interrupt), "-".into(), "-".into(), "-".into()));
    t.row(row("Idle".into(), "0".into(), &pseudo(sum.idle), "-".into(), "-".into(), cpus.to_string()));
    t.print();
    let mut grouped: Vec<_> = groups.iter().filter(|(_, g)| g.0 > 1).collect();
    grouped.sort_by_key(|(_, g)| -g.1.kernel);
    if !grouped.is_empty() {
        println!("\n  Together, by name:");
        let mut t = Table::new(&head, "lrrrrrrrrrrrr");
        for (name, (n, d, handles, dh, threads)) in grouped {
            t.row(row(format!("{name} ×{n}"), "-".into(), d, handles.to_string(), format!("{dh:+}"), threads.to_string()));
        }
        t.print();
    }

    // The most kernel time anywhere, whatever it's called: what else there is to know about.
    let mut top: Vec<&(&Process, Delta)> = deltas.iter().filter(|(p, _)| p.pid != 0).collect();
    top.sort_by_key(|(_, d)| -d.kernel);
    heading("The most kernel time, any process");
    let mut t = Table::new(&["process", "pid", "kernel", "user", "switches/s", "picked"], "lrrrrl");
    for (p, d) in top.iter().take(12) {
        t.row(vec![p.name.clone(), p.pid.to_string(), pct(d.kernel as f64, one), pct(d.user as f64, one), format!("{:.0}", d.switches as f64 / elapsed), if picked(&p.name, &options.name) { "yes".into() } else { "".into() }]);
    }
    t.print();

    // ---- threads
    let mut modules: HashMap<u32, Modules> = HashMap::new();
    let mut hidden = 0;
    struct ThreadRow {
        process: String,
        pid: u32,
        tid: u32,
        d: Delta,
        start: String,
        module: String,
        state: u32,
        wait_reason: u32,
    }
    let mut rows = Vec::new();
    for (p, ..) in &picked_rows {
        let map = modules.entry(p.pid).or_insert_with(|| if p.pid == 4 { kernel.clone() } else { user_modules(p.pid) });
        let earlier: HashMap<(u32, i64), &Thread> = before.get(&key(p)).map(|a| a.threads.iter().map(|t| ((t.tid, t.create), t)).collect()).unwrap_or_default();
        for th in &p.threads {
            let d = match earlier.get(&(th.tid, th.create)) {
                Some(a) => Delta { kernel: th.kernel - a.kernel, user: th.user - a.user, switches: th.switches as i64 - a.switches as i64, ..Default::default() },
                None => Delta { kernel: th.kernel, user: th.user, switches: th.switches as i64, ..Default::default() },
            };
            let start = if th.start != 0 { th.start } else { start_address(th.tid) };
            if start == 0 {
                hidden += 1;
            }
            rows.push(ThreadRow { process: p.name.clone(), pid: p.pid, tid: th.tid, d, start: map.name(start), module: map.module(start), state: th.state, wait_reason: th.wait_reason });
        }
    }
    heading("Threads by where they started, by process name (% of one processor)");
    let mut by: HashMap<(String, String), (usize, Delta)> = HashMap::new();
    for r in &rows {
        let e = by.entry((r.process.clone(), r.module.clone())).or_default();
        e.0 += 1;
        e.1 += r.d;
    }
    let mut by: Vec<_> = by.into_iter().collect();
    by.sort_by_key(|(_, (_, d))| -(d.kernel + d.user));
    let mut t = Table::new(&["process", "start module", "threads", "kernel", "user", "kernel/total", "switches/s"], "llrrrrr");
    for ((process, module), (n, d)) in by.iter().filter(|(_, (_, d))| d.kernel + d.user > 0).take(30) {
        t.row(vec![process.clone(), module.clone(), n.to_string(), pct(d.kernel as f64, one), pct(d.user as f64, one), pct(d.kernel as f64, (d.kernel + d.user) as f64), format!("{:.0}", d.switches as f64 / elapsed)]);
    }
    t.print();

    rows.sort_by_key(|r| -(r.d.kernel * 4 + r.d.user));
    heading(&format!("The {} threads with the most kernel time (% of one processor)", options.threads));
    let mut t = Table::new(&["process", "pid", "tid", "kernel", "user", "switches/s", "now", "start", "description"], "lrrrrrlll");
    for r in rows.iter().filter(|r| r.d.kernel + r.d.user > 0).take(options.threads) {
        t.row(vec![
            r.process.clone(),
            r.pid.to_string(),
            r.tid.to_string(),
            pct(r.d.kernel as f64, one),
            pct(r.d.user as f64, one),
            format!("{:.0}", r.d.switches as f64 / elapsed),
            state(r.state, r.wait_reason),
            r.start.clone(),
            description(r.tid),
        ]);
    }
    t.print();
    if hidden > 0 {
        println!("  ({hidden} threads' start addresses were hidden: the System process's, and other users', want admin.)");
    }
    if kernel.is_empty() {
        println!("  (Without admin Windows doesn't say where the drivers are, so kernel addresses stay unnamed.)");
    }

    println!(
        "\nHow to read this
  - Percentages of one processor: 100 is a whole core's worth; \"machine\" divides by the {cpus} there are.
  - DPC and ISR are the processor's own counts of time in deferred procedure calls and interrupt service routines (drivers'
    work for the hardware: the GPU's, the network's, storage's). The reconciliation above says whether that time also shows
    in any thread's kernel time.
  - A thread's kernel time is what it spent in system calls and page faults, and what the kernel did on its behalf (waits,
    D3DKMT calls into dxgkrnl, the GPU driver's kernel half for its submissions). Context switches/s are its waits and
    wake-ups: many short ones mean a thread that's busy waiting on something.
  - Threads are grouped by the module they started in: ntdll.dll for the thread pool's workers (whose work can be anybody's),
    the exe's own for ours, a DLL for those it made (mfplat, the GPU's user-mode driver nvwgf2umx, and so on).
  - Times come from the kernel's clock ticks (about 15.6 ms), so a thread with a few ms over the run is noise.
  - Run from an elevated terminal, this same sample can name the System process's threads by the driver each started in
    (dxgkrnl, dxgmms2, nvlddmkm...), and dwm's and audiodg's threads by module.
  - Who's inside the kernel, by driver, and how long each driver's DPCs and ISRs take: cargo xtask ktime --profile (admin)."
    );
    Ok(())
}

/// What the thread is doing now, as the kernel says (KTHREAD_STATE, and KWAIT_REASON if it waits).
fn state(state: u32, reason: u32) -> String {
    const REASONS: &[&str] = &[
        "Executive", "FreePage", "PageIn", "PoolAllocation", "DelayExecution", "Suspended", "UserRequest", "WrExecutive", "WrFreePage", "WrPageIn", "WrPoolAllocation", "WrDelayExecution", "WrSuspended", "WrUserRequest", "WrEventPair", "WrQueue",
        "WrLpcReceive", "WrLpcReply", "WrVirtualMemory", "WrPageOut", "WrRendezvous", "WrKeyedEvent", "WrTerminated", "WrProcessInSwap", "WrCpuRateControl", "WrCalloutStack", "WrKernel", "WrResource", "WrPushLock", "WrMutex", "WrQuantumEnd",
        "WrDispatchInt", "WrPreempted", "WrYieldExecution", "WrFastMutex", "WrGuardedMutex", "WrRundown", "WrAlertByThreadId", "WrDeferredPreempt", "WrPhysicalFault", "WrIoRing", "WrMdlCache", "WrRcu",
    ];
    match state {
        2 => "running".into(),
        1 => "ready".into(),
        5 => REASONS.get(reason as usize).map_or(format!("wait {reason}"), |r| r.to_string()),
        _ => format!("state {state}"),
    }
}

