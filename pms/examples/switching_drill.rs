//! Updates that install themselves, killed at any moment: a stand-in PimpMyShell in a folder of its own, its supervisor, checks, unpacking
//! and rehearsal the real ones, its daemon only taking updates. It's started and killed after a random while, over and over, and what's
//! left has to start something whole, with the settings as they were.
//!
//!   cargo run --release -p pms --features trial --example switching_drill -- [seconds] [seed]
//!
//! Its parts run side by side, each a process and a folder of its own (a trial build's supervisors are one to a folder, not one to a PC).
//!
//!   ... --example switching_drill -- release FOLDER ZIP VERSION OUT
//!       writes in OUT what a release of VERSION has for updates, signed with the trial build's keys, for trying a real build
//!       (`--features trial`) with PMS_UPDATE_SOURCE=OUT: FOLDER is what's in ZIP, a portable zip named for VERSION.
//!
//! The same for a second update on top of the first, and for a version that crashes and is gone back from. Then the ways it may go wrong
//! that no kill makes: a version that says it doesn't work, one that never gets well, one that starts crashing once it's proven, one
//! Windows won't start, one that was never approved, one that was changed on the way, and an installer run over it. And the supervisors of
//! versions that came by themselves (handover.rs): ones that crash, end, never say that they've a daemon running or say so without one, or
//! leave undone what's theirs to do, and good ones that are crashed at any moment of an update.
//!
//! It touches nothing of an installed PimpMyShell's, but exit that first: it would share the PC with it.

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use ed25519_dalek::{Signer, SigningKey};
use sha2::{Digest, Sha256};

use pms::package::{self, File, Package};
use pms::versions::{Place, State, Trial};
use pms::{handover, signing, supervisor, unpack, update};

/// The version that comes, newer than any there'll be, and the one after it.
const NEXT: &str = "99.0.0";
const LATER: &str = "99.0.1";
/// The stand-in daemon's diary, in its base: a line for each start, and what it found.
const DIARY: &str = "diary.txt";
/// What the new versions are to do once they run, in their base: a line for each that isn't just well, its name and its part.
const PART: &str = "part.txt";
/// The later supervisors there have been, in the base: a line for each, its version and its process.
const WATCHED: &str = "watched.txt";

fn main() {
    let args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    let first = args.first().and_then(|a| a.to_str()).unwrap_or_default().to_string();
    let me = std::env::current_exe().unwrap();
    let name = me.file_name().unwrap().to_string_lossy().to_lowercase();
    match (name.as_str(), first.as_str()) {
        ("pmsd.exe", "--rehearse") => std::process::exit(pms::rehearsal::play(args.get(1).map(Path::new))),
        ("pmsd.exe", "--worker") => daemon(Path::new(&args[1])),
        ("pmsd.exe", handover::SUPERVISE) => later(&args[1..]),
        ("pmsd.exe", _) => supervisor::run(&args),
        ("pms-gui.exe", "--rehearse") => pms::rehearsal::if_asked(),
        ("pms-gui.exe", _) => {}
        // A look for updates by one on trial, which checks its own release as well: what it found, for the drill to read.
        (_, "own") => println!("{:?}", update::check(update::Ask { automatic: true, own: true, ..update::Ask::default() }, Path::new("none"), &|_, _| {})),
        (_, "release") => {
            let arg = |i: usize| args[i].to_str().unwrap();
            let sums = |path: &Path| std::fs::read(path).map(|b| (b.len() as u64, sha(&b))).unwrap();
            let files = std::fs::read_dir(arg(1)).unwrap().map(|f| f.unwrap()).map(|f| (f.file_name().to_string_lossy().to_string(), sums(&f.path())));
            let files = files.map(|(name, (size, sha256))| File { name, size, sha256 }).collect();
            let (size, sha256) = sums(Path::new(arg(2)));
            sign(&Package { version: arg(3).into(), format: package::FORMAT, zip: package::zip_name(arg(3)), size, sha256, files }, Path::new(arg(4)));
            std::fs::copy(arg(2), Path::new(arg(4)).join(package::zip_name(arg(3)))).unwrap();
        }
        _ => {
            let number = |i: usize| args.get(i).and_then(|a| a.to_str()?.parse::<u64>().ok());
            let (seconds, seed) = (number(0).unwrap_or(40), number(1).unwrap_or(1));
            match args.get(2).and_then(|a| a.to_str()) {
                Some(part) => drill(part, seconds, seed),
                None => {
                    let parts = PARTS.map(|part| (part, Command::new(&me).args([&seconds.to_string(), &seed.to_string(), part]).spawn().unwrap()));
                    let wrong: Vec<&str> = parts.into_iter().filter_map(|(part, mut child)| (!child.wait().unwrap().success()).then_some(part)).collect();
                    assert!(wrong.is_empty(), "not as it should be: {wrong:?}");
                    println!("all as it should be");
                }
            }
        }
    }
}

/// The drill's parts: killed at the first update, at a second on top of it, and at one that crashes; what goes wrong by itself, and the
/// one that takes longest of that; and the later supervisors.
const PARTS: [&str; 6] = ["first", "second", "crashing", "wrong", "never-well", "supervisors"];

/// Adds a line to the file at `path`.
fn add(path: &Path, line: &str) {
    use std::io::Write;
    let mut file = std::fs::OpenOptions::new().create(true).append(true).open(path).unwrap();
    file.write_all(format!("{line}\n").as_bytes()).unwrap();
}

/// The supervisor of a version that came by itself: the real one, unless it's to do otherwise.
fn later(args: &[std::ffi::OsString]) {
    let me = std::env::current_exe().unwrap();
    let dir = me.parent().unwrap();
    let (base, version) = (Place::of(dir).base, dir.file_name().unwrap().to_string_lossy().to_string());
    add(&base.join(WATCHED), &format!("{version} {}", std::process::id()));
    let parts = std::fs::read_to_string(base.join(PART)).unwrap_or_default();
    match parts.lines().find_map(|l| l.strip_prefix(&format!("{version} supervisor "))) {
        Some("crashes") => std::process::abort(),
        Some("ends") => {}
        // It says all's well, and has nothing running.
        Some("only says so") => handover::Told::of(args).unwrap().0.say(),
        // The first time, it has the installed one look again.
        Some("asks again") if std::fs::read_to_string(base.join(WATCHED)).unwrap().lines().count() == 1 => {
            handover::Told::of(args).unwrap().0.say();
            std::thread::sleep(Duration::from_millis(200));
            std::process::exit(supervisor::AGAIN as i32);
        }
        Some("says nothing") => std::thread::sleep(Duration::from_secs(600)),
        // It has the daemon running, and that's all it ever sees to.
        Some("leaves it") => {
            let (told, rest) = handover::Told::of(args).unwrap();
            let mut daemon = Command::new(&me).arg("--worker").args(rest).spawn().unwrap();
            told.say();
            daemon.wait().unwrap();
        }
        _ => supervisor::run_for_the_installed(args),
    }
}

/// The stand-in daemon.
fn daemon(settings: &Path) {
    let dir = std::env::current_exe().unwrap().parent().unwrap().to_path_buf();
    let place = Place::of(&dir);
    let version = (dir != place.base).then(|| dir.file_name().unwrap().to_string_lossy().to_string());
    let whole = version.as_deref().is_none_or(|v| unpack::whole_through(&dir, v).is_ok());
    let say = |what: String| add(&place.base.join(DIARY), &what);
    say(format!("started {} {} settings {}", version.as_deref().unwrap_or("base"), if whole { "whole" } else { "BROKEN" }, if pms::config::updates_itself(settings) { "fine" } else { "BROKEN" }));
    let look = || {
        let ask = update::Ask { install: true, automatic: true, force: false, latest: false, itself: true, own: false };
        match update::check(ask, settings, &|_, _| {}) {
            Ok(update::Status::InPlace { version }) => {
                say(format!("ready {version}"));
                std::process::exit(supervisor::AGAIN as i32);
            }
            other => say(format!("not {other:?}")),
        }
        unpack::sweep(&place);
        std::process::exit(0);
    };
    let Some(version) = version else { return look() };
    // The new one: it converts the settings, as a new version may, and then does its part.
    let text = std::fs::read_to_string(settings).unwrap();
    let (from, to) = if version == NEXT { (2, 3) } else { (3, 4) };
    pms::config::write_whole(settings, text.replace(&format!("config_version = {from}"), &format!("config_version = {to}"))).unwrap();
    let parts = std::fs::read_to_string(place.base.join(PART)).unwrap_or_default();
    let part = parts.lines().find_map(|l| l.strip_prefix(&version)).unwrap_or_default().trim();
    let on_trial = place.state().unwrap().trial.is_some();
    match part {
        "crash" => std::process::abort(),
        "crash later" if !on_trial => std::process::abort(),
        "ended at once" => std::process::exit(1),
        "says so" => std::process::exit(supervisor::NOT_HERE as i32),
        "never well" => std::thread::sleep(Duration::from_secs(600)),
        _ if on_trial => {
            let mut state = place.state().unwrap();
            state.trial = None;
            place.save(&state).unwrap();
            say(format!("proven {version}"));
            // One that's to crash later is started again for it; and so is one that has another to take.
            let more = std::fs::read_to_string(PathBuf::from(std::env::var_os("PMS_UPDATE_SOURCE").unwrap()).join("stable.txt")).unwrap();
            if part == "crash later" || more.trim() != format!("v{version}") {
                std::process::exit(supervisor::AGAIN as i32);
            }
        }
        _ => {
            // Long enough for whoever looks after it to have got somewhere.
            std::thread::sleep(Duration::from_millis(150));
            let stable = std::fs::read_to_string(PathBuf::from(std::env::var_os("PMS_UPDATE_SOURCE").unwrap()).join("stable.txt")).unwrap();
            if stable.trim() != format!("v{version}") {
                look();
            }
        }
    }
}

struct Stand {
    dir: PathBuf,
    base: PathBuf,
    release: PathBuf,
    settings: PathBuf,
    program: Vec<u8>,
}

fn sha(bytes: &[u8]) -> String {
    signing::hex(&Sha256::digest(bytes))
}

/// Writes in `out` what a release of the version `p` lists has for updates, but its zip: the list, both signatures, the installer's
/// manifest an update starts with, and the stable tag.
fn sign(p: &Package, out: &Path) {
    let (release, approval) = (SigningKey::from_bytes(&[1; 32]), SigningKey::from_bytes(&[2; 32]));
    let sign = |k: &SigningKey, bytes: &[u8]| signing::hex(&k.sign(bytes).to_bytes());
    let list = package::text(p);
    let manifest = signing::manifest_json(&signing::Manifest { version: p.version.clone(), installer: signing::installer_name(&p.version), size: 1, sha256: sha(b"x") });
    let put = |name: &str, bytes: &[u8]| std::fs::write(out.join(name), bytes).unwrap();
    put(package::LIST, list.as_bytes());
    put(package::SIGNATURE, sign(&release, list.as_bytes()).as_bytes());
    put(package::approval_file(&p.version).rsplit('/').next().unwrap(), sign(&approval, &package::approving(list.as_bytes())).as_bytes());
    put(signing::MANIFEST, manifest.as_bytes());
    put(signing::SIGNATURE, sign(&release, manifest.as_bytes()).as_bytes());
    put("stable.txt", format!("v{}\n", p.version).as_bytes());
}

impl Stand {
    fn new() -> Stand {
        let dir = std::env::temp_dir().join(format!("pms-switching-drill-{}", std::process::id()));
        let (base, release) = (dir.join("base"), dir.join("release"));
        for d in [&base, &release, &dir.join("temp")] {
            std::fs::create_dir_all(d).unwrap();
        }
        let program = std::fs::read(std::env::current_exe().unwrap()).unwrap();
        for exe in ["pmsd.exe", "pms-gui.exe"] {
            std::fs::write(base.join(exe), &program).unwrap();
        }
        let s = Stand { settings: dir.join("pms.toml"), dir, base, release, program };
        s.publish(NEXT, None, |_| {});
        s
    }

    /// Publishes a new version: its zip, with `odd` in place of its settings program if given, its list as `change` leaves it once
    /// it's all been worked out, both signatures, and the installer's manifest an update starts with.
    fn publish(&self, version: &str, odd: Option<&[u8]>, change: impl Fn(&mut Package)) {
        let files: [(&str, &[u8]); 3] = [("pmsd.exe", &self.program), ("pms-gui.exe", odd.unwrap_or(&self.program)), ("LICENSE.txt", b"yes")];
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for (name, bytes) in files {
            zip.start_file(name, zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated)).unwrap();
            std::io::Write::write_all(&mut zip, bytes).unwrap();
        }
        let zip = zip.finish().unwrap().into_inner();
        let mut p = Package {
            version: version.into(),
            format: package::FORMAT,
            zip: package::zip_name(version),
            size: zip.len() as u64,
            sha256: sha(&zip),
            files: files.iter().map(|(name, b)| File { name: name.to_string(), size: b.len() as u64, sha256: sha(b) }).collect(),
        };
        change(&mut p);
        std::fs::write(self.release.join(&p.zip), &zip).unwrap();
        sign(&p, &self.release);
    }

    fn place(&self) -> Place {
        Place { base: self.base.clone() }
    }

    /// As at the first install: no version but the base's, and the settings as they were. `part`: what's to be in the file of parts.
    fn afresh(&self, part: &str) {
        let versions = self.base.join("versions");
        let began = Instant::now();
        // (What's just been killed may hold a file a moment longer.)
        while versions.exists() && std::fs::remove_dir_all(&versions).is_err() {
            assert!(began.elapsed() < Duration::from_secs(20), "the versions wouldn't go");
            std::thread::sleep(Duration::from_millis(50));
        }
        std::fs::write(&self.settings, "config_version = 2\nupdate_check = true\nupdate_itself = true\n").unwrap();
        std::fs::write(self.base.join(PART), part).unwrap();
        for name in [DIARY, WATCHED] {
            let _ = std::fs::remove_file(self.base.join(name));
        }
    }

    fn start(&self) -> Child {
        let log = std::fs::OpenOptions::new().create(true).append(true).open(self.dir.join("log.txt")).unwrap();
        let temp = self.dir.join("temp");
        Command::new(self.base.join("pmsd.exe")).arg(&self.settings).env("PMS_UPDATE_SOURCE", &self.release).env("TEMP", &temp).env("TMP", &temp).stdin(Stdio::null()).stdout(Stdio::null()).stderr(log).spawn().unwrap()
    }

    fn log(&self) -> String {
        std::fs::read_to_string(self.dir.join("log.txt")).unwrap_or_default()
    }

    /// The settings' `config_version`.
    fn settings_are(&self) -> usize {
        std::fs::read_to_string(&self.settings).unwrap().lines().find_map(|l| l.strip_prefix("config_version = ")?.parse().ok()).unwrap()
    }

    fn diary(&self) -> Vec<String> {
        std::fs::read_to_string(self.base.join(DIARY)).unwrap_or_default().lines().map(str::to_string).collect()
    }

    /// The versions whose supervisors were handed the daemon, and their processes.
    fn watched(&self) -> Vec<(String, u32)> {
        let lines = std::fs::read_to_string(self.base.join(WATCHED)).unwrap_or_default();
        lines.lines().filter_map(|l| l.split_once(' ')).filter_map(|(v, pid)| Some((v.to_string(), pid.parse().ok()?))).collect()
    }

    /// Runs it to its end, undisturbed.
    fn through(&self) -> Vec<String> {
        self.to_its_end(self.start())
    }

    fn to_its_end(&self, mut child: Child) -> Vec<String> {
        let began = Instant::now();
        while child.try_wait().unwrap().is_none() {
            assert!(began.elapsed() < Duration::from_secs(200), "it never ended: {:?}", self.diary());
            std::thread::sleep(Duration::from_millis(20));
        }
        self.diary()
    }

    /// What has to be so however it was cut short.
    fn sound(&self, when: &str) {
        let state = self.base.join("versions").join("state.txt");
        if let Ok(text) = std::fs::read_to_string(&state) {
            assert!(State::read(&text).is_some(), "{when}: state.txt makes no sense: {text:?}");
        }
        assert!(std::fs::read(self.base.join("pmsd.exe")).unwrap() == self.program, "{when}: the installed one was written to");
        let settings = std::fs::read_to_string(&self.settings).unwrap();
        assert!(settings.contains("update_check = true") && settings.contains("config_version = "), "{when}: the settings are {settings:?}");
        assert!(!self.diary().iter().any(|l| l.contains("BROKEN")), "{when}: {:?}", self.diary());
    }
}

/// Numbers that look drawn from a hat, the same ones for the same seed.
struct Dice(u64);

impl Dice {
    fn below(&mut self, most: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % most.max(1)
    }
}

/// Starts it and kills it, over and over, for `seconds`. `begin` puts things as they are before what's
/// tried, and `arrived` says whether it has all happened, which it must once it's left alone, however it was cut short.
fn killed(s: &Stand, what: &str, seconds: u64, dice: &mut Dice, begin: &dyn Fn(), arrived: &dyn Fn(&State) -> bool) {
    let (mut kills, mut there, mut left) = (0, 0, std::collections::BTreeMap::<String, u32>::new());
    begin();
    // How long it takes undisturbed.
    let began = Instant::now();
    s.through();
    let whole = began.elapsed();
    assert!(arrived(&s.place().state().unwrap()), "{what}, undisturbed: {:?} {:?}", s.place().state().unwrap(), s.diary());
    begin();
    let until = Instant::now() + Duration::from_secs(seconds);
    while Instant::now() < until {
        let mut child = s.start();
        std::thread::sleep(Duration::from_millis(dice.below(whole.as_millis() as u64 * 11 / 10)));
        let ended = child.try_wait().unwrap().is_some();
        let _ = child.kill();
        child.wait().unwrap();
        kills += u32::from(!ended);
        // (What it started goes with it, by the jobs they're in; a moment for that.)
        std::thread::sleep(Duration::from_millis(60));
        s.sound(&format!("{what}, kill {kills}"));
        let (place, state) = (s.place(), s.place().state().unwrap());
        let how = match (&state.current, &state.ready) {
            _ if state.owed => "going back, the settings still to do".into(),
            (Some(v), _) if state.trial.is_some() => format!("{v} on trial"),
            (at, Some(ready)) => format!("{}, {ready} ready", at.as_deref().unwrap_or("base")),
            (at, None) => format!("{}, {} folders", at.as_deref().unwrap_or("base"), place.there().len()),
        };
        *left.entry(how).or_default() += 1;
        // Every few, and whenever it's got there: undisturbed, it has to get there from whatever's left; then afresh.
        if ended || dice.below(4) == 0 {
            s.through();
            s.sound(&format!("{what}, on from kill {kills}"));
            let end = s.place().state().unwrap();
            // Killed three times in its first starts, a version can have been given up on, which is as it should be.
            assert!(!end.owed && (arrived(&end) || !end.refused.is_empty() && end.trial.is_none()), "{what}, after kill {kills}: {end:?} {:?}", s.diary());
            assert_eq!(s.settings_are(), 2 + [None, Some(NEXT), Some(LATER)].iter().position(|v| *v == end.current.as_deref()).unwrap(), "{what}, after kill {kills}: {end:?}");
            there += u32::from(arrived(&end));
            begin();
        }
    }
    println!("{what} ({} ms undisturbed): {kills} kills; it got there {there} times; what each left: {left:?}", whole.as_millis());
}

fn drill(which: &str, seconds: u64, seed: u64) {
    let s = Stand::new();
    s.afresh("");
    // The first is slower: Windows looks at each program it hasn't seen.
    s.through();
    s.afresh("");
    let diary = s.through();
    assert_eq!(diary, ["started base whole settings fine", &format!("ready {NEXT}"), &format!("started {NEXT} whole settings fine"), &format!("proven {NEXT}")]);
    s.sound("undisturbed");

    // Killed, over and over: at the first update; at a second one on top of it; and at one that crashes, as it's gone back from.
    let mut dice = Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let proven = |v: &'static str| move |s: &State| s.current.as_deref() == Some(v) && s.trial.is_none();
    let part = |version: &str, part: &str| format!("{version} {part}\n");
    // (What's there after the first is put back each time, rather than gone through again.)
    let versions = s.base.join("versions");
    let first: Vec<(PathBuf, Vec<u8>)> = std::fs::read_dir(versions.join(NEXT)).unwrap().map(|f| f.unwrap().path()).chain([versions.join("state.txt")]).map(|f| (f.clone(), std::fs::read(f).unwrap())).collect();
    let after_the_first = |parts: &str| {
        s.afresh(parts);
        std::fs::create_dir_all(versions.join(NEXT)).unwrap();
        for (path, bytes) in &first {
            std::fs::write(path, bytes).unwrap();
        }
        std::fs::write(&s.settings, "config_version = 3\nupdate_check = true\nupdate_itself = true\n").unwrap();
        assert!(proven(NEXT)(&s.place().state().unwrap()), "{:?}", s.place().state().unwrap());
    };
    if which == "first" {
        killed(&s, "an update", seconds, &mut dice, &|| s.afresh(""), &proven(NEXT));
    }
    if ["second", "crashing"].contains(&which) {
        s.publish(LATER, None, |_| {});
    }
    if which == "second" {
        killed(&s, "a second update", seconds, &mut dice, &|| after_the_first(""), &proven(LATER));
    }
    if which == "crashing" {
        killed(&s, "a second update that crashes", seconds, &mut dice, &|| after_the_first(&part(LATER, "crash")), &|s| proven(NEXT)(s) && s.refused == [LATER]);
    }
    if which == "supervisors" {
        later_ones(&s, seconds, &mut dice, &after_the_first);
    }
    s.publish(NEXT, None, |_| {});

    // What goes wrong by itself.
    let back = |how: &str, why: &str| {
        s.publish(NEXT, None, |_| {});
        s.afresh(&part(NEXT, how));
        let part = how;
        let diary = s.through();
        let state = s.place().state().unwrap();
        assert!(state.current.is_none() && state.trial.is_none() && state.refused == [NEXT], "{part}: {state:?} {diary:?}");
        assert!(diary.iter().any(|l| l.starts_with(&format!("started {NEXT}"))) && diary.iter().rev().any(|l| l.starts_with("started base")), "{part}: {diary:?}");
        assert_eq!(std::fs::read_to_string(&s.settings).unwrap(), "config_version = 2\nupdate_check = true\nupdate_itself = true\n", "{part}: the settings are as they were");
        assert!(s.log().contains(why), "{part}: the log doesn't say {why}");
        assert!(s.place().there().is_empty(), "{part}: its folder is gone");
        assert_eq!(std::fs::read_to_string(s.base.join("versions").join("went-back.txt")).unwrap(), format!("{NEXT} settings"), "{part}");
        println!("{part}: gone back from, with the settings as they were, and never taken again");
    };
    if which == "never-well" {
        back("never well", "it never got going");
    }
    if which == "wrong" {
        wrong(&s, &back);
    }
    // This drill's own folder, in the temporary one.
    std::fs::remove_dir_all(&s.dir).unwrap();
}

/// Ends the last of the later supervisors as a crash would; false if it had ended by itself.
fn crash_the_later(s: &Stand) -> bool {
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE, QueryFullProcessImageNameW, TerminateProcess};
    let Some((_, pid)) = s.watched().pop() else { return false };
    let Ok(process) = (unsafe { OpenProcess(PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }) else { return false };
    let process = unsafe { windows_core::Owned::new(process) };
    // The number may be another's by now: only one that runs from here.
    let (mut path, mut n) = ([0u16; 1024], 1024);
    let ours = unsafe { QueryFullProcessImageNameW(*process, PROCESS_NAME_WIN32, windows_core::PWSTR(path.as_mut_ptr()), &mut n) }.is_ok() && Path::new(&String::from_utf16_lossy(&path[..n as usize])).starts_with(&s.base);
    ours && unsafe { TerminateProcess(*process, 0xC000_0005) }.is_ok()
}

/// The supervisors of versions that came by themselves. `after_the_first`: puts things as they are with the first of them proven.
fn later_ones(s: &Stand, seconds: u64, dice: &mut Dice, after_the_first: &dyn Fn(&str)) {
    let runs = |v: &str| format!("started {v} whole settings fine");
    let who = || s.watched().into_iter().map(|(v, _)| v).collect::<Vec<_>>();
    let is = |v: &str| s.place().state().unwrap() == State { current: Some(v.into()), previous: s.place().state().unwrap().previous, kept: s.place().state().unwrap().kept, ..State::default() };
    let refused = || std::fs::read_to_string(s.base.join("versions").join("supervisor.txt")).unwrap_or_default().contains(&format!("refused = {NEXT}"));
    after_the_first("");
    assert_eq!(s.through(), [runs(NEXT)]);
    assert!(who() == [NEXT] && is(NEXT) && !refused(), "{:?}", s.watched());
    println!("a proven version's supervisor: looks after PimpMyShell");
    for (how, why) in [("crashes", "'s ended with exit code 0xC0000409"), ("ends", "'s ended with exit code 0x00000000"), ("says nothing", "'s never said that it had a daemon running")] {
        s.publish(NEXT, None, |_| {});
        after_the_first(&format!("{NEXT} supervisor {how}\n"));
        assert_eq!(s.through(), [runs(NEXT)], "{how}");
        assert_eq!(s.through(), [runs(NEXT), runs(NEXT)], "{how}, again");
        assert!(who() == [NEXT] && is(NEXT) && refused() && s.log().contains(why), "{how}: {:?} {:?}", s.watched(), s.place().state());
        // The next version comes all the same, and its own is used.
        s.publish(LATER, None, |_| {});
        s.through();
        assert!(who() == [NEXT] && is(LATER), "{how}: {:?} {:?}", s.watched(), s.place().state());
        s.through();
        assert!(who() == [NEXT, LATER] && is(LATER), "{how}: {:?}", s.watched());
        s.sound(how);
        println!("a supervisor that {how}: the installed one took over, that one wasn't used again, and the next version's was");
    }
    s.publish(NEXT, None, |_| {});
    after_the_first(&format!("{NEXT} supervisor only says so\n"));
    let times = (1..=8).find(|_| !s.through().is_empty());
    assert!(times == Some(4) && who() == [NEXT; 3] && is(NEXT) && refused(), "only says so: {times:?} {:?}", s.watched());
    println!("a supervisor that says all's well, with nothing running: the installed one took over at start 4");
    after_the_first(&format!("{NEXT} supervisor asks again\n"));
    assert_eq!(s.through(), [runs(NEXT)]);
    assert!(who() == [NEXT; 2] && is(NEXT) && !refused(), "asks again: {:?}", s.watched());
    // What a later version writes in the file besides, an older supervisor has nothing to say to.
    after_the_first("");
    let state = s.base.join("versions").join("state.txt");
    std::fs::write(&state, std::fs::read_to_string(&state).unwrap() + "something = new\n").unwrap();
    assert_eq!(s.through(), [runs(NEXT)]);
    assert!(who() == [NEXT] && is(NEXT), "{:?} {:?}", s.watched(), s.place().state());
    println!("a supervisor that asks for another look gets one, and a line that's new in state.txt changes nothing");
    // One that never switches to what's ready.
    s.publish(LATER, None, |_| {});
    after_the_first(&format!("{NEXT} supervisor leaves it\n"));
    let times = (1..=8).find(|_| {
        s.through();
        is(LATER)
    });
    assert!(times == Some(5) && who() == [NEXT; 4], "leaves it: {times:?} {:?} {:?}", s.watched(), s.place().state());
    println!("a supervisor that leaves an update waiting: the installed one switched to it, at start {}", times.unwrap());
    // Good ones, crashed at any moment of an update: the installed one goes on from there, without anybody's starting it again.
    after_the_first("");
    let began = Instant::now();
    s.through();
    let whole = began.elapsed();
    assert!(is(LATER) && who() == [NEXT], "{:?}", s.place().state());
    let until = Instant::now() + Duration::from_secs(seconds);
    let (mut all, mut crashed) = (0, 0);
    while Instant::now() < until {
        after_the_first("");
        let child = s.start();
        std::thread::sleep(Duration::from_millis(dice.below(whole.as_millis() as u64 * 11 / 10)));
        let hit = crash_the_later(s);
        let diary = s.to_its_end(child);
        s.sound(&format!("crash {crashed} of a supervisor"));
        assert!(is(LATER) && s.settings_are() == 4 && refused() == hit, "crash {crashed} of a supervisor ({hit}): {:?} {diary:?}", s.place().state());
        (all, crashed) = (all + 1, crashed + u32::from(hit));
    }
    assert!(crashed > 0);
    println!("a supervisor crashed in the middle of an update: {crashed} times in {all} updates, and each got there");
}

/// What goes wrong by itself, but the version that's never well. `back`: tries one that does so, and is gone back from with this in the
/// log.
fn wrong(s: &Stand, back: &dyn Fn(&str, &str)) {
    let proven = |v: &'static str| move |s: &State| s.current.as_deref() == Some(v) && s.trial.is_none();
    back("crash", "it crashed");
    back("says so", "isn't working here");
    // As an antivirus does.
    back("ended at once", "it crashed");
    // Proven, and then it crashes at every start.
    back("crash later", "3 times in");
    // One Windows won't start, once it's proven (an antivirus's doing, say): the installed one runs, that once, and holds nothing against it.
    s.afresh("");
    s.through();
    let theirs = s.base.join("versions").join(NEXT).join("pmsd.exe");
    std::fs::write(&theirs, vec![b'x'; s.program.len()]).unwrap();
    let _ = std::fs::remove_file(s.base.join(DIARY));
    let diary = s.through();
    assert!(diary[0].starts_with("started base") && diary.len() == 2, "won't start: {diary:?}");
    assert!(proven(NEXT)(&s.place().state().unwrap()) && s.place().state().unwrap().refused.is_empty(), "won't start: {:?}", s.place().state().unwrap());
    std::fs::write(&theirs, &s.program).unwrap();
    assert_eq!(s.through()[2..], [format!("started {NEXT} whole settings fine")], "and it runs again once it can");
    println!("one Windows won't start: the installed one ran instead, till it would");
    // An installer's been run over it, with an older version, or the same.
    std::fs::write(s.base.join("versions").join("installed.txt"), "").unwrap();
    let _ = std::fs::remove_file(s.base.join(DIARY));
    let diary = s.through();
    assert!(diary.iter().all(|l| !l.starts_with(&format!("started {NEXT}"))) && s.settings_are() == 2, "installed over: {diary:?}");
    assert_eq!(s.place().state().unwrap(), State { refused: vec![NEXT.into()], ..State::default() });
    println!("the installed one put there again by hand: it's what runs, with the settings as they were for it");
    // One that never gets as far as running.
    let never = |what: &str, why: &str, refused: bool| {
        s.afresh("");
        if refused {
            // It gets two goes.
            s.through();
            let state = s.place().state().unwrap();
            assert!(state.refused.is_empty() && state.doubted.as_deref() == Some(NEXT) && state.ready.is_none(), "{what}: {state:?}");
        }
        let diary = s.through();
        assert!(!diary.iter().any(|l| l.contains(NEXT) && l.starts_with("started")), "{what}: {diary:?}");
        let state = s.place().state().unwrap();
        assert!(state.current.is_none() && state.ready.is_none() && state.refused.contains(&NEXT.to_string()) == refused, "{what}: {state:?}");
        assert!(s.log().contains(why), "{what}: the log doesn't say {why}");
        assert!(s.place().there().is_empty(), "{what}: nothing of it is left");
        println!("{what}: never switched to");
    };
    s.publish(NEXT, Some(b"not a program"), |_| {});
    never("a program that won't start", "didn't get through its rehearsal again", true);
    s.publish(NEXT, None, |p| p.files[0].sha256 = "00".repeat(32));
    never("a file that isn't as its list says", "not as its list has it", false);
    s.publish(NEXT, None, |p| p.format += 1);
    never("a newer way of installing", "newer way of installing", false);
    s.publish(NEXT, None, |_| {});
    let approval = s.release.join(format!("v{NEXT}.sig"));
    std::fs::write(&approval, std::fs::read(s.release.join(package::SIGNATURE)).unwrap()).unwrap();
    never("approved by the release key alone", "not approved to install itself", false);
    std::fs::remove_file(&approval).unwrap();
    never("never approved", "no approval", false);
    // One that's been changed since it was rehearsed.
    s.publish(NEXT, None, |_| {});
    s.afresh("");
    let (zip, list) = (s.release.join(package::zip_name(NEXT)), std::fs::read(s.release.join(package::LIST)).unwrap());
    let dir = unpack::unpack(&zip, &list, &package::read(&list).unwrap(), &s.place()).unwrap();
    std::fs::write(dir.join("LICENSE.txt"), "yep").unwrap();
    s.place().save(&State { ready: Some(NEXT.into()), ..State::default() }).unwrap();
    let diary = s.through();
    assert!(diary[0].starts_with("started base") && !diary.iter().any(|l| l.contains("BROKEN")), "changed: {diary:?}");
    println!("changed once it was in place: not switched to until it was got again");
    // A count of starts that's used up.
    s.afresh("");
    unpack::unpack(&zip, &list, &package::read(&list).unwrap(), &s.place()).unwrap();
    s.place().save(&State { current: Some(NEXT.into()), trial: Some(Trial { starts: 3, ..Trial::default() }), ..State::default() }).unwrap();
    assert!(s.through()[0].starts_with("started base"));
    println!("started three times and never well: gone back from");
    // What one on trial has to show: that it finds its own release good.
    let current = pms::version::CURRENT;
    s.publish(current, None, |_| {});
    let own = || {
        let out = Command::new(std::env::current_exe().unwrap()).arg("own").env("PMS_UPDATE_SOURCE", &s.release).output().unwrap();
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    };
    assert_eq!(own(), format!("Ok(UpToDate {{ stable: {current:?} }})"));
    std::fs::write(s.release.join("stable.txt"), "v0.0.1\n").unwrap();
    assert!(own().contains("was taken back"), "{}", own());
    s.publish(current, None, |_| {});
    std::fs::remove_file(s.release.join(format!("v{current}.sig"))).unwrap();
    assert!(own().contains("couldn't check its own release"), "{}", own());
    println!("its own release: good as it is, and not once it's taken back, or isn't approved");
    s.sound("at the end");
}
