//! The daemon without a console window, for autostart. Logs to %LOCALAPPDATA%\PimpMyShell\logs\daemon.log.
//!
//!   pmsd [config]      (default %APPDATA%\PimpMyShell\pms.toml, where one in %LOCALAPPDATA%\PimpMyShell, its
//!                       place before 0.1.3, moves the first time)
//!
//! Started so, it supervises: the daemon itself is `pmsd --worker [config]`, which it starts again after a crash
//! (pms/src/supervisor.rs), with `--restarted` after the rest. A later version's is started by the installed one, `pmsd --supervise ...`
//! (pms/src/handover.rs).

#![windows_subsystem = "windows"]

fn main() {
    pms::log_to_file();
    // Tried by the version before it (pms/src/rehearsal.rs).
    let first: Vec<std::ffi::OsString> = std::env::args_os().skip(1).take(2).collect();
    if first.first().is_some_and(|a| a == pms::rehearsal::REHEARSE) {
        std::process::exit(pms::rehearsal::play(first.get(1).map(std::path::Path::new)));
    }
    pms::crash::install();
    let mut args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    if args.first().is_some_and(|a| a == pms::handover::SUPERVISE) {
        return pms::supervisor::run_for_the_installed(&args[1..]);
    }
    let mut take = |flag: &str| args.iter().position(|a| a == flag).map(|i| args.remove(i)).is_some();
    let (worker, restarted) = (take("--worker"), take("--restarted"));
    if !worker {
        return pms::supervisor::run(&args);
    }
    pms::switching::SUPERVISED.store(true, std::sync::atomic::Ordering::Relaxed);
    pms::crash::report_crashes();
    if restarted {
        pms::crash::RESTARTED.store(true, std::sync::atomic::Ordering::Relaxed);
        pms::log("started again, after the last run crashed");
    }
    pms::daemon::migrate();
    let path = pms::config::given(args.into_iter().next());
    if let Err(e) = pms::config::ensure(&path) {
        pms::log(format!("couldn't create the config: {e}"));
    }
    if let Err(e) = pms::daemon::run(&path) {
        pms::log(format!("the daemon stopped: {e}"));
        // One that can't even start isn't one to stay on, if there's another: the supervisor knows.
        if e != pms::daemon::ALREADY {
            std::process::exit(pms::supervisor::NOT_HERE as i32);
        }
    }
    // It ended to be started again, or as it isn't working here: the supervisor knows by this.
    match pms::daemon::ENDS_WITH.load(std::sync::atomic::Ordering::Relaxed) {
        0 => {}
        code => std::process::exit(code as i32),
    }
}
