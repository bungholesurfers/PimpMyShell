//! Channel 5, the PimpCast: local weather around the clock, as Weatherscan had it, in a space this small only by
//! impression. It boots first, a logo tumbling on a gray screen over a band of the box's details, as the real thing did (at
//! the same rates, on the same three axes), and then shows the forecast, which is always the same. 42 seconds into a run of it,
//! the PC inside the box may crash and boot again, POST, PimpBSD, X and all (xdesk.rs), and the set rolls the picture back in: the
//! program's logo already turning in its renderer's window in the X, and going on turning, the same run of it, through the blue
//! screen and the roll into its boot full screen (`SPUN`). It's one box
//! for every set, crashing now and then rather than every time: the first is due at once, so it's seen the first time anybody
//! stays for it, and each one after waits a little longer than the one before, a minute more each time up to 5.9 (five nines,
//! if you squint). It goes on by the wall clock whether anybody's watching or not (`Crashes`): a set tuned in shows wherever it's
//! got to, the forecast, a crash or the boot after one, every set showing it crashes at the same moment, and the logo's boot
//! plays only when the box really reboots.
//!
//! Or it crashes when it's asked to: THC's card beside the remote (the TAP's motif.rs, an X client of the box's in Motif's look)
//! has a key that does it, FLIP BITS IN and a part of the box where flipped bits would do what the crash shows, a part for each
//! time the box is up (`blank`). Pressed while the box is up, every set showing it goes down at once, the same crash as one that's
//! due, and the next that's due waits as it does after any (`Crashes::ask`); booting or crashing already, it can't be pressed.
//!
//! Drawn at 64 by 48, whatever size the screen is, and scaled up: its letters are three pixels wide. The crash is drawn at
//! the screen's own size, as its console's lines are far finer than that.
//!
//! The forecast is the real weather where you are once the settings have a place (`weather::latest`): what it's like now, the
//! icon for it, today's high and low, and the weather service's bulletins along the crawl, in their colors. Until then it's
//! always the same, as it always was. The headline says what's coming either way: IT GON RAIN!, mostly. The crawl's items (the cable
//! company's ads, the hood's news, THC's own) are shuffled anew each pass round, the bulletins alone and in their order while there
//! are any, and come in at the same moments on the set and its feed (crawl.rs).
//!
//! With the remote up on a set showing it, the box's whole programme plays in the card beside it, the Media Pimper, as a viewer's
//! tuner card captured it (feed.rs draws the box's 640 by 480 screen; crate::feed sends it and captures it): drawn only while
//! it's open, on the feeds' thread, from the moments the set gives it (`moment`), and presented straight to the taskbar like the
//! set's own picture. It's the same box,
//! in step with the set's at every moment: it shows whatever phase the set's box is in (`PimpCast::last`, which only the set
//! works out), and whatever changes within one (the strip's words, the POST's lines, the kernel's, the X's windows) changes at
//! the same moment on both, as both read it from the same place here (`strip_at`, `post_shown`, `told`, xdesk's). Only how
//! it's drawn differs: the feed's, for its size, in letters that can be read.

use std::sync::{Arc, Mutex};

use crate::lang::thc_box;
use crate::tv::{Canvas, glyph, text_width};
use crate::weather::{Sky, Units, Weather};

mod bigdesk;
mod bitmap;
/// The cable company's logo on the feed.
mod cable;
mod console;
mod crawl;
mod feed;
pub(crate) use feed::day_here;
mod fixed;
mod icons;
mod logo;
mod vga;
mod xdesk;

// The feeds' kit, shared with P&D's (crate::feed), as this module's own for its parts here; and the box's screen's size, which
// its parts call the feed's.
use crate::feed::{SCREEN_H as FEED_H, SCREEN_W as FEED_W, pic, safe, sans};

const W: usize = 64;
const H: usize = 48;
const BOOT: i64 = 3000;
/// The forecast only has rain and a crawl to move: this often is plenty.
const STEP: i64 = 66;
/// How fast the logo turns about each axis, in radians a millisecond.
const TURNS: [f32; 3] = [-0.9 / 1900.0, 0.8 / 1900.0, -0.7 / 1900.0];
/// The channel the forecast's on, as its strip says it: its initials, held for `NAME_HOLDS` ms, and then all of its name going by
/// once, right to left, a pixel every `NAME_STEP` ms; and round again. Its first `STRUCK` letters are struck out: it was THE
/// HUSTLE CHANNEL until somebody corrected it.
const INITIALS: &str = "THC";
const NAME: &str = "THE DA HUSTLE CHANNEL";
const STRUCK: usize = 3;
const NAME_HOLDS: i64 = 4000;
const NAME_STEP: i64 = 55;
/// What's struck out is paler than the rest, and the line through it is red.
const PALE: [u8; 3] = [150, 176, 226];
const STRIKE: [u8; 3] = [240, 64, 56];

const GRAY: [u8; 3] = [216, 216, 216];
const BAND: [u8; 3] = [16, 16, 16];
const AMBER: [u8; 3] = [255, 204, 0];
const NAVY: [u8; 3] = [8, 16, 96];
const STRIP: [u8; 3] = [48, 84, 168];
const YELLOW: [u8; 3] = [232, 216, 112];
const INK: [u8; 3] = [16, 16, 24];
const WHITE: [u8; 3] = [255, 255, 255];
const LOGO_BLUE: [u8; 3] = [16, 80, 160];
const GOLD: [u8; 3] = [136, 116, 48];

/// The logo, flat: a star and the name, black and blue, with the rest clear.
const LOGO_W: usize = 44;
const LOGO_H: usize = 11;

fn logo() -> Vec<Option<[u8; 3]>> {
    let mut px = vec![None; LOGO_W * LOGO_H];
    // A four-pointed star.
    for y in 0..LOGO_H as i32 {
        for x in 0..LOGO_H as i32 {
            let (dx, dy) = ((x - 5).abs(), (y - 5).abs());
            if dx * dy <= 1 && dx + dy <= 5 {
                px[y as usize * LOGO_W + x as usize] = Some(LOGO_BLUE);
            }
        }
    }
    for (i, c) in "PIMPSTAR".chars().enumerate() {
        for (ry, row) in glyph(c).iter().enumerate() {
            for rx in 0..3 {
                if row & (4 >> rx) != 0 {
                    let (x, y) = (12 + i * 4 + rx, 3 + ry);
                    px[y * LOGO_W + x] = Some(if i < 4 { [0, 0, 0] } else { LOGO_BLUE });
                }
            }
        }
    }
    px
}

fn mix(a: [u8; 3], b: [u8; 3], k: f32) -> [u8; 3] {
    std::array::from_fn(|i| (f32::from(a[i]) + (f32::from(b[i]) - f32::from(a[i])) * k) as u8)
}

fn rect(c: &mut Canvas, x: usize, y: usize, w: usize, h: usize, color: [u8; 3]) {
    for py in y..y + h {
        for px in x..x + w {
            c.set(px, py, color);
        }
    }
}

/// The three turns, as what they do to the logo's plane on the screen: Z, then Y, then X, seen from straight ahead.
fn turned(ms: f32) -> [f32; 4] {
    let (x, y, z) = (TURNS[0] * ms, TURNS[1] * ms, TURNS[2] * ms);
    let (sx, cx, sy, cy, sz, cz) = (x.sin(), x.cos(), y.sin(), y.cos(), z.sin(), z.cos());
    [cz * cy, cz * sy * sx - sz * cx, sz * cy, sz * sy * sx + cz * cx]
}

fn boot(c: &mut Canvas, shape: &[Option<[u8; 3]>], ms: i64) {
    rect(c, 0, 0, W, 36, GRAY);
    let [a, b, d, e] = turned(ms as f32);
    let det = a * e - b * d;
    if det.abs() > 0.02 {
        let (cx, cy) = (32.0, 18.0);
        for y in 0..36 {
            for x in 0..W {
                // Four looks a pixel, for its edges.
                let mut seen = [0f32; 3];
                let mut hits = 0;
                for (ox, oy) in [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)] {
                    let (px, py) = (x as f32 + ox - cx, y as f32 + oy - cy);
                    let (u, v) = ((e * px - b * py) / det + LOGO_W as f32 / 2.0, (a * py - d * px) / det + LOGO_H as f32 / 2.0);
                    if u >= 0.0 && v >= 0.0 && (u as usize) < LOGO_W && (v as usize) < LOGO_H
                        && let Some(color) = shape[v as usize * LOGO_W + u as usize]
                    {
                        hits += 1;
                        for i in 0..3 {
                            seen[i] += f32::from(color[i]);
                        }
                    }
                }
                if hits > 0 {
                    let color = seen.map(|v| (v / hits as f32) as u8);
                    c.set(x, y, mix(GRAY, color, hits as f32 / 4.0));
                }
            }
        }
    }
    rect(c, 0, 36, W, 12, BAND);
    c.text("HEADEND 069", 2, 37, 1, AMBER, false);
    c.text("UPTOWN CABLE", 2, 43, 1, AMBER, false);
    rect(c, 53, 37, 9, 9, [0, 40, 150]);
    c.text("P", 56, 39, 1, WHITE, false);
}

/// The logo turned as it is `ms` into its tumble, `k` pixels to a dot of it, in the middle of (`x0`, `y0`, `w`, `h`) and only in
/// it, over the gray that's there (`back`): four looks a pixel, as the boot's. The renderer's window in the X shows it so (xdesk's
/// `card`), as small as the window is.
fn tumble(c: &mut Canvas, shape: &[Option<[u8; 3]>], (x0, y0, w, h): (usize, usize, usize, usize), k: f32, back: [u8; 3], ms: i64) {
    let [a, b, d, e] = turned(ms as f32);
    let det = a * e - b * d;
    if det.abs() <= 0.02 || k <= 0.0 {
        return;
    }
    let (cx, cy) = (x0 as f32 + w as f32 / 2.0, y0 as f32 + h as f32 / 2.0);
    for y in y0..y0 + h {
        for x in x0..x0 + w {
            let mut seen = [0f32; 3];
            let mut hits = 0;
            for (ox, oy) in [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)] {
                let (px, py) = ((x as f32 + ox - cx) / k, (y as f32 + oy - cy) / k);
                let (u, v) = ((e * px - b * py) / det + LOGO_W as f32 / 2.0, (a * py - d * px) / det + LOGO_H as f32 / 2.0);
                if u >= 0.0 && v >= 0.0 && (u as usize) < LOGO_W && (v as usize) < LOGO_H
                    && let Some(color) = shape[v as usize * LOGO_W + u as usize]
                {
                    hits += 1;
                    for i in 0..3 {
                        seen[i] += f32::from(color[i]);
                    }
                }
            }
            if hits > 0 {
                let color = seen.map(|v| (v / hits as f32) as u8);
                c.set(x, y, mix(back, color, hits as f32 / 4.0));
            }
        }
    }
}

fn sky(c: &mut Canvas) {
    for y in 0..H {
        let color = mix([60, 104, 180], [132, 170, 226], y as f32 / H as f32);
        rect(c, 0, y, W, 1, color);
    }
}

/// How long the strip's turn is, in ms: its initials held, and its name all the way across and off.
fn name_turn() -> i64 {
    NAME_HOLDS + (W + text_width(NAME, 1)) as i64 * NAME_STEP
}

/// What the strip says `ms` into the forecast, which the feed's plate says too: the channel's initials, held; or its name going
/// by, so many steps of `steps` across (a step a pixel of the set's, one every `NAME_STEP`), its left side just in from the right
/// side at the first, and its own width off the left at the last.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Strip {
    Initials,
    Name { step: i64, steps: i64 },
}

fn strip_at(ms: i64) -> Strip {
    let t = ms.rem_euclid(name_turn());
    if t < NAME_HOLDS {
        return Strip::Initials;
    }
    Strip::Name { step: (t - NAME_HOLDS) / NAME_STEP, steps: (W + text_width(NAME, 1)) as i64 }
}

/// The strip along the top, the screen's whole width, `ms` into the forecast: the channel's initials, in the middle; and then
/// its name going by, which is longer than the screen (21 letters, where 16 fit), the letters that were struck out with a line
/// through them.
fn strip(c: &mut Canvas, ms: i64) {
    rect(c, 0, 0, W, 6, STRIP);
    let Strip::Name { step, .. } = strip_at(ms) else {
        c.text(INITIALS, (W - text_width(INITIALS, 1)) / 2, 1, 1, WHITE, false);
        return;
    };
    // Where the name's left side is: off the right side at first, and its own width off the left at the last.
    let x0 = W as i64 - step;
    let mut dot = |x: i64, y: usize, color: [u8; 3]| {
        if (0..W as i64).contains(&x) {
            c.set(x as usize, y, color);
        }
    };
    for (i, ch) in NAME.chars().enumerate() {
        for (ry, row) in glyph(ch).iter().enumerate() {
            for rx in 0..3 {
                if row & (4 >> rx) != 0 {
                    dot(x0 + (i * 4 + rx) as i64, 1 + ry, if i < STRUCK { PALE } else { WHITE });
                }
            }
        }
    }
    // The line, through the letters' middles, a pixel past them each side.
    for x in -1..=(STRUCK * 4 - 1) as i64 {
        dot(x0 + x, 3, STRIKE);
    }
}

/// The forecast's headline letters: bold, nine dots tall with strokes two wide, each as wide as it needs. The TVs' own letters
/// (three by five) made twice as big blur G, N and R into each other at a set's size; these keep them apart, and stay as
/// hard-edged as the rest of the picture.
const HEADLINE: [(char, [&str; 9]); 19] = [
    ('I', ["##", "##", "##", "##", "##", "##", "##", "##", "##"]),
    ('T', ["######", "######", "..##..", "..##..", "..##..", "..##..", "..##..", "..##..", "..##.."]),
    ('G', [".####.", "##..##", "##....", "##....", "##.###", "##..##", "##..##", "##..##", ".####."]),
    ('O', [".####.", "##..##", "##..##", "##..##", "##..##", "##..##", "##..##", "##..##", ".####."]),
    ('N', ["##...##", "###..##", "###..##", "####.##", "##.####", "##..###", "##..###", "##...##", "##...##"]),
    ('R', ["#####.", "##..##", "##..##", "##..##", "#####.", "####..", "##.##.", "##..##", "##..##"]),
    ('A', [".####.", "##..##", "##..##", "##..##", "######", "##..##", "##..##", "##..##", "##..##"]),
    ('!', ["##", "##", "##", "##", "##", "##", "..", "##", "##"]),
    // What else is coming, when it isn't rain (`coming`).
    ('S', [".#####", "##....", "##....", "##....", ".####.", "....##", "....##", "....##", "#####."]),
    ('W', ["##...##", "##...##", "##...##", "##...##", "##.#.##", "##.#.##", "#######", "###.###", "##...##"]),
    ('B', ["#####.", "##..##", "##..##", "##..##", "#####.", "##..##", "##..##", "##..##", "#####."]),
    ('M', ["##...##", "###.###", "#######", "##.#.##", "##...##", "##...##", "##...##", "##...##", "##...##"]),
    ('H', ["##..##", "##..##", "##..##", "##..##", "######", "##..##", "##..##", "##..##", "##..##"]),
    ('E', ["######", "##....", "##....", "##....", "#####.", "##....", "##....", "##....", "######"]),
    ('Y', ["##..##", "##..##", "##..##", ".####.", "..##..", "..##..", "..##..", "..##..", "..##.."]),
    ('F', ["######", "##....", "##....", "##....", "#####.", "##....", "##....", "##....", "##...."]),
    ('U', ["##..##", "##..##", "##..##", "##..##", "##..##", "##..##", "##..##", "##..##", ".####."]),
    ('C', [".####.", "##..##", "##....", "##....", "##....", "##....", "##....", "##..##", ".####."]),
    ('L', ["##....", "##....", "##....", "##....", "##....", "##....", "##....", "##....", "######"]),
];

/// The headline's second line: what's coming, by the sky the day has (or, without one, the sky now), and how hot it is. It's the
/// channel's catchphrase, as its own letters have it: IT GON RAIN!, and when it isn't going to, something else.
fn coming(w: &Weather) -> &'static str {
    let sky = w.daily.first().map(|d| d.sky).or(w.current.as_ref().map(|c| c.sky)).unwrap_or(Sky::Rain);
    let high = w.daily.first().map(|d| d.high).or(w.current.as_ref().map(|c| c.temp)).unwrap_or(69);
    let hot = match w.units {
        Units::Imperial => high >= 88,
        Units::Metric => high >= 31,
    };
    match sky {
        Sky::Snow | Sky::HeavySnow | Sky::SnowShowers | Sky::Sleet => "SNOW!",
        Sky::Thunder | Sky::ThunderHail => "BOOM!",
        Sky::Drizzle | Sky::Rain | Sky::HeavyRain | Sky::FreezingRain | Sky::Showers => "RAIN!",
        Sky::Fog => "FOG!",
        Sky::Cloudy => "GRAY!",
        _ if hot => "BURN!",
        Sky::PartlyCloudy => "CHILL!",
        Sky::Clear | Sky::MostlyClear => "SHINE!",
    }
}
/// A space between the headline's words.
const HEADLINE_SPACE: usize = 3;

/// How wide `text` is in the headline's letters, a dot between each two.
fn headline_width(text: &str) -> usize {
    let each = text.chars().map(|ch| HEADLINE.iter().find(|(c, _)| *c == ch).map_or(HEADLINE_SPACE, |(_, rows)| rows[0].len()));
    each.clone().sum::<usize>() + each.count().saturating_sub(1)
}

/// `text` in the headline's letters, white, across the middle of the forecast's panel (x 18 to 64), its top at `y`.
fn headline(c: &mut Canvas, text: &str, y: usize) {
    let mut x = 18 + (46 - headline_width(text).min(46)) / 2;
    for ch in text.chars() {
        let Some((_, rows)) = HEADLINE.iter().find(|(c, _)| *c == ch) else {
            x += HEADLINE_SPACE + 1;
            continue;
        };
        for (ry, row) in rows.iter().enumerate() {
            for (rx, dot) in row.bytes().enumerate() {
                if dot == b'#' {
                    c.set(x + rx, y + ry, WHITE);
                }
            }
        }
        x += rows[0].len() + 1;
    }
}

/// The little icon in the forecast's box of what it's like now, by the sky: a cloud with its rain falling, as it always had, or
/// its snow; a sun, a moon, a cloud or two, fog, and the bolt that flashes now and then out of a storm's cloud.
fn little_sky(c: &mut Canvas, ms: i64, sky: Sky, day: bool) {
    const CLOUD: [(usize, usize, usize); 4] = [(14, 13, 2), (13, 14, 4), (13, 15, 5), (13, 16, 5)];
    const SUN: [u8; 3] = [255, 214, 40];
    let cloud = |c: &mut Canvas, color: [u8; 3]| {
        for (x, y, w) in CLOUD {
            rect(c, x, y, w, 1, color);
        }
    };
    let fall = (ms / 130) as usize;
    let falling = |c: &mut Canvas, color: [u8; 3], long: usize| {
        for (i, x) in [15usize, 17, 16].into_iter().enumerate() {
            let y = 18 + (fall + i * 5) % 13;
            rect(c, x, y, 1, long, color);
        }
    };
    let sun_or_moon = |c: &mut Canvas, x: usize, y: usize| {
        if day {
            rect(c, x, y, 3, 3, SUN);
            for (dx, dy) in [(1, -2i32), (1, 4), (-2i32, 1), (4, 1)] {
                c.set((x as i32 + dx) as usize, (y as i32 + dy) as usize, SUN);
            }
        } else {
            for (dx, dy) in [(1, 0), (2, 0), (0, 1), (0, 2), (1, 3), (2, 3)] {
                c.set(x + dx, y + dy, [240, 236, 200]);
            }
        }
    };
    match sky {
        Sky::Clear => sun_or_moon(c, 14, 14),
        Sky::MostlyClear | Sky::PartlyCloudy => {
            sun_or_moon(c, 13, 12);
            for (x, y, w) in [(15usize, 15usize, 2usize), (14, 16, 4)] {
                rect(c, x, y, w, 1, WHITE);
            }
        }
        Sky::Cloudy => {
            rect(c, 15, 12, 3, 1, [176, 180, 190]);
            cloud(c, WHITE);
        }
        Sky::Fog => {
            for y in [13usize, 15, 17] {
                rect(c, 13 + (y / 2) % 2, y, 4, 1, [200, 204, 214]);
            }
        }
        Sky::Snow | Sky::HeavySnow | Sky::SnowShowers | Sky::Sleet => {
            cloud(c, WHITE);
            falling(c, WHITE, 1);
        }
        Sky::Thunder | Sky::ThunderHail => {
            cloud(c, [150, 154, 168]);
            falling(c, [60, 110, 200], 2);
            // The bolt: a flash, every couple of seconds.
            if ms % 2100 < 260 {
                for (x, y) in [(15, 17), (14, 18), (15, 18), (14, 19)] {
                    c.set(x, y, [255, 240, 60]);
                }
            }
        }
        Sky::Drizzle | Sky::Rain | Sky::HeavyRain | Sky::FreezingRain | Sky::Showers => {
            cloud(c, WHITE);
            falling(c, [60, 110, 200], 2);
        }
    }
}

/// The forecast, `ms` into it: THC's own, always the same, or the weather where you are (`w`), now, today and its bulletins; its
/// crawl's items (`crawl`, made for `w`) in the order the run's `deal` has them.
fn forecast(c: &mut Canvas, ms: i64, w: Option<&Weather>, (crawl, deal): (&crawl::Crawl, u32)) {
    sky(c);
    // Left: where, now, and the map.
    rect(c, 0, 6, 18, 6, YELLOW);
    c.text("HOOD", 1, 6, 1, INK, false);
    for y in 12..33 {
        rect(c, 0, y, 18, 1, mix([226, 234, 248], [132, 170, 226], (y - 12) as f32 / 21.0));
    }
    c.text("NOW", 1, 13, 1, INK, false);
    match w.and_then(|w| w.current.as_ref()) {
        Some(now) => {
            // Two figures fit at twice the size, as 69 always did; three (100, -12) at the size of the rest.
            let temp = now.temp.to_string();
            if text_width(&temp, 2) <= 15 {
                c.text(&temp, 0, 21, 2, INK, false);
            } else {
                c.text(&temp, 1, 24, 1, INK, false);
            }
            little_sky(c, ms, now.sky, now.day);
        }
        None => {
            c.text("69", 0, 21, 2, INK, false);
            little_sky(c, ms, Sky::Rain, true);
        }
    }
    rect(c, 0, 33, 18, 2, [40, 40, 44]);
    for y in 35..42 {
        for x in 0..18 {
            let land = x + (y - 35) * 2 < 15;
            c.set(x, y, if land { if (x + y) % 5 == 0 { [120, 124, 120] } else { [64, 84, 56] } } else { [20, 52, 136] });
        }
    }
    // Right: what's coming, and the day.
    rect(c, 18, 6, 46, 21, NAVY);
    for y in 0..4 {
        rect(c, 64 - (4 - y) * 2, 26 - y, (4 - y) * 2, 1, AMBER);
    }
    headline(c, "IT GON", 7);
    headline(c, w.map_or("RAIN!", coming), 17);
    rect(c, 18, 27, 46, 6, YELLOW);
    match w.and_then(|w| w.daily.first()) {
        Some(today) => {
            let long = format!("HI {} LO {}", today.high, today.low);
            let said = if text_width(&long, 1) <= 45 { long } else { format!("H{} L{}", today.high, today.low) };
            c.text(&said, 19, 28, 1, INK, false);
        }
        None => c.text("TODAY: WET", 19, 28, 1, INK, false),
    }
    for (i, tall) in [6usize, 5, 3].into_iter().enumerate() {
        let x = 19 + i * 15;
        rect(c, x, 33, 14, 9, [88, 132, 206]);
        rect(c, x, 39, 14, 3, GOLD);
        rect(c, x + 1, 35, 5, 2, WHITE);
        rect(c, x + 9, 41 - tall, 4, tall, [176, 176, 184]);
    }
    strip(c, ms);
    // The crawl: THC's own, shuffled (crawl.rs), or the weather service's bulletins, in their colors, while there are any.
    let (bar, ink) = w.and_then(|w| w.alerts.first()).map_or(([24, 24, 28], WHITE), bulletin_colors);
    rect(c, 0, 42, W, 6, bar);
    crawl.draw_set(c, deal, ms, 43, ink);
}

/// The crawl for `w` (None, THC's own forecast), made again only when the weather or the language changes.
fn crawl_for<'a>(kept: &'a mut Option<((usize, usize), crawl::Crawl)>, w: Option<&Arc<Weather>>) -> &'a crawl::Crawl {
    let key = (w.map_or(0, |w| Arc::as_ptr(w) as usize), crate::lang::current());
    if kept.as_ref().is_none_or(|(k, _)| *k != key) {
        *kept = Some((key, crawl::Crawl::new(w.map(|w| &**w))));
    }
    &kept.as_ref().expect("made just now").1
}

/// A bulletin's colors on the set's crawl: red for a warning, yellow for a watch (with dark letters), orange for the rest, as the
/// channels had them.
fn bulletin_colors(a: &crate::weather::Alert) -> ([u8; 3], [u8; 3]) {
    let event = a.event.to_ascii_lowercase();
    if event.contains("warning") || a.severity == "Extreme" {
        ([176, 20, 20], WHITE)
    } else if event.contains("watch") {
        ([232, 200, 40], INK)
    } else {
        ([214, 104, 0], WHITE)
    }
}

// Every so often the box underneath goes down, and what's seen is what its own screen would have shown: the picture going
// wrong as a framebuffer does, a PC's POST, PimpBSD booting, its X and the box's desktop coming up, the program's blue screen, and the picture rolling back in as
// the set finds the signal again.

/// How long the loop runs before it may crash, from the boot.
const CRASH: i64 = 42_000;
/// After each crash, how long till the box may crash again, in ms: longer each time, then this long for good.
const QUIET: [i64; 6] = [60_000, 120_000, 180_000, 240_000, 300_000, 354_000];

/// The box under every set: its one timeline, on the wall clock, which a set only looks at (leave
/// the channel and come back, and it's where it would have been, crashing or not; every set showing it goes down together, and
/// the Media Pimper's picture with them; the logo's boot only when the box really reboots). When this uptime's run began (its
/// boot; the box's first was up already when anything first looked, `born`); when the next crash is due; how many it's had; when
/// it last went down, and how far into its forecast that froze it. Crashes due while nobody looked happened all the same, and are
/// settled when somebody looks (`settle`). All in ms, on the box's clock.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Crashes {
    run: i64,
    next: i64,
    n: usize,
    went: Option<i64>,
    froze: i64,
    born: Option<i64>,
}

/// Where the box is at a moment (`Crashes::at`): what's on its screen; which of its uptimes the screen's of (in a crash, the one
/// that ended), for the crash key's blank; how far into its forecast the crash froze it; and the deal of the forecast's crawl
/// (the one frozen, in a crash).
#[derive(Clone, Copy, Debug)]
struct Seen {
    phase: Phase,
    uptime: usize,
    froze: i64,
    deal: u32,
}

/// The crawl's order for a run of the forecast that came on at `began` (ms, the box's clock): a hash of that second, the same on
/// every set and the card.
fn deal_of(began: i64) -> u32 {
    let at = began.div_euclid(1000);
    hash2(at as u32, (at >> 32) as u32 ^ 0x7c4a)
}

impl Crashes {
    const FIRST: Crashes = Crashes { run: 0, next: i64::MIN, n: 0, went: None, froze: 0, born: None };

    /// A box that's switched on at `at` and boots from the start, the logo square on: for trying it.
    #[cfg(test)]
    fn booted(at: i64) -> Crashes {
        Crashes { run: at, born: Some(at), ..Crashes::FIRST }
    }

    /// When the next crash is due: when the schedule says, and never before this run's 42 s.
    fn due(&self) -> i64 {
        self.next.max(self.run.saturating_add(CRASH))
    }

    /// Brings the box up to `now`: born now, if nothing's looked before, with its forecast already on; and every crash that was due
    /// since, had.
    fn settle(&mut self, now: i64) {
        if self.born.is_none() {
            self.born = Some(now);
            self.run = now - BOOT;
        }
        let quiet = QUIET[QUIET.len() - 1];
        loop {
            let due = self.due();
            if now < due {
                return;
            }
            // Past the schedule's last step every crash is as far from the one before: those that came and went unseen are only
            // counted.
            if self.n >= QUIET.len() {
                let skipped = (now - due) / (LOOP - CRASH + quiet);
                if skipped > 0 {
                    self.n += skipped as usize;
                    self.run += skipped * (LOOP - CRASH + quiet);
                    self.next += skipped * (LOOP - CRASH + quiet);
                    continue;
                }
            }
            self.went_down(due);
        }
    }

    /// It goes down at `now`: one more crash, the forecast frozen where it was, the next run after the crash's reboot, and the next
    /// that's due put off, after any crash the same.
    fn went_down(&mut self, now: i64) {
        self.froze = (now - self.run - BOOT).max(0);
        self.went = Some(now);
        self.run = now + (LOOP - CRASH);
        self.next = self.run.saturating_add(QUIET[self.n.min(QUIET.len() - 1)]);
        self.n += 1;
    }

    /// Where it is at `now` (`Seen`), the crashes due by then had.
    fn at(&mut self, now: i64) -> Seen {
        self.settle(now);
        if let Some(went) = self.went
            && now < self.run
        {
            let phase = phase(CRASH + (now - went).max(0));
            return Seen { phase, uptime: self.n - 1, froze: self.froze, deal: deal_of(went - self.froze) };
        }
        // Its first run was on before anybody looked (or, for trying it, boots from the start); a clock that's gone back finds it
        // where it began.
        let t = (now - self.run).max(if self.went.is_none() { self.born.map_or(0, |b| b - self.run) } else { 0 });
        // After a crash the logo goes on turning where the renderer had it (`SPUN`).
        let spun = if self.went.is_some() { RESUMED } else { 0 };
        let phase = if t < BOOT { Phase::Boot(t + spun) } else { Phase::Forecast(t - BOOT) };
        Seen { phase, uptime: self.n, froze: self.froze, deal: deal_of(self.run + BOOT) }
    }

    /// Whether it's down at `now`, or not up again yet: from its last crash through the program's own boot after it.
    fn down(&mut self, now: i64) -> bool {
        self.settle(now);
        self.went.is_some() && now < self.run + BOOT
    }

    /// Its crash key, pressed at `now`: it goes down now, unless it's down already. Whether it took. The sets showing it go down
    /// with it when they next look, as with a crash that's due.
    fn ask(&mut self, now: i64) -> bool {
        if self.down(now) {
            return false;
        }
        self.went_down(now);
        true
    }

    /// What its uptimes' blanks are picked from: when it first came up, which is the first time anything asked.
    fn seed(&mut self, now: i64) -> u32 {
        self.settle(now);
        let born = self.born.unwrap_or(now) as u64;
        hash((born ^ born >> 32) as u32)
    }
}

/// The box, one for every set. (A test's sets each have one of their own thread's, so that tests running side by side, each on a
/// clock of its own, don't share one.)
#[cfg(not(test))]
static CRASHES: Mutex<Crashes> = Mutex::new(Crashes::FIRST);
#[cfg(test)]
thread_local! {
    static CRASHES: Mutex<Crashes> = const { Mutex::new(Crashes::FIRST) };
}

/// Does `f` to the box every set shares.
fn shared_box<T>(f: impl FnOnce(&mut Crashes) -> T) -> Option<T> {
    #[cfg(not(test))]
    return CRASHES.lock().ok().map(|mut c| f(&mut c));
    #[cfg(test)]
    return CRASHES.with(|c| c.lock().ok().map(|mut c| f(&mut c)));
}

/// The box's name, as its boot says it (console.rs's `Setting hostname`): what THC's card says is up or down.
const HOST: &str = "pimpstar.thehood";

/// What fills in the crash key's FLIP BITS IN: the parts of the box where flipped bits would do what the crash shows, the picture
/// going wrong and then the whole box stopping, for certain: each one's reason is beside it. Only those: flipped bits in the
/// display controller's registers or in X's mode would spoil the picture and leave the box running, and the processor's memory
/// types are too far-fetched to say. On this box: an AGP card (drm0, with its own memory), a 440BX-like chipset (agp0), PimpBSD 5.4
/// and X.Org 6.8.2 (console.rs's boot says so).
const WHERES: [thc_box::Id; 3] = [
    // The card's command ring: the blit that puts renderd's frame on the screen at the wrong pitch, then at 16 bits a pixel into
    // the 32 (half the frame packed, the rest as it was), then a command the engine can't do: it hangs, the scan-out starves and
    // repeats a line, and the box with it.
    thc_box::WHERE_RING_BUFFER,
    // The AGP aperture's remap table, in RAM: the card fetches its commands and pictures from the wrong pages, blits nonsense,
    // and its DMA locks the bus.
    thc_box::WHERE_GART,
    // The kernel's map of the card's memory into X: X's writes to the frame go somewhere else in RAM (the frame holds), over X's
    // own mode and registers (the pitch, the depth), then over the kernel's: a page fault, panic, reboot.
    thc_box::WHERE_PAGE_TABLES,
];

/// The order the blanks come round in, the `round`th time they do, from the box's `seed`: all of them, shuffled by hashes.
fn deck(seed: u32, round: usize) -> [usize; WHERES.len()] {
    let mut d: [usize; WHERES.len()] = std::array::from_fn(|i| i);
    for i in (1..d.len()).rev() {
        let j = hash2(seed ^ 0xb17f_11b5, (round * d.len() + i) as u32) as usize % (i + 1);
        d.swap(i, j);
    }
    d
}

/// The blank for the box's `uptime`th time up (0, its first; one more after each crash), from its `seed`: they come round a deck
/// at a time, every one in each, so all of them do; and never the same twice running: a deck that would begin with the one the
/// last ended with begins with its second instead.
fn blank(seed: u32, uptime: usize) -> usize {
    let n = WHERES.len();
    let (round, at) = (uptime / n, uptime % n);
    let mut d = deck(seed, round);
    if round > 0 && d[0] == deck(seed, round - 1)[n - 1] {
        d.swap(0, 1);
    }
    d[at]
}
const GLITCH: i64 = 3000;
const DARK: i64 = 1000;
const POST: i64 = 3600;
const UNIX: i64 = 3600;
/// The X: bare, then the desktop, then the renderer (xdesk.rs).
const XORG: i64 = xdesk::LONG;
const BLUE: i64 = 1000;
const ROLL: i64 = 450;
/// How far into its tumble the program's logo is when the X goes blue: it starts in the renderer's window as the window shows the
/// box's card (xdesk's `CARD`), and goes on turning through the blue screen and the roll into the boot full screen, one run of it
/// (`Crashes::at`). The box's first run was up before anybody looked; only a box of a test's boots from the logo's start.
const SPUN: i64 = XORG - xdesk::CARD;
/// How far into it the boot after a crash begins.
const RESUMED: i64 = SPUN + BLUE + ROLL;
const LOOP: i64 = CRASH + GLITCH + DARK + POST + UNIX + XORG + BLUE + ROLL;

/// In the glitch: the frame holds, then the card reads it with the wrong pitch, then as two of its 16-bit pixels to one of
/// its own, then the scan-out sticks on a line.
const FROZEN: i64 = 900;
const PITCHED: i64 = 1300;
const PACKED: i64 = 1700;
const STUCK: i64 = 2600;

/// In the boot: the loader's lines, its menu, and the kernel's.
const MENU: i64 = 700;
const KERNEL: i64 = 1300;
/// How many of the kernel's lines are its own, in white, before rc's start, in gray.
const PROBES: u32 = 56;

const VGA_GRAY: [u8; 3] = [170, 170, 170];
const VGA_WHITE: [u8; 3] = [255, 255, 255];
const VGA_CYAN: [u8; 3] = [85, 255, 255];
const VGA_YELLOW: [u8; 3] = [255, 255, 85];
const VGA_BLUE: [u8; 3] = [85, 85, 255];
const VGA_RED: [u8; 3] = [170, 0, 0];
const VGA_MAGENTA: [u8; 3] = [170, 0, 170];
const VGA_PINK: [u8; 3] = [255, 85, 255];
const VGA_LIGHT_RED: [u8; 3] = [255, 85, 85];
const BLUE_SCREEN: [u8; 3] = [8, 36, 148];
const BLACK: [u8; 3] = [0, 0, 0];

/// A number from a number, the same every time: what the boot's irregular in.
fn hash(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^ (x >> 16)
}

fn hash2(a: u32, b: u32) -> u32 {
    hash(a.wrapping_mul(0x9e37_79b9) ^ hash(b))
}

/// What the screen shows at `t` into the loop. The boot's ms are how far into its tumble the logo is, which after a crash began
/// in the X (`SPUN`).
#[derive(Clone, Copy, PartialEq, Debug)]
enum Phase {
    Boot(i64),
    Forecast(i64),
    Glitch(i64),
    Dark(i64),
    Post(i64),
    Unix(i64),
    X(i64),
    Blue(i64),
    Roll(i64),
}

fn phase(t: i64) -> Phase {
    let mut t = t.rem_euclid(LOOP);
    let phases = [Phase::Boot, Phase::Forecast, Phase::Glitch, Phase::Dark, Phase::Post, Phase::Unix, Phase::X, Phase::Blue];
    for (long, phase) in [BOOT, CRASH - BOOT, GLITCH, DARK, POST, UNIX, XORG, BLUE].into_iter().zip(phases) {
        if t < long {
            return phase(t);
        }
        t -= long;
    }
    Phase::Roll(t)
}

/// The glitch, from the forecast as it froze in `small`, `sw` by `sh` (the set's, or the feed's at its own size).
fn glitch(small: &[u8], sw: usize, sh: usize, out: &mut Canvas, ms: i64) {
    let (w, h) = (out.w, out.h);
    let (u, size) = ((h / sh).max(1), w * h);
    // The frame as the card's memory has it, one pixel after another at the screen's size, and nothing past its end.
    let memory = |at: usize| -> [u8; 4] {
        if at >= size {
            return [0, 0, 0, 255];
        }
        let i = ((at / w * sh / h) * sw + at % w * sw / w) * 4;
        [small[i], small[i + 1], small[i + 2], 255]
    };
    let rgb565 = |p: [u8; 4]| (u16::from(p[2] >> 3) << 11) | (u16::from(p[1] >> 2) << 5) | u16::from(p[0] >> 3);
    // A few pixels off, then rounded up to 32, as a card that wants its lines aligned would.
    let pitch = if ms < PITCHED { w + 3 * u } else { (w / 32 + 1) * 32 };
    let stuck = if ms < STUCK {
        h
    } else if ms < STUCK + 200 {
        h * 5 / 8
    } else {
        h * 3 / 8
    };
    for y in 0..h {
        let line = y.min(stuck);
        for x in 0..w {
            let p = if ms < FROZEN {
                memory(y * w + x)
            } else if ms < PACKED {
                memory(line * pitch + x)
            } else if line < h / 2 {
                // Packed to 16 bits a pixel and read as 32: two pixels in one, both halves of the picture side by side.
                let at = 2 * (line * w + x);
                let (a, b) = (rgb565(memory(at)), rgb565(memory(at + 1)));
                [a as u8, (a >> 8) as u8, b as u8, 255]
            } else {
                // What's past what was packed is still the frame as it was.
                memory(line * w + x)
            };
            out.px[(y * w + x) * 4..][..4].copy_from_slice(&p);
        }
    }
}

/// The cursive in the PimpStar's logo, a letter at a time, seven rows each from the top of the tallest.
const CURSIVE: [[&str; 7]; 8] = [
    ["....", "....", "###.", "#..#", "###.", "#...", "#..."],
    ["#", ".", "#", "#", "#", "#", "."],
    [".....", ".....", "##.#.", "#.#.#", "#.#.#", "#.#.#", "....."],
    ["....", "....", "###.", "#..#", "###.", "#...", "#..."],
    ["...", "...", ".##", "#..", "..#", "##.", "..."],
    [".#.", "###", ".#.", ".#.", ".#.", ".##", "..."],
    ["....", "....", ".###", "#..#", "#..#", ".###", "...."],
    ["...", "...", "#.#", "##.", "#..", "#..", "..."],
];
const STAR_W: usize = 36;
const STAR_H: usize = 12;

/// The PimpStar, `u` pixels a dot, with its corner at (`x0`, `y0`): an arc swooping over the cursive to a star.
fn pimpstar(c: &mut Canvas, x0: usize, y0: usize, u: usize) {
    let scale = u as f32;
    let (cx, cy, rx, ry) = (17.5f32, 12.0f32, 16.5f32, 11.5f32);
    let (from, to) = (50f32.to_radians(), 150f32.to_radians());
    let (sx, sy, outer, inner) = (30.0f32, 2.6f32, 2.9f32, 1.2f32);
    for py in 0..STAR_H * u {
        for px in 0..STAR_W * u {
            let (mut arc, mut star) = (0f32, 0);
            for (ox, oy) in [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)] {
                let (bx, by) = ((px as f32 + ox) / scale, (py as f32 + oy) / scale);
                // The arc, thick at its top and thin at its ends.
                let (nx, ny) = ((bx - cx) / rx, (cy - by) / ry);
                let angle = ny.atan2(nx);
                if (from..to).contains(&angle) {
                    let along = (angle - from) / (to - from);
                    let half = 0.35 + 0.75 * (along * std::f32::consts::PI).sin();
                    let radius = rx * ry / ((ry * angle.cos()).powi(2) + (rx * angle.sin()).powi(2)).sqrt();
                    if (((nx * nx + ny * ny).sqrt() - 1.0) * radius).abs() < half {
                        arc += 0.25;
                    }
                }
                // The star, five points, one up.
                let (dx, dy) = (bx - sx, sy - by);
                let k = ((dy.atan2(dx).to_degrees() - 90.0).rem_euclid(72.0) - 36.0).abs() / 36.0;
                if (dx * dx + dy * dy).sqrt() < inner + (outer - inner) * k * k {
                    star += 1;
                }
            }
            if star > 1 {
                c.set(x0 + px, y0 + py, VGA_YELLOW);
            } else if arc > 0.0 {
                c.set(x0 + px, y0 + py, VGA_CYAN.map(|v| (f32::from(v) * arc) as u8));
            }
        }
    }
    let mut x = 2;
    for (i, letter) in CURSIVE.iter().enumerate() {
        for (ry, row) in letter.iter().enumerate() {
            for (rx, dot) in row.bytes().enumerate() {
                if dot == b'#' {
                    rect(c, x0 + (x + rx) * u, y0 + (3 + ry) * u, u, u, VGA_CYAN);
                }
            }
        }
        x += letter[0].len();
        if i + 1 < CURSIVE.len() {
            // Joined at the foot, as handwriting is.
            rect(c, x0 + x * u, y0 + 8 * u, u, u, VGA_CYAN);
        }
        x += 1;
    }
    rect(c, x0, y0 + 11 * u, STAR_W * u, u, VGA_CYAN);
}

/// The BIOS's own badge, top left: a rosette with its tails.
fn rosette(c: &mut Canvas, x0: usize, y0: usize, u: usize) {
    for py in 0..9 * u {
        for px in 0..7 * u {
            let (bx, by) = ((px as f32 + 0.5) / u as f32, (py as f32 + 0.5) / u as f32);
            let r = ((bx - 3.5).powi(2) + (by - 3.5).powi(2)).sqrt();
            let tail = by > 5.5 && ((bx - 2.5 + (by - 5.5) * 0.5).abs() < 0.8 || (bx - 4.5 - (by - 5.5) * 0.5).abs() < 0.8);
            if r < 1.2 {
                c.set(x0 + px, y0 + py, VGA_WHITE);
            } else if r < 3.5 {
                c.set(x0 + px, y0 + py, VGA_BLUE);
            } else if tail {
                c.set(x0 + px, y0 + py, VGA_RED);
            }
        }
    }
}

/// The POST's steps, in ms into it, which the set and the feed show at the same moments: the CPU; the memory counted up a
/// megabyte at a time from `POST_MEM`, all of it `POST_COUNT` later, and said OK at `POST_OK`; the hard disk; the CD.
const POST_CPU: i64 = 200;
const POST_MEM: i64 = 400;
const POST_COUNT: i64 = 1300;
const POST_OK: i64 = 1800;
const POST_HDD: i64 = 2100;
const POST_CD: i64 = 2600;
const POST_KB: u32 = 65536;

/// What the POST has said `ms` into it: the CPU, the memory (how much it's found, in K, and whether it's said OK), the disk, the CD.
struct PostShown {
    cpu: bool,
    memory: Option<(u32, bool)>,
    hdd: bool,
    cd: bool,
}

fn post_shown(ms: i64) -> PostShown {
    let memory = (ms >= POST_MEM).then(|| {
        let found = ((ms - POST_MEM) * 64 / POST_COUNT).min(64) as u32 * 1024;
        (found, found == POST_KB && ms >= POST_OK)
    });
    PostShown { cpu: ms >= POST_CPU, memory, hdd: ms >= POST_HDD, cd: ms >= POST_CD }
}

/// The PC's power-on self test: its BIOS, its memory counted, its drives found.
fn post(c: &mut Canvas, ms: i64) {
    post_at(c, ms, (c.h / H).max(1));
}

/// The same, `u` pixels a dot of its letters: the set's are as big as its screen's pixels; the feed's, at 640 by 480, as big as a
/// real BIOS's were on such a screen.
fn post_at(c: &mut Canvas, ms: i64, u: usize) {
    c.fill(BLACK);
    let row = |r: usize| u + r * 6 * u;
    let x0 = c.w.saturating_sub(STAR_W * u);
    rosette(c, u, u, u);
    // The first two lines as far as they go before the logo, in whole letters.
    let fits = (x0.saturating_sub(10 * u) / (4 * u)).min(46);
    c.text(&"PIMPWARD MODULAR BIOS V4.20PG, A PIMPSTAR ALLY"[..fits], 10 * u, row(0), u, VGA_GRAY, false);
    c.text(&"COPYRIGHT (C) 1984-99, PIMPWARD SOFTWARE, INC."[..fits], 10 * u, row(1), u, VGA_GRAY, false);
    let said = post_shown(ms);
    if said.cpu {
        c.text("PIMP-II CPU AT 420MHZ", u, row(2), u, VGA_GRAY, false);
    }
    if let Some((found, ok)) = said.memory {
        // Counted up a megabyte at a time, as it's found.
        let mut line = *b"MEM TEST:      K OK";
        let mut n = found;
        for at in (10..15).rev() {
            line[at] = b'0' + (n % 10) as u8;
            n /= 10;
            if n == 0 {
                break;
            }
        }
        let shown = if ok { line.len() } else { 16 };
        c.text(std::str::from_utf8(&line[..shown]).unwrap_or(""), u, row(3), u, VGA_GRAY, false);
    }
    if said.hdd {
        c.text("HDD0: MACKDADDY 6.9G", u, row(4), u, VGA_GRAY, false);
    }
    if said.cd {
        c.text("CD: BLING-BLING 52X", u, row(5), u, VGA_GRAY, false);
    }
    c.text("PRESS DEL TO PIMP IT", u, row(6), u, VGA_GRAY, false);
    c.text("11/24/99-I69PX-PIMP-2A69KM4EC-00", u, row(7), u, VGA_GRAY, false);
    pimpstar(c, x0, 0, u);
}

/// How the console's laid out at this size: a line's height, how much of it is letters, a letter's width.
fn console(c: &Canvas) -> (usize, usize, usize) {
    let pitch = (c.h / 24).max(2);
    (pitch, (pitch * 3 / 4).max(1), (c.w / 80).max(1))
}

/// A line far too small to read, `seed`'s `n`th, `long` letters at the console's row `y` from column `col`: words of
/// letters of dots.
fn said(c: &mut Canvas, (seed, n): (u32, u32), y: usize, col: usize, long: usize, color: [u8; 3]) {
    let (pitch, tall, wide) = console(c);
    for at in 0..long {
        let k = hash2(seed ^ n.wrapping_mul(0x85eb_ca6b), at as u32);
        if at > 0 && k.is_multiple_of(6) {
            continue;
        }
        for dy in 0..tall {
            for dx in 0..wide {
                if hash2(k, (dy * wide + dx) as u32) % 8 < 5 {
                    c.set((col + at) * wide + dx, y * pitch + dy, color);
                }
            }
        }
    }
}

/// How long the `n`th line is, in letters.
fn long(seed: u32, n: u32) -> usize {
    let r = hash2(seed.wrapping_add(7), n);
    (match r % 8 {
        0 | 1 => 4 + (r >> 8) % 16,
        2 => 70 + (r >> 8) % 12,
        _ => 22 + (r >> 8) % 46,
    }) as usize
}

/// How long after the one before it the `n`th line comes, in ms: mostly in bursts, now and then after a device that takes
/// its time.
fn gap(seed: u32, n: u32) -> i64 {
    if n < 3 {
        return 15;
    }
    let r = hash2(seed, n);
    i64::from(match r % 16 {
        0 | 1 => 90 + (r >> 8) % 260,
        2..=8 => (r >> 8) % 4,
        _ => 6 + (r >> 8) % 34,
    })
}

/// How many lines are out `ms` in, up to `most`.
fn told(seed: u32, ms: i64, most: u32) -> u32 {
    let (mut n, mut at) = (0, 0);
    while n < most {
        at += gap(seed, n);
        if at > ms {
            break;
        }
        n += 1;
    }
    n
}

const LOADER: u32 = 0x10ad;
const DMESG: u32 = 0xd3e5;
const LOADER_LINES: u32 = 9;

/// PimpBSD booting: the loader, its menu with the PIMPBOX's Purple Hat where PimpBSD has its daemon, then the kernel's lines and
/// rc's, scrolling.
fn unix(c: &mut Canvas, ms: i64) {
    c.fill(BLACK);
    let (pitch, tall, wide) = console(c);
    let rows = (c.h / pitch).max(1);
    if ms < MENU {
        for n in 0..told(LOADER, ms * 3 / 2, LOADER_LINES) {
            said(c, (LOADER, n), n as usize, 0, long(LOADER, n).min(60), VGA_GRAY);
        }
    } else if ms < KERNEL {
        // The box of what to boot, left, and the hat, right: where PimpBSD's loader has them, on a screen that's 80 letters
        // across. A set's is fewer (64 pixels is 64 letters, at the smallest a letter gets): there the hat's as far right as
        // has all of it on the screen, and the box is as wide as that leaves. (It was at the 46th letter whatever the
        // screen, and its right half was off the side of every set.)
        let across = c.w / wide;
        let hat_at = HAT_AT.min(across.saturating_sub(HAT_ACROSS));
        let boxed = 44.min(hat_at.saturating_sub(2)).max(8);
        let (x1, y0, y1) = (boxed * wide, 3 * pitch + pitch / 2, 17 * pitch + pitch / 2);
        rect(c, wide, y0, x1 - wide, 1, VGA_GRAY);
        rect(c, wide, y1, x1 - wide, 1, VGA_GRAY);
        rect(c, wide, y0, 1, y1 - y0, VGA_GRAY);
        rect(c, x1, y0, 1, y1 - y0 + 1, VGA_GRAY);
        said(c, (LOADER, 99), 1, 2, 19.min(across.saturating_sub(3)), VGA_WHITE);
        for (i, y) in [5usize, 7, 8, 9, 10, 11, 12, 14].into_iter().enumerate() {
            let n = 100 + i as u32;
            said(c, (LOADER, n), y, 4, long(LOADER, n).min(30).min(boxed.saturating_sub(6)), VGA_GRAY);
        }
        said(c, (LOADER, 120), 20, 1, 34.min(across.saturating_sub(2)), VGA_GRAY);
        said(c, (LOADER, 121), 21, 1, 28.min(across.saturating_sub(2)), VGA_GRAY);
        // Each of its dots two letters wide, as a letter's twice as tall as it's wide; and drawn in letters, so a few are gaps.
        for (row, dots) in HAT_DOTS.iter().enumerate() {
            for (dot, kind) in dots.bytes().enumerate() {
                let Some(color) = hat_color(kind) else { continue };
                for col in [hat_at + 2 * dot, hat_at + 1 + 2 * dot] {
                    let y = 6 + row;
                    if y < rows && !hash2(col as u32, y as u32).is_multiple_of(9) {
                        rect(c, col * wide, y * pitch, wide, tall, color);
                    }
                }
            }
        }
    } else {
        let out = told(DMESG, ms - KERNEL, 400);
        let first = out.saturating_sub(rows as u32);
        for n in first..out {
            // The kernel's own lines are bright, rc's gray, with the kernel still having its say now and then.
            let bright = console::bright(n);
            said(c, (DMESG, n), (n - first) as usize, 0, long(DMESG, n), if bright { VGA_WHITE } else { VGA_GRAY });
        }
    }
}

/// Where the hat is in the loader's menu, on a screen 80 letters across (the letter its left side's at), and how many
/// letters across it is: two for each of its dots.
const HAT_AT: usize = 46;
const HAT_ACROSS: usize = 34;

/// The PIMPBOX's hat (pms-pimpbox/boot's `HAT_DOTS`, the one that drops onto its mark), as dots: its crown and brim (p), the
/// shade under the brim (d), its band (g), and a feather (f).
const HAT_DOTS: [&str; 9] = [
    "...........ff....",
    ".....pppp...ff...",
    "....pppppp..ff...",
    "....pppppp.ff....",
    "....ggggggff.....",
    "....pppppp.......",
    ".pppppppppppp....",
    "ppppppppppppppp..",
    ".dddddddddddd....",
];

/// What color the console draws a dot of the hat in, from the sixteen it has: none for where there's no hat.
fn hat_color(kind: u8) -> Option<[u8; 3]> {
    match kind {
        b'p' => Some(VGA_PINK),
        b'd' => Some(VGA_MAGENTA),
        b'g' => Some(VGA_YELLOW),
        b'f' => Some(VGA_LIGHT_RED),
        _ => None,
    }
}

/// The picture rolling back in, `ms` into the roll: from below the screen to past its top, before it locks. `small` is `sw` by
/// `sh`.
fn roll(small: &[u8], sw: usize, sh: usize, out: &mut Canvas, ms: i64) {
    let (w, h) = (out.w, out.h);
    let off = rolled(h, ms);
    for y in 0..h {
        let from = y as i64 - off;
        for x in 0..w {
            let p = if (0..h as i64).contains(&from) {
                let i = ((from as usize * sh / h) * sw + x * sw / w) * 4;
                [small[i], small[i + 1], small[i + 2], 255]
            } else {
                [0, 0, 0, 255]
            };
            out.px[(y * w + x) * 4..][..4].copy_from_slice(&p);
        }
    }
}

/// How far down the picture's top is, `ms` into the roll, on a screen `h` tall.
fn rolled(h: usize, ms: i64) -> i64 {
    h as i64 - 2 * h as i64 * ms / ROLL
}

/// What's on the screen in the crash, as a number, to tell whether it's changed. A tenth of a second counts too, so that
/// the set's own number over it comes and goes in time.
fn crash_state(phase: Phase, h: usize) -> u64 {
    let tenths = |ms: i64| (ms / 100) as u64;
    match phase {
        Phase::Glitch(ms) => (1 << 40) | tenths(ms),
        Phase::Dark(ms) => (2 << 40) | tenths(ms),
        Phase::Post(ms) => (3 << 40) | (tenths(ms) << 8) | ((ms - POST_MEM).clamp(0, POST_COUNT) * 64 / POST_COUNT) as u64,
        Phase::Unix(ms) if ms < MENU => (4 << 40) | (tenths(ms) << 12) | u64::from(told(LOADER, ms * 3 / 2, LOADER_LINES)),
        Phase::Unix(ms) if ms < KERNEL => (5 << 40) | tenths(ms),
        Phase::Unix(ms) => (6 << 40) | (tenths(ms) << 12) | u64::from(told(DMESG, ms - KERNEL, 400)),
        Phase::X(ms) => (9 << 40) | (tenths(ms) << 32) | xdesk::state(ms),
        Phase::Blue(ms) => (7 << 40) | tenths(ms),
        Phase::Roll(ms) => (8 << 40) | (rolled(h, ms) + h as i64) as u64,
        Phase::Boot(_) | Phase::Forecast(_) => 0,
    }
}

/// The channel on one set: a window on the box (`Crashes`), which shows wherever the box is at the set's moment, and draws only
/// when what's on it changes.
pub struct PimpCast {
    /// How long it's been on, for trying it.
    on: i64,
    /// A box of its own (or a few sets', kept in step), rather than the one every set shares: for trying it.
    alone: Option<Arc<Mutex<Crashes>>>,
    /// The box's clock (ms): the wall clock, as the set's told it (`set_clock`), or, untold, the frames' times added up.
    clock: i64,
    told: bool,
    /// Which of the box's uptimes it last showed (in a crash, the one that ended), whose blank the card says; and where that
    /// crash froze the forecast.
    uptime: usize,
    froze: i64,
    /// The forecast's step it last drew: when the forecast began, and which step of it.
    drawn: Option<(i64, i64)>,
    /// Whether it's on the forecast, which only moves every `STEP`; the rest moves all the time.
    forecast: bool,
    /// What the crash last drew, and at what size.
    crashed: Option<(u64, usize, usize)>,
    shape: Vec<Option<[u8; 3]>>,
    small: Vec<u8>,
    /// The weather where you are, as the forecast last drew it: None, THC's own.
    weather: Option<Arc<Weather>>,
    /// Where the last frame was, for the feed to show the same.
    last: Phase,
    /// What the forecast deals its crawl's order from (crawl.rs), the same on its feed: the box's, for the run that's on (`deal_of`).
    deal: u32,
    /// The crawl's items, for the weather and the language they were made for.
    crawl: Option<((usize, usize), crawl::Crawl)>,
}

/// What the set's box is doing at a moment, for its feed: the phase it's in, and when that was on the wall clock (ms).
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Moment {
    now: i64,
    phase: Phase,
    /// The forecast's run's deal of its crawl (crawl.rs).
    deal: u32,
    /// In a crash, how far into the forecast it froze, for a card that opens in it to have the picture that broke up.
    froze: i64,
}

impl Moment {
    /// When it was, on the wall clock (ms).
    pub fn now(&self) -> i64 {
        self.now
    }

    /// The forecast, `ms` into it, at `now` on the wall clock: for THC's screen as another channel shows it (PTV's news cutting to
    /// the weather, on its feed).
    pub(crate) fn forecast(now: i64, ms: i64) -> Moment {
        Moment { now, phase: Phase::Forecast(ms), deal: 0, froze: 0 }
    }

    /// The same box `now` on the wall clock instead (ms): its forecast moved on by as long, as the set's own would have it then, for
    /// the feed to draw each of its own ticks (crate::feed's thread); a moment of any other part (the boot, a crash) as it was.
    pub(crate) fn at(self, now: i64) -> Moment {
        match self.phase {
            Phase::Forecast(t) => Moment { now, phase: Phase::Forecast(t + now - self.now), ..self },
            _ => self,
        }
    }

    /// The same box's forecast as it began at `began` on the wall clock (ms), its crawl in the same order: for the feed to draw on
    /// its own clock (crate::feed's thread).
    pub(crate) fn from(self, began: i64) -> Moment {
        Moment { now: began, phase: Phase::Forecast(0), ..self }
    }

    /// When its forecast began on the wall clock (ms), if it's in one.
    pub(crate) fn began(&self) -> Option<i64> {
        match self.phase {
            Phase::Forecast(t) => Some(self.now - t),
            _ => None,
        }
    }
}

/// THC's feed (feed.rs), on the feeds' thread: the box's screen at 640 by 480, drawn for the moments the set gives it.
pub(crate) struct Feeder(Box<feed::Feed>);

impl Feeder {
    pub fn new() -> Feeder {
        Feeder(Box::new(feed::Feed::new()))
    }

    /// The screen at `m`, if anything in it changed: the parts that did.
    pub fn draw(&mut self, m: Moment) -> Option<&[crate::feed::Rect]> {
        self.0.deal = m.deal;
        // Opened in a crash (or tuned in there): first the forecast as it froze, for the glitch to break up.
        if let Phase::Glitch(ms) = m.phase
            && self.0.nothing_frozen()
        {
            self.0.draw(m.now - ms, Phase::Forecast(m.froze), None);
        }
        if self.0.draw(m.now, m.phase, None) { Some(self.0.dirty()) } else { None }
    }

    /// The screen as it was last drawn, BGRA.
    pub fn pixels(&self) -> &[u8] {
        self.0.pixels()
    }

    /// What the card says about what's on at `now` (feed.rs's `about`).
    pub fn about(&self, now: i64) -> String {
        self.0.about(now)
    }
}

impl Default for Feeder {
    fn default() -> Self {
        Self::new()
    }
}

impl PimpCast {
    pub fn new() -> PimpCast {
        PimpCast {
            on: 0,
            alone: None,
            clock: 0,
            told: false,
            uptime: 0,
            froze: 0,
            drawn: None,
            forecast: false,
            crashed: None,
            shape: logo(),
            small: vec![255; W * H * 4],
            weather: None,
            last: Phase::Boot(0),
            deal: 0,
            crawl: None,
        }
    }

    /// Where the box is now, `now` on the wall clock (ms), for the feed to show the same.
    pub(crate) fn moment(&self, now: i64) -> Moment {
        Moment { now, phase: self.last, deal: self.deal, froze: self.froze }
    }

    /// How long until the feed next moves, in ms: its crawl's next step, at the forecast's own clock; a crash moves all the time.
    pub fn feed_due(&self) -> i64 {
        feed::step_due(self.last)
    }

    /// How long until its next frame, in ms (0: the very next): the forecast's next step, and nothing sooner, as a crash isn't
    /// due between them.
    pub fn due(&self) -> i64 {
        match self.last {
            Phase::Forecast(ms) if self.forecast => STEP - ms.rem_euclid(STEP),
            _ => 0,
        }
    }

    /// The time on the wall clock, in ms: the box is wherever it is then.
    pub fn set_clock(&mut self, now: i64) {
        self.clock = now;
        self.told = true;
    }

    /// Tuned in: the box is wherever it's got to, booting only if it is; this set draws it at once.
    pub fn restart(&mut self) {
        self.drawn = None;
        self.crashed = None;
    }

    /// Does `f` to the box under this set: the one every set shares, or its own. None if it can't be had.
    fn with_box<T>(&self, f: impl FnOnce(&mut Crashes) -> T) -> Option<T> {
        match &self.alone {
            Some(c) => c.lock().ok().map(|mut c| f(&mut c)),
            None => shared_box(f),
        }
    }

    /// THC's crash key, on its card beside this set's remote: the box goes down now, this set and every other showing it, if this
    /// set's showing the forecast and the box isn't down already. Whether it took.
    pub fn ask_crash(&mut self) -> bool {
        if !matches!(self.last, Phase::Forecast(_)) {
            return false;
        }
        let wall = self.clock;
        let Some(Some(from)) = self.with_box(|c| {
            let seed = c.seed(wall);
            c.ask(wall).then(|| blank(seed, c.n - 1))
        }) else {
            return false;
        };
        crate::log(format!("THC: its card's crash key flips bits in {}, and the box goes down", WHERES[from].english(&[])));
        true
    }

    /// What THC's card beside the remote says (the TAP's motif.rs), as lines of the set's `info`: its title; how the box is, as this
    /// set shows it; and its crash key, whether it can be pressed now (1) or not (0), and what it says, with the blank for the uptime
    /// this set's showing: while it crashes, the one that ended, and the next once it's rolled back in.
    pub fn card_words(&self) -> String {
        let wall = self.clock;
        let (seed, down) = self.with_box(|c| (c.seed(wall), c.down(wall))).unwrap_or((0, false));
        let state = match self.last {
            Phase::Forecast(_) => thc_box::UP,
            Phase::Glitch(_) | Phase::Dark(_) => thc_box::GOING_DOWN,
            _ => thc_box::BOOTING,
        };
        let key = thc_box::KEY.with(&[("where", &WHERES[blank(seed, self.uptime)].t())]);
        let pressable = matches!(self.last, Phase::Forecast(_)) && !down;
        format!("thc\ttitle\t{}\nthc\tstate\t{}\nthc\tkey\t{}\t{key}\n", thc_box::TITLE.t(), state.with(&[("host", &HOST)]), u8::from(pressable))
    }

    /// Draws the next frame, if there's anything new on it: the box as it is now.
    pub fn frame(&mut self, dt: i64, out: &mut Canvas) -> bool {
        self.on += dt;
        if !self.told {
            self.clock += dt;
        }
        let wall = self.clock;
        let Some(seen) = self.with_box(|c| c.at(wall)) else { return false };
        let now = seen.phase;
        (self.uptime, self.froze, self.deal) = (seen.uptime, seen.froze, seen.deal);
        self.last = now;
        self.forecast = matches!(now, Phase::Forecast(_));
        if let Phase::Boot(_) | Phase::Forecast(_) = now {
            self.crashed = None;
        } else {
            let state = (crash_state(now, out.h), out.w, out.h);
            if self.crashed == Some(state) {
                return false;
            }
            self.crashed = Some(state);
        }
        let mut c = Canvas { w: W, h: H, px: &mut self.small };
        match now {
            Phase::Boot(ms) => {
                self.drawn = None;
                boot(&mut c, &self.shape, ms);
            }
            Phase::Forecast(ms) => {
                // A step at a time of the forecast's own clock, so every set showing it shows the same picture at the same moment.
                let step = (wall - ms, ms.div_euclid(STEP));
                if self.drawn == Some(step) {
                    return false;
                }
                self.drawn = Some(step);
                self.weather = crate::weather::latest();
                forecast(&mut c, step.1 * STEP, self.weather.as_deref(), (crawl_for(&mut self.crawl, self.weather.as_ref()), self.deal));
            }
            Phase::Glitch(ms) => {
                self.drawn = None;
                forecast(&mut c, self.froze, self.weather.as_deref(), (crawl_for(&mut self.crawl, self.weather.as_ref()), self.deal));
                glitch(&self.small, W, H, out, ms);
                return true;
            }
            Phase::Dark(_) => {
                out.fill(BLACK);
                return true;
            }
            Phase::Post(ms) => {
                post(out, ms);
                return true;
            }
            Phase::Unix(ms) => {
                unix(out, ms);
                return true;
            }
            Phase::X(ms) => {
                let now = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
                xdesk::draw(out, &self.shape, ms, &now);
                return true;
            }
            Phase::Blue(_) => {
                out.fill(BLUE_SCREEN);
                return true;
            }
            Phase::Roll(ms) => {
                boot(&mut c, &self.shape, SPUN + BLUE + ms);
                roll(&self.small, W, H, out, ms);
                return true;
            }
        }
        for y in 0..out.h {
            for x in 0..out.w {
                let from = ((y * H / out.h.max(1)) * W + x * W / out.w.max(1)) * 4;
                out.px[(y * out.w + x) * 4..][..4].copy_from_slice(&self.small[from..from + 4]);
            }
        }
        true
    }
}

impl Default for PimpCast {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(px: &[u8], x: usize, y: usize) -> [u8; 3] {
        let i = (y * W + x) * 4;
        [px[i + 2], px[i + 1], px[i]]
    }

    /// A cast with a box of its own, on its own clock, switched on at its 0 and booting from the start.
    fn alone() -> PimpCast {
        PimpCast { alone: Some(Arc::new(Mutex::new(Crashes::booted(0)))), ..PimpCast::new() }
    }

    fn run(ms: i64) -> Vec<u8> {
        let (mut cast, mut px) = (alone(), vec![0; W * H * 4]);
        let mut gone = 0;
        while gone < ms {
            cast.frame(33, &mut Canvas { w: W, h: H, px: &mut px });
            gone += 33;
        }
        px
    }

    #[test]
    fn it_boots_on_gray_over_a_band() {
        let px = run(500);
        assert_eq!(at(&px, 1, 1), GRAY);
        assert_eq!(at(&px, 1, 47), BAND);
        assert!(px.chunks(4).any(|p| p[0] > 120 && p[2] < 60), "the logo's blue is there");
    }

    #[test]
    fn then_it_gon_rain() {
        let px = run(3200);
        assert_eq!(at(&px, 19, 26), NAVY);
        assert!(px.chunks(4).filter(|p| p[..3] == [255, 255, 255]).count() > 60, "the words");
    }

    #[test]
    fn the_logo_turns() {
        assert_ne!(turned(0.0), turned(1000.0));
        assert_eq!(turned(0.0), [1.0, 0.0, 0.0, 1.0], "it starts square on");
    }

    #[test]
    fn every_word_has_its_letters_and_fits() {
        for line in ["HEADEND 069", "UPTOWN CABLE", INITIALS, NAME, "TODAY: WET", "HOOD", "NOW", "69"] {
            for ch in line.chars().filter(|c| *c != ' ') {
                assert_ne!(glyph(ch), [0; 5], "{ch}");
            }
        }
        // The headline's letters are all there, each of its rows as wide as its first, and both lines fit the panel.
        for line in ["IT GON", "RAIN!"] {
            for ch in line.chars().filter(|c| *c != ' ') {
                let (_, rows) = HEADLINE.iter().find(|(c, _)| *c == ch).unwrap_or_else(|| panic!("no headline letter {ch}"));
                assert!(rows.iter().all(|r| r.len() == rows[0].len()), "{ch}");
            }
            assert!(headline_width(line) <= 46, "{line}: {}", headline_width(line));
        }
        assert_eq!(headline_width("IT GON"), 35);
    }

    #[test]
    fn it_scales_to_any_screen() {
        let (mut cast, mut px) = (PimpCast::new(), vec![0; 112 * 84 * 4]);
        assert!(cast.frame(33, &mut Canvas { w: 112, h: 84, px: &mut px }));
    }

    /// The screen at each of `times`, watched from tuning in a frame at a time, as a set would.
    fn watch(times: &[i64]) -> Vec<Vec<u8>> {
        let (mut cast, mut px, mut shots) = (alone(), vec![0; W * H * 4], vec![]);
        for &t in times {
            while cast.on + 16 <= t {
                cast.frame(16, &mut Canvas { w: W, h: H, px: &mut px });
            }
            shots.push(px.clone());
        }
        shots
    }

    fn all(px: &[u8], color: [u8; 3]) -> bool {
        px.chunks(4).all(|p| [p[2], p[1], p[0]] == color)
    }

    fn some(px: &[u8], color: [u8; 3]) -> usize {
        px.chunks(4).filter(|p| [p[2], p[1], p[0]] == color).count()
    }

    #[test]
    fn it_crashes_42_seconds_in() {
        assert_eq!(phase(CRASH - 1), Phase::Forecast(CRASH - 1 - BOOT));
        assert_eq!(phase(CRASH), Phase::Glitch(0));
        assert_eq!(phase(LOOP), Phase::Boot(0), "and boots again after");
        let shots = watch(&[CRASH - 500, CRASH + 200, CRASH + 800, CRASH + 1100, CRASH + 2000]);
        assert_eq!(at(&shots[0], 19, 26), NAVY);
        assert_eq!(shots[1], shots[2], "the frame holds");
        assert_ne!(shots[2], shots[3], "then it's read wrong");
        assert!(some(&shots[4], NAVY) < some(&shots[1], NAVY) / 2, "two pixels in one: its colors are off");
    }

    #[test]
    fn then_black_a_post_pimpbsd_and_blue() {
        let post = CRASH + GLITCH + DARK;
        let shots = watch(&[post - 500, post + 3000, post + POST + 500, post + POST + 3000, post + POST + UNIX + XORG + 500]);
        assert!(all(&shots[0], BLACK));
        assert!(some(&shots[1], VGA_GRAY) > 300, "its lines");
        assert!(some(&shots[1], VGA_YELLOW) > 4, "the PimpStar's star");
        assert!(some(&shots[1], BLACK) > W * H / 2);
        assert!(some(&shots[2], VGA_GRAY) > 20 && some(&shots[2], VGA_WHITE) == 0, "the loader");
        assert!(some(&shots[3], VGA_WHITE) > 100, "the kernel's lines, bright");
        assert!(all(&shots[4], BLUE_SCREEN));
    }

    #[test]
    fn between_the_kernel_and_the_blue_screen_x_comes_up_bare_then_the_desktop_then_the_renderer() {
        let x = CRASH + GLITCH + DARK + POST + UNIX;
        assert_eq!(phase(x - 1), Phase::Unix(UNIX - 1), "the kernel's lines, up to the X");
        assert_eq!(phase(x), Phase::X(0));
        assert_eq!(phase(x + XORG), Phase::Blue(0), "and blue after it");
        const { assert!(xdesk::BARE >= 1000, "a second of bare X at least") };
        assert!((3000..=5000).contains(&xdesk::DESK) && (2000..=3000).contains(&xdesk::RENDER));
        let shots = watch(&[x - 200, x + 300, x + xdesk::BARE - 100, x + xdesk::BARE + 1500, x + xdesk::BARE + xdesk::DESK + 1000, x + XORG + 300]);
        assert!(some(&shots[0], VGA_WHITE) + some(&shots[0], VGA_GRAY) > 50, "the kernel's lines");
        // The bare X: the weave, a white pixel in four, with the cursor's black and white over it; held.
        let whites = some(&shots[1], WHITE);
        assert!(whites > W * H / 4 && whites < W * H / 3, "{whites}");
        assert_eq!(some(&shots[1], WHITE) + some(&shots[1], BLACK), W * H, "black and white only");
        assert_eq!(shots[1], shots[2], "it holds");
        // Then the desktop with the bars, then the renderer with the card's strip; then blue.
        assert!(some(&shots[3], [191, 191, 0]) > 10, "the bars' yellow");
        assert!(some(&shots[4], BAND) > 10 && some(&shots[4], [191, 191, 0]) == 0, "the card, not the bars");
        assert!(all(&shots[5], BLUE_SCREEN));
    }

    #[test]
    fn then_it_rolls_back_in_and_boots() {
        let roll = LOOP - ROLL;
        let shots = watch(&[roll + ROLL / 4, roll + ROLL * 3 / 4, LOOP + 500]);
        assert_eq!(at(&shots[0], 1, 1), BLACK, "the picture's still coming up from below");
        assert_eq!(at(&shots[0], 1, H / 2 + 6), GRAY);
        assert_eq!(at(&shots[1], 1, H - 1), BLACK, "it's gone past the top");
        assert_eq!(at(&shots[1], 1, 18), BAND);
        assert_eq!(at(&shots[2], 1, 1), GRAY);
        assert_eq!(at(&shots[2], 1, 47), BAND);
    }

    #[test]
    fn it_draws_what_moves_and_not_what_holds() {
        let (mut cast, mut px) = (alone(), vec![0; W * H * 4]);
        let mut frame = |cast: &mut PimpCast, dt| cast.frame(dt, &mut Canvas { w: W, h: H, px: &mut px });
        while cast.on + 16 < CRASH + GLITCH + 100 {
            frame(&mut cast, 16);
        }
        assert!(frame(&mut cast, 16));
        assert!(!frame(&mut cast, 16), "black is black");
        while cast.on + 16 < LOOP - ROLL {
            frame(&mut cast, 16);
        }
        for _ in 0..ROLL / 16 {
            assert!(frame(&mut cast, 16), "it rolls every frame");
        }
        // Tuned in again in the boot after the crash: drawn at once, where the box's boot has got to, not from its start.
        while !matches!(cast.last, Phase::Boot(_)) || cast.on < LOOP + 500 {
            frame(&mut cast, 16);
        }
        cast.restart();
        assert!(frame(&mut cast, 16));
        assert!(matches!(cast.last, Phase::Boot(ms) if ms > RESUMED + 400), "{:?}", cast.last);
        assert_eq!(at(&px, 1, 1), GRAY);
    }

    /// When, in ms on the box's clock, each crash a set showed began: watching the channel for `watch` ms at a time from each of
    /// `visits` (tuning in each time), and somewhere else in between.
    fn crashes(visits: &[i64], watch: i64) -> Vec<i64> {
        let (mut cast, mut px, mut out) = (alone(), vec![0; W * H * 4], vec![]);
        for &visit in visits {
            cast.clock = visit;
            cast.restart();
            let (from, mut last) = (cast.clock, None);
            while cast.clock < from + watch {
                cast.frame(50, &mut Canvas { w: W, h: H, px: &mut px });
                if let Phase::Glitch(ms) = cast.last
                    && last.is_none_or(|l| !matches!(l, Phase::Glitch(_)))
                {
                    out.push(cast.clock - ms);
                }
                last = Some(cast.last);
            }
        }
        out
    }

    #[test]
    fn the_box_crashes_less_and_less_often_down_to_every_five_point_nine_minutes() {
        let crashed = crashes(&[0], 60 * 60_000);
        assert_eq!(crashed[0], CRASH, "the first, 42 s in");
        let gaps: Vec<i64> = crashed.windows(2).map(|w| w[1] - w[0] - (LOOP - CRASH)).collect();
        for (gap, quiet) in gaps.iter().zip(QUIET.iter().chain(std::iter::repeat(&QUIET[5]))) {
            assert!(*gap >= *quiet && *gap < quiet + 100, "{gap} after {quiet}");
        }
        // (Each crash's own 19 s, X and all, counts on top of its quiet: 12 in the hour, where it was 13 before the X.)
        assert_eq!(crashed.len(), 12, "an hour of it: six getting further apart, then one every 6 min or so");
    }

    #[test]
    fn a_visit_sees_the_crashes_the_box_has_when_it_has_them_and_the_first_visit_sees_the_first() {
        // Back on the channel every three and a half minutes for 70 s, as Smart-o-Matic has it, for two hours: every crash it sees
        // is one the box had then, watched or not, and a set that stayed saw it at the same moment.
        let visits: Vec<i64> = (0..35).map(|n| n * 210_000).collect();
        let crashed = crashes(&visits, 70_000);
        let stayed = crashes(&[0], 35 * 210_000);
        assert_eq!(crashed[0], CRASH, "the first visit");
        assert!(crashed.iter().all(|c| stayed.contains(c)), "{crashed:?} against {stayed:?}");
        assert!(crashed.len() > 5 && crashed.len() < visits.len() * 2 / 3, "not every visit: {crashed:?}");
        assert!(crashed.windows(2).all(|w| w[1] - w[0] >= QUIET[0]));
    }

    #[test]
    fn the_boot_comes_in_bursts_and_pauses_the_same_every_time() {
        let gaps: Vec<i64> = (0..200).map(|n| gap(DMESG, n)).collect();
        assert!(gaps.iter().filter(|g| **g < 4).count() > 40, "bursts");
        assert!(gaps.iter().filter(|g| **g >= 90).count() > 10, "pauses");
        assert_eq!(gaps, (0..200).map(|n| gap(DMESG, n)).collect::<Vec<_>>());
        let out: Vec<u32> = (0..UNIX - KERNEL).step_by(50).map(|ms| told(DMESG, ms, 400)).collect();
        assert!(out.windows(2).all(|w| w[0] <= w[1]));
        assert!(*out.last().unwrap() > PROBES, "rc gets its turn");
        let lengths: Vec<usize> = (0..100).map(|n| long(DMESG, n)).collect();
        assert!(lengths.iter().any(|l| *l < 12) && lengths.iter().any(|l| *l > 70));
    }

    #[test]
    fn the_hat_in_the_loaders_menu_is_all_on_the_screen_however_narrow_and_where_pimpbsd_has_it_on_a_wide_one() {
        let hat = [VGA_PINK, VGA_MAGENTA, VGA_YELLOW, VGA_LIGHT_RED];
        // Where the hat's pixels are, across: the first and the last; and how many there are.
        let seen = |w: usize, h: usize| {
            let mut px = vec![0u8; w * h * 4];
            unix(&mut Canvas { w, h, px: &mut px }, MENU + 100);
            let xs: Vec<usize> = (0..w * h).filter(|i| hat.contains(&[px[i * 4 + 2], px[i * 4 + 1], px[i * 4]])).map(|i| i % w).collect();
            (*xs.iter().min().unwrap(), *xs.iter().max().unwrap(), xs.len())
        };
        // A set's screen, 64 across: a letter's a pixel, so the hat's 34 pixels, and all of them are there, by the right side.
        let (left, right, on_a_set) = seen(64, 48);
        assert!(left >= 30 && (58..=63).contains(&right), "from {left} to {right}");
        // One that's 80 letters across, at a pixel a letter and at two: where PimpBSD has its daemon, from the 46th letter.
        let (left, right, on_80) = seen(80, 48);
        assert!(left >= 46 && right <= 79, "from {left} to {right}");
        let (left, right, _) = seen(160, 96);
        assert!(left >= 92 && right <= 159, "from {left} to {right}");
        // As much hat on the narrow one as on the wide: none of it's lost off the side. (The gaps in it fall differently.)
        assert!(on_a_set.abs_diff(on_80) <= on_80 / 6, "{on_a_set} on a set, {on_80} on 80 across");
        // And the smallest set there is still has a box to its left.
        let (left, right, _) = seen(53, 40);
        assert!(left >= 19 && right <= 52, "from {left} to {right}");
    }

    #[test]
    fn the_strip_holds_thc_for_four_seconds_and_then_its_name_goes_by_with_the_struck_out() {
        // What's in the strip at `ms`: how many pixels of each color, and the leftmost and rightmost that aren't the strip's own.
        let seen = |ms: i64| {
            let mut px = vec![0u8; W * H * 4];
            forecast(&mut Canvas { w: W, h: H, px: &mut px }, ms, None, (&crawl::Crawl::new(None), 0));
            let all: Vec<(usize, [u8; 3])> = (0..W).flat_map(|x| (0..6).map(move |y| (x, y))).map(|(x, y)| (x, at(&px, x, y))).collect();
            assert!(all.iter().all(|(_, color)| [STRIP, WHITE, PALE, STRIKE].contains(color)), "the strip's the screen's whole width, and nothing else is in it");
            let count = |color: [u8; 3]| all.iter().filter(|(_, c)| *c == color).count();
            let drawn: Vec<usize> = all.iter().filter(|(_, c)| *c != STRIP).map(|(x, _)| *x).collect();
            (count(WHITE), count(PALE), count(STRIKE), drawn.iter().min().copied(), drawn.iter().max().copied())
        };
        // THC, in the middle, and nothing else, for four seconds.
        let thc = seen(0);
        assert_eq!((thc.1, thc.2), (0, 0));
        assert_eq!((thc.3, thc.4), (Some(26), Some(36)), "11 pixels of letters in the middle of 64");
        assert_eq!(seen(NAME_HOLDS - 1), thc);
        // Then the name comes in from the right: the end of its line first, and then its first letters, struck out, at the right side.
        assert_eq!(seen(NAME_HOLDS), (0, 0, 1, Some(63), Some(63)));
        let coming = seen(NAME_HOLDS + 14 * NAME_STEP);
        assert!(coming.0 == 0 && coming.1 > 10 && coming.2 == 13 && coming.3 == Some(49), "{coming:?}");
        // All of THE and its line (13 across, a pixel past the letters each side) with DA HUSTLE after it, once it's a way in.
        let across = seen(NAME_HOLDS + 60 * NAME_STEP);
        assert!(across.0 > 60 && across.1 > 10 && across.2 == 13 && across.3 == Some(3), "{across:?}");
        // Its last pixel's still there a step before the turn ends, at the left side; and then it's THC again.
        let last = seen(name_turn() - 1);
        assert!(last.0 > 0 && last.4 == Some(0), "{last:?}");
        assert_eq!(seen(name_turn()), thc);
        // The words on the strip don't wait for the box: a turn's 12 seconds or so, and three go by before it may crash.
        assert!((11_000..13_000).contains(&name_turn()) && name_turn() * 3 < CRASH);
    }

    #[test]
    fn the_post_has_its_letters() {
        for line in ["PIMPWARD MODULAR BIOS V4.20PG, A PIMPSTAR ALLY", "COPYRIGHT (C) 1984-99, PIMPWARD SOFTWARE, INC.",
            "PIMP-II CPU AT 420MHZ", "MEM TEST: 65536K OK", "HDD0: MACKDADDY 6.9G", "CD: BLING-BLING 52X", "PRESS DEL TO PIMP IT",
            "11/24/99-I69PX-PIMP-2A69KM4EC-00"]
        {
            for ch in line.chars().filter(|c| *c != ' ') {
                assert_ne!(glyph(ch), [0; 5], "{ch}");
            }
        }
    }

    // The set and its feed in step: one box, two pictures of it.

    const WALL: i64 = 1_764_446_400_000;

    /// What the set's showing, as far as which of its screens goes: the programme (None) or one of the box's others, with the
    /// steps inside them that both pictures show.
    fn set_shows(phase: Phase) -> (Option<feed::Scene>, i64) {
        let step = match phase {
            Phase::Forecast(ms) => match strip_at(ms) {
                Strip::Initials => -1,
                Strip::Name { step, .. } => step,
            },
            Phase::Post(ms) => {
                let s = post_shown(ms);
                i64::from(s.cpu) | i64::from(s.memory.map_or(0, |(k, ok)| k * 2 + u32::from(ok))) << 1 | i64::from(s.hdd) << 40 | i64::from(s.cd) << 41
            }
            Phase::Unix(ms) if ms < MENU => i64::from(told(LOADER, ms * 3 / 2, LOADER_LINES)),
            Phase::Unix(ms) if ms < KERNEL => 1000,
            Phase::Unix(ms) => 2000 + i64::from(told(DMESG, ms - KERNEL, 400)),
            Phase::X(ms) => xdesk::state(ms) as i64,
            _ => 0,
        };
        (feed::Scene::of(phase), step)
    }

    /// At a frame: how long the set's been on, what it's showing (`set_shows`), the feed's screen and its plate, and the phase.
    type Both = (i64, (Option<feed::Scene>, i64), Option<feed::Scene>, Option<Strip>, Phase);

    /// A set (on its own box) with its feed open, a frame of `dt` at a time for `ms`: at each frame, what the set's showing and
    /// what the feed is (its screen, its plate, its pane).
    fn watch_both(ms: i64, dt: i64) -> Vec<Both> {
        let (mut cast, mut px, mut out) = (alone(), vec![0; W * H * 4], vec![]);
        let mut feed = Feeder::new();
        while cast.on < ms {
            cast.frame(dt, &mut Canvas { w: W, h: H, px: &mut px });
            feed.draw(cast.moment(WALL + cast.on));
            let f = &feed.0;
            out.push((cast.on, set_shows(cast.last), f.scene_shown(), f.plate_shown(), cast.last));
        }
        out
    }

    #[test]
    fn the_feed_is_on_the_same_screen_as_the_set_at_every_frame_boot_crash_and_all() {
        for (on, (set, _), feed, plate, phase) in watch_both(LOOP + BOOT + 6000, 16) {
            assert_eq!(set, feed, "{on} ms in, {phase:?}");
            // On the programme, the plate says what the set's strip does.
            if let Phase::Forecast(ms) = phase {
                assert_eq!(plate, Some(strip_at(ms)), "{on} ms in");
            }
        }
    }

    #[test]
    fn every_change_starts_on_the_same_frame_on_both() {
        // Frames 16 ms apart, and at another rate: wherever the set's picture changes screen or step, the feed's does too, on that
        // frame, and never on another.
        for dt in [16, 33] {
            let frames = watch_both(LOOP + BOOT + 6000, dt);
            let set: Vec<i64> = frames.windows(2).filter(|w| w[0].1 != w[1].1).map(|w| w[1].0).collect();
            let feed: Vec<i64> = frames.windows(2).filter(|w| w[0].2 != w[1].2 || w[0].3 != w[1].3).map(|w| w[1].0).collect();
            let set_screens: Vec<i64> = frames.windows(2).filter(|w| w[0].1.0 != w[1].1.0).map(|w| w[1].0).collect();
            assert!(set_screens.len() >= 10, "programme, glitch, dark, console, bare X, desk, blue, roll, boot, programme: {set_screens:?}");
            for at in &set_screens {
                assert!(feed.contains(at), "the set changed screen at {at} ms and the feed didn't");
            }
            // The plate's changes are the strip's, frame for frame.
            let strip: Vec<i64> = frames.windows(2).filter(|w| matches!(w[1].4, Phase::Forecast(_)) && w[0].1 != w[1].1 && w[0].1.0 == w[1].1.0).map(|w| w[1].0).collect();
            let plate: Vec<i64> = frames.windows(2).filter(|w| matches!(w[1].4, Phase::Forecast(_)) && w[0].3 != w[1].3 && w[0].2 == w[1].2).map(|w| w[1].0).collect();
            assert!(!strip.is_empty());
            assert_eq!(strip, plate, "{dt} ms frames");
            assert!(feed.iter().all(|at| set.contains(at)), "the feed changed when the set didn't");
        }
    }

    #[test]
    fn the_feeds_programme_runs_on_the_boxs_clock_wherever_it_is_opened_and_starts_over_with_the_box() {
        let w = Arc::new(Weather::fixture());
        // One open since the forecast began, drawn a frame at a time; one opened 25 s in. The same picture.
        let (mut long, mut new) = (feed::Feed::new(), feed::Feed::new());
        let mut t = 0;
        while t <= 25_000 {
            long.draw(WALL + t, Phase::Forecast(t), Some((w.clone(), false)));
            t += 33;
        }
        let at = t - 33;
        new.draw(WALL + at, Phase::Forecast(at), Some((w.clone(), false)));
        assert_eq!(long.pane_shown(), new.pane_shown());
        assert_eq!(long.plate_shown(), new.plate_shown());
        let differ: Vec<usize> = (0..FEED_W * FEED_H).filter(|i| long.pixels()[i * 4..i * 4 + 3] != new.pixels()[i * 4..i * 4 + 3]).collect();
        let (xs, ys): (Vec<usize>, Vec<usize>) = differ.iter().map(|i| (i % FEED_W, i / FEED_W)).unzip();
        assert!(differ.is_empty(), "drawn a step at a time or all at once, the same frame: nothing drifts; {} differ, x {:?}..{:?} y {:?}..{:?}", differ.len(), xs.iter().min(), xs.iter().max(), ys.iter().min(), ys.iter().max());
        // The box reboots: its programme starts over, at the first pane, when its forecast does.
        long.draw(WALL + at + 100, Phase::Post(100), Some((w.clone(), false)));
        long.draw(WALL + at + 200, Phase::Forecast(0), Some((w.clone(), false)));
        assert_eq!(long.pane_shown(), Some(0));
        assert_eq!(long.plate_shown(), Some(Strip::Initials));
        // What its card says is on comes from the same clock.
        assert!(long.about(WALL + at + 200).contains(&format!("clip\t{}", crate::lang::thc::BULLETIN_TITLE.t())));
    }

    #[test]
    fn the_console_says_what_the_sets_dots_do_when_they_do() {
        // The set's POST and the feed's show their lines at the same steps; the kernel's lines are as many on both.
        for ms in (0..POST).step_by(20) {
            let said = post_shown(ms);
            let screen = console::post(ms);
            assert_eq!(said.cpu, screen.row(5).contains("420MHz"), "{ms}");
            let memory = screen.row(6);
            assert_eq!(said.memory.map(|(k, ok)| (format!("{k}K"), ok)), (!memory.is_empty()).then(|| (memory.split_whitespace().nth(3).unwrap_or("").to_string(), memory.ends_with("OK"))), "{ms}");
            assert_eq!(said.hdd, !screen.row(10).is_empty(), "{ms}");
            assert_eq!(said.cd, !screen.row(12).is_empty(), "{ms}");
        }
        for ms in (KERNEL..UNIX).step_by(10) {
            let out = told(DMESG, ms - KERNEL, 400) as usize;
            let screen = console::unix(ms);
            let rows = (0..console::ROWS).filter(|r| !screen.row(*r).is_empty()).count();
            assert_eq!(rows, out.min(console::ROWS - 1), "{ms}");
        }
    }

    /// The feed's previews, for looking at: the box (on its own clock, from tuning in) at each of `PMS_THC_MOMENTS` (ms, by commas),
    /// its screen and the raster a tuner card captured of it, as raw RGB in `PMS_THC_PREVIEW` (a folder). Nothing without it.
    #[test]
    #[ignore = "writes pictures, for looking at"]
    fn previews() {
        let Some(dir) = std::env::var_os("PMS_THC_PREVIEW") else { return };
        let dir = std::path::PathBuf::from(dir);
        if std::env::var_os("PMS_FONTS_OFF").is_some() {
            crate::feed::fonts::off();
        }
        let moments: Vec<i64> = std::env::var("PMS_THC_MOMENTS").unwrap_or_default().split(',').filter_map(|s| s.trim().parse().ok()).collect();
        let rgb = |px: &[u8]| px.chunks(4).flat_map(|p| [p[2], p[1], p[0]]).collect::<Vec<u8>>();
        // The set's own picture too, at `PMS_THC_SET` ("170x96"; 64x48 if it isn't said), as set-*.rgb.
        let (sw, sh) = std::env::var("PMS_THC_SET").ok().and_then(|s| s.split_once('x').and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?)))).unwrap_or((W, H));
        let (mut cast, mut px) = (alone(), vec![0; sw * sh * 4]);
        let (mut feed, mut signal) = (Feeder::new(), crate::feed::signal::Signal::new());
        for at in moments {
            while cast.on < at {
                cast.frame(16, &mut Canvas { w: sw, h: sh, px: &mut px });
                if let Some(parts) = feed.draw(cast.moment(WALL + cast.on)).map(<[crate::feed::Rect]>::to_vec) {
                    signal.encode(feed.pixels(), &parts);
                }
            }
            std::fs::write(dir.join(format!("screen-{at:06}.rgb")), rgb(feed.pixels())).unwrap();
            std::fs::write(dir.join(format!("raster-{at:06}.rgb")), rgb(signal.raster())).unwrap();
            std::fs::write(dir.join(format!("set-{at:06}.rgb")), rgb(&px)).unwrap();
        }
    }

    // The crash key, on THC's card.

    #[test]
    fn each_uptime_has_its_blank_the_same_every_time_never_the_one_before_and_every_one_comes_round() {
        for seed in [0, 1, 0xdead_beef, hash(1_764_446_400), hash(1_764_446_400 ^ 1)] {
            let blanks: Vec<usize> = (0..600).map(|k| blank(seed, k)).collect();
            assert_eq!(blanks, (0..600).map(|k| blank(seed, k)).collect::<Vec<_>>(), "a hash, not a roll of the dice");
            assert!(blanks.windows(2).all(|w| w[0] != w[1]), "{seed:#x}: the same twice running");
            // Every one of them, in every round of as many uptimes.
            for round in blanks.chunks(WHERES.len()) {
                let mut seen = round.to_vec();
                seen.sort_unstable();
                assert_eq!(seen, (0..WHERES.len()).collect::<Vec<_>>(), "{seed:#x}");
            }
        }
        // Boxes that came up at other times begin with others, and go round in other orders.
        let firsts: std::collections::BTreeSet<usize> = (0..40u32).map(|t| blank(hash(t * 1000), 0)).collect();
        assert_eq!(firsts.len(), WHERES.len(), "{firsts:?}");
        assert_ne!((0..12).map(|k| blank(1, k)).collect::<Vec<_>>(), (0..12).map(|k| blank(2, k)).collect::<Vec<_>>());
    }

    /// What the cast's card says of its crash key: whether it can be pressed, and what's on it.
    fn key_of(cast: &PimpCast) -> (bool, String) {
        let words = cast.card_words();
        let line = words.lines().find_map(|l| l.strip_prefix("thc\tkey\t")).expect("a key line");
        let (pressable, says) = line.split_once('\t').expect("pressable, then what it says");
        (pressable == "1", says.to_string())
    }

    #[test]
    fn the_crash_key_crashes_the_box_now_on_the_set_and_its_feed_alike_and_only_while_its_up() {
        let (mut cast, mut px, mut feed) = (alone(), vec![0; W * H * 4], Feeder::new());
        let mut frame = |cast: &mut PimpCast| {
            cast.frame(16, &mut Canvas { w: W, h: H, px: &mut px });
            feed.draw(cast.moment(WALL + cast.on));
            assert_eq!(set_shows(cast.last).0, feed.0.scene_shown(), "{} ms in, {:?}: the feed shows what the set does", cast.on, cast.last);
        };
        // The program's boot: not yet.
        frame(&mut cast);
        assert!(matches!(cast.last, Phase::Boot(_)) && !key_of(&cast).0 && !cast.ask_crash());
        // Ten seconds into the forecast: it can, and it does, on the next frame.
        while cast.on < BOOT + 10_000 {
            frame(&mut cast);
        }
        let (pressable, before) = key_of(&cast);
        assert!(pressable && matches!(cast.last, Phase::Forecast(_)));
        assert!(cast.ask_crash());
        let pressed_at = cast.on;
        frame(&mut cast);
        assert_eq!(cast.last, Phase::Glitch(16), "the same crash as a scheduled one, from its start, a frame ago");
        // While it crashes, the key says what it said, and can't be pressed; pressed anyway, nothing more happens.
        for _ in 0..GLITCH / 16 / 2 {
            frame(&mut cast);
        }
        assert!(matches!(cast.last, Phase::Glitch(_)));
        assert_eq!(key_of(&cast), (false, before.clone()));
        assert!(!cast.ask_crash());
        // Through the crash, then back in: its own boot, where the key says the next uptime's blank and still can't be pressed.
        while !matches!(cast.last, Phase::Boot(_)) {
            frame(&mut cast);
        }
        assert!(matches!(cast.last, Phase::Boot(_)));
        let (pressable, after) = key_of(&cast);
        assert!(!pressable && after != before, "a new uptime, a new blank: {before} then {after}");
        assert!(!cast.ask_crash());
        // Up again: it can be pressed again, and says the same.
        while !matches!(cast.last, Phase::Forecast(_)) {
            frame(&mut cast);
        }
        assert_eq!(key_of(&cast), (true, after));
        // Left alone, the next that's due waits as long as after any crash: not 42 s into this run, but its quiet's length on.
        let quiet_ends = pressed_at + (LOOP - CRASH) + QUIET[0];
        let mut crashed_at = None;
        while cast.on < quiet_ends + 60_000 && crashed_at.is_none() {
            frame(&mut cast);
            if let Phase::Glitch(ms) = cast.last {
                crashed_at = Some(cast.on - ms);
            }
        }
        let crashed_at = crashed_at.expect("it crashes by itself again");
        assert_eq!(crashed_at, quiet_ends, "it crashes when its quiet ends");
    }

    /// Sets on one box of their own, each on its own clock, kept in step.
    fn sets(n: usize) -> Vec<PimpCast> {
        let shared = Arc::new(Mutex::new(Crashes::booted(0)));
        (0..n).map(|_| PimpCast { alone: Some(shared.clone()), ..PimpCast::new() }).collect()
    }

    #[test]
    fn every_set_showing_the_box_goes_down_with_it_and_one_tuned_in_after_finds_it_down() {
        let mut sets = sets(3);
        let mut px = vec![0; W * H * 4];
        let mut frame = |sets: &mut [PimpCast]| {
            for set in sets.iter_mut() {
                set.frame(16, &mut Canvas { w: W, h: H, px: &mut px });
            }
        };
        // Two on the forecast, one tuned in again; the third on another channel for now.
        while sets[0].on < BOOT + 12_000 {
            frame(&mut sets[..2]);
            sets[2].clock += 16;
            if sets[0].on == BOOT + 5_000 {
                sets[1].restart();
            }
        }
        assert!(sets[..2].iter().all(|s| matches!(s.last, Phase::Forecast(_))));
        assert!(sets[1].ask_crash(), "the second set's card");
        frame(&mut sets[..2]);
        sets[2].clock += 16;
        assert!(sets[..2].iter().all(|s| s.last == Phase::Glitch(16)), "both: {:?}", sets.iter().map(|s| s.last).collect::<Vec<_>>());
        // The third tunes in now: the box is down, so it's down there too, as far into it as the others, and its key can't be pressed.
        sets[2].restart();
        frame(&mut sets[..]);
        assert!(sets.iter().all(|s| s.last == Phase::Glitch(32)), "all: {:?}", sets.iter().map(|s| s.last).collect::<Vec<_>>());
        assert!(!key_of(&sets[2]).0 && !sets[2].ask_crash());
    }

    #[test]
    fn sets_on_the_channel_crash_together_when_its_due_and_the_card_with_them() {
        // One on since the box came on, one tuned in 20 s after, both with their cards up: the crash that's due comes on both at
        // once, and on both cards, and so does the boot after it.
        let mut sets = sets(2);
        let (mut a, mut b) = (vec![0; W * H * 4], vec![0; W * H * 4]);
        let mut feeds = [Feeder::new(), Feeder::new()];
        let mut both_down = 0;
        while sets[0].on < LOOP + BOOT + 2000 {
            sets[0].frame(16, &mut Canvas { w: W, h: H, px: &mut a });
            if sets[0].on < 20_000 {
                sets[1].clock += 16;
                continue;
            }
            sets[1].frame(16, &mut Canvas { w: W, h: H, px: &mut b });
            assert_eq!(sets[0].last, sets[1].last, "{} ms in", sets[0].on);
            // (The X's clock is the PC's own, which may tick between one set's drawing and the other's.)
            let x = matches!(sets[0].last, Phase::X(_));
            assert!(a == b || x, "the same picture, {} ms in", sets[0].on);
            for (set, feed) in sets.iter().zip(&mut feeds) {
                feed.draw(set.moment(WALL + set.clock));
                assert_eq!(feed.0.scene_shown(), set_shows(set.last).0, "the card shows what its set does");
            }
            assert!(feeds[0].pixels() == feeds[1].pixels() || x, "the same card, {} ms in", sets[0].on);
            both_down += usize::from(matches!(sets[0].last, Phase::Glitch(_)));
        }
        assert!(both_down > 100, "{both_down}");
    }

    /// Two sets on one box, one that stays and one that leaves at `leave` ms for `away` ms: whether they showed the same picture at
    /// every frame from the one coming back on, and what was on the screen when it came back.
    fn back_after(leave: i64, away: i64, until: i64) -> (bool, Phase) {
        let mut sets = sets(2);
        let (mut a, mut b) = (vec![0; W * H * 4], vec![0; W * H * 4]);
        let (mut same, mut back, mut was_away) = (true, None, false);
        while sets[0].on < until {
            sets[0].frame(16, &mut Canvas { w: W, h: H, px: &mut a });
            let on = sets[0].on;
            if (leave..leave + away).contains(&on) {
                sets[1].clock += 16;
                was_away = true;
                continue;
            }
            if was_away && back.is_none() {
                sets[1].restart();
            }
            sets[1].frame(16, &mut Canvas { w: W, h: H, px: &mut b });
            if was_away {
                back.get_or_insert(sets[1].last);
                same &= a == b && sets[0].last == sets[1].last;
            }
        }
        (same, back.expect("it came back"))
    }

    #[test]
    fn a_set_back_on_the_channel_after_five_seconds_shows_what_a_set_that_stayed_does() {
        // Leave a channel, come back five seconds later, and time's gone on there as if nobody'd left.
        // On the forecast: its crawl, its rain, its strip all where they'd be.
        let (same, back) = back_after(BOOT + 10_000, 5_000, BOOT + 25_000);
        assert!(same && matches!(back, Phase::Forecast(ms) if (14_900..15_100).contains(&ms)), "{back:?}");
        // Left as it crashed, back in its console's lines: there it is, and on through the boot to the forecast.
        let (same, back) = back_after(CRASH - 2_000, 5_000 + GLITCH + DARK, LOOP + BOOT + 2_000);
        assert!(same && matches!(back, Phase::Post(_)), "{back:?}");
        // Back in the X, then the blue, the roll and the boot.
        let (same, back) = back_after(CRASH + 1_000, GLITCH + DARK + POST + UNIX + 1_000, LOOP + BOOT + 2_000);
        assert!(same && matches!(back, Phase::X(_)), "{back:?}");
    }

    #[test]
    fn tuning_in_shows_the_forecast_on_and_no_boot() {
        // The box every set shares: whenever a set first tunes in, the forecast's on; a set tuned in later joins it where it is.
        let (mut first, mut px) = (PimpCast::new(), vec![0; W * H * 4]);
        first.set_clock(WALL);
        first.restart();
        assert!(first.frame(16, &mut Canvas { w: W, h: H, px: &mut px }));
        assert_eq!(first.last, Phase::Forecast(0));
        assert_eq!(at(&px, 19, 26), NAVY, "the forecast, not the boot's gray");
        let mut later = PimpCast::new();
        later.set_clock(WALL + 7_000);
        later.restart();
        later.frame(16, &mut Canvas { w: W, h: H, px: &mut px });
        assert_eq!(later.last, Phase::Forecast(7_000));
        // And its first crash comes 42 s into that run, as it always did: seen the first time anybody stays for it.
        later.set_clock(WALL + CRASH - BOOT);
        later.frame(16, &mut Canvas { w: W, h: H, px: &mut px });
        assert_eq!(later.last, Phase::Glitch(0));
    }

    #[test]
    fn the_set_and_its_feed_bring_the_same_crawl_item_in_at_the_same_moment() {
        let (mut cast, mut px, mut feed) = (alone(), vec![0; W * H * 4], Feeder::new());
        let mut deals = Vec::new();
        while cast.on < BOOT + 30_000 {
            cast.frame(16, &mut Canvas { w: W, h: H, px: &mut px });
            feed.draw(cast.moment(WALL + cast.on));
            if let Phase::Forecast(ms) = cast.last {
                let (set, fed) = (crawl_for(&mut cast.crawl, None), feed.0.crawl.as_ref().expect("the feed's crawl"));
                assert_eq!(feed.0.deal, cast.deal);
                let (a, b) = (set.going(cast.deal, ms, 1)[0], fed.going(feed.0.deal, ms, 1)[0]);
                assert_eq!((a.1, set.item(a.0)), (b.1, fed.item(b.0)), "{ms} ms in");
                deals.push(cast.deal);
            }
        }
        deals.dedup();
        assert_eq!(deals.len(), 1, "one deal a run");
        // Tuned in again, it's the same run, dealt the same; the next run, after the box's crash, is dealt anew.
        cast.restart();
        cast.clock += 5_000;
        cast.frame(16, &mut Canvas { w: W, h: H, px: &mut px });
        assert!(matches!(cast.last, Phase::Forecast(_)) && cast.deal == deals[0]);
        while !matches!(cast.last, Phase::Forecast(_)) || cast.on < LOOP + BOOT {
            cast.frame(16, &mut Canvas { w: W, h: H, px: &mut px });
        }
        assert_ne!(cast.deal, deals[0]);
    }

    #[test]
    fn a_card_opened_in_the_crash_breaks_up_the_forecast_as_it_froze() {
        // A set that watched the crash come and its card, open all along; and a card opened half a second into the glitch.
        let (mut cast, mut px, mut long) = (alone(), vec![0; W * H * 4], Feeder::new());
        while cast.on < CRASH + 500 {
            cast.frame(16, &mut Canvas { w: W, h: H, px: &mut px });
            long.draw(cast.moment(WALL + cast.on));
        }
        let mut new = Feeder::new();
        new.draw(cast.moment(WALL + cast.on));
        assert!(matches!(cast.last, Phase::Glitch(_)));
        let differ = long.pixels().chunks(4).zip(new.pixels().chunks(4)).filter(|(a, b)| a[..3] != b[..3]).count();
        // The same broken picture, but for what moved in the last frame before it froze (the crawl, the clock), which the card
        // that was open drew a frame early.
        assert!(differ < FEED_W * FEED_H / 25, "the same broken picture: {differ} of {} differ", FEED_W * FEED_H);
        // Where before it broke up the programme's bare frame: most of what's on it would have been missing.
        let mut was = feed::Feed::new();
        was.draw(WALL + cast.on, cast.last, None);
        let missing = long.pixels().chunks(4).zip(was.pixels().chunks(4)).filter(|(a, b)| a[..3] != b[..3]).count();
        assert!(missing > differ * 2, "{missing} against {differ}");
    }

    /// The sets' pictures, hashed by what's on them, at the sets' sizes, one line a group, into `PMS_THC_SET_HASHES` (a file), to
    /// compare before and after a change: a box on its own clock from tuning in, through a crash and the boot after it, and the X's
    /// desktop at a fixed time of day (its clock is the PC's). Nothing without the file.
    #[test]
    #[ignore = "writes hashes, for comparing"]
    fn set_hashes() {
        let Some(out) = std::env::var_os("PMS_THC_SET_HASHES").map(std::path::PathBuf::from) else { return };
        let fnv = |h: &mut u64, bytes: &[u8]| {
            for b in bytes {
                *h = (*h ^ u64::from(*b)).wrapping_mul(0x100_0000_01b3);
            }
        };
        let mut lines = Vec::new();
        for (w, h) in [(64, 48), (85, 48), (113, 64), (128, 96), (170, 96)] {
            let mut groups: std::collections::BTreeMap<&str, u64> = std::collections::BTreeMap::new();
            let (mut cast, mut px) = (alone(), vec![0u8; w * h * 4]);
            let mut crashed = false;
            while cast.on < 2 * LOOP + 6000 {
                if !cast.frame(33, &mut Canvas { w, h, px: &mut px }) {
                    continue;
                }
                let group = match cast.last {
                    Phase::Boot(_) if crashed => "boot-after-crash",
                    Phase::Boot(_) => "boot",
                    Phase::Forecast(_) => "forecast-above-crawl",
                    Phase::Glitch(_) => "glitch",
                    Phase::Dark(_) => "dark",
                    Phase::Post(_) => "post",
                    Phase::Unix(_) => "unix",
                    Phase::X(_) => continue,
                    Phase::Blue(_) => "blue",
                    Phase::Roll(_) => "roll",
                };
                crashed |= matches!(cast.last, Phase::Roll(_));
                let split = if group == "forecast-above-crawl" { h * 42 / 48 * w * 4 } else { px.len() };
                fnv(groups.entry(group).or_insert(0xcbf2_9ce4_8422_2325), &px[..split]);
                if split < px.len() {
                    fnv(groups.entry("forecast-crawl").or_insert(0xcbf2_9ce4_8422_2325), &px[split..]);
                }
            }
            let when = windows::Win32::Foundation::SYSTEMTIME { wYear: 2025, wMonth: 12, wDayOfWeek: 3, wDay: 10, wHour: 0, wMinute: 5, wSecond: 40, wMilliseconds: 0 };
            let shape = logo();
            for ms in (0..XORG).step_by(33) {
                px.fill(0);
                xdesk::draw(&mut Canvas { w, h, px: &mut px }, &shape, ms, &when);
                let group = if ms < xdesk::CARD { "x-before-renderer" } else { "x-renderer" };
                fnv(groups.entry(group).or_insert(0xcbf2_9ce4_8422_2325), &px);
            }
            lines.extend(groups.iter().map(|(group, hash)| format!("{group} {w}x{h}: {hash:016x}")));
        }
        std::fs::write(out, lines.join("\n") + "\n").unwrap();
    }
}
