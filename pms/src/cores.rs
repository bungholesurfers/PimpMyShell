//! Which of a PC's cores are its efficient ones, and how much of each kind a process has had: for the settings' list of
//! PimpMyShell's processes (procs.rs), which on a PC with both kinds shows a process's share of the processors as two, what
//! it had on the performance cores and what it had on the efficient ones. Efficiency mode (efficiency.rs) is what steers a
//! process to the efficient ones, and this is where that shows.
//!
//! **Which cores are which.** Windows gives every core an efficiency class (`GetLogicalProcessorInformationEx`, a core's
//! `EfficiencyClass`, since Windows 10): "a core with a higher value for the efficiency class has intrinsically greater
//! performance and less efficiency than a core with a lower value", and it "is only nonzero on systems with a heterogeneous
//! set of cores" (learn.microsoft.com/windows/win32/api/winnt/ns-winnt-processor_relationship). So where any core has a
//! class other than 0, the cores of class 0 are the efficient ones (E), and all the rest are the performance ones (P),
//! however many classes those are: a chip with three kinds has its middle ones counted as P, because that's how Windows'
//! own count, below, folds them. Each core says which processor group it's in, so more than 64 processors are nothing special.
//!
//! **How much of each a process has had.** For every thread, Windows keeps the cycles it's had in a table of four by two:
//! by how fast the processor was going just then (four bands), and by whether the processor's efficiency class was 0 or not.
//! `NtQueryInformationProcess(ProcessEnergyValues)` adds those up for a process, the threads that have ended with the ones
//! there are: `PROCESS_ENERGY_VALUES.Cycles[4][2]`. It's what Windows' own energy estimates are made from (the ones
//! `powercfg /srumutil` writes out). It's asked of a handle opened for `PROCESS_QUERY_LIMITED_INFORMATION`, so of any
//! process of this user's, Explorer among them; not of the Desktop Window Manager, which isn't this user's to open, and whose
//! share stays one figure. (The list of every process with these in it, `SystemFullProcessInformation`, is an
//! administrator's.) Opening one, asking and closing it takes about 10 microseconds.
//!
//! None of that is documented, so here's what it rests on:
//!
//! - *The layout* is in Windows' public symbols (`_PROCESS_ENERGY_VALUES`, `_THREAD_ENERGY_VALUES` in ntkrnlmp.pdb) and in
//!   System Informer's headers (phnt, ntexapi.h). Those headers' comments say the table is by quality of service and by user
//!   or kernel mode: that isn't what the kernel does.
//! - *What the kernel does* was read in its code, Windows 11's ntoskrnl.exe. Where a
//!   thread's cycles are added to its total (`KiEndThreadCycleAccumulation` and its like), they're added to
//!   `Cycles[PoGetFrequencyBucket()][Prcb->PowerState.ArchitecturalEfficiencyClass != 0]`: that class is the byte
//!   `GetLogicalProcessorInformationEx` reports. And where no processor has a class but 0 (`KiEfficiencyClassSystem` is 0),
//!   every cycle goes in column 0, and those of a thread whose quality of service is low, eco or utility, which is what
//!   efficiency mode makes it, go in column 1 as well. It's all nothing where `EnergyEstimationEnabled` (under the registry's
//!   `Control\Power`) is 0.
//! - *What was run*, on a PC whose cores are all alike: for every process asked, column 0
//!   came to the process's cycle time to the cycle, and column 1 to less; and what a thread burnt went in column 0 alone, or
//!   in both once it was put in efficiency mode, to the cycle each time (the tests here do that again). Nothing was run on a PC
//!   with both kinds of core, and only one build's kernel was read.
//!
//! So on a PC with both kinds nothing's believed until the PC itself has shown it (`prove`): a thread of ours, kept to an E
//! core for a few milliseconds and then to a P core, has to turn up in the column that's said to be that kind's, each time.
//! Until it has, and on any PC where it doesn't, or where Windows' answer isn't as it's laid out here, or where a process's
//! two columns don't come to its cycle time, there's the one figure there always was (`How::Whole`, or no `Had`). A figure
//! that might be wrong isn't shown.
//!
//! `PMS_HYBRID`, for trying it on a PC whose cores are all alike: the share is shown as two there too (`How::TryOut`), with
//! half the cores made out to be P and half E. What's under "E" then is real, and isn't where anything ran: it's the cycles
//! the process's threads had while in efficiency mode, Windows' column 1 on such a PC, which is about what a PC with E cores
//! would have put on them. The settings say so under the table for as long as it's set. On a PC that has both kinds it does
//! nothing.

use std::sync::{Mutex, OnceLock};

use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::Threading::{GetCurrentProcess, GetCurrentThread, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
use windows::Win32::System::WindowsProgramming::{QueryProcessCycleTime, QueryThreadCycleTime};

/// How many of the PC's cores are of each kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Kinds {
    pub performance: usize,
    pub efficient: usize,
}

/// How a process's share of the processors is to be shown on this PC.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    /// As one figure: the cores are all alike, or there are both kinds and it's still being found out whether Windows'
    /// count can be believed here.
    Whole,
    /// As one figure, on a PC that has both kinds: Windows' count didn't turn out to say what a process had on each.
    Untold(Kinds),
    /// As two: there are both kinds, and Windows' count has been shown to say which is which.
    Mixed(Kinds),
    /// As two, on a PC whose cores are all alike, for trying it (`PMS_HYBRID`): the kinds are made up.
    TryOut(Kinds),
}

impl How {
    /// The kinds the share's split between, where it's shown as two.
    pub fn split(self) -> Option<Kinds> {
        match self {
            How::Mixed(kinds) | How::TryOut(kinds) => Some(kinds),
            How::Whole | How::Untold(_) => None,
        }
    }
}

/// A core, as Windows lists it: its efficiency class, and which processors of which group are its.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Core {
    class: u8,
    group: u16,
    mask: usize,
}

/// SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX with a PROCESSOR_RELATIONSHIP in it, which is what a core's entry is: with the one
/// GROUP_AFFINITY a core has.
#[repr(C)]
struct RawCore {
    relationship: u32,
    size: u32,
    flags: u8,
    class: u8,
    reserved: [u8; 20],
    groups: u16,
    mask: usize,
    group: u16,
    spare: [u16; 3],
}
const _: () = assert!(size_of::<RawCore>() == 48 && std::mem::offset_of!(RawCore, class) == 9 && std::mem::offset_of!(RawCore, groups) == 30 && std::mem::offset_of!(RawCore, mask) == 32 && std::mem::offset_of!(RawCore, group) == 40);

/// GROUP_AFFINITY: some of a group's processors.
#[repr(C)]
struct RawAffinity {
    mask: usize,
    group: u16,
    reserved: [u16; 3],
}
const _: () = assert!(size_of::<RawAffinity>() == 16);

/// PROCESSOR_NUMBER: one processor of a group.
#[repr(C)]
#[derive(Default)]
struct RawProcessor {
    group: u16,
    number: u8,
    reserved: u8,
}

/// PROCESS_ENERGY_VALUES, of which only the first table is read: a process's cycles by the processor's speed (four bands)
/// and by its efficiency class (0, or any other).
#[repr(C)]
struct RawEnergy {
    cycles: [[u64; 2]; 4],
    rest: [u64; 26],
}
const _: () = assert!(size_of::<RawEnergy>() == 0x110 && std::mem::offset_of!(RawEnergy, rest) == 0x40);

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetLogicalProcessorInformationEx(relationship: u32, to: *mut u8, size: *mut u32) -> i32;
    fn SetThreadGroupAffinity(thread: *mut core::ffi::c_void, affinity: *const RawAffinity, before: *mut RawAffinity) -> i32;
    fn GetCurrentProcessorNumberEx(processor: *mut RawProcessor);
}

/// The cores in a list as `GetLogicalProcessorInformationEx` writes it. An entry that isn't a core's, or isn't whole, isn't one.
fn cores_in(bytes: &[u8]) -> Vec<Core> {
    const CORE: u32 = 0;
    let mut cores = Vec::new();
    let mut at = 0usize;
    // Each entry says how long it is: its relationship and its size are its first eight bytes.
    while let Some(size) = bytes.get(at + 4..at + 8).map(|size| u32::from_le_bytes([size[0], size[1], size[2], size[3]]) as usize) {
        if size < 8 || at + size > bytes.len() {
            break;
        }
        if size >= size_of::<RawCore>() {
            let raw = unsafe { bytes.as_ptr().add(at).cast::<RawCore>().read_unaligned() };
            if raw.relationship == CORE && raw.groups >= 1 && raw.mask != 0 {
                cores.push(Core { class: raw.class, group: raw.group, mask: raw.mask });
            }
        }
        at += size;
    }
    cores
}

/// The PC's cores, as Windows lists them: asked once. None at all if it won't say.
fn cores() -> &'static [Core] {
    static CORES: OnceLock<Vec<Core>> = OnceLock::new();
    CORES.get_or_init(|| {
        const CORE: u32 = 0;
        let mut size = 0u32;
        unsafe { GetLogicalProcessorInformationEx(CORE, std::ptr::null_mut(), &mut size) };
        let mut room = vec![0u8; size as usize];
        let listed = size > 0 && unsafe { GetLogicalProcessorInformationEx(CORE, room.as_mut_ptr(), &mut size) } != 0;
        if listed { cores_in(&room[..(size as usize).min(room.len())]) } else { Vec::new() }
    })
}

/// How many cores there are of each kind, by each one's efficiency class: class 0 is the efficient kind, and any other the
/// performance kind, which is how Windows' count of a process's cycles has them (see above). None unless there are both:
/// with one class there's nothing to tell apart, and with none of class 0 Windows would put everything in one column.
fn fold(classes: impl IntoIterator<Item = u8>) -> Option<Kinds> {
    let (mut performance, mut efficient) = (0, 0);
    for class in classes {
        if class == 0 { efficient += 1 } else { performance += 1 }
    }
    (performance > 0 && efficient > 0).then_some(Kinds { performance, efficient })
}

/// Whether logical processor `number` of group `group` is on an efficient core: None where the cores are all alike, or it isn't
/// one of them.
pub fn efficient(group: u16, number: u32) -> Option<bool> {
    let cores = cores();
    fold(cores.iter().map(|core| core.class))?;
    let core = cores.iter().find(|core| core.group == group && number < usize::BITS && core.mask & (1usize << number) != 0)?;
    Some(core.class == 0)
}

/// The kinds a PC of so many cores, all alike, is made out to have for trying it: half of them efficient, and the odd one
/// a performance core.
fn made_up(cores: usize) -> Kinds {
    Kinds { performance: cores - cores / 2, efficient: cores / 2 }
}

/// The two columns of Windows' count of a process's cycles, each added up over the processor's four speeds: what it had
/// on processors of efficiency class 0, and on the others. (Where every processor's class is 0, they aren't that: the
/// first is all of it, and the second what its threads had while in efficiency mode.)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Columns {
    zero: u64,
    other: u64,
}

/// Windows' count for a process, and its cycle time just before and just after it was asked for: what the count has to
/// come to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Asked {
    columns: Columns,
    whole: (u64, u64),
}

/// A table of cycles, added up by column. None if they're more than can be.
fn columns(cycles: &[[u64; 2]; 4]) -> Option<Columns> {
    let column = |i: usize| cycles.iter().try_fold(0u64, |sum, speed| sum.checked_add(speed[i]));
    Some(Columns { zero: column(0)?, other: column(1)? })
}

/// Windows' energy count for a process, PROCESS_ENERGY_VALUES. None if it won't say, or its answer isn't as it's laid out here.
fn energy_of(process: HANDLE) -> Option<RawEnergy> {
    #[link(name = "ntdll")]
    unsafe extern "system" {
        fn NtQueryInformationProcess(process: *mut core::ffi::c_void, class: i32, to: *mut core::ffi::c_void, room: u32, filled: *mut u32) -> i32;
    }
    const ENERGY_VALUES: i32 = 76;
    // Something Windows wouldn't write, after where its answer ends: an answer that runs on past that is one for another
    // layout than this, and none of it is believed.
    const UNTOUCHED: u64 = 0x5a5a_a5a5_5a5a_a5a5;
    #[repr(C)]
    struct Room {
        energy: RawEnergy,
        after: [u64; 30],
    }
    let mut room = Room { energy: RawEnergy { cycles: [[0; 2]; 4], rest: [0; 26] }, after: [UNTOUCHED; 30] };
    let status = unsafe { NtQueryInformationProcess(process.0, ENERGY_VALUES, (&raw mut room).cast(), size_of::<RawEnergy>() as u32, std::ptr::null_mut()) };
    (status == 0 && room.after.iter().all(|word| *word == UNTOUCHED)).then_some(room.energy)
}

/// Asks Windows for a process's count. None if it won't say, or its answer isn't as it's laid out here.
fn ask(process: HANDLE) -> Option<Asked> {
    let (mut before, mut after) = (0u64, 0u64);
    let energy = unsafe {
        QueryProcessCycleTime(process, &mut before).ok()?;
        let energy = energy_of(process);
        QueryProcessCycleTime(process, &mut after).ok()?;
        energy?
    };
    Some(Asked { columns: columns(&energy.cycles)?, whole: (before, after) })
}

/// How many bytes a process has sent and received over the network so far, as the same count of Windows' has it
/// (`NetworkTxRxBytes`, the fourth word after the table of cycles, in the public symbols' layout): what its sockets moved, TCP
/// and UDP with their headers, and nothing over loopback. A socket's bytes are the process's that made it, whoever uses it then.
/// None for a process that can't be opened (services, other users' programs, the Desktop Window Manager) or that's gone.
pub(crate) fn network_bytes(pid: u32) -> Option<u64> {
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let energy = energy_of(process);
        let _ = CloseHandle(process);
        energy.map(|e| e.rest[3])
    }
}

/// The cycles a process has had so far on each kind of core.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Had {
    pub performance: u64,
    pub efficient: u64,
}

/// Whether a count of cycles is what a process's cycle time was, between just before the count was asked for and just
/// after: to within a hundredth, for what Windows may count a moment apart.
fn comes_to(cycles: u64, whole: (u64, u64)) -> bool {
    cycles > 0 && cycles >= whole.0 - whole.0 / 100 && cycles <= whole.1.saturating_add(whole.1 / 100)
}

/// What Windows' count says a process has had on each kind of core. None where it isn't shown as two, and where the count
/// doesn't come to the process's cycle time, which is Windows counting something else than what's taken for granted here.
fn had_of(asked: Asked, how: How) -> Option<Had> {
    let Columns { zero, other } = asked.columns;
    match how {
        // Class 0 is the efficient kind, and each cycle is in one column or the other.
        How::Mixed(_) => comes_to(zero.checked_add(other)?, asked.whole).then_some(Had { performance: other, efficient: zero }),
        // The cores are all alike: all of it is in the first column, and what was had in efficiency mode is in the second too.
        How::TryOut(_) => (comes_to(zero, asked.whole) && other <= zero).then(|| Had { performance: zero - other, efficient: other }),
        How::Whole | How::Untold(_) => None,
    }
}

/// The cycles a process has had so far on each kind of core, for a PC where that's shown (`how`). None for a process that
/// can't be opened (the Desktop Window Manager) or that's gone, and wherever Windows' count can't be believed.
pub fn had(pid: u32, how: How) -> Option<Had> {
    how.split()?;
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let asked = ask(process);
        let _ = CloseHandle(process);
        had_of(asked?, how)
    }
}

/// A process's share of all the processors between two looks, as two: what it had on the performance cores, and on the
/// efficient ones.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Split {
    pub performance: f32,
    pub efficient: f32,
}

/// A process's share of all the processors between two looks (`cpu`, as procs.rs's `share` has it), split as its cycles on
/// each kind of core were between the same two looks: the two come to `cpu`, which stays the figure there always was. None
/// if there's no telling: the counts went backwards (another process with the same number), or it was busy and they
/// didn't move.
pub fn split(cpu: f32, before: Had, now: Had) -> Option<Split> {
    let performance = now.performance.checked_sub(before.performance)?;
    let efficient = now.efficient.checked_sub(before.efficient)?;
    let all = performance.checked_add(efficient)?;
    if all == 0 {
        // Nothing on either, and nothing to speak of in all: none of each.
        return (cpu < 0.005).then_some(Split { performance: 0.0, efficient: 0.0 });
    }
    let efficient = (f64::from(cpu) * (efficient as f64 / all as f64)) as f32;
    Some(Split { performance: (cpu - efficient).max(0.0), efficient })
}

/// What a thread kept to one core burnt, and how much each column of the process's count grew meanwhile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Burnt {
    cycles: u64,
    zero: u64,
    other: u64,
}

/// How many cycles a try burns on a core: three milliseconds or so.
const BURN: u64 = 10_000_000;

/// Burns `BURN` cycles on this thread, and says how much the process's count grew by meanwhile. None if Windows won't say.
fn burn() -> Option<Burnt> {
    let (me, us) = unsafe { (GetCurrentThread(), GetCurrentProcess()) };
    let cycles = || {
        let mut cycles = 0u64;
        unsafe { QueryThreadCycleTime(me, &mut cycles) }.ok().map(|()| cycles)
    };
    let start = cycles()?;
    let before = ask(us)?.columns;
    let began = std::time::Instant::now();
    let mut n = 0u64;
    // Not for longer than a twentieth of a second, whatever the cycles say.
    while cycles()? - start < BURN && began.elapsed() < std::time::Duration::from_millis(50) {
        for i in 0..20_000u64 {
            n = std::hint::black_box(n.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(i));
        }
    }
    // Off the processor and on again: what it's had is written down as it leaves.
    std::thread::sleep(std::time::Duration::from_millis(1));
    let end = cycles()?;
    let after = ask(us)?.columns;
    Some(Burnt { cycles: end.checked_sub(start)?, zero: after.zero.checked_sub(before.zero)?, other: after.other.checked_sub(before.other)? })
}

/// Keeps this thread to one processor of a core. False if Windows won't have it, or it isn't on it afterwards.
fn keep_to(core: &Core) -> bool {
    let number = core.mask.trailing_zeros();
    let affinity = RawAffinity { mask: 1usize << number, group: core.group, reserved: [0; 3] };
    let mut on = RawProcessor::default();
    unsafe {
        if SetThreadGroupAffinity(GetCurrentThread().0, &affinity, std::ptr::null_mut()) == 0 {
            return false;
        }
        GetCurrentProcessorNumberEx(&mut on);
    }
    on.group == core.group && u32::from(on.number) == number
}

/// What a try made of Windows' count.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Proof {
    /// What was burnt on each kind of core turned up in that kind's column, and not in the other.
    Shown,
    /// What was burnt on a core didn't turn up in its kind's column: the count isn't what it's taken to be.
    Wrong,
    /// No telling this time: the rest of the process was too busy meanwhile, or the thread couldn't be kept to a core.
    Unsure,
}

/// What one run says: `burnt` cycles on a core, while the column that's its kind's grew by `own` and the other by `other`
/// (which the process's other threads add to as well, on whatever cores they're on).
fn judged(burnt: u64, own: u64, other: u64) -> Proof {
    if burnt < BURN / 2 {
        Proof::Unsure
    } else if own < burnt / 2 {
        Proof::Wrong
    } else if own >= burnt - burnt / 10 && other < burnt / 2 {
        Proof::Shown
    } else {
        Proof::Unsure
    }
}

/// What a try's runs say together: shown only if every one shows it, and wrong if any one is.
fn judged_all(runs: &[Proof]) -> Proof {
    if runs.contains(&Proof::Wrong) {
        Proof::Wrong
    } else if !runs.is_empty() && runs.iter().all(|run| *run == Proof::Shown) {
        Proof::Shown
    } else {
        Proof::Unsure
    }
}

/// Tries Windows' count on this PC, which has both kinds of core: this thread burns a few milliseconds on an E core and
/// then on a P core, and each time it has to turn up in that kind's column of this process's count. On a thread of its
/// own, which it leaves kept to a core.
fn prove(cores: &[Core]) -> Proof {
    let run = |efficient: bool| -> Proof {
        if !cores.iter().filter(|core| (core.class == 0) == efficient).any(keep_to) {
            return Proof::Unsure;
        }
        match burn() {
            Some(burnt) if efficient => judged(burnt.cycles, burnt.zero, burnt.other),
            Some(burnt) => judged(burnt.cycles, burnt.other, burnt.zero),
            None => Proof::Unsure,
        }
    };
    judged_all(&[run(true), run(false)])
}

/// Where finding out whether Windows' count can be believed has got to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Proving {
    /// So many tries so far, none of which could tell.
    Tried(u8),
    /// A try's under way, after so many.
    Trying(u8),
    Done(Proof),
}

/// How many tries that can't tell there are before it's given up: each is at a look of the settings', two seconds apart,
/// and the first ones are while the settings' window is still being made, which is when the process is busiest.
const TRIES: u8 = 6;

/// What's next, from where it's got to: whether a try starts now, and how the share is shown meanwhile.
fn next(proving: Proving, kinds: Kinds) -> (Proving, bool, How) {
    match proving {
        Proving::Done(Proof::Shown) => (proving, false, How::Mixed(kinds)),
        Proving::Done(_) => (proving, false, How::Untold(kinds)),
        Proving::Trying(_) => (proving, false, How::Whole),
        Proving::Tried(tries) if tries >= TRIES => (Proving::Done(Proof::Unsure), false, How::Untold(kinds)),
        Proving::Tried(tries) => (Proving::Trying(tries), true, How::Whole),
    }
}

/// What a try that's ended leaves it at.
fn after(tries: u8, proof: Proof) -> Proving {
    if proof == Proof::Unsure { Proving::Tried(tries + 1) } else { Proving::Done(proof) }
}

/// How a process's share of the processors is to be shown on this PC, as of now: asked at each look. On a PC with both
/// kinds of core the first answers are `Whole`, while Windows' count is tried in the background (`prove`).
pub fn how() -> How {
    static PROVING: Mutex<Proving> = Mutex::new(Proving::Tried(0));
    let cores = cores();
    let Some(kinds) = fold(cores.iter().map(|core| core.class)) else {
        // `PMS_HYBRID`: as if there were both kinds, for trying it on a PC whose cores are all alike.
        return if std::env::var_os("PMS_HYBRID").is_some() && !cores.is_empty() { How::TryOut(made_up(cores.len())) } else { How::Whole };
    };
    let Ok(mut proving) = PROVING.lock() else { return How::Whole };
    let (now, start, how) = next(*proving, kinds);
    *proving = now;
    if let (true, Proving::Trying(tries)) = (start, now) {
        let tried = std::thread::Builder::new().name("cores".into()).spawn(move || {
            let proof = prove(cores);
            if let Ok(mut proving) = PROVING.lock() {
                *proving = after(tries, proof);
            }
        });
        if tried.is_err() {
            *proving = after(tries, Proof::Unsure);
        }
    }
    how
}

#[cfg(test)]
mod tests {
    use super::*;

    const TWO: Kinds = Kinds { performance: 2, efficient: 2 };

    #[test]
    fn class_nought_is_the_efficient_kind_and_every_other_the_performance_kind() {
        // Two classes, as Intel's are: eight P cores and four E.
        assert_eq!(fold([1, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0]), Some(Kinds { performance: 8, efficient: 4 }));
        // Three, as some ARM chips': the middle ones are with the big ones, where Windows' count has them.
        assert_eq!(fold([0, 0, 0, 0, 1, 1, 1, 2]), Some(Kinds { performance: 4, efficient: 4 }));
        // Numbered oddly: it's nought or not that tells.
        assert_eq!(fold([0, 7, 7, 200]), Some(Kinds { performance: 3, efficient: 1 }));
        // One class, whatever it's called, is nothing to tell apart: and with no class 0, Windows has one column for all.
        assert_eq!(fold([0, 0, 0, 0]), None);
        assert_eq!(fold([1, 1]), None);
        assert_eq!(fold([1, 3, 3]), None);
        assert_eq!(fold([]), None);
        // Made up, for trying it: half and half, and the odd one a P core.
        assert_eq!((made_up(4), made_up(5), made_up(1)), (TWO, Kinds { performance: 3, efficient: 2 }, Kinds { performance: 1, efficient: 0 }));
    }

    /// A core's entry as Windows writes it, and one that isn't a core's.
    fn entry(relationship: u32, class: u8, group: u16, mask: usize, size: u32) -> Vec<u8> {
        let mut bytes = vec![0u8; size.max(8) as usize];
        bytes[..4].copy_from_slice(&relationship.to_le_bytes());
        bytes[4..8].copy_from_slice(&size.to_le_bytes());
        if size >= 48 {
            bytes[9] = class;
            bytes[30..32].copy_from_slice(&1u16.to_le_bytes());
            bytes[32..40].copy_from_slice(&mask.to_le_bytes());
            bytes[40..42].copy_from_slice(&group.to_le_bytes());
        }
        bytes
    }

    #[test]
    fn the_cores_are_read_as_windows_lists_them() {
        // Two P cores of two processors each, a cache's entry between, and an E core in another group.
        let list = [entry(0, 1, 0, 0b11, 48), entry(0, 1, 0, 0b1100, 48), entry(2, 0, 0, 0b1111, 52), entry(0, 0, 1, 1 << 40, 48)].concat();
        let read = cores_in(&list);
        assert_eq!(read, [Core { class: 1, group: 0, mask: 0b11 }, Core { class: 1, group: 0, mask: 0b1100 }, Core { class: 0, group: 1, mask: 1 << 40 }]);
        assert_eq!(fold(read.iter().map(|core| core.class)), Some(Kinds { performance: 2, efficient: 1 }));
        // A list that's cut short gives what's whole; one whose entry has no length, or says it's longer than the list, ends there.
        assert_eq!(cores_in(&list[..100]).len(), 2);
        assert_eq!(cores_in(&list[..47]), []);
        assert_eq!(cores_in(&[entry(0, 1, 0, 1, 48), entry(0, 0, 0, 2, 4), entry(0, 0, 0, 4, 48)].concat()).len(), 1);
        assert_eq!(cores_in(&[entry(0, 1, 0, 1, 48), vec![0; 8]].concat()).len(), 1);
        assert_eq!(cores_in(&[]), []);
        // This PC's are there, each with a processor to its name.
        assert!(!cores().is_empty() && cores().iter().all(|core| core.mask != 0), "{:?}", cores());
    }

    #[test]
    fn the_columns_are_added_up_over_the_speeds() {
        assert_eq!(columns(&[[1, 10], [2, 20], [3, 30], [4, 40]]), Some(Columns { zero: 10, other: 100 }));
        assert_eq!(columns(&[[0; 2]; 4]), Some(Columns { zero: 0, other: 0 }));
        assert_eq!(columns(&[[u64::MAX, 0], [1, 0], [0, 0], [0, 0]]), None);
    }

    #[test]
    fn a_count_is_believed_only_if_it_comes_to_the_cycle_time() {
        let asked = |zero, other, whole| Asked { columns: Columns { zero, other }, whole };
        // Both kinds: each cycle is in one column or the other, and class 0 is the efficient one.
        assert_eq!(had_of(asked(300, 700, (1000, 1000)), How::Mixed(TWO)), Some(Had { performance: 700, efficient: 300 }));
        assert_eq!(had_of(asked(300, 705, (1000, 1010)), How::Mixed(TWO)), Some(Had { performance: 705, efficient: 300 }), "a moment later");
        // Counted the way a PC whose cores are alike is (all of it, and some of it again): more than there was.
        assert_eq!(had_of(asked(1000, 400, (1000, 1000)), How::Mixed(TWO)), None);
        // Nothing counted at all (energy estimation off), or far short.
        assert_eq!(had_of(asked(0, 0, (1000, 1000)), How::Mixed(TWO)), None);
        assert_eq!(had_of(asked(0, 0, (0, 0)), How::Mixed(TWO)), None);
        assert_eq!(had_of(asked(100, 500, (1000, 1000)), How::Mixed(TWO)), None);
        assert_eq!(had_of(asked(u64::MAX, 2, (1000, 1000)), How::Mixed(TWO)), None);
        // Trying it, where the cores are alike: the first column is all of it, the second what was in efficiency mode.
        assert_eq!(had_of(asked(1000, 400, (1000, 1000)), How::TryOut(TWO)), Some(Had { performance: 600, efficient: 400 }));
        assert_eq!(had_of(asked(1000, 0, (1000, 1001)), How::TryOut(TWO)), Some(Had { performance: 1000, efficient: 0 }));
        assert_eq!(had_of(asked(1000, 1001, (1000, 1000)), How::TryOut(TWO)), None, "more in efficiency mode than in all");
        assert_eq!(had_of(asked(600, 400, (1000, 1000)), How::TryOut(TWO)), None, "counted as a PC with both kinds would be");
        // And where it's shown as one figure, nothing's asked for.
        assert_eq!(had_of(asked(300, 700, (1000, 1000)), How::Whole), None);
        assert_eq!(had_of(asked(300, 700, (1000, 1000)), How::Untold(TWO)), None);
        assert_eq!((How::Whole.split(), How::Untold(TWO).split(), How::Mixed(TWO).split(), How::TryOut(TWO).split()), (None, None, Some(TWO), Some(TWO)));
    }

    #[test]
    fn the_two_shares_come_to_the_one_there_was() {
        let had = |performance, efficient| Had { performance, efficient };
        // A quarter of it on the P cores, three quarters on the E.
        let split = split(2.0, had(1000, 5000), had(1250, 5750)).unwrap();
        assert!((split.performance - 0.5).abs() < 1e-6 && (split.efficient - 1.5).abs() < 1e-6, "{split:?}");
        // All on one kind; and whatever the split, the two are the whole.
        assert_eq!(super::split(3.25, had(10, 10), had(10, 500)), Some(Split { performance: 0.0, efficient: 3.25 }));
        assert_eq!(super::split(3.25, had(10, 10), had(500, 10)), Some(Split { performance: 3.25, efficient: 0.0 }));
        for (cpu, performance, efficient) in [(0.01f32, 1u64, 2u64), (12.345, 999_999, 1), (100.0, 1, 999_999_999), (0.07, 7, 7)] {
            let split = super::split(cpu, had(5, 5), had(5 + performance, 5 + efficient)).unwrap();
            assert!((split.performance + split.efficient - cpu).abs() < 1e-4 && split.performance >= 0.0 && split.efficient >= 0.0, "{cpu}: {split:?}");
        }
        // Idle: none of each. Busy, by the list's count, with nothing counted on either kind: no telling.
        assert_eq!(super::split(0.0, had(10, 10), had(10, 10)), Some(Split { performance: 0.0, efficient: 0.0 }));
        assert_eq!(super::split(1.5, had(10, 10), had(10, 10)), None);
        // Counts that went backwards are another process's.
        assert_eq!(super::split(1.5, had(10, 10), had(5, 50)), None);
        assert_eq!(super::split(1.5, had(10, 10), had(50, 5)), None);
    }

    #[test]
    fn a_try_shows_it_only_when_each_core_turns_up_in_its_own_column() {
        // All of what was burnt in the kind's own column, and little in the other.
        assert_eq!(judged(BURN, BURN + 1000, 0), Proof::Shown);
        assert_eq!(judged(BURN, BURN, BURN / 3), Proof::Shown);
        // In the other column instead: the count isn't what it's taken to be.
        assert_eq!(judged(BURN, 0, BURN), Proof::Wrong);
        assert_eq!(judged(BURN, BURN / 3, BURN * 4), Proof::Wrong);
        // In its own, with as much in the other from the rest of the process: either way round would look like that.
        assert_eq!(judged(BURN, BURN, BURN), Proof::Unsure);
        assert_eq!(judged(BURN, BURN * 3 / 4, 0), Proof::Unsure);
        // Hardly anything burnt says nothing.
        assert_eq!(judged(BURN / 4, 0, BURN), Proof::Unsure);
        // Both runs have to show it, and one that's wrong settles it.
        assert_eq!(judged_all(&[Proof::Shown, Proof::Shown]), Proof::Shown);
        assert_eq!(judged_all(&[Proof::Shown, Proof::Unsure]), Proof::Unsure);
        assert_eq!(judged_all(&[Proof::Unsure, Proof::Wrong]), Proof::Wrong);
        assert_eq!(judged_all(&[Proof::Shown, Proof::Wrong]), Proof::Wrong);
        assert_eq!(judged_all(&[]), Proof::Unsure);
    }

    #[test]
    fn the_share_is_one_figure_until_its_shown_and_for_good_if_it_isnt() {
        // A try starts at the first look, and it's one figure while it runs.
        assert_eq!(next(Proving::Tried(0), TWO), (Proving::Trying(0), true, How::Whole));
        assert_eq!(next(Proving::Trying(0), TWO), (Proving::Trying(0), false, How::Whole));
        // Shown: two, from then on. Wrong: one, and said to be.
        assert_eq!(after(0, Proof::Shown), Proving::Done(Proof::Shown));
        assert_eq!(next(Proving::Done(Proof::Shown), TWO), (Proving::Done(Proof::Shown), false, How::Mixed(TWO)));
        assert_eq!(next(after(2, Proof::Wrong), TWO), (Proving::Done(Proof::Wrong), false, How::Untold(TWO)));
        // No telling: another try at the next look, so many times, and then it's given up.
        assert_eq!(after(0, Proof::Unsure), Proving::Tried(1));
        assert_eq!(next(Proving::Tried(TRIES - 1), TWO), (Proving::Trying(TRIES - 1), true, How::Whole));
        assert_eq!(next(after(TRIES - 1, Proof::Unsure), TWO), (Proving::Done(Proof::Unsure), false, How::Untold(TWO)));
    }

    #[test]
    fn this_pc_counts_as_its_taken_to() {
        // Our own count can be asked for, and comes to our cycle time the way this PC's cores say it should: each cycle in
        // one column where there are both kinds, all of them in the first where they're alike.
        let asked = ask(unsafe { GetCurrentProcess() }).expect("our own count");
        let mixed = fold(cores().iter().map(|core| core.class));
        let Columns { zero, other } = asked.columns;
        // Some Windows doesn't keep these counts at all: GitHub's Windows Server runners say 0 in both columns however long the
        // process has run. Then the share stays one figure, and a try on a PC with both kinds of core comes out wrong.
        if zero == 0 && other == 0 {
            assert!(asked.whole.0 > 0 && had_of(asked, How::TryOut(TWO)).is_none(), "{asked:?}");
            assert!(mixed.is_none_or(|kinds| had_of(asked, How::Mixed(kinds)).is_none()), "{asked:?}");
            assert_eq!(judged(BURN, 0, 0), Proof::Wrong);
            assert!(std::thread::spawn(|| cores().iter().any(keep_to)).join().unwrap());
            return;
        }
        match mixed {
            Some(kinds) => assert!(had_of(asked, How::Mixed(kinds)).is_some(), "{asked:?}"),
            None => assert!(comes_to(zero, asked.whole) && other <= zero && had_of(asked, How::TryOut(TWO)).is_some(), "{asked:?}"),
        }
        // What a thread burns is in the count as soon as it's asked for, which is what a try goes by: on a thread of its
        // own, with nothing else of this process's kept waiting for it; and again, should the other tests have left it no
        // processor to burn on, or something else have taken the processor away in the middle, which Windows' count
        // now and then leaves most of a burn out for. One that's counted of so many will do: none is what's wrong.
        let burning = |ready: fn() -> bool, counted: fn(&Burnt) -> u64| {
            let burnt: Vec<Burnt> = std::thread::spawn(move || (0..8).filter_map(|_| ready().then(burn).flatten()).collect()).join().unwrap();
            let whole = burnt.iter().any(|b| b.cycles >= BURN / 2 && counted(b) >= b.cycles - b.cycles / 10);
            assert!(whole, "{burnt:?}");
        };
        burning(|| true, if mixed.is_some() { |b| b.zero + b.other } else { |b| b.zero });
        // Where the cores are alike, what a thread burns while in efficiency mode is in the second column as well, which is
        // what trying it (`PMS_HYBRID`) shows as the efficient cores'.
        if mixed.is_none() {
            #[link(name = "kernel32")]
            unsafe extern "system" {
                fn SetThreadInformation(thread: *mut core::ffi::c_void, class: i32, information: *const [u32; 3], size: u32) -> i32;
            }
            // ThreadPowerThrottling, and a THREAD_POWER_THROTTLING_STATE that asks for its execution speed to be throttled.
            burning(|| unsafe { SetThreadInformation(GetCurrentThread().0, 3, &[1, 1, 1], 12) != 0 }, |b| if b.zero >= b.other { b.other } else { 0 });
        }
        // A process that isn't there has none, and neither has any where the share's one figure.
        assert_eq!(had(u32::MAX - 3, How::TryOut(TWO)), None);
        assert_eq!(had(std::process::id(), How::Whole), None);
        assert!(had(std::process::id(), mixed.map_or(How::TryOut(TWO), How::Mixed)).is_some());
        // A thread can be kept to a core, which a try has to do.
        assert!(std::thread::spawn(|| cores().iter().any(keep_to)).join().unwrap());
    }
}
