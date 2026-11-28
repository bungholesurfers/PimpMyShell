//! `cargo xtask`: PimpMyShell's build tasks, in Rust rather than shell scripts, so that they run wherever Cargo does.
//! Run from the workspace; `cargo xtask help` lists them.
//!
//! Everyday release builds are for working on PimpMyShell: no LTO, so a change rebuilds in seconds. Releases can take
//! every last percent with profile-guided optimisation, as Nagare's do, in steps or all at once (`pgo`): an
//! instrumented build (`pgo-instrument`), a training run with it on this very taskbar (`pgo-train`), what it
//! recorded merged into `pgo/pms.profdata` (the PIMPBOX's into `pms-pimpbox/pgo/pimpbox.profdata`) beside a note of the compiler
//! (`pgo-merge`), and the optimised build from that, with fat LTO over one codegen unit (`pgo-build`). A profile fits only the compiler that recorded it
//! and the code it was recorded from: after big changes, train again.

use std::path::{Path, PathBuf};
use std::process::Command;

mod ktime;
mod ktime_etw;
mod sweep;

use sweep::JSON;

const USAGE: &str = "\
cargo xtask <task>:
  build                release build of every exe and the TAP: target/release
  check                clippy (warnings are errors) and the tests, the PIMPBOX's own too; and that every handler in
                       the TAP runs through its guard
  installer [--no-build] [--pgo] [--install]
                       build the release exes (unless --no-build; with --pgo, the optimised build from the kept
                       profile), package them with Inno Setup 6 into target/installer/pms-setup-VERSION.exe,
                       and with --install install it silently over the installed copy
  pgo [SECONDS]        the whole PGO pass: pgo-instrument, pgo-train, pgo-merge, pgo-build (about 20 minutes)
  pgo-instrument       the instrumented build (the daemon, the TAP, pms-fetch and the settings, and the PIMPBOX's) into
                       target/pgo-instrumented
  pgo-train [SECONDS]  runs it on this taskbar for SECONDS (default 240, and about 215 at least) with pgo/train.toml:
                       every kind of meter, three TVs (THC's box crashing, PTV's shows, a news flash and a flush from a
                       staged tank), the hot-mic alert, notifications and every kind of card, the settings window,
                       Freedoom fetched (through your proxy, as your settings say) and played in the PIMPBOX. A running
                       daemon is stopped first and started again after. Leave the PC alone meanwhile.
  pgo-merge            merge what it recorded into pgo/pms.profdata and pms-pimpbox/pgo/pimpbox.profdata (needs: rustup
                       component add llvm-tools)
  pgo-build            the optimised release build from those: target/release
  art                  render the icons and the installer's pictures (pms-art): assets/icon, installer/art
  lang [--stamp CODE]  how much of what PimpMyShell says each language in lang/ has, which texts it hasn't, and which it
                       made from English that has changed since. --stamp marks every translation in lang/CODE.toml as
                       made from the English there is now: for once they've been looked over
  ktime [--seconds N] [--name PREFIX] [--threads N]
                       where the kernel time goes, over N seconds (default 10), with no admin: each processor's user,
                       kernel, DPC and interrupt time; each process starting with PREFIX (default pms), and explorer,
                       dwm, audiodg and System beside them: kernel and user time, context switches, page faults,
                       handles; and their threads, by the module each started in. It only looks
  ktime --profile [--seconds N] [--syscalls]
                       (admin) a sampling profile by ETW: each process's kernel time by driver, and every DPC and ISR
                       timed, by driver; --syscalls counts system calls by process and where they went
  ktime --etl PATH [--seconds N]
                       (admin) Windows Performance Recorder's CPU and GPU profiles into PATH, for Windows Performance
                       Analyzer
  sweep [--days N] [--max-gb N] [--dry-run]
                       removes what Cargo left in target that nothing uses: units no build has used for N days (default
                       7), those an older compiler made, rustc's incremental caches of crates not compiled since, and with
                       --max-gb, the least recently used until target's that small. Only Cargo's hashed units and caches,
                       never the exes copied up to target/release. build, check, installer and the pgo tasks do it after
                       themselves, with 7 days; --dry-run lists what would go
  help                 this
";

/// How far along each language is: how many of the texts it has of its own, and which it hasn't, which are said in English.
fn lang(rest: &[&str]) -> Result {
    match rest {
        [] => {
            for (at, language) in pms_lang::LANGUAGES.iter().enumerate() {
                let (missing, stale) = (pms_lang::MISSING[at], pms_lang::STALE[at]);
                println!("{} ({}): {} of {} texts; {} made from English that has changed since", language.code, language.name, pms_lang::TEXTS - missing.len(), pms_lang::TEXTS, stale.len());
                for key in missing {
                    println!("    missing  {key}");
                }
                for key in stale {
                    println!("    stale    {key}");
                }
            }
            Ok(())
        }
        ["--stamp", code] => stamp(code),
        _ => Err("cargo xtask lang [--stamp <code>]".into()),
    }
}

/// Marks every translation in lang/<code>.toml as made from the English there is now: `# en:<fingerprint>` at the end of
/// its line, in place of the one it had. For after a translation's been looked over against its English.
fn stamp(code: &str) -> Result {
    if pms_lang::find(code) == Some(0) {
        return Err("English is what the others are made from: it has nothing to be stamped against".into());
    }
    let path = root().join("lang").join(format!("{code}.toml"));
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let crlf = text.contains("\r\n");
    let mut section = String::new();
    let mut stamped = 0;
    let lines: Vec<String> = text
        .lines()
        .map(|line| {
            let trimmed = line.trim();
            if let Some(name) = trimmed.strip_prefix('[').and_then(|s| s.split_once(']')).map(|(name, _)| name) {
                section = name.to_string();
                return line.to_string();
            }
            let Some((key, _)) = trimmed.split_once('=').filter(|_| !trimmed.starts_with('#')) else { return line.to_string() };
            let Some((.., english)) = pms_lang::FINGERPRINTS.iter().find(|(s, k, _)| *s == section && *k == key.trim()) else { return line.to_string() };
            let kept = line.rfind("  # en:").map_or(line, |at| &line[..at]).trim_end();
            if kept.trim_end().ends_with("\"\"") || kept.trim_end().ends_with("''") {
                return kept.to_string();
            }
            stamped += 1;
            format!("{kept}  # en:{english:08x}")
        })
        .collect();
    let nl = if crlf { "\r\n" } else { "\n" };
    std::fs::write(&path, lines.join(nl) + nl).map_err(|e| format!("{}: {e}", path.display()))?;
    println!("{}: {stamped} translations stamped as made from the English there is now", path.display());
    Ok(())
}

/// What the installer ships, from target/release.
const SHIPPED: &[&str] = &["pmsd.exe", "pms.exe", "pms-gui.exe", "pms_tap.dll", "pms-pimpbox.exe", "pms-poom.exe", "pms-twatch.exe", "pms-fetch.exe"];
/// What the PIMPBOX's workspace makes: the console, and its game.
const PIMPBOX_EXES: [&str; 2] = ["pms-pimpbox.exe", "pms-poom.exe"];

type Result<T = ()> = std::result::Result<T, String>;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let rest: Vec<&str> = args.iter().skip(1).map(String::as_str).collect();
    let task = args.first().map(String::as_str);
    let result = match task {
        Some("build") => build(),
        Some("check") => check(),
        Some("lang") => lang(&rest),
        Some("art") => art(),
        Some("ktime") => ktime::ktime(&rest),
        Some("installer") => installer(rest.contains(&"--no-build"), rest.contains(&"--pgo"), rest.contains(&"--install")),
        Some("pgo") => seconds(&rest).and_then(pgo),
        Some("pgo-instrument") => pgo_instrument(),
        Some("pgo-train") => seconds(&rest).and_then(pgo_train),
        Some("pgo-merge") => pgo_merge(),
        Some("pgo-build") => pgo_build(),
        Some("sweep") => sweep::task(&rest),
        Some("help" | "--help" | "-h") | None => {
            print!("{USAGE}");
            Ok(())
        }
        Some(other) => Err(format!("no task {other:?}; cargo xtask help lists them")),
    };
    // What the builds used goes in the sweep's ledger, and what nothing's used for a week, out of target.
    if matches!(task, Some("build" | "check" | "installer" | "pgo" | "pgo-instrument" | "pgo-build")) {
        sweep::after(result.is_ok());
    }
    if let Err(e) = result {
        eprintln!("xtask: {e}");
        std::process::exit(1);
    }
}

/// The workspace root, wherever cargo xtask was run from.
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("xtask lies in the workspace").to_path_buf()
}

fn cargo() -> Command {
    let mut c = Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()));
    c.current_dir(root());
    c
}

/// Runs `cmd`, its output shown as it comes, and fails if it does. A Cargo run given `JSON` says on stdout which units it
/// used, for the sweep's ledger: that's taken, and anything else there is passed on (diagnostics come rendered, on stderr).
fn run(cmd: &mut Command) -> Result {
    let json = cmd.get_args().any(|a| a == JSON);
    let shown = format!("{} {}", cmd.get_program().to_string_lossy(), cmd.get_args().filter(|a| *a != JSON).map(|a| a.to_string_lossy()).collect::<Vec<_>>().join(" "));
    println!("> {shown}");
    if !json {
        let status = cmd.status().map_err(|e| format!("{shown}: {e}"))?;
        return if status.success() { Ok(()) } else { Err(format!("{shown}: {status}")) };
    }
    use std::io::{BufRead, Write};
    let mut child = cmd.stdout(std::process::Stdio::piped()).spawn().map_err(|e| format!("{shown}: {e}"))?;
    let out = std::io::BufReader::new(child.stdout.take().expect("piped"));
    for line in out.split(b'\n').map_while(std::result::Result::ok) {
        let text = String::from_utf8_lossy(&line);
        if text.starts_with("{\"reason\":") {
            sweep::note(&text);
        } else {
            let mut stdout = std::io::stdout().lock();
            let _ = stdout.write_all(&line).and_then(|_| stdout.write_all(b"\n")).and_then(|_| stdout.flush());
        }
    }
    let status = child.wait().map_err(|e| format!("{shown}: {e}"))?;
    if status.success() { Ok(()) } else { Err(format!("{shown}: {status}")) }
}

fn step(name: &str) {
    println!("\n== {name}");
}

/// A running exe can't be written over on Windows (a daemon started from target/release, say), but it can be
/// renamed: such an exe moves aside, to `.old`, and keeps running from there.
fn free() {
    let dir = root().join("target").join("release");
    for name in SHIPPED.iter().filter(|n| n.ends_with(".exe")) {
        let path = dir.join(name);
        let old = path.with_extension("old");
        let _ = std::fs::remove_file(&old);
        let locked = path.exists() && std::fs::OpenOptions::new().write(true).open(&path).is_err();
        if locked && std::fs::rename(&path, &old).is_ok() {
            println!("{} is running; moved it aside to {}", path.display(), old.display());
        }
    }
}

/// The logo (assets/icon) and the installer's box and pictures (installer/art), rendered from SVG by pms-art. The
/// results are kept with the source, so a build needs no rendering.
fn art() -> Result {
    step("art");
    run(cargo().args(["run", "--release", "-p", "pms-art", "--", "--render"]).arg(root()))
}

fn build() -> Result {
    step("release build");
    free();
    run(cargo().args(["build", "--release", JSON, "-p", "pms", "-p", "pms-gui", "-p", "pms-tap", "-p", "pms-twatch", "-p", "pms-fetch"]))?;
    doom(false)
}

/// pms-pimpbox: GPL, and a workspace of its own, so that nothing of PimpMyShell's links it. Built apart and put with the rest. For a
/// release (`release`), as the rest is: fat LTO, and the profile kept for it if there is one.
fn doom(release: bool) -> Result {
    step("pms-pimpbox");
    let target = pimpbox_target();
    let mut cmd = pimpbox();
    cmd.args(["build", "--release", JSON, "--target-dir"]).arg(&target);
    if release {
        release_profile(&mut cmd);
        let kept = kept_pimpbox_profile();
        if kept.exists() {
            check_compiler(&kept)?;
            cmd.env("RUSTFLAGS", format!("-Cprofile-use={}", kept.display()));
        } else {
            println!("warning: no {}: the PIMPBOX is built with fat LTO but no profile", kept.display());
        }
    }
    run(&mut cmd)?;
    for exe in PIMPBOX_EXES {
        let to = root().join("target").join("release").join(exe);
        std::fs::copy(target.join("release").join(exe), &to).map_err(|e| format!("{}: {e}", to.display()))?;
    }
    shipped_built()
}

/// Every build ends with all that ships: one left out of a build fails here, not in a release's packaging.
fn shipped_built() -> Result {
    let dir = root().join("target").join("release");
    match SHIPPED.iter().find(|n| !dir.join(n).exists()) {
        Some(missing) => Err(format!("{missing} wasn't built: add its package to the build")),
        None => Ok(()),
    }
}

fn check() -> Result {
    step("handlers");
    handlers_guarded()?;
    step("network");
    network_in_its_place()?;
    step("panels");
    panels_parsed()?;
    step("helpers");
    helpers_through_the_door()?;
    step("clippy");
    run(cargo().args(["clippy", "--release", JSON, "--workspace", "--all-targets", "--", "-D", "warnings"]))?;
    step("tests");
    // Built first, saying what with, for the sweep's ledger, so that the tests then run as ever, their output straight to the
    // console.
    run(cargo().args(["test", "--release", JSON, "--workspace", "--no-run"]))?;
    run(cargo().args(["test", "--release", "--workspace"]))?;
    // The PIMPBOX is a workspace of its own, which the two above never see. Both are for what's ours in it, the console, its
    // boot animation and the game's program. The engine is somebody else's code, kept as it came: it has its warnings, and its tests are for
    // where it came from (they want `fmemopen`, and a module of C to compare with that isn't here), so they don't build on
    // Windows. It's still compiled, as what the console's made of.
    step("pms-pimpbox: clippy");
    run(pimpbox().args(["clippy", "--release", JSON]).args(PIMPBOX_OURS).args(["--no-deps", "--all-targets", "--target-dir"]).arg(pimpbox_target()).args(["--", "-D", "warnings"]))?;
    step("pms-pimpbox: tests");
    run(pimpbox().args(["test", "--release", JSON, "--no-run"]).args(PIMPBOX_OURS).arg("--target-dir").arg(pimpbox_target()))?;
    run(pimpbox().args(["test", "--release"]).args(PIMPBOX_OURS).arg("--target-dir").arg(pimpbox_target()))
}

/// The packages in the PIMPBOX's workspace that are PimpMyShell's own.
const PIMPBOX_OURS: [&str; 6] = ["-p", "pms-pimpbox", "-p", "pimpbox-boot", "-p", "pms-poom"];

/// Cargo, in the PIMPBOX's workspace.
fn pimpbox() -> Command {
    let mut c = cargo();
    c.current_dir(root().join("pms-pimpbox"));
    c
}

/// Where the PIMPBOX is built: with the rest, so that one `target` holds everything, and apart in it.
fn pimpbox_target() -> PathBuf {
    root().join("target").join("poom")
}

/// Every handler XAML calls in the TAP is to run its body through `guard` (pms-tap's lib.rs): a panic that got out of one
/// would end Explorer. This reads the TAP's source and fails on a handler that doesn't.
/// The files that may reach the network, and how, by what they call. Anything that goes online is listed on the settings'
/// Network page with the programs that do it (net::USES, and pms-gui's copy::programs): a file not here that starts to
/// reach the network fails the check, as the reminder to put it on that page (and to say whether the proxy can carry it).
const NETWORK_FILES: &[&str] = &["pms/src/net.rs", "pms/src/relay.rs", "pms-twatch/src/net.rs", "pms-twatch/src/winrt.rs", "pms-fetch/src/main.rs", "pms-fetch/src/broker.rs", "pms-fetch/src/relay.rs"];
const NETWORK_CALLS: &[&str] = &["ureq::", "TcpStream", "UdpSocket", "TcpListener", "socket2", "AdaptiveMediaSource", "WinHttp", "InternetOpen", "URLDownloadToFile", "HttpClient", "reqwest", "WSASocket"];

fn network_in_its_place() -> Result {
    let mut found = Vec::new();
    let mut files = Vec::new();
    for top in ["pms", "pms-gui", "pms-tap", "pms-twatch", "pms-fetch", "pms-screen", "pms-ui", "pms-art", "pms-recon", "pms-lang", "pms-pimpbox/src", "pms-pimpbox/boot/src", "pms-pimpbox/poom/src"] {
        rust_files(&root().join(top), &mut files);
    }
    for file in &files {
        let shown = file.strip_prefix(root()).unwrap_or(file).to_string_lossy().replace('\\', "/");
        let text = std::fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
        for (n, line) in text.lines().enumerate() {
            let code = line.split("//").next().unwrap_or_default();
            if let Some(call) = NETWORK_CALLS.iter().find(|c| code.contains(*c))
                && !NETWORK_FILES.contains(&shown.as_str())
            {
                found.push(format!("{shown}:{}: {call}", n + 1));
            }
        }
    }
    if !found.is_empty() {
        return Err(format!(
            "these reach the network from a file that isn't known to: put what they do on the Network page (pms::net::USES and copy::programs, and whether the proxy carries it), then add the file to NETWORK_FILES in xtask:\n  {}",
            found.join("\n  ")
        ));
    }
    println!("{} files looked at; only {} reach the network", files.len(), NETWORK_FILES.join(", "));
    Ok(())
}

/// In Explorer, a Grid, StackPanel, Canvas or Path the TAP makes with `new()` is never freed: the TAP makes them from markup
/// (pms-tap's stage.rs, which says why); and a font family made for each element that uses it isn't either: stage::font
/// makes each once. This fails on one made the other way, anywhere in the TAP but there.
const NEVER_FREED: &[&str] = &["Grid::new()", "StackPanel::new()", "Canvas::new()", "Path::new()", "FontFamily::CreateInstanceWithName"];

fn panels_parsed() -> Result {
    let mut files = Vec::new();
    rust_files(&root().join("pms-tap"), &mut files);
    let mut found = Vec::new();
    for file in &files {
        let shown = file.strip_prefix(root()).unwrap_or(file).to_string_lossy().replace('\\', "/");
        if shown == "pms-tap/src/stage.rs" {
            continue;
        }
        let text = std::fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
        for (n, line) in text.lines().enumerate() {
            let code = line.split("//").next().unwrap_or_default();
            if let Some(made) = NEVER_FREED.iter().find(|m| code.contains(*m)) {
                found.push(format!("{shown}:{}: {made}", n + 1));
            }
        }
    }
    if !found.is_empty() {
        return Err(format!("these are never freed in Explorer: make them with crate::stage::grid(), stack_panel(), canvas(), path() or font() instead:\n  {}", found.join("\n  ")));
    }
    println!("{} files looked at; every panel, path and font family is made the way that's freed", files.len());
    Ok(())
}

/// A helper is started through pms-spawn (`pms_spawn::Command`), which makes its environment from a short list (its
/// environment.rs) and can't hand on this process's. Anything else that starts a program hands it this process's whole
/// environment, which is yours, with whatever key, token or proxy is in it. That's as it should be for a program of yours
/// (Explorer, Notepad, the browser, an installer) and for PimpMyShell's own windows and daemon, which are counted here, file
/// by file, with what they are. One more of them, or one in a file that isn't here, fails the check: that's the reminder to
/// start a helper through pms-spawn, not a count to quietly raise.
const LAUNCHES: &[(&str, usize, &str)] = &[
    ("pms-gui/src/model.rs", 8, "Explorer (a folder, a file, a link), the daemon, the settings again (the other look, the welcome)"),
    ("pms-gui/src/winui.rs", 1, "the settings again, at Twatch TV's page"),
    ("pms-pimpbox/engine/src/doom/i_system.rs", 2, "the engine's own, as it came (zenity, on Linux): the game may start nothing, and is told -nogui"),
    ("pms/src/daemon.rs", 2, "the settings (welcome, what's new); the watchdog's drill"),
    ("pms/src/explorer.rs", 1, "Explorer, restarted"),
    ("pms/src/main.rs", 2, "the daemon and the settings, from the command line"),
    ("pms/src/notices.rs", 3, "Explorer (a file), Notepad"),
    ("pms/src/supervisor.rs", 1, "the daemon itself, supervised"),
    ("pms/src/toasts.rs", 3, "whatever opens a notification's link: yours to choose"),
    ("pms/src/tray.rs", 3, "the settings, their questions, Notepad"),
    ("pms/src/tv.rs", 1, "the settings, at a TV's page"),
    ("pms/src/twatch/mod.rs", 1, "the browser, for a channel's page"),
    ("pms/src/update.rs", 1, "the installer"),
    ("pms/src/watchdog.rs", 1, "Explorer, after a crash that Windows didn't bring it back from"),
];
/// What starts a program some other way than pms-spawn's.
const LAUNCH_CALLS: &[&str] = &["Command::new(", "CreateProcess", "ShellExecute", "WinExec"];

fn helpers_through_the_door() -> Result {
    let mut files = Vec::new();
    for top in ["pms", "pms-gui", "pms-tap", "pms-twatch", "pms-fetch", "pms-screen", "pms-ui", "pms-lang", "pms-pimpbox/src", "pms-pimpbox/boot/src", "pms-pimpbox/poom/src", "pms-pimpbox/engine/src"] {
        rust_files(&root().join(top), &mut files);
    }
    let (mut found, mut total): (Vec<String>, usize) = (Vec::new(), 0);
    let mut counted: Vec<&str> = Vec::new();
    for file in &files {
        let shown = file.strip_prefix(root()).unwrap_or(file).to_string_lossy().replace('\\', "/");
        // The tools beside the programs (toast_lab, the drills) aren't what ships.
        if shown.contains("/examples/") {
            continue;
        }
        let text = std::fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
        let lines: Vec<usize> = text.lines().enumerate().filter(|(_, line)| launches(line)).map(|(n, _)| n + 1).collect();
        let known = LAUNCHES.iter().find(|(name, ..)| *name == shown);
        if let Some((name, ..)) = known {
            counted.push(name);
        }
        let allowed = known.map_or(0, |(_, count, _)| *count);
        if lines.len() != allowed {
            found.push(format!("{shown}: {} where {allowed} are counted, at lines {}", lines.len(), lines.iter().map(usize::to_string).collect::<Vec<_>>().join(", ")));
        }
        total += lines.len();
    }
    found.extend(LAUNCHES.iter().filter(|(name, ..)| !counted.contains(name)).map(|(name, ..)| format!("{name}: counted here, and not there any more")));
    // And the door itself: the one place a process is made hands it the block that was made for it. With none, it would
    // have this process's.
    let door = root().join("pms-spawn").join("src").join("lib.rs");
    let text = std::fs::read_to_string(&door).map_err(|e| format!("{}: {e}", door.display()))?;
    let made: Vec<&str> = text.lines().map(|line| line.split("//").next().unwrap_or_default()).filter(|code| code.contains("CreateProcess") && !code.trim_start().starts_with("fn ")).collect();
    if made.len() != 1 || !made[0].contains("environment.as_mut_ptr()") || !text.contains("let mut environment = self.environment()") {
        found.push("pms-spawn/src/lib.rs: a helper is made in one place, with the environment made for it (environment.rs): CreateProcessW once, given `environment`".into());
    }
    if !found.is_empty() {
        return Err(format!(
            "these start a program with this process's whole environment, which is yours (or aren't as LAUNCHES in xtask counts them). A helper is started with pms_spawn::Command, which gives it only what it needs; a program of yours, or a window of PimpMyShell's own, is counted in LAUNCHES with what it is, and listed in ARCHITECTURE.md:\n  {}",
            found.join("\n  ")
        ));
    }
    println!("{} files looked at; {total} lines start a program of yours or a window of PimpMyShell's own with your environment, each counted; every helper is started through pms-spawn, with an environment made for it", files.len());
    Ok(())
}

/// Whether `line` starts a program some other way than through pms-spawn: comments aside.
fn launches(line: &str) -> bool {
    let code = line.split("//").next().unwrap_or_default();
    LAUNCH_CALLS.iter().any(|call| code.match_indices(call).any(|(at, _)| !code[..at].ends_with("pms_spawn::")))
}

/// Every .rs file under `dir`, but not under a `target` folder.
fn rust_files(dir: &Path, into: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() && path.file_name().is_some_and(|n| n != "target") {
            rust_files(&path, into);
        } else if path.extension().is_some_and(|x| x == "rs") {
            into.push(path);
        }
    }
}

fn handlers_guarded() -> Result {
    let dir = root().join("pms-tap").join("src");
    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))?.flatten().map(|f| f.path()).filter(|p| p.extension().is_some_and(|x| x == "rs")).collect();
    files.sort();
    let (mut seen, mut bare) = (0, Vec::new());
    for file in files {
        let text = std::fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
        let (handlers, unguarded) = handlers(&text);
        seen += handlers;
        bare.extend(unguarded.iter().map(|line| format!("{}:{line}", file.display())));
    }
    if seen == 0 {
        // Then it's this that's stopped seeing them, not the TAP that's stopped having them.
        return Err(format!("found no handlers in {}", dir.display()));
    }
    if !bare.is_empty() {
        return Err(format!("a panic in one of these would end Explorer; start its closure with crate::guard(|| ...):\n  {}", bare.join("\n  ")));
    }
    println!("all {seen} of the TAP's handlers go through guard");
    Ok(())
}

/// How many handlers `text` makes (`SomethingHandler::new(|..| ..)`, with or without `::<..>`), and the lines of those whose
/// closure doesn't begin with `crate::guard(`.
fn handlers(text: &str) -> (usize, Vec<usize>) {
    let (mut seen, mut bare, mut from) = (0, Vec::new(), 0);
    while let Some(found) = text[from..].find("Handler::") {
        let at = from + found;
        from = at + "Handler::".len();
        let line_start = text[..at].rfind('\n').map_or(0, |i| i + 1);
        if text[line_start..at].contains("//") {
            continue;
        }
        let rest = &text[from..];
        let rest = match rest.strip_prefix('<') {
            Some(types) => match types.lines().next().and_then(|line| line.find(">::")) {
                Some(end) => &types[end + ">::".len()..],
                None => continue,
            },
            None => rest,
        };
        let Some(closure) = rest.strip_prefix("new(") else { continue };
        seen += 1;
        let closure = closure.trim_start();
        let closure = closure.strip_prefix("move").map_or(closure, str::trim_start);
        let body = closure.strip_prefix('|').and_then(|c| c.split_once('|')).map(|(_, body)| body.trim_start());
        if !body.is_some_and(|body| body.starts_with("crate::guard(")) {
            bare.push(text[..at].matches('\n').count() + 1);
        }
    }
    (seen, bare)
}

/// The app's version: the workspace's (`[workspace.package]` in Cargo.toml), which every crate takes.
fn version() -> Result<String> {
    let toml = std::fs::read_to_string(root().join("Cargo.toml")).map_err(|e| e.to_string())?;
    toml.lines()
        .skip_while(|l| l.trim() != "[workspace.package]")
        .find_map(|l| l.strip_prefix("version = \"").and_then(|v| v.strip_suffix('"')))
        .map(str::to_string)
        .ok_or("no version in Cargo.toml's [workspace.package]".into())
}

/// Inno Setup's compiler, where a per-user or machine-wide install puts it.
fn iscc() -> Result<PathBuf> {
    let mut places = Vec::new();
    if let Some(l) = std::env::var_os("LOCALAPPDATA") {
        places.push(PathBuf::from(l).join("Programs").join("Inno Setup 6").join("ISCC.exe"));
    }
    for var in ["ProgramFiles(x86)", "ProgramFiles"] {
        if let Some(p) = std::env::var_os(var) {
            places.push(PathBuf::from(p).join("Inno Setup 6").join("ISCC.exe"));
        }
    }
    places.into_iter().find(|p| p.exists()).ok_or("Inno Setup 6 not found; winget install --id JRSoftware.InnoSetup --scope user".into())
}

fn installer(no_build: bool, pgo: bool, install: bool) -> Result {
    if pgo {
        pgo_build()?;
    } else if !no_build {
        build()?;
    }
    step("installer");
    let v = version()?;
    let dir = root().join("target").join("release");
    if let Some(missing) = SHIPPED.iter().find(|n| !dir.join(n).exists()) {
        return Err(format!("{missing} isn't built; run cargo xtask installer without --no-build"));
    }
    run(Command::new(iscc()?).current_dir(root().join("installer")).args(["/Q", &format!("/DAppVersion={v}"), "pms.iss"]))?;
    let setup = root().join("target").join("installer").join(format!("pms-setup-{v}.exe"));
    println!("built {}", setup.display());
    if install {
        step("install");
        // No wizard and no questions; start at sign-in stays as it is, and what the installer stopped is started again.
        let log = std::env::temp_dir().join("pms-setup.log");
        println!("installing (log: {})", log.display());
        run(Command::new(&setup).args(["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART"]).arg(format!("/LOG={}", log.display())))?;
        let installed = std::env::var_os("LOCALAPPDATA").map(|l| PathBuf::from(l).join("Programs").join("PimpMyShell")).unwrap_or_default();
        println!("installed into {}", installed.display());
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Profile-guided optimisation

fn seconds(rest: &[&str]) -> Result<u64> {
    rest.first().map_or(Ok(240), |s| s.parse().map_err(|_| format!("{s:?}: the training's length, in seconds")))
}

/// The instrumented build without LTO, which takes a third of its time and much of its memory (pms.exe: 311 s against 512).
/// The profile's settings stay the release's: Cargo puts them in every crate's hash, which is in every function's name in a
/// profile, so a profile recorded with `lto = "off"` matched 3 functions of 25,297 in the release build. RUSTFLAGS it leaves
/// out of the hash (since Cargo 1.39), and rustc takes an option's last value, so these, after Cargo's own, turn LTO off with
/// every name the same: and the dependencies back from bitcode alone (Cargo's way for LTO) to code a plain linker takes. Tried
/// 2026-11-28 on pms.exe: 25,000 of the 25,297 functions recorded the same (the rest are dependencies' that never run), and its
/// release build found no profile for 1,158 functions and another shape for 5, against 1,158 and 2 with LTO on. For the same
/// reason there's no `--target` here: it changes every crate's hash too. Not for the PIMPBOX, whose game came out otherwise.
const NO_LTO: &str = "-Clto=off -Clinker-plugin-lto=no -Cembed-bitcode=no";

/// A release takes every last percent: fat LTO over one codegen unit, and no incremental compilation.
fn release_profile(cmd: &mut Command) -> &mut Command {
    cmd.env("CARGO_PROFILE_RELEASE_LTO", "fat").env("CARGO_PROFILE_RELEASE_CODEGEN_UNITS", "1").env("CARGO_PROFILE_RELEASE_INCREMENTAL", "false")
}

fn profiles_dir() -> PathBuf {
    root().join("target").join("pgo-profiles")
}

/// The PIMPBOX's recordings, apart from the rest: its profile is kept apart too.
fn pimpbox_profiles_dir() -> PathBuf {
    root().join("target").join("pgo-profiles-poom")
}

fn instrumented() -> PathBuf {
    root().join("target").join("pgo-instrumented").join("release")
}

fn kept_profile() -> PathBuf {
    root().join("pgo").join("pms.profdata")
}

/// The PIMPBOX's profile, with its source: it's what running a GPL program recorded, and stays on that side.
fn kept_pimpbox_profile() -> PathBuf {
    root().join("pms-pimpbox").join("pgo").join("pimpbox.profdata")
}

/// The compiler's own version line, which the profile's note records.
fn compiler() -> Result<String> {
    let out = Command::new("rustc").arg("-V").current_dir(root()).output().map_err(|e| format!("rustc: {e}"))?;
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// Says so when `kept` was recorded with another compiler than this one, which it may not fit.
fn check_compiler(kept: &Path) -> Result {
    let recorded = std::fs::read_to_string(kept.with_extension("profdata.txt")).map(|s| s.trim().to_string()).unwrap_or_else(|_| "unknown".into());
    let compiler = compiler()?;
    if recorded != compiler {
        println!("warning: {} was recorded with '{recorded}', this build is '{compiler}': it may not apply", kept.display());
    }
    Ok(())
}

/// `dir`, empty.
fn fresh(dir: &Path) -> Result {
    let _ = std::fs::remove_dir_all(dir);
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))
}

fn pgo_instrument() -> Result {
    step("PGO: instrumented build");
    // `pms_pgo` gives the TAP its pgo-dump command (it lives in explorer, which never exits to write it), and has the daemon let
    // go of the console rather than end it.
    let flags = format!("-Cprofile-generate={} --cfg pms_pgo {NO_LTO}", profiles_dir().display());
    // The exes and the TAP, then what the training does things with (naming an example builds only that): those record into the
    // same profile, which is how fetching a game, in the library, gets measured.
    for targets in [&["-p", "pms", "-p", "pms-tap", "-p", "pms-fetch", "-p", "pms-gui"][..], &["-p", "pms", "--example", "hold_mic", "--example", "pgo_poke"]] {
        let mut cmd = cargo();
        release_profile(&mut cmd).env("RUSTFLAGS", &flags).args(["build", "--release", JSON, "--target-dir", "target/pgo-instrumented"]).args(targets);
        run(&mut cmd)?;
    }
    // pgo_poke fetches the game, and the fetcher is looked for beside whatever fetches.
    let fetcher = instrumented().join("examples").join("pms-fetch.exe");
    std::fs::copy(instrumented().join("pms-fetch.exe"), &fetcher).map_err(|e| format!("{}: {e}", fetcher.display()))?;
    // The PIMPBOX, a workspace of its own, recording into a folder of its own, and put beside the daemon that starts it.
    let poom = root().join("target").join("pgo-instrumented-poom");
    let mut cmd = cargo();
    release_profile(&mut cmd)
        .current_dir(root().join("pms-pimpbox"))
        // With LTO, unlike the rest: it saves the PIMPBOX's build 20 s of its two minutes, and without it the game's G_Ticker and ten
        // more of its functions came out another shape than in the release build (2026-11-28), and lost what they recorded.
        .env("RUSTFLAGS", format!("-Cprofile-generate={} --cfg pms_pgo", pimpbox_profiles_dir().display()))
        .args(["build", "--release", JSON, "--target-dir"])
        .arg(&poom);
    run(&mut cmd)?;
    for exe in PIMPBOX_EXES {
        let to = instrumented().join(exe);
        std::fs::copy(poom.join("release").join(exe), &to).map_err(|e| format!("{}: {e}", to.display()))?;
    }
    // The notifications come from toast_lab, which isn't what's measured: an ordinary build.
    run(cargo().args(["build", "--release", JSON, "-p", "pms", "--example", "toast_lab"]))?;
    // Build scripts and proc macros were instrumented too, and ran: what they recorded is no use.
    fresh(&profiles_dir())?;
    fresh(&pimpbox_profiles_dir())
}

/// Runs a PimpMyShell exe, waiting for it, ignoring how it went (some steps are only courtesy).
fn quietly(exe: &Path, args: &[&str]) -> bool {
    Command::new(exe).args(args).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status().is_ok_and(|s| s.success())
}

/// Whether toast_lab's app id is registered (by an earlier `toast_lab register`, the training's or somebody's own).
fn toast_lab_registered() -> bool {
    quietly(Path::new("reg"), &["query", r"HKCU\Software\Classes\AppUserModelId\PimpMyShell.ToastLab"])
}

/// Waits for every process of `image` to end, for up to `patience`: whether they did.
fn gone(image: &str, patience: std::time::Duration) -> bool {
    let until = std::time::Instant::now() + patience;
    loop {
        let out = Command::new("tasklist").args(["/FI", &format!("IMAGENAME eq {image}"), "/NH"]).output();
        if out.map_or(true, |o| !String::from_utf8_lossy(&o.stdout).contains(image)) {
            return true;
        }
        if std::time::Instant::now() >= until {
            return false;
        }
        std::thread::sleep(std::time::Duration::from_millis(500));
    }
}

/// What the training does, and when (seconds from the daemon starting). It takes about two minutes whatever's asked for; the time
/// asked for beyond that is everyday running, which is most of what people do.
fn pgo_train(seconds: u64) -> Result {
    use std::time::{Duration, Instant};
    let dir = instrumented();
    let (daemon, cli) = (dir.join("pmsd.exe"), dir.join("pms.exe"));
    let (hold, poke) = (dir.join("examples").join("hold_mic.exe"), dir.join("examples").join("pgo_poke.exe"));
    let lab = root().join("target").join("release").join("examples").join("toast_lab.exe");
    if !daemon.exists() || !poke.exists() {
        return Err(format!("no instrumented build at {}; cargo xtask pgo-instrument first", dir.display()));
    }
    step(&format!("PGO: training on this taskbar for {seconds} s"));
    // The training's own files: its config, and beside it the TVs' state and the console's home, game and saves. Yours are left
    // alone. Each run starts the same way: the TVs as new.
    let home = root().join("target").join("pgo-train");
    let poom_home = home.join("poom");
    std::fs::create_dir_all(&home).map_err(|e| format!("{}: {e}", home.display()))?;
    let config = home.join("pms.toml");
    let settings = std::fs::read_to_string(root().join("pgo").join("train.toml")).map_err(|e| format!("pgo/train.toml: {e}"))?;
    std::fs::write(&config, &settings).map_err(|e| format!("{}: {e}", config.display()))?;
    let _ = std::fs::remove_file(home.join("tv.txt"));
    // The game, fetched each time as the settings fetch it (through your proxy, if you have one), so that's measured too. If that
    // fails three times (GitHub has its moments), the one from last time does.
    let fetched = (1..=3).any(|attempt| {
        if attempt > 1 {
            std::thread::sleep(Duration::from_secs(10));
        }
        println!("fetching Freedoom ({attempt} of 3)");
        Command::new(&poke).arg("wad").env("PMS_POOM_HOME", &poom_home).status().is_ok_and(|s| s.success())
    });
    let wads = poom_home.join("wads");
    let has_wad = |dir: &Path| std::fs::read_dir(dir).is_ok_and(|d| d.flatten().any(|e| e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("wad"))));
    // With none from before either, a copy of one of yours, so that the PIMPBOX is trained all the same (the fetching isn't).
    if !fetched && !has_wad(&wads) {
        let yours = std::env::var_os("LOCALAPPDATA").map(|l| PathBuf::from(l).join("PimpMyShell").join("vidya").join("poom").join("wads"));
        let first = yours.and_then(|y| std::fs::read_dir(y).ok()).and_then(|d| d.flatten().map(|e| e.path()).find(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("wad"))));
        if let Some(wad) = first
            && std::fs::create_dir_all(&wads).is_ok()
            && std::fs::copy(&wad, wads.join(wad.file_name().unwrap())).is_ok()
        {
            println!("couldn't fetch Freedoom; training with a copy of {}", wad.display());
        }
    }
    let game = fetched || has_wad(&wads);
    // Number One's telemetry, from a file the training writes: the tank filling, then a rise (the news flash), then a flush.
    let iss = home.join("iss.txt");
    let stage = |urine: f64| {
        let _ = std::fs::write(&iss, staged_iss(urine));
    };
    stage(44.0);
    if !game {
        println!("warning: no game, so the PIMPBOX isn't trained (and keeps the profile it had)");
    }
    // Whichever daemon runs now (ours, the installed one) steps aside, and comes back after.
    let running = running_daemon();
    let was_running = quietly(&cli, &["daemon", "stop"]);
    if was_running {
        println!("stopped the running daemon; it starts again after the training");
        std::thread::sleep(Duration::from_secs(3));
    }
    // The instrumented TAP goes into explorer in place of the one there, with no daemon running meanwhile.
    if !quietly(&cli, &["inject"]) {
        return Err("couldn't inject the instrumented TAP into explorer".into());
    }
    println!("injected the instrumented TAP");
    // Notifications come from toast_lab's app id, registered for the training if it isn't already, and only then unregistered after.
    let registered = toast_lab_registered();
    let lab_ok = lab.exists() && (registered || quietly(&lab, &["register"]));
    if !lab_ok {
        println!("warning: toast_lab isn't there to send notifications, so toasts aren't trained");
    }
    // PMS_ISS_HERE: somebody's taken to be at the PC, which a news flash and PTV's shows wait for.
    let mut d = Command::new(&daemon)
        .arg(&config)
        .env("PMS_POOM_HOME", &poom_home)
        .env("PMS_ISS_SOURCE", &iss)
        .env("PMS_ISS_HERE", "1")
        .spawn()
        .map_err(|e| format!("{}: {e}", daemon.display()))?;
    let start = Instant::now();
    let until = |t: u64| std::thread::sleep((start + Duration::from_secs(t)).saturating_duration_since(Instant::now()));
    let pause = |ms: u64| std::thread::sleep(Duration::from_millis(ms));
    let poke = |args: &[&str]| quietly(&poke, args);
    let pms = |args: &[&str]| quietly(&cli, args);
    let mic = |s: &str| hold.exists() && quietly(&hold, &[s]);

    // 0 s: both TVs flip up through their channels, from 1295 round to the console on 304, which comes on and plays its demos.
    // 8 s: the microphone: a long hold (the broad warning, then the label), then quick ones (the label's "closed" path).
    until(8);
    println!("holding the microphone");
    mic("12");
    for _ in 0..3 {
        pause(1500);
        mic("1");
    }
    // 30 s: notifications, one kind after another, then a pile of them at once.
    until(30);
    if lab_ok {
        println!("notifications");
        quietly(&lab, &["--gap", "2", "plain", "long", "hero", "buttons", "progress", "header"]);
        quietly(&lab, &["plain", "logo", "circle", "inline", "attribution"]);
    }
    // 50 s: the microphone's label moved before the meters (the config changing as the settings change it), held there, and back.
    until(50);
    println!("the microphone's label at the start");
    let _ = std::fs::write(&config, settings.replace("position = \"tray\"", "position = \"start\""));
    pause(2000);
    mic("6");
    let _ = std::fs::write(&config, &settings);
    // 62 s: the PIMPBOX in its window: a new game, walking, turning, shooting, the map; closed (which pauses it), and opened again.
    until(62);
    if game {
        println!("playing the PIMPBOX");
        poke(&["click", "pimpbox"]);
        pause(2000);
        poke(&[
            "keys", "esc", "wait:600", "enter", "wait:600", "enter", "wait:600", "enter", "wait:1500", "up:2500", "right:700", "up:2000", "fire", "fire", "fire", "use", "left:900",
            "up:1500", "tab", "wait:1500", "tab", "fire:1000",
        ]);
        poke(&["close"]);
        pause(2000);
        poke(&["click", "pimpbox"]);
        pause(4000);
        poke(&["close"]);
    }
    // 100 s: every set came up in Smart-o-Matic after its run through the channels. The second's key, off and on again: it
    // stays in it. The first goes up the channels (which leaves Smart-o-Matic), then to THC, where the box crashes and boots
    // again 42 s into the visit.
    until(100);
    println!("the TVs' remotes");
    poke(&["press", "TV 2", "shuffle"]);
    pause(1000);
    poke(&["press", "TV 2", "shuffle"]);
    for _ in 0..3 {
        poke(&["press", "TV", "up"]);
        pause(3000);
    }
    poke(&["tune", "TV", "5"]);
    // 112 s: PTV's shows on the third set, one after another, cut short.
    until(112);
    println!("PTV's shows");
    pms(&["bump", "news", "TV 3"]);
    // 122 s: the tank rises by two: the alarm, the news flash (the second set cut to Number One for it), and the card that fills.
    until(122);
    println!("somebody went");
    stage(46.0);
    until(140);
    // "throne" alone is the homage on a toilet: the show is "show-throne".
    pms(&["bump", "show-throne", "TV 3"]);
    // 150 s: every kind of card, as the settings' Try buttons send them.
    until(150);
    println!("every kind of card");
    for kind in ["standard", "pimped", "ptv-fill", "ptv-drain"] {
        pms(&["card", kind]);
        pause(5000);
    }
    pms(&["bump", "crib", "TV 3"]);
    // 175 s: the flush: its alarm, the homage, and the card that drains.
    until(175);
    println!("the flush");
    stage(3.0);
    // 185 s: the settings window, on its General page, for ten seconds, and closed as its close button does.
    until(185);
    let gui = dir.join("pms-gui.exe");
    if let Ok(mut window) = Command::new(&gui).arg(&config).arg("--page=general").spawn() {
        println!("the settings window");
        pause(10_000);
        quietly(Path::new("taskkill"), &["/PID", &window.id().to_string()]);
        let until = Instant::now() + Duration::from_secs(10);
        while window.try_wait().ok().flatten().is_none() && Instant::now() < until {
            pause(250);
        }
        if window.try_wait().ok().flatten().is_none() {
            println!("warning: the settings window didn't close, so it didn't write its profile");
            let _ = window.kill();
        }
    }
    pms(&["bump", "metal", "TV 3"]);
    // 210 s: the first set back to the console. Then everyday running, for the rest of the time asked for.
    until(210);
    poke(&["press", "TV", "game"]);
    until(seconds);

    println!("writing the profiles");
    if !quietly(&cli, &["pgo-dump"]) {
        println!("warning: the TAP didn't write its profile (was it the instrumented one?)");
    }
    quietly(&cli, &["daemon", "stop"]);
    let _ = d.wait();
    // The daemon let go of the console, which ends with it, writing its profile as it goes; and its game with that.
    if game && !PIMPBOX_EXES.iter().all(|exe| gone(exe, Duration::from_secs(15))) {
        println!("warning: the PIMPBOX didn't end with the daemon, so it may not have written its profile");
    }
    if lab_ok && !registered {
        quietly(&lab, &["unregister"]);
    }
    if was_running {
        // Its own TAP goes back into explorer before it starts again, in place of the instrumented one (it would swap its own in by
        // itself, but only once it noticed).
        let normal = running.unwrap_or_else(|| root().join("target").join("release").join("pmsd.exe"));
        if !quietly(&normal.with_file_name("pms.exe"), &["inject"]) {
            println!("warning: couldn't put the usual TAP back into explorer; the daemon swaps it in when it starts");
        }
        // On its own: nothing of this console's, which would keep whatever reads it waiting, and fail its writes once that's gone.
        let alone = || std::process::Stdio::null();
        match Command::new(&normal).stdin(alone()).stdout(alone()).stderr(alone()).spawn() {
            Ok(_) => println!("started {} again", normal.display()),
            Err(e) => println!("couldn't start {} again: {e}", normal.display()),
        }
    } else {
        // With no daemon to drive it, the instrumented TAP lets go of the taskbar; the next daemon puts its own in.
        quietly(&cli, &["detach"]);
    }
    Ok(())
}

/// What Number One's server would answer, with the urine tank at `urine` percent: the rest of what a look asks for (tlcp.rs's
/// ITEMS) as it was once, the station's clock with its signal, and a position and velocity a station could have, all stamped
/// now (the hours of the year, from 24 on the first of January, in UTC), so that the sky over it is worked out too.
fn staged_iss(urine: f64) -> String {
    staged_iss_at(urine, std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) as i64)
}

/// The station's stamp for `now` (seconds since 1970): the hours of the year, from 24 on the first of January, in UTC.
fn iss_stamp(now: i64) -> f64 {
    let days = now.div_euclid(86_400);
    // The year it is (the days from 1970 to a date, the other way about: Howard Hinnant's civil_from_days).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let year = yoe + era * 400 + i64::from(mp >= 10);
    // And the days from 1970 to its first of January (days_from_civil).
    let y = year - 1;
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + 306;
    let first = era * 146_097 + doe - 719_468;
    24.0 + (now - first * 86_400) as f64 / 3600.0
}

/// `staged_iss`, as of `now`.
fn staged_iss_at(urine: f64, now: i64) -> String {
    let stamp = iss_stamp(now);
    let items: [String; 11] = [
        format!("{urine}"),
        "32".into(),
        "81.42".into(),
        "66.69".into(),
        "27789650398".into(),
        "-4500.0".into(),
        "3500.0".into(),
        "3000.0".into(),
        "5478.0".into(),
        "3913.0".into(),
        "3652.0".into(),
    ];
    let mut out = String::from("CONOK,Spgotraining,50000,0,*\r\nSERVNAME,Lightstreamer HTTP Server\r\nCLIENTIP,203.0.113.7\r\nCONS,unlimited\r\nSUBOK,1,11,3\r\nCONF,1,unlimited,filtered\r\n");
    for (i, value) in items.iter().enumerate() {
        out.push_str(&format!("U,1,{},{value}|{stamp}|24\r\n", i + 1));
    }
    out.push_str("LOOP,15000\r\n");
    out
}

/// The running daemon's exe, if one runs (to start the same one again after the training).
fn running_daemon() -> Option<PathBuf> {
    let out = Command::new("powershell")
        .args(["-NoProfile", "-Command", "(Get-Process pmsd -ErrorAction SilentlyContinue | Select-Object -First 1).Path"])
        .output()
        .ok()?;
    let path = PathBuf::from(String::from_utf8_lossy(&out.stdout).trim());
    // One a build moved aside (free) comes back as the build that took its place.
    let path = if path.extension().is_some_and(|x| x == "old") { path.with_extension("exe") } else { path };
    path.is_file().then_some(path)
}

/// llvm-profdata, from the toolchain's llvm-tools.
fn profdata() -> Result<PathBuf> {
    let sysroot = Command::new("rustc").args(["--print", "sysroot"]).current_dir(root()).output().map_err(|e| format!("rustc: {e}"))?;
    let sysroot = PathBuf::from(String::from_utf8_lossy(&sysroot.stdout).trim());
    let host = Command::new("rustc").arg("-vV").current_dir(root()).output().map_err(|e| format!("rustc: {e}"))?;
    let host = String::from_utf8_lossy(&host.stdout).lines().find_map(|l| l.strip_prefix("host: ")).map(str::to_string).ok_or("rustc names no host")?;
    let profdata = sysroot.join("lib").join("rustlib").join(&host).join("bin").join("llvm-profdata.exe");
    if profdata.exists() { Ok(profdata) } else { Err("llvm-profdata not found; run: rustup component add llvm-tools".into()) }
}

/// Whether anything was recorded into `profiles`.
fn recorded(profiles: &Path) -> bool {
    std::fs::read_dir(profiles).map(|d| d.filter_map(|e| e.ok()).any(|e| e.path().extension().is_some_and(|x| x == "profraw"))).unwrap_or(false)
}

/// What's in `profiles`, merged into `kept`, beside a note of the compiler that recorded it.
fn merge(profdata: &Path, profiles: &Path, kept: &Path) -> Result {
    std::fs::create_dir_all(kept.parent().unwrap()).map_err(|e| e.to_string())?;
    run(Command::new(profdata).arg("merge").arg("-o").arg(kept).arg(profiles))?;
    let compiler = compiler()?;
    std::fs::write(kept.with_extension("profdata.txt"), format!("{compiler}\n")).map_err(|e| e.to_string())?;
    println!("kept the profile: {} (recorded with {compiler})", kept.display());
    Ok(())
}

fn pgo_merge() -> Result {
    step("PGO: merging the profiles");
    let profdata = profdata()?;
    if !recorded(&profiles_dir()) {
        return Err(format!("nothing recorded in {}; cargo xtask pgo-train first", profiles_dir().display()));
    }
    merge(&profdata, &profiles_dir(), &kept_profile())?;
    if recorded(&pimpbox_profiles_dir()) {
        merge(&profdata, &pimpbox_profiles_dir(), &kept_pimpbox_profile())
    } else {
        println!("warning: the PIMPBOX recorded nothing; {} stays as it was", kept_pimpbox_profile().display());
        Ok(())
    }
}

fn pgo_build() -> Result {
    step("PGO: optimised build");
    let kept = kept_profile();
    if !kept.exists() {
        return Err(format!("no profile at {}; cargo xtask pgo first", kept.display()));
    }
    check_compiler(&kept)?;
    free();
    let mut cmd = cargo();
    release_profile(&mut cmd)
        .env("RUSTFLAGS", format!("-Cprofile-use={}", kept.display()))
        .args(["build", "--release", JSON, "-p", "pms", "-p", "pms-gui", "-p", "pms-tap", "-p", "pms-twatch", "-p", "pms-fetch"]);
    run(&mut cmd)?;
    doom(true)
}

fn pgo(seconds: u64) -> Result {
    pgo_instrument()?;
    pgo_train(seconds)?;
    pgo_merge()?;
    pgo_build()
}

#[cfg(test)]
mod tests {
    use super::{handlers, iss_stamp, launches, staged_iss_at};

    #[test]
    fn the_staged_telemetry_is_stamped_as_the_station_stamps() {
        // A real look's, 2026-11-17 at 15:20 GMT: its clock said 7719.347 (tlcp.rs's FIXTURE).
        assert!((iss_stamp(1_794_928_800) - 7719.333).abs() < 0.01, "{}", iss_stamp(1_794_928_800));
        assert_eq!(iss_stamp(1_767_225_600), 24.0, "the first of January 2026, at midnight");
        let staged = staged_iss_at(46.0, 1_794_928_800);
        assert!(staged.contains("\r\nU,1,1,46|7719.33") && staged.contains("\r\nU,1,11,3652.0|") && staged.ends_with("LOOP,15000\r\n"), "{staged}");
    }

    #[test]
    fn what_starts_a_program_another_way_than_pms_spawn_is_found() {
        assert!(launches("let c = std::process::Command::new(exe).spawn();"));
        assert!(launches("    Command::new(\"explorer.exe\")"));
        assert!(launches("let r = unsafe { ShellExecuteW(None, w!(\"open\"), &uri, None, None, SW_SHOWNORMAL) };"));
        assert!(launches("CreateProcessW(app, line, null(), null(), 1, 0, null(), null(), &si, &mut pi);"), "and with no environment at that");
        // The door itself isn't one, nor is a mention in a comment; but another beside it on the line still is.
        assert!(!launches("let command = pms_spawn::Command::new(exe).stdin(pms_spawn::Stdio::Piped);"));
        assert!(!launches("// as std::process::Command::new would"));
        assert!(launches("pms_spawn::apart(|| std::process::Command::new(&exe).spawn()); let c = pms_spawn::Command::new(exe);"));
    }

    #[test]
    fn a_handler_without_its_guard_is_found() {
        let guarded = "el.Tapped(&TappedEventHandler::new(move |_, _| crate::guard(|| {\n    Ok(())\n})))\n";
        assert_eq!(handlers(guarded), (1, vec![]));
        let spelled_out = "x.Completed(&TypedEventHandler::<IInspectable, Args>::new(move |_, _| crate::guard(|| Ok(()))))\nlet h = DispatchedHandler::new(|| crate::guard(|| Ok(())));\n";
        assert_eq!(handlers(spelled_out), (2, vec![]));

        let bare = "let a = 1;\nel.Tapped(&TappedEventHandler::new(move |_, _| {\n    Ok(())\n}))\nlet h = EventHandler::<IInspectable>::new(|_, _| {\n    Ok(())\n});\n";
        assert_eq!(handlers(bare), (2, vec![2, 5]), "by line");
        // Its own guard, by another name, isn't the one that's looked for; and a comment's mention isn't a handler.
        assert_eq!(handlers("PointerEventHandler::new(|_, _| guard(|| Ok(())))"), (1, vec![1]));
        assert_eq!(handlers("// like PointerEventHandler::new(|_, _| { .. })\nfn handler() {}\n"), (0, vec![]));
    }
}
