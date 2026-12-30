//! A live picture for the taskbar, in the manner of WindowMaker's dockapps: a program draws frames, and a `screen` meter
//! shows them. The frames cross between processes in a block of shared memory, so that what draws them can't take Explorer
//! down with it, and so that a licence of its own stays its own.
//!
//! Three slots: frame `n` lies in slot `n % 3`. The writer fills the next slot and only then moves `seq` on, so a reader
//! always finds a finished frame, and neither ever waits for the other. An event says there's a new frame, and another, the other
//! way, that the reader's clicked or pressed something, so that a writer with nothing to draw can rest until then. No system call
//! is needed to read one, and at taskbar size a frame is a few KB. The reader says what size it wants in the header; the
//! writer draws that size, so nothing is scaled on Explorer's UI thread.
//!
//! Pixels are BGRA, premultiplied, top row first: what a `WriteableBitmap` holds.

mod logo;

pub use logo::{LOGO_BLUE, LOGO_NAME, logo};

use std::sync::atomic::{AtomicI32, AtomicU8, AtomicU32, AtomicU64, Ordering};

use windows::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE, WAIT_OBJECT_0};
use windows::Win32::System::Memory::{CreateFileMappingW, FILE_MAP_ALL_ACCESS, MEMORY_MAPPED_VIEW_ADDRESS, MapViewOfFile, OpenFileMappingW, PAGE_READWRITE, UnmapViewOfFile};
use windows::Win32::System::Threading::{CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, CreateEventW, CreateWaitableTimerExW, INFINITE, SetEvent, SetWaitableTimer, TIMER_ALL_ACCESS, WaitForMultipleObjects, WaitForSingleObject};
use windows_core::{HSTRING, PCWSTR};

/// The biggest frame, either way: a taskbar at 350% is about 170 pixels tall.
pub const MAX_SIDE: u32 = 256;
/// What the Twatch TV player (pms-twatch) says it is to the servers it fetches playlists and video from, its User-Agent: here,
/// where both it and the settings' Network page, which says so, can read it. It's what the library it fetches with said by
/// itself when the page first said so (ureq's name and version), kept as it was.
pub const PLAYER_AGENT: &str = "ureq/3.5.2";
const SLOTS: usize = 3;
const SLOT_BYTES: usize = (MAX_SIDE * MAX_SIDE * 4) as usize;
const PIXELS_AT: usize = 4096;
const BYTES: usize = PIXELS_AT + SLOTS * SLOT_BYTES;
const MAGIC: u32 = u32::from_le_bytes(*b"PMSA");
/// As much as a screen can say about itself, in the room before the pixels.
const INFO_BYTES: usize = 3072;

#[repr(C)]
struct Header {
    magic: AtomicU32,
    /// How many frames are finished.
    seq: AtomicU64,
    /// What the reader would like, in pixels.
    wanted: [AtomicU32; 2],
    /// Each slot's frame, in pixels.
    sizes: [[AtomicU32; 2]; SLOTS],
    /// How many times the screen has been clicked.
    clicks: AtomicU32,
    /// The process drawing it, for the reader to let it come to the foreground.
    writer: AtomicU32,
    /// Another that may need to, the game behind a TV.
    also: AtomicU32,
    /// How many times each button (`Button`) has been pressed.
    presses: [AtomicU32; 32],
    /// What's on, as `Status` packs it, for whatever shows the buttons.
    status: AtomicU32,
    /// When a reader last looked, in milliseconds since 1970: a game with nobody watching can rest.
    watched: AtomicU64,
    /// A channel asked for from the list, until the TV has taken it.
    wanted_channel: AtomicU32,
    /// Live video that goes to the screen straight from the GPU, not through these frames (`offer_surface`): which offer this
    /// is (0, none yet), the process that has the surface, and its handle there (0: there's none now).
    surface_offer: AtomicU64,
    surface_from: AtomicU32,
    surface: AtomicU64,
    /// The part of the surface that's this screen's (`Part`); all zeros, the whole of it.
    surface_part: [AtomicU32; 6],
    /// A bigger picture of what's playing, for the screen's remote to show while it's up: the size the reader wants it, in
    /// pixels (zeros: none), and the surface the writer offers for it, as `surface` is offered (`offer_preview`).
    preview_wanted: [AtomicU32; 2],
    preview_offer: AtomicU64,
    preview_from: AtomicU32,
    preview: AtomicU64,
    /// The reader's answer: the last offer it's showing, and the last it couldn't.
    surface_shown: AtomicU64,
    surface_refused: AtomicU64,
    /// How long `info` is, and what the writer has to say, for whatever shows the buttons.
    info_len: AtomicU32,
    info: [AtomicU8; INFO_BYTES],
    /// The writer's own picture, at its own size, as a capture of what it puts out would have it (`publish_own`): only on a
    /// screen made with room for it (`create_with_own`), which says how much (bytes a slot, 0 none). When a reader last asked
    /// for it (ms since 1970); whether the writer's putting out anything at all; how many it's put up; and each slot's width,
    /// height and shape (how many times as wide as it's tall it's to be seen, an f32's bits).
    own_room: AtomicU32,
    own_on: AtomicU32,
    own_wanted: AtomicU64,
    own_seq: AtomicU64,
    own_sizes: [[AtomicU32; 3]; SLOTS],
    /// A signal picked from the Media Pimper card's View menu (`ask_signal`), plus one, until the feed's taken it: nought, none.
    signal_asked: AtomicU32,
    /// How far the Media Pimper card's picture has been dragged across and down, in pixels, and its wheel turned, since the writer
    /// last took them (`look`); and how far it's been dragged with the other button held (`slide`).
    look: [AtomicI32; 5],
    /// The Media Pimper in a window of its own, rather than a card beside the remote: when whoever keeps the window last said there
    /// is one (`in_a_window`, ms since 1970), and where on the screen the card was as it was asked for (`card_at`).
    windowed: AtomicU64,
    card_at: [AtomicI32; 2],
}

// The header has to fit in the room before the pixels.
const _: () = assert!(size_of::<Header>() <= PIXELS_AT);

/// The biggest of a writer's own pictures (`publish_own`), in pixels: a console's game's, or a capture of its 480 lines.
pub const OWN_MOST: (usize, usize) = (640, 480);
const OWN_SLOT_BYTES: usize = OWN_MOST.0 * OWN_MOST.1 * 4;

/// Whether a picture of `across` by `down` pixels goes in `room` bytes, whatever the sizes: the other end may have written them.
fn fits(across: usize, down: usize, room: usize) -> bool {
    across.saturating_mul(down).saturating_mul(4) <= room
}

/// A screen's part of a surface that several screens' video is on (`offer_surface_part`), in the surface's pixels: where it
/// is, how big, and how big the whole surface is.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Part {
    pub left: u32,
    pub top: u32,
    pub width: u32,
    pub height: u32,
    pub across: u32,
    pub down: u32,
}

impl Part {
    /// Whether it's a part of anything: it has a size, and it's inside the surface.
    pub fn is_one(&self) -> bool {
        let inside = |from: u32, long: u32, whole: u32| long > 0 && from.checked_add(long).is_some_and(|end| end <= whole);
        inside(self.left, self.width, self.across) && inside(self.top, self.height, self.down)
    }
}

/// The buttons on a screen's remote.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Button {
    ChannelUp,
    ChannelDown,
    /// Smart-o-Matic, on or off: the set wanders the channels by itself.
    Shuffle,
    TvPower,
    GamePower,
    /// Straight to the console's channel.
    GameChannel,
    /// Sound on or off, on a set that has any.
    Mute,
    /// One more set on the taskbar.
    AddTv,
    /// A Twatch TV goes by your favorites.
    Follow,
    /// It stays on this channel until that ends.
    Stay,
    /// It's only ever this channel.
    Only,
    /// The highest quality for every Twatch TV.
    QualityUp,
    QualityDown,
    /// This TV goes from the taskbar.
    NukeTv,
    /// How loud every Twatch TV is.
    VolumeUp,
    VolumeDown,
    /// Another channel for the favorites: the settings, where they're kept.
    AddFavorite,
    /// The console's video mode: how big a picture it puts out.
    Video480,
    Video720,
    Video1080,
    /// The console, switched on or off: said to the console's own screen, by whatever looks after it.
    ConsoleOn,
    ConsoleOff,
    /// Another game in the console: the next of those there are, or the one before.
    GameNext,
    GamePrev,
    /// Said to the console's own screen: the game it's to play has changed, and its screen's `info` says to which.
    ConsoleGame,
    /// One more, or one fewer, of the Twatch TVs that may come by themselves: said to the button beside the sets that switches
    /// those on and off.
    MoreSets,
    FewerSets,
    /// ATTRACT, on or off: the console going round its games by itself while nobody plays (the PIMPBOX card's key).
    Attract,
    /// THC's box crashes now, if it's up: the crash key on THC's card beside the remote (FLIP BITS IN ...).
    Crash,
    /// Twaterama: every TV flown out of the taskbar to be watched big, this one first (a Twatch TV's remote, or a double click
    /// on one).
    Twaterama,
    /// What a Twatch TV's showing, on Twitch, in the browser.
    TwitchPage,
    /// The Media Pimper, in a window of its own that stays: its card's pin.
    PimperWindow,
}

/// The channels there are, and what a remote calls them.
pub const CHANNELS: [(u32, &str); 10] = [(1, "PH1"), (2, "TEST CARD"), (3, "CRAB"), (4, "STATIC"), (5, "THC"), (ISS_CHANNEL, "NUMBER ONE"), (SHOP_CHANNEL, "H$N"), (GAME_CHANNEL, "PIMPBOX"), (401, "P&D"), (1295, "MIDNIGHT")];
/// The console's channel. It was 6, until Number One came.
pub const GAME_CHANNEL: u32 = 304;
/// Number One: the ISS's urine tank.
pub const ISS_CHANNEL: u32 = 37;
/// H$N, the shopping channel.
pub const SHOP_CHANNEL: u32 = 99;
/// Asked for as a channel (`tune`), one of Number One's bumps: on its channel, now. This, plus which (as the daemon's
/// `iss::bumps::Kind::ALL` has them); or `BUMP_ANY`, the next of all of them.
pub const BUMP: u32 = 0x4000_0000;
pub const BUMP_ANY: u32 = BUMP + 0xFFFF;
/// Asked for as a channel (`tune`), a pick from the PIMPBOX card's drop-downs (`Pick`): from `PICK_PROGRAM` up, its PROGRAM
/// list's; from `PICK_GAME` up, its GAME list's. Below `BUMP`, and far above any channel.
pub const PICK_PROGRAM: u32 = 0x2000_0000;
pub const PICK_GAME: u32 = 0x2100_0000;
const PICK_END: u32 = 0x2200_0000;
/// Asked for as a channel (`tune`), one of Number One's card's keys for the skate park and how it's seen (`Control`): this, plus
/// which. Above the picks, below `BUMP`.
pub const SKATE: u32 = PICK_END;
const SKATE_END: u32 = 0x2300_0000;
/// Asked for as a channel (`tune`), the tank doing something as if the station had (`Pretend`): this, plus which. Above the
/// skate park's keys, below `BUMP`.
pub const PRETEND: u32 = SKATE_END;
const PRETEND_END: u32 = PRETEND + 0x100;
/// Asked for as a channel (`tune`), one of Number One's card's keys for its sky and its light (`SkyKey`): this, plus which. Above
/// the pretending, below `BUMP`.
pub const SKY: u32 = PRETEND_END;
const SKY_END: u32 = SKY + 0x100;
/// Asked for as a channel (`tune`), one of channel 1's keys for whatever's playing the music (`Deck`): this, plus which. Above the
/// sky's, below `BUMP`.
pub const DECK: u32 = SKY_END;
const DECK_END: u32 = DECK + 0x100;
/// Asked for as a channel (`tune`), one of the microwave's keys (`OvenKey`): this, plus which. Above channel 1's, below `BUMP`.
pub const OVEN: u32 = DECK_END;
const OVEN_END: u32 = OVEN + 0x100;
/// Asked for as a channel (`tune`), one of the shopping channel's keys (`Till`): this, plus which. Above the microwave's, below `BUMP`.
pub const TILL: u32 = OVEN_END;
const TILL_END: u32 = TILL + 0x100;
/// How long each of the microwave's keys with something's name on it is for, in seconds, in their order on its card.
pub const OVEN_SECS: [u32; 6] = [150, 240, 420, 720, 1200, 1500];

/// The microwave's keys.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OvenKey {
    Digit(u8),
    /// One with something's name on it: which, in `OVEN_SECS`.
    Preset(u8),
    /// Half a minute more.
    More,
    Start,
    Stop,
    /// Put away, off the taskbar.
    Away,
}

impl OvenKey {
    /// As it's asked for, as a channel.
    pub fn tune(self) -> u32 {
        OVEN + match self {
            OvenKey::Digit(d) => u32::from(d.min(9)),
            OvenKey::Preset(n) => 0x10 + u32::from(n.min(0xF)),
            OvenKey::More => 0x20,
            OvenKey::Start => 0x21,
            OvenKey::Stop => 0x22,
            OvenKey::Away => 0x23,
        }
    }

    /// The key a channel asked for is, if it's one.
    pub fn from_tune(channel: u32) -> Option<OvenKey> {
        if !(OVEN..OVEN_END).contains(&channel) {
            return None;
        }
        Some(match channel - OVEN {
            d @ 0..=9 => OvenKey::Digit(d as u8),
            n @ 0x10..0x20 if (n - 0x10) < OVEN_SECS.len() as u32 => OvenKey::Preset((n - 0x10) as u8),
            0x20 => OvenKey::More,
            0x21 => OvenKey::Start,
            0x22 => OvenKey::Stop,
            0x23 => OvenKey::Away,
            _ => return None,
        })
    }
}

/// The shopping channel's keys, for what's on it now: bought, or sent back. On another channel, either goes there.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Till {
    Buy,
    Return,
}

impl Till {
    pub const ALL: [Till; 2] = [Till::Buy, Till::Return];

    /// As it's asked for, as a channel.
    pub fn tune(self) -> u32 {
        TILL + self as u32
    }

    /// The key a channel asked for is, if it's one.
    pub fn from_tune(channel: u32) -> Option<Till> {
        (TILL..TILL_END).contains(&channel).then(|| Till::ALL.get((channel - TILL) as usize).copied()).flatten()
    }
}

/// Channel 1's keys, for the player whose song it's showing: the one before, play or pause, and the next.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Deck {
    Back,
    Play,
    Next,
}

impl Deck {
    pub const ALL: [Deck; 3] = [Deck::Back, Deck::Play, Deck::Next];

    /// As it's asked for, as a channel.
    pub fn tune(self) -> u32 {
        DECK + self as u32
    }

    /// The key a channel asked for is, if it's one.
    pub fn from_tune(channel: u32) -> Option<Deck> {
        (DECK..DECK_END).contains(&channel).then(|| Deck::ALL.get((channel - DECK) as usize).copied()).flatten()
    }
}

/// Number One's card's keys for the skate park's sky and light: global illumination on or off (a setting); and, behind DEBOOG, a
/// fake Sun of its own clock rather than the real one, that clock a lunar hour back or on (15 degrees of the Sun's way), slower
/// or faster, or stopped.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SkyKey {
    Gi,
    FakeSun,
    Earlier,
    Later,
    Slower,
    Faster,
    Freeze,
}

impl SkyKey {
    pub const ALL: [SkyKey; 7] = [SkyKey::Gi, SkyKey::FakeSun, SkyKey::Earlier, SkyKey::Later, SkyKey::Slower, SkyKey::Faster, SkyKey::Freeze];

    /// As it's asked for, as a channel.
    pub fn tune(self) -> u32 {
        SKY + self as u32
    }

    /// The key a channel asked for is, if it's one.
    pub fn from_tune(channel: u32) -> Option<SkyKey> {
        (SKY..SKY_END).contains(&channel).then(|| SkyKey::ALL.get((channel - SKY) as usize).copied()).flatten()
    }
}

/// What Number One's card's DEBOOG keys make the tank do, as if the station had, for trying what each shows: somebody going (a
/// pee), and the tank emptied (a flush).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pretend {
    Pee,
    Flush,
}

impl Pretend {
    pub const ALL: [Pretend; 2] = [Pretend::Pee, Pretend::Flush];

    /// As it's asked for, as a channel.
    pub fn tune(self) -> u32 {
        PRETEND + self as u32
    }

    /// What a channel asked for makes it pretend, if it's one.
    pub fn from_tune(channel: u32) -> Option<Pretend> {
        (PRETEND..PRETEND_END).contains(&channel).then(|| Pretend::ALL.get((channel - PRETEND) as usize).copied()).flatten()
    }
}

/// Number One's card's keys for the skate park: the camera it's seen by (round the park's own choice, each of its cameras held, a
/// free one of the watcher's); a free camera, or the park's choice again; its lens in and out, and a fisheye on it; the park
/// stopped or going again; him off on a line now, or a trick; all of it back as it was.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Control {
    Camera,
    Free,
    FovIn,
    FovOut,
    Fish,
    Pause,
    Line,
    Trick,
    Reset,
    Fly,
}

impl Control {
    pub const ALL: [Control; 10] = [Control::Camera, Control::Free, Control::FovIn, Control::FovOut, Control::Fish, Control::Pause, Control::Line, Control::Trick, Control::Reset, Control::Fly];

    /// As it's asked for, as a channel.
    pub fn tune(self) -> u32 {
        SKATE + self as u32
    }

    /// The key a channel asked for is, if it's one.
    pub fn from_tune(channel: u32) -> Option<Control> {
        (SKATE..SKATE_END).contains(&channel).then(|| Control::ALL.get((channel - SKATE) as usize).copied()).flatten()
    }
}

/// A pick from the PIMPBOX card's drop-downs, by where it is in the lists the set's `info` gave the card (the daemon's
/// `cartridges::lists`): the program that's so far down the PROGRAM list; or the game that's so far down the GAME list of the
/// program that's so far down that, so that a game's never taken for another program's. It goes as a channel asked for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pick {
    Program(u32),
    Game { program: u32, game: u32 },
}

impl Pick {
    /// As it's asked for, as a channel.
    pub fn tune(self) -> u32 {
        match self {
            Pick::Program(at) => PICK_PROGRAM + at.min(PICK_GAME - PICK_PROGRAM - 1),
            Pick::Game { program, game } => PICK_GAME + (program.min(0xFF) << 16) + game.min(0xFFFF),
        }
    }

    /// The pick a channel asked for is, if it's one.
    pub fn from_tune(channel: u32) -> Option<Pick> {
        match channel {
            PICK_PROGRAM..PICK_GAME => Some(Pick::Program(channel - PICK_PROGRAM)),
            PICK_GAME..PICK_END => Some(Pick::Game { program: (channel - PICK_GAME) >> 16, game: (channel - PICK_GAME) & 0xFFFF }),
            _ => None,
        }
    }
}
/// The channels whose picture a click pops out into a window of its own, on the desktop.
pub const POPS_OUT: [u32; 1] = [GAME_CHANNEL];

pub const BUTTONS: [Button; 32] = [
    Button::ChannelUp,
    Button::ChannelDown,
    Button::Shuffle,
    Button::TvPower,
    Button::GamePower,
    Button::GameChannel,
    Button::Mute,
    Button::AddTv,
    Button::Follow,
    Button::Stay,
    Button::Only,
    Button::QualityUp,
    Button::QualityDown,
    Button::NukeTv,
    Button::VolumeUp,
    Button::VolumeDown,
    Button::AddFavorite,
    Button::Video480,
    Button::Video720,
    Button::Video1080,
    Button::ConsoleOn,
    Button::ConsoleOff,
    Button::GameNext,
    Button::GamePrev,
    Button::ConsoleGame,
    Button::MoreSets,
    Button::FewerSets,
    Button::Attract,
    Button::Crash,
    Button::Twaterama,
    Button::TwitchPage,
    Button::PimperWindow,
];

/// For what draws a screen, first thing: Windows keeps the pointer busy for seconds after a program starts, until it asks for its
/// first message, and one without a window would be a while. Asking ends that.
pub fn started() {
    use windows::Win32::Foundation::{LPARAM, WPARAM};
    use windows::Win32::System::Threading::GetCurrentThreadId;
    use windows::Win32::UI::WindowsAndMessaging::{GetMessageW, MSG, PM_NOREMOVE, PeekMessageW, PostThreadMessageW, WM_NULL};
    let mut message = MSG::default();
    unsafe {
        // Only a thread that's peeked has a queue to post to.
        let _ = PeekMessageW(&mut message, None, 0, 0, PM_NOREMOVE);
        if PostThreadMessageW(GetCurrentThreadId(), WM_NULL, WPARAM(0), LPARAM(0)).is_ok() {
            let _ = GetMessageW(&mut message, None, 0, 0);
        }
    }
}

/// What a screen is doing.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Status {
    pub channel: u32,
    pub tv_on: bool,
    pub shuffle: bool,
    /// A game is ready to play, and whether its console is on.
    pub has_game: bool,
    pub game_on: bool,
    /// Off for a while, and put away: it's only a small button now.
    pub collapsed: bool,
    /// One of the newer sets, with a remote to match.
    pub modern: bool,
    /// Its sound is off.
    pub muted: bool,
    /// It only ever shows one channel.
    pub only: bool,
    /// Not a set but a button beside one: all there is to say about it is in its `info`.
    pub note: bool,
    /// What it's showing is a wide picture, 16:9: a set that can be is that shape while it does.
    pub wide: bool,
}

impl Status {
    fn pack(self) -> u32 {
        let flags = [self.tv_on, self.shuffle, self.has_game, self.game_on, self.collapsed, self.modern, self.muted, self.only, self.note, self.wide];
        flags.iter().enumerate().fold(self.channel << 11, |v, (i, on)| v | u32::from(*on) << i)
    }

    fn unpack(v: u32) -> Status {
        let on = |bit: u32| v & 1 << bit != 0;
        Status { channel: v >> 11, tv_on: on(0), shuffle: on(1), has_game: on(2), game_on: on(3), collapsed: on(4), modern: on(5), muted: on(6), only: on(7), note: on(8), wide: on(9) }
    }
}

/// Milliseconds since 1970: a clock every process and thread reads the same.
pub fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

/// When the next frame is, at `fps` frames a second, on the clock every process keeps (`now_ms`): the first tick after `now`
/// that's at least `wait` ms on. Tick k is at k / `fps` seconds since 1970, whole milliseconds rounded up, so every set at the
/// same rate draws on the same ticks, whenever it started. Their frames reach Explorer together, and its taskbar takes them in one
/// frame of XAML rather than one each, which a set sleeping a frame's length from wherever it woke never lined up for.
pub fn tick(now: u64, fps: u32, wait: u64) -> u64 {
    let fps = u64::from(fps.max(1));
    let k = ((now + wait) * fps).div_ceil(1000).max(now * fps / 1000 + 1);
    (k * 1000).div_ceil(fps)
}

/// One screen, seen from either side.
pub struct Screen {
    mapping: HANDLE,
    view: *mut u8,
    /// How much of the memory is mapped: all there is, which is more than the frames' on a screen made with room for its writer's
    /// own pictures.
    len: usize,
    event: HANDLE,
    /// The other way: the reader's said something the writer should hear now (`poke`), a click, a press, a channel asked for or a
    /// new size, so that a writer with nothing to draw can rest until then (`rest`). Only a screen with a name has one.
    poke: HANDLE,
}

// The memory is shared by design: every field of the header is atomic, and a slot is only written while it isn't the newest.
unsafe impl Send for Screen {}
unsafe impl Sync for Screen {}

fn names(name: &str) -> (HSTRING, HSTRING) {
    (HSTRING::from(format!("Local\\PimpMyShell.Screen.{name}")), HSTRING::from(format!("Local\\PimpMyShell.Screen.{name}.Frame")))
}

fn poke_name(name: &str) -> HSTRING {
    HSTRING::from(format!("Local\\PimpMyShell.Screen.{name}.Poke"))
}

/// A timer of this thread's for `Screen::rest`, to the millisecond: a wait's own timeout goes by the system's tick, 15.6 ms unless
/// something's asked for finer, which would make a set resting a frame wake a frame late.
struct Alarm(HANDLE);

impl Drop for Alarm {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}

thread_local! {
    static ALARM: Option<Alarm> = unsafe { CreateWaitableTimerExW(None, PCWSTR::null(), CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, TIMER_ALL_ACCESS.0) }.ok().map(Alarm);
}

impl Screen {
    /// The screen called `name`, for drawing on: made if it isn't there yet.
    pub fn create(name: &str) -> Result<Screen, String> {
        Screen::create_sized(name, BYTES)
    }

    /// The same, with room besides for its writer's own pictures at their own size (`publish_own`): a console's, for a capture
    /// of what it puts out. A screen of that name that's there already, made without it, has none.
    pub fn create_with_own(name: &str) -> Result<Screen, String> {
        let screen = Screen::create_sized(name, BYTES + SLOTS * OWN_SLOT_BYTES)?;
        if screen.len >= BYTES + SLOTS * OWN_SLOT_BYTES {
            screen.header().own_room.store(OWN_SLOT_BYTES as u32, Ordering::Release);
        }
        Ok(screen)
    }

    fn create_sized(name: &str, bytes: usize) -> Result<Screen, String> {
        let (mapping, _) = names(name);
        let handle = unsafe { CreateFileMappingW(INVALID_HANDLE_VALUE, None, PAGE_READWRITE, 0, bytes as u32, &mapping) }.map_err(|e| format!("{name}: {e}"))?;
        let screen = Screen::mapped(name, handle)?;
        screen.header().writer.store(std::process::id(), Ordering::Relaxed);
        screen.header().magic.store(MAGIC, Ordering::Release);
        Ok(screen)
    }

    /// The screen called `name`, for showing: an error until something has made it.
    pub fn open(name: &str) -> Result<Screen, String> {
        let (mapping, _) = names(name);
        let handle = unsafe { OpenFileMappingW(FILE_MAP_ALL_ACCESS.0, false, &mapping) }.map_err(|e| format!("{name}: {e}"))?;
        let screen = Screen::mapped(name, handle)?;
        if screen.header().magic.load(Ordering::Acquire) != MAGIC {
            return Err(format!("{name}: not a screen"));
        }
        Ok(screen)
    }

    /// A screen with no name, which nothing can open but by a handle it's given: for one only this process and a helper it
    /// starts share. The helper gets `handles` (pms-spawn's `inherit`) and takes them up with `from_handles`.
    pub fn unnamed() -> Result<Screen, String> {
        let mapping = unsafe { CreateFileMappingW(INVALID_HANDLE_VALUE, None, PAGE_READWRITE, 0, BYTES as u32, PCWSTR::null()) }.map_err(|e| format!("a screen: {e}"))?;
        let view = unsafe { MapViewOfFile(mapping, FILE_MAP_ALL_ACCESS, 0, 0, BYTES) };
        if view.Value.is_null() {
            let _ = unsafe { CloseHandle(mapping) };
            return Err("a screen: couldn't map it".into());
        }
        let event = match unsafe { CreateEventW(None, false, false, PCWSTR::null()) } {
            Ok(e) => e,
            Err(e) => {
                let _ = unsafe { UnmapViewOfFile(view) };
                let _ = unsafe { CloseHandle(mapping) };
                return Err(format!("a screen: {e}"));
            }
        };
        let screen = Screen { mapping, view: view.Value as *mut u8, len: BYTES, event, poke: HANDLE::default() };
        screen.header().magic.store(MAGIC, Ordering::Release);
        Ok(screen)
    }

    /// Its memory's and its event's handles, for handing to the process that draws on it.
    pub fn handles(&self) -> (usize, usize) {
        (self.mapping.0 as usize, self.event.0 as usize)
    }

    /// The event that wakes its writer when it's clicked or pressed (none: 0): handed over with `handles` to a process that can't
    /// open it by its name.
    pub fn poke_handle(&self) -> usize {
        self.poke.0 as usize
    }

    /// The screen whose handles were handed to this process: for drawing on.
    pub fn from_handles(mapping: usize, event: usize) -> Result<Screen, String> {
        Screen::handed(mapping, event, 0, true)
    }

    /// The screen whose handles were handed to this process, which can't open it by its name (a sandboxed one: what it names is its
    /// container's own), as `create` (`draws`: this process is its writer) or `open` would have it. `poke` is the event that wakes
    /// its writer (`poke_handle`), or 0.
    pub fn handed(mapping: usize, event: usize, poke: usize, draws: bool) -> Result<Screen, String> {
        let mapping = HANDLE(mapping as *mut _);
        // All of it: a screen made with room for the writer's own pictures has more than the frames'.
        let view = unsafe { MapViewOfFile(mapping, FILE_MAP_ALL_ACCESS, 0, 0, 0) };
        if view.Value.is_null() {
            return Err("the screen it was handed: couldn't map it".into());
        }
        let len = mapped_len(view.Value);
        if len < BYTES {
            let _ = unsafe { UnmapViewOfFile(view) };
            return Err("what it was handed is too small for a screen".into());
        }
        let screen = Screen { mapping, view: view.Value as *mut u8, len, event: HANDLE(event as *mut _), poke: HANDLE(poke as *mut _) };
        if screen.header().magic.load(Ordering::Acquire) != MAGIC {
            return Err("what it was handed isn't a screen".into());
        }
        if !draws {
            return Ok(screen);
        }
        screen.header().writer.store(std::process::id(), Ordering::Relaxed);
        Ok(screen)
    }

    fn mapped(name: &str, mapping: HANDLE) -> Result<Screen, String> {
        let view = unsafe { MapViewOfFile(mapping, FILE_MAP_ALL_ACCESS, 0, 0, 0) };
        if view.Value.is_null() {
            let _ = unsafe { CloseHandle(mapping) };
            return Err(format!("{name}: couldn't map it"));
        }
        let len = mapped_len(view.Value);
        if len < BYTES {
            let _ = unsafe { UnmapViewOfFile(view) };
            let _ = unsafe { CloseHandle(mapping) };
            return Err(format!("{name}: too small for a screen"));
        }
        let (_, event) = names(name);
        let event = match unsafe { CreateEventW(None, false, false, &event) } {
            Ok(e) => e,
            Err(e) => {
                let _ = unsafe { UnmapViewOfFile(view) };
                let _ = unsafe { CloseHandle(mapping) };
                return Err(format!("{name}: {e}"));
            }
        };
        // Without it the writer only hears of a press when it next looks, which it does every quarter of a second anyway.
        let poke = unsafe { CreateEventW(None, false, false, &poke_name(name)) }.unwrap_or_default();
        Ok(Screen { mapping, view: view.Value as *mut u8, len, event, poke })
    }

    fn header(&self) -> &Header {
        unsafe { &*(self.view as *const Header) }
    }

    fn slot(&self, n: u64) -> *mut u8 {
        unsafe { self.view.add(PIXELS_AT + (n % SLOTS as u64) as usize * SLOT_BYTES) }
    }

    /// Asks for frames of `width` by `height` pixels.
    pub fn want(&self, width: u32, height: u32) {
        let h = self.header();
        let (width, height) = (width.min(MAX_SIDE), height.min(MAX_SIDE));
        let was = (h.wanted[0].swap(width, Ordering::Relaxed), h.wanted[1].swap(height, Ordering::Relaxed));
        if was != (width, height) {
            self.poke();
        }
    }

    /// The size of frame that's wanted, if one has been asked for.
    pub fn wanted(&self) -> Option<(u32, u32)> {
        let h = self.header();
        let size = (h.wanted[0].load(Ordering::Relaxed), h.wanted[1].load(Ordering::Relaxed));
        (size.0 > 0 && size.1 > 0).then_some(size)
    }

    /// Puts up a frame of `width` by `height` pixels. False if it's too big, or `pixels` is the wrong length.
    pub fn publish(&self, width: u32, height: u32, pixels: &[u8]) -> bool {
        if width > MAX_SIDE || height > MAX_SIDE || pixels.len() != (width * height * 4) as usize {
            return false;
        }
        let h = self.header();
        let next = h.seq.load(Ordering::Relaxed) + 1;
        unsafe { std::ptr::copy_nonoverlapping(pixels.as_ptr(), self.slot(next), pixels.len()) };
        let size = &h.sizes[(next % SLOTS as u64) as usize];
        size[0].store(width, Ordering::Relaxed);
        size[1].store(height, Ordering::Relaxed);
        h.seq.store(next, Ordering::Release);
        let _ = unsafe { SetEvent(self.event) };
        true
    }

    /// Counts a frame that went to the screen another way (`offer_surface`): its number goes up, as `publish`'s does, with no
    /// pixels, which `latest` never takes.
    pub fn counted(&self) {
        let h = self.header();
        let next = h.seq.load(Ordering::Relaxed) + 1;
        let size = &h.sizes[(next % SLOTS as u64) as usize];
        size[0].store(0, Ordering::Relaxed);
        size[1].store(0, Ordering::Relaxed);
        h.seq.store(next, Ordering::Release);
        let _ = unsafe { SetEvent(self.event) };
    }

    /// How many frames there have been, published or counted.
    pub fn frames(&self) -> u64 {
        self.header().seq.load(Ordering::Acquire)
    }

    /// Offers the reader a surface to show live video on, straight from the GPU: a DirectComposition surface's `handle` in
    /// process `from` (0, none: the offer's withdrawn). Returns the offer's number, for `answer`.
    pub fn offer_surface(&self, from: u32, handle: u64) -> u64 {
        self.offer_surface_part(from, handle, None)
    }

    /// The same, where only `part` of the surface is this screen's: several screens' video on the one surface.
    pub fn offer_surface_part(&self, from: u32, handle: u64, part: Option<Part>) -> u64 {
        let h = self.header();
        h.surface_from.store(from, Ordering::Relaxed);
        h.surface.store(handle, Ordering::Relaxed);
        let part = part.unwrap_or_default();
        for (slot, value) in h.surface_part.iter().zip([part.left, part.top, part.width, part.height, part.across, part.down]) {
            slot.store(value, Ordering::Relaxed);
        }
        h.surface_offer.fetch_add(1, Ordering::AcqRel) + 1
    }

    /// The surface on offer, for the reader: (the offer's number, the process, the handle, the part of it that's this
    /// screen's, if it isn't all of it). A number of 0 is no offer yet.
    pub fn surface(&self) -> (u64, u32, u64, Option<Part>) {
        let h = self.header();
        loop {
            let n = h.surface_offer.load(Ordering::Acquire);
            let (from, handle) = (h.surface_from.load(Ordering::Relaxed), h.surface.load(Ordering::Relaxed));
            let [left, top, width, height, across, down] = std::array::from_fn(|i| h.surface_part[i].load(Ordering::Relaxed));
            // Offered again meanwhile: what was read may be half one and half the other.
            if h.surface_offer.load(Ordering::Acquire) == n {
                let part = Part { left, top, width, height, across, down };
                return (n, from, handle, part.is_one().then_some(part));
            }
        }
    }

    /// The reader wants a bigger picture of what's playing, `width` by `height` pixels (its remote is up), or no longer
    /// (zeros).
    pub fn want_preview(&self, width: u32, height: u32) {
        let h = self.header();
        let was = (h.preview_wanted[0].swap(width, Ordering::Relaxed), h.preview_wanted[1].swap(height, Ordering::Relaxed));
        if was != (width, height) {
            self.poke();
        }
    }

    /// The size of bigger picture that's wanted, if one is.
    pub fn preview_wanted(&self) -> Option<(u32, u32)> {
        let h = self.header();
        let size = (h.preview_wanted[0].load(Ordering::Relaxed), h.preview_wanted[1].load(Ordering::Relaxed));
        (size.0 > 0 && size.1 > 0).then_some(size)
    }

    /// Offers the reader a surface with the bigger picture on it: its `handle` in process `from` (0: there's none now).
    pub fn offer_preview(&self, from: u32, handle: u64) -> u64 {
        let h = self.header();
        h.preview_from.store(from, Ordering::Relaxed);
        h.preview.store(handle, Ordering::Relaxed);
        h.preview_offer.fetch_add(1, Ordering::AcqRel) + 1
    }

    /// The bigger picture on offer, for the reader: (the offer's number, the process, the handle). A handle of 0 is none.
    pub fn preview(&self) -> (u64, u32, u64) {
        let h = self.header();
        loop {
            let n = h.preview_offer.load(Ordering::Acquire);
            let (from, handle) = (h.preview_from.load(Ordering::Relaxed), h.preview.load(Ordering::Relaxed));
            if h.preview_offer.load(Ordering::Acquire) == n {
                return (n, from, handle);
            }
        }
    }

    /// The reader says whether it's showing offer `n`.
    pub fn surface_taken(&self, n: u64, shown: bool) {
        let h = self.header();
        if shown { h.surface_shown.store(n, Ordering::Release) } else { h.surface_refused.store(n, Ordering::Release) }
    }

    /// What the reader said of offer `n`: shown, couldn't be, or nothing yet.
    pub fn answer(&self, n: u64) -> Option<bool> {
        let h = self.header();
        if h.surface_refused.load(Ordering::Acquire) == n {
            Some(false)
        } else if h.surface_shown.load(Ordering::Acquire) == n {
            Some(true)
        } else {
            None
        }
    }

    /// Copies the newest frame into `out`, if it's newer than `after` and of `width` by `height` pixels. Returns its
    /// number. A frame of another size is one drawn before the size was asked for: it's skipped.
    pub fn latest(&self, after: u64, width: u32, height: u32, out: &mut [u8]) -> Option<u64> {
        let h = self.header();
        let mut taken = None;
        // A frame's slot is written over again `SLOTS` frames on. Should the writer get that far while this copies (we'd have to
        // be held up for whole frames), `out` could be part one frame and part another: so it looks again after, and takes the
        // newer one then. A few goes, and after those what it has, which is no worse than not having looked.
        for _ in 0..3 {
            let n = h.seq.load(Ordering::Acquire);
            let size = &h.sizes[(n % SLOTS as u64) as usize];
            let fits = size[0].load(Ordering::Relaxed) == width && size[1].load(Ordering::Relaxed) == height;
            if n == after || !fits || out.len() != (width * height * 4) as usize {
                break;
            }
            unsafe { std::ptr::copy_nonoverlapping(self.slot(n), out.as_mut_ptr(), out.len()) };
            taken = Some(n);
            if !overtaken(n, h.seq.load(Ordering::Acquire), SLOTS as u64) {
                break;
            }
        }
        taken
    }

    /// Says the screen was clicked. Returns the process drawing it.
    pub fn click(&self) -> u32 {
        let h = self.header();
        h.clicks.fetch_add(1, Ordering::Relaxed);
        self.poke();
        h.writer.load(Ordering::Relaxed)
    }

    /// How many times the screen has been clicked.
    pub fn clicks(&self) -> u32 {
        self.header().clicks.load(Ordering::Relaxed)
    }

    /// Asks for a channel.
    pub fn tune(&self, channel: u32) {
        self.header().wanted_channel.store(channel, Ordering::Relaxed);
        self.poke();
    }

    /// The channel asked for, if one has been since the last time this was called.
    pub fn take_tune(&self) -> Option<u32> {
        Some(self.header().wanted_channel.swap(0, Ordering::Relaxed)).filter(|c| *c != 0)
    }

    /// Asks for the signal `which` for the screen's feed, from the Media Pimper card's View menu (by its place in the daemon's
    /// `config::PIMPER_SIGNALS`).
    pub fn ask_signal(&self, which: u32) {
        self.header().signal_asked.store(which.saturating_add(1), Ordering::Relaxed);
        self.poke();
    }

    /// The signal asked for, if one has been since the last time this was called.
    pub fn take_signal(&self) -> Option<u32> {
        self.header().signal_asked.swap(0, Ordering::Relaxed).checked_sub(1)
    }

    /// Says the Media Pimper card's picture was dragged `dx` across and `dy` down (in its pixels), or its wheel turned by `wheel`
    /// (120 a notch, away from the watcher more than nothing): what Number One's free camera looks round by.
    pub fn look(&self, dx: i32, dy: i32, wheel: i32) {
        for (at, by) in self.header().look.iter().zip([dx, dy, wheel]) {
            at.fetch_add(by, Ordering::Relaxed);
        }
        self.poke();
    }

    /// Says the Media Pimper card's picture was dragged `dx` across and `dy` down with the mouse's other button held: what Number
    /// One's flying camera slides across and up by.
    pub fn slide(&self, dx: i32, dy: i32) {
        for (at, by) in self.header().look[3..].iter().zip([dx, dy]) {
            at.fetch_add(by, Ordering::Relaxed);
        }
        self.poke();
    }

    /// Says there's a window with the Media Pimper in it for this screen: said again and again while there is.
    pub fn in_a_window(&self) {
        self.header().windowed.store(now_ms(), Ordering::Relaxed);
    }

    /// Says there's none any more.
    pub fn no_window(&self) {
        self.header().windowed.store(0, Ordering::Relaxed);
    }

    /// Whether there's been one in the last `ms`.
    pub fn windowed_within(&self, ms: u64) -> bool {
        now_ms().saturating_sub(self.header().windowed.load(Ordering::Relaxed)) < ms
    }

    /// Where the Media Pimper's card is on the screen (its corner, in the screen's pixels), said as its window's asked for.
    pub fn set_card_at(&self, x: i32, y: i32) {
        for (at, v) in self.header().card_at.iter().zip([x, y]) {
            at.store(v, Ordering::Relaxed);
        }
    }

    pub fn card_at(&self) -> (i32, i32) {
        let at = &self.header().card_at;
        (at[0].load(Ordering::Relaxed), at[1].load(Ordering::Relaxed))
    }

    /// How far the picture's been dragged, its wheel turned, and it's been dragged with the other button, since the last time this
    /// was called.
    pub fn take_look(&self) -> [i32; 5] {
        std::array::from_fn(|k| self.header().look[k].swap(0, Ordering::Relaxed))
    }

    /// Says `button` was pressed.
    pub fn press(&self, button: Button) {
        self.header().presses[button as usize].fetch_add(1, Ordering::Relaxed);
        self.poke();
    }

    /// How many times `button` has been pressed.
    pub fn presses(&self, button: Button) -> u32 {
        self.header().presses[button as usize].load(Ordering::Relaxed)
    }

    pub fn set_status(&self, status: Status) {
        self.header().status.store(status.pack(), Ordering::Relaxed);
    }

    pub fn status(&self) -> Status {
        Status::unpack(self.header().status.load(Ordering::Relaxed))
    }

    /// Says something about itself: the first `INFO_BYTES` of `text`. A reader catching it halfway only sees it wrong until it
    /// next looks, which is all this is for.
    pub fn set_info(&self, text: &str) {
        let h = self.header();
        let bytes = &text.as_bytes()[..text.len().min(INFO_BYTES)];
        for (slot, byte) in h.info.iter().zip(bytes) {
            slot.store(*byte, Ordering::Relaxed);
        }
        h.info_len.store(bytes.len() as u32, Ordering::Release);
    }

    pub fn info(&self) -> String {
        let h = self.header();
        let n = (h.info_len.load(Ordering::Acquire) as usize).min(INFO_BYTES);
        let bytes: Vec<u8> = h.info[..n].iter().map(|b| b.load(Ordering::Relaxed)).collect();
        String::from_utf8_lossy(&bytes).into_owned()
    }

    /// Names another process that may come to the foreground on a click.
    pub fn set_also(&self, process: u32) {
        self.header().also.store(process, Ordering::Relaxed);
    }

    pub fn also(&self) -> u32 {
        self.header().also.load(Ordering::Relaxed)
    }

    /// Says someone's watching.
    pub fn watch(&self) {
        self.header().watched.store(now_ms(), Ordering::Relaxed);
    }

    /// Whether anyone has been, in the last `ms`.
    pub fn watched_within(&self, ms: u64) -> bool {
        now_ms().saturating_sub(self.header().watched.load(Ordering::Relaxed)) < ms
    }

    /// The process drawing it.
    pub fn writer(&self) -> u32 {
        self.header().writer.load(Ordering::Relaxed)
    }

    /// Waits up to `ms` for a new frame.
    pub fn wait(&self, ms: u32) -> bool {
        unsafe { WaitForSingleObject(self.event, ms) == WAIT_OBJECT_0 }
    }

    /// For the reader: the writer should look now. A click, a press, a channel or a new size do this by themselves.
    pub fn poke(&self) {
        if !self.poke.is_invalid() {
            let _ = unsafe { SetEvent(self.poke) };
        }
    }

    /// For the writer: rests for `ms`, to the millisecond, or until the reader pokes it. Whether it was poked.
    pub fn rest(&self, ms: u64) -> bool {
        if self.poke.is_invalid() {
            std::thread::sleep(std::time::Duration::from_millis(ms));
            return false;
        }
        // In hundreds of nanoseconds, and less than none: from now, rather than a time of day.
        let due = -(ms.min(1 << 40) as i64 * 10_000);
        let woke = ALARM.with(|alarm| match alarm {
            Some(alarm) if unsafe { SetWaitableTimer(alarm.0, &due, 0, None, None, false) }.is_ok() => unsafe { WaitForMultipleObjects(&[self.poke, alarm.0], false, INFINITE) },
            _ => unsafe { WaitForSingleObject(self.poke, ms.min(1 << 31) as u32) },
        });
        woke == WAIT_OBJECT_0
    }
}

/// Whether the writer may have begun drawing over frame `n`'s slot, now that the newest frame is `now`: it does that for
/// frame `n + slots`, which it starts on once `n + slots - 1` is up.
fn overtaken(n: u64, now: u64, slots: u64) -> bool {
    now + 1 >= n + slots
}

/// How much is mapped at `view`: the whole of the region the mapping made, which is the section's size, rounded up to a page.
fn mapped_len(view: *mut std::ffi::c_void) -> usize {
    use windows::Win32::System::Memory::{MEMORY_BASIC_INFORMATION, VirtualQuery};
    let mut info = MEMORY_BASIC_INFORMATION::default();
    let got = unsafe { VirtualQuery(Some(view), &mut info, size_of::<MEMORY_BASIC_INFORMATION>()) };
    if got == 0 { 0 } else { info.RegionSize }
}

/// A writer's own pictures (`publish_own`): a console's, as it puts them out, at their own size, for a capture of it. Only a screen
/// made with room for them has any (`create_with_own`); a reader asks for them (`want_own`) for as long as it wants them, and the
/// writer puts them up only then.
impl Screen {
    /// Whether there's room for the writer's own pictures.
    pub fn has_own(&self) -> bool {
        self.own_room() > 0
    }

    fn own_room(&self) -> usize {
        let room = self.header().own_room.load(Ordering::Acquire) as usize;
        if room >= OWN_SLOT_BYTES && self.len >= BYTES + SLOTS * room { room } else { 0 }
    }

    fn own_slot(&self, n: u64) -> *mut u8 {
        unsafe { self.view.add(BYTES + (n % SLOTS as u64) as usize * self.own_room()) }
    }

    /// For the reader: it wants the writer's own pictures, for the next while (ask again within it).
    pub fn want_own(&self) {
        self.header().own_wanted.store(now_ms(), Ordering::Relaxed);
    }

    /// For the writer: whether there's room for its own pictures and a reader's wanted them in the last `ms`.
    pub fn own_wanted_within(&self, ms: u64) -> bool {
        self.has_own() && now_ms().saturating_sub(self.header().own_wanted.load(Ordering::Relaxed)) < ms
    }

    /// For the writer: whether it's putting out anything at all. Switched off, it isn't: a capture of it has no signal.
    pub fn set_own_on(&self, on: bool) {
        self.header().own_on.store(u32::from(on), Ordering::Relaxed);
    }

    pub fn own_on(&self) -> bool {
        self.header().own_on.load(Ordering::Relaxed) != 0
    }

    /// For the writer: puts up its own picture, `across` by `down` pixels (each `0x00RRGGBB`, the top row first), to be seen
    /// `shape` times as wide as it's tall. False if there's no room for it, or for one that big (`OWN_MOST`), or `pixels` is the
    /// wrong length.
    pub fn publish_own(&self, (across, down): (usize, usize), shape: f32, pixels: &[u32]) -> bool {
        if !self.has_own() || across == 0 || down == 0 || !fits(across, down, self.own_room()) || pixels.len() != across * down {
            return false;
        }
        let h = self.header();
        let next = h.own_seq.load(Ordering::Relaxed) + 1;
        unsafe { std::ptr::copy_nonoverlapping(pixels.as_ptr().cast::<u8>(), self.own_slot(next), pixels.len() * 4) };
        let size = &h.own_sizes[(next % SLOTS as u64) as usize];
        size[0].store(across as u32, Ordering::Relaxed);
        size[1].store(down as u32, Ordering::Relaxed);
        size[2].store(shape.to_bits(), Ordering::Relaxed);
        h.own_seq.store(next, Ordering::Release);
        true
    }

    /// How many of its own pictures the writer's put up.
    pub fn own_frames(&self) -> u64 {
        self.header().own_seq.load(Ordering::Acquire)
    }

    /// For the reader: the writer's newest own picture into `out`, if it's newer than `after`: its number, its size and its
    /// shape. Read as `latest` reads a frame, looking again should the writer have got round to its slot meanwhile.
    pub fn latest_own(&self, after: u64, out: &mut Vec<u32>) -> Option<(u64, (usize, usize), f32)> {
        if !self.has_own() {
            return None;
        }
        let h = self.header();
        let mut taken = None;
        for _ in 0..3 {
            let n = h.own_seq.load(Ordering::Acquire);
            let size = &h.own_sizes[(n % SLOTS as u64) as usize];
            let (across, down, shape) = (size[0].load(Ordering::Relaxed) as usize, size[1].load(Ordering::Relaxed) as usize, f32::from_bits(size[2].load(Ordering::Relaxed)));
            if n == after || n == 0 || across == 0 || down == 0 || !fits(across, down, self.own_room()) {
                break;
            }
            out.resize(across * down, 0);
            unsafe { std::ptr::copy_nonoverlapping(self.own_slot(n), out.as_mut_ptr().cast::<u8>(), across * down * 4) };
            taken = Some((n, (across, down), if shape.is_finite() && shape > 0.0 { shape } else { across as f32 / down as f32 }));
            if !overtaken(n, h.own_seq.load(Ordering::Acquire), SLOTS as u64) {
                break;
            }
        }
        taken
    }
}

impl Drop for Screen {
    fn drop(&mut self) {
        let _ = unsafe { UnmapViewOfFile(MEMORY_MAPPED_VIEW_ADDRESS { Value: self.view as *mut _ }) };
        let _ = unsafe { CloseHandle(self.mapping) };
        let _ = unsafe { CloseHandle(self.event) };
        if !self.poke.is_invalid() {
            let _ = unsafe { CloseHandle(self.poke) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unique(name: &str) -> String {
        format!("test-{name}-{}", std::process::id())
    }

    #[test]
    fn a_picture_too_big_to_count_doesnt_fit() {
        assert!(fits(OWN_MOST.0, OWN_MOST.1, OWN_SLOT_BYTES) && !fits(OWN_MOST.0 + 1, OWN_MOST.1, OWN_SLOT_BYTES));
        // Sizes whose bytes come round to nothing, and to a few.
        let most = u32::MAX as usize;
        for (across, down) in [(1 << 31, 1 << 31), (most, most), (1 << 31, (1 << 31) + 1)] {
            assert!(!fits(across, down, OWN_SLOT_BYTES), "{across} by {down}");
        }
    }

    #[test]
    fn nothing_to_open_until_its_made() {
        assert!(Screen::open(&unique("none")).is_err());
    }

    #[test]
    fn an_unnamed_screen_is_reached_by_its_handles() {
        use windows::Win32::Foundation::{DUPLICATE_SAME_ACCESS, DuplicateHandle};
        use windows::Win32::System::Threading::GetCurrentProcess;
        let shown = Screen::unnamed().unwrap();
        // As a helper gets them: copies of the handles, which it then owns.
        let (mapping, event) = shown.handles();
        let copy = |h: usize| {
            let mut out = HANDLE::default();
            unsafe { DuplicateHandle(GetCurrentProcess(), HANDLE(h as *mut _), GetCurrentProcess(), &mut out, 0, false, DUPLICATE_SAME_ACCESS) }.unwrap();
            out.0 as usize
        };
        let drawn = Screen::from_handles(copy(mapping), copy(event)).unwrap();
        shown.want(1, 1);
        assert!(drawn.publish(1, 1, &[9, 8, 7, 6]));
        assert!(shown.wait(1000));
        let mut out = [0u8; 4];
        assert!(shown.latest(0, 1, 1, &mut out).is_some());
        assert_eq!(out, [9, 8, 7, 6]);
        assert_eq!(shown.writer(), std::process::id());
    }

    #[test]
    fn a_frame_goes_across_and_the_size_comes_back() {
        let name = unique("across");
        let writer = Screen::create(&name).unwrap();
        let reader = Screen::open(&name).unwrap();
        assert_eq!(writer.wanted(), None);
        reader.want(2, 1);
        assert_eq!(writer.wanted(), Some((2, 1)));
        assert!(writer.publish(2, 1, &[1, 2, 3, 4, 5, 6, 7, 8]));
        assert!(reader.wait(1000));
        let mut out = [0u8; 8];
        let n = reader.latest(0, 2, 1, &mut out).unwrap();
        assert_eq!(out, [1, 2, 3, 4, 5, 6, 7, 8]);
        assert_eq!(reader.latest(n, 2, 1, &mut out), None, "nothing new");
    }

    #[test]
    fn buttons_status_and_watching_cross_over() {
        let name = unique("remote");
        let writer = Screen::create(&name).unwrap();
        let reader = Screen::open(&name).unwrap();
        assert_eq!(writer.presses(Button::Shuffle), 0);
        reader.press(Button::Shuffle);
        assert_eq!(writer.presses(Button::Shuffle), 1);
        assert_eq!(writer.presses(Button::ChannelUp), 0);
        let status = Status { channel: 1295, tv_on: true, shuffle: true, has_game: false, game_on: true, collapsed: false, modern: true, muted: true, only: true, note: true, wide: true };
        writer.set_status(status);
        assert_eq!(reader.status(), status);
        assert_eq!(reader.info(), "");
        writer.set_info("LIVE\tcrab");
        assert_eq!(reader.info(), "LIVE\tcrab");
        writer.set_info(&"x".repeat(INFO_BYTES + 5));
        assert_eq!(reader.info().len(), INFO_BYTES, "it's cut, not refused");
        assert!(!writer.watched_within(10_000));
        reader.watch();
        assert!(writer.watched_within(10_000));
        writer.set_also(42);
        assert_eq!(reader.also(), 42);
        assert!(!reader.windowed_within(10_000));
        writer.in_a_window();
        assert!(reader.windowed_within(10_000));
        writer.no_window();
        assert!(!reader.windowed_within(10_000));
        reader.set_card_at(-1900, 260);
        assert_eq!(writer.card_at(), (-1900, 260), "a display left of the main one is below nought");
    }

    #[test]
    fn a_writers_own_pictures_go_whole_only_where_theres_room_and_only_while_theyre_wanted() {
        // A usual screen has no room for them.
        let name = unique("own-none");
        let plain = Screen::create(&name).unwrap();
        assert!(!plain.has_own() && !plain.publish_own((2, 2), 1.0, &[0; 4]));
        // One made for them: the reader asks, the writer (by its handles, as a console is given it) puts one up, and it comes over
        // whole, its shape with it.
        let name = unique("own");
        let reader = Screen::create_with_own(&name).unwrap();
        assert!(reader.has_own());
        let (mapping, event) = reader.handles();
        let copy = |h: usize| {
            use windows::Win32::Foundation::{DUPLICATE_SAME_ACCESS, DuplicateHandle};
            use windows::Win32::System::Threading::GetCurrentProcess;
            let mut out = HANDLE::default();
            unsafe { DuplicateHandle(GetCurrentProcess(), HANDLE(h as *mut _), GetCurrentProcess(), &mut out, 0, false, DUPLICATE_SAME_ACCESS) }.unwrap();
            out.0 as usize
        };
        let writer = Screen::from_handles(copy(mapping), copy(event)).unwrap();
        assert!(writer.has_own() && !writer.own_wanted_within(1000), "not wanted yet");
        reader.want_own();
        assert!(writer.own_wanted_within(1000));
        let picture: Vec<u32> = (0..640 * 400).map(|i| i as u32 & 0x00FF_FFFF).collect();
        assert!(writer.publish_own((640, 400), 4.0 / 3.0, &picture));
        writer.set_own_on(true);
        let mut out = Vec::new();
        let (n, size, shape) = reader.latest_own(0, &mut out).unwrap();
        assert_eq!((n, size, shape), (1, (640, 400), 4.0 / 3.0));
        assert!(out == picture && reader.own_on());
        assert!(reader.latest_own(n, &mut out).is_none(), "nothing newer");
        // The biggest there's room for, and no bigger.
        assert!(writer.publish_own(OWN_MOST, 1.0, &vec![7; OWN_MOST.0 * OWN_MOST.1]));
        assert!(!writer.publish_own((OWN_MOST.0 + 1, OWN_MOST.1), 1.0, &vec![7; (OWN_MOST.0 + 1) * OWN_MOST.1]));
        // Opened by name, it has them too.
        assert!(Screen::open(&name).unwrap().has_own());
    }

    #[test]
    fn a_pick_from_the_pimpbox_card_goes_as_a_channel_and_comes_back() {
        for pick in [Pick::Program(0), Pick::Program(3), Pick::Game { program: 0, game: 0 }, Pick::Game { program: 1, game: 0 }, Pick::Game { program: 2, game: 41 }] {
            let channel = pick.tune();
            assert_eq!(Pick::from_tune(channel), Some(pick), "{pick:?}");
            assert!(channel < BUMP && !CHANNELS.iter().any(|(c, _)| *c == channel), "{pick:?} is no channel, and no bump");
        }
        // Channels, and bumps, are no pick.
        for channel in [0, 2, GAME_CHANNEL, 1295, BUMP, BUMP_ANY, PICK_PROGRAM - 1, PICK_END] {
            assert_eq!(Pick::from_tune(channel), None, "{channel:#x}");
        }
        let name = unique("pick");
        let writer = Screen::create(&name).unwrap();
        let reader = Screen::open(&name).unwrap();
        reader.tune(Pick::Game { program: 1, game: 2 }.tune());
        assert_eq!(writer.take_tune().and_then(Pick::from_tune), Some(Pick::Game { program: 1, game: 2 }));
    }

    #[test]
    fn every_key_asked_for_as_a_channel_is_that_key_and_nobody_elses() {
        let tills = Till::ALL.map(Till::tune);
        for (key, n) in Till::ALL.into_iter().zip(tills) {
            assert_eq!(Till::from_tune(n), Some(key));
        }
        let others = Deck::ALL.map(Deck::tune).into_iter().chain(SkyKey::ALL.map(SkyKey::tune)).chain([OvenKey::Start.tune(), OvenKey::Digit(9).tune()]);
        for n in others.chain(CHANNELS.map(|c| c.0)).chain([BUMP, TILL + 2]) {
            assert_eq!(Till::from_tune(n), None, "{n:#x}");
        }
        for n in tills {
            assert!(n < BUMP && OvenKey::from_tune(n).is_none() && Deck::from_tune(n).is_none() && SkyKey::from_tune(n).is_none() && Pick::from_tune(n).is_none(), "{n:#x}");
        }
    }

    #[test]
    fn a_surface_is_offered_answered_and_withdrawn_and_its_frames_counted() {
        let name = unique("surface");
        let writer = Screen::create(&name).unwrap();
        let reader = Screen::open(&name).unwrap();
        assert_eq!(reader.surface(), (0, 0, 0, None), "nothing offered yet");
        let first = writer.offer_surface(1234, 0x4a8);
        assert_eq!(reader.surface(), (first, 1234, 0x4a8, None));
        assert_eq!(writer.answer(first), None);
        reader.surface_taken(first, true);
        assert_eq!(writer.answer(first), Some(true));
        // A new player: a new offer, which the old answer doesn't answer.
        let second = writer.offer_surface(5678, 0x4a8);
        assert_ne!(first, second);
        assert_eq!(writer.answer(second), None);
        reader.surface_taken(second, false);
        assert_eq!(writer.answer(second), Some(false));
        let gone = writer.offer_surface(0, 0);
        assert_eq!(reader.surface(), (gone, 0, 0, None));
        // A part of a surface that's several screens': said with it, and gone with the next whole one.
        let part = Part { left: 87, top: 50, width: 85, height: 48, across: 435, down: 100 };
        let shared = writer.offer_surface_part(1234, 0x4a8, Some(part));
        assert_eq!(reader.surface(), (shared, 1234, 0x4a8, Some(part)));
        assert!(part.is_one() && !Part { left: u32::MAX, ..part }.is_one() && !Part { top: u32::MAX - 10, ..part }.is_one(), "however far out it says it is");
        let outside = writer.offer_surface_part(1234, 0x4a8, Some(Part { left: 400, ..part }));
        assert_eq!(reader.surface(), (outside, 1234, 0x4a8, None), "a part that isn't on the surface is no part");
        let whole = writer.offer_surface(1234, 0x4a8);
        assert_eq!(reader.surface(), (whole, 1234, 0x4a8, None));
        // A bigger picture for the remote: asked for by the reader, offered by the writer, and taken back.
        assert_eq!(writer.preview_wanted(), None);
        reader.want_preview(464, 261);
        assert_eq!(writer.preview_wanted(), Some((464, 261)));
        let bigger = writer.offer_preview(1234, 0x5b0);
        assert_eq!(reader.preview(), (bigger, 1234, 0x5b0));
        reader.want_preview(0, 0);
        assert_eq!(writer.preview_wanted(), None);
        assert_eq!(reader.preview().2, 0x5b0, "what's offered stays until the writer takes it back");
        writer.offer_preview(0, 0);
        assert_eq!(reader.preview().2, 0);
        // Frames that went the other way: counted, with nothing for `latest` to take.
        reader.want(2, 1);
        let before = reader.frames();
        writer.counted();
        assert_eq!(reader.frames(), before + 1);
        let mut out = [7u8; 8];
        assert_eq!(reader.latest(before, 2, 1, &mut out), None);
        assert_eq!(out, [7; 8], "untouched");
        assert!(writer.publish(2, 1, &[1, 2, 3, 4, 5, 6, 7, 8]));
        assert_eq!(reader.latest(before + 1, 2, 1, &mut out), Some(before + 2));
    }

    #[test]
    fn a_writer_rests_until_its_time_or_until_the_reader_pokes_it() {
        let name = unique("poke");
        let writer = Screen::create(&name).unwrap();
        let reader = Screen::open(&name).unwrap();
        let began = std::time::Instant::now();
        assert!(!writer.rest(30), "nobody poked it");
        let rested = began.elapsed().as_millis();
        assert!((29..200).contains(&rested), "to the millisecond, give or take a busy machine: {rested} ms");
        // Whatever the reader does that the writer should hear of at once.
        type Poke = Box<dyn Fn(&Screen)>;
        let pokes: [Poke; 4] = [Box::new(|r| r.press(Button::ChannelUp)), Box::new(|r| r.tune(3)), Box::new(|r| _ = r.click()), Box::new(|r| r.want(7, 5))];
        for poke in pokes {
            poke(&reader);
            let began = std::time::Instant::now();
            assert!(writer.rest(10_000), "poked");
            assert!(began.elapsed().as_millis() < 1000);
        }
        // The same size again isn't news.
        reader.want(7, 5);
        assert!(!writer.rest(1));
        // A screen with no name has nobody to poke it: it only rests.
        assert!(!Screen::unnamed().unwrap().rest(1));
    }

    #[test]
    fn every_button_is_listed_once_in_its_place_and_has_a_count_of_its_own() {
        let header = Screen::create(&unique("buttons")).unwrap();
        for (i, button) in BUTTONS.iter().enumerate() {
            assert_eq!(*button as usize, i, "{button:?}");
            assert!(i < header.header().presses.len(), "{button:?} has no count");
        }
        // The newest, THC's crash key, goes across like any other.
        let reader = Screen::open(&unique("buttons")).unwrap();
        reader.press(Button::Crash);
        assert_eq!((header.presses(Button::Crash), header.presses(Button::Attract)), (1, 0));
    }

    #[test]
    fn a_click_reaches_the_writer() {
        let name = unique("click");
        let writer = Screen::create(&name).unwrap();
        let reader = Screen::open(&name).unwrap();
        assert_eq!(writer.clicks(), 0);
        assert_eq!(reader.click(), std::process::id());
        assert_eq!(writer.clicks(), 1);
    }

    #[test]
    fn a_reader_always_gets_the_newest() {
        let name = unique("newest");
        let writer = Screen::create(&name).unwrap();
        let reader = Screen::open(&name).unwrap();
        for i in 0..10u8 {
            writer.publish(1, 1, &[i; 4]);
        }
        let mut out = [0u8; 4];
        assert_eq!(reader.latest(0, 1, 1, &mut out), Some(10));
        assert_eq!(out, [9; 4]);
    }

    #[test]
    fn what_doesnt_fit_is_refused() {
        let writer = Screen::create(&unique("big")).unwrap();
        assert!(!writer.publish(MAX_SIDE + 1, 1, &[0; (MAX_SIDE as usize + 1) * 4]));
        assert!(!writer.publish(2, 2, &[0; 4]));
        writer.publish(1, 1, &[0; 4]);
        let mut out = [0u8; 16];
        assert_eq!(writer.latest(0, 2, 2, &mut out), None, "a frame of another size is skipped");
    }

    #[test]
    fn sets_that_started_apart_draw_on_the_same_ticks() {
        // At 60 a second, a tick every 16.7 ms, on whole milliseconds rounded up.
        assert_eq!(tick(0, 60, 0), 17);
        assert_eq!(tick(16, 60, 0), 17);
        assert_eq!(tick(17, 60, 0), 34, "never the tick it's on");
        assert_eq!(tick(1000, 60, 0), 1017);
        // Two sets a few ms apart wake together.
        let (mut a, mut b) = (1_764_000_000_003, 1_764_000_000_011);
        for _ in 0..100 {
            (a, b) = (tick(a, 60, 0), tick(b, 60, 0));
            if a == b {
                break;
            }
        }
        assert_eq!(a, b, "after one frame, whatever they were doing");
        assert!((0..2000).all(|now| tick(now, 60, 0) > now && tick(now, 60, 0) - now <= 17));
        // Asked to wait, it's the first tick that far on.
        assert_eq!(tick(0, 60, 100), 100);
        assert_eq!(tick(5, 60, 100), 117);
        // A set slowed to 30 or 10 a second still draws on ticks of 60's, every other one, or every sixth.
        assert!((1..2000).all(|now| [30, 10].iter().all(|fps| {
            let t = tick(now, *fps, 0);
            tick(t - 1, 60, 0) == t
        })));
    }

    #[test]
    fn a_frame_is_only_drawn_over_slots_frames_on() {
        // With three slots, frame 7's is next written for frame 10, which is begun once 9 is up.
        assert!(!overtaken(7, 7, 3) && !overtaken(7, 8, 3), "the next frame goes somewhere else");
        assert!(overtaken(7, 9, 3) && overtaken(7, 12, 3));
        // With two (the console's link to its game), for the one after next: begun once the next is up.
        assert!(!overtaken(7, 7, 2) && overtaken(7, 8, 2));
    }
}
