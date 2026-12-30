//! What's on when nothing plays: six boards, each with something to say and something of its own to say it with, nine seconds each.
//!
//! In the pop-out they move the whole time. A set's draws itself up in a second or so and then holds still, so that a channel nobody's
//! playing anything to costs nothing.

use std::f32::consts::{PI, TAU};

use super::look::{CREAM, DYES, INK, LABEL, LOUD, RED, WHITE, WIDE, cast_for, dye, logo, pulled, wrapped};
use crate::feed::motion::ease::{chance, frames, hop, lerp, out, past, smooth, span, sprung, thrown, wiggle};
use crate::feed::motion::ink::{Path, put};
use crate::feed::motion::letters::{Set, Word, word};
use crate::feed::motion::sheet::Sheet;
use crate::feed::motion::{How, Paint, Stage, faint, light, lit};
use crate::feed::pic::{Rgb, mix};
use crate::feed::{SCREEN_H, SCREEN_W, safe};
use crate::feed::shape::{Map, P};
use crate::lang::ph1 as t;
use std::rc::Rc;

/// Where words may be, in units: left, top, right and bottom.
fn safe_box() -> [f32; 4] {
    let r = safe::title(SCREEN_W, SCREEN_H);
    [r.x as f32, r.y as f32, r.right() as f32, r.bottom() as f32]
}

pub(super) const ALL: i64 = 6;

/// What a slate says in its `turn`th time up, and under that.
pub(super) fn said(turn: i64) -> (&'static str, &'static str) {
    match turn.rem_euclid(ALL) {
        0 => (t::SLATE_1.t(), t::SLATE_1_UNDER.t()),
        1 => (t::SLATE_2.t(), t::SLATE_2_UNDER.t()),
        2 => (t::SLATE_3.t(), t::SLATE_3_UNDER.t()),
        3 => (t::SLATE_4.t(), t::SLATE_4_UNDER.t()),
        4 => (t::SLATE_5.t(), t::SLATE_5_UNDER.t()),
        _ => (t::SLATE_6.t(), t::SLATE_6_UNDER.t()),
    }
}

/// What's kept from one to the next.
#[derive(Default)]
pub(super) struct Slates {
    crab: Option<Sheet>,
}

/// The slate for `turn`, `t` seconds in: all of the picture, but for the first third of a second, when it's still coming over the last.
pub(super) fn draw(s: &mut Stage, keep: &mut Slates, turn: i64, t: f32) {
    match turn.rem_euclid(ALL) {
        0 => podium(s, t),
        1 => record(s, t),
        2 => house(s, keep, t),
        3 => hat(s, t),
        4 => scale(s, t),
        _ => sign(s, t),
    }
    if s.small() {
        return;
    }
    // The name's in the corner.
    let [_, y0, x1, y1] = safe_box();
    let cap = 25.0;
    // On the first step of the podium, where there's one; and over the house, not on it.
    let (y, name, drop) = match turn.rem_euclid(ALL) {
        0 => (y1 - 1.36 * cap, INK, RED),
        2 => (y0, WHITE, RED),
        4 => (y1 - 1.36 * cap, WHITE, DYES[2]),
        _ => (y1 - 1.36 * cap, WHITE, RED),
    };
    let m = put(x1 - WIDE * cap, y, cap, 0.0);
    if name == WHITE {
        s.fill(&logo().all, &m.then(Map::shift(1.5, 2.0)), faint(INK, 0.4));
    }
    s.fill(&logo().all, &m, name);
    s.fill(&logo().drop, &m, drop);
}

// --- Words ------------------------------------------------------------------------------------------------------------------------------

/// A line of a block: its words, how tall, and where its top is.
struct Line {
    word: Rc<Word>,
    cap: f32,
    y: f32,
}

/// A block of them, how tall it is, and how much narrower than it was asked to be.
type Block = (Vec<Line>, f32, f32);

/// `text` set as a block `wide` across and no more than `tall`: as many lines as fill it best, each as big as makes it as wide as the others, one
/// right on top of the next. How tall it came to be, too, and how much narrower than asked.
fn block(text: &str, wide: f32, tall: f32) -> Rc<Block> {
    type Key = (String, i32, i32);
    thread_local!(static LAST: std::cell::RefCell<Option<(Key, Rc<Block>)>> = const { std::cell::RefCell::new(None) });
    let key = (text.to_string(), wide as i32, tall as i32);
    LAST.with_borrow_mut(|last| match last {
        Some((k, b)) if *k == key => b.clone(),
        _ => last.insert((key, Rc::new(set_as_a_block(text, wide, tall)))).1.clone(),
    })
}

fn set_as_a_block(text: &str, wide: f32, tall: f32) -> Block {
    const GAP: f32 = 9.0;
    let text = text.to_uppercase();
    let words: Vec<&str> = text.split_whitespace().collect();
    let cast = cast_for(&text, &LOUD);
    let each: Vec<f32> = words.iter().map(|w| word(cast, w, 0.015).wide).collect();
    let space = word(cast, "H H", 0.015).wide - 2.0 * word(cast, "H", 0.015).wide;
    let width = |a: usize, b: usize| (each[a..b].iter().sum::<f32>() + space * (b - a - 1) as f32).max(0.4);
    let mut best: Option<(f32, Vec<usize>, f32)> = None;
    // Every way to break it: there are few enough words for that.
    let n = words.len().min(9);
    for breaks in 0..1u32 << n.saturating_sub(1) {
        let mut ends: Vec<usize> = (1..n).filter(|i| breaks >> (i - 1) & 1 != 0).collect();
        ends.push(words.len());
        if ends.len() > 4 {
            continue;
        }
        let mut from = 0;
        let mut high = -GAP;
        let (mut most, mut least) = (0.0f32, f32::MAX);
        for &to in &ends {
            let cap = wide / width(from, to);
            high += cap + GAP;
            (most, least) = (most.max(cap), least.min(cap));
            from = to;
        }
        // As big as it can be; and no line a whisper under a shout.
        let k = (tall / high).min(1.0);
        let good = high.min(tall) * k.sqrt() - (most / least - 2.6).max(0.0) * 22.0;
        if best.as_ref().is_none_or(|b| good > b.0) {
            best = Some((good, ends, k));
        }
    }
    let Some((_, ends, k)) = best else { return (Vec::new(), 0.0, 1.0) };
    let (mut from, mut y, mut lines) = (0, 0.0, Vec::new());
    for to in ends {
        let word = word(cast, &words[from..to].join(" "), 0.015);
        let cap = wide / word.wide.max(0.4) * k;
        lines.push(Line { word, cap, y });
        (y, from) = (y + cap + GAP * k, to);
    }
    (lines, y - GAP * k, k)
}

/// A block's letters thrown in, a line at a time and each letter after the last: from below, past where it goes, and back.
fn thrown_in(s: &mut Stage, lines: &[Line], (x, y): P, m: Map, t: f32, ink: impl Fn(usize) -> Rgb, shade: Option<Rgb>) {
    for (n, line) in lines.iter().enumerate() {
        let from = n as f32 * frames(5.0);
        let place = |i: usize, t: f32| {
            let on = t - from - i as f32 * frames(1.0);
            let k = past(span(on, 0.0, frames(9.0)), 1.9);
            let l = &line.word.letters[i];
            Map([line.cap, 0.0, x + l.x * line.cap, 0.0, line.cap * k.max(0.0), y + line.y + line.cap * (1.0 - k)]).then(m)
        };
        for (i, l) in line.word.letters.iter().enumerate() {
            if t - from - i as f32 * frames(1.0) <= 0.0 {
                continue;
            }
            if let Some(c) = shade {
                s.fill(&l.path, &place(i, t).then(Map::shift(5.0, 6.0)), c);
            }
            s.moving(&l.path, t, |t| place(i, t), ink(n));
        }
    }
}

/// What's under it, on a strip along the bottom, from `t` on.
fn under(s: &mut Stage, text: &str, t: f32, strip: Rgb, ink: Rgb) {
    if s.small() || t <= 0.0 {
        return;
    }
    let [x0, _, x1, y1] = safe_box();
    let cap = 14.0;
    let lines = wrapped(&LABEL, text, (x1 - x0 - 110.0) / cap, 0.02);
    for (i, line) in lines.iter().enumerate() {
        let k = past(span(t, i as f32 * frames(3.0), frames(9.0)), 1.0);
        let wide = line.wide * cap + 24.0;
        let y = y1 - (lines.len() - i) as f32 * 29.0;
        let m = Map::shift((k - 1.0) * (x0 + wide + 20.0), 0.0);
        s.fill(&Path::rect(x0, y, wide, 29.5), &m, strip);
        s.say(line, (x0 + 12.0 + m.0[2], y + 8.0), cap, Set::Left, ink);
    }
}

// --- What they're drawn with --------------------------------------------------------------------------------------------------------------

/// All of the picture `c`, coming over whatever was there from one side: as a sheet's pulled across.
fn over(s: &mut Stage, c: Rgb, edge: Rgb, t: f32) -> bool {
    let k = thrown(span(t, 0.0, 0.34));
    let w = s.wide();
    if k >= 1.0 {
        s.ground(c);
        return true;
    }
    let x = w + 60.0 - (w + 130.0) * k;
    s.fill(&Path::of(vec![(x - 46.0, -4.0), (w + 4.0, -4.0), (w + 4.0, 484.0), (x, 484.0)]), &Map::ID, edge);
    s.fill(&Path::of(vec![(x - 16.0, -4.0), (w + 4.0, -4.0), (w + 4.0, 484.0), (x + 30.0, 484.0)]), &Map::ID, c);
    false
}

/// Dots, as in a print: bigger the further along they are from `from` to `to`.
fn halftone(s: &mut Stage, c: Rgb, from: P, to: P, pitch: f32) {
    if s.small() {
        return;
    }
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let l = dx * dx + dy * dy;
    let (w, mut all) = (s.wide(), Path::default());
    for j in 0..(480.0 / pitch) as i32 + 2 {
        for i in 0..(w / pitch) as i32 + 2 {
            let (x, y) = ((i as f32 + if j % 2 == 0 { 0.0 } else { 0.5 }) * pitch, j as f32 * pitch * 0.87);
            let r = (((x - from.0) * dx + (y - from.1) * dy) / l).clamp(0.0, 1.0) * pitch * 0.56;
            if r > 0.7 {
                all.runs.push((0..8).map(|a| a as f32 / 8.0 * TAU).map(|a| (x + a.cos() * r, y + a.sin() * r)).collect());
            }
        }
    }
    s.fill(&all, &Map::ID, c);
}

/// The crab, as a shape against the light.
fn crab(keep: &mut Slates) -> Option<&Sheet> {
    if keep.crab.is_none() {
        keep.crab = crate::tv::crab_mask(75).map(|(w, h, cover)| Sheet::new(w, h, |x, y| (INK, f32::from(cover[y * w + x]) / 255.0)));
    }
    keep.crab.as_ref()
}

// --- 1: first, and second ---------------------------------------------------------------------------------------------------------------

fn podium(s: &mut Stage, t: f32) {
    if !over(s, RED, DYES[2], t) {
        return;
    }
    halftone(s, lit(RED, -0.16), (0.0, 0.0), (0.0, 640.0), 15.0);
    let floor = 484.0;
    // A note's on the first step, and a mouse's pointer on the second: that's you.
    for (n, (x, wide, tall, c)) in [(s.wide() - 144.0, 116.0, 250.0, CREAM), (s.wide() - 262.0, 116.0, 178.0, DYES[2])].into_iter().enumerate() {
        let up = |t: f32| past(span(t, 0.30 + n as f32 * 0.12, 0.40), 1.3);
        let m = Map::shift(0.0, (1.0 - up(t)) * (tall + 40.0));
        let step = Path::rect(x, floor - tall, wide, tall + 90.0);
        s.fill(&pulled(&step, 26.0, -20.0), &m, lit(c, -0.5));
        s.fill(&Path::of(vec![(x, floor - tall), (x + 26.0, floor - tall - 20.0), (x + 26.0 + wide, floor - tall - 20.0), (x + wide, floor - tall)]), &m, lit(c, 0.30));
        s.fill(&step, &m, c);
        if !s.small() {
            let w = word(&LOUD, if n == 0 { "1" } else { "2" }, 0.0);
            s.fill(&w.path().moved(&put(-w.wide * 32.0, 0.0, 64.0, 0.0)), &Map::shift(x + wide / 2.0, floor - tall + 26.0).then(m), INK);
        }
        // Whoever's on it hops, the first one higher.
        let beat = (t * if n == 0 { 1.9 } else { 0.95 } + n as f32 * 0.4).fract();
        let on = span(t, 0.62 + n as f32 * 0.1, 0.3);
        let high = (beat * PI).sin().abs() * if n == 0 { 34.0 } else { 9.0 };
        let squash = 1.0 - 0.16 * (1.0 - span(beat, 0.0, 0.14)) - 0.10 * span(beat, 0.9, 0.1);
        let at = put(x + wide / 2.0 + 10.0, floor - tall - 10.0 - high - (1.0 - out(on)) * 330.0, 1.0, wiggle(n as u32, t, 1.2) * 0.12).then(m);
        let at = Map::scale(2.0 - squash, squash).then(at);
        let shape = if n == 0 {
            Path::svg("M-20 -10A17 13 0 1 0 8 -10V-66L34 -56V-34A17 13 0 0 0 26 -34A17 13 0 1 0 42 -24V-78L0 -94V-20A17 13 0 0 0 -8 -21Z")
        } else {
            Path::svg("M-16 -84V-16L0 -31L11 -4L24 -9L13 -35H35Z")
        };
        s.fill(&shape, &at.then(Map::shift(5.0, 6.0)), faint(INK, 0.4));
        s.fill(&Path::ribbon(&shape.runs[0].iter().copied().chain([shape.runs[0][0], shape.runs[0][1]]).collect::<Vec<_>>(), |_| 6.0), &at, INK);
        s.fill(&shape, &at, WHITE);
    }
    let block = block(said(0).0, 306.0, 270.0);
    if !s.small() {
        let sway = Map::scale(0.95, 0.95).about((74.0, 66.0)).then(Map::turn(-0.045 + 0.006 * (t * 1.1).sin()).about((200.0, 230.0)));
        thrown_in(s, &block.0, (74.0, 66.0), sway, t - 0.34, |n| if n < 2 { WHITE } else { DYES[2] }, Some(INK));
    }
    under(s, said(0).1, t - 1.1, INK, WHITE);
}

// --- 2: a record, and nobody at it ------------------------------------------------------------------------------------------------------

fn record(s: &mut Stage, t: f32) {
    if !over(s, DYES[4], CREAM, t) {
        return;
    }
    // In the pop-out the arm's inside action safe; a set shows all of it.
    let (cx, cy) = (s.wide() - if s.small() { 196.0 } else { 224.0 }, 238.0);
    // Rings going out from it, as if there were something to hear.
    for i in 0..5 {
        let k = (t * 0.16 + i as f32 / 5.0).fract();
        let r = 150.0 + k * 520.0;
        s.fill(&Path::ring((cx, cy), r, 26.0 * (1.0 - k * 0.4), 0.0, TAU), &Map::ID, faint(lit(DYES[4], 0.22), 0.7 * (1.0 - k)));
    }
    let come = sprung(t - 0.25, 1.3, 6.0);
    if come <= 0.0 {
        return;
    }
    let m = put(cx, cy, come, 0.0);
    s.fill(&Path::circle((9.0, 12.0), 168.0), &m, faint(INK, 0.35));
    s.fill(&Path::circle((0.0, 0.0), 168.0), &m, INK);
    if !s.small() {
        for r in [156.0f32, 149.0, 141.0, 130.0, 124.0, 113.0, 105.0, 96.0, 90.0, 79.0] {
            s.fill(&Path::ring((0.0, 0.0), r, 1.1, 0.0, TAU), &m, [62, 56, 78]);
        }
    }
    // Its shine stays where the lamp is; only the label shows that it turns.
    for a in [0.0f32, PI] {
        for (w, much) in [(0.30f32, 0.10f32), (0.17, 0.13), (0.07, 0.18)] {
            let a = a - 0.7;
            s.fill(&Path::of(vec![((a - w).cos() * 60.0, (a - w).sin() * 60.0), ((a - w).cos() * 164.0, (a - w).sin() * 164.0), (a.cos() * 167.0, a.sin() * 167.0), ((a + w).cos() * 164.0, (a + w).sin() * 164.0), ((a + w).cos() * 60.0, (a + w).sin() * 60.0)]), &m, faint(WHITE, much));
        }
    }
    let spin = t * 3.4;
    let label = Map::turn(spin).then(m);
    s.fill(&Path::circle((0.0, 0.0), 58.0), &m, RED);
    for i in 0..3 {
        s.fill(&Path::ring((0.0, 0.0), 51.0 - i as f32 * 5.0, 3.0, 0.0, PI * 0.8), &label, [DYES[1], DYES[2], CREAM][i]);
    }
    if !s.small() {
        s.fill(&logo().all.moved(&put(-WIDE * 11.0, 9.0, 22.0, 0.0)), &label, WHITE);
    }
    s.fill(&Path::circle((0.0, 0.0), 5.0), &m, CREAM);
    // The arm's up, and thinks about it.
    let arm = 0.20 + 0.10 * smooth(hop((t * 0.22).fract())) - (1.0 - out(span(t, 0.7, 0.5))) * 0.5;
    let pivot = Map::turn(arm).about((166.0, -168.0)).then(Map::shift(cx, cy));
    for (d, c) in [((8.0, 11.0), None), ((0.0, 0.0), Some(CREAM))] {
        let m = pivot.then(Map::shift(d.0, d.1));
        let look = |c: Option<Rgb>| c.map_or(faint(INK, 0.35), |c| c.into());
        s.fill(&Path::ribbon(&[(166.0, -168.0), (170.0, 6.0), (132.0, 74.0)], |_| 9.0), &m, look(c));
        s.fill(&Path::circle((166.0, -168.0), 25.0), &m, look(c));
        s.fill(&Path::of(vec![(143.0, 66.0), (127.0, 57.0), (106.0, 98.0), (121.0, 107.0)]), &m, look(c.map(|_| DYES[2])));
        if c.is_some() {
            s.fill(&Path::circle((166.0, -168.0), 12.0), &m, INK);
        }
    }
    if !s.small() {
        let block = block(said(1).0, 282.0, 284.0);
        thrown_in(s, &block.0, (64.0, 74.0), Map::ID, t - 0.4, |n| if n == 1 { DYES[2] } else { WHITE }, Some(INK));
    }
    under(s, said(1).1, t - 1.2, INK, WHITE);
}

// --- 3: people in a house ---------------------------------------------------------------------------------------------------------------

fn house(s: &mut Stage, keep: &mut Slates, t: f32) {
    if !over(s, DYES[5], DYES[1], t) {
        return;
    }
    s.ground(Paint::Along((0.0, 0.0), (0.0, 480.0), &[(0.0, [18, 20, 72]), (0.7, [70, 44, 132]), (1.0, [226, 90, 96])]));
    if !s.small() {
        for i in 0..40u32 {
            let on = 0.35 + 0.65 * chance(i, (t * 3.0) as u32);
            s.fill(&Path::circle((chance(i, 1) * s.wide(), chance(i, 2) * 260.0), 0.8 + 1.4 * chance(i, 3)), &Map::ID, faint(WHITE, on * 0.8));
        }
    }
    s.fill(&Path::circle((90.0, 420.0), 190.0), &Map::ID, faint([255, 210, 160], 0.14));
    s.fill(&Path::ellipse((300.0, 560.0), 520.0, 150.0), &Map::ID, INK);
    // It unfolds from the ground, floor by floor.
    let up = |n: f32| past(span(t, 0.28 + n * 0.13, 0.36), 1.4);
    let (x, floor) = (328.0, 446.0);
    let base = Map::scale(1.0, up(0.0).max(0.001)).about((0.0, floor));
    let wall = Path::rect(x, floor - 206.0, 252.0, 206.0);
    s.fill(&pulled(&wall, 22.0, -14.0), &base, lit(DYES[1], -0.55));
    s.fill(&wall, &base, DYES[1]);
    let roof = Map::shift(0.0, (1.0 - up(1.0)) * -360.0);
    s.fill(&Path::of(vec![(x - 28.0, floor - 204.0), (x + 126.0, floor - 316.0), (x + 280.0, floor - 204.0)]), &roof, RED);
    s.fill(&Path::of(vec![(x - 28.0, floor - 204.0), (x + 126.0, floor - 316.0), (x + 126.0, floor - 298.0), (x - 3.0, floor - 204.0)]), &roof, lit(RED, 0.25));
    s.fill(&Path::rect(x + 196.0, floor - 318.0, 28.0, 70.0), &roof, lit(RED, -0.35));
    // Somebody at every window, all of them talking at once.
    let lit_up = t > 0.75;
    let windows = [(x + 22.0, floor - 184.0), (x + 98.0, floor - 184.0), (x + 174.0, floor - 184.0), (x + 22.0, floor - 90.0), (x + 174.0, floor - 90.0)];
    let small = s.small();
    let crab = if small { None } else { crab(keep) };
    for (i, (wx, wy)) in windows.into_iter().enumerate() {
        let n = i as u32;
        let on = lit_up && (t < 1.2 || chance(n, (t * 0.8 + i as f32 * 0.37) as u32) > 0.18) && t > 0.75 + i as f32 * 0.09;
        let pane = Path::rect(wx, wy, 56.0, 64.0);
        s.fill(&Path::rect(wx - 5.0, wy - 5.0, 66.0, 74.0), &base, CREAM);
        s.fill(&pane, &base, if on { mix(DYES[2], [255, 240, 170], 0.5) } else { [44, 26, 70] });
        if on && let Some(crab) = crab {
            // Arms up, and up again: whatever it's about, it's everybody's business.
            let rant = (t * (5.0 + chance(n, 7) * 4.0) + chance(n, 8) * 6.0).sin();
            let w = 52.0;
            let h = crab.h as f32 * w / crab.w as f32;
            let m = Map::turn(rant * 0.16).then(Map::shift(wx + 28.0 + (t * 1.3 + i as f32).sin() * 5.0, wy + 66.0 - h * 0.42 + rant.abs() * -7.0));
            // A shape against the light, cut off by the frame.
            s.cut(&pane, crab, [-w / 2.0, -h / 2.0, w, h], &Shifted(m), How::Over, 1.0);
        }
        s.fill(&Path::rect(wx + 26.0, wy, 4.0, 64.0).and(Path::rect(wx, wy + 30.0, 56.0, 4.0)), &base, CREAM);
    }
    let door = Path::rect(x + 100.0, floor - 90.0, 52.0, 90.0);
    s.fill(&door, &base, DYES[4]);
    s.fill(&Path::circle((x + 142.0, floor - 44.0), 4.0), &base, DYES[2]);
    if !small {
        // A camera on a pole, that looks from one of them to the next.
        let pan = smooth((t * 0.5).fract() * 2.0).min(1.0) * if (t * 0.5) as i32 % 2 == 0 { 1.0 } else { -1.0 };
        let m = Map::turn(0.25 + pan * 0.22).then(Map::shift(276.0, 268.0));
        let rise = Map::shift(0.0, (1.0 - up(2.5)) * 260.0);
        s.fill(&Path::rect(272.0, 268.0, 8.0, 230.0), &rise, INK);
        let m = m.then(rise);
        s.fill(&Path::round(-34.0, -17.0, 56.0, 34.0, 5.0).and(Path::of(vec![(20.0, -9.0), (38.0, -16.0), (38.0, 16.0), (20.0, 9.0)])), &m, CREAM);
        if (t * 1.5).fract() < 0.6 {
            s.fill(&Path::circle((-24.0, -8.0), 4.5), &m, RED);
            s.glow.spot(m.at((-24.0, -8.0)), 16.0, light(RED, 0.8));
        }
        let block = block(said(2).0, 212.0, 296.0);
        thrown_in(s, &block.0, (64.0, 58.0), Map::ID, t - 0.45, |n| if n == 0 { DYES[2] } else { WHITE }, Some(INK));
        s.develop();
    }
    under(s, said(2).1, t - 1.3, RED, WHITE);
}

/// A sheet put somewhere a path isn't: the path's where it's drawn, and the sheet's looked up by this.
struct Shifted(Map);

impl crate::feed::motion::ink::Place for Shifted {
    fn at(&self, p: P) -> P {
        p
    }
}

impl crate::feed::motion::sheet::Flat for Shifted {
    fn back(&self) -> [f32; 9] {
        crate::feed::motion::sheet::Flat::back(&self.0)
    }
}

// --- 4: a man in a hat ------------------------------------------------------------------------------------------------------------------

fn hat(s: &mut Stage, t: f32) {
    if !over(s, DYES[2], INK, t) {
        return;
    }
    let (cx, cy) = (s.wide() - if s.small() { 172.0 } else { 190.0 }, 232.0);
    let turn = t * 0.16;
    for i in 0..18 {
        let a = turn + i as f32 / 18.0 * TAU;
        let r = 700.0 * out(span(t, 0.2, 0.5));
        s.fill(&Path::of(vec![(cx, cy), (cx + (a - 0.087).cos() * r, cy + (a - 0.087).sin() * r), (cx + (a + 0.087).cos() * r, cy + (a + 0.087).sin() * r)]), &Map::ID, DYES[1]);
    }
    s.fill(&Path::circle((cx, cy + 6.0), 158.0 * past(span(t, 0.28, 0.4), 1.6)), &Map::ID, RED);
    // A microphone on its stand, as if somebody were at it; and the hat, which comes down and bows.
    let up = past(span(t, 0.42, 0.42), 1.3);
    let rock = Map::turn((t * 2.6).sin() * 0.06 + 0.05).about((cx, 520.0)).then(Map::shift(0.0, (1.0 - up) * 420.0));
    for (d, shade) in [((9.0, 11.0), true), ((0.0, 0.0), false)] {
        let m = rock.then(Map::shift(d.0, d.1));
        let look = |c: Rgb| if shade { faint(INK, 0.35) } else { c.into() };
        s.fill(&Path::rect(cx - 5.0, 300.0, 10.0, 230.0), &m, look(INK));
        s.fill(&Path::of(vec![(cx - 24.0, 250.0), (cx + 24.0, 250.0), (cx + 13.0, 318.0), (cx - 13.0, 318.0)]), &m, look(INK));
        s.fill(&Path::round(cx - 43.0, 128.0, 86.0, 122.0, 42.0), &m, look(CREAM));
        if !shade {
            if !s.small() {
                for i in 0..7 {
                    let y = 150.0 + i as f32 * 14.0;
                    let half = (43.0f32 * 43.0 - (y - 189.0).abs().max(18.0).powi(2) * 0.42).max(100.0).sqrt() - 5.0;
                    s.fill(&Path::rect(cx - half, y, half * 2.0, 5.0), &m, lit(CREAM, -0.32));
                }
            }
            s.fill(&Path::rect(cx - 47.0, 186.0, 94.0, 15.0), &m, INK);
        }
    }
    let on = t - 0.95;
    let drop = if on < 0.0 { 1.0 } else { 1.0 - thrown(span(on, 0.0, 0.32)) };
    let bow = 0.10 + 0.20 * smooth(hop(span((t * 0.36).fract(), 0.3, 0.5)));
    let m = Map::turn(-bow).about((cx - 40.0, 150.0)).then(Map::shift(0.0, -drop * 330.0)).then(rock);
    let brim = Path::svg("M-96 0C-70 -13 70 -13 96 0C104 6 88 15 60 15H-60C-88 15 -104 6 -96 0Z").moved(&Map::shift(cx, 142.0));
    let crown = Path::svg("M-56 0C-60 -40 -50 -78 -34 -80C-16 -83 -8 -70 2 -70C14 -70 22 -84 38 -78C54 -70 60 -36 56 0Z").moved(&Map::shift(cx, 142.0));
    s.fill(&crown.clone().and(brim.clone()), &m.then(Map::shift(8.0, 10.0)), faint(INK, 0.35));
    s.fill(&crown, &m, INK);
    s.fill(&Path::of(vec![(cx - 57.0, 120.0), (cx + 57.0, 120.0), (cx + 56.0, 141.0), (cx - 56.0, 141.0)]), &m, DYES[4]);
    s.fill(&brim, &m, INK);
    if !s.small() {
        let block = block(said(3).0, 268.0, 300.0);
        thrown_in(s, &block.0, (72.0, 86.0), Map::turn(-0.05).about((190.0, 210.0)), t - 0.45, |_| INK, None);
    }
    under(s, said(3).1, t - 1.4, INK, DYES[2]);
}

// --- 5: how acid it is ------------------------------------------------------------------------------------------------------------------

fn scale(s: &mut Stage, t: f32) {
    // Yellow, for what it's about; and red all at once, for what it's come to.
    let bad = span(t, 3.4, 0.34);
    let c = if bad > 0.0 { RED } else { [250, 214, 60] };
    if bad > 0.0 && bad < 1.0 {
        s.ground([250, 214, 60]);
        s.fill(&Path::circle((s.wide() - 120.0, 330.0), thrown(bad) * 900.0), &Map::ID, RED);
    } else if !over(s, c, INK, t) {
        return;
    }
    let deep = lit(c, -0.13);
    halftone(s, deep, (640.0, 0.0), (0.0, 620.0), 15.0);
    let w = s.wide();
    // Tape along the top and the bottom, going by once it's red.
    let going = (t - 3.4).max(0.0) * 60.0;
    for y in [0.0f32, 452.0] {
        let k = out(span(t, 0.3, 0.3));
        let down = if y == 0.0 { -34.0 * (1.0 - k) } else { 34.0 * (1.0 - k) };
        s.fill(&Path::rect(-4.0, y - 4.0, w + 8.0, 34.0), &Map::shift(0.0, down), INK);
        let mut all = Path::default();
        for i in -2..(w / 44.0) as i32 + 2 {
            let x = i as f32 * 44.0 + going.rem_euclid(44.0);
            all.runs.push(vec![(x + 24.0, y - 4.0), (x + 46.0, y - 4.0), (x + 22.0, y + 30.0), (x, y + 30.0)]);
        }
        s.fill(&all, &Map::shift(0.0, down), if bad > 0.0 { WHITE } else { [250, 214, 60] });
    }
    // The scale, one to seven, and what's being pointed at.
    let small = s.small();
    let (left, top, each) = (62.0, 338.0, 62.0);
    if !small {
        for (i, dye) in DYES.into_iter().enumerate() {
            let k = past(span(t, 0.5 + i as f32 * 0.05, 0.26), 1.7);
            if k <= 0.0 {
                continue;
            }
            let here = if bad > 0.0 { i == 0 } else { i == 5 };
            let grow = if here { 1.0 + 0.10 * (t * 7.0).sin().abs() } else { 1.0 };
            let m = put(left + (i as f32 + 0.5) * each, top + 24.0, k * grow, 0.0);
            s.fill(&Path::rect(-29.0, -24.0, 58.0, 48.0), &m, WHITE);
            s.fill(&Path::rect(-26.0, -21.0, 52.0, 42.0), &m, dye);
            let n = word(&LOUD, &(i + 1).to_string(), 0.0);
            s.fill(&n.path().moved(&put(-n.wide * 12.0, -12.0, 24.0, 0.0)), &m, WHITE);
        }
        let from = left + 5.5 * each;
        let to = left + 0.5 * each;
        let x = lerp(from, to, past(span(t, 3.3, 0.4), 1.2));
        let y = top - 16.0 - (t * 5.0).sin().abs() * 9.0;
        let k = out(span(t, 0.95, 0.2));
        s.fill(&Path::of(vec![(x, y + 10.0), (x - 19.0, y - 18.0), (x + 19.0, y - 18.0)]), &Map::shift(0.0, (1.0 - k) * -60.0), faint(INK, k));
    }
    // A drop that shakes its head.
    let grow = sprung(t - 0.35, 1.6, 6.5) * if bad > 0.0 { 1.0 + 0.12 * hop(bad) } else { 1.0 };
    let no = if bad > 0.0 { (t * 16.0).sin() * 9.0 * (1.0 - span(t, 4.4, 0.6)) } else { 0.0 };
    let size = 370.0 * grow.max(0.001);
    let m = Map([size, 0.0, w - 122.0 - super::look::DROP.0 * size + no, 0.0, size, 196.0 - super::look::DROP.1 * size]);
    s.fill(&logo().drop, &m.then(Map::shift(8.0, 10.0)), faint(INK, 0.3));
    s.fill(&logo().drop, &m, if bad > 0.0 { WHITE } else { dye(0.72) });
    let ink = if bad > 0.0 { RED } else { INK };
    let blink = if (t * 0.7).fract() < 0.05 { 0.12 } else { 1.0 };
    for x in [-19.0f32, 19.0] {
        s.fill(&Path::ellipse((0.0, 0.0), 6.5, 9.5 * blink), &Map::shift(w - 122.0 + x + no * 1.3, 200.0), ink);
    }
    let mouth = if bad > 0.0 { Path::ring((0.0, 14.0), 13.0, 5.0, PI * 1.15, PI * 1.85) } else { Path::ring((0.0, -4.0), 13.0, 5.0, PI * 0.15, PI * 0.85) };
    s.fill(&mouth, &Map::shift(w - 122.0 + no * 1.3, 224.0), ink);
    if !small {
        let block = block(said(4).0, 332.0, 230.0);
        thrown_in(s, &block.0, (64.0, 62.0), Map::ID, t - 0.45, |_| if bad > 0.0 { WHITE } else { INK }, None);
    }
    under(s, said(4).1, t - 3.5, INK, WHITE);
}

// --- 6: your name in lights -------------------------------------------------------------------------------------------------------------

fn sign(s: &mut Stage, t: f32) {
    if !over(s, [52, 20, 84], DYES[1], t) {
        return;
    }
    let (mx, _) = s.middle();
    s.ground(Paint::Round((mx, 190.0), 480.0, &[(0.0, [122, 40, 132]), (0.6, [52, 20, 84]), (1.0, [20, 10, 42])]));
    // Searchlights, that have found nobody.
    for (i, x) in [90.0f32, 550.0].into_iter().enumerate() {
        let a = -PI / 2.0 + 0.42 * (t * 0.8 + i as f32 * 2.4).sin();
        s.fill(&Path::of(vec![(x - 7.0, 500.0), (x + a.cos() * 640.0 - 62.0, 500.0 + a.sin() * 640.0), (x + a.cos() * 640.0 + 62.0, 500.0 + a.sin() * 640.0), (x + 7.0, 500.0)]), &Map::ID, faint([255, 236, 190], 0.16));
    }
    let come = |t: f32| Map::shift(0.0, (sprung(t - 0.25, 1.1, 5.5) - 1.0) * 380.0);
    let m = come(t);
    let (x, y, w, h) = (76.0, 66.0, s.wide() - 152.0, 268.0);
    let small = s.small();
    // On two chains.
    if !small {
        for cx in [x + 60.0, x + w - 60.0] {
            for i in 0..16 {
                let at = y - 12.0 - i as f32 * 15.0;
                s.fill(&if i % 2 == 0 { Path::ring((cx, at), 6.0, 3.0, 0.0, TAU) } else { Path::rect(cx - 1.5, at - 9.0, 3.0, 18.0) }, &m, [196, 160, 96]);
            }
        }
    }
    s.fill(&Path::round(x + 9.0, y + 13.0, w, h, 26.0), &m, faint(INK, 0.5));
    s.fill(&Path::round(x, y, w, h, 26.0), &m, RED);
    s.fill(&Path::round(x + 26.0, y + 26.0, w - 52.0, h - 52.0, 10.0), &m, CREAM);
    // Bulbs all the way round, every third one lit, and which third goes round.
    let (iw, ih) = (w - 26.0, h - 26.0);
    let n = if small { 0 } else { 54 };
    let round = 2.0 * (iw + ih);
    for i in 0..n {
        let d = i as f32 / n as f32 * round;
        let (bx, by) = if d < iw { (d, 0.0) } else if d < iw + ih { (iw, d - iw) } else if d < 2.0 * iw + ih { (2.0 * iw + ih - d, ih) } else { (0.0, round - d) };
        let at = m.at((x + 13.0 + bx, y + 13.0 + by));
        let on = (i + (t * 9.0) as i32) % 3 == 0 && t > 0.9 && chance(i as u32, 5) > 0.04;
        s.fill(&Path::circle(at, 6.2), &Map::ID, if on { [255, 246, 200] } else { [128, 20, 34] });
        if on {
            s.glow.spot(at, 21.0, [0.85, 0.55, 0.16]);
        }
    }
    if small {
        // Too little for words: who it's for is a good question.
        let who = word(&LOUD, "?", 0.0);
        s.fill(&who.path().moved(&put(mx - who.wide * 66.0, y + h / 2.0 - 66.0, 132.0, 0.0)), &m, RED);
    } else {
        // A dashed line that goes round what isn't there yet; and what it'd say.
        let (iw, ih) = (w - 80.0, h - 80.0);
        let round = 2.0 * (iw + ih);
        let mut dashes = Path::default();
        let mut d = (t * 34.0).rem_euclid(24.0) - 24.0;
        while d < round {
            for (from, long, across) in [(0.0, iw, 0), (iw, ih, 1), (iw + ih, iw, 2), (2.0 * iw + ih, ih, 3)] {
                let (a, b) = ((d - from).clamp(0.0, long), (d + 13.0 - from).clamp(0.0, long));
                if b > a {
                    let (l, t) = (x + 40.0, y + 40.0);
                    let r = match across {
                        0 => Path::rect(l + a, t - 1.5, b - a, 3.0),
                        1 => Path::rect(l + iw - 1.5, t + a, 3.0, b - a),
                        2 => Path::rect(l + iw - b, t + ih - 1.5, b - a, 3.0),
                        _ => Path::rect(l - 1.5, t + ih - b, 3.0, b - a),
                    };
                    dashes = dashes.and(r);
                }
            }
            d += 24.0;
        }
        s.fill(&dashes, &m, faint(INK, 0.55));
        let block = block(said(5).0, iw - 44.0, ih - 40.0);
        let (high, k) = (block.1, block.2);
        let left = x + 62.0 + (iw - 44.0) * (1.0 - k) / 2.0;
        thrown_in(s, &block.0, (left, y + 40.0 + (ih - high) / 2.0), m, t - 0.75, |_| RED, None);
        s.develop();
    }
    under(s, said(5).1, t - 1.5, INK, DYES[2]);
}
