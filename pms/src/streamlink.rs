//! Streamlink, which turns a channel's name into a stream to play. It's fetched on request from the project's own Windows builds,
//! and kept in a folder of its own. It isn't in the installer, and nothing runs it until there's a favorite to play.
//!
//! It reads Twitch's website, which changes without warning, and a new Streamlink is then what's needed, so a build pinned here
//! could leave the sets dark until the next PimpMyShell. So it takes the newest stable release, and takes it only if GitHub says
//! that GitHub's runners uploaded it (`github-actions[bot]`, not a person), and it hashes to the digest GitHub keeps for it. The
//! pinned build is what's fetched if GitHub won't say what's newest.
//!
//! Those checks prove it's the file the project published, not that it's safe, so nothing new comes in unasked. Once it's here
//! it's only replaced when you say: if it fails on a channel that's live, all that happens by itself is finding out whether
//! there's a newer one, and saying so (`twatch/mod.rs`, `notices::newer_streamlink`).

use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant};

use crate::wads::Download;

/// What GitHub says about the newest stable release.
const NEWEST: &str = "https://api.github.com/repos/streamlink/windows-builds/releases/latest";
/// Where the releases' files are, and nowhere else will do.
const FILES: &str = "https://github.com/streamlink/windows-builds/releases/download/";
/// Where it comes from, for the settings to say.
pub const URL: &str = "https://github.com/streamlink/windows-builds/releases/latest";
/// Who has to have uploaded it: GitHub's runners, which built it from the project's source.
const UPLOADER: &str = "github-actions[bot]";
/// The most that could be a real build.
const BIGGEST: u64 = 400 << 20;
/// How long it gets to find a stream.
const PATIENCE: Duration = Duration::from_secs(45);

/// A build, and exactly what it should be.
#[derive(Clone, PartialEq, Debug)]
struct Build {
    version: String,
    file: String,
    url: String,
    size: u64,
    sha256: String,
}

/// The build that's known to work with this version, for when GitHub won't say what's newest.
fn known() -> Build {
    Build {
        version: "8.6.3-1".into(),
        file: "streamlink-8.6.3-1-py315-x86_64.zip".into(),
        url: format!("{FILES}8.6.3-1/streamlink-8.6.3-1-py315-x86_64.zip"),
        size: 84_611_513,
        sha256: "3b1f1470d4b135080a8107ca2917379ca3ff5acadbcdc215568b79eea1450497".into(),
    }
}

/// The zip in a release, as GitHub describes it: only one that passes all of this will be fetched.
fn read_release(json: &str) -> Result<Build, String> {
    let v: serde_json::Value = serde_json::from_str(json).map_err(|e| format!("GitHub's answer: {e}"))?;
    let tag = v["tag_name"].as_str().filter(|t| !t.is_empty() && t.chars().all(|c| c.is_ascii_alphanumeric() || ".-".contains(c))).ok_or("no version in GitHub's answer")?;
    if v["prerelease"].as_bool() != Some(false) || v["draft"].as_bool() != Some(false) {
        return Err(format!("{tag} isn't a stable release"));
    }
    let start = format!("streamlink-{tag}-");
    let assets = v["assets"].as_array().ok_or("no files in GitHub's answer")?;
    let asset = assets.iter().find(|a| a["name"].as_str().is_some_and(|n| n.starts_with(&start) && n.ends_with("-x86_64.zip"))).ok_or_else(|| format!("{tag} has no 64-bit zip"))?;
    if asset["uploader"]["login"].as_str() != Some(UPLOADER) {
        return Err(format!("{tag} wasn't uploaded by GitHub's runners"));
    }
    let sha256 = asset["digest"].as_str().and_then(|d| d.strip_prefix("sha256:")).filter(|d| d.len() == 64 && d.bytes().all(|b| b.is_ascii_hexdigit())).ok_or_else(|| format!("{tag} has no digest"))?;
    let (file, size) = (asset["name"].as_str().unwrap_or_default(), asset["size"].as_u64().unwrap_or(0));
    let url = asset["browser_download_url"].as_str().filter(|u| *u == format!("{FILES}{tag}/{file}")).ok_or_else(|| format!("{tag} isn't where it should be"))?;
    if size == 0 || size > BIGGEST {
        return Err(format!("{tag} is the wrong size"));
    }
    Ok(Build { version: tag.to_string(), file: file.to_string(), url: url.to_string(), size, sha256: sha256.to_ascii_lowercase() })
}

fn newest() -> Result<Build, String> {
    // By way of pms-fetch.exe. GitHub's API answers in its JSON without being asked for it.
    let got = crate::fetch::fetch(crate::net::Use::Downloads, crate::fetch::Kind::Get, NEWEST, Duration::from_secs(20), 3, 4 << 20).map_err(|e| format!("{NEWEST}: {e}"))?;
    if !(200..300).contains(&got.status) {
        return Err(format!("{NEWEST}: {}", got.status));
    }
    read_release(&String::from_utf8(got.body).map_err(|e| format!("{NEWEST}: {e}"))?)
}

/// A stream it found.
#[derive(Clone, PartialEq, Debug)]
pub struct Stream {
    /// The playlist of every rendition.
    pub master: String,
    pub title: String,
    pub category: String,
    /// Who it was found as, through the proxy: its playlists and video go as the same somebody (net::Session).
    pub session: Option<crate::net::Session>,
}

/// What it said about a channel.
#[derive(Clone, PartialEq, Debug)]
pub enum Asked {
    Live(Stream),
    Offline,
    Failed(String),
}

pub(crate) fn dir() -> PathBuf {
    pms_tap::data_dir().join("streamlink")
}

/// The program in `folder`: the build keeps everything in one folder named for its version.
fn find(folder: &Path) -> Option<PathBuf> {
    std::fs::read_dir(folder).ok()?.flatten().map(|e| e.path().join("bin").join("streamlink.exe")).find(|p| p.is_file())
}

/// The program, if it's been fetched.
pub fn exe() -> Option<PathBuf> {
    find(&dir())
}

/// What the Streamlink that's here says it is to Twitch, its User-Agent: a browser's, which is Streamlink's own doing (nothing
/// here tells it to), read from where it keeps them. None if it isn't here, or keeps them otherwise by now.
pub fn agent() -> Option<String> {
    let bin = exe()?;
    let text = std::fs::read_to_string(bin.parent()?.parent()?.join("pkgs").join("streamlink").join("session").join("http_useragents.py")).ok()?;
    agent_in(&text)
}

/// The one Streamlink uses unless it's told otherwise, in its list of them: `DEFAULT = FIREFOX`, and `FIREFOX = "Mozilla/5.0 ..."`.
fn agent_in(text: &str) -> Option<String> {
    let value = |name: &str| text.lines().filter_map(|l| l.split_once('=')).find(|(n, _)| n.trim() == name).map(|(_, v)| v.trim());
    let quoted = |v: &str| v.strip_prefix('"').and_then(|v| v.strip_suffix('"')).map(str::to_string);
    let default = value("DEFAULT")?;
    quoted(default).or_else(|| quoted(value(default)?)).filter(|a| !a.is_empty() && a.len() < 300 && a.chars().all(|c| c.is_ascii_graphic() || c == ' '))
}

/// Which version the folder a build keeps everything in is, by its name.
fn version_of(folder: &str) -> Option<&str> {
    folder.strip_prefix("streamlink-")?.split("-py").next().filter(|v| !v.is_empty())
}

/// Which version is here.
pub fn version() -> Option<String> {
    let bin = exe()?;
    let folder = bin.parent()?.parent()?.file_name()?.to_str()?;
    version_of(folder).map(str::to_string)
}

/// The newest version there is, if it isn't the one that's here. Only asks: nothing's fetched. Takes seconds: not on a thread
/// that's drawing.
pub fn newer() -> Result<Option<String>, String> {
    let build = newest()?;
    Ok((version().as_deref() != Some(build.version.as_str())).then_some(build.version))
}

/// Fetches the newest there is, replacing any that's here: false if it was already here. For when you've asked. Takes minutes:
/// not on a thread that's drawing.
pub fn install(progress: &dyn Fn(u64, u64)) -> Result<bool, String> {
    let have = version();
    let build = match newest() {
        Ok(build) => build,
        // With one here that's the one to keep. Without one, the one we know is better than none.
        Err(e) if have.is_some() => return Err(e),
        Err(e) => {
            crate::log(format!("Streamlink: {e}, so the build we know"));
            known()
        }
    };
    if have.as_deref() == Some(build.version.as_str()) {
        return Ok(false);
    }
    let bytes = crate::wads::fetch(&Download { file: &build.file, url: &build.url, size: build.size, sha256: &build.sha256 }, progress)?;
    let (folder, fresh) = (dir(), dir().with_file_name("streamlink.new"));
    let _ = std::fs::remove_dir_all(&fresh);
    std::fs::create_dir_all(&fresh).map_err(|e| format!("{}: {e}", fresh.display()))?;
    let unpacked = zip::ZipArchive::new(std::io::Cursor::new(bytes)).and_then(|mut zip| zip.extract(&fresh)).map_err(|e| e.to_string());
    if find(&fresh).is_none() {
        let _ = std::fs::remove_dir_all(&fresh);
        return Err(unpacked.err().unwrap_or_else(|| "there's no streamlink.exe in it".into()));
    }
    remove()?;
    std::fs::rename(&fresh, &folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    crate::log(format!("Streamlink {} is here", build.version));
    Ok(true)
}

/// Deletes it.
pub fn remove() -> Result<(), String> {
    match std::fs::remove_dir_all(dir()) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
        _ => Ok(()),
    }
}

/// What `streamlink --json` printed.
fn read(json: &str) -> Asked {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(json) else { return Asked::Failed("it said something that isn't JSON".into()) };
    if let Some(error) = v["error"].as_str() {
        return if error.contains("No playable streams") { Asked::Offline } else { Asked::Failed(without_paths(error)) };
    }
    let Some(streams) = v["streams"].as_object().filter(|s| !s.is_empty()) else { return Asked::Offline };
    let master = streams.values().find_map(|s| s["master"].as_str());
    let best = streams.get("best").and_then(|s| s["url"].as_str());
    let Some(master) = master.or(best) else { return Asked::Failed("no address for the stream".into()) };
    // It goes to the player in a line of words.
    if !master.starts_with("https://") || master.contains(|c: char| c.is_control() || c.is_whitespace()) {
        return Asked::Failed("the stream's address isn't one".into());
    }
    let text = |key: &str| v["metadata"][key].as_str().unwrap_or_default().to_string();
    Asked::Live(Stream { master: master.to_string(), title: text("title"), category: text("category"), session: None })
}

/// Streamlink's complaint with every address in it cut to its host: the rest names the channel (`…/hls/<channel>.m3u8`,
/// `twitch.tv/<channel>`), and what it says goes in the log, which leaves out the favorites.
fn without_paths(error: &str) -> String {
    let cut = |word: &str| -> String {
        // What closes it in the sentence stays, so that "(… for url: https://x/y)" still reads.
        let close = word.chars().rev().take_while(|c| matches!(c, ')' | ']' | ',' | '.' | ';' | '"' | '\'')).count();
        let (address, closing) = word.split_at(word.len() - close);
        let (scheme, rest) = match address.find("://") {
            Some(at) => address.split_at(at + 3),
            None if address.contains("twitch.tv/") => ("", address),
            // A path on its own, as Python's "Max retries exceeded with url: /api/…/<channel>.m3u8?…" has it.
            None if address.len() > 1 && address.starts_with('/') => return format!("/…{closing}"),
            None => return word.to_string(),
        };
        let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
        let after = if rest.len() > host.len() { "/…" } else { "" };
        format!("{scheme}{host}{after}{closing}")
    };
    error.split(' ').map(cut).collect::<Vec<_>>().join(" ")
}

/// Whether it can reach Twitch, the way it goes: Twitch's own channel, live or not, is an answer either way.
pub fn try_out() -> Result<(), String> {
    if exe().is_none() {
        return Err(crate::lang::net::TRY_NO_STREAMLINK.t().into());
    }
    match ask("twitch", None) {
        Asked::Live(_) | Asked::Offline => Ok(()),
        Asked::Failed(why) => Err(crate::lang::net::TRY_FAILED.with(&[("error", &why)])),
    }
}

/// The few lines the build's own `streamlink.exe` runs, which is only a launcher: it starts its Python as a second process
/// with them. Run here in that Python directly, Streamlink is one process, and may start none.
const BOOT: &str = "import sys, os, site\ninstalldir = os.path.dirname(os.path.dirname(sys.executable))\npkgdir = os.path.join(installdir, 'pkgs')\nsys.path.insert(0, pkgdir)\nsite.addsitedir(pkgdir)\nos.environ['PATH'] += ';' + os.path.dirname(sys.executable)\nfrom streamlink_cli.main import main\nsys.exit(main())\n";

/// Where Streamlink is told its %APPDATA% is: a folder of PimpMyShell's, so that a config of your own Streamlink's (its
/// proxy, say, or its Twitch plugin's) never decides where these requests go. What it's told goes in a file here, for the
/// one run.
pub(crate) fn home() -> PathBuf {
    pms_tap::data_dir().join("streamlink-home")
}

/// The config files `ask` writes, which are named for the process and a count: `pms-<pid>-<n>.conf`.
fn is_run_config(name: &str) -> bool {
    name.strip_prefix("pms-").and_then(|n| n.strip_suffix(".conf")).is_some_and(|n| n.split('-').count() == 2 && n.split('-').all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit())))
}

/// How old one has to be to be nobody's: longer than any run lasts (`PATIENCE`).
const LEFT: Duration = Duration::from_secs(2 * 60);

/// Clears away the files of runs that never got to tidy up (a daemon that was ended, say): those that are ours, by their names, and
/// too old for a run that's still going, whose file says which proxy it's to go through.
fn clear_left(home: &Path, now: std::time::SystemTime) {
    let Ok(entries) = std::fs::read_dir(home) else { return };
    for entry in entries.flatten() {
        let old = || entry.metadata().and_then(|m| m.modified()).is_ok_and(|at| now.duration_since(at).is_ok_and(|age| age > LEFT));
        if entry.file_name().to_str().is_some_and(is_run_config) && entry.path().is_file() && old() {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

/// How many may run at once: each is a whole Python, and Twaterama opening can ask for a stream for every TV there. The rest wait for
/// one of them to be done.
const AT_ONCE: usize = 6;

/// How many are running, and what says that one's done.
static RUNNING: (Mutex<usize>, Condvar) = (Mutex::new(0), Condvar::new());

/// One of them, for as long as it's held.
struct Turn;

impl Turn {
    /// Waits until there are fewer than there may be.
    fn wait() -> Turn {
        let (running, done) = &RUNNING;
        let mut running = running.lock().unwrap_or_else(PoisonError::into_inner);
        while *running >= AT_ONCE {
            running = done.wait(running).unwrap_or_else(PoisonError::into_inner);
        }
        *running += 1;
        Turn
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        let (running, done) = &RUNNING;
        *running.lock().unwrap_or_else(PoisonError::into_inner) -= 1;
        done.notify_one();
    }
}

/// Asks it about the Twitch channel `handle`, which must be one `live::valid` passes. Takes seconds, and longer when there are
/// others being asked about (`AT_ONCE`): not on a thread that's drawing.
///
/// It runs as a helper (pms-spawn): in a job that ends with this process, as its only process, with no console and only its
/// pipes. Which channel, and the proxy, go in a config file, not on its command line, where any program could read them, and the
/// password in the proxy's address. Through the proxy, it goes as `session` if there's one (net::route_as): the stream it finds is
/// then that somebody's, and what's found carries it, for its playlists and video to go as the same.
pub fn ask(handle: &str, session: Option<&crate::net::Session>) -> Asked {
    use std::sync::atomic::{AtomicU32, Ordering};
    static RUNS: AtomicU32 = AtomicU32::new(0);
    let Some(exe) = exe() else { return Asked::Failed("Streamlink isn't here".into()) };
    let Some(python) = exe.parent().and_then(Path::parent).map(|b| b.join("Python").join("python.exe")).filter(|p| p.is_file()) else {
        return Asked::Failed("Streamlink's Python isn't where its build keeps it".into());
    };
    let _turn = Turn::wait();
    let home = home();
    if let Err(e) = std::fs::create_dir_all(&home) {
        return Asked::Failed(format!("{}: {e}", crate::shown(&home)));
    }
    clear_left(&home, std::time::SystemTime::now());
    let config = home.join(format!("pms-{}-{}.conf", std::process::id(), RUNS.fetch_add(1, Ordering::Relaxed)));
    // Sandboxed, it may read its own folder, and its settings' folder here, and nothing else of yours; and through a proxy,
    // it goes by way of the relay in its container (relay.rs). Nothing's changed about any folder unless the sandbox is wanted.
    let (sandbox, relayed) = if crate::sandbox::wanted(crate::sandbox::Helper::Streamlink) {
        match crate::sandbox::let_helpers_read(&dir()).and_then(|()| crate::sandbox::for_online(crate::sandbox::Helper::Streamlink, crate::net::Use::Streams, session, &[(&home, true)])) {
            Ok(Some((c, relayed))) => (Some(c), relayed),
            Ok(None) => (None, None),
            Err(e) => {
                crate::sandbox::said(crate::sandbox::Helper::Streamlink, &e);
                return Asked::Failed(e);
            }
        }
    } else {
        (None, None)
    };
    // Through the proxy, if that's where finding streams goes: Streamlink takes socks5 and socks5h addresses as they are.
    let proxy = relayed.or_else(|| crate::net::route_as(crate::net::Use::Streams, session)).map_or(String::new(), |proxy| format!("http-proxy={proxy}\n"));
    if let Err(e) = std::fs::write(&config, format!("{proxy}url=https://www.twitch.tv/{handle}\n")) {
        return Asked::Failed(format!("{}: {e}", crate::shown(&config)));
    }
    let asked = run(&python, &home, &config, sandbox);
    let _ = std::fs::remove_file(&config);
    match asked {
        Asked::Live(stream) => Asked::Live(Stream { session: session.cloned(), ..stream }),
        other => other,
    }
}

fn run(python: &Path, home: &Path, config: &Path, sandbox: Option<pms_spawn::Container>) -> Asked {
    let command = pms_spawn::Command::new(python)
        .args(["-I", "-c", BOOT])
        .arg("--config")
        .arg(config)
        .arg("--json")
        // The one variable it's given besides what every helper has (pms-spawn's environment.rs): Streamlink looks there for
        // its settings, and without one it ends as it starts, unable to tell where home is. Nothing of yours reaches it: `-I`
        // has Python leave PYTHON* alone, but requests would take a proxy, a certificate bundle (CURL_CA_BUNDLE) or a file to
        // write its TLS keys to (SSLKEYLOGFILE) from the environment, were they in it.
        .env("APPDATA", home)
        .stdout(pms_spawn::Stdio::Piped)
        .mitigations(pms_spawn::mitigate::THEIRS)
        .power(crate::efficiency::flags(crate::efficiency::Part::Helpers));
    let spawned = match sandbox {
        Some(c) => command.container(c),
        None => command,
    }
    .spawn();
    let mut child = match spawned {
        Ok(c) => c,
        Err(e) => return Asked::Failed(e),
    };
    let began = Instant::now();
    let Some(mut out) = child.stdout.take() else { return Asked::Failed("no output".into()) };
    let reading = std::thread::spawn(move || {
        let mut text = String::new();
        // What it says is what Twitch answered it: some tens of KB, and never this much.
        let _ = std::io::Read::read_to_string(&mut std::io::Read::take(&mut out, 4 << 20), &mut text);
        text
    });
    // Waited on, rather than looked at ten times a second.
    if child.wait_timeout(PATIENCE.saturating_sub(began.elapsed())).is_none() {
        child.kill();
        child.wait_timeout(Duration::from_secs(5));
        return Asked::Failed("it took too long".into());
    }
    read(&reading.join().unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_streamlink_says_it_is_is_read_from_its_own_list() {
        let list = "# ruff: file-ignore[line-too-long]\n\nCHROME = \"Mozilla/5.0 (Windows NT 10.0; Win64; x64) Chrome/154.0.0.0 Safari/537.36\"\nFIREFOX = \"Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:157.0) Gecko/20100101 Firefox/157.0\"\nFIREFOX_VERSION = (157, 0)\nFIREFOX_MAC = FIREFOX\n\nDEFAULT = FIREFOX\n";
        assert_eq!(agent_in(list).as_deref(), Some("Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:157.0) Gecko/20100101 Firefox/157.0"));
        assert_eq!(agent_in("DEFAULT = \"Streamlink/9\"\n").as_deref(), Some("Streamlink/9"), "said outright");
        assert_eq!(agent_in("DEFAULT = OPERA\n"), None, "a name with nothing to it");
        assert_eq!(agent_in("FIREFOX = \"x\"\n"), None, "kept some other way by now");
    }

    #[test]
    fn only_a_run_that_s_long_over_has_its_file_cleared_away() {
        let home = std::env::temp_dir().join(format!("pms-streamlink-test-{}", std::process::id()));
        std::fs::create_dir_all(&home).unwrap();
        let files = ["pms-1-0.conf", "pms-22-7.conf", "config", "pms-mine.conf"].map(|name| home.join(name));
        for file in &files {
            std::fs::write(file, "").unwrap();
        }
        let there = || files.iter().map(|f| f.is_file()).collect::<Vec<_>>();
        // Others' lookups, going on at the same time.
        clear_left(&home, std::time::SystemTime::now());
        assert_eq!(there(), [true; 4]);
        clear_left(&home, std::time::SystemTime::now() + LEFT + Duration::from_secs(5));
        assert_eq!(there(), [false, false, true, true], "and nothing that isn't a run's");
        assert!(LEFT > 2 * PATIENCE);
        for file in &files[2..] {
            std::fs::remove_file(file).unwrap();
        }
        std::fs::remove_dir(&home).unwrap();
    }

    fn release(tag: &str, prerelease: bool, name: &str, uploader: &str, digest: &str, url: &str) -> String {
        let asset = serde_json::json!({ "name": name, "size": 84611513, "digest": digest, "uploader": { "login": uploader }, "browser_download_url": url });
        let other = serde_json::json!({ "name": format!("streamlink-{tag}-py315-x86_64.exe"), "size": 1, "digest": "sha256:0", "uploader": { "login": "someone" }, "browser_download_url": "https://example.com/a" });
        serde_json::json!({ "tag_name": tag, "prerelease": prerelease, "draft": false, "assets": [other, asset] }).to_string()
    }

    const DIGEST: &str = "sha256:3b1f1470d4b135080a8107ca2917379ca3ff5acadbcdc215568b79eea1450497";
    const ZIP: &str = "streamlink-9.0.0-1-py315-x86_64.zip";
    const AT: &str = "https://github.com/streamlink/windows-builds/releases/download/9.0.0-1/streamlink-9.0.0-1-py315-x86_64.zip";

    #[test]
    fn a_stable_release_built_by_the_runners_is_taken() {
        let build = read_release(&release("9.0.0-1", false, ZIP, UPLOADER, DIGEST, AT)).unwrap();
        assert_eq!(build, Build { version: "9.0.0-1".into(), file: ZIP.into(), url: AT.into(), size: 84_611_513, sha256: DIGEST[7..].into() });
    }

    #[test]
    fn nothing_else_is() {
        assert!(read_release(&release("9.0.0-1", true, ZIP, UPLOADER, DIGEST, AT)).is_err(), "a prerelease");
        assert!(read_release(&release("9.0.0-1", false, ZIP, "somebody", DIGEST, AT)).is_err(), "uploaded by a person");
        assert!(read_release(&release("9.0.0-1", false, ZIP, UPLOADER, "", AT)).is_err(), "no digest");
        assert!(read_release(&release("9.0.0-1", false, ZIP, UPLOADER, "sha256:abc", AT)).is_err(), "half a digest");
        assert!(read_release(&release("9.0.0-1", false, ZIP, UPLOADER, DIGEST, "https://example.com/streamlink.zip")).is_err(), "somewhere else");
        assert!(read_release(&release("9.0.0-1", false, "streamlink-9.0.0-1-py315-arm64.zip", UPLOADER, DIGEST, AT)).is_err(), "the wrong machine");
        assert!(read_release(&release("../evil", false, ZIP, UPLOADER, DIGEST, AT)).is_err(), "an odd version");
        assert!(read_release("{\"message\":\"API rate limit exceeded\"}").is_err());
    }

    #[test]
    fn the_folder_says_which_version_it_is() {
        assert_eq!(version_of("streamlink-8.6.3-1-py315-x86_64"), Some("8.6.3-1"));
        assert_eq!(version_of("something"), None);
    }

    #[test]
    fn a_live_channel_gives_its_master_playlist_and_what_is_on() {
        let json = r#"{"plugin":"twitch","metadata":{"id":"1","author":"crab","category":"Just Chatting","title":"pinching"},
            "streams":{"audio_only":{"type":"hls","url":"https://a/audio.m3u8","master":"https://usher/master.m3u8"},
                       "best":{"type":"hls","url":"https://a/best.m3u8","master":"https://usher/master.m3u8"}}}"#;
        assert_eq!(read(json), Asked::Live(Stream { master: "https://usher/master.m3u8".into(), title: "pinching".into(), category: "Just Chatting".into(), session: None }));
    }

    #[test]
    fn without_a_master_the_best_stream_will_do() {
        let json = r#"{"streams":{"best":{"type":"hls","url":"https://a/best.m3u8"}}}"#;
        assert!(matches!(read(json), Asked::Live(s) if s.master == "https://a/best.m3u8"));
    }

    #[test]
    fn an_offline_channel_is_not_a_failure() {
        assert_eq!(read(r#"{"error":"No playable streams found on this URL: https://www.twitch.tv/crab"}"#), Asked::Offline);
        assert_eq!(read(r#"{"streams":{}}"#), Asked::Offline);
    }

    #[test]
    fn anything_else_is() {
        assert!(matches!(read(r#"{"error":"Unable to open URL"}"#), Asked::Failed(_)));
        assert!(matches!(read("Traceback"), Asked::Failed(_)));
    }

    #[test]
    fn what_it_says_names_no_channel() {
        let json = r#"{"error":"Unable to open URL: https://usher.ttvnw.net/api/v2/channel/hls/crab.m3u8?platform=web&p=1 (404 Client Error: Not Found for url: https://usher.ttvnw.net/api/v2/channel/hls/crab.m3u8?p=1)"}"#;
        let Asked::Failed(why) = read(json) else { panic!("not a failure") };
        assert_eq!(why, "Unable to open URL: https://usher.ttvnw.net/… (404 Client Error: Not Found for url: https://usher.ttvnw.net/…)");
        assert_eq!(without_paths("No plugin can handle URL: twitch.tv/crab."), "No plugin can handle URL: twitch.tv/….");
        assert_eq!(without_paths("timed out reaching https://twitch.tv"), "timed out reaching https://twitch.tv");
        assert_eq!(without_paths("it broke"), "it broke");
        assert_eq!(
            without_paths("(HTTPSConnectionPool(host='usher.ttvnw.net', port=443): Max retries exceeded with url: /api/v2/channel/hls/crab.m3u8?p=1 (Caused by"),
            "(HTTPSConnectionPool(host='usher.ttvnw.net', port=443): Max retries exceeded with url: /… (Caused by"
        );
        assert_eq!(without_paths("a / b"), "a / b");
    }
}
