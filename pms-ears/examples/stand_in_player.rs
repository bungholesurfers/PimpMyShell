//! A stand-in for a music player, for PGO training's channel 1 (`cargo xtask pgo-train`): it tells Windows a song's on, as players do,
//! and plays its drums quietly, though not so quietly that pms-ears takes them for silence (hear.rs's SILENCE).
//!
//!   stand_in_player <seconds>    plays its songs, a minute each, one after another, then ends

use std::f64::consts::TAU;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use windows::Foundation::TimeSpan;
use windows::Media::{MediaPlaybackStatus, MediaPlaybackType, SystemMediaTransportControls, SystemMediaTransportControlsTimelineProperties};
use windows::Win32::Media::Audio::{AUDCLNT_SHAREMODE_SHARED, IAudioClient, IAudioRenderClient, IMMDeviceEnumerator, MMDeviceEnumerator, eConsole, eRender};
use windows::Win32::System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx};
use windows::Win32::System::WinRT::{ISystemMediaTransportControlsInterop, RO_INIT_MULTITHREADED, RoInitialize};
use windows::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, DispatchMessageW, MSG, PM_REMOVE, PeekMessageW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_POPUP};
use windows::core::{HSTRING, Result, factory, w};

/// What's on: a title, who by, the record, and its beats a minute.
const SONGS: [(&str, &str, &str, f64); 3] = [
    ("Yellow Submarine Sandwich", "The Alkalines", "Songs in the Key of pH", 124.0),
    ("Low Orbit, High Fructose", "Corn Syrup Riot", "Low Orbit, High Fructose", 96.0),
    ("Sorry About Your Carpet", "DJ Spill", "", 138.0),
];
const LONG: f64 = 60.0;
/// How loud: its kicks come to about -40 dB, and pms-ears hears nothing under -66.
const LEVEL: f64 = 0.016;

static SONG: AtomicUsize = AtomicUsize::new(0);
static OVER: AtomicBool = AtomicBool::new(false);

fn main() -> Result<()> {
    let seconds: f64 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(30.0);
    unsafe { RoInitialize(RO_INIT_MULTITHREADED) }?;
    // Never shown: it's only for Windows to know whose controls these are.
    let window = unsafe { CreateWindowExW(WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW, w!("Static"), w!("Stand-in player"), WS_POPUP, 0, 0, 1, 1, None, None, None, None) }?;
    let controls: SystemMediaTransportControls = unsafe { factory::<SystemMediaTransportControls, ISystemMediaTransportControlsInterop>()?.GetForWindow(window) }?;
    controls.SetIsEnabled(true)?;
    controls.SetIsPlayEnabled(true)?;
    controls.SetIsPauseEnabled(true)?;
    let sound = std::thread::spawn(|| {
        if let Err(e) = sound() {
            eprintln!("stand_in_player: no sound: {e}");
        }
    });
    let began = Instant::now();
    let mut on = None;
    while began.elapsed().as_secs_f64() < seconds {
        let mut m = MSG::default();
        while unsafe { PeekMessageW(&mut m, None, 0, 0, PM_REMOVE) }.as_bool() {
            unsafe { DispatchMessageW(&m) };
        }
        let song = (began.elapsed().as_secs_f64() / LONG) as usize % SONGS.len();
        if on.replace(song) != Some(song) {
            SONG.store(song, Ordering::Relaxed);
            say(&controls, song)?;
        }
        std::thread::sleep(Duration::from_millis(30));
    }
    OVER.store(true, Ordering::Relaxed);
    let _ = sound.join();
    controls.SetPlaybackStatus(MediaPlaybackStatus::Closed)?;
    controls.SetIsEnabled(false)?;
    unsafe { DestroyWindow(window) }
}

/// Tells Windows that song has just begun.
fn say(controls: &SystemMediaTransportControls, song: usize) -> Result<()> {
    let (title, artist, album, _) = SONGS[song];
    let show = controls.DisplayUpdater()?;
    show.SetType(MediaPlaybackType::Music)?;
    let about = show.MusicProperties()?;
    about.SetTitle(&HSTRING::from(title))?;
    about.SetArtist(&HSTRING::from(artist))?;
    about.SetAlbumTitle(&HSTRING::from(album))?;
    show.Update()?;
    controls.SetPlaybackStatus(MediaPlaybackStatus::Playing)?;
    let time = SystemMediaTransportControlsTimelineProperties::new()?;
    let ticks = |s: f64| TimeSpan { Duration: (s * 1e7) as i64 };
    time.SetStartTime(ticks(0.0))?;
    time.SetEndTime(ticks(LONG))?;
    time.SetMinSeekTime(ticks(0.0))?;
    time.SetMaxSeekTime(ticks(LONG))?;
    time.SetPosition(ticks(0.0))?;
    controls.UpdateTimelineProperties(&time)
}

/// Plays the song that's on, a kick, a snare, a hat and a bass, till it's over.
fn sound() -> Result<()> {
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let client: IAudioClient = devices.GetDefaultAudioEndpoint(eRender, eConsole)?.Activate(CLSCTX_ALL, None)?;
        // Windows' own mix is always 32-bit floats.
        let format = client.GetMixFormat()?;
        let (channels, rate) = (usize::from((*format).nChannels), f64::from((*format).nSamplesPerSec));
        client.Initialize(AUDCLNT_SHAREMODE_SHARED, 0, 2_000_000, 0, format, None)?;
        let out: IAudioRenderClient = client.GetService()?;
        let size = client.GetBufferSize()?;
        client.Start()?;
        let (mut n, mut seed) = (0u64, 7u32);
        while !OVER.load(Ordering::Relaxed) {
            let free = size - client.GetCurrentPadding()?;
            if free > 0 {
                let data = std::slice::from_raw_parts_mut(out.GetBuffer(free)?.cast::<f32>(), free as usize * channels);
                let beat = 60.0 / SONGS[SONG.load(Ordering::Relaxed)].3;
                for frame in data.chunks_exact_mut(channels) {
                    let t = n as f64 / rate;
                    n += 1;
                    seed ^= seed << 13;
                    seed ^= seed >> 17;
                    seed ^= seed << 5;
                    let hiss = f64::from(seed) / f64::from(u32::MAX) * 2.0 - 1.0;
                    let (k, into, half) = ((t / beat) as usize, t % beat, t % (beat / 2.0));
                    let kick = (TAU * (48.0 * into + 6.0 * (1.0 - (-into * 30.0).exp()))).sin() * (-into * 12.0).exp();
                    let snare = if k % 2 == 1 { hiss * (-into * 18.0).exp() } else { 0.0 };
                    let hat = hiss * (-half * 70.0).exp();
                    let bass = (TAU * [55.0, 65.4, 73.4, 82.4][k / 2 % 4] * t).sin() * (-half * 5.0).exp();
                    frame.fill(((kick * 0.6 + snare * 0.3 + hat * 0.1 + bass * 0.25) * LEVEL) as f32);
                }
                out.ReleaseBuffer(free, 0)?;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        client.Stop()
    }
}
