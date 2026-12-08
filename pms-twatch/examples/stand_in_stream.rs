//! A stand-in for a Twitch stream, on this PC, for PGO training (`cargo xtask pgo`): Twatch TV's player plays a minute of test
//! pattern and tone, over and over, as a live stream does, from http://127.0.0.1. Nothing goes online, and nothing's from anywhere
//! else: it's made here, by Windows' own H.264 and AAC encoders (Media Foundation's), and packed here into MPEG-TS segments, as
//! Twitch sends them.
//!
//!   stand_in_stream <folder>    makes the segments in the folder if they aren't there, then serves them, and says on its first
//!                               line where the master playlist is; till stdin closes
//!
//! The player takes plain HTTP only in a build made to try it against a stand-in (`plain-http`) or an instrumented one, and then
//! only from this PC (net.rs).
//!
//! The stream's one rendition, Twitch's 160p30 (what Twatch TV plays unless it's told better): 284 by 160, 30 frames a second, a
//! keyframe every two seconds and a segment each. Its playlist is a live one, its newest segments a few at a time, one more every
//! two seconds; after the minute the segments come round again, their times and counters moved on, so that it never ends and
//! never jumps back.

use std::io::{BufRead, BufReader, Read, Write};
use std::mem::ManuallyDrop;
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::sync::Arc;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoTaskMemFree};
use windows::Win32::System::Variant::{VARIANT, VARIANT_0, VARIANT_0_0, VARIANT_0_0_0, VT_UI4};
use windows_core::{GUID, Interface};

const W: u32 = 284;
const H: u32 = 160;
const FPS: u64 = 30;
const SECONDS: u64 = 60;
/// A keyframe every two seconds, which is where segments start.
const GOP: u64 = 2 * FPS;
const RATE: u32 = 48_000;
/// The 90 kHz clock MPEG-TS times things by; the stream's start, ten seconds in, as an encoder's would be.
const CLOCK: u64 = 90_000;
const START: u64 = 10 * CLOCK;
const VIDEO_PID: u16 = 0x100;
const AUDIO_PID: u16 = 0x101;
const PMT_PID: u16 = 0x1000;
/// How many segments a newly started stream has to fetch at once, and how many its playlist names.
const LEAD: u64 = 3;
const LISTED: u64 = 5;
const RENDITION: &str = "160p30";

fn main() {
    let Some(folder) = std::env::args_os().nth(1) else {
        eprintln!("stand_in_stream <folder>");
        std::process::exit(2);
    };
    let folder = Path::new(&folder);
    if let Err(e) = run(folder) {
        eprintln!("stand_in_stream: {e}");
        std::process::exit(1);
    }
}

fn run(folder: &Path) -> Result<(), String> {
    let index = folder.join("index.txt");
    if !index.is_file() {
        make(folder).map_err(|e| format!("making the stream: {e}"))?;
    }
    let stream = Arc::new(Stream::load(folder)?);
    let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    let base = format!("http://127.0.0.1:{port}");
    let served = Arc::new(Served { stream, base: base.clone(), began: Instant::now(), wall: SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64) });
    std::thread::spawn(move || {
        for conn in listener.incoming().flatten() {
            let served = served.clone();
            std::thread::spawn(move || {
                let _ = answer(conn, &served);
            });
        }
    });
    println!("{base}/master.m3u8");
    let _ = std::io::stdout().flush();
    // Till whoever started it lets go.
    let _ = std::io::stdin().read_to_end(&mut Vec::new());
    Ok(())
}

// --- Making it --------------------------------------------------------------------------------------------------------------

/// A frame as the encoder handed it over: when it's shown (90 kHz), whether it's a keyframe, and its bytes.
struct Frame {
    pts: u64,
    key: bool,
    data: Vec<u8>,
}

/// The minute encoded and packed, a segment a file, and `index.txt`: each segment's file and length (90 kHz).
fn make(folder: &Path) -> Result<(), String> {
    let w = |e: windows_core::Error| e.to_string();
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok().map_err(w)?;
        MFStartup(MF_VERSION, MFSTARTUP_FULL).map_err(w)?;
    }
    let video = unsafe { video().map_err(|e| format!("the pictures: {e}"))? };
    let audio = unsafe { audio().map_err(|e| format!("the sound: {e}"))? };
    let _ = unsafe { MFShutdown() };
    std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    let keys: Vec<usize> = video.iter().enumerate().filter(|(_, f)| f.key).map(|(i, _)| i).collect();
    if keys.first() != Some(&0) {
        return Err("the encoder's first frame isn't a keyframe".into());
    }
    let end = START + SECONDS * CLOCK;
    let mut counters = Counters::default();
    let mut index = String::new();
    for (n, &from) in keys.iter().enumerate() {
        let to = keys.get(n + 1).copied().unwrap_or(video.len());
        let (begins, ends) = (video[from].pts, video.get(to).map_or(end, |f| f.pts));
        let mut ts = Vec::new();
        counters.tables(&mut ts);
        let mut sounds = audio.iter().filter(|a| a.pts >= begins && a.pts < ends && a.pts < end).peekable();
        for frame in &video[from..to] {
            while let Some(a) = sounds.next_if(|a| a.pts <= frame.pts) {
                counters.pes(&mut ts, AUDIO_PID, 0xC0, a.pts, &a.data, None, false);
            }
            let mut data = vec![0, 0, 0, 1, 0x09, 0xF0];
            data.extend(&frame.data);
            counters.pes(&mut ts, VIDEO_PID, 0xE0, frame.pts, &data, Some(frame.pts.saturating_sub(CLOCK / 10)), frame.key);
        }
        for a in sounds {
            counters.pes(&mut ts, AUDIO_PID, 0xC0, a.pts, &a.data, None, false);
        }
        let name = format!("{n}.ts");
        std::fs::write(folder.join(&name), &ts).map_err(|e| e.to_string())?;
        index.push_str(&format!("{name} {}\n", ends - begins));
    }
    // Last, so that a minute made only in part is made again.
    std::fs::write(folder.join("index.txt"), index).map_err(|e| e.to_string())
}

/// The first encoder there is from `from` to `to`, one that works as it's called (not a graphics card's, which works by events).
unsafe fn encoder(category: GUID, major: GUID, from: GUID, to: GUID) -> windows_core::Result<IMFTransform> {
    let input = MFT_REGISTER_TYPE_INFO { guidMajorType: major, guidSubtype: from };
    let output = MFT_REGISTER_TYPE_INFO { guidMajorType: major, guidSubtype: to };
    let mut list: *mut Option<IMFActivate> = std::ptr::null_mut();
    let mut count = 0u32;
    unsafe {
        MFTEnumEx(category, MFT_ENUM_FLAG_SYNCMFT | MFT_ENUM_FLAG_LOCALMFT | MFT_ENUM_FLAG_SORTANDFILTER, Some(&input), Some(&output), &mut list, &mut count)?;
        if list.is_null() {
            return Err(windows_core::Error::new(windows::Win32::Foundation::E_FAIL, "no encoder"));
        }
        let activates = std::slice::from_raw_parts_mut(list, count as usize);
        let made = activates.iter().flatten().next().map(|a| a.ActivateObject::<IMFTransform>());
        for a in activates.iter_mut() {
            drop(a.take());
        }
        CoTaskMemFree(Some(list as _));
        made.unwrap_or_else(|| Err(windows_core::Error::new(windows::Win32::Foundation::E_FAIL, "no encoder")))
    }
}

fn ui4(v: u32) -> VARIANT {
    VARIANT { Anonymous: VARIANT_0 { Anonymous: ManuallyDrop::new(VARIANT_0_0 { vt: VT_UI4, wReserved1: 0, wReserved2: 0, wReserved3: 0, Anonymous: VARIANT_0_0_0 { ulVal: v } }) } }
}

/// The minute's pictures, encoded: bars that drift, and a box that goes round.
unsafe fn video() -> windows_core::Result<Vec<Frame>> {
    unsafe {
        let mft = encoder(MFT_CATEGORY_VIDEO_ENCODER, MFMediaType_Video, MFVideoFormat_NV12, MFVideoFormat_H264)?;
        let kind = |subtype: &GUID| -> windows_core::Result<IMFMediaType> {
            let t = MFCreateMediaType()?;
            t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
            t.SetGUID(&MF_MT_SUBTYPE, subtype)?;
            t.SetUINT64(&MF_MT_FRAME_SIZE, (u64::from(W) << 32) | u64::from(H))?;
            t.SetUINT64(&MF_MT_FRAME_RATE, (FPS << 32) | 1)?;
            t.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, (1 << 32) | 1)?;
            t.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
            Ok(t)
        };
        // How often a keyframe comes is asked before the types are set, which is when this encoder takes it.
        if let Ok(codec) = mft.cast::<ICodecAPI>() {
            let _ = codec.SetValue(&CODECAPI_AVEncMPVGOPSize, &ui4(GOP as u32));
            let _ = codec.SetValue(&CODECAPI_AVEncMPVDefaultBPictureCount, &ui4(0));
        }
        let out = kind(&MFVideoFormat_H264)?;
        out.SetUINT32(&MF_MT_AVG_BITRATE, 220_000)?;
        out.SetUINT32(&MF_MT_MPEG2_PROFILE, eAVEncH264VProfile_Main.0 as u32)?;
        out.SetUINT32(&MF_MT_MAX_KEYFRAME_SPACING, GOP as u32)?;
        mft.SetOutputType(0, &out, 0)?;
        mft.SetInputType(0, &kind(&MFVideoFormat_NV12)?, 0)?;
        // What it says before the first picture, if it doesn't say it with each keyframe.
        let header = mft.GetOutputCurrentType(0).ok().and_then(|t| {
            let size = t.GetBlobSize(&MF_MT_MPEG_SEQUENCE_HEADER).ok()?;
            let mut blob = vec![0u8; size as usize];
            t.GetBlob(&MF_MT_MPEG_SEQUENCE_HEADER, &mut blob, None).ok()?;
            Some(blob)
        });
        mft.ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0)?;
        mft.ProcessMessage(MFT_MESSAGE_NOTIFY_START_OF_STREAM, 0)?;
        let mut frames = Vec::new();
        let mut took = |time: i64, key: bool, mut data: Vec<u8>| {
            if key && !has_sps(&data)
                && let Some(header) = &header
            {
                data.splice(0..0, header.iter().copied());
            }
            frames.push(Frame { pts: START + ticks(time), key, data });
        };
        let tick = 10_000_000 / FPS as i64;
        for i in 0..SECONDS * FPS {
            mft.ProcessInput(0, &sample(&picture(i), i as i64 * tick, tick)?, 0)?;
            drain(&mft, &mut took)?;
        }
        mft.ProcessMessage(MFT_MESSAGE_COMMAND_DRAIN, 0)?;
        drain(&mft, &mut took)?;
        Ok(frames)
    }
}

/// A time in 100 ns units on the 90 kHz clock, to the nearest tick.
fn ticks(time: i64) -> u64 {
    (time.max(0) as u64 * 9 + 500) / 1000
}

/// Whether an H.264 frame has its sequence parameters in it (a NAL unit of type 7).
fn has_sps(data: &[u8]) -> bool {
    data.windows(4).any(|w| w[..3] == [0, 0, 1] && w[3] & 0x1F == 7)
}

/// Picture `i` as NV12: its brightness, then its color at half the size each way, two bytes a pair of pixels.
fn picture(i: u64) -> Vec<u8> {
    let (w, h) = (W as usize, H as usize);
    let mut p = vec![0u8; w * h * 3 / 2];
    let (bx, by) = ((i as f64 / 20.0).cos() * 90.0 + 142.0, (i as f64 / 20.0).sin() * 50.0 + 80.0);
    for y in 0..h {
        for x in 0..w {
            let bar = ((x + i as usize * 2) / 24 % 2) as u8;
            let inside = (x as f64 - bx).abs() < 14.0 && (y as f64 - by).abs() < 14.0;
            p[y * w + x] = if inside { 235 } else { 60 + bar * 60 + (y * 40 / h) as u8 };
        }
    }
    for y in 0..h / 2 {
        for x in 0..w / 2 {
            let at = w * h + y * w + x * 2;
            p[at] = 128u8.wrapping_add(((x as u64 + i) % 64) as u8).wrapping_sub(32);
            p[at + 1] = 128u8.wrapping_add((y * 64 / (h / 2)) as u8).wrapping_sub(32);
        }
    }
    p
}

/// A sample of `bytes`, at `time` for `duration` (100 ns each).
unsafe fn sample(bytes: &[u8], time: i64, duration: i64) -> windows_core::Result<IMFSample> {
    unsafe {
        let buffer = MFCreateMemoryBuffer(bytes.len() as u32)?;
        let mut at = std::ptr::null_mut();
        buffer.Lock(&mut at, None, None)?;
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), at, bytes.len());
        buffer.Unlock()?;
        buffer.SetCurrentLength(bytes.len() as u32)?;
        let sample = MFCreateSample()?;
        sample.AddBuffer(&buffer)?;
        sample.SetSampleTime(time)?;
        sample.SetSampleDuration(duration)?;
        Ok(sample)
    }
}

/// Everything the encoder has to hand over now, to `took`: its time (100 ns), whether it's a keyframe, and its bytes.
unsafe fn drain(mft: &IMFTransform, took: &mut dyn FnMut(i64, bool, Vec<u8>)) -> windows_core::Result<()> {
    unsafe {
        loop {
            let info = mft.GetOutputStreamInfo(0)?;
            let provides = info.dwFlags & (MFT_OUTPUT_STREAM_PROVIDES_SAMPLES.0 | MFT_OUTPUT_STREAM_CAN_PROVIDE_SAMPLES.0) as u32 != 0;
            let mut out = MFT_OUTPUT_DATA_BUFFER { dwStreamID: 0, pSample: ManuallyDrop::new(None), dwStatus: 0, pEvents: ManuallyDrop::new(None) };
            if !provides {
                let s = MFCreateSample()?;
                s.AddBuffer(&MFCreateMemoryBuffer(info.cbSize.max(1 << 16))?)?;
                out.pSample = ManuallyDrop::new(Some(s));
            }
            let mut status = 0;
            let done = mft.ProcessOutput(0, std::slice::from_mut(&mut out), &mut status);
            let sample = ManuallyDrop::into_inner(out.pSample);
            drop(ManuallyDrop::into_inner(out.pEvents));
            match done {
                Err(e) if e.code() == MF_E_TRANSFORM_NEED_MORE_INPUT => return Ok(()),
                Err(e) if e.code() == MF_E_TRANSFORM_STREAM_CHANGE => {
                    mft.SetOutputType(0, &mft.GetOutputAvailableType(0, 0)?, 0)?;
                    continue;
                }
                Err(e) => return Err(e),
                Ok(()) => {}
            }
            let Some(sample) = sample else { continue };
            let time = sample.GetSampleTime()?;
            let key = sample.GetUINT32(&MFSampleExtension_CleanPoint).unwrap_or(0) != 0;
            let buffer = sample.ConvertToContiguousBuffer()?;
            let (mut at, mut len) = (std::ptr::null_mut(), 0u32);
            buffer.Lock(&mut at, None, Some(&mut len))?;
            let data = std::slice::from_raw_parts(at, len as usize).to_vec();
            buffer.Unlock()?;
            if !data.is_empty() {
                took(time, key, data);
            }
        }
    }
}

/// The minute's sound, encoded: a quiet tone, as AAC in ADTS frames.
unsafe fn audio() -> windows_core::Result<Vec<Frame>> {
    unsafe {
        let mft = encoder(MFT_CATEGORY_AUDIO_ENCODER, MFMediaType_Audio, MFAudioFormat_PCM, MFAudioFormat_AAC)?;
        let kind = |subtype: &GUID| -> windows_core::Result<IMFMediaType> {
            let t = MFCreateMediaType()?;
            t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
            t.SetGUID(&MF_MT_SUBTYPE, subtype)?;
            t.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)?;
            t.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, RATE)?;
            t.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, 2)?;
            Ok(t)
        };
        let input = kind(&MFAudioFormat_PCM)?;
        input.SetUINT32(&MF_MT_AUDIO_BLOCK_ALIGNMENT, 4)?;
        input.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, RATE * 4)?;
        let output = kind(&MFAudioFormat_AAC)?;
        output.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, 12_000)?;
        output.SetUINT32(&MF_MT_AAC_PAYLOAD_TYPE, 0)?;
        if mft.SetInputType(0, &input, 0).is_ok() {
            mft.SetOutputType(0, &output, 0)?;
        } else {
            mft.SetOutputType(0, &output, 0)?;
            mft.SetInputType(0, &input, 0)?;
        }
        mft.ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0)?;
        mft.ProcessMessage(MFT_MESSAGE_NOTIFY_START_OF_STREAM, 0)?;
        let mut frames = Vec::new();
        let mut took = |time: i64, _: bool, data: Vec<u8>| frames.push(Frame { pts: START + ticks(time), key: true, data: adts(&data) });
        // A tenth of a second at a time.
        let chunk = RATE as usize / 10;
        for c in 0..SECONDS as usize * 10 {
            let mut pcm = Vec::with_capacity(chunk * 4);
            for s in c * chunk..(c + 1) * chunk {
                let v = ((s as f64 * 440.0 * std::f64::consts::TAU / f64::from(RATE)).sin() * 1500.0) as i16;
                pcm.extend(v.to_le_bytes());
                pcm.extend(v.to_le_bytes());
            }
            mft.ProcessInput(0, &sample(&pcm, c as i64 * 1_000_000, 1_000_000)?, 0)?;
            drain(&mft, &mut took)?;
        }
        mft.ProcessMessage(MFT_MESSAGE_COMMAND_DRAIN, 0)?;
        drain(&mft, &mut took)?;
        Ok(frames)
    }
}

/// A raw AAC-LC frame with its ADTS header: 48 kHz, two channels.
fn adts(raw: &[u8]) -> Vec<u8> {
    let len = raw.len() + 7;
    let mut f = vec![0xFF, 0xF1, (1 << 6) | (3 << 2), (2 << 6) | ((len >> 11) & 3) as u8, (len >> 3) as u8, (((len & 7) << 5) as u8) | 0x1F, 0xFC];
    f.extend(raw);
    f
}

/// Each PID's continuity counter, as the packets go.
#[derive(Default)]
struct Counters {
    pat: u8,
    pmt: u8,
    video: u8,
    audio: u8,
}

impl Counters {
    fn of(&mut self, pid: u16) -> &mut u8 {
        match pid {
            0 => &mut self.pat,
            PMT_PID => &mut self.pmt,
            VIDEO_PID => &mut self.video,
            _ => &mut self.audio,
        }
    }

    /// The programme's tables, a packet each: which programme there is (PAT), and what's in it (PMT).
    fn tables(&mut self, out: &mut Vec<u8>) {
        let pat = section(&[0x00, 0xB0, 0, 0x00, 0x01, 0xC1, 0x00, 0x00, 0x00, 0x01, 0xE0 | (PMT_PID >> 8) as u8, PMT_PID as u8]);
        let pmt = section(&[
            0x02, 0xB0, 0, 0x00, 0x01, 0xC1, 0x00, 0x00, 0xE0 | (VIDEO_PID >> 8) as u8, VIDEO_PID as u8, 0xF0, 0x00, 0x1B, 0xE0 | (VIDEO_PID >> 8) as u8, VIDEO_PID as u8, 0xF0, 0x00, 0x0F,
            0xE0 | (AUDIO_PID >> 8) as u8, AUDIO_PID as u8, 0xF0, 0x00,
        ]);
        for (pid, table) in [(0, pat), (PMT_PID, pmt)] {
            let mut p = [0xFFu8; 188];
            let cc = self.of(pid);
            p[..4].copy_from_slice(&[0x47, 0x40 | (pid >> 8) as u8, pid as u8, 0x10 | *cc]);
            *cc = (*cc + 1) & 0x0F;
            p[4] = 0;
            p[5..5 + table.len()].copy_from_slice(&table);
            out.extend(p);
        }
    }

    /// `data` as a PES packet of `stream` (0xE0 video, 0xC0 sound) shown at `pts`, in as many packets of `pid` as it takes: the
    /// first with the clock (`pcr`) and whether a picture can be started from here (`key`) if it's said.
    #[allow(clippy::too_many_arguments)]
    fn pes(&mut self, out: &mut Vec<u8>, pid: u16, stream: u8, pts: u64, data: &[u8], pcr: Option<u64>, key: bool) {
        let mut pes = vec![0, 0, 1, stream];
        let length = 8 + data.len();
        pes.extend((if stream == 0xC0 && length <= 0xFFFF { length as u16 } else { 0 }).to_be_bytes());
        pes.extend([0x80, 0x80, 5]);
        pes.extend(timestamp(0x2, pts));
        pes.extend(data);
        let mut rest = &pes[..];
        let mut first = true;
        while !rest.is_empty() {
            let mut field = Vec::new();
            if first && (pcr.is_some() || key) {
                field.push(if key { 0x40 } else { 0 } | if pcr.is_some() { 0x10 } else { 0 });
                if let Some(base) = pcr {
                    field.extend([(base >> 25) as u8, (base >> 17) as u8, (base >> 9) as u8, (base >> 1) as u8, (((base & 1) << 7) as u8) | 0x7E, 0x00]);
                }
            }
            // The adaptation field, with its length's byte, if there's one; stuffed to fill the packet when there's less left.
            let mut room = 184 - if field.is_empty() { 0 } else { 1 + field.len() };
            if rest.len() < room {
                let stuffing = room - rest.len();
                if field.is_empty() {
                    if stuffing > 1 {
                        field.push(0);
                        field.extend(std::iter::repeat_n(0xFF, stuffing - 2));
                    }
                    room = rest.len();
                    let mut p = vec![0x47, if first { 0x40 } else { 0 } | (pid >> 8) as u8, pid as u8];
                    let cc = self.of(pid);
                    p.push(0x30 | *cc);
                    *cc = (*cc + 1) & 0x0F;
                    p.push(field.len() as u8);
                    p.extend(&field);
                    p.extend(&rest[..room]);
                    debug_assert_eq!(p.len(), 188);
                    out.extend(p);
                    rest = &rest[room..];
                    first = false;
                    continue;
                }
                field.extend(std::iter::repeat_n(0xFF, stuffing));
                room = rest.len();
            }
            let mut p = vec![0x47, if first { 0x40 } else { 0 } | (pid >> 8) as u8, pid as u8];
            let cc = self.of(pid);
            p.push(if field.is_empty() { 0x10 } else { 0x30 } | *cc);
            *cc = (*cc + 1) & 0x0F;
            if !field.is_empty() {
                p.push(field.len() as u8);
                p.extend(&field);
            }
            p.extend(&rest[..room]);
            debug_assert_eq!(p.len(), 188);
            out.extend(p);
            rest = &rest[room..];
            first = false;
        }
    }
}

/// A table's section with its length and checksum, after its pointer.
fn section(head: &[u8]) -> Vec<u8> {
    let mut s = head.to_vec();
    let length = s.len() - 3 + 4;
    s[1] |= ((length >> 8) & 0x0F) as u8;
    s[2] = length as u8;
    let crc = crc32(&s);
    s.extend(crc.to_be_bytes());
    s
}

/// MPEG-2's CRC-32.
fn crc32(b: &[u8]) -> u32 {
    let mut c = 0xFFFF_FFFFu32;
    for &x in b {
        c ^= u32::from(x) << 24;
        for _ in 0..8 {
            c = if c & 0x8000_0000 != 0 { (c << 1) ^ 0x04C1_1DB7 } else { c << 1 };
        }
    }
    c
}

/// A PES timestamp, 33 bits in five bytes with their marker bits, after `prefix`.
fn timestamp(prefix: u8, t: u64) -> [u8; 5] {
    [(prefix << 4) | ((((t >> 30) & 7) as u8) << 1) | 1, (t >> 22) as u8, ((((t >> 15) & 0x7F) as u8) << 1) | 1, (t >> 7) as u8, (((t & 0x7F) as u8) << 1) | 1]
}

/// The timestamp in five bytes at `b`.
fn read_timestamp(b: &[u8]) -> u64 {
    (u64::from(b[0] >> 1) & 7) << 30 | u64::from(b[1]) << 22 | u64::from(b[2] >> 1) << 15 | u64::from(b[3]) << 7 | u64::from(b[4] >> 1)
}

// --- Serving it -------------------------------------------------------------------------------------------------------------

/// The segments as made, and what it takes to serve them round again: each one's length, where it starts in the minute, and
/// how many packets of each PID the minute has.
struct Stream {
    segments: Vec<(Vec<u8>, u64)>,
    starts: Vec<u64>,
    minute: u64,
    packets: [u64; 4],
}

impl Stream {
    fn load(folder: &Path) -> Result<Stream, String> {
        let index = std::fs::read_to_string(folder.join("index.txt")).map_err(|e| e.to_string())?;
        let mut segments = Vec::new();
        for line in index.lines() {
            let (name, length) = line.split_once(' ').ok_or("index.txt")?;
            let bytes = std::fs::read(folder.join(name)).map_err(|e| format!("{name}: {e}"))?;
            segments.push((bytes, length.parse().map_err(|_| "index.txt")?));
        }
        if segments.is_empty() {
            return Err("no segments".into());
        }
        let mut starts = Vec::new();
        let mut at = 0;
        for (_, length) in &segments {
            starts.push(at);
            at += length;
        }
        let mut packets = [0u64; 4];
        for (bytes, _) in &segments {
            for p in bytes.as_chunks::<188>().0 {
                packets[slot(pid(p))] += 1;
            }
        }
        Ok(Stream { segments, starts, minute: at, packets })
    }

    /// Segment `n` of the stream: its file's, `n / count` times round, its times and counters moved on that far.
    fn segment(&self, n: u64) -> Vec<u8> {
        let count = self.segments.len() as u64;
        let round = n / count;
        let mut bytes = self.segments[(n % count) as usize].0.clone();
        let later = round * self.minute;
        for p in bytes.as_chunks_mut::<188>().0 {
            let moved = ((round * self.packets[slot(pid(p))]) % 16) as u8;
            p[3] = (p[3] & 0xF0) | ((p[3] + moved) & 0x0F);
            let mut payload = 4;
            if p[3] & 0x20 != 0 {
                let field = usize::from(p[4]);
                if field >= 7 && p[5] & 0x10 != 0 {
                    let base = (u64::from(p[6]) << 25 | u64::from(p[7]) << 17 | u64::from(p[8]) << 9 | u64::from(p[9]) << 1 | u64::from(p[10] >> 7)) + later;
                    let low = p[10] & 0x7F;
                    p[6..11].copy_from_slice(&[(base >> 25) as u8, (base >> 17) as u8, (base >> 9) as u8, (base >> 1) as u8, (((base & 1) << 7) as u8) | low]);
                }
                payload = 5 + field;
            }
            if p[1] & 0x40 != 0 && payload + 14 <= 188 && p[payload..payload + 3] == [0, 0, 1] && matches!(p[payload + 3], 0xE0 | 0xC0) {
                let at = payload + 9;
                let t = read_timestamp(&p[at..at + 5]) + later;
                let prefix = p[at] >> 4;
                p[at..at + 5].copy_from_slice(&timestamp(prefix, t));
            }
        }
        bytes
    }
}

fn pid(p: &[u8]) -> u16 {
    u16::from(p[1] & 0x1F) << 8 | u16::from(p[2])
}

fn slot(pid: u16) -> usize {
    match pid {
        0 => 0,
        PMT_PID => 1,
        VIDEO_PID => 2,
        _ => 3,
    }
}

/// The stream as it's served: where from, since when (by the clock, and the wall's, in ms since 1970).
struct Served {
    stream: Arc<Stream>,
    base: String,
    began: Instant,
    wall: u64,
}

impl Served {
    /// The newest segment there is now: `LEAD` at the start, one more each time one's length has gone by.
    fn newest(&self) -> u64 {
        let count = self.stream.segments.len() as u64;
        let elapsed = self.began.elapsed().as_millis() as u64 * CLOCK / 1000;
        let (rounds, within) = (elapsed / self.stream.minute, elapsed % self.stream.minute);
        let done = self.stream.starts.iter().zip(&self.stream.segments).filter(|(s, (_, l))| *s + l <= within).count() as u64;
        rounds * count + done + LEAD - 1
    }

    /// Where segment `n` starts, in 90 kHz ticks from the stream's start.
    fn start(&self, n: u64) -> u64 {
        let count = self.stream.segments.len() as u64;
        n / count * self.stream.minute + self.stream.starts[(n % count) as usize]
    }

    fn playlist(&self) -> String {
        let count = self.stream.segments.len() as u64;
        let newest = self.newest();
        let first = newest.saturating_sub(LISTED - 1);
        let mut text = format!("#EXTM3U\n#EXT-X-VERSION:3\n#EXT-X-TARGETDURATION:{}\n#EXT-X-MEDIA-SEQUENCE:{first}\n", self.stream.segments.iter().map(|(_, l)| ((l + CLOCK / 2) / CLOCK).max(1)).max().unwrap_or(2));
        // The wall clock's, as if it had begun `LEAD` segments before it did.
        let lead = self.start(LEAD) * 1000 / CLOCK;
        for n in first..=newest {
            let length = self.stream.segments[(n % count) as usize].1;
            let ms = (self.wall + self.start(n) * 1000 / CLOCK).saturating_sub(lead);
            text.push_str(&format!("#EXT-X-PROGRAM-DATE-TIME:{}\n#EXTINF:{:.3},live\n{}/{RENDITION}/{n}.ts\n", iso(ms), length as f64 / CLOCK as f64, self.base));
        }
        text
    }

    fn answer(&self, path: &str) -> (&'static str, &'static str, Vec<u8>) {
        let playlist = "application/vnd.apple.mpegurl";
        if path == "/master.m3u8" {
            let master = format!(
                "#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=300000,RESOLUTION={W}x{H},CODECS=\"avc1.4D400C,mp4a.40.2\",FRAME-RATE=30.000,IVS-NAME=\"{RENDITION}\"\n{}/{RENDITION}.m3u8\n",
                self.base
            );
            return ("200 OK", playlist, master.into_bytes());
        }
        if path == format!("/{RENDITION}.m3u8") {
            return ("200 OK", playlist, self.playlist().into_bytes());
        }
        if let Some(n) = path.strip_prefix(&format!("/{RENDITION}/")).and_then(|s| s.strip_suffix(".ts")).and_then(|s| s.parse::<u64>().ok())
            && n <= self.newest()
        {
            return ("200 OK", "video/mp2t", self.stream.segment(n));
        }
        ("404 Not Found", "text/plain", b"not here".to_vec())
    }
}

/// A time (ms since 1970) as a playlist says it: 2026-11-26T09:05:04.231Z.
fn iso(ms: u64) -> String {
    let (secs, ms) = (ms / 1000, ms % 1000);
    let days = (secs / 86_400) as i64;
    let rest = secs % 86_400;
    // Howard Hinnant's civil_from_days.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{ms:03}Z", rest / 3600, rest / 60 % 60, rest % 60)
}

/// Answers one connection's requests, one after another, as long as it's kept open.
fn answer(conn: TcpStream, served: &Served) -> std::io::Result<()> {
    let mut reader = BufReader::new(conn.try_clone()?);
    let mut conn = conn;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line)? == 0 {
            return Ok(());
        }
        let path = line.split_whitespace().nth(1).unwrap_or("/").split('?').next().unwrap_or("/").to_string();
        let head = line.starts_with("HEAD ");
        loop {
            let mut header = String::new();
            if reader.read_line(&mut header)? == 0 {
                return Ok(());
            }
            if header.trim().is_empty() {
                break;
            }
        }
        let (status, kind, body) = served.answer(&path);
        write!(conn, "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nCache-Control: no-cache\r\n\r\n", body.len())?;
        if !head {
            conn.write_all(&body)?;
        }
        conn.flush()?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timestamps_and_times_read_back() {
        let t = START + 123_456_789;
        assert_eq!(read_timestamp(&timestamp(2, t)), t);
        assert_eq!(iso(1_764_147_904_231), "2025-11-26T09:05:04.231Z");
    }

    #[test]
    fn pes_packets_are_whole_and_counted() {
        let mut c = Counters::default();
        let mut out = Vec::new();
        c.tables(&mut out);
        for len in [1usize, 150, 170, 176, 177, 182, 183, 184, 400] {
            c.pes(&mut out, VIDEO_PID, 0xE0, START, &vec![7u8; len], Some(START - 9000), true);
            c.pes(&mut out, AUDIO_PID, 0xC0, START, &vec![9u8; len], None, false);
        }
        assert_eq!(out.len() % 188, 0);
        assert!(out.chunks_exact(188).all(|p| p[0] == 0x47));
        // The checksum of a whole section, its own included, comes to nothing (MPEG-2's way of checking it).
        assert_eq!(crc32(&out[5..5 + 16]), 0);
    }
}
