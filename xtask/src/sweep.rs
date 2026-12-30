//! `cargo xtask sweep`: what Cargo has left in target that nothing uses any more, removed. Each change to a dependency, a
//! feature, the flags or the compiler builds a new copy of whatever it touches beside the old one, under a new hash, and Cargo
//! never takes the old one away, so target only grows. xtask's builds sweep after themselves, quietly; and it's a task of its own.
//!
//! What it takes is only ever Cargo's: in each profile's folder of each target folder (one with Cargo's CACHEDIR.TAG: the
//! workspace's, wherever CARGO_TARGET_DIR puts it, and those xtask builds in inside it, the PIMPBOX's and PGO's), the units named
//! with a hash (a folder each in build/<package> since Cargo 1.100; before, and still where an older one builds, their parts in
//! .fingerprint, deps, build and examples), and rustc's incremental caches. What Cargo copies up to the profile's
//! own folder (target/release/pmsd.exe, which may be running) is left alone, and so is anything else.
//!
//! A unit goes, its fingerprint first (so that if the sweep's interrupted Cargo builds it again, rather than trusting what's half
//! gone), when:
//!
//! - nothing has used it for N days (7, or --days). xtask's builds note every unit they use, fresh or not, from Cargo's JSON
//!   messages, in a ledger in target (xtask-sweep.txt). Any other build (by hand, rust-analyzer's) reads the fingerprints of all
//!   it uses and the libraries it links, which Windows' last-access time tells of where Windows keeps it: it does by itself on
//!   smaller volumes (NtfsDisableLastAccessUpdate; `fsutil behavior query disablelastaccess`). Where it doesn't, a unit xtask
//!   has never used is only ever taken by the next rule;
//! - it was made by another compiler than the one that made what xtask used last (Cargo's fingerprints say which, by a hash of
//!   its version), and nothing has used it since that one first built anything here: a new toolchain builds everything again;
//! - with --max-gb, what's left is still over that: incremental caches, then units, the least recently used first, and none used
//!   in the last hour, unless --now says to take those too (whatever Cargo isn't building in at that moment). With --now, too,
//!   every incremental session but each cache's newest goes, however recent.
//!
//! An incremental cache (incremental/<crate>-<id>) is only for compiling its crate again sooner, and losing one never has Cargo
//! build anything: one goes when its crate hasn't been compiled for N days, or was last by another compiler before this one came;
//! and of one that stays, only rustc's newest session is kept.
//!
//! A profile's folder Cargo is building in (its lock files are held) is left for next time, and while one's being swept, the sweep
//! holds them, so that Cargo waits. What's removed is listed in xtask-sweep.log beside the ledger.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::Result;

/// Has Cargo say on stdout which units each run used, for the ledger, while it renders diagnostics for people on stderr as ever.
pub const JSON: &str = "--message-format=json-render-diagnostics";
/// How long a unit nothing's used is kept, by default and after xtask's builds.
const DAYS: u64 = 7;
const DAY: u64 = 86_400;
const HOUR: u64 = 3_600;
const GB: f64 = (1u64 << 30) as f64;
const LEDGER: &str = "xtask-sweep.txt";
const LOG: &str = "xtask-sweep.log";
/// How long the ledger remembers a unit after it last saw it used.
const REMEMBERED: u64 = 120 * DAY;
const USAGE: &str = "cargo xtask sweep [--days N] [--max-gb N] [--now] [--dry-run]";

/// The units this run of xtask has seen its Cargo use: (profile folder, hash).
static SEEN: Mutex<Vec<(PathBuf, String)>> = Mutex::new(Vec::new());

/// The test programs this run of xtask has had its Cargo build, each with its package's folder, which Cargo runs it in.
static TESTS: Mutex<Vec<(PathBuf, PathBuf)>> = Mutex::new(Vec::new());

/// The test programs built so far, each with the folder to run it in: given once.
pub fn tests() -> Vec<(PathBuf, PathBuf)> {
    std::mem::take(&mut TESTS.lock().unwrap())
}

/// The test program a line of Cargo's JSON says was built, and its package's folder.
fn test(line: &str) -> Option<(PathBuf, PathBuf)> {
    let profile = &line[line.find("\"profile\":{")?..];
    let tests = profile[..profile.find('}')?].contains("\"test\":true");
    let exe = strings(line, "executable").into_iter().next().filter(|_| tests)?;
    let manifest = PathBuf::from(strings(line, "manifest_path").into_iter().next()?);
    Some((exe.into(), manifest.parent()?.to_path_buf()))
}

/// Takes note of the units a line of Cargo's JSON says were used, and of a test program it built.
pub fn note(line: &str) {
    TESTS.lock().unwrap().extend(test(line));
    let used = used(line);
    if !used.is_empty() {
        SEEN.lock().unwrap().extend(used);
    }
}

struct Options {
    days: u64,
    max_bytes: Option<u64>,
    dry_run: bool,
    /// After a build: a line if anything went, and nothing otherwise.
    quiet: bool,
    /// What was used within the hour may go too (--now): for when the disk is fuller than a rebuild is slow.
    recent: bool,
}

/// `cargo xtask sweep`.
pub fn task(rest: &[&str]) -> Result {
    let mut o = Options { days: DAYS, max_bytes: None, dry_run: false, quiet: false, recent: false };
    let mut args = rest.iter();
    while let Some(arg) = args.next() {
        match *arg {
            "--days" => o.days = args.next().and_then(|s| s.parse().ok()).filter(|&d| d >= 1).ok_or(format!("{USAGE}: --days takes a whole number of days, 1 at least"))?,
            "--max-gb" => o.max_bytes = Some(args.next().and_then(|s| s.parse::<f64>().ok()).filter(|g| *g >= 0.0).map(|g| (g * GB) as u64).ok_or(format!("{USAGE}: --max-gb takes a number of GB"))?),
            "--dry-run" => o.dry_run = true,
            "--now" => o.recent = true,
            other => return Err(format!("{USAGE}: no option {other:?}")),
        }
    }
    sweep(&o)
}

/// After one of xtask's builds: what it used goes in the ledger, and if it went well, the sweep; a failed sweep is only said.
pub fn after(ok: bool) {
    if !ok {
        // Only the ledger, then.
        if let Some(top) = target_dirs().first() {
            let path = top.join(LEDGER);
            let mut ledger = load(&path);
            record(&mut ledger, now());
            let _ = save(&path, &ledger);
        }
        return;
    }
    if let Err(e) = sweep(&Options { days: DAYS, max_bytes: None, dry_run: false, quiet: true, recent: false }) {
        println!("warning: sweeping target: {e}");
    }
}

// ---------------------------------------------------------------------------------------------
// What Cargo says it used

/// The (profile folder, hash) of each unit a line of Cargo's JSON says was used: what a compiler-artifact message's files are
/// (fresh or just built), and where a build-script-executed message's script wrote its output.
fn used(line: &str) -> Vec<(PathBuf, String)> {
    let paths = match strings(line, "reason").first().map(String::as_str) {
        Some("compiler-artifact") => [strings(line, "filenames"), strings(line, "executable")].concat(),
        Some("build-script-executed") => strings(line, "out_dir"),
        _ => return Vec::new(),
    };
    paths.iter().filter_map(|p| unit_of(Path::new(p))).collect()
}

/// The strings `key` has in a line of Cargo's JSON: one, or an array of them (and none for null). Keys are only ever found as
/// keys: a quote inside a string is escaped.
fn strings(line: &str, key: &str) -> Vec<String> {
    let Some(at) = line.find(&format!("\"{key}\":")) else { return Vec::new() };
    let mut rest = line[at + key.len() + 3..].trim_start();
    let array = rest.starts_with('[');
    if array {
        rest = &rest[1..];
    }
    let mut found = Vec::new();
    while let Some((text, after)) = rest.trim_start().strip_prefix('"').and_then(unquote) {
        found.push(text);
        match after.trim_start().strip_prefix(',') {
            Some(next) if array => rest = next,
            _ => break,
        }
    }
    found
}

/// A JSON string's text, from just after its opening quote, and what follows its closing one.
fn unquote(s: &str) -> Option<(String, &str)> {
    let mut text = String::new();
    let mut chars = s.char_indices();
    while let Some((at, c)) = chars.next() {
        match c {
            '"' => return Some((text, &s[at + 1..])),
            '\\' => match chars.next()?.1 {
                'n' => text.push('\n'),
                't' => text.push('\t'),
                'r' => text.push('\r'),
                'b' => text.push('\u{8}'),
                'f' => text.push('\u{c}'),
                'u' => {
                    let hex: String = chars.by_ref().take(4).map(|(_, c)| c).collect();
                    text.push(u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32).unwrap_or('\u{fffd}'));
                }
                other => text.push(other),
            },
            c => text.push(c),
        }
    }
    None
}

/// The hash in the name Cargo gave one of a unit's files or folders: `libpms-0123456789abcdef.rlib`, `pms-0123456789abcdef`.
/// (A path package's exe or DLL, on Windows, has none: it's built over the same file each time.)
fn hash_of(name: &str) -> Option<&str> {
    let stem = name.split('.').next()?;
    let (crate_name, hash) = stem.rsplit_once('-')?;
    (!crate_name.is_empty() && is_hash(hash)).then_some(hash)
}

/// Whether a name is a unit's hash and nothing else, as its folder's is since Cargo 1.100: `build/pms/0123456789abcdef`.
fn is_hash(name: &str) -> bool {
    name.len() == 16 && name.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// The profile folder and the unit's hash of something Cargo made in deps, build or examples.
fn unit_of(path: &Path) -> Option<(PathBuf, String)> {
    let parts: Vec<&std::ffi::OsStr> = path.iter().collect();
    (1..parts.len()).rev().find_map(|at| {
        let place = parts[at - 1].to_str()?;
        let name = parts[at].to_str()?;
        if at >= 2 && is_hash(name) && parts[at - 2] == "build" {
            return Some((parts[..at - 2].iter().collect(), name.to_string()));
        }
        let hash = hash_of(name)?;
        matches!(place, "deps" | "build" | "examples").then(|| (parts[..at - 1].iter().collect(), hash.to_string()))
    })
}

// ---------------------------------------------------------------------------------------------
// The ledger

/// When xtask's builds last used each unit they've used: (profile folder's key, hash) to unix seconds.
type Ledger = HashMap<(String, String), u64>;

/// A folder as the ledger knows it: Windows' paths are the same whatever their case.
fn key(path: &Path) -> String {
    path.to_string_lossy().replace('/', "\\").trim_end_matches('\\').to_lowercase()
}

fn load(path: &Path) -> Ledger {
    let text = fs::read_to_string(path).unwrap_or_default();
    text.lines()
        .filter_map(|line| {
            let mut parts = line.splitn(3, '\t');
            let (secs, hash, profile) = (parts.next()?.parse().ok()?, parts.next()?, parts.next()?);
            Some(((profile.to_string(), hash.to_string()), secs))
        })
        .collect()
}

fn save(path: &Path, ledger: &Ledger) -> std::io::Result<()> {
    let mut lines: Vec<String> = ledger.iter().map(|((profile, hash), secs)| format!("{secs}\t{hash}\t{profile}")).collect();
    lines.sort();
    let text = format!("# cargo xtask sweep: when xtask's builds last used each unit (unix seconds), its hash, and its profile's folder.\n{}\n", lines.join("\n"));
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, text)?;
    fs::rename(&tmp, path)
}

/// Puts what this run used in the ledger, as used now.
fn record(ledger: &mut Ledger, now: u64) {
    for (profile, hash) in SEEN.lock().unwrap().drain(..) {
        ledger.insert((key(&profile), hash), now);
    }
}

// ---------------------------------------------------------------------------------------------
// What's in target

/// The target folders: the one this xtask was built in (`target/release/xtask.exe`, by `cargo xtask`, so wherever
/// CARGO_TARGET_DIR or the config put it), the workspace's own target, where xtask puts the PIMPBOX's and PGO's, and the target
/// folders in those. Only what has Cargo's CACHEDIR.TAG, or, for the first two, a profile's folder in it.
fn target_dirs() -> Vec<PathBuf> {
    let mut tops: Vec<PathBuf> = Vec::new();
    if let Ok(exe) = std::env::current_exe()
        && let Some(target) = exe.parent().and_then(Path::parent)
    {
        tops.push(target.to_path_buf());
    }
    tops.push(crate::root().join("target"));
    // The workspace's target may be none of Cargo's (when CARGO_TARGET_DIR puts that elsewhere) and still hold the PIMPBOX's.
    let mut dirs: Vec<PathBuf> = Vec::new();
    for top in tops {
        let inner: Vec<PathBuf> = entries(&top).filter(|e| e.dir).map(|e| e.path).collect();
        for (n, dir) in std::iter::once(top).chain(inner).enumerate() {
            // Cargo tags only a folder it makes: one that another tool made first (rust-analyzer's check, after a clean) is
            // still Cargo's when a profile's folder is in it.
            let theirs = cargos(&dir) || (n == 0 && entries(&dir).any(|e| e.dir && a_profiles(&e.path)));
            if theirs && !dirs.iter().any(|d| key(d) == key(&dir)) {
                dirs.push(dir);
            }
        }
    }
    dirs
}

/// Whether `dir` is a target folder: Cargo marks each one it makes so.
fn cargos(dir: &Path) -> bool {
    fs::read(dir.join("CACHEDIR.TAG")).is_ok_and(|tag| tag.starts_with(b"Signature: 8a477f597d28d172789f06886806bc55"))
}

/// Whether `dir` is a profile's folder: it has Cargo's fingerprints in it, or the lock it builds under.
fn a_profiles(dir: &Path) -> bool {
    dir.join(".fingerprint").is_dir() || LOCKS.iter().any(|l| dir.join(l).is_file())
}

/// The profiles' folders in a target folder (`release`, `debug`, or under a target triple's).
fn profile_dirs(target: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for child in entries(target).filter(|e| e.dir) {
        if a_profiles(&child.path) {
            found.push(child.path);
        } else if !cargos(&child.path) {
            found.extend(entries(&child.path).filter(|e| e.dir && a_profiles(&e.path)).map(|e| e.path));
        }
    }
    found
}

/// One thing in a folder, with what listing the folder says of it (which opens nothing, so changes no last-access time).
struct Entry {
    path: PathBuf,
    name: String,
    dir: bool,
    modified: u64,
    accessed: u64,
    created: u64,
    len: u64,
}

/// What's in `dir`, but links and junctions, which aren't Cargo's and aren't followed.
fn entries(dir: &Path) -> impl Iterator<Item = Entry> {
    fs::read_dir(dir).into_iter().flatten().flatten().filter_map(|e| {
        let kind = e.file_type().ok()?;
        let md = e.metadata().ok()?;
        (!kind.is_symlink()).then(|| Entry {
            name: e.file_name().to_string_lossy().into_owned(),
            path: e.path(),
            dir: kind.is_dir(),
            modified: secs(md.modified()),
            accessed: secs(md.accessed()),
            created: secs(md.created()),
            len: md.len(),
        })
    })
}

fn secs(t: std::io::Result<SystemTime>) -> u64 {
    t.ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs())
}

fn now() -> u64 {
    secs(Ok(SystemTime::now()))
}

/// When a file was last used, as far as can be told: written, or read where Windows keeps that. Not a folder's last access,
/// which is only that something listed it (the sweep itself, measuring it).
fn used_at(e: &Entry, atime: bool) -> u64 {
    if atime && !e.dir { e.modified.max(e.accessed) } else { e.modified }
}

/// Whether Windows keeps files' last-access times (NtfsDisableLastAccessUpdate's lowest bit clear; its top one only says whether
/// Windows chose, by the volume's size, or somebody did). If it can't be told, it's taken that it doesn't.
fn last_access_kept() -> bool {
    use windows::Win32::Foundation::ERROR_SUCCESS;
    use windows::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RegGetValueW};
    let (mut value, mut size) = (0u32, 4u32);
    let got = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, windows::core::w!("SYSTEM\\CurrentControlSet\\Control\\FileSystem"), windows::core::w!("NtfsDisableLastAccessUpdate"), RRF_RT_REG_DWORD, None, Some(&mut value as *mut u32 as _), Some(&mut size)) };
    got == ERROR_SUCCESS && value & 1 == 0
}

/// One of Cargo's units in a profile's folder: all there that's named with its hash.
struct Unit {
    profile: usize,
    hash: String,
    /// What the log calls it: its fingerprint's folder, or its first file.
    name: String,
    fingerprint: Option<PathBuf>,
    /// Its files in deps and examples, and its folders in build.
    rest: Vec<PathBuf>,
    /// The folder of its own that all of it is in, since Cargo 1.100: gone once it's empty, and its package's after its last.
    folder: Option<PathBuf>,
    /// When it was last used, as its files tell.
    touched: u64,
    /// When its fingerprint was made: when it was first built.
    created: u64,
}

fn units(profile: usize, dir: &Path, atime: bool) -> Vec<Unit> {
    let mut by: HashMap<String, Unit> = HashMap::new();
    fn unit<'a>(by: &'a mut HashMap<String, Unit>, profile: usize, hash: &str, name: &str) -> &'a mut Unit {
        by.entry(hash.to_string()).or_insert_with(|| Unit { profile, hash: hash.to_string(), name: name.to_string(), fingerprint: None, rest: Vec::new(), folder: None, touched: 0, created: 0 })
    }
    for e in entries(&dir.join(".fingerprint")).filter(|e| e.dir) {
        let Some(hash) = hash_of(&e.name) else { continue };
        let u = unit(&mut by, profile, hash, &e.name);
        u.name.clone_from(&e.name);
        u.created = e.created;
        u.touched = u.touched.max(e.modified);
        // Cargo reads the fingerprint itself (lib-pms) each time it's asked whether the unit's fresh, and the .json beside it only to
        // say why it isn't; the sweep reads that, so its last access says nothing.
        for f in entries(&e.path) {
            u.touched = u.touched.max(used_at(&f, atime && !f.name.ends_with(".json")));
        }
        u.fingerprint = Some(e.path);
    }
    for place in ["deps", "examples"] {
        for e in entries(&dir.join(place)).filter(|e| !e.dir) {
            let Some(hash) = hash_of(&e.name) else { continue };
            let u = unit(&mut by, profile, hash, &e.name);
            u.touched = u.touched.max(used_at(&e, atime));
            u.rest.push(e.path);
        }
    }
    for e in entries(&dir.join("build")).filter(|e| e.dir) {
        let Some(hash) = hash_of(&e.name) else {
            // A package's, then, with a folder for each of its units: its fingerprint, what it made (out) and what its script said (run).
            for own in entries(&e.path).filter(|o| o.dir && is_hash(&o.name)) {
                let u = unit(&mut by, profile, &own.name, &format!("{}-{}", e.name, own.name));
                u.touched = u.touched.max(own.modified);
                for part in entries(&own.path) {
                    let prints = part.dir && part.name == "fingerprint";
                    u.touched = u.touched.max(used_at(&part, atime));
                    for f in entries(&part.path) {
                        u.touched = u.touched.max(used_at(&f, atime && !(prints && f.name.ends_with(".json"))));
                    }
                    if prints {
                        u.created = part.created;
                        u.fingerprint = Some(part.path);
                    } else {
                        u.rest.push(part.path);
                    }
                }
                u.folder = Some(own.path);
            }
            continue;
        };
        let u = unit(&mut by, profile, hash, &e.name);
        u.touched = u.touched.max(e.modified);
        for f in entries(&e.path) {
            u.touched = u.touched.max(used_at(&f, atime));
        }
        u.rest.push(e.path);
    }
    by.into_values().collect()
}

/// Which compiler made a unit, as its fingerprint says: `{"rustc":<a hash of its version>,...`.
fn unit_compiler(fingerprint: &Path) -> Option<u64> {
    let json = entries(fingerprint).find(|e| e.name.ends_with(".json"))?;
    let mut head = [0u8; 48];
    let n = fs::File::open(&json.path).and_then(|mut f| f.read(&mut head)).ok()?;
    fingerprint_compiler(&String::from_utf8_lossy(&head[..n]))
}

fn fingerprint_compiler(json: &str) -> Option<u64> {
    json.strip_prefix("{\"rustc\":")?.split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()
}

/// One of rustc's incremental caches: a crate's, compiled one way (incremental/<crate>-<id>), with its sessions.
struct Cache {
    profile: usize,
    dir: PathBuf,
    name: String,
    /// When its crate was last compiled.
    touched: u64,
    created: u64,
    newest: Option<PathBuf>,
    /// The sessions before the newest, more than an hour old, each with its lock, which goes first: if it can't (a rustc has it),
    /// neither does the session.
    older: Vec<(PathBuf, Option<PathBuf>)>,
}

fn caches(profile: usize, dir: &Path, now: u64, spared: u64) -> Vec<Cache> {
    let mut found = Vec::new();
    for e in entries(&dir.join("incremental")).filter(|e| e.dir) {
        let inside: Vec<Entry> = entries(&e.path).filter(|s| s.name.starts_with("s-")).collect();
        let sessions: Vec<&Entry> = inside.iter().filter(|s| s.dir).collect();
        let newest = sessions.iter().max_by_key(|s| s.modified);
        let touched = sessions.iter().map(|s| s.modified).max().unwrap_or(0).max(e.modified);
        let older = sessions
            .iter()
            .filter(|s| newest.is_some_and(|n| n.path != s.path) && s.modified + spared <= now)
            .map(|s| {
                // s-<time>-<random>-<hash or "working">, and its lock s-<time>-<random>.lock.
                let lock = s.name.splitn(4, '-').take(3).collect::<Vec<_>>().join("-") + ".lock";
                (s.path.clone(), inside.iter().find(|l| !l.dir && l.name == lock).map(|l| l.path.clone()))
            })
            .collect();
        found.push(Cache { profile, name: e.name.clone(), touched, created: e.created, newest: newest.map(|n| n.path.clone()), older, dir: e.path });
    }
    found
}

/// Which compiler wrote an incremental session: its dep-graph.bin begins with "RSIC", a format number, and the length and text of
/// rustc's version.
fn session_compiler(head: &[u8]) -> Option<String> {
    let rest = head.strip_prefix(b"RSIC")?;
    let len = *rest.get(2)? as usize;
    String::from_utf8(rest.get(3..3 + len)?.to_vec()).ok()
}

fn cache_compiler(session: &Path) -> Option<String> {
    let mut head = [0u8; 300];
    let n = fs::File::open(session.join("dep-graph.bin")).and_then(|mut f| f.read(&mut head)).ok()?;
    session_compiler(&head[..n])
}

// ---------------------------------------------------------------------------------------------
// What goes

#[derive(Clone, Copy, PartialEq, Debug)]
enum Why {
    Unused,
    Compiler,
    Cap,
}

/// Whether a unit goes, by when it was last used (`last`, by its files and the ledger), whether xtask's builds have ever used it
/// (`known`), whether last-access times are kept (`atime`), and whether another compiler made it before this one came
/// (`superseded`, from `superseded`).
fn verdict(last: u64, known: bool, atime: bool, cutoff: u64, superseded: bool) -> Option<Why> {
    if superseded {
        Some(Why::Compiler)
    } else if (known || atime) && last < cutoff {
        Some(Why::Unused)
    } else {
        None
    }
}

/// Which of `items` (each its first build and last use) another compiler than `current` made, and nothing used after `current`
/// first made anything. `made_by` says which compiler made one, which reads a file, so it's asked as little as can be: of the
/// oldest first, up to the first of `current`'s. If `current` made none, there's no telling when it came, and none go.
fn superseded<T: PartialEq>(items: &[(u64, u64)], current: &T, mut made_by: impl FnMut(usize) -> Option<T>) -> Vec<usize> {
    let mut order: Vec<usize> = (0..items.len()).collect();
    order.sort_by_key(|&i| items[i].0);
    let mut other: Vec<usize> = Vec::new();
    for i in order {
        match made_by(i) {
            Some(c) if c == *current => {
                let since = items[i].0;
                return other.into_iter().filter(|&j| items[j].1 < since).collect();
            }
            Some(_) => other.push(i),
            None => {}
        }
    }
    Vec::new()
}

/// Something that goes, and why.
struct Doomed {
    /// Which of the units it is, if it's one (not an incremental cache).
    unit: Option<usize>,
    profile: usize,
    name: String,
    /// The order it goes in: a unit's fingerprint first.
    paths: Vec<PathBuf>,
    /// A folder that held only those, to go once it's empty.
    folder: Option<PathBuf>,
    why: Why,
    last: u64,
}

#[derive(Default)]
struct Tally {
    units: usize,
    caches: usize,
    bytes: u64,
    unused: usize,
    compiler: usize,
    cap: usize,
    sessions: usize,
    failed: usize,
}

fn sweep(o: &Options) -> Result {
    let started = std::time::Instant::now();
    let now = now();
    let spared = if o.recent { 0 } else { HOUR };
    let tops = target_dirs();
    let Some(home) = tops.first() else {
        if !o.quiet {
            println!("no target folder to sweep");
        }
        return Ok(());
    };
    let ledger_path = home.join(LEDGER);
    let mut ledger = load(&ledger_path);
    record(&mut ledger, now);
    let atime = last_access_kept();
    let cutoff = now.saturating_sub(o.days * DAY);

    // Each profile's folder, held against Cargo while it's swept; one it's building in is left.
    let (mut profiles, mut held, mut busy) = (Vec::new(), Vec::new(), Vec::new());
    for top in &tops {
        for dir in profile_dirs(top) {
            match hold(&dir) {
                Some(locks) => {
                    held.extend(locks);
                    profiles.push(dir);
                }
                None => busy.push(dir),
            }
        }
    }
    let keys: Vec<String> = profiles.iter().map(|p| key(p)).collect();
    let units: Vec<Unit> = profiles.iter().enumerate().flat_map(|(i, p)| units(i, p, atime)).collect();
    let caches: Vec<Cache> = profiles.iter().enumerate().flat_map(|(i, p)| caches(i, p, now, spared)).collect();
    let seen = |u: &Unit| ledger.get(&(keys[u.profile].clone(), u.hash.clone())).copied();
    let last = |u: &Unit| u.touched.max(seen(u).unwrap_or(0));

    // The compiler now: the one that made what xtask's latest build used, or failing that, what was used last.
    let latest = units.iter().filter_map(seen).max();
    let mut by_use: Vec<&Unit> = units.iter().filter(|u| u.fingerprint.is_some()).collect();
    by_use.sort_by_key(|u| (latest.is_some() && seen(u) == latest, last(u)));
    let current = by_use.iter().rev().find_map(|u| unit_compiler(u.fingerprint.as_ref()?));
    let old_units: HashSet<usize> = match current {
        Some(current) => {
            let items: Vec<(u64, u64)> = units.iter().map(|u| (u.created, last(u))).collect();
            superseded(&items, &current, |i| unit_compiler(units[i].fingerprint.as_ref()?)).into_iter().collect()
        }
        None => HashSet::new(),
    };
    let newest_cache = caches.iter().filter(|c| c.newest.is_some()).max_by_key(|c| c.touched);
    let old_caches: HashSet<usize> = match newest_cache.and_then(|c| cache_compiler(c.newest.as_ref()?)) {
        Some(current) => {
            let items: Vec<(u64, u64)> = caches.iter().map(|c| (c.created, c.touched)).collect();
            superseded(&items, &current, |i| cache_compiler(caches[i].newest.as_ref()?)).into_iter().collect()
        }
        None => HashSet::new(),
    };

    let unit_doomed = |i: usize, why: Why| {
        let u = &units[i];
        Doomed { unit: Some(i), profile: u.profile, name: u.name.clone(), paths: u.fingerprint.iter().chain(&u.rest).cloned().collect(), folder: u.folder.clone(), why, last: last(u) }
    };
    let cache_doomed = |c: &Cache, why: Why| Doomed { unit: None, profile: c.profile, name: format!("incremental\\{}", c.name), paths: vec![c.dir.clone()], folder: None, why, last: c.touched };
    let mut doomed = Vec::new();
    let mut kept_units = Vec::new();
    for (i, u) in units.iter().enumerate() {
        match verdict(last(u), seen(u).is_some(), atime, cutoff, old_units.contains(&i)) {
            Some(why) => doomed.push(unit_doomed(i, why)),
            None => kept_units.push(i),
        }
    }
    let mut kept_caches: Vec<&Cache> = Vec::new();
    for (i, c) in caches.iter().enumerate() {
        let why = if old_caches.contains(&i) { Some(Why::Compiler) } else { (c.touched < cutoff).then_some(Why::Unused) };
        match why {
            Some(why) => doomed.push(cache_doomed(c, why)),
            None => kept_caches.push(c),
        }
    }

    let mut tally = Tally::default();
    let (mut log, mut gone) = (Vec::new(), HashSet::new());
    for d in &doomed {
        if go(d, o.dry_run, &profiles, home, &mut tally, &mut log) {
            gone.extend(d.unit);
        }
    }
    // Rustc's older sessions in the caches that stay.
    for c in &kept_caches {
        for (session, lock) in &c.older {
            if o.dry_run || lock.as_ref().is_none_or(|l| fs::remove_file(l).is_ok()) {
                let size = size(session);
                let line = format!("{} ({}): an older session of rustc's", session.display(), bytes(size));
                if o.dry_run {
                    println!("would remove {line}");
                } else if fs::remove_dir_all(session).is_ok() {
                    log.push(format!("removed {line}"));
                } else {
                    continue;
                }
                tally.bytes += size;
                tally.sessions += 1;
            }
        }
    }

    // Over the cap: incremental caches, then units, the least recently used first, but none used in the last hour.
    if let Some(max) = o.max_bytes {
        let outermost = tops.iter().filter(|t| !tops.iter().any(|o| key(t).starts_with(&(key(o) + "\\"))));
        let mut total: u64 = outermost.map(|t| size(t)).sum();
        if o.dry_run {
            total = total.saturating_sub(tally.bytes);
        }
        let mut more: Vec<Doomed> = kept_caches.iter().map(|c| cache_doomed(c, Why::Cap)).collect();
        more.sort_by_key(|d| d.last);
        let mut by_use: Vec<Doomed> = kept_units.iter().map(|&i| unit_doomed(i, Why::Cap)).collect();
        by_use.sort_by_key(|d| d.last);
        more.extend(by_use);
        for d in more.iter().filter(|d| d.last + spared <= now) {
            if total <= max {
                break;
            }
            let before = tally.bytes;
            if go(d, o.dry_run, &profiles, home, &mut tally, &mut log) {
                gone.extend(d.unit);
            }
            total = total.saturating_sub(tally.bytes - before);
        }
        if !o.quiet {
            println!("target holds {} now, of {} at most{}", bytes(total), bytes(max), if total > max && !o.recent { ": what's left was used within the hour (--now takes that too)" } else { "" });
        }
    }
    drop(held);

    if !o.dry_run {
        // The ledger forgets what's gone, and what it hasn't seen used for long.
        let present: HashSet<(String, String)> = units.iter().enumerate().filter(|(i, _)| !gone.contains(i)).map(|(_, u)| (keys[u.profile].clone(), u.hash.clone())).collect();
        ledger.retain(|k, secs| *secs + REMEMBERED > now && (!keys.contains(&k.0) || present.contains(k)));
        save(&ledger_path, &ledger).map_err(|e| format!("{}: {e}", ledger_path.display()))?;
        if !log.is_empty() {
            write_log(&home.join(LOG), now, &log);
        }
    }

    let reasons = [(tally.unused, format!("unused for {} days", o.days)), (tally.compiler, "made by an older compiler".into()), (tally.cap, "over the cap".into()), (tally.sessions, "old incremental sessions".into())];
    let reasons: Vec<String> = reasons.iter().filter(|(n, _)| *n > 0).map(|(n, why)| format!("{n} {why}")).collect();
    let all = tally.units + tally.caches + tally.sessions;
    if o.quiet {
        if all > 0 {
            println!("swept target: {all} of Cargo's leftovers, {} ({}; listed in {})", bytes(tally.bytes), reasons.join(", "), home.join(LOG).display());
        }
        return Ok(());
    }
    println!(
        "{} {all} of Cargo's leftovers, {}{}; kept {} units and {} incremental caches, in {} profiles' folders ({:.2} s)",
        if o.dry_run { "would remove" } else { "removed" },
        bytes(tally.bytes),
        if reasons.is_empty() { String::new() } else { format!(": {}", reasons.join(", ")) },
        units.len() - tally.units,
        caches.len() - tally.caches,
        profiles.len(),
        started.elapsed().as_secs_f64()
    );
    if !atime {
        println!("(Windows keeps no last-access times here, so a unit only builds other than xtask's have used is only removed when an older compiler made it)");
    }
    if tally.failed > 0 {
        println!("{} couldn't all be removed (in use?)", tally.failed);
    }
    for dir in busy {
        println!("{} is being built in: left for next time", dir.display());
    }
    Ok(())
}

/// Removes what's doomed (or, for a dry run, says what would be), and counts it: whether any of it went.
fn go(d: &Doomed, dry_run: bool, profiles: &[PathBuf], home: &Path, tally: &mut Tally, log: &mut Vec<String>) -> bool {
    let size: u64 = d.paths.iter().map(|p| size(p)).sum();
    let place = profiles[d.profile].strip_prefix(home.parent().unwrap_or(home)).unwrap_or(&profiles[d.profile]).display().to_string();
    let why = match d.why {
        Why::Unused => format!("last used {}", ago(d.last)),
        Why::Compiler => "made by an older compiler".into(),
        Why::Cap => format!("over the cap, last used {}", ago(d.last)),
    };
    let line = format!("{place}\\{} ({} {}, {}): {why}", d.name, d.paths.len(), if d.paths.len() == 1 { "item" } else { "items" }, bytes(size));
    if dry_run {
        println!("would remove {line}");
    } else {
        // Its fingerprint first: if that can't go, nothing does, so that Cargo never takes for built what's half gone.
        let mut gone = 0;
        for (n, path) in d.paths.iter().enumerate() {
            if remove(path).is_ok() {
                gone += 1;
            } else if n == 0 {
                break;
            }
        }
        if gone < d.paths.len() {
            tally.failed += 1;
        }
        // Only ever an empty one goes so: the unit's, then its package's.
        if let Some(folder) = &d.folder
            && fs::remove_dir(folder).is_ok()
            && let Some(package) = folder.parent()
        {
            let _ = fs::remove_dir(package);
        }
        if gone == 0 {
            return false;
        }
        log.push(format!("removed {line}"));
    }
    if d.unit.is_some() {
        tally.units += 1;
    } else {
        tally.caches += 1;
    }
    tally.bytes += size;
    match d.why {
        Why::Unused => tally.unused += 1,
        Why::Compiler => tally.compiler += 1,
        Why::Cap => tally.cap += 1,
    }
    true
}

/// The locks Cargo builds in a profile's folder under: older ones' first, then those for what's built and for what's copied up from it.
const LOCKS: [&str; 3] = [".cargo-lock", ".cargo-build-lock", ".cargo-artifact-lock"];

/// Holds a profile's folder as Cargo does while it builds there, so that it waits while it's swept: its lock files, those there
/// are. None if Cargo holds one now.
fn hold(profile: &Path) -> Option<Vec<fs::File>> {
    let mut held = Vec::new();
    for name in LOCKS {
        let path = profile.join(name);
        if path.exists() {
            let file = fs::OpenOptions::new().read(true).write(true).open(&path).ok()?;
            file.try_lock().ok()?;
            held.push(file);
        }
    }
    Some(held)
}

fn remove(path: &Path) -> std::io::Result<()> {
    let md = fs::symlink_metadata(path)?;
    if md.file_type().is_symlink() {
        Err(std::io::Error::other("a link: not Cargo's"))
    } else if md.is_dir() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    }
}

/// What `path` takes, all that's in it if it's a folder (links not followed).
fn size(path: &Path) -> u64 {
    match fs::symlink_metadata(path) {
        Ok(md) if md.is_dir() && !md.file_type().is_symlink() => entries(path).map(|e| if e.dir { size(&e.path) } else { e.len }).sum(),
        Ok(md) => md.len(),
        Err(_) => 0,
    }
}

/// Adds to the log of what's been removed, which keeps to a megabyte or so: the older half goes when it's over.
fn write_log(path: &Path, now: u64, lines: &[String]) {
    let mut text = fs::read_to_string(path).unwrap_or_default();
    if text.len() > 1 << 20 {
        let half = text.len() / 2;
        text = text[half..].split_once('\n').map_or(String::new(), |(_, rest)| rest.to_string());
    }
    let when = date(now);
    for line in lines {
        text.push_str(&format!("{when} {line}\n"));
    }
    let _ = fs::File::create(path).and_then(|mut f| f.write_all(text.as_bytes()));
}

fn ago(secs: u64) -> String {
    let days = now().saturating_sub(secs) / DAY;
    match (secs, days) {
        (0, _) => "never, that can be told".into(),
        (_, 0) => "today".into(),
        (_, 1) => "a day ago".into(),
        (_, n) => format!("{n} days ago"),
    }
}

fn bytes(n: u64) -> String {
    let n = n as f64;
    if n >= GB {
        format!("{:.2} GB", n / GB)
    } else if n >= (1 << 20) as f64 {
        format!("{:.1} MB", n / (1 << 20) as f64)
    } else {
        format!("{:.0} KB", n / 1024.0)
    }
}

/// A unix time as a date and time, UTC.
fn date(secs: u64) -> String {
    let z = (secs / DAY) as i64 + 719_468;
    let (era, doe) = (z.div_euclid(146_097), z.rem_euclid(146_097));
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year}-{month:02}-{day:02} {:02}:{:02} UTC", secs % DAY / HOUR, secs % HOUR / 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tests_built_are_told_from_the_rest() {
        let built = |test: bool, exe: &str| format!(r#"{{"reason":"compiler-artifact","manifest_path":"C:\\W\\pms-skate\\Cargo.toml","target":{{"kind":["lib"],"test":true}},"profile":{{"opt_level":"3","test":{test}}},"filenames":[],"executable":{exe},"fresh":true}}"#);
        let exe = r#""C:\\W\\target\\release\\deps\\pms_skate-0011223344556677.exe""#;
        assert_eq!(test(&built(true, exe)), Some((r"C:\W\target\release\deps\pms_skate-0011223344556677.exe".into(), r"C:\W\pms-skate".into())));
        // A program built to be run, not a test; and a test clippy read, with nothing built.
        assert_eq!(test(&built(false, exe)), None);
        assert_eq!(test(&built(true, "null")), None);
    }

    #[test]
    fn hashes_are_found_in_cargos_names() {
        assert_eq!(hash_of("libpms_lang-0123456789abcdef.rlib"), Some("0123456789abcdef"));
        assert_eq!(hash_of("pms-0123456789abcdef.dll.lib"), Some("0123456789abcdef"));
        assert_eq!(hash_of("windows-core-0123456789abcdef"), Some("0123456789abcdef"));
        // A path package's exe has none, nor has rustc's own scratch, an incremental cache (base 36), or a hash in capitals.
        assert_eq!(hash_of("pmsd.exe"), None);
        assert_eq!(hash_of("rmeta1evJ2U"), None);
        assert_eq!(hash_of("pms-2gkia6bttukmk"), None);
        assert_eq!(hash_of("pms-0123456789ABCDEF.d"), None);
        assert_eq!(hash_of("-0123456789abcdef"), None);
    }

    #[test]
    fn cargos_messages_say_which_units_were_used() {
        let artifact = r#"{"reason":"compiler-artifact","package_id":"registry+https://github.com/rust-lang/crates.io-index#windows@0.62.2","manifest_path":"C:\\Users\\U\\.cargo\\registry\\src\\index.crates.io-1949cf8c6b5b557f\\windows-0.62.2\\Cargo.toml","target":{"kind":["lib"],"crate_types":["lib"],"name":"windows","src_path":"C:\\Users\\U\\.cargo\\registry\\src\\index.crates.io-1949cf8c6b5b557f\\windows-0.62.2\\src\\lib.rs","edition":"2021","doc":true,"doctest":false,"test":false},"profile":{"opt_level":"3","debuginfo":2,"debug_assertions":false,"overflow_checks":false,"test":false},"features":["std"],"filenames":["C:\\W\\target\\release\\deps\\libwindows-64fe7b4e011ba1c4.rlib","C:\\W\\target\\release\\deps\\libwindows-64fe7b4e011ba1c4.rmeta"],"executable":null,"fresh":true}"#;
        let profile = PathBuf::from(r"C:\W\target\release");
        assert_eq!(used(artifact), vec![(profile.clone(), "64fe7b4e011ba1c4".to_string()), (profile.clone(), "64fe7b4e011ba1c4".to_string())]);
        // A path package's exe is uplifted, hashless: a test's isn't.
        let bin = r#"{"reason":"compiler-artifact","filenames":["C:\\W\\target\\release\\pmsd.exe","C:\\W\\target\\release\\pmsd.pdb"],"executable":"C:\\W\\target\\release\\pmsd.exe","fresh":false}"#;
        assert_eq!(used(bin), vec![]);
        let test = r#"{"reason":"compiler-artifact","filenames":["C:\\W\\target\\release\\deps\\pms-0011223344556677.exe"],"executable":"C:\\W\\target\\release\\deps\\pms-0011223344556677.exe","fresh":true}"#;
        assert_eq!(used(test).len(), 2);
        // A build script, compiled and run: two units.
        let script = r#"{"reason":"compiler-artifact","filenames":["C:\\W\\target\\release\\build\\pms-res-aaaaaaaaaaaaaaaa\\build_script_build-aaaaaaaaaaaaaaaa.exe"],"executable":null,"fresh":true}"#;
        assert_eq!(used(script), vec![(profile.clone(), "aaaaaaaaaaaaaaaa".to_string())]);
        let ran = r#"{"reason":"build-script-executed","package_id":"path+file:///C:/W/pms-res#0.1.9","linked_libs":[],"linked_paths":[],"cfgs":[],"env":[],"out_dir":"C:\\W\\target\\release\\build\\pms-res-bbbbbbbbbbbbbbbb\\out"}"#;
        assert_eq!(used(ran), vec![(profile.clone(), "bbbbbbbbbbbbbbbb".to_string())]);
        let example = r#"{"reason":"compiler-artifact","filenames":["C:\\W\\target\\release\\examples\\hold_mic-cccccccccccccccc.exe"],"executable":"C:\\W\\target\\release\\examples\\hold_mic-cccccccccccccccc.exe","fresh":true}"#;
        assert_eq!(used(example)[0], (profile.clone(), "cccccccccccccccc".to_string()));
        // What isn't a unit's, and what's escaped.
        assert_eq!(used(r#"{"reason":"build-finished","success":true}"#), vec![]);
        assert_eq!(strings(r#"{"a":["x\"y","\u0041\\b"],"b":null}"#, "a"), vec!["x\"y".to_string(), "A\\b".to_string()]);
        assert_eq!(strings(r#"{"a":["x"],"b":null}"#, "b"), Vec::<String>::new());
    }

    #[test]
    fn units_with_a_folder_each_are_known_by_it() {
        let profile = PathBuf::from(r"C:\W\target\release");
        // As Cargo says them, a slash and all.
        let lib = r#"{"reason":"compiler-artifact","filenames":["C:\\W\\target\\release\\libpms_spawn.rlib","C:\\W\\target\\release\\build\\pms-spawn/5ee58df759a6af6f\\out\\libpms_spawn-5ee58df759a6af6f.rmeta"],"executable":null,"fresh":true}"#;
        assert_eq!(used(lib), vec![(profile.clone(), "5ee58df759a6af6f".to_string())]);
        let ran = r#"{"reason":"build-script-executed","out_dir":"C:\\W\\target\\release\\build\\pms/44b45fe54a33b363\\out"}"#;
        assert_eq!(used(ran), vec![(profile, "44b45fe54a33b363".to_string())]);
        assert!(is_hash("0123456789abcdef"));
        assert!(!is_hash("0123456789abcde") && !is_hash("0123456789ABCDEF") && !is_hash("windows-core-0.62"));
    }

    #[test]
    fn a_unit_goes_whole_however_cargo_lays_it_out() {
        let top = std::env::temp_dir().join(format!("xtask-sweep-units-{}", std::process::id()));
        let dir = top.join("release");
        let files = [
            // Two of one package's, a folder each, and another package's one.
            "build/pms/0123456789abcdef/fingerprint/lib-pms",
            "build/pms/0123456789abcdef/fingerprint/lib-pms.json",
            "build/pms/0123456789abcdef/out/libpms-0123456789abcdef.rlib",
            "build/pms/fedcba9876543210/fingerprint/lib-pms.json",
            "build/adler2/00000000000000aa/fingerprint/lib-adler2.json",
            "build/adler2/00000000000000aa/run/output",
            // One as an older Cargo leaves it.
            ".fingerprint/syn-00000000000000bb/lib-syn.json",
            "deps/libsyn-00000000000000bb.rlib",
            "build/syn-00000000000000bb/output",
            // And none of Cargo's units.
            "build/notes/kept.txt",
            "pmsd.exe",
        ];
        for f in files {
            let path = dir.join(f);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, r#"{"rustc":7,"features":"[]"}"#).unwrap();
        }
        assert_eq!(profile_dirs(&top), vec![dir.clone()]);
        let mut found = units(0, &dir, false);
        found.sort_by(|a, b| a.hash.cmp(&b.hash));
        let hashes: Vec<&str> = found.iter().map(|u| u.hash.as_str()).collect();
        assert_eq!(hashes, ["00000000000000aa", "00000000000000bb", "0123456789abcdef", "fedcba9876543210"]);
        assert!(found.iter().all(|u| u.touched > 0 && u.created > 0 && unit_compiler(u.fingerprint.as_ref().unwrap()) == Some(7)));
        assert_eq!((found[1].rest.len(), found[1].folder.is_some()), (2, false));
        assert_eq!((found[2].rest.len(), found[2].name.as_str()), (1, "pms-0123456789abcdef"));
        // All but one of pms's go: its package's folder stays for the other, and adler2's, empty, doesn't.
        let mut tally = Tally::default();
        for u in &found[..3] {
            let d = Doomed { unit: Some(0), profile: 0, name: u.name.clone(), paths: u.fingerprint.iter().chain(&u.rest).cloned().collect(), folder: u.folder.clone(), why: Why::Cap, last: 0 };
            assert!(go(&d, false, std::slice::from_ref(&dir), &top, &mut tally, &mut Vec::new()));
        }
        assert_eq!((tally.units, tally.failed), (3, 0));
        let there = |f: &str| dir.join(f).exists();
        assert!(!there("build/adler2") && !there("build/pms/0123456789abcdef") && !there("deps/libsyn-00000000000000bb.rlib") && !there(".fingerprint/syn-00000000000000bb"));
        assert!(there("build/pms/fedcba9876543210/fingerprint/lib-pms.json") && there("build/notes/kept.txt") && there("pmsd.exe"));
        // Taken away by exact names.
        for f in ["build/pms/fedcba9876543210/fingerprint/lib-pms.json", "build/notes/kept.txt", "pmsd.exe"] {
            fs::remove_file(dir.join(f)).unwrap();
        }
        for d in ["build/pms/fedcba9876543210/fingerprint", "build/pms/fedcba9876543210", "build/pms", "build/notes", "build", "deps", ".fingerprint", "."] {
            fs::remove_dir(dir.join(d)).unwrap();
        }
        fs::remove_dir(&top).unwrap();
    }

    #[test]
    fn the_ledger_keeps_what_it_was_given() {
        let path = std::env::temp_dir().join(format!("xtask-sweep-test-{}.txt", std::process::id()));
        let mut ledger = Ledger::new();
        ledger.insert((key(Path::new(r"C:\W\Target\release\")), "0123456789abcdef".into()), 1_700_000_000);
        save(&path, &ledger).unwrap();
        let back = load(&path);
        let _ = fs::remove_file(&path);
        assert_eq!(back.get(&(r"c:\w\target\release".to_string(), "0123456789abcdef".to_string())), Some(&1_700_000_000));
    }

    #[test]
    fn what_nothing_used_for_long_goes() {
        let cutoff = 1_000;
        // Used since the cutoff: stays, however it's known.
        assert_eq!(verdict(1_500, true, true, cutoff, false), None);
        assert_eq!(verdict(1_500, false, false, cutoff, false), None);
        // Not since: goes if xtask's builds have used it, or last-access times say nothing else has.
        assert_eq!(verdict(500, true, false, cutoff, false), Some(Why::Unused));
        assert_eq!(verdict(500, false, true, cutoff, false), Some(Why::Unused));
        // Without last-access times, one only other builds used can't be told from one nothing did: it stays.
        assert_eq!(verdict(500, false, false, cutoff, false), None);
        // Another compiler's, from before this one came, goes however recent.
        assert_eq!(verdict(1_500, false, false, cutoff, true), Some(Why::Compiler));
    }

    #[test]
    fn what_an_older_compiler_made_goes_once_the_new_one_came() {
        // (first built, last used), and which compiler: the new one, "b", first built at 100.
        let items = [(10, 50), (100, 200), (20, 150), (30, 90), (150, 160), (40, 60)];
        let by = ["a", "b", "a", "x", "b", "?"];
        let mut asked = Vec::new();
        let mut old = superseded(&items, &"b", |i| {
            asked.push(i);
            (by[i] != "?").then_some(by[i])
        });
        old.sort();
        // a's last used before b came, and x's; not a's used since (2), nor the unknown one (5), nor b's.
        assert_eq!(old, vec![0, 3]);
        // Asked oldest first, and only up to b's first.
        assert_eq!(asked, vec![0, 2, 3, 5, 1]);
        // If the new one made nothing here, nothing goes.
        assert_eq!(superseded(&items, &"z", |i| Some(by[i])), Vec::<usize>::new());
    }

    #[test]
    fn compilers_are_read_from_fingerprints_and_sessions() {
        assert_eq!(fingerprint_compiler(r#"{"rustc":222933465615791797,"features":"[]""#), Some(222933465615791797));
        assert_eq!(fingerprint_compiler(r#"{"features":"[]","rustc":1}"#), None);
        let mut head = b"RSIC\0\0".to_vec();
        let version = "1.99.1 (58cf8f9c3 2026-10-13)";
        head.push(version.len() as u8);
        head.extend_from_slice(version.as_bytes());
        head.extend_from_slice(&[0xbd, 8, 99]);
        assert_eq!(session_compiler(&head).as_deref(), Some(version));
        assert_eq!(session_compiler(b"RSIC\0\0\x40short"), None);
        assert_eq!(session_compiler(b"not one"), None);
    }

    #[test]
    fn dates_are_told() {
        assert_eq!(date(0), "1970-01-01 00:00 UTC");
        assert_eq!(date(1_795_000_000), "2026-11-18 11:06 UTC");
        assert_eq!(date(951_782_400), "2000-02-29 00:00 UTC");
    }
}
