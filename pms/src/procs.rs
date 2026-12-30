//! PimpMyShell's own processes, for the settings to list: the daemon and everything it started (the console, the game in
//! it, Twatch TV's players and whatever those started), and the settings and the command line themselves. For each, how
//! much of the processor it's had so far, to tell how busy it is between two looks, and how much memory is its alone.
//!
//! Its memory is its private working set: what's in RAM just now that no other process shares. Not its commit, which counts
//! what it's only reserved; and not its whole working set, which counts every DLL's pages again for each process using them.
//! It's what Task Manager's "Memory" column shows.
//!
//! How long it's had a processor is counted in processor cycles, which Windows keeps exactly, to the switch from one
//! thread to the next. The times it also keeps (what `GetProcessTimes` gives) are only added to at each tick of its clock,
//! some 64 times a second, by whichever thread happens to be running then: between two looks two seconds apart on a
//! machine of a dozen processors, one tick is a twentieth of a percent, and a process that works in bursts shorter than a
//! tick can do a good deal and be charged nothing. Cycles don't miss it.
//!
//! All of that is in the list the system keeps of every process and thread, which one call gives (`Look`): who started
//! whom, each one's cycles, times and memory, and what it's asked of files and devices, and for each thread how often it's
//! been woken. A process is opened only to see where its program is (`belongs`). The same list is what the settings' count of
//! what each process asks of Windows starts from (activity.rs).
//!
//! And how much of the graphics card each is using, and how much of its memory (`Gpus`): from the counters Windows keeps
//! for every process and every card, which are what Task Manager's GPU columns show. The card Windows makes up out of the
//! processor, for when there's none (the Microsoft Basic Render Driver, WARP), isn't counted: work on that is processor
//! work, and is in the processor's column already.

use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};

/// The programs that are PimpMyShell's, whoever started them.
const OURS: [&str; 7] = ["pmsd.exe", "pms-gui.exe", "pms.exe", crate::parts::PIMPBOX, crate::parts::POOM, "pms-twatch.exe", crate::fetch::FETCH];

/// One of them, as it is now.
#[derive(Clone, Debug, PartialEq)]
pub struct Proc {
    pub pid: u32,
    /// What it's called: its program, and what that is where the name doesn't say.
    pub name: String,
    /// How many processes are between it and the one it descends from: for showing who started what.
    pub depth: usize,
    /// How long it's had a processor in all, in 100-nanosecond steps: user and kernel.
    pub busy: u64,
    /// Its private working set, in bytes.
    pub private: u64,
    /// When it started, as Windows counts time: what tells it from another process that's been given its number since.
    pub started: u64,
    /// How long Windows has worked on its behalf, in the kernel, in 100-nanosecond steps. By the clock's ticks: see above.
    pub kernel: u64,
    /// How many times it's asked something of a file, a pipe or a device: its reads, its writes and everything else,
    /// which Windows counts apart and are added up here. (What it asks of the graphics card isn't among them: activity.rs.)
    pub asked: u64,
}

/// A thread of a process, as the system's list has it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Thread {
    pub tid: u32,
    /// When it started: a thread's number, too, is given out again.
    pub started: u64,
    /// How many times it's been given a processor, having been without one: its context switches, which Windows counts
    /// exactly, in 32 bits that go around.
    pub switches: u32,
}

/// The thread of Explorer's that draws the taskbar, as of a look (`Look::taskbar`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TaskbarThread {
    pub thread: Thread,
    /// The cycles it's had of a processor: None if Windows won't say.
    pub cycles: Option<u64>,
}

/// How many processors there are: what a process's share of them is out of.
pub fn processors() -> u32 {
    std::thread::available_parallelism().map_or(1, |n| n.get() as u32)
}

/// SYSTEM_PROCESS_INFORMATION, all of it (winternl.h's leaves most out): an entry of the list the system keeps of every
/// process, which is what Task Manager reads. The 64-bit layout, which is the only Windows this runs on. Its threads come
/// right after it, `threads` of them.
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
    image_length: u16,
    image_maximum: u16,
    image: usize,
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
    /// How many reads, writes and other operations, and then how many bytes of each.
    io: [i64; 6],
}
const _: () = assert!(size_of::<RawProcess>() == 256 && std::mem::offset_of!(RawProcess, pid) == 80 && std::mem::offset_of!(RawProcess, io) == 208);

/// SYSTEM_THREAD_INFORMATION: a thread of the process before it in the list.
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
}
const _: () = assert!(size_of::<RawThread>() == 80 && std::mem::offset_of!(RawThread, tid) == 48 && std::mem::offset_of!(RawThread, context_switches) == 64);

/// A process, as the system's list has it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Listed {
    /// Where its entry is in the list, for its threads.
    at: usize,
    pub(crate) pid: u32,
    parent: u32,
    session: u32,
    pub(crate) name: String,
    pub(crate) started: u64,
    pub(crate) cycles: u64,
    /// In user mode and in the kernel, in 100-nanosecond steps.
    pub(crate) times: (u64, u64),
    /// Its private working set, in bytes.
    pub(crate) private: u64,
    asked: u64,
    /// Its commit: the private bytes it has, in RAM, in the pagefile or never touched yet.
    pub(crate) commit: u64,
    /// How many bytes it has read and written, of files, pipes and devices: what's read from the cache counts as much as what
    /// came off a disk, and what Windows writes for it later doesn't count at all.
    pub(crate) moved: u64,
}

#[cfg(test)]
impl Listed {
    /// One made up, for tests of what's made of the list: (pid, name, started), its cycles, the bytes it moved, its private working
    /// set and its commit.
    pub(crate) fn made_up(pid: u32, name: &str, started: u64, cycles: u64, moved: u64, private: u64, commit: u64) -> Listed {
        Listed { at: 0, pid, parent: 0, session: 1, name: name.into(), started, cycles, times: (0, 0), private, asked: 0, commit, moved }
    }
}

/// A look at every process there is: the list the system keeps, with every thread of each, which Windows hands over in one
/// call (a millisecond or so, for a couple of hundred processes) and without opening any of them. So it says as much of a
/// process this user isn't let open (the Desktop Window Manager) as of his own.
pub struct Look {
    /// The list as Windows wrote it: in 64-bit words, for the alignment its entries want.
    room: Vec<u64>,
    /// How many bytes of that Windows filled.
    filled: usize,
    all: Vec<Listed>,
}

impl Default for Look {
    fn default() -> Look {
        Look::new()
    }
}

impl Look {
    /// The processes there are now. None at all if Windows won't say, which it always has.
    pub fn new() -> Look {
        #[link(name = "ntdll")]
        unsafe extern "system" {
            fn NtQuerySystemInformation(class: i32, to: *mut core::ffi::c_void, room: u32, needed: *mut u32) -> i32;
        }
        const PROCESSES: i32 = 5;
        let mut room = vec![0u64; 1 << 16];
        for _ in 0..6 {
            let mut needed = 0u32;
            let status = unsafe { NtQuerySystemInformation(PROCESSES, room.as_mut_ptr().cast(), (room.len() * 8) as u32, &mut needed) };
            if status == 0 {
                // What it says it filled, where it says: and never more than there's room for.
                let filled = if needed == 0 { room.len() * 8 } else { (needed as usize).min(room.len() * 8) };
                let all = listed(bytes_of(&room, filled), room.as_ptr() as usize);
                return Look { room, filled, all };
            }
            // Not enough room: as much as it says, and some over, as the list grows while it's asked for.
            room = vec![0u64; (needed as usize).max(room.len() * 8).div_ceil(8) + 8192];
        }
        Look { room: Vec::new(), filled: 0, all: Vec::new() }
    }

    fn one(&self, pid: u32) -> Option<&Listed> {
        self.all.iter().find(|p| p.pid == pid)
    }

    /// Every process in the list, as it has them: for who's using what (tops.rs).
    pub(crate) fn all(&self) -> &[Listed] {
        &self.all
    }

    fn proc(&self, p: &Listed, name: String, depth: usize) -> Proc {
        // Its cycles, which are exact, where there's a rate to turn them into time by; its times, which are by the tick,
        // where there isn't.
        let busy = time_of(p.cycles).unwrap_or(p.times.0 + p.times.1);
        Proc { pid: p.pid, name, depth, busy, private: p.private, started: p.started, kernel: p.times.1, asked: p.asked }
    }

    /// The threads a process had, at this look. None for a process that isn't there.
    pub fn threads(&self, pid: u32) -> Vec<Thread> {
        self.one(pid).map_or_else(Vec::new, |p| threads(bytes_of(&self.room, self.filled), p.at))
    }

    /// PimpMyShell's processes: each of its own programs, with what it started under it that's PimpMyShell's too
    /// (`belongs`), in that order.
    pub fn ours(&self) -> Vec<Proc> {
        let folders = folders();
        let is_ours = |name: &str| OURS.iter().any(|o| o.eq_ignore_ascii_case(name));
        let mut found: Vec<Proc> = Vec::new();
        // From each of ours that none of ours started, down through whatever it started.
        let mut todo: Vec<(u32, usize)> = self.all.iter().filter(|p| is_ours(&p.name) && !self.all.iter().any(|other| other.pid == p.parent && is_ours(&other.name))).map(|p| (p.pid, 0)).rev().collect();
        while let Some((pid, depth)) = todo.pop() {
            if found.iter().any(|p| p.pid == pid) || found.len() >= 64 {
                continue;
            }
            let Some(p) = self.one(pid) else { continue };
            found.push(self.proc(p, p.name.clone(), depth));
            let mine = |child: &Listed| program(child.pid).is_some_and(|program| belongs(&program, child.started, p.started, &folders));
            todo.extend(self.all.iter().filter(|child| child.parent == pid && child.pid != pid && mine(child)).map(|child| (child.pid, depth + 1)).rev());
        }
        found
    }

    /// The Explorer process the taskbar's in, which is the one PimpMyShell's part in the taskbar lives inside: not one of
    /// PimpMyShell's own, and all of it is counted, Explorer's own work and memory with ours, as there's no telling them
    /// apart from outside. None if there's no taskbar. Named as its program is: whether PimpMyShell's part is in it just now is
    /// for whoever names it to find out (`system::taps_in`, `tap_serving`).
    pub fn shell(&self) -> Option<Proc> {
        let (pid, _) = taskbar()?;
        Some(self.proc(self.one(pid)?, "explorer.exe".into(), 0))
    }

    /// The thread of that Explorer's that draws the taskbar, the one its window belongs to: the nearest thing to our own
    /// share of Explorer that can be told from outside, though Explorer's own work on the taskbar is on it with ours. Its
    /// cycles are asked of the thread itself, which Windows lets this user's programs do. None if there's no taskbar.
    pub fn taskbar(&self) -> Option<TaskbarThread> {
        use windows::Win32::System::Threading::{OpenThread, THREAD_QUERY_LIMITED_INFORMATION};
        use windows::Win32::System::WindowsProgramming::QueryThreadCycleTime;
        let (pid, tid) = taskbar()?;
        let thread = self.threads(pid).into_iter().find(|t| t.tid == tid)?;
        let cycles = unsafe {
            OpenThread(THREAD_QUERY_LIMITED_INFORMATION, false, tid).ok().and_then(|opened| {
                let mut cycles = 0u64;
                let asked = QueryThreadCycleTime(opened, &mut cycles).is_ok();
                let _ = CloseHandle(opened);
                asked.then_some(cycles)
            })
        };
        Some(TaskbarThread { thread, cycles })
    }

    /// The Desktop Window Manager of this session, `dwm.exe`: not PimpMyShell's, but where a good part of what it puts on
    /// the taskbar is actually drawn (see `DWM_IS`). None if it can't be found.
    pub fn dwm(&self) -> Option<Proc> {
        let ours = self.one(std::process::id()).map(|p| p.session);
        let is = |p: &&Listed| p.name.eq_ignore_ascii_case("dwm.exe");
        let p = self.all.iter().filter(is).find(|p| Some(p.session) == ours).or_else(|| self.all.iter().find(is))?;
        Some(self.proc(p, "dwm.exe".into(), 0))
    }
}

/// The first `filled` bytes of the list.
fn bytes_of(room: &[u64], filled: usize) -> &[u8] {
    unsafe { std::slice::from_raw_parts(room.as_ptr().cast::<u8>(), filled.min(room.len() * 8)) }
}

/// An entry of the list at `at`, if all of it is inside what Windows filled.
fn raw<T>(bytes: &[u8], at: usize) -> Option<T> {
    (at.checked_add(size_of::<T>())? <= bytes.len()).then(|| unsafe { bytes.as_ptr().add(at).cast::<T>().read_unaligned() })
}

/// Every process in the list. `base` is where the list is in memory: each name in it is given as an address, which is
/// inside the list itself.
fn listed(bytes: &[u8], base: usize) -> Vec<Listed> {
    let mut all = Vec::new();
    let mut at = 0usize;
    while let Some(p) = raw::<RawProcess>(bytes, at) {
        let name = p.image.checked_sub(base).and_then(|from| bytes.get(from..from.checked_add(p.image_length as usize)?));
        let name = name.map(|name| String::from_utf16_lossy(&name.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect::<Vec<u16>>())).unwrap_or_default();
        all.push(Listed {
            at,
            pid: p.pid as u32,
            parent: p.parent as u32,
            session: p.session,
            name,
            started: p.create.max(0) as u64,
            cycles: p.cycles,
            times: (p.user.max(0) as u64, p.kernel.max(0) as u64),
            private: p.working_set_private.max(0) as u64,
            asked: p.io[..3].iter().map(|n| (*n).max(0) as u64).sum(),
            commit: p.private as u64,
            moved: p.io[3..5].iter().map(|n| (*n).max(0) as u64).sum(),
        });
        // Each says how far the next is: nothing, for the last. More than Windows could have is a list gone wrong.
        if p.next == 0 || all.len() >= 1 << 16 {
            break;
        }
        at += p.next as usize;
    }
    all
}

/// The threads of the process whose entry is at `at`.
fn threads(bytes: &[u8], at: usize) -> Vec<Thread> {
    let Some(p) = raw::<RawProcess>(bytes, at) else { return Vec::new() };
    let thread = |i: usize| raw::<RawThread>(bytes, at + size_of::<RawProcess>() + i * size_of::<RawThread>());
    (0..p.threads as usize).map_while(thread).map(|t| Thread { tid: t.tid as u32, started: t.create.max(0) as u64, switches: t.context_switches }).collect()
}

/// The Explorer the taskbar's in, and the thread of it the taskbar's window belongs to.
fn taskbar() -> Option<(u32, u32)> {
    use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, GetWindowThreadProcessId};
    let mut pid = 0;
    let tid = unsafe {
        let taskbar = FindWindowW(windows_core::w!("Shell_TrayWnd"), windows_core::PCWSTR::null()).ok()?;
        GetWindowThreadProcessId(taskbar, Some(&mut pid))
    };
    (pid != 0 && tid != 0).then_some((pid, tid))
}

/// How many cycles a processor does in a second, as Windows has it (the rate its cycle counter runs at, whatever speed the
/// processor's really going at just then): for turning cycles into time. None if it doesn't say.
pub(crate) fn cycles_a_second() -> Option<f64> {
    use windows::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RegGetValueW};
    static RATE: std::sync::OnceLock<Option<f64>> = std::sync::OnceLock::new();
    *RATE.get_or_init(|| {
        let (mut megahertz, mut size) = (0u32, 4u32);
        let read = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, windows_core::w!(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0"), windows_core::w!("~MHz"), RRF_RT_REG_DWORD, None, Some((&raw mut megahertz).cast()), Some(&mut size)) };
        (read.is_ok() && megahertz > 0).then(|| f64::from(megahertz) * 1e6)
    })
}

/// So many cycles, as the time they took, in 100-nanosecond steps. None if there's no telling.
fn time_of(cycles: u64) -> Option<u64> {
    cycles_a_second().filter(|_| cycles > 0).map(|rate| (cycles as f64 / rate * 1e7) as u64)
}

/// Where the program a process runs is. None if it can't be asked.
pub(crate) fn program(pid: u32) -> Option<std::path::PathBuf> {
    use windows::Win32::System::Threading::{PROCESS_NAME_WIN32, QueryFullProcessImageNameW};
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let (mut name, mut size) = ([0u16; 1024], 1024u32);
        let named = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, windows_core::PWSTR(name.as_mut_ptr()), &mut size).is_ok();
        let _ = CloseHandle(process);
        named.then(|| String::from_utf16_lossy(&name[..size as usize]).into())
    }
}

/// Whether a process that says one of ours started it is one of PimpMyShell's: its program is in one of `folders`
/// (PimpMyShell's own, and where it keeps what it fetched: Streamlink, say), and it was started no earlier than the one it
/// says started it.
///
/// What a process says started it is only a number, which Windows gives to another process once the first has ended: a
/// browser whose first process ended long ago can have children that name whatever has that number now (dozens
/// of a browser's processes could be listed under PimpMyShell). And a browser opened by a click on a set really is started by the
/// daemon, and is no more PimpMyShell's for it.
fn belongs(program: &std::path::Path, started: u64, parent_started: u64, folders: &[std::path::PathBuf]) -> bool {
    started >= parent_started && folders.iter().any(|folder| program.starts_with(folder))
}

/// The folders PimpMyShell's programs are in: its own, and where it keeps what it fetched.
fn folders() -> Vec<std::path::PathBuf> {
    // (The installed folder has the other versions' under it.)
    let own = crate::versions::Place::here().map(|p| p.base);
    own.into_iter().chain([pms_tap::data_dir()]).collect()
}

/// PimpMyShell's processes, as of a look of its own at what's running (`Look::ours`).
pub fn ours() -> Vec<Proc> {
    Look::new().ours()
}

/// What the Desktop Window Manager has to do with PimpMyShell, for whoever's reading its row.
pub const DWM_IS: crate::lang::procs::Id = crate::lang::procs::DWM_IS;

/// What the graphics memory figures are, and aren't, for whoever's reading them.
pub const GPU_MEMORY_IS: crate::lang::procs::Id = crate::lang::procs::GPU_MEMORY_IS;

/// How much of the graphics card each process is using, and how much of its memory: looked at as often as it's asked.
/// The first look says nothing of how busy anything is, as that's measured between two.
pub struct Gpus {
    query: windows::Win32::System::Performance::PDH_HQUERY,
    busy: windows::Win32::System::Performance::PDH_HCOUNTER,
    memory: windows::Win32::System::Performance::PDH_HCOUNTER,
    /// What of that is on the cards just now.
    resident: windows::Win32::System::Performance::PDH_HCOUNTER,
    /// Each card's dedicated memory in use, all told.
    whole: windows::Win32::System::Performance::PDH_HCOUNTER,
    /// The cards that aren't cards (WARP), as the counters' names spell them.
    made_up: Vec<String>,
}

// It's handles to a query of its own, used by one thread at a time.
unsafe impl Send for Gpus {}

/// The graphics cards there are: each by the number Windows knows it by (its LUID, low half and high), and whether it's
/// one Windows makes up out of the processor.
pub(crate) fn cards() -> Vec<((u32, i32), bool)> {
    use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE, IDXGIFactory1};
    let mut cards = Vec::new();
    if let Ok(factory) = unsafe { CreateDXGIFactory1::<IDXGIFactory1>() } {
        for i in 0.. {
            let Ok(adapter) = (unsafe { factory.EnumAdapters1(i) }) else { break };
            let Ok(d) = (unsafe { adapter.GetDesc1() }) else { continue };
            // Software, by its flag; and by who it says made it, which is Microsoft's own basic renderer.
            let made_up = d.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 || (d.VendorId, d.DeviceId) == (0x1414, 0x8c);
            cards.push(((d.AdapterLuid.LowPart, d.AdapterLuid.HighPart), made_up));
        }
    }
    cards
}

impl Gpus {
    /// None if Windows hasn't those counters.
    pub fn new() -> Option<Gpus> {
        use windows::Win32::System::Performance::{PDH_HCOUNTER, PDH_HQUERY, PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhOpenQueryW};
        let made_up = cards().into_iter().filter(|(_, made_up)| *made_up).map(|((low, high), _)| format!("0x{:08x}_0x{low:08x}", high as u32)).collect();
        unsafe {
            let mut query = PDH_HQUERY::default();
            if PdhOpenQueryW(None, 0, &mut query) != 0 {
                return None;
            }
            let (mut busy, mut memory, mut resident, mut whole) = (PDH_HCOUNTER::default(), PDH_HCOUNTER::default(), PDH_HCOUNTER::default(), PDH_HCOUNTER::default());
            let added = PdhAddEnglishCounterW(query, windows_core::w!(r"\GPU Engine(*)\Utilization Percentage"), 0, &mut busy) == 0
                && PdhAddEnglishCounterW(query, windows_core::w!(r"\GPU Process Memory(*)\Dedicated Usage"), 0, &mut memory) == 0;
            if !added {
                PdhCloseQuery(query);
                return None;
            }
            // Not every Windows has these: without them there's only no total, and nothing resident, to give. Local Usage is
            // what's in the card's own memory segments, which is what System Informer calls dedicated and resident: a process
            // whose Dedicated Usage climbed by 19 MB a second (pms-twatch.exe, 0.1.8) stayed at 51 MB on it throughout.
            PdhAddEnglishCounterW(query, windows_core::w!(r"\GPU Adapter Memory(*)\Dedicated Usage"), 0, &mut whole);
            PdhAddEnglishCounterW(query, windows_core::w!(r"\GPU Process Memory(*)\Local Usage"), 0, &mut resident);
            PdhCollectQueryData(query);
            Some(Gpus { query, busy, memory, resident, whole, made_up })
        }
    }

    /// For each process that's using a card: how much of it, which kinds of its engines, and how many bytes of its
    /// dedicated memory are committed to it, and how many are on a card (`GpuUse`): see `GPU_MEMORY_IS`.
    pub fn look(&mut self) -> std::collections::HashMap<u32, GpuUse> {
        use std::collections::HashMap;
        unsafe { windows::Win32::System::Performance::PdhCollectQueryData(self.query) };
        // A counter's instance is named for its process, its card, and for an engine which of the card's: pid_1234_luid_0x…_0x…_phys_0_eng_3_engtype_3D.
        let named = |name: &str| -> Option<(u32, String)> {
            let rest = name.strip_prefix("pid_")?;
            let (pid, rest) = rest.split_once('_')?;
            let card = rest.strip_prefix("luid_")?.to_ascii_lowercase();
            (!self.made_up.iter().any(|made_up| card.starts_with(made_up.as_str()))).then_some((pid.parse().ok()?, card))
        };
        // Each process's engines by kind: every engine of a kind, on every card, added up.
        let mut kinds: HashMap<u32, Vec<(String, f64)>> = HashMap::new();
        for (name, value) in crate::meters::instances(self.busy).unwrap_or_default() {
            if let Some((pid, _)) = named(&name) {
                let (kind, of) = (engine_kind(&name), kinds.entry(pid).or_default());
                match of.iter_mut().find(|(k, _)| *k == kind) {
                    Some((_, busy)) => *busy += value.max(0.0),
                    None => of.push((kind, value.max(0.0))),
                }
            }
        }
        let mut found: HashMap<u32, GpuUse> = HashMap::new();
        for (pid, kinds) in kinds {
            let (busy, engines) = in_all(kinds);
            found.insert(pid, GpuUse { busy, engines, ..GpuUse::default() });
        }
        for (name, value) in crate::meters::instances(self.memory).unwrap_or_default() {
            if let Some((pid, _)) = named(&name) {
                found.entry(pid).or_default().memory += value.max(0.0) as u64;
            }
        }
        for (name, value) in crate::meters::instances(self.resident).unwrap_or_default() {
            if let Some((pid, _)) = named(&name) {
                found.entry(pid).or_default().resident += value.max(0.0) as u64;
            }
        }
        found
    }
}

/// What a process is doing with the graphics cards, as of a look.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GpuUse {
    /// How much of the cards it's using, as a percentage: every engine it's using, added up. A card has an engine for each
    /// kind of work (drawing, decoding video, copying), each of which can be busy up to 100%, so a process on two of them
    /// at once can pass 100. Task Manager's column shows the busiest one alone.
    pub busy: f32,
    /// How many bytes of the cards' dedicated memory are committed to it.
    pub memory: u64,
    /// How many bytes it has on the cards just now: none of what's been paged out to system memory.
    pub resident: u64,
    /// The kinds of engine it's using, busiest first: "3D", "Video Decode", "Copy".
    pub engines: Vec<String>,
}

/// As little of an engine as shows in a figure with one decimal place: less than that isn't worth naming it for.
const WORTH_NAMING: f64 = 0.05;

/// The kind of engine a counter's instance is for, as it's shown: `pid_1_luid_…_eng_3_engtype_VideoDecode` is "Video Decode".
pub(crate) fn engine_kind(instance: &str) -> String {
    let Some((_, kind)) = instance.split_once("engtype_") else { return "Other".into() };
    let mut shown = String::new();
    for c in kind.chars() {
        // A word begins at a capital that comes after a small letter, and where there's an underline.
        if c.is_ascii_uppercase() && shown.chars().last().is_some_and(|before| before.is_ascii_lowercase()) {
            shown.push(' ');
        }
        shown.push(if c == '_' { ' ' } else { c });
    }
    if shown.trim().is_empty() { "Other".into() } else { shown.trim().to_string() }
}

/// What a process's engines come to, kind by kind: how busy they are in all, and the kinds to name for it, busiest first.
/// Those are the ones doing enough to show in the figure; and the busiest alone, where only all of them together do.
fn in_all(mut kinds: Vec<(String, f64)>) -> (f32, Vec<String>) {
    let busy: f64 = kinds.iter().map(|(_, busy)| busy).sum();
    kinds.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let mut engines: Vec<String> = kinds.iter().filter(|(_, busy)| *busy >= WORTH_NAMING).map(|(kind, _)| kind.clone()).collect();
    if engines.is_empty() && busy >= WORTH_NAMING {
        engines.extend(kinds.first().map(|(kind, _)| kind.clone()));
    }
    (busy as f32, engines)
}

impl Gpus {
    /// How much dedicated memory the cards have in use in all, as of the last look: what's actually on them, which the
    /// processes' own figures needn't add up to. None if Windows doesn't say.
    pub fn in_use(&self) -> Option<u64> {
        let cards = crate::meters::instances(self.whole).ok()?;
        let real: Vec<f64> = cards.iter().filter(|(name, _)| name.strip_prefix("luid_").is_some_and(|card| !self.made_up.iter().any(|made_up| card.to_ascii_lowercase().starts_with(made_up.as_str())))).map(|(_, bytes)| *bytes).collect();
        (!real.is_empty()).then(|| real.iter().sum::<f64>().max(0.0) as u64)
    }
}

impl Drop for Gpus {
    fn drop(&mut self) {
        unsafe { windows::Win32::System::Performance::PdhCloseQuery(self.query) };
    }
}

/// How busy a process has been between two looks, as Windows says it: a percentage of all the processors there are.
/// `before` and `now` are its `busy` at each look, `apart` how long between them.
pub fn share(before: u64, now: u64, apart: std::time::Duration) -> f32 {
    let steps = apart.as_nanos() as f64 / 100.0 * f64::from(processors());
    if steps <= 0.0 { 0.0 } else { (now.saturating_sub(before) as f64 / steps * 100.0).clamp(0.0, 100.0) as f32 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn this_process_can_be_measured() {
        let look = Look::new();
        let us = look.one(std::process::id()).expect("ourselves, in the system's list").clone();
        assert!(us.private > 100_000, "{} bytes of our own", us.private);
        assert!(us.name.to_ascii_lowercase().ends_with(".exe") && us.started > 0 && us.cycles > 0, "{us:?}");
        // What it's had of a processor is what Windows says when it's asked about the process itself, a little later.
        let mut cycles = 0u64;
        unsafe { windows::Win32::System::WindowsProgramming::QueryProcessCycleTime(windows::Win32::System::Threading::GetCurrentProcess(), &mut cycles) }.expect("our own cycles");
        assert!(cycles >= us.cycles && cycles < us.cycles + 50_000_000_000, "{cycles} against {}", us.cycles);
        // Its threads are there, this one among them; and a process that isn't there has none.
        let threads = look.threads(std::process::id());
        let this = unsafe { windows::Win32::System::Threading::GetCurrentThreadId() };
        assert!(threads.iter().any(|t| t.tid == this && t.started >= us.started), "{threads:?}");
        assert!(look.threads(u32::MAX - 3).is_empty());
        // The Desktop Window Manager, which can't be opened, is in the list like any other.
        let dwm = look.dwm().expect("a desktop window manager");
        assert!(dwm.private > 1_000_000 && !look.threads(dwm.pid).is_empty(), "{}", dwm.private);
        // The graphics counters can be asked, whatever they say.
        if let Some(mut gpus) = Gpus::new() {
            let _ = gpus.look();
        }
    }

    /// A process for a made-up list: which, started by which, its name, and its threads' (tid, started, switches).
    type MadeUp<'a> = (u32, u32, &'a str, &'a [(u32, i64, u32)]);

    /// A list as Windows writes it, made up.
    fn made_up(processes: &[MadeUp]) -> Vec<u64> {
        let mut room = vec![0u64; 1024];
        let base = room.as_ptr() as usize;
        let bytes = unsafe { std::slice::from_raw_parts_mut(room.as_mut_ptr().cast::<u8>(), 8192) };
        let mut at = 0;
        for (i, (pid, parent, name, threads)) in processes.iter().enumerate() {
            let name: Vec<u8> = name.encode_utf16().flat_map(u16::to_le_bytes).collect();
            let named_at = at + 256 + threads.len() * 80;
            let next = (named_at + name.len()).next_multiple_of(8);
            let mut p: RawProcess = unsafe { std::mem::zeroed() };
            p.next = if i + 1 == processes.len() { 0 } else { (next - at) as u32 };
            (p.threads, p.pid, p.parent, p.session) = (threads.len() as u32, *pid as usize, *parent as usize, 1);
            (p.working_set_private, p.cycles, p.create, p.user, p.kernel) = (4096 * i64::from(*pid), 1000, 500, 30, 12);
            (p.image_length, p.image, p.io) = (name.len() as u16, base + named_at, [5, 6, 7, 500, 600, 700]);
            unsafe { bytes.as_mut_ptr().add(at).cast::<RawProcess>().write_unaligned(p) };
            for (n, (tid, started, switches)) in threads.iter().enumerate() {
                let mut t: RawThread = unsafe { std::mem::zeroed() };
                (t.tid, t.create, t.context_switches) = (*tid as usize, *started, *switches);
                unsafe { bytes.as_mut_ptr().add(at + 256 + n * 80).cast::<RawThread>().write_unaligned(t) };
            }
            bytes[named_at..named_at + name.len()].copy_from_slice(&name);
            at = next;
        }
        room.truncate(at / 8);
        room
    }

    #[test]
    fn the_systems_list_is_read_as_it_is_written() {
        let room = made_up(&[(4, 0, "System", &[(8, 1, 10)]), (100, 4, "pmsd.exe", &[(101, 600, 7), (102, 700, u32::MAX)]), (200, 100, "pms-twatch.exe", &[])]);
        let look = Look { all: listed(bytes_of(&room, room.len() * 8), room.as_ptr() as usize), filled: room.len() * 8, room };
        assert_eq!(look.all.iter().map(|p| (p.pid, p.parent, p.name.as_str())).collect::<Vec<_>>(), [(4, 0, "System"), (100, 4, "pmsd.exe"), (200, 100, "pms-twatch.exe")]);
        let daemon = look.one(100).unwrap();
        assert_eq!((daemon.started, daemon.cycles, daemon.times, daemon.private, daemon.asked, daemon.session), (500, 1000, (30, 12), 409_600, 18, 1), "reads, writes and the rest, added up");
        assert_eq!(daemon.moved, 1100, "the bytes read and written, not the others");
        assert_eq!(look.threads(100), [Thread { tid: 101, started: 600, switches: 7 }, Thread { tid: 102, started: 700, switches: u32::MAX }]);
        assert!(look.threads(200).is_empty() && look.threads(7).is_empty());
        // A list that's cut short, or says there are more threads than there's room for, gives what's whole and no more.
        let short = Look { all: listed(bytes_of(&look.room, 300), look.room.as_ptr() as usize), filled: 300, room: look.room.clone() };
        assert_eq!(short.all.len(), 1);
        let cut = look.one(100).unwrap().at + 256 + 80 + 8;
        assert_eq!(threads(bytes_of(&look.room, cut), look.one(100).unwrap().at).len(), 1);
        // A name that points outside the list isn't followed.
        let mut bad = look.room.clone();
        bad[8] = 0x10;
        assert_eq!(listed(bytes_of(&bad, bad.len() * 8), bad.as_ptr() as usize)[0].name, "");
        assert!(listed(&[], 0).is_empty());
    }

    #[test]
    fn an_engine_is_named_for_its_kind() {
        assert_eq!(engine_kind("pid_1234_luid_0x00000000_0x0000d2f4_phys_0_eng_3_engtype_VideoDecode"), "Video Decode");
        assert_eq!(engine_kind("pid_1234_luid_0x00000000_0x0000d2f4_phys_0_eng_0_engtype_3D"), "3D");
        assert_eq!(engine_kind("pid_1_luid_0x0_0x1_phys_0_eng_5_engtype_Compute_0"), "Compute 0");
        assert_eq!(engine_kind("pid_1_luid_0x0_0x1_phys_0_eng_7_engtype_Legacy Overlay"), "Legacy Overlay");
        assert_eq!(engine_kind("pid_1_luid_0x0_0x1_phys_0_eng_7_engtype_"), "Other");
        assert_eq!(engine_kind("pid_1_luid_0x0_0x1_phys_0"), "Other");
    }

    #[test]
    fn engines_add_up_and_the_busy_ones_are_named() {
        let kinds = |of: &[(&str, f64)]| of.iter().map(|(kind, busy)| (kind.to_string(), *busy)).collect::<Vec<_>>();
        // Two at once, each most of the way: more than one engine's worth.
        assert_eq!(in_all(kinds(&[("3D", 70.0), ("Video Decode", 80.0), ("Copy", 0.0)])), (150.0, vec!["Video Decode".to_string(), "3D".to_string()]));
        // Too little to show isn't named, and nothing at all is nothing.
        assert_eq!(in_all(kinds(&[("3D", 2.0), ("Copy", 0.01)])).1, ["3D"]);
        assert_eq!(in_all(kinds(&[("3D", 0.0), ("Copy", 0.0)])), (0.0, vec![]));
        assert_eq!(in_all(Vec::new()), (0.0, vec![]));
        // Each too little by itself, and enough together to show: the busiest stands for them.
        assert_eq!(in_all(kinds(&[("Copy", 0.03), ("3D", 0.04)])).1, ["3D"]);
    }

    #[test]
    fn a_share_is_out_of_every_processor() {
        // One processor flat out for a second, of however many there are.
        let one = share(0, 10_000_000, std::time::Duration::from_secs(1));
        assert!((one - 100.0 / processors() as f32).abs() < 0.01, "{one}");
        assert_eq!(share(5, 5, std::time::Duration::from_secs(1)), 0.0);
        assert_eq!(share(0, 10, std::time::Duration::ZERO), 0.0);
    }
    #[test]
    fn only_what_is_pimpmyshells_is_listed_under_it() {
        use std::path::{Path, PathBuf};
        let folders = [PathBuf::from(r"C:\Program Files\PimpMyShell"), PathBuf::from(r"C:\Users\me\AppData\Local\PimpMyShell")];
        assert!(belongs(Path::new(r"C:\Program Files\PimpMyShell\pms-twatch.exe"), 200, 100, &folders));
        assert!(belongs(Path::new(r"C:\Users\me\AppData\Local\PimpMyShell\streamlink\8.6.3\Python\python.exe"), 200, 100, &folders), "what it fetched");
        assert!(!belongs(Path::new(r"C:\Program Files\Mozilla Firefox\firefox.exe"), 200, 100, &folders), "a browser a click opened");
        assert!(!belongs(Path::new(r"C:\Program Files\PimpMyShell\pms-fetch.exe"), 50, 100, &folders), "older than what it says started it: the number's been given out again");
        assert!(!belongs(Path::new(r"C:\Program Files\PimpMyShellNot\x.exe"), 200, 100, &folders), "a folder that only starts the same");
    }
}
