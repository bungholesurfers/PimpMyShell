//! The box's screen as it went out over the air and came in on a viewer's tuner card: what a channel draws (`SCREEN_W` by
//! `SCREEN_H`, square pixels, 4:3, as a PC-based box like the first IntelliStar drew its X screen) made into the 720 by 480 raster
//! the card captured (`FEED_W` by `FEED_H`), a subtle touch of analog on it and no more. Deterministic: the same screen always makes
//! the same raster; no snow, no ghosts, nothing random.
//!
//! - **The scan converter.** The box's TV encoder made its VGA picture into NTSC: a little flicker filter down the lines, so that
//!   a line a pixel tall doesn't twitter on an interlaced set (`FLICKER`), and each line sampled into NTSC's: the 4:3 picture fills
//!   704 of a line's 720 samples (BT.601's active width; NTSC's pixels are 10:11, so 640 square pixels are exactly 704), and the
//!   line's blanking shows black either side, 8 samples each, in a capture of the whole line (`ACTIVE`, `BLANK`). The top line is a
//!   half line, black on the left, as the first line of an NTSC field's picture is.
//! - **The air and the card's decoder.** Luminance limited to about the 4.2 MHz a broadcast carries (`Y_CUTOFF`, of the card's
//!   13.5 MHz sampling), which softens it a little and rings a little at an edge; colour carried as I and Q, each far narrower
//!   (`I_SIGMA`, `Q_SIGMA`: about 1.3 MHz and 0.6 MHz), so that it bleeds a few samples past an edge where the brightness doesn't.
//!
//! Every filter goes along the line, but the flicker filter, which reaches a line up and a line down: a change to some of the
//! screen's rows changes those rows of the raster, and one more either side (`encode`). Along the line they reach past the
//! picture's sides into the blanking, so its first and last few samples soften into the black, as a capture's do.

use super::pic::Rect;
use super::{FEED_H, FEED_W, SCREEN_H, SCREEN_W};

/// How many of a line's samples the picture fills, and how many of blanking are either side of it.
pub(crate) const ACTIVE: usize = 704;
pub(crate) const BLANK: usize = (FEED_W - ACTIVE) / 2;
/// The scan converter's flicker filter: a line, and a little of the ones above and below it, of 8.
const FLICKER: [f32; 3] = [1.0 / 8.0, 6.0 / 8.0, 1.0 / 8.0];
/// The luminance's bandwidth, in cycles a sample of the raster (4.05 MHz of 13.5); how far its filter reaches, in samples.
const Y_CUTOFF: f32 = 0.30;
const Y_REACH: f32 = 3.0;
/// How wide the colour's kernels are (their standard deviation, in samples of the raster): I's, and Q's, narrower in bandwidth.
const I_SIGMA: f32 = 1.4;
const Q_SIGMA: f32 = 2.8;

/// How many samples a line's arrays have each side of the 720 for the filters' reach, past the line's ends.
pub(super) const PAD: usize = 12;
pub(super) const LONG: usize = FEED_W + 2 * PAD;

/// A filter along the line: its taps, from the furthest back to the furthest on, adding up to one.
pub(super) fn kernel(reach: usize, weight: impl Fn(f32) -> f32) -> Vec<f32> {
    let k: Vec<f32> = (0..=2 * reach).map(|i| weight(i as f32 - reach as f32)).collect();
    let sum: f32 = k.iter().sum();
    k.iter().map(|v| v / sum).collect()
}

/// sin(πx)/(πx).
pub(super) fn sinc(x: f32) -> f32 {
    if x.abs() < 1e-6 { 1.0 } else { (std::f32::consts::PI * x).sin() / (std::f32::consts::PI * x) }
}

/// `line` (with `PAD` either side) filtered by `k` into `out` (the line's 720), each sample its neighbours weighted.
pub(super) fn filter(line: &[f32], k: &[f32], out: &mut [f32]) {
    let reach = k.len() / 2;
    out.fill(0.0);
    for (i, c) in k.iter().enumerate() {
        let from = &line[PAD - reach + i..PAD - reach + i + FEED_W];
        for (o, v) in out.iter_mut().zip(from) {
            *o += c * v;
        }
    }
}

/// The screen going out as a signal and coming in as a capture, kept from one frame to the next: the raster as the card last
/// captured it, how a line's sampled (each active sample's four of the screen's pixels and their weights, Catmull-Rom), and the
/// filters along the line.
pub(crate) struct Signal {
    raster: Vec<u8>,
    taps: Vec<(usize, [f32; 4])>,
    y_k: Vec<f32>,
    i_k: Vec<f32>,
    q_k: Vec<f32>,
    /// A line of the screen as Y, I and Q; the same sampled into the line's 720 (and `PAD` either side); and filtered.
    screen_line: [Vec<f32>; 3],
    sampled: [Vec<f32>; 3],
    filtered: [Vec<f32>; 3],
    dirty: Vec<Rect>,
}

/// How a line's sampled: each active sample from the screen's four pixels round where it falls (the first of them, and their
/// weights), by Catmull-Rom's weights.
pub(super) fn sampling() -> Vec<(usize, [f32; 4])> {
    let scale = SCREEN_W as f32 / ACTIVE as f32;
    (0..ACTIVE)
        .map(|x| {
            let at = (x as f32 + 0.5) * scale - 0.5;
            let (i, t) = (at.floor(), at - at.floor());
            let w = [
                0.5 * (-t * t * t + 2.0 * t * t - t),
                0.5 * (3.0 * t * t * t - 5.0 * t * t + 2.0),
                0.5 * (-3.0 * t * t * t + 4.0 * t * t + t),
                0.5 * (t * t * t - t * t),
            ];
            ((i as isize - 1).max(0) as usize, w)
        })
        .collect()
}

impl Signal {
    pub fn new() -> Signal {
        let taps = sampling();
        let y_reach = Y_REACH as usize;
        let mut raster = vec![0u8; FEED_W * FEED_H * 4];
        raster.as_chunks_mut::<4>().0.iter_mut().for_each(|p| p[3] = 255);
        Signal {
            raster,
            taps,
            y_k: kernel(y_reach, |d| sinc(2.0 * Y_CUTOFF * d) * sinc(d / Y_REACH)),
            i_k: kernel((3.0 * I_SIGMA).ceil() as usize, |d| (-d * d / (2.0 * I_SIGMA * I_SIGMA)).exp()),
            q_k: kernel((3.0 * Q_SIGMA).ceil() as usize, |d| (-d * d / (2.0 * Q_SIGMA * Q_SIGMA)).exp()),
            screen_line: std::array::from_fn(|_| vec![0.0; SCREEN_W + 3]),
            sampled: std::array::from_fn(|_| vec![0.0; LONG]),
            filtered: std::array::from_fn(|_| vec![0.0; FEED_W]),
            dirty: Vec::new(),
        }
    }

    /// The raster as it was last captured, BGRA.
    pub fn raster(&self) -> &[u8] {
        &self.raster
    }

    /// The screen (`SCREEN_W` by `SCREEN_H`, BGRA), of which `changed` changed, sent and captured again: the parts of the raster
    /// that changed, those rows and one more either side, whole lines.
    pub fn encode(&mut self, screen: &[u8], changed: &[Rect]) -> &[Rect] {
        self.dirty.clear();
        let mut rows = vec![false; FEED_H];
        for r in changed {
            rows[r.y.saturating_sub(1)..(r.y + r.h + 1).min(FEED_H)].fill(true);
        }
        for (y, _) in rows.iter().enumerate().filter(|(_, changed)| **changed) {
            self.line_at(screen, y);
            self.capture(y);
            match self.dirty.last_mut() {
                Some(r) if r.bottom() == y => r.h += 1,
                _ => self.dirty.push(Rect::new(0, y, FEED_W, 1)),
            }
        }
        &self.dirty
    }

    /// Line `y` of the screen as the scan converter has it, a little of the lines above and below in it, as Y, I and Q.
    fn line_at(&mut self, screen: &[u8], y: usize) {
        let row = |y: usize| &screen[y * SCREEN_W * 4..(y + 1) * SCREEN_W * 4];
        let (up, mid, down) = (row(y.saturating_sub(1).min(SCREEN_H - 1)), row(y.min(SCREEN_H - 1)), row((y + 1).min(SCREEN_H - 1)));
        let [yl, il, ql] = &mut self.screen_line;
        for x in 0..SCREEN_W {
            let k = x * 4;
            let c = |i: usize| FLICKER[0] * f32::from(up[k + i]) + FLICKER[1] * f32::from(mid[k + i]) + FLICKER[2] * f32::from(down[k + i]);
            let (b, g, r) = (c(0), c(1), c(2));
            yl[x] = 0.299 * r + 0.587 * g + 0.114 * b;
            il[x] = 0.596 * r - 0.274 * g - 0.322 * b;
            ql[x] = 0.211 * r - 0.523 * g + 0.312 * b;
        }
        // Past the screen's right side, its last pixel again, for the sampling's last taps.
        for line in [&mut *yl, &mut *il, &mut *ql] {
            let last = line[SCREEN_W - 1];
            line[SCREEN_W..].fill(last);
        }
    }

    /// Line `y` of the raster, from the line made of the screen's: sampled into the line, its blanking black, each of Y, I and Q
    /// band-limited along it, and decoded.
    fn capture(&mut self, y: usize) {
        let [yl, il, ql] = &self.screen_line;
        let [ys, is, qs] = &mut self.sampled;
        for (x, (i, w)) in self.taps.iter().enumerate() {
            let at = |line: &[f32]| w[0] * line[*i] + w[1] * line[*i + 1] + w[2] * line[*i + 2] + w[3] * line[*i + 3];
            let o = PAD + BLANK + x;
            (ys[o], is[o], qs[o]) = (at(yl), at(il), at(ql));
        }
        let [ys, is, qs] = &self.sampled;
        let [yf, i_f, qf] = &mut self.filtered;
        filter(ys, &self.y_k, yf);
        filter(is, &self.i_k, i_f);
        filter(qs, &self.q_k, qf);
        let out = &mut self.raster[y * FEED_W * 4..(y + 1) * FEED_W * 4];
        // Rounded to the nearest, as a byte (a half up: what's added before the cut).
        let to = |v: f32| (v.clamp(0.0, 255.0) + 0.5) as u8;
        for (x, px) in out.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let (lum, i, q) = (yf[x], i_f[x], qf[x]);
            px[0] = to(lum - 1.106 * i + 1.703 * q);
            px[1] = to(lum - 0.272 * i - 0.647 * q);
            px[2] = to(lum + 0.956 * i + 0.621 * q);
        }
        // The blanking, black; and the first line of a field's picture, a half line, dark till the middle.
        let black = if y == 0 { BLANK.max(FEED_W / 2) } else { BLANK };
        let (left, rest) = out.split_at_mut((BLANK + ACTIVE) * 4);
        for px in left[..black * 4].as_chunks_mut::<4>().0.iter_mut().chain(rest.as_chunks_mut::<4>().0.iter_mut()) {
            px[..3].fill(0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn screen(paint: impl Fn(usize, usize) -> [u8; 3]) -> Vec<u8> {
        let mut px = vec![0u8; SCREEN_W * SCREEN_H * 4];
        for y in 0..SCREEN_H {
            for x in 0..SCREEN_W {
                let [r, g, b] = paint(x, y);
                px[(y * SCREEN_W + x) * 4..][..4].copy_from_slice(&[b, g, r, 255]);
            }
        }
        px
    }

    fn at(s: &Signal, x: usize, y: usize) -> [u8; 3] {
        let i = (y * FEED_W + x) * 4;
        [s.raster[i + 2], s.raster[i + 1], s.raster[i]]
    }

    const ALL: [Rect; 1] = [Rect::new(0, 0, SCREEN_W, SCREEN_H)];

    #[test]
    fn a_flat_screen_comes_in_flat_between_its_blanking_with_a_half_line_on_top() {
        let mut s = Signal::new();
        s.encode(&screen(|_, _| [200, 120, 40]), &ALL);
        // (The picture's first and last few samples soften into the blanking, as a capture's edges do.)
        for x in [BLANK + 12, 100, 360, BLANK + ACTIVE - 13] {
            let c = at(&s, x, 200);
            assert!((0..3).all(|i| (i32::from(c[i]) - [200, 120, 40][i]).abs() <= 1), "{x}: {c:?}");
        }
        assert_eq!((at(&s, 0, 200), at(&s, BLANK - 1, 200), at(&s, BLANK + ACTIVE, 200), at(&s, FEED_W - 1, 200)), ([0; 3], [0; 3], [0; 3], [0; 3]), "the blanking");
        assert_eq!(at(&s, 100, 0), [0; 3], "the half line");
        assert_ne!(at(&s, 500, 0), [0; 3]);
        assert_eq!((ACTIVE * 10 / 11, BLANK), (SCREEN_W, 8), "704 samples at 10:11 are the screen's 640");
    }

    #[test]
    fn brightness_stays_sharp_and_colour_bleeds_past_an_edge() {
        let mut s = Signal::new();
        // Red on the left half, gray as bright on the right.
        s.encode(&screen(|x, _| if x < 320 { [220, 30, 30] } else { [94, 94, 94] }), &ALL);
        let edge = BLANK + ACTIVE / 2;
        let red = |c: [u8; 3]| i32::from(c[0]) - i32::from(c[1]);
        // Well past the edge, each is itself; at it, the red reaches further into the gray than the brightness changes.
        assert!(red(at(&s, edge - 20, 240)) > 150 && red(at(&s, edge + 20, 240)).abs() < 8);
        assert!(red(at(&s, edge + 2, 240)) > 12 && red(at(&s, edge + 3, 240)) > 3, "colour bleeds a few samples: {:?}", at(&s, edge + 2, 240));
        // The brightness is where it was, give or take its ringing: a sample past the edge, it's the gray's.
        let lum = |c: [u8; 3]| 0.299 * f32::from(c[0]) + 0.587 * f32::from(c[1]) + 0.114 * f32::from(c[2]);
        assert!((lum(at(&s, edge + 3, 240)) - 94.0).abs() < 8.0, "{:?}", at(&s, edge + 3, 240));
        // A thin white line on black is softened, but there.
        s.encode(&screen(|x, _| if x == 300 { [255; 3] } else { [0; 3] }), &ALL);
        let peak = (BLANK + 320..BLANK + 340).map(|x| at(&s, x, 100)[1]).max().unwrap();
        assert!((90..230).contains(&peak), "{peak}");
    }

    #[test]
    fn a_change_to_some_rows_changes_those_and_one_either_side() {
        let mut s = Signal::new();
        let a = screen(|_, y| if y < 240 { [10, 20, 30] } else { [200, 200, 200] });
        s.encode(&a, &ALL);
        let mut b = a.clone();
        b[(100 * SCREEN_W + 50) * 4] = 255;
        assert_eq!(s.encode(&b, &[Rect::new(0, 100, SCREEN_W, 1)]), [Rect::new(0, 99, FEED_W, 3)]);
        // The same screen again makes the same raster.
        let kept = s.raster.clone();
        s.encode(&b, &ALL);
        assert_eq!(kept, s.raster);
    }
}
