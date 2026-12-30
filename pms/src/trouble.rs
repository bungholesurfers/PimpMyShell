//! Something's the matter with the PC that somebody ought to see to, and Captain Midnight breaks into the TVs about it (tv.rs): a disk
//! that's all but full, memory running out, a battery that's nearly flat, a program that's stopped answering.
//!
//! The daemon looks, every `EVERY` seconds, and only while there's a TV for him (`Watch`): Windows says all of it at once, and nothing's
//! asked of a disk but how much room it has, once a minute. Each trouble brings him once, and again only when it's been over in between; never two
//! within `APART`; and never to an empty room: it waits until somebody's at the PC. The logs say which kind it was and nothing else, as a
//! program's name is nobody's business.

use std::sync::Mutex;
use std::time::Instant;

use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, LPARAM, WAIT_OBJECT_0};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows::Win32::Storage::FileSystem::{GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::{CreateEventW, EVENT_MODIFY_STATE, OpenEventW, SetEvent, WaitForSingleObject};
use windows::Win32::UI::WindowsAndMessaging::{EnumWindows, GetClassNameW, GetWindowThreadProcessId, IsHungAppWindow, IsWindowVisible};
use windows::core::{BOOL, HSTRING, Owned, PCWSTR, w};

use crate::lang::midnight as t;

/// How often to look, in seconds.
const EVERY: i64 = 5;
/// How often the disks are asked how much room they have: one that's busy or asleep can take its time over it, and none fills up in a minute.
const DISKS_EVERY: i64 = 60;
/// With more than this between two looks, nobody looked for a while: the PC slept, or PimpMyShell was paused, or the clock was set.
const MISSED: i64 = 20;
/// The least there is between two of his visits, in seconds.
const APART: i64 = 120;
/// How long he's on, in milliseconds: the picture tears, the bars, his message, and it tears again.
pub const TEARS: i64 = 300;
pub const BARS: i64 = 1300;
pub const ON_FOR: i64 = 14_000;

/// A disk's nearly full when it has less than this many percent free, or than this many bytes, and full of it is one that matters: not
/// a recovery partition; nor does a share of a big disk that's still plenty of room.
const DISK_PERCENT: u64 = 3;
const DISK_BYTES: u64 = 2 << 30;
const DISK_PLENTY: u64 = 25 << 30;
const DISK_SMALLEST: u64 = 16 << 30;
/// Memory, in percent of what there is, in use or promised: running out, for how long, and fine again.
const MEMORY_SHORT: u8 = 95;
const MEMORY_FINE: u8 = 85;
const MEMORY_FOR: i64 = 30;
/// The battery, in percent, while it's running down; and charged enough to have another go.
const BATTERY_LOW: u8 = 5;
const BATTERY_FINE: u8 = 15;
/// How long a program's windows go unanswered before it's stuck, in seconds: a big file opening takes some.
const FROZEN_FOR: i64 = 45;
/// As much of a program's name as fits on a set.
const NAME: usize = 16;

/// What's the matter.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Trouble {
    /// A disk, and how many percent of it are free.
    Disk { letter: char, free: u8 },
    /// How many percent of the memory's taken.
    Memory { full: u8 },
    /// How many percent of the battery are left.
    Battery { left: u8 },
    /// A program that doesn't answer: its name in capitals, filled up with noughts; none if it can't be said in his letters.
    Frozen { name: [u8; NAME] },
}

impl Trouble {
    /// For the logs, and for the samples: which kind it is.
    pub fn kind(self) -> &'static str {
        match self {
            Trouble::Disk { .. } => "a disk that's nearly full",
            Trouble::Memory { .. } => "memory running out",
            Trouble::Battery { .. } => "a battery that's nearly flat",
            Trouble::Frozen { .. } => "a program that doesn't answer",
        }
    }

    /// As the daemon tells it to the studio (`heard` reads it).
    pub fn said(self) -> String {
        match self {
            Trouble::Disk { letter, free } => format!("disk {letter} {free}"),
            Trouble::Memory { full } => format!("memory {full}"),
            Trouble::Battery { left } => format!("battery {left}"),
            Trouble::Frozen { name } => format!("frozen {}", named(&name)),
        }
    }

    pub fn heard(said: &str) -> Option<Trouble> {
        let (kind, rest) = said.split_once(' ')?;
        match kind {
            "disk" => {
                let (letter, free) = rest.split_once(' ')?;
                Some(Trouble::Disk { letter: letter.chars().next().filter(char::is_ascii_uppercase)?, free: free.parse().ok()? })
            }
            "memory" => Some(Trouble::Memory { full: rest.parse().ok()? }),
            "battery" => Some(Trouble::Battery { left: rest.parse().ok()? }),
            "frozen" => Some(Trouble::Frozen { name: name(rest) }),
            _ => None,
        }
    }

    /// What he has to say about it, a line each: in as many as a set has rows for (`on_set`), or in the five he had the first time.
    pub fn message(self, on_set: bool) -> Vec<String> {
        self.message_as(on_set, t::Id::t)
    }

    /// The same, each text as `text` has it.
    pub(crate) fn message_as(self, on_set: bool, text: impl Fn(t::Id) -> &'static str) -> Vec<String> {
        let (set, feed, name, with) = match self {
            Trouble::Disk { letter, free } => (t::DISK_SET, t::DISK, "{drive}", (format!("{letter}:"), free)),
            Trouble::Memory { full } => (t::MEMORY_SET, t::MEMORY, "", (String::new(), full)),
            Trouble::Battery { left } => (t::BATTERY_SET, t::BATTERY, "", (String::new(), left)),
            Trouble::Frozen { name } => (t::FROZEN_SET, t::FROZEN, "{name}", (if named(&name).is_empty() { text(t::FROZEN_NAMELESS).to_string() } else { named(&name).to_string() }, 0)),
        };
        text(if on_set { set } else { feed }).lines().map(|l| if name.is_empty() { l.to_string() } else { l.replace(name, &with.0) }.replace("{n}", &with.1.to_string())).collect()
    }

    /// One of each, for the settings' button and for looking at.
    pub fn samples() -> [Trouble; 4] {
        [Trouble::Disk { letter: 'C', free: 2 }, Trouble::Memory { full: 97 }, Trouble::Battery { left: 5 }, Trouble::Frozen { name: name("excel") }]
    }
}

/// A program's name in his letters, cut to fit: none if it has any he hasn't got.
fn name(program: &str) -> [u8; NAME] {
    let mut out = [0; NAME];
    let said = program.trim().to_ascii_uppercase();
    if said.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b' ' | b'-' | b'.')) {
        out.iter_mut().zip(said.bytes()).for_each(|(o, b)| *o = b);
    }
    out
}

fn named(name: &[u8; NAME]) -> &str {
    std::str::from_utf8(name).unwrap_or_default().trim_end_matches(['\0', ' '])
}

/// His visit: which it is, counting from the start of this process, what about, and since when.
static NOW: Mutex<(u64, Option<(Trouble, Instant)>)> = Mutex::new((0, None));

/// He breaks in about `trouble`, now.
pub fn begin(trouble: Trouble) {
    if let Ok(mut n) = NOW.lock() {
        *n = (n.0 + 1, Some((trouble, Instant::now())));
    }
}

/// The visit that's on, if one is: which, what about, and how long it's been, in milliseconds.
pub fn now() -> Option<(u64, Trouble, i64)> {
    let n = NOW.lock().ok()?;
    let (trouble, since) = n.1?;
    let on = since.elapsed().as_millis() as i64;
    (on < ON_FOR).then_some((n.0, trouble, on))
}

/// A disk of the PC's own: letter, bytes free, and bytes in all.
type Disk = (char, u64, u64);

/// How much room there is on each.
fn rooms() -> Vec<Disk> {
    // A drive that's fixed: asking a card reader or a share how much room it has can take a while, or wake it up.
    const FIXED: u32 = 3;
    let there = unsafe { GetLogicalDrives() };
    let mut disks = Vec::new();
    for letter in ('A'..='Z').enumerate().filter(|(i, _)| there & 1 << i != 0).map(|(_, l)| l) {
        let root = HSTRING::from(format!("{letter}:\\"));
        let (mut free, mut total) = (0, 0);
        if unsafe { GetDriveTypeW(&root) } == FIXED && unsafe { GetDiskFreeSpaceExW(&root, Some(&mut free), Some(&mut total), None) }.is_ok() {
            disks.push((letter, free, total));
        }
    }
    disks
}

/// How the PC is, as far as he cares.
#[derive(Clone, Default, Debug)]
struct Seen {
    disks: Vec<Disk>,
    memory: u8,
    /// The battery's percent, while it's running down.
    battery: Option<u8>,
    /// Every program with a window that doesn't answer.
    frozen: Vec<u32>,
}

impl Seen {
    /// With the disks as they were at the last look at them (`rooms`).
    fn look(disks: Vec<Disk>) -> Seen {
        let mut seen = Seen { disks, memory: memory(), battery: battery(), frozen: Vec::new() };
        unsafe extern "system" fn each(window: HWND, list: LPARAM) -> BOOL {
            let list = unsafe { &mut *(list.0 as *mut Vec<u32>) };
            if unsafe { IsWindowVisible(window) }.as_bool() && unsafe { IsHungAppWindow(window) }.as_bool() && its_own(window) {
                let mut pid = 0;
                unsafe { GetWindowThreadProcessId(window, Some(&mut pid)) };
                if pid != 0 && !list.contains(&pid) {
                    list.push(pid);
                }
            }
            true.into()
        }
        let _ = unsafe { EnumWindows(Some(each), LPARAM(&raw mut seen.frozen as isize)) };
        seen
    }
}

/// Whether a window that doesn't answer is its program's own, there to be seen: not the picture of one Windows puts up in its place (a
/// `Ghost`, which is another program's), nor an app's that's asleep.
fn its_own(window: HWND) -> bool {
    let mut class = [0u16; 16];
    let n = unsafe { GetClassNameW(window, &mut class) } as usize;
    let mut cloaked = 0u32;
    let _ = unsafe { DwmGetWindowAttribute(window, DWMWA_CLOAKED, (&raw mut cloaked).cast(), size_of::<u32>() as u32) };
    cloaked == 0 && String::from_utf16_lossy(&class[..n.min(class.len())]) != "Ghost"
}

/// How much of the memory's taken, in percent: in use or promised, whichever's more.
fn memory() -> u8 {
    let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    if unsafe { GlobalMemoryStatusEx(&mut m) }.is_err() {
        return 0;
    }
    let promised = (m.ullTotalPageFile.saturating_sub(m.ullAvailPageFile) * 100).checked_div(m.ullTotalPageFile).unwrap_or(0);
    (promised as u32).max(m.dwMemoryLoad).min(100) as u8
}

fn battery() -> Option<u8> {
    let mut s = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut s) }.ok()?;
    // Unplugged, with a battery there, whose charge is known.
    (s.ACLineStatus == 0 && s.BatteryFlag & 128 == 0 && s.BatteryLifePercent <= 100).then_some(s.BatteryLifePercent)
}

/// Whether a disk's nearly full; `slack` times as much as that, to tell whether it's over.
fn full(free: u64, total: u64, slack: u64) -> bool {
    total >= DISK_SMALLEST && free < DISK_PLENTY * slack && (free * 100 < total * DISK_PERCENT * slack || free < DISK_BYTES * slack)
}

/// What he's been about already, and what he's waiting to see.
#[derive(Default)]
struct Told {
    disks: Vec<char>,
    memory: bool,
    short_since: Option<i64>,
    battery: bool,
    /// Programs that don't answer, since when, and whether he's been about each.
    frozen: Vec<(u32, i64, bool)>,
    last: Option<i64>,
}

impl Told {
    /// The look before this one was at `looked`. If that's a while ago, what has to go on for some time starts over: nobody knows how it was
    /// meanwhile.
    fn catch_up(&mut self, looked: Option<i64>, now: i64) {
        if looked.is_some_and(|at| !(0..=MISSED).contains(&(now - at))) {
            self.short_since = None;
            self.frozen.iter_mut().for_each(|(_, since, _)| *since = now);
        }
    }

    /// What he's to break in about at `now`, if anything: with nobody `here`, it waits. A program's called what `called` says it is.
    fn consider(&mut self, seen: &Seen, here: bool, now: i64, called: impl Fn(u32) -> Option<String>) -> Option<Trouble> {
        // What's over is forgotten, for it to bring him again.
        self.disks.retain(|l| seen.disks.iter().any(|(letter, free, total)| letter == l && full(*free, *total, 2)));
        if seen.memory < MEMORY_FINE {
            self.memory = false;
        }
        self.short_since = (seen.memory >= MEMORY_SHORT).then(|| self.short_since.unwrap_or(now));
        self.battery &= seen.battery.is_some_and(|b| b < BATTERY_FINE);
        self.frozen.retain(|(pid, ..)| seen.frozen.contains(pid));
        for pid in &seen.frozen {
            if !self.frozen.iter().any(|(p, ..)| p == pid) {
                self.frozen.push((*pid, now, false));
            }
        }
        // A last time that's still to come is from before the clock was set back.
        if !here || self.last.is_some_and(|at| (0..APART).contains(&(now - at))) {
            return None;
        }
        let found = self.next(seen, now, called)?;
        self.last = Some(now);
        Some(found)
    }

    /// The most pressing he hasn't been about: the battery first, as it won't wait.
    fn next(&mut self, seen: &Seen, now: i64, called: impl Fn(u32) -> Option<String>) -> Option<Trouble> {
        if let Some(left) = seen.battery.filter(|b| *b <= BATTERY_LOW && !self.battery) {
            self.battery = true;
            return Some(Trouble::Battery { left });
        }
        if !self.memory && self.short_since.is_some_and(|since| now - since >= MEMORY_FOR) {
            self.memory = true;
            return Some(Trouble::Memory { full: seen.memory });
        }
        if let Some((pid, _, told)) = self.frozen.iter_mut().find(|(_, since, told)| !told && now - since >= FROZEN_FOR) {
            *told = true;
            // One of ours is ours to see to, and one that's gone is nobody's.
            if let Some(program) = called(*pid) {
                return Some(Trouble::Frozen { name: name(&program) });
            }
        }
        let (letter, free, total) = *seen.disks.iter().find(|(letter, free, total)| full(*free, *total, 1) && !self.disks.contains(letter))?;
        self.disks.push(letter);
        Some(Trouble::Disk { letter, free: (free * 100 / total.max(1)) as u8 })
    }
}

/// What process `pid` is called, without its `.exe`: none for one of PimpMyShell's, or if it can't be told.
fn called(pid: u32) -> Option<String> {
    let path = crate::procs::program(pid)?;
    let name = path.file_stem()?.to_string_lossy().into_owned();
    let lower = name.to_ascii_lowercase();
    (!lower.starts_with("pms") && lower != "explorer").then_some(name)
}

/// The event that has a running daemon bring him about something made up (`ask_daemon`).
const ASK_EVENT: PCWSTR = w!(r"Local\PimpMyShellCaptainMidnight");

/// Has a running daemon bring him with nothing wrong, to be seen (the settings' TV page, `pms midnight`): about something else each time.
pub fn ask_daemon() -> Result<(), String> {
    let ev = unsafe { OpenEventW(EVENT_MODIFY_STATE, false, ASK_EVENT) }
        .map_err(|_| if crate::daemon::running() { "the daemon that's running has no Captain Midnight, or he's switched off, or there's no TV for him to break into".to_string() } else { "no daemon running".to_string() })?;
    let r = unsafe { SetEvent(ev) }.map_err(|e| e.to_string());
    unsafe { CloseHandle(ev) }.ok();
    r
}

/// The daemon's looking.
#[derive(Default)]
pub struct Watch {
    told: Told,
    looked: Option<i64>,
    /// How much room the disks had, and when they were asked.
    disks: Vec<Disk>,
    disks_at: i64,
    /// What he's asked for by, while there's somebody to look out for; and how many times he's been.
    ask: Option<Owned<HANDLE>>,
    asked: usize,
}

impl Watch {
    /// Looks, if it's time to: what he's to break in about, if there's something, and whether that's made up, as he was asked for.
    /// `here`: somebody's there to see him.
    pub fn look(&mut self, here: bool) -> Option<(Trouble, bool)> {
        let now = crate::iss::unix();
        if self.ask.is_none() {
            self.ask = unsafe { CreateEventW(None, false, false, ASK_EVENT) }.ok().map(|e| unsafe { Owned::new(e) });
        }
        if self.ask.as_ref().is_some_and(|e| unsafe { WaitForSingleObject(**e, 0) } == WAIT_OBJECT_0) {
            let samples = Trouble::samples();
            self.asked += 1;
            return Some((samples[(self.asked - 1) % samples.len()], true));
        }
        if self.looked.is_some_and(|at| (0..EVERY).contains(&(now - at))) {
            return None;
        }
        self.told.catch_up(self.looked.replace(now), now);
        if !(0..DISKS_EVERY).contains(&(now - self.disks_at)) {
            (self.disks, self.disks_at) = (rooms(), now);
        }
        self.told.consider(&Seen::look(self.disks.clone()), here, now, called).map(|t| (t, false))
    }

    /// Nobody's to be told, for now: he can't be asked for, and a visit that's on is over. What he's been about stays, as it's no news to
    /// anybody afterwards.
    pub fn rest(&mut self) {
        if self.ask.take().is_some()
            && let Ok(mut n) = NOW.lock()
        {
            n.1 = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GB: u64 = 1 << 30;

    fn asks(told: &mut Told, seen: &Seen, now: i64) -> Option<Trouble> {
        told.consider(seen, true, now, |pid| (pid != 7).then(|| format!("Prog{pid}")))
    }

    #[test]
    fn a_disk_brings_him_once_and_again_only_when_its_been_seen_to() {
        let disk = |free: u64| Seen { disks: vec![('C', 200 * GB, 1000 * GB), ('D', free, 500 * GB)], ..Seen::default() };
        let mut told = Told::default();
        assert_eq!(asks(&mut told, &disk(100 * GB), 0), None);
        assert_eq!(asks(&mut told, &disk(10 * GB), 1000), Some(Trouble::Disk { letter: 'D', free: 2 }));
        // Down further, or up a little: he's been.
        assert!([GB, 12 * GB, 20 * GB].into_iter().zip(2000..).all(|(free, i)| asks(&mut told, &disk(free), i * 1000).is_none()));
        // Cleared out, and full again.
        assert_eq!(asks(&mut told, &disk(60 * GB), 9_000_000), None);
        assert_eq!(asks(&mut told, &disk(0), 9_001_000), Some(Trouble::Disk { letter: 'D', free: 0 }));
        // Three percent of a big one is plenty, and a recovery partition's always full.
        assert!(!full(200 * GB, 16_000 * GB, 1) && !full(0, GB, 1) && full(GB, 32 * GB, 1));
    }

    #[test]
    fn memory_has_to_stay_short_for_a_while() {
        let at = |memory| Seen { memory, ..Seen::default() };
        let mut told = Told::default();
        assert!((0..MEMORY_FOR).all(|s| asks(&mut told, &at(97), 100 + s).is_none()));
        // A moment's relief, and it starts over.
        assert_eq!(asks(&mut told, &at(94), 130), None);
        assert_eq!((asks(&mut told, &at(97), 131), asks(&mut told, &at(98), 131 + MEMORY_FOR)), (None, Some(Trouble::Memory { full: 98 })));
        // Down to where it isn't short but isn't fine: he doesn't come again for that.
        assert!([90, 97, 97, 97].into_iter().zip(1..).all(|(m, i)| asks(&mut told, &at(m), 1000 * i).is_none()));
        asks(&mut told, &at(60), 9000);
        asks(&mut told, &at(97), 9001);
        assert_eq!(asks(&mut told, &at(97), 9100), Some(Trouble::Memory { full: 97 }));
    }

    #[test]
    fn he_comes_one_trouble_at_a_time_the_battery_first_and_never_to_an_empty_room() {
        let seen = Seen { disks: vec![('C', GB, 100 * GB)], memory: 99, battery: Some(4), frozen: vec![5] };
        let mut told = Told::default();
        for now in 0..60 {
            assert_eq!(told.consider(&seen, false, now, |_| None), None, "nobody's there");
        }
        let came: Vec<(i64, Trouble)> = (60..1000).filter_map(|now| asks(&mut told, &seen, now).map(|t| (now, t))).collect();
        assert_eq!(came, [
            (60, Trouble::Battery { left: 4 }),
            (60 + APART, Trouble::Memory { full: 99 }),
            (60 + 2 * APART, Trouble::Frozen { name: name("PROG5") }),
            (60 + 3 * APART, Trouble::Disk { letter: 'C', free: 1 }),
        ]);
        // Plugged in, and run down again.
        assert_eq!(asks(&mut told, &Seen { battery: None, ..seen.clone() }, 2000), None);
        assert_eq!(asks(&mut told, &seen, 3000), Some(Trouble::Battery { left: 4 }));
    }

    #[test]
    fn a_program_has_to_be_stuck_for_a_while_and_isnt_one_of_ours() {
        let frozen = |pids: &[u32]| Seen { frozen: pids.to_vec(), ..Seen::default() };
        let mut told = Told::default();
        assert_eq!(asks(&mut told, &frozen(&[5]), 0), None);
        // It answered in between.
        assert_eq!((asks(&mut told, &frozen(&[]), 40), asks(&mut told, &frozen(&[5]), 41)), (None, None));
        assert_eq!(asks(&mut told, &frozen(&[5]), FROZEN_FOR + 10), None);
        assert_eq!(asks(&mut told, &frozen(&[5]), 41 + FROZEN_FOR), Some(Trouble::Frozen { name: name("PROG5") }));
        // One whose name isn't told (it's ours, or it's gone) is passed over, and doesn't hold up the rest.
        let mut told = Told::default();
        asks(&mut told, &frozen(&[7, 8]), 0);
        assert_eq!(asks(&mut told, &frozen(&[7, 8]), 100), None);
        assert_eq!(asks(&mut told, &frozen(&[7, 8]), 105), Some(Trouble::Frozen { name: name("PROG8") }));
    }

    #[test]
    fn time_nobody_looked_isnt_time_it_went_on_for() {
        let seen = Seen { memory: 97, frozen: vec![5], ..Seen::default() };
        // Seen once, and asleep for the night: both have to go on for a while from there.
        let mut told = Told::default();
        assert_eq!(asks(&mut told, &seen, 1000), None);
        let woke = 1000 + 8 * 3600;
        told.catch_up(Some(1000), woke);
        assert_eq!((asks(&mut told, &seen, woke), asks(&mut told, &seen, woke + MEMORY_FOR - 1)), (None, None));
        assert_eq!(asks(&mut told, &seen, woke + MEMORY_FOR), Some(Trouble::Memory { full: 97 }));
        // From one look to the next, it goes on; and with the clock set back, it starts over too.
        let mut told = Told::default();
        asks(&mut told, &seen, 1000);
        told.catch_up(None, 1000 + EVERY);
        told.catch_up(Some(1000), 1000 + EVERY);
        assert_eq!((told.short_since, told.frozen[0].1), (Some(1000), 1000));
        told.catch_up(Some(1000), 400);
        assert_eq!((told.short_since, told.frozen[0].1), (None, 400));
    }

    #[test]
    fn he_doesnt_come_twice_for_a_pause_nor_stay_away_for_a_clock_set_back() {
        let disk = Seen { disks: vec![('C', GB, 100 * GB)], ..Seen::default() };
        let mut watch = Watch { looked: Some(10_000), ..Watch::default() };
        assert!(asks(&mut watch.told, &disk, 10_000).is_some());
        watch.rest();
        assert_eq!(asks(&mut watch.told, &disk, 20_000), None, "it's the same disk he was about before the pause");
        // He was there an hour from now, going by a clock that's been set back since.
        let flat = Seen { battery: Some(3), ..disk };
        assert_eq!(asks(&mut watch.told, &flat, 6400), Some(Trouble::Battery { left: 3 }));
        assert_eq!(watch.told.last, Some(6400));
    }

    #[test]
    fn a_trouble_comes_out_of_the_pipe_as_it_went_in() {
        for trouble in Trouble::samples().into_iter().chain([Trouble::Frozen { name: name("") }, Trouble::Frozen { name: name("a name that's too long by far") }]) {
            assert_eq!(Trouble::heard(&trouble.said()), Some(trouble), "{}", trouble.said());
        }
        assert!(["", "disk", "disk ? 4", "disk C", "memory lots", "fire 4"].iter().all(|s| Trouble::heard(s).is_none()));
        assert_eq!(named(&name("Visual Studio Code")), "VISUAL STUDIO CO");
        assert_eq!(named(&name("Größenwahn")), "", "not in his letters");
    }

    /// How this PC is, and how long it takes to see. `cargo test --release -p pms this_pc_now -- --ignored --nocapture`.
    #[test]
    #[ignore = "looks at this PC"]
    fn this_pc_now() {
        let began = Instant::now();
        let seen = Seen::look(rooms());
        let took = began.elapsed();
        println!("{} disks, {} of them nearly full; memory {}%; battery {:?}; {} programs not answering ({} us)", seen.disks.len(), seen.disks.iter().filter(|(_, f, t)| full(*f, *t, 1)).count(), seen.memory, seen.battery, seen.frozen.len(), took.as_micros());
        for pid in seen.frozen {
            println!("not answering: {:?}", called(pid));
        }
    }
}
