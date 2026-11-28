//! The stars over the station, for PTV's cards (pms-tap's scene.rs), which are a window on the sky of somebody standing under it:
//! the real ones, where they are, as bright as they are and of their own colors, in place of stars put anywhere. The planets
//! are placed the same way (planets.rs), and by the same working, so a planet's among the stars it's really among.
//!
//! The stars don't move (not so that a card this size would show in a lifetime), so there's no working out where one is: only
//! a list of them, `STARS`, and which way up the sky is, which is the station's doing. The list is the Yale Bright Star
//! Catalogue's (5th edition, Hoffleit and Warren, 1991; bsc5.dat as the Harvard-Smithsonian Center for Astrophysics has it at
//! tdc-www.harvard.edu/catalogs), every star of it no fainter than magnitude 3.0: where it was at the start of 2000 (right
//! ascension and declination, to a hundredth of a degree, which is a fortieth of a pixel on a card), how bright (V), and what
//! color (B-V). Two of its stars closer than a tenth of a degree are one here, as bright as the two together, as that's what
//! anybody without a telescope sees of Alpha Centauri, of Castor and of Acrux.

use super::planets;

/// How many stars a card has at the most: the brightest of those that are up. Half the list is up at a time, more or less.
pub const MOST: usize = 60;

/// A star in the sky of a card: where it is across it and down it (0 to 1, as `planets::sky` has a planet), how bright it is
/// (its magnitude: the less, the brighter; Sirius is -1.46), and what color (`color`).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Star {
    pub across: f32,
    pub down: f32,
    pub magnitude: f32,
    pub color: u8,
}

/// A star's color from its B-V, as one of five: 0 blue-white (Rigel, Spica), 1 white (Sirius, Vega), 2 yellow-white (Capella,
/// the Sun if it were there), 3 orange (Arcturus, Aldebaran), 4 red (Betelgeuse, Antares).
pub fn color(b_v: f32) -> u8 {
    [0.0, 0.30, 0.90, 1.60].iter().filter(|above| b_v >= **above).count() as u8
}

/// The stars that are up for somebody standing under the station, which is at `r` (km) moving at `v` (km/s), in the frame the
/// station's own numbers are in: the brightest `MOST` of them, brightest first. None, for a reading `planets::sky` would make
/// nothing of.
pub fn sky(r: [f64; 3], v: [f64; 3]) -> Vec<Star> {
    let ways: Vec<((f32, u8), [f64; 3])> = STARS
        .iter()
        .map(|(ra, dec, magnitude, b_v)| {
            let (ra, dec) = ((*ra as f64).to_radians(), (*dec as f64).to_radians());
            ((*magnitude, color(*b_v)), [dec.cos() * ra.cos(), dec.cos() * ra.sin(), dec.sin()])
        })
        .collect();
    // The list's brightest first, and what's placed comes in the list's order.
    planets::placed(r, v, &ways).into_iter().take(MOST).map(|((magnitude, color), across, down)| Star { across, down, magnitude, color }).collect()
}

/// The stars as the TAP's told them, in a card's `sky=` among the planets: each `*` and its color and its magnitude for a name
/// (`*1-1.5`, which pms-tap's `scene_star` reads back), and where it is as a planet's said.
pub fn said(stars: &[Star]) -> String {
    stars.iter().map(|s| format!("*{}{:+.1}:{:.3}:{:.3}", s.color, s.magnitude, s.across, s.down)).collect::<Vec<_>>().join(",")
}

/// Right ascension and declination at the start of 2000, in degrees; magnitude; and B-V. Brightest first.
const STARS: [(f32, f32, f32, f32); 176] = [
    (101.29, -16.72, -1.46, 0.00),
    (95.99, -52.70, -0.72, 0.15),
    (219.90, -60.84, -0.29, 0.71),
    (213.92, 19.18, -0.04, 1.23),
    (279.23, 38.78, 0.03, 0.00),
    (79.17, 46.00, 0.08, 0.80),
    (78.63, -8.20, 0.12, -0.03),
    (114.83, 5.23, 0.38, 0.42),
    (24.43, -57.24, 0.46, -0.16),
    (88.79, 7.41, 0.50, 1.85),
    (210.96, -60.37, 0.61, -0.23),
    (186.65, -63.10, 0.73, -0.24),
    (297.70, 8.87, 0.77, 0.22),
    (68.98, 16.51, 0.85, 1.54),
    (247.35, -26.43, 0.96, 1.83),
    (201.30, -11.16, 0.98, -0.23),
    (116.33, 28.03, 1.14, 1.00),
    (344.41, -29.62, 1.16, 0.09),
    (191.93, -59.69, 1.25, -0.23),
    (310.36, 45.28, 1.25, 0.09),
    (152.09, 11.97, 1.35, -0.11),
    (104.66, -28.97, 1.50, -0.21),
    (113.65, 31.89, 1.59, 0.03),
    (187.79, -57.11, 1.63, 1.59),
    (263.40, -37.10, 1.63, -0.22),
    (81.28, 6.35, 1.64, -0.22),
    (81.57, 28.61, 1.65, -0.13),
    (122.38, -47.34, 1.68, -0.22),
    (138.30, -69.72, 1.68, 0.00),
    (84.05, -1.20, 1.70, -0.19),
    (332.06, -46.96, 1.74, -0.13),
    (193.51, 55.96, 1.77, -0.02),
    (51.08, 49.86, 1.79, 0.48),
    (165.93, 61.75, 1.79, 1.07),
    (107.10, -26.39, 1.84, 0.68),
    (276.04, -34.38, 1.85, -0.03),
    (125.63, -59.51, 1.86, 1.28),
    (206.88, 49.31, 1.86, -0.19),
    (264.33, -43.00, 1.87, 0.40),
    (89.88, 44.95, 1.90, 0.03),
    (85.19, -1.94, 1.91, -0.21),
    (252.17, -69.03, 1.92, 1.44),
    (99.43, 16.40, 1.93, 0.00),
    (306.41, -56.73, 1.94, -0.20),
    (131.18, -54.71, 1.96, 0.04),
    (95.67, -17.96, 1.98, -0.23),
    (141.90, -8.66, 1.98, 1.44),
    (31.79, 23.46, 2.00, 1.15),
    (239.88, 25.92, 2.00, 0.10),
    (37.95, 89.26, 2.02, 0.60),
    (283.82, -26.30, 2.02, -0.22),
    (10.90, -17.99, 2.04, 1.02),
    (2.10, 29.09, 2.06, -0.11),
    (17.43, 35.62, 2.06, 1.58),
    (86.94, -9.67, 2.06, -0.17),
    (211.67, -36.37, 2.06, 1.01),
    (200.98, 54.93, 2.06, 0.02),
    (222.68, 74.16, 2.08, 1.47),
    (263.73, 12.56, 2.08, 0.15),
    (340.67, -46.88, 2.10, 1.60),
    (47.04, 40.96, 2.12, -0.05),
    (177.26, 14.57, 2.14, 0.09),
    (30.97, 42.33, 2.16, 1.37),
    (190.38, -48.96, 2.17, -0.01),
    (305.56, 40.26, 2.20, 0.68),
    (137.00, -43.43, 2.21, 1.66),
    (10.13, 56.54, 2.23, 1.17),
    (83.00, -0.30, 2.23, -0.22),
    (233.67, 26.71, 2.23, -0.02),
    (269.15, 51.49, 2.23, 1.52),
    (120.90, -40.00, 2.25, -0.26),
    (139.27, -59.28, 2.25, 0.18),
    (2.29, 59.15, 2.27, 0.34),
    (252.54, -34.29, 2.29, 1.15),
    (154.99, 19.84, 2.30, 1.15),
    (204.97, -53.47, 2.30, -0.22),
    (220.48, -47.39, 2.30, -0.20),
    (218.88, -42.16, 2.31, -0.19),
    (240.08, -22.62, 2.32, -0.12),
    (165.46, 56.38, 2.37, -0.02),
    (6.57, -42.31, 2.39, 1.09),
    (326.05, 9.88, 2.39, 1.53),
    (265.62, -39.03, 2.41, -0.22),
    (345.94, 28.08, 2.42, 1.67),
    (182.09, -50.72, 2.42, -0.12),
    (257.59, -15.72, 2.43, 0.06),
    (178.46, 53.69, 2.44, 0.00),
    (319.65, 62.59, 2.44, 0.22),
    (111.02, -29.30, 2.45, -0.08),
    (311.55, 33.97, 2.46, 1.03),
    (14.18, 60.72, 2.47, -0.15),
    (346.19, 15.21, 2.49, -0.04),
    (241.36, -19.81, 2.50, -0.07),
    (140.53, -55.01, 2.50, -0.18),
    (45.57, 4.09, 2.53, 1.64),
    (252.97, -38.05, 2.55, -0.20),
    (208.88, -47.29, 2.55, -0.22),
    (168.53, 20.52, 2.56, 0.12),
    (249.29, -10.57, 2.56, 0.02),
    (83.18, -17.82, 2.58, 0.21),
    (221.25, 27.07, 2.59, 0.97),
    (183.95, -17.54, 2.59, -0.11),
    (285.65, -29.88, 2.60, 0.08),
    (229.25, -9.38, 2.61, -0.11),
    (89.93, 37.21, 2.62, -0.08),
    (222.72, -16.04, 2.64, 0.15),
    (28.66, 20.81, 2.64, 0.13),
    (84.91, -34.07, 2.64, -0.12),
    (188.60, -23.40, 2.65, 0.89),
    (236.07, 6.43, 2.65, 1.17),
    (21.45, 60.24, 2.68, 0.13),
    (208.67, 18.40, 2.68, 0.58),
    (224.63, -43.13, 2.68, -0.22),
    (74.25, 33.17, 2.69, 1.53),
    (161.69, -49.42, 2.69, 0.90),
    (189.30, -69.14, 2.69, -0.20),
    (262.69, -37.30, 2.69, -0.22),
    (109.29, -37.10, 2.70, 1.62),
    (275.25, -29.83, 2.70, 1.38),
    (296.56, 10.61, 2.72, 1.52),
    (243.59, -3.69, 2.74, 1.58),
    (246.00, 61.51, 2.74, 0.91),
    (200.15, -36.71, 2.75, 0.04),
    (160.74, -64.39, 2.76, -0.22),
    (83.86, -5.91, 2.77, -0.24),
    (247.56, 21.49, 2.77, 0.94),
    (265.87, 4.57, 2.77, 1.16),
    (233.79, -41.17, 2.78, -0.20),
    (76.96, -5.09, 2.79, 0.13),
    (262.61, 52.30, 2.79, 0.98),
    (6.44, -77.25, 2.80, 0.62),
    (183.79, -58.75, 2.80, -0.23),
    (121.89, -24.30, 2.81, 0.43),
    (250.32, 31.60, 2.81, 0.65),
    (276.99, -25.42, 2.81, 1.04),
    (248.97, -28.22, 2.82, -0.25),
    (3.31, 15.18, 2.83, -0.23),
    (195.54, 10.96, 2.83, 0.94),
    (82.06, -20.76, 2.84, 0.82),
    (67.17, 15.87, 2.85, 0.18),
    (58.53, 31.88, 2.85, 0.12),
    (238.79, -63.43, 2.85, 0.29),
    (261.32, -55.53, 2.85, 1.46),
    (29.69, -61.57, 2.86, 0.28),
    (334.63, -60.26, 2.86, 1.39),
    (56.87, 24.11, 2.87, -0.09),
    (296.24, 45.13, 2.87, -0.03),
    (326.76, -16.13, 2.87, 0.29),
    (95.74, 22.51, 2.88, 1.64),
    (59.46, 40.01, 2.89, -0.18),
    (229.73, -68.68, 2.89, 0.00),
    (239.71, -26.11, 2.89, -0.19),
    (245.30, -25.59, 2.89, 0.13),
    (287.44, -21.02, 2.89, 0.35),
    (111.79, 8.29, 2.90, -0.09),
    (194.01, 38.32, 2.90, -0.12),
    (44.57, -40.30, 2.91, 0.14),
    (322.89, -5.57, 2.91, 0.83),
    (190.41, -1.45, 2.91, 0.36),
    (292.68, 27.96, 2.92, 1.13),
    (46.20, 53.51, 2.93, 0.70),
    (102.48, -50.61, 2.93, 1.20),
    (340.75, 30.22, 2.94, 0.86),
    (59.51, -13.51, 2.95, 1.59),
    (187.47, -16.52, 2.95, -0.05),
    (262.96, -49.88, 2.95, -0.17),
    (331.45, -0.32, 2.96, 0.98),
    (100.98, 25.13, 2.98, 1.40),
    (146.46, 23.77, 2.98, 0.80),
    (75.49, 43.82, 2.99, 0.54),
    (271.45, -30.42, 2.99, 1.00),
    (286.35, 13.86, 2.99, 0.01),
    (32.39, 34.99, 3.00, 0.14),
    (84.41, 21.14, 3.00, -0.19),
    (182.53, -22.62, 3.00, 1.33),
    (199.73, -23.17, 3.00, 0.92),
];

#[cfg(test)]
mod tests {
    use super::*;

    /// The direction of a place in the sky given the astronomers' way, a long way off, and a station over it going east or so.
    fn under(ra: f64, dec: f64) -> ([f64; 3], [f64; 3]) {
        let (ra, dec) = (ra.to_radians(), dec.to_radians());
        ([6800.0 * dec.cos() * ra.cos(), 6800.0 * dec.cos() * ra.sin(), 6800.0 * dec.sin()], [-7.66 * ra.sin(), 7.66 * ra.cos(), 0.0])
    }

    #[test]
    fn the_list_is_the_sky_as_it_is() {
        // Brightest first, all of them where a star can be, and none twice.
        assert!(STARS.windows(2).all(|two| two[0].2 <= two[1].2));
        assert!(STARS.iter().all(|(ra, dec, magnitude, b_v)| (0.0..360.0).contains(ra) && (-90.0..=90.0).contains(dec) && (-1.5..=3.0).contains(magnitude) && (-0.4..=2.0).contains(b_v)));
        for (i, a) in STARS.iter().enumerate() {
            assert!(STARS[..i].iter().all(|b| (a.0 - b.0).abs() > 0.1 || (a.1 - b.1).abs() > 0.1), "{a:?}");
        }
        // The ones anybody knows: Sirius, Canopus, Alpha Centauri (both of it), Arcturus, Vega.
        let known = [(101.29, -16.72, -1.46), (95.99, -52.70, -0.72), (219.90, -60.84, -0.29), (213.92, 19.18, -0.04), (279.23, 38.78, 0.03)];
        for (star, (ra, dec, magnitude)) in STARS.iter().zip(known) {
            assert!((star.0 - ra).abs() < 0.02 && (star.1 - dec).abs() < 0.02 && (star.2 - magnitude).abs() < 0.02, "{star:?}");
        }
        // Polaris is there, by the pole; and there are about as many stars north as south, and in each quarter of the round.
        assert!(STARS.iter().any(|s| s.1 > 89.0 && (s.2 - 2.02).abs() < 0.05));
        let north = STARS.iter().filter(|s| s.1 > 0.0).count();
        assert!((60..=116).contains(&north), "{north} north");
        for quarter in 0..4 {
            let there = STARS.iter().filter(|s| (s.0 / 90.0) as usize == quarter).count();
            assert!((20..=75).contains(&there), "{there} in quarter {quarter}");
        }
    }

    #[test]
    fn a_star_has_its_color() {
        // Spica, Sirius, Capella, Arcturus, Betelgeuse.
        assert_eq!([-0.23, 0.0, 0.80, 1.23, 1.85].map(color), [0, 1, 2, 3, 4]);
        let find = |ra: f32, dec: f32| STARS.iter().find(|s| (s.0 - ra).abs() < 0.1 && (s.1 - dec).abs() < 0.1).map(|s| color(s.3));
        // Rigel's blue-white, Vega's white, and Betelgeuse and Antares are red.
        assert_eq!((find(78.63, -8.20), find(279.23, 38.78), find(88.79, 7.41), find(247.35, -26.43)), (Some(0), Some(1), Some(4), Some(4)));
    }

    #[test]
    fn the_stars_that_are_up_are_where_they_are() {
        // Under Orion's belt, going east: Betelgeuse and Rigel are either side of the track, a little way from straight up, with
        // Sirius behind... and none of the far side of the sky: not Vega, not Antares, not Arcturus.
        let (r, v) = under(84.05, -1.20);
        let sky = sky(r, v);
        assert_eq!(sky.len(), MOST);
        assert!(sky.windows(2).all(|two| two[0].magnitude <= two[1].magnitude), "brightest first");
        let star = |magnitude: f32| sky.iter().find(|s| (s.magnitude - magnitude).abs() < 0.006);
        let (sirius, betelgeuse, rigel, alnilam) = (star(-1.46).unwrap(), star(0.50).unwrap(), star(0.12).unwrap(), star(1.70).unwrap());
        // The middle of the belt's the middle of the card.
        assert!((alnilam.across - 0.5).abs() < 0.01 && (alnilam.down - 0.5).abs() < 0.01, "{alnilam:?}");
        // North's to the left of somebody going east, which is the top of the card: Betelgeuse above, Rigel below.
        assert!(betelgeuse.down < 0.47 && rigel.down > 0.53, "{betelgeuse:?} {rigel:?}");
        // What's east is ahead, at the right: Sirius, and Betelgeuse a little.
        assert!(sirius.across > 0.6 && betelgeuse.across > 0.5 && rigel.across < 0.5, "{sirius:?}");
        assert!(star(0.03).is_none() && star(0.96).is_none() && star(-0.04).is_none(), "Vega, Antares and Arcturus are under the horizon");
        // All of them on the card, inside the horizon's ellipse.
        assert!(sky.iter().all(|s| ((s.across - 0.5) / 0.4601).powi(2) + ((s.down - 0.5) / 0.3801).powi(2) <= 1.0));

        // Over the north pole: Polaris in the middle, and no star of the south.
        let sky = super::sky([0.0, 0.0, 6800.0], [7.66, 0.0, 0.0]);
        let polaris = sky.iter().find(|s| (s.magnitude - 2.02).abs() < 0.006 && (s.across - 0.5).abs() < 0.01).expect("Polaris");
        assert!((polaris.down - 0.5).abs() < 0.01);
        assert!(sky.iter().all(|s| s.magnitude > -0.1), "Sirius, Canopus and Alpha Centauri are south");

        // A reading that says nothing has no sky.
        assert!(super::sky([0.0; 3], [7.66, 0.0, 0.0]).is_empty() && super::sky([f64::NAN, 0.0, 0.0], [0.0, 7.66, 0.0]).is_empty());
    }

    #[test]
    fn the_tap_reads_back_what_its_told() {
        let (r, v) = under(84.05, -1.20);
        let sky = sky(r, v);
        let said = said(&sky);
        let names: Vec<&str> = said.split(',').map(|one| one.split(':').next().unwrap()).collect();
        assert_eq!(names.len(), sky.len());
        for (name, star) in names.iter().zip(&sky) {
            let (color, magnitude) = pms_tap::scene_star(name).unwrap_or_else(|| panic!("{name}"));
            assert!(color == star.color && (magnitude - star.magnitude).abs() <= 0.051, "{name} for {star:?}");
        }
        assert!(said.starts_with("*1-1.5:"), "Sirius first: {}", &said[..24]);
        assert!(said.len() < 1400, "{} letters", said.len());
        assert_eq!(super::said(&[]), "");
    }
}
