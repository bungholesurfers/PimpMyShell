//! The daemon's part in updates that install themselves (versions.rs): choosing the moment for one that's ready, saying how it goes
//! while this version's on trial, and what was gone back from. The switching itself is the supervisor's (supervisor.rs).
//!
//! The moment is when nobody would notice. Somebody's away once they've touched nothing for ten minutes, or a couple with the display
//! off or the session locked; but not while something asks Windows to keep the display on (a film, a call), fills the screen, or is
//! listened to (a TwaTV with its sound on), nor over Twaterama, the settings or a question. Signing in is one too: the supervisor
//! switches before the daemon's started at all.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use crate::log;
use crate::versions::{Place, State, UNANSWERED};

/// Whether a supervisor started this daemon: without one, ending to be started again as another version would only be ending.
pub static SUPERVISED: AtomicBool = AtomicBool::new(false);

/// How long nobody's touched anything, and how long with the display off or the session locked, for them to be away. (A build for
/// trying updates out, `--features trial`, is in more of a hurry with these.)
const AWAY: Duration = Duration::from_secs(if cfg!(feature = "trial") { 20 } else { 10 * 60 });
const AWAY_DARK: Duration = Duration::from_secs(2 * 60);
/// How long a version on trial has to have been up, and working, to be well.
const WELL: Duration = Duration::from_secs(if cfg!(feature = "trial") { 30 } else { 10 * 60 });
/// And before it's proven, for how long somebody has to have been there with it: what goes wrong when things are clicked, watched and
/// told of doesn't go wrong with nobody about. A PC that nobody touches will do with a day.
const SEEN: Duration = Duration::from_secs(if cfg!(feature = "trial") { 0 } else { 5 * 60 });
const UNSEEN: Duration = Duration::from_secs(24 * 3600);
/// How often the moment's looked for.
const LOOK: Duration = Duration::from_secs(20);

/// What's going on at the PC, for telling whether it's the moment.
#[derive(Clone, Copy, Debug, Default)]
pub struct Around {
    /// How long since anybody touched the keyboard or the mouse.
    pub idle: Duration,
    /// The display's off, or the session's locked.
    pub dark: bool,
    /// Something's asked Windows to keep the display on.
    pub display_wanted: bool,
    /// A window fills the screen the taskbar's on, or a game's being played.
    pub covered: bool,
    /// A TwaTV has its sound on.
    pub listening: bool,
    /// Something of ours is open: Twaterama, the settings, a question, a card.
    pub ours_open: bool,
}

/// Whether nobody would notice.
pub fn unnoticed(a: Around) -> bool {
    !a.listening && !a.ours_open && if a.dark { a.idle >= AWAY_DARK } else { a.idle >= AWAY && !a.display_wanted && !a.covered }
}

/// Whether something's asked Windows to keep the display on, as players do.
pub fn display_wanted() -> bool {
    use windows::Win32::System::Power::{CallNtPowerInformation, ES_DISPLAY_REQUIRED, SystemExecutionState};
    let mut state = 0u32;
    let asked = unsafe { CallNtPowerInformation(SystemExecutionState, None, 0, Some((&raw mut state).cast()), size_of::<u32>() as u32) };
    asked.is_ok() && state & ES_DISPLAY_REQUIRED.0 != 0
}

/// This version's trial, if it's on one.
pub struct Switching {
    place: Option<Place>,
    /// This version, as the file has it.
    version: String,
    on_trial: bool,
    well: bool,
    /// How long it's been working, without a break and with the PC awake.
    up: Duration,
    /// How long somebody's been there with it, working; and when these were last looked at.
    seen: Duration,
    looked: Instant,
    /// It's been well for long enough to be proven, but for the look for an update.
    only_to_answer: bool,
    /// What the file says couldn't be changed, and that's in the log.
    said: bool,
    next_look: Instant,
}

/// Whether `state`'s version on trial is this one, running from `dir`.
fn ours(place: &Place, state: &State) -> bool {
    let here = std::env::current_exe().ok().and_then(|e| e.parent().map(std::path::Path::to_path_buf));
    state.trial.is_some() && state.current.as_deref() == Some(crate::version::CURRENT) && here == Some(place.folder(state.current.as_deref()))
}

impl Switching {
    /// This run's, and what versions aren't needed any more go.
    pub fn this_run() -> Switching {
        let place = Place::here().filter(|_| SUPERVISED.load(Ordering::Relaxed));
        // (If it can't be read, it's as if it weren't on trial. If it was, it's never said to be well, and the supervisor goes back from it.)
        let state = place.as_ref().and_then(|p| p.state_in_time().map_err(|e| log(format!("versions: couldn't read whether this one's on trial: {e}"))).ok()).unwrap_or_default();
        let on_trial = place.as_ref().is_some_and(|p| ours(p, &state));
        if on_trial {
            log(format!("this version, {}, is on trial (start {})", crate::version::CURRENT, state.trial.map_or(0, |t| t.starts)));
        }
        let _ = BEGAN.set(Instant::now());
        Switching::of(place, crate::version::CURRENT, on_trial, state.trial.is_some_and(|t| t.well))
    }

    fn of(place: Option<Place>, version: &str, on_trial: bool, well: bool) -> Switching {
        let now = Instant::now();
        Switching { place, version: version.into(), on_trial, well, up: Duration::ZERO, seen: Duration::ZERO, looked: now, only_to_answer: false, said: false, next_look: now }
    }

    pub fn on_trial(&self) -> bool {
        self.on_trial
    }

    /// Changes what the file says of this version's trial; whether it says so now.
    fn note(&mut self, change: impl FnOnce(&mut State)) -> bool {
        let Some(place) = &self.place else { return false };
        let wrote = place.state().and_then(|mut state| {
            if state.trial.is_none() || state.current.as_ref() != Some(&self.version) {
                return Err("it doesn't say that this version's on trial".to_string());
            }
            change(&mut state);
            place.save(&state)
        });
        if let Err(e) = &wrote
            && !std::mem::replace(&mut self.said, true)
        {
            log(format!("versions: couldn't write how this one's doing: {e}"));
        }
        wrote.is_ok()
    }

    /// Once a second. `working`: the taskbar's ours as the settings have it, or it isn't for a reason that isn't this version's.
    /// `somebody`: somebody's at the PC. True the once that all it has still to do is look for an update, and be answered.
    pub fn look(&mut self, working: bool, somebody: bool) -> bool {
        // The PC may have slept between two looks: that's no time it worked for.
        let since = std::mem::replace(&mut self.looked, Instant::now()).elapsed().min(Duration::from_secs(5));
        if !self.on_trial || self.only_to_answer {
            return false;
        }
        if !working {
            self.up = Duration::ZERO;
            return false;
        }
        self.up += since;
        if somebody {
            self.seen += since;
        }
        if !self.well {
            // Till it's written down, the supervisor doesn't know: it would stop it.
            if self.up < WELL || !self.note(|s| s.trial.iter_mut().for_each(|t| t.well = true)) {
                return false;
            }
            self.well = true;
            log("this version is well; it has still to be used a while, to look for an update and be answered");
        }
        self.only_to_answer = self.seen >= SEEN || self.up >= UNSEEN;
        self.only_to_answer
    }

    /// Whether all it has still to do is look for an update, and be answered.
    pub fn only_to_answer(&self) -> bool {
        self.on_trial && self.only_to_answer
    }

    /// A look for an update was answered, as an update is (update.rs's `own`). True if that proves this version, and its trial is over.
    pub fn answered(&mut self) -> bool {
        if !self.only_to_answer() {
            if self.on_trial {
                self.note(|s| s.trial.iter_mut().for_each(|t| t.unanswered = 0));
            }
            return false;
        }
        if !self.note(|s| s.trial = None) {
            return false;
        }
        self.on_trial = false;
        log(format!("this version, {}, is proven", self.version));
        self.sweep();
        true
    }

    /// A look for an update by itself went wrong, though the internet's there. True if that's been so for too long, and it's to be gone
    /// back from: it would never get another.
    pub fn unanswered(&mut self) -> bool {
        let mut times = 0;
        if self.on_trial {
            self.note(|s| {
                if let Some(t) = &mut s.trial {
                    t.unanswered += 1;
                    times = t.unanswered;
                }
            });
        }
        times >= UNANSWERED
    }

    /// Takes away the versions nothing needs any more, and what trying one out left behind, in a thread of its own.
    pub fn sweep(&self) {
        if let Some(place) = self.place.clone() {
            let _ = std::thread::Builder::new().name("versions".into()).spawn(move || {
                crate::unpack::sweep(&place);
                if let Some(settings) = crate::config::running() {
                    crate::rehearsal::clear_left(settings);
                }
            });
        }
    }

    /// The version that's ready isn't to be switched to after all: the settings say not to by themselves any more. It's got again, the
    /// way they say, with the next look.
    pub fn never_mind(&self) {
        let Some(place) = &self.place else { return };
        let mut state = match place.state_in_time() {
            Ok(state) => state,
            Err(e) => return log(format!("versions: couldn't read whether one's ready, not to be switched to: {e}")),
        };
        if let Some(version) = state.ready.take() {
            log(format!("versions: {version} was ready, but isn't to install itself any more"));
            if let Err(e) = place.save(&state) {
                log(format!("versions: couldn't write that: {e}"));
            }
            self.sweep();
        }
    }

    /// Whether it's time to look again for the moment to switch to what's ready.
    pub fn time_to_look(&mut self) -> bool {
        let due = self.next_look <= Instant::now();
        if due {
            self.next_look = Instant::now() + LOOK;
        }
        due
    }
}

/// When this run of the daemon began.
static BEGAN: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();

/// The daemon's ending as it should, or Windows is ending the session: a start of a version on trial that was cut short so doesn't
/// count against it. (One that ends as soon as it's started, however well, isn't one that works.)
pub fn ended_well() {
    if BEGAN.get().is_none_or(|b| b.elapsed() < Duration::from_secs(60)) {
        return;
    }
    let Some(place) = Place::here().filter(|_| SUPERVISED.load(Ordering::Relaxed)) else { return };
    let Ok(mut state) = place.state() else { return };
    if ours(&place, &state) && state.uncount() {
        let _ = place.save(&state);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::unpack::tests::Base;
    use crate::versions::Trial;

    /// 9.9.9, on trial, in `base`; `up` so long already, `seen` for so much of it.
    fn on_trial(base: &Base, up: Duration, seen: Duration) -> Switching {
        base.0.save(&State { current: Some("9.9.9".into()), trial: Some(Trial { starts: 1, ..Trial::default() }), ..State::default() }).unwrap();
        let mut s = Switching::of(Some(base.0.clone()), "9.9.9", true, false);
        (s.up, s.seen) = (up, seen);
        s
    }

    #[test]
    fn its_well_once_its_been_up_and_proven_once_its_been_used_and_answered() {
        let base = Base::new("trial");
        let trial = || base.0.state().unwrap().trial;
        let mut s = on_trial(&base, Duration::ZERO, Duration::ZERO);
        // Not yet; and an answer proves nothing before its time.
        assert!(!s.look(true, true) && !s.answered() && trial().is_some_and(|t| !t.well));
        if cfg!(feature = "trial") {
            return;
        }
        // Up long enough, with nobody there.
        let mut s = on_trial(&base, WELL, Duration::ZERO);
        assert!(!s.look(true, false) && !s.answered());
        assert_eq!(trial(), Some(Trial { starts: 1, well: true, unanswered: 0 }));
        // Somebody's back.
        s.seen = SEEN;
        assert!(s.look(true, true) && !s.look(true, true) && s.only_to_answer());
        assert!(s.answered() && !s.answered() && !s.on_trial());
        assert_eq!(trial(), None);
        // The taskbar wasn't ours all along: from the start again.
        let mut s = on_trial(&base, WELL, SEEN);
        assert!(!s.look(false, true) && !s.look(true, true) && trial().is_some_and(|t| !t.well));
        // Nobody, for a day.
        assert!(on_trial(&base, UNSEEN, Duration::ZERO).look(true, false));
    }

    #[test]
    fn a_night_asleep_isnt_time_it_worked_for() {
        let base = Base::new("asleep");
        let mut s = on_trial(&base, Duration::from_secs(3), Duration::ZERO);
        // A PC that's been on for less than that has no such time to look back to.
        let Some(before) = Instant::now().checked_sub(WELL) else { return };
        s.looked = before;
        assert!(!s.look(true, true) && !s.well && base.0.state().unwrap().trial.is_some_and(|t| !t.well));
        assert_eq!((s.up, s.seen), (Duration::from_secs(8), Duration::from_secs(5)));
    }

    #[test]
    fn one_that_cant_look_for_updates_is_gone_back_from_in_the_end() {
        let base = Base::new("unanswered");
        let mut s = on_trial(&base, Duration::ZERO, Duration::ZERO);
        for _ in 1..UNANSWERED {
            // However often it's started in between.
            s = Switching::of(s.place, "9.9.9", true, true);
            assert!(!s.unanswered());
        }
        assert!(s.unanswered());
        // Proven, it's no longer a matter of that.
        s.on_trial = false;
        assert!(!s.unanswered());
    }

    #[test]
    fn being_well_is_written_down_before_its_so() {
        use std::os::windows::fs::OpenOptionsExt;
        let base = Base::new("unwritten");
        let mut s = on_trial(&base, WELL, SEEN);
        let held = std::fs::OpenOptions::new().read(true).share_mode(1).open(base.0.versions().join("state.txt")).unwrap();
        assert!(!s.look(true, true) && !s.well);
        drop(held);
        // Nor when the file can't even be read, which isn't that it says nothing: what it says stays.
        let held = std::fs::OpenOptions::new().read(true).share_mode(0).open(base.0.versions().join("state.txt")).unwrap();
        assert!(!s.look(true, true) && !s.well);
        drop(held);
        assert!(s.look(true, true) && s.well);
    }

    #[test]
    fn the_moment_is_when_nobody_would_notice() {
        let minutes = |n: u64| Duration::from_secs(n * 60);
        let away = Around { idle: minutes(11), ..Around::default() };
        assert!(unnoticed(away));
        assert!(!unnoticed(Around { idle: minutes(9), ..away }));
        // Still there, only sitting back.
        assert!(!unnoticed(Around { display_wanted: true, ..away }) && !unnoticed(Around { covered: true, ..away }));
        // The display's off, or it's locked: a couple of minutes will do, whatever was left on the screen.
        let dark = Around { idle: minutes(3), dark: true, covered: true, display_wanted: true, ..Around::default() };
        assert!(unnoticed(dark));
        assert!(!unnoticed(Around { idle: minutes(1), ..dark }));
        // Listened to, or in the middle of something of ours: never.
        for a in [away, dark] {
            assert!(!unnoticed(Around { listening: true, ..a }) && !unnoticed(Around { ours_open: true, ..a }));
        }
    }
}
