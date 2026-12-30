//! Software update, as Nagare does it: whether a newer PimpMyShell is out, and, for a copy the installer installed,
//! fetching that version's installer and running it silently - which stops the daemon, installs over it and starts it
//! again if it was running.
//!
//! What is stable enough to update to is the tag in the repository's `update/stable.txt`; on the latest channel, the
//! newest release published instead, its tag read off where GitHub's latest-release link redirects. Each release
//! carries a manifest of its installer, signed with the release key (`signing.rs`): the manifest is believed only if
//! the key signed it, names that very version and an installer named for it, and the installer is kept only if its
//! size and SHA-256 are the manifest's. The unsigned tag can at worst hold updates back.
//!
//! Every request goes to GitHub alone, over HTTPS alone - each redirect checked too - with TLS checked against
//! Mozilla's roots, bundled, timeouts, and a cap on every body's size. Nothing is sent but the requests themselves.
//! The installer is downloaded into %TEMP%\pms-update.
//!
//! PMS_UPDATE_SOURCE=FOLDER reads the files from FOLDER instead (stable.txt, latest.txt, the manifest, its
//! signature and the installer, side by side), to try all of it without publishing anything.

use std::path::{Path, PathBuf};

use crate::{signing, version};

/// Where the releases live.
pub const REPO: &str = "bungholesurfers/PimpMyShell";
/// The latest release's page; the latest channel reads its tag off where this redirects (a HEAD request).
/// Where the project lives.
pub const PROJECT_PAGE: &str = "https://github.com/bungholesurfers/PimpMyShell";
pub const RELEASES_PAGE: &str = "https://github.com/bungholesurfers/PimpMyShell/releases/latest";
/// What the stable channel reads first: the tag of the version it moves copies to.
pub const STABLE_URL: &str = "https://raw.githubusercontent.com/bungholesurfers/PimpMyShell/main/update/stable.txt";

/// Where a release's files are, under their version's tag.
pub const RELEASE_FILES: &str = "https://github.com/bungholesurfers/PimpMyShell/releases/download/";

/// Every address a check can use, for the settings to say. Each channel starts somewhere different; only when that names a
/// version newer than the running one does a check go on, to the release's manifest (`<tag>/pms-update.json`, its signature,
/// then the installer).
pub fn addresses() -> String {
    crate::lang::update::ADDRESSES.with(&[("stable", &STABLE_URL), ("latest", &RELEASES_PAGE), ("files", &RELEASE_FILES), ("approvals", &format!("{APPROVALS}update/"))])
}

/// Where the approvals of versions that may install themselves are (package.rs), each `v<version>.sig`.
const APPROVALS: &str = "https://raw.githubusercontent.com/bungholesurfers/PimpMyShell/main/";

/// The only hosts a request, or a redirect, may go to.
const HOSTS: [&str; 4] = ["github.com", "raw.githubusercontent.com", "objects.githubusercontent.com", "release-assets.githubusercontent.com"];
const MAX_TAG: u64 = 64;
const MAX_MANIFEST: u64 = 4096;
const MAX_LIST: u64 = 64 * 1024;
const MAX_SIGNATURE: u64 = signing::MAX_SIGNATURES;
const MAX_INSTALLER: u64 = 256 * 1024 * 1024;

/// What a check found.
#[derive(Clone, Debug, PartialEq)]
pub enum Status {
    UpToDate { stable: String },
    /// A newer version is out, but this copy wasn't installed by the installer (a portable or development copy).
    Available { version: String },
    /// Downloaded and checked, waiting to be run; `sha256` is the manifest's, checked again just before it runs.
    Ready { version: String, path: PathBuf, sha256: String },
    /// Unpacked beside this one, signed twice, and tried: it's switched to once nobody would notice (switching.rs), or when asked.
    InPlace { version: String },
    /// This version's installer ran before and PimpMyShell is still older: it didn't take. Rather than install it
    /// again and again, the check stops here and points at the releases page.
    Stuck { version: String },
    /// It was tried here, and doesn't work: a check by itself leaves it at that, till there's a newer one. `news`: that's just been
    /// found out, by its rehearsal.
    NotHere { version: String, news: bool },
}

/// Whether this copy was installed by the installer (and so can update itself): it runs from
/// %LOCALAPPDATA%\Programs\PimpMyShell, or a version's folder in it.
pub fn installed() -> bool {
    if cfg!(feature = "trial") {
        return true;
    }
    let here = crate::versions::Place::here().map(|p| p.base);
    let programs = std::env::var_os("LOCALAPPDATA").map(|l| PathBuf::from(l).join("Programs").join("PimpMyShell"));
    matches!((here, programs), (Some(a), Some(b)) if a.to_string_lossy().eq_ignore_ascii_case(&b.to_string_lossy()))
}

/// What a check is asked to do.
#[derive(Clone, Copy, Debug, Default)]
pub struct Ask {
    /// Download the new version's installer too (only an installed copy does).
    pub install: bool,
    /// A check the daemon made by itself: a version whose installer ran before without taking is left alone
    /// (`Stuck`); one the user asked for tries it again.
    pub automatic: bool,
    /// Reinstall: the channel's version whatever this one is - the same, or even older - still only as its signed
    /// manifest describes it.
    pub force: bool,
    /// The newest release published, rather than the stable tag.
    pub latest: bool,
    /// A version that's approved for it may be got ready to install itself (`update_itself`), rather than its installer.
    pub itself: bool,
    /// This version's on trial: it has to show that it could tell a good release from any other, by its own (`own`).
    pub own: bool,
}

/// The check, and (for an installed copy, with `install`) the download. Blocking: call it from a thread of its own.
/// `progress` hears (done, total) bytes while downloading. Nothing is installed here: `install()` does that, once
/// the user has said so, or the supervisor, for one that may install itself. `settings`: this copy's, which such a one is tried on.
pub fn check(ask: Ask, settings: &Path, progress: &dyn Fn(u64, u64)) -> Result<Status, String> {
    let source = Source::new();
    let which = if ask.latest { "latest release's" } else { "stable" };
    let tag = if ask.latest { source.latest()? } else { String::from_utf8(source.fetch(STABLE_URL, MAX_TAG)?).map_err(|_| "the stable tag is not text")? };
    let tag = tag.trim();
    let stable = version::parse(tag).ok_or(format!("the {which} tag {tag:?} is not a version"))?;
    let stable = format!("{}.{}.{}", stable.0, stable.1, stable.2);
    if ask.own {
        own(&source).map_err(|e| format!("this version, {}, couldn't check its own release: {e}", version::CURRENT))?;
        if !ask.latest && version::newer(version::CURRENT, &stable) {
            return Err(format!("this version, {}, was taken back: stable is {stable}", version::CURRENT));
        }
    }
    if !ask.force && !version::newer(&stable, version::CURRENT) {
        return Ok(Status::UpToDate { stable });
    }
    // Only the tag's own characters go into the URLs: v, digits and dots, which parse() has checked.
    let tag = format!("v{stable}");
    let manifest = source.fetch(&release_url(&tag, signing::MANIFEST), MAX_MANIFEST)?;
    let signature = String::from_utf8(source.fetch(&release_url(&tag, signing::SIGNATURE), MAX_SIGNATURE)?).map_err(|_| "the signature is not text")?;
    let m = signing::verify(&manifest, &signature, &keys(signing::PUBLIC_KEYS))?;
    if m.version != stable {
        return Err(format!("the release's manifest is for {}, not {stable}", m.version));
    }
    if m.size > MAX_INSTALLER {
        return Err(format!("the installer would be {} MB", m.size / 1_000_000));
    }
    if !ask.install || !installed() {
        return Ok(Status::Available { version: stable });
    }
    if ask.itself {
        match in_place(&source, &tag, &stable, settings, progress) {
            Ok(()) => return Ok(Status::InPlace { version: stable }),
            Err(Not::Here { why, news }) if ask.automatic => {
                crate::log(format!("update: {stable} isn't for this PC: {why}"));
                return Ok(Status::NotHere { version: stable, news });
            }
            // The next check does it: there's nothing against it.
            Err(Not::Now(why)) => return Err(why),
            // Its installer then, for a click, as ever.
            Err(Not::Here { why, .. } | Not::Itself(why)) => crate::log(format!("update: {stable} can't install itself: {why}")),
        }
    }
    if ask.automatic && tried().as_deref() == Some(stable.as_str()) {
        return Ok(Status::Stuck { version: stable });
    }
    let path = download(&source, &tag, &m.installer, m.size, &m.sha256, progress)?;
    Ok(Status::Ready { version: stable, path, sha256: m.sha256 })
}

/// The installer's entry in Windows' list of apps (installer/pms.iss's AppId).
const ENTRY: windows_core::PCWSTR = windows_core::w!(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{7C3E2F4A-9B61-4D8E-A2C5-5E1F0B7D9A36}_is1");

/// Has Windows' list of apps say this version, where it's come by itself: the installer wrote the one it installed. Only an entry
/// that's there, and says another, is written to.
pub fn say_version() {
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ, RegGetValueW, RegSetKeyValueW};
    const NAME: windows_core::PCWSTR = windows_core::w!("DisplayVersion");
    if cfg!(feature = "trial") || !installed() {
        return;
    }
    let (mut was, mut size) = ([0u16; 64], 128u32);
    if unsafe { RegGetValueW(HKEY_CURRENT_USER, ENTRY, NAME, RRF_RT_REG_SZ, None, Some(was.as_mut_ptr().cast()), Some(&mut size)) }.is_err() {
        return;
    }
    let value: Vec<u16> = version::CURRENT.encode_utf16().chain([0]).collect();
    if was.starts_with(&value) {
        return;
    }
    let wrote = unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, ENTRY, NAME, REG_SZ.0, Some(value.as_ptr().cast()), size_of_val(&value[..]) as u32) };
    if wrote.is_err() {
        crate::log(format!("update: couldn't tell Windows' list of apps this version (error {})", wrote.0));
    }
}

/// The list of the release `version`, if it may install itself: signed, approved and its own. As it was, and as read.
fn approved(source: &Source, tag: &str, version: &str) -> Result<(Vec<u8>, crate::package::Package), String> {
    use crate::package;
    let text = |bytes: Vec<u8>| String::from_utf8(bytes).map_err(|_| "a signature is not text".to_string());
    let approval = text(source.fetch(&format!("{APPROVALS}{}", package::approval_file(version)), MAX_SIGNATURE).map_err(|e| format!("no approval ({e})"))?)?;
    let list = source.fetch(&release_url(tag, package::LIST), MAX_LIST)?;
    let signature = text(source.fetch(&release_url(tag, package::SIGNATURE), MAX_SIGNATURE)?)?;
    let p = package::verify(&list, &signature, &approval, &keys(signing::PUBLIC_KEYS), &keys(signing::APPROVAL_KEYS))?;
    if p.version != version {
        return Err(format!("the package's list is for {}", p.version));
    }
    Ok((list, p))
}

/// Whether this version finds its own release good, everything about it that a newer one would have to show: the manifest, the list and
/// the approval it came with. One that doesn't would never take another.
fn own(source: &Source) -> Result<(), String> {
    let tag = format!("v{}", version::CURRENT);
    let manifest = source.fetch(&release_url(&tag, signing::MANIFEST), MAX_MANIFEST)?;
    let signature = String::from_utf8(source.fetch(&release_url(&tag, signing::SIGNATURE), MAX_SIGNATURE)?).map_err(|_| "the signature is not text")?;
    let m = signing::verify(&manifest, &signature, &keys(signing::PUBLIC_KEYS))?;
    if m.version != version::CURRENT {
        return Err(format!("the release's manifest is for {}", m.version));
    }
    approved(source, &tag, version::CURRENT).map(drop)
}

/// How long another of PimpMyShell's programs gets to be done with the versions there are, before it's left for another check.
const HELD: std::time::Duration = std::time::Duration::from_secs(10);

/// Why a version isn't got ready to install itself.
enum Not {
    /// It can't, by itself.
    Itself(String),
    /// It may well, another time.
    Now(String),
    /// It was tried on this PC, and doesn't work here. `news`: that's just been found out for good.
    Here { why: String, news: bool },
}

impl From<String> for Not {
    fn from(why: String) -> Not {
        Not::Itself(why)
    }
}

/// Gets `version` ready to install itself, if it's approved for that and nothing's against it: its list believed only with both
/// signatures on it (package.rs), the zip only as the list has it, and the whole of it tried before it counts as ready.
fn in_place(source: &Source, tag: &str, version: &str, settings: &Path, progress: &dyn Fn(u64, u64)) -> Result<(), Not> {
    use crate::{unpack, versions};
    let place = versions::Place::here().ok_or("no folder".to_string())?;
    // All the while: till the file names it, whoever sweeps would take it for one that nothing needs. (A sweep's soon done.)
    let _held = unpack::Hold::take(&place, HELD).ok_or(Not::Now("the versions there are being seen to by another of PimpMyShell's programs".into()))?;
    let mut state = place.state_in_time().map_err(Not::Now)?;
    state.settle(installed_version(&place));
    if state.refused.iter().any(|r| r == version) {
        return Err(Not::Here { why: "it was tried, and didn't work here".into(), news: false });
    }
    if state.current.as_deref() == Some(version) {
        return Err("it's the one that should be running, but Windows wouldn't start it".to_string().into());
    }
    if !state.takes(version, version::CURRENT) {
        return Err("this one's still on trial".to_string().into());
    }
    // One that's ready already is looked at again all the same: what was approved may have been thought better of.
    let (list, p) = approved(source, tag, version)?;
    if state.ready.as_deref() == Some(version) && unpack::is_that(&place.folder(Some(version)), version, &list) {
        return Ok(());
    }
    if p.format != versions::FORMAT {
        return Err(format!("it goes by a newer way of installing (format {})", p.format).into());
    }
    let zip = download(source, tag, &p.zip, p.size, &p.sha256, progress)?;
    let unpacked = unpack::unpack(&zip, &list, &p, &place);
    clear(&folder());
    let dir = unpacked?;
    let tried = crate::rehearsal::of(&dir, settings);
    // What the file says now: the trying took a while.
    let mut state = place.state_in_time().map_err(Not::Now)?;
    state.settle(installed_version(&place));
    // It gets a second rehearsal, another time: the PC may have been busy, or going to sleep.
    let again = state.doubted.take().as_deref() == Some(version);
    match &tried {
        Ok(()) => state.ready = Some(version.to_string()),
        Err(_) if again => state.refuse(version),
        Err(_) => state.doubted = Some(version.to_string()),
    }
    place.save(&state)?;
    if tried.is_err() {
        unpack::sweep(&place);
    }
    tried.map_err(|e| Not::Here { why: format!("it didn't get through its rehearsal{}: {e}", if again { " again" } else { "" }), news: again })
}

/// The version of the installed folder's programs, which is this one's unless this one's in a folder of its own: then it's the
/// supervisor's to say, which settles the file at every start, and what's in the file is newer than it.
fn installed_version(place: &crate::versions::Place) -> &'static str {
    let here = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf));
    if here.as_deref() == Some(&*place.base) { version::CURRENT } else { "0.0.0" }
}

/// `list`, with a trial build's own keys beside it: only a build made for trying this out has any (`--features trial`).
fn keys(list: &[&'static str]) -> Vec<&'static str> {
    #[cfg(feature = "trial")]
    let list = &[list, signing::TRIAL_KEYS].concat();
    list.to_vec()
}

/// Whether new versions would install themselves here, by what `config` says, once it may check by itself: what the first question says
/// of it.
pub fn itself_here(config: &crate::config::Config) -> bool {
    config.update_itself && installed() && can_itself()
}

/// Whether any version could install itself: this build knows the key that approves them.
pub fn can_itself() -> bool {
    !keys(signing::APPROVAL_KEYS).is_empty()
}

/// The file in the download folder naming the version whose installer last ran.
const TRIED: &str = "tried.txt";

/// The version whose installer last ran, while PimpMyShell is still older than it: that install didn't take.
pub fn tried() -> Option<String> {
    let v = std::fs::read_to_string(folder().join(TRIED)).ok()?;
    let v = v.trim().to_string();
    version::newer(&v, version::CURRENT).then_some(v)
}

/// Clears away a finished update: once PimpMyShell is the version last installed, or newer, the installer and what
/// went with it go. The daemon calls it a minute into each run (the installer that started it has exited by then). True if
/// that's just happened: the version last installed is this one.
pub fn tidy() -> bool {
    let dir = folder();
    let Ok(v) = std::fs::read_to_string(dir.join(TRIED)) else { return false };
    if version::newer(v.trim(), version::CURRENT) {
        return false;
    }
    clear(&dir);
    v.trim() == version::CURRENT
}

/// Whether `name` is a file the updater puts in its folder: an installer (`pms-setup-*.exe`, `.exe.part` while it
/// downloads), the log it ran with, `tried.txt`; or a version that installs itself (`pms-portable-*.zip`).
fn ours(name: &str) -> bool {
    let named = |start: &str, ends: &[&str]| name.starts_with(start) && ends.iter().any(|end| name.ends_with(end));
    name == TRIED || named("pms-setup-", &[".exe", ".exe.part", ".log"]) || named("pms-portable-", &[".zip", ".zip.part"])
}

/// Empties the download folder of the updater's own files (`ours`) and removes it if that leaves it empty. Nothing
/// else in it is touched, nor anything that isn't a plain file (a folder, a link), nor anything outside it.
fn clear(dir: &Path) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        // DirEntry's file type is the entry's own: a link is a link, not what it points at.
        if ours(&entry.file_name().to_string_lossy()) && entry.file_type().is_ok_and(|t| t.is_file()) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
    let _ = std::fs::remove_dir(dir);
}

/// The daemon's checks: the first a run makes waits FIRST after it starts (a random time in it, so that sign-in
/// isn't slowed and many PCs don't ask GitHub at once), the next waits EVERY after one that worked, RETRY after one
/// that failed. The last check's time is kept in `update-checked.txt` (in %LOCALAPPDATA%\PimpMyShell), so that
/// signing in again doesn't check again.
pub const FIRST: (u64, u64) = (60, 30 * 60);
pub const EVERY: (u64, u64) = (24 * 3600, 48 * 3600);
pub const RETRY: (u64, u64) = (2 * 3600, 6 * 3600);
const CHECKED: &str = "update-checked.txt";

/// Seconds since 1970.
pub fn unix_now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// A random time in `range` (seconds).
pub fn random_secs((low, high): (u64, u64)) -> u64 {
    let mut b = [0u8; 8];
    let _ = getrandom::fill(&mut b);
    low + u64::from_le_bytes(b) % (high - low).max(1)
}

/// When the daemon's next check is due (unix seconds): a while after it starts, and no sooner than a day or two
/// after the last check that worked.
pub fn next_check() -> u64 {
    // Trying it out (PMS_UPDATE_SOURCE): the first check comes at once, whenever the last one was.
    if std::env::var_os("PMS_UPDATE_SOURCE").is_some() {
        return unix_now() + 5;
    }
    let first = unix_now() + random_secs(FIRST);
    match last_worked() {
        Some(t) => first.max(t + random_secs(EVERY)),
        None => first,
    }
}

/// When a check last worked (unix seconds), if one ever has. A time in the future (a clock set back) counts as no time at all.
pub fn last_worked() -> Option<u64> {
    let last = std::fs::read_to_string(pms_tap::data_dir().join(CHECKED)).ok().and_then(|t| t.trim().parse::<u64>().ok());
    last.filter(|&t| t <= unix_now())
}

/// Notes that a check worked, now.
pub fn checked() {
    let _ = std::fs::write(pms_tap::data_dir().join(CHECKED), unix_now().to_string());
}

/// A version's release page on GitHub. `version` is one `version::parse` took (digits and dots).
pub fn release_page(version: &str) -> String {
    format!("https://github.com/{REPO}/releases/tag/v{version}")
}

fn release_url(tag: &str, file: &str) -> String {
    format!("https://github.com/{REPO}/releases/download/{tag}/{file}")
}

fn folder() -> PathBuf {
    std::env::temp_dir().join("pms-update")
}

/// Downloads `name`, the installer or the zip a signed list names, into %TEMP%\pms-update, checks its size and SHA-256, returns its
/// path.
fn download(source: &Source, tag: &str, name: &str, size: u64, sha256: &str, progress: &dyn Fn(u64, u64)) -> Result<PathBuf, String> {
    use sha2::{Digest, Sha256};
    use std::io::{Read, Write};
    let _one_at_a_time = DownloadLock::take()?;
    let dir = folder();
    // There already, and nothing wrong with it: a check that comes round again needn't fetch it again.
    if crate::unpack::is(&dir.join(name), size, sha256).is_ok() {
        return Ok(dir.join(name));
    }
    clear(&dir);
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let part = dir.join(format!("{name}.part"));
    let path = dir.join(name);
    let mut reader = source.open(&release_url(tag, name), size, progress)?;
    let mut file = std::fs::File::create(&part).map_err(|e| format!("{}: {e}", part.display()))?;
    let mut hash = Sha256::new();
    let (mut done, mut buf) = (0u64, vec![0u8; 64 * 1024]);
    loop {
        let n = reader.read(&mut buf).map_err(|e| format!("the download broke off: {e}"))?;
        if n == 0 {
            break;
        }
        done += n as u64;
        if done > size {
            return Err(format!("{name} is larger than its list says"));
        }
        hash.update(&buf[..n]);
        file.write_all(&buf[..n]).map_err(|e| format!("{}: {e}", part.display()))?;
        progress(done, size);
    }
    file.flush().map_err(|e| e.to_string())?;
    drop(file);
    if done != size {
        return Err(format!("{name} is {done} bytes, its list says {size}"));
    }
    if signing::hex(&hash.finalize()) != sha256 {
        let _ = std::fs::remove_file(&part);
        return Err(format!("{name}'s SHA-256 is not its list's"));
    }
    std::fs::rename(&part, &path).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(path)
}

/// The download folder is one: the daemon and the settings could otherwise each clear it under the other's download.
/// A named mutex for the session, held while a download runs; the second to come waits (up to the downloads'
/// own time limit) and then downloads afresh.
struct DownloadLock(windows::Win32::Foundation::HANDLE);

impl DownloadLock {
    fn take() -> Result<DownloadLock, String> {
        use windows::Win32::Foundation::{WAIT_ABANDONED, WAIT_OBJECT_0};
        use windows::Win32::System::Threading::{CreateMutexW, WaitForSingleObject};
        let handle = unsafe { CreateMutexW(None, false, windows_core::w!(r"Local\PimpMyShellUpdateDownload")) }.map_err(|e| format!("the download's lock: {e}"))?;
        let lock = DownloadLock(handle);
        // An abandoned mutex (a process died mid-download) is ours all the same: the folder is cleared first anyway.
        match unsafe { WaitForSingleObject(handle, 600_000) } {
            WAIT_OBJECT_0 | WAIT_ABANDONED => Ok(lock),
            _ => Err("another download of the update is still running".into()),
        }
    }
}

impl Drop for DownloadLock {
    fn drop(&mut self) {
        use windows::Win32::Foundation::CloseHandle;
        use windows::Win32::System::Threading::ReleaseMutex;
        unsafe {
            let _ = ReleaseMutex(self.0);
            let _ = CloseHandle(self.0);
        }
    }
}

/// Runs the downloaded installer of `version` silently, on its own: it stops the daemon, installs, and starts it
/// again if it was running. `settings_open` is for settings about to close for it, which it can't see, to come back.
/// Its log goes beside it, and `tried` names the version first. The file is hashed once more first, against
/// the signed manifest's `sha256`: it sat in %TEMP% since the download, and is run only as it was checked. The
/// updater's own test variable isn't handed on.
pub fn install(path: &Path, version: &str, sha256: &str, settings_open: bool) -> Result<(), String> {
    use sha2::{Digest, Sha256};
    use std::os::windows::process::CommandExt;
    const DETACHED_PROCESS: u32 = 0x0000_0008;
    const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
    use std::io::Read;
    use std::os::windows::fs::OpenOptionsExt;
    const FILE_SHARE_READ: u32 = 1;
    // Held open, sharing only reading, from the hash until the installer has started: nothing can write it between.
    let mut held = std::fs::OpenOptions::new().read(true).share_mode(FILE_SHARE_READ).open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut bytes = Vec::new();
    held.read_to_end(&mut bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    if signing::hex(&Sha256::digest(&bytes)) != sha256 {
        drop(held);
        let _ = std::fs::remove_file(path);
        return Err("the downloaded installer changed since it was checked; it was removed".into());
    }
    std::fs::write(folder().join(TRIED), version).map_err(|e| format!("{}: {e}", folder().display()))?;
    let log = path.with_extension("log");
    let started = pms_spawn::apart(|| {
        std::process::Command::new(path)
            .args(["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART"])
            .args(settings_open.then_some("/SETTINGS=1"))
            .arg(format!("/LOG={}", log.display()))
            .env_remove("PMS_UPDATE_SOURCE")
            .creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP)
            .spawn()
    })
    .map(|_| ())
        .map_err(|e| format!("could not start the installer: {e}"));
    drop(held);
    started
}

/// Where the files come from: GitHub, by way of pms-fetch.exe (fetch.rs), or a folder (PMS_UPDATE_SOURCE).
enum Source {
    Web,
    Folder(PathBuf),
}

impl Source {
    fn new() -> Self {
        match std::env::var_os("PMS_UPDATE_SOURCE") {
            Some(dir) => Source::Folder(PathBuf::from(dir)),
            None => Source::Web,
        }
    }

    fn fetch(&self, url: &str, limit: u64) -> Result<Vec<u8>, String> {
        use std::io::Read;
        let mut out = Vec::new();
        self.open(url, limit, &|_, _| {})?.read_to_end(&mut out).map_err(|e| format!("reading {}: {e}", host(url)))?;
        Ok(out)
    }

    fn latest(&self) -> Result<String, String> {
        match self {
            Source::Web => latest_tag(),
            Source::Folder(_) => String::from_utf8(self.fetch("latest.txt", MAX_TAG)?).map_err(|_| "latest.txt is not text".into()),
        }
    }

    fn open(&self, url: &str, limit: u64, progress: &dyn Fn(u64, u64)) -> Result<Box<dyn std::io::Read + Send>, String> {
        match self {
            Source::Web => get(url, limit, progress).map(|bytes| Box::new(std::io::Cursor::new(bytes)) as Box<dyn std::io::Read + Send>),
            Source::Folder(dir) => {
                use std::io::Read;
                let mut parts = url.rsplit('/');
                let (name, tag) = (parts.next().unwrap_or_default(), parts.next().unwrap_or_default());
                // A release in a folder of its own, by its tag, or the only one there is.
                let own = dir.join(tag).join(name);
                let path = if !tag.is_empty() && own.is_file() { own } else { dir.join(name) };
                let file = std::fs::File::open(&path).map_err(|e| format!("{}: {e}", path.display()))?;
                Ok(Box::new(file.take(limit + 1)))
            }
        }
    }
}

fn host(url: &str) -> &str {
    url.strip_prefix("https://").unwrap_or(url).split(['/', ':', '?']).next().unwrap_or_default()
}

/// Whether a request (or redirect) to `url` may be made: HTTPS, no user or port, one of GitHub's hosts.
pub fn allowed(url: &str) -> Result<(), String> {
    let Some(rest) = url.strip_prefix("https://") else { return Err(format!("refused a request that is not HTTPS: {url}")) };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    if authority.contains('@') || authority.contains(':') {
        return Err(format!("refused a request with a user or a port: {url}"));
    }
    if !HOSTS.contains(&authority.to_ascii_lowercase().as_str()) {
        return Err(format!("refused a request to {authority}, which is not GitHub"));
    }
    Ok(())
}

/// Where a redirect from `url` to `location` goes.
fn redirected(url: &str, location: &[u8]) -> Result<String, String> {
    let location = std::str::from_utf8(location).ok().filter(|l| !l.is_empty()).ok_or(format!("{} redirected nowhere", host(url)))?;
    Ok(if location.starts_with('/') { format!("https://{}{location}", host(url)) } else { location.to_string() })
}

/// GET `url`, by way of pms-fetch.exe, following up to five redirects by hand, each checked by `allowed`. At most `limit` bytes.
fn get(url: &str, limit: u64, progress: &dyn Fn(u64, u64)) -> Result<Vec<u8>, String> {
    let mut url = url.to_string();
    for _ in 0..=5 {
        allowed(&url)?;
        let got = crate::fetch::download(crate::net::Use::Updates, &url, limit, 0, progress).map_err(|e| format!("{}: {e}", host(&url)))?;
        if (300..400).contains(&got.status) {
            url = redirected(&url, &got.body)?;
            continue;
        }
        if got.status != 200 {
            return Err(format!("{} answered {}", host(&url), got.status));
        }
        return Ok(got.body);
    }
    Err("too many redirects".into())
}

/// The newest release's tag, from where GitHub's latest-release link redirects (a HEAD request, by way of pms-fetch.exe).
fn latest_tag() -> Result<String, String> {
    allowed(RELEASES_PAGE)?;
    let got = crate::fetch::fetch(crate::net::Use::Updates, crate::fetch::Kind::Head, RELEASES_PAGE, std::time::Duration::from_secs(60), 0, 0).map_err(|e| format!("{}: {e}", host(RELEASES_PAGE)))?;
    if !(300..400).contains(&got.status) {
        return Err(format!("{} answered {} for the latest release", host(RELEASES_PAGE), got.status));
    }
    latest_from(&redirected(RELEASES_PAGE, &got.body)?)
}

fn latest_from(location: &str) -> Result<String, String> {
    let location = location.strip_prefix("https://github.com").unwrap_or(location);
    let prefix = format!("/{REPO}/releases/tag/");
    location
        .strip_prefix(prefix.as_str())
        .filter(|tag| !tag.is_empty() && !tag.contains(['/', '?', '#']))
        .map(str::to_string)
        .ok_or("no release is published yet".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn latest() {
        assert_eq!(latest_from("https://github.com/bungholesurfers/PimpMyShell/releases/tag/v0.1.3").as_deref(), Ok("v0.1.3"));
        assert!(latest_from("https://github.com/bungholesurfers/PimpMyShell/releases").is_err());
        assert!(latest_from("https://github.com/someone/Else/releases/tag/v9.9.9").is_err());
    }

    #[test]
    fn only_ours_cleared() {
        for n in ["tried.txt", "pms-setup-0.1.1.exe", "pms-setup-0.1.1.exe.part", "pms-setup-0.1.1.log", "pms-portable-0.1.1.zip", "pms-portable-0.1.1.zip.part"] {
            assert!(ours(n), "{n}");
        }
        for n in ["pms.toml", "setup.exe", "pms-setup-0.1.1.txt", "x-pms-setup-0.1.1.exe", "tried.txt.bak", "pms-setup-0.1.1.exe.lnk", "portable.zip", "pms-portable-0.1.1.7z"] {
            assert!(!ours(n), "{n}");
        }
        let dir = std::env::temp_dir().join(format!("pms-clear-test-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("pms-setup-9.9.9.exe")).unwrap(); // a folder named like an installer stays
        std::fs::write(dir.join("pms-setup-9.9.9.log"), "x").unwrap();
        std::fs::write(dir.join("keep.txt"), "x").unwrap();
        clear(&dir);
        assert!(!dir.join("pms-setup-9.9.9.log").exists());
        assert!(dir.join("keep.txt").exists() && dir.join("pms-setup-9.9.9.exe").is_dir());
        std::fs::remove_file(dir.join("keep.txt")).unwrap();
        std::fs::remove_dir(dir.join("pms-setup-9.9.9.exe")).unwrap();
        clear(&dir);
        assert!(!dir.exists());
    }

    #[test]
    fn hosts() {
        assert!(allowed("https://github.com/bungholesurfers/PimpMyShell/releases/download/v0.1.1/x").is_ok());
        assert!(allowed("http://github.com/x").is_err());
        assert!(allowed("https://github.com.evil.example/x").is_err());
        assert!(allowed("https://github.com:8443/x").is_err());
        assert!(allowed("https://user@github.com/x").is_err());
    }
}
