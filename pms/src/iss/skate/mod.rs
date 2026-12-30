//! PTV's main program: the astronaut's a skater, in a skate park on the Moon, in 3D as the bumps are (solid.rs on the sets, the
//! graphics card on the feed, the same steps), as a skate game of the early 2000s played it. The skating, his and everybody's, and
//! what he does at his spot and on foot, is pms-skate's: a game, played, where nothing follows a path. Here it's drawn.
//!
//! - rig.rs: him and his board, as boxes where the game's joints are, and what the day has him wear; street.rs: everybody else.
//! - park.rs: the park, from the game's own level; dress.rs, life.rs, brands.rs: what's in it and round it; flag.rs: the flag (WORM,
//!   in red, on white); city.rs, shops.rs, outskirts.rs, traffic.rs: what's past it.
//! - cam.rs: the game's camera, and others he can be held in; control.rs: Number One's card's keys.
//! - hud.rs: the tank's number and its sight glass, the combo as he does it, the session's score; tricks.rs: the tricks' names.
//! - gi.rs, lamps.rs: the light.
//! - making.rs: all of it made ready before it's shown.
//! - Here: the park as everybody who shows it has it (`frame_at`: one game, for every set and feed, by the clock), a moment's
//!   picture (`draw`), and the channel's (`paint`: look.rs's `Scene` carries his `Moment`, so whatever draws a scene again draws
//!   him the same).
//!
//! A set steps his picture as often as he moves (iss/mod.rs's `SKATE_STEPS`), and holds it while nobody's there; where solid
//! draws it and the camera's at his spot, the park's a plate, drawn once in a while, and only who's in it is drawn each time
//! (`Plate`). The card draws the moments between the set's steps on its own clock (`on_the_card`), on the graphics card, where the
//! park's kept.

pub(crate) mod bought;
mod brands;
mod cam;
mod city;
pub(super) mod data;
pub(crate) mod yours;
pub(super) mod control;
mod dress;
pub(super) mod flag;
#[cfg(test)]
mod gif;
pub(crate) mod gi;
mod hud;
mod lamps;
mod life;
mod lots;
pub(super) mod making;
mod outskirts;
mod park;
mod rig;
mod road;
mod shade;
mod shops;
mod signs;
mod street;
#[cfg(test)]
pub(super) mod tests;
mod traffic;
mod tricks;
mod trip;
mod yard;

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

/// The flag's cloth, where the graphics card's twins are listed (gpu.rs): `skate::worm`; and the yard's containers', a set's and the
/// card's.
pub(super) use flag::worm;
pub(super) use yard::{container, container_fine};
pub(super) use city::{city_facade, city_facade_fine};

use std::cell::{Cell, RefCell};
use std::f32::consts::{PI, TAU};
use std::sync::Arc;

use pms_skate::moves::{GRAVITY, watch};
use pms_skate::rig::{Pose, ch};
use pms_skate::world::{Frame as Park, Show, mid};
pub(crate) use pms_skate::world::{Ask, Mood};

use super::bumps::{Paint, Rows, Sc, halved};
use super::look::{self, Scene};
use pms_draw::solid::{Cam, Ctx, Frame, Mesh, Rgb, V3, all, color, cube, dot, noise};
use crate::tv::Canvas;
use rig::{Dress, Rig};

use super::moon::SUN_BIG;
/// The Sun's disc's color (and what the flare looks for, to see how much of it's drawn: `flare::shown`).
const SUN_DISC: Rgb = [255, 252, 240];

/// How far across the Sun's disc is from its middle, in the pixels of a picture whose camera has `big_f` (`Cam::big_f`): as big
/// as it is, but where that's two pixels or more, three at the least, so that the flare can see how much of it's drawn once the
/// picture's halved (`flare::shown`); a set's, a pixel or less, as it is.
fn sun_disc(big_f: f32) -> f32 {
    let r = SUN_BIG * big_f;
    if r >= 2.0 { r.max(3.0) } else { r }
}

/// The Sun as Earth leaves it, `big` from its middle to its edge as the picture has it (`sun_disc`): in strips across it, as far off as it's
/// drawn whole.
fn crescent(sky: &super::moon::Sky, big: f32, eye: V3) -> Mesh {
    use pms_draw::solid::{add, cross, mul, norm, sub};
    const STRIPS: usize = 28;
    let toward = sub(sky.sun, mul(sky.earth, dot(sky.sun, sky.earth)));
    let apart = dot(toward, toward).sqrt();
    let across = if apart > 1e-6 { norm(toward) } else { [1.0, 0.0, 0.0] };
    let up = cross(sky.earth, across);
    let mut out = Mesh::new();
    let at = |x: f32, y: f32| add(eye, mul(add(sky.earth, add(mul(across, x), mul(up, y))), 9000.0));
    // Where a strip `y` up from the middle begins, on its side toward Earth's middle, and ends.
    let ends = |y: f32| {
        let half = (big * big - y * y).max(0.0).sqrt();
        let limb = (sky.erad * sky.erad - y * y).max(0.0).sqrt();
        ((apart - half).max(limb), apart + half)
    };
    for i in 0..STRIPS {
        let y = |i: usize| (i as f32 / STRIPS as f32 * 2.0 - 1.0) * big;
        let (a, b) = (ends(y(i)), ends(y(i + 1)));
        if a.1 > a.0 || b.1 > b.0 {
            let pts = [at(a.0.min(a.1), y(i)), at(a.1, y(i)), at(b.1, y(i + 1)), at(b.0.min(b.1), y(i + 1))];
            let m = color(SUN_DISC).unlit();
            out.push(face(pts, mul(sky.earth, -1.0), m));
            out.push(face([pts[3], pts[2], pts[1], pts[0]], mul(sky.earth, -1.0), m));
        }
    }
    out
}

/// The picture with the Sun `gone` as much as it is behind Earth: all the light there is by then's been through its air, and is red. What
/// the lamps light stays as it is.
fn reddened(rows: &mut Rows, gone: f32) {
    if gone <= 0.0 {
        return;
    }
    for p in &mut rows.px {
        let bright = f32::from(p[0].max(p[1]).max(p[2]));
        let k = gone * (1.0 - bright / 190.0).clamp(0.0, 1.0);
        *p = [(p[0], 1.18), (p[1], 0.62), (p[2], 0.50)].map(|(v, by)| (f32::from(v) * (1.0 + (by - 1.0) * k)).min(255.0) as u8);
    }
}
const DUST: Rgb = [190, 190, 198];
/// How much of the light is everywhere.
const AMBIENT: f32 = 0.55;
/// How near the camera a rail's bar has to be to cast a shadow (shade.rs), how far before that its shadow fades out over, how many
/// rails cast them at the most (at 28 m one's a pixel or two wide), and how far round it its shadow can be seen when it can't; a
/// floodlight's mast's the same. And how wide a picture has to be for them: on a set's, a rail's a pixel or two wide close up, and its
/// shadow would cost a tenth more of the picture.
const RAILS: (f32, f32, usize, f32) = (28.0, 8.0, 5, 3.0);
const MASTS: (f32, f32, usize, f32) = (70.0, 15.0, 3, 30.0);
const RAILS_WIDE: usize = 320;

/// Space over the park through `cam`: the stars, and Earth as it is from the Moon then (moon.rs).
fn space(cam: &Cam, sky: &super::moon::Sky) -> Paint {
    Paint::Sky { cam: *cam, earth: Some(sky.globe), fine: super::fine::fine(), stars: false }
}

/// Which mood `s` has him in.
pub(crate) fn mood(s: &Scene) -> Mood {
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

/// How many claims for meteors there have been, and the most seconds with nobody falling: what the shopping channel says of them.
pub(crate) use bought::{claims, cleanest, hits};
// And what things are made with, for the shelves there.
pub(crate) use bought::{ball, limb};
pub(crate) use park::{face, quad};
pub(crate) use signs::letters;

// --- The game, for everybody ------------------------------------------------------------------------------------------------------

#[cfg(not(test))]
static SHOW: std::sync::Mutex<Option<Show>> = std::sync::Mutex::new(None);

/// The park at `ms` (since 1970, as the card's keys have its clock), with what there is to answer then: the one game, whoever asks,
/// so that every set and every feed shows the same.
fn frame_at(ms: i64, ask: &Ask) -> Arc<Park> {
    let [skate, trick] = control::told();
    let ask = Ask { skate, trick, ..*ask };
    let ms = control::clock(ms);
    #[cfg(not(test))]
    return SHOW.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get_or_insert_default().at(ms, &ask);
    // A test's own, or the others running beside it would have theirs begin again and again.
    #[cfg(test)]
    tests::SHOW.with_borrow_mut(|show| show.at(ms, &ask))
}

/// How far the home shot's tipped up for Earth this minute (as the light's steps have it: it's on a plate's key).
fn tip_now() -> f32 {
    cam::tip(super::moon::light_at(super::moon::sky_ms(super::earth::when())).earth.0)
}

/// The park as a set last showed it, carried with its moment.
#[derive(Clone, Default)]
pub struct Seen(Option<Arc<Park>>);

impl PartialEq for Seen {
    fn eq(&self, other: &Seen) -> bool {
        match (&self.0, &other.0) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (a, b) => a.is_none() && b.is_none(),
        }
    }
}

impl std::fmt::Debug for Seen {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(if self.0.is_some() { "a moment of the park" } else { "nothing yet" })
    }
}

/// What of the main program's picture is the skater's (look.rs's `Scene` carries it, so that whatever draws a scene again, the
/// feed, a frozen picture under WE'LL BE RIGHT BACK, draws the same): the moment, and what's happened that he answers.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Moment {
    /// When, in ms since 1970, as the set last stepped it.
    pub ms: i64,
    /// Whether it's moving (somebody's there to see it): a feed then moves between the set's steps, on its own clock.
    pub live: bool,
    /// What he's to answer: his mood, and when the tank last went up, it was flushed, and nothing had played for a while, if lately.
    pub ask: Ask,
    /// The session's score, flush to flush; and what the last flush banked, and when.
    pub score: i64,
    pub banked: Option<(i64, i64)>,
    /// What the day has him wear, as it has the bug: a Santa hat in December, an orange board at Halloween.
    pub season: Option<look::Season>,
    /// Without his HUD: frozen under WE'LL BE RIGHT BACK, whose words are set where the tank's number, the score and the trick are.
    pub bare: bool,
    /// The park then: what's drawn again when it isn't moving.
    pub seen: Seen,
}

impl Moment {
    /// The moment `ms`, live, for a set that shows it; `flush`, when the tank was last flushed, however long ago.
    pub(crate) fn live(ms: i64, ask: Ask, flush: Option<i64>, season: Option<look::Season>) -> Moment {
        let park = frame_at(ms, &ask);
        let (score, banked) = session(ms, park.said.total, flush);
        Moment { ms, live: true, ask, score, banked, season, bare: false, seen: Seen(Some(park)) }
    }

    /// The same, gone on to `ms` with no set to step it (a feed's live box beside a bump): the park's as it is then, and what he's
    /// made by then, not as the set last showed them.
    pub(crate) fn on_to(&mut self, ms: i64) {
        if ms > self.ms {
            let park = frame_at(ms, &self.ask);
            (self.ms, self.score, self.seen) = (ms, park.said.total, Seen(Some(park)));
        }
    }

    /// The same, held where it was: nobody's there to see it, or it's frozen.
    pub(crate) fn held(&self) -> Moment {
        Moment { live: false, ..self.clone() }
    }

    /// Whether he's at rest at his spot, and nobody's keys have the camera or the clock: his picture steps less often then.
    pub(crate) fn resting(&self) -> bool {
        self.seen.0.as_ref().is_some_and(|f| f.home && at_rest(f)) && !control::on()
    }

    /// Whether he's at his mug, while the urine processor distills: the station says whose it is.
    pub(crate) fn brewing(&self) -> bool {
        self.seen.0.as_ref().is_some_and(|f| f.doing.is_some_and(|(name, _)| name == "brew"))
    }

    /// Whether he's waving at the station, which is going over the house of whoever's watching: they're asked to as well.
    pub(crate) fn waving(&self) -> bool {
        self.ask.over.is_some() && self.seen.0.as_ref().is_some_and(|f| f.doing.is_some_and(|(name, _)| name == "flush"))
    }
}

/// Whether he's at his spot with nothing on.
fn at_rest(f: &Park) -> bool {
    f.said.left.is_none() && f.said.away.is_none() && f.doing.is_none_or(|(name, _)| matches!(name, "rest" | "hold"))
}

/// The session, flush to flush, as every set has it: the flush it began with, what he's made in it, and what the last one came to
/// and when that was banked.
struct Session {
    flush: Option<i64>,
    score: i64,
    banked: Option<(i64, i64)>,
}

thread_local! {
    /// On the sets' thread, where every set's picture is made.
    static SESSION: RefCell<Session> = const { RefCell::new(Session { flush: None, score: 0, banked: None }) };
}

/// The session's score at `ms`, he having made `total` since the last flush the game's been told of (`flush`); and what the last
/// flush banked, and when.
fn session(ms: i64, total: i64, flush: Option<i64>) -> (i64, Option<(i64, i64)>) {
    SESSION.with_borrow_mut(|s| {
        if s.flush != flush {
            if s.flush.is_some() || s.score > 0 {
                s.banked = Some((s.score, ms));
            }
            s.flush = flush;
        }
        s.score = total;
        (s.score, s.banked)
    })
}

// --- Drawn ------------------------------------------------------------------------------------------------------------------------

/// A moment of it, to be drawn: the park's people and what's said of them, and what's in the sky.
pub(super) struct Shot {
    park: Arc<Park>,
    /// When, on the game's clock (ms since 1970), for the road's traffic (road.rs); and seconds into the hour, for what goes by the
    /// clock alone: the flag's cloth, the sky's traffic, the town's lights.
    ms: i64,
    t: f32,
    /// The ISS going over: how far across (look.rs's `PASS_STEPS`).
    pass: Option<u8>,
    /// The mystery ship: which of its steps (look.rs's `UFO_STEPS`).
    ship: Option<u8>,
    /// How he's dressed for the day.
    dress: Dress,
    view: cam::View,
}

impl Shot {
    fn of(park: Arc<Park>, ms: i64) -> Shot {
        let view = cam::View::now(&park, tip_now());
        Shot { park, ms, t: ms.rem_euclid(3_600_000) as f32 / 1000.0, pass: None, ship: None, dress: Dress::default(), view }
    }

    /// Him, where he is in the park. While the ISS goes over and he's nothing on, he stands as he does to watch the sky, and his
    /// helmet follows it across.
    fn him(&self) -> Rig {
        let one = &self.park.people[0];
        let mut pose: Pose = one.pose;
        if let Some(step) = self.pass.filter(|_| self.park.home && one.riding && at_rest(&self.park)) {
            let f = f32::from(step) / f32::from(look::PASS_STEPS - 1);
            let k = (f * 6.0).min(1.0).min((1.0 - f) * 6.0).clamp(0.0, 1.0);
            pose = pose.mix(&watch(4.0).pose(2.0), k);
            pose.0[ch::HEAD_LOOK] += (0.9 - 1.8 * f) * k;
        }
        Rig::of(&pose).placed(&one.at)
    }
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

/// Sparks off his trucks, `age` seconds after they left `at` going `way`: a few, each its own way a little, white and then orange,
/// and out in a moment.
fn sparks(fr: &mut Frame, cam: &Cam, age: f32, at: V3, way: V3) {
    let seed = ((at[0] + at[2]) * 97.0) as i64;
    for i in 0..4i64 {
        let h = |k: i64| noise(&[i, k, seed]) as f32 / 255.0;
        let life = 0.12 + 0.22 * h(1);
        if age >= life {
            continue;
        }
        let v = [way[0] + 2.4 * (h(2) - 0.5), way[1] * (0.5 + h(3)), way[2] + 2.4 * (h(4) - 0.5)];
        let p = [at[0] + v[0] * age, (at[1] + v[1] * age - 4.9 * age * age).max(0.02), at[2] + v[2] * age];
        let k = age / life;
        fr.blob(cam, p, 0.022 * (1.0 - 0.5 * k), if k < 0.4 { [255, 246, 206] } else { [255, 176, 66] });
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
    static UNPLATED: Cell<bool> = const { Cell::new(false) };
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

/// Whether the park's own camera leaves him for something else that moves at `ms`: an eclipse, or a school trip.
pub(super) fn elsewhere(ms: i64) -> bool {
    super::moon::watching(ms).is_some() || trip::watching(control::clock(ms), [0.0; 3]).is_some()
}

/// The picture of `shot`, on a screen `sc`.
pub(super) fn draw(sc: &Sc, shot: &Shot) -> Rows {
    let cam = shot.view.cam(sc);
    let eye = shot.view.eye;
    let seen = |p: V3, r: f32| {
        let q = cam.to(p);
        if q[2] < -r {
            return false;
        }
        // How big the ball is in the picture, from how far its middle moves for its radius each way; and whether that's in it.
        let (w, h) = cam.size();
        let mid = cam.screen(p);
        let big = [[r, 0.0, 0.0], [0.0, r, 0.0], [0.0, 0.0, r]].iter().map(|d| { let e = cam.screen(pms_draw::solid::add(p, *d)); (e[0] - mid[0]).hypot(e[1] - mid[1]) }).fold(0.0f32, f32::max);
        q[2] < r * 2.0 || (mid[0] > -big && mid[0] < w + big && mid[1] > -big && mid[1] < h + big)
    };
    // The sky over the park this minute, and its light (moon.rs): the Sun's by day, Earth's by night; or the fake Sun's, of the
    // card's DEBOOG keys.
    let unix_ms = super::moon::sky_ms(super::earth::when());
    let sky = super::moon::Sky::at(unix_ms as f64 / 1000.0);
    let light = super::moon::light_now(unix_ms);
    // Global illumination (gi.rs), where it's on: the park lit by its lightmaps, whoever's in it by the probe at their middle.
    // (An eclipse's light, by the usual steps: it's baked again for each.)
    let baked = gi::ask(&super::moon::light_at(unix_ms), super::gi());
    // Him, unless he's in the porta-pod; and his helmet's lamps, in the park's darkest places (lamps.rs), their housings always, lit
    // as far as they're on.
    let one = &shot.park.people[0];
    let rig = shot.him();
    let mut him: Mesh = Vec::new();
    let mut helmet = None;
    // Who casts a shadow (shade.rs): him, and whoever else is on a board near enough to be seen, the nearest first.
    let mut bodies = Vec::new();
    if !one.hidden {
        rig::body(&rig, shot.dress, &mut him);
        rig::deck(&rig, shot.dress, &mut him);
        helmet = lamps::lamps(&rig, baked.as_deref(), &light);
        lamps::housings(&rig, helmet.map_or(0.0, |l| l.on), &mut him);
        let mut limbs = Vec::new();
        rig::limbs(&rig, true, &mut limbs);
        bodies.push(shade::Body::of(limbs, mid(one)));
    }
    let mut others: Vec<&pms_skate::world::Figure> = shot.park.people[1..].iter().filter(|o| !o.hidden && seen(mid(o), 4.0)).collect();
    others.sort_by(|a, b| { let far = |f: &pms_skate::world::Figure| { let d = pms_draw::solid::sub(mid(f), eye); dot(d, d) }; far(a).total_cmp(&far(b)) });
    for o in others {
        let mut limbs = Vec::new();
        rig::limbs(&Rig::of(&o.pose).placed(&o.at), o.board, &mut limbs);
        bodies.push(shade::Body::of(limbs, mid(o)));
    }
    // And the rails near enough for theirs to be seen, the nearest first, fading out further off: with the baked light, which leaves
    // them out (park.rs's `THIN`); in a picture big enough to see a rail in.
    let mut rails: Vec<(usize, f32)> = Vec::new();
    if baked.is_some() && sc.w >= RAILS_WIDE {
        // The floodlights' masts first, their shadows long and seen from far off, even when they aren't.
        for (mast, (far, fade, most, round)) in [(true, MASTS), (false, RAILS)] {
            let mut near: Vec<(f32, usize)> = park::THIN.iter().enumerate().filter(|(_, t)| t.mast == mast).map(|(i, t)| (t.from(eye), i)).filter(|&(d, i)| d < far && seen(park::THIN[i].mid, park::THIN[i].half() + round)).collect();
            near.sort_by(|a, b| a.0.total_cmp(&b.0));
            rails.extend(near.into_iter().take(most).map(|(d, i)| (i, ((far - d) / fade).clamp(0.0, 1.0))));
        }
    }
    // The traffic, the people along the road, the far lights blinking (dress.rs), and the city far off past the rim, the other way
    // from Earth (city.rs), where a camera looks that way.
    let mut rest: Mesh = Vec::new();
    let mut dots = Vec::new();
    traffic::traffic(shot.ms, shot.t, light.sun.1 < 0.5, (light.ambient + light.sun.1 * 0.6).min(1.0), eye, &seen, &mut rest, &mut dots);
    traffic::signals(shot.ms, &seen, &mut rest);
    traffic::far_lamps(1.0 - light.sun.1.clamp(0.0, 1.0), eye, &seen, &mut dots);
    street::walkers(shot.t, shot.ms, eye, &seen, &mut rest);
    let mut class: Mesh = Vec::new();
    trip::trip(shot.ms, mid(one), eye, &seen, &mut class, &mut bodies);
    dress::blinks(shot.t, &seen, &mut rest);
    outskirts::moving(shot.t, &seen, &mut rest);
    let bought = bought::bought(shot.t, &bought::Seen { eye, cuts: shot.park.cuts, ms: shot.ms, clean: shot.park.clean }, &seen, &mut bodies);
    // Those among the rest, the nearest first: the nearest have more of the lights cast their shadows, and there's room for so many. Not
    // him, who's always the first.
    let him_too = usize::from(!one.hidden);
    bodies[him_too..].sort_by(|a, b| { let far = |b: &shade::Body| { let d = pms_draw::solid::sub(b.mid, eye); dot(d, d) }; far(a).total_cmp(&far(b)) });
    let town = city::shows(&seen);
    if town {
        city::moving(shot.t, &seen, &mut rest);
    }
    // At his spot, where solid draws it (a set's, and the feed's with no graphics card), the park's a plate, and only who's in it is
    // drawn: unless his lamps are on, and light it.
    let platable = shot.view == cam::View::home(cam::tip(light.earth.0)) && !super::gpu::wanted() && !unplated();
    // The lights that move: his helmet's, and on the feed the cars' head and tail lights (traffic.rs's `lights`). On a set they're
    // the lenses alone (a pool of light on the road far off would be a pixel or two there), and on a plate too: they'd have the park
    // drawn whole every frame, for little.
    let mut spots = pms_draw::solid::Lamps::default();
    if let Some(h) = &helmet {
        h.spots(&mut spots);
    }
    if super::fine::fine() && !(platable && helmet.is_none()) {
        traffic::lights(shot.ms, shot.t, gi::lamplight(&light), eye, &mut spots);
    }
    let lamps = (spots.n > 0).then_some(spots);
    let ctx = Ctx { t: shot.t, light: Some(light), lamps, ..Ctx::default() };
    let round = |at: V3| Ctx { probe: baked.as_ref().map(|b| b.probe_at(at)), ..ctx };
    let park_ctx = Ctx { gi: baked.as_ref().map_or(0, |b| b.number), ..ctx };
    // The city, too far off for the park's lights or any that move.
    let town_ctx = Ctx { lamps: None, eye, ..ctx };
    let behind = space(&cam, &sky);
    let plated = platable && lamps.is_none();
    let mut fr = if plated {
        let kept = PLATE_S[usize::from(super::fine::fine())];
        let key = (sc.rw, sc.rh, super::fine::fine(), (shot.t / kept).floor() as i64, light.key(), park_ctx.gi);
        PLATE.with_borrow_mut(|plate| {
            if plate.as_ref().is_none_or(|p| p.key != key) {
                let t = key.3 as f32 * kept;
                let mut bare = sc.frame(behind);
                bare.draw_fixed(&park::PARK, &cam, AMBIENT, &Ctx { t, ..park_ctx });
                bare.draw_fixed(&park::FAR_ROAD, &cam, AMBIENT, &Ctx { t, ..town_ctx });
                let mut cloth: Mesh = Vec::new();
                flag::flag(t, &mut cloth);
                bare.draw(&cloth, &cam, AMBIENT, &Ctx { t, ..round(flag::POLE_AT) });
                *plate = Some(Plate { key, c: std::mem::take(&mut bare.c), z: std::mem::take(&mut bare.z) });
            }
            let (c, z) = plate.as_ref().map_or((Vec::new(), Vec::new()), |p| (p.c.clone(), p.z.clone()));
            Frame::of(sc.rw, sc.rh, c, z, vec![0; sc.rw * sc.rh])
        })
    } else {
        let mut fr = Frame::open(sc.rw, sc.rh, behind);
        fr.draw_fixed(&park::PARK, &cam, AMBIENT, &park_ctx);
        fr.draw_fixed(&park::FAR_ROAD, &cam, AMBIENT, &town_ctx);
        if town {
            // The city whole only on the graphics card: drawn by the processor, it's thousands of faces behind each other, and a set's
            // (cut to what shows over the park) is as good there as it can be seen.
            fr.draw_fixed(if super::fine::fine() && super::gpu::wanted() { &city::CITY } else { &city::CITY_SET }, &cam, AMBIENT, &town_ctx);
        }
        let mut cloth: Mesh = Vec::new();
        flag::flag(shot.t, &mut cloth);
        fr.draw(&cloth, &cam, AMBIENT, &round(flag::POLE_AT));
        fr
    };
    // Their shadows, on the park drawn so far (or its plate), not on what moves or on them.
    if let Some(shades) = shade::shades(&cam, &light, baked.as_deref(), &bodies, &rails) {
        fr.effect(shades);
    }
    fr.draw(&rest, &cam, AMBIENT, &round(mid(one)));
    if !class.is_empty() {
        fr.draw(&class, &cam, AMBIENT, &round(trip::whereabouts(shot.ms)));
    }
    for (what, at) in &bought {
        fr.draw(what, &cam, AMBIENT, &round(*at));
    }
    let mut who: Mesh = Vec::new();
    for other in &shot.park.people[1..] {
        // Right up against the camera, somebody would be all there was to see.
        if pms_draw::solid::sub(mid(other), eye).iter().map(|c| c * c).sum::<f32>() < 2.9 {
            continue;
        }
        who.clear();
        street::draw(other, eye, &seen, &mut who);
        if !who.is_empty() {
            fr.draw(&who, &cam, AMBIENT, &round(mid(other)));
        }
    }
    fr.draw(&him, &cam, AMBIENT, &round(mid(one)));
    if !plated {
        fr.behind(&behind);
    }
    if let Some(step) = shot.ship {
        let mut saucer: Mesh = Vec::new();
        let sample = ship(step, &mut saucer);
        fr.draw(&saucer, &cam, 0.7, &round(flag::POLE_AT));
        if let Some(at) = sample {
            fr.blob(&cam, at, 0.09, [246, 210, 46]);
        }
    }
    for p in &shot.park.puffs {
        match p.way {
            Some(way) => sparks(&mut fr, &cam, p.age, p.at, way),
            None => dust(&mut fr, &cam, p.age, p.at, p.much),
        }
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
    let (_, r, u, f, big_f) = cam.basis();
    let (cw, ch) = cam.size();
    for &(d, col, size) in sky.stars(unix_ms as f64 / 1000.0).iter() {
        let (x, y, z) = (dot(d, r), dot(d, u), dot(d, f));
        if z <= 0.1 || (x / z * big_f).abs() > cw / 2.0 + 2.0 || (y / z * big_f).abs() > ch / 2.0 + 2.0 {
            continue;
        }
        fr.blob(&cam, std::array::from_fn(|k| eye[k] + d[k] * 9000.0), size * z * 9000.0 / big_f, col);
    }
    if sky.sunlit < 1.0 {
        // What Earth leaves of it.
        let bright = Ctx { t: shot.t, ..Ctx::default() };
        fr.draw(&crescent(&sky, sun_disc(big_f) / big_f, eye), &cam, 1.0, &bright);
    } else if sky.sun[1] > -SUN_BIG {
        fr.sun(&cam, std::array::from_fn(|k| eye[k] + sky.sun[k] * 9000.0), 9000.0 * sun_disc(big_f) / big_f, SUN_DISC);
    }
    // A fisheye's bend.
    if shot.view.fish > 0.0 {
        fr.effect(pms_draw::solid::Effect::Lens { k: shot.view.fish });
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
    reddened(&mut rows, 1.0 - sky.sunlit);
    // And the Sun in the lens, with the sea's glint on Earth: as much as each is up, and isn't behind anything. Where the Sun's in
    // the picture, by how much of its disc got drawn there (each pixel of it hidden by whatever's in front, him, the crew, a car, a
    // tower: `Frame::sun`); and behind the park's own, by the way to it (`cam::clear`), as where it's out of the picture. (Not
    // through a fisheye, which moves it in the picture.)
    let drawn = if shot.view.fish > 0.0 { None } else { super::flare::shown(&rows, &cam, sky.sun, sun_disc(cam.big_f), SUN_DISC) };
    let much = if light.sun.1 > 0.0 && super::flare::reaches(&cam, sky.sun, sc.w, sc.h) { light.sun.1 * drawn.unwrap_or(1.0).min(cam::clear(eye, sky.sun, SUN_BIG)) } else { 0.0 };
    let glint = sky.globe.glint().filter(|(way, _)| super::flare::reaches(&cam, *way, sc.w, sc.h) && cam::first_hit(eye, std::array::from_fn(|k| eye[k] + way[k] * 600.0)).is_none());
    super::flare::flare(&mut rows, &cam, sky.sun, much, glint);
    rows
}

/// Where he is on a picture of `sc`'s size, as the camera has it, in its pixels (across, down), for what the HUD puts by him: the top
/// of him the highest of his helmet, his boots and his board (not his hands, which go up and down), over the middle of his helmet
/// and hips.
fn over_him(sc: &Sc, shot: &Shot) -> Option<hud::Him> {
    let rig = shot.him();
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

// --- The channel's picture ------------------------------------------------------------------------------------------------------

thread_local! {
    /// The card's own clock (ms since 1970), while its feed draws: between the set's steps, his picture moves on it.
    static CARD: Cell<Option<i64>> = const { Cell::new(None) };
}

/// `draw`, as the card has it at `ms` on its own clock.
pub(super) fn on_the_card<T>(ms: i64, draw: impl FnOnce() -> T) -> T {
    let was = CARD.replace(Some(ms));
    let out = draw();
    CARD.set(was);
    out
}

/// What the trick line says of `said`.
fn line(said: &pms_skate::world::Said) -> hud::Line {
    let ended = |landed: bool| said.ended.filter(|(b, _)| b.landed == landed).map(|(_, age)| age);
    hud::Line {
        names: said.combo.iter().map(|(i, _)| hud::Named { halves: i.halves, name: tricks::name(i.trick) }).collect(),
        ages: said.combo.iter().map(|(_, age)| *age).collect(),
        points: said.combo.iter().map(|(i, _)| i.points).sum(),
        landed: ended(true),
        bailed: ended(false),
        crash: said.bumped,
    }
}

/// The main program's picture of `s` on `c`: the park and him at its moment, the sky's visitors, the HUD (its graphics kept inside
/// `graphics`: left, top, width, height, on the card). Grey with the signal lost. The channel's own graphics go over it after
/// (look.rs's `overlay`).
pub(super) fn paint(c: &mut Canvas, s: &Scene, graphics: Option<(usize, usize, usize, usize)>) {
    let sc = Sc::new(c.w.max(1), c.h.max(1));
    // On the card, while it's live, the card's own clock: never behind the set's moment, nor more than a step of the set's ahead.
    let ms = match CARD.get().filter(|_| s.skate.live) {
        Some(card) => card.clamp(s.skate.ms, s.skate.ms + 600),
        None => s.skate.ms,
    };
    // A moment that isn't live is the one it was.
    let park = match &s.skate.seen.0 {
        Some(park) if !s.skate.live || ms == s.skate.ms => park.clone(),
        _ => frame_at(ms, &s.skate.ask),
    };
    let mut shot = Shot::of(park, control::clock(ms));
    let keys = control::now();
    match keys.camera {
        // What's just been bought for the park, first of all, for whoever bought it.
        control::Camera::Auto => {
            if s.skate.live && let Some((what, ago)) = crate::shop::unseen(ms) {
                shot.view = bought::opening(what, ago as f32 / 1000.0);
            } else if let Some((into, _)) = super::moon::watching(super::earth::when()) {
                shot.view = cam::View::eclipse(super::moon::light_at(super::moon::sky_ms(super::earth::when())).earth.0, into);
            } else if let Some(view) = trip::watching(shot.ms, mid(&shot.park.people[0])) {
                shot.view = view;
            }
        }
        control::Camera::Held(shoot) => shot.view = cam::View::held(&shot.park, shoot, shot.t, tip_now()),
        control::Camera::Free => shot.view = control::free(&keys, mid(&shot.park.people[0])),
        control::Camera::Fly => shot.view = control::flying(&keys, &shot.view),
    }
    (shot.pass, shot.ship) = (s.pass, s.ufo);
    shot.dress = Dress { santa_hat: s.skate.season == Some(look::Season::Santa), pumpkin_board: s.skate.season == Some(look::Season::Pumpkin) };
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
    let said = &shot.park.said;
    let pod = || shot.view.screen(&sc, mid(&shot.park.people[0])).map_or(1.0, |[x, _]| if x < sc.w as f32 / 2.0 { -1.0 } else { 1.0 });
    let more = hud::More {
        special: hud::Special { level: said.gauge, lit: said.lit },
        balance: said.balance.zip(over_him(&sc, &shot)),
        ridden: said.ridden,
        left: said.left,
        away: said.away.map(|k| (pod(), k)),
        home: shot.park.home,
    };
    hud::draw(&mut rows, &sc, s, &line(said), &more, graphics, ms);
    #[cfg(test)]
    let worded = super::gpu::cycles();
    for (px, col) in c.px.as_chunks_mut::<4>().0.iter_mut().zip(&rows.px) {
        *px = [col[2], col[1], col[0], 255];
    }
    #[cfg(test)]
    SPENT.set({
        let [a, b, c] = SPENT.get();
        [a + drawn - began, b + worded - drawn, c + super::gpu::cycles() - worded]
    });
}

#[cfg(test)]
thread_local! {
    /// The cycles this thread's spent in `paint` so far: on his 3D picture, on the HUD, and on the canvas after it.
    static SPENT: Cell<[u64; 3]> = const { Cell::new([0; 3]) };
}
