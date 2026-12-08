//! THC's weather icons on the feed (feed.rs): one for every sky there is (`Sky`), by day and by night, at whatever size a pane
//! wants. Each is a few shapes (a sun, a moon, clouds, drops, flakes, a bolt, hail, fog), each with a gradient and a dark outline,
//! the way the icons of the day were drawn: worked out from the shapes' distances, a few looks a pixel, so that the edges are
//! smooth at any size. Our own, from circles and lines.

use crate::weather::Sky;

use super::pic::{Pic, Rgb, mix};

/// An icon, drawn: its side in pixels, and each pixel's color and how much of it there is.
pub(super) struct Icon {
    pub size: usize,
    px: Vec<[u8; 4]>,
}

impl Icon {
    /// Laid over `p` with its corner at (`x`, `y`).
    pub fn draw(&self, p: &mut Pic, x: i32, y: i32) {
        for (i, [r, g, b, a]) in self.px.iter().enumerate() {
            if *a > 0 {
                let (ix, iy) = ((i % self.size) as i32, (i / self.size) as i32);
                p.blend(x + ix, y + iy, [*r, *g, *b], f32::from(*a) / 255.0);
            }
        }
    }
}

type V = (f32, f32);

fn len((x, y): V) -> f32 {
    (x * x + y * y).sqrt()
}

/// How far a point is outside a shape, in the icon's units (less than none: inside).
#[derive(Clone)]
enum Shape {
    Circle(V, f32),
    /// A line with round ends, from one point to another, so thick either side.
    Line(V, V, f32),
    /// A box with round corners: its middle, half its size, the corners' radius.
    Rounded(V, V, f32),
    Polygon(Vec<V>),
    /// What's in the first and not the second.
    Minus(Box<Shape>, Box<Shape>),
    Union(Vec<Shape>),
}

fn segment(p: V, a: V, b: V) -> f32 {
    let (pa, ba) = ((p.0 - a.0, p.1 - a.1), (b.0 - a.0, b.1 - a.1));
    let t = ((pa.0 * ba.0 + pa.1 * ba.1) / (ba.0 * ba.0 + ba.1 * ba.1).max(1e-9)).clamp(0.0, 1.0);
    len((pa.0 - ba.0 * t, pa.1 - ba.1 * t))
}

impl Shape {
    fn d(&self, p: V) -> f32 {
        match self {
            Shape::Circle(c, r) => len((p.0 - c.0, p.1 - c.1)) - r,
            Shape::Line(a, b, r) => segment(p, *a, *b) - r,
            Shape::Rounded(c, half, r) => {
                let q = ((p.0 - c.0).abs() - half.0 + r, (p.1 - c.1).abs() - half.1 + r);
                len((q.0.max(0.0), q.1.max(0.0))) + q.0.max(q.1).min(0.0) - r
            }
            Shape::Polygon(points) => {
                let mut d = f32::MAX;
                let mut inside = false;
                for i in 0..points.len() {
                    let (a, b) = (points[i], points[(i + 1) % points.len()]);
                    d = d.min(segment(p, a, b));
                    if (a.1 > p.1) != (b.1 > p.1) && p.0 < (b.0 - a.0) * (p.1 - a.1) / (b.1 - a.1) + a.0 {
                        inside = !inside;
                    }
                }
                if inside { -d } else { d }
            }
            Shape::Minus(a, b) => a.d(p).max(-b.d(p)),
            Shape::Union(all) => all.iter().map(|s| s.d(p)).fold(f32::MAX, f32::min),
        }
    }
}

/// A shape as it's painted: its colors at the top and the bottom of the icon, and its outline's.
struct Layer {
    shape: Shape,
    top: Rgb,
    bottom: Rgb,
    outline: Rgb,
}

const SUN: (Rgb, Rgb, Rgb) = ([255, 238, 96], [255, 168, 24], [140, 72, 0]);
const MOON: (Rgb, Rgb, Rgb) = ([252, 248, 210], [214, 204, 140], [96, 88, 52]);
const CLOUD: (Rgb, Rgb, Rgb) = ([255, 255, 255], [196, 206, 224], [56, 66, 88]);
const GRAY_CLOUD: (Rgb, Rgb, Rgb) = ([206, 210, 222], [150, 156, 172], [52, 56, 70]);
const DARK_CLOUD: (Rgb, Rgb, Rgb) = ([150, 154, 170], [92, 96, 112], [30, 32, 44]);
const DROP: (Rgb, Rgb, Rgb) = ([110, 186, 255], [30, 96, 230], [8, 36, 120]);
const FLAKE: (Rgb, Rgb, Rgb) = ([255, 255, 255], [220, 236, 255], [70, 96, 150]);
const ICE: (Rgb, Rgb, Rgb) = ([210, 250, 255], [120, 210, 240], [20, 80, 120]);
const BOLT: (Rgb, Rgb, Rgb) = ([255, 246, 90], [255, 186, 0], [120, 70, 0]);
const FOG: (Rgb, Rgb, Rgb) = ([226, 230, 238], [176, 182, 196], [80, 86, 104]);

fn layer(shape: Shape, (top, bottom, outline): (Rgb, Rgb, Rgb)) -> Layer {
    Layer { shape, top, bottom, outline }
}

/// The sun, round (`c`, `r`), with its rays.
fn sun(c: V, r: f32) -> Vec<Layer> {
    let rays = (0..8)
        .map(|i| {
            let a = i as f32 * std::f32::consts::FRAC_PI_4 + 0.2;
            let (s, k) = a.sin_cos();
            Shape::Line((c.0 + k * r * 1.32, c.1 + s * r * 1.32), (c.0 + k * r * 1.82, c.1 + s * r * 1.82), r * 0.15)
        })
        .collect();
    vec![layer(Shape::Union(rays), SUN), layer(Shape::Circle(c, r), SUN)]
}

/// The moon, a crescent in a circle (`c`, `r`).
fn moon(c: V, r: f32) -> Vec<Layer> {
    let bite = Shape::Circle((c.0 + r * 0.48, c.1 - r * 0.32), r * 0.86);
    vec![layer(Shape::Minus(Box::new(Shape::Circle(c, r)), Box::new(bite)), MOON)]
}

/// A star of four points, small, beside the moon.
fn star(c: V, r: f32) -> Layer {
    let w = r * 0.3;
    layer(Shape::Polygon(vec![(c.0, c.1 - r), (c.0 + w, c.1 - w), (c.0 + r, c.1), (c.0 + w, c.1 + w), (c.0, c.1 + r), (c.0 - w, c.1 + w), (c.0 - r, c.1), (c.0 - w, c.1 - w)]), MOON)
}

/// A cloud: three puffs on a flat bottom, its middle at `c`, `k` as big as a whole one.
fn cloud(c: V, k: f32, colors: (Rgb, Rgb, Rgb)) -> Layer {
    let at = |x: f32, y: f32| (c.0 + x * k, c.1 + y * k);
    layer(
        Shape::Union(vec![
            Shape::Circle(at(-0.19, 0.04), 0.15 * k),
            Shape::Circle(at(0.0, -0.06), 0.20 * k),
            Shape::Circle(at(0.18, 0.05), 0.14 * k),
            Shape::Rounded(at(0.0, 0.10), (0.30 * k, 0.10 * k), 0.09 * k),
        ]),
        colors,
    )
}

fn drops(at: &[V], long: f32, r: f32) -> Layer {
    layer(Shape::Union(at.iter().map(|&(x, y)| Shape::Line((x, y), (x - long * 0.35, y + long), r)).collect()), DROP)
}

fn flakes(at: &[V], r: f32) -> Layer {
    let arms = at
        .iter()
        .flat_map(|&(x, y)| {
            (0..3).map(move |i| {
                let a = i as f32 * std::f32::consts::FRAC_PI_3 + std::f32::consts::FRAC_PI_2;
                let (s, k) = a.sin_cos();
                Shape::Line((x - k * r, y - s * r), (x + k * r, y + s * r), r * 0.22)
            })
        })
        .collect();
    layer(Shape::Union(arms), FLAKE)
}

fn ice(at: &[V], r: f32) -> Layer {
    layer(Shape::Union(at.iter().map(|&(x, y)| Shape::Polygon(vec![(x, y - r), (x + r * 0.7, y), (x, y + r), (x - r * 0.7, y)])).collect()), ICE)
}

fn hail(at: &[V], r: f32) -> Layer {
    layer(Shape::Union(at.iter().map(|&c| Shape::Circle(c, r)).collect()), FLAKE)
}

fn bolt() -> Layer {
    layer(Shape::Polygon(vec![(0.54, 0.56), (0.38, 0.77), (0.49, 0.77), (0.43, 0.93), (0.64, 0.70), (0.53, 0.70), (0.61, 0.56)]), BOLT)
}

/// The sun or the moon, peeking out from behind a cloud: smaller, up and to the left.
fn peeking(day: bool) -> Vec<Layer> {
    if day { sun((0.35, 0.36), 0.14) } else { moon((0.35, 0.35), 0.17) }
}

/// What an icon of `sky` is made of, by day or by night, back to front.
fn layers(sky: Sky, day: bool) -> Vec<Layer> {
    let mut l = Vec::new();
    match sky {
        Sky::Clear => {
            if day {
                l.extend(sun((0.5, 0.5), 0.22));
            } else {
                l.extend(moon((0.46, 0.52), 0.27));
                l.push(star((0.76, 0.26), 0.07));
                l.push(star((0.70, 0.66), 0.045));
            }
        }
        Sky::MostlyClear => {
            l.extend(if day { sun((0.44, 0.46), 0.19) } else { moon((0.44, 0.44), 0.25) });
            l.push(cloud((0.66, 0.72), 0.62, CLOUD));
        }
        Sky::PartlyCloudy => {
            l.extend(peeking(day));
            l.push(cloud((0.55, 0.58), 0.95, CLOUD));
        }
        Sky::Cloudy => {
            l.push(cloud((0.62, 0.40), 0.72, GRAY_CLOUD));
            l.push(cloud((0.46, 0.60), 0.95, CLOUD));
        }
        Sky::Fog => {
            l.extend(if day { sun((0.5, 0.37), 0.15) } else { moon((0.5, 0.36), 0.18) });
            l.push(layer(Shape::Union(vec![Shape::Line((0.20, 0.58), (0.80, 0.58), 0.04), Shape::Line((0.28, 0.71), (0.86, 0.71), 0.04), Shape::Line((0.14, 0.84), (0.72, 0.84), 0.04)]), FOG));
        }
        Sky::Drizzle => {
            l.push(cloud((0.5, 0.42), 0.95, GRAY_CLOUD));
            l.push(drops(&[(0.34, 0.70), (0.52, 0.76), (0.70, 0.70), (0.43, 0.84), (0.61, 0.86)], 0.04, 0.022));
        }
        Sky::Rain => {
            l.push(cloud((0.5, 0.40), 0.95, GRAY_CLOUD));
            l.push(drops(&[(0.36, 0.70), (0.54, 0.74), (0.72, 0.70)], 0.14, 0.03));
        }
        Sky::HeavyRain => {
            l.push(cloud((0.5, 0.38), 0.95, DARK_CLOUD));
            l.push(drops(&[(0.30, 0.64), (0.48, 0.66), (0.66, 0.64), (0.82, 0.66), (0.40, 0.79), (0.58, 0.81), (0.76, 0.79)], 0.10, 0.028));
        }
        Sky::FreezingRain => {
            l.push(cloud((0.5, 0.40), 0.95, GRAY_CLOUD));
            l.push(drops(&[(0.34, 0.70), (0.66, 0.70)], 0.13, 0.03));
            l.push(ice(&[(0.50, 0.80), (0.80, 0.86), (0.24, 0.88)], 0.06));
        }
        Sky::Showers => {
            l.extend(peeking(day));
            l.push(cloud((0.56, 0.50), 0.88, CLOUD));
            l.push(drops(&[(0.46, 0.74), (0.66, 0.76)], 0.12, 0.03));
        }
        Sky::Snow => {
            l.push(cloud((0.5, 0.40), 0.95, GRAY_CLOUD));
            l.push(flakes(&[(0.32, 0.78), (0.52, 0.86), (0.72, 0.78)], 0.075));
        }
        Sky::HeavySnow => {
            l.push(cloud((0.5, 0.36), 0.95, DARK_CLOUD));
            l.push(flakes(&[(0.26, 0.68), (0.50, 0.70), (0.74, 0.68), (0.38, 0.84), (0.62, 0.85), (0.84, 0.82)], 0.065));
        }
        Sky::SnowShowers => {
            l.extend(peeking(day));
            l.push(cloud((0.56, 0.50), 0.88, CLOUD));
            l.push(flakes(&[(0.46, 0.84), (0.70, 0.84)], 0.075));
        }
        Sky::Sleet => {
            l.push(cloud((0.5, 0.40), 0.95, GRAY_CLOUD));
            l.push(drops(&[(0.34, 0.70), (0.70, 0.70)], 0.13, 0.03));
            l.push(flakes(&[(0.52, 0.84)], 0.075));
        }
        Sky::Thunder => {
            l.push(cloud((0.5, 0.38), 0.95, DARK_CLOUD));
            l.push(drops(&[(0.28, 0.70), (0.80, 0.70)], 0.12, 0.028));
            l.push(bolt());
        }
        Sky::ThunderHail => {
            l.push(cloud((0.5, 0.38), 0.95, DARK_CLOUD));
            l.push(hail(&[(0.26, 0.72), (0.80, 0.70), (0.72, 0.86), (0.30, 0.88)], 0.04));
            l.push(bolt());
        }
    }
    l
}

/// The icon for `sky`, by day or by night, `size` pixels square.
pub(super) fn icon(sky: Sky, day: bool, size: usize) -> Icon {
    let layers = layers(sky, day);
    let looks = if size <= 48 { 3 } else { 2 };
    let unit = 1.0 / size as f32;
    // The outline: a pixel and a bit, whatever the size, and never less than a pixel's worth.
    let edge = (1.3 * unit).max(0.012);
    let mut px = vec![[0u8; 4]; size * size];
    for y in 0..size {
        for x in 0..size {
            let (mut sum, mut hits) = ([0f32; 3], 0u32);
            for sy in 0..looks {
                for sx in 0..looks {
                    let p = ((x as f32 + (sx as f32 + 0.5) / looks as f32) * unit, (y as f32 + (sy as f32 + 0.5) / looks as f32) * unit);
                    let mut color: Option<Rgb> = None;
                    for l in &layers {
                        let d = l.shape.d(p);
                        if d < 0.0 {
                            color = Some(mix(l.top, l.bottom, p.1));
                        } else if d < edge {
                            color = Some(l.outline);
                        }
                    }
                    if let Some(c) = color {
                        hits += 1;
                        for i in 0..3 {
                            sum[i] += f32::from(c[i]);
                        }
                    }
                }
            }
            if hits > 0 {
                let c = sum.map(|v| (v / hits as f32).round() as u8);
                px[y * size + x] = [c[0], c[1], c[2], (hits * 255 / (looks * looks) as u32) as u8];
            }
        }
    }
    Icon { size, px }
}

/// Every sky there is, for whatever goes through them all.
#[cfg(test)]
pub(super) const ALL: [Sky; 16] = [
    Sky::Clear,
    Sky::MostlyClear,
    Sky::PartlyCloudy,
    Sky::Cloudy,
    Sky::Fog,
    Sky::Drizzle,
    Sky::Rain,
    Sky::HeavyRain,
    Sky::FreezingRain,
    Sky::Showers,
    Sky::Snow,
    Sky::HeavySnow,
    Sky::SnowShowers,
    Sky::Sleet,
    Sky::Thunder,
    Sky::ThunderHail,
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sky_has_an_icon_by_day_and_by_night_and_they_differ() {
        let (mut seen, mut wrong): (Vec<Vec<[u8; 4]>>, Vec<String>) = (Vec::new(), Vec::new());
        for sky in ALL {
            for day in [true, false] {
                let i = icon(sky, day, 32);
                let covered = i.px.iter().filter(|p| p[3] > 0).count();
                if covered <= 32 * 32 / 8 || covered >= 32 * 32 * 7 / 8 {
                    wrong.push(format!("{sky:?} {day}: {covered} pixels"));
                }
                // Nothing touches the very edge: it has room round it.
                if !(0..32).all(|k| i.px[k][3] == 0 && i.px[31 * 32 + k][3] < 255 && i.px[k * 32][3] == 0 && i.px[k * 32 + 31][3] == 0) {
                    wrong.push(format!("{sky:?} {day}: at the edge"));
                }
                seen.push(i.px);
            }
        }
        assert!(wrong.is_empty(), "{wrong:?}");
        // Every sky looks unlike every other by day, and by night too where the sun or the moon is in it.
        let by_day: Vec<&Vec<[u8; 4]>> = seen.iter().step_by(2).collect();
        for (a, first) in by_day.iter().enumerate() {
            assert!(by_day[a + 1..].iter().all(|second| second != first), "{:?} looks like another", ALL[a]);
        }
        for (k, sky) in ALL.iter().enumerate() {
            let sun = matches!(sky, Sky::Clear | Sky::MostlyClear | Sky::PartlyCloudy | Sky::Fog | Sky::Showers | Sky::SnowShowers);
            assert_eq!(seen[2 * k] != seen[2 * k + 1], sun, "{sky:?} by day and by night");
        }
    }

    #[test]
    fn shapes_know_their_insides() {
        assert!(Shape::Circle((0.5, 0.5), 0.2).d((0.5, 0.5)) < 0.0);
        assert!(Shape::Circle((0.5, 0.5), 0.2).d((0.9, 0.5)) > 0.0);
        let tri = Shape::Polygon(vec![(0.0, 0.0), (1.0, 0.0), (0.0, 1.0)]);
        assert!(tri.d((0.2, 0.2)) < 0.0 && tri.d((0.8, 0.8)) > 0.0);
        assert!(Shape::Rounded((0.5, 0.5), (0.3, 0.1), 0.05).d((0.75, 0.5)) < 0.0);
    }
}
