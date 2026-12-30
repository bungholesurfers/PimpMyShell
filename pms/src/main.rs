//! `pms` CLI.
//!
//!   pms inject                   detach any live TAP, inject a fresh copy of pms_tap.dll
//!   pms                          interactive REPL against the TAP
//!   pms <command..>              one-shot command (`pms help` for the list)
//!   pms meters <file>            run just the perf-counter sampler that feeds the meter strip
//!   pms demo <gpu>[+<gpu>..]     the meters with GPUs this PC doesn't have (intel, radeon, nvidia, snapdragon)
//!   pms daemon [file]            keep the taskbar configured per pms.toml (foreground)
//!   pms daemon stop              stop a running daemon (restores the stock taskbar)
//!   pms sandbox off              take every helper's sandbox down, and give PimpMyShell's folder back as it was (the
//!                                uninstaller runs this)
//!   pms rock remove              take ROCK's data away, as fetched, but not its saved games (the uninstaller runs it)
//!   pms versions remove          take away the versions that came by themselves, leaving the installed one (the uninstaller runs it)
//!   pms gui [file]               settings window (edits the config live)
//!   pms bump [<name>|next] [<tv>]
//!                                one of Number One's bumps on TV channel 37, now: ident-tumble, homage-orbit and so on (or
//!                                just tumble, orbit), a show (news, metal, throne, crib), or the next of them all; on the
//!                                TV called <tv>, or every TV
//!   pms twaterama                Twaterama opened on the TwaTVs that are playing; or minimized if it's open, or brought back (as its keys do)
//!   pms attract [<tv>]           ATTRACT's key on the PIMPBOX card, pressed: on, or off (on the TV called <tv>, or the first)
//!   pms attract key [<number>]   a key at the PIMPBOX's game, as if pressed at its window (the game's number for it: Enter,
//!                                13, unless it's said), for trying what playing does to ATTRACT
//!   pms cable-guy                has the daemon pretend the internet's out for 40 seconds, for the cable guy to come on the TVs
//!   pms crab                     has channel 3's crab climb out of the TV, for a walk on the taskbar
//!   pms microwave [<time>|away]  puts the microwave on the taskbar: on for 90 (seconds), 2:30 or 5m, or put away
//!   pms midnight                 has Captain Midnight break into the TVs, about something made up (another each time)
//!   pms card standard|pimped|ptv-fill|ptv-drain|ptv-over
//!                                a sample notification card of that kind in the taskbar, now, as the settings' Test buttons show:
//!                                the plain one, the gold one, PTV's "somebody went" and PTV's "tank flushed"; the daemon shows it
//!   pms autostart on [file]|off|status
//!                                     run the windowless daemon (pmsd.exe) at logon

use std::io::{BufRead, Write};
use std::time::Duration;

use pms::{config, daemon, quote, send};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

const NO_TAP: &str = "no TAP listening; run `pms inject` (or `pms daemon`)";

/// What to say when the TAP couldn't be asked: that there's none, unless it's that something else has its pipe.
fn no_tap(e: String) -> String {
    if pms::not_ours(&e) { e } else { format!("{NO_TAP} ({e})") }
}

/// One connection per line, so the REPL never blocks the daemon out of the single-instance pipe.
fn repl() -> Result<()> {
    send("ping").map_err(no_tap)?;
    let stdin = std::io::stdin();
    loop {
        print!("pms> ");
        std::io::stdout().flush()?;
        let mut line = String::new();
        if stdin.lock().read_line(&mut line)? == 0 {
            return Ok(());
        }
        match line.trim() {
            "" => continue,
            "exit" | "quit" => return Ok(()),
            line => match send(line) {
                Ok(resp) => println!("{}", resp.trim_end()),
                Err(e) => println!("({e})"),
            },
        }
    }
}

/// Poll the snapshot; it carries a version, so only real changes get printed.
fn watch_layout() -> Result<()> {
    let mut last = String::new();
    loop {
        let snap = send("layout").map_err(no_tap)?;
        if snap != last {
            println!("{}", snap.trim_end());
            println!();
            last = snap;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
}

/// `pms demo intel+radeon`: the meters as they'd look with GPUs this PC doesn't have, on a throwaway config, until
/// Ctrl+C. A daemon that's running steps aside, and comes back after.
fn demo(which: Option<&str>) -> Result<()> {
    let Some(which) = which else {
        let names: Vec<&str> = pms::meters::DEMO_GPUS.iter().map(|(key, ..)| *key).collect();
        println!("pms demo <gpu>[+<gpu>..]: pretend this PC has other GPUs, until Ctrl+C. Nothing is changed.\n  GPUs: {}\n  For example: pms demo intel+radeon", names.join(", "));
        return Ok(());
    };
    let gpus = pms::meters::demo(which)?;
    let was_running = daemon::running();
    if was_running {
        daemon::stop()?;
        while daemon::running() {
            std::thread::sleep(Duration::from_millis(200));
        }
    }
    let path = std::env::temp_dir().join("pms-demo.toml");
    std::fs::write(&path, "config_version = 2\nupdate_check = false\n")?;
    println!("Pretending this PC has: {}. Press Ctrl+C to stop.", gpus.join(", "));
    let result = daemon::run(&path);
    let _ = std::fs::remove_file(&path);
    if was_running {
        std::process::Command::new(pms::versions::pmsd()?).spawn()?;
    }
    Ok(result?)
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(1);
    }
}

fn run() -> Result<()> {
    pms::rehearsal::if_asked();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let arg = |i: usize| args.get(i).map(String::as_str);
    // The version that runs may be in a folder of its own (versions.rs): its command line is the one that knows it. But what the installer
    // asks for is done here, whatever's in there.
    if !matches!(arg(0), Some("daemon" | "sandbox" | "rock" | "autostart" | "versions"))
        && let Some(theirs) = pms::versions::in_place_of_ours("pms.exe")
        && let Ok(status) = std::process::Command::new(theirs).args(&args).status()
    {
        std::process::exit(status.code().unwrap_or(1));
    }
    match arg(0) {
        None => repl(),
        Some("inject") => pms::inject().map(|s| println!("{s}")).map_err(Into::into),
        Some("layout") if arg(1) == Some("watch") => watch_layout(),
        Some("meters") if args.len() == 2 && std::path::Path::new(&args[1]).is_file() => pms::meters::run(&args[1]).map_err(|e| pms::problem::Problem::of(std::path::Path::new(&args[1]), &e).words().into()),
        Some("restart-explorer") => pms::explorer::ask().map_err(Into::into),
        Some("daemon") if arg(1) == Some("stop") => daemon::stop_for_good(|| println!("it isn't answering; it's ended in {} s if it hasn't stopped by then", pms::daemon::ENDED_IN.as_secs()))
            .map(|how| println!("{}", if how == daemon::Stopped::Ended { "the daemon wasn't answering, and was ended; the taskbar's as Windows has it" } else { "the daemon stopped" }))
            .map_err(Into::into),
        Some("sandbox") if arg(1) == Some("off") => pms::sandbox::take_all_down().map(|()| println!("every sandbox is taken down")).map_err(Into::into),
        Some("rock") if arg(1) == Some("remove") => pms::rock::remove().map(|()| println!("ROCK's data is removed; its saved games stay")).map_err(Into::into),
        // For the uninstaller: the versions that came by themselves, and what's kept to go back with.
        Some("versions") if arg(1) == Some("remove") => pms::unpack::remove_all(&pms::config::default_path()).map(|()| println!("only the installed version is left")).map_err(Into::into),
        Some("demo") => demo(arg(1)),
        Some("twaterama") => pms::twatch::ask_twaterama().map(|()| println!("Twaterama: asked")).map_err(Into::into),
        Some("bump") => pms::iss::bump_now(arg(1), arg(2)).map(|s| println!("{s}")).map_err(Into::into),
        Some("attract") => pms::tv::attract_by_hand(arg(1), arg(2)).map(|s| println!("{s}")).map_err(Into::into),
        Some("cable-guy") => pms::outage::ask_daemon().map(|()| println!("asked the daemon for the cable guy")).map_err(Into::into),
        Some("crab") if arg(1).is_none() => pms::crab::ask_daemon().map(|()| println!("asked the daemon to let the crab out")).map_err(Into::into),
        Some("microwave") => pms::microwave::ask_daemon(arg(1).unwrap_or_default()).map(|()| println!("asked the daemon")).map_err(Into::into),
        Some("midnight") => pms::trouble::ask_daemon().map(|()| println!("asked the daemon for Captain Midnight")).map_err(Into::into),
        Some("card") => match arg(1).and_then(pms::notices::Sample::from_name) {
            Some(kind) => daemon::sample_card(kind).map(|s| println!("{s}")).map_err(Into::into),
            None => Err(format!("pms card {}", pms::notices::Sample::ALL.map(|kind| kind.name()).join("|")).into()),
        },
        Some("daemon") => {
            // Its panics and crashes are recorded, as pmsd's are; but it's for working on, so nothing starts it again.
            pms::crash::install();
            daemon::migrate();
            let path = config::given(arg(1).map(Into::into));
            if config::is_default(&path) {
                config::ensure(&path)?;
            }
            if !path.is_file() {
                return Err(format!("no config at {}; copy pms.example.toml there or pass a path", path.display()).into());
            }
            Ok(daemon::run(&path)?)
        }
        Some("autostart") => daemon::autostart(&args[1..]).map(|s| println!("{s}")).map_err(Into::into),
        Some("gui") => {
            let exe = std::env::current_exe()?.with_file_name("pms-gui.exe");
            std::process::Command::new(&exe).args(&args[1..]).spawn().map_err(|e| format!("{}: {e}", exe.display()))?;
            Ok(())
        }
        Some(_) => {
            let line = args.iter().map(|a| quote(a)).collect::<Vec<_>>().join(" ");
            println!("{}", send(&line).map_err(no_tap)?.trim_end());
            Ok(())
        }
    }
}
