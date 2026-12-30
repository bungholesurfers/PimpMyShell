//! The Before, once it's yours (`Item::Before`): every channel in black and white, on the sets and in the Media Pimper, as things are in a
//! commercial until somebody calls. The color runs out of a picture from its right edge to its left when it's bought, a TV at a time, and
//! comes back in from the left, behind a white line, when it's sent back.

use std::borrow::Cow;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Instant;

use super::before;

/// How long the color takes to go, or to come back, in ms, and how much later than the last each TV's does.
const GOES: f32 = 400.0;
const EACH: f32 = 67.0;

/// How it is with one picture, a set's or the Media Pimper's.
pub(crate) struct Gray {
    /// Whether it's gray, or on its way there; nothing, till it's first looked at.
    is: Option<bool>,
    /// When it began to change, while it does.
    from: Option<Instant>,
    /// How much later than the first TV's its color goes, in ms.
    late: f32,
}

impl Default for Gray {
    fn default() -> Gray {
        /// How many there have been: a set's place in the row, or near enough.
        static MADE: AtomicU32 = AtomicU32::new(0);
        Gray { is: None, from: None, late: (MADE.fetch_add(1, Ordering::Relaxed) % 4) as f32 * EACH }
    }
}

impl Gray {
    /// Whether its color's going or coming back, or is about to: it's to be drawn again, then, whatever's on it.
    pub fn going(&self) -> bool {
        self.from.is_some() || self.is.is_some_and(|is| is != before())
    }

    /// The next picture's begun: whether all of it has to be shown, as `going` has it.
    pub fn step(&mut self) -> bool {
        self.to(before(), Instant::now())
    }

    fn to(&mut self, gray: bool, now: Instant) -> bool {
        match self.is {
            // As it was already when it's first looked at: nothing to see there.
            None => self.is = Some(gray),
            Some(is) if is != gray => (self.is, self.from) = (Some(gray), Some(now)),
            _ => {}
        }
        if self.from.is_some_and(|from| self.gone(from, now) >= 1.0) {
            self.from = None;
            // Once more, for how it's come out.
            return true;
        }
        self.from.is_some()
    }

    /// How far across it's got.
    fn gone(&self, from: Instant, now: Instant) -> f32 {
        ((now.duration_since(from).as_secs_f32() * 1000.0 - self.late) / GOES).max(0.0)
    }

    /// `px`, `w` across, as it's shown: `shop`, if it's H$N's own, where what's wrong with how things were stays red.
    pub fn over<'a>(&self, px: &'a [u8], w: usize, shop: bool) -> Cow<'a, [u8]> {
        self.as_at(px, w, shop, Instant::now())
    }

    fn as_at<'a>(&self, px: &'a [u8], w: usize, shop: bool, now: Instant) -> Cow<'a, [u8]> {
        let gray = self.is == Some(true);
        let gone = self.from.map(|from| self.gone(from, now).min(1.0));
        if w == 0 || (!gray && gone.is_none()) {
            return Cow::Borrowed(px);
        }
        let gone = gone.unwrap_or(1.0);
        // The gray's to the right of here, either way it's going.
        let edge = (if gray { 1.0 - gone } else { gone } * w as f32) as usize;
        let line = if gray || edge == 0 || edge >= w { 0 } else { (w / 213).max(1) };
        let mut out = px.to_vec();
        for row in out.as_chunks_mut::<4>().0.chunks_mut(w) {
            for p in row.iter_mut().skip(edge) {
                if !(shop && crossed(p)) {
                    let l = ((u32::from(p[0]) * 29 + u32::from(p[1]) * 150 + u32::from(p[2]) * 77) >> 8) as u8;
                    (p[0], p[1], p[2]) = (l, l, l);
                }
            }
            for p in row.iter_mut().skip(edge.saturating_sub(line)).take(line) {
                *p = [255; 4];
            }
        }
        Cow::Owned(out)
    }
}

/// Whether that's some of the red cross (`stage::crossed_out`): red, and neither gold nor any of the host.
fn crossed(p: &[u8; 4]) -> bool {
    let [b, g, r, _] = p.map(i32::from);
    r > 120 && r * 10 > g * 16 && r * 10 > b * 16 && (g - b).abs() < 14 && b >= g
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn the_color_goes_from_the_right_and_comes_back_from_the_left_behind_a_line() {
        let red = [0u8, 0, 255, 255].repeat(64 * 2);
        let mut g = Gray { is: None, from: None, late: 0.0 };
        let t = Instant::now();
        let at = |ms: u64| t + Duration::from_millis(ms);
        assert!(!g.to(false, t), "as it always was");
        assert!(matches!(g.as_at(&red, 64, false, t), Cow::Borrowed(_)), "and nothing's copied for it");
        assert!(g.to(true, at(1000)));
        let half = g.as_at(&red, 64, false, at(1200)).to_vec();
        assert_eq!((&half[..4], &half[63 * 4..256]), (&[0u8, 0, 255, 255][..], &[76u8, 76, 76, 255][..]), "the right of it first");
        assert!(g.to(true, at(1400)), "once more, all gray");
        assert!(!g.to(true, at(1500)), "and that's it");
        assert!(g.as_at(&red, 64, false, at(1500)).as_chunks::<4>().0.iter().all(|p| *p == [76, 76, 76, 255]));
        assert!(g.to(false, at(2000)));
        let half = g.as_at(&red, 64, false, at(2200)).to_vec();
        assert_eq!(half.as_chunks::<4>().0[..64].iter().position(|p| *p == [255; 4]), Some(31), "a white line in the middle");
        assert_eq!((&half[..4], &half[63 * 4..256]), (&[0u8, 0, 255, 255][..], &[76u8, 76, 76, 255][..]), "with color behind it");
        assert!(g.to(false, at(2400)) && !g.to(false, at(2500)));
    }

    #[test]
    fn on_the_shops_own_channel_the_cross_stays_red_and_the_host_does_not() {
        assert!(crossed(&[24, 14, 222, 255]) && crossed(&[137, 132, 237, 255]), "it, and its edge");
        for (what, c) in [("the host", [236u8, 44, 26]), ("gold", [232, 170, 56]), ("dark gold", [150, 88, 14]), ("the bubble", [252, 250, 240])] {
            assert!(!crossed(&[c[2], c[1], c[0], 255]), "{what}");
        }
    }
}
