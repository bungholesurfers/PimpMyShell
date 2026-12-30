//! Channel 3's crab gets out: every few hours he stops bouncing, goes to the picture's bottom corner, climbs out of the TV, and walks
//! along the taskbar to see which meter's busiest. Channel 3 has a sign up till he's back.
//!
//! The daemon says when (`Watch`), and which TV he climbs out of. The taskbar has his walk to itself (pms-tap's crab.rs), and says when
//! he's on his way home; the channel has the rest (tv.rs), by the wall clock, which the daemon, the studio and Explorer all go by: when
//! he set off, and when he's back in (`Outing`). It's the same on every set, as the channel's one broadcast.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows::Win32::System::Threading::{CreateEventW, EVENT_MODIFY_STATE, OpenEventW, SetEvent, WaitForSingleObject};
use windows::core::{Owned, PCWSTR, w};

use crate::config::{Config, Style};
use crate::tv::Kept;

/// How long he goes on bouncing once it's settled, in milliseconds: a set that had to come to his channel has had its snow by then.
/// Then how long he takes to the corner; and, back in, from the corner to where he'd have been.
const BOUNCES: u64 = 2600;
const GOES: u64 = 1100;
const SETTLES: u64 = 1000;
/// How long after he's gone his sign comes down, once he's out of its way, and how long that takes.
const SIGN_AFTER: u64 = 900;
const SIGN_DROPS: u64 = 260;
/// How long he's ever out.
const LONGEST: u64 = 4 * 60 * 1000;

/// The first time out, and the next after each, in seconds from the daemon's start, or from the last.
const FIRST: (u64, u64) = (25 * 60, 55 * 60);
const NEXT: (u64, u64) = (150 * 60, 300 * 60);
/// How long he waits for a set to come to his channel by itself; then one that's wandering goes there for him. And how long before
/// he tries again, where he couldn't get out.
const WAITS: u64 = 10 * 60;
const AGAIN: u64 = 10 * 60;

/// A walk of his.
#[derive(Clone, PartialEq, Debug)]
pub struct Outing {
    /// Which it is, counting from the start of the daemon.
    pub which: u64,
    /// The TV he climbs out of, and by which side.
    pub set: Arc<str>,
    pub right: bool,
    /// When it began, and when he's back in the TV, once that's known: on the wall clock, in milliseconds.
    pub began: u64,
    pub back: Option<u64>,
}

/// Where he is, as his channel has it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum There {
    /// As ever.
    Bounces,
    /// On his way to the corner, this far (0 to 1), from where he was then.
    Goes(f32, u64),
    /// On the taskbar, and how far down his sign's come (0 to 1).
    Out(f32),
    /// Back, and this far from the corner to where he'd have been.
    Back(f32),
}

impl Outing {
    /// When he's off the channel, and on the taskbar.
    fn out_at(&self) -> u64 {
        self.began + BOUNCES + GOES
    }

    pub fn there(&self, now: u64) -> There {
        let far = |since: u64, takes: u64| {
            let t = (now.saturating_sub(since) as f32 / takes as f32).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        match self.back {
            Some(back) if now >= back + SETTLES => There::Bounces,
            Some(back) if now >= back => There::Back(far(back, SETTLES)),
            _ if now >= self.out_at() => There::Out(far(self.out_at() + SIGN_AFTER, SIGN_DROPS)),
            _ if now >= self.began + BOUNCES => There::Goes(far(self.began + BOUNCES, GOES), self.began + BOUNCES),
            _ => There::Bounces,
        }
    }

    /// Before it began, it's over too: the clock's been set back since, and it would go on till that's caught up.
    fn over(&self, now: u64) -> bool {
        self.back.is_some_and(|back| now >= back + SETTLES) || now >= self.out_at() + LONGEST || now < self.began
    }
}

static NOW: Mutex<Option<Outing>> = Mutex::new(None);

/// The walk he's on, or going on, if he is.
pub fn now() -> Option<Outing> {
    let mut n = NOW.lock().unwrap_or_else(PoisonError::into_inner);
    if n.as_ref().is_some_and(|o| o.over(pms_screen::now_ms())) {
        *n = None;
    }
    n.clone()
}

/// The studio's told of it.
pub fn set(outing: Option<Outing>) {
    *NOW.lock().unwrap_or_else(PoisonError::into_inner) = outing;
}

/// The TV he gets out of, of `names`, as they were showing (`kept`): one that's on his channel; if he's `asked` for, or tired of
/// waiting, one that's wandering from channel to channel; and if he's asked for, any that's on.
fn way_out(names: &[String], kept: impl Fn(&str) -> Kept, asked: bool, tired: bool) -> Option<&String> {
    let find = |ok: &dyn Fn(Kept) -> bool| names.iter().find(|n| { let k = kept(n); k.on && ok(k) });
    // The console's channel is somebody's game, perhaps.
    find(&|k| k.channel == 3).or_else(|| (asked || tired).then(|| find(&|k| k.shuffle && k.channel != 304)).flatten()).or_else(|| asked.then(|| find(&|_| true)).flatten())
}

/// Whether he gets out by its right: that's where most of the meters he could call on are.
pub(crate) fn by_the_right(config: &Config, set: &str) -> bool {
    let at = config.meters.iter().position(|m| m.style == Style::Screen && m.label == set).unwrap_or(0);
    let meters = |of: &[crate::config::MeterSpec]| of.iter().filter(|m| m.style != Style::Screen).count();
    meters(&config.meters[at..]) > meters(&config.meters[..at])
}

/// The event that has a running daemon let him out (`ask_daemon`).
const ASK_EVENT: PCWSTR = w!(r"Local\PimpMyShellCrab");

/// Has a running daemon let him out (the settings' TV page, `pms crab`).
pub fn ask_daemon() -> Result<(), String> {
    let ev = unsafe { OpenEventW(EVENT_MODIFY_STATE, false, ASK_EVENT) }
        .map_err(|_| if crate::daemon::running() { "the daemon that's running has no crab to let out, or he's to stay in, or there's no TV for him to climb out of".to_string() } else { "no daemon running".to_string() })?;
    let r = unsafe { SetEvent(ev) }.map_err(|e| e.to_string());
    unsafe { CloseHandle(ev) }.ok();
    r
}

/// The daemon's part: letting him out, and hearing when he's back.
#[derive(Default)]
pub struct Watch {
    ask: Option<Owned<HANDLE>>,
    /// When he's next to be out.
    due: Option<Instant>,
    /// He's been let out of the pot on the shopping channel (shop/), and is off as soon as he may be.
    potted: bool,
    which: u64,
}

impl Watch {
    /// He's let out of the pot: he goes for a walk at once, or as soon as the settings have it that he may.
    pub fn let_out(&mut self) {
        self.potted = true;
    }

    /// Lets him out if it's time, and `may` be (somebody's there to see, and nobody else is on the TVs), or if he's asked for; and asks
    /// after him while he's out. `tell` is the taskbar, which is told and asks back.
    pub fn look(&mut self, config: &Config, may: bool, tell: impl Fn(&str) -> Result<String, String>) {
        let now = pms_screen::now_ms();
        if self.ask.is_none() {
            self.ask = unsafe { CreateEventW(None, false, false, ASK_EVENT) }.ok().map(|e| unsafe { Owned::new(e) });
        }
        let potted = std::mem::take(&mut self.potted);
        let asked = self.ask.as_ref().is_some_and(|e| unsafe { WaitForSingleObject(**e, 0) } == WAIT_OBJECT_0) || potted;
        if let Some(mut out) = self::now() {
            if out.back.is_none() && now > out.out_at() + 500 {
                out.back = heard(&tell("crab state"), now);
                if out.back.is_some() {
                    set(Some(out));
                }
            }
            return;
        }
        let at = Instant::now();
        let due = *self.due.get_or_insert_with(|| at + Duration::from_secs(crate::update::random_secs(FIRST)));
        let late = at.saturating_duration_since(due).as_secs();
        if !asked && !(may && at >= due) {
            return;
        }
        let text = std::fs::read_to_string(crate::tv::state_file()).unwrap_or_default();
        let kept = crate::tv::kept_sets(&text);
        let names = crate::tv::set_names(config);
        // None yet: he waits for one. Out of the pot, he's on the shopping channel, and so is some TV.
        let there = |n: &&String| kept.get(*n).is_some_and(|k| k.on && k.channel == crate::shop::CHANNEL);
        let Some(name) = names.iter().find(there).filter(|_| potted).or_else(|| way_out(&names, |n| kept.get(n).copied().unwrap_or_default(), asked, late >= WAITS)) else { return };
        let (right, began) = (by_the_right(config, name), pms_screen::now_ms());
        crate::tray::crab_art();
        let said = tell(&format!("crab out {} {} {}", pms_tap::ipc::quote(name), if right { "right" } else { "left" }, BOUNCES + GOES));
        match said {
            Ok(r) if !r.starts_with("error") => {
                self.which += 1;
                self.due = Some(at + Duration::from_secs(crate::update::random_secs(NEXT)));
                crate::log(format!("channel 3's crab gets out{}", if asked { ", as asked" } else { "" }));
                set(Some(Outing { which: self.which, set: name.as_str().into(), right, began, back: None }));
            }
            Ok(e) | Err(e) => {
                self.due = Some(at + Duration::from_secs(AGAIN));
                crate::log(format!("channel 3's crab couldn't get out: {}", e.trim_start_matches("error: ")));
            }
        }
    }

    /// He's to stay in, or there's no TV: he's put away if he's out, and starts afresh when there's one again.
    pub fn rest(&mut self, tell: impl Fn(&str) -> Result<String, String>) {
        if self.ask.is_none() {
            return;
        }
        *self = Watch { which: self.which, potted: self.potted, ..Watch::default() };
        if let Some(mut out) = now().filter(|o| o.back.is_none()) {
            let _ = tell("crab off");
            out.back = Some(pms_screen::now_ms());
            set(Some(out));
        }
    }
}

/// When he's back in the TV, by what the taskbar `said` of him at `now`: nothing while he's still about.
fn heard(said: &Result<String, String>, now: u64) -> Option<u64> {
    match said.as_deref().unwrap_or_default().split_once(' ') {
        Some(("home", ms)) => Some(now + ms.trim().parse::<u64>().unwrap_or(0).min(60_000)),
        // In, or there's no taskbar to say.
        _ if said.as_deref() != Ok("out") => Some(now),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn outing(back: Option<u64>) -> Outing {
        Outing { which: 1, set: "TV".into(), right: false, began: 1_000_000, back }
    }

    #[test]
    fn he_goes_to_the_corner_out_and_back_to_where_he_would_have_been() {
        let o = outing(None);
        assert_eq!(o.there(1_000_000), There::Bounces);
        assert_eq!(o.there(1_000_000 + BOUNCES), There::Goes(0.0, 1_000_000 + BOUNCES));
        assert!(matches!(o.there(1_000_000 + BOUNCES + GOES / 2), There::Goes(far, _) if (0.4..0.6).contains(&far)));
        assert_eq!((o.there(o.out_at()), o.there(o.out_at() + SIGN_AFTER + SIGN_DROPS)), (There::Out(0.0), There::Out(1.0)));
        assert!(!o.over(o.out_at() + 60_000) && o.over(o.out_at() + LONGEST), "however long he's out, there's an end to it");
        let o = outing(Some(1_060_000));
        assert_eq!(o.there(1_059_999), There::Out(1.0));
        assert_eq!(o.there(1_060_000), There::Back(0.0));
        assert_eq!(o.there(1_060_000 + SETTLES), There::Bounces);
        assert!(!o.over(1_060_000) && o.over(1_060_000 + SETTLES));
        // The clock's set back by more than he's been out: he isn't out till it's caught up.
        assert!([None, Some(1_060_000)].into_iter().all(|back| !outing(back).over(1_000_000) && outing(back).over(400_000)));
    }

    #[test]
    fn he_waits_for_a_set_on_his_channel_unless_hes_asked_for_or_tired() {
        let names = ["A", "B", "C", "D"].map(str::to_string);
        let kept = |a: (u32, bool, bool), b: (u32, bool, bool), c: (u32, bool, bool)| {
            move |n: &str| {
                let (channel, shuffle, on) = match n { "A" => a, "B" => b, "C" => c, _ => (3, true, false) };
                Kept { channel, shuffle, on }
            }
        };
        let way = |k: &dyn Fn(&str) -> Kept, asked, tired| way_out(&names, k, asked, tired).map(String::as_str);
        let there = kept((5, false, true), (106, true, true), (3, false, true));
        assert_eq!(way(&there, false, false), Some("C"));
        let wandering = kept((5, false, true), (106, true, true), (304, true, true));
        assert_eq!((way(&wandering, false, false), way(&wandering, false, true), way(&wandering, true, false)), (None, Some("B"), Some("B")));
        // The console's isn't left for him unless he's asked for, nor a set that was told to stay where it is.
        let held = kept((5, false, true), (106, false, true), (304, true, true));
        assert_eq!((way(&held, false, true), way(&held, true, false)), (None, Some("A")));
        let off = kept((3, false, false), (106, true, false), (3, true, false));
        assert_eq!(way(&off, true, true), None);
    }

    #[test]
    fn the_taskbar_says_when_hes_back() {
        let ok = |s: &str| Ok(s.to_string());
        assert_eq!(heard(&ok("out"), 500), None);
        assert_eq!(heard(&ok("home 2300"), 500), Some(2800));
        assert_eq!(heard(&ok("in"), 500), Some(500));
        assert_eq!(heard(&ok("error: no such thing"), 500), Some(500));
        assert_eq!(heard(&Err("no TAP".into()), 500), Some(500));
    }

    #[test]
    fn he_gets_out_on_the_side_the_meters_are() {
        let config = |order: &[&str]| {
            let meters: String = order.iter().map(|l| format!("[[meter]]\nlabel = \"{l}\"\nstyle = \"{}\"\nsource = \"{}\"\n", if l.starts_with("TV") { "screen" } else { "history" }, if l.starts_with("TV") { "tv" } else { "cpu" })).collect();
            crate::config::parse(&meters).unwrap()
        };
        assert!(!by_the_right(&config(&["CPU", "GPU", "TV"]), "TV"));
        assert!(by_the_right(&config(&["TV", "CPU", "GPU"]), "TV"));
        assert!(!by_the_right(&config(&["TV"]), "TV"));
    }
}
