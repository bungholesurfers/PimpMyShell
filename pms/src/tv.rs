//! What a `screen` meter shows: a little TV. Each `screen` meter is a set of its own, drawn here in the daemon (pictures this
//! small don't need a process of their own) and handed over like any screen (pms-screen). A channel that holds still sends no
//! frames at all, so it costs nothing, and its set rests until it next has something to draw (`Tv::due`), looking in four times a
//! second, or at once when the taskbar pokes it.
//!
//!   1      pH1 (ph1/), "MUSIC FIRST": what the PC's playing, with a video of our own to it that moves to its beat, its credits, and
//!          true things about it popping up. With nothing playing it's a music channel that shows no music, as they all became.
//!          Smart-o-Matic only lands there while something's playing.
//!   2      the test card
//!   3      the crab bouncing around, changing color, as a DVD player's logo does when left alone
//!   4      static
//!   5      THC, The Hustle Channel, on its PimpCast box (pimpcast.rs): IT GON RAIN!
//!   37     Number One (iss/): the International Space Station's urine tank, from NASA's telemetry, its level on the HUD of an
//!          astronaut skating in a park on the moon. It goes online for it only once the settings say so, and only while it's
//!          watched; until then it says it's off, and Smart-o-Matic passes it by. A click goes round the station's other water.
//!          Now and then PTV, the channel, plays a bump: a few seconds of 3D (iss/bumps.rs).
//!   99     H$N, the Hood Shopping Network (shop/): it sells PimpMyShell's own settings, and things for PTV's skate park, for $0.00, by the
//!          remote's BUY NOW and RETURN IT.
//!   304    the console: the PIMPBOX (pms-pimpbox), which plays Doom's games with POOM, and ROCK (cartridges.rs), plugged in like a
//!          console of the day. It's a process
//!          of its own with a screen of its own, and any number of TVs can tune in. Changing the channel doesn't touch it: it
//!          has a power button of its own. With nobody watching it rests, and carries on when someone tunes back in. The channel
//!          is always there: asked for with no game to play, it opens the settings' TV page, where the games are. With a game and
//!          the console switched off it shows no signal, unless `[pimpbox] autostart` says to switch the console on.
//!   401    P&D, Pump & Dump (money/): business news of the 2000s, crazier, and its show BAD MONEY, whose host MAX BULLION is wrong
//!          on purpose, on a made-up exchange. Offline: nothing's fetched. Its ticker scrolls stupidly fast, every frame.
//!   1295   Captain Midnight: the message John MacDougall put over HBO's satellite feed in April 1986, from his teleport's
//!          uplink, about the price of scrambled TV. On the same bars, as it went out, tracking errors and all.
//!
//! Each set has a remote, in the tooltip (the TAP's remote.rs): channel up and down, Smart-o-Matic, and power for the TV and the
//! console. Clicking the picture itself switches Smart-o-Matic off; after that, it picks up the controller and plays (on Number
//! One's channel, it tours the station's water instead).
//!
//! Smart-o-Matic (`shuffle`, inside) is a set left to itself: it wanders from channel to channel, staying on each for as long as
//! that channel's worth (`DWELL`), and a random while longer, up to half as long again, made up afresh each time it lands. On the
//! console's channel it then stays on until the race or demo on the screen is over (`Shows`), so that it never cuts away in the
//! middle of one, and no more than `WAIT_AT_MOST` longer; and on the shopping channel, till what's being sold has had its time. All of that is what the settings' `[smart_o_matic]` says, when it says
//! (`Smart`). When the space station's tank goes up, it cuts to Number One from wherever it is, for PTV's news flash, and carries
//! on from there: each rise once, and no more than a flash every quarter of an hour among all the sets (iss::Flashes).
//!
//! On battery a TV is asleep, holding its last picture and sending nothing, until it's touched.
//!
//! Turned off, a set stays where it is for a few seconds, then is put away: only a small button is left of it, drawn here like
//! everything else on it, which is what a click turns it back on with.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use pms_screen::{BUTTONS, Button, Screen, Status};

use crate::trouble::Trouble;

/// The cable guy, on any of them while the internet's out.
mod cable_guy;
/// Every channel's feed, as the set's own channels draw theirs, for the Media Pimper's card (crate::feed).
pub(crate) mod feed;
mod sign;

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
/// pH1's channel.
const MUSIC: u32 = crate::ph1::CHANNEL;
/// Number One's channel.
pub const ISS: u32 = crate::iss::CHANNEL;
/// H$N's.
const SHOP: u32 = crate::shop::CHANNEL;
/// P&D's.
pub const MONEY: u32 = crate::money::CHANNEL;
/// Every channel, in the order up goes through them. Captain Midnight stays last: Smart-o-Matic counts on it (`wander`).
pub const CHANNELS: [u32; 10] = [MUSIC, 2, 3, 4, 5, ISS, SHOP, GAME, MONEY, MIDNIGHT_CHANNEL];
/// Where in `CHANNELS` a set is when it's on one there isn't: the test card.
const FIRST: usize = 1;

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
/// How much longer it may last, while Number One's first picture is nearly made ready.
const MORE_SNOW: i64 = 300;
const NUMBER: i64 = 2500;
const COLLAPSE: i64 = 350;
/// Smart-o-Matic: how long a set left to itself stays on each channel before it's seen enough, in seconds, unless the settings say
/// otherwise (`[smart_o_matic] seconds`). It stays a random while longer too, up to half as long again (`extra_percent`).
pub const DWELL: [(u32, u32); 10] = [(MUSIC, 48), (2, 2), (3, 22), (4, 2), (5, 84), (ISS, 37), (SHOP, 24), (GAME, 67), (MONEY, 69), (MIDNIGHT_CHANNEL, 13)];
/// How often it goes to Captain Midnight next: one time in this many, which is a little less often than to any one of the others, with
/// all of them to be had.
const MIDNIGHT_ODDS: u32 = 12;
/// And to the shopping channel. It stays there for all of something and till that's over (`shop::seen_out`), which is about 42 seconds, but
/// it's worth no more than 15 for each time it goes to any other.
const SHOP_ODDS: u32 = 3;
/// The longest Smart-o-Matic waits on the console's channel, past its time there, for the race or demo on the screen to end: a few
/// times a race or a demo of the game's own, so that a game that's stuck, or one that never says, can't hold it for ever.
const WAIT_AT_MOST: u64 = 5 * 60 * 1000;
/// What a set says on its picture as Smart-o-Matic's switched on, and off: in the TV's own letters, so in capitals, and short
/// enough for the smallest set.
const SMART_ON: &str = "SMART-O-MATIC";
const SMART_OFF: &str = "MANUAL";

/// How long `channel` is worth as usual, before the random while more, in milliseconds.
#[cfg(test)]
fn dwell(channel: u32) -> u64 {
    Smart::default().stay(channel)
}

/// Smart-o-Matic as the settings have it (`[smart_o_matic]`): how long it stays on each channel, in milliseconds, in `CHANNELS`'
/// order; how much longer at random, in percent of that; and whether it waits on the console's channel for the end of what's on.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Smart {
    stays: [u64; CHANNELS.len()],
    extra_percent: u32,
    wait_for_the_end: bool,
}

impl Default for Smart {
    fn default() -> Smart {
        Smart::of(&crate::config::SmartOMatic::default())
    }
}

impl Smart {
    pub fn of(settings: &crate::config::SmartOMatic) -> Smart {
        let (least, most) = crate::config::SMART_EXTRA_PERCENT;
        let extra_percent = if (least..=most).contains(&settings.extra_percent) { settings.extra_percent } else { crate::config::SmartOMatic::default().extra_percent };
        Smart { stays: CHANNELS.map(|c| u64::from(settings.seconds_on(c)) * 1000), extra_percent, wait_for_the_end: settings.wait_for_the_end }
    }

    /// How long `channel` is worth, before the random while more, in milliseconds.
    fn stay(&self, channel: u32) -> u64 {
        CHANNELS.iter().position(|c| *c == channel).map_or(30_000, |at| self.stays[at])
    }
}

/// What the console's game is showing by itself, as it's said (`Word::Showing`, `Word::Shown`): whether a race or a demo is on the
/// screen now, and how many have ended since PimpMyShell started. Smart-o-Matic waits on the console's channel for the one that's
/// on to end.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Shows {
    pub on: bool,
    pub ended: u32,
}
/// How long a set that's off stays full size before it's put away.
pub(crate) const STAYS_OFF: i64 = 7000;
/// The channels a set starting up runs through, and for how long, going up from `from` until it comes to `to`, which isn't in it:
/// that's where it stays. A channel there isn't is the usual one.
fn intro(from: u32, to: u32) -> Vec<(u32, i64)> {
    let at = |c: u32, usual: u32| CHANNELS.iter().position(|x| *x == c).or_else(|| CHANNELS.iter().position(|x| *x == usual)).unwrap_or(FIRST);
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

/// What's on Captain Midnight's card: nothing but the bars, while the channel's number is up or as he breaks in; what he had to say to
/// HBO, on his channel; or what he's broken into this one about (trouble.rs).
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Says {
    Nothing,
    Hbo,
    About(Trouble),
}

/// What a set shows of him breaking in: the picture coming apart, as he takes over and as he goes, or his card.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Break {
    Tearing,
    Card(Says),
}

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

/// His channel; and the color he is out on the taskbar (pms-art's crab.rs).
const CRAB_CHANNEL: u32 = 3;
const CRAB_RED: [u8; 3] = [255, 0, 0];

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
        // Both rings at the corners: with only one dot each, at one dot a pixel "13%" read "13:".
        '%' => [5, 1, 2, 4, 5],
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
        '@' => [2, 5, 7, 4, 3],
        // The ticker's arrows, up and down.
        '▲' => [0, 0, 2, 7, 0],
        '▼' => [0, 7, 2, 0, 0],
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

/// The crab `height` dots tall or a little under: how many across and down he is, and how much of each he covers. For pH1's (ph1/video.rs),
/// who dance.
pub(crate) fn crab_mask(height: usize) -> Option<(usize, usize, Vec<u8>)> {
    let s = logo_shape((height / FINE).max(1))?;
    Some((s.width * FINE, s.height * FINE, s.cover))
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

/// The next of a set's numbers, below `below`, from where they stand (`seed`, which goes on): what its static and its tapes'
/// faults are made of, and Smart-o-Matic's wandering. The feed's static goes on from where the set's stood, the same way.
fn next_number(seed: &mut u32, below: u32) -> u32 {
    let mut x = *seed;
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    *seed = x;
    (x >> 8) % below.max(1)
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

/// Whether the console said one of its games (POOM, ROCK) `word`: `POOM started`, `ROCK played`.
fn games_word(said: &str, word: &str) -> bool {
    said.strip_suffix(word).and_then(|s| s.strip_suffix(' ')).is_some_and(|name| matches!(name, "POOM" | "ROCK"))
}

/// What the console says of its game that ATTRACT and Smart-o-Matic go by.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Word {
    /// A race or a demo is on the screen: `ROCK shows a race`, `POOM shows <a speed demo's file>`, `POOM shows its own demo`.
    Showing,
    /// None is: `POOM shows nothing` (a page of its title loop, or somebody's playing).
    Between,
    /// One's over: `ROCK showed race 2`, `POOM showed demo 3`, and the console's own clock's, said of a game that's said nothing
    /// for too long (`POOM showed demo 4 (it said nothing ...)`). ATTRACT's round is so many of these (`[pimpbox] attract_round`).
    Shown,
    /// It's down: it fell over and waits for the console's notice, or couldn't be started (`POOM is down: ...`). Not ROCK
    /// falling over on the graphics card's OpenGL and starting again at once in software, which the console says only as a fall.
    Fell,
}

/// Which of its games (POOM, ROCK) the console's said one of ATTRACT's or Smart-o-Matic's words of, and which.
fn console_word(said: &str) -> Option<(&str, Word)> {
    let (game, rest) = said.split_once(' ')?;
    if !matches!(game, "POOM" | "ROCK") {
        return None;
    }
    if rest.starts_with("showed ") {
        Some((game, Word::Shown))
    } else if rest == "shows nothing" {
        Some((game, Word::Between))
    } else if rest.starts_with("shows ") {
        Some((game, Word::Showing))
    } else if rest.starts_with("is down") {
        Some((game, Word::Fell))
    } else {
        None
    }
}

/// The PIMPBOX card's warning while ROCK draws in software because the graphics card's OpenGL fell over (rock::fallback), as a line
/// of the TV's info (`rock_software\t<what it says>`), in the language PimpMyShell speaks: since when, and until the console starts
/// again or until when. The card puts its own heading over it.
fn rock_software_line(f: &crate::rock::Fallback) -> String {
    let when = |at: std::time::SystemTime| crate::local_time(at.duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()));
    let (since, until) = (when(f.since), when(f.until));
    let text = if f.once { crate::lang::pimpbox::ROCK_SOFTWARE_ONCE } else { crate::lang::pimpbox::ROCK_SOFTWARE_WEEK };
    format!("rock_software\t{}\n", text.with(&[("since", &since), ("until", &until)]).replace(['\t', '\r', '\n'], " "))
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

/// Whether the console is running: taking the last set away would end it.
pub fn console_running() -> bool {
    Screen::open(CONSOLE).is_ok()
}

/// For trying ATTRACT by hand (`pms attract [<TV>]`): its key pressed on a TV's remote, as the PIMPBOX card presses it (on `what`,
/// or on every TV the settings have). Or, `pms attract key [<number>]`, a key at the console's game, as if it had been pressed at
/// the console's window: by the game's number for it, Enter (13) unless it's said. Nothing's pressed on the desktop.
pub fn attract_by_hand(what: Option<&str>, more: Option<&str>) -> Result<String, String> {
    if what == Some("key") {
        let key: u8 = more.map_or(Ok(13), |k| k.parse().map_err(|_| format!("{k}: a key is a number from 0 to 255, the game's for it")))?;
        let console = Screen::open(CONSOLE).map_err(|_| "the console isn't running".to_string())?;
        // What it's been told already stays: only the key's added.
        let mut info: String = console.info().lines().filter(|l| !l.starts_with("key\t")).map(|l| format!("{l}\n")).collect();
        info.push_str(&format!("key\t{key}\n"));
        console.set_info(&info);
        console.press(Button::ConsoleGame);
        return Ok(format!("key {key} pressed at the console's game"));
    }
    let sets: Vec<String> = match what {
        Some(tv) => vec![tv.to_string()],
        None => crate::config::load(&crate::config::default_path())
            .map(|c| c.meters.into_iter().filter(|m| m.style == crate::config::Style::Screen && m.set.as_deref() != Some("twatch")).map(|m| m.label).collect())
            .unwrap_or_else(|_| vec!["TV".to_string()]),
    };
    // On one: each set would switch it again.
    match sets.iter().find_map(|set| Screen::open(set).ok().map(|s| (set, s))) {
        Some((set, screen)) => {
            screen.press(Button::Attract);
            Ok(format!("ATTRACT's key pressed on {set}"))
        }
        None => Err(format!("no TV to press it on (looked for {}): is the daemon running?", sets.join(", "))),
    }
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
    /// How much longer it may last, for a channel that's nearly ready (`MORE_SNOW`).
    more_snow: i64,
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
    color: usize,
    shape: Option<Shape>,
    drawn: Option<(u32, usize, usize)>,
    card: Vec<u8>,
    card_for: Option<(usize, usize, Says)>,
    /// The console's newest frame shown; and whether the last frame was its, the console being there to show.
    shown: u64,
    console: bool,
    /// Whether the last frame had the channel's number over it.
    number_was_up: bool,
    /// What the last frame drew that its channel's feed draws the same (feed.rs's `Moment`): whether it was the static between
    /// channels, and where its numbers stood for that or for channel 4's; where they stood for Captain Midnight's tape's faults;
    /// the room the crab had; and how big the picture was.
    between: bool,
    snow_from: u32,
    tape_from: u32,
    crab_room: (f32, f32),
    drawn_size: (usize, usize),
    cast: crate::pimpcast::PimpCast,
    /// P&D, on this set.
    money: crate::money::Money,
    /// pH1, on this set; and whether Smart-o-Matic may land there: something's playing.
    ph1: crate::ph1::Ph1,
    shop: crate::shop::Shop,
    music: bool,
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
    /// Smart-o-Matic as the settings have it; what the console's game is showing; and, while it waits on the console's channel
    /// for the end of a race or a demo, how many had ended when it began to.
    smart: Smart,
    shows: Shows,
    waiting: Option<u32>,
    /// Whether anybody's at the PC to see it.
    here: bool,
    /// The internet's out, if it is; the cable guy's visit, while he's on this set about it (cable_guy.rs); and the outage he's been
    /// sent away from, by when it began: he doesn't come back about that one.
    outage: Option<crate::outage::Out>,
    guy: Option<cable_guy::Visit>,
    sent_away: Option<i64>,
    /// Captain Midnight's visit, if he's breaking in about something (trouble.rs's `now`); what this set's showing of it; and the last
    /// one he was cut off in.
    trouble: Option<(u64, Trouble, i64)>,
    broken: Option<Break>,
    cut_off: u64,
    /// The crab's walk, if he's out of his channel or about to be (crab.rs), and whether it's this set he climbs out of; the last one
    /// this set knew of, and the channel it was on before it went to his for it.
    outing: Option<crate::crab::Outing>,
    his_way_out: bool,
    outings: u64,
    came_for_him: Option<u32>,
    /// What color he's drawn in; and where it's his sign that's up, how far down it's come, in percent.
    crab_in: [u8; 3],
    signed: Option<u8>,
    /// Why the console has been sent away, if it has.
    pub evicted: Option<&'static str>,
}

impl Tv {
    pub fn new(seed: u32, kept: Kept, has_game: bool) -> Tv {
        let mut tv = Tv {
            channel: CHANNELS.iter().position(|c| *c == kept.channel).unwrap_or(FIRST),
            on: kept.on,
            shuffle: kept.shuffle,
            intro: Vec::new(),
            in_intro: false,
            intro_to: INTRO_TO,
            has_game,
            console_ready: has_game,
            left: 0,
            snow: 0,
            more_snow: 0,
            number: 0,
            collapse: 0,
            stays: 0,
            small: !kept.on,
            word: None,
            seed: seed | 1,
            tape: 0,
            logo: (3.0, 2.0),
            color: 0,
            shape: None,
            drawn: None,
            evicted: None,
            card: Vec::new(),
            card_for: None,
            shown: 0,
            console: false,
            number_was_up: false,
            between: false,
            snow_from: 0,
            tape_from: 0,
            crab_room: (1.0, 1.0),
            drawn_size: (0, 0),
            outage: None,
            guy: None,
            sent_away: None,
            trouble: None,
            broken: None,
            cut_off: 0,
            outing: None,
            his_way_out: false,
            outings: 0,
            came_for_him: None,
            crab_in: WHITE,
            signed: None,
            cast: Default::default(),
            money: Default::default(),
            ph1: Default::default(),
            shop: Default::default(),
            music: false,
            iss: Default::default(),
            iss_ready: false,
            news: None,
            news_seen: None,
            flush: None,
            flush_seen: None,
            now: 0,
            moves_at: None,
            smart: Smart::default(),
            shows: Shows::default(),
            waiting: None,
            here: true,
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
        // It'll be on Number One in a moment.
        if self.intro_to == ISS || self.intro.iter().any(|(channel, _)| *channel == ISS) {
            crate::iss::get_ready();
        }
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

    /// Whether its pictures go straight to the taskbar on the GPU (pms-draw's straight.rs), where a frame costs Explorer nothing: P&D's
    /// ticker runs at 60 a second there, and at 20 where each one's a frame of XAML for the whole taskbar.
    pub fn set_straight(&mut self, straight: bool) {
        self.money.set_straight(straight);
        self.iss.set_straight(straight);
    }

    /// Whether anybody's at the PC: nobody, and P&D holds its picture, as do the channels that move all the time (`frame`).
    pub fn set_here(&mut self, here: bool) {
        self.here = here;
        self.money.set_here(here);
    }

    /// Whether Number One is switched on, so that Smart-o-Matic may go there.
    pub fn set_iss(&mut self, ready: bool) {
        self.iss_ready = ready;
    }

    /// Whether something's playing, for pH1 to have a video to: Smart-o-Matic goes there only then.
    pub fn set_music(&mut self, playing: bool) {
        self.music = playing;
    }

    /// Smart-o-Matic as the settings have it now: for the next channel it lands on.
    pub fn set_smart(&mut self, smart: Smart) {
        self.smart = smart;
    }

    /// What the console's game is showing by itself, for Smart-o-Matic to wait for the end of.
    pub fn set_shows(&mut self, shows: Shows) {
        self.shows = shows;
    }

    /// The tank's rise whose news flash may break in now, if there's one (iss::breaking).
    pub fn set_news(&mut self, rise: Option<crate::iss::Rise>) {
        self.news = rise;
    }

    /// The flush that's just happened, if one has (iss::breaking_flush).
    pub fn set_flush(&mut self, flushed: Option<i64>) {
        self.flush = flushed;
    }

    /// What THC's card beside the remote says, while it's on THC: lines of its `info` (pimpcast.rs's `card_words`). Nothing on
    /// any other channel, or off.
    pub fn thc_words(&self) -> String {
        if self.on && CHANNELS[self.channel] == 5 && !self.visited() { self.cast.card_words() } else { String::new() }
    }

    /// What pH1's card beside the remote says, while it's on that.
    pub fn ph1_words(&self) -> String {
        if self.on && !self.in_intro && CHANNELS[self.channel] == MUSIC && !self.visited() { self.ph1.card_words() } else { String::new() }
    }

    /// Whether it's showing Number One, past the run through the channels, and nobody's there instead.
    pub fn on_iss(&self) -> bool {
        self.on && !self.in_intro && CHANNELS[self.channel] == ISS && !self.visited()
    }

    /// Whether somebody's on it who isn't on its channel: the cable guy, or Captain Midnight.
    fn visited(&self) -> bool {
        self.guy.is_some() || self.broken.is_some()
    }

    /// Whether either may be: not while it's off or running through its channels, nor over what the console's putting out (`game`).
    fn open_to_visits(&self, game: bool) -> bool {
        self.on && !self.in_intro && !(game && CHANNELS[self.channel] == GAME)
    }

    /// How it is with the internet, for the cable guy.
    pub fn set_outage(&mut self, outage: Option<crate::outage::Out>) {
        self.outage = outage;
    }

    /// Captain Midnight's visit, if he's breaking in.
    pub fn set_trouble(&mut self, trouble: Option<(u64, Trouble, i64)>) {
        self.trouble = trouble;
    }

    /// The crab's walk, if he's on one, and whether it's this set he climbs out of: one that's on another channel goes to his for it. A
    /// set that was told to stay where it was goes back there once he's in; Smart-o-Matic counts it as where it landed.
    pub fn set_outing(&mut self, outing: Option<crate::crab::Outing>, mine: bool) {
        let which = outing.as_ref().map_or(self.outings, |o| o.which);
        if mine && self.on && which != self.outings {
            (self.outings, self.came_for_him) = (which, None);
            self.intro.clear();
            self.in_intro = false;
            let was = CHANNELS[self.channel];
            // The shopping channel's his as well: he can leave by that.
            if was != CRAB_CHANNEL && was != crate::shop::CHANNEL {
                self.came_for_him = (!self.shuffle).then_some(was);
                self.tune(CRAB_CHANNEL);
            }
        }
        if outing.is_none()
            && let Some(was) = self.came_for_him.take()
            && CHANNELS[self.channel] == CRAB_CHANNEL
        {
            self.tune(was);
        }
        (self.his_way_out, self.outing) = (mine && outing.is_some(), outing);
    }

    /// The outage the cable guy's to be on this set about, if there's one, and he hasn't been sent away.
    fn has_the_guy(&self, game: bool) -> Option<crate::outage::Out> {
        self.outage.filter(|out| self.open_to_visits(game) && self.sent_away != Some(out.since))
    }

    /// Cuts Captain Midnight off, or sends the cable guy away for the rest of this outage: whether either was there.
    fn send_away(&mut self) -> bool {
        // Somebody's choosing channels: it stays on what they choose.
        self.came_for_him = None;
        if self.broken.take().is_some() {
            self.cut_off = self.trouble.map_or(self.cut_off, |(which, ..)| which);
            self.drawn = None;
            return true;
        }
        if self.guy.take().is_none() {
            return false;
        }
        self.sent_away = self.outage.map(|out| out.since);
        self.drawn = None;
        true
    }

    /// A frame of Captain Midnight breaking in about `trouble`, `on` ms into it: the picture there was comes apart, his bars, his message,
    /// and that comes apart too.
    fn break_in(&mut self, c: &mut Canvas, trouble: Trouble, on: i64) {
        use crate::trouble::{BARS, ON_FOR, TEARS};
        (self.between, self.number, self.number_was_up, self.console, self.drawn, self.drawn_size) = (false, 0, false, false, None, (c.w, c.h));
        let tearing = !(TEARS..ON_FOR - TEARS).contains(&on);
        let says = if on < BARS { Says::Nothing } else { Says::About(trouble) };
        if on >= TEARS {
            self.midnight(c, says);
        }
        if tearing {
            self.tear(c);
        }
        self.broken = Some(if tearing { Break::Tearing } else { Break::Card(says) });
    }

    /// The picture as a set that's losing it has it: every row further along than the one above, and some of them static.
    fn tear(&mut self, c: &mut Canvas) {
        let (w, h) = (c.w, c.h);
        let lean = self.random(w as u32) as usize;
        self.snow_from = self.seed;
        for y in 0..h {
            c.px[y * w * 4..(y + 1) * w * 4].rotate_left(lean * y / h % w * 4);
            if self.random(3) == 0 {
                for x in 0..w {
                    let v = self.random(256) as u8;
                    c.set(x, y, [v, v, v]);
                }
            }
        }
    }

    /// Captain Midnight's card as it's on the set, for its feed.
    fn midnight_moment(&self, says: Says) -> feed::Moment {
        let (w, h) = self.drawn_size;
        feed::Moment::Midnight { tape: self.tape, from: self.tape_from, rows: h.min(usize::from(u16::MAX)) as u16, wide: w.min(usize::from(u16::MAX)) as u16, says }
    }

    /// A frame of the cable guy's visit: whether it's a new one.
    fn visit(&mut self, dt: i64, c: &mut Canvas, out: crate::outage::Out) -> bool {
        let size = (c.w, c.h);
        let (mut visit, resized) = (self.guy.unwrap_or_default(), self.drawn_size != size);
        let came = self.guy.is_none();
        visit.go_on(if came { 0 } else { dt }, out);
        let held = Some((HELD, c.w, c.h));
        (self.between, self.number_was_up, self.console, self.drawn_size) = (false, false, false, size);
        self.number = 0;
        // With nobody there he holds still too, but only once he's pulled in: held any sooner, there's only snow on the set for them to
        // come back to.
        if !came && !resized && (self.drawn == held && !self.here || visit.on < visit.next) {
            self.guy = Some(visit);
            return false;
        }
        self.drawn = if self.here || !visit.parked() { None } else { held };
        visit.step();
        cable_guy::snow(c, &mut self.seed);
        cable_guy::draw(c, &visit, out, (self.now / 1000) as i64);
        self.guy = Some(visit);
        true
    }

    /// Plays one of Number One's bumps or shows, on its channel, now: as it's asked for. A set that's off is switched on for it.
    pub fn bump(&mut self, due: crate::iss::Due) {
        if !self.on {
            self.press(Button::TvPower);
        }
        // Tuned to it only from elsewhere (or its run through the channels): tuning starts the channel over, which would lose the
        // picture WE'LL BE RIGHT BACK freezes, and the set already on it is interrupted rather than tuned in.
        if !self.on_iss() {
            self.pick(ISS);
        }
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

    /// Whether it's on H$N.
    fn on_shop(&self) -> bool {
        self.on && CHANNELS[self.channel] == SHOP
    }

    /// Whether it's on: every channel has a feed, which its remote's card, the Media Pimper, plays (crate::feed; pimpcast.rs's and
    /// money/'s `feed`, feed.rs's for the set's own channels, the console's own picture on its component cable).
    pub fn on_feed(&self) -> bool {
        self.on
    }

    /// The channel it's on.
    pub fn channel(&self) -> u32 {
        CHANNELS[self.channel]
    }

    /// What it's showing now, `now` on the wall clock (ms), for its channel's feed to show the same (crate::feed's `thread`): none
    /// before its first picture there. Between channels, the static it's showing, which the tuner card shows too, tuning with it;
    /// or, going to the console's, nothing yet on the capture card's input. `console` is the console's screen, if it's on and
    /// there to be shown, and `game` what's in it.
    pub(crate) fn feed_moment(&self, now: i64, console: Option<&Arc<Screen>>, game: &str) -> Option<crate::feed::thread::Moment> {
        use crate::feed::thread::{ConsoleMoment, Moment};
        use feed::Moment as Own;
        let channel = CHANNELS[self.channel];
        match self.broken {
            Some(Break::Card(says)) => return Some(Moment::Set(self.midnight_moment(says))),
            Some(Break::Tearing) => return Some(Moment::Set(Own::Snow(self.snow_from))),
            None => {}
        }
        if let (Some(visit), Some(out)) = (&self.guy, self.outage) {
            return Some(Moment::Set(Own::CableGuy(cable_guy::Order { why: out.why, done: visit.done(), minutes: (now / 1000 - out.since) / 60 })));
        }
        if self.between {
            return Some(Moment::Tuning { from: self.snow_from, component: channel == GAME });
        }
        let (w, h) = self.drawn_size;
        if w == 0 || h == 0 {
            return None;
        }
        match channel {
            2 => Some(Moment::Set(Own::Bars)),
            CRAB_CHANNEL => Some(Moment::Set(match self.signed {
                Some(down) => Own::CrabsOut(down),
                None => Own::Crab { x: self.logo.0 / self.crab_room.0.max(1.0), y: self.logo.1 / self.crab_room.1.max(1.0), color: self.crab_in },
            })),
            4 => Some(Moment::Set(Own::Snow(self.snow_from))),
            5 => Some(Moment::Thc(self.cast.moment(now))),
            MONEY => self.money.moment().map(Moment::Money),
            MUSIC => Some(Moment::Ph1(self.ph1.moment(now))),
            SHOP => Some(Moment::Shop(self.shop.moment(now))),
            GAME => Some(Moment::Console(match console {
                Some(c) => ConsoleMoment { pid: c.writer(), pictures: c.own_frames(), on: c.own_on(), game: game.to_string(), screen: Some(c.clone()) },
                None => ConsoleMoment { game: game.to_string(), ..ConsoleMoment::default() },
            })),
            ISS => self.iss.feed_moment().map(Moment::Iss),
            _ => Some(Moment::Set(self.midnight_moment(if self.number_was_up { Says::Nothing } else { Says::Hbo }))),
        }
    }

    /// How long until its channel's feed moves next, in ms: when it's to look again, to give the feed the moment it's at.
    pub fn feed_due(&self, now: i64) -> Option<i64> {
        if self.broken.is_some() {
            return None;
        }
        if self.guy.is_some() {
            return Some(REST_MS as i64);
        }
        match CHANNELS[self.channel] {
            5 => Some(self.cast.feed_due()),
            MONEY => self.money.due(now.max(0) as u64),
            MUSIC => Some(self.ph1.feed_due(now)),
            SHOP => Some(self.shop.feed_due(now)),
            ISS => Some(self.iss.feed_due()),
            _ => None,
        }
    }


    pub fn is_on(&self) -> bool {
        self.on
    }

    fn random(&mut self, below: u32) -> u32 {
        next_number(&mut self.seed, below)
    }

    /// What time it is, in milliseconds: for the next frame.
    pub fn set_clock(&mut self, now: u64) {
        self.now = now;
        // THC's box goes on by the wall clock, the same under every set (pimpcast.rs's `Crashes`).
        self.cast.set_clock(now as i64);
    }

    /// Smart-o-Matic's part of a frame: a set that's on and left to itself moves on once it's seen enough, or at once to Number One
    /// when there's news, but not in the middle of the news, nor in the middle of a race or a demo on the console's channel. One
    /// that's off, held, or running through its channels starting up, forgets what it had in mind.
    fn think(&mut self) {
        if !self.on || self.in_intro || !self.shuffle || self.visited() {
            self.moves_at = None;
            self.waiting = None;
        } else if self.breaking_news() || self.breaking_flush() {
            // On Number One for the news, which counts as where it landed: it stays as long as it would have.
        } else if self.his_way_out && CHANNELS[self.channel] == CRAB_CHANNEL {
            // Not till the crab's back in.
        } else if self.seen_enough() && !(CHANNELS[self.channel] == ISS && self.iss.flashing()) && !(CHANNELS[self.channel] == SHOP && crate::shop::dealing(self.now as i64)) && !self.waits_for_the_end() {
            self.wander();
        }
    }

    /// Past its time on the console's channel, with the console's picture up: whether it stays on, as the settings say it does
    /// (`wait_for_the_end`), for the race or demo on the screen to end. It waits while one's on, until one's ended (the next can
    /// begin at once: ROCK's races, and the last two of Doom's demos), and no more than `WAIT_AT_MOST` past its time. With none
    /// on (POOM between demos, on its title or a page), it goes at once.
    fn waits_for_the_end(&mut self) -> bool {
        let past = self.moves_at.map_or(0, |at| self.now.saturating_sub(at));
        let on = self.smart.wait_for_the_end && CHANNELS[self.channel] == GAME && self.console && self.shows.on;
        let waits = on && self.waiting.is_none_or(|ended| ended == self.shows.ended);
        if waits && past >= WAIT_AT_MOST {
            crate::log(format!("TV: Smart-o-Matic waited {} s past its time on channel {GAME} for the race or demo there to end, and goes on", past / 1000));
            self.waiting = None;
            return false;
        }
        self.waiting = waits.then(|| self.waiting.unwrap_or(self.shows.ended));
        waits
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
    /// channel's stay, and a random while more, up to the settings' share of that (half, as usual); and on the shopping channel, till
    /// what's on by then is over.
    fn seen_enough(&mut self) -> bool {
        match self.moves_at {
            Some(at) => self.now >= at,
            None => {
                let worth = self.smart.stay(CHANNELS[self.channel]);
                let extra = (worth * u64::from(self.smart.extra_percent) / 100).min(u64::from(u32::MAX - 1));
                let at = self.now + worth + u64::from(self.random(extra as u32 + 1));
                self.moves_at = Some(if CHANNELS[self.channel] == SHOP { crate::shop::seen_out(at as i64) as u64 } else { at });
                false
            }
        }
    }

    /// The channel just changed.
    fn tuned(&mut self) {
        (self.snow, self.more_snow) = (SNOW, MORE_SNOW);
        self.number = NUMBER;
        self.word = None;
        self.drawn = None;
        self.shown = 0;
        self.moves_at = None;
        self.waiting = None;
        self.cast.restart();
        self.money.restart();
        self.ph1.restart();
        self.shop.restart();
        self.iss.restart();
        if self.on && CHANNELS[self.channel] == ISS {
            crate::iss::get_ready();
        }
    }

    fn tune(&mut self, channel: u32) {
        self.channel = CHANNELS.iter().position(|c| *c == channel).unwrap_or(FIRST);
        self.tuned();
    }

    /// A channel picked from the list: it stays there.
    pub fn pick(&mut self, channel: u32) {
        if self.on && CHANNELS.contains(&channel) {
            self.send_away();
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
            // Somebody's there: up or down gives the set its own channel back.
            Button::ChannelUp | Button::ChannelDown if self.send_away() => self.tuned(),
            Button::ChannelUp => self.step(1),
            Button::ChannelDown => self.step(-1),
            Button::Shuffle => {
                self.send_away();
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
            | Button::FewerSets
            | Button::Attract
            // The Media Pimper's pin: its window's another's to open (pimper.rs).
            | Button::PimperWindow
            // A Twatch TV's keys (and a double click, which is TWATERAMA): this set has neither.
            | Button::Twaterama
            | Button::TwitchPage => {}
            // THC's crash key, on its card beside the remote: the box goes down now, if it's up and this set's showing it.
            Button::Crash => {
                if CHANNELS[self.channel] == 5 {
                    self.cast.ask_crash();
                }
            }
            Button::GameChannel => {
                self.send_away();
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
        if self.send_away() {
            self.tuned();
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

    /// Whether it's on the shopping channel, with nothing else over it.
    pub(crate) fn shopping(&self) -> bool {
        self.on && CHANNELS[self.channel] == SHOP && self.broken.is_none() && self.guy.is_none()
    }

    /// Somewhere else. Captain Midnight is an event: it's rarer than the others.
    fn wander(&mut self) {
        let last = CHANNELS.len() - 1;
        loop {
            let pick = if self.random(MIDNIGHT_ODDS) == 0 { last } else { self.random(last as u32) as usize };
            let shows = match CHANNELS[pick] {
                GAME => self.console_ready,
                ISS => self.iss_ready,
                MUSIC => self.music,
                SHOP => self.random(SHOP_ODDS) == 0,
                _ => true,
            };
            if pick != self.channel && shows {
                self.channel = pick;
                break;
            }
        }
        self.tuned();
    }

    fn snow(&mut self, c: &mut Canvas) {
        self.snow_from = self.seed;
        for y in 0..c.h {
            for x in 0..c.w {
                let v = (self.random(256)) as u8;
                c.set(x, y, [v, v, v]);
            }
        }
    }

    /// The crab, where the wall clock has it (`crab_at`): the same on every set of a size, and gone on while nobody was watching. Or on
    /// his way to the corner he climbs out by, going red as he is out there, and from it once he's back; and while he's out, his sign.
    fn bounce(&mut self, c: &mut Canvas) {
        c.fill(BLACK);
        let tall = (c.h * 2 / 5).max(4);
        if self.shape.as_ref().is_none_or(|s| s.height != tall) {
            self.shape = logo_shape(tall);
        }
        let Some(shape) = &self.shape else { return };
        let (room_x, room_y) = ((c.w.saturating_sub(shape.width)) as f32, (c.h.saturating_sub(shape.height)) as f32);
        self.crab_room = (room_x, room_y);
        let room = (room_x, room_y);
        let (x, y, color) = crab_at(self.now, c.h, room);
        (self.logo, self.color, self.crab_in, self.signed) = ((x, y), color, LOGO_COLORS[color], None);
        if let Some(out) = &self.outing {
            use crate::crab::There;
            let corner = (if out.right { room_x } else { 0.0 }, room_y);
            // `far` of the way from the corner to a place of his on the channel.
            let from_the_corner = |(x, y, color): (f32, f32, usize), far: f32| {
                let on = |a: f32, b: f32| a + (b - a) * far;
                let mut to = LOGO_COLORS[color];
                for (v, red) in to.iter_mut().zip(CRAB_RED) {
                    *v = on(f32::from(red), f32::from(*v)).round() as u8;
                }
                ((on(corner.0, x), on(corner.1, y)), to)
            };
            match out.there(self.now) {
                There::Bounces => {}
                There::Goes(far, since) => (self.logo, self.crab_in) = from_the_corner(crab_at(since, c.h, room), 1.0 - far),
                There::Back(far) => (self.logo, self.crab_in) = from_the_corner((x, y, color), far),
                There::Out(down) => {
                    self.signed = Some((down * 100.0) as u8);
                    return sign::on_a_set(c, down);
                }
            }
        }
        shape.draw(c, self.logo.0, self.logo.1, self.crab_in);
    }

    /// The card with the message on it, kept: only the tape's faults change from frame to frame.
    fn midnight_card(&mut self, w: usize, h: usize, says: Says) {
        if self.card_for == Some((w, h, says)) {
            return;
        }
        self.card_for = Some((w, h, says));
        self.card.resize(w * h * 4, 0);
        let mut c = Canvas { w, h, px: &mut self.card };
        bars(&mut c);
        let lines = match says {
            Says::Nothing => return,
            Says::Hbo => MIDNIGHT.map(str::to_string).to_vec(),
            Says::About(trouble) => trouble.message(true),
        };
        // The fewer lines, the bigger: each as big as it goes across and in its share of the rows.
        let pitch = h / lines.len().max(1);
        for (i, line) in lines.iter().enumerate() {
            let least = (h / 48).max(1);
            let scale = (least..=(pitch.saturating_sub(2) / 5).max(least)).rev().find(|s| text_width(line, *s) <= w).unwrap_or(least);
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
    fn midnight(&mut self, c: &mut Canvas, says: Says) {
        let (w, h) = (c.w, c.h);
        self.midnight_card(w, h, says);
        // The tape's counter is the wall clock's: its band rolls on while nobody's watching, where it would have been.
        self.tape = self.now as u32;
        let band = h - 1 - (self.tape as usize / 130) % h;
        c.px.copy_from_slice(&self.card);
        self.tape_from = self.seed;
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
        let visit = self.trouble.filter(|(which, ..)| self.open_to_visits(game.is_some()) && self.cut_off != *which);
        if let Some((_, trouble, on)) = visit {
            self.break_in(&mut c, trouble, on);
            return true;
        }
        // He's off again: what was on, through a moment of snow.
        if self.broken.take().is_some() {
            self.tuned();
        }
        if let Some(out) = self.has_the_guy(game.is_some()) {
            return self.visit(dt, &mut c, out);
        }
        // It's back, or he's been sent away some other way: its own channel again, through a moment of snow.
        if self.guy.take().is_some() {
            self.tuned();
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
        self.drawn_size = (w, h);
        self.between = self.snow > 0;
        if self.snow > 0 {
            self.snow -= dt;
            if self.snow <= 0 && channel == ISS && self.more_snow > 0 && !crate::iss::is_ready() {
                (self.snow, self.more_snow) = (1, self.more_snow - dt.max(1));
            }
            self.snow(&mut c);
            self.drawn = None;
        } else {
            // With nobody there to see, the channels that move all the time hold the picture they had. (Number One and P&D see to
            // that themselves, the console's is its own to rest, and the test card holds still anyway.)
            if !matches!(channel, 2 | ISS | MONEY | GAME) {
                let held = Some((HELD, w, h));
                // (The crab's walk is seen through all the same: he's only out by himself where there's somebody.)
                if self.here || number_up || (channel == CRAB_CHANNEL && self.outing.is_some()) {
                    self.drawn = None;
                } else if self.drawn == held {
                    return false;
                } else {
                    self.drawn = held;
                }
            }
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
                3 => self.bounce(&mut c),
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
                MONEY => {
                    if !self.money.frame(self.now, &mut c, number_up) && !number_up {
                        return false;
                    }
                }
                MUSIC => {
                    if !self.ph1.frame(self.now as i64, &mut c, number_up) {
                        return false;
                    }
                }
                SHOP => {
                    if !self.shop.frame(self.now as i64, &mut c, number_up) {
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
                _ => self.midnight(&mut c, if number_up { Says::Nothing } else { Says::Hbo }),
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
        if self.broken.is_some() {
            return Some(0);
        }
        if let Some(visit) = &self.guy {
            return self.drawn.is_none().then_some((visit.next - visit.on).max(0));
        }
        if self.snow > 0 {
            return Some(0);
        }
        let mut due = self.in_intro.then_some(self.left.max(0));
        due = soonest(due, self.moves_at.map(|at| at.saturating_sub(self.now) as i64));
        due = soonest(due, if self.number > 0 { Some(self.number) } else { self.number_was_up.then_some(0) });
        let channel = match CHANNELS[self.channel] {
            2 => None,
            // Held, with nobody there.
            MUSIC | SHOP | 3..=5 | MIDNIGHT_CHANNEL if self.drawn.is_some_and(|(what, ..)| what == HELD) => None,
            5 => Some(self.cast.due()),
            ISS => Some(self.iss.due()),
            MONEY => self.money.due(self.now),
            MUSIC => Some(self.ph1.due(self.now as i64)),
            SHOP => Some(self.shop.due(self.now as i64)),
            // The console's frames come when they come: looked for every frame.
            GAME => self.console.then_some(0),
            // The crab, static and Midnight move all the time.
            _ => Some(0),
        };
        soonest(due, channel)
    }
}

/// Where the crab is at `now` on the wall clock (ms since 1970), on a set `h` pixels tall with `room` to move in, and its color: across
/// the screen in about five seconds, a third slower up and down, bouncing off the edges and changing color at each. Worked out from
/// the clock alone, as if it had been going since 1970 from the top left (the bounces folded back in), so that it's where it would
/// have been had the set stayed: on every set of the size, and on its card (which is given where it is in its room).
fn crab_at(now: u64, h: usize, (room_x, room_y): (f32, f32)) -> (f32, f32, usize) {
    // Pixels a millisecond, as it always went: across the screen in about five seconds.
    let speed = h as f64 / 48.0 * 0.012;
    let fold = |gone: f64, room: f32| -> (f32, u64) {
        let room = f64::from(room.max(1.0));
        let laps = (gone / room).floor();
        let into = gone - laps * room;
        let x = if (laps as u64).is_multiple_of(2) { into } else { room - into };
        (x as f32, laps as u64)
    };
    // From a little way in, as a set's first frame always was (3, 2).
    let gone = speed * now as f64;
    let (x, bounced_x) = fold(gone + 3.0, room_x);
    let (y, bounced_y) = fold(gone * 0.7 + 2.0, room_y);
    (x, y, ((bounced_x + bounced_y) % LOGO_COLORS.len() as u64) as usize)
}

/// What a set's last picture was (`Tv::drawn`), of a channel that moves all the time, held while nobody's at the PC.
const HELD: u32 = u32::MAX;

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
    /// The sets whose Media Pimper's been pinned, to be in a window of its own (pimper.rs).
    pinned: Mutex<Vec<String>>,
    /// How many sets there are: the console only runs while there's one.
    sets: AtomicUsize,
    /// What the game that's in the console is called, and the program that plays it (POOM, or ROCK).
    game_title: Mutex<String>,
    game_program: Mutex<String>,
    /// What the PIMPBOX card's PROGRAM and GAME drop-downs list, as the TV's info says it (cartridges::lists).
    game_lists: Mutex<String>,
    /// The speed demo the console's showing, as the TV's info lines say it for the PIMPBOX card (demos::showing): empty when it's
    /// showing none.
    game_demo: Mutex<String>,
    /// ROCK drawing in software because the graphics card's OpenGL fell over (rock::fallback), as it was when ROCK last started in
    /// the console: for the PIMPBOX card's warning (`rock_software` in the TV's info). None while another game's in, or there's no
    /// console.
    rock_software: Mutex<Option<crate::rock::Fallback>>,
    /// And one for the daemon to raise a notice of (`Screens::take_rock_software`): each fall, and the first ROCK started so in this
    /// run of the daemon. The last one there was news of, by when it fell over and for how long, so that it's said once.
    rock_news: Mutex<Option<crate::rock::Fallback>>,
    rock_told: Mutex<Option<(std::time::SystemTime, bool)>>,
    /// ATTRACT (cartridges::Attract): whether the console's going round its games by itself, and where it's got. What its key
    /// on the PIMPBOX card and what the console says change at once; the console's told what's become of it with the rest.
    attract: Mutex<crate::cartridges::Attract>,
    /// Smart-o-Matic as the settings have it, for every set.
    smart: Mutex<Smart>,
    /// What the console's game is showing by itself, as the console says (`Word::Showing`, `Word::Shown`): a race or a demo on its
    /// screen now, and how many have ended. Smart-o-Matic waits on the console's channel for the one that's on.
    show_on: AtomicBool,
    shows_ended: AtomicU32,
    /// The settings file, for opening the settings on.
    config: Mutex<PathBuf>,
    state: Mutex<HashMap<String, Kept>>,
}

impl Shared {
    fn console(&self) -> Option<Arc<Screen>> {
        self.console.lock().ok()?.clone()
    }

    fn attract(&self) -> std::sync::MutexGuard<'_, crate::cartridges::Attract> {
        self.attract.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// What the console's game is showing by itself.
    fn shows(&self) -> Shows {
        Shows { on: self.show_on.load(Ordering::Relaxed), ended: self.shows_ended.load(Ordering::Relaxed) }
    }

    /// Nothing of the game's own is on the screen: the console's stopped, off, or has another game going in, which starts at its
    /// title, or loading.
    fn nothing_shown(&self) {
        self.show_on.store(false, Ordering::Relaxed);
    }

    /// A game's started in the console (`game`, `POOM` or `ROCK`), or none's there: whether ROCK's drawing in software because the
    /// card's OpenGL fell over, as what the console left in ROCK's home says now; and news of it, if this fall hasn't been told.
    fn rock_started(&self, game: Option<&str>) {
        self.rock_is(if game == Some("ROCK") { crate::rock::fallback_with(self.game_pid.load(Ordering::Relaxed)) } else { None });
    }

    /// `rock_started`, with what's in ROCK's home read.
    fn rock_is(&self, now: Option<crate::rock::Fallback>) {
        if let Some(f) = &now
            && let Ok(mut told) = self.rock_told.lock()
            && *told != Some((f.since, f.once))
        {
            *told = Some((f.since, f.once));
            crate::log(format!("console: ROCK draws in software, as the graphics card's OpenGL fell over, {}: that's said in a notice", if f.once { "until the console starts again" } else { "for a week" }));
            if let Ok(mut news) = self.rock_news.lock() {
                *news = Some(f.clone());
            }
        }
        if let Ok(mut kept) = self.rock_software.lock() {
            *kept = now;
        }
    }

    /// What the TVs were showing, written whole (a file half written would lose it all at the next start), and said when it can't be.
    fn save(&self) {
        let text = state_text(&self.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner), self.game_on.load(Ordering::Relaxed));
        // The studio can't write in the settings' folder: the daemon keeps it.
        if crate::studio::inside() {
            return crate::studio::keep_state(&text);
        }
        if let Err(e) = crate::config::write_whole(&state_file(), text) {
            crate::log(format!("TV: couldn't keep what the TVs were showing: {e}"));
        }
    }
}

pub(crate) fn state_file() -> PathBuf {
    crate::config::beside_config("tv.txt")
}

/// How many TVs the settings put on the taskbar (Twatch's sets aside).
pub fn sets(config: &crate::config::Config) -> usize {
    config.meters.iter().filter(|m| is_tv(m)).count()
}

/// The names of the TVs the settings put on the taskbar (Twatch's sets aside), which are their screens' names too.
pub fn set_names(config: &crate::config::Config) -> Vec<String> {
    config.meters.iter().filter(|m| is_tv(m)).map(|m| m.label.clone()).collect()
}

/// What the settings call channel `channel`; one they don't list, by its number.
pub(crate) fn channel_name(channel: u32) -> String {
    use crate::lang::settings as s;
    let id = match channel {
        1 => s::TV_CHANNELS_1,
        2 => s::TV_CHANNELS_2,
        3 => s::TV_CHANNELS_3,
        4 => s::TV_CHANNELS_4,
        5 => s::TV_CHANNELS_5,
        37 => s::TV_CHANNELS_37,
        99 => s::TV_CHANNELS_99,
        304 => s::TV_CHANNELS_304,
        401 => s::TV_CHANNELS_401,
        1295 => s::TV_CHANNELS_1295,
        _ => return channel.to_string(),
    };
    id.t().to_string()
}

/// Whether `m` is one of the TV's sets.
fn is_tv(m: &crate::config::MeterSpec) -> bool {
    m.style == crate::config::Style::Screen && m.set.as_deref() != Some("twatch")
}

/// Opens the settings on `page` (the PIMPBOX's, or the TV's), in front: a click got us here, and passes that on. In the studio,
/// the daemon opens them, with your environment: the click's right to come in front goes to whoever opens them.
pub(crate) fn open_settings(config: &Path, page: &str) {
    use windows::Win32::UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow};
    if crate::studio::inside() {
        let _ = unsafe { AllowSetForegroundWindow(ASFW_ANY) };
        return crate::studio::open_settings(page);
    }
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

/// What each TV was showing, by its name, as `text` (tv.txt's) has it.
pub(crate) fn kept_sets(text: &str) -> HashMap<String, Kept> {
    parse_state(text).0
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

/// Where a set's pictures go: straight to the taskbar on a surface of the daemon's (pms-draw's straight.rs), once Explorer's said it's showing
/// that; until then, and whenever it can't be, through the screen's memory as ever.
#[derive(Default)]
struct Out {
    straight: Option<pms_draw::straight::Straight>,
    /// One being made, on a thread of its own: what it made, once it's done.
    making: Option<std::sync::mpsc::Receiver<Result<pms_draw::straight::Straight, String>>>,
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
                self.making = Some(pms_draw::straight::Straight::make(w, h));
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

/// How long the TAP's Media Pimper card goes on counting as open with nothing heard from it (it says so twice a second, `Screen::watch`):
/// a TAP that's gone mustn't leave the feed drawing for nobody.
const FEED_WATCHED: u64 = 3000;

/// When a set last had its Media Pimper card up (ms since 1970, `pms_screen::now_ms`): whoever has the card up is watching, mouse or
/// no mouse, and nothing on a set waits for them to touch it.
static CARD_UP_AT: AtomicU64 = AtomicU64::new(0);

/// Whether a Media Pimper card is up on any set, or was a moment ago: somebody's watching TV. PTV's skater, its bumps and P&D's
/// picture go on then, however long since the keyboard or the mouse were touched (iss's `When::now`, money's `here`).
pub(crate) fn card_up() -> bool {
    pms_screen::now_ms().saturating_sub(CARD_UP_AT.load(Ordering::Relaxed)) < FEED_WATCHED
}

/// A remote's key for the next game in the console, or the one before (`back`): of `games`, from the one that's in (which ATTRACT
/// may have put there; else what's `chosen`), and `choose`n. Picking one stops ATTRACT; with nothing else to go to, or none chosen,
/// nothing's been picked, and nothing changes.
fn pick_another(shared: &Shared, games: &[crate::cartridges::Cartridge], back: bool, chosen: impl FnOnce() -> Option<crate::cartridges::Cartridge>, choose: impl FnOnce(&crate::cartridges::Cartridge) -> Result<(), String>) {
    let showing = shared.attract().showing().cloned();
    let Some(to) = crate::cartridges::next(games, showing.or_else(chosen).as_ref(), back) else { return };
    match choose(&to) {
        Ok(()) => shared.attract().picked(),
        Err(e) => crate::log(format!("console: couldn't choose {}: {e}", to.name())),
    }
}

/// A program or a game picked from the PIMPBOX card's drop-downs (`pick`, by where it is in what `cartridges::lists` said of
/// `games`): `choose`n, as a remote's game keys choose, and ATTRACT stops. A program is the game it plays: what's in, if it's
/// that program's (ATTRACT's, else what's `chosen`); else POOM's WAD (`poom_plays`), or ROCK. Picked while ATTRACT's on, even
/// the game that's in is a pick, and stays; while it's off, that changes nothing. One that isn't there any more is nothing.
fn pick_from_card(shared: &Shared, pick: pms_screen::Pick, games: &[crate::cartridges::Cartridge], chosen: impl FnOnce() -> Option<crate::cartridges::Cartridge>, poom_plays: impl FnOnce() -> Option<crate::cartridges::Cartridge>, choose: impl FnOnce(&crate::cartridges::Cartridge) -> Result<(), String>) {
    let (attracting, showing) = {
        let attract = shared.attract();
        (attract.is_on(), attract.showing().cloned())
    };
    let in_console = showing.or_else(chosen);
    let Some(to) = crate::cartridges::picked(games, in_console.as_ref(), poom_plays().as_ref(), pick) else {
        crate::log(format!("console: {pick:?} on the PIMPBOX card is no game here (any more)"));
        return;
    };
    if !attracting && in_console.as_ref() == Some(&to) {
        return;
    }
    match choose(&to) {
        Ok(()) => {
            shared.attract().picked();
            crate::log(format!("console: {} picked on the PIMPBOX card", to.name()));
        }
        Err(e) => crate::log(format!("console: couldn't choose {}: {e}", to.name())),
    }
}

fn run(name: &str, stop: &AtomicBool, shared: &Shared) {
    // In the studio, the daemon makes it, and hands it over: what a sandboxed studio made by its name would be its container's own,
    // where Explorer wouldn't find it.
    let made = if crate::studio::inside() { crate::studio::screen(name) } else { Screen::create(name) };
    let screen = match made {
        Ok(s) => Arc::new(s),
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
    let mut gray = crate::shop::gray::Gray::default();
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
    let mut ph1_said: Option<(Instant, String)> = None;
    // What the PIMPBOX card's warning says of ROCK in software, when that was, and of which: its times are "today" or a date.
    let mut rock_said: Option<(Instant, crate::rock::Fallback, String)> = None;
    // An offer of a bigger picture made before (by a daemon before this one) is no more.
    if screen.preview().2 != 0 {
        screen.offer_preview(0, 0);
    }
    while !stop.load(Ordering::Relaxed) {
        // Explorer may have changed its mind about the surface while the set rested (a new TAP that won't take it).
        out.follow(name, &screen, &px);
        // How fast P&D's ticker goes follows where the pictures go; and with nobody at the PC, it holds.
        tv.set_straight(out.direct);
        // Somebody may be watching: at the PC (money's `here`: the keyboard or the mouse touched in the last ten minutes, the display
        // on, the session not locked), or with its card up, whatever the mouse says.
        let card = tv.on_feed() && screen.preview_wanted().is_some() && screen.watched_within(FEED_WATCHED);
        if card {
            CARD_UP_AT.store(pms_screen::now_ms(), Ordering::Relaxed);
        }
        tv.set_here(card || crate::money::here());
        let (has_game, game_on, battery) = (shared.has_game.load(Ordering::Relaxed), shared.game_on.load(Ordering::Relaxed), shared.battery.load(Ordering::Relaxed));
        let autostart = shared.autostart.load(Ordering::Relaxed);
        tv.set_game(has_game, has_game && (game_on || autostart));
        tv.set_iss(crate::iss::switched_on());
        tv.set_music(crate::ph1::is_on());
        tv.set_news(crate::iss::breaking());
        tv.set_outage(crate::outage::now());
        tv.set_trouble(crate::trouble::now());
        let outing = crate::crab::now();
        let mine = outing.as_ref().is_some_and(|o| *o.set == *name);
        tv.set_outing(outing, mine);
        tv.set_flush(crate::iss::breaking_flush());
        tv.set_smart(*shared.smart.lock().unwrap_or_else(std::sync::PoisonError::into_inner));
        tv.set_shows(shared.shows());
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
                    // Another game in the console: the next there is, or the one before, round and round, Doom's and ROCK
                    // alike. It's kept, as the settings' choice of game is.
                    Button::GameNext | Button::GamePrev => pick_another(shared, &crate::cartridges::list(), *button == Button::GamePrev, crate::cartridges::chosen, crate::cartridges::choose),
                    // ATTRACT's key, on the PIMPBOX card: on from the game that's in, or off.
                    Button::Attract if has_game => {
                        let mut attract = shared.attract();
                        attract.press(None);
                        crate::log(format!("console: ATTRACT's key on the PIMPBOX card: it's {} now", if attract.is_on() { "on" } else { "off" }));
                    }
                    // The console's told straight away, if it's on: its picture changes size as it is. And the settings are
                    // told, for the next time it's switched on.
                    Button::Video480 | Button::Video720 => {
                        let which = u32::from(*button == Button::Video720);
                        shared.video.store(which, Ordering::Relaxed);
                        shared.video_asked.store(which + 1, Ordering::Relaxed);
                        if let Some(console) = shared.console() {
                            console.press(*button);
                        }
                    }
                    Button::NukeTv => {
                        if let Ok(mut nuked) = shared.nuked.lock() {
                            nuked.push(name.to_string());
                        }
                    }
                    Button::PimperWindow => {
                        if let Ok(mut pinned) = shared.pinned.lock() {
                            pinned.push(name.to_string());
                        }
                    }
                    _ => {}
                }
                tv.press(*button);
            }
        }
        if let Some(channel) = screen.take_tune() {
            // A program or a game picked from the PIMPBOX card's drop-downs: nothing to do with the set's channel.
            if let Some(pick) = pms_screen::Pick::from_tune(channel) {
                pick_from_card(shared, pick, &crate::cartridges::list(), crate::cartridges::chosen, || crate::wads::chosen().map(crate::cartridges::Cartridge::Poom), crate::cartridges::choose);
            // One of Number One's card's keys for the skate park.
            } else if let Some(key) = pms_screen::Control::from_tune(channel) {
                crate::iss::skate_control(key);
            // The tank doing something as if the station had: the card's DEBOOG keys.
            } else if let Some(what) = pms_screen::Pretend::from_tune(channel) {
                crate::iss::pretend(what);
            // Its sky and light: global illumination, and the DEBOOG keys' fake Sun.
            } else if let Some(key) = pms_screen::SkyKey::from_tune(channel) {
                crate::iss::sky_key(key);
            // One of channel 1's keys, for whatever's playing the music.
            } else if let Some(key) = pms_screen::Deck::from_tune(channel) {
                crate::ph1::press(key);
            // The shopping channel's, for what's on it; from anywhere else they go there.
            } else if let Some(key) = pms_screen::Till::from_tune(channel) {
                if tv.shopping() { crate::shop::press(key) } else { tv.pick(crate::shop::CHANNEL) }
            // One of Number One's bumps, asked for: on its channel, now.
            } else if channel >= pms_screen::BUMP {
                tv.bump(crate::iss::asked_for(channel - pms_screen::BUMP));
            } else {
                tv.pick(channel);
                asked |= channel == GAME;
            }
            changed = true;
        }
        // The Media Pimper's picture dragged or its wheel turned: Number One's free camera looking round, or its flying one flying.
        let look = screen.take_look();
        if look != [0; 5] {
            crate::iss::skate_look(look);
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
                        open_settings(&config, "iss");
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
        let program = shared.game_program.lock().map(|t| t.clone()).unwrap_or_default();
        let demo = shared.game_demo.lock().map(|t| t.clone()).unwrap_or_default();
        let video = crate::config::CONSOLE_VIDEO.get(shared.video.load(Ordering::Relaxed) as usize).copied().unwrap_or_default();
        // And whether ATTRACT's on, or why it's off: `on`, `off`, `played`, `picked`.
        let attract = shared.attract().going().said();
        // And what its PROGRAM and GAME drop-downs list.
        let lists = shared.game_lists.lock().map(|t| t.clone()).unwrap_or_default();
        // And while ROCK's in it, drawing in software because the graphics card's OpenGL fell over, its warning: said again each minute,
        // as its times say "today" or the date.
        let rock = shared.rock_software.lock().ok().and_then(|f| f.clone());
        match rock {
            Some(f) if rock_said.as_ref().is_none_or(|(at, was, _)| *was != f || at.elapsed() >= Duration::from_secs(60)) => {
                let line = rock_software_line(&f);
                rock_said = Some((Instant::now(), f, line));
            }
            Some(_) => {}
            None => rock_said = None,
        }
        let rock = rock_said.as_ref().map_or("", |(.., line)| line.as_str());
        let mut info = format!("alone\t{}\ngame\t{title}\nprogram\t{program}\nevicted\t{}\nvideo\t{video}\nattract\t{attract}\n{lists}{demo}{rock}", u8::from(alone), tv.evicted.unwrap_or_default());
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
        // On THC's channel, what its card beside the remote says: the box, and its crash key.
        let thc = tv.thc_words();
        if !thc.is_empty() {
            if !info.ends_with('\n') {
                info.push('\n');
            }
            info.push_str(&thc);
        }
        // On pH1's, whose look is on and what's heard of the song: twice a second, which is as often as a remote looks.
        if ph1_said.as_ref().is_none_or(|(at, _)| at.elapsed() >= Duration::from_millis(500)) {
            ph1_said = Some((Instant::now(), tv.ph1_words()));
        }
        if let Some((_, words)) = ph1_said.as_ref().filter(|(_, words)| !words.is_empty()) {
            if !info.ends_with('\n') {
                info.push('\n');
            }
            info.push_str(words);
        }
        // What the card round its channel's feed says: its words, the input it comes in on, and while the feed plays, what's on.
        if tv.on_feed() {
            if !info.ends_with('\n') {
                info.push('\n');
            }
            info.push_str(&crate::feed::card_words(crate::feed::Input::of(tv.channel())));
            info.push_str(&crate::feed::thread::about(name));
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
        // A game's in front: one picture saying so, on a set that's on, and nothing more until it's over: nor its channel's feed, for a
        // card or a window that's still up, which would go on being drawn as it was. Its remote still works.
        if shared.gaming.load(Ordering::Relaxed) && tv.on && !shared.resting.load(Ordering::Relaxed) {
            crate::feed::thread::withdraw(name);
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
        let asleep = shared.resting.load(Ordering::Relaxed) || (shared.hidden.load(Ordering::Relaxed) && !card) || (battery && touched.elapsed() > AWAKE && !card);
        let Some((w, h)) = screen.wanted().filter(|_| !asleep) else {
            crate::feed::thread::withdraw(name);
            out.idle(&screen, &px);
            last = Instant::now();
            screen.rest(REST_MS);
            continue;
        };
        // Seen in Smart-o-Matic, for the PIMPBOX's achievements.
        if tv.on && tv.shuffle {
            crate::achievements::smart_o_matic_seen();
        }
        // A rest, and a tick at the slowest rate after it, is the longest between frames that's meant.
        let dt = last.elapsed().as_millis().min(u128::from(REST_MS) + 100) as i64;
        last = Instant::now();
        px.resize((w * h * 4) as usize, 0);
        let drew = tv.frame(dt, w as usize, h as usize, &mut px, console.as_deref());
        // In black and white, where that's been bought: all but the console's own channel, which is somebody else's game.
        let going = gray.step();
        let shown = if tv.on_console() { std::borrow::Cow::Borrowed(&px[..]) } else { gray.over(&px, w as usize, tv.on_shop()) };
        if drew || going {
            out.show(name, &screen, w, h, &shown);
        } else {
            out.idle(&screen, &shown);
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
        // The channel's feed, while its card's open on this set and says so: the moment it's at, for the feeds' thread to draw
        // (crate::feed's `thread`), which this never waits for; and it looks again when the feed next moves, to give it the next.
        let mut wait = if gray.going() { 0 } else { rest_after(drew, &tv) };
        let now = pms_screen::now_ms() as i64;
        let carded = tv.on_feed() && screen.preview_wanted().is_some() && screen.watched_within(FEED_WATCHED);
        match tv.feed_moment(now, console.as_ref(), &title).filter(|_| carded) {
            Some(moment) => {
                // On the console's channel, the console's asked for its own pictures, which it puts out only while they're wanted.
                if let (crate::feed::thread::Moment::Console(_), Some(console)) = (&moment, &console) {
                    console.want_own();
                }
                crate::feed::thread::publish(name, &screen, moment, now.max(0) as u64);
                wait = wait.min(tv.feed_due(now).map_or(REST_MS, |d| d.max(0) as u64));
            }
            None => crate::feed::thread::withdraw(name),
        }
        let now = pms_screen::now_ms();
        screen.rest(pms_screen::tick(now, rate, wait) - now);
    }
    crate::feed::thread::withdraw(name);
    out.stop(&screen);
}

/// The sets, one for each `screen` meter, and the console behind them.
#[derive(Default)]
pub struct Screens {
    sets: Vec<(String, JoinHandle<()>, Arc<AtomicBool>)>,
    shared: Arc<Shared>,
    game: Option<pms_spawn::Child>,
    /// What's in the console.
    playing: Option<crate::cartridges::Cartridge>,
    loaded: bool,
    load: crate::load::Load,
    /// When the game ended by itself lately: one that keeps falling over stays off.
    falls: Vec<Instant>,
    /// The console is staying though memory is short, and whether that's yet to be said.
    spared: bool,
    spared_news: bool,
    /// The console's there, but switched off: dark, with no game going, and its display still there if it was out.
    game_off: bool,
    /// The video mode the console that's there was last told of.
    game_video: String,
    /// Whether each game's to be sandboxed, POOM and ROCK, as the settings say; and whether the console that's there was started
    /// so. And which of them it was given, POOM and ROCK: not ROCK, if ROCK's data came after it, nor one whose sandbox couldn't
    /// be made.
    poom_sandboxed: bool,
    rock_sandboxed: bool,
    game_sandboxed: (bool, bool),
    game_can: (bool, bool),
    /// When the console's in efficiency mode, as the settings say; and as the console that's there was told.
    poom_efficient: String,
    game_efficient: String,
    /// The last lines the game wrote to its stderr: a panic says why there, and nowhere else.
    game_said: Arc<Mutex<std::collections::VecDeque<String>>>,
    /// The games whose sandbox couldn't be made when the console last started, or was to, POOM and ROCK: ATTRACT passes them by.
    refused: (bool, bool),
    /// The game the console was last to start with, and couldn't for that, when, and with which sandboxes (`try_again`).
    unplayable: Option<(Instant, crate::cartridges::Cartridge, (bool, bool))>,
    /// For ATTRACT: the choice as it was written when it last looked (written again since, it's a game picked), how many of its
    /// changes the console's been told of, and what's to be said on a card about its stopping (why, and the game it stopped on).
    choice_seen: Option<String>,
    attract_told: u32,
    attract_news: Option<(crate::cartridges::Going, String)>,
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

/// How long a game the console couldn't be started with, as its sandbox couldn't be made, waits to be tried again: rather than
/// every turn of the daemon's loop, a sandbox made (or not) and a line in the log each time.
const UNPLAYABLE_AGAIN: Duration = Duration::from_secs(60);

/// Whether the console's to try starting with `cartridge` at `now`, the sandboxes being as `sandboxes` says, after the last it
/// couldn't be started with (`unplayable`: which, when, with which sandboxes). Another game, or those switched, at once; the same,
/// UNPLAYABLE_AGAIN on.
fn try_again(unplayable: Option<&(Instant, crate::cartridges::Cartridge, (bool, bool))>, cartridge: &crate::cartridges::Cartridge, sandboxes: (bool, bool), now: Instant) -> bool {
    unplayable.is_none_or(|(at, game, then)| game != cartridge || *then != sandboxes || now.duration_since(*at) >= UNPLAYABLE_AGAIN)
}

/// What the console's to be started with (`start_console`).
pub(crate) struct ConsoleAsk {
    pub cartridge: crate::cartridges::Cartridge,
    pub video: String,
    pub on: bool,
    /// When it's in efficiency mode, as the settings say.
    pub efficient: String,
    /// Whether ATTRACT's going round its games: for it to say over its picture when that stops.
    pub attract: bool,
    /// Whether POOM and ROCK are each to be sandboxed.
    pub sandboxes: (bool, bool),
    /// The process it ends with, which it watches: the studio, or the daemon.
    pub parent: u32,
}

/// What came of starting it: which of POOM and ROCK it could be given (not one whose sandbox couldn't be made, nor ROCK without its
/// data), and the console with the screen it puts its picture on; None if what was asked for can't be played; or why it couldn't
/// be started.
pub(crate) struct ConsoleStarted {
    pub poom: bool,
    pub rock: bool,
    pub console: Result<Option<(pms_spawn::Child, Arc<Screen>)>, String>,
}

/// Starts the console as `ask` says (`Screens::start_game`): a helper (pms-spawn), in a job of its own that ends with whatever
/// started it, with room for one more process, the game, and no console. Its screen's made here and handed to it.
pub(crate) fn start_console(ask: &ConsoleAsk) -> ConsoleStarted {
    use crate::cartridges::Cartridge;
    use crate::sandbox::Helper;
    let failed = |e: String| ConsoleStarted { poom: false, rock: false, console: Err(e) };
    let exe = match std::env::current_exe() {
        Ok(me) => me.with_file_name(crate::parts::PIMPBOX),
        Err(e) => return failed(e.to_string()),
    };
    let saves = crate::wads::saves();
    if !exe.is_file() {
        crate::parts::found_missing(crate::parts::PIMPBOX);
        return failed(format!("{} is missing", crate::parts::PIMPBOX));
    }
    // Without its game the console still comes on, and says it can't play: but that's said here too.
    if !crate::parts::here(ask.cartridge.part()) {
        crate::parts::found_missing(ask.cartridge.part());
    }
    if let Err(e) = std::fs::create_dir_all(&saves) {
        return failed(format!("its saves' folder: {e}"));
    }
    // With room for its own pictures, at their own size, for a capture of what it puts out (the Media Pimper's, on its channel).
    let screen = match Screen::create_with_own(CONSOLE) {
        Ok(s) => Arc::new(s),
        Err(e) => return failed(e),
    };
    let (mapping, event) = screen.handles();
    let (mapping, event) = match (pms_spawn::Shared::new(mapping), pms_spawn::Shared::new(event)) {
        (Ok(m), Ok(e)) => (m, e),
        (Err(e), _) | (_, Err(e)) => return failed(e),
    };
    let command = pms_spawn::Command::new(&exe)
        .arg(ask.cartridge.said())
        .arg(format!("handles:{}:{}", mapping.number(), event.number()))
        .arg(ask.parent.to_string())
        .arg(&ask.video)
        .arg(if ask.on { "on" } else { "off" })
        .arg(crate::wads::shaders())
        .args(["--language", crate::lang::language().code])
        .args(["--efficient", &ask.efficient])
        // Whether ATTRACT's going round its games: for it to say over its picture when that stops.
        .args(["--attract", if ask.attract { "on" } else { "off" }])
        .current_dir(&saves)
        .inherit(&mapping)
        .inherit(&event)
        .stderr(pms_spawn::Stdio::Piped)
        .processes(2)
        .children(true)
        // An instrumented build (PGO training) has to end as a program does, with the daemon, to write what it recorded.
        .ends_with_parent(!cfg!(pms_pgo));
    // Each game in its sandbox: the console's told which, and starts it in it. One whose sandbox can't be made isn't given to
    // the console at all: there's no game, rather than one that isn't in the sandbox the settings asked for.
    let sandboxed = |helper: Helper, folders: &[(&Path, bool)]| -> Result<Vec<std::ffi::OsString>, String> {
        let c = crate::sandbox::container(helper, folders, false).inspect_err(|e| crate::sandbox::said(helper, e))?;
        let hex = |bytes: &[u8]| bytes.iter().map(|b| format!("{b:02x}")).collect::<String>();
        let caps = c.capabilities.iter().map(|s| hex(s)).collect::<Vec<_>>().join(",");
        Ok([format!("--{}-sandbox", helper.key()), hex(&c.sid), caps, u8::from(c.lpac).to_string()].into_iter().map(Into::into).chain([c.folder.into_os_string()]).collect())
    };
    let wads = crate::wads::dir();
    let mut given: Vec<std::ffi::OsString> = Vec::new();
    let poom = match ask.sandboxes.0.then(|| sandboxed(Helper::Poom, &[(&wads, false), (&saves, true)])) {
        Some(Err(e)) => {
            crate::log(format!("console: POOM's sandbox couldn't be made, so there's no POOM: {e}"));
            false
        }
        Some(Ok(args)) => {
            given.extend(args);
            true
        }
        None => true,
    };
    if poom {
        given.extend(["--wads".into(), wads.into_os_string()]);
    }
    // ROCK, if its data's here: its home, which it reads, and its saves, which it writes, made first so that they can be
    // let in.
    let (home, rock_saves) = (crate::rock::home(), crate::rock::saves());
    let rock = crate::rock::installed()
        && std::fs::create_dir_all(&rock_saves).is_ok()
        && match ask.sandboxes.1.then(|| sandboxed(Helper::Rock, &[(&home, false), (&rock_saves, true)])) {
            Some(Err(e)) => {
                crate::log(format!("console: ROCK's sandbox couldn't be made, so there's no ROCK: {e}"));
                false
            }
            Some(Ok(args)) => {
                given.extend(args);
                true
            }
            None => true,
        };
    if rock {
        given.extend(["--rock".into(), home.into_os_string()]);
    }
    let playable = match ask.cartridge {
        Cartridge::Poom(_) => poom,
        Cartridge::Rock => rock,
    };
    if !playable {
        return ConsoleStarted { poom, rock, console: Ok(None) };
    }
    let spawned = command.args(given).spawn();
    for (helper, sandboxed) in [(Helper::Poom, poom && ask.sandboxes.0), (Helper::Rock, rock && ask.sandboxes.1)] {
        if spawned.is_ok() && sandboxed {
            crate::sandbox::said(helper, "");
        }
    }
    ConsoleStarted { poom, rock, console: spawned.map(|child| Some((child, screen))) }
}

impl Screens {
    /// Whether there's a TV on the taskbar.
    pub fn any(&self) -> bool {
        !self.sets.is_empty()
    }

    /// Whether somebody's pressed a key at the console's game since it started: they'd lose it if the TVs went. The console's on by itself with
    /// any TV, playing demos to nobody, and that's not somebody playing.
    pub fn played(&self) -> bool {
        self.game.is_some() && self.shared.played.load(Ordering::Relaxed)
    }

    fn stop_game(&mut self) {
        if let Ok(mut console) = self.shared.console.lock() {
            *console = None;
        }
        if let Ok(mut demo) = self.shared.game_demo.lock() {
            demo.clear();
        }
        self.shared.nothing_shown();
        self.shared.rock_started(None);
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
        self.stop_game();
        self.shared.save();
        crate::achievements::save();
    }

    /// Tells the console that's there, on its screen, the game it's to have (`game\t<IWAD path|rock>`: another one goes in, the
    /// same one stays) and how ATTRACT is (`attract\t<on|off|played|picked>`: it says so over its picture when that changes).
    fn tell(&mut self, console: &Screen, game: &crate::cartridges::Cartridge) {
        let attract = self.shared.attract();
        console.set_info(&format!("game\t{}\nattract\t{}\n{}", game.said().to_string_lossy(), attract.going().said(), crate::achievements::console_lines()));
        self.attract_told = attract.changes;
        drop(attract);
        console.press(Button::ConsoleGame);
    }

    /// Switches the console that's there on or off: a word to it, on its screen. Off, its game ends and it's dark.
    fn power(&mut self, on: bool) {
        if self.game_off != on {
            return;
        }
        if let Some(console) = self.shared.console() {
            console.press(if on { Button::ConsoleOn } else { Button::ConsoleOff });
            self.game_off = !on;
            // Off, there's no game to have been played; and the one that starts when it's on again hasn't been. Nor is anything
            // of its own on the screen, either way: it's dark, or booting.
            self.shared.played.store(false, Ordering::Relaxed);
            self.shared.nothing_shown();
            crate::log(format!("console: switched {}", if on { "on" } else { "off" }));
        }
    }

    /// Starts the console, with `cartridge` in it, putting out a picture in the `video` mode: switched on, or off (for its
    /// display). It's told where every game it may be given is, POOM's WADs and ROCK's home, and each game's sandbox, so that
    /// another can be put in while it's on.
    ///
    /// Started by `start_console`: here, or, in the studio, by the daemon, which can make the games' sandboxes, and hands it over.
    fn start_game(&mut self, cartridge: &crate::cartridges::Cartridge, video: &str, on: bool) {
        let sandboxes = (self.poom_sandboxed, self.rock_sandboxed);
        if !try_again(self.unplayable.as_ref(), cartridge, sandboxes, Instant::now()) {
            return;
        }
        let ask = ConsoleAsk {
            cartridge: cartridge.clone(),
            video: video.to_string(),
            on,
            efficient: self.poom_efficient.clone(),
            attract: self.shared.attract().is_on(),
            sandboxes,
            parent: std::process::id(),
        };
        let started = if crate::studio::inside() { crate::studio::start_console(&ask) } else { start_console(&ask) };
        let (poom, rock) = (started.poom, started.rock);
        // Known whether or not it starts: ATTRACT passes by what can't be played, on to what can.
        self.refused = (!poom, crate::rock::installed() && !rock);
        let spawned = match started.console {
            Ok(None) => {
                self.unplayable = Some((Instant::now(), cartridge.clone(), sandboxes));
                return crate::log(format!("console: no game, as {} can't be played: it's tried again in {} s", cartridge.name(), UNPLAYABLE_AGAIN.as_secs()));
            }
            Ok(Some((child, screen))) => {
                if let Ok(mut console) = self.shared.console.lock() {
                    *console = Some(screen);
                }
                Ok(child)
            }
            Err(e) => Err(e),
        };
        self.unplayable = None;
        self.game_sandboxed = sandboxes;
        self.game_can = (poom, rock);
        self.game_efficient = self.poom_efficient.clone();
        // It's been told how ATTRACT is, on its command line.
        self.attract_told = self.shared.attract().changes;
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
                        // Somebody's played the game that's in since it started: what it shows from then on (ROCK's races
                        // somebody drives) isn't what it shows by itself, and never says it's over.
                        let mut played = false;
                        for line in std::io::BufRead::lines(std::io::BufReader::new(err)).map_while(Result::ok) {
                            // What happens in a game somebody's playing, for the PIMPBOX's achievements (achievements.rs): not for the
                            // record, there's so much of it.
                            if let Some((game, event)) = line.strip_prefix("pms-pimpbox: ").and_then(|said| said.split_once(" event ")).filter(|(game, _)| matches!(*game, "POOM" | "ROCK")) {
                                crate::achievements::heard(game, event, shared.played.load(Ordering::Relaxed));
                                continue;
                            }
                            // What the console says for the record goes on it now: a game falling over in it doesn't end it.
                            if let Some(said) = line.strip_prefix("pms-pimpbox: ") {
                                crate::log(format!("console: {said}"));
                                // A game that's just been started, by the console itself or by its being switched on, is
                                // one nobody's played yet: it's the one before it that was.
                                if games_word(said, "started") {
                                    shared.played.store(false, Ordering::Relaxed);
                                    shared.nothing_shown();
                                    played = false;
                                    // Whether that's ROCK in software, because the card's OpenGL fell over: for the PIMPBOX card,
                                    // and a notice. The console's chosen and written down how it's to draw by now.
                                    shared.rock_started(said.strip_suffix(" started"));
                                }
                                // Which speed demo it's showing, if any, for the PIMPBOX card: its own demo, or nothing, is none.
                                if let Some(file) = said.strip_prefix("POOM shows ")
                                    && let Ok(mut demo) = shared.game_demo.lock()
                                {
                                    *demo = crate::demos::showing(std::path::Path::new(file));
                                }
                                // And one somebody's pressed a key at, in the console's window, has been: however long
                                // ago the window was opened, and whichever game was in it then. That ends ATTRACT, too.
                                if games_word(said, "played") {
                                    shared.played.store(true, Ordering::Relaxed);
                                    shared.attract().played();
                                    shared.nothing_shown();
                                    played = true;
                                }
                                // A race or a demo begun, or ended (ATTRACT's rounds are so many of them, and Smart-o-Matic
                                // waits for the end of one); and a game that won't play, which ATTRACT passes by.
                                match console_word(said) {
                                    Some((_, Word::Showing)) => shared.show_on.store(!played, Ordering::Relaxed),
                                    Some((_, Word::Between)) => shared.nothing_shown(),
                                    Some((game, Word::Shown)) => {
                                        shared.nothing_shown();
                                        shared.shows_ended.fetch_add(1, Ordering::Relaxed);
                                        shared.attract().shown(game);
                                        // One the game showed itself, for the achievements: not one the console's clock gave it.
                                        if !said.contains("said nothing of one") {
                                            crate::achievements::round_shown();
                                        }
                                    }
                                    Some((game, Word::Fell)) => {
                                        shared.nothing_shown();
                                        shared.attract().fell_over(game);
                                    }
                                    None => {}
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
                crate::log(format!("console: playing {}", cartridge.name()));
                self.shared.game_pid.store(child.id(), Ordering::Relaxed);
                self.shared.played.store(false, Ordering::Relaxed);
                self.game = Some(child);
                self.game_off = !on;
                self.game_video = video.to_string();
                self.playing = Some(cartridge.clone());
            }
            // One that won't start is tried again in a while, not at every turn with a line in the log each time.
            Err(e) => {
                self.unplayable = Some((Instant::now(), cartridge.clone(), sandboxes));
                crate::log(format!("console: {e}: it's tried again in {} s", UNPLAYABLE_AGAIN.as_secs()));
            }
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

    /// The sets whose Media Pimper's been pinned since this was last asked.
    pub fn take_pinned(&self) -> Vec<String> {
        self.shared.pinned.lock().map(|mut p| std::mem::take(&mut *p)).unwrap_or_default()
    }

    /// Whether the console has just been spared, since this was last asked.
    pub fn take_spared(&mut self) -> bool {
        std::mem::take(&mut self.spared_news)
    }

    /// Whether ROCK's started in software because the graphics card's OpenGL fell over, since this was last asked, and wasn't said
    /// before in this run: for a notice. Each fall is said, and one from before the daemon started, once.
    pub fn take_rock_software(&self) -> Option<crate::rock::Fallback> {
        self.shared.rock_news.lock().ok()?.take()
    }

    /// Whether ATTRACT's been stopped by somebody since this was last asked: why (they played, or picked a game), and the game
    /// that's in the console now, by its title.
    pub fn take_attract_news(&mut self) -> Option<(crate::cartridges::Going, String)> {
        self.attract_news.take()
    }

    /// What ATTRACT has the console play: while it's on, the game it's showing, with what it's heard since it last looked seen
    /// to; otherwise the one that's `chosen`. The choice written again since it last looked (in the settings: a remote's says so
    /// itself) is a game picked, which stops it; not what's chosen changing by itself, as WADs come and go. Stopped, the game it
    /// leaves in the console is chosen, so that it stays.
    fn attract_game(&mut self, pimpbox: &crate::config::Pimpbox, (mut chosen, choice): crate::cartridges::Choice) -> Option<crate::cartridges::Cartridge> {
        use crate::cartridges::Cartridge;
        let shared = self.shared.clone();
        let mut attract = shared.attract();
        // One that couldn't be read just then is as it was.
        if let Some(choice) = choice {
            if attract.is_on() && self.choice_seen.as_ref().is_some_and(|seen| *seen != choice) {
                attract.picked();
            }
            self.choice_seen = Some(choice);
        }
        if let Some(left) = attract.take_left().filter(|left| chosen.as_ref() != Some(left)) {
            match crate::cartridges::choose(&left) {
                Ok(()) => {
                    crate::log(format!("console: ATTRACT's stopped, and {} stays in", left.name()));
                    chosen = Some(left);
                    // Its own choice is nobody's pick: what it wrote is only looked at, next time.
                    self.choice_seen = None;
                }
                Err(e) => crate::log(format!("console: couldn't choose {}: {e}", left.name())),
            }
        }
        // The games there are for it to go round: POOM, with the WAD it plays, and ROCK once it's here; not one whose sandbox
        // couldn't be made, nor one whose program isn't here.
        let here: Vec<Cartridge> = if attract.is_on() {
            let poom = match &chosen {
                Some(Cartridge::Poom(wad)) => Some(wad.clone()),
                _ => crate::wads::chosen(),
            };
            let rock = crate::rock::installed().then_some(Cartridge::Rock);
            poom.map(Cartridge::Poom).into_iter().chain(rock).filter(|c| crate::parts::here(c.part()) && !matches!(c, Cartridge::Poom(_) if self.refused.0) && !matches!(c, Cartridge::Rock if self.refused.1)).collect()
        } else {
            Vec::new()
        };
        let was = attract.showing().cloned();
        let game = attract.game(&here, &pimpbox.attract_games, &pimpbox.attract_round, chosen.as_ref());
        if attract.is_on() && was.is_some() && game != was
            && let Some(to) = &game
        {
            crate::log(format!("console: ATTRACT goes on to {}", to.name()));
        }
        if let Some(why) = attract.take_news() {
            crate::log(format!("console: ATTRACT's stopped: somebody {}", if why == crate::cartridges::Going::Played { "played" } else { "picked a game" }));
            self.attract_news = Some((why, game.as_ref().map(Cartridge::title).unwrap_or_default()));
        }
        game
    }

    /// Keeps the sets and the console as they should be. Every second or so. `path` is where `config` came from. `dark` is only for
    /// the Twatch sets: the console carries on as it was, whatever the display's doing. Short of memory, it isn't so lucky.
    /// `pressure.hidden`: a window covers the taskbar, so nothing on it can be seen. Sets stop drawing, and Twatch TVs do as they do
    /// with the display off.
    pub fn update(&mut self, config: &crate::config::Config, path: &Path, active: bool, battery: bool, pressure: crate::pressure::Pressure) {
        let pimpbox = config.pimpbox();
        let video = pimpbox.video.as_str();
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
            let kept = if crate::studio::inside() { crate::studio::kept_state() } else { std::fs::read_to_string(state_file()).unwrap_or_default() };
            let (sets, game_on) = parse_state(&kept);
            if let Ok(mut state) = self.shared.state.lock() {
                *state = sets;
            }
            self.shared.game_on.store(game_on, Ordering::Relaxed);
            // ATTRACT, as the settings have it at the start: from then on, only its key turns it on.
            *self.shared.attract() = crate::cartridges::Attract::new(pimpbox.attract);
        }
        self.shared.battery.store(battery, Ordering::Relaxed);
        crate::iss::follow(config, names.len(), battery);
        // Fewer frames while the PC's busy, and while what somebody's at wants all of it.
        let busy = self.load.busy(Instant::now()) | (pressure.way == crate::others::Way::Small);
        let was = self.shared.busy.swap(busy, Ordering::Relaxed);
        if self.shared.busy.load(Ordering::Relaxed) != was {
            crate::log(format!("TV: {} fps, as the PC is {}", if was { FPS } else { BUSY_FPS }, if was { "quiet again" } else { "busy" }));
        }
        self.shared.resting.store(!active, Ordering::Relaxed);
        self.shared.autostart.store(pimpbox.autostart, Ordering::Relaxed);
        *self.shared.smart.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Smart::of(&config.smart_o_matic());
        // A game's sandbox, switched on or off: the console starts again, so that the game's started the new way.
        self.poom_sandboxed = config.sandboxed(crate::sandbox::Helper::Poom);
        self.rock_sandboxed = config.sandboxed(crate::sandbox::Helper::Rock);
        // Speed demos: kept up to date while they're wanted (now and then, on a thread of its own), which is while POOM's in it.
        // The console finds what plays itself, each time it starts its game.
        let poom_on = self.game.is_some() && !self.game_off && matches!(self.playing, Some(crate::cartridges::Cartridge::Poom(_)));
        crate::demos::keep_up(config, poom_on);
        // Only for a game the console that's there was given: one it wasn't is given it when it's wanted, below.
        let sandboxes = (self.poom_sandboxed, self.rock_sandboxed);
        let switched = [("POOM", self.game_sandboxed.0 != sandboxes.0 && self.game_can.0, sandboxes.0), ("ROCK", self.game_sandboxed.1 != sandboxes.1 && self.game_can.1, sandboxes.1)];
        if self.game.is_some()
            && let Some((name, _, on)) = switched.iter().find(|(_, switched, _)| *switched)
        {
            crate::log(format!("console: {name}'s sandbox is switched {}: starting it again", if *on { "on" } else { "off" }));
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
            self.shared.video.store(crate::config::CONSOLE_VIDEO.iter().position(|v| *v == pimpbox.video).unwrap_or(0) as u32, Ordering::Relaxed);
        }
        self.shared.intro.store(config.tv_intro, Ordering::Relaxed);
        self.shared.intro_from.store(config.tv_intro_from, Ordering::Relaxed);
        self.shared.intro_to.store(config.tv_intro_to, Ordering::Relaxed);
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
        // What goes in is what's chosen, unless ATTRACT has another in it.
        let wad = if self.falls.len() < 3 && !names.is_empty() { self.attract_game(&pimpbox, crate::cartridges::chosen_lately()) } else { None };
        self.shared.has_game.store(wad.is_some(), Ordering::Relaxed);
        // And what the PIMPBOX card's drop-downs list: the programs that have games here, and the games of the one that's in.
        let lists = wad.as_ref().map(|w| crate::cartridges::lists(&crate::cartridges::list_lately(), Some(w)));
        for (known, now) in [(&self.shared.game_title, wad.as_ref().map(|w| w.title())), (&self.shared.game_program, wad.as_ref().map(|w| w.program().to_string())), (&self.shared.game_lists, lists)] {
            let now = now.unwrap_or_default();
            if let Ok(mut known) = known.lock()
                && *known != now
            {
                *known = now;
            }
        }
        // One the console that's there wasn't given (ROCK, whose data came after it): it starts again, and is given it.
        let given = |c: &crate::cartridges::Cartridge| match c {
            crate::cartridges::Cartridge::Poom(_) => self.game_can.0,
            crate::cartridges::Cartridge::Rock => self.game_can.1,
        };
        if self.game.is_some()
            && let Some(w) = wad.as_ref().filter(|w| !given(w))
        {
            crate::log(format!("console: {} wasn't there when it started: starting it again", w.name()));
            self.stop_game();
        }
        let wanted = self.shared.game_on.load(Ordering::Relaxed) && evicted.is_none();
        match wad {
            // Another game chosen: out with the old cartridge. The console's told, and stays as it is, on or off: on, it
            // comes back on with the new one by itself.
            Some(wad) if self.game.is_some() && self.playing.as_ref() != Some(&wad) => {
                if let Some(console) = self.shared.console() {
                    self.tell(&console, &wad);
                    crate::log(format!("console: now playing {}", wad.name()));
                    self.shared.played.store(false, Ordering::Relaxed);
                    // The speed demo the last one was showing isn't this one's: ROCK shows none, and POOM says when it does. Nor is
                    // the race or demo that was on: the new one boots first.
                    if let Ok(mut demo) = self.shared.game_demo.lock() {
                        demo.clear();
                    }
                    self.shared.nothing_shown();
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
            // Not in the studio, sandboxed: what it names is its container's own. It was handed the console's screen.
            if console.is_none() && !crate::studio::inside() {
                *console = Screen::open(CONSOLE).ok().map(Arc::new);
            }
            if let Some(console) = console.as_ref()
                && self.shared.pop.swap(false, Ordering::Relaxed)
            {
                console.click();
            }
        }
        // The PIMPBOX's achievements: ATTRACT's time, while it goes round with the console seen (on a TV, or in its window), and the
        // console told of what's been unlocked, to say over its picture.
        let console_seen = !self.game_off && self.shared.console().is_some_and(|c| c.watched_within(2000));
        crate::achievements::watching(console_seen && self.shared.attract().is_on());
        // ATTRACT switched on or off since the console was told: it's told now, with the game it has, which stays.
        if (self.shared.attract().changes != self.attract_told || crate::achievements::console_news())
            && let (Some(console), Some(game)) = (self.shared.console(), self.playing.clone())
        {
            self.tell(&console, &game);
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
    fn attract_hears_the_consoles_rounds_and_a_game_thats_down() {
        // A race or a demo over, as the game says it, or as the console's clock does.
        assert_eq!(console_word("ROCK showed race 2"), Some(("ROCK", Word::Shown)));
        assert_eq!(console_word("POOM showed demo 1"), Some(("POOM", Word::Shown)));
        assert_eq!(console_word("POOM showed demo 4 (it said nothing of one in 360 s awake)"), Some(("POOM", Word::Shown)));
        // One begun: a race, a speed demo by its file, the game's own demo; and none on.
        assert_eq!(console_word("ROCK shows a race"), Some(("ROCK", Word::Showing)));
        assert_eq!(console_word(r"POOM shows C:\x\demos\123.lmp"), Some(("POOM", Word::Showing)));
        assert_eq!(console_word("POOM shows its own demo"), Some(("POOM", Word::Showing)));
        assert_eq!(console_word("POOM shows nothing"), Some(("POOM", Word::Between)));
        assert_eq!(console_word("POOM is down: it's tried again after the notice"), Some(("POOM", Word::Fell)));
        assert_eq!(console_word("ROCK is down: it couldn't be started"), Some(("ROCK", Word::Fell)));
        // ROCK falling over on the card starts again in software at once: a fall alone is nothing to ATTRACT.
        for nothing in ["ROCK fell over (exit code 0x1)", "ROCK played", "ROCK is racing", "DOOM showed demo 1", "showed race 1", "ROCK draws with the graphics card's OpenGL, at 640x400"] {
            assert_eq!(console_word(nothing), None, "{nothing}");
        }
    }

    /// The PIMPBOX card's warning, while ROCK's in software because the card's OpenGL fell over: one line of the TV's info, since when,
    /// and until when for a week's; and news of it once for each fall, none for POOM, and nothing once there's no console.
    #[test]
    fn rock_in_software_is_one_line_of_the_cards_and_news_once() {
        let at = |unix: u64| std::time::UNIX_EPOCH + std::time::Duration::from_secs(unix);
        // A fall three days ago, its week ending in four: as one really is while it's said, and neither ever today (a time today is
        // said without its date, which the other's could have in it).
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
        let since = now - 3 * 24 * 3600;
        let until = since + 7 * 24 * 3600;
        let once = crate::rock::Fallback { since: at(since), until: at(until), once: true, sandboxed: true, why: "an access violation".into() };
        let week = crate::rock::Fallback { once: false, ..once.clone() };
        for (f, says_until) in [(&once, false), (&week, true)] {
            let line = rock_software_line(f);
            let said = line.strip_prefix("rock_software\t").and_then(|l| l.strip_suffix('\n')).expect("one line of the info");
            assert!(!said.contains(['\t', '\n', '{']) && said.contains(&crate::local_time(since)) && !said.contains("access violation"), "{said}");
            assert_eq!(said.contains(&crate::local_time(until)), says_until, "{said}");
        }
        // News: once for each fall, whatever starts in between; and what the card says goes with ROCK, and with the console.
        let shared = Shared::default();
        let news = || shared.rock_news.lock().unwrap().take();
        let kept = || shared.rock_software.lock().unwrap().clone();
        shared.rock_is(Some(once.clone()));
        assert_eq!((news(), kept()), (Some(once.clone()), Some(once.clone())));
        shared.rock_is(Some(once.clone()));
        assert_eq!((news(), kept()), (None, Some(once.clone())), "the same fall, said once");
        shared.rock_started(Some("POOM"));
        assert_eq!((news(), kept()), (None, None), "POOM's in");
        shared.rock_is(Some(once.clone()));
        assert_eq!(news(), None, "ROCK back in software from the same fall");
        let second = crate::rock::Fallback { since: at(since + 3600), until: at(until + 3600), ..week.clone() };
        shared.rock_is(Some(second.clone()));
        assert_eq!((news(), kept()), (Some(second.clone()), Some(second)), "a second fall, for a week");
        shared.rock_started(None);
        assert_eq!((news(), kept()), (None, None), "no console");
    }

    #[test]
    fn a_game_that_has_been_played_stays_until_it_is_restarted() {
        // What the console says of either of its games: played, or only just started.
        for (said, played) in [("POOM played", true), ("ROCK played", true), ("POOM started", false), ("ROCK showed race 2", false), ("POOM shows nothing", false), ("ROCK shows a race", false), ("DOOM played", false), ("played", false)] {
            assert_eq!(games_word(said, "played"), played, "{said}");
        }
        assert!(games_word("ROCK started", "started"));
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

    fn doom2() -> crate::cartridges::Cartridge {
        crate::cartridges::Cartridge::Poom(PathBuf::from(r"C:\w\doom2.wad"))
    }

    fn freedoom() -> crate::cartridges::Cartridge {
        crate::cartridges::Cartridge::Poom(PathBuf::from(r"C:\w\freedoom1.wad"))
    }

    /// A game the console couldn't be started with, for want of its sandbox, is tried again a minute on, not every turn; another
    /// game, or the sandboxes switched, at once.
    #[test]
    fn a_game_that_cant_be_played_is_tried_again_only_in_a_while() {
        use crate::cartridges::Cartridge;
        let now = Instant::now();
        let refused = (now, Cartridge::Rock, (true, true));
        assert!(try_again(None, &Cartridge::Rock, (true, true), now), "never refused");
        assert!(!try_again(Some(&refused), &Cartridge::Rock, (true, true), now + Duration::from_secs(1)), "not every turn");
        assert!(try_again(Some(&refused), &Cartridge::Rock, (true, true), now + UNPLAYABLE_AGAIN), "a minute on");
        assert!(try_again(Some(&refused), &doom2(), (true, true), now), "another game");
        assert!(try_again(Some(&refused), &Cartridge::Rock, (true, false), now), "ROCK's sandbox switched off");
    }

    /// The remote's next and previous game keys stop ATTRACT only when they've put another game in: with only one game, or a
    /// choice that couldn't be written, nothing's been picked.
    #[test]
    fn the_remotes_game_keys_stop_attract_only_for_a_game_put_in() {
        use crate::cartridges::{Attract, Cartridge, Going};
        let shared = Shared::default();
        *shared.attract() = Attract::new(true);
        let chose = std::cell::RefCell::new(Vec::new());
        let choose = |c: &Cartridge| {
            chose.borrow_mut().push(c.clone());
            Ok(())
        };
        pick_another(&shared, &[doom2()], false, || Some(doom2()), choose);
        assert!(shared.attract().is_on() && chose.borrow().is_empty(), "nothing else to go to");
        pick_another(&shared, &[doom2(), Cartridge::Rock], false, || None, choose);
        assert!(shared.attract().is_on() && chose.borrow().is_empty(), "nothing in, to go on from");
        pick_another(&shared, &[doom2(), Cartridge::Rock], true, || Some(doom2()), |_| Err("the disk's full".into()));
        assert!(shared.attract().is_on(), "not chosen");
        pick_another(&shared, &[doom2(), Cartridge::Rock], true, || Some(doom2()), choose);
        assert_eq!((shared.attract().going(), chose.borrow().clone()), (Going::Picked, vec![Cartridge::Rock]));
    }

    /// The PIMPBOX card's PROGRAM drop-down picks a program, and its GAME drop-down a game of the program it says; either is a pick,
    /// which stops ATTRACT. Picking what's in already changes nothing, unless ATTRACT put it there.
    #[test]
    fn the_cards_drop_downs_pick_a_program_or_one_of_its_games() {
        use crate::cartridges::{Attract, Cartridge, Going};
        use pms_screen::Pick;
        let all = [doom2(), freedoom(), Cartridge::Rock];
        let chose = std::cell::RefCell::new(Vec::new());
        let choose = |c: &Cartridge| {
            chose.borrow_mut().push(c.clone());
            Ok(())
        };
        let taken = || std::mem::take(&mut *chose.borrow_mut());
        let shared = Shared::default();
        // ATTRACT off: POOM's in, playing Doom II.
        for (pick, then) in [
            (Pick::Program(0), vec![]),
            (Pick::Game { program: 0, game: 0 }, vec![]),
            (Pick::Program(1), vec![Cartridge::Rock]),
            (Pick::Game { program: 0, game: 1 }, vec![freedoom()]),
            (Pick::Game { program: 1, game: 0 }, vec![Cartridge::Rock]),
            (Pick::Program(2), vec![]),
            (Pick::Game { program: 0, game: 2 }, vec![]),
        ] {
            pick_from_card(&shared, pick, &all, || Some(doom2()), || Some(doom2()), choose);
            assert_eq!(taken(), then, "{pick:?}");
        }
        assert_eq!(shared.attract().going(), Going::Off);
        // ATTRACT on, showing ROCK (where it started, from the one that was chosen): POOM is the WAD it plays, and stops it.
        *shared.attract() = Attract::new(true);
        shared.attract().game(&[doom2(), Cartridge::Rock], &["rock".into(), "poom".into()], &Default::default(), Some(&Cartridge::Rock));
        assert_eq!(shared.attract().showing(), Some(&Cartridge::Rock));
        pick_from_card(&shared, Pick::Program(0), &all, || Some(doom2()), || Some(freedoom()), choose);
        assert_eq!((taken(), shared.attract().going()), (vec![freedoom()], Going::Picked));
        // ROCK picked while ATTRACT has it in: it's picked, and stays.
        *shared.attract() = Attract::new(true);
        shared.attract().game(&[doom2(), Cartridge::Rock], &["rock".into(), "poom".into()], &Default::default(), Some(&Cartridge::Rock));
        pick_from_card(&shared, Pick::Program(1), &all, || Some(doom2()), || Some(doom2()), choose);
        assert_eq!((taken(), shared.attract().going()), (vec![Cartridge::Rock], Going::Picked));
        // A choice that couldn't be written is no pick.
        *shared.attract() = Attract::new(true);
        pick_from_card(&shared, Pick::Program(1), &all, || Some(doom2()), || Some(doom2()), |_| Err("the disk's full".into()));
        assert!(shared.attract().is_on());
    }

    /// ATTRACT stops for a game chosen (the choice written again, in the settings), and not for what's chosen changing by itself:
    /// a WAD that's come or gone, which changes the one POOM would play, or ROCK's data, when there's no WAD. Nor for a choice
    /// that couldn't be read just then.
    #[test]
    fn attract_stops_for_a_game_chosen_and_not_for_one_that_changes_by_itself() {
        use crate::cartridges::{Attract, Cartridge, Going};
        let mut screens = Screens::default();
        *screens.shared.attract() = Attract::new(true);
        let pimpbox = crate::config::Pimpbox::default();
        let nothing = Some(String::new());
        screens.attract_game(&pimpbox, (Some(doom2()), nothing.clone()));
        screens.attract_game(&pimpbox, (Some(freedoom()), nothing.clone()));
        screens.attract_game(&pimpbox, (Some(Cartridge::Rock), nothing.clone()));
        screens.attract_game(&pimpbox, (Some(Cartridge::Rock), None));
        assert!(screens.shared.attract().is_on() && screens.take_attract_news().is_none(), "nobody chose");
        screens.attract_game(&pimpbox, (Some(freedoom()), Some("freedoom1.wad".into())));
        assert_eq!(screens.shared.attract().going(), Going::Picked);
        assert!(matches!(screens.take_attract_news(), Some((Going::Picked, title)) if title == freedoom().title()));
        // Off, a choice is only seen: switched on again, it's nothing new.
        screens.attract_game(&pimpbox, (Some(doom2()), Some("doom2.wad".into())));
        screens.shared.attract().press(None);
        screens.attract_game(&pimpbox, (Some(doom2()), Some("doom2.wad".into())));
        assert!(screens.shared.attract().is_on());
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
    fn with_nobody_there_what_moves_all_the_time_holds_still() {
        for which in [3, 4, 5, MIDNIGHT_CHANNEL] {
            let (mut tv, mut px) = (on(which, false), vec![0; W * H * 4]);
            let drew = |tv: &mut Tv, frames: usize, px: &mut Vec<u8>| (0..frames).filter(|_| tv.frame(DT, W, H, px, None)).count();
            assert!(drew(&mut tv, 60, &mut px) > 10, "channel {which} moves");
            tv.set_here(false);
            assert!(drew(&mut tv, 300, &mut px) <= 1, "channel {which} holds");
            assert_eq!(tv.due(), None, "and rests");
            // Somebody back, it goes on.
            tv.set_here(true);
            assert!(drew(&mut tv, 60, &mut px) > 10, "channel {which} goes on");
        }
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
        left_alone_from(tv, 1_764_000_000_000, ms, resting)
    }

    /// The same, from the wall clock's `start`.
    fn left_alone_from(tv: &mut Tv, start: u64, ms: u64, resting: bool) -> (usize, Vec<(u64, Vec<u8>)>) {
        let (mut px, mut sent, mut wakes) = (vec![0; W * H * 4], Vec::new(), 0);
        let (mut now, mut last) = (start, start);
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
    fn a_set_made_as_the_daemon_starts_joins_ptvs_show_where_the_clock_has_it() {
        // Starting the daemon counts as tuning in (`Tv::new` tunes, and tuning starts Number One over as tuned in): a set made five
        // seconds into the clock's ident joins it where it's got to, as a set back on the channel does, not from its start.
        use crate::iss::{CLOCK, NumberOne, Prog, TEST_NOW, When};
        let slot = CLOCK.iter().find(|(_, p)| *p == Prog::Ident).map(|(at, _)| *at).unwrap();
        TEST_NOW.with(|t| t.set(Some(When { day: 20_000, hour: 9, second: slot + 5, often: 0, seen: true, back: (0, 0), now_ms: 1_795_000_005_000 })));
        let mut started = Tv::new(3, Kept { channel: ISS, shuffle: false, on: true }, false);
        let (mut back, mut cold) = (NumberOne::default(), NumberOne::default());
        back.restart();
        let (mut a, mut b, mut c) = (vec![0; W * H * 4], vec![0; W * H * 4], vec![0; W * H * 4]);
        started.iss.frame(20, &mut Canvas { w: W, h: H, px: &mut a }, false, true);
        back.frame(20, &mut Canvas { w: W, h: H, px: &mut b }, false, true);
        cold.frame(20, &mut Canvas { w: W, h: H, px: &mut c }, false, true);
        TEST_NOW.with(|t| t.set(None));
        assert!(started.iss.bumping() && a == b, "joined, as a set tuned in is");
        assert!(cold.bumping() && a != c, "a set that was never tuned in has it from its start");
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
    fn p_and_d_moves_every_frame_where_its_pictures_go_straight_and_twenty_a_second_where_they_dont() {
        // Left alone from a moment in its charts, with the ticker up: there, its picture moves every frame.
        let start = crate::money::in_the_charts(1_764_000_000_000, 13_500);
        let mut straight = on(MONEY, false);
        straight.set_straight(true);
        let (woke, sent) = left_alone_from(&mut straight, start, 1_000, true);
        assert!(sent.len() >= 55 && woke <= sent.len() + 3, "{} pictures, {woke} wakes", sent.len());
        let mut through = on(MONEY, false);
        let (woke, sent) = left_alone_from(&mut through, start, 1_000, true);
        assert!((18..=22).contains(&sent.len()) && woke <= 2 * sent.len() + 2, "{} pictures, {woke} wakes", sent.len());
        // With nobody at the PC, it holds.
        through.set_here(false);
        let (_, sent) = left_alone_from(&mut through, start, 1_000, true);
        assert!(sent.is_empty(), "{} pictures", sent.len());
    }

    /// A set with the internet out since `since`, its clock and its frames going on `ms`; whether the cable guy's on it.
    fn out_for(tv: &mut Tv, since: Option<i64>, ms: i64, px: &mut [u8], game: Option<&Screen>) -> bool {
        tv.set_outage(since.map(|since| crate::outage::Out { since, why: Some(crate::outage::Why::Theirs) }));
        for _ in 0..ms / DT {
            tv.set_clock(tv.now + DT as u64);
            tv.frame(DT, W, H, px, game);
        }
        tv.guy.is_some()
    }

    #[test]
    fn the_cable_guy_comes_when_the_internets_out_and_goes_when_its_back() {
        let mut px = vec![0; W * H * 4];
        let mut tv = Tv::new(7, Kept { channel: 5, shuffle: true, on: true }, false);
        tv.set_here(true);
        assert!(!out_for(&mut tv, None, 2000, &mut px, None));
        assert!(out_for(&mut tv, Some(1000), 1000, &mut px, None));
        // Smart-o-Matic doesn't wander off under him, and what's on is his clipboard, not THC's.
        assert!(out_for(&mut tv, Some(1000), 600_000, &mut px, None) && tv.channel() == 5 && tv.moves_at.is_none());
        assert!(tv.thc_words().is_empty());
        assert!(matches!(tv.feed_moment(tv.now as i64, None, ""), Some(crate::feed::thread::Moment::Set(feed::Moment::CableGuy(o))) if o.done == 6));
        // It's back: its own channel, through a moment of snow.
        assert!(!out_for(&mut tv, None, DT, &mut px, None) && tv.channel() == 5 && tv.snow > 0);
        // Out again, he comes again.
        assert!(out_for(&mut tv, Some(9000), 100, &mut px, None));
    }

    #[test]
    fn a_click_or_a_key_sends_the_cable_guy_away_for_the_rest_of_that_outage() {
        let mut px = vec![0; W * H * 4];
        type Does = fn(&mut Tv);
        let ways: [(Does, u32); 5] = [
            (|tv| assert_eq!(tv.click(false), Clicked::Done), 5),
            (|tv| tv.press(Button::ChannelUp), 5),
            (|tv| tv.press(Button::ChannelDown), 5),
            (|tv| tv.pick(3), 3),
            (|tv| tv.press(Button::GameChannel), GAME),
        ];
        for (does, channel) in ways {
            let mut tv = Tv::new(7, Kept { channel: 5, shuffle: false, on: true }, false);
            tv.set_here(true);
            assert!(out_for(&mut tv, Some(1000), 5000, &mut px, None));
            does(&mut tv);
            assert!(!out_for(&mut tv, Some(1000), 5000, &mut px, None) && tv.channel() == channel, "{}", tv.channel());
            assert!(out_for(&mut tv, Some(9000), 5000, &mut px, None), "the next one's another matter");
        }
        // Switched off, he's not on it, and on again he is.
        let mut tv = Tv::new(7, Kept { channel: 5, shuffle: false, on: true }, false);
        assert!(out_for(&mut tv, Some(1000), 5000, &mut px, None));
        tv.press(Button::TvPower);
        out_for(&mut tv, Some(1000), 5000, &mut px, None);
        assert!(!tv.on);
        tv.press(Button::TvPower);
        assert!(out_for(&mut tv, Some(1000), 1000, &mut px, None));
    }

    #[test]
    fn the_cable_guy_draws_no_more_than_he_has_to() {
        let mut px = vec![0; W * H * 4];
        let mut tv = Tv::new(7, Kept { channel: 3, shuffle: false, on: true }, false);
        tv.set_here(true);
        out_for(&mut tv, Some(1000), 10_000, &mut px, None);
        let mut drew = |tv: &mut Tv, frames: usize| (0..frames).filter(|_| tv.frame(DT, W, H, &mut px, None)).count();
        let parked = drew(&mut tv, 100);
        assert!((100 * DT as usize / 150..=100 * DT as usize / 95).contains(&parked), "ten a second, parked: {parked} of 100 frames of {DT} ms");
        // With nobody there he holds still, and the set rests; and a new size is drawn all the same.
        tv.set_here(false);
        drew(&mut tv, 5);
        assert_eq!((drew(&mut tv, 100), tv.due()), (0, None));
        assert!(tv.frame(DT, W / 2, H, &mut vec![0; W / 2 * H * 4], None));
        tv.set_here(true);
        assert!(drew(&mut tv, 100) > 10);
        // Out while nobody's there: he pulls in all the same, and is there, parked, when they're back.
        let mut tv = Tv::new(7, Kept { channel: 3, shuffle: false, on: true }, false);
        tv.set_here(false);
        out_for(&mut tv, Some(1000), 20_000, &mut px, None);
        assert!(tv.guy.is_some_and(|v| v.parked()) && tv.due().is_none());
        assert!(px.chunks(4).filter(|p| **p == [170, 70, 24, 255]).count() > 40, "his van's what it holds");
    }

    /// A set with Captain Midnight breaking in from `on` ms into his visit for `ms`, `which` counting them; whether he's on it at the end.
    fn broken_into(tv: &mut Tv, which: u64, on: i64, ms: i64, px: &mut [u8], game: Option<&Screen>) -> bool {
        for i in 1..=ms / DT {
            let on = on + i * DT;
            tv.set_trouble((on < crate::trouble::ON_FOR).then_some((which, Trouble::samples()[0], on)));
            tv.set_clock(tv.now + DT as u64);
            tv.frame(DT, W, H, px, game);
        }
        tv.broken.is_some()
    }

    #[test]
    fn captain_midnight_breaks_into_whatevers_on_and_gives_it_back() {
        use crate::trouble::{BARS, ON_FOR, TEARS};
        let (mut px, mut bars_only) = (vec![0; W * H * 4], vec![0; W * H * 4]);
        bars(&mut Canvas { w: W, h: H, px: &mut bars_only });
        let own = |tv: &Tv| match tv.feed_moment(tv.now as i64, None, "") {
            Some(crate::feed::thread::Moment::Set(m)) => Some(m),
            _ => None,
        };
        for channel in [2, 3, 5, MIDNIGHT_CHANNEL] {
            let mut tv = Tv::new(7, Kept { channel, shuffle: true, on: true }, false);
            tv.set_here(true);
            assert!(!broken_into(&mut tv, 0, ON_FOR, 1000, &mut px, None) && tv.channel() == channel);
            assert!(broken_into(&mut tv, 1, 0, TEARS / 2, &mut px, None) && tv.due() == Some(0));
            assert!(matches!(own(&tv), Some(feed::Moment::Snow(_))));
            assert!(broken_into(&mut tv, 1, TEARS, BARS - TEARS - 2 * DT, &mut px, None));
            assert!(matches!(own(&tv), Some(feed::Moment::Midnight { says: Says::Nothing, .. })));
            assert!(broken_into(&mut tv, 1, BARS, 5000, &mut px, None) && tv.moves_at.is_none() && tv.thc_words().is_empty());
            assert!(matches!(own(&tv), Some(feed::Moment::Midnight { says: Says::About(_), .. })));
            assert!(px.chunks(4).zip(bars_only.chunks(4)).filter(|(a, b)| a != b).count() > 200, "his message is over the bars");
            // He's off, and it's on the channel it was on, through a moment of snow.
            assert!(!broken_into(&mut tv, 1, ON_FOR - DT, 2 * DT, &mut px, None));
            assert_eq!((tv.channel(), tv.snow > 0), (channel, true));
        }
    }

    /// Him breaking in on a set, for looking at, as raw RGB in `PMS_MIDNIGHT_PREVIEW` (a folder): `set-<n>.rgb`, 64 by 48, the first two as
    /// the picture tears and the bars come up, then a message each.
    #[test]
    #[ignore = "writes pictures, for looking at"]
    fn captain_midnight_on_a_set() {
        let Some(dir) = std::env::var_os("PMS_MIDNIGHT_PREVIEW").map(PathBuf::from) else { return };
        let mut px = vec![0; W * H * 4];
        let mut tv = Tv::new(7, Kept { channel: 5, shuffle: false, on: true }, false);
        broken_into(&mut tv, 0, crate::trouble::ON_FOR, 6000, &mut px, None);
        let moments = [(Trouble::samples()[0], 100), (Trouble::samples()[0], 900)].into_iter().chain(Trouble::samples().map(|t| (t, 5000)));
        for (n, (trouble, on)) in moments.enumerate() {
            tv.set_trouble(Some((1, trouble, on)));
            tv.frame(DT, W, H, &mut px, None);
            std::fs::write(dir.join(format!("set-{n}.rgb")), px.chunks(4).flat_map(|p| [p[2], p[1], p[0]]).collect::<Vec<u8>>()).unwrap();
        }
    }

    #[test]
    fn captain_midnight_can_be_cut_off_and_stays_off_the_console_and_a_set_thats_off() {
        let mut px = vec![0; W * H * 4];
        let ways: [fn(&mut Tv); 3] = [|tv| assert_eq!(tv.click(false), Clicked::Done), |tv| tv.press(Button::ChannelUp), |tv| tv.press(Button::ChannelDown)];
        for does in ways {
            let mut tv = Tv::new(7, Kept { channel: 5, shuffle: false, on: true }, false);
            tv.set_here(true);
            assert!(broken_into(&mut tv, 1, 0, 3000, &mut px, None));
            does(&mut tv);
            assert!(!broken_into(&mut tv, 1, 3000, 3000, &mut px, None) && tv.channel() == 5);
            assert!(broken_into(&mut tv, 2, 0, 3000, &mut px, None), "the next one's another matter");
        }
        // Over the cable guy, who's there again afterwards.
        let mut tv = Tv::new(7, Kept { channel: 5, shuffle: false, on: true }, false);
        assert!(out_for(&mut tv, Some(1000), 5000, &mut px, None));
        assert!(broken_into(&mut tv, 1, 0, 3000, &mut px, None));
        tv.click(false);
        assert!(!broken_into(&mut tv, 1, 3000, 1000, &mut px, None) && tv.guy.is_some());
        let mut tv = Tv::new(7, Kept { channel: 5, shuffle: false, on: false }, false);
        assert!(!broken_into(&mut tv, 1, 0, 3000, &mut px, None));
        let screen = Screen::create("captain midnight's test").unwrap();
        let mut tv = Tv::new(7, Kept { channel: GAME, shuffle: false, on: true }, true);
        assert!(!broken_into(&mut tv, 1, 0, 3000, &mut px, Some(&screen)));
        assert!(broken_into(&mut tv, 1, 3000, 3000, &mut px, None), "with nothing on it, it's a set like any other");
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
        for i in 0..1200 {
            tv.left = 10_000;
            tv.set_clock(1_795_000_000_000 + i * DT as u64);
            tv.frame(DT, W, H, &mut px, None);
            let shape = tv.shape.as_ref().expect("the logo decodes");
            assert!(tv.logo.0 + shape.width as f32 <= W as f32 + 0.5 && tv.logo.1 + shape.height as f32 <= H as f32 + 0.5);
            lit = px.chunks(4).filter(|p| p[..3] != [0, 0, 0]).count();
            changed |= tv.color != start;
        }
        assert!(lit > 50, "{lit}");
        assert!(changed);
    }

    /// The crab's walk: he goes to the corner of every set on his channel, red by the time he's there, and is gone; his sign's up till he's
    /// back in that corner; and he's where he'd have been anyway a second later.
    #[test]
    fn the_crab_goes_out_by_the_corner_and_comes_back_by_it() {
        use crate::crab::Outing;
        const FROM: u64 = 1_795_000_000_000;
        for right in [false, true] {
            let (mut tv, mut other, mut never) = (on(CRAB_CHANNEL, false), on(CRAB_CHANNEL, false), on(CRAB_CHANNEL, false));
            let mut px = [vec![0; W * H * 4], vec![0; W * H * 4], vec![0; W * H * 4]];
            let (mut out_for, mut last) = (0, None::<(f32, f32)>);
            let red = |px: &[u8]| px.chunks(4).any(|p| p[0] < 4 && p[1] < 4 && p[2] > 250);
            for t in (0..70_000).step_by(DT as usize) {
                let now = FROM + t;
                let outing = Outing { which: 1, set: "TV".into(), right, began: FROM, back: (t > 58_000).then_some(FROM + 60_000) };
                let outing = (t < 61_000).then_some(outing);
                // Though everybody's gone from two of them while he's out: a walk's seen through.
                (tv.here, other.here) = (outing.is_none(), outing.is_none());
                for ((tv, px), (outing, mine)) in [&mut tv, &mut other, &mut never].into_iter().zip(&mut px).zip([(outing.clone(), true), (outing, false), (None, false)]) {
                    tv.set_clock(now);
                    tv.set_outing(outing, mine);
                    tv.frame(DT, W, H, px, None);
                }
                assert!(px[0] == px[1], "the same on the set he climbs out of as on any other");
                let corner = (if right { tv.crab_room.0 } else { 0.0 }, tv.crab_room.1);
                if tv.signed.is_some() {
                    out_for += DT;
                    assert!(matches!(tv.feed_moment(0, None, ""), Some(crate::feed::thread::Moment::Set(feed::Moment::CrabsOut(_)))));
                } else {
                    if let Some((x, y)) = last.filter(|_| t < 60_000) {
                        let far = (tv.logo.0 - x).hypot(tv.logo.1 - y);
                        assert!(far < 4.0, "he jumped {far} at {t}");
                    }
                    if (3_700 - DT as u64..3_700).contains(&t) || (60_000..60_000 + DT as u64).contains(&t) {
                        assert!((tv.logo.0 - corner.0).hypot(tv.logo.1 - corner.1) < 1.5 && red(&px[0]), "in the corner, and red, at {t}");
                    }
                }
                last = tv.signed.is_none().then_some(tv.logo);
                if !(2_600..61_000).contains(&t) {
                    assert!(px[0] == px[2], "as if nothing were up, at {t}");
                }
            }
            assert!((56_000..56_600).contains(&out_for), "{out_for}");
        }
    }

    #[test]
    fn a_set_goes_to_the_crabs_channel_for_him_and_back() {
        use crate::crab::Outing;
        let outing = |which| Some(Outing { which, set: "TV".into(), right: false, began: 1_795_000_000_000, back: None });
        // One that was told to stay where it was goes back there; one that's wandering stays where it landed, and holds still for him.
        for (shuffle, after) in [(false, 5), (true, 3)] {
            let mut tv = on(5, false);
            tv.shuffle = shuffle;
            let mut px = vec![0; W * H * 4];
            tv.set_outing(outing(1), true);
            assert_eq!(tv.channel(), 3);
            for t in 0..400_000 / DT {
                tv.set_clock(1_795_000_000_000 + (t * DT) as u64);
                tv.set_outing(outing(1), true);
                if t % 200 == 0 {
                    tv.frame(DT, W, H, &mut px, None);
                }
                assert_eq!(tv.channel(), 3, "till he's back");
            }
            tv.set_outing(None, false);
            assert_eq!(tv.channel(), after);
        }
        // Another set's crab is nothing to it, and somebody who's picked a channel meanwhile keeps it.
        let mut tv = on(5, false);
        tv.set_outing(outing(1), false);
        assert_eq!(tv.channel(), 5);
        tv.set_outing(outing(2), true);
        tv.pick(4);
        tv.set_outing(outing(2), true);
        assert_eq!(tv.channel(), 4);
        tv.pick(3);
        tv.set_outing(None, false);
        assert_eq!(tv.channel(), 3);
    }

    /// His sign has room for what it says, in every language, and it can be written in the set's letters.
    #[test]
    fn the_crabs_sign_fits() {
        for language in 0..crate::lang::LANGUAGES.len() {
            let sign = crate::lang::crab::SIGN.of(language);
            assert_eq!(sign.split('\n').count(), 2, "{sign}");
            for line in sign.split('\n') {
                assert!(line.chars().count() <= 11 && line.chars().all(|c| c == ' ' || glyph(c) != [0; 5]), "{line}");
            }
        }
        let mut px = vec![0; W * H * 4];
        sign::on_a_set(&mut Canvas { w: W, h: H, px: &mut px }, 1.0);
        assert!(px.chunks(4).filter(|p| p[..3] != [0, 0, 0]).count() > 400);
        // And it can be any way down.
        for down in 0..=20 {
            sign::on_a_set(&mut Canvas { w: W, h: H, px: &mut px }, down as f32 / 20.0);
            sign::on_a_feed(&mut crate::feed::pic::Pic::new(crate::feed::SCREEN_W, crate::feed::SCREEN_H), down as f32 / 20.0);
        }
    }

    /// Pictures of his sign, on a set and in the pop-out, to look at.
    #[test]
    #[ignore = "writes pictures to PMS_OUT"]
    fn the_crabs_sign_pictured() {
        let to = std::path::PathBuf::from(std::env::var("PMS_OUT").expect("PMS_OUT"));
        let mut px = vec![0; W * H * 4];
        px.chunks_mut(4).for_each(|p| p[3] = 255);
        sign::on_a_set(&mut Canvas { w: W, h: H, px: &mut px }, 1.0);
        std::fs::write(to.join(format!("sign-{W}x{H}.bgra")), &px).unwrap();
        let mut p = crate::feed::pic::Pic::new(crate::feed::SCREEN_W, crate::feed::SCREEN_H);
        sign::on_a_feed(&mut p, 1.0);
        std::fs::write(to.join("sign-640x480.bgra"), &p.px).unwrap();
    }

    /// Two sets on `channel`: one stays, the other goes to the test card at the wall clock's `from` plus a second and comes back
    /// five seconds later. Each frame, once the one that came back has had its static and its number (a tenth of a second over),
    /// `check` is given both, after both have drawn the same moment.
    fn leave_and_come_back(channel: u32, mut check: impl FnMut(&Tv, &[u8], &Tv, &[u8])) {
        let from = 1_795_000_000_000u64;
        let (mut stayed, mut left) = (on(channel, false), on(channel, false));
        let (mut a, mut b) = (vec![0; W * H * 4], vec![0; W * H * 4]);
        let (leave, back) = (from + 1_000, from + 6_000);
        let settled = back + (SNOW + NUMBER) as u64 + 100;
        let (mut t, mut gone, mut returned) = (from, false, false);
        while t < settled + 5_000 {
            if t >= leave && !gone {
                left.pick(2);
                gone = true;
            }
            if t >= back && !returned {
                assert_eq!(left.channel(), 2, "it left");
                left.pick(channel);
                returned = true;
            }
            for (tv, px) in [(&mut stayed, &mut a), (&mut left, &mut b)] {
                tv.set_clock(t);
                tv.frame(DT, W, H, px, None);
            }
            if t >= settled {
                check(&stayed, &a, &left, &b);
            }
            t += DT as u64;
        }
    }

    #[test]
    fn the_crab_goes_on_while_nobody_watches_it() {
        // The crab is where the clock has it, the same on a set that left for five seconds and came back as on one that stayed.
        let mut frames = 0;
        leave_and_come_back(3, |stayed, a, left, b| {
            assert_eq!((stayed.logo, stayed.color), (left.logo, left.color));
            assert!(a == b, "the same picture");
            frames += 1;
        });
        assert!(frames > 100);
    }

    #[test]
    fn captain_midnights_tape_rolls_on_while_nobody_watches_it() {
        // Its rolling band, where the wall clock has it: on the set that came back, where it is on the one that stayed. (The rows
        // that slip and the band's noise are each set's own static, as channel 4's are.)
        let mut frames = 0;
        leave_and_come_back(MIDNIGHT_CHANNEL, |stayed, _, left, _| {
            assert_eq!(stayed.tape, left.tape);
            frames += 1;
        });
        assert!(frames > 100);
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
        // And what he breaks in about, in every language, with the longest there is to fill in.
        let longest = [Trouble::Disk { letter: 'W', free: 2 }, Trouble::Memory { full: 100 }, Trouble::Battery { left: 5 }, Trouble::heard("frozen WWWWWWWWWWWWWWWWWWW").unwrap(), Trouble::heard("frozen ").unwrap()];
        let blank = glyph('\u{1}');
        for (language, trouble) in (0..crate::lang::LANGUAGES.len()).flat_map(|l| longest.map(|t| (l, t))) {
            let lines = trouble.message_as(true, |id| id.of(language));
            assert!(lines.len() <= MIDNIGHT.len(), "{lines:?}");
            for line in lines {
                assert!(text_width(&line, 1) <= W && line.chars().all(|c| c == ' ' || glyph(c) != blank), "{line}");
            }
        }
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
        for _ in 0..8 {
            tv.press(Button::ChannelUp);
            seen.push(channel(&tv));
        }
        assert_eq!(seen, [3, 4, 5, 37, 99, 304, 401, 1295]);
        tv.press(Button::ChannelUp);
        assert_eq!(channel(&tv), MUSIC, "music or not, it's there to go to");
        tv.press(Button::ChannelUp);
        assert_eq!(channel(&tv), 2);
        tv.press(Button::ChannelDown);
        tv.press(Button::ChannelDown);
        assert_eq!(channel(&tv), 1295);
        tv.press(Button::ChannelDown);
        assert_eq!(channel(&tv), MONEY);
        tv.press(Button::ChannelDown);
        assert_eq!(channel(&tv), GAME);
        tv.press(Button::ChannelDown);
        assert_eq!(channel(&tv), SHOP);
        tv.press(Button::ChannelDown);
        assert_eq!(channel(&tv), ISS, "switched off or not, Number One's there to go to");
        let mut tv = on(SHOP, true);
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
        assert_eq!(seen.len(), CHANNELS.len() - 3, "all but the console, Number One, switched off, and pH1, with nothing playing");
        assert!(!seen.contains(&ISS) && !seen.contains(&MUSIC));
        tv.set_music(true);
        assert!((0..200).any(|_| {
            tv.wander();
            channel(&tv) == MUSIC
        }), "with something playing, it's in the shuffle");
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

    /// He's an event: with every channel to be had, it goes to each of the others more often than to him, but for the shopping channel, which
    /// is worth less still; and still to him.
    #[test]
    fn captain_midnight_is_rarer_than_the_others() {
        let mut tv = shuffling(11);
        tv.set_iss(true);
        tv.set_music(true);
        tv.set_game(true, true);
        let mut landed: HashMap<u32, u32> = HashMap::new();
        for _ in 0..40_000 {
            tv.wander();
            *landed.entry(channel(&tv)).or_default() += 1;
        }
        let him = landed[&MIDNIGHT_CHANNEL];
        assert!(him > 2_500 && CHANNELS.iter().filter(|c| ![MIDNIGHT_CHANNEL, SHOP].contains(c)).all(|c| landed[c] > him), "{landed:?}");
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
        assert_eq!(seen, [1295, MUSIC, 2, 3, 4, 5, 37, 99, 304]);
        assert!((19_500..21_000).contains(&ms), "Captain Midnight for six seconds, then two for each channel: {ms}");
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
        let mut tv = on(SHOP, false);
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
        assert_eq!(CHANNELS.map(dwell), [48, 2, 22, 2, 84, 37, 24, 67, 69, 13].map(|s| s * SECOND));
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
            tv.set_music(true);
            tv.set_game(true, true);
            let mut since = start;
            for (at, from, _) in moves(&mut tv, start, 10 * 60 * SECOND) {
                stays.entry(from).or_default().push(at - since);
                since = at;
            }
        }
        for c in CHANNELS {
            // The shopping channel's has its own (`the_shopping_channel_...`).
            if c == SHOP {
                continue;
            }
            let (worth, seen) = (dwell(c), &stays[&c]);
            assert!(seen.iter().all(|s| (worth..=worth + worth / 2 + 2 * STEP).contains(s)), "{c}: {seen:?}");
            assert!(seen.iter().any(|s| *s < worth + worth / 4) && seen.iter().any(|s| *s > worth + worth / 4), "{c} uses the room: {seen:?}");
        }
        assert!(stays[&2].iter().all(|s| *s <= 3 * SECOND + 2 * STEP), "the test card gets a glance");
    }

    /// It sees all of at least one thing that's being sold, and goes as one's over; and in all that's about 15 seconds for each time it goes
    /// to another.
    #[test]
    fn the_shopping_channel_gets_whole_pitches_and_little_of_the_time() {
        let (start, slot) = (1_000_000, 24_000);
        // With few channels to be had, and with more.
        for more in [false, true] {
            let (mut there, mut elsewhere) = (0, 0);
            for seed in 1..80 {
                let mut tv = shuffling(seed);
                tv.set_iss(more);
                tv.set_music(more);
                let mut since = start;
                for (at, from, _) in moves(&mut tv, start, 30 * 60 * SECOND) {
                    if from == SHOP {
                        assert!((at + 550) % slot <= 2 * STEP, "{at}: it goes just before the wheel rolls");
                        assert!((at + 550) / slot * slot - slot >= since, "{since} to {at}: all of something");
                        assert!(at - since <= 60 * SECOND + 2 * STEP, "{since} to {at}");
                        there += at - since;
                    }
                    elsewhere += u64::from(from == 3);
                    since = at;
                }
            }
            let each = there / elsewhere;
            assert!((12_500..17_500).contains(&each), "{each} ms for each time it goes to another ({more})");
        }
    }

    #[test]
    fn smart_o_matic_keeps_off_number_one_and_the_console_until_they_are_switched_on() {
        for seed in 1..20 {
            let landed: Vec<u32> = moves(&mut shuffling(seed), 1_000_000, 10 * 60 * SECOND).into_iter().map(|(.., to)| to).collect();
            assert!(landed.len() > 5 && !landed.contains(&ISS) && !landed.contains(&GAME), "{landed:?}");
        }
    }

    /// `[smart_o_matic]`: each channel's stay, as said, or as usual where it isn't; and the random while more, none, or as much
    /// again as the settings say.
    #[test]
    fn the_settings_say_how_long_smart_o_matic_stays_and_how_much_longer() {
        assert_eq!(Smart::default(), Smart::of(&crate::config::SmartOMatic::default()));
        let mut settings = crate::config::SmartOMatic::default();
        settings.seconds.insert("3".into(), 10);
        settings.seconds.remove("5");
        settings.extra_percent = 0;
        let smart = Smart::of(&settings);
        assert_eq!((smart.stay(3), smart.stay(5), smart.stay(GAME)), (10 * SECOND, 84 * SECOND, 67 * SECOND));
        // No while more: its time exactly, each time.
        for seed in 1..10 {
            let mut tv = Tv::new(seed, Kept { channel: 3, shuffle: true, on: true }, false);
            tv.set_smart(smart);
            assert_eq!(moves(&mut tv, 1_000_000, 11 * SECOND).first().map(|m| (m.0 - 1_000_000, m.1)), Some((10 * SECOND, 3)));
        }
        // Up to as long again: from 10 seconds to 20, all of it used.
        settings.extra_percent = 100;
        let stays: Vec<u64> = (1..40)
            .filter_map(|seed| {
                let mut tv = Tv::new(seed, Kept { channel: 3, shuffle: true, on: true }, false);
                tv.set_smart(Smart::of(&settings));
                moves(&mut tv, 1_000_000, 21 * SECOND).first().map(|m| m.0 - 1_000_000)
            })
            .collect();
        assert!(stays.len() == 39 && stays.iter().all(|s| (10 * SECOND..=20 * SECOND + STEP).contains(s)), "{stays:?}");
        assert!(stays.iter().any(|s| *s > 16 * SECOND), "{stays:?}");
    }

    /// On the console's channel, past its time, Smart-o-Matic stays for the race or demo on the screen to end: and goes as one
    /// does, even with the next begun at once; at once, with none on; and no more than WAIT_AT_MOST late for one that never ends.
    /// Not as the settings say otherwise, nor with the console's picture not up.
    #[test]
    fn smart_o_matic_waits_on_the_console_for_the_race_or_demo_on_it_to_end() {
        let (start, most) = (1_000_000, dwell(GAME) * 3 / 2 + 2 * STEP);
        let on_console = |seed: u32, smart: Smart, shows: Shows| {
            let mut tv = Tv::new(seed, Kept { channel: GAME, shuffle: true, on: true }, true);
            tv.set_game(true, true);
            (tv.console, tv.smart, tv.shows) = (true, smart, shows);
            tv
        };
        let on = |ended| Shows { on: true, ended };
        // A race on, past its time: it stays until it's over, and then goes at once.
        let mut tv = on_console(3, Smart::default(), on(0));
        assert_eq!(moves(&mut tv, start, most + 60 * SECOND), [], "it waits");
        tv.set_shows(Shows { on: false, ended: 1 });
        let later = start + most + 60 * SECOND;
        assert_eq!(moves(&mut tv, later, SECOND).first().map(|m| (m.0, m.1)), Some((later, GAME)), "and goes as it's over");
        // The next race begun at once, as ROCK's are: the one it waited for is over all the same.
        let mut tv = on_console(4, Smart::default(), on(5));
        assert_eq!(moves(&mut tv, start, most + 30 * SECOND), []);
        tv.set_shows(on(6));
        let later = start + most + 30 * SECOND;
        assert_eq!(moves(&mut tv, later, SECOND).first().map(|m| (m.0, m.1)), Some((later, GAME)));
        // None on (POOM on its title, or a page): it goes when its time's up, as anywhere.
        for seed in 5..15 {
            let mut tv = on_console(seed, Smart::default(), Shows { on: false, ended: 3 });
            let stayed = moves(&mut tv, start, most + SECOND).first().map(|m| m.0 - start);
            assert!(stayed.is_some_and(|s| (dwell(GAME)..=most).contains(&s)), "{stayed:?}");
        }
        // One that never ends holds it no more than WAIT_AT_MOST past its time.
        let mut tv = on_console(6, Smart::default(), on(0));
        let stayed = moves(&mut tv, start, most + WAIT_AT_MOST + SECOND).first().map(|m| m.0 - start);
        assert!(stayed.is_some_and(|s| (dwell(GAME) + WAIT_AT_MOST..=most + WAIT_AT_MOST).contains(&s)), "{stayed:?}");
        // Told not to wait, it goes when its time's up, race or no race; and so it does with the console's picture not up.
        let settings = crate::config::SmartOMatic { wait_for_the_end: false, ..Default::default() };
        let mut tv = on_console(7, Smart::of(&settings), on(0));
        assert!(moves(&mut tv, start, most + SECOND).first().is_some_and(|m| m.1 == GAME));
        let mut tv = on_console(8, Smart::default(), on(0));
        tv.console = false;
        assert!(moves(&mut tv, start, most + SECOND).first().is_some_and(|m| m.1 == GAME));
    }

    #[test]
    fn a_held_set_stays_and_one_back_on_or_back_in_smart_o_matic_starts_its_stay_afresh() {
        // On the PimpCast, 84 seconds at least.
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
        let next = moves(&mut tv, 2_320_000, 3 * 60 * SECOND);
        assert!(next.first().is_some_and(|(at, from, _)| *from == 5 && (2_320_000 + 84 * SECOND..=2_320_000 + 127 * SECOND).contains(at)), "{next:?}");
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
        assert_eq!(intro(4, 2), [(4, INTRO_MS), (5, INTRO_MS), (ISS, INTRO_MS), (SHOP, INTRO_MS), (GAME, INTRO_MS), (MONEY, INTRO_MS), (MIDNIGHT_CHANNEL, INTRO_MIDNIGHT_MS), (MUSIC, INTRO_MS)], "round past the top");
        assert!(intro(5, 5).is_empty(), "starting where it ends: it just goes there");
        assert_eq!(intro(77, 98), intro(INTRO_FROM, INTRO_TO), "channels there aren't are the usual ones");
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
