//! P&D's idents, out of each break back into BAD MONEY, four seconds of the network's own; and its bump, BREAKING NOISE.
//!
//! - **THE COIN**: a gold coin flips in out of the dark and lands face on, P&D slammed on it: FIRST IN PUMP. FIRST IN DUMP.
//! - **THE PUMP**: a bicycle pump blows a green arrow up like a balloon, three strokes, bigger and bigger, until it pops into a
//!   shower of dollar bills: WE PUMP. YOU DUMP.
//! - **THE RIDE**: P&D's little car clanks up a stock chart as if it were a roller coaster, over the top, and straight down the
//!   cliff into a pool of gold coins: HOLD ON. OR DON'T.
//! - **BREAKING NOISE**: the sirens, the globe, the red, BREAKING NOISE slammed in as every channel slammed its breaking news;
//!   and then, stamped: NOTHING HAPPENED. MORE AS IT DOESN'T HAPPEN.
//!
//! The idents are dealt round by the loop, one after each break: over three loops, each of them twice. Each is a list of cues
//! (cue.rs), from which what's drawn, the jolts and the pace all come.

use super::cue::{self, Cue, Hit, cue};
use super::draw::{Img, Role, Sprite, chrome_width, fill, oval, role};
use super::market::hash2;
use super::mograph::{Beast, INK, WHITE, beast, burst, coin, ease_out, glint, pen, slam, stripes, sunburst, through, whoosh};
use super::package::{self as pk, Lay};
use super::show::{Ctx, Look};
use super::ticker::{GOLD, NAVY};
use crate::lang::money as t;

/// How long an ident is, and the bump.
pub(super) const LONG: i64 = 4000;
pub(super) const NOISE_LONG: i64 = 5000;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Ident {
    Coin,
    Pump,
    Ride,
}

const IDENTS: [Ident; 3] = [Ident::Coin, Ident::Pump, Ident::Ride];

/// Which ident follows loop `n`'s break `k`: round the three, two a loop.
pub(super) fn dealt(n: i64, k: u8) -> Ident {
    IDENTS[(n * 2 + i64::from(k)).rem_euclid(IDENTS.len() as i64) as usize]
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum CoinShot {
    Coin,
}

const COIN: [Cue<CoinShot>; 5] = [
    cue(0, CoinShot::Coin, 30, Hit::Cut),
    cue(1400, CoinShot::Coin, 30, Hit::Slam),
    cue(2000, CoinShot::Coin, 30, Hit::Slam),
    cue(2400, CoinShot::Coin, 30, Hit::Slam),
    cue(2700, CoinShot::Coin, 15, Hit::Calm),
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum PumpShot {
    Pump,
    Pop,
}

const PUMP: [Cue<PumpShot>; 6] = [
    cue(0, PumpShot::Pump, 30, Hit::Cut),
    cue(1900, PumpShot::Pop, 60, Hit::Flash),
    cue(2000, PumpShot::Pop, 60, Hit::Slam),
    cue(2600, PumpShot::Pop, 60, Hit::Slam),
    cue(3000, PumpShot::Pop, 30, Hit::Slam),
    cue(3300, PumpShot::Pop, 15, Hit::Calm),
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum RideShot {
    Climb,
    Drop,
    Splash,
}

const RIDE: [Cue<RideShot>; 6] = [
    cue(0, RideShot::Climb, 30, Hit::Cut),
    cue(1800, RideShot::Drop, 60, Hit::Cut),
    cue(2500, RideShot::Splash, 60, Hit::Slam),
    cue(3000, RideShot::Splash, 30, Hit::Slam),
    cue(3400, RideShot::Splash, 15, Hit::Slam),
    cue(3600, RideShot::Splash, 15, Hit::Calm),
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum NoiseShot {
    Alert,
    Nothing,
}

const NOISE: [Cue<NoiseShot>; 8] = [
    cue(0, NoiseShot::Alert, 30, Hit::Cut),
    cue(200, NoiseShot::Alert, 30, Hit::Slam),
    cue(500, NoiseShot::Alert, 30, Hit::Slam),
    cue(2300, NoiseShot::Nothing, 15, Hit::Flash),
    cue(2500, NoiseShot::Nothing, 15, Hit::Slam),
    cue(3600, NoiseShot::Nothing, 60, Hit::Cut),
    cue(3700, NoiseShot::Nothing, 15, Hit::Calm),
    cue(4900, NoiseShot::Nothing, 60, Hit::Cut),
];

/// When the bump's headline bar slides in, and how long it stays: its cues' two cuts, the way in and the way out.
const NOISE_BAR: (i64, i64) = (3600, NOISE_LONG - 3600);

pub(super) fn pace(which: Ident, ms: i64) -> u32 {
    match which {
        Ident::Coin => cue::pace(&COIN, ms),
        Ident::Pump => cue::pace(&PUMP, ms),
        Ident::Ride => cue::pace(&RIDE, ms),
    }
}

pub(super) fn noise_pace(ms: i64) -> u32 {
    cue::pace(&NOISE, ms)
}

/// They fill the screen, as an ident does: nothing round them; their slams jolt it.
pub(super) fn look(which: Ident, ms: i64, lay: &Lay, seed: u32) -> Look {
    let amp = 2 * lay.u;
    let shake = match which {
        Ident::Coin => cue::jolt(&COIN, ms, amp, seed),
        Ident::Pump => cue::jolt(&PUMP, ms, amp, seed),
        Ident::Ride => cue::jolt(&RIDE, ms, amp, seed),
    };
    Look { shake, ..Look::default() }
}

pub(super) fn noise_look(ms: i64, lay: &Lay, seed: u32) -> Look {
    Look { shake: cue::jolt(&NOISE, ms, 2 * lay.u, seed), ..Look::default() }
}

/// Draws ident `which`, `ms` into it, over the whole screen.
pub(super) fn draw(which: Ident, c: &mut Ctx, img: &mut Img, ms: i64) {
    let lay = c.lay;
    match which {
        Ident::Coin => {
            coin_ident(img, &lay, ms);
            cue::wash(img, &COIN, ms);
        }
        Ident::Pump => {
            pump_ident(img, &lay, ms, c.ep.seed);
            cue::wash(img, &PUMP, ms);
        }
        Ident::Ride => {
            ride_ident(img, &lay, ms, c.ep.seed);
            cue::wash(img, &RIDE, ms);
        }
    }
}

/// The network's name slammed big, its middle at (`cx`, `cy`), as much of the screen as `most` of its dots, `since` its slam;
/// and a glint across it a beat after.
fn name(img: &mut Img, lay: &Lay, cx: i32, cy: i32, most: i32, since: i64) {
    let du = lay.fits("P&D", most);
    pk::slam_title(img, "P&D", du, cx, cy, since, 350);
}

/// A tag line under the name, slammed: in the captions' face, white edged in ink, `since` its slam.
fn tag(img: &mut Img, lay: &Lay, said: &str, cy: i32, since: i64) {
    let Some(k) = slam(since) else { return };
    let _caption = role(Role::Caption);
    let d = lay.fit(&[said], lay.u);
    let s = Sprite::plain(said, d, WHITE, INK);
    s.draw_scaled(img, lay.w / 2, cy, k);
}

fn coin_ident(img: &mut Img, lay: &Lay, ms: i64) {
    let (w, h) = (lay.w as f32, lay.h as f32);
    let (_, t) = cue::shot(&COIN, ms);
    let slams = cue::hits(&COIN, ms, Hit::Slam);
    sunburst(img, w / 2.0, h * 0.4, 16.0, t as f32 * 0.0004, NAVY, [24, 44, 110], 0, lay.h);
    // Out of the dark, spinning, slower and slower until it's face on.
    let k = ease_out(through(t, 1400));
    let r = h * 0.3 * ease_out(through(t, 700)).max(0.05);
    coin(img, w / 2.0, h * 0.4, r, (1.0 - k) * 6.0 * std::f32::consts::PI + std::f32::consts::FRAC_PI_2 * (1.0 - k), lay.u);
    if let Some(at) = slams.first() {
        name(img, lay, lay.w / 2, (h * 0.4) as i32, 2, t - at);
    }
    let (y1, y2) = ((h * 0.76) as i32, (h * 0.76) as i32 + 7 * lay.u);
    if let Some(at) = slams.get(1) {
        tag(img, lay, t::IDENT_COIN_1.t(), y1, t - at);
    }
    if let Some(at) = slams.get(2) {
        tag(img, lay, t::IDENT_COIN_2.t(), y2, t - at);
    }
}

/// The green arrow, as big as `k` (0 to 1) of its most, its foot's middle at (`cx`, `foot`): a balloon blown up.
fn balloon(img: &mut Img, cx: f32, foot: f32, s: f32, k: f32) {
    let s = s * (0.3 + 0.7 * k);
    let (hw, tall) = (s * 0.55, s);
    fill(img, &[(cx - hw * 0.45, foot), (cx + hw * 0.45, foot), (cx + hw * 0.45, foot - tall * 0.5), (cx + hw, foot - tall * 0.5), (cx, foot - tall), (cx - hw, foot - tall * 0.5), (cx - hw * 0.45, foot - tall * 0.5)], [40, 200, 70]);
    fill(img, &[(cx - hw * 0.3, foot - tall * 0.55), (cx - hw * 0.1, foot - tall * 0.85), (cx - hw * 0.05, foot - tall * 0.6)], [170, 255, 180]);
}

fn pump_ident(img: &mut Img, lay: &Lay, ms: i64, seed: u32) {
    let (w, h, u) = (lay.w as f32, lay.h as f32, lay.u as f32);
    let (shot, t) = cue::shot(&PUMP, ms);
    let slams = cue::hits(&PUMP, ms, Hit::Slam);
    img.rect_v(0, 0, lay.w, lay.h, [16, 30, 70], [4, 8, 24]);
    // A chart's grid behind it.
    for gx in 1..8 {
        img.rect_mix((gx as f32 * w / 8.0) as i32, 0, 1, lay.h, [60, 90, 160], 0.4);
    }
    for gy in 1..6 {
        img.rect_mix(0, (gy as f32 * h / 6.0) as i32, lay.w, 1, [60, 90, 160], 0.4);
    }
    match shot {
        PumpShot::Pump => {
            // Three strokes, each pushing the handle down and blowing the arrow up a third more.
            let stroke = (t / 600).min(2);
            let into = (t - stroke * 600) as f32 / 600.0;
            let down = if into < 0.5 { into * 2.0 } else { 2.0 - into * 2.0 };
            let blown = (stroke as f32 + ease_out(into.min(0.5) * 2.0)) / 3.0;
            let (px, foot) = (w * 0.2, h * 0.9);
            fill(img, &[(px - w * 0.05, foot), (px + w * 0.05, foot), (px + w * 0.05, foot - h * 0.04), (px - w * 0.05, foot - h * 0.04)], [60, 60, 70]);
            fill(img, &[(px - w * 0.025, foot - h * 0.04), (px + w * 0.025, foot - h * 0.04), (px + w * 0.025, foot - h * 0.45), (px - w * 0.025, foot - h * 0.45)], [200, 40, 40]);
            let top = foot - h * 0.45 - h * 0.18 * (1.0 - down);
            fill(img, &[(px - u * 0.5, foot - h * 0.45), (px + u * 0.5, foot - h * 0.45), (px + u * 0.5, top), (px - u * 0.5, top)], [180, 180, 190]);
            fill(img, &[(px - w * 0.08, top), (px + w * 0.08, top), (px + w * 0.08, top - h * 0.04), (px - w * 0.08, top - h * 0.04)], [30, 30, 30]);
            // The hose, across the foot to the arrow.
            fill(img, &[(px + w * 0.05, foot - h * 0.03), (w * 0.62, foot - h * 0.03), (w * 0.62, foot - h * 0.01 - u), (px + w * 0.05, foot - h * 0.01 - u)], [20, 20, 20]);
            balloon(img, w * 0.62, foot - h * 0.03, h * 0.75, blown);
        }
        PumpShot::Pop => {
            // The pop: a burst, and the bills flying out from where it was.
            if t < 400 {
                burst(img, w * 0.62, h * 0.5, h * 0.12, h * 0.4 * (0.5 + through(t, 200)), 12, [255, 240, 120], seed);
            }
            let fly = through(t, 900);
            for i in 0..10u32 {
                let a = i as f32 / 10.0 * std::f32::consts::TAU + (hash2(seed, i) % 50) as f32 / 100.0;
                let r = h * 0.6 * ease_out(fly);
                let bill = beast(Beast::Bill, lay.u, (t / 66) as usize + i as usize);
                bill.draw(img, (w * 0.62 + a.cos() * r) as i32 - bill.w / 2, (h * 0.5 + a.sin() * r + fly * fly * h * 0.3) as i32 - bill.h / 2);
            }
            if let Some(at) = slams.first() {
                name(img, lay, lay.w / 2, (h * 0.36) as i32, 3, t - at);
            }
            let y = (h * 0.68) as i32;
            if let Some(at) = slams.get(1) {
                tag(img, lay, t::IDENT_PUMP_1.t(), y, t - at);
            }
            if let Some(at) = slams.get(2) {
                tag(img, lay, t::IDENT_PUMP_2.t(), y + 7 * lay.u, t - at);
            }
        }
    }
}

/// The ride's track, its points: a stock's line up, in jags, to its top (the third from last), the cliff down, and on along the
/// foot of it.
fn track(w: f32, h: f32, seed: u32) -> Vec<(f32, f32)> {
    let mut pts = vec![(w * 0.14, h * 0.86)];
    for i in 1..8u32 {
        let x = w * (0.14 + 0.075 * i as f32);
        let up = h * (0.86 - 0.08 * i as f32) + if i % 2 == 0 { h * 0.05 } else { 0.0 } + (hash2(seed ^ 0x77, i) % 4) as f32 * h * 0.01;
        pts.push((x, up));
    }
    pts.push((w * 0.74, h * 0.18));
    pts.push((w * 0.8, h * 0.95));
    pts.push((w * 1.0, h * 0.95));
    pts
}

/// Where along `pts` the point `f` is, counting its points from 0, between them in a straight line.
fn along(pts: &[(f32, f32)], f: f32) -> (f32, f32) {
    let f = f.clamp(0.0, (pts.len() - 1) as f32);
    let i = (f.floor() as usize).min(pts.len() - 2);
    let s = f - i as f32;
    (pts[i].0 + (pts[i + 1].0 - pts[i].0) * s, pts[i].1 + (pts[i + 1].1 - pts[i].1) * s)
}

fn ride_ident(img: &mut Img, lay: &Lay, ms: i64, seed: u32) {
    let (w, h, u) = (lay.w as f32, lay.h as f32, lay.u as f32);
    let (shot, t) = cue::shot(&RIDE, ms);
    let slams = cue::hits(&RIDE, ms, Hit::Slam);
    img.rect_v(0, 0, lay.w, lay.h, [30, 10, 60], [8, 4, 20]);
    let pts = track(w, h, seed);
    // The pool of coins at the foot of the cliff.
    img.rect(((w * 0.8) as i32).max(0), (h * 0.9) as i32, lay.w, lay.h, [200, 150, 30]);
    let th = u.max(1.0);
    pen(img, &pts, 1.0, (u * 0.5).max(0.8), GOLD);
    // Where the car is: clanking up, slower near the top; then down the cliff, faster and faster.
    let top = (pts.len() - 3) as f32;
    let at = match shot {
        RideShot::Climb => top * (1.0 - (1.0 - through(t, 1800)).powf(1.6)),
        RideShot::Drop => top + through(t, 700).powi(2),
        RideShot::Splash => top + 1.0,
    };
    let (cx, cy) = along(&pts, at);
    let car_w = (chrome_width("P&D", lay.u) + 2 * lay.u) as f32;
    if shot != RideShot::Splash {
        fill(img, &[(cx - car_w / 2.0, cy - th), (cx + car_w / 2.0, cy - th), (cx + car_w / 2.0, cy - th - 7.0 * u), (cx - car_w / 2.0, cy - th - 7.0 * u)], [200, 20, 30]);
        super::draw::chrome_text(img, "P&D", (cx - car_w / 2.0 + u) as i32, (cy - th - 6.0 * u) as i32, lay.u, INK);
        if shot == RideShot::Drop {
            whoosh(img, (cx - car_w / 2.0) as i32, (cy - 6.0 * u) as i32, (7.0 * u) as i32, 1, 0.8, seed);
        }
    } else {
        // The splash: coins thrown up, and the name.
        for i in 0..14u32 {
            let a = std::f32::consts::PI * (1.1 + 0.8 * (hash2(seed ^ 0x99, i) % 100) as f32 / 100.0);
            let v = h * (0.3 + (hash2(seed ^ 0x9a, i) % 40) as f32 / 100.0);
            let s = through(t, 900);
            let (x, y) = (w * 0.86 + a.cos() * v * s, h * 0.9 + a.sin() * v * s + s * s * h * 0.5);
            oval(img, x, y, (u * 1.5).max(1.0), (u * 1.5).max(1.0), [255, 210, 60]);
        }
        if let Some(at) = slams.first() {
            name(img, lay, lay.w / 2, (h * 0.34) as i32, 3, t - at);
        }
        let y = (h * 0.62) as i32;
        if let Some(at) = slams.get(1) {
            tag(img, lay, t::IDENT_RIDE_1.t(), y, t - at);
        }
        if let Some(at) = slams.get(2) {
            tag(img, lay, t::IDENT_RIDE_2.t(), y + 7 * lay.u, t - at);
        }
        if (900..1300).contains(&t) {
            let s = Sprite::chrome("P&D", lay.fits("P&D", 3), INK);
            glint(img, &s, lay.w / 2 - s.w / 2, (h * 0.34) as i32 - s.h / 2, through(t - 900, 400));
        }
    }
}

/// BREAKING NOISE, `ms` in.
pub(super) fn noise(c: &mut Ctx, img: &mut Img, ms: i64) {
    let lay = c.lay;
    let seed = c.ep.seed;
    let (w, h, u) = (lay.w as f32, lay.h as f32, lay.u);
    let (shot, t) = cue::shot(&NOISE, ms);
    let slams = cue::hits(&NOISE, ms, Hit::Slam);
    match shot {
        NoiseShot::Alert => {
            stripes(img, 10 * u, (t / 33) as i32 * 3 * u, [150, 0, 0], [60, 0, 0], 0, lay.h);
            // The globe, turning: its meridians, as a news open had it.
            let (gx, gy, r) = (w / 2.0, h * 0.46, h * 0.3);
            oval(img, gx, gy, r, r, [20, 40, 120]);
            let turn = t as f32 * 0.002;
            for m in 0..6 {
                let a = (turn + m as f32 * std::f32::consts::PI / 6.0).rem_euclid(std::f32::consts::PI);
                let rx = r * a.cos().abs();
                let n = ((r * 5.0) as usize).max(48);
                for i in 0..n {
                    let s = i as f32 / n as f32 * std::f32::consts::TAU;
                    img.add((gx + rx * s.cos()) as i32, (gy + r * s.sin()) as i32, [120, 200, 255], 0.9);
                }
            }
            for l in 1..4 {
                let y = gy - r + l as f32 * r / 2.0;
                let half = (r * r - (y - gy) * (y - gy)).max(0.0).sqrt();
                img.rect_mix((gx - half) as i32, y as i32, (2.0 * half) as i32, 1, [120, 200, 255], 0.7);
            }
            // The sirens, red and blue by turns.
            let on = (t / 200) % 2 == 0;
            oval(img, w * 0.08, h * 0.1, (3 * u) as f32, (3 * u) as f32, if on { [255, 40, 40] } else { [60, 10, 10] });
            oval(img, w * 0.92, h * 0.1, (3 * u) as f32, (3 * u) as f32, if on { [20, 20, 80] } else { [60, 120, 255] });
            cue::title_card(img, &lay, lay.h, t, [(t::NOISE_1.t(), 2), (t::NOISE_2.t(), 3)], &slams);
        }
        NoiseShot::Nothing => {
            img.rect_v(0, 0, lay.w, lay.h, [70, 74, 86], [30, 32, 40]);
            for y in (0..lay.h).step_by((2 * u).max(2) as usize) {
                img.rect_mix(0, y, lay.w, 1, [0, 0, 0], 0.25);
            }
            if let Some(at) = slams.first() {
                let foot = lay.bottom - pk::headline_tall(&lay) - lay.t;
                cue::stamps(img, &lay, cue::clear(&lay), foot, t::NOISE_NOTHING.t(), (h * 0.4) as i32, 2, t - at, 150);
            }
            if let Some(k) = pk::slide(ms - NOISE_BAR.0, NOISE_BAR.1) {
                let tall = pk::headline_tall(&lay);
                pk::headline(img, &lay, lay.bottom - tall - lay.t, [t::NOISE_MORE_1.t(), t::NOISE_MORE_2.t()], k, seed);
            }
        }
    }
    cue::wash(img, &NOISE, ms);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_idents_and_the_bump_are_cues_and_each_ident_goes_twice_in_three_loops() {
        cue::check::cues("coin", &COIN, LONG);
        cue::check::cues("pump", &PUMP, LONG);
        cue::check::cues("ride", &RIDE, LONG);
        cue::check::cues("noise", &NOISE, NOISE_LONG);
        let mut seen = [0; 3];
        for n in 500..503 {
            assert_ne!(dealt(n, 0), dealt(n, 1), "two different idents a loop");
            for k in 0..2 {
                seen[IDENTS.iter().position(|i| *i == dealt(n, k)).unwrap_or(0)] += 1;
            }
        }
        assert_eq!(seen, [2, 2, 2]);
    }
}
