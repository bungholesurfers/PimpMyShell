//! The player that fetches the stream itself and hands it to Windows' Media Engine, which decodes on our own Direct3D device:
//! each frame goes from the decoder onto our target in one blit on that device, with nothing shared between devices and no
//! texture made and done away with for every frame, which is what MediaPlayer's frame server does (winrt.rs) and what most of
//! the kernel's time for a TwaTV went on (pms-notes, media-engine-spike-2026-11-26: System's time a quarter to a third of
//! MediaPlayer's, the GPU's copy engine idle, with 8 sets at the same frames).
//!
//! Twitch sends a stream's segments as fragmented MP4 or as MPEG-TS (hls.rs). Fragmented MP4 goes through Media Source
//! Extensions, in sequence mode (an ad's times don't matter), the engine opening the MSE object through an extension of ours
//! that answers a made-up address with it, as browsers did; a new rendition is its init segment appended, and then its
//! segments. MPEG-TS through MSE never starts its video (tried: the engine's clock runs, no frame comes), so TS goes through a
//! byte stream of ours (feed.rs) that Windows' own TS parser reads; a discontinuity (an ad break's start or end) starts a new
//! one. Which rendition is fetched is ours to choose now (abr.rs).
//!
//! If the engine can't be had, or shows no frame in time, `play` says so and Windows' MediaPlayer plays the stream instead.

use std::io::BufRead;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct3D10::ID3D10Multithread;
use windows::Win32::Graphics::Direct3D11::ID3D11Device;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows_core::{BOOL, BSTR, IUnknown, Interface, OutRef, Ref, implement};

use crate::abr::Abr;
use crate::feed::{Feed, Live};
use crate::frames::{DIRECT, FPS, Frames};
use crate::hls::{self, Segment, Variant};
use crate::{R, net, say, w};

/// The most a playlist or a segment may be.
const MOST: u64 = 64 << 20;
/// How long the engine has to show a first frame once segments have come, before Windows' MediaPlayer is given the stream
/// instead; and how long segments have to come at all, through a slow proxy, before it says the stream failed.
const FIRST_FRAME: Duration = Duration::from_secs(20);
const FIRST_SEGMENT: Duration = Duration::from_secs(60);
/// How many of the newest segments it starts with: a few seconds in hand.
const START_BACK: usize = 3;
/// How far behind the newest segment it may fall (after a stall, say), in seconds, before it goes back to near it.
const BEHIND: f64 = 12.0;
/// How much it keeps of what it's played, in seconds, with MSE.
const KEEP_PLAYED: f64 = 10.0;
/// The made-up address the extension answers with the MSE object.
const MSE_ADDRESS: &str = "blob:pms-twatch";

/// Whether the picture's wanted (`video`): without it, frames aren't taken, and cost nothing past decoding.
static VIDEO: AtomicBool = AtomicBool::new(true);

/// One of Media Foundation's objects, which may be used from any thread.
struct Free<T>(T);
unsafe impl<T> Send for Free<T> {}
unsafe impl<T> Sync for Free<T> {}

/// What the engine has said, shared with its callback.
#[derive(Default)]
struct Said {
    /// Its first frame is ready.
    shown: AtomicBool,
    /// It's playing; and the picture's size may have changed, to be said.
    playing: AtomicBool,
    resized: AtomicBool,
    failed: Mutex<Option<String>>,
    /// MSE's source is open, for buffers.
    opened: AtomicBool,
}

impl Said {
    fn fail(&self, why: String) {
        if let Ok(mut f) = self.failed.lock()
            && f.is_none()
        {
            *f = Some(why);
        }
    }

    fn failed(&self) -> Option<String> {
        self.failed.lock().ok().and_then(|f| f.clone())
    }
}

#[implement(IMFMediaEngineNotify)]
struct Notify(Arc<Said>);

impl IMFMediaEngineNotify_Impl for Notify_Impl {
    fn EventNotify(&self, event: u32, param1: usize, param2: u32) -> windows_core::Result<()> {
        let said = &self.0;
        let is = |e: MF_MEDIA_ENGINE_EVENT| event == e.0 as u32;
        if is(MF_MEDIA_ENGINE_EVENT_PLAYING) || is(MF_MEDIA_ENGINE_EVENT_FORMATCHANGE) {
            said.playing.store(true, Ordering::Release);
            said.resized.store(true, Ordering::Release);
        } else if is(MF_MEDIA_ENGINE_EVENT_FIRSTFRAMEREADY) {
            said.shown.store(true, Ordering::Release);
        } else if is(MF_MEDIA_ENGINE_EVENT_WAITING) {
            if said.playing.load(Ordering::Acquire) {
                say("buffering");
            }
        } else if is(MF_MEDIA_ENGINE_EVENT_ERROR) {
            said.fail(format!("Windows' media engine: error {param1} ({param2:#010x})"));
        }
        Ok(())
    }
}

#[implement(IMFMediaSourceExtensionNotify)]
struct MseNotify(Arc<Said>);

impl IMFMediaSourceExtensionNotify_Impl for MseNotify_Impl {
    fn OnSourceOpen(&self) {
        self.0.opened.store(true, Ordering::Release);
    }
    fn OnSourceEnded(&self) {}
    fn OnSourceClose(&self) {}
}

#[implement(IMFSourceBufferNotify)]
struct BufferNotify;

impl IMFSourceBufferNotify_Impl for BufferNotify_Impl {
    fn OnUpdateStart(&self) {}
    fn OnAbort(&self) {}
    fn OnError(&self, hr: windows_core::HRESULT) {
        say(&format!("note engine: a segment wasn't taken ({:#010x})", hr.0));
    }
    fn OnUpdate(&self) {}
    fn OnUpdateEnd(&self) {}
}

/// Answers the made-up address with the MSE object: what the engine opens it by.
#[implement(IMFMediaEngineExtension)]
struct ToMse(IMFMediaSourceExtension);

impl IMFMediaEngineExtension_Impl for ToMse_Impl {
    fn CanPlayType(&self, _: BOOL, _: &BSTR) -> windows_core::Result<MF_MEDIA_ENGINE_CANPLAY> {
        Ok(MF_MEDIA_ENGINE_CANPLAY_PROBABLY)
    }
    fn BeginCreateObject(&self, url: &BSTR, _: Ref<IMFByteStream>, kind: MF_OBJECT_TYPE, _: OutRef<IUnknown>, callback: Ref<IMFAsyncCallback>, state: Ref<IUnknown>) -> windows_core::Result<()> {
        if kind != MF_OBJECT_MEDIASOURCE || *url != MSE_ADDRESS {
            // MF_E_UNSUPPORTED_SCHEME: anything else, the engine finds for itself.
            return Err(windows_core::Error::from_hresult(windows_core::HRESULT(0xC00D_36C3_u32 as i32)));
        }
        unsafe { MFInvokeCallback(&MFCreateAsyncResult(&self.0, callback.as_ref(), state.as_ref())?) }
    }
    fn CancelObjectCreation(&self, _: Ref<IUnknown>) -> windows_core::Result<()> {
        Ok(())
    }
    fn EndCreateObject(&self, result: Ref<IMFAsyncResult>) -> windows_core::Result<IUnknown> {
        unsafe { result.ok()?.GetObject() }
    }
}

/// Where the segments go.
enum Source {
    /// Fragmented MP4, through MSE: the source buffer, and the init segment that's in it.
    Mse { _mse: IMFMediaSourceExtension, buffer: IMFSourceBuffer, init: Option<String> },
    /// MPEG-TS, through a byte stream of ours: what it reads, and whether anything's gone in yet.
    Bytes { feed: Arc<Feed>, fed: bool },
}

/// All a playing stream's threads share.
struct Playing {
    engine: Free<IMFMediaEngine>,
    source: Mutex<Free<Source>>,
    abr: Mutex<Abr>,
    said: Arc<Said>,
    stop: AtomicBool,
    /// When a segment was first handed on: nothing to show is the engine's doing only after that.
    first_segment: Mutex<Option<Instant>>,
}

/// How it went: played until stdin closed, or couldn't start (why), for Windows' MediaPlayer to play it instead.
pub(crate) enum Ended {
    Played,
    Couldnt(String),
}

/// Plays `url` (the master playlist, through `proxy` if there's one), between `cap` and `floor` bits a second, onto
/// `frames`, until stdin closes.
pub(crate) fn play(url: &str, proxy: Option<&str>, cap: u32, floor: u32, frames: Arc<Mutex<Frames>>) -> Ended {
    let agent = match proxy.map(net::proxied).transpose() {
        Ok(a) => a.unwrap_or_else(net::direct),
        Err(e) => return Ended::Couldnt(e),
    };
    let (playing, variants) = match start(&agent, url, cap, floor, &frames) {
        Ok(p) => p,
        Err(e) => return Ended::Couldnt(e),
    };
    let fetching = {
        let (playing, agent) = (playing.clone(), agent.clone());
        std::thread::Builder::new().name("twatch-segments".into()).spawn(move || fetch(&playing, &agent, &variants))
    };
    let drawing = {
        let (playing, frames) = (playing.clone(), frames.clone());
        std::thread::Builder::new().name("twatch-frames".into()).spawn(move || draw(&playing, &frames))
    };
    if fetching.is_err() || drawing.is_err() {
        stop(&playing);
        return Ended::Couldnt("no threads for it".into());
    }
    // Its first frame, or whatever stops it, before anything else is listened to. What's the engine's doing goes to Windows'
    // MediaPlayer; a stream that doesn't come at all (a proxy that won't), it says, and the daemon tries again as ever.
    let began = Instant::now();
    while !playing.said.shown.load(Ordering::Acquire) {
        if let Some(why) = playing.said.failed() {
            stop(&playing);
            return Ended::Couldnt(why);
        }
        let first = playing.first_segment.lock().ok().and_then(|f| *f);
        if first.is_some_and(|at| at.elapsed() > FIRST_FRAME) {
            stop(&playing);
            return Ended::Couldnt(format!("no picture {} s after its first segment", FIRST_FRAME.as_secs()));
        }
        if first.is_none() && began.elapsed() > FIRST_SEGMENT {
            stop(&playing);
            say(&format!("failed no segment came in {} s", FIRST_SEGMENT.as_secs()));
            return Ended::Played;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    listen(&playing, cap, floor);
    stop(&playing);
    if let Ok(d) = drawing {
        let _ = d.join();
    }
    Ended::Played
}

/// Everything up to the first segment: the renditions, which one's best, the engine on our device, and where segments go.
fn start(agent: &net::Agent, url: &str, cap: u32, floor: u32, frames: &Arc<Mutex<Frames>>) -> R<(Arc<Playing>, Vec<Variant>)> {
    let (master, _) = net::get(agent, url, MOST).map_err(|e| format!("its playlist: {e}"))?;
    let variants = hls::variants(&String::from_utf8_lossy(&master), url);
    if variants.is_empty() {
        return Err("its playlist has no renditions with a picture".into());
    }
    let abr = Abr::new(variants.iter().map(|v| v.bandwidth).collect(), cap, floor, Instant::now());
    let first = &variants[abr.at];
    let (media, _) = net::get(agent, &first.url, MOST).map_err(|e| format!("a rendition's playlist: {e}"))?;
    let media = hls::media(&String::from_utf8_lossy(&media), &first.url).ok_or("a rendition's playlist isn't one")?;
    let mp4 = media.segments.iter().any(|s| s.map.is_some());

    unsafe { MFStartup(MF_VERSION, MFSTARTUP_FULL) }.map_err(w)?;
    let device: ID3D11Device = frames.lock().map_err(|_| "the frames' lock")?.device();
    let said = Arc::new(Said::default());
    let (engine, source) = unsafe { engine(&device, &said, mp4, &first.codecs) }?;
    let playing = Arc::new(Playing { engine: Free(engine), source: Mutex::new(Free(source)), abr: Mutex::new(abr), said, stop: AtomicBool::new(false), first_segment: Mutex::new(None) });
    say(&format!("note engine: Windows' media engine on our own device, {}", if mp4 { "fragmented MP4 through MSE" } else { "MPEG-TS through a stream of ours" }));
    Ok((playing, variants))
}

/// The engine, decoding on `device` and drawing frames when asked, muted to start with; and where segments go.
unsafe fn engine(device: &ID3D11Device, said: &Arc<Said>, mp4: bool, codecs: &str) -> R<(IMFMediaEngine, Source)> {
    unsafe {
        // It uses the device from threads of its own.
        // What it returns is whether it was so before.
        let _ = device.cast::<ID3D10Multithread>().map_err(w)?.SetMultithreadProtected(true);
        let (mut token, mut manager) = (0u32, None);
        MFCreateDXGIDeviceManager(&mut token, &mut manager).map_err(w)?;
        let manager = manager.ok_or("no device manager")?;
        manager.ResetDevice(device, token).map_err(w)?;
        let factory: IMFMediaEngineClassFactory = CoCreateInstance(&CLSID_MFMediaEngineClassFactory, None, CLSCTX_INPROC_SERVER).map_err(w)?;
        let mut attrs = None;
        MFCreateAttributes(&mut attrs, 4).map_err(w)?;
        let attrs = attrs.ok_or("no attributes")?;
        let notify: IMFMediaEngineNotify = Notify(said.clone()).into();
        attrs.SetUnknown(&MF_MEDIA_ENGINE_CALLBACK, &notify).map_err(w)?;
        attrs.SetUnknown(&MF_MEDIA_ENGINE_DXGI_MANAGER, &manager).map_err(w)?;
        attrs.SetUINT32(&MF_MEDIA_ENGINE_VIDEO_OUTPUT_FORMAT, DXGI_FORMAT_B8G8R8A8_UNORM.0 as u32).map_err(w)?;
        let mse = if mp4 {
            let mut a = None;
            MFCreateAttributes(&mut a, 1).map_err(w)?;
            let a = a.ok_or("no attributes")?;
            let told: IMFMediaSourceExtensionNotify = MseNotify(said.clone()).into();
            a.SetUnknown(&MF_MSE_CALLBACK, &told).map_err(w)?;
            let mse = factory.cast::<IMFMediaEngineClassFactoryEx>().map_err(w)?.CreateMediaSourceExtension(0, &a).map_err(w)?;
            let extension: IMFMediaEngineExtension = ToMse(mse.clone()).into();
            attrs.SetUnknown(&MF_MEDIA_ENGINE_EXTENSION, &extension).map_err(w)?;
            Some(mse)
        } else {
            None
        };
        let engine = factory.CreateInstance(MF_MEDIA_ENGINE_REAL_TIME_MODE.0 as u32, &attrs).map_err(w)?;
        engine.SetMuted(true).map_err(w)?;
        let source = match mse {
            Some(mse) => {
                engine.SetSource(&BSTR::from(MSE_ADDRESS)).map_err(w)?;
                engine.Play().map_err(w)?;
                let began = Instant::now();
                while !said.opened.load(Ordering::Acquire) {
                    if began.elapsed() > Duration::from_secs(10) {
                        return Err("MSE didn't open".into());
                    }
                    std::thread::sleep(Duration::from_millis(10));
                }
                let mime = format!("video/mp4; codecs=\"{codecs}\"");
                if !mse.IsTypeSupported(&BSTR::from(mime.as_str())).as_bool() {
                    return Err(format!("MSE won't take {mime}"));
                }
                let told: IMFSourceBufferNotify = BufferNotify.into();
                let buffer = mse.AddSourceBuffer(&BSTR::from(mime.as_str()), &told).map_err(w)?;
                // Each segment after the one before, whatever its times say: an ad's are its own.
                buffer.cast::<IMFSourceBufferAppendMode>().map_err(w)?.SetAppendMode(MF_MSE_APPEND_MODE_SEQUENCE).map_err(w)?;
                Source::Mse { _mse: mse, buffer, init: None }
            }
            None => {
                let feed = Arc::new(Feed::default());
                bytes(&engine, &feed)?;
                Source::Bytes { feed, fed: false }
            }
        };
        Ok((engine, source))
    }
}

/// The engine reading `feed`, from what comes next.
fn bytes(engine: &IMFMediaEngine, feed: &Arc<Feed>) -> R<()> {
    unsafe {
        engine.cast::<IMFMediaEngineEx>().map_err(w)?.SetSourceFromByteStream(&Live::stream(feed.clone()), &BSTR::from("live.ts")).map_err(w)?;
        engine.Play().map_err(w)
    }
}

/// Stops it: the threads let go, the engine shut down.
fn stop(playing: &Arc<Playing>) {
    playing.stop.store(true, Ordering::Release);
    if let Ok(source) = playing.source.lock()
        && let Source::Bytes { feed, .. } = &source.0
    {
        feed.end();
    }
    let _ = unsafe { playing.engine.0.Shutdown() };
}

/// The segments to fetch, in order, each with the rendition it's of; whether the playlist's over; and where the playlist
/// should go on from after a change of rendition (the next segment's number).
#[derive(Default)]
struct Queue {
    inner: Mutex<Queued>,
    more: std::sync::Condvar,
}

#[derive(Default)]
struct Queued {
    segments: std::collections::VecDeque<(usize, Segment)>,
    ended: bool,
    resume: Option<u64>,
}

/// Fetches the segments the playlist follower (`follow`) queues, one after another, and hands each on, until it's stopped
/// or the stream ends. A playlist and its segments are fetched side by side: through a proxy, a round trip can be most of a
/// second, and a segment shouldn't wait for the playlist's.
fn fetch(playing: &Arc<Playing>, agent: &net::Agent, variants: &[Variant]) {
    let queue = Arc::new(Queue::default());
    let following = {
        let (playing, agent, variants, queue) = (playing.clone(), agent.clone(), variants.to_vec(), queue.clone());
        std::thread::Builder::new().name("twatch-playlist".into()).spawn(move || follow(&playing, &agent, &variants, &queue))
    };
    if following.is_err() {
        playing.said.fail("no thread for its playlist".into());
        return;
    }
    let mut inits: Vec<(String, Vec<u8>)> = Vec::new();
    loop {
        let next = {
            let Ok(mut q) = queue.inner.lock() else { return };
            loop {
                if playing.stop.load(Ordering::Acquire) {
                    return;
                }
                if let Some(item) = q.segments.pop_front() {
                    break Some(item);
                }
                if q.ended {
                    break None;
                }
                q = match queue.more.wait_timeout(q, Duration::from_millis(500)) {
                    Ok((q, _)) => q,
                    Err(_) => return,
                };
            }
        };
        let Some((at, segment)) = next else {
            say("ended");
            return;
        };
        // Once more if it doesn't come: a connection that went away, as they do through a proxy.
        let fetched = net::get(agent, &segment.url, MOST).or_else(|_| net::get(agent, &segment.url, MOST));
        let Ok((data, took)) = fetched else {
            say(&format!("note engine: a segment couldn't be had: {}", fetched.err().unwrap_or_default()));
            continue;
        };
        if let Err(e) = hand_on(playing, agent, &segment, &data, &mut inits) {
            say(&format!("note engine: {e}"));
        }
        if let Ok(mut first) = playing.first_segment.lock() {
            first.get_or_insert_with(Instant::now);
        }
        let moved = playing.abr.lock().ok().and_then(|mut a| a.fetched(data.len(), took, segment.duration, Instant::now()));
        if moved.is_some_and(|to| to != at)
            && let Ok(mut q) = queue.inner.lock()
        {
            // The rest of what's queued is the other rendition's: the playlist goes on from the next segment in the new one.
            q.segments.clear();
            q.resume = Some(segment.sequence + 1);
        }
        keep_up(playing);
    }
}

/// Follows the playlist of the rendition `abr` chooses, queueing each new segment, until it's stopped or the stream ends.
fn follow(playing: &Playing, agent: &net::Agent, variants: &[Variant], queue: &Queue) {
    let (mut last, mut said_rate, mut fails) = (None::<u64>, 0u32, 0u32);
    let end = |queue: &Queue| {
        if let Ok(mut q) = queue.inner.lock() {
            q.ended = true;
        }
        queue.more.notify_all();
    };
    while !playing.stop.load(Ordering::Acquire) {
        let began = Instant::now();
        let at = playing.abr.lock().map_or(0, |a| a.at);
        let variant = &variants[at];
        if said_rate != variant.bandwidth {
            say(&format!("rate {}", variant.bandwidth));
            said_rate = variant.bandwidth;
        }
        let media = net::get(agent, &variant.url, MOST).ok().and_then(|(b, took)| {
            // A playlist is small: what it takes is about a round trip.
            let _ = playing.abr.lock().map(|mut a| a.trip(took));
            hls::media(&String::from_utf8_lossy(&b), &variant.url)
        });
        let Some(media) = media else {
            fails += 1;
            if fails >= 10 {
                if !playing.said.shown.load(Ordering::Acquire) {
                    playing.said.fail("its playlist couldn't be had".into());
                }
                return end(queue);
            }
            std::thread::sleep(Duration::from_secs(1));
            continue;
        };
        fails = 0;
        let Ok(mut q) = queue.inner.lock() else { return };
        if let Some(from) = q.resume.take() {
            last = Some(from.saturating_sub(1));
        }
        // From a few segments back from the newest to start with; and again if it's fallen out of the playlist's window,
        // which is a break in the stream.
        let first = media.segments.first().map_or(0, |s| s.sequence);
        let (from, broken) = match last {
            Some(l) if l + 1 >= first => (l + 1, false),
            was => (media.segments.iter().rev().nth(START_BACK - 1).or(media.segments.first()).map_or(0, |s| s.sequence), was.is_some()),
        };
        for (n, segment) in media.segments.iter().filter(|s| s.sequence >= from).enumerate() {
            let mut segment = segment.clone();
            segment.discontinuity |= broken && n == 0;
            last = Some(segment.sequence);
            q.segments.push_back((at, segment));
        }
        if media.ended {
            q.ended = true;
        }
        drop(q);
        queue.more.notify_all();
        if media.ended {
            return;
        }
        // Twitch's playlists change with each segment, every 2 s: looked at twice as often.
        let every = Duration::from_secs_f32((media.target / 2.0).clamp(0.5, 3.0));
        if let Some(rest) = every.checked_sub(began.elapsed()) {
            std::thread::sleep(rest);
        }
    }
}

/// Hands `segment`'s `data` on to the engine: through MSE after its init segment, if that isn't the one in already; or into
/// the byte stream, a new one at a discontinuity.
fn hand_on(playing: &Playing, agent: &net::Agent, segment: &Segment, data: &[u8], inits: &mut Vec<(String, Vec<u8>)>) -> R<()> {
    let mut source = playing.source.lock().map_err(|_| "the source's lock")?;
    match &mut source.0 {
        Source::Mse { buffer, init, .. } => {
            if let Some(map) = &segment.map
                && init.as_ref() != Some(map)
            {
                if !inits.iter().any(|(u, _)| u == map) {
                    let (bytes, _) = net::get(agent, map, MOST).map_err(|e| format!("an init segment: {e}"))?;
                    inits.push((map.clone(), bytes));
                }
                let bytes = &inits.iter().find(|(u, _)| u == map).ok_or("no init segment")?.1;
                append(buffer, bytes, &playing.stop)?;
                *init = Some(map.clone());
            }
            append(buffer, data, &playing.stop)
        }
        Source::Bytes { feed, fed } => {
            if segment.discontinuity && *fed {
                // Its times aren't the stream's: a new stream, read from here.
                feed.end();
                let fresh = Arc::new(Feed::default());
                bytes(&playing.engine.0, &fresh)?;
                *feed = fresh;
            }
            feed.push(data, segment.duration);
            *fed = true;
            Ok(())
        }
    }
}

/// Appends `data` to `buffer` once it's done with what it had.
fn append(buffer: &IMFSourceBuffer, data: &[u8], stop: &AtomicBool) -> R<()> {
    let began = Instant::now();
    while unsafe { buffer.GetUpdating() }.as_bool() {
        if stop.load(Ordering::Acquire) || began.elapsed() > Duration::from_secs(10) {
            return Err("MSE kept on with what it had".into());
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    unsafe { buffer.Append(data) }.map_err(|e| format!("MSE wouldn't take a segment: {e}"))
}

/// Keeps it near the live edge, and its memory small: with MSE, to the start of what's buffered at first, back near the end
/// when it's fallen too far behind, and what's long played let go of; with the byte stream, a new one from the newest
/// segments when too much has piled up unread.
fn keep_up(playing: &Playing) {
    let Ok(mut source) = playing.source.lock() else { return };
    let engine = &playing.engine.0;
    match &mut source.0 {
        Source::Mse { buffer, .. } => unsafe {
            let Ok(ranges) = buffer.GetBuffered() else { return };
            let n = ranges.GetLength();
            if n == 0 || buffer.GetUpdating().as_bool() {
                return;
            }
            let (Ok(start), Ok(end)) = (ranges.GetStart(0), ranges.GetEnd(n - 1)) else { return };
            let now = engine.GetCurrentTime();
            if now < start || end - now > BEHIND {
                let _ = engine.SetCurrentTime(if now < start { start } else { end - 3.0 });
            } else if now - start > 3.0 * KEEP_PLAYED {
                let _ = buffer.Remove(start, now - KEEP_PLAYED);
            }
        },
        Source::Bytes { feed, .. } => {
            if f64::from(feed.ahead()) > BEHIND {
                feed.end();
                let fresh = Arc::new(Feed::default());
                if bytes(engine, &fresh).is_ok() {
                    *feed = fresh;
                    say("note engine: fallen behind: back to the live edge");
                }
            }
        }
    }
}

/// Takes each new frame onto the target, as often as frames can come, until it's stopped; and says when the picture's size
/// changes.
fn draw(playing: &Playing, frames: &Mutex<Frames>) {
    let engine = &playing.engine.0;
    let mut complained = false;
    while !playing.stop.load(Ordering::Acquire) {
        let fps = FPS.load(Ordering::Relaxed);
        let look = Duration::from_secs_f32(1.0 / (2.0 * if fps == 0 { 60.0 } else { fps.min(60) as f32 }));
        // The HRESULT itself: S_OK a new frame, S_FALSE none (the wrapper says Ok to both). Asked even while the picture
        // isn't wanted, less often: a frame nobody asks for is one the engine never moves on from, and behind it the
        // stream piles up in its source's memory (seen: 19 MB a minute).
        let mut pts = 0i64;
        let new = unsafe { (Interface::vtable(engine).OnVideoStreamTick)(Interface::as_raw(engine), &mut pts) }.0 == 0;
        if !VIDEO.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(50));
            continue;
        }
        if new && let Ok(mut f) = frames.lock() {
            let drawn = f.take(|t| {
                let (width, height) = t.fine();
                unsafe { engine.TransferVideoFrame(&t.drawn, None, &RECT { left: 0, top: 0, right: width as i32, bottom: height as i32 }, None) }.map_err(w)
            });
            if let Err(e) = drawn
                && !complained
            {
                say(&format!("note frame: {e}"));
                complained = true;
            }
        }
        if playing.said.resized.swap(false, Ordering::AcqRel) {
            let (mut width, mut height) = (0u32, 0u32);
            if unsafe { engine.GetNativeVideoSize(Some(&mut width), Some(&mut height)) }.is_ok() && width > 0 {
                say(&format!("playing {width} {height}"));
            }
        }
        std::thread::sleep(look);
    }
}

/// What comes in on stdin, until it closes.
fn listen(playing: &Playing, mut cap: u32, mut floor: u32) {
    let engine = &playing.engine.0;
    let mut told_no_controls = false;
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        let (word, words) = line.split_once(' ').unwrap_or((line.as_str(), ""));
        let value: u32 = words.trim().parse().unwrap_or(0);
        let done: R<()> = match word {
            "cap" | "floor" => {
                if word == "cap" {
                    cap = value;
                } else {
                    floor = value;
                }
                // The fetching takes it up at its next segment.
                let _ = playing.abr.lock().map(|mut a| a.limits(cap, floor, Instant::now()));
                Ok(())
            }
            "mute" => unsafe { engine.SetMuted(value != 0) }.map_err(w),
            "volume" => unsafe { engine.SetVolume(f64::from(value.min(100)) / 100.0) }.map_err(w),
            "video" => {
                VIDEO.store(value != 0, Ordering::Relaxed);
                Ok(())
            }
            "fps" => {
                FPS.store(value, Ordering::Relaxed);
                Ok(())
            }
            "direct" => {
                DIRECT.store(value != 0, Ordering::Relaxed);
                Ok(())
            }
            // Windows' media controls are MediaPlayer's: the engine doesn't put itself there.
            "media" if value != 0 && !told_no_controls => {
                told_no_controls = true;
                Err("Windows' media controls come only with Windows' MediaPlayer".into())
            }
            _ => Ok(()),
        };
        if let Err(e) = done {
            say(&format!("note {word}: {e}"));
        }
    }
}
