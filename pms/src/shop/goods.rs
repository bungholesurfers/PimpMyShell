//! What's sold, as things to look at: a box for each of the settings, printed on its front with what's in it, and the park's own for the park's
//! (iss/skate/bought.rs), each as big as the wheel takes.

use std::sync::OnceLock;

use super::{Item, Show};
use crate::feed::pic::{Rgb, mix};
use crate::iss::skate::bought;
use crate::tv::{glyph, text_width};
use pms_draw::solid::{self, Ctx, Mesh, Side, V3, all, color, cube, noise, textured};

const GOLD: Rgb = [255, 208, 64];
const GOLD_DARK: Rgb = [196, 120, 20];
const WHITE: Rgb = [250, 250, 246];
const INK: Rgb = [22, 10, 34];

/// Whether the dot at (`x`, `y`) of a line of the set's own letters is one of `text`'s: `x` in dots from its left, `y` down from its top.
pub(super) fn lettered(text: &str, x: f32, y: f32) -> bool {
    if x < 0.0 || !(0.0..5.0).contains(&y) {
        return false;
    }
    let (i, dot) = ((x / 4.0) as usize, (x % 4.0) as u32);
    dot < 3 && text.chars().nth(i).is_some_and(|c| glyph(c)[y as usize] >> (2 - dot) & 1 != 0)
}

/// How many dots a box's front is printed in, across and down.
const PRINT: (usize, usize) = (300, 408);
/// The fronts that hold still, printed once each, by their things' numbers.
static PRINTS: [OnceLock<Vec<Rgb>>; Item::ALL.len()] = [const { OnceLock::new() }; Item::ALL.len()];

/// The front of a box, `u` across it and `v` up it.
fn box_front(ctx: &Ctx, [n, _]: [i32; 2], u: f32, v: f32, _: V3) -> Rgb {
    let item = Item::of_number(n as usize).unwrap_or(Item::Comb);
    // The rings go on going out, but only where there are any.
    if item == Item::Rings && (0.13..0.76).contains(&v) {
        return picture(ctx.t, item, mix([168, 40, 120], [44, 12, 70], v), u - 0.5, (v - 0.42) * 1.36);
    }
    let (w, h) = PRINT;
    let print = PRINTS[item.number()].get_or_init(|| (0..w * h).map(|i| box_art(0.0, item, ((i % w) as f32 + 0.5) / w as f32, 1.0 - ((i / w) as f32 + 0.5) / h as f32)).collect());
    print[((1.0 - v) * h as f32).clamp(0.0, h as f32 - 1.0) as usize * w + (u * w as f32).clamp(0.0, w as f32 - 1.0) as usize]
}

/// What's on it: a picture of what's in the box, what it's called, and what it runs on. `t`: seconds, for what moves.
fn box_art(t: f32, item: Item, u: f32, v: f32) -> Rgb {
    let (name, top, bottom): (&str, Rgb, Rgb) = match item {
        Item::Comb => ("COMB", [24, 34, 66], [70, 130, 190]),
        Item::Rings => ("RINGS", [44, 12, 70], [168, 40, 120]),
        Item::Redneck => ("REDNECK", [30, 74, 40], [214, 176, 84]),
        _ => ("C A T", [18, 60, 120], [80, 190, 230]),
    };
    let ground = mix(bottom, top, v);
    // Its name across the top, as big as goes.
    let dots = text_width(name, 1) as f32;
    let dot = 0.86 / dots;
    let (x, y) = ((u - 0.07) / dot, (0.93 - v) * 1.36 / dot);
    if lettered(name, x, y) {
        return WHITE;
    }
    if lettered(name, x - 0.6, y - 0.6) {
        return INK;
    }
    // What it runs on, along the bottom.
    if v < 0.13 {
        let dot = 0.62 / text_width("PC CD-ROM", 1) as f32;
        return if lettered("PC CD-ROM", (u - 0.08) / dot, (0.105 - v) * 1.36 / dot) { INK } else { [236, 236, 230] };
    }
    picture(t, item, ground, u - 0.5, (v - 0.42) * 1.36)
}

/// The picture on it, over `ground`: `x` and `y` from its middle, as long each way.
fn picture(t: f32, item: Item, ground: Rgb, x: f32, y: f32) -> Rgb {
    let r = x.hypot(y);
    match item {
        Item::Comb => {
            // The comb, and what's gone through it: colours in no order above, and in stripes below.
            let bar = [[214, 40, 60], [240, 170, 40], [70, 190, 90], [60, 110, 220]][((x + 0.5) * 16.0) as usize % 4];
            let (cx, tooth) = (x.abs() < 0.4, (x * 24.0).rem_euclid(1.0) < 0.55);
            if cx && (0.02..0.12).contains(&y) || cx && tooth && (-0.12..0.03).contains(&y) {
                return if y > 0.1 { [70, 72, 82] } else { [26, 26, 32] };
            }
            if (0.12..0.4).contains(&y) && cx {
                let speck = noise(&[(x * 40.0) as i64, (y * 40.0) as i64]).rem_euclid(4) as usize;
                return [[214, 40, 60], [240, 170, 40], [70, 190, 90], [60, 110, 220]][speck];
            }
            if cx && (-0.34..-0.12).contains(&y) { bar } else { ground }
        }
        Item::Rings => {
            if r < 0.11 {
                return mix([255, 236, 150], GOLD_DARK, r / 0.11);
            }
            let wave = (r * 11.0 - t * 1.4).rem_euclid(1.0);
            if r < 0.46 && wave < 0.24 { mix(GOLD, ground, r / 0.46) } else { ground }
        }
        Item::Redneck => {
            // The cap: its crown, its white front, its bill.
            if (y + 0.06).abs() < 0.045 && x.abs() < 0.4 - (y + 0.06).abs() * 2.0 {
                return [150, 20, 30];
            }
            let crown = (x / 0.29).powi(2) + (y.max(-0.03) / 0.3).powi(2);
            if y > -0.03 && crown < 1.0 {
                if x.abs() < 0.15 && y < 0.2 {
                    return if lettered("YEP", (x + 0.11) / 0.021, (0.15 - y) / 0.021) { [150, 20, 30] } else { WHITE };
                }
                return if (x * 60.0).rem_euclid(3.0) < 1.0 || (y * 60.0).rem_euclid(3.0) < 1.0 { [150, 20, 30] } else { [214, 34, 46] };
            }
            ground
        }
        _ => {
            // Three keys, and what they spell.
            for (i, c) in ["C", "A", "T"].into_iter().enumerate() {
                let (kx, ky) = (x - (i as f32 - 1.0) * 0.29, y - 0.02);
                if kx.abs() < 0.13 && (-0.16..0.13).contains(&ky) {
                    if ky < -0.12 {
                        return [150, 154, 166];
                    }
                    let lit = kx.abs() < 0.1 && (-0.09..0.1).contains(&ky);
                    return if lettered(c, (kx + 0.05) / 0.034, (0.09 - ky) / 0.034) { INK } else if lit { WHITE } else { [206, 208, 216] };
                }
            }
            ground
        }
    }
}

/// The microwave's front: its window with something going round behind it, and its clock, which blinks.
fn oven_front(ctx: &Ctx, _: [i32; 2], u: f32, v: f32, _: V3) -> Rgb {
    if (0.05..0.68).contains(&u) && (0.14..0.86).contains(&v) {
        let (x, y) = ((u - 0.365) / 0.3, (v - 0.36) / 0.3);
        if x.abs() > 1.0 || !(-0.62..1.55).contains(&y) {
            return [26, 26, 30];
        }
        // The plate, and what's on it.
        let on = (x - (ctx.t * 1.6).sin() * 0.22) / 0.36;
        let hump = (1.0 - on * on).max(0.0).sqrt() * 0.46;
        if hump > 0.0 && (-0.12..hump - 0.1).contains(&y) {
            return mix([214, 150, 78], [255, 214, 140], (y / 0.4).clamp(0.0, 1.0));
        }
        return if (x / 0.9).powi(2) + ((y + 0.2) / 0.17).powi(2) < 1.0 { [230, 214, 160] } else { mix([150, 104, 40], [92, 60, 24], (y + 0.6) / 2.0) };
    }
    if (0.73..0.96).contains(&u) {
        if (0.7..0.86).contains(&v) {
            let lit = ctx.t.rem_euclid(1.0) < 0.6;
            return if lit && lettered("12:00", (u - 0.755) / 0.0098, (0.82 - v) / 0.016) { [90, 255, 150] } else { [10, 26, 18] };
        }
        let (kx, ky) = (((u - 0.73) / 0.23 * 3.0).fract(), ((v - 0.14) / 0.5 * 4.0).fract());
        return if (0.14..0.62).contains(&v) && (0.18..0.82).contains(&kx) && (0.2..0.8).contains(&ky) { [250, 250, 250] } else { [196, 198, 206] };
    }
    [226, 228, 234]
}

/// And its back, for when it's going round: slots to breathe through, its plate, and where its cord goes in.
fn oven_back(_: &Ctx, _: [i32; 2], u: f32, v: f32, _: V3) -> Rgb {
    const BODY: Rgb = [198, 200, 209];
    if (0.10..0.46).contains(&u) && (0.34..0.84).contains(&v) {
        return if ((v - 0.34) / 0.05).fract() < 0.46 { [44, 46, 54] } else { BODY };
    }
    if (0.60..0.90).contains(&u) && (0.50..0.82).contains(&v) {
        let (x, y) = ((u - 0.60) / 0.30, (0.82 - v) / 0.32);
        // Small print, too small to be any.
        let line = (y * 7.0) as i64;
        let ink = (0.08..0.92).contains(&x) && (0.3..0.75).contains(&(y * 7.0).fract()) && line > 0 && x < 0.5 + noise(&[line, 3]).rem_euclid(5) as f32 * 0.1 && noise(&[(x * 34.0) as i64, line]).rem_euclid(5) > 0;
        return if y < 0.14 { [200, 34, 40] } else if ink { [70, 72, 84] } else { [240, 240, 236] };
    }
    if (u - 0.75).hypot((v - 0.24) * 0.56) < 0.045 { [30, 30, 36] } else { BODY }
}

/// What's for sale as `show` has it, standing at the origin, as big as the wheel takes, `t` seconds into its time; `turn` is how far it's
/// about to be turned, for the one that won't have it.
pub(super) fn product(show: &Show, t: f32, turn: f32) -> Mesh {
    let item = show.item;
    if let Some(m) = super::wares::ware(show, t, turn) {
        return m;
    }
    match item {
        Item::For(thing) => {
            let mut m: Mesh = Vec::new();
            let how = bought::How {
                full: crate::iss::tank_of(&crate::iss::now()),
                look: -turn,
                // It counts from when it came on, and is taken off again at 23.
                clean: t as i64,
                record: crate::iss::skate::cleanest().max(t as i64),
                cover: bought::SHOWN_COVER + (t * 1000.0) as i64,
                near: true,
            };
            bought::thing(thing, t, &how, &mut m);
            let (round, high) = bought::size(thing);
            let k = (1.95 / high).min(1.12 / round);
            solid::place(&m, [k; 3], [0.0; 3], [0.0; 3])
        }
        Item::Microwave => {
            let mut m = cube([-0.98, 0.06, -0.5], [0.98, 1.16, 0.5], |s| {
                Some(match s {
                    Side::Front => textured(oven_front).unlit(),
                    Side::Back => textured(oven_back),
                    _ => color([206, 208, 216]),
                })
            }, false);
            m.extend(cube([0.38, 0.22, -0.58], [0.43, 1.0, -0.5], all(color([150, 154, 164])), false));
            for (x, z) in [(-0.8f32, -0.35f32), (0.8, -0.35), (-0.8, 0.35), (0.8, 0.35)] {
                m.extend(cube([x - 0.06, 0.0, z - 0.06], [x + 0.06, 0.06, z + 0.06], all(color(INK)), false));
            }
            m
        }
        _ => {
            let art = textured(box_front).with([item.number() as i32, 0]).unlit();
            let spine = match item {
                Item::Comb => [40, 70, 120],
                Item::Rings => [106, 26, 96],
                Item::Redneck => [96, 110, 56],
                _ => [40, 116, 168],
            };
            cube([-0.7, 0.0, -0.2], [0.7, 1.9, 0.2], |s| Some(if matches!(s, Side::Front | Side::Back) { art } else { color(spine) }), false)
        }
    }
}
