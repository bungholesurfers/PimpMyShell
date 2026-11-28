//! Channel 5, the PimpCast: a local-weather channel of the sort that ran on cable boxes, in a space this small only by
//! impression. It boots first, a logo tumbling on a gray screen over a band of the box's details, as the real thing did (at
//! the same rates, on the same three axes), and then shows the forecast, which is always the same. 42 seconds into a run of it,
//! the PC inside the box may crash and boot again, POST, FreeBSD and all, and the set rolls the picture back in. It's one box
//! for every set, crashing now and then rather than every time: the first is due at once, so it's seen the first time anybody
//! stays for it, and each one after waits a little longer than the one before, a minute more each time up to 5.9 (five nines,
//! if you squint).
//!
//! Drawn at 64 by 48, whatever size the screen is, and scaled up: its letters are three pixels wide. The crash is drawn at
//! the screen's own size, as its console's lines are far finer than that.

use crate::tv::{Canvas, glyph, text_width};

const W: usize = 64;
const H: usize = 48;
const BOOT: i64 = 3000;
/// The forecast only has rain and a crawl to move: this often is plenty.
const STEP: i64 = 66;
/// How fast the logo turns about each axis, in radians a millisecond.
const TURNS: [f32; 3] = [-0.9 / 1900.0, 0.8 / 1900.0, -0.7 / 1900.0];
const CRAWL: &str = "IT GON RAIN!   BRING YO UMBRELLA, PLAYA   69 AND DRIPPIN   ";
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

/// The strip along the top, the screen's whole width, `ms` into the forecast: the channel's initials, in the middle; and then
/// its name going by, which is longer than the screen (21 letters, where 16 fit), the letters that were struck out with a line
/// through them.
fn strip(c: &mut Canvas, ms: i64) {
    rect(c, 0, 0, W, 6, STRIP);
    let t = ms.rem_euclid(name_turn());
    if t < NAME_HOLDS {
        c.text(INITIALS, (W - text_width(INITIALS, 1)) / 2, 1, 1, WHITE, false);
        return;
    }
    // Where the name's left side is: off the right side at first, and its own width off the left at the last.
    let x0 = W as i64 - (t - NAME_HOLDS) / NAME_STEP;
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
const HEADLINE: [(char, [&str; 9]); 8] = [
    ('I', ["##", "##", "##", "##", "##", "##", "##", "##", "##"]),
    ('T', ["######", "######", "..##..", "..##..", "..##..", "..##..", "..##..", "..##..", "..##.."]),
    ('G', [".####.", "##..##", "##....", "##....", "##.###", "##..##", "##..##", "##..##", ".####."]),
    ('O', [".####.", "##..##", "##..##", "##..##", "##..##", "##..##", "##..##", "##..##", ".####."]),
    ('N', ["##...##", "###..##", "###..##", "####.##", "##.####", "##..###", "##..###", "##...##", "##...##"]),
    ('R', ["#####.", "##..##", "##..##", "##..##", "#####.", "####..", "##.##.", "##..##", "##..##"]),
    ('A', [".####.", "##..##", "##..##", "##..##", "######", "##..##", "##..##", "##..##", "##..##"]),
    ('!', ["##", "##", "##", "##", "##", "##", "..", "##", "##"]),
];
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

fn forecast(c: &mut Canvas, ms: i64) {
    sky(c);
    // Left: where, now, and the map.
    rect(c, 0, 6, 18, 6, YELLOW);
    c.text("HOOD", 1, 6, 1, INK, false);
    for y in 12..33 {
        rect(c, 0, y, 18, 1, mix([226, 234, 248], [132, 170, 226], (y - 12) as f32 / 21.0));
    }
    c.text("NOW", 1, 13, 1, INK, false);
    c.text("69", 0, 21, 2, INK, false);
    // The cloud, and its rain.
    for (x, y, w) in [(14usize, 13usize, 2usize), (13, 14, 4), (13, 15, 5), (13, 16, 5)] {
        rect(c, x, y, w, 1, WHITE);
    }
    let fall = (ms / 130) as usize;
    for (i, x) in [15usize, 17, 16].into_iter().enumerate() {
        let y = 18 + (fall + i * 5) % 13;
        rect(c, x, y, 1, 2, [60, 110, 200]);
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
    headline(c, "RAIN!", 17);
    rect(c, 18, 27, 46, 6, YELLOW);
    c.text("TODAY: WET", 19, 28, 1, INK, false);
    for (i, tall) in [6usize, 5, 3].into_iter().enumerate() {
        let x = 19 + i * 15;
        rect(c, x, 33, 14, 9, [88, 132, 206]);
        rect(c, x, 39, 14, 3, GOLD);
        rect(c, x + 1, 35, 5, 2, WHITE);
        rect(c, x + 9, 41 - tall, 4, tall, [176, 176, 184]);
    }
    strip(c, ms);
    // The crawl.
    rect(c, 0, 42, W, 6, [24, 24, 28]);
    let width = text_width(CRAWL, 1) as i64 + 1;
    let off = (ms / 45) % width;
    for pass in 0..2 {
        for (i, ch) in CRAWL.chars().enumerate() {
            let x = i as i64 * 4 - off + pass * width;
            if (0..W as i64 - 3).contains(&x) {
                c.text(&ch.to_string(), x as usize, 43, 1, WHITE, false);
            }
        }
    }
}

// Every so often the box underneath goes down, and what's seen is what its own screen would have shown: the picture going
// wrong as a framebuffer does, a PC's POST, FreeBSD booting, the program's blue screen, and the picture rolling back in as
// the set finds the signal again.

/// How long the loop runs before it may crash, from the boot.
const CRASH: i64 = 42_000;
/// After each crash, how long till the box may crash again, in ms: longer each time, then this long for good.
const QUIET: [i64; 6] = [60_000, 120_000, 180_000, 240_000, 300_000, 354_000];

/// When the box may crash next, and how many times it has: one box under every set.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Crashes {
    next: i64,
    n: usize,
}

impl Crashes {
    const FIRST: Crashes = Crashes { next: i64::MIN, n: 0 };

    /// Whether it crashes now, at `now` ms: if it's due, it does, and the next one's put off.
    fn now(&mut self, now: i64) -> bool {
        if now < self.next {
            return false;
        }
        self.next = now + (LOOP - CRASH) + QUIET[self.n.min(QUIET.len() - 1)];
        self.n += 1;
        true
    }
}

static CRASHES: std::sync::Mutex<Crashes> = std::sync::Mutex::new(Crashes::FIRST);
const GLITCH: i64 = 3000;
const DARK: i64 = 1000;
const POST: i64 = 3600;
const UNIX: i64 = 3600;
const BLUE: i64 = 1000;
const ROLL: i64 = 450;
const LOOP: i64 = CRASH + GLITCH + DARK + POST + UNIX + BLUE + ROLL;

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

/// What the screen shows at `t` into the loop.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Phase {
    Boot(i64),
    Forecast(i64),
    Glitch(i64),
    Dark(i64),
    Post(i64),
    Unix(i64),
    Blue(i64),
    Roll(i64),
}

fn phase(t: i64) -> Phase {
    let mut t = t.rem_euclid(LOOP);
    let phases = [Phase::Boot, Phase::Forecast, Phase::Glitch, Phase::Dark, Phase::Post, Phase::Unix, Phase::Blue];
    for (long, phase) in [BOOT, CRASH - BOOT, GLITCH, DARK, POST, UNIX, BLUE].into_iter().zip(phases) {
        if t < long {
            return phase(t);
        }
        t -= long;
    }
    Phase::Roll(t)
}

/// The glitch, from the forecast as it froze in `small`.
fn glitch(small: &[u8], out: &mut Canvas, ms: i64) {
    let (w, h) = (out.w, out.h);
    let (u, size) = ((h / H).max(1), w * h);
    // The frame as the card's memory has it, one pixel after another at the screen's size, and nothing past its end.
    let memory = |at: usize| -> [u8; 4] {
        if at >= size {
            return [0, 0, 0, 255];
        }
        let i = ((at / w * H / h) * W + at % w * W / w) * 4;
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

/// The PC's power-on self test: its BIOS, its memory counted, its drives found.
fn post(c: &mut Canvas, ms: i64) {
    c.fill(BLACK);
    let u = (c.h / H).max(1);
    let row = |r: usize| u + r * 6 * u;
    let x0 = c.w.saturating_sub(STAR_W * u);
    rosette(c, u, u, u);
    // The first two lines as far as they go before the logo, in whole letters.
    let fits = (x0.saturating_sub(10 * u) / (4 * u)).min(46);
    c.text(&"PIMPWARD MODULAR BIOS V4.20PG, A PIMPSTAR ALLY"[..fits], 10 * u, row(0), u, VGA_GRAY, false);
    c.text(&"COPYRIGHT (C) 1984-99, PIMPWARD SOFTWARE, INC."[..fits], 10 * u, row(1), u, VGA_GRAY, false);
    if ms >= 200 {
        c.text("PIMP-II CPU AT 420MHZ", u, row(2), u, VGA_GRAY, false);
    }
    if ms >= 400 {
        // Counted up a megabyte at a time, as it's found.
        let found = ((ms - 400) * 64 / 1300).min(64) as u32 * 1024;
        let mut line = *b"MEM TEST:      K OK";
        let mut n = found;
        for at in (10..15).rev() {
            line[at] = b'0' + (n % 10) as u8;
            n /= 10;
            if n == 0 {
                break;
            }
        }
        let shown = if found == 65536 && ms >= 1800 { line.len() } else { 16 };
        c.text(std::str::from_utf8(&line[..shown]).unwrap_or(""), u, row(3), u, VGA_GRAY, false);
    }
    if ms >= 2100 {
        c.text("HDD0: MACKDADDY 6.9G", u, row(4), u, VGA_GRAY, false);
    }
    if ms >= 2600 {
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

/// FreeBSD booting: the loader, its menu with the PIMPBOX's Purple Hat where FreeBSD has its daemon, then the kernel's lines and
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
        // The box of what to boot, left, and the hat, right: where FreeBSD's loader has them, on a screen that's 80 letters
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
            let bright = n < PROBES || hash2(DMESG + 1, n).is_multiple_of(9);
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

/// The picture rolling back in, `ms` into the roll: from below the screen to past its top, before it locks.
fn roll(small: &[u8], out: &mut Canvas, ms: i64) {
    let (w, h) = (out.w, out.h);
    let off = rolled(h, ms);
    for y in 0..h {
        let from = y as i64 - off;
        for x in 0..w {
            let p = if (0..h as i64).contains(&from) {
                let i = ((from as usize * H / h) * W + x * W / w) * 4;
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
        Phase::Post(ms) => (3 << 40) | (tenths(ms) << 8) | ((ms - 400).clamp(0, 1300) * 64 / 1300) as u64,
        Phase::Unix(ms) if ms < MENU => (4 << 40) | (tenths(ms) << 12) | u64::from(told(LOADER, ms * 3 / 2, LOADER_LINES)),
        Phase::Unix(ms) if ms < KERNEL => (5 << 40) | tenths(ms),
        Phase::Unix(ms) => (6 << 40) | (tenths(ms) << 12) | u64::from(told(DMESG, ms - KERNEL, 400)),
        Phase::Blue(ms) => (7 << 40) | tenths(ms),
        Phase::Roll(ms) => (8 << 40) | (rolled(h, ms) + h as i64) as u64,
        Phase::Boot(_) | Phase::Forecast(_) => 0,
    }
}

/// The channel: how long it's been on, when this run of the loop began, and when it crashed, if it's crashing, with the
/// forecast as it froze.
pub struct PimpCast {
    on: i64,
    begun: i64,
    crash: Option<(i64, i64)>,
    /// A box of its own, on a clock of its own that tuning in doesn't reset, rather than the one every set shares on the wall
    /// clock: for trying it.
    alone: Option<Crashes>,
    clock: i64,
    drawn: i64,
    /// Whether it's on the forecast, which only moves every `STEP`; the rest moves all the time.
    forecast: bool,
    /// What the crash last drew, and at what size.
    crashed: Option<(u64, usize, usize)>,
    shape: Vec<Option<[u8; 3]>>,
    small: Vec<u8>,
}

impl PimpCast {
    pub fn new() -> PimpCast {
        PimpCast { on: 0, begun: 0, crash: None, alone: None, clock: 0, drawn: -STEP, forecast: false, crashed: None, shape: logo(), small: vec![255; W * H * 4] }
    }

    /// How long until its next frame, in ms (0: the very next): the forecast's next step, and nothing sooner, as a crash isn't
    /// due between them.
    pub fn due(&self) -> i64 {
        if self.forecast { (STEP - (self.on - self.drawn)).max(0) } else { 0 }
    }

    /// Tuned in: it boots again. When the box crashes next isn't this set's to say.
    pub fn restart(&mut self) {
        self.on = 0;
        self.begun = 0;
        self.crash = None;
        self.drawn = -STEP;
        self.crashed = None;
    }

    /// Where it is now: in the boot or the forecast, so long into this run of the loop, or so long into a crash, as `phase` has it.
    fn now(&mut self) -> Phase {
        if let Some((at, _)) = self.crash {
            if self.on - at < LOOP - CRASH {
                return phase(CRASH + self.on - at);
            }
            // Rolled back in: the loop starts again.
            self.begun = at + (LOOP - CRASH);
            self.crash = None;
        }
        let t = self.on - self.begun;
        if t >= CRASH {
            let wall = if self.alone.is_some() { self.clock } else { pms_screen::now_ms() as i64 };
            let crashes = match &mut self.alone {
                Some(c) => c.now(wall),
                None => CRASHES.lock().is_ok_and(|mut c| c.now(wall)),
            };
            if crashes {
                self.crash = Some((self.on, t - BOOT));
                return Phase::Glitch(0);
            }
        }
        if t < BOOT { Phase::Boot(t) } else { Phase::Forecast(t - BOOT) }
    }

    /// Draws the next frame, if it's time for one.
    pub fn frame(&mut self, dt: i64, out: &mut Canvas) -> bool {
        self.on += dt;
        self.clock += dt;
        let now = self.now();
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
            Phase::Boot(ms) => boot(&mut c, &self.shape, ms),
            Phase::Forecast(ms) => {
                if self.on - self.drawn < STEP {
                    return false;
                }
                forecast(&mut c, ms);
            }
            Phase::Glitch(ms) => {
                forecast(&mut c, self.crash.map_or(CRASH - BOOT, |(_, froze)| froze));
                glitch(&self.small, out, ms);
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
            Phase::Blue(_) => {
                out.fill(BLUE_SCREEN);
                return true;
            }
            Phase::Roll(ms) => {
                boot(&mut c, &self.shape, 0);
                roll(&self.small, out, ms);
                return true;
            }
        }
        self.drawn = self.on;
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

    /// A cast with a box of its own, on its own clock, as the shared one would be at the start.
    fn alone() -> PimpCast {
        PimpCast { alone: Some(Crashes::FIRST), ..PimpCast::new() }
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
        for line in ["HEADEND 069", "UPTOWN CABLE", INITIALS, NAME, "TODAY: WET", "HOOD", "NOW", "69", CRAWL] {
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
    fn then_black_a_post_freebsd_and_blue() {
        let post = CRASH + GLITCH + DARK;
        let shots = watch(&[post - 500, post + 3000, post + POST + 500, post + POST + 3000, post + POST + UNIX + 500]);
        assert!(all(&shots[0], BLACK));
        assert!(some(&shots[1], VGA_GRAY) > 300, "its lines");
        assert!(some(&shots[1], VGA_YELLOW) > 4, "the PimpStar's star");
        assert!(some(&shots[1], BLACK) > W * H / 2);
        assert!(some(&shots[2], VGA_GRAY) > 20 && some(&shots[2], VGA_WHITE) == 0, "the loader");
        assert!(some(&shots[3], VGA_WHITE) > 100, "the kernel's lines, bright");
        assert!(all(&shots[4], BLUE_SCREEN));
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
        // Tuned in mid-crash: it boots.
        cast.restart();
        assert!(frame(&mut cast, 16));
        assert_eq!(at(&px, 1, 1), GRAY);
    }

    /// When, in ms on the box's clock, a set began to show each crash: watching the channel for `watch` ms at a time from each of
    /// `visits` (tuning in afresh each time), and somewhere else in between.
    fn crashes(visits: &[i64], watch: i64) -> Vec<i64> {
        let (mut cast, mut px, mut out) = (alone(), vec![0; W * H * 4], vec![]);
        for &visit in visits {
            cast.clock = visit;
            cast.restart();
            while cast.on < watch {
                let before = cast.crash;
                cast.frame(50, &mut Canvas { w: W, h: H, px: &mut px });
                if before.is_none() && cast.crash.is_some() {
                    out.push(cast.clock);
                }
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
        assert_eq!(crashed.len(), 13, "an hour of it: six getting further apart, then one every 6 min or so");
    }

    #[test]
    fn a_visit_sees_a_crash_only_when_one_is_due_and_the_first_visit_does() {
        // Back on the channel every three and a half minutes for 70 s, as Smart-o-Matic has it, for two hours.
        let visits: Vec<i64> = (0..35).map(|n| n * 210_000).collect();
        let crashed = crashes(&visits, 70_000);
        assert_eq!(crashed[0], CRASH, "the first visit");
        assert!(crashed.len() > 10 && crashed.len() < visits.len() * 2 / 3, "not every visit: {crashed:?}");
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
    fn the_hat_in_the_loaders_menu_is_all_on_the_screen_however_narrow_and_where_freebsd_has_it_on_a_wide_one() {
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
        // One that's 80 letters across, at a pixel a letter and at two: where FreeBSD has its daemon, from the 46th letter.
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
            forecast(&mut Canvas { w: W, h: H, px: &mut px }, ms);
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
}
