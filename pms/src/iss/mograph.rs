//! PTV's motion graphics between its beats, and the TV rating, as a 2000s cable network had them: nothing hard-cut that a
//! package would have moved.
//!
//! - **The push** (`push`): PTV's bands, slanted as its bug leans, sweeping across the picture, the picture coming in behind them
//!   and the one going out ahead of them. Light (three narrow bands, 0.6 s) back into the main program after anything PTV played
//!   (mod.rs, drawn over the scene by `Scene::wipe`'s step) and back into a show after its act break (reel.rs's `broken`); heavy
//!   (wide bands that cover the picture) into and out of a show's open.
//! - **The open** (`Dressed::open`): ahead of each of PTV's shows, the bands slam in over whatever was on, a card with the show's
//!   title drops in on them (ALL NEW, a disc of PEE yellow behind it, the title's lines falling into place one after another), and
//!   the bands sweep off it into the show's own first picture. PTV NEWS, which has its own sting, gets the bands alone.
//! - **The rating** (`rating_box`): the TV Parental Guidelines' mark in the top left, as US networks showed it at a program's
//!   start and again after each break: a black box, TV over the age, the content letters under them. Only on the shows a network
//!   would have rated (`rating`): not on the news (news is exempt), the ads, the idents, the homages, nor the main program.
//!
//! Each is a function of the time since it began, 15 steps a second, the bumps' own rate, so a set and the Media Pimper's card
//! show the same step at the same moment; on the card it's drawn for its size (smooth edges, ink lines between the bands, their
//! shadow), on a set in whole pixels. Nothing's random.

use super::bumps::{INK, NAVY, PEE, RED, Rows, SIDE, Sc, WHITE};
use pms_draw::solid::{Rgb, ease, mix};
use super::{Bump, next_frame};
use crate::feed::fonts::{Cast, Cut, NORMAL};
use crate::tv::Canvas;

/// How long a light push takes, and its steps (15 a second).
pub(crate) const PUSH_MS: i64 = 600;
pub(crate) const STEP_MS: i64 = 1000 / 15;
pub(crate) const PUSH_STEPS: u8 = 9;

/// A push's bands, leading first: each one's colour and how wide it is, of the picture's width.
pub(crate) type Bands = &'static [(Rgb, f32)];
/// The light push: three narrow bands, PTV's yellow, its blue and navy.
pub(crate) const LIGHT: Bands = &[(PEE, 0.05), (SIDE, 0.09), (NAVY, 0.04)];
/// The open's: wide enough to cover the picture between the two pictures.
const HEAVY_IN: Bands = &[(PEE, 0.09), (WHITE, 0.025), (SIDE, 0.2), (RED, 0.06), (NAVY, 0.34)];
const HEAVY_OUT: Bands = &[(NAVY, 0.16), (RED, 0.05), (SIDE, 0.2), (PEE, 0.11)];
/// How far a band leans across for each pixel up: as the bug's letters lean.
const SLANT: f32 = 0.36;

/// The step of a light push that began at `from` as of `at` (ms since 1970), counted in the sets' sixtieths (four a step), on whose
/// ticks a set wakes: None once it's over.
pub(crate) fn push_step_on(from: i64, at: i64) -> Option<u8> {
    let n = (at * 60).div_euclid(1000) - (from * 60).div_euclid(1000);
    (0..4 * i64::from(PUSH_STEPS)).contains(&n).then_some((n / 4) as u8)
}

/// The sets' sixtieth (since 1970) the push that began at `from` takes its next step on, as of `at`, if it has one; or the one it ends on.
pub(crate) fn push_next(from: i64, at: i64) -> Option<i64> {
    let k0 = (from * 60).div_euclid(1000);
    let n = (at * 60).div_euclid(1000) - k0;
    (0..4 * i64::from(PUSH_STEPS)).contains(&n).then(|| k0 + (n / 4 + 1) * 4)
}

/// How far across a light push is at step `step` (and `more` of the way to the next, on the card's own clock).
pub(crate) fn push_at(step: u8, more: f32) -> f32 {
    ((f32::from(step) + 1.0 + more.clamp(0.0, 1.0)) / (f32::from(PUSH_STEPS) + 1.0)).min(1.0)
}

/// `c`, the picture coming in, with `old` (BGRA, as big) going out ahead of `bands`, `p` of the way across. Smooth on the feed
/// (fine.rs), with an ink line along each band's edge and the bands' shadow on what's going; whole pixels on a set.
pub(crate) fn push(c: &mut Canvas, old: &[u8], p: f32, bands: Bands) {
    if old.len() != c.px.len() || c.w == 0 || c.h == 0 {
        return;
    }
    let fine = super::fine::fine();
    let (w, h) = (c.w as f32, c.h as f32);
    let mut edges = vec![0.0f32];
    for (_, wide) in bands {
        edges.push(edges.last().unwrap_or(&0.0) + wide * w);
    }
    let total = *edges.last().unwrap_or(&0.0);
    let lean = SLANT * h / 2.0;
    // Quick in, settling out, as a package's moves were keyed.
    let k = 1.0 - (1.0 - p.clamp(0.0, 1.0)).powi(3);
    let lead = -lean - 2.0 + (0.6 * k + 0.4 * ease(p)) * (w + total + 2.0 * lean + 4.0);
    let line = (h / 300.0).max(1.0);
    let shadow = h / 40.0;
    let stride = c.w * 4;
    for y in 0..c.h {
        let fy = y as f32 + 0.5;
        let edge = lead + SLANT * (h / 2.0 - fy);
        let row = &mut c.px[y * stride..(y + 1) * stride];
        let was = &old[y * stride..(y + 1) * stride];
        // Ahead of the bands, and their shadow: what's going, as it was.
        let ahead = (edge + 1.0 + if fine { shadow * 3.0 } else { 0.0 }).ceil().max(0.0) as usize;
        if ahead < c.w {
            row[ahead * 4..].copy_from_slice(&was[ahead * 4..]);
        }
        let from = (edge - total - 1.0).floor().max(0.0) as usize;
        // Each band's colour in this row: lit from above on the card, as the package's glass is.
        let lit: Vec<Rgb> = bands.iter().map(|(col, _)| if fine { mix(*col, WHITE, 0.16 * (1.0 - fy / h)) } else { *col }).collect();
        for x in from..ahead.min(c.w) {
            let fx = x as f32 + 0.5;
            let at = x * 4;
            let d = edge - fx;
            // What's at `d` behind the leading edge: what's going (with the bands' shadow on it), a band (an ink line along each of
            // its edges on the card), or what's coming.
            let paint = |d: f32| -> Rgb {
                if d < 0.0 {
                    let gone = [was[at + 2], was[at + 1], was[at]];
                    return if fine { mix(gone, [0, 0, 0], 0.4 * (d / shadow).exp()) } else { gone };
                }
                if d >= total {
                    return [row[at + 2], row[at + 1], row[at]];
                }
                let mut i = 0;
                while i + 1 < bands.len() && edges[i + 1] <= d {
                    i += 1;
                }
                if fine && ((d - edges[i]).abs() < line || (edges[i + 1] - d).abs() < line) { mix(lit[i], INK, 0.6) } else { lit[i] }
            };
            // On the card, four samples across a pixel that's near an edge, for its smoothness; one anywhere else.
            let near = fine && edges.iter().any(|e| (d - e).abs() < line + 0.5);
            let col = if near {
                let s = [-0.375, -0.125, 0.125, 0.375].map(|o| paint(d + o));
                std::array::from_fn(|k| ((s.iter().map(|c| u32::from(c[k])).sum::<u32>() + 2) / 4) as u8)
            } else {
                paint(d)
            };
            row[at..at + 4].copy_from_slice(&[col[2], col[1], col[0], 255]);
        }
    }
}

// --- The rating -------------------------------------------------------------------------------------------------------------------

/// A show's rating, as the TV Parental Guidelines have it: who it's for (Y, Y7, G, PG, 14, MA) and its content letters (V, S, L,
/// D, FV). The marks are the system's own, not words: never translated.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Rating {
    pub age: &'static str,
    pub marks: &'static str,
}

/// How long the rating's up, at a show's start and after its break.
pub(crate) const RATING_MS: i64 = 5_000;

/// The rating a network would have given each of PTV's shows, in on the joke: the makeovers' toilet talk and a word or two
/// (PG, D L), the house tours' innuendo (PG, D), the late-night metal show's language and moshing (14, L V, with viewer discretion
/// ahead of it anyway), the true-mystery show's reenactment (PG, V). The news is exempt, as news is.
pub(crate) fn rating(show: &str) -> Option<Rating> {
    match show {
        "throne" => Some(Rating { age: "PG", marks: "DL" }),
        "crib" => Some(Rating { age: "PG", marks: "D" }),
        "metal" => Some(Rating { age: "14", marks: "LV" }),
        "unflushed" => Some(Rating { age: "PG", marks: "V" }),
        _ => None,
    }
}

/// When the rating's up in a show, in ms from its start: after its own title, where it has one (its letters have the top of the
/// picture till then), and on the metal show only till YOU ARE WATCHING comes along the top.
pub(crate) fn rating_from(show: &str) -> (i64, i64) {
    match show {
        "throne" | "unflushed" => (3_000, 3_000 + RATING_MS),
        "metal" => (3_200, 5_600),
        _ => (0, RATING_MS),
    }
}

/// The rating's letters on the card, as the system's own marks were set: a heavy grotesque, the age in its black.
static RATING_AGE: Cast = Cast { role: "PTV's TV rating, its age", cuts: &[Cut::new("Arial", 900, NORMAL), Cut::new("Arial", 700, NORMAL)], track: -0.02 };
static RATING_WORDS: Cast = Cast { role: "PTV's TV rating", cuts: &[Cut::new("Arial", 700, NORMAL)], track: 0.0 };

/// The rating's mark in the top left of where PTV's graphics go: a black box with TV (a tick over its V) over the age, and the
/// content letters under them. On a set in the TVs' dots, the letters under it only where there's room for them.
pub(crate) fn rating_box(c: &mut Canvas, r: &Rating) {
    let sc = Sc::new(c.w.max(1), c.h.max(1));
    let (left, top, _, _) = super::bumps::graphics(c.w as i64, c.h as i64);
    // Only the top left of the picture, where it goes, as far as it could reach.
    let (rw, rh) = (((left + 30 * sc.t.max(1)) as usize).min(c.w), ((top + 40 * sc.t.max(1)) as usize).min(c.h));
    let mut rows = Rows { px: (0..rh).flat_map(|y| c.px[y * c.w * 4..(y * c.w + rw) * 4].as_chunks::<4>().0.iter().map(|p| [p[2], p[1], p[0]]).collect::<Vec<_>>()).collect(), w: rw as i64, h: rh as i64 };
    if super::fine::fine() {
        fine_box(&mut rows, &sc, (left, top), r);
    } else {
        dots_box(&mut rows, &sc, r);
    }
    for y in 0..rh {
        for (px, rgb) in c.px[y * c.w * 4..(y * c.w + rw) * 4].as_chunks_mut::<4>().0.iter_mut().zip(&rows.px[y * rw..(y + 1) * rw]) {
            *px = [rgb[2], rgb[1], rgb[0], 255];
        }
    }
}

fn dots_box(rows: &mut Rows, sc: &Sc, r: &Rating) {
    // A pixel a dot at any size, to keep clear of the captions across the top, which take the set's whole width; the content
    // letters only where the set's twice as tall as the smallest, which none is yet: on the card.
    let d = 1;
    let (ox, oy) = super::news::origin(sc);
    let marks = !r.marks.is_empty() && sc.h >= 96 * sc.dot.max(1) as usize;
    let wide_dots = if marks { (r.marks.len() as i64 * 4 - 1).max(7) + 2 } else { 9 };
    let tall_dots = if marks { 19 } else { 13 };
    let (x0, y0) = (ox + d, oy + d);
    for y in y0..y0 + tall_dots * d {
        for x in x0..x0 + wide_dots * d {
            rows.set(x, y, INK);
        }
    }
    let mid = |text: &str| x0 + (wide_dots * d - (text.chars().count() as i64 * 4 - 1) * d) / 2;
    rows.text("TV", y0 + d, WHITE, d, Some(mid("TV")), None);
    // The tick over the V.
    let vx = mid("TV") + 6 * d;
    for ey in 0..d {
        for ex in 0..d {
            rows.set(vx + ex, y0 + ey, WHITE);
        }
    }
    rows.text(r.age, y0 + 7 * d, WHITE, d, Some(mid(r.age)), None);
    if marks {
        rows.text(r.marks, y0 + 13 * d, WHITE, d, Some(mid(r.marks)), None);
    }
}

fn fine_box(rows: &mut Rows, sc: &Sc, (left, top): (i64, i64), r: &Rating) {
    let t = sc.t.max(1);
    // In package dots: TV's letters two thirds of one, the age's one, the content letters half.
    let (dt, da, dm) = ((t * 2 / 3).max(1), t, (t / 2).max(1));
    let width = |cast: &'static Cast, s: &str, d: i64| super::fine::set_in(cast, || super::fine::width(s, d));
    let inner = width(&RATING_WORDS, "TV", dt).max(width(&RATING_AGE, r.age, da)).max(width(&RATING_WORDS, r.marks, dm));
    let pad = t;
    let wide = inner + 2 * pad;
    let rows_tall = [5 * dt, 5 * da, if r.marks.is_empty() { 0 } else { 5 * dm }];
    let gap = t / 2;
    let tall = pad + rows_tall.iter().sum::<i64>() + gap * if r.marks.is_empty() { 1 } else { 2 } + pad;
    let (x0, y0) = (left, top);
    let b = [x0 as f32, y0 as f32, (x0 + wide) as f32, (y0 + tall) as f32];
    let round = t as f32 * 0.6;
    super::reel::smooth_shape(rows, (x0 - 2, y0 - 2, x0 + wide + 3, y0 + tall + 3), |x, y| {
        let sd = super::reel::sd_box(x, y, b, round);
        [(INK, (0.5 - sd).clamp(0.0, 1.0))]
    });
    let mid = |cast: &'static Cast, s: &str, d: i64| x0 + (wide - width(cast, s, d)) / 2;
    let mut y = y0 + pad;
    let tv_x = mid(&RATING_WORDS, "TV", dt);
    super::fine::set_in(&RATING_WORDS, || super::fine::text(rows, "TV", (tv_x, y), dt, WHITE, None, super::fine::WHOLE));
    // The tick over the V: a short stroke over its right arm, leaning as the arm does.
    let tv_w = width(&RATING_WORDS, "TV", dt) as f32;
    let cap_top = (y + super::fine::lowered(dt)) as f32;
    let (ax, ay) = (tv_x as f32 + tv_w * 0.62, cap_top - dt as f32 * 1.35);
    let (bx, by) = (tv_x as f32 + tv_w * 0.98, cap_top - dt as f32 * 1.35);
    let thick = dt as f32 * 0.42;
    super::reel::smooth_shape(rows, (ax as i64 - 2, (ay - thick) as i64 - 2, bx as i64 + 3, (by + thick) as i64 + 3), |x, y| {
        let k = ((x - ax) * (bx - ax) + (y - ay) * (by - ay)) / ((bx - ax).powi(2) + (by - ay).powi(2)).max(1e-3);
        let (px, py) = (ax + (bx - ax) * k.clamp(0.0, 1.0), ay + (by - ay) * k.clamp(0.0, 1.0));
        let dist = (x - px).hypot(y - py) - thick / 2.0;
        [(WHITE, (0.5 - dist).clamp(0.0, 1.0))]
    });
    y += rows_tall[0] + gap;
    let age_x = mid(&RATING_AGE, r.age, da);
    super::fine::set_in(&RATING_AGE, || super::fine::text(rows, r.age, (age_x, y), da, WHITE, None, super::fine::WHOLE));
    y += rows_tall[1] + gap;
    if !r.marks.is_empty() {
        let mx = mid(&RATING_WORDS, r.marks, dm);
        super::fine::set_in(&RATING_WORDS, || super::fine::text(rows, r.marks, (mx, y), dm, WHITE, None, super::fine::WHOLE));
    }
}

// --- The open's card --------------------------------------------------------------------------------------------------------------

/// The open's card `t` seconds in: navy with its stripes going by, a disc of PEE yellow growing behind the middle, ALL NEW on a red
/// slab sliding in, and the show's title in block letters, each line falling into place after the last.
fn card(sc: &Sc, title: &[String], kicker: &str, t: f32) -> Rows {
    let fine = super::fine::fine();
    let (w, h) = (sc.w as i64, sc.h as i64);
    let mut rows = Rows { px: vec![NAVY; (w * h) as usize], w, h };
    // The ground: navy, deeper at the foot, stripes leaning as the bands do, drifting by.
    // A whole number of pixels, so that a row's stripes are worked out over one of them and repeated.
    let period = (h as f32 / 5.0).round().max(2.0);
    let drift = t * period * 0.9;
    let disc = ease(((t - 0.12) / 0.33).clamp(0.0, 1.0));
    let r = h as f32 * 0.4 * (disc + 0.12 * (1.0 - disc) * disc * 4.0);
    let (cx, cy) = (w as f32 / 2.0, h as f32 / 2.0);
    let ring = r + h as f32 * 0.025;
    for y in 0..h {
        let fy = y as f32 + 0.5;
        let base = mix([30, 38, 92], [10, 12, 40], fy / h as f32).map(f32::from);
        let stripe = [44.0, 54.0, 120.0];
        let off = SLANT * (h as f32 - fy) + drift;
        let row = &mut rows.px[(y * w) as usize..((y + 1) * w) as usize];
        let p = (period as usize).min(row.len());
        for (x, px) in row[..p].iter_mut().enumerate() {
            let v = (x as f32 + 0.5 + off) / period;
            let f = v - v.floor();
            let lit = 0.6 * if fine { ((0.5 - (f - 0.25).abs()) * period * 2.0 - period * 0.5 + 0.5).clamp(0.0, 1.0) } else { f32::from(u8::from(f < 0.5)) };
            *px = std::array::from_fn(|k| (base[k] + (stripe[k] - base[k]) * lit) as u8);
        }
        for x in p..row.len() {
            row[x] = row[x - p];
        }
        // The disc, a darker ring round it: only across where it is in this row, smooth at its edge on the card.
        let dy = fy - cy;
        if r <= 0.0 || dy.abs() > ring + 1.0 {
            continue;
        }
        let half = |r: f32| (r * r - dy * dy).max(0.0).sqrt();
        let (outer, inner) = (half(ring + 1.0), half(r - 1.0));
        // Inside, well clear of both edges, flat; near them, each pixel by how far it is from the middle.
        let flat = |x: f32, span: f32| (x - cx).abs() + 1.0 < span;
        for x in ((cx - outer).floor().max(0.0) as i64)..((cx + outer).ceil() as i64).min(w) {
            let fx = x as f32 + 0.5;
            let px = &mut row[x as usize];
            if r > 1.0 && flat(fx, inner) {
                *px = PEE;
                continue;
            }
            let dist = (fx - cx).hypot(dy);
            let edge = |r: f32| if fine { (r - dist + 0.5).clamp(0.0, 1.0) } else { f32::from(u8::from(dist < r)) };
            *px = mix(mix(*px, [150, 110, 10], edge(ring)), PEE, edge(r));
        }
    }
    // The title's size: as big as both its lines fit in the middle, five dots a line and two between.
    let (left, top, right, foot) = super::bumps::graphics(w, h);
    let room = (right - left) * 17 / 20;
    let lines = title.len().max(1) as i64;
    let big = ((foot - top) * 9 / 20 / (lines * 7 - 2)).max(1);
    let d = if fine {
        title.iter().map(|l| super::fine::fitted(l, big, room)).min().unwrap_or(1)
    } else {
        title.iter().map(|l| ((room / (l.chars().count() as i64 * 4 - 1).max(1)).min(big)).max(1)).min().unwrap_or(1)
    };
    let deep = (d * 2 / 3).max(1);
    let block = lines * 7 * d - 2 * d;
    let y0 = (h - block) / 2 + d;
    // ALL NEW, on its slab, above the title.
    let said = sc.said;
    let slab_y = y0 - 9 * said;
    let slide = ease(((t - 0.18) / 0.3).clamp(0.0, 1.0));
    let kw = super::fine::set_in(&KICKER, || super::fine::width(kicker, said));
    let kx = (w - kw) / 2;
    let shift = ((1.0 - slide) * -(w as f32)) as i64;
    let (s0, s1) = (kx - 3 * said + shift, kx + kw + 3 * said + shift);
    for y in slab_y..slab_y + 7 * said {
        let lean = (SLANT * (slab_y + 7 * said - y) as f32) as i64;
        for x in (s0 + lean).max(0)..(s1 + lean).min(w) {
            rows.set(x, y, RED);
        }
    }
    super::fine::set_in(&KICKER, || rows.text(kicker, slab_y + said, WHITE, said, Some(kx + shift + (SLANT * 3.5 * said as f32) as i64), None));
    // The title's lines slam into place, each a little after the last, from either side in turn, past it and back.
    for (i, line) in title.iter().enumerate() {
        let k = ((t - 0.32 - i as f32 * 0.14) / 0.3).clamp(0.0, 1.0);
        if k <= 0.0 {
            continue;
        }
        let back = 1.0 + 2.2 * (k - 1.0).powi(3) + 1.2 * (k - 1.0).powi(2);
        let from = if i % 2 == 0 { -1.0 } else { 1.0 };
        let y = y0 + i as i64 * 7 * d;
        let x = (w - super::fine::width(line, d)) / 2 + (from * (1.0 - back) * w as f32) as i64;
        lay(&mut rows, &lettered(line, d, deep), (x, y));
    }
    rows
}

/// ALL NEW on the card, as MTV's 2003 IDs ended on their words: a bold Clarendon-like serif, Georgia's bold here.
static KICKER: Cast = Cast { role: "PTV's open's kicker", cuts: &[Cut::new("Georgia", 700, NORMAL), Cut::new("Arial", 900, NORMAL)], track: 0.04 };

/// A line of the title in block letters, drawn once and kept for the card's pictures while it's on (it only moves): its colours and
/// how much of each pixel it covers, from its drawing on black and on white; where its dots' top left is in it.
struct Lettered {
    w: i64,
    h: i64,
    at: (i64, i64),
    px: Vec<(Rgb, u8)>,
}

/// A lettered line's words, size and depth, and whether it's the card's.
type LetteredKey = (String, i64, i64, bool);

thread_local! {
    /// The title's lines as last drawn.
    static LETTERED: std::cell::RefCell<Vec<(LetteredKey, std::rc::Rc<Lettered>)>> = const { std::cell::RefCell::new(Vec::new()) };
}

fn lettered(line: &str, d: i64, deep: i64) -> std::rc::Rc<Lettered> {
    let key = (line.to_string(), d, deep, super::fine::fine());
    if let Some(l) = LETTERED.with_borrow(|k| k.iter().find(|(k, _)| *k == key).map(|(_, l)| l.clone())) {
        return l;
    }
    let pad = 2 * d + deep + 4;
    let (w, h) = (super::fine::width(line, d) + 2 * pad + deep, 5 * d + 2 * pad + deep);
    let on = |bg: Rgb| {
        let mut rows = Rows { px: vec![bg; (w * h) as usize], w, h };
        super::news::extruded(&mut rows, line, (pad, pad), d, (WHITE, SIDE), deep);
        rows.px
    };
    let (black, white) = (on([0, 0, 0]), on([255, 255, 255]));
    let px = black
        .iter()
        .zip(&white)
        .map(|(b, wh)| {
            let a = 1.0 - (0..3).map(|k| f32::from(wh[k]) - f32::from(b[k])).sum::<f32>() / (3.0 * 255.0);
            let col = if a > 0.0 { b.map(|v| (f32::from(v) / a).min(255.0) as u8) } else { [0, 0, 0] };
            (col, (a.clamp(0.0, 1.0) * 255.0).round() as u8)
        })
        .collect();
    let made = std::rc::Rc::new(Lettered { w, h, at: (pad, pad), px });
    LETTERED.with_borrow_mut(|k| {
        if k.len() >= 8 {
            k.clear();
        }
        k.push((key, made.clone()));
    });
    made
}

/// A lettered line laid on `rows`, its dots' top left at (`x`, `y`).
fn lay(rows: &mut Rows, l: &Lettered, (x, y): (i64, i64)) {
    let (x0, y0) = (x - l.at.0, y - l.at.1);
    for j in 0..l.h {
        let ry = y0 + j;
        if ry < 0 || ry >= rows.h {
            continue;
        }
        for i in 0..l.w {
            let rx = x0 + i;
            let (col, a) = l.px[(j * l.w + i) as usize];
            if a == 0 || rx < 0 || rx >= rows.w {
                continue;
            }
            let at = (ry * rows.w + rx) as usize;
            rows.px[at] = if a == 255 { col } else { mix(rows.px[at], col, f32::from(a) / 255.0) };
        }
    }
}

/// The open's card at `w` by `h`, `t` seconds in, for a bench (sheets.rs).
#[cfg(test)]
pub(crate) fn card_for_bench(w: usize, h: usize, title: &[String], t: f32) -> Rows {
    card(&Sc::new(w, h), title, "ALL NEW", t)
}

/// A show's title for its open's card, a line at most so long: the lines it's written in, or one too long split at a space.
pub(crate) fn title_lines(text: &str) -> Vec<String> {
    let lines = super::reel::lines(text);
    if lines.len() > 1 {
        return lines;
    }
    let one = lines.into_iter().next().unwrap_or_default();
    let spaces: Vec<usize> = one.char_indices().filter(|(_, c)| *c == ' ').map(|(i, _)| i).collect();
    if one.chars().count() <= 8 || spaces.is_empty() {
        return vec![one];
    }
    let half = one.len() / 2;
    let at = *spaces.iter().min_by_key(|i| i.abs_diff(half)).unwrap_or(&0);
    vec![one[..at].to_string(), one[at + 1..].to_string()]
}

// --- What wraps a show ------------------------------------------------------------------------------------------------------------

/// How long the open's bands take to cover the picture, its card's held after, and the bands take going off it into the show.
const IN_MS: i64 = 600;
const CARD_MS: i64 = 1_300;
const REVEAL_MS: i64 = 500;
/// PTV NEWS's: its bands alone, through from what was on to its sting.
const THROUGH_MS: i64 = 800;

/// What comes ahead of a show (or its second half): its open (a card with its title, or the bands alone), or a light push.
enum Ahead {
    Card { title: Vec<String>, kicker: &'static str },
    Bands,
    Push,
}

/// A show of PTV's with its motion graphics: what comes ahead of it, from the picture that was on, and the rating over its first
/// seconds (`rating`, in its own ms).
pub(crate) struct Dressed {
    inner: Box<dyn Bump>,
    ahead: Ahead,
    rating: Option<(Rating, i64, i64)>,
    ms: i64,
    /// Whether the show's begun, and how far into it it is.
    begun: bool,
    inner_ms: i64,
    /// The picture there was when it began (BGRA); the card's last, for the bands going off it; the show's last, as it drew it.
    old: Vec<u8>,
    held: Vec<u8>,
    clean: Vec<u8>,
    drawn: Option<(u8, i64, bool, usize)>,
    started: bool,
}

impl Dressed {
    fn of(inner: Box<dyn Bump>, ahead: Ahead, rating: Option<(Rating, i64, i64)>) -> Box<dyn Bump> {
        Box::new(Dressed { inner, ahead, rating, ms: 0, begun: false, inner_ms: 0, old: Vec::new(), held: Vec::new(), clean: Vec::new(), drawn: None, started: false })
    }

    /// A show called `name` (titled `title`, if it gets a card) with its open ahead of it and its rating, if it has one.
    pub(crate) fn open(name: &str, title: Option<&str>, inner: Box<dyn Bump>) -> Box<dyn Bump> {
        let ahead = match title {
            Some(title) => Ahead::Card { title: title_lines(title), kicker: crate::lang::ptv::OPEN_NEW.t() },
            None => Ahead::Bands,
        };
        let rating = rating(name).map(|r| {
            let (from, to) = rating_from(name);
            (r, from, to)
        });
        Dressed::of(inner, ahead, rating)
    }

    /// A show's second half after its act break: the light push into it from the ad's last picture, and its rating again.
    pub(crate) fn back(name: Option<&str>, inner: Box<dyn Bump>) -> Box<dyn Bump> {
        Dressed::of(inner, Ahead::Push, name.and_then(rating).map(|r| (r, 0, PUSH_MS + RATING_MS)))
    }

    /// When the show itself begins, in ms from the start.
    fn begins(&self) -> i64 {
        match self.ahead {
            Ahead::Card { .. } => IN_MS + CARD_MS,
            Ahead::Bands | Ahead::Push => 0,
        }
    }

    /// Till when the bands are moving.
    fn moving_till(&self) -> i64 {
        match self.ahead {
            Ahead::Card { .. } => IN_MS + CARD_MS + REVEAL_MS,
            Ahead::Bands => THROUGH_MS,
            Ahead::Push => PUSH_MS,
        }
    }

    /// How long the show's first picture is under the bands going off it: the rating's up only once they've gone.
    fn covered(&self) -> i64 {
        match self.ahead {
            Ahead::Card { .. } => REVEAL_MS,
            Ahead::Bands => THROUGH_MS,
            Ahead::Push => PUSH_MS,
        }
    }

    /// When the rating's up, in the show's own ms.
    fn rating_span(&self) -> Option<(Rating, i64, i64)> {
        self.rating.map(|(r, from, to)| (r, from.max(self.covered()), to.max(self.covered())))
    }

    fn rated(&self) -> Option<Rating> {
        self.rating_span().filter(|(_, from, to)| self.begun && (*from..*to).contains(&self.inner_ms)).map(|(r, ..)| r)
    }
}

impl Bump for Dressed {
    fn frame(&mut self, ms: i64, c: &mut Canvas) -> Option<bool> {
        if !self.started {
            self.started = true;
            self.old = c.px.to_vec();
        }
        self.ms += ms.max(0);
        let begins = self.begins();
        let mut drew = false;
        if self.ms >= begins {
            let step = if self.begun { ms.max(0) } else { self.ms - begins };
            self.begun = true;
            self.inner_ms += step;
            match self.inner.frame(step, c) {
                None => return None,
                Some(true) => {
                    self.clean.clear();
                    self.clean.extend_from_slice(c.px);
                    drew = true;
                }
                Some(false) => {}
            }
        }
        let moving = self.ms < self.moving_till();
        // Its frames at 15 a second, as the bumps' are (`next_frame`).
        let f = if moving { self.ms * 15 / 1000 } else { -1 };
        let phase = match (&self.ahead, self.ms) {
            (Ahead::Card { .. }, ms) if ms < IN_MS => 0,
            (Ahead::Card { .. }, ms) if ms < IN_MS + CARD_MS => 1,
            (_, _) if moving => 2,
            _ => 3,
        };
        let rated = self.rated();
        let key = (phase, f, rated.is_some(), c.px.len());
        if !drew && self.drawn == Some(key) {
            return Some(false);
        }
        self.drawn = Some(key);
        let sc = Sc::new(c.w.max(1), c.h.max(1));
        let t = f.max(0) as f32 / 15.0;
        let at = |f: i64| f * 1000 / 15;
        let put = |c: &mut Canvas, rows: &Rows| {
            for (px, rgb) in c.px.as_chunks_mut::<4>().0.iter_mut().zip(&rows.px) {
                *px = [rgb[2], rgb[1], rgb[0], 255];
            }
        };
        match (&self.ahead, phase) {
            (Ahead::Card { title, kicker }, 0 | 1) => {
                put(c, &card(&sc, title, kicker, t));
                if phase == 0 {
                    push(c, &self.old, at(f + 1) as f32 / IN_MS as f32, HEAVY_IN);
                }
            }
            (ahead, 2) => {
                if self.clean.len() == c.px.len() {
                    c.px.copy_from_slice(&self.clean);
                }
                match ahead {
                    Ahead::Card { title, kicker } => {
                        if self.held.len() != c.px.len() {
                            let mut held = vec![0u8; c.px.len()];
                            put(&mut Canvas { w: c.w, h: c.h, px: &mut held }, &card(&sc, title, kicker, (IN_MS + CARD_MS) as f32 / 1000.0));
                            self.held = held;
                        }
                        let p = (at(f + 1) - IN_MS - CARD_MS) as f32 / REVEAL_MS as f32;
                        push(c, &self.held, p, HEAVY_OUT);
                    }
                    Ahead::Bands => push(c, &self.old, at(f + 1) as f32 / THROUGH_MS as f32, HEAVY_IN),
                    Ahead::Push => push(c, &self.old, at(f + 1) as f32 / PUSH_MS as f32, LIGHT),
                }
            }
            _ => {
                if self.clean.len() == c.px.len() {
                    c.px.copy_from_slice(&self.clean);
                }
            }
        }
        if let Some(r) = rated {
            rating_box(c, &r);
        }
        Some(true)
    }

    fn due(&self) -> i64 {
        if self.ms < self.moving_till() {
            // Its own frames, and the show's under the bands once it's begun.
            let own = next_frame(self.ms, 15);
            return if self.begun { own.min(self.inner.due()) } else { own.min(self.begins() - self.ms) };
        }
        let inner = self.inner.due();
        match self.rating_span() {
            Some((_, from, to)) if self.inner_ms < to => inner.min((if self.inner_ms < from { from } else { to }) - self.inner_ms).max(0),
            _ => inner,
        }
    }

    fn spare(&self) -> i64 {
        self.inner.spare()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_push_starts_on_what_was_there_and_ends_on_what_comes() {
        let (w, h) = (64, 48);
        let old = vec![10u8; w * h * 4];
        for (p, want) in [(0.0, 10u8), (1.0, 200u8)] {
            let mut px = vec![200u8; w * h * 4];
            push(&mut Canvas { w, h, px: &mut px }, &old, p, LIGHT);
            assert!(px.iter().all(|v| *v == want || *v == 255), "at {p}");
        }
    }

    #[test]
    fn titles_are_split_to_fit_the_card() {
        assert_eq!(title_lines("CRIB IN ORBIT"), vec!["CRIB IN".to_string(), "ORBIT".to_string()]);
        assert_eq!(title_lines("PIMP MY\nTHRONE"), vec!["PIMP MY".to_string(), "THRONE".to_string()]);
        assert_eq!(title_lines("NEWS"), vec!["NEWS".to_string()]);
    }

    #[test]
    fn an_open_plays_its_show_to_the_end_and_rates_it_for_a_while() {
        let (w, h) = (64, 48);
        let mut b = Dressed::open("throne", Some("PIMP MY THRONE"), super::super::Slate::of(vec![], 10_000));
        let mut px = vec![0u8; w * h * 4];
        let mut ms = 0;
        // The rating's box, black with TV's white in it, in the top left: up from 3 s into the show for 5 s, and not after.
        let white = |px: &[u8]| (0..12).flat_map(|y| (0..10).map(move |x| (x, y))).filter(|(x, y)| px[(y * w + x) * 4..(y * w + x) * 4 + 3] == [255, 255, 255]).count();
        let (mut during, mut after) = (0, 0);
        while b.frame(if ms == 0 { 0 } else { 50 }, &mut Canvas { w, h, px: &mut px }).is_some() {
            let show = ms - (IN_MS + CARD_MS);
            if (3_200..7_800).contains(&show) {
                during += usize::from(white(&px) > 0);
            } else if show > 8_200 {
                after += white(&px);
            }
            ms += 50;
            assert!(ms < 20_000);
        }
        assert!(during > 80 && after == 0, "{during} {after} at {ms}");
        assert!(ms >= 10_000 + IN_MS + CARD_MS);
    }
}
