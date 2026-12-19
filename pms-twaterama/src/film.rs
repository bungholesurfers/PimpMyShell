//! A film of Twaterama, for seeing how it moves without taking anybody's screen: `pms-twaterama --film <out.mp4>`. Stand-ins for
//! streams (a sky, a ball going round, a name) sit on a stand-in taskbar over a stand-in desktop, and Twaterama opens on them,
//! goes along them, fills the screen with one and leaves, as somebody might, by a script of times. The compositor's frames are
//! taken off the scene's root as they're made (Windows.Graphics.Capture, from a visual, never a window, so nothing's shown on any
//! display) and handed to ffmpeg, placed on a 60-a-second grid by when each was made.

use std::io::Write;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use windows::Foundation::TypedEventHandler;
use windows::Graphics::Capture::{Direct3D11CaptureFramePool, GraphicsCaptureItem, GraphicsCaptureSession};
use windows::Graphics::DirectX::Direct3D11::IDirect3DDevice;
use windows::Graphics::DirectX::DirectXPixelFormat;
use windows::Graphics::SizeInt32;
use windows::UI::Color;
use windows::UI::Composition::{CompositionBrush, Compositor, ContainerVisual, ICompositionSurface, SpriteVisual, Visual};
use windows::Win32::Foundation::HMODULE;
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;
use windows::Win32::Graphics::Direct3D11::{
    D3D11_CPU_ACCESS_READ, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_MAP_READ, D3D11_MAPPED_SUBRESOURCE, D3D11_SDK_VERSION, D3D11_TEXTURE2D_DESC, D3D11_USAGE_STAGING, D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext, ID3D11Texture2D,
};
use windows::Win32::Graphics::Dxgi::IDXGIDevice;
use windows::Win32::System::WinRT::Direct3D11::{CreateDirect3D11DeviceFromDXGIDevice, IDirect3DDxgiInterfaceAccess};
use windows::Win32::UI::WindowsAndMessaging::{DispatchMessageW, MSG, PM_REMOVE, PeekMessageW, TranslateMessage};
use windows_core::Interface;
use windows_numerics::{Vector2, Vector3};

use crate::layout::{Rect, View};
use crate::stage::{Picture, Stage};
use crate::{R, w};

/// The film's size, and how much of a 1080-line display's that is (for the taskbar's height and the like).
const WIDE: u32 = 1280;
const TALL: u32 = 720;
const FPS: f64 = 60.0;

/// The stand-ins: a name, what it's playing, and its sky's hue.
const STANDS: [(&str, &str, f32); 5] = [
    ("crab", "sideways speedruns, any% glitchless", 0.02),
    ("lobster", "boiling point: a cooking stream", 0.58),
    ("shrimp", "small games, big feelings", 0.9),
    ("prawn", "late night radio with the lights off", 0.36),
    ("krill", "nine hours of ocean ambience", 0.7),
];

/// What happens when, in seconds from the start.
enum Cue {
    Open(usize),
    Go(i32),
    /// Seen another way.
    See(View),
    Full,
    Back,
    /// The TV that's this far along from the focused one goes off.
    Off(i32),
    /// A stand-in that wasn't there comes on.
    On,
    Leave,
    End,
}

const SCRIPT: [(f64, Cue); 13] = [
    (0.7, Cue::Open(2)),
    (2.8, Cue::See(View::Mosaic)),
    (4.4, Cue::Go(1)),
    (5.6, Cue::Go(1)),
    (6.9, Cue::Off(-2)),
    (8.4, Cue::On),
    (9.9, Cue::Go(1)),
    (11.0, Cue::Full),
    (12.5, Cue::Back),
    (13.8, Cue::See(View::Grid)),
    (15.2, Cue::Back),
    (16.4, Cue::Leave),
    (18.4, Cue::End),
];

pub fn run(args: &[String]) -> R<()> {
    let out = args.first().cloned().unwrap_or_else(|| "twaterama.mp4".into());
    // `--two`: as if there were another display the same size to the right of the taskbar's.
    let two = args.iter().any(|a| a == "--two");
    let _queue = crate::queue()?;
    let c = Compositor::new().map_err(w)?;
    let k = TALL as f32 / 1080.0;
    let main = Rect { x: 0.0, y: 0.0, w: WIDE as f32, h: TALL as f32 };
    let others = if two { vec![Rect { x: WIDE as f32, ..main }] } else { Vec::new() };
    let whole = Rect { w: main.w * (1 + others.len()) as f32, ..main };
    let mut stage = Stage::new(&c, whole, main, &others)?;

    // The stand-in desktop: a wallpaper, and the taskbar along the bottom with the sets on it at its right.
    let scene = c.CreateContainerVisual().map_err(w)?;
    scene.SetSize(Vector2 { X: whole.w, Y: whole.h }).map_err(w)?;
    let paper = c.CreateLinearGradientBrush().map_err(w)?;
    paper.SetStartPoint(Vector2 { X: 0.0, Y: 0.0 }).map_err(w)?;
    paper.SetEndPoint(Vector2 { X: 1.0, Y: 1.0 }).map_err(w)?;
    for (at, col) in [(0.0, Color { A: 255, R: 40, G: 92, B: 150 }), (0.6, Color { A: 255, R: 22, G: 48, B: 96 }), (1.0, Color { A: 255, R: 70, G: 40, B: 110 })] {
        paper.ColorStops().map_err(w)?.Append(&c.CreateColorGradientStopWithOffsetAndColor(at, col).map_err(w)?).map_err(w)?;
    }
    put(&scene, &sprite(&c, &paper.cast().map_err(w)?, (0.0, 0.0, whole.w, whole.h))?)?;
    let bar_h = 48.0 * k;
    let bar = c.CreateColorBrushWithColor(Color { A: 235, R: 28, G: 30, B: 36 }).map_err(w)?;
    put(&scene, &sprite(&c, &bar.cast().map_err(w)?, (0.0, main.h - bar_h, main.w, bar_h))?)?;
    let icon = c.CreateColorBrushWithColor(Color { A: 255, R: 80, G: 86, B: 98 }).map_err(w)?;
    for i in 0..6 {
        let s = 26.0 * k;
        put(&scene, &sprite(&c, &icon.cast().map_err(w)?, (main.w * 0.38 + i as f32 * 40.0 * k, main.h - bar_h + (bar_h - s) / 2.0, s, s))?)?;
    }
    let (set_w, set_h) = (85.0 * k, 48.0 * k);
    let first = main.w * 0.62;
    let mut pictures = Vec::new();
    for (i, (name, title, hue)) in STANDS.iter().enumerate() {
        let surface = stage.ink.surface(640.0, 360.0)?;
        stage.ink.stand_in(&surface, (640.0, 360.0), name, *hue, 0.0)?;
        let from = Rect { x: first + i as f32 * (set_w + 4.0 * k), y: main.h - set_h, w: set_w, h: set_h };
        let brush = c.CreateSurfaceBrushWithSurface(&surface).map_err(w)?;
        brush.SetStretch(windows::UI::Composition::CompositionStretch::Fill).map_err(w)?;
        put(&scene, &sprite(&c, &brush.cast().map_err(w)?, (from.x, from.y, from.w, from.h))?)?;
        stage.add(i as u32, name, title, from, Some(Picture { surface: surface.cast::<ICompositionSurface>().map_err(w)?, part: None, shape: None }))?;
        pictures.push((surface, *name, *hue, (640.0, 360.0)));
    }
    // A stand-in TV channel after them: its set on the taskbar (its own picture, smaller and squarer than a TwaTV's), and its
    // channel's feed, 4:3, for its bigger picture.
    let n = STANDS.len();
    let from = Rect { x: first + n as f32 * (set_w + 4.0 * k) + 10.0 * k, y: main.h - set_h, w: set_h * 1.3, h: set_h };
    // The set's picture is as many pixels as the set is on the taskbar, as a real one's is.
    let set_px = (from.w.round(), from.h.round());
    let set = stage.ink.surface(set_px.0, set_px.1)?;
    stage.ink.stand_in(&set, set_px, "TV", 0.12, 0.0)?;
    let feed = stage.ink.surface(640.0, 480.0)?;
    stage.ink.stand_in(&feed, (640.0, 480.0), "channel 37", 0.12, 0.0)?;
    let brush = c.CreateSurfaceBrushWithSurface(&set).map_err(w)?;
    brush.SetStretch(windows::UI::Composition::CompositionStretch::Fill).map_err(w)?;
    put(&scene, &sprite(&c, &brush.cast().map_err(w)?, (from.x, from.y, from.w, from.h))?)?;
    stage.add(n as u32, "37: Number One", "", from, Some(Picture { surface: set.cast::<ICompositionSurface>().map_err(w)?, part: None, shape: Some(1.3) }))?;
    stage.picture(n as u32, Picture { surface: feed.cast::<ICompositionSurface>().map_err(w)?, part: None, shape: Some(4.0 / 3.0) }, true)?;
    pictures.push((set, "TV", 0.12, set_px));
    pictures.push((feed, "channel 37", 0.12, (640.0, 480.0)));
    // The one that comes on, waiting off the taskbar's end.
    let late = stage.ink.surface(640.0, 360.0)?;
    stage.ink.stand_in(&late, (640.0, 360.0), "barnacle", 0.48, 0.0)?;
    let late_from = Rect { x: first + (n + 1) as f32 * (set_w + 4.0 * k) + 14.0 * k, y: main.h - set_h, w: set_w, h: set_h };
    pictures.push((late.clone(), "barnacle", 0.48, (640.0, 360.0)));
    put(&scene, &stage.root)?;

    let camera = Camera::start(&scene.cast::<Visual>().map_err(w)?, (whole.w as u32, whole.h as u32), &out)?;

    // The script, played as the compositor plays the rest, the stand-ins drawn again 30 times a second.
    let began = Instant::now();
    let mut cues = SCRIPT.iter().peekable();
    let mut view = View::Row;
    let mut drawn = Duration::ZERO;
    loop {
        let t = began.elapsed();
        while let Some((at, cue)) = cues.peek() {
            if t.as_secs_f64() < *at {
                break;
            }
            match cue {
                Cue::Open(i) => stage.open(*i, View::Row)?,
                Cue::Go(by) => stage.go((stage.focus as i32 + by).max(0) as usize, view)?,
                Cue::See(v) => {
                    view = *v;
                    stage.go(stage.focus, view)?;
                }
                Cue::Full => stage.go(stage.focus, View::Full)?,
                Cue::Back => stage.go(stage.focus, if stage.view == View::Full { view } else { View::Mosaic })?,
                Cue::Off(by) => stage.remove((stage.focus as i32 + by).max(0) as usize, false)?,
                Cue::On => {
                    stage.add(99, "barnacle", "tide pools, live and unscripted", late_from, Some(Picture { surface: late.cast::<ICompositionSurface>().map_err(w)?, part: None, shape: None }))?;
                    stage.join(stage.tvs.len() - 1)?;
                }
                Cue::Leave => stage.close(|| {})?,
                Cue::End => return camera.stop(),
            }
            if matches!(cue, Cue::Back) && stage.view != View::Full {
                view = stage.view;
            }
            cues.next();
        }
        if t - drawn >= Duration::from_millis(33) {
            drawn = t;
            for (surface, name, hue, size) in &pictures {
                stage.ink.stand_in(surface, *size, name, *hue, t.as_secs_f32())?;
            }
        }
        pump();
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn pump() {
    let mut msg = MSG::default();
    unsafe {
        while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

fn sprite(c: &Compositor, brush: &CompositionBrush, (x, y, wide, tall): (f32, f32, f32, f32)) -> R<SpriteVisual> {
    let s = c.CreateSpriteVisual().map_err(w)?;
    s.SetBrush(brush).map_err(w)?;
    s.SetSize(Vector2 { X: wide, Y: tall }).map_err(w)?;
    s.SetOffset(Vector3 { X: x, Y: y, Z: 0.0 }).map_err(w)?;
    Ok(s)
}

fn put(into: &ContainerVisual, v: &impl Interface) -> R<()> {
    into.Children().map_err(w)?.InsertAtTop(&v.cast::<Visual>().map_err(w)?).map_err(w)
}

/// What films a scene, off screen: the compositor's frames of it, as they're made, into a file.
pub struct Camera {
    session: GraphicsCaptureSession,
    pool: Direct3D11CaptureFramePool,
    writer: std::thread::JoinHandle<R<()>>,
}

impl Camera {
    /// Films `scene`, which is `wide` by `tall` pixels, into `out`, made no wider than 1280 pixels: on a Direct3D device of its
    /// own, so that what it reads back is never waited on by what's drawn meanwhile.
    pub fn start(scene: &Visual, (wide, tall): (u32, u32), out: &str) -> R<Camera> {
        let mut device = None;
        unsafe { D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut device), None, None) }.map_err(|e| format!("a Direct3D device: {e}"))?;
        let device: ID3D11Device = device.ok_or("a Direct3D device")?;
        let winrt: IDirect3DDevice = unsafe { CreateDirect3D11DeviceFromDXGIDevice(&device.cast::<IDXGIDevice>().map_err(w)?) }.map_err(w)?.cast().map_err(w)?;
        let item = GraphicsCaptureItem::CreateFromVisual(scene).map_err(|e| format!("capturing the scene: {e}"))?;
        let size = SizeInt32 { Width: wide as i32, Height: tall as i32 };
        let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(&winrt, DirectXPixelFormat::B8G8R8A8UIntNormalized, 3, size).map_err(w)?;
        let (tx, rx) = mpsc::channel::<(i64, Vec<u8>)>();
        let staging = staging(&device, (wide, tall))?;
        let context = unsafe { device.GetImmediateContext() }.map_err(w)?;
        pool.FrameArrived(&TypedEventHandler::new(move |pool: windows_core::Ref<Direct3D11CaptureFramePool>, _| {
            if let Some(pool) = pool.as_ref()
                && let Ok(frame) = pool.TryGetNextFrame()
                && let Ok(at) = frame.SystemRelativeTime()
                && let Ok(texture) = frame.Surface().and_then(|s| s.cast::<IDirect3DDxgiInterfaceAccess>()).and_then(|a| unsafe { a.GetInterface::<ID3D11Texture2D>() })
                && let Ok(pixels) = read(&context, &staging, &texture, (wide, tall))
            {
                let _ = tx.send((at.Duration, pixels));
            }
            Ok(())
        }))
        .map_err(w)?;
        let session = pool.CreateCaptureSession(&item).map_err(w)?;
        let out = out.to_string();
        let writer = std::thread::spawn(move || encode(&out, (wide, tall), rx));
        session.StartCapture().map_err(w)?;
        Ok(Camera { session, pool, writer })
    }

    /// Stops filming, and waits for the film to be written.
    pub fn stop(self) -> R<()> {
        self.session.Close().map_err(w)?;
        self.pool.Close().map_err(w)?;
        drop(self.pool);
        self.writer.join().map_err(|_| "the film's writer panicked".to_string())?
    }
}

fn staging(device: &ID3D11Device, (wide, tall): (u32, u32)) -> R<ID3D11Texture2D> {
    let desc = D3D11_TEXTURE2D_DESC {
        Width: wide,
        Height: tall,
        MipLevels: 1,
        ArraySize: 1,
        Format: windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
        SampleDesc: windows::Win32::Graphics::Dxgi::Common::DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Usage: D3D11_USAGE_STAGING,
        BindFlags: 0,
        CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
        MiscFlags: 0,
    };
    let mut t = None;
    unsafe { device.CreateTexture2D(&desc, None, Some(&mut t)) }.map_err(w)?;
    t.ok_or_else(|| "a staging texture".into())
}

/// A frame's pixels, `wide` by `tall`, BGRA, row after row.
fn read(context: &ID3D11DeviceContext, staging: &ID3D11Texture2D, frame: &ID3D11Texture2D, (wide, tall): (u32, u32)) -> R<Vec<u8>> {
    unsafe {
        context.CopyResource(staging, frame);
        let mut m = D3D11_MAPPED_SUBRESOURCE::default();
        context.Map(staging, 0, D3D11_MAP_READ, 0, Some(&mut m)).map_err(w)?;
        let row = wide as usize * 4;
        let mut out = vec![0u8; row * tall as usize];
        for y in 0..tall as usize {
            std::ptr::copy_nonoverlapping(m.pData.cast::<u8>().add(y * m.RowPitch as usize), out.as_mut_ptr().add(y * row), row);
        }
        context.Unmap(staging, 0);
        Ok(out)
    }
}

/// Where ffmpeg is, if not on the PATH (`--ffmpeg <path>`).
pub static FFMPEG: std::sync::OnceLock<String> = std::sync::OnceLock::new();

/// Writes the frames as they come to `out`: a film if it's an .mp4, through ffmpeg, each on the 60-a-second grid by when it was
/// made, the last one again for any tick none was made in; otherwise a folder of stills, a frame each half second as it came, raw
/// (BGRA, row after row) and named for when and how big, for where ffmpeg can't be started (a sandbox).
fn encode(out: &str, (wide, tall): (u32, u32), frames: mpsc::Receiver<(i64, Vec<u8>)>) -> R<()> {
    if !out.ends_with(".mp4") {
        std::fs::create_dir_all(out).map_err(|e| format!("{out}: {e}"))?;
        let (mut first, mut next) = (None::<i64>, 0i64);
        for (at, pixels) in frames {
            let ms = (at - *first.get_or_insert(at)) / 10_000;
            if ms >= next {
                std::fs::write(format!("{out}\\still-{ms:06}-{wide}x{tall}.bgra"), &pixels).map_err(|e| e.to_string())?;
                next = ms + 500;
            }
        }
        return Ok(());
    }
    let mut ffmpeg = std::process::Command::new(FFMPEG.get().map_or("ffmpeg", String::as_str))
        .args(["-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "bgra", "-s", &format!("{wide}x{tall}"), "-r", "60", "-i", "-", "-vf", "scale='min(1280,iw)':-2", "-c:v", "libx264", "-preset", "veryfast", "-crf", "18", "-pix_fmt", "yuv420p", out])
        .stdin(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("ffmpeg: {e}"))?;
    let mut stdin = ffmpeg.stdin.take().ok_or("ffmpeg's stdin")?;
    let (mut first, mut written, mut last) = (None::<i64>, 0u64, None::<Vec<u8>>);
    for (at, pixels) in frames {
        let t0 = *first.get_or_insert(at);
        let tick = ((at - t0) as f64 / 1e7 * FPS).round() as u64;
        if let Some(l) = &last {
            while written < tick {
                stdin.write_all(l).map_err(|e| e.to_string())?;
                written += 1;
            }
        }
        if written <= tick {
            stdin.write_all(&pixels).map_err(|e| e.to_string())?;
            written += 1;
        }
        last = Some(pixels);
    }
    drop(stdin);
    let status = ffmpeg.wait().map_err(|e| e.to_string())?;
    if status.success() { Ok(()) } else { Err(format!("ffmpeg: {status}")) }
}
