//! A version that would install itself is tried before it's switched to (versions.rs): each of its programs is started, on this PC, and
//! has to say that it's here. An antivirus that won't have one, Windows not letting it run, a file it needs that isn't there: that's
//! found while the version before it is still running, and nothing's been changed.
//!
//! It's the new version that does the trying, since it knows what it's made of: `pmsd.exe --rehearse [settings]` reads the settings as
//! it would, a copy of them, as reading them can convert them, then starts the rest. Each ends at once with `HERE`, a code nothing else
//! ends with.

use std::path::Path;
use std::time::{Duration, Instant};

/// What a program is started with to say it's here, and the exit code it says it with.
pub const REHEARSE: &str = "--rehearse";
pub const HERE: i32 = 61;
/// How long one program gets, an antivirus having its first look at it; and the whole of it.
const EACH: Duration = Duration::from_secs(40);
const ALL: Duration = Duration::from_secs(4 * 60);
/// The folder in the temporary one that the settings are copied into for it, with the number of the process that did.
const COPIES: &str = "pms-rehearsal-";
/// ROCK, in C++, isn't asked: it's started without being let go on, and ended. Windows has let it start.
const ONLY_STARTED: &str = crate::parts::ROCK;

/// For a program's main, first thing: ends it, if a rehearsal's all it was started for.
pub fn if_asked() {
    if std::env::args_os().nth(1).is_some_and(|a| a == REHEARSE) {
        std::process::exit(HERE);
    }
}

/// Starts `exe` with `args`, unseen, and waits for it no longer than `patience`: its exit code, None if it was ended for taking longer.
fn run(exe: &Path, args: &[&std::ffi::OsStr], patience: Duration) -> Result<Option<i32>, String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const CREATE_SUSPENDED: u32 = 0x0000_0004;
    let suspended = exe.file_name().is_some_and(|n| n == ONLY_STARTED);
    let quiet = std::process::Stdio::null;
    let started = pms_spawn::apart(|| {
        let flags = CREATE_NO_WINDOW | if suspended { CREATE_SUSPENDED } else { 0 };
        std::process::Command::new(exe).args(args).stdin(quiet()).stdout(quiet()).stderr(quiet()).creation_flags(flags).spawn()
    });
    let mut child = started.map_err(|e| e.to_string())?;
    let end = |child: &mut std::process::Child| {
        let _ = child.kill();
        let _ = child.wait();
    };
    if suspended {
        end(&mut child);
        return Ok(Some(HERE));
    }
    let began = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Ok(Some(status.code().unwrap_or(-1))),
            Ok(None) if began.elapsed() < patience => std::thread::sleep(Duration::from_millis(50)),
            Ok(None) => {
                end(&mut child);
                return Ok(None);
            }
            Err(e) => {
                end(&mut child);
                return Err(e.to_string());
            }
        }
    }
}

/// What came of one: nothing, if it said it's here.
fn said(name: &str, came: Result<Option<i32>, String>) -> Result<(), String> {
    match came {
        Ok(Some(HERE)) => Ok(()),
        Ok(Some(code)) => Err(format!("{name} ended with 0x{code:08X}")),
        Ok(None) => Err(format!("{name} didn't answer")),
        Err(e) => Err(format!("{name} couldn't be started: {e}")),
    }
}

/// Tries the version in `dir`, on a copy of the settings at `settings` if this version can read them itself: what they've wrong with
/// them isn't the new one's fault.
pub fn of(dir: &Path, settings: &Path) -> Result<(), String> {
    let copies = std::env::temp_dir().join(format!("{COPIES}{}", std::process::id()));
    let copy = copies.join(settings.file_name().unwrap_or_default());
    let readable = crate::config::load(settings).is_ok() && crate::config::copy_to_try(settings, &copies).is_ok();
    let args: Vec<&std::ffi::OsStr> = [REHEARSE.as_ref()].into_iter().chain(readable.then_some(copy.as_os_str())).collect();
    let came = said("pmsd.exe", run(&dir.join("pmsd.exe"), &args, ALL));
    crate::config::forget_copy(settings, &copies);
    came
}

/// Takes away the copies of the settings at `settings` that a rehearsal cut short left behind.
pub fn clear_left(settings: &Path) {
    clear_left_in(&std::env::temp_dir(), settings);
}

fn clear_left_in(temp: &Path, settings: &Path) {
    for d in std::fs::read_dir(temp).into_iter().flatten().flatten() {
        let name = d.file_name();
        let Some(pid) = name.to_str().and_then(|n| n.strip_prefix(COPIES)).and_then(|p| p.parse::<u32>().ok()) else { continue };
        // (A folder, not a link to one; named just as `of` names them; and by a process that's gone.)
        if name.to_str() == Some(format!("{COPIES}{pid}").as_str()) && d.file_type().is_ok_and(|t| t.is_dir()) && gone(pid) {
            crate::config::forget_copy(settings, &d.path());
        }
    }
}

/// Whether there's no process `pid`: one that can't be asked about is there.
fn gone(pid: u32) -> bool {
    use windows::Win32::Foundation::{CloseHandle, ERROR_INVALID_PARAMETER};
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
    match unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) } {
        Ok(process) => {
            let _ = unsafe { CloseHandle(process) };
            false
        }
        Err(e) => e.code() == ERROR_INVALID_PARAMETER.to_hresult(),
    }
}

/// The new version's side of it, `pmsd.exe --rehearse [settings]`: the exit code to end with. What's wrong goes in the log.
pub fn play(settings: Option<&Path>) -> i32 {
    let tried = (|| {
        if let Some(settings) = settings {
            crate::config::load(settings).map_err(|e| format!("the settings: {e}"))?;
        }
        let dir = std::env::current_exe().map_err(|e| e.to_string())?.parent().ok_or("no folder")?.to_path_buf();
        let list = std::fs::read(dir.join(crate::package::LIST)).map_err(|e| format!("{}: {e}", crate::package::LIST))?;
        for f in crate::package::read(&list)?.files.iter().filter(|f| f.name.ends_with(".exe") && f.name != "pmsd.exe") {
            said(&f.name, run(&dir.join(&f.name), &[REHEARSE.as_ref()], EACH))?;
        }
        Ok::<_, String>(())
    })();
    match tried {
        Ok(()) => HERE,
        Err(e) => {
            crate::log(format!("rehearsal of {}: {e}", crate::version::CURRENT));
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_program_that_says_its_here_will_do() {
        let system = std::path::PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join("System32");
        let cmd = |args: &[&str], patience| run(&system.join("cmd.exe"), &args.iter().map(std::ffi::OsStr::new).collect::<Vec<_>>(), patience);
        let long = Duration::from_secs(20);
        assert_eq!(said("x", cmd(&["/c", "exit 61"], long)), Ok(()));
        assert!(said("x", cmd(&["/c", "exit 0"], long)).is_err_and(|e| e.contains("0x00000000")));
        assert!(said("x", cmd(&["/c", "ping -n 30 127.0.0.1 >nul"], Duration::from_millis(300))).is_err_and(|e| e.contains("didn't answer")));
        assert!(said("x", run(&system.join("no-such-program.exe"), &[], long)).is_err_and(|e| e.contains("couldn't be started")));
    }

    #[test]
    fn copies_a_rehearsal_left_behind_go_and_nothing_else_does() {
        let dir = std::env::temp_dir().join(format!("pms-left-behind-{}", std::process::id()));
        // (Windows gives no process a number this high.)
        let (left, yours, running) = (u32::MAX - 3, u32::MAX - 7, std::process::id());
        let names = [format!("{COPIES}{left}"), format!("{COPIES}{yours}"), format!("{COPIES}{running}"), format!("{COPIES}0{left}"), format!("{COPIES}{left}-mine"), "somebody's".to_string()];
        for name in &names {
            std::fs::create_dir_all(dir.join(name)).unwrap();
            for file in ["pms.toml", "pms-network.toml"] {
                std::fs::write(dir.join(name).join(file), "x = 1\n").unwrap();
            }
        }
        std::fs::write(dir.join(&names[1]).join("notes.txt"), "yours").unwrap();
        clear_left_in(&dir, Path::new(r"C:\somewhere\pms.toml"));
        assert!(!dir.join(&names[0]).exists());
        // One with something of somebody's in it keeps that, but not the settings.
        assert!(dir.join(&names[1]).join("notes.txt").exists() && !dir.join(&names[1]).join("pms-network.toml").exists());
        for name in &names[2..] {
            assert!(dir.join(name).join("pms.toml").exists(), "{name}");
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
