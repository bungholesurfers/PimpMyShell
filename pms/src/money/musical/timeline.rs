//! What happens when in the music video: for any moment of its 152 s, the shot's camera, the set's moving parts, the light, the
//! people (Jetsung, his singers, the preachers) posed and placed, the mice, and where the shot wants its words. Everything is a
//! pure function of the moment (and of the loop's seed, for the one shot dealt at random) from tables of keys eased between, so
//! a frame costs only what it builds.
//!
//! Time is in ms, and in beats from the start (120 a minute, four a bar): `bb(bar, beat)` is where bar.beat starts, counted from
//! 1 as the song counts them. Stage space is the sets': metres, x to the right as the house sees it (the red wall's side at -x),
//! y up from the deck, z upstage from the box's open front (the stage's lip), the house's floor 1 m below the deck.

mod light;
mod mice;
mod people;
mod shots;

use super::{BEAT, LONG, Set, Staged, TURN};
use pms_draw::solid::V3;

pub(in crate::money) use shots::Fx;

/// The moment `s` ms in, staged for a picture `w` by `h`: on a taskbar's small set (not `fine`) with fewer mice and simpler moves.
pub(in crate::money) fn at(s: i64, seed: u32, w: usize, h: usize, fine: bool) -> Staged {
    let s = s.clamp(0, LONG - 1);
    let shot = shots::camera(s, seed, w.max(1), h.max(1), fine);
    let set = set(s);
    let light = light::light(s, fine);
    let people = people::people(s, &set, fine);
    let mice = mice::mice(s, fine, shot.eye);
    Staged { cam: shot.cam, set, light, people, mice, words: shot.words, fx: shot.fx }
}

/// What the shot at `s` does to the finished picture (a shake, a whip's smear, a flash, the fisheye, fog, the Monte Carlo grain),
/// for whoever draws it.
pub(in crate::money) fn fx(s: i64, seed: u32, fine: bool) -> Fx {
    shots::camera(s.clamp(0, LONG - 1), seed, 64, 48, fine).fx
}

/// Where bar.beat starts, in beats from the start (both from 1, as the song counts them; a beat's half is .5).
pub(super) const fn bb(bar: u32, beat: f32) -> f32 {
    ((bar - 1) * 4) as f32 + beat - 1.0
}

/// `s` ms, in beats.
pub(super) fn beats(s: i64) -> f32 {
    s as f32 / BEAT as f32
}

/// Seconds as ms.
pub(super) const fn ms(sec: f32) -> i64 {
    (sec * 1000.0) as i64
}

/// Slow in, slow out.
pub(super) fn smooth(t: f32) -> f32 {
    pms_draw::solid::ease(t)
}

/// How far `x` is from `a` to `b`, 0 to 1.
pub(super) fn span(x: f32, a: f32, b: f32) -> f32 {
    if b <= a { f32::from(u8::from(x >= b)) } else { ((x - a) / (b - a)).clamp(0.0, 1.0) }
}

/// A number from 0 to 1 for `k`, the same every time.
pub(super) fn dice(k: &[i64]) -> f32 {
    pms_draw::solid::noise(k) as f32 / 255.0
}

// --- Keys -------------------------------------------------------------------------------------------------------------------

/// How a key's move goes on its way in:
/// - `Hit`: past the pose and back (mograph's `ease_back`) over 0.4 beat, started 0.2 beat early, so it crosses on the beat;
/// - `Glide`: slow in, slow out, over the whole gap since the key before;
/// - `Over(n)`: slow in, slow out, over the `n` beats ending on the key;
/// - `Snap`: on the key, nothing between;
/// - `Steady(n)`: at one speed over the `n` beats ending on the key.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Ease {
    Hit,
    Glide,
    Over(f32),
    Snap,
    Steady(f32),
}

/// What keys are made of: anything that can be mixed, part of the way from one to another.
pub(super) trait Mix: Copy {
    fn mix(self, to: Self, k: f32) -> Self;
}

impl Mix for f32 {
    fn mix(self, to: f32, k: f32) -> f32 {
        self + (to - self) * k
    }
}

impl<const N: usize> Mix for [f32; N] {
    fn mix(self, to: [f32; N], k: f32) -> [f32; N] {
        std::array::from_fn(|i| self[i] + (to[i] - self[i]) * k)
    }
}

/// When key `i`'s move is over: on its beat, but a hit's, which swings through its beat, just after, or by the next key's.
fn lands<T>(keys: &[(f32, T, Ease)], i: usize) -> f32 {
    let (at, _, ease) = &keys[i];
    match ease {
        Ease::Hit => keys.get(i + 1).map_or(at + 0.2, |next| (at + 0.2).min(next.0)),
        _ => *at,
    }
}

/// When key `i`'s move starts, and how far through it `b` (in beats) is, eased. A move never starts before the key before it has
/// landed: one that would is shortened to start there, so a key's move can't overtake the one before and snap past it.
fn eased<T>(keys: &[(f32, T, Ease)], i: usize, b: f32) -> (f32, f32) {
    let (at, ease, until) = (keys[i].0, keys[i].2, lands(keys, i));
    let before = if i == 0 { at } else { lands(keys, i - 1) };
    let from = match ease {
        Ease::Hit => at - 0.2,
        Ease::Glide => before,
        Ease::Over(n) | Ease::Steady(n) => at - n,
        Ease::Snap => at,
    };
    let from = from.max(before).min(at);
    let long = until - from;
    let p = if long <= 0.0 { f32::from(u8::from(b >= from)) } else { ((b - from) / long).clamp(0.0, 1.0) };
    let k = match ease {
        Ease::Hit => super::super::mograph::ease_back(p),
        Ease::Glide | Ease::Over(_) => smooth(p),
        Ease::Steady(_) | Ease::Snap => p,
    };
    (from, k)
}

/// The value of a track of keys (each where it lands, in beats, what it is, and how it gets there; in order) at beat `b`: the
/// last key whose move has begun, on its way from the one before.
pub(super) fn track<T: Mix>(keys: &[(f32, T, Ease)], b: f32) -> T {
    let Some(first) = keys.first() else { panic!("a track has keys") };
    let mut now = None;
    for i in 0..keys.len() {
        let (from, _) = eased(keys, i, b);
        if from <= b {
            now = Some(i);
        } else if from > b + 4.0 {
            break;
        }
    }
    let Some(i) = now else { return first.1 };
    if i == 0 {
        return first.1;
    }
    let (_, k) = eased(keys, i, b);
    keys[i - 1].1.mix(keys[i].1, k)
}

/// A cycle (`interview::keyed`'s keys) `period` beats long, at beat `b`.
pub(super) fn groove(keys: &[(f32, f32)], period: f32, b: f32) -> f32 {
    super::super::interview::keyed(keys, (b / period).rem_euclid(1.0))
}

/// A hit's tail `t` s after it: 1 at the hit, then down as e^-(t/tau); nothing before it.
pub(super) fn tail(t: f32, tau: f32) -> f32 {
    if t < 0.0 { 0.0 } else { (-t / tau).exp() }
}

/// How long since the last of `beats` (beats in the bar, from 1) went, in s, at `s` ms: for hits on chosen beats of every bar.
pub(super) fn since_beat(s: i64, on: &[u32]) -> f32 {
    let b = beats(s);
    let in_bar = b.rem_euclid(4.0);
    let mut best = f32::MAX;
    for &k in on {
        let at = (k - 1) as f32;
        let d = if in_bar >= at { in_bar - at } else { in_bar - at + 4.0 };
        best = best.min(d);
    }
    best * BEAT as f32 / 1000.0
}

// --- The set ----------------------------------------------------------------------------------------------------------------

/// The set's moving parts at `s`: the box's cracks running over the bridge; at the turn the side walls falling outward (landing
/// on 100.5 and rebounding 4 degrees), the back wall and the ceiling flying up, the blocks sinking, the booth (and the singers'
/// podiums) rising with an overshoot; the preachers' lifts down their shafts once the walls are down, each rising as its
/// entrance has it, and both dropping at 139.5; and their hard-hat cameo back up the shafts at 145.
pub(super) fn set(s: i64) -> Set {
    let t = s as f32 / 1000.0;
    let turn = TURN as f32 / 1000.0;
    let cracks = span(t, 88.0, 99.5);
    if t < turn {
        return Set { cracks, ..Set::default() };
    }
    let d = t - turn;
    let fall = |long: f32| (d / long).min(1.0).powi(2);
    let rebound = if (0.5..0.7).contains(&d) { 1.0 - 4.0 / 90.0 * (std::f32::consts::PI * (d - 0.5) / 0.2).sin() } else { 1.0 };
    let sides = fall(0.5) * rebound;
    let booth = if d < 0.5 { 0.0 } else { super::super::mograph::ease_back(span(d, 0.5, 2.0)) };
    Set { sides, back: fall(1.0), ceiling: fall(1.0), blocks: fall(0.5), booth, pulpits: [lift(t, 0), lift(t, 1)], cracks: 1.0, teapot: f32::from(u8::from(t >= 145.9)) }
}

/// Where pulpit `k`'s lift is at `t` s (0 Samuel's, 1 Darius's): 1 up, 0 level with the flat it's cut through, under 0 down its
/// shaft (-5 at its foot).
pub(super) fn lift(t: f32, k: usize) -> f32 {
    const FOOT: f32 = -5.0;
    let rise = match k {
        // Samuel's rises over three beats and stops dead on the fourth: still gaining speed at the top.
        0 => {
            let p = span(t, 112.0, 113.5);
            p * p * (2.0 - p)
        }
        // Darius's shoots up in half a beat and bounces off the top of its travel, settled by 115.0.
        _ => {
            let p = span(t, 114.0, 114.5);
            p * (2.0 - p)
        }
    };
    let bounce = if k == 1 && t > 114.5 { -0.12 * (std::f32::consts::PI * (t - 114.5) / 0.25).sin().abs() * (-(t - 114.5) / 0.15).exp() } else { 0.0 };
    let up = FOOT + (1.0 - FOOT) * rise + bounce;
    if t < 139.5 {
        return up;
    }
    // The drop: gravity, to the shaft's foot in half a second; then their heads back up through the gates in hard hats, a swing
    // of their pickaxes, and down again.
    let drop = (1.0 - 6.0 * ((t - 139.5) / 0.5).powi(2)).max(FOOT);
    let peek = if k == 0 { -2.7 } else { -2.2 };
    let back = if (144.6..146.2).contains(&t) {
        let up = smooth(span(t, 144.6, 145.0));
        let down = span(t, 145.8, 146.2).powi(2);
        FOOT + (peek - FOOT) * up * (1.0 - down)
    } else {
        FOOT
    };
    drop.max(back)
}

// --- Lip sync ---------------------------------------------------------------------------------------------------------------

/// Whose mouth: his, a preacher's, the singers' (all four together), the mice's.
pub(super) use super::captions::Who as Voice;

/// How open `who`'s mouth is at `s`, 0.1 (shut, near enough) to 0.85: as the captions time their words.
pub(super) fn mouth(who: Voice, s: i64) -> f32 {
    super::captions::mouth(who, s)
}

/// A direction from `a` to `b` on the floor, as a facing (0 the house, -z; + turning toward -x).
pub(super) fn facing(a: V3, b: V3) -> f32 {
    (-(b[0] - a[0])).atan2(-(b[2] - a[2]))
}

#[cfg(test)]
mod tests;
