//! What's tested of the skater's picture, and the tools for looking at it. (The skating itself is tested where it is: pms-skate.)

use std::path::PathBuf;

use pms_skate::world::{Figure, Shot as Which};

use pms_draw::solid::{norm, sub};
use super::*;

thread_local! {
    /// A test's own park.
    pub(super) static SHOW: RefCell<Show> = RefCell::default();
}

/// A moment the tests begin looking from.
const FROM: i64 = 1_797_000_000_000;

/// What's on at `ms` with nothing happening.
pub(in super::super) fn playing(ms: i64) -> Shot {
    Shot::of(frame_at(ms, &Ask::default()), ms)
}

/// The first moment from `from` on (a sixtieth at a time) that's what's wanted, the park going on to it by itself.
fn first(from: i64, want: impl Fn(&Park) -> bool) -> i64 {
    (0..600 * 60).map(|k| from + k * 1000 / 60).find(|ms| want(&frame_at(*ms, &Ask::default()))).expect("a moment like that in ten minutes")
}

/// At rest at his spot, the home shot on him.
fn at_home(from: i64) -> i64 {
    first(from, |f| f.home && at_rest(f))
}

#[test]
fn it_draws_at_every_size_and_moves() {
    for (w, h) in [(64usize, 48usize), (85, 48), (128, 96), (3, 2)] {
        let sc = Sc::new(w, h);
        let (a, b) = (draw(&sc, &playing(FROM + 5_000)), draw(&sc, &playing(FROM + 5_500)));
        assert_eq!(a.px.len(), w * h);
        if w >= 64 {
            assert_ne!(a.px, b.px, "{w}x{h}: half a second on, a different picture");
        }
    }
    // The same moment, the same picture.
    let sc = Sc::new(64, 48);
    assert_eq!(draw(&sc, &playing(FROM + 6_456)).px, draw(&sc, &playing(FROM + 6_456)).px);
}

/// How many of two pictures' pixels differ by more than 60 in any channel, as a part of all; and the mean difference.
fn differ(a: &[Rgb], b: &[Rgb]) -> (f64, f64) {
    let (mut over, mut sum) = (0usize, 0i64);
    for (x, y) in a.iter().zip(b) {
        let d = (0..3).map(|i| (i32::from(x[i]) - i32::from(y[i])).abs()).max().unwrap_or(0);
        over += usize::from(d > 60);
        sum += i64::from(d);
    }
    (over as f64 / a.len().max(1) as f64, sum as f64 / a.len().max(1) as f64)
}

/// A moment of each of the cameras: at his spot, skating, and on foot; with everybody about.
fn a_shot_of_each() -> Vec<(&'static str, Shot)> {
    let skating = first(FROM, |f| f.shot == Which::Chase && f.said.left.is_some_and(|s| s < 100.0) && f.people[0].riding);
    let home = at_home(skating);
    let walking = first(home, |f| f.shot == Which::Stroll && !f.people[0].hidden);
    vec![("skating", playing(skating)), ("home", playing(home)), ("on foot", playing(walking))]
}

/// The graphics card (WARP, made for the test) draws the park and him as solid does, at the feed's look: within the bumps'
/// tolerance, and every picture its own, none left to solid. And solid's plate is the same picture as the park drawn whole.
#[test]
fn the_graphics_card_draws_him_as_solid_does_and_a_plate_is_the_park_drawn_whole() {
    let sc = Sc::new(320, 240);
    let fine = |shot: &Shot| super::super::fine::drawing(Some((85, 48)), || draw(&sc, shot).px);
    let shots = a_shot_of_each();
    let whole: Vec<Vec<Rgb>> = shots
        .iter()
        .map(|(_, shot)| {
            UNPLATED.set(true);
            let px = fine(shot);
            UNPLATED.set(false);
            px
        })
        .collect();
    let mut bad = Vec::new();
    for ((name, shot), whole) in shots.iter().zip(&whole) {
        let (over, mean) = differ(&fine(shot), whole);
        if !(over < 0.005 && mean < 1.0) {
            bad.push(format!("{name}, on a plate: {:.2}% off by more than 60, {mean:.2} on average", over * 100.0));
        }
    }
    forget();
    if let Ok(warp) = pms_draw::straight::warp() {
        let mut gpu = Some(Box::new(super::super::gpu::renderer_on(warp)));
        assert!(gpu.as_ref().is_some_and(|g| g.is_ready()), "the shaders compiled");
        for ((name, shot), whole) in shots.iter().zip(&whole) {
            let on = super::super::gpu::drawing_with(&mut gpu, || fine(shot));
            let (over, mean) = differ(&on, whole);
            if !(over < 0.005 && mean < 1.0) {
                bad.push(format!("{name}, on the graphics card: {:.2}% off by more than 60, {mean:.2} on average", over * 100.0));
            }
        }
        let (drawn, fell) = gpu.as_ref().map_or((0, 0), |g| g.counts());
        assert!(drawn as usize == shots.len() && fell == 0, "drawn by the graphics card: {drawn}, by solid: {fell}");
    }
    assert!(bad.is_empty(), "{bad:#?}");
}

/// With global illumination at night (the lamps on), the park's drawn the same whole and on a plate, and the graphics card
/// (WARP) draws it, atlas and probes and all, as solid does: within the bumps' tolerance, every picture its own.
#[test]
fn with_global_illumination_the_card_and_a_plate_draw_the_park_as_solid_does() {
    let night = when(true);
    let sc = Sc::new(320, 240);
    let fine = |shot: &Shot| super::super::fine::drawing(Some((85, 48)), || draw(&sc, shot).px);
    let mut shots = a_shot_of_each();
    shots.truncate(2);
    shots.reverse();
    gi::tests::trying(true);
    let bad = super::super::earth::at(night, || {
        gi::tests::install(gi::tests::baked(&super::super::moon::light_at(night)).1);
        let mut bad = Vec::new();
        forget();
        let whole: Vec<Vec<Rgb>> = shots
            .iter()
            .map(|(_, shot)| {
                UNPLATED.set(true);
                let px = fine(shot);
                UNPLATED.set(false);
                px
            })
            .collect();
        for ((name, shot), whole) in shots.iter().zip(&whole) {
            let (over, mean) = differ(&fine(shot), whole);
            if !(over < 0.005 && mean < 1.0) {
                bad.push(format!("{name}, on a plate: {:.2}% off by more than 60, {mean:.2} on average", over * 100.0));
            }
        }
        // And it's lit: the lamps light the park, clearly brighter than with nothing baked (lightmaps not drawn would come out as
        // bright or darker, the painted pools of light being gone).
        gi::tests::trying(false);
        forget();
        let unlit = fine(&shots[0].1);
        gi::tests::trying(true);
        let light = |px: &[Rgb]| px.iter().map(|p| p.iter().map(|c| f64::from(*c)).sum::<f64>()).sum::<f64>() / px.len() as f64;
        if light(&whole[0]) < light(&unlit) * 1.15 {
            bad.push(format!("lit by the lamps: {:.0} against {:.0} unlit", light(&whole[0]), light(&unlit)));
        }
        if let Ok(warp) = pms_draw::straight::warp() {
            let mut gpu = Some(Box::new(super::super::gpu::renderer_on(warp)));
            for ((name, shot), whole) in shots.iter().zip(&whole) {
                let on = super::super::gpu::drawing_with(&mut gpu, || fine(shot));
                let (over, mean) = differ(&on, whole);
                if !(over < 0.005 && mean < 1.0) {
                    bad.push(format!("{name}, on the graphics card: {:.2}% off by more than 60, {mean:.2} on average", over * 100.0));
                }
            }
            let (drawn, fell) = gpu.as_ref().map_or((0, 0), |g| g.counts());
            if !(drawn as usize == shots.len() && fell == 0) {
                bad.push(format!("drawn by the graphics card: {drawn}, by solid: {fell}"));
            }
        }
        bad
    });
    gi::tests::trying(false);
    assert!(bad.is_empty(), "{bad:#?}");
}

/// What stands in front of the Sun hides it, and its flare with it: a wall square across the way to it hides every pixel of its
/// disc (`Frame::sun`), so the flare sees none of it (`flare::shown`), and with nothing there all of it; on solid and on the
/// graphics card (WARP) alike.
#[test]
fn what_stands_in_front_of_the_sun_hides_its_flare() {
    let sc = Sc::new(320, 240);
    let sun = norm([0.3, 0.25, 1.0]);
    let eye = [0.0, 1.5, 0.0];
    let cam = Cam::new(eye, pms_draw::solid::add(eye, sun), 50.0, sc.rw, sc.rh);
    let drawn = |wall: bool| {
        let mut fr = sc.frame(super::super::bumps::solid([4, 6, 12]));
        if wall {
            let mid = pms_draw::solid::add(eye, pms_draw::solid::mul(sun, 30.0));
            let wall = pms_draw::solid::cube(sub(mid, [6.0, 6.0, 0.5]), pms_draw::solid::add(mid, [6.0, 6.0, 0.5]), pms_draw::solid::all(pms_draw::solid::color([90, 90, 100])), false);
            fr.draw(&wall, &cam, 1.0, &Ctx::default());
        }
        fr.sun(&cam, pms_draw::solid::add(eye, pms_draw::solid::mul(sun, 9000.0)), 9000.0 * sun_disc(cam.big_f) / cam.big_f, SUN_DISC);
        let rows = super::super::bumps::halved(&fr, &sc);
        super::super::flare::shown(&rows, &cam, sun, sun_disc(cam.big_f), SUN_DISC)
    };
    assert_eq!(drawn(false), Some(1.0), "the Sun with nothing in front of it");
    assert_eq!(drawn(true), Some(0.0), "the Sun behind a wall");
    if let Ok(warp) = pms_draw::straight::warp() {
        let mut gpu = Some(Box::new(super::super::gpu::renderer_on(warp)));
        assert_eq!(super::super::gpu::drawing_with(&mut gpu, || drawn(false)), Some(1.0), "on the graphics card, nothing in front");
        assert_eq!(super::super::gpu::drawing_with(&mut gpu, || drawn(true)), Some(0.0), "on the graphics card, behind a wall");
    }
}

/// Him stood in the park's dark at night, his helmet lamps on, as the tests have him: past the park's south-east corner, and its south-west one
/// (or turned `turn` from there); and a camera behind him.
pub(super) fn in_the_dark(turn: f32) -> [(&'static str, Shot); 2] {
    let park = frame_at(at_home(FROM), &Ask::default());
    let at = |x: f32, z: f32, yaw: f32, eye: V3, look: V3| {
        let him = Figure { at: rig::Xf::at([x, 0.0, z]).then(rig::Xf::ry(yaw + turn)), ..park.people[0] };
        let mut shot = Shot::of(Arc::new(Park { people: vec![him], ..(*park).clone() }), 7_000);
        shot.view = cam::View { shoot: cam::Shoot::Orbit, eye, look, roll: 0.0, fov: 50.0, fish: 0.0 };
        shot
    };
    [
        ("past the south-east corner", at(62.0, -47.0, 0.0, [63.6, 2.3, -42.6], [61.8, 0.4, -53.0])),
        ("past the south-west corner", at(-62.0, -46.0, std::f32::consts::FRAC_PI_2, [-57.0, 2.4, -44.0], [-69.0, 0.3, -47.0])),
    ]
}

/// His helmet lamps at night in the park's dark: on, lighting what's ahead of him (many pixels warmer and brighter than with
/// them off), the graphics card (WARP) drawing it as solid does.
#[test]
fn his_helmet_lamps_light_the_dark() {
    let night = when(true);
    let sc = Sc::new(320, 240);
    let fine = |shot: &Shot| super::super::fine::drawing(Some((85, 48)), || draw(&sc, shot).px);
    gi::tests::trying(true);
    let bad = super::super::earth::at(night, || {
        let light = super::super::moon::light_at(night);
        let baked = gi::tests::baked(&light).1;
        let mut bad = Vec::new();
        for (name, shot) in in_the_dark(0.0) {
            let on = lamps::lamps(&shot.him(), Some(&baked), &light).map_or(0.0, |l| l.on);
            if on < 0.95 {
                bad.push(format!("{name}: the lamps {on:.2} on"));
            }
        }
        gi::tests::install(baked);
        forget();
        let shots = in_the_dark(0.0);
        let whole: Vec<Vec<Rgb>> = shots.iter().map(|(_, shot)| fine(shot)).collect();
        // Warm light ahead of him: pixels clearly brighter, and more in red than in blue, than with the lamps off.
        for ((name, shot), px) in shots.iter().zip(&whole) {
            lamps::OFF.set(true);
            forget();
            let off = fine(shot);
            lamps::OFF.set(false);
            let lit = px.iter().zip(&off).filter(|(a, b)| i32::from(a[0]) - i32::from(b[0]) > 12 && i32::from(a[0]) - i32::from(b[0]) > i32::from(a[2]) - i32::from(b[2]) + 4).count();
            if lit < px.len() / 50 {
                bad.push(format!("{name}: {lit} pixels lit warmer by the lamps, of {}", px.len()));
            }
        }
        if let Ok(warp) = pms_draw::straight::warp() {
            let mut gpu = Some(Box::new(super::super::gpu::renderer_on(warp)));
            for ((name, shot), whole) in shots.iter().zip(&whole) {
                forget();
                let on = super::super::gpu::drawing_with(&mut gpu, || fine(shot));
                // Below the skyline, where the lamps light: the city's lit windows far off, a pixel or two each, come out
                // a little differently on each.
                let below = whole.len() / 3;
                let (over, mean) = differ(&on[below..], &whole[below..]);
                if !(over < 0.005 && mean < 1.0) {
                    bad.push(format!("{name}, on the graphics card: {:.2}% off by more than 60, {mean:.2} on average", over * 100.0));
                }
            }
        }
        bad
    });
    gi::tests::trying(false);
    assert!(bad.is_empty(), "{bad:#?}");
}

/// His helmet lamps at night, for looking at: `in_the_dark`'s, solid's over the graphics card's (WARP), 480 by 360 each, into
/// `PMS_SKATE_OUT` as `lamps.png`.
#[test]
#[ignore = "writes pictures somewhere to look at"]
fn lamps_pictures() {
    let Some(out) = out_dir() else { return };
    let night = when(true);
    let sc = Sc::new(480, 360);
    gi::tests::trying(true);
    let pics = super::super::earth::at(night, || {
        gi::tests::install(gi::tests::baked(&super::super::moon::light_at(night)).1);
        let mut pics = Vec::new();
        for (_, shot) in in_the_dark(0.0) {
            forget();
            pics.push(draw(&sc, &shot).px);
            if let Ok(warp) = pms_draw::straight::warp() {
                let mut gpu = Some(Box::new(super::super::gpu::renderer_on(warp)));
                forget();
                pics.push(super::super::gpu::drawing_with(&mut gpu, || draw(&sc, &shot).px));
            }
        }
        pics
    });
    gi::tests::trying(false);
    let (px, w, h) = sheet(&pics, 480, 360, 1);
    write_png(&out.join("lamps.png"), w, h, &px);
}

/// The channel's picture of a scene, small, as `paint` makes it (no graphics over it).
fn painted(s: &Scene) -> Vec<u8> {
    let mut px = vec![0u8; 64 * 48 * 4];
    paint(&mut Canvas { w: 64, h: 48, px: &mut px }, s, None);
    px
}

#[test]
fn the_card_moves_between_the_sets_steps_and_never_leaves_them() {
    let trick = first(FROM, |f| f.said.left.is_some() && f.people[0].pose.0[ch::HIP_Y] > 0.0 && f.said.combo.len() > 1);
    let at = |ms: i64, live: bool| Scene { skate: Moment { ms, live, ..Moment::default() }, ..look::tests::live(42.0) };
    // The same scene is the same picture, whoever draws it; with no card's clock, the set's moment.
    assert_eq!(painted(&at(trick, true)), painted(&at(trick, true)));
    // On the card, while he's live, its own clock: a moment between the set's steps is another picture, and it's that moment's.
    let between = on_the_card(trick + 50, || painted(&at(trick, true)));
    assert_eq!(between, painted(&at(trick + 50, false)));
    assert_ne!(between, painted(&at(trick, true)));
    // Never behind the set's moment, nor more than six tenths of a second past it; and still, the set's own.
    assert_eq!(on_the_card(trick - 400, || painted(&at(trick, true))), painted(&at(trick, false)));
    assert_eq!(on_the_card(trick + 5_000, || painted(&at(trick, true))), painted(&at(trick + 600, false)));
    assert_eq!(on_the_card(trick + 50, || painted(&at(trick, false))), painted(&at(trick, false)));
}

/// A moment that's held is the one it was, however long after: frozen under a card, or with nobody there, the park's gone on since,
/// or begun again, and the picture's the same.
#[test]
fn a_moment_held_is_drawn_as_it_was() {
    let ms = first(FROM, |f| f.said.left.is_some() && !f.said.combo.is_empty());
    let shown = Scene { skate: Moment::live(ms, Ask::default(), None, None), ..look::tests::live(42.0) };
    let was = painted(&shown);
    let held = Scene { skate: shown.skate.held(), ..shown.clone() };
    for later in [1_000, 60_000, 3_600_000] {
        frame_at(ms + later, &Ask::default());
        assert_eq!(painted(&held), was, "{later} ms on");
        assert_eq!(on_the_card(ms + later, || painted(&held)), was, "{later} ms on, on the card");
    }
}

#[test]
fn the_hud_says_the_tank_as_big_as_the_flag_did_and_fills_its_glass_to_the_level() {
    let rest = at_home(FROM);
    let at = |level: f32| Scene { skate: Moment { ms: rest, ..Moment::default() }, ..look::tests::live(level) };
    let px = |s: &Scene, x: usize, y: usize| {
        let p = painted(s);
        [p[(y * 64 + x) * 4 + 2], p[(y * 64 + x) * 4 + 1], p[(y * 64 + x) * 4]]
    };
    // The sight glass, on a 64 by 48 set: sixteen pixels inside its rim, from (2, 20), yellow up to the level and dark after.
    for (level, full) in [(0.0f32, 0usize), (25.0, 4), (50.0, 8), (100.0, 16)] {
        let s = at(level);
        for k in 0..16 {
            let want: Rgb = if k < full { [246, 210, 46] } else { [28, 32, 52] };
            assert_eq!(px(&s, 2 + k, 20), want, "{level}%: the glass's pixel {k}");
        }
    }
    // The number's digits are ten pixels tall, twice the TVs' letters: white from row 8 to row 17 somewhere in each, and
    // another number is another picture there.
    let s = at(42.0);
    assert!((8..18).all(|y| (1..16).any(|x| px(&s, x, y) == [255, 255, 255])), "the number, ten rows of it");
    assert_ne!(painted(&at(42.0)), painted(&at(43.0)));
    // With the signal lost, nothing's in colour.
    let lost = painted(&Scene { lost: true, ..at(42.0) });
    assert!(lost.as_chunks::<4>().0.iter().all(|p| p[0] == p[1] && p[1] == p[2]), "grey");
}

#[test]
fn a_combo_is_said_by_name_and_every_name_fits_a_set_in_every_language() {
    // In the middle of one, each trick's name, and what they come to; a little after it's over, how it ended; at his spot, nothing.
    let mid = first(FROM, |f| f.said.ended.is_none() && f.said.combo.len() >= 3);
    let said = line(&frame_at(mid, &Ask::default()).said);
    assert!(said.names.len() >= 3 && said.names.iter().all(|n| !n.name.is_empty()) && said.points > 0 && said.ages.len() == said.names.len());
    assert!(said.landed.is_none() && said.bailed.is_none());
    let over = first(mid, |f| f.said.ended.is_some());
    let said = line(&frame_at(over, &Ask::default()).said);
    assert!(said.landed.is_some() != said.bailed.is_some());
    assert!(line(&frame_at(at_home(over), &Ask::default()).said).names.is_empty());
    // A name's a line of a 64 by 48 set at the most, in the TVs' letters: fifteen of them, with a pixel's margin each side.
    for language in 0..crate::lang::LANGUAGES.len() {
        for trick in tricks::Trick::ALL {
            let name = tricks::name_in(trick, language);
            assert!(name.chars().count() <= 15 && look::fits(name), "{}: {name:?}", crate::lang::LANGUAGES[language].code);
        }
        for id in [crate::lang::ptv::HUD_BAIL, crate::lang::ptv::HUD_SESSION, crate::lang::ptv::HUD_BANKED] {
            assert!(id.of(language).chars().count() <= 15 && look::fits(id.of(language)));
        }
    }
}

/// "WAVE BACK" is for the station going over the house of whoever's watching: not for the same wave at a flush.
#[test]
fn hes_waving_at_the_station_only_while_its_going_over() {
    // Here and there in his rounds, asked once he's been seen without: he may be away, or have his hands full.
    let waves = |ask: fn(i64) -> Ask| {
        (0..6).map(|n| FROM + n * 21_000).any(|from| {
            Moment::live(from - 100, Ask::default(), None, None);
            (from..from + 15_000).step_by(100).any(|ms| Moment::live(ms, ask(from), None, None).waving())
        })
    };
    assert!(waves(|at| Ask { over: Some(at), ..Ask::default() }));
    assert!(!waves(|at| Ask { flush: Some(at), ..Ask::default() }));
}

/// What he makes counts up, and a flush banks it and begins another.
#[test]
fn a_flush_banks_the_session() {
    let made = first(FROM, |f| f.said.total > 0);
    let at = |ms: i64, flush: Option<i64>| Moment::live(ms, Ask { flush, ..Ask::default() }, flush, None);
    let m = at(made, None);
    assert!(m.score > 0 && m.banked.is_none());
    let flushed = at(made + 50, Some(made + 50));
    assert_eq!((flushed.score, flushed.banked), (0, Some((m.score, made + 50))));
    assert_eq!(at(made + 100, Some(made + 50)).banked, Some((m.score, made + 50)));
}

// --- For looking at it --------------------------------------------------------------------------------------------------------------

fn out_dir() -> Option<PathBuf> {
    std::env::var_os("PMS_SKATE_OUT").map(PathBuf::from)
}

fn write_png(path: &std::path::Path, w: usize, h: usize, rgb: &[u8]) {
    let file = std::fs::File::create(path).unwrap();
    let mut e = png::Encoder::new(file, w as u32, h as u32);
    e.set_color(png::ColorType::Rgb);
    e.write_header().unwrap().write_image_data(rgb).unwrap();
}

/// Pictures side by side and row under row, `cols` across, a gap between.
fn sheet(frames: &[Vec<Rgb>], w: usize, h: usize, cols: usize) -> (Vec<u8>, usize, usize) {
    let gap = 4;
    let rows = frames.len().div_ceil(cols);
    let (sw, sh) = (cols * (w + gap) + gap, rows * (h + gap) + gap);
    let mut px = vec![24u8; sw * sh * 3];
    for (n, f) in frames.iter().enumerate() {
        let (ox, oy) = (gap + (n % cols) * (w + gap), gap + (n / cols) * (h + gap));
        for y in 0..h {
            for x in 0..w {
                let at = ((oy + y) * sw + ox + x) * 3;
                px[at..at + 3].copy_from_slice(&f[y * w + x]);
            }
        }
    }
    (px, sw, sh)
}

/// A night, or a day, at the park, near the moment the tests begin from: well after the Sun's down, or when it's highest that month.
pub(super) fn when(night: bool) -> i64 {
    let sun = |t: &i64| super::super::moon::Sky::at(*t as f64 / 1000.0).sun[1];
    let mut hours = (0..30 * 24).map(|h| 1_797_431_290_000i64 + h * 3_600_000);
    if night { hours.find(|t| sun(t) < -0.08) } else { hours.max_by(|a, b| sun(a).total_cmp(&sun(b))) }.expect("a night or a day")
}

/// The main program as its feed has it, a picture after another, for looking at: raw RGB, 640 by 480, onto `PMS_SKATE_OUT`/film.rgb,
/// `PMS_SKATE_SECS` of it (ten) from `PMS_SKATE_FROM` seconds after the round begins, `PMS_SKATE_FPS` a second (sixty), lit by
/// global illumination at night (or by day: `PMS_SKATE_DAY`), seen as `PMS_SKATE_CAM` says (`chase`, `filmer`, `orbit`, `home`, or
/// the park's own choice), or from where `PMS_SKATE_VIEW` says, held (`ex,ey,ez,lx,ly,lz,fov`: the eye, what it looks at, the field
/// of view); `PMS_SKATE_GO`, the clock his mood and what he's to answer are read from: `lost`, `went`, `mug`.
/// With `PMS_SKATE_TRIP`, from when a school trip sets off instead.
/// Drawn on this PC's graphics card, or with `PMS_SKATE_SLOW` by solid.
/// `PMS_SKATE_OUT=... cargo test --release -p pms --lib skate_film -- --ignored --nocapture`.
#[test]
#[ignore = "writes a film somewhere to look at"]
fn skate_film() {
    use std::io::Write as _;
    let Some(out) = out_dir() else { return };
    let number = |name: &str, or: f64| std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(or);
    let (from, secs, fps) = (number("PMS_SKATE_FROM", 0.0), number("PMS_SKATE_SECS", 10.0), number("PMS_SKATE_FPS", 60.0));
    let began = (FROM.div_euclid(165_000) + number("PMS_SKATE_ROUND", 0.0) as i64) * 165_000 + (from * 1000.0) as i64;
    let began = if std::env::var_os("PMS_SKATE_TRIP").is_some() { super::trip::next(FROM) + (from * 1000.0) as i64 } else { began };
    let held = match std::env::var("PMS_SKATE_CAM").as_deref() {
        Ok("chase") => Some(cam::Shoot::Chase),
        Ok("filmer") => Some(cam::Shoot::Filmer),
        Ok("orbit") => Some(cam::Shoot::Orbit),
        Ok("home") => Some(cam::Shoot::Home),
        _ => None,
    };
    let view = std::env::var("PMS_SKATE_VIEW").ok().map(|v| {
        let n: Vec<f32> = v.split(',').map(|x| x.trim().parse().expect("a number")).collect();
        cam::View { shoot: cam::Shoot::Orbit, eye: [n[0], n[1], n[2]], look: [n[3], n[4], n[5]], fov: n[6], roll: 0.0, fish: 0.0 }
    });
    let go = std::env::var("PMS_SKATE_GO").unwrap_or_default();
    let ask = Ask {
        mood: match go.as_str() {
            "lost" => Mood::Lost,
            "mug" => Mood::Distilling,
            _ => Mood::Fine,
        },
        went: (go == "went").then_some(began),
        over: (go == "over").then_some(began),
        ..Ask::default()
    };
    let night = std::env::var_os("PMS_SKATE_DAY").is_none();
    let sky = when(night);
    // Begun before it's told of anything.
    frame_at(began - 500, &Ask::default());
    gi::tests::trying(true);
    let title = super::super::feed::TITLE;
    let stats = look::Stats { waste: Some(81), drink: Some(67), processor: Some((super::super::DISTILLING, look::Span::Hours(5))), signal: Some(true), flush: Some(look::Flush::Ago(look::Span::Hours(3))), miles: None, clock: Some(16 * 60 + 40), spot: None };
    let sc = Sc::new(640, 480);
    let mut film = std::io::BufWriter::new(std::fs::File::create(out.join("film.rgb")).unwrap());
    let surface = std::env::var_os("PMS_SKATE_SLOW").is_none().then(|| pms_draw::straight::hardware().ok()).flatten();
    let mut gpu = surface.map(|d| Box::new(super::super::gpu::renderer_on(d)));
    super::super::earth::at(sky, || {
        gi::tests::install(gi::tests::baked(&super::super::moon::light_at(sky)).1);
        for k in 0..(secs * fps) as i64 {
            let ms = began + (k as f64 * 1000.0 / fps) as i64;
            let scene = Scene { skate: Moment { ms, live: true, ..Moment::live(ms, ask, None, None) }, onair: Some(look::OnAir { words: "LIVE".into(), tone: look::Tone::Live, dot: true }), stats: stats.clone(), ..look::tests::live(42.0) };
            let drawn = || {
                let mut px = vec![0u8; 640 * 480 * 4];
                match (held, view) {
                    (None, None) => look::draw_within(&mut Canvas { w: 640, h: 480, px: &mut px }, &scene, (title.x, title.y, title.w, title.h)),
                    _ => {
                        let mut shot = Shot::of(frame_at(ms, &ask), ms);
                        shot.view = match (held, view) {
                            (_, Some(v)) => v,
                            (Some(shoot), None) => cam::View::held(&shot.park, shoot, shot.t, tip_now()),
                            (None, None) => unreachable!(),
                        };
                        for (to, c) in px.as_chunks_mut::<4>().0.iter_mut().zip(&draw(&sc, &shot).px) {
                            *to = [c[2], c[1], c[0], 255];
                        }
                    }
                }
                px
            };
            let px = super::super::gpu::drawing_with(&mut gpu, || super::super::fine::drawing(Some((85, 48)), || super::super::bumps::graphics_within(80, drawn)));
            for p in px.as_chunks::<4>().0 {
                film.write_all(&[p[2], p[1], p[0]]).unwrap();
            }
        }
    });
    gi::tests::trying(false);
}

/// Him close to, from beside him (his front; or his back, `PMS_SKATE_SIDE=-1`; or behind him, `0`), a picture every `1 / PMS_SKATE_FPS`
/// seconds (15), 32 of them from `PMS_SKATE_FROM` seconds into a round (`PMS_SKATE_ROUND`), into `PMS_SKATE_OUT` as `close.png`, by
/// day: for looking at how he moves.
#[test]
#[ignore = "writes pictures somewhere to look at"]
fn close_ups() {
    let Some(out) = out_dir() else { return };
    let number = |name: &str, or: f64| std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(or);
    let began = (FROM.div_euclid(165_000) + number("PMS_SKATE_ROUND", 0.0) as i64) * 165_000 + (number("PMS_SKATE_FROM", 30.0) * 1000.0) as i64;
    let (fps, side) = (number("PMS_SKATE_FPS", 15.0), number("PMS_SKATE_SIDE", 1.0) as f32);
    let sky = when(false);
    let sc = Sc::new(240, 240);
    let ask = Ask::default();
    gi::tests::trying(true);
    let surface = pms_draw::straight::hardware().ok();
    let mut gpu = surface.map(|d| Box::new(super::super::gpu::renderer_on(d)));
    let pics = super::super::earth::at(sky, || {
        gi::tests::install(gi::tests::baked(&super::super::moon::light_at(sky)).1);
        let mid = |ms: i64| pms_skate::world::mid(&frame_at(ms, &ask).people[0]);
        (0..32)
            .map(|k| {
                let ms = began + (f64::from(k) * 1000.0 / fps) as i64;
                let (a, b, m) = (mid(ms - 100), mid(ms + 100), mid(ms));
                let d = [b[0] - a[0], 0.0, b[2] - a[2]];
                let far = d[0].hypot(d[2]).max(1e-3);
                let d = d.map(|x| x / far);
                let mut shot = Shot::of(frame_at(ms, &ask), ms);
                let front = shot.park.people[0].at.z;
                let mut beside = [-d[2], 0.0, d[0]];
                if beside[0] * front[0] + beside[2] * front[2] > 0.0 {
                    beside = beside.map(|x| -x);
                }
                let from = if side == 0.0 { d.map(|x| -x) } else { beside.map(|x| x * side) };
                let look = [m[0], m[1] - 0.15, m[2]];
                shot.view = cam::View { shoot: cam::Shoot::Orbit, eye: [look[0] + from[0] * 3.4, look[1] + 0.5, look[2] + from[2] * 3.4], look, roll: 0.0, fov: 34.0, fish: 0.0 };
                super::super::gpu::drawing_with(&mut gpu, || super::super::fine::drawing(Some((85, 48)), || draw(&sc, &shot).px))
            })
            .collect::<Vec<_>>()
    });
    gi::tests::trying(false);
    let (px, w, h) = sheet(&pics, 240, 240, 8);
    write_png(&out.join("close.png"), w, h, &px);
}

/// The park from wherever `PMS_SKATE_VIEWS` says, 640 by 480 and lit by a bake, into `PMS_SKATE_OUT` as `view-<name>-<when>.png`. Views, `;`
/// between them: `name=ex,ey,ez,lx,ly,lz,fov[,secs]` (the eye, what it looks at, the field of view, seconds on from the tests' moment);
/// `name=home`, the home shot; `name=up9`, the look up at an eclipse, 9 s into it; `name=trip99`, a school trip, 99 s in; `name=new2`, as the third thing that's sold is shown to its buyer. `PMS_SKATE_WHEN`: `night`, `day` or `both`; or
/// `PMS_SKATE_AT`: `name=ms since 1970`, `,` between them. `PMS_BOUGHT`: with everything that's sold. `PMS_SKATE_CARD`: drawn by the graphics
/// card, as the pop-out's is.
#[test]
#[ignore = "draws what it's asked to, for looking at"]
fn views() {
    let Some(out) = out_dir() else { return };
    let Ok(views) = std::env::var("PMS_SKATE_VIEWS") else { return };
    if std::env::var_os("PMS_BOUGHT").is_some() {
        let long = |ms: i64| pms_screen::now_ms() as i64 - ms;
        crate::shop::stocked(crate::shop::Stock { has: u32::MAX, out: 0, when: [long(60_000), long(9 * 47 * 60_000), 0, 0, 0] });
    }
    let whens = std::env::var("PMS_SKATE_WHEN").unwrap_or_else(|_| "night,day".into());
    let ats: Vec<(String, i64)> = match std::env::var("PMS_SKATE_AT") {
        Ok(v) => v.split(',').map(|a| a.split_once('=').expect("name=ms")).map(|(n, t)| (n.to_string(), t.parse().expect("ms"))).collect(),
        Err(_) => [("night", true), ("day", false)].into_iter().filter(|(n, _)| whens.contains(n)).map(|(n, w)| (n.to_string(), self::when(w))).collect(),
    };
    for (name, when) in ats {
        let sky = super::super::moon::Sky::at(when as f64 / 1000.0);
        let way = |v: V3| (v[1].asin().to_degrees(), v[0].atan2(v[2]).to_degrees());
        println!("{name}: Earth {:.1?} (up, round), {:.2} full; the Sun {:.1?}", way(sky.earth), sky.full, way(sky.sun));
        gi::tests::trying(true);
        super::super::earth::at(when, || {
            gi::tests::install(gi::tests::baked(&super::super::moon::light_at(when)).1);
            for v in views.split(';').filter(|v| !v.trim().is_empty()) {
                let (label, spec) = v.split_once('=').expect("name=spec");
                // `home`: the home shot, with him at his spot.
                let new: Option<usize> = spec.strip_prefix("new").and_then(|n| n.parse().ok());
                let trip: Option<f32> = spec.strip_prefix("trip").and_then(|n| n.parse().ok());
                let up: Option<f32> = spec.strip_prefix("up").and_then(|n| n.parse().ok());
                let n: Vec<f32> = if spec == "home" || new.is_some() || up.is_some() || trip.is_some() { vec![0.0; 7] } else { spec.split(',').map(|x| x.trim().parse().expect("a number")).collect() };
                let ms = if spec == "home" { at_home(FROM) } else { FROM + n.get(7).map_or(0, |m| (*m * 1000.0) as i64) };
                let ms = trip.map_or(ms, |t| super::trip::next(FROM) + (t * 1000.0) as i64);
                let mut shot = playing(ms);
                shot.view = if spec == "home" { cam::View::home(tip_now()) } else { cam::View { shoot: cam::Shoot::Orbit, eye: [n[0], n[1], n[2]], look: [n[3], n[4], n[5]], fov: n[6], roll: 0.0, fish: 0.0 } };
                if let Some(into) = up {
                    shot.view = cam::View::eclipse(sky.earth, into);
                }
                if let Some(view) = trip.and_then(|_| super::trip::watching(ms, mid(&shot.park.people[0]))) {
                    shot.view = view;
                }
                if let Some(n) = new {
                    shot.view = super::bought::opening(super::bought::PLACES[n].0, 0.0);
                }
                forget();
                let mut gpu = std::env::var_os("PMS_SKATE_CARD").and_then(|_| pms_draw::straight::hardware().ok()).map(|w| Box::new(super::super::gpu::renderer_on(w)));
                let px = if gpu.is_some() { super::super::gpu::drawing_with(&mut gpu, || picture(&shot, 640, 480, true)) } else { picture(&shot, 640, 480, true) };
                write_png(&out.join(format!("view-{}-{name}.png", label.trim())), 640, 480, &px.concat());
            }
        });
        gi::tests::trying(false);
    }
}

/// A picture `w` by `h` of `shot`: a set's (`fine` false), or the feed's, before the signal.
fn picture(shot: &Shot, w: usize, h: usize, fine: bool) -> Vec<Rgb> {
    let sc = Sc::new(w, h);
    if fine { super::super::fine::drawing(Some((85, 48)), || super::super::bumps::graphics_within(80, || draw(&sc, shot).px)) } else { draw(&sc, shot).px }
}

/// What the main program costs a set: two minutes of his skating, its pictures stepped as a set's are (iss/mod.rs's `SKATE_STEPS`),
/// at 100% and 200%, his picture and its HUD as `paint` makes it: this thread's cycles for each, and what the game itself is of
/// them. `cargo test --release -p pms --lib skate_set_costs -- --ignored --nocapture --test-threads=1`.
#[test]
#[ignore = "measures"]
fn skate_set_costs() {
    use super::super::gpu::cycles;
    let from = FROM.div_euclid(165_000) * 165_000;
    frame_at(from, &Ask::default());
    let c0 = cycles();
    for k in 0..120 * 60 {
        frame_at(from + k * 1000 / 60, &Ask::default());
    }
    println!("the game: {:.2} M cycles a second of it", (cycles() - c0) as f64 / 120.0 / 1e6);
    for (w, h) in [(64usize, 48usize), (128, 96)] {
        let mut px = vec![0u8; w * h * 4];
        let (mut worst, mut pictures) = (0u64, 0u64);
        let c0 = cycles();
        for k in (0..120 * 60).step_by(4) {
            let ms = from + 165_000 + k * 1000 / 60;
            let c = cycles();
            paint(&mut Canvas { w, h, px: &mut px }, &Scene { skate: Moment { ms, live: true, ..Moment::default() }, ..look::tests::live(42.0) }, None);
            worst = worst.max(cycles() - c);
            pictures += 1;
        }
        println!("{w} by {h}: {:.2} M cycles a picture, the game's steps in them; the worst {:.1} M", (cycles() - c0) as f64 / pictures as f64 / 1e6, worst as f64 / 1e6);
        let spent = SPENT.take().map(|c| (c as f64 / pictures as f64 / 1e4).round() / 100.0);
        println!("of them, his 3D picture {:.2}, the HUD {:.2}, onto the canvas {:.2}", spent[0], spent[1], spent[2]);
    }
}

/// What the card's picture costs as its feeder draws it (feed.rs), on this PC's graphics card through a surface made for the
/// test as the feed's is, and where its cycles go: the main program, a moment each sixtieth for ten seconds (his 3D; the HUD
/// and the canvas; the package, the bug and the rest of the feeder's work); and a bump the same way, with its own picture and
/// the bug's laying apart, since a bump on the feed has cost several times what its 3D does.
/// `cargo test --release -p pms --lib skate_feed_costs -- --ignored --nocapture --test-threads=1`.
#[test]
#[ignore = "measures"]
fn skate_feed_costs() {
    use super::super::feed::{Feeder, Moment as Fed, tests_dues, tests_recipe};
    use super::super::gpu::cycles;
    use super::super::Bump as _;
    let surface = pms_draw::straight::Straight::new(720, 480).map_err(|e| println!("no surface: {e}")).ok();
    // `PMS_SOLID=cpu` has it drawn as a PC with no graphics card would.
    let hardware = surface.as_ref().and_then(|_| pms_draw::straight::held()).filter(|_| !pms_draw::gpu::forced_cpu());
    println!("graphics card: {}", if hardware.is_some() { "this PC's" } else { "none: solid draws it" });
    pms_draw::gpu::give(hardware.clone());
    let mut f = Feeder::new();
    if hardware.is_some() {
        assert!(f.warm(), "the graphics card's ready");
    }
    let from = FROM;
    let scene = |i: i64| Scene { skate: Moment { ms: from - 3000 + i * 1000 / 60, score: 12_400, ..Moment::default() }, onair: Some(look::OnAir { words: "LIVE".into(), tone: look::Tone::Live, dot: true }), ..look::tests::live(42.0) };
    let n = if hardware.is_some() { 600 } else { 40 };
    for i in 0..5 {
        f.draw(&Fed::Main(Box::new(scene(i - 5)), 0));
    }
    SPENT.set([0; 3]);
    let (c0, began) = (cycles(), std::time::Instant::now());
    let mut worst = 0u64;
    for i in 0..n {
        let c = cycles();
        f.draw(&Fed::Main(Box::new(scene(i)), 0));
        worst = worst.max(cycles() - c);
    }
    let (all, [his, hud, canvas]) = (cycles() - c0, SPENT.get());
    let m = |c: u64| c as f64 / n as f64 / 1e6;
    println!("the main program on the feed: {:.2} M cycles a picture (his 3D {:.2}, the HUD {:.2}, onto the canvas {:.2}, the package, the bug and the rest {:.2}), worst {:.2} M, {:.2} ms a picture by the clock, over {n} pictures", m(all), m(his), m(hud), m(canvas), m(all - his - hud - canvas), worst as f64 / 1e6, began.elapsed().as_secs_f64() * 1000.0 / n as f64);
    // A bump: its feeder's whole picture, a fifteenth of a second apart as it plays; then its own picture alone, and the bug's
    // laying alone.
    let now = super::super::Now { online: true, ..super::super::Now::default() };
    for due in tests_dues().into_iter().take(2) {
        let recipe = std::sync::Arc::new(tests_recipe(due, &now));
        for i in 0..3 {
            f.draw(&Fed::Bump { serial: 7, recipe: recipe.clone(), ms: i * 67, set: (85, 48) });
        }
        let c0 = cycles();
        let drawn = (3..75).filter(|i| f.draw(&Fed::Bump { serial: 7, recipe: recipe.clone(), ms: *i as i64 * 67, set: (85, 48) }).is_some()).count().max(1);
        println!("a bump on the feed ({}): {:.2} M cycles a picture, over {drawn} pictures after its first three", due.name(), (cycles() - c0) as f64 / drawn as f64 / 1e6);
    }
    // The same bump on a feeder that's just been made, as the feed's own test has it (gpu.rs's `what_ptv_costs_the_feed`): each
    // of its first pictures, and the rest, to see whether what a bump costs there is its first pictures' or every picture's.
    for due in tests_dues().into_iter().take(2) {
        let recipe = std::sync::Arc::new(tests_recipe(due, &now));
        let mut fresh = Feeder::new();
        if hardware.is_some() {
            assert!(fresh.warm(), "the graphics card's ready");
        }
        let each: Vec<u64> = (0..75)
            .map(|i| {
                let c = cycles();
                fresh.draw(&Fed::Bump { serial: 9, recipe: recipe.clone(), ms: i as i64 * 67, set: (85, 48) });
                cycles() - c
            })
            .collect();
        let first: Vec<String> = each[..6].iter().map(|c| format!("{:.1}", *c as f64 / 1e6)).collect();
        println!("a bump on a feeder just made ({}): its first six pictures {} M cycles, the other 69 {:.2} M each, all 75 {:.2} M each", due.name(), first.join(", "), each[6..].iter().sum::<u64>() as f64 / 69.0 / 1e6, each.iter().sum::<u64>() as f64 / 75.0 / 1e6);
    }
    // The bump as it plays, onto a canvas, without the feeder round it.
    let mut playing = super::super::Playing::new(super::super::bumps::Kind::Squash, 0.42);
    let mut gpu = hardware.clone().map(|d| Box::new(super::super::gpu::renderer_on(d)));
    let mut px = vec![0u8; 640 * 480 * 4];
    let mut play = |gpu: &mut Option<Box<super::super::gpu::Renderer>>, dt: i64| super::super::gpu::drawing_with(gpu, || super::super::fine::drawing(Some((85, 48)), || super::super::bumps::graphics_within(80, || playing.frame(dt, &mut Canvas { w: 640, h: 480, px: &mut px }))));
    let _ = play(&mut gpu, 0);
    let c0 = cycles();
    let drew = (0..60).filter(|_| play(&mut gpu, 67) == Some(true)).count().max(1);
    println!("that bump played onto a canvas (ident-squash), without the feeder: {:.2} M cycles a picture, over {drew}", (cycles() - c0) as f64 / drew as f64 / 1e6);
    let kind = super::super::bumps::Kind::Squash;
    let own = |f: usize| super::super::fine::drawing(Some((85, 48)), || super::super::bumps::graphics_within(80, || super::super::bumps::picture(kind, f, 640, 480, 0.42)));
    let _ = super::super::gpu::drawing_with(&mut gpu, || own(0));
    let c0 = cycles();
    for i in 1..61 {
        let _ = super::super::gpu::drawing_with(&mut gpu, || own(i));
    }
    println!("that bump's own picture (ident-squash), without the feeder: {:.2} M cycles a picture", (cycles() - c0) as f64 / 60.0 / 1e6);
    // The bug, as the feeder lays it over each picture.
    let ((), asked) = super::super::badge::held(|| super::super::fine::drawing(Some((85, 48)), || super::super::bumps::graphics_within(80, || drop(super::super::bumps::picture(kind, 30, 640, 480, 0.42)))));
    if let Some(asked) = asked {
        let mut px = vec![0u8; 640 * 480 * 4];
        let c0 = cycles();
        for _ in 0..60 {
            super::super::badge::lay(&mut Canvas { w: 640, h: 480, px: &mut px }, &asked);
        }
        println!("the bug laid over a picture: {:.2} M cycles a time", (cycles() - c0) as f64 / 60.0 / 1e6);
    }
    pms_draw::gpu::give(None);
    drop(surface);
}

/// A set's pictures of two minutes of it, a picture each `PMS_SKATE_EVERY` seconds (three), six times as big with hard pixels: 64 by 48
/// and 128 by 96, into `PMS_SKATE_OUT` as `set-64.png` and `set-128.png`.
#[test]
#[ignore = "writes pictures somewhere to look at"]
fn skate_on_a_set() {
    let Some(out) = out_dir() else { return };
    let every = std::env::var("PMS_SKATE_EVERY").ok().and_then(|v| v.parse().ok()).unwrap_or(3.0f64);
    for (w, h, big) in [(64usize, 48usize, 6usize), (128, 96, 3)] {
        let pics: Vec<Vec<Rgb>> = (0..20)
            .map(|k| {
                let ms = FROM.div_euclid(165_000) * 165_000 + 20_000 + (f64::from(k) * every * 1000.0) as i64;
                let mut px = vec![0u8; w * h * 4];
                look::draw(&mut Canvas { w, h, px: &mut px }, &Scene { skate: Moment { ms, live: true, ..Moment::default() }, ..look::tests::live(42.0) });
                (0..h * big).flat_map(|y| (0..w * big).map(move |x| (x, y))).map(|(x, y)| { let p = (y / big * w + x / big) * 4; [px[p + 2], px[p + 1], px[p]] }).collect()
            })
            .collect();
        let (px, sw, sh) = sheet(&pics, w * big, h * big, 4);
        write_png(&out.join(format!("set-{w}.png")), sw, sh, &px);
    }
}

/// What PTV's first picture takes, on a set and on the card, in a process that's drawn none of it yet (so run this alone), and each
/// thing it's made of the first time. `PMS_FIRST`: `parts`, `set` or `card`.
/// `PMS_FIRST=card cargo test --release -p pms --lib how_long_the_first_picture_takes -- --ignored --nocapture --test-threads=1`.
#[test]
#[ignore = "measures"]
fn how_long_the_first_picture_takes() {
    use super::super::feed::{Feeder, Moment as Fed};
    let now = || std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64);
    let scene = || Scene { skate: Moment::live(now(), Ask::default(), None, None), ..look::tests::live(42.0) };
    let mut began = std::time::Instant::now();
    let mut lap = |what: &str| {
        println!("{:8.1} ms  {what}", began.elapsed().as_secs_f64() * 1000.0);
        began = std::time::Instant::now();
    };
    match std::env::var("PMS_FIRST").as_deref() {
        Ok("parts") => {
            std::sync::LazyLock::force(&pms_skate::park::PARK);
            lap("the level");
            std::sync::LazyLock::force(&pms_skate::park::GROUND);
            lap("where there's to walk");
            frame_at(now(), &Ask::default());
            lap("the game, from where it begins to now");
            std::sync::LazyLock::force(&park::PARK);
            lap("the park's faces");
            std::sync::LazyLock::force(&city::CITY);
            lap("the city's");
            std::sync::LazyLock::force(&city::MOSAICS);
            lap("its screens' pictures");
            gi::size();
            lap("what's to light of it");
            let mut px = vec![0u8; 64 * 48 * 4];
            let s = scene();
            lap("a moment of it");
            paint(&mut Canvas { w: 64, h: 48, px: &mut px }, &s, None);
            lap("his picture, 64 by 48");
            look::draw(&mut Canvas { w: 64, h: 48, px: &mut px }, &s);
            lap("the channel's, over it");
        }
        Ok("set") => {
            for (w, h) in [(64usize, 48usize), (64, 48), (64, 48), (128, 96), (128, 96)] {
                let mut px = vec![0u8; w * h * 4];
                look::draw(&mut Canvas { w, h, px: &mut px }, &scene());
                lap(&format!("a set's picture, {w} by {h}"));
            }
        }
        _ => {
            let surface = pms_draw::straight::Straight::new(720, 480).map_err(|e| println!("no surface: {e}")).ok();
            let hardware = surface.as_ref().and_then(|_| pms_draw::straight::held());
            pms_draw::gpu::give(hardware.clone());
            lap("a surface, as the card's window has");
            std::sync::LazyLock::force(&pms_skate::park::GROUND);
            std::sync::LazyLock::force(&park::PARK);
            std::sync::LazyLock::force(&city::CITY);
            std::sync::LazyLock::force(&city::MOSAICS);
            frame_at(now(), &Ask::default());
            lap("the park, made ready (making.rs, on a thread of its own)");
            let mut f = Feeder::new();
            lap("the feeder");
            for _ in 0..3 {
                f.draw(&Fed::Main(Box::new(scene()), 0));
                lap("the card's picture");
            }
            if hardware.is_some() {
                f.warm();
                lap("the rest of its shaders' compiling, waited for");
                for _ in 0..3 {
                    f.draw(&Fed::Main(Box::new(scene()), 0));
                    lap("the card's picture, on the graphics card");
                }
            }
            pms_draw::gpu::give(None);
        }
    }
}

/// PTV's first moments: the park being made ready, and its light's meter over it, on the card and on sets (four times as big), into
/// `PMS_SKATE_OUT` as `first-card.png`, `first-64.png` and `first-128.png`.
#[test]
#[ignore = "writes pictures somewhere to look at"]
fn ptv_first_moments() {
    use super::super::feed::{Feeder, Moment as Fed};
    let Some(out) = out_dir() else { return };
    let ms = FROM.div_euclid(165_000) * 165_000 + 41_000;
    let made = |done: u8| Scene { making: Some(look::Making { done, step: i64::from(done) }), ..look::tests::live(42.0) };
    let lit = |done: u8, at: gi::At| Scene {
        skate: Moment { ms: ms + i64::from(done) * 40, live: true, ..Moment::default() },
        working: Some((done, at, if done < 50 { gi::Device::Card } else { gi::Device::Processor(1, 4) })),
        onair: Some(look::OnAir { words: "LIVE".into(), tone: look::Tone::Live, dot: true }),
        stats: look::Stats { waste: Some(81), drink: Some(67), processor: None, signal: Some(true), flush: None, miles: None, clock: Some(925), spot: None },
        ..look::tests::live(57.0)
    };
    let scenes = [made(0), made(55), made(90), lit(4, gi::At::Ready), lit(38, gi::At::Bounce(1)), lit(100, gi::At::Done)];
    let hardware = pms_draw::straight::hardware().ok();
    pms_draw::gpu::give(hardware.clone());
    let mut f = Feeder::new();
    if hardware.is_some() {
        f.warm();
    }
    let rgb = |px: &[u8]| px.as_chunks::<4>().0.iter().map(|p| [p[2], p[1], p[0]]).collect::<Vec<Rgb>>();
    let cards: Vec<Vec<Rgb>> = scenes.iter().map(|s| { f.draw(&Fed::Main(Box::new(s.clone()), 0)); rgb(f.pixels()) }).collect();
    pms_draw::gpu::give(None);
    let (px, w, h) = sheet(&cards, 640, 480, 3);
    write_png(&out.join("first-card.png"), w, h, &px);
    for (w, h, big) in [(64usize, 48usize, 4usize), (128, 96, 2)] {
        let sets: Vec<Vec<Rgb>> = scenes.iter().map(|s| {
            let mut px = vec![0u8; w * h * 4];
            look::draw(&mut Canvas { w, h, px: &mut px }, s);
            let small = rgb(&px);
            (0..h * big).flat_map(|y| (0..w * big).map(move |x| (x, y))).map(|(x, y)| small[y / big * w + x / big]).collect()
        }).collect();
        let (px, sw, sh) = sheet(&sets, w * big, h * big, 3);
        write_png(&out.join(format!("first-{w}.png")), sw, sh, &px);
    }
}
