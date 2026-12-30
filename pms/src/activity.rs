//! How often each of PimpMyShell's processes asks something of Windows, for the settings to show while somebody wants to
//! see it: how often its threads are woken, how long Windows works in the kernel on its behalf, how often it asks something
//! of a file or a device, how many jobs it hands the graphics card's scheduler, and how many of those are frames it
//! presents. And for the whole PC, which is nobody's in particular: how many frames the compositor puts on the display, and
//! how often the processors are interrupted.
//!
//! These are what tracing the video player counted: what it cost wasn't in any process's own time but in how
//! often the graphics driver was called, each job ending in an interrupt that's charged to nobody. A trace needs an
//! administrator; these are counts Windows keeps anyway and lets anybody read:
//!
//! - the list the system keeps of every process and thread (procs.rs's `Look`), which has each thread's context switches and
//!   each process's kernel time and I/O operations, and asks no leave of anything: the Desktop Window Manager is in it;
//! - `D3DKMTQueryStatistics` (gdi32), which says of a process this user may open how many packets it has queued to each
//!   engine of each card, by kind; and of a display, how many frames have been put on it;
//! - each processor's count of interrupts and of deferred procedure calls, and its time in them.
//!
//! All of them are totals since something started, and a person reads rates: so two looks make a figure (`Did`), and the
//! last few (`LOOKS`) are averaged (`Recent`). A figure there's no way to have is said to be unknown (`Rate`), never
//! guessed: the settings show a dash.
//!
//! Nothing here runs unless the settings ask (`Watch`), and the settings ask only while their switch is on and its page
//! shows. Nothing is counted inside PimpMyShell's own programs for it, and nothing is kept, logged or sent.

use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use crate::procs::{Look, TaskbarThread, Thread};

/// How many looks a figure is averaged over: each against the one before, so ten seconds of them at the settings' two.
pub const LOOKS: usize = 5;

/// A figure: so many a second, or a share, or why there's none.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Rate {
    /// Not yet: it takes two looks to make one, and more for what Windows only counts in steps.
    Soon,
    /// Windows wouldn't say.
    Unknown,
    Is(f32),
}

/// What was done between each of the last few looks and the one before it, with how many seconds apart they were.
#[derive(Clone, Debug)]
pub struct Recent<T> {
    kept: VecDeque<(f64, T)>,
}

impl<T> Default for Recent<T> {
    fn default() -> Recent<T> {
        Recent { kept: VecDeque::new() }
    }
}

impl<T> Recent<T> {
    /// Another look's worth, and the oldest forgotten once there are `LOOKS`.
    pub fn add(&mut self, secs: f64, did: T) {
        if secs > 0.0 {
            self.kept.push_back((secs, did));
        }
        while self.kept.len() > LOOKS {
            self.kept.pop_front();
        }
    }

    /// There are as many looks as are ever kept: what needs them all to mean anything can be said.
    pub fn full(&self) -> bool {
        self.kept.len() >= LOOKS
    }

    /// How many a second, over the looks kept, of what `count` picks out of each. Unknown if the last look couldn't
    /// count it; and where an earlier one couldn't, it's over the ones that could.
    pub fn rate(&self, count: impl Fn(&T) -> Option<u64>) -> Rate {
        let Some((_, last)) = self.kept.back() else { return Rate::Soon };
        if count(last).is_none() {
            return Rate::Unknown;
        }
        let counted = self.kept.iter().filter_map(|(secs, did)| Some((*secs, count(did)?)));
        let (secs, total) = counted.fold((0.0, 0u64), |(secs, total), (s, n)| (secs + s, total.saturating_add(n)));
        Rate::Is((total as f64 / secs) as f32)
    }
}

// ---------------------------------------------------------------------------------------------
// A process

/// The kinds of packet a process queues to a card's scheduler (D3DKMT_QUERYSTATISTICS_QUEUE_PACKET_TYPE): each a job for
/// the card, or a wait for one.
pub const KINDS: usize = 8;
/// Drawing: a buffer of commands for the card.
const RENDER: usize = 0;
/// Waiting until work is done, and saying that it is: fences.
const WAIT: usize = 4;
const SIGNAL: usize = 5;
/// A frame presented to the compositor. The header calls the kind "software" and says no more; that it's the presents
/// was checked against a DxgKrnl trace: every packet of this kind
/// came with a Present event, one for one, and four processes' counts agreed with the trace's presents to a few percent
/// (the player 30.0 a second against 30.1). Checked with one graphics card and one Windows only.
const PRESENT: usize = 7;

/// How many packets of each kind a process has queued to each engine of each card, since it began using it.
pub type Jobs = Vec<[u32; KINDS]>;

/// What Windows had counted for a process, at a look.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Seen {
    /// When it started: a process that started at another time is another process, whatever its number.
    pub started: u64,
    /// Its time in the kernel, in 100-nanosecond steps.
    pub kernel: u64,
    /// What it's asked of files, pipes and devices.
    pub asked: u64,
    pub threads: Vec<Thread>,
    /// None if Windows wouldn't say.
    pub jobs: Option<Jobs>,
}

/// What a process did between two looks.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Did {
    /// How many times its threads were given a processor.
    pub woken: u64,
    pub kernel: Option<u64>,
    pub asked: Option<u64>,
    /// How many packets of each kind it queued, on every engine together.
    pub jobs: Option<[u64; KINDS]>,
}

/// How far a counter of 32 bits went on between two looks. It goes around after four thousand million, which a busy
/// process gets to in a couple of weeks: that's told from one that started over (a process that closed its device on a card
/// and made another) by where it was and where it is. One that started over says nothing of what was done between.
fn step(before: u32, now: u32) -> Option<u32> {
    if now >= before {
        Some(now - before)
    } else if before >= 3 << 30 && now < 1 << 30 {
        Some(now.wrapping_sub(before))
    } else {
        None
    }
}

/// How many times a process's threads were woken between two looks: thread by thread, as a thread that ended in between
/// took its count with it, and the sum would go backwards. What such a thread did since the first look is missed. A thread
/// that started in between did all it's done in between.
fn woken(before: &[Thread], now: &[Thread]) -> u64 {
    let since = |t: &Thread| match before.iter().find(|b| b.tid == t.tid && b.started == t.started) {
        // A thread's count never starts over: less than before is once around.
        Some(b) => t.switches.wrapping_sub(b.switches),
        None => t.switches,
    };
    now.iter().map(|t| u64::from(since(t))).sum()
}

/// How many packets of each kind were queued between two looks. None if what was asked isn't the same engines, or a count
/// started over.
fn queued(before: &Jobs, now: &Jobs) -> Option<[u64; KINDS]> {
    if before.len() != now.len() {
        return None;
    }
    let mut all = [0u64; KINDS];
    for (before, now) in before.iter().zip(now) {
        for kind in 0..KINDS {
            all[kind] += u64::from(step(before[kind], now[kind])?);
        }
    }
    Some(all)
}

/// What a process did between two looks at it. None if they aren't looks at the same process: its number's been given to
/// another since.
pub fn did(before: &Seen, now: &Seen) -> Option<Did> {
    (before.started == now.started).then(|| Did {
        woken: woken(&before.threads, &now.threads),
        kernel: now.kernel.checked_sub(before.kernel),
        asked: now.asked.checked_sub(before.asked),
        jobs: before.jobs.as_ref().zip(now.jobs.as_ref()).and_then(|(before, now)| queued(before, now)),
    })
}

/// A process's figures, as the settings show them: each so many a second, but its time in the kernel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rates {
    /// How many times a second its threads were woken.
    pub woken: Rate,
    /// Its time in the kernel, as a percentage of all the processors there are: what `procs::share` is of all its time.
    pub kernel: Rate,
    /// How many times a second it asked something of a file, a pipe or a device.
    pub asked: Rate,
    /// How many jobs a second it queued for the graphics cards, of every kind.
    pub jobs: Rate,
    /// Of those, the drawing; the waits and their signals; and the frames presented.
    pub drawing: Rate,
    pub waits: Rate,
    pub frames: Rate,
}

impl Rates {
    /// Before there's anything to say.
    pub const SOON: Rates = Rates { woken: Rate::Soon, kernel: Rate::Soon, asked: Rate::Soon, jobs: Rate::Soon, drawing: Rate::Soon, waits: Rate::Soon, frames: Rate::Soon };
}

/// A time in 100-nanosecond steps a second, as a percentage of `processors` processors' time.
fn share(steps: Rate, processors: u32) -> Rate {
    match steps {
        Rate::Is(steps) => Rate::Is((f64::from(steps) / 1e7 / f64::from(processors.max(1)) * 100.0) as f32),
        other => other,
    }
}

/// A process's figures over its last few looks.
pub fn rates(recent: &Recent<Did>, processors: u32) -> Rates {
    let jobs = |kinds: &'static [usize]| recent.rate(move |did| did.jobs.map(|jobs| kinds.iter().map(|kind| jobs[*kind]).sum()));
    Rates {
        woken: recent.rate(|did| Some(did.woken)),
        // Windows adds to this only at its clock's ticks, 15.6 ms at a time: over one look that's most of a percent of a
        // processor either way. So it waits until there are all the looks to average.
        kernel: if recent.full() { share(recent.rate(|did| did.kernel), processors) } else { Rate::Soon },
        asked: recent.rate(|did| did.asked),
        jobs: recent.rate(|did| did.jobs.map(|jobs| jobs.iter().sum())),
        drawing: jobs(&[RENDER]),
        waits: jobs(&[WAIT, SIGNAL]),
        frames: jobs(&[PRESENT]),
    }
}

/// What asking Windows about a process's jobs for the cards came to.
#[derive(Clone, Debug, PartialEq)]
pub enum Asked {
    /// It couldn't be opened, or Windows wouldn't say.
    Refused,
    /// It has nothing on any card: every count is nought. Which is also all that a Windows whose answers aren't the ones
    /// this was written for might say of everything (`trusted`).
    Nothing(Jobs),
    Counted(Jobs),
}

/// What's known of each process's jobs, from what was asked at one look. That a process uses no card is believed only if
/// some process, asked the same way at the same look, had something counted: then the question works on this Windows.
/// Without one, "nothing" may be all it ever says, and is no more known than a refusal.
pub fn trusted(asked: Vec<(u32, Asked)>) -> HashMap<u32, Option<Jobs>> {
    let works = asked.iter().any(|(_, asked)| matches!(asked, Asked::Counted(_)));
    let known = |asked: Asked| match asked {
        Asked::Counted(jobs) => Some(jobs),
        Asked::Nothing(jobs) if works => Some(jobs),
        _ => None,
    };
    asked.into_iter().map(|(pid, asked)| (pid, known(asked))).collect()
}

// ---------------------------------------------------------------------------------------------
// The thread that draws the taskbar

/// What Explorer's taskbar thread did between two looks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThreadDid {
    pub woken: u64,
    /// The cycles it had of a processor.
    pub cycles: Option<u64>,
}

/// The same thread at two looks: what it did between. None if it isn't the same thread.
pub fn thread_did(before: &TaskbarThread, now: &TaskbarThread) -> Option<ThreadDid> {
    let same = before.thread.tid == now.thread.tid && before.thread.started == now.thread.started;
    same.then(|| ThreadDid { woken: u64::from(now.thread.switches.wrapping_sub(before.thread.switches)), cycles: now.cycles.zip(before.cycles).and_then(|(now, before)| now.checked_sub(before)) })
}

/// The taskbar thread's figures.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThreadRates {
    pub woken: Rate,
    /// Its share of all the processors, as a percentage: what the processes' CPU column is of a process.
    pub cpu: Rate,
}

/// The taskbar thread's figures over its last few looks, on a PC whose processors do `cycles_a_second` each.
pub fn thread_rates(recent: &Recent<ThreadDid>, cycles_a_second: Option<f64>, processors: u32) -> ThreadRates {
    let cpu = match (recent.rate(|did| did.cycles), cycles_a_second) {
        (Rate::Is(cycles), Some(rate)) if rate > 0.0 => Rate::Is((f64::from(cycles) / rate / f64::from(processors.max(1)) * 100.0).min(100.0) as f32),
        (Rate::Is(_), _) => Rate::Unknown,
        (other, _) => other,
    };
    ThreadRates { woken: recent.rate(|did| Some(did.woken)), cpu }
}

// ---------------------------------------------------------------------------------------------
// The whole PC

/// What Windows had counted for the whole PC, at a look. Each is None if it wouldn't say.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pc {
    /// The frames put on each display of each card, by the compositor mostly: flips and blits.
    pub frames: Option<Vec<u32>>,
    /// Each processor's interrupts, and its deferred procedure calls: what an interrupt leaves to be done right after it.
    pub interrupts: Option<Vec<u32>>,
    pub deferred: Option<Vec<u32>>,
    /// The time all the processors have spent in those, in 100-nanosecond steps; and how many processors that's of.
    pub in_them: Option<(u64, u32)>,
}

/// What the whole PC did between two looks.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PcDid {
    pub frames: Option<u64>,
    pub interrupts: Option<u64>,
    pub deferred: Option<u64>,
    /// The time in them, in 100-nanosecond steps for each processor there is: divided by how many, that is.
    pub in_them: Option<u64>,
}

pub fn pc_did(before: &Pc, now: &Pc) -> PcDid {
    // The same displays, or processors, at both looks; and for a display's frames, a count that didn't start over.
    fn both<'a>(before: &'a Option<Vec<u32>>, now: &'a Option<Vec<u32>>) -> Option<(&'a Vec<u32>, &'a Vec<u32>)> {
        before.as_ref().zip(now.as_ref()).filter(|(before, now)| before.len() == now.len())
    }
    let around = |(before, now): (&Vec<u32>, &Vec<u32>)| before.iter().zip(now).map(|(before, now)| u64::from(now.wrapping_sub(*before))).sum::<u64>();
    PcDid {
        frames: both(&before.frames, &now.frames).and_then(|(before, now)| before.iter().zip(now).map(|(before, now)| step(*before, *now).map(u64::from)).sum()),
        // Counted since Windows started, and never started over: less than before is once around.
        interrupts: both(&before.interrupts, &now.interrupts).map(around),
        deferred: both(&before.deferred, &now.deferred).map(around),
        in_them: before.in_them.zip(now.in_them).filter(|((_, before), (_, now))| before == now && *now > 0).and_then(|((before, _), (now, of))| Some(now.checked_sub(before)? / u64::from(of))),
    }
}

/// The whole PC's figures.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PcRates {
    /// How many frames a second were put on the displays.
    pub frames: Rate,
    /// How many times a second the display shows a picture, new or not: None if Windows doesn't say.
    pub refresh: Option<f32>,
    pub interrupts: Rate,
    pub deferred: Rate,
    /// The processors' time in interrupts and deferred calls, as a percentage of all of their time.
    pub in_them: Rate,
}

pub fn pc_rates(recent: &Recent<PcDid>, refresh: Option<f32>) -> PcRates {
    PcRates { frames: recent.rate(|did| did.frames), refresh, interrupts: recent.rate(|did| did.interrupts), deferred: recent.rate(|did| did.deferred), in_them: share(recent.rate(|did| did.in_them), 1) }
}

// ---------------------------------------------------------------------------------------------
// D3DKMTQueryStatistics
//
// Microsoft's page for it says "reserved for system use", and no more. Its structures are in the public SDK
// (shared\d3dkmthk.h, which asserts the size below for x64), Task Manager's GPU counters are these numbers, and System
// Informer has asked this way for years. What's here was written from the header of SDK 10.0.26100.0 and checked on one
// Windows 11 PC: a process's packets agree with a DxgKrnl trace's, and a display's frames
// with the compositor's flips. On another Windows it may say something else, or nothing: so whatever comes back is believed
// only if the call says it worked, wrote nothing past the structure, and left what it was asked as it was. Anything else
// is "Windows wouldn't say".

/// D3DKMT_QUERYSTATISTICS_TYPE: a card; a display of it; an engine of it as one process uses it. An engine as everybody uses it has
/// the driver report its clocks too, which takes it a millisecond or more, and may wake a card that's asleep: it's only asked of
/// one that's known to be hard at work (`drew_in_all`).
const ADAPTER: u32 = 0;
const NODE: u32 = 5;
const PROCESS_NODE: u32 = 6;
const VIDPNSOURCE: u32 = 7;

/// How much of the structure is the answer: D3DKMT_QUERYSTATISTICS_RESULT, a union of each kind of answer.
const RESULT: usize = 97;

/// D3DKMT_QUERYSTATISTICS, for x64.
#[repr(C)]
struct Query {
    kind: u32,
    luid_low: u32,
    luid_high: i32,
    process: isize,
    result: [u64; RESULT],
    /// Which engine, or which display.
    index: u32,
}
const _: () = assert!(size_of::<Query>() == 0x328 && std::mem::offset_of!(Query, process) == 16 && std::mem::offset_of!(Query, result) == 24 && std::mem::offset_of!(Query, index) == 800);

/// The structure, and room after it that Windows has no business writing in. A Windows whose structure had grown would
/// write there, and not over whatever else was next: and nothing it said could be read as this one.
#[repr(C)]
struct Asking {
    query: Query,
    past: [u64; 64],
}

/// D3DKMT_QUERYSTATISTICS_PROCESS_NODE_INFORMATION: what a process has done on an engine.
#[repr(C)]
#[derive(Clone, Copy)]
struct ProcessNode {
    running: i64,
    context_switches: u32,
    preemptions: [u32; 16],
    /// For each kind of packet, how many were queued and how many are done.
    queue: [[u32; 2]; KINDS],
    dma: [[u32; 4]; 4],
    reserved: [u64; 8],
}
const _: () = assert!(size_of::<ProcessNode>() == 272 && size_of::<ProcessNode>() <= RESULT * 8 && std::mem::offset_of!(ProcessNode, queue) == 76 && std::mem::offset_of!(ProcessNode, dma) == 140);

/// STATUS_INVALID_PARAMETER: what a process with nothing on a card gets for an answer.
const INVALID_PARAMETER: i32 = 0xC000_000Du32 as i32;
/// What `ask` says for a Windows that hasn't the call, or whose structure isn't this one: STATUS_NOT_SUPPORTED.
const NOT_SUPPORTED: i32 = 0xC000_00BBu32 as i32;

/// Windows wrote more than the structure, or changed what it was asked: its structure isn't this one, and it isn't asked again.
static UNLIKE: AtomicBool = AtomicBool::new(false);

/// The call, if this Windows has it. Looked for by name when it's first wanted, so that a Windows without it is one that
/// says nothing, and not one PimpMyShell's programs won't start on.
fn entry() -> Option<unsafe extern "system" fn(*mut Query) -> i32> {
    use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
    static ENTRY: std::sync::OnceLock<Option<usize>> = std::sync::OnceLock::new();
    let found = ENTRY.get_or_init(|| unsafe {
        let gdi = LoadLibraryW(windows_core::w!("gdi32.dll")).ok()?;
        GetProcAddress(gdi, windows_core::s!("D3DKMTQueryStatistics")).map(|entry| entry as usize)
    });
    found.map(|entry| unsafe { std::mem::transmute::<usize, unsafe extern "system" fn(*mut Query) -> i32>(entry) })
}

/// One question: its answer, or the status Windows refused it with.
fn ask(kind: u32, (luid_low, luid_high): (u32, i32), process: isize, index: u32) -> Result<[u64; RESULT], i32> {
    let Some(entry) = entry().filter(|_| !UNLIKE.load(Ordering::Relaxed)) else { return Err(NOT_SUPPORTED) };
    let mut asking: Asking = unsafe { std::mem::zeroed() };
    (asking.query.kind, asking.query.luid_low, asking.query.luid_high, asking.query.process, asking.query.index) = (kind, luid_low, luid_high, process, index);
    let status = unsafe { entry(&mut asking.query) };
    let q = &asking.query;
    if asking.past.iter().any(|word| *word != 0) || (q.kind, q.luid_low, q.luid_high, q.process, q.index) != (kind, luid_low, luid_high, process, index) {
        UNLIKE.store(true, Ordering::Relaxed);
        return Err(NOT_SUPPORTED);
    }
    if status == 0 { Ok(asking.query.result) } else { Err(status) }
}

/// A graphics card, as its statistics are asked for: which, and how many engines and displays it says it has.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Card {
    luid: (u32, i32),
    engines: u32,
    displays: u32,
}

/// The cards there are, but the one Windows makes up out of the processor. None if they can't be asked about.
pub(crate) fn cards() -> Vec<Card> {
    let card = |luid: (u32, i32)| {
        // D3DKMT_QUERYSTATISTICS_ADAPTER_INFORMATION begins with how many memory segments, engines and displays it has.
        let answer = ask(ADAPTER, luid, 0, 0).ok()?;
        let (engines, displays) = ((answer[0] >> 32) as u32, answer[1] as u32);
        // A card has a dozen engines or so, and Windows allows it 16 displays: more is an answer that isn't the one expected.
        (1..=64).contains(&engines).then_some(Card { luid, engines, displays: displays.min(16) })
    };
    crate::procs::cards().into_iter().filter(|(_, made_up)| !made_up).filter_map(|(luid, _)| card(luid)).collect()
}

/// How long process `pid` has had each card's 3D engine at work, in tenths of a microsecond since it started: that's a card's first
/// engine, whoever made it. None if Windows won't say, of one that's kept from being looked at (some games' are).
pub(crate) fn drew(cards: &[Card], pid: u32) -> Option<Vec<u64>> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_INFORMATION};
    let process = unsafe { OpenProcess(PROCESS_QUERY_INFORMATION, false, pid) }.ok()?;
    let asked = |card: &Card| match ask(PROCESS_NODE, card.luid, process.0 as isize, 0) {
        Ok(answer) => Some(answer[0]),
        // It has nothing on that card.
        Err(INVALID_PARAMETER) => Some(0),
        Err(_) => None,
    };
    let drew = cards.iter().map(asked).collect();
    unsafe {
        let _ = CloseHandle(process);
    }
    drew
}

/// How long each card's 3D engine has been at work for everybody, since Windows started. Only for asking of cards that are at work
/// (`NODE`).
pub(crate) fn drew_in_all(cards: &[Card]) -> Option<Vec<u64>> {
    cards.iter().map(|card| ask(NODE, card.luid, 0, 0).ok().map(|answer| answer[0])).collect()
}

/// What a process has queued on every engine of every card.
fn jobs_of(cards: &[Card], pid: u32) -> Asked {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_INFORMATION};
    // Not PROCESS_QUERY_LIMITED_INFORMATION, which every process gives: with that the answer is always "invalid parameter".
    // The Desktop Window Manager, and anything else of the system's, doesn't open this way for this user.
    let Ok(process) = (unsafe { OpenProcess(PROCESS_QUERY_INFORMATION, false, pid) }) else { return Asked::Refused };
    let mut jobs = Jobs::new();
    // Whether any card had something counted for it, and whether any wouldn't say (or there's none to ask).
    let (mut counted, mut refused) = (false, cards.is_empty());
    'cards: for card in cards {
        for engine in 0..card.engines {
            match ask(PROCESS_NODE, card.luid, process.0 as isize, engine) {
                Ok(answer) => {
                    let node = unsafe { answer.as_ptr().cast::<ProcessNode>().read() };
                    jobs.push(node.queue.map(|[queued, _done]| queued));
                    counted = true;
                }
                // Nothing on this card: which is said of its first engine, and is so of them all.
                Err(INVALID_PARAMETER) if engine == 0 => {
                    jobs.extend(std::iter::repeat_n([0; KINDS], card.engines as usize));
                    break;
                }
                Err(_) => {
                    refused = true;
                    break 'cards;
                }
            }
        }
    }
    unsafe {
        let _ = CloseHandle(process);
    }
    match (refused, counted) {
        (true, _) => Asked::Refused,
        (false, true) => Asked::Counted(jobs),
        (false, false) => Asked::Nothing(jobs),
    }
}

/// How many frames have been put on each display of each card (D3DKMT_QUERYSTATISTICS_VIDPNSOURCE_INFORMATION's first
/// count, everybody's: "both by Blt and Flip"). None if there's no card to ask, or one won't say.
fn frames(cards: &[Card]) -> Option<Vec<u32>> {
    let displays = cards.iter().flat_map(|card| (0..card.displays).map(move |display| (card.luid, display)));
    let frames: Option<Vec<u32>> = displays.map(|(luid, display)| ask(VIDPNSOURCE, luid, 0, display).ok().map(|answer| answer[0] as u32)).collect();
    frames.filter(|frames| !frames.is_empty())
}

// ---------------------------------------------------------------------------------------------
// The processors

/// SYSTEM_PROCESSOR_PERFORMANCE_INFORMATION, with its reserved fields named (winternl.h hides the time in deferred calls
/// and in interrupts as Reserved1, and the count of interrupts as Reserved2). Times in 100 ns.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct ProcessorTimes {
    idle: i64,
    kernel: i64,
    user: i64,
    pub(crate) deferred: i64,
    pub(crate) interrupt: i64,
    pub(crate) interrupts: u32,
}
const _: () = assert!(size_of::<ProcessorTimes>() == 48);

/// SYSTEM_INTERRUPT_INFORMATION, a processor's.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct InterruptCounts {
    context_switches: u32,
    pub(crate) deferred: u32,
    deferred_rate: u32,
    time_increment: u32,
    deferred_bypasses: u32,
    apc_bypasses: u32,
}
const _: () = assert!(size_of::<InterruptCounts>() == 24);

/// What Windows keeps under `class` for each processor of processor group `group`, which is how it's asked of a PC with more
/// than 64 of them: as many whole entries as it says it wrote. None if it won't say.
pub(crate) fn per_processor_of<T: Copy>(class: i32, group: u16) -> Option<Vec<T>> {
    #[link(name = "ntdll")]
    unsafe extern "system" {
        fn NtQuerySystemInformationEx(class: i32, input: *const core::ffi::c_void, input_room: u32, to: *mut core::ffi::c_void, room: u32, needed: *mut u32) -> i32;
    }
    let mut room = vec![0u64; 64 * size_of::<T>() / 8];
    let (bytes, mut filled) = (room.len() * 8, 0u32);
    let status = unsafe { NtQuerySystemInformationEx(class, (&raw const group).cast(), size_of::<u16>() as u32, room.as_mut_ptr().cast(), bytes as u32, &mut filled) };
    let filled = filled as usize;
    if status != 0 || filled == 0 || filled > bytes || !filled.is_multiple_of(size_of::<T>()) {
        return None;
    }
    Some((0..filled / size_of::<T>()).map(|i| unsafe { room.as_ptr().cast::<T>().add(i).read_unaligned() }).collect())
}

/// What Windows keeps for each processor under `class`: as many whole entries as it says it wrote. For up to 64 processors,
/// which is as many as it answers for at once (a group of them, on a PC with more). None if it won't say.
fn per_processor<T: Copy>(class: i32) -> Option<Vec<T>> {
    #[link(name = "ntdll")]
    unsafe extern "system" {
        fn NtQuerySystemInformation(class: i32, to: *mut core::ffi::c_void, room: u32, needed: *mut u32) -> i32;
    }
    let mut room = vec![0u64; 64 * size_of::<T>() / 8];
    let (bytes, mut filled) = (room.len() * 8, 0u32);
    let status = unsafe { NtQuerySystemInformation(class, room.as_mut_ptr().cast(), bytes as u32, &mut filled) };
    let filled = filled as usize;
    if status != 0 || filled == 0 || filled > bytes || !filled.is_multiple_of(size_of::<T>()) {
        return None;
    }
    Some((0..filled / size_of::<T>()).map(|i| unsafe { room.as_ptr().cast::<T>().add(i).read_unaligned() }).collect())
}

/// SystemProcessorPerformanceInformation and SystemInterruptInformation.
pub(crate) const PROCESSOR_TIMES: i32 = 8;
pub(crate) const INTERRUPT_COUNTS: i32 = 23;

/// The whole PC's counts, as they are now.
fn pc(cards: &[Card]) -> Pc {
    let times = per_processor::<ProcessorTimes>(PROCESSOR_TIMES);
    let counts = per_processor::<InterruptCounts>(INTERRUPT_COUNTS);
    Pc {
        frames: frames(cards),
        interrupts: times.as_ref().map(|times| times.iter().map(|t| t.interrupts).collect()),
        deferred: counts.map(|counts| counts.iter().map(|c| c.deferred).collect()),
        in_them: times.map(|times| (times.iter().map(|t| (t.deferred.max(0) + t.interrupt.max(0)) as u64).sum(), times.len() as u32)),
    }
}

/// How many times a second the main display shows a picture, new or not, as its mode has it. Not what the compositor
/// says of itself (`DwmGetCompositionTimingInfo`): that's a rate it measures, which reads a hertz or so under the mode's,
/// and its call takes a couple of milliseconds. None where the mode leaves it to the hardware.
fn refresh() -> Option<f32> {
    use windows::Win32::Graphics::Gdi::{DEVMODEW, ENUM_CURRENT_SETTINGS, EnumDisplaySettingsW};
    let mut mode = DEVMODEW { dmSize: size_of::<DEVMODEW>() as u16, ..Default::default() };
    let asked = unsafe { EnumDisplaySettingsW(windows_core::PCWSTR::null(), ENUM_CURRENT_SETTINGS, &mut mode) }.as_bool();
    (asked && (2..=1000).contains(&mode.dmDisplayFrequency)).then_some(mode.dmDisplayFrequency as f32)
}

// ---------------------------------------------------------------------------------------------
// Looking

/// What a look came to: each process's figures by its number, the taskbar thread's, and the whole PC's.
#[derive(Clone, Debug, PartialEq)]
pub struct Looked {
    pub procs: HashMap<u32, Rates>,
    /// None if there's no taskbar.
    pub taskbar: Option<ThreadRates>,
    pub pc: PcRates,
}

/// The looks so far, for as long as somebody's watching: made when they start, dropped when they stop, and it's only a
/// `look` that asks Windows anything.
pub struct Watch {
    cards: Vec<Card>,
    refresh: Option<f32>,
    /// When the last look was, and what it saw.
    before: Option<Instant>,
    seen: HashMap<u32, Seen>,
    recent: HashMap<u32, Recent<Did>>,
    thread: Option<TaskbarThread>,
    thread_recent: Recent<ThreadDid>,
    pc: Pc,
    pc_recent: Recent<PcDid>,
}

impl Default for Watch {
    fn default() -> Watch {
        Watch::new()
    }
}

impl Watch {
    pub fn new() -> Watch {
        Watch { cards: cards(), refresh: refresh(), before: None, seen: HashMap::new(), recent: HashMap::new(), thread: None, thread_recent: Recent::default(), pc: Pc::default(), pc_recent: Recent::default() }
    }

    /// A look at the processes `procs`, which are `look`'s, at Explorer's taskbar thread and at the whole PC: what each has
    /// been doing over the last few looks.
    pub fn look(&mut self, look: &Look, procs: &[&crate::procs::Proc]) -> Looked {
        let now = Instant::now();
        let secs = self.before.replace(now).map(|before| now.duration_since(before).as_secs_f64());
        // A card that came or went since: the next look finds it, and until then nothing's known of it.
        if self.cards.is_empty() {
            self.cards = cards();
        }
        let jobs = trusted(procs.iter().map(|p| (p.pid, jobs_of(&self.cards, p.pid))).collect());
        let seen = procs.iter().map(|p| (p.pid, Seen { started: p.started, kernel: p.kernel, asked: p.asked, threads: look.threads(p.pid), jobs: jobs.get(&p.pid).cloned().flatten() })).collect();
        let procs = self.took(secs, seen);
        let thread = look.taskbar();
        match self.thread.as_ref().zip(thread.as_ref()).and_then(|(before, now)| thread_did(before, now)).zip(secs) {
            Some((did, secs)) => self.thread_recent.add(secs, did),
            None => self.thread_recent = Recent::default(),
        }
        self.thread = thread;
        let pc = pc(&self.cards);
        if let Some(secs) = secs {
            self.pc_recent.add(secs, pc_did(&self.pc, &pc));
        }
        self.pc = pc;
        let taskbar = self.thread.map(|_| thread_rates(&self.thread_recent, crate::procs::cycles_a_second(), crate::procs::processors()));
        Looked { procs, taskbar, pc: pc_rates(&self.pc_recent, self.refresh) }
    }

    /// What each process has been doing, now that `seen` is what Windows has counted for each, `secs` after the look
    /// before (None for the first). A process that wasn't there before has nothing to say until the next look; one that's
    /// gone is forgotten, and so is one whose number another process has now.
    fn took(&mut self, secs: Option<f64>, seen: HashMap<u32, Seen>) -> HashMap<u32, Rates> {
        self.recent.retain(|pid, _| seen.contains_key(pid));
        for (pid, now) in &seen {
            match self.seen.get(pid).and_then(|before| did(before, now)).zip(secs) {
                Some((did, secs)) => self.recent.entry(*pid).or_default().add(secs, did),
                None => drop(self.recent.remove(pid)),
            }
        }
        self.seen = seen;
        let processors = crate::procs::processors();
        self.seen.keys().map(|pid| (*pid, self.recent.get(pid).map_or(Rates::SOON, |recent| rates(recent, processors)))).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn thread(tid: u32, started: u64, switches: u32) -> Thread {
        Thread { tid, started, switches }
    }

    fn is(rate: Rate) -> f32 {
        match rate {
            Rate::Is(rate) => rate,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn two_looks_make_a_figure() {
        let before = Seen { started: 7, kernel: 1_000_000, asked: 50, threads: vec![thread(1, 7, 100), thread(2, 8, 4_294_967_290)], jobs: Some(vec![[10, 0, 0, 0, 5, 5, 0, 5], [1, 0, 0, 0, 0, 0, 0, 0]]) };
        let now = Seen { started: 7, kernel: 1_500_000, asked: 80, threads: vec![thread(1, 7, 160), thread(2, 8, 10), thread(3, 9, 5)], jobs: Some(vec![[70, 0, 0, 0, 35, 35, 0, 35], [1, 0, 0, 0, 0, 0, 0, 0]]) };
        let did = did(&before, &now).expect("the same process");
        // The first thread's 60, the second's 16 once around, and all 5 of the one that's new.
        assert_eq!(did, Did { woken: 81, kernel: Some(500_000), asked: Some(30), jobs: Some([60, 0, 0, 0, 30, 30, 0, 30]) });
        let mut recent = Recent::default();
        recent.add(2.0, did);
        let rates = rates(&recent, 4);
        assert_eq!((is(rates.woken), is(rates.asked), is(rates.jobs), is(rates.drawing), is(rates.waits), is(rates.frames)), (40.5, 15.0, 75.0, 30.0, 30.0, 15.0));
        assert_eq!(rates.kernel, Rate::Soon, "one look's ticks of the clock say too little");
    }

    #[test]
    fn a_thread_that_ended_takes_nothing_back() {
        // Its 5000 are gone from the sum: what the others did is still what they did.
        let before = [thread(1, 1, 5000), thread(2, 1, 10)];
        assert_eq!(woken(&before, &[thread(2, 1, 25)]), 15);
        // And a thread with a number that was another's is a new one.
        assert_eq!(woken(&before, &[thread(1, 99, 3), thread(2, 1, 10)]), 3);
        assert_eq!(woken(&[], &[]), 0);
    }

    #[test]
    fn figures_are_averaged_over_the_last_five_looks() {
        let mut recent = Recent::default();
        assert_eq!(recent.rate(|did: &Did| Some(did.woken)), Rate::Soon);
        for (i, woken) in [10u64, 20, 30, 40, 50, 60, 70].into_iter().enumerate() {
            recent.add(2.0, Did { woken, kernel: Some(156_250), ..Did::default() });
            assert_eq!(recent.full(), i >= 4);
            // Its time in the kernel waits for all five: then a tick each look is a tick every two seconds, of one of four processors.
            let kernel = rates(&recent, 4).kernel;
            if i >= 4 { assert!((is(kernel) - 0.1953).abs() < 0.001, "{kernel:?}") } else { assert_eq!(kernel, Rate::Soon) }
        }
        // The first two are forgotten: 30 to 70 over ten seconds.
        assert_eq!(is(recent.rate(|did| Some(did.woken))), 25.0);
        // Looks further apart count for more: 250 in 10 s and 30 in 1 s.
        let mut uneven = Recent::default();
        uneven.add(10.0, Did { woken: 250, ..Did::default() });
        uneven.add(1.0, Did { woken: 30, ..Did::default() });
        assert!((is(uneven.rate(|did| Some(did.woken))) - 280.0 / 11.0).abs() < 0.001);
        // No time between two looks is no look.
        uneven.add(0.0, Did { woken: 1_000_000, ..Did::default() });
        assert!((is(uneven.rate(|did| Some(did.woken))) - 280.0 / 11.0).abs() < 0.001);
    }

    #[test]
    fn what_windows_would_not_say_is_unknown_and_never_nought() {
        let mut recent = Recent::default();
        recent.add(2.0, Did { woken: 4, jobs: Some([8; KINDS]), ..Did::default() });
        recent.add(2.0, Did { woken: 4, jobs: None, ..Did::default() });
        let now = rates(&recent, 4);
        assert_eq!((now.jobs, now.drawing, now.waits, now.frames, now.asked), (Rate::Unknown, Rate::Unknown, Rate::Unknown, Rate::Unknown, Rate::Unknown));
        assert_eq!(is(now.woken), 2.0);
        // Once it says again, it's over the looks that did say: 64 and 32 in four seconds, not six.
        recent.add(2.0, Did { woken: 4, jobs: Some([4; KINDS]), ..Did::default() });
        assert_eq!(is(rates(&recent, 4).jobs), 24.0);
        // A process that couldn't be asked at either look, or at one of them.
        let asked = Seen { jobs: Some(vec![[1; KINDS]]), ..Seen::default() };
        let refused = Seen { jobs: None, ..Seen::default() };
        assert_eq!(did(&refused, &refused).unwrap().jobs, None);
        assert_eq!(did(&asked, &refused).unwrap().jobs, None);
        assert_eq!(did(&refused, &asked).unwrap().jobs, None);
        assert_eq!(did(&asked, &asked).unwrap().jobs, Some([0; KINDS]));
    }

    #[test]
    fn a_count_that_went_backwards_is_not_a_count() {
        // Around: from just under four thousand million to just over nought.
        assert_eq!(step(u32::MAX - 5, 10), Some(16));
        assert_eq!(step(10, 10), Some(0));
        // Started over: there's no telling what was done between.
        assert_eq!(step(5000, 20), None);
        assert_eq!(step(u32::MAX - 5, 3 << 30), None);
        let before = Seen { started: 1, kernel: 500, asked: 500, threads: vec![], jobs: Some(vec![[900; KINDS]]) };
        let again = Seen { started: 1, kernel: 400, asked: 300, threads: vec![], jobs: Some(vec![[3; KINDS]]) };
        assert_eq!(did(&before, &again), Some(Did { woken: 0, kernel: None, asked: None, jobs: None }));
        // Another card's engines among them since: not the same counts to compare.
        let more = Seen { jobs: Some(vec![[900; KINDS], [0; KINDS]]), ..before.clone() };
        assert_eq!(did(&before, &more).unwrap().jobs, None);
        // The process's number given to another: nothing at all.
        assert_eq!(did(&before, &Seen { started: 2, ..before.clone() }), None);
    }

    #[test]
    fn processes_come_and_go_between_looks() {
        let mut watch = Watch { cards: Vec::new(), refresh: None, before: None, seen: HashMap::new(), recent: HashMap::new(), thread: None, thread_recent: Recent::default(), pc: Pc::default(), pc_recent: Recent::default() };
        let seen = |started: u64, switches: u32| Seen { started, kernel: 0, asked: u64::from(switches), threads: vec![thread(1, started, switches)], jobs: Some(vec![[switches; KINDS]]) };
        let woken = |rates: &HashMap<u32, Rates>, pid: u32| rates.get(&pid).map(|rates| rates.woken);
        // The first look: there, and nothing to say yet.
        let first = watch.took(None, HashMap::from([(10, seen(1, 100)), (20, seen(1, 100))]));
        assert_eq!(first.get(&10), Some(&Rates::SOON));
        // The second: figures for those that were there, nothing yet for the one that's new.
        let second = watch.took(Some(2.0), HashMap::from([(10, seen(1, 140)), (20, seen(1, 100)), (30, seen(5, 7))]));
        assert_eq!((woken(&second, 10), woken(&second, 20), woken(&second, 30)), (Some(Rate::Is(20.0)), Some(Rate::Is(0.0)), Some(Rate::Soon)));
        assert_eq!(second[&10].jobs, Rate::Is(160.0));
        // The third: one's gone, and isn't in what's said; the new one has its first figures.
        let third = watch.took(Some(2.0), HashMap::from([(10, seen(1, 200)), (30, seen(5, 9))]));
        assert_eq!((woken(&third, 10), woken(&third, 20), woken(&third, 30)), (Some(Rate::Is(25.0)), None, Some(Rate::Is(1.0))));
        assert!(!watch.recent.contains_key(&20) && !watch.seen.contains_key(&20));
        // The fourth: 10's number is another process's now, which starts from nothing; and 20's back, as new as it was. The
        // one that did nothing this time did 2 in its two looks' four seconds.
        let fourth = watch.took(Some(2.0), HashMap::from([(10, seen(77, 3)), (20, seen(1, 500)), (30, seen(5, 9))]));
        assert_eq!((woken(&fourth, 10), woken(&fourth, 20), woken(&fourth, 30)), (Some(Rate::Soon), Some(Rate::Soon), Some(Rate::Is(0.5))));
        let fifth = watch.took(Some(2.0), HashMap::from([(10, seen(77, 13))]));
        assert_eq!(woken(&fifth, 10), Some(Rate::Is(5.0)));
        assert_eq!(fifth.len(), 1);
    }

    #[test]
    fn nothing_on_a_card_is_believed_only_where_the_question_works() {
        let (counted, nothing) = (vec![[3; KINDS]], vec![[0; KINDS]]);
        // Somebody had something counted: so the one with nothing has nothing, and the one that can't be opened is unknown.
        let known = trusted(vec![(1, Asked::Counted(counted.clone())), (2, Asked::Nothing(nothing.clone())), (3, Asked::Refused)]);
        assert_eq!((known[&1].clone(), known[&2].clone(), known[&3].clone()), (Some(counted), Some(nothing.clone()), None));
        // Nobody had: a Windows that says "nothing" to everything isn't believed.
        let unknown = trusted(vec![(2, Asked::Nothing(nothing)), (3, Asked::Refused)]);
        assert_eq!((unknown[&2].clone(), unknown[&3].clone()), (None, None));
    }

    #[test]
    fn the_taskbar_thread_and_the_whole_pc() {
        let at = |switches: u32, cycles: Option<u64>| TaskbarThread { thread: thread(4, 4, switches), cycles };
        assert_eq!(thread_did(&at(100, Some(1_000)), &at(180, Some(9_000))), Some(ThreadDid { woken: 80, cycles: Some(8_000) }));
        assert_eq!(thread_did(&at(100, None), &at(180, Some(9_000))).unwrap().cycles, None);
        assert_eq!(thread_did(&at(100, Some(1)), &TaskbarThread { thread: thread(5, 4, 180), cycles: Some(2) }), None, "Explorer was restarted");
        let mut recent = Recent::default();
        recent.add(2.0, ThreadDid { woken: 80, cycles: Some(600_000_000) });
        // 300 M cycles a second where a processor does 3000 M: a tenth of one, of four.
        let rates = thread_rates(&recent, Some(3e9), 4);
        assert_eq!((is(rates.woken), is(rates.cpu)), (40.0, 2.5));
        assert_eq!(thread_rates(&recent, None, 4).cpu, Rate::Unknown);
        assert_eq!(thread_rates(&Recent::default(), Some(3e9), 4).cpu, Rate::Soon);

        let before = Pc { frames: Some(vec![100, 0]), interrupts: Some(vec![u32::MAX - 9, 50]), deferred: Some(vec![5, 5]), in_them: Some((1_000_000, 2)) };
        let now = Pc { frames: Some(vec![340, 0]), interrupts: Some(vec![10, 80]), deferred: Some(vec![25, 6]), in_them: Some((3_000_000, 2)) };
        let did = pc_did(&before, &now);
        assert_eq!(did, PcDid { frames: Some(240), interrupts: Some(50), deferred: Some(21), in_them: Some(1_000_000) });
        let mut recent = Recent::default();
        recent.add(2.0, did);
        let rates = pc_rates(&recent, Some(240.0));
        // Two processors spent 0.2 s between them in two seconds: 5% of their time.
        assert_eq!((is(rates.frames), is(rates.interrupts), is(rates.deferred), is(rates.in_them), rates.refresh), (120.0, 25.0, 10.5, 5.0, Some(240.0)));
        // A display more or fewer, a processor more or fewer, or nothing said: unknown, each by itself.
        let other = pc_did(&before, &Pc { frames: Some(vec![340]), interrupts: None, deferred: Some(vec![25, 6]), in_them: Some((3_000_000, 4)) });
        assert_eq!(other, PcDid { frames: None, interrupts: None, deferred: Some(21), in_them: None });
        // A display's count that started over.
        assert_eq!(pc_did(&now, &before).frames, None);
        assert_eq!(pc_did(&Pc::default(), &Pc::default()), PcDid::default());
    }

    /// What the structures are taken to be, and what Windows says through them on the PC this is built on: whatever it
    /// says, it's a refusal or counts, and never anything read from past an answer.
    #[test]
    fn windows_can_be_asked() {
        assert_eq!((size_of::<Query>(), size_of::<Asking>(), size_of::<ProcessNode>()), (808, 808 + 512, 272));
        let cards = cards();
        let us = jobs_of(&cards, std::process::id());
        // A test has nothing on a card. Where there's a card, that's what's said; and it's the same shape every time.
        if let Some(card) = cards.first() {
            assert!((1..=64).contains(&card.engines) && card.displays <= 16, "{card:?}");
            let engines: usize = cards.iter().map(|card| card.engines as usize).sum();
            assert_eq!(us, Asked::Nothing(vec![[0; KINDS]; engines]));
            assert!(frames(&cards).is_none_or(|frames| frames.len() == cards.iter().map(|card| card.displays as usize).sum::<usize>()));
        } else {
            assert_eq!(us, Asked::Refused);
        }
        // A process that isn't there can't be opened; and a card that isn't there is refused, which isn't Windows' structure being another.
        assert_eq!(jobs_of(&cards, u32::MAX - 3), Asked::Refused);
        assert!(ask(ADAPTER, (0xFFFF_FFF0, 0x7FFF_FFF0), 0, 0).is_err());
        assert!(!UNLIKE.load(Ordering::Relaxed), "the structure Windows wrote is the one asked for");
        // The processors' counts are there, as many of one as of the other.
        let pc = pc(&cards);
        let processors = pc.interrupts.as_ref().expect("interrupt counts").len();
        assert!(processors >= 1 && pc.deferred.as_ref().map(Vec::len) == Some(processors) && pc.in_them.map(|(_, of)| of as usize) == Some(processors), "{pc:?}");
        // A whole look, twice: this process is in it, with figures the second time.
        let mut watch = Watch::new();
        assert!(watch.refresh.is_none_or(|rate| (2.0..=1000.0).contains(&rate)), "{:?}", watch.refresh);
        let look = Look::new();
        let all = look.ours();
        let procs: Vec<&crate::procs::Proc> = all.iter().collect();
        let first = watch.look(&look, &procs);
        assert!(first.procs.values().all(|rates| *rates == Rates::SOON) && first.pc.interrupts == Rate::Soon);
        std::thread::sleep(std::time::Duration::from_millis(60));
        let look = Look::new();
        let second = watch.look(&look, &look.ours().iter().collect::<Vec<_>>());
        assert!(matches!(second.pc.interrupts, Rate::Is(n) if n >= 0.0) && matches!(second.pc.in_them, Rate::Is(share) if (0.0..=100.0).contains(&share)), "{:?}", second.pc);
    }
}
