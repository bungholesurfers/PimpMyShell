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
use windows::Win32::Graphics::Direct3D11::{ID3D11Device, ID3D11Texture2D};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::StructuredStorage::PropVariantClear;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::System::Variant::VT_CLSID;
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
/// Both well inside what the daemon gives a player to show its first frame (twatch/mod.rs's NO_FIRST_FRAME): it would start
/// the same player again before either was said.
pub(crate) const FIRST_FRAME: Duration = Duration::from_secs(10);
pub(crate) const FIRST_SEGMENT: Duration = Duration::from_secs(30);
/// How many of the newest segments it starts with: a few seconds in hand.
const START_BACK: usize = 3;
/// How far behind the newest segment it may fall (after a stall, say), in seconds, before it goes back to near it.
const BEHIND: f64 = 12.0;
/// How much it keeps of what it's played, in seconds, with MSE.
const KEEP_PLAYED: f64 = 10.0;
/// How many of the last segments handed on are kept, with MPEG-TS: what a stream that has to start again starts with, so
/// that it has a few seconds in hand, as the first did.
const KEPT: usize = 3;
/// How much may wait for the stream before it to play out, in seconds, before it's put on regardless.
const WAITS: f32 = 8.0;
/// How long no new frame has to have come from a stream that's all been read for it to have played out: the engine doesn't
/// say when one has (no ENDED from a byte stream with no length, 2026-11-26).
const PLAYED_OUT: Duration = Duration::from_millis(400);
/// The made-up address the extension answers with the MSE object.
const MSE_ADDRESS: &str = "blob:pms-twatch";

/// An error from the engine partway through a stream, this long after the one before, is worth starting the stream again
/// for (MPEG-TS, which can be); sooner than that, the engine isn't going to play this stream.
const AGAIN_AFTER: Duration = Duration::from_secs(60);
/// For trying the fallback out (`player`, main.rs): 1, the engine can't be had; 2, it never says it has a first frame; 3,
/// it fails every 15 s once it's playing.
pub(crate) static FAILS: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// Whether the picture's wanted (`video`): without it, frames aren't taken, and cost nothing past decoding.
static VIDEO: AtomicBool = AtomicBool::new(true);

/// One of Media Foundation's objects, which may be used from any thread.
pub(crate) struct Free<T>(pub(crate) T);
unsafe impl<T> Send for Free<T> {}
unsafe impl<T> Sync for Free<T> {}

/// What the engine has said, shared with its callback; and what's the stream's own to say and keep.
pub(crate) struct Said {
    /// Which of a wall's streams it is (wall.rs), if it's one: what it says starts with that.
    slot: Option<u32>,
    /// It's been stopped: whatever its threads still come back with (a segment that was on its way) is nobody's news, and
    /// its slot may be another stream's by now.
    over: AtomicBool,
    /// Whether it's muted (`mute`), as it starts: then the stream's sound isn't played at all (`sound`).
    pub(crate) muted: AtomicBool,
    /// Its first frame is ready.
    pub(crate) shown: AtomicBool,
    /// It's playing; and the picture's size may have changed, to be said.
    playing: AtomicBool,
    resized: AtomicBool,
    failed: Mutex<Option<String>>,
    /// It knows the stream's tracks, of a source it's just been given: which of them play is to be said again (`sound`).
    loaded: AtomicBool,
    /// What it was reading has played out: what's waiting, if anything is, goes on (`Ts::on`).
    ended: AtomicBool,
    /// MSE's source is open, for buffers.
    opened: AtomicBool,
}

impl Said {
    fn new(slot: Option<u32>) -> Said {
        Said {
            slot,
            over: AtomicBool::new(false),
            muted: AtomicBool::new(true),
            shown: AtomicBool::new(false),
            playing: AtomicBool::new(false),
            resized: AtomicBool::new(false),
            failed: Mutex::new(None),
            loaded: AtomicBool::new(false),
            ended: AtomicBool::new(false),
            opened: AtomicBool::new(false),
        }
    }

    /// A line for the daemon, as this stream's.
    pub(crate) fn say(&self, line: &str) {
        if self.over.load(Ordering::Acquire) {
            return;
        }
        match self.slot {
            Some(slot) => say(&format!("{slot} {line}")),
            None => say(line),
        }
    }

    pub(crate) fn fail(&self, why: String) {
        if let Ok(mut f) = self.failed.lock()
            && f.is_none()
        {
            *f = Some(why);
        }
    }

    pub(crate) fn failed(&self) -> Option<String> {
        self.failed.lock().ok().and_then(|f| f.clone())
    }

    /// What it failed with, for something to be done about it: it can fail again after.
    fn take_failed(&self) -> Option<String> {
        self.failed.lock().ok().and_then(|mut f| f.take())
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
            said.shown.store(FAILS.load(Ordering::Relaxed) != 2, Ordering::Release);
        } else if is(MF_MEDIA_ENGINE_EVENT_ENDED) {
            said.ended.store(true, Ordering::Release);
        } else if is(MF_MEDIA_ENGINE_EVENT_LOADEDMETADATA) {
            said.loaded.store(true, Ordering::Release);
        } else if is(MF_MEDIA_ENGINE_EVENT_WAITING) {
            if said.playing.load(Ordering::Acquire) {
                said.say("buffering");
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
struct BufferNotify(Arc<Said>);

impl IMFSourceBufferNotify_Impl for BufferNotify_Impl {
    fn OnUpdateStart(&self) {}
    fn OnAbort(&self) {}
    fn OnError(&self, hr: windows_core::HRESULT) {
        self.0.say(&format!("note engine: a segment wasn't taken ({:#010x})", hr.0));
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
    /// MPEG-TS, through byte streams of ours.
    Bytes(Ts),
}

/// MPEG-TS on its way to the engine, which reads one stream at a time, of one run of times, with the tracks it found at its
/// start: so a discontinuity (an ad break starting, each ad in it, the stream coming back) is a new stream, and so is the
/// sound being wanted or no longer (a muted set's is taken out: ts.rs).
struct Ts {
    /// What the engine's reading, and since when.
    feed: Arc<Feed>,
    since: Instant,
    /// What it reads once that's played out: what's come since a discontinuity. Putting it on at once would cut off the few
    /// seconds the engine has in hand, and it'd go on with none, stopping for every segment that's a moment late.
    next: Option<Arc<Feed>>,
    /// Whether anything's gone in yet.
    fed: bool,
    /// Whether what's going in has the stream's sound in it, and what taking it out goes by.
    sound: bool,
    quiet: crate::ts::Sound,
    /// The last segments that went in, as they came.
    kept: std::collections::VecDeque<(Vec<u8>, f32)>,
}

impl Ts {
    fn new(feed: Arc<Feed>) -> Ts {
        Ts { feed, since: Instant::now(), next: None, fed: false, sound: false, quiet: crate::ts::Sound::default(), kept: std::collections::VecDeque::new() }
    }

    /// `data`, which lasts `seconds`, into `feed`, with its sound or without.
    fn put(feed: &Feed, data: &[u8], seconds: f32, sound: bool, quiet: &mut crate::ts::Sound) {
        match (!sound).then_some(data).and_then(|d| quiet.without(d)) {
            Some(silent) => feed.push(&silent, seconds),
            None => feed.push(data, seconds),
        }
    }

    /// A new stream with the last segments in it again: a few seconds in hand, for one that starts in the middle.
    fn again(&mut self) -> Arc<Feed> {
        let fresh = Arc::new(Feed::default());
        for (data, seconds) in &self.kept {
            Ts::put(&fresh, data, *seconds, self.sound, &mut self.quiet);
        }
        fresh
    }

    /// The sound's wanted, or no longer (`Said::muted`): what's going in starts again, with it or without, at once.
    fn sounds(&mut self, engine: &IMFMediaEngine, said: &Said) -> R<()> {
        let wanted = !said.muted.load(Ordering::Relaxed);
        if !self.fed || wanted == self.sound {
            self.sound = wanted;
            return Ok(());
        }
        self.sound = wanted;
        let fresh = self.again();
        if self.next.is_some() {
            self.next = Some(fresh);
        } else {
            self.feed.end();
            self.play(engine, said, fresh)?;
        }
        Ok(())
    }

    /// The engine reading `feed` from now on.
    fn play(&mut self, engine: &IMFMediaEngine, said: &Said, feed: Arc<Feed>) -> R<()> {
        bytes(engine, said, &feed)?;
        (self.feed, self.since) = (feed, Instant::now());
        Ok(())
    }

    /// Whether what the engine's reading has played out with something waiting to go on after it: it's all been read, and
    /// no frame has come for `quiet`. Not in a stream's first moments, when none has come yet.
    fn played_out(&self, quiet: Duration) -> bool {
        self.next.is_some() && quiet > PLAYED_OUT && self.since.elapsed() > 5 * PLAYED_OUT && self.feed.read_out()
    }

    /// A segment, handed on.
    fn hand(&mut self, engine: &IMFMediaEngine, said: &Said, segment: &Segment, data: &[u8]) -> R<()> {
        if self.fed && segment.discontinuity {
            // One waiting already, and here's another: on with the one that was waiting, whatever's left of the one before.
            self.on(engine, said)?;
            self.feed.end();
            self.next = Some(Arc::new(Feed::default()));
            self.kept.clear();
            self.sound = !said.muted.load(Ordering::Relaxed);
        } else {
            self.sounds(engine, said)?;
        }
        Ts::put(self.next.as_ref().unwrap_or(&self.feed), data, segment.duration, self.sound, &mut self.quiet);
        self.kept.push_back((data.to_vec(), segment.duration));
        while self.kept.len() > KEPT {
            self.kept.pop_front();
        }
        self.fed = true;
        Ok(())
    }

    /// From the last segments again, or on to what's waiting: after the engine failed on what it was reading.
    fn start_again(&mut self, engine: &IMFMediaEngine, said: &Said) -> R<()> {
        self.feed.end();
        if self.next.is_some() {
            return self.on(engine, said);
        }
        let fresh = self.again();
        self.play(engine, said, fresh)
    }

    /// On to what's waiting, if anything is.
    fn on(&mut self, engine: &IMFMediaEngine, said: &Said) -> R<()> {
        match self.next.take() {
            Some(next) => self.play(engine, said, next),
            None => Ok(()),
        }
    }
}

/// All a playing stream's threads share.
pub(crate) struct Playing {
    pub(crate) engine: Free<IMFMediaEngine>,
    source: Mutex<Free<Source>>,
    abr: Mutex<Abr>,
    pub(crate) said: Arc<Said>,
    pub(crate) stop: AtomicBool,
    /// Each rendition's frames a second, lowest bandwidth first, as `abr` counts them.
    rates: Vec<f32>,
    /// It's fragmented MP4, through MSE.
    mp4: bool,
    /// When a segment was first handed on: nothing to show is the engine's doing only after that.
    pub(crate) first_segment: Mutex<Option<Instant>>,
}

impl Playing {
    /// How many frames a second the rendition it's fetching has.
    pub(crate) fn frames_a_second(&self) -> f32 {
        let at = self.abr.lock().map_or(0, |a| a.at);
        self.rates.get(at).copied().unwrap_or(30.0)
    }
}

/// How it went: played until stdin closed, or couldn't (why), for Windows' MediaPlayer to play it instead.
pub(crate) enum Ended {
    Played,
    /// It never got going.
    Couldnt(String),
    /// It got going, segments came, and no picture did.
    NoPicture(String),
}

/// Plays `url` (the master playlist, through `proxy` if there's one), between `cap` and `floor` bits a second, onto
/// `frames`, until stdin closes.
pub(crate) fn play(url: &str, proxy: Option<&str>, cap: u32, floor: u32, frames: Arc<Mutex<Frames>>) -> Ended {
    if FAILS.load(Ordering::Relaxed) == 1 {
        return Ended::Couldnt("told not to (player no-engine)".into());
    }
    let agent = match proxy.map(net::proxied).transpose() {
        Ok(a) => a.unwrap_or_else(net::direct),
        Err(e) => return Ended::Couldnt(e),
    };
    let device = match frames.lock() {
        Ok(f) => f.device(),
        Err(_) => return Ended::Couldnt("the frames' lock".into()),
    };
    let (playing, variants) = match start(&agent, url, cap, floor, &device, None) {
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
            return Ended::NoPicture(format!("no picture {} s after its first segment", FIRST_FRAME.as_secs()));
        }
        if first.is_none() && began.elapsed() > FIRST_SEGMENT {
            stop(&playing);
            playing.said.say(&format!("failed no segment came in {} s", FIRST_SEGMENT.as_secs()));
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
/// The engine decodes on `device`; `slot` is which of a wall's streams it is, if it's one.
pub(crate) fn start(agent: &net::Agent, url: &str, cap: u32, floor: u32, device: &ID3D11Device, slot: Option<u32>) -> R<(Arc<Playing>, Vec<Variant>)> {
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
    let said = Arc::new(Said::new(slot));
    let (engine, source) = unsafe { engine(device, &said, mp4, &first.codecs) }?;
    let rates = variants.iter().map(|v| v.frames_a_second).collect();
    let playing = Arc::new(Playing { engine: Free(engine), source: Mutex::new(Free(source)), abr: Mutex::new(abr), said, stop: AtomicBool::new(false), rates, mp4, first_segment: Mutex::new(None) });
    playing.said.say(&format!("note engine: Windows' media engine on our own device, {}", if mp4 { "fragmented MP4 through MSE" } else { "MPEG-TS through a stream of ours" }));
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
        // Not in real-time mode (MF_MEDIA_ENGINE_REAL_TIME_MODE, the low-latency one for calls): Twitch is seconds behind live
        // anyway, and in it ten sets woke the player ~10% more often, and a stream kept falling behind (2026-11-28, pms-notes).
        let engine = factory.CreateInstance(0, &attrs).map_err(w)?;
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
                let told: IMFSourceBufferNotify = BufferNotify(said.clone()).into();
                let buffer = mse.AddSourceBuffer(&BSTR::from(mime.as_str()), &told).map_err(w)?;
                // Each segment after the one before, whatever its times say: an ad's are its own.
                buffer.cast::<IMFSourceBufferAppendMode>().map_err(w)?.SetAppendMode(MF_MSE_APPEND_MODE_SEQUENCE).map_err(w)?;
                Source::Mse { _mse: mse, buffer, init: None }
            }
            None => {
                let feed = Arc::new(Feed::default());
                bytes(&engine, said, &feed)?;
                Source::Bytes(Ts::new(feed))
            }
        };
        Ok((engine, source))
    }
}

/// The engine reading `feed`, from what comes next. That it waits for the new stream to get going isn't the network
/// stalling, and isn't said.
fn bytes(engine: &IMFMediaEngine, said: &Said, feed: &Arc<Feed>) -> R<()> {
    said.playing.store(false, Ordering::Release);
    said.ended.store(false, Ordering::Release);
    unsafe {
        engine.cast::<IMFMediaEngineEx>().map_err(w)?.SetSourceFromByteStream(&Live::stream(feed.clone()), &BSTR::from("live.ts")).map_err(w)?;
        engine.Play().map_err(w)
    }
}

/// Has the engine play the stream's sound, or leave it out altogether. Only muted, it goes on decoding the sound and keeps a
/// stream of silence open to Windows' mixer, one for every set, which the audio device then never rests from; left out, none
/// of that happens, and the picture goes by the clock alone. It's a moment's work to bring back.
fn sound(engine: &IMFMediaEngine, on: bool) -> R<()> {
    unsafe {
        let engine = engine.cast::<IMFMediaEngineEx>().map_err(w)?;
        let mut changed = false;
        for i in 0..engine.GetNumberOfStreams().map_err(w)? {
            let mut kind = engine.GetStreamAttribute(i, &MF_MT_MAJOR_TYPE).map_err(w)?;
            let inner = &kind.Anonymous.Anonymous;
            let audio = inner.vt == VT_CLSID && !inner.Anonymous.puuid.is_null() && *inner.Anonymous.puuid == MFMediaType_Audio;
            let _ = PropVariantClear(&mut kind);
            if audio && engine.GetStreamSelection(i).map_err(w)?.as_bool() != on {
                engine.SetStreamSelection(i, on).map_err(w)?;
                changed = true;
            }
        }
        if changed {
            engine.ApplyStreamSelections().map_err(w)?;
        }
        Ok(())
    }
}

/// Stops it: the threads let go, the engine shut down.
pub(crate) fn stop(playing: &Arc<Playing>) {
    playing.stop.store(true, Ordering::Release);
    playing.said.over.store(true, Ordering::Release);
    if let Ok(source) = playing.source.lock()
        && let Source::Bytes(ts) = &source.0
    {
        ts.feed.end();
        if let Some(next) = &ts.next {
            next.end();
        }
    }
    let _ = unsafe { playing.engine.0.Shutdown() };
}

/// The segments to fetch, in order, each with the rendition it's of; whether the playlist's over; and where the playlist
/// should go on from after a change of rendition.
#[derive(Default)]
struct Queue {
    inner: Mutex<Queued>,
    more: std::sync::Condvar,
}

#[derive(Default)]
struct Queued {
    segments: std::collections::VecDeque<(usize, Segment)>,
    ended: bool,
    /// After a change of rendition: the number of the next segment, and when it starts, if the playlist said.
    resume: Option<(u64, Option<f64>)>,
}

/// Fetches the segments the playlist follower (`follow`) queues, one after another, and hands each on, until it's stopped
/// or the stream ends. A playlist and its segments are fetched side by side: through a proxy, a round trip can be most of a
/// second, and a segment shouldn't wait for the playlist's.
pub(crate) fn fetch(playing: &Arc<Playing>, agent: &net::Agent, variants: &[Variant]) {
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
    let mut in_ad = false;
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
            playing.said.say("ended");
            return;
        };
        // Once more if it doesn't come: a connection that went away, as they do through a proxy.
        let fetched = net::get(agent, &segment.url, MOST).or_else(|_| net::get(agent, &segment.url, MOST));
        let Ok((data, took)) = fetched else {
            playing.said.say(&format!("note engine: a segment couldn't be had: {}", fetched.err().unwrap_or_default()));
            continue;
        };
        if segment.ad != in_ad {
            in_ad = segment.ad;
            playing.said.say(if in_ad { "note engine: an ad break Twitch put in the stream starts" } else { "note engine: the ad break's over" });
        }
        // Stopped while it was coming: there's nothing to hand it to.
        if playing.stop.load(Ordering::Acquire) {
            return;
        }
        if let Err(e) = hand_on(playing, agent, &segment, &data, &mut inits) {
            playing.said.say(&format!("note engine: {e}"));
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
            q.resume = Some((segment.sequence + 1, segment.date.map(|d| d + f64::from(segment.duration))));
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
            playing.said.say(&format!("rate {}", variant.bandwidth));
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
        if let Some((number, date)) = q.resume.take() {
            // By when it starts, where both playlists say: a rendition's numbers are its own playlist's (hls.rs), and
            // nothing says two renditions' agree through an ad break. Half a second either way is the same segment. With
            // nothing that late yet, it's whatever comes after the newest.
            let dated = date.filter(|_| media.segments.iter().any(|s| s.date.is_some()));
            let from = match dated {
                Some(date) => media.segments.iter().find(|s| s.date.is_some_and(|d| d >= date - 0.5)).or(media.segments.last()).map_or(number, |s| if s.date.is_some_and(|d| d >= date - 0.5) { s.sequence } else { s.sequence + 1 }),
                None => number,
            };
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
        Source::Bytes(ts) => ts.hand(&playing.engine.0, &playing.said, segment, data),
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
/// segments when too much has piled up unread, and what's waiting put on if the one before never said it was over.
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
        Source::Bytes(ts) => {
            if ts.next.as_ref().is_some_and(|next| next.ahead() > WAITS) {
                // The one before should have played out by now.
                let _ = ts.on(engine, &playing.said);
            } else if ts.next.is_none() && f64::from(ts.feed.ahead()) > BEHIND {
                ts.feed.end();
                let fresh = ts.again();
                if ts.play(engine, &playing.said, fresh).is_ok() {
                    playing.said.say("note engine: fallen behind: back to the live edge");
                }
            }
        }
    }
}

/// What looking after a stream between its frames goes by.
pub(crate) struct Upkeep {
    /// When its last new frame came.
    pub(crate) last_frame: Instant,
    started_again: Option<Instant>,
    told_to_fail: Instant,
}

impl Upkeep {
    pub(crate) fn new() -> Upkeep {
        Upkeep { last_frame: Instant::now(), started_again: None, told_to_fail: Instant::now() }
    }
}

/// Whether the engine has a new frame. The HRESULT itself: S_OK a new frame, S_FALSE none (the wrapper says Ok to both).
/// Asked even while the picture isn't wanted, less often: a frame nobody asks for is one the engine never moves on from, and
/// behind it the stream piles up in its source's memory (seen: 19 MB a minute).
pub(crate) fn tick(playing: &Playing, upkeep: &mut Upkeep) -> bool {
    let engine = &playing.engine.0;
    let mut pts = 0i64;
    let new = unsafe { (Interface::vtable(engine).OnVideoStreamTick)(Interface::as_raw(engine), &mut pts) }.0 == 0;
    if new {
        upkeep.last_frame = Instant::now();
    }
    new
}

/// Looks after a stream that's playing, between its frames: a stream that follows a break goes on once the one before has
/// played out, an MP4 stream's sound is left out again after a new source, and a new size is said. And the engine giving up
/// partway through (before its first frame, whoever started it is still looking): an MPEG-TS stream starts again from its
/// last segments, once; if that doesn't do, or it's MSE, why it's over for the engine, for Windows' MediaPlayer to go on
/// with it.
pub(crate) fn look_after(playing: &Playing, upkeep: &mut Upkeep) -> R<()> {
    let engine = &playing.engine.0;
    let shown = playing.said.shown.load(Ordering::Acquire);
    if FAILS.load(Ordering::Relaxed) == 3 && (!shown || upkeep.told_to_fail.elapsed() > Duration::from_secs(15)) {
        if shown {
            playing.said.fail("told to (player stops)".into());
        }
        upkeep.told_to_fail = Instant::now();
    }
    if shown && let Some(why) = playing.said.take_failed() {
        let again = upkeep.started_again.is_none_or(|at| at.elapsed() > AGAIN_AFTER)
            && playing.source.lock().is_ok_and(|mut source| match &mut source.0 {
                Source::Bytes(ts) => ts.start_again(engine, &playing.said).is_ok(),
                Source::Mse { .. } => false,
            });
        if !again {
            return Err(why);
        }
        playing.said.say(&format!("note engine: {why}: its stream starts again"));
        (upkeep.started_again, upkeep.last_frame) = (Some(Instant::now()), Instant::now());
    }
    // What it was reading has played out: on to what's come since, if it's a stream of its own.
    if (playing.said.ended.swap(false, Ordering::AcqRel) || upkeep.last_frame.elapsed() > PLAYED_OUT)
        && let Ok(mut source) = playing.source.lock()
        && let Source::Bytes(ts) = &mut source.0
        && ts.played_out(upkeep.last_frame.elapsed())
    {
        upkeep.last_frame = Instant::now();
        if let Err(e) = ts.on(engine, &playing.said) {
            playing.said.say(&format!("note engine: {e}"));
        }
    }
    // A source it's just been given (the first, or a new one after a break in the stream) plays all its tracks.
    if playing.mp4
        && shown
        && playing.said.loaded.swap(false, Ordering::AcqRel)
        && playing.said.muted.load(Ordering::Relaxed)
        && let Err(e) = sound(engine, false)
    {
        playing.said.say(&format!("note engine: its sound couldn't be left out: {e}"));
    }
    if playing.said.resized.swap(false, Ordering::AcqRel) {
        let (mut width, mut height) = (0u32, 0u32);
        if unsafe { engine.GetNativeVideoSize(Some(&mut width), Some(&mut height)) }.is_ok() && width > 0 {
            playing.said.say(&format!("playing {width} {height}"));
        }
    }
    Ok(())
}

/// The engine's frame onto `to`, filling `width` by `height` from (`left`, `top`).
pub(crate) fn transfer(playing: &Playing, to: &ID3D11Texture2D, left: u32, top: u32, width: u32, height: u32) -> R<()> {
    let onto = RECT { left: left as i32, top: top as i32, right: (left + width) as i32, bottom: (top + height) as i32 };
    unsafe { playing.engine.0.TransferVideoFrame(to, None, &onto, None) }.map_err(w)
}

/// Takes each new frame onto the target, as often as frames can come, until it's stopped; and says when the picture's size
/// changes.
fn draw(playing: &Playing, frames: &Mutex<Frames>) {
    let (mut complained, mut upkeep) = (false, Upkeep::new());
    while !playing.stop.load(Ordering::Acquire) {
        if let Err(why) = look_after(playing, &mut upkeep) {
            // The daemon starts a player that has Windows' MediaPlayer play it: what this one's been told (the volume, the
            // limits) is the daemon's to say again.
            playing.said.say(&format!("fallback stopped {why}"));
            std::process::exit(0);
        }
        let new = tick(playing, &mut upkeep);
        if !VIDEO.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(50));
            continue;
        }
        if new && let Ok(mut f) = frames.lock() {
            let drawn = f.take(|t| {
                let (width, height) = t.fine();
                transfer(playing, &t.drawn, 0, 0, width, height)
            });
            if let Err(e) = drawn
                && !complained
            {
                playing.said.say(&format!("note frame: {e}"));
                complained = true;
            }
        }
        let fps = FPS.load(Ordering::Relaxed);
        std::thread::sleep(Duration::from_secs_f32(1.0 / (2.0 * if fps == 0 { 60.0 } else { fps.min(60) as f32 })));
    }
}

/// What a stream's told about itself, `word` with its `value`: its limits (`cap` and `floor`, as they stand, kept by whoever
/// listens), whether it's muted, how loud. False if `word` is none of those.
pub(crate) fn told(playing: &Playing, word: &str, value: u32, cap: &mut u32, floor: &mut u32) -> R<bool> {
    let engine = &playing.engine.0;
    match word {
        "cap" | "floor" => {
            if word == "cap" {
                *cap = value;
            } else {
                *floor = value;
            }
            // The fetching takes it up at its next segment.
            let (cap, floor) = (*cap, *floor);
            let _ = playing.abr.lock().map(|mut a| a.limits(cap, floor, Instant::now()));
        }
        "mute" => {
            playing.said.muted.store(value != 0, Ordering::Relaxed);
            unsafe { engine.SetMuted(value != 0) }.map_err(w)?;
            match playing.source.lock().as_deref_mut() {
                Ok(Free(Source::Bytes(ts))) => ts.sounds(engine, &playing.said)?,
                // Before its first frame the engine doesn't know the stream's tracks yet: `look_after` leaves a muted
                // one's sound out once it does.
                _ if playing.said.shown.load(Ordering::Acquire) => sound(engine, value == 0)?,
                _ => {}
            }
        }
        "volume" => unsafe { engine.SetVolume(f64::from(value.min(100)) / 100.0) }.map_err(w)?,
        _ => return Ok(false),
    }
    Ok(true)
}

/// Whether the picture's wanted at all (`video`), for whoever draws.
pub(crate) fn picture_wanted() -> bool {
    VIDEO.load(Ordering::Relaxed)
}

/// What every stream's told at once, `word` with its `value`: whether the picture's wanted, and at most how many frames a
/// second. False if `word` is neither.
pub(crate) fn told_all(word: &str, value: u32) -> bool {
    match word {
        "video" => VIDEO.store(value != 0, Ordering::Relaxed),
        "fps" => FPS.store(value, Ordering::Relaxed),
        _ => return false,
    }
    true
}

/// What comes in on stdin, until it closes.
fn listen(playing: &Playing, mut cap: u32, mut floor: u32) {
    let mut told_no_controls = false;
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        let (word, words) = line.split_once(' ').unwrap_or((line.as_str(), ""));
        let value: u32 = words.trim().parse().unwrap_or(0);
        let done: R<()> = match word {
            "direct" => {
                DIRECT.store(value != 0, Ordering::Relaxed);
                Ok(())
            }
            // Windows' media controls are MediaPlayer's: the engine doesn't put itself there.
            "media" if value != 0 && !told_no_controls => {
                told_no_controls = true;
                Err("Windows' media controls come only with Windows' MediaPlayer".into())
            }
            _ if told_all(word, value) => Ok(()),
            _ => told(playing, word, value, &mut cap, &mut floor).map(|_| ()),
        };
        if let Err(e) = done {
            playing.said.say(&format!("note {word}: {e}"));
        }
    }
}
