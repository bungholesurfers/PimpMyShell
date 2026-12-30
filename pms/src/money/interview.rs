//! THE INTERVIEW: Max has JETSUNG WANG, NOVID's boss, on over a video link, a 2000s video call on SKIPY (ours: a light-blue
//! cloud with a face for its logo, the call's chrome, its signal bars, a hang-up button, a self-view of Max in the corner). Max
//! asks hype; Jetsung answers with hype, made up and good-natured, nothing anybody real said; one line is always NO RELATION TO
//! LO WANG, and asked his nickname right after, he always says his wife calls him JETTISON when she's mad. Halfway, the link goes: blocks, a smear, then his face frozen mid-word. Then he says he's right outside, and on a
//! hard cut he walks into the studio, in slow motion, in a shiny black jacket, his entourage either side of him (four women,
//! skin from deep brown to fair to East Asian, in evening dresses: glamour, nothing more), wind in their hair, flashbulbs going,
//! the lower third up: first a dolly back in front of them, then a low angle looking up. Max loses his mind (show.rs films him
//! at the desk: BUY BUY BUY on NOVID), and NOVID, naturally, tanks.
//!
//! The people are built here of boxes, flat-shaded, through the 3D renderer PTV's bumps use (iss/solid.rs), cartoons and no
//! likeness of anybody: their walks are keyframes, eased between, and their arms in the call go from gesture to gesture the
//! same way. The video's drawn at 15 frames a second, as a webcam of the time sent it; the strut at 20 (the studio at the
//! screen's size behind them, as nothing of it is ever in front, and them at twice it); and what holds still, holds.

use super::calls::hand;
use super::draw::{Img, Rgb, Role, Sprite, chrome_extent, chrome_width, made, mix, role, text, text_edged, width};
use super::market::{NOVID, STOCKS, hash, hash2};
use super::musical::Grip;
use super::mograph::{Beast, INK, WHITE, burst, ease_out, flash, herd, shake, through};
use super::package::{self as pk, Lay};
use super::show::{Episode, Look};
use super::studio::Studio;
use pms_draw::solid::{Cam, Ctx, Face, Frame, Mat, Mesh, Side, V3, add, color, cross, cube, dot, mul, norm, only, place, sub, textured, turn};
use crate::feed::fonts::{Cast, Cut, NORMAL};
use crate::feed::sans::Face as Letters;
use crate::lang::money as t;

/// How long it is, in ms; and its parts: the title, the call ringing, the call, the strut (and the camera on foot going round
/// them, `AROUND_FROM`, then backing off in front of them for RAY SEX OFF and ON, raysex.rs), his music video (musical/), Max at
/// the desk (show.rs films him) with BUY BUY BUY stamped over him, and NOVID tanking.
pub(super) const LONG: i64 = MAX_TO + 2600;
const TITLE: i64 = 2200;
const RING: i64 = 4200;
const CUT: i64 = 27_500;
pub(super) const SONG_FROM: i64 = CUT + AROUND_FROM + AROUND_LONG + RAY_SEX_LONG;
pub(super) const MAX_FROM: i64 = SONG_FROM + super::musical::LONG;
pub(super) const MAX_TO: i64 = MAX_FROM + 2400;
/// When, after the cut, the strut's camera on foot starts going round them; and how long it takes to go all the way round.
const AROUND_FROM: i64 = 10_000;
const AROUND_LONG: i64 = 14_000;
/// How long RAY SEX OFF and ON is up over the strut, after the camera's gone round them (raysex.rs); how long the camera takes
/// backing off for it, how much further away from him it ends up, and how much higher it looks (so that they're low in the
/// picture, under the two pictures).
const RAY_SEX_LONG: i64 = 14_000;
const BACK_OFF_MS: f32 = 1500.0;
const BACK_OFF: f32 = 1.4;
const LOOK_UP: f32 = 1.2;
/// When the tank's stamped, from its start.
const TANK_STAMP: i64 = 1600;

/// Who says what in the call, and when: Max asking, Jetsung answering (by which of the loop's lines), from and to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Line {
    Ask(usize),
    AskWang,
    AskName,
    Say(usize),
    Wang,
    Jettison,
    Outside,
}

const LINES: [(Line, i64, i64); 11] = [
    (Line::Ask(0), 4200, 5900),
    (Line::Say(0), 5900, 8600),
    (Line::AskWang, 8600, 10_100),
    (Line::Wang, 10_100, 12_600),
    (Line::AskName, 12_600, 14_100),
    (Line::Jettison, 14_100, 17_100),
    (Line::Ask(1), 17_100, 18_600),
    (Line::Say(1), 18_600, 22_100),
    (Line::Ask(2), 22_100, 23_600),
    (Line::Say(2), 23_600, 26_100),
    (Line::Outside, 26_100, CUT),
];

/// The link going: blocks, then his face frozen.
const BLOCKS: (i64, i64) = (19_100, 20_000);
const FROZEN: (i64, i64) = (20_200, 21_700);
/// He gets up and goes, and the call ends.
const LEAVES: i64 = 26_800;
const ENDED: i64 = 27_200;

const ASKS: [t::Id; 6] = [t::ASK_1, t::ASK_2, t::ASK_3, t::ASK_4, t::ASK_5, t::ASK_6];
const SAYS: [t::Id; 7] = [t::SAY_1, t::SAY_2, t::SAY_3, t::SAY_4, t::SAY_5, t::SAY_6, t::SAY_7];

/// What's said in loop `n`'s call: three of Max's questions and three of Jetsung's answers, dealt so that the next loop has
/// others.
fn said(n: i64, line: Line) -> &'static str {
    match line {
        Line::Ask(k) => ASKS[hand(ASKS.len(), 0x0a5c_0001, n, 3)[k]].t(),
        Line::Say(k) => SAYS[hand(SAYS.len(), 0x0a5c_0002, n, 3)[k]].t(),
        Line::AskWang => t::ASK_WANG.t(),
        Line::Wang => t::SAY_WANG.t(),
        Line::AskName => t::ASK_NAME.t(),
        Line::Jettison => t::SAY_JETTISON.t(),
        Line::Outside => t::SAY_OUTSIDE.t(),
    }
}

/// The line being said `ms` in, and how far into it.
fn line_at(ms: i64) -> Option<(Line, i64)> {
    LINES.iter().find(|(_, a, b)| (*a..*b).contains(&ms)).map(|(l, a, _)| (*l, ms - a))
}

/// How often the picture changes, `ms` in: 60 a second while something slams, 30 for the chart, 20 for the strut (slow
/// motion, and the most a set whose pictures go through Explorer shows anyway), 15 for the video call (a webcam's rate) and
/// the rest.
pub(super) fn pace(ms: i64) -> u32 {
    match ms {
        ..1200 => 60,
        CUT..SONG_FROM => 20,
        SONG_FROM..MAX_FROM => super::musical::pace(ms - SONG_FROM),
        // Over Max, 60 only while the cut flashes and each word slams: he's drawn again each time.
        MAX_FROM..MAX_TO => {
            let s = ms - MAX_FROM;
            if s < 50 || [400, 700, 1000].iter().any(|a| (*a..a + 120).contains(&s)) { 60 } else { 15 }
        }
        MAX_TO..LONG if (MAX_TO + TANK_STAMP..MAX_TO + TANK_STAMP + 400).contains(&ms) => 60,
        MAX_TO..LONG => 30,
        _ => 15,
    }
}

pub(super) fn look(ms: i64, ep: &Episode, lay: &Lay) -> Look {
    let strut = (CUT..MAX_FROM).contains(&ms);
    if (SONG_FROM..MAX_FROM).contains(&ms) {
        return super::musical::look(ms - SONG_FROM, ep, lay);
    }
    let stamps = [MAX_FROM + 400, MAX_FROM + 700, MAX_FROM + 1000, MAX_TO + TANK_STAMP];
    let jolt = stamps.iter().map(|a| shake(ms - a, 2 * lay.u, 140, ep.seed ^ *a as u32)).find(|s| *s != (0, 0)).unwrap_or((0, 0));
    // The call fills the screen, as Max's monitor would, and the strut's cinema: the bug's up only over Max.
    Look { ticker: !strut, top_bar: false, live: false, bug: (MAX_FROM..MAX_TO).contains(&ms), shake: jolt, sink: 0 }
}

/// Draws it, `ms` in, into the rows above `rows`; at the desk, over what show.rs has filmed there. The people go through `plates`,
/// on its graphics card where it has one (a feed's).
pub(super) fn draw(lay: &Lay, ep: &Episode, img: &mut Img, ms: i64, rows: i32, plates: &mut Studio) {
    match ms {
        ..TITLE => title(lay, img, ms, rows),
        TITLE..RING => ringing(lay, img, ms - TITLE, rows),
        RING..CUT => call(lay, ep, img, ms, rows, plates),
        CUT..SONG_FROM => strut(lay, img, ms - CUT, rows, plates),
        SONG_FROM..MAX_FROM => super::musical::draw(lay, ep, img, ms - SONG_FROM, rows, plates),
        MAX_FROM..MAX_TO => buy(lay, ep, img, ms - MAX_FROM, rows),
        _ => tank(lay, ep, img, ms - MAX_TO, rows),
    }
}

// --- SKIPY ---------------------------------------------------------------------------------------------------------------------

const SKY: Rgb = [96, 196, 250];
const SKY_LIGHT: Rgb = [190, 232, 255];
const SKY_DARK: Rgb = [30, 110, 200];
const FACE_BLUE: Rgb = [16, 60, 140];
const CHROME_GREY: Rgb = [214, 222, 236];
const HANG_UP: Rgb = [226, 40, 40];

/// SKIPY's logo, `r` across from its middle (`cx`, `cy`): a light-blue cloud of three puffs, white-rimmed, with two eyes and a
/// smile. Ours.
fn logo(img: &mut Img, cx: f32, cy: f32, r: f32) {
    let puffs = [(-0.45, 0.15, 0.55), (0.1, -0.2, 0.68), (0.55, 0.18, 0.5), (0.0, 0.3, 0.55)];
    let inside = |x: f32, y: f32, grow: f32| puffs.iter().any(|(px, py, pr)| (x - px) * (x - px) + (y - py) * (y - py) < (pr + grow) * (pr + grow));
    let reach = (r * 1.4).ceil() as i32 + 1;
    for y in -reach..=reach {
        for x in -reach..=reach {
            let (fx, fy) = ((x as f32 + 0.5) / r, (y as f32 + 0.5) / r);
            let (px, py) = (cx as i32 + x, cy as i32 + y);
            if inside(fx, fy, 0.0) {
                img.set(px, py, super::draw::mix(SKY_LIGHT, SKY, ((fy + 0.6) / 1.2).clamp(0.0, 1.0)));
            } else if inside(fx, fy, 1.6 / r.max(1.0)) {
                img.set(px, py, WHITE);
            }
        }
    }
    // The face: two eyes and a smile, a dot each at the least.
    let d = (r / 4.0).max(1.0) as i32;
    let (ex, ey) = (cx as i32, cy as i32);
    img.rect(ex - 2 * d, ey - d, d, d, FACE_BLUE);
    img.rect(ex + d, ey - d, d, d, FACE_BLUE);
    img.rect(ex - d - d / 2, ey + d, 3 * d, (d / 2).max(1), FACE_BLUE);
}

/// The title: THE INTERVIEW slammed over a sky of drifting clouds, and VIA SKIPY under it with the logo.
fn title(lay: &Lay, img: &mut Img, ms: i64, rows: i32) {
    let (w, u) = (lay.w, lay.u);
    img.rect_v(0, 0, w, rows, SKY_DARK, SKY);
    // Clouds drifting by.
    let step = super::show::steps(ms);
    for k in 0..5u32 {
        let speed = 1 + (hash2(k, 3) % 3) as i64;
        let x = ((hash2(k, 1) % 200) as i64 * w as i64 / 100 - (step * (speed * i64::from(u)) as f32) as i64).rem_euclid(i64::from(w) * 2) - i64::from(w) / 2;
        let y = (hash2(k, 2) % 100) as i32 * rows / 100;
        let r = (rows as f32 * (0.08 + (hash2(k, 4) % 10) as f32 / 100.0)).max(2.0);
        for (dx, dy, pr) in [(-0.8, 0.2, 0.7), (0.0, 0.0, 1.0), (0.8, 0.25, 0.65)] {
            let (px, py, pr) = (x as f32 + dx * r, y as f32 + dy * r, pr * r);
            for yy in (py - pr) as i32..=(py + pr) as i32 {
                for xx in (px - pr) as i32..=(px + pr) as i32 {
                    let (fx, fy) = (xx as f32 + 0.5 - px, yy as f32 + 0.5 - py);
                    if fx * fx + fy * fy < pr * pr {
                        img.mix(xx, yy, WHITE, 0.55);
                    }
                }
            }
        }
    }
    let (a, b) = (t::INTERVIEW_1.t(), t::INTERVIEW_2.t());
    pk::slam_title(img, a, lay.fits(a, 2), w / 2, rows * 22 / 100, ms - 100, i64::MAX);
    pk::slam_title(img, b, lay.fits(b, 2), w / 2, rows * 50 / 100, ms - 350, 900);
    if ms >= 900 {
        let _words = role(Role::Words);
        let (via, s) = (t::VIA.t(), lay.said());
        let r = 3.0 * s as f32;
        let all = width(via, s) + 9 * s;
        let x = (w - all) / 2;
        let y = rows * 78 / 100;
        logo(img, (x + 3 * s) as f32, (y + 2 * s) as f32, r);
        text_edged(img, via, x + 9 * s, y, s, WHITE, FACE_BLUE);
    }
    img.wash(WHITE, pk::flashes(&[100, 350], ms) * 0.6);
}

/// The window's title bar, from the top to `top_bar(lay)`: the logo, SKIPY, and the signal's bars, `bars` of four lit (red when
/// it's one).
fn title_bar(img: &mut Img, lay: &Lay, bars: i32) {
    let (w, u) = (lay.w, lay.t);
    let (x0, y0) = (lay.left, lay.top);
    let foot = top_bar(lay);
    img.rect_v(0, 0, w, foot, SKY_LIGHT, SKY);
    img.rect(0, foot - u, w, u, SKY_DARK);
    logo(img, (x0 + 4 * u) as f32, (y0 + 3 * u) as f32, 2.6 * u as f32);
    let _words = role(Role::Words);
    text(img, t::SKIPY.t(), x0 + 8 * u, y0 + u, u, FACE_BLUE);
    for b in 0..4 {
        let tall = (b + 1) * u + u / 2;
        let x = lay.right - (5 - b) * 2 * u;
        let lit = b < bars;
        let c = if !lit { [150, 170, 200] } else if bars <= 1 { HANG_UP } else { [30, 170, 60] };
        img.rect(x, foot - u - tall, u, tall, c);
    }
}

/// Where the window's title bar ends: seven of the package's dots down from the top of where words go.
fn top_bar(lay: &Lay) -> i32 {
    lay.top + 7 * lay.t
}

/// The call's controls along the bottom, from `y` to `bottom`: the red hang-up button, and how long the call's been on.
fn controls(img: &mut Img, lay: &Lay, y: i32, bottom: i32, secs: i64, pressed: bool) {
    let (w, u) = (lay.w, lay.t);
    img.rect_v(0, y, w, bottom - y, CHROME_GREY, [150, 160, 182]);
    img.rect(0, y, w, u.max(1), WHITE);
    let bw = 9 * u;
    let bx = (w - bw) / 2;
    let by = y + u;
    let tall = (bottom - y - 2 * u).max(u);
    img.rect(bx, by, bw, tall, if pressed { [150, 10, 10] } else { HANG_UP });
    img.rect(bx + u, by, bw - 2 * u, u.min(tall), [255, 120, 110]);
    // The handset, sideways: a bar with its ends down.
    let hy = by + tall / 2;
    img.rect(bx + 2 * u, hy - u / 2, bw - 4 * u, u.max(1), WHITE);
    img.rect(bx + 2 * u, hy, u, u, WHITE);
    img.rect(bx + bw - 3 * u, hy, u, u, WHITE);
    let clock = format!("{}:{:02}", secs / 60, secs % 60);
    let cy = y + (bottom - y - 5 * u) / 2 + u / 2;
    if lay.right - width(&clock, u) - u > bx + bw + u {
        text(img, &clock, lay.right - width(&clock, u) - u, cy, u, FACE_BLUE);
    }
    // The microphone, on the left: a pill on a stand.
    let mx = lay.left + (bx - lay.left - 4 * u) / 2;
    if mx > 0 {
        img.rect(mx + u, cy, u, 3 * u, FACE_BLUE);
        img.rect(mx, cy + 3 * u, 3 * u, u, FACE_BLUE);
        img.rect(mx + u, cy + 4 * u, u, u, FACE_BLUE);
    }
}

/// Max in the self-view, the corner of the video: a box of a face, his silver hair, his red-rimmed eyes, his mouth going when
/// he's asking.
fn self_view(img: &mut Img, x: i32, y: i32, w: i32, h: i32, talking: bool, ms: i64) {
    img.rect(x - 1, y - 1, w + 2, h + 2, WHITE);
    img.rect_v(x, y, w, h, [40, 30, 60], [90, 30, 30]);
    let (cx, fw, fh) = (x + w / 2, (w * 2 / 5).max(3), (h / 2).max(3));
    let fy = y + h / 4;
    img.rect(cx - fw / 2, fy, fw, fh, [255, 196, 150]);
    img.rect(cx - fw / 2 - 1, fy - (h / 6).max(1), fw + 2, (h / 6).max(1), [210, 216, 236]);
    let ey = fy + fh / 3;
    img.set(cx - fw / 4, ey, [236, 50, 50]);
    img.set(cx + fw / 4, ey, [236, 50, 50]);
    let open = talking && (ms / 133) % 2 == 0;
    img.rect(cx - fw / 4, fy + fh * 2 / 3, (fw / 2).max(1), if open { 2 } else { 1 }, [96, 14, 26]);
    img.rect(cx - fw / 2 - 1, fy + fh, fw + 2, y + h - fy - fh, WHITE);
    img.rect(cx, fy + fh, 1, y + h - fy - fh, [255, 216, 30]);
}

/// The call ringing: the window, the logo big and pulsing with rings going out of it, CALLING... and who.
fn ringing(lay: &Lay, img: &mut Img, ms: i64, rows: i32) {
    let (w, s) = (lay.w, lay.said());
    title_bar(img, lay, 4);
    let top = top_bar(lay);
    img.rect_v(0, top, w, rows - top, [236, 246, 255], SKY_LIGHT);
    let (cx, cy) = (w as f32 / 2.0, top as f32 + (rows - top) as f32 * 0.38);
    let step = ms / 66;
    for ring in 0..3 {
        let r = (super::show::steps(ms) * 2.0 + ring as f32 * 10.0) % 30.0 / 30.0 * rows as f32 * 0.4;
        for a in 0..48 {
            let an = a as f32 / 48.0 * std::f32::consts::TAU;
            img.mix((cx + an.cos() * r) as i32, (cy + an.sin() * r) as i32, SKY_DARK, 1.0 - r / (rows as f32 * 0.4));
        }
    }
    let pulse = 1.0 + 0.12 * (super::show::steps(ms) * 0.8).sin().abs();
    logo(img, cx, cy, (rows as f32 * 0.12).max(3.0) * pulse);
    let _words = role(Role::Words);
    let calling = format!("{}{}", t::SKIPY_CALLING.t(), &"..."[..(step / 5 % 4) as usize]);
    let x = lay.centered_said(t::SKIPY_CALLING.t());
    text(img, &calling, x, rows - 13 * s, s, FACE_BLUE);
    let who = t::GUEST.t();
    text(img, who, lay.centered_said(who), rows - 7 * s, s, SKY_DARK);
}

// --- People --------------------------------------------------------------------------------------------------------------------

/// A face of four corners facing away from `inside`, with `id` for the line round whoever it's part of.
fn quad(pts: [V3; 4], inside: V3, mat: Mat, id: u16) -> Face {
    let mut n = cross(sub(pts[1], pts[0]), sub(pts[2], pts[0]));
    if dot(n, n) < 1e-12 {
        n = cross(sub(pts[2], pts[0]), sub(pts[3], pts[0]));
    }
    let mut n = norm(n);
    let mid = mul(add(add(pts[0], pts[1]), add(pts[2], pts[3])), 0.25);
    if dot(n, sub(mid, inside)) < 0.0 {
        n = mul(n, -1.0);
    }
    Face { pts, n, mat, obj: pts, id }
}

/// A box from `a` to `b`, `w` across and `d` deep: a limb.
fn bar(a: V3, b: V3, w: f32, d: f32, mat: Mat, id: u16, out: &mut Mesh) {
    let along = norm(sub(b, a));
    let mut s = cross(along, [0.0, 0.0, 1.0]);
    if dot(s, s) < 1e-6 {
        s = cross(along, [1.0, 0.0, 0.0]);
    }
    let s = norm(s);
    let t = cross(s, along);
    let (s, t) = (mul(s, w / 2.0), mul(t, d / 2.0));
    let ring = |p: V3| [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(i, j): (f32, f32)| add(add(p, mul(s, i)), mul(t, j)));
    let (ea, eb) = (ring(a), ring(b));
    let mid = mul(add(a, b), 0.5);
    for k in 0..4 {
        out.push(quad([ea[k], ea[(k + 1) % 4], eb[(k + 1) % 4], eb[k]], mid, mat, id));
    }
    out.push(quad(ea, mid, mat, id));
    out.push(quad(eb, mid, mat, id));
}

/// A box, `lo` to `hi`.
fn block(lo: V3, hi: V3, mat: Mat, id: u16, out: &mut Mesh) {
    let mut b = cube(lo, hi, pms_draw::solid::all(mat), false);
    for f in &mut b {
        f.id = id;
    }
    out.extend(b);
}

/// A box that narrows or widens from its bottom at `y0` (`w0` across, `d0` deep) to its top at `y1`, its top moved by `shift`:
/// a skirt, a bodice.
#[allow(clippy::too_many_arguments)]
fn taper(y0: f32, (w0, d0): (f32, f32), y1: f32, (w1, d1): (f32, f32), shift: V3, mat: Mat, id: u16, out: &mut Mesh) {
    let ring = |y: f32, w: f32, d: f32, at: V3| [[-w, y, -d], [w, y, -d], [w, y, d], [-w, y, d]].map(|p| add(p, at));
    let (lo, hi) = (ring(y0, w0 / 2.0, d0 / 2.0, [0.0; 3]), ring(y1, w1 / 2.0, d1 / 2.0, shift));
    let mid = [shift[0] / 2.0, (y0 + y1) / 2.0, shift[2] / 2.0];
    for k in 0..4 {
        out.push(quad([lo[k], lo[(k + 1) % 4], hi[(k + 1) % 4], hi[k]], mid, mat, id));
    }
    out.push(quad(lo, mid, mat, id));
    out.push(quad(hi, mid, mat, id));
}

/// The people's textures, each by the number the graphics card's shader knows it by (studio/gpu.hlsl's `texel`).
pub(super) fn gpu_textures() -> [(pms_draw::solid::Tex, u32); 2] {
    [(sheen, 9), (lenses, 10)]
}

/// Everybody, as the call and the strut have them: for the test that every texture of theirs has its twin on the graphics card.
#[cfg(test)]
pub(super) fn people() -> Mesh {
    let mut all = person(&JETSUNG, &walk(0.3, 1.0, 0.0), 1, 1.0, true);
    for (k, (who, ..)) in ENTOURAGE.iter().enumerate() {
        all.extend(person(who, &walk(0.6, 0.2, 1.0), 2 + k as u16, 1.0, who.shades));
    }
    all
}

/// Which size of the room's map his jacket reflects (0, the sharpest, 128 texels across a face; each next one half that): a
/// glossy black leather, not a mirror, but sharp enough for the teapot's shape to show low on his front. The graphics card's
/// twin has the same number (gpu.hlsl's `case 9`).
const JACKET_BLUR: u32 = 1;

/// How far his jacket's panels bulge: a panel's normal leans this much toward its edges (a tangent's length at its edge is
/// half this), so that each reflects a sweep of the room, not the one patch of it a flat mirror would.
const JACKET_BULGE: f32 = 1.4;

/// How far his shades' lenses bulge, as his jacket's panels do (`JACKET_BULGE`), but less: they're only a little curved.
const LENS_BULGE: f32 = 0.5;

/// A direction as a material's number, for his jacket's reflection: x, y and z from -1 to 1 in ten bits each.
fn packed_way(n: V3) -> i32 {
    let q = |x: f32| (((x.clamp(-1.0, 1.0) + 1.0) * 511.5).round() as i32).clamp(0, 1023);
    q(n[0]) | q(n[1]) << 10 | q(n[2]) << 20
}

/// `packed_way`, the other way about.
fn unpacked_way(p: i32) -> V3 {
    let f = |k: i32| ((p >> k) & 1023) as f32 / 511.5 - 1.0;
    norm([f(0), f(10), f(20)])
}

/// The shine on his black jacket: the room it reflects (a Cornell box with the Utah teapot in it, iss/earth.rs's `room`), seen
/// from the camera (`ctx.eye`) off each of its panels, more of it toward the edges as leather has it; over a black a little
/// lighter toward the top. `jacketed` tells each face where it is (`o`) and which way it faces, and which way its u runs (the
/// material's second number, and its first, with which way its v runs in its 31st bit): each panel bulges (`JACKET_BULGE`).
fn sheen(ctx: &Ctx, p: [i32; 2], u: f32, v: f32, o: V3) -> Rgb {
    let (seen, edge) = reflected(ctx, p, u, v, o, JACKET_BULGE, JACKET_BLUR);
    let k = 0.3 + 0.6 * edge * edge * edge;
    let base = 14.0 + 10.0 * v;
    let c = |i: usize, more: f32| (base + more + seen[i] * k).clamp(0.0, 255.0) as u8;
    [c(0, 0.0), c(1, 0.0), c(2, 6.0)]
}

/// The room (iss/earth.rs's `room`, at size `level`) as a panel `bulge`s it (`sheen`'s `p`, `u`, `v` and `o`), seen from the
/// camera: and how near the edge of the panel's look it is, 0 square on to 1 edge on.
fn reflected(ctx: &Ctx, p: [i32; 2], u: f32, v: f32, o: V3, bulge: f32, level: u32) -> ([f32; 3], f32) {
    let (flat, t) = (unpacked_way(p[1]), unpacked_way(p[0]));
    let b = mul(cross(flat, t), if (p[0] >> 30) & 1 == 1 { -1.0 } else { 1.0 });
    let n = norm(add(flat, mul(add(mul(t, u - 0.5), mul(b, v - 0.5)), bulge)));
    let d = norm(sub(o, ctx.eye));
    let along = dot(d, n);
    let way = sub(d, mul(n, 2.0 * along));
    let seen = if (p[1] >> 30) & 1 == 1 { arena(way, level) } else { crate::iss::earth::room(way, level) };
    (seen, 1.0 - (-along).clamp(0.0, 1.0))
}

/// The arena as his jacket and his shades reflect it once the box's walls have fallen (a face's second number's 31st bit says
/// so, `in_the_arena`), at size `level`: the room's map while the arena's isn't traced.
fn arena(d: V3, level: u32) -> [f32; 3] {
    crate::iss::earth::arena(d, level).unwrap_or_else(|| crate::iss::earth::room(d, level))
}

/// `faces` (as `jacketed` has them) told to reflect the arena, not the room.
pub(super) fn in_the_arena(faces: &mut [Face]) {
    let (sheen, lenses): (pms_draw::solid::Tex, pms_draw::solid::Tex) = (sheen, lenses);
    for f in faces {
        if let Some(t) = f.mat.tex
            && (std::ptr::fn_addr_eq(t, sheen) || std::ptr::fn_addr_eq(t, lenses))
        {
            f.mat.param[1] |= 1 << 30;
        }
    }
}

/// His shades: mirrored, the room sharp in them (its sharpest size), over a dark lens with a cold tint, more of it toward the
/// edges. Told where they are and which way they face as the jacket is (`jacketed`).
fn lenses(ctx: &Ctx, p: [i32; 2], u: f32, v: f32, o: V3) -> Rgb {
    let (seen, edge) = reflected(ctx, p, u, v, o, LENS_BULGE, 0);
    let k = 0.75 + 0.2 * edge * edge * edge;
    let c = |i: usize, more: f32| (8.0 + more + seen[i] * k).clamp(0.0, 255.0) as u8;
    [c(0, 0.0), c(1, 2.0), c(2, 8.0)]
}

/// `faces`, his jacket and his shades told where they are and which way they face: their textures reflect the room, and need
/// both (`sheen`, `lenses`).
pub(super) fn jacketed(faces: &[Face]) -> Mesh {
    let (sheen, lenses): (pms_draw::solid::Tex, pms_draw::solid::Tex) = (sheen, lenses);
    faces
        .iter()
        .map(|f| match f.mat.tex {
            Some(t) if std::ptr::fn_addr_eq(t, sheen) || std::ptr::fn_addr_eq(t, lenses) => {
                // Which way its u runs (its first corner to its second), square to its normal; and whether its v runs the way
                // the normal crossed with that does, or the other.
                let n = norm(f.n);
                let along = sub(f.pts[1], f.pts[0]);
                let t = norm(sub(along, mul(n, dot(along, n))));
                let back = dot(cross(n, t), sub(f.pts[3], f.pts[0])) < 0.0;
                Face { obj: f.pts, mat: f.mat.with([packed_way(t) | i32::from(back) << 30, packed_way(n)]), ..*f }
            }
            _ => *f,
        })
        .collect()
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Hair {
    /// Jetsung's: a black flat-top with a quiff.
    Quiff,
    Long,
    Curly,
    Bob,
    /// Samuel Alternate's: short at the sides and back, a little longer on top.
    Short,
    /// Darius Amadeus's: a big round mop of tight curls, wider and taller than his head (on a set, a dark ball round it).
    Mop,
}

/// A suit, for the preachers: its cloth, the shirt, the tie, a waistcoat (if any), piping on the lapels and the pocket (if any),
/// a handkerchief peeking from the breast pocket (if any), the shoes, and how far a belly pushes the waistcoat out.
#[derive(Clone, Copy)]
pub(super) struct Suit {
    pub cloth: Rgb,
    pub shirt: Rgb,
    pub tie: Rgb,
    pub vest: Option<Rgb>,
    pub trim: Option<Rgb>,
    pub pocket: Option<Rgb>,
    pub shoes: Rgb,
    pub belly: f32,
}

/// What somebody looks like.
#[derive(Clone, Copy)]
pub(super) struct Who {
    pub skin: Rgb,
    pub hair: Rgb,
    pub style: Hair,
    /// A dress of this color; None, his jacket and jeans (or a suit).
    pub dress: Option<Rgb>,
    pub shades: bool,
    pub lips: Rgb,
    /// How tall and how wide they're built, against everybody of the call's and the strut's (1, 1).
    pub build: [f32; 2],
    pub suit: Option<Suit>,
    /// A wide white grin that glows in the dark (Samuel's), brows of their own color (None, the hair's), round red cheeks, and a
    /// keynote headset.
    pub grin: bool,
    pub brows: Option<Rgb>,
    pub cheeks: Option<Rgb>,
    pub headset: bool,
}

/// Everybody of the call's and the strut's: built as they are, in what they wear.
const PLAIN: Who = Who { skin: [0; 3], hair: [0; 3], style: Hair::Quiff, dress: None, shades: false, lips: [0; 3], build: [1.0, 1.0], suit: None, grin: false, brows: None, cheeks: None, headset: false };

pub(super) const JETSUNG: Who = Who { skin: [226, 180, 138], hair: [26, 26, 30], style: Hair::Quiff, dress: None, shades: false, lips: [150, 70, 70], ..PLAIN };

/// The entourage, left to right as the camera sees them, and where each walks from him (across, behind).
pub(super) const ENTOURAGE: [(Who, f32, f32, f32); 4] = [
    (Who { skin: [100, 64, 42], hair: [22, 16, 18], style: Hair::Curly, dress: Some([238, 188, 56]), shades: false, lips: [120, 40, 50], ..PLAIN }, -1.45, 0.55, 0.5),
    (Who { skin: [246, 214, 194], hair: [244, 212, 118], style: Hair::Long, dress: Some([214, 26, 56]), shades: true, lips: [200, 40, 60], ..PLAIN }, -0.78, 0.25, 0.04),
    (Who { skin: [238, 204, 168], hair: [16, 14, 18], style: Hair::Bob, dress: Some([246, 246, 252]), shades: true, lips: [190, 50, 70], ..PLAIN }, 0.78, 0.25, 0.46),
    (Who { skin: [166, 110, 74], hair: [70, 40, 26], style: Hair::Long, dress: Some([20, 166, 170]), shades: false, lips: [150, 40, 60], ..PLAIN }, 1.45, 0.55, 0.97),
];

/// SAMUEL ALTERNATE, of OPENAIDS, in the music video: the prosperity showman, a cartoon televangelist built of boxes, a tall white
/// column: pale, short black hair, a grin that glows, a white suit piped in gold, a keynote headset.
pub(super) const SAMUEL: Who = Who {
    skin: [242, 212, 192],
    hair: [24, 22, 26],
    style: Hair::Short,
    lips: [176, 100, 96],
    build: [1.06, 0.92],
    suit: Some(Suit { cloth: [246, 244, 238], shirt: [190, 214, 240], tie: [236, 182, 60], vest: None, trim: Some([236, 182, 60]), pocket: None, shoes: [240, 238, 232], belly: 0.0 }),
    grin: true,
    headset: true,
    ..PLAIN
};

/// DARIUS AMADEUS, of MISANTHRO, in the music video: the hellfire revivalist, a cartoon built of boxes, a wide dark trapezoid
/// under a big black mop of curls: flushed, round red cheeks, a charcoal-navy three-piece with a red handkerchief. His skin
/// flushes as he pounds (the caller's `skin`).
pub(super) const DARIUS: Who = Who {
    skin: [236, 170, 146],
    hair: [22, 20, 24],
    style: Hair::Mop,
    lips: [150, 60, 60],
    build: [0.88, 1.28],
    suit: Some(Suit { cloth: [46, 52, 82], shirt: [240, 236, 226], tie: [196, 150, 64], vest: Some([36, 40, 64]), trim: None, pocket: Some([214, 30, 40]), shoes: [24, 22, 26], belly: 0.06 }),
    cheeks: Some([226, 100, 100]),
    ..PLAIN
};

/// What's in a hand: his mic, Samuel's tablet (held up in both, it's drawn once, between them), Darius's binder, his handkerchief,
/// a collection plate, the offering bag on its pole (in both fists), the teapot (cradled in both arms) and a pickaxe.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Held {
    Mic,
    Tablet,
    Binder,
    Hanky,
    Plate,
    Pole,
    Teapot,
    Pickaxe,
}

/// Where somebody's joints are, in their own space (feet at y 0, facing -z): the pelvis, how far the body's leaned forward,
/// turned and bent sideways, each leg's hip, knee and ankle, each arm's elbow and hand (the right arm first), the head's nod,
/// turn and tilt, the shoulders up, the mouth (0 shut to 1 open), each eye shut (0 to 1, right then left), what each hand's doing
/// and holding, his headphones (0 round his neck to 1 on his ears; None, none) and a miner's hard hat.
#[derive(Clone, Copy)]
pub(super) struct Body {
    pub pelvis: V3,
    pub lean: f32,
    pub twist: f32,
    pub roll: f32,
    pub legs: [(V3, V3, V3); 2],
    pub arms: [(V3, V3); 2],
    pub nod: f32,
    pub yaw: f32,
    pub tilt: f32,
    pub shrug: f32,
    pub mouth: f32,
    pub blink: [f32; 2],
    pub grips: [Grip; 2],
    pub held: [Option<Held>; 2],
    pub cans: Option<f32>,
    pub hat: bool,
}

/// The torso's length from the pelvis to the shoulders, and how far apart the shoulders are, either side.
const TORSO: f32 = 0.52;
const SHOULDERS: f32 = 0.22;
/// The upper arm's length and the forearm's, as `walk` swings them.
const UPPER_ARM: f32 = 0.29;
const FOREARM: f32 = 0.27;
/// Where the pelvis is, standing straight.
pub(super) const PELVIS_UP: f32 = 0.92;

impl Body {
    /// Standing straight with the arms down, looking ahead: what the moves start from.
    pub(super) const STILL: Body = Body {
        pelvis: [0.0, PELVIS_UP, 0.0],
        lean: 0.0,
        twist: 0.0,
        roll: 0.0,
        legs: [([-0.1, PELVIS_UP, 0.0], [-0.1, 0.47, -0.01], [-0.1, ANKLE_UP, 0.0]), ([0.1, PELVIS_UP, 0.0], [0.1, 0.47, -0.01], [0.1, ANKLE_UP, 0.0])],
        arms: [([-0.3, 1.13, 0.05], [-0.3, 0.88, -0.06]), ([0.3, 1.13, 0.05], [0.3, 0.88, -0.06])],
        nod: 0.0,
        yaw: 0.0,
        tilt: 0.0,
        shrug: 0.0,
        mouth: 0.0,
        blink: [0.0; 2],
        grips: [Grip::Open; 2],
        held: [None; 2],
        cans: None,
        hat: false,
    };

    /// A point of the torso, in its own space, where the body has it.
    fn on_torso(&self, p: V3) -> V3 {
        add(self.pelvis, turn(p, [self.lean, self.twist, self.roll]))
    }

    pub(super) fn shoulder(&self, side: usize) -> V3 {
        self.on_torso([if side == 0 { -SHOULDERS } else { SHOULDERS }, TORSO - 0.04 + self.shrug, 0.0])
    }

    pub(super) fn neck(&self) -> V3 {
        self.on_torso([0.0, TORSO + 0.05, 0.0])
    }

    /// Its arms put where `poses` say, from its shoulders, as the torso's turned: each a point its elbow bends toward and where its
    /// hand goes, from the shoulder in the torso's own frame (the right arm's x its own). The arms keep their lengths (two-bone IK):
    /// a hand that's asked further than it reaches goes as far as it can that way.
    pub(super) fn arms_from(&mut self, poses: [(V3, V3); 2]) {
        let r = [self.lean, self.twist, self.roll];
        for (s, (elbow, hand)) in poses.into_iter().enumerate() {
            let sh = self.shoulder(s);
            self.arms[s] = two_bone(sh, add(sh, turn(hand, r)), add(sh, turn(elbow, r)), UPPER_ARM, FOREARM);
        }
    }

    /// Its legs from its hips (either side of the pelvis) to `feet`, the ankles, the knees bent forward (two-bone IK).
    pub(super) fn stand_on(&mut self, feet: [V3; 2]) {
        for (s, foot) in feet.into_iter().enumerate() {
            let hip = add(self.pelvis, [if s == 0 { -0.1 } else { 0.1 }, 0.0, 0.0]);
            let (knee, ankle) = two_bone(hip, foot, add(mul(add(hip, foot), 0.5), [0.0, 0.0, -1.0]), THIGH_LONG, SHIN_LONG);
            self.legs[s] = (hip, knee, ankle);
        }
    }
}

/// Two bones from `root` toward `target`, `a` then `b` long, the joint between them bent toward `pole` (a point): where the joint
/// and the far end are. The end's the target, or as near it as the bones reach, and never nearer the root than they fold.
pub(super) fn two_bone(root: V3, target: V3, pole: V3, a: f32, b: f32) -> (V3, V3) {
    let to = sub(target, root);
    let far = dot(to, to).sqrt();
    let dir = if far > 1e-6 { mul(to, 1.0 / far) } else { [0.0, -1.0, 0.0] };
    let d = far.min((a + b) * 0.9999).max((a - b).abs() + 1e-3);
    let along = (a * a - b * b + d * d) / (2.0 * d);
    let up = (a * a - along * along).max(0.0).sqrt();
    let p = sub(pole, root);
    let mut side = sub(p, mul(dir, dot(p, dir)));
    if dot(side, side) < 1e-10 {
        side = cross(dir, [1.0, 0.0, 0.0]);
        if dot(side, side) < 1e-10 {
            side = cross(dir, [0.0, 0.0, 1.0]);
        }
    }
    let side = norm(side);
    (add(root, add(mul(dir, along), mul(side, up))), add(root, mul(dir, d)))
}

/// Where somebody stands and how: where their feet are, which way they face (0 the camera at the front, -z; + turns them toward
/// -x), how far they're tipped back about their feet and listed sideways (+ toward -x).
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub(super) struct Mover {
    pub at: V3,
    pub facing: f32,
    pub tip: f32,
    pub list: f32,
}

/// `mesh` (somebody built in their own space) scaled by `scale`, tipped and listed about their feet and turned and moved as `m`
/// says.
pub(super) fn moved(mesh: &[Face], m: &Mover, scale: f32) -> Mesh {
    let (bend, face) = ([m.tip, 0.0, m.list], [0.0, m.facing, 0.0]);
    mesh.iter().map(|f| Face { pts: f.pts.map(|p| add(turn(turn(mul(p, scale), bend), face), m.at)), n: turn(turn(f.n, bend), face), ..*f }).collect()
}

/// A value from keyframes (where in the cycle, 0 to 1, and the value there; the first again at 1), eased between them.
pub(super) fn keyed(keys: &[(f32, f32)], p: f32) -> f32 {
    let p = p.rem_euclid(1.0);
    let n = keys.len();
    for i in 0..n {
        let (a, va) = keys[i];
        let (b, vb) = if i + 1 < n { keys[i + 1] } else { (1.0, keys[0].1) };
        if p >= a && p < b {
            let k = ((p - a) / (b - a)).clamp(0.0, 1.0);
            return va + (vb - va) * k * k * (3.0 - 2.0 * k);
        }
    }
    keys[0].1
}

/// A leg's swing forward (radians from straight down) and its knee's bend, through a stride from heel down to heel down.
const THIGH: [(f32, f32); 5] = [(0.0, 0.38), (0.15, 0.22), (0.5, -0.34), (0.62, -0.22), (0.85, 0.36)];
const KNEE: [(f32, f32); 5] = [(0.0, 0.05), (0.15, 0.28), (0.45, 0.12), (0.65, 0.95), (0.85, 0.35)];
pub(super) const THIGH_LONG: f32 = 0.45;
pub(super) const SHIN_LONG: f32 = 0.44;
pub(super) const ANKLE_UP: f32 = 0.07;

/// A walk, `p` of the way through a stride: the legs from the keyframes, the pelvis as high as the lower foot lets it be, the
/// arms swinging against the legs; `swag` how much the shoulders roll (his), `sway` how much the hips do (theirs).
pub(super) fn walk(p: f32, swag: f32, sway: f32) -> Body {
    let tau = std::f32::consts::TAU;
    let leg = |q: f32| (keyed(&THIGH, q), keyed(&KNEE, q));
    let (a0, a1) = (leg(p), leg(p + 0.5));
    let side = |s: usize| if s == 0 { -0.1 } else { 0.1 };
    let place_leg = |hip: V3, (a, k): (f32, f32)| {
        let knee = add(hip, [0.0, -THIGH_LONG * a.cos(), -THIGH_LONG * a.sin()]);
        let ankle = add(knee, [0.0, -SHIN_LONG * (a - k).cos(), -SHIN_LONG * (a - k).sin()]);
        (hip, knee, ankle)
    };
    // As if the pelvis were at 0, then up so that the lower ankle's where a foot on the floor has it.
    let sx = sway * (p * tau).sin() * 0.05;
    let l0 = place_leg([side(0) + sx, 0.0, 0.0], a0);
    let l1 = place_leg([side(1) + sx, 0.0, 0.0], a1);
    let up = ANKLE_UP - l0.2[1].min(l1.2[1]);
    let lift = |(h, k, a): (V3, V3, V3)| (add(h, [0.0, up, 0.0]), add(k, [0.0, up, 0.0]), add(a, [0.0, up, 0.0]));
    let pelvis = [sx, up, 0.0];
    let twist = swag * 0.14 * (p * tau).sin();
    let mut body = Body { pelvis, lean: 0.04, twist, legs: [lift(l0), lift(l1)], arms: [([0.0; 3], [0.0; 3]); 2], nod: 0.04 * (p * 2.0 * tau).sin(), yaw: -twist * 0.6, mouth: 0.0, ..Body::STILL };
    // The arms swing against the legs, more with a swagger.
    for s in 0..2 {
        let swing = -(if s == 0 { a0.0 } else { a1.0 }) * (0.7 + 0.5 * swag);
        let sh = body.shoulder(s);
        let out = if s == 0 { -0.08 } else { 0.08 };
        let elbow = add(sh, [out, -0.29 * swing.cos(), -0.29 * swing.sin()]);
        let bend = swing + 0.35 + 0.2 * swag;
        let hand = add(elbow, [out * 0.3, -0.27 * bend.cos(), -0.27 * bend.sin()]);
        body.arms[s] = (elbow, hand);
    }
    body
}

/// Standing still, his arms where they're put (elbow and hand, each), looking at the camera.
pub(super) fn standing(arms: [(V3, V3); 2], nod: f32, yaw: f32, mouth: f32) -> Body {
    let mut b = walk(0.25, 0.0, 0.0);
    let hip = |s: f32| [s, 0.92, 0.0];
    let knee = |s: f32| [s, 0.47, -0.01];
    let ankle = |s: f32| [s, ANKLE_UP, 0.0];
    b.pelvis = [0.0, 0.92, 0.0];
    b.lean = 0.0;
    b.twist = 0.0;
    b.legs = [(hip(-0.1), knee(-0.1), ankle(-0.1)), (hip(0.1), knee(0.1), ankle(0.1))];
    b.arms = arms;
    b.nod = nod;
    b.yaw = yaw;
    b.mouth = mouth;
    b
}

/// Somebody, as `body` has them, `id` for the line round them; `wind` blowing their hair back (0 none). Built in their own space
/// (feet at y 0, facing -z), as tall and as wide as `who` is.
pub(super) fn person(who: &Who, b: &Body, id: u16, wind: f32, shades: bool) -> Mesh {
    let mut out = Mesh::new();
    let skin = color(who.skin);
    let jacket = match who.suit {
        Some(suit) => color(suit.cloth),
        None => textured(sheen),
    };
    let (legs, shoes) = match (who.dress, who.suit) {
        (Some(_), _) => (skin, color([30, 24, 30])),
        (None, Some(suit)) => (color(suit.cloth), color(suit.shoes)),
        (None, None) => (color([40, 50, 84]), color([246, 246, 250])),
    };
    for (hip, knee, ankle) in &b.legs {
        let thick = if who.dress.is_some() { 0.1 } else { 0.14 };
        bar(*hip, *knee, thick, thick, legs, id, &mut out);
        bar(*knee, *ankle, thick * 0.85, thick * 0.85, legs, id, &mut out);
        // The shoe: sneakers, or heels.
        let a = *ankle;
        let long = if who.dress.is_some() { 0.15 } else { 0.2 };
        block([a[0] - 0.055, a[1] - ANKLE_UP, a[2] - long], [a[0] + 0.055, a[1] + 0.01, a[2] + 0.04], shoes, id, &mut out);
        if who.dress.is_none() && who.suit.is_none() {
            block([a[0] - 0.056, a[1] - ANKLE_UP, a[2] - long - 0.005], [a[0] + 0.056, a[1] - ANKLE_UP + 0.025, a[2] + 0.045], color([200, 40, 40]), id, &mut out);
        }
    }
    // The torso, built upright from the pelvis and put where the body has it.
    let mut torso = Mesh::new();
    match (who.dress, who.suit) {
        (Some(c), _) => {
            let dress = color(c);
            taper(0.02, (0.26, 0.18), TORSO, (0.34, 0.2), [0.0; 3], dress, id, &mut torso);
            // The skirt, flared to the knee and blown back a little, swinging with the hips.
            let hem = [-b.pelvis[0] * 1.5, 0.0, 0.06 * wind];
            taper(-0.46, (0.5, 0.36), 0.05, (0.3, 0.2), mul(hem, -1.0), dress, id, &mut torso);
            for f in torso.iter_mut().skip(6) {
                for p in &mut f.pts {
                    if p[1] < -0.4 {
                        *p = add(*p, hem);
                    }
                }
            }
        }
        (None, None) => {
            // The jacket, its shoulders squared; open over a dark T-shirt, a gold chain on it; its collar up.
            taper(-0.1, (0.42, 0.26), TORSO + 0.02, (0.5, 0.28), [0.0; 3], jacket, id, &mut torso);
            block([-0.055, 0.08, -0.15], [0.055, TORSO - 0.04, -0.13], color([44, 44, 52]), id, &mut torso);
            for k in 0..5 {
                let f = k as f32 / 4.0;
                let x = (f - 0.5) * 0.09;
                let y = TORSO - 0.06 - 0.12 * (1.0 - (2.0 * f - 1.0).powi(2));
                block([x - 0.012, y - 0.012, -0.158], [x + 0.012, y + 0.012, -0.148], color([255, 206, 60]), id, &mut torso);
            }
            for s in [-1.0f32, 1.0] {
                bar([s * 0.07, TORSO - 0.03, -0.1], [s * 0.13, TORSO + 0.1, -0.06], 0.07, 0.03, jacket, id, &mut torso);
            }
        }
        (None, Some(suit)) => suited(&suit, jacket, id, &mut torso),
    }
    out.extend(place(&torso, [1.0; 3], [b.lean, b.twist, b.roll], b.pelvis));
    // The arms: sleeves of his jacket, or bare; and hands.
    for s in 0..2 {
        let (elbow, hand) = b.arms[s];
        let sleeve = if who.dress.is_some() { skin } else { jacket };
        let thick = if who.dress.is_some() { 0.075 } else { 0.12 };
        bar(b.shoulder(s), elbow, thick, thick, sleeve, id, &mut out);
        bar(elbow, hand, thick * 0.9, thick * 0.9, sleeve, id, &mut out);
        let along = norm(sub(hand, elbow));
        fingers(b.grips[s], hand, along, skin, id, &mut out);
    }
    for s in 0..2 {
        if let Some(what) = b.held[s] {
            // What's held in both hands is drawn once, between them.
            if s == 1 && b.held[0] == Some(what) && matches!(what, Held::Tablet | Held::Pole | Held::Teapot | Held::Pickaxe) {
                continue;
            }
            holding(what, b, s, id, &mut out);
        }
    }
    // The neck and head.
    let neck = b.neck();
    bar(b.on_torso([0.0, TORSO - 0.04, 0.0]), neck, 0.09, 0.09, skin, id, &mut out);
    let head_from = out.len();
    out.extend(place(&head(who, b, wind, shades), [1.0; 3], [b.nod, b.yaw, b.tilt], neck));
    if let Some(on) = b.cans {
        cans(b, on.clamp(0.0, 1.0), id, &mut out);
    }
    if who.build != [1.0, 1.0] {
        // Taller or wider: the body stretched about the feet, the head only as much as the square root of that (a cartoon's head
        // stays round), on the neck where the stretched body has it.
        let k = [who.build[1], who.build[0], 0.5 + 0.5 * who.build[1]];
        let kh = k.map(f32::sqrt);
        let at = [neck[0] * k[0], neck[1] * k[1], neck[2] * k[2]];
        for (i, f) in out.iter_mut().enumerate() {
            let (scale, from, to) = if i >= head_from { (kh, neck, at) } else { (k, [0.0; 3], [0.0; 3]) };
            f.pts = f.pts.map(|p| add(to, [(p[0] - from[0]) * scale[0], (p[1] - from[1]) * scale[1], (p[2] - from[2]) * scale[2]]));
            f.n = norm([f.n[0] / scale[0], f.n[1] / scale[1], f.n[2] / scale[2]]);
        }
    }
    out
}

/// A preacher's suit, built upright from the pelvis as his jacket is: buttoned over a shirt and tie, with lapels, a collar, and
/// a waistcoat over a belly, piping and a handkerchief in the breast pocket where it has them.
fn suited(suit: &Suit, jacket: Mat, id: u16, out: &mut Mesh) {
    taper(-0.1, (0.42, 0.26), TORSO + 0.02, (0.5, 0.28), [0.0; 3], jacket, id, out);
    block([-0.065, 0.18, -0.152], [0.065, TORSO - 0.01, -0.136], color(suit.shirt), id, out);
    block([-0.022, 0.08, -0.16], [0.022, TORSO - 0.07, -0.152], color(suit.tie), id, out);
    block([-0.032, TORSO - 0.075, -0.162], [0.032, TORSO - 0.02, -0.152], color(suit.tie), id, out);
    if let Some(vest) = suit.vest {
        let front = -0.15 - suit.belly;
        block([-0.14, -0.02, front], [0.14, 0.2, -0.13], color(vest), id, out);
        for k in 0..3 {
            let y = 0.02 + 0.06 * k as f32;
            block([-0.013, y, front - 0.008], [0.013, y + 0.022, front], color([196, 150, 64]), id, out);
        }
    }
    for s in [-1.0f32, 1.0] {
        bar([s * 0.03, 0.17, -0.156], [s * 0.1, TORSO - 0.01, -0.156], 0.05, 0.014, jacket, id, out);
        if let Some(trim) = suit.trim {
            bar([s * 0.012, 0.16, -0.165], [s * 0.078, TORSO, -0.165], 0.014, 0.008, color(trim), id, out);
        }
        bar([s * 0.07, TORSO - 0.03, -0.1], [s * 0.13, TORSO + 0.08, -0.07], 0.07, 0.03, jacket, id, out);
    }
    if let Some(hanky) = suit.pocket {
        block([0.1, 0.33, -0.16], [0.17, 0.39, -0.148], color(hanky), id, out);
    }
}

/// A box from `a` to `b`, `w` across and `d` thin the way `way` goes (square to `a` to `b`): a flat hand, a tablet.
#[allow(clippy::too_many_arguments)]
fn slab(a: V3, b: V3, way: V3, w: f32, d: f32, mat: Mat, id: u16, out: &mut Mesh) {
    let along = norm(sub(b, a));
    let mut t = sub(way, mul(along, dot(way, along)));
    if dot(t, t) < 1e-6 {
        t = cross(along, [1.0, 0.0, 0.0]);
    }
    let t = norm(t);
    let s = cross(along, t);
    let (s, t) = (mul(s, w / 2.0), mul(t, d / 2.0));
    let ring = |p: V3| [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(i, j): (f32, f32)| add(add(p, mul(s, i)), mul(t, j)));
    let (ea, eb) = (ring(a), ring(b));
    let mid = mul(add(a, b), 0.5);
    for k in 0..4 {
        out.push(quad([ea[k], ea[(k + 1) % 4], eb[(k + 1) % 4], eb[k]], mid, mat, id));
    }
    out.push(quad(ea, mid, mat, id));
    out.push(quad(eb, mid, mat, id));
}

/// A hand at the end of a forearm that runs `along`, doing what `grip` says: open along it (as the call and the strut have
/// them), a fist, a finger pointing on, or flat with its palm the way it says, the fingers up (along the forearm where up's the
/// way the palm faces).
fn fingers(grip: Grip, hand: V3, along: V3, skin: Mat, id: u16, out: &mut Mesh) {
    match grip {
        Grip::Open => bar(hand, add(hand, mul(along, 0.09)), 0.075, 0.05, skin, id, out),
        Grip::Fist | Grip::Call => {
            let c = add(hand, mul(along, 0.04));
            block(sub(c, [0.04; 3]), add(c, [0.04; 3]), skin, id, out);
        }
        Grip::Point => {
            let c = add(hand, mul(along, 0.035));
            block(sub(c, [0.035; 3]), add(c, [0.035; 3]), skin, id, out);
            bar(add(c, mul(along, 0.03)), add(c, mul(along, 0.11)), 0.022, 0.022, skin, id, out);
        }
        Grip::Palm(way) => {
            let w = norm(way);
            let up = if w[1].abs() > 0.7 { along } else { [0.0, 1.0, 0.0] };
            let mut up = sub(up, mul(w, dot(up, w)));
            if dot(up, up) < 1e-6 {
                up = [0.0, 0.0, -1.0];
            }
            slab(hand, add(hand, mul(norm(up), 0.1)), w, 0.08, 0.025, skin, id, out);
        }
    }
}

/// What's in hand `side` (`Held`'s), at the end of its forearm.
fn holding(what: Held, b: &Body, side: usize, id: u16, out: &mut Mesh) {
    let (elbow, hand) = b.arms[side];
    let along = norm(sub(hand, elbow));
    let at = add(hand, mul(along, 0.04));
    let both = mul(add(add(b.arms[0].1, mul(norm(sub(b.arms[0].1, b.arms[0].0)), 0.04)), at), 0.5);
    let two = b.held[1 - side] == Some(what);
    let mid = if two { both } else { at };
    let dark = color([24, 24, 28]);
    match what {
        Held::Mic => {
            bar(sub(at, [0.0, 0.07, 0.0]), add(at, [0.0, 0.08, 0.0]), 0.035, 0.035, dark, id, out);
            block(add(at, [-0.032, 0.08, -0.032]), add(at, [0.032, 0.14, 0.032]), color([70, 70, 78]), id, out);
        }
        Held::Tablet => {
            block(add(mid, [-0.15, -0.1, -0.01]), add(mid, [0.15, 0.1, 0.012]), color([60, 60, 70]), id, out);
            block(add(mid, [-0.13, -0.085, -0.02]), add(mid, [0.13, 0.085, -0.01]), color([200, 230, 255]).unlit(), id, out);
        }
        Held::Binder => block(add(at, [-0.11, -0.15, -0.03]), add(at, [0.11, 0.15, 0.03]), dark, id, out),
        Held::Hanky => block(add(at, [-0.06, -0.13, -0.006]), add(at, [0.06, 0.0, 0.006]), color([214, 30, 40]), id, out),
        Held::Plate => {
            block(add(at, [-0.16, 0.0, -0.16]), add(at, [0.16, 0.025, 0.16]), color([196, 150, 64]), id, out);
            block(add(at, [-0.12, 0.025, -0.12]), add(at, [0.12, 0.03, 0.12]), color([140, 20, 36]), id, out);
        }
        Held::Pole => {
            let (from, to) = (add(mid, [0.0, -0.05, 0.4]), add(mid, [0.0, 0.3, -2.0]));
            bar(from, to, 0.04, 0.04, color([120, 80, 40]), id, out);
            block(add(to, [-0.12, -0.38, -0.12]), add(to, [0.12, -0.02, 0.12]), color([150, 24, 40]), id, out);
        }
        Held::Teapot => {
            // The teapot cradled on the forearm: a white body, its lid and knob, a spout out to one side and a handle to the other.
            let foot = if two { add(both, [0.0, -0.02, 0.0]) } else { pms_draw::solid::lerp(elbow, hand, 0.6) };
            let pot = color([236, 236, 232]);
            block(add(foot, [-0.15, 0.0, -0.12]), add(foot, [0.15, 0.2, 0.12]), pot, id, out);
            block(add(foot, [-0.09, 0.2, -0.08]), add(foot, [0.09, 0.24, 0.08]), pot, id, out);
            block(add(foot, [-0.025, 0.24, -0.025]), add(foot, [0.025, 0.28, 0.025]), pot, id, out);
            bar(add(foot, [-0.13, 0.06, 0.0]), add(foot, [-0.27, 0.2, 0.0]), 0.04, 0.04, pot, id, out);
            bar(add(foot, [0.14, 0.15, 0.0]), add(foot, [0.22, 0.07, 0.0]), 0.03, 0.03, pot, id, out);
        }
        Held::Pickaxe => {
            let top = add(mid, [0.0, 0.45, 0.05]);
            bar(add(mid, [0.0, -0.3, -0.03]), top, 0.04, 0.04, color([120, 80, 40]), id, out);
            bar(add(top, [-0.26, -0.06, 0.0]), add(top, [0.26, -0.06, 0.0]), 0.05, 0.04, color([110, 110, 118]), id, out);
        }
    }
}

/// A mic on its own (tossed through the air) at `at`, turned end over end by `spin` (radians).
pub(super) fn mic_at(at: V3, spin: f32, id: u16, out: &mut Mesh) {
    let way = [spin.sin(), spin.cos(), 0.0];
    bar(sub(at, mul(way, 0.07)), add(at, mul(way, 0.08)), 0.035, 0.035, color([24, 24, 28]), id, out);
    let head = add(at, mul(way, 0.11));
    block(sub(head, [0.032; 3]), add(head, [0.032; 3]), color([70, 70, 78]), id, out);
}

/// His headphones, `on` of the way from round his neck to on his ears: two cups and the band between them.
fn cans(b: &Body, on: f32, id: u16, out: &mut Mesh) {
    let head = |p: V3| add(b.neck(), turn(p, [b.nod, b.yaw, b.tilt]));
    let lerp = pms_draw::solid::lerp;
    let ear = |s: f32| lerp(b.on_torso([s * 0.12, TORSO + 0.03, 0.04]), head([s * 0.145, 0.15, 0.01]), on);
    let top = lerp(b.on_torso([0.0, TORSO + 0.07, 0.13]), head([0.0, 0.33, 0.01]), on);
    let (black, lime) = (color([20, 20, 24]), color([150, 214, 44]));
    for s in [-1.0f32, 1.0] {
        let c = ear(s);
        block(add(c, [-0.022, -0.045, -0.045]), add(c, [0.022, 0.045, 0.045]), black, id, out);
        block(add(c, [s * 0.022 - 0.006, -0.04, -0.04]), add(c, [s * 0.022 + 0.006, 0.04, 0.04]), lime, id, out);
        bar(c, top, 0.02, 0.025, black, id, out);
    }
}

/// A head, its chin at the origin, facing -z: a box of a face, eyes (or shades), a nose, a mouth as open as `b.mouth` says (a
/// grin of teeth when it's shut, for him), and hair, blown back by `wind`. Its eyes shut as far as `b.blink` says; a hard hat
/// if `b.hat`; and the preachers' grin, cheeks and headset where `who` has them.
fn head(who: &Who, b: &Body, wind: f32, shades: bool) -> Mesh {
    let mouth = b.mouth;
    let mut out = Mesh::new();
    let id = 0;
    let him = who.dress.is_none();
    let (hw, ht, hd) = if him { (0.125, 0.27, 0.13) } else { (0.105, 0.25, 0.115) };
    let mut part = Mesh::new();
    block([-hw, 0.0, -hd], [hw, ht, hd], color(who.skin), id, &mut part);
    // The eyes, or the shades: his mirrored.
    if shades {
        let lens = if him { textured(lenses) } else { color([12, 12, 16]) };
        block([-hw - 0.005, ht * 0.52, -hd - 0.02], [hw + 0.005, ht * 0.68, -hd - 0.005], lens, id, &mut part);
        block([-hw * 0.7, ht * 0.62, -hd - 0.025], [-hw * 0.45, ht * 0.66, -hd - 0.02], color([230, 236, 255]).unlit(), id, &mut part);
    } else {
        for (e, s) in [-1.0f32, 1.0].into_iter().enumerate() {
            let shut = b.blink[e].clamp(0.0, 1.0);
            let (lo, hi) = if shut > 0.0 {
                let half = (ht * 0.05 * (1.0 - shut)).max(0.003);
                (ht * 0.6 - half, ht * 0.6 + half)
            } else {
                (ht * 0.55, ht * 0.65)
            };
            block([s * hw * 0.45 - 0.017, lo, -hd - 0.008], [s * hw * 0.45 + 0.017, hi, -hd], color([20, 16, 20]), id, &mut part);
            block([s * hw * 0.45 - 0.03, ht * 0.71, -hd - 0.01], [s * hw * 0.45 + 0.03, ht * 0.75, -hd], color(who.brows.unwrap_or(who.hair)), id, &mut part);
        }
    }
    block([-0.018, ht * 0.38, -hd - 0.035], [0.018, ht * 0.56, -hd], color(pms_draw::solid::shade(who.skin, 0.85)), id, &mut part);
    // The mouth.
    let open = 0.012 + 0.04 * mouth;
    let mw = if him { 0.06 } else { 0.04 };
    let my = ht * 0.22;
    if who.grin && mouth < 0.3 {
        block([-0.068, my, -hd - 0.01], [0.068, my + 0.027, -hd], color([255, 255, 250]).unlit(), id, &mut part);
    } else if him && mouth < 0.3 {
        block([-mw, my, -hd - 0.008], [mw, my + 0.035, -hd], color([250, 250, 246]), id, &mut part);
    } else {
        block([-mw, my, -hd - 0.008], [mw, my + open, -hd], color(if him { [90, 20, 30] } else { who.lips }), id, &mut part);
    }
    if let Some(c) = who.cheeks {
        for s in [-1.0f32, 1.0] {
            block([s * hw * 0.62 - 0.026, ht * 0.28, -hd - 0.005], [s * hw * 0.62 + 0.026, ht * 0.42, -hd], color(c), id, &mut part);
        }
    }
    if who.headset {
        let band = color([226, 196, 170]);
        bar([-hw - 0.006, ht * 0.62, 0.0], [-hw - 0.006, ht * 0.32, -hd * 0.7], 0.012, 0.012, band, id, &mut part);
        bar([-hw - 0.006, ht * 0.32, -hd * 0.7], [-0.05, my + 0.012, -hd - 0.012], 0.012, 0.012, band, id, &mut part);
        block([-0.062, my, -hd - 0.024], [-0.04, my + 0.022, -hd - 0.006], band, id, &mut part);
    }
    // The hair.
    let hair = color(who.hair);
    let back = 0.08 * wind;
    match who.style {
        Hair::Quiff => {
            block([-hw - 0.01, ht * 0.85, -hd - 0.01], [hw + 0.01, ht + 0.05, hd + 0.01], hair, id, &mut part);
            block([-hw * 0.8, ht + 0.02, -hd - 0.04], [hw * 0.6, ht + 0.09, -hd + 0.07], hair, id, &mut part);
            block([-hw - 0.012, ht * 0.5, -hd * 0.3], [hw + 0.012, ht * 0.9, hd + 0.012], hair, id, &mut part);
        }
        Hair::Long => {
            block([-hw - 0.012, ht * 0.8, -hd - 0.012], [hw + 0.012, ht + 0.03, hd + 0.012], hair, id, &mut part);
            bar([0.0, ht * 0.85, hd * 0.6], [0.0, -0.16 + back * 0.5, hd + 0.05 + back * 2.5], hw * 2.3, 0.07, hair, id, &mut part);
        }
        Hair::Curly => {
            block([-hw - 0.06, ht * 0.45, -hd + 0.01], [hw + 0.06, ht + 0.1, hd + 0.08 + back], hair, id, &mut part);
            block([-hw - 0.04, ht * 0.75, -hd - 0.015], [hw + 0.04, ht + 0.07, -hd + 0.03], hair, id, &mut part);
        }
        Hair::Bob => {
            block([-hw - 0.015, ht * 0.15, -hd * 0.2], [hw + 0.015, ht + 0.03, hd + 0.02 + back * 0.6], hair, id, &mut part);
            block([-hw - 0.015, ht * 0.78, -hd - 0.02], [hw + 0.015, ht + 0.03, -hd * 0.2], hair, id, &mut part);
        }
        Hair::Short => {
            // A short cut: close at the back and the sides, a recessed hairline at the temples, sideburns; on top a little volume
            // swept from a parting on his left, lifted at the front.
            block([-hw - 0.008, ht * 0.88, -hd * 0.6], [hw + 0.008, ht + 0.03, hd + 0.008], hair, id, &mut part);
            block([-hw - 0.006, ht * 0.45, hd * 0.2], [hw + 0.006, ht * 0.9, hd + 0.008], hair, id, &mut part);
            block([-hw - 0.006, ht * 0.62, -hd * 0.3], [hw + 0.006, ht * 0.9, hd * 0.3], hair, id, &mut part);
            for s in [-1.0f32, 1.0] {
                let (a, z) = (s * (hw + 0.006), s * (hw - 0.01));
                block([a.min(z), ht * 0.48, -hd * 0.42], [a.max(z), ht * 0.7, -hd * 0.18], hair, id, &mut part);
            }
            block([-hw * 0.8, ht * 0.86, -hd - 0.012], [hw * 0.8, ht + 0.03, -hd * 0.55], hair, id, &mut part);
            block([-hw * 0.88, ht + 0.025, -hd - 0.025], [hw * 0.32, ht + 0.07, hd * 0.4], hair, id, &mut part);
            block([hw * 0.46, ht + 0.02, -hd - 0.012], [hw + 0.006, ht + 0.045, hd * 0.3], hair, id, &mut part);
            block([-hw * 0.86, ht + 0.045, -hd - 0.05], [hw * 0.12, ht + 0.095, -hd * 0.45], hair, id, &mut part);
        }
        Hair::Mop => {
            // A big round mop of tight curls: a dark mass round the back, the sides and the top, clear of the face and down over
            // the ears a little, wider than the head, and lumps of curls standing proud all over it, uneven in size and in how
            // far out they stand, so that its outline is bumpy and round.
            let mid = [0.0, ht * 0.78, hd * 0.15];
            let (rx, ry, rz) = (hw + 0.12, 0.21, hd + 0.11);
            block([-rx + 0.03, ht * 0.38, -hd * 0.4], [rx - 0.03, ht + 0.12, hd + 0.1 + back * 0.3], hair, id, &mut part);
            block([-rx + 0.08, ht + 0.04, -hd * 0.55], [rx - 0.08, ht + 0.17, hd + 0.06], hair, id, &mut part);
            block([-hw - 0.03, ht * 0.86, -hd - 0.035], [hw + 0.03, ht + 0.11, -hd * 0.4], hair, id, &mut part);
            // Rings of lumps from over the ears to the crown: (how high up the ball, how many round).
            let mut n = 0u32;
            for (up, count) in [(-22.0f32, 10), (8.0, 12), (36.0, 11), (62.0, 7), (90.0, 1)] {
                let e = up.to_radians();
                for k in 0..count {
                    n += 1;
                    let way = (k as f32 + if count % 2 == 0 { 0.5 } else { 0.0 }) / count as f32 * std::f32::consts::TAU;
                    // Not over the face: the front's lumps start above the forehead.
                    let front = way.cos();
                    if up < 30.0 && front > 0.45 {
                        continue;
                    }
                    let lump = |salt: u32| ((n * 2_654_435_761u32.wrapping_add(salt * 40_503)).rotate_left(7) % 1000) as f32 / 1000.0;
                    let out_by = 1.0 + 0.1 * lump(1);
                    let c = add(mid, [rx * e.cos() * way.sin() * out_by, ry * e.sin() * out_by, -rz * e.cos() * front * out_by]);
                    let r = 0.032 + 0.018 * lump(2);
                    block(sub(c, [r, r * 0.9, r]), add(c, [r, r * 0.9, r]), hair, id, &mut part);
                }
            }
        }
    }
    if b.hat {
        let (yellow, lamp) = (color([250, 200, 40]), color([255, 240, 200]).unlit());
        block([-hw - 0.03, ht, -hd - 0.03], [hw + 0.03, ht + 0.12, hd + 0.03], yellow, id, &mut part);
        block([-hw - 0.05, ht, -hd - 0.07], [hw + 0.05, ht + 0.025, hd + 0.05], yellow, id, &mut part);
        block([-0.03, ht + 0.04, -hd - 0.05], [0.03, ht + 0.09, -hd - 0.03], lamp, id, &mut part);
    }
    out.extend(part);
    out
}

/// Gives every face of `mesh` the id `id`: one line round all of it.
pub(super) fn ided(mut mesh: Mesh, id: u16) -> Mesh {
    for f in &mut mesh {
        f.id = id;
    }
    mesh
}

// --- The call ------------------------------------------------------------------------------------------------------------------

/// What his hands do as he talks: by them, then up and open, wide (a chip as big as a pizza), pointing at Max, a thumb up.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Gesture {
    Rest,
    Open,
    Wide,
    Point,
    Thumb,
}

fn arms_for(g: Gesture) -> [(V3, V3); 2] {
    let both = |e: V3, h: V3| [([-e[0], e[1], e[2]], [-h[0], h[1], h[2]]), (e, h)];
    let rest: (V3, V3) = ([0.3, 1.12, 0.0], [0.3, 0.88, -0.06]);
    match g {
        Gesture::Rest => both(rest.0, rest.1),
        Gesture::Open => both([0.34, 1.16, -0.1], [0.3, 1.38, -0.3]),
        Gesture::Wide => both([0.42, 1.2, -0.12], [0.5, 1.32, -0.32]),
        Gesture::Point => [([-rest.0[0], rest.0[1], rest.0[2]], [-rest.1[0], rest.1[1], rest.1[2]]), ([0.3, 1.26, -0.2], [0.14, 1.42, -0.55])],
        Gesture::Thumb => [([-rest.0[0], rest.0[1], rest.0[2]], [-rest.1[0], rest.1[1], rest.1[2]]), ([0.36, 1.2, -0.12], [0.3, 1.52, -0.22])],
    }
}

/// His gesture `ms` into the call: by his sides while Max asks, and from one to another as he answers, every 900 ms or so.
fn gesture(ep: &Episode, ms: i64) -> Gesture {
    match line_at(ms) {
        Some((Line::Say(_) | Line::Wang | Line::Jettison | Line::Outside, at)) => {
            const ALL: [Gesture; 4] = [Gesture::Open, Gesture::Wide, Gesture::Point, Gesture::Thumb];
            if at < 150 {
                return Gesture::Rest;
            }
            ALL[(hash2(ep.seed ^ 0x6e57, ((ms - at) / 100 + at / 900) as u32) % 4) as usize]
        }
        _ => Gesture::Rest,
    }
}

/// His arms `ms` into the call: eased from the last gesture to this one over 220 ms.
fn arms_at(ep: &Episode, ms: i64) -> [(V3, V3); 2] {
    let now = gesture(ep, ms);
    // When this gesture began: back a step at a time to where it was something else.
    let mut from = ms - ms.rem_euclid(100);
    while from > ms - 1000 && gesture(ep, from - 100) == now {
        from -= 100;
    }
    let before = gesture(ep, from - 100);
    let k = ease_out(through(ms - from, 220));
    let (a, b) = (arms_for(before), arms_for(now));
    let mix = |p: V3, q: V3| pms_draw::solid::lerp(p, q, k);
    [(mix(a[0].0, b[0].0), mix(a[0].1, b[0].1)), (mix(a[1].0, b[1].0), mix(a[1].1, b[1].1))]
}

/// Renders `faces` into the rows `top` to `bottom` of `img` through `cam` (made for a frame twice their size), over what's
/// there, with a line round each person, and halved down: on `plates`' graphics card, where it has one and can (with no blobs,
/// which it doesn't draw), by solid where not.
fn render(img: &mut Img, top: i32, bottom: i32, faces: &[Face], cam: &Cam, blobs: &[(V3, f32, Rgb)], plates: &mut Studio) {
    let (w, h) = (img.w, (bottom - top).max(0) as usize);
    if w == 0 || h == 0 {
        return;
    }
    super::spent::three_d(|| {
        let faces = jacketed(faces);
        if blobs.is_empty() && plates.people(img, top.max(0) as usize, h, &faces, cam, 0.6) {
            return;
        }
        let mut fr = Frame::new(w * 2, h * 2, |x, y| img.get(x as i32 / 2, top + y as i32 / 2));
        fr.draw(&faces, cam, 0.6, &Ctx { eye: cam.basis().0, ..Ctx::default() });
        for (p, r, c) in blobs {
            fr.blob(cam, *p, *r, *c);
        }
        fr.outline(1.0);
        for (i, c) in fr.halved(w, h).into_iter().enumerate() {
            img.set((i % w) as i32, top + (i / w) as i32, c);
        }
    });
}

/// His room behind him: a wall, a shelf, NOVID's poster, and a lamp glowing; and what the call's showing of it.
fn office(img: &mut Img, lay: &Lay, top: i32, bottom: i32) {
    let (w, u) = (lay.w, lay.u);
    img.rect_v(0, top, w, bottom - top, [64, 70, 96], [30, 32, 46]);
    let tall = bottom - top;
    img.rect(0, top + tall * 62 / 100, w, u.max(1), [120, 84, 50]);
    // The poster, on the left, its paper white, the company's mark and its name on it; and under it, on the wall, the stock's
    // symbol, in the ticker's face and its green for up.
    let pw = (w / 4).max(6);
    let ph = (tall * 2 / 5).max(5);
    let (px, py) = (w / 10, top + tall / 8);
    img.rect(px - 1, py - 1, pw + 2, ph + 2, [150, 156, 160]);
    img.rect(px, py, pw, ph, PAPER);
    poster(lay.fine(), pw, ph).draw(img, px, py);
    if lay.fine() {
        let cap = (ph as f32 * 0.11).max(5.0);
        let face = Letters::new(cap, cap * 0.2).tracked(cap * 0.06).cast(&NOVID_FACE);
        let sym = format!("${}", STOCKS[NOVID].sym);
        let (below, shelf) = (py + ph + 1, top + tall * 62 / 100);
        let (x, y) = (px + (pw - face.width(&sym) as i32) / 2, below + (shelf - below - cap.round() as i32) / 2);
        face.each(&sym, x + 1, y + 1, |x, y, a| img.mix(x, y, [0, 0, 0], a * 0.5));
        face.each(&sym, x, y, |x, y, a| img.mix(x, y, super::ticker::UP, a));
    }
    // The lamp, on the shelf on the right.
    let lx = w * 82 / 100;
    let ly = top + tall * 62 / 100;
    img.rect(lx - u, ly - 5 * u, 2 * u, 5 * u, [255, 120, 40]);
    img.rect(lx - u / 2, ly - 4 * u, u.max(1), u.max(1), [255, 220, 120]);
}

/// NOVID's poster: its paper, white; its green, a little lime, lighter at the top; and its ink, black.
const PAPER: Rgb = [248, 248, 245];
const LIME: Rgb = [150, 214, 44];
const LIME_LIGHT: Rgb = [186, 232, 92];
const NOVIDEO_INK: Rgb = [18, 18, 20];

/// The wordmark, after its first letter: that's a small n in the italic, as tall as these capitals, as a 1990s graphics card
/// maker's was.
const NAME_REST: &str = "OVIDEO";
/// The wordmark's face: a book serif at its regular weight, spaced out, as a graphics card maker's of the 1990s was set.
static NOVIDEO_FACE: Cast = Cast { role: "P&D's NOVID poster, its name", cuts: &[Cut::new("Times New Roman", 400, NORMAL), Cut::new("Georgia", 400, NORMAL)], track: 0.16 };
/// Its n's: the same, its italic.
static NOVIDEO_N_FACE: Cast = Cast { role: "P&D's NOVID poster, its name's n", cuts: &[Cut::new("Times New Roman", 400, NORMAL).italic(), Cut::new("Georgia", 400, NORMAL).italic()], track: 0.0 };
/// The symbol's, on the wall under the poster: the ticker's.
static NOVID_FACE: Cast = Cast { role: "P&D's NOVID symbol", cuts: &[Cut::new("Bahnschrift", 700, NORMAL), Cut::new("Arial", 700, NORMAL)], track: 0.02 };

/// What NOVID's poster has on it, `pw` by `ph`, over its white: its mark (a 1990s graphics card maker's, in the manner of the
/// day's 3D software marks: an eye across a green square, the half outside it drawn in black, the half inside cut out of the
/// green; ours is made up, heavy lidded, its iris on the square's right edge: a heavy liner swept into it in a long wing), and on
/// a feed, under it, its name, over a soft shadow, with room all round them (as that maker's own rules for its mark ask:
/// at least as much as its n is tall). On a set there's room for the mark alone. A feed's is made once and kept (`made`).
fn poster(fine: bool, pw: i32, ph: i32) -> Sprite {
    let make = || poster_drawn(fine, pw, ph, PUPIL);
    if fine { made((250, "novid poster".to_string(), pw * 4096 + ph, LIME, PAPER), make) } else { make() }
}

/// NOVID's poster drawn, its eye's pupil `pupil` as wide as the iris (`PUPIL`; others for looking at).
fn poster_drawn(fine: bool, pw: i32, ph: i32, pupil: f32) -> Sprite {
    let (w, h) = (pw as f32, ph as f32);
    let wide = 1.0 + EYE_REACH;
    if !fine {
        let mut s = Sprite::new(pw, ph);
        let side = (h * 0.8).min((w - 2.0) / wide);
        mark(&mut s, ((w - wide * side) / 2.0 + side, (h - side) / 2.0), side, pupil);
        return s;
    }
    crate::feed::fonts::passing(|| {
        let rest = |cap: f32| Letters::new(cap, (cap * 0.1).max(1.0)).tracked(cap * 0.2).cast(&NOVIDEO_FACE);
        let n = |cap: f32| Letters::new(cap, (cap * 0.1).max(1.0)).cast(&NOVIDEO_N_FACE).cased();
        // How much bigger the n's set than the capitals, for its ink to be as tall as theirs: its own measured, at a hundred
        // pixels. (In the feed's own letters, where the face isn't installed, it's a capital already.)
        let (mut ink_top, mut ink_foot) = (i32::MAX, i32::MIN);
        n(100.0).each("n", 0, 0, |_, y, a| {
            if a > 0.5 {
                (ink_top, ink_foot) = (ink_top.min(y), ink_foot.max(y));
            }
        });
        let n_k = if ink_foot >= ink_top { 100.0 / (ink_foot - ink_top + 1) as f32 } else { 1.0 };
        let name_wide = |cap: f32| n(cap * n_k).width("n") as f32 + rest(cap).tracking() + rest(cap).width(NAME_REST) as f32;
        // The name as wide as the mark, its capitals `c` of the square; a gap half their height between them; and room all round
        // as tall as they are (the n's height).
        let c = (wide / (name_wide(100.0) / 100.0)).min(0.3);
        let side = (w / (wide + 2.0 * c)).min(h / (1.0 + 1.5 * c + 2.0 * c));
        let cap = c * side;
        let (x0, y0) = ((w - wide * side) / 2.0, (h - side - 1.5 * cap) / 2.0);
        let mut words = Sprite::new(pw, ph);
        let (n_cap, y) = (cap * n_k, (y0 + side + 0.5 * cap).round());
        let x = ((w - name_wide(cap)) / 2.0).round() as i32;
        // The n on the capitals' baseline: its own capitals' top is above theirs by as much as it's bigger.
        let after = n(n_cap).each("n", x, (y + cap - n_cap).round() as i32, |x, y, a| words.lay(x, y, NOVIDEO_INK, a));
        rest(cap).each(NAME_REST, after + rest(cap).tracking().round() as i32, y as i32, |x, y, a| words.lay(x, y, NOVIDEO_INK, a));
        // The name over a soft shadow; the mark, without.
        let mut art = words.shadowed((cap * 0.06).round().max(1.0) as i32, (cap * 0.08).round().max(1.0) as i32, [0, 0, 0], 0.28);
        mark(&mut art, (x0 + side, y0), side, pupil);
        art
    })
}

/// A stroke: a run of points, each with how thick it is there (its half width), in a sprite's pixels.
type Stroke = Vec<(f32, f32, f32)>;

/// `n` points along `at` from 0 to 1, each with its half width.
fn run(n: usize, at: impl Fn(f32) -> (f32, f32, f32)) -> Stroke {
    (0..=n).map(|i| at(i as f32 / n as f32)).collect()
}

/// The mark on `s`: the eye's middle about `ex` (on the square's right edge), the square's top at `top`, `side` across: the
/// square green, light at the top and darker down, the eye cut out of it to the paper; out of it, the eye in black.
fn mark(s: &mut Sprite, at: (f32, f32), side: f32, pupil: f32) {
    mark_as(s, at, side, pupil, false);
}

/// The mark; `cut`, in the maker's manner of today rather than the 1990s': the same shapes, the eye out of the square in the
/// square's own green, and the eye in the square cut out of it, to whatever's under it.
fn mark_as(s: &mut Sprite, (ex, top): (f32, f32), side: f32, pupil: f32, cut: bool) {
    let (strokes, iris) = eye((ex, top), side, pupil);
    let green = |y: f32| mix(LIME_LIGHT, LIME, ((y - top) / side).clamp(0.0, 1.0));
    let square = |x: f32, y: f32| x >= ex - side && x < ex && y >= top && y < top + side;
    laid(s, &strokes, |x, y, on| match (square(x, y), on || iris(x, y), cut) {
        (true, true, false) => Some(PAPER),
        (true, true, true) => None,
        (true, false, _) => Some(green(y)),
        (false, true, false) => Some(NOVIDEO_INK),
        (false, true, true) => Some(green(y)),
        (false, false, _) => None,
    });
}

/// NOVIDEO's mark alone, `h` pixels tall, for its installer's window (pms-gui's novideo.rs), in the maker's manner of today
/// (`mark_as`'s `cut`): the eye out of the square green, the eye in it cut out, which on the window's black shows black. How wide
/// it is, and its pixels, BGRA, premultiplied: transparent where it's cut.
pub(super) fn mark_cut(h: usize) -> (usize, Vec<u8>) {
    let side = h as f32 * 0.84;
    let w = (side * (1.0 + EYE_REACH)).ceil() as usize + 2;
    let mut s = Sprite::new(w as i32, h as i32);
    mark_as(&mut s, (1.0 + side, (h as f32 - side) / 2.0), side, PUPIL, true);
    let mut px = vec![0u8; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            if let Some((c, k)) = s.seen(x as i32, y as i32) {
                let i = (y * w + x) * 4;
                let a = (k * 255.0).round();
                px[i..i + 4].copy_from_slice(&[(f32::from(c[2]) * k).round() as u8, (f32::from(c[1]) * k).round() as u8, (f32::from(c[0]) * k).round() as u8, a as u8]);
            }
        }
    }
    (w, px)
}

/// How big the eye is drawn, against the square.
const EYE_SIZE: f32 = 1.3;
/// How far the eye reaches out of the square to the right (its inner corner, and its shadow's start), against the square: the
/// poster centres the two together.
const EYE_REACH: f32 = 0.46 * EYE_SIZE + 0.02;
/// How wide the pupil is, against the iris: a little wider than at rest (dilated).
const PUPIL: f32 = 0.5;
/// The wing: where its top leaves the liner's (`u`, from 1 at the inner corner to -1 at the outer), where its tip is (left of the
/// eye's middle and over it, against the eye's size), and how steeply its top rises to the tip.
const WING: (f32, f32, f32, f32) = (-0.45, 0.7, 0.27, 0.45);
/// Whether the eye has its shadow over it, a sweep up and out past the wing (it can read as a brow).
const SHADOW: bool = true;

/// The eye, someone's right as we face them (its outer corner the left one, its wing sweeping into the square): open, the upper
/// lid low over a big iris, so it looks at you heavy lidded; a heavy liner along the lid swelling to the outer corner, its top
/// running on smoothly into a long sharp wing; a thin lower lid out under it, lashes along it, and over it all a dark sweep of
/// shadow up and out to a point. Its strokes, and whether a point's inked besides: the wing, and the iris's rim and pupil.
fn eye((ex, top): (f32, f32), side: f32, pupil: f32) -> (Vec<Stroke>, impl Fn(f32, f32) -> bool) {
    use std::f32::consts::PI;
    // The eye is drawn a little bigger than the square, its middle and its iris's on the square's right edge, a little under
    // its middle so the shadow over it fits in the square: half the iris in the square (dark), half out of it (green).
    let side = side * EYE_SIZE;
    let cy = top + side * (0.5 / EYE_SIZE + 0.11);
    let mx = ex;
    let half = side * 0.42;
    // The lids, `u` from 1, the inner corner (right), to -1, the outer (left), tilted up to the outer corner.
    let up = move |u: f32| cy - side * 0.25 * (1.0 - u * u) + side * 0.03 * u;
    let lo = move |u: f32| cy + side * 0.15 * (1.0 - u * u) + side * 0.03 * u;
    // The liner: along the upper lid from the inner corner, heavier as it goes, a little over the lid, as far as the wing takes
    // over from it (`from`).
    let liner = move |f: f32| side * (0.014 + 0.05 * f.powf(0.8));
    let (from, tip, rise) = (WING.0, (mx - side * WING.1, cy - side * WING.2), WING.3);
    let mut strokes = vec![run(40, |k| {
        let k = k * (1.0 - from) / 2.0;
        let u = 1.0 - 2.0 * k;
        let r = liner(k);
        (mx + u * half, up(u) - r * 0.55, r)
    })];
    // The wing, a shape rather than a stroke: its top runs on out of the liner's from past the lid's middle (`from`), as smooth
    // as it (a curve that leaves the liner's edge as it goes and comes to the tip rising); its underside's the liner's, along the
    // lid, as far as the outer corner, then straight to the tip, over the lower lid's end.
    // The liner's top edge: as far over its middle as it's thick, more where it slopes (a circle's edge, swept along it).
    let over_lid = move |u: f32| {
        let middle = |u: f32| up(u) - 0.55 * liner((1.0 - u) / 2.0);
        let slope = (middle(u + 0.01) - middle(u - 0.01)) / (0.02 * half);
        middle(u) - liner((1.0 - u) / 2.0) * (1.0 + slope * slope).sqrt()
    };
    let (xd, yd) = (mx + from * half, over_lid(from));
    let slope = (over_lid(from + 0.01) - over_lid(from - 0.01)) / (0.02 * half);
    let long = xd - tip.0;
    let under_lid = move |u: f32| up(u) + 0.45 * liner((1.0 - u) / 2.0);
    let corner = (mx - half, under_lid(-1.0));
    let wing = move |x: f32, y: f32| {
        if x <= tip.0 || x >= xd {
            return false;
        }
        // Across it from where it leaves the liner (0) to the tip (1); its top, as a Hermite curve: its height and slope at each end.
        let t = (xd - x) / long;
        let (t2, t3) = (t * t, t * t * t);
        let over = (2.0 * t3 - 3.0 * t2 + 1.0) * yd - (t3 - 2.0 * t2 + t) * slope * long + (3.0 * t2 - 2.0 * t3) * tip.1 - (t3 - t2) * rise * long;
        let under = if x >= corner.0 { under_lid((x - mx) / half) } else { corner.1 + (tip.1 - corner.1) * (corner.0 - x) / (corner.0 - tip.0) };
        y > over && y < under
    };
    // The lower lid: thin, from near the inner corner to the outer, heavier as it goes, then on out under the wing.
    let lid = move |u: f32| side * (0.005 + 0.007 * (0.92 - u) / 1.92);
    strokes.push(run(36, |k| {
        if k < 0.7 {
            let u = 0.92 - 1.92 * (k / 0.7);
            (mx + u * half, lo(u) + side * 0.008, lid(u))
        } else {
            let f = (k - 0.7) / 0.3;
            let (x0, y0) = (mx - half, lo(-1.0) + side * 0.008);
            let (x1, y1) = (mx - side * 0.54, cy - side * 0.08);
            (x0 + (x1 - x0) * f, y0 + (y1 - y0) * f, side * (0.012 * (1.0 - f) + 0.003))
        }
    }));
    // Lashes under the lower lid: three down and out under its outer half, longer as they go out; and three under its inner half.
    for i in 0..3 {
        let i = i as f32;
        // The inner three are the outer three as in a mirror; but the lid's thinner there, so they start a little lower, their bases'
        // tops on the lid's top edge, as the outer three's are.
        let base = side * 0.0165;
        for (u, a) in [(-0.2 - 0.27 * i, 2.0 + 0.1 * i), (0.2 + 0.27 * i, PI - 2.0 - 0.1 * i)] {
            let long = side * (0.07 + 0.012 * i);
            let by = if u < 0.0 { lo(u) + side * 0.015 } else { lo(u) + side * 0.008 - lid(u) + base };
            let bx = mx + u * half;
            strokes.push(run(5, |t| (bx + long * t * a.cos(), by + long * t * a.sin(), side * (0.013 * (1.0 - t) + 0.0035))));
        }
    }
    // The brow over it: from over the inner corner, its end there blunt, up and out in an arch, highest a little past its middle,
    // and down a little to a point past the wing.
    if SHADOW {
        strokes.push(run(40, |k| {
            let (x0, y0) = (mx + side * 0.46, cy - side * 0.24);
            let (x1, y1) = (mx - side * 0.64, cy - side * 0.35);
            let bow = side * 0.14 * (PI * k.powf(0.85)).sin();
            let r = side * (0.003 + 0.034 * (1.0 - k).powf(0.9) * (0.5 + 0.5 * (k / 0.35).min(1.0).sqrt()));
            (x0 + (x1 - x0) * k, y0 + (y1 - y0) * k.powf(1.4) - bow, r)
        }));
    }
    // The iris: big, its top under the upper lid and its bottom under the lower; a rim, and in it, past a ring of the other
    // colour, the pupil, a little wide (dilated), as big as most of the iris.
    let (ix, iy, ir) = (mx, cy - side * 0.05, side * 0.22);
    let iris = move |x: f32, y: f32| {
        let u = (x - mx) / half;
        // A thin gap under the liner and over the lower lid: out of the square, all three are green, and would run together.
        let gap = side * 0.03;
        if u.abs() >= 1.0 || y <= up(u) + gap || y >= lo(u) - gap * 0.5 {
            return false;
        }
        let d = ((x - ix).powi(2) + (y - iy).powi(2)).sqrt();
        d < ir && (d < ir * pupil || d > ir * (pupil + 0.17))
    };
    (strokes, move |x, y| wing(x, y) || iris(x, y))
}

/// `strokes` laid on `s`, worked out four by four in every pixel, so their edges are smooth: what `paint` makes of each quarter
/// pixel (where it is, and whether a stroke covers it; nothing, a hole), together.
fn laid(s: &mut Sprite, strokes: &[Stroke], paint: impl Fn(f32, f32, bool) -> Option<Rgb>) {
    const SUB: i32 = 4;
    let (w, h, q) = (s.w * SUB, s.h * SUB, SUB as f32);
    let mut on = vec![false; (w * h) as usize];
    for stroke in strokes {
        for pair in stroke.windows(2) {
            let ((ax, ay, ar), (bx, by, br)) = (pair[0], pair[1]);
            let r = ar.max(br);
            let (x0, x1) = (((ax.min(bx) - r) * q).floor().max(0.0) as i32, ((ax.max(bx) + r) * q).ceil().min(w as f32 - 1.0) as i32);
            let (y0, y1) = (((ay.min(by) - r) * q).floor().max(0.0) as i32, ((ay.max(by) + r) * q).ceil().min(h as f32 - 1.0) as i32);
            let (dx, dy) = (bx - ax, by - ay);
            let long = (dx * dx + dy * dy).max(1e-6);
            for yy in y0..=y1 {
                for xx in x0..=x1 {
                    let (px, py) = ((xx as f32 + 0.5) / q, (yy as f32 + 0.5) / q);
                    let t = (((px - ax) * dx + (py - ay) * dy) / long).clamp(0.0, 1.0);
                    let (nx, ny, rr) = (ax + dx * t - px, ay + dy * t - py, ar + (br - ar) * t);
                    if nx * nx + ny * ny <= rr * rr {
                        on[(yy * w + xx) as usize] = true;
                    }
                }
            }
        }
    }
    for y in 0..s.h {
        for x in 0..s.w {
            let (mut sum, mut n) = ([0f32; 3], 0);
            for sy in 0..SUB {
                for sx in 0..SUB {
                    let (fx, fy) = (x as f32 + (sx as f32 + 0.5) / q, y as f32 + (sy as f32 + 0.5) / q);
                    if let Some(c) = paint(fx, fy, on[((y * SUB + sy) * w + x * SUB + sx) as usize]) {
                        for (a, b) in sum.iter_mut().zip(c) {
                            *a += f32::from(b);
                        }
                        n += 1;
                    }
                }
            }
            if n > 0 {
                s.lay(x, y, sum.map(|v| (v / n as f32).round() as u8), n as f32 / (SUB * SUB) as f32);
            }
        }
    }
}

/// The call, `ms` into THE INTERVIEW: the window, his video (his room, him, his hands going), Max in the corner, who's saying
/// what under it, the controls; the link breaking up and freezing; and at the end, him getting up and going.
fn call(lay: &Lay, ep: &Episode, img: &mut Img, ms: i64, rows: i32, plates: &mut Studio) {
    let (w, u) = (lay.w, lay.u);
    let frozen = (FROZEN.0..FROZEN.1).contains(&ms);
    let bars = if frozen || (BLOCKS.0..BLOCKS.1).contains(&ms) { 1 } else if (BLOCKS.0 - 600..FROZEN.1 + 500).contains(&ms) { 2 } else { 3 + i32::from((ms / 1500) % 3 != 0) };
    title_bar(img, lay, bars);
    let p = lay.t;
    let (top, bottom) = (top_bar(lay), (rows - 7 * p).max(top_bar(lay) + p));
    controls(img, lay, bottom, rows, (ms - RING) / 1000, ms >= ENDED - 150);
    let s = lay.said();
    let _words = role(Role::Words);
    if ms >= ENDED {
        img.rect(0, top, w, bottom - top, [20, 24, 36]);
        let ended = t::SKIPY_ENDED.t();
        text(img, ended, lay.centered_said(ended), (top + bottom) / 2 - 2 * s, s, [200, 210, 230]);
        return;
    }
    // Frozen, the picture is the one from when it froze.
    let at = if frozen { FROZEN.0 } else { ms };
    office(img, lay, top, bottom);
    let speaking = matches!(line_at(at), Some((Line::Say(_) | Line::Wang | Line::Jettison | Line::Outside, _)));
    let mouth = if speaking && (at / 133) % 3 != 2 { 0.4 + 0.6 * ((at / 133) % 2) as f32 } else { 0.0 };
    let mouth = if frozen { 1.0 } else { mouth };
    let nod = 0.06 * ((at as f32) / 300.0).sin();
    let mut body = standing(arms_at(ep, at), nod, 0.05 * ((at as f32) / 700.0).sin(), mouth);
    // Getting up and going: up out of the picture.
    let gone = through(at - LEAVES, 400);
    body.pelvis[1] += gone * 0.8;
    for l in &mut body.legs {
        l.0[1] += gone * 0.8;
        l.1[1] += gone * 0.8;
        l.2[1] += gone * 0.8;
    }
    for a in &mut body.arms {
        a.0[1] += gone * 0.8;
        a.1[1] += gone * 0.8;
    }
    let mut faces = ided(person(&JETSUNG, &body, 1, 0.0, false), 1);
    // The chip as big as a pizza, when that's what he's saying.
    if matches!(line_at(at), Some((Line::Say(k), _)) if said(ep.n, Line::Say(k)) == t::SAY_2.t()) && gesture(ep, at) == Gesture::Wide {
        let mut chip = Mesh::new();
        block([-0.36, 1.2, -0.42], [0.36, 1.42, -0.36], color([40, 40, 46]), 2, &mut chip);
        block([-0.12, 1.26, -0.43], [0.12, 1.36, -0.42], color([255, 196, 50]), 2, &mut chip);
        faces.extend(chip);
    }
    let cam = Cam::new([0.0, 1.6, -0.95], [0.0, 1.5, 0.0], 44.0, w as usize * 2, (bottom - top).max(1) as usize * 2);
    render(img, top, bottom, &faces, &cam, &[], plates);
    // The link breaking up: blocks, some of them a step out of place.
    if (BLOCKS.0..BLOCKS.1).contains(&ms) {
        let b = (5 * u).max(3);
        let step = (ms / 66) as u32;
        for by in (top..bottom).step_by(b as usize) {
            for bx in (0..w).step_by(b as usize) {
                let h = hash2(step, (by * 977 + bx) as u32);
                let (sx, sy) = if h.is_multiple_of(7) { (bx + b, by) } else if h.is_multiple_of(11) { (bx, (by - b).max(top)) } else { (bx, by) };
                let c = img.get(sx + b / 2, sy + b / 2);
                let c = if h.is_multiple_of(13) { [c[1], c[0], c[2]] } else { c };
                img.rect(bx, by, b.min(w - bx), b.min(bottom - by), c);
            }
        }
    }
    // Max, in the corner.
    let (vw, vh) = ((w / 4).max(8), ((bottom - top) / 3).max(6));
    let asking = matches!(line_at(ms), Some((Line::Ask(_) | Line::AskWang | Line::AskName, _)));
    self_view(img, lay.right - vw - u, top + u, vw, vh, asking, ms);
    // Frozen: the banner, and the wheel going round.
    if frozen {
        let said = t::SKIPY_LAG.t();
        img.rect_mix(0, top, w, 7 * p, [40, 30, 0], 0.75);
        text(img, said, lay.centered_t(said), top + p, p, [255, 220, 60]);
        let (cx, cy, r) = (w as f32 / 2.0, (top + bottom) as f32 / 2.0, 3.0 * u as f32);
        let lit = (ms / 66) % 8;
        for k in 0..8 {
            let a = k as f32 / 8.0 * std::f32::consts::TAU;
            img.rect((cx + a.cos() * r) as i32, (cy + a.sin() * r) as i32, u, u, if k == lit { WHITE } else { [120, 120, 130] });
        }
    }
    // Who's saying what: Max in yellow, Jetsung in white, along the bottom of the video.
    if let Some((line, _)) = line_at(ms) {
        let words = if frozen { "...".to_string() } else { said(ep.n, line).to_string() };
        let max = matches!(line, Line::Ask(_) | Line::AskWang | Line::AskName);
        let lines = pk::lines(&words);
        let y0 = bottom - s - lines.len() as i32 * 6 * s;
        for (k, l) in lines.iter().enumerate() {
            text_edged(img, l, lay.centered_said(l), y0 + k as i32 * 6 * s, s, if max { [255, 226, 60] } else { WHITE }, INK);
        }
    }
    if ms >= ENDED - 100 {
        img.wash(WHITE, 0.2);
    }
}

// --- The strut -----------------------------------------------------------------------------------------------------------------

/// The studio's floor: checks, as the set's, and the red runway down its middle.
fn floor(_: &Ctx, _: [i32; 2], _u: f32, _v: f32, o: V3) -> Rgb {
    if o[0].abs() < 1.1 {
        let edge = o[0].abs() > 1.0;
        return if edge { [255, 196, 60] } else { [196, 26, 34] };
    }
    let (a, b) = ((o[0] * 1.6 + 100.0) as i32, (o[2] * 1.6 + 100.0) as i32);
    if (a + b) & 1 == 0 { [44, 36, 52] } else { [226, 220, 232] }
}

/// The walls' bands, warm red, darker toward the top: flat faces, one a band, as they're most of the picture.
fn wall_band(k: usize) -> Mat {
    let f = k as f32 / 6.0;
    color([(246.0 - 120.0 * f) as u8, (100.0 - 70.0 * f) as u8, (40.0 - 14.0 * f) as u8])
}

/// The back wall's sign: P&D in gold on navy.
fn sign(_: &Ctx, _: [i32; 2], u: f32, v: f32, _o: V3) -> Rgb {
    let text = "P&D";
    let (cols, rows) = (11.0, 5.0);
    let (x, y) = ((u - 0.12) / 0.76 * cols, (1.0 - v - 0.12) / 0.76 * rows);
    if x >= 0.0 && y >= 0.0 && x < cols && y < rows {
        let (cx, cy) = (x as usize, y as usize);
        let (ch, rx) = (cx / 4, cx % 4);
        if rx < 3 && text.chars().nth(ch).is_some_and(|c| crate::tv::glyph(c)[cy] & (4 >> rx) != 0) {
            return [255, 204, 56];
        }
    }
    [12, 26, 78]
}

/// How far the studio's floor and walls go, toward us (-z, the way they walk) and away; its walls either side.
const STUDIO_NEAR: f32 = -24.0;
const STUDIO_FAR: f32 = 12.0;
const STUDIO_SIDE: f32 = 6.0;

/// The studio they walk into: the floor, the side walls, the back wall with its sign and the near one with another (the camera
/// going round them sees it), and lamps overhead.
fn studio() -> (Mesh, Vec<(V3, f32, Rgb)>) {
    let (near, far, side) = (STUDIO_NEAR, STUDIO_FAR, STUDIO_SIDE);
    let mut out = cube([-side, -0.1, near], [side, 0.0, far + 2.0], only(Side::Top, textured(floor)), false);
    for k in 0..6 {
        let (y0, y1) = (k as f32 * 0.75, (k + 1) as f32 * 0.75);
        out.extend(cube([-side - 0.1, y0, near], [-side, y1, far + 2.0], only(Side::Right, wall_band(k)), false));
        out.extend(cube([side, y0, near], [side + 0.1, y1, far + 2.0], only(Side::Left, wall_band(k)), false));
        out.extend(cube([-side, y0, far], [side, y1, far + 0.1], only(Side::Front, wall_band(k)), false));
        out.extend(cube([-side, y0, near - 0.1], [side, y1, near], only(Side::Back, wall_band(k)), false));
    }
    out.extend(cube([-2.2, 2.0, far - 0.1], [2.2, 3.6, far], only(Side::Front, textured(sign).unlit()), false));
    out.extend(cube([-2.2, 2.0, near], [2.2, 3.6, near + 0.1], only(Side::Back, textured(sign).unlit()), false));
    let rows = ((far - 2.0 - near) / 3.2) as usize;
    let lamps = (0..rows).flat_map(|k| [-2.0, 2.0].map(|x| ([x, 3.8, far - 2.0 - k as f32 * 3.2], 0.16, [255, 246, 214]))).collect();
    (out, lamps)
}

/// How long a stride takes in slow motion, in ms, and how far it goes, in metres.
const STRIDE_MS: f32 = 2000.0;
const STRIDE: f32 = 1.3;

/// The strut's camera `s` ms after the cut, with them at `gz`, for a picture `rw` by `rh`: in front of them, going back as they
/// come, a little slower, so that they grow; then low and close, looking up at him, going round from his left to his right;
/// then on foot, on somebody's shoulder, going all the way round them (`on_foot`).
fn shot(s: i64, gz: f32, rw: usize, rh: usize) -> Cam {
    if s < 5000 {
        let k = ease_out(s as f32 / 5000.0);
        let eye = [0.25 * ((s as f32) / 1800.0).sin(), 1.5, gz - 3.3 + 0.9 * k];
        Cam::new(eye, [0.0, 1.45, gz + 0.3], 52.0, rw, rh)
    } else if s < AROUND_FROM {
        let k = ease_out((s - 5000) as f32 / 5000.0);
        let eye = [0.8 - 1.6 * k, 0.35, gz - 1.7];
        Cam::new(eye, [0.0, 1.2, gz], 62.0, rw, rh).rolled(0.08 - 0.16 * k)
    } else {
        let (eye, at, roll, _) = on_foot(s, gz);
        Cam::new(eye, at, 58.0, rw, rh).rolled(roll)
    }
}

/// How far the camera on foot goes round from the middle of its round, how far in front of him that is (they walk a little
/// behind him: going by his side, it looks past them, not through them), how high it's carried, and how long its operator's
/// stride (two steps) takes.
const AROUND: f32 = 3.2;
const AROUND_AHEAD: f32 = 0.6;
/// How much slower than its average the camera on foot goes round in front of him and behind him, and quicker past his sides: at
/// its slowest, 1 - 2 x this of the average; at its quickest, 1 + 2 x this.
const AROUND_PACE: f32 = 0.35;
const SHOULDER: f32 = 1.62;
const OPERATOR_STRIDE_MS: f32 = 1100.0;

/// The camera on foot, `s` ms after the cut (from `AROUND_FROM`), with him at `gz`: going round him and them, from in front by
/// his left, then, in front of him again, backing off and looking up a little for RAY SEX (`RAY_SEX_LONG`), slow in front of him and behind him, quicker past his sides, where those walking beside him get between (going
/// round as evenly, he's hidden over half for 2.6 s of its 14; this way, 2 s), his chest in the middle of its picture, rising and falling a
/// little with each step and swaying, as a camera on a shoulder does. Where it is, where it looks, how far it's rolled, and how
/// far through a stride its operator is (0 to 1).
fn on_foot(s: i64, gz: f32) -> (V3, V3, f32, f32) {
    let k = ((s - AROUND_FROM) as f32 / AROUND_LONG as f32).clamp(0.0, 1.0);
    let tau = std::f32::consts::TAU;
    let a = tau * k - AROUND_PACE * (2.0 * tau * k).sin();
    let stride = (s - AROUND_FROM).max(0) as f32 / OPERATOR_STRIDE_MS;
    let step = (stride * 2.0 * tau).cos();
    let back = ease_out(((s - AROUND_FROM - AROUND_LONG) as f32 / BACK_OFF_MS).clamp(0.0, 1.0));
    let far = AROUND + BACK_OFF * back;
    let eye = [-far * a.sin(), SHOULDER + 0.02 * step, gz - AROUND_AHEAD - far * a.cos()];
    let drift = [0.04 * (s as f32 / 700.0).sin(), 0.03 * (s as f32 / 530.0).sin(), 0.0];
    (eye, add([0.0, 1.22 + LOOK_UP * back, gz], drift), 0.02 * (stride * tau).sin(), stride.fract())
}

/// Lines, each with how thick it is (a capsule round it): a body as its shadow needs it.
type Capsules = Vec<(V3, V3, f32)>;

/// The camera's operator as their shadow needs them, standing behind the camera on foot (at `eye`, looking at `at`) and to its
/// left, mid-stride as `stride` says (0 to 1), the camera on their right shoulder: lines, each with how thick it is (a capsule
/// round it). And the light behind them that throws it, a lamp on a stand.
fn operator(eye: V3, at: V3, stride: f32) -> (Capsules, V3) {
    let f = norm([at[0] - eye[0], 0.0, at[2] - eye[2]]);
    let r = [-f[2], 0.0, f[0]];
    let up = |p: V3, y: f32| [p[0], p[1] + y, p[2]];
    let head = add(sub([eye[0], 0.0, eye[2]], mul(f, 0.28)), mul(r, -0.12));
    let swing = 0.28 * (stride * std::f32::consts::TAU).sin();
    let feet = [add(head, add(mul(f, swing), mul(r, -0.11))), add(head, add(mul(f, -swing), mul(r, 0.11)))];
    let hip = up(head, 0.95);
    let (shoulder_l, shoulder_r) = (up(add(hip, mul(r, -0.2)), 0.48), up(add(hip, mul(r, 0.2)), 0.48));
    let body = vec![
        (add(hip, mul(r, -0.1)), up(feet[0], 0.05), 0.08),
        (add(hip, mul(r, 0.1)), up(feet[1], 0.05), 0.08),
        (up(hip, 0.05), up(hip, 0.5), 0.17),
        (up(head, SHOULDER), up(head, SHOULDER + 0.06), 0.11),
        (sub(eye, mul(f, 0.4)), eye, 0.1),
        (eye, add(eye, mul(f, 0.1)), 0.07),
        (shoulder_r, up(sub(eye, mul(f, 0.2)), -0.1), 0.055),
        (shoulder_l, up(sub(eye, mul(f, 0.05)), -0.06), 0.055),
    ];
    (body, up(sub(head, mul(f, 2.5)), 2.6))
}

/// How far apart the operator's shadow is worked out on the floor (`Shade`), before the pixels that see it look it up: its edge
/// is 6 cm soft, so this is fine enough.
const SHADE_CELL: f32 = 0.04;

/// The operator's shadow on the floor, worked out once a frame at the corners of `SHADE_CELL` squares over where it can be:
/// how lit each is, 0 to 1. Worked out at every pixel that sees the floor instead, it cost four times the studio's drawing.
struct Shade {
    lo: [f32; 2],
    n: [usize; 2],
    lit: Vec<f32>,
}

/// One capsule's shadow on the floor: from where one end's shadow is to where the other's is, as thick at each, and the
/// square it's within.
struct Thrown {
    a: [f32; 2],
    b: [f32; 2],
    ra: f32,
    rb: f32,
    lo: [f32; 2],
    hi: [f32; 2],
}

impl Shade {
    fn of(body: &[(V3, V3, f32)], light: V3) -> Shade {
        // Each capsule's shadow, as the lamp throws it on the floor: a capsule there too, from where each end's shadow is, as
        // thick at each as the lamp makes it there; and the square it's within.
        let under = |p: V3, thick: f32| {
            let k = light[1] / (light[1] - p[1]).max(0.05);
            ([light[0] + (p[0] - light[0]) * k, light[2] + (p[2] - light[2]) * k], thick * k)
        };
        let shadows: Vec<Thrown> = body
            .iter()
            .map(|(a, b, thick)| {
                let ((a, ra), (b, rb)) = (under(*a, *thick), under(*b, *thick));
                let lo = [0, 1].map(|i| a[i].min(b[i]) - ra.max(rb) - 0.1);
                let hi = [0, 1].map(|i| a[i].max(b[i]) + ra.max(rb) + 0.1);
                Thrown { a, b, ra, rb, lo, hi }
            })
            .collect();
        let lo = [0, 1].map(|i| shadows.iter().map(|s| s.lo[i]).fold(f32::MAX, f32::min));
        let hi = [0, 1].map(|i| shadows.iter().map(|s| s.hi[i]).fold(f32::MIN, f32::max));
        let n = [0, 1].map(|i| ((hi[i] - lo[i]) / SHADE_CELL).ceil().clamp(1.0, 400.0) as usize + 1);
        let mut lit = Vec::with_capacity(n[0] * n[1]);
        for j in 0..n[1] {
            for i in 0..n[0] {
                let p = [lo[0] + i as f32 * SHADE_CELL, lo[1] + j as f32 * SHADE_CELL];
                // How far inside the nearest shadow it is, softened over a few cm: the lamp's not a point.
                let mut edge = f32::MAX;
                for Thrown { a, b, ra, rb, lo: slo, hi: shi } in &shadows {
                    if p[0] < slo[0] || p[1] < slo[1] || p[0] > shi[0] || p[1] > shi[1] {
                        continue;
                    }
                    let (ab, ap) = ([b[0] - a[0], b[1] - a[1]], [p[0] - a[0], p[1] - a[1]]);
                    let long = ab[0] * ab[0] + ab[1] * ab[1];
                    let t = if long > 1e-9 { ((ap[0] * ab[0] + ap[1] * ab[1]) / long).clamp(0.0, 1.0) } else { 0.0 };
                    let gap = ((ap[0] - ab[0] * t).powi(2) + (ap[1] - ab[1] * t).powi(2)).sqrt();
                    edge = edge.min(gap - (ra + (rb - ra) * t));
                }
                lit.push(1.0 - 0.45 * (0.5 - edge / 0.06).clamp(0.0, 1.0));
            }
        }
        Shade { lo, n, lit }
    }

    /// How lit the floor is at (`x`, `z`): between the four corners round it.
    fn at(&self, x: f32, z: f32) -> f32 {
        let (u, v) = ((x - self.lo[0]) / SHADE_CELL, (z - self.lo[1]) / SHADE_CELL);
        if u < 0.0 || v < 0.0 || u >= (self.n[0] - 1) as f32 || v >= (self.n[1] - 1) as f32 {
            return 1.0;
        }
        let (i, j) = (u as usize, v as usize);
        let (fu, fv) = (u - i as f32, v - j as f32);
        let at = |i: usize, j: usize| self.lit[j * self.n[0] + i];
        let top = at(i, j) + (at(i + 1, j) - at(i, j)) * fu;
        let foot = at(i, j + 1) + (at(i + 1, j + 1) - at(i, j + 1)) * fu;
        top + (foot - top) * fv
    }
}

/// Shadows on the studio's floor as `cam` sees it in `back`: a soft dark under each of them (where they are, `feet`), and on
/// foot, the operator's, thrown ahead of the camera by the lamp behind them (`operator`).
fn floor_shadows(back: &mut Frame, cam: &Cam, w: usize, feet: &[V3], shadow: Option<(Capsules, V3)>) {
    const UNDER: f32 = 0.45;
    let shade = shadow.map(|(body, light)| Shade::of(&body, light));
    // Where on the floor the darks under them can be.
    let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
    for f in feet {
        for (i, v) in [f[0], f[2]].into_iter().enumerate() {
            lo[i] = lo[i].min(v - UNDER);
            hi[i] = hi[i].max(v + UNDER);
        }
    }
    // Each pixel's way out from the camera, as Cam::ray has it but not made a unit long (only where it meets the floor's
    // wanted): along a row, it moves on by the same each pixel.
    let (eye, r, u, f, big_f) = cam.basis();
    let (rw, rh) = cam.size();
    let step = mul(r, 1.0 / big_f);
    for (y, row) in back.c.chunks_mut(w).enumerate() {
        let mut d = add(add(f, mul(u, (rh / 2.0 - y as f32 - 0.5) / big_f)), mul(r, (0.5 - rw / 2.0) / big_f));
        if d[1] + step[1] * w as f32 > -1e-4 && d[1] > -1e-4 {
            continue;
        }
        for c in row.iter_mut() {
            let here = d;
            d = add(d, step);
            if here[1] > -1e-4 {
                continue;
            }
            let along = -eye[1] / here[1];
            let (x, z) = (eye[0] + here[0] * along, eye[2] + here[2] * along);
            if x.abs() > STUDIO_SIDE || !(STUDIO_NEAR..STUDIO_FAR).contains(&z) {
                continue;
            }
            let mut lit = 1.0f32;
            if (lo[0]..hi[0]).contains(&x) && (lo[1]..hi[1]).contains(&z) {
                for f in feet {
                    let near = ((x - f[0]).powi(2) + (z - f[2]).powi(2)) / (UNDER * UNDER);
                    if near < 1.0 {
                        lit *= 1.0 - 0.3 * (1.0 - near);
                    }
                }
            }
            if let Some(shade) = &shade {
                lit *= shade.at(x, z);
            }
            if lit < 1.0 {
                *c = c.map(|v| (f32::from(v) * lit) as u8);
            }
        }
    }
}

/// The strut, `s` ms after the cut: him in the middle and them either side, walking at us in slow motion, the wind in their
/// hair; a dolly back in front of them, then a low angle looking up; flashbulbs going, things blowing by, the lower third.
fn strut(lay: &Lay, img: &mut Img, s: i64, rows: i32, plates: &mut Studio) {
    let (w, u) = (lay.w, lay.u);
    let p = s as f32 / STRIDE_MS;
    let gz = 5.0 - STRIDE * p;
    let wind = 1.0 + 0.4 * ((s as f32) / 230.0).sin();
    let mut faces = Mesh::new();
    let him = walk(p, 1.0, 0.0);
    faces.extend(place(&ided(person(&JETSUNG, &him, 1, wind, s >= 1500), 1), [1.0; 3], [0.0; 3], [0.0, 0.0, gz]));
    for (k, (who, x, z, phase)) in ENTOURAGE.iter().enumerate() {
        let body = walk(p + phase, 0.2, 1.0);
        let wobble = 0.06 * ((s as f32) / 600.0 + k as f32).sin();
        faces.extend(place(&ided(person(who, &body, 2 + k as u16, wind, who.shades), 2 + k as u16), [0.97; 3], [0.0, wobble * 0.5, 0.0], [*x, 0.0, gz + z]));
    }
    let (w1, h1) = (w.max(1) as usize, rows.max(1) as usize);
    // The studio's only ever behind them: drawn at the screen's size, and them at twice it over it, and halved.
    super::spent::three_d(|| {
        let (room, lamps) = studio();
        let back_cam = shot(s, gz, w1, h1);
        let mut back = Frame::new(w1, h1, |_, _| [24, 22, 34]);
        back.draw(&room, &back_cam, 0.6, &Ctx::default());
        let mut feet = vec![[0.0, 0.0, gz]];
        feet.extend(ENTOURAGE.iter().map(|(_, x, z, _)| [*x, 0.0, gz + z]));
        let shadow = (s >= AROUND_FROM).then(|| {
            let (eye, at, _, stride) = on_foot(s, gz);
            operator(eye, at, stride)
        });
        floor_shadows(&mut back, &back_cam, w1, &feet, shadow);
        for (p, r, c) in &lamps {
            back.blob(&back_cam, *p, *r, *c);
        }
        for (i, c) in back.c.iter().enumerate() {
            img.set((i % w1) as i32, (i / w1) as i32, *c);
        }
    });
    render(img, 0, rows, &faces, &shot(s, gz, w1 * 2, h1 * 2), &[], plates);
    // Bills and confetti blowing by, slowly.
    for k in 0..14u32 {
        let speed = 0.004 + (hash2(k, 7) % 10) as f32 * 0.0006;
        let x = ((hash2(k, 8) % 1000) as f32 / 1000.0 + s as f32 * speed / 10.0).rem_euclid(1.2) - 0.1;
        let y = (hash2(k, 9) % 1000) as f32 / 1000.0 + 0.05 * ((s as f32) / 300.0 + k as f32).sin();
        let (px, py) = ((x * w as f32) as i32, (y * rows as f32) as i32);
        let flat = ((s / 120 + i64::from(k)) % 3) as i32;
        let c = if k % 3 == 0 { [90, 200, 110] } else { [[255, 214, 60], [255, 90, 160], [120, 200, 255]][(k % 3) as usize] };
        img.rect(px, py, (2 - flat).max(1) * u, u, c);
    }
    // Flashbulbs: the photographers, either side, all the way through.
    let mut white = 0.0f32;
    for k in 0..((SONG_FROM - CUT) / 250) as u32 {
        let at = i64::from(k) * 250 + i64::from(hash2(k, 11) % 200);
        if (at..at + 66).contains(&s) {
            let left = hash2(k, 12).is_multiple_of(2);
            let x = if left { (hash2(k, 13) % 20) as i32 * w / 100 } else { w - (hash2(k, 13) % 20) as i32 * w / 100 };
            let y = (10 + hash2(k, 14) % 50) as i32 * rows / 100;
            let r = 2 * u;
            for d in -r * 2..=r * 2 {
                img.add(x + d, y, WHITE, 1.0 - d.abs() as f32 / (2 * r) as f32);
                img.add(x, y + d, WHITE, 1.0 - d.abs() as f32 / (2 * r) as f32);
            }
            img.rect(x - r / 2, y - r / 2, r, r, WHITE);
            white = white.max(0.08);
        }
    }
    img.wash(WHITE, white.max(flash(s)));
    if s >= AROUND_FROM + AROUND_LONG {
        super::raysex::over(img, lay, s - AROUND_FROM - AROUND_LONG, rows);
    }
    // SLO-MO, top left, its dot blinking; and the lower third. On a feed, in its title safe area, at the package's size.
    if s >= 600 {
        let _words = role(Role::Words);
        let (p, x, y) = (lay.t, lay.left + lay.t, lay.top + lay.t);
        let tag = t::STRUT.t();
        img.rect(x, y, width(tag, p) + 5 * p, 7 * p, INK);
        if (s / 500) % 2 == 0 {
            img.rect(x + p, y + 2 * p, 2 * p, 2 * p, [255, 30, 30]);
        }
        text(img, tag, x + 4 * p, y + p, p, WHITE);
    }
    if let Some(k) = pk::slide(s - 1200, 6400) {
        pk::headline(img, lay, rows.min(lay.bottom) - pk::headline_tall(lay) - lay.t, [t::GUEST.t(), t::GUEST_FROM.t()], k, 0x0572);
    }
}

// --- Max, and NOVID ------------------------------------------------------------------------------------------------------------

/// Over Max at the desk (show.rs films him), `s` ms in: NOVID's quote across the top, and BUY BUY BUY stamped, the bulls
/// stampeding.
fn buy(lay: &Lay, ep: &Episode, img: &mut Img, s: i64, rows: i32) {
    let (w, u) = (lay.w, lay.u);
    img.wash(WHITE, flash(s));
    if s < 300 {
        return;
    }
    let q = ep.snap.quotes[NOVID];
    let said = format!("{} {}", q.sym, super::market::price_text(q.price));
    let p = lay.t;
    let foot = lay.top + 7 * p;
    img.rect(0, 0, w, foot, super::ticker::NAVY);
    img.rect(0, foot - p, w, p, super::ticker::GOLD);
    text(img, &said, lay.centered_t(&said), lay.top + p, p, WHITE);
    let words = pk::lines(t::VERDICT_BUY.t());
    let mid = foot + (rows - foot) / 2;
    if let Some(j) = (0..words.len()).rev().find(|j| s >= 400 + *j as i64 * 300) {
        let last = j + 1 == words.len();
        let most = if last { 3 } else { 2 };
        pk::stamp(img, lay, words[j], lay.stamp_fits(words[j], most), w / 2, mid, s - 400 - j as i64 * 300);
    }
    herd(img, Beast::Bull, s - 900, 1500, rows - u, u, 5, 1, ep.seed ^ 0xb0);
    img.wash(WHITE, pk::flashes(&[400, 700, 1000], s) * 0.5);
}

/// NOVID tanking, `s` ms after Max bought it: AFTER MAX SAID BUY:, its chart drawn up to his call and over the edge, the drop
/// stamped, and who could have known.
fn tank(lay: &Lay, ep: &Episode, img: &mut Img, s: i64, rows: i32) {
    let (w, u) = (lay.w, lay.u);
    img.rect_v(0, 0, w, rows, [40, 6, 10], [10, 2, 4]);
    for y in (7 * u..rows).step_by((4 * u) as usize) {
        img.rect(0, y, w, 1, [70, 20, 26]);
    }
    let top = pk::lines(t::TANK_1.t());
    let said = lay.said();
    for (k, l) in top.iter().enumerate() {
        let _words = role(Role::Words);
        text_edged(img, l, lay.centered_said(l), lay.top + said + k as i32 * 6 * said, said, WHITE, INK);
    }
    // The chart: up and up to his call, then down and off the bottom.
    let (x0, x1) = (lay.left + 2 * u, lay.right - 2 * u);
    let (y_top, y_bot) = (lay.top + top.len() as i32 * 6 * said + 3 * said, rows - u);
    let peak = 0.62;
    let at = |f: f32| -> f32 {
        let wig = ((hash(ep.seed ^ (f * 40.0) as u32) % 100) as f32 / 100.0 - 0.5) * 0.08;
        let v = if f < peak { 0.55 - 0.45 * (f / peak) + wig } else { 0.1 + 1.2 * ((f - peak) / (1.0 - peak)).powf(1.6) };
        y_top as f32 + v.clamp(0.0, 1.2) * (y_bot - y_top) as f32
    };
    let drawn = ease_out(through(s, 1400));
    let n = (x1 - x0).max(1);
    for i in 0..=((n as f32 * drawn) as i32) {
        let f = i as f32 / n as f32;
        let y = at(f) as i32;
        let x = x0 + i;
        let c = if f < peak { [40, 230, 80] } else { [255, 60, 50] };
        img.rect(x, y, 1.max(u), (u * 2).min(rows - y).max(0), c);
        img.rect_mix(x, y + 2 * u, 1, (y_bot - y - 2 * u).max(0), c, 0.25);
    }
    // Where he said it: an orange tag.
    if drawn > peak {
        let px = x0 + (n as f32 * peak) as i32;
        let py = at(peak) as i32;
        let _ticker = role(Role::Ticker);
        let said = t::TICK_BUY.with(&[("sym", &"")]);
        let said = said.trim_end();
        let tw = width(said, u) + 2 * u;
        let tx = (px - tw / 2).clamp(0, (w - tw).max(0));
        img.rect(tx, py + 3 * u, tw, 7 * u, super::ticker::ORANGE);
        text(img, said, tx + u, py + 4 * u, u, WHITE);
        img.rect(px, py + u, u, 2 * u, WHITE);
    }
    if s >= TANK_STAMP {
        let pct = 18 + (hash2(ep.seed, 0x7a2c) % 29) as i32;
        let word = format!("{} ▼{pct}%", ep.snap.quotes[NOVID].sym);
        let low = rows - pk::lines(t::TANK_2.t()).len() as i32 * 6 * u - u;
        // As big as fits across, and between the chart's top and the words under it: to a pixel on a feed.
        let du = if lay.fine() {
            (lay.t..=2 * u).rev().find(|du| chrome_extent(&word, *du) + 4 * u <= lay.room() && 5 * du + 4 * u <= low - y_top).unwrap_or(lay.t)
        } else {
            (1..=2).rev().find(|d| chrome_width(&word, d * u) + 2 * u <= w && (5 * d + 4) * u <= low - y_top).unwrap_or(1) * u
        };
        let mid = (y_top + low) / 2;
        burst(img, w as f32 / 2.0, mid as f32, rows as f32 * 0.16, rows as f32 * 0.3, 11, [200, 20, 20], ep.seed);
        pk::stamp(img, lay, &word, du, w / 2, mid, s - TANK_STAMP);
        img.wash(WHITE, flash(s - TANK_STAMP) * 0.6);
    }
    if s >= TANK_STAMP + 500 {
        let l = pk::lines(t::TANK_2.t());
        let _caption = role(Role::Caption);
        let d = lay.fit(&l, u);
        for (k, line) in l.iter().enumerate() {
            text_edged(img, line, lay.centered_px(line, d), rows - (l.len() - k) as i32 * 6 * u - u + 5 * (u - d) / 2, d, [255, 226, 60], INK);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// NOVID's poster, for looking at: as a feed has it (160 by 118) and four times as fine, each as raw RGB in
    /// `PMS_NOVID_PREVIEW` (a folder), named for its size and its pupil's width. Nothing without the folder.
    #[test]
    #[ignore = "writes pictures, for looking at"]
    fn novid_posters() {
        let Some(dir) = std::env::var_os("PMS_NOVID_PREVIEW") else { return };
        // `PMS_NOVID_PUPILS`, by commas: pupils as wide as that against the iris, in hundredths, `PUPIL`'s unless it says.
        let pupils: Vec<u32> = std::env::var("PMS_NOVID_PUPILS").unwrap_or_default().split(',').filter_map(|s| s.trim().parse().ok()).collect();
        let pupils = if pupils.is_empty() { vec![(PUPIL * 100.0).round() as u32] } else { pupils };
        for pupil in pupils {
            for k in [1, 4] {
                let (pw, ph) = (160 * k, 118 * k);
                let mut img = Img::new(pw as usize, ph as usize);
                img.rect(0, 0, pw, ph, PAPER);
                poster_drawn(true, pw, ph, pupil as f32 / 100.0).draw(&mut img, 0, 0);
                let rgb: Vec<u8> = img.px.chunks(4).flat_map(|p| [p[2], p[1], p[0]]).collect();
                std::fs::write(std::path::Path::new(&dir).join(format!("novid-{pw}x{ph}-{pupil}.rgb")), rgb).unwrap();
            }
        }
    }

    /// Jetsung's jacket, the room it reflects, in the call and the strut, drawn by solid and by the graphics card: `.rgb` files (the
    /// feed's size) in `PMS_JACKET_PREVIEW` (a folder). Nothing without the folder.
    #[test]
    #[ignore = "writes pictures, for looking at"]
    fn jacket_previews() {
        let Some(dir) = std::env::var_os("PMS_JACKET_PREVIEW") else { return };
        // The room as traced, if one's given (`cargo xtask room` writes one to target/room-src, its photograph and Lena as its
        // walls show her beside it); the missing texture's checks if not.
        if let Some(room) = std::env::var_os("PMS_JACKET_ROOM") {
            let room = std::path::PathBuf::from(room);
            let file = std::fs::read(&room).unwrap();
            let beside = |name: &str| std::fs::read(room.with_file_name(name)).ok();
            let taken = match (beside("photo.rgb"), beside("lena.rgb")) {
                (Some(photo), Some(lena)) => crate::novideo::hand_over(file, photo, lena),
                _ => crate::iss::earth::set_room(Some(file)),
            };
            assert!(taken, "a room as pms-livinginabox writes it");
        }
        let ep = Episode::new(9_000_000);
        // As the Media Pimper's card draws it (feed.rs): its letters smooth, in Windows' faces, for its size.
        let _fine = super::super::draw::fine_letters();
        let lay = Lay::feed(crate::feed::SCREEN_W, crate::feed::SCREEN_H, false);
        let mut on = pms_draw::straight::warp().ok().map(Studio::on);
        // On foot: in front by his left, behind him on his left, behind him, behind on his right, in front by his right.
        // Or when `PMS_JACKET_AT` says (ms, with commas between).
        let at: Vec<i64> = std::env::var("PMS_JACKET_AT").map(|v| v.split(',').filter_map(|m| m.trim().parse().ok()).collect()).unwrap_or_else(|_| vec![15_000, CUT + 2500, CUT + 5000, CUT + 7000, CUT + 12_500, CUT + 15_000, CUT + 17_000, CUT + 19_000, CUT + 21_500]);
        for ms in at {
            let rows = if (CUT..MAX_FROM).contains(&ms) { lay.h } else { lay.view };
            for (by, studio) in [("cpu", Some(&mut Studio::default())), ("gpu", on.as_mut())] {
                let Some(studio) = studio else { continue };
                let mut img = Img::new(lay.w as usize, lay.h as usize);
                draw(&lay, &ep, &mut img, ms, rows, studio);
                let rgb: Vec<u8> = img.px.chunks(4).flat_map(|p| [p[2], p[1], p[0]]).collect();
                std::fs::write(std::path::Path::new(&dir).join(format!("jacket-{ms}-{by}-{}x{}.rgb", lay.w, lay.h)), rgb).unwrap();
            }
        }
    }

    /// A checksum of everybody as the call and the strut build them: their faces' corners, normals and materials, each number
    /// rounded to a tenth of a millimetre (so that a last bit's difference in a sine doesn't count).
    fn people_sum() -> u64 {
        let (sheen, lenses): (pms_draw::solid::Tex, pms_draw::solid::Tex) = (sheen, lenses);
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        let mut eat = |v: i64| {
            for b in v.to_le_bytes() {
                h = (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
            }
        };
        let mut meshes = Vec::new();
        for i in 0..40 {
            let p = i as f32 / 40.0;
            for wind in [0.0, 1.4] {
                meshes.push(person(&JETSUNG, &walk(p, 1.0, 0.0), 1, wind, i % 2 == 0));
                for (k, (who, ..)) in ENTOURAGE.iter().enumerate() {
                    meshes.push(person(who, &walk(p + 0.25 * k as f32, 0.2, 1.0), 2 + k as u16, wind, who.shades));
                }
            }
        }
        for g in [Gesture::Rest, Gesture::Open, Gesture::Wide, Gesture::Point, Gesture::Thumb] {
            for mouth in [0.0, 0.4, 1.0] {
                meshes.push(person(&JETSUNG, &standing(arms_for(g), 0.05, -0.03, mouth), 1, 0.0, false));
            }
        }
        for f in meshes.iter().flatten() {
            for v in f.pts.iter().chain(f.obj.iter()).chain([&f.n]).flatten() {
                eat((v * 10_000.0).round() as i64);
            }
            let tex = match f.mat.tex {
                None => 0,
                Some(t) if std::ptr::fn_addr_eq(t, sheen) => 1,
                Some(t) if std::ptr::fn_addr_eq(t, lenses) => 2,
                Some(_) => 3,
            };
            eat(i64::from(f.mat.color[0]) | i64::from(f.mat.color[1]) << 8 | i64::from(f.mat.color[2]) << 16 | i64::from(f.mat.lit) << 24 | tex << 25);
            eat(i64::from(f.mat.param[0]) << 32 | i64::from(f.mat.param[1]));
            eat(i64::from(f.id));
        }
        h
    }

    /// The call's and the strut's people are as they were before the musical's moves were added to them, face for face.
    #[test]
    fn the_call_and_the_strut_look_as_they_did() {
        assert_eq!(people_sum(), 0x1d58_a449_4018_fcb0, "{:#x}", people_sum());
    }

    #[test]
    fn it_has_its_parts_in_order_and_says_no_relation_to_lo_wang() {
        assert!(LINES.windows(2).all(|w| w[0].2 == w[1].1), "one line after another");
        assert_eq!((LINES[0].1, LINES[LINES.len() - 1].2), (RING, CUT));
        assert!(LINES.iter().any(|(l, ..)| *l == Line::Wang));
        assert!(LINES.windows(2).any(|w| w[0].0 == Line::Wang && w[1].0 == Line::AskName), "the nickname right after Lo Wang");
        assert!(LINES.windows(2).any(|w| w[0].0 == Line::AskName && w[1].0 == Line::Jettison));
        assert!(t::SAY_WANG.t().replace('\n', " ").contains("LO WANG"));
        assert!(TITLE < RING && RING < BLOCKS.0 && FROZEN.1 < LEAVES && ENDED < CUT && CUT < MAX_FROM && MAX_TO < LONG);
        assert!((0..LONG).step_by(50).all(|ms| pace(ms) >= 15));
    }

    #[test]
    fn each_loop_asks_and_answers_differently() {
        let lines = |n: i64| [Line::Ask(0), Line::Ask(1), Line::Ask(2), Line::Say(0), Line::Say(1), Line::Say(2)].map(|l| said(n, l));
        for n in 0..50 {
            let l = lines(n);
            let asks: std::collections::HashSet<&str> = l[..3].iter().copied().collect();
            let says: std::collections::HashSet<&str> = l[3..].iter().copied().collect();
            assert_eq!((asks.len(), says.len()), (3, 3), "loop {n}");
        }
        let all: std::collections::HashSet<&str> = (0..20).flat_map(lines).collect();
        assert_eq!(all.len(), ASKS.len() + SAYS.len(), "and every line's said, over a few loops");
    }

    #[test]
    fn a_walk_keeps_a_foot_on_the_floor_and_its_legs_their_length() {
        for i in 0..40 {
            let b = walk(i as f32 / 40.0, 1.0, 1.0);
            let low = b.legs[0].2[1].min(b.legs[1].2[1]);
            assert!((low - ANKLE_UP).abs() < 1e-4, "{low}");
            for (hip, knee, ankle) in b.legs {
                let len = |a: V3, b: V3| dot(sub(a, b), sub(a, b)).sqrt();
                assert!((len(hip, knee) - THIGH_LONG).abs() < 1e-3 && (len(knee, ankle) - SHIN_LONG).abs() < 1e-3);
            }
        }
        // Each leg takes its turn in front.
        let (a, b) = (walk(0.0, 0.0, 0.0), walk(0.5, 0.0, 0.0));
        assert!(a.legs[0].2[2] < a.legs[1].2[2] && b.legs[1].2[2] < b.legs[0].2[2]);
    }

    #[test]
    fn the_people_are_drawn_where_the_cameras_look() {
        let ep = Episode::new(9_000_000);
        for (w, h) in [(64, 48), (170, 96)] {
            let lay = Lay::new(w, h);
            for ms in [4500, 6000, 15_000, BLOCKS.0 + 400, FROZEN.0 + 300, LEAVES + 200, CUT + 1000, CUT + 7000, CUT + 13_000, CUT + 17_000, CUT + 21_000] {
                let mut img = Img::new(w, h);
                draw(&lay, &ep, &mut img, ms, lay.view, &mut Studio::default());
                // Something's drawn there: not all black, as the line round a person is.
                let (x, y) = (w as i32 / 2, lay.view / 3);
                let mid: Vec<Rgb> = (-1..=1).flat_map(|dy| (-1..=1).map(move |dx| (x + dx, y + dy))).map(|(x, y)| img.get(x, y)).collect();
                assert!(mid.iter().any(|c| *c != [0, 0, 0]), "{w}x{h} at {ms}");
            }
            // In the strut, somebody's in the middle of the picture: not the floor, not the walls.
            let mut img = Img::new(w, h);
            draw(&lay, &ep, &mut img, CUT + 2500, h as i32, &mut Studio::default());
            let c = img.get(w as i32 / 2, h as i32 / 2);
            assert!(c[0] < 120 && c[1] < 120 && c[2] < 140, "his jacket's dark: {c:?}");
        }
    }

    /// The people drawn by the graphics card (WARP, made for the test, so it runs where there's none) look as solid draws them, in
    /// the call and the strut, at a feed's size.
    #[test]
    fn the_graphics_card_draws_the_people_as_solid_does() {
        let Ok(warp) = pms_draw::straight::warp() else { return };
        let mut on = Studio::on(warp);
        let ep = Episode::new(9_000_000);
        let lay = Lay::feed(crate::feed::SCREEN_W, crate::feed::SCREEN_H, false);
        for ms in [6000, 15_000, BLOCKS.0 + 400, FROZEN.0 + 300, LEAVES + 200, CUT + 2500, CUT + 7000, CUT + 13_000, CUT + 17_000, CUT + 21_000] {
            let rows = if (CUT..MAX_FROM).contains(&ms) { lay.h } else { lay.view };
            let (mut cpu, mut gpu) = (Img::new(lay.w as usize, lay.h as usize), Img::new(lay.w as usize, lay.h as usize));
            draw(&lay, &ep, &mut cpu, ms, rows, &mut Studio::default());
            draw(&lay, &ep, &mut gpu, ms, rows, &mut on);
            let (mut over, mut sum) = (0usize, 0i64);
            for (a, b) in cpu.px.chunks(4).zip(gpu.px.chunks(4)) {
                let d = (0..3).map(|i| (i32::from(a[i]) - i32::from(b[i])).abs()).max().unwrap_or(0);
                over += usize::from(d > 60);
                sum += i64::from(d);
            }
            let n = (cpu.px.len() / 4) as f64;
            let (over, mean) = (over as f64 / n, sum as f64 / n);
            assert!(over < 0.005 && mean < 1.0, "at {ms}: {:.2}% of its pixels are off by more than 60, {mean:.2} on average", over * 100.0);
        }
        assert!(on.drew_people(), "the graphics card drew them");
    }
}
