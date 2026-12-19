//! Twaterama, from the sets' side. Asked for (a set's remote, a double click on a set, the hotkey, `pms twaterama`), it's started:
//! pms-twaterama.exe, a window over every display that flies the sets that are playing out of the taskbar and shows them big:
//! the TwaTVs, and after them the TV's sets (tv.rs's), which are read as the taskbar reads them, from their screens. A TV set's
//! bigger picture is its channel's feed, the Media Pimper's (720 by 480, 4:3), asked for of it while Twaterama's open, with the
//! set's own picture beside it.
//! It's told where each set is on the screen (the TAP's `places`), and handed the surfaces each set's player presents to: the
//! one the set shows on the taskbar, at once, and a bigger one, which each player's asked for as Twaterama's quality has it
//! and hands over a moment later. Nothing of a stream's goes through it, or through here: the surfaces are shown as they are.
//!
//! While it's up, the streams go up to its quality (`[twatch] twaterama_quality`), and only the TV it has the focus on has its
//! sound on; each set's sound goes back to what it was when it's left.
//!
//! What it's told, a line each on its stdin (handles are its own, handed to it):
//!
//!   tv <id> <left> <top> <width> <height> <name>     a TV, its set's place on the screen in pixels, and who it's showing; 0 by 0
//!                                                      for one with no set on the taskbar (a favorite it plays itself), which
//!                                                      comes out of the void, and goes back into it
//!   title <id> <text>                                  what they're playing
//!   low <id> <handle> [<left> <top> <width> <height> <across> <down> | <across> <down>]   its picture as the set shows it (0: none any
//!                                                      more), and the part of the surface that's its, where every set's picture is on
//!                                                      one, or its shape
//!   high <id> <handle> [<across> <down>]               its bigger picture (0: none any more), and its shape if it isn't 16:9
//!   text <key> <text>                                  what it says in the user's language: `hint`, the note that Tab switches views,
//!                                                      each view's name, by its key (`row`, `grid`, `mosaic`, `float`), `logo`, the
//!                                                      name it shows as it opens, and its bar's `favorites` switch and `leave` key
//!   favorites <0|1>                                    whether its switch for every live favorite is on: before `open`, and after
//!   open <id> <view>                                   everything's said: open, on that TV, as `row`, `grid`, `mosaic` or `float`;
//!                                                      with the favorites switch on, there may be no TV yet: they come after
//!   gone <id>                                          that TV's gone (its set's off, or it's stopped playing)
//!   close                                              leave, as Esc does
//!
//! A `tv` after `open` is one that's come on since, which joins them.
//!
//! What it says, a line each, none of them long (`LONGEST`): `focus <id>` when another TV has the focus, `view <view>` when it's
//! seen another way, `sizes <left> <top> <width> <height> <id>:<pixels>...` when the TVs have come to rest (the display they're on,
//! and how tall each is seen), `favorites <0|1>` when its switch for every live favorite is flipped, `closing` as it starts to
//! leave, and `note <text>` for the log. It ends once it's left.
//!
//! With that switch on, the sets' thread gives it sets of its own (mod.rs's `own_sets`), as many as there are live favorites no
//! set on the taskbar is showing, up to `MOST` TwaTVs in all; they play through the same player, and come and go with it.
//!
//! The handles it's handed are only ever DirectComposition surfaces', from the sets' players, the studio or the daemon itself.

use std::collections::HashMap;
use std::fs::File;
use std::io::{BufRead, Read, Write};
use std::os::windows::io::RawHandle;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use windows::core::{HSTRING, w};

use super::player::{Player, Quality, at_least};
use super::{Feed, Set};

/// Asked for from outside the sets' thread (the hotkey, `pms twaterama`): open it, or if it's open, leave it.
static ASKED: AtomicBool = AtomicBool::new(false);

/// Twaterama, opened or left, by the hotkey or `pms twaterama`: the sets' thread does it, next time it looks.
pub fn toggle() {
    ASKED.store(true, Ordering::Relaxed);
}

pub(super) fn asked() -> bool {
    ASKED.swap(false, Ordering::Relaxed)
}

/// The event `pms twaterama` sets for the daemon (`ask_daemon`).
const ASK_EVENT: windows::core::PCWSTR = windows::core::w!(r"Local\PimpMyShellTwaterama");

/// Listens for `pms twaterama`, on a thread of its own.
pub fn listen() {
    use windows::Win32::Foundation::WAIT_OBJECT_0;
    use windows::Win32::System::Threading::{CreateEventW, INFINITE, WaitForSingleObject};
    let _ = std::thread::Builder::new().name("twaterama asked".into()).spawn(|| {
        let Ok(event) = (unsafe { CreateEventW(None, false, false, ASK_EVENT) }) else { return };
        while unsafe { WaitForSingleObject(event, INFINITE) } == WAIT_OBJECT_0 {
            toggle();
        }
    });
}

/// `pms twaterama`: asks the daemon to open it, or leave it. What it opens may come to the front, as what was typed in is.
pub fn ask_daemon() -> Result<(), String> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{EVENT_MODIFY_STATE, OpenEventW, SetEvent};
    use windows::Win32::UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow};
    let event = unsafe { OpenEventW(EVENT_MODIFY_STATE, false, ASK_EVENT) }.map_err(|_| "no daemon running, or one too old for Twaterama".to_string())?;
    let _ = unsafe { AllowSetForegroundWindow(ASFW_ANY) };
    let set = unsafe { SetEvent(event) }.map_err(|e| e.to_string());
    let _ = unsafe { CloseHandle(event) };
    set
}

enum Heard {
    Focus(u32),
    Closing,
    /// Seen another way now, which it opens as next time.
    View(String),
    /// Something for the log.
    Note(String),
    /// Its switch for every live favorite, flipped: on, or off.
    Favorites(bool),
    /// How tall each TV's seen, in pixels, where it's come to rest, on the display that's at the first two (its size, the next).
    Sizes((i32, i32), (f32, f32), Vec<(u32, f32)>),
}

/// How long a TV's new size must last before its stream's quality follows it: up soon, down only once it's plain that it's
/// staying small, as a flick along the row would otherwise have every stream it passes go up and down again.
const RAISE: std::time::Duration = std::time::Duration::from_secs(2);
const LOWER: std::time::Duration = std::time::Duration::from_secs(12);

/// A set in Twaterama: its name, its number there, and what it's been handed of it: its picture's surface and its bigger
/// picture's, each by its player's process and its offer's number on the set's screen ((0, 0): none), as a handle's own number
/// may come again in the next player; and what it's playing.
struct Tv {
    name: String,
    id: u32,
    low: (u32, u64),
    high: (u32, u64),
    title: String,
    /// Since when it hasn't been playing, if it hasn't.
    stopped: Option<std::time::Instant>,
    /// The quality its stream's been given for its size, and one it's to have if its new size lasts, since when.
    quality: Quality,
    next: Option<(Quality, std::time::Instant)>,
}

/// How long a TwaTV may stop playing and stay: its stream's asked for again as its quality changes, which takes a moment.
const STOPPED: std::time::Duration = std::time::Duration::from_secs(8);

/// Whether set `s` is one to show: on, on the taskbar, and playing, with a picture to hand over.
fn playing(s: &Set) -> bool {
    s.on && !s.hidden && matches!(s.feed, Feed::Playing(_)) && s.surface_raw.0 != 0
}

/// Whether one of the TV's sets is on and showing something, as the taskbar would show it.
fn channel_on(screen: &pms_screen::Screen) -> bool {
    let st = screen.status();
    st.tv_on && !st.note && !st.collapsed
}

/// The size of the TV sets' bigger picture, their channel's feed: what the Media Pimper asks for (pms-tap's pimper.rs `FEED`).
/// It's shown 4:3, as a TV of the time showed it.
const FEED: (u32, u32) = (720, 480);
const FEED_SHAPE: (u32, u32) = (4, 3);

/// A TV set in Twaterama: its name, its number there, its screen, and the offers of its pictures it's been handed (their
/// numbers; 0, none). It has no sound of its own to follow the focus.
struct Channel {
    name: String,
    id: u32,
    /// Its set's size on the taskbar, which is its picture's shape.
    shape: (i64, i64),
    screen: pms_screen::Screen,
    low: u64,
    high: u64,
}

/// A process that pictures are handed over from, opened to take handles out of it.
struct Source(windows::Win32::Foundation::HANDLE);

impl Drop for Source {
    fn drop(&mut self) {
        let _ = unsafe { windows::Win32::Foundation::CloseHandle(self.0) };
    }
}

/// What the settings call channel `channel`, as Settings lists them; one they don't, by its number.
fn channel_name(channel: u32) -> String {
    use crate::lang::settings as s;
    let id = match channel {
        2 => s::TV_CHANNELS_2,
        3 => s::TV_CHANNELS_3,
        4 => s::TV_CHANNELS_4,
        5 => s::TV_CHANNELS_5,
        37 => s::TV_CHANNELS_37,
        304 => s::TV_CHANNELS_304,
        401 => s::TV_CHANNELS_401,
        1295 => s::TV_CHANNELS_1295,
        _ => return channel.to_string(),
    };
    id.t().to_string()
}

pub(super) struct Rama {
    child: pms_spawn::Child,
    stdin: File,
    heard: Receiver<Heard>,
    tvs: Vec<Tv>,
    channels: Vec<Channel>,
    /// The processes the TV sets' pictures come from (the studio's), by their ids.
    sources: HashMap<u32, Source>,
    /// The number the next TV to join gets, and which has the focus.
    next: u32,
    focused: Option<u32>,
    /// It's said it's leaving: nothing more joins.
    leaving: bool,
    /// How far across the display it's on is, in millimetres, where it says, as found for the display at that corner.
    diagonal: Option<((i32, i32), Option<f32>)>,
    /// Each set's sound as it was, to go back to.
    sound: Vec<(String, bool)>,
    pub quality: Quality,
    /// How it's seeing them (`row`, `grid`, `mosaic`, `float`), as it last said.
    pub view: String,
    /// Whether it plays every live favorite it can, the sets' thread giving it sets of its own for those no set on the taskbar is
    /// showing (`[twatch] twaterama_favorites`, and its switch).
    pub favorites: bool,
}

/// The most TwaTVs it has at once, its own and the taskbar's: each is a stream, and the mosaic tiles up to this many and more.
pub(super) const MOST: usize = 16;

/// The size of bigger picture asked of each player for `quality`: 16 to 9, as tall as it.
fn big(quality: Quality) -> (u32, u32) {
    let tall = quality.height.clamp(360, 2160);
    (tall * 16 / 9, tall)
}

/// How many lines a TV `tall` pixels high wants from its stream, on a display `display` pixels big that's `diagonal` mm
/// across: as many as it has, or as the eye can tell apart at that size from as far off as the display is across (half a metre
/// at the least: nearer than most sit, so it errs high), whichever is fewer; and a little more.
fn lines_for(tall: f32, display: (f32, f32), diagonal: Option<f32>) -> u32 {
    let seen = match diagonal {
        Some(mm) if display.0 > 0.0 && display.1 > 0.0 => {
            let mm_per_pixel = mm / display.0.hypot(display.1);
            // A minute of arc: about the finest line most eyes tell apart.
            let finest = mm.max(500.0) * (1.0f32 / 60.0).to_radians().tan();
            (tall * mm_per_pixel / finest).min(tall)
        }
        _ => tall,
    };
    (seen * 1.15).round() as u32
}

/// `sizes <left> <top> <width> <height> <id>:<pixels>...`, as Twaterama says it.
fn sizes(rest: &str) -> Option<Heard> {
    let mut words = rest.split_whitespace();
    let mut n = || words.next()?.parse::<f32>().ok();
    let (left, top, wide, tall) = (n()?, n()?, n()?, n()?);
    let tvs = rest.split_whitespace().skip(4).filter_map(|w| w.split_once(':')).filter_map(|(id, px)| Some((id.parse().ok()?, px.parse().ok()?))).collect();
    Some(Heard::Sizes((left as i32, top as i32), (wide, tall), tvs))
}

/// How far across the display at `at` on the screen is, corner to corner, in millimetres, as it says itself (its EDID).
fn diagonal_at(at: (i32, i32)) -> Option<f32> {
    use windows::Win32::Devices::Display::{
        DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME, DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME, DISPLAYCONFIG_DEVICE_INFO_HEADER, DISPLAYCONFIG_MODE_INFO, DISPLAYCONFIG_PATH_INFO, DISPLAYCONFIG_SOURCE_DEVICE_NAME, DISPLAYCONFIG_TARGET_DEVICE_NAME, DisplayConfigGetDeviceInfo, GetDisplayConfigBufferSizes, QDC_ONLY_ACTIVE_PATHS, QueryDisplayConfig,
    };
    use windows::Win32::Foundation::POINT;
    use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MONITORINFOEXW, MonitorFromPoint};
    use windows::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_BINARY, RegGetValueW};
    let text = |w: &[u16]| String::from_utf16_lossy(&w[..w.iter().position(|&c| c == 0).unwrap_or(w.len())]);
    let monitor = unsafe { MonitorFromPoint(POINT { x: at.0, y: at.1 }, MONITOR_DEFAULTTONEAREST) };
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
    unsafe { GetMonitorInfoW(monitor, &mut info as *mut MONITORINFOEXW as *mut MONITORINFO) }.ok().ok()?;
    let gdi = text(&info.szDevice);
    let (mut paths_n, mut modes_n) = (0u32, 0u32);
    unsafe { GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut paths_n, &mut modes_n) }.ok().ok()?;
    let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); paths_n as usize];
    let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); modes_n as usize];
    unsafe { QueryDisplayConfig(QDC_ONLY_ACTIVE_PATHS, &mut paths_n, paths.as_mut_ptr(), &mut modes_n, modes.as_mut_ptr(), None) }.ok().ok()?;
    for path in paths.iter().take(paths_n as usize) {
        let mut source = DISPLAYCONFIG_SOURCE_DEVICE_NAME { header: DISPLAYCONFIG_DEVICE_INFO_HEADER { r#type: DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME, size: size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32, adapterId: path.sourceInfo.adapterId, id: path.sourceInfo.id }, ..Default::default() };
        if unsafe { DisplayConfigGetDeviceInfo(&mut source.header) } != 0 || text(&source.viewGdiDeviceName) != gdi {
            continue;
        }
        let mut target = DISPLAYCONFIG_TARGET_DEVICE_NAME { header: DISPLAYCONFIG_DEVICE_INFO_HEADER { r#type: DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME, size: size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as u32, adapterId: path.targetInfo.adapterId, id: path.targetInfo.id }, ..Default::default() };
        if unsafe { DisplayConfigGetDeviceInfo(&mut target.header) } != 0 {
            return None;
        }
        // Its device path (DISPLAY#<model>#<instance>#{class}, after a prefix) names its key in the registry, which has its EDID.
        let device = text(&target.monitorDevicePath);
        let parts: Vec<&str> = device.split('#').collect();
        let [first, model, instance, ..] = parts[..] else { return None };
        let class = first.rsplit(|c: char| !c.is_ascii_alphanumeric()).next()?;
        let key = format!("SYSTEM{s}CurrentControlSet{s}Enum{s}{class}{s}{model}{s}{instance}{s}Device Parameters", s = '\\');
        // As long as it is: a block of 128 bytes, and as many more as it has extensions.
        let key = HSTRING::from(key);
        let mut len = 0u32;
        unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, &key, w!("EDID"), RRF_RT_REG_BINARY, None, None, Some(&mut len)) }.ok().ok()?;
        let mut edid = vec![0u8; len as usize];
        unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, &key, w!("EDID"), RRF_RT_REG_BINARY, None, Some(edid.as_mut_ptr().cast()), Some(&mut len)) }.ok().ok()?;
        return diagonal_of(&edid[..(len as usize).min(edid.len())]);
    }
    None
}

/// How far across a display is, in millimetres, from its EDID: the size its first detailed timing (its own mode) gives, or else
/// the base block's, in centimetres. None where it gives none, or one no display is (a projector's, or an aspect ratio given
/// as a size).
fn diagonal_of(edid: &[u8]) -> Option<f32> {
    if edid.len() < 128 || edid[..8] != [0, 255, 255, 255, 255, 255, 255, 0] {
        return None;
    }
    let timed = u16::from_le_bytes([edid[54], edid[55]]) != 0;
    let (wide, tall) = (u32::from(edid[66]) | (u32::from(edid[68] & 0xF0) << 4), u32::from(edid[67]) | (u32::from(edid[68] & 0x0F) << 8));
    let (wide, tall) = if timed && wide > 0 && tall > 0 { (wide as f32, tall as f32) } else { (f32::from(edid[21]) * 10.0, f32::from(edid[22]) * 10.0) };
    let across = wide.hypot(tall);
    (100.0..=6000.0).contains(&across).then_some(across)
}

/// Where each screen's picture is on the screen, by name, as the TAP says: (left, top, width, height) in pixels.
fn places() -> HashMap<String, (i64, i64, i64, i64)> {
    let said = crate::send("places").unwrap_or_else(|e| {
        crate::log(format!("Twaterama: the taskbar didn't say where its sets are ({e}), so they come from its middle"));
        String::new()
    });
    said.lines()
        .filter_map(|line| {
            let mut words = line.splitn(5, ' ');
            let mut n = || words.next()?.parse::<i64>().ok();
            let (left, top, width, height) = (n()?, n()?, n()?, n()?);
            Some((words.next()?.to_string(), (left, top, width, height)))
        })
        .collect()
}

/// Where a set the taskbar didn't place comes from: the middle of the bottom of the main display.
fn nowhere() -> (i64, i64, i64, i64) {
    use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};
    let (wide, tall) = unsafe { (i64::from(GetSystemMetrics(SM_CXSCREEN)), i64::from(GetSystemMetrics(SM_CYSCREEN))) };
    (wide / 2 - 40, tall - 48, 80, 45)
}

/// Words on one line, as they're said to it.
fn one_line(text: &str) -> String {
    text.replace(['\r', '\n'], " ")
}

/// The longest line it says, in bytes: what it says is short (`sizes`, the longest, is a few words a TV). One that's longer is
/// skipped; one that goes on past `ENDLESS` with no end is the last that's listened to.
const LONGEST: usize = 4096;
const ENDLESS: usize = 1 << 20;

/// The next line it says (without its end), up to `LONGEST` bytes: `Some(None)` for one that's longer, skipped; None once it's
/// said no more, or once a line's gone on past `ENDLESS`.
fn next_line(from: &mut impl BufRead) -> Option<Option<String>> {
    let mut line = Vec::new();
    from.by_ref().take(LONGEST as u64 + 1).read_until(b'\n', &mut line).ok()?;
    if line.is_empty() {
        return None;
    }
    if line.len() <= LONGEST || line.ends_with(b"\n") {
        while line.last().is_some_and(|b| *b == b'\n' || *b == b'\r') {
            line.pop();
        }
        return Some(Some(String::from_utf8_lossy(&line).into_owned()));
    }
    // Too long: the rest of it's read and let go of, as far as its end.
    let mut skipped = line.len();
    loop {
        let read = from.fill_buf().ok()?;
        if read.is_empty() {
            return None;
        }
        let (n, ended) = read.iter().position(|b| *b == b'\n').map_or((read.len(), false), |at| (at + 1, true));
        from.consume(n);
        if ended {
            return Some(None);
        }
        skipped += n;
        if skipped > ENDLESS {
            return None;
        }
    }
}

/// What kind of kernel object a DirectComposition surface's handle is, as Windows 11 names it (as the TAP's screen.rs has it).
const SURFACE_KIND: &str = "DxgkCompositionObject";

/// What kind of kernel object `handle` (the daemon's) is, as Windows names it.
fn kind_of(handle: usize) -> String {
    #[link(name = "ntdll")]
    unsafe extern "system" {
        fn NtQueryObject(handle: *mut core::ffi::c_void, class: u32, info: *mut core::ffi::c_void, length: u32, returned: *mut u32) -> i32;
    }
    const OBJECT_TYPE_INFORMATION: u32 = 2;
    // PUBLIC_OBJECT_TYPE_INFORMATION: its name (a UNICODE_STRING: its length in bytes, then a pointer to the name, which is in the
    // same buffer) and more after.
    let mut info = [0u64; 128];
    let mut returned = 0;
    if unsafe { NtQueryObject(handle as *mut _, OBJECT_TYPE_INFORMATION, info.as_mut_ptr().cast(), size_of_val(&info) as u32, &mut returned) } < 0 {
        return "?".into();
    }
    let length = (info[0] & 0xFFFF) as usize / 2;
    let (name, start) = (info[1] as usize, info.as_ptr() as usize);
    if name < start || name + length * 2 > start + size_of_val(&info) || length > 64 {
        return "?".into();
    }
    String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(name as *const u16, length) })
}

/// Hands Twaterama (`to`) `mine`, the daemon's own copy of what's to be a DirectComposition surface's handle, and closes it here
/// whatever comes of that: what it's called there. A handle to anything else isn't handed over.
fn surface_to(mine: usize, to: RawHandle) -> Result<usize, String> {
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    let kind = kind_of(mine);
    let handed = if kind == SURFACE_KIND { pms_spawn::hand_to(to, mine) } else { Err(format!("its handle isn't a surface but a {kind}")) };
    let _ = unsafe { CloseHandle(HANDLE(mine as *mut _)) };
    handed
}

/// Hands Twaterama (`to`) `handle`, the surface it presents to, of `player`'s process: what it's called there.
fn from_player(player: &Player, handle: u64, to: RawHandle) -> Result<usize, String> {
    let mine = player.pass(handle, unsafe { windows::Win32::System::Threading::GetCurrentProcess() }.0)?;
    surface_to(mine, to)
}

/// Whether `process` is the studio's: pms-studio.exe, beside the daemon's own program, started by the daemon.
fn studio(process: windows::Win32::Foundation::HANDLE) -> bool {
    use windows::Win32::System::Threading::{PROCESS_NAME_WIN32, QueryFullProcessImageNameW};
    #[link(name = "ntdll")]
    unsafe extern "system" {
        fn NtQueryInformationProcess(process: *mut core::ffi::c_void, class: i32, to: *mut core::ffi::c_void, room: u32, filled: *mut u32) -> i32;
    }
    const BASIC_INFORMATION: i32 = 0;
    // PROCESS_BASIC_INFORMATION, six words, the last of which is the process that started it.
    let mut basic = [0usize; 6];
    if unsafe { NtQueryInformationProcess(process.0, BASIC_INFORMATION, basic.as_mut_ptr().cast(), size_of_val(&basic) as u32, std::ptr::null_mut()) } != 0 || basic[5] != std::process::id() as usize {
        return false;
    }
    let (mut image, mut len) = ([0u16; 1024], 1024u32);
    if unsafe { QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, windows::core::PWSTR(image.as_mut_ptr()), &mut len) }.is_err() {
        return false;
    }
    std::env::current_exe().is_ok_and(|ours| String::from_utf16_lossy(&image[..len as usize]).eq_ignore_ascii_case(&ours.with_file_name("pms-studio.exe").to_string_lossy()))
}

impl Rama {
    /// Starts it on the sets that are playing and the TV's sets called `channels` that are on, the one called `first` first if
    /// it's one of them, with the streams going up to `quality`, seen as `view`.
    /// Opens it on the sets that are playing and the TV's sets `channels` that are on, as `view`, the focus on `first`, with streams
    /// at `quality` at least, and every live favorite in if `favorites`: then it opens with none on yet if a favorite's live
    /// (`live`), as each of those comes from the void a moment later.
    pub(super) fn open(sets: &mut [Set], first: Option<&str>, quality: Quality, view: &str, channels: &[String], favorites: bool, live: usize) -> Result<Rama, String> {
        let playing: Vec<usize> = sets.iter().enumerate().filter(|(_, s)| playing(s)).map(|(i, _)| i).collect();
        // The TV's sets that are on and showing something, read as the taskbar reads them.
        let on: Vec<(String, pms_screen::Screen)> = channels.iter().filter_map(|name| pms_screen::Screen::open(name).ok().map(|s| (name.clone(), s))).filter(|(_, s)| channel_on(s) && s.surface().2 != 0).collect();
        if playing.is_empty() && on.is_empty() && !(favorites && live > 0) {
            return Err("no TV is on".into());
        }
        let places = places();
        let exe = std::env::current_exe().map_err(|e| e.to_string())?.with_file_name("pms-twaterama.exe");
        let mut command = pms_spawn::Command::new(exe).arg("--live").stdin(pms_spawn::Stdio::Piped).stdout(pms_spawn::Stdio::Piped).power(crate::efficiency::flags(crate::efficiency::Part::Twatch));
        // It draws Twitch's words, so it's sandboxed: in a container that's let into nothing of the user's.
        let sandboxed = crate::sandbox::wanted(crate::sandbox::Helper::Twaterama);
        let mut own_folder = None;
        if sandboxed {
            let container = crate::sandbox::container(crate::sandbox::Helper::Twaterama, &[], false).inspect_err(|e| crate::sandbox::said(crate::sandbox::Helper::Twaterama, e))?;
            own_folder = Some(container.folder.clone());
            command = command.container(container);
        }
        // For working on it: it films itself going along the TVs and out, and never takes the screen. Out of its sandbox, into that
        // file, with ffmpeg, which it may start then and only then (its PATH is only Windows' own: pms-spawn's environment); in it,
        // as stills in its container's own folder, the one place it may write.
        if let Ok(film) = std::env::var("PMS_TWATERAMA_FILM") {
            if let Some(folder) = &own_folder {
                command = command.args(["--film-to", &folder.join("film").display().to_string()]);
            } else {
                let ffmpeg = std::env::var_os("PATH").and_then(|p| std::env::split_paths(&p).map(|d| d.join("ffmpeg.exe")).find(|f| f.is_file()));
                command = command.children(true).processes(2).args(["--film-to", &film, "--ffmpeg", &ffmpeg.map_or("ffmpeg".into(), |f| f.display().to_string())]);
            }
        }
        let mut child = command.spawn()?;
        if sandboxed {
            crate::sandbox::said(crate::sandbox::Helper::Twaterama, "");
        }
        // Whatever asked for it (a click on the taskbar, the hotkey) may come to the front, and so it may, with its window.
        let _ = unsafe { windows::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(child.id()) };
        let (Some(stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else { return Err("pms-twaterama: no pipes".into()) };
        let (tell, heard) = channel();
        std::thread::spawn(move || {
            // A line at a time, each only so long: it's sandboxed, and what it says is only believed so far.
            let mut stdout = std::io::BufReader::new(stdout);
            while let Some(line) = next_line(&mut stdout) {
                let Some(line) = line else { continue };
                let (word, rest) = line.split_once(' ').unwrap_or((&line, ""));
                let said = match word {
                    "focus" => rest.trim().parse().ok().map(Heard::Focus),
                    "closing" => Some(Heard::Closing),
                    "view" => Some(Heard::View(rest.trim().to_string())),
                    "note" => Some(Heard::Note(rest.to_string())),
                    "sizes" => sizes(rest),
                    "favorites" => match rest.trim() {
                        "1" => Some(Heard::Favorites(true)),
                        "0" => Some(Heard::Favorites(false)),
                        _ => None,
                    },
                    _ => None,
                };
                if let Some(said) = said
                    && tell.send(said).is_err()
                {
                    break;
                }
            }
        });
        crate::log(format!("Twaterama: open (pid {}) on {} TwaTV{} and {} TV set{}", child.id(), playing.len(), if playing.len() == 1 { "" } else { "s" }, on.len(), if on.len() == 1 { "" } else { "s" }));
        let mut rama = Rama { child, stdin, heard, tvs: Vec::new(), channels: Vec::new(), sources: HashMap::new(), next: 0, focused: None, leaving: false, diagonal: None, sound: sets.iter().map(|s| (s.name.clone(), s.muted)).collect(), quality, view: view.to_string(), favorites };
        for &i in &playing {
            rama.join_twatv(&mut sets[i], &places);
        }
        let several = channels.len() > 1;
        for (name, screen) in on {
            rama.join_channel(name, screen, &places, several);
        }
        rama.hand(sets);
        // Its words, in the language PimpMyShell speaks: it can't read the settings, or anything else of the user's.
        use crate::lang::twatch as t;
        for (key, text) in [("hint", t::TWATERAMA_HINT), ("row", t::TWATERAMA_ROW), ("grid", t::TWATERAMA_GRID), ("mosaic", t::TWATERAMA_MOSAIC), ("float", t::TWATERAMA_FLOAT), ("logo", t::TWATERAMA_LOGO), ("favorites", t::TWATERAMA_FAVORITES), ("leave", t::TWATERAMA_LEAVE)] {
            rama.say(&format!("text {key} {}", one_line(text.t())));
        }
        rama.say(&format!("favorites {}", u8::from(favorites)));
        let focus = first.and_then(|f| rama.tvs.iter().find(|t| t.name == f).map(|t| t.id).or_else(|| rama.channels.iter().find(|c| c.name == f).map(|c| c.id))).unwrap_or(0);
        rama.say(&format!("open {focus} {}", one_line(view)));
        rama.focus(sets, focus);
        Ok(rama)
    }

    /// TwaTV `s` goes in: said where it is and who it's showing, and its player asked for a bigger picture.
    fn join_twatv(&mut self, s: &mut Set, places: &HashMap<String, (i64, i64, i64, i64)>) {
        let id = self.next;
        self.next += 1;
        // One of its own has no set on the taskbar to come out of: it comes out of the void (0 by 0).
        let (left, top, width, height) = if s.rama_only { (0, 0, 0, 0) } else { places.get(&s.name).copied().unwrap_or_else(nowhere) };
        let who = s.showing.clone().unwrap_or_else(|| s.name.clone());
        self.say(&format!("tv {id} {left} {top} {width} {height} {}", one_line(&who)));
        self.tvs.push(Tv { name: s.name.clone(), id, low: (0, 0), high: (0, 0), title: String::new(), stopped: None, quality: self.quality, next: None });
        s.big = Some(big(self.quality));
        s.rama_best = Some(self.quality);
        // Its sound as it was, to go back to, if it wasn't there when it opened; and off, unless it has the focus.
        if !self.sound.iter().any(|(n, _)| *n == s.name) {
            self.sound.push((s.name.clone(), s.muted));
        }
        if self.focused.is_some() {
            s.mute(self.focused != Some(id));
        }
    }

    /// The TV's set called `name` goes in: said where it is and what channel it's on (and which set it is, of `several`), and its
    /// channel's feed asked for.
    fn join_channel(&mut self, name: String, screen: pms_screen::Screen, places: &HashMap<String, (i64, i64, i64, i64)>, several: bool) {
        let id = self.next;
        self.next += 1;
        let (left, top, width, height) = places.get(&name).copied().unwrap_or_else(nowhere);
        self.say(&format!("tv {id} {left} {top} {width} {height} {}", one_line(&channel_name(screen.status().channel))));
        if several {
            self.say(&format!("title {id} {}", one_line(&name)));
        }
        screen.want_preview(FEED.0, FEED.1);
        screen.watch();
        self.channels.push(Channel { name, id, shape: (width, height), screen, low: 0, high: 0 });
    }

    /// The sets as they are now: those that have gone off or stopped playing (a TwaTV after a moment's grace) go, and those that
    /// have come on join, from the TV's sets `screens` too (of `several` sets).
    fn follow(&mut self, sets: &mut [Set], screens: &[(String, pms_screen::Screen)], several: bool) {
        if self.leaving {
            return;
        }
        let now = std::time::Instant::now();
        let mut gone = Vec::new();
        for tv in &mut self.tvs {
            match sets.iter().find(|s| s.name == tv.name) {
                Some(s) if s.on && !s.hidden => {
                    if playing(s) {
                        tv.stopped = None;
                    } else if now.duration_since(*tv.stopped.get_or_insert(now)) > STOPPED {
                        gone.push(tv.id);
                    }
                }
                _ => gone.push(tv.id),
            }
        }
        gone.extend(self.channels.iter().filter(|c| !channel_on(&c.screen)).map(|c| c.id));
        for id in gone {
            self.say(&format!("gone {id}"));
            if let Some(at) = self.tvs.iter().position(|t| t.id == id) {
                let tv = self.tvs.remove(at);
                if let Some(s) = sets.iter_mut().find(|s| s.name == tv.name) {
                    s.big = None;
                    s.rama_best = None;
                    if let Some((_, muted)) = self.sound.iter().find(|(n, _)| *n == tv.name) {
                        s.mute(*muted);
                    }
                }
                crate::log(format!("Twaterama: {} went", tv.name));
            }
            if let Some(at) = self.channels.iter().position(|c| c.id == id) {
                let ch = self.channels.remove(at);
                ch.screen.want_preview(0, 0);
                crate::log(format!("Twaterama: {} went", ch.name));
            }
        }
        // Those that have come on. Where each is on the taskbar is asked only then.
        let new_sets: Vec<usize> = sets.iter().enumerate().filter(|(_, s)| playing(s) && !self.tvs.iter().any(|t| t.name == s.name)).map(|(i, _)| i).collect();
        let new_channels: Vec<&String> = screens.iter().filter(|(name, screen)| channel_on(screen) && screen.surface().2 != 0 && !self.channels.iter().any(|c| c.name == *name)).map(|(name, _)| name).collect();
        if new_sets.is_empty() && new_channels.is_empty() {
            return;
        }
        let places = places();
        for i in new_sets {
            crate::log(format!("Twaterama: {} came on", sets[i].name));
            self.join_twatv(&mut sets[i], &places);
        }
        for name in new_channels {
            if let Ok(screen) = pms_screen::Screen::open(name) {
                crate::log(format!("Twaterama: {name} came on"));
                self.join_channel(name.clone(), screen, &places, several);
            }
        }
    }

    fn say(&mut self, line: &str) {
        let _ = writeln!(self.stdin, "{line}");
        let _ = self.stdin.flush();
    }

    /// Whether it's to have every live favorite now, as it's switched. Its own sets stay while it leaves, still playing as they go
    /// back into the void, and go once it's ended.
    pub(super) fn wants_favorites(&self) -> bool {
        self.favorites
    }

    /// Leaves, as Esc does.
    pub(super) fn close(&mut self) {
        self.say("close");
    }

    /// What it's said, and what's new of the sets for it. False once it's ended: what it changed is put back (`end`).
    pub(super) fn tick(&mut self, sets: &mut [Set], screens: &[(String, pms_screen::Screen)], several: bool) -> bool {
        loop {
            match self.heard.try_recv() {
                // Once it's leaving, each set's sound has gone back to what it was (`sound_back`), and stays so.
                Ok(Heard::Focus(id)) => {
                    if !self.leaving {
                        self.focus(sets, id);
                    }
                }
                Ok(Heard::Closing) => {
                    self.leaving = true;
                    self.sound_back(sets);
                }
                Ok(Heard::View(view)) => self.view = view,
                Ok(Heard::Favorites(on)) => {
                    crate::log(format!("Twaterama: every live favorite {}", if on { "in" } else { "out, but those on the taskbar" }));
                    self.favorites = on;
                }
                Ok(Heard::Note(note)) => crate::log(format!("Twaterama: {note}")),
                Ok(Heard::Sizes(at, display, tvs)) => self.sized(sets, at, display, &tvs),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return false,
            }
        }
        self.follow(sets, screens, several);
        self.qualities(sets);
        self.hand(sets);
        true
    }

    /// The TVs have come to rest `tvs` pixels tall on the display at `at`, `display` big: each TwaTV's stream is to be as good as
    /// it needs at that size (`lines_for`), at least as good as Twaterama's quality, if the size lasts.
    fn sized(&mut self, sets: &[Set], at: (i32, i32), display: (f32, f32), tvs: &[(u32, f32)]) {
        if self.diagonal.is_none_or(|(was, _)| was != at) {
            let found = diagonal_at(at);
            crate::log(format!("Twaterama: its display is {}", found.map_or("of no size it says".to_string(), |mm| format!("{:.0} inches across", mm / 25.4))));
            self.diagonal = Some((at, found));
        }
        let diagonal = self.diagonal.and_then(|(_, d)| d);
        let now = std::time::Instant::now();
        for &(id, tall) in tvs {
            let Some(tv) = self.tvs.iter_mut().find(|t| t.id == id) else { continue };
            let tiers = sets.iter().find(|s| s.name == tv.name).and_then(|s| s.pace.as_ref()).map_or(&[][..], |p| &p.tiers[..]);
            let height = at_least(tiers, lines_for(tall, display, diagonal)).max(self.quality.height);
            let wanted = Quality { height, fps: self.quality.fps.max(60) };
            tv.next = if wanted == tv.quality {
                None
            } else if tv.next.is_some_and(|(q, _)| q == wanted) {
                tv.next
            } else {
                Some((wanted, now))
            };
        }
    }

    /// Each TwaTV whose new size has lasted long enough has its stream's quality, and its bigger picture, follow it.
    fn qualities(&mut self, sets: &mut [Set]) {
        for tv in &mut self.tvs {
            let Some((wanted, since)) = tv.next else { continue };
            if since.elapsed() < if wanted.height > tv.quality.height { RAISE } else { LOWER } {
                continue;
            }
            (tv.quality, tv.next) = (wanted, None);
            crate::log(format!("Twaterama: {} plays up to {}p{} for its size", tv.name, wanted.height, wanted.fps));
            if let Some(s) = sets.iter_mut().find(|s| s.name == tv.name) {
                s.rama_best = Some(wanted);
                s.big = Some(big(wanted));
            }
        }
    }

    /// Each set's surfaces and title, where they're new: handed to it, and said.
    fn hand(&mut self, sets: &mut [Set]) {
        let to = self.child.handle();
        let mut lines = Vec::new();
        for tv in &mut self.tvs {
            let Some(s) = sets.iter().find(|s| s.name == tv.name) else { continue };
            // A set that's stopped playing has neither any more (`Set::stop`).
            let player = match &s.feed {
                Feed::Playing(player) => Some(player),
                _ => None,
            };
            let pid = player.map_or(0, |p| p.pid());
            let ((low, part), high) = (s.surface_raw, s.preview_raw);
            // Each that's new handed over. A bigger picture that's gone, or couldn't be handed over, is said to be none, so that the
            // set's own shows again; the set's own picture, only when a new one couldn't be: one that's just gone stays as it was
            // until the next comes (a player's started again when its quality changes, as Twaterama opens), and a set that stops
            // for good leaves Twaterama after its grace.
            let now = if low == 0 { (0, 0) } else { (pid, s.raw_offers.0) };
            if now != tv.low {
                let theirs = player.filter(|_| low != 0).map_or(Ok(0), |p| from_player(p, low, to)).unwrap_or_else(|e| {
                    crate::log(format!("Twaterama: {}'s picture couldn't be handed over: {e}", tv.name));
                    0
                });
                if theirs != 0 || (low != 0 && tv.low != (0, 0)) {
                    let part = part.filter(|_| theirs != 0).map_or(String::new(), |p| format!(" {} {} {} {} {} {}", p.left, p.top, p.width, p.height, p.across, p.down));
                    lines.push(format!("low {} {theirs}{part}", tv.id));
                }
                tv.low = now;
            }
            let now = if high == 0 { (0, 0) } else { (pid, s.raw_offers.1) };
            if now != tv.high {
                let theirs = player.filter(|_| high != 0).map_or(Ok(0), |p| from_player(p, high, to)).unwrap_or_else(|e| {
                    crate::log(format!("Twaterama: {}'s bigger picture couldn't be handed over: {e}", tv.name));
                    0
                });
                if theirs != 0 || tv.high != (0, 0) {
                    lines.push(format!("high {} {theirs}", tv.id));
                }
                tv.high = now;
            }
            let title = s.stream.as_ref().map_or(String::new(), |t| one_line(&t.title));
            if title != tv.title {
                lines.push(format!("title {} {title}", tv.id));
                tv.title = title;
            }
        }
        // The TV's sets: their feed asked for and watched as long as it's open (the taskbar's Media Pimper, closing, says it isn't
        // wanted, and it goes 3 s after the last look), and each new offer of their pictures handed over.
        let mut offers = Vec::new();
        for ch in &mut self.channels {
            ch.screen.want_preview(FEED.0, FEED.1);
            ch.screen.watch();
            // Each by its offer's number, 0 where there's none now; and whether it had one, which goes.
            let (n, from, handle, part) = ch.screen.surface();
            let n = if handle == 0 { 0 } else { n };
            if n != ch.low {
                offers.push((ch.id, false, ch.low != 0, from, handle, part.map_or_else(|| format!(" {} {}", ch.shape.0, ch.shape.1), |p| format!(" {} {} {} {} {} {}", p.left, p.top, p.width, p.height, p.across, p.down))));
            }
            ch.low = n;
            let (n, from, handle) = ch.screen.preview();
            let n = if handle == 0 { 0 } else { n };
            if n != ch.high {
                offers.push((ch.id, true, ch.high != 0, from, handle, format!(" {} {}", FEED_SHAPE.0, FEED_SHAPE.1)));
            }
            ch.high = n;
        }
        for (id, high, had, from, handle, more) in offers {
            let theirs = if handle == 0 { Ok(0) } else { self.pass_from(from, handle) }.unwrap_or_else(|e| {
                crate::log(format!("Twaterama: a TV set's picture couldn't be handed over: {e}"));
                0
            });
            if theirs != 0 || had {
                lines.push(format!("{} {id} {theirs}{}", if high { "high" } else { "low" }, if theirs != 0 { more.as_str() } else { "" }));
            }
        }
        for line in lines {
            self.say(&line);
        }
    }

    /// Hands over `handle`, which is process `from`'s, to Twaterama: what it's called there. Whose a TV set's pictures are is what
    /// its screen says, which the studio writes, and the studio's sandboxed for being what might not tell the truth: they're taken
    /// only from the daemon itself (the TVs drawn here) or the studio, and only a DirectComposition surface's.
    fn pass_from(&mut self, from: u32, handle: u64) -> Result<usize, String> {
        use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcess, PROCESS_DUP_HANDLE, PROCESS_QUERY_LIMITED_INFORMATION};
        let source = if from == std::process::id() {
            unsafe { GetCurrentProcess() }
        } else {
            match self.sources.entry(from) {
                std::collections::hash_map::Entry::Occupied(o) => o.get().0,
                std::collections::hash_map::Entry::Vacant(v) => {
                    let process = Source(unsafe { OpenProcess(PROCESS_DUP_HANDLE | PROCESS_QUERY_LIMITED_INFORMATION, false, from) }.map_err(|e| format!("pid {from}: {e}"))?);
                    if !studio(process.0) {
                        return Err(format!("pid {from} is neither the daemon nor its studio"));
                    }
                    v.insert(process).0
                }
            }
        };
        let mine = pms_spawn::pass(source.0, handle as usize, unsafe { GetCurrentProcess() }.0)?;
        surface_to(mine, self.child.handle())
    }

    /// TV `id` has the focus: its sound on, and every other's off.
    fn focus(&mut self, sets: &mut [Set], id: u32) {
        self.focused = Some(id);
        let name = self.tvs.iter().find(|t| t.id == id).map(|t| t.name.clone());
        for s in sets.iter_mut().filter(|s| self.tvs.iter().any(|t| t.name == s.name)) {
            s.mute(name.as_ref() != Some(&s.name));
        }
    }

    /// Each set's sound as it was before.
    fn sound_back(&mut self, sets: &mut [Set]) {
        for (name, muted) in std::mem::take(&mut self.sound) {
            if let Some(s) = sets.iter_mut().find(|s| s.name == name) {
                s.mute(muted);
            }
        }
    }

    /// It's over: the sets as they were, but for the bigger pictures, which go as the players hear they're no longer wanted.
    pub(super) fn end(mut self, sets: &mut [Set]) {
        self.sound_back(sets);
        for s in sets.iter_mut() {
            s.big = None;
            s.rama_best = None;
        }
        for ch in &self.channels {
            ch.screen.want_preview(0, 0);
        }
        crate::log("Twaterama: left");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bigger_picture_is_the_quality_s_height_16_to_9() {
        assert_eq!(big(Quality { height: 720, fps: 60 }), (1280, 720));
        assert_eq!(big(Quality { height: 1080, fps: 60 }), (1920, 1080));
        assert_eq!(big(Quality { height: 160, fps: 30 }), (640, 360));
        assert_eq!(big(Quality { height: 2160, fps: 60 }), (3840, 2160));
    }

    /// An EDID's first 128 bytes, with its own mode's size `mm` (none: no timing) and the base block's `cm`.
    fn edid(mm: Option<(u32, u32)>, cm: (u8, u8)) -> Vec<u8> {
        let mut e = vec![0u8; 128];
        e[..8].copy_from_slice(&[0, 255, 255, 255, 255, 255, 255, 0]);
        (e[21], e[22]) = cm;
        if let Some((wide, tall)) = mm {
            (e[54], e[55]) = (0x02, 0x3A);
            (e[66], e[67], e[68]) = ((wide & 0xFF) as u8, (tall & 0xFF) as u8, (((wide >> 8) << 4) | (tall >> 8)) as u8);
        }
        e
    }

    #[test]
    fn a_display_s_size_is_its_own_mode_s_or_else_its_base_block_s() {
        let across = |e: &[u8]| diagonal_of(e).map(|mm| (mm / 25.4 * 10.0).round() / 10.0);
        assert_eq!(across(&edid(Some((597, 336)), (60, 34))), Some(27.0), "a 27-inch display, in millimetres");
        assert_eq!(across(&edid(None, (60, 34))), Some(27.2), "only in centimetres");
        assert_eq!(across(&edid(Some((310, 174)), (31, 17))), Some(14.0));
        assert_eq!(diagonal_of(&edid(None, (0, 0))), None, "a projector's says none");
        assert_eq!(diagonal_of(&edid(Some((16, 9)), (0, 0))), None, "an aspect ratio given as a size is no display's");
        let mut broken = edid(Some((597, 336)), (60, 34));
        broken[0] = 1;
        assert_eq!(diagonal_of(&broken), None);
        assert_eq!(diagonal_of(&[0, 255, 255]), None);
    }

    #[test]
    fn a_tv_wants_the_lines_it_has_or_the_eye_tells_apart_and_a_little_more() {
        // A 27-inch 1440p display: its pixels are about as fine as the eye tells apart from across it.
        assert_eq!(lines_for(1440.0, (2560.0, 1440.0), Some(685.0)), 1656);
        assert_eq!(lines_for(720.0, (2560.0, 1440.0), Some(685.0)), 828);
        // A 14-inch laptop's: finer than an eye tells apart from half a metre, so fewer than it has.
        assert_eq!(lines_for(1800.0, (2880.0, 1800.0), Some(356.0)), 1492);
        // A 27-inch 4K display's, from across it.
        assert!(lines_for(2160.0, (3840.0, 2160.0), Some(685.0)) < 2160);
        // A display of no size it says: what it has.
        assert_eq!(lines_for(1000.0, (1920.0, 1080.0), None), 1150);
        assert_eq!(lines_for(0.0, (1920.0, 1080.0), Some(600.0)), 0);
    }

    #[test]
    fn twaterama_says_how_tall_each_tv_is() {
        let Some(Heard::Sizes(at, display, tvs)) = sizes("-1920 0 1920 1080 3:540 4:0 x:1 7:1080") else { panic!("not read") };
        assert_eq!((at, display), ((-1920, 0), (1920.0, 1080.0)));
        assert_eq!(tvs, vec![(3, 540.0), (4, 0.0), (7, 1080.0)]);
        assert!(sizes("0 0 1920").is_none());
    }

    #[test]
    fn a_line_too_long_is_skipped_and_one_that_never_ends_is_the_last() {
        let said = format!("focus 3\r\n{}\nview grid\nclosing", "x".repeat(LONGEST + 10));
        let mut from = std::io::BufReader::new(said.as_bytes());
        assert_eq!(next_line(&mut from), Some(Some("focus 3".into())));
        assert_eq!(next_line(&mut from), Some(None), "too long");
        assert_eq!(next_line(&mut from), Some(Some("view grid".into())));
        assert_eq!(next_line(&mut from), Some(Some("closing".into())));
        assert_eq!(next_line(&mut from), None);
        assert_eq!(next_line(&mut std::io::BufReader::new(std::io::repeat(b'y'))), None, "never ends");
    }

    #[test]
    fn only_a_surface_s_handle_is_handed_over_and_only_from_the_studio_or_the_daemon() {
        use windows::Win32::System::Threading::{CreateEventW, GetCurrentProcess};
        let event = unsafe { CreateEventW(None, false, false, None) }.expect("an event");
        assert_eq!(kind_of(event.0 as usize), "Event");
        assert!(surface_to(event.0 as usize, unsafe { GetCurrentProcess() }.0).is_err_and(|e| e.contains("Event")), "closed here all the same");
        assert!(!studio(unsafe { GetCurrentProcess() }), "the tests' own program is no studio, nor started by itself");
    }
}
