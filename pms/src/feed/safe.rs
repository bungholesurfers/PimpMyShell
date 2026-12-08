//! A TV picture's safe areas, as broadcast graphics keep to them: for the channels' screens in the feeds (crate::feed: every
//! channel's 640 by 480, before it's sent), never for the sets on the taskbar, whose pictures are seen whole.
//!
//! A CRT never showed all of the picture it was sent: its scan overshot the glass by a few percent on every side (overscan),
//! by how much varying from set to set and drifting as a set aged. So broadcasters drew to two boxes inside the frame, centred:
//!
//! - **Action safe**, 90% of the width and the height (5% in from each side): everything meaningful, whatever moves or matters
//!   to the picture, stays inside it, as nearly every set showed at least this much.
//! - **Title safe**, 80% (10% in from each side): titles and whatever's to be read stay inside it, as even a badly adjusted set
//!   showed this much, and letters near the edge of a curved tube were bent and blurred besides.
//!
//! Background art (a sky, a bar's color) can bleed to the edges of the frame: a bar that ends short of them looks wrong on a set
//! that shows more. These are the boxes of SMPTE RP 27.3 and the NTSC guides every graphics package drew over its frame, worked out
//! from the whole of it; on a 640 by 480 screen action safe is 576 by 432 at (32, 24), title safe 512 by 384 at (64, 48).
//!
//! The pop-outs are shown whole and one to one, so nothing past these is lost there; keeping to them is what makes the picture
//! look like television, with its margins, rather than like a window.

use super::pic::Rect;

/// The box `percent` of a `w` by `h` frame's width and height, centred, in whole pixels.
pub(crate) const fn inset(w: usize, h: usize, percent: usize) -> Rect {
    let (sw, sh) = (w * percent / 100, h * percent / 100);
    Rect::new((w - sw) / 2, (h - sh) / 2, sw, sh)
}

/// Where whatever's meaningful goes: 90%.
pub(crate) const fn action(w: usize, h: usize) -> Rect {
    inset(w, h, 90)
}

/// Where titles and whatever's to be read go: 80%.
pub(crate) const fn title(w: usize, h: usize) -> Rect {
    inset(w, h, 80)
}

impl Rect {
    /// Whether `inner` is all inside this one.
    pub(crate) const fn holds(&self, inner: Rect) -> bool {
        inner.x >= self.x && inner.y >= self.y && inner.x + inner.w <= self.x + self.w && inner.y + inner.h <= self.y + self.h
    }

    /// The right side, and the bottom: one past the last column and row.
    pub(crate) const fn right(&self) -> usize {
        self.x + self.w
    }

    pub(crate) const fn bottom(&self) -> usize {
        self.y + self.h
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ntsc_safe_areas_are_90_and_80_percent_centred() {
        assert_eq!(action(720, 480), Rect::new(36, 24, 648, 432));
        assert_eq!(title(720, 480), Rect::new(72, 48, 576, 384));
        assert!(action(720, 480).holds(title(720, 480)));
        assert!(!title(720, 480).holds(action(720, 480)));
        // Any size, the same way: a 640 by 480 screen's, and a 1280 by 720 frame's title safe is 1024 by 576.
        assert_eq!((action(640, 480), title(640, 480)), (Rect::new(32, 24, 576, 432), Rect::new(64, 48, 512, 384)));
        assert_eq!(title(1280, 720), Rect::new(128, 72, 1024, 576));
    }
}
