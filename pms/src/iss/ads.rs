//! PTV's ad breaks, on Number One: two ads, a beat of black between them, and now and then Spaceman Sal's catchphrase to end
//! on, after WE'LL BE RIGHT BACK (mod.rs). Every product and character is PTV's own, parodies as the shows are: DRIP & FLOAT
//! ATTORNEYS (the 1-800 lawyer, OBJECTION!); MADAME P'S PSYCHIC TANK LINE, who's always right, as she's reading the telemetry;
//! SPACEMAN SAL'S PRE-OWNED WATER, the 80s used-car lot on the moon, selling the station's recycled water (I'D BUY THAT FOR A
//! DOLLAR!); THE SOYUZ BROUGHAM, the slick car commercial; RECYCLO-ADE, the sports drink that's been drunk before; and DON'T
//! GO!, the family board game where the last to go wins.
//!
//! A break is a show (`SHOWS`, "break"), on the clock at every junction there's room for (`CLOCK`); and PIMP MY THRONE and CRIB
//! IN ORBIT have one ad in an act break of their own (`act_break`). The ads are dealt round the deck without repeats, by the day
//! and which break it is: a break never has the same ad twice, nor the show its feature's break had just before.
//!
//! Each ad is a reel (reel.rs): shots, each moving at its own few pictures a second or held, and a picture sent only when it's
//! moved. What each costs, in pictures: the lawyer about 11, Madame P 13, Sal 72, the Soyuz 86, Recyclo-ade 53, DON'T GO! 57.

use std::cell::RefCell;
use std::sync::LazyLock;
use std::sync::atomic::{AtomicU64, Ordering};

use super::bumps::{GOLD, INK, MOON, NAVY, PEE, Pose, Prop, RED, Rows, Sc, WHITE, astronaut, halved, held, sky, solid, sunburst, with};
use super::look::Scene;
use super::news::{self, Hair, Look, MELLOW};
use super::reel::{self, Reel, Water};
use pms_draw::solid::{Cam, Ctx, Frame, Mesh, Rgb, Side, V3, add, all, at, color, cube, ease, mix, noise, norm, one, place, shade, textured, turn};
use super::throne::{Kit, commode, worn};
use super::{BREAK, Black, Bump, CLOCK, Chain, Now, Prog, SLOT_GRACE, When, deal_of, hash};
use crate::feed::fonts::{CONDENSED, Cast, Cut, NORMAL};
use crate::lang::ptv_ads as t;
use crate::tv::glyph;

/// The beat of black between two ads.
const GAP_MS: i64 = 250;
/// A break asked for by hand, off the clock: the run's own, counted, so each is another pair.
static ASKED: AtomicU64 = AtomicU64::new(0);

/// What the ads know of the station, as it was when the break began: its water; whether its signal's lost; when it'll be empty,
/// while it drains, as a time of day here; and the main program's scene, for the tank in the crystal ball.
#[derive(Clone)]
pub(super) struct Spot {
    pub water: Water,
    pub lost: bool,
    pub empty_by: Option<String>,
    pub scene: Scene,
}

impl Spot {
    pub(super) fn of(now: &Now) -> Spot {
        let at = super::unix();
        Spot {
            water: Water::of(now),
            lost: now.reading.as_ref().is_some_and(|r| r.signal == Some(false)),
            empty_by: now.empty_at.filter(|e| *e > at).map(|e| news::clock(e, news::offset())),
            scene: super::scene(now, None, at),
        }
    }
}

/// An ad: its name, and what plays it.
pub(super) struct Ad {
    pub name: &'static str,
    pub play: fn(&Spot) -> Box<dyn Bump>,
}

/// The deck. Another sponsor is a line here.
pub(super) const ADS: [Ad; 6] = [
    Ad { name: "law", play: law },
    Ad { name: "psychic", play: psychic },
    Ad { name: SAL, play: sal_ad },
    Ad { name: "soyuz", play: soyuz_ad },
    Ad { name: "elixir", play: elixir },
    Ad { name: "dont-go", play: dont_go },
];
const SAL: &str = "sal";

// --- Their words, on the feed ---------------------------------------------------------------------------------------------------
// Each sponsor's words set as its own agency would have set them on a 2000s break, in Windows' faces (fine.rs's `set_in`, the
// feed only), where PTV's own shows keep the channel's round strokes: the 1-800 lawyer's trusted serif; the psychic line's book
// face; the used-car lot shouting in Impact; the luxury car's spaced capitals; the sports drink's heaviest sans. DON'T GO! keeps
// the round strokes, as a board game's ad set its words in a fat round face. The set's dots are as they were.

static LAWYER_FACE: Cast = Cast { role: "PTV's ads, the lawyer", cuts: &[Cut::new("Times New Roman", 700, NORMAL), Cut::new("Georgia", 700, NORMAL), Cut::new("Arial", 700, NORMAL)], track: 0.02 };
static SEER_FACE: Cast = Cast { role: "PTV's ads, the psychic", cuts: &[Cut::new("Palatino Linotype", 700, NORMAL), Cut::new("Georgia", 700, NORMAL), Cut::new("Times New Roman", 700, NORMAL)], track: 0.03 };
static LOT_FACE: Cast = Cast { role: "PTV's ads, the car lot", cuts: &[Cut::new("Impact", 400, CONDENSED), Cut::new("Arial", 900, NORMAL)], track: 0.02 };
static LUXURY_FACE: Cast = Cast { role: "PTV's ads, the luxury car", cuts: &[Cut::new("Georgia", 400, NORMAL), Cut::new("Times New Roman", 400, NORMAL), Cut::new("Arial", 400, NORMAL)], track: 0.12 };
static SPORT_FACE: Cast = Cast { role: "PTV's ads, the sports drink", cuts: &[Cut::new("Arial", 900, NORMAL), Cut::new("Impact", 400, CONDENSED)], track: 0.0 };

fn law(_: &Spot) -> Box<dyn Bump> {
    reel::roll(Law)
}

fn psychic(spot: &Spot) -> Box<dyn Bump> {
    reel::roll(Psychic { spot: spot.clone() })
}

fn sal_ad(_: &Spot) -> Box<dyn Bump> {
    reel::roll(Sal)
}

fn soyuz_ad(_: &Spot) -> Box<dyn Bump> {
    reel::roll(Brougham)
}

fn elixir(spot: &Spot) -> Box<dyn Bump> {
    reel::roll(Elixir { tank: spot.water.urine })
}

fn dont_go(_: &Spot) -> Box<dyn Bump> {
    reel::roll(DontGo)
}

/// How many breaks an hour has.
fn breaks() -> i64 {
    CLOCK.iter().filter(|(_, p)| *p == Prog::Show(BREAK)).count() as i64
}

thread_local! {
    /// The day and turn of the last break this thread made, for a twin of it (`pod_again`).
    static DEALT: std::cell::Cell<Option<(i64, i64)>> = const { std::cell::Cell::new(None) };
}

/// A break, now: the clock's, as it's due, or one asked for.
pub(crate) fn pod(now: &Now) -> Box<dyn Bump> {
    let when = When::now();
    let turn = pod_turn(&when, || ASKED.fetch_add(1, Ordering::Relaxed) as i64);
    DEALT.set(Some((when.day, turn)));
    pod_of(&Spot::of(now), when.day, turn)
}

/// The day and turn of the break this thread last made (`pod`), if it's made one.
pub(crate) fn last_dealt() -> Option<(i64, i64)> {
    DEALT.get()
}

/// The break dealt on `day` at `turn` again, as `now` had it: the twin of one `pod` made, the same two ads, whoever asked for it and
/// however long after.
pub(crate) fn pod_again(now: &Now, (day, turn): (i64, i64)) -> Box<dyn Bump> {
    pod_of(&Spot::of(now), day, turn)
}

/// Which of the day's breaks it is: the clock's each its own (`hour * breaks() + k`); one asked for by hand, off the clock, the
/// next of the run's own after those.
fn pod_turn(when: &When, asked: impl FnOnce() -> i64) -> i64 {
    let i = when.slot();
    if CLOCK[i].1 == Prog::Show(BREAK) && when.second - CLOCK[i].0 < SLOT_GRACE {
        return when.hour * breaks() + CLOCK[..i].iter().filter(|(_, p)| *p == Prog::Show(BREAK)).count() as i64;
    }
    24 * breaks() + asked()
}

/// The two ads of break `pod` on `day`: dealt round the deck, which has an even number, so never the same twice in a break.
pub(super) fn pod_ads(day: i64, pod: i64) -> [usize; 2] {
    [deal_of(ADS.len(), day, pod * 2, 7), deal_of(ADS.len(), day, pod * 2 + 1, 7)]
}

fn pod_of(spot: &Spot, day: i64, pod: i64) -> Box<dyn Bump> {
    let [a, b] = pod_ads(day, pod);
    let mut parts = vec![(ADS[a].play)(spot), Black::of(GAP_MS), (ADS[b].play)(spot)];
    // One break in three ends on Sal's catchphrase, but for one he's just said it in.
    if hash(&[day, pod, 39]).is_multiple_of(3) && ADS[b].name != SAL {
        parts.push(Black::of(GAP_MS));
        parts.push(sal_sting());
    }
    Chain::of(parts)
}

/// Sal's catchphrase alone, to end a break on: the catch shot, as it is in his ad.
fn sal_sting() -> Box<dyn Bump> {
    reel::roll_range(Sal, CATCH, CATCH + 1.6)
}

/// The ad in a show's act break, now.
pub(crate) fn act_break(now: &Now) -> Box<dyn Bump> {
    let when = When::now();
    (ADS[act_ad(when.day, when.hour)].play)(&Spot::of(now))
}

/// The ad in the `hour`th hour's show: not one the feature's break, just before it, had.
fn act_ad(day: i64, hour: i64) -> usize {
    let feature = CLOCK.iter().position(|(_, p)| *p == Prog::Feature).unwrap_or(0);
    let k = (CLOCK[..feature].iter().filter(|(_, p)| *p == Prog::Show(BREAK)).count() as i64 - 1).max(0);
    let near = pod_ads(day, hour * breaks() + k);
    let n = ADS.len() as i64;
    (0..n).map(|i| deal_of(ADS.len(), day, hour * n + i, 8)).find(|a| !near.contains(a)).unwrap_or(0)
}

// --- What the ads share -----------------------------------------------------------------------------------------------------

/// The lines of a caption, of what's in lang/, joined: for one that grows a line later.
fn joined(texts: &[&str]) -> String {
    texts.join("\n")
}

/// A card all one color with `text` in the middle of it, at the captions' size, its lines seven dots apart.
fn card(sc: &Sc, bg: Rgb, text: &str, first: Rgb) -> Rows {
    let mut rows = reel::flat(sc, bg);
    let lines = reel::lines(text);
    let d = sc.said;
    let y0 = (rows.h - (lines.len() as i64 * 7 - 2) * d) / 2;
    for (i, line) in lines.iter().enumerate() {
        rows.text(line, y0 + i as i64 * 7 * d, if i == 0 { first } else { WHITE }, d, None, Some(INK));
    }
    rows
}

/// A starburst badge, as a sale's sticker: `points` points round (`cx`, `cy`), `r` out to their tips.
fn starburst(rows: &mut Rows, cx: i64, cy: i64, r: f32, points: f32, col: Rgb) {
    let reach = r.ceil() as i64 + 1;
    // On the feed, its edge smooth.
    if super::fine::fine() {
        return reel::smooth_shape(rows, (cx - reach, cy - reach, cx + reach + 1, cy + reach + 1), |px, py| {
            let (fx, fy) = (px - cx as f32, py - cy as f32);
            let edge = r * (0.72 + 0.28 * ((fy.atan2(fx) * points).cos() * 0.5 + 0.5));
            [(col, (edge - fx.hypot(fy) + 0.5).clamp(0.0, 1.0))]
        });
    }
    for y in -reach..=reach {
        for x in -reach..=reach {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            let a = fy.atan2(fx);
            let edge = r * (0.72 + 0.28 * ((a * points).cos() * 0.5 + 0.5));
            if fx.hypot(fy) <= edge {
                rows.set(cx + x, cy + y, col);
            }
        }
    }
}

/// `text` typed on, `n` letters of it so far: each line where it'll be when it's all there, from `y`; kept to title safe on the feed,
/// as a caption is (reel.rs's `caption`).
fn typed(rows: &mut Rows, sc: &Sc, text: &str, n: usize, y: i64, col: Rgb) {
    let (_, top, _, foot) = super::bumps::graphics(rows.w, rows.h);
    let y = if y < rows.h / 2 { y + top } else { y - (rows.h - foot) };
    let mut left = n;
    for (k, line) in reel::lines(text).iter().enumerate() {
        let shown: String = line.chars().take(left).collect();
        left = left.saturating_sub(line.chars().count());
        let x = (rows.w - news::text_width(line, sc.said)) / 2;
        rows.text(&shown, y + k as i64 * 7 * sc.said, col, sc.said, Some(x), Some(INK));
    }
}

/// A point on the picture, as the frame (at twice the screen's size) has it, on the screen's pixels.
fn on_screen(cam: &Cam, p: V3) -> Option<(i64, i64, f32)> {
    let [x, y, z] = cam.screen(p);
    (z > 0.05).then_some(((x / 2.0) as i64, (y / 2.0) as i64, z))
}

// --- A4. DRIP & FLOAT ATTORNEYS -------------------------------------------------------------------------------------------------
// The 1-800 lawyer, behind his desk in front of his law books: a slow push in, a crash zoom onto the finger he points at us.

const LAWYER: Look = Look { skin: [222, 178, 140], hair: [44, 32, 26], style: Hair::Slick, jacket: [112, 114, 124], shirt: [196, 28, 40], rolled: false };

/// Law books: spines in browns and maroons, gold bands, on shelves.
pub(super) fn books(_: &Ctx, _: [i32; 2], _u: f32, _v: f32, o: V3) -> Rgb {
    let shelf = 0.42;
    let (row, fy) = ((o[1] / shelf).floor() as i64, (o[1] / shelf).rem_euclid(1.0));
    if fy < 0.1 {
        return [62, 40, 24];
    }
    let x = o[0] * 11.0 + row as f32 * 3.7;
    let (spine, fx) = (x.floor() as i64, x.rem_euclid(1.0));
    let n = noise(&[spine, row, 13]);
    let tall = 0.62 + (n % 5) as f32 * 0.06;
    if fx < 0.07 || fy > tall {
        return [30, 18, 12];
    }
    if (fy - 0.3).abs() < 0.035 || (fy - (tall - 0.12)).abs() < 0.035 {
        return [206, 164, 70];
    }
    let base = [[112, 34, 30], [86, 48, 28], [122, 66, 32], [64, 26, 36], [98, 32, 46]][n as usize % 5];
    shade(base, 0.85 + (n % 3) as f32 * 0.08)
}

/// A wooden desk's front: panels.
pub(super) fn law_desk(_: &Ctx, _: [i32; 2], u: f32, v: f32, _o: V3) -> Rgb {
    let inset = (u * 4.0).rem_euclid(1.0);
    if v > 0.9 || v < 0.08 || !(0.1..0.9).contains(&inset) { [74, 44, 26] } else { [98, 60, 34] }
}

static LAW_SET: LazyLock<Mesh> = LazyLock::new(|| {
    let mut set = cube([-2.6, 0.0, -0.95], [2.6, 0.78, -0.35], move |s| Some(match s {
        Side::Front => textured(law_desk),
        Side::Top => color([126, 82, 50]),
        _ => color([70, 42, 26]),
    }), false);
    set.extend(cube([-5.0, -1.0, 1.2], [5.0, 4.0, 1.3], one(Side::Front, textured(books).unlit(), color([30, 18, 12])), false));
    set
});

#[derive(Clone, Copy, PartialEq, Debug)]
enum LawShot {
    Desk,
    Entitled,
    Zoom,
    Objection,
    End,
}

const LAW_CUES: [(f32, f32, LawShot); 5] = [(0.0, 1.5, LawShot::Desk), (2.0, 0.0, LawShot::Entitled), (3.5, 15.0, LawShot::Zoom), (3.8, 0.0, LawShot::Objection), (4.8, 0.0, LawShot::End)];

#[derive(Clone)]
struct Law;

/// Where the lawyer is: his waist, behind the desk.
const LAW_AT: V3 = [0.0, 0.66, 0.0];

/// The arm he points with: forward, a little out, straight.
const POINT: (f32, f32, f32) = (1.5, 0.1, 0.0);

/// The lawyer, talking, or pointing at us: a finger out of his fist.
fn lawyer(pointing: bool) -> Mesh {
    let arms = if pointing { [(0.35, 0.12, 1.15), POINT] } else { [(0.35, 0.12, 1.15), (0.35, 0.12, 1.15)] };
    let pose = news::Pose { talk: true, nod: if pointing { 0.08 } else { -0.06 }, arms, ..news::Pose::default() };
    let mut m = at(&news::host(&LAWYER, &pose), LAW_AT);
    if pointing {
        let finger = cube([-0.022, -0.76, -0.022], [0.022, -0.6, 0.022], all(color(LAWYER.skin)), false);
        m.extend(place(&finger, [1.0; 3], [POINT.0, 0.0, POINT.1], add(LAW_AT, [0.31, 0.5, 0.0])));
    }
    m
}

/// Where his fingertip is, pointing.
fn finger() -> V3 {
    add(add(LAW_AT, [0.31, 0.5, 0.0]), turn([0.0, -0.76, 0.0], [POINT.0, 0.0, POINT.1]))
}

impl Reel for Law {
    type Shot = LawShot;

    fn cast(&self) -> Option<&'static Cast> {
        Some(&LAWYER_FACE)
    }

    fn cues(&self) -> &'static [(f32, f32, LawShot)] {
        &LAW_CUES
    }

    fn length(&self) -> f32 {
        7.0
    }

    fn draw(&self, shot: LawShot, t: f32, sc: &Sc) -> Rows {
        let c = Ctx::default();
        match shot {
            LawShot::Desk | LawShot::Entitled => {
                // The local ad's push in: three steps, then a step closer.
                let (z, aim) = if shot == LawShot::Desk { (-3.9 + 0.8 * (t / 1.33).min(1.0), 1.62) } else { (-2.75, 1.98) };
                let cam = sc.cam([0.15, 1.5, z], [0.0, aim, 0.0], 34.0);
                let mut fr = sc.frame(solid([30, 18, 12]));
                fr.draw(&with(LAW_SET.clone(), lawyer(false)), &cam, 0.62, &c);
                let mut rows = halved(&fr, sc);
                let (text, n) = if shot == LawShot::Desk { (t::LAW_1.t(), 2) } else { (t::LAW_2.t(), 3) };
                reel::top(&mut rows, sc, text, n);
                rows
            }
            LawShot::Zoom | LawShot::Objection => {
                // The crash zoom onto his finger, over speed lines.
                let fov = if shot == LawShot::Zoom { reel::crash(34.0, 18.0, t) } else { 18.0 };
                let tip = finger();
                let cam = sc.cam([tip[0] + 0.45, tip[1] + 0.3, -2.6], add(tip, [-0.12, 0.14, 0.4]), fov);
                let mut fr = sc.frame(sunburst(sc, WHITE, [170, 200, 240], 0.0, 40.0));
                let desk = cube([-2.6, 0.0, -0.95], [2.6, 0.78, -0.35], one(Side::Front, textured(law_desk), color([70, 42, 26])), false);
                fr.draw(&with(desk, lawyer(true)), &cam, 0.62, &c);
                let mut rows = halved(&fr, sc);
                if shot == LawShot::Objection {
                    let cx = rows.w / 2 + 4 * sc.dot;
                    reel::bubble(&mut rows, sc, t::LAW_OBJECTION.t(), cx, 2 * sc.dot);
                }
                rows
            }
            LawShot::End => {
                let mut rows = card(sc, NAVY, t::LAW_END.t(), PEE);
                // Its rules round the card's lines, at their size.
                let d = sc.said;
                let lines = reel::lines(t::LAW_END.t()).len() as i64;
                let (top, foot) = ((rows.h - (lines * 7 - 2) * d) / 2 - 3 * d, (rows.h + (lines * 7 - 2) * d) / 2 + 2 * d);
                for x in rows.w / 6..rows.w - rows.w / 6 {
                    for k in 0..d {
                        rows.set(x, top + k, GOLD);
                        rows.set(x, foot + k, GOLD);
                    }
                }
                rows
            }
        }
    }
}

// --- A6. MADAME P'S PSYCHIC TANK LINE ---------------------------------------------------------------------------------------------
// The 90s psychic hotline, who's always right: she's reading the telemetry. In her crystal ball, the tank's number and its meter,
// as the main program's HUD has them.

const MADAME: Look = Look { skin: [204, 150, 112], hair: [118, 40, 160], style: Hair::Turban, jacket: [212, 160, 52], shirt: [96, 22, 92], rolled: false };
const LILAC: Rgb = [200, 160, 240];

/// Her table's cloth: deep purple, a gold fringe at its foot.
pub(super) fn cloth(_: &Ctx, _: [i32; 2], u: f32, v: f32, _o: V3) -> Rgb {
    if v < 0.12 {
        return if (u * 40.0).rem_euclid(1.0) < 0.5 { [214, 168, 60] } else { [150, 110, 40] };
    }
    if (u * 9.0 + v * 2.0).sin() > 0.7 { [70, 20, 90] } else { [54, 14, 70] }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum PsychicShot {
    Ball,
    Vision,
    Right,
    Call,
}

const PSYCHIC_CUES: [(f32, f32, PsychicShot); 4] = [(0.0, 5.0, PsychicShot::Ball), (2.0, 0.0, PsychicShot::Vision), (4.5, 0.0, PsychicShot::Right), (6.0, 0.0, PsychicShot::Call)];

#[derive(Clone)]
struct Psychic {
    spot: Spot,
}

impl Psychic {
    /// What she sees: as the station has it. Its signal lost, nothing; draining, when it'll be empty; nearly full, somebody'll
    /// hold it; and otherwise, the tank will rise, which it always does.
    fn vision(&self) -> String {
        if self.spot.lost {
            t::PSYCHIC_LOST.t().into()
        } else if let Some(by) = &self.spot.empty_by {
            t::PSYCHIC_EMPTY.with(&[("time", by)])
        } else if self.spot.water.urine >= 0.9 {
            t::PSYCHIC_FULL.t().into()
        } else {
            t::PSYCHIC_RISE.t().into()
        }
    }
}

/// A crystal ball on the picture: its middle at (`cx`, `cy`), `r` across; mist swirling in it, or `inside` (the picture, `r` * 2
/// square, row by row) seen through it; a lilac rim and a glint.
fn ball(rows: &mut Rows, sc: &Sc, cx: f32, cy: f32, r: f32, inside: Option<&[Rgb]>, swirl: f32) {
    let side = (2.0 * r).ceil() as i64;
    // On the feed, glass: its edge smooth, lilac thickening toward its rim as a sphere's does, a soft highlight up to the left and a
    // fainter one low on the right.
    if super::fine::fine() {
        let reach = r.ceil() as i64 + 1;
        return reel::smooth_shape(rows, (cx as i64 - reach, cy as i64 - reach, cx as i64 + reach + 1, cy as i64 + reach + 1), |fx, fy| {
            let (dx, dy) = ((fx - cx) / r, (fy - cy) / r);
            let d = dx.hypot(dy);
            let base = match inside {
                Some(px) => {
                    let (ix, iy) = (((fx - (cx - r)) as i64).clamp(0, side - 1), ((fy - (cy - r)) as i64).clamp(0, side - 1));
                    px[(iy * side + ix) as usize]
                }
                None => {
                    let m = ((dy.atan2(dx) * 2.0 + d * 6.0 - swirl).sin() * 0.5 + 0.5) * (1.0 - d).max(0.0);
                    mix([40, 14, 70], [190, 130, 230], m)
                }
            };
            let rim = ((d - 0.55) / 0.45).clamp(0.0, 1.0).powf(1.6);
            let edge = ((d - 1.0) * r / 2.0 + 1.0).clamp(0.0, 1.0);
            let glass = mix(mix(base, LILAC, 0.12 + 0.7 * rim), shade(LILAC, 0.6), edge * 0.7);
            let shine = (-((dx + 0.4).powi(2) / 0.035 + (dy + 0.45).powi(2) / 0.02)).exp() * 0.95 + (-((dx - 0.38).powi(2) / 0.02 + (dy - 0.52).powi(2) / 0.008)).exp() * 0.35;
            [(WHITE, shine.min(1.0) * (0.5 - (d - 1.0) * r).clamp(0.0, 1.0)), (glass, (0.5 - (d - 1.0) * r).clamp(0.0, 1.0))]
        });
    }
    for y in (cy - r).floor() as i64..=(cy + r).ceil() as i64 {
        for x in (cx - r).floor() as i64..=(cx + r).ceil() as i64 {
            let (dx, dy) = ((x as f32 + 0.5 - cx) / r, (y as f32 + 0.5 - cy) / r);
            let d = dx.hypot(dy);
            if d > 1.0 {
                continue;
            }
            let rim = 1.0 - sc.dot as f32 * 1.5 / r;
            let col = if d > rim {
                LILAC
            } else if let Some(px) = inside {
                let (ix, iy) = ((x - (cx - r) as i64).clamp(0, side - 1), (y - (cy - r) as i64).clamp(0, side - 1));
                mix(px[(iy * side + ix) as usize], LILAC, 0.2 + 0.3 * d * d)
            } else {
                let m = ((dy.atan2(dx) * 2.0 + d * 6.0 - swirl).sin() * 0.5 + 0.5) * (1.0 - d);
                mix([40, 14, 70], [190, 130, 230], m)
            };
            rows.set(x, y, col);
        }
    }
    // The glint, up to the left.
    let (gx, gy, gr) = (cx - r * 0.42, cy - r * 0.45, (r * 0.13).max(1.0));
    for y in -gr as i64..=gr as i64 {
        for x in -gr as i64..=gr as i64 {
            if (x * x + y * y) as f32 <= gr * gr {
                rows.set(gx as i64 + x, gy as i64 + y, WHITE);
            }
        }
    }
}

impl Reel for Psychic {
    type Shot = PsychicShot;

    fn cast(&self) -> Option<&'static Cast> {
        Some(&SEER_FACE)
    }

    fn cues(&self) -> &'static [(f32, f32, PsychicShot)] {
        &PSYCHIC_CUES
    }

    fn length(&self) -> f32 {
        8.0
    }

    fn draw(&self, shot: PsychicShot, t: f32, sc: &Sc) -> Rows {
        match shot {
            PsychicShot::Ball => {
                // Her hands hover, over the ball, a little this way and that each picture.
                let step = (t * 5.0).round() as i64;
                let wave = if step % 2 == 0 { 0.08 } else { -0.08 };
                let pose = news::Pose { talk: step % 2 == 0, nod: -0.1, arms: [(1.15 + wave, 0.42, 0.7), (1.15 - wave, 0.42, 0.7)], ..news::Pose::default() };
                let cam = sc.cam([0.0, 1.38, -2.05], [0.0, 1.42, 0.0], 40.0);
                let mut fr = sc.frame(super::bumps::Paint::Radial { rw: sc.rw, rh: sc.rh, c1: [70, 24, 96], c2: [8, 2, 16], ox: 0.5, oy: 0.35, ax: 1.0, ay: 1.0, k: 1.8 });
                let table = cube([-1.0, 0.0, -0.9], [1.0, 0.62, -0.2], one(Side::Front, textured(cloth), color([60, 16, 80])), false);
                fr.draw(&with(table, at(&news::host(&MADAME, &pose), [0.0, 0.6, 0.15])), &cam, 0.6, &Ctx::default());
                let mut rows = halved(&fr, sc);
                if let Some((x, y, z)) = on_screen(&cam, [0.0, 0.84, -0.62]) {
                    let r = 0.2 / z * cam.big_f / 2.0;
                    ball(&mut rows, sc, x as f32, y as f32, r, None, t * 6.0);
                }
                reel::top(&mut rows, sc, t::PSYCHIC_1.t(), 2);
                rows
            }
            PsychicShot::Vision | PsychicShot::Right => {
                // Into the ball: the tank's number and its meter (the main program's HUD's own), in the mist, seen through its glass.
                let mut rows = halved(&sc.frame(super::bumps::Paint::Haze { rw: sc.rw, rh: sc.rh, c1: [40, 10, 60], c2: [6, 2, 12] }), sc);
                let r = (rows.h as f32 * 0.3).max(1.0);
                let side = (2.0 * r).ceil() as i64;
                let inside = news::tank_picture(&self.spot.scene, side, side, news::MIST, 0.8);
                let (cx, cy) = (rows.w as f32 / 2.0, rows.h as f32 * 0.6);
                ball(&mut rows, sc, cx, cy, r, Some(&inside), 0.0);
                if shot == PsychicShot::Vision {
                    reel::top(&mut rows, sc, &self.vision(), 2);
                } else {
                    // What she always is, up top; why, in the small print at the foot.
                    let lines = reel::lines(t::PSYCHIC_RIGHT.t());
                    reel::top(&mut rows, sc, &lines[..lines.len().min(2)].join("\n"), 2);
                    if let Some(why) = lines.get(2) {
                        let y = rows.h - 7 * sc.dot;
                        reel::caption(&mut rows, sc, why, 1, y);
                    }
                }
                rows
            }
            PsychicShot::Call => {
                let mut rows = reel::flat(sc, [0, 0, 0]);
                let (w, h) = (rows.w, rows.h);
                starburst(&mut rows, w / 2, h / 2, h as f32 * 0.46, 12.0, [120, 30, 150]);
                let lines = reel::lines(t::PSYCHIC_CALL.t());
                let d = sc.said;
                let y0 = (rows.h - (lines.len() as i64 * 7 - 2) * d) / 2;
                for (i, line) in lines.iter().enumerate() {
                    rows.text(line, y0 + i as i64 * 7 * d, if i == 1 { PEE } else { WHITE }, d, None, Some(INK));
                }
                rows
            }
        }
    }
}

// --- A1. SPACEMAN SAL'S PRE-OWNED WATER --------------------------------------------------------------------------------------------
// The 80s local used-car lot, on the moon: rows of the station's recycled water, a dollar a pouch, pennants, a tube man, and
// Sal himself, in a plaid sport coat and a ten-gallon hat, on a camcorder. His sign-off is the catchphrase.

/// Where the lot's ground is.
const GROUND: f32 = -1.0;
/// The catch shot's start, for the sting that ends a break.
const CATCH: f32 = 6.6;

/// Red and mustard tartan.
pub(super) fn plaid(_: &Ctx, _: [i32; 2], _u: f32, _v: f32, o: V3) -> Rgb {
    let band = |x: f32| {
        let f = x.rem_euclid(4.0);
        if f < 1.2 {
            2
        } else if f < 1.6 {
            1
        } else {
            0
        }
    };
    match (band((o[0] + o[2]) * 13.0), band(o[1] * 13.0)) {
        (2, 2) => [120, 20, 24],
        (2, _) | (_, 2) => [214, 164, 40],
        (1, _) | (_, 1) => [40, 18, 18],
        _ => [192, 30, 38],
    }
}

/// A pouch of the station's water on the lot: pale, its water pee yellow, and its price stuck on, as on a car's windshield.
pub(super) fn pouch_front(_: &Ctx, _: [i32; 2], u: f32, v: f32, _o: V3) -> Rgb {
    if (0.16..0.84).contains(&u) && (0.56..0.88).contains(&v) {
        let (gx, gy) = (((u - 0.16) / 0.68 * 9.0) as i64 - 1, ((0.88 - v) / 0.32 * 7.0) as i64 - 1);
        if (0..5).contains(&gy) {
            let lit = |ch: char, x: i64| glyph(ch)[gy as usize] & (4 >> x) != 0;
            if ((0..3).contains(&gx) && lit('$', gx)) || ((4..7).contains(&gx) && lit('1', gx - 4)) {
                return RED;
            }
        }
        return WHITE;
    }
    if v < 0.5 {
        if (u * 5.0 + v * 3.0).sin() > 0.9 { [255, 236, 130] } else { PEE }
    } else {
        [236, 234, 210]
    }
}

/// The same on the feed (fine.rs): its price set in type (`Typed`).
pub(super) fn pouch_fine(c: &Ctx, param: [i32; 2], u: f32, v: f32, o: V3) -> Rgb {
    if (0.16..0.84).contains(&u) && (0.56..0.88).contains(&v) {
        let k = TYPED.with_borrow(|t| t.as_ref().map_or(0.0, |t| t.price.at((u - 0.16) / 0.68 * t.price.w as f32, (0.88 - v) / 0.32 * t.price.h as f32)));
        return mix(WHITE, RED, edge(k, 0.0));
    }
    pouch_front(c, param, u, v, o)
}

static POUCH: LazyLock<Mesh> = LazyLock::new(|| pouch_mesh(pouch_front));
static POUCH_FINE: LazyLock<Mesh> = LazyLock::new(|| pouch_mesh(pouch_fine));

/// A pouch as it's drawn now: on the feed, its price in type.
fn pouch() -> &'static Mesh {
    if super::fine::fine() {
        set_in_type();
        &POUCH_FINE
    } else {
        &POUCH
    }
}

fn pouch_mesh(front: pms_draw::solid::Tex) -> Mesh {
    let mut m = cube([-0.3, 0.0, -0.09], [0.3, 0.72, 0.09], one(Side::Front, textured(front), color([226, 222, 190])), false);
    m.extend(cube([-0.07, 0.72, -0.05], [0.07, 0.84, 0.05], all(color([60, 120, 200])), false));
    m
}

/// The lot: the moon, three rows of pouches, a string of pennants between two poles.
static LOT: LazyLock<Mesh> = LazyLock::new(|| {
    let mut m = MOON.clone();
    for (row, z) in [1.8f32, 3.2, 4.6].into_iter().enumerate() {
        for i in 0..7 {
            let x = -3.9 + i as f32 * 1.3 + row as f32 * 0.4;
            m.extend(place(pouch(), [1.0; 3], [0.0, 0.15 * (noise(&[i, row as i64, 5]) as f32 / 255.0 - 0.5), 0.0], [x, GROUND, z]));
        }
    }
    let pole = all(color([180, 182, 190]));
    for x in [-4.4f32, 4.4] {
        m.extend(cube([x - 0.04, GROUND, 1.0], [x + 0.04, GROUND + 2.2, 1.08], &pole, false));
    }
    let colors = [RED, PEE, [40, 90, 220]];
    for i in 0..23 {
        let k = i as f32 / 22.0;
        let (x, y) = (-4.4 + 8.8 * k, GROUND + 2.15 - 0.55 * (1.0 - (2.0 * k - 1.0).powi(2)));
        let flag = cube([-0.09, -0.09, -0.01], [0.09, 0.09, 0.01], all(color(colors[i % 3]).unlit()), false);
        m.extend(place(&flag, [1.0; 3], [0.0, 0.0, std::f32::consts::FRAC_PI_4], [x, y - 0.1, 1.04]));
    }
    m
});

/// His ten-gallon hat, on the helmet: crown, band, and a brim curled up at the sides.
static HAT: LazyLock<Mesh> = LazyLock::new(|| {
    let white = all(color([246, 244, 236]));
    let mut m = cube([-0.3, 0.41, -0.36], [0.3, 0.45, 0.36], &white, false);
    m.extend(cube([-0.19, 0.45, -0.2], [0.19, 0.68, 0.2], &white, false));
    m.extend(cube([-0.195, 0.47, -0.205], [0.195, 0.52, 0.205], all(color([70, 44, 30])), false));
    for side in [-1.0f32, 1.0] {
        let (x0, x1) = if side > 0.0 { (0.0, 0.13) } else { (-0.13, 0.0) };
        m.extend(place(&cube([x0, 0.0, -0.34], [x1, 0.035, 0.34], &white, false), [1.0; 3], [0.0, 0.0, 0.7 * side], [0.29 * side, 0.42, 0.0]));
    }
    m
});

/// His sport coat: over his chest and down his arms, as they are; a white shirt, a bolo tie; and what he's holding up, if he is.
fn coat(p: &Pose, holding: bool) -> Mesh {
    let plaid = all(textured(plaid));
    let mut m = cube([-0.265, 0.74, -0.19], [0.265, 1.31, 0.19], &plaid, false);
    m.extend(cube([-0.06, 0.95, -0.195], [0.06, 1.3, -0.19], all(color(WHITE)), false));
    m.extend(cube([-0.015, 0.98, -0.2], [0.015, 1.28, -0.195], all(color([50, 30, 20])), false));
    m.extend(cube([-0.035, 1.12, -0.205], [0.035, 1.18, -0.2], all(color(GOLD)), false));
    for (i, side) in [-1.0f32, 1.0].into_iter().enumerate() {
        let sleeve = cube([-0.085, -0.4, -0.085], [0.085, 0.02, 0.085], &plaid, false);
        m.extend(place(&sleeve, [1.0; 3], [p.arms[i].0, 0.0, p.arms[i].1 * side], [0.32 * side, 1.26, 0.0]));
    }
    if holding {
        let a = (p.arms[0].0 + p.arms[1].0) / 2.0;
        m.extend(place(pouch(), [0.45; 3], [0.0; 3], add(held(a), [0.0, -0.3, -0.04])));
    }
    m
}

/// Sal, at `pos`.
fn sal(pos: V3, p: &Pose, holding: bool) -> Mesh {
    with(astronaut(pos, p), worn(p, pos, &HAT, &coat(p, holding)))
}

/// An inflatable tube man on his blower, `t` seconds into flailing: six lengths, each bent as a wave runs up him, his arms going.
fn tube_man(base: V3, t: f32) -> Mesh {
    let yellow = all(color(PEE));
    let mut m = cube([-0.18, 0.0, -0.18], [0.18, 0.22, 0.18], all(color([90, 92, 104])), false);
    let (mut p, mut a) = (add(base, [0.0, 0.22, 0.0]), 0.0f32);
    for i in 0..6 {
        a += 0.32 * (t * 9.0 - i as f32 * 0.9).sin();
        m.extend(place(&cube([-0.11, 0.0, -0.11], [0.11, 0.3, 0.11], &yellow, false), [1.0; 3], [0.0, 0.0, a], p));
        if i == 4 {
            for side in [-1.0f32, 1.0] {
                let swing = side * (1.3 + 0.8 * (t * 13.0 + side).sin());
                m.extend(place(&cube([-0.05, 0.0, -0.05], [0.05, 0.42, 0.05], &yellow, false), [1.0; 3], [0.0, 0.0, a + swing], add(p, [0.1 * side, 0.2, 0.0])));
            }
        }
        if i == 5 {
            for side in [-1.0f32, 1.0] {
                m.extend(place(&cube([-0.025, 0.15, -0.13], [0.025, 0.21, -0.11], all(color(INK)), false), [1.0; 3], [0.0, 0.0, a], add(p, [0.05 * side, 0.0, 0.0])));
            }
        }
        p = add(p, turn([0.0, 0.3, 0.0], [0.0, 0.0, a]));
    }
    m
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum SalShot {
    Crash,
    Pitch,
    Lot,
    Tube,
    Catch,
    End,
    Lines,
}

const SAL_CUES: [(f32, f32, SalShot); 7] = [
    (0.0, 15.0, SalShot::Crash),
    (0.5, 5.0, SalShot::Pitch),
    (3.0, 7.5, SalShot::Lot),
    (5.0, 15.0, SalShot::Tube),
    (CATCH, 5.0, SalShot::Catch),
    (8.6, 0.0, SalShot::End),
    (9.2, 0.0, SalShot::Lines),
];

#[derive(Clone)]
struct Sal;

/// The moon's sky, Earth up over the lot.
fn lot_sky(cam: &Cam) -> super::bumps::Paint {
    sky(cam, Some(norm([-0.3, 0.32, 0.9])), 0.22)
}

impl Reel for Sal {
    type Shot = SalShot;

    fn cast(&self) -> Option<&'static Cast> {
        Some(&LOT_FACE)
    }

    fn cues(&self) -> &'static [(f32, f32, SalShot)] {
        &SAL_CUES
    }

    fn length(&self) -> f32 {
        10.0
    }

    fn draw(&self, shot: SalShot, t: f32, sc: &Sc) -> Rows {
        let when = SAL_CUES.iter().find(|c| c.2 == shot).map_or(0.0, |c| c.0) + t;
        let c = Ctx { t: when, f: (when * 15.0) as i64, ..Ctx::default() };
        let at_sal = [0.0, GROUND, 0.4];
        match shot {
            SalShot::Crash | SalShot::Pitch => {
                // On a camcorder: wide, then the crash zoom onto him; then him, arms flung wide, nodding as he talks.
                let (eye, aim, fov) = if shot == SalShot::Crash { ([0.4, 0.4, -4.6], 0.55, reel::crash(62.0, 20.0, t)) } else { ([0.25, 0.45, -2.6], 0.62, 44.0) };
                let w = reel::handheld(when, 1.6);
                let cam = sc.cam(add(eye, w), [0.0, aim + w[1], 0.4], fov).rolled(reel::sway(when, 1.0));
                let mut fr = sc.frame(lot_sky(&cam));
                let pose = if shot == SalShot::Crash {
                    Pose { arms: [(0.3, 0.4), (2.6, 0.5)], prop: Prop::None, ..Pose::default() }
                } else {
                    Pose { arms: [(1.4, 1.2), (1.4, 1.2)], prop: Prop::None, nod: 0.14 * (when * 8.0).sin(), sway: 0.05 * (when * 4.0).sin(), ..Pose::default() }
                };
                fr.draw(&with(LOT.clone(), sal(at_sal, &pose, false)), &cam, 0.6, &c);
                let mut rows = halved(&fr, sc);
                if shot == SalShot::Pitch && t >= 1.0 {
                    reel::top(&mut rows, sc, t::SAL_DROP.t(), 2);
                } else if shot == SalShot::Pitch || t >= 0.3 {
                    reel::top(&mut rows, sc, t::SAL_NAME.t(), 2);
                }
                rows
            }
            SalShot::Lot => {
                // Along the pouches at knee height, hand-held, through a wide lens.
                let x = -2.0 + 4.0 * (t / 2.0);
                let w = reel::handheld(when, 1.2);
                let cam = sc.cam(add([x, GROUND + 0.6, 0.55], w), [x + 0.6, GROUND + 0.45, 1.8], 58.0);
                let mut fr = sc.frame(lot_sky(&cam));
                fr.draw(&LOT, &cam, 0.6, &c);
                reel::fisheye(&mut fr, 0.2);
                let mut rows = halved(&fr, sc);
                reel::top(&mut rows, sc, if t >= 1.0 { t::SAL_RECYCLED.t() } else { t::SAL_OWNERS.t() }, 2);
                rows
            }
            SalShot::Tube => {
                // Low, tilting up the tube man as he flails, Sal elbowing him in time.
                let k = ease(t / 1.6);
                let cam = sc.cam([0.55, GROUND + 0.25, -1.5], [0.95, GROUND + 0.5 + 1.4 * k, 0.6], 66.0);
                let mut fr = sc.frame(lot_sky(&cam));
                let nudge = (when * 9.0).sin().max(0.0);
                let pose = Pose { yaw: -0.4, arms: [(0.3, 0.3), (0.35, -0.9 + 0.5 * nudge)], prop: Prop::None, sway: -0.12 * nudge, ..Pose::default() };
                fr.draw(&with(with(LOT.clone(), sal([0.25, GROUND, 0.5], &pose, false)), tube_man([1.15, GROUND, 0.7], when)), &cam, 0.6, &c);
                let mut rows = halved(&fr, sc);
                reel::top(&mut rows, sc, t::SAL_UP.t(), 1);
                rows
            }
            SalShot::Catch => {
                // A pouch held up to the lens, a sitcom's sunburst snapping on behind him.
                let cam = sc.cam([0.0, 0.55, -1.6 + 0.15 * (t / 2.0)], [0.0, 0.28, 0.4], 54.0);
                let mut fr = sc.frame(sunburst(sc, [220, 40, 40], [255, 206, 40], 0.3 * t, 16.0));
                let pose = Pose { arms: [(1.5, 0.05), (1.5, 0.05)], prop: Prop::None, nod: -0.08, lean: -0.05, ..Pose::default() };
                fr.draw(&sal(at_sal, &pose, true), &cam, 0.62, &c);
                let mut rows = halved(&fr, sc);
                // At the foot, as a sitcom's laugh is subtitled.
                let y = rows.h - 21 * sc.dot;
                if t >= 1.0 {
                    reel::caption(&mut rows, sc, &joined(&[t::SAL_CATCH.t(), t::SAL_LAUGH.t()]), 3, y);
                } else {
                    reel::caption(&mut rows, sc, t::SAL_CATCH.t(), 2, y);
                }
                rows
            }
            SalShot::End | SalShot::Lines => {
                // The plaid, all over: SAL'S, big, and then the small print.
                let s = sc.s;
                let tartan = Frame::new(sc.rw, sc.rh, super::bumps::Paint::Plaid { s });
                let mut rows = halved(&tartan, sc);
                let big = t::SAL_BIG.t();
                let (left, _, right, _) = super::bumps::graphics(rows.w, rows.h);
                let d = super::fine::fitted(big, 2 * sc.dot, right - left);
                let y = if shot == SalShot::End { (rows.h - 5 * d) / 2 } else { 2 * sc.dot };
                // At the top, under title safe's (the feed's: the caption under it keeps to it itself).
                let top = if shot == SalShot::End { 0 } else { super::bumps::graphics(rows.w, rows.h).1 };
                rows.text(big, y + top, WHITE, d, None, Some(INK));
                if shot == SalShot::Lines {
                    reel::caption(&mut rows, sc, t::SAL_END.t(), 3, y + 5 * d + 3 * sc.dot);
                }
                rows
            }
        }
    }
}

// --- A2. THE SOYUZ BROUGHAM ----------------------------------------------------------------------------------------------------------
// The slick car commercial, and the camera's showcase: a spotlight on a turntable, a long lens skimming its flanks with star
// glints sliding along them, a Dutch angle on the descent module, a launch with a whip tilt after it, and its wings unfolding
// over Earth.

#[derive(Clone, Copy, PartialEq, Debug)]
enum SoyuzShot {
    Skim,
    Turntable,
    Bell,
    Launch,
    Orbit,
    End,
    Fine,
}

const SOYUZ_CUES: [(f32, f32, SoyuzShot); 7] = [
    (0.0, 10.0, SoyuzShot::Skim),
    (2.0, 10.0, SoyuzShot::Turntable),
    (3.5, 10.0, SoyuzShot::Bell),
    (5.0, 15.0, SoyuzShot::Launch),
    (6.5, 7.5, SoyuzShot::Orbit),
    (8.0, 0.0, SoyuzShot::End),
    (9.0, 0.0, SoyuzShot::Fine),
];

#[derive(Clone)]
struct Brougham;

/// The showroom's floor: a turntable, an octagon of dark chrome with a bright edge.
static TURNTABLE: LazyLock<Mesh> = LazyLock::new(|| {
    let top = one(Side::Top, color([64, 66, 80]), color([196, 198, 210]));
    let mut m = cube([-2.1, -0.12, -2.1], [2.1, 0.0, 2.1], &top, false);
    m.extend(place(&cube([-2.1, -0.12, -2.1], [2.1, -0.005, 2.1], &top, false), [1.0; 3], [0.0, std::f32::consts::FRAC_PI_4, 0.0], [0.0; 3]));
    m
});

/// Where it sits on the turntable.
const ON_TABLE: V3 = [0.0, 0.62, 0.0];

/// The Soyuz, lying on the turntable, its wings out flat, turned `a` round.
fn on_show(a: f32, wings: f32) -> Mesh {
    place(&super::crib::soyuz(wings, false), [1.0; 3], [std::f32::consts::FRAC_PI_2, a, 0.0], ON_TABLE)
}

/// A spotlight, from above the middle: a pool of light, and dark round it.
fn spotlight(sc: &Sc, on: bool) -> super::bumps::Paint {
    if !on {
        return solid([0, 0, 0]);
    }
    super::bumps::Paint::Radial { rw: sc.rw, rh: sc.rh, c1: [96, 98, 116], c2: [0, 0, 0], ox: 0.5, oy: 0.25, ax: 1.4, ay: 1.0, k: 1.9 }
}

/// Star glints sliding along its flanks, as the light catches them: at hashed places along its modules' edges.
fn glints(rows: &mut Rows, sc: &Sc, cam: &Cam, a: f32, t: f32, f: i64) {
    for i in 0..5i64 {
        let along = (noise(&[i, 61]) as f32 / 255.0 + t * 0.45).rem_euclid(1.0);
        let x = -1.5 + 2.2 * along;
        let r = if x < -0.85 { 0.4 } else if x < -0.25 { 0.5 } else { 0.46 };
        let p = add(turn(turn([x, r, -r * 0.2], [std::f32::consts::FRAC_PI_2, 0.0, 0.0]), [0.0, a, 0.0]), ON_TABLE);
        if (f + i) % 4 != 0
            && let Some((gx, gy, _)) = on_screen(cam, p)
        {
            reel::glint(rows, gx, gy, (1 + (f + i) % 3) * sc.dot, [255, 250, 230]);
        }
    }
}

impl Reel for Brougham {
    type Shot = SoyuzShot;

    fn cast(&self) -> Option<&'static Cast> {
        Some(&LUXURY_FACE)
    }

    fn cues(&self) -> &'static [(f32, f32, SoyuzShot)] {
        &SOYUZ_CUES
    }

    fn length(&self) -> f32 {
        10.0
    }

    fn draw(&self, shot: SoyuzShot, t: f32, sc: &Sc) -> Rows {
        let when = SOYUZ_CUES.iter().find(|c| c.2 == shot).map_or(0.0, |c| c.0) + t;
        let f = (when * 15.0) as i64;
        let c = Ctx { t: when, f, ..Ctx::default() };
        match shot {
            SoyuzShot::Skim => {
                // Black; the spotlight snaps on; a long lens skims along the hull, nose to wings.
                let x = -3.2 + 3.8 * (t / 2.0);
                let cam = sc.cam([x, ON_TABLE[1] - 0.12, -2.9], [x + 1.2, ON_TABLE[1] + 0.05, 0.0], 35.0);
                let lit = t >= 0.2;
                let mut fr = sc.frame(spotlight(sc, lit));
                if lit {
                    fr.draw(&with(TURNTABLE.clone(), on_show(0.0, 1.0)), &cam, 0.55, &c);
                }
                let mut rows = halved(&fr, sc);
                if lit {
                    glints(&mut rows, sc, &cam, 0.0, t, f);
                }
                rows
            }
            SoyuzShot::Turntable => {
                // It turns; the long lens goes a sixth of the way round it.
                let a = 0.4 * t;
                let eye = reel::orbit(ON_TABLE, 4.5, 1.0, -0.5 + (t / 1.5) * 1.05);
                let cam = sc.cam(eye, ON_TABLE, 30.0);
                let mut fr = sc.frame(spotlight(sc, true));
                fr.draw(&with(TURNTABLE.clone(), on_show(a, 1.0)), &cam, 0.55, &c);
                let mut rows = halved(&fr, sc);
                glints(&mut rows, sc, &cam, a, t, f);
                reel::top(&mut rows, sc, t::SOYUZ_NEW.t(), 2);
                rows
            }
            SoyuzShot::Bell => {
                // Close on the descent module, pushing in, at a Dutch angle.
                let module = add(ON_TABLE, [-0.55, 0.0, 0.0]);
                let cam = sc.cam(add(module, [0.6, 0.85, -2.6 + 0.5 * (t / 1.5)]), add(module, [0.0, 0.2, 0.0]), 38.0).rolled(0.15);
                let mut fr = sc.frame(spotlight(sc, true));
                fr.draw(&with(TURNTABLE.clone(), on_show(0.6, 1.0)), &cam, 0.55, &c);
                let mut rows = halved(&fr, sc);
                glints(&mut rows, sc, &cam, 0.6, t, f);
                reel::top(&mut rows, sc, t::SOYUZ_SEATS.t(), 2);
                rows
            }
            SoyuzShot::Launch => {
                // Stood up on the turntable, it lights and goes; the camera whips up after it, a blur on the frame it's fastest.
                let rise = if t < 0.35 { 0.0 } else { 5.0 * (t - 0.35).powi(2) };
                let base = [0.0, 0.92 + rise, 0.0];
                let craft = place(&super::crib::soyuz(0.08, false), [1.0; 3], [0.0, 0.0, -std::f32::consts::FRAC_PI_2], base);
                let follow = (rise * 0.85).min(5.0);
                let cam = sc.cam([0.2, 1.3 + follow * 0.4, -5.4], [0.0, 1.75 + follow, 0.0], 44.0);
                let mut fr = sc.frame(spotlight(sc, true));
                fr.draw(&with(TURNTABLE.clone(), craft), &cam, 0.55, &c);
                if t >= 0.15 {
                    // Fire under it, and spreading across the pad as it lifts.
                    for i in 0..14 {
                        let fl = noise(&[i, f]) as f32 / 255.0;
                        let p = if i < 8 {
                            [((i % 4) - 2) as f32 * 0.09 + 0.045, base[1] - 0.95 - fl * 0.45 - (i / 4) as f32 * 0.14, -0.1]
                        } else {
                            let a = noise(&[i, 71]) as f32 / 255.0 * std::f32::consts::TAU;
                            let reach = (0.3 + 1.6 * (t - 0.15)) * (0.6 + 0.4 * fl);
                            [a.cos() * reach, 0.12 + 0.1 * fl, a.sin() * reach * 0.5 - 0.3]
                        };
                        fr.blob(&cam, p, 0.1 + fl * 0.09, if fl > 0.5 { [255, 230, 90] } else { [255, 120, 30] });
                    }
                }
                if (0.6..0.67).contains(&t) {
                    reel::smear_down(&mut fr, (14.0 * sc.s) as usize);
                }
                let mut rows = halved(&fr, sc);
                reel::top(&mut rows, sc, t::SOYUZ_FAST.t(), 2);
                rows
            }
            SoyuzShot::Orbit => {
                // Over Earth, gliding past, its wings unfolding.
                let k = t / 1.5;
                let center = [0.0, 0.0, 0.0];
                let cam = sc.cam(reel::orbit(center, 4.4, 0.9, -0.26 + 0.52 * k), [0.0, 0.45, 0.0], 40.0);
                let mut fr = sc.frame(sky(&cam, Some(norm([0.1, -0.92, 0.38])), 0.95));
                fr.draw(&place(&super::crib::soyuz(0.1 + 0.9 * ease(k / 0.8), false), [1.0; 3], [0.3, 0.2 * k, 0.1], center), &cam, 0.55, &c);
                let mut rows = halved(&fr, sc);
                reel::top(&mut rows, sc, t::SOYUZ_MOLDED.t(), 2);
                rows
            }
            SoyuzShot::End | SoyuzShot::Fine => {
                // Black, the Soyuz small, its name in chrome; then the fine print.
                let cam = sc.cam([0.0, 0.3, -6.0], [0.0, -0.1, 0.0], 30.0);
                let mut fr = sc.frame(solid([0, 0, 0]));
                fr.draw(&place(&super::crib::soyuz(1.0, false), [0.7; 3], [0.2, 0.5, 0.0], [0.0, -0.15, 0.0]), &cam, 0.6, &c);
                let mut rows = halved(&fr, sc);
                let word = t::SOYUZ_BIG.t();
                let (left, top, right, _) = super::bumps::graphics(rows.w, rows.h);
                let d = super::fine::fitted(word, 2 * sc.dot, right - left);
                let x = (rows.w - news::text_width(word, d)) / 2;
                news::chrome_text(&mut rows, word, x, top + 2 * sc.dot, d, [30, 40, 90], false);
                let foot = rows.h - 13 * sc.dot;
                reel::caption(&mut rows, sc, if shot == SoyuzShot::End { t::SOYUZ_TAG.t() } else { t::SOYUZ_FINE.t() }, 2, foot);
                rows
            }
        }
    }
}

// --- A5. RECYCLO-ADE ---------------------------------------------------------------------------------------------------------------
// The sports drink that's been drunk before. An old astronaut in a cave between two fires, as a 2D game frames it, with what
// he says to whoever comes in alone; the item got, held up; the product shot; and three hearts for drinking it.

#[derive(Clone, Copy, PartialEq, Debug)]
enum ElixirShot {
    Cave,
    Got,
    Product,
    Hearts,
    End,
}

const ELIXIR_CUES: [(f32, f32, ElixirShot); 5] = [(0.0, 7.5, ElixirShot::Cave), (2.6, 10.0, ElixirShot::Got), (3.6, 7.5, ElixirShot::Product), (5.6, 5.0, ElixirShot::Hearts), (7.0, 0.0, ElixirShot::End)];

#[derive(Clone)]
struct Elixir {
    /// How full the pouch is: the real tank.
    tank: f32,
}

/// Recyclo-ade's pouch: clear, its drink to `Ctx::tank`, a label.
pub(super) fn bottle(c: &Ctx, _: [i32; 2], u: f32, v: f32, _o: V3) -> Rgb {
    if (0.3..0.46).contains(&v) {
        return if (0.36..0.4).contains(&v) { WHITE } else { [30, 160, 90] };
    }
    if (0.14..0.24).contains(&u) {
        return [250, 252, 255];
    }
    if v < 0.06 + 0.9 * c.tank {
        if (u * 6.0 + v * 4.0).sin() > 0.88 { [255, 240, 150] } else { PEE }
    } else {
        [196, 222, 240]
    }
}

static BOTTLE: LazyLock<Mesh> = LazyLock::new(|| {
    let mut m = cube([-0.16, -0.24, -0.06], [0.16, 0.24, 0.06], one(Side::Front, textured(bottle), color([200, 214, 222])), false);
    m.extend(cube([-0.05, 0.24, -0.04], [0.05, 0.32, 0.04], all(color([30, 160, 90])), false));
    m
});

/// An old astronaut's beard, over his visor's lower half and down.
static BEARD: LazyLock<Mesh> = LazyLock::new(|| {
    let white = all(color([244, 244, 240]));
    let mut m = cube([-0.17, -0.08, -0.25], [0.17, 0.19, -0.205], &white, false);
    m.extend(cube([-0.12, -0.36, -0.25], [0.12, -0.08, -0.205], &white, false));
    m.extend(cube([-0.06, -0.52, -0.245], [0.06, -0.36, -0.21], &white, false));
    m
});

/// His robe, over the suit: a hermit's, brown, to the knees.
static ROBE: LazyLock<Mesh> = LazyLock::new(|| {
    let brown = all(color([112, 66, 40]));
    let mut m = cube([-0.28, 0.4, -0.2], [0.28, 1.32, 0.2], &brown, false);
    m.extend(cube([-0.3, 0.3, -0.21], [0.3, 0.42, 0.21], all(color([86, 50, 30])), false));
    m
});

/// The cave: its fires either side, the old man between, `f` the flames' frame.
fn cave(fr: &mut Frame, cam: &Cam, c: &Ctx, f: i64, extra: Mesh) {
    let at_old = [0.0, 0.0, 0.6];
    // Hunched (a lean under 0 is forward), looking down at whoever's come in.
    let pose = Pose { lean: -0.25, nod: -0.15, arms: [(0.6, 0.2), (0.6, 0.2)], prop: Prop::None, ..Pose::default() };
    let old = with(astronaut(at_old, &pose), worn(&pose, at_old, &BEARD, &ROBE));
    fr.draw(&with(old, extra), cam, 0.6, c);
    for (i, x) in [-1.25f32, 1.25].into_iter().enumerate() {
        super::metal::jet(fr, cam, [x, 0.0, 0.6], 0.55, f, i as i64, 0.0);
    }
}

/// The cave's camera: from far and a little above, as a 2D game's three-quarter view sees it.
fn cave_cam(sc: &Sc) -> Cam {
    sc.cam([0.0, 3.0, -7.4], [0.0, 0.62, 0.0], 20.0)
}

/// A 5 by 5 heart, full or an outline, its top left at (`x`, `y`), `d` pixels a dot.
fn heart(rows: &mut Rows, x: i64, y: i64, d: i64, full: bool) {
    const HEART: [&str; 5] = [".X.X.", "XXXXX", "XXXXX", ".XXX.", "..X.."];
    const EDGE: [&str; 5] = [".X.X.", "X.X.X", "X...X", ".X.X.", "..X.."];
    for (ry, row) in (if full { HEART } else { EDGE }).iter().enumerate() {
        for (rx, b) in row.bytes().enumerate() {
            if b == b'X' {
                for sy in 0..d {
                    for sx in 0..d {
                        rows.set(x + rx as i64 * d + sx, y + ry as i64 * d + sy, [230, 30, 50]);
                    }
                }
            }
        }
    }
}

impl Reel for Elixir {
    type Shot = ElixirShot;

    fn cast(&self) -> Option<&'static Cast> {
        Some(&SPORT_FACE)
    }

    fn cues(&self) -> &'static [(f32, f32, ElixirShot)] {
        &ELIXIR_CUES
    }

    fn length(&self) -> f32 {
        8.0
    }

    fn draw(&self, shot: ElixirShot, t: f32, sc: &Sc) -> Rows {
        let when = ELIXIR_CUES.iter().find(|c| c.2 == shot).map_or(0.0, |c| c.0) + t;
        let f = (when * 7.5) as i64;
        let c = Ctx { t: when, f, tank: self.tank, ..Ctx::default() };
        match shot {
            ElixirShot::Cave => {
                let cam = cave_cam(sc);
                let mut fr = sc.frame(solid([0, 0, 0]));
                cave(&mut fr, &cam, &c, f, place(&BOTTLE, [0.9; 3], [0.0, 0.3 * when, 0.0], [0.0, 0.3 + 0.04 * (when * 3.0).sin(), -0.7]));
                let mut rows = halved(&fr, sc);
                // Typed on, two letters a picture, as a game's text box is.
                let n = ((t * 7.5).round() as usize + 1) * 2;
                typed(&mut rows, sc, t::ELIXIR_1.t(), n, 2 * sc.dot, WHITE);
                if t >= 1.6 {
                    let m = (((t - 1.6) * 7.5).round() as usize + 1) * 2;
                    let y = rows.h - 7 * sc.dot;
                    typed(&mut rows, sc, t::ELIXIR_2.t(), m, y, WHITE);
                }
                rows
            }
            ElixirShot::Got => {
                // Ours steps in from the right and holds it up over his head, rays behind it.
                let cam = cave_cam(sc);
                let x = 1.4 - 0.75 * ease(t / 0.4);
                let raised = ease((t - 0.35) / 0.25);
                let arms = [(0.4 + 2.4 * raised, 0.2 * raised), (0.4 + 2.4 * raised, 0.2 * raised)];
                let pose = Pose { arms, prop: Prop::None, walk: (t < 0.4).then_some(t * 14.0), ..Pose::default() };
                let up = add([x, 0.0, -0.2], held(arms[0].0));
                let (rx, ry) = on_screen(&cam, up).map_or((0.0, 0.0), |(x, y, _)| (x as f32 * 2.0, y as f32 * 2.0));
                let mut fr = sc.frame(if raised > 0.5 { super::bumps::Paint::Rays { cx: rx, cy: ry, reach: 38.0 * sc.s, c1: [120, 90, 20], c2: [0, 0, 0] } } else { solid([0, 0, 0]) });
                let you = with(astronaut([x, 0.0, -0.2], &pose), if raised > 0.0 { place(&BOTTLE, [0.8; 3], [0.0; 3], up) } else { Vec::new() });
                cave(&mut fr, &cam, &c, f, you);
                let mut rows = halved(&fr, sc);
                if raised > 0.5 {
                    let y = rows.h - 14 * sc.dot;
                    reel::caption(&mut rows, sc, t::ELIXIR_GOT.t(), 2, y);
                }
                rows
            }
            ElixirShot::Product | ElixirShot::End => {
                // The pouch, turning on a sunburst, at the tank's real level.
                let cam = sc.cam([0.0, 0.1, -1.6], [0.0, 0.0, 0.0], 40.0);
                let spin = if shot == ElixirShot::Product { -0.7 + 0.7 * t } else { 0.25 };
                let mut fr = sc.frame(sunburst(sc, [30, 160, 90], [20, 110, 70], 0.4 * when, 14.0));
                fr.draw(&place(&BOTTLE, [1.6; 3], [0.0, spin, 0.0], [0.0, -0.08, 0.0]), &cam, 0.62, &c);
                let mut rows = halved(&fr, sc);
                if shot == ElixirShot::End {
                    reel::top(&mut rows, sc, t::ELIXIR_END.t(), 2);
                } else if t >= 1.2 {
                    reel::top(&mut rows, sc, &joined(&[t::ELIXIR_LYTES.t(), t::ELIXIR_PAST.t()]), 3);
                } else {
                    reel::top(&mut rows, sc, t::ELIXIR_LYTES.t(), 2);
                }
                rows
            }
            ElixirShot::Hearts => {
                // He drinks; the hearts fill, top left.
                let cam = sc.cam([0.0, 1.35, -2.6], [0.0, 1.25, 0.0], 40.0);
                let mut fr = sc.frame(solid([8, 8, 14]));
                let pose = Pose { arms: [(2.3, 0.1), (0.4, 0.2)], prop: Prop::None, nod: -0.25, lean: -0.08, ..Pose::default() };
                let sip = worn(&pose, [0.0; 3], &[], &place(&BOTTLE, [0.7; 3], [0.5, 0.0, 0.0], add(held(1.6), [0.0, 0.25, 0.0])));
                fr.draw(&with(astronaut([0.0; 3], &pose), sip), &cam, 0.6, &c);
                let mut rows = halved(&fr, sc);
                let full = ((t * 5.0).round() as i64).min(3);
                for k in 0..3 {
                    let y = rows.h - 8 * sc.dot;
                    heart(&mut rows, 2 * sc.dot + k * 7 * sc.dot, y, sc.dot, k < full);
                }
                if t >= 0.8 {
                    reel::top(&mut rows, sc, t::ELIXIR_TASTE.t(), 2);
                } else {
                    reel::top(&mut rows, sc, t::ELIXIR_HEARTS.t(), 1);
                }
                rows
            }
        }
    }
}

// --- A3. DON'T GO! -------------------------------------------------------------------------------------------------------------------
// The family board game, ours: a family round the galley table, a board with a little pink toilet for its goal, a dome dice
// popper; three faces in Money for Nothing's lens, squirming; and Dad goes.

const DAD: Look = Look { skin: [226, 178, 138], hair: [92, 60, 34], style: Hair::Slick, jacket: [120, 140, 90], shirt: [236, 226, 200], rolled: false };
const KID: Look = Look { skin: [232, 186, 150], hair: [196, 120, 40], style: Hair::Short, jacket: [40, 120, 220], shirt: [255, 200, 40], rolled: true };
const PINK: Rgb = [255, 120, 190];

/// The board: a path of colored squares round its edge, and the middle blank.
pub(super) fn board(_: &Ctx, _: [i32; 2], u: f32, v: f32, _o: V3) -> Rgb {
    let edge = !(0.16..0.84).contains(&u) || !(0.16..0.84).contains(&v);
    if !edge {
        return [236, 232, 214];
    }
    let n = ((u * 7.0).floor() as i64 + (v * 7.0).floor() as i64 * 7).rem_euclid(4);
    [[230, 60, 60], [60, 140, 230], [250, 210, 50], [80, 190, 90]][n as usize]
}

/// The box's lid: DON'T / GO! in yellow block letters on red.
pub(super) fn lid(_: &Ctx, _: [i32; 2], u: f32, v: f32, _o: V3) -> Rgb {
    let words = [t::GO_BIG_1.t(), t::GO_BIG_2.t()];
    let (rows, cols) = (13.0, words.iter().map(|w| w.chars().count()).max().unwrap_or(1) as f32 * 4.0 + 1.0);
    let (gy, x) = (((1.0 - v) * rows) as i64 - 1, u * cols - 1.0);
    let line = gy.div_euclid(7);
    let ry = gy.rem_euclid(7);
    if let Some(word) = words.get(line as usize).filter(|_| gy >= 0 && ry < 5) {
        let start = (cols - 1.0 - (word.chars().count() as f32 * 4.0 - 1.0)) / 2.0;
        let cx = (x - start).floor() as i64;
        if cx >= 0 {
            let (i, rx) = (cx / 4, cx % 4);
            if let Some(ch) = word.chars().nth(i as usize)
                && rx < 3
                && glyph(ch)[ry as usize] & (4 >> rx) != 0
            {
                return PEE;
            }
        }
    }
    [200, 30, 40]
}

/// The same on the feed (fine.rs): its words set in a heavy face (`Typed`), yellow on red, edged dark.
pub(super) fn lid_fine(_: &Ctx, _: [i32; 2], u: f32, v: f32, _o: V3) -> Rgb {
    let k = TYPED.with_borrow(|t| t.as_ref().map_or(0.0, |t| t.lid.at(u * t.lid.w as f32, (1.0 - v) * t.lid.h as f32)));
    lid_color(k)
}

/// The lid's red, its words' edge and their face, by its distance to their outline (`Mask`).
fn lid_color(k: f32) -> Rgb {
    mix(mix([200, 30, 40], [96, 8, 16], edge(k, LID_EDGE)), PEE, edge(k, 0.0))
}

/// How much of a texel at `k` (a distance to an outline, `Mask`) is inside it, grown `by` texels: smooth over a third of a texel
/// either side, as the shaders have it (`smoothstep`).
fn edge(k: f32, by: f32) -> f32 {
    let d = (k - 128.0) / SPREAD + by;
    let t = ((d + 0.35) / 0.7).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How many of a distance's steps a texel is (its byte's 128 the outline), and how far round the lid's words their edge goes.
const SPREAD: f32 = 32.0;
const LID_EDGE: f32 = 0.8;

// --- Type on the feed -------------------------------------------------------------------------------------------------------------
// On the feed (fine.rs), what's spelled on PTV's 3D in the TVs' dots is set in type instead: DON'T GO!'s lid and the price stuck on
// Sal's pouches. Each is the distance to its words' outline, a byte a texel (a distance field: small, and sharp however big it's
// drawn), made on the feeds' thread from Windows' faces (feed/fonts.rs), which the textures here sample (`lid_fine`, `pouch_fine`)
// and their twins on the graphics card sample the same way (gpu.rs hands them over in the shaders' source, `Typed::hlsl`, which
// the shaders' compiler takes the longer to compile the bigger they are).

/// A distance field `w` by `h` texels, a byte each, row by row from the top: 128 on the outline, more inside it, less outside,
/// `SPREAD` a texel.
pub(crate) struct Mask {
    pub w: usize,
    pub h: usize,
    pub a: Vec<u8>,
}

impl Mask {
    /// The cover at (`x`, `y`), in texels from its top left, between the texels' middles: 0 to 255.
    pub fn at(&self, x: f32, y: f32) -> f32 {
        let (x, y) = (x - 0.5, y - 0.5);
        let (x0, y0) = (x.floor(), y.floor());
        let (fx, fy) = (x - x0, y - y0);
        let texel = |i: f32, j: f32| {
            let (i, j) = ((i as i64).clamp(0, self.w as i64 - 1) as usize, (j as i64).clamp(0, self.h as i64 - 1) as usize);
            f32::from(self.a[j * self.w + i])
        };
        let top = texel(x0, y0) + (texel(x0 + 1.0, y0) - texel(x0, y0)) * fx;
        let foot = texel(x0, y0 + 1.0) + (texel(x0 + 1.0, y0 + 1.0) - texel(x0, y0 + 1.0)) * fx;
        top + (foot - top) * fy
    }

    /// As the shaders have it: its size, its texels packed four to a uint and four of those to a uint4, and a function `<name>_at`
    /// that samples it as `at` does.
    fn hlsl(&self, name: &str) -> String {
        let words: Vec<u32> = self.a.chunks(4).map(|b| b.iter().enumerate().fold(0u32, |w, (i, v)| w | u32::from(*v) << (8 * i))).collect();
        let quads: Vec<String> = words.chunks(4).map(|q| format!("uint4({}u,{}u,{}u,{}u)", q[0], q.get(1).copied().unwrap_or(0), q.get(2).copied().unwrap_or(0), q.get(3).copied().unwrap_or(0))).collect();
        let (w, h, up) = (self.w, self.h, name.to_uppercase());
        format!(
            "static const uint4 {up}[{n}] = {{ {all} }};
             float {name}_texel(float i, float j) {{
    uint x = (uint)clamp((int)i, 0, {w} - 1), y = (uint)clamp((int)j, 0, {h} - 1);
    uint at = y * {w}u + x;
    uint4 q = {up}[at >> 4u];
    uint k = (at >> 2u) & 3u;
    uint word = k == 0u ? q.x : (k == 1u ? q.y : (k == 2u ? q.z : q.w));
    return (float)((word >> ((at & 3u) * 8u)) & 255u);
}}
             float {name}_at(float x, float y) {{
    x -= 0.5; y -= 0.5;
    float x0 = floor(x), y0 = floor(y), fx = x - x0, fy = y - y0;
    float top = {name}_texel(x0, y0) + ({name}_texel(x0 + 1.0, y0) - {name}_texel(x0, y0)) * fx;
    float foot = {name}_texel(x0, y0 + 1.0) + ({name}_texel(x0 + 1.0, y0 + 1.0) - {name}_texel(x0, y0 + 1.0)) * fx;
    return top + (foot - top) * fy;
}}
             static const float {up}_W = {w}.0, {up}_H = {h}.0;
",
            n = quads.len().max(1),
            all = if quads.is_empty() { "uint4(0u,0u,0u,0u)".to_string() } else { quads.join(",") },
        )
    }
}

/// The lid's words and the price, as covers: the lid's 0 its red, 128 its words' edge and 255 their face; the price's, its red on
/// the sticker's white. And which words the lid's are, as they're translated.
pub(crate) struct Typed {
    pub lid: Mask,
    pub price: Mask,
    words: [String; 2],
}

thread_local! {
    /// What's been set in type on this thread, for the language it was set in.
    static TYPED: RefCell<Option<Typed>> = const { RefCell::new(None) };
}

/// The lid's words, heavy as a toy box's; the price, as a sticker's.
static LID_FACE: crate::feed::fonts::Cast = crate::feed::fonts::Cast { role: "PTV's DON'T GO! box", cuts: &[crate::feed::fonts::Cut::new("Arial", 900, crate::feed::fonts::NORMAL)], track: 0.0 };
static PRICE_FACE: crate::feed::fonts::Cast = crate::feed::fonts::Cast { role: "PTV's price stickers", cuts: &[crate::feed::fonts::Cut::new("Arial", 700, crate::feed::fonts::NORMAL)], track: 0.0 };

/// The lid's field: as wide as the lid is for how deep (1.9 by 1.24), its two lines each in the middle of its half.
const LID_W: usize = 80;
const LID_H: usize = 52;
/// The price's: as the sticker is (0.41 by 0.23).
const PRICE_W: usize = 40;
const PRICE_H: usize = 23;
/// How many times finer the words are set than their field, to measure it from.
const FINER: usize = 4;

impl Typed {
    fn new(words: [String; 2]) -> Typed {
        use crate::feed::sans::Face;
        // `lines` (each its text, how tall its capitals, where their top is, in texels) in `cast`, each in the middle across: as a
        // distance field `w` by `h`, measured on them set `FINER` times finer.
        let field = |w: usize, h: usize, lines: &[(&str, f32, f32)], cast: &'static crate::feed::fonts::Cast| -> Mask {
            let (fw, fh, k) = (w * FINER, h * FINER, FINER as f32);
            let mut inside = vec![false; fw * fh];
            for (text, cap, top) in lines {
                let f = Face::new(cap * k, cap * k * 0.2).cast(cast);
                let x = (fw as f32 - f.width(text) as f32) / 2.0;
                f.each(text, x.round() as i32, (top * k).round() as i32, |px, py, a| {
                    if a >= 0.5 && px >= 0 && py >= 0 && (px as usize) < fw && (py as usize) < fh {
                        inside[py as usize * fw + px as usize] = true;
                    }
                });
            }
            // Each texel: how far its middle is from the nearest fine pixel on the other side of the outline, within four texels.
            let reach = (4.0 * k) as i64;
            let a = (0..w * h)
                .map(|i| {
                    let (cx, cy) = (((i % w) * FINER + FINER / 2) as i64, ((i / w) * FINER + FINER / 2) as i64);
                    let here = inside[cy as usize * fw + cx as usize];
                    let mut near = reach as f32;
                    for y in (cy - reach).max(0)..(cy + reach + 1).min(fh as i64) {
                        for x in (cx - reach).max(0)..(cx + reach + 1).min(fw as i64) {
                            if inside[y as usize * fw + x as usize] != here {
                                near = near.min(((x - cx) as f32).hypot((y - cy) as f32));
                            }
                        }
                    }
                    let d = (near - 0.5).max(0.0) / k * if here { 1.0 } else { -1.0 };
                    (128.0 + d * SPREAD).round().clamp(0.0, 255.0) as u8
                })
                .collect();
            Mask { w, h, a }
        };
        // The lid: both lines the same size, as big as the longer fits.
        let mut cap = LID_H as f32 * 0.36;
        while cap > 4.0 && words.iter().any(|w| Face::new(cap * FINER as f32, cap * 0.8).cast(&LID_FACE).width(w) as f32 > (LID_W * FINER) as f32 * 0.86) {
            cap -= 0.5;
        }
        let lid = field(LID_W, LID_H, &[(words[0].as_str(), cap, LID_H as f32 * 0.25 - cap / 2.0), (words[1].as_str(), cap, LID_H as f32 * 0.72 - cap / 2.0)], &LID_FACE);
        let cap = PRICE_H as f32 * 0.58;
        let price = field(PRICE_W, PRICE_H, &[("$1", cap, (PRICE_H as f32 - cap) / 2.0)], &PRICE_FACE);
        Typed { lid, price, words }
    }

    /// Both covers, as the shaders have them (`lid_at`, `price_at`).
    pub(crate) fn hlsl(&self) -> String {
        self.lid.hlsl("lid") + &self.price.hlsl("price")
    }
}

/// The lid's words and the price set in type on this thread, made now if they haven't been in its language: `with` them.
pub(crate) fn typed_with<T>(with: impl FnOnce(&Typed) -> T) -> T {
    let words = [t::GO_BIG_1.t().to_string(), t::GO_BIG_2.t().to_string()];
    TYPED.with_borrow_mut(|typed| {
        if typed.as_ref().is_none_or(|t| t.words != words) {
            *typed = Some(Typed::new(words));
        }
        with(typed.as_ref().expect("made"))
    })
}

/// The same, made for the textures to sample.
fn set_in_type() {
    typed_with(|_| ());
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum GoShot {
    Box,
    Table,
    Faces,
    Lose,
    BoxEnd,
}

const GO_CUES: [(f32, f32, GoShot); 5] = [(0.0, 15.0, GoShot::Box), (1.2, 5.0, GoShot::Table), (3.4, 7.5, GoShot::Faces), (5.0, 10.0, GoShot::Lose), (6.5, 0.0, GoShot::BoxEnd)];

#[derive(Clone)]
struct DontGo;

/// Where they sit: Mom, Dad, the kid (waists; the kid's back to us).
const MOM_AT: V3 = [-0.78, 0.32, 0.25];
const DAD_AT: V3 = [0.15, 0.3, 0.78];
const KID_AT: V3 = [0.55, 0.26, -0.72];

/// The galley's table, its board, the little pink toilet that's the goal, and the dice popper, popped `pop` (0 to 1).
fn table(pop: f32) -> Mesh {
    let mut m = cube([-0.85, 0.0, -0.5], [0.85, 0.55, 0.5], one(Side::Top, color([150, 100, 60]), color([110, 72, 44])), false);
    m.extend(cube([-0.42, 0.55, -0.32], [0.42, 0.57, 0.32], one(Side::Top, textured(board).unlit(), color([200, 196, 180])), false));
    m.extend(place(&commode(&Kit::plain(color(PINK))), [0.1; 3], [0.0, 0.4, 0.0], [0.0, 0.57, 0.0]));
    m.extend(cube([0.22, 0.57, -0.24], [0.36, 0.6, -0.1], all(color([60, 60, 70])), false));
    m.extend(cube([0.27, 0.6 + 0.1 * pop, -0.19], [0.31, 0.64 + 0.1 * pop, -0.15], all(color(WHITE)), false));
    m
}

/// The family, as they are: Mom nodding, Dad sweating it, the kid bouncing; and whether they've thrown their arms up.
fn family(when: f32, cheer: bool, dad: Option<V3>) -> Mesh {
    let up = if cheer { [(2.8, 0.35, 0.1), (2.8, 0.35, 0.1)] } else { [(0.55, 0.15, 1.0), (0.55, 0.15, 1.0)] };
    let mom = news::Pose { nod: if cheer { -0.1 } else { -0.12 * (when * 6.0).sin().max(0.0) }, talk: cheer, arms: up, ..news::Pose::default() };
    let kid = news::Pose { nod: 0.1, talk: cheer, arms: up, ..news::Pose::default() };
    let pops = news::Pose { nod: -0.05, tilt: 0.06 * (when * 11.0).sin(), arms: [(0.55, 0.15, 1.0), (0.55, 0.15, 1.0)], ..news::Pose::default() };
    let mut m = place(&news::host(&MELLOW, &mom), [1.0; 3], [0.0, -1.1, 0.0], MOM_AT);
    m.extend(place(&news::host(&KID, &kid), [0.75; 3], [0.0, std::f32::consts::PI - 0.3, 0.0], add(KID_AT, [0.0, 0.1 * (when * 9.0).sin().abs(), 0.0])));
    if let Some(at) = dad {
        m.extend(place(&news::host(&DAD, &pops), [1.0; 3], [0.0, 0.15, 0.0], at));
    }
    m
}

impl Reel for DontGo {
    type Shot = GoShot;

    fn cues(&self) -> &'static [(f32, f32, GoShot)] {
        &GO_CUES
    }

    fn length(&self) -> f32 {
        8.0
    }

    fn draw(&self, shot: GoShot, t: f32, sc: &Sc) -> Rows {
        let when = GO_CUES.iter().find(|c| c.2 == shot).map_or(0.0, |c| c.0) + t;
        let c = Ctx { t: when, f: (when * 15.0) as i64, ..Ctx::default() };
        let words = [t::GO_BIG_1.t().to_string(), t::GO_BIG_2.t().to_string()];
        match shot {
            GoShot::Box => news::sting(sc, &words, news::Tone::News, (t * 15.0).round() as i64),
            GoShot::Table => {
                // Over the kid's shoulder, hand-held: the board, the popper popping.
                let w = reel::handheld(when, 1.0);
                let cam = sc.cam(add([0.85, 1.35, -1.55], w), add([-0.1, 0.95, 0.35], [w[1], w[0], 0.0]), 56.0).rolled(reel::sway(when, 1.0));
                let mut fr = sc.frame(solid([40, 40, 44]));
                let pop = if ((t * 5.0).round() as i64) % 3 == 1 { 1.0 } else { 0.0 };
                fr.draw(&with(with(super::crib::HALL.clone(), table(pop)), family(when, false, Some(DAD_AT))), &cam, 0.6, &c);
                for i in 0..2 {
                    fr.blob(&cam, [0.29, 0.62, -0.17], 0.07 - 0.01 * i as f32, if i == 0 { [210, 230, 250] } else { [236, 244, 255] });
                }
                let mut rows = halved(&fr, sc);
                let y = rows.h - 21 * sc.dot;
                reel::caption(&mut rows, sc, t::GO_RULES.t(), 3, y);
                rows
            }
            GoShot::Faces => {
                // Each face in the lens, squirming: Dad sweating, Mom nodding, the kid bouncing; a whip between them.
                let cut = ((t / 0.5) as usize).min(2);
                let into = t - cut as f32 * 0.5;
                let (look, pose, bob) = match cut {
                    0 => (DAD, news::Pose { nod: -0.05, tilt: 0.08 * (when * 13.0).sin(), talk: true, ..news::Pose::default() }, 0.0),
                    1 => (MELLOW, news::Pose { nod: -0.15 * (when * 9.0).sin().abs(), ..news::Pose::default() }, 0.0),
                    _ => (KID, news::Pose { talk: true, nod: 0.05, ..news::Pose::default() }, 0.05 * (when * 16.0).sin()),
                };
                let at_face = [0.0, 0.62 + 0.24 + bob, -0.15];
                let (eye, target) = reel::lurch(at_face, 0.42);
                let cam = sc.cam(eye, target, reel::LURCH_FOV);
                let mut fr = sc.frame(solid([40, 40, 44]));
                let hall = place(&super::crib::HALL, [1.0; 3], [0.0, 0.3 * cut as f32, 0.0], [0.0, -0.4, 1.6]);
                fr.draw(&with(hall, news::host(&look, &pose)), &cam, 0.6, &c);
                if cut == 0 {
                    for i in 0..3 {
                        let fall = (into * 1.5 + i as f32 * 0.33).rem_euclid(1.0);
                        fr.blob(&cam, [-0.12 + 0.12 * i as f32, at_face[1] + 0.12 - 0.3 * fall, -0.17], 0.018, [200, 230, 255]);
                    }
                }
                reel::fisheye(&mut fr, 0.45);
                if cut > 0 && into < 0.1 {
                    reel::smear(&mut fr, (18.0 * sc.s) as usize);
                }
                let mut rows = halved(&fr, sc);
                reel::top(&mut rows, sc, if cut == 2 { t::GO_HOLD_2.t() } else { t::GO_HOLD.t() }, 1);
                rows
            }
            GoShot::Lose => {
                // Dad's gone at speed; the rest throw their arms up.
                let cam = sc.cam([0.35, 1.45, -2.2], [0.0, 0.95, 0.3], 60.0);
                let mut fr = sc.frame(solid([40, 40, 44]));
                let dad = (t < 0.7).then(|| add(DAD_AT, [5.0 * (t / 0.7).powi(2), 0.0, 0.0]));
                fr.draw(&with(with(super::crib::HALL.clone(), table(0.0)), family(when, t >= 0.5, dad)), &cam, 0.6, &c);
                let mut rows = halved(&fr, sc);
                if t >= 0.3 {
                    reel::top(&mut rows, sc, t::GO_LOSE.t(), 2);
                }
                rows
            }
            GoShot::BoxEnd => {
                // The box, a starburst on its corner.
                let cam = sc.cam([0.0, 2.9, -1.3], [0.0, 0.0, 0.05], 40.0);
                let mut fr = sc.frame(sunburst(sc, [255, 150, 40], [230, 80, 40], 0.2, 14.0));
                // On the feed, its words in type.
                let lid = if super::fine::fine() {
                    set_in_type();
                    lid_fine
                } else {
                    lid
                };
                let lid_box = cube([-0.95, -0.14, -0.62], [0.95, 0.0, 0.62], one(Side::Top, textured(lid).unlit(), color([150, 20, 30])), false);
                fr.draw(&place(&lid_box, [1.0; 3], [0.0, -0.12, 0.0], [0.0, 0.0, -0.5]), &cam, 0.6, &c);
                let mut rows = halved(&fr, sc);
                if let Some((x, y, _)) = on_screen(&cam, add(turn([0.88, 0.0, -0.55], [0.0, -0.12, 0.0]), [0.0, 0.0, -0.5])) {
                    starburst(&mut rows, x, y, 7.0 * sc.s, 9.0, [255, 230, 40]);
                }
                reel::top(&mut rows, sc, t::GO_BOX.t(), 3);
                rows
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spot() -> Spot {
        let now = Now { online: true, reading: Some(news::tests::reading(29.0)), checked: Some(1000), seq: 1, ..Now::default() };
        Spot::of(&now)
    }

    #[test]
    fn every_ad_plays_through_holding_still_between_pictures() {
        let s = spot();
        // The design's counts, a few either way: the lawyer 11, Madame P 13, Sal 71, the Soyuz 85, Recyclo-ade 53, DON'T GO! 57.
        reel::try_out_between(Law, 8, 16);
        reel::try_out_between(Psychic { spot: s.clone() }, 10, 18);
        reel::try_out_between(Sal, 55, 85);
        reel::try_out_between(Brougham, 70, 95);
        reel::try_out_between(Elixir { tank: 0.29 }, 40, 65);
        reel::try_out_between(DontGo, 45, 70);
    }

    #[test]
    fn every_caption_fits_and_has_its_letters() {
        for (language, l) in crate::lang::LANGUAGES.iter().enumerate() {
            for id in t::all() {
                let text = crate::lang::fill(id.of(language), &[("level", &100), ("time", &"23:59")]);
                let big = id.key().ends_with("BIG") || id.key().starts_with("GO_BIG");
                for line in reel::lines(&text) {
                    assert!(line.chars().count() <= if big { 8 } else { 16 }, "{}: {}: {line}", l.code, id.key());
                    assert!(line.chars().all(|c| c == ' ' || glyph(c) != [0; 5]), "{}: {}: {line}", l.code, id.key());
                }
                assert!(reel::lines(&text).len() <= 3 && !text.trim().is_empty(), "{}: {}", l.code, id.key());
            }
        }
        // The bubble's word fits the bubble, on the smallest screen.
        for language in 0..crate::lang::LANGUAGES.len() {
            assert!(t::LAW_OBJECTION.of(language).chars().count() * 4 + 5 <= 64, "{}", t::LAW_OBJECTION.of(language));
        }
    }

    #[test]
    fn a_break_never_has_the_same_ad_twice_and_the_shows_is_another() {
        for day in [20_000, 20_001, 20_002] {
            let mut seen = vec![0; ADS.len()];
            for pod in 0..24 * breaks() {
                let [a, b] = pod_ads(day, pod);
                assert_ne!(a, b, "day {day}, break {pod}");
                seen[a] += 1;
                seen[b] += 1;
            }
            assert!(seen.iter().all(|n| *n == seen[0]), "dealt round evenly: {seen:?}");
            for hour in 0..24 {
                let feature = CLOCK.iter().position(|(_, p)| *p == Prog::Feature).unwrap();
                let k = CLOCK[..feature].iter().filter(|(_, p)| *p == Prog::Show(BREAK)).count() as i64 - 1;
                assert!(!pod_ads(day, hour * breaks() + k).contains(&act_ad(day, hour)), "day {day}, hour {hour}");
            }
        }
        // A break on the clock is the clock's own; one asked for, the run's next.
        let at = |second: i64| When { day: 20_000, hour: 9, second, often: 0, seen: true, back: (0, 0), now_ms: 0 };
        let first = CLOCK.iter().find(|(_, p)| *p == Prog::Show(BREAK)).unwrap().0;
        assert_eq!(pod_turn(&at(first + 5), || 99), 9 * breaks());
        assert_eq!(pod_turn(&at(first + SLOT_GRACE + 5), || 99), 24 * breaks() + 99);
    }

    #[test]
    fn a_break_is_two_ads_a_beat_apart_and_sometimes_the_catchphrase() {
        use crate::tv::Canvas;
        let s = spot();
        let (w, h) = (85, 48);
        let mut lengths = Vec::new();
        for pod in 0..9 {
            let mut b = pod_of(&s, 20_000, pod);
            let (mut ms, mut sent, mut black) = (0, 0, 0);
            let mut px = vec![0u8; w * h * 4];
            while let Some(drew) = b.frame(16, &mut Canvas { w, h, px: &mut px }) {
                if drew {
                    sent += 1;
                    black += usize::from(px.chunks(4).all(|p| p[..3] == [0, 0, 0]));
                }
                ms += 16;
                assert!(ms < 40_000);
            }
            let [a, b] = pod_ads(20_000, pod);
            let sting = hash(&[20_000, pod, 39]).is_multiple_of(3) && ADS[b].name != SAL;
            assert!(black >= if sting { 2 } else { 1 }, "the beats of black: {black}");
            lengths.push((ADS[a].name, ADS[b].name, sting, ms, sent));
        }
        println!("{lengths:?}");
        assert!(lengths.iter().all(|(.., ms, _)| (13_000..25_000).contains(ms)));
        assert!(lengths.iter().any(|l| l.2) && lengths.iter().any(|l| !l.2), "one in three or so with the catchphrase");
    }

    #[test]
    fn madame_p_sees_what_the_telemetry_says() {
        let mut s = spot();
        assert_eq!(Psychic { spot: s.clone() }.vision(), t::PSYCHIC_RISE.t());
        s.water.urine = 0.93;
        assert_eq!(Psychic { spot: s.clone() }.vision(), t::PSYCHIC_FULL.t());
        s.empty_by = Some("16:40".into());
        assert_eq!(Psychic { spot: s.clone() }.vision(), t::PSYCHIC_EMPTY.with(&[("time", &"16:40")]));
        s.lost = true;
        assert_eq!(Psychic { spot: s }.vision(), t::PSYCHIC_LOST.t());
        // And the pouch is as full as the tank.
        let pee = |p: &[Rgb]| p.iter().filter(|c| c[0] > 200 && c[1] > 160 && c[2] < 90).count();
        let at = |tank: f32| reel::picture(&Elixir { tank }, (6.5 * 15.0) as usize, 85, 48);
        assert!(pee(&at(0.9)) > pee(&at(0.1)) + 10);
    }
}
