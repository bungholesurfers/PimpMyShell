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

mod earth;
mod ktime;
mod ktime_etw;
mod look;
mod rock;
mod room;
mod sweep;

use sweep::JSON;

const USAGE: &str = "\
cargo xtask <task>:
  build [--no-rock]    release build of every exe and the TAP: target/release. ROCK (pms-rock.exe, the PIMPBOX's Cro-Mag
                       Rally) is C and C++, and wants Visual Studio's compiler and CMake: --no-rock builds the rest
  check [--no-rock]    clippy (warnings are errors) and the tests, the PIMPBOX's own too; that every handler in the TAP
                       runs through its guard; that what's built, installed, ended before an update and zipped agree, and
                       that nothing a release installed is left behind; and ROCK built, importing only what it may
  rock [--reindex]     ROCK alone: its pinned source fetched into target/rock-src, patched, built into target/poom/release,
                       and its imports and defences checked. --reindex first writes each patch's index lines and hunk
                       headers as it applies (after a patch is changed by hand)
  installer [--no-build] [--pgo] [--install]
                       build the release exes (unless --no-build; with --pgo, the optimised build from the kept
                       profile), package them with Inno Setup 6 into target/installer/pms-setup-VERSION.exe,
                       and with --install install it silently over the installed copy
  pgo [SECONDS]        the whole PGO pass: pgo-instrument, pgo-train, pgo-merge, pgo-build (about 20 minutes)
  pgo-instrument       the instrumented build (the daemon, the TAP, pms-fetch, the settings, Twatch TV's player,
                       NOVIDEO's tracers, and the PIMPBOX's) into target/pgo-instrumented
  pgo-train [SECONDS]  runs it on this taskbar for SECONDS (default 240, and about 325 at least) with
                       pgo/pms_config_pgo_training.toml:
                       every kind of meter, three TVs (THC's box crashing, PTV's shows, a news flash and a flush from a
                       staged tank, Number One's park, the Media Pimper's picture), Twatch TV on a stand-in stream from
                       this PC, the hot-mic alert, notifications and every kind of card, every page of the settings,
                       NOVIDEO tracing a stand-in for Lena, channel 1 with a stand-in player's song (played quietly),
                       H$N, Twaterama, Freedoom fetched (through your proxy, as your settings say) and played in the
                       PIMPBOX; then nearly two minutes more drawing on the processor. A running
                       daemon is stopped first and started again after. Leave the PC alone meanwhile.
  pgo-merge            merge what it recorded into pgo/pms.profdata and pms-pimpbox/pgo/pimpbox.profdata (needs: rustup
                       component add llvm-tools)
  pgo-build            the optimised release build from those: target/release
  art                  render the icons and the installer's pictures (pms-art): assets/icon, installer/art
  earth                PTV's Earth: NASA's maps (the day's, the water's, the night's lights) fetched pinned into
                       target/earth-src and made into the cube maps the daemon draws it from: assets/earth
  room                 the room Jetsung Wang's jacket reflects (pms-livinginabox), traced here as a user's PC traces it, to look
                       at: Lena fetched pinned into target/room-src, and the map and a picture of its faces written there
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
  sweep [--days N] [--max-gb N] [--now] [--dry-run]
                       removes what Cargo left in target that nothing uses: units no build has used for N days (default
                       7), those an older compiler made, rustc's incremental caches of crates not compiled since, and with
                       --max-gb, the least recently used until target's that small, but for what was used within the hour
                       unless --now's given. Only Cargo's hashed units and caches,
                       never the exes copied up to target/release. build, check, installer and the pgo tasks do it after
                       themselves, with 7 days; --dry-run lists what would go
  approval-key FILE    makes the key a version that installs itself has to be approved with, into FILE, sealed with a passphrase
                       you're asked for (pms-approve). Once, on your own PC; keep a copy of it elsewhere
  approve --check VERSION
                       before a release is installed to be tried: whether GitHub built it of the source that's here. Needs no key,
                       and leaves the installer it looked at in target/checked, to install that one
  approve VERSION FILE [FOLDER]
                       approves a published release to install itself, with that key: checks it, and that it's the copy that
                       was tried (the installed one, or the one in FOLDER), shows it, asks for the passphrase, and writes
                       update/vVERSION.sig, to commit with update/stable.txt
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
            // An empty text is one left untranslated on purpose (one ending in an escaped quote isn't).
            let value = kept.split_once('=').map_or("", |(_, v)| v.trim());
            if value == "\"\"" || value == "''" {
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
const SHIPPED: &[&str] = &["pmsd.exe", "pms.exe", "pms-studio.exe", "pms-gui.exe", "pms_tap.dll", "pms-pimpbox.exe", "pms-poom.exe", "pms-rock.exe", "pms-twatch.exe", "pms-fetch.exe", "pms-novideo.exe", "pms-novideo-gpu.exe", "pms-twaterama.exe", "pms-ears.exe"];
/// What the PIMPBOX's workspace makes: the console, and its game.
const PIMPBOX_EXES: [&str; 2] = ["pms-pimpbox.exe", "pms-poom.exe"];
/// The packages that make the rest of what ships (`SHIPPED`), for every build of them, everyday or optimised: one list, so that
/// an exe added to one build isn't left out of the other.
const SHIPPED_PACKAGES: [&str; 18] = ["-p", "pms", "-p", "pms-gui", "-p", "pms-tap-dll", "-p", "pms-twatch", "-p", "pms-fetch", "-p", "pms-novideo", "-p", "pms-novideo-gpu", "-p", "pms-twaterama", "-p", "pms-ears"];

type Result<T = ()> = std::result::Result<T, String>;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let rest: Vec<&str> = args.iter().skip(1).map(String::as_str).collect();
    let task = args.first().map(String::as_str);
    if rest.contains(&"--no-rock") {
        rock::skip();
    }
    let result = match task {
        Some("build") => build(),
        Some("check") => check(),
        Some("rock") => rock::task(&rest),
        Some("lang") => lang(&rest),
        Some("art") => art(),
        Some("earth") => earth::task(),
        Some("room") => room::task(),
        Some("ktime") => ktime::ktime(&rest),
        Some("installer") => installer(rest.contains(&"--no-build"), rest.contains(&"--pgo"), rest.contains(&"--install")),
        Some("pgo") => seconds(&rest).and_then(pgo),
        Some("pgo-instrument") => pgo_instrument(),
        Some("pgo-train") => seconds(&rest).and_then(pgo_train),
        Some("pgo-merge") => pgo_merge(),
        Some("pgo-build") => pgo_build(),
        Some("sweep") => sweep::task(&rest),
        Some("look") => look::task(&rest),
        Some("approval-key") => approve_tool("key", &rest, 1..=1),
        Some("approve") if rest.first() == Some(&"--check") => approve_tool("check", &rest[1..], 1..=1),
        Some("approve") => approve_tool("sign", &rest, 2..=3),
        Some("help" | "--help" | "-h") | None => {
            print!("{USAGE}{}", look::USAGE);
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

/// Builds pms-approve and runs it, at this console: its passphrase is typed there.
fn approve_tool(what: &str, rest: &[&str], takes: std::ops::RangeInclusive<usize>) -> Result {
    if !takes.contains(&rest.len()) {
        return Err(format!("cargo xtask help says what {} takes", if what == "key" { "approval-key" } else { "approve" }));
    }
    run(cargo().args(["build", "--release", "--locked", "--quiet", "-p", "pms-approve"]))?;
    // Not in the workspace's folder: a file named on the command line is where it was named from.
    let status = Command::new(root().join("target/release/pms-approve.exe")).arg(what).args(rest).status().map_err(|e| format!("pms-approve: {e}"))?;
    if status.success() { Ok(()) } else { Err(if what == "check" { "don't install it" } else { "nothing was approved or made" }.into()) }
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

/// Runs `cmd` beside something else: what it says goes in `said`, for when that's done, rather than among what that says.
fn run_beside(cmd: &mut Command, said: &mut Vec<u8>) -> Result {
    use std::io::{BufRead, Write};
    let shown = format!("{} {}", cmd.get_program().to_string_lossy(), cmd.get_args().filter(|a| *a != JSON).map(|a| a.to_string_lossy()).collect::<Vec<_>>().join(" "));
    let _ = writeln!(said, "> {shown}");
    let wrong = |e: std::io::Error| format!("{shown}: {e}");
    let (out, into) = std::io::pipe().map_err(wrong)?;
    let mut child = cmd.stdout(into.try_clone().map_err(wrong)?).stderr(into).spawn().map_err(wrong)?;
    // The pipe's other end is the child's alone, or there'd be no end to it.
    cmd.stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    for line in std::io::BufReader::new(out).split(b'\n').map_while(std::result::Result::ok) {
        let text = String::from_utf8_lossy(&line);
        if text.starts_with("{\"reason\":") {
            sweep::note(&text);
        } else {
            said.extend_from_slice(&line);
            said.push(b'\n');
        }
    }
    let status = child.wait().map_err(wrong)?;
    if status.success() { Ok(()) } else { Err(format!("{shown}: {status}")) }
}

/// The steps so far, and when each began.
static STEPS: std::sync::Mutex<Vec<(String, std::time::Instant)>> = std::sync::Mutex::new(Vec::new());

fn step(name: &str) {
    println!("\n== {name}");
    STEPS.lock().unwrap().push((name.to_string(), std::time::Instant::now()));
}

/// How long each step took, the ones that took any time.
fn took() {
    let steps = STEPS.lock().unwrap();
    let ends = steps.iter().skip(1).map(|(_, at)| *at).chain([std::time::Instant::now()]);
    let each: Vec<String> = steps.iter().zip(ends).map(|((name, at), end)| (name, end.duration_since(*at).as_secs_f32())).filter(|(_, s)| *s >= 1.0).map(|(name, s)| format!("{name} {s:.0} s")).collect();
    if let Some((_, first)) = steps.first() {
        println!("\n{:.0} s: {}", first.elapsed().as_secs_f32(), each.join(", "));
    }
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
    run(cargo().args(["build", "--release", JSON]).args(SHIPPED_PACKAGES))?;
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
            check_profile(&kept)?;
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
    // ROCK, the PIMPBOX's other game: C and C++, under its own licence, built by CMake into target/poom/release beside the
    // console, and put with the rest from there.
    if let Some(rock) = rock::build()? {
        let to = root().join("target").join("release").join("pms-rock.exe");
        std::fs::copy(&rock, &to).map_err(|e| format!("{}: {e}", to.display()))?;
    }
    shipped_built()
}

/// Every build ends with all that ships: one left out of a build fails here, not in a release's packaging. (Not ROCK, with
/// --no-rock.)
fn shipped_built() -> Result {
    let dir = root().join("target").join("release");
    match SHIPPED.iter().filter(|n| !(rock::skipped() && **n == "pms-rock.exe")).find(|n| !dir.join(n).exists()) {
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
    threads_kept()?;
    step("helpers");
    helpers_through_the_door()?;
    step("what ships");
    shipped_lists_agree()?;
    updates_can_be_tried_and_trusted()?;
    step("clippy");
    run(cargo().args(["clippy", "--release", JSON, "--workspace", "--all-targets", "--", "-D", "warnings"]))?;
    step("building the tests");
    run(cargo().args(["test", "--release", JSON, "--workspace", "--no-run"]))?;
    step("tests");
    // pms's are most of them, for a minute and a half, and the last few of those leave the processor with little to do: the rest run
    // beside them, said once they're done.
    let tests = sweep::tests();
    if tests.is_empty() {
        return Err("Cargo said of no tests it built".into());
    }
    let (ours, others): (Vec<_>, Vec<_>) = tests.into_iter().partition(|(_, dir)| dir.file_name().is_some_and(|n| n == "pms"));
    let beside = std::thread::spawn(move || {
        let mut said = Vec::new();
        let went = others.iter().try_for_each(|(exe, dir)| run_beside(Command::new(exe).current_dir(dir), &mut said)).and_then(|()| tests_beside(&mut said));
        (went, said)
    });
    let went = ours.iter().try_for_each(|(exe, dir)| run(Command::new(exe).current_dir(dir)));
    let (others, said) = beside.join().unwrap_or_else(|e| std::panic::resume_unwind(e));
    {
        use std::io::Write;
        let _ = std::io::stdout().lock().write_all(&said);
    }
    went.and(others)?;
    // ROCK: built, and its imports checked (kernel32, user32, gdi32 and opengl32 only), which is the network scan's stand-in
    // for C: the scan above reads Rust.
    rock::build()?;
    took();
    Ok(())
}

/// The rest of the tests, said in `said`: the examples in the documentation, and the PIMPBOX's.
fn tests_beside(said: &mut Vec<u8>) -> Result {
    run_beside(cargo().args(["test", "--release", "--workspace", "--exclude", "pms-tap-dll", "--doc"]), said)?;
    // The PIMPBOX is a workspace of its own, which the two above never see. Both are for what's ours in it, the console, its
    // boot animation and the game's program. The engine is somebody else's code, kept as it came: it has its warnings, and its tests are for
    // where it came from (they want `fmemopen`, and a module of C to compare with that isn't here), so they don't build on
    // Windows. It's still compiled, as what the console's made of.
    run_beside(pimpbox().args(["clippy", "--release", JSON]).args(PIMPBOX_OURS).args(["--no-deps", "--all-targets", "--target-dir"]).arg(pimpbox_target()).args(["--", "-D", "warnings"]), said)?;
    run_beside(pimpbox().args(["test", "--release", JSON, "--no-run"]).args(PIMPBOX_OURS).arg("--target-dir").arg(pimpbox_target()), said)?;
    run_beside(pimpbox().args(["test", "--release"]).args(PIMPBOX_OURS).arg("--target-dir").arg(pimpbox_target()), said)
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
const NETWORK_FILES: &[&str] = &["pms/src/net.rs", "pms/src/relay.rs", "pms-twatch/src/net.rs", "pms-twatch/src/winrt.rs", "pms-fetch/src/main.rs", "pms-fetch/src/broker.rs", "pms-fetch/src/relay.rs", "pms/src/outage.rs"];
/// Tools for trying things, never shipped, that serve this PC alone: they listen on 127.0.0.1 and reach nothing, so nothing of
/// theirs goes online and they aren't on the Network page. The check holds them to it: every address one listens on is
/// 127.0.0.1's, and it connects to nothing.
const LOOPBACK_TOOLS: &[&str] = &["pms-twatch/examples/stand_in_stream.rs"];
const NETWORK_CALLS: &[&str] = &["ureq::", "TcpStream", "UdpSocket", "TcpListener", "socket2", "AdaptiveMediaSource", "WinHttp", "InternetOpen", "URLDownloadToFile", "HttpClient", "reqwest", "WSASocket", "ResolveIpNetEntry2", "SendARP", "IcmpSendEcho"];

/// Our crates' folders, as the workspace has them, and the PIMPBOX's, in their own: not xtask, and not those in `but`. From the
/// workspace itself, so that a new crate is looked at by the checks from the day it's there.
fn crates(but: &[&str]) -> Result<Vec<String>> {
    let manifest = std::fs::read_to_string(root().join("Cargo.toml")).map_err(|e| format!("Cargo.toml: {e}"))?;
    let members = manifest.lines().find_map(|l| l.strip_prefix("members = [")).ok_or("Cargo.toml has no `members = [` line")?;
    let ours = members.split('"').skip(1).step_by(2).filter(|m| !m.contains('/') && *m != "xtask");
    Ok(ours.chain(["pms-pimpbox/src", "pms-pimpbox/boot/src", "pms-pimpbox/poom/src"]).filter(|m| !but.contains(m)).map(str::to_string).collect())
}

fn network_in_its_place() -> Result {
    let (mut found, mut wide) = (Vec::new(), Vec::new());
    let mut files = Vec::new();
    for top in crates(&[])? {
        rust_files(&root().join(top), &mut files);
    }
    for file in &files {
        let shown = file.strip_prefix(root()).unwrap_or(file).to_string_lossy().replace('\\', "/");
        let text = std::fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
        let alone = LOOPBACK_TOOLS.contains(&shown.as_str());
        for (n, line) in text.lines().enumerate() {
            let code = line.split("//").next().unwrap_or_default();
            if alone {
                if (code.contains("bind(") && !code.contains("bind(\"127.0.0.1:")) || code.contains("connect(") {
                    wide.push(format!("{shown}:{}: {}", n + 1, code.trim()));
                }
                continue;
            }
            if let Some(call) = NETWORK_CALLS.iter().find(|c| code.contains(*c))
                && !NETWORK_FILES.contains(&shown.as_str())
            {
                found.push(format!("{shown}:{}: {call}", n + 1));
            }
        }
    }
    if !wide.is_empty() {
        return Err(format!("these are to serve this PC alone (LOOPBACK_TOOLS in xtask): listening only on 127.0.0.1, connecting to nothing:
  {}", wide.join("
  ")));
    }
    if !found.is_empty() {
        return Err(format!(
            "these reach the network from a file that isn't known to: put what they do on the Network page (pms::net::USES and copy::programs, and whether the proxy carries it), then add the file to NETWORK_FILES in xtask:\n  {}",
            found.join("\n  ")
        ));
    }
    println!("{} files looked at; only {} reach the network, and {} serve this PC alone", files.len(), NETWORK_FILES.join(", "), LOOPBACK_TOOLS.join(", "));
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

/// Every thread started in Explorer costs it for good: NVIDIA's user-mode graphics driver keeps 184 bytes of Explorer's heap for
/// each one, never freed when the thread ends. So the TAP waits and works on
/// later.rs's two threads, and starts no other but these, which last as long as the TAP or a TV's feed: how many each file may
/// start. This fails on any more, anywhere in the TAP.
const THREADS_KEPT: &[(&str, usize)] = &[("pms-tap/src/later.rs", 1), ("pms-tap/src/lib.rs", 2), ("pms-tap/src/server.rs", 1), ("pms-tap/src/screen.rs", 1)];

fn threads_kept() -> Result {
    let mut files = Vec::new();
    rust_files(&root().join("pms-tap"), &mut files);
    let mut found = Vec::new();
    for file in &files {
        let shown = file.strip_prefix(root()).unwrap_or(file).to_string_lossy().replace('\\', "/");
        let text = std::fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
        let started: Vec<usize> = text
            .lines()
            .enumerate()
            .filter(|(_, line)| {
                let code = line.split("//").next().unwrap_or_default();
                code.contains("thread::spawn") || code.contains("thread::Builder")
            })
            .map(|(n, _)| n + 1)
            .collect();
        let may = THREADS_KEPT.iter().find(|(f, _)| *f == shown).map_or(0, |(_, n)| *n);
        if started.len() > may {
            found.push(format!("{shown}: {} thread(s) started (lines {}), {may} allowed", started.len(), started.iter().map(|n| n.to_string()).collect::<Vec<_>>().join(", ")));
        }
    }
    if !found.is_empty() {
        return Err(format!("each thread started in Explorer costs it for good: wait or work with crate::later::after(), every() or picture() instead:\n  {}", found.join("\n  ")));
    }
    println!("{} files looked at; the TAP starts no thread but the ones it keeps", files.len());
    Ok(())
}

/// A helper is started through pms-spawn (`pms_spawn::Command`), which makes its environment from a short list (its
/// environment.rs) and can't hand on this process's. Anything else that starts a program hands it this process's whole
/// environment, which is yours, with whatever key, token or proxy is in it. That's as it should be for a program of yours
/// (Explorer, Notepad, the browser, an installer) and for PimpMyShell's own windows and daemon, which are counted here, file
/// by file, with what they are. One more of them, or one in a file that isn't here, fails the check: that's the reminder to
/// start a helper through pms-spawn, not a count to quietly raise.
const LAUNCHES: &[(&str, usize, &str)] = &[
    ("pms-gui/src/main.rs", 1, "the settings of the version that runs, handed over to"),
    ("pms-gui/src/model.rs", 8, "Explorer (a folder, a file, a link), the daemon, the settings again (the other look, the welcome)"),
    ("pms-gui/src/winui.rs", 1, "the settings again, at Twatch TV's page"),
    ("pms-pimpbox/engine/src/doom/i_system.rs", 2, "the engine's own, as it came (zenity, on Linux): the game may start nothing, and is told -nogui"),
    ("pms/src/daemon.rs", 2, "the settings (welcome, what's new); the watchdog's drill"),
    ("pms/src/explorer.rs", 1, "Explorer, restarted"),
    ("pms/src/handover.rs", 1, "a later version's supervisor"),
    ("pms/src/main.rs", 3, "the daemon and the settings, from the command line; and the version that runs's own command line"),
    ("pms/src/notices.rs", 3, "Explorer (a file), Notepad"),
    ("pms/src/novideo.rs", 1, "NOVIDEO's window, which is the settings' program (pms-gui --novideo)"),
    ("pms/src/rehearsal.rs", 1, "a version about to be switched to, each of its programs, to see that Windows lets it start: it ends at once"),
    ("pms/src/speaks.rs", 1, "the tests' own program again, for a test that changes the language, in a process of its own"),
    ("pms/src/supervisor.rs", 2, "the daemon itself, supervised; and the installed supervisor, where a version's own is started by hand"),
    ("pms/src/toasts.rs", 3, "whatever opens a notification's link: yours to choose"),
    ("pms/src/tray.rs", 3, "the settings, their questions, Notepad"),
    ("pms/src/tv.rs", 1, "the settings, at a TV's page"),
    ("pms/src/twatch/mod.rs", 1, "the browser, for a channel's page"),
    ("pms/src/update.rs", 1, "the installer"),
    ("pms/src/watchdog.rs", 1, "Explorer, after a crash that Windows didn't bring it back from"),
    ("pms-twaterama/src/film.rs", 1, "ffmpeg, to film it for a look, which only its command line asks for (`--film`)"),
];
/// What starts a program some other way than pms-spawn's.
const LAUNCH_CALLS: &[&str] = &["Command::new(", "CreateProcess", "ShellExecute", "WinExec"];

/// What's built, what's installed, what the installer ends before it replaces it, and what the portable zip holds: four lists
/// kept by hand (`SHIPPED`; installer/pms.iss's `[Files]` and its `EndOurs`; release.yml's `$files`), which have to agree. One
/// the installer doesn't end can be running, and the update then fails on a file it can't replace. And whatever any release
/// put in the program's folder is either put there still or taken away (`[InstallDelete]`), so that nothing's left behind.
fn shipped_lists_agree() -> Result {
    let iss = std::fs::read_to_string(root().join("installer").join("pms.iss")).map_err(|e| format!("installer/pms.iss: {e}"))?;
    let workflow = std::fs::read_to_string(root().join(".github").join("workflows").join("release.yml")).map_err(|e| format!("release.yml: {e}"))?;
    let shipped: std::collections::BTreeSet<&str> = SHIPPED.iter().copied().collect();
    let mut wrong = Vec::new();
    let built: std::collections::BTreeSet<String> = section(&iss, "Files").filter_map(|l| quoted_after(l, "Source: \"{#Bin}\\")).collect();
    if built.iter().map(String::as_str).ne(shipped.iter().copied()) {
        wrong.push(format!("installer/pms.iss installs {built:?} from the build, and xtask's SHIPPED is {shipped:?}"));
    }
    let ended: std::collections::BTreeSet<String> = iss.lines().filter_map(|l| l.trim().strip_prefix("EndOurs('").or_else(|| l.trim().strip_prefix("if EndOurs('"))).filter_map(|r| r.split_once('\'')).map(|(name, _)| name.to_string()).collect();
    for exe in shipped.iter().filter(|n| n.ends_with(".exe")).filter(|n| !ended.contains(**n)) {
        wrong.push(format!("installer/pms.iss doesn't end {exe} before it replaces it (StopPimpMyShell's EndOurs)"));
    }
    let portable: std::collections::BTreeSet<String> = workflow.lines().find(|l| l.trim_start().starts_with("$files = ")).map(|l| l.split('\'').skip(1).step_by(2).filter_map(|f| f.strip_prefix("target\\release\\")).map(str::to_string).collect()).unwrap_or_default();
    if portable.iter().map(String::as_str).ne(shipped.iter().copied()) {
        wrong.push(format!("release.yml's portable zip has {portable:?}, and xtask's SHIPPED is {shipped:?}"));
    }
    // Every release's: what's installed now, or taken away as the install starts. Only where the tags are here (not a CI checkout).
    let now: std::collections::BTreeSet<String> = installed(&iss).chain(section(&iss, "InstallDelete").filter_map(|l| quoted_after(l, "Name: \"{app}\\"))).collect();
    let tags = Command::new("git").current_dir(root()).args(["tag", "--list", "v*"]).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    for tag in tags.lines().map(str::trim).filter(|t| !t.is_empty()) {
        let Ok(then) = Command::new("git").current_dir(root()).args(["show", &format!("{tag}:installer/pms.iss")]).output() else { continue };
        if !then.status.success() {
            continue;
        }
        for name in installed(&String::from_utf8_lossy(&then.stdout)).filter(|n| !now.contains(n)) {
            wrong.push(format!("{tag} installed {name}, which isn't installed now, nor taken away by [InstallDelete]"));
        }
    }
    // What it keeps, and puts back if an install fails (`IsOurs`), is all of that.
    let kept: std::collections::BTreeSet<String> = iss.lines().skip_while(|l| !l.starts_with("function IsOurs(")).skip(1).take_while(|l| l.trim() != "end;").flat_map(|l| l.split('\'').skip(1).step_by(2)).flat_map(|names| names.split('|')).filter(|name| !name.is_empty()).map(str::to_string).collect();
    let now: std::collections::BTreeSet<String> = now.iter().map(|name| name.to_lowercase()).collect();
    if kept != now {
        let apart: Vec<&String> = kept.symmetric_difference(&now).collect();
        wrong.push(format!("installer/pms.iss's IsOurs isn't what [Files] installs and [InstallDelete] takes away: {apart:?}"));
    }
    if wrong.is_empty() { Ok(()) } else { Err(wrong.join("\n")) }
}

/// Where each program that ships starts. ROCK's isn't here: it's C++, and is only started to see that Windows lets it.
const MAINS: &[(&str, &str)] = &[
    ("pmsd.exe", "pms/src/bin/pmsd.rs"),
    ("pms.exe", "pms/src/main.rs"),
    ("pms-studio.exe", "pms/src/bin/pms-studio.rs"),
    ("pms-gui.exe", "pms-gui/src/main.rs"),
    ("pms-pimpbox.exe", "pms-pimpbox/src/main.rs"),
    ("pms-poom.exe", "pms-pimpbox/poom/src/main.rs"),
    ("pms-twatch.exe", "pms-twatch/src/main.rs"),
    ("pms-fetch.exe", "pms-fetch/src/main.rs"),
    ("pms-novideo.exe", "pms-novideo/src/main.rs"),
    ("pms-novideo-gpu.exe", "pms-novideo-gpu/src/main.rs"),
    ("pms-twaterama.exe", "pms-twaterama/src/main.rs"),
    ("pms-ears.exe", "pms-ears/src/main.rs"),
];

/// Versions that install themselves (pms's rehearsal.rs, update.rs): every program that ships answers a rehearsal, or a version with one
/// that doesn't would never be switched to; and no release is a build that takes versions signed with the trial's keys.
fn updates_can_be_tried_and_trusted() -> Result {
    let read = |file: &str| std::fs::read_to_string(root().join(file)).map_err(|e| format!("{file}: {e}"));
    let mut wrong = Vec::new();
    for exe in SHIPPED.iter().filter(|n| n.ends_with(".exe") && **n != "pms-rock.exe") {
        let Some((_, main)) = MAINS.iter().find(|(name, _)| name == exe) else {
            wrong.push(format!("{exe} ships, and xtask's MAINS doesn't say where it starts"));
            continue;
        };
        if !["\"--rehearse\"", "rehearsal::if_asked()", "rehearsal::REHEARSE"].iter().any(|how| read(main).is_ok_and(|text| text.contains(how))) {
            wrong.push(format!("{main}: {exe} doesn't answer --rehearse"));
        }
    }
    // (The feature's own line in pms's Cargo.toml, and its example's, are where it's made.)
    let asks = |line: &str| !line.trim_start().starts_with('#') && line.contains("trial") && (line.contains("features") || line.contains("default"));
    for file in crates(&[])?.into_iter().map(|c| format!("{}/Cargo.toml", c.trim_end_matches("/src"))).chain([".github/workflows/release.yml".into(), ".github/workflows/ci.yml".into()]) {
        for (n, line) in read(&file).unwrap_or_default().lines().enumerate().filter(|(_, l)| asks(l) && !l.starts_with("required-features")) {
            wrong.push(format!("{file}:{}: a build that takes the trial's keys is never a release's: {}", n + 1, line.trim()));
        }
    }
    if wrong.is_empty() { Ok(()) } else { Err(wrong.join("\n")) }
}

/// The lines of `iss`'s `[name]` section, but its comments.
fn section<'a>(iss: &'a str, name: &str) -> impl Iterator<Item = &'a str> {
    let head = format!("[{name}]");
    iss.lines().skip_while(move |l| l.trim() != head).skip(1).take_while(|l| !l.trim_start().starts_with('[')).filter(|l| !l.trim_start().starts_with(';'))
}

/// What's quoted in `line` after `before`, to its closing quote: a file's name.
fn quoted_after(line: &str, before: &str) -> Option<String> {
    let rest = &line[line.find(before)? + before.len()..];
    Some(rest[..rest.find('"')?].to_string())
}

/// The names `iss` installs in the program's folder: each file's own, or the one it's given (`DestName`); not one that's only
/// read by the installer (`dontcopy`).
fn installed(iss: &str) -> impl Iterator<Item = String> + '_ {
    section(iss, "Files").filter(|l| l.contains("Source:") && !l.contains("dontcopy")).filter_map(|l| {
        quoted_after(l, "DestName: \"").or_else(|| quoted_after(l, "Source: \"").map(|s| s.rsplit(['\\', '/']).next().unwrap_or(&s).to_string()))
    })
}

fn helpers_through_the_door() -> Result {
    let mut files = Vec::new();
    // Not the tools that never ship, nor pms-spawn, which is the door (looked at below).
    let engine = "pms-pimpbox/engine/src".to_string();
    for top in crates(&["pms-art", "pms-recon", "pms-pgo", "pms-release", "pms-approve", "pms-spawn"])?.into_iter().chain([engine]) {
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

/// The keys only a build made for trying updates out takes (signing.rs's TRIAL_KEYS), whose secret halves anybody knows.
fn trial_keys() -> Result<Vec<String>> {
    let text = std::fs::read_to_string(root().join("pms/src/signing.rs")).map_err(|e| format!("signing.rs: {e}"))?;
    let keys: Vec<String> = text.lines().find(|l| l.starts_with("pub const TRIAL_KEYS")).into_iter().flat_map(|l| l.split('"').skip(1).step_by(2)).map(str::to_string).collect();
    if keys.is_empty() || keys.iter().any(|k| k.len() != 64) { Err("signing.rs's TRIAL_KEYS couldn't be read".into()) } else { Ok(keys) }
}

fn installer(no_build: bool, pgo: bool, install: bool) -> Result {
    if rock::skipped() {
        return Err("the installer ships ROCK (pms-rock.exe): it's built without --no-rock".into());
    }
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
    let keys = trial_keys()?;
    if let Some(trial) = SHIPPED.iter().find(|n| std::fs::read(dir.join(n)).is_ok_and(|b| keys.iter().any(|k| b.windows(k.len()).any(|w| w == k.as_bytes())))) {
        return Err(format!("{trial} is of a build for trying updates out (--features trial), which takes versions anybody could sign: build it again without"));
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
/// on pms.exe: 25,000 of the 25,297 functions recorded the same (the rest are dependencies' that never run), and its
/// release build found no profile for 1,158 functions and another shape for 5, against 1,158 and 2 with LTO on. For the same
/// reason there's no `--target` here: it changes every crate's hash too. Not for the PIMPBOX, whose game came out otherwise.
const NO_LTO: &str = "-Clto=off -Clinker-plugin-lto=no -Cembed-bitcode=no";

/// A release takes every last percent: fat LTO over one codegen unit, and no incremental compilation. And its symbols, kept for reading
/// a crash by, are whole.
fn release_profile(cmd: &mut Command) -> &mut Command {
    cmd.env("CARGO_PROFILE_RELEASE_LTO", "fat").env("CARGO_PROFILE_RELEASE_CODEGEN_UNITS", "1").env("CARGO_PROFILE_RELEASE_INCREMENTAL", "false").env("CARGO_PROFILE_RELEASE_DEBUG", "true")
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

/// Says so when `kept` was recorded with another compiler than this one, which it may not fit, or from other code than what's
/// built now, which it fits less the more that's changed. Its note beside it says what it was recorded with and from (`merge`).
fn check_profile(kept: &Path) -> Result {
    let note = std::fs::read_to_string(kept.with_extension("profdata.txt")).unwrap_or_default();
    let recorded = note.lines().next().map(str::trim).filter(|l| !l.is_empty()).unwrap_or("unknown");
    let compiler = compiler()?;
    if recorded != compiler {
        warn(&format!("{} was recorded with '{recorded}', this build is '{compiler}': it may not apply", kept.display()));
    }
    match note.lines().find_map(|l| l.strip_prefix("source ")) {
        Some(from) if from.trim() == profiled_source(kept)? => {}
        Some(_) => warn(&format!("{} was recorded from other code than this: the more that's changed since, the less it fits (cargo xtask pgo records it again)", kept.display())),
        None => warn(&format!("{} doesn't say what code it was recorded from: it may be older than this (cargo xtask pgo records it again)", kept.display())),
    }
    Ok(())
}

/// A warning, said so that GitHub Actions shows it on the run when it's there.
fn warn(what: &str) {
    if std::env::var_os("GITHUB_ACTIONS").is_some() {
        println!("::warning::{what}");
    } else {
        println!("warning: {what}");
    }
}

/// The crates whose code the main profile measures: what ships and what that's made of, and the training's programs (pms-pgo),
/// which say what it measures; not xtask or the dev tools.
const PROFILED: [&str; 20] = ["pms", "pms-gui", "pms-tap", "pms-tap/dll", "pms-twatch", "pms-twaterama", "pms-fetch", "pms-novideo", "pms-novideo-gpu", "pms-ears", "pms-livinginabox", "pms-skate", "pms-draw", "pms-xaml", "pms-screen", "pms-res", "pms-ui", "pms-lang", "pms-spawn", "pms-pgo"];

/// A SHA-256 of the Rust that `kept` measures, as it is now, for its note: the main profile's crates' src folders, or the
/// PIMPBOX's workspace (but not ROCK's folder, C that has no profile). Every file by its path from the repository and its
/// contents, with LF line ends whatever the checkout has.
fn profiled_source(kept: &Path) -> Result<String> {
    let mut files = Vec::new();
    if kept == kept_pimpbox_profile() {
        source_files(&root().join("pms-pimpbox"), &["target", "rock", "pgo"], &mut files)?;
    } else {
        for krate in PROFILED {
            source_files(&root().join(krate).join("src"), &[], &mut files)?;
        }
    }
    let mut named: Vec<(String, PathBuf)> = files.into_iter().map(|f| (f.strip_prefix(root()).unwrap_or(&f).to_string_lossy().replace('\\', "/"), f)).collect();
    named.sort();
    use sha2::Digest;
    let mut hash = sha2::Sha256::new();
    for (name, path) in named {
        let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let text: Vec<u8> = bytes.iter().enumerate().filter(|&(i, &b)| !(b == b'\r' && bytes.get(i + 1) == Some(&b'\n'))).map(|(_, &b)| b).collect();
        hash.update(name.as_bytes());
        hash.update([0]);
        hash.update((text.len() as u64).to_le_bytes());
        hash.update(&text);
    }
    Ok(hash.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// Every .rs file under `dir`, but not in folders named in `skip`.
fn source_files(dir: &Path, skip: &[&str], into: &mut Vec<PathBuf>) -> Result {
    for entry in std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if !skip.iter().any(|s| entry.file_name() == **s) {
                source_files(&path, skip, into)?;
            }
        } else if path.extension().is_some_and(|x| x == "rs") {
            into.push(path);
        }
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
    // The exes and the TAP, and in the same run what the training does things with (pms-pgo's): those record into the same
    // profile, by the very pms the exes have, which is how fetching a game, in the library, gets measured. And they're beside the
    // fetcher, which is looked for beside whatever fetches.
    let mut cmd = cargo();
    release_profile(&mut cmd).env("RUSTFLAGS", &flags).args(["build", "--release", JSON, "--target-dir", "target/pgo-instrumented"]).args(SHIPPED_PACKAGES).args(["-p", "pms-pgo"]);
    run(&mut cmd)?;
    // The PIMPBOX, a workspace of its own, recording into a folder of its own, and put beside the daemon that starts it.
    let poom = root().join("target").join("pgo-instrumented-poom");
    let mut cmd = cargo();
    release_profile(&mut cmd)
        .current_dir(root().join("pms-pimpbox"))
        // With LTO, unlike the rest: it saves the PIMPBOX's build 20 s of its two minutes, and without it the game's G_Ticker and ten
        // more of its functions came out another shape than in the release build, and lost what they recorded.
        .env("RUSTFLAGS", format!("-Cprofile-generate={} --cfg pms_pgo", pimpbox_profiles_dir().display()))
        .args(["build", "--release", JSON, "--target-dir"])
        .arg(&poom);
    run(&mut cmd)?;
    for exe in PIMPBOX_EXES {
        let to = instrumented().join(exe);
        std::fs::copy(poom.join("release").join(exe), &to).map_err(|e| format!("{}: {e}", to.display()))?;
    }
    // The notifications come from toast_lab, Twatch TV's stream from stand_in_stream and channel 1's songs from stand_in_player, which
    // aren't what's measured: ordinary builds.
    run(cargo().args(["build", "--release", JSON, "-p", "pms", "--example", "toast_lab"]))?;
    run(cargo().args(["build", "--release", JSON, "-p", "pms-twatch", "--example", "stand_in_stream"]))?;
    run(cargo().args(["build", "--release", JSON, "-p", "pms-ears", "--example", "stand_in_player"]))?;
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

/// What the training does, and when (seconds from the daemon starting). It takes about five and a half minutes whatever's asked
/// for, the time asked for beyond that being everyday running, which is most of what people do; then nearly two minutes more of
/// the daemon drawing on the processor.
fn pgo_train(seconds: u64) -> Result {
    use std::time::{Duration, Instant};
    let dir = instrumented();
    let (daemon, cli) = (dir.join("pmsd.exe"), dir.join("pms.exe"));
    let (hold, poke) = (dir.join("hold_mic.exe"), dir.join("pgo_poke.exe"));
    let lab = root().join("target").join("release").join("examples").join("toast_lab.exe");
    let stand_in = root().join("target").join("release").join("examples").join("stand_in_stream.exe");
    let player = root().join("target").join("release").join("examples").join("stand_in_player.exe");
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
    let settings = std::fs::read_to_string(root().join("pgo").join("pms_config_pgo_training.toml")).map_err(|e| format!("pgo/pms_config_pgo_training.toml: {e}"))?;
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
    // NOVIDEO's folder, the training's own, as new each run: a stand-in for Lena's TIFF (the training stays offline, and she only
    // ever comes with a yes), and the answer, yes, so that the window never comes by itself. With no room traced in it, the
    // daemon traces one as it starts, quietly, on the graphics card; then the window, watched.
    let novideo = home.join("novideo");
    std::fs::create_dir_all(&novideo).map_err(|e| format!("{}: {e}", novideo.display()))?;
    for name in ["room-1.dds", "photo-1.rgb", "lena-1.rgb", "room-2.dds", "photo-2.rgb", "lena-2.rgb", "room.png", "photo.png", "lena.png", "lena_std.tif.part"] {
        let _ = std::fs::remove_file(novideo.join(name));
    }
    std::fs::write(novideo.join(pms_livinginabox::LENA_NAME), stand_in_tiff()).and_then(|()| std::fs::write(novideo.join("asked.txt"), "yes")).map_err(|e| format!("{}: {e}", novideo.display()))?;
    // Twatch TV's favorite, the training's own, live the whole time on a stand-in stream from this PC (stand_in_stream: a minute
    // of test pattern made by Windows' own encoders, its segments kept here once made, served round and round from 127.0.0.1).
    // It ends as its stdin does, with this.
    std::fs::write(home.join("pms-twatch-watchlist.txt"), format!("{TWATCH_FAVORITE}\n")).map_err(|e| format!("{}: {e}", home.display()))?;
    let mut stream = None;
    if let Ok(mut served) = Command::new(&stand_in).arg(home.join("stream")).stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).spawn() {
        let mut first = String::new();
        let said = served.stdout.take().map(std::io::BufReader::new).map(|mut out| std::io::BufRead::read_line(&mut out, &mut first));
        match said {
            Some(Ok(n)) if n > 0 => stream = Some((served, first.trim().to_string())),
            _ => {
                let _ = served.kill();
            }
        }
    }
    if stream.is_none() {
        println!("warning: no stand-in stream ({} didn't start), so Twatch TV's player isn't trained", stand_in.display());
    }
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
    let started = |cpu: bool| {
        let mut command = Command::new(&daemon);
        command.arg(&config).env("PMS_POOM_HOME", &poom_home).env("PMS_ISS_SOURCE", &iss).env("PMS_ISS_HERE", "1").env("PMS_NOVIDEO_DIR", &novideo);
        if let Some((_, master)) = &stream {
            command.env("PMS_TWATCH_SOURCE", master).env("PMS_TWATCH_LIVE", TWATCH_FAVORITE);
        }
        if cpu {
            command.env("PMS_SOLID", "cpu");
        }
        command.spawn().map_err(|e| format!("{}: {e}", daemon.display()))
    };
    let mut d = started(false)?;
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
    println!("PTV's shows, in the Media Pimper too");
    pms(&["bump", "news", "TV 3"]);
    poke(&["pimper", "TV 3", "8"]);
    // 122 s: the tank rises by two: the alarm, the news flash (the second set cut to Number One for it), and the card that fills.
    until(122);
    println!("somebody went");
    stage(46.0);
    until(140);
    // "throne" alone is the homage on a toilet: the show is "show-throne".
    pms(&["bump", "show-throne", "TV 3"]);
    // 150 s: every kind of card, as the settings' Try buttons send them. And the second set to P&D, for the rest of the run: its
    // show goes by the wall clock, so ninety seconds of it see over half its loop, whatever the time.
    until(150);
    poke(&["tune", "TV 2", "401"]);
    println!("every kind of card");
    for kind in ["standard", "pimped", "ptv-fill", "ptv-drain", "ptv-over"] {
        pms(&["card", kind]);
        pause(5000);
    }
    pms(&["bump", "crib", "TV 3"]);
    // 175 s: the flush: its alarm, the homage, and the card that drains.
    until(175);
    println!("the flush, and P&D in the Media Pimper");
    stage(3.0);
    poke(&["pimper", "TV 2", "8"]);
    // 185 s: the third set to Number One, whose park is lit as it comes on (its light baked on the graphics card); and the
    // settings window, on its General page for a while, then on each of the others in turn, and closed as its close button does.
    until(185);
    poke(&["tune", "TV 3", "37"]);
    let gui = dir.join("pms-gui.exe");
    if let Ok(mut window) = Command::new(&gui).arg(&config).arg("--page=general").spawn() {
        println!("the settings window, every page");
        pause(6_000);
        for page in SETTINGS_PAGES {
            quietly(&gui, &[&config.display().to_string(), &format!("--page={page}")]);
            pause(1_500);
        }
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
    // 225 s: the first set back to the console, and an ad break on the third.
    until(225);
    poke(&["press", "TV", "game"]);
    pms(&["bump", "break", "TV 3"]);
    // 230 s: NOVIDEO's window, as the settings' P&D page opens it, with Lena here: the room traced on the graphics card, watched
    // (on a card that can, racing the processor).
    until(230);
    println!("NOVIDEO, on the graphics card");
    poke(&["novideo"]);
    until(262);
    poke(&["close-novideo"]);
    // 265 s: channel 1 on the second set and in the Media Pimper, with a song on: a stand-in player's, quiet, but loud enough for
    // the listener. The shopping channel on the third, the same way, and then Captain Midnight.
    until(265);
    println!("channel 1 with a song, and the shopping channel");
    let song = |seconds: &str| {
        let playing = Command::new(&player).arg(seconds).spawn();
        if let Err(e) = &playing {
            println!("warning: no stand-in player ({}: {e}), so channel 1 is trained with nothing on", player.display());
        }
        playing.ok()
    };
    let mut playing = song("34");
    poke(&["tune", "TV 2", "1"]);
    poke(&["tune", "TV 3", "99"]);
    pause(5_000);
    poke(&["pimper", "TV 2", "16"]);
    poke(&["pimper", "TV 3", "8"]);
    poke(&["tune", "TV 3", "1295"]);
    // 302 s: Twaterama: every TV flown out over the display, watched a while, and back. Then everyday running, for the rest of the time
    // asked for.
    until(302);
    println!("Twaterama");
    pms(&["twaterama"]);
    pause(14_000);
    poke(&["close-twaterama"]);
    if !gone("pms-twaterama.exe", Duration::from_secs(8)) {
        println!("warning: Twaterama didn't end, so it may not have written its profile");
    }
    if let Some(playing) = &mut playing {
        let _ = playing.wait();
    }
    until(seconds.max(325));

    // Then the daemon again, drawing everything on the processor (PMS_SOLID=cpu), as it does on a PC with no graphics card it can
    // use: what only runs there (the park's light baked on the processor, the sets and the Media Pimper's picture drawn by
    // solid, the signal on the processor, NOVIDEO's processor tracer) is trained too, rather than taken for cold.
    println!("again, drawing on the processor");
    quietly(&cli, &["daemon", "stop"]);
    let _ = d.wait();
    pause(3_000);
    d = started(true)?;
    let again = Instant::now();
    let until = |t: u64| std::thread::sleep((again + Duration::from_secs(t)).saturating_duration_since(Instant::now()));
    // 12 s: Number One on the second set, its park lit by the processor's bake, and in the Media Pimper.
    until(12);
    poke(&["tune", "TV 2", "37"]);
    poke(&["pimper", "TV 2", "12"]);
    // 26 s: P&D on the third, in the Media Pimper.
    poke(&["tune", "TV 3", "401"]);
    poke(&["pimper", "TV 3", "10"]);
    // 38 s: NOVIDEO's window, the room traced on the processor, watched: half a minute at least.
    until(38);
    println!("NOVIDEO, on the processor");
    poke(&["novideo"]);
    until(78);
    poke(&["close-novideo"]);
    // 82 s: channel 1 with its song, and the shopping channel, drawn by the processor.
    until(82);
    let mut playing = song("20");
    poke(&["tune", "TV 2", "1"]);
    poke(&["tune", "TV 3", "99"]);
    pause(4_000);
    poke(&["pimper", "TV 2", "8"]);
    poke(&["pimper", "TV 3", "6"]);
    if let Some(playing) = &mut playing {
        let _ = playing.wait();
    }
    until(106);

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
    if let Some((mut served, _)) = stream {
        drop(served.stdin.take());
        let _ = served.wait();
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

/// Twatch TV's favorite in the training: nobody's, and live on the stand-in stream alone.
const TWATCH_FAVORITE: &str = "pimpmyshell_pgo";

/// The settings window's pages after General, as the training goes through them (pms-gui's winui.rs `PAGES`).
const SETTINGS_PAGES: [&str; 18] = ["widgets", "meters", "counters", "look", "tv", "thc", "iss", "pimpbox", "poom", "rock", "pd", "twatch", "hotmic", "toasts", "network", "power", "sandbox", "logs"];

/// A stand-in for Lena's TIFF, for NOVIDEO's training: laid out as `lena_std.tif` is (512 by 512, one strip of 8-bit red, green
/// and blue, not compressed, big-endian) and as long, with a picture of our own in it: a gradient, and rings.
fn stand_in_tiff() -> Vec<u8> {
    let (w, h) = (512usize, 512usize);
    let ifd = 8 + w * h * 3;
    let bits_at = ifd + 2 + 12 * 9 + 4;
    let mut t = b"MM\0*".to_vec();
    t.extend((ifd as u32).to_be_bytes());
    for y in 0..h {
        for x in 0..w {
            let (dx, dy) = (x as f64 - 256.0, y as f64 - 256.0);
            let ring = (((dx * dx + dy * dy).sqrt() / 9.0).sin() * 0.5 + 0.5) * 255.0;
            t.extend([(x / 2) as u8, (y / 2) as u8, ring as u8]);
        }
    }
    let entries: [(u16, u16, u32, u32); 9] = [(256, 3, 1, (w as u32) << 16), (257, 3, 1, (h as u32) << 16), (258, 3, 3, bits_at as u32), (259, 3, 1, 1 << 16), (262, 3, 1, 2 << 16), (273, 4, 1, 8), (277, 3, 1, 3 << 16), (279, 4, 1, (w * h * 3) as u32), (284, 3, 1, 1 << 16)];
    t.extend(9u16.to_be_bytes());
    for (tag, kind, count, value) in entries {
        t.extend(tag.to_be_bytes());
        t.extend(kind.to_be_bytes());
        t.extend(count.to_be_bytes());
        t.extend(value.to_be_bytes());
    }
    t.extend(0u32.to_be_bytes());
    t.extend([0, 8, 0, 8, 0, 8]);
    t.resize(pms_livinginabox::LENA_BYTES as usize, 0);
    t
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
        // Where the station was and how it was moving at one real look, in km and m/s: 6,802 km from
        // the Earth's middle at 7.65 km/s, so that the daemon takes it for a fix and the training draws PTV's Earth from it.
        "5260.35".into(),
        "3076.19".into(),
        "-3022.73".into(),
        "-4787.56".into(),
        "3344.17".into(),
        "-4945.84".into(),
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
    // What it was recorded with and from, for check_profile: the code as it is now, which the training should have run.
    std::fs::write(kept.with_extension("profdata.txt"), format!("{compiler}\nsource {}\n", profiled_source(kept)?)).map_err(|e| e.to_string())?;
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
    check_profile(&kept)?;
    free();
    let mut cmd = cargo();
    release_profile(&mut cmd)
        .env("RUSTFLAGS", format!("-Cprofile-use={}", kept.display()))
        .args(["build", "--release", JSON])
        .args(SHIPPED_PACKAGES);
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
    use super::{handlers, installed, iss_stamp, launches, quoted_after, section, staged_iss_at};

    #[test]
    fn what_an_installer_installs_is_read_from_its_files() {
        let iss = "[Setup]\nAppName=x\n[Files]\n; a comment: Source: \"{#Bin}\\no.exe\"\nSource: \"{#Bin}\\pmsd.exe\"; DestDir: \"{app}\"\nSource: \"..\\LICENSE\"; DestDir: \"{app}\"; DestName: \"LICENSE.txt\"\nSource: \"..\\legal.txt\"; Flags: dontcopy\n\n[InstallDelete]\nType: files; Name: \"{app}\\pms-doom.exe\"\n";
        assert_eq!(installed(iss).collect::<Vec<_>>(), ["pmsd.exe", "LICENSE.txt"]);
        assert_eq!(section(iss, "InstallDelete").filter_map(|l| quoted_after(l, "Name: \"{app}\\")).collect::<Vec<_>>(), ["pms-doom.exe"]);
        assert_eq!(section(iss, "Files").filter_map(|l| quoted_after(l, "Source: \"{#Bin}\\")).collect::<Vec<_>>(), ["pmsd.exe"]);
    }

    #[test]
    fn the_stand_in_for_lena_is_laid_out_as_hers_and_as_long() {
        let t = super::stand_in_tiff();
        assert_eq!(t.len() as u64, pms_livinginabox::LENA_BYTES);
        assert!(pms_livinginabox::lena(&t).is_ok());
    }

    #[test]
    fn the_training_goes_through_every_settings_page() {
        let pages = std::fs::read_to_string(super::root().join("pms-gui").join("src").join("winui.rs")).unwrap();
        let from = pages.find("const PAGES").unwrap();
        let tags: Vec<&str> = pages[from..].lines().skip(1).take_while(|l| l.trim_start().starts_with("(Page::")).filter_map(|l| l.split('"').nth(1)).collect();
        assert_eq!(tags.first(), Some(&"general"));
        assert_eq!(&tags[1..], &super::SETTINGS_PAGES[..]);
    }

    #[test]
    fn the_profile_says_the_code_of_every_crate_that_ships() {
        // Every crate of the workspace but the build tasks and the dev tools is in what the main profile's note hashes.
        let manifest = std::fs::read_to_string(super::root().join("Cargo.toml")).unwrap();
        let members = manifest.lines().find_map(|l| l.strip_prefix("members = [")).unwrap();
        let mut shipped: Vec<&str> = members.split('"').skip(1).step_by(2).filter(|m| !["xtask", "pms-art", "pms-recon", "pms-release", "pms-approve"].contains(m)).collect();
        let mut profiled = super::PROFILED.to_vec();
        shipped.sort();
        profiled.sort();
        assert_eq!(shipped, profiled);
        // A SHA-256 each, and the two profiles say different code.
        let main = super::profiled_source(&super::kept_profile()).unwrap();
        assert_eq!(main.len(), 64);
        assert_ne!(main, super::profiled_source(&super::kept_pimpbox_profile()).unwrap());
    }

    #[test]
    fn the_staged_telemetry_is_stamped_as_the_station_stamps() {
        // A real look's: its clock said 7719.347 (tlcp.rs's FIXTURE).
        assert!((iss_stamp(1_794_928_800) - 7719.333).abs() < 0.01, "{}", iss_stamp(1_794_928_800));
        assert_eq!(iss_stamp(1_767_225_600), 24.0, "the first of January 2026, at midnight");
        let staged = staged_iss_at(46.0, 1_794_928_800);
        assert!(staged.contains("\r\nU,1,1,46|7719.33") && staged.contains("\r\nU,1,11,-4945.84|") && staged.ends_with("LOOP,15000\r\n"), "{staged}");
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
