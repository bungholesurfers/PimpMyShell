//! BAD MAIL: Max reads the viewers' e-mail, which comes in on P&D MAIL, a mail program of 2003 (ours: a blue title bar, the
//! sender with an envelope, the letter typed out as it's read). Two letters a loop, dealt from six, from callers who haven't
//! called in this loop; Max's answer stamped across each, then the letter fed to the shredder, and Max yelling at the camera
//! about it. Everything's said by the cues (cue.rs).

use super::calls::hand;
use super::cue::{self, Cue, Hit, cue};
use super::draw::{Img, Role, role, text, width};
use super::market::hash2;
use super::mograph::{INK, WHITE, ease_out, through};
use super::package::{self as pk, Lay};
use super::show::{self, CALLERS, Ctx, Episode, Look};
use super::studio::{Arms, Mouth, Pose};
use crate::lang::money as t;

/// How long it is.
pub(super) const LONG: i64 = 16_000;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Shot {
    Card,
    Letter(usize),
    Shred(usize),
    Max(usize),
}

const CUES: [Cue<Shot>; 19] = [
    cue(0, Shot::Card, 60, Hit::Cut),
    cue(100, Shot::Card, 60, Hit::Slam),
    cue(400, Shot::Card, 60, Hit::Slam),
    cue(1200, Shot::Card, 15, Hit::Calm),
    cue(2500, Shot::Letter(0), 60, Hit::Flash),
    cue(2700, Shot::Letter(0), 30, Hit::Calm),
    cue(4700, Shot::Letter(0), 4, Hit::Calm),
    cue(5000, Shot::Letter(0), 15, Hit::Slam),
    cue(6000, Shot::Shred(0), 30, Hit::Cut),
    cue(7200, Shot::Max(0), 30, Hit::Flash),
    cue(9000, Shot::Letter(1), 60, Hit::Flash),
    cue(9200, Shot::Letter(1), 30, Hit::Calm),
    cue(11_200, Shot::Letter(1), 4, Hit::Calm),
    cue(11_500, Shot::Letter(1), 15, Hit::Slam),
    cue(12_500, Shot::Shred(1), 30, Hit::Cut),
    cue(13_700, Shot::Max(1), 30, Hit::Flash),
    cue(14_400, Shot::Max(1), 60, Hit::Cut),
    cue(14_500, Shot::Max(1), 30, Hit::Calm),
    cue(15_900, Shot::Max(1), 60, Hit::Cut),
];

/// When the strap's up over Max, the second time: its cues' first cut, to the end (sliding out over its last 100 ms).
const STRAP: (i64, i64) = (14_400, LONG - 14_400);
/// How long the window takes to slide up, and the letter to be typed, from the letter's start; how long a letter goes into the
/// shredder.
const SLIDE: i64 = 200;
const TYPING: i64 = 2000;
const SHRED: i64 = 1200;

/// The letters and Max's answers.
const LETTERS: [(t::Id, t::Id); 6] = [
    (t::LETTER_1, t::REPLY_1),
    (t::LETTER_2, t::REPLY_2),
    (t::LETTER_3, t::REPLY_3),
    (t::LETTER_4, t::REPLY_4),
    (t::LETTER_5, t::REPLY_5),
    (t::LETTER_6, t::REPLY_6),
];

/// Loop `n`'s `i`th letter (0 or 1): two of the six, the next loop others.
fn letter(n: i64, i: usize) -> (t::Id, t::Id) {
    LETTERS[hand(LETTERS.len(), 0x0bad_3a11, n, 2)[i.min(1)]]
}

/// Who sent the `i`th: one of the callers who haven't called in this loop.
fn sender(ep: &Episode, i: usize) -> &'static str {
    let called: Vec<usize> = ep.calls.iter().map(|c| c.caller).chain([ep.div_caller]).collect();
    let rest: Vec<usize> = (0..CALLERS.len()).filter(|c| !called.contains(c)).collect();
    let pick = rest.get((hash2(ep.seed ^ 0x3a11, 0) as usize + i) % rest.len().max(1)).copied().unwrap_or(i);
    CALLERS[pick].t()
}

pub(super) fn pace(ms: i64) -> u32 {
    cue::pace(&CUES, ms)
}

pub(super) fn look(ms: i64, ep: &Episode, lay: &Lay) -> Look {
    let (shot, _) = cue::shot(&CUES, ms);
    let max = matches!(shot, Shot::Max(_));
    Look { ticker: true, top_bar: max && lay.two, live: false, bug: max, shake: cue::jolt(&CUES, ms, 2 * lay.u, ep.seed), sink: 0 }
}

pub(super) fn draw(c: &mut Ctx, img: &mut Img, ms: i64, rows: i32) {
    let lay = c.lay;
    let (shot, at) = cue::shot(&CUES, ms);
    match shot {
        Shot::Card => {
            envelopes(img, &lay, rows, at, c.ep.seed);
            cue::title_card(img, &lay, rows, at, [(t::MAIL_1.t(), 2), (t::MAIL_2.t(), 3)], &cue::hits(&CUES, ms, Hit::Slam));
        }
        Shot::Letter(i) => {
            desk_top(img, &lay, rows);
            let (said, reply) = letter(c.ep.n, i);
            let up = ease_out(through(at, SLIDE));
            let y = rows - ((rows - window_top(&lay, rows)) as f32 * up) as i32;
            let typed = ((at - SLIDE).max(0) * said.t().chars().count() as i64 / TYPING) as usize;
            window(img, &lay, rows, y, sender(c.ep, i), said.t(), typed, (at / 300) % 2 == 0);
            if let Some(slam) = cue::hits(&CUES, ms, Hit::Slam).first() {
                stamp_reply(img, &lay, rows, reply.t(), at - slam, 0);
            }
        }
        Shot::Shred(i) => {
            desk_top(img, &lay, rows);
            let (said, reply) = letter(c.ep.n, i);
            shred(img, &lay, rows, at, sender(c.ep, i), said.t(), reply.t(), c.ep.seed);
        }
        Shot::Max(i) => {
            let key = |t: i64| {
                let beat = t.div_euclid(260);
                let arms = [Arms::PointYou, Arms::Up, Arms::Wide, Arms::PointYou, Arms::Shrug][beat.rem_euclid(5) as usize];
                Pose { lean: (beat.rem_euclid(3) as i8) - 1, ..Pose::of(arms, if (t / 133) % 2 == 0 { Mouth::Yell } else { Mouth::Talk }) }
            };
            show::desk(c, img, rows, at, if i == 0 { 1800 } else { 2300 }, 1.45, key);
            if let Some(k) = pk::slide(ms - STRAP.0, STRAP.1) {
                pk::headline(img, &lay, rows - pk::headline_tall(&lay) - lay.t, [t::MAIL_STRAP_1.t(), t::MAIL_STRAP_2.t()], k, c.ep.seed);
            }
        }
    }
    cue::wash(img, &CUES, ms);
}

/// The card's back: envelopes going by on the diagonal over a night-blue desk, a hash of the moment each.
fn envelopes(img: &mut Img, lay: &Lay, rows: i32, ms: i64, seed: u32) {
    let (w, u) = (lay.w, lay.u);
    img.rect_v(0, 0, w, rows, [30, 20, 70], [8, 6, 24]);
    let gone = show::steps(ms) * u as f32;
    let (ew, eh) = (9 * u, 6 * u);
    for i in 0..10u32 {
        let x = ((hash2(seed ^ 0xe1, i) % 1000) as i32 * (w + ew) / 1000 + gone as i32).rem_euclid(w + ew) - ew;
        let y = ((hash2(seed ^ 0xe2, i) % 1000) as i32 * (rows + eh) / 1000 - (gone / 2.0) as i32).rem_euclid(rows + eh) - eh;
        envelope(img, x, y, ew, eh);
    }
}

/// An envelope, white, its flap's V, at (`x`, `y`), `w` by `h`.
fn envelope(img: &mut Img, x: i32, y: i32, w: i32, h: i32) {
    img.rect(x, y, w, h, [240, 240, 236]);
    img.rect(x, y, w, 1, [200, 200, 196]);
    let (cx, mid) = (x as f32 + w as f32 / 2.0, y as f32 + h as f32 * 0.55);
    super::draw::fill(img, &[(x as f32, y as f32), (cx, mid), (x as f32 + w as f32, y as f32), (x as f32 + w as f32 - 1.0, y as f32), (cx, mid - 1.0), (x as f32 + 1.0, y as f32)], [170, 170, 176]);
}

/// The desk the mail's read on: dark wood.
fn desk_top(img: &mut Img, lay: &Lay, rows: i32) {
    img.rect_v(0, 0, lay.w, rows, [70, 40, 24], [34, 18, 10]);
    for y in (0..rows).step_by((3 * lay.u).max(2) as usize) {
        img.rect_mix(0, y, lay.w, 1, [20, 10, 4], 0.3);
    }
}

/// Where the window's top is, at rest.
fn window_top(lay: &Lay, rows: i32) -> i32 {
    (rows / 8).max(lay.top)
}

/// P&D MAIL's window, its top at `y`: the title bar, the sender, and as much of the letter as has been typed (`typed` letters),
/// a cursor after it, blinking (`on`).
#[allow(clippy::too_many_arguments)]
fn window(img: &mut Img, lay: &Lay, rows: i32, y: i32, from: &str, said: &str, typed: usize, on: bool) {
    let t = lay.t;
    let d = lay.said();
    let (x, w) = ((lay.left - 2 * t).max(t), (lay.right + 2 * t).min(lay.w - t) - (lay.left - 2 * t).max(t));
    let lines = pk::lines(said);
    let h = (17 * t + lines.len() as i32 * 7 * d + 2 * t).min(rows - window_top(lay, rows) - 2 * t).max(9 * t + 2 * 7 * d);
    img.rect(x + t, y + t, w, h, [0, 0, 0]);
    img.rect(x, y, w, h, [236, 233, 216]);
    img.rect_v(x, y, w, 7 * t, [10, 36, 160], [60, 110, 230]);
    let _words = role(Role::Words);
    text(img, t::MAIL_WINDOW.t(), x + 2 * t, y + t, t, WHITE);
    for (i, c) in [[200, 60, 50], [230, 200, 60], [80, 180, 70]].iter().enumerate() {
        img.rect(x + w - (i as i32 + 1) * 6 * t, y + t + t / 2, 4 * t, 4 * t, *c);
    }
    // From: an envelope, and who.
    let fy = y + 8 * t;
    envelope(img, x + 2 * t, fy, 6 * t, 4 * t);
    text(img, from, x + 10 * t, fy, t, [10, 36, 160]);
    img.rect(x + t, fy + 6 * t, w - 2 * t, (t / 2).max(1), [160, 156, 140]);
    // The letter, typed out.
    let mut left = typed;
    let mut ty = fy + 8 * t;
    let mut end = (x + 2 * t, ty);
    for line in &lines {
        let n = line.chars().count().min(left);
        let shown: String = line.chars().take(n).collect();
        text(img, &shown, x + 2 * t, ty, d, INK);
        end = (x + 2 * t + width(&shown, d) + d / 2, ty);
        left -= n;
        if left == 0 {
            break;
        }
        ty += 7 * d;
    }
    if on && typed < lines.iter().map(|l| l.chars().count()).sum() {
        img.rect(end.0, end.1, (d * 2 / 3).max(1), 5 * d, INK);
    }
}

/// Max's answer, stamped across the window, a line a beat after the last, `since` the first; `dy` further down, as the window is.
fn stamp_reply(img: &mut Img, lay: &Lay, rows: i32, reply: &str, since: i64, dy: i32) {
    let top = cue::clear(lay) + dy;
    cue::stamps(img, lay, top, rows + dy, reply, rows * 3 / 5 + dy, 2, since, 150);
}

/// The letter, answer and all, going down into the shredder at the foot of the screen, `ms` in; strips of it coming out under.
#[allow(clippy::too_many_arguments)]
fn shred(img: &mut Img, lay: &Lay, rows: i32, ms: i64, from: &str, said: &str, reply: &str, seed: u32) {
    let u = lay.u;
    let slot = rows * 7 / 10;
    let k = through(ms, SHRED);
    let top = window_top(lay, rows) + ((slot - window_top(lay, rows)) as f32 * k * k) as i32 + (k * 4.0 * u as f32) as i32;
    // The window drawn on its own, then only what's above the slot.
    let mut own = Img::new(lay.w.max(0) as usize, rows.max(0) as usize);
    desk_top(&mut own, lay, rows);
    window(&mut own, lay, rows, top, from, said, usize::MAX, false);
    stamp_reply(&mut own, lay, rows, reply, 10_000, top - window_top(lay, rows));
    for y in 0..slot.min(rows) {
        for x in 0..lay.w {
            let c = own.get(x, y);
            img.set(x, y, c);
        }
    }
    // The shredder: a dark box, its slot, its light.
    img.rect(0, slot, lay.w, (rows - slot).max(0), [44, 44, 50]);
    img.rect(0, slot, lay.w, (u / 2).max(1), [120, 120, 130]);
    img.rect(lay.w - 4 * u, slot + 2 * u, 2 * u, 2 * u, if (ms / 133) % 2 == 0 { [255, 40, 40] } else { [90, 10, 10] });
    // What's gone through: strips in the window's colors, falling.
    let gone = top + (rows - window_top(lay, rows)) - slot;
    if gone > 0 {
        let pitch = (2 * u).max(2);
        for (i, x) in (0..lay.w).step_by(pitch as usize).enumerate() {
            let long = (gone.min(rows - slot) as f32 * (0.6 + (hash2(seed, i as u32) % 40) as f32 / 100.0)) as i32;
            let c = if i % 3 == 0 { [10, 36, 160] } else if i % 3 == 1 { [236, 233, 216] } else { [176, 10, 12] };
            img.rect(x, slot + u, (pitch - 1).max(1), long.min(rows - slot - u), c);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bad_mail_is_its_cues_and_two_letters_a_loop_from_callers_who_havent_called() {
        cue::check::cues("mail", &CUES, LONG);
        for n in 100..110 {
            assert_ne!(letter(n, 0).0.key(), letter(n, 1).0.key(), "two different letters");
            let ep = Episode::new(n);
            let called: Vec<&str> = ep.calls.iter().map(|c| CALLERS[c.caller].t()).chain([CALLERS[ep.div_caller].t()]).collect();
            for i in 0..2 {
                assert!(!called.contains(&sender(&ep, i)), "{} called already", sender(&ep, i));
            }
            assert_ne!(sender(&ep, 0), sender(&ep, 1));
        }
    }
}
