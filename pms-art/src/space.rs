//! The pictures in PTV's notifications (the TAP's scene.rs): the planets, Mercury to Neptune, a planet that's an eight ball,
//! two small planets from before there were the real ones, a red and white beach ball that turns, and the space station. Each is drawn here
//! from nothing, a point at a time: a sphere lit from the top left, what's painted on it worked out from where on the sphere
//! the point is, sixteen samples to a pixel. They're shown at a quarter of the size they're drawn, a planet 8 to 22 pixels
//! across on something nearly black, so each has to be itself at a glance: by its color first, then by one or two big
//! marks. Nothing's copied from anywhere, and nothing's left to chance: the same pictures every time.

use resvg::tiny_skia;
use std::f32::consts::{FRAC_PI_2, PI};

type Rgba = [f32; 4];
type V = [f32; 3];

const NONE: Rgba = [0.0; 4];
/// Where the light is: up, to the left, and this side of the picture.
const LIGHT: V = [-0.50, -0.60, 0.62];

fn dot(a: V, b: V) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn norm(a: V) -> V {
    let l = dot(a, a).sqrt().max(1e-6);
    [a[0] / l, a[1] / l, a[2] / l]
}

fn hex(c: u32) -> [f32; 3] {
    [((c >> 16) & 255) as f32 / 255.0, ((c >> 8) & 255) as f32 / 255.0, (c & 255) as f32 / 255.0]
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0);
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

/// Turned about the x axis (nodding) by `a`, then about the z axis (leaning) by `b`.
fn turned(n: V, a: f32, b: f32) -> V {
    let (sa, ca, sb, cb) = (a.sin(), a.cos(), b.sin(), b.cos());
    let (x, y, z) = (n[0] * cb - n[1] * sb, n[0] * sb + n[1] * cb, n[2]);
    [x, y * ca - z * sa, y * sa + z * ca]
}

/// A point of a ball's face, `n` out from its middle (the picture's x and y, and z towards whoever's looking), painted `paint`
/// and lit: dull, or with a `shine` on it where the light bounces straight back.
fn lit(n: V, paint: [f32; 3], shine: f32) -> [f32; 3] {
    let l = norm(LIGHT);
    let diffuse = dot(n, l).max(0.0);
    // Darker towards its edge on the far side from the light, as a ball is.
    let shade = 0.30 + 0.78 * diffuse;
    let half = norm([l[0], l[1], l[2] + 1.0]);
    let glint = dot(n, half).max(0.0).powf(38.0) * shine;
    [(paint[0] * shade + glint).min(1.0), (paint[1] * shade + glint).min(1.0), (paint[2] * shade + glint).min(1.0)]
}

/// A picture `w` by `h`, each pixel sixteen samples of `at(x, y)`, as a PNG.
fn picture(w: u32, h: u32, at: impl Fn(f32, f32) -> Rgba) -> Result<Vec<u8>, String> {
    const SS: u32 = 4;
    let mut out = tiny_skia::Pixmap::new(w, h).ok_or("no pixmap")?;
    for y in 0..h {
        for x in 0..w {
            let mut sum = [0.0f32; 4];
            for sy in 0..SS {
                for sx in 0..SS {
                    let c = at(x as f32 + (sx as f32 + 0.5) / SS as f32, y as f32 + (sy as f32 + 0.5) / SS as f32);
                    // Colors count for as much as there is of them.
                    for (s, v) in sum.iter_mut().zip([c[0] * c[3], c[1] * c[3], c[2] * c[3], c[3]]) {
                        *s += v;
                    }
                }
            }
            let n = (SS * SS) as f32;
            let a = (sum[3] / n * 255.0).round().clamp(0.0, 255.0) as u8;
            let part = |v: f32| ((v / n * 255.0).round().clamp(0.0, 255.0) as u8).min(a);
            if let Some(p) = tiny_skia::PremultipliedColorU8::from_rgba(part(sum[0]), part(sum[1]), part(sum[2]), a) {
                out.pixels_mut()[(y * w + x) as usize] = p;
            }
        }
    }
    out.encode_png().map_err(|e| e.to_string())
}

/// The point of a ball of radius `r` about (`cx`, `cy`) that's under (`x`, `y`), if there's one.
fn on_ball(x: f32, y: f32, cx: f32, cy: f32, r: f32) -> Option<V> {
    let (u, v) = ((x - cx) / r, (y - cy) / r);
    let d = u * u + v * v;
    (d <= 1.0).then(|| [u, v, (1.0 - d).sqrt()])
}

/// The beach ball, `turn` of the way through a third of a turn about its own axis, the one its squares go round: a third,
/// because that's as far as it goes before it looks the same again. Red and white, in squares, six round it and three from
/// top to bottom, with a white cap at each end. Shiny.
///
/// How it's seen: its axis is tipped towards whoever's looking, far enough for the whole of the top cap to show, and it
/// leans to the right, the way the ball drifts across the card. It turns so that the squares cross its face from left to
/// right, and a little downhill for the lean: the near side goes the way the ball's going, as the top of a ball does when
/// it rolls along under your eyes. The light doesn't turn with it: the shine stays where it is, and the squares pass under.
fn ball_turned(size: u32, turn: f32) -> Result<Vec<u8>, String> {
    // How far the axis is tipped this way and how far it leans to the right, and how far up the ball its caps begin.
    const TIP: f32 = 0.66;
    const LEAN: f32 = 0.38;
    const CAP: f32 = 1.10;
    let (c, r) = (size as f32 / 2.0, size as f32 / 2.0 - 1.0);
    let (red, white) = (hex(0xE2_1B_2A), hex(0xFB_FA_F4));
    picture(size, size, |x, y| {
        let Some(n) = on_ball(x, y, c, c, r) else { return NONE };
        let p = turned(n, TIP, -LEAN);
        let (around, up) = (p[0].atan2(p[2]), p[1].clamp(-1.0, 1.0).asin());
        let cap = up.abs() > CAP;
        // Two squares go by in a third of a turn: a red one and a white one.
        let square = (around / (PI / 3.0) - 2.0 * turn).floor() as i32 + ((up + FRAC_PI_2) / (PI / 3.0)).floor() as i32;
        let paint = if cap || square.rem_euclid(2) == 0 { white } else { red };
        let [r_, g, b] = lit(n, paint, 0.85);
        [r_, g, b, 1.0]
    })
}

/// The ball as it starts: the first of `ball_frames`.
pub fn ball(size: u32) -> Result<Vec<u8>, String> {
    ball_turned(size, 0.0)
}

/// The ball turning, in `frames` pictures: a third of a turn, evenly, so that the first follows the last with no jump and
/// they can be shown round and round.
pub fn ball_frames(size: u32, frames: u32) -> Result<Vec<Vec<u8>>, String> {
    (0..frames).map(|i| ball_turned(size, i as f32 / frames as f32)).collect()
}

/// The eight ball, for a planet: black and glossy, its white spot turned a little away, with the 8 in it.
pub fn eight(size: u32) -> Result<Vec<u8>, String> {
    let (c, r) = (size as f32 / 2.0, size as f32 / 2.0 - 1.0);
    let spot = norm([-0.22, -0.12, 0.96]);
    // The spot's own left-to-right and top-to-bottom, on the ball.
    let across = norm([spot[2], 0.0, -spot[0]]);
    let down = [spot[1] * across[2] - spot[2] * across[1], spot[2] * across[0] - spot[0] * across[2], spot[0] * across[1] - spot[1] * across[0]];
    picture(size, size, |x, y| {
        let Some(n) = on_ball(x, y, c, c, r) else { return NONE };
        let (black, white) = (hex(0x10_10_14), hex(0xF4_F2_EA));
        let mut paint = black;
        if dot(n, spot) > 0.80 {
            paint = white;
            // The 8: two rings, the lower the bigger.
            let (u, v) = (dot(n, across) / 0.60, -dot(n, down) / 0.60);
            let ring = |cy: f32, r: f32| (((u * u + (v - cy) * (v - cy)).sqrt()) - r).abs() < 0.085;
            if ring(-0.30, 0.22) || ring(0.26, 0.27) {
                paint = black;
            }
        }
        let [r_, g, b] = lit(n, paint, 0.95);
        // Black on black: its edge catches a little of the sky's light, so that it's a ball and not a hole.
        let edge = (1.0 - n[2]).powi(3) * 0.75;
        [(r_ + 0.30 * edge).min(1.0), (g + 0.38 * edge).min(1.0), (b + 0.62 * edge).min(1.0), 1.0]
    })
}

/// Nothing below `a`, all of it above `b`, and smoothly from the one to the other between.
fn step(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Blotches, with nothing left to chance: waves through the ball three ways, each bent by another, about `f` of them across
/// it. From -1 to 1, mostly nearer the middle.
fn blotch(p: V, f: f32) -> f32 {
    let (x, y, z) = (p[0] * f, p[1] * f, p[2] * f);
    ((x + 1.3 * (y * 1.7 + 0.9).sin()).sin() + (y * 1.2 + 1.4 * (z * 1.5 + 2.1).sin() + 0.6).sin() + (z * 0.9 + 1.2 * (x * 1.9 + 4.0).sin() + 2.5).sin()) / 3.0
}

/// Where on a planet a point of it is, once it's turned (`turned`): how far east, from the middle of its face, and how far
/// north, which is up in the picture.
fn east_north(p: V) -> (f32, f32) {
    (p[0].atan2(p[2]), -p[1].clamp(-1.0, 1.0).asin())
}

/// A planet `size` across, each point of its face (as `on_ball` gives it) painted by `paint`, and lit. With `air`, it's a
/// little smaller, for the glow of that color round it, as `banded`'s is.
fn planet(size: u32, air: Option<u32>, shine: f32, paint: impl Fn(V) -> [f32; 3]) -> Result<Vec<u8>, String> {
    let c = size as f32 / 2.0;
    let r = if air.is_some() { c * 0.78 } else { c - 1.0 };
    picture(size, size, |x, y| {
        let Some(n) = on_ball(x, y, c, c, r) else {
            // The air round it: a glow that's gone by the picture's edge.
            let Some(glow) = air else { return NONE };
            let far = (((x - c).powi(2) + (y - c).powi(2)).sqrt() - r) / (c - r);
            let [r_, g, b] = hex(glow);
            return [r_, g, b, (1.0 - far).clamp(0.0, 1.0).powi(2) * 0.55];
        };
        let [r_, g, b] = lit(n, paint(n), shine);
        [r_, g, b, 1.0]
    })
}

/// Mercury: small, grey-brown and bare, blotched, with craters: each a dark floor in a pale rim.
pub fn mercury(size: u32) -> Result<Vec<u8>, String> {
    // The craters go round the ball in a spiral, pole to pole, which spreads them evenly over it; they come in four sizes, in
    // turn.
    const CRATERS: usize = 14;
    let craters: Vec<(V, f32)> = (0..CRATERS)
        .map(|i| {
            let y = 1.0 - 2.0 * (i as f32 + 0.5) / CRATERS as f32;
            let (flat, round) = ((1.0 - y * y).sqrt(), i as f32 * 2.4);
            ([flat * round.cos(), y, flat * round.sin()], 0.20 + 0.07 * ((i * 3) % 4) as f32)
        })
        .collect();
    planet(size, None, 0.0, |n| {
        let p = turned(n, 0.20, -0.30);
        let mut paint = mix(hex(0xB4_A4_92), hex(0x64_58_50), 0.5 + 1.5 * blotch(p, 2.2));
        for (at, wide) in &craters {
            // How far from the crater's middle, in craters.
            let far = (2.0 - 2.0 * dot(p, *at)).max(0.0).sqrt() / wide;
            if far < 0.72 {
                paint = mix(paint, hex(0x4E_44_3E), 0.50);
            } else if far < 1.0 {
                paint = mix(paint, hex(0xD8_CC_B8), 0.50);
            }
        }
        paint
    })
}

/// Venus: all cloud, cream and pale yellow, in streaks that sweep back from the middle of its face to both poles.
pub fn venus(size: u32) -> Result<Vec<u8>, String> {
    planet(size, None, 0.10, |n| {
        let p = turned(n, 0.12, -0.30);
        let (east, north) = east_north(p);
        // The streaks: V's lying on their sides, one inside the next, their points on the equator; and bent, so that they're
        // cloud and not stripes.
        let sweep = north.abs() * 5.0 + east * 1.5 + 0.7 * (east * 2.0 + north * 3.0).sin() + 0.8 * blotch(p, 2.0);
        let wave = sweep.sin();
        let paint = if wave > 0.0 { mix(hex(0xF6_E6_B4), hex(0xFF_F8_E2), wave) } else { mix(hex(0xF6_E6_B4), hex(0xE2_C2_7E), -wave) };
        // Paler towards its poles, where the cloud's thickest.
        mix(paint, hex(0xFF_F6_DC), step(0.9, 1.4, north.abs()) * 0.6)
    })
}

/// Mars: rust red, lighter here and there, with its dark markings and the white cap at its north pole, which is tipped this
/// way so that it shows.
pub fn mars(size: u32) -> Result<Vec<u8>, String> {
    planet(size, None, 0.05, |n| {
        let p = turned(n, 0.45, 0.30);
        let (east, north) = east_north(p);
        let mut paint = mix(hex(0xC8_55_3A), hex(0xEE_96_58), 0.5 + 1.2 * blotch(p, 1.6));
        // The dark markings: where the blotches of another size run deepest, and nowhere near the cap.
        let dark = step(0.10, 0.34, blotch([p[2], p[1], -p[0]], 2.3)) * (1.0 - step(0.5, 0.9, north));
        paint = mix(paint, hex(0x6A_2C_26), dark * 0.85);
        // The cap, its edge wavering a little.
        let cap = step(1.06, 1.12, north + 0.05 * (east * 5.0).sin());
        mix(paint, hex(0xFA_F6_F0), cap)
    })
}

/// Jupiter: its belts and zones, creams and browns, their edges wavering, and the red spot in the south with a pale collar.
pub fn jupiter(size: u32) -> Result<Vec<u8>, String> {
    // The bands from the south pole up: how far north each one ends, in degrees, and its color.
    const BANDS: [(f32, u32); 11] = [(-62.0, 0x8A_76_66), (-47.0, 0xD8_C3_A0), (-37.0, 0xAE_80_58), (-21.0, 0xF2_E4_C6), (-7.0, 0xA8_62_38), (7.0, 0xFC_F3_DE), (20.0, 0x9C_56_34), (34.0, 0xF0_E0_BE), (44.0, 0xB4_86_5C), (60.0, 0xD6_C0_9A), (90.0, 0x8E_7A_68)];
    // Where the spot is (east and north, in degrees), and half its width and height.
    const SPOT: (f32, f32, f32, f32) = (-20.0, -22.0, 17.0, 9.5);
    planet(size, None, 0.06, |n| {
        let p = turned(n, 0.06, -0.10);
        let (east, north) = east_north(p);
        // Each band's edge wavers as it goes round, and is a little soft.
        let wavering = north.to_degrees() + 1.3 * (east * 6.0 + north * 3.0).sin() + 0.8 * (east * 13.0 - 1.0).sin();
        let mut paint = hex(BANDS[0].1);
        for pair in BANDS.windows(2) {
            paint = mix(paint, hex(pair[1].1), step(pair[0].0 - 1.5, pair[0].0 + 1.5, wavering));
        }
        // The spot: how far from its middle, in spots. Redder in its middle; the collar round it is the zone's cream.
        let (east, north) = (east.to_degrees(), north.to_degrees());
        let far = (((east - SPOT.0) * SPOT.1.to_radians().cos() / SPOT.2).powi(2) + ((north - SPOT.1) / SPOT.3).powi(2)).sqrt();
        paint = mix(paint, hex(0xF4_E6_CA), (1.0 - step(1.15, 1.6, far)) * 0.9);
        mix(paint, mix(hex(0xC8_38_20), hex(0xD8_58_2E), far), 1.0 - step(0.85, 1.1, far))
    })
}

/// Uranus: pale cyan-green and nearly bare, tipped right over, so that its pole looks out of the picture's left: a shade
/// paler round it, and a faint band or two. Air round it. Its ring was tried, nearly upright as it's seen, and left out:
/// thin and faint enough to be Uranus's, it's a smudge at the size this is shown, and the room for it makes the planet a
/// fifth smaller than Neptune beside it.
pub fn uranus(size: u32) -> Result<Vec<u8>, String> {
    let pole = norm([-0.78, -0.20, 0.59]);
    planet(size, Some(0x9C_F2_E6), 0.10, |n| {
        let round_pole = dot(n, pole);
        let paint = mix(hex(0x8F_DE_D8), hex(0xC8_F6_EC), step(0.1, 0.95, round_pole));
        mix(paint, hex(0x7C_D2_D0), 0.25 * (0.5 + 0.5 * (round_pole * 9.0).sin()) * step(-0.6, 0.2, round_pole))
    })
}

/// Neptune: deep blue, in bands of deeper and lighter, with a dark spot in the south, a white streak of cloud along the
/// spot's edge and another in the north. Air round it.
pub fn neptune(size: u32) -> Result<Vec<u8>, String> {
    // A streak of cloud: thin from north to south, long from east to west, and thinning to its ends. How much of it is here.
    let streak = |east: f32, north: f32, at: (f32, f32), long: f32, thin: f32| {
        let (e, n) = ((east - at.0) / long, (north - at.1 - 0.10 * (east - at.0)) / thin);
        (1.0 - e * e).max(0.0) * (1.0 - n * n).max(0.0)
    };
    planet(size, Some(0x5C_8C_FF), 0.14, |n| {
        let p = turned(n, 0.22, -0.42);
        let (east, north) = east_north(p);
        let band = (north * 5.0 + 0.5 + 0.25 * (east * 3.0).sin()).sin();
        let mut paint = if band > 0.0 { mix(hex(0x3C_62_E6), hex(0x5E_8E_F8), band) } else { mix(hex(0x3C_62_E6), hex(0x26_3E_B8), -band) };
        // The dark spot: how far from its middle, in spots.
        let far = (((east - 0.30) / 0.36).powi(2) + ((north + 0.36) / 0.20).powi(2)).sqrt();
        paint = mix(paint, hex(0x14_1E_6E), 1.0 - step(0.75, 1.1, far));
        let cloud = (streak(east, north, (0.26, -0.62), 0.40, 0.055) + streak(east, north, (-0.35, 0.42), 0.60, 0.07)).min(1.0);
        mix(paint, hex(0xF0_F6_FF), cloud.sqrt() * 0.9)
    })
}

/// Saturn, `w` by `h`: the planet in its bands, and its rings round it, leaning, in front of it below and behind it above,
/// with the dark gap in them.
pub fn saturn(w: u32, h: u32) -> Result<Vec<u8>, String> {
    let (cx, cy, r) = (w as f32 / 2.0, h as f32 / 2.0, h as f32 * 0.27);
    // How far the rings lean in the picture, and how far they're tipped towards whoever's looking (as the sine of it).
    let (lean, tip) = (-0.26f32, 0.34f32);
    picture(w, h, |x, y| {
        // The picture turned so that the rings lie level.
        let (dx, dy) = (x - cx, y - cy);
        let (u, v) = (dx * lean.cos() + dy * lean.sin(), -dx * lean.sin() + dy * lean.cos());
        // The planet, if it's under here.
        let body = on_ball(x, y, cx, cy, r).map(|n| {
            let p = turned(n, tip.asin(), lean);
            let up = p[1].clamp(-1.0, 1.0).asin();
            let band = (up * 9.0).sin() * 0.5 + (up * 21.0).sin() * 0.25;
            let paint = if band > 0.0 { mix(hex(0xE3_C5_8B), hex(0xF4_E2_B8), band * 1.6) } else { mix(hex(0xE3_C5_8B), hex(0xB8_8C_52), -band * 1.6) };
            (n[2] * r, lit(n, paint, 0.10))
        });
        // The rings, if they're under here: how far out along them this point is, in planets, and how near it is.
        let out = (u * u + (v / tip) * (v / tip)).sqrt() / r;
        let ring = ((1.38..=2.30).contains(&out) && !(1.86..=1.96).contains(&out)).then(|| {
            // In bands of their own, brightest in the middle of each half; the planet's shadow falls across them behind it.
            let shade = 0.72 + 0.28 * ((out - 1.38) * 9.0).sin().abs();
            let paint = mix(hex(0xD8_C0_8A), hex(0xFF_F2_C8), shade);
            let near = v / tip * (1.0 - tip * tip).sqrt();
            let shadowed = near < 0.0 && u.abs() < r * 0.98 && u > -r * 0.2;
            let k = if shadowed { 0.45 } else { 1.0 };
            (near, [paint[0] * shade * k, paint[1] * shade * k, paint[2] * shade * k], 0.92)
        });
        match (body, ring) {
            (Some((z, _)), Some((near, c, a))) if near > z => [c[0], c[1], c[2], a],
            (Some((_, c)), _) => [c[0], c[1], c[2], 1.0],
            (None, Some((_, c, a))) => [c[0], c[1], c[2], a],
            (None, None) => NONE,
        }
    })
}

/// The space station, from below, as it's drawn small everywhere: its truss across, four gold wings at each end of it, its modules
/// down the middle.
pub fn station(size: u32) -> Result<Vec<u8>, String> {
    let s = size as f32 / 80.0;
    let within = |v: f32, lo: f32, hi: f32| (lo..hi).contains(&v);
    picture(size, size, |x, y| {
        let (x, y) = ((x / s - 40.0).abs(), y / s - 40.0);
        let color = if within(x, 0.0, 5.0) && within(y, -17.0, 17.0) {
            // The modules: round, so lighter along the middle, with a seam or two.
            let seam = within(y.rem_euclid(11.0), 0.0, 1.2);
            mix(hex(0xF6_F6_F2), hex(0xA8_AE_B8), (x / 5.0).powi(2) + if seam { 0.5 } else { 0.0 })
        } else if within(y, -2.0, 2.0) && x < 37.0 {
            hex(0xD2_D6_DE)
        } else if (within(x, 15.0, 23.0) || within(x, 28.0, 36.0)) && within(y.abs(), 5.0, 30.0) {
            // The wings, a dark line down each and across every so often.
            let middle = if x < 25.0 { 19.0 } else { 32.0 };
            let line = (x - middle).abs() < 0.7 || (y.abs() - 5.0).rem_euclid(6.0) < 0.9;
            if line { hex(0x7A_52_1C) } else { hex(0xE2_A2_3C) }
        } else {
            return NONE;
        };
        [color[0], color[1], color[2], 1.0]
    })
}

/// Every picture, by the name of its file: what the daemon ships and the TAP shows (its scene.rs has the names it uses).
/// The ball by itself is the first of its frames: what's shown where its turning can't be.
pub fn all() -> Result<Vec<(&'static str, Vec<u8>)>, String> {
    let mut all = vec![("ptv-saturn.png", saturn(160, 96)?), ("ptv-eight.png", eight(64)?), ("ptv-ball.png", ball(80)?)];
    all.extend([("ptv-mercury.png", mercury(32)?), ("ptv-venus.png", venus(44)?), ("ptv-mars.png", mars(40)?), ("ptv-jupiter.png", jupiter(88)?), ("ptv-uranus.png", uranus(56)?), ("ptv-neptune.png", neptune(56)?)]);
    all.extend(BALL_FRAMES.into_iter().zip(ball_frames(80, BALL_FRAMES.len() as u32)?));
    all.push(("ptv-station.png", station(80)?));
    Ok(all)
}

/// The turning ball's files, in the order they're shown.
const BALL_FRAMES: [&str; 16] = [
    "ptv-ball-00.png", "ptv-ball-01.png", "ptv-ball-02.png", "ptv-ball-03.png", "ptv-ball-04.png", "ptv-ball-05.png", "ptv-ball-06.png", "ptv-ball-07.png",
    "ptv-ball-08.png", "ptv-ball-09.png", "ptv-ball-10.png", "ptv-ball-11.png", "ptv-ball-12.png", "ptv-ball-13.png", "ptv-ball-14.png", "ptv-ball-15.png",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pictures_are_the_same_every_time_and_see_through_round_their_edges() {
        let once = all().unwrap();
        let again = all().unwrap();
        assert_eq!(once.iter().map(|(n, b)| (*n, b.len())).collect::<Vec<_>>(), again.iter().map(|(n, b)| (*n, b.len())).collect::<Vec<_>>());
        for ((name, a), (_, b)) in once.iter().zip(&again) {
            assert_eq!(a, b, "{name}");
            let picture = tiny_skia::Pixmap::decode_png(a).unwrap();
            assert_eq!(picture.pixels()[0].alpha(), 0, "{name}: its corner");
            let middle = picture.pixels()[(picture.height() / 2 * picture.width() + picture.width() / 2) as usize];
            assert_eq!(middle.alpha(), 255, "{name}: its middle");
        }
    }

    /// The ball's red and its white, in the light or out of it: it's which of red, green and blue there's most of that says,
    /// not how bright. (Not the shine on a red square, which is pink.)
    fn is_red(r: u8, g: u8, b: u8) -> bool {
        r > 60 && r as u32 > 3 * g.max(b) as u32
    }

    fn is_white(r: u8, g: u8, b: u8) -> bool {
        r > 60 && r.abs_diff(g) < 12 && r.abs_diff(b) < 20
    }

    #[test]
    fn every_picture_has_its_name_and_its_size() {
        let all = all().unwrap();
        let sizes: Vec<(&str, u32, u32)> = all.iter().map(|(name, png)| (*name, tiny_skia::Pixmap::decode_png(png).unwrap())).map(|(name, p)| (name, p.width(), p.height())).collect();
        let planets = [("ptv-saturn.png", 160, 96), ("ptv-eight.png", 64, 64), ("ptv-ball.png", 80, 80), ("ptv-mercury.png", 32, 32), ("ptv-venus.png", 44, 44), ("ptv-mars.png", 40, 40), ("ptv-jupiter.png", 88, 88), ("ptv-uranus.png", 56, 56), ("ptv-neptune.png", 56, 56)];
        let frames: Vec<(&str, u32, u32)> = BALL_FRAMES.iter().map(|name| (*name, 80, 80)).collect();
        assert_eq!(sizes, [&planets[..], &frames[..], &[("ptv-station.png", 80, 80)]].concat());
        for (i, name) in BALL_FRAMES.iter().enumerate() {
            assert_eq!(*name, format!("ptv-ball-{i:02}.png"));
        }
        // The ball by itself is the first of its frames.
        let named = |name: &str| &all.iter().find(|(n, _)| *n == name).unwrap().1;
        assert_eq!(named("ptv-ball.png"), named("ptv-ball-00.png"));
    }

    #[test]
    fn the_ball_turns_under_a_light_that_stays_and_comes_back_to_where_it_began() {
        let pixels = |png: &[u8]| tiny_skia::Pixmap::decode_png(png).unwrap().pixels().to_vec();
        // How many pixels of two pictures are plainly not the same: further apart than one sample of the sixteen could put them.
        let apart = |a: &[u8], b: &[u8]| pixels(a).iter().zip(pixels(b)).filter(|(a, b)| [(a.red(), b.red()), (a.green(), b.green()), (a.blue(), b.blue()), (a.alpha(), b.alpha())].iter().any(|(a, b)| a.abs_diff(*b) > 24)).count();
        let frames = ball_frames(80, 16).unwrap();
        assert_eq!(frames[0], ball(80).unwrap());
        for (i, a) in frames.iter().enumerate() {
            // Every frame is the red and white ball, and none is another over again; the next one is a step on, not a jump.
            let p = pixels(a);
            let (red, white) = (p.iter().filter(|c| is_red(c.red(), c.green(), c.blue())).count(), p.iter().filter(|c| is_white(c.red(), c.green(), c.blue())).count());
            assert!(red > 1000 && white > 1500 && red + white > 4000, "frame {i}: {red} red, {white} white");
            for (j, b) in frames.iter().enumerate().skip(i + 1) {
                assert!(apart(a, b) > 150, "frames {i} and {j} are alike");
            }
            let step = apart(a, &frames[(i + 1) % 16]);
            assert!(step < 900, "from frame {i} to the next: {step} pixels");
            // The light's where it was: the shine is up on the left whatever color is passing under it, and the far edge is dark.
            let (shine, dark) = (p[27 * 80 + 29], p[66 * 80 + 62]);
            assert!(shine.red() > 200 && shine.green() > 200 && shine.blue() > 200, "frame {i}: the shine");
            assert!(dark.alpha() == 255 && dark.red() < 100 && dark.green() < 100 && dark.blue() < 100, "frame {i}: the dark side");
        }
        // The sixteenth step is the first frame again: a third of a turn on, two squares have gone by, and it looks the same.
        assert_eq!(apart(&ball_turned(80, 1.0).unwrap(), &frames[0]), 0);
        // And nowhere on the way: half as far on, the reds are where the whites were.
        assert!(apart(&ball_turned(80, 0.5).unwrap(), &frames[0]) > 2000);
    }

    #[test]
    fn each_planet_is_its_own_color_and_has_its_marks() {
        // What's solid of a picture: where each pixel is, and its color.
        let solid = |png: &[u8]| -> Vec<(u32, u32, [f32; 3])> {
            let p = tiny_skia::Pixmap::decode_png(png).unwrap();
            let all = (0..p.height()).flat_map(|y| (0..p.width()).map(move |x| (x, y)));
            all.filter_map(|(x, y)| p.pixel(x, y).filter(|c| c.alpha() == 255).map(|c| (x, y, [c.red() as f32, c.green() as f32, c.blue() as f32]))).collect()
        };
        // The middling color of a planet's face.
        let color = |png: &[u8]| {
            let face = solid(png);
            let sum = face.iter().fold([0.0f32; 3], |s, (_, _, c)| [s[0] + c[0], s[1] + c[1], s[2] + c[2]]);
            sum.map(|v| v / face.len() as f32)
        };
        let (mercury, venus, mars, jupiter, uranus, neptune) = (mercury(32).unwrap(), venus(44).unwrap(), mars(40).unwrap(), jupiter(88).unwrap(), uranus(56).unwrap(), neptune(56).unwrap());
        // Mercury's grey, a little brown, and dull; Venus is pale yellow, and brighter than the others that have no air glowing round them.
        let [r, g, b] = color(&mercury);
        assert!(r > g && g > b && r - b < 40.0 && r < 140.0, "Mercury: {r} {g} {b}");
        let [r, g, b] = color(&venus);
        assert!(r > g && g > b && b > 0.55 * r && r > 150.0, "Venus: {r} {g} {b}");
        for (name, other) in [("Mercury", &mercury), ("Mars", &mars), ("Jupiter", &jupiter)] {
            assert!(color(other).iter().sum::<f32>() < r + g + b, "{name} is brighter than Venus");
        }
        // Mars is red, with a little white, all of it at the top.
        let [r, g, b] = color(&mars);
        assert!(r > 1.6 * g && r > 2.0 * b, "Mars: {r} {g} {b}");
        let cap: Vec<u32> = solid(&mars).iter().filter(|(_, _, c)| c.iter().all(|v| *v > 170.0)).map(|(_, y, _)| *y).collect();
        assert!(cap.len() > 15 && cap.len() < 200 && cap.iter().all(|y| *y < 20), "Mars's cap: {} pixels", cap.len());
        // Jupiter's creams and browns, with a spot much redder than any of its belts, in the south.
        let [r, g, b] = color(&jupiter);
        assert!(r > g && g > b && r < 1.5 * g, "Jupiter: {r} {g} {b}");
        let spot: Vec<u32> = solid(&jupiter).iter().filter(|(_, _, c)| c[0] > 2.2 * c[1] && c[0] > 60.0).map(|(_, y, _)| *y).collect();
        assert!(spot.len() > 100 && spot.len() < 600 && spot.iter().all(|y| *y > 44), "Jupiter's spot: {} pixels", spot.len());
        // Uranus is pale and green-blue; Neptune is a deep blue, with a dark spot in the south and white cloud.
        let [r, g, b] = color(&uranus);
        assert!(g > r + 20.0 && b > r + 15.0 && g >= b && r > 0.5 * g, "Uranus: {r} {g} {b}");
        let [r, g, b] = color(&neptune);
        assert!(b > 2.0 * r && b > 1.4 * g, "Neptune: {r} {g} {b}");
        let face = solid(&neptune);
        let (cloud, spot) = (face.iter().filter(|(_, _, c)| c.iter().all(|v| *v > 170.0)).count(), face.iter().filter(|(_, y, c)| *y > 28 && c[2] < 90.0 && c[2] > 2.0 * c[0]).count());
        assert!(cloud > 10 && spot > 40, "Neptune: {cloud} pixels of cloud, {spot} of its spot");
    }

    #[test]
    fn the_ball_is_red_and_white_and_the_eight_ball_is_black_with_a_white_spot() {
        let count = |png: &[u8], is: &dyn Fn(u8, u8, u8) -> bool| {
            let p = tiny_skia::Pixmap::decode_png(png).unwrap();
            p.pixels().iter().filter(|c| c.alpha() == 255 && is(c.red(), c.green(), c.blue())).count()
        };
        let ball = ball(80).unwrap();
        let (red, white) = (count(&ball, &is_red), count(&ball, &is_white));
        assert!(red > 1000 && white > 1500, "{red} red, {white} white");
        let eight = eight(64).unwrap();
        let (black, spot) = (count(&eight, &|r, g, b| r < 60 && g < 60 && b < 60), count(&eight, &|r, g, b| r > 170 && g > 170 && b > 160));
        assert!(black > 1500 && spot > 150 && spot < black, "{black} black, {spot} white");
    }
}
