//! What PTV's shows have in common (throne.rs, crib.rs): a show is a run of shots, each from when it starts and how many
//! pictures a second it moves at (none: it's held), drawn as the bumps are (bumps.rs, solid.rs). Played on the bumps' clock, 15
//! frames a second, but a picture's only made when its shot has moved on, and only sent when it isn't the one before: each costs
//! Explorer a frame for the whole taskbar. All it knows of the world is the station's water as it was when it started.
//!
//! The captions are in lang/ (`[ptv_shows]`): a card each, a line to each new line, sixteen letters a line at most (the 3x5
//! font's, at a dot a pixel on a 64-pixel screen), and capitals only.

use super::bumps::{FPS, INK, Rows, Sc, WHITE, halved};
use super::solid::{Frame, Rgb, V3, shade};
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
    reel.draw(cues[i].2, t, &Sc::new(w.max(1), h.max(1))).px
}

/// A show, playing.
struct Rolling<R> {
    reel: R,
    ms: i64,
    /// The cue and picture last made, at what size; and the picture last sent.
    made: Option<(usize, usize, usize, usize)>,
    sent: Option<Vec<Rgb>>,
}

impl<R: Reel> Bump for Rolling<R> {
    fn frame(&mut self, ms: i64, c: &mut Canvas) -> Option<bool> {
        self.ms += ms;
        let f = (self.ms.max(0) * FPS as i64 / 1000) as usize;
        if f >= frames(&self.reel) {
            return None;
        }
        let (i, step, _) = cue(self.reel.cues(), f);
        if self.made == Some((i, step, c.w, c.h)) {
            return Some(false);
        }
        self.made = Some((i, step, c.w, c.h));
        let px = picture(&self.reel, f, c.w, c.h);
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
}

/// `reel`, to play.
pub(super) fn roll<R: Reel>(reel: R) -> Box<dyn Bump> {
    Box::new(Rolling { reel, ms: 0, made: None, sent: None })
}

// --- On the picture -------------------------------------------------------------------------------------------------------------
/// A caption's lines, as the font has them: capitals.
pub(super) fn lines(text: &str) -> Vec<String> {
    text.lines().map(|l| l.trim().to_uppercase()).collect()
}

/// The first `n` lines of a caption, a line under another from `y`, across the middle: white, with an edge.
pub(super) fn caption(rows: &mut Rows, sc: &Sc, text: &str, n: usize, y: i64) {
    for (k, line) in lines(text).iter().take(n).enumerate() {
        rows.text(line, y + k as i64 * 7 * sc.dot, WHITE, sc.dot, None, Some(INK));
    }
}

/// A caption at the top.
pub(super) fn top(rows: &mut Rows, sc: &Sc, text: &str, n: usize) {
    caption(rows, sc, text, n, 2 * sc.dot);
}

/// A word stamped on: its letters `big` dots a dot, white, on a box of `col` with a darker rim, its middle at `cx`, its top at `y`.
pub(super) fn stamp(rows: &mut Rows, sc: &Sc, word: &str, col: Rgb, big: i64, cx: i64, y: i64) {
    let d = sc.dot * big;
    let word = word.trim().to_uppercase();
    let wide = (word.chars().count() as i64 * 4 - 1) * d;
    let (x0, y0, x1, y1) = (cx - wide / 2 - 2 * sc.dot, y, cx - wide / 2 + wide + 2 * sc.dot, y + 5 * d + 4 * sc.dot);
    for py in y0..y1 {
        for px in x0..x1 {
            let rim = px < x0 + sc.dot || px >= x1 - sc.dot || py < y0 + sc.dot || py >= y1 - sc.dot;
            rows.set(px, py, if rim { shade(col, 0.55) } else { col });
        }
    }
    rows.text(&word, y + 2 * sc.dot, WHITE, d, Some(cx - wide / 2), None);
}

/// The picture, halved to the screen's size, with PTV's bug.
pub(super) fn done(fr: &Frame, sc: &Sc) -> Rows {
    let mut rows = halved(fr, sc);
    rows.bug(sc.dot);
    rows
}

/// A screen all one color: a flash between shots.
pub(super) fn flat(sc: &Sc, c: Rgb) -> Rows {
    Rows { px: vec![c; sc.w * sc.h], w: sc.w as i64, h: sc.h as i64 }
}

/// Seen through a fisheye: the middle swollen, `k` of it, the corners as they were and darkened.
pub(super) fn fisheye(fr: &mut Frame, k: f32) {
    let (rw, rh) = (fr.rw, fr.rh);
    let (cx, cy) = (rw as f32 / 2.0, rh as f32 / 2.0);
    let r0 = cx.hypot(cy);
    let src = fr.c.clone();
    for y in 0..rh {
        for x in 0..rw {
            let (dx, dy) = ((x as f32 + 0.5 - cx) / r0, (y as f32 + 0.5 - cy) / r0);
            let r2 = dx * dx + dy * dy;
            let m = 1.0 - k + k * r2;
            let (sx, sy) = ((cx + dx * m * r0) as i64, (cy + dy * m * r0) as i64);
            let c = src[sy.clamp(0, rh as i64 - 1) as usize * rw + sx.clamp(0, rw as i64 - 1) as usize];
            fr.c[y * rw + x] = shade(c, 1.0 - 0.55 * r2 * r2);
        }
    }
}

/// A hand-held camera's wobble, `t` seconds in: never still, never random.
pub(super) fn handheld(t: f32, k: f32) -> V3 {
    [k * (0.031 * (t * 2.3).sin() + 0.017 * (t * 5.9 + 1.0).sin()), k * (0.024 * (t * 3.1 + 2.0).sin() + 0.013 * (t * 7.3).sin()), k * 0.02 * (t * 1.7).sin()]
}

/// What every show's tests ask of it: it plays to its end on the bumps' clock, sending no more pictures than it should and
/// holding still in between; it draws at every size; and the same frame is the same picture, every time.
#[cfg(test)]
pub(super) fn try_out<R: Reel>(reel: R, most: usize) {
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
    assert!(sent > 40 && sent <= most, "{sent} pictures");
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
                let text = pms_lang::fill(id.of(language), &[("level", &100)]);
                let big = matches!(id.key(), "THRONE_TITLE" | "THRONE_BEFORE" | "THRONE_AFTER");
                for line in lines(&text) {
                    assert!(line.chars().count() <= if big { 8 } else { 16 }, "{}: {}: {line}", l.code, id.key());
                    assert!(line.chars().all(|c| c == ' ' || crate::tv::glyph(c) != [0; 5]), "{}: {}: {line}", l.code, id.key());
                }
                assert!(lines(&text).len() <= 3 && !text.trim().is_empty(), "{}: {}", l.code, id.key());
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
