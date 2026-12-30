//! The bar for the mouse: dark glass at the bottom of the TVs' display, a little way up from its edge, square at the corners, over
//! everything. It's hidden till the mouse moves, and goes again three seconds after it stops, but never while the pointer's on it.
//! On it, left to right: the ways of seeing the TVs, each by its name, the one they're seen in lit; the favorites switch, with its
//! words; and putting it away, and leaving. Each is found by where the pointer is (`Plan`, plain sums, tested), from the window's own
//! mouse messages.
//!
//! Beside it, each on glass of its own that comes and goes with it: on its left, how many favorites are live, and on its right, how
//! fast the players' video is coming, then how many streams the graphics card's decoding and how many the processor. They only say so:
//! a click on one does nothing, as on the bar between its controls.
//!
//! Its words are the daemon's, in the user's language (`text` lines), as all the rest are.

use windows::UI::Composition::{Compositor, ContainerVisual, SpriteVisual};

use crate::ink::{Ink, Line};
use crate::layout::{Rect, View};
use crate::stage::{Anim, add, color, ease, sprite, v2, v3};
use crate::{R, w};

/// What's on the bar that does something.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Control {
    /// Seeing them this way.
    View(View),
    /// Favorites that are live shown too, or not.
    Favorites,
    /// Put away, everything in it going on.
    Minimize,
    /// Out of Twaterama, as Esc.
    Leave,
}

/// How tall the bar is, and how far its controls' backings are in from its top and bottom: in a 1080-line display's pixels.
const TALL: f32 = 46.0;
const INSET: f32 = 5.0;
/// Either side of a control's words; and from the bar's ends to the first and last.
const PAD: f32 = 16.0;
const ENDS: f32 = 6.0;
/// Either side of a divider, and how tall one is.
const AROUND: f32 = 8.0;
const DIVIDER: f32 = 20.0;
/// The favorites switch, and the room between its words and it.
const SWITCH: (f32, f32) = (30.0, 16.0);
const SWITCH_GAP: f32 = 10.0;
/// How far up from the display's bottom edge the bar's bottom is, as much of its height.
const UP: f32 = 0.035;
/// How big its words are.
const WORDS: f32 = 15.5;
/// Between the bar and the glass beside it, and the least there is from that to the display's edge.
const BESIDE: f32 = 8.0;

/// Where the bar and what's on it go on a display, worked out from how wide each control's words are, in the window's pixels.
#[derive(Clone, PartialEq, Debug)]
pub struct Plan {
    pub at: Rect,
    /// Each control and its backing, left to right.
    pub controls: Vec<(Control, Rect)>,
    pub dividers: Vec<Rect>,
    /// The favorites switch itself, beside its words.
    pub switch: Rect,
    /// How many pixels each of a 1080-line display's is: the smaller of its sides counted, so that a display stood on its end has
    /// it as big as one lying down.
    pub unit: f32,
}

impl Plan {
    /// The bar on `display`, its views' words `views` pixels wide (row, grid, mosaic, floating), the favorites switch's `favorites`,
    /// and those of putting it away and leaving, `ways_out`.
    pub fn new(display: Rect, views: [f32; 4], favorites: f32, ways_out: [f32; 2]) -> Plan {
        let u = unit(display);
        let tall = (TALL * u).round();
        let (top, inner) = ((INSET * u).round(), tall - 2.0 * (INSET * u).round());
        let mut x = (ENDS * u).round();
        let mut controls = Vec::new();
        let mut dividers = Vec::new();
        let divider = |x: &mut f32, dividers: &mut Vec<Rect>| {
            *x += (AROUND * u).round();
            let h = (DIVIDER * u).round();
            dividers.push(Rect { x: *x, y: ((tall - h) / 2.0).round(), w: u.max(1.0).round(), h });
            *x += u.max(1.0).round() + (AROUND * u).round();
        };
        for (view, words) in View::SWITCHED.into_iter().zip(views) {
            let wide = (words + 2.0 * PAD * u).round();
            controls.push((Control::View(view), Rect { x, y: top, w: wide, h: inner }));
            x += wide;
        }
        divider(&mut x, &mut dividers);
        let (sw, sh) = ((SWITCH.0 * u).round(), (SWITCH.1 * u).round());
        let wide = (PAD * u + favorites + SWITCH_GAP * u + sw + PAD * u).round();
        controls.push((Control::Favorites, Rect { x, y: top, w: wide, h: inner }));
        let switch = Rect { x: x + wide - (PAD * u).round() - sw, y: ((tall - sh) / 2.0).round(), w: sw, h: sh };
        x += wide;
        divider(&mut x, &mut dividers);
        for (control, words) in [Control::Minimize, Control::Leave].into_iter().zip(ways_out) {
            let wide = (words + 2.0 * PAD * u).round();
            controls.push((control, Rect { x, y: top, w: wide, h: inner }));
            x += wide;
        }
        x += (ENDS * u).round();
        // Then all of it where it goes: in the middle, at the bottom.
        let at = Rect { x: (display.x + (display.w - x) / 2.0).round(), y: (display.y + display.h * (1.0 - UP) - tall).round(), w: x, h: tall };
        let moved = |r: Rect| Rect { x: r.x + at.x, y: r.y + at.y, ..r };
        Plan { at, controls: controls.into_iter().map(|(c, r)| (c, moved(r))).collect(), dividers: dividers.into_iter().map(moved).collect(), switch: moved(switch), unit: u }
    }

    /// Where the glass on the bar's left, on its right and past that one go on `display`, for words that wide (0: none, and no glass):
    /// beside it, growing away from it as the words do; or, where there's no room for that (a display stood on its end), over it, out to
    /// its ends, or past them if they need it.
    pub fn beside(&self, display: Rect, words: [f32; 3]) -> [Rect; 3] {
        let (at, gap) = (self.at, (BESIDE * self.unit).round());
        let [left, right, far] = words.map(|w| if w > 0.0 { (w + 2.0 * PAD * self.unit).round() } else { 0.0 });
        // The two on the right, with what's between them.
        let next = if right > 0.0 && far > 0.0 { right + gap } else { right };
        let fits = at.x - gap - left >= display.x + gap && at.x + at.w + gap + next + far <= display.x + display.w - gap;
        let (y, start, end) = if fits {
            (at.y, at.x - gap - left, at.x + at.w + gap + next + far)
        } else {
            let past = ((left + gap + next + far - at.w) / 2.0).max(0.0).ceil();
            (at.y - gap - at.h, at.x - past, at.x + at.w + past)
        };
        [Rect { x: start, y, w: left, ..at }, Rect { x: end - far - next, y, w: right, ..at }, Rect { x: end - far, y, w: far, ..at }]
    }

    /// Whether `at` is on the bar.
    pub fn on(&self, at: (f32, f32)) -> bool {
        inside(self.at, at)
    }

    /// Which control's at `at`, if any is (the bar between them has none), by its place in `controls`.
    pub fn control(&self, at: (f32, f32)) -> Option<usize> {
        if !self.on(at) {
            return None;
        }
        self.controls.iter().position(|(_, r)| inside(*r, at))
    }

    /// Where `control` is, by its place in `controls`, and its middle.
    pub fn find(&self, control: Control) -> Option<(usize, (f32, f32))> {
        self.controls.iter().position(|(c, _)| *c == control).map(|i| (i, self.controls[i].1.middle()))
    }
}

/// How many pixels each of a 1080-line display's is, on `display`.
pub fn unit(display: Rect) -> f32 {
    display.w.min(display.h) / 1080.0
}

fn inside(r: Rect, (x, y): (f32, f32)) -> bool {
    (r.x..r.x + r.w).contains(&x) && (r.y..r.y + r.h).contains(&y)
}

/// Dark glass `size` big, hung in `into`: deep and nearly black, a sheen on its upper half, and a hairline of light along its top,
/// as the note has.
pub fn glass(c: &Compositor, into: &ContainerVisual, size: (f32, f32), u: f32) -> R<[SpriteVisual; 3]> {
    let deep = sprite(c, &c.CreateColorBrushWithColor(color(214, 10, 11, 16)).map_err(w)?, size)?;
    let sheen = c.CreateLinearGradientBrush().map_err(w)?;
    sheen.SetStartPoint(v2(0.5, 0.0)).map_err(w)?;
    sheen.SetEndPoint(v2(0.5, 1.0)).map_err(w)?;
    for (stop, col) in [(0.0, color(18, 200, 215, 255)), (0.5, color(4, 200, 215, 255)), (1.0, color(0, 0, 0, 0))] {
        sheen.ColorStops().map_err(w)?.Append(&c.CreateColorGradientStopWithOffsetAndColor(stop, col).map_err(w)?).map_err(w)?;
    }
    let sheen = sprite(c, &sheen, size)?;
    let edge = sprite(c, &c.CreateColorBrushWithColor(color(44, 255, 255, 255)).map_err(w)?, (size.0, u.max(1.0).round()))?;
    for s in [&deep, &sheen, &edge] {
        add(into, s)?;
    }
    Ok([deep, sheen, edge])
}

/// What's said beside the bar: on its left, on its right, and past that.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Beside {
    /// How many favorites are live.
    Live,
    /// How fast the players' video is coming.
    Traffic,
    /// How many streams the graphics card's decoding, and how many the processor.
    Decoding,
}

/// The glass beside the bar, and its words: what they're to be, what they were last drawn as, and how wide. The glass has the widest
/// they've been, so that it doesn't twitch as a number changes.
struct Said {
    all: ContainerVisual,
    glass: [SpriteVisual; 3],
    words: SpriteVisual,
    text: String,
    drawn: String,
    size: (f32, f32),
    widest: f32,
}

/// The bar, on screen.
pub struct Bar {
    pub plan: Plan,
    all: ContainerVisual,
    hover: SpriteVisual,
    underline: SpriteVisual,
    /// Each control's words, as `plan.controls` has them, and how wide they are.
    words: Vec<(SpriteVisual, f32)>,
    lit_track: SpriteVisual,
    knob: SpriteVisual,
    a: Anim,
    /// Whether it's up (or coming up), and whether the pointer's on it.
    pub up: bool,
    pub over: bool,
    hovered: Option<usize>,
    lit: View,
    favorites: bool,
    /// What's beside it (`Beside`), where each is, and the display they're on.
    said: [Said; 3],
    beside: [Rect; 3],
    display: Rect,
}

impl Bar {
    /// The bar on `display`, hung in `into`, hidden: `texts` are its words (the views', the favorites switch's, putting it away's and
    /// leaving's), the switch is as `favorites` says, and `lit` the view they're seen in.
    pub fn new(c: &Compositor, ink: &Ink, display: Rect, into: &ContainerVisual, texts: [&str; 7], favorites: bool, lit: View) -> R<Bar> {
        let u = unit(display);
        let made: Vec<_> = texts.iter().map(|t| ink.words(&[Line { text: t, size: WORDS * u, weight: 400, color: [0.94, 0.96, 1.0, 1.0] }], 420.0 * u, 0.0)).collect::<R<_>>()?;
        let plan = Plan::new(display, [made[0].1, made[1].1, made[2].1, made[3].1], made[4].1, [made[5].1, made[6].1]);
        let at = plan.at;
        let local = |r: Rect| (r.x - at.x, r.y - at.y);
        let all = c.CreateContainerVisual().map_err(w)?;
        all.SetSize(v2(at.w, at.h)).map_err(w)?;
        all.SetOffset(v3(at.x, at.y + (8.0 * u).round(), 0.0)).map_err(w)?;
        all.SetOpacity(0.0).map_err(w)?;
        glass(c, &all, (at.w, at.h), u)?;
        let hover = sprite(c, &c.CreateColorBrushWithColor(color(24, 205, 220, 255)).map_err(w)?, (1.0, 1.0))?;
        hover.SetOpacity(0.0).map_err(w)?;
        add(&all, &hover)?;
        for d in &plan.dividers {
            let line = sprite(c, &c.CreateColorBrushWithColor(color(46, 255, 255, 255)).map_err(w)?, (d.w, d.h))?;
            let (x, y) = local(*d);
            line.SetOffset(v3(x, y, 0.0)).map_err(w)?;
            add(&all, &line)?;
        }
        let mut words = Vec::new();
        for ((surface, wide, tall), (_, r)) in made.iter().zip(&plan.controls) {
            let s = sprite(c, &c.CreateSurfaceBrushWithSurface(surface).map_err(w)?, (*wide, *tall))?;
            let (x, y) = local(*r);
            s.SetOffset(v3((x + PAD * u).round(), (y + (r.h - tall) / 2.0).round(), 0.0)).map_err(w)?;
            add(&all, &s)?;
            words.push((s, *wide));
        }
        // The lit view's underline, under its words, which slides to another's as the view changes.
        let underline = sprite(c, &c.CreateColorBrushWithColor(color(235, 196, 216, 255)).map_err(w)?, (1.0, (2.0 * u).round().max(1.0)))?;
        add(&all, &underline)?;
        // The switch: a dim track, lit cold blue when it's on, and a square knob that goes across to its right end.
        let sw = plan.switch;
        let (sx, sy) = local(sw);
        let track = sprite(c, &c.CreateColorBrushWithColor(color(46, 255, 255, 255)).map_err(w)?, (sw.w, sw.h))?;
        track.SetOffset(v3(sx, sy, 0.0)).map_err(w)?;
        add(&all, &track)?;
        let lit_track = sprite(c, &c.CreateColorBrushWithColor(color(235, 84, 140, 255)).map_err(w)?, (sw.w, sw.h))?;
        lit_track.SetOffset(v3(sx, sy, 0.0)).map_err(w)?;
        lit_track.SetOpacity(0.0).map_err(w)?;
        add(&all, &lit_track)?;
        let k = sw.h - 2.0 * (3.0 * u).round();
        let knob = sprite(c, &c.CreateColorBrushWithColor(color(255, 238, 243, 255)).map_err(w)?, (k, k))?;
        add(&all, &knob)?;
        // What's beside it, with nothing to say yet: hung on the bar, so that it comes, goes and moves with it.
        let beside = || -> R<Said> {
            let part = c.CreateContainerVisual().map_err(w)?;
            part.SetIsVisible(false).map_err(w)?;
            let glass = glass(c, &part, (1.0, at.h), u)?;
            let words = c.CreateSpriteVisual().map_err(w)?;
            words.SetOpacity(0.74).map_err(w)?;
            add(&part, &words)?;
            add(&all, &part)?;
            Ok(Said { all: part, glass, words, text: String::new(), drawn: String::new(), size: (0.0, 0.0), widest: 0.0 })
        };
        let said = [beside()?, beside()?, beside()?];
        add(into, &all)?;
        let beside = plan.beside(display, [0.0; 3]);
        let mut bar = Bar { plan, all, hover, underline, words, lit_track, knob, a: Anim::new(c), up: false, over: false, hovered: None, lit, favorites: !favorites, said, beside, display };
        bar.set_favorites(favorites, false)?;
        bar.light(lit, false)?;
        Ok(bar)
    }

    /// `text` is what's to be said beside it, at `which`; nothing, and there's no glass there. Drawn now if the bar's up, or else as
    /// it next comes up: it's changing all the while, and hardly ever seen.
    pub fn say(&mut self, c: &Compositor, ink: &Ink, which: Beside, text: &str) -> R<()> {
        self.said[which as usize].text = text.to_string();
        if self.up { self.draw(c, ink) } else { Ok(()) }
    }

    /// What's beside it drawn afresh, where that's changed, and its glass made to fit.
    fn draw(&mut self, c: &Compositor, ink: &Ink) -> R<()> {
        if self.said.iter().all(|s| s.text == s.drawn) {
            return Ok(());
        }
        let u = self.plan.unit;
        for s in self.said.iter_mut().filter(|s| s.text != s.drawn) {
            if s.text.is_empty() {
                s.widest = 0.0;
            } else {
                let (surface, wide, tall) = ink.words(&[Line { text: &s.text, size: WORDS * u, weight: 400, color: [0.94, 0.96, 1.0, 1.0] }], 420.0 * u, 0.0)?;
                s.words.SetBrush(&c.CreateSurfaceBrushWithSurface(&surface).map_err(w)?).map_err(w)?;
                s.words.SetSize(v2(wide, tall)).map_err(w)?;
                (s.size, s.widest) = ((wide, tall), s.widest.max(wide));
            }
            s.drawn = s.text.clone();
        }
        self.beside = self.plan.beside(self.display, self.said.each_ref().map(|s| s.widest));
        for (s, r) in self.said.iter().zip(self.beside) {
            s.all.SetIsVisible(r.w > 0.0).map_err(w)?;
            s.all.SetOffset(v3(r.x - self.plan.at.x, r.y - self.plan.at.y, 0.0)).map_err(w)?;
            for g in &s.glass {
                g.SetSize(v2(r.w, g.Size().map_err(w)?.Y)).map_err(w)?;
            }
            s.words.SetOffset(v3(((r.w - s.size.0) / 2.0).round(), ((r.h - s.size.1) / 2.0).round(), 0.0)).map_err(w)?;
        }
        Ok(())
    }

    /// Whether `at` is on the bar, or on what's beside it.
    pub fn on(&self, at: (f32, f32)) -> bool {
        self.plan.on(at) || self.beside.iter().any(|r| inside(*r, at))
    }

    /// Up, as the mouse moves: fading in, and rising a little into its place. What's beside it that can't be drawn stays as it was, and
    /// doesn't keep the bar down.
    pub fn show(&mut self, c: &Compositor, ink: &Ink) -> R<()> {
        if self.up {
            return Ok(());
        }
        self.up = true;
        let drawn = self.draw(c, ink);
        let at = self.plan.at;
        self.a.fade(&self.all, 1.0, ease(220, (0.3, 0.0, 0.2, 1.0)))?;
        self.a.to(&self.all, "Offset", v3(at.x, at.y, 0.0), ease(380, (0.2, 0.9, 0.2, 1.0)))?;
        drawn
    }

    /// Away again, sinking as it fades.
    pub fn hide(&mut self) -> R<()> {
        if !self.up {
            return Ok(());
        }
        (self.up, self.over) = (false, false);
        self.hover(None)?;
        let at = self.plan.at;
        self.a.fade(&self.all, 0.0, ease(340, (0.4, 0.0, 0.6, 1.0)))?;
        self.a.to(&self.all, "Offset", v3(at.x, at.y + (8.0 * self.plan.unit).round(), 0.0), ease(380, (0.4, 0.0, 0.6, 1.0)))
    }

    /// The pointer's at `at` now: on the bar or not, and the control under it lit softly.
    pub fn point(&mut self, at: (f32, f32)) -> R<()> {
        self.over = self.up && self.on(at);
        self.hover(if self.over { self.plan.control(at) } else { None })
    }

    /// A soft light behind control `i` (none: behind none), as the pointer goes over it.
    fn hover(&mut self, i: Option<usize>) -> R<()> {
        if i == self.hovered {
            return Ok(());
        }
        let was = self.hovered;
        self.hovered = i;
        let at = self.plan.at;
        match i.and_then(|i| self.plan.controls.get(i)) {
            Some((_, r)) => {
                let (to, size) = (v3(r.x - at.x, r.y - at.y, 0.0), v2(r.w, r.h));
                if was.is_some() {
                    let quick = ease(150, (0.3, 0.0, 0.2, 1.0));
                    self.a.to(&self.hover, "Offset", to, quick)?;
                    self.a.to2(&self.hover, "Size", size, quick)?;
                } else {
                    self.hover.SetOffset(to).map_err(w)?;
                    self.hover.SetSize(size).map_err(w)?;
                    self.a.fade(&self.hover, 1.0, ease(140, (0.3, 0.0, 0.2, 1.0)))?;
                }
            }
            None => self.a.fade(&self.hover, 0.0, ease(180, (0.4, 0.0, 0.6, 1.0)))?,
        }
        self.tone()
    }

    /// Each control's words as bright as it is: the lit view's whole, one under the pointer nearly so, the rest quieter.
    fn tone(&self) -> R<()> {
        for (i, ((control, _), (words, _))) in self.plan.controls.iter().zip(&self.words).enumerate() {
            let lit = *control == Control::View(self.lit);
            let to = if lit { 1.0 } else if self.hovered == Some(i) { 0.9 } else if *control == Control::Favorites { 0.74 } else { 0.58 };
            self.a.fade(words, to, ease(160, (0.3, 0.0, 0.2, 1.0)))?;
        }
        Ok(())
    }

    /// `view` is the one they're seen in: its name lit, the underline sliding to it (`moving`) or put there.
    pub fn light(&mut self, view: View, moving: bool) -> R<()> {
        if self.lit == view && moving {
            return Ok(());
        }
        self.lit = view;
        let Some((i, _)) = self.plan.find(Control::View(view)) else { return Ok(()) };
        let (at, r, u) = (self.plan.at, self.plan.controls[i].1, self.plan.unit);
        let wide = (self.words[i].1 - 4.0).max(1.0);
        let (to, size) = (v3((r.x - at.x + PAD * u).round() + 2.0, r.y - at.y + r.h - (5.0 * u).round(), 0.0), v2(wide, (2.0 * u).round().max(1.0)));
        if moving {
            let slide = ease(420, (0.3, 0.9, 0.2, 1.0));
            self.a.to(&self.underline, "Offset", to, slide)?;
            self.a.to2(&self.underline, "Size", size, slide)?;
        } else {
            self.underline.SetOffset(to).map_err(w)?;
            self.underline.SetSize(size).map_err(w)?;
        }
        self.tone()
    }

    /// The favorites switch on or off: lit, and its knob across, at once (`moving`, a short slide).
    pub fn set_favorites(&mut self, on: bool, moving: bool) -> R<()> {
        if self.favorites == on {
            return Ok(());
        }
        self.favorites = on;
        let (at, sw, u) = (self.plan.at, self.plan.switch, self.plan.unit);
        let inset = (3.0 * u).round();
        let k = sw.h - 2.0 * inset;
        let x = if on { sw.x + sw.w - inset - k } else { sw.x + inset };
        let to = v3(x - at.x, sw.y - at.y + inset, 0.0);
        let quick = ease(if moving { 200 } else { 1 }, (0.3, 0.0, 0.2, 1.0));
        self.a.to(&self.knob, "Offset", to, quick)?;
        self.a.fade(&self.knob, if on { 1.0 } else { 0.62 }, quick)?;
        self.a.fade(&self.lit_track, if on { 1.0 } else { 0.0 }, quick)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HD: Rect = Rect { x: 0.0, y: 0.0, w: 1920.0, h: 1080.0 };
    /// How wide each control's words are, as if said.
    const SAID: ([f32; 4], f32, [f32; 2]) = ([34.0, 38.0, 52.0, 66.0], 70.0, [62.0, 44.0]);

    fn plan(d: Rect) -> Plan {
        Plan::new(d, SAID.0, SAID.1, SAID.2)
    }

    #[test]
    fn the_bar_is_at_the_bottom_in_the_middle_a_little_way_up_and_on_the_display() {
        let tall = Rect { x: 1920.0, y: -400.0, w: 1080.0, h: 1920.0 };
        let wide = Rect { x: 0.0, y: 0.0, w: 3440.0, h: 1440.0 };
        let small = Rect { x: 0.0, y: 0.0, w: 1280.0, h: 720.0 };
        for d in [HD, tall, wide, small] {
            let p = plan(d);
            let (mx, _) = p.at.middle();
            assert!((mx - d.middle().0).abs() <= 1.0, "{d:?}: {:?}", p.at);
            let under = d.y + d.h - (p.at.y + p.at.h);
            assert!(under > d.h * 0.02 && under < d.h * 0.06, "{d:?}: {under}");
            assert!(p.at.x > d.x && p.at.x + p.at.w < d.x + d.w, "{d:?}: {:?}", p.at);
            // Not much of the display: a bar, not a panel.
            assert!(p.at.h < d.h * 0.06 && p.at.w < d.w * 0.65, "{d:?}: {:?}", p.at);
        }
        // As big for a display stood on its end as for the same lying down.
        assert_eq!(plan(Rect { x: 0.0, y: 0.0, w: 1080.0, h: 1920.0 }).at.h, plan(HD).at.h);
    }

    #[test]
    fn the_controls_go_left_to_right_on_the_bar_none_over_another() {
        let p = plan(HD);
        let order: Vec<Control> = p.controls.iter().map(|c| c.0).collect();
        assert_eq!(order, vec![Control::View(View::Row), Control::View(View::Grid), Control::View(View::Mosaic), Control::View(View::Float), Control::Favorites, Control::Minimize, Control::Leave]);
        for (i, (_, r)) in p.controls.iter().enumerate() {
            assert!(r.x >= p.at.x && r.x + r.w <= p.at.x + p.at.w && r.y >= p.at.y && r.y + r.h <= p.at.y + p.at.h, "{i}: {r:?}");
            if let Some((_, next)) = p.controls.get(i + 1) {
                assert!(r.x + r.w <= next.x, "{i}");
            }
            // Room for its words either side.
            let words = match i {
                0..=3 => SAID.0[i],
                4 => SAID.1,
                _ => SAID.2[i - 5],
            };
            assert!(r.w >= words + 2.0 * PAD - 1.0, "{i}");
        }
        // A divider between the views and the switch, and between the switch and leaving.
        assert_eq!(p.dividers.len(), 2);
        let (fav, leave) = (p.controls[4].1, p.controls[5].1);
        assert!(p.controls[3].1.x + p.controls[3].1.w <= p.dividers[0].x && p.dividers[0].x + p.dividers[0].w <= fav.x);
        assert!(fav.x + fav.w <= p.dividers[1].x && p.dividers[1].x + p.dividers[1].w <= leave.x);
        // The switch is on the favorites control, after its words, in the bar's middle up and down.
        let s = p.switch;
        assert!(s.x >= fav.x + PAD + SAID.1 && s.x + s.w <= fav.x + fav.w && (s.middle().1 - p.at.middle().1).abs() <= 1.0, "{s:?} {fav:?}");
    }

    #[test]
    fn what_s_beside_it_is_clear_of_it_and_on_the_display_and_grows_away_from_it() {
        let ends = Rect { x: 1920.0, y: -400.0, w: 1080.0, h: 1920.0 };
        for d in [HD, ends, Rect { x: 0.0, y: 0.0, w: 3440.0, h: 1440.0 }, Rect { x: 0.0, y: 0.0, w: 1280.0, h: 720.0 }, Rect { x: 0.0, y: 0.0, w: 720.0, h: 1280.0 }] {
            let p = plan(d);
            let u = p.unit;
            for wide in [70.0, 90.0, 130.0, 230.0] {
                let [left, right, far] = p.beside(d, [wide * u, 70.0 * u, 260.0 * u]);
                for r in [left, right, far] {
                    assert!(r.x >= d.x && r.x + r.w <= d.x + d.w && r.y >= d.y && r.h == p.at.h, "{d:?}: {r:?}");
                    assert!(r.x + r.w < p.at.x || r.x > p.at.x + p.at.w || r.y + r.h < p.at.y, "{d:?}: {r:?} on the bar");
                }
                assert!(left.x + left.w < right.x && right.x + right.w < far.x && left.y == right.y && right.y == far.y, "{d:?}: one on another, or out of line");
            }
            // Its words longer: beside the bar, the edge nearest it stays where it was; over it, the one at its end.
            let ([left, ..], [longer, ..]) = (p.beside(d, [90.0 * u, 70.0 * u, 0.0]), p.beside(d, [100.0 * u, 70.0 * u, 0.0]));
            let stays = if left.y == p.at.y { longer.x + longer.w == left.x + left.w } else { longer.x == left.x };
            assert!(longer.w > left.w && longer.y == left.y && stays, "{d:?}: {left:?} {longer:?}");
        }
        // Beside it on a display lying down; over its ends on one stood up, once there's no room.
        assert_eq!(plan(HD).beside(HD, [230.0, 70.0, 260.0])[0].y, plan(HD).at.y);
        assert!(plan(ends).beside(ends, [230.0, 70.0, 260.0])[0].y < plan(ends).at.y);
        // Nothing to say, no glass.
        assert_eq!(plan(HD).beside(HD, [0.0, 70.0, 0.0])[0].w, 0.0);
        // The one past the right one takes its place when it has nothing to say, and the right one's where it is without the other.
        let [[_, right, _], [_, none, far], [_, alone, _]] = [[90.0, 70.0, 260.0], [90.0, 0.0, 260.0], [90.0, 70.0, 0.0]].map(|w| plan(HD).beside(HD, w));
        assert!(none.w == 0.0 && far.x == right.x && alone == right, "{right:?} {far:?} {alone:?}");
    }

    #[test]
    fn a_click_finds_the_control_it_lands_on_and_nothing_off_the_bar() {
        for d in [HD, Rect { x: -2560.0, y: 0.0, w: 2560.0, h: 1440.0 }] {
            let p = plan(d);
            for (i, (c, r)) in p.controls.iter().enumerate() {
                assert_eq!(p.control(r.middle()), Some(i), "{c:?}");
                assert_eq!(p.find(*c).map(|f| f.0), Some(i));
                // Its edges: the first pixel in is it, the one past its right isn't.
                assert_eq!(p.control((r.x, r.y)), Some(i));
                assert_ne!(p.control((r.x + r.w, r.y + 1.0)), Some(i));
            }
            // On the bar between controls (a divider), on it but nothing to press; above it and below it, not on it.
            let div = p.dividers[0].middle();
            assert!(p.on(div) && p.control(div).is_none());
            let (mx, _) = p.at.middle();
            for y in [p.at.y - 1.0, p.at.y + p.at.h, d.y + d.h * 0.5] {
                assert!(!p.on((mx, y)) && p.control((mx, y)).is_none(), "{y}");
            }
            assert!(!p.on((p.at.x - 1.0, p.at.middle().1)) && !p.on((p.at.x + p.at.w, p.at.middle().1)));
        }
    }
}
