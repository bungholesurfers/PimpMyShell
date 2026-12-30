//! Every set's stream in the one process: `pms-twatch --wall`. Each stream is as engine.rs plays one (its own engine, its own
//! fetching, its own proxy login), but their frames go side by side onto one surface, which is presented once for them all,
//! and Explorer shows each set its part of it.
//!
//! One surface for every four streams, that is, with a graphics device and a drawing thread for each four as well: on one device the
//! engines and the drawing take turns, a frame at a time, and with sixteen streams at Twaterama's size a round of them can take longer
//! than a frame lasts.
//!
//! The card decodes them, up to what its decoder gets through, and the processor what's over that (share.rs says which, and
//! soft.rs how). One that's to go from one to the other is started again there, unseen, beside itself, and takes its own place
//! once it's shown a few frames (`shift`): an engine can't be moved.
//!
//! Why, as measured: a player that presents its own surface asks five things of the GPU's
//! scheduler for a frame, three of them for the presenting, and each is an interrupt; and every player's frame, put up at its
//! own moment, has the desktop's compositor make a frame of its own. Seven streams this way ask half of what seven players
//! do, take a third of the kernel's time, and the compositor makes 30 frames a second for all of them, not 140.
//!
//! The daemon talks to it on stdin, a line at a time, and when stdin closes it stops. For all the streams:
//!
//!   player <which>                            as main.rs has it: for trying what happens when the engine fails
//!   room <card> <takes> <processor>           before any `play`: what an earlier wall said it `managed`
//!
//! and for one, `<slot>` being which (0 to 31: which four, and its place on their surface):
//!
//!   <slot> as <number>                        before `play` (and `proxy`): said back as it is, so that whoever reads this can tell what
//!                                             the stream that comes next says from the last words of the one before it
//!   <slot> proxy <address>                    before `play`: the proxy its video goes through, as that stream's somebody
//!   <slot> play <mapping> <event> <cap> <floor> <address>
//!                                             its screen's two handles, put in this process by the daemon, its limits and
//!                                             its master playlist
//!   <slot> stop
//!   <slot> cap, floor, mute, volume, direct, media, title       as main.rs has them
//!   <slot> video <0 or 1>                     as main.rs has it, for this stream
//!   <slot> fps <frames a second>              at most how many the taskbar's pictures show, which is the same for them all: one
//!                                             with a bigger picture up shows all it has
//!   <slot> preview <width> <height>           a bigger picture of this stream as well, on a surface of its own, for the
//!                                             set's remote to show while it's up (0 0: no longer)
//!   <slot> covered <0 or 1>                   nobody sees the taskbar's picture of it (Twaterama's over it): only the bigger
//!                                             one is kept up, the taskbar's drawn once a second meanwhile
//!
//! What it says is as main.rs has it, each line starting with its stream's slot, and
//!
//!   <slot> surface <handle> <x> <y> <width> <height> <across> <down>
//!
//! the surface its four are on, here, and the part of it that's this stream's, in pixels, with the surface's size (`<slot> surface 0`:
//! none any more);
//! `<slot> preview <handle>`, the surface its bigger picture's on (0: none any more); `<slot> late`, that its frames come too
//! late to be shown (engine.rs's `on_time`); and `<slot> crowded`, that neither the card nor the processor has room to decode it
//! as it is beside the rest, and it's to come smaller (`<slot> crowded <bits a second>`: it's started as that rendition already). A
//! stream the engine can't play says `fallback` and is over: the daemon starts a player of its own for it (main.rs), which has
//! Windows' MediaPlayer play it.
//!
//! And of them all, as it changes (share.rs): `spare <n>`, how many of those that came smaller for want of room may come a size
//! bigger again; `fits <n>`, how many streams there may be, when there turn out to be too many however small they come;
//! `decoding <card> <processor>`, how many the card's decoding and how many the processor; and `managed <card> <takes> <processor>`, how much this card's been found to take and how much the processors, for the daemon to
//! keep, and say the next time.
//!
//! A graphics card that's reset takes the devices the streams are on with it, and the engines: then it says `lost <why>`, about
//! them all, and ends, and the daemon starts every stream again on another player, with a new device.

use std::io::BufRead;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use pms_screen::Screen;
use windows::Win32::Graphics::Direct3D11::{D3D11_BOX, D3D11_MAP_READ, D3D11_MAPPED_SUBRESOURCE, ID3D11Device, ID3D11DeviceContext, ID3D11ShaderResourceView, ID3D11Texture2D};
use windows::Win32::Graphics::Dxgi::DXGI_PRESENT;
use windows::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};
use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_HIGHEST};

use crate::engine::{self, FAILS, FIRST_FRAME, FIRST_SEGMENT, NotStarted, Playing, Upkeep};
use crate::frames::{self, FINE, FPS, LEVELS, Shown};
use crate::hls::Variant;
use crate::share::{self, Order};
use crate::{R, net, say, w};

/// How many streams there's room for, and how many share a device, a drawing thread and a surface, side by side on it. The
/// taskbar's sets have the first slots, as the daemon gives them out, and Twaterama's own streams the others. With all thirty-two,
/// groups of four lose fewer frames than groups of eight; the taskbar's small pictures cost much the same either way.
pub(crate) const SLOTS: usize = 32;
const EACH: usize = 4;
/// How long a group's slots have to have been empty for their device to be let go of.
const EMPTY_FOR: Duration = Duration::from_secs(5);
/// How often a stream's part is drawn while nobody sees it.
const COVERED_EVERY: Duration = Duration::from_secs(1);
/// The pixels between two streams' parts, so that neither's edge takes on the other's colours where it's shown.
const GAP: u32 = 2;
/// The biggest a stream's bigger picture is drawn, in pixels: a display's, for Twaterama's TV that fills one.
const MOST_PREVIEW: (u32, u32) = (1920, 1080);
/// The beats a second everything's timed by.
const BEATS: u32 = 60;

/// A stream that's playing.
struct Stream {
    playing: Arc<Playing>,
    screen: Screen,
    upkeep: Upkeep,
    began: Instant,
    cap: u32,
    floor: u32,
    /// Explorer is showing this stream's part of the surface: its frames go there alone.
    direct: bool,
    /// A frame of its own is waiting to be drawn.
    new: bool,
    /// Nobody sees its part: Twaterama's bigger picture of it is in front. And when its part was last drawn.
    covered: bool,
    part_drawn: Option<Instant>,
    /// Which laying-out of the surface its part was last said for (0: none yet).
    said: u64,
    complained: bool,
    told_no_controls: bool,
    /// A bigger picture of it as well, for its set's remote: the size wanted, and the surface it's drawn on.
    preview_wanted: Option<(u32, u32)>,
    preview: Option<engine::Free<Shown>>,
    /// How loud it is, when it's heard, once it's been told.
    volume: Option<u32>,
    from: Arc<Origin>,
    /// Nobody sees any picture of it, the display being off: it's played, and not drawn.
    dark: bool,
    /// When it couldn't be moved, the last time it was tried (`shift`).
    stays: Option<Instant>,
    /// How many frames it's shown, ever: how well it's doing is what that goes up by.
    shown: u32,
    /// What's to take its place, decoded elsewhere (`shift`).
    next: Option<Next>,
    /// One's being started.
    shifting: bool,
}

/// Where a stream comes from: its address, the proxy it goes through, if it does, and the renditions it's been found to have (none
/// before it's been asked).
struct Origin {
    url: String,
    proxy: Option<String>,
    variants: Vec<Variant>,
}

impl Stream {
    /// How many of its frames are shown a second at the most (0: all): as many as the taskbar's pictures are set to, but for one with a
    /// bigger picture up.
    fn most(&self) -> u32 {
        if self.preview_wanted.is_some() { 0 } else { FPS.load(Ordering::Relaxed) }
    }
}

/// The same stream again, decoded on the other of the card and the processor: played unseen and unheard beside the one it's to
/// replace, until it's shown a few frames of its own.
struct Next {
    playing: Arc<Playing>,
    upkeep: Upkeep,
    frames: u32,
    began: Instant,
}

/// How many frames that is; and how long it has for them, before it's given up.
const NEXT_FRAMES: u32 = 5;
const NEXT_FOR: Duration = Duration::from_secs(15);
/// How long a stream that couldn't be moved is left where it is.
const STAYS: Duration = Duration::from_secs(5 * 60);

enum Slot {
    Empty,
    /// On its way: whether it's been stopped meanwhile, and what it's been told meanwhile, for when it's there.
    Starting(Arc<AtomicBool>, Vec<String>),
    Playing(Box<Stream>),
}

/// `EACH` slots, and what they share.
struct Group {
    slots: Mutex<Vec<Slot>>,
    /// The device its streams are played and drawn on, there from its first stream until it's had none for a while: as long as it
    /// is, so is the thread that draws on it.
    device: Mutex<Option<engine::Free<ID3D11Device>>>,
}

impl Group {
    /// Every slot there is, in their groups.
    fn all() -> Vec<Arc<Group>> {
        (0..SLOTS).step_by(EACH).map(|_| Arc::new(Group { slots: Mutex::new((0..EACH).map(|_| Slot::Empty).collect()), device: Mutex::new(None) })).collect()
    }

    /// Its device, made, and the thread that draws on it started, if it has none. For a stream whose slot is taken already
    /// (`Slot::Starting`), or it could be let go of again at once.
    fn device(self: &Arc<Group>) -> R<ID3D11Device> {
        let mut there = self.device.lock().map_err(|_| "its device's lock")?;
        if let Some(d) = &*there {
            return Ok(d.0.clone());
        }
        let (device, context) = frames::device()?;
        if share::on(&device) {
            say("note decoder: what this card can take is known from before");
        }
        let (group, on) = (self.clone(), engine::Free((device.clone(), context)));
        let draws = move || {
            let on = on;
            draw(&group, &on.0.0, &on.0.1);
        };
        std::thread::Builder::new().name("twatch-frames".into()).spawn(draws).map_err(|e| e.to_string())?;
        *there = Some(engine::Free(device.clone()));
        Ok(device)
    }

    /// Lets go of its device if none of its slots are in use: whether it did.
    fn let_go(&self) -> bool {
        let Ok(mut there) = self.device.lock() else { return true };
        let empty = self.slots.lock().is_ok_and(|all| all.iter().all(|s| matches!(s, Slot::Empty)));
        if empty {
            *there = None;
        }
        empty
    }
}

/// Where the `i`th stream's part is on a surface of parts `width` wide: its left. They're all at its top.
fn place(i: usize, width: u32) -> u32 {
    i as u32 * (width + GAP)
}

/// The whole surface's size, for parts of `width` by `height`.
fn whole(width: u32, height: u32) -> (u32, u32) {
    (EACH as u32 * (width + GAP), height + GAP)
}

/// How many beats apart a stream of `frames_a_second` puts its frames up, taking at most `cap` a second (0: all): often enough for
/// every one of them, though not twice as often for a rate that's a little over.
fn step(frames_a_second: f32, cap: u32) -> u64 {
    let wanted = if cap == 0 { frames_a_second } else { frames_a_second.min(cap as f32) };
    (BEATS as f32 / wanted.clamp(1.0, BEATS as f32) + 0.1) as u64
}

/// The most beats apart that `a` and `b` are both a whole number of times.
fn both(a: u64, b: u64) -> u64 {
    if b == 0 { a.max(1) } else { both(b, a % b) }
}

/// Waits for the next beat that's a multiple of `step`, by the PC's own clock: which beat it is.
fn beat(step: u64) -> u64 {
    let (mut now, mut a_second) = (0i64, 0i64);
    unsafe {
        let _ = QueryPerformanceCounter(&mut now);
        let _ = QueryPerformanceFrequency(&mut a_second);
    }
    let every = a_second.max(1) as f64 * step as f64 / f64::from(BEATS);
    let next = (now as f64 / every).floor() + 1.0;
    std::thread::sleep(Duration::from_secs_f64(((next * every - now as f64) / a_second.max(1) as f64).clamp(0.0, 1.0)));
    next as u64 * step
}

/// A group's surface, and what's drawn on the way to it: every stream's frame FINE times bigger each way on `drawn`, averaged down
/// by the GPU on `mipped`, whose last level is what's presented (frames.rs has why).
struct Atlas {
    /// A part's size.
    width: u32,
    height: u32,
    drawn: ID3D11Texture2D,
    mipped: ID3D11Texture2D,
    view: ID3D11ShaderResourceView,
    /// For a stream Explorer isn't showing straight yet: its part, read back.
    readable: ID3D11Texture2D,
    out: Vec<u8>,
    /// Straight to the taskbar: None where that can't be had, and every stream's read back.
    shown: Option<Shown>,
    /// Which laying-out this is: every new one has to be said.
    number: u64,
}

/// How long after a surface for the streams couldn't be had, or was lost, it's tried for again.
const SURFACE_AGAIN: Duration = Duration::from_secs(5);

/// Says what's `wrong` with a group's surface, unless that's what it `said` last: it's tried for again and again.
fn complain(said: &mut String, wrong: String) {
    if *said != wrong {
        say(&format!("note frames: {wrong}"));
        *said = wrong;
    }
}

impl Atlas {
    /// Without what's shown straight to the taskbar yet (`show`).
    fn new(device: &ID3D11Device, width: u32, height: u32) -> R<Atlas> {
        let (across, down) = whole(width, height);
        let drawn = frames::texture(device, across * FINE, down * FINE, false, 1)?;
        let mipped = frames::texture(device, across * FINE, down * FINE, false, LEVELS)?;
        let mut view = None;
        unsafe { device.CreateShaderResourceView(&mipped, None, Some(&mut view)) }.map_err(w)?;
        let readable = frames::texture(device, width, height, true, 1)?;
        Ok(Atlas { width, height, drawn, mipped, view: view.ok_or("no view")?, readable, out: vec![0; (width * height * 4) as usize], shown: None, number: 0 })
    }

    /// Straight to the taskbar from now on, if that can be had: as laying-out `number`.
    fn show(&mut self, device: &ID3D11Device, number: u64) -> R<()> {
        let (across, down) = whole(self.width, self.height);
        self.shown = Some(frames::shown(device, across, down).map_err(|e| format!("not straight to the taskbar: {e}"))?);
        self.number = number;
        Ok(())
    }

    /// Averages what's drawn and puts it up.
    fn present(&self, context: &ID3D11DeviceContext) -> R<()> {
        unsafe {
            context.CopySubresourceRegion(&self.mipped, 0, 0, 0, 0, &self.drawn, 0, None);
            context.GenerateMips(&self.view);
            if let Some(s) = &self.shown {
                context.CopySubresourceRegion(s.back.as_ref().ok_or("no buffer")?, 0, 0, 0, 0, &self.mipped, LEVELS - 1, None);
                s.chain.Present(0, DXGI_PRESENT(0)).ok().map_err(|e| format!("presenting: {e}"))?;
            }
        }
        Ok(())
    }

    /// The `i`th stream's part as it was last averaged, into its screen's memory.
    fn read_back(&mut self, context: &ID3D11DeviceContext, i: usize, screen: &Screen) -> R<()> {
        let left = place(i, self.width);
        let part = D3D11_BOX { left, top: 0, front: 0, right: left + self.width, bottom: self.height, back: 1 };
        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
        unsafe {
            context.CopySubresourceRegion(&self.readable, 0, 0, 0, 0, &self.mipped, LEVELS - 1, Some(&part));
            context.Map(&self.readable, 0, D3D11_MAP_READ, 0, Some(&mut mapped)).map_err(w)?;
            let pitch = mapped.RowPitch as usize;
            let bytes = std::slice::from_raw_parts(mapped.pData as *const u8, pitch * self.height as usize);
            frames::copy_rows(bytes, pitch, self.width as usize, self.height as usize, &mut self.out);
            context.Unmap(&self.readable, 0);
        }
        screen.publish(self.width, self.height, &self.out);
        Ok(())
    }
}

/// Plays what it's told to, until stdin closes.
pub(crate) fn run() -> R<()> {
    let groups = Group::all();
    let looked_after = groups.clone();
    std::thread::Builder::new().name("twatch-share".into()).spawn(move || share_out(&looked_after)).map_err(|e| e.to_string())?;
    let mut proxies: Vec<Option<String>> = vec![None; SLOTS];
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        let (first, rest) = line.split_once(' ').unwrap_or((line.as_str(), ""));
        let Ok(slot) = first.parse::<usize>() else {
            // For every stream.
            let value = rest.trim().parse().unwrap_or(0);
            if first == "player" {
                crate::player_told(rest.trim());
            } else if first == "room" {
                share::told(rest);
            } else {
                engine::told_all(first, value);
            }
            continue;
        };
        if slot >= SLOTS {
            continue;
        }
        let (word, words) = rest.split_once(' ').unwrap_or((rest, ""));
        let group = &groups[slot / EACH];
        match word {
            "as" => say(&format!("{slot} as {}", words.trim())),
            "proxy" => proxies[slot] = Some(words.trim().to_string()).filter(|p| !p.is_empty()),
            "play" => play(group, slot, words, proxies[slot].take()),
            "stop" => stop(group, slot),
            _ => {
                let Ok(mut all) = group.slots.lock() else { break };
                match &mut all[slot % EACH] {
                    Slot::Playing(stream) => tell(stream, word, words),
                    Slot::Starting(_, told) => told.push(rest.to_string()),
                    Slot::Empty => {}
                }
            }
        }
    }
    for group in &groups {
        let Ok(mut all) = group.slots.lock() else { continue };
        for slot in all.iter_mut() {
            if let Slot::Playing(stream) = std::mem::replace(slot, Slot::Empty) {
                engine::stop(&stream.playing);
            }
        }
    }
    Ok(())
}

/// Why Windows took a device away, from its reason: which says whose work it was that hung the card, when one did.
fn why_lost(code: windows_core::HRESULT) -> String {
    use windows::Win32::Graphics::Dxgi::{DXGI_ERROR_DEVICE_HUNG, DXGI_ERROR_DEVICE_REMOVED, DXGI_ERROR_DEVICE_RESET, DXGI_ERROR_DRIVER_INTERNAL_ERROR};
    let what = match code {
        DXGI_ERROR_DEVICE_HUNG => "the card hung on this player's own work",
        DXGI_ERROR_DEVICE_RESET => "the card hung on another program's work and was reset",
        DXGI_ERROR_DEVICE_REMOVED => "the card or its driver went (a reset, or the driver updated)",
        DXGI_ERROR_DRIVER_INTERNAL_ERROR => "the graphics driver failed",
        _ => "",
    };
    format!("{what} ({:#010X})", code.0 as u32)
}

/// Starts slot `slot`'s stream, on a thread of its own (it has playlists to fetch first): `words` are `play`'s.
fn play(group: &Arc<Group>, slot: usize, words: &str, proxy: Option<String>) {
    stop(group, slot);
    let mut parts = words.splitn(5, ' ');
    let mut number = || parts.next().and_then(|n| n.parse::<usize>().ok());
    let (Some(mapping), Some(event), Some(cap), Some(floor)) = (number(), number(), number(), number()) else {
        return say(&format!("{slot} failed its `play` isn't one"));
    };
    let (cap, floor, url) = (cap as u32, floor as u32, parts.next().unwrap_or_default().trim().to_string());
    // The handles are this stream's from here on, whatever becomes of it.
    let screen = match Screen::from_handles(mapping, event) {
        Ok(s) => s,
        Err(e) => return say(&format!("{slot} failed its screen: {e}")),
    };
    let stopped = Arc::new(AtomicBool::new(false));
    let Ok(mut all) = group.slots.lock() else { return };
    all[slot % EACH] = Slot::Starting(stopped.clone(), Vec::new());
    drop(all);
    let group = group.clone();
    let started = std::thread::Builder::new().name("twatch-start".into()).spawn(move || {
        let from = Origin { url, proxy, variants: Vec::new() };
        let made = (|| {
            if FAILS.load(Ordering::Relaxed) == 1 {
                return Err(NotStarted::Engine("told not to (player no-engine)".into()));
            }
            started(&group, slot, &from, cap, floor, None)
        })();
        let Ok(mut all) = group.slots.lock() else { return };
        let mine = &mut all[slot % EACH];
        // Stopped meanwhile, or another's been started in its place: this one's over.
        let ours = matches!(&*mine, Slot::Starting(flag, _) if Arc::ptr_eq(flag, &stopped));
        match made {
            Ok((playing, variants)) if ours => {
                let Slot::Starting(_, told) = std::mem::replace(mine, Slot::Empty) else { return };
                let mut stream = Stream { playing, screen, upkeep: Upkeep::new(), began: Instant::now(), cap, floor, direct: false, new: false, covered: false, part_drawn: None, said: 0, complained: false, told_no_controls: false, preview_wanted: None, preview: None, volume: None, from: Arc::new(Origin { variants, ..from }), dark: false, stays: None, shown: 0, next: None, shifting: false };
                if let Some(bandwidth) = stream.playing.smaller {
                    stream.playing.said.say(&format!("crowded {bandwidth}"));
                }
                for line in told {
                    let (word, words) = line.split_once(' ').unwrap_or((line.as_str(), ""));
                    tell(&mut stream, word, words);
                }
                *mine = Slot::Playing(Box::new(stream));
            }
            Ok((playing, _)) => engine::stop(&playing),
            Err(why) if ours => {
                *mine = Slot::Empty;
                // One that didn't come is asked for again, as ever; Windows' MediaPlayer would do no better with it.
                say(&match why {
                    NotStarted::Stream(why) => format!("{slot} failed {why}"),
                    NotStarted::Engine(why) => format!("{slot} fallback start {why}"),
                });
            }
            Err(_) => {}
        }
    });
    if started.is_err() {
        say(&format!("{slot} failed no thread to start it on"));
    }
}

/// `from`'s engine, for slot `slot`, on its group's device, with its segments being fetched; and its renditions.
fn started(group: &Arc<Group>, slot: usize, from: &Origin, cap: u32, floor: u32, on_card: Option<bool>) -> Result<(Arc<Playing>, Vec<Variant>), NotStarted> {
    let agent = from.proxy.as_deref().map(net::proxied).transpose()?.unwrap_or_else(net::direct);
    let (playing, variants) = engine::start(&agent, &from.url, &from.variants, cap, floor, &group.device()?, Some(slot as u32), on_card)?;
    let (fetching, has) = (playing.clone(), variants.clone());
    std::thread::Builder::new().name("twatch-segments".into()).spawn(move || engine::fetch(&fetching, &agent, &has)).map_err(|e| e.to_string())?;
    Ok((playing, variants))
}

/// Has slot `slot`'s stream decoded on the card from now on, or on the processor: started again there beside itself, to take its own
/// place once it's got going (`draw`). An engine can't be moved from one to the other.
fn shift(group: &Arc<Group>, slot: usize, to_card: bool) {
    let Ok(mut all) = group.slots.lock() else { return };
    let Slot::Playing(stream) = &mut all[slot % EACH] else { return };
    stream.shifting = true;
    let (was, from, cap, floor) = (Arc::downgrade(&stream.playing), stream.from.clone(), stream.cap, stream.floor);
    drop(all);
    let of = group.clone();
    let starts = move || {
        let made = started(&of, slot, &from, cap, floor, Some(to_card));
        let Ok(mut all) = of.slots.lock() else { return };
        // It may have been stopped meanwhile, or its sound asked for: then it stays where it is.
        let stream = match &mut all[slot % EACH] {
            Slot::Playing(stream) if was.upgrade().is_some_and(|was| Arc::ptr_eq(&was, &stream.playing)) => {
                stream.shifting = false;
                Some(stream).filter(|s| s.playing.said.muted.load(Ordering::Relaxed))
            }
            _ => None,
        };
        match (made, stream) {
            (Ok((playing, _)), Some(stream)) => {
                // What it's been told since it was asked for, and what a new one isn't started with.
                for (word, value) in [("cap", Some(stream.cap)), ("floor", Some(stream.floor)), ("volume", stream.volume)] {
                    if let Some(value) = value {
                        let _ = engine::told(&playing, word, value, &mut stream.cap, &mut stream.floor);
                    }
                }
                stream.next = Some(Next { playing, upkeep: Upkeep::new(), frames: 0, began: Instant::now() });
            }
            (Ok((playing, _)), None) => {
                drop(all);
                stop_aside(playing);
            }
            (Err(e), Some(stream)) => {
                stream.stays = Some(Instant::now());
                stream.playing.said.say(&format!("note decoder: it stays where it is: {e}"));
            }
            (Err(_), None) => {}
        }
    };
    if std::thread::Builder::new().name("twatch-start".into()).spawn(starts).is_err()
        && let Ok(mut all) = group.slots.lock()
        && let Slot::Playing(stream) = &mut all[slot % EACH]
    {
        stream.shifting = false;
    }
}

/// Stops an engine, on a thread of its own: it takes a while, and other streams' pictures would wait for it.
fn stop_aside(playing: Arc<Playing>) {
    // It says nothing more from here on: its slot may be another's in a moment.
    engine::over(&playing);
    let left = playing.clone();
    if std::thread::Builder::new().name("twatch-stop".into()).spawn(move || engine::stop(&playing)).is_err() {
        engine::stop(&left);
    }
}

/// Looks after what's to take `stream`'s place, and has it take it once it's shown a few frames.
fn take_over(stream: &mut Stream) {
    let Some(next) = &mut stream.next else { return };
    let gone = engine::look_after(&next.playing, &mut next.upkeep).is_err() || next.began.elapsed() > NEXT_FOR;
    if !gone && next.playing.said.shown.load(Ordering::Acquire) && engine::tick(&next.playing, &mut next.upkeep) {
        next.frames += 1;
    }
    if gone {
        if let Some(next) = stream.next.take() {
            stop_aside(next.playing);
            stream.stays = Some(Instant::now());
            stream.playing.said.say("note decoder: it stays where it is: no picture came of it elsewhere");
        }
    } else if next.frames >= NEXT_FRAMES
        && let Some(next) = stream.next.take()
    {
        let was = stream.playing.rendition().bandwidth;
        stop_aside(std::mem::replace(&mut stream.playing, next.playing));
        stream.upkeep = next.upkeep;
        stream.playing.said.unseen.store(false, Ordering::Release);
        // It came to its stream's end in the wings, where nothing it says is heard.
        if stream.playing.said.finished.load(Ordering::Acquire) {
            stream.playing.said.say("ended");
        }
        let is = stream.playing.rendition().bandwidth;
        if is != was {
            stream.playing.said.say(&format!("rate {is}"));
        }
        stream.playing.said.say(&format!("note decoder: on the {} from now on", if stream.playing.on_card { "card" } else { "processor" }));
    }
}

/// How long after a stream's gone up to more frames a second it may be showing what it had in hand from before: fewer of them.
const FROM_BEFORE: Duration = Duration::from_secs(12);

/// Every second, while anything's playing: whether the card and the processors keep up with what they're given, and what's to be
/// done if not (share.rs).
fn share_out(groups: &[Arc<Group>]) {
    let (mut decoders, mut processors) = (None::<Option<share::Decoders>>, share::Processors::default());
    // How many frames each had shown by the last look; how many a second it should, and did before, and when that changed.
    let mut were = [0u32; SLOTS];
    let mut rates = [(0.0f32, 0.0f32, None::<Instant>); SLOTS];
    // What was last said, of each kind.
    let (mut spare, mut fits, mut decoding) = (u32::MAX, None, (0, 0));
    // And of each stream, by when it began: whether it's decoded on the card.
    let mut ons = [None::<(Instant, bool)>; SLOTS];
    let mut last = Instant::now();
    loop {
        std::thread::sleep(share::EVERY);
        let took = std::mem::replace(&mut last, Instant::now()).elapsed();
        let card_decodes = share::card_decodes();
        let (mut streams, mut starting) = (Vec::new(), Vec::new());
        for (first, group) in groups.iter().enumerate().map(|(i, g)| (i * EACH, g)) {
            let Ok(all) = group.slots.lock() else { return };
            for (i, slot) in all.iter().enumerate() {
                if matches!(slot, Slot::Starting(..)) {
                    starting.push(first + i);
                }
                let Slot::Playing(s) = slot else { continue };
                let (slot, rendition, cap) = (first + i, s.playing.rendition(), s.most());
                let rate = &mut rates[slot];
                if rendition.frames != rate.0 {
                    *rate = (rendition.frames, rate.0, Some(Instant::now()));
                }
                let frames = if rate.1 > 0.0 && rate.2.is_some_and(|at| at.elapsed() < FROM_BEFORE) { rate.0.min(rate.1) } else { rate.0 };
                let wanted = if cap > 0 { frames.min(cap as f32) } else { frames }.min(BEATS as f32);
                let (moving, muted) = (s.shifting || s.next.is_some(), s.playing.said.muted.load(Ordering::Relaxed));
                let new = s.began.elapsed() < Duration::from_secs(8);
                let on_card = s.playing.on_card && card_decodes;
                if ons[slot] != Some((s.began, on_card)) {
                    ons[slot] = Some((s.began, on_card));
                    s.playing.said.say(if on_card { "on card" } else { "on processor" });
                }
                let shown = s.shown.wrapping_sub(were[slot]) as f32 / (wanted * took.as_secs_f32()).max(1.0);
                streams.push(share::Stream {
                    slot,
                    work: rendition.work,
                    on_card,
                    moves: s.playing.either && !moving && muted && s.stays.is_none_or(|at| at.elapsed() > STAYS),
                    shrinks: !moving && muted,
                    seen: s.preview_wanted.map_or(0, |(width, height)| width * height),
                    new,
                    less: s.playing.less(),
                    shown: (!new && !s.playing.waits() && s.upkeep.supplied(2 * took)).then_some(shown),
                });
                were[slot] = s.shown;
            }
        }
        let busy_processors = processors.busy();
        let none = streams.is_empty();
        let on_card = streams.iter().filter(|s| s.on_card).count();
        let by = (on_card, streams.len() - on_card);
        if decoding != by {
            decoding = by;
            say(&format!("decoding {} {}", by.0, by.1));
        }
        share::there(streams, &starting);
        if none {
            decoders = None;
            continue;
        }
        if !engine::picture_wanted() {
            continue;
        }
        if decoders.is_none() {
            let device = groups.iter().find_map(|g| g.device.lock().ok().and_then(|d| d.as_ref().map(|d| d.0.clone())));
            decoders = device.map(|d| share::Decoders::of(&d));
            if matches!(decoders, Some(None)) {
                say("note decoder: Windows doesn't say how busy the card's is, so it's told by the frames that are shown");
            }
        }
        let busy = decoders.as_mut().and_then(|d| d.as_mut()).and_then(share::Decoders::busy);
        let looked = share::look(busy, busy_processors);
        for order in looked.orders {
            match order {
                Order::ToCard(slot) => shift(&groups[slot / EACH], slot, true),
                Order::ToProcessor(slot) => shift(&groups[slot / EACH], slot, false),
                Order::Smaller(slot) => {
                    if let Ok(all) = groups[slot / EACH].slots.lock()
                        && let Slot::Playing(s) = &all[slot % EACH]
                    {
                        s.playing.said.say("crowded");
                    }
                }
            }
        }
        if spare != looked.spare {
            spare = looked.spare;
            say(&format!("spare {spare}"));
        }
        if fits != looked.fits {
            fits = looked.fits;
            say(&format!("fits {}", fits.unwrap_or(SLOTS)));
        }
        if let Some((card, takes, processor)) = looked.found {
            say(&format!("managed {card} {takes:.0} {processor:.0}"));
        }
    }
}

/// Stops slot `slot`'s stream, if it has one.
fn stop(group: &Group, slot: usize) {
    let Ok(mut all) = group.slots.lock() else { return };
    let was = std::mem::replace(&mut all[slot % EACH], Slot::Empty);
    // Not with the others' pictures waiting.
    drop(all);
    match was {
        Slot::Playing(stream) => {
            // Whoever says so has other streams to tell things.
            let stream = *stream;
            if let Some(next) = stream.next {
                stop_aside(next.playing);
            }
            stop_aside(stream.playing);
        }
        Slot::Starting(stopped, _) => stopped.store(true, Ordering::Release),
        Slot::Empty => {}
    }
}

/// What one stream's told.
fn tell(stream: &mut Stream, word: &str, words: &str) {
    let value: u32 = words.trim().parse().unwrap_or(0);
    let done: R<()> = match word {
        "direct" => {
            stream.direct = value != 0;
            Ok(())
        }
        "preview" => {
            let mut sizes = words.split_whitespace().filter_map(|n| n.parse::<u32>().ok());
            let size = (sizes.next().unwrap_or(0).min(MOST_PREVIEW.0), sizes.next().unwrap_or(0).min(MOST_PREVIEW.1));
            stream.preview_wanted = Some(size).filter(|(width, height)| *width > 0 && *height > 0);
            Ok(())
        }
        "covered" => {
            stream.covered = value != 0;
            Ok(())
        }
        "video" => {
            stream.dark = value == 0;
            Ok(())
        }
        "fps" => {
            engine::told_all(word, value);
            Ok(())
        }
        // Windows' media controls are MediaPlayer's: the engine doesn't put itself there.
        "media" if value != 0 && !stream.told_no_controls => {
            stream.told_no_controls = true;
            Err("Windows' media controls come only with Windows' MediaPlayer".into())
        }
        _ => {
            if word == "volume" {
                stream.volume = Some(value);
            }
            if word == "mute" && value == 0 {
                // It's the one that's heard now, and stays where it is.
                if let Some(next) = stream.next.take() {
                    stop_aside(next.playing);
                }
            } else if let Some(next) = &stream.next {
                let _ = engine::told(&next.playing, word, value, &mut stream.cap, &mut stream.floor);
            }
            engine::told(&stream.playing, word, value, &mut stream.cap, &mut stream.floor).map(|_| ())
        }
    };
    if let Err(e) = done {
        stream.playing.said.say(&format!("note {word}: {e}"));
    }
}

/// Why a stream that hasn't shown its first frame is over, if it is: what to say of it.
fn never_started(stream: &Stream) -> Option<String> {
    if stream.playing.said.gone.load(Ordering::Acquire) {
        return Some(engine::NO_PLAYLIST.into());
    }
    if let Some(why) = stream.playing.said.failed() {
        return Some(format!("fallback start {why}"));
    }
    let first = stream.playing.first_segment.lock().ok().and_then(|f| *f);
    if first.is_some_and(|at| at.elapsed() > FIRST_FRAME) {
        return Some(format!("fallback picture no picture {} s after its first segment", FIRST_FRAME.as_secs()));
    }
    // A stream that doesn't come at all (a proxy that won't) isn't the engine's doing: the daemon tries again, as ever.
    (first.is_none() && stream.began.elapsed() > FIRST_SEGMENT).then(|| format!("failed no segment came in {} s", FIRST_SEGMENT.as_secs()))
}

/// The stream's new frame onto its bigger picture as well, if its set's remote wants one: on a surface of its own, made (and
/// said) when it's first wanted or wanted another size, and let go of (and said) when it's no longer wanted. Presented by
/// itself: it's one stream, for as long as a remote's up.
fn bigger(stream: &mut Stream, device: &ID3D11Device) {
    let Some((width, height)) = stream.preview_wanted else {
        if stream.preview.take().is_some() {
            stream.playing.said.say("preview 0");
        }
        return;
    };
    if stream.preview.as_ref().is_none_or(|s| (s.0.width, s.0.height) != (width, height)) {
        stream.preview = match frames::shown(device, width, height) {
            Ok(s) => {
                stream.playing.said.say(&format!("preview {}", s.handle.0 as usize));
                Some(engine::Free(s))
            }
            Err(e) => {
                stream.playing.said.say(&format!("note frames: no bigger picture for the remote: {e}"));
                stream.playing.said.say("preview 0");
                stream.preview_wanted = None;
                None
            }
        };
    }
    let Some(engine::Free(s)) = &stream.preview else { return };
    let drawn = s.back.as_ref().ok_or_else(|| "no buffer".to_string()).and_then(|back| engine::transfer(&stream.playing, back, 0, 0, width, height)).and_then(|()| unsafe { s.chain.Present(0, DXGI_PRESENT(0)) }.ok().map_err(|e| format!("presenting: {e}")));
    if drawn.is_err() {
        stream.preview = None;
        stream.preview_wanted = None;
        stream.playing.said.say("preview 0");
    }
}

/// A group's frames onto its surface, on the beat, until it's had no streams for a while.
fn draw(group: &Group, device: &ID3D11Device, context: &ID3D11DeviceContext) {
    // Ahead of the threads that decode, and whatever else is at work: it's little, and it has a time to be done by.
    let _ = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST) };
    // Its surface, how many there have been, when one was last tried for, and what was last said to be wrong with it.
    let (mut atlas, mut made, mut tried, mut said) = (None::<Atlas>, 0u64, None::<Instant>, String::new());
    let mut every = 3;
    let began = Instant::now();
    let mut used = Instant::now();
    loop {
        let now = beat(every);
        let Ok(mut all) = group.slots.lock() else { return };
        if all.iter().any(|s| !matches!(s, Slot::Empty)) {
            used = Instant::now();
        } else if used.elapsed() > EMPTY_FOR {
            drop(all);
            if group.let_go() {
                return;
            }
            continue;
        }
        // The card's been reset, or its driver's gone: nothing on this device works again, so nothing here can go on. Said
        // before any engine's failing is blamed on the engine.
        let lost = match unsafe { device.GetDeviceRemovedReason() } {
            Err(e) => Some(e.code()),
            // Trying out what follows (`player loses`): as if the card were reset 25 s in.
            Ok(()) if engine::FAILS.load(Ordering::Relaxed) == 4 && began.elapsed() > Duration::from_secs(25) => Some(windows::Win32::Graphics::Dxgi::DXGI_ERROR_DEVICE_RESET),
            Ok(()) => None,
        };
        if let Some(code) = lost {
            crate::say(&format!("lost {}", why_lost(code)));
            std::process::exit(0);
        }
        // The parts are the size the screens want: one size for all, the biggest asked for.
        let size = all.iter().filter_map(|s| if let Slot::Playing(stream) = s { stream.screen.wanted() } else { None }).reduce(|a, b| (a.0.max(b.0), a.1.max(b.1)));
        if let Some((width, height)) = size {
            let other_size = atlas.as_ref().is_some_and(|a| (a.width, a.height) != (width, height));
            let lacking = atlas.as_ref().is_none_or(|a| a.shown.is_none()) && tried.is_none_or(|at| at.elapsed() >= SURFACE_AGAIN);
            if other_size || lacking {
                (tried, made) = (Some(Instant::now()), made + 1);
                if other_size || atlas.is_none() {
                    atlas = Atlas::new(device, width, height).inspect_err(|e| complain(&mut said, format!("no surface for the streams: {e}"))).ok();
                }
                if let Some(Err(e)) = atlas.as_mut().map(|a| a.show(device, made)) {
                    complain(&mut said, e);
                }
            }
        }
        let mut beats = None::<u64>;
        let mut fresh = [false; EACH];
        for (i, slot) in all.iter_mut().enumerate() {
            let Slot::Playing(stream) = slot else { continue };
            take_over(stream);
            let playing = stream.playing.clone();
            let mine = step(playing.frames_a_second(), stream.most());
            beats = Some(beats.map_or(mine, |beats| both(beats, mine)));
            let shown = playing.said.shown.load(Ordering::Acquire);
            let over = match engine::look_after(&playing, &mut stream.upkeep) {
                Err(why) => Some(format!("fallback stopped {why}")),
                Ok(()) if !shown => never_started(stream),
                Ok(()) => None,
            };
            if let Some(why) = over {
                playing.said.say(&why);
                stop_aside(playing);
                if let Some(next) = stream.next.take() {
                    stop_aside(next.playing);
                }
                *slot = Slot::Empty;
                continue;
            }
            if now.is_multiple_of(mine) {
                // A frame before the engine's said it has its first isn't one to show.
                let new = engine::tick(&playing, &mut stream.upkeep) && shown;
                stream.shown = stream.shown.wrapping_add(new.into());
                stream.new |= new;
            }
            // (Dark, its frames are let go of: the daemon doesn't go by them till the display's back.)
            let Some(a) = atlas.as_ref().filter(|_| !stream.dark) else {
                stream.new = false;
                continue;
            };
            if std::mem::take(&mut stream.new) {
                bigger(stream, device);
                // Counted all the same: the daemon goes by that to know it's playing.
                if stream.covered && stream.preview.is_some() && stream.said == a.number && stream.part_drawn.is_some_and(|at| at.elapsed() < COVERED_EVERY) {
                    stream.screen.counted();
                    continue;
                }
                stream.part_drawn = Some(Instant::now());
                match engine::transfer(&playing, &a.drawn, place(i, a.width) * FINE, 0, a.width * FINE, a.height * FINE) {
                    Ok(()) => fresh[i] = true,
                    Err(e) if !stream.complained => {
                        playing.said.say(&format!("note frame: {e}"));
                        stream.complained = true;
                    }
                    Err(_) => {}
                }
            }
        }
        // With nothing playing, three beats at a time.
        every = beats.unwrap_or(3);
        if fresh.contains(&true) && let Some(a) = atlas.as_mut() {
            if let Err(e) = a.present(context) {
                complain(&mut said, e);
                (a.shown, tried) = (None, Some(Instant::now()));
            }
            for (i, slot) in all.iter_mut().enumerate() {
                // Only those with a frame of their own: one counted for another's would hide that it's stopped.
                let Slot::Playing(stream) = slot else { continue };
                if !fresh[i] {
                    continue;
                }
                // Its part's said once there's something of its own on it: what was there before was another stream's.
                if let Some(s) = a.shown.as_ref().filter(|_| stream.said != a.number) {
                    let (left, (across, down)) = (place(i, a.width), whole(a.width, a.height));
                    stream.playing.said.say(&format!("surface {} {left} 0 {} {} {across} {down}", s.handle.0 as usize, a.width, a.height));
                    stream.said = a.number;
                }
                if stream.direct && a.shown.is_some() {
                    stream.screen.counted();
                } else if let Err(e) = a.read_back(context, i, &stream.screen)
                    && !stream.complained
                {
                    stream.playing.said.say(&format!("note frame: {e}"));
                    stream.complained = true;
                }
            }
        }
        // The surface they were said to be on is gone, with none in its place: whatever shows it would keep its last picture, and
        // goes by their screens again till there's another.
        if atlas.as_ref().is_none_or(|a| a.shown.is_none()) {
            for slot in all.iter_mut() {
                if let Slot::Playing(stream) = slot
                    && stream.said != 0
                {
                    stream.said = 0;
                    stream.playing.said.say("surface 0");
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_slot_has_a_part_of_its_own_on_the_surface() {
        let (width, height) = (85, 48);
        let (across, down) = whole(width, height);
        assert_eq!((across, down), (EACH as u32 * 87, 50));
        let parts: Vec<u32> = (0..EACH).map(|i| place(i, width)).collect();
        assert_eq!(parts[0], 0);
        for (i, left) in parts.iter().enumerate() {
            assert!(left + width <= across, "slot {i} is on it");
            assert!(parts.get(i + 1).is_none_or(|next| left + width + GAP <= *next), "slot {i} and the next keep their gap");
        }
        let groups = Group::all();
        assert_eq!(groups.len() * EACH, SLOTS);
        assert!(groups.iter().all(|g| g.slots.lock().unwrap().len() == EACH), "every slot's in one");
    }

    #[test]
    fn a_stream_puts_its_frames_up_on_the_beats_its_rate_and_the_cap_give() {
        assert_eq!(step(30.0, 0), 2, "30 a second: every other beat");
        assert_eq!(step(60.0, 0), 1);
        assert_eq!(step(29.97, 0), 2);
        assert_eq!(step(60.0, 30), 2, "capped");
        assert_eq!(step(30.0, 15), 4);
        assert_eq!(step(30.0, 60), 2, "a cap over what there is changes nothing");
        assert_eq!(step(25.0, 0), 2);
        assert_eq!(step(30.0, 1), 60);
        // Never fewer looks than frames: the engine lets go of one nobody asked for.
        for rate in [10.0, 12.0, 20.0, 23.976, 24.0, 25.0, 29.97, 30.0, 36.0, 40.0, 48.0, 50.0, 59.94, 60.0] {
            assert!(BEATS as f32 / step(rate, 0) as f32 >= rate * 0.999, "{rate}");
        }
        assert_eq!((step(24.0, 0), step(20.0, 0), step(120.0, 0)), (2, 3, 1));
        // Streams of different rates side by side are each looked at on every beat of their own.
        assert_eq!((both(2, 3), both(2, 4), both(1, 5), both(3, 3)), (1, 2, 1, 3));
    }
}
