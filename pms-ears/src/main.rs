//! Listens to what the PC plays, for channel 1's videos: the default output's sound as Windows mixed it (WASAPI's loopback), never a
//! microphone's. It's sandboxed, in the strictest kind (LPAC), with no network and nowhere to write: all that comes out of it is
//! the figures on the board it's handed (lib.rs). Each piece of sound is gone as soon as it's been counted.
//!
//! It's told on stdin, a line at a time: `board <the board's handle>` first, then it listens, till stdin closes. On stdout it says `hearing <samples a
//! second>` when it's listening to an output, and `deaf <why>` when it can't.
//!
//! With nothing playing, Windows has nothing to hand over, and it looks ten times a second; otherwise about sixty.

#![cfg_attr(not(test), windows_subsystem = "windows")]

use std::io::{BufRead, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use pms_ears::hear::Ear;
use pms_ears::{Board, Figures, now};
use windows::Win32::Media::Audio::{AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK, IAudioCaptureClient, IAudioClient, IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator, eConsole, eRender};
use windows::Win32::System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree};
use windows::core::Result;

/// How long it rests between two looks: with sound coming, and without any for `QUIET` seconds.
const RESTS: Duration = Duration::from_millis(14);
const DOZES: Duration = Duration::from_millis(100);
const QUIET: f64 = 2.0;
/// How often it sees whether another output's the default one now, in seconds.
const CHECKS: f64 = 2.0;
/// How long before it tries again to listen, when it couldn't.
const AGAIN: Duration = Duration::from_secs(3);

/// Whether whoever started it is done with it.
static OVER: AtomicBool = AtomicBool::new(false);

fn main() {
    // Tried by a version about to be switched to (pms's rehearsal.rs): it's here, and that's all.
    if std::env::args_os().nth(1).is_some_and(|a| a == "--rehearse") {
        std::process::exit(61);
    }
    let mut lines = std::io::stdin().lock().lines().map_while(std::result::Result::ok);
    let handle = lines.next().and_then(|l| l.strip_prefix("board ")?.trim().parse().ok());
    drop(lines);
    let board = match handle.ok_or_else(|| "it wasn't given a board".to_string()).and_then(Board::from_handle) {
        Ok(board) => board,
        Err(e) => return say(&format!("deaf {e}")),
    };
    std::thread::spawn(|| {
        for _ in std::io::stdin().lock().lines().map_while(std::result::Result::ok) {}
        OVER.store(true, Ordering::Relaxed);
    });
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let mut said = String::new();
    while !OVER.load(Ordering::Relaxed) {
        let why = match Output::open() {
            Ok(output) => {
                let hearing = format!("hearing {}", output.rate);
                if said != hearing {
                    say(&hearing);
                    said = hearing;
                }
                // Until the output's gone, or isn't the default one any more: then the one that is.
                match output.listen(&board) {
                    Ok(()) => continue,
                    Err(e) => e,
                }
            }
            Err(e) => e,
        };
        board.write(&Figures::default());
        let deaf = format!("deaf {:#x}", why.code().0);
        if said != deaf {
            say(&deaf);
            said = deaf;
        }
        let from = now();
        while now() - from < AGAIN.as_secs_f64() && !OVER.load(Ordering::Relaxed) {
            std::thread::sleep(DOZES);
        }
    }
    board.write(&Figures::default());
}

fn say(what: &str) {
    let mut out = std::io::stdout();
    let _ = writeln!(out, "{what}").and_then(|()| out.flush());
}

/// The default output, and the capture of what it plays.
struct Output {
    devices: IMMDeviceEnumerator,
    id: String,
    client: IAudioClient,
    capture: IAudioCaptureClient,
    channels: usize,
    float: bool,
    rate: u32,
}

/// A device's name, as Windows tells it from others.
fn id(device: &IMMDevice) -> Result<String> {
    unsafe {
        let id = device.GetId()?;
        let name = String::from_utf16_lossy(id.as_wide());
        CoTaskMemFree(Some(id.0.cast()));
        Ok(name)
    }
}

impl Output {
    fn open() -> Result<Output> {
        unsafe {
            let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let device = devices.GetDefaultAudioEndpoint(eRender, eConsole)?;
            let client: IAudioClient = device.Activate(CLSCTX_ALL, None)?;
            let format = client.GetMixFormat()?;
            let (channels, bits, rate) = ((*format).nChannels, (*format).wBitsPerSample, (*format).nSamplesPerSec);
            // Room for 200 ms, so that a look that comes late loses nothing.
            let made = client.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK, 2_000_000, 0, format, None);
            CoTaskMemFree(Some(format.cast()));
            made?;
            let capture = client.GetService()?;
            client.Start()?;
            Ok(Output { id: id(&device)?, devices, client, capture, channels: usize::from(channels).max(1), float: bits == 32, rate })
        }
    }

    /// Listens till the output's gone (its error), another's the default one, or whoever started this is done.
    fn listen(&self, board: &Board) -> Result<()> {
        let rate = f64::from(self.rate);
        let mut ear = Ear::new(rate);
        let mut mono = Vec::new();
        let (mut last, mut heard, mut checked) = (now(), now(), now());
        while !OVER.load(Ordering::Relaxed) {
            mono.clear();
            self.read(&mut mono)?;
            let at = now();
            if mono.is_empty() {
                // What isn't playing makes no packets: the time without any is silence.
                let gap = at - last;
                if gap > 0.05 {
                    mono.resize((gap.min(1.0) * rate) as usize, 0.0);
                }
            } else {
                heard = at;
            }
            if !mono.is_empty() {
                last = at;
                ear.hear(&mono, at);
                board.write(&ear.figures());
            }
            if at - checked > CHECKS {
                checked = at;
                if id(&unsafe { self.devices.GetDefaultAudioEndpoint(eRender, eConsole) }?)? != self.id {
                    return Ok(());
                }
            }
            std::thread::sleep(if at - heard > QUIET { DOZES } else { RESTS });
        }
        Ok(())
    }

    /// Everything that's waiting, its channels folded into one.
    fn read(&self, out: &mut Vec<f32>) -> Result<()> {
        unsafe {
            while self.capture.GetNextPacketSize()? > 0 {
                let (mut data, mut frames, mut flags) = (std::ptr::null_mut(), 0, 0);
                self.capture.GetBuffer(&mut data, &mut frames, &mut flags, None, None)?;
                let (n, each) = (frames as usize, self.channels);
                if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || data.is_null() {
                    out.resize(out.len() + n, 0.0);
                } else if self.float {
                    out.extend(std::slice::from_raw_parts(data as *const f32, n * each).chunks_exact(each).map(|f| f.iter().sum::<f32>() / each as f32));
                } else {
                    out.extend(std::slice::from_raw_parts(data as *const i16, n * each).chunks_exact(each).map(|f| f.iter().map(|v| f32::from(*v)).sum::<f32>() / (each as f32 * 32768.0)));
                }
                self.capture.ReleaseBuffer(frames)?;
            }
            Ok(())
        }
    }
}

impl Drop for Output {
    fn drop(&mut self) {
        unsafe {
            let _ = self.client.Stop();
        }
    }
}
