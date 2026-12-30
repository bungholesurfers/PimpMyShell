//! The player that fetches the stream itself and hands it to Windows' Media Engine, which decodes on our own Direct3D device:
//! each frame goes from the decoder onto our target in one blit on that device, with nothing shared between devices and no
//! texture made and done away with for every frame, which is what MediaPlayer's frame server does (winrt.rs) and what most of
//! the kernel's time for a TwaTV went on (measured: System's time a quarter to a third of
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
use crate::fade::Fade;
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
const START_BACK: usize = 4;
/// What's said of a stream whose playlist stopped coming before there was anything to show.
pub(crate) const NO_PLAYLIST: &str = "failed its playlist couldn't be had";
/// How far behind the newest segment it may fall (after a stall, say), in seconds, before it goes back to near it: with
/// longer segments than Twitch's usual 2 s, farther (`behind`).
const BEHIND: f64 = 12.0;
/// How often a playlist's looked at while its next segment's due.
const OFTEN: Duration = Duration::from_millis(400);
/// How much it keeps of what it's played, in seconds, with MSE.
const KEEP_PLAYED: f64 = 10.0;
/// How many of the last segments handed on are kept, with MPEG-TS: what a stream that has to start again starts with, so
/// that it has a few seconds in hand, as the first did.
const KEPT: usize = 4;
/// How much may wait for the stream before it to play out, in seconds, before it's put on regardless: a segment more than one
/// starts with, for segments of the usual length and longer ones alike (`waits`).
const WAITS: f32 = 10.0;
/// How long no new frame has to have come from a stream that's all been read for it to have played out: the engine doesn't
/// say when one has (no ENDED from a byte stream with no length).
const PLAYED_OUT: Duration = Duration::from_millis(400);
/// How often a stream that's playing is looked at for being late, and how long it's left to settle after it starts, or
/// starts again, or changes size.
const LOOK: Duration = Duration::from_millis(2500);
const SETTLES: Duration = Duration::from_secs(5);
/// How long after a stream's started again for being late it may be again: twice as long after each, up to the most.
const LATE_AGAIN: Duration = Duration::from_secs(10);
const LATE_AGAIN_MOST: Duration = Duration::from_secs(80);
/// How long no new frame has to have come from a stream with nothing left unread for it to have run out of what it had in hand.
const DRY: Duration = Duration::from_millis(250);
/// How many frames have to have come of a source for its clock to be running.
const GOING: u32 = 10;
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
    /// It's in the wings, to take another's place (wall.rs's `Next`): what it says is nobody's business till then.
    pub(crate) unseen: AtomicBool,
    /// Whether it's muted (`mute`), as it starts: then the stream's sound isn't played at all (`sound`).
    pub(crate) muted: AtomicBool,
    /// Its sound's coming and going. (It's `muted` once it's gone.)
    fade: Fade,
    /// Its first frame is ready.
    pub(crate) shown: AtomicBool,
    /// It's playing; and the picture's size may have changed, to be said.
    playing: AtomicBool,
    resized: AtomicBool,
    /// It's run out of video, and waits for more.
    waiting: AtomicBool,
    failed: Mutex<Option<String>>,
    /// Its playlist's stopped coming, before there was anything to show: the stream's doing.
    pub(crate) gone: AtomicBool,
    /// The stream's over, and all there was of it has been fetched: said, unless it was in the wings then (wall.rs's `take_over`).
    pub(crate) finished: AtomicBool,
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
            unseen: AtomicBool::new(false),
            muted: AtomicBool::new(true),
            fade: Fade::new(),
            shown: AtomicBool::new(false),
            playing: AtomicBool::new(false),
            resized: AtomicBool::new(false),
            waiting: AtomicBool::new(false),
            failed: Mutex::new(None),
            gone: AtomicBool::new(false),
            finished: AtomicBool::new(false),
            loaded: AtomicBool::new(false),
            ended: AtomicBool::new(false),
            opened: AtomicBool::new(false),
        }
    }

    /// A line for the daemon, as this stream's.
    pub(crate) fn say(&self, line: &str) {
        if self.over.load(Ordering::Acquire) || self.unseen.load(Ordering::Acquire) {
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
            said.waiting.store(false, Ordering::Release);
            said.playing.store(true, Ordering::Release);
            said.resized.store(true, Ordering::Release);
        } else if is(MF_MEDIA_ENGINE_EVENT_FIRSTFRAMEREADY) {
            said.shown.store(FAILS.load(Ordering::Relaxed) != 2, Ordering::Release);
        } else if is(MF_MEDIA_ENGINE_EVENT_ENDED) {
            said.ended.store(true, Ordering::Release);
        } else if is(MF_MEDIA_ENGINE_EVENT_LOADEDMETADATA) {
            said.loaded.store(true, Ordering::Release);
        } else if is(MF_MEDIA_ENGINE_EVENT_WAITING) {
            said.waiting.store(true, Ordering::Release);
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
    fn sounds(&mut self, engine: &IMFMediaEngine, said: &Arc<Said>) -> R<()> {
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
    fn play(&mut self, engine: &IMFMediaEngine, said: &Arc<Said>, feed: Arc<Feed>) -> R<()> {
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
    fn hand(&mut self, engine: &IMFMediaEngine, said: &Arc<Said>, segment: &Segment, data: &[u8]) -> R<()> {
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
    fn start_again(&mut self, engine: &IMFMediaEngine, said: &Arc<Said>) -> R<()> {
        self.feed.end();
        if self.next.is_some() {
            return self.on(engine, said);
        }
        let fresh = self.again();
        self.play(engine, said, fresh)
    }

    /// On to what's waiting, if anything is.
    fn on(&mut self, engine: &IMFMediaEngine, said: &Arc<Said>) -> R<()> {
        match self.next.take() {
            Some(next) => self.play(engine, said, next),
            None => Ok(()),
        }
    }
}

/// One of the sizes a stream comes in.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Rendition {
    pub(crate) bandwidth: u32,
    /// How many a second.
    pub(crate) frames: f32,
    /// How many pixels its shorter side has: its lines, but for one that's upright.
    pub(crate) lines: u32,
    /// How much there is to decode in it (share.rs).
    pub(crate) work: f32,
}

/// All a playing stream's threads share.
pub(crate) struct Playing {
    pub(crate) engine: Free<IMFMediaEngine>,
    source: Mutex<Free<Source>>,
    abr: Mutex<Abr>,
    pub(crate) said: Arc<Said>,
    pub(crate) stop: AtomicBool,
    /// Lowest bandwidth first, as `abr` counts them.
    renditions: Vec<Rendition>,
    /// Whether the card decodes it, and whether it could go from there to the processor and back: Windows' H.264 decoder does both.
    pub(crate) on_card: bool,
    pub(crate) either: bool,
    /// It's fragmented MP4, through MSE.
    mp4: bool,
    /// It was started smaller than it might be, for want of room: as the rendition with this bandwidth.
    pub(crate) smaller: Option<u32>,
    /// When a segment was first handed on: nothing to show is the engine's doing only after that.
    pub(crate) first_segment: Mutex<Option<Instant>>,
}

impl Playing {
    /// How many frames a second the rendition it's fetching has.
    pub(crate) fn frames_a_second(&self) -> f32 {
        self.rendition().frames
    }

    /// The rendition it's fetching.
    pub(crate) fn rendition(&self) -> Rendition {
        let at = self.abr.lock().map_or(0, |a| a.at);
        self.renditions.get(at).copied().unwrap_or(Rendition { bandwidth: 0, frames: 30.0, lines: 0, work: 0.0 })
    }

    /// Whether it's MP4 that's run out of video (of MPEG-TS, `Upkeep` knows: `run_dry`).
    pub(crate) fn waits(&self) -> bool {
        self.mp4 && self.said.waiting.load(Ordering::Acquire)
    }

    /// How much there'd be to decode in it a size smaller: None if it's as small as it's to come (share.rs's `LEAST_LINES`).
    pub(crate) fn less(&self) -> Option<f32> {
        let at = self.abr.lock().map_or(0, |a| a.at);
        at.checked_sub(1).and_then(|at| self.renditions.get(at)).filter(|r| r.lines >= crate::share::LEAST_LINES).map(|r| r.work)
    }
}

/// Why a stream didn't start: it didn't come, which isn't the engine's doing and would be no better with Windows' MediaPlayer, or
/// something here couldn't, which might.
pub(crate) enum NotStarted {
    Stream(String),
    Engine(String),
}

impl From<String> for NotStarted {
    fn from(why: String) -> NotStarted {
        NotStarted::Engine(why)
    }
}

impl From<&str> for NotStarted {
    fn from(why: &str) -> NotStarted {
        NotStarted::Engine(why.into())
    }
}

impl std::fmt::Display for NotStarted {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let (NotStarted::Stream(why) | NotStarted::Engine(why)) = self;
        f.write_str(why)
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
    let (playing, variants) = match start(&agent, url, &[], cap, floor, &device, None, Some(true)) {
        Ok(p) => p,
        Err(NotStarted::Stream(e)) => {
            say(&format!("failed {e}"));
            return Ended::Played;
        }
        Err(NotStarted::Engine(e)) => return Ended::Couldnt(e),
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
        if playing.said.gone.load(Ordering::Acquire) {
            stop(&playing);
            say(NO_PLAYLIST);
            return Ended::Played;
        }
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
/// The engine plays on `device`; `slot` is which of a wall's streams it is, if it's one. `on_card`: whether the card decodes it, or
/// None for wherever there's room (share.rs). One of a wall's that's told where is another's replacement, and unseen. `known`: the
/// renditions `url` was found to have before, if it was: Twitch only answers it for so long.
#[allow(clippy::too_many_arguments)]
pub(crate) fn start(agent: &net::Agent, url: &str, known: &[Variant], cap: u32, floor: u32, device: &ID3D11Device, slot: Option<u32>, on_card: Option<bool>) -> Result<(Arc<Playing>, Vec<Variant>), NotStarted> {
    let variants = if known.is_empty() {
        let (master, _) = net::get(agent, url, MOST).map_err(|e| NotStarted::Stream(format!("its playlist: {e}")))?;
        hls::variants(&String::from_utf8_lossy(&master), url)
    } else {
        known.to_vec()
    };
    if variants.is_empty() {
        // Sound alone, or not a playlist at all: Windows' MediaPlayer would have no picture of it either.
        return Err(NotStarted::Stream("its playlist has no renditions with a picture".into()));
    }
    let bandwidths = || variants.iter().map(|v| v.bandwidth).collect();
    let mut abr = Abr::new(bandwidths(), cap, floor, Instant::now());
    let renditions: Vec<_> = variants.iter().map(|v| Rendition { bandwidth: v.bandwidth, frames: v.frames_a_second, lines: v.width.min(v.height), work: crate::share::work(v.width, v.height, v.frames_a_second) }).collect();
    let either = variants[abr.at].codecs.contains("avc1");
    let replaces = on_card.is_some();
    // Where there's room for it, in a size there's room for, if it's known how much there is.
    let (on_card, smaller) = match (on_card, slot) {
        (Some(on_card), _) => (on_card, 0),
        (None, None) => (true, 0),
        (None, Some(slot)) => {
            let sizes: Vec<f32> = renditions[..=abr.at].iter().rev().enumerate().take_while(|(i, r)| *i == 0 || r.lines >= crate::share::LEAST_LINES).map(|(_, r)| r.work).collect();
            crate::share::place(slot as usize, &sizes, either)
        }
    };
    if smaller > 0 {
        abr = Abr::new(bandwidths(), renditions[abr.at - smaller].bandwidth, floor, Instant::now());
    }
    let first = &variants[abr.at];
    let (media, _) = net::get(agent, &first.url, MOST).map_err(|e| NotStarted::Stream(format!("a rendition's playlist: {e}")))?;
    let media = hls::media(&String::from_utf8_lossy(&media), &first.url).ok_or_else(|| NotStarted::Stream("a rendition's playlist isn't one".into()))?;
    let mp4 = media.segments.iter().any(|s| s.map.is_some());

    unsafe { MFStartup(MF_VERSION, MFSTARTUP_FULL) }.map_err(w)?;
    crate::soft::ours();
    let said = Arc::new(Said::new(slot));
    said.unseen.store(slot.is_some() && replaces, Ordering::Release);
    let smaller = (smaller > 0).then(|| renditions[abr.at].bandwidth);
    let (engine, source) = unsafe { engine(device, &said, mp4, &first.codecs, on_card) }?;
    let playing = Arc::new(Playing { engine: Free(engine), source: Mutex::new(Free(source)), abr: Mutex::new(abr), said, stop: AtomicBool::new(false), renditions, on_card, either, mp4, smaller, first_segment: Mutex::new(None) });
    playing.said.say(&format!("note engine: Windows' media engine on our own device, decoding on the {}, {}", if on_card { "card" } else { "processor" }, if mp4 { "fragmented MP4 through MSE" } else { "MPEG-TS through a stream of ours" }));
    Ok((playing, variants))
}

/// The engine, on `device`, decoding there or on the processor and drawing frames when asked, muted to start with; and where
/// segments go.
unsafe fn engine(device: &ID3D11Device, said: &Arc<Said>, mp4: bool, codecs: &str, on_card: bool) -> R<(IMFMediaEngine, Source)> {
    unsafe {
        // It uses the device from threads of its own.
        // What it returns is whether it was so before.
        let _ = device.cast::<ID3D10Multithread>().map_err(w)?.SetMultithreadProtected(true);
        let (mut token, mut manager) = (0u32, None);
        MFCreateDXGIDeviceManager(&mut token, &mut manager).map_err(w)?;
        let manager = manager.ok_or("no device manager")?;
        manager.ResetDevice(device, token).map_err(w)?;
        let manager = if on_card { manager } else { crate::soft::without_decoder(manager) };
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
        // anyway, and in it ten sets woke the player ~10% more often, and a stream kept falling behind.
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
fn bytes(engine: &IMFMediaEngine, said: &Arc<Said>, feed: &Arc<Feed>) -> R<()> {
    said.playing.store(false, Ordering::Release);
    said.ended.store(false, Ordering::Release);
    unsafe {
        engine.cast::<IMFMediaEngineEx>().map_err(w)?.SetSourceFromByteStream(&Live::stream(feed.clone()), &BSTR::from("live.ts")).map_err(w)?;
        engine.Play().map_err(w)?;
    }
    if let Some(turn) = said.fade.again() {
        comes(engine, said, turn);
    }
    Ok(())
}

/// How loud the engine plays it, as its fade has it.
fn loud(engine: &IMFMediaEngine, volume: f64) {
    let _ = unsafe { engine.SetVolume(volume) };
}

/// Its sound comes up, once it's playing, as was asked at `turn`.
fn comes(engine: &IMFMediaEngine, said: &Arc<Said>, turn: u32) {
    loud(engine, said.fade.loudness());
    let (theirs, engine_theirs) = (said.clone(), Free(engine.clone()));
    let work = move || {
        let engine = engine_theirs;
        let said = theirs;
        said.fade.follow(turn, |v| loud(&engine.0, v), || said.playing.load(Ordering::Acquire), || said.over.load(Ordering::Acquire));
    };
    if std::thread::Builder::new().name("twatch-fade".into()).spawn(work).is_err() {
        // Then it's there at once.
        said.fade.follow(turn, |v| loud(engine, v), || true, || false);
    }
}

/// Its sound goes, and once it has, it isn't played at all.
fn goes(playing: &Arc<Playing>) {
    let turn = playing.said.fade.ask(false);
    let theirs = playing.clone();
    let work = move || {
        let said = &theirs.said;
        if !said.fade.follow(turn, |v| loud(&theirs.engine.0, v), || true, || said.over.load(Ordering::Acquire)) {
            return;
        }
        let Ok(_hands) = said.fade.hands.lock() else { return };
        if !said.fade.is_past(turn)
            && let Err(e) = heard(&theirs, false)
        {
            said.say(&format!("note mute: {e}"));
        }
    };
    if std::thread::Builder::new().name("twatch-fade".into()).spawn(work).is_err() {
        let _ = heard(playing, false);
    }
}

/// Has its sound played, or not.
fn heard(playing: &Playing, on: bool) -> R<()> {
    let engine = &playing.engine.0;
    playing.said.muted.store(!on, Ordering::Relaxed);
    unsafe { engine.SetMuted(!on) }.map_err(w)?;
    if playing.mp4 {
        // Before its first frame the engine doesn't know the stream's tracks yet: `look_after` leaves a muted one's sound out once it
        // does.
        if playing.said.shown.load(Ordering::Acquire) {
            sound(engine, on)?;
        }
    } else if let Ok(mut source) = playing.source.lock()
        && let Source::Bytes(ts) = &mut source.0
    {
        ts.sounds(engine, &playing.said)?;
    }
    Ok(())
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

/// It's to stop: nothing more is fetched for it, and nothing it says is anybody's news.
pub(crate) fn over(playing: &Playing) {
    playing.stop.store(true, Ordering::Release);
    playing.said.over.store(true, Ordering::Release);
}

/// Stops it: the threads let go, the engine shut down; once its sound's gone, if it was heard, of what it still has in hand.
pub(crate) fn stop(playing: &Arc<Playing>) {
    over(playing);
    if playing.said.fade.is_on() && playing.said.playing.load(Ordering::Acquire) {
        let turn = playing.said.fade.ask(false);
        playing.said.fade.follow(turn, |v| loud(&playing.engine.0, v), || true, || false);
    }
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
    let (mut in_ad, mut broken) = (false, false);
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
        let Some((at, mut segment)) = next else {
            playing.said.finished.store(true, Ordering::Release);
            playing.said.say("ended");
            return;
        };
        // Once more if it doesn't come: a connection that went away, as they do through a proxy.
        let fetched = net::get(agent, &segment.url, MOST).or_else(|_| net::get(agent, &segment.url, MOST));
        carry(&mut segment, &mut broken, fetched.is_ok());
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
        let to = playing.abr.lock().ok().map(|mut a| {
            a.fetched(data.len(), took, segment.duration, Instant::now());
            a.at
        });
        // Of its own accord, or as it's been told to meanwhile.
        if to.is_some_and(|to| to != at)
            && let Ok(mut q) = queue.inner.lock()
        {
            // The rest of what's queued is the other rendition's: the playlist goes on from the next segment in the new one.
            q.segments.clear();
            q.resume = Some((segment.sequence + 1, segment.date.map(|d| d + f64::from(segment.duration))));
        }
        keep_up(playing, segment.duration);
    }
}

/// Has `segment` start a new run of times if one before it was to and never came (`broken`), and leaves that for the next if it
/// didn't come either (`came`): put on after the one before as if it followed on, it would stop the engine.
fn carry(segment: &mut Segment, broken: &mut bool, came: bool) {
    segment.discontinuity |= *broken;
    *broken = !came && segment.discontinuity;
}

/// Where a playlist with `segments` in it goes on from, and whether that's a break in the stream, `last` being the newest there's been
/// of it: from the one after that; or from a few back from its newest to start with, and again if that's fallen out of its window, or
/// if it's begun again, with numbers far lower than it had. One that's a few behind hasn't, as another server's copy of it or another
/// rendition's may be: there's nothing new in it yet.
fn next_from(last: Option<u64>, segments: &[Segment]) -> (u64, bool) {
    let first = segments.first().map_or(0, |s| s.sequence);
    let begun_again = |last: u64| segments.last().is_some_and(|s| s.sequence.saturating_add(segments.len().max(START_BACK) as u64) < last);
    match last {
        Some(l) if l + 1 >= first && !begun_again(l) => (l + 1, false),
        was => (segments.iter().rev().nth(START_BACK - 1).or(segments.first()).map_or(0, |s| s.sequence), was.is_some()),
    }
}

/// How long before a playlist's looked at again, whose newest segment lasts `lasts` seconds and was first seen `since` ago: until
/// just before the next is due, then often till it's there; less and less, of one that has stopped. Not by the playlist's own target,
/// which Twitch sets at three times what its segments last.
fn look_again(lasts: f32, since: Duration) -> Duration {
    let due = Duration::from_secs_f32(lasts.clamp(0.5, 10.0) * 0.9);
    match due.checked_sub(since) {
        Some(left) if left > OFTEN => left,
        _ => (since.saturating_sub(due) / 4).clamp(OFTEN, Duration::from_secs(3)),
    }
}

/// Follows the playlist of the rendition `abr` chooses, queueing each new segment, until it's stopped or the stream ends.
fn follow(playing: &Playing, agent: &net::Agent, variants: &[Variant], queue: &Queue) {
    let (mut last, mut said_rate, mut fails) = (None::<u64>, 0u32, 0u32);
    // When its newest segment was first seen, and how long that one lasts.
    let mut newest = (Instant::now(), 2.0);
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
                    playing.said.gone.store(true, Ordering::Release);
                }
                return end(queue);
            }
            std::thread::sleep(Duration::from_secs(1));
            continue;
        };
        fails = 0;
        // On to another rendition while this one's was coming: that's the one to go by.
        if playing.abr.lock().is_ok_and(|a| a.at != at) {
            continue;
        }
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
        let (from, broken) = next_from(last, &media.segments);
        for (n, segment) in media.segments.iter().filter(|s| s.sequence >= from).enumerate() {
            let mut segment = segment.clone();
            segment.discontinuity |= broken && n == 0;
            last = Some(segment.sequence);
            newest = (began, segment.duration);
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
        std::thread::sleep(look_again(newest.1, newest.0.elapsed()));
    }
}

/// Hands `segment`'s `data` on to the engine: through MSE after its init segment, if that isn't the one in already; or into
/// the byte stream, a new one at a discontinuity.
fn hand_on(playing: &Playing, agent: &net::Agent, segment: &Segment, data: &[u8], inits: &mut Vec<(String, Vec<u8>)>) -> R<()> {
    // Fetched before the source is held: others would wait for the network with it.
    if let Some(map) = &segment.map
        && !inits.iter().any(|(u, _)| u == map)
    {
        let (bytes, _) = net::get(agent, map, MOST).map_err(|e| format!("an init segment: {e}"))?;
        inits.push((map.clone(), bytes));
    }
    let mut source = playing.source.lock().map_err(|_| "the source's lock")?;
    match &mut source.0 {
        Source::Mse { buffer, init, .. } => {
            if let Some(map) = &segment.map
                && init.as_ref() != Some(map)
            {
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

/// How far behind the newest segment it may fall, with segments of `segment` seconds: more than what it starts with, and one more
/// after it, or it would be told it had fallen behind for only starting.
fn behind(segment: f32) -> f64 {
    BEHIND.max(f64::from(segment) * (KEPT.max(START_BACK) as f64 + 2.0))
}

/// What put it behind, for the log, when the longest that nothing came for lately was `longest` seconds: segments of `segment` seconds
/// come about as far apart as they're long.
fn why_behind(longest: f32, segment: f32) -> String {
    if longest > 2.0 * segment + 2.0 { format!("its video came late: none for {longest:.0} s") } else { format!("its video came as it should, {longest:.1} s apart at the most: it's the decoding that's slow") }
}

/// How much may wait for the stream before it to play out, with segments of `segment` seconds.
fn waits(segment: f32) -> f32 {
    WAITS.max(segment * (KEPT as f32 + 1.0))
}

/// Keeps it near the live edge, and its memory small, its segments being `segment` seconds long: with MSE, to the start of what's
/// buffered at first, back near the end when it's fallen too far behind, and what's long played let go of; with the byte stream, a
/// new one from the newest segments when too much has piled up unread, and what's waiting put on if the one before never said it
/// was over.
fn keep_up(playing: &Playing, segment: f32) {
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
            if now < start || end - now > behind(segment) {
                let _ = engine.SetCurrentTime(if now < start { start } else { end - 3.0 });
            } else if now - start > 3.0 * KEEP_PLAYED {
                let _ = buffer.Remove(start, now - KEEP_PLAYED);
            }
        },
        Source::Bytes(ts) => {
            if ts.next.as_ref().is_some_and(|next| next.ahead() > waits(segment)) {
                // The one before should have played out by now.
                let _ = ts.on(engine, &playing.said);
            } else if ts.next.is_none() && f64::from(ts.feed.ahead()) > behind(segment) {
                let why = why_behind(ts.feed.longest_wait().as_secs_f32(), segment);
                ts.feed.end();
                let fresh = ts.again();
                if ts.play(engine, &playing.said, fresh).is_ok() {
                    playing.said.say(&format!("note engine: fallen behind: back to the live edge ({why})"));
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
    timing: Timing,
    /// Its clock's stopped, with nothing left to show: since when, and how much of the stream had come by then.
    dry: Option<(Instant, f32)>,
    /// When it last went on after that.
    went_on: Option<Instant>,
    /// How many frames have come of what it's reading, by when that began: it's going once a few have.
    from: (Option<Instant>, u32),
}

/// How a stream's frames have come since it was last looked at (`on_time`).
struct Timing {
    since: Instant,
    shown: u32,
    /// How many the engine had let go of as too late, by then: None until it's settled.
    dropped: Option<u32>,
    /// How many looks in a row it's been behind.
    behind: u32,
    /// When it was last started again for being late, and how long after that it may be again.
    again: Option<Instant>,
    wait: Duration,
}

impl Timing {
    /// Looked at from now on, once it's had time to settle.
    fn settle(&mut self) {
        (self.since, self.dropped, self.behind) = (Instant::now() + SETTLES, None, 0);
    }
}

/// How a stream keeps up with its own clock.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Kept {
    Up,
    /// A good part of its frames come too late to be shown.
    Behind,
    /// Nearly all of them do: a picture that's frozen, but for one now and then.
    Lost,
}

/// How one keeps up that showed `shown` frames a second and let go of `dropped`, where `wanted` were asked for of the `comes`
/// there are.
fn kept(shown: f32, dropped: f32, wanted: f32, comes: f32) -> Kept {
    if dropped > comes / 2.0 && shown < wanted / 8.0 {
        Kept::Lost
    } else if dropped > comes / 5.0 && shown < wanted * 0.7 {
        Kept::Behind
    } else {
        Kept::Up
    }
}

impl Upkeep {
    pub(crate) fn new() -> Upkeep {
        let timing = Timing { since: Instant::now() + SETTLES, shown: 0, dropped: None, behind: 0, again: None, wait: LATE_AGAIN };
        Upkeep { last_frame: Instant::now(), started_again: None, told_to_fail: Instant::now(), timing, dry: None, went_on: None, from: (None, 0) }
    }

    /// Whether it's had video to show for the last `while_`: a frame that's missing otherwise says nothing of how it's decoded.
    pub(crate) fn supplied(&self, while_: Duration) -> bool {
        self.dry.is_none() && self.went_on.is_none_or(|at| at.elapsed() > while_)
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
        upkeep.timing.shown += 1;
        upkeep.from.1 += 1;
    }
    new
}

/// How many of the stream's frames the engine has let go of as too late, since it started: none if it won't say.
fn dropped(engine: &IMFMediaEngine) -> u32 {
    engine.cast::<IMFMediaEngineEx>().and_then(|e| unsafe { e.GetStatistics(MF_MEDIA_ENGINE_STATISTIC_FRAMES_DROPPED) }).map_or(0, |v| unsafe { v.Anonymous.Anonymous.Anonymous.ulVal })
}

/// Looks, every `LOOK`, at whether a stream's frames come in time for the engine's own clock, and says `late` of one that has
/// lost it or keeps falling behind, for the daemon to have it play a smaller rendition if it goes on.
///
/// A stream whose segments start coming later than they did stays late: they come only as fast as they're played, and the engine's clock
/// doesn't wait. So one that has lost it starts again from its last segments, with a few seconds in hand. (One that only a busy moment
/// put behind catches up by itself, soft.rs.)
fn on_time(playing: &Playing, upkeep: &mut Upkeep) {
    let t = &mut upkeep.timing;
    // Not one that isn't asked for all its frames.
    if !VIDEO.load(Ordering::Relaxed) {
        return t.settle();
    }
    let now = Instant::now();
    let Some(took) = now.checked_duration_since(t.since) else { return };
    let Some(before) = t.dropped else {
        (t.since, t.shown, t.dropped) = (now, 0, Some(dropped(&playing.engine.0)));
        return;
    };
    if took < LOOK {
        return;
    }
    let (secs, comes, cap) = (took.as_secs_f32(), playing.frames_a_second(), FPS.load(Ordering::Relaxed) as f32);
    let all = dropped(&playing.engine.0);
    let gone = all.saturating_sub(before);
    let how = kept(t.shown as f32 / secs, gone as f32 / secs, if cap > 0.0 { comes.min(cap) } else { comes }, comes);
    (t.since, t.shown, t.dropped) = (now, 0, Some(all));
    t.behind = if how == Kept::Up { 0 } else { t.behind + 1 };
    if t.behind > 0 && t.behind.is_multiple_of(2) {
        playing.said.say("late");
    }
    if how != Kept::Lost || t.again.is_some_and(|at| at.elapsed() < t.wait) {
        return;
    }
    let Ok(mut source) = playing.source.lock() else { return };
    let Source::Bytes(ts) = &mut source.0 else { return };
    if ts.start_again(&playing.engine.0, &playing.said).is_ok() {
        playing.said.say("note engine: its frames come too late for its clock: back a few seconds");
        if t.behind == 1 {
            playing.said.say("late");
        }
        t.wait = if t.again.is_some_and(|at| at.elapsed() < 2 * LATE_AGAIN_MOST) { (t.wait * 2).min(LATE_AGAIN_MOST) } else { LATE_AGAIN };
        t.again = Some(now);
        t.settle();
    }
}

/// Stops the engine's clock when a stream's run out of video, and lets it go on once there's some again. For a byte stream the engine
/// doesn't: its clock runs on, and it drops what comes after as late. (With a segment going in just now, it's looked at the next time:
/// whoever draws doesn't wait.)
fn run_dry(playing: &Playing, upkeep: &mut Upkeep) {
    let Ok(source) = playing.source.try_lock() else { return };
    let Source::Bytes(ts) = &source.0 else { return };
    let engine = &playing.engine.0;
    if upkeep.from.0 != Some(ts.since) {
        upkeep.from = (Some(ts.since), 0);
    }
    match upkeep.dry {
        // Not one that's only just started, or gone on, whose first frames are on their way: the first is there a while before the
        // clock runs.
        None if ts.next.is_none() && upkeep.last_frame.elapsed() > DRY && upkeep.from.1 > GOING && upkeep.went_on.is_none_or(|at| at.elapsed() > 4 * DRY) && ts.feed.ahead() == 0.0 => {
            if unsafe { engine.Pause() }.is_ok() {
                upkeep.dry = Some((Instant::now(), ts.feed.came()));
                playing.said.say("buffering");
            }
        }
        // Two segments, or one that's been there as long as it lasts: with less, the next to be a moment late would stop it again.
        Some((since, had)) => {
            let (came, segment) = (ts.feed.came() - had, ts.kept.back().map_or(2.0, |(_, s)| *s));
            // Another source since: that one plays by itself.
            if ts.next.is_some() || came < 0.0 || came > 1.5 * segment || (came > 0.0 && since.elapsed().as_secs_f32() > 2.0 * segment) {
                let _ = unsafe { engine.Play() };
                upkeep.dry = None;
                (upkeep.went_on, upkeep.last_frame) = (Some(Instant::now()), Instant::now());
                upkeep.timing.settle();
            }
        }
        None => {}
    }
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
        let again = !playing.mp4
            && upkeep.started_again.is_none_or(|at| at.elapsed() > AGAIN_AFTER)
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
    // The source of an MP4 stream is held for as long as a segment takes to go in, and none of this is for one.
    if shown && !playing.mp4 {
        run_dry(playing, upkeep);
    }
    // What it was reading has played out: on to what's come since, if it's a stream of its own.
    if !playing.mp4
        && (playing.said.ended.swap(false, Ordering::AcqRel) || upkeep.last_frame.elapsed() > PLAYED_OUT)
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
        upkeep.timing.settle();
    }
    if shown && !playing.mp4 {
        on_time(playing, upkeep);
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
pub(crate) fn told(playing: &Arc<Playing>, word: &str, value: u32, cap: &mut u32, floor: &mut u32) -> R<bool> {
    let (engine, fade) = (&playing.engine.0, &playing.said.fade);
    match word {
        "cap" | "floor" => {
            if word == "cap" {
                *cap = value;
            } else {
                *floor = value;
            }
            // The fetching takes it up at its next segment (`fetch`).
            let (cap, floor) = (*cap, *floor);
            let _ = playing.abr.lock().map(|mut a| a.limits(cap, floor, Instant::now()));
        }
        "mute" if value != 0 => {
            if fade.is_on() {
                goes(playing);
            }
        }
        "mute" => {
            if !fade.is_on() {
                let _hands = fade.hands.lock();
                // It may be on its way out still: then it's only to come back up. Said first, so that what `heard` starts again with its
                // sound comes up from nothing.
                fade.ask(true);
                loud(engine, fade.loudness());
                let done = heard(playing, true);
                comes(engine, &playing.said, fade.ask(true));
                done?;
            }
        }
        "volume" => {
            fade.set_volume(value);
            loud(engine, fade.loudness());
        }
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
fn listen(playing: &Arc<Playing>, mut cap: u32, mut floor: u32) {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_playlist_is_looked_at_as_its_next_segment_s_due_and_often_till_it_s_there() {
        let secs = Duration::from_secs_f32;
        // Just seen: when the next one's nearly due, by how long they last, whatever the playlist says of their longest.
        assert!((look_again(2.0, Duration::ZERO).as_secs_f32() - 1.8).abs() < 0.01);
        assert!((look_again(4.17, secs(0.5)).as_secs_f32() - 3.253).abs() < 0.01);
        // Due, or a little late: often.
        assert_eq!(look_again(2.0, secs(1.7)), OFTEN);
        assert_eq!(look_again(2.0, secs(2.5)), OFTEN);
        // A stream that's stopped coming is asked after less and less, and never less than every few seconds.
        assert!(look_again(2.0, secs(8.0)) > 3 * OFTEN);
        assert_eq!(look_again(2.0, secs(600.0)), Duration::from_secs(3));
    }

    /// Segments numbered from `from`, up to but not `to`.
    fn segments(from: u64, to: u64) -> Vec<Segment> {
        (from..to).map(|sequence| Segment { sequence, duration: 2.0, url: String::new(), map: None, discontinuity: false, ad: false, date: None }).collect()
    }

    #[test]
    fn a_playlist_goes_on_from_the_last_segment_and_from_near_its_newest_when_it_s_begun_again() {
        assert_eq!(next_from(None, &segments(100, 115)), (111, false), "a few back from the newest to start with");
        assert_eq!(next_from(None, &segments(0, 2)), (0, false), "all there is, of a stream that's only just started");
        assert_eq!(next_from(Some(114), &segments(101, 116)), (115, false));
        assert_eq!(next_from(Some(114), &segments(100, 115)), (115, false), "nothing new");
        assert_eq!(next_from(Some(50), &segments(100, 115)), (111, true), "it's fallen out of the window");
        assert_eq!(next_from(Some(114), &segments(98, 113)), (115, false), "a copy that's a few behind");
        assert_eq!(next_from(Some(5000), &segments(0, 1)), (0, true), "begun again, from nought");
        assert_eq!(next_from(Some(5000), &segments(200, 215)), (211, true));
        assert_eq!((next_from(None, &[]), next_from(Some(7), &[])), ((0, false), (8, false)));
    }

    #[test]
    fn a_break_in_the_stream_isnt_lost_with_the_segment_that_said_it() {
        let mut all = segments(0, 6);
        all[1].discontinuity = true;
        let (mut broken, came) = (false, [true, false, false, true, true, false]);
        for (segment, came) in all.iter_mut().zip(came) {
            carry(segment, &mut broken, came);
        }
        assert!(!all[0].discontinuity && all[3].discontinuity, "the first that comes after it starts the new run of times");
        assert!(!all[4].discontinuity && !broken, "and the ones after follow on from that; so does one after another that never came");
    }

    #[test]
    fn a_stream_of_long_segments_isnt_behind_for_starting_with_a_few_of_them() {
        for segment in [1.0f32, 2.0, 4.17, 6.0] {
            // What it starts with, or starts again with, and the next one, before any of it's been read.
            let first = f64::from(segment) * (KEPT.max(START_BACK) + 1) as f64;
            assert!(first < behind(segment), "{segment} s: {first} against {}", behind(segment));
            assert!(segment * KEPT as f32 <= waits(segment), "{segment} s");
        }
        assert_eq!((behind(2.0), waits(2.0)), (BEHIND, WAITS), "Twitch's usual ones");
    }

    #[test]
    fn a_stream_thats_fallen_behind_says_whether_its_the_network() {
        assert_eq!(why_behind(11.0, 2.0), "its video came late: none for 11 s");
        assert!(why_behind(2.6, 2.0).contains("2.6 s apart") && why_behind(2.6, 2.0).contains("decoding"));
        assert!(why_behind(9.0, 4.0).contains("decoding"), "long segments come farther apart");
    }

    #[test]
    fn a_stream_is_lost_when_nearly_all_its_frames_come_too_late_and_not_for_having_none() {
        assert_eq!(kept(60.0, 0.0, 60.0, 60.0), Kept::Up);
        assert_eq!(kept(0.6, 46.0, 60.0, 60.0), Kept::Lost, "one in each segment");
        assert_eq!(kept(0.0, 0.0, 60.0, 60.0), Kept::Up, "nothing's come at all: there's nothing to go back to");
        assert_eq!(kept(30.0, 0.0, 60.0, 60.0), Kept::Up, "30 a second in a stream that says 60");
        assert_eq!(kept(30.0, 30.0, 30.0, 60.0), Kept::Up, "only 30 asked for");
        assert_eq!(kept(35.0, 25.0, 60.0, 60.0), Kept::Behind);
        assert_eq!(kept(50.0, 10.0, 60.0, 60.0), Kept::Up, "a few");
    }
}
