//! The microwave: a kitchen timer on the taskbar. It isn't in the settings: it's put out from the tray's menu, the settings' Widgets page or
//! `pms microwave`, and put away on its own card. Its slot is always among the widgets, hidden (`among`), so that neither builds the
//! taskbar's strip again.
//!
//! Its keys are oven.rs's, its picture look.rs's. Its state's in a small file beside the settings, by the wall clock, so a timer outlives a
//! restart, and one that ran out while the PC was off says so. Put away, the file goes. It draws only when there's something new to see:
//! twelve times a second while the plate turns, never while the display's off.

mod look;
mod oven;

use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;

use pms_screen::{OvenKey, Screen, Status};
use windows::Win32::Foundation::{HANDLE, WAIT_OBJECT_0};
use windows::Win32::System::Threading::{CreateEventW, EVENT_MODIFY_STATE, OpenEventW, SetEvent, WaitForSingleObject};
use windows_core::{Owned, PCWSTR, w};

use crate::config::{Config, MeterSpec, Style};
use crate::lang::microwave as t;
use oven::{Ding, Doing, Food, Oven};

/// Its screen's name, and its slot's.
const NAME: &str = "Microwave";
/// Its slot's `set`.
pub const SET: &str = "microwave";
const ASK_EVENT: PCWSTR = w!("PimpMyShellMicrowave");
/// How long it steams once it's done, in ms.
const STEAMS: i64 = 45_000;

/// It's on the taskbar.
static OUT: AtomicBool = AtomicBool::new(false);
/// What's been asked of it from outside its own picture, for its thread; and what it has to say, for the daemon.
static ASKED: Mutex<Vec<Ask>> = Mutex::new(Vec::new());
static NEWS: Mutex<Vec<News>> = Mutex::new(Vec::new());

/// What can be asked of it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Ask {
    /// Put out, if it isn't.
    Out,
    /// Put out, and on for so many seconds.
    Cook(i64),
    /// What's done taken out of it.
    Empty,
    /// Put away.
    Away,
}

/// What it has to say.
pub enum News {
    /// Something's done, or still in there.
    Ding(Box<crate::notices::Notice>),
    /// It's been taken out: there's nothing to say any more.
    Over,
}

/// Whether it's out.
pub fn out() -> bool {
    OUT.load(Ordering::Relaxed)
}

/// Whether there's something in it, that it's to say of: not a time to be keeping things quiet.
static COOKING: AtomicBool = AtomicBool::new(false);

pub fn cooking() -> bool {
    out() && COOKING.load(Ordering::Relaxed)
}

/// Asks something of it, in the daemon.
pub fn ask(what: Ask) {
    match what {
        Ask::Out | Ask::Cook(_) => OUT.store(true, Ordering::Relaxed),
        Ask::Away => OUT.store(false, Ordering::Relaxed),
        Ask::Empty => {}
    }
    if let Ok(mut asked) = ASKED.lock() {
        asked.push(what);
    }
}

/// `config` with its slot, after everything else that's on the strip. With nothing else on it, only once it's out: there's no strip till
/// then (the daemon makes one for it).
pub fn among(config: &Config) -> Option<Config> {
    if config.meters.is_empty() && !out() {
        return None;
    }
    let mut out = config.clone();
    let mut slot: MeterSpec = crate::config::parse(&format!("[[meter]]\nlabel = \"{NAME}\"\nstyle = \"screen\"")).ok()?.meters.into_iter().next()?;
    slot.set = Some(SET.into());
    slot.group = config.meters.last().and_then(|m| m.group.clone());
    // One of yours by that name would have its picture.
    if config.meters.iter().any(|m| m.style == Style::Screen && m.label == NAME) {
        return None;
    }
    out.meters.push(slot);
    Some(out)
}

fn state_file() -> PathBuf {
    crate::config::beside_config("microwave.txt")
}

/// What `pms microwave` was asked, for the daemon to read once its event's set.
fn asked_file() -> PathBuf {
    pms_tap::data_dir().join("microwave-asked.txt")
}

/// `pms microwave [<time>|away]`, as it's said: nothing to put it out, a time to cook for ("90", "2:30", "5m"), or "away".
pub fn parse(words: &str) -> Result<Ask, String> {
    let says = words.trim();
    let bad = || format!("`{says}` isn't a time: 90 (seconds), 2:30 or 5m; or `away`");
    let secs = match says {
        "" => return Ok(Ask::Out),
        "away" => return Ok(Ask::Away),
        s if s.ends_with('m') => s[..s.len() - 1].parse::<i64>().map_err(|_| bad())?.checked_mul(60).ok_or_else(bad)?,
        s => match s.split_once(':') {
            Some((m, s)) if s.len() == 2 => m.parse::<i64>().map_err(|_| bad())?.checked_mul(60).ok_or_else(bad)? + s.parse::<i64>().map_err(|_| bad())?,
            Some(_) => return Err(bad()),
            None => s.parse::<i64>().map_err(|_| bad())?,
        },
    };
    if (1..=LONGEST_ASKED).contains(&secs) { Ok(Ask::Cook(secs)) } else { Err(format!("`{says}`: it goes from a second to 99:99")) }
}

const LONGEST_ASKED: i64 = 99 * 60 + 99;

/// Asks the daemon that's running, from another program of ours.
pub fn ask_daemon(words: &str) -> Result<(), String> {
    parse(words)?;
    let ev = unsafe { OpenEventW(EVENT_MODIFY_STATE, false, ASK_EVENT) }.map_err(|_| "no daemon running".to_string())?;
    let ev = unsafe { Owned::new(ev) };
    std::fs::write(asked_file(), words.trim()).map_err(|e| e.to_string())?;
    unsafe { SetEvent(*ev) }.map_err(|e| e.to_string())
}

/// The daemon's part of it.
#[derive(Default)]
pub struct Watch {
    ask: Option<Owned<HANDLE>>,
    looked: bool,
    /// Its thread, while it's out.
    thread: Option<JoinHandle<()>>,
}

impl Watch {
    /// Hears what's asked, and has it out while it should be. What it has to say, if anything.
    pub fn look(&mut self) -> Option<News> {
        if !std::mem::replace(&mut self.looked, true) {
            self.ask = unsafe { CreateEventW(None, false, false, ASK_EVENT) }.ok().map(|e| unsafe { Owned::new(e) });
            // Left out the last time: with whatever's in it.
            if state_file().exists() {
                OUT.store(true, Ordering::Relaxed);
            }
        }
        if self.ask.as_ref().is_some_and(|e| unsafe { WaitForSingleObject(**e, 0) } == WAIT_OBJECT_0) {
            let words = std::fs::read_to_string(asked_file()).unwrap_or_default();
            let _ = std::fs::remove_file(asked_file());
            match parse(&words) {
                Ok(what) => ask(what),
                Err(e) => crate::log(format!("microwave: {e}")),
            }
        }
        if self.thread.as_ref().is_some_and(JoinHandle::is_finished) {
            self.thread = None;
        }
        if out() && self.thread.is_none() {
            self.thread = std::thread::Builder::new().name("microwave".into()).spawn(run).ok();
        }
        NEWS.lock().ok().and_then(|mut n| (!n.is_empty()).then(|| n.remove(0)))
    }

    /// The daemon's going: its state's kept already, at every key.
    pub fn stop(&mut self) {
        LEAVING.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

static LEAVING: AtomicBool = AtomicBool::new(false);

fn tell(news: News) {
    if let Ok(mut all) = NEWS.lock() {
        all.push(news);
    }
}

/// What came out, as a picture for the card: a file for each thing there is, among the icons the cards are shown with.
fn portrait(food: Food) -> Option<PathBuf> {
    const SIDE: usize = 96;
    let dir = pms_tap::data_dir().join("icons");
    let file = dir.join(format!("microwave-{}.png", oven::name(food)));
    let png = crate::twatch::faces::png(&look::plate(food, SIDE), SIDE).ok()?;
    std::fs::create_dir_all(&dir).and_then(|()| std::fs::write(&file, png)).ok()?;
    Some(file)
}

/// What the card says when it's done.
fn says(ding: Ding) -> crate::notices::Notice {
    let (title, body) = match ding.nth {
        0 => (t::DING.t(), done(ding.food)),
        1 => (t::DING_AGAIN.t(), t::STILL_IN.t()),
        _ => (t::DING_LAST.t(), t::GOING_COLD.t()),
    };
    crate::notices::microwave(title, body, portrait(ding.food))
}

fn done(food: Food) -> &'static str {
    match food {
        Food::Burrito => t::BURRITO_DONE,
        Food::Noodles => t::NOODLES_DONE,
        Food::Leftovers => t::LEFTOVERS_DONE,
        Food::Fish => t::FISH_DONE,
        Food::Disc => t::DISC_DONE,
        Food::Popcorn => t::POPCORN_DONE,
        Food::Tea => t::TEA_DONE,
        Food::Egg => t::EGG_DONE,
        Food::Pizza => t::PIZZA_DONE,
        Food::Tomato => t::TOMATO_DONE,
        Food::Pillow => t::NAP_DONE,
    }
    .t()
}

/// What the card's line says it's doing.
fn line(oven: &Oven) -> String {
    let name = |food| match food {
        Food::Burrito => t::BURRITO,
        Food::Noodles => t::NOODLES,
        Food::Leftovers => t::LEFTOVERS,
        Food::Fish => t::FISH,
        Food::Disc => t::DISC,
        Food::Popcorn => t::POPCORN,
        Food::Tea => t::TEA,
        Food::Egg => t::EGG,
        Food::Pizza => t::PIZZA,
        Food::Tomato => t::TOMATO,
        Food::Pillow => t::NAP,
    }
    .t();
    match oven.doing {
        Doing::Cooking { food, .. } => name(food).into(),
        Doing::Held { food, .. } => t::HELD.with(&[("food", &name(food))]),
        Doing::Done { .. } => t::TAKE_OUT.t().into(),
        Doing::Nothing if oven.typing() => t::PRESS_START.t().into(),
        Doing::Nothing if !oven.clock => t::SET_CLOCK.t().into(),
        Doing::Nothing => t::READY.t().into(),
    }
}

/// Its own thread, for as long as it's out.
fn run() {
    let screen = match Screen::create(NAME) {
        Ok(s) => s,
        Err(e) => {
            OUT.store(false, Ordering::Relaxed);
            return crate::log(format!("microwave: no picture: {e}"));
        }
    };
    let mut oven = Oven::kept(&std::fs::read_to_string(state_file()).unwrap_or_default());
    let (mut kept, mut px) = (look::Kept::default(), Vec::new());
    let mut clicks = screen.clicks();
    let mut drawn = None;
    let mut saved = None;
    let _ = screen.take_tune();
    screen.set_status(Status { tv_on: true, note: true, ..Status::default() });
    loop {
        let now = pms_screen::now_ms() as i64;
        let was_done = matches!(oven.doing, Doing::Done { .. });
        for what in ASKED.lock().map(|mut a| std::mem::take(&mut *a)).unwrap_or_default() {
            match what {
                Ask::Cook(secs) => oven.cook_any(secs, now),
                Ask::Empty => oven.empty(),
                Ask::Out | Ask::Away => {}
            }
        }
        // Each click it's had, one by one: three in a hurry are a minute and a half.
        let had = screen.clicks();
        for _ in 0..had.wrapping_sub(std::mem::replace(&mut clicks, had)).min(20) {
            oven.click(now);
        }
        if let Some(k) = screen.take_tune().and_then(OvenKey::from_tune) {
            if k == OvenKey::Away {
                OUT.store(false, Ordering::Relaxed);
            } else {
                oven.press(k, now);
            }
        }
        if was_done && (!out() || !matches!(oven.doing, Doing::Done { .. })) {
            tell(News::Over);
        }
        if let Some(ding) = oven.tick(now).filter(|_| out()) {
            tell(News::Ding(Box::new(says(ding))));
        }
        COOKING.store(!matches!(oven.doing, Doing::Nothing), Ordering::Relaxed);
        if !out() {
            // Unplugged.
            let _ = std::fs::remove_file(state_file());
            return;
        }
        let keep = oven.keep();
        if saved.as_ref() != Some(&keep) {
            if let Err(e) = std::fs::write(state_file(), &keep) {
                crate::log(format!("microwave: couldn't keep its state: {e}"));
            }
            saved = Some(keep);
        }
        if LEAVING.load(Ordering::Relaxed) {
            return;
        }
        let dark = crate::daemon::DISPLAY_OFF.load(Ordering::Relaxed);
        if !dark && let Some((w, h)) = screen.wanted() {
            let seen = picture(&oven, now, minutes_today());
            screen.set_info(&format!("oven\t{}\t{}\n", seen.display, line(&oven)));
            let new = (seen, w, h);
            if drawn.as_ref() != Some(&new) {
                px.resize((w * h * 4) as usize, 0);
                look::draw(&new.0, &mut kept, w as usize, h as usize, &mut px);
                screen.publish(w, h, &px);
                drawn = Some(new);
            }
        } else {
            screen.set_info(&format!("oven\t{}\t{}\n", oven.display(now, minutes_today()), line(&oven)));
        }
        screen.rest(if dark { 500 } else { waits(&oven, now) });
    }
}

/// What's to be seen of it at `now`, the time of day `local` minutes past midnight.
fn picture(oven: &Oven, now: i64, local: i64) -> look::Look {
    let tick = now.rem_euclid(1 << 30) * i64::from(look::FPS) / 1000;
    let step = (tick % look::STEPS as i64) as usize;
    let look = look::Look { display: oven.display(now, local), food: None, step: 0, lit: false, steam: false, cooked: 0, tick: 0 };
    match oven.doing {
        Doing::Nothing => look,
        Doing::Cooking { food, ends, all } => {
            let done = (100 - (ends - now) * 100 / all).clamp(0, 100) as u8;
            // A bag of popcorn fills in jumps, as it does: and each step's turn is kept, as any plate's is (look.rs).
            let cooked = if food == Food::Popcorn { done / 15 * 15 } else { 0 };
            look::Look { food: Some(food), step, lit: true, cooked, tick: if food == Food::Disc { 1 + tick as u32 } else { 0 }, ..look }
        }
        // Stopped where it was, in the dark.
        Doing::Held { food, left, all } => look::Look { food: Some(food), step: 20, cooked: (100 - left * 100 / all).clamp(0, 100) as u8 / 15 * 15, ..look },
        Doing::Done { food, at, .. } => {
            let steam = (0..STEAMS).contains(&(now - at));
            look::Look { food: Some(food), step: 20, lit: steam, steam, cooked: 100, tick: if steam { 1 + tick as u32 } else { 0 }, ..look }
        }
    }
}

/// How long till there may be something new to see, in ms.
fn waits(oven: &Oven, now: i64) -> u64 {
    let frame = 1000 / u64::from(look::FPS);
    match oven.doing {
        Doing::Cooking { .. } => frame,
        Doing::Done { at, .. } if (0..STEAMS).contains(&(now - at)) => frame,
        // Its blinking, or the next minute.
        _ => 100,
    }
}

fn minutes_today() -> i64 {
    let now = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    i64::from(now.wHour) * 60 + i64::from(now.wMinute)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_asked_for_a_time_in_any_of_the_ways_there_are() {
        assert_eq!(parse(""), Ok(Ask::Out));
        assert_eq!(parse(" away\n"), Ok(Ask::Away));
        for (words, secs) in [("90", 90), ("2:30", 150), ("5m", 300), ("0:05", 5), ("99:99", 6039)] {
            assert_eq!(parse(words), Ok(Ask::Cook(secs)), "{words}");
        }
        for words in ["0", "-5", "soup", "1:2", "1:xx", "m", "100000m", "99999999999999999999", "9223372036854775807m", "101:00", ":"] {
            assert!(parse(words).is_err(), "{words}");
        }
    }

    #[test]
    fn its_slot_is_after_everything_and_hidden_until_its_out() {
        let config = crate::config::parse("[[meter]]\nlabel = \"RAM\"\nexpr = \"1\"\nmax = 1\ngroup = \"x\"").unwrap();
        let with = among(&config).unwrap();
        let slot = with.meters.last().unwrap();
        assert_eq!((slot.label.as_str(), slot.set.as_deref(), slot.group.as_deref()), (NAME, Some(SET), Some("x")));
        assert_eq!(with.meters.len(), config.meters.len() + 1);
        // Nothing on the strip is no strip.
        assert!(among(&Config { meters: Vec::new(), ..config.clone() }).is_none());
        // One of the user's by its name keeps it.
        let config = crate::config::parse(&format!("[[meter]]\nlabel = \"{NAME}\"\nstyle = \"screen\"")).unwrap();
        assert!(among(&config).is_none());
    }

    #[test]
    fn it_draws_only_what_changes() {
        let mut oven = Oven::default();
        let at = |oven: &Oven, ms: i64| picture(oven, 1_800_000_000_000 + ms, 600);
        // 12:00 blinks, twice a second's worth of pictures and no more.
        assert_eq!(at(&oven, 0), at(&oven, 500));
        assert_ne!(at(&oven, 0), at(&oven, 700));
        oven.clock = true;
        assert_eq!(at(&oven, 0), at(&oven, 59_000), "a clock that's right has one a minute");
        oven.cook_any(60, 1_800_000_000_000);
        assert_ne!(at(&oven, 0), at(&oven, 90), "the plate turns");
    }

    #[test]
    fn what_came_out_is_a_picture_for_the_card() {
        for (food, _) in oven::FOODS {
            let rgb = look::plate(food, 48);
            assert!(crate::twatch::faces::png(&rgb, 48).is_ok_and(|png| png.starts_with(b"\x89PNG")), "{food:?}");
            assert!(rgb.iter().any(|c| *c > 100), "{food:?}: it's lit");
        }
    }

    #[test]
    fn every_plate_is_drawn_at_every_size_and_stays_in_its_window() {
        let mut kept = look::Kept::default();
        for (w, h) in [(57usize, 32usize), (82, 46), (171, 96), (30, 60), (24, 16), (8, 8), (300, 40)] {
            for (food, _) in oven::FOODS {
                for (lit, steam) in [(true, false), (true, true), (false, false)] {
                    let look = look::Look { display: "12:34".into(), food: Some(food), step: 7, lit, steam, cooked: 60, tick: 9 };
                    let mut px = vec![1; w * h * 4];
                    look::draw(&look, &mut kept, w, h, &mut px);
                    // Multiplied by its alpha: no color's brighter than that.
                    assert!(px.chunks(4).all(|p| p[..3].iter().all(|c| *c <= p[3])), "{food:?} at {w}x{h}");
                }
            }
        }
    }
}
