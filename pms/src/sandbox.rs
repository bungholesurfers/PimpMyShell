//! PimpMyShell's sandboxes: Windows AppContainers, one for each kind of helper (`Helper`), made, let into what they need, and
//! read back from a running process to say what it's in.
//!
//! A container is named for its kind and for where PimpMyShell is (`PimpMyShell.<helper>.<8 hex digits>`), so that an
//! installed copy and a portable one never share one, as Chrome, Edge and Firefox do theirs. Its profile is registered with
//! Windows the first time a helper of that kind starts sandboxed, which needs no administrator, and is taken away again when
//! the sandbox is switched off or PimpMyShell's uninstalled (`remove`).
//!
//! A profile outlives the copy it was made for: Windows keeps it until it's deleted, and a copy that's moved, deleted, or
//! replaced by a new portable one each release would leave four behind for good, with permissions for them on the folders
//! every copy shares. So each container says which program folder it's for, in a file beside its own folder (`RECORD`),
//! written each time it's used; and once a run, a minute after the daemon starts, and again at `pms sandbox off`, `sweep`
//! takes away those of other copies whose folder no longer holds PimpMyShell. Left alone: this copy's own; one that says
//! nothing (made before there were records), whose copy may still be somewhere; and a kind no helper of this version is,
//! a test's among them.
//!
//! What a helper may reach:
//! - **PimpMyShell's program folder**, and Streamlink's, to read and run: through a capability of PimpMyShell's own
//!   (`INSTALL_FILES`), which those folders are given, once, and every helper holds. Checked before each start, so a
//!   portable copy in a folder that can't be given it is refused, and says so, rather than falling over halfway.
//! - **Its own folders** (saves, a shader cache, Streamlink's settings), given to its container alone.
//! - **The network** only with `internetClient`, for the helpers whose work is fetching. A proxy on this PC (127.0.0.1)
//!   can't be reached from any container, whatever it's given.
//! - Its own folder under `%LOCALAPPDATA%\Packages`, where Windows keeps what it writes.
//!
//! Everything else of yours, your files and other programs among them, it can't reach. See pms-spawn, which starts the
//! process inside it.

use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};

/// The kinds of helper that can be sandboxed, each in a container of its own.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Helper {
    /// The Twatch TV player, pms-twatch.exe.
    Twatch,
    /// Streamlink, in its own Python.
    Streamlink,
    /// The game in the console (POOM).
    Poom,
    /// pms-fetch.exe: Twitch's pictures, and the stream's first playlist.
    Fetch,
    /// ROCK, the other game the console plays (pms-rock.exe): it draws with the graphics card's OpenGL, so its container isn't
    /// the stricter kind, and it keeps win32k (the console starts it, with its own mitigations: pms-pimpbox's games.rs).
    Rock,
    /// NOVIDEO's ray tracer (pms-novideo.exe): Lena's picture, read and traced into the room Jetsung Wang's jacket reflects.
    Novideo,
    /// The TVs' studio (pms-studio.exe): every channel but Twatch's, drawn. It draws on the graphics card, so its container isn't the
    /// stricter kind, and it reaches the network only through the daemon.
    Studio,
    /// Twaterama (pms-twaterama.exe): the TVs shown big over every display. It shows the players' surfaces, handed to it, and draws
    /// what the streams say they're playing (Twitch's words) with the graphics card, so its container isn't the stricter kind.
    Twaterama,
    /// Channel 1's listener (pms-ears.exe): it hears what the PC plays, and says only its beat and how loud it is, on a board it's
    /// handed. Windows' sound is COM's, so its container, of the stricter kind, is let use that, and the outputs; never a microphone.
    Ears,
}

impl Helper {
    pub const ALL: [Helper; 9] = [Helper::Fetch, Helper::Twatch, Helper::Streamlink, Helper::Poom, Helper::Rock, Helper::Novideo, Helper::Studio, Helper::Twaterama, Helper::Ears];

    /// Its name in the settings, and in its container's.
    pub fn key(self) -> &'static str {
        match self {
            Helper::Twatch => "twatch",
            Helper::Streamlink => "streamlink",
            Helper::Poom => "poom",
            Helper::Fetch => "fetch",
            Helper::Rock => "rock",
            Helper::Novideo => "novideo",
            Helper::Studio => "studio",
            Helper::Twaterama => "twaterama",
            Helper::Ears => "ears",
        }
    }

    /// The helper whose `key` this is, if any.
    fn of_key(key: &str) -> Option<Helper> {
        Helper::ALL.into_iter().find(|h| h.key() == key)
    }

    /// What its container says it is, where Windows shows one.
    fn display(self) -> &'static str {
        match self {
            Helper::Twatch => "PimpMyShell: Twatch TV's player",
            Helper::Streamlink => "PimpMyShell: Streamlink",
            Helper::Poom => "PimpMyShell: the game in the PIMPBOX",
            Helper::Fetch => "PimpMyShell: pictures and playlists",
            Helper::Rock => "PimpMyShell: ROCK, in the PIMPBOX",
            Helper::Novideo => "PimpMyShell: NOVIDEO's ray tracer",
            Helper::Studio => "PimpMyShell: the TVs' studio",
            Helper::Twaterama => "PimpMyShell: Twaterama",
            Helper::Ears => "PimpMyShell: channel 1's listener",
        }
    }

    /// Whether its container is the stricter kind (LPAC), which ALL APPLICATION PACKAGES doesn't count for: most of Windows'
    /// own registry and COM are closed to it, but for what it's given. Never ROCK's: in one, the graphics card's OpenGL driver
    /// doesn't load, and OpenGL quietly becomes Microsoft's in software, a whole core's worth. NOVIDEO's is,
    /// but for its tracer on the graphics card (novideo.rs's `run`), which takes it as an AppContainer: in an LPAC, the card's
    /// Vulkan driver doesn't load either.
    fn lpac(self) -> bool {
        matches!(self, Helper::Poom | Helper::Fetch | Helper::Novideo | Helper::Ears)
    }

    /// Whether it fetches from the internet itself.
    fn online(self) -> bool {
        matches!(self, Helper::Twatch | Helper::Streamlink | Helper::Fetch)
    }
}

/// The capability every helper holds, which PimpMyShell's program folder and Streamlink's are given to read and run.
pub const INSTALL_FILES: &str = "pimpmyshellInstallFiles";

/// The capabilities a helper can hold, by name, for saying what it's been given. Windows works their SIDs out from these.
const CAPABILITIES: [&str; 8] = ["internetClient", "internetClientServer", "privateNetworkClientServer", "registryRead", "lpacCom", "lpacMedia", "microphone", INSTALL_FILES];

/// A short mark of where PimpMyShell is: 8 hex digits of its folder's path, so that each copy has containers of its own. The installed
/// folder's, whichever version runs (versions.rs): a new version has the containers the one before it had.
fn install_mark() -> String {
    let dir = crate::versions::Place::here().map(|p| p.base).unwrap_or_default();
    let hash = dir.to_string_lossy().to_lowercase().bytes().fold(0x811c_9dc5u32, |h, b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193));
    format!("{hash:08x}")
}

/// The name of `helper`'s container, for this copy of PimpMyShell.
pub fn name(helper: Helper) -> String {
    format!("PimpMyShell.{}.{}", helper.key(), install_mark())
}

/// A helper's container, ready to start it in: made if it wasn't, PimpMyShell's folder let in, and its capabilities.
/// `folders` are what else it may read (and write, where it's true). `online`: whether it may reach the internet itself
/// (one that goes through the proxy may not: it reaches it through a relay, relay.rs).
pub fn container(helper: Helper, folders: &[(&Path, bool)], online: bool) -> Result<pms_spawn::Container, String> {
    let program = std::env::current_exe().map_err(|e| e.to_string())?;
    let dir = program.parent().ok_or("PimpMyShell's folder")?;
    if is_remote(dir) {
        return Err(format!("{} is on a network drive, where a sandbox can't be given what it needs", crate::shown(dir)));
    }
    let install = capability(INSTALL_FILES).ok_or("PimpMyShell's capability")?;
    grant(dir, &install, READ_RUN, false)?;
    let (sid, folder) = profile(&name(helper), helper.display())?;
    // Each time, not only when it's made: one made before there were records gets one, and so can be swept once this copy's gone.
    if let Err(e) = write_record(&record_of(&folder), &crate::versions::Place::of(dir).base) {
        crate::log(format!("sandbox: {}'s container couldn't say which copy it's for: {e}", helper.key()));
    }
    for (path, write) in folders {
        grant(path, &sid, if *write { CHANGE } else { READ_RUN }, false)?;
    }
    let mut capabilities = vec![install];
    if online && helper.online() {
        capabilities.extend(capability("internetClient"));
    }
    if helper.lpac() {
        // Without it, an LPAC can't so much as start Winsock or Direct3D: they read the registry as they load.
        capabilities.extend(capability("registryRead"));
    }
    if helper == Helper::Ears {
        // Without COM there's no asking for the PC's sound, and without this of its media there's no output to be found.
        capabilities.extend(capability("lpacCom"));
        capabilities.extend(capability("lpacMedia"));
    }
    Ok(pms_spawn::Container { sid, capabilities, lpac: helper.lpac(), folder })
}

/// Which helpers the settings last said are sandboxed: for what starts them away from the settings (Streamlink, the player).
static WANTED: std::sync::RwLock<Option<crate::config::Sandboxes>> = std::sync::RwLock::new(None);

/// Takes up what the settings say about sandboxes (net::follow does this).
pub fn follow(config: &crate::config::Config) {
    if let Ok(mut w) = WANTED.write() {
        *w = Some(config.sandbox.clone().unwrap_or_default());
    }
}

/// Whether `helper` is to be sandboxed, as the settings last said.
pub fn wanted(helper: Helper) -> bool {
    WANTED.read().ok().and_then(|w| w.as_ref().map(|s| s.on(helper))).unwrap_or_else(|| crate::config::Sandboxes::default().on(helper))
}

/// What a helper that goes online, and is to be sandboxed, is started in: its container, and the proxy address it's to use in
/// place of the one in the settings, if `through` goes through one. With a proxy, it's given no network of its own: only a
/// relay in its container (relay.rs), which reaches the proxy and nothing else, so it can't go around it. If it can't be
/// sandboxed, why, which is also said for the settings: it isn't started then. The address it's given goes as `session`, if
/// there's one (net::route_as): the relay passes on whatever login the helper gives the proxy.
pub fn for_online(helper: Helper, through: crate::net::Use, session: Option<&crate::net::Session>, folders: &[(&Path, bool)]) -> Result<Option<(pms_spawn::Container, Option<String>)>, String> {
    if !wanted(helper) {
        return Ok(None);
    }
    let made = match crate::net::route_as(through, session) {
        Some(proxy) => container(helper, folders, false).and_then(|c| crate::relay::through(helper, through, &c, &proxy).map(|relayed| (c, Some(relayed)))),
        None => {
            // No proxy now: a relay from when there was one has nothing more to do.
            crate::relay::stop(helper);
            container(helper, folders, true).map(|c| (c, None))
        }
    };
    said(helper, made.as_ref().err().map_or("", String::as_str));
    made.map(Some)
}

/// What went wrong with `helper`'s sandbox, last: for the settings to say. Nothing, once it's started in it.
pub fn said(helper: Helper, problem: &str) {
    let path = pms_tap::data_dir().join("sandbox.txt");
    let mut lines: Vec<String> = std::fs::read_to_string(&path).unwrap_or_default().lines().filter(|l| !l.starts_with(&format!("{}\t", helper.key()))).map(str::to_string).collect();
    if !problem.is_empty() {
        lines.push(format!("{}\t{}", helper.key(), problem.replace(['\n', '\t'], " ")));
    }
    let _ = std::fs::write(&path, lines.iter().map(|l| format!("{l}\n")).collect::<String>());
}

/// What `said` last said about `helper`, if anything.
pub fn trouble(helper: Helper) -> Option<String> {
    let text = std::fs::read_to_string(pms_tap::data_dir().join("sandbox.txt")).ok()?;
    text.lines().find_map(|l| l.strip_prefix(&format!("{}\t", helper.key())).map(str::to_string))
}

/// A folder made readable to every helper, through the capability they hold: Streamlink's, say.
pub fn let_helpers_read(folder: &Path) -> Result<(), String> {
    let install = capability(INSTALL_FILES).ok_or("PimpMyShell's capability")?;
    grant(folder, &install, READ_RUN, false)
}

/// Takes `helper`'s container away, and what it was let into of `folders`: for when its sandbox is switched off, or
/// PimpMyShell is uninstalled. One that was never made is nothing to take away.
pub fn remove(helper: Helper, folders: &[&Path]) -> Result<(), String> {
    take_away(&name(helper), folders)
}

/// Takes the container called `name` away, whichever copy's it is, and what it was let into of `folders`: those first, while
/// its SID still means something to anybody reading them; then its profile, and its record if Windows left that behind.
fn take_away(name: &str, folders: &[&Path]) -> Result<(), String> {
    let sid = derived(name);
    if let Some(sid) = &sid {
        for folder in folders {
            grant(folder, sid, 0, true)?;
        }
    }
    let record = sid.and_then(|s| own_folder(&sid_string(s.as_ptr().cast_mut().cast())).ok()).map(|f| record_of(&f));
    let hr = unsafe { DeleteAppContainerProfile(wide(name).as_ptr()) };
    if hr < 0 {
        return Err(format!("{name}: couldn't be taken away ({hr:#x})"));
    }
    // Windows takes its folder away with it, a file of ours or not; this is only for one that didn't.
    if let Some(record) = record.filter(|r| r.exists()) {
        let _ = std::fs::remove_file(&record);
        if let Some(home) = record.parent() {
            let _ = std::fs::remove_dir(home);
        }
    }
    Ok(())
}

/// What of the folders every copy of PimpMyShell shares `helper`'s container is let into: what taking it down, this copy's or
/// an old one's, takes back. (Its own copy's program folder is given to the capability, not to it.)
fn shared_folders(helper: Helper) -> Vec<PathBuf> {
    match helper {
        Helper::Twatch | Helper::Fetch | Helper::Novideo | Helper::Twaterama | Helper::Ears => Vec::new(),
        Helper::Streamlink => vec![crate::streamlink::home()],
        Helper::Poom => vec![crate::wads::dir(), crate::wads::saves()],
        Helper::Rock => vec![crate::rock::home(), crate::rock::saves()],
        Helper::Studio => crate::studio::shared_folders(),
    }
}

/// Takes `helper`'s sandbox down: its container, and what it was let into. For when it's switched off.
pub fn take_down(helper: Helper) -> Result<(), String> {
    crate::relay::stop(helper);
    let folders = shared_folders(helper);
    remove(helper, &folders.iter().map(PathBuf::as_path).collect::<Vec<_>>())?;
    said(helper, "");
    if helper == Helper::Streamlink {
        let install = capability(INSTALL_FILES).ok_or("PimpMyShell's capability")?;
        grant(&crate::streamlink::dir(), &install, 0, true)?;
    }
    Ok(())
}

/// Every sandbox taken down, and PimpMyShell's folder given back as it was: for `pms sandbox off`, which uninstalling runs.
/// The containers of other copies that are gone go too (`sweep`), so that uninstalling the last copy leaves none behind;
/// those of copies still there stay theirs.
pub fn take_all_down() -> Result<(), String> {
    let mut failed = Vec::new();
    for helper in Helper::ALL {
        if let Err(e) = take_down(helper) {
            failed.push(e);
        }
    }
    if let Err(e) = forget_program_folder() {
        failed.push(e);
    }
    sweep();
    if failed.is_empty() { Ok(()) } else { Err(failed.join("; ")) }
}

/// The file beside a container's own folder that says which program folder it's for: the copy of PimpMyShell it was made
/// by, so that another copy can tell when that one's gone. Beside its own folder rather than in it, or in PimpMyShell's
/// data folder: Windows gives the container only its own folder (`AC`), so its helper can't write this; it goes when the
/// profile goes, whoever takes that away; and clearing PimpMyShell's data folder doesn't lose it.
const RECORD: &str = "pimpmyshell-folder.txt";

/// Where the record of the container whose own folder is `folder` is.
fn record_of(folder: &Path) -> PathBuf {
    folder.parent().unwrap_or(folder).join(RECORD)
}

/// Records at `record` that its container is for the copy of PimpMyShell in `dir`: written whole, and only if it doesn't
/// say so already, as it's asked each time a helper starts.
fn write_record(record: &Path, dir: &Path) -> Result<(), String> {
    // One at a time: several helpers of a kind can start at once (TwaTVs asking Streamlink), and write_whole's file on the way
    // is named for the process, not the thread.
    static WRITING: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one = WRITING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if read_record(record).as_deref() == Some(dir) {
        return Ok(());
    }
    crate::config::write_whole(record, format!("{}\n", dir.display()))
}

/// The program folder `record` says its container is for. None if there's no record, or it doesn't hold a whole path.
fn read_record(record: &Path) -> Option<PathBuf> {
    let text = std::fs::read_to_string(record).ok()?;
    Some(PathBuf::from(text.lines().next()?.trim())).filter(|p| p.is_absolute())
}

/// Whether PimpMyShell's gone from `dir`: neither of the programs that start its helpers is there (`pmsd.exe`, and `pms.exe`,
/// whose `daemon` is one for working on). Only when Windows says they aren't, not when it can't say; and a folder on a drive
/// that isn't there just now (a stick taken out) isn't gone, as it may come back.
fn copy_gone(dir: &Path) -> bool {
    let absent = |p: &Path| matches!(std::fs::metadata(p), Err(e) if e.kind() == std::io::ErrorKind::NotFound);
    let root = dir.ancestors().last().unwrap_or(dir);
    std::fs::metadata(root).is_ok() && absent(&dir.join("pmsd.exe")) && absent(&dir.join("pms.exe"))
}

/// A container's name taken apart, if it's one of PimpMyShell's: its kind and the mark of the copy it's for, in small
/// letters, as Windows keeps them (`pimpmyshell.twatch.1a2b3c4d`). A kind needn't be a helper this version knows.
fn parsed(moniker: &str) -> Option<(String, String)> {
    let mut parts = moniker.split('.');
    let (ours, kind, mark) = (parts.next()?, parts.next()?, parts.next()?);
    let fits = ours.eq_ignore_ascii_case("PimpMyShell") && parts.next().is_none() && !kind.is_empty() && kind.bytes().all(|b| b.is_ascii_alphanumeric()) && mark.len() == 8 && mark.bytes().all(|b| b.is_ascii_hexdigit());
    fits.then(|| (kind.to_ascii_lowercase(), mark.to_ascii_lowercase()))
}

/// A container registered for this user, as the sweep finds it: its SID and its name as Windows keeps them, the program folder
/// its record says it's for, if it has one, and whether PimpMyShell's gone from there (`copy_gone`).
#[derive(Debug)]
struct Found {
    sid: String,
    moniker: String,
    folder: Option<PathBuf>,
    gone: bool,
}

/// Which of `found` are an old copy's, to take away: PimpMyShell's by their name, not this copy's (`ours`, its mark), and
/// recorded for a folder PimpMyShell's gone from. One with no record is left alone: it was made before there were records,
/// or by a copy that keeps none, and that copy may be somewhere still, using it.
fn old_copies<'a>(found: &'a [Found], ours: &str) -> Vec<&'a Found> {
    found.iter().filter(|f| parsed(&f.moniker).is_some_and(|(_, mark)| !mark.eq_ignore_ascii_case(ours)) && f.folder.is_some() && f.gone).collect()
}

/// The containers registered for this user whose names are PimpMyShell's, as Windows lists them: (its SID, its name).
fn registered() -> Vec<(String, String)> {
    use windows::Win32::Foundation::ERROR_SUCCESS;
    use windows::Win32::System::Registry::{HKEY, HKEY_CURRENT_USER, KEY_READ, RRF_RT_REG_SZ, RegCloseKey, RegEnumKeyExW, RegGetValueW, RegOpenKeyExW};
    use windows_core::{PCWSTR, PWSTR, w};
    let mut found = Vec::new();
    let mut key = HKEY::default();
    if unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, w!(r"Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppContainer\Mappings"), None, KEY_READ, &mut key) } != ERROR_SUCCESS {
        return found;
    }
    let mut sid = [0u16; 256];
    for i in 0.. {
        let mut len = sid.len() as u32;
        if unsafe { RegEnumKeyExW(key, i, Some(PWSTR(sid.as_mut_ptr())), &mut len, None, None, None, None) } != ERROR_SUCCESS {
            break;
        }
        let mut moniker = [0u16; 256];
        let mut size = (moniker.len() * 2) as u32;
        if unsafe { RegGetValueW(key, PCWSTR(sid.as_ptr()), w!("Moniker"), RRF_RT_REG_SZ, None, Some(moniker.as_mut_ptr().cast()), Some(&mut size)) } != ERROR_SUCCESS {
            continue;
        }
        let moniker = String::from_utf16_lossy(&moniker[..(size as usize / 2).saturating_sub(1)]);
        if parsed(&moniker).is_some() {
            found.push((String::from_utf16_lossy(&sid[..len as usize]), moniker));
        }
    }
    unsafe {
        let _ = RegCloseKey(key);
    }
    found
}

/// How long after the daemon starts it sweeps: once what starts with it has settled.
const SWEEP_AFTER: std::time::Duration = std::time::Duration::from_secs(60);

/// The sweep, once, on a thread of its own, `SWEEP_AFTER` the daemon's started.
pub fn sweep_later() {
    let started = std::thread::Builder::new().name("sandbox sweep".into()).spawn(|| {
        std::thread::sleep(SWEEP_AFTER);
        sweep();
    });
    if let Err(e) = started {
        crate::log(format!("sandbox: no sweep of old copies' containers this run: {e}"));
    }
}

/// Takes away the containers of copies of PimpMyShell that are gone (`old_copies`), and what they were let into of the folders
/// every copy shares, as switching their sandbox off would have. Only kinds of helper this version knows, whose folders it
/// knows: a test's container (`PimpMyShell.testsweep.<pid>`), or a newer version's kind, is never one. One that can't be taken away
/// is logged, by its kind and mark (never its folder, which holds your user name), and the rest go on. How many went.
pub fn sweep() -> usize {
    let ours = install_mark();
    let known = registered().into_iter().filter(|(_, moniker)| parsed(moniker).is_some_and(|(kind, mark)| Helper::of_key(&kind).is_some() && mark != ours)).collect();
    sweep_these(known, &ours, |kind| Helper::of_key(kind).map(shared_folders))
}

/// The sweep, of `listed` (as `registered` lists them) for the copy whose mark is `ours`, taking back what each was let into of
/// `folders_of` its kind (None: a kind not to touch).
fn sweep_these(listed: Vec<(String, String)>, ours: &str, folders_of: impl Fn(&str) -> Option<Vec<PathBuf>>) -> usize {
    let found: Vec<Found> = listed
        .into_iter()
        .map(|(sid, moniker)| {
            let folder = own_folder(&sid).ok().and_then(|f| read_record(&record_of(&f)));
            let gone = folder.as_deref().is_some_and(copy_gone);
            Found { sid, moniker, folder, gone }
        })
        .collect();
    let mut swept = 0;
    for old in old_copies(&found, ours) {
        let Some((kind, mark)) = parsed(&old.moniker) else { continue };
        let Some(folders) = folders_of(&kind) else { continue };
        let name = format!("PimpMyShell.{kind}.{mark}");
        // The name is Windows' own spelling of it put back as ours: only if it still means the SID Windows has it under.
        if derived(&name).is_none_or(|d| sid_string(d.as_ptr().cast_mut().cast()) != old.sid) {
            crate::log(format!("sandbox: a container of an old copy ({kind}, {mark}) isn't the one its name says, and is left alone"));
            continue;
        }
        match take_away(&name, &folders.iter().map(PathBuf::as_path).collect::<Vec<_>>()) {
            Ok(()) => swept += 1,
            Err(e) => crate::log(format!("sandbox: a container of an old copy ({kind}, {mark}) couldn't be taken away: {e}")),
        }
    }
    if swept > 0 {
        crate::log(format!("sandbox: took away {swept} containers of old copies of PimpMyShell, whose folders no longer hold it"));
    }
    swept
}

/// Takes PimpMyShell's capability off its program folder: for after every container is gone.
pub fn forget_program_folder() -> Result<(), String> {
    let program = std::env::current_exe().map_err(|e| e.to_string())?;
    let dir = program.parent().ok_or("PimpMyShell's folder")?;
    let install = capability(INSTALL_FILES).ok_or("PimpMyShell's capability")?;
    grant(dir, &install, 0, true)
}

/// What a running process is in, as its token says: not what it was meant to be in.
#[derive(Clone, Debug, PartialEq)]
pub enum Sandbox {
    /// Not in a container.
    None,
    /// In one: its name, if it's one of PimpMyShell's (else its SID), whether it's the stricter kind, its SID, and the
    /// capabilities it holds, by name where they're known.
    Container { name: String, lpac: Option<bool>, sid: String, capabilities: Vec<String> },
}

/// What process `pid` is in. None if it can't be asked.
pub fn of_process(pid: u32) -> Option<Sandbox> {
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return None;
        }
        let mut token = null_mut();
        let opened = OpenProcessToken(process, TOKEN_QUERY, &mut token) != 0;
        CloseHandle(process);
        if !opened {
            return None;
        }
        let said = described(token);
        CloseHandle(token);
        said
    }
}

unsafe fn described(token: *mut c_void) -> Option<Sandbox> {
    unsafe {
        let mut contained = 0u32;
        let mut needed = 0u32;
        if GetTokenInformation(token, TOKEN_IS_APP_CONTAINER, (&raw mut contained).cast(), 4, &mut needed) == 0 {
            return None;
        }
        if contained == 0 {
            return Some(Sandbox::None);
        }
        let container = token_info(token, TOKEN_APP_CONTAINER_SID)?;
        let sid_ptr = *container.as_ptr().cast::<*mut c_void>();
        let sid = sid_string(sid_ptr);
        let name = Helper::ALL.iter().map(|h| name(*h)).find(|n| derived(n).is_some_and(|d| sid_string(d.as_ptr().cast_mut().cast()) == sid)).unwrap_or_else(|| sid.clone());
        let mut capabilities = Vec::new();
        if let Some(groups) = token_info(token, TOKEN_CAPABILITIES) {
            let count = *groups.as_ptr().cast::<u32>() as usize;
            let entries = groups.as_ptr().add(1).cast::<SidAndAttributes>();
            let known: Vec<(String, &str)> = CAPABILITIES.iter().filter_map(|n| capability(n).map(|s| (sid_string(s.as_ptr().cast_mut().cast()), *n))).collect();
            for i in 0..count {
                let text = sid_string((*entries.add(i)).sid);
                capabilities.push(known.iter().find(|(s, _)| *s == text).map_or(text, |(_, n)| (*n).to_string()));
            }
        }
        Some(Sandbox::Container { name, lpac: is_lpac(token), sid, capabilities })
    }
}

/// Whether a container's token is the stricter kind (LPAC): Windows marks it with a security attribute, `WIN://NOALLAPPPKG`.
/// (TokenIsLessPrivilegedAppContainer, which ought to say, isn't answered on every Windows.) None if the token won't say.
unsafe fn is_lpac(token: *mut c_void) -> Option<bool> {
    unsafe {
        let info = token_info(token, TOKEN_SECURITY_ATTRIBUTES)?;
        // TOKEN_SECURITY_ATTRIBUTES_INFORMATION: a version, a count, and a pointer to that many TOKEN_SECURITY_ATTRIBUTE_V1,
        // each starting with its name as a UNICODE_STRING: its length in bytes, and then (at 8) where its letters are.
        let base = info.as_ptr().cast::<u8>();
        let count = *base.add(4).cast::<u32>() as usize;
        let attributes = *base.add(8).cast::<*const u8>();
        if attributes.is_null() {
            return Some(false);
        }
        const SIZE: usize = 16 + 2 + 2 + 4 + 4 + 4 + 8;
        Some((0..count).any(|i| {
            let entry = attributes.add(i * SIZE);
            let (bytes, letters) = (*entry.cast::<u16>() as usize, *entry.add(8).cast::<*const u16>());
            !letters.is_null() && String::from_utf16_lossy(std::slice::from_raw_parts(letters, bytes / 2)) == "WIN://NOALLAPPPKG"
        }))
    }
}

/// A token's information of `class`, as Windows lays it out, in memory aligned as its structures want.
unsafe fn token_info(token: *mut c_void, class: u32) -> Option<Vec<usize>> {
    unsafe {
        let mut needed = 0u32;
        GetTokenInformation(token, class, null_mut(), 0, &mut needed);
        if needed == 0 {
            return None;
        }
        let mut buffer = vec![0usize; (needed as usize).div_ceil(size_of::<usize>())];
        (GetTokenInformation(token, class, buffer.as_mut_ptr().cast(), needed, &mut needed) != 0).then_some(buffer)
    }
}

/// The container called `name`'s profile: made if it isn't registered yet. Its SID, and its folder.
fn profile(name: &str, display: &str) -> Result<(Vec<u8>, PathBuf), String> {
    // One at a time: Windows' making of a profile isn't safe to race. Two threads making the same one (several TwaTVs asking
    // Streamlink at once, the first time after its sandbox was switched on) each find it half-made, and all of them fail:
    // 0x8007000a, its folder not there (0x80070002), its key deleted under it (0x800703fa).
    static MAKING: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one = MAKING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut sid: *mut c_void = null_mut();
    let hr = unsafe { CreateAppContainerProfile(wide(name).as_ptr(), wide(display).as_ptr(), wide("A sandbox for one of PimpMyShell's helpers. PimpMyShell takes it away when its sandbox is switched off.").as_ptr(), null(), 0, &mut sid) };
    let sid = if hr == ALREADY_EXISTS {
        derived(name).ok_or_else(|| format!("{name}: its SID"))?
    } else if hr < 0 {
        return Err(format!("{name}: couldn't be made ({hr:#x})"));
    } else {
        let bytes = sid_bytes(sid);
        unsafe { FreeSid(sid) };
        bytes
    };
    let folder = own_folder(&sid_string(sid.as_ptr().cast_mut().cast())).map_err(|hr| format!("{name}: its folder ({hr:#x})"))?;
    Ok((sid, folder))
}

/// A registered container's own folder, `%LOCALAPPDATA%\Packages\<its name>\AC`, from its SID as text. Windows' error if
/// there's none, as for one that isn't registered.
fn own_folder(sid: &str) -> Result<PathBuf, i32> {
    let mut path: *mut u16 = null_mut();
    let hr = unsafe { GetAppContainerFolderPath(wide(sid).as_ptr(), &mut path) };
    if hr < 0 || path.is_null() {
        return Err(hr);
    }
    let folder = unsafe { PathBuf::from(String::from_utf16_lossy(std::slice::from_raw_parts(path, (0..).take_while(|i| *path.add(*i) != 0).count()))) };
    unsafe { CoTaskMemFree(path.cast()) };
    Ok(folder)
}

/// The SID Windows works out for the container called `name`, made or not.
fn derived(name: &str) -> Option<Vec<u8>> {
    let mut sid: *mut c_void = null_mut();
    if unsafe { DeriveAppContainerSidFromAppContainerName(wide(name).as_ptr(), &mut sid) } < 0 || sid.is_null() {
        return None;
    }
    let bytes = sid_bytes(sid);
    unsafe { FreeSid(sid) };
    Some(bytes)
}

/// The SID of the capability called `name`: Windows works it out from the name (and knows the old ones, like
/// internetClient, by their numbers).
fn capability(name: &str) -> Option<Vec<u8>> {
    type Derive = unsafe extern "system" fn(*const u16, *mut *mut *mut c_void, *mut u32, *mut *mut *mut c_void, *mut u32) -> i32;
    unsafe {
        let module = LoadLibraryW(wide("kernelbase.dll").as_ptr());
        let found = GetProcAddress(module, c"DeriveCapabilitySidsFromName".as_ptr().cast());
        if found.is_null() {
            return None;
        }
        let derive: Derive = std::mem::transmute(found);
        let (mut groups, mut group_count, mut sids, mut count) = (null_mut(), 0u32, null_mut(), 0u32);
        if derive(wide(name).as_ptr(), &mut groups, &mut group_count, &mut sids, &mut count) == 0 || count == 0 {
            return None;
        }
        let bytes = sid_bytes(*sids);
        for i in 0..group_count as usize {
            LocalFree((*groups.add(i)).cast());
        }
        for i in 0..count as usize {
            LocalFree((*sids.add(i)).cast());
        }
        LocalFree(groups.cast());
        LocalFree(sids.cast());
        Some(bytes)
    }
}

/// A SID's bytes, copied out of memory Windows owns.
fn sid_bytes(sid: *mut c_void) -> Vec<u8> {
    unsafe { std::slice::from_raw_parts(sid.cast::<u8>(), GetLengthSid(sid) as usize).to_vec() }
}

fn sid_string(sid: *mut c_void) -> String {
    let mut text: *mut u16 = null_mut();
    unsafe {
        if ConvertSidToStringSidW(sid, &mut text) == 0 {
            return "?".into();
        }
        let said = String::from_utf16_lossy(std::slice::from_raw_parts(text, (0..).take_while(|i| *text.add(*i) != 0).count()));
        LocalFree(text.cast());
        said
    }
}

/// Read, and run what's there.
const READ_RUN: u32 = 0x0012_00A9;
/// That, and write, make and remove what's in it: what a folder of a helper's own needs.
const CHANGE: u32 = 0x0013_01BF;

/// Gives `sid` `rights` on `path` and everything in it, inheritably: added to what's there, which is otherwise left as it
/// is. Nothing's changed if it has them already. `revoke` takes away whatever it was given instead.
fn grant(path: &Path, sid: &[u8], rights: u32, revoke: bool) -> Result<(), String> {
    if !path.exists() {
        return if revoke { Ok(()) } else { Err(format!("{} isn't there", crate::shown(path))) };
    }
    unsafe {
        let name = wide(&path.to_string_lossy());
        let (mut dacl, mut descriptor) = (null_mut(), null_mut());
        let read = GetNamedSecurityInfoW(name.as_ptr(), SE_FILE_OBJECT, DACL_SECURITY_INFORMATION, null_mut(), null_mut(), &mut dacl, null_mut(), &mut descriptor);
        if read != 0 {
            return Err(format!("{}: its permissions couldn't be read (error {read})", crate::shown(path)));
        }
        // A volume without permissions (FAT32, exFAT) has nothing to give: everything there is open to everybody already.
        if dacl.is_null() {
            LocalFree(descriptor);
            return Ok(());
        }
        let has = has_ace(dacl, sid, rights);
        if (has && !revoke) || (revoke && !has_ace(dacl, sid, 0)) {
            LocalFree(descriptor);
            return Ok(());
        }
        let access = ExplicitAccess {
            permissions: rights,
            mode: if revoke { REVOKE_ACCESS } else { GRANT_ACCESS },
            inheritance: SUB_CONTAINERS_AND_OBJECTS_INHERIT,
            trustee: Trustee { multiple: null_mut(), operation: 0, form: TRUSTEE_IS_SID, kind: TRUSTEE_IS_UNKNOWN, name: sid.as_ptr().cast_mut().cast() },
        };
        let mut updated = null_mut();
        let made = SetEntriesInAclW(1, &access, dacl, &mut updated);
        let written = if made == 0 { SetNamedSecurityInfoW(name.as_ptr().cast_mut(), SE_FILE_OBJECT, DACL_SECURITY_INFORMATION, null_mut(), null_mut(), updated, null_mut()) } else { made };
        if !updated.is_null() {
            LocalFree(updated);
        }
        LocalFree(descriptor);
        if written != 0 { Err(format!("{}: its permissions couldn't be changed (error {written})", crate::shown(path))) } else { Ok(()) }
    }
}

/// Whether `dacl` has an allowing entry for `sid` with at least `rights`.
unsafe fn has_ace(dacl: *mut c_void, sid: &[u8], rights: u32) -> bool {
    unsafe {
        let count = *dacl.cast::<u8>().add(4).cast::<u16>();
        for i in 0..u32::from(count) {
            let mut ace: *mut c_void = null_mut();
            if GetAce(dacl, i, &mut ace) == 0 {
                continue;
            }
            // ACCESS_ALLOWED_ACE: its header (type, flags, size), its mask, and then the SID.
            let kind = *ace.cast::<u8>();
            if kind != 0 {
                continue;
            }
            let mask = *ace.cast::<u8>().add(4).cast::<u32>();
            let ace_sid = ace.cast::<u8>().add(8);
            let len = GetLengthSid(ace_sid.cast()) as usize;
            if std::slice::from_raw_parts(ace_sid, len) == sid && mask & rights == rights {
                return true;
            }
        }
        false
    }
}

/// Whether `path` is on a network drive, where a sandbox can't be given anything.
fn is_remote(path: &Path) -> bool {
    let text = path.to_string_lossy();
    if text.starts_with(r"\\") && !text.starts_with(r"\\?\") {
        return true;
    }
    let root: String = text.trim_start_matches(r"\\?\").chars().take(3).collect();
    unsafe { GetDriveTypeW(wide(&root).as_ptr()) == DRIVE_REMOTE }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

const ALREADY_EXISTS: i32 = 0x8007_00B7_u32 as i32;
const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
const TOKEN_QUERY: u32 = 8;
const TOKEN_IS_APP_CONTAINER: u32 = 29;
const TOKEN_CAPABILITIES: u32 = 30;
const TOKEN_APP_CONTAINER_SID: u32 = 31;
const TOKEN_SECURITY_ATTRIBUTES: u32 = 39;
const SE_FILE_OBJECT: u32 = 1;
const DACL_SECURITY_INFORMATION: u32 = 4;
const GRANT_ACCESS: u32 = 1;
const REVOKE_ACCESS: u32 = 4;
const SUB_CONTAINERS_AND_OBJECTS_INHERIT: u32 = 3;
const TRUSTEE_IS_SID: u32 = 0;
const TRUSTEE_IS_UNKNOWN: u32 = 0;
const DRIVE_REMOTE: u32 = 4;

#[repr(C)]
struct SidAndAttributes {
    sid: *mut c_void,
    attributes: u32,
}

#[repr(C)]
struct Trustee {
    multiple: *mut c_void,
    operation: u32,
    form: u32,
    kind: u32,
    name: *mut c_void,
}

#[repr(C)]
struct ExplicitAccess {
    permissions: u32,
    mode: u32,
    inheritance: u32,
    trustee: Trustee,
}

#[link(name = "userenv")]
unsafe extern "system" {
    fn CreateAppContainerProfile(name: *const u16, display: *const u16, description: *const u16, capabilities: *const SidAndAttributes, count: u32, sid: *mut *mut c_void) -> i32;
    fn DeleteAppContainerProfile(name: *const u16) -> i32;
    fn DeriveAppContainerSidFromAppContainerName(name: *const u16, sid: *mut *mut c_void) -> i32;
    fn GetAppContainerFolderPath(sid: *const u16, path: *mut *mut u16) -> i32;
}

#[link(name = "advapi32")]
unsafe extern "system" {
    fn FreeSid(sid: *mut c_void) -> *mut c_void;
    fn GetLengthSid(sid: *mut c_void) -> u32;
    fn ConvertSidToStringSidW(sid: *mut c_void, text: *mut *mut u16) -> i32;
    fn OpenProcessToken(process: *mut c_void, access: u32, token: *mut *mut c_void) -> i32;
    fn GetTokenInformation(token: *mut c_void, class: u32, info: *mut c_void, len: u32, needed: *mut u32) -> i32;
    fn GetNamedSecurityInfoW(name: *const u16, kind: u32, what: u32, owner: *mut *mut c_void, group: *mut *mut c_void, dacl: *mut *mut c_void, sacl: *mut *mut c_void, descriptor: *mut *mut c_void) -> u32;
    fn SetNamedSecurityInfoW(name: *mut u16, kind: u32, what: u32, owner: *mut c_void, group: *mut c_void, dacl: *mut c_void, sacl: *mut c_void) -> u32;
    fn SetEntriesInAclW(count: u32, entries: *const ExplicitAccess, old: *mut c_void, new: *mut *mut c_void) -> u32;
    fn GetAce(acl: *mut c_void, index: u32, ace: *mut *mut c_void) -> i32;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut c_void;
    fn CloseHandle(handle: *mut c_void) -> i32;
    fn LocalFree(memory: *mut c_void) -> *mut c_void;
    fn LoadLibraryW(name: *const u16) -> *mut c_void;
    fn GetProcAddress(module: *mut c_void, name: *const u8) -> *mut c_void;
    fn GetDriveTypeW(root: *const u16) -> u32;
}

#[link(name = "ole32")]
unsafe extern "system" {
    fn CoTaskMemFree(memory: *mut c_void);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_this_copys_own_and_short_enough() {
        for helper in Helper::ALL {
            let n = name(helper);
            assert!(n.starts_with("PimpMyShell.") && n.len() <= 50 && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '.'), "{n}");
        }
        assert_ne!(name(Helper::Twatch), name(Helper::Poom));
    }

    /// The Sandbox page says which environment variables a helper starts with: every one pms-spawn makes it is named there, so
    /// that a change to that list is a change to what the page says.
    #[test]
    fn the_sandbox_page_names_every_variable_a_helper_starts_with() {
        let said = crate::lang::settings::SANDBOX_ALWAYS.of(0);
        for name in pms_spawn::SYSTEM.iter().chain(&pms_spawn::FROM_PARENT) {
            assert!(said.contains(name), "{name} isn't in what the Sandbox page says every helper gets (sandbox_always): {said}");
        }
    }

    #[test]
    fn capabilities_and_containers_have_sids() {
        let install = capability(INSTALL_FILES).expect("ours");
        assert_eq!(sid_string(install.as_ptr().cast_mut().cast()).split('-').take(4).collect::<Vec<_>>(), ["S", "1", "15", "3"], "a capability");
        assert_eq!(sid_string(capability("internetClient").unwrap().as_ptr().cast_mut().cast()), "S-1-15-3-1");
        let derived = derived("PimpMyShell.test.name").expect("derived");
        assert!(sid_string(derived.as_ptr().cast_mut().cast()).starts_with("S-1-15-2-"));
    }

    #[test]
    fn every_running_helper_can_be_asked_what_its_in() {
        // Whatever's running: a helper in a container, if there's one, is read without falling over.
        for p in crate::procs::ours() {
            let _ = of_process(p.pid);
        }
    }

    /// Several TwaTVs asking Streamlink at once each want its container: all of them get it, made once, and none finds it
    /// half-made (several at once did, each with an error of its own).
    #[test]
    fn a_container_wanted_from_many_threads_at_once_is_made_once_for_all_of_them() {
        let name = format!("PimpMyShell.testrace.{}", std::process::id());
        let gate = std::sync::Arc::new(std::sync::Barrier::new(8));
        let threads: Vec<_> = (0..8)
            .map(|_| {
                let (name, gate) = (name.clone(), gate.clone());
                std::thread::spawn(move || {
                    gate.wait();
                    profile(&name, "PimpMyShell: a test")
                })
            })
            .collect();
        let got: Vec<Result<(Vec<u8>, PathBuf), String>> = threads.into_iter().map(|t| t.join().unwrap()).collect();
        let _ = unsafe { DeleteAppContainerProfile(wide(&name).as_ptr()) };
        let failed: Vec<&String> = got.iter().filter_map(|g| g.as_ref().err()).collect();
        assert!(failed.is_empty(), "{failed:?}");
        assert!(got.windows(2).all(|w| w[0] == w[1]), "the same container for all");
    }

    #[test]
    fn this_process_is_in_no_container() {
        assert_eq!(of_process(std::process::id()), Some(Sandbox::None));
    }

    #[test]
    fn a_containers_name_comes_apart_into_its_kind_and_its_copys_mark() {
        assert_eq!(parsed("pimpmyshell.twatch.1a2b3c4d"), Some(("twatch".into(), "1a2b3c4d".into())));
        assert_eq!(parsed("PimpMyShell.Poom.0A2B3C4D"), Some(("poom".into(), "0a2b3c4d".into())));
        assert_eq!(parsed("pimpmyshell.testsweep.0000abcd"), Some(("testsweep".into(), "0000abcd".into())));
        for helper in Helper::ALL {
            assert_eq!(parsed(&name(helper)), Some((helper.key().to_string(), install_mark())));
            assert_eq!(Helper::of_key(helper.key()), Some(helper));
        }
        assert_eq!(Helper::of_key("testsweep"), None, "a test's kind is no helper's, so a real sweep never takes a test's container");
        for other in ["microsoft.windowscalculator_8wekyb3d8bbwe", "pimpmyshell.twatch", "pimpmyshell.twatch.1a2b3c4", "pimpmyshell.twatch.1a2b3c4g", "pimpmyshell.twatch.1a2b3c4d.x", "pimpmyshell..1a2b3c4d", "pimpmyshellx.twatch.1a2b3c4d", "pimpmyshell.tw-atch.1a2b3c4d", ""] {
            assert_eq!(parsed(other), None, "{other}");
        }
    }

    #[test]
    fn only_a_gone_copys_recorded_containers_are_swept_and_never_this_ones() {
        let f = |moniker: &str, folder: Option<&str>, gone: bool| Found { sid: String::new(), moniker: moniker.into(), folder: folder.map(PathBuf::from), gone };
        let found = [
            f("pimpmyshell.poom.aaaaaaaa", Some(r"C:\gone"), true),
            f("pimpmyshell.twatch.bbbbbbbb", Some(r"C:\there"), false),
            f("pimpmyshell.fetch.cccccccc", None, true),
            f("pimpmyshell.fetch.dddddddd", Some(r"C:\gone"), true),
            f("microsoft.windowscalculator_8wekyb3d8bbwe", Some(r"C:\gone"), true),
            f("pimpmyshell.streamlink.eeeeeeee", Some(r"C:\gone too"), true),
        ];
        let swept: Vec<&str> = old_copies(&found, "DDDDDDDD").iter().map(|f| f.moniker.as_str()).collect();
        assert_eq!(swept, ["pimpmyshell.poom.aaaaaaaa", "pimpmyshell.streamlink.eeeeeeee"]);
    }

    /// A temporary folder of the test's own, by an exact name, taken away (empty, and only it) whatever happens.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(what: &str) -> Scratch {
            let dir = std::env::temp_dir().join(format!("pms-test{what}-{}", std::process::id()));
            std::fs::create_dir(&dir).expect("a folder of the test's own");
            Scratch(dir)
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            for file in ["pmsd.exe", "pms.exe", RECORD] {
                let _ = std::fs::remove_file(self.0.join(file));
            }
            let _ = std::fs::remove_dir(&self.0);
        }
    }

    #[test]
    fn a_record_says_the_folder_it_was_written_for() {
        let scratch = Scratch::new("record");
        let record = scratch.0.join(RECORD);
        assert_eq!(read_record(&record), None, "none yet");
        let dir = PathBuf::from(r"C:\Users\Somebody\Downloads\PimpMyShell 0.1.8 (2)");
        write_record(&record, &dir).unwrap();
        assert_eq!(read_record(&record).as_deref(), Some(dir.as_path()));
        write_record(&record, &dir).unwrap();
        assert_eq!(std::fs::read_to_string(&record).unwrap(), format!("{}\n", dir.display()), "written once, whole");
        let other = PathBuf::from(r"D:\PimpMyShell");
        write_record(&record, &other).unwrap();
        assert_eq!(read_record(&record), Some(other));
        std::fs::write(&record, "not a whole path\n").unwrap();
        assert_eq!(read_record(&record), None);
        assert_eq!(record_of(Path::new(r"C:\x\Packages\pimpmyshell.poom.1a2b3c4d\AC")), Path::new(r"C:\x\Packages\pimpmyshell.poom.1a2b3c4d").join(RECORD));
    }

    #[test]
    fn a_copy_is_gone_when_neither_of_its_programs_is_there() {
        let scratch = Scratch::new("gone");
        assert!(copy_gone(&scratch.0), "an empty folder");
        assert!(copy_gone(&scratch.0.join("not there")), "a folder that's gone");
        std::fs::write(scratch.0.join("pms.exe"), "").unwrap();
        assert!(!copy_gone(&scratch.0), "pms.exe");
        std::fs::remove_file(scratch.0.join("pms.exe")).unwrap();
        std::fs::write(scratch.0.join("pmsd.exe"), "").unwrap();
        assert!(!copy_gone(&scratch.0), "pmsd.exe");
        if let Some(drive) = ('D'..='Z').find(|d| std::fs::metadata(format!(r"{d}:\")).is_err()) {
            assert!(!copy_gone(Path::new(&format!(r"{drive}:\PimpMyShell"))), "a drive that isn't there now says nothing");
        }
    }

    /// How many entries of its own (not inherited) `path` has that let `sid` in.
    fn own_aces(path: &Path, sid: &[u8]) -> usize {
        unsafe {
            let (mut dacl, mut descriptor) = (null_mut(), null_mut());
            let read = GetNamedSecurityInfoW(wide(&path.to_string_lossy()).as_ptr(), SE_FILE_OBJECT, DACL_SECURITY_INFORMATION, null_mut(), null_mut(), &mut dacl, null_mut(), &mut descriptor);
            assert_eq!(read, 0, "its permissions");
            let mut found = 0;
            for i in 0..u32::from(*dacl.cast::<u8>().add(4).cast::<u16>()) {
                let mut ace: *mut c_void = null_mut();
                if GetAce(dacl, i, &mut ace) == 0 {
                    continue;
                }
                let (kind, flags, ace_sid) = (*ace.cast::<u8>(), *ace.cast::<u8>().add(1), ace.cast::<u8>().add(8));
                if kind == 0 && flags & 0x10 == 0 && std::slice::from_raw_parts(ace_sid, GetLengthSid(ace_sid.cast()) as usize) == sid {
                    found += 1;
                }
            }
            LocalFree(descriptor);
            found
        }
    }

    /// ROCK's sandbox, as the console starts its game in it: a container that isn't the stricter kind, holding PimpMyShell's
    /// own capability and nothing else (no network); its home read, its saves written, and nothing else of yours; with ROCK's
    /// mitigations (pms-pimpbox's games.rs: fonts and low-label images kept from it), and win32k on, for OpenGL. Windows'
    /// own cmd.exe stands in for the game.
    #[test]
    fn rock_reads_its_data_writes_its_saves_and_nothing_else() {
        use std::io::Write;
        let root = std::env::temp_dir().join(format!("pms-test-rocksandbox-{}", std::process::id()));
        let (home, other) = (root.join("rock"), root.join("yours"));
        let (data, saves) = (home.join("Data"), home.join("saves"));
        /// Its files and folders by name, and the container, taken away whatever happens.
        struct Made(PathBuf);
        impl Drop for Made {
            fn drop(&mut self) {
                let (home, other) = (self.0.join("rock"), self.0.join("yours"));
                let _ = remove(Helper::Rock, &[&home, &home.join("saves")]);
                for file in [home.join("Data").join("track.txt"), home.join("Data").join("written.txt"), home.join("saves").join("out.txt"), home.join("saves").join("leak.txt"), other.join("secret.txt")] {
                    let _ = std::fs::remove_file(file);
                }
                for folder in [home.join("Data"), home.join("saves"), home, other, self.0.clone()] {
                    let _ = std::fs::remove_dir(folder);
                }
            }
        }
        let _made = Made(root.clone());
        for folder in [&data, &saves, &other] {
            std::fs::create_dir_all(folder).unwrap();
        }
        std::fs::write(data.join("track.txt"), "Crete").unwrap();
        std::fs::write(other.join("secret.txt"), "yours").unwrap();
        let c = container(Helper::Rock, &[(&home, false), (&saves, true)], false).expect("ROCK's container");
        assert!(!c.lpac, "not the stricter kind: the graphics card's driver doesn't load in one");
        assert_eq!(c.capabilities, [capability(INSTALL_FILES).unwrap()], "PimpMyShell's own capability, and no network");
        let cmd = PathBuf::from(std::env::var("ComSpec").unwrap_or_else(|_| r"C:\Windows\System32\cmd.exe".into()));
        use pms_spawn::mitigate::*;
        let mut child = pms_spawn::Command::new(&cmd)
            .stdin(pms_spawn::Stdio::Piped)
            .stdout(pms_spawn::Stdio::Piped)
            .current_dir(&saves)
            .container(c)
            .mitigations(THEIRS | NO_FONTS | NO_LOW_LABEL_IMAGES)
            .spawn()
            .expect("it starts in it");
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetProcessMitigationPolicy(process: *mut c_void, policy: i32, buffer: *mut c_void, length: usize) -> i32;
        }
        let policy = |which: i32| {
            let mut flags = 0u32;
            assert_ne!(unsafe { GetProcessMitigationPolicy(child.handle(), which, (&raw mut flags).cast(), 4) }, 0);
            flags
        };
        // ProcessSystemCallDisablePolicy, ProcessFontDisablePolicy, ProcessImageLoadPolicy.
        assert_eq!(policy(4) & 1, 0, "win32k on");
        assert_eq!(policy(9) & 1, 1, "no fonts but Windows' own");
        assert_eq!(policy(10) & 2, 2, "no low-label images");
        assert!(matches!(of_process(child.id()), Some(Sandbox::Container { lpac: Some(false), .. })), "in a container, as its token says");
        let line = format!(
            "type \"{}\" > \"{}\"\r\ntype \"{}\" > \"{}\"\r\necho x > \"{}\"\r\nexit\r\n",
            data.join("track.txt").display(),
            saves.join("out.txt").display(),
            other.join("secret.txt").display(),
            saves.join("leak.txt").display(),
            data.join("written.txt").display()
        );
        let mut stdin = child.stdin.take().unwrap();
        stdin.write_all(line.as_bytes()).unwrap();
        drop(stdin);
        let mut said = String::new();
        let _ = std::io::Read::read_to_string(&mut child.stdout.take().unwrap(), &mut said);
        child.wait();
        assert_eq!(std::fs::read_to_string(saves.join("out.txt")).unwrap_or_default().trim(), "Crete", "its data read, into its saves: {said}");
        assert_eq!(std::fs::read_to_string(saves.join("leak.txt")).unwrap_or_default(), "", "nothing else of yours read");
        assert!(!data.join("written.txt").exists(), "and its data not written");
    }

    /// Every helper's start grants what it's let into again: that never adds a second entry, and a sandbox switched off and on
    /// leaves one.
    #[test]
    fn granting_again_adds_no_second_entry() {
        let scratch = Scratch::new("grant");
        let sid = derived("PimpMyShell.testgrant.00000000").expect("a SID");
        for _ in 0..3 {
            grant(&scratch.0, &sid, READ_RUN, false).unwrap();
        }
        assert_eq!(own_aces(&scratch.0, &sid), 1);
        grant(&scratch.0, &sid, CHANGE, false).unwrap();
        grant(&scratch.0, &sid, CHANGE, false).unwrap();
        assert_eq!(own_aces(&scratch.0, &sid), 1, "more rights, the same entry");
        grant(&scratch.0, &sid, 0, true).unwrap();
        assert_eq!(own_aces(&scratch.0, &sid), 0);
        grant(&scratch.0, &sid, CHANGE, false).unwrap();
        assert_eq!(own_aces(&scratch.0, &sid), 1, "off and on again");
    }

    /// A real container, of a kind no helper is, recorded for a folder that isn't there: the sweep takes it away, with what it was
    /// let into, as it would an old copy's; and leaves it while it has no record, or it's this copy's, or its kind's not to touch.
    #[test]
    fn an_old_copys_container_is_swept_with_what_it_was_let_into() {
        let name = format!("PimpMyShell.testsweep.{:08x}", std::process::id());
        /// The test's container, taken away whatever happens.
        struct Made<'a>(&'a str);
        impl Drop for Made<'_> {
            fn drop(&mut self) {
                let record = derived(self.0).and_then(|s| own_folder(&sid_string(s.as_ptr().cast_mut().cast())).ok()).map(|f| record_of(&f));
                let _ = unsafe { DeleteAppContainerProfile(wide(self.0).as_ptr()) };
                if let Some(record) = record {
                    let _ = std::fs::remove_file(&record);
                    let _ = record.parent().map(std::fs::remove_dir);
                }
            }
        }
        let shared = Scratch::new("sweep");
        let _made = Made(&name);
        let (sid, folder) = profile(&name, "PimpMyShell: a test").expect("made");
        let sid_text = sid_string(sid.as_ptr().cast_mut().cast());
        grant(&shared.0, &sid, CHANGE, false).unwrap();
        let listed: Vec<(String, String)> = registered().into_iter().filter(|(s, _)| *s == sid_text).collect();
        assert_eq!(listed, [(sid_text.clone(), name.to_ascii_lowercase())], "listed as Windows keeps it");
        let (_, mark) = parsed(&name).unwrap();
        let elsewhere = if mark == "ffffffff" { "fffffffe" } else { "ffffffff" };
        let folders = |_: &str| Some(vec![shared.0.clone()]);
        assert_eq!(sweep_these(listed.clone(), elsewhere, folders), 0, "no record: left alone");
        let nowhere = shared.0.join("a copy that's gone");
        write_record(&record_of(&folder), &nowhere).unwrap();
        assert_eq!(read_record(&record_of(&folder)), Some(nowhere));
        assert_eq!(sweep_these(listed.clone(), &mark, folders), 0, "this copy's own: left alone");
        assert_eq!(sweep_these(listed.clone(), elsewhere, |_| None), 0, "a kind not to touch: left alone");
        assert_eq!(own_aces(&shared.0, &sid), 1);
        assert_eq!(sweep_these(listed, elsewhere, folders), 1, "an old copy's: swept");
        assert_eq!(own_aces(&shared.0, &sid), 0, "what it was let into, taken back");
        assert!(!registered().iter().any(|(s, _)| *s == sid_text), "its profile's gone");
        assert!(!record_of(&folder).exists() && !folder.exists(), "and its folder with its record");
    }
}
