//! What Number One's card's keys and the Media Pimper's picture do to the skate park (pms-screen's `Control`, `take_look`): which
//! camera it's seen by (the park's own choice, one of its cameras held, or a free one of the watcher's own, that they look round
//! with by dragging the picture and come in or go out with by its wheel), the free camera's lens (its field of view, a fisheye),
//! the park stopped, and him sent off on a line or a trick now.
//!
//! The watcher's one person, so it's one for the whole daemon: every set on Number One shows the same. Nothing's kept: ten minutes
//! after the last key, or a restart, it's the park's own again.

use std::f32::consts::FRAC_PI_2;
use std::sync::Mutex;

use pms_screen::Control as Key;

use super::super::solid::V3;
use super::cam::{Shoot, View};
use super::moves::{Kind, MOVES};

/// Which camera: the park's own choice, one of its own held, or the watcher's.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Camera {
    Auto,
    Held(Shoot),
    Free,
}

/// What the keys have it at: the camera; the free camera's way round from him (radians round from his front, up from level), how
/// far off, its field of view and whether it's a fisheye; when the park was stopped (its clock's ms); a move he's been sent off
/// on and when (ms since 1970), and how many of each kind have been asked for (the next's the one after); and when a key was last
/// touched.
#[derive(Clone, Copy, Debug)]
pub(super) struct Controls {
    pub camera: Camera,
    pub round: f32,
    pub up: f32,
    pub far: f32,
    pub fov: f32,
    pub fish: bool,
    pub stopped: Option<i64>,
    pub sent: Option<(usize, i64)>,
    asked: [usize; 2],
    touched: i64,
}

const AS_IT_WAS: Controls = Controls { camera: Camera::Auto, round: -FRAC_PI_2, up: 0.3, far: 6.0, fov: 60.0, fish: false, stopped: None, sent: None, asked: [0; 2], touched: 0 };

static NOW: Mutex<Controls> = Mutex::new(AS_IT_WAS);

/// How long it keeps what the keys asked for after the last of them.
const FORGET_MS: i64 = 10 * 60 * 1000;
/// The free camera: its field of view's least and most, and each key's step of it; how close and far it goes; how far round and up
/// a pixel's drag turns it, and the most it goes up (short of straight down) and down (a little under level).
const FOV: (f32, f32, f32) = (20.0, 120.0, 10.0);
const FAR: (f32, f32) = (1.5, 80.0);
const TURN: (f32, f32) = (0.008, 0.006);
const UP: (f32, f32) = (-0.08, 1.45);
/// The fisheye's bend (as the filmer's lens has it, cam.rs).
const FISH: f32 = 0.42;

fn now_ms() -> i64 {
    pms_screen::now_ms() as i64
}

/// What the keys have it at now (as it was, if nothing's been touched for a while).
pub(super) fn now() -> Controls {
    let c = NOW.lock().map(|c| *c).unwrap_or(AS_IT_WAS);
    if now_ms() - c.touched > FORGET_MS { AS_IT_WAS } else { c }
}

fn change(f: impl FnOnce(&mut Controls)) {
    if let Ok(mut c) = NOW.lock() {
        if now_ms() - c.touched > FORGET_MS {
            *c = AS_IT_WAS;
        }
        f(&mut c);
        c.touched = now_ms();
    }
}

/// Whether the keys have anything other than the park's own: the sets step his picture as often as in a move then.
pub(super) fn on() -> bool {
    let c = now();
    c.camera != Camera::Auto || c.stopped.is_some() || c.sent.is_some()
}

/// A key pressed.
pub(crate) fn press(key: Key) {
    let at = now_ms();
    change(|c| match key {
        // Round the cameras: the park's own, each of its own held, the free one, and the park's own again.
        Key::Camera => {
            c.camera = match c.camera {
                Camera::Auto => Camera::Held(Shoot::Home),
                Camera::Held(Shoot::Home) => Camera::Held(Shoot::Chase),
                Camera::Held(Shoot::Chase) => Camera::Held(Shoot::Filmer),
                Camera::Held(Shoot::Filmer) => Camera::Held(Shoot::Orbit),
                Camera::Held(Shoot::Orbit) => Camera::Free,
                Camera::Free => Camera::Auto,
            }
        }
        Key::Free => c.camera = if c.camera == Camera::Free { Camera::Auto } else { Camera::Free },
        Key::FovIn => c.fov = (c.fov - FOV.2).max(FOV.0),
        Key::FovOut => c.fov = (c.fov + FOV.2).min(FOV.1),
        Key::Fish => c.fish = !c.fish,
        Key::Pause => c.stopped = if c.stopped.is_some() { None } else { Some(at) },
        Key::Line | Key::Trick => {
            let (kind, k) = if key == Key::Line { (Kind::Line, 0) } else { (Kind::Trick, 1) };
            let of: Vec<usize> = (0..MOVES.len()).filter(|i| MOVES[*i].kind == kind).collect();
            if !of.is_empty() {
                c.sent = Some((of[c.asked[k] % of.len()], at));
                c.asked[k] += 1;
                c.stopped = None;
            }
        }
        Key::Reset => *c = AS_IT_WAS,
    });
}

/// The picture dragged across and down by so many pixels, and its wheel turned (120 a notch): the free camera round, up and down,
/// and in or out. Dragging takes the free camera, if it wasn't on.
pub(crate) fn look([dx, dy, wheel]: [i32; 3]) {
    change(|c| {
        c.camera = Camera::Free;
        c.round += dx as f32 * TURN.0;
        c.up = (c.up + dy as f32 * TURN.1).clamp(UP.0, UP.1);
        c.far = (c.far * 0.88f32.powf(wheel as f32 / 120.0)).clamp(FAR.0, FAR.1);
    });
}

/// The park's clock as the keys have it: where it was stopped, if it is.
pub(super) fn clock(ms: i64) -> i64 {
    now().stopped.unwrap_or(ms)
}

/// The move he's been sent off on, if he's in it at `ms` (the park's clock): which, and how far into it.
pub(super) fn sent(ms: i64) -> Option<(usize, f32)> {
    let (i, at) = now().sent?;
    let t = (ms - at) as f32 / 1000.0;
    if t >= MOVES[i].len {
        change(|c| c.sent = None);
        return None;
    }
    Some((i, t.max(0.0)))
}

/// The free camera, round `at` (his hips) as the keys have it.
pub(super) fn free(c: &Controls, at: V3) -> View {
    let look = [at[0], at[1].max(0.0) + 0.9, at[2]];
    let (r, u, d) = (c.round, c.up, c.far);
    let eye = [look[0] + d * u.cos() * r.cos(), (look[1] + d * u.sin()).max(0.25), look[2] + d * u.cos() * r.sin()];
    View { shoot: Shoot::Orbit, eye, look, up: super::cam::UP, roll: 0.0, fov: c.fov, fish: if c.fish { FISH } else { 0.0 }, take: 0, filmer: None }
}

/// What the card says of it: which camera, its lens, whether the park's stopped.
pub(crate) fn said() -> String {
    use crate::lang::iss as t;
    let c = now();
    let camera = match c.camera {
        Camera::Auto => t::SKATE_AUTO.t().to_string(),
        Camera::Held(Shoot::Home) => t::SKATE_HOME.t().to_string(),
        Camera::Held(Shoot::Chase) => t::SKATE_CHASE.t().to_string(),
        Camera::Held(Shoot::Filmer) => t::SKATE_FILMER.t().to_string(),
        Camera::Held(Shoot::Orbit) => t::SKATE_ORBIT.t().to_string(),
        Camera::Free => t::SKATE_FREE.with(&[("fov", &(c.fov.round() as i32))]),
    };
    let mut more = String::new();
    if c.fish && c.camera == Camera::Free {
        more.push_str(t::SKATE_FISH.t());
    }
    if c.stopped.is_some() {
        more.push_str(t::SKATE_STOPPED.t());
    }
    t::SKATE.with(&[("camera", &camera), ("more", &more)])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The camera key goes round every camera and back; the lens stays in its bounds; a drag takes the free camera and keeps it off
    /// straight down; and as it was is as it was.
    #[test]
    fn the_keys_go_round_and_stay_in_bounds() {
        press(Key::Reset);
        let mut seen = vec![now().camera];
        for _ in 0..6 {
            press(Key::Camera);
            seen.push(now().camera);
        }
        assert_eq!(seen.first(), seen.last());
        assert!(seen.contains(&Camera::Free) && seen.contains(&Camera::Held(Shoot::Filmer)));
        for _ in 0..30 {
            press(Key::FovOut);
        }
        assert_eq!(now().fov, FOV.1);
        press(Key::Reset);
        look([0, 100_000, -100_000]);
        let c = now();
        assert!(c.camera == Camera::Free && c.up <= UP.1 && c.up < FRAC_PI_2 && c.far <= FAR.1);
        let v = free(&c, [0.0, 0.0, 0.0]);
        assert!(v.eye[1] >= 0.25 && (v.eye[0] - v.look[0]).hypot(v.eye[2] - v.look[2]) > 1e-3);
        press(Key::Reset);
        assert!(!on());
    }
}
