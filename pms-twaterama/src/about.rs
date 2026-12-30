//! What's said of a TwaTV that's been right-clicked: a card of the bar's glass by the pointer, with who's on, what they're playing, and then
//! line by line how it's coming in. It only says so: there's nothing on it to press. It goes when the pointer's left it, or at the next key
//! or click. The TV's sets have their own remote for that, which the taskbar's part of PimpMyShell brings.
//!
//! What it says is the daemon's, in the user's language (`about` lines): a name, a title and what it's filed under, then a label and what's
//! said there, by turns, with tabs between. It says it again as it changes, for as long as the card's up.

use windows::UI::Composition::ContainerVisual;

use crate::bar::{glass, unit};
use crate::ink::{Ink, Line};
use crate::layout::Rect;
use crate::stage::{Anim, add, color, ease, sprite, v2, v3};
use crate::{R, w};
use windows::UI::Composition::Compositor;

/// In a 1080-line display's pixels: the room round its words, between its lines, before the first of the labels, and between them and what
/// they label; the widest its words may be; and how far from the pointer its corner is.
const PAD: f32 = 18.0;
const GAP: f32 = 3.0;
const BREAK: f32 = 11.0;
const COLUMN: f32 = 22.0;
const MOST: f32 = 430.0;
const FROM_POINTER: f32 = 12.0;
/// How far the pointer may be from it, or from where it was asked for, before it goes.
const LEAVES: f32 = 46.0;

/// How a line looks: how big, how heavy, and how bright.
const NAME: (f32, i32, f32) = (21.0, 600, 1.0);
const TITLE: (f32, i32, f32) = (15.5, 400, 0.92);
const FILED: (f32, i32, f32) = (14.0, 400, 0.6);
const LABEL: (f32, i32, f32) = (14.0, 400, 0.6);
const SAYS: (f32, i32, f32) = (14.0, 400, 0.96);

/// What the daemon says goes on it.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
struct Words {
    /// The name, the title, and what it's filed under: those there are.
    heads: Vec<String>,
    lines: Vec<(String, String)>,
}

fn read(text: &str) -> Words {
    let mut parts = text.split('\t').map(str::to_string);
    let heads = parts.by_ref().take(3).collect();
    let rest: Vec<String> = parts.collect();
    let lines = rest.as_chunks().0.iter().map(|[label, says]| (label.clone(), says.clone())).filter(|(_, says)| !says.is_empty()).collect();
    Words { heads, lines }
}

/// Where a card `size` big goes, asked for at `at` on `display`: down and to the right of it, or the other way where there's no room.
fn place(at: (f32, f32), size: (f32, f32), display: Rect, u: f32) -> Rect {
    let off = FROM_POINTER * u;
    let side = |at: f32, long: f32, from: f32, whole: f32| {
        let after = at + off;
        let there = if after + long <= from + whole { after } else { at - off - long };
        there.min(from + whole - long).max(from).round()
    };
    Rect { x: side(at.0, size.0, display.x, display.w), y: side(at.1, size.1, display.y, display.h), w: size.0, h: size.1 }
}

/// How far `at` is from `r`: 0 on it.
fn off(r: Rect, at: (f32, f32)) -> f32 {
    let away = |at: f32, from: f32, long: f32| (from - at).max(at - from - long).max(0.0);
    away(at.0, r.x, r.w).hypot(away(at.1, r.y, r.h))
}

/// The card: asked for, and up once there's something to say on it.
pub struct About {
    /// Whose it is.
    pub id: u32,
    /// Where it was asked for, in the window's pixels.
    asked: (f32, f32),
    said: Words,
    up: Option<(ContainerVisual, Rect)>,
    a: Anim,
}

impl About {
    pub fn new(c: &Compositor, id: u32, asked: (f32, f32)) -> About {
        About { id, asked, said: Words::default(), up: None, a: Anim::new(c) }
    }

    /// `text` is what it says from now on: drawn on `display`, hung in `into`. The first time, it comes up.
    pub fn say(&mut self, c: &Compositor, ink: &Ink, display: Rect, into: &ContainerVisual, text: &str) -> R<()> {
        let words = read(text);
        if words == self.said || words.heads.is_empty() {
            return Ok(());
        }
        let u = unit(display);
        let line = |text: &str, (size, weight, bright): (f32, i32, f32)| ink.words(&[Line { text, size: size * u, weight, color: [0.94, 0.96, 1.0, bright] }], MOST * u, 0.0);
        let heads = words.heads.iter().zip([NAME, TITLE, FILED]).filter(|(t, _)| !t.is_empty()).map(|(t, how)| line(t, how)).collect::<R<Vec<_>>>()?;
        let lines = words.lines.iter().map(|(label, says)| Ok((line(label, LABEL)?, line(says, SAYS)?))).collect::<R<Vec<_>>>()?;
        let column = lines.iter().map(|(label, _)| label.1).fold(0.0, f32::max) + COLUMN * u;
        let (mut wide, mut tall) = (0.0f32, 0.0f32);
        // Each sprite's surface, its size, and where it goes.
        let mut all = Vec::new();
        for (surface, across, down) in heads {
            all.push((surface, (across, down), (0.0, tall)));
            (wide, tall) = (wide.max(across), tall + down + GAP * u);
        }
        tall += if lines.is_empty() { 0.0 } else { (BREAK - GAP) * u };
        for (label, says) in lines {
            wide = wide.max(column + says.1);
            let down = label.2.max(says.2);
            all.push((label.0, (label.1, label.2), (0.0, tall)));
            all.push((says.0, (says.1, says.2), (column, tall)));
            tall += down + GAP * u;
        }
        let pad = (PAD * u).round();
        // No narrower than it's been, so that it doesn't twitch as a figure changes; and it stays where it came up.
        let size = ((wide + 2.0 * pad).ceil().max(self.up.as_ref().map_or(0.0, |(_, r)| r.w)), (tall - GAP * u + 2.0 * pad).ceil());
        let at = place(self.asked, size, display, u);
        let card = c.CreateContainerVisual().map_err(w)?;
        card.SetSize(v2(at.w, at.h)).map_err(w)?;
        card.SetOffset(v3(at.x, at.y, 0.0)).map_err(w)?;
        // The bar's glass, over a dark of its own: a picture going on behind words this small would be read with them.
        add(&card, &sprite(c, &c.CreateColorBrushWithColor(color(150, 6, 7, 11)).map_err(w)?, size)?)?;
        glass(c, &card, size, u)?;
        for (surface, size, (x, y)) in all {
            let s = sprite(c, &c.CreateSurfaceBrushWithSurface(&surface).map_err(w)?, size)?;
            s.SetOffset(v3((pad + x).round(), (pad + y).round(), 0.0)).map_err(w)?;
            add(&card, &s)?;
        }
        let first = self.up.is_none();
        if first {
            card.SetOpacity(0.0).map_err(w)?;
        }
        add(into, &card)?;
        if first {
            self.a.fade(&card, 1.0, ease(160, (0.3, 0.0, 0.2, 1.0)))?;
        }
        if let Some((was, _)) = self.up.replace((card, at)) {
            into.Children().map_err(w)?.Remove(&was).map_err(w)?;
        }
        self.said = words;
        Ok(())
    }

    /// Whether there's a card: not for a TV set, whose remote the daemon has come up.
    pub fn is_up(&self) -> bool {
        self.up.is_some()
    }

    /// Whether the pointer, at `at`, has left it.
    pub fn left(&self, at: (f32, f32), display: Rect) -> bool {
        let near = LEAVES * unit(display);
        let asked = Rect { x: self.asked.0, y: self.asked.1, w: 0.0, h: 0.0 };
        off(asked, at) > near && self.up.as_ref().is_none_or(|(_, r)| off(*r, at) > near)
    }

    /// Gone, out of `into`.
    pub fn go(self, into: &ContainerVisual) -> R<()> {
        self.up.map_or(Ok(()), |(card, _)| into.Children().map_err(w)?.Remove(&card).map_err(w))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DISPLAY: Rect = Rect { x: 1280.0, y: 0.0, w: 1920.0, h: 1080.0 };

    #[test]
    fn its_words_are_read() {
        let words = read("who\ta title\t\tQuality\t1080p60\tSound\t\tSeen at\t960 x 540");
        assert_eq!(words.heads, ["who", "a title", ""]);
        assert_eq!(words.lines, [("Quality".into(), "1080p60".into()), ("Seen at".into(), "960 x 540".into())], "a label with nothing said there is left out");
        assert_eq!(read("who").heads, ["who"]);
        assert_eq!(read("who\tt\tf\todd").lines, []);
    }

    #[test]
    fn its_on_the_display_and_clear_of_the_pointer() {
        for x in 0..=24 {
            for y in 0..=24 {
                let at = (DISPLAY.x + 1919.0 * x as f32 / 24.0, 1079.0 * y as f32 / 24.0);
                let r = place(at, (420.0, 260.0), DISPLAY, 1.0);
                assert!(r.x >= DISPLAY.x && r.x + r.w <= DISPLAY.x + DISPLAY.w && r.y >= 0.0 && r.y + r.h <= DISPLAY.h, "{at:?}: {r:?}");
                assert!(off(r, at) > 0.0, "{at:?}: it's under the pointer at {r:?}");
                assert!(off(r, at) < LEAVES, "{at:?}: it'd be gone at once");
            }
        }
    }
}
