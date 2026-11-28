//! The pictures in PTV's notifications (the TAP's scene.rs): Saturn, a planet that's an eight ball, two small planets, and a
//! red and white beach ball, each drawn here from nothing, a point at a time: a sphere lit from the top left, what's painted on
//! it worked out from where on the sphere the point is, sixteen samples to a pixel. Nothing's copied from anywhere, and nothing's
//! left to chance: the same pictures every time.

use resvg::tiny_skia;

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

/// The beach ball: red and white, in squares, six round it and four from top to bottom, a white cap at each end; tipped
/// towards whoever's looking and leaning, so that a cap and the squares' corners show. Shiny.
pub fn ball(size: u32) -> Result<Vec<u8>, String> {
    let (c, r) = (size as f32 / 2.0, size as f32 / 2.0 - 1.0);
    let (red, white) = (hex(0xE2_1B_2A), hex(0xFB_FA_F4));
    picture(size, size, |x, y| {
        let Some(n) = on_ball(x, y, c, c, r) else { return NONE };
        let p = turned(n, 0.62, 0.38);
        let (around, up) = (p[0].atan2(p[2]), p[1].clamp(-1.0, 1.0).asin());
        let cap = up.abs() > 1.22;
        let square = (around / (std::f32::consts::PI / 3.0)).floor() as i32 + ((up + std::f32::consts::FRAC_PI_2) / (std::f32::consts::PI / 4.0)).floor() as i32;
        let paint = if cap || square.rem_euclid(2) == 0 { white } else { red };
        let [r_, g, b] = lit(n, paint, 0.85);
        [r_, g, b, 1.0]
    })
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

/// A small planet in bands that wander: of `colors`, lightest to darkest.
fn banded(size: u32, colors: [u32; 3], bands: f32, tilt: f32, halo: Option<u32>) -> Result<Vec<u8>, String> {
    let c = size as f32 / 2.0;
    // With a halo, the planet's a little smaller, for the glow round it.
    let r = if halo.is_some() { c * 0.78 } else { c - 1.0 };
    picture(size, size, |x, y| {
        let Some(n) = on_ball(x, y, c, c, r) else {
            // The air round it: a glow that's gone by the picture's edge.
            let Some(glow) = halo else { return NONE };
            let far = (((x - c).powi(2) + (y - c).powi(2)).sqrt() - r) / (c - r);
            let [r_, g, b] = hex(glow);
            return [r_, g, b, (1.0 - far).clamp(0.0, 1.0).powi(2) * 0.55];
        };
        let p = turned(n, 0.25, tilt);
        let (around, up) = (p[0].atan2(p[2]), p[1].clamp(-1.0, 1.0).asin());
        let wave = (up * bands + (around * 3.0).sin() * 0.55 + (around * 7.0 + up * 4.0).sin() * 0.18).sin();
        let paint = if wave > 0.0 { mix(hex(colors[1]), hex(colors[0]), wave) } else { mix(hex(colors[1]), hex(colors[2]), -wave) };
        let [r_, g, b] = lit(n, paint, 0.12);
        [r_, g, b, 1.0]
    })
}

/// The red planet, and the blue one with air round it.
pub fn rock(size: u32) -> Result<Vec<u8>, String> {
    banded(size, [0xF0_9A_58, 0xC8_55_3A, 0x7E_30_2A], 6.0, 0.30, None)
}

pub fn ice(size: u32) -> Result<Vec<u8>, String> {
    banded(size, [0x9C_F0_E4, 0x35_B8_C4, 0x1F_5E_A8], 4.5, -0.45, Some(0x7F_E8_FF))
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

/// Every picture, by the name of its file: what the daemon ships and the TAP shows (its scene.rs has the same names).
pub fn all() -> Result<Vec<(&'static str, Vec<u8>)>, String> {
    Ok(vec![("ptv-saturn.png", saturn(160, 96)?), ("ptv-eight.png", eight(64)?), ("ptv-rock.png", rock(48)?), ("ptv-ice.png", ice(56)?), ("ptv-ball.png", ball(80)?)])
}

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

    #[test]
    fn the_ball_is_red_and_white_and_the_eight_ball_is_black_with_a_white_spot() {
        let count = |png: &[u8], is: &dyn Fn(u8, u8, u8) -> bool| {
            let p = tiny_skia::Pixmap::decode_png(png).unwrap();
            p.pixels().iter().filter(|c| c.alpha() == 255 && is(c.red(), c.green(), c.blue())).count()
        };
        let ball = ball(80).unwrap();
        let (red, white) = (count(&ball, &|r, g, b| r > 120 && g < 70 && b < 80), count(&ball, &|r, g, b| r > 150 && g > 150 && b > 140));
        assert!(red > 800 && white > 800, "{red} red, {white} white");
        let eight = eight(64).unwrap();
        let (black, spot) = (count(&eight, &|r, g, b| r < 60 && g < 60 && b < 60), count(&eight, &|r, g, b| r > 170 && g > 170 && b > 160));
        assert!(black > 1500 && spot > 150 && spot < black, "{black} black, {spot} white");
    }
}
