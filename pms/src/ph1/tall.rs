//! Somebody tall in front of you, as H$N sells him (`shop::Item::TallRat`): a rat in a top hat and tails, his back to us, wherever the
//! camera is. He's polite: now and then he looks round, takes his hat off for whoever's behind him, and his ears, which were folded
//! under it, spring up as high as it was.
//!
//! He's one of the place's own, in its light (live.rs), but he stands where the camera has him and not on its floor.

use pms_draw::solid::{Cam, Mesh, V3, add};

use crate::feed::motion::ease::{lerp, smooth, span};
use crate::mice::{Detail, Mouse, Prop, Squeak, cast, rest};

/// How wide his head is, ears and all, of the picture's width; and where the middle of it is, from the picture's own middle, of its width
/// and its height.
const WIDE: f32 = 0.27;
const AT: (f32, f32) = (0.10, 0.25);
/// How wide it is in metres, and how high up him.
const HEAD: f32 = 0.56;
const UP: f32 = 0.84;
/// How often he looks round, in seconds, and when into that.
const EVERY: f32 = 38.0;
const LOOKS: f32 = 13.0;
/// How soon he's back where the camera wants him, and how far he can be from there before it's another shot, in metres.
const CATCHES_UP: f32 = 4.0;
const CUT: f32 = 1.1;
/// How far from the camera he really is, at the most, in metres: nearer than any face is filmed from, and that much smaller, so he looks the
/// same.
const NEAR: f32 = 0.62;

/// Him, from one picture to the next.
#[derive(Default)]
pub(super) struct Tall {
    /// Now, in seconds into the song; and when he was last seen, and where his head was.
    pub now: f32,
    was: Option<(f32, V3)>,
}

impl Tall {
    /// Him as `cam` has him now. The camera goes and he goes after it, a little late, so he's always in the way of what it's just found.
    pub fn stands(&mut self, cam: &Cam) -> Mouse {
        let (eye, across, up, ahead, big) = cam.basis();
        let (w, h) = cam.size();
        let far = HEAD * big / (WIDE * w).max(1.0);
        let on = |v: V3, k: f32| v.map(|v| v * k);
        // From foot to foot.
        let shifts = (self.now * 0.9).sin() * 0.03;
        let wants = add(eye, add(on(ahead, far), add(on(across, AT.0 * w / big * far + shifts), on(up, -AT.1 * h / big * far))));
        let at = match self.was {
            Some((then, was)) if (0.0..0.5).contains(&(self.now - then)) && (0..3).map(|i| (wants[i] - was[i]).powi(2)).sum::<f32>() < CUT * CUT => {
                let k = 1.0 - (-(self.now - then) * CATCHES_UP).exp();
                std::array::from_fn(|i| lerp(was[i], wants[i], k))
            }
            _ => wants,
        };
        self.was = Some((self.now, at));
        let k = (NEAR / far).min(1.0);
        let head = std::array::from_fn(|i| lerp(eye[i], at[i], k));
        let mut pose = politely(head, (-ahead[0]).atan2(-ahead[2]), self.now);
        (pose.at, pose.scale) = (add(head, [0.0, -UP * k, 0.0]), k);
        dressed(pose, hat_off(self.now), Detail::Hero)
    }
}

/// How far `t` is from `from` to `to`.
fn through(t: f32, from: f32, to: f32) -> f32 {
    span(t, from, to - from)
}

/// How far off his hat is at `now`: 0 on his head, 1 held to his chest.
fn hat_off(now: f32) -> f32 {
    let t = now.rem_euclid(EVERY) - LOOKS;
    through(t, 1.3, 2.2) * (1.0 - through(t, 9.0, 9.8))
}

/// How he's standing, his head's middle at `head`.
fn politely(head: V3, facing: f32, now: f32) -> Squeak {
    let t = now.rem_euclid(EVERY) - LOOKS;
    let mut q = rest(add(head, [0.0, -UP, 0.0]), facing);
    q.bend = 0.0;
    q.sway = (now * 0.9).sin() * 0.03;
    // Over his shoulder at you; and once more, for whether that's better.
    let looks = smooth(through(t, 0.0, 0.5)) * (1.0 - smooth(through(t, 2.4, 2.9))) + smooth(through(t, 4.2, 4.7)) * (1.0 - smooth(through(t, 6.4, 6.9)));
    (q.yaw, q.twist) = (-1.35 * looks, -0.55 * looks);
    q.nod = -0.06 * looks;
    q.blink = f32::from(u8::from((5.2..5.35).contains(&t) || now.rem_euclid(4.3) < 0.12));
    let off = hat_off(now);
    // They're up as soon as it's clear of them, and it's a while before they're still.
    let sprung = t - 1.45;
    q.ears = if off <= 0.0 { -1.0 } else if t > 8.0 { 1.0 - 2.0 * through(t, 9.3, 9.8) } else if sprung <= 0.0 { -1.0 } else { 1.0 - 2.0 * (-sprung * 4.5).exp() * (sprung * 15.0).cos() };
    // His hand: up to the brim, over his head with it, and to his chest.
    let reach = smooth(through(t, 0.7, 1.2)) * (1.0 - smooth(through(t, 9.9, 10.5)));
    let (down, brim, over, chest) = ([-0.07, -0.33, -0.05], [0.0, 0.33, -0.02], [-0.03, 0.44, -0.10], [0.13, -0.10, -0.27]);
    let mix = |a: V3, b: V3, k: f32| -> V3 { std::array::from_fn(|i| lerp(a[i], b[i], k)) };
    let held = if off < 0.4 { mix(brim, over, off / 0.4) } else { mix(over, chest, smooth((off - 0.4) / 0.6)) };
    q.arms[1] = (mix(down, held, reach), [-1.0, 0.0, 0.3]);
    q.grips[1] = if reach > 0.8 { crate::mice::Grip::Fist } else { crate::mice::Grip::Open };
    q
}

fn dressed(pose: Squeak, off: f32, detail: Detail) -> Mouse {
    Mouse { pose, fur: crate::mice::FUR, detail, props: vec![Prop::Tailcoat, if off > 0.0 { Prop::HatHeld } else { Prop::TopHat(0) }] }
}

/// Him as he stands on H$N's wheel, `secs` into his time there: his hat's on and off all the time.
pub(crate) fn on_the_wheel(secs: f32) -> Mesh {
    let now = LOOKS + secs.rem_euclid(14.0) - 3.5;
    let m = dressed(politely([0.0, UP, 0.0], 0.0, now), hat_off(now), Detail::Hero);
    cast::built(&m, cast::Level::Hero, true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(from: V3, to: V3) -> Cam {
        Cam::new(from, to, 45.0, 640, 480)
    }

    #[test]
    fn he_is_in_the_way_wherever_the_camera_is() {
        for (from, to) in [([0.0, 1.5, -6.0], [0.0, 1.0, 0.0]), ([4.0, 9.0, 3.0], [0.0, 0.0, 0.0]), ([0.0, 0.2, 2.0], [1.0, 3.0, -4.0])] {
            let cam = seen(from, to);
            let m = Tall::default().stands(&cam);
            let [x, y, far] = cam.screen(add(m.pose.at, [0.0, UP * m.pose.scale, 0.0]));
            assert!((300.0..460.0).contains(&x) && (300.0..420.0).contains(&y) && (0.5..0.8).contains(&far), "{x} {y} {far}");
            // As wide as ever, for all that.
            let wide = HEAD * m.pose.scale * cam.basis().4 / far;
            assert!((wide / 640.0 - WIDE).abs() < 0.03, "{wide}");
        }
    }

    #[test]
    fn he_goes_after_the_camera_and_cuts_with_it() {
        let mut t = Tall::default();
        // Where he is across the picture, from a camera that far along.
        let mut at = |now: f32, x: f32| {
            t.now = now;
            let cam = seen([x, 1.5, -6.0], [x, 1.5, 0.0]);
            let m = t.stands(&cam);
            cam.screen(add(m.pose.at, [0.0, UP * m.pose.scale, 0.0]))[0]
        };
        let (first, next, cut) = (at(0.0, 0.0), at(1.0 / 60.0, 0.5), at(2.0 / 60.0, 5.0));
        assert!((next - first).abs() > 60.0, "late: {first} {next}");
        assert!((cut - first).abs() < 8.0, "another shot: {first} {cut}");
    }

    /// With his hat off he's as tall as with it on, near enough: that's what he's for.
    #[test]
    fn his_ears_are_as_high_as_his_hat() {
        let top = |now: f32| {
            let m = dressed(politely([0.0, UP, 0.0], 0.0, now), hat_off(now), Detail::Hero);
            cast::built(&m, cast::Level::Hero, true).iter().flat_map(|f| f.pts).map(|p| p[1]).fold(0.0, f32::max)
        };
        let (on, off) = (top(0.0), top(LOOKS + 5.0));
        assert!((on - off).abs() < 0.05, "{on} with it on, {off} with it off");
        assert!(hat_off(0.0) == 0.0 && hat_off(LOOKS + 5.0) == 1.0);
    }
}
