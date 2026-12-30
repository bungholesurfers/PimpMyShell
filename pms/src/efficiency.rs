//! Efficiency mode, Windows' EcoQoS, for PimpMyShell's own processes, as the settings say (`[efficiency]`): the slowest clock
//! speed that will do, and on a processor that has them (Intel's since its 12th generation, say), the efficient cores. Windows
//! 11 does this on mains power too; Windows 10 only on battery. None of what's put in it has to be quick, only on time, and
//! that it is with plenty to spare: a meter once a second, a TV's frame every 33 ms that takes well under one, a download.
//!
//! What's put in it, each unless the settings say not:
//!
//! - **The daemon**, as soon as it's read its settings, and again whenever they change.
//! - **The helpers**, each as it's started (pms-spawn sets it before the helper runs any of its own code): pms-fetch,
//!   Streamlink, and the PIMPBOX's games and demos being looked at.
//! - **Twatch TV's players**, as they're started, and again when the settings change; but not while Twaterama's open.
//! - **The PIMPBOX and its game**, by the console itself, which knows when its window's open: by default, while it's closed.
//!   A game you're playing is Windows' to decide, as it would be any other.
//!
//! Each asks too that the finer timers it, or something in it, might ask for are ignored, so that Windows doesn't wake the
//! processor more often for them; but for the players, where Windows' own media stack may want them.
//!
//! Apart from that, and whatever the settings say of it: while other programs want the PC (others.rs), what draws pictures, the players
//! and the studio, goes behind them, on the processors and on the graphics card (`behind`, `put`).

use std::sync::RwLock;

use pms_spawn::power;

use crate::config::{Config, Efficiency};

/// What's put in efficiency mode by a switch of its own.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Part {
    Daemon,
    Twatch,
    Helpers,
}

/// What the settings last said: for what starts helpers away from the settings.
static WANTED: RwLock<Option<Efficiency>> = RwLock::new(None);

/// Takes up what the settings say (net::follow does this, for whatever starts a helper).
pub fn follow(config: &Config) {
    if let Ok(mut w) = WANTED.write() {
        *w = Some(config.efficiency.clone().unwrap_or_default());
    }
}

fn wanted() -> Efficiency {
    WANTED.read().ok().and_then(|w| w.clone()).unwrap_or_default()
}

/// What `part` is started with (pms_spawn's `power`), as the settings last said.
pub fn flags(part: Part) -> u32 {
    flags_of(&wanted(), part)
}

/// The same, as these settings say.
pub fn flags_in(config: &Config, part: Part) -> u32 {
    flags_of(&config.efficiency.clone().unwrap_or_default(), part)
}

/// `power`, and behind everybody else's programs while they want the PC.
pub fn behind(power: u32) -> u32 {
    if crate::pressure::way() > crate::others::Way::Clear { power | power::BEHIND } else { power }
}

/// How the studio is just now: as the settings have the daemon, whose the TVs were; but not in efficiency mode while the Media Pimper's
/// `up`, which is somebody watching sixty frames a second. And behind others, if they want the PC.
pub fn studio(up: bool) -> u32 {
    behind(if up { power::WINDOWS } else { flags(Part::Daemon) })
}

/// Puts `child` as `power` has it, from now on, and in the same place in the line for the graphics card: whether that's been done too.
/// It can't be for a program that hasn't anything on a card yet, and is worth asking again.
pub fn put(child: &pms_spawn::Child, power: u32) -> bool {
    use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
    // Windows' own names for them: D3DKMT_SCHEDULINGPRIORITYCLASS_BELOW_NORMAL and _NORMAL.
    let class = if power & power::BEHIND != 0 { 1 } else { 2 };
    static ENTRY: std::sync::OnceLock<Option<usize>> = std::sync::OnceLock::new();
    // Looked for by name, so that a Windows without it is only one where the card's shared out as ever.
    let entry = ENTRY.get_or_init(|| unsafe {
        let gdi = LoadLibraryW(windows_core::w!("gdi32.dll")).ok()?;
        GetProcAddress(gdi, windows_core::s!("D3DKMTSetProcessSchedulingPriorityClass")).map(|entry| entry as usize)
    });
    child.set_power(power);
    entry.is_none_or(|entry| {
        let set = unsafe { std::mem::transmute::<usize, unsafe extern "system" fn(windows::Win32::Foundation::HANDLE, i32) -> i32>(entry) };
        unsafe { set(windows::Win32::Foundation::HANDLE(child.handle()), class) == 0 }
    })
}

fn flags_of(e: &Efficiency, part: Part) -> u32 {
    let (on, timers) = match part {
        Part::Daemon => (e.daemon, power::COARSE_TIMERS),
        Part::Helpers => (e.helpers, power::COARSE_TIMERS),
        // Windows' media stack may ask for finer timers, for a picture on time: those it gets.
        Part::Twatch => (e.twatch, 0),
    };
    if on { power::EFFICIENT | timers } else { power::WINDOWS }
}

/// When the PIMPBOX and its game are in efficiency mode: "closed" (while its window is), "always" or "never".
pub fn pimpbox() -> String {
    let how = wanted().pimpbox;
    if crate::config::PIMPBOX_EFFICIENT.contains(&how.as_str()) { how } else { Efficiency::default().pimpbox }
}

/// Puts the daemon (this process) as the settings say: said in the log when that changes.
pub fn own(config: &Config) {
    static SET: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(u32::MAX);
    follow(config);
    let want = flags(Part::Daemon);
    if SET.swap(want, std::sync::atomic::Ordering::Relaxed) != want {
        let took = pms_spawn::set_own_power(want);
        crate::log(match (want != power::WINDOWS, took) {
            (true, true) => "efficiency mode: on".to_string(),
            (false, true) => "efficiency mode: off, Windows decides".to_string(),
            (_, false) => format!("efficiency mode: Windows wouldn't have it: {}", std::io::Error::last_os_error()),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_is_efficient_until_the_settings_say_not_and_the_players_keep_their_timers() {
        let config = crate::config::parse("").unwrap();
        follow(&config);
        assert_eq!(flags(Part::Helpers), power::EFFICIENT | power::COARSE_TIMERS);
        assert_eq!(flags(Part::Daemon), power::EFFICIENT | power::COARSE_TIMERS);
        assert_eq!(flags(Part::Twatch), power::EFFICIENT);
        assert_eq!(pimpbox(), "closed");
        let config = crate::config::parse("[efficiency]\nhelpers = false\npimpbox = \"always\"\n").unwrap();
        follow(&config);
        assert_eq!(flags(Part::Helpers), power::WINDOWS);
        assert_eq!(flags(Part::Twatch), power::EFFICIENT);
        assert_eq!(pimpbox(), "always");
        follow(&crate::config::parse("").unwrap());
    }
}
