//! The PimpStar's X, in the crash's boot, between PimpBSD's kernel and the program's blue screen: a bare X server first, its
//! root woven and its X cursor in the middle, as every X server came up for twenty years; then the box's own desktop, as the
//! real boxes had theirs: the video out in a window, top left, with bars and then a gray scale; two xterms along the bottom
//! with the logs going by, packages on the left and the daemons on the right; the clock, top right; and a cloudy sky behind.
//! Then the renderer starts, its lines come up on the right, and the video's window shows the box's card, its logo already turning
//! (the program's boot, begun here and going on full screen after the blue: pimpcast.rs's `SPUN`), before it all goes blue.
//!
//! Drawn at the screen's own size, as the rest of the crash is: the weave and the cursor a pixel to a pixel, whatever the size,
//! as an X server draws them; the rest laid out by the screen. The logs are in the TVs' letters where a terminal has room for
//! them, and lines of dots where it doesn't. Like the kernel's lines and the POST, they're the machine's own output, in English.
//!
//! The feed's X (bigdesk.rs) is the same desktop at the same moments, drawn from these same times for its own size.

use super::{AMBER, BAND, GRAY, LOGO_H, LOGO_W, WHITE, hash2, mix, rect};
use crate::tv::{Canvas, glyph};
use windows::Win32::Foundation::SYSTEMTIME;

/// The bare X server, alone; then the desktop, with the bars on the video; then the renderer: in ms.
pub(super) const BARE: i64 = 1300;
pub(super) const DESK: i64 = 4000;
pub(super) const RENDER: i64 = 2500;
pub(super) const LONG: i64 = BARE + DESK + RENDER;
/// When the video goes from the bars to the gray scale, and from that to the box's card: just after renderd makes its first
/// viewport.
pub(super) const GRAYS: i64 = BARE + 2200;
pub(super) const CARD: i64 = BARE + DESK + 500;
/// When each window comes up, into the desktop: the video, the left xterm, the right one, the clock.
pub(super) const MAPS: [i64; 4] = [200, 400, 550, 700];

// The root's weave and the X cursor are the X Window System's own bits, copied as they are.
//
// The weave is the X server's default root tile, from `MakeRootTile` in `dix/window.c`: a bit set is the screen's white pixel
// (the tile's foreground), a bit clear its black. Each byte is a row, least significant bit leftmost (`_back_lsb`, for a screen
// whose bitmaps are LSBFirst; `_back_msb` is the same picture for the others); the high four bits repeat the low four, so a row
// is eight pixels of a tile four tall. They're the same in X11R6.6 / XFree86 4.3 (xc/programs/Xserver/dix/window.c,
// "$Xorg: window.c,v 1.4 2001/02/09") as in xorg-server today:
//     static unsigned char _back_lsb[4] = {0x88, 0x22, 0x44, 0x11};
// Their file's notices, as its licence asks:
//
//     Copyright 1987, 1998  The Open Group
//
//     Permission to use, copy, modify, distribute, and sell this software and its
//     documentation for any purpose is hereby granted without fee, provided that
//     the above copyright notice appear in all copies and that both that
//     copyright notice and this permission notice appear in supporting
//     documentation.
//
//     The above copyright notice and this permission notice shall be included
//     in all copies or substantial portions of the Software.
//
//     THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS
//     OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF
//     MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT.
//     IN NO EVENT SHALL THE OPEN GROUP BE LIABLE FOR ANY CLAIM, DAMAGES OR
//     OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE,
//     ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR
//     OTHER DEALINGS IN THE SOFTWARE.
//
//     Except as contained in this notice, the name of The Open Group shall
//     not be used in advertising or otherwise to promote the sale, use or
//     other dealings in this Software without prior written authorization
//     from The Open Group.
//
//     Copyright 1987 by Digital Equipment Corporation, Maynard, Massachusetts,
//
//                             All Rights Reserved
//
//     Permission to use, copy, modify, and distribute this software and its
//     documentation for any purpose and without fee is hereby granted,
//     provided that the above copyright notice appear in all copies and that
//     both that copyright notice and this permission notice appear in
//     supporting documentation, and that the name of Digital not be
//     used in advertising or publicity pertaining to distribution of the
//     software without specific, written prior permission.
//
//     DIGITAL DISCLAIMS ALL WARRANTIES WITH REGARD TO THIS SOFTWARE, INCLUDING
//     ALL IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS, IN NO EVENT SHALL
//     DIGITAL BE LIABLE FOR ANY SPECIAL, INDIRECT OR CONSEQUENTIAL DAMAGES OR
//     ANY DAMAGES WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS,
//     WHETHER IN AN ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION,
//     ARISING OUT OF OR IN CONNECTION WITH THE USE OR PERFORMANCE OF THIS
//     SOFTWARE.
//
// The cursor is the cursor font's X_cursor (glyph 0, the root window's cursor when nothing's said otherwise) and its mask
// X_cursor_mask (glyph 1), from font/cursor-misc's cursor.bdf, whose COPYRIGHT says: These "glyphs" are unencumbered. Each row
// is 16 bits, the leftmost pixel the highest; X_cursor is 14 by 14 at (-6, -8) from its origin (BBX 14 14 -6 -8) and the mask 16
// by 16 at (-7, -9), so the X sits a pixel inside its mask all round, and the origin, the cursor's hot spot, is the glyph's 7th
// column and 7th row. The glyph is drawn in the cursor's foreground, black, and the rest of the mask in its background, white.
// (The first row's 0xe01d has a stray bit past the glyph's 14 columns, in the original: it isn't drawn.)
const BACK_LSB: [u8; 4] = [0x88, 0x22, 0x44, 0x11];
const X_CURSOR: [u16; 14] = [0xe01d, 0xf03c, 0xf87c, 0x7cf8, 0x3ff0, 0x1fe0, 0x0fc0, 0x0fc0, 0x1fe0, 0x3ff0, 0x7cf8, 0xf87c, 0xf03c, 0xe01c];
const X_CURSOR_MASK: [u16; 16] = [
    0xf00f, 0xf81f, 0xfc3f, 0xfe7f, 0x7ffe, 0x3ffc, 0x1ff8, 0x0ff0, 0x0ff0, 0x1ff8, 0x3ffc, 0x7ffe, 0xfe7f, 0xfc3f, 0xf81f, 0xf00f,
];
/// The glyph's size, and its origin and the mask's, from their top left pixels.
const GLYPH: usize = 14;
const GLYPH_ORIGIN: usize = 6;
const MASK: usize = 16;
const MASK_ORIGIN: usize = 7;

const BLACK: [u8; 3] = [0, 0, 0];
const TITLE: [u8; 3] = [196, 196, 200];
const INK: [u8; 3] = [16, 16, 16];
const DOTS: [u8; 3] = [96, 96, 104];

/// Whether the root's weave is white at (`x`, `y`): the tile starts at the screen's corner.
fn woven(x: usize, y: usize) -> bool {
    BACK_LSB[y % 4] >> (x % 8) & 1 != 0
}

/// The bare X server: the root's weave, and the X cursor with its hot spot in the middle of the screen.
pub(super) fn bare(c: &mut Canvas) {
    for y in 0..c.h {
        for x in 0..c.w {
            c.set(x, y, if woven(x, y) { WHITE } else { BLACK });
        }
    }
    let (hx, hy) = (c.w / 2, c.h / 2);
    let (Some(mx), Some(my)) = (hx.checked_sub(MASK_ORIGIN), hy.checked_sub(MASK_ORIGIN)) else { return };
    for (r, row) in X_CURSOR_MASK.iter().enumerate() {
        for col in 0..MASK {
            if row & (0x8000 >> col) != 0 {
                c.set(mx + col, my + r, WHITE);
            }
        }
    }
    let (gx, gy) = (hx - GLYPH_ORIGIN, hy - GLYPH_ORIGIN);
    for (r, row) in X_CURSOR.iter().enumerate() {
        for col in 0..GLYPH {
            if row & (0x8000 >> col) != 0 {
                c.set(gx + col, gy + r, BLACK);
            }
        }
    }
}

/// Smooth noise from 0 to 1, the same every time: what the clouds are made of.
fn noise(x: f32, y: f32, seed: u32) -> f32 {
    let (xi, yi) = (x.floor() as i32, y.floor() as i32);
    let (fx, fy) = (x - x.floor(), y - y.floor());
    let at = |a: i32, b: i32| (hash2(seed ^ (a as u32).wrapping_mul(0x2545_f491), b as u32) & 0xffff) as f32 / 65535.0;
    let ease = |t: f32| t * t * (3.0 - 2.0 * t);
    let (sx, sy) = (ease(fx), ease(fy));
    let top = at(xi, yi) + (at(xi + 1, yi) - at(xi, yi)) * sx;
    let bottom = at(xi, yi + 1) + (at(xi + 1, yi + 1) - at(xi, yi + 1)) * sx;
    top + (bottom - top) * sy
}

fn smooth(from: f32, to: f32, v: f32) -> f32 {
    let t = ((v - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The desktop's background: a sky with clouds in it, wider than they're tall, the same shape at every size.
pub(super) fn sky(c: &mut Canvas) {
    let cell = (c.h as f32 / 2.5).max(4.0);
    for y in 0..c.h {
        let blue = mix([52, 100, 176], [148, 186, 230], y as f32 / c.h as f32);
        for x in 0..c.w {
            let (u, v) = (x as f32 / (cell * 1.6), y as f32 / cell);
            let n = 0.55 * noise(u, v, 0xc10d) + 0.3 * noise(u * 2.0, v * 2.0, 0xc10e) + 0.15 * noise(u * 4.0, v * 4.0, 0xc10f);
            let cloud = mix([196, 204, 220], WHITE, smooth(0.55, 0.8, n));
            c.set(x, y, mix(blue, cloud, smooth(0.47, 0.62, n)));
        }
    }
}

/// Where the windows go, at this size, each as (x, y, width, height); whether their title bars have room for their names; and
/// what the clock says, as long as fits.
struct Layout {
    video: (usize, usize, usize, usize),
    left: (usize, usize, usize, usize),
    right: (usize, usize, usize, usize),
    clock: Option<((usize, usize, usize, usize), String)>,
    titled: bool,
}

const DAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/// The clock's line, as `date` has it (ctime's, with the day padded to two), and then shorter and shorter for a box that's
/// narrower.
pub(super) fn clock_lines(t: &SYSTEMTIME) -> [String; 4] {
    let day = DAYS[usize::from(t.wDayOfWeek) % 7];
    let month = MONTHS[usize::from(t.wMonth.clamp(1, 12)) - 1];
    let time = format!("{:02}:{:02}:{:02}", t.wHour, t.wMinute, t.wSecond);
    [
        format!("{day} {month} {:2} {time} {}", t.wDay, t.wYear),
        format!("{month} {:2} {time}", t.wDay),
        time,
        format!("{:02}:{:02}", t.wHour, t.wMinute),
    ]
}

fn width(text: &str) -> usize {
    (text.len() * 4).saturating_sub(1)
}

fn layout(w: usize, h: usize, now: &SYSTEMTIME) -> Layout {
    let m = (h / 32).max(1);
    let below = h * 11 / 20;
    let video_w = w * 11 / 20;
    let video = (m, m, video_w, below.saturating_sub(2 * m));
    let side = w.saturating_sub(3 * m) / 2;
    let low = h.saturating_sub(below + m);
    let room = w.saturating_sub(video_w + 3 * m);
    let clock = clock_lines(now).into_iter().find(|line| width(line) + 4 <= room).map(|line| {
        let bw = width(&line) + 4;
        ((w - m - bw, m, bw, 9), line)
    });
    Layout { video, left: (m, below, side, low), right: (2 * m + side, below, w.saturating_sub(3 * m + side), low), clock, titled: h >= 72 }
}

/// `text` in the TVs' letters, in capitals as they have no others, from (`x`, `y`), as far as whole letters go before `right`.
fn letters(c: &mut Canvas, text: &str, x: usize, y: usize, right: usize, color: [u8; 3]) {
    for (i, ch) in text.chars().enumerate() {
        let x0 = x + i * 4;
        if x0 + 3 > right {
            break;
        }
        for (ry, row) in glyph(ch.to_ascii_uppercase()).iter().enumerate() {
            for rx in 0..3 {
                if row & (4 >> rx) != 0 {
                    c.set(x0 + rx, y + ry, color);
                }
            }
        }
    }
}

/// A window: its border, its title bar (with its name, if there's room), and what's inside, which is returned.
fn window(c: &mut Canvas, (x, y, w, h): (usize, usize, usize, usize), title: &str, titled: bool) -> (usize, usize, usize, usize) {
    let bar = if titled { 7 } else { 2 };
    rect(c, x, y, w, h, BLACK);
    rect(c, x + 1, y + 1, w.saturating_sub(2), bar, TITLE);
    if titled {
        letters(c, title, x + 2, y + 2, x + w - 1, INK);
    }
    (x + 1, y + bar + 2, w.saturating_sub(2), h.saturating_sub(bar + 3))
}

/// An xterm, black on white, with `lines` in it, each wrapped at its width as xterm wraps them, and the last that fit showing.
fn term(c: &mut Canvas, (x, y, w, h): (usize, usize, usize, usize), lines: &[&str]) {
    rect(c, x, y, w, h, WHITE);
    let (cols, rows) = (w.saturating_sub(1) / 4, h.saturating_sub(1) / 6);
    // In letters where there's room for some words, else in dots: a pixel a letter, a line every other row.
    let words = cols >= 12 && rows >= 3;
    let (cols, rows) = if words { (cols, rows) } else { (w.saturating_sub(2), h.saturating_sub(1) / 2) };
    if cols == 0 || rows == 0 {
        return;
    }
    let mut shown: Vec<&str> = vec![];
    for line in lines.iter().rev() {
        let pieces: Vec<&str> = line.as_bytes().chunks(cols).map(|piece| std::str::from_utf8(piece).unwrap_or("")).collect();
        for piece in pieces.into_iter().rev() {
            shown.push(piece);
        }
        if shown.len() >= rows {
            break;
        }
    }
    shown.truncate(rows);
    for (row, piece) in shown.iter().rev().enumerate() {
        if words {
            letters(c, piece, x + 1, y + 1 + row * 6, x + w, INK);
        } else {
            for (i, b) in piece.bytes().enumerate() {
                if b != b' ' {
                    c.set(x + 1 + i, y + 1 + row * 2, DOTS);
                }
            }
        }
    }
}

/// Bars as a studio sends them: seven at three quarters, the castellations under them, and the bottom's -I, white, +Q, and
/// the PLUGE's three blacks.
pub(super) fn bars(c: &mut Canvas, (x, y, w, h): (usize, usize, usize, usize)) {
    const TOP: [[u8; 3]; 7] = [[191, 191, 191], [191, 191, 0], [0, 191, 191], [0, 191, 0], [191, 0, 191], [191, 0, 0], [0, 0, 191]];
    const MID: [[u8; 3]; 7] = [[0, 0, 191], [19, 19, 19], [191, 0, 191], [19, 19, 19], [0, 191, 191], [19, 19, 19], [191, 191, 191]];
    // The bottom, in 28ths of the width: four at five each, then the PLUGE's three, then black.
    const LOW: [([u8; 3], usize); 8] =
        [([0, 33, 76], 5), ([255, 255, 255], 10), ([50, 0, 106], 15), ([19, 19, 19], 20), ([9, 9, 9], 21), ([19, 19, 19], 22), ([29, 29, 29], 23), ([19, 19, 19], 28)];
    for py in 0..h {
        for px in 0..w {
            let bar = (px * 7 / w.max(1)).min(6);
            let color = if py < h * 2 / 3 {
                TOP[bar]
            } else if py < h * 3 / 4 {
                MID[bar]
            } else {
                LOW.iter().find(|(_, end)| px * 28 < end * w).map_or([19, 19, 19], |(color, _)| *color)
            };
            c.set(x + px, y + py, color);
        }
    }
}

/// The gray scale: eight bars, white to black, left to right.
pub(super) fn grays(c: &mut Canvas, (x, y, w, h): (usize, usize, usize, usize)) {
    for px in 0..w {
        let step = (px * 8 / w.max(1)).min(7) as u8;
        rect(c, x + px, y, 1, h, [235 - step * 31; 3]);
    }
}

/// What the box's card says along its strip, with four lines' room (each short enough for the video window of the biggest
/// set), and with two.
pub(super) const CARD_LINES: [&str; 4] = ["HEADEND ID: 069", "SERIAL NO: 0069-0420", "LOCATION: THE HOOD", "AFFIL: UPTOWN CABLE"];
const CARD_SHORT: [&str; 2] = ["HEADEND 069", "UPTOWN CABLE"];

/// The box's card, as its own boot shows it: the PimpStar's logo on gray, turning as it is `spin` ms into its tumble (the renderer
/// has begun it, and it goes on full screen after the blue), over a strip of the box's details, which are as many as there's
/// room for.
fn card(c: &mut Canvas, (x, y, w, h): (usize, usize, usize, usize), logo: &[Option<[u8; 3]>], spin: i64) {
    let lines: &[&str] = if h >= LOGO_H + 25 {
        &CARD_LINES
    } else if h >= LOGO_H + 13 {
        &CARD_SHORT
    } else {
        &[]
    };
    let strip = if lines.is_empty() { (h / 4).max(3) } else { lines.len() * 6 + 1 };
    let top = h.saturating_sub(strip);
    rect(c, x, y, w, top, GRAY);
    rect(c, x, y + top, w, strip, BAND);
    // The logo whole times as big as fits, or squeezed where even once doesn't.
    let times = (w.saturating_sub(4) / LOGO_W).min(top.saturating_sub(1) / LOGO_H);
    let lw = if times >= 1 { LOGO_W * times } else { w.saturating_sub(2).min(LOGO_W) };
    super::tumble(c, logo, (x, y, w, top), lw as f32 / LOGO_W as f32, GRAY, spin);
    for (i, line) in lines.iter().enumerate() {
        letters(c, line, x + 2, y + top + 1 + i * 6, x + w, AMBER);
    }
    if lines.is_empty() {
        // Too small for words: their lines, as dots.
        for (i, line) in CARD_SHORT.iter().enumerate() {
            let row = y + top + 1 + i * 2;
            for (at, b) in line.bytes().enumerate().take(w.saturating_sub(2)) {
                if b != b' ' && row + 1 < y + h {
                    c.set(x + 1 + at, row, AMBER);
                }
            }
        }
    }
}

/// The packages, as the box lists what it has on the way up: name, version, release.
pub(super) const PACKAGES: [&str; 44] = [
    "glibc-2.3.4-2.36",
    "bash-3.0-19.3",
    "zlib-1.2.1.2-1.2",
    "openssl-0.9.7a-43.10",
    "python-2.4.3-21",
    "python-numeric-23.7-2",
    "python-imaging-1.1.5-5",
    "pyxml-0.8.4-4",
    "omniorb-4.0.7-2",
    "omniorbpy-2.7-1",
    "libxml2-2.6.16-12",
    "libpng-1.2.7-1",
    "freetype-2.1.9-1",
    "sdl-1.2.10-8",
    "pygame-1.7.1-1",
    "xorg-x11-server-6.8.2-1",
    "xorg-x11-fonts-75dpi-6.8.2-1",
    "xterm-200-8",
    "twm-1.0.1-3",
    "ntp-4.2.0.a-12",
    "pstar-base-6.9.420-1",
    "pstar-corba-6.9.420-1",
    "pstar-datad-6.9.420-1",
    "pstar-hustled-6.9.420-1",
    "pstar-renderd-6.9.420-1",
    "pstar-fonts-pimpsans-2.0-1",
    "pstar-firmware-v69-3",
    "thc-looks-1.3-7",
    "thc-maps-hood-1.0-1",
    "thc-music-smoothjazz-4.20-1",
    "thc-crawl-playa-0.9-2",
    "gon-rain-0.69-1",
    "drippin-2.2-4",
    "umbrella-utils-0.9-2",
    "bling-icons-1.1-1",
    "cadillac-radar-3.1-5",
    "pinky-ring-0.4-1",
    "fur-coat-fonts-1.0-1",
    "gold-teeth-shaders-2.0-1",
    "hood-xml-schemas-1.2-1",
    "cheddar-cache-0.7-3",
    "lean-forecast-1.69-1",
    "playa-config-6.9.420-1",
    "[root@localhost /]#",
];

/// When the left xterm's packages start, into the X, and how long between them.
const PACKAGES_FROM: i64 = BARE + 600;

/// How many packages are listed `ms` into the X.
pub(super) fn listed(ms: i64) -> usize {
    let mut at = PACKAGES_FROM;
    for n in 0..PACKAGES.len() {
        if at > ms {
            return n;
        }
        at += 70 + i64::from(hash2(0x9ac4, n as u32) % 150);
    }
    PACKAGES.len()
}

/// The daemons' log, and when each line comes, in ms into the X: the box's own daemons starting, then the renderer.
pub(super) const LOG: [(i64, &str); 21] = [
    (BARE + 600, "localhost syslogd 1.4.1: restart."),
    (BARE + 750, "localhost pimpd[222]: [info] PimpStar 6.9.420 (build 69) starting"),
    (BARE + 950, "localhost pimpd[222]: [info] orb: naming service at corbaloc::127.0.0.1:2809/NameService"),
    (BARE + 1200, "localhost datad[232]: [info] loading data file /pimp/data/cc/hood.xml"),
    (BARE + 1350, "localhost datad[232]: [info] loading data file /pimp/data/fcst/rain.xml"),
    (BARE + 1500, "localhost datad[232]: [info] loading data file /pimp/data/crawl/playa.txt"),
    (BARE + 1800, "localhost datad[232]: [warn] stale record 'drizzle': 6969 s old"),
    (BARE + 2000, "localhost hustled[236]: [info] python: import hustle.pimp ok"),
    (BARE + 2300, "localhost pimpd[222]: [info] running"),
    (BARE + 2600, "localhost datad[232]: [info] loading data file /pimp/data/radar/hood.tif"),
    (BARE + 3000, "localhost hustled[236]: [ERR] umbrella.find(): no umbrella, carrying on"),
    (BARE + 3400, "localhost datad[232]: [info] 69 of 69 records ok"),
    (BARE + DESK, "localhost renderd[241]: [info] starting"),
    (BARE + DESK + 150, "localhost renderd[241]: [info] python: import pimpcast.looks"),
    (BARE + DESK + 400, "localhost renderd[241]: [info] python: creating viewport ('Cc', 0, 0, 640, 480)"),
    (BARE + DESK + 550, "localhost renderd[241]: [info] python: creating viewport ('Ldl', 0, 392, 640, 88)"),
    (BARE + DESK + 700, "localhost renderd[241]: [info] python: creating viewport ('Crawl', 0, 364, 640, 24)"),
    (BARE + DESK + 900, "localhost renderd[241]: [info] python: creating viewport ('Bug', 616, 24, 80, 60)"),
    (BARE + DESK + 1300, "Exception exceptions.TypeError: 'NoneType' object is not callable in <bound method Drip.__del__ of <pimpcast.rain.Drip instance at 0x8c1f06c>> ignored"),
    (BARE + DESK + 1700, "localhost renderd[241]: [warn] font 'PimpSans' missing, using 'fixed'"),
    (BARE + DESK + 2000, "localhost renderd[241]: [info] rendering"),
];

/// How many of the log's lines are out `ms` into the X.
pub(super) fn logged(ms: i64) -> usize {
    LOG.iter().take_while(|(at, _)| *at <= ms).count()
}

/// What's on the screen `ms` into the X, as a number, to tell whether it's changed (with the crash's tenths of a second, which
/// change the clock too).
pub(super) fn state(ms: i64) -> u64 {
    if ms < BARE {
        return 0;
    }
    let windows = MAPS.iter().filter(|at| BARE + **at <= ms).count();
    let video = if ms >= CARD { 3 } else if ms >= GRAYS { 2 } else { 1 };
    // The logo turning in the renderer's window, a step each 30th of a second.
    let spin = if ms >= CARD { ((ms - CARD) / 33 + 1) as u64 } else { 0 };
    spin << 23 | 1 << 30 | (windows as u64) << 20 | video << 16 | (listed(ms) as u64) << 8 | logged(ms) as u64
}

/// The X, `ms` into it, at the screen's size, the clock saying `now`.
pub(super) fn draw(c: &mut Canvas, logo: &[Option<[u8; 3]>], ms: i64, now: &SYSTEMTIME) {
    if ms < BARE {
        bare(c);
        return;
    }
    let up = ms - BARE;
    sky(c);
    let at = layout(c.w, c.h, now);
    if up >= MAPS[0] {
        let inside = window(c, at.video, "video0", at.titled);
        if ms >= CARD {
            card(c, inside, logo, ms - CARD);
        } else if ms >= GRAYS {
            grays(c, inside);
        } else {
            bars(c, inside);
        }
    }
    if up >= MAPS[1] {
        let inside = window(c, at.left, "xterm", at.titled);
        term(c, inside, &PACKAGES[..listed(ms)]);
    }
    if up >= MAPS[2] {
        let inside = window(c, at.right, "xterm", at.titled);
        let lines: Vec<&str> = LOG[..logged(ms)].iter().map(|(_, line)| *line).collect();
        term(c, inside, &lines);
    }
    if up >= MAPS[3]
        && let Some(((x, y, w, h), line)) = &at.clock
    {
        rect(c, *x, *y, *w, *h, BLACK);
        rect(c, x + 1, y + 1, w - 2, h - 2, WHITE);
        letters(c, line, x + 2, y + 2, x + w - 1, INK);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn when() -> SYSTEMTIME {
        SYSTEMTIME { wYear: 2025, wMonth: 12, wDayOfWeek: 3, wDay: 10, wHour: 0, wMinute: 5, wSecond: 40, wMilliseconds: 0 }
    }

    fn shot(w: usize, h: usize, ms: i64) -> Vec<u8> {
        let mut px = vec![0u8; w * h * 4];
        draw(&mut Canvas { w, h, px: &mut px }, &super::super::logo(), ms, &when());
        px
    }

    fn at(px: &[u8], w: usize, x: usize, y: usize) -> [u8; 3] {
        let i = (y * w + x) * 4;
        [px[i + 2], px[i + 1], px[i]]
    }

    #[test]
    fn the_weave_and_the_cursor_are_xs_own_bits() {
        // MakeRootTile's _back_lsb, and the cursor font's X_cursor and X_cursor_mask, as their sources have them.
        assert_eq!(BACK_LSB, [0x88, 0x22, 0x44, 0x11]);
        assert_eq!((X_CURSOR[0], X_CURSOR[6], X_CURSOR[13]), (0xe01d, 0x0fc0, 0xe01c));
        assert_eq!((X_CURSOR_MASK[0], X_CURSOR_MASK[3], X_CURSOR_MASK[7], X_CURSOR_MASK[15]), (0xf00f, 0xfe7f, 0x0ff0, 0xf00f));
        // The X is inside its mask, a pixel in all round.
        for (r, row) in X_CURSOR.iter().enumerate() {
            let glyph = u32::from(row & 0xfffc) >> 1;
            assert_eq!(glyph & !u32::from(X_CURSOR_MASK[r + 1]), 0, "row {r}");
        }
        // One white pixel in four, on the diagonal weave: 3, 1, 2, 0 across its four rows.
        let whites: Vec<usize> = (0..4).map(|y| (0..8).filter(|x| woven(*x, y)).map(|x| x % 4).next().unwrap_or(9)).collect();
        assert_eq!(whites, [3, 1, 2, 0]);
        assert_eq!((0..8).filter(|x| woven(*x, 0)).count(), 2, "twice in a byte's eight");
    }

    #[test]
    fn the_bare_x_is_woven_a_pixel_to_a_pixel_with_its_cursor_in_the_middle() {
        for (w, h) in [(64, 48), (85, 48), (170, 96)] {
            let px = shot(w, h, 100);
            // Away from the cursor, every pixel is the weave's, at the screen's own pixels.
            for (x, y) in [(0, 0), (3, 0), (1, 1), (2, 2), (0, 3), (5, 6), (w - 1, h - 1)] {
                assert_eq!(at(&px, w, x, y), if woven(x, y) { WHITE } else { BLACK }, "{w}x{h} at {x},{y}");
            }
            // The hot spot, in the middle of the X, is black; the mask's corner, white; a pixel past the mask, the weave.
            let (hx, hy) = (w / 2, h / 2);
            assert_eq!(at(&px, w, hx, hy), BLACK);
            assert_eq!(at(&px, w, hx - 7, hy - 7), WHITE, "the mask's top left");
            assert_eq!(at(&px, w, hx - 6, hy - 6), BLACK, "the X's top left");
            assert_eq!(at(&px, w, hx, hy - 7), if woven(hx, hy - 7) { WHITE } else { BLACK }, "the notch at the top of the mask");
        }
    }

    #[test]
    fn then_the_desktop_with_bars_and_then_the_card() {
        for (w, h) in [(64, 48), (85, 48), (170, 96)] {
            let bars = shot(w, h, BARE + 1500);
            let l = layout(w, h, &when());
            let (vx, vy) = (l.video.0 + l.video.2 / 14 + 1, l.video.1 + l.video.3 / 2);
            assert_eq!(at(&bars, w, vx, vy), [191, 191, 191], "{w}x{h}: the bars' first");
            let card = shot(w, h, CARD + 100);
            assert_eq!(at(&card, w, vx, l.video.1 + l.video.3 - 2), BAND, "{w}x{h}: the card's strip");
            assert!(l.clock.is_some(), "{w}x{h}: a clock");
        }
        // The big one has the whole date on its clock, as date has it.
        let l = layout(170, 96, &when());
        assert!(l.clock.is_some_and(|(_, line)| line == "Dec 10 00:05:40"));
        assert_eq!(clock_lines(&when())[0], "Wed Dec 10 00:05:40 2025");
    }

    #[test]
    fn the_logs_come_out_in_order_and_renderd_after_the_desktop() {
        assert!(LOG.windows(2).all(|w| w[0].0 < w[1].0));
        assert!(LOG.iter().all(|(_, line)| line.is_ascii()) && PACKAGES.iter().all(|line| line.is_ascii()));
        let renderd = LOG.iter().position(|(_, line)| line.contains("renderd")).unwrap_or(0);
        assert_eq!(LOG[renderd].0, BARE + DESK);
        assert!(LOG.iter().any(|(_, line)| line.contains("creating viewport ('Cc'")));
        assert!(LOG.iter().any(|(_, line)| line.contains("Exception exceptions.TypeError: 'NoneType' object is not callable")));
        assert!(LOG.last().is_some_and(|(at, _)| *at < LONG));
        assert!(listed(LONG) > 30 && listed(BARE) == 0);
        // Every letter the logs use is one the TVs have.
        for line in LOG.iter().map(|(_, l)| *l).chain(PACKAGES).chain(CARD_LINES) {
            for ch in line.chars().filter(|c| *c != ' ') {
                assert_ne!(glyph(ch.to_ascii_uppercase()), [0; 5], "{ch} in {line}");
            }
        }
    }

    #[test]
    fn it_holds_still_between_what_moves() {
        assert_eq!(state(10), state(BARE - 1), "the bare X is one picture");
        assert_ne!(state(BARE - 1), state(BARE + MAPS[0]));
        assert_ne!(state(GRAYS - 1), state(GRAYS));
        assert_ne!(state(CARD - 1), state(CARD));
    }
}
