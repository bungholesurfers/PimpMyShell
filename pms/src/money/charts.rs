//! OFF HIS CHARTS: Max does technical analysis. A stock's chart draws itself, and then the telestrator (sports TV's pen on the
//! replay, yellow, going as the hand goes) finds the patterns in it, and draws them as what they're called: a head and
//! shoulders is a man's head and shoulders, with a tie; a cup and handle is a cup of coffee, steaming; the rocket is a rocket,
//! and the line goes straight up off the screen with it; the ski slope has a skier on it; the squiggle is a squiggle, and three
//! question marks. Three a loop, dealt from five. Then Max, at the desk: BUY THE SHAPE! Everything's said by the cues (cue.rs).

use super::calls::hand;
use super::cue::{self, Cue, Hit, cue};
use super::draw::{Img, Role, Sprite, role};
use super::market::hash2;
use super::mograph::{INK, pen, slam, through};
use super::package::{self as pk, Lay};
use super::show::{self, Ctx, Episode, Look};
use super::studio::{Arms, Mouth, Pose};
use crate::lang::money as t;

/// How long it is.
pub(super) const LONG: i64 = 16_000;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Shot {
    Card,
    Draw,
    Pattern(usize),
    Max,
}

const CUES: [Cue<Shot>; 16] = [
    cue(0, Shot::Card, 60, Hit::Cut),
    cue(100, Shot::Card, 60, Hit::Slam),
    cue(400, Shot::Card, 60, Hit::Slam),
    cue(1200, Shot::Card, 15, Hit::Calm),
    cue(2500, Shot::Draw, 60, Hit::Flash),
    cue(4000, Shot::Pattern(0), 60, Hit::Cut),
    cue(4900, Shot::Pattern(0), 15, Hit::Slam),
    cue(6800, Shot::Pattern(1), 60, Hit::Cut),
    cue(7700, Shot::Pattern(1), 15, Hit::Slam),
    cue(9600, Shot::Pattern(2), 60, Hit::Cut),
    cue(10_500, Shot::Pattern(2), 15, Hit::Slam),
    cue(12_400, Shot::Max, 30, Hit::Flash),
    cue(12_800, Shot::Max, 30, Hit::Slam),
    cue(14_000, Shot::Max, 60, Hit::Cut),
    cue(14_100, Shot::Max, 30, Hit::Calm),
    cue(15_900, Shot::Max, 60, Hit::Cut),
];

/// How long the chart takes to draw itself, and the pen a pattern; when the strap's up over Max (its cues' cut, to the end).
const DRAWING: i64 = 1500;
const PENNING: i64 = 800;
const STRAP: (i64, i64) = (14_000, LONG - 14_000);

/// The patterns the pen finds.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Pattern {
    Head,
    Cup,
    Rocket,
    Ski,
    Squiggle,
}

const PATTERNS: [(Pattern, t::Id); 5] =
    [(Pattern::Head, t::PATTERN_HEAD), (Pattern::Cup, t::PATTERN_CUP), (Pattern::Rocket, t::PATTERN_ROCKET), (Pattern::Ski, t::PATTERN_SKI), (Pattern::Squiggle, t::PATTERN_SQUIGGLE)];

/// Loop `n`'s `i`th pattern: three of the five, the next loop others.
fn pattern(n: i64, i: usize) -> (Pattern, t::Id) {
    PATTERNS[hand(PATTERNS.len(), 0x0c4a_4751, n, 3)[i.min(2)]]
}

/// Which stock's chart it is: the loop's third mover.
fn stock(ep: &Episode) -> usize {
    let movers = ep.snap.movers();
    movers.get(2).or(movers.first()).copied().unwrap_or(0)
}

pub(super) fn pace(ms: i64) -> u32 {
    cue::pace(&CUES, ms)
}

pub(super) fn look(ms: i64, ep: &Episode, lay: &Lay) -> Look {
    let (shot, _) = cue::shot(&CUES, ms);
    let max = shot == Shot::Max;
    Look { ticker: true, top_bar: max && lay.two, live: false, bug: max, shake: cue::jolt(&CUES, ms, 2 * lay.u, ep.seed), sink: 0 }
}

/// Where the chart is in the rows above `rows`: under its quote card, to a dot from the foot. (x, y, w, h).
fn area(lay: &Lay, rows: i32) -> (f32, f32, f32, f32) {
    let top = lay.top + 8 * lay.t;
    let (left, right) = if lay.fine() { (lay.left as f32, lay.right as f32) } else { (lay.u as f32, (lay.w - lay.u) as f32) };
    (left, top as f32, right - left, (rows - top - 2 * lay.u).max(1) as f32)
}

/// The chart's line, its points in the area (0 to 1 across and down): a walk of the stock's, up on the whole.
fn line(seed: u32) -> Vec<(f32, f32)> {
    let mut v = 0.7f32;
    (0..24u32)
        .map(|i| {
            v = (v - 0.022 + ((hash2(seed ^ 0xc4a7, i) % 1000) as f32 / 1000.0 - 0.5) * 0.16).clamp(0.12, 0.9);
            (i as f32 / 23.0, v)
        })
        .collect()
}

/// The chart: its grid, and its line drawn as far as `k` of the way.
fn chart(img: &mut Img, lay: &Lay, rows: i32, k: f32, seed: u32) -> Vec<(f32, f32)> {
    let (x, y, w, h) = area(lay, rows);
    img.rect_v(0, 0, lay.w, rows, [6, 16, 40], [2, 6, 18]);
    for i in 0..=8 {
        let gx = x + w * i as f32 / 8.0;
        img.rect_mix(gx as i32, y as i32, 1, h as i32, [40, 70, 130], 0.6);
    }
    for i in 0..=5 {
        let gy = y + h * i as f32 / 5.0;
        img.rect_mix(x as i32, gy as i32, w as i32, 1, [40, 70, 130], 0.6);
    }
    let pts: Vec<(f32, f32)> = line(seed).iter().map(|(a, b)| (x + a * w, y + b * h)).collect();
    pen(img, &pts, k, (lay.u as f32 * 0.5).max(0.6), [60, 240, 90]);
    pts
}

/// What the pen draws for a pattern, its strokes in the area (0 to 1 across and down), one after another.
fn strokes(p: Pattern, seed: u32) -> Vec<Vec<(f32, f32)>> {
    let ring = |cx: f32, cy: f32, r: f32| -> Vec<(f32, f32)> { (0..=16).map(|i| i as f32 / 16.0 * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2).map(|a| (cx + r * a.cos() * 0.75, cy + r * a.sin())).collect() };
    match p {
        Pattern::Head => vec![
            vec![(0.1, 0.95), (0.18, 0.66), (0.36, 0.58), (0.42, 0.52)],
            ring(0.5, 0.33, 0.2),
            vec![(0.58, 0.52), (0.64, 0.58), (0.82, 0.66), (0.9, 0.95)],
            vec![(0.44, 0.27), (0.45, 0.28)],
            vec![(0.55, 0.27), (0.56, 0.28)],
            vec![(0.43, 0.4), (0.5, 0.45), (0.57, 0.4)],
            vec![(0.46, 0.58), (0.5, 0.62), (0.54, 0.58), (0.52, 0.9), (0.5, 0.95), (0.48, 0.9), (0.46, 0.58)],
        ],
        Pattern::Cup => vec![
            vec![(0.18, 0.3), (0.2, 0.68), (0.32, 0.86), (0.56, 0.86), (0.68, 0.68), (0.7, 0.3), (0.18, 0.3)],
            vec![(0.7, 0.4), (0.84, 0.4), (0.86, 0.58), (0.69, 0.64)],
            vec![(0.34, 0.24), (0.38, 0.14), (0.34, 0.04)],
            vec![(0.5, 0.24), (0.54, 0.14), (0.5, 0.04)],
        ],
        Pattern::Rocket => vec![
            vec![(0.44, 0.8), (0.44, 0.32), (0.5, 0.08), (0.56, 0.32), (0.56, 0.8), (0.44, 0.8)],
            vec![(0.44, 0.64), (0.36, 0.8), (0.44, 0.8)],
            vec![(0.56, 0.64), (0.64, 0.8), (0.56, 0.8)],
            vec![(0.46, 0.84), (0.5, 0.99), (0.54, 0.84)],
            ring(0.5, 0.4, 0.05),
        ],
        Pattern::Ski => vec![
            vec![(0.05, 0.15), (0.95, 0.92)],
            ring(0.42, 0.3, 0.06),
            vec![(0.42, 0.36), (0.45, 0.5), (0.4, 0.58)],
            vec![(0.45, 0.5), (0.52, 0.55)],
            vec![(0.32, 0.5), (0.58, 0.68)],
            vec![(0.36, 0.38), (0.5, 0.42)],
        ],
        Pattern::Squiggle => vec![(0..30u32).map(|i| (0.2 + (hash2(seed ^ 0x5c, i) % 600) as f32 / 1000.0, 0.15 + (hash2(seed ^ 0x5d, i) % 700) as f32 / 1000.0)).collect()],
    }
}

/// The pen's strokes for `p`, as far as `k` of the way through them all (each its share by how many points it has), in the area.
fn telestrate(img: &mut Img, lay: &Lay, rows: i32, p: Pattern, k: f32, seed: u32) {
    let (x, y, w, h) = area(lay, rows);
    let all = strokes(p, seed);
    let total: usize = all.iter().map(Vec::len).sum();
    let mut left = k * total as f32;
    let r = (lay.u as f32 * 0.6).max(0.75);
    for s in &all {
        if left <= 0.0 {
            break;
        }
        let part = (left / s.len() as f32).min(1.0);
        let pts: Vec<(f32, f32)> = s.iter().map(|(a, b)| (x + a * w, y + b * h)).collect();
        pen(img, &pts, part, r, [255, 230, 40]);
        left -= s.len() as f32;
    }
}

pub(super) fn draw(c: &mut Ctx, img: &mut Img, ms: i64, rows: i32) {
    let lay = c.lay;
    let ep = c.ep;
    let (shot, at) = cue::shot(&CUES, ms);
    let seed = ep.seed ^ stock(ep) as u32;
    let q = ep.snap.quotes[stock(ep)];
    match shot {
        Shot::Card => {
            // The chart going by behind the title, drawing itself again and again.
            chart(img, &lay, rows, (at % 1200) as f32 / 1200.0, seed ^ (at / 1200) as u32);
            img.rect_mix(0, 0, lay.w, rows, [0, 0, 0], 0.35);
            cue::title_card(img, &lay, rows, at, [(t::CHARTS_1.t(), 2), (t::CHARTS_2.t(), 3)], &cue::hits(&CUES, ms, Hit::Slam));
        }
        Shot::Draw => {
            chart(img, &lay, rows, through(at, DRAWING), seed);
            show::quote_card(img, &lay, &q, lay.top);
        }
        Shot::Pattern(i) => {
            let (p, name) = pattern(ep.n, i);
            let pts = chart(img, &lay, rows, 1.0, seed);
            show::quote_card(img, &lay, &q, lay.top);
            let k = through(at, PENNING);
            telestrate(img, &lay, rows, p, k, seed);
            // The rocket takes the line with it, straight up off the top.
            if p == Pattern::Rocket
                && let Some(last) = pts.last()
            {
                let up = through(at - PENNING, 400);
                pen(img, &[*last, (last.0, last.1 - rows as f32 * up)], 1.0, (lay.u as f32 * 0.5).max(0.6), [60, 240, 90]);
            }
            if let Some(slam_at) = cue::hits(&CUES, ms, Hit::Slam).first() {
                label(img, &lay, rows, name.t(), at - slam_at);
            }
        }
        Shot::Max => {
            let key = |t: i64| {
                let beat = t.div_euclid(300);
                let arms = [Arms::PointLeft, Arms::Wide, Arms::Up, Arms::PointYou][beat.rem_euclid(4) as usize];
                Pose { lean: (beat.rem_euclid(3) as i8) - 1, ..Pose::of(arms, if (t / 133) % 3 == 0 { Mouth::Talk } else { Mouth::Yell }) }
            };
            show::desk(c, img, rows, at, 3500, 1.4, key);
            if let Some(slam_at) = cue::hits(&CUES, ms, Hit::Slam).first() {
                let top = if lay.fine() { show::under_bug(&lay, lay.two) } else { (if lay.two { lay.bar } else { 0 }) + 8 * lay.t };
                cue::stamps(img, &lay, top, rows - pk::headline_tall(&lay) - lay.t, t::CHARTS_VERDICT.t(), rows * 2 / 5, 2, at - slam_at, 150);
            }
            if let Some(k) = pk::slide(ms - STRAP.0, STRAP.1) {
                pk::headline(img, &lay, rows - pk::headline_tall(&lay) - lay.t, [t::CHARTS_STRAP_1.t(), t::CHARTS_STRAP_2.t()], k, ep.seed);
            }
        }
    }
    cue::wash(img, &CUES, ms);
}

/// The pattern's name, slammed over the foot of the chart: two lines in the captions' face, yellow edged in ink.
fn label(img: &mut Img, lay: &Lay, rows: i32, said: &str, since: i64) {
    let Some(k) = slam(since) else { return };
    let _caption = role(Role::Caption);
    let lines = pk::lines(said);
    let d = lay.fit(&lines, lay.u);
    let n = lines.len() as i32;
    for (i, line) in lines.iter().enumerate() {
        let s = Sprite::plain(line, d, [255, 236, 80], INK);
        let y = rows - 2 * lay.u - (n - i as i32) * 7 * d + s.h / 2;
        s.draw_scaled(img, lay.w / 2, y, k);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn off_his_charts_is_its_cues_and_three_patterns_a_loop() {
        cue::check::cues("charts", &CUES, LONG);
        for n in 300..310 {
            let ps: std::collections::HashSet<_> = (0..3).map(|i| format!("{:?}", pattern(n, i).0)).collect();
            assert_eq!(ps.len(), 3);
        }
        for (p, _) in PATTERNS {
            assert!(strokes(p, 9).iter().all(|s| s.len() >= 2 && s.iter().all(|(x, y)| (0.0..=1.0).contains(x) && (0.0..=1.0).contains(y))), "{p:?}");
        }
    }
}
