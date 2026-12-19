//! Every set's stream in the one process: `pms-twatch --wall`. Each stream is as engine.rs plays one (its own engine, its own
//! fetching, its own proxy login), but their frames go side by side onto one surface, which is presented once for them all,
//! and Explorer shows each set its part of it.
//!
//! Why, as measured: a player that presents its own surface asks five things of the GPU's
//! scheduler for a frame, three of them for the presenting, and each is an interrupt; and every player's frame, put up at its
//! own moment, has the desktop's compositor make a frame of its own. Seven streams this way ask half of what seven players
//! do, take a third of the kernel's time, and the compositor makes 30 frames a second for all of them, not 140.
//!
//! The daemon talks to it on stdin, a line at a time, and when stdin closes it stops. For all the streams:
//!
//!   video <0 or 1>, fps <frames a second>     as main.rs has them
//!   player <which>                            as main.rs has it: for trying what happens when the engine fails
//!
//! and for one, `<slot>` being which (0 to 31: its place on the surface):
//!
//!   <slot> proxy <address>                    before `play`: the proxy its video goes through, as that stream's somebody
//!   <slot> play <mapping> <event> <cap> <floor> <address>
//!                                             its screen's two handles, put in this process by the daemon, its limits and
//!                                             its master playlist
//!   <slot> stop
//!   <slot> cap, floor, mute, volume, direct, media, title       as main.rs has them
//!   <slot> preview <width> <height>           a bigger picture of this stream as well, on a surface of its own, for the
//!                                             set's remote to show while it's up (0 0: no longer)
//!
//! What it says is as main.rs has it, each line starting with its stream's slot, and
//!
//!   <slot> surface <handle> <x> <y> <width> <height> <across> <down>
//!
//! the surface every stream's on, here, and the part of it that's this stream's, in pixels, with the surface's size; and
//! `<slot> preview <handle>`, the surface its bigger picture's on (0: none any more). A
//! stream the engine can't play says `fallback` and is over: the daemon starts a player of its own for it (main.rs), which
//! has Windows' MediaPlayer play it.
//!
//! A graphics card that's reset takes the device every stream's on with it, and the engines: then it says `lost <why>`, about
//! them all, and ends, and the daemon starts every stream again on another player, with a new device.

use std::io::BufRead;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use pms_screen::Screen;
use windows::Win32::Graphics::Direct3D11::{D3D11_BOX, D3D11_MAP_READ, D3D11_MAPPED_SUBRESOURCE, ID3D11Device, ID3D11DeviceContext, ID3D11ShaderResourceView, ID3D11Texture2D};
use windows::Win32::Graphics::Dxgi::DXGI_PRESENT;
use windows::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};

use crate::engine::{self, FAILS, FIRST_FRAME, FIRST_SEGMENT, Playing, Upkeep};
use crate::frames::{self, FINE, FPS, LEVELS, Shown};
use crate::{R, net, say, w};

/// How many streams there's room for, and how many go across the surface: it has as many rows as the streams there are
/// need, and grows by one when another's needed (the daemon gives out the lowest slot that's free), so that a few sets
/// don't pay for a surface big enough for all there could ever be.
pub(crate) const SLOTS: usize = 32;
const ACROSS: u32 = 8;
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
    /// A frame of its own is waiting to be drawn; and one's been drawn, so there's something of its own to show.
    new: bool,
    drawn: bool,
    /// Which laying-out of the surface its part was last said for (0: none yet).
    said: u64,
    complained: bool,
    told_no_controls: bool,
    /// A bigger picture of it as well, for its set's remote: the size wanted, and the surface it's drawn on.
    preview_wanted: Option<(u32, u32)>,
    preview: Option<engine::Free<Shown>>,
}

enum Slot {
    Empty,
    /// On its way: whether it's been stopped meanwhile, and what it's been told meanwhile, for when it's there.
    Starting(Arc<AtomicBool>, Vec<String>),
    Playing(Box<Stream>),
}

type Slots = Arc<Mutex<Vec<Slot>>>;

/// Where slot `i`'s part is on a surface of parts `width` by `height`: its left and top.
fn place(i: usize, width: u32, height: u32) -> (u32, u32) {
    ((i as u32 % ACROSS) * (width + GAP), (i as u32 / ACROSS) * (height + GAP))
}

/// The whole surface's size, for `rows` rows of parts of `width` by `height`.
fn whole(width: u32, height: u32, rows: u32) -> (u32, u32) {
    (ACROSS * (width + GAP), rows * (height + GAP))
}

/// How many rows it takes for slot `highest` to be on the surface.
fn rows_for(highest: usize) -> u32 {
    highest as u32 / ACROSS + 1
}

/// How many beats apart a stream of `frames_a_second` puts its frames up, taking at most `cap` a second (0: all).
fn step(frames_a_second: f32, cap: u32) -> u64 {
    let wanted = if cap == 0 { frames_a_second } else { frames_a_second.min(cap as f32) };
    (BEATS as f32 / wanted.clamp(1.0, BEATS as f32)).round().max(1.0) as u64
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

/// The surface, and what's drawn on the way to it: every stream's frame FINE times bigger each way on `drawn`, averaged down
/// by the GPU on `mipped`, whose last level is what's presented (frames.rs has why).
struct Atlas {
    /// A part's size, and how many rows of them there are.
    width: u32,
    height: u32,
    rows: u32,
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

impl Atlas {
    fn new(device: &ID3D11Device, width: u32, height: u32, rows: u32, number: u64) -> R<Atlas> {
        let (across, down) = whole(width, height, rows);
        let drawn = frames::texture(device, across * FINE, down * FINE, false, 1)?;
        let mipped = frames::texture(device, across * FINE, down * FINE, false, LEVELS)?;
        let mut view = None;
        unsafe { device.CreateShaderResourceView(&mipped, None, Some(&mut view)) }.map_err(w)?;
        let readable = frames::texture(device, width, height, true, 1)?;
        let shown = match frames::shown(device, across, down) {
            Ok(s) => Some(s),
            Err(e) => {
                say(&format!("note frames: not straight to the taskbar: {e}"));
                None
            }
        };
        Ok(Atlas { width, height, rows, drawn, mipped, view: view.ok_or("no view")?, readable, out: vec![0; (width * height * 4) as usize], shown, number })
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

    /// Slot `i`'s part as it was last averaged, into its screen's memory.
    fn read_back(&mut self, context: &ID3D11DeviceContext, i: usize, screen: &Screen) -> R<()> {
        let (left, top) = place(i, self.width, self.height);
        let part = D3D11_BOX { left, top, front: 0, right: left + self.width, bottom: top + self.height, back: 1 };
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
    let (device, context) = frames::device()?;
    let slots: Slots = Arc::new(Mutex::new((0..SLOTS).map(|_| Slot::Empty).collect()));
    {
        let (slots, device) = (slots.clone(), device.clone());
        let context = engine::Free(context);
        std::thread::Builder::new().name("twatch-frames".into()).spawn(move || draw(&slots, &device, &context.0)).map_err(|e| e.to_string())?;
    }
    let mut proxies: Vec<Option<String>> = vec![None; SLOTS];
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        let (first, rest) = line.split_once(' ').unwrap_or((line.as_str(), ""));
        let Ok(slot) = first.parse::<usize>() else {
            // For every stream.
            let value = rest.trim().parse().unwrap_or(0);
            if first == "player" {
                crate::player_told(rest.trim());
            } else {
                engine::told_all(first, value);
            }
            continue;
        };
        if slot >= SLOTS {
            continue;
        }
        let (word, words) = rest.split_once(' ').unwrap_or((rest, ""));
        match word {
            "proxy" => proxies[slot] = Some(words.trim().to_string()).filter(|p| !p.is_empty()),
            "play" => play(&slots, &device, slot, words, proxies[slot].take()),
            "stop" => stop(&slots, slot),
            _ => {
                let Ok(mut all) = slots.lock() else { break };
                match &mut all[slot] {
                    Slot::Playing(stream) => tell(stream, word, words),
                    Slot::Starting(_, told) => told.push(rest.to_string()),
                    Slot::Empty => {}
                }
            }
        }
    }
    if let Ok(mut all) = slots.lock() {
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
fn play(slots: &Slots, device: &ID3D11Device, slot: usize, words: &str, proxy: Option<String>) {
    stop(slots, slot);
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
    let Ok(mut all) = slots.lock() else { return };
    all[slot] = Slot::Starting(stopped.clone(), Vec::new());
    drop(all);
    let (slots, device) = (slots.clone(), engine::Free(device.clone()));
    let started = std::thread::Builder::new().name("twatch-start".into()).spawn(move || {
        let device = device;
        let made = (|| {
            if FAILS.load(Ordering::Relaxed) == 1 {
                return Err("told not to (player no-engine)".to_string());
            }
            let agent = proxy.as_deref().map(net::proxied).transpose()?.unwrap_or_else(net::direct);
            let (playing, variants) = engine::start(&agent, &url, cap, floor, &device.0, Some(slot as u32))?;
            let fetching = playing.clone();
            std::thread::Builder::new().name("twatch-segments".into()).spawn(move || engine::fetch(&fetching, &agent, &variants)).map_err(|e| e.to_string())?;
            Ok(playing)
        })();
        let Ok(mut all) = slots.lock() else { return };
        // Stopped meanwhile, or another's been started in its place: this one's over.
        let ours = matches!(&all[slot], Slot::Starting(flag, _) if Arc::ptr_eq(flag, &stopped));
        match made {
            Ok(playing) if ours => {
                let Slot::Starting(_, told) = std::mem::replace(&mut all[slot], Slot::Empty) else { return };
                let mut stream = Stream { playing, screen, upkeep: Upkeep::new(), began: Instant::now(), cap, floor, direct: false, new: false, drawn: false, said: 0, complained: false, told_no_controls: false, preview_wanted: None, preview: None };
                for line in told {
                    let (word, words) = line.split_once(' ').unwrap_or((line.as_str(), ""));
                    tell(&mut stream, word, words);
                }
                all[slot] = Slot::Playing(Box::new(stream));
            }
            Ok(playing) => engine::stop(&playing),
            Err(why) if ours => {
                all[slot] = Slot::Empty;
                say(&format!("{slot} fallback start {why}"));
            }
            Err(_) => {}
        }
    });
    if started.is_err() {
        say(&format!("{slot} failed no thread to start it on"));
    }
}

/// Stops slot `slot`'s stream, if it has one.
fn stop(slots: &Slots, slot: usize) {
    let Ok(mut all) = slots.lock() else { return };
    match std::mem::replace(&mut all[slot], Slot::Empty) {
        Slot::Playing(stream) => engine::stop(&stream.playing),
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
        // Windows' media controls are MediaPlayer's: the engine doesn't put itself there.
        "media" if value != 0 && !stream.told_no_controls => {
            stream.told_no_controls = true;
            Err("Windows' media controls come only with Windows' MediaPlayer".into())
        }
        _ => engine::told(&stream.playing, word, value, &mut stream.cap, &mut stream.floor).map(|_| ()),
    };
    if let Err(e) = done {
        stream.playing.said.say(&format!("note {word}: {e}"));
    }
}

/// Why a stream that hasn't shown its first frame is over, if it is: what to say of it.
fn never_started(stream: &Stream) -> Option<String> {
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

/// Every stream's frames onto the surface, on the beat, until the process ends.
fn draw(slots: &Slots, device: &ID3D11Device, context: &ID3D11DeviceContext) {
    let (mut atlas, mut made) = (None::<Atlas>, 0u64);
    let mut every = 3;
    let began = Instant::now();
    loop {
        let now = beat(every);
        let Ok(mut all) = slots.lock() else { return };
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
        let (cap, wanted) = (FPS.load(Ordering::Relaxed), engine::picture_wanted());
        // The parts are the size the screens want: one size for all, the biggest asked for.
        let size = all.iter().filter_map(|s| if let Slot::Playing(stream) = s { stream.screen.wanted() } else { None }).reduce(|a, b| (a.0.max(b.0), a.1.max(b.1)));
        // And as many rows as the highest slot in use needs: more when another's needed, never fewer while it lasts (a
        // new surface is every set's picture taken up again by Explorer).
        let highest = all.iter().rposition(|s| !matches!(s, Slot::Empty)).unwrap_or(0);
        let rows = rows_for(highest).max(atlas.as_ref().map_or(1, |a| a.rows));
        if let Some((width, height)) = size
            && atlas.as_ref().is_none_or(|a| (a.width, a.height, a.rows) != (width, height, rows))
        {
            made += 1;
            atlas = match Atlas::new(device, width, height, rows, made) {
                Ok(a) => Some(a),
                Err(e) => {
                    say(&format!("note frames: no surface for the streams: {e}"));
                    None
                }
            };
        }
        // With no picture wanted, or nothing playing, three beats at a time: the engines are still asked for their frames.
        every = 3;
        let mut dirty = false;
        for (i, slot) in all.iter_mut().enumerate() {
            let Slot::Playing(stream) = slot else { continue };
            let playing = stream.playing.clone();
            let mine = step(playing.frames_a_second(), cap);
            if wanted {
                every = if every == 3 { mine } else { every.min(mine) };
            }
            let shown = playing.said.shown.load(Ordering::Acquire);
            let over = match engine::look_after(&playing, &mut stream.upkeep) {
                Err(why) => Some(format!("fallback stopped {why}")),
                Ok(()) if !shown => never_started(stream),
                Ok(()) => None,
            };
            if let Some(why) = over {
                playing.said.say(&why);
                engine::stop(&playing);
                *slot = Slot::Empty;
                continue;
            }
            if !wanted || now.is_multiple_of(mine) {
                // A frame before the engine's said it has its first isn't one to show.
                stream.new |= engine::tick(&playing, &mut stream.upkeep) && shown;
            }
            let Some(a) = atlas.as_ref().filter(|_| wanted) else {
                stream.new = false;
                continue;
            };
            if std::mem::take(&mut stream.new) {
                let (left, top) = place(i, a.width, a.height);
                bigger(stream, device);
                match engine::transfer(&playing, &a.drawn, left * FINE, top * FINE, a.width * FINE, a.height * FINE) {
                    Ok(()) => (dirty, stream.drawn) = (true, true),
                    Err(e) if !stream.complained => {
                        playing.said.say(&format!("note frame: {e}"));
                        stream.complained = true;
                    }
                    Err(_) => {}
                }
            }
        }
        if dirty && let Some(a) = atlas.as_mut() {
            if let Err(e) = a.present(context) {
                say(&format!("note frames: {e}"));
                a.shown = None;
            }
            for (i, slot) in all.iter_mut().enumerate() {
                let Slot::Playing(stream) = slot else { continue };
                if !stream.drawn {
                    continue;
                }
                // Its part's said once there's something of its own on it: what was there before was another stream's.
                if let Some(s) = a.shown.as_ref().filter(|_| stream.said != a.number) {
                    let ((left, top), (across, down)) = (place(i, a.width, a.height), whole(a.width, a.height, a.rows));
                    stream.playing.said.say(&format!("surface {} {left} {top} {} {} {across} {down}", s.handle.0 as usize, a.width, a.height));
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
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_slot_has_a_part_of_its_own_on_the_surface() {
        let (width, height) = (85, 48);
        let (across, down) = whole(width, height, rows_for(SLOTS - 1));
        assert_eq!((rows_for(0), rows_for(7), rows_for(8), rows_for(SLOTS - 1)), (1, 1, 2, 4), "a row more when the one before is full");
        assert_eq!(whole(width, height, 1), (8 * 87, 50), "eight sets or fewer: one row");
        let parts: Vec<(u32, u32)> = (0..SLOTS).map(|i| place(i, width, height)).collect();
        for (i, (left, top)) in parts.iter().enumerate() {
            assert!(left + width <= across && top + height <= down, "slot {i} is on it");
            for (other, (l, t)) in parts.iter().enumerate().filter(|(o, _)| *o != i) {
                let apart = left + width + GAP <= *l || l + width + GAP <= *left || top + height + GAP <= *t || t + height + GAP <= *top;
                assert!(apart, "slots {i} and {other} keep their gap");
            }
        }
        assert_eq!(parts[0], (0, 0));
        assert_eq!(parts[ACROSS as usize], (0, height + GAP), "the next row");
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
    }
}
