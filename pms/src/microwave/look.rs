//! The microwave's picture: a cream box with a dark door, a clock in green figures, and a window with the plate going round in it. The box
//! is drawn from its shapes' distances, so it's clean at any size a taskbar asks for; what's on the plate is solid, marched into and lit
//! by the bulb. A turn of the plate is kept as it's first drawn (`Kept`), so from its second turn on it costs a copy.

use std::f32::consts::{PI, TAU};

use super::oven::Food;

type V = [f32; 3];
type Pictures = Vec<Option<Vec<[u8; 3]>>>;

/// What there is to see.
#[derive(Clone, PartialEq, Debug)]
pub struct Look {
    pub display: String,
    pub food: Option<Food>,
    /// Which of `STEPS` ways round the plate is.
    pub step: usize,
    /// The bulb's on.
    pub lit: bool,
    /// It's done: steam.
    pub steam: bool,
    /// How far it's cooked, in hundredths: a bag of popcorn fills.
    pub cooked: u8,
    /// Which picture of the sparks and the steam it is; 0 with neither.
    pub tick: u32,
}

/// The ways round the plate has, and so its pictures a turn: at `FPS` of them a second, ten seconds.
pub const STEPS: usize = 120;
pub const FPS: u32 = 12;
/// How far down the window looks at the plate.
const DOWN: f32 = 0.40;
/// How much of the plate's world the window sees across at the least, up at the least, and how high its middle is.
const ACROSS: f32 = 2.86;
const UP: f32 = 1.90;
const MIDDLE: f32 = 0.46;
const PLATE: f32 = 1.27;

/// The plate's pictures kept: for what's on it, how far it's cooked, at which size.
#[derive(Default)]
pub struct Kept {
    of: Option<(Food, u8, usize, usize)>,
    turns: Pictures,
}

/// Where everything goes, in pixels, for a picture `w` by `h`.
struct Plan {
    /// A pixel of what it'd be on a taskbar 48 high.
    s: f32,
    door: [f32; 4],
    window: [usize; 4],
    panel: [f32; 4],
    display: [f32; 4],
    /// How big a figure's dots are.
    dot: usize,
}

fn plan(w: usize, h: usize) -> Plan {
    let (wide, tall) = (w as f32, h as f32);
    let s = tall / 48.0;
    // The clock has the room its widest time takes, four dots by seven a figure: it's what's looked at.
    let dot = ((h as f32 / 40.0).floor() as usize).max(1);
    let figures = (WIDEST * dot) as f32;
    let panel_w = (figures + 5.0 * s.max(1.0)).max(wide * 0.27).min(wide * 0.5);
    let panel = [wide - 3.0 * s - panel_w, 4.5 * s, wide - 3.0 * s, 41.0 * s];
    let door = [3.0 * s, 4.5 * s, panel[0] - 1.5 * s, 41.0 * s];
    let window = [door[0] + 2.5 * s, door[1] + 3.0 * s, door[2] - 5.5 * s, door[3] - 3.0 * s].map(|v| v.round() as usize);
    let display = [panel[0] + 1.0 * s, panel[1] + 1.5 * s, panel[2] - 1.0 * s, panel[1] + 1.5 * s + (7 * dot) as f32 + 4.0 * s];
    Plan { s, door, window, panel, display, dot }
}

pub fn draw(look: &Look, kept: &mut Kept, w: usize, h: usize, px: &mut [u8]) {
    px.fill(0);
    if w < 24 || h < 16 || px.len() != w * h * 4 {
        return;
    }
    let Plan { s, door, window, panel, display, dot } = plan(w, h);
    let mut sheet = Sheet { w, h, px };
    let (wide, right) = (w as f32, w as f32 - 0.5);
    // Its feet, the box with the light along its top, the door and its handle.
    for l in [6.0 * s, wide - 12.0 * s] {
        sheet.shape([l, 42.0 * s, l + 6.0 * s, 47.0 * s], 1.0 * s, [0.10; 3], [0.05; 3]);
    }
    sheet.shape([0.5, 1.0 * s, right, 45.0 * s], 3.0 * s, [1.0, 0.98, 0.91], [0.62, 0.58, 0.49]);
    sheet.shape([0.5 + 0.9 * s, 1.9 * s, right - 0.9 * s, 44.2 * s], 2.3 * s, [0.90, 0.87, 0.78], [0.76, 0.72, 0.62]);
    sheet.shape(door, 1.8 * s, [0.21, 0.20, 0.19], [0.11, 0.105, 0.10]);
    sheet.shape([door[2] - 3.8 * s, door[1] + 4.0 * s, door[2] - 1.6 * s, door[3] - 4.0 * s], 1.0 * s, [0.90, 0.88, 0.84], [0.50, 0.48, 0.45]);
    // The panel: its clock, its keys, and the two that matter in their colors.
    sheet.shape(panel, 1.8 * s, [0.24, 0.23, 0.22], [0.14, 0.13, 0.13]);
    sheet.shape(display, 0.9 * s, [0.0, 0.03, 0.02], [0.01, 0.06, 0.04]);
    let keys = [panel[0] + 2.0 * s, display[3] + 2.2 * s, panel[2] - 2.0 * s, panel[3] - 2.2 * s];
    let (across, down) = ((keys[2] - keys[0]) / 3.0, (keys[3] - keys[1]) / 5.0);
    for row in 0..5 {
        for col in 0..3 {
            let (l, t) = (keys[0] + col as f32 * across, keys[1] + row as f32 * down);
            let at = [l + 0.6 * s, t + 0.6 * s, l + across - 0.6 * s, t + down - 0.6 * s];
            match (row, col) {
                (4, 0) => sheet.shape(at, 0.5 * s, [0.90, 0.28, 0.20], [0.62, 0.15, 0.10]),
                (4, 1) => {}
                (4, 2) => sheet.shape([at[0] - across, at[1], at[2], at[3]], 0.5 * s, [0.34, 0.80, 0.38], [0.17, 0.52, 0.21]),
                _ => sheet.shape(at, 0.5 * s, [0.66, 0.64, 0.60], [0.48, 0.46, 0.43]),
            }
        }
    }
    let figures = width(&look.display) * dot;
    let left = (display[2] - (display[2] - display[0] - (WIDEST * dot) as f32) / 2.0).round() as usize - figures.min(w);
    sheet.figures(&look.display, left, ((display[1] + display[3] - (7 * dot) as f32) / 2.0).round() as usize, dot);

    let [x0, y0, x1, y1] = window;
    let (ww, wh) = (x1.min(w).saturating_sub(x0), y1.min(h).saturating_sub(y0));
    if ww < 4 || wh < 4 {
        return;
    }
    let frame = 1.2 * s;
    sheet.shape([x0 as f32 - frame, y0 as f32 - frame, x1 as f32 + frame, y1 as f32 + frame], 1.2 * s, [0.03; 3], [0.06; 3]);
    let mut picture = match look.food {
        Some(food) if look.lit => {
            let of = Some((food, look.cooked, ww, wh));
            if kept.of != of {
                *kept = Kept { of, turns: vec![None; STEPS] };
            }
            kept.turns[look.step % STEPS].get_or_insert_with(|| inside(look.food, look.step, f32::from(look.cooked) / 100.0, true, ww, wh)).clone()
        }
        food => {
            if food.is_none() {
                *kept = Kept::default();
            }
            inside(food, look.step, f32::from(look.cooked) / 100.0, look.lit, ww, wh)
        }
    };
    if look.food == Some(Food::Disc) && look.lit && look.tick > 0 {
        sparks(look.tick, ww, wh, &mut picture);
    }
    if look.steam {
        steam(look.tick, ww, wh, &mut picture);
    }
    for (i, seen) in picture.iter().enumerate() {
        let (x, y) = (i % ww, i / ww);
        // The door's glass: a streak of the room in it.
        let slant = x as f32 / ww as f32 + 0.5 * y as f32 / wh as f32;
        let shine = if (0.20..0.32).contains(&slant) || (0.36..0.39).contains(&slant) { 0.055 } else { 0.0 };
        sheet.over(x0 + x, y0 + y, seen.map(|v| f32::from(v) / 255.0 + shine), 1.0);
    }
}

/// The pixels being drawn on: BGRA, multiplied by their alpha.
struct Sheet<'a> {
    w: usize,
    h: usize,
    px: &'a mut [u8],
}

impl Sheet<'_> {
    /// `color` over what's there, `alpha` of it.
    fn over(&mut self, x: usize, y: usize, color: V, alpha: f32) {
        if alpha <= 0.0 || x >= self.w || y >= self.h {
            return;
        }
        let px = &mut self.px[(y * self.w + x) * 4..][..4];
        for (px, c) in px.iter_mut().zip([color[2], color[1], color[0], 1.0]) {
            *px = (c.clamp(0.0, 1.0) * alpha * 255.0 + f32::from(*px) * (1.0 - alpha)).round() as u8;
        }
    }

    /// A box with round corners, `top`'s color going to `bottom`'s.
    fn shape(&mut self, [l, t, r, b]: [f32; 4], round: f32, top: V, bottom: V) {
        for y in t.max(0.0) as usize..(b.ceil().max(0.0) as usize + 1).min(self.h) {
            let v = y as f32 + 0.5;
            let color = mix(top, bottom, ((v - t) / (b - t)).clamp(0.0, 1.0));
            for x in l.max(0.0) as usize..(r.ceil().max(0.0) as usize + 1).min(self.w) {
                let u = x as f32 + 0.5;
                let (dx, dy) = ((u - (l + r) / 2.0).abs() - (r - l) / 2.0 + round, (v - (t + b) / 2.0).abs() - (b - t) / 2.0 + round);
                let d = dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - round;
                self.over(x, y, color, (0.5 - d).clamp(0.0, 1.0));
            }
        }
    }

    fn figures(&mut self, text: &str, mut left: usize, top: usize, dot: usize) {
        for c in text.chars() {
            let rows = figure(c);
            for (y, row) in rows.iter().enumerate() {
                for x in 0..4 {
                    if row & (8 >> x) != 0 {
                        for (dx, dy) in (0..dot * dot).map(|n| (n % dot, n / dot)) {
                            self.over(left + x * dot + dx, top + y * dot + dy, [0.40, 1.0, 0.62], 1.0);
                        }
                    }
                }
            }
            left += advance(c) * dot;
        }
    }
}

/// The widest a time is, "12:00", in dots.
const WIDEST: usize = 21;

fn advance(c: char) -> usize {
    if matches!(c, ':' | ' ') { 2 } else { 5 }
}

fn width(text: &str) -> usize {
    text.chars().map(advance).sum::<usize>().saturating_sub(1)
}

/// A figure as its segments light: four dots by seven, a row to each number.
fn figure(c: char) -> [u8; 7] {
    match c {
        '0' => [6, 9, 9, 9, 9, 9, 6],
        '1' => [2, 6, 2, 2, 2, 2, 7],
        '2' => [6, 9, 1, 2, 4, 8, 15],
        '3' => [14, 1, 1, 6, 1, 1, 14],
        '4' => [1, 3, 5, 9, 15, 1, 1],
        '5' => [15, 8, 14, 1, 1, 9, 6],
        '6' => [6, 8, 8, 14, 9, 9, 6],
        '7' => [15, 1, 1, 2, 2, 4, 4],
        '8' => [6, 9, 9, 6, 9, 9, 6],
        '9' => [6, 9, 9, 7, 1, 1, 6],
        ':' => [0, 0, 8, 0, 8, 0, 0],
        'E' => [15, 8, 8, 14, 8, 8, 15],
        'n' => [0, 0, 14, 9, 9, 9, 9],
        'd' => [1, 1, 7, 9, 9, 9, 7],
        _ => [0; 7],
    }
}

/// `food` as it comes out, steaming, in a square `side` pixels across: 8-bit RGB, for the card that says it's done.
pub fn plate(food: Food, side: usize) -> Vec<u8> {
    let mut picture = inside(Some(food), 10, 1.0, true, side, side);
    steam(40, side, side, &mut picture);
    picture.concat()
}

/// What the window shows: the plate `step` of the way round with what's on it, by the bulb or without.
fn inside(food: Option<Food>, step: usize, cooked: f32, lit: bool, w: usize, h: usize) -> Vec<[u8; 3]> {
    let turn = step as f32 / STEPS as f32 * TAU;
    let (sin, cos) = turn.sin_cos();
    let (down, level) = DOWN.sin_cos();
    // Straight on, from above, with nothing nearer looking bigger: a pixel's a ray, and rays are side by side.
    let look = [0.0, -down, level];
    let up = [0.0, level, down];
    // The food's light: the bulb's up on the right, near the door.
    let bulb = unit([0.55, 0.80, -0.45]);
    let scale = (ACROSS / w as f32).max(UP / h as f32);
    // Four rays a pixel: it's small, and its edges are what's seen moving.
    const RAYS: [(f32, f32); 4] = [(-0.125, -0.375), (0.375, -0.125), (0.125, 0.375), (-0.375, 0.125)];
    let mut out = Vec::with_capacity(w * h);
    for y in 0..h {
        for x in 0..w {
            let mut sum = [0.0; 3];
            for (jx, jy) in RAYS {
                let (u, v) = ((x as f32 + 0.5 + jx - w as f32 / 2.0) * scale, (h as f32 / 2.0 - y as f32 - 0.5 - jy) * scale);
                let from = [u, MIDDLE + up[1] * v - look[1] * 5.0, up[2] * v - look[2] * 5.0];
                let color = ray(from, look, (sin, cos), food, cooked, bulb);
                sum = [0, 1, 2].map(|i| sum[i] + color[i] / RAYS.len() as f32);
            }
            let bright: V = if lit { [1.25, 1.06, 0.74] } else { [0.14, 0.15, 0.18] };
            out.push([0, 1, 2].map(|i| ((sum[i] * bright[i]).clamp(0.0, 1.0).sqrt() * 255.0) as u8));
        }
    }
    out
}

/// The light that comes along a ray, linear.
fn ray(from: V, along: V, (sin, cos): (f32, f32), food: Option<Food>, cooked: f32, bulb: V) -> V {
    // What turns with the plate is asked as if it stood still, and the ray turned.
    let round = |p: V| [p[0] * cos + p[2] * sin, p[1], p[2] * cos - p[0] * sin];
    let mut t = 2.2;
    for _ in 0..72 {
        let p = at(from, along, t);
        if p[1] < -0.02 {
            break;
        }
        let (d, m) = scene(round(p), food, cooked);
        if d < 0.004 {
            let q = round(p);
            let e = 0.012;
            let slope = |i: usize| {
                let (mut a, mut b) = (q, q);
                a[i] += e;
                b[i] -= e;
                scene(a, food, cooked).0 - scene(b, food, cooked).0
            };
            let n = unit([slope(0), slope(1), slope(2)]);
            // Lit from the bulb, which doesn't turn.
            let light = round(bulb);
            let mut shade = 1.0f32;
            if m != Stuff::Glass {
                let mut s = 0.06;
                for _ in 0..14 {
                    let d = scene(at(q, light, s), food, cooked).0;
                    shade = shade.min(7.0 * d / s);
                    s += d.clamp(0.04, 0.3);
                    if shade < 0.02 || s > 2.4 {
                        break;
                    }
                }
            }
            let facing = dot(n, light).max(0.0) * shade.clamp(0.0, 1.0);
            let color = color(q, n, m);
            let half = unit([light[0] - round(along)[0], light[1] - round(along)[1], light[2] - round(along)[2]]);
            let glint = dot(n, half).max(0.0).powi(40) * gloss(m) * shade.clamp(0.0, 1.0);
            let around = 0.30 + 0.18 * n[1];
            return color.map(|c| c * (around + 0.85 * facing) + glint);
        }
        t += d * 0.9;
        if t > 9.0 {
            break;
        }
    }
    // The box inside: its floor, its back and its sides, brighter towards the bulb.
    let wall = |p: V| {
        let far = ((p[0] - 1.7).powi(2) + (p[1] - 1.5).powi(2)).sqrt();
        (0.62 - 0.12 * far).max(0.12)
    };
    let floor = (from[1] + 0.02) / -along[1];
    let back = (1.95 - from[2]) / along[2];
    if floor < back {
        let p = at(from, along, floor);
        // The plate's own shade on it.
        let r = (p[0] + 0.10).hypot(p[2] - 0.08);
        let shade = ((r - PLATE + 0.25) / 0.45).clamp(0.45, 1.0);
        [0.62, 0.58, 0.50].map(|c| c * wall(p) * 1.05 * shade)
    } else {
        let p = at(from, along, back);
        // The slots the air goes out by.
        let slots = p[0] < -0.75 && p[1] > 1.0 && (p[1] * 7.0).fract() < 0.4;
        [0.66, 0.62, 0.54].map(|c| c * wall(p) * if slots { 0.45 } else { 1.0 })
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Stuff {
    Glass,
    Tortilla,
    Cup,
    Noodle,
    Bowl,
    Stew,
    Fish,
    Eye,
    Disc,
    Bag,
    Corn,
    Mug,
    Tea,
    Egg,
    Pizza,
    Tomato,
    Leaf,
    Pillow,
}

/// How far the nearest thing is from `p`, and what it is: `p` turning with the plate.
fn scene(p: V, food: Option<Food>, cooked: f32) -> (f32, Stuff) {
    // The glass plate, with a rim.
    let r = p[0].hypot(p[2]);
    let mut near = (disk(r, p[1] - 0.03, PLATE, 0.03) - 0.012, Stuff::Glass);
    near = min(near, (((r - PLATE).hypot(p[1] - 0.08)) - 0.055, Stuff::Glass));
    let Some(food) = food else { return near };
    let p = [p[0], p[1] - 0.07, p[2]];
    // Nothing on it is taller or wider than this: far from it, that's near enough.
    let far = p[0].hypot(p[2]).max(p[1] - 0.2) - 1.75;
    if far > 0.4 {
        return min(near, (far, Stuff::Glass));
    }
    let on = match food {
        Food::Burrito => {
            let bend = [p[0], p[1] - 0.33, p[2] - 0.08 * p[0] * p[0]];
            let fold = 0.012 * (bend[0] * 5.0 + bend[1] * 9.0).sin();
            (capsule(bend, [-0.78, 0.0, 0.0], [0.78, 0.0, 0.0], 0.33) + fold, Stuff::Tortilla)
        }
        Food::Noodles => {
            let wide = 0.44 + 0.16 * p[1];
            let cup = (disk(r, p[1] - 0.55, wide, 0.55) * 0.95 - 0.015).max(-(disk(r, p[1] - 1.0, wide - 0.07, 0.28)));
            let wave = 0.05 * ((p[0] * 17.0 + (p[2] * 11.0).sin()).sin() + (p[2] * 15.0).sin()) * 0.5;
            let noodles = disk(r, p[1] - 0.86 - wave, wide - 0.08, 0.10) * 0.7;
            // A fork's left in it. It would be.
            let fork = capsule(p, [0.05, 0.9, 0.05], [0.62, 1.42, -0.12], 0.035);
            min(min((cup, Stuff::Cup), (noodles, Stuff::Noodle)), (fork, Stuff::Glass))
        }
        Food::Leftovers => {
            let bowl = ((ball([p[0], p[1] - 0.78, p[2]], 0.84).abs() - 0.05).max(p[1] - 0.62)).max(-(p[1] + 0.0));
            let lump = 0.05 * ((p[0] * 9.0).sin() * (p[2] * 8.0).cos() + (p[2] * 13.0 + 1.0).sin() * 0.5);
            let stew = (ball([p[0], p[1] - 0.10, p[2]], 0.72) - lump).max(-(p[1] - 0.2)) * 0.7;
            min((bowl, Stuff::Bowl), (stew, Stuff::Stew))
        }
        Food::Fish => {
            let q = [p[0] + 0.14, p[1] - 0.34, p[2]];
            let body = egg_shape(q, [0.88, 0.33, 0.40]);
            let tail = wedge([p[0] - 0.90, p[1] - 0.32, p[2]]);
            let eye = |side: f32| ball([p[0] + 0.72, p[1] - 0.50, p[2] - 0.19 * side], 0.085);
            let eye = eye(1.0).min(eye(-1.0));
            min((smooth(body, tail, 0.14), Stuff::Fish), (eye, Stuff::Eye))
        }
        Food::Disc => ((disk(r, p[1] - 0.05, 1.12, 0.018) - 0.006).max(0.16 - r), Stuff::Disc),
        Food::Popcorn => {
            // Flat when it goes in, and full when it's done.
            let full = cooked.clamp(0.0, 1.0);
            let (wide, long) = (0.62 - 0.04 * full, 0.98 - 0.14 * full);
            let (u, v) = ((p[0] / wide).abs().min(1.0), (p[2] / long).abs().min(1.0));
            let thick = (0.13 + 0.46 * full) * ((1.0 - u.powi(4)) * (1.0 - v.powi(3))).max(0.0).sqrt() + 0.02;
            let sides = boxed([p[0], 0.0, p[2]], [wide, 0.9, long], 0.02);
            let mut out = (((p[1] - 0.13 - 0.46 * full).abs() - thick).max(sides) * 0.55, Stuff::Bag);
            if full > 0.7 {
                for (x, z) in [(0.88, 0.35), (-0.92, -0.42), (0.80, -0.66)] {
                    out = min(out, (ball([p[0] - x, p[1] - 0.08, p[2] - z], 0.085), Stuff::Corn));
                }
            }
            out
        }
        Food::Tea => {
            let mug = (disk(r, p[1] - 0.48, 0.46, 0.46) - 0.03).max(-disk(r, p[1] - 0.66, 0.39, 0.40));
            let ring = [(p[0] - 0.55) * 1.0, p[1] - 0.48];
            let handle = ((ring[0].hypot(ring[1]) - 0.24).hypot(p[2]) - 0.065).max(0.44 - p[0]);
            let tea = disk(r, p[1] - 0.70, 0.40, 0.02);
            // The bag's string, and its tag.
            let string = capsule(p, [-0.44, 0.94, 0.12], [-0.54, 0.50, 0.15], 0.018);
            let tag = boxed([p[0] + 0.56, p[1] - 0.42, p[2] - 0.15], [0.02, 0.10, 0.09], 0.008);
            min(min((mug.min(handle), Stuff::Mug), (tea, Stuff::Tea)), (string.min(tag), Stuff::Corn))
        }
        // Stood in an egg cup.
        Food::Egg => {
            let q = [p[0], p[1] - 0.72, p[2]];
            let r3 = if q[1] > 0.0 { 0.56 } else { 0.42 };
            let egg = egg_shape(q, [0.40, r3, 0.40]);
            let cup = (disk(r, p[1] - 0.42, 0.36 + 0.10 * (p[1] - 0.42), 0.16) - 0.03).max(-egg_shape(q, [0.43, r3 + 0.03, 0.43]));
            let foot = disk(r, p[1] - 0.05, 0.34, 0.03).min(disk(r, p[1] - 0.18, 0.09, 0.14)) - 0.02;
            min((egg, Stuff::Egg), (cup.min(foot), Stuff::Cup))
        }
        Food::Pizza => {
            // One piece's gone already.
            let a = p[2].atan2(p[0]);
            let gone = wedge_out(a, r);
            let flat = disk(r, p[1] - 0.07, 1.16, 0.045) - 0.01;
            let crust = (r - 1.14).hypot(p[1] - 0.11) - 0.10;
            let mut top = f32::MAX;
            for (x, z) in PEPPERONI {
                top = top.min(disk((p[0] - x).hypot(p[2] - z), p[1] - 0.135, 0.17, 0.018));
            }
            (flat.min(crust).min(top).max(gone) * 0.9, Stuff::Pizza)
        }
        Food::Tomato => {
            let q = [p[0], p[1] - 0.60, p[2]];
            let a = p[2].atan2(p[0]);
            let dimple = 0.16 * (-(r * r) * 9.0).exp();
            let body = egg_shape(q, [0.76, 0.62, 0.76]) + if q[1] > 0.0 { dimple } else { 0.0 } + 0.018 * (a * 5.0).cos() * r;
            let leaf = (disk(r, q[1] - 0.52 + 0.16 * r, 0.20 + 0.26 * (0.5 + 0.5 * (a * 5.0).cos()).powi(2), 0.015) - 0.012).min(capsule(q, [0.0, 0.46, 0.0], [0.05, 0.74, 0.02], 0.045)) * 0.7;
            min((body * 0.85, Stuff::Tomato), (leaf, Stuff::Leaf))
        }
        Food::Pillow => {
            // Thick in the middle, and its corners drawn out to points.
            let (u, v) = ((p[0] / 1.10).abs().min(1.0), (p[2] / 0.74).abs().min(1.0));
            let thick = 0.40 * ((1.0 - u * u) * (1.0 - v * v)).max(0.0).powf(0.42) + 0.02;
            let pinch = 0.10 * (1.0 - (u * v));
            let flat = boxed([p[0], 0.0, p[2]], [1.10 - pinch * v, 0.5, 0.74 - pinch * u], 0.02);
            (((p[1] - 0.40).abs() - thick).max(flat) * 0.6, Stuff::Pillow)
        }
    };
    min(near, on)
}

const PEPPERONI: [(f32, f32); 6] = [(-0.55, 0.45), (0.15, 0.72), (-0.05, 0.05), (-0.70, -0.25), (0.05, -0.68), (0.62, -0.52)];

/// The piece of the pizza that's gone, as a solid turned inside out: a sixth of it.
fn wedge_out(a: f32, r: f32) -> f32 {
    let off = (a - 0.45 + PI).rem_euclid(TAU) - PI;
    r * (PI / 6.0 - off.abs()).clamp(-0.5, 0.5)
}

/// A fish's tail: thin, and wider behind.
fn wedge(p: V) -> f32 {
    let wide = 0.06 + 0.42 * (p[0] + 0.25).max(0.0);
    let d = [p[0].abs() - 0.25, p[1].abs() - 0.05, p[2].abs() - wide];
    d.map(|v| v.max(0.0)).iter().map(|v| v * v).sum::<f32>().sqrt() * 0.8 + d[0].max(d[1]).max(d[2]).min(0.0) - 0.02
}

/// The color of `m` at `p`, linear.
fn color(p: V, n: V, m: Stuff) -> V {
    let r = p[0].hypot(p[2]);
    match m {
        Stuff::Glass => [0.42, 0.50, 0.50],
        Stuff::Tortilla => {
            // Where the pan's caught it.
            let toast = ((p[0] * 7.0).sin() * (p[2] * 9.0 + p[1] * 6.0).sin()).max(0.0).powi(2);
            mix([0.86, 0.66, 0.38], [0.42, 0.22, 0.08], toast * 0.8)
        }
        // A cup with a red band round it.
        Stuff::Cup => if (0.38..0.78).contains(&p[1]) && n[1].abs() < 0.7 { [0.78, 0.09, 0.06] } else { [0.90, 0.88, 0.82] },
        Stuff::Noodle => [0.92, 0.70, 0.26],
        Stuff::Bowl => if n[1] < 0.6 && (0.42..0.54).contains(&p[1]) { [0.10, 0.22, 0.62] } else { [0.88, 0.88, 0.86] },
        Stuff::Stew => {
            let bits = (p[0] * 13.0).sin() * (p[2] * 12.0).cos();
            if bits > 0.45 { [0.16, 0.42, 0.10] } else if bits < -0.5 { [0.86, 0.36, 0.06] } else { [0.46, 0.20, 0.07] }
        }
        Stuff::Fish => mix([0.86, 0.84, 0.80], [0.20, 0.40, 0.56], ((p[1] - 0.30) * 4.0).clamp(0.0, 1.0)),
        Stuff::Eye => [0.02; 3],
        // Every color there is, by how it's turned.
        Stuff::Disc => {
            let a = p[2].atan2(p[0]);
            if r < 0.36 {
                return [0.60, 0.62, 0.64];
            }
            let hue = a * 2.0 + r * 5.0;
            [0.0, TAU / 3.0, 2.0 * TAU / 3.0].map(|o| 0.36 + 0.34 * (hue + o).sin())
        }
        Stuff::Bag => {
            let stripes = (p[0] * 4.6 + 0.5).rem_euclid(1.0) < 0.5;
            if p[2].abs() > 0.78 { [0.74, 0.66, 0.50] } else if stripes { [0.84, 0.10, 0.07] } else { [0.92, 0.90, 0.84] }
        }
        Stuff::Corn => [0.94, 0.88, 0.64],
        Stuff::Mug => [0.10, 0.32, 0.66],
        Stuff::Tea => [0.44, 0.16, 0.03],
        Stuff::Egg => [0.88, 0.62, 0.42],
        Stuff::Pizza => {
            if PEPPERONI.iter().any(|(x, z)| (p[0] - x).hypot(p[2] - z) < 0.175) && p[1] > 0.12 {
                return [0.62, 0.08, 0.04];
            }
            if r > 1.03 || n[1] < 0.5 { [0.72, 0.42, 0.15] } else { mix([0.95, 0.68, 0.18], [0.80, 0.26, 0.06], (0.5 + 0.5 * (p[0] * 11.0).sin() * (p[2] * 10.0).cos()).powi(3)) }
        }
        Stuff::Tomato => [0.80, 0.06, 0.03],
        Stuff::Leaf => [0.12, 0.42, 0.06],
        Stuff::Pillow => {
            // Ticking.
            if (p[0] * 3.6).rem_euclid(1.0) < 0.14 { [0.22, 0.34, 0.62] } else { [0.88, 0.88, 0.90] }
        }
    }
}

fn gloss(m: Stuff) -> f32 {
    match m {
        Stuff::Glass | Stuff::Disc | Stuff::Eye => 0.55,
        Stuff::Tomato | Stuff::Mug | Stuff::Tea | Stuff::Bowl => 0.45,
        Stuff::Fish | Stuff::Cup | Stuff::Egg => 0.22,
        _ => 0.04,
    }
}

/// A disc in a microwave: lightning, a new lot each picture or two.
fn sparks(tick: u32, w: usize, h: usize, picture: &mut [[u8; 3]]) {
    let mut n = u64::from(tick / 2).wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    let mut next = move || {
        n ^= n << 13;
        n ^= n >> 7;
        n ^= n << 17;
        (n >> 40) as f32 / (1u64 << 24) as f32
    };
    if next() < 0.35 {
        return;
    }
    for _ in 0..2 {
        let (mut x, mut y) = (w as f32 * (0.25 + 0.5 * next()), h as f32 * (0.45 + 0.25 * next()));
        for _ in 0..(5 + (next() * 5.0) as usize) {
            let (dx, dy) = ((next() - 0.5) * w as f32 * 0.28, (next() - 0.62) * h as f32 * 0.24);
            let steps = dx.abs().max(dy.abs()).ceil().max(1.0);
            for i in 0..steps as usize {
                let (sx, sy) = (x + dx * i as f32 / steps, y + dy * i as f32 / steps);
                for (ox, oy, much) in [(0, 0, 1.0), (1, 0, 0.45), (-1, 0, 0.45), (0, 1, 0.45), (0, -1, 0.45)] {
                    let (px, py) = (sx as i32 + ox, sy as i32 + oy);
                    if (0..w as i32).contains(&px) && (0..h as i32).contains(&py) {
                        let c = &mut picture[py as usize * w + px as usize];
                        *c = [0, 1, 2].map(|i| (f32::from(c[i]) + [190.0, 215.0, 255.0][i] * much).min(255.0) as u8);
                    }
                }
            }
            (x, y) = (x + dx, y + dy);
        }
    }
}

/// Steam off what's done: three wisps going up.
fn steam(tick: u32, w: usize, h: usize, picture: &mut [[u8; 3]]) {
    // The wisps come round in this: it's counted for days, and a tick's too little beside those to count in.
    let t = (f64::from(tick) / f64::from(FPS) % (10.0 * std::f64::consts::TAU)) as f32;
    for (i, at) in [0.34f32, 0.50, 0.66].into_iter().enumerate() {
        for y in 0..h {
            let up = 1.0 - y as f32 / h as f32;
            let x = (at + 0.045 * (up * 9.0 - t * 2.2 + i as f32 * 2.0).sin()) * w as f32;
            let dense = 0.42 * (PI * ((up - 0.38) / 0.62).clamp(0.0, 1.0)).sin() * (0.7 + 0.3 * (up * 7.0 - t * 1.7 + i as f32).sin());
            let wide = w as f32 * (0.018 + 0.03 * up);
            for px in (x - 3.0 * wide).max(0.0) as usize..((x + 3.0 * wide).max(0.0) as usize + 1).min(w) {
                let much = dense * (-((px as f32 + 0.5 - x) / wide).powi(2)).exp();
                let c = &mut picture[y * w + px];
                *c = c.map(|v| (f32::from(v) * (1.0 - much) + 225.0 * much) as u8);
            }
        }
    }
}

fn at(from: V, along: V, t: f32) -> V {
    [from[0] + along[0] * t, from[1] + along[1] * t, from[2] + along[2] * t]
}

fn dot(a: V, b: V) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn unit(v: V) -> V {
    let long = dot(v, v).sqrt().max(1e-6);
    v.map(|c| c / long)
}

fn mix(a: V, b: V, t: f32) -> V {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

fn min(a: (f32, Stuff), b: (f32, Stuff)) -> (f32, Stuff) {
    if b.0 < a.0 { b } else { a }
}

fn smooth(a: f32, b: f32, k: f32) -> f32 {
    let h = (0.5 + 0.5 * (b - a) / k).clamp(0.0, 1.0);
    b + (a - b) * h - k * h * (1.0 - h)
}

fn ball(p: V, r: f32) -> f32 {
    dot(p, p).sqrt() - r
}

/// A ball drawn out by `r` each way: near enough a distance.
fn egg_shape(p: V, r: V) -> f32 {
    let k = [p[0] / r[0], p[1] / r[1], p[2] / r[2]];
    let k1 = [k[0] / r[0], k[1] / r[1], k[2] / r[2]];
    let (a, b) = (dot(k, k).sqrt(), dot(k1, k1).sqrt());
    if b < 1e-6 { -r[0].min(r[1]).min(r[2]) } else { a * (a - 1.0) / b }
}

/// A disk lying flat, `r` from its middle and `y` above it: `wide` across to its edge, `half` thick each way.
fn disk(r: f32, y: f32, wide: f32, half: f32) -> f32 {
    let (dx, dy) = (r - wide, y.abs() - half);
    dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0)
}

fn boxed(p: V, half: V, round: f32) -> f32 {
    let d = [p[0].abs() - half[0], p[1].abs() - half[1], p[2].abs() - half[2]];
    let out = d.map(|v| v.max(0.0));
    dot(out, out).sqrt() + d[0].max(d[1]).max(d[2]).min(0.0) - round
}

fn capsule(p: V, a: V, b: V, r: f32) -> f32 {
    let (pa, ba) = ([p[0] - a[0], p[1] - a[1], p[2] - a[2]], [b[0] - a[0], b[1] - a[1], b[2] - a[2]]);
    let h = (dot(pa, ba) / dot(ba, ba)).clamp(0.0, 1.0);
    ball([pa[0] - ba[0] * h, pa[1] - ba[1] * h, pa[2] - ba[2] * h], r)
}
