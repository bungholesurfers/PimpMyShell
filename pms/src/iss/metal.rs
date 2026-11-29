//! HEADBLADDERS BALL, on Number One: the late-night metal show, where the pyro's pee yellow and the headbanging is a full
//! bladder. Lightning, then the chrome logo (spikes off its letters) over a wall of flame; PJ Riki Tinkle (long black hair,
//! leather, shades) headbangs, horns up, as flame jets go off along the stage; and the band's DISTILLATOR: the station's urine
//! processor, its drum turning while it's distilling, and its song what it's doing (BOILING POINT, STANDBY ME). Then the
//! verdict on the tank (BREWTAL; DOOM at 90% and over, VOID under 10), and a goodbye. About 20 s.
//!
//! What moves costs: the flames at 8 to 12 frames a second while they burn, the headbanging at 6, the drum at 5 while it
//! turns, and the captions a picture each; nothing between. The strobe's red is never more than twice a second.

use std::f32::consts::PI;
use std::sync::LazyLock;

use super::bumps::{Rows, Sc, halved, solid};
use super::news::{Beat, Look, PEE, Paint, Pose, RED, Show, WHITE, band, chrome_text, host, still, text_width};
use super::solid::{Cam, Ctx, Frame, Mesh, Rgb, Side, add, all, color, cube, ease, mix, noise, one, place, textured, turn};
use super::{Bump, DISTILLING, Now};
use crate::lang::ptv_news as t;

const STEEL: Rgb = [168, 174, 190];
const LEATHER: Rgb = [34, 32, 38];
const STAGE: Rgb = [24, 22, 26];

/// PJ Riki Tinkle.
const RIKI: Look = Look { skin: [214, 164, 122], hair: [22, 18, 24], long: true, jacket: LEATHER, shirt: [120, 120, 130], rolled: false };

/// A beat of the show.
enum What {
    /// The open: lightning, then the logo over the flames; and the logo as the flames die down, to close.
    Open { lightning: bool },
    Close,
    /// The host: banging (a frame down, a frame up), horns up and the pyro going, or just there, talking; with a caption.
    Host { bang: bool, horns: bool, pyro: bool, lines: [String; 2] },
    /// The band: the processor, its drum turning or not, with a caption.
    Band { lines: [String; 2] },
}

struct Metal {
    /// How full the tank is, 0 to 1: the flames' tips go from red (empty) to pee (full).
    tank: f32,
    distilling: bool,
    /// The processor's light.
    light: Rgb,
}

/// The flames' colors, from the root (0) to the tip (1).
fn flame(k: f32, tank: f32, n: i64) -> Rgb {
    let tip = mix([230, 40, 20], PEE, tank);
    if k < 0.2 {
        [255, 250, 220]
    } else if k < 0.55 {
        if n & 1 == 0 { PEE } else { [255, 236, 110] }
    } else {
        mix(PEE, tip, (k - 0.55) / 0.45)
    }
}

/// A flame jet from `at`, `power` of its height (0 to 1), its flicker frame `f`.
fn jet(fr: &mut Frame, cam: &Cam, at: [f32; 3], power: f32, f: i64, which: i64, tank: f32) {
    if power <= 0.02 {
        return;
    }
    let n = 12;
    for i in (0..n).rev() {
        let k = i as f32 / n as f32;
        let wob = (noise(&[i, which, f]) as f32 / 255.0 - 0.5) * 0.12 * k;
        let p = [at[0] + wob, at[1] + k * 1.8 * power, at[2]];
        let r = (0.16 * (1.0 - k * 0.8) + noise(&[i, which, f, 2]) as f32 / 255.0 * 0.05) * power.sqrt();
        fr.blob(cam, p, r, flame(k, tank, noise(&[i, f])));
    }
}

/// A wall of flame along the bottom of the picture, `power` high: for the open.
fn wall(fr: &mut Frame, cam: &Cam, power: f32, f: i64, tank: f32) {
    for j in 0..20i64 {
        let x = -2.66 + j as f32 * 0.28;
        let h = power * (0.5 + noise(&[j, f, 5]) as f32 / 255.0 * 0.6);
        jet(fr, cam, [x, -1.25, 0.0], h, f, j, tank);
    }
}

fn grille(_: &Ctx, _: [i32; 2], u: f32, v: f32, _o: [f32; 3]) -> Rgb {
    // Two speakers, one over the other.
    let (fu, fv) = (u - 0.5, (v * 2.0).rem_euclid(1.0) - 0.5);
    let r = fu * fu + fv * fv;
    if !(0.06..0.94).contains(&u) || !(0.04..0.96).contains(&v) {
        [60, 58, 64]
    } else if r < 0.012 {
        [70, 70, 78]
    } else if r < 0.13 {
        [14, 14, 16]
    } else {
        [34, 34, 38]
    }
}

fn stage_top(_: &Ctx, _: [i32; 2], _u: f32, _v: f32, o: [f32; 3]) -> Rgb {
    if ((o[0] / 0.4).floor() as i64 + (o[2] / 0.4).floor() as i64) % 2 != 0 { [40, 10, 12] } else { [16, 14, 18] }
}

/// The stage: its floor, a stack of amps either side, and the stage's front, as high as the host's waist.
static STAGE_SET: LazyLock<Mesh> = LazyLock::new(|| {
    let mut set = cube([-4.0, -0.1, -1.0], [4.0, 0.0, 3.0], one(Side::Top, textured(stage_top), color(STAGE)), false);
    for x in [-1.75f32, 1.15] {
        for (y0, y1) in [(0.0, 0.8), (0.8, 1.6), (1.6, 2.4)] {
            set.extend(cube([x, y0, 0.6], [x + 0.6, y1 - 0.03, 1.0], one(Side::Front, textured(grille).unlit(), color([50, 48, 54])), false));
        }
    }
    set.extend(cube([-3.0, 0.0, -0.7], [3.0, 0.42, -0.45], one(Side::Front, color([20, 18, 22]), color([90, 20, 24])), false));
    set.extend(cube([-3.0, 0.4, -0.72], [3.0, 0.44, -0.43], all(color(RED).unlit()), false));
    set
});

fn facet(c: &Ctx, param: [i32; 2], u: f32, v: f32, _o: [f32; 3]) -> Rgb {
    if param[0] % 2 == 1 {
        // A window on the pee, boiling.
        if (0.08..0.92).contains(&u) && (0.15..0.85).contains(&v) {
            let b = noise(&[(u * 9.0) as i64, (v * 5.0) as i64, c.f]);
            return if b > 225 { [255, 244, 170] } else { PEE };
        }
        return [90, 94, 106];
    }
    if (u * 6.0).rem_euclid(1.0) < 0.1 && (v < 0.15 || v > 0.85) { [220, 224, 236] } else { STEEL }
}

/// DISTILLATOR: the urine processor, as the band. A drum turning on its axis (the distillation assembly, as it really is) with
/// windows on the pee, a tank beside it, pipes, and its light; turned `angle`.
fn distillator(angle: f32, light: Rgb) -> Mesh {
    let mut m = cube([-1.0, 0.0, -0.5], [1.0, 0.36, 0.5], all(color([70, 72, 84])), false);
    let (r, len) = (0.55f32, 1.3f32);
    let width = 2.0 * r * (PI / 12.0).tan();
    for k in 0..12 {
        let a = angle + k as f32 * PI / 6.0;
        let plate = cube([-len / 2.0, -width / 2.0, -0.03], [len / 2.0, width / 2.0, 0.0], one(Side::Front, textured(facet).with([k, 0]), color([120, 124, 136])), false);
        m.extend(place(&plate, [1.0; 3], [a, 0.0, 0.0], add(turn([0.0, 0.0, -r], [a, 0.0, 0.0]), [0.0, 0.95, 0.0])));
    }
    // Its axle, through hubs at either end, on stands.
    for x in [-len / 2.0 - 0.1, len / 2.0] {
        m.extend(cube([x, 0.8, -0.12], [x + 0.1, 1.1, 0.12], all(color([110, 112, 124])), false));
        m.extend(cube([x + 0.02, 0.36, -0.06], [x + 0.08, 0.8, 0.06], all(color([90, 92, 104])), false));
    }
    m.extend(cube([0.8, 0.36, -0.2], [1.15, 1.35, 0.2], one(Side::Front, textured(facet).with([1, 0]), color([120, 124, 136])), false));
    m.extend(cube([0.2, 1.5, -0.06], [1.0, 1.58, 0.06], all(color(STEEL)), false));
    m.extend(cube([0.93, 1.35, -0.06], [1.01, 1.58, 0.06], all(color(STEEL)), false));
    m.extend(cube([-0.18, 0.12, -0.52], [0.18, 0.26, -0.5], all(color(light).unlit()), false));
    m
}

/// The camera on the host, and on the band.
fn host_cam(sc: &Sc) -> Cam {
    sc.cam([0.0, 1.3, -2.8], [0.0, 1.06, 0.0], 30.0)
}

/// Behind the host, a glow of stage light, so they stand out black against it: red, or the strobe's brighter red.
fn glow(sc: &Sc, strobe: bool) -> impl Fn(usize, usize) -> Rgb {
    let (cx, cy, r) = (sc.rw as f32 / 2.0, sc.rh as f32 * 0.32, sc.rh as f32 * 0.75);
    let middle = if strobe { [210, 30, 40] } else { [120, 26, 70] };
    move |x, y| {
        let d = (x as f32 - cx).hypot((y as f32 - cy) * 1.2) / r;
        mix(middle, [6, 3, 8], d)
    }
}

impl Metal {
    fn ctx(f: i64) -> Ctx {
        Ctx { f, ..Ctx::default() }
    }

    fn open(&self, sc: &Sc, lightning: bool, f: i64) -> Rows {
        let cam = sc.cam([0.0, 0.0, -4.0], [0.0, 0.0, 0.0], 45.0);
        if lightning {
            // Dark, the bolt, dark, the bolt again: the flash is the frame after each.
            let lit = f == 1 || f == 4;
            let mut rows = halved(&sc.frame(solid(if lit { [235, 235, 255] } else { [4, 4, 8] })), sc);
            if f == 1 || f == 3 || f == 4 {
                bolt(&mut rows, sc, f);
            }
            return rows;
        }
        let mut fr = sc.frame(solid([6, 2, 4]));
        let power = ease(f as f32 / 6.0) * (1.0 - 0.6 * ease((f as f32 - 12.0) / 8.0));
        wall(&mut fr, &cam, power, f, self.tank);
        let mut rows = halved(&fr, sc);
        if f >= 3 {
            logo(&mut rows, sc);
        }
        rows
    }

    fn stage(&self, sc: &Sc, bang: Option<bool>, horns: bool, pyro: Option<i64>, f: i64) -> Rows {
        let cam = host_cam(sc);
        let strobe = pyro.is_some_and(|p| (p / 3) % 2 == 0 && p < 9);
        let mut fr = sc.frame(glow(sc, strobe));
        let pose = match bang {
            Some(true) => Pose { nod: -0.55, swing: -0.7, arms: [(0.25, 0.15, 0.5), (0.25, 0.15, 0.5)], ..Pose::default() },
            Some(false) => Pose { nod: 0.22, swing: 0.55, arms: [(0.2, 0.2, 0.3), (0.2, 0.2, 0.3)], ..Pose::default() },
            None if horns => Pose { nod: -0.1, swing: -0.1, talk: true, arms: [(2.85, 0.3, 0.1), (2.85, 0.3, 0.1)], horns: [true, true], ..Pose::default() },
            None => Pose { talk: f == 0, nod: if f == 0 { -0.08 } else { 0.0 }, arms: [(0.15, 0.12, 0.2), (2.75, 0.3, 0.1)], horns: [false, true], ..Pose::default() },
        };
        let mut mesh = STAGE_SET.clone();
        mesh.extend(place(&host(&RIKI, &pose), [1.0; 3], [0.0; 3], [0.0, 0.42, 0.0]));
        fr.draw(&mesh, &cam, if strobe { 0.75 } else { 0.55 }, &Metal::ctx(f));
        if let Some(p) = pyro {
            let power = ease(p as f32 / 3.0) * (1.0 - ease((p as f32 - 7.0) / 4.0));
            // Behind the host, between them and the amps: they stand black against it.
            for (i, x) in [-1.1f32, -0.68, 0.68, 1.1].into_iter().enumerate() {
                jet(&mut fr, &cam, [x, 0.3, 0.45], power, p, i as i64, self.tank);
            }
        }
        halved(&fr, sc)
    }

    fn band(&self, sc: &Sc, f: i64) -> Rows {
        let cam = sc.cam([0.6, 1.5, -3.6], [0.0, 0.9, 0.0], 36.0);
        let mut fr = sc.frame(glow(sc, false));
        let turn = if self.distilling { f as f32 * PI / 16.0 } else { 0.0 };
        let mut mesh = STAGE_SET.clone();
        mesh.extend(place(&distillator(turn, self.light), [1.0; 3], [0.0, -0.25, 0.0], [0.0, 0.0, 0.1]));
        fr.draw(&mesh, &cam, 0.55, &Metal::ctx(f));
        // Steam off its top, while it's cooking.
        if self.distilling {
            for i in 0..5i64 {
                let k = ((f + i * 3) % 15) as f32 / 15.0;
                fr.blob(&cam, [0.62 + 0.05 * (i as f32 - 2.0), 1.6 + k * 0.7, 0.1], 0.05 + 0.08 * k, mix([230, 230, 236], [60, 60, 66], k));
            }
        }
        halved(&fr, sc)
    }
}

/// Lightning, top to bottom: a jag of it, where frame `f` has it.
fn bolt(rows: &mut Rows, sc: &Sc, f: i64) {
    let d = sc.dot;
    let mut x = rows.w / 2 + (noise(&[f, 1]) - 128) * rows.w / 600;
    let step = (4.0 * sc.s).max(2.0) as i64;
    let mut y = 0;
    while y < rows.h {
        let nx = x + (noise(&[f, y]) - 128) * step / 64;
        for k in 0..step {
            let px = x + (nx - x) * k / step;
            for t in 0..d {
                rows.set(px + t, y + k, WHITE);
                rows.set(px + t + d, y + k, [150, 150, 255]);
            }
        }
        x = nx;
        y += step;
    }
}

/// The logo: HEADBLADDERS, and BALL twice the size under it, chrome with a red edge and spikes.
fn logo(rows: &mut Rows, sc: &Sc) {
    let d = sc.dot;
    let (a, b) = (t::METAL_1.t(), t::METAL_2.t());
    let top = (rows.h - 18 * d) / 2 - 4 * d;
    chrome_text(rows, a, (rows.w - text_width(a, d)) / 2, top, d, RED, true);
    chrome_text(rows, b, (rows.w - text_width(b, 2 * d)) / 2, top + 8 * d, 2 * d, RED, false);
}

impl Paint<What> for Metal {
    fn paint(&mut self, what: &What, f: i64, _fps: i64, sc: &Sc) -> Rows {
        match what {
            What::Open { lightning } => self.open(sc, *lightning, f),
            What::Close => self.open(sc, false, 19),
            What::Host { bang, horns, pyro, lines } => {
                let bang = bang.then_some(f % 2 == 0);
                let mut rows = self.stage(sc, bang, *horns, pyro.then_some(f), f);
                band(&mut rows, sc, lines, PEE);
                rows
            }
            What::Band { lines } => {
                let mut rows = self.band(sc, f);
                band(&mut rows, sc, lines, PEE);
                rows
            }
        }
    }
}

/// The processor's song, and its light: what it's doing.
fn song(processor: Option<u32>) -> (&'static str, Rgb) {
    match processor {
        Some(DISTILLING) => (t::SONG_DISTILLING.t(), [60, 230, 90]),
        Some(32) => (t::SONG_STANDBY.t(), [255, 170, 30]),
        Some(2) => (t::SONG_STOPPED.t(), [230, 30, 30]),
        Some(4) => (t::SONG_SHUT_DOWN.t(), [230, 30, 30]),
        Some(8) => (t::SONG_MAINTENANCE.t(), [60, 140, 255]),
        Some(64) => (t::SONG_IDLE.t(), [255, 170, 30]),
        Some(128) => (t::SONG_STARTING.t(), [60, 140, 255]),
        _ => (t::SONG_UNKNOWN.t(), [80, 80, 90]),
    }
}

/// The show, as `level` (or none known) and `processor` make it: its beats, and when it ends.
fn beats(level: Option<f32>, processor: Option<u32>) -> (Vec<Beat<What>>, i64) {
    let lines = |a: &str, b: &str| [a.to_string(), b.to_string()];
    let on_stage = |bang: bool, horns: bool, pyro: bool, lines: [String; 2]| What::Host { bang, horns, pyro, lines };
    let distilling = processor == Some(DISTILLING);
    let (tune, _) = song(processor);
    let level = level.map(|l| l.round().clamp(0.0, 100.0) as i64);
    let word = match level {
        Some(l) if l >= 90 => t::DOOM.t(),
        Some(l) if l < 10 => t::VOID.t(),
        _ => t::BRUTAL.t(),
    };
    let verdict = level.map_or_else(|| "??".to_string(), |l| t::VERDICT.with(&[("level", &l)]));
    let beats = vec![
        Beat { at: 0, fps: 10, frames: 6, what: What::Open { lightning: true } },
        Beat { at: 600, fps: 8, frames: 20, what: What::Open { lightning: false } },
        Beat { at: 3200, fps: 5, frames: 2, what: on_stage(false, false, false, lines(t::HOST.t(), t::LIVE.t())) },
        Beat { at: 5700, fps: 6, frames: 16, what: on_stage(true, false, false, lines(t::READY_1.t(), t::READY_2.t())) },
        Beat { at: 8700, fps: 12, frames: 12, what: on_stage(false, true, true, lines(t::HORNS_1.t(), t::HORNS_2.t())) },
        Beat { at: 11_200, fps: 5, frames: if distilling { 15 } else { 1 }, what: What::Band { lines: lines(t::BAND.t(), if distilling { t::DISTORTION_ON.t() } else { t::DISTORTION_OFF.t() }) } },
        Beat { at: 14_200, fps: 5, frames: if distilling { 12 } else { 1 }, what: What::Band { lines: lines(t::PLAYING.t(), tune) } },
        Beat { at: 16_700, fps: 12, frames: 12, what: on_stage(false, true, true, lines(&verdict, word)) },
        Beat { at: 18_900, fps: 6, frames: 6, what: on_stage(true, false, false, lines(t::METAL_BYE_1.t(), t::METAL_BYE_2.t())) },
        still(20_400, What::Close),
    ];
    (beats, 21_400)
}

/// HEADBLADDERS BALL, as `now` has it.
pub(crate) fn metal(now: &Now) -> Box<dyn Bump> {
    let r = now.reading.as_ref().filter(|_| now.failures < 3);
    let (level, processor) = (r.and_then(|r| r.urine), r.and_then(|r| r.processor));
    let (beats, end) = beats(level, processor);
    Box::new(Show::new(beats, end, Metal { tank: super::tank_of(now), distilling: processor == Some(DISTILLING), light: song(processor).1 }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::iss::news::INK;
    use crate::iss::news::tests::{now_at, run};

    fn playing(level: f32, processor: u32) -> Box<dyn Bump> {
        let mut now = now_at(level);
        now.reading.as_mut().unwrap().processor = Some(processor);
        metal(&now)
    }

    #[test]
    fn it_ends_and_pays_for_motion_only() {
        for processor in [DISTILLING, 32] {
            let (drawn, ms, _) = run(playing(61.0, processor).as_mut(), 85, 48);
            assert!((20_000..22_000).contains(&ms), "{ms}");
            assert!(drawn < 140, "{drawn} pictures");
        }
        // Not distilling, the drum holds still: fewer pictures.
        let (still, _, _) = run(playing(61.0, 32).as_mut(), 85, 48);
        let (turning, _, _) = run(playing(61.0, DISTILLING).as_mut(), 85, 48);
        assert!(still + 20 <= turning, "{still} {turning}");
    }

    #[test]
    fn it_draws_at_every_size() {
        for (w, h) in [(85, 48), (107, 60), (170, 96), (64, 48), (3, 2)] {
            let (_, _, pictures) = run(playing(95.0, DISTILLING).as_mut(), w, h);
            assert!(pictures.iter().all(|p| p.len() == w * h * 4));
        }
        // The flames are pee, and the logo's edge is red.
        let (_, _, pictures) = run(playing(80.0, DISTILLING).as_mut(), 170, 96);
        let has = |p: &[u8], c: Rgb| p.chunks(4).any(|q| [q[2], q[1], q[0]] == c);
        assert!(pictures.iter().any(|p| has(p, PEE)));
        assert!(pictures.iter().any(|p| has(p, RED) && has(p, INK)));
    }

    #[test]
    fn the_song_is_what_the_processor_is_doing() {
        assert_eq!(song(Some(DISTILLING)).0, t::SONG_DISTILLING.t());
        assert_eq!(song(Some(32)).0, t::SONG_STANDBY.t());
        assert_eq!(song(None).0, t::SONG_UNKNOWN.t());
        let said = |level: f32| {
            let (beats, _) = beats(Some(level), Some(32));
            beats
                .iter()
                .filter_map(|b| match &b.what {
                    What::Host { lines, .. } => Some(lines[1].clone()),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        assert!(said(95.0).contains(&t::DOOM.t().to_string()));
        assert!(said(4.0).contains(&t::VOID.t().to_string()));
        assert!(said(50.0).contains(&t::BRUTAL.t().to_string()));
    }
}
