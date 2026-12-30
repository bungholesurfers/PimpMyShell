//! The slow cooker: a pot of chili on the taskbar, from H$N (shop/), on for as long as Windows has. The chili shows how long: red and full
//! the first day, brown by the third, a third of it left by the tenth. Pointed at, it says the time.
//!
//! It's a widget of its own after the TVs, there while it's bought (`among`), drawn by a thread only when it has something new to show: its
//! lid moves now and then, the rest takes days.

use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use pms_screen::{Screen, Status};
use windows::Win32::System::SystemInformation::GetTickCount64;

use crate::config::{Config, MeterSpec, Style};
use crate::feed::motion::ease::hop;
use crate::feed::motion::ink::Path;
use crate::feed::motion::{Paint, Stage as Room, faint};
use crate::feed::pic::{Rgb, mix};
use crate::feed::shape::Map;
use crate::lang::shop as t;
use crate::shop::Item;

/// Its screen's name, and its slot's; and its slot's `set`.
const NAME: &str = "Slow Cooker";
pub const SET: &str = "cooker";

const DAY: f32 = 86_400_000.0;

/// How long it's been on, in ms: as long as Windows. (Not by the wall clock, which may be set while it's cooking.)
pub(crate) fn on_for() -> i64 {
    let ms = unsafe { GetTickCount64() };
    ms as i64
}

/// The day it was put on: when Windows started, as somebody'd write it on a piece of tape.
pub(crate) fn since() -> String {
    let day = crate::pimpcast::day_here((pms_screen::now_ms() as i64 - on_for()) / 1000);
    format!("{}/{}", day.0, day.1)
}

/// `config` with its slot after the last TV, where it's been bought: or after everything, with no TV.
pub(crate) fn among(config: &Config) -> Option<Config> {
    if !crate::shop::bought(config, Item::Cooker) || config.meters.iter().any(|m| m.style == Style::Screen && m.label == NAME) {
        return None;
    }
    let mut out = config.clone();
    let mut slot: MeterSpec = crate::config::parse(&format!("[[meter]]\nlabel = \"{NAME}\"\nstyle = \"screen\"")).ok()?.meters.into_iter().next()?;
    slot.set = Some(SET.into());
    let after = config.meters.iter().rposition(|m| m.style == Style::Screen).unwrap_or(config.meters.len().saturating_sub(1));
    slot.group = config.meters.get(after).and_then(|m| m.group.clone());
    out.meters.insert((after + 1).min(out.meters.len()), slot);
    Some(out)
}

/// How the chili is after `days`: how full the pot is (1, all of it), and its color.
pub(crate) fn chili(days: f32) -> (f32, Rgb) {
    const AS: [(f32, f32, Rgb); 5] = [(0.0, 1.0, [206, 44, 22]), (1.0, 0.96, [186, 46, 22]), (3.0, 0.80, [122, 58, 24]), (10.0, 0.33, [44, 24, 16]), (30.0, 0.12, [16, 12, 12])];
    let after = AS.partition_point(|a| a.0 <= days).min(AS.len() - 1);
    let (a, b) = (AS[after.saturating_sub(1)], AS[after]);
    let k = if b.0 > a.0 { ((days - a.0) / (b.0 - a.0)).clamp(0.0, 1.0) } else { 0.0 };
    (a.1 + (b.1 - a.1) * k, mix(a.2, b.2, k))
}

/// It, on a taskbar that's behind it: `days` on, `step` of its lid's moving (0, still).
fn draw(s: &mut Room, days: f32, step: u32) {
    const ALMOND: Rgb = [236, 222, 190];
    let mid = s.middle().0;
    let (full, c) = chili(days);
    s.ground([10, 10, 14]);
    // The base it stands in, and its dial, which has one setting that matters.
    let base = Path::round(mid - 220.0, 330.0, 440.0, 118.0, 34.0);
    s.fill(&base, &Map::ID, Paint::Along((mid - 220.0, 0.0), (mid + 220.0, 0.0), &[(0.0, mix(ALMOND, [0; 3], 0.45)), (0.25, ALMOND), (0.55, ALMOND), (1.0, mix(ALMOND, [0; 3], 0.55))]));
    s.fill(&Path::round(mid - 220.0, 402.0, 440.0, 46.0, 22.0), &Map::ID, [112, 66, 36]);
    s.fill(&Path::circle((mid, 376.0), 24.0), &Map::ID, [40, 34, 34]);
    s.fill(&Path::circle((mid + 9.0, 367.0), 7.0), &Map::ID, [255, 92, 48]);
    // The pot: glass, for the chili to be seen in.
    let (top, foot) = (150.0f32, 344.0f32);
    s.fill(&Path::round(mid - 196.0, top, 392.0, foot - top, 40.0), &Map::ID, faint([190, 206, 220], 0.30));
    let level = foot - 8.0 - (foot - top - 22.0) * full;
    let deep = (foot - 8.0 - level).max(12.0);
    s.fill(&Path::round(mid - 184.0, level, 368.0, deep, 32.0f32.min(deep / 2.0)), &Map::ID, Paint::Along((0.0, level), (0.0, foot), &[(0.0, mix(c, [255, 190, 120], 0.22)), (0.2, c), (1.0, mix(c, [0; 3], 0.45))]));
    // Beans, while there are any.
    if days < 8.0 {
        for i in 0..9u32 {
            let (x, y) = (crate::feed::motion::ease::chance(i, 3) * 320.0 - 160.0, crate::feed::motion::ease::chance(i, 4));
            s.fill(&Path::ellipse((mid + x, level + 30.0 + y * (deep - 60.0).max(0.0)), 17.0, 11.0), &Map::ID, mix(c, [60, 14, 10], 0.55));
        }
    }
    // Where it's been and isn't any more.
    if full < 0.9 {
        s.fill(&Path::round(mid - 184.0, top + 20.0, 368.0, 10.0, 5.0), &Map::ID, faint(mix(c, [80, 50, 30], 0.4), 0.75));
    }
    s.fill(&Path::round(mid - 178.0, top + 10.0, 26.0, foot - top - 40.0, 13.0), &Map::ID, faint([255; 3], 0.34));
    for side in [-1.0f32, 1.0] {
        s.fill(&Path::round(mid + side * 222.0 - 24.0, 214.0, 48.0, 36.0, 14.0), &Map::ID, [60, 44, 36]);
    }
    // Its lid, which lifts a little to say that it's working.
    let up = hop(step as f32 / LIFTS as f32) * 22.0;
    let tilt = Map::shift(-mid, -top).then(Map::turn(up * 0.0022)).then(Map::shift(mid, top - up));
    s.fill(&Path::ellipse((mid, top - 8.0), 196.0, 58.0), &tilt, faint([196, 214, 228], 0.55));
    s.fill(&Path::round(mid - 204.0, top - 14.0, 408.0, 26.0, 13.0), &tilt, [150, 160, 172]);
    s.fill(&Path::round(mid - 30.0, top - 98.0, 60.0, 44.0, 16.0), &tilt, [54, 40, 34]);
    if step > 0 {
        for (i, x) in [-120.0f32, 60.0].into_iter().enumerate() {
            let y = top - 60.0 - step as f32 * 11.0 - i as f32 * 14.0;
            s.fill(&Path::ellipse((mid + x + (step as f32 * 0.9 + i as f32).sin() * 14.0, y), 30.0, 22.0), &Map::ID, faint([230, 230, 236], 0.45 * (1.0 - step as f32 / LIFTS as f32)));
        }
    }
}

/// How many pictures its lid's lifting is, and how long each is up; and how often it does, in ms.
const LIFTS: u32 = 9;
const LIFT_MS: i64 = 90;
const EVERY: i64 = 20_000;

/// Which of them it's at, `at` ms after Windows started.
fn lifting(at: i64) -> u32 {
    let step = at.rem_euclid(EVERY) / LIFT_MS;
    if step < i64::from(LIFTS) { step as u32 } else { 0 }
}

/// How long until there's another.
fn waits(at: i64) -> i64 {
    let into = at.rem_euclid(EVERY);
    if into < i64::from(LIFTS) * LIFT_MS { LIFT_MS - into % LIFT_MS } else { EVERY - into }
}

/// The daemon's part of it: it's out while it's bought.
#[derive(Default)]
pub(crate) struct Watch {
    /// What draws it: whether it had a picture to draw, once it's over.
    thread: Option<JoinHandle<bool>>,
    /// It had none: when to try again, rather than at every look.
    again: Option<Instant>,
}

/// How long after there was no picture to be had it's tried again.
const AGAIN: Duration = Duration::from_secs(60);

static OUT: AtomicBool = AtomicBool::new(false);

impl Watch {
    pub fn follow(&mut self, config: &Config) {
        let out = crate::shop::bought(config, Item::Cooker);
        OUT.store(out, Ordering::Relaxed);
        if let Some(over) = self.thread.take_if(|t| t.is_finished()) {
            self.again = (!over.join().unwrap_or(false)).then(|| Instant::now() + AGAIN);
        }
        if out && self.thread.is_none() && self.again.is_none_or(|at| Instant::now() >= at) {
            self.thread = std::thread::Builder::new().name("slow cooker".into()).spawn(run).ok();
        }
    }

    pub fn stop(&mut self) {
        OUT.store(false, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// Draws it for as long as it's out: whether there was a picture to draw. The log doesn't say what it is: what somebody's bought is
/// nobody's business.
fn run() -> bool {
    let screen = match Screen::create(NAME) {
        Ok(s) => s,
        Err(e) => {
            crate::log(format!("H$N: no picture for something that's bought{}", e.trim_start_matches(NAME)));
            return false;
        }
    };
    // A button beside the TVs, as far as the taskbar knows, which has a card that says what it's told (pms-tap's remote_modern.rs).
    screen.set_status(Status { tv_on: true, note: true, modern: true, ..Status::default() });
    let mut room: Option<Room> = None;
    let mut drawn = None;
    while OUT.load(Ordering::Relaxed) {
        let at = on_for();
        screen.set_info(&format!("how\t{}\n", t::COOKER_TIP.with(&[("time", &crate::shop::long(at))])));
        let dark = crate::daemon::DISPLAY_OFF.load(Ordering::Relaxed);
        if !dark && let Some((w, h)) = screen.wanted() {
            let step = lifting(at);
            // An hour's cooking doesn't show.
            let look = (at / 3_600_000, step, w, h);
            if drawn != Some(look) {
                let s = room.take().filter(|r| (r.w, r.h) == (w as usize, h as usize)).unwrap_or_else(|| Room::new(w as usize, h as usize));
                let s = room.insert(s);
                draw(s, at as f32 / DAY, step);
                screen.publish(w, h, s.pixels());
                drawn = Some(look);
            }
        }
        // A second at the most, for it to be put away when it is.
        screen.rest(if dark { 1000 } else { waits(at).clamp(10, 1000) as u64 });
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_cooks_down_and_never_up() {
        let mut was = chili(0.0);
        assert_eq!(was.0, 1.0);
        for hour in 1..24 * 60 {
            let now = chili(hour as f32 / 24.0);
            assert!(now.0 <= was.0 && now.1.iter().zip(was.1).all(|(n, w)| *n <= w || *n - w < 30), "hour {hour}: {now:?} after {was:?}");
            was = now;
        }
        assert!((0.3..0.36).contains(&chili(10.0).0) && chili(400.0) == chili(30.0));
    }

    #[test]
    fn its_after_the_tvs_while_its_bought() {
        let with = |bought: &str| crate::config::parse(&format!("{bought}[[meter]]\nlabel = \"TV\"\nstyle = \"screen\"\ngroup = \"tv\"\n[[meter]]\nlabel = \"RAM\"\nexpr = \"1\"\nmax = 1")).unwrap();
        assert!(among(&with("")).is_none());
        let out = among(&with("[shop]\nbought = [\"slow_cooker\"]\n")).unwrap();
        assert_eq!(out.meters.iter().map(|m| m.label.as_str()).collect::<Vec<_>>(), ["TV", NAME, "RAM"]);
        assert_eq!((out.meters[1].set.as_deref(), out.meters[1].group.as_deref()), (Some(SET), Some("tv")));
    }

    #[test]
    fn its_lid_lifts_and_it_waits_till_it_does_again() {
        assert_eq!((lifting(0), lifting(LIFT_MS * 3 + 1), lifting(EVERY - 1)), (0, 3, 0));
        for at in 0..EVERY {
            assert!(waits(at) > 0 && (lifting(at) == lifting(at + waits(at) - 1)), "{at}");
        }
    }
}
