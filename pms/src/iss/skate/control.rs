//! What Number One's card's keys and the Media Pimper's picture do to the skate park (pms-screen's `Control`, `take_look`): which
//! camera it's seen by (the park's own choice, one of its cameras held, a free one of the watcher's own round him, that they look
//! round with by dragging the picture and come in or go out with by its wheel, or a flying one, that goes anywhere: dragging the
//! picture looks round, its wheel flies ahead or back, and dragging with the right button slides it across, up or down), the
//! watcher's cameras' lens (its field of view, a fisheye), the park stopped, and him sent off to skate, or told to do something
//! where he is, now.
//!
//! The watcher's one person, so it's one for the whole daemon: every set on Number One shows the same. Nothing's kept: ten minutes
//! after the last key, or a restart, it's the park's own again.

use std::f32::consts::FRAC_PI_2;
use std::sync::Mutex;
use std::sync::atomic::{AtomicI64, AtomicU32, Ordering};

use pms_screen::Control as Key;

use pms_draw::solid::{V3, add, mul, sub};
use super::cam::{Shoot, View, brought_in};

/// Which camera: the park's own choice, one of its own held, or one of the watcher's: round him, or flying.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Camera {
    Auto,
    Held(Shoot),
    Free,
    Fly,
}

/// Where the flying camera is and which way it looks (radians round from +x toward +z, and up from level).
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Fly {
    pub eye: V3,
    pub round: f32,
    pub up: f32,
}

/// What the keys have it at: the camera; the free camera's way round from him (radians round from his front, up from level), how
/// far off, the watcher's cameras' field of view and whether it's a fisheye; the flying camera, once it's been put somewhere (where
/// the picture was from, when it was taken); when the park was stopped (its clock's ms); and when a key was last touched.
#[derive(Clone, Copy, Debug)]
pub(super) struct Controls {
    pub camera: Camera,
    pub round: f32,
    pub up: f32,
    pub far: f32,
    pub fov: f32,
    pub fish: bool,
    pub fly: Option<Fly>,
    pub stopped: Option<i64>,
    touched: i64,
}

const AS_IT_WAS: Controls = Controls { camera: Camera::Auto, round: -FRAC_PI_2, up: 0.3, far: 6.0, fov: 60.0, fish: false, fly: None, stopped: None, touched: 0 };

static NOW: Mutex<Controls> = Mutex::new(AS_IT_WAS);

/// How many times he's been told to skate, and to do something where he stands; and how long the park's been stopped, all told (ms):
/// its clock's that far behind from then on, so that it goes on from where it was.
static TOLD: [AtomicU32; 2] = [AtomicU32::new(0), AtomicU32::new(0)];
static BEHIND: AtomicI64 = AtomicI64::new(0);

/// How long it keeps what the keys asked for after the last of them.
const FORGET_MS: i64 = 10 * 60 * 1000;
/// The free camera: its field of view's least and most, and each key's step of it; how close and far it goes; how far round and up
/// a pixel's drag turns it, and the most it goes up (short of straight down) and down (a little under level).
const FOV: (f32, f32, f32) = (20.0, 120.0, 10.0);
const FAR: (f32, f32) = (1.5, 80.0);
const TURN: (f32, f32) = (0.008, 0.006);
const UP: (f32, f32) = (-0.08, 1.45);
/// The flying camera: how far up and down it looks at the most (short of straight); how far a notch of the wheel takes it, and
/// a pixel's drag with the other button, at the ground, and for each metre it's up; and how far out, low and high it goes.
const FLY_UP: f32 = 1.5;
const FLY_NOTCH: (f32, f32) = (1.5, 0.08);
const FLY_SLIDE: (f32, f32) = (0.03, 0.0015);
const FLY_OUT: f32 = 4000.0;
const FLY_Y: (f32, f32) = (0.3, 2500.0);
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
    c.camera != Camera::Auto || c.stopped.is_some()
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
                Camera::Free => Camera::Fly,
                Camera::Fly => Camera::Auto,
            }
        }
        Key::Free => c.camera = if c.camera == Camera::Free { Camera::Auto } else { Camera::Free },
        // The flying camera starts from wherever the picture's from then (`flying`), each time it's taken.
        Key::Fly => {
            c.camera = if c.camera == Camera::Fly { Camera::Auto } else { Camera::Fly };
            c.fly = None;
        }
        Key::FovIn => c.fov = (c.fov - FOV.2).max(FOV.0),
        Key::FovOut => c.fov = (c.fov + FOV.2).min(FOV.1),
        Key::Fish => c.fish = !c.fish,
        Key::Pause => match c.stopped.take() {
            Some(was) => goes_on(was, at),
            None => c.stopped = Some(at),
        },
        Key::Line | Key::Trick => {
            TOLD[usize::from(key == Key::Trick)].fetch_add(1, Ordering::Relaxed);
            if let Some(was) = c.stopped.take() {
                goes_on(was, at);
            }
        }
        Key::Reset => {
            if let Some(was) = c.stopped {
                goes_on(was, at);
            }
            *c = AS_IT_WAS;
        }
    });
}

/// The picture dragged across and down by so many pixels, its wheel turned (120 a notch), and dragged with the other button held:
/// the free camera round, up and down, and in or out; or the flying one looking round, flying ahead or back, and sliding across
/// and up or down. Dragging takes the free camera, if neither was on.
pub(crate) fn look([dx, dy, wheel, sx, sy]: [i32; 5]) {
    change(|c| {
        if c.camera == Camera::Fly
            && let Some(f) = &mut c.fly
        {
            // A drag turns it the way the same drag turns the free camera round him.
            f.round += dx as f32 * TURN.0;
            f.up = (f.up - dy as f32 * TURN.1).clamp(-FLY_UP, FLY_UP);
            let ahead = [f.up.cos() * f.round.cos(), f.up.sin(), f.up.cos() * f.round.sin()];
            let right = [-f.round.sin(), 0.0, f.round.cos()];
            let high = f.eye[1].max(0.0);
            let (go, slide) = (wheel as f32 / 120.0 * (FLY_NOTCH.0 + FLY_NOTCH.1 * high), FLY_SLIDE.0 + FLY_SLIDE.1 * high);
            let eye = add(f.eye, add(mul(ahead, go), add(mul(right, -sx as f32 * slide), [0.0, sy as f32 * slide, 0.0])));
            f.eye = [eye[0].clamp(-FLY_OUT, FLY_OUT), eye[1].clamp(FLY_Y.0, FLY_Y.1), eye[2].clamp(-FLY_OUT, FLY_OUT)];
            return;
        }
        if c.camera == Camera::Fly {
            return;
        }
        c.camera = Camera::Free;
        c.round += dx as f32 * TURN.0;
        c.up = (c.up + dy as f32 * TURN.1).clamp(UP.0, UP.1);
        c.far = (c.far * 0.88f32.powf(wheel as f32 / 120.0)).clamp(FAR.0, FAR.1);
    });
}

/// The park, stopped at `was`, goes on at `at`.
fn goes_on(was: i64, at: i64) {
    BEHIND.fetch_add((at - was).max(0), Ordering::Relaxed);
}

/// The park's clock as the keys have it at `ms`: where it was stopped, if it is; and as far behind as it's been stopped.
pub(super) fn clock(ms: i64) -> i64 {
    now().stopped.map_or(ms, |at| at.min(ms)) - BEHIND.load(Ordering::Relaxed)
}

/// How many times he's been told to skate, and to do something where he stands.
pub(super) fn told() -> [u32; 2] {
    std::array::from_fn(|k| TOLD[k].load(Ordering::Relaxed))
}

/// The free camera, round `at` (the middle of him) as the keys have it.
pub(super) fn free(c: &Controls, at: V3) -> View {
    let (r, u, d) = (c.round, c.up, c.far);
    let eye = [at[0] + d * u.cos() * r.cos(), at[1] + d * u.sin(), at[2] + d * u.cos() * r.sin()];
    View { shoot: Shoot::Orbit, eye: brought_in(at, eye), look: at, roll: 0.0, fov: c.fov, fish: if c.fish { FISH } else { 0.0 } }
}

/// The flying camera, as the keys have it: put where `was` is from, the first time it's asked for since it was taken.
pub(super) fn flying(c: &Controls, was: &View) -> View {
    let f = c.fly.unwrap_or_else(|| {
        let d = sub(was.look, was.eye);
        let fly = Fly { eye: was.eye, round: d[2].atan2(d[0]), up: d[1].atan2(d[0].hypot(d[2])).clamp(-FLY_UP, FLY_UP) };
        change(|c| {
            if c.camera == Camera::Fly && c.fly.is_none() {
                c.fly = Some(fly);
            }
        });
        fly
    });
    let ahead = [f.up.cos() * f.round.cos(), f.up.sin(), f.up.cos() * f.round.sin()];
    View { shoot: Shoot::Orbit, eye: f.eye, look: add(f.eye, ahead), roll: 0.0, fov: c.fov, fish: if c.fish { FISH } else { 0.0 } }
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
        Camera::Fly => t::SKATE_FLY.with(&[("fov", &(c.fov.round() as i32))]),
    };
    let mut more = String::new();
    if c.fish && matches!(c.camera, Camera::Free | Camera::Fly) {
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
        for _ in 0..7 {
            press(Key::Camera);
            seen.push(now().camera);
        }
        assert_eq!(seen.first(), seen.last());
        assert!(seen.contains(&Camera::Free) && seen.contains(&Camera::Fly) && seen.contains(&Camera::Held(Shoot::Filmer)));
        for _ in 0..30 {
            press(Key::FovOut);
        }
        assert_eq!(now().fov, FOV.1);
        press(Key::Reset);
        look([0, 100_000, -100_000, 0, 0]);
        let c = now();
        assert!(c.camera == Camera::Free && c.up <= UP.1 && c.up < FRAC_PI_2 && c.far <= FAR.1);
        let v = free(&c, [0.0, 0.9, 0.0]);
        assert!(v.eye[1] >= 0.25 && (v.eye[0] - v.look[0]).hypot(v.eye[2] - v.look[2]) > 1e-3);
        // The flying camera starts where the picture was from, looking the same way; flies the way it looks, and slides; and stays
        // off the ground and in the sky.
        press(Key::Fly);
        let was = View { shoot: Shoot::Orbit, eye: [10.0, 4.0, -3.0], look: [10.0, 4.0, 7.0], roll: 0.0, fov: 60.0, fish: 0.0 };
        let v = flying(&now(), &was);
        assert!(sub(v.eye, was.eye).iter().all(|d| d.abs() < 1e-4) && (v.look[2] - v.eye[2] - 1.0).abs() < 1e-3);
        look([0, 0, 240, 0, 0]);
        let v = flying(&now(), &was);
        assert!(v.eye[2] > -3.0 + 2.0 && (v.eye[0] - 10.0).abs() < 1e-3, "{:?}", v.eye);
        look([0, 0, 0, 0, 100_000]);
        let v = flying(&now(), &was);
        assert!((v.eye[1] - FLY_Y.1).abs() < 1e-3, "{:?}", v.eye);
        look([0, 0, 0, 0, -10_000_000]);
        assert!((flying(&now(), &was).eye[1] - FLY_Y.0).abs() < 1e-3);
        press(Key::Reset);
        assert!(!on());
        // Stopped, its clock stands still; gone on, it goes on from there.
        let ms = now_ms();
        press(Key::Pause);
        let stood = clock(ms + 50);
        assert_eq!(clock(ms + 5000), clock(ms + 9000));
        assert!(stood <= ms + 50);
        press(Key::Pause);
        assert!(clock(now_ms()) >= stood && !on());
    }
}
