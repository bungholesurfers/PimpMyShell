//! The PimpStar's X on the pop-out: the same desktop as the set's (xdesk.rs), coming up at the same moments (its `MAPS`, `GRAYS`,
//! `CARD`, `listed` and `logged`), drawn as an X server drew it on the box's 640 by 480 screen: twm's windows, each with its title bar, its two
//! buttons and its name, the focused one's bar striped; the video out top left; xclock and xload top right; and the two xterms
//! along the bottom in a fixed font (fixed.rs) that can be read, the packages going by on the left and the daemons' log on the
//! right. The windows are inside what's action safe (safe.rs); the sky behind them runs to the edges. Once the renderer's up, its
//! window shows the box's card with the logo turning, as it goes on doing full screen after the blue.
//!
//! The bare X before it is the set's own, a pixel to a pixel at any size (xdesk's `bare`); so is the sky, made once while the
//! X is up and kept till it isn't.

use windows::Win32::Foundation::SYSTEMTIME;

use super::fixed::FIXED;
use super::logo::{self, Logo};
use super::pic::{Pic, Rect, Rgb};
use super::xdesk::{self, BARE, CARD, GRAYS, LOG, MAPS, PACKAGES};

const BLACK: Rgb = [0, 0, 0];
const WHITE: Rgb = [255, 255, 255];
const INK: Rgb = [0, 0, 0];

/// Each window's place, as twm put it: its outside, border and title bar and all.
const VIDEO: Rect = Rect::new(40, 28, 324, 263);
const CLOCK: Rect = Rect::new(448, 28, 156, 42);
const LOAD: Rect = Rect::new(448, 80, 156, 143);
const LEFT: Rect = Rect::new(40, 300, 188, 152);
const RIGHT: Rect = Rect::new(236, 300, 368, 152);
// Every window inside what's action safe.
const _: () = {
    let safe = super::safe::action(super::FEED_W, super::FEED_H);
    assert!(safe.holds(VIDEO) && safe.holds(CLOCK) && safe.holds(LOAD) && safe.holds(LEFT) && safe.holds(RIGHT));
};
/// A window's border, and its title bar's height.
const BORDER: usize = 2;
const BAR: usize = 18;

/// What a window shows inside it: its outside, less its border and its title bar.
const fn inside(r: Rect) -> Rect {
    Rect::new(r.x + BORDER, r.y + BORDER + BAR + 1, r.w - 2 * BORDER, r.h - 2 * BORDER - BAR - 1)
}

/// What's on the desktop `ms` into the X, as a number, to tell whether it's changed: xdesk's, and the clock's second.
pub(super) fn state(ms: i64, now: &SYSTEMTIME) -> u64 {
    if ms < BARE {
        return 0;
    }
    xdesk::state(ms) ^ (u64::from(now.wSecond) << 40) ^ (u64::from(now.wMinute) << 46)
}

/// The sky behind the windows, at the feed's size: made once while the X is up.
pub(super) fn sky(w: usize, h: usize) -> Pic {
    let mut p = Pic::new(w, h);
    xdesk::sky(&mut p.canvas());
    p
}

/// The bare X, as the set's.
pub(super) fn bare(p: &mut Pic) {
    xdesk::bare(&mut p.canvas());
}

/// A window of twm's: its border, its title bar (iconify button, name, the stripes of the one with the focus, the resize button),
/// and a line under the bar.
fn window(p: &mut Pic, r: Rect, name: &str, focused: bool) {
    let (x, y, w, h) = (r.x as i32, r.y as i32, r.w as i32, r.h as i32);
    p.rect(x, y, w, h, BLACK);
    let (bx, by, bw) = (x + BORDER as i32, y + BORDER as i32, w - 2 * BORDER as i32);
    p.rect(bx, by, bw, BAR as i32, WHITE);
    p.rect(bx, by + BAR as i32, bw, 1, BLACK);
    // The iconify button, left: a box with a dot.
    p.frame(bx + 2, by + 2, 14, 14, INK);
    p.rect(bx + 7, by + 7, 4, 4, INK);
    // The name.
    let nx = bx + 22;
    FIXED.text(p, name, nx, by + 3, INK, true);
    let after = nx + (name.len() * FIXED.w) as i32 + 7;
    // The resize button, right: two boxes, one in the corner of the other.
    let rx = bx + bw - 16;
    p.frame(rx, by + 2, 14, 14, INK);
    p.frame(rx, by + 2, 9, 9, INK);
    if focused {
        for line in (by + 4..by + 15).step_by(2) {
            p.rect(after, line, rx - 6 - after, 1, INK);
        }
    }
}

/// An xterm's inside, black on white, with `lines` in it, each wrapped at its width as xterm wraps them, and the last that fit
/// showing; its block cursor after the last, if it's waiting for a command.
fn term(p: &mut Pic, r: Rect, lines: &[&str], cursor: bool) {
    p.rect(r.x as i32, r.y as i32, r.w as i32, r.h as i32, WHITE);
    let (cols, rows) = ((r.w - 4) / FIXED.w, (r.h - 2) / FIXED.h);
    let mut shown: Vec<String> = Vec::new();
    for line in lines.iter().rev() {
        let chars: Vec<char> = line.chars().collect();
        let pieces: Vec<String> = if chars.is_empty() { vec![String::new()] } else { chars.chunks(cols).map(|c| c.iter().collect()).collect() };
        for piece in pieces.into_iter().rev() {
            shown.push(piece);
        }
        if shown.len() >= rows {
            break;
        }
    }
    shown.truncate(rows);
    let n = shown.len();
    for (row, piece) in shown.iter().rev().enumerate() {
        let (x, y) = (r.x as i32 + 2, r.y as i32 + 1 + (row * FIXED.h) as i32);
        FIXED.text(p, piece, x, y, INK, false);
        if cursor && row + 1 == n {
            let at = x + (piece.chars().count() * FIXED.w) as i32 + FIXED.w as i32;
            p.rect(at, y, FIXED.w as i32, FIXED.h as i32, INK);
        }
    }
}

/// xload's picture of the box's load: rising as its daemons start, and the renderer's, `ms` into the X.
fn load(p: &mut Pic, r: Rect, ms: i64) {
    p.rect(r.x as i32, r.y as i32, r.w as i32, r.h as i32, WHITE);
    FIXED.text(p, "pimpstar", r.x as i32 + 3, r.y as i32 + 2, INK, false);
    let top = r.y as i32 + 16;
    let tall = r.h as i32 - 18;
    // Its scale, a line for each whole of load.
    for k in 1..3 {
        p.rect(r.x as i32, top + tall - tall * k / 3, r.w as i32, 1, INK);
    }
    // A sample every so often, newest on the right, the load climbing as more is started.
    let samples = (((ms - BARE) / 90).max(0) as usize).min(r.w);
    for i in 0..samples {
        let at = (i as i64 * 90) + BARE;
        let busy = (super::hash2(0x10ad, i as u32) % 40) as f32 / 100.0;
        let level = 0.25 + 1.6 * ((at - BARE) as f32 / 6000.0).min(1.0) + busy;
        let hgt = ((level / 3.0) * tall as f32).min(tall as f32) as i32;
        p.rect(r.x as i32 + i as i32, top + tall - hgt, 1, hgt, INK);
    }
}

/// The desktop, `ms` into the X (past its bare start), on `p`, over `sky`, the clock saying `now`.
pub(super) fn draw(p: &mut Pic, sky: &Pic, logo: &Logo, ms: i64, now: &SYSTEMTIME) {
    p.put(sky, 0, 0);
    let up = ms - BARE;
    if up >= MAPS[0] {
        window(p, VIDEO, "video0", false);
        let v = inside(VIDEO);
        let canvas_rect = (v.x, v.y, v.w, v.h);
        if ms >= CARD {
            // The renderer's begun the program's boot: its logo turning, which goes on full screen after the blue.
            logo::boot(p, v, logo, ms - CARD, true);
        } else if ms >= GRAYS {
            xdesk::grays(&mut p.canvas(), canvas_rect);
        } else {
            xdesk::bars(&mut p.canvas(), canvas_rect);
        }
    }
    if up >= MAPS[1] {
        window(p, LEFT, "xterm", false);
        let listed = xdesk::listed(ms);
        term(p, inside(LEFT), &PACKAGES[..listed], listed == PACKAGES.len());
    }
    if up >= MAPS[2] {
        window(p, RIGHT, "xterm", true);
        let lines: Vec<&str> = LOG[..xdesk::logged(ms)].iter().map(|(_, line)| *line).collect();
        term(p, inside(RIGHT), &lines, false);
    }
    if up >= MAPS[3] {
        window(p, CLOCK, "xclock", false);
        let c = inside(CLOCK);
        p.rect(c.x as i32, c.y as i32, c.w as i32, c.h as i32, WHITE);
        let line = &xdesk::clock_lines(now)[0];
        let x = c.x as i32 + (c.w as i32 - (line.len() * FIXED.w) as i32) / 2;
        FIXED.text(p, line, x, c.y as i32 + (c.h as i32 - FIXED.h as i32) / 2, INK, false);
        window(p, LOAD, "xload", false);
        load(p, inside(LOAD), ms);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_windows_are_inside_action_safe_and_the_xterms_have_room_to_read() {
        let safe = super::super::safe::action(super::super::FEED_W, super::super::FEED_H);
        for r in [VIDEO, CLOCK, LOAD, LEFT, RIGHT] {
            assert!(safe.holds(r), "{r:?}");
        }
        // The video window's inside is the screen's own shape, half its size.
        assert_eq!((inside(VIDEO).w, inside(VIDEO).h), (super::super::FEED_W / 2, super::super::FEED_H / 2));
        // The packages' names fit the left xterm's width; the log's lines take two rows of the right one at most.
        let cols = |r: Rect| (inside(r).w - 4) / FIXED.w;
        assert!(PACKAGES.iter().all(|p| p.len() <= cols(LEFT)), "{}", cols(LEFT));
        assert!(LOG.iter().filter(|(_, l)| !l.starts_with("Exception")).all(|(_, l)| l.len() <= 2 * cols(RIGHT)));
        assert!(xdesk::clock_lines(&SYSTEMTIME::default())[0].len() * FIXED.w <= inside(CLOCK).w);
    }
}
