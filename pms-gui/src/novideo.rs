//! NOVIDEO's window (`pms-gui --novideo`, which the daemon opens: pms/src/novideo.rs): an installer in a graphics card maker's
//! manner, black and green, for one texture, the one Jetsung Wang's jacket on P&D is missing. It asks, it shows the download, and
//! it shows the room being ray-traced from it, in as much detail as the tracer gives.
//!
//! It takes the foreground when it opens, by design, but not while the taskbar has it: Windows' taskbar crashes
//! Explorer when it loses the focus as a Win+number thumbnail flyout is closing, so it waits for the taskbar to let go first. And
//! it never answers the keyboard, not even Enter, Esc, Tab or Alt+F4, so that somebody typing as it comes up can't answer it by
//! accident: only the mouse. Its buttons wait a moment (`ARMED_AFTER`) before they take a click, for the same reason.
//!
//! The daemon talks to it down stdin, a line at a time: `download <bytes> <of>`, `check`, `trace <photons> <texels> <rays> <ms>`,
//! `done <ms> <rays>`, `failed <why>`. It answers on stdout: `yes 1`, `yes 2` or `yes 3` (any of the three), `no`, or `retry`.
//! Closed, it says nothing: the daemon asks again another time.
//!
//! Drawn with Direct2D, in DIPs, and the same drawing (`draw`) makes its previews, into a bitmap (the test at the end).

use pms::lang::novideo as t;
use std::collections::VecDeque;
use std::io::{BufRead, Write};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::{D2D_RECT_F, D2D_SIZE_U, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT};
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dwm::{DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, InvalidateRect, MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromPoint, ValidateRect};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
use windows::Win32::UI::HiDpi::{AdjustWindowRectExForDpi, GetDpiForMonitor, GetDpiForWindow, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, SetFocus, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, VK_ESCAPE};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, HSTRING, PCWSTR, w};
use windows_numerics::{Matrix3x2, Vector2};

/// What Windows sends once the pointer's left, having been asked to (`TrackMouseEvent`).
const WM_MOUSELEAVE: u32 = 0x02A3;

/// How the window is laid out, in DIPs: its inside's size, the black band at its top, the steps' column, and where its words
/// go.
const W: f32 = 760.0;
const H: f32 = 660.0;
const BAND: f32 = 72.0;
const RULE: f32 = 3.0;
const SIDE: f32 = 208.0;
const LEFT: f32 = 240.0;
const WIDE: f32 = W - LEFT - 28.0;
const FOOT: f32 = 60.0;
const BUTTON: (f32, f32) = (96.0, 34.0);
/// The views of it being traced, side by side under the bar: the room's cube map unfolded (four faces across, three down), its
/// size; the room's photograph, as wide as is left (and as tall as that makes it); and the gap between them.
const VIEW_ROOM: (f32, f32) = (208.0, 156.0);
const VIEW_GAP: f32 = 14.0;
const VIEW_PHOTO: (f32, f32) = (WIDE - VIEW_ROOM.0 - VIEW_GAP, (WIDE - VIEW_ROOM.0 - VIEW_GAP) * pms::novideo::PHOTO_H as f32 / pms::novideo::PHOTO_W as f32);
/// A view's pixels not traced yet.
const NOT_YET: [u8; 4] = [16, 16, 16, 255];
/// The views are kept at half the size they're traced: a face's texels across, and the photograph's pixels across and down.
/// Shown a few hundred pixels wide, more would only shimmer.
const VIEW_S: usize = pms::novideo::SIZE_ACROSS / 2;
const VIEW_PW: usize = pms::novideo::PHOTO_W / 2;
const VIEW_PH: usize = pms::novideo::PHOTO_H / 2;

/// How long its buttons wait before they take a click, once they're shown.
const ARMED_AFTER: Duration = Duration::from_millis(1200);
/// How long it goes on trying for the foreground, and how often.
const FRONT_FOR: Duration = Duration::from_secs(90);
const FRONT_EVERY: u32 = 250;

/// Its colors: a graphics card maker's green, and its blacks and grays.
const GREEN: u32 = 0x76B900;
const GREEN_LIT: u32 = 0x8ED100;
const GREEN_DOWN: u32 = 0x5E9400;
const BLACK: u32 = 0x000000;
const PANEL: u32 = 0x141414;
const BACK: u32 = 0x1E1E1E;
const FOOTING: u32 = 0x171717;
const LINE: u32 = 0x2C2C2C;
const WHITE: u32 = 0xF2F2F2;
const TEXT: u32 = 0xC8C8C8;
const DIM: u32 = 0x8A8A8A;
const FAINT: u32 = 0x5C5C5C;
const TRACK: u32 = 0x333333;
const GRAY_BUTTON: u32 = 0x3A3A3A;

/// Which page it's on, and what that page knows.
#[derive(Clone, Debug, PartialEq)]
enum Page {
    Ask,
    Download { got: u64, of: u64, checking: bool },
    Trace { photons: u64, texels: u64, rays: u64, ms: u64, pixels: u64 },
    /// The musical's stage (0) or arena (1) being made, after the room (`State::baking`).
    Musical { job: u8 },
    Done { ms: u64, rays: u64 },
    Failed { why: String, traced: bool },
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Button {
    Yes(u8),
    No,
    Retry,
    Close,
}

/// What it shows.
struct State {
    page: Page,
    /// When the page's buttons were shown.
    since: Instant,
    hover: Option<Button>,
    pressed: Option<Button>,
    /// Where the trace began, in the daemon's ms and rays: what its rate and time left are worked out from.
    trace_from: Option<(u64, u64)>,
    /// The mark, `h` pixels tall: how wide, and its pixels.
    mark: Option<(usize, usize, Vec<u8>)>,
    /// Where Lena's kept, for the page that asks.
    kept: String,
    /// For the previews: the buttons as if armed, whatever the clock says.
    armed_always: bool,
    /// The views as traced so far, BGRA, premultiplied, a row after another, at half the size they're traced: the cube map
    /// unfolded (`unfolded_at`, `VIEW_S` a face), and the photograph.
    cube: Vec<u8>,
    photo: Vec<u8>,
    /// The rows as they came, at their size, three bytes a pixel, the faces' then the photograph's; and which have.
    rows: Vec<u8>,
    got: Vec<bool>,
    /// What's tracing, as the daemon said (`device`).
    on: On,
    /// The processor racing the card, as the daemon last said (`race`).
    race: Option<Raced>,
    /// The card's ray tracing cores, as they proved themselves, or didn't (`cores`).
    cores: Option<Proof>,
    /// What NVIDIA's driver last said of the card (nvml.rs), while it's racing.
    gpu: Option<crate::nvml::Stats>,
    /// Where the views were last drawn (the room's, the photograph's; nowhere, all naught): a click on one shows it at its size.
    views_at: std::cell::Cell<[D2D_RECT_F; 2]>,
    /// How many rows have come: what's shown at its size is made again when it's changed.
    generation: u64,
    /// The musical's stage and arena, as the daemon last said (`musical`), and what makes them (`musical-on`).
    baking: [Baking; 2],
    baking_on: Option<On>,
}

/// One of the musical's jobs, as the daemon last said: how far it's got of how much, the rays it's cast, and when it began and
/// was last heard of (the daemon's ms).
#[derive(Clone, Copy, Debug, PartialEq, Default)]
struct Baking {
    done: u64,
    of: u64,
    rays: u64,
    from: u64,
    ms: u64,
}

impl Baking {
    /// Whether it was made, not found kept.
    fn made(&self) -> bool {
        self.rays > 0 && self.of > 0 && self.done >= self.of
    }
}

/// The card's ray tracing cores proving themselves (pms-novideo-gpu's `probe`): whether they trace, and how long the same rays
/// took through them and by the card's shaders' own sums (µs): at the teapot alone, and through the whole room.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
struct Proof {
    used: bool,
    cores_us: u64,
    tree_us: u64,
    room_cores_us: u64,
    room_tree_us: u64,
}

/// What traces the room: the processor, with its threads; or the graphics card, by the name its driver gives it, whether it
/// has ray queries (whether its ray tracing cores trace is for them to prove: `Proof`), and whether it's NVIDIA's (none other's
/// named: it's unmentionable).
#[derive(Clone, Debug, PartialEq)]
enum On {
    Processor(u64),
    Card { name: String, queries: bool, nvidia: bool },
}

/// The processor racing the card (pms-novideo-gpu's `race`): for how long, the card's rays, the processor's, the texels and
/// pixels the processor got done, and its threads.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
struct Raced {
    ms: u64,
    card: u64,
    cpu: u64,
    texels: u64,
    pixels: u64,
    threads: u64,
}

/// How many rounds `texels` and `pixels` make, in paths: a round's a look at every texel, `PATHS_A_LOOK` paths each, and
/// `PHOTO_PATHS_A_ROUND` through every pixel.
fn rounds_of(texels: u64, pixels: u64) -> f64 {
    use pms::novideo as nv;
    let paths = |texels: u64, pixels: u64| (texels * nv::PATHS_A_LOOK as u64 + pixels * nv::PHOTO_PATHS_A_ROUND as u64) as f64;
    paths(texels, pixels) / paths(nv::TEXELS, nv::PHOTO_PIXELS)
}

impl State {
    fn new() -> State {
        let s = VIEW_S;
        let mut cube = vec![0u8; 4 * s * 3 * s * 4];
        // Where the faces go (pms-livinginabox's `unfolded_at`).
        for face in 0..6 {
            for y in 0..s {
                for x in 0..s {
                    let (ux, uy) = pms::novideo::unfolded_at(face, x, y, s);
                    cube[(uy * 4 * s + ux) * 4..][..4].copy_from_slice(&NOT_YET);
                }
            }
        }
        let photo = NOT_YET.repeat(VIEW_PW * VIEW_PH);
        let (fs, ph) = (pms::novideo::SIZE_ACROSS, pms::novideo::PHOTO_H);
        let rows = vec![0u8; (6 * fs * fs + pms::novideo::PHOTO_W * ph) * 3];
        let got = vec![false; 6 * fs + ph];
        State { page: Page::Ask, since: Instant::now(), hover: None, pressed: None, trace_from: None, mark: None, kept: pms::novideo::dir().join(pms::novideo::LENA_NAME).display().to_string(), armed_always: false, cube, photo, rows, got, on: On::Processor(pms::novideo::Effort::watched().threads as u64), race: None, cores: None, gpu: None, views_at: Default::default(), generation: 0, baking: Default::default(), baking_on: None }
    }

    /// A row the tracer's done (`row <view> <row> <hex>`: pms-novideo's), into its view: a face of the cube map unfolded, the
    /// whole of that the other way round (`unfolded_at`), or the photograph.
    fn took_row(&mut self, line: &str) {
        use pms::novideo as nv;
        let w: Vec<&str> = line.split_whitespace().collect();
        let (Some(view), Some(y), Some(hex)) = (w.get(1).and_then(|v| v.parse::<usize>().ok()), w.get(2).and_then(|v| v.parse::<usize>().ok()), w.get(3)) else { return };
        let px: Vec<u8> = (0..hex.len() / 2).filter_map(|i| hex.get(i * 2..i * 2 + 2).and_then(|b| u8::from_str_radix(b, 16).ok())).collect();
        let fs = nv::SIZE_ACROSS;
        // Where it goes in `rows` and `got`, how wide it is, and how many rows its view has.
        let (at, row, across, down) = if view == 6 { (6 * fs * fs * 3 + y * nv::PHOTO_W * 3, 6 * fs + y, nv::PHOTO_W, nv::PHOTO_H) } else { ((view * fs + y) * fs * 3, view * fs + y, fs, fs) };
        if view > 6 || y >= down || px.len() != across * 3 {
            return;
        }
        self.rows[at..at + across * 3].copy_from_slice(&px);
        self.got[row] = true;
        self.generation += 1;
        // The view's row: each of its pixels the four it covers, of the two rows that have come (the other's not yet, the one).
        let (pair, k) = (y & !1, y / 2);
        let had: Vec<usize> = [pair, pair + 1].into_iter().filter(|r| *r < down && self.got[row - y + r]).collect();
        let half: Vec<[u8; 3]> = (0..across / 2)
            .map(|x| {
                let mut sum = [0u32; 3];
                for r in &had {
                    let from = at - y * across * 3 + r * across * 3 + x * 6;
                    for (c, v) in sum.iter_mut().enumerate() {
                        *v += u32::from(self.rows[from + c]) + u32::from(self.rows[from + 3 + c]);
                    }
                }
                let n = 2 * had.len() as u32;
                sum.map(|v| ((v + n / 2) / n) as u8)
            })
            .collect();
        let put = |to: &mut [u8], at: usize, p: [u8; 3]| to[at..at + 4].copy_from_slice(&[p[2], p[1], p[0], 255]);
        for (x, p) in half.into_iter().enumerate() {
            if view == 6 {
                put(&mut self.photo, (k * VIEW_PW + x) * 4, p);
            } else {
                let (ux, uy) = nv::unfolded_at(view, x, k, VIEW_S);
                put(&mut self.cube, (uy * 4 * VIEW_S + ux) * 4, p);
            }
        }
    }

    /// The rounds it takes at least, on what's tracing.
    fn rounds(&self) -> usize {
        match self.on {
            On::Processor(_) => pms::novideo::ROUNDS,
            On::Card { .. } => pms::novideo::CARD_ROUNDS,
        }
    }

    /// Whether the processor's racing the card: on NVIDIA's (pms-novideo-gpu's `RACING`), it is.
    fn racing(&self) -> bool {
        matches!(self.on, On::Card { nvidia: true, .. })
    }

    /// Whether it's another maker's card, and so given `WATCHED_FOR` at most (pms-novideo-gpu's `trace`).
    fn limited(&self) -> bool {
        matches!(self.on, On::Card { nvidia: false, .. })
    }

    /// Whether the card's ray tracing cores are what traces: only once they've proved it.
    fn cores_trace(&self) -> bool {
        self.cores.is_some_and(|p| p.used)
    }

    /// What's tracing, said as the window says it: "on the processor, 16 threads". A card's ray tracing cores are only said to
    /// trace once they've proved they do.
    fn on_said(&self) -> String {
        said_on(&self.on, self.cores_trace())
    }

    /// What makes the musical's stage and arena, said as the window says it: on the card's compute, which says nothing of its
    /// cores either way.
    fn baking_on_said(&self) -> String {
        match &self.baking_on {
            Some(On::Card { name, nvidia: true, .. }) => t::ON_CARD_PLAIN.with(&[("card", name)]),
            Some(on) => said_on(on, false),
            None => String::new(),
        }
    }

    /// How many times faster the cores met the room's rays than the card's shaders did, if they've been proved: and the teapot's.
    fn cores_times(&self) -> Option<(String, String)> {
        let times = |by: u64, cores: u64| {
            let k = by as f64 / cores as f64;
            if k >= 10.0 { format!("{k:.0}") } else { format!("{k:.1}") }
        };
        self.cores.filter(|p| p.used && p.cores_us > 0 && p.room_cores_us > 0).map(|p| (times(p.room_tree_us, p.room_cores_us), times(p.tree_us, p.cores_us)))
    }

    /// Which view's at (`x`, `y`): 0 the room's, 1 the photograph's.
    fn view_at(&self, x: f32, y: f32) -> Option<usize> {
        self.views_at.get().iter().position(|r| r.right > r.left && x >= r.left && x < r.right && y >= r.top && y < r.bottom)
    }

    /// How far along the trace is, 0 to 1: its photons, about a tenth of the work, then its rounds (`rounds`).
    fn worked(&self, photons: u64, texels: u64, pixels: u64) -> f64 {
        let p = photons as f64 / pms::novideo::PHOTONS as f64;
        (0.08 * p.min(1.0) + 0.92 * rounds_of(texels, pixels) / self.rounds() as f64).min(1.0)
    }

    fn armed(&self) -> bool {
        self.armed_always || self.since.elapsed() >= ARMED_AFTER
    }

    fn go(&mut self, page: Page) {
        let new_buttons = std::mem::discriminant(&page) != std::mem::discriminant(&self.page);
        self.page = page;
        if new_buttons {
            (self.since, self.hover, self.pressed) = (Instant::now(), None, None);
        }
    }

    /// A line from the daemon taken in.
    fn heard(&mut self, line: &str) {
        match line.split_whitespace().next() {
            Some("download") => self.go(Page::Download { got: n_at(line, 1), of: n_at(line, 2), checking: false }),
            Some("check") => {
                let of = match self.page {
                    Page::Download { of, .. } => of,
                    _ => pms::novideo::LENA_BYTES,
                };
                self.go(Page::Download { got: of, of, checking: true });
            }
            Some("trace") => {
                let (photons, texels, rays, ms, pixels) = (n_at(line, 1), n_at(line, 2), n_at(line, 3), n_at(line, 4), n_at(line, 5));
                if self.trace_from.is_none() {
                    self.trace_from = Some((ms, rays));
                }
                self.go(Page::Trace { photons, texels, rays, ms, pixels });
            }
            Some("row") => self.took_row(line),
            Some("device") => {
                let mut words = line.split_whitespace().skip(1);
                self.on = match words.next() {
                    Some(kind @ ("query" | "compute")) => {
                        let nvidia = words.next() == Some("nvidia");
                        On::Card { name: words.collect::<Vec<_>>().join(" "), queries: kind == "query", nvidia }
                    }
                    _ => On::Processor(words.next().and_then(|w| w.parse().ok()).unwrap_or(0)),
                };
                // Begun again (on the processor, the card's tracer having failed): its rate and time from here, and no race.
                self.trace_from = None;
                self.race = None;
                self.cores = None;
                self.gpu = None;
            }
            Some("cores") => {
                let n = |i| n_at(line, i);
                self.cores = Some(Proof { used: line.split_whitespace().nth(1) == Some("yes"), cores_us: n(2), tree_us: n(3), room_cores_us: n(7), room_tree_us: n(8) });
            }
            Some("race") => {
                let n = |i| n_at(line, i);
                self.race = Some(Raced { ms: n(1), card: n(2), cpu: n(3), texels: n(4), pixels: n(5), threads: n(6) });
            }
            Some("musical") => {
                let job = usize::from(line.split_whitespace().nth(1) == Some("arena"));
                let b = &mut self.baking[job];
                let ms = n_at(line, 5);
                if b.of == 0 {
                    b.from = ms;
                }
                (b.done, b.of, b.rays, b.ms) = (n_at(line, 2), n_at(line, 3), n_at(line, 4), ms);
                self.go(Page::Musical { job: job as u8 });
            }
            Some("musical-on") => {
                let mut words = line.split_whitespace().skip(1);
                self.baking_on = Some(match words.next() {
                    Some("card") => {
                        let nvidia = words.next() == Some("nvidia");
                        On::Card { name: words.collect::<Vec<_>>().join(" "), queries: false, nvidia }
                    }
                    _ => On::Processor(words.next().and_then(|w| w.parse().ok()).unwrap_or(0)),
                });
            }
            Some("done") => self.go(Page::Done { ms: n_at(line, 1), rays: n_at(line, 2) }),
            Some("failed") => {
                let traced = matches!(self.page, Page::Trace { .. });
                self.trace_from = None;
                self.go(Page::Failed { why: line.trim_start_matches("failed").trim().to_string(), traced });
            }
            _ => {}
        }
    }

    /// The buttons the page has, left to right.
    fn buttons(&self) -> Vec<Button> {
        match self.page {
            Page::Ask => vec![Button::Yes(1), Button::Yes(2), Button::Yes(3), Button::No],
            Page::Download { .. } | Page::Trace { .. } | Page::Musical { .. } => Vec::new(),
            Page::Done { .. } => vec![Button::Close],
            Page::Failed { .. } => vec![Button::Retry, Button::Close],
        }
    }

    /// Where each button is.
    fn button_rects(&self) -> Vec<(Button, D2D_RECT_F)> {
        let buttons = self.buttons();
        let (bw, bh) = BUTTON;
        let gap = 8.0;
        let mut x = W - 28.0 - (bw * buttons.len() as f32 + gap * (buttons.len().saturating_sub(1)) as f32);
        let y = H - FOOT + (FOOT - bh) / 2.0;
        buttons
            .into_iter()
            .map(|b| {
                let r = D2D_RECT_F { left: x, top: y, right: x + bw, bottom: y + bh };
                x += bw + gap;
                (b, r)
            })
            .collect()
    }

    fn button_at(&self, x: f32, y: f32) -> Option<Button> {
        self.button_rects().into_iter().find(|(_, r)| x >= r.left && x < r.right && y >= r.top && y < r.bottom).map(|(b, _)| b)
    }

    /// Which step it's at: 0 the check, 1 the download, 2 the trace, 3 the musical's stage, 4 done.
    fn step(&self) -> usize {
        match &self.page {
            Page::Ask => 0,
            Page::Download { .. } => 1,
            Page::Trace { .. } => 2,
            Page::Musical { .. } => 3,
            Page::Done { .. } => 4,
            Page::Failed { traced, .. } => 1 + usize::from(*traced),
        }
    }
}

/// What traces, said as the window says it (`State::on_said`), its ray tracing cores said to only if they've proved they do
/// (`cores`).
fn said_on(on: &On, cores: bool) -> String {
    match on {
        On::Processor(threads) => t::ON_PROCESSOR.with(&[("threads", threads)]),
        On::Card { name, nvidia: true, .. } if cores => t::ON_CORES.with(&[("card", name)]),
        On::Card { name, queries: false, nvidia: true } => t::ON_CARD.with(&[("card", name)]),
        On::Card { name, nvidia: true, .. } => t::ON_CARD_PLAIN.with(&[("card", name)]),
        On::Card { nvidia: false, .. } if cores => t::ON_CORES_OTHER.t().to_string(),
        On::Card { nvidia: false, .. } => t::ON_CARD_OTHER.t().to_string(),
    }
}

/// The `i`th number in `line` (0 its first word).
fn n_at(line: &str, i: usize) -> u64 {
    line.split_whitespace().nth(i).and_then(|w| w.parse().ok()).unwrap_or(0)
}

fn color(rgb: u32, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r: ((rgb >> 16) & 255) as f32 / 255.0, g: ((rgb >> 8) & 255) as f32 / 255.0, b: (rgb & 255) as f32 / 255.0, a }
}

fn rect(left: f32, top: f32, right: f32, bottom: f32) -> D2D_RECT_F {
    D2D_RECT_F { left, top, right, bottom }
}

/// A number with its thousands apart.
fn grouped(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// A count in millions, or thousands, short.
fn short(n: f64) -> String {
    if n >= 1e9 {
        format!("{:.2} G", n / 1e9)
    } else if n >= 1e6 {
        format!("{:.1} M", n / 1e6)
    } else if n >= 1e3 {
        format!("{:.0} K", n / 1e3)
    } else {
        format!("{n:.0}")
    }
}

/// A time, as a clock shows it.
/// What's said under the card's lane: what its driver says of it, as far as it does.
fn gpu_said(state: &State) -> String {
    let Some(g) = state.gpu else { return String::new() };
    let n = |v: Option<u32>| v.map_or("–".to_string(), |v| grouped(u64::from(v)));
    t::GPU_STATS.with(&[("pstate", &g.pstate.map_or("–".into(), |p| p.to_string())), ("core", &n(g.core_mhz)), ("busy", &n(g.busy)), ("watts", &g.watts.map_or("–".into(), |w| format!("{w:.0}"))), ("celsius", &n(g.celsius))])
}

/// `n` to three figures, as a big number's said: "215 M", "2.15 G", "12.1 M".
fn figures(n: f64) -> String {
    let (v, unit) = [(1e9, " G"), (1e6, " M"), (1e3, " K")].into_iter().find(|(k, _)| n >= *k).map_or((n, ""), |(k, u)| (n / k, u));
    let places = if v >= 100.0 || unit.is_empty() { 0 } else if v >= 10.0 { 1 } else { 2 };
    format!("{v:.places$}{unit}")
}

fn clock(ms: u64) -> String {
    let s = ms / 1000;
    format!("{}:{:02}", s / 60, s % 60)
}

/// A time that's often under a minute, as the musical's jobs take: in seconds, a tenth of one shown, under a minute; as `clock`
/// has it from then on.
fn short_time(ms: u64) -> String {
    if ms < 60_000 { t::SECONDS.with(&[("secs", &format!("{:.1}", ms as f64 / 1000.0))]) } else { clock(ms) }
}

/// The fonts it writes in.
struct Writes {
    dw: IDWriteFactory,
}

impl Writes {
    fn new() -> windows::core::Result<Writes> {
        Ok(Writes { dw: unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)? } })
    }

    fn format(&self, family: PCWSTR, size: f32, weight: DWRITE_FONT_WEIGHT, wrap: DWRITE_WORD_WRAPPING) -> windows::core::Result<IDWriteTextFormat> {
        let f = unsafe { self.dw.CreateTextFormat(family, None, weight, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size, w!(""))? };
        unsafe { f.SetWordWrapping(wrap)? };
        Ok(f)
    }

    /// `text` laid out `wide` across: the layout, and how tall it came out.
    fn laid(&self, text: &str, format: &IDWriteTextFormat, wide: f32) -> windows::core::Result<(IDWriteTextLayout, f32)> {
        let utf16: Vec<u16> = text.encode_utf16().collect();
        let layout = unsafe { self.dw.CreateTextLayout(&utf16, format, wide, 2000.0)? };
        let mut m = DWRITE_TEXT_METRICS::default();
        unsafe { layout.GetMetrics(&mut m)? };
        Ok((layout, m.height))
    }
}

/// Draws onto `rt`, already begun.
struct Pen<'a> {
    rt: &'a ID2D1RenderTarget,
    writes: &'a Writes,
}

impl Pen<'_> {
    fn fill(&self, r: D2D_RECT_F, rgb: u32, a: f32) -> windows::core::Result<()> {
        let brush = unsafe { self.rt.CreateSolidColorBrush(&color(rgb, a), None)? };
        unsafe { self.rt.FillRectangle(&r, &brush) };
        Ok(())
    }

    /// `text` at (`x`, `y`), `wide` across, in `family`: how tall it came out.
    #[allow(clippy::too_many_arguments)]
    fn text(&self, text: &str, x: f32, y: f32, wide: f32, family: PCWSTR, size: f32, weight: DWRITE_FONT_WEIGHT, rgb: u32, wrap: DWRITE_WORD_WRAPPING) -> windows::core::Result<f32> {
        let format = self.writes.format(family, size, weight, wrap)?;
        let (layout, h) = self.writes.laid(text, &format, wide)?;
        let brush = unsafe { self.rt.CreateSolidColorBrush(&color(rgb, 1.0), None)? };
        unsafe { self.rt.DrawTextLayout(Vector2 { X: x, Y: y }, &layout, &brush, D2D1_DRAW_TEXT_OPTIONS_NONE) };
        Ok(h)
    }

    /// `text` centred in `r`.
    fn centred(&self, text: &str, r: D2D_RECT_F, family: PCWSTR, size: f32, weight: DWRITE_FONT_WEIGHT, rgb: u32) -> windows::core::Result<()> {
        let format = self.writes.format(family, size, weight, DWRITE_WORD_WRAPPING_NO_WRAP)?;
        unsafe {
            format.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
            format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
        }
        let utf16: Vec<u16> = text.encode_utf16().collect();
        let layout = unsafe { self.writes.dw.CreateTextLayout(&utf16, &format, r.right - r.left, r.bottom - r.top)? };
        let brush = unsafe { self.rt.CreateSolidColorBrush(&color(rgb, 1.0), None)? };
        unsafe { self.rt.DrawTextLayout(Vector2 { X: r.left, Y: r.top }, &layout, &brush, D2D1_DRAW_TEXT_OPTIONS_NONE) };
        Ok(())
    }

    /// `text` on one line, its right end at `right`, from `y`: how tall it came out.
    #[allow(clippy::too_many_arguments)]
    fn text_right(&self, text: &str, right: f32, y: f32, family: PCWSTR, size: f32, weight: DWRITE_FONT_WEIGHT, rgb: u32) -> windows::core::Result<f32> {
        let format = self.writes.format(family, size, weight, DWRITE_WORD_WRAPPING_NO_WRAP)?;
        unsafe { format.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_TRAILING)? };
        let (layout, h) = self.writes.laid(text, &format, 400.0)?;
        let brush = unsafe { self.rt.CreateSolidColorBrush(&color(rgb, 1.0), None)? };
        unsafe { self.rt.DrawTextLayout(Vector2 { X: right - 400.0, Y: y }, &layout, &brush, D2D1_DRAW_TEXT_OPTIONS_NONE) };
        Ok(h)
    }

    /// `text` on one line, its right end at `right`, from `y`, `figures` in it (where it first is) in the fixed-width face.
    #[allow(clippy::too_many_arguments)]
    fn figures_right(&self, text: &str, figures: &str, right: f32, y: f32, size: f32, weight: DWRITE_FONT_WEIGHT, rgb: u32) -> windows::core::Result<f32> {
        let format = self.writes.format(SEGOE, size, weight, DWRITE_WORD_WRAPPING_NO_WRAP)?;
        unsafe { format.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_TRAILING)? };
        let (layout, h) = self.writes.laid(text, &format, 400.0)?;
        if let Some(at) = text.find(figures) {
            let start = text[..at].encode_utf16().count() as u32;
            let range = DWRITE_TEXT_RANGE { startPosition: start, length: figures.encode_utf16().count() as u32 };
            unsafe { layout.SetFontFamilyName(MONO, range)? };
        }
        let brush = unsafe { self.rt.CreateSolidColorBrush(&color(rgb, 1.0), None)? };
        unsafe { self.rt.DrawTextLayout(Vector2 { X: right - 400.0, Y: y }, &layout, &brush, D2D1_DRAW_TEXT_OPTIONS_NONE) };
        Ok(h)
    }

    fn line(&self, a: (f32, f32), b: (f32, f32), rgb: u32, width: f32) -> windows::core::Result<()> {
        let brush = unsafe { self.rt.CreateSolidColorBrush(&color(rgb, 1.0), None)? };
        unsafe { self.rt.DrawLine(Vector2 { X: a.0, Y: a.1 }, Vector2 { X: b.0, Y: b.1 }, &brush, width, None) };
        Ok(())
    }
}

const BAHNSCHRIFT: PCWSTR = w!("Bahnschrift");
const SEGOE: PCWSTR = w!("Segoe UI");
/// The chart's "Wow!", in a hand as a magazine's would be.
const SCRIPT: PCWSTR = w!("Segoe Script");
/// Rates, figure for figure the same width, their points one over another.
const MONO: PCWSTR = w!("Consolas");
/// The warning that another maker's card is given only so long: amber, on a dark of it.
const AMBER: u32 = 0xF5A623;
const AMBER_DARK: u32 = 0x2B2210;

/// The whole window, as `state` has it, onto `rt` (begun, its DPI set): `sheen`, 0 to 1, where the light on a bar that's filling
/// has got to.
fn draw(rt: &ID2D1RenderTarget, writes: &Writes, state: &State, sheen: f32) -> windows::core::Result<()> {
    let pen = Pen { rt, writes };
    unsafe { rt.Clear(Some(&color(BACK, 1.0))) };
    state.views_at.set(Default::default());
    // The band, its mark, its name, and the green under it.
    pen.fill(rect(0.0, 0.0, W, BAND), BLACK, 1.0)?;
    let mark_h = 46.0;
    let mut name_x = 24.0;
    if let Some((mw, mh, px)) = &state.mark {
        let props = D2D1_BITMAP_PROPERTIES { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96.0, dpiY: 96.0 };
        let bitmap = unsafe { rt.CreateBitmap(D2D_SIZE_U { width: *mw as u32, height: *mh as u32 }, Some(px.as_ptr().cast()), (*mw * 4) as u32, &props)? };
        let dw = mark_h * *mw as f32 / *mh as f32;
        let top = (BAND - mark_h) / 2.0;
        unsafe { rt.DrawBitmap(&bitmap, Some(&rect(24.0, top, 24.0 + dw, top + mark_h)), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None) };
        name_x = 24.0 + dw + 14.0;
    }
    pen.text("NOVIDEO", name_x, (BAND - 30.0) / 2.0 - 2.0, 300.0, BAHNSCHRIFT, 26.0, DWRITE_FONT_WEIGHT_BOLD, WHITE, DWRITE_WORD_WRAPPING_NO_WRAP)?;
    let format = writes.format(BAHNSCHRIFT, 12.0, DWRITE_FONT_WEIGHT_SEMI_LIGHT, DWRITE_WORD_WRAPPING_NO_WRAP)?;
    unsafe { format.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_TRAILING)? };
    let (layout, lh) = writes.laid(&t::WINDOW.t().to_uppercase(), &format, 300.0)?;
    let brush = unsafe { rt.CreateSolidColorBrush(&color(DIM, 1.0), None)? };
    unsafe { rt.DrawTextLayout(Vector2 { X: W - 28.0 - 300.0, Y: (BAND - lh) / 2.0 }, &layout, &brush, D2D1_DRAW_TEXT_OPTIONS_NONE) };
    pen.fill(rect(0.0, BAND, W, BAND + RULE), GREEN, 1.0)?;
    // The steps, down the left.
    pen.fill(rect(0.0, BAND + RULE, SIDE, H), PANEL, 1.0)?;
    let step = state.step();
    let failed = matches!(state.page, Page::Failed { .. });
    for (i, name) in [t::STEP_CHECK, t::STEP_DOWNLOAD, t::STEP_TRACE, t::STEP_STAGE, t::STEP_FINISH].into_iter().enumerate() {
        let y = BAND + RULE + 34.0 + i as f32 * 42.0;
        let (rgb, weight) = if i == step {
            pen.fill(rect(0.0, y - 2.0, 4.0, y + 24.0), if failed { 0xD83B01 } else { GREEN }, 1.0)?;
            (WHITE, DWRITE_FONT_WEIGHT_SEMI_BOLD)
        } else if i < step {
            // A tick.
            pen.line((24.0, y + 11.0), (28.5, y + 16.0), GREEN, 2.2)?;
            pen.line((28.5, y + 16.0), (36.0, y + 6.0), GREEN, 2.2)?;
            (DIM, DWRITE_FONT_WEIGHT_NORMAL)
        } else {
            (FAINT, DWRITE_FONT_WEIGHT_NORMAL)
        };
        pen.text(name.t(), 48.0, y, SIDE - 56.0, SEGOE, 14.0, weight, rgb, DWRITE_WORD_WRAPPING_WRAP)?;
    }
    // The headline, always: what it's doing now (what it's for, while it asks; the download, the trace, done), and that it's
    // air-cooled.
    let headline = match &state.page {
        Page::Ask | Page::Failed { traced: false, .. } => t::HEADLINE.t(),
        Page::Download { .. } => t::HEADLINE_DOWNLOAD.t(),
        Page::Trace { .. } | Page::Failed { traced: true, .. } => t::TRACING.t(),
        Page::Musical { .. } => t::STAGE_TITLE.t(),
        Page::Done { .. } => t::DONE_TITLE.t(),
    };
    let mut y = BAND + RULE + 26.0;
    y += pen.text(headline, LEFT, y, WIDE, BAHNSCHRIFT, 24.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, WHITE, DWRITE_WORD_WRAPPING_WRAP)?;
    y += 2.0 + pen.text(t::SUBTITLE.t(), LEFT, y + 2.0, WIDE, SEGOE, 9.0, DWRITE_FONT_WEIGHT_NORMAL, DIM, DWRITE_WORD_WRAPPING_WRAP)?;
    y += 20.0;
    let body = |y: f32, text: &str, rgb: u32| pen.text(text, LEFT, y, WIDE, SEGOE, 12.0, DWRITE_FONT_WEIGHT_NORMAL, rgb, DWRITE_WORD_WRAPPING_WRAP);
    let title = |y: f32, text: &str| pen.text(text, LEFT, y, WIDE, BAHNSCHRIFT, 16.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, WHITE, DWRITE_WORD_WRAPPING_WRAP);
    let bar = |y: f32, part: f64| -> windows::core::Result<()> {
        let part = part.clamp(0.0, 1.0) as f32;
        pen.fill(rect(LEFT, y, LEFT + WIDE, y + 8.0), TRACK, 1.0)?;
        let end = LEFT + WIDE * part;
        pen.fill(rect(LEFT, y, end, y + 8.0), GREEN, 1.0)?;
        // A light running along what's filled, as an installer's bar has.
        if part > 0.0 && part < 1.0 {
            let at = LEFT + (end - LEFT + 80.0) * sheen - 80.0;
            let (l, r) = (at.max(LEFT), (at + 80.0).min(end));
            if r > l {
                pen.fill(rect(l, y, r, y + 8.0), GREEN_LIT, 0.55)?;
            }
        }
        Ok(())
    };
    // The views of it being traced, captioned, side by side: how tall they came out.
    let views = |y: f32| -> windows::core::Result<f32> {
        let s = VIEW_S;
        let caption = |x: f32, wide: f32, text: &str| pen.text(text, x, y, wide, SEGOE, 10.0, DWRITE_FONT_WEIGHT_NORMAL, DIM, DWRITE_WORD_WRAPPING_NO_WRAP);
        let ch = caption(LEFT, VIEW_ROOM.0, t::VIEW_ROOM.t())?.max(caption(LEFT + VIEW_ROOM.0 + VIEW_GAP, VIEW_PHOTO.0, t::VIEW_PHOTO.t())?) + 4.0;
        let props = D2D1_BITMAP_PROPERTIES { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96.0, dpiY: 96.0 };
        let mut at = [D2D_RECT_F::default(); 2];
        for (i, (px, w, h, x, (vw, vh))) in [(&state.cube, 4 * s, 3 * s, LEFT, VIEW_ROOM), (&state.photo, VIEW_PW, VIEW_PH, LEFT + VIEW_ROOM.0 + VIEW_GAP, VIEW_PHOTO)].into_iter().enumerate() {
            let bitmap = unsafe { rt.CreateBitmap(D2D_SIZE_U { width: w as u32, height: h as u32 }, Some(px.as_ptr().cast()), (w * 4) as u32, &props)? };
            at[i] = rect(x, y + ch, x + vw, y + ch + vh);
            unsafe { rt.DrawBitmap(&bitmap, Some(&at[i]), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None) };
        }
        state.views_at.set(at);
        Ok(ch + VIEW_ROOM.1.max(VIEW_PHOTO.1))
    };
    // Another maker's card is given `WATCHED_FOR` and no more, and it's said, loud: what it's for, and how long it's had (`secs`;
    // none once it's done). How tall it came out.
    let limited = |y: f32, secs: Option<f64>| -> windows::core::Result<f32> {
        let limit = pms::novideo::WATCHED_FOR.as_secs();
        let h = 48.0;
        pen.fill(rect(LEFT, y, LEFT + WIDE, y + h), AMBER_DARK, 1.0)?;
        pen.fill(rect(LEFT, y, LEFT + 4.0, y + h), AMBER, 1.0)?;
        let head = if secs.is_some() { t::LIMITED.with(&[("secs", &limit)]) } else { t::LIMITED_DONE.with(&[("secs", &limit)]) };
        pen.text(&head, LEFT + 16.0, y + 6.0, WIDE - 130.0, BAHNSCHRIFT, 15.0, DWRITE_FONT_WEIGHT_BOLD, AMBER, DWRITE_WORD_WRAPPING_NO_WRAP)?;
        pen.text(t::LIMITED_WHY.t(), LEFT + 16.0, y + 26.0, WIDE - 30.0, SEGOE, 11.0, DWRITE_FONT_WEIGHT_NORMAL, WHITE, DWRITE_WORD_WRAPPING_NO_WRAP)?;
        if let Some(secs) = secs {
            let elapsed = clock((secs.min(limit as f64) * 1000.0) as u64);
            let said = t::LIMITED_CLOCK.with(&[("elapsed", &elapsed), ("limit", &clock(limit * 1000))]);
            pen.figures_right(&said, &elapsed, LEFT + WIDE - 12.0, y + 7.0, 14.0, DWRITE_FONT_WEIGHT_BOLD, AMBER)?;
        }
        Ok(h)
    };
    // Three numbers, big, each over what it is, in columns: how tall they came out.
    let heroes = |y: f32, numbers: [(String, &str); 3]| -> windows::core::Result<f32> {
        let column = WIDE / 3.0;
        let mut tall = 0f32;
        for (i, (number, what)) in numbers.iter().enumerate() {
            let x = LEFT + column * i as f32;
            let h = pen.text(number, x, y, column - 8.0, BAHNSCHRIFT, 30.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, WHITE, DWRITE_WORD_WRAPPING_NO_WRAP)?;
            tall = tall.max(h - 4.0 + pen.text(what, x, y + h - 4.0, column - 8.0, SEGOE, 11.0, DWRITE_FONT_WEIGHT_NORMAL, DIM, DWRITE_WORD_WRAPPING_NO_WRAP)?);
        }
        Ok(tall)
    };
    // The card and the processor racing, each its name, its rays a second, and how far it's got of the card's rounds (the card's
    // `card_part`): how tall they came out.
    let racers = |y: f32, r: &Raced, card_part: f64| -> windows::core::Result<f32> {
        let secs = (r.ms as f64 / 1000.0).max(0.001);
        let name = match &state.on {
            On::Card { name, .. } => name.clone(),
            On::Processor(_) => String::new(),
        };
        let lanes = [(name, r.card as f64 / secs, card_part, GREEN), (t::RACER_CPU.with(&[("threads", &r.threads)]), r.cpu as f64 / secs, rounds_of(r.texels, r.pixels) / state.rounds() as f64, 0x8A8A8A)];
        let mut at = y;
        for (i, (who, rate, part, rgb)) in lanes.into_iter().enumerate() {
            pen.text(&who, LEFT, at, WIDE - 170.0, SEGOE, 11.5, DWRITE_FONT_WEIGHT_SEMI_BOLD, WHITE, DWRITE_WORD_WRAPPING_NO_WRAP)?;
            let millions = format!("{:.1}", rate / 1e6);
            pen.figures_right(&t::RACER_RATE.with(&[("rate", &millions)]), &millions, LEFT + WIDE, at + 1.0, 11.0, DWRITE_FONT_WEIGHT_NORMAL, TEXT)?;
            pen.fill(rect(LEFT, at + 19.0, LEFT + WIDE, at + 24.0), TRACK, 1.0)?;
            pen.fill(rect(LEFT, at + 19.0, LEFT + WIDE * part.clamp(0.0, 1.0) as f32, at + 24.0), rgb, 1.0)?;
            at += 29.0;
            // The card's: what its driver says, and on the right its ray tracing cores, proved.
            if i == 0 {
                let said = gpu_said(state);
                let proved = state.cores_times().map(|(times, _)| t::CORES_PROVEN.with(&[("times", &times)]));
                if !said.is_empty() {
                    pen.text(&said, LEFT, at - 1.0, WIDE - 230.0, SEGOE, 9.5, DWRITE_FONT_WEIGHT_NORMAL, DIM, DWRITE_WORD_WRAPPING_NO_WRAP)?;
                }
                if let Some(proved) = &proved {
                    pen.text_right(proved, LEFT + WIDE, at - 1.0, BAHNSCHRIFT, 10.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, GREEN)?;
                }
                if !said.is_empty() || proved.is_some() {
                    at += 16.0;
                }
            }
        }
        Ok(at - y)
    };
    // The race, done: how many times faster the card was, big, and a magazine's bar chart of it, in WangMarks (the card's
    // millions of rays a second, and the processor's), down to the foot.
    let chart = |y: f32, r: &Raced| -> windows::core::Result<()> {
        let secs = r.ms as f64 / 1000.0;
        let (card, cpu) = (r.card as f64 / secs / 1e6, r.cpu as f64 / secs / 1e6);
        let won = card > cpu;
        let times = card / cpu;
        let times = if times >= 10.0 { format!("{times:.0}") } else { format!("{times:.1}") };
        // The words, on the left.
        let lw = 206.0;
        let mut at = y - 8.0;
        at += pen.text(&t::RACE_TIMES.with(&[("times", &times)]), LEFT, at, lw, BAHNSCHRIFT, 50.0, DWRITE_FONT_WEIGHT_BOLD, GREEN, DWRITE_WORD_WRAPPING_NO_WRAP)? - 8.0;
        at += pen.text(if won { t::RACE_FASTER.t() } else { t::RACE_SLOWER.t() }, LEFT, at, lw, BAHNSCHRIFT, 15.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, WHITE, DWRITE_WORD_WRAPPING_WRAP)? + 4.0;
        let cpu_rounds = format!("{:.1}", rounds_of(r.texels, r.pixels));
        at += pen.text(&t::RACE_SAYS.with(&[("time", &clock(r.ms)), ("rounds", &state.rounds()), ("cpu_rounds", &cpu_rounds)]), LEFT, at, lw, SEGOE, 10.0, DWRITE_FONT_WEIGHT_NORMAL, DIM, DWRITE_WORD_WRAPPING_WRAP)? + 4.0;
        // Won, its WangMarks; lost, what's to be done about it.
        let last = if won { t::RACE_MARKS.with(&[("marks", &format!("{card:.0}"))]) } else { t::RACE_LOST.t().to_string() };
        pen.text(&last, LEFT, at, lw, SEGOE, 11.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, GREEN, DWRITE_WORD_WRAPPING_WRAP)?;
        // The chart, on the right: its lines every so many WangMarks, the processor's bar, then the card's, towering.
        let (x0, x1) = (LEFT + lw + 58.0, LEFT + WIDE);
        let (top, foot) = (y + 18.0, H - FOOT - 34.0);
        let top_value = card.max(cpu);
        let step = [1.0, 2.0, 5.0, 10.0, 20.0, 25.0, 50.0, 100.0, 200.0, 250.0, 500.0, 1000.0, 2000.0, 5000.0].into_iter().find(|s| top_value / s <= 5.0).unwrap_or(10_000.0);
        let most = (top_value / step).ceil().max(1.0) * step;
        let height = |v: f64| foot - (foot - top) * (v / most) as f32;
        let mut v = 0.0;
        while v <= most + 0.5 {
            let ly = height(v);
            pen.line((x0, ly), (x1, ly), LINE, 1.0)?;
            pen.text_right(&format!("{v:.0}"), x0 - 5.0, ly - 7.0, SEGOE, 9.0, DWRITE_FONT_WEIGHT_NORMAL, FAINT)?;
            v += step;
        }
        // Its name, up the side, as the magazine's was.
        let (ax, ay) = (x0 - 44.0, (top + foot) / 2.0);
        unsafe { rt.SetTransform(&Matrix3x2::rotation_around(-90.0, Vector2 { X: ax, Y: ay })) };
        pen.centred(t::WANGMARKS.t(), rect(ax - 60.0, ay - 9.0, ax + 60.0, ay + 9.0), BAHNSCHRIFT, 13.0, DWRITE_FONT_WEIGHT_BOLD, GREEN)?;
        unsafe { rt.SetTransform(&Matrix3x2::identity()) };
        let slot = (x1 - x0) / 2.0;
        let name = match &state.on {
            On::Card { name, nvidia: true, .. } => name.trim_start_matches("NVIDIA ").to_string(),
            _ => String::new(),
        };
        for (i, (value, who, rgb)) in [(cpu, t::RACE_CPU.t().to_string(), 0x5A5A5A), (card, name, GREEN)].into_iter().enumerate() {
            let mid = x0 + slot * (i as f32 + 0.5);
            let (l, r) = (mid - 22.0, mid + 22.0);
            let bt = height(value).min(foot - 1.0);
            pen.fill(rect(l, bt, r, foot), rgb, 1.0)?;
            pen.centred(&format!("{value:.1}"), rect(mid - 40.0, bt - 17.0, mid + 40.0, bt - 2.0), MONO, 12.0, DWRITE_FONT_WEIGHT_BOLD, WHITE)?;
            pen.text(&who, mid - slot / 2.0 + 4.0, foot + 4.0, slot - 8.0, SEGOE, 9.5, DWRITE_FONT_WEIGHT_NORMAL, DIM, DWRITE_WORD_WRAPPING_WRAP).map(|_| ())?;
        }
        // "Wow!", tilted, as the magazine had it: over the shorter bar, where there's room for it.
        let (wx, wy) = (x0 + slot * if won { 0.5 } else { 1.5 }, top + 10.0);
        unsafe { rt.SetTransform(&Matrix3x2::rotation_around(-8.0, Vector2 { X: wx, Y: wy })) };
        pen.centred(t::WOW.t(), rect(wx - 70.0, wy - 18.0, wx + 70.0, wy + 18.0), SCRIPT, 22.0, DWRITE_FONT_WEIGHT_BOLD, GREEN_LIT)?;
        unsafe { rt.SetTransform(&Matrix3x2::identity()) };
        Ok(())
    };
    match &state.page {
        Page::Ask => {
            y += body(y, t::INTRO.t(), TEXT)? + 16.0;
            let kb = pms::novideo::LENA_BYTES / 1024;
            let rows = [(t::WEBSITE.t(), pms::novideo::LENA_PAGE.to_string()), (t::FILE.t(), pms::novideo::LENA_URL.to_string()), (t::SIZE.t(), t::SIZE_VALUE.with(&[("size", &kb)])), (t::CHECKED.t(), pms::novideo::LENA_SHA256.to_string()), (t::KEPT.t(), state.kept.clone())];
            for (label, value) in rows {
                pen.text(label, LEFT, y, 92.0, SEGOE, 11.0, DWRITE_FONT_WEIGHT_NORMAL, DIM, DWRITE_WORD_WRAPPING_WRAP)?;
                y += pen.text(&value, LEFT + 96.0, y, WIDE - 96.0, SEGOE, 11.0, DWRITE_FONT_WEIGHT_NORMAL, WHITE, DWRITE_WORD_WRAPPING_CHARACTER)? + 7.0;
            }
            let format = writes.format(SEGOE, 9.0, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_WORD_WRAPPING_WRAP)?;
            let (layout, h) = writes.laid(t::CREDIT.t(), &format, WIDE)?;
            let brush = unsafe { rt.CreateSolidColorBrush(&color(DIM, 1.0), None)? };
            unsafe { rt.DrawTextLayout(Vector2 { X: LEFT, Y: (H - FOOT - 12.0 - h).max(y + 6.0) }, &layout, &brush, D2D1_DRAW_TEXT_OPTIONS_NONE) };
        }
        Page::Download { got, of, checking } => {
            let host = pms::novideo::LENA_URL.split("//").nth(1).and_then(|r| r.split('/').next()).unwrap_or("");
            let what = if *checking { t::CHECKING.t().to_string() } else { t::DOWNLOADING.with(&[("file", &pms::novideo::LENA_NAME), ("host", &host)]) };
            y += title(y, &what)? + 14.0;
            let part = if *of > 0 { *got as f64 / *of as f64 } else { 0.0 };
            bar(y, part)?;
            y += 20.0;
            body(y, &t::DOWNLOADED.with(&[("got", &grouped(got / 1024)), ("of", &grouped(of / 1024)), ("percent", &format!("{:.0}", part * 100.0))]), TEXT)?;
        }
        Page::Trace { photons, texels, rays, ms, pixels } => {
            use pms::novideo as nv;
            // In rounds (pms-livinginabox's `ROUNDS` of them, or `CARD_ROUNDS` on the graphics card). On the processor, more for as
            // long as `WATCHED_FOR` says; racing it, the card's rounds and no more; another maker's card, its rounds or
            // `WATCHED_FOR`, whichever's first. Each a look more at every texel of the room, then paths more through every pixel of
            // the photograph; the texels and pixels are every round's.
            let rounds = state.rounds();
            let (cube_rounds, photo_rounds) = (texels / nv::TEXELS, pixels / nv::PHOTO_PIXELS);
            let worked = state.worked(*photons, *texels, *pixels);
            let (from_ms, from_rays) = state.trace_from.unwrap_or((*ms, *rays));
            let secs = (ms.saturating_sub(from_ms)) as f64 / 1000.0;
            let limit = nv::WATCHED_FOR.as_secs_f64();
            let least = if matches!(state.on, On::Processor(_)) { limit } else { 0.0 };
            if state.limited() {
                y += limited(y, Some(secs))? + 12.0;
            }
            let part = if least > 0.0 { worked.min(secs / least) } else if state.limited() { worked.max(secs / limit) } else { worked };
            bar(y, part)?;
            y += 22.0;
            y += views(y)? + 16.0;
            let rate = if secs > 0.2 { (rays - from_rays.min(*rays)) as f64 / secs } else { 0.0 };
            let photographing = *texels > 0 && cube_rounds > photo_rounds && texels % nv::TEXELS == 0;
            let third = if photographing { (grouped(photo_rounds * nv::PHOTO_PATHS_A_ROUND as u64), t::STAT_PATHS.t()) } else { (grouped(cube_rounds * nv::PATHS_A_LOOK as u64), t::STAT_SAMPLES.t()) };
            // Firing photons, there's no rate yet: how many are fired.
            let first = if *texels == 0 { (figures(*photons as f64), t::STAT_PHOTONS.t()) } else { (figures(rate), t::STAT_RATE.t()) };
            y += heroes(y, [first, (figures(*rays as f64), t::STAT_RAYS.t()), third])? + 14.0;
            // Who's racing whom; or what it's tracing on.
            match state.race.filter(|_| state.racing()) {
                Some(r) => y += racers(y, &r, rounds_of(*texels, *pixels) / rounds as f64)? + 2.0,
                None => y += pen.text(&t::TRACING_ON.with(&[("on", &state.on_said())]), LEFT, y, WIDE, SEGOE, 12.0, DWRITE_FONT_WEIGHT_NORMAL, TEXT, DWRITE_WORD_WRAPPING_WRAP)? + 8.0,
            }
            // What it's at, and the time: whichever's further off of its rounds, at the rate it's going, or its time.
            let to_work = if worked > 0.02 { secs * (1.0 - worked) / worked } else { f64::NAN };
            let to_go = if state.limited() { to_work.min(limit - secs) } else { to_work.max(least - secs) };
            let left = if to_work.is_nan() { "…".into() } else { clock((to_go.max(0.0) * 1000.0) as u64) };
            // A round past those it needs (time to spare, with the window up) is an extra one.
            let round = if photographing { photo_rounds + 1 } else { cube_rounds + 1 };
            let (photo_text, room_text) = if round as usize > rounds { (t::DOING_PHOTO_EXTRA, t::DOING_ROOM_EXTRA) } else { (t::DOING_PHOTO, t::DOING_ROOM) };
            let doing = if photographing {
                photo_text.with(&[("round", &round), ("rounds", &rounds)])
            } else if *texels == 0 {
                t::DOING_CAUSTICS.with(&[("done", &short(*photons as f64)), ("all", &short(nv::PHOTONS as f64))])
            } else {
                let face = ((texels % nv::TEXELS / (nv::SIZE_ACROSS * nv::SIZE_ACROSS) as u64) as usize).min(5);
                let faces = [t::FACE_0, t::FACE_1, t::FACE_2, t::FACE_3, t::FACE_4, t::FACE_5];
                room_text.with(&[("round", &round), ("rounds", &rounds), ("face", &faces[face].t())])
            };
            pen.text(&t::DOING.with(&[("doing", &doing), ("elapsed", &clock((secs * 1000.0) as u64)), ("left", &left)]), LEFT, y, WIDE, SEGOE, 10.5, DWRITE_FONT_WEIGHT_NORMAL, DIM, DWRITE_WORD_WRAPPING_WRAP)?;
        }
        Page::Musical { job } => {
            let job = usize::from(*job).min(1);
            let doing = if job == 0 { t::STAGE_DOING.with(&[("probes", &pms::novideo::STAGE_PROBES)]) } else { t::ARENA_DOING.t().to_string() };
            y += title(y, &doing)? + 16.0;
            // Each job's bar, captioned, and how far it's got; the one being made the brighter.
            for (k, name) in [t::BAR_STAGE, t::BAR_ARENA].into_iter().enumerate() {
                let b = state.baking[k];
                let part = if b.of > 0 { b.done as f64 / b.of as f64 } else { 0.0 };
                let rgb = if k == job { WHITE } else { DIM };
                pen.text(name.t(), LEFT, y, WIDE - 80.0, SEGOE, 11.5, DWRITE_FONT_WEIGHT_SEMI_BOLD, rgb, DWRITE_WORD_WRAPPING_NO_WRAP)?;
                let percent = format!("{:.0}", (part * 100.0).min(100.0));
                pen.figures_right(&t::PERCENT.with(&[("percent", &percent)]), &percent, LEFT + WIDE, y + 1.0, 11.0, DWRITE_FONT_WEIGHT_NORMAL, TEXT)?;
                y += 20.0;
                bar(y, part)?;
                y += 24.0;
            }
            y += 6.0;
            let b = state.baking[job];
            let ms = b.ms.saturating_sub(b.from);
            let secs = ms as f64 / 1000.0;
            let rate = if secs > 0.05 { b.rays as f64 / secs } else { 0.0 };
            y += heroes(y, [(figures(rate), t::STAT_RATE.t()), (figures(b.rays as f64), t::STAT_RAYS.t()), (short_time(ms), t::STAT_SO_FAR.t())])? + 14.0;
            if state.baking_on.is_some() {
                pen.text(&t::TRACING_ON.with(&[("on", &state.baking_on_said())]), LEFT, y, WIDE, SEGOE, 12.0, DWRITE_FONT_WEIGHT_NORMAL, TEXT, DWRITE_WORD_WRAPPING_WRAP)?;
            }
        }
        Page::Done { ms, rays } => {
            if state.limited() {
                y += limited(y, None)? + 10.0;
            }
            let mut said = t::DONE_BODY.with(&[("time", &clock(*ms)), ("on", &state.on_said())]);
            if let Some((times, teapot)) = state.cores_times() {
                said = format!("{said} {}", t::CORES_DONE.with(&[("times", &times), ("teapot", &teapot)]));
            }
            let [stage, arena] = state.baking;
            if stage.made() && arena.made() {
                let took = |b: Baking| short_time(b.ms.saturating_sub(b.from));
                said = format!("{said} {}", t::STAGE_DONE.with(&[("stage", &took(stage)), ("arena", &took(arena)), ("on", &state.baking_on_said())]));
            }
            y += body(y, &said, TEXT)? + 14.0;
            y += views(y)? + 16.0;
            match state.race.filter(|r| state.racing() && r.ms > 0 && r.cpu > 0 && r.card > 0) {
                Some(r) => chart(y, &r)?,
                None => {
                    let (from_ms, from_rays) = state.trace_from.unwrap_or((0, 0));
                    let secs = (ms.saturating_sub(from_ms)) as f64 / 1000.0;
                    let rate = if secs > 0.2 { rays.saturating_sub(from_rays) as f64 / secs } else { 0.0 };
                    heroes(y, [(clock(ms.saturating_sub(from_ms)), t::STAT_TIME.t()), (figures(*rays as f64), t::STAT_RAYS.t()), (figures(rate), t::STAT_RATE.t())])?;
                }
            }
        }
        Page::Failed { why, .. } => {
            y += title(y, t::FAILED_TITLE.t())? + 14.0;
            body(y, &t::FAILED_BODY.with(&[("why", why)]), TEXT)?;
        }
    }
    // The foot, and its buttons.
    pen.fill(rect(SIDE, H - FOOT, W, H), FOOTING, 1.0)?;
    pen.fill(rect(SIDE, H - FOOT, W, H - FOOT + 1.0), LINE, 1.0)?;
    let armed = state.armed();
    for (b, r) in state.button_rects() {
        let green = !matches!(b, Button::No | Button::Close) || (b == Button::Close && matches!(state.page, Page::Done { .. }));
        let lit = armed && state.hover == Some(b);
        let down = armed && state.pressed == Some(b) && lit;
        let (fill, ink) = match (green, down, lit) {
            (true, true, _) => (GREEN_DOWN, BLACK),
            (true, false, true) => (GREEN_LIT, BLACK),
            (true, false, false) => (GREEN, BLACK),
            (false, true, _) => (0x2E2E2E, WHITE),
            (false, false, true) => (0x4A4A4A, WHITE),
            (false, false, false) => (GRAY_BUTTON, WHITE),
        };
        let a = if armed { 1.0 } else { 0.35 };
        pen.fill(r, fill, a)?;
        let label = match b {
            Button::Yes(_) => t::YES.t(),
            Button::No => t::NO.t(),
            Button::Retry => t::RETRY.t(),
            Button::Close => t::CLOSE.t(),
        };
        pen.centred(label, r, BAHNSCHRIFT, 13.0, DWRITE_FONT_WEIGHT_BOLD, if armed { ink } else { 0x777777 })?;
    }
    Ok(())
}

// --- The window ----------------------------------------------------------------------------------------------------------------

struct Window {
    hwnd: HWND,
    state: State,
    writes: Writes,
    factory: ID2D1Factory,
    target: Option<ID2D1HwndRenderTarget>,
    /// What the daemon's said and the window hasn't taken in yet.
    heard: Arc<Mutex<VecDeque<String>>>,
    /// When it opened, and whether it's had the foreground yet.
    opened: Instant,
    fronted: bool,
    tracking: bool,
    /// A view shown at its size, a pixel of it to a pixel of the screen, if one's been clicked.
    zoom: Option<Zoom>,
    /// NVIDIA's driver, once it's been looked for (None inside: there's none), and when it was last asked.
    nvml: Option<Option<crate::nvml::Nvml>>,
    asked_gpu: Option<Instant>,
}

/// A view at its size, in a window of its own, no bigger than `ZOOM_MOST`: where the pointer is in it says which part's shown.
struct Zoom {
    hwnd: HWND,
    /// 0 the room's, 1 the photograph's.
    view: usize,
    target: Option<ID2D1HwndRenderTarget>,
    /// The pointer, in its pixels.
    pointer: (i32, i32),
    /// The view as it was last made (BGRA, its size), and from how many rows.
    made: Vec<u8>,
    generation: u64,
}

/// The most a view's window is across and down, in pixels: past that, it's panned.
const ZOOM_MOST: (i32, i32) = (640, 480);
/// How often the driver's asked about the card while it races.
const GPU_EVERY: Duration = Duration::from_millis(500);

thread_local! {
    static WINDOW: std::cell::RefCell<Option<Window>> = const { std::cell::RefCell::new(None) };
}

const TIMER_FRONT: usize = 1;
const TIMER_TICK: usize = 2;

/// `pms-gui --novideo`: the window, till it's closed. `language`, the code the daemon speaks; `here`, Lena's on disk already, so
/// there's nothing to ask (the daemon traces from her at once).
pub fn run(language: Option<&str>, here: bool) -> i32 {
    if let Some(index) = language.and_then(pms::lang::find) {
        pms::lang::set(index);
    }
    match open(here) {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("NOVIDEO: {e}");
            1
        }
    }
}

fn open(here: bool) -> windows::core::Result<()> {
    let instance = unsafe { GetModuleHandleW(None)? };
    let class = w!("PimpMyShellNovideo");
    let wc = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(proc),
        hInstance: instance.into(),
        hCursor: unsafe { LoadCursorW(None, IDC_ARROW)? },
        hIcon: unsafe { LoadIconW(Some(instance.into()), PCWSTR(1 as _)) }.unwrap_or_default(),
        lpszClassName: class,
        ..Default::default()
    };
    unsafe { RegisterClassExW(&wc) };
    let zoom_class = WNDCLASSEXW { lpfnWndProc: Some(zoom_proc), lpszClassName: ZOOM_CLASS, hCursor: unsafe { LoadCursorW(None, IDC_SIZEALL)? }, ..wc };
    unsafe { RegisterClassExW(&zoom_class) };
    // On the screen the pointer's on, in the middle of what's free of it, at that screen's scale.
    let mut cursor = POINT::default();
    let _ = unsafe { GetCursorPos(&mut cursor) };
    let monitor = unsafe { MonitorFromPoint(cursor, MONITOR_DEFAULTTOPRIMARY) };
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    let _ = unsafe { GetMonitorInfoW(monitor, &mut info) };
    let (mut dx, mut dy) = (96u32, 96u32);
    let _ = unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dx, &mut dy) };
    let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
    let mut r = RECT { left: 0, top: 0, right: (W * dx as f32 / 96.0).round() as i32, bottom: (H * dx as f32 / 96.0).round() as i32 };
    let _ = unsafe { AdjustWindowRectExForDpi(&mut r, style, false, WINDOW_EX_STYLE(0), dx) };
    let (ww, wh) = (r.right - r.left, r.bottom - r.top);
    let work = info.rcWork;
    let (x, y) = (work.left + (work.right - work.left - ww) / 2, work.top + (work.bottom - work.top - wh) / 2);
    let title = HSTRING::from(t::WINDOW.t());
    let hwnd = unsafe { CreateWindowExW(WINDOW_EX_STYLE(0), class, &title, style, x, y, ww, wh, None, None, Some(instance.into()), None)? };
    let dark = BOOL(1);
    let _ = unsafe { DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, (&raw const dark).cast(), size_of::<BOOL>() as u32) };
    let heard = Arc::new(Mutex::new(VecDeque::new()));
    let mut state = State::new();
    if here {
        state.page = Page::Download { got: pms::novideo::LENA_BYTES, of: pms::novideo::LENA_BYTES, checking: true };
    }
    let mark_px = (46.0 * dx as f32 / 96.0).round() as usize;
    let (mw, px) = pms::novideo::mark(mark_px);
    state.mark = Some((mw, mark_px, px));
    let window = Window { hwnd, state, writes: Writes::new()?, factory: unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)? }, target: None, heard: heard.clone(), opened: Instant::now(), fronted: false, tracking: false, zoom: None, nvml: None, asked_gpu: None };
    WINDOW.with_borrow_mut(|w| *w = Some(window));
    // What the daemon says, as it says it.
    let to = hwnd.0 as isize;
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines() {
            let Ok(line) = line else { break };
            heard.lock().unwrap_or_else(PoisonError::into_inner).push_back(line);
            let _ = unsafe { PostMessageW(Some(HWND(to as _)), WM_APP, WPARAM(0), LPARAM(0)) };
        }
    });
    unsafe {
        // In an instrumented build (PGO training, which shows it while you may be working), shown without taking the foreground.
        let _ = ShowWindow(hwnd, if cfg!(pms_pgo) { SW_SHOWNOACTIVATE } else { SW_SHOWNORMAL });
        SetTimer(Some(hwnd), TIMER_FRONT, FRONT_EVERY, None);
        SetTimer(Some(hwnd), TIMER_TICK, 33, None);
    }
    front(hwnd);
    let mut msg = MSG::default();
    while unsafe { GetMessageW(&mut msg, None, 0, 0) }.as_bool() {
        // Not translated: no key ever becomes a character here.
        unsafe { DispatchMessageW(&msg) };
    }
    Ok(())
}

/// The windows the taskbar and the shell's own surfaces have: while one of them has the foreground, it isn't taken (the
/// Win+number crash), and Explorer's threads are never joined to take it.
const SHELL_CLASSES: [&str; 9] = ["Shell_TrayWnd", "Shell_SecondaryTrayWnd", "TaskListThumbnailWnd", "XamlExplorerHostIslandWindow", "Windows.UI.Core.CoreWindow", "ForegroundStaging", "MultitaskingViewFrame", "TaskSwitcherWnd", "NotifyIconOverflowWindow"];

/// Takes the foreground, if it can now: whether it has it. An instrumented build (PGO training) never takes it, and is done.
fn front(hwnd: HWND) -> bool {
    if cfg!(pms_pgo) {
        return true;
    }
    unsafe {
        let fg = GetForegroundWindow();
        if fg == hwnd {
            return true;
        }
        let mut buf = [0u16; 64];
        let n = GetClassNameW(fg, &mut buf) as usize;
        let class = String::from_utf16_lossy(&buf[..n.min(buf.len())]);
        if SHELL_CLASSES.contains(&class.as_str()) {
            return false;
        }
        // Joined to the thread that has the foreground, for a moment, Windows lets it be taken: not Explorer's, though (its
        // desktop's), which is left alone.
        let mut pid = 0u32;
        let theirs = if fg.0.is_null() { 0 } else { GetWindowThreadProcessId(fg, Some(&mut pid)) };
        let explorer = pid != 0 && is_explorer(pid);
        let me = GetCurrentThreadId();
        let joined = theirs != 0 && theirs != me && !explorer && AttachThreadInput(me, theirs, true).as_bool();
        let _ = SetForegroundWindow(hwnd);
        let _ = BringWindowToTop(hwnd);
        let _ = SetFocus(Some(hwnd));
        if joined {
            let _ = AttachThreadInput(me, theirs, false);
        }
        GetForegroundWindow() == hwnd
    }
}

/// Whether process `pid` is Explorer.
fn is_explorer(pid: u32) -> bool {
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW};
    let Ok(h) = (unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }) else { return false };
    let mut buf = [0u16; 520];
    let mut n = buf.len() as u32;
    let ok = unsafe { QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, windows::core::PWSTR(buf.as_mut_ptr()), &mut n) }.is_ok();
    let _ = unsafe { windows::Win32::Foundation::CloseHandle(h) };
    ok && String::from_utf16_lossy(&buf[..n as usize]).to_lowercase().ends_with("\\explorer.exe")
}

/// An answer, to the daemon.
fn answer(line: &str) {
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{line}");
    let _ = out.flush();
}

fn with_window<R>(f: impl FnOnce(&mut Window) -> R) -> Option<R> {
    WINDOW.with_borrow_mut(|w| w.as_mut().map(f))
}

fn paint(win: &mut Window) {
    let dpi = unsafe { GetDpiForWindow(win.hwnd) }.max(96) as f32;
    if win.target.is_none() {
        let mut r = RECT::default();
        let _ = unsafe { GetClientRect(win.hwnd, &mut r) };
        let props = D2D1_RENDER_TARGET_PROPERTIES { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: dpi, dpiY: dpi, ..Default::default() };
        let hwnd_props = D2D1_HWND_RENDER_TARGET_PROPERTIES { hwnd: win.hwnd, pixelSize: D2D_SIZE_U { width: (r.right - r.left) as u32, height: (r.bottom - r.top) as u32 }, presentOptions: D2D1_PRESENT_OPTIONS_NONE };
        win.target = unsafe { win.factory.CreateHwndRenderTarget(&props, &hwnd_props) }.ok();
    }
    let Some(target) = win.target.clone() else { return };
    let sheen = (win.opened.elapsed().as_secs_f32() / 1.6).fract();
    unsafe {
        target.BeginDraw();
        target.SetDpi(dpi, dpi);
    }
    let rt: ID2D1RenderTarget = target.clone().into();
    let drawn = draw(&rt, &win.writes, &win.state, sheen);
    let ended = unsafe { target.EndDraw(None, None) };
    if drawn.is_err() || ended.is_err() {
        // A device that's gone: made again next time.
        win.target = None;
    }
}

// --- A view at its size ------------------------------------------------------------------------------------------------------

const ZOOM_CLASS: PCWSTR = w!("PimpMyShellNovideoZoom");

/// How big view `view` is at its size (0 the room unfolded, four faces across and three down; 1 the photograph), in pixels.
fn view_size(view: usize) -> (usize, usize) {
    let s = pms::novideo::SIZE_ACROSS;
    if view == 0 { (4 * s, 3 * s) } else { (pms::novideo::PHOTO_W, pms::novideo::PHOTO_H) }
}

/// View `view`'s pixels at its size as the rows that have come make it (`NOT_YET` where none has; the room clear where there's
/// no face): BGRA, premultiplied, a row after another.
fn at_size(state: &State, view: usize) -> Vec<u8> {
    use pms::novideo as nv;
    let fs = nv::SIZE_ACROSS;
    let (w, h) = view_size(view);
    let bgra = |p: &[u8]| [p[2], p[1], p[0], 255];
    if view == 0 {
        let mut px = vec![0u8; w * h * 4];
        for face in 0..6 {
            for y in 0..fs {
                let got = state.got[face * fs + y];
                let row = &state.rows[(face * fs + y) * fs * 3..][..fs * 3];
                for x in 0..fs {
                    let (ux, uy) = nv::unfolded_at(face, x, y, fs);
                    px[(uy * w + ux) * 4..][..4].copy_from_slice(&if got { bgra(&row[x * 3..]) } else { NOT_YET });
                }
            }
        }
        px
    } else {
        let base = 6 * fs * fs * 3;
        (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).flat_map(|(x, y)| if state.got[6 * fs + y] { bgra(&state.rows[base + (y * w + x) * 3..]) } else { NOT_YET }).collect()
    }
}

/// View `view` shown at its size, a pixel of it to a pixel of the screen, in a window of its own over `owner` (in place of one
/// that's open): no bigger than `ZOOM_MOST`, and panned by the pointer where it's bigger than that.
fn zoom(owner: HWND, view: usize) {
    if let Some(old) = with_window(|w| w.zoom.take().map(|z| z.hwnd)).flatten() {
        let _ = unsafe { DestroyWindow(old) };
    }
    let (iw, ih) = view_size(view);
    let (cw, ch) = ((iw as i32).min(ZOOM_MOST.0), (ih as i32).min(ZOOM_MOST.1));
    let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU;
    let dpi = unsafe { GetDpiForWindow(owner) }.max(96);
    let mut r = RECT { left: 0, top: 0, right: cw, bottom: ch };
    let _ = unsafe { AdjustWindowRectExForDpi(&mut r, style, false, WINDOW_EX_STYLE(0), dpi) };
    let (ww, wh) = (r.right - r.left, r.bottom - r.top);
    let mut o = RECT::default();
    let _ = unsafe { GetWindowRect(owner, &mut o) };
    let (x, y) = (o.left + (o.right - o.left - ww) / 2, o.top + (o.bottom - o.top - wh) / 2);
    let name = if view == 0 { t::VIEW_ROOM.t() } else { t::VIEW_PHOTO.t() };
    let title = HSTRING::from(t::ZOOM_TITLE.with(&[("view", &name)]));
    let instance = unsafe { GetModuleHandleW(None) }.ok().map(Into::into);
    let Ok(hwnd) = (unsafe { CreateWindowExW(WINDOW_EX_STYLE(0), ZOOM_CLASS, &title, style, x, y, ww, wh, Some(owner), None, instance, None) }) else { return };
    let dark = BOOL(1);
    let _ = unsafe { DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, (&raw const dark).cast(), size_of::<BOOL>() as u32) };
    with_window(|w| w.zoom = Some(Zoom { hwnd, view, target: None, pointer: (cw / 2, ch / 2), made: Vec::new(), generation: u64::MAX }));
    let _ = unsafe { ShowWindow(hwnd, SW_SHOWNORMAL) };
}

/// Where along a side of `client` pixels the view's `image` pixels start, the pointer at `at`: panned the whole way across as it
/// goes across, if the view's bigger; in the middle, if not.
fn panned(at: i32, client: i32, image: i32) -> i32 {
    if image > client { (at.clamp(0, client - 1) as f32 / (client - 1).max(1) as f32 * (image - client) as f32).round() as i32 } else { -((client - image) / 2) }
}

fn paint_zoom(win: &mut Window) {
    let Some(z) = win.zoom.as_mut() else { return };
    let mut r = RECT::default();
    let _ = unsafe { GetClientRect(z.hwnd, &mut r) };
    let (cw, ch) = (r.right - r.left, r.bottom - r.top);
    if z.target.is_none() {
        // At 96 DPI, whatever the screen's: a pixel of it, a pixel of the view.
        let props = D2D1_RENDER_TARGET_PROPERTIES { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96.0, dpiY: 96.0, ..Default::default() };
        let hwnd_props = D2D1_HWND_RENDER_TARGET_PROPERTIES { hwnd: z.hwnd, pixelSize: D2D_SIZE_U { width: cw as u32, height: ch as u32 }, presentOptions: D2D1_PRESENT_OPTIONS_NONE };
        z.target = unsafe { win.factory.CreateHwndRenderTarget(&props, &hwnd_props) }.ok();
    }
    let Some(target) = z.target.clone() else { return };
    if z.generation != win.state.generation {
        z.made = at_size(&win.state, z.view);
        z.generation = win.state.generation;
    }
    let (iw, ih) = view_size(z.view);
    let (ox, oy) = (panned(z.pointer.0, cw, iw as i32), panned(z.pointer.1, ch, ih as i32));
    let drawn = (|| -> windows::core::Result<()> {
        unsafe {
            target.BeginDraw();
            target.SetDpi(96.0, 96.0);
            target.Clear(Some(&color(BACK, 1.0)));
            let props = D2D1_BITMAP_PROPERTIES { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96.0, dpiY: 96.0 };
            let bitmap = target.CreateBitmap(D2D_SIZE_U { width: iw as u32, height: ih as u32 }, Some(z.made.as_ptr().cast()), (iw * 4) as u32, &props)?;
            let at = rect(-ox as f32, -oy as f32, (iw as i32 - ox) as f32, (ih as i32 - oy) as f32);
            target.DrawBitmap(&bitmap, Some(&at), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR, None);
            target.EndDraw(None, None)
        }
    })();
    if drawn.is_err() {
        z.target = None;
    }
}

extern "system" fn zoom_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => {
            with_window(paint_zoom);
            let _ = unsafe { ValidateRect(Some(hwnd), None) };
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_MOUSEMOVE => {
            let at = ((lparam.0 & 0xffff) as i16 as i32, ((lparam.0 >> 16) & 0xffff) as i16 as i32);
            with_window(|w| {
                if let Some(z) = w.zoom.as_mut().filter(|z| z.hwnd == hwnd) {
                    z.pointer = at;
                }
            });
            let _ = unsafe { InvalidateRect(Some(hwnd), None, false) };
            LRESULT(0)
        }
        // Nothing here answers anything: Esc only closes it.
        WM_KEYDOWN if wparam.0 == usize::from(VK_ESCAPE.0) => {
            let _ = unsafe { DestroyWindow(hwnd) };
            LRESULT(0)
        }
        WM_DESTROY => {
            with_window(|w| {
                if w.zoom.as_ref().is_some_and(|z| z.hwnd == hwnd) {
                    w.zoom = None;
                }
            });
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

/// The pointer at (`x`, `y`), in the client's pixels: in DIPs.
fn dips(hwnd: HWND, lparam: LPARAM) -> (f32, f32) {
    let k = 96.0 / unsafe { GetDpiForWindow(hwnd) }.max(96) as f32;
    ((lparam.0 & 0xffff) as i16 as f32 * k, ((lparam.0 >> 16) & 0xffff) as i16 as f32 * k)
}

extern "system" fn proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        // The keyboard is never answered, so that nobody answers it by accident: not a key, not Alt+F4, not Alt+Space.
        WM_KEYDOWN | WM_KEYUP | WM_SYSKEYDOWN | WM_SYSKEYUP | WM_CHAR | WM_SYSCHAR | WM_DEADCHAR | WM_SYSDEADCHAR | WM_UNICHAR => LRESULT(0),
        WM_SYSCOMMAND if (wparam.0 & 0xfff0) as u32 == SC_KEYMENU => LRESULT(0),
        WM_PAINT => {
            with_window(paint);
            let _ = unsafe { ValidateRect(Some(hwnd), None) };
            LRESULT(0)
        }
        WM_SIZE => {
            with_window(|w| {
                if let Some(t) = &w.target {
                    let _ = unsafe { t.Resize(&D2D_SIZE_U { width: (lparam.0 & 0xffff) as u32, height: ((lparam.0 >> 16) & 0xffff) as u32 }) };
                }
            });
            LRESULT(0)
        }
        WM_DPICHANGED => {
            let r = unsafe { &*(lparam.0 as *const RECT) };
            let _ = unsafe { SetWindowPos(hwnd, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE) };
            with_window(|w| w.target = None);
            LRESULT(0)
        }
        WM_APP => {
            let zoom = with_window(|w| {
                let lines: Vec<String> = w.heard.lock().unwrap_or_else(PoisonError::into_inner).drain(..).collect();
                for line in lines {
                    w.state.heard(&line);
                }
                w.zoom.as_ref().map(|z| z.hwnd)
            })
            .flatten();
            let _ = unsafe { InvalidateRect(Some(hwnd), None, false) };
            if let Some(z) = zoom {
                let _ = unsafe { InvalidateRect(Some(z), None, false) };
            }
            LRESULT(0)
        }
        WM_TIMER => {
            let id = wparam.0;
            with_window(|w| {
                if id == TIMER_FRONT {
                    if !w.fronted {
                        w.fronted = front(hwnd);
                    }
                    if w.fronted || w.opened.elapsed() >= FRONT_FOR {
                        let _ = unsafe { KillTimer(Some(hwnd), TIMER_FRONT) };
                        if !w.fronted {
                            let flash = FLASHWINFO { cbSize: size_of::<FLASHWINFO>() as u32, hwnd, dwFlags: FLASHW_ALL | FLASHW_TIMERNOFG, uCount: 0, dwTimeout: 0 };
                            let _ = unsafe { FlashWindowEx(&flash) };
                        }
                    }
                }
            });
            // Racing on an NVIDIA card, its driver asked how it's doing, every so often.
            if id == TIMER_TICK {
                with_window(|w| {
                    let On::Card { name, nvidia: true, .. } = &w.state.on else { return };
                    if !matches!(w.state.page, Page::Trace { .. }) || w.asked_gpu.is_some_and(|at| at.elapsed() < GPU_EVERY) {
                        return;
                    }
                    w.asked_gpu = Some(Instant::now());
                    let name = name.clone();
                    let nvml = w.nvml.get_or_insert_with(|| crate::nvml::Nvml::open(&name));
                    w.state.gpu = nvml.as_ref().map(crate::nvml::Nvml::stats);
                });
            }
            // Redrawn while something on it moves: buttons arming, or a bar filling.
            let moving = with_window(|w| !w.state.armed() || matches!(w.state.page, Page::Download { .. } | Page::Trace { .. } | Page::Musical { .. })).unwrap_or(false);
            if id == TIMER_TICK && moving {
                let _ = unsafe { InvalidateRect(Some(hwnd), None, false) };
            }
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let (x, y) = dips(hwnd, lparam);
            let changed = with_window(|w| {
                if !w.tracking {
                    let mut tme = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
                    w.tracking = unsafe { TrackMouseEvent(&mut tme) }.is_ok();
                }
                let hover = w.state.button_at(x, y);
                std::mem::replace(&mut w.state.hover, hover) != hover
            });
            if changed == Some(true) {
                let _ = unsafe { InvalidateRect(Some(hwnd), None, false) };
            }
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            with_window(|w| (w.tracking, w.state.hover) = (false, None));
            let _ = unsafe { InvalidateRect(Some(hwnd), None, false) };
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let (x, y) = dips(hwnd, lparam);
            with_window(|w| w.state.pressed = w.state.button_at(x, y).filter(|_| w.state.armed()));
            unsafe { SetCapture(hwnd) };
            let _ = unsafe { InvalidateRect(Some(hwnd), None, false) };
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let (x, y) = dips(hwnd, lparam);
            let _ = unsafe { ReleaseCapture() };
            let (clicked, view) = with_window(|w| {
                let at = w.state.button_at(x, y);
                let pressed = w.state.pressed.take();
                ((pressed.is_some() && pressed == at && w.state.armed()).then_some(at).flatten(), w.state.view_at(x, y))
            })
            .unwrap_or_default();
            if clicked.is_none()
                && let Some(view) = view
            {
                zoom(hwnd, view);
            }
            match clicked {
                Some(Button::Yes(n)) => {
                    answer(&format!("yes {n}"));
                    with_window(|w| w.state.go(Page::Download { got: 0, of: pms::novideo::LENA_BYTES, checking: false }));
                }
                Some(Button::Retry) => {
                    answer("retry");
                    with_window(|w| w.state.go(Page::Download { got: 0, of: pms::novideo::LENA_BYTES, checking: false }));
                }
                Some(Button::No) => {
                    answer("no");
                    let _ = unsafe { DestroyWindow(hwnd) };
                }
                Some(Button::Close) => {
                    let _ = unsafe { DestroyWindow(hwnd) };
                }
                None => {}
            }
            let _ = unsafe { InvalidateRect(Some(hwnd), None, false) };
            LRESULT(0)
        }
        WM_DESTROY => {
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Graphics::Imaging::*;
    use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx};

    #[test]
    fn the_daemons_lines_move_it_along() {
        let mut s = State::new();
        s.heard("download 1024 786572");
        assert_eq!(s.page, Page::Download { got: 1024, of: 786_572, checking: false });
        s.heard("check");
        assert!(matches!(s.page, Page::Download { checking: true, .. }));
        s.heard("device query nvidia Example Card 9000");
        assert_eq!((s.on.clone(), s.rounds(), s.racing()), (On::Card { name: "Example Card 9000".into(), queries: true, nvidia: true }, pms::novideo::CARD_ROUNDS, true));
        assert_eq!(s.on_said(), t::ON_CARD_PLAIN.with(&[("card", &"Example Card 9000")]), "its cores aren't said to trace till they've proved it");
        s.heard("cores no 1500 2000 3000000 100 100 9000 8000");
        assert!(!s.cores_trace() && s.on_said() == t::ON_CARD_PLAIN.with(&[("card", &"Example Card 9000")]));
        s.heard("cores yes 1144 21931 3000000 1950491 1950489 3100 10540");
        assert_eq!((s.cores_trace(), s.cores_times()), (true, Some(("3.4".to_string(), "19".to_string()))));
        assert_eq!(s.on_said(), t::ON_CORES.with(&[("card", &"Example Card 9000")]));
        s.heard("trace 100 0 5000 900 0");
        s.heard("race 10000 2000000000 100000000 393216 0 7");
        assert_eq!(s.race, Some(Raced { ms: 10_000, card: 2_000_000_000, cpu: 100_000_000, texels: 393_216, pixels: 0, threads: 7 }));
        s.heard("device processor 8");
        assert_eq!((s.on.clone(), s.trace_from, s.rounds(), s.race), (On::Processor(8), None, pms::novideo::ROUNDS, None), "the card's failed: begun again on the processor, and no race");
        s.heard("device compute other Example Card 300");
        assert!(!s.racing() && s.limited() && s.on_said() == t::ON_CARD_OTHER.t(), "another maker's isn't raced, or named, and is given only so long");
        s.heard("device processor 8");
        s.heard("trace 100 0 5000 900 0");
        s.heard("trace 2600000 4096 900000 2900 0");
        // A row of the floor, its first two texels red: its view's first texel's red (the row with it not traced yet). The next
        // row, black: that texel's the four's, half red. Then a row of the photograph, gray, into its view's row half as far down.
        let s_ = pms::novideo::SIZE_ACROSS;
        s.heard(&format!("row 3 0 ff0000ff0000{}", "00".repeat(3 * (s_ - 2))));
        let (ux, uy) = pms::novideo::unfolded_at(3, 0, 0, VIEW_S);
        let at = (uy * 4 * VIEW_S + ux) * 4;
        assert_eq!(&s.cube[at..at + 4], &[0, 0, 255, 255], "red, as BGRA");
        s.heard(&format!("row 3 1 {}", "00".repeat(3 * s_)));
        assert_eq!(&s.cube[at..at + 4], &[0, 0, 128, 255], "the four, half red");
        s.heard(&format!("row 6 5 {}", "7f".repeat(3 * pms::novideo::PHOTO_W)));
        assert_eq!(&s.photo[2 * VIEW_PW * 4..][..4], &[127, 127, 127, 255]);
        s.heard("row 6 9999 00");
        assert!(matches!(s.page, Page::Trace { .. }), "a row that isn't one changes nothing");
        assert_eq!(s.trace_from, Some((900, 5000)), "where the rate's counted from");
        assert_eq!(s.step(), 2);
        s.heard("failed the tracer ended before it was done");
        assert_eq!(s.page, Page::Failed { why: "the tracer ended before it was done".into(), traced: true });
        assert_eq!(s.buttons(), vec![Button::Retry, Button::Close]);
        s.heard("musical-on card nvidia Example Card 9000");
        s.heard("musical stage 1000 20000 5000000 30000");
        s.heard("musical stage 20000 20000 25000000 30400");
        assert_eq!((s.page.clone(), s.step(), s.buttons()), (Page::Musical { job: 0 }, 3, Vec::new()));
        assert_eq!(s.baking[0], Baking { done: 20_000, of: 20_000, rays: 25_000_000, from: 30_000, ms: 30_400 });
        assert_eq!(s.baking_on_said(), t::ON_CARD_PLAIN.with(&[("card", &"Example Card 9000")]), "the card's compute: its cores aren't said to");
        s.heard("musical arena 1572864 1572864 28000000 30700");
        assert_eq!(s.page, Page::Musical { job: 1 });
        assert!(s.baking[0].made() && s.baking[1].made());
        s.heard("musical-on processor 8");
        assert_eq!(s.baking_on, Some(On::Processor(8)));
        s.heard("done 29000 195705658");
        assert_eq!(s.page, Page::Done { ms: 29_000, rays: 195_705_658 });
        assert_eq!(s.step(), 4);
        assert_eq!(grouped(98_304), "98,304");
        assert_eq!(clock(83_000), "1:23");
        assert_eq!((short_time(83_000), short_time(11_150)), ("1:23".to_string(), t::SECONDS.with(&[("secs", &"11.2")])));
    }

    #[test]
    fn a_view_at_its_size_is_what_came_and_pans_with_the_pointer() {
        let mut s = State::new();
        let fs = pms::novideo::SIZE_ACROSS;
        s.heard(&format!("row 3 0 ff0000{}", "00".repeat(3 * (fs - 1))));
        let room = at_size(&s, 0);
        let (w, h) = view_size(0);
        assert_eq!(room.len(), w * h * 4);
        let (ux, uy) = pms::novideo::unfolded_at(3, 0, 0, fs);
        assert_eq!(&room[(uy * w + ux) * 4..][..4], &[0, 0, 255, 255], "the red texel, where it is");
        let (ux, uy) = pms::novideo::unfolded_at(3, 0, 1, fs);
        assert_eq!(&room[(uy * w + ux) * 4..][..4], &NOT_YET, "a row not come yet");
        s.heard(&format!("row 6 431 {}", "80".repeat(3 * pms::novideo::PHOTO_W)));
        let photo = at_size(&s, 1);
        assert_eq!(&photo[(431 * pms::novideo::PHOTO_W + 7) * 4..][..4], &[128, 128, 128, 255]);
        // The room's 1024 across in 640: from 0 at the left to 384 at the right; the photograph's 432 down in 432, not at all.
        assert_eq!((panned(0, 640, 1024), panned(639, 640, 1024), panned(320, 640, 1024)), (0, 384, 192));
        assert_eq!(panned(200, 432, 432), 0);
        assert_eq!(panned(10, 640, 600), -20, "smaller than its window: in the middle");
        // Clicked where it's drawn.
        s.views_at.set([rect(10.0, 10.0, 100.0, 80.0), rect(110.0, 10.0, 300.0, 120.0)]);
        assert_eq!((s.view_at(50.0, 50.0), s.view_at(200.0, 100.0), s.view_at(105.0, 50.0)), (Some(0), Some(1), None));
    }

    #[test]
    fn its_buttons_wait_before_they_take_a_click() {
        let s = State::new();
        assert!(!s.armed(), "not at once");
        assert_eq!(s.buttons(), vec![Button::Yes(1), Button::Yes(2), Button::Yes(3), Button::No]);
        let rects = s.button_rects();
        let (_, no) = rects[3];
        assert!(no.right <= W - 27.0 && rects[0].1.left > SIDE, "along the foot, on the right");
        assert_eq!(s.button_at(no.left + 2.0, no.top + 2.0), Some(Button::No));
    }

    /// Each page drawn into a bitmap, at twice the usual scale (or as `PMS_NOVIDEO_SCALE` says), and written to
    /// target/novideo-previews, to look at. No window: nothing takes the foreground.
    #[test]
    #[ignore = "writes pictures to look at"]
    fn previews() {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("target").join("novideo-previews");
        std::fs::create_dir_all(&dir).unwrap();
        let k: f32 = std::env::var("PMS_NOVIDEO_SCALE").ok().and_then(|v| v.parse().ok()).unwrap_or(2.0);
        let (pw, ph) = ((W * k) as u32, (H * k) as u32);
        let wic: IWICImagingFactory = unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) }.unwrap();
        let factory: ID2D1Factory = unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None) }.unwrap();
        let writes = Writes::new().unwrap();
        let mark_px = (46.0 * k).round() as usize;
        let (mw, px) = pms::novideo::mark(mark_px);
        let pages = [
            ("1-ask", Page::Ask),
            ("2-download", Page::Download { got: 412 * 1024, of: pms::novideo::LENA_BYTES, checking: false }),
            ("3-caustics", Page::Trace { photons: 1_200_000, texels: 0, rays: 0, ms: 3_400, pixels: 0 }),
            ("4-paths", Page::Trace { photons: 2_600_000, texels: 8 * 393_216 + 160_000, rays: 2_150_000_000, ms: 12_900, pixels: 8 * 331_776 }),
            ("5-photo", Page::Trace { photons: 2_600_000, texels: 12 * 393_216, rays: 3_140_000_000, ms: 17_300, pixels: 11 * 331_776 + 120_000 }),
            ("5b-more", Page::Trace { photons: 2_600_000, texels: 2 * 393_216 + 90_000, rays: 230_000_000, ms: 22_900, pixels: 2 * 331_776 }),
            ("5c-stage", Page::Musical { job: 0 }),
            ("5d-arena", Page::Musical { job: 1 }),
            ("6-done", Page::Done { ms: 22_100, rays: 4_196_646_360 }),
            ("7-failed", Page::Failed { why: "the Internet Archive answered HTTP 503".into(), traced: false }),
        ];
        // The rows a real trace sent, if one's been kept (`PMS_NOVIDEO_ROWS`, pms-novideo's output): each page shows those done by
        // then, as many texels and pixels as it says.
        let rows: Vec<String> = std::env::var_os("PMS_NOVIDEO_ROWS").and_then(|p| std::fs::read(p).ok()).map(|b| b.split(|c| *c == b'\n').filter(|l| l.starts_with(b"row ")).map(|l| String::from_utf8_lossy(l).into_owned()).collect()).unwrap_or_default();
        for (name, page) in pages {
            let mut state = State::new();
            let (texels, pixels) = match page {
                Page::Trace { texels, pixels, .. } => (texels, pixels),
                Page::Done { .. } => (u64::MAX, u64::MAX),
                _ => (0, 0),
            };
            let s = pms::novideo::SIZE_ACROSS as u64;
            let (mut cube_rows, mut photo_rows) = (texels / s, pixels / pms::novideo::PHOTO_W as u64);
            for line in &rows {
                let photo = line.starts_with("row 6 ");
                let left = if photo { &mut photo_rows } else { &mut cube_rows };
                if *left > 0 {
                    *left -= 1;
                    state.took_row(line);
                }
            }
            state.mark = Some((mw, mark_px, px.clone()));
            state.armed_always = true;
            state.trace_from = Some((2900, 0));
            // What traced it (`PMS_NOVIDEO_ON`: `query nvidia <name>`, `compute other <name>`, `processor <threads>`), and the race,
            // as far as it had got by then (`PMS_NOVIDEO_RACE`, its last `race` line's numbers, scaled down to the page's time).
            if let Ok(on) = std::env::var("PMS_NOVIDEO_ON") {
                state.heard(&format!("device {on}"));
                state.trace_from = Some((2900, 0));
            }
            if let Ok(race) = std::env::var("PMS_NOVIDEO_RACE") {
                let n: Vec<f64> = race.split_whitespace().filter_map(|w| w.parse().ok()).collect();
                let racing = matches!(page, Page::Trace { texels: 1.., .. } | Page::Done { .. });
                if let ([ms, card, cpu, texels, pixels, threads], Page::Trace { ms: at, .. } | Page::Done { ms: at, .. }, true) = (&n[..], &page, racing) {
                    let k = if matches!(page, Page::Done { .. }) { 1.0 } else { ((*at as f64 - 2900.0) / ms).clamp(0.0, 1.0) };
                    state.heard(&format!("race {:.0} {:.0} {:.0} {:.0} {:.0} {threads}", ms * k, card * k, cpu * k, texels * k, pixels * k));
                }
            }
            // The cores' proof (`PMS_NOVIDEO_CORES`, a `cores` line's words) and what the driver says (`PMS_NOVIDEO_GPU`: the state,
            // clocks, busy, watts and degrees), while it's tracing.
            if let Ok(cores) = std::env::var("PMS_NOVIDEO_CORES") {
                state.heard(&format!("cores {cores}"));
            }
            let g: Vec<u32> = std::env::var("PMS_NOVIDEO_GPU").unwrap_or_default().split_whitespace().filter_map(|w| w.parse().ok()).collect();
            if let ([pstate, core, memory, busy, watts, celsius], Page::Trace { texels: 1.., .. }) = (&g[..], &page) {
                let _ = memory;
                state.gpu = Some(crate::nvml::Stats { pstate: Some(*pstate), core_mhz: Some(*core), busy: Some(*busy), watts: Some(*watts as f32), celsius: Some(*celsius) });
            }
            // The musical's jobs, as a bake on the card goes: the stage done, the arena half way.
            if matches!(page, Page::Musical { .. } | Page::Done { .. }) {
                let stage = 20_000;
                state.baking[0] = Baking { done: stage, of: stage, rays: 25_400_000, from: 22_100, ms: 33_250 };
                let arena = 1_572_864;
                let done = if matches!(page, Page::Musical { job: 1 }) { arena / 2 } else { arena };
                state.baking[1] = Baking { done, of: arena, rays: 28_300_000 * done / arena, from: 33_260, ms: 33_260 + 2_110 * done / arena };
                if matches!(page, Page::Musical { job: 0 }) {
                    state.baking[0] = Baking { done: stage * 6 / 10, rays: 15_200_000, ms: 28_790, ..state.baking[0] };
                    state.baking[1] = Baking::default();
                }
                let on = std::env::var("PMS_NOVIDEO_ON").unwrap_or_else(|_| "processor 4".into());
                let on = on.strip_prefix("query ").or_else(|| on.strip_prefix("compute ")).map_or_else(|| on.clone(), |rest| format!("card {rest}"));
                state.heard(&format!("musical-on {on}"));
            }
            state.hover = if name == "1-ask" { Some(Button::Yes(2)) } else { None };
            state.page = page;
            let bitmap = unsafe { wic.CreateBitmap(pw, ph, &GUID_WICPixelFormat32bppPBGRA, WICBitmapCacheOnLoad) }.unwrap();
            let props = D2D1_RENDER_TARGET_PROPERTIES { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96.0 * k, dpiY: 96.0 * k, ..Default::default() };
            let rt = unsafe { factory.CreateWicBitmapRenderTarget(&bitmap, &props) }.unwrap();
            unsafe { rt.BeginDraw() };
            draw(&rt, &writes, &state, 0.4).unwrap();
            unsafe { rt.EndDraw(None, None) }.unwrap();
            let mut bgra = vec![0u8; (pw * ph * 4) as usize];
            unsafe { bitmap.CopyPixels(std::ptr::null(), pw * 4, &mut bgra) }.unwrap();
            let rgb: Vec<u8> = bgra.chunks(4).flat_map(|p| [p[2], p[1], p[0]]).collect();
            let file = std::fs::File::create(dir.join(format!("{name}.png"))).unwrap();
            let mut png = png::Encoder::new(std::io::BufWriter::new(file), pw, ph);
            png.set_color(png::ColorType::Rgb);
            png.set_depth(png::BitDepth::Eight);
            png.write_header().unwrap().write_image_data(&rgb).unwrap();
        }
    }
}
