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
//! Put away (minimized: its key, another window in front, the hotkey), it goes on: every stream keeps coming, so that there's nothing
//! to wait for when it's back, and the one with the focus is still heard. The sets on the taskbar are seen again, so they're drawn
//! again; and once it's been away for a while (`RESTS`), nobody's looking, so its bigger pictures go, the taskbar's streams go back
//! to what the settings say, and its own come as small as they go, till it's back.
//!
//! What it's told, a line each on its stdin (handles are its own, handed to it):
//!
//!   tv <id> <left> <top> <width> <height> <name>     a TV, its set's place on the screen in pixels, and who it's showing; 0 by 0
//!                                                      for one with no set on the taskbar (a favorite it plays itself), which
//!                                                      comes out of the void, and goes back into it
//!   title <id> <text>                                  what they're playing
//!   name <id> <channel's name>                         it's gone on to another channel
//!   low <id> <handle> [<left> <top> <width> <height> <across> <down> | <across> <down>]   its picture as the set shows it (0: none any
//!                                                      more), and the part of the surface that's its, where every set's picture is on
//!                                                      one, or its shape
//!   high <id> <handle> [<across> <down>]               its bigger picture (0: none any more), and its shape if it isn't 16:9
//!   text <key> <text>                                  what it says in the user's language: `hint`, the note that Tab switches views,
//!                                                      each view's name, by its key (`row`, `grid`, `mosaic`, `float`), `logo`, the
//!                                                      name it shows as it opens, and its bar's `favorites` switch, and its
//!                                                      `minimize` and `leave` keys;
//!                                                      and beside the bar, said again whenever they change: `live`, how many
//!                                                      favorites are live, `traffic`, how fast the players' video is coming, and
//!                                                      `decoding`, how many streams the graphics card decodes and the processor
//!   about <id> <words>                                 what goes on the card for the TwaTV that's been right-clicked, with tabs between: who's
//!                                                      on, the title, what it's filed under, then a label and what's said there by turns;
//!                                                      said again as it changes, until it says the card's gone
//!   favorites <0|1>                                    whether its switch for every live favorite is on: before `open`, and after
//!   open <id> <view>                                   everything's said: open, on that TV, as `row`, `grid`, `mosaic` or `float`;
//!                                                      with the favorites switch on, there may be no TV yet: they come after
//!   gone <id>                                          that TV's gone (its set's off, or it's stopped playing)
//!   place <id> <left> <top> <width> <height>           where that TV's set is on the taskbar now, for going home to and coming out of
//!   minimize                                           be put away, as its own key does
//!   restore [<id>]                                     come back from that, the focus on that TV if one's said
//!   close                                              leave, as Esc does
//!
//! A `tv` after `open` is one that's come on since, which joins them.
//!
//! What it says, a line each, none of them long (`LONGEST`): `focus <id>` when another TV has the focus, `view <view>` when it's
//! seen another way, `sizes <left> <top> <width> <height> <id>:<pixels>...` when the TVs have come to rest (the display they're on,
//! and how tall each is seen), `favorites <0|1>` when its switch for every live favorite is flipped, `about <id> <x> <y>` when a TV's right-clicked, there on the screen
//! (a TV set's own remote comes up there, the TAP's; a TwaTV has a card of its own, `about` above), and `about 0 0 0` once that card's gone, `minimized` as it's put away and
//! `restored` as it comes back, `closing` as it starts to leave, and `note <text>` for the log. It ends once it's left.
//!
//! With that switch on, the sets' thread gives it sets of its own (mod.rs's `own_sets`), as many as there are live favorites no
//! set on the taskbar is showing, up to as many TwaTVs in all as the settings say, `MOST` at most; they play through the same player, and come and go with it.
//!
//! The handles it's handed are only ever DirectComposition surfaces', from the sets' players, the studio or the daemon itself.

use std::collections::HashMap;
use std::os::windows::io::RawHandle;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError, sync_channel};

use windows::core::{HSTRING, w};

use crate::pipes::{Mouth, Quota, clipped, next_line};
use crate::surfaces::{Passer, surface_to};

use super::player::{Player, Quality, Tier, at_least, step_up};
use super::{Feed, Set};

/// Asked for from outside the sets' thread (the hotkey, `pms twaterama`): open it; or if it's open, put it away; or if it's away,
/// have it back.
static ASKED: AtomicBool = AtomicBool::new(false);

/// Twaterama, opened, put away or brought back, by the hotkey or `pms twaterama`: the sets' thread does it, next time it looks.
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

/// `pms twaterama`: asks the daemon to open it, put it away or bring it back. What it opens may come to the front, as what was typed in is.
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
    /// Put away, and back from that.
    Minimized,
    Restored,
    /// Seen another way now, which it opens as next time.
    View(String),
    /// Something for the log.
    Note(String),
    /// Its switch for every live favorite, flipped: on, or off.
    Favorites(bool),
    /// A TV right-clicked, and where on the screen; or none any more (0).
    About(u32, (i32, i32)),
    /// Esc, with a TV set's remote up over it: that goes.
    RemoteOff,
    /// How tall each TV's seen, in pixels, where it's come to rest, on the display that's at the first two (its size, the next).
    Sizes((i32, i32), (f32, f32), Vec<(u32, f32)>),
}

/// How much of what it's said may wait for the sets' thread, and is taken at one look (`tick`): it says a few things a second at most.
/// One that says more waits for its turn: the thread that reads it does, and then it, its pipe full; nothing else. Once nobody's
/// listening any more (`Rama` gone, and with it the process), that thread ends, whatever it was waiting for.
const WAITING: usize = 256;
/// The most lines in the log that are its own to cause, in a minute.
const LINES: u32 = 300;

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
    /// Whose stream it's said to be.
    who: String,
    /// Since when it hasn't been playing, if it hasn't.
    stopped: Option<std::time::Instant>,
    /// The quality its stream's been given for its size, and one it's to have if its new size lasts, since when.
    quality: Quality,
    next: Option<(Quality, std::time::Instant)>,
}

/// How long a TwaTV may stop playing and stay: its stream's asked for again as its quality changes, which takes a moment.
const STOPPED: std::time::Duration = std::time::Duration::from_secs(8);
/// How long one that was asleep has besides, to start again.
const WAKES: std::time::Duration = std::time::Duration::from_secs(30);

/// How long it gets to be gone once it's leaving: its TVs are home in a second or two. One that's still there, over every display and
/// listening to nobody, is ended.
const LEAVES: std::time::Duration = std::time::Duration::from_secs(8);

/// How long it's put away for before its streams are only as good as they need be with nobody looking: long enough that whoever's
/// back from a look at something else finds them as they were.
const RESTS: std::time::Duration = std::time::Duration::from_secs(30);
/// How tall one of its own streams comes then: as small as there is; or the one with the focus, which is still heard, as good as has
/// its sound whole.
const UNSEEN: u32 = 160;
const ONLY_HEARD: u32 = 480;
/// How often it's told where the sets are on the taskbar while it's put away: they move as other windows' buttons come and go.
const PLACES_EVERY: std::time::Duration = std::time::Duration::from_secs(5);

/// Tells the TV's remote `line`. On a thread of its own: it's built the first time it's asked for, and the sets go on meanwhile.
fn remote(line: String) {
    let _ = std::thread::Builder::new().name("remote".into()).spawn(move || {
        if let Err(e) = crate::send(&line).and_then(|said| if said.starts_with("error") { Err(said) } else { Ok(()) }) {
            crate::log(format!("Twaterama: a TV's remote didn't do as it was told: {e}"));
        }
    });
}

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

/// The TVs' sizes where they've come to rest: the corner and the size of the display they're on, and how tall each TV is, by its
/// number, in pixels.
struct Sizes {
    at: (i32, i32),
    display: (f32, f32),
    tvs: Vec<(u32, f32)>,
}

/// How long what's come is averaged over: a stream comes a segment at a time, one every two to four seconds or so.
const TRAFFIC_OVER: std::time::Duration = std::time::Duration::from_secs(8);

/// How fast something that's only ever added to is going up.
#[derive(Default)]
struct Rate(std::collections::VecDeque<(std::time::Instant, u64)>);

impl Rate {
    /// It's `total` now: how much a second that's been, over the last `TRAFFIC_OVER` or as much of it as has been seen. None
    /// till there's been a second of it.
    fn now(&mut self, total: u64, now: std::time::Instant) -> Option<f64> {
        self.0.push_back((now, total));
        while self.0.get(1).is_some_and(|(at, _)| now.duration_since(*at) >= TRAFFIC_OVER) {
            self.0.pop_front();
        }
        let &(since, was) = self.0.front()?;
        let seconds = now.duration_since(since).as_secs_f64();
        (seconds >= 1.0).then(|| total.saturating_sub(was) as f64 / seconds)
    }
}

/// What it shows beside its bar, as last said, how fast the video's coming, and when that was last looked at.
#[derive(Default)]
struct Counts {
    live: String,
    traffic: String,
    decoding: String,
    rate: Rate,
    looked: Option<std::time::Instant>,
}

/// The TwaTV whose card's up: its number, what the card was last told, and when that was looked at.
struct Asked {
    id: u32,
    said: String,
    looked: std::time::Instant,
}
/// How often a card's looked at again.
const ABOUT_EVERY: std::time::Duration = std::time::Duration::from_secs(1);

/// What goes on the card of TwaTV `s`, seen `tall` pixels tall: only what it is, as Twaterama has it, in the user's language.
fn about_words(s: &Set, setup: &super::Setup, tall: Option<u32>) -> String {
    use crate::lang::twatch as t;
    let (quality, why) = s.quality(setup);
    let (title, filed) = s.stream.as_ref().map_or(("", ""), |stream| (stream.title.as_str(), stream.category.as_str()));
    let decoder = match (s.fallback.is_some(), s.on_card) {
        (true, _) => t::ABOUT_BY_WINDOWS.t(),
        (false, Some(true)) => t::ABOUT_BY_CARD.t(),
        (false, Some(false)) => t::ABOUT_BY_PROCESSOR.t(),
        (false, None) => "",
    };
    let size = tall.filter(|tall| *tall > 0).map_or_else(String::new, |tall| format!("{} × {tall}", tall * 16 / 9));
    let words = [
        s.showing.as_deref().unwrap_or(&s.name),
        title,
        filed,
        t::ABOUT_QUALITY.t(),
        &quality,
        "",
        &why,
        t::ABOUT_SIZE.t(),
        &size,
        t::ABOUT_DECODER.t(),
        decoder,
        t::ABOUT_SOUND.t(),
        if s.muted { t::ABOUT_MUTED.t() } else { t::ABOUT_HEARD.t() },
        t::ABOUT_SET.t(),
        if s.rama_only { t::ABOUT_NO_SET.t() } else { &s.name },
    ];
    words.map(|word| one_line(word).replace('\t', " ")).join("\t")
}

pub(super) struct Rama {
    child: pms_spawn::Child,
    to: Mouth,
    heard: Receiver<Heard>,
    /// What it may still have the log say.
    lines: Quota,
    /// Whose card is up, if a TwaTV's is.
    asked: Option<Asked>,
    tvs: Vec<Tv>,
    channels: Vec<Channel>,
    /// What hands it the TV sets' pictures.
    passer: Passer,
    /// The number the next TV to join gets, and which has the focus.
    next: u32,
    focused: Option<u32>,
    /// It's said it's leaving: nothing more joins.
    leaving: bool,
    /// When it said so, or was told to: it's gone soon after (`LEAVES`).
    closing: Option<std::time::Instant>,
    /// Since when it's been put away, if it is; whether that's been for so long that its streams have gone down (`RESTS`); and where
    /// each set on the taskbar was last said to be, and when that was looked at.
    away: Option<std::time::Instant>,
    pub resting: bool,
    /// How its process has been put among the others (`efficiency::put`).
    power_set: Option<u32>,
    placed: HashMap<u32, Place>,
    places_looked: Option<std::time::Instant>,
    /// How far across the display it's on is, in millimetres, where it says, as found for the display at that corner.
    diagonal: Option<((i32, i32), Option<f32>)>,
    /// The TVs' sizes as it last said them.
    sizes: Option<Sizes>,
    counts: Counts,
    /// Each set's sound as it was, to go back to.
    sound: Vec<(String, bool)>,
    pub quality: Quality,
    /// How it's seeing them (`row`, `grid`, `mosaic`, `float`), as it last said.
    pub view: String,
    /// Whether it plays every live favorite it can, the sets' thread giving it sets of its own for those no set on the taskbar is
    /// showing (`[twatch] twaterama_favorites`, and its switch).
    pub favorites: bool,
}

/// The most TwaTVs it can have at once, its own and the taskbar's: as many as the player has slots for. What can't be decoded as it is
/// beside the rest comes smaller (`Said::Crowded`), and with no room for them all then, there are fewer (`player::fits`).
pub const MOST: usize = 32;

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

/// The most the focus alone has a stream go up to: no TV's picture is drawn any bigger (pms-twatch's wall.rs, `MOST_PREVIEW`).
const FOCUS_MOST: u32 = 1080;

/// How tall a rendition a TV's stream is to aim for, of `tiers`: as tall as its size wants, `lines`, and no less than `least`; and
/// if it has the focus, a step more than that, whatever its size, as in a grid or a mosaic of equals it's no bigger than the rest.
fn aim(tiers: &[Tier], lines: u32, least: u32, focused: bool) -> u32 {
    let height = at_least(tiers, lines).max(least);
    if focused { step_up(tiers, height, FOCUS_MOST) } else { height }
}

/// `sizes <left> <top> <width> <height> <id>:<pixels>...`, as Twaterama says it.
fn sizes(rest: &str) -> Option<Heard> {
    let mut words = rest.split_whitespace();
    let mut n = || words.next()?.parse::<f32>().ok();
    let (left, top, wide, tall) = (n()?, n()?, n()?, n()?);
    let tvs = rest.split_whitespace().skip(4).filter_map(|w| w.split_once(':')).filter_map(|(id, px)| Some((id.parse().ok()?, px.parse().ok()?))).collect();
    Some(Heard::Sizes((left as i32, top as i32), (wide, tall), tvs))
}

/// `about <id> <x> <y>`, as Twaterama says it.
fn about(rest: &str) -> Option<Heard> {
    let mut words = rest.split_whitespace();
    let id = words.next()?.parse().ok()?;
    let mut n = || words.next()?.parse::<i32>().ok();
    Some(Heard::About(id, (n()?, n()?)))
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

/// Where a set's picture is on the screen: (left, top, width, height) in pixels.
type Place = (i64, i64, i64, i64);

/// Where each screen's picture is, by name, as the TAP says.
fn places() -> HashMap<String, Place> {
    placed().unwrap_or_else(|e| {
        crate::log(format!("Twaterama: the taskbar didn't say where its sets are ({e}), so they come from its middle"));
        HashMap::new()
    })
}

/// The same, or why it didn't say.
fn placed() -> Result<HashMap<String, Place>, String> {
    let said = crate::send("places")?;
    let place = |line: &str| {
        let mut words = line.splitn(5, ' ');
        let mut n = || words.next()?.parse::<i64>().ok();
        let (left, top, width, height) = (n()?, n()?, n()?, n()?);
        Some((words.next()?.to_string(), (left, top, width, height)))
    };
    Ok(said.lines().filter_map(place).collect())
}

/// Where a set the taskbar didn't place comes from: the middle of the bottom of the main display.
fn nowhere() -> Place {
    use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};
    let (wide, tall) = unsafe { (i64::from(GetSystemMetrics(SM_CXSCREEN)), i64::from(GetSystemMetrics(SM_CYSCREEN))) };
    (wide / 2 - 40, tall - 48, 80, 45)
}

/// Words on one line, as they're said to it.
fn one_line(text: &str) -> String {
    text.replace(['\r', '\n'], " ")
}

/// Hands Twaterama (`to`) `handle`, the surface it presents to, of `player`'s process: what it's called there.
fn from_player(player: &Player, handle: u64, to: RawHandle) -> Result<usize, String> {
    let mine = player.pass(handle, unsafe { windows::Win32::System::Threading::GetCurrentProcess() }.0)?;
    surface_to(mine, to)
}

impl Rama {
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
            // Or holds the view it opened as that many seconds, then leaves, for watching how the streams keep up.
            if let Ok(hold) = std::env::var("PMS_TWATERAMA_HOLD") {
                command = command.args(["--hold", &hold]);
                // And is put away so many seconds in, and back so many after, meanwhile (`<from> <seconds>`).
                if let Some((from, long)) = std::env::var("PMS_TWATERAMA_AWAY").ok().as_deref().and_then(|a| a.split_once(' ')) {
                    command = command.args(["--away", from, long]);
                }
            }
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
        let to = Mouth::new(stdin, "Twaterama")?;
        let (tell, heard) = sync_channel(WAITING);
        std::thread::spawn(move || {
            // A line at a time, each only so long: it's sandboxed, and what it says is only believed so far.
            let mut stdout = std::io::BufReader::new(stdout);
            while let Some(line) = next_line(&mut stdout) {
                let Some(line) = line else { continue };
                let (word, rest) = line.split_once(' ').unwrap_or((&line, ""));
                let said = match word {
                    "focus" => rest.trim().parse().ok().map(Heard::Focus),
                    "closing" => Some(Heard::Closing),
                    "minimized" => Some(Heard::Minimized),
                    "restored" => Some(Heard::Restored),
                    "view" => Some(Heard::View(rest.trim().to_string())),
                    "note" => Some(Heard::Note(rest.to_string())),
                    "sizes" => sizes(rest),
                    "about" => about(rest),
                    "remote-off" => Some(Heard::RemoteOff),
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
        let mut rama = Rama { child, to, heard, lines: Quota::new("Twaterama: its lines in the log", LINES, std::time::Duration::from_secs(60)), asked: None, tvs: Vec::new(), channels: Vec::new(), passer: Passer::default(), next: 0, focused: None, leaving: false, closing: None, away: None, resting: false, power_set: None, placed: HashMap::new(), places_looked: None, diagonal: None, sizes: None, counts: Counts::default(), sound: sets.iter().map(|s| (s.name.clone(), s.muted)).collect(), quality, view: view.to_string(), favorites };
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
        for (key, text) in [("hint", t::TWATERAMA_HINT), ("row", t::TWATERAMA_ROW), ("grid", t::TWATERAMA_GRID), ("mosaic", t::TWATERAMA_MOSAIC), ("float", t::TWATERAMA_FLOAT), ("logo", t::TWATERAMA_LOGO), ("favorites", t::TWATERAMA_FAVORITES), ("minimize", t::TWATERAMA_MINIMIZE), ("leave", t::TWATERAMA_LEAVE)] {
            rama.say(&format!("text {key} {}", one_line(text.t())));
        }
        rama.say(&format!("favorites {}", u8::from(favorites)));
        let focus = first.and_then(|f| rama.tvs.iter().find(|t| t.name == f).map(|t| t.id).or_else(|| rama.channels.iter().find(|c| c.name == f).map(|c| c.id))).unwrap_or(0);
        rama.say(&format!("open {focus} {}", one_line(view)));
        rama.focus(sets, focus);
        Ok(rama)
    }

    /// TwaTV `s` goes in: said where it is and who it's showing, and its player asked for a bigger picture.
    fn join_twatv(&mut self, s: &mut Set, places: &HashMap<String, Place>) {
        let id = self.next;
        self.next += 1;
        // One of its own has no set on the taskbar to come out of: it comes out of the void (0 by 0).
        let (left, top, width, height) = if s.rama_only { (0, 0, 0, 0) } else { places.get(&s.name).copied().unwrap_or_else(nowhere) };
        let who = s.showing.clone().unwrap_or_else(|| s.name.clone());
        self.say(&format!("tv {id} {left} {top} {width} {height} {}", one_line(&who)));
        self.tvs.push(Tv { name: s.name.clone(), id, low: (0, 0), high: (0, 0), title: String::new(), who, stopped: None, quality: self.quality, next: None });
        self.placed.insert(id, (left, top, width, height));
        self.fit(s, id, self.quality);
        // Its sound as it was, to go back to, if it wasn't there when it opened; and off, unless it has the focus.
        if !self.sound.iter().any(|(n, _)| *n == s.name) {
            self.sound.push((s.name.clone(), s.muted));
        }
        // (Put away, it's heard or not as its remote has it.)
        if self.focused.is_some() && self.away.is_none() {
            s.mute(self.focused != Some(id));
        }
    }

    /// What it needs now of TwaTV `s`, its number `id`, which plays at `quality` in it: a bigger picture, and a stream as good as that;
    /// or, put away for long enough, neither.
    fn fit(&self, s: &mut Set, id: u32, quality: Quality) {
        // One of its own has no picture on the taskbar to be seen.
        s.covered = self.away.is_none() || s.rama_only;
        s.big = (!self.resting).then(|| big(quality));
        s.rama_best = (!self.resting).then_some(quality);
        s.unseen = (self.resting && s.rama_only).then_some(if self.focused == Some(id) { ONLY_HEARD } else { UNSEEN });
    }

    /// The same, of every TwaTV in it.
    fn fit_all(&self, sets: &mut [Set]) {
        for tv in &self.tvs {
            if let Some(s) = sets.iter_mut().find(|s| s.name == tv.name) {
                self.fit(s, tv.id, tv.quality);
            }
        }
    }

    /// How good one of its own sets' streams is to start, and how small if nobody's to see it (`Set::unseen`): as it'd be told to be once
    /// it's in.
    pub(super) fn starts(&self) -> (Option<Quality>, Option<u32>) {
        if self.resting { (None, Some(UNSEEN)) } else { (Some(self.quality), None) }
    }

    /// The TV's set called `name` goes in: said where it is and what channel it's on (and which set it is, of `several`), and its
    /// channel's feed asked for.
    fn join_channel(&mut self, name: String, screen: pms_screen::Screen, places: &HashMap<String, Place>, several: bool) {
        let id = self.next;
        self.next += 1;
        let (left, top, width, height) = places.get(&name).copied().unwrap_or_else(nowhere);
        self.placed.insert(id, (left, top, width, height));
        self.say(&format!("tv {id} {left} {top} {width} {height} {}", one_line(&crate::tv::channel_name(screen.status().channel))));
        if several {
            self.say(&format!("title {id} {}", one_line(&name)));
        }
        if !self.resting {
            screen.want_preview(FEED.0, FEED.1);
            screen.watch();
        }
        self.channels.push(Channel { name, id, shape: (width, height), screen, low: 0, high: 0 });
    }

    /// The sets as they are now: those that have gone off or stopped playing (a TwaTV after a moment's grace) go, and those that
    /// have come on join, from the TV's sets `screens` too (of `several` sets).
    fn follow(&mut self, sets: &mut [Set], screens: &[(String, pms_screen::Screen)], several: bool) {
        if self.leaving {
            return;
        }
        let now = std::time::Instant::now();
        // One that's gone on to somebody else is said to be theirs, and is heard, or isn't, as the focus has it.
        let mut others = Vec::new();
        for tv in &mut self.tvs {
            let Some(s) = sets.iter_mut().find(|s| s.name == tv.name) else { continue };
            if let Some(who) = s.showing.as_ref().filter(|who| **who != tv.who) {
                tv.who.clone_from(who);
                others.push(format!("name {} {}", tv.id, one_line(who)));
                if self.focused.is_some() && self.away.is_none() {
                    s.mute(self.focused != Some(tv.id));
                }
            }
        }
        for line in others {
            self.say(&line);
        }
        let mut gone = Vec::new();
        for tv in &mut self.tvs {
            match sets.iter().find(|s| s.name == tv.name) {
                Some(s) if s.on && !s.hidden => {
                    if playing(s) {
                        tv.stopped = None;
                    } else if s.asleep {
                        tv.stopped = Some(now + WAKES);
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
            self.placed.remove(&id);
            if let Some(at) = self.tvs.iter().position(|t| t.id == id) {
                let tv = self.tvs.remove(at);
                if let Some(s) = sets.iter_mut().find(|s| s.name == tv.name) {
                    s.big = None;
                    s.covered = false;
                    // One of its own is still to come in at its quality, as it was found to (`own_sets`), should it play again.
                    (s.rama_best, s.unseen) = if s.rama_only { self.starts() } else { (None, None) };
                    // (Its sound stays as it is, for it may play again in here: it's as it was once Twaterama's left, `sound_back`.)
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
        self.to.say(format!("{line}\n"));
    }

    /// Whether it's to have every live favorite now, as it's switched. Its own sets stay while it leaves, still playing as they go
    /// back into the void, and go once it's ended.
    pub(super) fn wants_favorites(&self) -> bool {
        self.favorites
    }

    /// Which TwaTV has the focus, if one does: not one of the TV's sets.
    pub(super) fn with_the_focus(&self) -> Option<&str> {
        self.tvs.iter().find(|t| self.focused == Some(t.id)).map(|t| t.name.as_str())
    }

    /// Whether it's put away.
    pub(super) fn is_away(&self) -> bool {
        self.away.is_some()
    }

    /// Puts it away, as its own key does.
    pub(super) fn put_away(&mut self) {
        self.say("minimize");
    }

    /// Has it back from that, the focus on the set called `first`, if it's one of those in it.
    pub(super) fn bring_back(&mut self, first: Option<&str>) {
        self.tell_places();
        // Whatever asked for it (a click on the taskbar, the hotkey) may come to the front, and so it may, with its window.
        let _ = unsafe { windows::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(self.child.id()) };
        let id = first.and_then(|f| self.tvs.iter().find(|t| t.name == f).map(|t| t.id).or_else(|| self.channels.iter().find(|c| c.name == f).map(|c| c.id)));
        self.say(&id.map_or("restore".to_string(), |id| format!("restore {id}")));
    }

    /// Says where each TV's set is on the taskbar now, where it's moved.
    fn tell_places(&mut self) {
        self.places_looked = Some(std::time::Instant::now());
        // Nothing's said of why it doesn't say (Explorer's just started again, say): they were somewhere a moment ago.
        let Ok(now) = placed() else { return };
        let names = self.tvs.iter().map(|t| (t.id, &t.name)).chain(self.channels.iter().map(|c| (c.id, &c.name)));
        let moved: Vec<(u32, Place)> = names.filter_map(|(id, name)| now.get(name).map(|at| (id, *at))).filter(|(id, at)| self.placed.get(id) != Some(at)).collect();
        for (id, at) in moved {
            self.placed.insert(id, at);
            self.say(&format!("place {id} {} {} {} {}", at.0, at.1, at.2, at.3));
        }
    }

    /// It's been put away: the taskbar's sets are seen again, and everything goes on.
    fn is_put_away(&mut self, sets: &mut [Set]) {
        self.away = Some(std::time::Instant::now());
        self.fit_all(sets);
        self.tell_places();
        if self.lines.another() {
            crate::log("Twaterama: put away: its streams go on");
        }
    }

    /// It's back: as it was, and the one with the focus heard again, alone.
    fn is_back(&mut self, sets: &mut [Set]) {
        let Some(since) = self.away.take() else { return };
        self.resting = false;
        // It's in front, so nothing else is: it isn't waited for till that's next looked at.
        crate::pressure::told(crate::others::Way::Clear);
        for tv in &mut self.tvs {
            tv.next = None;
        }
        self.fit_all(sets);
        if let Some(id) = self.focused {
            self.focus(sets, id);
        }
        if self.lines.another() {
            crate::log(format!("Twaterama: back, after {:.0} s put away", since.elapsed().as_secs_f32()));
        }
    }

    /// While it's put away: where the sets are, now and then, and once it's been a while, no more of each stream than it needs.
    fn while_away(&mut self, sets: &mut [Set]) {
        let Some(since) = self.away else { return };
        if self.places_looked.is_none_or(|at| at.elapsed() >= PLACES_EVERY) {
            self.tell_places();
        }
        if !self.resting && since.elapsed() >= RESTS {
            self.resting = true;
            self.fit_all(sets);
            // (Not a window of its own's, as in `end`.)
            for ch in self.channels.iter().filter(|ch| !ch.screen.windowed_within(1_000)) {
                ch.screen.want_preview(0, 0);
            }
            if self.lines.another() {
                crate::log(format!("Twaterama: put away for {} s: its streams come smaller till it's back", RESTS.as_secs()));
            }
        }
    }

    /// A set's sound was switched on its remote while it's put away: as the sets are now is how they're to be once it's left.
    pub(super) fn sound_switched(&mut self, sets: &[Set]) {
        if self.away.is_some() {
            for (name, muted) in &mut self.sound {
                if let Some(s) = sets.iter().find(|s| s.name == *name) {
                    *muted = s.muted;
                }
            }
        }
    }

    /// Leaves, as Esc does.
    pub(super) fn close(&mut self) {
        self.closing.get_or_insert_with(std::time::Instant::now);
        self.say("close");
    }

    /// Whether there's nothing in it, and it isn't leaving already.
    pub(super) fn empty(&self) -> bool {
        self.tvs.is_empty() && self.channels.is_empty() && self.closing.is_none()
    }

    /// TV `id`'s been right-clicked, at `x` and `y` on the screen: a TV set's remote comes up there, and a TwaTV's card is told what to say, till
    /// it's gone (`id` 0).
    fn asked_about(&mut self, sets: &[Set], setup: &super::Setup, id: u32, (x, y): (i32, i32)) {
        self.asked = None;
        if let Some(ch) = self.channels.iter().find(|c| c.id == id) {
            remote(format!("remote at {x} {y} {}", pms_tap::ipc::quote(&ch.name)));
        } else if self.tvs.iter().any(|t| t.id == id) {
            self.asked = Some(Asked { id, said: String::new(), looked: std::time::Instant::now() });
            self.tell_about(sets, setup);
        }
    }

    /// What the card that's up says, if that's changed.
    fn tell_about(&mut self, sets: &[Set], setup: &super::Setup) {
        let Some(asked) = &mut self.asked else { return };
        asked.looked = std::time::Instant::now();
        let id = asked.id;
        let Some(s) = self.tvs.iter().find(|t| t.id == id).and_then(|tv| sets.iter().find(|s| s.name == tv.name)) else { return };
        let tall = self.sizes.as_ref().and_then(|z| z.tvs.iter().find(|(n, _)| *n == id)).map(|(_, tall)| (*tall as u32).min(1 << 14));
        let words = about_words(s, setup, tall);
        if words != asked.said {
            asked.said.clone_from(&words);
            self.say(&format!("about {id} {words}"));
        }
    }

    /// How many favorites are live, `live` of `all`, how fast every player's video is coming, and what's decoding it, said once a
    /// second at most, and only when they've changed.
    fn count(&mut self, live: usize, all: usize) {
        let now = std::time::Instant::now();
        if self.leaving || self.away.is_some() || self.counts.looked.is_some_and(|at| now.duration_since(at).as_secs_f32() < 1.0) {
            return;
        }
        self.counts.looked = Some(now);
        use crate::lang::twatch as t;
        // With no favorites there's nothing to count.
        let text = if all == 0 { String::new() } else { one_line(&t::TWATERAMA_LIVE.with(&[("n", &live), ("all", &all)])) };
        if text != self.counts.live {
            self.say(&format!("text live {text}"));
            self.counts.live = text;
        }
        let a_second = self.counts.rate.now(super::player::traffic(), now).unwrap_or(0.0);
        let text = one_line(&t::TWATERAMA_TRAFFIC.with(&[("n", &format!("{:.1}", a_second / (1024.0 * 1024.0)))]));
        if text != self.counts.traffic {
            self.say(&format!("text traffic {text}"));
            self.counts.traffic = text;
        }
        let (card, processor) = super::player::decoding();
        let text = if card + processor == 0 { String::new() } else { one_line(&t::TWATERAMA_DECODING.with(&[("card", &card), ("processor", &processor)])) };
        if text != self.counts.decoding {
            self.say(&format!("text decoding {text}"));
            self.counts.decoding = text;
        }
    }

    /// What it's said, and what's new of the sets for it, `live` of the `all` favorites live. False once it's ended: what it
    /// changed is put back (`end`).
    pub(super) fn tick(&mut self, sets: &mut [Set], setup: &super::Setup, screens: &[(String, pms_screen::Screen)], several: bool, (live, all): (usize, usize)) -> bool {
        for _ in 0..WAITING {
            match self.heard.try_recv() {
                // Once it's leaving, each set's sound has gone back to what it was (`sound_back`), and stays so.
                Ok(Heard::Focus(id)) => {
                    // Put away, it's only who'll be heard once it's back: nobody new starts talking out of nowhere.
                    if self.away.is_some() {
                        self.focused = Some(id);
                    } else if !self.leaving {
                        self.focus(sets, id);
                    }
                }
                Ok(Heard::Closing) => {
                    self.leaving = true;
                    self.closing.get_or_insert_with(std::time::Instant::now);
                    self.sound_back(sets);
                    // Their pictures on the taskbar will be seen again in a moment.
                    for s in sets.iter_mut() {
                        s.covered = false;
                    }
                }
                Ok(Heard::Minimized) if !self.leaving => self.is_put_away(sets),
                Ok(Heard::Restored) => self.is_back(sets),
                Ok(Heard::Minimized) => {}
                Ok(Heard::View(view)) => self.view = view,
                Ok(Heard::Favorites(on)) => {
                    if self.lines.another() {
                        crate::log(format!("Twaterama: every live favorite {}", if on { "in" } else { "out, but those on the taskbar" }));
                    }
                    self.favorites = on;
                }
                Ok(Heard::Note(note)) if self.lines.another() => crate::log(format!("Twaterama: it says: {}", clipped(&note, 500))),
                Ok(Heard::Note(_)) => {}
                Ok(Heard::About(id, at)) => self.asked_about(sets, setup, id, at),
                Ok(Heard::RemoteOff) => remote("remote hide".into()),
                Ok(Heard::Sizes(at, display, tvs)) => self.sizes = Some(Sizes { at, display, tvs }),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return false,
            }
        }
        if self.to.stuck() {
            crate::log("Twaterama: it's stopped reading what it's told: ended");
            return false;
        }
        // (Filming, it finishes the film first, however long that takes.)
        if self.closing.is_some_and(|since| since.elapsed() > LEAVES) && std::env::var_os("PMS_TWATERAMA_FILM").is_none() {
            crate::log(format!("Twaterama: still there {} s after it was to leave: ended", LEAVES.as_secs()));
            return false;
        }
        // On screen it's what's being watched, so not in efficiency mode; and behind other programs while they want the PC.
        let power = crate::efficiency::behind(if self.resting { crate::efficiency::flags(crate::efficiency::Part::Twatch) } else { pms_spawn::power::WINDOWS });
        if self.power_set != Some(power) && crate::efficiency::put(&self.child, power) {
            self.power_set = Some(power);
        }
        self.count(live, all);
        if self.asked.as_ref().is_some_and(|a| a.looked.elapsed() >= ABOUT_EVERY) {
            self.tell_about(sets, setup);
        }
        self.follow(sets, screens, several);
        if self.away.is_some() {
            self.while_away(sets);
        } else {
            self.sized(sets);
            self.qualities(sets);
        }
        self.hand(sets);
        true
    }

    /// Each TwaTV's stream is to be as good as it needs at the size it last came to rest at (`lines_for`), at least as good as
    /// Twaterama's quality, and better with the focus on it (`aim`), if that lasts. Looked at each time, as the focus moves with
    /// no TV changing size, and what a stream comes in is known only once it's been asked for.
    fn sized(&mut self, sets: &[Set]) {
        let Some(&Sizes { at, display, ref tvs }) = self.sizes.as_ref() else { return };
        if self.diagonal.is_none_or(|(was, _)| was != at) {
            let found = diagonal_at(at);
            if self.lines.another() {
                crate::log(format!("Twaterama: its display is {}", found.map_or("of no size it says".to_string(), |mm| format!("{:.0} inches across", mm / 25.4))));
            }
            self.diagonal = Some((at, found));
        }
        let diagonal = self.diagonal.and_then(|(_, d)| d);
        let now = std::time::Instant::now();
        for &(id, tall) in tvs {
            let focused = self.focused == Some(id);
            let Some(tv) = self.tvs.iter_mut().find(|t| t.id == id) else { continue };
            let tiers = sets.iter().find(|s| s.name == tv.name).and_then(|s| s.pace.as_ref()).map_or(&[][..], |p| &p.tiers[..]);
            let height = aim(tiers, lines_for(tall, display, diagonal), self.quality.height, focused);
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
            crate::log(format!("Twaterama: {} plays up to {}p{}{}", tv.name, wanted.height, wanted.fps, if self.focused == Some(tv.id) { ", with the focus on it" } else { " for its size" }));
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
                    if self.lines.another() {
                        crate::log(format!("Twaterama: {}'s picture couldn't be handed over: {e}", tv.name));
                    }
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
                    if self.lines.another() {
                        crate::log(format!("Twaterama: {}'s bigger picture couldn't be handed over: {e}", tv.name));
                    }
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
            if !self.resting {
                ch.screen.want_preview(FEED.0, FEED.1);
                ch.screen.watch();
            }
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
            let theirs = if handle == 0 { Ok(0) } else { self.passer.pass(from, handle, self.child.handle()) }.unwrap_or_else(|e| {
                if self.lines.another() {
                    crate::log(format!("Twaterama: a TV set's picture couldn't be handed over: {e}"));
                }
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
            s.covered = false;
            (s.rama_best, s.unseen) = (None, None);
        }
        // (Not one with a window of its own, crate::pimper's, which may be asking for it too: left as it is, it goes by itself, 3 s after
        // the last look.)
        for ch in self.channels.iter().filter(|ch| !ch.screen.windowed_within(1_000)) {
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

    #[test]
    fn a_right_click_says_which_tv_and_where() {
        let read = |rest: &str| match about(rest) {
            Some(Heard::About(id, at)) => Some((id, at)),
            _ => None,
        };
        assert_eq!(read("7 -1200 340"), Some((7, (-1200, 340))), "a display on the left of the first");
        assert_eq!(read("0 0 0"), Some((0, (0, 0))), "the card's gone");
        assert_eq!((read("7 12"), read("x 1 2"), read("")), (None, None, None));
    }

    #[test]
    fn how_fast_the_video_comes_is_over_the_last_few_seconds() {
        let began = std::time::Instant::now();
        let at = |s: u64| began + std::time::Duration::from_secs(s);
        let mut rate = Rate::default();
        assert_eq!(rate.now(5000, at(0)), None, "what came before it opened isn't counted");
        assert_eq!(rate.now(5300, at(1)), Some(300.0));
        // A segment every four seconds, 4000 bytes of it: 1000 a second, however long it's gone on, and never none between two.
        let mut rate = Rate::default();
        let seen: Vec<f64> = (0..60).filter_map(|s| rate.now(s / 4 * 4000, at(s))).skip(8).collect();
        assert!(seen.iter().all(|r| (r - 1000.0).abs() < 1.0), "{seen:?}");
        // And nothing, once it's stopped coming for as long as it looks back.
        assert_eq!((60..70).filter_map(|s| rate.now(14 * 4000, at(s))).next_back(), Some(0.0));
    }

    #[test]
    fn the_focused_tv_s_stream_aims_higher_than_the_others_however_big_they_are() {
        let tiers: Vec<Tier> = [(230_000, 160, 30), (1_400_000, 480, 30), (3_400_000, 720, 60), (6_000_000, 1080, 60), (9_000_000, 1440, 60)].map(|(bandwidth, height, fps)| Tier { bandwidth, height, fps }).to_vec();
        // Small, as in a grid: 720 for the rest, and a step up for it, with its renditions known or not yet.
        assert_eq!((aim(&tiers, 400, 720, false), aim(&tiers, 400, 720, true)), (720, 1080));
        assert_eq!((aim(&[], 400, 720, false), aim(&[], 400, 720, true)), (720, 936));
        // As big as gets it 1080 already: that's as big as any's drawn. And bigger, for a size that wants it, all the same.
        assert_eq!((aim(&tiers, 1000, 720, true), aim(&tiers, 1300, 720, true)), (1080, 1440));
        // One that comes no better than the rest is left at its best.
        assert_eq!((aim(&tiers[..3], 400, 720, true), aim(&tiers[..2], 400, 720, true)), (720, 720));
        assert_eq!(aim(&tiers[..1], 400, 160, true), 160);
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
}
