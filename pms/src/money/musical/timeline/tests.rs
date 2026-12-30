use super::super::Place;
use super::*;
use pms_draw::solid::add;

fn finite(v: V3) -> bool {
    v.iter().all(|c| c.is_finite())
}

/// A key whose move would start before the key before it has landed waits for it: the track never jumps past the one before.
#[test]
fn a_key_waits_for_the_one_before() {
    let keys = [(0.0, 0.0, Ease::Snap), (2.0, 1.0, Ease::Over(1.0)), (3.0, 2.0, Ease::Steady(4.0))];
    assert!(track(&keys, 0.5) == 0.0);
    assert!((track(&keys, 1.5) - 0.5).abs() < 1e-4);
    assert!((track(&keys, 2.0) - 1.0).abs() < 1e-4);
    assert!((track(&keys, 2.5) - 1.5).abs() < 1e-4);
    assert!((track(&keys, 3.0) - 2.0).abs() < 1e-4);
}

/// A hit swings through its beat and lands just after it: whatever comes next, soon or late, goes on from there without a hop.
#[test]
fn what_follows_a_hit_goes_on_from_where_it_lands() {
    for (gap, next) in [(0.1, Ease::Hit), (0.3, Ease::Hit), (0.3, Ease::Glide), (1.0, Ease::Glide), (0.5, Ease::Over(2.0)), (2.0, Ease::Hit)] {
        let keys = [(0.0, 0.0, Ease::Snap), (4.0, 1.0, Ease::Hit), (4.0 + gap, 2.0, next)];
        // In a thousandth of a beat nothing moves far, however quick: the quickest, a hit cut to a tenth of a beat, a fiftieth or so.
        let hop = (3500..6500).map(|n| (track(&keys, (n + 1) as f32 / 1000.0) - track(&keys, n as f32 / 1000.0)).abs()).fold(0.0, f32::max);
        assert!(hop < 0.06, "a hop of {hop} with {next:?} {gap} after");
        assert!((track(&keys, 7.0) - 2.0).abs() < 1e-4);
    }
}

/// Every 50 ms over the whole video, in a picture and on a set: a camera that's somewhere and looks somewhere, the set's parts
/// in range, the light's numbers finite, everybody built and above the floor they stand on, the mice where the plan puts them.
#[test]
fn every_moment_is_sane() {
    for fine in [true, false] {
        let mut s = 0;
        while s < LONG {
            let st = at(s, 7, 160, 120, fine);
            let (e, x, y, z, f) = st.cam.basis();
            assert!([e, x, y, z].iter().all(|v| finite(*v)) && f.is_finite(), "the camera at {s} ms");
            let set = st.set;
            for v in [set.sides, set.back, set.ceiling, set.blocks, set.booth, set.cracks] {
                assert!(v.is_finite() && (-0.1..=1.2).contains(&v), "the set at {s} ms: {set:?}");
            }
            for p in set.pulpits {
                assert!(p.is_finite() && (-5.0..=1.0).contains(&p), "a pulpit at {s} ms: {p}");
            }
            for l in st.light.layers {
                assert!(l.iter().all(|c| c.is_finite() && *c >= 0.0), "the layers at {s} ms");
            }
            for sp in &st.light.spots {
                assert!(finite(sp.at) && finite(sp.way) && sp.rgb.iter().all(|c| c.is_finite() && *c >= 0.0), "a spot at {s} ms");
                assert!(sp.edge <= sp.full, "a spot's edge inside its middle at {s} ms");
            }
            assert!(st.light.spots.len() <= pms_draw::solid::SPOTS);
            assert!(st.light.beams.iter().all(|&b| b < st.light.spots.len()));
            assert!(st.light.haze.is_finite() && (0.0..=0.2).contains(&st.light.haze));
            // The people: built, and above the floor (the deck at 0; in the arena the house 1 m below it, and down the preachers'
            // shafts).
            let floor = if s < TURN { -0.02 } else { -6.5 };
            for f in &st.people {
                assert!(f.pts.iter().all(|p| finite(*p)) && finite(f.n), "a person's face at {s} ms");
                assert!(f.pts.iter().all(|p| p[1] >= floor), "a person under the floor at {s} ms: {:?}", f.pts);
            }
            if s < 112_000 {
                assert!(st.people.iter().all(|f| f.pts.iter().all(|p| p[1] >= -0.02)), "somebody under the deck at {s} ms");
            }
            for m in &st.mice {
                let q = &m.pose;
                assert!(finite(q.at) && q.facing.is_finite() && q.hop.is_finite() && q.squash > 0.0, "a mouse at {s} ms: {q:?}");
                assert!(q.at[1] >= -1.0 - 1.11, "a mouse under the house at {s} ms");
                for (h, p) in q.arms {
                    assert!(finite(h) && finite(p));
                }
            }
            if s < 92_000 {
                assert!(st.mice.is_empty(), "mice in the box at {s} ms");
            }
            s += 50;
        }
    }
}

/// The crowd stands in its rows, row 0 behind the barrier, each row on its floor; on a set only its first six rows.
#[test]
fn the_crowd_is_where_the_plan_puts_it() {
    for fine in [true, false] {
        let st = at(105_000, 1, 160, 120, fine);
        // All but the one on its back, being passed along over them.
        let (crowd, surfing): (Vec<_>, Vec<_>) = st.mice.iter().filter(|m| m.pose.at[2] < -1.0).partition(|m| m.pose.tip < 1.0);
        assert!(matches!(surfing[..], [m] if m.pose.at[1] > 0.0));
        let towers = 1;
        assert_eq!(crowd.len(), mice::crowd_count(fine) + towers, "fine {fine}");
        for m in &crowd {
            let [x, y, z] = m.pose.at;
            let rows = pms_livinginabox::musical::CROWD;
            let row = rows.iter().position(|r| (r.0 - z).abs() < 1e-4).expect("a mouse between the rows");
            assert!(row < 6 || fine);
            let floor = rows[row].1;
            assert!((y - floor).abs() < 1e-4 || (y - floor - 0.66).abs() < 1e-4, "a mouse of row {row} at height {y}");
            assert!(x.abs() <= 9.0);
        }
    }
    // The stage's mice on their marks.
    let st = at(117_000, 1, 160, 120, true);
    for mark in mice::MARKS {
        assert!(st.mice.iter().any(|m| (m.pose.at[1] - mark[1]).abs() < 1e-3 && (m.pose.at[2] - mark[2]).abs() < 1e-3), "nobody at {mark:?}");
    }
    // A crowd mouse at the camera is left out.
    let near = mice::seat(7, 11);
    let st = at(105_000, 1, 160, 120, true);
    assert!(st.mice.iter().any(|m| m.pose.at == near));
    let close = mice::mice(105_000, true, add(near, [0.0, 0.85, 0.0]));
    assert!(!close.iter().any(|m| m.pose.at == near));
}

/// The cuts land where the shots' lists say: the camera jumps there, and nowhere else but on its own snaps and the dealt shot's
/// beats.
#[test]
fn the_cuts_land_on_their_marks() {
    let cuts = shots::cuts();
    assert_eq!(cuts.len(), 65);
    assert_eq!(cuts[0], 0);
    for (want, got) in [2_000, 4_000, 8_000, 12_000, 16_000, 20_000, 24_000, 28_000, 32_000, 36_000, 40_000, 44_000, 48_000, 52_000, 56_000, 60_000, 64_000, 68_000, 72_000, 76_000, 78_000, 80_000, 84_000, 88_000, 92_000, 94_000, 98_000, 100_000].iter().zip(&cuts[1..]) {
        assert_eq!(want, got);
    }
    for want in [100_000, 101_000, 102_000, 104_000, 106_000, 107_000, 108_000, 110_000, 111_000, 112_000, 114_000, 115_500, 116_000, 118_000, 119_500, 120_000, 122_000, 124_000, 126_000, 127_500, 128_000, 130_000, 132_000, 133_500, 134_000, 136_000, 137_000, 138_000, 139_750, 140_000, 142_000, 144_000, 146_000, 148_000, 149_000, 149_500, 151_000] {
        assert!(cuts.contains(&want), "no cut at {want}");
    }
    assert!(cuts.windows(2).all(|w| w[0] < w[1]));
    // A cut moves the camera; between cuts, it moves a little a frame.
    let eye = |s: i64| at(s, 3, 160, 120, true).cam.basis().0;
    let gap = |a: V3, b: V3| ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt();
    // A jump: a frame's move far bigger than the frames' either side of it (a crane's pull-out moves fast, but smoothly).
    let steps: Vec<f32> = (0..LONG / 50).map(|k| if k == 0 { 0.0 } else { gap(eye((k - 1) * 50), eye(k * 50)) }).collect();
    let mut jumps = Vec::new();
    for k in 1..steps.len() {
        let around = steps[k - 1].max(*steps.get(k + 1).unwrap_or(&0.0));
        if steps[k] > 0.3 && steps[k] > 3.0 * around {
            jumps.push(k as i64 * 50);
        }
    }
    for j in &jumps {
        assert!(cuts.contains(j) || (56_000..60_000).contains(j), "the camera jumps at {j} ms, between cuts");
    }
    for c in &cuts[1..] {
        assert!(jumps.contains(c) || gap(eye(c - 50), eye(*c)) <= 0.5, "{c}");
    }
    assert!(jumps.len() > 40, "only {} cuts moved the camera", jumps.len());
}

/// The dealt shot deals differently from loop to loop, the same within one.
#[test]
fn the_dealt_shot_changes_every_loop() {
    let looks = |seed: u32| (0..8).map(|k| at(56_000 + k * 500 + 100, seed, 160, 120, true).cam.basis().0).collect::<Vec<_>>();
    assert_eq!(looks(5), looks(5));
    assert!((0..20).any(|k| looks(k) != looks(k + 1)));
}

/// The words go where each shot wants them: on the censor bar while the camera's on it.
#[test]
fn the_words_go_where_the_shots_want_them() {
    assert_eq!(at(1_000, 0, 160, 120, true).words, Place::Hidden);
    assert_eq!(at(17_000, 0, 160, 120, true).words, Place::Top);
    assert_eq!(at(9_000, 0, 160, 120, true).words, Place::Bottom);
    assert!(matches!(at(50_800, 0, 160, 120, true).words, Place::At(y) if (0.1..=0.9).contains(&y)));
    assert_eq!(at(150_000, 0, 160, 120, true).words, Place::Hidden);
}

/// The walls fall at the turn, the preachers' lifts rise as their entrances have them and drop at 139.5.
#[test]
fn the_set_moves_on_its_cues() {
    assert_eq!(set(99_999).sides, 0.0);
    assert!(set(100_500).sides > 0.95 && set(101_000).back > 0.99);
    assert!(set(99_000).cracks > 0.9 && set(80_000).cracks == 0.0);
    assert!(set(111_000).pulpits[0] <= -4.99 && set(113_600).pulpits[0] > 0.99);
    assert!(set(113_900).pulpits[1] < -4.9 && set(115_200).pulpits[1] > 0.95);
    assert!(set(139_400).pulpits.iter().all(|p| *p > 0.99));
    assert!(set(140_100).pulpits.iter().all(|p| *p <= -4.99));
    assert!(set(145_400).pulpits[0] > -3.0);
}

/// His jacket reflects the room in the box, the arena after the walls fall.
#[test]
fn the_jacket_switches_to_the_arena_at_the_turn() {
    let reflecting = |s: i64| at(s, 0, 160, 120, true).people.iter().filter(|f| f.mat.tex.is_some() && f.mat.param[1] >> 30 & 1 == 1).count();
    assert_eq!(reflecting(90_000), 0);
    assert!(reflecting(105_000) > 0);
}

/// A frame of the timeline is quick: counted in this thread's own cycles, which the other tests running beside it don't move as
/// they move the clock on the wall.
#[test]
fn a_frame_is_quick() {
    use windows::Win32::System::{Threading::GetCurrentThread, WindowsProgramming::QueryThreadCycleTime};
    let cycles = || {
        let mut c = 0u64;
        let _ = unsafe { QueryThreadCycleTime(GetCurrentThread(), &mut c) };
        c
    };
    let c0 = cycles();
    let mut n = 0;
    for s in (100_000..140_000).step_by(1000) {
        n += at(s, 0, 640, 480, true).mice.len();
    }
    let each = (cycles() - c0) / 40;
    assert!(n > 0);
    // 20 ms of a 3 GHz core.
    assert!(each < 60_000_000, "a frame takes {:.1} M cycles", each as f64 / 1e6);
}

/// A few moments drawn, as the channel draws them, into the folder `PMS_MUSICAL_PREVIEW` names: in a picture, one under another,
/// and on a set (twice its size).
#[test]
#[ignore = "writes pictures, for looking at"]
fn previews() {
    use crate::money::draw::Img;
    use crate::money::package::Lay;
    use crate::money::studio::Studio;
    let Some(dir) = std::env::var_os("PMS_MUSICAL_PREVIEW") else { return };
    let save = |name: &str, w: usize, h: usize, px: &[[u8; 3]]| {
        let file = std::io::BufWriter::new(std::fs::File::create(std::path::Path::new(&dir).join(name)).unwrap());
        let mut e = png::Encoder::new(file, w as u32, h as u32);
        e.set_color(png::ColorType::Rgb);
        e.set_depth(png::BitDepth::Eight);
        e.write_header().unwrap().write_image_data(&px.concat()).unwrap();
    };
    let plates = &mut pms_draw::straight::hardware().map_or_else(|_| Studio::default(), Studio::on);
    let drawn = |s: i64, w: usize, h: usize, plates: &mut Studio| -> Vec<[u8; 3]> {
        let lay = Lay::boxed(w, h, w > 160);
        let staged = at(s, 11, w, h, lay.fine());
        let mut img = Img::new(w, h);
        super::super::scene::render(&mut img, &lay, h as i32, &staged.moment(s), plates);
        img.px.chunks(4).map(|p| [p[2], p[1], p[0]]).collect()
    };
    let moments: Vec<i64> = std::env::var("PMS_MUSICAL_MOMENTS")
        .ok()
        .map(|v| v.split(',').filter_map(|m| m.trim().parse::<f64>().ok()).map(|m| (m * 1000.0) as i64).collect())
        .unwrap_or_else(|| vec![6_000, 20_500, 33_900, 74_500, 101_500, 113_200, 121_200, 141_000]);
    let (w, h) = (320, 240);
    let mut px = Vec::new();
    for &s in &moments {
        px.extend(drawn(s, w, h, plates));
    }
    save("timeline.png", w, h * moments.len(), &px);
    let (sw, sh) = (64, 48);
    let mut px = Vec::new();
    for &s in &moments {
        let small = drawn(s, sw, sh, plates);
        for y in 0..sh * 3 {
            for x in 0..sw * 3 {
                px.push(small[(y / 3) * sw + x / 3]);
            }
        }
    }
    save("timeline-sets.png", sw * 3, sh * 3 * moments.len(), &px);
}

/// Both preachers drawn close (each face on, and three-quarters round to show the hair's side) and at their pulpits, in a
/// picture and on a set (five times its size), into `PMS_MUSICAL_PREVIEW`'s folder as preachers.png, one under another.
#[test]
#[ignore = "writes pictures, for looking at"]
fn preacher_previews() {
    use pms_draw::solid::{Cam, sub};
    use crate::money::draw::Img;
    use crate::money::package::Lay;
    use crate::money::studio::Studio;
    let Some(dir) = std::env::var_os("PMS_MUSICAL_PREVIEW") else { return };
    let plates = &mut pms_draw::straight::hardware().map_or_else(|_| Studio::default(), Studio::on);
    // A moment they're both up and both lit, before they walk.
    let s = 133_000;
    let staged = at(s, 0, 320, 240, true);
    // Each one's head: the middle of their faces above their necks, and which way they face.
    let head = |id: u16| -> V3 {
        let pts: Vec<V3> = staged.people.iter().filter(|f| f.id == id).flat_map(|f| f.pts).collect();
        let top = pts.iter().map(|p| p[1]).fold(f32::MIN, f32::max);
        let near: Vec<V3> = pts.into_iter().filter(|p| p[1] > top - 0.5).collect();
        let n = near.len().max(1) as f32;
        let sum = near.iter().fold([0.0; 3], |a, p| add(a, *p));
        [sum[0] / n, top - 0.22, sum[2] / n]
    };
    let mut cams: Vec<(V3, V3, f32)> = Vec::new();
    for (id, facing_in) in [(people::PREACHERS_ID, -0.436f32), (people::PREACHERS_ID + 1, 0.436)] {
        let h = head(id);
        let front = [-facing_in.sin(), 0.0, -facing_in.cos()];
        let side = [front[2], 0.0, -front[0]];
        cams.push((add(h, [front[0] * 1.1, 0.05, front[2] * 1.1]), h, 30.0));
        let three = add(add(h, [front[0] * 0.8, 0.1, front[2] * 0.8]), [side[0] * 0.8, 0.0, side[2] * 0.8]);
        cams.push((three, h, 30.0));
        cams.push((add(h, [front[0] * 3.2, -0.3, front[2] * 3.2]), sub(h, [0.0, 0.5, 0.0]), 42.0));
    }
    let drawn = |eye: V3, look: V3, fov: f32, w: usize, h: usize, plates: &mut Studio| -> Vec<[u8; 3]> {
        let lay = Lay::boxed(w, h, w > 160);
        let mut st = at(s, 0, w, h, lay.fine());
        st.cam = Cam::new(eye, look, fov, w, h);
        let mut img = Img::new(w, h);
        super::super::scene::render(&mut img, &lay, h as i32, &st.moment(s), plates);
        img.px.chunks(4).map(|p| [p[2], p[1], p[0]]).collect()
    };
    let (w, h) = (320, 240);
    let mut px = Vec::new();
    for &(eye, look, fov) in &cams {
        px.extend(drawn(eye, look, fov, w, h, plates));
    }
    for &(eye, look, fov) in &cams {
        let small = drawn(eye, look, fov, 64, 48, plates);
        for y in 0..h {
            for x in 0..w {
                px.push(small[(y / 5) * 64 + x / 5]);
            }
        }
    }
    let file = std::io::BufWriter::new(std::fs::File::create(std::path::Path::new(&dir).join("preachers.png")).unwrap());
    let mut e = png::Encoder::new(file, w as u32, (h * cams.len() * 2) as u32);
    e.set_color(png::ColorType::Rgb);
    e.set_depth(png::BitDepth::Eight);
    e.write_header().unwrap().write_image_data(&px.concat()).unwrap();
}
