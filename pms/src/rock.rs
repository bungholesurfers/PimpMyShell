//! What ROCK plays: ROCK is the PIMPBOX's name for Iliyas Jorio's port of Pangea Software's Cro-Mag Rally (the licence grants
//! no trademark, so the game isn't called that here), a program of the console's own (pms-rock.exe). Its data is the port's
//! 3.0.1 release's `Data`, which isn't PimpMyShell's to give: it's fetched only when you ask for it in the settings, after its
//! licence (CC BY-NC-SA 4.0), from the port's own release on GitHub, and kept only if the release hashes to exactly what's
//! expected, whoever served it. Nothing of it is in PimpMyShell's repository or its installer.
//!
//! It's kept in `%LOCALAPPDATA%\PimpMyShell\vidya\rock`, as POOM's games are in `vidya\poom`:
//! - `Data\`: the release's Data, as it comes, its songs too (162 MB; 91 without them): ROCK is silent for now, but they're for
//!   when it isn't. Its sandbox may read this folder, and not write it.
//! - `Data.txt`: what was unpacked there, a file a line, so that removing it takes exactly those and nothing else; written once all
//!   of it's there, which is how it's known to be (`installed`). `Data.unpacking.txt` while it's being unpacked.
//! - `License.txt`: its licence, as the release has it beside its Data.
//! - `saves\`: what the game writes (Pomme's preferences, its scores), the one folder its sandbox may write. Removing the data
//!   leaves it, as removing a WAD leaves POOM's saved games.
//! - the release's zip, while it comes (`.part`, which a download that was cut short carries on from) and is unpacked; then
//!   it's deleted.
//! - `card-fell-once.txt`, if the graphics card's OpenGL fell over as ROCK started on this PC, once in the last week: the
//!   PIMPBOX's console wrote it, naming itself, and starts ROCK with Microsoft's software OpenGL for as long as it runs
//!   (pms-pimpbox's games.rs). A second fall within that week makes it `software.txt`: then the console starts ROCK in software
//!   while that's there, until a week's gone by, the graphics driver changes, or ROCK's sandbox is switched on or off.
//!   `fallback` reads them, for the settings and the daemon to say; deleting them (`try_the_card_again`) has the next start try
//!   the card. Its sandbox may read them, and not write them.
//!
//! The zip is unpacked here, as Freedoom's and Streamlink's are, and only once it's hashed: it's then exactly the file the port
//! released, not anything anybody served. Only its `Data\` and licence are taken out: never its program or DLLs.
//!
//! PMS_ROCK_HOME=FOLDER keeps all of it there instead (for tests). PMS_WAD_SOURCE=FOLDER reads the zip from a folder rather than
//! the net, as it does WADs.

use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Component, Path, PathBuf};

use sha2::{Digest, Sha256};

use crate::wads::Download;

/// The port's licence, as its release has it beside its Data (`License.txt`), and its repository (LICENSE.md): shown before
/// anything's fetched.
pub const LICENSE: &str = include_str!("../../wads/cro-mag-rally-license.txt");

/// What the port's README says of whose it is, word for word: shown above the licence. English, as anything with legal weight is.
pub const LEGAL: &str = "Cro-Mag Rally © 2000 Pangea Software, Inc. Cro-Mag Rally is a trademark of Pangea Software, Inc. This version was made and re-released here (https://github.com/jorio/CroMagRally) under permission from Pangea Software, Inc.\n\nThis version is licensed under CC-BY-NC SA 4.0.";

/// The port's own page.
pub const PORT: &str = "https://github.com/jorio/CroMagRally";

const RELEASE: Download<'static> = Download {
    file: "CroMagRally-3.0.1-windows-x64.zip",
    url: "https://github.com/jorio/CroMagRally/releases/download/3.0.1/CroMagRally-3.0.1-windows-x64.zip",
    size: 131_554_621,
    // Ours, taken from the release itself: GitHub's API gives no digest for an asset this old.
    sha256: "94e6491d7d40ffe0e401096b126a370e3712036f73e5e0a2eb0ca9e13e6dac39",
};
/// The folder in the zip that the release is in: its Data, and its licence, are in that.
const TOP: &str = "CroMagRally-3.0.1/";
/// What its Data comes to, unpacked: 271 files.
const DATA_BYTES: u64 = 162_444_674;
/// What was unpacked into `Data\`, once all of it is; and while it's being unpacked. Its first line says which release it's of
/// (`RELEASE_SAID`, with the release's hash): one of another is the data of another version, which isn't this one's.
const MANIFEST: &str = "Data.txt";
/// How a list says its release, before the hash: with a colon, which no path in `Data\` has (`plain`).
const RELEASE_SAID: &str = "release: ";
/// The release a list that doesn't say is of: 3.0.1's, the only one there was before lists said (PimpMyShell 0.1.11).
const RELEASE_UNSAID: &str = "94e6491d7d40ffe0e401096b126a370e3712036f73e5e0a2eb0ca9e13e6dac39";
const UNPACKING: &str = "Data.unpacking.txt";
/// Its licence, beside its Data.
const LICENSE_FILE: &str = "License.txt";
/// What the console leaves when the card's OpenGL fell over a second time within a week, and ROCK draws in software for a week
/// (pms-pimpbox's games.rs, `REMEMBERED`, writes it in this form).
const FALLBACK: &str = "software.txt";
/// And when it fell over once, naming the console that keeps ROCK in software while it runs (games.rs's `FELL_ONCE`).
const FELL_ONCE: &str = "card-fell-once.txt";
/// How long the console keeps ROCK in software after the card's OpenGL fell over a second time, and how long it counts the
/// first fall against a second (games.rs's `REMEMBERED_FOR`).
const FALLBACK_FOR: u64 = 7 * 24 * 60 * 60;

/// ROCK draws in software on this PC, as the console found when the graphics card's OpenGL fell over as it started.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Fallback {
    /// Since when (the fall that did it), and a week after that: for a week's (`once` false), until when at the latest, when the
    /// card's tried again (sooner, if the graphics driver changes); after one fall, until when a second makes it a week.
    pub since: std::time::SystemTime,
    pub until: std::time::SystemTime,
    /// It fell over once: ROCK's in software only until the console starts again, not for a week.
    pub once: bool,
    /// Whether it fell over in its sandbox: switching the sandbox off has the card tried again, out of it.
    pub sandboxed: bool,
    /// Why, as the console said it, in English (a log's words: how it fell over, OpenGL's version and vendor, never the card).
    pub why: String,
}

/// Whether ROCK draws in software on this PC because the card's OpenGL fell over, and why: for the week (`software.txt`), or until
/// the console that fell back starts again (`card-fell-once.txt`, while that console runs). For the settings and the daemon to
/// say. None if it doesn't, or if what's there no longer counts by its age (the console forgets it at its next start then).
pub fn fallback() -> Option<Fallback> {
    fallback_with(0)
}

/// `fallback`, where `ours` is the console this process holds (0: none). Its handle keeps its number from going to another, so
/// one by that number is it: the studio, sandboxed, can't look at a process it wasn't handed.
pub fn fallback_with(ours: u32) -> Option<Fallback> {
    fallback_in(&home(), std::time::SystemTime::now(), &|pid, started| (ours != 0 && pid == ours) || console_runs(pid, started))
}

/// `fallback`, in `home`, `now`; `runs` says whether a console's still running, by its process's number and when it started.
fn fallback_in(home: &Path, now: std::time::SystemTime, runs: &dyn Fn(u32, u64) -> bool) -> Option<Fallback> {
    let read = |file: &str| {
        let text = std::fs::read_to_string(home.join(file)).ok()?;
        let value = |key: &str| text.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix('\t')).map(str::trim).map(str::to_string);
        let since: u64 = value("since")?.parse().ok()?;
        let at = |seconds: u64| std::time::UNIX_EPOCH + std::time::Duration::from_secs(seconds);
        let console = value("console").and_then(|c| {
            let (pid, started) = c.split_once(char::is_whitespace)?;
            Some((pid.trim().parse::<u32>().ok()?, started.trim().parse::<u64>().ok()?))
        });
        let fallback = Fallback { since: at(since), until: at(since.saturating_add(FALLBACK_FOR)), once: file == FELL_ONCE, sandboxed: value("sandboxed").as_deref() == Some("yes"), why: value("why").unwrap_or_default() };
        Some((fallback, value("first").is_some(), console))
    };
    // A week's: one written by a console from before a second fall was what it took (no `first`) is one fall, which the console
    // takes as such at its next start of ROCK, and tries the card.
    if let Some((week, true, _)) = read(FALLBACK)
        && now >= week.since
        && now < week.until
    {
        return Some(week);
    }
    // One fall's: for as long as the console that fell back runs, however long ago that was.
    let (once, _, Some((pid, started))) = read(FELL_ONCE)? else { return None };
    runs(pid, started).then_some(once)
}

/// Whether the process `pid` is running, and is the one that started at `started` (FILETIME ticks), not another given its number
/// since.
fn console_runs(pid: u32, started: u64) -> bool {
    use windows::Win32::Foundation::{CloseHandle, FILETIME, WAIT_TIMEOUT};
    use windows::Win32::System::Threading::{GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, WaitForSingleObject};
    let Ok(process) = (unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE, false, pid) }) else { return false };
    let (mut began, mut ended, mut kernel, mut user) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
    // Still running: one that's ended is still there while something holds it (the daemon, its console), and keeps its number.
    let running = unsafe { WaitForSingleObject(process, 0) } == WAIT_TIMEOUT;
    let same = unsafe { GetProcessTimes(process, &mut began, &mut ended, &mut kernel, &mut user) }.is_ok() && ((u64::from(began.dwHighDateTime) << 32) | u64::from(began.dwLowDateTime)) == started;
    let _ = unsafe { CloseHandle(process) };
    running && same
}

/// Has ROCK try the graphics card's OpenGL again at its next start: what says it's to draw in software goes, for the week or for
/// the console that's running, and so does the one fall that counted towards a week. Nothing to do if there's none. (The
/// console starts ROCK again when it's next put in or comes back on, not at once.)
pub fn try_the_card_again() -> Result<(), String> {
    for file in [FALLBACK, FELL_ONCE] {
        match std::fs::remove_file(home().join(file)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(format!("{file}: {e}")),
            _ => {}
        }
    }
    crate::log("ROCK: it'll try the graphics card's OpenGL again, as asked");
    Ok(())
}

/// Where it comes from, for the settings to say.
pub fn url() -> &'static str {
    RELEASE.url
}

/// How much there is to download, and how much it takes up once it's here, in bytes: for the settings to say.
pub fn sizes() -> (u64, u64) {
    (RELEASE.size, DATA_BYTES)
}

/// All of ROCK's: its data, its licence and its saves.
pub fn home() -> PathBuf {
    match std::env::var_os("PMS_ROCK_HOME").filter(|h| !h.is_empty()).and_then(|h| std::path::absolute(PathBuf::from(h)).ok()) {
        Some(elsewhere) => elsewhere,
        None => crate::wads::vidya().join("rock"),
    }
}

/// Its data, which it reads.
pub fn data() -> PathBuf {
    home().join("Data")
}

/// What it writes.
pub fn saves() -> PathBuf {
    home().join("saves")
}

/// Whether its data is here, all of it: unpacked whole. One look at one file.
pub fn installed() -> bool {
    installed_in(&home())
}

fn installed_in(home: &Path) -> bool {
    use std::io::BufRead;
    let Ok(file) = std::fs::File::open(home.join(MANIFEST)) else { return false };
    let first = std::io::BufReader::new(file).lines().next().and_then(Result::ok).unwrap_or_default();
    first.strip_prefix(RELEASE_SAID).unwrap_or(RELEASE_UNSAID) == RELEASE.sha256
}

/// Fetches it: the release, its hash checked, and then its Data and licence unpacked from it. Saying how far it's got as it goes
/// (`progress(done, total)`): the download, then the unpacking, in one. Its licence has to have been agreed to first (the
/// settings ask: notices::accepts_rock_license). A download cut short carries on where it stopped, the next time. Takes minutes:
/// not on a thread that's drawing.
pub fn get(progress: &dyn Fn(u64, u64)) -> Result<(), String> {
    let home = home();
    std::fs::create_dir_all(&home).map_err(|e| format!("{}: {e}", crate::shown(&home)))?;
    let zip = home.join(RELEASE.file);
    let total = RELEASE.size + DATA_BYTES;
    // One from before that was all there and checked, whose unpacking didn't finish, is unpacked again without fetching it.
    if !zip.is_file() {
        fetched(&RELEASE, &home, &|got| progress(got, total))?;
    }
    unpack(&zip, &home, &|done| progress(RELEASE.size + done, total))?;
    let _ = std::fs::remove_file(&zip);
    crate::log("ROCK: its data is here");
    Ok(())
}

/// Where the download is kept while it comes.
fn part_of(home: &Path, d: &Download) -> PathBuf {
    home.join(format!("{}.part", d.file))
}

/// What hands a stream's pieces on as they come (`fetch::Streamed`).
type Taker<'a> = dyn FnMut(crate::fetch::Streamed) -> Result<(), String> + 'a;

/// `d`, into `home` as `d.file`, once all of it's come and it hashes as it should: by way of a `.part`, which is carried on from
/// if it's there, and taken away if what it comes to isn't the file. Saying how many of its bytes are here as they come.
fn fetched(d: &Download, home: &Path, progress: &dyn Fn(u64)) -> Result<(), String> {
    fetched_from(d, home, progress, &mut |from, most, to| match std::env::var_os("PMS_WAD_SOURCE") {
        Some(folder) => from_folder(Path::new(&folder), d.file, from, to),
        // By way of pms-fetch.exe, as it comes: checked here, below, before anything's made of it.
        None => crate::fetch::stream(crate::net::Use::Downloads, d.url, from, most, 3, to).map_err(|e| format!("{}: {e}", d.url)),
    })
}

/// The file called `name` in `folder` (PMS_WAD_SOURCE's way), as a server that starts where it's asked to sends it: from `from`
/// bytes into it on.
fn from_folder(folder: &Path, name: &str, from: u64, to: &mut Taker) -> Result<u16, String> {
    let mut file = std::fs::File::open(folder.join(name)).map_err(|e| format!("{name}: {e}"))?;
    file.seek(SeekFrom::Start(from)).map_err(|e| e.to_string())?;
    to(crate::fetch::Streamed::From(from))?;
    let mut chunk = vec![0; 256 * 1024];
    loop {
        let n = file.read(&mut chunk).map_err(|e| e.to_string())?;
        if n == 0 {
            return Ok(200);
        }
        to(crate::fetch::Streamed::Bytes(&chunk[..n]))?;
    }
}

/// `fetched`, from `source`: asked for the file from so many bytes into it on, and for no more than so many bytes in all, it hands
/// them over as they come (`fetch::stream`'s way), and says the HTTP status.
fn fetched_from(d: &Download, home: &Path, progress: &dyn Fn(u64), source: &mut dyn FnMut(u64, u64, &mut Taker) -> Result<u16, String>) -> Result<(), String> {
    let part = part_of(home, d);
    let mut file = std::fs::OpenOptions::new().read(true).write(true).create(true).truncate(false).open(&part).map_err(|e| format!("{}: {e}", crate::shown(&part)))?;
    // What's there from before is hashed again, and carried on from; one that's more than it should be starts again.
    let mut hash = Sha256::new();
    let mut have = file.metadata().map_err(|e| e.to_string())?.len();
    if have > d.size {
        file.set_len(0).map_err(|e| e.to_string())?;
        have = 0;
    }
    let mut chunk = vec![0; 256 * 1024];
    let mut read = 0u64;
    while read < have {
        let n = file.read(&mut chunk).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        hash.update(&chunk[..n]);
        read += n as u64;
    }
    if have > 0 {
        crate::log(format!("ROCK: carrying on with its download, from {have} of {} bytes", d.size));
    }
    let mut written = have;
    let mut write = |piece: crate::fetch::Streamed| -> Result<(), String> {
        match piece {
            // Where the server's bytes start: where it was asked to; or, from one that sends all of it again, at the start, and
            // what's here goes.
            crate::fetch::Streamed::From(at) if at == written => Ok(()),
            crate::fetch::Streamed::From(0) => {
                file.set_len(0).and_then(|()| file.seek(SeekFrom::Start(0))).map_err(|e| e.to_string())?;
                hash = Sha256::new();
                written = 0;
                Ok(())
            }
            crate::fetch::Streamed::From(at) => Err(format!("the server carried on from {at}, where {written} bytes are here")),
            crate::fetch::Streamed::Bytes(bytes) => {
                written += bytes.len() as u64;
                if written > d.size {
                    return Err("that's not the file it should be: it's too big".into());
                }
                file.write_all(bytes).map_err(|e| format!("{}: {e}", crate::shown(&part)))?;
                hash.update(bytes);
                progress(written);
                Ok(())
            }
        }
    };
    if have < d.size {
        // As much as the whole file, wherever it starts: a server that won't start partway (or a proxy that leaves out what asks it
        // to) sends all of it again, which is taken from the start, above. More than the file is, it's not the file.
        let status = source(have, d.size, &mut write)?;
        if !(200..300).contains(&status) {
            return Err(format!("{}: {status}", d.url));
        }
    }
    drop(write);
    file.flush().map_err(|e| e.to_string())?;
    let size = file.metadata().map_err(|e| e.to_string())?.len();
    drop(file);
    if size != d.size {
        // Cut short: kept, to carry on from.
        return Err(format!("only {size} of its {} bytes came: try again, and it carries on from there", d.size));
    }
    if hex(&hash.finalize()) != d.sha256 {
        let _ = std::fs::remove_file(&part);
        return Err("that's not the file it should be: its hash doesn't match".into());
    }
    let whole = home.join(d.file);
    std::fs::rename(&part, &whole).map_err(|e| format!("{}: {e}", crate::shown(&whole)))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// A path in the zip as one under `Data\`, if that's where it is and it's a file: its parts, each a plain name.
fn in_data(name: &str) -> Option<PathBuf> {
    let rest = name.strip_prefix(TOP)?.strip_prefix("Data/")?;
    plain(rest)
}

/// `path` (with `/` or `\` between its parts) as a path of plain names only, and at least one: nothing that could reach out of the
/// folder it's in (no `..`, no root, no drive), nor a folder (ending with a separator).
fn plain(path: &str) -> Option<PathBuf> {
    if path.is_empty() || path.ends_with(['/', '\\']) || path.contains(':') {
        return None;
    }
    let parts: Vec<&str> = path.split(['/', '\\']).collect();
    let all_plain = parts.iter().all(|p| !p.is_empty() && Path::new(p).components().count() == 1 && matches!(Path::new(p).components().next(), Some(Component::Normal(_))));
    all_plain.then(|| parts.iter().collect())
}

/// Unpacks the Data and licence in `zip` (the release, checked) into `home`: what it unpacks is said in `Data.unpacking.txt`
/// first, so that one cut short can still be removed by name, and that's `Data.txt` once it's all there. Whatever was there
/// before is removed first. Saying how many bytes it's unpacked as it goes.
fn unpack(zip: &Path, home: &Path, progress: &dyn Fn(u64)) -> Result<(), String> {
    let file = std::fs::File::open(zip).map_err(|e| format!("{}: {e}", crate::shown(zip)))?;
    let mut archive = zip::ZipArchive::new(std::io::BufReader::new(file)).map_err(|e| e.to_string())?;
    let mut files: Vec<(usize, PathBuf)> = Vec::new();
    let mut license = None;
    for i in 0..archive.len() {
        let Some(name) = archive.name_for_index(i).and_then(|n| n.ok()).map(|n| n.to_string()) else { continue };
        if name == format!("{TOP}{LICENSE_FILE}") {
            license = Some(i);
        } else if let Some(path) = in_data(&name) {
            files.push((i, path));
        }
    }
    if files.is_empty() {
        return Err("there's no Data in it".into());
    }
    remove_data_in(home)?;
    let listed: String = std::iter::once(format!("{RELEASE_SAID}{}\n", RELEASE.sha256)).chain(files.iter().map(|(_, p)| format!("{}\n", p.display()))).collect();
    crate::config::write_whole(&home.join(UNPACKING), listed.clone())?;
    let data = home.join("Data");
    let mut done = 0u64;
    for (i, path) in &files {
        let mut entry = archive.by_index(*i).map_err(|e| e.to_string())?;
        let to = data.join(path);
        if let Some(folder) = to.parent() {
            std::fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", crate::shown(folder)))?;
        }
        let mut out = std::fs::File::create(&to).map_err(|e| format!("{}: {e}", crate::shown(&to)))?;
        // No more than the zip says it is, whatever it unpacks to.
        let said = entry.size();
        let copied = std::io::copy(&mut (&mut entry).take(said), &mut out).map_err(|e| format!("{}: {e}", crate::shown(&to)))?;
        if copied != said {
            return Err(format!("{}: cut short in the zip", path.display()));
        }
        done += copied;
        progress(done.min(DATA_BYTES));
    }
    if let Some(i) = license {
        let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
        let mut text = Vec::new();
        entry.read_to_end(&mut text).map_err(|e| e.to_string())?;
        std::fs::write(home.join(LICENSE_FILE), text).map_err(|e| e.to_string())?;
    }
    std::fs::rename(home.join(UNPACKING), home.join(MANIFEST)).map_err(|e| format!("{}: {e}", crate::shown(&home.join(MANIFEST))))
}

/// Removes its data: every file it unpacked, by the names it wrote down, and each folder they were in once that's left empty;
/// its licence, its lists, a download that's here, and what the console remembered of the graphics card (`software.txt`,
/// `card-fell-once.txt`). Its
/// saves stay. Nothing that isn't one of those is touched, whatever else is in its folder.
pub fn remove() -> Result<(), String> {
    let home = home();
    // Not here from the first moment, so that the console lets go of it (it puts another game in): what's left is removed by its
    // list all the same, now or the next time.
    if home.join(MANIFEST).is_file() {
        std::fs::rename(home.join(MANIFEST), home.join(UNPACKING)).map_err(|e| format!("{MANIFEST}: {e}"))?;
    }
    // A few tries while the game's files are still held open, until the console's let go of them.
    let mut tries = 0;
    loop {
        match remove_in(&home) {
            Err(_) if tries < 20 => {
                tries += 1;
                std::thread::sleep(std::time::Duration::from_millis(500));
            }
            done => {
                if done.is_ok() {
                    crate::log("ROCK: its data is removed");
                }
                return done;
            }
        }
    }
}

/// Whether anything of its data is here, whole or not: something to remove.
pub fn any_here() -> bool {
    let home = home();
    [MANIFEST.to_string(), UNPACKING.into(), format!("{}.part", RELEASE.file), RELEASE.file.into()].iter().any(|f| home.join(f).is_file())
}

fn remove_in(home: &Path) -> Result<(), String> {
    remove_data_in(home)?;
    // And what the console remembered of the graphics card here: with the data gone, nothing of ROCK's is left but its saves.
    for file in [RELEASE.file.to_string(), format!("{}.part", RELEASE.file), FALLBACK.to_string(), FELL_ONCE.to_string()] {
        match std::fs::remove_file(home.join(&file)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(format!("{file}: {e}")),
            _ => {}
        }
    }
    // An empty saves folder, and then the home, if that's left it empty too.
    let _ = std::fs::remove_dir(home.join("saves"));
    let _ = std::fs::remove_dir(home);
    Ok(())
}

/// What `remove_in` takes but the download: the files it unpacked, by their names, the folders they leave empty, its licence and
/// its lists.
fn remove_data_in(home: &Path) -> Result<(), String> {
    let data = home.join("Data");
    let mut folders = std::collections::BTreeSet::new();
    for list in [UNPACKING, MANIFEST] {
        let Ok(text) = std::fs::read_to_string(home.join(list)) else { continue };
        // Only a path of plain names, inside `Data\`: a list somebody's changed can't take anything from anywhere else.
        for path in text.lines().filter_map(|l| plain(l.trim())) {
            match std::fs::remove_file(data.join(&path)) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(format!("{}: {e}", path.display())),
                _ => {}
            }
            folders.extend(path.ancestors().skip(1).filter(|a| !a.as_os_str().is_empty()).map(Path::to_path_buf));
        }
    }
    // The deepest first, and only those left empty.
    let mut folders: Vec<PathBuf> = folders.into_iter().collect();
    folders.sort_by_key(|f| std::cmp::Reverse(f.components().count()));
    for folder in folders {
        let _ = std::fs::remove_dir(data.join(folder));
    }
    let _ = std::fs::remove_dir(&data);
    // The list last: while anything it names is left, it's there to say so.
    for file in [LICENSE_FILE, UNPACKING, MANIFEST] {
        match std::fs::remove_file(home.join(file)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(format!("{file}: {e}")),
            _ => {}
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder of the test's own, taken away by the exact names the test put in it.
    struct Scratch(PathBuf, Vec<PathBuf>);

    impl Scratch {
        fn new(what: &str) -> Scratch {
            let dir = std::env::temp_dir().join(format!("pms-rock-test-{what}-{}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            Scratch(dir, Vec::new())
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            for file in &self.1 {
                let _ = std::fs::remove_file(self.0.join(file));
            }
            let _ = std::fs::remove_dir(self.0.join("saves"));
            let _ = std::fs::remove_dir(&self.0);
        }
    }

    /// A zip as the release is laid out: its folder, its Data (in folders of its own), its licence, and its program, which isn't
    /// to be taken out.
    fn a_release() -> Vec<u8> {
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let deflated = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        for (name, body) in [
            ("CroMagRally-3.0.1/CroMagRally.exe", &b"MZ a program"[..]),
            ("CroMagRally-3.0.1/SDL2.dll", b"MZ a library"),
            ("CroMagRally-3.0.1/License.txt", b"the licence"),
            ("CroMagRally-3.0.1/Data/System/strings.csv", b"words"),
            ("CroMagRally-3.0.1/Data/Audio/CaveSong.aiff", &[7u8; 100_000]),
            ("CroMagRally-3.0.1/Data/Terrain/Crete/Crete.ter", b"a track"),
            ("CroMagRally-3.0.1/Data/../../escape.txt", b"nothing"),
            ("Elsewhere/Data/x.txt", b"nothing"),
        ] {
            zip.start_file(name, deflated).unwrap();
            zip.write_all(body).unwrap();
        }
        zip.add_directory("CroMagRally-3.0.1/Data/Empty/", deflated).unwrap();
        zip.finish().unwrap().into_inner()
    }

    #[test]
    fn only_plain_paths_inside_data_are_taken() {
        assert_eq!(in_data("CroMagRally-3.0.1/Data/System/strings.csv"), Some(PathBuf::from(r"System\strings.csv")));
        for name in ["CroMagRally-3.0.1/Data/../x", "CroMagRally-3.0.1/Data/", "CroMagRally-3.0.1/Data/Empty/", "CroMagRally-3.0.1/CroMagRally.exe", "Data/x", "CroMagRally-3.0.1/Data/C:/x", "CroMagRally-3.0.1/Data//x", "CroMagRally-3.0.1/Data/./x"] {
            assert_eq!(in_data(name), None, "{name}");
        }
        for listed in [r"..\pms.toml", r"C:\Windows\x", r"\x", "", r"a\..\..\b"] {
            assert_eq!(plain(listed), None, "{listed}");
        }
    }

    /// Unpacked, only the release's Data and licence come out, and it's known to be there; removed, exactly those go, and what
    /// else is in its folder stays (its saves, and anything of anybody's).
    #[test]
    fn its_data_comes_out_of_the_release_and_goes_by_name() {
        let mut scratch = Scratch::new("unpack");
        let home = scratch.0.clone();
        let zip = home.join("release.zip");
        std::fs::write(&zip, a_release()).unwrap();
        std::fs::create_dir_all(home.join("saves")).unwrap();
        std::fs::write(home.join("saves").join("Prefs"), "mine").unwrap();
        std::fs::write(home.join("notes.txt"), "somebody's").unwrap();
        scratch.1.extend([PathBuf::from("release.zip"), PathBuf::from(r"saves\Prefs"), PathBuf::from("notes.txt")]);
        assert!(!installed_in(&home));
        let said = std::cell::Cell::new(0);
        unpack(&zip, &home, &|done| said.set(done)).unwrap();
        assert!(installed_in(&home));
        assert_eq!(said.get(), 100_000 + 5 + 7, "what it unpacked, as it went");
        // Its list says which release it's of. One that says another is another version's data, not this one's; one that says
        // none (as 0.1.11 wrote them) is 3.0.1's.
        let list = std::fs::read_to_string(home.join(MANIFEST)).unwrap();
        assert!(list.starts_with(&format!("{RELEASE_SAID}{}\n", RELEASE.sha256)) && plain(list.lines().next().unwrap()).is_none());
        std::fs::write(home.join(MANIFEST), list.replacen(RELEASE.sha256, &"0".repeat(64), 1)).unwrap();
        assert!(!installed_in(&home), "another release's");
        std::fs::write(home.join(MANIFEST), list.lines().skip(1).map(|l| format!("{l}\n")).collect::<String>()).unwrap();
        assert_eq!(installed_in(&home), RELEASE.sha256 == RELEASE_UNSAID, "one that says none is 3.0.1's");
        std::fs::write(home.join(MANIFEST), &list).unwrap();
        assert_eq!(std::fs::read(home.join("Data").join("System").join("strings.csv")).unwrap(), b"words");
        assert_eq!(std::fs::read(home.join("Data").join("Audio").join("CaveSong.aiff")).unwrap().len(), 100_000, "the songs too");
        assert_eq!(std::fs::read(home.join(LICENSE_FILE)).unwrap(), b"the licence");
        for not in ["CroMagRally.exe", "SDL2.dll", "escape.txt", r"Data\x.txt", r"Data\Empty"] {
            assert!(!home.join(not).exists(), "{not}");
        }
        assert!(!scratch.0.parent().unwrap().join("escape.txt").exists());
        // Something of somebody's in its Data stays, and so does the folder it's in.
        std::fs::write(home.join("Data").join("Terrain").join("mine.txt"), "mine").unwrap();
        remove_in(&home).unwrap();
        assert!(!installed_in(&home));
        assert!(!home.join("Data").join("System").exists() && !home.join("Data").join("Audio").exists() && !home.join(LICENSE_FILE).exists());
        assert_eq!(std::fs::read_to_string(home.join("Data").join("Terrain").join("mine.txt")).unwrap(), "mine");
        assert_eq!(std::fs::read_to_string(home.join("saves").join("Prefs")).unwrap(), "mine", "its saves stay");
        assert!(home.join("notes.txt").is_file() && zip.is_file(), "and what isn't its");
        std::fs::remove_file(home.join("Data").join("Terrain").join("mine.txt")).unwrap();
        std::fs::remove_dir(home.join("Data").join("Terrain")).unwrap();
        std::fs::remove_dir(home.join("Data")).unwrap();
        // One cut short is removed by its list all the same; and a list somebody's changed reaches nothing outside.
        std::fs::create_dir_all(home.join("Data").join("System")).unwrap();
        std::fs::write(home.join("Data").join("System").join("strings.csv"), "half").unwrap();
        std::fs::write(home.join(UNPACKING), "System\\strings.csv\n..\\notes.txt\nC:\\Windows\\win.ini\n").unwrap();
        remove_in(&home).unwrap();
        assert!(!home.join("Data").exists() && !home.join(UNPACKING).exists());
        assert!(home.join("notes.txt").is_file());
        assert!(unpack(&home.join("notes.txt"), &home, &|_| {}).is_err(), "what isn't a zip");
    }

    /// The download, as it comes from a folder (PMS_WAD_SOURCE's way): into a `.part`, carried on from where one was cut short,
    /// kept only when it hashes as it should, and taken away when it doesn't.
    #[test]
    fn a_download_carries_on_and_is_kept_only_when_its_hash_matches() {
        let mut scratch = Scratch::new("fetch");
        let (home, source) = (scratch.0.clone(), scratch.0.join("saves"));
        std::fs::create_dir_all(&source).unwrap();
        let body: Vec<u8> = (0..700_000u32).map(|i| (i * 7 % 251) as u8).collect();
        std::fs::write(source.join("release.zip"), &body).unwrap();
        scratch.1.extend([PathBuf::from(r"saves\release.zip"), PathBuf::from("release.zip"), PathBuf::from("release.zip.part")]);
        let sha256 = hex(&Sha256::digest(&body));
        let d = Download { file: "release.zip", url: "https://example.invalid/release.zip", size: body.len() as u64, sha256: &sha256 };
        // SAFETY: no other test in this crate reads PMS_WAD_SOURCE.
        unsafe { std::env::set_var("PMS_WAD_SOURCE", &source) };
        // A third of it from before.
        std::fs::write(part_of(&home, &d), &body[..250_000]).unwrap();
        let last = std::cell::Cell::new(0);
        let got = fetched(&d, &home, &|n| last.set(n));
        assert_eq!(got, Ok(()));
        assert_eq!(last.get(), 700_000);
        assert_eq!(std::fs::read(home.join("release.zip")).unwrap(), body, "carried on, and whole");
        assert!(!part_of(&home, &d).exists());
        // One that isn't what it should be is taken away.
        std::fs::remove_file(home.join("release.zip")).unwrap();
        let wrong = Download { sha256: "00", ..d };
        assert!(fetched(&wrong, &home, &|_| {}).is_err_and(|e| e.contains("hash")));
        assert!(!part_of(&home, &wrong).exists() && !home.join("release.zip").exists());
        // And one that's more than it should be starts again.
        std::fs::write(part_of(&home, &d), vec![0u8; 800_000]).unwrap();
        assert_eq!(fetched(&d, &home, &|_| {}), Ok(()));
        assert_eq!(std::fs::read(home.join("release.zip")).unwrap(), body);
        unsafe { std::env::remove_var("PMS_WAD_SOURCE") };
    }

    /// A server that won't start partway (or a proxy that leaves out the Range it's asked for) sends the whole file again: the
    /// download takes it from the start, and isn't cut short for it. One that sends more than the file isn't kept on with.
    #[test]
    fn a_download_carried_on_takes_the_whole_file_from_a_server_that_wont_start_partway() {
        let mut scratch = Scratch::new("whole");
        let home = scratch.0.clone();
        scratch.1.extend([PathBuf::from("release.zip"), PathBuf::from("release.zip.part")]);
        let body: Vec<u8> = (0..700_000u32).map(|i| (i * 13 % 251) as u8).collect();
        let sha256 = hex(&Sha256::digest(&body));
        let d = Download { file: "release.zip", url: "https://example.invalid/release.zip", size: body.len() as u64, sha256: &sha256 };
        // As pms-fetch sends it: from the start, whatever was asked, a quarter of a megabyte at a time, and never more than the
        // most it was asked for.
        let whole = |extra: usize| {
            let body = body.clone();
            move |from: u64, most: u64, to: &mut Taker| -> Result<u16, String> {
                assert_eq!((from, most), (250_000, 700_000), "asked for the rest, as much as the whole file");
                let mut sent = body.clone();
                sent.extend(std::iter::repeat_n(0, extra));
                to(crate::fetch::Streamed::From(0))?;
                let mut got = 0;
                for piece in sent.chunks(256 * 1024) {
                    got += piece.len() as u64;
                    if got > most {
                        return Err("it's bigger than it should be".into());
                    }
                    to(crate::fetch::Streamed::Bytes(piece))?;
                }
                Ok(200)
            }
        };
        std::fs::write(part_of(&home, &d), &body[..250_000]).unwrap();
        let last = std::cell::Cell::new(0);
        assert_eq!(fetched_from(&d, &home, &|n| last.set(n), &mut whole(0)), Ok(()));
        assert_eq!((last.get(), std::fs::read(home.join("release.zip")).unwrap()), (700_000, body.clone()), "whole, from the start");
        std::fs::remove_file(home.join("release.zip")).unwrap();
        // More than the file: it stops there.
        std::fs::write(part_of(&home, &d), &body[..250_000]).unwrap();
        assert!(fetched_from(&d, &home, &|_| {}, &mut whole(10)).is_err_and(|e| e.contains("bigger")));
        assert!(!home.join("release.zip").exists());
    }

    /// What the console leaves when ROCK falls back to software (in games.rs's form) is read for the settings while it counts: a
    /// week's, after a second fall, while the week lasts; one fall's, while the console that fell back runs. And it goes with the
    /// data.
    #[test]
    fn rocks_falling_back_to_software_is_read_and_forgotten() {
        let mut scratch = Scratch::new("fallback");
        let home = scratch.0.clone();
        scratch.1.extend([PathBuf::from(FALLBACK), PathBuf::from(FELL_ONCE)]);
        let since = 1_795_910_400u64;
        let at = |s: u64| std::time::UNIX_EPOCH + std::time::Duration::from_secs(s);
        let (none, this) = (|_: u32, _: u64| false, |pid: u32, started: u64| (pid, started) == (4321, 134_090_000_000_000_000));
        assert_eq!(fallback_in(&home, at(since + 60), &this), None, "nothing there");
        let why = "it fell over before its first picture, exit code 0xc0000005 (an access violation), with OpenGL 4.6, from AMD, in its sandbox";
        let week = format!("# ROCK draws with Microsoft's software OpenGL on this PC...\r\nsince\t{since}\r\nsandboxed\tyes\r\ndrivers\t00ff00ff00ff00ff\r\nwhy\t{why}\r\nfirst\t{}\r\n", since - 86_400);
        std::fs::write(home.join(FALLBACK), &week).unwrap();
        let found = fallback_in(&home, at(since + 60), &none).expect("it counts");
        assert_eq!((found.since, found.until, found.sandboxed, found.once), (at(since), at(since + FALLBACK_FOR), true, false));
        assert!(found.why.starts_with("it fell over before its first picture") && found.why.ends_with("in its sandbox"), "{found:?}");
        assert_eq!(fallback_in(&home, at(since + FALLBACK_FOR), &none), None, "a week on, the console tries the card again");
        assert_eq!(fallback_in(&home, at(since - 1), &none), None, "a clock that's gone back");
        // One from before a second fall was what it took: one fall, which the console counts as that and tries the card.
        std::fs::write(home.join(FALLBACK), week.replace(&format!("first\t{}\r\n", since - 86_400), "")).unwrap();
        assert_eq!(fallback_in(&home, at(since + 60), &none), None);
        std::fs::remove_file(home.join(FALLBACK)).unwrap();
        // One fall: in software while the console that fell back runs, however long ago; not once it's gone, or for one not named.
        let once = format!("# The graphics card's OpenGL fell over here once...\r\nsince\t{since}\r\nsandboxed\tno\r\ndrivers\t00ff00ff00ff00ff\r\nwhy\t{why}\r\nconsole\t4321 134090000000000000\r\n");
        std::fs::write(home.join(FELL_ONCE), &once).unwrap();
        let found = fallback_in(&home, at(since + 60), &this).expect("while that console runs");
        assert_eq!((found.since, found.until, found.sandboxed, found.once), (at(since), at(since + FALLBACK_FOR), false, true));
        assert!(fallback_in(&home, at(since + FALLBACK_FOR + 60), &this).is_some(), "however long it runs");
        assert_eq!(fallback_in(&home, at(since + 60), &none), None, "a console that's gone");
        std::fs::write(home.join(FELL_ONCE), once.replace("console\t4321 134090000000000000\r\n", "")).unwrap();
        assert_eq!(fallback_in(&home, at(since + 60), &this), None, "one fall counted from before, with no console");
        // This test's own process runs; a number nothing has doesn't.
        let me = std::process::id();
        assert!(!console_runs(me, 0), "another that had its number");
        assert!(!console_runs(u32::MAX - 3, 0));
        // Removing the data takes them too, and nothing else.
        std::fs::write(home.join(FALLBACK), &week).unwrap();
        std::fs::create_dir_all(home.join("saves")).unwrap();
        std::fs::write(home.join("saves").join("Prefs"), "mine").unwrap();
        scratch.1.push(PathBuf::from(r"saves\Prefs"));
        remove_in(&home).unwrap();
        assert!(!home.join(FALLBACK).exists() && !home.join(FELL_ONCE).exists() && home.join("saves").join("Prefs").is_file());
    }

    /// The console's own record of when it started is what tells it from another given its number: this process, as the console
    /// writes itself down (games.rs's `this_console`), runs.
    #[test]
    fn a_running_console_is_told_by_its_number_and_when_it_started() {
        use windows::Win32::Foundation::FILETIME;
        use windows::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
        let (mut started, mut ended, mut kernel, mut user) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
        unsafe { GetProcessTimes(GetCurrentProcess(), &mut started, &mut ended, &mut kernel, &mut user) }.unwrap();
        let ticks = (u64::from(started.dwHighDateTime) << 32) | u64::from(started.dwLowDateTime);
        assert!(console_runs(std::process::id(), ticks));
        assert!(!console_runs(std::process::id(), ticks + 1));
    }

    #[test]
    fn the_licence_is_the_whole_of_it() {
        assert!(LICENSE.starts_with("# Creative Commons Attribution-NonCommercial-ShareAlike 4.0 International Public License"));
        assert!(LICENSE.trim_end().ends_with("including from the legal processes of any jurisdiction or authority."));
        assert_eq!(RELEASE.sha256.len(), 64);
        assert!(RELEASE.url.ends_with(RELEASE.file) && RELEASE.url.starts_with(PORT));
    }
}
