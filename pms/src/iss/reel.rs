//! What PTV's shows have in common (throne.rs, crib.rs): a show is a run of shots, each from when it starts and how many
//! pictures a second it moves at (none: it's held), drawn as the bumps are (bumps.rs, solid.rs). Played on the bumps' clock, 15
//! frames a second, but a picture's only made when its shot has moved on, and only sent when it isn't the one before: each costs
//! Explorer a frame for the whole taskbar. All it knows of the world is the station's water as it was when it started. A show can
//! have an ad break in it (`broken`), and part of one can play on its own (`roll_range`).
//!
//! And a 1985 camera crew's moves, a line each, for the shows, the ads and the bumps: the hand-held's wobble and roll, an orbit, a
//! dolly zoom, a crash zoom, a face in the lens, a whip pan's blur, a porthole; with `Cam::rolled` (solid.rs) for a Dutch angle.
//!
//! The captions are in lang/ (`[ptv_shows]`): a card each, a line to each new line, sixteen letters a line at most (the 3x5
//! font's, at a dot a pixel on a 64-pixel screen), and capitals only.
//!
//! And YOU ARE WATCHING, the channel telling whoever's just tuned in or looked over what's on: a crawl along the bottom of a
//! show (`Reel::marquee`), drawn into whatever pictures the show's sending anyway; or, where a show's own band has the bottom (the
//! news, the metal show), pushed on along the top (`push`).

use super::bumps::{FPS, INK, Rows, Sc, WHITE, halved};
use pms_draw::solid::{Effect, Frame, Rgb, V3, add, ease, mul, norm, shade, sub};
use super::{Bump, Now};
use crate::tv::Canvas;

/// What a show knows of the station: how full its urine tank and its drinking water are (0 to 1), and whether the urine's being
/// distilled (and the tank draining).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Water {
    pub urine: f32,
    pub drinking: f32,
    pub distilling: bool,
}

impl Water {
    /// As it is now; what isn't known, as it was in the design.
    pub(super) fn of(now: &Now) -> Water {
        let r = now.reading.as_ref();
        Water {
            urine: super::tank_of(now),
            drinking: r.and_then(|r| r.drinking).map_or(0.67, |v| (v / 100.0).clamp(0.0, 1.0)),
            distilling: r.and_then(|r| r.processor) == Some(super::DISTILLING),
        }
    }
}

/// A level, in whole percent.
pub(super) fn percent(level: f32) -> i64 {
    (level.clamp(0.0, 1.0) * 100.0).round() as i64
}

/// A show: its cues (each shot: when it starts, in seconds, how many pictures a second it moves at, and which it is), how long it
/// is, and a picture of a shot, `t` seconds into it.
pub(super) trait Reel: Send + 'static {
    type Shot: Copy;
    fn cues(&self) -> &'static [(f32, f32, Self::Shot)];
    fn length(&self) -> f32;
    fn draw(&self, shot: Self::Shot, t: f32, sc: &Sc) -> Rows;

    /// YOU ARE WATCHING over it: from when, in seconds, and its name, as UP NEXT says it. Only over shots that have the bug, as it
    /// draws the bug again over its strip; and done before an act break.
    fn marquee(&self) -> Option<(f32, crate::lang::ptv::Id)> {
        None
    }

    /// The Windows face its words are set in on the feed (fine.rs's `set_in`), if they're someone else's: a sponsor's ad had its
    /// words set as its own agency set them, where PTV's shows have the channel's round strokes.
    fn cast(&self) -> Option<&'static crate::feed::fonts::Cast> {
        None
    }
}

/// Which cue frame `f` is in, which of that shot's pictures, and how far into the shot that picture is, in seconds: frames with
/// the same cue and picture are the same picture.
pub(super) fn cue<S>(cues: &[(f32, f32, S)], f: usize) -> (usize, usize, f32) {
    let t = f as f32 / FPS as f32 + 1e-4;
    let i = cues.iter().rposition(|(from, ..)| *from <= t).unwrap_or(0);
    let (from, rate, _) = cues[i];
    if rate <= 0.0 {
        return (i, 0, 0.0);
    }
    let step = ((t - from) * rate).floor().max(0.0) as usize;
    (i, step, step as f32 / rate)
}

/// How many frames `reel` has, at 15 a second.
pub(super) fn frames<R: Reel>(reel: &R) -> usize {
    (reel.length() * FPS as f32).round() as usize
}

/// Frame `f` of `reel`, `w` by `h`: the picture, top row first.
pub(super) fn picture<R: Reel>(reel: &R, f: usize, w: usize, h: usize) -> Vec<Rgb> {
    let cues = reel.cues();
    let (i, _, t) = cue(cues, f.min(frames(reel).saturating_sub(1)));
    let draw = || reel.draw(cues[i].2, t, &Sc::new(w.max(1), h.max(1))).px;
    match reel.cast() {
        Some(cast) => super::fine::set_in(cast, draw),
        None => draw(),
    }
}

/// Which cue and which of its pictures, at what size: a picture of a show's own.
type Shot = (usize, usize, usize, usize);

/// A show, playing: its frames from `from` to `to` (not the last).
struct Rolling<R> {
    reel: R,
    from: usize,
    to: usize,
    ms: i64,
    /// The cue and picture last made, at what size, and YOU ARE WATCHING's step if it asked for that picture; and the picture last
    /// sent.
    made: Option<(Shot, Option<i64>)>,
    sent: Option<Vec<Rgb>>,
    /// The show's own picture last made, and which, before what's over it: a step of YOU ARE WATCHING's alone doesn't draw the
    /// show again.
    plain: Option<(Shot, Vec<Rgb>)>,
}

impl<R: Reel> Rolling<R> {
    /// When it ends, in ms from its start.
    fn end(&self) -> i64 {
        super::up(self.to.saturating_sub(self.from) as u64 * 1000, FPS as u64) as i64
    }
}

impl<R: Reel> Bump for Rolling<R> {
    fn frame(&mut self, ms: i64, c: &mut Canvas) -> Option<bool> {
        self.ms += ms;
        let f = self.from + (self.ms.max(0) * FPS as i64 / 1000) as usize;
        if f >= self.to {
            return None;
        }
        let cues = self.reel.cues();
        let (i, step, _) = cue(cues, f);
        let sc = Sc::new(c.w.max(1), c.h.max(1));
        // YOU ARE WATCHING, if it's up: drawn into whatever picture the shot's making, and asking for pictures of its own only over
        // a shot slower than 5 a second (held, a flash), at 7.5.
        let words = crate::lang::ptv::WATCHING.t();
        let watching = self.reel.marquee().map(|(from, title)| (f as i64 - (from * FPS as f32).round() as i64, title.t())).filter(|(n, title)| crawl_at(&sc, words, title, *n).is_some());
        let tick = watching.filter(|_| cues[i].1 < 5.0).map(|(n, _)| n.div_euclid(2));
        let own = (i, step, c.w, c.h);
        if self.made == Some((own, tick)) {
            return Some(false);
        }
        self.made = Some((own, tick));
        if self.plain.as_ref().is_none_or(|(made, _)| *made != own) {
            self.plain = Some((own, picture(&self.reel, f, c.w, c.h)));
        }
        let mut px = self.plain.as_ref().map(|(_, px)| px.clone()).unwrap_or_default();
        if let Some((n, title)) = watching {
            let mut rows = Rows { px, w: c.w as i64, h: c.h as i64 };
            crawl(&mut rows, &sc, words, title, n);
            px = rows.px;
        }
        if self.sent.as_ref() == Some(&px) {
            return Some(false);
        }
        for (to, rgb) in c.px.as_chunks_mut::<4>().0.iter_mut().zip(&px) {
            to.copy_from_slice(&[rgb[2], rgb[1], rgb[0], 255]);
        }
        self.sent = Some(px);
        Some(true)
    }

    fn due(&self) -> i64 {
        super::next_frame(self.ms, FPS as i64)
    }

    fn spare(&self) -> i64 {
        (self.ms - self.end()).max(0)
    }
}

/// `reel`, to play.
pub(super) fn roll<R: Reel>(reel: R) -> Box<dyn Bump> {
    let to = frames(&reel);
    Box::new(Rolling { reel, from: 0, to, ms: 0, made: None, sent: None, plain: None })
}

/// The part of `reel` from `from` seconds in to `to`, to play.
pub(super) fn roll_range<R: Reel>(reel: R, from: f32, to: f32) -> Box<dyn Bump> {
    let all = frames(&reel);
    let at = |s: f32| ((s * FPS as f32).round().max(0.0) as usize).min(all);
    let (from, to) = (at(from), at(to));
    Box::new(Rolling { reel, from, to: to.max(from), ms: 0, made: None, sent: None, plain: None })
}

/// `reel` with an ad break in it at `cut` seconds, as reality TV puts one right before what you'd stay for: up to there; its
/// picture frozen there, under WE'LL BE RIGHT BACK; `ad`; and the rest, PTV's bands pushing it in over the ad's last picture and
/// its rating (the show's called `name`) up again over its first seconds (mograph.rs).
pub(super) fn broken<R: Reel + Clone>(name: &str, reel: R, cut: f32, ad: Box<dyn Bump>) -> Box<dyn Bump> {
    let (freeze, length) = (reel.clone(), reel.length());
    let last = ((cut * FPS as f32).round() as usize).saturating_sub(1);
    let card = super::RightBack::drawn(
        Box::new(move |w, h| {
            let mut px: Vec<u8> = picture(&freeze, last, w, h).iter().flat_map(|c| [c[2], c[1], c[0], 255]).collect();
            super::look::right_back(&mut Canvas { w, h, px: &mut px }, &super::right_back_lines());
            px
        }),
        ad,
    );
    super::Chain::of(vec![roll_range(reel.clone(), 0.0, cut), card, super::mograph::Dressed::back(Some(name), roll_range(reel, cut, length))])
}

/// Which of a show's `n` episodes is on now: dealt round by the day as the bumps are, the next each time the show's the feature
/// (`name`, as the rotation has it), so that none comes again till all have been. `deck` keeps one show's deal from another's.
pub(super) fn episode(name: &str, n: usize, deck: i64) -> usize {
    let when = super::When::now();
    episode_on(name, n, deck, when.day, when.hour)
}

/// `episode`, on `day` at `hour`.
pub(super) fn episode_on(name: &str, n: usize, deck: i64, day: i64, hour: i64) -> usize {
    let turn = (0..hour).filter(|h| super::feature(day, *h) == name).count() as i64;
    super::deal_of(n, day, turn, deck)
}

// --- On the picture -------------------------------------------------------------------------------------------------------------
/// A caption's lines, as the font has them: capitals.
pub(super) fn lines(text: &str) -> Vec<String> {
    text.lines().map(|l| l.trim().to_uppercase()).collect()
}

/// The first `n` lines of a caption, a line under another from `y`, across the middle: white, with an edge, at the captions' size
/// (`Sc::said`). Where the graphics keep to title safe (the feed's: bumps.rs's `graphics_within`), it's as far from that box's top
/// or foot, whichever it's nearer, as it'd be from the picture's.
pub(super) fn caption(rows: &mut Rows, sc: &Sc, text: &str, n: usize, y: i64) {
    let (left, top, right, foot) = super::bumps::graphics(rows.w, rows.h);
    let y = if y < rows.h / 2 { y + top } else { y - (rows.h - foot) };
    let lines: Vec<String> = lines(text).into_iter().take(n).collect();
    // On the feed, clear of the bug's corner (fine.rs's `bug_corner`): lines that would reach into it are laid, all of them, in the
    // middle of what's left of title safe beside it, made smaller if they must be.
    let d = sc.said;
    if let Some((cl, ct, _, cb)) = super::fine::bug_corner(rows.h as usize, (right, foot)) {
        let room = cl - d - left;
        let into = lines.iter().enumerate().any(|(k, line)| {
            let wide = super::fine::width(line, super::fine::fitted(line, d, right - left));
            let at = y + k as i64 * 7 * d;
            (rows.w + wide) / 2 > cl - d && at + 5 * d > ct && at < cb
        });
        if into {
            for (k, line) in lines.iter().enumerate() {
                let dk = super::fine::fitted(line, d, room);
                rows.text(line, y + k as i64 * 7 * d, WHITE, dk, Some(left + (room - super::fine::width(line, dk)) / 2), Some(INK));
            }
            return;
        }
    }
    for (k, line) in lines.iter().enumerate() {
        rows.text(line, y + k as i64 * 7 * d, WHITE, d, None, Some(INK));
    }
}

/// A caption at the top.
pub(super) fn top(rows: &mut Rows, sc: &Sc, text: &str, n: usize) {
    caption(rows, sc, text, n, 2 * sc.said);
}

/// A word stamped on: its letters `big` dots a dot, white, on a box of `col` with a darker rim, its middle at `cx`, its top at `y`.
pub(super) fn stamp(rows: &mut Rows, sc: &Sc, word: &str, col: Rgb, big: i64, cx: i64, y: i64) {
    let d = sc.dot * big;
    let word = word.trim().to_uppercase();
    let wide = super::fine::width(&word, d);
    let (x0, y0, x1, y1) = (cx - wide / 2 - 2 * sc.dot, y, cx - wide / 2 + wide + 2 * sc.dot, y + 5 * d + 4 * sc.dot);
    // On the feed, a makeover show's graphic of the 2000s: a lozenge, lit from above, its rim a darker band, its shadow soft; inside
    // title safe, as its words are to be read, and up out of the bug's corner (fine.rs's `bug_corner`) if it'd reach into it.
    if super::fine::fine() {
        let (left, top, right, foot) = super::bumps::graphics(rows.w, rows.h);
        let (dx, dy) = ((left - x0).max(0) - (x1 - right).max(0), (top - y0).max(0) - (y1 - foot).max(0));
        let (x0, y0, x1, y1, cx, y) = (x0 + dx, y0 + dy, x1 + dx, y1 + dy, cx + dx, y + dy);
        let up = super::fine::bug_corner(rows.h as usize, (right, foot)).filter(|c| x1 > c.0 && y1 > c.1).map_or(0, |c| y1 + sc.dot - c.1);
        let (y0, y1, y) = (y0 - up, y1 - up, y - up);
        let b = [x0 as f32, y0 as f32, x1 as f32, y1 as f32];
        let (r, rim, dot) = ((y1 - y0) as f32 * 0.18, sc.dot as f32 * 0.45, sc.dot as f32);
        let lit = mix3(col, WHITE, 0.28);
        let reach = (dot * 0.9).ceil() as i64;
        smooth_shape(rows, (x0, y0, x1 + reach, y1 + reach), |fx, fy| {
            let sd = sd_box(fx, fy, b, r);
            let shadow = (0.5 - sd_box(fx - dot * 0.45, fy - dot * 0.55, b, r) / (dot * 0.5)).clamp(0.0, 1.0) * 0.5;
            let t = ((fy - b[1]) / (b[3] - b[1])).clamp(0.0, 1.0);
            let face = mix3(mix3(lit, col, (t * 1.6).min(1.0)), shade(col, 0.72), ((t - 0.55) * 2.2).clamp(0.0, 1.0));
            let c = mix3(shade(col, 0.5), face, ((-sd - rim) / 1.5 + 0.5).clamp(0.0, 1.0));
            // A gloss over its top half, and a light along its top rim.
            let c = mix3(c, WHITE, (0.16 * (1.0 - t * 2.0)).max(0.0) + 0.3 * (1.0 - ((fy - b[1] - rim - 0.5).abs() / 1.2)).clamp(0.0, 1.0) * f32::from(-sd > rim));
            [(c, (0.5 - sd).clamp(0.0, 1.0)), ([0, 0, 0], shadow)]
        });
        return super::fine::shadowed(rows, &word, (cx - wide / 2, y + 2 * sc.dot), d, WHITE, &[(1.0, 0.55)]);
    }
    for py in y0..y1 {
        for px in x0..x1 {
            let rim = px < x0 + sc.dot || px >= x1 - sc.dot || py < y0 + sc.dot || py >= y1 - sc.dot;
            rows.set(px, py, if rim { shade(col, 0.55) } else { col });
        }
    }
    rows.text(&word, y + 2 * sc.dot, WHITE, d, Some(cx - wide / 2), None);
}

// --- Smooth, on the feed --------------------------------------------------------------------------------------------------------

pub(super) fn mix3(a: Rgb, b: Rgb, k: f32) -> Rgb {
    pms_draw::solid::mix(a, b, k)
}

/// How far (`x`, `y`) is outside a box (left, top, right, bottom) with its corners `r` round: below 0 inside.
pub(super) fn sd_box(x: f32, y: f32, b: [f32; 4], r: f32) -> f32 {
    let (cx, cy) = ((b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0);
    let (hx, hy) = ((b[2] - b[0]) / 2.0 - r, (b[3] - b[1]) / 2.0 - r);
    let (qx, qy) = ((x - cx).abs() - hx, (y - cy).abs() - hy);
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
}

/// How far (`x`, `y`) is outside the triangle `t`, nearly: the most it's outside any of its sides.
pub(super) fn sd_triangle(x: f32, y: f32, t: [(f32, f32); 3]) -> f32 {
    let turn = (t[1].0 - t[0].0) * (t[2].1 - t[0].1) - (t[1].1 - t[0].1) * (t[2].0 - t[0].0);
    let sign = if turn < 0.0 { -1.0 } else { 1.0 };
    (0..3)
        .map(|i| {
            let (a, b) = (t[i], t[(i + 1) % 3]);
            let (ex, ey) = (b.0 - a.0, b.1 - a.1);
            -sign * (ex * (y - a.1) - ey * (x - a.0)) / ex.hypot(ey).max(1e-6)
        })
        .fold(f32::MIN, f32::max)
}

/// Each pixel of `rows` in the box (left, top, right, bottom), painted with what `paint` says at its middle: layers, the top first,
/// each a color and how much of it covers the pixel; laid bottom up.
pub(super) fn smooth_shape<const N: usize>(rows: &mut Rows, (x0, y0, x1, y1): (i64, i64, i64, i64), paint: impl Fn(f32, f32) -> [(Rgb, f32); N]) {
    for py in y0.max(0)..y1.min(rows.h) {
        for px in x0.max(0)..x1.min(rows.w) {
            let layers = paint(px as f32 + 0.5, py as f32 + 0.5);
            if layers.iter().all(|(_, k)| *k <= 0.0) {
                continue;
            }
            let mut c = rows.get(px, py);
            for (col, k) in layers.iter().rev() {
                if *k > 0.0 {
                    c = mix3(c, *col, *k);
                }
            }
            rows.set(px, py, c);
        }
    }
}

/// The picture, halved to the screen's size, with PTV's bug.
pub(super) fn done(fr: &Frame, sc: &Sc) -> Rows {
    let mut rows = halved(fr, sc);
    rows.bug(sc.t);
    rows
}

/// A screen all one color: a flash between shots.
pub(super) fn flat(sc: &Sc, c: Rgb) -> Rows {
    Rows { px: vec![c; sc.w * sc.h], w: sc.w as i64, h: sc.h as i64 }
}

/// Seen through a fisheye: the middle swollen, `k` of it, the corners as they were and darkened (solid.rs's `Effect::Lens`).
pub(super) fn fisheye(fr: &mut Frame, k: f32) {
    fr.effect(Effect::Lens { k });
}

/// A hand-held camera's wobble, `t` seconds in: never still, never random.
pub(super) fn handheld(t: f32, k: f32) -> V3 {
    [k * (0.031 * (t * 2.3).sin() + 0.017 * (t * 5.9 + 1.0).sin()), k * (0.024 * (t * 3.1 + 2.0).sin() + 0.013 * (t * 7.3).sin()), k * 0.02 * (t * 1.7).sin()]
}

// --- The camera crew: a 1985 video's moves, each a line -------------------------------------------------------------------------

/// A hand-held camera's roll, `t` seconds in, in radians, for `Cam::rolled`: about a degree and a half either way at `k` 1. Sines,
/// as `handheld`'s wobble is.
pub(super) fn sway(t: f32, k: f32) -> f32 {
    k * (0.018 * (1.9 * t + 0.7).sin() + 0.009 * (4.3 * t).sin())
}

/// An eye circling `center`, `r` out from it and `h` above it, `a` radians round: 0 is in front of it (on -z), a quarter round
/// is on +x.
pub(super) fn orbit(center: V3, r: f32, h: f32, a: f32) -> V3 {
    add(center, [r * a.sin(), h, -r * a.cos()])
}

/// A dolly zoom's eye (Vertigo's, Jaws'): looking along `dir` at `subject`, as far back as keeps a thing `width` across the
/// picture's height at a field of view of `fov` degrees. Widen the field of view as the eye comes in, and the subject stays the
/// size it is while what's round it rushes out.
pub(super) fn dolly_zoom(subject: V3, dir: V3, width: f32, fov: f32) -> V3 {
    sub(subject, mul(norm(dir), width / 2.0 / (fov.clamp(1.0, 170.0).to_radians() / 2.0).tan()))
}

/// A crash zoom's field of view, `t` seconds in: from `from` to `to` in a quarter of a second, a little past it at 0.3 s, and
/// settled back on it by 0.4.
pub(super) fn crash(from: f32, to: f32, t: f32) -> f32 {
    let past = to * 0.92;
    if t < 0.25 {
        from + (to - from) * ease(t / 0.25)
    } else if t < 0.3 {
        to + (past - to) * ease((t - 0.25) / 0.05)
    } else {
        past + (to - past) * ease((t - 0.3) / 0.1)
    }
}

/// Money for Nothing's face in the lens: the eye `d` in front of a face (0.35 to 0.45 from the visor's middle, `face`, someone
/// facing -z), and where it looks. With `LURCH_FOV` and `fisheye(fr, 0.45)`, a glove pushed at the lens foreshortens huge.
pub(super) fn lurch(face: V3, d: f32) -> (V3, V3) {
    (add(face, [0.0, 0.03, -d]), add(face, [0.0, -0.03, 0.0]))
}

pub(super) const LURCH_FOV: f32 = 85.0;

/// A whip pan's blur, before the picture's halved: each pixel the average of the `px` up to it from the left, for the one frame
/// the camera turns fast.
pub(super) fn smear(fr: &mut Frame, px: usize) {
    fr.effect(Effect::Smear { px });
}

/// A whip tilt's blur, before the picture's halved: each pixel the average of the `px` up to it from above.
pub(super) fn smear_down(fr: &mut Frame, px: usize) {
    fr.effect(Effect::SmearDown { px });
}

/// A round mask, on the picture as it's shown: outside a circle `r` of the half height from the middle, a rim of `rim` two dots
/// wide, its inside edge a shade darker, and black past it. A bowl seen from inside it, a porthole.
pub(super) fn porthole(rows: &mut Rows, sc: &Sc, r: f32, rim: Rgb) {
    let (cx, cy) = (rows.w as f32 / 2.0, rows.h as f32 / 2.0);
    let (inner, dot) = (r * rows.h as f32 / 2.0, sc.dot as f32);
    // On the feed, its edges smooth and its rim rounded, lit from above.
    if super::fine::fine() {
        // What's well inside is left as it is, and what's well outside is black, without working out more.
        let (near, far) = ((inner - 1.0).max(0.0).powi(2), (inner + 2.0 * dot + 1.0).powi(2));
        for y in 0..rows.h {
            for x in 0..rows.w {
                let (fx, fy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
                let r2 = fx * fx + fy * fy;
                if r2 < near {
                    continue;
                }
                if r2 > far {
                    rows.set(x, y, [0, 0, 0]);
                    continue;
                }
                let d = r2.sqrt() - inner;
                let across = ((d / (2.0 * dot)).clamp(0.0, 1.0) * std::f32::consts::PI).sin();
                let lit = 0.62 + 0.38 * across * (0.6 - 0.4 * fy / (inner + dot));
                let c = mix3(rows.get(x, y), shade(rim, lit), (d + 0.5).clamp(0.0, 1.0));
                rows.set(x, y, mix3(c, [0, 0, 0], (d - 2.0 * dot + 0.5).clamp(0.0, 1.0)));
            }
        }
        return;
    }
    for y in 0..rows.h {
        for x in 0..rows.w {
            let d = (x as f32 + 0.5 - cx).hypot(y as f32 + 0.5 - cy) - inner;
            if d > 2.0 * dot {
                rows.set(x, y, [0, 0, 0]);
            } else if d > dot {
                rows.set(x, y, rim);
            } else if d > 0.0 {
                rows.set(x, y, shade(rim, 0.7));
            }
        }
    }
}

/// A flashlight's beam on the picture as it's shown: inside a circle `r` pixels round (`cx`, `cy`) as it was, its edge soft, and
/// outside it a third as bright. A true-mystery show's lighting.
pub(super) fn flashlight(rows: &mut Rows, cx: f32, cy: f32, r: f32) {
    for y in 0..rows.h {
        for x in 0..rows.w {
            let d = (x as f32 + 0.5 - cx).hypot(y as f32 + 0.5 - cy) / r.max(1.0);
            if d > 0.8 {
                let c = rows.get(x, y);
                rows.set(x, y, shade(c, if d > 1.0 { 0.35 } else { 1.0 - 0.65 * (d - 0.8) / 0.2 }));
            }
        }
    }
}

/// A star's glint, as a car commercial's chrome has: four points, `size` pixels each way from (`x`, `y`), and its middle.
pub(super) fn glint(rows: &mut Rows, x: i64, y: i64, size: i64, col: Rgb) {
    // On the feed, a star filter's: four soft rays tapering from a bright core.
    if super::fine::fine() {
        let (s, (cx, cy)) = (size.max(2) as f32, (x as f32 + 0.5, y as f32 + 0.5));
        return smooth_shape(rows, (x - size, y - size, x + size + 1, y + size + 1), |fx, fy| {
            let (dx, dy) = (fx - cx, fy - cy);
            let ray = |along: f32, across: f32| (1.0 - along.abs() / s).max(0.0).powi(2) * (-(across * across) / 0.8).exp();
            let core = (-(dx * dx + dy * dy) / (s * s * 0.03)).exp();
            [(col, (ray(dx, dy) + ray(dy, dx) + core).min(1.0))]
        });
    }
    for k in -size..=size {
        rows.set(x + k, y, col);
        rows.set(x, y + k, col);
    }
    if size >= 3 {
        for (dx, dy) in [(-1, -1), (1, -1), (-1, 1), (1, 1)] {
            rows.set(x + dx, y + dy, col);
        }
    }
}

/// A speech bubble: `word` in black on white with a black rim, its middle at `cx`, its top at `y`, and its tail down to the left.
pub(super) fn bubble(rows: &mut Rows, sc: &Sc, word: &str, cx: i64, y: i64) {
    let d = sc.dot;
    let word = word.trim().to_uppercase();
    let wide = super::fine::width(&word, d);
    let (x0, y0, x1, y1) = (cx - wide / 2 - 3 * d, y, cx - wide / 2 + wide + 3 * d, y + 9 * d);
    // On the feed, a comic's balloon: round, inked with a line of even weight, its tail one with it; and its words where the graphics
    // go, as the set's are where they'd be read.
    if super::fine::fine() {
        let (left, top, right, _) = super::bumps::graphics(rows.w, rows.h);
        let (dx, dy) = ((left - x0).max(0) - (x1 - right).max(0), (top - y0).max(0));
        let (x0, y0, x1, y1, cx, y) = (x0 + dx, y0 + dy, x1 + dx, y1 + dy, cx + dx, y + dy);
        let df = d as f32;
        let b = [x0 as f32, y0 as f32, x1 as f32, y1 as f32];
        let tail = [(b[0] + 3.0 * df, b[3] - df), (b[0] + 6.0 * df, b[3] - df), (b[0] + 1.2 * df, b[3] + 3.2 * df)];
        let line = (df * 0.38).max(1.5);
        let near_tail = |fx: f32, fy: f32| fx > tail[2].0 - 3.0 && fx < tail[1].0 + 3.0 && fy > tail[0].1 - 3.0 && fy < tail[2].1 + 3.0;
        smooth_shape(rows, (x0 - d, y0 - d, x1 + d, y1 + 4 * d), |fx, fy| {
            let sd = sd_box(fx, fy, b, (y1 - y0) as f32 * 0.42);
            let sd = if near_tail(fx, fy) { sd.min(sd_triangle(fx, fy, tail)) } else { sd };
            [(WHITE, (-sd - line + 0.5).clamp(0.0, 1.0)), (INK, (0.5 - sd).clamp(0.0, 1.0))]
        });
        return rows.text(&word, y + 2 * d, INK, d, Some(cx - wide / 2), None);
    }
    for py in y0..y1 {
        for px in x0..x1 {
            // Its corners cut, so it's round enough at a dot a pixel.
            let corner = (px < x0 + d || px >= x1 - d) && (py < y0 + d || py >= y1 - d);
            if corner {
                continue;
            }
            let rim = px < x0 + d || px >= x1 - d || py < y0 + d || py >= y1 - d;
            rows.set(px, py, if rim { INK } else { WHITE });
        }
    }
    // The tail: a step down and left, three dots long.
    for k in 0..3 * d {
        let (tx, ty) = (x0 + 4 * d - k, y1 - d + k);
        for w in 0..2 * d {
            rows.set(tx + w, ty, if w == 0 || w == 2 * d - 1 || k == 3 * d - 1 { INK } else { WHITE });
        }
    }
    rows.text(&word, y + 2 * d, INK, d, Some(cx - wide / 2), None);
}

// --- YOU ARE WATCHING -------------------------------------------------------------------------------------------------------------
// Its words in pee yellow and the show's name in white, on a black strip with a pee rule: after MTV International's NOW under its
// bug, Japan's side supers, and every station that's told a channel-hopper what they've landed on.

/// Where the crawl is: how far its strip's open (its right, in pixels), and where its words begin, once they're on.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Crawl {
    pub right: i64,
    pub left: Option<i64>,
}

/// How far the crawl's words go a frame (15 a second), in pixels: a dot and a half at 100%, three a picture on a shot at 7.5 (as
/// most are), and as much more as the screen's taller, so it's as fast on any.
fn pace(h: i64) -> f32 {
    1.5 * h as f32 / 48.0
}

/// How long YOU ARE WATCHING parks the show's name by the bug, in frames: two seconds.
const PARK: i64 = 30;
/// Where the crawl's words are seen from, in dots from the left: three after the bug.
pub(super) const WINDOW: i64 = 15;

/// How far into YOU ARE WATCHING's line the show's name begins, after `words` and a space, `d` pixels a dot.
fn name_at(words: &str, d: i64) -> i64 {
    super::fine::advance(&format!("{words} "), d)
}

/// The crawl along the bottom, frame `n` from its start (15 a second), saying `words` and then a show's name, `title`: the strip
/// opening out of the bug in two steps, the words in from the right edge, the name parked for two seconds where they begin (three
/// dots after the bug, as UP NEXT's kicker is, if it fits whole there), the words on out, and the strip closing back into the bug.
/// None before it and after.
pub(super) fn crawl_at(sc: &Sc, words: &str, title: &str, n: i64) -> Option<Crawl> {
    if super::fine::fine() {
        return crawl_following(sc, words, title, n);
    }
    let (w, d) = (sc.w as i64, sc.dot);
    let k = name_at(words, d);
    let wide = super::look::text_width(title, d);
    let v = pace(sc.h as i64);
    let edge = WINDOW * d;
    let parked = edge - k;
    let came = ((w - parked) as f32 / v).ceil() as i64;
    let park = if edge + wide <= w { PARK } else { 0 };
    let gone = ((wide + 1) as f32 / v).ceil() as i64;
    let open = |right: i64| Some(Crawl { right, left: None });
    match n {
        ..0 => None,
        0..2 => open(edge),
        2..4 => open(w * 3 / 5),
        _ => {
            let c = n - 4;
            if c < came {
                Some(Crawl { right: w, left: Some((w - (c as f32 * v) as i64).max(parked)) })
            } else if c < came + park {
                Some(Crawl { right: w, left: Some(parked) })
            } else if c < came + park + gone {
                Some(Crawl { right: w, left: Some(parked - ((c - came - park + 1) as f32 * v) as i64) })
            } else {
                match c - came - park - gone {
                    0..2 => open(w * 3 / 5),
                    2..4 => open(edge),
                    _ => None,
                }
            }
        }
    }
}

/// The crawl on the feed (fine.rs): the set's, step for step, so that its strip opens, its words come, park and go, and it closes
/// when the set's does; its words in the feed's own places, inside where the graphics go, after the bug.
fn crawl_following(sc: &Sc, words: &str, title: &str, n: i64) -> Option<Crawl> {
    // The set's steps, as it takes them at its size (in its dots); the feed's own size if the set's isn't known.
    let (sw, sh) = super::fine::set_size().unwrap_or((sc.w, sc.h));
    let set = Sc::new(sw.max(1), sh.max(1));
    let (w, d) = (set.w as i64, set.dot);
    let k = (words.chars().count() as i64 + 1) * 4 * d;
    let wide = (title.chars().count() as i64 * 4 - 1).max(0) * d;
    let v = pace(set.h as i64);
    let edge = WINDOW * d;
    let came = ((w - (edge - k)) as f32 / v).ceil() as i64;
    let park = if edge + wide <= w { PARK } else { 0 };
    let gone = ((wide + 1) as f32 / v).ceil() as i64;
    // The feed's places: in from title safe's right, parked a package's window after its left, and out past that.
    let (left, _, right, _) = super::bumps::graphics(sc.w as i64, sc.h as i64);
    let (fw, t) = (sc.w as i64, sc.t);
    let fedge = left + WINDOW * t;
    let parked = fedge - name_at(words, t);
    let fwide = super::look::text_width(title, t);
    let open = |right: i64| Some(Crawl { right, left: None });
    match n {
        ..0 => None,
        0..2 => open(fedge),
        2..4 => open(fw * 3 / 5),
        _ => {
            let c = n - 4;
            if c < came {
                Some(Crawl { right: fw, left: Some(right - (right - parked) * c / came.max(1)) })
            } else if c < came + park {
                Some(Crawl { right: fw, left: Some(parked) })
            } else if c < came + park + gone {
                Some(Crawl { right: fw, left: Some(parked - (c - came - park + 1) * (fwide + 1) / gone.max(1)) })
            } else {
                match c - came - park - gone {
                    0..2 => open(fw * 3 / 5),
                    2..4 => open(fedge),
                    _ => None,
                }
            }
        }
    }
}

/// `text`, `d` pixels a dot, its top left at (`x`, `y`), only what's from `from` to short of `to`.
fn words_in(rows: &mut Rows, text: &str, (x, y): (i64, i64), d: i64, col: Rgb, (from, to): (i64, i64)) {
    if super::fine::fine() {
        return super::fine::text(rows, text, (x, y), d, col, None, (from, to));
    }
    for (i, ch) in text.chars().enumerate() {
        for (ry, row) in crate::tv::glyph(ch).into_iter().enumerate() {
            for rx in (0..3).filter(|rx| row & (4 >> rx) != 0) {
                for ey in 0..d {
                    for ex in 0..d {
                        let px = x + (i as i64 * 4 + rx) * d + ex;
                        if (from..to).contains(&px) {
                            rows.set(px, y + ry as i64 * d + ey, col);
                        }
                    }
                }
            }
        }
    }
}

/// The strip, from the left to `right`: its rule, a dot of pee at `rule`, and its band, black 88% of the way, from `top` to `foot`.
fn strip(rows: &mut Rows, right: i64, rule: i64, (top, foot): (i64, i64), d: i64) {
    for y in top..foot {
        for x in 0..right.min(rows.w) {
            let c = rows.get(x, y);
            rows.set(x, y, shade(c, 0.12));
        }
    }
    for y in rule..rule + d {
        for x in 0..right.min(rows.w) {
            rows.set(x, y, super::bumps::PEE);
        }
    }
}

/// YOU ARE WATCHING along the bottom, frame `n` of it (`crawl_at`), over `rows`, and the bug back on top of its strip.
pub(super) fn crawl(rows: &mut Rows, sc: &Sc, words: &str, title: &str, n: i64) {
    let Some(at) = crawl_at(sc, words, title, n) else { return };
    // Along the foot of where the graphics go: the picture's, or title safe's on the feed, at the package's size.
    let (left_safe, _, right_safe, h) = super::bumps::graphics(rows.w, rows.h);
    let d = sc.t;
    strip(rows, at.right, h - 9 * d, (h - 8 * d, h), d);
    if let Some(left) = at.left {
        let k = name_at(words, d);
        // Seen past the bug; on the feed, past the bug where the graphics go, and no further than they do nor into the corner the
        // card's bug has (fine.rs's `bug_corner`).
        let window = if super::fine::fine() {
            let end = super::fine::bug_corner(rows.h as usize, (right_safe, h)).map_or(right_safe, |c| c.0 - d);
            (left_safe + WINDOW * d, at.right.min(end))
        } else {
            (WINDOW * d, at.right)
        };
        words_in(rows, words, (left, h - 7 * d), d, super::bumps::PEE, window);
        words_in(rows, title, (left + k, h - 7 * d), d, WHITE, window);
    }
    rows.bug(d);
}

/// YOU ARE WATCHING along the top, where a show's own band has the bottom: when each of its steps begins, in frames (15 a second)
/// from its start, and when it's over. The strip opens from the left; its words push in from the right and hold; the show's name
/// pushes them out and holds; and out it goes, and the strip closes. A crawl here, over a show that mostly holds still, would be
/// some 60 pictures of its own each time; these are a dozen.
const PUSH: [i64; 12] = [0, 2, 4, 6, 8, 30, 32, 34, 72, 74, 76, 78];
const PUSH_END: i64 = 80;

/// Which of the push's steps it's on, `ms` from its start: None before it and after.
pub(super) fn push_step(ms: i64) -> Option<usize> {
    let n = ms.max(0) * FPS as i64 / 1000;
    (ms >= 0 && n < PUSH_END).then(|| PUSH.iter().rposition(|at| *at <= n).unwrap_or(0))
}

/// How long from `ms` (from the push's start) till its next step, or its start or end: None once it's over.
pub(super) fn push_next(ms: i64) -> Option<i64> {
    let at = |n: i64| super::up(n as u64 * 1000, FPS as u64) as i64;
    PUSH.iter().chain([&PUSH_END]).map(|n| at(*n)).find(|start| *start > ms).map(|start| start - ms)
}

/// YOU ARE WATCHING along the top, step `step` of it (`PUSH`), over `rows`, saying `words`, then a show's name, `title`.
pub(super) fn push(rows: &mut Rows, sc: &Sc, words: &str, title: &str, step: usize) {
    let (d, w) = (sc.t, rows.w);
    let right = match step {
        0 | 11 => w / 4,
        1 | 10 => w * 3 / 5,
        _ => w,
    };
    // Its band from the top of the picture; its rule and its words where the graphics go (title safe, on the feed).
    let (left_safe, top, right_safe, _) = super::bumps::graphics(rows.w, rows.h);
    strip(rows, right, top + 8 * d, (0, top + 8 * d), d);
    // Its words go by inside where the graphics go.
    let clip = (left_safe, right.min(right_safe));
    let place = |text: &str| (w - super::look::text_width(text, d)) / 2;
    let (kx, tx) = (place(words), place(title));
    let (kw, tw) = (super::look::text_width(words, d), super::look::text_width(title, d));
    let at = |from: i64, to: i64, k: f32| from + ((to - from) as f32 * k) as i64;
    let (kicker, name) = match step {
        2..5 => (Some(at(w, kx, [1.0 / 3.0, 2.0 / 3.0, 1.0][step - 2])), None),
        5..8 => {
            let k = [1.0 / 3.0, 2.0 / 3.0, 1.0][step - 5];
            ((step < 7).then(|| at(kx, -kw, k)), Some(at(w, tx, k)))
        }
        8 => (None, Some(at(tx, -tw, 0.5))),
        _ => (None, None),
    };
    if let Some(x) = kicker {
        words_in(rows, words, (x, top + 2 * d), d, super::bumps::PEE, clip);
    }
    if let Some(x) = name {
        words_in(rows, title, (x, top + 2 * d), d, WHITE, clip);
    }
}

/// A show without YOU ARE WATCHING over it: what it sends on its own.
#[cfg(test)]
#[derive(Clone)]
pub(super) struct Unwatched<R>(pub R);

#[cfg(test)]
impl<R: Reel> Reel for Unwatched<R> {
    type Shot = R::Shot;
    fn cues(&self) -> &'static [(f32, f32, Self::Shot)] {
        self.0.cues()
    }
    fn length(&self) -> f32 {
        self.0.length()
    }
    fn draw(&self, shot: Self::Shot, t: f32, sc: &Sc) -> Rows {
        self.0.draw(shot, t, sc)
    }
}

/// How many pictures `reel` sends, played through at 85 by 48.
#[cfg(test)]
pub(super) fn sent<R: Reel>(reel: R) -> usize {
    let (w, h) = (85, 48);
    let mut px = vec![0; w * h * 4];
    let mut rolling = roll(reel);
    let mut sent = 0;
    while let Some(drew) = rolling.frame(16, &mut Canvas { w, h, px: &mut px }) {
        sent += usize::from(drew);
    }
    sent
}

/// What every show's tests ask of it: it plays to its end on the bumps' clock, sending no more pictures than it should and
/// holding still in between; it draws at every size; and the same frame is the same picture, every time.
#[cfg(test)]
pub(super) fn try_out<R: Reel>(reel: R, most: usize) {
    try_out_between(reel, 41, most);
}

/// `try_out`, for a reel that sends from `least` to `most` pictures: an ad that's mostly held cards sends a dozen.
#[cfg(test)]
pub(super) fn try_out_between<R: Reel>(reel: R, least: usize, most: usize) {
    let frames = frames(&reel);
    for (w, h) in [(85, 48), (64, 48), (107, 60), (170, 96), (3, 2)] {
        for f in (0..frames).step_by(11) {
            assert_eq!(picture(&reel, f, w, h).len(), w * h, "frame {f} at {w}x{h}");
        }
    }
    for f in [0, frames / 3, frames / 2, frames - 1] {
        assert_eq!(picture(&reel, f, 85, 48), picture(&reel, f, 85, 48), "frame {f}");
    }
    let (w, h) = (85, 48);
    let mut px = vec![0; w * h * 4];
    let mut rolling = roll(reel);
    let (mut sent, mut ms, mut last) = (0, 0, px.clone());
    while let Some(drew) = rolling.frame(16, &mut Canvas { w, h, px: &mut px }) {
        if drew {
            sent += 1;
            assert_ne!(px, last, "a picture sent is a new one");
            last = px.clone();
        } else {
            assert_eq!(px, last, "and nothing's touched in between");
        }
        ms += 16;
        assert!(ms < 60_000);
    }
    assert!((ms as f32 - frames as f32 * 1000.0 / FPS as f32).abs() < 100.0, "{ms} ms");
    assert!(sent >= least && sent <= most, "{sent} pictures");
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lang::ptv_shows as t;

    #[test]
    fn a_shot_moves_as_often_as_it_says() {
        let cues = [(0.0, 5.0, 'a'), (1.0, 0.0, 'b'), (2.0, 15.0, 'c')];
        assert_eq!(cue(&cues, 0), (0, 0, 0.0));
        assert_eq!(cue(&cues, 2), (0, 0, 0.0), "a fifth of a second is three frames");
        assert_eq!(cue(&cues, 3), (0, 1, 0.2));
        assert_eq!(cue(&cues, 15), (1, 0, 0.0));
        assert_eq!(cue(&cues, 29), (1, 0, 0.0), "held");
        assert_eq!(cue(&cues, 31).0, 2);
        assert_eq!(cue(&cues, 31).1, 1);
    }

    #[test]
    fn every_caption_fits_and_has_its_letters() {
        for (language, l) in pms_lang::LANGUAGES.iter().enumerate() {
            for id in t::all() {
                // {time} is how long, as the news says it, or a time of day: the widest of them.
                let time = pms_lang::fill(crate::lang::ptv_news::HOURS.of(language), &[("n", &999)]);
                let text = pms_lang::fill(id.of(language), &[("level", &100), ("n", &99), ("time", &time)]);
                let big = matches!(id.key(), "THRONE_TITLE" | "THRONE_BEFORE" | "THRONE_AFTER" | "SUIT_TITLE" | "SOYUZ_TITLE");
                for line in lines(&text) {
                    assert!(line.chars().count() <= if big { 8 } else { 16 }, "{}: {}: {line}", l.code, id.key());
                    assert!(line.chars().all(|c| c == ' ' || crate::tv::glyph(c) != [0; 5]), "{}: {}: {line}", l.code, id.key());
                }
                assert!(lines(&text).len() <= 3 && !text.trim().is_empty(), "{}: {}", l.code, id.key());
            }
        }
    }

    #[test]
    fn the_camera_crews_moves() {
        use pms_draw::solid::{Cam, Ctx, all, color, cube};
        // A dolly zoom keeps the subject its size: a box as many pixels across at a narrow lens as at a wide one.
        let wide = |fov: f32| {
            let eye = dolly_zoom([0.0, 0.0, 3.0], [0.0, 0.0, 1.0], 1.6, fov);
            let cam = Cam::new(eye, [0.0, 0.0, 3.0], fov, 128, 96);
            let mut fr = Frame::new(128, 96, |_, _| [0, 0, 0]);
            fr.draw(&cube([-0.4, -0.4, 2.999], [0.4, 0.4, 3.001], all(color([255, 255, 255]).unlit()), false), &cam, 1.0, &Ctx::default());
            (0..128).filter(|x| fr.c[48 * 128 + x] != [0, 0, 0]).count() as i64
        };
        let (narrow, broad) = (wide(30.0), wide(80.0));
        assert!((narrow - broad).abs() <= 2 && narrow > 30, "{narrow} against {broad}");
        // Round, from in front; a crash zoom gets there in a quarter of a second, goes past, and settles.
        let o = orbit([1.0, 0.0, 2.0], 3.0, 0.5, 0.0);
        assert!((o[0] - 1.0).abs() < 1e-5 && (o[1] - 0.5).abs() < 1e-5 && (o[2] + 1.0).abs() < 1e-5);
        assert!((orbit([0.0; 3], 3.0, 0.0, std::f32::consts::FRAC_PI_2)[0] - 3.0).abs() < 1e-5);
        assert_eq!((crash(60.0, 20.0, 0.0), crash(60.0, 20.0, 0.25), crash(60.0, 20.0, 0.5)), (60.0, 20.0, 20.0));
        assert!(crash(60.0, 20.0, 0.3) < 20.0, "past it");
        // The hand-held's roll is a degree or two, and never still; the face in the lens is close.
        assert!((0..100).all(|i| sway(i as f32 * 0.1, 1.0).abs() < 0.03) && sway(1.0, 1.0) != sway(1.1, 1.0));
        let (eye, target) = lurch([0.0, 1.5, 0.0], 0.4);
        assert!((eye[2] + 0.4).abs() < 1e-5 && target[2] == 0.0);
        // A whip's blur: a hard edge goes soft, one way.
        let mut fr = Frame::new(40, 4, |x, _| if x < 20 { [0, 0, 0] } else { [200, 200, 200] });
        smear(&mut fr, 8);
        assert!(fr.c[22][0] > 0 && fr.c[22][0] < 200 && fr.c[10] == [0, 0, 0] && fr.c[39] == [200, 200, 200]);
        let mut fr = Frame::new(4, 40, |_, y| if y < 20 { [0, 0, 0] } else { [200, 200, 200] });
        smear_down(&mut fr, 8);
        assert!(fr.c[22 * 4][0] > 0 && fr.c[22 * 4][0] < 200);
        // A porthole: the middle as it was, its rim, and black past it.
        let sc = Sc::new(64, 48);
        let mut rows = flat(&sc, [10, 200, 10]);
        porthole(&mut rows, &sc, 0.8, [240, 240, 240]);
        assert_eq!((rows.get(32, 24), rows.get(0, 0)), ([10, 200, 10], [0, 0, 0]));
        assert!(rows.px.contains(&[240, 240, 240]));
    }

    /// A reel of four flat shots, each its own color, a second each.
    #[derive(Clone)]
    struct Colors;

    impl Reel for Colors {
        type Shot = usize;
        fn cues(&self) -> &'static [(f32, f32, usize)] {
            &[(0.0, 0.0, 0), (1.0, 0.0, 1), (2.0, 0.0, 2), (3.0, 0.0, 3)]
        }
        fn length(&self) -> f32 {
            4.0
        }
        fn draw(&self, shot: usize, _t: f32, sc: &Sc) -> Rows {
            flat(sc, [[200, 0, 0], [0, 200, 0], [0, 0, 200], [200, 200, 0]][shot])
        }
    }

    #[test]
    fn a_show_with_a_break_in_it_plays_up_to_it_the_card_the_ad_and_the_rest() {
        let (w, h) = (64, 48);
        let mut px = vec![0u8; w * h * 4];
        let ad = roll(Colors);
        let mut b = broken("colors", Colors, 2.0, ad);
        let (mut ms, mut seen) = (0i64, Vec::new());
        while let Some(drew) = b.frame(16, &mut Canvas { w, h, px: &mut px }) {
            if drew {
                let corner = [px[w * 4 * (h - 1) + 2], px[w * 4 * (h - 1) + 1], px[w * 4 * (h - 1)]];
                seen.push((ms, corner));
            }
            ms += 16;
            assert!(ms < 20_000);
        }
        // The show's first two shots, the card (frozen on the second), the tracking over it, the ad's four, the show's last two.
        let colors: Vec<Rgb> = seen.iter().map(|s| s.1).collect();
        assert_eq!(colors[..2], [[200, 0, 0], [0, 200, 0]]);
        assert_eq!(colors[2], [0, 200, 0], "the freeze: the show's last picture before the break");
        assert_eq!(colors[colors.len() - 2..], [[0, 0, 200], [200, 200, 0]], "and back to the show where it left off");
        assert!(colors.len() >= 2 + 1 + 2 + 4 + 2, "{colors:?}");
        let length = 4000 + 2000 + 134 + 4000;
        assert!((ms - length).abs() < 100, "{ms} ms");
        // A part of a reel: from its second to its third second.
        let (sent, ms) = {
            let mut part = roll_range(Colors, 1.0, 3.0);
            let (mut sent, mut ms) = (0, 0i64);
            while let Some(drew) = part.frame(16, &mut Canvas { w, h, px: &mut px }) {
                sent += usize::from(drew);
                ms += 16;
            }
            (sent, ms)
        };
        assert_eq!(sent, 2);
        assert!((ms - 2000).abs() < 40, "{ms}");
    }

    #[test]
    fn you_are_watching_crawls_in_parks_the_name_by_the_bug_and_closes() {
        use crate::lang::ptv as p;
        for language in 0..pms_lang::LANGUAGES.len() {
            let words = p::WATCHING.of(language);
            // Crib's done before its act break at 20 s, and the throne's before its own, whatever the size and the language.
            for (title, from, by) in [(p::SHOW_CRIB.of(language), 6.6, 20.0), (p::SHOW_THRONE.of(language), 8.2, 27.2), (p::SHOW_SUIT.of(language), 8.2, 27.2), (p::SHOW_SOYUZ.of(language), 8.2, 27.2)] {
                for (w, h) in [(85, 48), (107, 60), (128, 72), (149, 84), (170, 96), (64, 48)] {
                    let sc = Sc::new(w, h);
                    let d = sc.dot;
                    let at = |n: i64| crawl_at(&sc, words, title, n);
                    assert_eq!((at(-1), at(0)), (None, Some(Crawl { right: WINDOW * d, left: None })), "{w}x{h} {title}: out of the bug");
                    let long = (1..).find(|n| at(*n).is_none()).unwrap();
                    assert!(from + long as f32 / FPS as f32 <= by, "{w}x{h} {title}: {long} frames from {from} s");
                    // Right to left only; and the name parked by the bug for two seconds, if it fits there.
                    let lefts: Vec<i64> = (0..long).filter_map(|n| at(n).and_then(|c| c.left)).collect();
                    assert!(lefts.windows(2).all(|l| l[1] <= l[0]) && lefts[0] >= w as i64 - 2 * d, "{w}x{h} {title}");
                    let parked = lefts.iter().filter(|l| **l + name_at(words, d) == WINDOW * d).count() as i64;
                    let fits = (WINDOW * d + super::super::look::text_width(title, d)) <= w as i64;
                    assert!(if fits { parked >= PARK } else { parked < 3 }, "{w}x{h} {title}: {parked}");
                    // Its words are only seen past the bug: left of them, the strip and the bug, and nothing else.
                    let flat = |c: Rgb| Rows { px: vec![c; w * h], w: w as i64, h: h as i64 };
                    for n in (0..long).step_by(7) {
                        let mut shown = flat([90, 140, 60]);
                        crawl(&mut shown, &sc, words, title, n);
                        let mut bare = flat([90, 140, 60]);
                        let right = at(n).map_or(0, |c| c.right);
                        strip(&mut bare, right, h as i64 - 9 * d, (h as i64 - 8 * d, h as i64), d);
                        bare.bug(d);
                        for y in 0..h as i64 {
                            for x in 0..w as i64 {
                                if x < WINDOW * d || y < h as i64 - 9 * d {
                                    assert_eq!(shown.get(x, y), bare.get(x, y), "{w}x{h} {title}, frame {n}: ({x}, {y})");
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    /// On the feed (fine.rs), YOU ARE WATCHING is the set's, step for step: its strip opens, its words come in, park, go, and its strip
    /// closes on the set's frames, whatever size the set is, in the feed's own places.
    #[test]
    fn on_the_feed_the_crawl_goes_on_and_off_with_the_sets() {
        use crate::lang::ptv as p;
        for language in 0..pms_lang::LANGUAGES.len() {
            let words = p::WATCHING.of(language);
            for title in [p::SHOW_CRIB.of(language), p::SHOW_UNFLUSHED.of(language), p::SHOW_THRONE.of(language)] {
                for (w, h) in [(85, 48), (107, 60), (170, 96), (64, 48)] {
                    let set = Sc::new(w, h);
                    // Off, the strip opening (to the bug, then further), the words coming, parked, going.
                    let step = |c: Option<Crawl>, full: i64, parked: i64| match c {
                        None => 0,
                        Some(Crawl { left: None, right }) => 1 + i32::from(right > full / 2),
                        Some(Crawl { left: Some(l), .. }) => 3 + i32::from(l <= parked) + i32::from(l < parked),
                    };
                    let on_set: Vec<i32> = (-2..300).map(|n| step(crawl_at(&set, words, title, n), w as i64, WINDOW * set.dot - name_at(words, set.dot))).collect();
                    let on_feed: Vec<i32> = super::super::fine::drawing(Some((w, h)), || {
                        super::super::bumps::graphics_within(80, || {
                            // The feed's screen, as the feed has it: its package at its own size.
                            let feed = Sc::new(640, 480);
                            let parked = super::super::bumps::graphics(640, 480).0 + WINDOW * feed.t - name_at(words, feed.t);
                            (-2..300).map(|n| step(crawl_at(&feed, words, title, n), 640, parked)).collect()
                        })
                    });
                    assert_eq!(on_set, on_feed, "{w}x{h} {title}");
                    assert!(on_set.contains(&4) || on_set.contains(&5), "{w}x{h} {title}: it parks, or goes");
                }
            }
        }
    }

    #[test]
    fn along_the_top_it_pushes_on_and_off_in_a_dozen_steps() {
        use crate::lang::ptv as p;
        let end = (0..).find(|ms| push_step(*ms).is_none() && *ms > 0).unwrap();
        assert_eq!((push_step(-1), push_step(0)), (None, Some(0)));
        assert!((5_000..6_000).contains(&end), "{end} ms");
        let mut ms = -500;
        let mut steps = Vec::new();
        while let Some(next) = push_next(ms) {
            assert_eq!(push_step(ms + next - 1), push_step(ms), "nothing new before it's due, at {ms}");
            ms += next;
            steps.extend(push_step(ms));
        }
        assert_eq!(steps.len(), PUSH.len());
        for language in 0..pms_lang::LANGUAGES.len() {
            for (w, h) in [(64, 48), (85, 48), (170, 96)] {
                let sc = Sc::new(w, h);
                for step in 0..PUSH.len() {
                    let mut rows = Rows { px: vec![[90, 140, 60]; w * h], w: w as i64, h: h as i64 };
                    push(&mut rows, &sc, p::WATCHING.of(language), p::SHOW_METAL.of(language), step);
                    // Along the top only; and its words, where they're held, whole on the strip.
                    assert!(rows.px[(9 * sc.dot as usize) * w..].iter().all(|c| *c == [90, 140, 60]), "{w}x{h} step {step}");
                    let d = sc.dot;
                    let lit: Vec<i64> = (0..w as i64).filter(|x| (2 * d..7 * d).any(|y| [[255, 255, 255], super::super::bumps::PEE].contains(&rows.get(*x, y)))).collect();
                    let span = lit.last().map_or(0, |last| last - lit[0] + 1);
                    let held = match step {
                        4 => Some(p::WATCHING.of(language)),
                        7 => Some(p::SHOW_METAL.of(language)),
                        _ => None,
                    };
                    if let Some(said) = held {
                        let wide = super::super::look::text_width(said, d);
                        assert!((wide - 2 * d..=wide).contains(&span), "{w}x{h} step {step}: {span} of {wide}");
                    }
                }
            }
        }
    }

    #[test]
    fn the_lens_swells_the_middle_and_keeps_the_corners() {
        let mut fr = Frame::new(40, 30, |x, _| if x < 20 { [0, 0, 0] } else { [255, 255, 255] });
        let before = fr.c.clone();
        fisheye(&mut fr, 0.3);
        assert_eq!(fr.c[15 * 40 + 10], before[15 * 40 + 10], "black still left of the middle");
        assert!(fr.c[0][0] < 30 && fr.c[29 * 40 + 39][0] > 100, "the corners, darkened");
        assert_eq!(handheld(1.5, 1.0), handheld(1.5, 1.0));
        assert_ne!(handheld(1.5, 1.0), handheld(1.6, 1.0));
    }
}
