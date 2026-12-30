//! `pms.toml`: everything the daemon keeps applied. Every section is optional; the meters
//! keys (`interval_ms`, `[counters]`, `[[meter]]`) stay top-level so `pms meters <file>`
//! reads the same file.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// Where the user's settings live: `%APPDATA%\PimpMyShell`, the roaming profile, so they follow the user to another
/// PC (as VS Code's settings.json does). The machine's own files - logs, the TAP's copies, icons, the banners it
/// switched off, update state - stay in `pms_tap::data_dir()`, `%LOCALAPPDATA%\PimpMyShell`.
pub fn config_dir() -> PathBuf {
    match std::env::var_os("APPDATA") {
        Some(base) => PathBuf::from(base).join("PimpMyShell"),
        None => pms_tap::data_dir(),
    }
}

/// The folder of the config the daemon runs with, once it's said which: the TVs' saved state lives beside it, as the sets are named
/// there. A dev run on a config of its own keeps its own.
static RUNNING_DIR: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
/// The config the daemon runs with, once it's said: what's written back into it from elsewhere than the daemon's loop (how
/// Twaterama was left) goes there.
static RUNNING: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

/// Says which config the daemon runs with, and brings the TVs' state over from where it was kept before (`pms_tap::data_dir()`),
/// once, for the default config.
pub fn running_with(path: &Path) {
    let dir = path.parent().map_or_else(config_dir, Path::to_path_buf);
    if is_default(path) {
        for name in ["tv.txt", "twatch.txt"] {
            let (old, new) = (pms_tap::data_dir().join(name), dir.join(name));
            if old.is_file() && !new.exists() {
                match std::fs::rename(&old, &new) {
                    Ok(()) => crate::log(format!("moved {name} beside the config")),
                    Err(e) => crate::log(format!("couldn't move {name} beside the config: {e}")),
                }
            }
        }
    }
    let _ = RUNNING_DIR.set(dir);
    let _ = RUNNING.set(path.to_path_buf());
}

/// The config the daemon runs with, once it's said which (`running_with`).
pub fn running() -> Option<&'static Path> {
    RUNNING.get().map(PathBuf::as_path)
}

/// The widgets that ship and have been taken off the taskbar, by label, in the order they ship in. (Not the TV: there's a way to add
/// one that names it.)
pub fn taken_off(config: &Config) -> Vec<String> {
    let have = |label: &str| config.meters.iter().any(|m| m.label.eq_ignore_ascii_case(label));
    let shipped = parse(EXAMPLE).map(|c| c.meters).unwrap_or_default();
    shipped.into_iter().filter(|m| m.style != Style::Screen && !have(&m.label)).map(|m| m.label).collect()
}

/// What it takes to put back a widget that ships and was taken off (`as_it_ships`).
pub struct Shipped {
    /// Where it goes: after the nearest of those that ship before it that's there.
    pub at: usize,
    pub meter: MeterSpec,
    /// The counters it reads.
    pub counters: BTreeMap<String, CounterSpec>,
}

/// `label`, a widget that ships, as it ships, to go back into `config`.
pub fn as_it_ships(config: &Config, label: &str) -> Option<Shipped> {
    let base = parse(EXAMPLE).ok()?;
    let there = |meters: &[MeterSpec], label: &str| meters.iter().position(|m| m.label.eq_ignore_ascii_case(label));
    let shipped = there(&base.meters, label)?;
    let at = base.meters[..shipped].iter().rev().find_map(|b| there(&config.meters, &b.label)).map_or(0, |i| i + 1);
    let meter = base.meters[shipped].clone();
    let mut reads = meter.expr.as_ref().map(Exprs::list).unwrap_or_default();
    reads.extend([&meter.max, &meter.show_above].into_iter().filter_map(|m| match m {
        Some(Max::Expr(e)) => Some(e.clone()),
        _ => None,
    }));
    reads.extend(meter.show_when.iter().map(|w| w.expr.clone()));
    let names: Vec<&str> = reads.iter().flat_map(|e| e.split(|c: char| !c.is_alphanumeric() && c != '_')).collect();
    let counters = base.counters.into_iter().filter(|(name, _)| names.contains(&name.as_str())).collect();
    Some(Shipped { at, meter, counters })
}

/// Puts back `label`, a widget that ships, unless it's there: where it went.
pub fn put_back(config: &mut Config, label: &str) -> Option<usize> {
    if config.meters.iter().any(|m| m.label.eq_ignore_ascii_case(label)) {
        return None;
    }
    let Shipped { at, meter, counters } = as_it_ships(config, label)?;
    for (name, spec) in counters {
        config.counters.entry(name).or_insert(spec);
    }
    config.meters.insert(at, meter);
    Some(at)
}

/// Where a file that goes with the running config's sets is kept: beside it.
pub fn beside_config(name: &str) -> PathBuf {
    RUNNING_DIR.get().cloned().unwrap_or_else(config_dir).join(name)
}

/// The config: `pms.toml` in `config_dir()`. One in the place it had before 0.1.3 (`legacy_path`) moves over the
/// first time this is asked, with the settings' backup of it.
pub fn default_path() -> PathBuf {
    static MOVED: std::sync::Once = std::sync::Once::new();
    let path = config_dir().join("pms.toml");
    MOVED.call_once(|| move_config(&legacy_path(), &path));
    path
}

/// Where the config was before 0.1.3: `%LOCALAPPDATA%\PimpMyShell\pms.toml`.
pub fn legacy_path() -> PathBuf {
    pms_tap::data_dir().join("pms.toml")
}

/// The config a program was given (its first argument), or the default one. The old default (a start-at-sign-in
/// entry written before 0.1.3 names it) means the default: the config has moved from there.
pub fn given(arg: Option<std::ffi::OsString>) -> PathBuf {
    match arg.map(PathBuf::from) {
        Some(p) if !same_file_name(&p, &legacy_path()) => p,
        _ => default_path(),
    }
}

/// Whether `path` is the default config (`default_path`).
pub fn is_default(path: &Path) -> bool {
    same_file_name(path, &default_path())
}

fn same_file_name(a: &Path, b: &Path) -> bool {
    let full = |p: &Path| std::path::absolute(p).map(|p| p.display().to_string().to_lowercase()).unwrap_or_default();
    full(a) == full(b)
}

/// Moves the config at `old` (and its `.toml.bak`) to `path`, unless there's one at `path` already: then nothing is
/// touched. A move it can't make (a roaming profile on another drive) copies instead; the old file then stays.
fn move_config(old: &Path, path: &Path) {
    if path.exists() || !old.is_file() {
        return;
    }
    if let Some(dir) = path.parent()
        && let Err(e) = std::fs::create_dir_all(dir)
    {
        crate::log(format!("couldn't create {} for the config: {e}", dir.display()));
        return;
    }
    for (from, to) in [(old.to_path_buf(), path.to_path_buf()), (old.with_extension("toml.bak"), path.with_extension("toml.bak"))] {
        if !from.is_file() || to.exists() {
            continue;
        }
        match std::fs::rename(&from, &to) {
            Ok(()) => crate::log(format!("moved {} to {}", from.display(), to.display())),
            Err(e) => match std::fs::copy(&from, &to) {
                Ok(_) => crate::log(format!("copied {} to {}, keeping the old one, as it couldn't be moved: {e}", from.display(), to.display())),
                Err(e) => crate::log(format!("couldn't move {} to {}: {e}", from.display(), to.display())),
            },
        }
    }
}

/// The example config, which a first run starts from.
pub const EXAMPLE: &str = include_str!("../../pms.example.toml");

/// What the defaults were in past releases, to tell a file's leftovers from its owner's choices (`adopt_layers`).
const PAST_DEFAULTS: [&str; 4] =
    [include_str!("../shipped/0.1.0.toml"), include_str!("../shipped/0.1.1.toml"), include_str!("../shipped/0.1.2.toml"), include_str!("../shipped/0.1.3.toml")];

/// Marks a file holding only what its owner changed, on top of `EXAMPLE` (layers.rs). A file without it holds every
/// setting, as files did before 0.1.4 (and an empty one means a stock taskbar).
const LAYERED: &str = "config_version";

const HEADER: &str = "# Your PimpMyShell settings: only what you've changed. Everything else comes from the defaults, which can
# improve with updates. pms.example.toml has every option, and the settings window changes them for you.

config_version = 2
";

/// The newest `config_version` this build knows, which HEADER writes. A file a newer PimpMyShell wrote (one an older build finds,
/// on a roaming profile, or after going back a version) can hold settings this build doesn't know, which it would leave out as it
/// saved: so it never writes over one, and says so (`newer`).
pub const CONFIG_VERSION: i64 = 2;

/// The `config_version` of the file at `path`, when it's newer than this build knows: a file this build leaves alone.
pub fn newer(path: &Path) -> Option<i64> {
    newer_in(&std::fs::read_to_string(path).ok()?)
}

fn newer_in(text: &str) -> Option<i64> {
    let table: toml::Table = text.parse().ok()?;
    table.get(LAYERED)?.as_integer().filter(|v| *v > CONFIG_VERSION)
}

/// Why a newer file isn't written over, for the log.
fn newer_says(path: &Path, version: i64) -> String {
    format!("{}: left alone, as a newer PimpMyShell wrote it (config_version {version}; this one knows up to {CONFIG_VERSION})", path.display())
}

/// The files of the settings at `path` that PimpMyShell writes: what one version may convert, and another then not read.
fn files(path: &Path) -> Vec<PathBuf> {
    vec![path.to_path_buf(), network_path(path), place_path(path), watchlist_path(path), path.with_file_name("tv.txt"), path.with_file_name("twatch.txt"), path.with_file_name("pimper.txt")]
}

/// Where the settings at `path` are kept as they were before a version that installed itself: a folder for each `config_version`
/// there's been. Beside them, not in PimpMyShell's own folder, which its helpers can read: the proxy's in these.
const BEFORE: &str = "before-update-";

pub(crate) fn before(path: &Path, version: i64) -> PathBuf {
    path.with_file_name(format!("{BEFORE}{version}"))
}

/// The folders of `before` there are, and the `config_version` each is of.
fn befores(path: &Path) -> Vec<(i64, PathBuf)> {
    let there = path.parent().and_then(|dir| std::fs::read_dir(dir).ok()).into_iter().flatten().flatten();
    there.filter_map(|d| Some((d.file_name().to_str()?.strip_prefix(BEFORE)?.parse().ok()?, d.path()))).collect()
}

/// The `config_version` of the file at `path`: 0 if it says none, or there's no file. One that can't be read now is an error, not a 0:
/// it may well say one.
fn version_of(path: &Path) -> Result<i64, String> {
    let table = what_it_says(path)?.and_then(|t| t.parse::<toml::Table>().ok());
    Ok(table.and_then(|t| t.get(LAYERED)?.as_integer()).unwrap_or(0))
}

/// Whether the settings at `path` say, now, that a version may take over by itself, as `Config::installs_updates` does: read for that
/// alone, converting nothing. Ones that can't be read don't.
pub fn updates_itself(path: &Path) -> bool {
    std::fs::read_to_string(path).ok().and_then(|t| t.parse::<toml::Table>().ok()).is_some_and(|t| {
        t.get("update_check").and_then(toml::Value::as_bool) == Some(true) && t.get("update_itself").and_then(toml::Value::as_bool) == Some(true)
    })
}

/// Keeps the settings at `path` as they are, before a new version gets at them; which `config_version` they are.
pub fn keep_before(path: &Path) -> Result<i64, String> {
    let version = version_of(path)?;
    copy_to(files(path).into_iter(), &before(path, version))?;
    Ok(version)
}

/// Takes away what `keep_before` kept.
pub fn forget_kept(path: &Path) {
    for (_, dir) in befores(path) {
        forget_copy(path, &dir);
    }
}

/// Takes away what `keep_before` or `copy_to_try` put in `dir`, and `dir`, if that leaves it empty.
pub fn forget_copy(path: &Path, dir: &Path) {
    for file in files(path) {
        let _ = std::fs::remove_file(dir.join(file.file_name().unwrap_or_default()));
    }
    let _ = std::fs::remove_dir(dir);
}

/// Copies the settings at `path` into `dir`, for a version to be tried on: all of them but the network's, which they're read without as
/// well, and which has no business in the temporary folder, with a proxy's password in it.
pub fn copy_to_try(path: &Path, dir: &Path) -> Result<(), String> {
    copy_to(files(path).into_iter().filter(|f| *f != network_path(path)), dir)
}

/// Copies `files` into `dir`: what isn't there isn't in `dir` either.
fn copy_to(files: impl Iterator<Item = PathBuf>, dir: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    for file in files {
        let Some(name) = file.file_name() else { continue };
        let kept = dir.join(name);
        match std::fs::read(&file) {
            Ok(bytes) => write_whole(&kept, bytes)?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => match std::fs::remove_file(&kept) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(format!("{}: {e}", kept.display())),
                _ => {}
            },
            Err(e) => return Err(format!("{}: {e}", file.display())),
        }
    }
    Ok(())
}

/// The version that got at the settings at `path` was gone back from: if it converted them (whatever does raises `config_version`),
/// they're put back as `keep_before` last kept them for the version there is now. What it had made of them stays beside each, as
/// `.newer`. Whether it did. `knows`: the newest `config_version` that one can read.
pub fn put_settings_back(path: &Path, knows: i64) -> Result<bool, String> {
    if version_of(path)? <= knows {
        return Ok(false);
    }
    let name = path.file_name().unwrap_or_default();
    let Some((_, dir)) = befores(path).into_iter().filter(|(v, dir)| *v <= knows && dir.join(name).is_file()).max_by_key(|(v, _)| *v) else { return Ok(false) };
    let kept = |file: &Path| dir.join(file.file_name().unwrap_or_default());
    // The settings themselves last: cut short, their version still says there's more to put back.
    for file in files(path).into_iter().rev() {
        let was = match std::fs::read(kept(&file)) {
            Ok(bytes) => Some(bytes),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            // Kept, and it can't be read now: it isn't done, rather than nothing to put back.
            Err(e) => return Err(format!("{}: {e}", kept(&file).display())),
        };
        // Put back already, by a time that was cut short: what's beside it is what the newer one had made of it, and stays that.
        if was.is_some() && std::fs::read(&file).ok() == was {
            continue;
        }
        let mut newer = file.clone().into_os_string();
        newer.push(".newer");
        if file.is_file() {
            std::fs::copy(&file, &newer).map_err(|e| format!("{}: {e}", file.display()))?;
        }
        if let Some(bytes) = was {
            write_whole(&file, bytes)?;
        }
    }
    Ok(true)
}

/// What's in the file at `path`, or None if there's no such file. Any other trouble is an error, never None: what's there is somebody's,
/// and would be written over. One that another program has open is tried again for a little while.
pub(crate) fn what_it_says(path: &Path) -> Result<Option<String>, String> {
    let mut tries = 0;
    loop {
        match std::fs::read_to_string(path) {
            Ok(text) => return Ok(Some(text)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            // Not that it isn't text: that's how it is, however often it's read.
            Err(e) if e.kind() == std::io::ErrorKind::InvalidData || tries == 5 => return Err(format!("{}: {e}", path.display())),
            Err(_) => std::thread::sleep(std::time::Duration::from_millis(40)),
        }
        tries += 1;
    }
}

/// Writes `contents` to `path` whole, through a temporary file beside it, so that what reads it (the daemon's reload, the settings
/// window) finds the old file or the new one and never half of one. The temporary file is named for this process, as the daemon and
/// the settings window both write these files, and two writers sharing one could each rename the other's half-written file into place.
pub fn write_whole(path: &Path, contents: impl AsRef<[u8]>) -> Result<(), String> {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".{}.tmp", std::process::id()));
    let tmp = path.with_file_name(name);
    // On the disk before it takes the other's place: Windows may put the new name there first, and a power cut between the two would
    // leave a file of nothing.
    let written = std::fs::File::create(&tmp).and_then(|mut file| {
        std::io::Write::write_all(&mut file, contents.as_ref())?;
        file.sync_all()
    });
    if let Err(e) = written {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("{}: {e}", tmp.display()));
    }
    std::fs::rename(&tmp, path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        format!("{}: {e}", path.display())
    })
}

/// Held while a process reads the settings file, decides what to change, and writes it: the daemon (for what a TV's remote asked)
/// and the settings window each go by what's in the file, and neither may write between the other's reading and writing. One for
/// the session, whatever the file. Taken with a short wait, and gone without after that: a writer that's stuck mustn't stop the rest.
pub struct WriteLock(windows::Win32::Foundation::HANDLE);

impl WriteLock {
    pub fn take() -> Option<WriteLock> {
        use windows::Win32::Foundation::{CloseHandle, WAIT_ABANDONED, WAIT_OBJECT_0};
        use windows::Win32::System::Threading::{CreateMutexW, WaitForSingleObject};
        let handle = match unsafe { CreateMutexW(None, false, windows_core::w!(r"Local\PimpMyShellConfigWrite")) } {
            Ok(h) => h,
            Err(e) => {
                crate::log(format!("the settings' write lock: {e}; writing without it"));
                return None;
            }
        };
        // An abandoned one (its writer died) is ours all the same: the file was written whole, or not at all.
        match unsafe { WaitForSingleObject(handle, 2_000) } {
            WAIT_OBJECT_0 | WAIT_ABANDONED => Some(WriteLock(handle)),
            _ => {
                crate::log("the settings' write lock is still held after 2 s: writing without it");
                let _ = unsafe { CloseHandle(handle) };
                None
            }
        }
    }
}

impl Drop for WriteLock {
    fn drop(&mut self) {
        use windows::Win32::Foundation::CloseHandle;
        use windows::Win32::System::Threading::ReleaseMutex;
        unsafe {
            let _ = ReleaseMutex(self.0);
            let _ = CloseHandle(self.0);
        }
    }
}

/// A first run: no config yet at `path`, so start from the example.
pub fn ensure(path: &Path) -> Result<(), String> {
    begin(path, crate::update::installed() && crate::update::can_itself())
}

/// The same; `itself`: where new versions can install themselves, they do for somebody new, whom the first question tells so. Settings
/// that are there already are left as they are.
fn begin(path: &Path, itself: bool) -> Result<(), String> {
    if path.exists() {
        return Ok(());
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let given = if itself { format!("{HEADER}\nupdate_itself = true\n") } else { HEADER.to_string() };
    write_whole(path, given)
}

#[derive(Deserialize, Serialize, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Config {
    #[serde(default = "default_interval")]
    pub interval_ms: u64,
    /// Meter cell height, but for bars: "compact" (75% of the taskbar), "tall" (87.5%, default) or "full" (100%).
    #[serde(default = "default_height")]
    pub meter_height: String,
    /// The same for meters of bars (threads, GPU engines, disks, adapters): default "full", all but a pixel of the taskbar.
    #[serde(default = "default_bar_height")]
    pub bar_height: String,
    /// Font for meter values; default "Cascadia Mono, Consolas" (fixed-width digits).
    pub value_font: Option<String>,
    /// "auto" (default: follow Windows' light/dark mode for the taskbar), "dark" or "light". Picks
    /// the backdrop's look and the color of our text.
    #[serde(default = "default_theme", skip_serializing_if = "is_auto")]
    pub theme: String,
    /// What everything's said in: "auto" (default: Windows' own language where PimpMyShell speaks it, and English where it
    /// doesn't), or one of the languages in `lang/` by its code, like "en_RN".
    #[serde(default = "default_theme", skip_serializing_if = "is_auto")]
    pub language: String,
    /// Frame-rate cap for the long-running animations (the hot-mic alert), always; unset or 0: none, the
    /// display's full rate.
    pub max_fps: Option<u32>,
    /// The cap while the PC runs on its battery (unset: 30; 0: none). The lower of it and max_fps wins.
    pub battery_fps: Option<u32>,
    /// Count software adapters - Microsoft Basic Render Driver (WARP), Windows' CPU stand-in for a GPU - in GPU
    /// meters and `agg = "engine"` counters. Default false: they're left out.
    #[serde(default, skip_serializing_if = "is_false")]
    pub software_gpus: bool,
    /// A built-in meter's tooltip, once the pointer has rested on it, has the programs using its device most above it, and for a
    /// CPU thread or a GPU engine that part's own above that (tops.rs). On unless you say otherwise; nothing's counted for it
    /// until somebody looks.
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    pub meter_top_users: bool,
    /// While a game fills the screen and keeps the graphics card busy (games.rs), the TVs say so and draw nothing, Twatch TVs make
    /// way, and the console stops, unless someone's played it since it started. On unless you say otherwise.
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    pub rest_for_games: bool,
    /// While a window fills the screen the taskbar's on, so it can't be seen (a game, a video), the TVs stop drawing and Twatch TVs
    /// with their sound off stop: as when the display's off. On unless you say otherwise.
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    pub rest_when_covered: bool,
    /// What `[pimpbox]`'s `autostart` and `video`, and `[poom]`'s `demos`, were called before 0.1.11, up here. Read, moved there
    /// (`brought_up_to_date`), and not written again.
    #[serde(default, skip_serializing)]
    pub console_autostart: Option<bool>,
    #[serde(default, skip_serializing)]
    pub console_video: Option<String>,
    #[serde(default, skip_serializing)]
    pub console_demos: Option<bool>,
    /// The units of THC's weather, on channel 5, once a place is chosen for it (the place lives beside this file, in
    /// `place_path`): "auto" (the default: as Windows' region measures, °F and mph in the US, °C and km/h elsewhere), "imperial"
    /// or "metric".
    #[serde(default = "default_thc_units", skip_serializing_if = "is_auto")]
    pub thc_units: String,
    /// The signal a TV channel's feed comes in through, in the Media Pimper's card beside a TV's remote (feed/analog.rs): "subtle"
    /// (brightness and colour sent apart, a subtle touch of analog), "notch" (composite, the
    /// colour on its subcarrier, taken apart by a tuner card's notch filter of 1998: rainbows on fine stripes, dots crawling
    /// along a colour's edges), "notch_comb" (the same card with its 2-line chroma comb on: fewer rainbows, the colour smeared a
    /// line down), "old_tuner" (the usual: the same card behind an older tuner whose IF delay isn't corrected, the colour lagging
    /// the brightness, to the right of its edges) or "comb" (composite, taken apart by an adaptive comb filter of the 2000s:
    /// sharper, with dots hanging on a colour's top and bottom edges instead). The card's View menu changes it too. The console's
    /// channel comes in on its component cable whatever this says.
    #[serde(default = "default_pimper_signal", skip_serializing_if = "is_usual_signal")]
    pub pimper_signal: String,
    /// While the internet's out, the cable guy comes on the TVs about it: what's wrong, and for how long (outage.rs, tv/cable_guy.rs);
    /// and a notification says so once it's back.
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    pub cable_guy: bool,
    /// Captain Midnight breaks into the TVs when something on the PC needs seeing to: a disk that's nearly full, memory running out, a
    /// battery that's nearly flat, a program that's stopped answering (trouble.rs).
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    pub captain_midnight: bool,
    /// Channel 3's crab gets out every few hours, and walks along the taskbar to the busiest meter (crab.rs).
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    pub crab_gets_out: bool,
    /// Channel 1's videos move to the music: a helper, pms-ears.exe, hears what the PC plays, never a microphone, and says only its beat
    /// and how loud it is (playing.rs). Off, they go by the clock.
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    pub ph1_listens: bool,
    /// A TV starting up runs through its channels, from `tv_intro_from` to `tv_intro_to`, game or no game, and is in Smart-o-Matic
    /// from there on. Off, it comes on where it was left, and as it was left.
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    pub tv_intro: bool,
    /// The channel the run starts on (Captain Midnight's, 1295), and the one it ends on (the console's, 304), where Smart-o-Matic
    /// takes over.
    #[serde(default = "intro_from", skip_serializing_if = "is_intro_from")]
    pub tv_intro_from: u32,
    #[serde(default = "intro_to", skip_serializing_if = "is_intro_to")]
    pub tv_intro_to: u32,
    /// How long every shuffling TV stayed on a channel, and whether each went a little late, from before Smart-o-Matic knew for
    /// itself (tv.rs's `DWELL`). Read, and forgotten: what a file said then isn't what `[smart_o_matic]` says now.
    #[serde(default, skip_serializing)]
    pub shuffle_seconds: Option<toml::Value>,
    #[serde(default, skip_serializing)]
    pub shuffle_jitter: Option<toml::Value>,
    /// Smart-o-Matic, a TV left to wander its channels: how long it stays on each, and whether it waits for the end of a race or
    /// a demo on the PIMPBOX's. Absent: its defaults.
    pub smart_o_matic: Option<SmartOMatic>,
    /// One of PimpMyShell's programs found holding far more memory than it needs (leaks.rs) is restarted without asking.
    /// Off unless you say so: then a notice asks, and offers this.
    #[serde(default, skip_serializing_if = "is_false")]
    pub restart_leaks: bool,
    /// Windows' notification service (WpnUserService) is restarted when it's held more than a gigabyte for half a minute
    /// (leaks.rs), and a notification says so. Off, it only says so.
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    pub restart_notification_service: bool,
    /// A notification when Explorer is holding a lot of ours (explorer.rs). Explorer is only ever restarted when you ask.
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    pub notify_explorer: bool,
    /// Software update: whether the daemon checks GitHub for a newer version by itself (a while after each start,
    /// then every day or two) and downloads it. On by default; unset means the first
    /// run's question isn't answered yet, and until it is (OK or closing it: on; no: off), nothing is checked.
    pub update_check: Option<bool>,
    /// Which version software update offers: "stable" (default), the one the repository's update/stable.txt names,
    /// or "latest", the newest release published.
    #[serde(default = "default_channel", skip_serializing_if = "is_stable")]
    pub update_channel: String,
    /// Software update: whether a new version installs itself, once nobody would notice, if it's been approved for that (package.rs), and
    /// goes back if it doesn't work here. Off unless the file says so, which only a new one does from the start (`begin`): nobody's settings
    /// from before change by themselves. Off, or for one that isn't approved, its installer's downloaded, and runs once asked.
    #[serde(default, skip_serializing_if = "is_false")]
    pub update_itself: bool,
    /// Software update: a notification, once a run, when checks by themselves can't be made (the download helper's sandbox
    /// can't be) or haven't worked for a week. On by default.
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    pub update_warn: bool,
    #[serde(default)]
    pub counters: BTreeMap<String, CounterSpec>,
    #[serde(default, rename = "meter")]
    pub meters: Vec<MeterSpec>,
    /// Absent: keep the stock acrylic.
    pub backdrop: Option<Backdrop>,
    /// Absent: don't watch the microphone.
    pub hotmic: Option<Hotmic>,
    /// Absent (or `enabled = false`): native toasts as usual. `toasts()` is it while they're on.
    pub toasts: Option<Toasts>,
    /// Absent: the Start button stays as it is.
    pub start_glow: Option<StartGlow>,
    /// Absent: the app buttons stay as they are.
    pub app_glow: Option<AppGlow>,
    /// What a Twatch TV (a `screen` meter with `set = "twatch"`) does. Absent: its defaults, with no favorites.
    pub twatch: Option<Twatch>,
    /// Which helpers run sandboxed (pms::sandbox), each in an AppContainer of its own. Absent: all of them.
    pub sandbox: Option<Sandboxes>,
    /// Which of PimpMyShell's processes are in efficiency mode (pms::efficiency). Absent: all of them, as far as each goes.
    pub efficiency: Option<Efficiency>,
    /// The PIMPBOX, the console on TV channel 304, whatever game's in it: what's the console's own. Absent: its defaults.
    pub pimpbox: Option<Pimpbox>,
    /// POOM, the PIMPBOX's Doom: what's its own. Absent: its defaults.
    pub poom: Option<Poom>,
    /// What `[poom.archive]` was before 0.1.11, `[demos]`. Read, moved there, and not written again.
    #[serde(default, skip_serializing)]
    pub demos: Option<Demos>,
    /// Channel 37, Number One: the ISS's urine tank (iss/). Absent: its defaults, which have it switched on.
    pub iss: Option<Iss>,
    /// Channel 99, H$N, the shopping channel (shop/). Absent: nothing's been bought that isn't a setting of its own.
    pub shop: Option<Shop>,
    /// A proxy, and what goes through it (net.rs). It lives in a file of its own (`network_path`), as the favorites do, so that the
    /// settings file can be shared without it: read here from a file from before that, and not written here again. Absent: none.
    #[serde(default, skip_serializing)]
    pub network: Option<Network>,
    /// What the file says that can't be used, each as the error it would have been: a setting nobody knows, or a value that won't
    /// do. Each is left out, so that the rest still loads, and is for the settings to show (problem.rs reads them).
    #[serde(skip)]
    pub issues: Vec<String>,
    /// The favorites' file is there and couldn't be read, so what's here of them isn't what it says: it's not written over (`save`).
    #[serde(skip)]
    pub favorites_unread: bool,
}

/// A SOCKS5 proxy, and what goes through it: nothing, unless you switch it on. Whatever's to go through it and can't reach it
/// fails, rather than go without it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(deny_unknown_fields, default)]
pub struct Network {
    /// "socks5://host:port", or "socks5h://host:port" for names to be looked up at the proxy too, with "user:password@" before the
    /// host if it wants them. Empty: no proxy.
    pub proxy: String,
    /// Twatch TV's looks at who's live, and its pictures.
    pub live_checks: bool,
    /// Number One's ISS telemetry.
    pub iss: bool,
    /// THC's weather: the forecasts for the place chosen, and the settings' search for one.
    pub weather: bool,
    /// Earth's clouds, over PTV's Earth.
    pub clouds: bool,
    /// Twitch's streams: Streamlink finding them, and the video itself. They go together: the address Streamlink gets names the
    /// IP address that asked for it, so the video going another way would tie the two together.
    pub streams: bool,
    /// PimpMyShell's updates.
    pub updates: bool,
    /// Games, and Streamlink itself.
    pub downloads: bool,
    /// Each of those goes as somebody else: a user name and password of its own, made up at random each time PimpMyShell starts, in
    /// place of any in `proxy`. Tor keeps what comes with different ones on different circuits.
    pub isolate: bool,
    /// The video's own switch, from before it went with `streams`. Read, and forgotten.
    #[serde(default, skip_serializing)]
    pub video: Option<bool>,
}

impl Network {
    /// What each use's switch is at. Taken apart whole, here and in `send_all`, so that a use that's added can't be left out of
    /// what's said of them all.
    fn switches(&self) -> [bool; 7] {
        let Network { live_checks, iss, weather, clouds, streams, updates, downloads, proxy: _, isolate: _, video: _ } = self;
        [*live_checks, *iss, *weather, *clouds, *streams, *updates, *downloads]
    }

    /// Whether anything goes through the proxy; and whether everything does.
    pub fn sends_any(&self) -> bool {
        self.switches().contains(&true)
    }

    pub fn sends_everything(&self) -> bool {
        !self.switches().contains(&false)
    }

    /// Everything through the proxy, or nothing.
    pub fn send_all(&mut self, on: bool) {
        let Network { live_checks, iss, weather, clouds, streams, updates, downloads, proxy: _, isolate: _, video: _ } = self;
        for switch in [live_checks, iss, weather, clouds, streams, updates, downloads] {
            *switch = on;
        }
    }
}

/// The network settings' own file, beside the settings: a proxy's address, and the password it may have, aren't for sharing.
pub fn network_path(path: &Path) -> PathBuf {
    path.with_file_name("pms-network.toml")
}

/// Where THC's weather is for (weather/place.rs), beside the settings: the place chosen under Settings > TV, which is for nobody
/// else to read in a settings file shared for help.
pub fn place_path(path: &Path) -> PathBuf {
    path.with_file_name("pms-thc-place.toml")
}

/// The proxy, while the network settings' file won't load: nowhere, for everything, until it's fixed. Not knowing whether a
/// proxy was wanted, nothing goes without one.
pub const NETWORK_UNREAD: &str = "(pms-network.toml didn't load: fix it, and nothing goes out until then)";

const NETWORK_HEADER: &str = "# Your PimpMyShell network settings: a proxy, and what goes through it. They're kept out of pms.toml so that it can be
# shared without them. Settings > Network changes them for you; pms.example.toml says what each one is.

";

/// The network settings come from their own file. One that isn't there yet is made from what the settings used to hold.
fn take_in_network(path: &Path, config: &mut Config) {
    let file = network_path(path);
    let read = match what_it_says(&file) {
        Ok(Some(text)) => toml::from_str::<Network>(&text).map_err(|e| format!("{}: {}", file.display(), unquoted(&e.to_string()))),
        Ok(None) => {
            if let Some(n) = &config.network {
                let _ = save_network(path, n);
            }
            return;
        }
        Err(e) => Err(e),
    };
    config.network = Some(read.unwrap_or_else(|e| {
        // A file that won't read could have been a proxy: everything goes nowhere until it's fixed, rather than without one.
        crate::log(format!("{e}; nothing goes out over the network until it's fixed"));
        let mut nowhere = Network { proxy: NETWORK_UNREAD.into(), ..Default::default() };
        nowhere.send_all(true);
        nowhere
    }));
}

/// What stands in for the settings at `path` while they don't load, and none that did are kept: every default. But a proxy is still
/// gone through, as its file says.
pub fn stand_in(path: &Path) -> Result<Config, String> {
    let mut config: Config = toml::from_str("").map_err(|e| format!("an empty config: {e}"))?;
    take_in_network(path, &mut config);
    Ok(config)
}

/// An error reading a settings file, without the line of it that the error quotes: for the log, which people share, where a
/// network settings line would give away the proxy, and maybe its password. What's left says which line, and what's wrong.
pub fn unquoted(error: &str) -> String {
    let quoted = |l: &str| {
        let l = l.trim_start();
        l.starts_with('|') || l.split_once('|').is_some_and(|(n, _)| !n.trim().is_empty() && n.trim().chars().all(|c| c.is_ascii_digit()))
    };
    error.lines().filter(|l| !l.trim().is_empty() && !quoted(l)).map(str::trim).collect::<Vec<_>>().join(" ")
}

/// What's wrong with the network settings' file beside `path`, if it's there and won't load.
pub fn network_trouble(path: &Path) -> Option<String> {
    match what_it_says(&network_path(path)) {
        Ok(text) => toml::from_str::<Network>(&text?).err().map(|e| e.to_string()),
        Err(e) => Some(e),
    }
}

/// Writes `network` to its own file, only what isn't the default: unless that's what's there already, or there's nothing to say
/// and no file yet.
pub fn save_network(path: &Path, network: &Network) -> Result<(), String> {
    let file = network_path(path);
    // What stands in for a file that won't load is never written over it: that's somebody's to fix.
    if network.proxy == NETWORK_UNREAD {
        return Ok(());
    }
    let was = what_it_says(&file)?;
    if was.as_deref().and_then(|t| toml::from_str::<Network>(t).ok()).as_ref() == Some(network) || (was.is_none() && *network == Network::default()) {
        return Ok(());
    }
    let mut mine = toml::Table::try_from(network).map_err(|e| e.to_string())?;
    let usual = toml::Table::try_from(Network::default()).map_err(|e| e.to_string())?;
    mine.retain(|key, value| usual.get(key) != Some(value));
    let text = format!("{NETWORK_HEADER}{}", toml::to_string(&mine).map_err(|e| e.to_string())?);
    write_whole(&file, text)
}

fn is_history(s: &Style) -> bool {
    *s == Style::History
}

fn default_interval() -> u64 {
    1000
}

fn default_height() -> String {
    "tall".into()
}

fn default_bar_height() -> String {
    "full".into()
}

fn default_theme() -> String {
    "auto".into()
}

/// THC's weather's usual units: "auto", as Windows' region measures.
fn default_thc_units() -> String {
    THC_UNITS[0].into()
}

/// The Media Pimper's usual signal: the older tuner's. It was the subtle one once, which wasn't written out as the usual:
/// whoever had picked it has the older tuner's now, as if they'd never picked.
pub const USUAL_PIMPER_SIGNAL: &str = "old_tuner";

fn default_pimper_signal() -> String {
    USUAL_PIMPER_SIGNAL.into()
}

fn is_usual_signal(s: &str) -> bool {
    s == USUAL_PIMPER_SIGNAL
}

fn is_false(b: &bool) -> bool {
    !*b
}

fn is_auto(s: &str) -> bool {
    s == "auto"
}

fn default_channel() -> String {
    "stable".into()
}

fn is_stable(s: &str) -> bool {
    s == "stable"
}

fn yes() -> bool {
    true
}

fn is_true(b: &bool) -> bool {
    *b
}

fn intro_from() -> u32 {
    crate::tv::INTRO_FROM
}

fn is_intro_from(channel: &u32) -> bool {
    *channel == crate::tv::INTRO_FROM
}

fn intro_to() -> u32 {
    crate::tv::INTRO_TO
}

fn is_intro_to(channel: &u32) -> bool {
    *channel == crate::tv::INTRO_TO
}

impl Config {
    /// Whether a version that's approved for it may install itself: only where checks by themselves are on too. Somebody who turned those
    /// off and asks for one check gets an installer to click.
    pub fn installs_updates(&self) -> bool {
        self.update_check == Some(true) && self.update_itself
    }

    /// Software update's channel is the newest release, not the stable tag.
    pub fn latest_channel(&self) -> bool {
        self.update_channel == "latest"
    }

    /// The toasts' settings while they're on: a `[toasts]` there, and not `enabled = false`.
    pub fn toasts(&self) -> Option<&Toasts> {
        self.toasts.as_ref().filter(|t| t.enabled)
    }

    /// The Hot Mic's settings while it's on: a `[hotmic]` there, and not `enabled = false`.
    pub fn hotmic(&self) -> Option<&Hotmic> {
        self.hotmic.as_ref().filter(|h| h.enabled)
    }
}

/// Sets the top-level `key = value` (TOML) in the file at `path`, keeping everything else in it as it is, comments
/// too: an existing line `key = ...` before the first table is replaced, else the line goes first. The result must
/// load, or the file is left alone; it is written via a temporary file.
pub fn set_top_level(path: &Path, key: &str, value: &str) -> Result<(), String> {
    let _writing = WriteLock::take();
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if let Some(version) = newer_in(&text) {
        return Err(newer_says(path, version));
    }
    let line = format!("{key} = {value}");
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    let tables = lines.iter().position(|l| l.trim_start().starts_with('[')).unwrap_or(lines.len());
    let existing = lines[..tables].iter().position(|l| l.split('=').next().is_some_and(|k| k.trim() == key));
    // A new one goes with the others, under the header and before the first table.
    let after = lines[..tables].iter().rposition(|l| !l.trim().is_empty() && !l.trim_start().starts_with('#')).map_or(0, |i| i + 1);
    match existing {
        Some(i) => lines[i] = line,
        None => lines.insert(after, line),
    }
    let new = lines.join("\n") + "\n";
    strictly(&new, key).map_err(|e| format!("setting {key}: {e}"))?;
    write_whole(path, new)
}

/// Sets `key = value` (TOML) in the table `[table]` of the file at `path`, keeping the rest as `set_top_level` does:
/// an existing line `key = ...` in the table is replaced, else the line goes right under its header. In a file of
/// changes, a table that isn't there yet comes at the end (it means the defaults, not "off", as in a file holding every
/// setting: there the table must be there). And the result must load, or the file is left alone.
pub fn set_in_table(path: &Path, table: &str, key: &str, value: &str) -> Result<(), String> {
    let _writing = WriteLock::take();
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if let Some(version) = newer_in(&text) {
        return Err(newer_says(path, version));
    }
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    let header = format!("[{table}]");
    let found = lines.iter().position(|l| l.split('#').next().is_some_and(|h| h.trim() == header));
    let layered = lines.iter().any(|l| l.split('=').next().is_some_and(|k| k.trim() == LAYERED));
    let start = match found {
        Some(start) => start,
        None if layered => {
            lines.extend([String::new(), header.clone()]);
            lines.len() - 1
        }
        None => return Err(format!("no {header} in {}", path.display())),
    };
    let end = lines[start + 1..].iter().position(|l| l.trim_start().starts_with('[')).map_or(lines.len(), |i| start + 1 + i);
    let line = format!("{key} = {value}");
    match lines[start + 1..end].iter().position(|l| l.split('=').next().is_some_and(|k| k.trim() == key)) {
        Some(i) => lines[start + 1 + i] = line,
        None => lines.insert(start + 1, line),
    }
    let new = lines.join("\n") + "\n";
    strictly(&new, &format!("{table}.{key}")).map_err(|e| format!("setting {table}.{key}: {e}"))?;
    write_whole(path, new)
}

pub fn load(path: &Path) -> Result<Config, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    parse_at(path, &text)
}

/// `text`, the settings file at `path`, with what's kept beside it.
pub fn parse_at(path: &Path, text: &str) -> Result<Config, String> {
    let mut config = parse(text).map_err(|e| format!("{}: {e}", path.display()))?;
    take_in_watchlist(path, &mut config);
    take_in_network(path, &mut config);
    Ok(config)
}

/// Where the last settings that loaded are kept, for when these don't.
fn last_good_path(path: &Path) -> PathBuf {
    path.with_extension("toml.last-good")
}

/// The settings at `path` have just loaded: keeps a copy, for the day they don't.
pub fn remember_good(path: &Path) {
    let keep = last_good_path(path);
    let Ok(text) = std::fs::read(path) else { return };
    if std::fs::read(&keep).ok().as_ref() != Some(&text) {
        let _ = write_whole(&keep, text);
    }
}

/// The last settings that loaded, if there are any.
pub fn last_good(path: &Path) -> Option<PathBuf> {
    Some(last_good_path(path)).filter(|p| p.is_file())
}

/// Puts the last settings that loaded back. What's there now stays beside them as `.toml.broken`, as it's someone's work. Written
/// whole, as a new file: a copy would keep the last good one's time, older than what it replaces, and a reload that goes by times
/// could miss it.
pub fn restore_last_good(path: &Path) -> Result<(), String> {
    let good = last_good(path).ok_or("there are no earlier settings to go back to")?;
    if path.is_file() {
        std::fs::copy(path, path.with_extension("toml.broken")).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    let text = std::fs::read(&good).map_err(|e| format!("{}: {e}", good.display()))?;
    write_whole(path, text)
}

/// What a reset keeps: the answers about updates, which are yours more than a setting is. The favorites and the network settings have
/// files of their own (`watchlist_path`, `network_path`), and the games and what the TVs were showing are kept elsewhere, so those
/// stay too.
const KEPT_BY_RESET: [&str; 3] = ["update_check", "update_itself", "update_channel"];

/// Every setting at `path` back to its default, but for `KEPT_BY_RESET`. What was there stays beside it as
/// `.toml.before-reset`, even if it didn't load.
pub fn reset(path: &Path) -> Result<(), String> {
    // As bytes: a file that isn't text is somebody's too.
    let was = match std::fs::read(path) {
        Ok(was) => was,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(e) => return Err(format!("{}: {e}", path.display())),
    };
    if !was.trim_ascii().is_empty() {
        let keep = path.with_extension("toml.before-reset");
        std::fs::write(&keep, &was).map_err(|e| format!("{}: {e}", keep.display()))?;
    }
    let was = String::from_utf8(was).unwrap_or_default();
    // Settings from before the favorites had their own file still hold them: reading them moves them there first.
    let _ = parse_at(path, &was);
    let old: toml::Table = toml::from_str(&was).unwrap_or_default();
    let kept: toml::Table = KEPT_BY_RESET.iter().filter_map(|key| Some((key.to_string(), old.get(*key)?.clone()))).collect();
    write_whole(path, file_text(&kept)?)
}

/// The favorites' own file, beside the settings: a line of it gone wrong can't stop the rest from loading.
pub fn watchlist_path(path: &Path) -> PathBuf {
    path.with_file_name("pms-twatch-watchlist.txt")
}

const WATCHLIST_HEADER: &str = "# Your Twatch TV favorites, best first: one channel per line. Names, @names and twitch.tv links all work.\n# Lines that start with # are left alone.\n";

/// What a watchlist says: the favorites, and the lines that can't be, with their numbers.
pub fn read_watchlist(text: &str) -> (Vec<String>, Vec<(usize, String)>) {
    let (mut good, mut bad) = (Vec::new(), Vec::new());
    for (i, raw) in text.lines().enumerate() {
        let line = raw.trim().trim_start_matches('\u{feff}');
        let line = line.split_once(" #").map_or(line, |(l, _)| l).trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (names, wrong) = crate::twatch::live::parse_list(line);
        good.extend(names);
        if !wrong.is_empty() {
            bad.push((i + 1, line.to_string()));
        }
    }
    let mut seen = Vec::new();
    good.retain(|h: &String| {
        let new = !seen.contains(h);
        seen.push(h.clone());
        new
    });
    (good, bad)
}

/// The lines of the watchlist beside `path` that can't be favorites.
pub fn watchlist_trouble(path: &Path) -> Vec<(usize, String)> {
    match what_it_says(&watchlist_path(path)) {
        Ok(text) => text.map_or(Vec::new(), |text| read_watchlist(&text).1),
        Err(e) => vec![(1, e)],
    }
}

/// Favorites come from their own file. One that isn't there yet is made from the ones the settings used to hold.
fn take_in_watchlist(path: &Path, config: &mut Config) {
    match what_it_says(&watchlist_path(path)) {
        Ok(Some(text)) => {
            let (favorites, _) = read_watchlist(&text);
            if config.twatch.is_some() || !favorites.is_empty() {
                config.twatch.get_or_insert_with(Default::default).favorites = favorites;
            }
        }
        Ok(None) => {
            if let Some(t) = config.twatch.as_ref().filter(|t| !t.favorites.is_empty()) {
                let _ = save_watchlist(path, &t.favorites);
            }
        }
        Err(e) => {
            crate::log(format!("{e}: no favorites until it reads, and it's left as it is"));
            config.favorites_unread = true;
        }
    }
}

/// Writes `favorites`, unless that's what's there already, with the comments at the top of what's there.
pub fn save_watchlist(path: &Path, favorites: &[String]) -> Result<(), String> {
    let file = watchlist_path(path);
    let was = what_it_says(&file)?;
    if was.as_deref().map_or(favorites.is_empty(), |text| read_watchlist(text).0 == crate::twatch::live::tidy(favorites)) {
        return Ok(());
    }
    let top: String = was.iter().flat_map(|t| t.lines()).take_while(|l| l.trim_start().starts_with('#')).map(|l| format!("{l}\n")).collect();
    let top = if top.is_empty() { WATCHLIST_HEADER.to_string() } else { top };
    let text = format!("{top}{}", favorites.iter().map(|f| format!("{f}\n")).collect::<String>());
    write_whole(&file, text)
}

/// `config` in a form to compare: the settings file, and the favorites and network settings, which aren't in it.
pub fn comparable(config: &Config) -> Result<String, String> {
    let favorites = config.twatch.as_ref().map_or(String::new(), |t| t.favorites.join("\n"));
    let network = config.network.as_ref().map_or(Ok(String::new()), toml::to_string).map_err(|e| e.to_string())?;
    Ok(format!("{}\n{favorites}\n{network}", to_toml(config)?))
}

/// A config from its text: what's in it, on top of the defaults if it's a file of changes. A setting that can't be used is left
/// out, and so goes back to its default, with what was wrong in `issues`: see `leniently`.
pub fn parse(text: &str) -> Result<Config, String> {
    let mut over: toml::Table = text.parse().map_err(|e: toml::de::Error| e.to_string())?;
    let layered = over.remove(LAYERED).is_some();
    if !layered && let Ok(config) = toml::from_str::<Config>(text) {
        let config = brought_up_to_date(config);
        if not_usable(&config).is_none() {
            return Ok(config);
        }
    }
    leniently(over, layered)
}

/// `text` as settings, with `setting` usable: what's written into a file has to be, as opposed to what's found there.
fn strictly(text: &str, setting: &str) -> Result<Config, String> {
    let config = parse(text)?;
    match config.issues.iter().find(|e| issue_setting(e) == setting) {
        Some(e) => Err(e.clone()),
        None => Ok(config),
    }
}

/// The most settings that can't be used that a file can have before it's just not a settings file.
const MOST_ISSUES: usize = 64;

/// Your settings, `over` the defaults if `layered`, leaving out each one that can't be used, which so goes back to its default,
/// and keeping what was wrong with it in `issues`. That's a setting nobody knows any more, or one misspelled; a value of the wrong
/// kind; or one that isn't among the choices, is out of range, or isn't a color. One of those, which an update can bring about as
/// easily as a slip, shouldn't cost all the rest. What's left out is taken from your settings, not from what they make with the
/// defaults, so a meter whose style can't be used keeps the one it comes with. Anything else wrong is still an error.
fn leniently(mut over: toml::Table, layered: bool) -> Result<Config, String> {
    let mut issues = Vec::new();
    loop {
        let table = if layered { crate::layers::merge(defaults(), &over) } else { over.clone() };
        let said = match toml::Value::Table(table).try_into::<Config>() {
            Ok(config) => {
                let config = brought_up_to_date(config);
                match not_usable(&config) {
                    None => return Ok(Config { issues, ..config }),
                    Some(said) => said,
                }
            }
            Err(e) => e.to_string(),
        };
        let gone = match (unknown_field(&said), bad_value(&said)) {
            (Some((path, key)), _) => remove_at(&mut over, &path, &key, None),
            (None, Some((path, key, value))) => remove_at(&mut over, &path, &key, Some(&value)),
            _ => false,
        };
        if !gone || issues.len() >= MOST_ISSUES {
            return Err(said);
        }
        issues.push(said);
    }
}

/// The table and key an "unknown field" error is about: `("network", "video")`, or `("", "theme_x")` at the top.
fn unknown_field(error: &str) -> Option<(String, String)> {
    let rest = &error[error.find("unknown field `")? + "unknown field `".len()..];
    let key = rest.split('`').next()?.to_string();
    let path = error.rsplit_once("\nin `").and_then(|(_, p)| p.split('`').next()).unwrap_or("").to_string();
    Some((path, key))
}

/// The table, key and value an error about a value is about: `("toasts", "duration_ms", "long")`, `("", "theme", "5")`.
fn bad_value(error: &str) -> Option<(String, String, String)> {
    let path = error.rsplit_once("\nin `").and_then(|(_, p)| p.split('`').next())?;
    let (table, key) = path.rsplit_once('.').unwrap_or(("", path));
    let first = error.lines().next().unwrap_or(error);
    let value = match first.split_once("string \"") {
        Some((_, rest)) => rest.split('"').next()?,
        None => first.split('`').nth(1)?,
    };
    Some((table.to_string(), key.to_string(), value.to_string()))
}

/// Whether `value` is what an error calls `said`: itself, written out, or in it, for a list.
fn says(value: &toml::Value, said: &str) -> bool {
    match value {
        toml::Value::String(s) => s == said,
        toml::Value::Array(items) => items.iter().any(|v| says(v, said)),
        toml::Value::Table(_) => false,
        other => other.to_string() == said,
    }
}

/// Takes `key` out of the table at `path` ("toasts", "meter[2]", or "meter": every one of them that has it), if it's there, and
/// only where it's `value`, if that's given.
fn remove_at(table: &mut toml::Table, path: &str, key: &str, value: Option<&str>) -> bool {
    let Some((part, rest)) = path.split_once('.').or(Some((path, ""))).filter(|(p, _)| !p.is_empty()) else {
        let here = table.get(key).is_some_and(|v| value.is_none_or(|said| says(v, said)));
        return here && table.remove(key).is_some();
    };
    let (name, index) = match part.split_once('[') {
        Some((name, i)) => (name, i.trim_end_matches(']').parse::<usize>().ok()),
        None => (part, None),
    };
    match (table.get_mut(name), index) {
        (Some(toml::Value::Table(t)), None) => remove_at(t, rest, key, value),
        (Some(toml::Value::Array(a)), Some(i)) => match a.get_mut(i) {
            Some(toml::Value::Table(t)) => remove_at(t, rest, key, value),
            _ => false,
        },
        // A list, with no saying which: out of each that has it.
        (Some(toml::Value::Array(a)), None) => a.iter_mut().filter_map(|v| if let toml::Value::Table(t) = v { Some(remove_at(t, rest, key, value)) } else { None }).fold(false, |any, r| any | r),
        _ => false,
    }
}

/// The setting an issue is about, as the settings window knows it: `toasts.position`, `tv_intro_from`, `meter.style`.
pub fn issue_setting(error: &str) -> String {
    let (path, key) = unknown_field(error).or_else(|| bad_value(error).map(|(path, key, _)| (path, key))).unwrap_or_default();
    if path.is_empty() { key } else { format!("{path}.{key}") }
}

/// The settings window's page (its tag) that setting `id` is on: `toasts.position` is on the notifications page, `tv_intro_from`
/// on the TV's.
pub fn settings_page(id: &str) -> &'static str {
    let (table, key) = id.split_once('.').unwrap_or(("", id));
    match (table, key) {
        // What makes way for something else, or saves power: the frame rates, and Twatch TV's pictures instead of video.
        ("twatch", "pictures" | "metered_pictures") | ("", "max_fps" | "battery_fps" | "rest_for_games" | "rest_when_covered") => "power",
        ("twatch", _) => "twatch",
        ("toasts", _) => "toasts",
        ("hotmic", _) => "hotmic",
        ("meter", _) => "meters",
        ("counters", _) => "counters",
        ("backdrop" | "start_glow" | "app_glow", _) => "look",
        ("network", _) => "network",
        // The PIMPBOX's own, and each game's; and where they were before 0.1.11.
        ("pimpbox", _) | ("", "pimpbox" | "console_autostart" | "console_video") => "pimpbox",
        ("poom" | "demos", _) | ("", "poom" | "console_demos" | "demos") => "poom",
        ("", k) if k.starts_with("tv_intro") => "tv",
        ("", "thc_units") => "thc",
        ("", "pimper_signal" | "cable_guy" | "captain_midnight" | "crab_gets_out" | "ph1_listens") => "tv",
        ("smart_o_matic", _) | ("", "smart_o_matic") => "tv",
        ("", "meter") => "meters",
        ("", "counters") => "counters",
        ("", "backdrop" | "start_glow" | "app_glow") => "look",
        ("", "twatch") => "twatch",
        ("sandbox", _) | ("", "sandbox") => "sandbox",
        ("efficiency", _) | ("", "efficiency") => "power",
        ("iss", _) | ("", "iss") => "iss",
        ("shop", _) | ("", "shop") => "tv",
        ("", "toasts") => "toasts",
        ("", "hotmic") => "hotmic",
        _ => "general",
    }
}

/// Whether an issue is a setting nobody knows, as opposed to a value that can't be used.
pub fn issue_is_unknown(error: &str) -> bool {
    unknown_field(error).is_some()
}

/// The choices some settings have.
const THEMES: [&str; 3] = ["auto", "dark", "light"];
const HEIGHTS: [&str; 3] = ["compact", "tall", "full"];
const UPDATE_CHANNELS: [&str; 2] = ["stable", "latest"];
/// The console's video modes, the usual one first: what pms-pimpbox knows them as.
pub const CONSOLE_VIDEO: [&str; 3] = ["480p", "720p", "1080i"];
const PICTURES: [&str; 4] = ["never", "initial", "low_memory", "always"];
const HIGHER_FAVORITE: [&str; 2] = ["switch", "stay"];
const MEDIA_CONTROLS: [&str; 3] = ["never", "unmuted", "playing"];
const CARD_POSITIONS: [&str; 4] = ["clock", "tray", "tv", "mic"];
const CARD_STYLES: [&str; 2] = ["standard", "pimped"];
const CONFIRMS: [&str; 3] = ["card", "window", "off"];
const SOURCES: [&str; 2] = ["windows", "database"];
const PTV_STYLES: [&str; 3] = ["space", "same", "pimped"];
const RINGS: [&str; 3] = ["some", "many", "off"];
const MIC_POSITIONS: [&str; 2] = ["tray", "start"];
/// THC's weather's units, the usual one first.
pub const THC_UNITS: [&str; 3] = ["auto", "imperial", "metric"];
/// The Media Pimper's signals (feed/analog.rs), the usual one first, in the order its View menu lists them.
pub const PIMPER_SIGNALS: [&str; 5] = ["subtle", "notch", "notch_comb", "old_tuner", "comb"];

/// Whether `s` is a color as the taskbar takes one: #RRGGBB, or #AARRGGBB.
fn is_color(s: &str) -> bool {
    let hex = s.strip_prefix('#').unwrap_or(s);
    matches!(hex.len(), 6 | 8) && hex.bytes().all(|b| b.is_ascii_hexdigit())
}

/// The first setting in `c` that's of the right kind but can't be used, as reading it would have said, had it known: one that isn't
/// among the choices, is out of range, or isn't a color.
/// What Twaterama's streams may be raised to at the least: sixty frames a second, as it always plays them (`[twatch]
/// twaterama_quality`).
pub const TWATERAMA_QUALITIES: [&str; 2] = ["1080p60", "720p60"];
/// The ways Twaterama shows the TVs that it may open as (`[twatch] twaterama_view`).
pub const TWATERAMA_VIEWS: [&str; 4] = ["row", "grid", "mosaic", "float"];

fn choice(path: &str, v: &str, ok: &[&str]) -> Option<String> {
    (!ok.contains(&v)).then(|| format!("unknown variant `{v}`, expected one of {}\nin `{path}`", ok.iter().map(|o| format!("`{o}`")).collect::<Vec<_>>().join(", ")))
}

fn range(path: &str, v: u32, lo: u32, hi: u32) -> Option<String> {
    (v < lo || v > hi).then(|| format!("out of range: `{v}`, expected {lo} to {hi}\nin `{path}`"))
}

/// The first of the speed demos' numbers that can't be used, in the table at `at` ("poom.archive", or "demos" before 0.1.11).
fn archive_unusable(at: &str, d: &Demos) -> Option<String> {
    [
        choice(&format!("{at}.when"), &d.when, &DEMOS_WHEN),
        range(&format!("{at}.every_hours"), d.every_hours, DEMOS_EVERY_HOURS.0, DEMOS_EVERY_HOURS.1),
        range(&format!("{at}.at_once"), d.at_once, DEMOS_AT_ONCE.0, DEMOS_AT_ONCE.1),
        range(&format!("{at}.gap_seconds"), d.gap_seconds, DEMOS_GAP_SECONDS.0, DEMOS_GAP_SECONDS.1),
        range(&format!("{at}.most"), d.most, DEMOS_MOST.0, DEMOS_MOST.1),
        range(&format!("{at}.list_days"), d.list_days, DEMOS_LIST_DAYS.0, DEMOS_LIST_DAYS.1),
        range(&format!("{at}.fired_at_least"), d.fired_at_least, 0, 1000),
    ]
    .into_iter()
    .flatten()
    .next()
}

fn not_usable(c: &Config) -> Option<String> {
    // Empty is no color, where a color is optional.
    fn color(path: &str, v: &str) -> Option<String> {
        (!v.is_empty() && !is_color(v)).then(|| format!("bad color `{v}`, expected #RRGGBB or #AARRGGBB\nin `{path}`"))
    }
    let channels: Vec<String> = crate::tv::CHANNELS.iter().map(u32::to_string).collect();
    let channels: Vec<&str> = channels.iter().map(String::as_str).collect();
    let mut found = vec![
        choice("theme", &c.theme, &THEMES),
        choice("language", &c.language, &std::iter::once(crate::lang::AUTO).chain(crate::lang::LANGUAGES.iter().map(|l| l.code)).collect::<Vec<_>>()),
        choice("meter_height", &c.meter_height, &HEIGHTS),
        choice("bar_height", &c.bar_height, &HEIGHTS),
        choice("update_channel", &c.update_channel, &UPDATE_CHANNELS),
        // From before 0.1.11: what's here still is one that couldn't be moved (brought_up_to_date).
        c.console_video.as_deref().and_then(|v| choice("console_video", v, &CONSOLE_VIDEO)),
        c.demos.as_ref().and_then(|d| archive_unusable("demos", d)),
        choice("thc_units", &c.thc_units, &THC_UNITS),
        choice("pimper_signal", &c.pimper_signal, &PIMPER_SIGNALS),
        choice("tv_intro_from", &c.tv_intro_from.to_string(), &channels),
        choice("tv_intro_to", &c.tv_intro_to.to_string(), &channels),
    ];
    if let Some(t) = &c.twatch {
        found.extend([
            choice("twatch.pictures", &t.pictures, &PICTURES),
            choice("twatch.top_quality", &t.top_quality, &crate::twatch::QUALITIES),
            choice("twatch.frame_rate", &t.frame_rate.to_string(), &crate::twatch::FRAME_RATES),
            choice("twatch.higher_favorite", &t.higher_favorite, &HIGHER_FAVORITE),
            choice("twatch.media_controls", &t.media_controls, &MEDIA_CONTROLS),
            range("twatch.more_sets", t.more_sets, 0, crate::twatch::MOST_MORE_SETS),
            range("twatch.check_seconds", t.check_seconds, crate::twatch::FASTEST_CHECK, 3600),
            range("twatch.check_extra_seconds", t.check_extra_seconds, 0, 3600),
            range("twatch.volume", t.volume, 0, 100),
            range("twatch.twaterama_most", t.twaterama_most, 1, crate::twatch::MOST_IN_TWATERAMA as u32),
            choice("twatch.twaterama_quality", &t.twaterama_quality, &TWATERAMA_QUALITIES),
            choice("twatch.twaterama_view", &t.twaterama_view, &TWATERAMA_VIEWS),
            (!t.twaterama_key.is_empty() && !crate::tray::keys_ok(&t.twaterama_key)).then(|| format!("not keys Windows can take from anywhere: `{}`, expected Ctrl, Alt, Shift or Win with a letter, a digit or F1 to F12, as `Ctrl+Alt+T`\nin `twatch.twaterama_key`", t.twaterama_key)),
        ]);
    }
    if let Some(e) = &c.efficiency {
        found.push(choice("efficiency.pimpbox", &e.pimpbox, &PIMPBOX_EFFICIENT));
    }
    if let Some(i) = &c.iss {
        found.push(choice("iss.bumps", &i.bumps, &crate::iss::BUMPS));
        found.extend(i.bought.iter().map(|b| choice("iss.bought", b, &crate::shop::Thing::ALL.map(crate::shop::Thing::name))));
    }
    if let Some(s) = &c.shop {
        found.extend(s.bought.iter().map(|b| choice("shop.bought", b, &crate::shop::settings())));
    }
    if let Some(p) = &c.pimpbox {
        found.push(choice("pimpbox.video", &p.video, &CONSOLE_VIDEO));
        // A game nobody knows (one a newer PimpMyShell has, or a slip) takes the list back to every game, and is said.
        found.extend(p.attract_games.iter().map(|g| choice("pimpbox.attract_games", g, &PIMPBOX_GAMES)));
        let (least, most) = ATTRACT_ROUND;
        found.extend([range("pimpbox.attract_round.poom", p.attract_round.poom, least, most), range("pimpbox.attract_round.rock", p.attract_round.rock, least, most)]);
    }
    if let Some(s) = &c.smart_o_matic {
        found.push(range("smart_o_matic.extra_percent", s.extra_percent, SMART_EXTRA_PERCENT.0, SMART_EXTRA_PERCENT.1));
        // Each channel's seconds: a channel there isn't is left out, as a setting nobody knows is; a time out of range goes back
        // to that channel's usual.
        for (channel, seconds) in &s.seconds {
            found.push(if channels.contains(&channel.as_str()) {
                range(&format!("smart_o_matic.seconds.{channel}"), *seconds, SMART_SECONDS.0, SMART_SECONDS.1)
            } else {
                Some(format!("unknown field `{channel}`, expected a channel: {}\nin `smart_o_matic.seconds`", channels.join(", ")))
            });
        }
    }
    if let Some(p) = &c.poom {
        found.push(archive_unusable("poom.archive", &p.archive));
    }
    if let Some(t) = &c.toasts {
        found.extend([choice("toasts.position", &t.position, &CARD_POSITIONS), choice("toasts.style", &t.style, &CARD_STYLES), choice("toasts.confirm_clicks", &t.confirm_clicks, &CONFIRMS), choice("toasts.source", &t.source, &SOURCES), choice("toasts.ptv_style", &t.ptv_style, &PTV_STYLES), choice("toasts.pimped_rings", &t.pimped_rings, &RINGS), range("toasts.ptv_went_ms", t.ptv_went_ms, PTV_MS.0, PTV_MS.1), range("toasts.ptv_flushed_ms", t.ptv_flushed_ms, PTV_MS.0, PTV_MS.1)]);
    }
    if let Some(h) = &c.hotmic {
        found.extend([color("hotmic.color", &h.color), choice("hotmic.position", &h.position, &MIC_POSITIONS)]);
    }
    if let Some(g) = &c.start_glow {
        found.push(color("start_glow.color", &g.color));
    }
    if let Some(b) = &c.backdrop {
        found.extend([color("backdrop.tint", b.tint.as_deref().unwrap_or_default()), color("backdrop.gaps", b.gaps.as_deref().unwrap_or_default())]);
        if let Some(l) = &b.light {
            found.extend([color("backdrop.light.tint", l.tint.as_deref().unwrap_or_default()), color("backdrop.light.gaps", l.gaps.as_deref().unwrap_or_default())]);
        }
    }
    for m in &c.meters {
        found.push(color("meter.color", m.color.as_deref().unwrap_or_default()));
        found.extend(m.colors.iter().map(|v| color("meter.colors", v)));
        found.push(color("meter.slice_glow_color", m.slice_glow_color.as_deref().unwrap_or_default()));
    }
    found.into_iter().flatten().next()
}

/// What older files said in ways that have changed.
fn brought_up_to_date(mut config: Config) -> Config {
    if let Some(n) = &mut config.network {
        n.video = None;
    }
    if let Some(t) = &mut config.twatch
        && t.thumbnails.take() == Some(true)
    {
        t.pictures = "always".into();
    }
    if let Some(i) = &mut config.iss {
        i.every = None;
        // "hourly" (the homage on the hour alone) became "quarterly" (and the idents on the quarter hours) in 0.1.11.
        if i.bumps == "hourly" {
            i.bumps = "quarterly".into();
        }
    }
    (config.shuffle_seconds, config.shuffle_jitter) = (None, None);
    // Before 0.1.11 the console's settings were up top, named for the console, with POOM's speed demos', which were named for it too,
    // and their archive's numbers were in [demos]: [pimpbox] and [poom] have them now. One that can't be used stays where it was, for
    // not_usable to say so there, and so for the settings to show.
    if let Some(on) = config.console_autostart.take() {
        config.pimpbox.get_or_insert_with(Default::default).autostart = on;
    }
    if let Some(video) = config.console_video.take_if(|v| CONSOLE_VIDEO.contains(&v.as_str())) {
        config.pimpbox.get_or_insert_with(Default::default).video = video;
    }
    if let Some(on) = config.console_demos.take() {
        config.poom.get_or_insert_with(Default::default).demos = on;
    }
    if let Some(archive) = config.demos.take_if(|d| archive_unusable("demos", d).is_none()) {
        config.poom.get_or_insert_with(Default::default).archive = archive;
    }
    // A game said twice is gone through once, where it was first.
    if let Some(p) = &mut config.pimpbox {
        let mut seen = Vec::new();
        p.attract_games.retain(|g| {
            let first = !seen.contains(g);
            seen.push(g.clone());
            first
        });
    }
    // The console was on channel 6, before Number One came, on 37, and it went to 304.
    for channel in [&mut config.tv_intro_from, &mut config.tv_intro_to] {
        *channel = crate::tv::renumbered(*channel);
    }
    config
}

/// `config`'s every setting, as `to_toml` compares them: a counter spelled out with nothing but the usual sum is the
/// same as its bare path, however it was written. A Twatch TV's settings at their defaults aren't there, as with no
/// `[twatch]` at all: the shipped settings have none for them to be left out against, so written down, they'd stay as
/// they are when a default improves.
fn as_table(config: &Config) -> Result<toml::Table, String> {
    let mut plain = config.clone();
    for spec in plain.counters.values_mut() {
        if let CounterSpec::Full { path, agg: Agg::Sum, default: None } = spec {
            *spec = CounterSpec::Path(std::mem::take(path));
        }
    }
    let mut table = toml::Table::try_from(&plain).map_err(|e| e.to_string())?;
    // Twatch TV's table, the sandboxes', efficiency mode's, Number One's, the PIMPBOX's, POOM's and Smart-o-Matic's have a default for
    // every value: only what isn't that is yours.
    for (name, usual) in [
        ("twatch", toml::Table::try_from(Twatch::default())),
        ("sandbox", toml::Table::try_from(Sandboxes::default())),
        ("efficiency", toml::Table::try_from(Efficiency::default())),
        ("iss", toml::Table::try_from(Iss::default())),
        ("shop", toml::Table::try_from(Shop::default())),
        ("pimpbox", toml::Table::try_from(Pimpbox::default())),
        ("poom", toml::Table::try_from(Poom::default())),
        ("smart_o_matic", toml::Table::try_from(SmartOMatic::default())),
    ] {
        let usual = usual.map_err(|e| e.to_string())?;
        if let Some(toml::Value::Table(mine)) = table.get_mut(name) {
            leave_out_usual(mine, &usual);
            if mine.is_empty() {
                table.remove(name);
            }
        }
    }
    Ok(table)
}

/// Takes out of `mine` what's as `usual` has it, table within table (`[poom.archive]`): a table left with nothing goes too.
fn leave_out_usual(mine: &mut toml::Table, usual: &toml::Table) {
    mine.retain(|key, value| match (value, usual.get(key)) {
        (toml::Value::Table(inner), Some(toml::Value::Table(usual))) => {
            leave_out_usual(inner, usual);
            !inner.is_empty()
        }
        (value, usual) => usual != Some(&*value),
    });
}

/// The defaults, in the same form.
fn defaults() -> &'static toml::Table {
    static DEFAULTS: std::sync::OnceLock<toml::Table> = std::sync::OnceLock::new();
    DEFAULTS.get_or_init(|| {
        let example: Config = toml::from_str(EXAMPLE).expect("the bundled example parses");
        as_table(&example).expect("the bundled example has a table")
    })
}

fn file_text(over: &toml::Table) -> Result<String, String> {
    let body = toml::to_string_pretty(over).map_err(|e| e.to_string())?;
    Ok(if body.is_empty() { HEADER.to_string() } else { format!("{HEADER}\n{body}") })
}

/// A file holding every setting (from before 0.1.4) becomes one holding what its owner changed: what still matches a
/// past default goes, so that today's applies. Their file stays beside it as `.toml.full.bak`. Returns whether it did.
pub fn adopt_layers(path: &Path) -> Result<bool, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let table: toml::Table = text.parse().map_err(|e: toml::de::Error| format!("{}: {e}", path.display()))?;
    if table.contains_key(LAYERED) || text.trim().is_empty() {
        return Ok(false);
    }
    let full = as_table(&parse(&text)?)?;
    let past: Vec<toml::Table> = PAST_DEFAULTS.iter().filter_map(|t| parse(t).and_then(|c| as_table(&c)).ok()).collect();
    let adopted = crate::layers::adopt(defaults(), &full, &past);
    let backup = path.with_extension("toml.full.bak");
    if !backup.exists() {
        std::fs::write(&backup, &text).map_err(|e| format!("{}: {e}", backup.display()))?;
    }
    write_whole(path, file_text(&crate::layers::diff(defaults(), &adopted))?)?;
    Ok(true)
}

/// Write `config` to `path` (via a temporary file, so the daemon never reloads half a file): only what differs from
/// the defaults. Comments in the old file are not kept.
pub fn save(path: &Path, config: &Config) -> Result<(), String> {
    let text = to_toml(config)?;
    if let Some(version) = newer(path) {
        return Err(newer_says(path, version));
    }
    // First: the settings stop holding the favorites as soon as they're written, and they mustn't go missing.
    if let Some(t) = config.twatch.as_ref().filter(|_| !config.favorites_unread) {
        save_watchlist(path, &t.favorites)?;
    }
    if let Some(n) = &config.network {
        save_network(path, n)?;
    }
    write_whole(path, text)?;
    // The rest is saved; favorites that would go over ones nobody's read aren't, and that's said.
    match &config.twatch {
        Some(t) if config.favorites_unread && !t.favorites.is_empty() => Err(format!("{}: left as it is, as it couldn't be read", watchlist_path(path).display())),
        _ => Ok(()),
    }
}

/// Whether `config` is all defaults, but for what a new one's given (`begin`).
pub fn untouched(config: &Config) -> bool {
    to_toml(&Config { update_itself: false, ..config.clone() }).is_ok_and(|text| text == HEADER)
}

/// The file for `config`: what differs from the defaults, and nothing else.
pub fn to_toml(config: &Config) -> Result<String, String> {
    file_text(&crate::layers::diff(defaults(), &as_table(config)?))
}

#[derive(Deserialize, Serialize, Clone, PartialEq)]
#[serde(untagged)]
pub enum CounterSpec {
    Path(String),
    Full {
        path: String,
        #[serde(default)]
        agg: Agg,
        /// Used when the counter can't be read (e.g. no pagefile -> no Paging File instances).
        default: Option<f64>,
    },
}

#[derive(Deserialize, Serialize, Default, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Agg {
    #[default]
    Sum,
    Max,
    Min,
    Avg,
    /// GPU engines, the Task Manager way: sum over processes per engine, then the busiest engine.
    Engine,
}

#[derive(Deserialize, Serialize, Clone, Copy, Default, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Style {
    #[default]
    History,
    Bar,
    Pie,
    Cores,
    /// A bar per GPU engine, shown only once it has done some work.
    Engines,
    /// A vertical bar per expression (e.g. NET up and down).
    Bars,
    /// A pair of bars (write, read) per physical disk: the one Windows is on always, first; the others while busy.
    Disks,
    /// A pair of bars (up, down) per network interface: the one the internet route takes always, first; the others
    /// while busy.
    Nics,
    /// A live picture, drawn by another program (pms-screen): the screen named by the meter's label.
    Screen,
}

#[derive(Deserialize, Serialize, Clone, PartialEq)]
#[serde(untagged)]
pub enum Exprs {
    One(String),
    Many(Vec<String>),
}

impl Exprs {
    pub fn list(&self) -> Vec<String> {
        match self {
            Exprs::One(e) => vec![e.clone()],
            Exprs::Many(v) => v.clone(),
        }
    }
}

#[derive(Deserialize, Serialize, Clone, PartialEq)]
#[serde(untagged)]
pub enum Max {
    Number(f64),
    Expr(String),
}

/// A meter's `show_when`: it appears once `expr` reaches `at`, and leaves once `expr` is back under `until`
/// (default: `at`), so that a level hovering at `at` doesn't make it blink. E.g. the pagefile, only once RAM runs
/// short: `{ expr = "1 - mem_avail / ram_total", at = 0.85, until = 0.8 }`.
#[derive(Deserialize, Serialize, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ShowWhen {
    pub expr: String,
    pub at: f64,
    pub until: Option<f64>,
}

impl MeterSpec {
    /// Whether its label is on its side: as `sideways` says, or by default for disks and network interfaces.
    pub fn label_sideways(&self) -> bool {
        self.sideways.unwrap_or(matches!(self.style, Style::Disks | Style::Nics))
    }
}

#[derive(Deserialize, Serialize, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct MeterSpec {
    pub label: String,
    #[serde(default, skip_serializing_if = "is_history")]
    pub style: Style,
    /// One expression, or (pie, bars) one per slice or bar. Unused by cores, engines, disks and nics.
    pub expr: Option<Exprs>,
    pub color: Option<String>,
    /// Pie slices; bars: one per bar; cores: [user, kernel]; disks: [write, read]; nics: [up, down]. Others: the
    /// first stands in for `color`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub colors: Vec<String>,
    /// Full scale: a number or an expression (`"vram_total"`). Omitted: history, bar, bars,
    /// disks and nics auto-scale to recent values; a pie divides its slices by their sum.
    pub max: Option<Max>,
    /// This meter's own sample interval; default: the top-level `interval_ms`.
    pub interval_ms: Option<u64>,
    /// Meters in different groups get a separator between them.
    pub group: Option<String>,
    /// Show the value text (bar, pie, cores, engines, bars, disks, nics; history always shows it). Default true.
    pub value: Option<bool>,
    /// Hover tooltip. Default true.
    pub tooltip: Option<bool>,
    /// cores / engines / bars / disks / nics: bar width in DIPs (before any squeezing).
    pub bar_width: Option<f64>,
    /// Only show the meter while its value is at or above this (number or expression).
    pub show_above: Option<Max>,
    /// Only show the meter while something else says it matters (see ShowWhen).
    pub show_when: Option<ShowWhen>,
    /// Pie / bars: a name per slice or bar, for the tooltip ("in use", "standby", ...); disks / nics: each device's
    /// two bars (default write/read, up/down).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub names: Vec<String>,
    /// Pie: label inside the pie: "always", "auto" (only when space is short) or "never" (default).
    pub label_inside: Option<String>,
    /// Screen: which set it is: "tv" (default, 4:3) or "twatch" (16:9).
    pub set: Option<String>,
    /// Engines: label each GPU by its maker (see `vendor_label`) in place of the caption, and light its bars
    /// in the maker's colors with a glow of them around (default true).
    pub vendors: Option<bool>,
    /// false: no label beside the meter (it stays in the tooltip).
    pub caption: Option<bool>,
    /// true: the label on its side, reading down, so that it takes little room across; a device's or GPU's label too. Unset:
    /// on for disks and nics, off for the rest.
    pub sideways: Option<bool>,
    /// true: right against the meter before it, no separator or spacing between (whatever the groups).
    pub snug: Option<bool>,
    /// Engines: "short" (default: NV, RAD; the rest as tickers) or "ticker" (NVDA, AMD, INTC, QCOM, MSFT).
    pub vendor_label: Option<String>,
    /// Cores / engines: how the bars glow. "level" (default): by how busy they are now. "heat": each bar heats up as
    /// it works (to full in ~8 s at 100%) and cools when it stops (~30 s): the hotter, the wider and brighter its
    /// glow, and the brighter its fill; a CPU thread's kernel part glows in kernel's color. "off".
    pub glow: Option<String>,
    /// Cores: where each thread's kernel time sits in its bar: "bottom" (default; user time stacked above it) or
    /// "top" (above user time).
    pub kernel: Option<String>,
    /// One of this meter for every graphics adapter with at least `min_memory_mb` of dedicated memory (default 1024),
    /// each reading that adapter's dedicated memory against its size, in its maker's color (if known): `expr`, `max` and `color` are
    /// filled in. Software adapters only with software_gpus.
    pub per_gpu: Option<bool>,
    /// per_gpu: an adapter needs this much dedicated memory (MB) for a meter of its own (default 1024). Graphics
    /// built into the CPU borrow RAM, and often report a small reserved slice as dedicated: it would sit near full.
    pub min_memory_mb: Option<u64>,
    /// Pie: the fill (of the first slice, e.g. RAM's "in use") past which the resource is under pressure; the rim's
    /// glow swells from there (default 0.8). Below a third full there is no glow; it fades in by two thirds.
    pub pressure: Option<f64>,
    /// Pie: a slice that glows, by its name in `names`. The glow follows the slice as it grows and shrinks.
    pub slice_glow: Option<String>,
    /// ... how far the slice can stand out past the pie's edge, in DIPs (default 2.5). It's the pie's own size at rest, and stands
    /// out only while its amount is changing, the more the faster; its share stays true.
    pub slice_glow_extend: Option<f64>,
    /// ... how far the glow reaches, in DIPs (default 4), and how strong it is, 0 to 1 (default 1).
    pub slice_glow_radius: Option<f64>,
    pub slice_glow_strength: Option<f64>,
    /// ... its color (default: the slice's), and how long a slow pulse takes, in milliseconds (default 0: it holds steady).
    pub slice_glow_color: Option<String>,
    pub slice_glow_pulse_ms: Option<u64>,
    /// History: "log" (default: recent samples full width, older ones ever more compressed) or
    /// "linear" (one sample per bar).
    pub time_axis: Option<String>,
    /// History: how far back the graph reaches, in seconds (default 300).
    pub history_seconds: Option<u64>,
    /// Engines, disks, nics: how long an idle GPU (or engine, with engines_fall_off), disk or network interface stays
    /// before its bars fall off (default 15; 0 = for good).
    #[serde(alias = "engine_hold_seconds")]
    pub hold_seconds: Option<u64>,
    /// Engines: idle engines fall off too, each on its own, not just whole GPUs.
    pub engines_fall_off: Option<bool>,
    /// "%", "bytes", "bytes/s", "bits/s", or any suffix to print after the number.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub unit: String,
    pub decimals: Option<usize>,
}

#[derive(Deserialize, Serialize, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Backdrop {
    /// The dark look: the tint over the blurred desktop, alpha its opacity (default #7F060606)...
    pub tint: Option<String>,
    /// ... grain opacity 0..1 (default 0.01) ...
    pub grain: Option<f32>,
    /// ... and paint for the free space between buttons.
    pub gaps: Option<String>,
    /// The look while Windows is in light mode. Without it: tint #C8F3F3F3 with the grain and gaps above; with it,
    /// its unset keys are tint #C8F3F3F3, grain 0.01, no gaps.
    pub light: Option<Look>,
}

#[derive(Deserialize, Serialize, Clone, PartialEq, Default)]
#[serde(deny_unknown_fields)]
pub struct Look {
    pub tint: Option<String>,
    pub grain: Option<f32>,
    pub gaps: Option<String>,
}

#[derive(Deserialize, Serialize, Clone, PartialEq)]
#[serde(deny_unknown_fields, default)]
pub struct Hotmic {
    /// false: off, as if there were no `[hotmic]`, with its settings kept for when it's on again.
    #[serde(skip_serializing_if = "is_true")]
    pub enabled: bool,
    pub color: String,
    /// One breath, low -> high -> low. 0 = steady at `high`.
    pub period_ms: u32,
    pub low: f32,
    pub high: f32,
    /// How long the whole taskbar shows the warning before it settles around the label.
    pub broad_ms: u32,
    /// Apps to ignore, matched case-insensitively against the consent-store key, e.g.
    /// "obs64.exe" or "Microsoft.WindowsSoundRecorder".
    pub ignore: Vec<String>,
    /// Where the label naming the apps goes along the strip: "tray", after the meters, beside the system tray (default), or
    /// "start", before them.
    pub position: String,
}

impl Default for Hotmic {
    fn default() -> Self {
        Hotmic { enabled: true, color: "#E53935".into(), period_ms: 1600, low: 0.25, high: 0.7, broad_ms: 5000, ignore: Vec::new(), position: "tray".into() }
    }
}

impl Config {
    /// Where the microphone label goes along the strip: "tray" or "start".
    pub fn mic_position(&self) -> &str {
        self.hotmic.as_ref().map_or("tray", |h| h.position.as_str())
    }
}

/// Which of PimpMyShell's processes ask Windows for efficiency mode (EcoQoS, pms::efficiency): the slowest clock speed that will
/// do, and on a processor that has them, the efficient cores. Each is on unless you say; off, Windows decides, as for any
/// program.
#[derive(Deserialize, Serialize, Clone, PartialEq, Debug)]
#[serde(deny_unknown_fields, default)]
pub struct Efficiency {
    /// The daemon, pmsd.exe: the meters, the TVs, the cards and the Hot Mic alert.
    pub daemon: bool,
    /// Twatch TV's players, pms-twatch.exe.
    pub twatch: bool,
    /// What works out of sight for a moment at a time: pms-fetch.exe (pictures, playlists, updates, demos), Streamlink, and
    /// the checks made of the PIMPBOX's games and demos.
    pub helpers: bool,
    /// The PIMPBOX and its game: "closed" (while its window on your desktop is closed, the default), "always" or "never".
    pub pimpbox: String,
}

/// When the PIMPBOX is in efficiency mode.
pub const PIMPBOX_EFFICIENT: [&str; 3] = ["closed", "always", "never"];

impl Default for Efficiency {
    fn default() -> Efficiency {
        Efficiency { daemon: true, twatch: true, helpers: true, pimpbox: "closed".into() }
    }
}

/// Which helpers run sandboxed: each in an AppContainer of its own (pms::sandbox), where it can reach none of your files and
/// nothing on the network but what it's let have. Each is on unless you say.
#[derive(Deserialize, Serialize, Clone, PartialEq, Debug)]
#[serde(deny_unknown_fields, default)]
pub struct Sandboxes {
    /// Twatch TV's player, pms-twatch.exe.
    pub twatch: bool,
    /// Streamlink.
    pub streamlink: bool,
    /// The game in the PIMPBOX (POOM).
    pub poom: bool,
    /// pms-fetch.exe: Twitch's pictures, and the stream's first playlist.
    pub fetch: bool,
    /// ROCK, the other game in the PIMPBOX (pms-rock.exe).
    pub rock: bool,
    /// NOVIDEO's ray tracer (pms-novideo.exe).
    pub novideo: bool,
    /// The TVs' studio (pms-studio.exe).
    pub studio: bool,
    /// Twaterama (pms-twaterama.exe).
    pub twaterama: bool,
    /// Channel 1's listener (pms-ears.exe).
    pub ears: bool,
}

impl Default for Sandboxes {
    fn default() -> Sandboxes {
        Sandboxes { twatch: true, streamlink: true, poom: true, fetch: true, rock: true, novideo: true, studio: true, twaterama: true, ears: true }
    }
}

impl Sandboxes {
    /// Whether `helper` runs sandboxed.
    pub fn on(&self, helper: crate::sandbox::Helper) -> bool {
        use crate::sandbox::Helper;
        match helper {
            Helper::Twatch => self.twatch,
            Helper::Streamlink => self.streamlink,
            Helper::Poom => self.poom,
            Helper::Fetch => self.fetch,
            Helper::Rock => self.rock,
            Helper::Novideo => self.novideo,
            Helper::Studio => self.studio,
            Helper::Twaterama => self.twaterama,
            Helper::Ears => self.ears,
        }
    }
}

/// The PIMPBOX, the console on TV channel 304: what's the console's own, whatever game's in it. Each game's own is in a table of
/// its own (`[poom]`; ROCK has none yet), and the games' sandboxes are in `[sandbox]`, the console's efficiency mode in `[efficiency]`.
#[derive(Deserialize, Serialize, Clone, PartialEq, Debug)]
#[serde(deny_unknown_fields, default)]
pub struct Pimpbox {
    /// A TV landing on the console's channel switches the console on, instead of showing no signal. On unless you say otherwise.
    pub autostart: bool,
    /// How big a picture the console puts out, which is what its window shows: "480p" (640 by 480, the usual), "720p" or "1080i"
    /// (`CONSOLE_VIDEO`). A console that's on is told, and changes as it is.
    pub video: String,
    /// ATTRACT (the console going round its games by itself while nobody's playing) is on when PimpMyShell starts. On unless you
    /// say otherwise.
    pub attract: bool,
    /// The games ATTRACT goes round, in this order, by their ids (`PIMPBOX_GAMES`): every one, in the console's order, unless you
    /// say. One taken out is passed by; one that isn't there (ROCK, before it's downloaded) is too.
    pub attract_games: Vec<String>,
    /// What a round of ATTRACT is, game by game: how many of POOM's demos, and of ROCK's races, it shows before the next game.
    pub attract_round: AttractRound,
}

/// The PIMPBOX's games, by the ids the settings know them by, in the console's order (cartridges::list): POOM's (Doom's games,
/// whichever WADs are there), then ROCK. A game to come is one more here.
pub const PIMPBOX_GAMES: [&str; 2] = ["poom", "rock"];

impl Default for Pimpbox {
    fn default() -> Pimpbox {
        Pimpbox { autostart: true, video: CONSOLE_VIDEO[0].into(), attract: true, attract_games: PIMPBOX_GAMES.iter().map(|g| g.to_string()).collect(), attract_round: AttractRound::default() }
    }
}

impl Pimpbox {
    /// Whether ATTRACT goes to the game `id` ("poom", "rock").
    pub fn attracts(&self, id: &str) -> bool {
        self.attract_games.iter().any(|g| g == id)
    }
}

/// A round of ATTRACT, game by game: how many of what each game shows by itself (POOM's demos, speed demos or the game's own; ROCK's
/// self-running races) ATTRACT shows of it before the next game goes in. `ATTRACT_ROUND` each.
#[derive(Deserialize, Serialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(deny_unknown_fields, default)]
pub struct AttractRound {
    /// POOM's demos.
    pub poom: u32,
    /// ROCK's races.
    pub rock: u32,
}

impl Default for AttractRound {
    fn default() -> AttractRound {
        // Two demos and two races: a few minutes of ROCK, and less of POOM than its whole title loop.
        AttractRound { poom: 2, rock: 2 }
    }
}

impl AttractRound {
    /// How many of the game `id`'s ("poom", "rock") are a round of it: 1 of a game it doesn't know.
    pub fn of(&self, id: &str) -> u32 {
        match id {
            "poom" => self.poom,
            "rock" => self.rock,
            _ => 1,
        }
        .max(1)
    }
}

/// How few and how many of a game's demos or races a round of ATTRACT may be.
pub const ATTRACT_ROUND: (u32, u32) = (1, 20);

/// Smart-o-Matic, a TV left to wander its channels (tv.rs): how long it stays on each, and a random while more, and whether on the
/// PIMPBOX's channel it waits for the end of the race or demo on the screen.
#[derive(Deserialize, Serialize, Clone, PartialEq, Debug)]
#[serde(deny_unknown_fields, default)]
pub struct SmartOMatic {
    /// On the PIMPBOX's channel, once it's stayed its time, it stays on until the ROCK race or POOM demo on the screen is over, so
    /// that it never cuts away in the middle of one: a few minutes more at the most (tv.rs's `WAIT_AT_MOST`), for a game that's
    /// stuck. On unless you say otherwise.
    pub wait_for_the_end: bool,
    /// How long it stays on each channel, in seconds (`SMART_SECONDS`), by the channel's number: `{ 2 = 2, 304 = 67 }`. One that
    /// isn't said here stays as long as it usually does (tv.rs's `DWELL`).
    pub seconds: BTreeMap<String, u32>,
    /// And a random while longer each time it lands, up to this much of that again, in percent (`SMART_EXTRA_PERCENT`): 50, the
    /// usual, is up to half as long again; 0, never longer.
    pub extra_percent: u32,
}

/// How short and how long a channel's stay may be, in seconds; and how much longer, at random, in percent.
pub const SMART_SECONDS: (u32, u32) = (1, 3600);
pub const SMART_EXTRA_PERCENT: (u32, u32) = (0, 200);

impl Default for SmartOMatic {
    fn default() -> SmartOMatic {
        SmartOMatic { wait_for_the_end: true, seconds: crate::tv::DWELL.iter().map(|(channel, s)| (channel.to_string(), *s)).collect(), extra_percent: 50 }
    }
}

impl SmartOMatic {
    /// How long it stays on `channel`, in seconds: as the settings say, or as usual.
    pub fn seconds_on(&self, channel: u32) -> u32 {
        let usual = || crate::tv::DWELL.iter().find(|(c, _)| *c == channel).map_or(30, |(_, s)| *s);
        self.seconds.get(&channel.to_string()).copied().filter(|s| (SMART_SECONDS.0..=SMART_SECONDS.1).contains(s)).unwrap_or_else(usual)
    }
}

/// POOM, the PIMPBOX's Doom: what's its own.
#[derive(Deserialize, Serialize, Clone, PartialEq, Debug)]
#[serde(deny_unknown_fields, default)]
pub struct Poom {
    /// Its title loop plays real speed demos from the Doom Speed Demo Archive (demos.rs), each checked here first, in place of the
    /// game's own. On unless you say otherwise; it goes online for them, as little and as seldom as `archive` says.
    pub demos: bool,
    /// How much the archive is asked of, and when: `[poom.archive]`.
    pub archive: Demos,
}

impl Default for Poom {
    fn default() -> Poom {
        Poom { demos: true, archive: Demos::default() }
    }
}

/// How much the Doom Speed Demo Archive is asked of, and when (demos.rs): it's somebody else's site, so not much, and not often.
#[derive(Deserialize, Serialize, Clone, PartialEq, Debug)]
#[serde(deny_unknown_fields, default)]
pub struct Demos {
    /// When demos are fetched and checked: "console" (only while the console's on, the usual: the archive's only asked where
    /// somebody might be watching), or "always" (while PimpMyShell runs).
    pub when: String,
    /// Hours from one go to the next, 3 to 168.
    pub every_hours: u32,
    /// How many demos are fetched and checked in a go, 1 to 20.
    pub at_once: u32,
    /// Seconds from one download to the next, 3 to 60.
    pub gap_seconds: u32,
    /// How many demos are fetched for a game in all, 1 to 200: once that many have been, no more are.
    pub most: u32,
    /// Days from asking the archive what it has to asking again, 7 to 90.
    pub list_days: u32,
    /// How many times the player has to fire a weapon in a demo for it to be shown, 0 to 1000: a run that never engages
    /// anything is a dull one to watch. 0, any that plays.
    pub fired_at_least: u32,
}

impl Default for Demos {
    fn default() -> Demos {
        // Four a day, sixty-nine in all: a little at a time, of somebody else's site.
        Demos { when: DEMOS_WHEN[0].into(), every_hours: 24, at_once: 4, gap_seconds: 5, most: 69, list_days: 7, fired_at_least: 10 }
    }
}

/// How little and how much each of the speed demos' numbers may be: for the settings windows, for what's read from the file
/// (anything outside goes back to the usual), and for demos.rs. Nobody's settings have the archive asked every hour, or for
/// fifty at a time a second apart.
pub const DEMOS_EVERY_HOURS: (u32, u32) = (3, 168);
pub const DEMOS_AT_ONCE: (u32, u32) = (1, 20);
pub const DEMOS_GAP_SECONDS: (u32, u32) = (3, 60);
pub const DEMOS_MOST: (u32, u32) = (1, 200);
pub const DEMOS_LIST_DAYS: (u32, u32) = (7, 90);

/// Channel 37, Number One: the ISS's urine tank, from NASA's telemetry.
#[derive(Deserialize, Serialize, Clone, PartialEq, Debug)]
#[serde(deny_unknown_fields, default)]
pub struct Iss {
    /// It goes online for the telemetry (Settings > Network says where), in the background, as often as the tank wants (iss/plan.rs):
    /// on unless you switch it off. Off, the channel says so.
    pub online: bool,
    /// How often it looked, from before that was the tank's to say. Read, and forgotten.
    #[serde(default, skip_serializing)]
    pub every: Option<String>,
    /// A notification when the station empties its urine tank, once Number One's switched on. On unless you say (the user's call).
    pub notify_flush: bool,
    /// A notification when somebody on the station's gone (the tank's risen), no more often than every quarter of an hour.
    /// On unless you say.
    pub notify_went: bool,
    /// A notification two minutes before the station goes over your house where you could see it: worked out here, from its orbit and
    /// the place THC's weather is for, so there's none without one. On unless you say.
    pub notify_pass: bool,
    /// Live all the time somebody's at the PC, not only for the last of a drain: a session held with the server, as pISSStream
    /// holds one, so that a rise or a flush is known the second it happens. Off unless you say: it's about 120 requests an
    /// hour, where a look every quarter of an hour is four.
    pub always_live: bool,
    /// PTV's bumps, shows and ads on the channel: "often" (the usual: the whole clock, something every five minutes or so, and an
    /// ident when you're back, a homage when the station flushes, and the showroom when it's first tuned to), "quarterly" (the
    /// homage on the hour and an ident on each quarter, nothing else) or "off".
    pub bumps: String,
    /// Global illumination in the skate park: its lights' and the Sun's and Earth's light bounced round it, worked out as they
    /// move. On unless you say; Number One's card has a key for it.
    #[serde(default = "yes")]
    pub gi: bool,
    /// What's been bought for the skate park on the shopping channel, channel 99 (shop/), and stands there: any of "tube_man",
    /// "hot_tub", "gold_crab", "flamingos", "duck", "safety_sign" and "lawn_chair". Nothing at first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bought: Vec<String>,
}

impl Default for Iss {
    fn default() -> Iss {
        Iss { online: true, every: None, notify_flush: true, notify_went: true, notify_pass: true, always_live: false, bumps: crate::iss::BUMPS[0].into(), gi: true, bought: Vec::new() }
    }
}

/// Channel 99, H$N, the shopping channel (shop/).
#[derive(Deserialize, Serialize, Clone, PartialEq, Debug, Default)]
#[serde(deny_unknown_fields, default)]
pub struct Shop {
    /// What's been bought there that isn't a setting of its own, or the skate park's (`iss.bought`): any of what `shop::settings` says.
    /// Nothing at first.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub bought: Vec<String>,
}

/// When demos are fetched and checked: the usual one first.
pub const DEMOS_WHEN: [&str; 2] = ["console", "always"];

impl Config {
    /// What the settings say about the PIMPBOX: theirs, or the defaults.
    pub fn pimpbox(&self) -> Pimpbox {
        self.pimpbox.clone().unwrap_or_default()
    }

    /// What the settings say about POOM: theirs, or the defaults.
    pub fn poom(&self) -> Poom {
        self.poom.clone().unwrap_or_default()
    }

    /// What the settings say about speed demos' traffic: theirs, or the defaults.
    pub fn demos(&self) -> Demos {
        self.poom().archive
    }

    /// What the settings say about Smart-o-Matic: theirs, or the defaults.
    pub fn smart_o_matic(&self) -> SmartOMatic {
        self.smart_o_matic.clone().unwrap_or_default()
    }

    /// Whether `helper` runs sandboxed: as the settings say, and where they say nothing, it does.
    pub fn sandboxed(&self, helper: crate::sandbox::Helper) -> bool {
        self.sandbox.as_ref().map_or_else(|| Sandboxes::default().on(helper), |s| s.on(helper))
    }
}

#[derive(Deserialize, Serialize, Clone, PartialEq)]
#[serde(deny_unknown_fields, default)]
pub struct Twatch {
    /// Twitch channels, best first: the best one that's live goes on. They live in `watchlist_path`: read here from a file from
    /// before that, and not written here again.
    #[serde(skip_serializing)]
    pub favorites: Vec<String>,
    /// How many more sets may come out while more favorites are live, up to 9, and go away afterwards.
    pub more_sets: u32,
    /// Whether they do (default true): false, none come, with `more_sets` kept for when they do again. The A beside the sets
    /// switches it.
    pub more_sets_on: bool,
    /// When a still picture now and then takes the place of live video: "never", "initial" (until a set is clicked), "low_memory"
    /// (default: while RAM or VRAM is short), or "always".
    pub pictures: String,
    /// What `pictures` used to be. Read, turned into that, and not written again.
    #[serde(skip_serializing)]
    pub thumbnails: Option<bool>,
    /// Say so when a favorite goes live.
    pub notify_live: bool,
    /// Fetch each favorite's own picture from Twitch, and show it beside their name: on the card that says they're live, in the
    /// remotes and in the settings (default true). False: none is fetched, and none shown (twatch/faces.rs).
    pub faces: bool,
    /// The most it plays: "1080p60", "720p60", "720p", "480p", "360p" or "160p" (default). It goes lower by itself when it has to;
    /// a stream with nothing that low plays the lowest it has.
    pub top_quality: String,
    /// At most how many frames a second each set shows: 0 (default) for every one the stream has, or 30 or 15. Each frame shown
    /// costs the CPU the same whatever the set's size, and those left out cost nothing.
    pub frame_rate: u32,
    /// What a set does when a favorite above the one it's showing goes live: "switch" to it (default), or "stay" until this one ends.
    pub higher_favorite: String,
    /// How often, in seconds, each favorite is looked at (default 600): in no order, spread out, whatever its place in the list.
    pub check_seconds: u32,
    /// At most how many seconds more each wait is, picked afresh each time (default 300).
    pub check_extra_seconds: u32,
    /// How loud every set is, 0 to 100 (default 100): what Windows' volume mixer would show for it.
    pub volume: u32,
    /// Pictures in place of video while Windows says the connection is metered (default true).
    pub metered_pictures: bool,
    /// When a set shows in Windows' media controls (the volume flyout, the lock screen, media keys): "never" (default), "unmuted"
    /// (while its sound is on) or "playing" (whenever it's playing video).
    pub media_controls: String,
    /// What streams go up to while Twaterama's open, as `top_quality` is written (default "720p60"); lower than that, they stay
    /// as that has them.
    pub twaterama_quality: String,
    /// The keys that open Twaterama from anywhere, and leave it: any of Ctrl, Alt, Shift and Win with a letter, a digit or F1 to F12
    /// ("Ctrl+Alt+T"), or "" for none, which it is at first: keys taken from anywhere are taken from every other program too.
    pub twaterama_key: String,
    /// How Twaterama shows the TVs as it opens: "row", "grid", "mosaic" (default) or "float". Tab switches while it's open, and the
    /// way it's left in is written back here, so that it opens that way the next time.
    pub twaterama_view: String,
    /// Twaterama plays every live favorite it can, those no set on the taskbar is showing too (default true). Its switch changes
    /// it while it's open, and that's written back here.
    pub twaterama_favorites: bool,
    /// The most TwaTVs Twaterama has at once, those on the taskbar among them, up to 32 (default).
    pub twaterama_most: u32,
}

impl Default for Twatch {
    fn default() -> Self {
        Twatch { favorites: Vec::new(), more_sets: 3, more_sets_on: true, pictures: "low_memory".into(), thumbnails: None, notify_live: true, faces: true, top_quality: crate::twatch::USUAL_QUALITY.into(), frame_rate: 0, higher_favorite: "switch".into(), check_seconds: crate::twatch::live::USUAL_CHECK, check_extra_seconds: crate::twatch::live::USUAL_CHECK_EXTRA, volume: 100, metered_pictures: true, media_controls: "never".into(), twaterama_quality: "720p60".into(), twaterama_key: String::new(), twaterama_view: "mosaic".into(), twaterama_favorites: true, twaterama_most: crate::twatch::MOST_IN_TWATERAMA as u32 }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields, default)]
pub struct Toasts {
    /// false: off, as if there were no `[toasts]`, with its settings kept for when they're on again (the
    /// reminder that notification access is off offers to turn them off so: notices.rs).
    #[serde(skip_serializing_if = "is_true")]
    pub enabled: bool,
    /// How long each toast stays in front (a card that comes forward again with more behind it: at most 4 s). One
    /// that asks for longer gets at least 25 s, and reminders, alarms and calls stay until they're answered. PTV's two
    /// cards have times of their own (`ptv_went_ms`, `ptv_flushed_ms`).
    pub duration_ms: u32,
    /// Apps that keep their native banners, matched case-insensitively against the app name or
    /// AUMID, e.g. "Teams" for incoming calls.
    pub ignore: Vec<String>,
    /// Where cards stop: left of the "tray" (the usual), the "clock" (over the tray), "tv" (the first screen) or "mic" (its label,
    /// while it shows).
    /// What isn't showing counts as the tray.
    #[serde(skip_serializing_if = "is_tray")]
    pub position: String,
    /// How cards look: "standard", or "pimped" (gold, with a sheen that sweeps across).
    #[serde(skip_serializing_if = "is_standard_card")]
    pub style: String,
    /// Before a notification opens something, show what it is and ask: "card", in the notification itself; "window", in
    /// a window of its own with room for all of it; "off". Answering *Shut up, computer* makes it "off".
    #[serde(skip_serializing_if = "is_card")]
    pub confirm_clicks: String,
    /// Where arriving notifications are found: "windows", by asking Windows' notification listener when its database says
    /// something changed; or "database", in that database alone, with nothing asked of Windows' notification service
    /// (which some PCs' takes badly). The database's layout is Windows' own, and an update can change it: then it's the
    /// listener again, whatever this says.
    #[serde(default = "default_source", skip_serializing_if = "is_windows")]
    pub source: String,
    /// How the cards of what PTV tells you look (Number One's news): "space", PTV's own (a window on space, with a sea in it
    /// that rises when somebody's gone and falls when the tank's flushed); "same", as `style` has the rest; or "pimped",
    /// gold, whatever the rest are.
    #[serde(default = "default_ptv_style", skip_serializing_if = "is_space")]
    pub ptv_style: String,
    /// The rings of light that go out from a pimped card's logo: "some" (fifteen a second or so, as chance has it), "many"
    /// (twice as many) or "off".
    #[serde(default = "default_rings", skip_serializing_if = "is_some_rings")]
    pub pimped_rings: String,
    /// How long PTV's card that says somebody's gone (the tank rose) stays in front, however it's drawn (one that comes
    /// forward again with more behind it: at most 4 s, as the rest).
    #[serde(default = "default_ptv_went_ms", skip_serializing_if = "is_ptv_went_ms")]
    pub ptv_went_ms: u32,
    /// And PTV's card that says the tank's been flushed, news of every few days: it keeps its whole time with more behind it.
    #[serde(default = "default_ptv_flushed_ms", skip_serializing_if = "is_ptv_flushed_ms")]
    pub ptv_flushed_ms: u32,
}

/// The shortest and longest `ptv_went_ms` and `ptv_flushed_ms` can be: a second, and five minutes.
pub const PTV_MS: (u32, u32) = (1000, 300_000);
/// `ptv_went_ms` unless the settings say: the toasts' own usual time.
pub const PTV_WENT_MS: u32 = 7000;
/// `ptv_flushed_ms` unless the settings say: twice Windows' long time.
pub const PTV_FLUSHED_MS: u32 = 50_000;

fn default_ptv_went_ms() -> u32 {
    PTV_WENT_MS
}

fn is_ptv_went_ms(ms: &u32) -> bool {
    *ms == PTV_WENT_MS
}

fn default_ptv_flushed_ms() -> u32 {
    PTV_FLUSHED_MS
}

fn is_ptv_flushed_ms(ms: &u32) -> bool {
    *ms == PTV_FLUSHED_MS
}

fn default_rings() -> String {
    "some".to_string()
}

fn is_some_rings(rings: &String) -> bool {
    rings == "some"
}

fn default_ptv_style() -> String {
    "space".to_string()
}

fn is_space(style: &String) -> bool {
    style == "space"
}

fn default_source() -> String {
    "windows".to_string()
}

fn is_windows(source: &String) -> bool {
    source == "windows"
}

fn is_card(how: &String) -> bool {
    how == "card"
}

fn is_tray(s: &str) -> bool {
    s == "tray"
}

fn default_position() -> String {
    "tray".to_string()
}

fn is_standard_card(style: &String) -> bool {
    style == "standard"
}

/// A glow behind the Start button: none at rest, `hover` (opacity) while the pointer is over it, `press` while it's
/// pressed, `open` while its menu is open (opened from the keyboard too); fading over `hover_ms`, or the quicker
/// `press_ms` into and out of a press; reaching `hover_radius`, or `press_radius` pressed (DIPs).
#[derive(Deserialize, Serialize, Clone, PartialEq)]
#[serde(deny_unknown_fields, default)]
pub struct StartGlow {
    pub color: String,
    pub hover: f32,
    pub press: f32,
    pub open: f32,
    pub hover_ms: u32,
    pub press_ms: u32,
    pub hover_radius: f32,
    pub press_radius: f32,
}

impl Default for StartGlow {
    fn default() -> Self {
        StartGlow { color: "#4CC2FF".into(), hover: 0.45, press: 0.9, open: 0.6, hover_ms: 220, press_ms: 70, hover_radius: 120.0, press_radius: 170.0 }
    }
}

impl StartGlow {
    pub fn command(&self) -> String {
        let s = self;
        format!("buttonglow start {} {} {} {} {} {} {} {}", s.color, s.hover, s.press, s.open, s.hover_ms, s.press_ms, s.hover_radius, s.press_radius)
    }
}

/// Glows behind the apps' taskbar buttons, each in its icon's most prominent color: as `[start_glow]`, without a
/// color or an open state of its own.
#[derive(Deserialize, Serialize, Clone, PartialEq)]
#[serde(deny_unknown_fields, default)]
pub struct AppGlow {
    pub hover: f32,
    pub press: f32,
    pub hover_ms: u32,
    pub press_ms: u32,
    pub hover_radius: f32,
    pub press_radius: f32,
}

impl Default for AppGlow {
    fn default() -> Self {
        AppGlow { hover: 0.4, press: 0.8, hover_ms: 220, press_ms: 70, hover_radius: 90.0, press_radius: 130.0 }
    }
}

impl AppGlow {
    pub fn command(&self) -> String {
        let s = self;
        format!("buttonglow apps {} {} {} {} {} {}", s.hover, s.press, s.hover_ms, s.press_ms, s.hover_radius, s.press_radius)
    }
}

impl Default for Toasts {
    fn default() -> Self {
        Toasts { enabled: true, duration_ms: 7000, ignore: Vec::new(), position: default_position(), style: "standard".into(), confirm_clicks: "card".into(), source: default_source(), ptv_style: default_ptv_style(), pimped_rings: default_rings(), ptv_went_ms: PTV_WENT_MS, ptv_flushed_ms: PTV_FLUSHED_MS }
    }
}

impl Toasts {
    pub fn pimped(&self) -> bool {
        self.style == "pimped"
    }

    /// How long PTV's card of `kind` stays in front (the real news, or its sample): None for a kind that isn't PTV's.
    pub fn ptv_ms(&self, kind: crate::notices::Sample) -> Option<u32> {
        use crate::notices::Sample;
        match kind {
            Sample::Went => Some(self.ptv_went_ms),
            // News of a day or so apart, like a flush, and it's to be read on the way to a window.
            Sample::Flushed | Sample::Over => Some(self.ptv_flushed_ms),
            Sample::Standard | Sample::Pimped => None,
        }
    }

    /// How many rings a pimped card's logo sends out, as the TAP's `rings=` has it: 0 none, 1 some, 2 many.
    pub fn rings(&self) -> u8 {
        match self.pimped_rings.as_str() {
            "off" => 0,
            "many" => 2,
            _ => 1,
        }
    }

    pub fn ignores(&self, app: &str, aumid: &str) -> bool {
        let (app, aumid) = (app.to_lowercase(), aumid.to_lowercase());
        self.ignore.iter().map(|i| i.to_lowercase()).any(|i| app.contains(&i) || aumid.contains(&i))
    }
}

impl Hotmic {
    pub fn command(&self) -> String {
        format!("alert broad {} {} {} {}", pms_tap::ipc::quote(&self.color), self.period_ms, self.low, self.high)
    }
}

impl Backdrop {
    pub fn commands(&self, light: bool) -> Vec<String> {
        std::iter::once("backdrop on".to_string()).chain(self.look(light)).collect()
    }

    /// Tint, grain and gaps for the dark or light look.
    pub fn look(&self, light: bool) -> Vec<String> {
        let q = pms_tap::ipc::quote;
        let (tint, grain, gaps) = match (light, &self.light) {
            (true, Some(l)) => (l.tint.clone().unwrap_or(LIGHT_TINT.into()), l.grain.unwrap_or(DEFAULT_GRAIN), l.gaps.clone()),
            (true, None) => (LIGHT_TINT.into(), self.grain.unwrap_or(DEFAULT_GRAIN), self.gaps.clone()),
            (false, _) => (self.tint.clone().unwrap_or(DARK_TINT.into()), self.grain.unwrap_or(DEFAULT_GRAIN), self.gaps.clone()),
        };
        let mut out = vec![format!("backdrop tint {}", q(&tint)), format!("backdrop grain {grain}")];
        out.push(match gaps {
            Some(g) => format!("backdrop gaps {}", q(&g)),
            None => "backdrop gaps off".into(),
        });
        out
    }
}

pub const DARK_TINT: &str = "#7F060606";
pub const DEFAULT_GRAIN: f32 = 0.01;
pub const LIGHT_TINT: &str = "#C8F3F3F3";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_ships_and_was_taken_off_goes_back_where_it_was() {
        let base = parse(EXAMPLE).unwrap();
        assert!(taken_off(&base).is_empty());
        let plain: Vec<String> = base.meters.iter().filter(|m| m.style != Style::Screen).map(|m| m.label.clone()).collect();
        for label in &plain {
            let mut config = base.clone();
            config.meters.retain(|m| m.label != *label);
            config.counters.clear();
            assert_eq!(taken_off(&config), std::slice::from_ref(label));
            assert!(put_back(&mut config, label).is_some() && config.meters == base.meters, "{label}");
            assert!(config.counters.iter().all(|(name, spec)| base.counters.get(name) == Some(spec)));
            crate::meters::Sampler::new(&Config { meters: config.meters.iter().filter(|m| m.label == *label).cloned().collect(), ..config.clone() }).unwrap_or_else(|e| panic!("{label}: {e}"));
            assert_eq!(put_back(&mut config, label), None, "it's there already");
        }
        // With nothing there at all, it's the first.
        let mut config = base.clone();
        config.meters.clear();
        assert_eq!((taken_off(&config), put_back(&mut config, "ram"), put_back(&mut config, "nonsense")), (plain, Some(0), None));
    }

    #[test]
    fn example_round_trips() {
        let example = include_str!("../../pms.example.toml");
        let config: Config = toml::from_str(example).unwrap();
        let written = to_toml(&config).unwrap();
        let again = parse(&written).unwrap_or_else(|e| panic!("{e}\n{written}"));
        assert_eq!(to_toml(&again).unwrap(), written);
        assert_eq!(again.meters.len(), config.meters.len());
        assert_eq!(again.counters.len(), config.counters.len());
    }

    /// A config survives being written and read, and writing it again changes nothing.
    fn round_trip(config: &Config) -> String {
        let text = to_toml(config).unwrap();
        let back = parse(&text).unwrap();
        assert_eq!(as_table(&back).unwrap(), as_table(config).unwrap());
        assert_eq!(to_toml(&back).unwrap(), text);
        text
    }

    #[test]
    fn the_defaults_write_nothing() {
        let shipped = parse(EXAMPLE).unwrap();
        assert_eq!(round_trip(&shipped), HEADER);
    }

    #[test]
    fn changes_write_only_themselves() {
        let mut c = parse(EXAMPLE).unwrap();
        c.interval_ms = 500;
        c.meters[0].group = Some("mine".into());
        c.toasts.as_mut().unwrap().duration_ms = 9000;
        c.backdrop = None;
        c.meters.remove(3);
        let text = round_trip(&c);
        for wanted in ["interval_ms = 500", "group = \"mine\"", "duration_ms = 9000", "unset = [\"backdrop\"]", "removed_meters"] {
            assert!(text.contains(wanted), "{wanted} in\n{text}");
        }
        assert!(!text.contains("colors") && !text.contains("hotmic"), "and nothing else:\n{text}");
    }

    #[test]
    fn a_counter_spelled_out_is_no_change() {
        let mut c = parse(EXAMPLE).unwrap();
        for spec in c.counters.values_mut() {
            if let CounterSpec::Full { path, agg: Agg::Sum, default: None } = spec {
                *spec = CounterSpec::Path(path.clone());
            }
        }
        assert_eq!(to_toml(&c).unwrap(), HEADER);
    }

    #[test]
    fn the_daemon_can_write_into_a_file_of_changes() {
        let path = std::env::temp_dir().join(format!("pms-config-layered-{}.toml", std::process::id()));
        std::fs::write(&path, HEADER).unwrap();
        // What it writes: the update question's answer, *Shut up, computer*, *Keep Windows notifications*.
        set_top_level(&path, "update_check", "true").unwrap();
        set_in_table(&path, "toasts", "confirm_clicks", "\"off\"").unwrap();
        set_in_table(&path, "toasts", "enabled", "false").unwrap();
        let c = load(&path).unwrap();
        assert_eq!(c.update_check, Some(true));
        let toasts = c.toasts.as_ref().unwrap();
        assert!(toasts.confirm_clicks == "off" && !toasts.enabled);
        assert_eq!(toasts.duration_ms, parse(EXAMPLE).unwrap().toasts.unwrap().duration_ms, "the rest is still the default");
        assert_eq!(c.meters.len(), parse(EXAMPLE).unwrap().meters.len());
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn the_first_file_is_all_defaults() {
        let dir = std::env::temp_dir().join(format!("pms-config-ensure-{}", std::process::id()));
        let path = dir.join("pms.toml");
        ensure(&path).unwrap();
        assert_eq!(to_toml(&load(&path).unwrap()).unwrap(), HEADER);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Only settings that are new have versions install themselves: ones from before say nothing of it, and that's no.
    #[test]
    fn only_somebody_new_has_updates_install_themselves() {
        let dir = std::env::temp_dir().join(format!("pms-config-begin-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (new, old) = (dir.join("new.toml"), dir.join("old.toml"));
        begin(&new, true).unwrap();
        let c = load(&new).unwrap();
        assert!(c.update_itself && untouched(&c), "and it's still a first run");
        // Not before they've said it may check, nor once they've said it mayn't.
        assert!(!c.installs_updates() && !updates_itself(&new));
        for (answer, itself) in [("false", false), ("true", true)] {
            set_top_level(&new, "update_check", answer).unwrap();
            assert_eq!((load(&new).unwrap().installs_updates(), updates_itself(&new)), (itself, itself), "{answer}");
        }
        save(&new, &load(&new).unwrap()).unwrap();
        reset(&new).unwrap();
        assert!(load(&new).unwrap().installs_updates() && updates_itself(&new), "saved and reset, it's as they had it");

        for text in [HEADER.to_string(), format!("{HEADER}\nupdate_check = true\n")] {
            std::fs::write(&old, &text).unwrap();
            begin(&old, true).unwrap();
            assert_eq!(std::fs::read_to_string(&old).unwrap(), text, "left as it is");
            assert!(!load(&old).unwrap().installs_updates() && !updates_itself(&old));
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn past_defaults_all_load() {
        for text in PAST_DEFAULTS {
            parse(text).unwrap();
        }
    }

    #[test]
    fn an_old_file_keeps_only_choices() {
        let path = std::env::temp_dir().join(format!("pms-config-adopt-{}.toml", std::process::id()));
        // 0.1.0's defaults, with one thing of the owner's.
        let text = format!("update_check = true\n{}", PAST_DEFAULTS[0]);
        std::fs::write(&path, &text).unwrap();
        assert!(adopt_layers(&path).unwrap());
        let adopted = std::fs::read_to_string(&path).unwrap();
        assert_eq!(adopted, format!("{HEADER}\nupdate_check = true\n"));
        let backup = path.with_extension("toml.full.bak");
        assert_eq!(std::fs::read_to_string(&backup).unwrap(), text);
        assert!(!adopt_layers(&path).unwrap(), "once");
        assert_eq!(load(&path).unwrap().meters.len(), parse(EXAMPLE).unwrap().meters.len());
        std::fs::remove_file(&path).unwrap();
        std::fs::remove_file(&backup).unwrap();
    }

    /// A folder of the test's own, for files that are written beside the settings; each is taken away by its name.
    fn own_folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("pms-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A file from a newer PimpMyShell loads, as far as this one knows it, but nothing here writes over it; one of this version is
    /// written as ever.
    #[test]
    fn settings_a_newer_version_converted_are_put_back() {
        let dir = std::env::temp_dir().join(format!("pms-config-before-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("pms.toml");
        let read = |p: &Path| std::fs::read_to_string(p).unwrap();
        // Nothing was kept: nothing's put back.
        std::fs::write(&path, "config_version = 2\n").unwrap();
        assert_eq!(put_settings_back(&path, 1), Ok(false));
        std::fs::write(watchlist_path(&path), "somebody\n").unwrap();
        assert_eq!(keep_before(&path), Ok(2));
        // Changed, but not converted: what you changed stays.
        std::fs::write(&path, "config_version = 2\nlanguage = \"en_RN\"\n").unwrap();
        assert_eq!(put_settings_back(&path, 2), Ok(false));
        assert!(read(&path).contains("en_RN"));
        // Converted: as it was, with what it became beside it.
        std::fs::write(&path, "config_version = 3\n").unwrap();
        std::fs::write(watchlist_path(&path), "[[favorite]]\n").unwrap();
        std::fs::write(network_path(&path), "new = true\n").unwrap();
        // (Not for one that can read them as they are.)
        assert_eq!(put_settings_back(&path, 3), Ok(false));
        assert_eq!(put_settings_back(&path, 2), Ok(true));
        assert_eq!((read(&path).as_str(), read(&watchlist_path(&path)).as_str()), ("config_version = 2\n", "somebody\n"));
        assert_eq!(read(&dir.join("pms.toml.newer")), "config_version = 3\n");
        assert_eq!(put_settings_back(&path, 2), Ok(false));
        // Cut short with only the settings themselves left to do, and done again: what the others had become is still beside them.
        std::fs::write(&path, "config_version = 3\n").unwrap();
        assert_eq!(put_settings_back(&path, 2), Ok(true));
        assert_eq!((read(&path).as_str(), read(&watchlist_path(&path)).as_str()), ("config_version = 2\n", "somebody\n"));
        assert_eq!(read(&dir.join("pms-twatch-watchlist.txt.newer")), "[[favorite]]\n");
        // What a version's tried on is all of them but the network's.
        let tried = dir.join("tried");
        copy_to_try(&path, &tried).unwrap();
        assert!(tried.join("pms.toml").is_file() && tried.join("pms-twatch-watchlist.txt").is_file() && !network_path(&tried.join("pms.toml")).exists());
        forget_copy(&path, &tried);
        assert!(!tried.exists());
        // Kept again: a file that's gone since isn't kept from last time.
        std::fs::remove_file(watchlist_path(&path)).unwrap();
        keep_before(&path).unwrap();
        assert!(!before(&path, 2).join("pms-twatch-watchlist.txt").exists());
        // Converted twice, and the version there is now is from before either: as they were for that one, however far back.
        for version in [3, 4] {
            std::fs::write(&path, format!("config_version = {version}\n")).unwrap();
            keep_before(&path).unwrap();
        }
        // (Gone back from by one that hadn't converted them: they stay, whatever was kept from before that.)
        assert_eq!(put_settings_back(&path, 4), Ok(false));
        assert_eq!(put_settings_back(&path, 3), Ok(true));
        assert_eq!(read(&path), "config_version = 3\n");
        // Something has it to itself: it isn't done, rather than nothing to do.
        let held = std::os::windows::fs::OpenOptionsExt::share_mode(std::fs::OpenOptions::new().read(true), 0).open(&path).unwrap();
        assert!(put_settings_back(&path, 2).is_err());
        drop(held);
        // Nor is it with what was kept held so.
        let kept = before(&path, 2).join("pms.toml");
        let held = std::os::windows::fs::OpenOptionsExt::share_mode(std::fs::OpenOptions::new().read(true), 0).open(&kept).unwrap();
        assert!(put_settings_back(&path, 2).is_err());
        assert_eq!(read(&path), "config_version = 3\n");
        drop(held);
        assert_eq!(put_settings_back(&path, 2), Ok(true));
        assert_eq!(read(&path), "config_version = 2\n");
        forget_kept(&path);
        assert!(befores(&path).is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_newer_versions_file_is_left_alone() {
        let dir = own_folder("newer");
        let path = dir.join("pms.toml");
        let newer_file = "config_version = 3\ninterval_ms = 500\n";
        std::fs::write(&path, newer_file).unwrap();
        assert_eq!(newer(&path), Some(3));
        let config = load(&path).unwrap();
        assert_eq!(config.interval_ms, 500);
        assert!(save(&path, &config).unwrap_err().contains("newer"));
        assert!(set_top_level(&path, "update_check", "true").is_err());
        assert!(set_in_table(&path, "toasts", "enabled", "false").is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), newer_file, "untouched");
        std::fs::write(&path, HEADER).unwrap();
        assert_eq!(newer(&path), None);
        save(&path, &Config { interval_ms: 500, ..load(&path).unwrap() }).unwrap();
        assert_eq!(load(&path).unwrap().interval_ms, 500);
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1, "and no temporary file is left beside it");
        std::fs::remove_file(&path).unwrap();
        std::fs::remove_dir(&dir).unwrap();
    }

    /// The last good settings come back as a file written now, not with the time they were last good at: a reload that goes by
    /// times sees it.
    #[test]
    fn the_last_good_settings_come_back_new() {
        let dir = own_folder("last-good");
        let path = dir.join("pms.toml");
        let good = format!("{HEADER}interval_ms = 500\n");
        std::fs::write(&path, &good).unwrap();
        remember_good(&path);
        let kept = last_good(&path).unwrap();
        let long_ago = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000_000);
        std::fs::File::options().write(true).open(&kept).unwrap().set_modified(long_ago).unwrap();
        std::fs::write(&path, "interval_ms = [").unwrap();
        restore_last_good(&path).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), good);
        assert!(std::fs::metadata(&path).unwrap().modified().unwrap() > long_ago + std::time::Duration::from_secs(365 * 24 * 3600));
        let broken = path.with_extension("toml.broken");
        assert_eq!(std::fs::read_to_string(&broken).unwrap(), "interval_ms = [");
        for file in [&path, &kept, &broken] {
            std::fs::remove_file(file).unwrap();
        }
        std::fs::remove_dir(&dir).unwrap();
    }

    /// The daemon's stand-in for a config that doesn't load: empty, a stock taskbar.
    #[test]
    fn empty_is_stock() {
        assert!(parse("").unwrap().meters.is_empty());
        let c: Config = toml::from_str("").unwrap();
        assert!(c.toasts.is_none() && c.backdrop.is_none() && c.hotmic.is_none() && c.meters.is_empty() && c.update_check.is_none());
        // THC's units, the usual ones, which aren't written out.
        assert_eq!(c.thc_units, THC_UNITS[0]);
        assert!(!as_table(&c).unwrap().contains_key("thc_units"));
        assert_eq!(c.pimper_signal, USUAL_PIMPER_SIGNAL);
        assert!(PIMPER_SIGNALS.contains(&USUAL_PIMPER_SIGNAL));
        assert!(!as_table(&c).unwrap().contains_key("pimper_signal"));
    }

    #[test]
    fn top_level() {
        let path = std::env::temp_dir().join(format!("pms-config-test-{}.toml", std::process::id()));
        std::fs::write(&path, "# mine\ninterval_ms = 500\n\n[hotmic]\n# update_check = nope\n").unwrap();
        set_top_level(&path, "update_check", "true").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "# mine\ninterval_ms = 500\nupdate_check = true\n\n[hotmic]\n# update_check = nope\n", "with the others");
        set_top_level(&path, "update_check", "false").unwrap();
        assert!(load(&path).unwrap().update_check == Some(false));
        assert!(set_top_level(&path, "update_check", "\"maybe\"").is_err());
        assert!(std::fs::read_to_string(&path).unwrap().starts_with("# mine\ninterval_ms = 500\nupdate_check = false\n"));
        // Under the header of a file of changes, not above it.
        std::fs::write(&path, HEADER).unwrap();
        set_top_level(&path, "update_check", "true").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), format!("{HEADER}update_check = true\n"));
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn twatch_keeps_only_what_you_changed() {
        let mut config = parse(HEADER).unwrap();
        config.twatch = Some(Twatch::default());
        assert!(untouched(&config), "its defaults aren't written down");
        config.twatch = Some(Twatch { volume: 40, ..Twatch::default() });
        assert_eq!(to_toml(&config).unwrap(), format!("{HEADER}\n[twatch]\nvolume = 40\n"));
        config.twatch = Some(Twatch { more_sets_on: false, ..Twatch::default() });
        assert_eq!(to_toml(&config).unwrap(), format!("{HEADER}\n[twatch]\nmore_sets_on = false\n"), "sets that come by themselves switched off, and their number kept as it is");
        config.twatch = Some(Twatch { faces: false, ..Twatch::default() });
        assert_eq!(to_toml(&config).unwrap(), format!("{HEADER}\n[twatch]\nfaces = false\n"), "the favorites' pictures switched off");
        assert_eq!(parse(&format!("{HEADER}\n[twatch]\nfaces = true\n")).ok().and_then(|c| c.twatch).map(|t| t.faces), Some(true));
        // A file holding every value, as 0.1.5's first builds wrote, is the same as one holding the change alone.
        let full = format!("{HEADER}\n[twatch]\ncheck_seconds = 600\ncheck_extra_seconds = 300\nhigher_favorite = \"switch\"\nmetered_pictures = true\nmore_sets = 3\nnotify_live = true\npictures = \"low_memory\"\ntop_quality = \"160p\"\nvolume = 40\n");
        assert_eq!(to_toml(&parse(&full).unwrap()).unwrap(), format!("{HEADER}\n[twatch]\nvolume = 40\n"));
    }

    #[test]
    fn the_network_settings_live_in_a_file_of_their_own() {
        let dir = std::env::temp_dir().join(format!("pms-network-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("pms.toml");
        // From before they had their own file: reading them moves them there, and saving leaves them out of the settings.
        std::fs::write(&path, format!("{HEADER}\n[network]\nproxy = \"socks5h://127.0.0.1:9050\"\nstreams = true\n")).unwrap();
        let config = load(&path).unwrap();
        assert_eq!(config.network.as_ref().map(|n| (n.proxy.as_str(), n.streams, n.updates)), Some(("socks5h://127.0.0.1:9050", true, false)));
        save(&path, &config).unwrap();
        let settings = std::fs::read_to_string(&path).unwrap();
        assert!(!settings.contains("network") && !settings.contains("socks5h"), "nothing of it in the settings: {settings}");
        let own = std::fs::read_to_string(network_path(&path)).unwrap();
        assert!(own.contains("proxy = \"socks5h://127.0.0.1:9050\"") && own.contains("streams = true") && !own.contains("updates"), "only what's yours: {own}");
        assert_eq!(load(&path).unwrap().network, config.network, "and it comes back from there");
        // A file that won't load: everything goes nowhere, and saving doesn't write over it.
        std::fs::write(network_path(&path), "proxy = [nonsense").unwrap();
        let broken = load(&path).unwrap();
        assert_eq!(broken.network.as_ref().map(|n| (n.proxy.as_str(), n.sends_everything())), Some((NETWORK_UNREAD, true)));
        assert_eq!(stand_in(&path).unwrap().network, broken.network, "nor without the rest of the settings");
        save(&path, &broken).unwrap();
        assert_eq!(std::fs::read_to_string(network_path(&path)).unwrap(), "proxy = [nonsense", "left for you to fix");
        // And what's wrong is there to say, with its line, in a notice that opens the file.
        let e = network_trouble(&path).expect("it's trouble");
        // The log gets what's wrong and where, but not the line: it could hold a proxy's password.
        std::fs::write(network_path(&path), "proxy = socks5h://me:hunter2@127.0.0.1:9050").unwrap();
        let said = unquoted(&network_trouble(&path).unwrap());
        assert!(!said.contains("hunter2") && said.contains("line 1"), "{said}");
        let notice = crate::notices::network_settings(&network_path(&path), &e);
        assert!(notice.detail.contains("Line 1") && notice.fix.is_some_and(|(_, f)| f.ends_with("pms-network.toml")), "{}", notice.detail);
        // One that isn't text at all, as an old PowerShell writes, could be a proxy too.
        let utf16: Vec<u8> = "\u{feff}proxy = \"socks5h://127.0.0.1:9050\"\r\n".encode_utf16().flat_map(u16::to_le_bytes).collect();
        std::fs::write(network_path(&path), &utf16).unwrap();
        let unread = load(&path).unwrap();
        assert_eq!(unread.network.as_ref().map(|n| n.proxy.as_str()), Some(NETWORK_UNREAD));
        assert!(network_trouble(&path).is_some());
        save(&path, &unread).unwrap();
        assert_eq!(std::fs::read(network_path(&path)).unwrap(), utf16, "and it's left as it is");
        std::fs::write(network_path(&path), "proxy = \"socks5h://127.0.0.1:9050\"
prxy = 1
").unwrap();
        assert!(network_trouble(&path).is_some(), "a name that isn't a setting is trouble here: it could be the proxy's, misspelled");
        std::fs::write(network_path(&path), "proxy = \"socks5h://127.0.0.1:9050\"
").unwrap();
        assert!(network_trouble(&path).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn what_isnt_a_setting_is_left_out_and_the_rest_loads() {
        let c = parse(&format!("{HEADER}theme = \"dark\"\nthme = \"light\"\n\n[toasts]\nduration_ms = 3000\nduraton_ms = 9\n")).unwrap();
        assert_eq!(c.theme, "dark");
        assert_eq!(c.toasts.as_ref().unwrap().duration_ms, 3000);
        assert_eq!(c.issues.len(), 2, "{:?}", c.issues);
        assert!(c.issues.iter().any(|e| e.contains("`thme`")) && c.issues.iter().any(|e| e.contains("`duraton_ms`")));
        // Each is the problem it would have been, with its line.
        let text = format!("{HEADER}theme = \"dark\"\nthme = \"light\"\n");
        let c = parse(&text).unwrap();
        let p = crate::problem::Problem::read(&text, &c.issues[0]);
        assert_eq!(p.line, Some(text.lines().position(|l| l.starts_with("thme")).unwrap() + 1));
        // A meter's own, too.
        let c = parse(&format!("{HEADER}[[meter]]\nlabel = \"CPU\"\ncolour = \"red\"\n")).unwrap();
        assert_eq!(c.issues.len(), 1, "{:?}", c.issues);
        // A value that can't be used is left out too, and its setting goes back to its default.
        let c = parse(&format!("{HEADER}theme = 5\ninterval_ms = 500\n")).unwrap();
        assert_eq!((c.theme.as_str(), c.interval_ms, c.issues.len()), ("auto", 500, 1));
        assert_eq!(issue_setting(&c.issues[0]), "theme");
        let c = parse(&format!("{HEADER}[toasts]\nduration_ms = \"long\"\nstyle = \"pimped\"\n")).unwrap();
        assert_eq!(c.toasts.as_ref().map(|t| (t.duration_ms, t.style.as_str())), Some((Toasts::default().duration_ms, "pimped")));
        assert_eq!(issue_setting(&c.issues[0]), "toasts.duration_ms");
        // But a file that isn't TOML is still no settings at all.
        assert!(parse(&format!("{HEADER}theme = \n")).is_err());
    }

    /// PTV's cards' own times: a file from before them has neither, and gets the defaults (somebody's gone as the toasts'
    /// usual time, a flush twice Windows' long one); set, each is read, written as a change, and dropped again at its default.
    /// One out of range goes back to its default, as any other would.
    #[test]
    fn ptvs_card_times_load_with_their_defaults_and_round_trip() {
        let old = parse(&format!("{HEADER}[toasts]\nduration_ms = 9000\n")).unwrap();
        let t = old.toasts.as_ref().unwrap();
        assert_eq!((t.duration_ms, t.ptv_went_ms, t.ptv_flushed_ms), (9000, 7000, 50_000));
        assert!(old.issues.is_empty(), "{:?}", old.issues);
        let set = parse(&format!("{HEADER}[toasts]\nptv_went_ms = 12000\nptv_flushed_ms = 90000\n")).unwrap();
        let t = set.toasts.as_ref().unwrap();
        assert_eq!((t.duration_ms, t.ptv_went_ms, t.ptv_flushed_ms), (7000, 12_000, 90_000));
        let written = to_toml(&set).unwrap();
        assert!(written.contains("ptv_went_ms = 12000") && written.contains("ptv_flushed_ms = 90000"), "{written}");
        let mut back = set.clone();
        back.toasts.as_mut().unwrap().ptv_went_ms = PTV_WENT_MS;
        back.toasts.as_mut().unwrap().ptv_flushed_ms = PTV_FLUSHED_MS;
        let written = to_toml(&back).unwrap();
        assert!(!written.contains("ptv_"), "{written}");
        let far = parse(&format!("{HEADER}[toasts]\nptv_flushed_ms = 9000000\nptv_went_ms = 5000\n")).unwrap();
        let t = far.toasts.as_ref().unwrap();
        assert_eq!((t.ptv_went_ms, t.ptv_flushed_ms), (5000, PTV_FLUSHED_MS));
        assert_eq!(issue_setting(&far.issues[0]), "toasts.ptv_flushed_ms");
    }

    #[test]
    fn a_value_that_cant_be_used_goes_back_to_its_default_and_says_where() {
        // Of the right kind, but not one of the choices, out of range, or not a color: each on its own, with the rest kept.
        let text = format!("{HEADER}tv_intro_from = 98\ntheme = \"purple\"\nmeter_height = \"huge\"\n\n[twatch]\ntop_quality = \"8k\"\nvolume = 40\ncheck_extra_seconds = 9999\n\n[toasts]\nposition = \"moon\"\nstyle = \"pimped\"\n\n[hotmic]\ncolor = \"notacolor\"\nposition = \"middle\"\n");
        let c = parse(&text).unwrap();
        let mut settings: Vec<String> = c.issues.iter().map(|e| issue_setting(e)).collect();
        settings.sort();
        assert_eq!(settings, ["hotmic.color", "hotmic.position", "meter_height", "theme", "toasts.position", "tv_intro_from", "twatch.check_extra_seconds", "twatch.top_quality"]);
        assert_eq!((c.tv_intro_from, c.theme.as_str(), c.meter_height.as_str()), (crate::tv::INTRO_FROM, "auto", "tall"));
        assert_eq!(c.twatch.as_ref().map(|t| t.check_extra_seconds), Some(Twatch::default().check_extra_seconds));
        assert_eq!(c.mic_position(), "tray");
        let start = parse(&format!("{HEADER}[hotmic]\nposition = \"start\"\n")).unwrap();
        assert_eq!((start.mic_position(), start.issues.len()), ("start", 0));
        assert_eq!(c.twatch.as_ref().map(|t| (t.top_quality.as_str(), t.volume)), Some(("160p", 40)));
        assert_eq!(c.toasts.as_ref().map(|t| (t.position.as_str(), t.style.as_str())), Some(("tray", "pimped")));
        // Each is found in the file, and said plainly.
        let p = crate::problem::Problem::read(&text, c.issues.iter().find(|e| issue_setting(e) == "tv_intro_from").unwrap());
        assert_eq!(p.source.as_deref(), Some("tv_intro_from = 98"));
        assert!(p.what.contains("`98` isn't one of the choices"), "{}", p.what);
        let p = crate::problem::Problem::read(&text, c.issues.iter().find(|e| issue_setting(e) == "twatch.check_extra_seconds").unwrap());
        assert_eq!(p.source.as_deref(), Some("check_extra_seconds = 9999"));
        // A meter's style that's gone: that meter keeps the style it comes with, and the others theirs.
        let c = parse(&format!("{HEADER}[[meter]]\nlabel = \"CPU\"\nstyle = \"sparkles\"\n")).unwrap();
        let usual = parse(HEADER).unwrap();
        assert_eq!(c.meters.iter().map(|m| m.style).collect::<Vec<_>>(), usual.meters.iter().map(|m| m.style).collect::<Vec<_>>());
        assert_eq!(c.issues.iter().map(|e| issue_setting(e)).collect::<Vec<_>>(), ["meter.style"]);
        // And what ships has nothing wrong with it.
        assert!(usual.issues.is_empty(), "{:?}", usual.issues);
        // Each issue's setting is on a page of the settings, and the notice opens the first one's.
        assert_eq!(["tv_intro_from", "toasts.position", "meter.style", "theme", "twatch.volume", "backdrop.tint"].map(settings_page), ["tv", "toasts", "meters", "general", "twatch", "look"]);
        assert_eq!(["console_autostart", "pimpbox.attract_games", "pimpbox.video", "console_demos", "demos.when", "poom.archive.when", "poom.demos"].map(settings_page), ["pimpbox", "pimpbox", "pimpbox", "poom", "poom", "poom", "poom"]);
        assert_eq!(["max_fps", "twatch.pictures", "twatch.volume", "meter_height", "rest_for_games"].map(settings_page), ["power", "power", "twatch", "general", "power"]);
        let dir = std::env::temp_dir().join(format!("pms-issues-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("pms.toml");
        std::fs::write(&path, format!("{HEADER}tv_intro_from = 98
")).unwrap();
        let notice = crate::notices::settings_issues(&path, &load(&path).unwrap().issues);
        assert_eq!(notice.fix.map(|(_, to)| to).as_deref(), Some("pms:settings:tv"));
        assert!(notice.detail.contains("tv_intro_from = 98"), "{}", notice.detail);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_shuffles_old_timing_is_read_and_forgotten() {
        // Smart-o-Matic knows for itself now: what a file said, however it said it, is no problem, and isn't written again.
        for old in ["shuffle_seconds = 45\nshuffle_jitter = false\n", "shuffle_seconds = 1\n", "shuffle_jitter = \"maybe\"\n"] {
            let c = parse(&format!("{HEADER}theme = \"dark\"\n{old}")).unwrap();
            assert!(c.issues.is_empty(), "{old}: {:?}", c.issues);
            assert_eq!((c.theme.as_str(), &c.shuffle_seconds, &c.shuffle_jitter), ("dark", &None, &None));
            assert!(!to_toml(&c).unwrap().contains("shuffle"));
        }
        let c = parse("shuffle_seconds = 45\nshuffle_jitter = false\n").unwrap();
        assert!(c.issues.is_empty(), "nor in a file from before layers: {:?}", c.issues);
    }

    #[test]
    fn the_videos_old_switch_is_read_and_forgotten() {
        let c = parse(&format!("{HEADER}[network]\nstreams = true\nvideo = false\n")).unwrap();
        assert!(c.issues.is_empty(), "it was a setting, so it's no problem: {:?}", c.issues);
        assert_eq!(c.network.as_ref().map(|n| (n.streams, n.video)), Some((true, None)));
    }

    #[test]
    fn reset_keeps_yours() {
        let dir = std::env::temp_dir().join(format!("pms-config-reset-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("pms.toml");
        let mine = format!("{HEADER}theme = \"dark\"\nupdate_check = false\ntv_intro = false\n");
        std::fs::write(&path, &mine).unwrap();
        save_watchlist(&path, &["somebody".to_string()]).unwrap();
        reset(&path).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), format!("{HEADER}\nupdate_check = false\n"));
        assert_eq!(std::fs::read_to_string(path.with_extension("toml.before-reset")).unwrap(), mine, "what was there is kept");
        assert_eq!(load(&path).unwrap().twatch.map(|t| t.favorites), Some(vec!["somebody".to_string()]), "the favorites stay");
        // Favorites that can't be read aren't none: they're left as they are, whatever's saved.
        std::fs::write(watchlist_path(&path), b"som\xe9body\n").unwrap();
        let mut unread = load(&path).unwrap();
        assert!(unread.favorites_unread && watchlist_trouble(&path).len() == 1);
        unread.theme = "light".into();
        save(&path, &unread).unwrap();
        unread.twatch.get_or_insert_with(Default::default).favorites = vec!["another".into()];
        assert!(save(&path, &unread).is_err(), "said, as it isn't saved");
        assert_eq!(std::fs::read(watchlist_path(&path)).unwrap(), b"som\xe9body\n");
        assert_eq!(load(&path).unwrap().theme, "light", "the rest is saved");
        // Settings that aren't text are kept as they were.
        std::fs::write(&path, b"theme = \"\xff\"").unwrap();
        reset(&path).unwrap();
        assert_eq!(std::fs::read(path.with_extension("toml.before-reset")).unwrap(), b"theme = \"\xff\"");
        // Settings that don't load are reset too.
        std::fs::write(&path, "theme = [").unwrap();
        reset(&path).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), HEADER);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn moves_to_roaming() {
        let root = std::env::temp_dir().join(format!("pms-config-move-test-{}", std::process::id()));
        let (local, roaming) = (root.join("Local"), root.join("Roaming").join("PimpMyShell"));
        std::fs::create_dir_all(&local).unwrap();
        let (old, new) = (local.join("pms.toml"), roaming.join("pms.toml"));
        std::fs::write(&old, "# mine\n").unwrap();
        std::fs::write(old.with_extension("toml.bak"), "# my backup\n").unwrap();
        // Moved, with its backup, into a folder made for it.
        move_config(&old, &new);
        assert_eq!(std::fs::read_to_string(&new).unwrap(), "# mine\n");
        assert_eq!(std::fs::read_to_string(new.with_extension("toml.bak")).unwrap(), "# my backup\n");
        assert!(!old.exists() && !old.with_extension("toml.bak").exists());
        // One there already: nothing is touched, either side.
        std::fs::write(&old, "# another\n").unwrap();
        move_config(&old, &new);
        assert_eq!(std::fs::read_to_string(&new).unwrap(), "# mine\n");
        assert_eq!(std::fs::read_to_string(&old).unwrap(), "# another\n");
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn in_table() {
        let path = std::env::temp_dir().join(format!("pms-config-table-test-{}.toml", std::process::id()));
        let text = "[toasts] # mine\nduration_ms = 5000\n\n[start_glow]\nhover = 0.5\n";
        std::fs::write(&path, text).unwrap();
        assert!(load(&path).unwrap().toasts().is_some());
        // Under its header, the rest as it was; again, the same line replaced.
        set_in_table(&path, "toasts", "enabled", "false").unwrap();
        let off = "[toasts] # mine\nenabled = false\nduration_ms = 5000\n\n[start_glow]\nhover = 0.5\n";
        assert!(std::fs::read_to_string(&path).unwrap() == off);
        set_in_table(&path, "toasts", "enabled", "false").unwrap();
        assert!(std::fs::read_to_string(&path).unwrap() == off);
        let c = load(&path).unwrap();
        assert!(c.toasts().is_none() && c.toasts.as_ref().is_some_and(|t| t.duration_ms == 5000));
        // No such table, or a result that doesn't load: the file as it was.
        assert!(set_in_table(&path, "app_glow", "hover", "1").is_err());
        assert!(set_in_table(&path, "toasts", "enabled", "\"nah\"").is_err());
        assert!(std::fs::read_to_string(&path).unwrap() == off);
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn the_console_was_on_6_and_is_on_304_now() {
        for text in [format!("{HEADER}tv_intro_to = 6\ntv_intro_from = 6\n"), "tv_intro_to = 6\ntv_intro_from = 6\n".to_string()] {
            let c = parse(&text).unwrap();
            assert!(c.issues.is_empty(), "{:?}", c.issues);
            assert_eq!((c.tv_intro_from, c.tv_intro_to), (304, 304));
        }
        let c = parse(&format!("{HEADER}tv_intro_to = 5\n")).unwrap();
        assert_eq!((c.tv_intro_from, c.tv_intro_to), (crate::tv::INTRO_FROM, 5), "what wasn't the console's stays");
        // Written down again, the console's channel is the usual end of the run: it's not there at all.
        let c = parse(&format!("{HEADER}tv_intro_to = 6\n")).unwrap();
        assert!(!to_toml(&c).unwrap().contains("tv_intro"));
        assert_eq!(crate::tv::INTRO_TO, 304);
    }

    #[test]
    fn number_one_is_on_unless_you_say_and_its_defaults_are_not_written() {
        let c = parse(HEADER).unwrap();
        assert!(c.iss.is_none() && Iss::default().online && Iss::default().notify_flush && !Iss::default().always_live && Iss::default().bumps == "often");
        // What's on unless you say: Number One, the speed demos, and every helper's sandbox. Said off, each stays off, and is
        // written, so that it's still off the next time.
        assert!(c.poom().demos && crate::sandbox::Helper::ALL.iter().all(|h| c.sandboxed(*h)));
        let c = parse(&format!("{HEADER}[poom]\ndemos = false\n\n[iss]\nonline = false\n\n[sandbox]\npoom = false\n")).unwrap();
        assert!(!c.poom().demos && !c.iss.as_ref().unwrap().online && !c.sandboxed(crate::sandbox::Helper::Poom) && c.sandboxed(crate::sandbox::Helper::Fetch));
        let written = to_toml(&c).unwrap();
        assert!(written.contains("[poom]\ndemos = false") && written.contains("online = false") && written.contains("poom = false"), "{written}");
        let c = parse(&format!("{HEADER}[iss]\nonline = true\nevery = \"live\"\n")).unwrap();
        assert!(c.issues.is_empty(), "how often it looks is the tank's to say now: an old `every` is read, and forgotten: {:?}", c.issues);
        assert_eq!(c.iss.as_ref().map(|i| (i.online, i.every.clone(), i.notify_flush)), Some((true, None, true)));
        let written = to_toml(&c).unwrap();
        assert!(!written.contains("online") && !written.contains("notify_flush") && !written.contains("every ="), "what's as usual isn't written: {written}");
        // Switched off, that's what's written.
        let c = parse(&format!("{HEADER}[iss]\nonline = true\nnotify_flush = false\n")).unwrap();
        assert!(to_toml(&c).unwrap().contains("notify_flush = false"));
        // "hourly", from before 0.1.11, is read as what it became.
        let c = parse(&format!("{HEADER}[iss]\nbumps = \"hourly\"\n")).unwrap();
        assert!(c.issues.is_empty() && c.iss.as_ref().unwrap().bumps == "quarterly", "{:?}", c.issues);
        let c = parse(&format!("{HEADER}[iss]\nbumps = \"sometimes\"\n")).unwrap();
        assert_eq!(c.issues.iter().map(|e| issue_setting(e)).collect::<Vec<_>>(), ["iss.bumps"]);
        assert_eq!(settings_page("iss.bumps"), "iss", "Number One's own page");
        assert_eq!((settings_page("thc_units"), settings_page("pimper_signal")), ("thc", "tv"), "THC's own page; the Media Pimper's on the TV's");
        let n: Network = toml::from_str("iss = true").unwrap();
        assert!(n.iss && !n.live_checks, "the telemetry has a proxy switch of its own");
    }

    #[test]
    fn the_pimpbox_and_poom_have_tables_of_their_own_and_the_old_names_are_read() {
        // Nothing said: the PIMPBOX's defaults, ATTRACT on and going round every game, in the console's order; nothing written.
        let c = parse(HEADER).unwrap();
        assert!(c.pimpbox.is_none() && c.poom.is_none());
        let p = c.pimpbox();
        assert!(p.autostart && p.attract && p.video == "480p" && p.attract_games == ["poom", "rock"] && p.attracts("rock"));
        assert!(c.poom().demos && c.demos() == Demos::default());
        assert!(untouched(&c));
        // The names from before 0.1.11, at the top and in [demos], are read as the new ones, and written as them.
        let old = format!("{HEADER}console_autostart = false\nconsole_video = \"720p\"\nconsole_demos = false\n\n[demos]\nwhen = \"always\"\nat_once = 2\n");
        for text in [old.clone(), old.replace(HEADER, "")] {
            let c = parse(&text).unwrap();
            assert!(c.issues.is_empty(), "{:?}", c.issues);
            let (p, poom) = (c.pimpbox(), c.poom());
            assert!(!p.autostart && p.video == "720p" && p.attract, "{p:?}");
            assert!(!poom.demos && poom.archive.when == "always" && poom.archive.at_once == 2 && poom.archive.most == Demos::default().most, "{poom:?}");
            assert!(c.console_autostart.is_none() && c.console_video.is_none() && c.console_demos.is_none() && c.demos.is_none());
            let written = to_toml(&c).unwrap();
            assert!(!written.contains("console_") && !written.contains("[demos]"), "{written}");
            assert!(written.contains("[pimpbox]\nautostart = false\nvideo = \"720p\"\n"), "{written}");
            assert!(written.contains("[poom]\ndemos = false\n") && written.contains("[poom.archive]\nat_once = 2\nwhen = \"always\"\n"), "{written}");
            assert!(!written.contains("attract") && !written.contains("most"), "what's as usual isn't written: {written}");
            // And what's written reads back the same.
            assert!(parse(&written).unwrap() == c);
        }
        // An old one that can't be used is said under its own name, and goes back to the usual, as a new one would.
        let c = parse(&format!("{HEADER}console_video = \"4k\"\n\n[demos]\nat_once = 99\n")).unwrap();
        assert_eq!(c.issues.iter().map(|e| issue_setting(e)).collect::<Vec<_>>(), ["console_video", "demos.at_once"]);
        assert!(c.pimpbox().video == "480p" && c.demos().at_once == Demos::default().at_once);
        let c = parse(&format!("{HEADER}[pimpbox]\nvideo = \"4k\"\n\n[poom.archive]\nat_once = 99\n")).unwrap();
        assert_eq!(c.issues.iter().map(|e| issue_setting(e)).collect::<Vec<_>>(), ["pimpbox.video", "poom.archive.at_once"]);
        // The PGO training's settings say it in the new names, and mean it.
        let c = parse(include_str!("../../pgo/pms_config_pgo_training.toml")).unwrap();
        assert!(c.issues.is_empty() && !c.poom().demos && c.pimpbox().autostart, "{:?}", c.issues);
        // And have every helper out of its sandbox, where it couldn't write what it recorded: all but ROCK, which records nothing.
        let shut_in: Vec<&str> = crate::sandbox::Helper::ALL.into_iter().filter(|h| *h != crate::sandbox::Helper::Rock && c.sandboxed(*h)).map(|h| h.key()).collect();
        assert!(shut_in.is_empty(), "untrained: {shut_in:?}");
    }

    #[test]
    fn attracts_settings_are_the_owners_and_a_game_nobody_knows_is_said() {
        let c = parse(&format!("{HEADER}[pimpbox]\nattract = false\nattract_games = [\"rock\"]\n")).unwrap();
        let p = c.pimpbox();
        assert!(c.issues.is_empty() && !p.attract && p.attract_games == ["rock"] && !p.attracts("poom"));
        let written = to_toml(&c).unwrap();
        assert!(written.contains("[pimpbox]\nattract = false\nattract_games = [\"rock\"]\n"), "{written}");
        // In the order given; said twice, gone round once; every one unticked is none.
        let c = parse(&format!("{HEADER}[pimpbox]\nattract_games = [\"rock\", \"poom\", \"rock\"]\n")).unwrap();
        assert!(c.issues.is_empty() && c.pimpbox().attract_games == ["rock", "poom"]);
        let c = parse(&format!("{HEADER}[pimpbox]\nattract_games = []\n")).unwrap();
        assert!(c.pimpbox().attract_games.is_empty() && to_toml(&c).unwrap().contains("attract_games = []"));
        // A game nobody knows: said, and the list goes back to every game; the rest of the table stays.
        let c = parse(&format!("{HEADER}[pimpbox]\nattract = false\nattract_games = [\"poom\", \"duke\"]\n")).unwrap();
        assert_eq!(c.issues.iter().map(|e| issue_setting(e)).collect::<Vec<_>>(), ["pimpbox.attract_games"]);
        assert!(!c.pimpbox().attract && c.pimpbox().attract_games == PIMPBOX_GAMES);
        let c = parse(&format!("{HEADER}[pimpbox]\nattract = \"yes\"\n")).unwrap();
        assert_eq!(c.issues.iter().map(|e| issue_setting(e)).collect::<Vec<_>>(), ["pimpbox.attract"]);
        assert!(c.pimpbox().attract);
    }

    /// ATTRACT's round and Smart-o-Matic's knobs: as usual when nothing's said (two demos and two races; each channel's stay as
    /// tv.rs's DWELL, up to half as long again, waiting on the console), read when said, written only where they're not as usual,
    /// and what can't be used said and left out, the rest staying.
    #[test]
    fn attracts_round_and_smart_o_matics_knobs_are_the_owners() {
        let c = parse(HEADER).unwrap();
        assert_eq!(c.pimpbox().attract_round, AttractRound { poom: 2, rock: 2 });
        let s = c.smart_o_matic();
        assert!(s.wait_for_the_end && s.extra_percent == 50 && crate::tv::DWELL.iter().all(|(channel, usual)| s.seconds_on(*channel) == *usual));
        assert!(c.smart_o_matic.is_none() && untouched(&c));
        // Said, and written back as only what isn't as usual.
        let c = parse(&format!("{HEADER}[pimpbox]\nattract_round = {{ poom = 1, rock = 5 }}\n\n[smart_o_matic]\nwait_for_the_end = false\nextra_percent = 0\nseconds = {{ 304 = 120, 2 = 2 }}\n")).unwrap();
        assert!(c.issues.is_empty(), "{:?}", c.issues);
        assert_eq!((c.pimpbox().attract_round.of("poom"), c.pimpbox().attract_round.of("rock")), (1, 5));
        let s = c.smart_o_matic();
        assert!(!s.wait_for_the_end && s.extra_percent == 0 && s.seconds_on(304) == 120 && s.seconds_on(2) == 2 && s.seconds_on(5) == 84, "{s:?}");
        let written = to_toml(&c).unwrap();
        assert!(written.contains("[pimpbox.attract_round]\npoom = 1\nrock = 5\n"), "{written}");
        assert!(written.contains("[smart_o_matic]\nextra_percent = 0\nwait_for_the_end = false\n") && written.contains("[smart_o_matic.seconds]\n304 = 120\n") && !written.contains("2 = 2"), "{written}");
        assert_eq!(to_toml(&parse(&written).unwrap()).unwrap(), written, "and reads back the same");
        // What can't be used: a round of none, a share out of range, a stay of none, a channel there isn't. Each is said, on the page
        // it's on, and goes back to the usual; the rest stays.
        let c = parse(&format!("{HEADER}[pimpbox]\nattract_round = {{ poom = 0, rock = 3 }}\n\n[smart_o_matic]\nextra_percent = 900\nseconds = {{ 304 = 0, 3 = 30, 98 = 5 }}\n")).unwrap();
        let said: Vec<String> = c.issues.iter().map(|e| issue_setting(e)).collect();
        assert_eq!(said, ["pimpbox.attract_round.poom", "smart_o_matic.extra_percent", "smart_o_matic.seconds.304", "smart_o_matic.seconds.98"]);
        assert_eq!(said.iter().map(|id| settings_page(id)).collect::<Vec<_>>(), ["pimpbox", "tv", "tv", "tv"]);
        assert!(issue_is_unknown(&c.issues[3]) && !issue_is_unknown(&c.issues[2]), "a channel there isn't is left out; a stay out of range goes back");
        assert_eq!(c.pimpbox().attract_round, AttractRound { poom: 2, rock: 3 });
        let s = c.smart_o_matic();
        assert!(s.extra_percent == 50 && s.seconds_on(304) == 67 && s.seconds_on(3) == 30 && !s.seconds.contains_key("98"), "{s:?}");
        // A game nobody knows in a round is said too, and left out.
        let c = parse(&format!("{HEADER}[pimpbox]\nattract_round = {{ duke = 3 }}\n")).unwrap();
        assert_eq!(c.issues.iter().map(|e| issue_setting(e)).collect::<Vec<_>>(), ["pimpbox.attract_round.duke"]);
        assert_eq!(c.pimpbox().attract_round, AttractRound::default());
        // From before Smart-o-Matic had its knobs, what a file said is still forgotten: the usual, not 45 seconds everywhere.
        let c = parse(&format!("{HEADER}shuffle_seconds = 45\n")).unwrap();
        assert!(c.issues.is_empty() && c.smart_o_matic().seconds_on(304) == 67);
    }
}
