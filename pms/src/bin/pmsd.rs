//! The daemon without a console window, for autostart. Logs to %LOCALAPPDATA%\PimpMyShell\logs\daemon.log.
//!
//!   pmsd [config]      (default %APPDATA%\PimpMyShell\pms.toml, where one in %LOCALAPPDATA%\PimpMyShell, its
//!                       place before 0.1.3, moves the first time)
//!
//! Started so, it supervises: the daemon itself is `pmsd --worker [config]`, which it starts again after a crash
//! (pms/src/supervisor.rs), with `--restarted` after the rest.

#![windows_subsystem = "windows"]

fn main() {
    pms::log_to_file();
    pms::crash::install();
    let mut args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    let mut take = |flag: &str| args.iter().position(|a| a == flag).map(|i| args.remove(i)).is_some();
    let (worker, restarted) = (take("--worker"), take("--restarted"));
    if !worker {
        return pms::supervisor::run(&args);
    }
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
    }
    // It ended to be started again: the supervisor knows by this.
    if pms::daemon::START_AGAIN.load(std::sync::atomic::Ordering::Relaxed) {
        std::process::exit(pms::supervisor::AGAIN as i32);
    }
}
