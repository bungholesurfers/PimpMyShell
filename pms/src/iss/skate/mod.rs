//! PTV's main program: the astronaut's a skater, in a skate park on the Moon, in 3D as the bumps are (solid.rs on the sets, the
//! graphics card on the feed, the same steps), in the manner of the skate games of the early 2000s: the timing and the poses are
//! theirs to remember, every key and every shape here is our own. Most of the time he's at his spot by the flag, on his board or
//! beside it, idling or doing something on the spot; now and then he skates a line through the park and back, the camera locked
//! to him, so that he stays put on the screen and the park goes by. The tank's number, which the flag used to say, is his HUD's.
//!
//! - rig.rs: him and his board, jointed, and a pose as a row of numbers; what he holds, and what the day has him wear.
//! - moves.rs: what he does, keyed and eased, on a skate game's clock; tricks.rs: what each trick's called and worth.
//! - park.rs: the park, and the lines through it; flag.rs: the flag (WORM, in red, on white).
//! - hud.rs: the tank's number and its sight glass, the trick's name as he does it, the session's score.
//! - Here: what's on when (`round`, `dealt`: dealt by hashes of the clock, never a random number, so that a set and its feed, and
//!   any two sets, show the same moment; in a mood, what the station's doing: `Mood`), a moment's picture (`draw`), and the
//!   channel's (`paint`: look.rs's `Scene` carries his `Moment`, so whatever draws a scene again draws him the same).
//!
//! A set steps his picture as often as he moves (iss/mod.rs's `SKATE_STEPS`), and holds it while nobody's there; where solid
//! draws it and the camera's at his spot, the park's a plate, drawn once in a while, and only he's drawn each time (`Plate`). The
//! card draws the moments between the set's steps on its own clock (`on_the_card`), on the graphics card.

mod brands;
mod cam;
mod city;
pub(super) mod control;
mod crew;
mod dress;
mod filmer;
pub(super) mod flag;
#[cfg(test)]
mod gif;
pub(crate) mod gi;
mod hud;
mod lamps;
mod lines;
mod moves;
mod outskirts;
mod park;
mod rig;
mod life;
mod shops;
mod street;
mod traffic;
mod tricks;

/// The tank alone, its number and its sight glass, as a graphic for another picture's own use: the news's box over the shoulder,
/// a crystal ball. On `c`, in the middle of it, over whatever's there, as big as fits; in the TVs' letters on a set, the card's
/// own on the card.
pub(super) fn gauge(c: &mut crate::tv::Canvas, s: &look::Scene) {
    let mut rows = Rows { px: c.px.as_chunks::<4>().0.iter().map(|p| [p[2], p[1], p[0]]).collect(), w: c.w as i64, h: c.h as i64 };
    hud::gauge(&mut rows, (0, 0, c.w as i64, c.h as i64), s, s.skate.ms);
    for (px, col) in c.px.as_chunks_mut::<4>().0.iter_mut().zip(&rows.px) {
        *px = [col[2], col[1], col[0], 255];
    }
}

/// The flag's cloth, where the graphics card's twins are listed (gpu.rs): `skate::worm`.
pub(super) use flag::worm;

use std::cell::{Cell, RefCell};
use std::f32::consts::{PI, TAU};

use super::bumps::{Paint, Rows, Sc, halved};
use super::look::{self, Scene};
use super::solid::{Cam, Ctx, Frame, Mesh, Rgb, V3, all, color, cube, dot, noise};
use crate::tv::Canvas;
use moves::{Clip, GRAVITY, Kind, MOVES, Stance, When};
use rig::{Pose, Rig, ch};

/// The camera, from his spot: where it is, what it looks at, and how much it takes in. Locked to him, it's as far from wherever
/// he is. He's six tenths of the way across its picture: clear of the card's bug in the bottom right, his board held beside him
/// too, with the flag and the tank's number in what's left of it.
const EYE: V3 = [0.78, 1.3, -7.0];
const LOOK: V3 = [-0.47, 1.12, 0.0];
const FOV: f32 = 27.0;
/// Which way Earth is from the park, low over its far side: the park's on the Moon, at a place where Earth stays there (moon.rs),
/// as big as it is from there, and the Sun and the stars where they are over it this minute.
pub(crate) const EARTH: V3 = [-0.075, 0.143, 1.0];
/// The Sun's size in the sky, radians from its middle to its edge.
const SUN_BIG: f32 = 0.004_65;
/// The Sun's disc's color (and what the flare looks for, to see how much of it's drawn: `flare::shown`).
const SUN_DISC: Rgb = [255, 252, 240];

/// How far across the Sun's disc is from its middle, in the pixels of a picture whose camera has `big_f` (`Cam::big_f`): as big
/// as it is, but where that's two pixels or more, three at the least, so that the flare can see how much of it's drawn once the
/// picture's halved (`flare::shown`); a set's, a pixel or less, as it is.
fn sun_disc(big_f: f32) -> f32 {
    let r = SUN_BIG * big_f;
    if r >= 2.0 { r.max(3.0) } else { r }
}
const DUST: Rgb = [190, 190, 198];
/// How much of the light is everywhere.
const AMBIENT: f32 = 0.55;

/// Space over the park through `cam`: the stars, and Earth as it is from the Moon then (moon.rs).
fn space(cam: &Cam, sky: &super::moon::Sky) -> Paint {
    Paint::Sky { cam: *cam, earth: Some(sky.globe), fine: super::fine::fine(), stars: false }
}

/// Which way the light that casts the shadows comes from: the Sun's, or Earth's while it's the stronger.
fn shadow_way(light: &super::moon::Light) -> V3 {
    if light.sun.1 >= light.earth.1 { light.sun.0 } else { light.earth.0 }
}

/// What of the main program's picture is the skater's (look.rs's `Scene` carries it, so that whatever draws a scene again, the
/// feed, a frozen picture under WE'LL BE RIGHT BACK, draws the same): the moment, and what's happened that he answers.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Moment {
    /// When, in ms since 1970, as the set last stepped it.
    pub ms: i64,
    /// Whether it's moving (somebody's there to see it): a feed then moves between the set's steps, on its own clock.
    pub live: bool,
    /// When the tank last went up, and when it was last flushed, if lately: he answers each at his next rest.
    pub rise: Option<i64>,
    pub flush: Option<i64>,
    /// When the tank last went up, if it's within `WENT_KNOWN`: he goes to the restroom for it (`restroom`), which takes longer
    /// than `rise` is kept.
    pub went: Option<i64>,
    /// The session's score, flush to flush; and what the last flush banked, and when.
    pub score: i64,
    pub banked: Option<(i64, i64)>,
    /// What the day has him wear, as it has the bug: a Santa hat in December, an orange board at Halloween.
    pub season: Option<look::Season>,
    /// When nothing had played on the set for eight minutes, if that's lately: he taps his board, once.
    pub bored: Option<i64>,
    /// Without his HUD: frozen under WE'LL BE RIGHT BACK, whose words are set where the tank's number, the score and the trick are.
    pub bare: bool,
}

/// What he's in, which the dealing goes by.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) enum Mood {
    #[default]
    Fine,
    /// The urine processor's distilling: now and then, a mug of it.
    Distilling,
    /// The tank's nearly full, and so's he.
    Bursting,
    /// The signal's lost: no tricks, he stands with the board and tries for reception.
    Lost,
}

impl Mood {
    pub(crate) fn of(s: &Scene) -> Mood {
        if s.lost {
            Mood::Lost
        } else if s.full {
            Mood::Bursting
        } else if s.bubbles {
            Mood::Distilling
        } else {
            Mood::Fine
        }
    }
}

/// A moment of it: his pose, where the camera's locked, the dust in the air (each puff: how old, where, how much), and what's in
/// the sky.
pub(super) struct Shot {
    pose: Pose,
    focus: V3,
    puffs: Vec<(f32, V3, f32)>,
    /// Whether his shadow's on the Moon's flat under him (not on a ramp).
    shadow: bool,
    /// Seconds, for what only drifts: the flag's cloth.
    t: f32,
    /// The ISS going over: how far across (look.rs's `PASS_STEPS`).
    pass: Option<u8>,
    /// The mystery ship: which of its steps (look.rs's `UFO_STEPS`).
    ship: Option<u8>,
    /// How he's dressed for the day.
    dress: rig::Dress,
    /// His balance, if he's balancing (moves.rs's `Clip::balance`): for the HUD's meter.
    balance: Option<(f32, f32, moves::Tips)>,
    /// How he's riding, if it's the other way than his own: for the HUD's stance word.
    ridden: Option<hud::Ridden>,
    /// The camera (cam.rs): home unless a take's dealt another.
    view: cam::View,
    /// Where he is and how he's going (park.rs's `Motion`): his wheels' place, his way's heading, his velocity. For a camera that
    /// follows him to read; none does yet.
    #[allow(dead_code)]
    motion: park::Motion,
    /// How far into being run into he is (moves.rs's `knocked`), while he is: whoever ran into him is drawn with him (street.rs's
    /// `collider`).
    knock: Option<f32>,
    /// When he's being run into, in this round and the next, on the hour's clock: the riders near him wait at their ends then.
    calm: [Option<(f32, f32)>; 2],
    /// How much he's just landed something, 0 to 1: who's watching him cheers.
    cheer: f32,
    /// In a line, the filmer following him (filmer.rs), and their camera, how far into the line: drawn but when it's their camera
    /// that's on.
    filmed: Option<(street::Body, V3, V3)>,
}

/// The home shot's camera on a picture of `sc`'s size, locked at `focus` (cam.rs's `View::home`), for the tests.
#[cfg(test)]
fn camera(sc: &Sc, focus: V3) -> Cam {
    cam::View::home(focus).cam(sc)
}

/// A puff of dust `age` seconds old at `at`: each grain up and out on its own arc and back down, with no air to hang in.
fn dust(fr: &mut Frame, cam: &Cam, age: f32, at: V3, much: f32) {
    let grains = 7 + (16.0 * much) as i64;
    let seed = (at[0] * 31.0) as i64;
    for i in 0..grains {
        let h = |k: i64| noise(&[i, k, seed]) as f32 / 255.0;
        let (a, out, up) = (h(1) * TAU, 0.4 + 1.0 * h(2), (0.45 + 0.8 * h(3)) * (0.6 + 0.4 * much.min(1.5)));
        let life = 2.0 * up / GRAVITY;
        if age >= life {
            continue;
        }
        let p = [at[0] + a.cos() * out * age, at[1] + up * age - 0.5 * GRAVITY * age * age, at[2] + a.sin() * out * age * 0.5];
        fr.blob(cam, p, 0.06 * (0.6 + 0.8 * h(4)) * (1.0 - 0.6 * age / life), DUST);
    }
}

/// The mystery ship (Space Invaders' saucer, ours, in boxes) at a step of its visit, as look.rs's `UFO_STEPS` has them: in from
/// the right, over the flag, its beam on, a drop of something going up it, the beam off, and out to the left.
fn ship(step: u8, out: &mut Mesh) -> Option<V3> {
    const HULL: Rgb = [176, 180, 196];
    const HULL_DARK: Rgb = [104, 108, 124];
    const DOME: Rgb = [150, 226, 240];
    const LIGHT: Rgb = [255, 56, 56];
    const BEAM: Rgb = [255, 236, 120];
    // Over the flag's middle, a little nearer us than its cloth, so that its beam and what goes up it are in front of it; in from
    // the picture's right edge, and out past its left.
    let over = [flag::POLE_AT[0] - 0.75, 3.05, flag::POLE_AT[2] - 0.3];
    let x = match step {
        0..=5 => over[0] + 3.75 * (1.0 - f32::from(step) / 6.0),
        6..=10 => over[0],
        11..=16 => over[0] - 4.2 * f32::from(step - 10) / 6.0,
        _ => return None,
    };
    let at = [x, over[1], over[2]];
    out.extend(cube([x - 1.0, at[1] - 0.12, at[2] - 0.6], [x + 1.0, at[1] + 0.1, at[2] + 0.6], all(color(HULL)), false));
    out.extend(cube([x - 0.6, at[1] - 0.22, at[2] - 0.4], [x + 0.6, at[1] - 0.12, at[2] + 0.4], all(color(HULL_DARK)), false));
    out.extend(cube([x - 0.42, at[1] + 0.1, at[2] - 0.3], [x + 0.42, at[1] + 0.42, at[2] + 0.3], all(color(DOME)), false));
    for k in [-0.75f32, 0.0, 0.75] {
        out.extend(cube([x + k - 0.07, at[1] - 0.06, at[2] - 0.63], [x + k + 0.07, at[1] + 0.04, at[2] - 0.6], all(color(LIGHT).unlit()), false));
    }
    if (6..10).contains(&step) {
        out.extend(cube([x - 0.16, 0.0, at[2] - 0.02], [x + 0.16, at[1] - 0.22, at[2] + 0.02], all(color(BEAM).unlit()), false));
    }
    // The sample, going up.
    (7..10).contains(&step).then(|| [x, 0.6 + f32::from(step - 7) * 1.15, at[2] - 0.05])
}

/// The park without him, drawn once and kept while the camera's at his spot (as P&D's studio keeps its set): its colors and how far
/// each pixel is, at the size it's drawn.
struct Plate {
    /// What it was drawn for: the picture's size, the feed's or a set's, the moment's step, the light, and the global
    /// illumination's bake (0, none).
    key: (usize, usize, bool, i64, u64, u32),
    c: Vec<Rgb>,
    z: Vec<f32>,
}

/// How long a plate's kept before it's drawn again, in seconds, on a set and on the card: Earth has turned by then (four degrees a
/// minute under the station), and the flag's cloth has moved on. A set's Earth is a dozen pixels across, and eight seconds of its
/// turning a thirtieth of one; the card's is ten times that, a third of a pixel. The card has a plate only where there's no
/// graphics card to draw him, and there a plate's a tenth of a second's work (two of his pictures late): no oftener than a set's.
const PLATE_S: [f32; 2] = [8.0, 8.0];

thread_local! {
    static PLATE: RefCell<Option<Plate>> = const { RefCell::new(None) };
}

#[cfg(test)]
thread_local! {
    /// A test has the park drawn whole each time, no plate kept.
    static UNPLATED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn unplated() -> bool {
    #[cfg(test)]
    return UNPLATED.get();
    #[cfg(not(test))]
    false
}

/// What's kept on this thread goes: a set's that's off the channel, a feed's that's closed.
pub(super) fn forget() {
    PLATE.set(None);
    hud::forget();
}

/// The picture of `shot`, on a screen `sc`.
pub(super) fn draw(sc: &Sc, shot: &Shot) -> Rows {
    let cam = shot.view.cam(sc);
    let home = shot.view.shoot == cam::Shoot::Home;
    let rig = Rig::of(&shot.pose);
    let mut him: Mesh = Vec::new();
    rig.body_dressed(&mut him, shot.dress);
    rig.deck_dressed(&mut him, shot.dress);
    // His shadow on the Moon, under his hips: smaller the higher he is, and none on a ramp. The crew and the traffic move as he
    // does, so they're drawn with him (over the plate, at his spot).
    let hips = rig.pelvis.t;
    if shot.shadow {
        let r = (0.36 - 0.05 * hips[1]).max(0.14);
        park::shadow(hips[0], hips[2], 1.6 * r, 1.1 * r, 0.004, &mut him);
    }
    let seen = |p: V3, r: f32| {
        let q = cam.to(p);
        if q[2] < -r {
            return false;
        }
        // How big the ball is in the picture, from how far its middle moves for its radius each way; and whether that's in it.
        let (w, h) = cam.size();
        let mid = cam.screen(p);
        let big = [[r, 0.0, 0.0], [0.0, r, 0.0], [0.0, 0.0, r]].iter().map(|d| { let e = cam.screen(super::solid::add(p, *d)); (e[0] - mid[0]).hypot(e[1] - mid[1]) }).fold(0.0f32, f32::max);
        q[2] < r * 2.0 || (mid[0] > -big && mid[0] < w + big && mid[1] > -big && mid[1] < h + big)
    };
    crew::crew(shot.t, &seen, &mut him);
    // The sky over the park this minute, and its light (moon.rs): the Sun's by day, Earth's by night; or the fake Sun's, of the
    // card's DEBOOG keys.
    let unix_ms = super::moon::sky_ms(super::earth::when());
    let sky = super::moon::Sky::at(unix_ms as f64 / 1000.0, EARTH);
    let light = super::moon::light_at(unix_ms, EARTH);
    let mut dots = Vec::new();
    traffic::traffic(shot.t, gi::lamps_on(&light), (light.ambient + light.sun.1 * 0.6).min(1.0), shot.view.eye, &seen, &mut him, &mut dots);
    // Who else is in the park (street.rs), whoever's run into him, and the far lights blinking (dress.rs).
    let calm = |a: f32, b: f32| shot.calm.iter().flatten().any(|(c0, c1)| a < c1 + 0.5 && b > c0 - 1.0);
    street::street(shot.t, &calm, shot.cheer, shot.view.eye, &seen, &mut him);
    // Whoever ran into him: while he's down and up again, and on after his own part's done (he's back at his spot before
    // they're out of the picture), as long as their own way out takes, so that nobody's gone from the park in the middle of it.
    let collided = shot.knock.or_else(|| shot.calm.iter().flatten().map(|(c0, _)| (shot.t - c0).rem_euclid(3600.0)).find(|k| *k < moves::COLLIDER.len));
    if let Some(k) = collided {
        street::draw(&street::collider(k), shot.view.eye, &seen, &mut him);
    }
    if let Some((body, lens, his)) = &shot.filmed {
        street::draw(body, shot.view.eye, &seen, &mut him);
        if seen(*lens, 0.3) {
            filmer::camera(*lens, *his, &mut him);
        }
    }
    dress::blinks(shot.t, &seen, &mut him);
    outskirts::moving(shot.t, &seen, &mut him);
    // The city far off past the rim, the other way from Earth (city.rs), where a camera looks that way.
    city::city(shot.t, &seen, &mut him);
    // Global illumination (gi.rs), where it's on: the park lit by its lightmaps, what moves by the probe at his hips.
    let baked = gi::ask(&light, super::gi());
    // His helmet's lamps, in the park's darkest places (lamps.rs): their housings always, lit as far as they're on.
    let helmet = lamps::lamps(&rig, baked.as_deref(), &light);
    lamps::housings(&rig, helmet.map_or(0.0, |l| l.on), &mut him);
    // At his spot, where solid draws it (a set's, and the feed's with no graphics card), the park's a plate, and only he's drawn:
    // unless his lamps are on, and light it.
    let platable = home && shot.focus == [0.0; 3] && !super::gpu::wanted() && !unplated();
    // The lights that move: his helmet's, and on the feed the cars' head and tail lights, from dusk to dawn (traffic.rs's
    // `lights`). On a set they're the lenses alone (a pool of light on the road far off would be a pixel or two there), and on a
    // plate too: they'd have the park drawn whole every frame, for little.
    let mut spots = super::solid::Lamps::default();
    if let Some(h) = &helmet {
        h.spots(&mut spots);
    }
    if super::fine::fine() && gi::lamps_on(&light) && !(platable && helmet.is_none()) {
        traffic::lights(shot.t, shot.view.eye, &mut spots);
    }
    let lamps = (spots.n > 0).then_some(spots);
    let ctx = Ctx { t: shot.t, light: Some(light), probe: baked.as_ref().map(|b| b.probe_at(hips)), lamps, ..Ctx::default() };
    let park_ctx = Ctx { gi: baked.as_ref().map_or(0, |b| b.number), ..ctx };
    let behind = space(&cam, &sky);
    let plated = platable && lamps.is_none();
    let mut fr = if plated {
        let kept = PLATE_S[usize::from(super::fine::fine())];
        let key = (sc.rw, sc.rh, super::fine::fine(), (shot.t / kept).floor() as i64, light.key(), park_ctx.gi);
        let mut fr = PLATE.with_borrow_mut(|plate| {
            if plate.as_ref().is_none_or(|p| p.key != key) {
                let mut bare = sc.frame(behind);
                let mut scene: Mesh = park::PARK.clone();
                flag::flag(key.3 as f32 * kept, &mut scene);
                bare.draw(&scene, &cam, AMBIENT, &Ctx { t: key.3 as f32 * kept, ..park_ctx });
                *plate = Some(Plate { key, c: std::mem::take(&mut bare.c), z: std::mem::take(&mut bare.z) });
            }
            let (c, z) = plate.as_ref().map_or((Vec::new(), Vec::new()), |p| (p.c.clone(), p.z.clone()));
            Frame::of(sc.rw, sc.rh, c, z, vec![0; sc.rw * sc.rh])
        });
        fr.draw(&him, &cam, AMBIENT, &ctx);
        fr
    } else {
        let mut fr = sc.frame(behind);
        let mut scene: Mesh = park::PARK.clone();
        flag::flag(shot.t, &mut scene);
        scene.extend(him);
        // The filmer's shadow and boot, in the filmer's own picture.
        if let Some(f) = &shot.view.filmer {
            cam::filmer(f, shadow_way(&light), &mut scene);
        }
        fr.draw(&scene, &cam, AMBIENT, &park_ctx);
        fr
    };
    if let Some(step) = shot.ship {
        let mut saucer: Mesh = Vec::new();
        let sample = ship(step, &mut saucer);
        fr.draw(&saucer, &cam, 0.7, &ctx);
        if let Some(at) = sample {
            fr.blob(&cam, at, 0.09, [246, 210, 46]);
        }
    }
    for (age, at, much) in &shot.puffs {
        dust(&mut fr, &cam, *age, *at, *much);
    }
    // The cars too far off to make out, high over everything: dots, hidden behind whatever's in front, never less than a pixel and
    // a bit across (or they'd be lost when the picture's halved), as a light far off is seen.
    for (at, r, col) in &dots {
        let z = cam.to(*at)[2];
        fr.blob(&cam, *at, r.max(1.7 * z / cam.big_f), *col);
    }
    // His helmet lamps' beams in the dust, seen.
    if let Some(l) = &helmet {
        fr.effect(l.haze(&cam));
    }
    // The stars, as they are over the Moon this minute (moon.rs's), each a spot far off behind whatever's nearer; and the Sun's
    // disc.
    let (eye, r, u, f, big_f) = cam.basis();
    let (cw, ch) = cam.size();
    for (d, col, size) in sky.stars(unix_ms as f64 / 1000.0) {
        let (x, y, z) = (dot(d, r), dot(d, u), dot(d, f));
        if z <= 0.1 || (x / z * big_f).abs() > cw / 2.0 + 2.0 || (y / z * big_f).abs() > ch / 2.0 + 2.0 {
            continue;
        }
        fr.blob(&cam, std::array::from_fn(|k| eye[k] + d[k] * 9000.0), size * z * 9000.0 / big_f, col);
    }
    if sky.sun[1] > -SUN_BIG {
        fr.sun(&cam, std::array::from_fn(|k| eye[k] + sky.sun[k] * 9000.0), 9000.0 * sun_disc(big_f) / big_f, SUN_DISC);
    }
    // The filmer's lens.
    if shot.view.fish > 0.0 {
        fr.effect(super::solid::Effect::Lens { k: shot.view.fish });
    }
    // The ISS, going over: a light and its arrays, left to right across the top of the sky.
    if let Some(step) = shot.pass {
        let f = f32::from(step) / f32::from(look::PASS_STEPS - 1);
        let (rw, u) = (sc.rw as f32, 2.0 * sc.s);
        let (x, y) = (-3.0 * u + (rw + 6.0 * u) * f, (3.4 - (f * PI).sin() * 1.4) * u);
        for (dx, r, col) in [(-1.7, 0.55, [92, 112, 190]), (1.7, 0.55, [92, 112, 190]), (0.0, 0.75, [255, 255, 255])] {
            fr.disc(x + dx * u, y, r * u, col);
        }
    }
    let mut rows = halved(&fr, sc);
    // And the Sun in the lens, with the sea's glint on Earth: as much as each is up, and isn't behind anything. Where the Sun's in
    // the picture, by how much of its disc got drawn there (each pixel of it hidden by whatever's in front, him, the crew, a car, a
    // tower: `Frame::sun`); and behind the park's own, by the way to it (`cam::clear`), as where it's out of the picture. (Not
    // through the filmer's fisheye, which moves it in the picture.)
    let drawn = if shot.view.fish > 0.0 { None } else { super::flare::shown(&rows, &cam, sky.sun, sun_disc(cam.big_f), SUN_DISC) };
    let much = light.sun.1 * drawn.unwrap_or(1.0).min(cam::clear(eye, sky.sun, SUN_BIG));
    let glint = sky.globe.glint().filter(|(way, _)| cam::first_hit(eye, std::array::from_fn(|k| eye[k] + way[k] * 600.0)).is_none());
    super::flare::flare(&mut rows, &cam, sky.sun, much, glint);
    rows
}

/// A breath: his chest and his shoulders, a little, all the time.
fn breathe(p: &mut Pose, t: f32) {
    let b = (t * TAU / 3.6).sin();
    p.0[ch::CHEST_PITCH] += 0.012 * b;
    p.0[ch::HIP_Y] += 0.003 * b;
    for a in ch::ARM {
        p.0[a + ch::RAISE] += 0.012 * b;
    }
}

/// `clip`, `t` seconds into it, as a picture's moment: its pose, where the camera is, and the dust still in the air.
fn shot_of(clip: &Clip, t: f32, clock: f32) -> Shot {
    let mut pose = clip.pose(t);
    breathe(&mut pose, clock);
    let focus = clip.way.map_or([0.0; 3], |w| w.focus(t));
    let puffs = clip
        .puffs
        .iter()
        .filter(|p| (0.0..2.5).contains(&(t - p.t)))
        .map(|p| {
            let then = clip.pose(p.t);
            (t - p.t, [then.0[ch::ROOT_X] + p.x, then.0[ch::ROOT_Y].max(0.0) + 0.03, then.0[ch::ROOT_Z]], p.much)
        })
        .collect();
    Shot { pose, focus, puffs, shadow: clip.way.is_none_or(|w| w.on_flat(t)), t: clock, pass: None, ship: None, dress: rig::Dress::default(), balance: clip.balance(t), ridden: ridden(clip, t), view: cam::View::home(focus), motion: clip.way.map_or(park::Motion { at: [pose.0[ch::ROOT_X], pose.0[ch::ROOT_Y], pose.0[ch::ROOT_Z]], ..park::Motion::default() }, |w| w.motion(t)), knock: (clip.name == "knocked").then_some(t), calm: [None; 2], cheer: clip.landed.map_or(0.0, |l| moves::within(t - l, 0.15, 2.0, 0.3)), filmed: None }
}

/// How he's riding `t` seconds into `clip`, on a line, if it's not the way he rides: rolling tail first is switch on the other
/// line, which he rides out that way, and fakie on the first.
fn ridden(clip: &Clip, t: f32) -> Option<hud::Ridden> {
    clip.way?;
    let dt = 0.05;
    let (a, b) = (Rig::of(&clip.pose(t)), Rig::of(&clip.pose((t + dt).min(clip.len))));
    let (here, there) = (a.board.pt([0.0, 0.0, 0.0]), b.board.pt([0.0, 0.0, 0.0]));
    let (nose, tail) = (a.board.pt([0.5, 0.0, 0.0]), a.board.pt([-0.5, 0.0, 0.0]));
    let go = [there[0] - here[0], there[2] - here[2]];
    let way = [nose[0] - tail[0], nose[2] - tail[2]];
    let fast = go[0].hypot(go[1]) / dt > 1.2;
    (fast && go[0] * way[0] + go[1] * way[1] < 0.0).then_some(if clip.name == "line-2" { hud::Ridden::Switch } else { hud::Ridden::Fakie })
}

/// Where the top of him is on a picture of `sc`'s size, as the camera has it, in its pixels (across, down): the highest of his helmet,
/// his boots and his board (not his hands, which go up and down), over the middle of his helmet and hips. For what the HUD puts over his head.
fn over_him(sc: &Sc, shot: &Shot) -> Option<hud::Him> {
    // As the shot's camera has it, through its lens (cam.rs's `View::screen`), in the picture's own pixels.
    let rig = Rig::of(&shot.pose);
    let tops = [rig.head.pt([0.0, 0.42, 0.0]), rig.legs[0].3, rig.legs[1].3, rig.board.pt([0.5, 0.0, 0.0]), rig.board.pt([-0.5, 0.0, 0.0]), rig.pelvis.t];
    let on = |p: V3| shot.view.screen(sc, p);
    let (head, hips) = (on(rig.head.pt([0.0, 0.2, 0.0]))?, on(rig.pelvis.t)?);
    // And for his left side, what's widest of him: his hands and elbows, his shoulders and pack, his helmet's sides.
    let sides = [rig.arms[0].2, rig.arms[1].2, rig.arms[0].1.t, rig.arms[1].1.t, rig.chest.pt([0.3, 0.2, 0.25]), rig.chest.pt([-0.3, 0.2, 0.25]), rig.chest.pt([0.3, 0.2, -0.3]), rig.chest.pt([-0.3, 0.2, -0.3]), rig.head.pt([0.25, 0.2, 0.0]), rig.head.pt([-0.25, 0.2, 0.0])];
    let seen: Vec<[f32; 2]> = tops.iter().chain(&sides).filter_map(|p| on(*p)).collect();
    let most = |i: usize, f: fn(f32, f32) -> f32, from: f32| seen.iter().map(|p| p[i]).fold(from, f);
    let (top, foot, left) = (most(1, f32::min, f32::MAX), most(1, f32::max, f32::MIN), most(0, f32::min, f32::MAX));
    // A little left of what's leftmost of him, his limbs being drawn round their bones.
    Some(hud::Him { mid: (head[0] + hips[0]) / 2.0, top, left: left - (foot - top) * 0.05, middle: (top + foot) / 2.0 })
}

// --- What's on when -------------------------------------------------------------------------------------------------------------

/// A round of it: this long, in seconds, dealt whole from its number, and beginning and ending with him on his board, at rest.
const ROUND: f32 = 96.0;

/// What a stretch of a round is: one of the moves, or a rest as long as the stretch (on the board; standing with it).
#[derive(Clone, Copy, PartialEq, Debug)]
enum What {
    Move(usize),
    Rest,
    Hold,
}

/// A stretch of a round: from when, for how long, and what.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Slot {
    from: f32,
    len: f32,
    what: What,
}

/// The moves of a kind that start in a stance and are dealt in a mood, as `MOVES` numbers them.
fn of_kind(kind: Kind, from: Stance, when: When) -> Vec<usize> {
    MOVES.iter().enumerate().filter(|(_, c)| c.kind == kind && c.from == from && c.when == when).map(|(i, _)| i).collect()
}

/// Round `n`, dealt for `mood`: rests between everything; tricks most of all, each before any comes again; now and then off the
/// board and standing with it a while (a look at Earth, the board spun, the time; a mug, while the processor distills), a wacky
/// one (twice as often with the tank nearly full, as a game's special moves with its bar full), a line in every round (every
/// other round two or three back to back) and another when there's time, and once in a while a bail. With the signal lost, no tricks: he's off the board the whole round, trying for reception.
fn round(n: i64, mood: Mood) -> Vec<Slot> {
    let h = |i: i64, k: i64| i64::from(super::hash(&[n, i, k]) % 1000);
    let (tricks, wacky, rests) = (of_kind(Kind::Trick, Stance::OnBoard, When::Any), of_kind(Kind::Wacky, Stance::OnBoard, When::Any), of_kind(Kind::Rest, Stance::OnBoard, When::Any));
    let (lines, bails, holds) = (of_kind(Kind::Line, Stance::OnBoard, When::Any), of_kind(Kind::Bail, Stance::OnBoard, When::Any), of_kind(Kind::Hold, Stance::Holding, When::Any));
    let by_name = |name: &str| MOVES.iter().position(|c| c.name == name).unwrap_or(0);
    let (pick_up, put_down) = (by_name("pick-up"), by_name("put-down"));
    let len_of = |m: usize| MOVES[m].len;
    let mut slots: Vec<Slot> = Vec::new();
    let mut t = 0.0f32;
    // Each stretch begins as the one before left him: on his board, or standing with it.
    let stances = |what: What| match what {
        What::Move(m) => (MOVES[m].from, MOVES[m].to),
        What::Rest => (Stance::OnBoard, Stance::OnBoard),
        What::Hold => (Stance::Holding, Stance::Holding),
    };
    let add = |slots: &mut Vec<Slot>, t: &mut f32, what: What, len: f32| {
        debug_assert!(stances(what).0 == slots.last().map_or(Stance::OnBoard, |s| stances(s.what).1), "{what:?} can't follow what's before it");
        slots.push(Slot { from: *t, len, what });
        *t += len;
    };
    if mood == Mood::Lost {
        // Off the board, and whatever might bring the signal back, round and round, till it's time to get back on.
        let tries: Vec<usize> = of_kind(Kind::Hold, Stance::Holding, When::Lost).into_iter().chain(MOVES.iter().position(|c| c.name == "wrist")).collect();
        add(&mut slots, &mut t, What::Rest, 1.5);
        add(&mut slots, &mut t, What::Move(pick_up), len_of(pick_up));
        let mut i = 0i64;
        loop {
            let pause = 2.0 + 3.0 * h(i, 1) as f32 / 1000.0;
            let m = (!tries.is_empty()).then(|| tries[super::deal_of(tries.len(), n, i, 64)]);
            let long = pause + m.map_or(0.0, len_of);
            if t + long + len_of(put_down) + 2.0 > ROUND {
                break;
            }
            add(&mut slots, &mut t, What::Hold, pause);
            if let Some(m) = m {
                add(&mut slots, &mut t, What::Move(m), len_of(m));
            }
            i += 1;
        }
        let left = ROUND - t - len_of(put_down) - 1.5;
        add(&mut slots, &mut t, What::Hold, left);
        add(&mut slots, &mut t, What::Move(put_down), len_of(put_down));
        add(&mut slots, &mut t, What::Rest, 1.5);
        return slots;
    }
    let brew = of_kind(Kind::Hold, Stance::Holding, When::Distilling);
    // The pogo's a featured trick: dealt besides its turn among the others; and with the special gauge full, its bigger self.
    let (pogo, pee_go) = (MOVES.iter().position(|c| c.name == "pogo"), of_kind(Kind::Wacky, Stance::OnBoard, When::Special));
    let (mut dealt, mut wild, mut i) = (0i64, 0i64, 0i64);
    // A line every round: the park's there to be skated, and the chase and the filmer go with him.
    let lined = !lines.is_empty();
    // One round in three, somebody runs into him while he's at rest (and he's never on a line then: the riders near him wait).
    let knocked = MOVES.iter().position(|c| c.name == "knocked").filter(|_| h(-1, 99) < 333);
    // With the tank nearly full, the wacky ones come twice as often.
    let wacky_from = if mood == Mood::Bursting { 760 } else { 880 };
    let mut was_lit = false;
    loop {
        // A rest first, a second and a half to four.
        let pause = 1.5 + 2.5 * h(i, 1) as f32 / 1000.0;
        let pick = h(i, 2);
        // With the special gauge full, the special ones come instead of most of the tricks; the first thing after it lights always
        // one, as a game's player spends a full bar.
        let lit = special(&slots, t).lit;
        let fresh = lit && !was_lit;
        was_lit = lit;
        let next: Vec<(What, f32)> = if lined && i == 1 {
            // A line every round; every other round a long one: two of the park's lines back to back, or one round in eight all
            // three, through his spot only in passing between them (each ends there as it began), one combo all through.
            let first = super::deal_of(lines.len(), 0, n, 65);
            let count = if h(-2, 98) < 500 { if h(-3, 97) < 250 { lines.len().min(3) } else { lines.len().min(2) } } else { 1 };
            // As many of them as there's room for, never more than `CHAIN` of the round all told (a long one's alone).
            let mut v: Vec<(What, f32)> = Vec::new();
            for m in (0..count).map(|k| lines[(first + k) % lines.len()]) {
                let so_far: f32 = v.iter().map(|(_, l)| l).sum();
                if !v.is_empty() && (t + 4.0 + so_far + len_of(m) + 1.5 > ROUND || so_far + len_of(m) > CHAIN) {
                    break;
                }
                v.push((What::Move(m), len_of(m)));
            }
            v
        } else if lined && i == 3 && !lit {
            // And another a little later, if there's time for it before the round's out and the special ones aren't due (so he's
            // seen skating more, 44 s of a round): another of them than the
            // first, by half the park's lines round.
            let m = lines[(super::deal_of(lines.len(), 0, n, 65) + lines.len() / 2) % lines.len()];
            // Room after it, too: a line often fills the special gauge, and the special ones want time to be dealt in.
            if t + 4.0 + len_of(m) + 22.0 < ROUND { vec![(What::Move(m), len_of(m))] } else { Vec::new() }
        } else if let Some(k) = knocked.filter(|_| i == 2) {
            vec![(What::Move(k), len_of(k))]
        } else if lit && (fresh || (200..560).contains(&pick)) && !wacky.is_empty() {
            // A trick into it, now and then, as a combo; then the pogo's big one, or a wacky one.
            let mut v = Vec::new();
            if h(i, 14) < 400 && !tricks.is_empty() {
                let m = tricks[super::deal_of(tricks.len(), n, dealt, 61)];
                dealt += 1;
                v.push((What::Move(m), len_of(m)));
            }
            let m = match pee_go.first() {
                Some(&m) if h(i, 12) < 450 => m,
                _ => {
                    wild += 1;
                    wacky[super::deal_of(wacky.len(), n.div_euclid(2), wild - 1, 63)]
                }
            };
            v.push((What::Move(m), len_of(m)));
            v
        } else if pick < 520 && !tricks.is_empty() {
            // One, or now and then two to four back to back, no rest between: a combo. One in twelve, it goes wrong, and that's
            // the combo's end.
            let mut v = Vec::new();
            let combo = if h(i, 11) < 330 { 2 + h(i, 13) % 3 } else { 1 };
            for k in 0..combo {
                let m = match pogo {
                    Some(p) if h(i, 40 + k) < 90 => p,
                    _ => {
                        dealt += 1;
                        tricks[super::deal_of(tricks.len(), n, dealt - 1, 61)]
                    }
                };
                if h(i, if k == 0 { 3 } else { 30 + k }) < 83 && !bails.is_empty() {
                    let b = bails[super::deal_of(bails.len(), n, i, 66)];
                    v.push((What::Move(b), len_of(b)));
                    break;
                }
                v.push((What::Move(m), len_of(m)));
            }
            v
        } else if pick < 640 && !rests.is_empty() {
            let m = rests[h(i, 4) as usize % rests.len()];
            vec![(What::Move(m), len_of(m))]
        } else if pick < wacky_from && !holds.is_empty() {
            // Off the board: a while standing with it, one or two things done there, and back on.
            let mut v = vec![(What::Move(pick_up), len_of(pick_up)), (What::Hold, 1.5 + 2.0 * h(i, 5) as f32 / 1000.0)];
            // The mug, while the processor's distilling: the first thing he does there, every other time.
            if mood == Mood::Distilling && !brew.is_empty() && i.rem_euclid(2) == 0 {
                v.push((What::Move(brew[0]), len_of(brew[0])));
                v.push((What::Hold, 1.0 + 2.0 * h(i, 9) as f32 / 1000.0));
            }
            for k in 0..1 + h(i, 6) % 2 {
                let m = holds[super::deal_of(holds.len(), n, i * 2 + k, 62)];
                v.push((What::Move(m), len_of(m)));
                v.push((What::Hold, 1.0 + 2.0 * h(i, 7 + k) as f32 / 1000.0));
            }
            v.push((What::Move(put_down), len_of(put_down)));
            v
        } else if !wacky.is_empty() {
            let m = wacky[super::deal_of(wacky.len(), n.div_euclid(2), wild, 63)];
            wild += 1;
            vec![(What::Move(m), len_of(m))]
        } else {
            Vec::new()
        };
        let long: f32 = next.iter().map(|(_, l)| l).sum();
        if t + pause + long + 1.5 > ROUND {
            break;
        }
        add(&mut slots, &mut t, What::Rest, pause);
        for (what, len) in next {
            add(&mut slots, &mut t, what, len);
        }
        i += 1;
    }
    let left = ROUND - t;
    add(&mut slots, &mut t, What::Rest, left);
    slots
}

/// The special gauge at a moment: how full (0 to 1), and whether it's lit (it filled, and he's on his special run till it's drained
/// or he bails).
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub(super) struct Special {
    pub level: f32,
    pub lit: bool,
}

/// How fast the gauge drains, a part of it a second: lit, as he spends it; and unlit, once he's gone `IDLE` seconds without landing
/// anything.
const LIT_DRAIN: f32 = 1.0 / 24.0;
const IDLE_DRAIN: f32 = 0.035;
const IDLE: f32 = 7.0;
/// What a bail knocks off it.
const KNOCK: f32 = 0.35;

/// How much a move landed fills the gauge: something for landing at all, more for each trick in it and for what it's worth; half that
/// while it's lit, which only keeps it going.
fn gain(clip: &moves::Clip, lit: bool) -> f32 {
    let worth: i64 = clip.calls.iter().map(|c| c.trick.worth(c.until - c.t, lit)).sum();
    let g = 0.1 + 0.035 * clip.calls.len() as f32 + (worth as f32 / 10_000.0).min(0.12);
    if lit { g * 0.5 } else { g }
}

/// The special gauge `into` seconds into a round dealt as `slots`: worked out from what he's landed and lost in it so far, so that every
/// set and the card have the same, and the dealing itself (`round`) can go by it. Empty as each round begins, and drained over its
/// last rest.
fn special(slots: &[Slot], into: f32) -> Special {
    let mut g = Special::default();
    let (mut now, mut last) = (0.0f32, f32::MIN);
    // From `now` to `to`, drained as it is then.
    let drain = |g: &mut Special, now: f32, to: f32, last: f32| {
        if g.lit {
            g.level -= LIT_DRAIN * (to - now).max(0.0);
            if g.level <= 0.0 {
                *g = Special::default();
            }
        } else {
            g.level = (g.level - IDLE_DRAIN * (to - now.max(last + IDLE)).max(0.0)).max(0.0);
        }
    };
    for slot in slots.iter().take_while(|s| s.from <= into) {
        let What::Move(m) = slot.what else { continue };
        let clip = &MOVES[m];
        let lit = g.lit;
        if let Some(at) = clip.landed.map(|at| slot.from + at).filter(|at| *at <= into) {
            drain(&mut g, now, at, last);
            g.level += gain(clip, lit);
            if g.level >= 1.0 {
                (g.level, g.lit) = (1.0, true);
            }
            (now, last) = (at, at);
        } else if let Some(at) = clip.bailed.map(|at| slot.from + at).filter(|at| *at <= into) {
            drain(&mut g, now, at, last);
            g = Special { level: (g.level - KNOCK).max(0.0), lit: false };
            now = at;
        }
    }
    drain(&mut g, now, into, last);
    // His last rest of the round, which only a whole round has: it drains away over it.
    if let Some(end) = slots.last().filter(|s| s.what == What::Rest && s.from + s.len >= ROUND - 1e-3 && s.from <= into && slots.len() > 1) {
        let k = (1.0 - (into - end.from) / end.len.max(1e-3)).clamp(0.0, 1.0);
        g.level *= k;
        g.lit &= g.level > 0.0;
    }
    g
}

/// The combo the stretch `at` of `slots` is in: the moves with tricks in them back to back, no rest between, from the first to short of
/// the last's next. Only `at`, if it's not one.
fn combo(slots: &[Slot], at: usize) -> std::ops::Range<usize> {
    let calls = |j: usize| matches!(slots.get(j).map(|s| s.what), Some(What::Move(m)) if !MOVES[m].calls.is_empty());
    if !calls(at) {
        return at..at + 1;
    }
    let (mut from, mut to) = (at, at + 1);
    while from > 0 && calls(from - 1) {
        from -= 1;
    }
    while calls(to) {
        to += 1;
    }
    from..to
}

/// A round as it was dealt: which, in what mood, and its stretches.
type Dealt = ((i64, Mood), Vec<Slot>);

thread_local! {
    /// The round last dealt on this thread, for the next picture of it.
    static DEALT: RefCell<Option<Dealt>> = const { RefCell::new(None) };
}

/// What `look` makes of the round that's on at `ms` in `mood`, as it's dealt, and of how far into it that is, in seconds.
fn in_round<T>(ms: i64, mood: Mood, look: impl FnOnce(&[Slot], f32) -> T) -> T {
    let round_ms = (ROUND * 1000.0) as i64;
    let (n, into) = (ms.div_euclid(round_ms), ms.rem_euclid(round_ms) as f32 / 1000.0);
    DEALT.with_borrow_mut(|d| {
        if d.as_ref().is_none_or(|(k, _)| *k != (n, mood)) {
            *d = Some(((n, mood), round(n, mood)));
        }
        look(d.as_ref().map_or(&[], |(_, s)| s.as_slice()), into)
    })
}

/// The slot that's on at `ms` in `mood`, and how far into it that is, in seconds; and how far into its round.
fn slot_at(ms: i64, mood: Mood) -> (Slot, f32, f32) {
    in_round(ms, mood, |slots, into| {
        let slot = slots.iter().rev().find(|s| s.from <= into).or(slots.first()).copied().unwrap_or(Slot { from: 0.0, len: ROUND, what: What::Rest });
        (slot, into - slot.from, into)
    })
}

/// Whether he's in a move at `ms` (anything but a rest), or the camera's still coming round to the home shot after one, or he's
/// walking to the restroom or back for the rise at `went` (`Moment::went`): a set steps his picture faster then.
pub(crate) fn busy(ms: i64, mood: Mood, went: Option<i64>) -> bool {
    if control::on() {
        return true;
    }
    let (gone, back, home) = moves::restroom_times();
    if let Some((from, _)) = went.and_then(|w| set_off(w, mood)) {
        let t = (ms - from) as f32 / 1000.0;
        if (0.0..gone).contains(&t) || (back..home).contains(&t) {
            return true;
        }
        if (gone..back).contains(&t) {
            return false;
        }
        // Waiting to go: moving only while the camera comes home.
        let wait = waits_from(from);
        if (wait..from).contains(&ms) {
            return (ms - wait) as f32 / 1000.0 < EASE_HOME;
        }
    }
    let (slot, t, _) = slot_at(ms, mood);
    matches!(slot.what, What::Move(_)) || (t < EASE_HOME && matches!(slot_at(ms - (t * 1000.0) as i64 - 1, mood).0.what, What::Move(_)))
}

/// Whether he's at his mug at `ms` (the move the processor's distilling deals), a second and a half into it and not yet up:
/// FRESH BREW is under him then.
pub(crate) fn brewing(ms: i64, mood: Mood) -> bool {
    let (slot, t, _) = slot_at(ms, mood);
    matches!(slot.what, What::Move(i) if MOVES[i].name == "brew" && t > 1.5 && t < MOVES[i].len - 1.0)
}

/// A rest's clip, `len` long, as the mood has it: on the board, or standing with it.
fn resting(what: What, len: f32, mood: Mood) -> Clip {
    match (what, mood) {
        (What::Hold, Mood::Bursting) => moves::clench(len),
        (What::Hold, _) => moves::hold(len),
        (_, Mood::Bursting) => moves::squirm(len),
        _ => moves::rest(len),
    }
}

/// What the trick line says `into` seconds into a round dealt as `slots`: the names called so far in the combo that's on (each move's
/// with tricks in it, back to back), how long ago each was, what they're worth (a special one twice, with the gauge lit as its move
/// began), and whether the combo's landed, at its last move, or lost.
fn trick_line(slots: &[Slot], into: f32) -> hud::Line {
    let Some(at) = slots.iter().rposition(|s| s.from <= into) else { return hud::Line::default() };
    let run = combo(slots, at);
    let mut line = hud::Line::default();
    for (j, slot) in slots.iter().enumerate().take(at + 1).skip(run.start) {
        let What::Move(m) = slot.what else { continue };
        let (clip, t) = (&MOVES[m], if j == at { into - slot.from } else { MOVES[m].len });
        let lit = special(slots, slot.from).lit;
        for c in clip.calls.iter().filter(|c| c.t <= t) {
            line.names.push(c.trick.name());
            line.ages.push(slot.from + c.t);
            line.points += c.trick.worth(t.min(c.until) - c.t, lit);
        }
        if j == at {
            line.landed = clip.landed.filter(|_| at + 1 == run.end).map(|l| t - l).filter(|age| *age >= 0.0);
            line.bailed = clip.bailed.map(|b| t - b).filter(|age| *age >= 0.0);
            line.crash = Some(t - moves::HIT).filter(|age| clip.name == "knocked" && (0.0..4.0).contains(age));
        }
    }
    for age in &mut line.ages {
        *age = into - *age;
    }
    if line.landed.or(line.bailed).is_some_and(|age| age > hud::STAYS) { hud::Line::default() } else { line }
}

/// How long a rise is kept for going to the restroom over (`Moment::went`), in ms: the rest he goes from may be a round off, and
/// he's a while gone.
pub(crate) const WENT_KNOWN: i64 = 5 * 60 * 1000;

/// How far into a rest he sets off for the restroom: once the camera's home and he's come to a stop, and never on the run-in to a
/// move, for he goes from no rest shorter than this and a second more.
const SETTLE: f32 = EASE_HOME + 0.3;

/// Whether a rise at `rise` (ms since 1970) is answered by a shiver where he stands, in his suit (one in ten, by the rise's own
/// moment, so that every set agrees), rather than by going to the restroom; or by going, if there's no way out of the picture.
fn shivers(rise: i64) -> bool {
    super::hash(&[rise, 77]).is_multiple_of(10) || way_out().is_none()
}

/// Which side of his spot he goes off by, to the restroom: the nearer edge of the home shot (its right: he stands right of the
/// middle) with a clear run from beside his board to past it (`park::clear_run`, half a metre to spare of anything there); the left
/// if only that is; neither, none.
fn way_out() -> Option<f32> {
    static OUT: std::sync::LazyLock<Option<f32>> = std::sync::LazyLock::new(|| {
        let x = moves::RESTROOM_OUT + 0.3;
        [1.0f32, -1.0].into_iter().find(|side| park::clear_run([0.5 * side, 0.0], [x * side, 0.0]))
    });
    *OUT
}

/// Going to the restroom for the rise at `rise`, in `mood`: when he sets off (ms since 1970), `SETTLE` into the first rest after
/// it (its round or the next two: a round has a rest on the board in all but a few); and which side he goes by. A rest's often
/// shorter than that: what the round has after it waits too (`Restroom::Waiting`), he stays at rest and the camera goes on home.
/// None for a rise he shivers at, in a lost signal, or with no rest to go from.
fn set_off(rise: i64, mood: Mood) -> Option<(i64, f32)> {
    if shivers(rise) || mood == Mood::Lost {
        return None;
    }
    let side = way_out()?;
    // Worked out once a rise (and a mood): each round's dealing is kept for the one that's on, and this looks at two.
    type Found = ((i64, Mood), Option<i64>);
    thread_local! {
        static FOUND: Cell<Option<Found>> = const { Cell::new(None) };
    }
    if let Some(((r, md), from)) = FOUND.get()
        && (r, md) == (rise, mood)
    {
        return from.map(|f| (f, side));
    }
    let round_ms = (ROUND * 1000.0) as i64;
    let first = rise.div_euclid(round_ms);
    let from = (first..first + 3).find_map(|n| {
        let start = n * round_ms;
        round(n, mood).iter().filter(|s| s.what == What::Rest).map(|s| start + ((s.from + SETTLE) * 1000.0) as i64).find(|at| *at >= rise)
    });
    FOUND.set(Some(((rise, mood), from)));
    from.map(|f| (f, side))
}

/// He's at the restroom at `ms`, for `m`'s rise: how far into going he is (moves.rs's `restroom`), in seconds, and which side he
/// went by. Or he's past the rest he goes from and not yet off, the move after it held back: how far since that rest began. Or
/// he's back, and the move the round has on began while he was gone: he rests, then, till the round's next rest.
enum Restroom {
    Gone(f32, f32),
    Waiting(f32),
    Back,
}

/// When he begins waiting to go to the restroom for a rise he sets off for at `from`: the rest's start.
fn waits_from(from: i64) -> i64 {
    from - (SETTLE * 1000.0) as i64
}

fn restroom(ms: i64, mood: Mood, m: &Moment) -> Option<Restroom> {
    let (from, side) = set_off(m.went?, mood)?;
    let (_, _, home) = moves::restroom_times();
    let t = (ms - from) as f32 / 1000.0;
    if (0.0..home).contains(&t) {
        return Some(Restroom::Gone(t, side));
    }
    let wait = waits_from(from);
    if (wait..from).contains(&ms) {
        return (slot_at(ms, mood).0.what != What::Rest).then(|| Restroom::Waiting((ms - wait) as f32 / 1000.0));
    }
    // Back: a move, or what's off the board, that began before he was back on it waits for a rest that begins after.
    let back = from + (home * 1000.0) as i64;
    let (slot, _, into) = slot_at(ms, mood);
    let round_from = ms - (into * 1000.0) as i64;
    let rest_from = in_round(ms, mood, |slots, into| slots.iter().rev().find(|s| s.what == What::Rest && s.from <= into).map(|s| round_from + (s.from * 1000.0) as i64));
    (t >= home && slot.what != What::Rest && rest_from.is_none_or(|r| r < back)).then_some(Restroom::Back)
}

/// What's on at `ms` (since 1970) in `mood`, with what's lately happened (`m`'s rise and flush): the moment's picture, and what
/// the HUD's trick line says. A rise and a flush he answers at his first rest on the board that begins after it and is long
/// enough, in the round it came in: a flush with a wave; a rise by going to the restroom (`restroom`), or once in a while with a
/// shiver where he stands.
fn dealt(ms: i64, mood: Mood, m: &Moment) -> (Shot, hud::Line) {
    let (slot, t, into) = slot_at(ms, mood);
    let clock = ms.rem_euclid(3_600_000) as f32 / 1000.0;
    match restroom(ms, mood, m) {
        Some(Restroom::Gone(t, side)) => {
            let mut shot = shot_of(&moves::restroom(side), t, clock);
            shot.calm = calm_at(ms, mood);
            return (shot, hud::Line::default());
        }
        Some(Restroom::Waiting(since)) => {
            // At rest still, the camera on its way home from the move before the rest as it was in the rest.
            let mut shot = shot_of(&resting(What::Rest, ROUND, mood), since, clock);
            let rest = slot_at(ms - (since * 1000.0) as i64 + 1, mood).0;
            if let Some((was, u)) = easing_home(ms, mood, rest, since) {
                shot.view = was.eased_to(shot.view, u);
            }
            shot.calm = calm_at(ms, mood);
            return (shot, hud::Line::default());
        }
        Some(Restroom::Back) => {
            let mut shot = shot_of(&resting(What::Rest, ROUND, mood), t, clock);
            shot.calm = calm_at(ms, mood);
            return (shot, hud::Line::default());
        }
        None => {}
    }
    let round_from = ms - (into * 1000.0) as i64;
    // What he answers: the latest of a flush and a rise he shivers at, if this rest is the first that can take it.
    let answer = [(m.flush, "flush"), (m.rise.filter(|r| shivers(*r)), "shiver"), (m.bored, "impatient")].into_iter().filter_map(|(at, name)| at.zip(moves::named(name))).max_by_key(|(at, _)| *at).filter(|(at, clip)| {
        let since = (*at - round_from) as f32 / 1000.0;
        let first = in_round(ms, mood, |slots, _| slots.iter().find(|s| s.what == What::Rest && s.from >= since && s.len >= clip.len).map(|s| s.from));
        slot.what == What::Rest && mood != Mood::Lost && since > -20.0 && first == Some(slot.from)
    });
    let (mut shot, line) = match (slot.what, answer) {
        (What::Move(i), _) => {
            let mut shot = shot_of(&MOVES[i], t, clock);
            // The camera's takes, dealt from the round and where in it the move begins (cam.rs).
            let round = ms.div_euclid((ROUND * 1000.0) as i64);
            shot.view = cam::view(&MOVES[i], t, super::hash(&[round, (slot.from * 1000.0) as i64, 74]), shot.focus);
            // The filmer, in a line: but not while it's their own camera.
            if MOVES[i].kind == Kind::Line && shot.view.shoot != cam::Shoot::Filmer {
                shot.filmed = Some(filmer::filmed(&MOVES[i], t));
            }
            (shot, in_round(ms, mood, trick_line))
        }
        (_, Some((_, clip))) if t < clip.len => (shot_of(clip, t, clock), hud::Line::default()),
        (what, Some((_, clip))) => (shot_of(&resting(what, slot.len - clip.len, mood), t - clip.len, clock), hud::Line::default()),
        (what, None) => (shot_of(&resting(what, slot.len, mood), t, clock), hud::Line::default()),
    };
    // Into a rest from a move, the camera eases over to the home shot from wherever the move's left it, rather than cutting.
    if let Some((was, u)) = easing_home(ms, mood, slot, t) {
        shot.view = was.eased_to(shot.view, u);
    }
    shot.calm = calm_at(ms, mood);
    waits(&mut shot);
    (shot, line)
}

/// The filmer, where they wait, while they aren't filming a line and it isn't their camera: never gone from the park as he comes
/// to rest (which a camera still coming round to the home shot sees), nor while he's at his spot.
fn waits(shot: &mut Shot) {
    if shot.filmed.is_none() && shot.view.shoot != cam::Shoot::Filmer {
        shot.filmed = Some(filmer::waiting([shot.pose.0[ch::ROOT_X], shot.pose.0[ch::ROOT_Y], shot.pose.0[ch::ROOT_Z]]));
    }
}

/// What Number One's card's keys have done to the shot at `ms` (control.rs): him off on the move he was sent on, if he's in it (and
/// then no combo's line for the HUD); the camera held, or the watcher's own.
fn controlled(ms: i64, mood: Mood, shot: &mut Shot) -> Option<hud::Line> {
    let c = control::now();
    let clock = ms.rem_euclid(3_600_000) as f32 / 1000.0;
    let sent = control::sent(ms);
    if let Some((i, t)) = sent {
        let calm = shot.calm;
        *shot = shot_of(&MOVES[i], t, clock);
        shot.calm = calm;
        shot.view = cam::view(&MOVES[i], t, super::hash(&[i as i64, 75]), shot.focus);
        shot.filmed = (MOVES[i].kind == Kind::Line && shot.view.shoot != cam::Shoot::Filmer).then(|| filmer::filmed(&MOVES[i], t));
    }
    // The move he's in, sent or the round's.
    let on = sent.or_else(|| match slot_at(ms, mood) {
        (Slot { what: What::Move(i), .. }, t, _) => Some((i, t)),
        _ => None,
    });
    let on = on.map(|(i, t)| (&MOVES[i], t));
    shot.view = match c.camera {
        control::Camera::Auto => return sent.map(|_| hud::Line::default()),
        control::Camera::Held(cam::Shoot::Home) => cam::View::home(shot.focus),
        // The park's own cameras held: on a move that has them, or the free one round him at rest.
        control::Camera::Held(shoot) => match on {
            Some((clip, t)) if shoot != cam::Shoot::Chase || clip.way.is_some() => cam::view_as(clip, t, 3, shot.focus, shoot),
            _ => control::free(&c, shot.motion.at),
        },
        control::Camera::Free => control::free(&c, shot.motion.at),
    };
    // The filmer's drawn on a line but while it's their camera that's held; and between lines where they wait, as without the
    // card's keys (`waits`): never gone from the park because a camera's held.
    shot.filmed = match on {
        Some((clip, t)) if clip.kind == Kind::Line && c.camera != control::Camera::Held(cam::Shoot::Filmer) => Some(filmer::filmed(clip, t)),
        _ => None,
    };
    if on.is_none_or(|(clip, _)| clip.kind != Kind::Line) {
        waits(shot);
    }
    sent.map(|_| hud::Line::default())
}

/// The most of a round lines back to back take, all told: the rest's for everything else.
const CHAIN: f32 = 52.0;

/// How long the camera takes to come round to the home shot when he comes to rest.
const EASE_HOME: f32 = 3.2;

/// If he's just come to rest after a move (slot `slot`, `t` into it), the camera the move ended on and how far it's come round to
/// the home shot (0 to 1).
fn easing_home(ms: i64, mood: Mood, slot: Slot, t: f32) -> Option<(cam::View, f32)> {
    if matches!(slot.what, What::Move(_)) || t >= EASE_HOME {
        return None;
    }
    let before = ms - (t * 1000.0) as i64 - 1;
    let (prev, pt, _) = slot_at(before, mood);
    let What::Move(i) = prev.what else { return None };
    let round = before.div_euclid((ROUND * 1000.0) as i64);
    let focus = MOVES[i].way.map_or([0.0; 3], |w| w.focus(pt));
    let was = cam::view(&MOVES[i], pt, super::hash(&[round, (prev.from * 1000.0) as i64, 74]), focus);
    (was.shoot != cam::Shoot::Home || was.eye != cam::View::home(focus).eye).then_some((was, t / EASE_HOME))
}

/// When he's run into (moves.rs's `knocked`) in the round that's on at `ms` and the next, on the hour's clock: from when to when.
fn calm_at(ms: i64, mood: Mood) -> [Option<(f32, f32)>; 2] {
    let round_ms = (ROUND * 1000.0) as i64;
    let n = ms.div_euclid(round_ms);
    [n, n + 1].map(|k| {
        knocked_in(k, mood).map(|(a, b)| {
            let from = (k * round_ms + (a * 1000.0) as i64).rem_euclid(3_600_000) as f32 / 1000.0;
            (from, from + b - a)
        })
    })
}

/// A round, and when in it he's run into, if he is.
type Knock = ((i64, Mood), Option<(f32, f32)>);

thread_local! {
    /// Which rounds he's run into in, and when: worked out once each (a round dealt again only for this).
    static KNOCKS: RefCell<Vec<Knock>> = const { RefCell::new(Vec::new()) };
}

/// When in round `n` (dealt for `mood`) he's run into, if he is: from when to when, in seconds into it.
fn knocked_in(n: i64, mood: Mood) -> Option<(f32, f32)> {
    let find = |slots: &[Slot]| slots.iter().find(|s| matches!(s.what, What::Move(m) if MOVES[m].name == "knocked")).map(|s| (s.from, s.from + s.len));
    if let Some(hit) = DEALT.with_borrow(|d| d.as_ref().filter(|(k, _)| *k == (n, mood)).map(|(_, s)| find(s))) {
        return hit;
    }
    KNOCKS.with_borrow_mut(|known| {
        if let Some((_, hit)) = known.iter().find(|(k, _)| *k == (n, mood)) {
            return *hit;
        }
        let hit = find(&round(n, mood));
        known.push(((n, mood), hit));
        if known.len() > 4 {
            known.remove(0);
        }
        hit
    })
}

/// What's on at `ms` with nothing happening: the moment's picture.
#[cfg(test)]
pub(super) fn playing(ms: i64) -> Shot {
    dealt(ms, Mood::Fine, &Moment::default()).0
}

// --- The session ----------------------------------------------------------------------------------------------------------------

/// The session, flush to flush, as every set has it: which flush began it, up to when it's been counted, its score, and how
/// many times each trick's been landed in it (again is worth three quarters of the last time).
struct Session {
    flush: Option<i64>,
    counted: i64,
    score: i64,
    landed: Vec<(tricks::Trick, u32)>,
    banked: Option<(i64, i64)>,
}

thread_local! {
    /// On the sets' thread, where every set's picture is made, on one clock: so every set has the same session.
    static SESSION: RefCell<Session> = const { RefCell::new(Session { flush: None, counted: 0, score: 0, landed: Vec::new(), banked: None }) };
}

/// The session's score at `ms` (since 1970), counted on from where it was: what he's landed since then, in `mood`, a combo its
/// sum times how many tricks are in it. A flush (`flush`: when the last was) banks it and begins another. Only what somebody
/// could have seen counts: a set that's been resting counts on from now.
pub(crate) fn session(ms: i64, mood: Mood, flush: Option<i64>) -> (i64, Option<(i64, i64)>) {
    SESSION.with_borrow_mut(|s| counted(s, ms, mood, flush))
}

fn counted(s: &mut Session, ms: i64, mood: Mood, flush: Option<i64>) -> (i64, Option<(i64, i64)>) {
    if s.flush != flush {
        if s.flush.is_some() || s.score > 0 {
            s.banked = Some((s.score, ms));
        }
        (s.flush, s.score, s.landed) = (flush, 0, Vec::new());
    }
    // From where it was counted to, if that's lately; a landing's counted as its moment's passed.
    let from = if (0..3000).contains(&(ms - s.counted)) { s.counted } else { ms };
    if ms > from && mood != Mood::Lost {
        // A combo's banked as its last move lands: every trick in it, the sum times how many.
        in_round(ms, mood, |slots, into| {
            let before = into - (ms - from) as f32 / 1000.0;
            for (j, slot) in slots.iter().enumerate() {
                let What::Move(i) = slot.what else { continue };
                let Some(at) = MOVES[i].landed.map(|at| slot.from + at) else { continue };
                let run = combo(slots, j);
                if !(before < at && at <= into && run.end == j + 1) {
                    continue;
                }
                let (mut sum, mut many) = (0i64, 0i64);
                for k in run {
                    let What::Move(m) = slots[k].what else { continue };
                    let lit = special(slots, slots[k].from).lit;
                    for c in &MOVES[m].calls {
                        let times = s.landed.iter().find(|(k, _)| *k == c.trick).map_or(0, |(_, n)| *n);
                        sum += (c.trick.worth(c.until - c.t, lit) as f32 * 0.75f32.powi(times.min(8) as i32)) as i64;
                        many += 1;
                        match s.landed.iter_mut().find(|(k, _)| *k == c.trick) {
                            Some((_, n)) => *n += 1,
                            None => s.landed.push((c.trick, 1)),
                        }
                    }
                }
                s.score += sum * many.max(1);
            }
        });
    }
    s.counted = ms;
    (s.score, s.banked)
}

// --- The channel's picture ------------------------------------------------------------------------------------------------------

thread_local! {
    /// The card's own clock (ms since 1970), while its feed draws: between the set's steps, his picture moves on it.
    static CARD: std::cell::Cell<Option<i64>> = const { std::cell::Cell::new(None) };
}

/// `draw`, as the card has it at `ms` on its own clock.
pub(super) fn on_the_card<T>(ms: i64, draw: impl FnOnce() -> T) -> T {
    let was = CARD.replace(Some(ms));
    let out = draw();
    CARD.set(was);
    out
}

/// The main program's picture of `s` on `c`: the park and him at its moment, the sky's visitors, the HUD (its graphics kept inside
/// `graphics`: left, top, width, height, on the card). Grey with the signal lost. The channel's own graphics go over it after
/// (look.rs's `overlay`).
pub(super) fn paint(c: &mut Canvas, s: &Scene, graphics: Option<(usize, usize, usize, usize)>) {
    let sc = Sc::new(c.w.max(1), c.h.max(1));
    let mood = Mood::of(s);
    // On the card, while it's live, the card's own clock: never behind the set's moment, nor more than a step of the set's ahead.
    let ms = match CARD.get().filter(|_| s.skate.live) {
        Some(card) => card.clamp(s.skate.ms, s.skate.ms + 600),
        None => s.skate.ms,
    };
    // Stopped from Number One's card, its clock where it was stopped (control.rs).
    let ms = control::clock(ms);
    let (mut shot, line) = dealt(ms, mood, &s.skate);
    let shot_line = controlled(ms, mood, &mut shot);
    waits(&mut shot);
    let sent = shot_line.is_some();
    let line = shot_line.unwrap_or(line);
    let gauge = if mood == Mood::Lost { Special::default() } else { in_round(ms, mood, special) };
    (shot.pass, shot.ship) = (s.pass, s.ufo);
    shot.dress = rig::Dress { santa_hat: s.skate.season == Some(look::Season::Santa), pumpkin_board: s.skate.season == Some(look::Season::Pumpkin) };
    // The ISS going over: at rest on his board, he stands as he does to watch the sky (moves.rs's `watch`), and his helmet
    // follows it across.
    if let Some(step) = s.pass
        && matches!(slot_at(ms, mood).0.what, What::Rest)
        && mood != Mood::Lost
    {
        let f = f32::from(step) / f32::from(look::PASS_STEPS - 1);
        let k = (f * 6.0).min(1.0).min((1.0 - f) * 6.0).clamp(0.0, 1.0);
        shot.pose = shot.pose.mix(&moves::watch(4.0).pose(2.0), k);
        shot.pose.0[ch::HEAD_LOOK] += (0.9 - 1.8 * f) * k;
    }
    #[cfg(test)]
    let began = super::gpu::cycles();
    let mut rows = draw(&sc, &shot);
    #[cfg(test)]
    let drawn = super::gpu::cycles();
    if s.lost {
        for p in &mut rows.px {
            let y = ((u32::from(p[0]) * 77 + u32::from(p[1]) * 150 + u32::from(p[2]) * 29) >> 8) as u8;
            *p = [y, y, y];
        }
    }
    // At the restroom, and not sent off on a move from Number One's card: its gauge, at the edge he went by, while he's gone.
    let away = match restroom(ms, mood, &s.skate).filter(|_| !sent) {
        Some(Restroom::Gone(t, side)) => {
            let (gone, back, _) = moves::restroom_times();
            (t >= gone - 0.3 && t < back + 0.3).then_some((side, (t - gone) / moves::RESTROOM_AWAY))
        }
        _ => None,
    };
    let more = hud::More { special: gauge, balance: shot.balance.zip(over_him(&sc, &shot)), ridden: shot.ridden, away };
    hud::draw(&mut rows, &sc, s, &line, &more, graphics, ms);
    #[cfg(test)]
    let said = super::gpu::cycles();
    for (px, col) in c.px.as_chunks_mut::<4>().0.iter_mut().zip(&rows.px) {
        *px = [col[2], col[1], col[0], 255];
    }
    #[cfg(test)]
    SPENT.set({
        let [a, b, c] = SPENT.get();
        [a + drawn - began, b + said - drawn, c + super::gpu::cycles() - said]
    });
}

#[cfg(test)]
thread_local! {
    /// The cycles this thread's spent in `paint` so far: on his 3D picture, on the HUD, and on the canvas after it.
    static SPENT: std::cell::Cell<[u64; 3]> = const { std::cell::Cell::new([0; 3]) };
}

#[cfg(test)]
pub(super) mod tests {
    use super::super::solid::{norm, sub};
    use super::*;

    /// What's on at `ms` with nothing happening: his picture's moment.
    fn on_at(ms: i64) -> Shot {
        playing(ms)
    }
    use std::path::PathBuf;

    fn far(a: V3, b: V3) -> f32 {
        dot(sub(a, b), sub(a, b)).sqrt()
    }

    /// How far apart two poses are, at worst: any of his joints, his hands, his soles, or a corner of the board, in metres.
    fn apart(a: &Pose, b: &Pose) -> f32 {
        let (a, b) = (Rig::of(a), Rig::of(b));
        let pts = |r: &Rig| {
            let mut v = vec![r.pelvis.t, r.chest.pt([0.3, 0.5, 0.2]), r.head.pt([0.2, 0.4, -0.2]), r.arms[0].2, r.arms[1].2, r.legs[0].3, r.legs[1].3, r.legs[0].2.pt([0.1, 0.0, -0.17]), r.legs[1].2.pt([0.1, 0.0, -0.17])];
            v.extend([[0.5, 0.14, 0.13], [-0.5, 0.14, -0.13], [0.24, 0.0, 0.13]].map(|p| r.board.pt(p)));
            v
        };
        pts(&a).iter().zip(pts(&b)).map(|(p, q)| far(*p, q)).fold(0.0, f32::max)
    }

    fn stance(s: Stance) -> Pose {
        match s {
            Stance::OnBoard => moves::ride(),
            Stance::Holding => moves::stand(),
        }
    }

    #[test]
    fn every_move_starts_and_ends_in_its_stance_to_the_millimetre() {
        let mut bad = Vec::new();
        for c in MOVES.iter().chain([&moves::rest(3.0), &moves::hold(3.0)]) {
            let (start, end) = (apart(&c.pose(0.0), &stance(c.from)), apart(&c.pose(c.len), &stance(c.to)));
            if start > 1e-3 || end > 1e-3 {
                bad.push(format!("{}: {start:.4} m from its stance as it starts, {end:.4} as it ends", c.name));
            }
        }
        assert!(bad.is_empty(), "{bad:#?}");
        assert!(MOVES.iter().filter(|c| c.kind == Kind::Trick).count() >= 8 && MOVES.iter().filter(|c| c.kind == Kind::Wacky).count() >= 2);
    }

    /// Every sixtieth of a second of every move, and of the walk to the restroom both ways: no limb of his (thigh, shin, boot,
    /// upper arm, forearm, back, neck) and not his board's deck goes through anything of the park's (a rail as thin as it is
    /// included), but where it meets what it stands or leans on at its very end (a sole on the ground, a hand put down); and for
    /// a moment, two frames at most, less than 3.5 cm (a boot or the board's end dipping as it comes onto or off what it grinds).
    #[test]
    fn no_limb_of_his_and_not_his_board_goes_through_anything() {
        let walks = [moves::restroom(1.0), moves::restroom(-1.0)];
        let mut bad: Vec<String> = Vec::new();
        for c in MOVES.iter().chain(walks.iter()) {
            let mut seen = std::collections::BTreeMap::<&'static str, (usize, f32, String)>::new();
            // How many frames in a row each part's been a little way into something.
            let mut shallow = std::collections::BTreeMap::<&'static str, usize>::new();
            for i in 0..=(c.len * 60.0) as usize {
                let t = i as f32 / 60.0;
                let rig = Rig::of(&c.pose(t));
                let mut parts: Vec<(&'static str, V3, V3)> = vec![("back", rig.pelvis.t, rig.chest.t), ("neck", rig.chest.t, rig.head.t), ("deck", rig.board.pt([-0.36, rig::DECK, 0.0]), rig.board.pt([0.36, rig::DECK, 0.0]))];
                for (thigh, shin, boot, sole) in &rig.legs {
                    parts.extend([("thigh", thigh.t, shin.t), ("shin", shin.t, boot.t), ("boot", boot.t, *sole)]);
                }
                for (upper, fore, hand) in &rig.arms {
                    parts.extend([("upper arm", upper.t, fore.t), ("forearm", fore.t, *hand)]);
                }
                let mut shallow_now = std::collections::BTreeSet::new();
                for (what, a, b) in parts {
                    if let Some(s) = cam::first_hit(a, b)
                        && (0.08..0.92).contains(&s)
                    {
                        // How far it pokes through: the nearer of its ends to the face's plane, the face crossed.
                        let deep = cam::hit_face(a, b).map_or(1.0, |(f, ..)| {
                            let n = norm(super::super::solid::cross(sub(f.pts[1], f.pts[0]), sub(f.pts[2], f.pts[0])));
                            dot(n, sub(a, f.pts[0])).abs().min(dot(n, sub(b, f.pts[0])).abs())
                        });
                        if deep < 0.035 {
                            let run = shallow.entry(what).or_insert(0usize);
                            *run += 1;
                            shallow_now.insert(what);
                            if *run <= 2 {
                                continue;
                            }
                        }
                        let e = seen.entry(what).or_insert((0, t, String::new()));
                        if e.0 == 0 {
                            let face = cam::hit_face(a, b).map_or(String::new(), |(f, lo, hi)| format!(" a face colored {:?}, id {}, from ({:.2}, {:.2}, {:.2}) to ({:.2}, {:.2}, {:.2}), {:?}", f.mat.color, f.id, lo[0], lo[1], lo[2], hi[0], hi[1], hi[2], f.pts));
                            *e = (0, t, format!("({:.2}, {:.2}, {:.2}) to ({:.2}, {:.2}, {:.2}) through{face}", a[0], a[1], a[2], b[0], b[1], b[2]));
                        }
                        e.0 += 1;
                    }
                }
                shallow.retain(|what, _| shallow_now.contains(what));
            }
            for (what, (n, t, at)) in seen {
                bad.push(format!("{}: his {what} through something {n} times, first at {t:.2} s, {at}", c.name));
            }
        }
        assert!(bad.is_empty(), "{} moves:
{}", bad.len(), bad.join("
"));
    }

    /// Every sixtieth of a second of every move: a foot that's on the board is on it (never left behind by a leg too short, never
    /// sliding), and neither the board nor a boot is under the ground.
    #[test]
    fn feet_on_the_board_stay_on_it_and_nothing_goes_under_the_ground() {
        let mut bad = Vec::new();
        for c in MOVES.iter() {
            let steps = (c.len * 60.0) as usize;
            let (mut off_most, mut under, mut sunk) = ((0.0f32, 0.0f32, 0), (0.0f32, 0.0f32), (0.0f32, 0.0f32));
            for i in 0..=steps {
                let t = i as f32 / 60.0;
                let p = c.pose(t);
                let rig = Rig::of(&p);
                for (f, (.., sole)) in rig.legs.iter().enumerate() {
                    if p.0[ch::FOOT[f] + ch::ON] >= 1.0 {
                        let off = far(*sole, rig.board.pt([p.0[ch::FOOT[f] + ch::SLOT], rig::DECK, p.0[ch::FOOT[f] + ch::SLOT_Z]]));
                        if off > off_most.0 {
                            off_most = (off, t, f);
                        }
                    }
                    // On the line's ramp, the ground isn't at 0.
                    if c.way.is_none() && -sole[1] > under.0 {
                        under = (-sole[1], t);
                    }
                }
                if c.way.is_none() && -rig.board_clear() > sunk.0 {
                    sunk = (-rig.board_clear(), t);
                }
            }
            if off_most.0 > 0.02 {
                bad.push(format!("{} at {:.2}: foot {} is {:.3} m off the board", c.name, off_most.1, off_most.2, off_most.0));
            }
            if under.0 > 0.02 {
                bad.push(format!("{} at {:.2}: a foot's {:.3} m under the ground", c.name, under.1, under.0));
            }
            if sunk.0 > 0.03 {
                bad.push(format!("{} at {:.2}: the board's {:.3} m under the ground", c.name, sunk.1, sunk.0));
            }
        }
        assert!(bad.is_empty(), "{bad:#?}");
    }

    /// Nothing jumps: from one sixtieth to the next, no joint of his moves further than a fast move can take it (15 m/s: a
    /// flailing hand's about 8).
    #[test]
    fn nothing_jumps_from_one_picture_to_the_next() {
        let mut bad = Vec::new();
        for c in MOVES.iter() {
            let steps = (c.len * 60.0) as usize;
            let mut worst = (0.0f32, 0.0f32);
            for i in 1..=steps {
                let (t, was) = (i as f32 / 60.0, (i - 1) as f32 / 60.0);
                // On a line, over and above how far the line itself has carried him: that's the park going by, not a jump.
                let (now, then) = (c.pose(t), c.pose(was));
                let carried = (now.0[ch::ROOT_X] - then.0[ch::ROOT_X]).hypot(now.0[ch::ROOT_Y] - then.0[ch::ROOT_Y]).hypot(now.0[ch::ROOT_Z] - then.0[ch::ROOT_Z]);
                let d = apart(&now, &then) - if c.way.is_some() { carried } else { 0.0 };
                if d > worst.0 {
                    worst = (d, t);
                }
            }
            if worst.0 > 0.25 {
                bad.push(format!("{} at {:.2}: something moved {:.2} m in a sixtieth", c.name, worst.1, worst.0));
            }
        }
        assert!(bad.is_empty(), "{bad:#?}");
    }

    #[test]
    fn a_round_is_dealt_the_same_each_time_and_each_stretch_starts_as_the_last_ended() {
        for n in [0i64, 1, 2, 3, 17, 29_442_117] {
            let slots = round(n, Mood::Fine);
            assert_eq!(slots, round(n, Mood::Fine), "the same whenever it's dealt");
            assert!((slots.iter().map(|s| s.len).sum::<f32>() - ROUND).abs() < 1e-2 && slots.len() > 8, "round {n} fills its time");
            let mut at = Stance::OnBoard;
            for s in &slots {
                let (from, to) = match s.what {
                    What::Move(m) => (MOVES[m].from, MOVES[m].to),
                    What::Rest => (Stance::OnBoard, Stance::OnBoard),
                    What::Hold => (Stance::Holding, Stance::Holding),
                };
                assert_eq!(from, at, "round {n}: {s:?}");
                at = to;
                if let What::Move(m) = s.what {
                    assert!((s.len - MOVES[m].len).abs() < 1e-4, "a move has its whole length");
                }
            }
            assert_eq!(at, Stance::OnBoard, "and ends on the board");
        }
        // Most of the time he's on his spot: a line's on in every round, a fifth of it or so, and every other round a long one.
        let on_spot = |ms: i64| on_at(ms).focus[0].abs() < 0.01;
        let all: Vec<bool> = (0..600).map(|i| on_spot(i * 1000)).collect();
        let there = all.iter().filter(|b| **b).count();
        assert!(there > 300 && there < 540, "{there} of 600 seconds at his spot");
    }

    /// Every fifth of a second of forty rounds: no two bodies in the park (his, the crew's, the street riders', who's watching, whoever
    /// runs into him) are ever within a body's width of each other, but where one runs into another as dealt, and both are reacting
    /// then; and the riders on the flat never go through anything that stands there.
    #[test]
    fn no_two_skaters_ever_meet_but_where_one_runs_into_another() {
        let (mut knocks, mut crashes) = (0, 0);
        for i in 0..(40 * 96 * 5) {
            let ms = i64::from(i) * 200;
            let shot = playing(ms);
            let calm = |a: f32, b: f32| shot.calm.iter().flatten().any(|(c0, c1)| a < c1 + 0.5 && b > c0 - 1.0);
            let hit = shot.knock.is_some_and(|k| (moves::HIT - 0.3..moves::HIT + 1.2).contains(&k));
            let mut who: Vec<(V3, String, bool)> = vec![(Rig::of(&shot.pose).pelvis.t, "him".into(), hit)];
            if let Some(k) = shot.knock {
                let c = street::collider(k);
                who.push((c.hips(), "collider".into(), c.hit));
                knocks += usize::from(c.hit);
            }
            for (n, b) in street::bodies(shot.t, &calm, 0.0).iter().enumerate() {
                who.push((b.hips(), format!("street {n}"), b.hit));
                crashes += usize::from(b.hit);
                // On the flat, clear of what stands.
                let root = b.xf.pt([0.0, 0.0, 0.0]);
                // (The funbox's rider, but where they're riding up and down its banks, whose boxes are bigger than they are.)
                let on_box = n == 2 && (root[0] + 7.0).hypot(root[2] - 17.0) < 5.2;
                if b.board.is_some() && root[1] < 0.02 && n < 3 && !on_box {
                    assert!(!park::blocked(root[0], root[2]), "street {n} at {ms} ms in something: {root:?}");
                }
            }
            for (n, h) in crew::hips(shot.t).into_iter().enumerate() {
                who.push((h, format!("crew {n}"), false));
            }
            if let Some((b, ..)) = &shot.filmed {
                who.push((b.hips(), "filmer".into(), false));
            }
            for a in 0..who.len() {
                for b in a + 1..who.len() {
                    let d = far(who[a].0, who[b].0);
                    assert!(d > 0.75 || (who[a].2 && who[b].2), "{} and {} {d} m apart at {ms} ms, at {:?} and {:?} (filmed: {:?})", who[a].1, who[b].1, who[a].0, who[b].0, shot.filmed.as_ref().map(|f| f.1));
                }
            }
        }
        assert!(knocks > 0 && crashes > 0, "nobody ran into anybody: {knocks} {crashes}");
    }

    #[test]
    fn it_draws_at_every_size_and_moves() {
        for (w, h) in [(64usize, 48usize), (85, 48), (128, 96), (3, 2)] {
            let sc = Sc::new(w, h);
            let (a, b) = (draw(&sc, &on_at(5_000)), draw(&sc, &on_at(5_500)));
            assert_eq!(a.px.len(), w * h);
            if w >= 64 {
                assert_ne!(a.px, b.px, "{w}x{h}: half a second on, a different picture");
            }
        }
        // The same moment, the same picture.
        let sc = Sc::new(64, 48);
        assert_eq!(draw(&sc, &on_at(123_456)).px, draw(&sc, &on_at(123_456)).px);
    }

    /// The cameras (cam.rs), every sixtieth of every move that can have one that moves, as the program deals them and with each
    /// all through: never under the ground nor inside a ramp, him in the picture, and nothing jumping from one sixtieth to the next
    /// but at a cut (the eye no further than 0.45 m, which way it looks and its picture's up no more than 9 degrees, its turn 3).
    #[test]
    fn the_camera_never_jumps_nor_goes_under_the_ground_or_inside_a_ramp_and_keeps_him_in() {
        use cam::Shoot;
        let sc = Sc::new(64, 48);
        let mut bad = Vec::new();
        for c in MOVES.iter().filter(|c| matches!(c.kind, Kind::Trick | Kind::Wacky | Kind::Line | Kind::Bail)) {
            let forced: &[Shoot] = if c.kind == Kind::Line { &[Shoot::Chase, Shoot::Filmer] } else { &[Shoot::Filmer, Shoot::Orbit] };
            let ways: Vec<(String, Option<Shoot>, u32)> = (0..4u32).map(|s| (format!("dealt {s}"), None, s)).chain(forced.iter().map(|f| (f.name().to_string(), Some(*f), 3))).collect();
            for (how, shoot, seed) in ways {
                let (mut was, mut out, mut frames): (Option<cam::View>, usize, usize) = (None, 0, 0);
                for i in 0..=(c.len * 60.0) as usize {
                    let t = i as f32 / 60.0;
                    let shot = shot_of(c, t, t);
                    let v = match shoot {
                        Some(s) => cam::view_as(c, t, seed, shot.focus, s),
                        None => cam::view(c, t, seed, shot.focus),
                    };
                    if v.shoot == Shoot::Home {
                        was = None;
                        continue;
                    }
                    if v.eye[1] < 0.2 || cam::inside(v.eye) {
                        bad.push(format!("{} ({how}) at {t:.2}: the {} camera's under the ground or inside something, at {:?}", c.name, v.shoot.name(), v.eye));
                    }
                    frames += 1;
                    let hips = Rig::of(&shot.pose).pelvis.t;
                    if v.screen(&sc, hips).is_none_or(|[x, y]| !(-1.0..65.0).contains(&x) || !(-1.0..49.0).contains(&y)) {
                        out += 1;
                    }
                    if let Some(w) = was.filter(|w| w.take == v.take) {
                        let (d0, d1) = (norm(sub(w.look, w.eye)), norm(sub(v.look, v.eye)));
                        let turned = dot(d0, d1).clamp(-1.0, 1.0).acos();
                        // Its picture's up (riding a vert wall, it rolls round with him) no quicker than which way it looks.
                        let ups = (w.cam(&sc).basis().2, v.cam(&sc).basis().2);
                        let rolled = dot(ups.0, ups.1).clamp(-1.0, 1.0).acos();
                        if far(w.eye, v.eye) > 0.45 || turned > 0.16 || (w.roll - v.roll).abs() > 0.05 || rolled > 0.16 {
                            bad.push(format!("{} ({how}) at {t:.2}: the {} camera jumped: its eye {:.2} m, its look {:.1} degrees, its turn {:.3}, its picture's up {:.1} degrees", c.name, v.shoot.name(), far(w.eye, v.eye), turned.to_degrees(), (w.roll - v.roll).abs(), rolled.to_degrees()));
                        }
                    }
                    was = Some(v);
                }
                if out * 25 > frames.max(1) {
                    bad.push(format!("{} ({how}): his hips out of the picture {out} sixtieths of {frames}", c.name));
                }
            }
        }
        bad.truncate(40);
        assert!(bad.is_empty(), "{bad:#?}");
    }

    /// What a picture costs by each camera (cam.rs), its view worked out with it: every move that can have it, through, on the sets
    /// (solid, the home shot on its plate) and on the feed by the graphics card, in the thread's own cycles.
    /// `cargo test --release -p pms --lib skate_cam_costs -- --ignored --nocapture --test-threads=1`.
    #[test]
    #[ignore = "measures"]
    fn skate_cam_costs() {
        use super::super::gpu::{Renderer, cycles, drawing_with};
        use cam::Shoot;
        let moves = |shoot: Shoot| MOVES.iter().filter(move |c| match shoot {
            Shoot::Home => true,
            Shoot::Chase => c.kind == Kind::Line,
            Shoot::Filmer => matches!(c.kind, Kind::Line | Kind::Trick | Kind::Wacky | Kind::Bail),
            Shoot::Orbit => matches!(c.kind, Kind::Trick | Kind::Wacky),
        });
        let surface = crate::straight::Straight::new(720, 480).map_err(|e| println!("no surface: {e}")).ok();
        let hardware = surface.as_ref().and_then(|_| crate::straight::held());
        let device = hardware.clone().or_else(|| crate::straight::warp().ok());
        println!("graphics card: {}", if hardware.is_some() { "this PC's" } else { "WARP" });
        let mut gpu = device.map(|d| Box::new(Renderer::on(d)));
        if let Some(g) = gpu.as_mut() {
            assert!(g.warm(), "the graphics card's ready");
        }
        for shoot in Shoot::ALL {
            let shot = |c: &Clip, t: f32| {
                let mut s = shot_of(c, t, t);
                if shoot != Shoot::Home {
                    s.view = cam::view_as(c, t, 5, s.focus, shoot);
                }
                s
            };
            for (w, h) in [(64usize, 48usize), (85, 48), (128, 96)] {
                let (mut n, mut spent, mut viewing, mut worst) = (0u64, 0u64, 0u64, 0u64);
                for c in moves(shoot) {
                    let mut t = 0.0;
                    while t < c.len {
                        let c0 = cycles();
                        let s = shot(c, t);
                        let c1 = cycles();
                        let _ = picture(&s, w, h, false);
                        let c2 = cycles();
                        (n, spent, viewing, worst) = (n + 1, spent + c2 - c0, viewing + c1 - c0, worst.max(c2 - c0));
                        t += 1.0 / 15.0;
                    }
                }
                println!("{} on a {w}x{h} set: {:.3} M cycles a picture (the shot and its camera {:.3} M), worst {:.3} M, over {n}", shoot.name(), spent as f64 / n as f64 / 1e6, viewing as f64 / n as f64 / 1e6, worst as f64 / 1e6);
            }
            if gpu.is_some() {
                let (mut n, mut spent) = (0u64, 0u64);
                for c in moves(shoot) {
                    let mut t = 0.0;
                    while t < c.len {
                        let c0 = cycles();
                        let s = shot(c, t);
                        let _ = drawing_with(&mut gpu, || picture(&s, 640, 480, true));
                        (n, spent) = (n + 1, spent + cycles() - c0);
                        t += 0.1;
                    }
                }
                println!("{} on the feed by the graphics card: {:.2} M cycles a picture, over {n}", shoot.name(), spent as f64 / n as f64 / 1e6);
            }
        }
        drop(surface);
    }

    /// How much of the program each camera has: printed. `cargo test -p pms --lib skate_cameras -- --ignored --nocapture`.
    #[test]
    #[ignore = "prints"]
    fn skate_cameras() {
        let mut on = [0usize; 4];
        for s in 0..(4 * 96 * 10) {
            let shot = on_at(1_796_000_000_000 + s * 100);
            on[cam::Shoot::ALL.iter().position(|k| *k == shot.view.shoot).unwrap_or(0)] += 1;
        }
        let all: usize = on.iter().sum();
        for (k, n) in cam::Shoot::ALL.iter().zip(on) {
            println!("{}: {:.1}% of the time", k.name(), n as f64 * 100.0 / all as f64);
        }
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

    /// A moment of each kind of thing he does, and the sky's visitors over two of them.
    fn a_shot_of_each() -> Vec<(String, Shot)> {
        let mut shots: Vec<(String, Shot)> = Vec::new();
        for kind in [Kind::Trick, Kind::Wacky, Kind::Hold, Kind::Bail, Kind::Line] {
            let Some(c) = MOVES.iter().find(|c| c.kind == kind) else { continue };
            for part in [0.3, 0.55, 0.8] {
                shots.push((format!("{} at {part}", c.name), shot_of(c, c.len * part, 7.0)));
            }
        }
        let rest = moves::rest(3.0);
        shots.push(("the ISS going over".into(), Shot { pass: Some(12), ..shot_of(&rest, 1.0, 7.0) }));
        shots.push(("the mystery ship".into(), Shot { ship: Some(8), ..shot_of(&rest, 1.0, 7.0) }));
        shots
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
        if let Ok(warp) = crate::straight::warp() {
            let mut gpu = Some(Box::new(super::super::gpu::Renderer::on(warp)));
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
        let sun = |t: i64| super::super::moon::Sky::at(t as f64 / 1000.0, EARTH).sun[1];
        let from = 1_797_431_290_000i64;
        let night = (0..2000).map(|h| from + h * 3_600_000).find(|t| sun(*t) < -0.3).expect("a night");
        let sc = Sc::new(320, 240);
        let fine = |shot: &Shot| super::super::fine::drawing(Some((85, 48)), || draw(&sc, shot).px);
        let rest = moves::rest(3.0);
        let shots = [("at rest", shot_of(&rest, 1.0, 7.0)), ("in a line", shot_of(&MOVES[MOVES.iter().position(|c| c.kind == Kind::Line).unwrap_or(0)], 2.0, 7.0))];
        gi::tests::trying(true);
        let bad = super::super::earth::at(night, || {
            gi::tests::install(gi::tests::baked(&super::super::moon::light_at(night, EARTH)).1);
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
            if let Ok(warp) = crate::straight::warp() {
                let mut gpu = Some(Box::new(super::super::gpu::Renderer::on(warp)));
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
        let cam = Cam::new(eye, super::super::solid::add(eye, sun), 50.0, sc.rw, sc.rh);
        let drawn = |wall: bool| {
            let mut fr = sc.frame(super::super::bumps::solid([4, 6, 12]));
            if wall {
                let mid = super::super::solid::add(eye, super::super::solid::mul(sun, 30.0));
                let wall = super::super::solid::cube(sub(mid, [6.0, 6.0, 0.5]), super::super::solid::add(mid, [6.0, 6.0, 0.5]), super::super::solid::all(super::super::solid::color([90, 90, 100])), false);
                fr.draw(&wall, &cam, 1.0, &Ctx::default());
            }
            fr.sun(&cam, super::super::solid::add(eye, super::super::solid::mul(sun, 9000.0)), 9000.0 * sun_disc(cam.big_f) / cam.big_f, SUN_DISC);
            let rows = super::super::bumps::halved(&fr, &sc);
            super::super::flare::shown(&rows, &cam, sun, sun_disc(cam.big_f), SUN_DISC)
        };
        assert_eq!(drawn(false), Some(1.0), "the Sun with nothing in front of it");
        assert_eq!(drawn(true), Some(0.0), "the Sun behind a wall");
        if let Ok(warp) = crate::straight::warp() {
            let mut gpu = Some(Box::new(super::super::gpu::Renderer::on(warp)));
            assert_eq!(super::super::gpu::drawing_with(&mut gpu, || drawn(false)), Some(1.0), "on the graphics card, nothing in front");
            assert_eq!(super::super::gpu::drawing_with(&mut gpu, || drawn(true)), Some(0.0), "on the graphics card, behind a wall");
        }
    }

    /// Him in the park's dark at night, his helmet lamps on, as the tests have him: behind his spot facing the back lane, and by the
    /// gap facing its dark (or turned `turn` from there); and a camera behind him.
    pub(super) fn in_the_dark(turn: f32) -> [(&'static str, Shot); 2] {
        let rest = moves::rest(3.0);
        let at = |x: f32, z: f32, yaw: f32, eye: V3, look: V3| {
            let mut shot = shot_of(&rest, 1.0, 7.0);
            shot.pose.0[ch::ROOT_X] += x;
            shot.pose.0[ch::ROOT_Z] += z;
            shot.pose.0[ch::ROOT_HEAD] += yaw + turn;
            shot.view = cam::View { shoot: cam::Shoot::Orbit, eye, look, up: cam::UP, roll: 0.0, fov: 50.0, fish: 0.0, take: 0, filmer: None };
            shot
        };
        [
            ("behind his spot", at(0.0, -13.0, 0.0, [1.6, 2.3, -8.6], [-0.2, 0.4, -19.0])),
            ("by the gap", at(-38.0, 4.0, std::f32::consts::FRAC_PI_2, [-33.0, 2.4, 6.0], [-45.0, 0.3, 3.0])),
        ]
    }

    /// His helmet lamps at night in the park's dark: on, lighting what's ahead of him (many pixels warmer and brighter than with
    /// them off), the graphics card (WARP) drawing it as solid does.
    #[test]
    fn his_helmet_lamps_light_the_dark() {
        let sun = |t: i64| super::super::moon::Sky::at(t as f64 / 1000.0, EARTH).sun[1];
        let from = 1_797_431_290_000i64;
        let night = (0..2000).map(|h| from + h * 3_600_000).find(|t| sun(*t) < -0.3).expect("a night");
        let sc = Sc::new(320, 240);
        let fine = |shot: &Shot| super::super::fine::drawing(Some((85, 48)), || draw(&sc, shot).px);
        gi::tests::trying(true);
        let bad = super::super::earth::at(night, || {
            let light = super::super::moon::light_at(night, EARTH);
            let baked = gi::tests::baked(&light).1;
            let mut bad = Vec::new();
            for (name, shot) in in_the_dark(0.0) {
                let on = lamps::lamps(&Rig::of(&shot.pose), Some(&baked), &light).map_or(0.0, |l| l.on);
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
            if let Ok(warp) = crate::straight::warp() {
                let mut gpu = Some(Box::new(super::super::gpu::Renderer::on(warp)));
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
        let sun = |t: i64| super::super::moon::Sky::at(t as f64 / 1000.0, EARTH).sun[1];
        let from = 1_797_431_290_000i64;
        let night = (0..2000).map(|h| from + h * 3_600_000).find(|t| sun(*t) < -0.3).expect("a night");
        let sc = Sc::new(480, 360);
        gi::tests::trying(true);
        let pics = super::super::earth::at(night, || {
            gi::tests::install(gi::tests::baked(&super::super::moon::light_at(night, EARTH)).1);
            let mut pics = Vec::new();
            for (_, shot) in in_the_dark(0.0) {
                forget();
                pics.push(draw(&sc, &shot).px);
                if let Ok(warp) = crate::straight::warp() {
                    let mut gpu = Some(Box::new(super::super::gpu::Renderer::on(warp)));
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
        let trick = first(0, Mood::Fine, |s, t| matches!(s.what, What::Move(i) if MOVES[i].kind == Kind::Trick) && t > 0.6 && t < 0.7);
        let at = |ms: i64, live: bool| Scene { skate: Moment { ms, live, ..Moment::default() }, ..look::tests::live(42.0) };
        // The same scene is the same picture, whoever draws it; with no card's clock, the set's moment.
        assert_eq!(painted(&at(trick, true)), painted(&at(trick, true)));
        // On the card, while he's live, its own clock: a moment between the set's steps is another picture, and it's that moment's.
        assert_eq!(on_the_card(trick + 50, || painted(&at(trick, true))), painted(&at(trick + 50, false)));
        assert_ne!(on_the_card(trick + 50, || painted(&at(trick, true))), painted(&at(trick, true)));
        // Never behind the set's moment, nor more than six tenths of a second past it; and still, the set's own.
        assert_eq!(on_the_card(trick - 400, || painted(&at(trick, true))), painted(&at(trick, false)));
        assert_eq!(on_the_card(trick + 5_000, || painted(&at(trick, true))), painted(&at(trick + 600, false)));
        assert_eq!(on_the_card(trick + 50, || painted(&at(trick, false))), painted(&at(trick, false)));
    }

    #[test]
    fn the_hud_says_the_tank_as_big_as_the_flag_did_and_fills_its_glass_to_the_level() {
        let rest = first(0, Mood::Fine, |s, t| s.what == What::Rest && t > 0.5);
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
    fn a_trick_is_called_by_name_while_its_done_and_every_name_fits_a_set_in_every_language() {
        // In a trick, after its call: its name's on the line, and worth something; at rest, nothing.
        let mut called = 0;
        for c in MOVES.iter().filter(|c| !c.calls.is_empty()) {
            let at = c.calls[0].t + 0.05;
            let named: Vec<&str> = c.calls.iter().filter(|k| k.t <= at).map(|k| k.trick.name()).collect();
            assert!(!named.is_empty() && named.iter().all(|n| !n.is_empty()), "{}", c.name);
            assert!(c.landed.is_some() != c.bailed.is_some(), "{}: landed, or bailed", c.name);
            assert!(c.calls.iter().all(|k| k.t <= k.until && k.until <= c.len && k.trick.points() > 0), "{}", c.name);
            called += 1;
        }
        assert!(called >= 10, "{called} moves call their tricks");
        assert!(MOVES.iter().filter(|c| matches!(c.kind, Kind::Trick | Kind::Wacky | Kind::Line | Kind::Bail)).all(|c| !c.calls.is_empty()), "every trick's called");
        let rest = first(0, Mood::Fine, |s, t| s.what == What::Rest && t > 0.5);
        assert!(dealt(rest, Mood::Fine, &Moment::default()).1.names.is_empty());
        // A name's a line of a 64 by 48 set at the most, in the TVs' letters: fifteen of them, with a pixel's margin each side.
        for language in 0..crate::lang::LANGUAGES.len() {
            for trick in tricks::Trick::ALL {
                let name = trick.name_in(language);
                assert!(name.chars().count() <= 15 && look::fits(name), "{}: {name:?}", crate::lang::LANGUAGES[language].code);
            }
            for id in [crate::lang::ptv::HUD_BAIL, crate::lang::ptv::HUD_SESSION, crate::lang::ptv::HUD_BANKED] {
                assert!(id.of(language).chars().count() <= 15 && look::fits(id.of(language)));
            }
        }
    }

    #[test]
    fn every_mood_deals_whole_rounds_and_with_the_signal_lost_no_tricks() {
        for mood in [Mood::Fine, Mood::Distilling, Mood::Bursting, Mood::Lost] {
            for n in [0i64, 1, 2, 3, 40, 41] {
                let slots = round(n, mood);
                assert!((slots.iter().map(|s| s.len).sum::<f32>() - ROUND).abs() < 1e-2, "{mood:?} {n}");
                assert!(slots.iter().all(|s| s.len > 0.0), "{mood:?} {n}: no stretch is nothing long");
                let mut at = Stance::OnBoard;
                for s in &slots {
                    let (from, to) = match s.what {
                        What::Move(m) => (MOVES[m].from, MOVES[m].to),
                        What::Rest => (Stance::OnBoard, Stance::OnBoard),
                        What::Hold => (Stance::Holding, Stance::Holding),
                    };
                    assert_eq!(from, at, "{mood:?} {n}: {s:?}");
                    at = to;
                    if let What::Move(m) = s.what {
                        let c = &MOVES[m];
                        assert!(c.when != When::Called, "{}: only when it's asked for", c.name);
                        assert!(c.when != When::Round || c.name == "knocked", "{}: dealt by the round only by name", c.name);
                        assert!(mood != Mood::Lost || !matches!(c.kind, Kind::Trick | Kind::Wacky | Kind::Line | Kind::Bail), "{}: no tricks with the signal lost", c.name);
                        assert!(c.when == When::Any || (c.when == When::Lost) == (mood == Mood::Lost), "{}: in its own mood", c.name);
                    }
                }
                assert_eq!(at, Stance::OnBoard);
            }
        }
    }

    #[test]
    fn he_answers_a_rise_and_a_flush_at_his_next_rest_and_never_in_a_trick() {
        let pose = |ms: i64, m: &Moment| dealt(ms, Mood::Fine, m).0.pose;
        // A rise in the middle of a trick, of the kind he shivers at: nothing of it till the trick's over, and then, at a rest long
        // enough, his answer. And a flush's the same, with its wave.
        let trick = first(0, Mood::Fine, |s, t| matches!(s.what, What::Move(i) if MOVES[i].kind == Kind::Trick) && t > 0.2 && t < 0.3);
        let shivered = (trick..trick + 200_000).find(|r| super::super::hash(&[*r, 77]).is_multiple_of(10)).expect("one in ten");
        let Some(trick) = (shivered..shivered + 600_000).step_by(50).find(|ms| matches!(slot_at(*ms, Mood::Fine), (s, t, _) if matches!(s.what, What::Move(i) if MOVES[i].kind == Kind::Trick) && t > 0.2)) else { return };
        for (m, name) in [(Moment { rise: Some(trick), ..Moment::default() }, "shiver"), (Moment { flush: Some(trick), ..Moment::default() }, "flush")] {
            let Some(clip) = moves::named(name) else { continue };
            if name == "shiver" && !shivers(trick) {
                continue;
            }
            let mut answered = None;
            for ms in (trick..trick + 15_000).step_by(50) {
                let (slot, ..) = slot_at(ms, Mood::Fine);
                if pose(ms, &m) != pose(ms, &Moment::default()) {
                    assert_eq!(slot.what, What::Rest, "{name}: at a rest");
                    assert!(slot.len >= clip.len, "{name}: one long enough");
                    answered.get_or_insert(ms);
                }
            }
            assert!(answered.is_some(), "{name}: within a quarter of a minute");
        }
    }

    /// For looking at: how long after a rise he sets off for the restroom, and how many rises he can't (no rest long enough in
    /// three rounds).
    #[test]
    #[ignore = "prints"]
    fn rests_in_rounds() {
        let mut none = 0;
        let mut waits = Vec::new();
        for k in 0..2000i64 {
            let rise = 1_000_000 + k * 777_777;
            if shivers(rise) {
                continue;
            }
            match set_off(rise, Mood::Fine) {
                Some((f, _)) => waits.push((f - rise) as f32 / 1000.0),
                None => none += 1,
            }
        }
        waits.sort_by(f32::total_cmp);
        println!("no rest to go from in three rounds: {none} of 2000; waits: half under {:.0} s, 99% under {:.0} s, most {:.0} s", waits[waits.len() / 2], waits[waits.len() * 99 / 100], waits[waits.len() - 1]);
    }

    #[test]
    fn a_rise_sends_him_off_to_the_restroom_from_a_rest_and_he_comes_back() {
        let Some(side) = way_out() else { return };
        // Rises one after another through a while, each of the kind he goes for: where he goes from, and all he does.
        let rises: Vec<i64> = (0..60).map(|k| 1_000_000 + k * 777_777).filter(|r| !shivers(*r)).take(12).collect();
        assert!(rises.len() >= 8);
        let (gone, back, home) = moves::restroom_times();
        let edge = moves::RESTROOM_OUT - 0.4;
        for rise in rises {
            let m = Moment { went: Some(rise), ..Moment::default() };
            let (from, s) = set_off(rise, Mood::Fine).expect("a rest to go from, in three rounds");
            assert_eq!(s, side);
            // From a rest, once the camera's home: never in a move, nor on its way in or out. A rest shorter than the camera takes,
            // what's after it waits: at rest all through.
            let wait = waits_from(from);
            let (slot, t, _) = slot_at(wait + 1, Mood::Fine);
            assert!(slot.what == What::Rest && t < 0.01 && from >= rise, "from a rest's start, settled, after the rise");
            assert!(!busy(from - 1, Mood::Fine, Some(rise)), "the camera's home");
            for ms in (wait..from).step_by(50) {
                let (shot, _) = dealt(ms, Mood::Fine, &m);
                assert!(shot.motion.at[0].abs() < 0.05 && shot.motion.at[2].abs() < 0.05, "at rest on his spot at {}", ms - wait);
            }
            // Off: past the picture's edge by when he's gone, and gone all of it; back on his board at its end; the camera home all
            // through; his steps a move's, for a set's steps.
            for k in 0..=((home * 10.0) as i64) {
                let ms = from + k * 100;
                let (shot, _) = dealt(ms, Mood::Fine, &m);
                let x = shot.pose.0[ch::ROOT_X] * side;
                let t = k as f32 / 10.0;
                if (gone..back).contains(&t) {
                    assert!(x > edge, "out of the picture, {t} s in: {x}");
                    assert!(!busy(ms, Mood::Fine, Some(rise)), "while he's gone, a rest's steps");
                } else if t < gone - 0.3 && t > 1.3 || (back + 0.3..home - 1.5).contains(&t) {
                    assert!(busy(ms, Mood::Fine, Some(rise)), "walking, a move's steps: {t} s in");
                }
                assert_eq!(shot.view.shoot, cam::Shoot::Home, "{t} s in");
            }
            let back_on = from + (home * 1000.0) as i64 + 50;
            assert!(dealt(back_on, Mood::Fine, &m).0.pose.0[ch::ROOT_X].abs() < 0.05, "back on his spot");
            // And nothing the round had on while he was gone plays from its middle: he rests till the round's next rest.
            for ms in (back_on..back_on + 60_000).step_by(100) {
                let (slot, t, _) = slot_at(ms, Mood::Fine);
                if let What::Move(_) = slot.what
                    && t > 0.2
                    && !matches!(restroom(ms, Mood::Fine, &m), Some(Restroom::Back))
                {
                    let began = ms - (t * 1000.0) as i64;
                    assert!(began >= back_on - 100 || in_round(began, Mood::Fine, |slots, into| slots.iter().rev().find(|s| s.what == What::Rest && s.from <= into).is_some_and(|s| began - ((into - s.from) * 1000.0) as i64 >= back_on - 100)), "a move begun while he was gone");
                }
            }
        }
    }

    #[test]
    fn a_session_counts_what_he_lands_once_and_a_flush_banks_it() {
        let trick = MOVES.iter().position(|c| c.kind == Kind::Trick && c.landed.is_some() && !c.calls.is_empty());
        let Some(i) = trick else { return };
        // On its own, not in a combo: a combo's banked as its last move lands (`a_combo_is_banked_whole_as_its_last_move_lands`).
        let alone = |ms: i64| in_round(ms, Mood::Fine, |slots, into| slots.iter().rposition(|s| s.from <= into).is_some_and(|j| combo(slots, j).len() == 1));
        let from = first(0, Mood::Fine, |s, t| s.what == What::Move(i) && t < 0.06);
        let from = (from..from + 4_000_000).step_by(50).find(|ms| matches!(slot_at(*ms, Mood::Fine), (s, t, _) if s.what == What::Move(i) && t < 0.06) && alone(*ms)).expect("one on its own");
        let landed = from + (MOVES[i].landed.unwrap_or(0.0) * 1000.0) as i64;
        assert_eq!(session(from, Mood::Fine, Some(7)).0, 0);
        // A step at a time, as a set has it: nothing till it's landed, then its points, once.
        let mut scores = Vec::new();
        for ms in (from..landed + 400).step_by(66) {
            scores.push(session(ms, Mood::Fine, Some(7)).0);
        }
        let worth = *scores.last().unwrap_or(&0);
        assert!(worth > 0 && scores[0] == 0 && scores.windows(2).all(|w| w[0] <= w[1]) && scores.iter().filter(|s| **s == worth).count() >= 2, "{scores:?}");
        // The next flush banks it, and another session begins.
        let (score, banked) = session(landed + 500, Mood::Fine, Some(8));
        assert_eq!((score, banked.map(|b| b.0)), (0, Some(worth)));
    }

    /// Tricks back to back, no rest between, are a combo: its names chain on the trick line and its multiplier counts up as they
    /// do, nothing's landed till its last move is, and the session banks it whole then.
    #[test]
    fn a_combo_chains_its_names_and_is_banked_whole_as_its_last_move_lands() {
        let (n, run) = (0..400i64)
            .find_map(|n| {
                let slots = round(n, Mood::Fine);
                (0..slots.len()).map(|j| combo(&slots, j)).find(|r| r.len() >= 2 && slots[r.end - 1].what != What::Rest && matches!(slots[r.end - 1].what, What::Move(m) if MOVES[m].landed.is_some())).map(|r| (n, r))
            })
            .expect("a combo in the first rounds");
        let slots = round(n, Mood::Fine);
        let base = n * (ROUND * 1000.0) as i64;
        let at = |into: f32| base + (into * 1000.0) as i64;
        // In its second move, the first's names are still up, and more come.
        let second = slots[run.start + 1];
        let first_names = match slots[run.start].what {
            What::Move(m) => MOVES[m].calls.len(),
            _ => 0,
        };
        let mid = dealt(at(second.from + second.len * 0.6), Mood::Fine, &Moment::default()).1;
        assert!(mid.names.len() > first_names && mid.landed.is_none(), "{mid:?}");
        // The multiplier never goes down along it.
        let mut was = 0;
        for k in 0..200 {
            let into = slots[run.start].from + 0.1 + (slots[run.end - 1].from + slots[run.end - 1].len - slots[run.start].from - 0.2) * k as f32 / 200.0;
            let line = dealt(at(into), Mood::Fine, &Moment::default()).1;
            if line.names.is_empty() {
                continue;
            }
            assert!(line.names.len() >= was, "at {into}: {} after {was}", line.names.len());
            was = line.names.len();
        }
        // Banked once, as the last lands: nothing for the moves before it.
        let last = slots[run.end - 1];
        let landed = last.from + match last.what {
            What::Move(m) => MOVES[m].landed.unwrap_or(0.0),
            _ => 0.0,
        };
        let film = Some(4242);
        let mut scores = Vec::new();
        let mut ms = at(slots[run.start].from);
        while ms < at(landed + 0.4) {
            scores.push(session(ms, Mood::Fine, film).0);
            ms += 66;
        }
        let changed: Vec<usize> = scores.windows(2).enumerate().filter(|(_, w)| w[0] != w[1]).map(|(i, _)| i + 1).collect();
        assert!(changed.len() == 1 && scores.last() > scores.first(), "{scores:?}");
        assert!(at(slots[run.start].from) + changed[0] as i64 * 66 >= at(landed), "banked as the last lands, not before");
    }

    /// The special gauge is worked out from the dealt round alone, the same by whatever works it out; it fills, it's lit now and
    /// then, and while it's lit the special ones are dealt.
    #[test]
    fn the_special_gauge_fills_lights_and_has_the_special_ones_dealt() {
        let mut lit_rounds = 0;
        let (mut special_dealt, mut roomy_rounds) = (0, 0);
        for n in 0..60i64 {
            let slots = round(n, Mood::Fine);
            let mut lit_at = None;
            for k in 0..960 {
                let into = k as f32 / 10.0;
                let g = special(&slots, into);
                assert!((0.0..=1.0).contains(&g.level), "round {n} at {into}: {g:?}");
                assert_eq!(g, special(&slots, into), "the same every time");
                if g.lit && lit_at.is_none() {
                    lit_at = Some(into);
                }
            }
            assert!(special(&slots, ROUND).level < 1e-3, "round {n}: drained by its end");
            lit_rounds += usize::from(lit_at.is_some());
            // (Lit with room left for a rest and a special, 16 s: lit later, with a combo's end or less of the round left, there's
            // none.)
            if let Some(from) = lit_at.filter(|at| *at + 16.0 < ROUND) {
                roomy_rounds += 1;
                special_dealt += slots.iter().filter(|s| s.from >= from && special(&slots, s.from).lit).filter(|s| matches!(s.what, What::Move(m) if MOVES[m].calls.iter().any(|c| c.trick.special()))).count();
            }
        }
        assert!(lit_rounds >= 10, "lit in {lit_rounds} of 60 rounds");
        assert!(special_dealt >= roomy_rounds, "{special_dealt} special ones dealt while lit, in {roomy_rounds} rounds lit with room for them");
        // A set and the card: the same moment, the same gauge.
        let ms = 1_796_000_123_456i64;
        assert_eq!(in_round(ms, Mood::Fine, special), in_round(ms, Mood::Fine, special));
    }

    /// What an hour of the main program costs a set: every sixtieth of an hour looked at as the channel does (iss/mod.rs's
    /// `SKATE_STEPS`: a picture only when his step's moved on), on a 64 by 48 set and one at 200%, where the set's pictures go
    /// straight to the taskbar and where they don't: how many pictures, and the thread's cycles for them (his picture with its HUD,
    /// as `paint` makes it; the channel's graphics over it are as they were). Before him, an hour of the main program was about
    /// 350 to 400 pictures. `cargo test --release -p pms --lib skate_set_costs -- --ignored --nocapture --test-threads=1`.
    #[test]
    #[ignore = "measures"]
    fn skate_set_costs() {
        use super::super::gpu::cycles;
        let from = 1_796_000_000_000i64;
        for (w, h) in [(64usize, 48usize), (128, 96)] {
            for (how, moving, resting) in [("straight", 4i64, 12i64), ("through Explorer", 12, 30)] {
                let mut px = vec![0u8; w * h * 4];
                let (mut pictures, mut busy_ticks, mut last, c0) = (0u64, 0u64, -1i64, cycles());
                for tick in 0..3600 * 60i64 {
                    let ms = from + tick * 1000 / 60;
                    let in_a_move = busy(ms, Mood::Fine, None);
                    busy_ticks += u64::from(in_a_move);
                    let k = ms * 60 / 1000;
                    let k = k - k.rem_euclid(if in_a_move { moving } else { resting });
                    if k != last {
                        last = k;
                        paint(&mut Canvas { w, h, px: &mut px }, &Scene { skate: Moment { ms: (k * 1000 + 59).div_euclid(60), live: true, ..Moment::default() }, ..look::tests::live(42.0) }, None);
                        pictures += 1;
                    }
                }
                let spent = cycles() - c0;
                println!("an hour on a {w}x{h} set, {how}: {pictures} pictures ({:.1} a second; in a move {:.0}% of the time), {:.2} M cycles a picture, {:.1} M cycles a second", pictures as f64 / 3600.0, busy_ticks as f64 / 2160.0, spent as f64 / pictures as f64 / 1e6, spent as f64 / 3600.0 / 1e6);
            }
        }
    }

    // --- For looking at -------------------------------------------------------------------------------------------------------

    fn out_dir() -> Option<PathBuf> {
        std::env::var_os("PMS_SKATE_OUT").map(PathBuf::from)
    }

    fn write_png(path: &std::path::Path, w: usize, h: usize, rgb: &[u8]) {
        let file = std::fs::File::create(path).unwrap();
        let mut e = png::Encoder::new(file, w as u32, h as u32);
        e.set_color(png::ColorType::Rgb);
        e.write_header().unwrap().write_image_data(rgb).unwrap();
    }

    /// A picture `w` by `h` of `shot`: a set's (`fine` false), or the feed's, before the signal.
    fn picture(shot: &Shot, w: usize, h: usize, fine: bool) -> Vec<Rgb> {
        let sc = Sc::new(w, h);
        if fine { super::super::fine::drawing(Some((85, 48)), || super::super::bumps::graphics_within(80, || draw(&sc, shot).px)) } else { draw(&sc, shot).px }
    }

    /// `px`, `w` across, made `k` times as big with hard pixels.
    fn blown(px: &[Rgb], w: usize, k: usize) -> (Vec<Rgb>, usize, usize) {
        let h = px.len() / w;
        let mut out = Vec::with_capacity(px.len() * k * k);
        for y in 0..h * k {
            for x in 0..w * k {
                out.push(px[(y / k) * w + x / k]);
            }
        }
        (out, w * k, h * k)
    }

    /// `px`, `w` by `h`, made `to_w` by `to_h` (smaller), each pixel the average of what it covers.
    fn shrunk(px: &[Rgb], w: usize, h: usize, to_w: usize, to_h: usize) -> Vec<Rgb> {
        let (kx, ky) = (w as f32 / to_w as f32, h as f32 / to_h as f32);
        let mut out = Vec::with_capacity(to_w * to_h);
        for y in 0..to_h {
            let (y0, y1) = (y as f32 * ky, (y + 1) as f32 * ky);
            for x in 0..to_w {
                let (x0, x1) = (x as f32 * kx, (x + 1) as f32 * kx);
                let (mut sum, mut all) = ([0.0f32; 3], 0.0f32);
                for sy in y0 as usize..(y1.ceil() as usize).min(h) {
                    let wy = (y1.min(sy as f32 + 1.0) - y0.max(sy as f32)).max(0.0);
                    for sx in x0 as usize..(x1.ceil() as usize).min(w) {
                        let k = wy * (x1.min(sx as f32 + 1.0) - x0.max(sx as f32)).max(0.0);
                        for (s, v) in sum.iter_mut().zip(px[sy * w + sx]) {
                            *s += f32::from(v) * k;
                        }
                        all += k;
                    }
                }
                out.push(sum.map(|s| (s / all.max(1e-6)).round() as u8));
            }
        }
        out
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

    /// The moves `PMS_SKATE_ONLY` names (by commas; all of them, if it's not set).
    fn picked() -> Vec<&'static Clip> {
        let only = std::env::var("PMS_SKATE_ONLY").unwrap_or_default();
        MOVES.iter().filter(|c| only.is_empty() || only.split(',').any(|n| n == c.name)).collect()
    }

    /// For checking a move a picture at a time: each of its moves' frames (`PMS_SKATE_STEP` seconds apart, a tenth unless it says)
    /// on a sheet, cropped to him, into the folder `PMS_SKATE_OUT` names, as `sheet-<move>.png`.
    /// `PMS_SKATE_OUT=... cargo test --release -p pms --lib skate -- --ignored skate_sheets`.
    #[test]
    #[ignore = "writes pictures somewhere to look at"]
    fn skate_sheets() {
        let Some(out) = out_dir() else { return };
        let step: f32 = std::env::var("PMS_SKATE_STEP").ok().and_then(|s| s.parse().ok()).unwrap_or(0.1);
        let from: f32 = std::env::var("PMS_SKATE_FROM").ok().and_then(|s| s.parse().ok()).unwrap_or(0.0);
        let to: f32 = std::env::var("PMS_SKATE_TO").ok().and_then(|s| s.parse().ok()).unwrap_or(f32::MAX);
        let whole = std::env::var_os("PMS_SKATE_WHOLE").is_some();
        let small = std::env::var_os("PMS_SKATE_SMALL").is_some();
        let (w, h) = if small { (200usize, 150usize) } else { (320usize, 240usize) };
        for c in picked() {
            let mut frames = Vec::new();
            let mut t = from;
            while t <= c.len.min(to) {
                let px = picture(&shot_of(c, t, t), w, h, false);
                // Cropped to the right of the picture, where he is: from 150 across.
                let (x0, cw) = if whole { (0, w) } else { (w * 2 / 5, w * 3 / 5) };
                frames.push((0..h).flat_map(|y| px[y * w + x0..y * w + x0 + cw].to_vec()).collect::<Vec<Rgb>>());
                t += step;
            }
            let cw = if whole { w } else { w * 3 / 5 };
            let (px, sw, sh) = sheet(&frames, cw, h, if whole { 5 } else if small { 9 } else { 6 });
            write_png(&out.join(format!("sheet-{}.png", c.name)), sw, sh, &px);
            println!("{}: {:.1} s, {} frames", c.name, c.len, frames.len());
        }
    }

    /// The cameras, for looking at: each of `PMS_SKATE_ONLY`'s moves shot by `PMS_SKATE_CAM` (as `show` has it), a moment each
    /// `PMS_SKATE_STEP` seconds from `PMS_SKATE_FROM` to `PMS_SKATE_TO`, each a row: the card's picture made 192 by 144, and a 64 by
    /// 48 set's three times as big; into `PMS_SKATE_OUT` as `cams-<camera>-<move>.png`.
    #[test]
    #[ignore = "writes pictures somewhere to look at"]
    fn skate_cam_sheets() {
        let Some(out) = out_dir() else { return };
        let num = |k: &str, or: f32| std::env::var(k).ok().and_then(|s| s.parse().ok()).unwrap_or(or);
        let (step, from, to) = (num("PMS_SKATE_STEP", 0.5), num("PMS_SKATE_FROM", 0.0), num("PMS_SKATE_TO", f32::MAX));
        let label = std::env::var("PMS_SKATE_CAM").unwrap_or_else(|_| "dealt".into());
        for c in picked() {
            let (len, at) = show(c.name);
            let mut frames = Vec::new();
            let mut t = from + 0.9;
            while t <= (to + 0.9).min(len) {
                let shot = at(t);
                let card = shrunk(&picture(&shot, 640, 480, true), 640, 480, 192, 144);
                let (set, ..) = blown(&picture(&shot, 64, 48, false), 64, 3);
                frames.push((0..144).flat_map(|y| card[y * 192..(y + 1) * 192].iter().chain([[24u8; 3]; 4].iter()).chain(&set[y * 192..(y + 1) * 192]).copied().collect::<Vec<Rgb>>()).collect::<Vec<Rgb>>());
                t += step;
            }
            let (px, sw, sh) = sheet(&frames, 388, 144, 1);
            write_png(&out.join(format!("cams-{label}-{}.png", c.name)), sw, sh, &px);
            println!("{}: {} frames", c.name, frames.len());
        }
    }

    /// One picture of a moment, big, for looking closely: `PMS_SKATE_ONLY`'s move at `PMS_SKATE_FROM` seconds, as the feed has it
    /// (640 by 480) and as a set at 200% has it, eight times as big.
    #[test]
    #[ignore = "writes pictures somewhere to look at"]
    fn skate_still() {
        let Some(out) = out_dir() else { return };
        let from: f32 = std::env::var("PMS_SKATE_FROM").ok().and_then(|s| s.parse().ok()).unwrap_or(0.0);
        for c in picked() {
            let shot = shot_of(c, from, from);
            let px = picture(&shot, 640, 480, true);
            write_png(&out.join(format!("still-{}-feed.png", c.name)), 640, 480, &px.iter().flatten().copied().collect::<Vec<u8>>());
            for (w, h, k) in [(64usize, 48usize, 8usize), (128, 96, 4)] {
                let (px, bw, bh) = blown(&picture(&shot, w, h, false), w, k);
                write_png(&out.join(format!("still-{}-set-{w}.png", c.name)), bw, bh, &px.iter().flatten().copied().collect::<Vec<u8>>());
            }
        }
    }

    /// The park from around it, as stills and GIFs into `PMS_SKATE_OUT`: from over it, with his lines' ways drawn on (the first
    /// red, the second blue, the vert's green), and from by the vert, the road, the mini ramp and behind; the sky's traffic, and a
    /// crew member's run on the vert, as GIFs.
    #[test]
    #[ignore = "writes pictures somewhere to look at"]
    fn skate_world() {
        let Some(out) = out_dir() else { return };
        let at: f32 = std::env::var("PMS_SKATE_FROM").ok().and_then(|s| s.parse().ok()).unwrap_or(0.0);
        let rest = moves::rest(4.0);
        let from = |t: f32, eye: V3, look: V3, fov: f32| {
            let mut shot = shot_of(&rest, 1.0, t);
            shot.view = cam::View { shoot: cam::Shoot::Orbit, eye, look, up: cam::UP, roll: 0.0, fov, fish: 0.0, take: 0, filmer: None };
            shot
        };
        let save = |name: &str, px: &[Rgb], w: usize, h: usize| write_png(&out.join(format!("{name}.png")), w, h, &px.iter().flatten().copied().collect::<Vec<u8>>());
        let views: [(&str, V3, V3, f32); 18] = [
            ("home", EYE, LOOK, FOV),
            ("over", [0.0, 120.0, -30.0], [0.0, 0.0, 22.0], 45.0),
            // The other way from Earth: the expanse, the rim, and the city past it; the back lane.
            ("away", [0.8, 1.6, 4.0], [0.0, 4.0, -100.0], 60.0),
            ("away-up", [0.0, 7.0, 12.0], [0.0, 60.0, -500.0], 75.0),
            ("lane", [24.0, 3.5, -3.0], [-20.0, 1.0, -12.0], 55.0),
            ("lane-qp", [-36.0, 4.5, -4.0], [-50.0, 2.0, -11.0], 55.0),
            ("vert", [-6.0, 5.0, 12.0], [-21.0, 3.0, 31.0], 50.0),
            ("vert-end", [-21.0, 5.5, 14.0], [-21.0, 2.5, 31.0], 55.0),
            ("road", [14.0, 5.0, 44.0], [0.0, 3.0, 64.0], 55.0),
            ("mini", [6.0, 3.0, 20.0], [13.0, 1.2, 30.0], 50.0),
            ("behind", [6.0, 9.0, 80.0], [0.0, 1.0, 10.0], 50.0),
            ("side", [45.0, 6.0, 10.0], [-5.0, 2.0, 25.0], 55.0),
            ("sky", [0.0, 1.6, -4.0], [0.0, 30.0, 120.0], 70.0),
            ("street", [-14.0, 1.7, 52.0], [30.0, 1.2, 60.0], 60.0),
            ("street-over", [10.0, 18.0, 30.0], [10.0, 0.0, 66.0], 60.0),
            ("tether", [0.0, 2.0, 0.0], [-780.0, 1400.0, -3450.0], 60.0),
            ("outskirts", [12.0, 3.0, -14.0], [-6.0, 4.0, -200.0], 60.0),
            ("outskirts-high", [10.0, 34.0, 6.0], [10.0, 0.0, -150.0], 62.0),
        ];
        // Only those `PMS_SKATE_VIEWS` names (by commas), if it says: and then nothing else.
        let only = std::env::var("PMS_SKATE_VIEWS").ok();
        for (name, eye, look, fov) in views {
            if only.as_ref().is_some_and(|o| !o.split(',').any(|n| n == name)) {
                continue;
            }
            let shot = from(at, eye, look, fov);
            let (w, h) = (480, 360);
            // At `PMS_SKATE_UNIX` (s since 1970), if it says, for the sky over the park then.
            let unix: Option<i64> = std::env::var("PMS_SKATE_UNIX").ok().and_then(|s| s.parse().ok());
            let mut px = match unix {
                Some(unix) => super::super::earth::at(unix * 1000, || draw(&Sc::new(w, h), &shot)).px,
                None => draw(&Sc::new(w, h), &shot).px,
            };
            if name == "over" {
                let sc = Sc::new(w, h);
                let mut ways = vec![(&park::LINE.way, [255, 40, 40]), (&park::LINE2.way, [60, 120, 255]), (&park::LINE3.way, [40, 230, 60])];
                ways.extend(lines::ways().into_iter().zip([[255, 200, 40], [240, 90, 240], [60, 230, 230], [90, 170, 255], [255, 120, 80]]).map(|((_, w), c)| (w, c)));
                // And the roams, in white.
                ways.extend(lines::roam_ways().into_iter().map(|w| (w, [250, 250, 250])));
                for (way, c) in ways {
                    for k in 0..(way.len() * 30.0) as usize {
                        let m = way.motion(k as f32 / 30.0);
                        if let Some([x, y]) = shot.view.screen(&sc, m.at) {
                            let (x, y) = (x as usize, y as usize);
                            if x < w && y < h {
                                px[y * w + x] = c;
                            }
                        }
                    }
                }
            }
            save(&format!("world-{name}"), &px, w, h);
        }
        if only.is_some() {
            return;
        }
        // Home: the card's size, and a set's, four times as big.
        let shot = shot_of(&rest, 1.0, at);
        save("home-card", &picture(&shot, 480, 360, true), 480, 360);
        let (px, bw, bh) = blown(&picture(&shot, 64, 48, false), 64, 4);
        save("home-set64x4", &px, bw, bh);
        let (px, bw, bh) = blown(&picture(&shot, 128, 96, false), 128, 3);
        save("home-set128x3", &px, bw, bh);
        // GIFs: the sky, and the vert.
        for (name, eye, look, fov, from_t, long, w, h) in [
            ("gif-sky", [6.0, 1.4, -6.0], [-2.0, 13.0, 30.0], 75.0, 182.0, 10.0, 320usize, 240usize),
            ("gif-vert", [-21.0, 5.5, 14.0], [-21.0, 2.5, 31.0], 55.0, 36.0, 18.0, 320, 240),
            ("gif-road", [14.0, 4.0, 48.0], [0.0, 1.5, 62.0], 60.0, 1.0, 14.0, 320, 240),
        ] {
            let frames: Vec<Vec<Rgb>> = (0..(long * 12.5) as usize).map(|k| draw(&Sc::new(w, h), &from(from_t + k as f32 / 12.5, eye, look, fov)).px).collect();
            std::fs::write(out.join(format!("{name}.gif")), gif::encode(&frames, w, h, 8)).unwrap();
            // And three of its pictures, one over another, to look at without a player.
            let strip: Vec<Rgb> = [1, 3, 5].iter().flat_map(|k| frames[frames.len() * k / 6].iter().copied()).collect();
            save(&format!("{name}-strip"), &strip, w, h * 3);
        }
    }

    /// What a preview shows, as `spec` says it: moves by name, `+` between them, one after another with a short rest (or a hold,
    /// standing) before, between and after, as they come in the program (`name~from~to` for a part of one, in seconds); or
    /// `program@<ms>/<seconds>`, the program itself from a moment on. How long it is, and each moment's picture.
    fn show(spec: &str) -> (f32, Box<dyn Fn(f32) -> Shot>) {
        // With `PMS_SKATE_CAM` (chase, filmer, orbit, home), each move's shot by that camera all through it, its takes dealt from
        // `PMS_SKATE_SEED`; otherwise home, or as the program deals it.
        let shoot = std::env::var("PMS_SKATE_CAM").ok().and_then(|n| cam::Shoot::ALL.into_iter().find(|s| s.name() == n));
        let seed: u32 = std::env::var("PMS_SKATE_SEED").ok().and_then(|s| s.parse().ok()).unwrap_or(7);
        let framed = move |c: &Clip, t: f32, clock: f32| {
            let mut shot = shot_of(c, t, clock);
            if let Some(shoot) = shoot.filter(|_| !matches!(c.kind, Kind::Rest | Kind::Hold)) {
                shot.view = cam::view_as(c, t, seed, shot.focus, shoot);
            }
            shot
        };
        if let Some(rest) = spec.strip_prefix("program@") {
            let (start, len) = rest.split_once('/').map_or((0, 14.0), |(a, b)| (a.parse().unwrap_or(0), b.parse().unwrap_or(14.0)));
            return (len, Box::new(move |t| on_at(start + (t * 1000.0) as i64)));
        }
        // Each part: the clip, from when in it, and for how long.
        let mut parts: Vec<(&'static Clip, f32, f32)> = Vec::new();
        let pause = |s: Stance, len: f32| -> &'static Clip { Box::leak(Box::new(if s == Stance::OnBoard { moves::rest(len) } else { moves::hold(len) })) };
        let mut at = None;
        for name in spec.split('+') {
            let mut bits = name.split('~');
            let Some(c) = bits.next().and_then(moves::named) else { panic!("no move called {name}") };
            let from: f32 = bits.next().and_then(|s| s.parse().ok()).unwrap_or(0.0);
            let to: f32 = bits.next().and_then(|s| s.parse().ok()).unwrap_or(c.len).min(c.len);
            if from == 0.0 {
                parts.push((pause(c.from, 0.9), 0.0, 0.9));
            }
            parts.push((c, from, to - from));
            at = (to >= c.len).then_some(c.to);
        }
        if let Some(s) = at {
            parts.push((pause(s, 0.9), 0.0, 0.9));
        }
        let len = parts.iter().map(|p| p.2).sum();
        (
            len,
            Box::new(move |t| {
                let mut left = t;
                for (c, from, long) in &parts {
                    if left < *long {
                        return framed(c, from + left, t);
                    }
                    left -= long;
                }
                let (c, from, long) = parts[parts.len() - 1];
                framed(c, from + long, t)
            }),
        )
    }

    /// The previews, as GIFs into `PMS_SKATE_OUT`: each of `PMS_SKATE_SHOWS` (`label=spec`, `;` between them; `show` says what a
    /// spec is) as each of `PMS_SKATE_KINDS` has it (by commas): `feed`, the pop-out's picture before the signal (640 by 480, made
    /// 400 by 300, 33 a second); `feedsmall`, the same made 320 by 240, 20 a second (for the line, where everything moves);
    /// `set64` and `set128`, a set's at 100% and 200%, six and three times as big with hard pixels, at the sets' rate
    /// (`PMS_SKATE_SET_FPS`, 12.5 unless it says).
    #[test]
    #[ignore = "writes pictures somewhere to look at"]
    fn skate_gifs() {
        let Some(out) = out_dir() else { return };
        let set_fps: f32 = std::env::var("PMS_SKATE_SET_FPS").ok().and_then(|s| s.parse().ok()).unwrap_or(12.5);
        let which = std::env::var("PMS_SKATE_KINDS").unwrap_or_else(|_| "feed,set64,set128".into());
        let shows = std::env::var("PMS_SKATE_SHOWS").unwrap_or_default();
        for (label, spec) in shows.split(';').filter_map(|s| s.split_once('=')) {
            if let Some(what) = spec.strip_prefix("channel@") {
                channel_gifs(&out, label, what, &which, set_fps);
                continue;
            }
            let (len, at) = show(spec);
            for kind in which.split(',') {
                let set_cs = (100.0 / set_fps).round() as u16;
                let (w, h, fine, cs, size): (usize, usize, bool, u16, (usize, usize, usize)) = match kind {
                    "feed" => (640, 480, true, 3, (400, 300, 1)),
                    "feedsmall" => (640, 480, true, 5, (320, 240, 1)),
                    "set64" => (64, 48, false, set_cs, (64, 48, 6)),
                    _ => (128, 96, false, set_cs, (128, 96, 3)),
                };
                let n = (len * 100.0 / f32::from(cs)) as usize;
                let frames: Vec<Vec<Rgb>> = (0..n)
                    .map(|i| {
                        let px = picture(&at(i as f32 * f32::from(cs) / 100.0), w, h, fine);
                        if size.2 > 1 { blown(&px, w, size.2).0 } else { shrunk(&px, w, h, size.0, size.1) }
                    })
                    .collect();
                let (gw, gh) = (size.0 * size.2, size.1 * size.2);
                let bytes = gif::encode(&frames, gw, gh, cs);
                let path = out.join(format!("skate-{label}-{kind}.gif"));
                std::fs::write(&path, &bytes).unwrap();
                println!("{}: {:.1} s, {} frames, {gw}x{gh}, {:.2} MB", path.display(), len, frames.len(), bytes.len() as f64 / 1e6);
            }
        }
    }

    /// When the program next has a move of `kind` on, from `from` (ms): printed, for choosing what a preview shows.
    /// `PMS_SKATE_KIND=line cargo test -p pms --lib skate_when -- --ignored --nocapture`.
    #[test]
    #[ignore = "prints"]
    fn skate_when() {
        let want = std::env::var("PMS_SKATE_KIND").unwrap_or_else(|_| "line".into());
        let mut from = 0;
        for _ in 0..6 {
            let at = first(from, Mood::Fine, |s, t| matches!(s.what, What::Move(i) if (MOVES[i].name == want || format!("{:?}", MOVES[i].kind).eq_ignore_ascii_case(&want)) && t < 0.06));
            let (slot, ..) = slot_at(at, Mood::Fine);
            if let What::Move(i) = slot.what {
                println!("{} at {at} ms, {:.2} s long", MOVES[i].name, MOVES[i].len);
            }
            from = at + (slot.len * 1000.0) as i64;
        }
    }

    /// The special gauge over a few hours of the program: printed, for setting how fast it fills and drains. How much of the time
    /// it's lit, how many rounds light it, and how long each lighting lasts.
    /// `cargo test --release -p pms --lib skate_special -- --ignored --nocapture`.
    #[test]
    #[ignore = "prints"]
    fn skate_special() {
        let (mut lit, mut rounds, mut runs, mut was) = (0usize, 0usize, Vec::new(), None::<i64>);
        let n = 120i64;
        for r in 0..n {
            let mut any = false;
            for k in 0..96 * 4 {
                let ms = r * 96_000 + k * 250;
                let g = in_round(ms, Mood::Fine, special);
                if g.lit {
                    lit += 1;
                    any = true;
                    was.get_or_insert(ms);
                } else if let Some(from) = was.take() {
                    runs.push(ms - from);
                }
            }
            rounds += usize::from(any);
        }
        runs.sort_unstable();
        println!("lit {:.0}% of the time; in {rounds} of {n} rounds; runs (s): shortest {:.1}, middle {:.1}, longest {:.1}, {} of them", lit as f64 / (n as f64 * 384.0) * 100.0, runs.first().copied().unwrap_or(0) as f64 / 1000.0, runs.get(runs.len() / 2).copied().unwrap_or(0) as f64 / 1000.0, runs.last().copied().unwrap_or(0) as f64 / 1000.0, runs.len());
        let combos = (0..n).map(|r| { let slots = round(r, Mood::Fine); (0..slots.len()).filter(|j| combo(&slots, *j).len() > 1 && combo(&slots, *j).start == *j).count() }).sum::<usize>();
        println!("{combos} combos of two moves or more in {n} rounds");
    }

    /// The channel through a line, HUD and all, for looking at what's on the screen while he skates: the first `PMS_SKATE_ROUNDS`
    /// rounds' lines (6 unless it says) as the program deals them, every `PMS_SKATE_STEP` seconds (0.7 unless it says), the card's
    /// picture at three quarters of its size, two across; into `PMS_SKATE_OUT` as `look-<round>-<line>.png`.
    #[test]
    #[ignore = "writes pictures somewhere to look at"]
    fn skate_looks() {
        let Some(out) = out_dir() else { return };
        let step: f32 = std::env::var("PMS_SKATE_STEP").ok().and_then(|s| s.parse().ok()).unwrap_or(0.7);
        let rounds: i64 = std::env::var("PMS_SKATE_ROUNDS").ok().and_then(|s| s.parse().ok()).unwrap_or(6);
        // Only the line `PMS_SKATE_LINE` names, if it says, and only from `PMS_SKATE_T0` to `PMS_SKATE_T1` seconds into it, at the
        // card's whole size, one across: for a closer look.
        let only = std::env::var("PMS_SKATE_LINE").ok();
        let span = |k: &str, or: f32| std::env::var(k).ok().and_then(|s| s.parse().ok()).unwrap_or(or);
        let (t0, t1) = (span("PMS_SKATE_T0", 0.5), span("PMS_SKATE_T1", f32::MAX));
        let (fw, fh, across) = if only.is_some() { (480, 360, 1) } else { (240, 180, 2) };
        let stats = look::Stats { waste: Some(31), drink: Some(78), processor: None, signal: Some(true), flush: Some(look::Flush::Ago(look::Span::Hours(3))), clock: Some(14 * 60 + 7), spot: None };
        for n in 0..rounds {
            for (k, slot) in round(n, Mood::Fine).iter().enumerate().filter(|(_, s)| matches!(s.what, What::Move(i) if MOVES[i].kind == Kind::Line)) {
                let What::Move(i) = slot.what else { continue };
                if only.as_ref().is_some_and(|o| o != MOVES[i].name) {
                    continue;
                }
                let mut frames = Vec::new();
                let mut t = t0;
                while t < slot.len.min(t1) {
                    let ms = n * (ROUND * 1000.0) as i64 + ((slot.from + t) * 1000.0) as i64;
                    let scene = Scene { skate: Moment { ms, score: 12_400, ..Moment::default() }, onair: Some(look::OnAir { words: "LIVE".into(), tone: look::Tone::Live, dot: true }), stats: stats.clone(), trend: Some(look::Trend::Up), ..look::tests::live(42.0) };
                    frames.push(shrunk(&on_the_feed(&scene), 640, 480, fw, fh));
                    t += step;
                }
                let (px, sw, sh) = sheet(&frames, fw, fh, across);
                write_png(&out.join(format!("look-{n}-{k}-{}.png", MOVES[i].name)), sw, sh, &px);
            }
        }
    }

    /// The HUD's pictures for looking at, into `PMS_SKATE_OUT` as `hud-<what>.png`: the card's picture (three quarters of its size)
    /// over a 64 by 48 set's four times as big, at moments the program has: a long combo (the line, its names wrapped), a manual's
    /// balance meter, the pogo's, the special gauge filling, and lit.
    #[test]
    #[ignore = "writes pictures somewhere to look at"]
    fn skate_hud() {
        let Some(out) = out_dir() else { return };
        let named = |name: &'static str, part: f32| {
            (0..4000i64)
                .find_map(|n| round(n, Mood::Fine).iter().find(|s| matches!(s.what, What::Move(i) if MOVES[i].name == name)).map(|s| n * (ROUND * 1000.0) as i64 + ((s.from + s.len * part) * 1000.0) as i64))
                .unwrap_or_else(|| panic!("no {name} dealt"))
        };
        let gauge_at = |want: &dyn Fn(Special) -> bool| (0..400_000i64).step_by(250).find(|ms| want(in_round(*ms, Mood::Fine, special))).unwrap_or(0);
        let long = (0..4000i64).find_map(|n| {
            let slots = round(n, Mood::Fine);
            (0..slots.len()).find(|j| combo(&slots, *j).len() >= 3).map(|j| {
                let run = combo(&slots, j);
                let last = slots[run.end - 1];
                n * 96_000 + ((last.from + last.len * 0.55) * 1000.0) as i64
            })
        });
        let mut shots: Vec<(&str, i64)> = vec![
            ("line", named("line", 0.8)),
            ("line2", named("line-2", 0.3)),
            ("manual", named("manual", 0.5)),
            ("pogo", named("pogo", 0.45)),
            ("filling", gauge_at(&|g| !g.lit && g.level > 0.55)),
            ("lit", gauge_at(&|g| g.lit && g.level > 0.8)),
        ];
        if let Some(ms) = long {
            shots.push(("combo", ms));
        }
        if let Ok(ms) = std::panic::catch_unwind(|| named("pee-go", 0.5)) {
            shots.push(("pee-go", ms));
        }
        let stats = look::Stats { waste: Some(31), drink: Some(78), processor: None, signal: Some(true), flush: Some(look::Flush::Ago(look::Span::Hours(3))), clock: Some(14 * 60 + 7), spot: None };
        for (name, ms) in shots {
            let scene = Scene { skate: Moment { ms, score: 12_400, ..Moment::default() }, onair: Some(look::OnAir { words: "LIVE".into(), tone: look::Tone::Live, dot: true }), stats: stats.clone(), trend: Some(look::Trend::Up), ..look::tests::live(42.0) };
            let feed = shrunk(&on_the_feed(&scene), 640, 480, 480, 360);
            let (s64, ..) = blown(&on_a_set(&scene, 64, 48), 64, 4);
            let mut all = vec![[24u8; 3]; 480 * (360 + 8 + 192)];
            all[..480 * 360].copy_from_slice(&feed);
            for y in 0..192 {
                all[(368 + y) * 480..(368 + y) * 480 + 256].copy_from_slice(&s64[y * 256..(y + 1) * 256]);
            }
            write_png(&out.join(format!("hud-{name}.png")), 480, 360 + 8 + 192, &all.concat());
            println!("hud-{name}: at {ms} ms, the gauge {:?}", in_round(ms, Mood::Fine, special));
        }
    }

    /// Global illumination, for looking at: the home shot on the card at a moment of day and one of night, each without and with
    /// it (off on the left), made 240 by 180, into `PMS_SKATE_OUT` as `gi.png`; and each moment at `PMS_SKATE_GI_MS` (a rest's
    /// otherwise).
    #[test]
    #[ignore = "writes pictures somewhere to look at"]
    fn gi_pictures() {
        let Some(out) = out_dir() else { return };
        let sun = |t: i64| super::super::moon::Sky::at(t as f64 / 1000.0, EARTH).sun[1];
        let from = 1_797_431_290_000i64;
        let day = (0..2000).map(|h| from + h * 3_600_000).find(|t| sun(*t) > 0.45).expect("a day");
        let night = (0..2000).map(|h| from + h * 3_600_000).find(|t| sun(*t) < -0.3).expect("a night");
        let at = std::env::var("PMS_SKATE_GI_MS").ok().and_then(|s| s.parse().ok()).unwrap_or_else(|| first(0, Mood::Fine, |s, t| s.what == What::Rest && t > 3.5));
        let shot = on_at(at);
        let mut frames = Vec::new();
        for (name, when) in [("day", day), ("night", night)] {
            for on in [false, true] {
                gi::tests::trying(on);
                let px = super::super::earth::at(when, || {
                    if on {
                        let light = super::super::moon::light_at(when, EARTH);
                        let (took, lm) = gi::tests::baked(&light);
                        println!("{name}: baked in {:.2} s", took.as_secs_f64());
                        gi::tests::install(lm);
                    }
                    forget();
                    picture(&shot, 640, 480, true)
                });
                frames.push(shrunk(&px, 640, 480, 240, 180));
            }
        }
        gi::tests::trying(false);
        let (px, sw, sh) = sheet(&frames, 240, 180, 2);
        write_png(&out.join("gi.png"), sw, sh, &px);
        // The park from high up behind his spot, at night and by day, lit: where the light falls.
        let mut over = on_at(at);
        over.view = cam::View { shoot: cam::Shoot::Orbit, eye: [0.0, 26.0, -30.0], look: [0.0, 0.0, 16.0], fov: 55.0, ..over.view };
        let mut wide = Vec::new();
        for when in [night, day] {
            gi::tests::trying(true);
            let (px, home) = super::super::earth::at(when, || {
                gi::tests::install(gi::tests::baked(&super::super::moon::light_at(when, EARTH)).1);
                forget();
                let px = picture(&over, 640, 480, true);
                forget();
                (px, picture(&shot, 640, 480, true))
            });
            gi::tests::trying(false);
            wide.push(shrunk(&px, 640, 480, 480, 360));
            write_png(&out.join(if when == night { "gi-night.png" } else { "gi-day.png" }), 640, 480, &home.concat());
        }
        let (px, sw, sh) = sheet(&wide, 480, 360, 1);
        write_png(&out.join("gi-over.png"), sw, sh, &px);
    }

    /// The park from wherever `PMS_SKATE_VIEWS` says (`name=ex,ey,ez,lx,ly,lz,fov[,ms]`, `;` between them: the eye, what it looks at,
    /// the field of view, and a moment of the hour's clock, his rest's otherwise), on the card (640 by 480, its fonts and detail), lit
    /// by global illumination, by night and by day (`PMS_SKATE_WHEN`: `night`, `day` or both), into `PMS_SKATE_OUT` as
    /// `view-<name>-<when>.png`. For looking at the park, the city and the road from where a camera never goes. With `PMS_SKATE_CARD`
    /// set, the graphics card (WARP) draws them, as the pop-out's would be.
    #[test]
    #[ignore = "draws what it's asked to, for looking at"]
    fn views() {
        let Some(out) = out_dir() else { return };
        let Ok(views) = std::env::var("PMS_SKATE_VIEWS") else { return };
        let sun = |t: i64| super::super::moon::Sky::at(t as f64 / 1000.0, EARTH).sun[1];
        let from = 1_797_431_290_000i64;
        let day = (0..2000).map(|h| from + h * 3_600_000).find(|t| sun(*t) > 0.45).expect("a day");
        let night = (0..2000).map(|h| from + h * 3_600_000).find(|t| sun(*t) < -0.3).expect("a night");
        let whens = std::env::var("PMS_SKATE_WHEN").unwrap_or_else(|_| "night,day".into());
        let rest = first(0, Mood::Fine, |s, t| s.what == What::Rest && t > 3.5);
        for (name, when) in [("night", night), ("day", day)] {
            if !whens.contains(name) {
                continue;
            }
            gi::tests::trying(true);
            super::super::earth::at(when, || {
                gi::tests::install(gi::tests::baked(&super::super::moon::light_at(when, EARTH)).1);
                for v in views.split(';').filter(|v| !v.trim().is_empty()) {
                    let (label, spec) = v.split_once('=').expect("name=spec");
                    let n: Vec<f32> = spec.split(',').map(|x| x.trim().parse().expect("a number")).collect();
                    let ms = n.get(7).map_or(rest, |m| *m as i64);
                    let mut shot = on_at(ms);
                    shot.view = cam::View { shoot: cam::Shoot::Orbit, eye: [n[0], n[1], n[2]], look: [n[3], n[4], n[5]], fov: n[6], ..shot.view };
                    forget();
                    let mut gpu = std::env::var_os("PMS_SKATE_CARD").and_then(|_| crate::straight::warp().ok()).map(|w| Box::new(super::super::gpu::Renderer::on(w)));
                    let px = if gpu.is_some() { super::super::gpu::drawing_with(&mut gpu, || picture(&shot, 640, 480, true)) } else { picture(&shot, 640, 480, true) };
                    write_png(&out.join(format!("view-{}-{name}.png", label.trim())), 640, 480, &px.concat());
                }
            });
            gi::tests::trying(false);
        }
    }

    /// How much a bake in the background gets in the way of the park being drawn: frames drawn one after another on this thread,
    /// with none going, then beside a bake as the daemon bakes (gentle), then flat out; each's frame times.
    #[test]
    #[ignore = "measures; prints what it finds"]
    fn a_bake_in_the_way() {
        let at = first(0, Mood::Fine, |s, t| s.what == What::Rest && t > 3.5);
        let shot = on_at(at);
        let light = gi::tests::night();
        let frames = |busy: &dyn Fn() -> bool| {
            let mut took = Vec::new();
            while busy() || took.len() < 30 {
                let began = std::time::Instant::now();
                forget();
                std::hint::black_box(picture(&shot, 320, 240, true));
                took.push(began.elapsed().as_secs_f64() * 1000.0);
                if took.len() > 2000 {
                    break;
                }
            }
            took.sort_by(f64::total_cmp);
            let n = took.len();
            format!("{n} frames, half under {:.1} ms, 95% under {:.1}, 99% under {:.1}, most {:.1}", took[n / 2], took[n * 95 / 100], took[n * 99 / 100], took[n - 1])
        };
        let quiet = std::time::Instant::now();
        println!("nothing baking: {}", frames(&|| quiet.elapsed().as_secs_f64() < 3.0));
        for gentle in [true, false] {
            let done = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
            let bake = std::thread::spawn({
                let done = done.clone();
                move || {
                    let took = gi::tests::baked_at(&light, gentle);
                    done.store(true, std::sync::atomic::Ordering::Release);
                    took
                }
            });
            let seen = frames(&|| !done.load(std::sync::atomic::Ordering::Acquire));
            println!("{}: bake {:.1} s; {seen}", if gentle { "gentle" } else { "flat out" }, bake.join().unwrap().as_secs_f64());
        }
    }

    /// Close looks at places in the park, for looking at: each (eye, looking at) at a moment at rest, into `PMS_SKATE_OUT` as
    /// `look-<n>.png`, 640 by 480.
    #[test]
    #[ignore = "writes pictures somewhere to look at"]
    fn park_looks() {
        let Some(out) = out_dir() else { return };
        let at = first(0, Mood::Fine, |s, t| s.what == What::Rest && t > 3.5);
        let looks: Vec<(V3, V3)> = std::env::var("PMS_LOOKS").unwrap_or_default().split(';').filter_map(|l| {
            let n: Vec<f32> = l.split(',').filter_map(|x| x.trim().parse().ok()).collect();
            (n.len() == 6).then(|| ([n[0], n[1], n[2]], [n[3], n[4], n[5]]))
        }).collect();
        let ms = std::env::var("PMS_LOOK_MS").ok().and_then(|v| v.parse().ok()).unwrap_or(at);
        for (i, (eye, look)) in looks.iter().enumerate() {
            let mut shot = on_at(ms);
            shot.view = cam::View { shoot: cam::Shoot::Orbit, eye: *eye, look: *look, fov: 50.0, ..shot.view };
            forget();
            let px = picture(&shot, 640, 480, true);
            write_png(&out.join(format!("look-{i}.png")), 640, 480, &px.concat());
        }
    }

    /// Global illumination at night as the card's feeder draws it (on the graphics card where there's one), beside solid's: into
    /// `PMS_SKATE_OUT` as `gi-card.png`, each made 320 by 240, the feeder's on the left. And how far apart they are.
    #[test]
    #[ignore = "writes pictures somewhere to look at"]
    fn gi_on_the_card() {
        let Some(out) = out_dir() else { return };
        let sun = |t: i64| super::super::moon::Sky::at(t as f64 / 1000.0, EARTH).sun[1];
        let from = 1_797_431_290_000i64;
        let night = (0..2000).map(|h| from + h * 3_600_000).find(|t| sun(*t) < -0.3).expect("a night");
        let at = first(0, Mood::Fine, |s, t| s.what == What::Rest && t > 3.5);
        gi::tests::trying(true);
        let (card, mine) = super::super::earth::at(night, || {
            let light = super::super::moon::light_at(night, EARTH);
            gi::tests::install(gi::tests::baked(&light).1);
            let scene = Scene { skate: Moment { ms: at, ..Moment::default() }, ..look::tests::live(42.0) };
            forget();
            let card = on_the_feed(&scene);
            forget();
            (card, picture(&on_at(at), 640, 480, true))
        });
        gi::tests::trying(false);
        let apart: f64 = card.iter().zip(&mine).map(|(a, b)| (0..3).map(|c| f64::from(a[c].abs_diff(b[c]))).sum::<f64>()).sum::<f64>() / (card.len() * 3) as f64;
        println!("the card's and solid's: {apart:.1} apart on average (the card's has the HUD)");
        let both: Vec<Vec<Rgb>> = vec![shrunk(&card, 640, 480, 320, 240), shrunk(&mine, 640, 480, 320, 240)];
        let (px, sw, sh) = sheet(&both, 320, 240, 2);
        write_png(&out.join("gi-card.png"), sw, sh, &px);
    }

    /// Going to the restroom, for looking at: the card's picture (made 240 by 180) at moments through it, two to a row, and a set's
    /// 128 by 96 at the middle of his being gone, three times as big; into `PMS_SKATE_OUT` as `restroom.png` and
    /// `restroom-set.png`.
    #[test]
    #[ignore = "writes pictures somewhere to look at"]
    fn restroom_pictures() {
        let Some(out) = out_dir() else { return };
        let Some(rise) = (1_000_000..).step_by(777_777).find(|r| !shivers(*r)) else { return };
        let Some((from, _)) = set_off(rise, Mood::Fine) else { return };
        let (gone, back, home) = moves::restroom_times();
        let stats = look::Stats { waste: Some(31), drink: Some(78), processor: None, signal: Some(true), flush: Some(look::Flush::Ago(look::Span::Hours(3))), clock: Some(14 * 60 + 7), spot: None };
        let scene = |t: f32| Scene { skate: Moment { ms: from + (t * 1000.0) as i64, went: Some(rise), score: 12_400, ..Moment::default() }, onair: Some(look::OnAir { words: "LIVE".into(), tone: look::Tone::Live, dot: true }), stats: stats.clone(), ..look::tests::live(42.0) };
        let moments = [-1.0, 0.5, 0.95, 1.6, 2.4, gone - 0.25, gone + 3.0, gone + 20.0, back + 0.9, home - 1.0, home - 0.55, home + 0.3];
        let frames: Vec<Vec<Rgb>> = moments.iter().map(|t| shrunk(&on_the_feed(&scene(*t)), 640, 480, 240, 180)).collect();
        let (px, sw, sh) = sheet(&frames, 240, 180, 2);
        write_png(&out.join("restroom.png"), sw, sh, &px);
        let (set, w, h) = blown(&on_a_set(&scene(gone + 20.0), 128, 96), 128, 3);
        write_png(&out.join("restroom-set.png"), w, h, &set.concat());
        println!("restroom: from {from}, gone at {gone:.1} s, back at {back:.1} s, home at {home:.1} s");
    }

    /// The channel itself as GIFs, HUD, graphics and all: `what` is `<ms>/<seconds>` and, after another `/`, `full` (the tank
    /// nearly full) or `lost` (the signal lost) if it's to be one of those. `feed`: the card's picture as its feeder draws it
    /// (feed.rs), on this PC's graphics card where there's one, 640 by 480 made 400 by 300, 33 a second. `set64` and `set128`: a
    /// set's as the channel steps it where its pictures go straight to the taskbar (iss/mod.rs's `SKATE_STEPS`: 15 a second in a
    /// move, 5 at rest), six and three times as big.
    fn channel_gifs(out: &std::path::Path, label: &str, what: &str, which: &str, set_fps: f32) {
        use super::super::feed::{Feeder, Moment as Fed};
        let mut bits = what.split('/');
        let start: i64 = bits.next().and_then(|s| s.parse().ok()).unwrap_or(0);
        let len: f32 = bits.next().and_then(|s| s.parse().ok()).unwrap_or(14.0);
        let how = bits.next().unwrap_or("").to_string();
        // A scene of the main program at a moment, as the channel dresses it: LIVE, the station's other readings for the card's
        // bottom line, the arrow, the session's score as it's counted (`session`: each film's its own).
        let scene_at = |ms: i64, film: i64| {
            let stats = look::Stats { waste: Some(31), drink: Some(78), processor: None, signal: Some(true), flush: Some(look::Flush::Ago(look::Span::Hours(3))), clock: Some(14 * 60 + 7), spot: None };
            let base = Scene { onair: Some(look::OnAir { words: "LIVE".into(), tone: look::Tone::Live, dot: true }), stats, trend: Some(look::Trend::Up), ..look::tests::live(42.0) };
            let mut scene = match how.as_str() {
                "full" => Scene { full: true, crossed: true, ..Scene { level: 86.0, words: "86%".into(), ..base } },
                "lost" => Scene { lost: true, trend: None, aside: look::Aside(Some("LOST 2:40".into())), onair: Some(look::OnAir { words: "LOS".into(), tone: look::Tone::Lost, dot: false }), ..Scene { level: 13.0, words: "13%".into(), ..base } },
                _ => base,
            };
            let (score, banked) = session(ms, Mood::of(&scene), Some(film));
            scene.skate = Moment { ms, score, banked, ..Moment::default() };
            scene
        };
        for (film, kind) in which.split(',').enumerate() {
            let film = film as i64 + 1;
            let (frames, gw, gh, cs): (Vec<Vec<Rgb>>, usize, usize, u16) = if kind == "feed" || kind == "feedsmall" {
                // The card's, 400 by 300 at 33 a second; or smaller and at 20, for where the whole picture moves.
                let (gw, gh, cs) = if kind == "feed" { (400usize, 300usize, 3u16) } else { (320, 240, 5) };
                let surface = crate::straight::Straight::new(720, 480).ok();
                let hardware = surface.as_ref().and_then(|_| crate::straight::held());
                crate::gpu::give(hardware.clone());
                let mut f = Feeder::new();
                if hardware.is_some() {
                    assert!(f.warm(), "the graphics card's ready");
                }
                let frames = (0..(len * 100.0 / f32::from(cs)) as i64)
                    .map(|i| {
                        f.draw(&Fed::Main(Box::new(scene_at(start + i * i64::from(cs) * 10, film)), 0));
                        let px: Vec<Rgb> = f.pixels().as_chunks::<4>().0.iter().map(|p| [p[2], p[1], p[0]]).collect();
                        shrunk(&px, 640, 480, gw, gh)
                    })
                    .collect();
                drop(f);
                crate::gpu::give(None);
                (frames, gw, gh, cs)
            } else {
                let (w, h, k) = if kind == "set64" { (64, 48, 6) } else { (128, 96, 3) };
                let cs = (100.0 / set_fps).round() as u16;
                let frames = (0..(len * 100.0 / f32::from(cs)) as i64)
                    .map(|i| {
                        let ms = start + i * i64::from(cs) * 10;
                        let n = ms * 60 / 1000;
                        let n = n - n.rem_euclid(if busy(ms, Mood::Fine, None) { 4 } else { 12 });
                        blown(&on_a_set(&scene_at((n * 1000 + 59).div_euclid(60), film), w, h), w, k).0
                    })
                    .collect();
                (frames, w * k, h * k, cs)
            };
            let bytes = gif::encode(&frames, gw, gh, cs);
            let path = out.join(format!("skate-{label}-{kind}.gif"));
            std::fs::write(&path, &bytes).unwrap();
            println!("{}: {:.1} s, {} frames, {gw}x{gh}, {:.2} MB", path.display(), len, frames.len(), bytes.len() as f64 / 1e6);
        }
    }

    /// Contact strips, as PNGs into `PMS_SKATE_OUT`: each of `PMS_SKATE_SHOWS` every `PMS_SKATE_STEP` seconds (a quarter, unless
    /// it says), him cut out of the pop-out's picture at half its size, three across; and the whole picture of its first moment,
    /// as the pop-out has it and as the sets do.
    #[test]
    #[ignore = "writes pictures somewhere to look at"]
    fn skate_strips() {
        let Some(out) = out_dir() else { return };
        let step: f32 = std::env::var("PMS_SKATE_STEP").ok().and_then(|s| s.parse().ok()).unwrap_or(0.25);
        let shows = std::env::var("PMS_SKATE_SHOWS").unwrap_or_default();
        let bytes = |px: &[Rgb]| px.iter().flatten().copied().collect::<Vec<u8>>();
        for (label, spec) in shows.split(';').filter_map(|s| s.split_once('=')) {
            let (len, at) = show(spec);
            let (cw, ch) = (158usize, 200usize);
            let mut frames = Vec::new();
            let mut t = 0.9;
            while t < len - 0.6 {
                let half = shrunk(&picture(&at(t), 640, 480, true), 640, 480, 320, 240);
                frames.push((20..20 + ch).flat_map(|y| half[y * 320 + 150..y * 320 + 150 + cw].to_vec()).collect::<Vec<Rgb>>());
                t += step;
            }
            let (px, sw, sh) = sheet(&frames, cw, ch, 3);
            write_png(&out.join(format!("skate-strip-{label}.png")), sw, sh, &px);
            // The whole picture, mid-move: the pop-out's at three quarters of its size, and the sets' under it, as big.
            let shot = at(len * 0.45);
            let feed = shrunk(&picture(&shot, 640, 480, true), 640, 480, 480, 360);
            let (s64, ..) = blown(&picture(&shot, 64, 48, false), 64, 5);
            let (s128, ..) = blown(&picture(&shot, 128, 96, false), 128, 3);
            let mut all = vec![[24u8; 3]; 480 * (360 + 8 + 288)];
            all[..480 * 360].copy_from_slice(&feed);
            for y in 0..240 {
                all[(368 + y) * 480..(368 + y) * 480 + 320].copy_from_slice(&s64[y * 320..(y + 1) * 320]);
            }
            for y in 0..288 {
                for x in 0..152 {
                    all[(368 + y) * 480 + 328 + x] = s128[y * 384 + 150 + x];
                }
            }
            write_png(&out.join(format!("skate-whole-{label}.png")), 480, 360 + 8 + 288, &bytes(&all));
        }
    }

    /// Moments of the program, for looking at: from `PMS_SKATE_AT` (ms) every `PMS_SKATE_STEP` seconds (half, unless it says) for
    /// `PMS_SKATE_LEN` (four), each as the pop-out has it at `PMS_SKATE_W` across (240, unless it says), `PMS_SKATE_COLS` across
    /// (one), into `PMS_SKATE_OUT` as `frames-<PMS_SKATE_LABEL>.png`. With `PMS_SKATE_SET`, as a 64 by 48 set has it, blown up.
    #[test]
    #[ignore = "writes pictures somewhere to look at"]
    fn skate_frames() {
        let Some(out) = out_dir() else { return };
        let var = |k: &str, or: f32| std::env::var(k).ok().and_then(|s| s.parse().ok()).unwrap_or(or);
        // The moment as a whole number: as an f32 it'd be off by a minute or more.
        let at: i64 = std::env::var("PMS_SKATE_AT").ok().and_then(|s| s.parse().ok()).unwrap_or(0);
        let (step, len) = (var("PMS_SKATE_STEP", 0.5), var("PMS_SKATE_LEN", 4.0));
        let (w, cols) = (var("PMS_SKATE_W", 240.0) as usize, var("PMS_SKATE_COLS", 1.0) as usize);
        let label = std::env::var("PMS_SKATE_LABEL").unwrap_or_else(|_| "at".into());
        let set = std::env::var_os("PMS_SKATE_SET").is_some();
        let h = w * 3 / 4;
        let mut frames = Vec::new();
        let mut t = 0.0;
        while t < len + 1e-3 {
            let shot = on_at(at + (t * 1000.0) as i64);
            println!("{:.1} s: {}", t, shot.view.shoot.name());
            frames.push(if set {
                let k = (w / 64).max(1);
                let (px, bw, bh) = blown(&picture(&shot, 64, 48, false), 64, k);
                shrunk(&px, bw, bh, w, h)
            } else {
                shrunk(&picture(&shot, 640, 480, true), 640, 480, w, h)
            });
            t += step;
        }
        let (px, sw, sh) = sheet(&frames, w, h, cols);
        write_png(&out.join(format!("frames-{label}.png")), sw, sh, &px);
    }

    /// The first moment from `from` (ms) on at which `want` holds of what's dealt, a twentieth of a second at a time.
    fn first(from: i64, mood: Mood, want: impl Fn(&Slot, f32) -> bool) -> i64 {
        (from..from + 1_200_000).step_by(50).find(|ms| {
            let (slot, t, _) = slot_at(*ms, mood);
            want(&slot, t)
        }).expect("it comes within a few rounds")
    }

    /// The channel's picture of `scene` as a set `w` by `h` has it (look.rs's `draw`): BGRA made RGB.
    fn on_a_set(scene: &Scene, w: usize, h: usize) -> Vec<Rgb> {
        let mut px = vec![0u8; w * h * 4];
        look::draw(&mut Canvas { w, h, px: &mut px }, scene);
        px.as_chunks::<4>().0.iter().map(|p| [p[2], p[1], p[0]]).collect()
    }

    /// And as the card has it, 640 by 480, before the signal: by its feeder (feed.rs), which draws on the graphics card where it can.
    fn on_the_feed(scene: &Scene) -> Vec<Rgb> {
        let mut f = super::super::feed::Feeder::new();
        f.draw(&super::super::feed::Moment::Main(Box::new(scene.clone()), scene.skate.ms));
        f.pixels().as_chunks::<4>().0.iter().map(|p| [p[2], p[1], p[0]]).collect()
    }

    /// The channel's own pictures with the skater in them, for looking at: a few scenes (a trick being called, a lower third up,
    /// the tank nearly full, the signal lost, the other tanks on a click), each as the card has it (three quarters of its size) over
    /// a 64 by 48 set five times as big and a 128 by 96 one's left part three times, into `PMS_SKATE_OUT` as `channel-<what>.png`.
    #[test]
    #[ignore = "writes pictures somewhere to look at"]
    fn skate_channel() {
        let Some(out) = out_dir() else { return };
        let trick = first(0, Mood::Fine, |s, t| matches!(s.what, What::Move(i) if MOVES[i].kind == Kind::Trick) && t > 0.75 && t < 0.85);
        let rest = first(0, Mood::Fine, |s, t| s.what == What::Rest && t > 0.5);
        let hold = first(0, Mood::Fine, |s, t| s.what == What::Hold && t > 0.5);
        // As the channel dresses it: LIVE, and the station's other readings, which the card's bottom line says.
        let stats = look::Stats { waste: Some(31), drink: Some(78), processor: None, signal: Some(true), flush: Some(look::Flush::Ago(look::Span::Hours(3))), clock: Some(14 * 60 + 7), spot: None };
        let base = |ms: i64, level: f32| Scene { skate: Moment { ms, score: 12_400, ..Moment::default() }, onair: Some(look::OnAir { words: "LIVE".into(), tone: look::Tone::Live, dot: true }), stats: stats.clone(), ..look::tests::live(level) };
        let scenes: Vec<(&str, Scene)> = vec![
            ("trick", base(trick, 42.0)),
            ("rest", Scene { trend: Some(look::Trend::Up), ..base(rest, 7.0) }),
            ("hold", base(hold, 100.0)),
            ("third", Scene { lower: Some(look::Card { kicker: None, line: "WASTE 31%".into(), bug: false }), ..base(trick, 100.0) }),
            ("full", Scene { full: true, crossed: true, trend: Some(look::Trend::Up), ..base(rest, 86.0) }),
            ("lost", Scene { lost: true, aside: look::Aside(Some("LOST 2:40".into())), onair: Some(look::OnAir { words: "LOS".into(), tone: look::Tone::Lost, dot: false }), ..base(rest, 13.0) }),
            ("pass", Scene { pass: Some(12), ..base(rest, 42.0) }),
            ("ship", Scene { ufo: Some(8), ..base(rest, 42.0) }),
        ];
        for (name, scene) in &scenes {
            let feed = shrunk(&on_the_feed(scene), 640, 480, 480, 360);
            let (s64, ..) = blown(&on_a_set(scene, 64, 48), 64, 5);
            let (s128, ..) = blown(&on_a_set(scene, 128, 96), 128, 3);
            let mut all = vec![[24u8; 3]; 480 * (360 + 8 + 288)];
            all[..480 * 360].copy_from_slice(&feed);
            for y in 0..240 {
                all[(368 + y) * 480..(368 + y) * 480 + 320].copy_from_slice(&s64[y * 320..(y + 1) * 320]);
            }
            for y in 0..288 {
                for x in 0..152 {
                    all[(368 + y) * 480 + 328 + x] = s128[y * 384 + x];
                }
            }
            write_png(&out.join(format!("channel-{name}.png")), 480, 360 + 8 + 288, &all.iter().flatten().copied().collect::<Vec<u8>>());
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
        let surface = crate::straight::Straight::new(720, 480).map_err(|e| println!("no surface: {e}")).ok();
        let hardware = surface.as_ref().and_then(|_| crate::straight::held());
        println!("graphics card: {}", if hardware.is_some() { "this PC's" } else { "none: solid draws it" });
        crate::gpu::give(hardware.clone());
        let mut f = Feeder::new();
        if hardware.is_some() {
            assert!(f.warm(), "the graphics card's ready");
        }
        let from = first(0, Mood::Fine, |s, t| matches!(s.what, What::Move(i) if MOVES[i].kind == Kind::Trick) && t < 0.1);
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
        let mut gpu = hardware.clone().map(|d| Box::new(super::super::gpu::Renderer::on(d)));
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
        crate::gpu::give(None);
        drop(surface);
    }

    /// WE'LL BE RIGHT BACK over the main program frozen (iss/mod.rs's `right_back`), for looking at: as the card has it (three
    /// quarters of its size) over a 64 by 48 set five times as big, into `PMS_SKATE_OUT` as `channel-right-back.png`; and the
    /// same with his HUD left in, as `channel-right-back-with-hud.png`, to see why it isn't.
    #[test]
    #[ignore = "writes pictures somewhere to look at"]
    fn skate_right_back() {
        use super::super::right_back_lines;
        let Some(out) = out_dir() else { return };
        let trick = first(0, Mood::Fine, |s, t| matches!(s.what, What::Move(i) if MOVES[i].kind == Kind::Trick) && t > 0.75 && t < 0.85);
        let stats = look::Stats { waste: Some(31), drink: Some(78), processor: None, signal: Some(true), flush: Some(look::Flush::Ago(look::Span::Hours(3))), clock: Some(14 * 60 + 7), spot: None };
        let shown = Scene { skate: Moment { ms: trick, score: 12_400, ..Moment::default() }, onair: Some(look::OnAir { words: "LIVE".into(), tone: look::Tone::Live, dot: true }), stats, ..look::tests::live(42.0) };
        let frozen = Scene { lower: None, call: None, credit: None, skate: Moment { bare: true, ..shown.skate.clone() }, slide: None, ..shown.clone() };
        let with_tank = Scene { skate: shown.skate.clone(), ..frozen.clone() };
        for (name, scene) in [("right-back", &frozen), ("right-back-with-hud", &with_tank)] {
            let mut small = vec![0u8; 64 * 48 * 4];
            look::draw(&mut Canvas { w: 64, h: 48, px: &mut small }, scene);
            look::right_back(&mut Canvas { w: 64, h: 48, px: &mut small }, &right_back_lines());
            let mut big = vec![0u8; 640 * 480 * 4];
            let title = crate::feed::safe::title(640, 480);
            super::super::fine::drawing(Some((64, 48)), || {
                let mut c = Canvas { w: 640, h: 480, px: &mut big };
                look::draw_within(&mut c, scene, (title.x, title.y, title.w, title.h));
                look::right_back(&mut c, &right_back_lines());
            });
            let rgb = |px: &[u8]| px.as_chunks::<4>().0.iter().map(|p| [p[2], p[1], p[0]]).collect::<Vec<Rgb>>();
            let feed = shrunk(&rgb(&big), 640, 480, 480, 360);
            let (s64, ..) = blown(&rgb(&small), 64, 5);
            let mut all = vec![[24u8; 3]; 480 * (360 + 8 + 240)];
            all[..480 * 360].copy_from_slice(&feed);
            for y in 0..240 {
                all[(368 + y) * 480..(368 + y) * 480 + 320].copy_from_slice(&s64[y * 320..(y + 1) * 320]);
            }
            write_png(&out.join(format!("channel-{name}.png")), 480, 360 + 8 + 240, &all.concat());
        }
        forget();
        super::super::glow::forget();
    }

    /// The card's worst pictures: a whole round of the program with a line and a bail in it, live, a moment each sixtieth, as its
    /// feeder draws it on this PC's graphics card, the channel's graphics changing over it as they do (a lower third on and off,
    /// one of the bug's moves, the LIVE dot's blink, the clock's minute). Each picture's cycles and where they went; the worst
    /// dozen with what was on; and how many cost more than 8 M, by what was changing. On the processor instead, with
    /// `PMS_SKATE_SOLID` set: a moment each fifteenth, as they come there, with its plate.
    /// `cargo test --release -p pms --lib skate_feed_worst -- --ignored --nocapture --test-threads=1`.
    #[test]
    #[ignore = "measures"]
    fn skate_feed_worst() {
        use super::super::feed::{Feeder, Moment as Fed};
        use super::super::gpu::cycles;
        let solid = std::env::var_os("PMS_SKATE_SOLID").is_some();
        let surface = if solid { None } else { crate::straight::Straight::new(720, 480).map_err(|e| println!("no surface: {e}")).ok() };
        let hardware = surface.as_ref().and_then(|_| crate::straight::held());
        println!("graphics card: {}", if hardware.is_some() { "this PC's" } else { "none: solid draws it" });
        crate::gpu::give(hardware.clone());
        let mut f = Feeder::new();
        if hardware.is_some() {
            assert!(f.warm(), "the graphics card's ready");
        }
        // A round with a line and a bail in it.
        let has = |n: i64, kind: Kind| round(n, Mood::Fine).iter().any(|s| matches!(s.what, What::Move(i) if MOVES[i].kind == kind));
        let n = (0..4000i64).find(|n| has(*n, Kind::Line) && has(*n, Kind::Bail)).expect("a round with both");
        let from = n * (ROUND * 1000.0) as i64;
        let stats = look::Stats { waste: Some(31), drink: Some(78), processor: None, signal: Some(true), flush: Some(look::Flush::Ago(look::Span::Hours(3))), clock: Some(14 * 60 + 7), spot: None };
        // The channel's graphics as they come and go: a lower third for three seconds in every twenty (with its tab, every other
        // time), the bug's shine (seven frames, 80 ms each) once in every thirty, the LIVE dot blinking for five seconds in every
        // forty, the clock's minute going by once. The pictures are live: the card's clock is the tests' own, far ahead, so each
        // is of 600 ms after its scene's moment (`paint`).
        let scene_at = |ms: i64| {
            let into = ms - from;
            let (score, banked) = session(ms, Mood::Fine, Some(3));
            let kicker = (into.rem_euclid(40_000) >= 20_000).then(|| "NUMBER ONE".to_string());
            let lower = (into.rem_euclid(20_000) >= 17_000).then(|| look::Card { kicker, line: "WASTE 31%".into(), bug: false });
            let shine = into.rem_euclid(30_000) - 12_000;
            let mv = (0..560).contains(&shine).then_some((look::Move::Shine, (shine / 80) as u8));
            let dot = !(into.rem_euclid(40_000) >= 35_000 && (ms / 500) % 2 == 1);
            let stats = look::Stats { clock: Some(14 * 60 + 7 + i64::from(into >= 50_000)), ..stats.clone() };
            Scene { skate: Moment { ms, live: true, score, banked, ..Moment::default() }, onair: Some(look::OnAir { words: "LIVE".into(), tone: look::Tone::Live, dot }), stats, trend: Some(look::Trend::Up), lower, bug: look::Bug { mv, ..look::Bug::default() }, ..look::tests::live(42.0) }
        };
        // What of the channel's graphics is other than a picture before.
        let changing = |ms: i64, apart: i64| {
            let (a, b) = (scene_at(ms - apart), scene_at(ms));
            let mut what = Vec::new();
            for (name, differs) in [("lower third", a.lower != b.lower), ("LIVE's dot", a.onair != b.onair), ("the bug", a.bug != b.bug), ("the clock", a.stats != b.stats)] {
                if differs {
                    what.push(name);
                }
            }
            what.join(", ")
        };
        let (steps, apart) = if solid { (96i64 * 15, 67) } else { (96 * 60, 17) };
        let at = |i: i64| from + i * 1000 / if solid { 15 } else { 60 };
        for i in -30..0 {
            f.draw(&Fed::Main(Box::new(scene_at(at(i))), 0));
        }
        let mut all: Vec<(u64, [u64; 3], i64)> = Vec::new();
        let began = std::time::Instant::now();
        for i in 0..steps {
            let scene = scene_at(at(i));
            SPENT.set([0; 3]);
            let c = cycles();
            f.draw(&Fed::Main(Box::new(scene), 0));
            all.push((cycles() - c, SPENT.get(), at(i)));
        }
        let took = began.elapsed().as_secs_f64();
        let m = |c: u64| c as f64 / 1e6;
        let sum: u64 = all.iter().map(|a| a.0).sum();
        let over = all.iter().filter(|a| a.0 > 8_000_000).count();
        println!("round {n}, {} pictures: {:.2} M cycles a picture, {:.2} ms a picture by the clock; {over} cost more than 8 M", all.len(), m(sum) / all.len() as f64, took * 1000.0 / all.len() as f64);
        let mut worst = all.clone();
        worst.sort_unstable_by_key(|a| std::cmp::Reverse(a.0));
        for (spent, [his, hud, canvas], ms) in worst.iter().take(12) {
            let (slot, t, into) = slot_at(*ms + 600, Mood::Fine);
            let what = match slot.what {
                What::Move(i) => MOVES[i].name,
                What::Rest => "rest",
                What::Hold => "hold",
            };
            // A part of the package is made over the two pictures after what it's drawn from changes.
            let new = [0, 1, 2].map(|back| changing(*ms - back * apart, apart)).into_iter().filter(|c| !c.is_empty()).collect::<Vec<_>>().join("; ");
            println!("  {:6.2} M at {into:6.2} s ({what}, {t:.2} s in; changed: {}): his 3D {:.2}, the HUD {:.2}, onto the canvas {:.2}, the package, the bug and the rest {:.2}", m(*spent), if new.is_empty() { "nothing" } else { &new }, m(*his), m(*hud), m(*canvas), m(spent - his - hud - canvas));
        }
        // Those over 8 M, by what had changed in the three pictures up to each.
        let mut by: std::collections::BTreeMap<String, (usize, u64)> = std::collections::BTreeMap::new();
        for (spent, _, ms) in all.iter().filter(|a| a.0 > 8_000_000) {
            let new = [0, 1, 2].map(|back| changing(*ms - back * apart, apart)).into_iter().filter(|c| !c.is_empty()).collect::<Vec<_>>().join("; ");
            let e = by.entry(if new.is_empty() { "nothing of the graphics".into() } else { new }).or_default();
            (e.0, e.1) = (e.0 + 1, e.1.max(*spent));
        }
        for (what, (n, most)) in by {
            println!("  over 8 M with {what} changed: {n}, the most {:.2} M", m(most));
        }
        // How they're spread, and where his own part's cycles went in the dearest of those with nothing changing.
        let mut sorted: Vec<u64> = all.iter().map(|a| a.0).collect();
        sorted.sort_unstable();
        let at_part = |k: usize| m(sorted[(sorted.len() - 1) * k / 1000]);
        println!("  half cost less than {:.2} M, nine in ten less than {:.2} M, 99 in 100 less than {:.2} M, 999 in 1000 less than {:.2} M", at_part(500), at_part(900), at_part(990), at_part(999));
        let mut quiet: Vec<_> = all.iter().filter(|a| [0, 1, 2].iter().all(|back| changing(a.2 - back * apart, apart).is_empty())).collect();
        quiet.sort_unstable_by_key(|a| std::cmp::Reverse(a.0));
        for (spent, [his, hud, canvas], ms) in quiet.iter().take(6) {
            println!("  nothing changing, {:.2} M at {:.2} s: his 3D {:.2}, the HUD {:.2}, onto the canvas {:.2}, the rest {:.2}", m(*spent), (*ms - from) as f64 / 1000.0, m(*his), m(*hud), m(*canvas), m(spent - his - hud - canvas));
        }
        crate::gpu::give(None);
        drop(surface);
    }

    /// What a picture costs: every move through, on a set 64 by 48 and one 128 by 96 at the sets' rate, and on the feed (640 by
    /// 480) by solid and by the graphics card (this PC's, through a surface made for the test as the feed's is; WARP where there's
    /// none), in the thread's own cycles. `cargo test --release -p pms --lib skate -- --ignored skate_costs --nocapture --test-threads=1`.
    #[test]
    #[ignore = "measures"]
    fn skate_costs() {
        use super::super::gpu::{Renderer, cycles, drawing_with, painted};
        let shots = |step: f32| -> Vec<Shot> {
            let mut v = Vec::new();
            for c in MOVES.iter() {
                let mut t = 0.0;
                while t < c.len {
                    v.push(shot_of(c, t, t));
                    t += step;
                }
            }
            v
        };
        // The sets: solid, always.
        for (w, h) in [(64usize, 48usize), (85, 48), (128, 96)] {
            let all = shots(0.08);
            let _ = picture(&all[0], w, h, false);
            let (c0, p0) = (cycles(), painted());
            let mut worst = 0u64;
            for s in &all {
                let c = cycles();
                let _ = picture(s, w, h, false);
                worst = worst.max(cycles() - c);
            }
            let n = all.len() as f64;
            println!("set {w}x{h}: {:.3} M cycles a picture ({:.3} M of it the sky), worst {:.3} M, over {} pictures", (cycles() - c0) as f64 / n / 1e6, (painted() - p0) as f64 / n / 1e6, worst as f64 / 1e6, all.len());
            // As a plate would have it (P&D's studio's way): the sky, the park and the flag drawn once and kept, and each picture
            // only him and his board on a copy of it, halved.
            let sc = Sc::new(w, h);
            let cam = camera(&sc, [0.0; 3]);
            let mut bare = sc.frame(space(&cam, &super::super::moon::Sky::at(super::super::earth::when() as f64 / 1000.0, EARTH)));
            let mut scene: Mesh = park::PARK.clone();
            flag::flag(0.0, &mut scene);
            bare.draw(&scene, &cam, AMBIENT, &Ctx::default());
            let c0 = cycles();
            for s in &all {
                let mut fr = Frame::of(bare.rw, bare.rh, bare.c.clone(), bare.z.clone(), vec![0; bare.rw * bare.rh]);
                let rig = Rig::of(&s.pose);
                let mut him: Mesh = Vec::new();
                rig.body(&mut him);
                rig.deck(&mut him);
                fr.draw(&him, &cam, AMBIENT, &Ctx::default());
                let _ = fr.halved(w, h);
            }
            println!("set {w}x{h}, on a plate: {:.3} M cycles a picture", (cycles() - c0) as f64 / n / 1e6);
        }
        // The feed: by solid, and by the graphics card.
        let surface = crate::straight::Straight::new(720, 480).map_err(|e| println!("no surface: {e}")).ok();
        let hardware = surface.as_ref().and_then(|_| crate::straight::held());
        let device = hardware.clone().or_else(|| crate::straight::warp().ok());
        println!("graphics card: {}", if hardware.is_some() { "this PC's" } else { "WARP" });
        for (label, dev, step) in [("solid", None, 0.5f32), ("GPU", device, 0.1)] {
            if label == "GPU" && dev.is_none() {
                continue;
            }
            let mut gpu = dev.map(|d| Box::new(Renderer::on(d)));
            if let Some(g) = gpu.as_mut() {
                assert!(g.warm(), "the graphics card's ready");
            }
            let all = shots(step);
            let frame = |gpu: &mut Option<Box<Renderer>>, s: &Shot| drawing_with(gpu, || picture(s, 640, 480, true));
            let _ = frame(&mut gpu, &all[0]);
            let (c0, p0, began) = (cycles(), painted(), std::time::Instant::now());
            let mut worst = 0u64;
            for s in &all {
                let c = cycles();
                let _ = frame(&mut gpu, s);
                worst = worst.max(cycles() - c);
            }
            let n = all.len() as f64;
            let counts = gpu.as_ref().map(|g| g.counts());
            // His own, taken now: the bumps below aren't his.
            let (spent, sky_spent, took) = (cycles() - c0, painted() - p0, began.elapsed());
            // And two of the bumps the same way, in the same run, to set it beside: a bump's own picture (its 3D, its tagline and the set's bug), which is a little more than this has.
            for kind in [super::super::bumps::Kind::Squash, super::super::bumps::Kind::Spacewalk] {
                let every = if label == "solid" { 8 } else { 1 };
                let frames: Vec<usize> = (0..kind.frames()).step_by(every).collect();
                let bump = |gpu: &mut Option<Box<Renderer>>, f: usize| drawing_with(gpu, || super::super::fine::drawing(Some((85, 48)), || super::super::bumps::graphics_within(80, || super::super::bumps::picture(kind, f, 640, 480, 0.42))));
                let _ = bump(&mut gpu, 0);
                let c = cycles();
                for f in &frames {
                    let _ = bump(&mut gpu, *f);
                }
                println!("  a bump the same way ({}), by {label}: {:.2} M cycles a picture, over {} pictures", kind.name(), (cycles() - c) as f64 / frames.len() as f64 / 1e6, frames.len());
            }
            println!(
                "feed 640x480 by {label}: {:.2} M cycles a picture ({:.2} M of it the sky on the processor), worst {:.2} M, {:.2} ms a picture by the clock, over {} pictures{}",
                spent as f64 / n / 1e6,
                sky_spent as f64 / n / 1e6,
                worst as f64 / 1e6,
                took.as_secs_f64() * 1000.0 / n,
                all.len(),
                counts.map_or(String::new(), |(drawn, fell)| format!(" (the graphics card drew {drawn}, solid {fell})"))
            );
        }
        drop(surface);
    }
}
