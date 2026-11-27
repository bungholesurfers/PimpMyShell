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
//! And how much of the graphics card each is using, and how much of its memory (`Gpus`): from the counters Windows keeps
//! for every process and every card, which are what Task Manager's GPU columns show. The card Windows makes up out of the
//! processor, for when there's none (the Microsoft Basic Render Driver, WARP), isn't counted: work on that is processor
//! work, and is in the processor's column already.

use windows::Win32::Foundation::{CloseHandle, FILETIME};
use windows::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS};
use windows::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX2};
use windows::Win32::System::Threading::{GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
use windows::Win32::System::WindowsProgramming::QueryProcessCycleTime;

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
}

/// How many processors there are: what a process's share of them is out of.
pub fn processors() -> u32 {
    std::thread::available_parallelism().map_or(1, |n| n.get() as u32)
}

/// Every process there is: which, started by which, running what.
fn all() -> Vec<(u32, u32, String)> {
    let mut found = Vec::new();
    unsafe {
        let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return found };
        let mut entry = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(snapshot, &mut entry).is_ok();
        while more {
            let name = &entry.szExeFile[..entry.szExeFile.iter().position(|c| *c == 0).unwrap_or(entry.szExeFile.len())];
            found.push((entry.th32ProcessID, entry.th32ParentProcessID, String::from_utf16_lossy(name)));
            more = Process32NextW(snapshot, &mut entry).is_ok();
        }
        let _ = CloseHandle(snapshot);
    }
    found
}

/// How many cycles a processor does in a second, as Windows has it (the rate its cycle counter runs at, whatever speed the
/// processor's really going at just then): for turning cycles into time. None if it doesn't say.
fn cycles_a_second() -> Option<f64> {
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

/// How long a process has had a processor, and how much memory is its alone. None if it can't be asked (it's gone).
fn measured(pid: u32) -> Option<(u64, u64)> {
    unsafe {
        // One that's another user's can't be opened to be asked: the system's own list of processes says the same of it.
        let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return listed(pid) };
        let (mut made, mut left, mut kernel, mut user) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
        let timed = GetProcessTimes(process, &mut made, &mut left, &mut kernel, &mut user).is_ok();
        let since = |t: FILETIME| u64::from(t.dwHighDateTime) << 32 | u64::from(t.dwLowDateTime);
        // Its cycles, which are exact, where they can be had; its times, which are by the tick, where they can't.
        let mut cycles = 0u64;
        let exact = QueryProcessCycleTime(process, &mut cycles).ok().and_then(|()| time_of(cycles));
        // The newer counters have the private working set. Where Windows hasn't those, what it's committed is the nearest.
        let mut memory = PROCESS_MEMORY_COUNTERS_EX2::default();
        let asked = K32GetProcessMemoryInfo(process, (&raw mut memory).cast::<PROCESS_MEMORY_COUNTERS>(), size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32).as_bool();
        let _ = CloseHandle(process);
        let private = if asked && memory.PrivateWorkingSetSize > 0 { memory.PrivateWorkingSetSize } else { memory.PrivateUsage };
        timed.then(|| (exact.unwrap_or(since(kernel) + since(user)), private as u64))
    }
}

/// Where the program a process runs is, and when the process was started (as Windows counts time). None if it can't be asked.
fn where_and_when(pid: u32) -> Option<(std::path::PathBuf, u64)> {
    use windows::Win32::System::Threading::{PROCESS_NAME_WIN32, QueryFullProcessImageNameW};
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let (mut name, mut size) = ([0u16; 1024], 1024u32);
        let named = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, windows_core::PWSTR(name.as_mut_ptr()), &mut size).is_ok();
        let (mut made, mut left, mut kernel, mut user) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
        let timed = GetProcessTimes(process, &mut made, &mut left, &mut kernel, &mut user).is_ok();
        let _ = CloseHandle(process);
        (named && timed).then(|| (String::from_utf16_lossy(&name[..size as usize]).into(), u64::from(made.dwHighDateTime) << 32 | u64::from(made.dwLowDateTime)))
    }
}

/// Whether a process that says one of ours started it is one of PimpMyShell's: its program is in one of `folders`
/// (PimpMyShell's own, and where it keeps what it fetched: Streamlink, say), and it was started no earlier than the one it
/// says started it.
///
/// What a process says started it is only a number, which Windows gives to another process once the first has ended: a
/// browser whose first process ended long ago can have children that name whatever has that number now (reported 2026-11:
/// dozens of firefox.exe listed under PimpMyShell). And a browser opened by a click on a set really is started by the
/// daemon, and is no more PimpMyShell's for it.
fn belongs(program: &std::path::Path, started: u64, parent_started: u64, folders: &[std::path::PathBuf]) -> bool {
    started >= parent_started && folders.iter().any(|folder| program.starts_with(folder))
}

/// The folders PimpMyShell's programs are in: its own, and where it keeps what it fetched.
fn folders() -> Vec<std::path::PathBuf> {
    let own = std::env::current_exe().ok().and_then(|exe| exe.parent().map(std::path::Path::to_path_buf));
    own.into_iter().chain([pms_tap::data_dir()]).collect()
}

/// PimpMyShell's processes: each of its own programs, with what it started under it that's PimpMyShell's too (`belongs`), in
/// that order.
pub fn ours() -> Vec<Proc> {
    let everything = all();
    let folders = folders();
    let is_ours = |name: &str| OURS.iter().any(|o| o.eq_ignore_ascii_case(name));
    let mut found: Vec<Proc> = Vec::new();
    // From each of ours that none of ours started, down through whatever it started.
    let mut todo: Vec<(u32, usize)> = everything
        .iter()
        .filter(|(_, parent, name)| is_ours(name) && !everything.iter().any(|(pid, _, other)| pid == parent && is_ours(other)))
        .map(|(pid, ..)| (*pid, 0))
        .rev()
        .collect();
    while let Some((pid, depth)) = todo.pop() {
        if found.iter().any(|p| p.pid == pid) || found.len() >= 64 {
            continue;
        }
        let Some((_, _, name)) = everything.iter().find(|(p, ..)| *p == pid) else { continue };
        let Some((busy, private)) = measured(pid) else { continue };
        found.push(Proc { pid, name: name.clone(), depth, busy, private });
        let parent_started = where_and_when(pid).map_or(0, |(_, started)| started);
        let mine = |child: &u32| where_and_when(*child).is_some_and(|(program, started)| belongs(&program, started, parent_started, &folders));
        todo.extend(everything.iter().filter(|(child, parent, _)| *parent == pid && *child != pid && mine(child)).map(|(child, ..)| (*child, depth + 1)).rev());
    }
    found
}

/// The Explorer process the taskbar's in, which is the one PimpMyShell's part in the taskbar lives inside: not one of
/// PimpMyShell's own, and all of it is counted, Explorer's own work and memory with ours, as there's no telling them apart
/// from outside. None if there's no taskbar.
pub fn shell() -> Option<Proc> {
    use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, GetWindowThreadProcessId};
    let mut pid = 0;
    unsafe {
        let taskbar = FindWindowW(windows_core::w!("Shell_TrayWnd"), windows_core::PCWSTR::null()).ok()?;
        GetWindowThreadProcessId(taskbar, Some(&mut pid));
    }
    let (busy, private) = measured(pid)?;
    Some(Proc { pid, name: crate::lang::procs::EXPLORER.t().into(), depth: 0, busy, private })
}

/// How long a process has had a processor, and how much memory is its alone, from the list the system keeps of every
/// process (what Task Manager reads): for one this user isn't let open. Its layout is the 64-bit one, which is the only
/// Windows this runs on.
fn listed(pid: u32) -> Option<(u64, u64)> {
    #[link(name = "ntdll")]
    unsafe extern "system" {
        fn NtQuerySystemInformation(class: i32, to: *mut core::ffi::c_void, room: u32, needed: *mut u32) -> i32;
    }
    const PROCESSES: i32 = 5;
    let mut room = vec![0u64; 1 << 17];
    for _ in 0..4 {
        let mut needed = 0u32;
        let status = unsafe { NtQuerySystemInformation(PROCESSES, room.as_mut_ptr().cast(), (room.len() * 8) as u32, &mut needed) };
        if status == 0 {
            break;
        }
        // Not enough room: as much as it says, and some over, as the list grows while it's asked for.
        room = vec![0u64; (needed as usize).div_ceil(8) + 4096];
    }
    let bytes = unsafe { std::slice::from_raw_parts(room.as_ptr().cast::<u8>(), room.len() * 8) };
    let number = |at: usize| u64::from_le_bytes(bytes[at..at + 8].try_into().unwrap_or_default());
    let mut at = 0;
    loop {
        // Each entry: how far to the next, at its start; its private working set at 8; its cycles at 24; its times in user
        // and kernel at 40 and 48; and which process it is at 80.
        if at + 88 > bytes.len() {
            return None;
        }
        if number(at + 80) == u64::from(pid) {
            return Some((time_of(number(at + 24)).unwrap_or(number(at + 40) + number(at + 48)), number(at + 8)));
        }
        let next = (number(at) & 0xFFFF_FFFF) as usize;
        if next == 0 {
            return None;
        }
        at += next;
    }
}

/// The Desktop Window Manager of this session, `dwm.exe`: not PimpMyShell's, but where a good part of what it puts on the
/// taskbar is actually drawn (see `DWM_IS`). None if it can't be found.
pub fn dwm() -> Option<Proc> {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn ProcessIdToSessionId(process: u32, session: *mut u32) -> i32;
    }
    let session = |pid: u32| {
        let mut session = u32::MAX;
        (unsafe { ProcessIdToSessionId(pid, &mut session) } != 0).then_some(session)
    };
    let ours = session(std::process::id());
    let everything = all();
    let (pid, ..) = everything.iter().find(|(pid, _, name)| name.eq_ignore_ascii_case("dwm.exe") && session(*pid) == ours).or_else(|| everything.iter().find(|(_, _, name)| name.eq_ignore_ascii_case("dwm.exe")))?;
    let (busy, private) = measured(*pid)?;
    Some(Proc { pid: *pid, name: "dwm.exe".into(), depth: 0, busy, private })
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

impl Gpus {
    /// None if Windows hasn't those counters.
    pub fn new() -> Option<Gpus> {
        use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE, IDXGIFactory1};
        use windows::Win32::System::Performance::{PDH_HCOUNTER, PDH_HQUERY, PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhOpenQueryW};
        let mut made_up = Vec::new();
        if let Ok(factory) = unsafe { CreateDXGIFactory1::<IDXGIFactory1>() } {
            for i in 0.. {
                let Ok(adapter) = (unsafe { factory.EnumAdapters1(i) }) else { break };
                let Ok(d) = (unsafe { adapter.GetDesc1() }) else { continue };
                // Software, by its flag; and by who it says made it, which is Microsoft's own basic renderer.
                if d.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 || (d.VendorId, d.DeviceId) == (0x1414, 0x8c) {
                    made_up.push(format!("0x{:08x}_0x{:08x}", d.AdapterLuid.HighPart as u32, d.AdapterLuid.LowPart));
                }
            }
        }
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
fn engine_kind(instance: &str) -> String {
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
        let (busy, private) = measured(std::process::id()).expect("ourselves");
        assert!(private > 100_000, "{private} bytes of our own");
        let _ = busy;
        assert!(all().iter().any(|(pid, ..)| *pid == std::process::id()));
        // The system's own list says much the same of us as we do when asked: and it's all there is for another user's.
        let (_, listed_private) = listed(std::process::id()).expect("ourselves, in the system's list");
        assert!(listed_private > 100_000 && listed_private < private * 4 + 50_000_000, "{listed_private} against {private}");
        let dwm = dwm().expect("a desktop window manager");
        assert!(dwm.private > 1_000_000, "{}", dwm.private);
        // The graphics counters can be asked, whatever they say.
        if let Some(mut gpus) = Gpus::new() {
            let _ = gpus.look();
        }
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
