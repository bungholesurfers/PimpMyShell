//! Which version of PimpMyShell runs, where updates install themselves.
//!
//! The installer's folder (the base) holds a whole PimpMyShell, and only the installer ever writes its programs. A version that
//! came by itself is whole in a folder of its own beside them, `versions\0.1.14`, and `versions\state.txt` says which one runs.
//! Without that file, with one that makes no sense, or with one naming nothing newer than the base, the base runs: so whatever
//! happens in `versions`, there's a PimpMyShell that works.
//!
//! The supervisor (supervisor.rs) alone switches, between two runs of the daemon, and it's the base's, or that of a version that's
//! proven (handover.rs): code older than what it switches to. So the file has a format number, and each version's list of its files
//! (`package.rs`) says which it needs.
//!
//! A version just switched to is on trial. Any crash, or three starts without its ever having been well, and the one before runs
//! again, and this one is never switched to by itself again. It's well once it's been up a while, and proven, its trial over, once
//! somebody has been at the PC with it for a few minutes, and it has shown that it could be updated in its turn: one that couldn't
//! would be the last version its PC ever got. One that's proven is still gone back from if it keeps crashing.

use std::path::{Path, PathBuf};

use crate::version;

/// The file's format: a supervisor that doesn't know it runs the base, and none installed can learn another.
pub use crate::package::FORMAT;
/// The folder of versions in the base, and the file in it that says which runs.
pub const FOLDER: &str = "versions";
const STATE: &str = "state.txt";
/// The file beside it that tells the daemon what was gone back from, for it to say so, once.
pub const WENT_BACK: &str = "went-back.txt";
/// The file the installer leaves beside it, once it's put a version in the base: that one's to run, older than these or not.
const INSTALLED: &str = "installed.txt";
/// The installed supervisor's note about those of later versions (handover.rs).
pub const SUPERVISOR: &str = "supervisor.txt";
/// How often one on trial may be started without having been well.
const STARTS: u32 = 3;
/// How many looks for an update of one on trial may go wrong, with the internet there, before it says that it isn't working here: a
/// couple of days' worth (update.rs's RETRY).
pub const UNANSWERED: u32 = 10;
/// How many versions that were gone back from are remembered.
const REFUSED: usize = 8;
/// How many more times the file's read, a fifth of a second each, where it matters most, if it can't be (`state_in_time`).
const TRIES: u32 = 10;

/// How the version running is doing, while it's on trial.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Trial {
    /// How many times it's been started.
    pub starts: u32,
    /// It's been up long enough, once, to say that it works.
    pub well: bool,
    /// How many of its looks for an update went wrong, with the internet there.
    pub unanswered: u32,
}

/// What `state.txt` says. The versions in it are plain (`0.1.14`); `current` None is the base.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    pub current: Option<String>,
    /// What ran before it: what's gone back to.
    pub previous: Option<String>,
    /// Unpacked, checked and rehearsed: to be switched to when the time's right.
    pub ready: Option<String>,
    pub trial: Option<Trial>,
    /// Gone back from: not switched to by itself again.
    pub refused: Vec<String>,
    /// Didn't get through its rehearsal, once: it gets another.
    pub doubted: Option<String>,
    /// Gone back from, once, only as its looks for an update weren't answered: it gets another go (`another_go`).
    pub missed: Option<String>,
    /// The settings are still to be put back as they were before what was gone back from. Written with the going back, and taken out
    /// once it's done: so it's done, however the power goes.
    pub owed: bool,
    /// The settings' `config_version` as they were kept at the last switch: what `previous` can read, and what they're put back to.
    pub kept: Option<i64>,
}

/// Why a version was gone back from, for the log and for telling.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Why {
    /// It crashed.
    Crashed,
    /// It said itself that it isn't working here.
    SaidSo,
    /// It said so only as its looks for an update weren't answered.
    Unanswered,
    /// It was started time and again, and never got as far as being well.
    NeverWell,
    /// Its files aren't whole any more.
    NotWhole,
}

impl Why {
    /// For the log.
    pub fn english(self) -> &'static str {
        match self {
            Why::Crashed => "it crashed",
            Why::SaidSo => "it said it isn't working here",
            Why::Unanswered => "its looks for an update weren't answered",
            Why::NeverWell => "it never got going",
            Why::NotWhole => "its files aren't whole",
        }
    }
}

/// `text` if it's a version written the one way that names a folder: digits and dots, no `v`, no zeros in front.
fn plain(text: &str) -> Option<String> {
    let (a, b, c) = version::parse(text)?;
    let plain = format!("{a}.{b}.{c}");
    (plain == text).then_some(plain)
}

impl State {
    /// What the file's `text` says; None if it's of another format, or isn't one. Every installed supervisor reads it for as long as it's
    /// there, and writes it without what it doesn't know: so what's new in a later version goes in a file of its own, and these stay as
    /// they are.
    pub fn read(text: &str) -> Option<State> {
        let mut state = State::default();
        let mut format = None;
        for line in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
            let (key, value) = line.split_once('=')?;
            let value = value.trim();
            match key.trim() {
                "format" => format = Some(value.parse::<u32>().ok()?),
                "current" => state.current = Some(plain(value)?),
                "previous" => state.previous = Some(plain(value)?),
                "ready" => state.ready = Some(plain(value)?),
                "trial" => {
                    let [starts, how, unanswered] = value.split_whitespace().collect::<Vec<_>>()[..] else { return None };
                    let well = match how {
                        "new" => false,
                        "well" => true,
                        _ => return None,
                    };
                    state.trial = Some(Trial { starts: starts.parse().ok()?, well, unanswered: unanswered.parse().ok()? });
                }
                "refused" => state.refused = value.split_whitespace().map(plain).collect::<Option<_>>()?,
                "doubted" => state.doubted = Some(plain(value)?),
                "missed" => state.missed = Some(plain(value)?),
                "settings" => state.owed = (value == "owed").then_some(true)?,
                "kept" => state.kept = Some(value.parse().ok()?),
                // A later version's, which an installed supervisor may well be older than: it isn't to forget all the rest for it.
                _ => {}
            }
        }
        (format == Some(FORMAT)).then_some(state)
    }

    pub fn text(&self) -> String {
        let mut out = format!("# Which version of PimpMyShell runs. PimpMyShell writes this; without it, the installed one runs.\nformat = {FORMAT}\n");
        for (key, value) in [("current", &self.current), ("previous", &self.previous), ("ready", &self.ready), ("doubted", &self.doubted), ("missed", &self.missed)] {
            if let Some(v) = value {
                out += &format!("{key} = {v}\n");
            }
        }
        if let Some(t) = self.trial {
            out += &format!("trial = {} {} {}\n", t.starts, if t.well { "well" } else { "new" }, t.unanswered);
        }
        if self.owed {
            out += "settings = owed\n";
        }
        if let Some(v) = self.kept {
            out += &format!("kept = {v}\n");
        }
        if !self.refused.is_empty() {
            out += &format!("refused = {}\n", self.refused.join(" "));
        }
        out
    }

    /// Forgets what the base has overtaken: an installer that was run since brought it as far as these, or further.
    pub fn settle(&mut self, base: &str) {
        let overtaken = |v: &Option<String>| v.as_deref().is_some_and(|v| !version::newer(v, base));
        if overtaken(&self.current) {
            (self.current, self.trial) = (None, None);
        }
        if overtaken(&self.previous) {
            self.previous = None;
        }
        if overtaken(&self.ready) {
            self.ready = None;
        }
        if overtaken(&self.doubted) {
            self.doubted = None;
        }
        if overtaken(&self.missed) {
            self.missed = None;
        }
        if self.current.is_none() {
            (self.previous, self.trial, self.kept) = (None, None, None);
        }
        self.refused.retain(|v| version::newer(v, base));
        // What converted the settings is no newer than the base any more, which can read them as they are.
        self.owed &= !self.refused.is_empty() || self.missed.is_some();
    }

    /// An installer has put `base` there since: that one's to run, as it was asked for. Where what ran is newer, somebody went back by
    /// hand: it isn't switched to by itself again, and the settings go back too, if it had converted them.
    pub fn installed(&mut self, base: &str) {
        let over = self.current.take().filter(|v| version::newer(v, base));
        (self.previous, self.ready, self.trial) = (None, None, None);
        if let Some(over) = over {
            self.refuse(&over);
            self.owed = true;
        }
        self.settle(base);
    }

    /// `version` isn't to be switched to by itself: it didn't get through its rehearsal.
    pub fn refuse(&mut self, version: &str) {
        self.refused.retain(|r| r != version);
        self.refused.push(version.to_string());
        let over = self.refused.len().saturating_sub(REFUSED);
        self.refused.drain(..over);
    }

    /// Whether `version` may be got ready by itself, `running` being what runs.
    pub fn takes(&self, version: &str, running: &str) -> bool {
        plain(version).is_some() && version::newer(version, running) && !self.refused.iter().any(|r| r == version) && self.trial.is_none()
    }

    /// Switches to the version that's ready, if there's one and it's whole; which one. The one it takes over from is kept to go back
    /// to, so never while that's itself on trial.
    pub fn switch(&mut self, base: &str, whole: impl Fn(&str) -> bool) -> Option<String> {
        let running = self.current.clone().unwrap_or_else(|| base.to_string());
        if self.trial.is_some() {
            return None;
        }
        let ready = self.ready.take()?;
        if !self.takes(&ready, &running) || !whole(&ready) {
            return None;
        }
        self.previous = self.current.replace(ready.clone());
        self.trial = Some(Trial::default());
        Some(ready)
    }

    /// Goes back from the version that runs, on trial or not, to the one before it, if that can run, or to the base; which one was gone
    /// back from. `whole` as for `start`.
    pub fn back(&mut self, whole: impl Fn(&str, bool) -> bool) -> Option<String> {
        let from = self.current.take()?;
        self.current = self.previous.take().filter(|p| whole(p, false));
        self.trial = None;
        if self.current.is_none() {
            self.kept = None;
        }
        self.owed = true;
        if self.ready.as_ref() == Some(&from) {
            self.ready = None;
        }
        self.refuse(&from);
        Some(from)
    }

    /// The daemon's about to be started: which version, None for the base. Counts the start if it's on trial, and goes back first from
    /// one that isn't whole, or has had its starts: what was gone back from, and why, in the order it happened. `whole`: whether a
    /// version's files are there, all of them (true, on trial) or those nothing runs without.
    pub fn start(&mut self, whole: impl Fn(&str, bool) -> bool) -> Vec<(String, Why)> {
        let mut gone = Vec::new();
        while let Some(current) = self.current.clone() {
            let why = if !whole(&current, self.trial.is_some()) {
                Why::NotWhole
            } else if self.trial.is_some_and(|t| !t.well && t.starts >= STARTS) {
                Why::NeverWell
            } else {
                break;
            };
            gone.extend(self.back(&whole).map(|from| (from, why)));
        }
        if let Some(t) = &mut self.trial {
            t.starts += 1;
        }
        gone
    }

    /// The one running failed, on trial or saying so itself: goes back from it. None if it isn't on trial (it's proven: a crash of it is
    /// a crash like any other, until it's one of too many).
    pub fn failed(&mut self, whole: impl Fn(&str, bool) -> bool) -> Option<String> {
        self.trial?;
        self.back(whole)
    }

    /// Why the one on trial says that it isn't working here: only as its looks for an update weren't answered, or for something of its
    /// own.
    pub fn said_so(&self) -> Why {
        if self.trial.is_some_and(|t| t.unanswered >= UNANSWERED) { Why::Unanswered } else { Why::SaidSo }
    }

    /// `from` has just been gone back from, and only as its looks for an update weren't answered: whether it isn't refused for that. The
    /// network may have been why, or GitHub, and not the version. So the first time it may be got ready again, which takes the one before
    /// it having looked, and been answered; the next time it's refused like any other.
    pub fn another_go(&mut self, from: &str) -> bool {
        if self.missed.as_deref() == Some(from) {
            return false;
        }
        self.missed = Some(from.to_string());
        self.refused.retain(|r| r != from);
        true
    }

    /// The start under way was cut short by somebody, or by Windows ending the session: it doesn't count against one on trial.
    pub fn uncount(&mut self) -> bool {
        let Some(t) = self.trial.as_mut().filter(|t| !t.well && t.starts > 0) else { return false };
        t.starts -= 1;
        true
    }

    /// The folders of `there` that nothing here needs any more.
    pub fn unneeded(&self, there: &[String]) -> Vec<String> {
        let needed = |v: &String| [&self.current, &self.previous, &self.ready].into_iter().any(|n| n.as_ref() == Some(v));
        there.iter().filter(|v| plain(v).is_some() && !needed(v)).cloned().collect()
    }
}

/// Where this copy of PimpMyShell is: its base's folder, whichever version of it this process is.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub base: PathBuf,
}

impl Place {
    /// This process's.
    pub fn here() -> Option<Place> {
        std::env::current_exe().ok().and_then(|exe| exe.parent().map(Place::of))
    }

    /// The place of a program in `dir`: `dir` itself, or, in a version's folder, the base it's under.
    pub fn of(dir: &Path) -> Place {
        let version = dir.file_name().and_then(|n| n.to_str()).and_then(plain);
        let versions = dir.parent().filter(|p| p.file_name().is_some_and(|n| n.eq_ignore_ascii_case(FOLDER)));
        match (version, versions.and_then(Path::parent)) {
            (Some(_), Some(base)) if base.join("pmsd.exe").is_file() => Place { base: base.to_path_buf() },
            _ => Place { base: dir.to_path_buf() },
        }
    }

    /// The folder of `version`: the base's for None.
    pub fn folder(&self, version: Option<&str>) -> PathBuf {
        match version {
            Some(v) => self.base.join(FOLDER).join(v),
            None => self.base.clone(),
        }
    }

    /// `versions`, where the rest are.
    pub fn versions(&self) -> PathBuf {
        self.base.join(FOLDER)
    }

    /// What the file says; nothing, if there's none or it makes no sense. One that's there and can't be read now is an error, never
    /// nothing: it may well say something, which the next `save` would lose, and the versions it names would be taken for ones nothing
    /// needs.
    pub fn state(&self) -> Result<State, String> {
        Ok(text_of(&self.versions().join(STATE))?.and_then(|t| State::read(&t)).unwrap_or_default())
    }

    /// `state`, tried again for a few seconds: for whoever has to do without what it says otherwise.
    pub fn state_in_time(&self) -> Result<State, String> {
        let mut tries = 0;
        loop {
            match self.state() {
                Err(_) if tries < TRIES => tries += 1,
                done => return done,
            }
        }
    }

    /// `state`, which the file says, as the base sees it, which is version `base`: without what an installer has overtaken, or been asked
    /// for over.
    pub fn settled(&self, mut state: State, base: &str) -> State {
        if self.versions().join(INSTALLED).is_file() { state.installed(base) } else { state.settle(base) }
        state
    }

    /// `settled`'s been written down: the installer's file has done its work.
    pub fn settled_up(&self) {
        let _ = std::fs::remove_file(self.versions().join(INSTALLED));
    }

    /// Writes the file whole, on the disk before it takes the old one's place.
    pub fn save(&self, state: &State) -> Result<(), String> {
        std::fs::create_dir_all(self.versions()).map_err(|e| format!("{}: {e}", self.versions().display()))?;
        crate::config::write_whole(&self.versions().join(STATE), state.text())
    }

    /// Takes the notes away, and `versions`, if that leaves it empty.
    pub fn forget(&self) {
        for name in [STATE, WENT_BACK, INSTALLED, SUPERVISOR] {
            let _ = std::fs::remove_file(self.versions().join(name));
        }
        let _ = std::fs::remove_dir(self.versions());
    }

    /// The version folders there are.
    pub fn there(&self) -> Vec<String> {
        let dirs = std::fs::read_dir(self.versions()).into_iter().flatten().flatten();
        dirs.filter(|d| d.file_type().is_ok_and(|t| t.is_dir())).filter_map(|d| plain(d.file_name().to_str()?)).collect()
    }
}

/// What the file at `path` says: None if there's none, or it's no text at all. (One that something else has open is tried again for a
/// moment, as the settings are.)
pub(crate) fn text_of(path: &Path) -> Result<Option<String>, String> {
    crate::config::what_it_says(path).or_else(|e| Ok(String::from_utf8(std::fs::read(path).map_err(|_| e)?).ok()))
}

/// The pmsd.exe to start PimpMyShell with, now or at sign-in: always the installed folder's, which picks the version that runs.
pub fn pmsd() -> std::io::Result<PathBuf> {
    Ok(Place::of(std::env::current_exe()?.parent().unwrap_or(Path::new(""))).base.join("pmsd.exe"))
}

/// `program` of the version that runs, if that isn't this process's own: for the installed folder's settings and command line, which
/// shortcuts name, to hand over to.
pub fn in_place_of_ours(program: &str) -> Option<PathBuf> {
    let dir = std::env::current_exe().ok()?.parent()?.to_path_buf();
    let place = Place::of(&dir);
    if place.base != dir {
        return None;
    }
    let current = place.settled(place.state().ok()?, version::CURRENT).current.filter(|v| crate::unpack::runs(&place.folder(Some(v)), v))?;
    Some(place.folder(Some(&current)).join(program)).filter(|p| p.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: &str = "0.1.13";

    fn whole(_: &str) -> bool {
        true
    }

    /// The same, for a start.
    fn all(_: &str, _: bool) -> bool {
        true
    }

    /// One switched to from the base, on trial, its starts not begun.
    fn switched() -> State {
        let mut s = State { ready: Some("0.1.14".into()), ..State::default() };
        assert_eq!(s.switch(BASE, whole).as_deref(), Some("0.1.14"));
        s
    }

    #[test]
    fn the_file_reads_back_as_it_was_written() {
        let s = State {
            current: Some("0.1.14".into()),
            previous: Some("0.1.13".into()),
            ready: Some("0.2.0".into()),
            trial: Some(Trial { starts: 2, well: true, unanswered: 4 }),
            refused: vec!["0.1.15".into(), "0.1.16".into()],
            doubted: Some("0.1.17".into()),
            missed: Some("0.1.18".into()),
            owed: true,
            kept: Some(12),
        };
        assert_eq!(State::read(&s.text()), Some(s.clone()));
        assert_eq!(State::read(&s.text().replace('\n', "\r\n")), Some(s));
        assert_eq!(State::read(&State::default().text()), Some(State::default()));
    }

    #[test]
    fn a_file_that_makes_no_sense_is_none() {
        let good = switched().text();
        for bad in [
            String::new(),
            "\0".repeat(64),
            good.replace("format = 1", "format = 2"),
            good.replace("format = 1\n", ""),
            good.replace("0.1.14", "..\\..\\Windows"),
            good.replace("0.1.14", "v0.1.14"),
            good.replace("0.1.14", "0.01.14"),
            good.replace("trial = 0", "trial = many"),
            good.replace("trial = 0 new", "trial = 0"),
            good.replace("trial = 0 new", "trial = 0 fine"),
            format!("{good}settings = lost\n"),
            format!("{good}something else\n"),
        ] {
            assert_eq!(State::read(&bad), None, "{bad:?}");
        }
        // What a later version may add changes nothing of the rest.
        assert_eq!(State::read(&format!("{good}something = else\n")), State::read(&good));
        // Cut short anywhere, it's nothing, or a version it did name: never one it didn't.
        for end in 0..good.len() {
            if let Some(s) = State::read(&good[..end]) {
                assert!(s.current.is_none_or(|c| "0.1.14".starts_with(&c)), "{:?}", &good[..end]);
            }
        }
    }

    #[test]
    fn one_thats_ready_is_switched_to_once_and_is_on_trial() {
        let mut s = switched();
        assert_eq!((s.current.as_deref(), s.previous.as_deref(), s.trial), (Some("0.1.14"), None, Some(Trial::default())));
        // Another that's ready waits till this one's proven.
        s.ready = Some("0.1.15".into());
        assert_eq!(s.switch(BASE, whole), None);
        assert_eq!(s.ready.as_deref(), Some("0.1.15"));
        s.trial = None;
        assert_eq!(s.switch(BASE, whole).as_deref(), Some("0.1.15"));
        assert_eq!(s.previous.as_deref(), Some("0.1.14"));
    }

    #[test]
    fn nothing_older_refused_or_broken_is_switched_to() {
        for (ready, refused, is_whole) in [("0.1.13", "", true), ("0.1.12", "", true), ("0.1.14", "0.1.14", true), ("0.1.14", "", false)] {
            let mut s = State { ready: Some(ready.into()), refused: refused.split_whitespace().map(String::from).collect(), ..State::default() };
            assert_eq!(s.switch(BASE, |_| is_whole), None, "{ready} {refused:?} {is_whole}");
            assert_eq!((s.current, s.ready, s.trial), (None, None, None));
        }
    }

    #[test]
    fn a_crash_on_trial_goes_back_and_it_isnt_tried_again() {
        let mut s = switched();
        assert!(s.start(all).is_empty());
        assert_eq!(s.failed(all).as_deref(), Some("0.1.14"));
        assert_eq!((s.current.as_deref(), s.trial, s.owed), (None, None, true));
        assert!(!s.takes("0.1.14", BASE) && s.takes("0.1.15", BASE));
        // Proven, a crash is a crash like any other; one of too many, and it's gone back from all the same.
        let mut s = switched();
        s.trial = None;
        assert_eq!(s.failed(all), None);
        assert_eq!((s.current.as_deref(), s.owed), (Some("0.1.14"), false));
        assert_eq!(s.back(all).as_deref(), Some("0.1.14"));
        assert_eq!((s.current, s.owed, s.refused), (None, true, vec!["0.1.14".to_string()]));
    }

    #[test]
    fn one_that_was_only_never_answered_gets_one_more_go() {
        let unanswered = |s: &mut State| s.trial.iter_mut().for_each(|t| t.unanswered = UNANSWERED);
        let mut s = switched();
        s.trial.iter_mut().for_each(|t| t.unanswered = UNANSWERED - 1);
        assert_eq!(s.said_so(), Why::SaidSo);
        unanswered(&mut s);
        assert_eq!(s.said_so(), Why::Unanswered);
        assert_eq!(s.failed(all).as_deref(), Some("0.1.14"));
        assert!(s.another_go("0.1.14") && s.refused.is_empty() && s.takes("0.1.14", BASE));
        // The settings are owed all the same, till the base has overtaken it.
        s.settle(BASE);
        assert!(s.owed && s.missed.as_deref() == Some("0.1.14"));
        let mut overtaken = s.clone();
        overtaken.settle("0.1.14");
        assert_eq!(overtaken, State::default());
        // Again, however the power went in between, and it's refused.
        s = State::read(&s.text()).unwrap();
        s.ready = Some("0.1.14".into());
        assert_eq!(s.switch(BASE, whole).as_deref(), Some("0.1.14"));
        unanswered(&mut s);
        assert_eq!(s.failed(all).as_deref(), Some("0.1.14"));
        assert!(!s.another_go("0.1.14") && !s.takes("0.1.14", BASE) && s.takes("0.1.15", BASE));
        // One that crashes on its other go isn't spared for having been missed.
        let mut s = State { missed: Some("0.1.14".into()), ..switched() };
        assert_eq!(s.failed(all).as_deref(), Some("0.1.14"));
        assert!(!s.takes("0.1.14", BASE));
    }

    #[test]
    fn going_back_by_hand_is_taken_at_its_word() {
        let ran = || State { previous: Some("0.1.14".into()), current: Some("0.1.15".into()), ready: Some("0.1.16".into()), ..State::default() };
        // An older one was installed over it: it stays gone, and the settings are to be put back.
        let mut s = ran();
        s.installed(BASE);
        assert_eq!(s, State { refused: vec!["0.1.15".into()], owed: true, ..State::default() });
        // The same, or a newer one: nothing's against anything, and the settings are as that one has them.
        for base in ["0.1.15", "0.1.20"] {
            let mut s = State { owed: true, refused: vec!["0.1.15".into()], ..ran() };
            s.installed(base);
            assert_eq!(s, State::default(), "{base}");
        }
    }

    #[test]
    fn three_starts_without_being_well_and_its_gone_back_from() {
        let mut s = switched();
        for _ in 0..3 {
            assert!(s.start(all).is_empty());
        }
        // Cut short by somebody, a start doesn't count.
        assert!(s.uncount() && s.start(all).is_empty());
        assert_eq!(s.start(all), [("0.1.14".to_string(), Why::NeverWell)]);
        assert_eq!((s.current, s.trial), (None, None));
        // One that's been well may be started as often as anybody likes.
        let mut s = switched();
        s.trial = Some(Trial { starts: 1, well: true, ..Trial::default() });
        for _ in 0..20 {
            assert!(!s.uncount() && s.start(all).is_empty());
        }
    }

    #[test]
    fn one_whose_files_went_is_gone_back_from_as_far_as_it_takes() {
        let mut s = State { current: Some("0.1.15".into()), previous: Some("0.1.14".into()), ..State::default() };
        assert_eq!(s.start(|v, _| v == "0.1.14"), [("0.1.15".to_string(), Why::NotWhole)]);
        assert_eq!(s.current.as_deref(), Some("0.1.14"));
        // The one before is gone too: the base.
        let mut s = State { current: Some("0.1.15".into()), previous: Some("0.1.14".into()), ..State::default() };
        assert_eq!(s.start(|_, _| false), [("0.1.15".to_string(), Why::NotWhole)]);
        assert_eq!(s.current, None);
        // One that's only missing a helper: not while it's on trial, but proven, it runs on without.
        let mut s = switched();
        s.trial = None;
        assert!(s.start(|_, all| !all).is_empty());
        s.trial = Some(Trial::default());
        assert_eq!(s.start(|_, all| !all), [("0.1.14".to_string(), Why::NotWhole)]);
    }

    #[test]
    fn an_installer_run_since_overtakes_what_came_by_itself() {
        let mut s = State { previous: Some("0.1.14".into()), current: Some("0.1.15".into()), ready: Some("0.1.16".into()), trial: Some(Trial::default()), refused: vec!["0.1.12".into(), "0.1.17".into()], ..State::default() };
        let mut same = s.clone();
        same.settle("0.1.13");
        assert_eq!(same, State { refused: vec!["0.1.17".into()], ..s.clone() });
        s.settle("0.1.15");
        assert_eq!(s, State { ready: Some("0.1.16".into()), refused: vec!["0.1.17".into()], ..State::default() });
    }

    /// Whatever happens, in whatever order, what runs is whole, isn't older than the base, and isn't one that was refused.
    #[test]
    fn whatever_happens_there_is_one_that_works() {
        let mut seed = 1u32;
        let mut dice = |n: u32| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 16) % n
        };
        for _ in 0..2000 {
            let mut s = State::default();
            let broken = format!("0.1.{}", 14 + dice(6));
            let whole = |v: &str| v != broken;
            for _ in 0..40 {
                match dice(6) {
                    0 => {
                        let version = format!("0.1.{}", 12 + dice(8));
                        if s.takes(&version, s.current.as_deref().unwrap_or(BASE)) {
                            s.ready = Some(version);
                        }
                    }
                    1 => drop(s.switch(BASE, whole)),
                    2 => drop(if dice(2) == 0 { s.failed(|v, _| whole(v)) } else { s.back(|v, _| whole(v)) }),
                    3 => s.trial = None,
                    4 => s.trial.iter_mut().for_each(|t| t.well = true),
                    // The power went: what's in the file is all there is.
                    _ => s = State::read(&s.text()).unwrap(),
                }
                if dice(12) == 0 { s.installed(BASE) } else { s.settle(BASE) }
                s.start(|v, _| whole(v));
                if let Some(current) = &s.current {
                    assert!(whole(current) && version::newer(current, BASE) && !s.refused.contains(current), "{s:?}");
                }
                assert!(s.previous != s.current || s.current.is_none(), "{s:?}");
            }
        }
    }

    #[test]
    fn what_nothing_needs_can_go() {
        let s = State { current: Some("0.1.15".into()), previous: Some("0.1.14".into()), ready: Some("0.1.16".into()), ..State::default() };
        let there = ["0.1.12", "0.1.14", "0.1.15", "0.1.16", "0.1.17", "yours"].map(String::from);
        assert_eq!(s.unneeded(&there), ["0.1.12", "0.1.17"]);
    }

    #[test]
    fn a_versions_folder_knows_its_base() {
        let base = std::env::temp_dir().join(format!("pms-versions-{}", std::process::id()));
        let version = base.join(FOLDER).join("0.1.14");
        std::fs::create_dir_all(&version).unwrap();
        // Without a pmsd.exe above it, it's only a folder that happens to be called that.
        assert_eq!(Place::of(&version).base, version);
        std::fs::write(base.join("pmsd.exe"), "").unwrap();
        assert_eq!(Place::of(&version), Place { base: base.clone() });
        assert_eq!(Place::of(&base), Place { base: base.clone() });
        let place = Place::of(&version);
        assert_eq!((place.folder(Some("0.1.14")), place.folder(None)), (version.clone(), base.clone()));
        assert_eq!(place.state(), Ok(State::default()));
        let s = switched();
        place.save(&s).unwrap();
        assert_eq!((place.state(), place.there()), (Ok(s), vec!["0.1.14".to_string()]));
        // One that's there, but can't be read, isn't one that's not there; one that's no text makes no sense, and is none.
        use std::os::windows::fs::OpenOptionsExt;
        let held = std::fs::OpenOptions::new().read(true).share_mode(0).open(place.versions().join(STATE)).unwrap();
        assert!(place.state().is_err_and(|e| e.contains(STATE)));
        drop(held);
        std::fs::write(place.versions().join(STATE), [0xFF, 0xFE, 0x00]).unwrap();
        assert_eq!(place.state(), Ok(State::default()));
        std::fs::remove_file(place.versions().join(STATE)).unwrap();
        for dir in [&version, &place.versions()] {
            std::fs::remove_dir(dir).unwrap();
        }
        std::fs::remove_file(base.join("pmsd.exe")).unwrap();
        std::fs::remove_dir(&base).unwrap();
    }
}
