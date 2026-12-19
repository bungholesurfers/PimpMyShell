//! UNFLUSHED MYSTERIES, a show of PTV's (after the late-night true-mystery shows, not a frame of them): the night's real readings
//! as a case. Fog down the station's hall; the host in a trench coat and a fedora, lit from under his chin by his flashlight;
//! the facts, which are the desk's (news.rs): the last time the tank rose while the station slept (21:30 to 06:00 GMT, the crew's
//! night), or that nothing did, or did it; WE'LL BE RIGHT BACK; the reenactment, a silhouette floating down a dark hall to the
//! bathroom's hatch, the flashlight sweeping, the toilet's glow at the end; and the plea, a number to call. PTV's sting. 29 s.
//!
//! It goes online for nothing: what it knows is what the news has heard of the tank, the readings the station already gives.

use std::sync::LazyLock;

use super::Now;
use super::bumps::{PEE, Pose, Prop, Rows, Sc, WHITE, astronaut, held, solid, with};
use super::crib::{BULKHEAD, HALL, handheld, hatch};
use super::reel::{self, Reel};
use pms_draw::solid::{Cam, Ctx, Effect, Face, Frame, Mesh, Rgb, Side, add, all, color, cube, ease, lerp, mix, noise, one, place, shade};
use super::throne::worn;
use crate::lang::ptv_shows as t;

/// The fog's teal, and the trench coat's tan.
const FOG: Rgb = [24, 70, 74];
const TAN: Rgb = [176, 146, 98];
const LENGTH: f32 = 29.0;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Shot {
    Title,
    Host,
    Facts,
    Reenact,
    Plea,
    Sting,
}

/// Its shots, from when, and how many pictures a second: the fog's slow, the host's mostly still, the reenactment's what moves.
/// Under YOU ARE WATCHING (from the host to the act break) none slower than five a second, so that it rides in their pictures.
const CUES: [(f32, f32, Shot); 6] = [(0.0, 4.0, Shot::Title), (3.0, 5.0, Shot::Host), (8.0, 5.0, Shot::Facts), (15.0, 6.0, Shot::Reenact), (22.5, 2.0, Shot::Plea), (27.5, 15.0, Shot::Sting)];

/// The show, with the case as it was when it began: the night's last rise (when, in seconds since 1970, and by how much), if
/// there was one.
#[derive(Clone)]
struct Mystery {
    case: Option<(i64, f32)>,
}

/// UNFLUSHED MYSTERIES, now, with an act break before the reenactment, where the ads play (ads.rs).
pub(crate) fn unflushed(now: &Now) -> Box<dyn super::Bump> {
    let show = Mystery { case: super::news::last_night(super::unix()) };
    if super::ads_on() { reel::broken("unflushed", show, start(Shot::Reenact), super::ads::act_break(now)) } else { reel::roll(show) }
}

fn start(shot: Shot) -> f32 {
    CUES.iter().find(|c| c.2 == shot).map_or(0.0, |c| c.0)
}

impl Reel for Mystery {
    type Shot = Shot;

    fn cues(&self) -> &'static [(f32, f32, Shot)] {
        &CUES
    }

    fn length(&self) -> f32 {
        LENGTH
    }

    /// Over the host and the facts, done before the act break.
    fn marquee(&self) -> Option<(f32, crate::lang::ptv::Id)> {
        Some((3.2, crate::lang::ptv::SHOW_UNFLUSHED))
    }

    fn draw(&self, shot: Shot, t: f32, sc: &Sc) -> Rows {
        let when = start(shot) + t;
        let c = Ctx { t: when, f: (when * 15.0) as i64, ..Ctx::default() };
        match shot {
            Shot::Title => title(sc, t, when, &c),
            Shot::Host => host_shot(sc, t, when, &c, t::MYST_CASE.t(), [0.9, 2.2, 3.4].iter().filter(|s| t >= **s).count()),
            Shot::Facts => facts(sc, t, when, self.case, &c),
            Shot::Reenact => reenact(sc, t, when, &c),
            Shot::Plea => {
                let (words, n) = if t < 2.4 { (t::MYST_HELP.t(), usize::from(t >= 0.4) * 2) } else { (t::MYST_CALL.t(), 2) };
                host_shot(sc, t, when, &c, words, n)
            }
            Shot::Sting => super::crib::sting(sc, t, &c),
        }
    }
}

/// Fog, by how far each pixel's surface is: teal, thicker further off; and grey puffs of it drifting `when` seconds in.
fn fog(fr: &mut Frame, cam: &Cam, when: f32, thick: f32) {
    fr.effect(Effect::Fog { thick, col: FOG });
    for i in 0..10i64 {
        let (a, b, d) = (noise(&[i, 71]) as f32 / 255.0, noise(&[i, 72]) as f32 / 255.0, noise(&[i, 73]) as f32 / 255.0);
        let p = [-1.2 + 2.4 * ((a + when * 0.05 * (0.5 + b)) % 1.0), 0.3 + 1.7 * b, 0.5 + 3.0 * d];
        fr.blob(cam, p, 0.3 + 0.2 * d, mix([92, 110, 112], FOG, 0.3 + 0.5 * d));
    }
}

/// Down the station's hall, at night, in the fog: the camera pushing in, slowly.
fn hall(sc: &Sc, when: f32, c: &Ctx) -> Frame {
    let z = -2.4 + when * 0.12;
    let cam = sc.cam([0.1, 1.2, z], [0.0, 1.1, z + 3.0], 55.0);
    let mut fr = sc.frame(solid([10, 14, 18]));
    fr.draw(&HALL, &cam, 0.25, c);
    fog(&mut fr, &cam, when, 0.45);
    fr
}

/// The title, in the fog: the show's name, a line at a time, white in its glow.
fn title(sc: &Sc, t: f32, when: f32, c: &Ctx) -> Rows {
    let mut rows = reel::done(&hall(sc, when, c), sc);
    let lines = reel::lines(t::MYST_TITLE.t());
    let d = sc.dot;
    let y0 = (rows.h - (lines.len() as i64 * 9 - 4) * d) / 2 - 3 * d;
    for (i, line) in lines.iter().enumerate() {
        if t >= 0.3 + 0.6 * i as f32 {
            rows.text(line, y0 + i as i64 * 9 * d, if i == 0 { WHITE } else { [170, 220, 214] }, d, None, Some([6, 30, 34]));
        }
    }
    rows
}

/// His fedora, on the helmet.
static FEDORA: LazyLock<Mesh> = LazyLock::new(|| {
    let mut m = cube([-0.33, 0.4, -0.33], [0.33, 0.45, 0.33], all(color([92, 70, 48])), false);
    m.extend(cube([-0.22, 0.45, -0.22], [0.22, 0.64, 0.22], all(color([92, 70, 48])), false));
    m.extend(cube([-0.225, 0.45, -0.225], [0.225, 0.5, 0.225], all(color([30, 24, 20])), false));
    m
});

/// His trench coat, belted, its collar up, down to his knees.
static COAT: LazyLock<Mesh> = LazyLock::new(|| {
    let tan = all(color(TAN));
    let mut m = cube([-0.28, 0.32, -0.2], [0.28, 1.3, 0.41], &tan, false);
    m.extend(cube([-0.285, 0.76, -0.205], [0.285, 0.82, 0.415], all(color([110, 86, 52])), false));
    m.extend(cube([-0.27, 1.22, -0.12], [0.27, 1.42, 0.3], one(Side::Front, color(shade(TAN, 0.8)), color(TAN)), false));
    m
});

/// A flashlight, in his hand, pointing up.
static TORCH: LazyLock<Mesh> = LazyLock::new(|| {
    let mut m = cube([-0.035, -0.1, -0.035], [0.035, 0.1, 0.035], all(color([40, 40, 46])), false);
    m.extend(cube([-0.05, 0.1, -0.05], [0.05, 0.14, 0.05], all(color([255, 250, 210]).unlit()), false));
    m
});

/// The host: in his coat and hat, his flashlight under his chin, lit from below by it and nothing else; saying the first `n`
/// lines of `words`.
fn host_shot(sc: &Sc, t: f32, when: f32, c: &Ctx, words: &str, n: usize) -> Rows {
    let cam = handheld(sc, [0.2, 1.78, -1.45], [0.0, 1.95, 0.0], when);
    let a = 1.05;
    let pose = Pose { yaw: -0.15, arms: [(a, 0.0), (0.2, 0.15)], prop: Prop::None, nod: 0.1 + 0.04 * (when * 1.7).sin(), look: 0.08 * (when * 0.9).sin(), ..Pose::default() };
    let pos = [0.0, 0.0, 0.0];
    let mut m = astronaut(pos, &pose);
    m.extend(worn(&pose, pos, &FEDORA, &COAT));
    m.extend(worn(&pose, pos, &[], &place(&TORCH, [1.0; 3], [-0.25, 0.0, 0.0], add(held(a), [0.0, 0.05, 0.0]))));
    let mut fr = sc.frame(solid([8, 10, 14]));
    fr.draw(&with(HALL.clone(), m), &cam, 0.5, c);
    fog(&mut fr, &cam, when, 0.22);
    let mut rows = super::crib::lens(fr, sc);
    let [x, y, z] = cam.screen([0.0, 1.6, -0.2]);
    if z > 0.1 {
        reel::flashlight(&mut rows, x / 2.0, y / 2.0, 17.0 * sc.s);
    }
    rows.bug(sc.t);
    if n > 0 && t >= 0.2 {
        reel::top(&mut rows, sc, words, n);
    }
    rows
}

/// The facts, in the fog: the night's last rise, when and by how much, and the crew asleep; or the tank did nothing, or did it.
/// Cleared off before the act break, which freezes on the fog.
fn facts(sc: &Sc, t: f32, when: f32, case: Option<(i64, f32)>, c: &Ctx) -> Rows {
    let mut rows = reel::done(&hall(sc, when, c), sc);
    let (first, second) = match case {
        Some((at, by)) => (t::MYST_ROSE.with(&[("time", &super::news::clock(at, 0)), ("n", &(by.round().max(1.0) as i64))]), t::MYST_ASLEEP.t().to_string()),
        None => (t::MYST_NOTHING.t().to_string(), t::MYST_DID_IT.t().to_string()),
    };
    let words = if t < 3.2 { first } else { second };
    let shown = if t < 0.4 || t >= 6.4 { 0 } else { 3 };
    let lines = reel::lines(&words);
    let y = (rows.h - (lines.len().min(shown) as i64 * 7 - 2) * sc.said) / 2 - 2 * sc.said;
    reel::caption(&mut rows, sc, &words, shown, y);
    rows
}

/// A figure, as a reenactment has one: black, nothing of it lit.
fn silhouette(mesh: Mesh) -> Mesh {
    mesh.into_iter().map(|f| Face { mat: color([6, 6, 8]).unlit(), ..f }).collect()
}

/// The reenactment: a dark hall, a black figure floating down it to the bathroom's hatch, the flashlight sweeping after it, and
/// the toilet's glow at the end; hand-held, through a wide lens; REENACTMENT on a lower third.
fn reenact(sc: &Sc, t: f32, when: f32, c: &Ctx) -> Rows {
    let k = ease(t / 7.0);
    let w = reel::handheld(when, 1.6);
    let eye = add(lerp([0.3, 1.25, -2.8], [0.15, 1.2, -1.6], k), w);
    let cam = sc.cam(eye, [0.0, 1.0, 1.5], 72.0);
    let drift = lerp([-0.35, 0.15, -1.2], [0.0, 0.25, 0.45], ease(t / 6.0));
    let figure = silhouette(astronaut(drift, &Pose { yaw: std::f32::consts::PI, arms: [(0.5, 0.3), (0.6, 0.25)], prop: Prop::None, legs: Some([(0.2, -0.4), (-0.15, -0.2)]), sway: 0.05 * (when * 1.3).sin(), ..Pose::default() }));
    let mut fr = sc.frame(solid([6, 8, 10]));
    fr.draw(&with(with(with(HALL.clone(), BULKHEAD.clone()), hatch(1.75 * ease((t - 1.0) / 1.5))), figure), &cam, 0.2, c);
    // Through the hatch, once it's open, the toilet's glow.
    let glow = ease((t - 2.0) / 3.0);
    if glow > 0.0 {
        for (i, r) in [0.5f32, 0.32, 0.18].into_iter().enumerate() {
            fr.blob(&cam, [0.05, 0.85, 1.6 + 0.01 * i as f32], r * (0.6 + 0.4 * glow), mix([40, 34, 10], PEE, glow * (0.5 + 0.25 * i as f32)));
        }
    }
    reel::fisheye(&mut fr, 0.3);
    let mut rows = reel::done(&fr, sc);
    // The flashlight, sweeping after it.
    let sweep = (t * 1.1).sin();
    let [fx, fy, _] = cam.screen(add(drift, [0.4 * sweep, 1.1 + 0.2 * (t * 1.7).cos(), 0.0]));
    reel::flashlight(&mut rows, fx / 2.0, fy / 2.0, 13.0 * sc.s);
    rows.bug(sc.t);
    lower_third(&mut rows, sc, t::MYST_REENACT.t());
    rows
}

/// A lower third, as the main program's: a black band over the bug, a red rule along its top, its word in white.
fn lower_third(rows: &mut Rows, sc: &Sc, word: &str) {
    let d = sc.t;
    let word = word.trim().to_uppercase();
    let (left, _, _, foot) = super::bumps::graphics(rows.w, rows.h);
    let (x0, top) = (left + 2 * d, foot - 19 * d);
    let right = x0 + super::look::text_width(&word, d) + 4 * d;
    for y in top..top + 9 * d {
        for x in x0..right {
            let col = if y < top + d { super::bumps::RED } else { shade(rows.get(x, y), 0.16) };
            rows.set(x, y, col);
        }
    }
    rows.text(&word, top + 3 * d, WHITE, d, Some(x0 + 2 * d), None);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_cues_run_in_order_and_it_ends() {
        assert!(CUES.windows(2).all(|w| w[0].0 < w[1].0));
        assert!(CUES.last().is_some_and(|c| c.0 < LENGTH));
    }

    #[test]
    fn it_plays_through_holding_still_between_pictures() {
        for case in [None, Some((1_000_000, 3.4))] {
            reel::try_out_between(Mystery { case }, 80, 165);
            let (with, without) = (reel::sent(Mystery { case }), reel::sent(reel::Unwatched(Mystery { case })));
            assert!(with >= without && with <= without + 10, "{with} against {without}");
            println!("{case:?}: {with} pictures");
        }
    }

    #[test]
    fn the_facts_are_the_nights_and_done_before_the_act_break() {
        let at = |case: Option<(i64, f32)>, s: f32| reel::picture(&Mystery { case }, (s * 15.0) as usize, 85, 48);
        assert_ne!(at(None, 9.0), at(Some((23 * 3600 + 600, 3.0)), 9.0), "the case is the night's");
        assert_eq!(at(None, 14.9), reel::picture(&Unworded, (14.9 * 15.0) as usize, 85, 48), "the fog alone, frozen for the break");
        use crate::lang::ptv as p;
        for language in 0..pms_lang::LANGUAGES.len() {
            for (w, h) in [(85, 48), (107, 60), (128, 72), (170, 96), (64, 48)] {
                let sc = Sc::new(w, h);
                let long = (1..).find(|n| reel::crawl_at(&sc, p::WATCHING.of(language), p::SHOW_UNFLUSHED.of(language), *n).is_none()).unwrap();
                assert!(3.2 + long as f32 / 15.0 <= start(Shot::Reenact), "{w}x{h}: {long}");
            }
        }
    }

    /// The facts' shot, without its words.
    struct Unworded;

    impl Reel for Unworded {
        type Shot = Shot;
        fn cues(&self) -> &'static [(f32, f32, Shot)] {
            &CUES
        }
        fn length(&self) -> f32 {
            LENGTH
        }
        fn draw(&self, shot: Shot, t: f32, sc: &Sc) -> Rows {
            let when = start(shot) + t;
            reel::done(&hall(sc, when, &Ctx { t: when, f: (when * 15.0) as i64, ..Ctx::default() }), sc)
        }
    }
}
