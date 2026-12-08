//! The console's picture as it went down a component cable into a capture card with a component input: the PIMPBOX's channel's feed.
//! Not broadcast (signal.rs): no air, no tuner, no colour subcarrier, so far cleaner, with next to no colour bleed.
//!
//! - **The console's scaler** (console.rs) has made its own picture the 640 by 480 of a 4:3 frame (`SCREEN_W` by `SCREEN_H`).
//! - **The console's video encoder** puts that out as 480i: a flicker filter down the lines first, as every console's encoder had
//!   for an interlaced set (`FLICKER`), then the picture as luma (Y) and two colour differences (Pb, Pr), each on a wire of its
//!   own, each band-limited by the encoder's own filters: luma to about 5.75 MHz, the colour differences to about half that, as
//!   BT.601's filter templates have them (`Y_CUTOFF`, `C_CUTOFF`, of the 13.5 MHz the card samples at).
//! - **The card** samples each line as BT.601 has it, 720 samples, the 4:3 picture in the middle 704 of them and the line's blanking
//!   black either side (signal.rs's `ACTIVE`, `BLANK`; the same half line on top as a field of 525 lines has), and decodes Y, Pb and
//!   Pr back to colour.
//!
//! Deterministic, as the broadcast is: the same screen makes the same raster. It shares signal.rs's sampling and filters; only its
//! figures and its colours are its own. And with nothing coming in (the console off, or no game), the card shows what one did
//! (`no_input`).

use super::pic::Rect;
use super::signal::{ACTIVE, BLANK, LONG, PAD, filter, kernel, sampling, sinc};
use super::{FEED_H, FEED_W, SCREEN_H, SCREEN_W};

/// The console encoder's flicker filter: each line with a quarter of the one above and a quarter of the one below. It's the
/// GameCube's for its 480i with the flicker filter on (libogc's TVNtsc480IntDf: 8, 8, 10, 12, 10, 8, 8 of 64 over the lines above,
/// itself and below, so 16, 32, 16), the best documented of the day's: a console's picture, drawn for a progressive frame, would
/// twitter on an interlaced set without it.
const FLICKER: [f32; 3] = [16.0 / 64.0, 32.0 / 64.0, 16.0 / 64.0];
/// The luma's bandwidth and the colour differences', in cycles a sample of the card's 13.5 MHz: 5.75 MHz and 2.75 MHz, BT.601's
/// passbands; and how far their filters reach, in samples.
const Y_CUTOFF: f32 = 5.75 / 13.5;
const Y_REACH: f32 = 4.0;
const C_CUTOFF: f32 = 2.75 / 13.5;
const C_REACH: f32 = 6.0;

/// What a capture card of the day showed with nothing coming in: its decoder's blue field, the whole of the capture and nothing
/// written on it, as it free-ran with no sync to lock to (Conexant's decoders' "blue field", Analog Devices' free-run colour).
pub(crate) const NO_INPUT: [u8; 3] = [0, 0, 192];

/// The console going out on a component cable and coming in on the card, kept from one frame to the next: the raster as the card last
/// captured it, how a line's sampled, and the filters along it.
pub(crate) struct Component {
    raster: Vec<u8>,
    taps: Vec<(usize, [f32; 4])>,
    y_k: Vec<f32>,
    c_k: Vec<f32>,
    /// A line of the screen as Y, Pb and Pr; the same sampled into the line's 720 (and `PAD` either side); and filtered.
    screen_line: [Vec<f32>; 3],
    sampled: [Vec<f32>; 3],
    filtered: [Vec<f32>; 3],
    dirty: Vec<Rect>,
    /// Whether the raster's the card's blue field with nothing coming in.
    blue: bool,
}

impl Default for Component {
    fn default() -> Self {
        Component::new()
    }
}

impl Component {
    pub fn new() -> Component {
        let mut raster = vec![0u8; FEED_W * FEED_H * 4];
        raster.as_chunks_mut::<4>().0.iter_mut().for_each(|p| p[3] = 255);
        let windowed = |cutoff: f32, reach: f32| kernel(reach as usize, move |d| sinc(2.0 * cutoff * d) * sinc(d / reach));
        Component {
            raster,
            taps: sampling(),
            y_k: windowed(Y_CUTOFF, Y_REACH),
            c_k: windowed(C_CUTOFF, C_REACH),
            screen_line: std::array::from_fn(|_| vec![0.0; SCREEN_W + 3]),
            sampled: std::array::from_fn(|_| vec![0.0; LONG]),
            filtered: std::array::from_fn(|_| vec![0.0; FEED_W]),
            dirty: Vec::new(),
            blue: false,
        }
    }

    /// The raster as it was last captured, BGRA.
    pub fn raster(&self) -> &[u8] {
        &self.raster
    }

    /// The screen (`SCREEN_W` by `SCREEN_H`, BGRA), of which `changed` changed, sent and captured again: the parts of the raster
    /// that changed, those rows and one more either side, whole lines. Coming back from nothing coming in, all of it.
    pub fn encode(&mut self, screen: &[u8], changed: &[Rect]) -> &[Rect] {
        self.dirty.clear();
        let mut rows = vec![false; FEED_H];
        if std::mem::take(&mut self.blue) {
            rows.fill(true);
        }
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

    /// Nothing coming in: the card's blue field, all of it. What changed: all of it, the first time, and nothing after.
    pub fn no_input(&mut self) -> &[Rect] {
        self.dirty.clear();
        if !self.blue {
            self.blue = true;
            let [r, g, b] = NO_INPUT;
            self.raster.as_chunks_mut::<4>().0.iter_mut().for_each(|p| *p = [b, g, r, 255]);
            self.dirty.push(Rect::new(0, 0, FEED_W, FEED_H));
        }
        &self.dirty
    }

    /// Line `y` of the screen as the console's encoder has it, a little of the lines above and below in it, as Y, Pb and Pr.
    fn line_at(&mut self, screen: &[u8], y: usize) {
        let row = |y: usize| &screen[y * SCREEN_W * 4..(y + 1) * SCREEN_W * 4];
        let (up, mid, down) = (row(y.saturating_sub(1).min(SCREEN_H - 1)), row(y.min(SCREEN_H - 1)), row((y + 1).min(SCREEN_H - 1)));
        let [yl, bl, rl] = &mut self.screen_line;
        for x in 0..SCREEN_W {
            let k = x * 4;
            let c = |i: usize| FLICKER[0] * f32::from(up[k + i]) + FLICKER[1] * f32::from(mid[k + i]) + FLICKER[2] * f32::from(down[k + i]);
            let (b, g, r) = (c(0), c(1), c(2));
            let luma = 0.299 * r + 0.587 * g + 0.114 * b;
            yl[x] = luma;
            bl[x] = 0.564 * (b - luma);
            rl[x] = 0.713 * (r - luma);
        }
        // Past the screen's right side, its last pixel again, for the sampling's last taps.
        for line in [&mut *yl, &mut *bl, &mut *rl] {
            let last = line[SCREEN_W - 1];
            line[SCREEN_W..].fill(last);
        }
    }

    /// Line `y` of the raster, from the line made of the screen's: sampled into the line, its blanking black, each of Y, Pb and Pr
    /// band-limited along it, and decoded.
    fn capture(&mut self, y: usize) {
        let [yl, bl, rl] = &self.screen_line;
        let [ys, bs, rs] = &mut self.sampled;
        for (x, (i, w)) in self.taps.iter().enumerate() {
            let at = |line: &[f32]| w[0] * line[*i] + w[1] * line[*i + 1] + w[2] * line[*i + 2] + w[3] * line[*i + 3];
            let o = PAD + BLANK + x;
            (ys[o], bs[o], rs[o]) = (at(yl), at(bl), at(rl));
        }
        let [ys, bs, rs] = &self.sampled;
        let [yf, bf, rf] = &mut self.filtered;
        filter(ys, &self.y_k, yf);
        filter(bs, &self.c_k, bf);
        filter(rs, &self.c_k, rf);
        let out = &mut self.raster[y * FEED_W * 4..(y + 1) * FEED_W * 4];
        let to = |v: f32| (v.clamp(0.0, 255.0) + 0.5) as u8;
        for (x, px) in out.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let (luma, pb, pr) = (yf[x], bf[x], rf[x]);
            px[0] = to(luma + 1.772 * pb);
            px[1] = to(luma - 0.344_136 * pb - 0.714_136 * pr);
            px[2] = to(luma + 1.402 * pr);
            px[3] = 255;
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
    use super::super::signal::Signal;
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

    fn at(raster: &[u8], x: usize, y: usize) -> [u8; 3] {
        let i = (y * FEED_W + x) * 4;
        [raster[i + 2], raster[i + 1], raster[i]]
    }

    const ALL: [Rect; 1] = [Rect::new(0, 0, SCREEN_W, SCREEN_H)];

    #[test]
    fn a_flat_screen_comes_in_flat_between_its_blanking() {
        let mut c = Component::new();
        c.encode(&screen(|_, _| [200, 120, 40]), &ALL);
        for x in [BLANK + 12, 100, 360, BLANK + ACTIVE - 13] {
            let got = at(c.raster(), x, 200);
            assert!((0..3).all(|i| (i32::from(got[i]) - [200, 120, 40][i]).abs() <= 1), "{x}: {got:?}");
        }
        assert_eq!((at(c.raster(), 0, 200), at(c.raster(), FEED_W - 1, 200), at(c.raster(), 100, 0)), ([0; 3], [0; 3], [0; 3]));
    }

    /// Red beside gray as bright: the broadcast bleeds the red well into the gray, the component cable hardly at all.
    #[test]
    fn colour_hardly_bleeds_past_an_edge_unlike_broadcast() {
        let red_gray = screen(|x, _| if x < 320 { [220, 30, 30] } else { [94, 94, 94] });
        let mut c = Component::new();
        c.encode(&red_gray, &ALL);
        let mut s = Signal::new();
        s.encode(&red_gray, &ALL);
        let edge = BLANK + ACTIVE / 2;
        let red = |p: [u8; 3]| i32::from(p[0]) - i32::from(p[1]);
        // Over the samples just past the edge, how much red each has.
        let bleed = |raster: &[u8]| (2..8).map(|d| red(at(raster, edge + d, 240)).max(0)).sum::<i32>();
        let (component, broadcast) = (bleed(c.raster()), bleed(s.raster()));
        assert!(component * 3 < broadcast, "component {component}, broadcast {broadcast}");
        // And well past it, each is itself.
        assert!(red(at(c.raster(), edge - 20, 240)) > 150 && red(at(c.raster(), edge + 20, 240)).abs() < 6);
    }

    /// A line a pixel tall is spread over three by the encoder's flicker filter, half of it on its own line, as it was so as not
    /// to twitter.
    #[test]
    fn a_thin_line_is_softened_down_the_lines() {
        let mut c = Component::new();
        c.encode(&screen(|_, y| if y == 240 { [255; 3] } else { [0; 3] }), &ALL);
        let (above, on, below) = (at(c.raster(), 360, 239)[1], at(c.raster(), 360, 240)[1], at(c.raster(), 360, 241)[1]);
        assert!((60..70).contains(&above) && (60..70).contains(&below) && (124..132).contains(&on), "{above} {on} {below}");
        assert_eq!(at(c.raster(), 360, 237)[1], 0);
    }

    #[test]
    fn nothing_coming_in_is_the_cards_blue_and_a_picture_after_it_comes_in_whole() {
        let mut c = Component::new();
        assert_eq!(c.no_input(), [Rect::new(0, 0, FEED_W, FEED_H)]);
        assert!(c.no_input().is_empty(), "and nothing more");
        assert_eq!(at(c.raster(), 0, 0), NO_INPUT);
        let changed = c.encode(&screen(|_, _| [10, 10, 10]), &[Rect::new(0, 10, SCREEN_W, 1)]).to_vec();
        assert_eq!(changed, [Rect::new(0, 0, FEED_W, FEED_H)]);
        assert_eq!(at(c.raster(), 0, 100), [0; 3]);
    }
}
