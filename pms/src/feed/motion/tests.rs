use super::ease::*;
use super::ink::{Eye, Path, put};
use super::letters::{Set, word};
use super::relief::{Finish, Relief};
use super::*;
use crate::feed::fonts::{Cast, Cut, NORMAL};
use crate::feed::shape::Map;

static HEAVY: Cast = Cast { role: "a test's heavy words", cuts: &[Cut::new("Arial", 900, NORMAL), Cut::new("Arial", 700, NORMAL)], track: 0.0 };

#[test]
fn a_flat_fill_is_its_color_and_light_only_brightens() {
    let mut s = Stage::new(64, 48);
    s.ground([20, 40, 60]);
    s.fill(&Path::rect(100.0, 100.0, 200.0, 200.0), &Map::ID, [200, 100, 50]);
    let at = |s: &Stage, x: usize, y: usize| s.pixels()[(y * 64 + x) * 4..][..3].to_vec();
    assert_eq!(at(&s, 20, 20), [50, 100, 200]);
    assert_eq!(at(&s, 50, 40), [60, 40, 20]);
    let was = s.pixels().to_vec();
    s.glow.spot((320.0, 240.0), 200.0, [1.0, 1.0, 1.0]);
    s.develop();
    assert!(s.pixels().iter().zip(&was).all(|(a, b)| a >= b), "light took some away");
    assert_ne!(s.pixels(), was);
}

#[test]
fn a_moving_shape_is_as_much_ink_as_a_still_one() {
    let much = |s: &Stage| s.pixels().as_chunks::<4>().0.iter().map(|p| u32::from(p[0])).sum::<u32>() as f32;
    let (mut still, mut moving) = (Stage::new(640, 480), Stage::new(640, 480));
    still.ground([0; 3]);
    moving.ground([0; 3]);
    let dot = Path::circle((0.0, 0.0), 30.0);
    still.fill(&dot, &Map::shift(300.0, 200.0), [255; 3]);
    moving.moving(&dot, 1.0, |t| Map::shift(300.0 + (t - 1.0) * 2400.0, 200.0), [255; 3]);
    assert!((much(&still) - much(&moving)).abs() < much(&still) * 0.02, "{} and {}", much(&still), much(&moving));
}

#[test]
fn words_are_shapes_whatever_letters_there_are() {
    let w = word(&HEAVY, "pH1", 0.0);
    assert_eq!(w.letters.len(), 3);
    let b = w.path().bounds();
    assert!(b[1] > -0.2 && b[3] > 1.0 && b[3] < 1.5, "a p hangs under its line: {b:?}");
    static LOST: Cast = Cast { role: "a test's words in no face", cuts: &[Cut::new("No Such Face At All", 700, NORMAL)], track: 0.0 };
    let w = word(&LOST, "A B", 0.0);
    assert_eq!(w.letters.len(), 2);
    assert!(w.letters[1].x > w.letters[0].wide);
}

/// Everything there is to draw with, on a page, onto `PMS_MOTION_OUT`; and what each costs.
#[test]
#[ignore = "writes a picture to PMS_MOTION_OUT, and times it"]
fn specimen() {
    let Some(out) = std::env::var_os("PMS_MOTION_OUT").map(std::path::PathBuf::from) else { return };
    // Timed on one page, over and over; and drawn once on another.
    let (mut s, page) = (Stage::new(640, 480), std::cell::RefCell::new(Stage::new(640, 480)));
    let time = |what: &str, s: &mut Stage, f: &mut dyn FnMut(&mut Stage)| {
        f(&mut page.borrow_mut());
        let mut best = f64::MAX;
        for _ in 0..12 {
            let from = std::time::Instant::now();
            for _ in 0..8 {
                f(s);
            }
            best = best.min(from.elapsed().as_secs_f64() * 1000.0 / 8.0);
        }
        println!("{what:28} {best:.3} ms");
    };
    time("ground, along", &mut s, &mut |s| s.ground(Paint::Along((0.0, 0.0), (0.0, 480.0), &[(0.0, [20, 30, 70]), (1.0, [90, 40, 120])])));
    time("ground, round", &mut s, &mut |s| s.ground(Paint::Round((320.0, 200.0), 460.0, &[(0.0, [60, 90, 170]), (1.0, [10, 12, 40])])));
    time("a fill of all of it", &mut s, &mut |s| s.fill(&Path::rect(-10.0, -10.0, 700.0, 500.0), &Map::ID, faint([60, 90, 170], 0.1)));
    time("seven stripes", &mut s, &mut |s| {
        for i in 0..7 {
            let y = i as f32 * 15.0;
            let line: Vec<P> = (0..=56).map(|k| k as f32 * 12.2 - 20.0).map(|x| (x, 90.0 + y + 40.0 * (x * 0.012).sin())).collect();
            s.fill(&Path::ribbon(&line, |_| 13.0), &Map::ID, pms_draw::solid::hue(i as f32 / 7.0));
        }
    });
    let w = word(&HEAVY, "TITRATE", 0.0);
    time("a word, moving", &mut s, &mut |s| {
        for (i, l) in w.letters.iter().enumerate() {
            s.moving(&l.path, 1.0, |t| put(60.0 + l.x * 40.0 + (t - 1.0) * 900.0, 420.0 + rung(t - 1.0 + i as f32 * 0.05, 2.0, 6.0) * 10.0, 40.0, 0.0), [255, 240, 90]);
        }
    });
    let small = word(&HEAVY, "THE QUICK BROWN CRAB", 0.02);
    time("a line of words", &mut s, &mut |s| s.say(&small, (320.0, 395.0), 12.0, Set::Middle, [255, 255, 255]));
    let chrome = Finish::chrome();
    let relief = Relief::new(word(&HEAVY, "H1", 0.0).path(), 0.11, 180.0);
    let eye = Eye::new([0.0, -40.0, -700.0], [0.0, 0.0, 0.0], 0.0, 700.0, (320.0, 240.0));
    time("letters stood up", &mut s, &mut |s| s.stand(&relief, &eye, ([-70.0, -70.0, 0.0], [0.1, -0.5, 0.0], 110.0), 0.45, &chrome, |p| chrome.at(p)));
    let sheet = sheet::Sheet::new(256, 192, |x, y| (if (x / 16 + y / 16) % 2 == 0 { [250, 240, 200] } else { [220, 60, 60] }, 1.0));
    time("a sheet, turned", &mut s, &mut |s| s.sheet(&sheet, [-80.0, -60.0, 160.0, 120.0], &eye.card([210.0, 60.0, 0.0], [0.2, 0.7, 0.1], 1.0), How::Over, 1.0));
    time("light and its rays", &mut s, &mut |s| {
        s.glow.clear();
        s.glow.fill(&relief.path().moved(&put(250.0, 170.0, 110.0, 0.0)), &Map::ID, [0.5, 0.35, 0.15]);
        s.glow.rays((320.0, 210.0), 0.7, 0.4, 1.2);
        s.glow.blur(6.0);
        for i in 0..60 {
            s.glow.spot((chance(i, 1) * 640.0, chance(i, 2) * 480.0), 3.0 + chance(i, 3) * 6.0, [0.9, 0.8, 0.5]);
        }
    });
    time("a light, and developed", &mut s, &mut |s| {
        s.glow.spot((320.0, 200.0), 200.0, [0.2, 0.15, 0.1]);
        s.develop();
    });
    time("corners", &mut s, &mut |s| s.corners(0.02));
    let mut s = page.into_inner();
    s.glint((255.0, 175.0), 60.0, 4, 0.08, [1.0, 1.0, 1.0]);
    s.glint((420.0, 190.0), 34.0, 4, 0.08, [1.0, 0.95, 0.8]);
    s.develop();
    let rgb: Vec<u8> = s.pixels().as_chunks::<4>().0.iter().flat_map(|p| [p[2], p[1], p[0]]).collect();
    std::fs::write(out.join("specimen.rgb"), rgb).unwrap();
}

/// A sheet laid at its own size is itself, and half of one's half over what's there.
#[test]
fn a_sheet_is_what_it_was() {
    let of = |x: usize, y: usize| ([(x * 8) as u8, (y * 8) as u8, ((x * y) % 256) as u8], if x < 16 { 1.0 } else { 0.5 });
    let sheet = sheet::Sheet::new(32, 32, of);
    let mut s = Stage::new(64, 480);
    s.ground([200, 100, 40]);
    s.sheet(&sheet, [16.0, 100.0, 32.0, 32.0], &Map::ID, How::Over, 1.0);
    for y in 1..31 {
        for x in 1..31 {
            let p = s.pixels()[((100 + y) * 64 + 16 + x) * 4..][..4].to_vec();
            let (c, much) = of(x, y);
            for (i, was) in [200.0f32, 100.0, 40.0].into_iter().enumerate() {
                let want = was + (f32::from(c[i]) - was) * much;
                assert!((f32::from(p[2 - i]) - want).abs() <= 4.0, "{x},{y}: {p:?} for {c:?} {much}");
            }
            assert_eq!(p[3], 255);
        }
    }
    assert_eq!(s.pixels()[(90 * 64 + 20) * 4..][..3], [40, 100, 200], "and nothing round it");
}
