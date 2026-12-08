//! The 2D mograph kit, as bombastic as sports TV: slams with an overshoot, a shake and a flash frame; a glint sweeping across
//! chrome; lens flares; speed-line whooshes; sunbursts, stripes and comic bursts; whip-pan smears; FoxTrax comets; lightning;
//! and the herds, bulls, bears and pigs charging across the screen. Everything's a function of how long since it began, and
//! anything irregular is a hash of the moment: never a random number, so every set shows the same.

use super::draw::{Img, Rgb, Sprite, ellipse_sprite, fill, fine_now, line_sprite, mix, oval, poly, poly_sprite};
use super::market::hash2;

pub(super) const WHITE: Rgb = [255, 255, 255];
pub(super) const INK: Rgb = [8, 12, 30];

/// A frame at 60 a second, in ms.
pub(super) const FRAME: f32 = 1000.0 / 60.0;

/// How far `ms` is through `long`, 0 to 1.
pub(super) fn through(ms: i64, long: i64) -> f32 {
    (ms as f32 / long.max(1) as f32).clamp(0.0, 1.0)
}

pub(super) fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

/// Fast, then settling: what a crash zoom does.
pub(super) fn ease_expo(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    (1.0 - 2f32.powf(-10.0 * t)) / (1.0 - 2f32.powf(-10.0))
}

/// Past the end and back: something that lands.
pub(super) fn ease_back(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0) - 1.0;
    1.0 + t * t * (2.7 * t + 1.7)
}

/// How big a slammed thing is `ms` after it was slammed, or nothing before then: three times its size down to its own in four
/// frames, a frame a little under it, and then itself.
pub(super) fn slam(ms: i64) -> Option<f32> {
    match ms {
        ..0 => None,
        0..67 => {
            let t = 1.0 - ms as f32 / 67.0;
            Some(1.0 + 2.0 * t * t)
        }
        67..84 => Some(0.9),
        _ => Some(1.0),
    }
}

/// How white the screen goes `ms` after a flash: a frame of nearly white, a frame of less.
pub(super) fn flash(ms: i64) -> f32 {
    match ms {
        0..17 => 0.85,
        17..34 => 0.35,
        _ => 0.0,
    }
}

/// Where the screen's pushed `ms` after a jolt, `amp` pixels at most and dying away over `long`: a different way each frame.
pub(super) fn shake(ms: i64, amp: i32, long: i64, seed: u32) -> (i32, i32) {
    if !(0..long).contains(&ms) || amp == 0 {
        return (0, 0);
    }
    let left = (1.0 - ms as f32 / long as f32) * amp as f32;
    let frame = (ms as f32 / FRAME) as u32;
    let h = hash2(seed, frame);
    let pick = |bits: u32| ((bits % 3) as f32 - 1.0) * left;
    let (dx, dy) = (pick(h).round() as i32, pick(h >> 8).round() as i32);
    // Never still in a jolt's first frames: it'd look like none.
    if dx == 0 && dy == 0 && ms < long / 2 { (amp, 0) } else { (dx, dy) }
}

/// A bright band sweeping across what `sprite` covers, drawn with its top left at (`x`, `y`), `k` of the way across.
pub(super) fn glint(img: &mut Img, sprite: &Sprite, x: i32, y: i32, k: f32) {
    if !(0.0..1.0).contains(&k) {
        return;
    }
    let span = (sprite.w + sprite.h) as f32;
    let at = -4.0 + (span + 8.0) * k;
    let half = (sprite.h as f32 / 5.0).max(1.5);
    for sy in 0..sprite.h {
        for sx in 0..sprite.w {
            let d = (sx as f32 + sy as f32 * 0.6 - at).abs();
            if d < half && sprite.covers(sx, sy) {
                img.add(x + sx, y + sy, WHITE, 0.9 * (1.0 - d / half));
            }
        }
    }
}

/// A lens flare from (`x`, `y`): a star where the light is, and rings along the line through the middle of the screen, `k`
/// strong.
pub(super) fn flare(img: &mut Img, x: i32, y: i32, u: i32, k: f32) {
    if k <= 0.0 {
        return;
    }
    let reach = 5 * u;
    for d in -reach..=reach {
        let fall = k * (1.0 - d.abs() as f32 / (reach + 1) as f32);
        img.add(x + d, y, WHITE, fall);
        img.add(x, y + d / 2, WHITE, fall);
    }
    img.add(x, y, WHITE, k);
    let (mx, my) = (img.w as f32 / 2.0, img.h as f32 / 2.0);
    let rings: [(f32, f32, Rgb); 3] = [(0.6, 1.5, [120, 220, 255]), (1.3, 3.0, [255, 120, 220]), (1.7, 1.2, [255, 220, 120])];
    for (along, r, c) in rings {
        let (cx, cy) = (x as f32 + (mx - x as f32) * along * 2.0, y as f32 + (my - y as f32) * along * 2.0);
        let r = r * u as f32;
        for py in (cy - r).floor() as i32..=(cy + r).ceil() as i32 {
            for px in (cx - r).floor() as i32..=(cx + r).ceil() as i32 {
                let d = ((px as f32 + 0.5 - cx).powi(2) + (py as f32 + 0.5 - cy).powi(2)).sqrt();
                if d < r {
                    img.add(px, py, c, 0.35 * k * (1.0 - d / r));
                }
            }
        }
    }
}

/// Speed lines in rows `y..y + h`, trailing something whose leading edge is at `x`, going `dir` (1 right, -1 left): white
/// streaks of a length each, `k` strong.
pub(super) fn whoosh(img: &mut Img, x: i32, y: i32, h: i32, dir: i32, k: f32, seed: u32) {
    if k <= 0.0 {
        return;
    }
    for row in (0..h).step_by(2) {
        let long = 6 + (hash2(seed, row as u32) % 20) as i32;
        for i in 0..long {
            let px = x - dir * (i + (hash2(seed ^ 7, row as u32) % 4) as i32);
            img.add(px, y + row, WHITE, k * 0.8 * (1.0 - i as f32 / long as f32));
        }
    }
}

/// The angle of (`x`, `y`) from the right, as `atan2` has it: on a feed, worked out by a polynomial (within a hundred-thousandth of
/// a radian, a hundredth of a pixel at its edge) as the full-frame wipes and rays want it for every pixel; on a set, as it was.
pub(super) fn angle(y: f32, x: f32) -> f32 {
    if !fine_now() {
        return y.atan2(x);
    }
    let (ax, ay) = (x.abs(), y.abs());
    if ax == 0.0 && ay == 0.0 {
        return 0.0;
    }
    let (t, swap) = if ay > ax { (ax / ay, true) } else { (ay / ax, false) };
    let t2 = t * t;
    let mut a = t * (0.999_977_26 + t2 * (-0.332_623_47 + t2 * (0.193_543_46 + t2 * (-0.116_432_87 + t2 * (0.052_653_32 + t2 * -0.011_721_2)))));
    if swap {
        a = std::f32::consts::FRAC_PI_2 - a;
    }
    if x < 0.0 {
        a = std::f32::consts::PI - a;
    }
    if y.is_sign_negative() { -a } else { a }
}

/// Rays of two colors from (`cx`, `cy`), turned by `spin`, over rows `top..bottom`.
#[allow(clippy::too_many_arguments)]
pub(super) fn sunburst(img: &mut Img, cx: f32, cy: f32, rays: f32, spin: f32, c1: Rgb, c2: Rgb, top: i32, bottom: i32) {
    for y in top.max(0)..bottom.min(img.h as i32) {
        for x in 0..img.w as i32 {
            let a = angle(y as f32 + 0.5 - cy, x as f32 + 0.5 - cx) + spin;
            let side = ((a / std::f32::consts::TAU * rays).floor() as i64).rem_euclid(2) == 0;
            img.set(x, y, if side { c1 } else { c2 });
        }
    }
}

/// Diagonal stripes, `wide` pixels each, moved along by `off`, over rows `top..bottom`.
pub(super) fn stripes(img: &mut Img, wide: i32, off: i32, c1: Rgb, c2: Rgb, top: i32, bottom: i32) {
    for y in top.max(0)..bottom.min(img.h as i32) {
        for x in 0..img.w as i32 {
            let band = ((x * 3 + y * 2 + off).div_euclid(wide.max(1))).rem_euclid(2) == 0;
            img.set(x, y, if band { c1 } else { c2 });
        }
    }
}

/// A comic burst round (`cx`, `cy`): `points` spikes, from `inner` to `outer` out, a little irregular.
#[allow(clippy::too_many_arguments)]
pub(super) fn burst(img: &mut Img, cx: f32, cy: f32, inner: f32, outer: f32, points: usize, c: Rgb, seed: u32) {
    let pts: Vec<(f32, f32)> = (0..points * 2)
        .map(|i| {
            let a = i as f32 / (points * 2) as f32 * std::f32::consts::TAU;
            let jag = 0.85 + (hash2(seed, i as u32) % 30) as f32 / 100.0;
            let r = if i % 2 == 0 { outer * jag } else { inner };
            (cx + r * a.cos(), cy + r * a.sin() * 0.8)
        })
        .collect();
    poly(img, &pts, c);
}

/// Whether (`x`, `y`) is inside a five-pointed star round (`cx`, `cy`), `r` out at its points: a star wipe's edge.
pub(super) fn in_star(x: f32, y: f32, cx: f32, cy: f32, r: f32) -> bool {
    let (dx, dy) = (x - cx, cy - y);
    let k = ((angle(dy, dx).to_degrees() - 90.0).rem_euclid(72.0) - 36.0).abs() / 36.0;
    (dx * dx + dy * dy).sqrt() < r * (0.45 + 0.55 * k * k)
}

/// The picture smeared sideways, as a whip pan does: each row averaged over `k` of a third of its width, and pushed `dir` by
/// `k` of a quarter.
pub(super) fn whip(img: &mut Img, k: f32, dir: i32) {
    if k <= 0.02 {
        return;
    }
    let w = img.w as i32;
    let reach = ((w as f32 / 3.0) * k).max(1.0) as i32;
    let push = (w as f32 / 4.0 * k) as i32 * dir;
    let mut row: Vec<[u32; 3]> = vec![[0; 3]; img.w];
    for y in 0..img.h as i32 {
        let src: Vec<Rgb> = (0..w).map(|x| img.get(x, y)).collect();
        // A running sum over the window, the edges stretched.
        let at = |x: i32| src[x.clamp(0, w - 1) as usize];
        let mut sum = [0u32; 3];
        for x in -reach..=reach {
            let c = at(x - push);
            for i in 0..3 {
                sum[i] += u32::from(c[i]);
            }
        }
        for x in 0..w {
            row[x as usize] = sum;
            let (gone, comes) = (at(x - reach - push), at(x + reach + 1 - push));
            for i in 0..3 {
                sum[i] = sum[i] + u32::from(comes[i]) - u32::from(gone[i]);
            }
        }
        let n = (2 * reach + 1) as u32;
        for x in 0..w {
            let s = row[x as usize];
            img.set(x, y, [(s[0] / n) as u8, (s[1] / n) as u8, (s[2] / n) as u8]);
        }
    }
}

/// FoxTrax's puck, for the day's biggest mover: a blue glow round the box (`x`, `y`, `w`, `h`), and, if it's moved far, a red
/// tail behind it, to its right, as it's going left.
pub(super) fn comet(img: &mut Img, x: i32, y: i32, w: i32, h: i32, tail: bool, u: i32) {
    for yy in y - u..y + h + u {
        for xx in x - 2 * u..x + w + 2 * u {
            let inside = xx >= x && xx < x + w && yy >= y && yy < y + h;
            if !inside {
                img.add(xx, yy, [60, 140, 255], 0.55);
            }
        }
    }
    if tail {
        let long = 18 * u;
        for i in 0..long {
            let k = 1.0 - i as f32 / long as f32;
            let half = ((h as f32 / 2.0) * k).max(0.5);
            let mid = y as f32 + h as f32 / 2.0;
            for yy in (mid - half).floor() as i32..(mid + half).ceil() as i32 {
                img.mix(x + w + 2 * u + i, yy, mix([255, 220, 80], [255, 40, 20], 1.0 - k), 0.85 * k);
            }
        }
    }
}

/// A line drawn along `pts` as far as `k` of its whole length, `r` each side of it, round at its joints: a telestrator's pen, as
/// sports TV drew on its replays, going as the hand goes.
pub(super) fn pen(img: &mut Img, pts: &[(f32, f32)], k: f32, r: f32, c: Rgb) {
    let r = if fine_now() { r } else { r.max(0.8) };
    let long = |a: (f32, f32), b: (f32, f32)| ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
    let all: f32 = pts.windows(2).map(|w| long(w[0], w[1])).sum();
    let mut left = all * k.clamp(0.0, 1.0);
    if let Some(first) = pts.first().filter(|_| left > 0.0) {
        oval(img, first.0, first.1, r, r, c);
    }
    for w in pts.windows(2) {
        if left <= 0.0 {
            break;
        }
        let (a, b) = (w[0], w[1]);
        let d = long(a, b).max(1e-3);
        let b = if left < d { (a.0 + (b.0 - a.0) * left / d, a.1 + (b.1 - a.1) * left / d) } else { b };
        let (nx, ny) = (-(b.1 - a.1) / d * r, (b.0 - a.0) / d * r);
        fill(img, &[(a.0 + nx, a.1 + ny), (b.0 + nx, b.1 + ny), (b.0 - nx, b.1 - ny), (a.0 - nx, a.1 - ny)], c);
        oval(img, b.0, b.1, r, r, c);
        left -= d;
    }
}

/// The glass of the lens cracked from (`cx`, `cy`): white spokes out as far as `reach`, a hash of `seed` each, `k` strong.
pub(super) fn crack(img: &mut Img, cx: i32, cy: i32, reach: f32, k: f32, seed: u32) {
    if k <= 0.0 {
        return;
    }
    for spoke in 0..9u32 {
        let a = spoke as f32 / 9.0 * std::f32::consts::TAU + (hash2(seed, spoke) % 50) as f32 / 100.0;
        let long = reach * (0.5 + (hash2(seed ^ 1, spoke) % 50) as f32 / 100.0);
        for r in 0..long as i32 {
            img.mix(cx + (a.cos() * r as f32) as i32, cy + (a.sin() * r as f32) as i32, WHITE, 0.9 * k);
        }
    }
}

/// A bolt of lightning from (`x0`, `y0`) to (`x1`, `y1`), in a jagged line, with its glow.
pub(super) fn bolt(img: &mut Img, (x0, y0): (f32, f32), (x1, y1): (f32, f32), u: i32, seed: u32) {
    const STEPS: usize = 7;
    let mut pts = vec![(x0, y0)];
    for i in 1..STEPS {
        let t = i as f32 / STEPS as f32;
        let jag = ((hash2(seed, i as u32) % 100) as f32 / 100.0 - 0.5) * 8.0 * u as f32;
        pts.push((x0 + (x1 - x0) * t + jag, y0 + (y1 - y0) * t));
    }
    pts.push((x1, y1));
    for pair in pts.windows(2) {
        let ((ax, ay), (bx, by)) = (pair[0], pair[1]);
        let n = ((bx - ax).abs().max((by - ay).abs()) as i32).max(1);
        for s in 0..=n {
            let (px, py) = ((ax + (bx - ax) * s as f32 / n as f32) as i32, (ay + (by - ay) * s as f32 / n as f32) as i32);
            for g in -2 * u..=2 * u {
                img.add(px + g, py, [120, 160, 255], 0.25);
            }
            img.rect(px, py, u, u, [240, 244, 255]);
        }
    }
}

// --- The herds ---------------------------------------------------------------------------------------------------------------

/// What charges across: a squeeze-toy bull, a bear, a pig, a dollar bill.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Beast {
    Bull,
    Bear,
    Pig,
    Bill,
}

const BULL_A: [&str; 8] = ["........Y..Y", "........YRRY", "KRRRRRRRRRKR", "RRRRRRRRRRRR", ".RRRRRRRRRRP", ".RRRRRRRRR..", ".K..K..K..K.", ".K..K..K..K."];
const BULL_B: [&str; 8] = ["........Y..Y", "........YRRY", "KRRRRRRRRRKR", "RRRRRRRRRRRR", ".RRRRRRRRRRP", ".RRRRRRRRR..", "..K.K...KK..", ".K...K.K..K."];
const BEAR_A: [&str; 8] = [".........GG.", "........GGGG", ".GGGGGGGGGDG", "GGGGGGGGGGGG", "GGGGGGGGGGDD", ".GGGGGGGGG..", ".D..D..D..D.", ".D..D..D..D."];
const BEAR_B: [&str; 8] = [".........GG.", "........GGGG", ".GGGGGGGGGDG", "GGGGGGGGGGGG", "GGGGGGGGGGDD", ".GGGGGGGGG..", "..D.D...DD..", ".D...D.D..D."];
const PIG_A: [&str; 6] = ["........P..", ".PPPPPPPPP.", "PPPPPPPPKPP", "PPPPPPPPPQQ", ".PPPPPPPPP.", ".Q.Q..Q.Q.."];
const PIG_B: [&str; 6] = ["........P..", ".PPPPPPPPP.", "PPPPPPPPKPP", "PPPPPPPPPQQ", ".PPPPPPPPP.", "..QQ...QQ.."];
const BILL_A: [&str; 6] = ["GGGGGGGGGG", "GLLLLLLLLG", "GLGLDDLGLG", "GLGLDDLGLG", "GLLLLLLLLG", "GGGGGGGGGG"];
const BILL_B: [&str; 6] = ["..........", "GGGGGGGGGG", "GLLLDDLLLG", "GLLLDDLLLG", "GGGGGGGGGG", ".........."];

const PALETTE: [(u8, Rgb); 10] = [
    (b'R', [214, 32, 28]),
    (b'Y', [255, 214, 40]),
    (b'K', [28, 20, 20]),
    (b'P', [255, 150, 170]),
    (b'G', [140, 144, 152]),
    (b'D', [50, 52, 60]),
    (b'Q', [200, 90, 120]),
    (b'L', [170, 222, 150]),
    (b'W', [255, 255, 255]),
    (b'O', [240, 120, 20]),
];

/// One of them, at `d` pixels a dot, in its running frame (0 or 1); a bill's frames are its flutter. Bills are green, not the
/// bear's gray. On a feed (draw.rs's `fine_letters`), drawn smooth at its size (`smooth`) rather than in dots.
pub(super) fn beast(kind: Beast, d: i32, frame: usize) -> Sprite {
    if d > 1 && fine_now() {
        return super::draw::made((2, format!("{kind:?}"), d, [0; 3], [(frame % 2) as u8; 3]), || smooth(kind, d, frame));
    }
    let rows: &[&str] = match (kind, frame % 2) {
        (Beast::Bull, 0) => &BULL_A,
        (Beast::Bull, _) => &BULL_B,
        (Beast::Bear, 0) => &BEAR_A,
        (Beast::Bear, _) => &BEAR_B,
        (Beast::Pig, 0) => &PIG_A,
        (Beast::Pig, _) => &PIG_B,
        (Beast::Bill, 0) => &BILL_A,
        (Beast::Bill, _) => &BILL_B,
    };
    if kind == Beast::Bill {
        let palette = [(b'G', [40, 120, 50]), (b'L', [170, 222, 150]), (b'D', [40, 120, 50])];
        return Sprite::art(rows, &palette, d);
    }
    Sprite::art(rows, &PALETTE, d)
}

/// The same beasts as the dots have them, as big, drawn smooth for a feed: squeeze toys, round and shiny, with a dark edge, their
/// legs going as they run (`frame`); a bill, its flutter squashing it.
fn smooth(kind: Beast, d: i32, frame: usize) -> Sprite {
    let k = d as f32;
    let at = |x: f32, y: f32| (x * k, y * k);
    let ink = |c: Rgb| mix(c, [0, 0, 0], 0.72);
    let (w, h) = match kind {
        Beast::Bull | Beast::Bear => (12, 8),
        Beast::Pig => (11, 6),
        Beast::Bill => (10, 6),
    };
    let mut s = Sprite::new(w * d, h * d);
    let step = if frame.is_multiple_of(2) { 1.0 } else { -1.0 };
    // A round part with its dark edge round it, and its shine.
    let part = |s: &mut Sprite, (cx, cy): (f32, f32), (rx, ry): (f32, f32), c: Rgb| {
        let edge = 0.32 * k;
        ellipse_sprite(s, at(cx, cy), (rx * k + edge, ry * k + edge), ink(c), 1.0);
        ellipse_sprite(s, at(cx, cy), (rx * k, ry * k), c, 1.0);
    };
    match kind {
        Beast::Bull | Beast::Bear => {
            let bull = kind == Beast::Bull;
            let (body, dark) = if bull { (PALETTE[0].1, PALETTE[2].1) } else { (PALETTE[4].1, PALETTE[5].1) };
            // Its legs, scissoring as it runs, and its tail.
            for (i, x) in [1.8f32, 3.7, 7.3, 9.1].into_iter().enumerate() {
                let swing = 0.55 * step * if i % 2 == 0 { 1.0 } else { -1.0 };
                line_sprite(&mut s, at(x, 5.2), at(x + swing, 7.55), 0.48 * k, dark);
            }
            line_sprite(&mut s, at(0.9, 3.1), at(0.35, 4.7), 0.25 * k, dark);
            part(&mut s, (5.3, 3.9), (4.5, 1.95), body);
            if bull {
                for horn in [[(9.0, 2.1), (8.2, 0.25), (9.7, 1.6)], [(10.6, 1.6), (11.7, 0.15), (11.2, 2.0)]] {
                    poly_sprite(&mut s, &horn.map(|(x, y)| at(x, y)), PALETTE[1].1);
                }
            } else {
                part(&mut s, (9.0, 1.55), (0.55, 0.55), body);
                part(&mut s, (10.7, 1.45), (0.55, 0.55), body);
            }
            part(&mut s, (9.9, 3.1), (1.75, 1.55), body);
            part(&mut s, (11.0, 3.85), (0.8, 0.62), if bull { PALETTE[3].1 } else { dark });
            ellipse_sprite(&mut s, at(10.3, 2.65), (0.3 * k, 0.3 * k), dark, 1.0);
            ellipse_sprite(&mut s, at(4.6, 2.75), (2.6 * k, 0.55 * k), [255, 255, 255], 0.35);
        }
        Beast::Pig => {
            let (body, dark) = (PALETTE[3].1, PALETTE[6].1);
            for (i, x) in [1.7f32, 3.4, 6.3, 7.9].into_iter().enumerate() {
                let swing = 0.4 * step * if i % 2 == 0 { 1.0 } else { -1.0 };
                line_sprite(&mut s, at(x, 4.0), at(x + swing, 5.6), 0.42 * k, dark);
            }
            line_sprite(&mut s, at(0.8, 2.6), at(0.3, 2.0), 0.2 * k, dark);
            part(&mut s, (4.9, 3.1), (4.2, 1.85), body);
            poly_sprite(&mut s, &[(7.9, 1.4), (8.4, 0.1), (9.2, 1.3)].map(|(x, y)| at(x, y)), body);
            part(&mut s, (8.7, 2.9), (1.5, 1.4), body);
            part(&mut s, (10.2, 3.25), (0.55, 0.7), dark);
            ellipse_sprite(&mut s, at(9.0, 2.4), (0.28 * k, 0.28 * k), PALETTE[2].1, 1.0);
            ellipse_sprite(&mut s, at(4.2, 2.1), (2.4 * k, 0.5 * k), [255, 255, 255], 0.35);
        }
        Beast::Bill => {
            let (green, light) = ([40, 120, 50], [170, 222, 150]);
            // Fluttering, it's squashed to the middle of its height.
            let (top, tall) = if frame.is_multiple_of(2) { (0.0, 6.0) } else { (1.0, 4.0) };
            let box_ = |x0: f32, y0: f32, x1: f32, y1: f32| [(x0, y0), (x1, y0), (x1, y1), (x0, y1)].map(|(x, y)| at(x, y));
            poly_sprite(&mut s, &box_(0.0, top, 10.0, top + tall), green);
            poly_sprite(&mut s, &box_(0.6, top + 0.6, 9.4, top + tall - 0.6), light);
            ellipse_sprite(&mut s, at(5.0, top + tall / 2.0), (1.6 * k, tall / 2.0 * 0.62 * k), green, 1.0);
            for x in [1.8f32, 8.2] {
                ellipse_sprite(&mut s, at(x, top + tall / 2.0), (0.55 * k, 0.55 * k * tall / 6.0), green, 1.0);
            }
        }
    }
    s
}

/// A herd charging across rows from `y` (its bottom), `ms` into a run of `long`: `count` of `kind`, going `dir` (1 left to
/// right), each at a speed of its own, bobbing as they run, with dust behind.
#[allow(clippy::too_many_arguments)]
pub(super) fn herd(img: &mut Img, kind: Beast, ms: i64, long: i64, y: i32, d: i32, count: usize, dir: i32, seed: u32) {
    if !(0..long).contains(&ms) {
        return;
    }
    let w = img.w as f32;
    let step = (ms as f32 / 66.0) as usize;
    for i in 0..count {
        let h = hash2(seed, i as u32);
        let sprite = beast(kind, d, step + i);
        let speed = 1.0 + (h % 40) as f32 / 100.0;
        let lag = (h >> 8) % 30;
        let t = ms as f32 / long as f32 * speed - lag as f32 / 100.0;
        let travel = w + 2.0 * sprite.w as f32 + (count as f32) * 4.0;
        let along = -(sprite.w as f32) + travel * t - (i as f32) * 3.0;
        let x = if dir > 0 { along as i32 } else { (w - along) as i32 - sprite.w };
        let bob = if (step + i).is_multiple_of(2) { 0 } else { d };
        let top = y - sprite.h - bob - ((h >> 16) % 3) as i32 * d;
        if dir > 0 {
            sprite.draw(img, x, top);
        } else {
            sprite.draw_flipped(img, x, top);
        }
        // Dust.
        for p in 0..3 {
            let px = x - dir * (2 + p * 3) * d + if dir < 0 { sprite.w } else { 0 };
            img.mix(px, y - d - (p % 2) * d, [210, 190, 150], 0.6 - p as f32 * 0.15);
        }
    }
}

/// A gold coin spinning, `r` across at its widest, its middle at (`cx`, `cy`): flat to the screen when `turn` is 0.
pub(super) fn coin(img: &mut Img, cx: f32, cy: f32, r: f32, turn: f32, d: i32) {
    let squash = turn.cos();
    let rx = (r * squash.abs()).max(1.0);
    for y in (cy - r).floor() as i32..=(cy + r).ceil() as i32 {
        for x in (cx - rx).floor() as i32..=(cx + rx).ceil() as i32 {
            let (dx, dy) = ((x as f32 + 0.5 - cx) / rx, (y as f32 + 0.5 - cy) / r);
            let q = dx * dx + dy * dy;
            if q < 1.0 {
                let light = 1.0 - (dy * 0.6 + dx * 0.3 + 0.4).clamp(0.0, 1.0);
                let rim = q > 0.72;
                let face = if rim { mix([150, 96, 10], [230, 170, 40], light) } else { mix([210, 150, 20], [255, 236, 140], light) };
                img.set(x, y, face);
            }
        }
    }
    // The edge, when it's turned: a band of darker gold beside it.
    if squash.abs() < 0.95 {
        let side = if squash * turn.sin() >= 0.0 { 1.0 } else { -1.0 };
        let thick = (r * 0.12 * (1.0 - squash.abs())).max(1.0);
        for y in (cy - r * 0.9) as i32..(cy + r * 0.9) as i32 {
            let dy = (y as f32 + 0.5 - cy) / r;
            let edge = cx + side * rx * (1.0 - dy * dy).max(0.0).sqrt();
            img.rect(edge as i32, y, thick as i32, 1, [120, 76, 8]);
        }
    }
    // A dollar sign on its face, squashed with it: the heavy face's on a feed.
    if squash.abs() > 0.45 && fine_now() {
        let cap = 2.0 * r * 0.5;
        let f = crate::feed::sans::Face::new(cap, cap * 0.2).squared((squash.abs() * 100.0).round() / 100.0);
        let x = cx as i32 - f.width("$") as i32 / 2;
        f.each("$", x, (cy - cap / 2.0) as i32, |px, py, a| img.mix(px, py, [150, 96, 10], a));
    } else if squash.abs() > 0.45 {
        let sign = Sprite::art(&[".##.", "####", "##..", ".##.", "..##", "####", ".##."], &[(b'#', [150, 96, 10])], d);
        let k = (2.0 * r / sign.h as f32 * 0.55).max(0.5);
        let mut squashed = Sprite::new((sign.w as f32 * k * squash.abs()).ceil() as i32, (sign.h as f32 * k).ceil() as i32);
        for y in 0..squashed.h {
            for x in 0..squashed.w {
                if let Some(c) = sign.at((x as f32 / (k * squash.abs())) as i32, (y as f32 / k) as i32) {
                    squashed.put(x, y, c);
                }
            }
        }
        squashed.draw(img, cx as i32 - squashed.w / 2, cy as i32 - squashed.h / 2);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slam_lands_with_an_overshoot_in_five_frames() {
        assert_eq!(slam(-1), None);
        assert_eq!(slam(0), Some(3.0));
        assert!(slam(50).unwrap() > 1.0 && slam(50).unwrap() < 1.5);
        assert_eq!(slam(70), Some(0.9));
        assert_eq!(slam(100), Some(1.0));
        assert!(flash(0) > 0.5 && flash(40) == 0.0);
        assert_ne!(shake(0, 2, 150, 1), (0, 0), "a jolt moves at once");
        assert_eq!(shake(200, 2, 150, 1), (0, 0));
        assert_eq!(shake(30, 2, 150, 9), shake(30, 2, 150, 9), "the same every time");
    }

    #[test]
    fn a_feeds_angles_are_atan2s() {
        let _fine = super::super::draw::fine_letters();
        for i in 0..2000 {
            let (y, x) = ((i as f32 * 0.37).sin() * (i % 13) as f32, (i as f32 * 0.91).cos() * (i % 7) as f32 + 0.01);
            assert!((angle(y, x) - y.atan2(x)).abs() < 2e-5, "{y}, {x}");
        }
        assert_eq!(angle(0.0, 0.0), 0.0);
    }

    #[test]
    fn every_beast_has_its_shape_and_the_herd_stays_in_its_rows() {
        for kind in [Beast::Bull, Beast::Bear, Beast::Pig, Beast::Bill] {
            for frame in 0..2 {
                let s = beast(kind, 1, frame);
                assert!(s.w >= 10 && s.h >= 6);
            }
        }
        let mut img = Img::new(64, 48);
        herd(&mut img, Beast::Bull, 800, 1600, 40, 1, 4, 1, 3);
        assert!((0..64).any(|x| (30..40).any(|y| img.get(x, y) == [214, 32, 28])), "some bull's on screen halfway");
        assert!((0..64).all(|x| (0..25).all(|y| img.get(x, y) == [0, 0, 0])), "and nothing above the herd");
    }
}
