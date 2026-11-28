//! Who's using it: the programs using a meter's device most, and the part of it under the pointer, for the boxes the TAP stands
//! above a meter's tooltip (pms-tap's tooltip.rs). Built-in meters only: a meter of the user's own counters could be of anything.
//!
//! Nothing's done for it until somebody looks. The TAP says when the pointer has rested on a meter (a named event the daemon
//! made, then `looking` over the pipe); from then on the daemon looks once at once, again half a second later (a rate needs two
//! looks), and then about once a second, with the hovered meter's own push where it can; and the moment the tooltip closes, all
//! of it is dropped (`Watch::stop`). What it looks at, per meter (the note this was built from has how each was found to work):
//!
//! - **CPU**: every process's cycles, from the list the system keeps of every process (procs.rs's `Look`, which opens none of
//!   them), as a share of all the processors; what no process had (interrupts, programs that ended) is the rest. Under a thread's
//!   bar, that processor's own interrupts and deferred calls: Windows keeps no unprivileged record of which program ran on which
//!   processor. On a PC with both kinds of core, and only once cores.rs has shown its count can be believed there, the programs
//!   by what they had on the kind of core under the pointer.
//! - **GPU**: the meter's own counters (`GPU Engine`), which are per process and per engine, kept by process only while someone
//!   looks: each program's busiest engine, and under an engine's bar, that engine's own.
//! - **VRAM**: `GPU Process Memory`'s dedicated usage of that card, by process, in a query opened, read once and closed.
//! - **Network**: each process's count of bytes sent and received (cores.rs's `network_bytes`), for those this user may open; the
//!   rest is the interfaces' total less those shown, never under nothing.
//! - **Disk**: what each process read and wrote, of files, pipes and devices: file I/O, not the disk's own bytes.
//! - **RAM, commit, swap**: private working sets, commit, and commit not in RAM, from the same list.
//!
//! Programs are by name, so that eight `chrome.exe` are one row of eight; PimpMyShell's own are one row; `svchost.exe` is named
//! for its service where it has just one. None of it goes to any log.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::time::{Duration, Instant};

use crate::config::{CounterSpec, Exprs, MeterSpec, Style};
use crate::lang::meters as t;
use crate::procs::Listed;

/// How many programs a box names.
const ROWS: usize = 5;
/// The widest a program's name gets in a box, in characters: longer ones end in an ellipsis.
const NAME_WIDTH: usize = 26;
/// The second look, after the first: a rate needs two.
const SECOND_LOOK: Duration = Duration::from_millis(500);
/// Then about once a second, with the meter's own push.
const EVERY: Duration = Duration::from_millis(900);
/// A meter whose push doesn't come by then is looked at all the same.
const AT_THE_LATEST: Duration = Duration::from_millis(1500);
/// A first figure with the meter's push, as soon as there's a rate to give: two looks this far apart at least.
const SOONEST: Duration = Duration::from_millis(200);
/// How long what's known of the services (which process hosts which) is kept while someone looks: they seldom change.
const SERVICES_KEPT: Duration = Duration::from_secs(10);

/// What a built-in meter shows, for who's using it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    Cpu,
    Gpu,
    /// A card's dedicated memory: which card, by its LUID as GPU counters spell it (`0x00000000_0x0000d1e4`), or all of them.
    Vram(Option<String>),
    Net,
    Disk,
    Ram,
    Swap,
    Commit,
}

impl Kind {
    /// What a meter is, if it's one of the built-in ones: by its style, or for a pie or a graph by the name it ships under (its
    /// label, which is how a user's file names a shipped meter). None for a meter of the user's own, and for a TV.
    pub fn of(spec: &MeterSpec, counters: &BTreeMap<String, CounterSpec>) -> Option<Kind> {
        if spec.set.is_some() {
            return None;
        }
        match spec.style {
            Style::Cores => return Some(Kind::Cpu),
            Style::Engines => return Some(Kind::Gpu),
            Style::Disks => return Some(Kind::Disk),
            Style::Nics => return Some(Kind::Net),
            Style::Screen | Style::Bars => return None,
            Style::History | Style::Bar | Style::Pie => {}
        }
        // `per_gpu` names each of its meters "VRAM · <the card>", and gives it a counter of that card's memory.
        let shipped = spec.label.split(" · ").next().unwrap_or_default();
        match shipped {
            "RAM" => Some(Kind::Ram),
            "SWAP" => Some(Kind::Swap),
            "COMMIT" => Some(Kind::Commit),
            "VRAM" => {
                let card = match &spec.expr {
                    Some(Exprs::One(name)) => counters.get(name).and_then(|c| match c {
                        CounterSpec::Path(path) | CounterSpec::Full { path, .. } => card_of(path),
                    }),
                    _ => None,
                };
                Some(Kind::Vram(card))
            }
            _ => None,
        }
    }
}

/// The card a counter's path is of: `\GPU Adapter Memory(luid_0x00000000_0x0000D1E4_phys_*)\...` is `0x00000000_0x0000d1e4`.
fn card_of(path: &str) -> Option<String> {
    let rest = &path[path.find("luid_")? + 5..];
    let end = rest.find("_phys").or_else(|| rest.find(')'))?;
    Some(rest[..end].to_ascii_lowercase())
}

/// A GPU engine, as the meters key it: (card, physical adapter, engine, engine type).
pub type EngineKey = (String, u32, u32, String);

/// What's under the pointer, as the sampler makes it out: the meter's kind, and which part of it.
#[derive(Clone, Debug, PartialEq)]
pub enum Part {
    /// A logical processor (group, number), under a thread's bar.
    Cpu { processor: Option<(u16, u32)> },
    /// A card (its zone), and an engine (its bar).
    Gpu { card: Option<String>, engine: Option<EngineKey> },
    Vram { card: Option<String> },
    Net,
    Disk,
    Ram,
    Swap,
    Commit,
}

impl Part {
    fn rated(&self) -> bool {
        matches!(self, Part::Cpu { .. } | Part::Net | Part::Disk)
    }
}

// ---------------------------------------------------------------------------------------------
// What the TAP says it's looking at

/// What the pointer's resting on, as the TAP says (`looking`): which meter, which of its bars, which of its GPUs or devices; and
/// the number the TAP gave this look, which its answer has to carry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Target {
    pub seq: u64,
    pub meter: usize,
    pub bar: Option<usize>,
    pub device: Option<usize>,
}

/// The TAP's answer to `looking`: `looking <seq> <meter> <bar|-> <device|->`, or `looking <seq> -` for nothing. None for an answer
/// that isn't one.
pub fn parse_looking(answer: &str) -> Option<(u64, Option<Target>)> {
    let mut words = answer.split_whitespace();
    if words.next()? != "looking" {
        return None;
    }
    let seq: u64 = words.next()?.parse().ok()?;
    let meter = words.next()?;
    if meter == "-" {
        return words.next().is_none().then_some((seq, None));
    }
    let maybe = |w: &str| -> Option<Option<usize>> { if w == "-" { Some(None) } else { w.parse().ok().map(Some) } };
    let target = Target { seq, meter: meter.parse().ok()?, bar: maybe(words.next()?)?, device: maybe(words.next()?)? };
    words.next().is_none().then_some((seq, Some(target)))
}

// ---------------------------------------------------------------------------------------------
// When to look

/// What a change in what's looked at calls for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    /// Nothing was being looked at, and still isn't.
    Nothing,
    /// A meter (or another GPU or device of one) to start on: look now.
    Start,
    /// Another part of the same: answer at once from what's been seen, and go on as before.
    Answer,
    /// Nobody's looking any more: drop it all.
    Stop,
}

/// When the next look is due, for as long as someone looks.
#[derive(Clone, Debug, Default)]
pub struct Schedule {
    on: Option<On>,
}

#[derive(Clone, Debug)]
struct On {
    target: Target,
    /// When it's due by itself, whatever the meter's pushes do.
    next: Instant,
    last: Option<Instant>,
    looks: u32,
    /// Something's been answered since the start.
    answered: bool,
}

impl Schedule {
    /// The TAP says it's looking at `target` now (None: nothing).
    pub fn told(&mut self, target: Option<Target>, now: Instant) -> Act {
        match (&mut self.on, target) {
            (None, None) => Act::Nothing,
            (Some(_), None) => {
                self.on = None;
                Act::Stop
            }
            (Some(on), Some(t)) if on.target.meter == t.meter && on.target.device == t.device => {
                on.target = t;
                Act::Answer
            }
            (_, Some(t)) => {
                self.on = Some(On { target: t, next: now, last: None, looks: 0, answered: false });
                Act::Start
            }
        }
    }

    /// What's looked at, if anything is.
    pub fn target(&self) -> Option<Target> {
        self.on.as_ref().map(|on| on.target)
    }

    /// Whether to look now. `pushed`: the hovered meter's own figures are going to the TAP just now, which the answer is best
    /// sent with.
    pub fn due(&self, now: Instant, pushed: bool) -> bool {
        let Some(on) = &self.on else { return false };
        let since = on.last.map_or(Duration::MAX, |last| now.saturating_duration_since(last));
        now >= on.next || (pushed && (since >= EVERY || (!on.answered && on.looks > 0 && since >= SOONEST)))
    }

    /// A look's been taken, and whether it gave an answer.
    pub fn looked(&mut self, now: Instant, answered: bool) {
        if let Some(on) = &mut self.on {
            on.looks += 1;
            on.last = Some(now);
            on.answered |= answered;
            on.next = now + if on.looks == 1 { SECOND_LOOK } else { AT_THE_LATEST };
        }
    }

    /// When it's due by itself, for the daemon's wait.
    pub fn deadline(&self) -> Option<Instant> {
        self.on.as_ref().map(|on| on.next)
    }

    /// Nobody's looking, whatever was said (the setting's off, the TAP's another).
    pub fn stop(&mut self) {
        self.on = None;
    }
}

// ---------------------------------------------------------------------------------------------
// A look

/// A look at what's using what, as of one moment: only what the part under the pointer needs.
#[derive(Clone, Debug, Default)]
pub struct Snap {
    at: Option<Instant>,
    procs: Vec<Listed>,
    /// PimpMyShell's own processes.
    ours: HashSet<u32>,
    /// Network: each process's bytes sent and received so far, for those that could be asked.
    net: HashMap<u32, u64>,
    /// CPU: each logical processor's (in the meter's order) interrupts and deferred calls, and their time in them.
    processors: Vec<Option<Processor>>,
    /// CPU on a PC with both kinds of core: each process's cycles on each kind, for those that could be asked.
    kinds: HashMap<u32, crate::cores::Had>,
    /// VRAM: each process's dedicated memory on the card.
    vram: HashMap<u32, u64>,
    /// Commit: all of it, Windows' own and every process's, in bytes.
    committed: Option<u64>,
}

/// A logical processor's own figures, so far: interrupts and deferred calls, and its time in each, in 100-nanosecond steps.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Processor {
    pub interrupts: u32,
    pub interrupt_time: i64,
    pub deferred: Option<u32>,
    pub deferred_time: i64,
}

impl Snap {
    /// Looks at what `part` needs, now. `cpus`: the logical processors in the meter's order.
    pub fn take(part: &Part, cpus: &[(u16, u32)]) -> Snap {
        let look = crate::procs::Look::new();
        let mut snap = Snap { at: Some(Instant::now()), procs: look.all().to_vec(), ours: look.ours().iter().map(|p| p.pid).collect(), ..Snap::default() };
        match part {
            Part::Net => {
                snap.net = snap.procs.iter().filter(|p| p.pid > 4).filter_map(|p| Some((p.pid, crate::cores::network_bytes(p.pid)?))).collect();
            }
            Part::Cpu { processor } => {
                snap.processors = processors(cpus);
                if processor.is_some() && matches!(crate::cores::how(), crate::cores::How::Mixed(_)) {
                    let how = crate::cores::how();
                    snap.kinds = snap.procs.iter().filter(|p| p.pid > 4).filter_map(|p| Some((p.pid, crate::cores::had(p.pid, how)?))).collect();
                }
            }
            Part::Vram { card } => snap.vram = vram(card.as_deref()),
            Part::Commit => snap.committed = committed(),
            Part::Gpu { .. } | Part::Disk | Part::Ram | Part::Swap => {}
        }
        // Taken last, so that what's listed was all there by then.
        snap.at = Some(Instant::now());
        snap
    }
}

/// Each logical processor's own figures, in `cpus`' order: None for one Windows didn't answer for.
fn processors(cpus: &[(u16, u32)]) -> Vec<Option<Processor>> {
    use crate::activity::{INTERRUPT_COUNTS, InterruptCounts, PROCESSOR_TIMES, ProcessorTimes, per_processor_of};
    let mut groups: HashMap<u16, (Vec<ProcessorTimes>, Vec<InterruptCounts>)> = HashMap::new();
    for &(group, _) in cpus {
        groups.entry(group).or_insert_with(|| (per_processor_of(PROCESSOR_TIMES, group).unwrap_or_default(), per_processor_of(INTERRUPT_COUNTS, group).unwrap_or_default()));
    }
    cpus.iter()
        .map(|(group, number)| {
            let (times, counts) = groups.get(group)?;
            let time = times.get(*number as usize)?;
            Some(Processor { interrupts: time.interrupts, interrupt_time: time.interrupt, deferred: counts.get(*number as usize).map(|c| c.deferred), deferred_time: time.deferred })
        })
        .collect()
}

/// Every process's dedicated memory on `card` (all of them, without one): a query opened, read once and closed.
fn vram(card: Option<&str>) -> HashMap<u32, u64> {
    use windows::Win32::System::Performance::{PDH_HCOUNTER, PDH_HQUERY, PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhOpenQueryW};
    let mut out = HashMap::new();
    unsafe {
        let mut query = PDH_HQUERY::default();
        if PdhOpenQueryW(None, 0, &mut query) != 0 {
            return out;
        }
        let mut counter = PDH_HCOUNTER::default();
        if PdhAddEnglishCounterW(query, windows_core::w!(r"\GPU Process Memory(*)\Dedicated Usage"), 0, &mut counter) == 0 && PdhCollectQueryData(query) == 0 {
            for (name, bytes) in crate::meters::instances(counter).unwrap_or_default() {
                if let Some((pid, of)) = process_card(&name)
                    && card.is_none_or(|c| c == of)
                {
                    *out.entry(pid).or_default() += bytes.max(0.0) as u64;
                }
            }
        }
        PdhCloseQuery(query);
    }
    out
}

/// `pid_1234_luid_0x00000000_0x0000D1E4_phys_0` is process 1234's on card `0x00000000_0x0000d1e4`.
fn process_card(instance: &str) -> Option<(u32, String)> {
    let rest = instance.strip_prefix("pid_")?;
    let (pid, rest) = rest.split_once('_')?;
    let card = rest.strip_prefix("luid_")?;
    let card = card.split_once("_phys").map_or(card, |(c, _)| c);
    Some((pid.parse().ok()?, card.to_ascii_lowercase()))
}

/// All that's committed, Windows' own and every process's: the commit charge.
fn committed() -> Option<u64> {
    use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut mem = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    unsafe { GlobalMemoryStatusEx(&mut mem) }.ok()?;
    Some(mem.ullTotalPageFile.saturating_sub(mem.ullAvailPageFile))
}

/// The services each process hosts, by their display names: which is how a `svchost.exe` is told from another.
fn services() -> HashMap<u32, Vec<String>> {
    use windows::Win32::System::Services::{
        CloseServiceHandle, ENUM_SERVICE_STATUS_PROCESSW, EnumServicesStatusExW, OpenSCManagerW, SC_ENUM_PROCESS_INFO, SC_MANAGER_ENUMERATE_SERVICE, SERVICE_ACTIVE, SERVICE_WIN32,
    };
    let mut out: HashMap<u32, Vec<String>> = HashMap::new();
    unsafe {
        let Ok(manager) = OpenSCManagerW(None, None, SC_MANAGER_ENUMERATE_SERVICE) else { return out };
        let mut room = vec![0u64; 8192];
        let mut resume = 0u32;
        // Asked again from where it got to while there's more than the room holds; never more than a few times.
        for _ in 0..16 {
            let (mut needed, mut count) = (0u32, 0u32);
            let bytes = std::slice::from_raw_parts_mut(room.as_mut_ptr().cast::<u8>(), room.len() * 8);
            let asked = EnumServicesStatusExW(manager, SC_ENUM_PROCESS_INFO, SERVICE_WIN32, SERVICE_ACTIVE, Some(bytes), &mut needed, &mut count, Some(&mut resume), None);
            let entries = std::slice::from_raw_parts(room.as_ptr().cast::<ENUM_SERVICE_STATUS_PROCESSW>(), (count as usize).min(room.len() * 8 / size_of::<ENUM_SERVICE_STATUS_PROCESSW>()));
            for e in entries {
                let pid = e.ServiceStatusProcess.dwProcessId;
                if pid != 0
                    && let Ok(name) = e.lpDisplayName.to_string()
                {
                    out.entry(pid).or_default().push(name);
                }
            }
            match asked {
                Ok(()) => break,
                Err(_) if needed > 0 && resume != 0 => {
                    if (needed as usize) > room.len() * 8 {
                        room = vec![0u64; (needed as usize).div_ceil(8) + 1024];
                    }
                }
                Err(_) => break,
            }
        }
        let _ = CloseServiceHandle(manager);
    }
    out
}

// ---------------------------------------------------------------------------------------------
// What's said

/// A box's words: its heading, its rows (monospace, lined up), and a line under them, dim, that says what the figures are and
/// aren't. All empty: no box.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Said {
    pub head: String,
    pub rows: String,
    pub note: String,
}

/// The two boxes: the device's (level 2) and the part's (level 3).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Answer {
    pub device: Said,
    pub part: Said,
}

/// `meters tops <seq> <head> <rows> <note> <head> <rows> <note>`: the device's box, then the part's.
pub fn line(seq: u64, answer: &Answer) -> String {
    let q = crate::quote;
    let (d, p) = (&answer.device, &answer.part);
    format!("meters tops {seq} {} {} {} {} {} {}", q(&d.head), q(&d.rows), q(&d.note), q(&p.head), q(&p.rows), q(&p.note))
}

/// What's said of each program: by name, its processes together.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub label: String,
    pub value: f64,
    /// What's said after the figure (the busiest engine's kind).
    pub after: String,
}

/// A program, as it's shown: PimpMyShell's processes are one row, a `svchost.exe` with one service is named for it, and every other
/// process goes by its program's name, whatever its case. (key, label).
fn named(pid: u32, name: &str, ours: &HashSet<u32>, services: &HashMap<u32, Vec<String>>) -> (String, String) {
    if ours.contains(&pid) {
        return ("\u{0}ours".into(), "PimpMyShell".into());
    }
    if name.eq_ignore_ascii_case("svchost.exe")
        && let Some([only]) = services.get(&pid).map(Vec::as_slice)
    {
        return (format!("svchost\u{0}{only}"), format!("svchost: {only}"));
    }
    (name.to_lowercase(), name.to_string())
}

/// Processes put together by program (`named`): each group's label (with how many there are, "chrome.exe ×8"), and what `add`
/// makes of its processes' figures. In no particular order.
fn grouped<T>(each: impl IntoIterator<Item = (u32, String, T)>, ours: &HashSet<u32>, services: &HashMap<u32, Vec<String>>, add: impl Fn(&mut T, T)) -> Vec<(String, T)> {
    let mut groups: HashMap<String, (String, usize, T)> = HashMap::new();
    for (pid, name, value) in each {
        let (key, label) = named(pid, &name, ours, services);
        match groups.get_mut(&key) {
            Some(g) => {
                g.1 += 1;
                add(&mut g.2, value);
            }
            None => {
                groups.insert(key, (label, 1, value));
            }
        }
    }
    groups
        .into_iter()
        .map(|(key, (label, n, value))| (if n > 1 && key != "\u{0}ours" { format!("{label} ×{n}") } else { label }, value))
        .collect()
}

/// The busiest `ROWS`, busiest first (by name where they're level), of what's at least `least`.
fn top(mut rows: Vec<Row>, least: f64) -> Vec<Row> {
    rows.retain(|r| r.value.is_finite() && r.value >= least);
    rows.sort_by(|a, b| b.value.total_cmp(&a.value).then_with(|| a.label.cmp(&b.label)));
    rows.truncate(ROWS);
    rows
}

/// What's left of `total` once `shown` is taken out of it: never less than nothing, as the counts it's from aren't taken at quite
/// the same moment.
pub fn remainder(total: f64, shown: &[Row]) -> f64 {
    (total - shown.iter().map(|r| r.value).sum::<f64>()).max(0.0)
}

/// A name cut to `NAME_WIDTH`, an ellipsis where it's cut.
fn cut(name: &str) -> String {
    if name.chars().count() <= NAME_WIDTH { name.to_string() } else { name.chars().take(NAME_WIDTH - 1).chain(['…']).collect() }
}

/// The rows, their names padded so that the figures line up; and the rest last, if there's one.
fn rows_text(rows: &[Row], rest: Option<(&str, f64)>, figure: impl Fn(f64) -> String) -> String {
    let mut all: Vec<(String, String)> = rows.iter().map(|r| (cut(&r.label), if r.after.is_empty() { figure(r.value) } else { format!("{}  {}", figure(r.value), r.after) })).collect();
    if let Some((label, v)) = rest {
        all.push((label.to_string(), figure(v)));
    }
    if all.is_empty() {
        return t::NOBODY.t().to_string();
    }
    let width = all.iter().map(|(n, _)| n.chars().count()).max().unwrap_or(0);
    all.iter().map(|(name, value)| format!("{name:<width$}  {value}")).collect::<Vec<_>>().join("\n")
}

/// A share, to a tenth: always six characters.
fn percent(v: f64) -> String {
    if v.is_finite() { format!("{:>5.1}%", v.clamp(0.0, 100.0)) } else { format!("{:>6}", "–") }
}

fn rate(v: f64) -> String {
    crate::meters::tip_amount(v, 1024.0, &["B/s", "KB/s", "MB/s", "GB/s"])
}

fn bytes(v: f64) -> String {
    crate::meters::tip_amount(v, 1024.0, &["B", "KB", "MB", "GB", "TB"])
}

/// The least a figure is worth a row for: what shows as more than nothing.
const LEAST_PERCENT: f64 = 0.05;
const LEAST_BYTES: f64 = 1.0;

/// What's needed besides two looks: from the meters.
#[derive(Clone, Copy, Debug, Default)]
pub struct Context<'a> {
    /// The logical processors there are, in the CPU meter's order.
    pub cpus: &'a [(u16, u32)],
    /// Every process's use of every GPU engine just now, in percent: kept while someone looks at a GPU.
    pub engines: Option<&'a HashMap<(u32, EngineKey), f64>>,
    /// The network interfaces' bytes a second, sent and received, all of them together.
    pub network: Option<f64>,
}

/// What a process was between two looks: the same process at both (by when it started), and what it had at each.
fn between<'a>(before: &'a Snap, now: &'a Snap) -> impl Iterator<Item = (&'a Listed, &'a Listed)> + 'a {
    let was: HashMap<u32, &Listed> = before.procs.iter().map(|p| (p.pid, p)).collect();
    now.procs.iter().filter_map(move |p| was.get(&p.pid).filter(|b| b.started == p.started).map(|b| (*b, p)))
}

/// How long between two looks, in seconds. None if they aren't two.
fn apart(before: &Snap, now: &Snap) -> Option<f64> {
    let secs = now.at?.checked_duration_since(before.at?)?.as_secs_f64();
    (secs > 0.01).then_some(secs)
}

/// The answer for `part`, from the last two looks (`before` is None until there have been two). None if there's nothing to say yet:
/// a rate with only one look, or a GPU whose counters haven't been read by process yet.
pub fn answer(part: &Part, before: Option<&Snap>, now: &Snap, services: &HashMap<u32, Vec<String>>, cx: &Context) -> Option<Answer> {
    let said = |head: t::Id, rows: String, note: String| Said { head: head.t().to_string(), rows, note };
    let processors = if cx.cpus.is_empty() { crate::procs::processors() as usize } else { cx.cpus.len() } as f64;
    let ours = &now.ours;
    let rows = |each: Vec<(u32, String, f64)>| -> Vec<Row> { grouped(each, ours, services, |a, b| *a += b).into_iter().map(|(label, value)| Row { label, value, after: String::new() }).collect() };
    let name_of = |pid: u32| now.procs.iter().find(|p| p.pid == pid).map(|p| p.name.clone());
    if part.rated() && before.is_none() {
        return None;
    }
    Some(match part {
        Part::Cpu { processor } => {
            let (before, secs) = (before?, apart(before?, now)?);
            let rate_per = crate::procs::cycles_a_second();
            // A share of every processor's time: by the cycles, which are exact, where there's a rate to turn them into time by.
            let share = |b: &Listed, n: &Listed| match rate_per {
                Some(r) => n.cycles.saturating_sub(b.cycles) as f64 / (secs * r * processors) * 100.0,
                None => (n.times.0 + n.times.1).saturating_sub(b.times.0 + b.times.1) as f64 / (secs * 1e7 * processors) * 100.0,
            };
            let mut idle = None;
            let mut each = Vec::new();
            for (b, n) in between(before, now) {
                if n.pid == 0 {
                    idle = Some(share(b, n));
                } else {
                    each.push((n.pid, n.name.clone(), share(b, n)));
                }
            }
            let shown = top(rows(each), LEAST_PERCENT);
            // What isn't any process's: all that isn't idle, less what's listed.
            let rest = idle.map(|idle| remainder(100.0 - idle.min(100.0), &shown)).filter(|r| *r >= LEAST_PERCENT);
            let device = said(t::TOP_CPU, rows_text(&shown, rest.map(|r| (t::REST_CPU.t(), r)), percent), t::NOTE_CPU.with(&[("n", &processors)]));
            let part = match processor {
                Some(p) => processor_said(*p, before, now, secs, services, cx, rate_per, processors),
                None => Said::default(),
            };
            Answer { device, part }
        }
        Part::Gpu { card, engine } => {
            let engines = cx.engines?;
            // Each process's engines on the card (every card's, without one), and the busiest.
            let mut each: Vec<(u32, String, HashMap<&EngineKey, f64>)> = Vec::new();
            let mut by_pid: HashMap<u32, HashMap<&EngineKey, f64>> = HashMap::new();
            for ((pid, key), v) in engines {
                if card.as_ref().is_none_or(|c| *c == key.0) {
                    *by_pid.entry(*pid).or_default().entry(key).or_default() += v;
                }
            }
            for (pid, keys) in by_pid {
                if let Some(name) = name_of(pid) {
                    each.push((pid, name, keys));
                }
            }
            let groups = grouped(each, ours, services, |a, b| {
                for (k, v) in b {
                    *a.entry(k).or_default() += v;
                }
            });
            let busiest: Vec<Row> = groups
                .into_iter()
                .filter_map(|(label, keys)| {
                    let (key, v) = keys.into_iter().max_by(|a, b| a.1.total_cmp(&b.1).then_with(|| b.0.2.cmp(&a.0.2)))?;
                    Some(Row { label, value: v, after: crate::procs::engine_kind(&format!("engtype_{}", key.3)) })
                })
                .collect();
            let shown = top(busiest, LEAST_PERCENT);
            let device = said(t::TOP_GPU, rows_text(&shown, None, percent), t::NOTE_GPU.t().to_string());
            let part = match engine {
                Some(key) => {
                    let on: Vec<(u32, String, f64)> = engines.iter().filter(|((_, k), _)| k == key).filter_map(|((pid, _), v)| Some((*pid, name_of(*pid)?, *v))).collect();
                    let total: f64 = engines.iter().filter(|((_, k), _)| k == key).map(|(_, v)| *v).sum();
                    let shown = top(rows(on), LEAST_PERCENT);
                    let rest = Some(remainder(total, &shown)).filter(|r| *r >= LEAST_PERCENT);
                    said(t::TOP_ENGINE, rows_text(&shown, rest.map(|r| (t::REST.t(), r)), percent), String::new())
                }
                None => Said::default(),
            };
            Answer { device, part }
        }
        Part::Vram { .. } => {
            let each = now.vram.iter().filter_map(|(pid, b)| Some((*pid, name_of(*pid)?, *b as f64))).collect();
            let shown = top(rows(each), LEAST_BYTES);
            Answer { device: said(t::TOP_VRAM, rows_text(&shown, None, bytes), t::NOTE_VRAM.t().to_string()), part: Said::default() }
        }
        Part::Net => {
            let (before, secs) = (before?, apart(before?, now)?);
            let each = between(before, now)
                .filter_map(|(b, n)| {
                    let (was, is) = (before.net.get(&b.pid)?, now.net.get(&n.pid)?);
                    Some((n.pid, n.name.clone(), is.saturating_sub(*was) as f64 / secs))
                })
                .collect();
            let shown = top(rows(each), LEAST_BYTES);
            let rest = cx.network.map(|total| remainder(total, &shown)).filter(|r| *r >= LEAST_BYTES);
            Answer { device: said(t::TOP_NET, rows_text(&shown, rest.map(|r| (t::REST_NET.t(), r)), rate), t::NOTE_NET.t().to_string()), part: Said::default() }
        }
        Part::Disk => {
            let (before, secs) = (before?, apart(before?, now)?);
            let each = between(before, now).map(|(b, n)| (n.pid, n.name.clone(), n.moved.saturating_sub(b.moved) as f64 / secs)).collect();
            let shown = top(rows(each), LEAST_BYTES);
            Answer { device: said(t::TOP_DISK, rows_text(&shown, None, rate), t::NOTE_DISK.t().to_string()), part: Said::default() }
        }
        Part::Ram | Part::Swap | Part::Commit => {
            let figure = |p: &Listed| match part {
                Part::Ram => p.private,
                Part::Swap => p.commit.saturating_sub(p.private),
                _ => p.commit,
            };
            let each = now.procs.iter().filter(|p| p.pid != 0).map(|p| (p.pid, p.name.clone(), figure(p) as f64)).collect();
            let shown = top(rows(each), LEAST_BYTES);
            let (head, note, rest) = match part {
                Part::Ram => (t::TOP_RAM, t::NOTE_RAM.t().to_string(), None),
                Part::Swap => (t::TOP_SWAP, t::NOTE_SWAP.t().to_string(), None),
                _ => (t::TOP_COMMIT, String::new(), now.committed.map(|c| remainder(c as f64, &shown)).filter(|r| *r >= LEAST_BYTES)),
            };
            Answer { device: said(head, rows_text(&shown, rest.map(|r| (t::REST_COMMIT.t(), r)), bytes), note), part: Said::default() }
        }
    })
}

/// A logical processor's own box: its interrupts and deferred calls, and on a PC with both kinds of core, the programs by what they
/// had on its kind.
#[allow(clippy::too_many_arguments)]
fn processor_said(processor: (u16, u32), before: &Snap, now: &Snap, secs: f64, services: &HashMap<u32, Vec<String>>, cx: &Context, rate_per: Option<f64>, processors: f64) -> Said {
    let at = cx.cpus.iter().position(|c| *c == processor);
    let pair = at.and_then(|i| Some((before.processors.get(i).copied().flatten()?, now.processors.get(i).copied().flatten()?)));
    let mut lines = Vec::new();
    if let Some((b, n)) = pair {
        let time = |was: i64, is: i64| (is - was).max(0) as f64 / (secs * 1e7) * 100.0;
        let count = |was: u32, is: u32| f64::from(is.wrapping_sub(was)) / secs;
        let interrupts = format!("{}  {:>7.0}/s", percent(time(b.interrupt_time, n.interrupt_time)), count(b.interrupts, n.interrupts));
        let deferred = match (b.deferred, n.deferred) {
            (Some(was), Some(is)) => format!("{}  {:>7.0}/s", percent(time(b.deferred_time, n.deferred_time)), count(was, is)),
            _ => percent(time(b.deferred_time, n.deferred_time)),
        };
        lines.push(Row { label: t::INTERRUPTS.t().to_string(), value: 0.0, after: interrupts });
        lines.push(Row { label: t::DEFERRED.t().to_string(), value: 0.0, after: deferred });
    }
    let width = lines.iter().map(|r| r.label.chars().count()).max().unwrap_or(0);
    let mut rows = lines.iter().map(|r| format!("{:<width$}  {}", r.label, r.after)).collect::<Vec<_>>().join("\n");
    // On a PC with both kinds of core, the programs by their cycles on this one's kind (only where that count's been shown to hold).
    if let (Some(efficient), false, Some(r)) = (crate::cores::efficient(processor.0, processor.1), now.kinds.is_empty(), rate_per) {
        let had = |h: &crate::cores::Had| if efficient { h.efficient } else { h.performance };
        let each: Vec<(u32, String, f64)> = between(before, now)
            .filter_map(|(b, n)| {
                let (was, is) = (before.kinds.get(&b.pid)?, now.kinds.get(&n.pid)?);
                Some((n.pid, n.name.clone(), had(is).saturating_sub(had(was)) as f64 / (secs * r * processors) * 100.0))
            })
            .collect();
        let shown = top(grouped(each, &now.ours, services, |a, b| *a += b).into_iter().map(|(label, value)| Row { label, value, after: String::new() }).collect(), LEAST_PERCENT);
        let kind = if efficient { t::ON_E_CORES } else { t::ON_P_CORES };
        rows = format!("{rows}\n\n{}\n{}", kind.t(), rows_text(&shown, None, percent));
    }
    Said { head: t::TOP_PROCESSOR.t().to_string(), rows: rows.trim_start().to_string(), note: t::NOTE_PROCESSOR.t().to_string() }
}

// ---------------------------------------------------------------------------------------------
// Looking, for as long as someone does

/// Everything that's kept while someone looks, and nothing once nobody does.
#[derive(Default)]
pub struct Watch {
    pub schedule: Schedule,
    /// The last two looks, and the part they're of.
    before: Option<Snap>,
    now: Option<Snap>,
    part: Option<Part>,
    /// Which process hosts which services, and when that was asked.
    services: Option<(Instant, HashMap<u32, Vec<String>>)>,
}

impl Watch {
    /// Takes a look at `part`, and says what's to be said of it, if anything is yet. A part that's another than the last looks' starts
    /// again from nothing.
    pub fn look(&mut self, part: Part, cx: &Context) -> Option<Answer> {
        if self.part.as_ref() != Some(&part) && !self.same_device(&part) {
            (self.before, self.now) = (None, None);
        }
        let snap = Snap::take(&part, cx.cpus);
        self.before = self.now.take();
        self.now = Some(snap);
        self.part = Some(part);
        self.answer_again(cx)
    }

    /// What's to be said of the part under the pointer now, from the looks there have been (another bar of the same meter).
    pub fn answer_for(&mut self, part: Part, cx: &Context) -> Option<Answer> {
        if !self.same_device(&part) {
            return None;
        }
        // A thread's bar on a PC with both kinds needs what each process had on each, which only a look at a processor takes.
        if let (Part::Cpu { processor: Some(_) }, Some(Part::Cpu { processor: None })) = (&part, &self.part) {
            return None;
        }
        self.part = Some(part);
        self.answer_again(cx)
    }

    /// Whether `part` is of the same device as the looks there have been: a processor of the same CPU, an engine of the same GPU.
    fn same_device(&self, part: &Part) -> bool {
        match (&self.part, part) {
            (Some(Part::Cpu { .. }), Part::Cpu { .. }) => true,
            (Some(Part::Gpu { card: a, .. }), Part::Gpu { card: b, .. }) => a == b,
            (Some(a), b) => a == b,
            (None, _) => false,
        }
    }

    fn answer_again(&mut self, cx: &Context) -> Option<Answer> {
        let (part, now) = (self.part.as_ref()?, self.now.as_ref()?);
        let wants_services = now.procs.iter().any(|p| p.name.eq_ignore_ascii_case("svchost.exe"));
        let fresh = self.services.as_ref().is_some_and(|(at, _)| at.elapsed() < SERVICES_KEPT);
        if wants_services && !fresh {
            self.services = Some((Instant::now(), services()));
        }
        let none = HashMap::new();
        let services = self.services.as_ref().map_or(&none, |(_, s)| s);
        answer(part, self.before.as_ref(), now, services, cx)
    }

    /// Nobody's looking: all of it goes.
    pub fn stop(&mut self) {
        *self = Watch::default();
    }

    /// Whether anything's kept, for the test that nothing is once it's stopped.
    pub fn holds(&self) -> bool {
        self.schedule.target().is_some() || self.before.is_some() || self.now.is_some() || self.part.is_some() || self.services.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn listed(pid: u32, name: &str, started: u64, cycles: u64, moved: u64, private: u64, commit: u64) -> Listed {
        Listed::made_up(pid, name, started, cycles, moved, private, commit)
    }

    fn snap(at: Instant, procs: Vec<Listed>) -> Snap {
        Snap { at: Some(at), procs, ..Snap::default() }
    }

    #[test]
    fn programs_are_one_row_each() {
        let ours: HashSet<u32> = [10, 11].into();
        let services: HashMap<u32, Vec<String>> = [(20, vec!["DNS Client".to_string()]), (21, vec!["Themes".to_string(), "Power".to_string()]), (22, vec!["Audio".to_string(), "Audio Endpoints".to_string()])].into();
        let each = vec![
            (1, "chrome.exe".to_string(), 1.0),
            (2, "Chrome.exe".to_string(), 2.0),
            (3, "chrome.exe".to_string(), 3.0),
            (10, "pmsd.exe".to_string(), 4.0),
            (11, "pms-twatch.exe".to_string(), 5.0),
            (20, "svchost.exe".to_string(), 6.0),
            (21, "svchost.exe".to_string(), 7.0),
            (22, "svchost.exe".to_string(), 8.0),
            (30, "dwm.exe".to_string(), 9.0),
        ];
        let mut groups = grouped(each, &ours, &services, |a, b| *a += b);
        groups.sort_by(|a, b| a.0.cmp(&b.0));
        assert_eq!(
            groups,
            [
                ("PimpMyShell".to_string(), 9.0),
                ("chrome.exe ×3".to_string(), 6.0),
                ("dwm.exe".to_string(), 9.0),
                ("svchost.exe ×2".to_string(), 15.0),
                ("svchost: DNS Client".to_string(), 6.0)
            ],
            "PimpMyShell's as one with no count, svchost by its one service, the others by name and case"
        );
    }

    #[test]
    fn the_five_busiest_and_the_rest() {
        let row = |label: &str, value: f64| Row { label: label.into(), value, after: String::new() };
        let rows: Vec<Row> = (0..8).map(|i| row(&format!("p{i}"), f64::from(i))).chain([row("nothing", 0.0), row("nan", f64::NAN), row("b", 7.0)]).collect();
        let shown = top(rows, 0.05);
        assert_eq!(shown.iter().map(|r| r.label.as_str()).collect::<Vec<_>>(), ["b", "p7", "p6", "p5", "p4"], "level ones by name, nothing and NaN left out");
        assert_eq!(remainder(40.0, &shown), 40.0 - 29.0);
        // What's listed can come to more than the total it's taken from: the rest is then nothing, not less.
        assert_eq!(remainder(10.0, &shown), 0.0);
        assert_eq!(remainder(f64::NAN.max(0.0), &[]), 0.0);
        let text = rows_text(&shown[..2], Some(("the rest", 3.0)), percent);
        assert_eq!(text, ["b       ", "p7      ", "the rest"].iter().zip(["7.0", "7.0", "3.0"]).map(|(n, v)| format!("{n}    {v}%")).collect::<Vec<_>>().join("\n"), "lined up");
        assert_eq!(rows_text(&[], None, percent), t::NOBODY.t());
        // A long name is cut, with an ellipsis.
        assert_eq!(cut("a-program-with-a-very-long-name.exe").chars().count(), NAME_WIDTH);
        assert!(cut("a-program-with-a-very-long-name.exe").ends_with('…'));
    }

    #[test]
    fn figures_keep_their_width() {
        for v in [0.0, 0.04, 3.25, 99.99, 100.0, 250.0] {
            assert_eq!(percent(v).chars().count(), 6, "{v}");
        }
        assert_eq!(percent(f64::NAN).chars().count(), 6);
        assert_eq!(percent(3.5), "  3.5%");
        assert_eq!(rate(1536.0), crate::meters::tip_amount(1536.0, 1024.0, &["B/s", "KB/s", "MB/s", "GB/s"]));
        assert_eq!(rate(0.0).chars().count(), rate(5e6).chars().count());
    }

    #[test]
    fn the_network_rest_is_never_negative() {
        let t0 = Instant::now();
        let t1 = t0 + Duration::from_secs(1);
        let (a, b) = (listed(100, "firefox.exe", 7, 0, 0, 0, 0), listed(200, "steam.exe", 8, 0, 0, 0, 0));
        let mut before = snap(t0, vec![a.clone(), b.clone()]);
        let mut now = snap(t1, vec![a, b]);
        before.net = [(100, 1000), (200, 0)].into();
        now.net = [(100, 501_000), (200, 100_000)].into();
        let none = HashMap::new();
        let said = |network: Option<f64>| answer(&Part::Net, Some(&before), &now, &none, &Context { network, ..Context::default() }).unwrap().device;
        // The interfaces moved more than the two: the rest is the difference.
        let more = said(Some(1_000_000.0));
        assert!(more.rows.contains(t::REST_NET.t()) && more.rows.starts_with("firefox.exe"), "{}", more.rows);
        // Less than them (they're counted a moment apart): no rest at all, not a negative one.
        let less = said(Some(500_000.0));
        assert!(!less.rows.contains(t::REST_NET.t()), "{}", less.rows);
        assert_eq!(less.rows.lines().count(), 2);
        assert_eq!(less.note, t::NOTE_NET.t());
        // One look is no rate.
        assert!(answer(&Part::Net, None, &now, &none, &Context::default()).is_none());
    }

    #[test]
    fn a_process_that_started_again_is_another() {
        let t0 = Instant::now();
        let before = snap(t0, vec![listed(5, "a.exe", 1, 0, 1000, 0, 0), listed(6, "b.exe", 1, 0, 0, 0, 0)]);
        // Number 5 is given to another process meanwhile: what the first had isn't the second's.
        let now = snap(t0 + Duration::from_secs(2), vec![listed(5, "c.exe", 9, 0, 5000, 0, 0), listed(6, "b.exe", 1, 0, 4000, 0, 0)]);
        let said = answer(&Part::Disk, Some(&before), &now, &HashMap::new(), &Context::default()).unwrap().device;
        assert!(said.rows.starts_with("b.exe") && !said.rows.contains("c.exe") && !said.rows.contains("a.exe"), "{}", said.rows);
        assert!(said.rows.contains(&rate(2000.0)), "{}", said.rows);
        assert_eq!(said.head, t::TOP_DISK.t());
    }

    #[test]
    fn memory_needs_one_look_and_commit_has_a_rest() {
        let now = Snap { committed: Some(10_000_000_000), ..snap(Instant::now(), vec![listed(1, "big.exe", 1, 0, 0, 4_000_000_000, 5_000_000_000), listed(2, "small.exe", 1, 0, 0, 1_000_000, 900_000)]) };
        let none = HashMap::new();
        let ram = answer(&Part::Ram, None, &now, &none, &Context::default()).unwrap().device;
        assert!(ram.rows.starts_with("big.exe") && ram.rows.contains(&bytes(4e9)), "{}", ram.rows);
        // Commit not in RAM: a billion for the big one, and none for one whose working set is past its commit.
        let swap = answer(&Part::Swap, None, &now, &none, &Context::default()).unwrap().device;
        assert!(swap.rows.contains(&bytes(1e9)) && !swap.rows.contains("small.exe"), "{}", swap.rows);
        let commit = answer(&Part::Commit, None, &now, &none, &Context::default()).unwrap().device;
        assert!(commit.rows.contains(t::REST_COMMIT.t()) && commit.rows.contains(&bytes(10e9 - 5e9 - 9e5)), "{}", commit.rows);
    }

    #[test]
    fn a_gpu_by_its_programs_and_an_engine_by_its_own() {
        let card = "0x00000000_0x0000d1e4".to_string();
        let (three_d, decode, other) = ((card.clone(), 0, 0, "3D".to_string()), (card.clone(), 0, 2, "VideoDecode".to_string()), ("0x0_0x1".to_string(), 0, 0, "3D".to_string()));
        let engines: HashMap<(u32, EngineKey), f64> =
            [((1, three_d.clone()), 3.6), ((1, decode.clone()), 11.4), ((2, three_d.clone()), 0.6), ((3, three_d.clone()), 0.2), ((3, three_d.clone()), 0.2), ((4, other.clone()), 50.0)].into_iter().collect();
        let now = snap(Instant::now(), vec![listed(1, "pms-twatch.exe", 1, 0, 0, 0, 0), listed(2, "dwm.exe", 1, 0, 0, 0, 0), listed(3, "WindowsTerminal.exe", 1, 0, 0, 0, 0), listed(4, "game.exe", 1, 0, 0, 0, 0)]);
        let cx = Context { engines: Some(&engines), ..Context::default() };
        let said = answer(&Part::Gpu { card: Some(card.clone()), engine: Some(three_d.clone()) }, None, &now, &HashMap::new(), &cx).unwrap();
        // Each program's busiest engine on that card, named; another card's program isn't there.
        assert!(said.device.rows.starts_with("pms-twatch.exe") && said.device.rows.contains("Video Decode") && !said.device.rows.contains("game.exe"), "{}", said.device.rows);
        // That engine's own: they add up to it.
        assert!(said.part.rows.starts_with("pms-twatch.exe") && said.part.rows.contains(&percent(3.6)) && said.part.rows.contains("dwm.exe"), "{}", said.part.rows);
        assert_eq!(said.part.head, t::TOP_ENGINE.t());
        // No counters read by process yet: nothing to say.
        assert!(answer(&Part::Gpu { card: None, engine: None }, None, &now, &HashMap::new(), &Context::default()).is_none());
    }

    #[test]
    fn the_cpu_by_cycles_with_the_rest() {
        let Some(r) = crate::procs::cycles_a_second() else { return };
        let t0 = Instant::now();
        let n = crate::procs::processors() as f64;
        // In a second: an idle process with 70% of every processor, one with 20% of them, so the rest is 10%.
        let cycles = |share: f64| (share / 100.0 * r * n) as u64;
        let before = snap(t0, vec![listed(0, "", 1, 0, 0, 0, 0), listed(9, "busy.exe", 1, 0, 0, 0, 0)]);
        let now = snap(t0 + Duration::from_secs(1), vec![listed(0, "", 1, cycles(70.0), 0, 0, 0), listed(9, "busy.exe", 1, cycles(20.0), 0, 0, 0)]);
        let said = answer(&Part::Cpu { processor: None }, Some(&before), &now, &HashMap::new(), &Context::default()).unwrap();
        assert!(said.device.rows.starts_with("busy.exe") && said.device.rows.contains(&percent(20.0)), "{}", said.device.rows);
        assert!(said.device.rows.contains(t::REST_CPU.t()) && said.device.rows.contains(&percent(10.0)), "{}", said.device.rows);
        assert_eq!(said.part, Said::default(), "no thread's bar, no box of its own");
        // Under a thread's bar: its interrupts and deferred calls, and the line that says why that's all.
        let cpus = [(0u16, 0u32)];
        let (mut b, mut a) = (before.clone(), now.clone());
        b.processors = vec![Some(Processor { interrupts: 100, interrupt_time: 0, deferred: Some(10), deferred_time: 0 })];
        a.processors = vec![Some(Processor { interrupts: 3879, interrupt_time: 630_000, deferred: Some(1210), deferred_time: 550_000 })];
        let said = answer(&Part::Cpu { processor: Some((0, 0)) }, Some(&b), &a, &HashMap::new(), &Context { cpus: &cpus, ..Context::default() }).unwrap();
        assert!(said.part.rows.contains("3779/s") && said.part.rows.contains(&percent(6.3)) && said.part.rows.contains(&percent(5.5)), "{}", said.part.rows);
        assert_eq!((said.part.head.as_str(), said.part.note.as_str()), (t::TOP_PROCESSOR.t(), t::NOTE_PROCESSOR.t()));
    }

    #[test]
    fn what_the_tap_says_it_looks_at() {
        assert_eq!(parse_looking("looking 7 2 3 -"), Some((7, Some(Target { seq: 7, meter: 2, bar: Some(3), device: None }))));
        assert_eq!(parse_looking("looking 8 4 - 1"), Some((8, Some(Target { seq: 8, meter: 4, bar: None, device: Some(1) }))));
        assert_eq!(parse_looking("looking 9 -"), Some((9, None)));
        for bad in ["", "looking", "looking x 1 - -", "looking 1 2 3", "looking 1 2 3 4 5", "error: no", "looking 1 - extra", "looking 1 a - -"] {
            assert_eq!(parse_looking(bad), None, "{bad}");
        }
    }

    #[test]
    fn what_goes_back_to_the_tap() {
        let answer = Answer { device: Said { head: "Using RAM most".into(), rows: "a.exe  1 MB\nb.exe  2 MB".into(), note: "a \"note\"".into() }, part: Said::default() };
        let line = line(12, &answer);
        let words = pms_tap::ipc::tokenize(&line);
        assert_eq!(words, ["meters", "tops", "12", "Using RAM most", "a.exe  1 MB\nb.exe  2 MB", "a \"note\"", "", "", ""]);
    }

    #[test]
    fn looks_once_at_once_then_half_a_second_then_with_the_pushes() {
        let t0 = Instant::now();
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        let target = |seq, meter, bar| Some(Target { seq, meter, bar, device: None });
        let mut s = Schedule::default();
        assert!(!s.due(t0, true) && s.deadline().is_none(), "nobody's looking: nothing's due, nothing to wait for");
        assert_eq!(s.told(None, t0), Act::Nothing);
        // The pointer's rested: a look at once.
        assert_eq!(s.told(target(1, 0, Some(3)), t0), Act::Start);
        assert!(s.due(t0, false));
        s.looked(t0, false);
        // The next by itself half a second on, or with the meter's push from a fifth of a second, as nothing's been said yet.
        assert!(!s.due(at(100), true) && !s.due(at(499), false) && s.due(at(200), true) && s.due(at(500), false));
        s.looked(at(500), true);
        // Then with the meter's pushes, about once a second; and by itself if they don't come.
        assert!(!s.due(at(1000), true) && s.due(at(1400), true) && !s.due(at(1999), false) && s.due(at(2000), false));
        s.looked(at(1400), true);
        // Another bar of the same meter: answered at once, and the looks go on as they were.
        assert_eq!(s.told(target(2, 0, Some(5)), at(1500)), Act::Answer);
        assert_eq!(s.target().unwrap().bar, Some(5));
        assert!(!s.due(at(1600), true));
        // Another meter: from the start.
        assert_eq!(s.told(target(3, 1, None), at(1700)), Act::Start);
        assert!(s.due(at(1700), false));
        // And the tooltip closes: nothing more.
        assert_eq!(s.told(None, at(1800)), Act::Stop);
        assert!(!s.due(at(5000), true) && s.deadline().is_none());
        // The setting switched off mid-look: the same.
        s.told(target(4, 0, None), at(6000));
        s.stop();
        assert!(!s.due(at(9000), true) && s.target().is_none());
    }

    #[test]
    fn nothing_is_kept_once_nobody_looks() {
        let mut w = Watch::default();
        w.schedule.told(Some(Target { seq: 1, meter: 0, bar: None, device: None }), Instant::now());
        let _ = w.look(Part::Ram, &Context::default());
        assert!(w.holds());
        w.stop();
        assert!(!w.holds());
    }

    #[test]
    fn a_built_in_meter_is_known_by_its_style_or_its_name() {
        let spec = |toml: &str| -> MeterSpec { toml::from_str(toml).unwrap() };
        let none = BTreeMap::new();
        assert_eq!(Kind::of(&spec("label = \"CPU\"\nstyle = \"cores\""), &none), Some(Kind::Cpu));
        assert_eq!(Kind::of(&spec("label = \"anything\"\nstyle = \"engines\""), &none), Some(Kind::Gpu));
        assert_eq!(Kind::of(&spec("label = \"RAM\"\nstyle = \"pie\"\nexpr = \"1\""), &none), Some(Kind::Ram));
        assert_eq!(Kind::of(&spec("label = \"my pie\"\nstyle = \"pie\"\nexpr = \"1\""), &none), None, "the user's own");
        assert_eq!(Kind::of(&spec("label = \"TV\"\nstyle = \"screen\""), &none), None);
        assert_eq!(Kind::of(&spec("label = \"Twatch TV\"\nstyle = \"screen\"\nset = \"twatch\""), &none), None);
        let counters: BTreeMap<String, CounterSpec> = [("vram_gpu0".to_string(), CounterSpec::Path(r"\GPU Adapter Memory(luid_0x00000000_0x0000D1E4_phys_*)\Dedicated Usage".into()))].into();
        assert_eq!(Kind::of(&spec("label = \"VRAM · NVIDIA\"\nstyle = \"pie\"\nexpr = \"vram_gpu0\""), &counters), Some(Kind::Vram(Some("0x00000000_0x0000d1e4".into()))));
        assert_eq!(process_card("pid_1234_luid_0x00000000_0x0000D1E4_phys_0"), Some((1234, "0x00000000_0x0000d1e4".into())));
        assert_eq!(process_card("luid_0x0_0x1_phys_0"), None);
    }

    #[test]
    fn this_pc_can_be_looked_at() {
        let topology = crate::meters::topology().unwrap();
        let cpu = Snap::take(&Part::Cpu { processor: topology.cpus.first().copied() }, &topology.cpus);
        assert!(cpu.procs.len() > 10 && cpu.processors.iter().all(Option::is_some) && cpu.processors.len() == topology.cpus.len(), "{:?}", cpu.processors);
        let net = Snap::take(&Part::Net, &[]);
        assert!(net.net.contains_key(&std::process::id()), "our own count, at least");
        assert!(committed().is_some_and(|c| c > 0));
        // The services: some process hosts one.
        assert!(!services().is_empty());
    }
}
