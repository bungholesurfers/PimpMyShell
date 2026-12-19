//! His helmet's lamps: two small ones, one each side of his helmet near its front, in their housings. In the park's darkest places
//! at night (global illumination's probe at his helmet under `DARK`, all of it on by `NIGHT`) they come on, a warm white, and light
//! what's in front of him: real spotlights (solid.rs's `Lamps`, on the processor and the graphics card the same), each a cone from
//! the helmet the way it faces, not following anything he looks at. And their beams are seen in the dust they shine through, a
//! soft glow (`haze`: solid's `Effect::Haze`, worked out for each pixel as a game's volumetric light is), brightest near the lamps.
//!
//! They come of global illumination: without it, there's nothing to say where it's dark, and they stay off.

use pms_draw::light::{Light, straight};
use pms_draw::solid::{Cam, Effect, Haze, LAMP_BRIGHT, LAMP_EDGE, LAMP_FALL, LAMP_FULL, LAMP_REACH, LAMP_WARM, Lamps, Mesh, Rgb, Side, Spot, V3, color, cube, norm, one};

use super::gi::Lightmaps;
use super::rig::{Rig, put};

/// How dark it is where they come on (the light round his helmet, as a face is lit by day, on average from each way): starting at
/// `DARK`, and all the way on by `NIGHT`.
const DARK: f32 = 0.32;
const NIGHT: f32 = 0.22;
/// Where each lamp is on his helmet (its own space: its foot's middle at the origin, its front -z), and which way it points: ahead,
/// down enough that each beam's middle meets the ground some four metres ahead of him, and a little out.
const AT: [V3; 2] = [[-0.25, 0.29, -0.12], [0.25, 0.29, -0.12]];
const WAY: [V3; 2] = [[-0.08, -0.45, -1.0], [0.08, -0.45, -1.0]];
const HOUSING: Rgb = [132, 134, 148];
const LENS_OFF: Rgb = [70, 72, 86];
const LENS_ON: Rgb = [255, 238, 196];
/// How thick the dust their beams are seen in is: how much of a beam's light a metre of it gives back toward the eye.
const HAZE: f32 = 0.05;

/// How dark it is round `at`, by `baked`'s probe there and the Sun's and Earth's own light from above: as a face is lit by day.
pub(super) fn darkness(baked: &Lightmaps, light: &Light, at: V3) -> f32 {
    let cube = baked.probe_at(at);
    let round: f32 = cube.iter().map(|c| 0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2]).sum::<f32>() / 6.0;
    round + straight(light, [0.0, 1.0, 0.0])
}

/// How far they're on for light `k` round his helmet.
fn on_for(k: f32) -> f32 {
    let t = ((DARK - k) / (DARK - NIGHT)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
thread_local! {
    /// A test has them off, to see what they light.
    pub(super) static OFF: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// His helmet's lamps, lit: where each is and which way it points, and how far they're on (0 to 1).
#[derive(Clone, Copy, Debug)]
pub(super) struct Helmet {
    pub at: [V3; 2],
    pub way: [V3; 2],
    pub on: f32,
}

impl Helmet {
    /// Lamp `i` as a spot: warm, `LAMP_REACH` long, as bright as they're on.
    fn spot(&self, i: usize) -> Spot {
        Spot { at: self.at[i], way: self.way[i], rgb: LAMP_WARM.map(|w| w * LAMP_BRIGHT * self.on), reach: LAMP_REACH, edge: LAMP_EDGE, full: LAMP_FULL, fall: LAMP_FALL }
    }

    /// As spots, onto `lamps`.
    pub(super) fn spots(&self, lamps: &mut Lamps) {
        for i in 0..2 {
            lamps.add(self.spot(i));
        }
    }

    /// Their beams seen in the dust, through `cam`: a pass over the picture, after everything they shine past's drawn.
    pub(super) fn haze(&self, cam: &Cam) -> Effect {
        let (eye, r, u, f, big_f) = cam.basis();
        Effect::Haze(Haze { eye, r, u, f, big_f, beams: [self.spot(0), self.spot(1)], thick: HAZE })
    }
}

/// His lamps as `rig` has him, in the park's light: where they are and which way they point, and how far they're on; None while
/// they're off, or there's no global illumination.
pub(super) fn lamps(rig: &Rig, baked: Option<&Lightmaps>, light: &Light) -> Option<Helmet> {
    #[cfg(test)]
    if OFF.get() {
        return None;
    }
    let baked = baked?;
    let head = &rig.head;
    let on = on_for(darkness(baked, light, head.pt([0.0, 0.2, 0.0])));
    (on > 0.0).then(|| Helmet { at: AT.map(|p| head.pt(p)), way: WAY.map(|w| norm(head.dir(w))), on })
}

/// The lamps' housings on his helmet, their lenses lit as far as they're `on`.
pub(super) fn housings(rig: &Rig, on: f32, out: &mut Mesh) {
    let lens: Rgb = std::array::from_fn(|k| (f32::from(LENS_OFF[k]) + (f32::from(LENS_ON[k]) - f32::from(LENS_OFF[k])) * on) as u8);
    let mut m = Vec::new();
    for [x, y, z] in AT {
        m.extend(cube([x - 0.04, y - 0.05, z - 0.06], [x + 0.04, y + 0.05, z + 0.08], one(Side::Front, color(lens).unlit(), color(HOUSING)), false));
    }
    put(&m, &rig.head, out);
}

#[cfg(test)]
mod tests {
    use super::super::super::moon::{Sky, light_at};
    use super::super::{EARTH, gi};
    use super::*;

    /// A night, as the tests have one.
    fn night() -> i64 {
        let sun = |t: i64| Sky::at(t as f64 / 1000.0, EARTH).sun[1];
        let from = 1_797_431_290_000i64;
        (0..2000).map(|h| from + h * 3_600_000).find(|t| sun(*t) < -0.3).expect("a night")
    }

    /// Where his helmet is, as the tests have him in the dark (skate/'s `in_the_dark`), and how far the lamps are on there.
    #[test]
    #[ignore = "measures"]
    fn where_the_tests_have_him() {
        let light = light_at(night(), EARTH);
        let (_, baked) = gi::tests::baked(&light);
        for (name, shot) in super::super::tests::in_the_dark(0.0) {
            let rig = shot.him();
            let at = rig.head.pt([0.0, 0.2, 0.0]);
            let k = darkness(&baked, &light, at);
            println!("{name}: at {at:?}, {k:.3}, on {:.2}", on_for(k));
        }
    }

    /// How dark it is round the park at night, at helmet height, for choosing `DARK` and `NIGHT`: printed.
    #[test]
    #[ignore = "measures"]
    fn how_dark_the_park_is() {
        let light = light_at(night(), EARTH);
        let (_, baked) = gi::tests::baked(&light);
        let places: [(&str, V3); 13] = [
            ("his spot", [0.0, 1.6, 0.0]),
            ("the vert", [-21.0, 1.6, 31.0]),
            ("between the spines", [7.0, 1.6, 30.0]),
            ("the plaza", [18.0, 2.8, 13.0]),
            ("the south-west bowl", [-43.0, 1.6, -34.0]),
            ("the pyramid", [-4.0, 2.7, 15.0]),
            ("the street", [-14.0, 1.7, 55.0]),
            ("past the east fence", [64.5, 1.6, 33.5]),
            ("the kiosk", [-4.6, 1.6, 44.0]),
            ("the far corner", [64.0, 1.6, 55.0]),
            ("past the south fence", [0.0, 1.6, -51.0]),
            // Where his helmet lamps' test has him (skate's `in_the_dark`).
            ("past the south-east corner", [62.0, 1.6, -47.0]),
            ("past the south-west corner", [-62.0, 1.6, -46.0]),
        ];
        for (name, at) in places {
            let k = darkness(&baked, &light, at);
            println!("{name}: {k:.3}, on {:.2}", on_for(k));
        }
        let mut grid = String::new();
        for z in (-52..=56).rev().step_by(4) {
            for x in (-64..=64).step_by(4) {
                let k = darkness(&baked, &light, [x as f32, 1.6, z as f32]);
                grid.push(match on_for(k) { v if v >= 0.99 => '#', v if v > 0.0 => '+', _ => '.' });
            }
            grid.push('\n');
        }
        println!("where they're on (# all the way, + some), x -64 to 64 across, z 56 down to -52:\n{grid}");
    }

    /// Off by day; on in the dark.
    #[test]
    fn off_by_day_on_in_the_dark() {
        assert_eq!(on_for(0.5), 0.0);
        assert_eq!(on_for(DARK), 0.0);
        assert!((on_for(NIGHT) - 1.0).abs() < 1e-6);
        assert!(on_for((DARK + NIGHT) / 2.0) > 0.3);
    }
}
