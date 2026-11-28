//! What a `screen` meter shows: a little TV. Each `screen` meter is a set of its own, drawn here in the daemon (pictures this
//! small don't need a process of their own) and handed over like any screen (pms-screen). A channel that holds still sends no
//! frames at all, so it costs nothing, and its set rests until it next has something to draw (`Tv::due`), looking in four times a
//! second, or at once when the taskbar pokes it.
//!
//!   2      the test card
//!   3      the crab bouncing around, changing color, as a DVD player's logo does when left alone
//!   4      static
//!   5      THC, The Hustle Channel, on its PimpCast box (pimpcast.rs): IT GON RAIN!
//!   37     Number One (iss/): the International Space Station's urine tank, from NASA's telemetry, the flag an astronaut's
//!          planted on the moon filled to its level. It goes online for it only once the settings say so, and only while it's
//!          watched; until then it says it's off, and Smart-o-Matic passes it by. A click goes round the station's other water.
//!          Now and then PTV, the channel, plays a bump: a few seconds of 3D (iss/bumps.rs).
//!   304    the console: the PIMPBOX (pms-pimpbox), which plays Doom's games with POOM, plugged in like a console of the day. It's a process
//!          of its own with a screen of its own, and any number of TVs can tune in. Changing the channel doesn't touch it: it
//!          has a power button of its own. With nobody watching it rests, and carries on when someone tunes back in. The channel
//!          is always there: asked for with no game to play, it opens the settings' TV page, where the games are. With a game and
//!          the console switched off it shows no signal, unless `console_autostart` says to switch the console on.
//!   1295   Captain Midnight: the message John MacDougall put over HBO's satellite feed in April 1986, from his teleport's
//!          uplink, about the price of scrambled TV. On the same bars, as it went out, tracking errors and all.
//!
//! Each set has a remote, in the tooltip (the TAP's remote.rs): channel up and down, Smart-o-Matic, and power for the TV and the
//! console. Clicking the picture itself switches Smart-o-Matic off; after that, it picks up the controller and plays (on Number
//! One's channel, it tours the station's water instead).
//!
//! Smart-o-Matic (`shuffle`, inside) is a set left to itself: it wanders from channel to channel, staying on each for as long as
//! that channel's worth (`DWELL`), and a random while longer, up to half as long again, made up afresh each time it lands. How
//! long is ours to say, here, and not the settings': there's nothing to tune, which is what it says on the box. When the space
//! station's tank goes up, it cuts to Number One from wherever it is, for PTV's news flash, and carries on from there: each rise
//! once, and no more than a flash every quarter of an hour among all the sets (iss::Flashes).
//!
//! On battery a TV is asleep, holding its last picture and sending nothing, until it's touched.
//!
//! Turned off, a set stays where it is for a few seconds, then is put away: only a small button is left of it, drawn here like
//! everything else on it, which is what a click turns it back on with.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use pms_screen::{BUTTONS, Button, Screen, Status};

/// Frames a second: on mains, on mains with the machine busy, and on battery while it's awake.
pub(crate) const FPS: u32 = 60;
pub(crate) const BUSY_FPS: u32 = 30;
const BATTERY_FPS: u32 = 10;
/// The longest a set rests between looks at what it's told, while it has nothing to draw: what the daemon says (a game, the
/// console, the power) gets to it this late at most. What the taskbar says pokes it awake at once.
const REST_MS: u64 = 250;
/// How long a set shows no new picture before it lets its surface go, and with every set's gone, the Direct3D device (straight.rs):
/// long enough that a set that changes now and then (a clock, a slow show) keeps it, as a device takes ~200 ms to make again.
const LET_GO: Duration = Duration::from_secs(30);
/// How long a TV stays awake on battery after it's touched.
const AWAKE: Duration = Duration::from_secs(30);
const MIDNIGHT_CHANNEL: u32 = 1295;
/// The console's channel.
pub const GAME: u32 = pms_screen::GAME_CHANNEL;
/// The screen the console draws on.
pub const CONSOLE: &str = "pimpbox";
/// Number One's channel.
pub const ISS: u32 = crate::iss::CHANNEL;
/// Every channel, in the order up goes through them.
pub const CHANNELS: [u32; 7] = [2, 3, 4, 5, ISS, GAME, MIDNIGHT_CHANNEL];

/// A channel as it's called now: the console was on 6, before Number One came, on 37, and it went to 304.
pub fn renumbered(channel: u32) -> u32 {
    if channel == 6 { GAME } else { channel }
}
/// Where a set starting up begins its run through the channels, and where it ends and stays, unless the settings say otherwise.
pub const INTRO_FROM: u32 = MIDNIGHT_CHANNEL;
pub const INTRO_TO: u32 = GAME;
/// How long the run stays on each channel on its way: Captain Midnight gets long enough to be read.
const INTRO_MIDNIGHT_MS: i64 = 6000;
const INTRO_MS: i64 = 2000;
/// How long the channel-change snow lasts, how long the number stays up, and how long the picture takes to collapse when the
/// set's turned off, in milliseconds.
const SNOW: i64 = 170;
const NUMBER: i64 = 2500;
const COLLAPSE: i64 = 350;
/// Smart-o-Matic: how long a set left to itself stays on each channel before it's seen enough, in seconds. It stays a random
/// while longer too, up to half as long again.
const DWELL: [(u32, u64); 7] = [(2, 2), (3, 22), (4, 2), (5, 69), (ISS, 37), (GAME, 67), (MIDNIGHT_CHANNEL, 13)];
/// What a set says on its picture as Smart-o-Matic's switched on, and off: in the TV's own letters, so in capitals, and short
/// enough for the smallest set.
const SMART_ON: &str = "SMART-O-MATIC";
const SMART_OFF: &str = "MANUAL";

/// How long `channel` is worth, before the random while more, in milliseconds.
fn dwell(channel: u32) -> u64 {
    DWELL.iter().find(|(c, _)| *c == channel).map_or(30, |(_, s)| *s) * 1000
}
/// How long a set that's off stays full size before it's put away.
pub(crate) const STAYS_OFF: i64 = 7000;
/// The channels a set starting up runs through, and for how long, going up from `from` until it comes to `to`, which isn't in it:
/// that's where it stays. A channel there isn't is the usual one.
fn intro(from: u32, to: u32) -> Vec<(u32, i64)> {
    let at = |c: u32, usual: u32| CHANNELS.iter().position(|x| *x == c).or_else(|| CHANNELS.iter().position(|x| *x == usual)).unwrap_or(0);
    let (start, end) = (at(from, INTRO_FROM), at(to, INTRO_TO));
    let mut out = Vec::new();
    let mut i = start;
    while i != end {
        let channel = CHANNELS[i];
        out.push((channel, if channel == MIDNIGHT_CHANNEL { INTRO_MIDNIGHT_MS } else { INTRO_MS }));
        i = (i + 1) % CHANNELS.len();
    }
    out
}

/// What went out, wrapped to what fits across the screen.
const MIDNIGHT: [&str; 7] = ["GOODEVENING HBO", "FROM CAPTAIN", "MIDNIGHT", "$12.95/MONTH ?", "NO WAY !", "[SHOWTIME/MOVIE", "CHANNEL BEWARE!]"];

const WHITE: [u8; 3] = [255, 255, 255];
const BLACK: [u8; 3] = [0, 0, 0];
/// The number in the corner, as a set of the 1980s had it.
const OSD_GREEN: [u8; 3] = [64, 255, 96];

/// The bars, top to bottom, as fractions of the height: seven colors, their reverse, and the dark row.
const BARS: [[u8; 3]; 7] = [[192, 192, 192], [192, 192, 0], [0, 192, 192], [0, 192, 0], [192, 0, 192], [192, 0, 0], [0, 0, 192]];
const REVERSE: [[u8; 3]; 7] = [[0, 0, 192], [19, 19, 19], [192, 0, 192], [19, 19, 19], [0, 192, 192], [19, 19, 19], [192, 192, 192]];
/// The bottom row: each color, and where across the screen it ends.
const DARK: [([u8; 3], f32); 7] = [
    ([0, 33, 76], 0.179),
    ([255, 255, 255], 0.357),
    ([50, 0, 106], 0.536),
    ([19, 19, 19], 0.714),
    ([9, 9, 9], 0.762),
    ([19, 19, 19], 0.81),
    ([29, 29, 29], 0.857),
];

/// The colors a bouncing logo goes through.
const LOGO_COLORS: [[u8; 3]; 7] = [[255, 64, 129], [64, 160, 255], [255, 214, 0], [0, 230, 118], [255, 112, 0], [170, 90, 255], [255, 255, 255]];

const LOGO: &[u8] = include_bytes!("../../assets/icon/crab-512.png");
/// How many times finer than the screen the crab is kept: it's drawn from that, so its edges are smooth and it can stand between
/// pixels, gliding instead of stepping.
pub(crate) const FINE: usize = 4;

/// A pixel font, three wide and five tall: each row's bits, left one highest.
pub(crate) fn glyph(c: char) -> [u8; 5] {
    match c {
        '0' => [7, 5, 5, 5, 7],
        '1' => [2, 6, 2, 2, 7],
        '2' => [7, 1, 7, 4, 7],
        '3' => [7, 1, 3, 1, 7],
        '4' => [5, 5, 7, 1, 1],
        '5' => [7, 4, 7, 1, 7],
        '6' => [7, 4, 7, 5, 7],
        '7' => [7, 1, 1, 2, 2],
        '8' => [7, 5, 7, 5, 7],
        '9' => [7, 5, 7, 1, 7],
        'A' => [2, 5, 7, 5, 5],
        'B' => [6, 5, 6, 5, 6],
        'C' => [3, 4, 4, 4, 3],
        'D' => [6, 5, 5, 5, 6],
        'E' => [7, 4, 6, 4, 7],
        'F' => [7, 4, 6, 4, 4],
        'G' => [3, 4, 5, 5, 3],
        'H' => [5, 5, 7, 5, 5],
        'I' => [7, 2, 2, 2, 7],
        'J' => [1, 1, 1, 5, 2],
        'K' => [5, 5, 6, 5, 5],
        'L' => [4, 4, 4, 4, 7],
        'M' => [5, 7, 7, 5, 5],
        'N' => [6, 5, 5, 5, 5],
        'O' => [2, 5, 5, 5, 2],
        'P' => [6, 5, 6, 4, 4],
        'Q' => [2, 5, 5, 6, 3],
        'R' => [6, 5, 6, 5, 5],
        'S' => [3, 4, 2, 1, 6],
        'T' => [7, 2, 2, 2, 2],
        'U' => [5, 5, 5, 5, 7],
        'V' => [5, 5, 5, 5, 2],
        'W' => [5, 5, 7, 7, 5],
        'X' => [5, 5, 2, 5, 5],
        'Y' => [5, 5, 2, 2, 2],
        'Z' => [7, 1, 2, 4, 7],
        '$' => [3, 6, 2, 3, 6],
        '.' => [0, 0, 0, 0, 2],
        ',' => [0, 0, 0, 2, 4],
        ':' => [0, 2, 0, 2, 0],
        '/' => [1, 1, 2, 4, 4],
        '?' => [6, 1, 2, 0, 2],
        '%' => [4, 1, 2, 4, 1],
        '!' => [2, 2, 2, 0, 2],
        ';' => [0, 2, 0, 2, 4],
        '(' => [1, 2, 2, 2, 1],
        ')' => [4, 2, 2, 2, 4],
        '_' => [0, 0, 0, 0, 7],
        '-' => [0, 0, 7, 0, 0],
        '[' => [3, 2, 2, 2, 3],
        ']' => [6, 2, 2, 2, 6],
        '\'' => [2, 2, 0, 0, 0],
        '"' => [5, 5, 0, 0, 0],
        '#' => [5, 7, 5, 7, 5],
        '+' => [0, 2, 7, 2, 0],
        '>' => [4, 2, 1, 2, 4],
        '<' => [1, 2, 4, 2, 1],
        '&' => [2, 5, 2, 5, 3],
        '=' => [0, 7, 0, 7, 0],
        '*' => [0, 5, 2, 5, 0],
        _ => [0; 5],
    }
}

/// The logo's shape, at a height in screen pixels: how much it covers of each of the `FINE` by `FINE` dots of each pixel.
struct Shape {
    width: usize,
    height: usize,
    cover: Vec<u8>,
}

impl Shape {
    /// Draws it with its corner at (`x`, `y`), which needn't be on a pixel, over black.
    fn draw(&self, c: &mut Canvas, x: f32, y: f32, color: [u8; 3]) {
        let (fine_w, fine_h) = ((self.width * FINE) as i32, (self.height * FINE) as i32);
        let (fine, dots) = (FINE as i32, (FINE * FINE) as u32);
        let (left, top) = ((x * FINE as f32).round() as i32, (y * FINE as f32).round() as i32);
        for py in top / fine..=(top + fine_h) / fine {
            for px in left / fine..=(left + fine_w) / fine {
                let mut sum = 0u32;
                for dy in 0..fine {
                    for dx in 0..fine {
                        let (sx, sy) = (px * fine + dx - left, py * fine + dy - top);
                        if sx >= 0 && sy >= 0 && sx < fine_w && sy < fine_h {
                            sum += u32::from(self.cover[(sy * fine_w + sx) as usize]);
                        }
                    }
                }
                let k = sum / dots;
                if k > 0 && px >= 0 && py >= 0 {
                    c.set(px as usize, py as usize, color.map(|v| (u32::from(v) * k / 255) as u8));
                }
            }
        }
    }
}

fn logo_shape(height: usize) -> Option<Shape> {
    let mut reader = png::Decoder::new(std::io::Cursor::new(LOGO)).read_info().ok()?;
    let mut pixels = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut pixels).ok()?;
    let (side, step) = (info.width as usize, info.line_size);
    let alpha = |x: usize, y: usize| pixels[y * step + x * 4 + 3] as u32;
    // Its dark lines stay out: the eyes and the smile are what make it a crab, in one color.
    let solid = |x: usize, y: usize| {
        let p = &pixels[y * step + x * 4..][..4];
        if (p[0] as u32 * 3 + p[1] as u32 * 6 + p[2] as u32) / 10 < 70 { 0 } else { p[3] as u32 }
    };
    // Only as wide as the logo really is.
    let (mut left, mut right, mut top, mut bottom) = (side, 0, side, 0);
    for y in 0..side {
        for x in 0..side {
            if alpha(x, y) > 32 {
                (left, right, top, bottom) = (left.min(x), right.max(x + 1), top.min(y), bottom.max(y + 1));
            }
        }
    }
    let (tall, wide) = (bottom.checked_sub(top)?, right.checked_sub(left)?);
    let width = (wide * height / tall.max(1)).max(1);
    let (fine_w, fine_h) = (width * FINE, height * FINE);
    let mut cover = Vec::with_capacity(fine_w * fine_h);
    for y in 0..fine_h {
        for x in 0..fine_w {
            let (y0, y1) = (top + y * tall / fine_h, top + ((y + 1) * tall / fine_h).max(y * tall / fine_h + 1));
            let (x0, x1) = (left + x * wide / fine_w, left + ((x + 1) * wide / fine_w).max(x * wide / fine_w + 1));
            let mut sum = 0;
            for sy in y0..y1.min(side) {
                for sx in x0..x1.min(side) {
                    sum += solid(sx, sy);
                }
            }
            cover.push((sum / ((y1 - y0) * (x1 - x0)).max(1) as u32) as u8);
        }
    }
    Some(Shape { width, height, cover })
}

/// A picture, BGRA, opaque.
pub(crate) struct Canvas<'a> {
    pub w: usize,
    pub h: usize,
    pub px: &'a mut [u8],
}

impl Canvas<'_> {
    pub fn set(&mut self, x: usize, y: usize, [r, g, b]: [u8; 3]) {
        if x < self.w && y < self.h {
            self.px[(y * self.w + x) * 4..][..4].copy_from_slice(&[b, g, r, 255]);
        }
    }

    pub fn fill(&mut self, c: [u8; 3]) {
        for y in 0..self.h {
            for x in 0..self.w {
                self.set(x, y, c);
            }
        }
    }

    /// `text` at `scale` pixels a dot, with a dark edge round it if `edged`, so that it reads on anything.
    pub fn text(&mut self, text: &str, x: usize, y: usize, scale: usize, color: [u8; 3], edged: bool) {
        for pass in usize::from(!edged)..2 {
            for (i, c) in text.chars().enumerate() {
                let rows = glyph(c);
                for (ry, row) in rows.iter().enumerate() {
                    for rx in 0..3 {
                        if row & (4 >> rx) == 0 {
                            continue;
                        }
                        let (dx, dy) = (x + (i * 4 + rx) * scale, y + ry * scale);
                        for sy in 0..scale {
                            for sx in 0..scale {
                                if pass == 0 {
                                    self.set(dx + sx + 1, dy + sy + 1, BLACK);
                                } else {
                                    self.set(dx + sx, dy + sy, color);
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

pub(crate) fn text_width(text: &str, scale: usize) -> usize {
    (text.chars().count() * 4).saturating_sub(1) * scale
}

fn bars(c: &mut Canvas) {
    let (w, h) = (c.w, c.h);
    let (first, second) = (h * 2 / 3, h * 3 / 4);
    for y in 0..h {
        for x in 0..w {
            let across = x as f32 / w as f32;
            let bar = (x * 7 / w).min(6);
            let color = if y < first {
                BARS[bar]
            } else if y < second {
                REVERSE[bar]
            } else {
                DARK.iter().find(|(_, end)| across < *end).map_or([19, 19, 19], |(color, _)| *color)
            };
            c.set(x, y, color);
        }
    }
}

/// Whether the put-away button of a set covers a point, in the 0 to 1 square it's drawn in: an old set with its aerial, or a flat
/// one on its stand.
fn button_covers(u: f32, v: f32, modern: bool) -> bool {
    const LINE: f32 = 0.1;
    let inside = |l: f32, t: f32, r: f32, b: f32| u >= l && u < r && v >= t && v < b;
    let frame = |l: f32, t: f32, r: f32, b: f32| inside(l, t, r, b) && !inside(l + LINE, t + LINE, r - LINE, b - LINE);
    if modern {
        frame(0.0, 0.16, 1.0, 0.72) || inside(0.44, 0.72, 0.56, 0.84) || inside(0.24, 0.84, 0.76, 0.84 + LINE)
    } else {
        let aerial = v < 0.36 && ((u - 0.5).abs() - (0.36 - v) * 0.75).abs() < LINE * 0.55;
        frame(0.08, 0.36, 0.92, 0.96) || aerial
    }
}

/// Why the console has to go, given why it might: a game that's been played stays until it's restarted, as closing it could lose it.
fn console_evicted(short: Option<&'static str>, running: bool, played: bool) -> Option<&'static str> {
    short.filter(|_| !(running && played))
}

/// The little set that's shown for one sent away, as dots, one row a string: very sad, unless it's a game it's made way for
/// (`why` is "GAME ON"), which it's glad to. Then its mouth is the other way up.
fn sent_away(why: &str) -> [&'static str; 12] {
    const SAD: [&str; 12] = [
        "....#....#....",
        ".....#..#.....",
        "##############",
        "#............#",
        "#..##....##..#",
        "#............#",
        "#............#",
        "#....####....#",
        "#...#....#...#",
        "#............#",
        "##############",
        "...##....##...",
    ];
    let mut face = SAD;
    if why == "GAME ON" {
        face.swap(7, 8);
    }
    face
}

/// A little set, over whatever's up, dimmed, with why it's been sent away beneath it: sad about it, or not (`sent_away`).
/// Original art.
pub(crate) fn evicted(c: &mut Canvas, why: &str) {
    const GRAY: [u8; 3] = [214, 216, 224];
    let face = sent_away(why);
    const WORDS: [u8; 3] = [170, 174, 186];
    for dot in c.px.as_chunks_mut::<4>().0 {
        for v in &mut dot[..3] {
            *v /= 3;
        }
    }
    let s = (c.h / 36).max(1);
    let tall = (face.len() + 1 + 5 + 1 + 5) * s;
    let top = c.h.saturating_sub(tall) / 2;
    let left = c.w.saturating_sub(face[0].len() * s) / 2;
    for (y, row) in face.iter().enumerate() {
        for (x, _) in row.bytes().enumerate().filter(|(_, b)| *b == b'#') {
            for dy in 0..s {
                for dx in 0..s {
                    c.set(left + x * s + dx, top + y * s + dy, GRAY);
                }
            }
        }
    }
    let lines = ["EVICTED:", why];
    for (i, line) in lines.iter().enumerate() {
        c.text(line, c.w.saturating_sub(text_width(line, s)) / 2, top + (face.len() + 1 + i * 6) * s, s, WORDS, false);
    }
}

/// What's left of a set put away: a small gray outline with nothing behind it, for any taskbar. A set that's only on standby, and
/// comes back on by itself, has it in a quiet yellow, as a set's standby light is.
pub(crate) fn put_away(c: &mut Canvas, modern: bool, standby: bool) {
    const LOOKS: usize = 4;
    const STRENGTH: f32 = 0.65;
    let color: [f32; 3] = if standby { [214.0, 182.0, 92.0] } else { [176.0, 176.0, 176.0] };
    c.px.fill(0);
    let side = (c.w.min(c.h) as f32 * 0.72).max(1.0);
    let (left, top) = ((c.w as f32 - side) / 2.0, (c.h as f32 - side) / 2.0);
    for y in 0..c.h {
        for x in 0..c.w {
            let mut hits = 0;
            for dy in 0..LOOKS {
                for dx in 0..LOOKS {
                    let at = |p: usize, d: usize, start: f32| (p as f32 + (d as f32 + 0.5) / LOOKS as f32 - start) / side;
                    hits += usize::from(button_covers(at(x, dx, left), at(y, dy, top), modern));
                }
            }
            if hits > 0 {
                let alpha = hits as f32 / (LOOKS * LOOKS) as f32 * STRENGTH;
                let [r, g, b] = color.map(|v| (v * alpha) as u8);
                c.px[(y * c.w + x) * 4..][..4].copy_from_slice(&[b, g, r, (alpha * 255.0) as u8]);
            }
        }
    }
}

/// Adds one more TV, after the last one there is.
pub fn add_tv(config: &mut crate::config::Config) {
    let is_tv = |m: &crate::config::MeterSpec| m.style == crate::config::Style::Screen && m.set.as_deref() != Some("twatch");
    let have: Vec<&String> = config.meters.iter().filter(|m| is_tv(m)).map(|m| &m.label).collect();
    let label = (2..).map(|n| format!("TV {n}")).find(|l| !have.contains(&l)).unwrap_or_default();
    let Some(set) = crate::config::parse(&format!("[[meter]]\nlabel = \"{label}\"\nstyle = \"screen\"")).ok().and_then(|c| c.meters.into_iter().next()) else { return };
    let at = config.meters.iter().rposition(is_tv).map_or(config.meters.len(), |i| i + 1);
    config.meters.insert(at, set);
}

/// Whether the console is running: taking the last set away would end it.
/// Switches the console off, if it's on: a press of its power key on the remote of one of the sets called `sets`, which is
/// how anyone switches it off. True if it was on.
pub fn switch_console_off(sets: &[String]) -> bool {
    for set in sets {
        if let Ok(screen) = Screen::open(set)
            && screen.status().game_on
        {
            screen.press(Button::GamePower);
            return true;
        }
    }
    false
}

pub fn console_running() -> bool {
    Screen::open(CONSOLE).is_ok()
}

/// Takes the TV called `name` off the taskbar.
pub fn nuke_tv(config: &mut crate::config::Config, name: &str) {
    config.meters.retain(|m| !(m.style == crate::config::Style::Screen && m.set.as_deref() != Some("twatch") && m.label == name));
}

/// What a click on the picture came to.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Clicked {
    /// The set dealt with it.
    Done,
    /// Pick up the controller.
    Play,
    /// It's on the console's channel, and there's no game.
    NoGame,
    /// It's on Number One's, which is switched off: to the settings, where it's switched on.
    IssOff,
}

/// What a set keeps between runs.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Kept {
    pub channel: u32,
    pub shuffle: bool,
    pub on: bool,
}

impl Default for Kept {
    fn default() -> Self {
        Kept { channel: 2, shuffle: true, on: true }
    }
}

/// The TV: which channel it's on, and for how long.
pub struct Tv {
    channel: usize,
    on: bool,
    shuffle: bool,
    /// The channels still to run through on switching on, and how long each has.
    intro: Vec<(u32, i64)>,
    in_intro: bool,
    /// Where the run ends.
    intro_to: u32,
    has_game: bool,
    /// Smart-o-Matic may land on the console: there's something on it, or would be.
    console_ready: bool,
    left: i64,
    snow: i64,
    number: i64,
    collapse: i64,
    /// How much longer it stays full size, being off, and whether it's been put away.
    stays: i64,
    small: bool,
    /// A word in place of the number, for a while.
    word: Option<&'static str>,
    seed: u32,
    tape: u32,
    logo: (f32, f32),
    heading: (f32, f32),
    color: usize,
    shape: Option<Shape>,
    drawn: Option<(u32, usize, usize)>,
    card: Vec<u8>,
    card_for: Option<(usize, usize, bool)>,
    /// The console's newest frame shown; and whether the last frame was its, the console being there to show.
    shown: u64,
    console: bool,
    /// Whether the last frame had the channel's number over it.
    number_was_up: bool,
    cast: crate::pimpcast::PimpCast,
    /// Number One, on this set; and whether Smart-o-Matic may land there: it's switched on.
    iss: crate::iss::NumberOne,
    iss_ready: bool,
    /// The tank's rise whose news flash may break in now, if there's one (iss::breaking); and the last rise Smart-o-Matic has
    /// done with, by its `seq`: cut to Number One for, or seen there.
    news: Option<crate::iss::Rise>,
    news_seen: Option<u64>,
    /// The flush Smart-o-Matic may cut to Number One for now, if there's one (iss::breaking_flush), and the last it has.
    flush: Option<i64>,
    flush_seen: Option<i64>,
    /// The time on the clock, in milliseconds; and when Smart-o-Matic will have seen enough of this channel, once it's made up
    /// its mind.
    now: u64,
    moves_at: Option<u64>,
    /// Why the console has been sent away, if it has.
    pub evicted: Option<&'static str>,
}

impl Tv {
    pub fn new(seed: u32, kept: Kept, has_game: bool) -> Tv {
        let mut tv = Tv {
            channel: CHANNELS.iter().position(|c| *c == kept.channel).unwrap_or(0),
            on: kept.on,
            shuffle: kept.shuffle,
            intro: Vec::new(),
            in_intro: false,
            intro_to: INTRO_TO,
            has_game,
            console_ready: has_game,
            left: 0,
            snow: 0,
            number: 0,
            collapse: 0,
            stays: 0,
            small: !kept.on,
            word: None,
            seed: seed | 1,
            tape: 0,
            logo: (3.0, 2.0),
            heading: (1.0, 1.0),
            color: 0,
            shape: None,
            drawn: None,
            evicted: None,
            card: Vec::new(),
            card_for: None,
            shown: 0,
            console: false,
            number_was_up: false,
            cast: Default::default(),
            iss: Default::default(),
            iss_ready: false,
            news: None,
            news_seen: None,
            flush: None,
            flush_seen: None,
            now: 0,
            moves_at: None,
        };
        tv.tuned();
        tv
    }

    /// Starting up: up through the channels from `from` to `to`, whatever's in the console, and in Smart-o-Matic from there on,
    /// however it was left: it stays on `to` for as long as that's worth, and then it's off on its own (`think` waits for the
    /// run to be over).
    pub fn start_intro(&mut self, from: u32, to: u32) {
        if !self.on {
            return;
        }
        self.shuffle = true;
        self.intro_to = if CHANNELS.contains(&to) { to } else { INTRO_TO };
        self.intro = intro(from, to).into_iter().rev().collect();
        self.in_intro = true;
        self.next_of_intro();
    }

    fn next_of_intro(&mut self) {
        match self.intro.pop() {
            Some((channel, ms)) => {
                self.tune(channel);
                self.left = ms;
            }
            None => {
                self.in_intro = false;
                self.tune(self.intro_to);
            }
        }
    }

    pub fn kept(&self) -> Kept {
        Kept { channel: CHANNELS[self.channel], shuffle: self.shuffle, on: self.on }
    }

    pub fn status(&self, game_on: bool) -> Status {
        Status { channel: CHANNELS[self.channel], tv_on: self.on, shuffle: self.shuffle, has_game: self.has_game, game_on, collapsed: self.small, ..Status::default() }
    }

    /// A game came or went, or the console did: `ready` says whether Smart-o-Matic may go there. A set already there stays, with no
    /// signal, until something moves it.
    pub fn set_game(&mut self, has_game: bool, ready: bool) {
        (self.has_game, self.console_ready) = (has_game, ready);
    }

    /// Whether Number One is switched on, so that Smart-o-Matic may go there.
    pub fn set_iss(&mut self, ready: bool) {
        self.iss_ready = ready;
    }

    /// The tank's rise whose news flash may break in now, if there's one (iss::breaking).
    pub fn set_news(&mut self, rise: Option<crate::iss::Rise>) {
        self.news = rise;
    }

    /// The flush that's just happened, if one has (iss::breaking_flush).
    pub fn set_flush(&mut self, flushed: Option<i64>) {
        self.flush = flushed;
    }

    /// Whether it's showing Number One, past the run through the channels.
    pub fn on_iss(&self) -> bool {
        self.on && !self.in_intro && CHANNELS[self.channel] == ISS
    }

    /// Plays one of Number One's bumps or shows, on its channel, now: as it's asked for. A set that's off is switched on for it.
    pub fn bump(&mut self, due: crate::iss::Due) {
        if !self.on {
            self.press(Button::TvPower);
        }
        self.pick(ISS);
        // Not the channel's number over it: it's what was asked for.
        self.snow = 0;
        self.number = 0;
        crate::log(format!("Number One: PTV plays {}, as asked", due.name()));
        self.iss.play(due, &crate::iss::now());
    }

    /// The tank Number One's tour is on, if it's on one.
    pub fn iss_tour(&self) -> Option<crate::iss::Tank> {
        self.iss.touring()
    }

    /// Whether it's on, and on the console's channel.
    pub fn on_console(&self) -> bool {
        self.on && CHANNELS[self.channel] == GAME
    }

    pub fn is_on(&self) -> bool {
        self.on
    }

    fn random(&mut self, below: u32) -> u32 {
        let mut x = self.seed;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.seed = x;
        (x >> 8) % below.max(1)
    }

    /// What time it is, in milliseconds: for the next frame.
    pub fn set_clock(&mut self, now: u64) {
        self.now = now;
    }

    /// Smart-o-Matic's part of a frame: a set that's on and left to itself moves on once it's seen enough, or at once to Number One
    /// when there's news, but not in the middle of the news. One that's off, held, or running through its channels starting up,
    /// forgets what it had in mind.
    fn think(&mut self) {
        if !self.on || self.in_intro || !self.shuffle {
            self.moves_at = None;
        } else if self.breaking_news() || self.breaking_flush() {
            // On Number One for the news, which counts as where it landed: it stays as long as it would have.
        } else if self.seen_enough() && !(CHANNELS[self.channel] == ISS && self.iss.flashing()) {
            self.wander();
        }
    }

    /// The tank's just gone up: a set in Smart-o-Matic on another channel cuts to Number One, where PTV NEWS breaks in. Each rise
    /// once; a set on the channel already has the flash there, after the drop's fallen in. Whether it's news at all, and whether
    /// anybody'd see the flash, is Number One's to say (iss::breaking): here, only that it's still news by this set's clock.
    fn breaking_news(&mut self) -> bool {
        let Some(rise) = self.news.filter(|r| self.iss_ready && self.news_seen != Some(r.seq) && r.news(self.now as i64)) else { return false };
        self.news_seen = Some(rise.seq);
        // There already: it stays for it, rather than wander off before its Number One's seen the rise.
        if CHANNELS[self.channel] == ISS {
            return true;
        }
        crate::log(format!("Number One: the tank went up, and a set in Smart-o-Matic cuts from channel {} to the news flash", CHANNELS[self.channel]));
        self.tune(ISS);
        self.iss.break_in(rise);
        true
    }

    /// The tank's just been flushed: a set in Smart-o-Matic on another channel cuts to Number One, where the alarm goes and
    /// the homage on a toilet plays (Number One's own doing, as for a set that was there). Each flush once.
    fn breaking_flush(&mut self) -> bool {
        let Some(flushed) = self.flush.filter(|f| self.iss_ready && self.flush_seen != Some(*f)) else { return false };
        self.flush_seen = Some(flushed);
        if CHANNELS[self.channel] != ISS {
            crate::log(format!("Number One: the tank's been flushed, and a set in Smart-o-Matic cuts from channel {} to it", CHANNELS[self.channel]));
            self.tune(ISS);
        }
        true
    }

    /// Whether Smart-o-Matic has seen enough of this channel. The first time it's asked on a channel, it makes up its mind: the
    /// channel's dwell, and a random while more, up to half of that.
    fn seen_enough(&mut self) -> bool {
        match self.moves_at {
            Some(at) => self.now >= at,
            None => {
                let worth = dwell(CHANNELS[self.channel]);
                self.moves_at = Some(self.now + worth + u64::from(self.random((worth / 2 + 1) as u32)));
                false
            }
        }
    }

    /// The channel just changed.
    fn tuned(&mut self) {
        self.snow = SNOW;
        self.number = NUMBER;
        self.word = None;
        self.drawn = None;
        self.shown = 0;
        self.moves_at = None;
        self.cast.restart();
        self.iss.restart();
    }

    fn tune(&mut self, channel: u32) {
        self.channel = CHANNELS.iter().position(|c| *c == channel).unwrap_or(0);
        self.tuned();
    }

    /// A channel picked from the list: it stays there.
    pub fn pick(&mut self, channel: u32) {
        if self.on && CHANNELS.contains(&channel) {
            self.intro.clear();
            self.in_intro = false;
            self.shuffle = false;
            self.tune(channel);
        }
    }

    fn step(&mut self, by: isize) {
        self.channel = (self.channel as isize + by).rem_euclid(CHANNELS.len() as isize) as usize;
        self.tuned();
    }

    /// A press on the remote.
    pub fn press(&mut self, button: Button) {
        self.intro.clear();
        self.in_intro = false;
        match button {
            Button::TvPower => {
                self.on = !self.on;
                self.collapse = if self.on { 0 } else { COLLAPSE };
                self.stays = STAYS_OFF;
                self.small = false;
                self.drawn = None;
                if self.on {
                    self.tuned();
                }
            }
            _ if !self.on => {}
            Button::ChannelUp => self.step(1),
            Button::ChannelDown => self.step(-1),
            Button::Shuffle => {
                self.shuffle = !self.shuffle;
                self.word = Some(if self.shuffle { SMART_ON } else { SMART_OFF });
                self.number = NUMBER;
                self.drawn = None;
            }
            Button::GamePower
            | Button::Mute
            | Button::AddTv
            | Button::Follow
            | Button::Stay
            | Button::Only
            | Button::QualityUp
            | Button::QualityDown
            | Button::NukeTv
            | Button::VolumeUp
            | Button::VolumeDown
            | Button::AddFavorite
            | Button::Video480
            | Button::Video720
            | Button::Video1080
            | Button::ConsoleOn
            | Button::ConsoleOff
            | Button::GameNext
            | Button::GamePrev
            | Button::ConsoleGame
            | Button::MoreSets
            | Button::FewerSets => {}
            Button::GameChannel => {
                self.shuffle = false;
                self.tune(GAME);
            }
        }
    }

    /// A click on the picture. Off, it turns it on. Otherwise it's the console, if there's a game running, or the set's on the
    /// console's channel with a game in it, on or off: its display pops out. Otherwise it's the next channel, or, on the
    /// console's own with no game at all, the news that there's none. Smart-o-Matic is left as it is: it was switched off by a
    /// click once, which nobody clicking for the next channel or for a game meant; its key's on the remote. One that's on
    /// goes on from wherever the click left the set.
    pub fn click(&mut self, game_on: bool) -> Clicked {
        if !self.on {
            self.press(Button::TvPower);
            return Clicked::Done;
        }
        if self.in_intro {
            self.intro.clear();
            self.in_intro = false;
            self.tune(self.intro_to);
            return Clicked::Done;
        }
        // Number One's: round the station's water, or, switched off, to where it's switched on.
        if CHANNELS[self.channel] == ISS {
            if !self.iss_ready {
                return Clicked::IssOff;
            }
            self.iss.tour();
            return Clicked::Done;
        }
        if self.has_game && (game_on || CHANNELS[self.channel] == GAME) {
            if CHANNELS[self.channel] != GAME {
                self.tune(GAME);
            }
            return Clicked::Play;
        }
        if CHANNELS[self.channel] == GAME && !self.has_game {
            return Clicked::NoGame;
        }
        self.step(1);
        Clicked::Done
    }

    /// Somewhere else. Captain Midnight is an event: it's rarer than the others.
    fn wander(&mut self) {
        let last = CHANNELS.len() - 1;
        loop {
            let pick = if self.random(6) == 0 { last } else { self.random(last as u32) as usize };
            if pick != self.channel && (CHANNELS[pick] != GAME || self.console_ready) && (CHANNELS[pick] != ISS || self.iss_ready) {
                self.channel = pick;
                break;
            }
        }
        self.tuned();
    }

    fn snow(&mut self, c: &mut Canvas) {
        for y in 0..c.h {
            for x in 0..c.w {
                let v = (self.random(256)) as u8;
                c.set(x, y, [v, v, v]);
            }
        }
    }

    fn bounce(&mut self, c: &mut Canvas, dt: i64) {
        c.fill(BLACK);
        let tall = (c.h * 2 / 5).max(4);
        if self.shape.as_ref().is_none_or(|s| s.height != tall) {
            self.shape = logo_shape(tall);
        }
        let Some(shape) = &self.shape else { return };
        // Pixels a millisecond: across the screen in about five seconds.
        let speed = c.h as f32 / 48.0 * 0.012 * dt as f32;
        let (room_x, room_y) = ((c.w.saturating_sub(shape.width)) as f32, (c.h.saturating_sub(shape.height)) as f32);
        let (mut x, mut y) = (self.logo.0 + self.heading.0 * speed, self.logo.1 + self.heading.1 * speed * 0.7);
        let mut hit = false;
        if x <= 0.0 || x >= room_x {
            self.heading.0 = -self.heading.0;
            x = x.clamp(0.0, room_x);
            hit = true;
        }
        if y <= 0.0 || y >= room_y {
            self.heading.1 = -self.heading.1;
            y = y.clamp(0.0, room_y);
            hit = true;
        }
        self.logo = (x, y);
        if hit {
            self.color = (self.color + 1) % LOGO_COLORS.len();
        }
        shape.draw(c, x, y, LOGO_COLORS[self.color]);
    }

    /// The card with the message on it, kept: only the tape's faults change from frame to frame.
    fn midnight_card(&mut self, w: usize, h: usize, message: bool) {
        if self.card_for == Some((w, h, message)) {
            return;
        }
        self.card_for = Some((w, h, message));
        self.card.resize(w * h * 4, 0);
        let mut c = Canvas { w, h, px: &mut self.card };
        bars(&mut c);
        if !message {
            return;
        }
        let scale = (h / 48).max(1);
        let pitch = h / MIDNIGHT.len();
        for (i, line) in MIDNIGHT.iter().enumerate() {
            let top = i * pitch + (pitch.saturating_sub(5 * scale)) / 2;
            // White on a dimmed band: at this size an outline would fill the gaps between the letters.
            for y in top.saturating_sub(1)..(top + 5 * scale + 1).min(h) {
                for at in (y * w * 4..(y + 1) * w * 4).step_by(4) {
                    for v in &mut c.px[at..at + 3] {
                        *v /= 2;
                    }
                }
            }
            let x = w.saturating_sub(text_width(line, scale)) / 2;
            c.text(line, x, top, scale, WHITE, false);
        }
    }

    /// On a tape: a row slips sideways now and then, and a band of noise rolls up the picture. The message comes up once
    /// the channel's number has gone.
    fn midnight(&mut self, c: &mut Canvas, message: bool, dt: i64) {
        let (w, h) = (c.w, c.h);
        self.midnight_card(w, h, message);
        self.tape = self.tape.wrapping_add(dt as u32);
        let band = h - 1 - (self.tape as usize / 130) % h;
        c.px.copy_from_slice(&self.card);
        for y in 0..h {
            // Rarely: letters here are five rows tall, and a row out of place is a letter lost.
            if self.random(300) == 0 {
                c.px[y * w * 4..(y + 1) * w * 4].rotate_left(4);
            }
            if y == band {
                for x in 0..w {
                    if self.random(4) == 0 {
                        let v = self.random(256) as u8;
                        c.set(x, y, [v, v, v]);
                    }
                }
            }
        }
    }

    fn no_signal(c: &mut Canvas) {
        c.fill([0, 0, 170]);
        let scale = (c.h / 48).max(1);
        for (i, word) in ["NO", "SIGNAL"].iter().enumerate() {
            let x = c.w.saturating_sub(text_width(word, scale)) / 2;
            c.text(word, x, (c.h / 2).saturating_sub(7 * scale) + i * 8 * scale, scale, WHITE, false);
        }
    }

    /// The set going off: the picture collapses to a line, then a dot, as a tube's did.
    fn collapsing(&self, c: &mut Canvas) {
        c.fill(BLACK);
        let k = self.collapse as f32 / COLLAPSE as f32;
        let (cx, cy) = (c.w / 2, c.h / 2);
        let half = ((c.w as f32 / 2.0) * k.min(0.6) / 0.6) as usize;
        for x in cx.saturating_sub(half)..(cx + half + 1).min(c.w) {
            c.set(x, cy, WHITE);
        }
    }

    /// Draws the next frame into `px`, if there's anything new, `dt` milliseconds after the last. `game` is the console's
    /// screen, if it's on.
    pub fn frame(&mut self, dt: i64, w: usize, h: usize, px: &mut [u8], game: Option<&Screen>) -> bool {
        let mut c = Canvas { w, h, px };
        self.think();
        if !self.on {
            if self.collapse > 0 {
                self.collapse -= dt;
                self.collapsing(&mut c);
                return true;
            }
            self.stays -= dt;
            self.small |= self.stays <= 0;
            let state = (u32::from(self.small), w, h);
            if self.drawn == Some(state) {
                return false;
            }
            self.drawn = Some(state);
            if self.small {
                put_away(&mut c, false, false);
            } else {
                c.fill(BLACK);
            }
            return true;
        }
        self.left -= dt;
        if self.in_intro && self.left <= 0 {
            self.next_of_intro();
        }
        let number_up = self.number > 0;
        self.number_was_up = number_up;
        self.number -= dt;
        let channel = CHANNELS[self.channel];
        self.console = channel == GAME && game.is_some();
        if self.snow > 0 {
            self.snow -= dt;
            self.snow(&mut c);
            self.drawn = None;
        } else {
            match channel {
                2 => {
                    // It holds still: only the number going away, or a new size, changes it.
                    let state = (u32::from(number_up), w, h);
                    if self.drawn == Some(state) {
                        return false;
                    }
                    self.drawn = Some(state);
                    bars(&mut c);
                }
                3 => self.bounce(&mut c, dt),
                4 => self.snow(&mut c),
                5 => {
                    if !self.cast.frame(dt, &mut c) && !number_up {
                        return false;
                    }
                }
                ISS => {
                    if !self.iss.frame(dt, &mut c, number_up, !self.in_intro) {
                        return false;
                    }
                }
                GAME => match game {
                    Some(screen) => {
                        screen.watch();
                        screen.want(w as u32, h as u32);
                        match screen.latest(self.shown, w as u32, h as u32, c.px) {
                            Some(n) => {
                                self.shown = n;
                                // What was drawn the last time there was no signal isn't what's there now.
                                self.drawn = None;
                            }
                            None if self.shown != 0 && !number_up => return false,
                            None if self.shown == 0 => Self::no_signal(&mut c),
                            None => {}
                        }
                    }
                    None => {
                        let state = (u32::from(number_up) + if self.evicted.is_some() { 4 } else { 2 }, w, h);
                        if self.drawn == Some(state) {
                            return false;
                        }
                        self.drawn = Some(state);
                        match self.evicted {
                            Some(why) => {
                                c.fill(BLACK);
                                evicted(&mut c, why);
                            }
                            None => Self::no_signal(&mut c),
                        }
                    }
                },
                _ => self.midnight(&mut c, !number_up, dt),
            }
        }
        if number_up {
            let scale = if self.word.is_some() { (h / 48).max(1) } else { (h / 24).max(1) };
            let text = self.word.map_or_else(|| channel.to_string(), str::to_string);
            let x = w.saturating_sub(text_width(&text, scale) + 2 * scale);
            c.text(&text, x, scale, scale, OSD_GREEN, true);
        }
        true
    }
}

impl Tv {
    /// How long until it next has something new to draw, in ms, after a frame that had nothing: 0, the next frame; None, not until
    /// something's done to it (a press, a click, a channel asked for, a new size), or something it's told changes. A frame that did
    /// have something may have more straight after (the snow's last, the number going), so the frame after one is always drawn.
    pub fn due(&self) -> Option<i64> {
        let soonest = |a: Option<i64>, b: Option<i64>| match (a, b) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
        if !self.on {
            if self.collapse > 0 {
                return Some(0);
            }
            // Put away at the end of its stay, and still from then on.
            return (!self.small).then_some(self.stays.max(0));
        }
        if self.snow > 0 {
            return Some(0);
        }
        let mut due = self.in_intro.then_some(self.left.max(0));
        due = soonest(due, self.moves_at.map(|at| at.saturating_sub(self.now) as i64));
        due = soonest(due, if self.number > 0 { Some(self.number) } else { self.number_was_up.then_some(0) });
        let channel = match CHANNELS[self.channel] {
            2 => None,
            5 => Some(self.cast.due()),
            ISS => Some(self.iss.due()),
            // The console's frames come when they come: looked for every frame.
            GAME => self.console.then_some(0),
            // The crab, static and Midnight move all the time.
            _ => Some(0),
        };
        soonest(due, channel)
    }
}

/// How long a set waits after a frame, in ms, before the next tick it draws on: none after one that drew (there may be more
/// straight after), and otherwise until it's due, at most `REST_MS`.
fn rest_after(drew: bool, tv: &Tv) -> u64 {
    if drew { 0 } else { tv.due().map_or(REST_MS, |d| (d.max(0) as u64).min(REST_MS)) }
}

/// What the sets share with what looks after them.
#[derive(Default)]
struct Shared {
    console: Mutex<Option<Arc<Screen>>>,
    game_pid: std::sync::atomic::AtomicU32,
    has_game: AtomicBool,
    game_on: AtomicBool,
    battery: AtomicBool,
    /// The machine's busy: frames can wait.
    busy: AtomicBool,
    /// Nothing's to be shown: the taskbar isn't ours just now.
    resting: AtomicBool,
    /// A game's in front: a set that's on says so, and draws nothing more until it's over.
    gaming: AtomicBool,
    /// A window covers the taskbar: a set holds its last picture, sending nothing, until it can be seen again.
    hidden: AtomicBool,
    /// Why the console has been sent away, if it has.
    console_evicted: Mutex<Option<&'static str>>,
    /// Somebody's picked up the controller since the game last started.
    played: AtomicBool,
    /// A set landing on the console's channel switches it on.
    autostart: AtomicBool,
    /// The console's display has been asked for, and the console isn't there to show one yet.
    pop: AtomicBool,
    /// The console's video mode, as the settings have it (which of `CONSOLE_VIDEO`); and one a remote's asked for since, and
    /// one more than which, until the settings have it too.
    video: AtomicU32,
    video_asked: AtomicU32,
    /// A set starting up runs through its channels, and from where to where.
    intro: AtomicBool,
    intro_from: std::sync::atomic::AtomicU32,
    intro_to: std::sync::atomic::AtomicU32,
    /// A remote has asked for one more set.
    add_tv: AtomicBool,
    /// The sets remotes have asked to see the back of.
    nuked: Mutex<Vec<String>>,
    /// How many sets there are: the console only runs while there's one.
    sets: AtomicUsize,
    /// What the game that's in the console is called.
    game_title: Mutex<String>,
    /// The speed demo the console's showing, as the TV's info lines say it for the PIMPBOX card (demos::showing): empty when it's
    /// showing none.
    game_demo: Mutex<String>,
    /// The settings file, for opening the settings on.
    config: Mutex<PathBuf>,
    state: Mutex<HashMap<String, Kept>>,
}

impl Shared {
    fn console(&self) -> Option<Arc<Screen>> {
        self.console.lock().ok()?.clone()
    }

    /// What the TVs were showing, written whole (a file half written would lose it all at the next start), and said when it can't be.
    fn save(&self) {
        let text = state_text(&self.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner), self.game_on.load(Ordering::Relaxed));
        if let Err(e) = crate::config::write_whole(&state_file(), text) {
            crate::log(format!("TV: couldn't keep what the TVs were showing: {e}"));
        }
    }
}

fn state_file() -> PathBuf {
    crate::config::beside_config("tv.txt")
}

/// Opens the settings on `page` (the PIMPBOX's, or the TV's), in front: a click got us here, and passes that on.
fn open_settings(config: &Path, page: &str) {
    use windows::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow;
    let Ok(me) = std::env::current_exe() else { return };
    match pms_spawn::apart(|| std::process::Command::new(me.with_file_name("pms-gui.exe")).arg(format!("--page={page}")).arg(config).spawn()) {
        Ok(gui) => {
            let _ = unsafe { AllowSetForegroundWindow(gui.id()) };
        }
        Err(e) => crate::log(format!("TV: couldn't open the settings: {e}")),
    }
}

fn state_text(sets: &HashMap<String, Kept>, game_on: bool) -> String {
    let mut lines: Vec<String> = sets.iter().map(|(name, k)| format!("{}\t{}\t{}\t{name}", k.channel, u8::from(k.shuffle), u8::from(k.on))).collect();
    lines.sort();
    lines.insert(0, format!("console\t{}", u8::from(game_on)));
    lines.join("\n") + "\n"
}

fn parse_state(text: &str) -> (HashMap<String, Kept>, bool) {
    let (mut sets, mut game_on) = (HashMap::new(), true);
    for line in text.lines() {
        let parts: Vec<&str> = line.split('\t').collect();
        match parts.as_slice() {
            ["console", on] => game_on = *on != "0",
            [channel, shuffle, on, name] => {
                if let Ok(channel) = channel.parse() {
                    sets.insert(name.to_string(), Kept { channel: renumbered(channel), shuffle: *shuffle != "0", on: *on != "0" });
                }
            }
            _ => {}
        }
    }
    (sets, game_on)
}

/// Where a set's pictures go: straight to the taskbar on a surface of the daemon's (straight.rs), once Explorer's said it's showing
/// that; until then, and whenever it can't be, through the screen's memory as ever.
#[derive(Default)]
struct Out {
    straight: Option<crate::straight::Straight>,
    /// One being made, on a thread of its own: what it made, once it's done.
    making: Option<std::sync::mpsc::Receiver<Result<crate::straight::Straight, String>>>,
    /// When a picture last went up, for `idle`.
    shown_at: Option<Instant>,
    /// The surface's offer (`offer_surface`): its number, 0 none; and whether Explorer's showing it.
    offer: u64,
    direct: bool,
    /// While it is, the size of the see-through picture last put in the screen's memory, for its bitmap.
    cleared: Option<(u32, u32)>,
    /// The size of the last picture, which the caller keeps: for going back to the usual way with it.
    last: Option<(u32, u32)>,
    /// When to try a surface again, after one couldn't be had or shown; and how many times that's been, for how long to wait.
    retry_at: Option<Instant>,
    failures: u32,
}

impl Out {
    /// Puts up the picture `px`, `w` by `h`.
    fn show(&mut self, name: &str, screen: &Screen, w: u32, h: u32, px: &[u8]) {
        self.last = Some((w, h));
        self.shown_at = Some(Instant::now());
        if self.straight.is_none() {
            // Made on a thread of its own: until it's there, and Explorer's showing it, the pictures go the usual way.
            if let Some(making) = &self.making {
                match making.try_recv() {
                    Ok(Ok(s)) => {
                        self.offer = screen.offer_surface(std::process::id(), s.handle());
                        (self.straight, self.making) = (Some(s), None);
                    }
                    Ok(Err(e)) => self.give_up(name, screen, px, &e),
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => self.give_up(name, screen, px, "its thread went"),
                    Err(std::sync::mpsc::TryRecvError::Empty) => {}
                }
            } else if self.retry_at.is_none_or(|at| Instant::now() >= at) {
                self.retry_at = None;
                self.making = Some(crate::straight::Straight::make(w, h));
            }
        }
        if let Some(s) = &mut self.straight
            && let Err(e) = s.present(w, h, px)
        {
            self.give_up(name, screen, px, &e);
        }
        self.follow(name, screen, px);
        if !self.direct {
            screen.publish(w, h, px);
        } else if self.cleared != Some((w, h)) {
            // The surface has it: the bitmap over it shows nothing, and so stays as it is for every frame after.
            screen.publish(w, h, &vec![0; (w * h * 4) as usize]);
            self.cleared = Some((w, h));
        }
    }

    /// What Explorer's made of the offer, as far as it's said: straight, once it's showing it; and back to the usual way at once
    /// with `px`, the picture that's up, if it's said it can't (a new TAP that won't, say), with another try in a while.
    fn follow(&mut self, name: &str, screen: &Screen, px: &[u8]) {
        if self.offer == 0 {
            return;
        }
        match screen.answer(self.offer) {
            Some(true) if !self.direct => {
                crate::log(format!("TV `{name}`: its picture goes to the taskbar straight from the GPU"));
                (self.direct, self.cleared, self.failures) = (true, None, 0);
            }
            Some(false) => self.give_up(name, screen, px, "Explorer couldn't show it"),
            _ => {}
        }
    }

    /// No surface, for now: the picture goes the usual way, `px` straight away if Explorer was showing the surface, and the
    /// surface is withdrawn. Another's tried in a minute, then twice as long each time, up to an hour.
    fn give_up(&mut self, name: &str, screen: &Screen, px: &[u8], why: &str) {
        if self.direct
            && let Some((w, h)) = self.last
        {
            screen.publish(w, h, px);
        }
        if self.offer != 0 {
            screen.offer_surface(0, 0);
        }
        let wait = Duration::from_secs(60 << self.failures.min(6)).min(Duration::from_secs(3600));
        crate::log(format!("TV `{name}`: its picture goes the usual way, not straight to the taskbar ({why}); trying again in {} min", wait.as_secs() / 60));
        self.failures += 1;
        (self.straight, self.making, self.offer, self.direct, self.cleared, self.retry_at) = (None, None, 0, false, None, Some(Instant::now() + wait));
    }

    /// No new picture this time round: one that's shown none for `LET_GO` lets its surface go, the picture that's up, `px`, going
    /// back the usual way first, and the device with the last set's. Its next picture makes another.
    fn idle(&mut self, screen: &Screen, px: &[u8]) {
        if (self.straight.is_none() && self.making.is_none()) || self.shown_at.is_some_and(|at| at.elapsed() < LET_GO) {
            return;
        }
        if self.direct
            && let Some((w, h)) = self.last.filter(|(w, h)| px.len() == (w * h * 4) as usize)
        {
            screen.publish(w, h, px);
        }
        if self.offer != 0 {
            screen.offer_surface(0, 0);
        }
        (self.straight, self.making, self.offer, self.direct, self.cleared) = (None, None, 0, false, None);
    }

    /// The set's going: its surface goes with it.
    fn stop(&mut self, screen: &Screen) {
        if self.offer != 0 {
            screen.offer_surface(0, 0);
        }
        (self.straight, self.making) = (None, None);
    }
}

fn run(name: &str, stop: &AtomicBool, shared: &Shared) {
    let screen = match Screen::create(name) {
        Ok(s) => s,
        Err(e) => {
            crate::log(format!("TV `{name}`: {e}"));
            return;
        }
    };
    // A surface offered before (by a daemon before this one, whose screen Explorer kept) is no more: this one offers its own.
    if screen.surface().2 != 0 {
        screen.offer_surface(0, 0);
    }
    let mut out = Out::default();
    let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.subsec_nanos());
    let kept = shared.state.lock().ok().and_then(|s| s.get(name).copied()).unwrap_or_default();
    let mut tv = Tv::new(seed, kept, shared.has_game.load(Ordering::Relaxed));
    if shared.intro.load(Ordering::Relaxed) {
        tv.start_intro(shared.intro_from.load(Ordering::Relaxed), shared.intro_to.load(Ordering::Relaxed));
    }
    let mut clicks = screen.clicks();
    let mut pressed = BUTTONS.map(|b| screen.presses(b));
    let mut px = Vec::new();
    let (mut last, mut touched) = (Instant::now(), Instant::now());
    // Left there is not arriving: it mustn't undo switching the console off, then or at the next start.
    let mut on_console = tv.on_console();
    // What its remote's been told: whether nuking this set would end the game, and what's in the console.
    let mut said = String::new();
    // While a game's in front, the size its picture saying so was drawn at.
    let mut rested: Option<(u32, u32)> = None;
    // What Number One's card says, when that was, and on which tank of its tour.
    let mut iss_said: Option<(Instant, Option<crate::iss::Tank>, String)> = None;
    while !stop.load(Ordering::Relaxed) {
        // Explorer may have changed its mind about the surface while the set rested (a new TAP that won't take it).
        out.follow(name, &screen, &px);
        let (has_game, game_on, battery) = (shared.has_game.load(Ordering::Relaxed), shared.game_on.load(Ordering::Relaxed), shared.battery.load(Ordering::Relaxed));
        let autostart = shared.autostart.load(Ordering::Relaxed);
        tv.set_game(has_game, has_game && (game_on || autostart));
        tv.set_iss(crate::iss::switched_on());
        tv.set_news(crate::iss::breaking());
        tv.set_flush(crate::iss::breaking_flush());
        tv.evicted = shared.console_evicted.lock().ok().and_then(|e| *e);
        let mut changed = false;
        // The console's been asked for by name, as opposed to come across: with no game, that's the way to the games.
        let mut asked = false;
        for (i, button) in BUTTONS.iter().enumerate() {
            let now = screen.presses(*button);
            if now != pressed[i] {
                pressed[i] = now;
                changed = true;
                match button {
                    Button::GamePower if has_game => shared.game_on.store(!game_on, Ordering::Relaxed),
                    Button::GamePower | Button::GameChannel => asked = true,
                    Button::AddTv => shared.add_tv.store(true, Ordering::Relaxed),
                    // Another game in the console: the next there is, or the one before, round and round. It's kept, as
                    // the settings' choice of game is.
                    Button::GameNext | Button::GamePrev => {
                        let games = crate::wads::list();
                        let now = crate::wads::chosen().and_then(|w| w.file_name().map(|n| n.to_string_lossy().into_owned()));
                        if let Some(at) = now.and_then(|now| games.iter().position(|g| g.eq_ignore_ascii_case(&now)))
                            && games.len() > 1
                        {
                            let to = (at + if *button == Button::GameNext { 1 } else { games.len() - 1 }) % games.len();
                            if let Err(e) = crate::wads::choose(&games[to]) {
                                crate::log(format!("console: couldn't choose {}: {e}", games[to]));
                            }
                        }
                    }
                    // The console's told straight away, if it's on: its picture changes size as it is. And the settings are
                    // told, for the next time it's switched on.
                    Button::Video480 | Button::Video720 => {
                        let which = u32::from(*button == Button::Video720);
                        shared.video.store(which, Ordering::Relaxed);
                        shared.video_asked.store(which + 1, Ordering::Relaxed);
                        if let Ok(console) = Screen::open(CONSOLE) {
                            console.press(*button);
                        }
                    }
                    Button::NukeTv => {
                        if let Ok(mut nuked) = shared.nuked.lock() {
                            nuked.push(name.to_string());
                        }
                    }
                    _ => {}
                }
                tv.press(*button);
            }
        }
        if let Some(channel) = screen.take_tune() {
            // One of Number One's bumps, asked for: on its channel, now.
            if channel >= pms_screen::BUMP {
                tv.bump(crate::iss::asked_for(channel - pms_screen::BUMP));
            } else {
                tv.pick(channel);
                asked |= channel == GAME;
            }
            changed = true;
        }
        // Its picture, while it's on. Sent away to make room, it's switched off but still there: then it's the sad set that
        // goes up, saying why, and not the dark the console's putting out.
        let console = shared.console().filter(|_| game_on && tv.evicted.is_none());
        if screen.clicks() != clicks {
            clicks = screen.clicks();
            changed = true;
            match tv.click(game_on) {
                // The console's display pops out, on or off. If it's never been on, it has to be brought out first.
                Clicked::Play => match shared.console() {
                    Some(console) => {
                        console.click();
                        if game_on {
                            shared.played.store(true, Ordering::Relaxed);
                        }
                    }
                    None => shared.pop.store(true, Ordering::Relaxed),
                },
                Clicked::NoGame => asked = true,
                Clicked::IssOff => {
                    if let Ok(config) = shared.config.lock() {
                        open_settings(&config, "tv");
                    }
                }
                Clicked::Done => {}
            }
        }
        // However it got to the console's channel, arriving switches the console on, if that's what's wanted.
        let arrived = tv.on_console() && !on_console;
        on_console = tv.on_console();
        let running = has_game && shared.game_on.load(Ordering::Relaxed);
        if !running && has_game && autostart && arrived {
            shared.game_on.store(true, Ordering::Relaxed);
            changed = true;
        } else if !has_game
            && asked
            && tv.is_on()
            && let Ok(config) = shared.config.lock()
        {
            open_settings(&config, "pimpbox");
        }
        if changed {
            touched = Instant::now();
            // What was just done starts now (the snow, the picture collapsing, a new channel's number), not at the last frame, which
            // for a set that was resting is a while ago.
            last = touched;
            if let Ok(mut state) = shared.state.lock() {
                state.insert(name.to_string(), tv.kept());
            }
            shared.save();
        }
        tv.set_clock(pms_screen::now_ms());
        let alone = shared.sets.load(Ordering::Relaxed) == 1 && shared.game_pid.load(Ordering::Relaxed) != 0;
        // And, for the console's own tooltip, what's in it and why it's gone, if it has.
        let title = shared.game_title.lock().map(|t| t.clone()).unwrap_or_default();
        let demo = shared.game_demo.lock().map(|t| t.clone()).unwrap_or_default();
        let video = crate::config::CONSOLE_VIDEO.get(shared.video.load(Ordering::Relaxed) as usize).copied().unwrap_or_default();
        let mut info = format!("alone\t{}\ngame\t{title}\nevicted\t{}\nvideo\t{video}\n{demo}", u8::from(alone), tv.evicted.unwrap_or_default());
        // On Number One's channel, what its card beside the remote says.
        // Said again each second, as it says how long ago, and when the tour moves on.
        if tv.on_iss() {
            if iss_said.as_ref().is_none_or(|(at, tour, _)| at.elapsed() >= Duration::from_secs(1) || *tour != tv.iss_tour()) {
                iss_said = Some((Instant::now(), tv.iss_tour(), crate::iss::remote_lines(tv.iss_tour())));
            }
            if !info.ends_with('\n') {
                info.push('\n');
            }
            info.push_str(iss_said.as_ref().map_or("", |(.., lines)| lines.as_str()));
        } else {
            iss_said = None;
        }
        if said != info {
            screen.set_info(&info);
            said = info;
        }
        // On the console, with the console on and putting out a wide picture, the set's wide too.
        let on = shared.game_on.load(Ordering::Relaxed);
        let wide = tv.on_console() && on && tv.has_game && shared.video.load(Ordering::Relaxed) != 0;
        screen.set_status(Status { wide, ..tv.status(on) });
        screen.set_also(shared.game_pid.load(Ordering::Relaxed));
        // A game's in front: one picture saying so, on a set that's on, and nothing more until it's over. Its remote still works.
        if shared.gaming.load(Ordering::Relaxed) && tv.on && !shared.resting.load(Ordering::Relaxed) {
            if let Some((w, h)) = screen.wanted().filter(|size| rested != Some(*size)) {
                px.resize((w * h * 4) as usize, 0);
                let mut c = Canvas { w: w as usize, h: h as usize, px: &mut px };
                c.fill(BLACK);
                evicted(&mut c, "GAME ON");
                out.show(name, &screen, w, h, &px);
                rested = Some((w, h));
            } else {
                out.idle(&screen, &px);
            }
            last = Instant::now();
            screen.rest(REST_MS);
            continue;
        }
        if rested.take().is_some() {
            // Back from the game: the next frame is a whole new one.
            tv.drawn = None;
        }
        // Nothing to draw for until something's showing it; and on battery, a set left alone sleeps on its last picture.
        let asleep = shared.resting.load(Ordering::Relaxed) || shared.hidden.load(Ordering::Relaxed) || (battery && touched.elapsed() > AWAKE);
        let Some((w, h)) = screen.wanted().filter(|_| !asleep) else {
            out.idle(&screen, &px);
            last = Instant::now();
            screen.rest(REST_MS);
            continue;
        };
        // A rest, and a tick at the slowest rate after it, is the longest between frames that's meant.
        let dt = last.elapsed().as_millis().min(u128::from(REST_MS) + 100) as i64;
        last = Instant::now();
        px.resize((w * h * 4) as usize, 0);
        let drew = tv.frame(dt, w as usize, h as usize, &mut px, console.as_deref());
        if drew {
            out.show(name, &screen, w, h, &px);
        } else {
            out.idle(&screen, &px);
        }
        let rate = if battery {
            BATTERY_FPS
        } else if shared.busy.load(Ordering::Relaxed) {
            BUSY_FPS
        } else {
            FPS
        };
        // To the tick of the clock every set keeps when it next has something to draw: sets that move then move together, and cost
        // the taskbar a frame between them. One holding still rests, looking in every so often for what it's told, and a poke from
        // the taskbar (a click, a press, a channel, a new size) wakes it at once.
        let wait = rest_after(drew, &tv);
        let now = pms_screen::now_ms();
        screen.rest(pms_screen::tick(now, rate, wait) - now);
    }
    out.stop(&screen);
}

/// The sets, one for each `screen` meter, and the console behind them.
#[derive(Default)]
pub struct Screens {
    sets: Vec<(String, JoinHandle<()>, Arc<AtomicBool>)>,
    shared: Arc<Shared>,
    game: Option<pms_spawn::Child>,
    /// What's in the console.
    playing: Option<std::path::PathBuf>,
    loaded: bool,
    load: crate::load::Load,
    /// When the game ended by itself lately: one that keeps falling over stays off.
    falls: Vec<Instant>,
    twatch: crate::twatch::Group,
    /// The console is staying though memory is short, and whether that's yet to be said.
    spared: bool,
    spared_news: bool,
    /// The console's there, but switched off: dark, with no game going, and its display still there if it was out.
    game_off: bool,
    /// The video mode the console that's there was last told of.
    game_video: String,
    /// Whether the game's to be sandboxed, as the settings say; and whether the console that's there was started so.
    poom_sandboxed: bool,
    game_sandboxed: bool,
    /// When the console's in efficiency mode, as the settings say; and as the console that's there was told.
    poom_efficient: String,
    game_efficient: String,
    /// The last lines the game wrote to its stderr: a panic says why there, and nowhere else.
    game_said: Arc<Mutex<std::collections::VecDeque<String>>>,
}

/// What the remotes have asked for that goes in the settings.
#[derive(Default, PartialEq, Debug)]
pub struct Asked {
    pub add_tv: bool,
    /// The TVs to take off the taskbar.
    pub nuked: Vec<String>,
    /// The console's video mode, now.
    pub video: Option<&'static str>,
}

impl Screens {
    fn stop_game(&mut self) {
        if let Ok(mut console) = self.shared.console.lock() {
            *console = None;
        }
        if let Ok(mut demo) = self.shared.game_demo.lock() {
            demo.clear();
        }
        self.shared.game_pid.store(0, Ordering::Relaxed);
        if let Some(mut game) = self.game.take() {
            // An instrumented build (PGO training) lets it go instead: it goes with the daemon, ending as a program does, which
            // is when it writes what it recorded.
            if cfg!(pms_pgo) {
                return drop(game);
            }
            game.kill();
            game.wait();
        }
    }

    pub fn stop(&mut self) {
        for (_, thread, stop) in self.sets.drain(..) {
            stop.store(true, Ordering::Relaxed);
            let _ = thread.join();
        }
        self.twatch.stop();
        self.stop_game();
        self.shared.save();
    }

    /// Switches the console that's there on or off: a word to it, on its screen. Off, its game ends and it's dark.
    fn power(&mut self, on: bool) {
        if self.game_off != on {
            return;
        }
        if let Some(console) = self.shared.console() {
            console.press(if on { Button::ConsoleOn } else { Button::ConsoleOff });
            self.game_off = !on;
            // Off, there's no game to have been played; and the one that starts when it's on again hasn't been.
            self.shared.played.store(false, Ordering::Relaxed);
            crate::log(format!("console: switched {}", if on { "on" } else { "off" }));
        }
    }

    /// Starts the console, with `wad` in it, putting out a picture in the `video` mode: switched on, or off (for its display).
    ///
    /// It's a helper (pms-spawn): in a job of its own that ends with the daemon, with room for one more process, the game,
    /// and no console. Its screen is made here and handed to it.
    fn start_game(&mut self, wad: &Path, video: &str, on: bool) {
        let Ok(me) = std::env::current_exe() else { return };
        let exe = me.with_file_name(crate::parts::PIMPBOX);
        let saves = crate::wads::saves();
        if !exe.is_file() {
            return crate::parts::found_missing(crate::parts::PIMPBOX);
        }
        // Without its game the console still comes on, and says it can't play: but that's said here too.
        if !crate::parts::here(crate::parts::POOM) {
            crate::parts::found_missing(crate::parts::POOM);
        }
        if std::fs::create_dir_all(&saves).is_err() {
            return;
        }
        let screen = match Screen::create(CONSOLE) {
            Ok(s) => Arc::new(s),
            Err(e) => return crate::log(format!("console: {e}")),
        };
        let (mapping, event) = screen.handles();
        let (mapping, event) = match (pms_spawn::Shared::new(mapping), pms_spawn::Shared::new(event)) {
            (Ok(m), Ok(e)) => (m, e),
            (Err(e), _) | (_, Err(e)) => return crate::log(format!("console: {e}")),
        };
        let command = pms_spawn::Command::new(&exe)
            .arg(wad)
            .arg(format!("handles:{}:{}", mapping.number(), event.number()))
            .arg(std::process::id().to_string())
            .arg(video)
            .arg(if on { "on" } else { "off" })
            .arg(crate::wads::shaders())
            .args(["--language", crate::lang::language().code])
            .args(["--efficient", &self.poom_efficient])
            .current_dir(&saves)
            .inherit(&mapping)
            .inherit(&event)
            .stderr(pms_spawn::Stdio::Piped)
            .processes(2)
            .children(true)
            // An instrumented build (PGO training) has to end as a program does, with the daemon, to write what it recorded.
            .ends_with_parent(!cfg!(pms_pgo));
        // The game in its sandbox: the console's told which, and starts it in it. If it can't be made, there's no game, rather
        // than one that isn't in the sandbox the settings asked for.
        let command = if self.poom_sandboxed {
            let wads = crate::wads::dir();
            match crate::sandbox::container(crate::sandbox::Helper::Poom, &[(&wads, false), (&saves, true)], false) {
                Ok(c) => {
                    let hex = |bytes: &[u8]| bytes.iter().map(|b| format!("{b:02x}")).collect::<String>();
                    let caps = c.capabilities.iter().map(|s| hex(s)).collect::<Vec<_>>().join(",");
                    command.args(["--poom-sandbox".to_string(), hex(&c.sid), caps, u8::from(c.lpac).to_string()]).arg(&c.folder)
                }
                Err(e) => {
                    crate::sandbox::said(crate::sandbox::Helper::Poom, &e);
                    return crate::log(format!("console: the game's sandbox couldn't be made, so there's no game: {e}"));
                }
            }
        } else {
            command
        };
        let spawned = command.spawn();
        if spawned.is_ok() && self.poom_sandboxed {
            crate::sandbox::said(crate::sandbox::Helper::Poom, "");
        }
        if spawned.is_ok()
            && let Ok(mut console) = self.shared.console.lock()
        {
            *console = Some(screen);
        }
        self.game_sandboxed = self.poom_sandboxed;
        self.game_efficient = self.poom_efficient.clone();
        match spawned {
            Ok(mut child) => {
                // The last lines are kept, and only said if it falls over: enough to reach back past a backtrace to the panic.
                const KEPT: usize = 200;
                if let Some(err) = child.stderr.take() {
                    let said = self.game_said.clone();
                    let shared = self.shared.clone();
                    if let Ok(mut s) = said.lock() {
                        s.clear();
                    }
                    std::thread::spawn(move || {
                        for line in std::io::BufRead::lines(std::io::BufReader::new(err)).map_while(Result::ok) {
                            // What the console says for the record goes on it now: a game falling over in it doesn't end it.
                            if let Some(said) = line.strip_prefix("pms-pimpbox: ") {
                                crate::log(format!("console: {said}"));
                                // A game that's just been started, by the console itself or by its being switched on, is
                                // one nobody's played yet: it's the one before it that was.
                                if said == "POOM started" {
                                    shared.played.store(false, Ordering::Relaxed);
                                }
                                // Which speed demo it's showing, if any: for the PIMPBOX card.
                                if let Some(file) = said.strip_prefix("POOM shows ")
                                    && let Ok(mut demo) = shared.game_demo.lock()
                                {
                                    *demo = crate::demos::showing(std::path::Path::new(file));
                                }
                                // And one somebody's pressed a key at, in the console's window, has been: however long
                                // ago the window was opened, and whichever game was in it then.
                                if said == "POOM played" {
                                    shared.played.store(true, Ordering::Relaxed);
                                }
                            }
                            if let Ok(mut s) = said.lock() {
                                if s.len() == KEPT {
                                    s.pop_front();
                                }
                                s.push_back(line);
                            }
                        }
                    });
                }
                crate::log(format!("console: playing {}", wad.file_name().unwrap_or_default().to_string_lossy()));
                self.shared.game_pid.store(child.id(), Ordering::Relaxed);
                self.shared.played.store(false, Ordering::Relaxed);
                self.game = Some(child);
                self.game_off = !on;
                self.game_video = video.to_string();
                self.playing = Some(wad.to_path_buf());
            }
            Err(e) => crate::log(format!("console: {e}")),
        }
    }

    /// What the remotes have asked for, since this was last asked. A nuked set leaves nothing behind to come back to.
    pub fn take_asked(&self) -> Asked {
        let nuked = self.shared.nuked.lock().map(|mut n| std::mem::take(&mut *n)).unwrap_or_default();
        if !nuked.is_empty()
            && let Ok(mut state) = self.shared.state.lock()
        {
            state.retain(|name, _| !nuked.contains(name));
            drop(state);
            self.shared.save();
        }
        let video = self.shared.video_asked.swap(0, Ordering::Relaxed).checked_sub(1).and_then(|which| crate::config::CONSOLE_VIDEO.get(which as usize).copied());
        Asked { add_tv: self.shared.add_tv.swap(false, Ordering::Relaxed), nuked, video }
    }

    /// Whether the console has just been spared, since this was last asked.
    pub fn take_spared(&mut self) -> bool {
        std::mem::take(&mut self.spared_news)
    }

    /// Keeps the sets and the console as they should be. Every second or so. `path` is where `config` came from. `dark` is only for
    /// the Twatch sets: the console carries on as it was, whatever the display's doing. Short of memory, it isn't so lucky.
    /// `pressure.hidden`: a window covers the taskbar, so nothing on it can be seen. Sets stop drawing, and Twatch TVs do as they do
    /// with the display off.
    pub fn update(&mut self, config: &crate::config::Config, path: &Path, active: bool, battery: bool, dark: bool, pressure: crate::pressure::Pressure) {
        let video = config.console_video.as_str();
        let hidden = pressure.hidden;
        self.shared.hidden.store(hidden, Ordering::Relaxed);
        // A game's only made way for when the settings say so.
        let pressure = crate::pressure::Pressure { game: pressure.game && config.rest_for_games, ..pressure };
        self.shared.gaming.store(pressure.game, Ordering::Relaxed);
        if let Ok(mut known) = self.shared.config.lock()
            && *known != path
        {
            *known = path.to_path_buf();
        }
        let tv = |m: &&crate::config::MeterSpec| m.style == crate::config::Style::Screen && m.set.as_deref() != Some("twatch");
        let names: Vec<&String> = config.meters.iter().filter(tv).map(|m| &m.label).collect();
        self.shared.sets.store(names.len(), Ordering::Relaxed);
        if !self.loaded {
            self.loaded = true;
            let (sets, game_on) = parse_state(&std::fs::read_to_string(state_file()).unwrap_or_default());
            if let Ok(mut state) = self.shared.state.lock() {
                *state = sets;
            }
            self.shared.game_on.store(game_on, Ordering::Relaxed);
        }
        self.shared.battery.store(battery, Ordering::Relaxed);
        crate::iss::follow(config, names.len(), battery);
        let was = self.shared.busy.swap(self.load.busy(Instant::now()), Ordering::Relaxed);
        if self.shared.busy.load(Ordering::Relaxed) != was {
            crate::log(format!("TV: {} fps, as the PC is {}", if was { FPS } else { BUSY_FPS }, if was { "quiet again" } else { "busy" }));
        }
        self.shared.resting.store(!active, Ordering::Relaxed);
        self.shared.autostart.store(config.console_autostart, Ordering::Relaxed);
        // The game's sandbox, switched on or off: the console starts again, so that the game's started the new way.
        self.poom_sandboxed = config.sandboxed(crate::sandbox::Helper::Poom);
        // Speed demos: kept up to date while they're wanted (now and then, on a thread of its own). The console finds what plays
        // itself, each time it starts its game.
        crate::demos::keep_up(config, self.game.is_some() && !self.game_off);
        if self.game.is_some() && self.game_sandboxed != self.poom_sandboxed {
            crate::log(format!("console: the game's sandbox is switched {}: starting it again", if self.poom_sandboxed { "on" } else { "off" }));
            self.stop_game();
        }
        // So too when it's in efficiency mode: the console's the one that knows when its window's open.
        self.poom_efficient = config.efficiency.clone().unwrap_or_default().pimpbox;
        if !crate::config::PIMPBOX_EFFICIENT.contains(&self.poom_efficient.as_str()) {
            self.poom_efficient = crate::config::Efficiency::default().pimpbox;
        }
        if self.game.is_some() && self.game_efficient != self.poom_efficient {
            crate::log(format!("console: efficiency mode is now \"{}\": starting it again", self.poom_efficient));
            self.stop_game();
        }
        // Only what the settings say, unless a remote is ahead of them.
        if self.shared.video_asked.load(Ordering::Relaxed) == 0 {
            self.shared.video.store(crate::config::CONSOLE_VIDEO.iter().position(|v| *v == config.console_video).unwrap_or(0) as u32, Ordering::Relaxed);
        }
        self.shared.intro.store(config.tv_intro, Ordering::Relaxed);
        self.shared.intro_from.store(config.tv_intro_from, Ordering::Relaxed);
        self.shared.intro_to.store(config.tv_intro_to, Ordering::Relaxed);
        self.twatch.update(config, active, battery, self.shared.busy.load(Ordering::Relaxed), dark || hidden, pressure);
        let short = pressure.console();
        let evicted = console_evicted(short, self.game.is_some(), self.shared.played.load(Ordering::Relaxed));
        // Once for each time memory runs short.
        let spared = short.is_some() && evicted.is_none();
        if spared && !self.spared {
            if pressure.game {
                // Nothing to tell anybody: it rests anyway, with no set watching it.
                crate::log("console: a game's in front, but it keeps running, resting: someone's been playing it");
            } else {
                crate::log("console: memory is low, but it keeps running: someone's been playing it");
                self.spared_news = true;
            }
        }
        self.spared = spared;
        if let Ok(mut said) = self.shared.console_evicted.lock() {
            *said = evicted;
        }
        if let Some(game) = &mut self.game
            && let Some(code) = game.try_wait()
        {
            // Quit from its menu ends it too, and a fresh start is what's wanted then.
            crate::log(format!("console: the game stopped (exit code {code:#x})"));
            if code != 0
                && let Ok(said) = self.game_said.lock()
            {
                // What it said, without a backtrace's frames: the panic, where it was, and the last word.
                let frame = |l: &str| {
                    let l = l.trim_start();
                    l.split_once(':').is_some_and(|(n, rest)| n.chars().all(|c| c.is_ascii_digit()) && rest.trim_start().starts_with("0x")) || l.starts_with("at ")
                };
                let words: Vec<&String> = said.iter().filter(|l| !l.trim().is_empty() && !frame(l)).collect();
                for line in words.iter().rev().take(10).rev() {
                    crate::log(format!("console said: {line}"));
                }
            }
            self.stop_game();
            let now = Instant::now();
            self.falls.retain(|t| now.duration_since(*t) < Duration::from_secs(120));
            self.falls.push(now);
        }
        // Looked for only with a TV to play it on: it's a listing of the folder and a read of a file, once a second at the most
        // (this runs every turn of the daemon's loop).
        let wad = (self.falls.len() < 3 && !names.is_empty()).then(crate::wads::chosen_lately).flatten();
        self.shared.has_game.store(wad.is_some(), Ordering::Relaxed);
        let title = wad.as_ref().and_then(|w| w.file_name()).map(|n| crate::wads::title(&n.to_string_lossy())).unwrap_or_default();
        if let Ok(mut known) = self.shared.game_title.lock()
            && *known != title
        {
            *known = title;
        }
        let wanted = self.shared.game_on.load(Ordering::Relaxed) && evicted.is_none();
        match wad {
            // Another game chosen: out with the old cartridge. The console's told, and stays as it is, on or off: on, it
            // comes back on with the new one by itself.
            Some(wad) if self.game.is_some() && self.playing.as_ref() != Some(&wad) => {
                if let Some(console) = self.shared.console() {
                    console.set_info(&format!("wad\t{}\n", wad.display()));
                    console.press(Button::ConsoleGame);
                    crate::log(format!("console: now playing {}", wad.file_name().unwrap_or_default().to_string_lossy()));
                    self.shared.played.store(false, Ordering::Relaxed);
                    self.playing = Some(wad);
                }
            }
            // The settings say another video mode than the console's in: it's told, on or off, and changes as it is.
            Some(_) if self.game.is_some() && self.game_video != video && self.shared.console().is_some() => {
                let key = match video {
                    "720p" => Button::Video720,
                    "1080i" => Button::Video1080,
                    _ => Button::Video480,
                };
                if let Some(console) = self.shared.console() {
                    console.press(key);
                }
                self.game_video = video.to_string();
            }
            Some(wad) if wanted && self.game.is_none() => self.start_game(&wad, video, true),
            // On, when it's wanted on; off, when it isn't. Off, it's still there, and so is its display if that's out.
            Some(_) if wanted => self.power(true),
            // Its display's been asked for, and it's never been on: it's brought out switched off.
            Some(wad) if self.game.is_none() && self.shared.pop.load(Ordering::Relaxed) => self.start_game(&wad, video, false),
            Some(_) if self.game.is_some() => self.power(false),
            None if self.game.is_some() => self.stop_game(),
            _ => {}
        }
        if self.game.is_some()
            && let Ok(mut console) = self.shared.console.lock()
        {
            if console.is_none() {
                *console = Screen::open(CONSOLE).ok().map(Arc::new);
            }
            if let Some(console) = console.as_ref()
                && self.shared.pop.swap(false, Ordering::Relaxed)
            {
                console.click();
            }
        }
        // A set whose meter went stops; a new one starts.
        let (keep, gone): (Vec<_>, Vec<_>) = std::mem::take(&mut self.sets).into_iter().partition(|(name, ..)| names.contains(&name));
        self.sets = keep;
        for (_, thread, stop) in gone {
            stop.store(true, Ordering::Relaxed);
            let _ = thread.join();
        }
        for name in names {
            if !self.sets.iter().any(|(n, ..)| n == name) {
                let stop = Arc::new(AtomicBool::new(false));
                let (flag, stopped, shared, label) = (stop.clone(), stop.clone(), self.shared.clone(), name.clone());
                // Started again should it panic, unless it's been stopped meanwhile.
                let thread = crate::crash::keep_running("tv", move || stopped.load(Ordering::Relaxed), move || run(&label, &flag, &shared));
                self.sets.push((name.clone(), thread, stop));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_game_that_has_been_played_stays_until_it_is_restarted() {
        let short = Some("RAM PRESSURE");
        assert_eq!(console_evicted(short, true, false), short, "nobody's touched it: it goes");
        assert_eq!(console_evicted(short, true, true), None, "somebody has: it stays");
        assert_eq!(console_evicted(short, false, true), short, "with no game running, there's nothing to lose");
        assert_eq!(console_evicted(None, true, false), None, "and with plenty of memory, nothing goes");
        // Sent away for want of memory it frowns: the corners of its mouth are below the middle. For a game, it smiles.
        let (sad, glad) = (sent_away("RAM PRESSURE"), sent_away("GAME ON"));
        assert_eq!((sad[7], sad[8]), ("#....####....#", "#...#....#...#"));
        assert_eq!((glad[7], glad[8]), (sad[8], sad[7]));
        assert!(sad.iter().zip(glad).enumerate().all(|(i, (a, b))| *a == b || i == 7 || i == 8), "and nothing else of it changes");
    }

    const W: usize = 64;
    const H: usize = 48;
    const DT: i64 = 33;

    fn on(channel: u32, has_game: bool) -> Tv {
        let mut tv = Tv::new(7, Kept { channel, shuffle: false, on: true }, has_game);
        tv.snow = 0;
        tv.number = 0;
        tv
    }

    fn rgb(px: &[u8], x: usize, y: usize) -> [u8; 3] {
        let at = (y * W + x) * 4;
        [px[at + 2], px[at + 1], px[at]]
    }

    fn channel(tv: &Tv) -> u32 {
        CHANNELS[tv.channel]
    }

    #[test]
    fn the_test_card_has_its_bars_and_then_holds_still() {
        let (mut tv, mut px) = (on(2, false), vec![0; W * H * 4]);
        assert!(tv.frame(DT, W, H, &mut px, None));
        assert_eq!(rgb(&px, 1, 2), [192, 192, 192]);
        assert_eq!(rgb(&px, W - 2, 2), [0, 0, 192]);
        assert_eq!(rgb(&px, W / 2, 2), [0, 192, 0]);
        assert_eq!(rgb(&px, 1, H / 2 + 10), [0, 0, 192], "the reversed row");
        assert_eq!(rgb(&px, 1, H - 1), [0, 33, 76], "the dark row");
        assert!(!tv.frame(DT, W, H, &mut px, None), "nothing new to send");
    }

    /// A set left to itself for `ms`, as its thread runs it at 60 a second: resting between frames (`rest_after`), or not at all.
    /// How many times it woke, and the pictures it sent, each with when.
    fn left_alone(tv: &mut Tv, ms: u64, resting: bool) -> (usize, Vec<(u64, Vec<u8>)>) {
        let (mut px, mut sent, mut wakes) = (vec![0; W * H * 4], Vec::new(), 0);
        let (start, mut now, mut last) = (1_764_000_000_000, 1_764_000_000_000, 1_764_000_000_000);
        while now < start + ms {
            tv.set_clock(now);
            let drew = tv.frame((now - last).min(REST_MS + 100) as i64, W, H, &mut px, None);
            last = now;
            wakes += 1;
            if drew {
                sent.push((now - start, px.clone()));
            }
            now = pms_screen::tick(now, FPS, if resting { rest_after(drew, tv) } else { 0 });
        }
        (wakes, sent)
    }

    /// Whether `rested` showed what `awake` did, each picture no more than a frame later.
    fn shows_the_same(awake: &[(u64, Vec<u8>)], rested: &[(u64, Vec<u8>)]) {
        let pictures = |sent: &[(u64, Vec<u8>)]| {
            let mut kept: Vec<(u64, Vec<u8>)> = Vec::new();
            for (at, px) in sent {
                if kept.last().is_none_or(|(_, last)| last != px) {
                    kept.push((*at, px.clone()));
                }
            }
            kept
        };
        let (awake, rested) = (pictures(awake), pictures(rested));
        assert_eq!(awake.len(), rested.len(), "the same pictures: {:?} against {:?}", awake.iter().map(|p| p.0).collect::<Vec<_>>(), rested.iter().map(|p| p.0).collect::<Vec<_>>());
        for ((a, pa), (r, pr)) in awake.iter().zip(&rested) {
            assert!(pa == pr && *r >= *a && r - a <= 17, "at {a} ms awake, {r} ms rested");
        }
    }

    #[test]
    fn a_set_that_holds_still_rests_and_still_shows_each_change_in_time() {
        // Tuned to the test card: snow, then the bars with the number, then without, then nothing for as long as it's left.
        let tuned = || {
            let mut tv = on(2, false);
            tv.tuned();
            tv
        };
        let (woke, awake) = left_alone(&mut tuned(), 10_000, false);
        let (rested_woke, rested) = left_alone(&mut tuned(), 10_000, true);
        shows_the_same(&awake, &rested);
        assert!(woke >= 590 && rested_woke < 60, "{woke} wakes awake, {rested_woke} resting");
        // Switched off: the picture collapses, goes dark, and a while later is put away.
        let off = || {
            let mut tv = on(2, false);
            tv.press(Button::TvPower);
            tv
        };
        let (_, awake) = left_alone(&mut off(), 10_000, false);
        let (rested_woke, rested) = left_alone(&mut off(), 10_000, true);
        shows_the_same(&awake, &rested);
        // Every frame of the collapse, a fifth of a second; then four a second.
        assert!(rested_woke < 70, "{rested_woke}");
    }

    /// On a machine with a GPU: a set's picture goes straight to the taskbar once Explorer says it's showing the surface, the
    /// screen's memory then holding one see-through picture; and back the usual way at once, with what's up, when it says it can't.
    #[test]
    #[ignore = "needs a GPU"]
    fn a_picture_goes_straight_once_explorer_shows_it_and_back_when_it_cant() {
        let name = format!("test-straight-{}", std::process::id());
        let (screen, explorer) = (Screen::create(&name).unwrap(), Screen::open(&name).unwrap());
        explorer.want(W as u32, H as u32);
        let (mut out, red, mut got) = (Out::default(), [0u8, 0, 255, 255].repeat(W * H), vec![0u8; W * H * 4]);
        out.show("test", &screen, W as u32, H as u32, &red);
        assert_eq!(explorer.surface().2, 0, "made on a thread of its own: not yet");
        while out.straight.is_none() {
            std::thread::sleep(Duration::from_millis(20));
            out.show("test", &screen, W as u32, H as u32, &red);
        }
        let (n, from, handle, _) = explorer.surface();
        assert!(n != 0 && from == std::process::id() && handle != 0, "offered");
        assert!(explorer.latest(0, W as u32, H as u32, &mut got).is_some() && got == red, "and the usual way, until it's shown");
        explorer.surface_taken(n, true);
        out.show("test", &screen, W as u32, H as u32, &red);
        let seen = explorer.latest(0, W as u32, H as u32, &mut got).unwrap();
        assert!(out.direct && got.iter().all(|b| *b == 0), "straight: nothing over it");
        out.show("test", &screen, W as u32, H as u32, &red);
        assert_eq!(explorer.latest(seen, W as u32, H as u32, &mut got), None, "and nothing more for the bitmap, frame after frame");
        // Held still: soon, nothing changes; a good while after, the surface goes, with what's up back the usual way.
        out.idle(&screen, &red);
        assert!(out.direct && explorer.surface().2 != 0);
        out.shown_at = Some(Instant::now() - LET_GO);
        out.idle(&screen, &red);
        assert!(explorer.latest(seen, W as u32, H as u32, &mut got).is_some() && got == red, "the picture that's up");
        assert!(!out.direct && out.straight.is_none() && explorer.surface().2 == 0 && out.retry_at.is_none(), "let go, not given up");
        // Moving again: another, which Explorer's asked to show.
        while out.straight.is_none() {
            out.show("test", &screen, W as u32, H as u32, &red);
            std::thread::sleep(Duration::from_millis(20));
        }
        let (n, ..) = explorer.surface();
        explorer.surface_taken(n, true);
        out.show("test", &screen, W as u32, H as u32, &red);
        let seen = explorer.latest(0, W as u32, H as u32, &mut got).unwrap();
        assert!(out.direct);
        // A new TAP that won't: the picture that's up goes the usual way, and the surface is withdrawn.
        explorer.surface_taken(n, false);
        out.follow("test", &screen, &red);
        assert!(explorer.latest(seen, W as u32, H as u32, &mut got).is_some() && got == red);
        assert_eq!(explorer.surface().2, 0);
        assert!(!out.direct && out.retry_at.is_some(), "tried again in a while");
        out.stop(&screen);
    }

    #[test]
    fn what_moves_wakes_as_often_as_it_moves() {
        // The crab: every frame.
        let (woke, _) = left_alone(&mut on(3, false), 2_000, true);
        assert!(woke >= 118, "{woke}");
        // The PimpCast's forecast moves every step, fifteen times a second: past its boot, it rests in between.
        let mut cast = on(5, false);
        left_alone(&mut cast, 3_500, true);
        let (woke, sent) = left_alone(&mut cast, 2_000, true);
        assert!((25..=40).contains(&sent.len()) && woke <= 2 * sent.len() + 2, "{} frames, {woke} wakes", sent.len());
        // Smart-o-Matic moves on when it's seen enough, resting or not.
        let mut wanders = Tv::new(3, Kept { channel: 2, shuffle: true, on: true }, false);
        left_alone(&mut wanders, 3_100, true);
        assert_ne!(channel(&wanders), 2, "the test card is worth two seconds, and half as much again at most");
    }

    #[test]
    fn static_is_different_every_frame() {
        let (mut tv, mut a, mut b) = (on(4, false), vec![0; W * H * 4], vec![0; W * H * 4]);
        tv.frame(DT, W, H, &mut a, None);
        tv.frame(DT, W, H, &mut b, None);
        assert_ne!(a, b);
    }

    #[test]
    fn the_logo_stays_on_screen_and_changes_color_when_it_bounces() {
        let (mut tv, mut px) = (on(3, false), vec![0; W * H * 4]);
        let start = tv.color;
        let (mut lit, mut changed) = (0, false);
        for _ in 0..1200 {
            tv.left = 10_000;
            tv.frame(DT, W, H, &mut px, None);
            let shape = tv.shape.as_ref().expect("the logo decodes");
            assert!(tv.logo.0 + shape.width as f32 <= W as f32 + 0.5 && tv.logo.1 + shape.height as f32 <= H as f32 + 0.5);
            lit = px.chunks(4).filter(|p| p[..3] != [0, 0, 0]).count();
            changed |= tv.color != start;
        }
        assert!(lit > 50, "{lit}");
        assert!(changed);
    }

    #[test]
    fn captain_midnight_fits_and_every_letter_has_a_shape() {
        let height = MIDNIGHT.len() * (H / MIDNIGHT.len());
        assert!(height <= H);
        for line in MIDNIGHT {
            assert!(text_width(line, 1) <= W, "{line}");
            for c in line.chars().filter(|c| *c != ' ') {
                assert_ne!(glyph(c), [0; 5], "{c}");
            }
        }
        assert!(MIDNIGHT.concat().contains("$12.95/MONTH"));
    }

    #[test]
    fn every_channel_draws_at_any_size() {
        let mut tv = Tv::new(99, Kept::default(), true);
        for (w, h) in [(64, 48), (80, 60), (128, 96), (3, 2), (1, 1)] {
            let mut px = vec![0; w * h * 4];
            for _ in CHANNELS {
                tv.press(Button::ChannelUp);
                for _ in 0..12 {
                    tv.frame(DT, w, h, &mut px, None);
                }
            }
        }
    }

    #[test]
    fn up_and_down_go_round_every_channel_with_or_without_a_game() {
        let mut tv = on(2, false);
        let mut seen = vec![];
        for _ in 0..6 {
            tv.press(Button::ChannelUp);
            seen.push(channel(&tv));
        }
        assert_eq!(seen, [3, 4, 5, 37, 304, 1295]);
        tv.press(Button::ChannelUp);
        assert_eq!(channel(&tv), 2);
        tv.press(Button::ChannelDown);
        assert_eq!(channel(&tv), 1295);
        tv.press(Button::ChannelDown);
        assert_eq!(channel(&tv), GAME);
        tv.press(Button::ChannelDown);
        assert_eq!(channel(&tv), ISS, "switched off or not, Number One's there to go to");
        let mut tv = on(ISS, true);
        tv.press(Button::ChannelUp);
        assert_eq!(channel(&tv), GAME);
    }

    #[test]
    fn shuffling_wanders_and_holding_stays() {
        let mut tv = Tv::new(5, Kept { channel: 2, shuffle: true, on: true }, false);
        let mut seen = std::collections::HashSet::new();
        for _ in 0..200 {
            let before = tv.channel;
            tv.wander();
            assert_ne!(tv.channel, before);
            seen.insert(channel(&tv));
        }
        assert_eq!(seen.len(), CHANNELS.len() - 2, "all but the console, and Number One, switched off");
        assert!(!seen.contains(&ISS));
        tv.set_iss(true);
        assert!((0..200).any(|_| {
            tv.wander();
            channel(&tv) == ISS
        }), "switched on, it's in the shuffle");
        let (mut tv, mut px) = (on(3, false), vec![0; W * H * 4]);
        tv.left = 10;
        tv.frame(DT, W, H, &mut px, None);
        assert_eq!(channel(&tv), 3);
    }

    #[test]
    fn starting_up_runs_through_to_the_console() {
        let (mut tv, mut px) = (Tv::new(3, Kept::default(), true), vec![0; W * H * 4]);
        tv.start_intro(INTRO_FROM, INTRO_TO);
        assert!(tv.shuffle, "in Smart-o-Matic, for when the run's over");
        let (mut seen, mut ms) = (vec![channel(&tv)], 0);
        while channel(&tv) != GAME && ms < 30_000 {
            tv.frame(DT, W, H, &mut px, None);
            ms += DT;
            if *seen.last().unwrap() != channel(&tv) {
                seen.push(channel(&tv));
            }
        }
        assert_eq!(seen, [1295, 2, 3, 4, 5, 37, 304]);
        assert!((15_500..17_000).contains(&ms), "Captain Midnight for six seconds, then two for each channel: {ms}");
    }

    #[test]
    fn a_set_that_has_started_up_is_in_smart_o_matic_once_its_run_is_over_however_it_was_left() {
        // Left on a channel, held: started up with the run, it's in Smart-o-Matic, which waits for the run to be over.
        let (mut tv, mut px) = (Tv::new(3, Kept { channel: 5, shuffle: false, on: true }, true), vec![0; W * H * 4]);
        tv.start_intro(INTRO_FROM, INTRO_TO);
        let mut ms = 0;
        while tv.in_intro && ms < 30_000 {
            tv.set_clock(ms as u64);
            tv.frame(DT, W, H, &mut px, None);
            ms += DT;
        }
        assert!(!tv.in_intro && tv.shuffle && tv.kept().shuffle);
        assert_eq!(channel(&tv), GAME, "the run ends where it always did");
        // It stays there for as long as the console's worth, and up to half as long again; and then it's off on its own.
        let over = ms as u64;
        let left = moves(&mut tv, over, 4 * dwell(GAME));
        assert_eq!(left.first().map(|(_, from, _)| *from), Some(GAME));
        let stayed = left[0].0 - over;
        assert!((dwell(GAME)..=dwell(GAME) * 3 / 2 + STEP).contains(&stayed), "{stayed}");
        // Without the run, a set comes on as it was left: held, it holds.
        let mut held = Tv::new(3, Kept { channel: 5, shuffle: false, on: true }, true);
        assert_eq!(moves(&mut held, 0, 10 * 60 * SECOND), []);
        assert!(!held.shuffle);
    }

    #[test]
    fn the_list_and_the_set_have_the_same_channels() {
        assert_eq!(pms_screen::CHANNELS.map(|c| c.0), CHANNELS);
    }

    #[test]
    fn a_channel_from_the_list_holds() {
        let mut tv = Tv::new(3, Kept::default(), false);
        tv.pick(5);
        assert_eq!(channel(&tv), 5);
        assert!(!tv.shuffle);
        tv.pick(77);
        assert_eq!(channel(&tv), 5);
        tv.pick(GAME);
        assert_eq!(channel(&tv), GAME, "the console's channel is always there");
    }

    #[test]
    fn the_console_channel_is_always_there_but_shuffling_keeps_off_it_unless_something_is_on() {
        let mut tv = on(ISS, false);
        tv.press(Button::ChannelUp);
        assert_eq!(channel(&tv), GAME);
        assert!(tv.on_console());
        assert_eq!(tv.click(false), Clicked::NoGame, "on its own channel, a click says so");
        assert_eq!(channel(&tv), GAME, "and stays there");
        let mut off = on(GAME, true);
        assert_eq!(off.click(false), Clicked::Play, "with a game and the console off, its display still pops out");
        assert_eq!(channel(&off), GAME, "and the set stays on it");
        let mut elsewhere = on(3, true);
        assert_eq!(elsewhere.click(false), Clicked::Done, "but on another channel, with the console off, a click's only the next channel");
        tv.press(Button::ChannelDown);
        tv.press(Button::GameChannel);
        assert_eq!(channel(&tv), GAME);
        let mut shuffled = on(2, false);
        shuffled.shuffle = true;
        for _ in 0..500 {
            shuffled.wander();
            assert_ne!(channel(&shuffled), GAME);
        }
        shuffled.set_game(true, true);
        assert!((0..500).any(|_| {
            shuffled.wander();
            channel(&shuffled) == GAME
        }));
    }

    #[test]
    fn another_tv_goes_after_the_last_one() {
        let mut c = crate::config::parse("[[meter]]\nlabel = \"RAM\"\nexpr = \"1\"\nmax = 1\n[[meter]]\nlabel = \"TV\"\nstyle = \"screen\"\n[[meter]]\nlabel = \"Twatch TV\"\nstyle = \"screen\"\nset = \"twatch\"\n").unwrap();
        add_tv(&mut c);
        add_tv(&mut c);
        let labels: Vec<&str> = c.meters.iter().map(|m| m.label.as_str()).collect();
        assert_eq!(labels, ["RAM", "TV", "TV 2", "TV 3", "Twatch TV"]);
    }

    #[test]
    fn a_nuked_tv_goes_and_only_that_one() {
        let mut c = crate::config::parse("[[meter]]\nlabel = \"RAM\"\nexpr = \"1\"\nmax = 1\n[[meter]]\nlabel = \"TV\"\nstyle = \"screen\"\n[[meter]]\nlabel = \"TV 2\"\nstyle = \"screen\"\n[[meter]]\nlabel = \"Twatch TV\"\nstyle = \"screen\"\nset = \"twatch\"\n").unwrap();
        nuke_tv(&mut c, "TV");
        nuke_tv(&mut c, "RAM");
        nuke_tv(&mut c, "Twatch TV");
        let labels: Vec<&str> = c.meters.iter().map(|m| m.label.as_str()).collect();
        assert_eq!(labels, ["RAM", "TV 2", "Twatch TV"]);
    }

    const SECOND: u64 = 1000;

    /// How often `moves` looks: a frame, at 60 a second, near enough.
    const STEP: u64 = 16;

    /// Each time a set moves, from `start` for `ms`, thinking every `STEP` as a frame does (without the drawing, which a test
    /// this long can't wait for): when, from where, and to where.
    fn moves(tv: &mut Tv, start: u64, ms: u64) -> Vec<(u64, u32, u32)> {
        let (mut seen, mut at) = (vec![], start);
        while at < start + ms {
            let before = channel(tv);
            tv.set_clock(at);
            tv.think();
            if channel(tv) != before {
                seen.push((at, before, channel(tv)));
            }
            at += STEP;
        }
        seen
    }

    fn shuffling(seed: u32) -> Tv {
        Tv::new(seed, Kept { channel: 2, shuffle: true, on: true }, false)
    }

    #[test]
    fn every_channel_is_worth_what_we_say() {
        assert_eq!(CHANNELS.map(dwell), [2, 22, 2, 69, 37, 67, 13].map(|s| s * SECOND));
        assert!(CHANNELS.iter().all(|c| DWELL.iter().any(|(d, _)| d == c)), "none is left to the fallback");
    }

    #[test]
    fn smart_o_matic_stays_on_each_channel_for_its_dwell_and_up_to_half_as_long_again() {
        let start = 1_000_000;
        // How long each stay was, by the channel it was on. Landing, a set makes up its mind on its next frame, and it moves
        // on the first frame after it's seen enough: a stay can be two looks longer than the most it means to.
        let mut stays: HashMap<u32, Vec<u64>> = HashMap::new();
        for seed in 1..40 {
            let mut tv = shuffling(seed);
            tv.set_iss(true);
            tv.set_game(true, true);
            let mut since = start;
            for (at, from, _) in moves(&mut tv, start, 10 * 60 * SECOND) {
                stays.entry(from).or_default().push(at - since);
                since = at;
            }
        }
        for c in CHANNELS {
            let (worth, seen) = (dwell(c), &stays[&c]);
            assert!(seen.iter().all(|s| (worth..=worth + worth / 2 + 2 * STEP).contains(s)), "{c}: {seen:?}");
            assert!(seen.iter().any(|s| *s < worth + worth / 4) && seen.iter().any(|s| *s > worth + worth / 4), "{c} uses the room: {seen:?}");
        }
        assert!(stays[&2].iter().all(|s| *s <= 3 * SECOND + 2 * STEP), "the test card gets a glance");
    }

    #[test]
    fn smart_o_matic_keeps_off_number_one_and_the_console_until_they_are_switched_on() {
        for seed in 1..20 {
            let landed: Vec<u32> = moves(&mut shuffling(seed), 1_000_000, 5 * 60 * SECOND).into_iter().map(|(.., to)| to).collect();
            assert!(landed.len() > 5 && !landed.contains(&ISS) && !landed.contains(&GAME), "{landed:?}");
        }
    }

    #[test]
    fn a_held_set_stays_and_one_back_on_or_back_in_smart_o_matic_starts_its_stay_afresh() {
        // On the PimpCast, 69 seconds at least.
        let mut tv = Tv::new(5, Kept { channel: 5, shuffle: true, on: true }, false);
        assert_eq!(moves(&mut tv, 1_000_000, 60 * SECOND), []);
        tv.press(Button::TvPower);
        assert_eq!(moves(&mut tv, 1_060_000, 10 * 60 * SECOND), [], "off, it's off");
        tv.press(Button::TvPower);
        assert_eq!(moves(&mut tv, 1_660_000, 60 * SECOND), [], "off for a while, it isn't late for anything");
        tv.press(Button::Shuffle);
        assert!(!tv.shuffle);
        assert_eq!(moves(&mut tv, 1_720_000, 10 * 60 * SECOND), [], "held, it stays");
        tv.press(Button::Shuffle);
        let next = moves(&mut tv, 2_320_000, 2 * 60 * SECOND);
        assert!(next.first().is_some_and(|(at, from, _)| *from == 5 && (2_320_000 + 69 * SECOND..=2_320_000 + 104 * SECOND).contains(at)), "{next:?}");
        // Changing the channel itself, it gives the new one its due.
        let mut tv = Tv::new(5, Kept { channel: 5, shuffle: true, on: true }, false);
        assert_eq!(moves(&mut tv, 1_000_000, 60 * SECOND), []);
        tv.press(Button::ChannelDown);
        let next = moves(&mut tv, 1_060_000, 60 * SECOND);
        assert!(next.first().is_some_and(|(at, from, _)| *from == 4 && (1_062_000..=1_063_000 + 2 * STEP).contains(at)), "{next:?}");
    }

    /// The tank's `seq`th new value, a rise, at `at_ms`.
    fn rise(seq: u64, at_ms: u64) -> crate::iss::Rise {
        crate::iss::Rise { seq, at_ms: at_ms as i64 }
    }

    /// The set drawing a frame every 33 ms for `ms`, from `at` on: where it went, and when.
    fn watched(tv: &mut Tv, at: &mut u64, ms: u64) -> Vec<(u64, u32)> {
        let (w, h) = (85, 48);
        let mut px = vec![0; w * h * 4];
        let (mut went, end) = (vec![], *at + ms);
        while *at < end {
            let before = channel(tv);
            tv.set_clock(*at);
            tv.frame(33, w, h, &mut px, None);
            if channel(tv) != before {
                went.push((*at, channel(tv)));
            }
            *at += 33;
        }
        went
    }

    #[test]
    fn breaking_news_cuts_a_shuffling_set_to_number_one_for_the_flash_and_then_it_carries_on() {
        let mut tv = shuffling(5);
        tv.set_iss(true);
        let mut at = 1_000_000;
        assert_eq!(watched(&mut tv, &mut at, SECOND), [], "on the test card");
        tv.set_news(Some(rise(2, at - 100)));
        let went = watched(&mut tv, &mut at, 100);
        assert_eq!(went.iter().map(|w| w.1).collect::<Vec<_>>(), [ISS], "straight to Number One");
        assert!(tv.iss.bumping() && tv.iss.flashing(), "and the news flash is on");
        assert!(tv.shuffle, "still in Smart-o-Matic");
        // The flash is six seconds, and then it's Number One as Smart-o-Matic landed there: 37 seconds, and up to half as long again.
        let landed = went[0].0;
        assert_eq!(watched(&mut tv, &mut at, 10 * SECOND), [], "it stays for the news");
        assert!(!tv.iss.bumping(), "which is over");
        let next = watched(&mut tv, &mut at, 50 * SECOND);
        assert!(next.first().is_some_and(|(t, to)| *to != ISS && (landed + 37 * SECOND..=landed + 56 * SECOND + 100).contains(t)), "{next:?}");
    }

    #[test]
    fn a_flush_cuts_a_shuffling_set_to_number_one_once_and_leaves_a_held_one_alone() {
        let mut tv = shuffling(5);
        tv.set_iss(true);
        let mut at = 1_000_000;
        assert_eq!(watched(&mut tv, &mut at, SECOND), [], "on the test card");
        tv.set_flush(Some(777));
        let went = watched(&mut tv, &mut at, 100);
        assert_eq!(went.iter().map(|w| w.1).collect::<Vec<_>>(), [ISS], "straight to Number One");
        assert!(tv.shuffle, "still in Smart-o-Matic");
        // The same flush, still said: it isn't cut to again once Smart-o-Matic's moved on.
        tv.tune(2);
        assert_eq!(moves(&mut tv, at, 2 * SECOND), [], "each flush once");
        // Held on a channel somebody chose, or with Number One switched off: it stays.
        let mut held = on(2, false);
        held.set_iss(true);
        held.set_flush(Some(777));
        assert_eq!(moves(&mut held, at, 2 * SECOND), []);
        let mut not_on = shuffling(5);
        not_on.set_flush(Some(777));
        assert_eq!(moves(&mut not_on, at, 2 * SECOND), []);
    }

    #[test]
    fn breaking_news_leaves_a_set_somebody_chose_alone_and_one_that_is_off_or_starting_up() {
        let at = 1_000_000;
        let fresh = Some(rise(2, at - 100));
        // Held: a person chose that channel.
        let mut held = on(2, false);
        held.set_iss(true);
        held.set_news(fresh);
        assert_eq!(moves(&mut held, at, 2 * SECOND), [], "held, it stays");
        // Off, and put away.
        let mut off = shuffling(5);
        off.set_iss(true);
        off.press(Button::TvPower);
        off.set_news(fresh);
        assert_eq!(moves(&mut off, at, 2 * SECOND), []);
        assert!(!off.is_on());
        // Running through its channels starting up, even were it in Smart-o-Matic.
        let mut starting = shuffling(5);
        starting.set_iss(true);
        starting.start_intro(INTRO_FROM, INTRO_TO);
        starting.set_news(fresh);
        assert_eq!(moves(&mut starting, at, SECOND), []);
        // Number One switched off.
        let mut not_on = shuffling(5);
        not_on.set_news(fresh);
        assert_eq!(moves(&mut not_on, at, SECOND), []);
    }

    #[test]
    fn breaking_news_is_once_in_a_quarter_of_an_hour_and_never_old_news() {
        // What every set shares, as the daemon keeps it (iss::Flashes): the set tells it it's shown a flash, here by hand.
        let mut flashes = crate::iss::Flashes::default();
        let mut tv = shuffling(5);
        tv.set_iss(true);
        let mut at = 1_000_000;
        let news = |tv: &mut Tv, flashes: &mut crate::iss::Flashes, seq: u64, at: u64| {
            flashes.rose(rise(seq, at));
            tv.tune(2);
            tv.set_clock(at + 200);
            tv.set_news(flashes.due);
            let cut = tv.breaking_news();
            if cut {
                flashes.aired(rise(seq, at));
            }
            (cut, channel(tv))
        };
        assert_eq!(news(&mut tv, &mut flashes, 2, at), (true, ISS));
        tv.tune(2);
        assert!(!tv.breaking_news() && channel(&tv) == 2, "each rise once");
        at += 10 * 60 * SECOND;
        assert_eq!(news(&mut tv, &mut flashes, 3, at), (false, 2), "ten minutes on, it's not news");
        at += 5 * 60 * SECOND;
        assert_eq!(news(&mut tv, &mut flashes, 4, at), (true, ISS), "a quarter of an hour after the last, it is");
        // A rise nobody's set got to within the minute is old news.
        at += 60 * 60 * SECOND;
        tv.tune(2);
        tv.set_news(Some(rise(5, at)));
        tv.set_clock(at + 60 * SECOND);
        assert!(!tv.breaking_news() && channel(&tv) == 2, "a minute late");
        tv.set_clock(at + 59 * SECOND);
        assert!(tv.breaking_news() && channel(&tv) == ISS, "but within it, it's news");
    }

    #[test]
    fn what_smart_o_matic_says_fits_and_every_letter_has_a_shape() {
        for word in [SMART_ON, SMART_OFF] {
            assert!(text_width(word, 1) + 2 <= W, "{word}");
            assert!(word.chars().all(|c| glyph(c) != [0; 5]), "{word}");
        }
        let mut tv = on(2, false);
        tv.press(Button::Shuffle);
        assert_eq!((tv.shuffle, tv.word), (true, Some(SMART_ON)));
        tv.press(Button::Shuffle);
        assert_eq!((tv.shuffle, tv.word), (false, Some(SMART_OFF)));
    }

    #[test]
    fn the_run_goes_on_without_a_game_and_from_and_to_where_you_say() {
        let mut tv = Tv::new(3, Kept::default(), false);
        tv.start_intro(INTRO_FROM, INTRO_TO);
        assert!(!tv.intro.is_empty() && tv.shuffle, "no game needed");
        assert_eq!(intro(3, 5), [(3, INTRO_MS), (4, INTRO_MS)]);
        assert_eq!(intro(4, 2), [(4, INTRO_MS), (5, INTRO_MS), (ISS, INTRO_MS), (GAME, INTRO_MS), (MIDNIGHT_CHANNEL, INTRO_MIDNIGHT_MS)], "round past the top");
        assert!(intro(5, 5).is_empty(), "starting where it ends: it just goes there");
        assert_eq!(intro(77, 99), intro(INTRO_FROM, INTRO_TO), "channels there aren't are the usual ones");
        let mut tv = Tv::new(3, Kept::default(), false);
        tv.start_intro(5, 5);
        assert_eq!(channel(&tv), 5);
        let mut tv = Tv::new(3, Kept::default(), false);
        tv.start_intro(2, 4);
        assert_eq!(tv.click(false), Clicked::Done);
        assert_eq!(channel(&tv), 4, "a click skips to the end of the run");
    }

    #[test]
    fn a_click_leaves_smart_o_matic_as_it_is_and_does_what_a_click_does() {
        // With a game running: the click plays, at once, and Smart-o-Matic's still on.
        let mut tv = Tv::new(3, Kept { channel: 3, shuffle: true, on: true }, true);
        assert_eq!(tv.click(true), Clicked::Play);
        assert!(tv.shuffle && tv.kept().shuffle, "Smart-o-Matic's still on, and is kept so");
        assert_eq!(channel(&tv), GAME);
        // With none: the next channel, and it goes on from there by itself.
        let mut tv = Tv::new(3, Kept { channel: 3, shuffle: true, on: true }, false);
        assert_eq!(tv.click(false), Clicked::Done);
        assert!(tv.shuffle);
        assert_eq!(channel(&tv), 4);
        // One that's off stays off.
        let mut tv = on(3, false);
        assert_eq!(tv.click(false), Clicked::Done);
        assert!(!tv.shuffle);
        assert_eq!(channel(&tv), 4);
    }

    #[test]
    fn a_click_without_a_console_changes_the_channel() {
        let mut tv = on(2, false);
        assert_eq!(tv.click(false), Clicked::Done);
        assert_eq!(channel(&tv), 3);
        let mut tv = on(2, true);
        assert_eq!(tv.click(false), Clicked::Done, "the console's off");
    }

    #[test]
    fn off_is_off() {
        let (mut tv, mut px) = (on(4, false), vec![0; W * H * 4]);
        tv.press(Button::TvPower);
        assert!(tv.frame(DT, W, H, &mut px, None), "the picture collapses");
        for _ in 0..30 {
            tv.frame(DT, W, H, &mut px, None);
        }
        assert!(px.chunks(4).all(|p| p[..3] == [0, 0, 0]));
        assert!(!tv.frame(DT, W, H, &mut px, None), "and then nothing is sent");
        tv.press(Button::ChannelUp);
        assert_eq!(channel(&tv), 4, "its buttons do nothing but power");
        tv.press(Button::TvPower);
        assert!(tv.frame(DT, W, H, &mut px, None));
    }

    #[test]
    fn off_for_a_while_it_is_put_away_and_a_click_brings_it_back() {
        let (mut tv, mut px) = (on(4, false), vec![0; W * H * 4]);
        tv.press(Button::TvPower);
        let mut gone = 0;
        while !tv.status(false).collapsed {
            tv.frame(DT, W, H, &mut px, None);
            gone += DT;
            assert!(gone < 8000, "it's put away");
        }
        assert!(gone > 6500, "but not at once: {gone}");
        assert!(px.chunks(4).any(|p| p[3] > 0) && px.chunks(4).any(|p| p[3] == 0), "a button with nothing behind it");
        assert!(!tv.frame(DT, W, H, &mut px, None), "which holds still");
        assert!(tv.frame(DT, 20, H, &mut vec![0; 20 * H * 4], None), "until it's asked for another size");
        assert_eq!(tv.click(true), Clicked::Done, "a click is only the power");
        assert!(tv.on && !tv.status(false).collapsed);
        let kept = Tv::new(1, Kept { channel: 2, shuffle: false, on: false }, false);
        assert!(kept.status(false).collapsed, "left off, it starts put away");
    }

    #[test]
    fn the_two_kinds_of_set_have_different_buttons() {
        let (mut a, mut b) = (vec![0; 20 * H * 4], vec![0; 20 * H * 4]);
        put_away(&mut Canvas { w: 20, h: H, px: &mut a }, false, false);
        put_away(&mut Canvas { w: 20, h: H, px: &mut b }, true, false);
        let mut c = vec![0; 20 * H * 4];
        put_away(&mut Canvas { w: 20, h: H, px: &mut c }, true, true);
        assert_ne!(b, c, "on standby, it's another color");
        assert_ne!(a, b);
    }

    #[test]
    fn the_console_goes_with_its_game() {
        let mut tv = on(GAME, true);
        tv.set_game(false, false);
        assert_eq!(channel(&tv), GAME, "it stays, with no signal");
        assert_eq!(channel(&on(GAME, false)), GAME, "and comes back there");
    }

    #[test]
    fn with_the_console_off_its_channel_says_so() {
        let (mut tv, mut px) = (on(GAME, true), vec![0; W * H * 4]);
        assert!(tv.frame(DT, W, H, &mut px, None));
        assert_eq!(rgb(&px, 1, 1), [0, 0, 170]);
        assert!(!tv.frame(DT, W, H, &mut px, None));
    }

    #[test]
    fn what_a_set_keeps_comes_back() {
        let sets = HashMap::from([("TV".to_string(), Kept { channel: GAME, shuffle: false, on: true }), ("TV 2".to_string(), Kept { channel: 4, shuffle: true, on: false })]);
        let (back, game_on) = parse_state(&state_text(&sets, false));
        assert_eq!(back, sets);
        assert!(!game_on);
        assert!(parse_state("").1, "on, to begin with");
        assert!(parse_state("rubbish\nmore\trubbish").0.is_empty());
    }

    #[test]
    fn a_set_left_on_the_console_before_it_moved_is_on_it_still() {
        let (sets, _) = parse_state("console\t1\n6\t0\t1\tTV\n5\t1\t1\tTV 2\n37\t0\t1\tTV 3\n");
        assert_eq!(sets["TV"].channel, GAME, "6 was the console's: it's on 304 now");
        assert_eq!((sets["TV 2"].channel, sets["TV 3"].channel), (5, ISS), "the rest are as they were");
        assert!(state_text(&sets, true).contains("304\t0\t1\tTV\n"), "and it's kept that way");
        assert_eq!((renumbered(6), renumbered(304), renumbered(1295)), (GAME, 304, 1295));
        assert_eq!((GAME, ISS), (304, 37));
    }

    #[test]
    fn a_click_on_number_one_tours_its_water_or_says_it_is_off() {
        let mut tv = on(ISS, true);
        assert_eq!(tv.click(true), Clicked::IssOff, "switched off: to its settings, and not to the console");
        assert_eq!(channel(&tv), ISS);
        tv.set_iss(true);
        assert_eq!(tv.click(true), Clicked::Done);
        assert_eq!((channel(&tv), tv.iss_tour()), (ISS, Some(crate::iss::Tank::Waste)), "round the station's water");
        let mut shuffling = Tv::new(3, Kept { channel: ISS, shuffle: true, on: true }, true);
        shuffling.set_iss(true);
        assert_eq!(shuffling.click(true), Clicked::Done);
        assert!(shuffling.shuffle && shuffling.iss_tour() == Some(crate::iss::Tank::Waste), "in Smart-o-Matic too, which stays on");
        let mut starting = Tv::new(3, Kept::default(), false);
        starting.start_intro(5, GAME);
        assert!(!starting.on_iss(), "on the way through, it isn't watched");
    }
}
