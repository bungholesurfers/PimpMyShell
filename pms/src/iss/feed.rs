//! Number One's feed, in the Media Pimper's card (crate::feed): the channel at the feed's 640 by 480, in step with the set's.
//!
//! - **The main program** is the set's scene (look.rs's `Scene`: the tank, the skater's moment, what's live, the channel's
//!   graphics), as the set last drew it, drawn again at the feed's size: the skater's park in 3D with his HUD (skate/), and over it
//!   the graphics package polished (glow.rs: a space agency's channel of the 2000s, its glass in Arial). The graphics (the HUD, the
//!   LIVE box, the lower thirds, the credit, the bug) are kept inside title safe, as a broadcast's were, and the park and the sky
//!   behind them go out to the edges. While somebody's there to see him move (the scene's `skate.live`), the skater moves on the
//!   card's own clock, a picture each sixtieth, between the set's steps and never more than one ahead of them, and what drifts on
//!   the package (glow.rs: the glass's light, the bottom line's ticker) with him; still, on the set's clock, which the set gives
//!   it four times a second while its card's up (`DRIFT_MS`).
//! - **What PTV plays** (its bumps, its shows, its ad breaks, the alarm and WE'LL BE RIGHT BACK ahead of them) is a twin of what
//!   the set plays: made from the same recipe (`Recipe`: what's played, how it was as it started, what it interrupted), and played
//!   to the same moment, the set's milliseconds into it. A twin draws whatever size it's given, as the set's own does, so it draws
//!   the feed's. It's made with the set's, from the same moment, whether or not the card's up yet: what's dealt by the clock, and
//!   an ad break asked for by hand (its turn kept, `Recipe::dealt`), is the same in both.
//!
//! - **Side by side** (PEE-BY-PEE, the card's own: a set plays its bumps whole, as it always has): while a bump plays, the main
//!   program isn't left. Its picture zooms out to a small box at the top right and goes on live there, the skater on the card's
//!   own clock, while the bump plays in a big box beside it; when it's over, the box zooms back out to the whole screen. As sports
//!   broadcasts of the 2000s kept their race on through the ads. Only once the feed's seen the main program: a card opened in the
//!   middle of a bump has it whole.
//!
//! Its 3D is drawn at the feed's full detail (twice the 640 by 480 each way, halved), on the feeds' thread: by the graphics card
//! where it can be (gpu.rs), by solid.rs where it can't. A moment the feed's too late for is never drawn, a frame dropped rather
//! than a frame behind, so the card shows fewer of a bump's 15 a second when they cost more than that, and the set's never held
//! up.
//!
//! Its 2D is drawn for the feed's size (fine.rs), by the same code as the set's, at the same moment: smooth letters, the graphics
//! package (the bug, the bands, the LIVE box, YOU ARE WATCHING, the credits) at its own size inside title safe, the bug's blocks
//! rounded; and what depends on the set's size in time (YOU ARE WATCHING's crawl) as the set has it, so a word, a wipe or a cut is
//! on both at once.

use std::sync::{Arc, Mutex};

use super::{Alarm, Alert, Bump, Due, Glitch, Now, Playing, RightBack, SHOWS, look, rated, right_back_lines, show, tank_of};
use crate::feed::{Rect, SCREEN_H, SCREEN_W, safe};
use crate::tv::Canvas;

/// Where the main program's graphics go.
pub(super) const TITLE: Rect = safe::title(SCREEN_W, SCREEN_H);

/// What a bump that's playing was made of, for its twin: what it is, how it was as it started, the alarm ahead of it if it's the
/// tank's news, and what it interrupted; and the twin of what's played (without what it came in over, which is the feed's to draw),
/// if it was made with the set's.
pub(crate) struct Recipe {
    pub(super) due: Due,
    pub(super) now: Now,
    pub(super) alert: Option<Alert>,
    pub(super) front: Front,
    pub(super) twin: Mutex<Option<Box<dyn Bump>>>,
    /// An ad break's day and turn, as the set's was dealt (ads.rs `pod`): a break asked for by hand is dealt from a count the run
    /// keeps, which a twin mustn't count again.
    pub(super) dealt: Option<(i64, i64)>,
}

/// What a bump came in over: nothing (a set just tuned in), the main program's last picture with the tape's tracking torn over it,
/// or that frozen under WE'LL BE RIGHT BACK.
pub(crate) enum Front {
    Nothing,
    Glitch(look::Scene),
    RightBack(look::Scene),
}

impl Recipe {
    /// The bump, made again: as the set's was, at whatever size it's drawn.
    #[cfg(test)]
    pub(super) fn build(&self) -> Option<Box<dyn Bump>> {
        self.played().map(|bump| self.fronted(bump))
    }

    /// What's played, made again as the set's was: what of it depends on when it's made (a show's dealt by the clock) is the
    /// same made at the same moment, so the set makes it while its card's up.
    pub(super) fn played(&self) -> Option<Box<dyn Bump>> {
        let bump: Box<dyn Bump> = match (self.due, self.dealt) {
            (Due::Bump(kind), _) => Box::new(Playing::new(kind, tank_of(&self.now))),
            (Due::Show(i), Some(dealt)) if SHOWS.get(i).is_some_and(|s| s.name == super::BREAK) => super::ads::pod_again(&self.now, dealt),
            (Due::Show(i), _) => SHOWS.get(i).and_then(|s| show(s.name, &self.now).map(|b| rated(s.name, b)))?,
        };
        Some(match self.alert {
            Some(alert) => Box::new(Alarm { words: alert.words(), ms: 0, drawn: None, then: bump }),
            None => bump,
        })
    }

    /// `bump`, coming in over what the set's came in over, drawn at the feed's size.
    fn fronted(&self, bump: Box<dyn Bump>) -> Box<dyn Bump> {
        match &self.front {
            Front::Nothing => bump,
            Front::RightBack(scene) => {
                let scene = scene.clone();
                RightBack::drawn(
                    Box::new(move |w, h| {
                        let mut px = vec![0u8; w * h * 4];
                        let mut c = Canvas { w, h, px: &mut px };
                        // A picture of the main program frozen: its bug in it, as it was (badge.rs).
                        super::badge::unheld(|| look::draw_within(&mut c, &scene, (TITLE.x, TITLE.y, TITLE.w, TITLE.h)));
                        look::right_back(&mut c, &right_back_lines());
                        px
                    }),
                    bump,
                )
            }
            Front::Glitch(scene) => {
                let mut still = vec![0u8; SCREEN_W * SCREEN_H * 4];
                super::badge::unheld(|| look::draw_within(&mut Canvas { w: SCREEN_W, h: SCREEN_H, px: &mut still }, scene, (TITLE.x, TITLE.y, TITLE.w, TITLE.h)));
                Box::new(Glitch { still, ms: 0, drawn: None, then: bump })
            }
        }
    }
}

/// What the set's showing on Number One at a moment: its main program's scene, and when it gave it on its clock (ms, a step of the
/// card's `DRIFT_MS`) for what drifts on the card between its pictures (glow.rs); or the bump it's playing (the `serial`th it's
/// started), how far into it it is (ms), and how big the set draws it.
#[derive(Clone)]
pub(crate) enum Moment {
    Main(Box<look::Scene>, i64),
    Bump { serial: u64, recipe: Arc<Recipe>, ms: i64, set: (usize, usize) },
}

impl PartialEq for Moment {
    fn eq(&self, other: &Moment) -> bool {
        match (self, other) {
            (Moment::Main(a, at), Moment::Main(b, bt)) => a == b && at == bt,
            (Moment::Bump { serial: a, ms: at, set: sa, .. }, Moment::Bump { serial: b, ms: bt, set: sb, .. }) => a == b && at == bt && sa == sb,
            (Moment::Main(..), Moment::Bump { .. }) | (Moment::Bump { .. }, Moment::Main(..)) => false,
        }
    }
}

impl std::fmt::Debug for Moment {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Moment::Main(_, at) => write!(f, "Main at {at}"),
            Moment::Bump { serial, recipe, ms, .. } => write!(f, "Bump {serial} ({}) at {ms} ms", recipe.due.name()),
        }
    }
}

/// How often what drifts on the card's graphics package moves while the main program's on (glow.rs: the LIVE dot's glow, the
/// light along the glass): four times a second, which slow drifts need no more than.
pub(crate) const DRIFT_MS: i64 = 250;

/// The card's clock for what drifts on it, from the set's (ms since 1970): seconds into the hour, which every drift turns over in.
fn drift_clock(ms: i64) -> f32 {
    ms.rem_euclid(3_600_000) as f32 / 1000.0
}

/// Number One's feed, on the feeds' thread: its screen, the scene it last drew and when, the twin of the bump that's playing (which
/// of the set's it is, and how far it's been played), and the graphics card its 3D's drawn on; and PTV's bug laid over the screen.
pub(crate) struct Feeder {
    px: Vec<u8>,
    /// The main program's scene it last drew, the set's clock then, and the card's own (the skater moves on it between the set's
    /// steps).
    shown: Option<(look::Scene, i64, i64)>,
    twin: Option<(u64, i64, Box<dyn Bump>)>,
    gpu: Option<Box<super::gpu::Renderer>>,
    bug: Option<Laid>,
    /// The last picture of the bump that's ended (BGRA), which PTV's bands push the main program in over (mograph.rs); and the
    /// step of theirs last seen, and when on the card's clock, so they move on between the set's steps.
    left: Vec<u8>,
    wiped: Option<(u8, i64)>,
    /// The main program's scene last drawn, and the set's clock then: kept through a bump, for its live box beside it (`Side`).
    live: Option<(look::Scene, i64)>,
    side: Side,
}

/// Side by side (PEE-BY-PEE): the bump's picture and the main program's (BGRA, the screen's size), which of the card's moments the
/// main program's is of; when on the card's clock the bump began (its zoom out) or ended (the zoom back in); and the frame they're
/// laid in, drawn once for the tank's words it shows.
#[derive(Default)]
struct Side {
    bump: Vec<u8>,
    main: Vec<u8>,
    main_at: Option<i64>,
    out_from: Option<i64>,
    back_from: Option<i64>,
    /// Whether the screen's been laid whole since the zoom out ended: after that, a picture of the main program alone goes in its
    /// box, and the rest of the screen's left as it is.
    settled: bool,
    frame: Vec<u8>,
    framed: Option<String>,
}

/// How long the main program takes to zoom out to its box, and back (ms).
const ZOOM_MS: i64 = 700;
/// Where the bump's box is: three quarters of action safe across (less the live box's), 4:3, from its left.
const BREAK_BOX: (i64, i64, i64, i64) = (32, 40, 424, 318);
/// Where the main program's live box is: beside it, at the top, out to action safe's right.
const LIVE_BOX: (i64, i64, i64, i64) = (468, 40, 140, 105);
/// PTV's colors for the frame: the tank's yellow, its amber, and the night behind.
const PEE: [u8; 3] = [0xF6, 0xD2, 0x2E];
const AMBER: [u8; 3] = [0xC4, 0x78, 0x12];
const NIGHT_TOP: [u8; 3] = [0x14, 0x1E, 0x3A];
const NIGHT_FOOT: [u8; 3] = [0x06, 0x09, 0x16];

/// The card's clock (ms since 1970), now.
fn card_now() -> i64 {
    super::When::now().now_ms as i64
}

/// Smoothly from 0 to 1 as `u` goes from 0 to 1.
fn eased(u: f32) -> f32 {
    let u = u.clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

/// The main program's box `u` of the way from the whole screen (0) to its live box (1).
fn live_rect(u: f32) -> (f32, f32, f32, f32) {
    let (x, y, w, h) = LIVE_BOX;
    let at = |a: f32, b: i64| a + (b as f32 - a) * u;
    (at(0.0, x), at(0.0, y), at(SCREEN_W as f32, w), at(SCREEN_H as f32, h))
}

/// A BGRA screen, for fine.rs's letters.
struct Bgra<'a>(&'a mut [u8]);

impl super::fine::Surface for Bgra<'_> {
    fn size(&self) -> (i64, i64) {
        (SCREEN_W as i64, SCREEN_H as i64)
    }
    fn get(&self, x: i64, y: i64) -> [u8; 3] {
        let i = (y as usize * SCREEN_W + x as usize) * 4;
        [self.0[i + 2], self.0[i + 1], self.0[i]]
    }
    fn put(&mut self, x: i64, y: i64, c: [u8; 3]) {
        let i = (y as usize * SCREEN_W + x as usize) * 4;
        self.0[i] = c[2];
        self.0[i + 1] = c[1];
        self.0[i + 2] = c[0];
        self.0[i + 3] = 255;
    }
}

/// `c` over the box (`x`, `y`, `w`, `h`) of a BGRA screen, clipped to it.
fn fill(px: &mut [u8], (x, y, w, h): (i64, i64, i64, i64), c: [u8; 3]) {
    let (x0, y0) = (x.clamp(0, SCREEN_W as i64) as usize, y.clamp(0, SCREEN_H as i64) as usize);
    let (x1, y1) = ((x + w).clamp(0, SCREEN_W as i64) as usize, (y + h).clamp(0, SCREEN_H as i64) as usize);
    for row in y0..y1 {
        for p in px[(row * SCREEN_W + x0) * 4..(row * SCREEN_W + x1) * 4].as_chunks_mut::<4>().0 {
            p.copy_from_slice(&[c[2], c[1], c[0], 255]);
        }
    }
}

/// `from` (a BGRA screen) made as big as the box `to` (in pixels, any part of it off the screen left out) and put there: each
/// pixel the mean of those of `from` it covers.
fn scaled_into(px: &mut [u8], from: &[u8], to: (f32, f32, f32, f32)) {
    let (tx, ty, tw, th) = to;
    if tw < 1.0 || th < 1.0 {
        return;
    }
    let (x0, y0) = (tx.round().max(0.0) as usize, ty.round().max(0.0) as usize);
    let (x1, y1) = (((tx + tw).round() as usize).min(SCREEN_W), ((ty + th).round() as usize).min(SCREEN_H));
    if x1 <= x0 || y1 <= y0 {
        return;
    }
    let (sx, sy) = (SCREEN_W as f32 / tw, SCREEN_H as f32 / th);
    let span = |d: usize, start: f32, k: f32, most: usize| {
        let a = (((d as f32 + 0.5 - start) - 0.5) * k).floor().max(0.0) as usize;
        let b = ((((d as f32 + 0.5 - start) + 0.5) * k).floor() as usize).clamp(a + 1, most);
        (a.min(most - 1), b)
    };
    let cols: Vec<(usize, usize)> = (x0..x1).map(|x| span(x, tx, sx, SCREEN_W)).collect();
    for y in y0..y1 {
        let (ra, rb) = span(y, ty, sy, SCREEN_H);
        let out = &mut px[(y * SCREEN_W + x0) * 4..(y * SCREEN_W + x1) * 4];
        for (p, &(ca, cb)) in out.as_chunks_mut::<4>().0.iter_mut().zip(&cols) {
            let mut sum = [0u32; 3];
            for r in ra..rb {
                for q in from[(r * SCREEN_W + ca) * 4..(r * SCREEN_W + cb) * 4].as_chunks::<4>().0 {
                    sum[0] += u32::from(q[0]);
                    sum[1] += u32::from(q[1]);
                    sum[2] += u32::from(q[2]);
                }
            }
            let n = ((rb - ra) * (cb - ca)) as u32;
            p.copy_from_slice(&[(sum[0] / n) as u8, (sum[1] / n) as u8, (sum[2] / n) as u8, 255]);
        }
    }
}

/// PEE-BY-PEE's frame (BGRA): the night behind, a glow of the tank's yellow from the corner, the bump's box's border and the live
/// box's tag, where it's from and the tank's number (`tank`, as the HUD says it), and its name and promise along the foot. Its words
/// in title safe.
fn side_frame(tank: &str) -> Vec<u8> {
    use crate::lang::pimper as t;
    let mut px = vec![0u8; SCREEN_W * SCREEN_H * 4];
    for y in 0..SCREEN_H {
        let v = y as f32 / (SCREEN_H - 1) as f32;
        for x in 0..SCREEN_W {
            // A faint glow of the tank's yellow from the bottom right.
            let (dx, dy) = ((SCREEN_W - x) as f32 / SCREEN_W as f32, (SCREEN_H - y) as f32 / SCREEN_H as f32);
            let glow = (1.0 - (dx * dx + dy * dy).sqrt()).max(0.0).powi(2) * 0.22;
            let c: [u8; 3] = std::array::from_fn(|k| {
                let night = f32::from(NIGHT_TOP[k]) + (f32::from(NIGHT_FOOT[k]) - f32::from(NIGHT_TOP[k])) * v;
                (night + (f32::from(AMBER[k]) - night) * glow).round() as u8
            });
            let i = (y * SCREEN_W + x) * 4;
            px[i..i + 4].copy_from_slice(&[c[2], c[1], c[0], 255]);
        }
    }
    let (bx, by, bw, bh) = BREAK_BOX;
    fill(&mut px, (bx - 2, by - 2, bw + 4, bh + 4), [0xC8, 0xCC, 0xD8]);
    let (lx, ly, lw, lh) = LIVE_BOX;
    fill(&mut px, (lx - 2, ly - 2, lw + 4, lh + 4), PEE);
    let safe = TITLE;
    let right = (safe.x + safe.w) as i64;
    let mut s = Bgra(&mut px);
    use super::fine::{WHOLE, set_in, text, width};
    // Under the live box: LIVE on a red tag, where it's from, the tank.
    let d = 3;
    let tag = t::PTV_SIDE_LIVE.t();
    let tag_w = set_in(&super::glow::LABEL, || width(tag, d));
    let (tx, ty) = (lx, ly + lh + 10);
    fill(s.0, (tx, ty, tag_w + 12, 5 * d + 8), [0xD0, 0x18, 0x20]);
    set_in(&super::glow::LABEL, || text(&mut s, tag, (tx + 6, ty + 4), d, [255, 255, 255], None, WHOLE));
    let room = right - lx;
    let fit = |words: &str, most: i64| set_in(&super::glow::LABEL, || (1..=most).rev().find(|d| width(words, *d) <= room).unwrap_or(1));
    let place = t::PTV_SIDE_WHERE.t();
    let dp = fit(place, 2);
    set_in(&super::glow::LABEL, || text(&mut s, place, (lx, ty + 5 * d + 16), dp, [0xE8, 0xEC, 0xF4], None, WHOLE));
    let tank = t::PTV_SIDE_TANK.with(&[("tank", &tank)]);
    let dt = fit(&tank, 5);
    set_in(&super::fine::NUMBER, || text(&mut s, &tank, (lx, ty + 5 * d + 16 + 5 * dp + 12), dt, PEE, Some(NIGHT_FOOT), WHOLE));
    // Along the foot: its name, big, in the tank's yellow; and what it promises.
    let foot = by + bh + 16;
    let name = t::PTV_SIDE_NAME.t();
    let left = safe.x as i64;
    let dn = 5;
    set_in(&super::fine::NUMBER, || text(&mut s, name, (left, foot), dn, PEE, Some(NIGHT_FOOT), WHOLE));
    let after = left + set_in(&super::fine::NUMBER, || width(name, dn)) + 14;
    let promise = t::PTV_SIDE_PROMISE.t();
    let room = (right - 90 - after).max(40);
    let dw = set_in(&super::glow::LABEL, || (1..=3).rev().find(|d| width(promise, *d) <= room).unwrap_or(1));
    set_in(&super::glow::LABEL, || text(&mut s, promise, (after, foot + 5 * (dn - dw)), dw, [0xE8, 0xEC, 0xF4], None, WHOLE));
    px
}

/// PTV's bug as it's laid over the screen (badge.rs): what the picture asked for, the box it's laid in, what's under it there (BGRA,
/// row by row), and how much of its color it was laid with.
struct Laid {
    asked: super::badge::Asked,
    rect: Rect,
    under: Vec<u8>,
    amount: f32,
}

thread_local! {
    /// The bug the main program's polished graphics package asked for when it was last drawn, and what of the scene that was drawn
    /// from: glow.rs keeps the package on the thread, and lays it again without drawing it while that's the same.
    static MAIN_BUG: std::cell::RefCell<Option<(Package, super::badge::Asked)>> = const { std::cell::RefCell::new(None) };
}

/// What of the main program's scene its polished graphics package is drawn from (glow.rs's `PackageKey`): while it's the same, the
/// package is laid from what glow.rs kept, and the bug it asked for then (`MAIN_BUG`) is the one it has.
type Package = ((Option<&'static str>, look::Stats, Option<look::OnAir>, Option<Vec<String>>, Option<look::Card>, Option<u8>), (look::Bug, bool, bool, Option<u8>, i32));

fn package(s: &look::Scene) -> Package {
    ((s.bar, s.stats.clone(), s.onair.clone(), s.credit.clone(), s.lower.clone(), s.call), (s.bug, s.crossed, s.lost, s.pass, (s.level * 1000.0).round() as i32))
}

impl Default for Feeder {
    fn default() -> Self {
        Feeder::new()
    }
}

impl Drop for Feeder {
    /// What the polished main program keeps on the thread goes with the feed (glow.rs).
    fn drop(&mut self) {
        super::glow::forget();
        super::news::forget();
        super::badge::forget();
        super::skate::forget();
    }
}

impl Feeder {
    pub fn new() -> Feeder {
        let mut px = vec![0u8; SCREEN_W * SCREEN_H * 4];
        px.as_chunks_mut::<4>().0.iter_mut().for_each(|p| p[3] = 255);
        // Its shaders begun on, while whatever it draws first doesn't need them yet.
        let mut gpu = Some(Box::new(super::gpu::renderer()));
        super::gpu::drawing_with(&mut gpu, || ());
        Feeder { px, shown: None, twin: None, gpu, bug: None, left: Vec::new(), wiped: None, live: None, side: Side::default() }
    }

    /// Its graphics card ready to draw, for a test or a bench: whether it is.
    #[cfg(test)]
    pub fn warm(&mut self) -> bool {
        self.gpu.as_mut().is_some_and(|g| g.warm())
    }

    /// How much of the graphics card's memory it holds, for a bench.
    #[cfg(test)]
    pub fn gpu_memory(&self) -> usize {
        self.gpu.as_ref().map_or(0, |g| g.memory())
    }

    /// The screen as it was last drawn, BGRA.
    pub fn pixels(&self) -> &[u8] {
        &self.px
    }

    /// The screen at `m`, if it's another picture, or PTV's bug's color has moved on since it was laid: what changed, all of it, or
    /// the bug's box. Its graphics drawn for its size, in step with the set's (fine.rs); the bug laid over it once it's drawn
    /// (badge.rs), what's under it kept, so that a picture that's only the bug's color moving on lays it again there and nowhere
    /// else, as the whole picture drawn then would be.
    pub fn draw(&mut self, m: &Moment) -> Option<Rect> {
        let set = match m {
            Moment::Main(..) => None,
            Moment::Bump { set, .. } => Some(*set),
        };
        // The screen as the channel drew it, without the bug.
        let was = self.bug.take();
        if let Some(b) = &was {
            put_rows(&mut self.px, b.rect, &b.under);
        }
        let (drew, asked) = super::badge::held(|| super::fine::drawing(set, || self.draw_fine(m)));
        // A new picture has the bug it asked for, if it asked; the main program's, its package laid from what glow.rs kept, the one it
        // asked for when that was drawn; a picture that's as it was keeps the one it had.
        let asked = match (drew.is_some(), asked, m) {
            (true, Some(a), Moment::Main(scene, _)) => {
                MAIN_BUG.set(Some((package(scene), a)));
                Some(a)
            }
            (true, None, Moment::Main(scene, _)) => MAIN_BUG.with_borrow(|b| b.as_ref().filter(|(k, _)| *k == package(scene)).map(|(_, a)| *a)),
            (true, asked, _) => asked,
            (false, ..) => was.as_ref().map(|b| b.asked),
        };
        if let Some(a) = asked
            && let Some(rect) = super::badge::rect(&a, (SCREEN_W, SCREEN_H))
        {
            let under = rows_of(&self.px, rect);
            let (_, amount) = super::badge::lay(&mut Canvas { w: SCREEN_W, h: SCREEN_H, px: &mut self.px }, &a);
            self.bug = Some(Laid { asked: a, rect, under, amount });
        }
        if drew.is_some() {
            return drew;
        }
        // Only the bug's moved on, if anything has: where it was and where it is.
        match (&was, &self.bug) {
            (Some(a), Some(b)) if a.asked == b.asked && a.rect == b.rect && a.amount == b.amount => None,
            (Some(a), Some(b)) => Some(union(a.rect, b.rect)),
            (Some(a), None) => Some(a.rect),
            (None, Some(b)) => Some(b.rect),
            (None, None) => None,
        }
    }

    /// Whether PTV's bug's color has moved on since it was laid (badge.rs): while it has, the screen's to be drawn again at each of
    /// the card's ticks, its moment the same as the last if the set's said no other (`draw`, which then lays the bug again in its
    /// box and says that's what changed). Asked by the origin's thread that draws it (feed/thread.rs's `Feeders::moving`), on which
    /// the bug's color and its kept pictures are (badge.rs's thread-locals).
    pub fn fading(&self) -> bool {
        // And while the main program's live, the skater's moving: his picture's drawn again at each tick too, for the card's own
        // moment (`draw_fine`).
        self.bug.as_ref().is_some_and(|b| b.amount != super::badge::amount())
            || self.shown.as_ref().is_some_and(|(s, ..)| s.skate.live && s.slide.is_none())
            // And side by side: the main program's box zooming, or going on live beside the bump.
            || self.side.back_from.is_some()
            || self.side.out_from.is_some() && (!self.side.settled || self.live.as_ref().is_some_and(|(s, _)| s.skate.live && s.slide.is_none()))
    }

    /// The card's moment for the main program `scene`: while he's moving, the card's own clock, to the sixtieth: the skater's
    /// picture is of that moment, between the set's steps (skate/); still, the set's own. Where the processor draws him (no graphics
    /// card: a picture's a fifth of a second's work in ten, with his plate), to the fifteenth, a set's own rate in a move: full
    /// detail, fewer pictures, as a bump has there, and the feeds' thread left time for the other channels'.
    fn card_ms(gpu: &mut Option<Box<super::gpu::Renderer>>, scene: &look::Scene) -> i64 {
        if scene.skate.live && scene.slide.is_none() {
            let now = card_now();
            let ticks = if super::gpu::drawing_with(gpu, super::gpu::wanted) { 60 } else { 15 };
            now - now.rem_euclid(1000) + (now.rem_euclid(1000) * ticks / 1000) * 1000 / ticks
        } else {
            scene.skate.ms
        }
    }

    /// The main program's picture of `scene` (the set's clock `at`, the card's `card`) on `px`: his park in 3D on the graphics card,
    /// where it can be; the package polished over it, what drifts on that on the card's own clock while he's moving, a picture each
    /// sixtieth (glow.rs), else on the set's.
    fn paint_main(gpu: &mut Option<Box<super::gpu::Renderer>>, px: &mut [u8], scene: &look::Scene, at: i64, card: i64) {
        let drift = drift_clock(if scene.skate.live && scene.slide.is_none() { card } else { at });
        super::gpu::drawing_with(gpu, || super::skate::on_the_card(card, || super::glow::at(drift, || look::draw_within(&mut Canvas { w: SCREEN_W, h: SCREEN_H, px }, scene, (TITLE.x, TITLE.y, TITLE.w, TITLE.h)))));
    }

    /// Side by side, on the screen: the frame (drawn again only when the tank's words change), the bump's last picture in its box,
    /// and the main program's in its own, `u` of the way from the whole screen to it; or (`all` not, the screen as it was laid, and
    /// the main program's box where it stays) only the main program's: what's changed.
    fn lay_side(&mut self, tank: &str, u: f32, all: bool) -> Rect {
        let framed = self.side.framed.as_deref() == Some(tank);
        if !framed {
            self.side.frame = side_frame(tank);
            self.side.framed = Some(tank.to_string());
        }
        if !all && framed && u >= 1.0 && self.side.main.len() == self.px.len() {
            let (x, y, w, h) = LIVE_BOX;
            scaled_into(&mut self.px, &self.side.main, (x as f32, y as f32, w as f32, h as f32));
            return Rect::new(x as usize, y as usize, w as usize, h as usize);
        }
        self.px.copy_from_slice(&self.side.frame);
        if self.side.bump.len() == self.px.len() {
            let (x, y, w, h) = BREAK_BOX;
            scaled_into(&mut self.px, &self.side.bump, (x as f32, y as f32, w as f32, h as f32));
        }
        if self.side.main.len() == self.px.len() {
            let r = live_rect(eased(u));
            if u > 0.0 {
                fill(&mut self.px, (r.0.round() as i64 - 2, r.1.round() as i64 - 2, r.2.round() as i64 + 4, r.3.round() as i64 + 4), PEE);
            }
            scaled_into(&mut self.px, &self.side.main, r);
        }
        Rect::new(0, 0, SCREEN_W, SCREEN_H)
    }

    fn draw_fine(&mut self, m: &Moment) -> Option<Rect> {
        let whole = Rect::new(0, 0, SCREEN_W, SCREEN_H);
        match m {
            Moment::Main(scene, at) => {
                // Back from a bump: side by side, the main program's box zooms back out to the whole screen; else the bump's last
                // picture, for PTV's bands to push the main program in over.
                if self.twin.take().is_some() {
                    if self.side.out_from.take().is_some() {
                        self.side.back_from = Some(card_now());
                        self.left = Vec::new();
                    } else {
                        self.left.clone_from(&self.px);
                    }
                }
                let card = Self::card_ms(&mut self.gpu, scene);
                if let Some(from) = self.side.back_from {
                    let u = (card_now() - from) as f32 / ZOOM_MS as f32;
                    if u < 1.0 {
                        let main = &mut self.side.main;
                        if main.len() != self.px.len() {
                            *main = vec![0u8; self.px.len()];
                        }
                        // Its bug's asked for as the whole screen's is, and laid there (`draw`), where it'll stay.
                        Self::paint_main(&mut self.gpu, main, scene, *at, card);
                        self.lay_side(&scene.words, 1.0 - u, true);
                        self.shown = None;
                        return Some(whole);
                    }
                    self.side.back_from = None;
                    self.side.main_at = None;
                    self.shown = None;
                }
                if self.shown.as_ref().is_some_and(|(s, t, c)| s == &**scene && t == at && *c == card) {
                    return None;
                }
                Self::paint_main(&mut self.gpu, &mut self.px, scene, *at, card);
                // PTV's bands, at the set's step and on between its steps on the card's own clock.
                match scene.wipe.filter(|_| self.left.len() == self.px.len()) {
                    Some(step) => {
                        let more = match self.wiped {
                            Some((s, from)) if s == step => (card - from) as f32 / super::mograph::STEP_MS as f32,
                            _ => {
                                self.wiped = Some((step, card));
                                0.0
                            }
                        };
                        super::mograph::push(&mut Canvas { w: SCREEN_W, h: SCREEN_H, px: &mut self.px }, &self.left, super::mograph::push_at(step, more), super::mograph::LIGHT);
                    }
                    None => {
                        self.wiped = None;
                        self.left = Vec::new();
                    }
                }
                self.shown = Some(((**scene).clone(), *at, card));
                Some(whole)
            }
            Moment::Bump { serial, recipe, ms, .. } => {
                // The main program as it last was, for its live box beside the bump, its captions off: what UP NEXT said is on now.
                if let Some((scene, at, _)) = self.shown.take() {
                    self.live = Some((scene.uncaptioned(), at));
                }
                // Another bump, or the same played again from its start: its twin, the set's own if it made one, or one made now.
                let new = self.twin.as_ref().is_none_or(|(s, at, _)| s != serial || at > ms);
                if new {
                    if self.live.is_some() {
                        // Side by side: the main program zooms out to its box as the bump begins (and if it's already there, after
                        // the bump before, stays).
                        if self.side.out_from.is_none() {
                            self.side.out_from = Some(card_now());
                            self.side.settled = false;
                        }
                        self.side.back_from = None;
                    } else {
                        // What the polished main program kept goes till it's back (glow.rs).
                        super::glow::rest();
                    }
                    let made = recipe.twin.lock().ok().and_then(|mut t| t.take());
                    self.twin = Some((*serial, 0, recipe.fronted(made.or_else(|| recipe.played())?)));
                }
                let (_, at, twin) = self.twin.as_mut()?;
                let step = ms - *at;
                *at = *ms;
                // Its graphics in title safe, as the main program's are; its 3D on the graphics card, where it can be. Side by side,
                // on a picture of its own, for its box.
                let side = self.side.out_from.zip(self.live.as_ref());
                let Some((from, (scene, live_at))) = side else {
                    let px = &mut self.px;
                    let drew = super::gpu::drawing_with(&mut self.gpu, || super::bumps::graphics_within(80, || twin.frame(step, &mut Canvas { w: SCREEN_W, h: SCREEN_H, px })));
                    return (drew == Some(true)).then_some(whole);
                };
                if self.side.bump.len() != self.px.len() {
                    self.side.bump.clone_from(&self.px);
                }
                // Asked again for the same moment of it (as the live box goes on), it's as it was.
                let px = &mut self.side.bump;
                let drew = if step == 0 && !new { None } else { super::gpu::drawing_with(&mut self.gpu, || super::bumps::graphics_within(80, || twin.frame(step, &mut Canvas { w: SCREEN_W, h: SCREEN_H, px }))) };
                // The main program, live: while somebody's there to see him, the skater at the card's clock (the game goes on,
                // and his score with it), the set's own graphics as they were; its bug left out: the screen's is the bump's.
                let card = Self::card_ms(&mut self.gpu, scene);
                let moved = self.side.main_at != Some(card) || self.side.main.len() != self.px.len();
                if moved {
                    if self.side.main.len() != self.px.len() {
                        self.side.main = vec![0u8; self.px.len()];
                    }
                    let mut now = scene.clone();
                    if now.skate.live && now.slide.is_none() {
                        now.skate.on_to(card);
                    }
                    let main = &mut self.side.main;
                    let _ = super::fine::drawing(None, || super::badge::held(|| Self::paint_main(&mut self.gpu, main, &now, *live_at, card)));
                    self.side.main_at = Some(card);
                }
                let u = (card_now() - from) as f32 / ZOOM_MS as f32;
                let all = drew == Some(true) || !self.side.settled;
                if !(all || moved) {
                    return None;
                }
                let tank = scene.words.clone();
                let laid = self.lay_side(&tank, u.min(1.0), all);
                self.side.settled |= u >= 1.0;
                Some(laid)
            }
        }
    }
}

/// The part `r` of a BGRA screen, row by row.
fn rows_of(px: &[u8], r: Rect) -> Vec<u8> {
    (r.y..r.bottom()).flat_map(|y| px[(y * SCREEN_W + r.x) * 4..(y * SCREEN_W + r.right()) * 4].iter().copied()).collect()
}

/// `rows` (as `rows_of` takes them) put back in `r` of a BGRA screen.
fn put_rows(px: &mut [u8], r: Rect, rows: &[u8]) {
    for (j, y) in (r.y..r.bottom()).enumerate() {
        px[(y * SCREEN_W + r.x) * 4..(y * SCREEN_W + r.right()) * 4].copy_from_slice(&rows[j * r.w * 4..(j + 1) * r.w * 4]);
    }
}

/// The box round both.
fn union(a: Rect, b: Rect) -> Rect {
    let (x, y) = (a.x.min(b.x), a.y.min(b.y));
    Rect::new(x, y, a.right().max(b.right()) - x, a.bottom().max(b.bottom()) - y)
}

/// What the card says is on at `m`: the main program, or what PTV calls what's playing (UP NEXT's name for it).
pub(crate) fn about(m: &Moment) -> String {
    match m {
        Moment::Main(..) => crate::feed::about(crate::lang::pimper::CLIP_ISS.t()),
        Moment::Bump { recipe, .. } => crate::feed::about(&super::full_name(recipe.due.title())),
    }
}

/// For the feeds' bench (feed/thread.rs): a bump and two shows, and a recipe for one.
#[cfg(test)]
pub(crate) fn tests_dues() -> Vec<Due> {
    let show = |name: &str| Due::Show(SHOWS.iter().position(|s| s.name == name).unwrap_or(0));
    vec![Due::Bump(super::bumps::Kind::ALL[0]), Due::Bump(super::bumps::Kind::ALL[5]), show("news"), show("throne")]
}

#[cfg(test)]
pub(crate) fn tests_recipe(due: Due, now: &Now) -> Recipe {
    Recipe { due, now: now.clone(), alert: None, front: Front::Nothing, twin: Mutex::new(None), dealt: None }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A bump's twin, played to the set's moments however far apart they come, draws what the set's own draws at the same size.
    #[test]
    fn a_twin_played_to_the_sets_moments_draws_what_the_set_does() {
        let now = Now { online: true, ..Now::default() };
        for due in [Due::Bump(super::super::bumps::Kind::ALL[0]), Due::Show(SHOWS.iter().position(|s| s.name == "news").unwrap())] {
            let recipe = Arc::new(Recipe { due, now: now.clone(), alert: Some(Alert::Went), front: Front::Nothing, twin: Mutex::new(None), dealt: None });
            let (w, h) = (96, 72);
            let mut set = recipe.build().unwrap();
            let mut px = vec![0u8; w * h * 4];
            let mut twin = recipe.build().unwrap();
            let mut tw = vec![0u8; w * h * 4];
            let (mut ms, mut twin_ms) = (0i64, 0i64);
            for step in 0..90 {
                set.frame(16, &mut Canvas { w, h, px: &mut px });
                ms += 16;
                // The feed's moments come when they come: every third or fifth of the set's.
                if step % 3 == 0 || step % 5 == 0 {
                    twin.frame(ms - twin_ms, &mut Canvas { w, h, px: &mut tw });
                    twin_ms = ms;
                    assert!(px == tw, "{} at {ms} ms", due.name());
                }
            }
        }
    }

    /// An ad break asked for by hand is dealt from the run's own count: its twin is the same break, the same two ads, not the next.
    #[test]
    fn a_break_asked_for_by_hand_has_the_same_ads_in_its_twin() {
        let now = Now { online: true, ..Now::default() };
        let i = SHOWS.iter().position(|s| s.name == super::super::BREAK).unwrap();
        let mut set = super::super::ads::pod(&now);
        let recipe = Recipe { due: Due::Show(i), now: now.clone(), alert: None, front: Front::Nothing, twin: Mutex::new(None), dealt: super::super::ads::last_dealt() };
        // Another break asked for meanwhile counts on, as it would.
        let _ = super::super::ads::pod(&now);
        let mut twin = recipe.build().unwrap();
        let (w, h) = (96, 72);
        let (mut a, mut b) = (vec![0u8; w * h * 4], vec![0u8; w * h * 4]);
        for step in 0..400 {
            set.frame(50, &mut Canvas { w, h, px: &mut a });
            twin.frame(50, &mut Canvas { w, h, px: &mut b });
            assert!(a == b, "at {} ms", step * 50);
        }
    }

    /// For looking at: PTV's bumps, a show and a break as the card has them, at moments into each, through the broadcast signal,
    /// each raster written to `PMS_PREVIEW_OUT` (720 by 480, BGRA) as `ptv-<name>-<ms>.bgra`.
    #[test]
    #[ignore = "writes pictures somewhere to look at"]
    fn ptv_as_the_card_has_it() {
        let Some(out) = std::env::var_os("PMS_PREVIEW_OUT").map(std::path::PathBuf::from) else { return };
        let now = Now { online: true, ..Now::default() };
        let show = |name: &str| Due::Show(SHOWS.iter().position(|s| s.name == name).unwrap());
        let homage = super::super::bumps::Kind::ALL.iter().copied().find(|k| k.is_homage()).unwrap();
        for (due, moments) in [(Due::Bump(super::super::bumps::Kind::ALL[0]), vec![2500]), (Due::Bump(homage), vec![1500, 99_000]), (show("news"), vec![9000, 30_000]), (show(super::super::BREAK), vec![4000])] {
            let recipe = Arc::new(tests_recipe(due, &now));
            let mut f = Feeder::new();
            for ms in moments {
                // A homage's credit comes after its last frame: played on to it, as the set would be.
                let ms = if ms > 60_000 { super::super::up(due_frames(due) * 1000, super::super::bumps::FPS as u64) as i64 + 2000 } else { ms };
                f.draw(&Moment::Bump { serial: 1, recipe: recipe.clone(), ms, set: (85, 48) });
                let mut s = crate::feed::signal::Signal::new();
                s.encode(f.pixels(), &[Rect::new(0, 0, SCREEN_W, SCREEN_H)]);
                std::fs::write(out.join(format!("ptv-{}-{ms}.bgra", due.name())), s.raster()).unwrap();
            }
        }
    }

    /// What a bump draws at each of `moments` (ms into it, in order), `w` by `h`: as the set draws it, or (`fine`) as the feed does,
    /// its graphics in title safe and drawn for its size, in step with a set `fine` big. BGRA.
    fn played(mut b: Box<dyn Bump>, (w, h): (usize, usize), moments: &[i64], fine: Option<(usize, usize)>) -> Vec<Vec<u8>> {
        let mut px = vec![0u8; w * h * 4];
        let mut at = 0;
        let mut out = Vec::new();
        let frame = |b: &mut Box<dyn Bump>, step: i64, px: &mut Vec<u8>| {
            let mut c = Canvas { w, h, px };
            match fine {
                Some(set) => super::super::fine::drawing(Some(set), || super::super::bumps::graphics_within(80, || b.frame(step, &mut c))),
                None => b.frame(step, &mut c),
            }
        };
        frame(&mut b, 0, &mut px);
        for ms in moments {
            if *ms > at {
                frame(&mut b, ms - at, &mut px);
                at = *ms;
            }
            out.push(px.clone());
        }
        out
    }

    /// A BGRA picture as the card shows it: through the broadcast signal, and back to square pixels, 640 by 480. RGB.
    fn as_card(px: &[u8]) -> Vec<[u8; 3]> {
        let mut s = crate::feed::signal::Signal::new();
        s.encode(px, &[Rect::new(0, 0, SCREEN_W, SCREEN_H)]);
        let r = s.raster();
        let (rw, rh) = (crate::feed::FEED_W, crate::feed::FEED_H);
        let mut out = Vec::with_capacity(SCREEN_W * SCREEN_H);
        for y in 0..SCREEN_H.min(rh) {
            for x in 0..SCREEN_W {
                // Linear across, 720 to 640.
                let fx = (x as f32 + 0.5) * rw as f32 / SCREEN_W as f32 - 0.5;
                let (x0, k) = (fx.floor().max(0.0) as usize, fx - fx.floor());
                let x1 = (x0 + 1).min(rw - 1);
                let at = |x: usize, c: usize| f32::from(r[(y * rw + x) * 4 + c]);
                out.push([2, 1, 0].map(|c| (at(x0, c) * (1.0 - k) + at(x1, c) * k).round() as u8));
            }
        }
        out
    }

    fn rgb(px: &[u8]) -> Vec<[u8; 3]> {
        px.chunks(4).map(|p| [p[2], p[1], p[0]]).collect()
    }

    /// A picture `w` wide, a part of it (`x`, `y`, `cw`, `ch`), `k` times as big (nearest), or `1/-k` as big (averaged).
    fn part(px: &[[u8; 3]], w: usize, (x, y, cw, ch): (usize, usize, usize, usize), k: i32) -> (Vec<[u8; 3]>, usize, usize) {
        let at = |i: usize, j: usize| px[(y + j) * w + x + i];
        if k >= 1 {
            let k = k as usize;
            let out = (0..ch * k).flat_map(|j| (0..cw * k).map(move |i| (i, j))).map(|(i, j)| at(i / k, j / k)).collect();
            (out, cw * k, ch * k)
        } else {
            let k = (-k) as usize;
            let (ow, oh) = (cw * 2 / (k * 2).max(1), ch * 2 / (k * 2).max(1));
            let out = (0..oh)
                .flat_map(|j| (0..ow).map(move |i| (i, j)))
                .map(|(i, j)| {
                    let mut sum = [0u32; 3];
                    for (a, b) in (0..k).flat_map(|a| (0..k).map(move |b| (a, b))) {
                        let p = at(i * k + a, j * k + b);
                        (0..3).for_each(|c| sum[c] += u32::from(p[c]));
                    }
                    sum.map(|v| (v / (k * k) as u32) as u8)
                })
                .collect();
            (out, ow, oh)
        }
    }

    /// Pictures one under another, each in the middle, on dark grey, into a PNG.
    fn stack(path: &std::path::Path, parts: &[(Vec<[u8; 3]>, usize, usize)]) {
        let gap = 6;
        let w = parts.iter().map(|p| p.1).max().unwrap_or(1) + 2 * gap;
        let h = parts.iter().map(|p| p.2 + gap).sum::<usize>() + gap;
        let mut out = vec![30u8; w * h * 3];
        let mut y0 = gap;
        for (px, pw, ph) in parts {
            let x0 = (w - pw) / 2;
            for y in 0..*ph {
                for x in 0..*pw {
                    let at = ((y0 + y) * w + x0 + x) * 3;
                    out[at..at + 3].copy_from_slice(&px[y * pw + x]);
                }
            }
            y0 += ph + gap;
        }
        let file = std::fs::File::create(path).unwrap();
        let mut e = png::Encoder::new(file, w as u32, h as u32);
        e.set_color(png::ColorType::Rgb);
        e.write_header().unwrap().write_image_data(&out).unwrap();
    }

    /// For looking at: PTV's graphics on a set (170 by 96, twice as big) over the same moment in the card (through the broadcast
    /// signal, half as big, then a part of it as it is), into `PMS_PREVIEW_OUT`: `ptv-hires-<name>.png`. With
    /// `PMS_PTV_SURVEY`, a sheet of each show's moments instead (`survey-<name>.png`), a picture every `PMS_PTV_SURVEY` ms.
    #[test]
    #[ignore = "writes pictures somewhere to look at"]
    fn ptv_hires_previews() {
        use super::super::{ads, crib, throne};
        let Some(out) = std::env::var_os("PMS_PREVIEW_OUT").map(std::path::PathBuf::from) else { return };
        let now = Now { online: true, reading: None, ..Now::default() };
        let set = (170, 96);
        type Make = Box<dyn Fn() -> Box<dyn Bump>>;
        let show_of = |name: &'static str| -> Make {
            let now = now.clone();
            Box::new(move || show(name, &now).unwrap())
        };
        let mut makes: Vec<(String, Make)> = vec![("news".into(), show_of("news")), ("unflushed".into(), show_of("unflushed")), ("metal".into(), show_of("metal"))];
        for kind in super::super::bumps::Kind::ALL {
            makes.push((kind.name().into(), Box::new(move || Box::new(Playing::new(kind, 0.4)))));
        }
        for i in 0..3 {
            let (a, b) = (now.clone(), now.clone());
            makes.push((format!("crib{i}"), Box::new(move || crib::every_episode(&a).remove(i))));
            makes.push((format!("throne{i}"), Box::new(move || throne::every_episode(&b).remove(i))));
        }
        for ad in &ads::ADS {
            let now = now.clone();
            makes.push((ad.name.into(), Box::new(move || (ad.play)(&ads::Spot::of(&now)))));
        }
        {
            let now = now.clone();
            makes.push(("alarm".into(), Box::new(move || Box::new(super::super::Alarm { words: Alert::Went.words(), ms: 0, drawn: None, then: show("news", &now).unwrap() }))));
        }
        let only = std::env::var("PMS_PTV_ONLY").unwrap_or_default();
        if let Some(every) = std::env::var("PMS_PTV_SURVEY").ok().and_then(|s| s.parse::<i64>().ok()) {
            for (name, make) in makes.iter().filter(|(n, _)| only.is_empty() || only.split(',').any(|o| o == n)) {
                let moments: Vec<i64> = (0..40).map(|i| i * every).collect();
                let thumbs: Vec<_> = played(make(), (SCREEN_W, SCREEN_H), &moments, Some(set)).iter().map(|px| part(&rgb(px), SCREEN_W, (0, 0, SCREEN_W, SCREEN_H), -4)).collect();
                // Five across.
                let (tw, th) = (thumbs[0].1, thumbs[0].2);
                let rows: Vec<(Vec<[u8; 3]>, usize, usize)> = thumbs
                    .chunks(5)
                    .map(|row| {
                        let w = 5 * (tw + 2);
                        let mut px = vec![[0u8; 3]; w * th];
                        for (k, (t, ..)) in row.iter().enumerate() {
                            for y in 0..th {
                                for x in 0..tw {
                                    px[y * w + k * (tw + 2) + x] = t[y * tw + x];
                                }
                            }
                        }
                        (px, w, th)
                    })
                    .collect();
                stack(&out.join(format!("survey-{name}.png")), &rows);
            }
            return;
        }
        // The moments: what, how far in, and the part of the card to look at as it is (x, y, w, h).
        let moments = [
            ("news", "news", 6000, (40, 300, 480, 150)),
            ("news-watching", "news", 9000, (80, 0, 480, 110)),
            ("news-sting", "news", 1000, (80, 60, 480, 330)),
            ("bump-tag-credit", "homage-showroom", 11_700, (0, 30, 480, 400)),
            ("bump-countdown", "ident-liftoff", 600, (160, 0, 480, 200)),
            ("show-lower-third", "unflushed", 16_000, (0, 310, 480, 150)),
            ("show-crawl", "crib0", 11_000, (0, 40, 480, 400)),
            ("show-title", "throne0", 1500, (80, 30, 480, 400)),
            ("ad-words", "sal", 3000, (80, 40, 480, 120)),
            ("ad-card", "law", 6000, (80, 120, 480, 240)),
            ("ad-ball", "psychic", 3000, (80, 100, 480, 340)),
            ("alarm", "alarm", 600, (80, 160, 480, 160)),
        ];
        for (file, name, ms, crop) in moments.into_iter().filter(|m| only.is_empty() || only.split(',').any(|o| o == m.0)) {
            let Some((_, make)) = makes.iter().find(|(n, _)| n == name) else { continue };
            let small = rgb(&played(make(), set, &[ms], None)[0]);
            let big = as_card(&played(make(), (SCREEN_W, SCREEN_H), &[ms], Some(set))[0]);
            stack(&out.join(format!("ptv-hires-{file}.png")), &[part(&small, set.0, (0, 0, set.0, set.1), 2), part(&big, SCREEN_W, (0, 0, SCREEN_W, SCREEN_H), -2), part(&big, SCREEN_W, crop, 1)]);
        }
        // The main program: the LIVE box, UP NEXT with the bug in its tab, the number; a video's credit; the bug's moves; and WE'LL BE
        // RIGHT BACK over it, frozen.
        use crate::lang::ptv as p;
        let base = look::Scene { level: 57.0, words: "57%".into(), onair: Some(look::OnAir { words: p::LIVE.t().into(), tone: look::Tone::Live, dot: true }), ..look::Scene::default() };
        let mains = [
            ("main", look::Scene { lower: Some(look::Card { kicker: Some(p::UP_NEXT.t().into()), line: p::SHOW_NEWS.t().into(), bug: true }), call: Some(look::CALL_FRAMES - 1), ..base.clone() }, (0, 0, 480, 480)),
            ("main-call", look::Scene { lower: Some(look::Card { kicker: Some(p::UP_NEXT.t().into()), line: p::SHOW_NEWS.t().into(), bug: true }), call: Some(3), ..base.clone() }, (0, 330, 480, 120)),
            ("main-credit", look::Scene { credit: Some(vec!["DIRE STRAINS".into(), "PEE FOR NOTHING".into(), "PTV".into()]), ..base.clone() }, (0, 0, 480, 480)),
        ];
        for (file, scene, crop) in mains.into_iter().filter(|m| only.is_empty() || only.split(',').any(|o| o == m.0)) {
            let small = rgb(&look::tests::drawn(&scene, set.0, set.1));
            let mut f = Feeder::new();
            f.draw(&Moment::Main(Box::new(scene), 0));
            let big = as_card(f.pixels());
            stack(&out.join(format!("ptv-hires-{file}.png")), &[part(&small, set.0, (0, 0, set.0, set.1), 2), part(&big, SCREEN_W, (0, 0, SCREEN_W, SCREEN_H), -2), part(&big, SCREEN_W, crop, 1)]);
        }
        // The bug, at rest and in some of its moves: on the set, three times as big, over the card's, as it is; four a row.
        if only.is_empty() || only.split(',').any(|o| o == "bug") {
            let bug = |b: look::Bug, crossed: bool| look::Scene { bug: b, crossed, onair: None, ..base.clone() };
            let moves = [
                bug(look::Bug::default(), false),
                bug(look::Bug { mv: Some((look::Move::Shine, 3)), ..look::Bug::default() }, false),
                bug(look::Bug { mv: Some((look::Move::Flip, 3)), ..look::Bug::default() }, false),
                bug(look::Bug { mv: Some((look::Move::Fill, 6)), ..look::Bug::default() }, false),
                bug(look::Bug { mv: Some((look::Move::Skins, 3)), ..look::Bug::default() }, true),
                bug(look::Bug { mv: Some((look::Move::Hop, 3)), ..look::Bug::default() }, false),
                bug(look::Bug { season: Some(look::Season::Santa), rise: Some(4), ..look::Bug::default() }, false),
                bug(look::Bug { mv: Some((look::Move::WalkOff, 5)), ..look::Bug::default() }, true),
            ];
            let mut rows = Vec::new();
            for four in moves.chunks(4) {
                let (sets, cards): (Vec<_>, Vec<_>) = four
                    .iter()
                    .map(|scene| {
                        let small = rgb(&look::tests::drawn(scene, set.0, set.1));
                        let mut f = Feeder::new();
                        f.draw(&Moment::Main(Box::new(scene.clone()), 0));
                        (part(&small, set.0, (18, 72, 38, 24), 3), part(&rgb(f.pixels()), SCREEN_W, (62, 360, 114, 72), 1))
                    })
                    .unzip();
                for line in [sets, cards] {
                    let (w, h) = (line.iter().map(|p| p.1 + 4).sum::<usize>(), line.iter().map(|p| p.2).max().unwrap_or(0));
                    let mut px = vec![[30u8; 3]; w * h];
                    let mut x0 = 0;
                    for (p, pw, ph) in &line {
                        for y in 0..*ph {
                            px[y * w + x0..y * w + x0 + pw].copy_from_slice(&p[y * pw..(y + 1) * pw]);
                        }
                        x0 += pw + 4;
                    }
                    rows.push((px, w, h));
                }
            }
            stack(&out.join("ptv-hires-bug.png"), &rows);
        }
        if only.is_empty() || only.split(',').any(|o| o == "right-back") {
            let scene = look::Scene { words: String::new(), ..base };
            let mut small = vec![0u8; set.0 * set.1 * 4];
            look::draw(&mut Canvas { w: set.0, h: set.1, px: &mut small }, &scene);
            look::right_back(&mut Canvas { w: set.0, h: set.1, px: &mut small }, &right_back_lines());
            let recipe = Recipe { due: Due::Bump(super::super::bumps::Kind::ALL[0]), now: now.clone(), alert: None, front: Front::RightBack(scene), twin: Mutex::new(None), dealt: None };
            let mut f = Feeder::new();
            f.draw(&Moment::Bump { serial: 1, recipe: Arc::new(recipe), ms: 500, set });
            let big = as_card(f.pixels());
            stack(&out.join("ptv-hires-right-back.png"), &[part(&rgb(&small), set.0, (0, 0, set.0, set.1), 2), part(&big, SCREEN_W, (0, 0, SCREEN_W, SCREEN_H), -2), part(&big, SCREEN_W, (40, 20, 480, 300), 1)]);
        }
    }

    /// For looking at: the tank's number and its meter where another picture shows them (news.rs's `tank_picture`), with the tank
    /// at a few levels: the box over the PJ's shoulder and Madame P's crystal ball, each as the smallest set has it (64 by 48, four
    /// times as big), a set at 200% (170 by 96, twice as big) and the card (half as big), into `PMS_PREVIEW_OUT` as
    /// `ptv-tank-<what>-<level>.png`.
    #[test]
    #[ignore = "writes pictures somewhere to look at"]
    fn ptv_tank_previews() {
        let Some(out) = std::env::var_os("PMS_PREVIEW_OUT").map(std::path::PathBuf::from) else { return };
        for level in [7.0f32, 57.0, 94.0, 100.0] {
            let reading = super::super::Reading { urine: Some(level), processor: Some(32), waste: Some(81.0), drinking: Some(67.0), signal: Some(true), ..Default::default() };
            let now = Now { online: true, reading: Some(reading), ..Now::default() };
            let psychic = super::super::ads::ADS.iter().find(|a| a.name == "psychic").unwrap();
            type Make<'a> = Box<dyn Fn() -> Box<dyn Bump> + 'a>;
            let makes: [(&str, Make<'_>, i64); 2] = [("news", Box::new(|| show("news", &now).unwrap()), 6000), ("ball", Box::new(|| (psychic.play)(&super::super::ads::Spot::of(&now))), 3000)];
            for (name, make, ms) in &makes {
                let set = |(w, h): (usize, usize), k: i32| part(&rgb(&played(make(), (w, h), &[*ms], None)[0]), w, (0, 0, w, h), k);
                let card = as_card(&played(make(), (SCREEN_W, SCREEN_H), &[*ms], Some((170, 96)))[0]);
                stack(&out.join(format!("ptv-tank-{name}-{level}.png")), &[set((64, 48), 4), set((170, 96), 2), part(&card, SCREEN_W, (0, 0, SCREEN_W, SCREEN_H), -2)]);
            }
        }
    }

    /// For looking at: the main program, into `PMS_PREVIEW_OUT`. `ptv-main-<state>.png`: a set (85 by 48, four times as big) over
    /// the card at the same moment (through the broadcast signal, half as big) and its bottom line as it is. `ptv-main-cards.png`:
    /// WE'LL BE RIGHT BACK over it frozen, and the rating. (The skater's own previews are skate/'s.)
    #[test]
    #[ignore = "writes pictures somewhere to look at"]
    fn ptv_main_previews() {
        use crate::lang::ptv as p;
        use look::{Card, Flush, OnAir, Scene, Span, Stats, Tone, Trend};
        let Some(out) = std::env::var_os("PMS_PREVIEW_OUT").map(std::path::PathBuf::from) else { return };
        let only = std::env::var("PMS_PTV_ONLY").unwrap_or_default();
        let wanted = |name: &str| only.is_empty() || only.split(',').any(|o| o == name);
        let stats = Stats { waste: Some(81), drink: Some(67), processor: Some((super::super::DISTILLING, Span::Hours(5))), signal: Some(true), flush: Some(Flush::Ago(Span::Hours(3))), miles: None, clock: Some(16 * 60 + 40), spot: None };
        let live = OnAir { words: p::LIVE.t().into(), tone: Tone::Live, dot: true };
        let base = Scene { level: 57.0, words: "57%".into(), bubbles: true, trend: Some(Trend::Up), onair: Some(live), stats: stats.clone(), ..Scene::default() };
        let set = (85, 48);
        let card_of = |scene: &Scene| {
            let mut f = Feeder::new();
            f.draw(&Moment::Main(Box::new(scene.clone()), 0));
            as_card(f.pixels())
        };
        let states = [
            ("readouts", Scene { lower: Some(Card { kicker: None, line: p::WASTE.with(&[("level", &81)]), bug: false }), stats: Stats { spot: Some(look::Stat::Waste), ..stats.clone() }, ..base.clone() }),
            ("up-next", Scene { lower: Some(Card { kicker: Some(p::UP_NEXT.t().into()), line: p::SHOW_NEWS.t().into(), bug: true }), call: Some(look::CALL_FRAMES - 1), ..base.clone() }),
            ("draining", Scene { level: 23.0, words: "23%".into(), trend: Some(Trend::Down), lower: Some(Card { kicker: None, line: p::EMPTY.with(&[("time", &"19:05")]), bug: false }), stats: Stats { flush: Some(Flush::Empty(19 * 60 + 5)), spot: Some(look::Stat::Flush), ..stats.clone() }, ..base.clone() }),
            ("lost", Scene { lost: true, bubbles: false, trend: None, onair: Some(OnAir { words: p::LOS.t().into(), tone: Tone::Lost, dot: false }), aside: look::Aside(Some(p::LOS_FOR.with(&[("time", &"2:10")]))), stats: Stats { signal: Some(false), processor: Some((32, Span::Minutes(40))), ..stats.clone() }, ..base.clone() }),
        ];
        for (name, scene) in states.iter().filter(|(n, _)| wanted(n)) {
            let small = rgb(&look::tests::drawn(scene, set.0, set.1));
            let big = card_of(scene);
            stack(&out.join(format!("ptv-main-{name}.png")), &[part(&small, set.0, (0, 0, set.0, set.1), 4), part(&big, SCREEN_W, (0, 0, SCREEN_W, SCREEN_H), -2), part(&big, SCREEN_W, (0, 330, 480, 120), 1)]);
        }
        // The cards set in Windows' faces on the card (fine.rs): WE'LL BE RIGHT BACK over the main program frozen, and the rating.
        if wanted("cards") {
            let frozen = Scene { words: String::new(), ..base.clone() };
            let rated = [p::RATED_1.t(), p::RATED_2.t(), p::RATED_3.t()];
            let mut small = look::tests::drawn(&frozen, set.0, set.1);
            look::right_back(&mut Canvas { w: set.0, h: set.1, px: &mut small }, &right_back_lines());
            let mut slate = vec![0u8; set.0 * set.1 * 4];
            look::slate(&mut Canvas { w: set.0, h: set.1, px: &mut slate }, &rated);
            let mut big = vec![0u8; SCREEN_W * SCREEN_H * 4];
            let mut card = vec![0u8; SCREEN_W * SCREEN_H * 4];
            super::super::fine::drawing(Some(set), || {
                let mut c = Canvas { w: SCREEN_W, h: SCREEN_H, px: &mut big };
                look::draw_within(&mut c, &frozen, (TITLE.x, TITLE.y, TITLE.w, TITLE.h));
                look::right_back(&mut c, &right_back_lines());
                super::super::bumps::graphics_within(80, || look::slate(&mut Canvas { w: SCREEN_W, h: SCREEN_H, px: &mut card }, &rated));
            });
            let two = |a: (Vec<[u8; 3]>, usize, usize), b: (Vec<[u8; 3]>, usize, usize)| {
                let (w, h) = (a.1 + b.1 + 4, a.2.max(b.2));
                let mut px = vec![[30u8; 3]; w * h];
                for y in 0..h {
                    if y < a.2 {
                        px[y * w..y * w + a.1].copy_from_slice(&a.0[y * a.1..(y + 1) * a.1]);
                    }
                    if y < b.2 {
                        px[y * w + a.1 + 4..y * w + a.1 + 4 + b.1].copy_from_slice(&b.0[y * b.1..(y + 1) * b.1]);
                    }
                }
                (px, w, h)
            };
            let sets = two(part(&rgb(&small), set.0, (0, 0, set.0, set.1), 2), part(&rgb(&slate), set.0, (0, 0, set.0, set.1), 2));
            let cards = two(part(&as_card(&big), SCREEN_W, (0, 0, SCREEN_W, SCREEN_H), -3), part(&as_card(&card), SCREEN_W, (0, 0, SCREEN_W, SCREEN_H), -3));
            stack(&out.join("ptv-main-cards.png"), &[sets, cards]);
        }
    }

    /// For checking that the sets' pictures haven't changed: a hash of every picture of each group (the main program in its states,
    /// every bump, show and ad at moments into it), at the sets' sizes, one line a group, into `PMS_SET_HASHES` (a file). Compared
    /// before and after a change to the feed's drawing.
    #[test]
    #[ignore = "writes a file to compare"]
    fn set_pictures_hashed() {
        use super::super::{ads, crib, throne};
        use crate::lang::ptv as p;
        use look::{Card, Flush, OnAir, Scene, Span, Stats, Tone, Trend};
        let Some(out) = std::env::var_os("PMS_SET_HASHES").map(std::path::PathBuf::from) else { return };
        // `PMS_SET_HASHES_AT` (seconds since 1970): the clocks pinned to then, as the news deals by the hour and the half hour, so a
        // run now is compared with one made then.
        if let Some(at) = std::env::var("PMS_SET_HASHES_AT").ok().and_then(|s| s.parse::<i64>().ok()) {
            let here = at + super::super::news::offset();
            let when = super::super::When { day: here.div_euclid(86_400), hour: here.rem_euclid(86_400) / 3600, second: here.rem_euclid(3600), often: 2, seen: false, back: (0, 0), now_ms: at as u64 * 1000 };
            super::super::TEST_NOW.with(|t| t.set(Some(when)));
            super::super::TEST_UNIX.with(|t| t.set(Some(at)));
        }
        let hash = |px: &[u8]| px.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3));
        let sizes = [(85, 48), (170, 96), (64, 48), (128, 96), (113, 64)];
        let mut lines = Vec::new();
        let stats = Stats { waste: Some(81), drink: Some(67), processor: Some((super::super::DISTILLING, Span::Hours(5))), signal: Some(true), flush: Some(Flush::Ago(Span::Hours(3))), miles: None, clock: Some(16 * 60 + 40), spot: None };
        let live = OnAir { words: p::LIVE.t().into(), tone: Tone::Live, dot: true };
        let base = Scene { level: 57.0, words: "57%".into(), bubbles: true, trend: Some(Trend::Up), onair: Some(live), stats, ..Scene::default() };
        let mut scenes = vec![
            base.clone(),
            Scene { lower: Some(Card { kicker: Some(p::UP_NEXT.t().into()), line: p::SHOW_NEWS.t().into(), bug: true }), call: Some(look::CALL_FRAMES - 1), ..base.clone() },
            Scene { lost: true, onair: Some(OnAir { words: p::LOS.t().into(), tone: Tone::Lost, dot: false }), ..base.clone() },
            Scene { full: true, level: 93.0, words: "93%".into(), crossed: true, ..base.clone() },
            Scene { small: Some(p::FLAG_FLUSH.t().into()), level: 4.0, words: "4%".into(), ..base.clone() },
            Scene { fill: look::Fill::Water, words: "67%".into(), level: 67.0, ..base.clone() },
            Scene { bar: Some(p::SEE_SETTINGS.t()), words: p::OFF.t().into(), ..Scene::default() },
            Scene { credit: Some(vec!["DIRE STRAINS".into(), "PEE FOR NOTHING".into()]), ..base.clone() },
            Scene { slide: Some(["TECHNICAL".into(), "DIFFICULTIES".into()]), ..base.clone() },
            Scene { ufo: Some(8), pass: Some(12), drop: Some(2), ..base.clone() },
        ];
        for k in 0..4u8 {
            scenes.push(Scene { bug: look::Bug { mv: Some((look::Move::Flip, k)), ..look::Bug::default() }, ..base.clone() });
            scenes.push(Scene { call: Some(k), lower: Some(Card { kicker: Some(p::UP_NEXT.t().into()), line: p::SHOW_NEWS.t().into(), bug: true }), ..base.clone() });
            // The skater, a quarter of a minute apart.
            scenes.push(Scene { skate: super::super::skate::Moment { ms: i64::from(k) * 15_000, ..Default::default() }, ..base.clone() });
        }
        for size in sizes {
            let h = scenes.iter().fold(0u64, |all, s| all.rotate_left(5) ^ hash(&look::tests::drawn(s, size.0, size.1)));
            lines.push(format!("main {}x{}: {h:016x}", size.0, size.1));
        }
        let now = Now { online: true, ..Now::default() };
        type Make = Box<dyn Fn() -> Box<dyn Bump>>;
        let mut makes: Vec<(String, Make)> = Vec::new();
        for kind in super::super::bumps::Kind::ALL {
            makes.push((kind.name().into(), Box::new(move || Box::new(Playing::new(kind, 0.4)))));
        }
        for s in SHOWS.iter().filter(|s| s.name != super::super::BREAK) {
            let now = now.clone();
            makes.push((s.name.into(), Box::new(move || show(s.name, &now).unwrap())));
        }
        for i in 0..3 {
            let (a, b) = (now.clone(), now.clone());
            makes.push((format!("crib{i}"), Box::new(move || crib::every_episode(&a).remove(i))));
            makes.push((format!("throne{i}"), Box::new(move || throne::every_episode(&b).remove(i))));
        }
        for ad in &ads::ADS {
            let now = now.clone();
            makes.push((ad.name.into(), Box::new(move || (ad.play)(&ads::Spot::of(&now)))));
        }
        for (name, make) in &makes {
            for size in [(85, 48), (170, 96)] {
                let moments: Vec<i64> = (0..60).map(|i| i * 500).collect();
                let h = played(make(), size, &moments, None).iter().fold(0u64, |all, px| all.rotate_left(5) ^ hash(px));
                lines.push(format!("{name} {}x{}: {h:016x}", size.0, size.1));
            }
        }
        std::fs::write(out, lines.join("\n") + "\n").unwrap();
    }

    /// A picture `w` wide, a part of it (`x`, `y`, `cw`, `ch`), made `ow` wide, each pixel the average of what it covers.
    fn scaled(px: &[[u8; 3]], w: usize, (x, y, cw, ch): (usize, usize, usize, usize), ow: usize) -> (Vec<[u8; 3]>, usize, usize) {
        let k = cw as f32 / ow as f32;
        let oh = (ch as f32 / k).round() as usize;
        let mut out = Vec::with_capacity(ow * oh);
        for j in 0..oh {
            for i in 0..ow {
                let (x0, y0) = (x as f32 + i as f32 * k, y as f32 + j as f32 * k);
                let mut sum = [0f32; 3];
                let mut n = 0f32;
                for yy in y0.floor() as usize..((y0 + k).ceil() as usize).min(y + ch) {
                    for xx in x0.floor() as usize..((x0 + k).ceil() as usize).min(x + cw) {
                        let wx = ((xx + 1) as f32).min(x0 + k) - (xx as f32).max(x0);
                        let wy = ((yy + 1) as f32).min(y0 + k) - (yy as f32).max(y0);
                        let a = wx.max(0.0) * wy.max(0.0);
                        let c = px[yy * w + xx];
                        (0..3).for_each(|n| sum[n] += f32::from(c[n]) * a);
                        n += a;
                    }
                }
                out.push(sum.map(|v| (v / n.max(1e-6)).round() as u8));
            }
        }
        (out, ow, oh)
    }

    /// For looking at: PTV's moments on the card that had letters in dots or crude pixels, through the broadcast signal, each 480
    /// wide over a part of it as it is, into `PMS_PREVIEW_OUT`: `ptv-quality-<moment>-<PMS_PTV_TAG>.png` (before, after). The main
    /// program as it was is drawn unpolished (glow.rs's `unpolished`), with `PMS_PTV_TAG=before`.
    #[test]
    #[ignore = "writes pictures somewhere to look at"]
    fn ptv_quality_previews() {
        use super::super::ads;
        use crate::lang::ptv as p;
        use look::{Card, Flush, OnAir, Scene, Span, Stats, Tone, Trend};
        let Some(out) = std::env::var_os("PMS_PREVIEW_OUT").map(std::path::PathBuf::from) else { return };
        let tag = std::env::var("PMS_PTV_TAG").unwrap_or_else(|_| "after".into());
        let before = tag == "before";
        let only = std::env::var("PMS_PTV_ONLY").unwrap_or_default();
        let wanted = |name: &str| only.is_empty() || only.split(',').any(|o| o == name);
        let now = Now { online: true, reading: None, ..Now::default() };
        let set = (170, 96);
        // A bump's moment as the card has it: its graphics in title safe, drawn for its size.
        let bump = |make: &dyn Fn() -> Box<dyn Bump>, ms: i64| as_card(&played(make(), (SCREEN_W, SCREEN_H), &[ms], Some(set))[0]);
        let ad = |name: &str| {
            let now = now.clone();
            let ad = ads::ADS.iter().find(|a| a.name == name).unwrap();
            move || (ad.play)(&ads::Spot::of(&now))
        };
        type Make = Box<dyn Fn() -> Box<dyn Bump>>;
        type Crop = (usize, usize, usize, usize);
        let shows: [(&str, Make, i64, Crop); 3] = [
            ("news-weather", { let now = now.clone(); Box::new(move || super::super::news::weather_news(&now).0) }, super::super::news::weather_news(&now).1 + 600, (0, 40, 480, 300)),
            ("dont-go-lid", Box::new(ad("dont-go")), 7600, (80, 120, 480, 300)),
            ("sal-price", Box::new(ad("sal")), 3600, (100, 60, 480, 300)),
        ];
        for (name, make, ms, crop) in shows.iter().filter(|s| wanted(s.0)) {
            let card = if before { super::super::glow::unpolished(|| bump(make.as_ref(), *ms)) } else { bump(make.as_ref(), *ms) };
            stack(&out.join(format!("ptv-quality-{name}-{tag}.png")), &[scaled(&card, SCREEN_W, (0, 0, SCREEN_W, SCREEN_H), 480), part(&card, SCREEN_W, *crop, 1)]);
        }
        // The main program, and the bug's flip.
        let stats = Stats { waste: Some(81), drink: Some(67), processor: Some((super::super::DISTILLING, Span::Hours(5))), signal: Some(true), flush: Some(Flush::Ago(Span::Hours(3))), miles: None, clock: Some(16 * 60 + 40), spot: None };
        let live = OnAir { words: p::LIVE.t().into(), tone: Tone::Live, dot: true };
        let base = Scene { level: 57.0, words: "57%".into(), bubbles: true, trend: Some(Trend::Up), onair: Some(live), stats: stats.clone(), ..Scene::default() };
        let mains = [
            ("main", Scene { lower: Some(Card { kicker: None, line: p::WASTE.with(&[("level", &81)]), bug: false }), stats: Stats { spot: Some(look::Stat::Waste), ..stats.clone() }, ..base.clone() }, (0, 250, 480, 230)),
            ("bug-flip", Scene { bug: look::Bug { mv: Some((look::Move::Flip, 3)), ..look::Bug::default() }, ..base.clone() }, (0, 330, 300, 120)),
        ];
        for (name, scene, crop) in mains.iter().filter(|m| wanted(m.0)) {
            let mut f = Feeder::new();
            let draw = |f: &mut Feeder| f.draw(&main_at(scene, 0));
            if before { super::super::glow::unpolished(|| draw(&mut f)) } else { draw(&mut f) };
            let card = as_card(f.pixels());
            stack(&out.join(format!("ptv-quality-{name}-{tag}.png")), &[scaled(&card, SCREEN_W, (0, 0, SCREEN_W, SCREEN_H), 480), part(&card, SCREEN_W, *crop, 1)]);
        }
    }

    /// Pictures side by side, their tops level, on dark grey.
    fn side(parts: &[(Vec<[u8; 3]>, usize, usize)]) -> (Vec<[u8; 3]>, usize, usize) {
        let gap = 4;
        let (w, h) = (parts.iter().map(|p| p.1).sum::<usize>() + gap * parts.len().saturating_sub(1), parts.iter().map(|p| p.2).max().unwrap_or(0));
        let mut px = vec![[30u8; 3]; w * h];
        let mut x0 = 0;
        for (p, pw, ph) in parts {
            for y in 0..*ph {
                px[y * w + x0..y * w + x0 + pw].copy_from_slice(&p[y * pw..(y + 1) * pw]);
            }
            x0 += pw + gap;
        }
        (px, w, h)
    }

    /// For looking at: the main program polished on the card, through the broadcast signal, into `PMS_PREVIEW_OUT`. `ptv-glow-states`:
    /// filling, full, draining, the signal lost, off and the tour, 240 wide two a row. `ptv-glow-package`: the lower thirds, UP
    /// NEXT's call frame by frame, the credit and the boxes over the sky, as they are. `ptv-glow-drift`: what drifts on the package.
    /// `ptv-glow-sky`: the sky, the ISS going over, the mystery ship, and the technical difficulties slide.
    #[test]
    #[ignore = "writes pictures somewhere to look at"]
    fn ptv_glow_previews() {
        use crate::lang::ptv as p;
        use look::{Bug, Card, Fill, Flush, Move, OnAir, Scene, Span, Stat, Stats, Tone, Trend};
        let Some(out) = std::env::var_os("PMS_PREVIEW_OUT").map(std::path::PathBuf::from) else { return };
        let only = std::env::var("PMS_PTV_ONLY").unwrap_or_default();
        let wanted = |name: &str| only.is_empty() || only.split(',').any(|o| o == name);
        let stats = Stats { waste: Some(81), drink: Some(67), processor: Some((super::super::DISTILLING, Span::Hours(5))), signal: Some(true), flush: Some(Flush::Ago(Span::Hours(3))), miles: None, clock: Some(16 * 60 + 40), spot: None };
        let live = OnAir { words: p::LIVE.t().into(), tone: Tone::Live, dot: true };
        let base = Scene { level: 57.0, words: "57%".into(), bubbles: true, trend: Some(Trend::Up), onair: Some(live), stats: stats.clone(), ..Scene::default() };
        let card = |scene: &Scene| {
            let mut f = Feeder::new();
            f.draw(&main_at(scene, 0));
            as_card(f.pixels())
        };
        let lost = Scene { lost: true, bubbles: false, trend: None, onair: Some(OnAir { words: p::LOS.t().into(), tone: Tone::Lost, dot: false }), aside: look::Aside(Some(p::LOS_FOR.with(&[("time", &"2:10")]))), stats: Stats { signal: Some(false), processor: Some((32, Span::Minutes(40))), ..stats.clone() }, ..base.clone() };
        if wanted("states") {
            let states = [
                base.clone(),
                Scene { level: 92.0, words: "92%".into(), full: true, crossed: true, lower: Some(Card { kicker: None, line: p::WASTE.with(&[("level", &81)]), bug: false }), ..base.clone() },
                Scene { level: 4.0, words: "4%".into(), small: Some(p::FLAG_FLUSH.t().into()), trend: Some(Trend::Down), stats: Stats { flush: Some(Flush::Now), ..stats.clone() }, ..base.clone() },
                lost.clone(),
                Scene { words: p::OFF.t().into(), bar: Some(p::SEE_SETTINGS.t()), ..Scene::default() },
                Scene { fill: Fill::Water, level: 67.0, words: "67%".into(), small: Some(p::FLAG_DRINK.t().into()), trend: None, bubbles: false, ..base.clone() },
            ];
            let thumbs: Vec<_> = states.iter().map(|s| scaled(&card(s), SCREEN_W, (0, 0, SCREEN_W, SCREEN_H), 240)).collect();
            let rows: Vec<_> = thumbs.chunks(2).map(side).collect();
            stack(&out.join("ptv-glow-states.png"), &rows);
        }
        if wanted("package") {
            let up_next = Card { kicker: Some(p::UP_NEXT.t().into()), line: p::SHOW_NEWS.t().into(), bug: true };
            let mut parts = Vec::new();
            for f in 0..look::CALL_FRAMES {
                parts.push(part(&card(&Scene { lower: Some(up_next.clone()), call: Some(f), ..base.clone() }), SCREEN_W, (0, 300, 480, 140), 1));
            }
            parts.push(part(&card(&Scene { lower: Some(Card { kicker: None, line: p::EMPTY.with(&[("time", &"19:05")]), bug: false }), stats: Stats { flush: Some(Flush::Empty(19 * 60 + 5)), spot: Some(Stat::Flush), ..stats.clone() }, ..base.clone() }), SCREEN_W, (0, 300, 480, 140), 1));
            parts.push(part(&card(&Scene { credit: Some(vec!["DIRE STRAINS".into(), "PEE FOR NOTHING".into(), "PTV".into()]), ..base.clone() }), SCREEN_W, (0, 300, 480, 140), 1));
            let boxes: Vec<_> = [OnAir { words: p::LIVE.t().into(), tone: Tone::Live, dot: true }, OnAir { words: p::DELAY.t().into(), tone: Tone::Delay, dot: false }, OnAir { words: p::LOS.t().into(), tone: Tone::Lost, dot: false }]
                .into_iter()
                .map(|on| part(&card(&Scene { onair: Some(on), ..base.clone() }), SCREEN_W, (60, 44, 220, 44), 1))
                .collect();
            parts.push(side(&boxes[..2]));
            parts.push(boxes[2].clone());
            stack(&out.join("ptv-glow-package.png"), &parts);
        }
        if wanted("drift") {
            // What drifts on the card's package between the set's pictures: the LIVE box's dot glowing and fading, a light along the
            // glass; a minute apart, and the light half way along.
            let at = |ms: i64| {
                let mut f = Feeder::new();
                f.draw(&main_at(&Scene { lower: Some(Card { kicker: None, line: p::WASTE.with(&[("level", &81)]), bug: false }), ..base.clone() }, ms));
                as_card(f.pixels())
            };
            let frames: Vec<_> = [0, 60_000, 123_000].into_iter().map(at).collect();
            let rows: Vec<_> = frames.iter().map(|c| side(&[part(c, SCREEN_W, (480, 0, 160, 120), 1), part(c, SCREEN_W, (30, 180, 300, 120), 1)])).collect();
            let mut rows = rows;
            rows.push(part(&frames[2], SCREEN_W, (0, 340, 480, 100), 1));
            stack(&out.join("ptv-glow-drift.png"), &rows);
        }
        if wanted("sky") {
            let mut parts = vec![side(&[part(&card(&base), SCREEN_W, (500, 0, 140, 110), 1), part(&card(&Scene { pass: Some(9), ..base.clone() }), SCREEN_W, (100, 0, 320, 110), 1)])];
            parts.push(side(&[part(&card(&Scene { ufo: Some(8), ..base.clone() }), SCREEN_W, (200, 40, 240, 250), 1), part(&card(&Scene { bug: Bug { mv: Some((Move::Shine, 3)), ..Bug::default() }, ..lost.clone() }), SCREEN_W, (0, 280, 236, 200), 1)]));
            parts.push(scaled(&card(&Scene { slide: Some([p::STANDBY_1.t().into(), p::STANDBY_2.t().into()]), ..base.clone() }), SCREEN_W, (0, 0, SCREEN_W, SCREEN_H), 480));
            stack(&out.join("ptv-glow-sky.png"), &parts);
        }
    }

    /// The main program at a moment, as the set gives it to the feed.
    fn main_at(scene: &look::Scene, ms: i64) -> Moment {
        Moment::Main(Box::new(scene.clone()), ms)
    }

    /// What the main program costs the feed: the thread's own cycles a picture (`QueryThreadCycleTime`) over its states, each a
    /// picture of its own, and the process's private bytes after (with the letters' pictures it holds). Built optimized:
    /// `cargo test --release -p pms --lib -- --ignored what_the_main_program_costs_the_feed --nocapture --test-threads=1`.
    #[test]
    #[ignore = "measures"]
    fn what_the_main_program_costs_the_feed() {
        use crate::lang::ptv as p;
        use look::{Card, Flush, OnAir, Scene, Span, Stats, Tone, Trend};
        use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX};
        use windows::Win32::System::Threading::GetCurrentProcess;
        let private = || {
            let mut c = PROCESS_MEMORY_COUNTERS_EX { cb: size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32, ..Default::default() };
            let _ = unsafe { GetProcessMemoryInfo(GetCurrentProcess(), (&raw mut c).cast::<PROCESS_MEMORY_COUNTERS>(), c.cb) };
            c.PrivateUsage as f64 / 1048576.0
        };
        let stats = Stats { waste: Some(81), drink: Some(67), processor: Some((super::super::DISTILLING, Span::Hours(5))), signal: Some(true), flush: Some(Flush::Ago(Span::Hours(3))), miles: None, clock: Some(16 * 60 + 40), spot: None };
        let live = OnAir { words: p::LIVE.t().into(), tone: Tone::Live, dot: true };
        let base = Scene { level: 57.0, words: "57%".into(), bubbles: true, trend: Some(Trend::Up), onair: Some(live), stats: stats.clone(), ..Scene::default() };
        let states = [
            ("filling", base.clone()),
            ("lower third", Scene { lower: Some(Card { kicker: None, line: p::WASTE.with(&[("level", &81)]), bug: false }), stats: Stats { spot: Some(look::Stat::Waste), ..stats.clone() }, ..base.clone() }),
            ("full", Scene { full: true, level: 93.0, words: "93%".into(), crossed: true, ..base.clone() }),
            ("draining", Scene { level: 23.0, words: "23%".into(), trend: Some(Trend::Down), ..base.clone() }),
            ("lost", Scene { lost: true, bubbles: false, onair: Some(OnAir { words: p::LOS.t().into(), tone: Tone::Lost, dot: false }), ..base.clone() }),
            ("tour", Scene { fill: look::Fill::Water, level: 67.0, words: "67%".into(), small: Some(p::FLAG_DRINK.t().into()), ..base.clone() }),
        ];
        // As it was (glow.rs's `unpolished`), then polished.
        for polished in [false, true] {
            let run = || {
                let before = private();
                let mut f = Feeder::new();
                // Its letters made once first, as they are after the card's first picture.
                for (_, s) in &states {
                    f.draw(&main_at(s, 0));
                }
                let warm = private();
                let rounds = 20;
                for (name, s) in &states {
                    let other = Scene { level: s.level + 1.0, ..s.clone() };
                    let c = super::super::gpu::cycles();
                    for i in 0..rounds {
                        f.draw(&main_at(if i % 2 == 0 { s } else { &other }, i * 67));
                    }
                    println!("{:9} {name:12} {:6.2} M cycles a picture", if polished { "polished" } else { "as it was" }, (super::super::gpu::cycles() - c) as f64 / 1e6 / rounds as f64);
                    if polished {
                        // The same scene, the card's clock going on: what drifts, alone (once drawn).
                        f.draw(&main_at(s, 99_000));
                        let c = super::super::gpu::cycles();
                        for i in 0..rounds {
                            f.draw(&main_at(s, 100_000 + i * DRIFT_MS));
                        }
                        println!("{:9} {name:12} {:6.2} M cycles a picture as it drifts", "", (super::super::gpu::cycles() - c) as f64 / 1e6 / rounds as f64);
                    }
                }
                if polished {
                    println!("what's kept between pictures: {:.2} MB", super::super::glow::kept_bytes() as f64 / 1048576.0);
                    // A step's pictures: his moment alone, or a lower third alone, changing.
                    let (base, card) = (&states[0].1, &states[1].1);
                    let stepped = Scene { skate: super::super::skate::Moment { ms: 800, ..Default::default() }, ..base.clone() };
                    for (what, a, b) in [("his moment", base.clone(), stepped), ("a lower third", base.clone(), card.clone())] {
                        f.draw(&main_at(&a, 200_000));
                        let c = super::super::gpu::cycles();
                        for i in 0..rounds {
                            f.draw(&main_at(if i % 2 == 0 { &b } else { &a }, 200_000));
                        }
                        println!("{:9} {what:12} {:6.2} M cycles a picture as it changes", "", (super::super::gpu::cycles() - c) as f64 / 1e6 / rounds as f64);
                    }
                }
                println!("private bytes: {:+.2} MB with the feed made and its letters, {:+.2} MB after; its letters' pictures {:.2} MB", warm - before, private() - before, crate::feed::fonts::held() as f64 / 1048576.0);
                drop(f);
                crate::feed::sans::forget();
            };
            if polished { run() } else { super::super::glow::unpolished(run) }
        }
    }

    fn due_frames(due: Due) -> u64 {
        match due {
            Due::Bump(kind) => kind.frames() as u64,
            Due::Show(_) => 0,
        }
    }

    #[test]
    fn the_main_program_is_drawn_again_only_when_its_scene_or_its_drift_moves_or_the_cards_clock_under_a_live_skater() {
        let mut f = Feeder::new();
        let live = look::OnAir { words: "LIVE".into(), tone: look::Tone::Live, dot: true };
        // Nobody there to see him move: the skater's where the set has him, and the same moment's drawn once.
        let scene = look::Scene { words: "29%".into(), level: 29.0, onair: Some(live), ..look::Scene::default() };
        assert!(f.draw(&main_at(&scene, 0)).is_some());
        assert!(f.draw(&main_at(&scene, 0)).is_none() && !f.fading());
        let other = look::Scene { words: "30%".into(), level: 30.0, ..scene.clone() };
        assert!(f.draw(&main_at(&other, 0)).is_some());
        // A step on the set's clock: what drifts on the package has moved.
        let before = f.pixels().to_vec();
        assert!(f.draw(&main_at(&other, DRIFT_MS * 3)).is_some());
        assert!(f.pixels() != before.as_slice(), "the LIVE dot's glow, and the light along the glass");
        // Live: he moves on the card's own clock, a picture each sixtieth of it, between the set's steps; each fifteenth here,
        // where the processor draws him (no graphics card's been given).
        let at = 1_795_000_000_000i64;
        let clock = |ms: i64| super::super::TEST_NOW.with(|t| t.set(Some(super::super::When { day: 20_000, hour: 3, second: 100, often: 0, seen: true, back: (0, 0), now_ms: ms as u64 })));
        let moving = look::Scene { skate: super::super::skate::Moment { ms: at, live: true, ..Default::default() }, ..other.clone() };
        clock(at);
        assert!(f.draw(&main_at(&moving, 0)).is_some());
        assert!(f.fading(), "to be drawn again at each of the card's ticks");
        assert!(f.draw(&main_at(&moving, 0)).is_none(), "the same moment of its clock");
        clock(at + 5);
        assert!(f.draw(&main_at(&moving, 0)).is_none(), "not a fifteenth on yet");
        clock(at + 67);
        assert!(f.draw(&main_at(&moving, 0)).is_some(), "a fifteenth on: his picture's of that moment");
        // The technical difficulties slide has nobody moving under it.
        let slide = look::Scene { slide: Some(["TECHNICAL".into(), "DIFFICULTIES".into()]), ..moving.clone() };
        assert!(f.draw(&main_at(&slide, 0)).is_some());
        clock(at + 500);
        assert!(f.draw(&main_at(&slide, 0)).is_none() && !f.fading());
        super::super::TEST_NOW.with(|t| t.set(None));
    }

    /// Side by side through a break (PEE-BY-PEE): the main program zooms out to its live box as the bump begins and goes on there,
    /// on the card's clock, beside it; it zooms back as it ends, and is then the main program as drawn afresh. A card opened in the
    /// middle of a bump has it whole.
    #[test]
    fn a_break_on_the_card_is_side_by_side_with_the_main_program_live() {
        let at = 1_795_000_000_000i64;
        let clock = |ms: i64| super::super::TEST_NOW.with(|t| t.set(Some(super::super::When { day: 20_000, hour: 3, second: 100, often: 0, seen: true, back: (0, 0), now_ms: ms as u64 })));
        let now = Now { online: true, ..Now::default() };
        let recipe = Arc::new(tests_recipe(Due::Bump(super::super::bumps::Kind::ALL[0]), &now));
        let scene = look::Scene { words: "57%".into(), level: 57.0, skate: super::super::skate::Moment { ms: at, live: true, ..Default::default() }, ..look::Scene::default() };
        let bump = |ms: i64| Moment::Bump { serial: 1, recipe: recipe.clone(), ms, set: (85, 48) };
        let rgb_at = |f: &Feeder, (x, y): (i64, i64)| {
            let i = (y as usize * SCREEN_W + x as usize) * 4;
            let p = &f.pixels()[i..i + 4];
            [p[2], p[1], p[0]]
        };
        clock(at);
        let mut whole = Feeder::new();
        assert!(whole.draw(&bump(500)).is_some());
        assert!(whole.side.out_from.is_none(), "opened in the middle of a bump: it's whole");
        drop(whole);
        let mut f = Feeder::new();
        f.draw(&main_at(&scene, 0));
        f.draw(&bump(0));
        assert!(f.fading(), "zooming, then live");
        clock(at + ZOOM_MS + 50);
        assert!(f.draw(&bump(500)).is_some());
        let ((lx, ly, ..), (bx, by, ..)) = (LIVE_BOX, BREAK_BOX);
        assert_eq!(rgb_at(&f, (lx - 1, ly + 50)), PEE, "the live box's border");
        assert_eq!(rgb_at(&f, (bx - 1, by + 50)), [0xC8, 0xCC, 0xD8], "the bump's");
        // He goes on in his box: a fifteenth on (the processor draws him here), another picture of him, and only his box drawn
        // again; the bump at the same moment isn't.
        let was = f.side.main_at;
        clock(at + ZOOM_MS + 50 + 67);
        let (x, y, w, h) = LIVE_BOX;
        assert_eq!(f.draw(&bump(500)), Some(Rect::new(x as usize, y as usize, w as usize, h as usize)));
        assert!(f.side.main_at != was && f.fading());
        // Back: the zoom back to the whole screen, then the main program as drawn afresh.
        let back = at + ZOOM_MS * 3;
        clock(back);
        assert!(f.draw(&main_at(&scene, 0)).is_some());
        assert!(f.side.back_from.is_some() && f.fading());
        clock(back + ZOOM_MS + 10);
        assert!(f.draw(&main_at(&scene, 0)).is_some());
        assert!(f.side.back_from.is_none());
        let mut fresh = Feeder::new();
        fresh.draw(&main_at(&scene, 0));
        let off = f.pixels().iter().zip(fresh.pixels()).filter(|(a, b)| a.abs_diff(**b) > 2).count();
        assert!(off < f.pixels().len() / 2000, "{off} bytes off");
        super::super::TEST_NOW.with(|t| t.set(None));
    }

    /// The skater in the live box beside a bump goes on as he does on the whole screen, his score too: his box is the main program as
    /// it'd be drawn at that moment, not as the set last had it.
    #[test]
    fn the_skater_goes_on_in_the_live_box_beside_a_bump() {
        use super::super::skate::{Ask, Moment as Skate};
        let at = 1_795_000_000_000i64;
        let clock = |ms: i64| super::super::TEST_NOW.with(|t| t.set(Some(super::super::When { day: 20_000, hour: 3, second: 100, often: 0, seen: true, back: (0, 0), now_ms: ms as u64 })));
        let recipe = Arc::new(tests_recipe(Due::Bump(super::super::bumps::Kind::ALL[0]), &Now { online: true, ..Now::default() }));
        // As a set has it: the moment with the park as the set showed it.
        let scene = |ms: i64| look::Scene { words: "57%".into(), level: 57.0, skate: Skate::live(ms, Ask::default(), None, None), ..look::Scene::default() };
        let mut f = Feeder::new();
        clock(at);
        f.draw(&main_at(&scene(at), 0));
        for ms in [100, 1_000, 2_000] {
            clock(at + ms);
            f.draw(&Moment::Bump { serial: 1, recipe: recipe.clone(), ms, set: (85, 48) });
        }
        let boxed = f.side.main.clone();
        let mut whole = |ms: i64| {
            clock(at + ms);
            let (mut px, scene) = (vec![0u8; boxed.len()], scene(at + ms));
            let card = Feeder::card_ms(&mut f.gpu, &scene);
            super::super::fine::drawing(None, || super::super::badge::held(|| Feeder::paint_main(&mut f.gpu, &mut px, &scene, 0, card)));
            boxed.iter().zip(&px).filter(|(a, b)| a.abs_diff(**b) > 8).count()
        };
        let (now, then) = (whole(2_000), whole(0));
        super::super::TEST_NOW.with(|t| t.set(None));
        assert!(now * 20 < then, "{now} bytes off him now, {then} off him as the bump began");
    }

    /// UP NEXT is off the live box as what it called begins, its tab and what it lit on the bottom line: the box is the main program
    /// with no captions, whatever it had up.
    #[test]
    fn up_next_is_off_the_live_box_once_its_on() {
        use crate::lang::ptv as p;
        let at = 1_795_000_000_000i64;
        let clock = |ms: i64| super::super::TEST_NOW.with(|t| t.set(Some(super::super::When { day: 20_000, hour: 3, second: 100, often: 0, seen: true, back: (0, 0), now_ms: ms as u64 })));
        let recipe = Arc::new(tests_recipe(Due::Bump(super::super::bumps::Kind::ALL[0]), &Now { online: true, ..Now::default() }));
        let stats = look::Stats { waste: Some(81), drink: Some(67), ..Default::default() };
        let plain = look::Scene { words: "57%".into(), level: 57.0, stats: stats.clone(), ..look::Scene::default() };
        let up_next = look::Card { kicker: Some(p::UP_NEXT.t().into()), line: p::SHOW_NEWS.t().into(), bug: true };
        let boxed = |scene: &look::Scene| {
            let mut f = Feeder::new();
            clock(at);
            f.draw(&main_at(scene, 0));
            let whole = f.px.clone();
            clock(at + 100);
            f.draw(&Moment::Bump { serial: 1, recipe: recipe.clone(), ms: 100, set: (85, 48) });
            (whole, f.side.main.clone())
        };
        let (bare, bare_box) = boxed(&plain);
        for scene in [
            look::Scene { lower: Some(up_next.clone()), call: Some(look::CALL_FRAMES - 1), ..plain.clone() },
            look::Scene { lower: Some(look::Card { kicker: None, line: "WASTE 81%".into(), bug: false }), stats: look::Stats { spot: Some(look::Stat::Waste), ..stats.clone() }, ..plain.clone() },
            look::Scene { credit: Some(vec!["HEAVY ROTATION".into(), "PTV RECORDS".into()]), ..plain.clone() },
        ] {
            let (whole, beside) = boxed(&scene);
            assert!(whole != bare, "it was up before the break");
            assert!(beside == bare_box, "still up in the box: {:?} {:?}", scene.lower, scene.credit);
        }
        super::super::TEST_NOW.with(|t| t.set(None));
    }

    /// For looking at: side by side through a break on the card (PEE-BY-PEE): a bump's zoom out, side by side with it, with an ad
    /// break, and the zoom back, each three quarters as big, into `PMS_PREVIEW_OUT` as `ptv-side.png`.
    #[test]
    #[ignore = "writes pictures somewhere to look at"]
    fn ptv_side_previews() {
        use look::{Flush, OnAir, Scene, Span, Stats, Tone, Trend};
        let Some(out) = std::env::var_os("PMS_PREVIEW_OUT").map(std::path::PathBuf::from) else { return };
        let at = 1_795_000_000_000i64;
        let clock = |ms: i64| super::super::TEST_NOW.with(|t| t.set(Some(super::super::When { day: 20_000, hour: 3, second: 100, often: 0, seen: true, back: (0, 0), now_ms: ms as u64 })));
        let now = Now { online: true, ..Now::default() };
        let stats = Stats { waste: Some(81), drink: Some(67), processor: Some((super::super::DISTILLING, Span::Hours(5))), signal: Some(true), flush: Some(Flush::Ago(Span::Hours(3))), miles: None, clock: Some(16 * 60 + 40), spot: None };
        let live = OnAir { words: crate::lang::ptv::LIVE.t().into(), tone: Tone::Live, dot: true };
        let scene = Scene { level: 57.0, words: "57%".into(), trend: Some(Trend::Up), onair: Some(live), stats, skate: super::super::skate::Moment { ms: at, live: true, ..Default::default() }, ..Scene::default() };
        let shot = |f: &Feeder| scaled(&as_card(f.pixels()), SCREEN_W, (0, 0, SCREEN_W, SCREEN_H), 480);
        let mut rows = Vec::new();
        let i = SHOWS.iter().position(|s| s.name == super::super::BREAK).unwrap();
        for (due, moments) in [(Due::Bump(super::super::bumps::Kind::ALL[0]), vec![300, 2500]), (Due::Show(i), vec![6000])] {
            let recipe = Arc::new(tests_recipe(due, &now));
            let mut f = Feeder::new();
            clock(at);
            f.draw(&main_at(&scene, 0));
            f.draw(&Moment::Bump { serial: 1, recipe: recipe.clone(), ms: 0, set: (85, 48) });
            for ms in &moments {
                clock(at + ms);
                f.draw(&Moment::Bump { serial: 1, recipe: recipe.clone(), ms: *ms, set: (85, 48) });
                rows.push(shot(&f));
            }
            if matches!(due, Due::Bump(_)) {
                let back = at + 4000;
                clock(back);
                f.draw(&main_at(&scene, 0));
                clock(back + ZOOM_MS / 2);
                f.draw(&main_at(&scene, 0));
                rows.push(shot(&f));
            }
        }
        stack(&out.join("ptv-side.png"), &rows);
        super::super::TEST_NOW.with(|t| t.set(None));
    }

    /// What's kept between the card's pictures (glow.rs's `Kept`) is laid again as it was drawn: a picture drawn after others, from
    /// what was kept, is the picture drawn afresh.
    #[test]
    fn the_main_program_drawn_from_what_was_kept_is_as_drawn_afresh() {
        let base = look::Scene { words: "57%".into(), level: 57.0, bubbles: true, onair: Some(look::OnAir { words: "LIVE".into(), tone: look::Tone::Live, dot: true }), ..look::Scene::default() };
        let later = look::Scene { lower: Some(look::Card { kicker: None, line: "WASTE 81%".into(), bug: false }), ..base.clone() };
        let mut f = Feeder::new();
        for s in [&base, &later, &base] {
            f.draw(&main_at(s, 5000));
        }
        f.draw(&main_at(&later, 5000 + DRIFT_MS));
        let kept = f.pixels().to_vec();
        super::super::glow::forget();
        let mut fresh = Feeder::new();
        fresh.draw(&main_at(&later, 5000 + DRIFT_MS));
        let off = kept.iter().zip(fresh.pixels()).filter(|(a, b)| a.abs_diff(**b) > 2).count();
        assert!(off < kept.len() / 2000, "{off} bytes off");
    }
}
