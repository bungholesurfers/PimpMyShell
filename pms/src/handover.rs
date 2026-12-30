//! Handing the daemon over to a later version's supervisor.
//!
//! No update that installs itself writes to the installed folder, so none replaces the supervisor that's there (supervisor.rs). But
//! every version has one, in its pmsd.exe. Once a version's proven, the installed supervisor starts that one, which looks after the
//! daemon from then on, switching and going back included: so what's wrong with a supervisor is mended by an update, as anything is.
//!
//! The installed one stays, and waits. If the later one can't start, crashes, or doesn't say in time that it has a daemon running, the
//! installed one looks after the daemon itself again, and that version's supervisor isn't used any more: the next version's may be. Nor
//! is it used once it's come to nothing a few times in a row, however well it said it was, or while it leaves undone what it should have
//! seen to: a version that's ready, settings to be put back.
//!
//! What's in this file is what no update mends, and so is what the two say to each other, which every version from the first that had it
//! has to go on understanding:
//!
//!   pmsd.exe --supervise EVENT VERSION SETTINGS [what pmsd was started with]
//!
//! EVENT is set by the later one once its daemon's started. VERSION is what's installed, and SETTINGS the newest `config_version` that
//! can read. It ends with 0 once the daemon has ended as it should, or with what Task Manager ends a program with; or with 75, to have
//! the installed one look again whose supervisor it's to be, which none does yet.
//!
//! An installed supervisor goes by more than that, and none of it can change while there's one about: what it reads of the versions
//! before it hands over (`state.txt`), and what it takes to see to the daemon by itself. The tests below have all of it.

use std::ffi::OsString;
use std::os::windows::io::AsRawHandle as _;
use std::time::Duration;

use windows::Win32::Foundation::{HANDLE, WAIT_OBJECT_0, WAIT_TIMEOUT};
use windows::Win32::System::JobObjects::AssignProcessToJobObject;
use windows::Win32::System::Threading::{CreateEventW, EVENT_MODIFY_STATE, OpenEventW, SetEvent, SetProcessShutdownParameters, WaitForMultipleObjects, WaitForSingleObject};
use windows_core::{HSTRING, Owned};

use crate::log;
use crate::supervisor::{AGAIN, ENDED, Up, awake, job, session_ending};
use crate::versions::{Place, SUPERVISOR, State};

/// What a later version's pmsd.exe is started with to supervise.
pub const SUPERVISE: &str = "--supervise";
/// How long it has to say that it's got a daemon running, in time the PC's awake: it may have a new version to look through first. And
/// how often that's looked at.
const SAYS_BY: Duration = Duration::from_secs(if cfg!(feature = "trial") { 15 } else { 3 * 60 });
const LOOK: Duration = Duration::from_secs(20);
/// How long it has to have looked after a daemon to have got anywhere: one that says it does and ends soon after, as if all were well, would
/// be believed at every start, with no PimpMyShell there to get the update that mends it.
const STAYS: Duration = if cfg!(feature = "trial") { Duration::from_millis(60) } else { Duration::from_secs(5 * 60) };
/// How often in a row it may be started without having got as far as that, whatever cut it short.
const TRIES: u32 = 3;
/// How often in a row it may be handed the same thing to see to.
const PASSES: u32 = 3;
/// How many versions newer than its own it may have gone back from: with more, it may well be what's wrong, and no update would get past it.
const BLAMES: usize = 1;
/// How long its daemon has to be gone after it.
const GOES: Duration = Duration::from_secs(30);

/// What's installed: its version, and the newest `config_version` it can read.
#[derive(Clone, Debug, PartialEq)]
pub struct Installed {
    pub version: String,
    pub reads: i64,
}

impl Installed {
    /// This version, where it's the installed one.
    pub fn this() -> Installed {
        Installed { version: crate::version::CURRENT.into(), reads: crate::config::CONFIG_VERSION }
    }
}

/// The installed supervisor's note about the later ones, which it alone reads and writes: `versions\supervisor.txt`.
#[derive(Clone, Debug, Default, PartialEq)]
struct Note {
    /// Started, and hasn't got anywhere (`STAYS`): which version's, and how many times in a row.
    trying: Option<(String, u32)>,
    /// What there was to see to when it was last handed over (`to_see_to`), and how many times in a row that's been the same.
    left: Option<(String, u32)>,
    /// The versions whose supervisors aren't used any more.
    refused: Vec<String>,
}

impl Note {
    /// What the file's `text` says; what makes no sense in it says nothing.
    fn read(text: &str) -> Note {
        let mut note = Note::default();
        for (key, value) in text.lines().filter_map(|l| l.split_once('=')) {
            let counted = || value.trim().split_once(' ').and_then(|(n, what)| Some((what.trim().to_string(), n.parse().ok()?)));
            match key.trim() {
                "trying" => note.trying = counted(),
                "left" => note.left = counted(),
                "refused" => note.refused = value.split_whitespace().map(str::to_string).collect(),
                _ => {}
            }
        }
        note
    }

    fn text(&self) -> String {
        let mut out = "# How the supervisors of versions that installed themselves do. PimpMyShell writes this.\n".to_string();
        for (key, value) in [("trying", &self.trying), ("left", &self.left)] {
            if let Some((what, n)) = value {
                out += &format!("{key} = {n} {what}\n");
            }
        }
        if !self.refused.is_empty() {
            out += &format!("refused = {}\n", self.refused.join(" "));
        }
        out
    }

    fn save(&self, place: &Place) -> Result<(), String> {
        crate::config::write_whole(&place.versions().join(SUPERVISOR), self.text())
    }

    fn refuse(&mut self, version: &str) {
        self.trying = None;
        self.refused.retain(|v| v != version);
        self.refused.push(version.to_string());
    }

    /// Whose supervisor is to look after the daemon now, as `state` has it: the one that runs, or while that's on trial, the one before
    /// it. None for the installed one's own, `base` being that version. `runs`: whether a version's files are there.
    fn whose(&mut self, state: &State, base: &str, runs: impl Fn(&str) -> bool) -> Option<String> {
        self.refused.retain(|v| crate::version::newer(v, base));
        let left = to_see_to(state);
        let passes = self.left.take().filter(|(was, _)| Some(was) == left.as_ref()).map_or(0, |(_, n)| n);
        self.left = left.map(|what| (what, passes.saturating_add(1)));
        let version = if state.trial.is_some() { state.previous.clone() } else { state.current.clone() };
        let tries = self.trying.take().filter(|(was, _)| Some(was) == version.as_ref()).map_or(0, |(_, n)| n);
        let blames = |v: &str| state.refused.iter().filter(|r| crate::version::newer(r, v)).count();
        let version = version.filter(|v| !self.refused.contains(v) && runs(v) && blames(v) <= BLAMES)?;
        if tries >= TRIES {
            log(format!("supervisor: {version}'s has been started {tries} times and never got going. It isn't used again"));
            self.refuse(&version);
            return None;
        }
        if passes >= PASSES {
            log(format!("supervisor: {version}'s has left this undone {PASSES} times: {}. So the installed one sees to it", self.left.as_ref().map_or("", |(what, _)| what)));
            return None;
        }
        self.trying = Some((version.clone(), tries + 1));
        Some(version)
    }
}

/// What there is in `state` that a supervisor sees to as it starts, or in a start or two.
fn to_see_to(state: &State) -> Option<String> {
    let mut what = Vec::new();
    what.extend(state.ready.as_ref().map(|v| format!("ready {v}")));
    what.extend(state.owed.then(|| "settings".to_string()));
    what.extend(state.current.as_ref().filter(|_| state.trial.is_some_and(|t| !t.well)).map(|v| format!("trial {v}")));
    (!what.is_empty()).then(|| what.join(", "))
}

/// What came of handing over.
#[derive(Debug, PartialEq)]
pub enum Came {
    /// There's none to hand over to, or it couldn't be: the installed one looks after the daemon.
    Not,
    /// It looked after the daemon until that ended as it should. There's nothing left to do.
    Done,
    /// It failed, and its daemon ended with it: the installed one goes on from there.
    Failed,
    /// It asks for another look at whose it's to be.
    Again,
}

/// Hands the daemon, to be started with `args`, over to a later version's supervisor, if there's one to be used; and waits for that to
/// end.
pub fn over(place: &Place, args: &[OsString]) -> Came {
    let read = place.state_in_time().and_then(|s| Ok((s, crate::versions::text_of(&place.versions().join(SUPERVISOR))?)));
    let (state, was) = match read {
        Ok((state, text)) => (place.settled(state, crate::version::CURRENT), Note::read(&text.unwrap_or_default())),
        Err(e) => {
            log(format!("supervisor: couldn't read whether there's a later one, so it's the installed one, this once: {e}"));
            return Came::Not;
        }
    };
    let mut note = was.clone();
    // (Whether the rest of its files are there is for it to say: how they're listed may be another way by then.)
    let version = note.whose(&state, crate::version::CURRENT, |v| place.folder(Some(v)).join("pmsd.exe").is_file());
    if note != was
        && let Err(e) = note.save(place)
    {
        // A start that can't be counted isn't one to make.
        log(format!("supervisor: couldn't write how a later one does: {e}"));
        return Came::Not;
    }
    let Some(version) = version else { return Came::Not };
    let name = format!(r"Local\PimpMyShellSupervising-{}-{}", std::process::id(), awake().as_nanos());
    let started = unsafe { CreateEventW(None, true, false, &HSTRING::from(&name)) }.map_err(|e| e.to_string()).and_then(|event| {
        let mut command = std::process::Command::new(place.folder(Some(&version)).join("pmsd.exe"));
        command.args(told_with(&name, &Installed::this())).args(args);
        Ok((unsafe { Owned::new(event) }, command.spawn().map_err(|e| e.to_string())?))
    });
    let (event, mut child) = match started {
        Ok(started) => started,
        // (That's one of its tries: what kept Windows from it may pass.)
        Err(e) => {
            log(format!("supervisor: {version}'s couldn't be started, so it's the installed one, this once: {e}"));
            return Came::Not;
        }
    };
    let process = HANDLE(child.as_raw_handle());
    // It ends with this one, and its daemon with it. What it starts is in jobs of its own.
    let job = job().map(|j| unsafe { Owned::new(j) });
    if let Some(job) = &job {
        let _ = unsafe { AssignProcessToJobObject(**job, process) };
    }
    // As the session ends, this ends after it.
    let _ = unsafe { SetProcessShutdownParameters(0x27E, 0) };
    let mut up = Up::new();
    let said = loop {
        let left = SAYS_BY.saturating_sub(up.look());
        if left.is_zero() {
            break false;
        }
        match unsafe { WaitForMultipleObjects(&[*event, process], false, left.min(LOOK).as_millis() as u32) } {
            WAIT_OBJECT_0 => break true,
            WAIT_TIMEOUT => {}
            // It ended.
            _ => break false,
        }
    };
    if said {
        log(format!("supervisor: {version}'s looks after PimpMyShell"));
        let mut up = Up::new();
        let stayed = loop {
            let left = STAYS.saturating_sub(up.look());
            if left.is_zero() {
                break true;
            }
            if unsafe { WaitForSingleObject(process, left.min(LOOK).as_millis().max(1) as u32) } != WAIT_TIMEOUT {
                break false;
            }
        };
        // (Nor is it its doing that the session's over.)
        if stayed || session_ending() {
            note.trying = None;
            if let Err(e) = note.save(place) {
                log(format!("supervisor: couldn't write that it does: {e}"));
            }
        }
    }
    // None if it's still there.
    let code = if said { child.wait().map(Some) } else { child.try_wait() }.unwrap_or_default().map(|s| s.code().map_or(0, |c| c as u32));
    match code {
        _ if session_ending() => return Came::Done,
        Some(AGAIN) if said => return Came::Again,
        Some(c) if said && (c == 0 || ENDED.contains(&c)) => return Came::Done,
        _ => {}
    }
    let why = match code {
        Some(code) => format!("ended with exit code 0x{code:08X}"),
        None => {
            let _ = child.kill();
            let _ = child.wait();
            "never said that it had a daemon running".into()
        }
    };
    log(format!("supervisor: {version}'s {why}. The installed one looks after PimpMyShell again, and that one isn't used any more"));
    note.refuse(&version);
    if let Err(e) = note.save(place) {
        log(format!("supervisor: couldn't write that: {e}"));
    }
    // Its daemon ends with it, if not always at once: and another started while that's still there would end by itself, as if it had been
    // asked to.
    let mut up = Up::new();
    while crate::daemon::running() && up.look() < GOES {
        std::thread::sleep(Duration::from_millis(100));
    }
    Came::Failed
}

/// What a later one's told, on its command line.
fn told_with(event: &str, installed: &Installed) -> [String; 4] {
    [SUPERVISE.into(), event.into(), installed.version.clone(), installed.reads.to_string()]
}

/// What this one's been told, by the installed one.
pub struct Told {
    pub installed: Installed,
    event: Owned<HANDLE>,
}

impl Told {
    /// Reads it from what's after `SUPERVISE`: that, and the rest. None if it makes no sense, or whoever said it is gone.
    pub fn of(args: &[OsString]) -> Option<(Told, &[OsString])> {
        let (told, rest) = args.split_at_checked(3)?;
        let (name, installed) = Told::reads(told)?;
        let event = unsafe { Owned::new(OpenEventW(EVENT_MODIFY_STATE, false, &HSTRING::from(name)).ok()?) };
        Some((Told { installed, event }, rest))
    }

    fn reads(told: &[OsString]) -> Option<(&str, Installed)> {
        let [name, version, reads] = told else { return None };
        let version = version.to_str().filter(|v| crate::version::parse(v).is_some())?;
        Some((name.to_str()?, Installed { version: version.into(), reads: reads.to_str()?.parse().ok()? }))
    }

    /// Says that the daemon's started.
    pub fn say(&self) {
        let _ = unsafe { SetEvent(*self.event) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::versions::Trial;

    fn state(current: Option<&str>, previous: Option<&str>) -> State {
        State { current: current.map(String::from), previous: previous.map(String::from), ..State::default() }
    }

    /// Versions that are out go by these: they can't be changed.
    #[test]
    fn what_the_two_say_to_each_other_stays_as_it_is() {
        let installed = Installed { version: "0.1.13".into(), reads: 2 };
        let told = told_with(r"Local\x", &installed);
        assert_eq!(told, ["--supervise", r"Local\x", "0.1.13", "2"]);
        let args = |a: &[&str]| a.iter().map(OsString::from).collect::<Vec<_>>();
        assert_eq!(Told::reads(&args(&[r"Local\x", "0.1.13", "2"])), Some((r"Local\x", installed)));
        assert!(Told::reads(&args(&["x", "that one", "2"])).is_none() && Told::reads(&args(&["x", "0.1.13", "two"])).is_none());
        // Nobody's waiting for it, or it isn't all there.
        assert!(Told::of(&args(&[r"Local\PimpMyShell-nobody-waits", "0.1.13", "2"])).is_none() && Told::of(&args(&["x", "0.1.13"])).is_none());
        // What it says is said, and the rest is what pmsd was started with.
        let name = format!(r"Local\PimpMyShellTest-{}", std::process::id());
        let event = unsafe { Owned::new(CreateEventW(None, true, false, &HSTRING::from(&name)).unwrap()) };
        let all = args(&[&name, "0.1.13", "2", "my pms.toml"]);
        let (told, rest) = Told::of(&all).unwrap();
        told.say();
        assert_eq!(rest, args(&["my pms.toml"]));
        assert_eq!(unsafe { WaitForMultipleObjects(&[*event], false, 0) }, WAIT_OBJECT_0);
    }

    /// Nor can the rest of what an installed supervisor goes by, whatever version's daemon it has to see to: what's new goes beside it.
    #[test]
    fn what_an_installed_supervisor_goes_by_stays_as_it_is() {
        use crate::{config, daemon, package, rehearsal, supervisor};
        assert_eq!((supervisor::ENDED, supervisor::AGAIN, supervisor::NOT_HERE, rehearsal::HERE), ([1, u32::MAX, 0x4001_0004], 75, 76, 61));
        let names = [daemon::INSTANCE_MUTEX, daemon::STOP_EVENT].map(|n| unsafe { n.to_string() }.unwrap());
        assert_eq!(names, [r"Local\PimpMyShellDaemon", r"Local\PimpMyShellDaemonStop"]);
        assert_eq!((supervisor::MUTEX, rehearsal::REHEARSE), (r"Local\PimpMyShellSupervisor", "--rehearse"));
        assert_eq!((package::FORMAT, package::LIST, package::MOST_FILES, package::MOST_BYTES), (1, "pms-package.json", 64, 256 << 20));
        assert_eq!((crate::versions::FOLDER, SUPERVISOR, crate::versions::WENT_BACK), ("versions", "supervisor.txt", "went-back.txt"));
        assert_eq!(config::before(std::path::Path::new("pms.toml"), 3), std::path::Path::new("before-update-3"));
        let all = "format = 1\ncurrent = 0.1.15\nprevious = 0.1.14\nready = 0.1.16\ndoubted = 0.1.17\nmissed = 0.1.18\ntrial = 2 well 1\nsettings = owed\nkept = 2\nrefused = 0.1.19 0.1.20\n";
        let said = State::read(all).unwrap();
        assert_eq!(said.text().split_once('\n').unwrap().1, all);
        assert_eq!((said.trial, said.owed, said.kept, said.refused.len()), (Some(Trial { starts: 2, well: true, unanswered: 1 }), true, Some(2), 2));
    }

    #[test]
    fn one_that_goes_back_from_every_new_version_isnt_used_for_the_next() {
        let one = |refused: &[&str]| State { refused: refused.iter().map(|v| v.to_string()).collect(), ..state(Some("0.1.14"), None) };
        let whose = |s: &State| Note::default().whose(s, "0.1.13", |_| true);
        assert!(whose(&one(&["0.1.15"])).is_some());
        assert!(whose(&one(&["0.1.15", "0.1.16"])).is_none());
        // Once the installed one's got past them, the newest is as good as any.
        assert!(whose(&State { current: Some("0.1.17".into()), ..one(&["0.1.15", "0.1.16"]) }).is_some());
    }

    #[test]
    fn the_note_reads_back_as_written_and_nonsense_says_nothing() {
        let note = Note { trying: Some(("0.1.14".into(), 2)), left: Some(("ready 0.1.15, settings".into(), 3)), refused: vec!["0.1.16".into(), "0.1.17".into()] };
        assert_eq!(Note::read(&note.text()), note);
        assert_eq!(Note::read(&Note::default().text()), Note::default());
        assert_eq!(Note::read("trying = \nleft\nrefused =\n\u{1}= 4 =\ntrying = many 0.1.14"), Note::default());
    }

    #[test]
    fn a_proven_versions_supervisor_is_used_and_the_one_before_its_while_its_on_trial() {
        let whose = |s: &State| Note::default().whose(s, "0.1.13", |_| true);
        assert_eq!(whose(&state(None, None)), None);
        assert_eq!(whose(&state(Some("0.1.15"), Some("0.1.14"))).as_deref(), Some("0.1.15"));
        let trial = Some(Trial::default());
        assert_eq!(whose(&State { trial, ..state(Some("0.1.15"), Some("0.1.14")) }).as_deref(), Some("0.1.14"));
        assert_eq!(whose(&State { trial, ..state(Some("0.1.14"), None) }), None);
        // Its files aren't there.
        assert_eq!(Note::default().whose(&state(Some("0.1.15"), None), "0.1.13", |_| false), None);
    }

    #[test]
    fn one_that_failed_isnt_used_again_but_the_next_is() {
        let mut note = Note::default();
        let one = state(Some("0.1.14"), None);
        assert!(note.whose(&one, "0.1.13", |_| true).is_some());
        note.refuse("0.1.14");
        assert_eq!((note.whose(&one, "0.1.13", |_| true), &note.trying), (None, &None));
        assert_eq!(note.whose(&state(Some("0.1.15"), Some("0.1.14")), "0.1.13", |_| true).as_deref(), Some("0.1.15"));
        // An installer's brought it as far as that: nothing of it is needed any more.
        assert_eq!((note.whose(&state(None, None), "0.1.15", |_| true), note), (None, Note::default()));
    }

    #[test]
    fn one_thats_cut_short_every_time_isnt_started_for_ever() {
        let (mut note, one) = (Note::default(), state(Some("0.1.14"), None));
        for n in 1..=TRIES {
            assert!(note.whose(&one, "0.1.13", |_| true).is_some());
            assert_eq!(note.trying, Some(("0.1.14".into(), n)));
        }
        assert_eq!(note.whose(&one, "0.1.13", |_| true), None);
        assert_eq!(note.refused, ["0.1.14"]);
        // Had it got going once in between, it would be from the start again.
        let mut note = Note { trying: Some(("0.1.14".into(), TRIES - 1)), ..Note::default() };
        assert!(note.whose(&one, "0.1.13", |_| true).is_some());
        note.trying = None;
        assert!(note.whose(&one, "0.1.13", |_| true).is_some());
        assert_eq!(note.trying, Some(("0.1.14".into(), 1)));
    }

    #[test]
    fn what_it_leaves_undone_the_installed_one_sees_to() {
        let mut note = Note::default();
        let ready = State { ready: Some("0.1.15".into()), ..state(Some("0.1.14"), None) };
        for _ in 0..PASSES {
            assert!(note.whose(&ready, "0.1.13", |_| true).is_some());
            note.trying = None;
        }
        assert_eq!(note.whose(&ready, "0.1.13", |_| true), None);
        assert_eq!(note.whose(&ready, "0.1.13", |_| true), None);
        // Once that's done, or there's something else to do, it's used again: it was never refused.
        assert!(note.whose(&state(Some("0.1.14"), None), "0.1.13", |_| true).is_some() && note.left.is_none() && note.refused.is_empty());
        // The settings owed, and a trial that gets nowhere, are such things too; one that's well isn't.
        let trial = |well| State { trial: Some(Trial { well, ..Trial::default() }), ..state(Some("0.1.15"), Some("0.1.14")) };
        assert_eq!(to_see_to(&State { owed: true, ..trial(false) }).as_deref(), Some("settings, trial 0.1.15"));
        assert_eq!(to_see_to(&trial(true)), None);
    }
}
