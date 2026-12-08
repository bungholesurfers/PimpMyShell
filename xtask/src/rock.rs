//! ROCK: Pangea Software's Cro-Mag Rally, as Iliyas Jorio ported it, played by the PIMPBOX (`pms-rock.exe`). It's C and C++
//! under CC BY-NC-SA 4.0, and no code of PimpMyShell's is in it, nor any of it in PimpMyShell's (pms-pimpbox/rock/NOTICE.md):
//! so it's built here from its own source, fetched at pinned commits and checked against their hashes, with our patches and
//! our platform layer over it (pms-pimpbox/rock), by CMake and Visual Studio's compiler, 2022's or later, as vswhere finds it.
//!
//! What's checked of what's fetched is what's unpacked of it (`*_TREE`), whatever the archive's bytes: GitHub makes its
//! archives of a commit again now and then, and their bytes can change while what's in them doesn't. Each patch is applied
//! exactly: every file it changes must be the blob its `index` line names, before and after, and every hunk at the line it
//! says (`apply`). After a patch is changed by hand, `cargo xtask rock --reindex` brings those up to what it does.
//!
//! - `target/rock-src`: what was fetched, unpacked (`pristine`; the archives themselves go once they're unpacked), and the
//!   tree that's built (`tree`): the game's source, Pomme's in it, the patches applied and the platform layer beside them.
//!   Only what's changed is written again, so a build after a change to the platform layer compiles only that.
//! - `target/rock-build`: CMake's. The game ends up in `target/poom/release`, beside the PIMPBOX's console, and from there
//!   with the rest in `target/release`.
//!
//! It can only ever import kernel32, user32, gdi32 and opengl32, with the C runtime linked in (`imports`): that's the
//! stand-in, for C, for what `check`'s network scan looks for in Rust. It's checked for Windows' defences too: ASLR, DEP and
//! Control Flow Guard (`hardened`). Without Visual Studio, `--no-rock` builds the rest.

use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};

use sha2::{Digest, Sha256};

use crate::{Result, root, run, step};

/// Something fetched to build it, pinned: where from, how long, and its SHA-256.
pub(crate) struct Pinned {
    pub(crate) name: &'static str,
    pub(crate) url: &'static str,
    pub(crate) bytes: u64,
    pub(crate) sha256: &'static str,
}

/// The game at master's 370fc17 ("Improved Atlantis-specific CPU behaviour", 2025-08-26), GitHub's archive of it: 144 MB, most
/// of it the game's data, which isn't unpacked (the PIMPBOX fetches the release's when you ask).
const GAME: Pinned = Pinned {
    name: "CroMagRally-370fc175466d6ced3612afb7b171c958cb6b76e1.tar.gz",
    url: "https://github.com/jorio/CroMagRally/archive/370fc175466d6ced3612afb7b171c958cb6b76e1.tar.gz",
    bytes: 143_632_886,
    sha256: "a4ff80ea418cadd6762017190da7d7498cf0213a9c69a9c3ed47dc2a1e0eae08",
};

/// Pomme, the game's Mac Toolbox, at the commit the game's submodule names (GitHub's archives leave submodules out).
const POMME: Pinned = Pinned {
    name: "Pomme-69ee58bd06d4e9ab76b472c15ca5b6e06672be73.tar.gz",
    url: "https://github.com/jorio/Pomme/archive/69ee58bd06d4e9ab76b472c15ca5b6e06672be73.tar.gz",
    bytes: 153_563,
    sha256: "f75bbb2f5b0f5f745f20ed59d12940d132c318c5e93deb1412aab830eb2f5d27",
};

/// SDL 3.2.8's development kit, for its headers alone (zlib): the stand-in is written against them, and nothing of SDL's is
/// built. The game's own build.py pins the same file by the same hash.
const SDL: Pinned = Pinned {
    name: "SDL3-devel-3.2.8-VC.zip",
    url: "https://github.com/libsdl-org/SDL/releases/download/release-3.2.8/SDL3-devel-3.2.8-VC.zip",
    bytes: 14_014_280,
    sha256: "a674c6a6c7ece82227ceeb879c35fd4716e351752ff8b030f8629d832d028fa7",
};

/// What's unpacked of each above, as `tree_sha256` has it: the game's 132 files, Pomme's 77, and SDL's 85 headers.
const GAME_TREE: &str = "d64288451aa2021611bcc822973b1304efeac90e9a76255eced8036792f1af28";
const POMME_TREE: &str = "d58cb568eb3c7549a9ec7280d9ecd178c7aa2cc4dbe38c611ce2b148628cd91b";
const SDL_TREE: &str = "38311e7a8f2bd22a9298ceac6f2a3f12d30b329fe53794c59fefb6261a2bc903";

/// What it may import, with the C runtime linked in: Windows' own, for a hidden window and OpenGL on it, and nothing else (no
/// network, no shell, no sound device, no SDL).
pub const IMPORTS: [&str; 4] = ["kernel32.dll", "user32.dll", "gdi32.dll", "opengl32.dll"];

static SKIPPED: AtomicBool = AtomicBool::new(false);

/// `--no-rock`: the build goes on without it.
pub fn skip() {
    SKIPPED.store(true, Ordering::Relaxed);
}

pub fn skipped() -> bool {
    SKIPPED.load(Ordering::Relaxed)
}

fn rock() -> PathBuf {
    root().join("pms-pimpbox").join("rock")
}

fn sources() -> PathBuf {
    root().join("target").join("rock-src")
}

fn cmake_build() -> PathBuf {
    root().join("target").join("rock-build")
}

/// Where the game goes once it's built: beside the PIMPBOX's console.
pub fn built() -> PathBuf {
    root().join("target").join("poom").join("release").join("pms-rock.exe")
}

/// `cargo xtask rock`: builds it, into target/poom/release, and checks what it imports. With `--reindex`, first brings each
/// patch's index lines and hunk headers up to what it does (`reindex`).
pub fn task(rest: &[&str]) -> Result {
    if rest.contains(&"--reindex") {
        reindex()?;
    }
    if build()?.is_none() {
        println!("ROCK wasn't built (--no-rock)");
    }
    Ok(())
}

/// Builds it, and checks its imports: where it went, or None with `--no-rock`.
pub fn build() -> Result<Option<PathBuf>> {
    step("ROCK (pms-rock.exe)");
    if skipped() {
        println!("skipped (--no-rock): the PIMPBOX's build has no pms-rock.exe, and plays POOM's games only");
        return Ok(None);
    }
    let vs = visual_studio()?;
    println!("Visual Studio {} at {}; CMake {}", vs.major, vs.path.display(), vs.cmake.display());
    let tree = tree()?;
    let build = cmake_build();
    // A build folder another generator made (Visual Studio was updated, or another's found) can't be used by this one.
    let cache = std::fs::read_to_string(build.join("CMakeCache.txt")).unwrap_or_default();
    let cached = |key: &str| cache.lines().find_map(|l| l.strip_prefix(key)).map(str::trim).map(str::to_string);
    let instance = vs.path.to_string_lossy().replace('\\', "/");
    if !cache.is_empty() && (cached("CMAKE_GENERATOR:INTERNAL=").as_deref() != Some(vs.generator.as_str()) || cached("CMAKE_GENERATOR_INSTANCE:INTERNAL=").is_some_and(|i| !i.eq_ignore_ascii_case(&instance))) {
        println!("{} was made by another Visual Studio: starting it again", build.display());
        std::fs::remove_dir_all(&build).map_err(|e| format!("{}: {e}", build.display()))?;
    }
    let sdl = sources().join("pristine").join("sdl3");
    run(Command::new(&vs.cmake)
        .args(["-G", &vs.generator, "-A", "x64"])
        .arg(format!("-DCMAKE_GENERATOR_INSTANCE={instance}"))
        .arg("-S")
        .arg(&tree)
        .arg("-B")
        .arg(&build)
        .args(["-DPIMPBOX=ON", "-DCMAKE_MSVC_RUNTIME_LIBRARY=MultiThreaded"])
        .arg(format!("-DPIMPBOX_SDL_INCLUDE={}", sdl.to_string_lossy().replace('\\', "/")))
        .arg(format!("-DPIMPBOX_VERSION={}", crate::version()?)))?;
    // Two projects at a time, two files each, on a PC, where other builds may be running; on GitHub's runner, which runs
    // nothing else, as many as it has processors.
    let at_once = if std::env::var_os("GITHUB_ACTIONS").is_some() { std::thread::available_parallelism().map_or(2, |n| n.get()) } else { 2 };
    run(Command::new(&vs.cmake).arg("--build").arg(&build).args(["--config", "Release", "--"]).arg(format!("/m:{at_once}")).arg(format!("/p:CL_MPCount={at_once}")).args(["/nologo", "/v:m"]))?;
    let made = build.join("Release").join("pms-rock.exe");
    let to = built();
    std::fs::create_dir_all(to.parent().expect("a folder")).map_err(|e| e.to_string())?;
    put(&made, &to)?;
    let _ = put(&made.with_extension("pdb"), &to.with_extension("pdb"));
    imports(&to)?;
    hardened(&to)?;
    Ok(Some(to))
}

/// Copies `from` to `to`; one running there is moved aside to `.old` first, as `free` does in target/release.
fn put(from: &Path, to: &Path) -> Result {
    if to.exists() && std::fs::OpenOptions::new().write(true).open(to).is_err() {
        let old = to.with_extension("old");
        let _ = std::fs::remove_file(&old);
        let _ = std::fs::rename(to, &old);
    }
    std::fs::copy(from, to).map(|_| ()).map_err(|e| format!("{} to {}: {e}", from.display(), to.display()))
}

/// Fails unless `exe` imports only `IMPORTS`, in its import table and its delay-load one.
pub fn imports(exe: &Path) -> Result {
    let bytes = std::fs::read(exe).map_err(|e| format!("{}: {e}", exe.display()))?;
    let dlls = imported(&bytes).map_err(|e| format!("{}: {e}", exe.display()))?;
    let others: Vec<&String> = dlls.iter().filter(|d| !IMPORTS.contains(&d.as_str())).collect();
    if !others.is_empty() {
        let names = others.iter().map(|d| d.as_str()).collect::<Vec<_>>().join(", ");
        let runtime = others.iter().any(|d| d.starts_with("vcruntime") || d.starts_with("msvcp") || d.starts_with("ucrtbase") || d.starts_with("api-ms-win-crt"));
        return Err(format!(
            "{} imports {names}: ROCK may import only {}{}. Whatever it's started with to do something else (the network, the shell, a sound device) is what its sandbox and this check are there to keep out",
            exe.display(),
            IMPORTS.join(", "),
            if runtime { ", with the C runtime linked in (CMAKE_MSVC_RUNTIME_LIBRARY=MultiThreaded)" } else { "" }
        ));
    }
    println!("{} imports {} and nothing else", exe.display(), dlls.join(", "));
    Ok(())
}

/// Windows' defences a program asks for in its header (DllCharacteristics), and the switch each takes.
const DEFENCES: [(u16, &str); 4] = [(0x0020, "high-entropy ASLR (/HIGHENTROPYVA)"), (0x0040, "ASLR (/DYNAMICBASE)"), (0x0100, "DEP (/NXCOMPAT)"), (0x4000, "Control Flow Guard (/guard:cf)")];

/// Fails unless `exe` asks for every one of `DEFENCES`.
pub fn hardened(exe: &Path) -> Result {
    let bytes = std::fs::read(exe).map_err(|e| format!("{}: {e}", exe.display()))?;
    let missing = undefended(&bytes).map_err(|e| format!("{}: {e}", exe.display()))?;
    if !missing.is_empty() {
        return Err(format!("{} isn't built with {}: ROCK's patch 0001 asks for them", exe.display(), missing.join(", ")));
    }
    println!("{} has ASLR, DEP and Control Flow Guard", exe.display());
    Ok(())
}

/// What of `DEFENCES` a PE file doesn't ask for.
fn undefended(pe: &[u8]) -> std::result::Result<Vec<&'static str>, String> {
    let at = |at: usize, n: usize| pe.get(at..at + n).ok_or("cut short");
    if pe.get(..2) != Some(b"MZ") {
        return Err("not a program (no MZ)".into());
    }
    let header = u32::from_le_bytes(at(0x3c, 4)?.try_into().expect("4 bytes")) as usize;
    if pe.get(header..header + 4) != Some(b"PE\0\0") {
        return Err("not a program (no PE header)".into());
    }
    // In the optional header, after the COFF one, at the same place in a PE32 and a PE32+.
    let flags = u16::from_le_bytes(at(header + 24 + 70, 2)?.try_into().expect("2 bytes"));
    Ok(DEFENCES.iter().filter(|(bit, _)| flags & bit == 0).map(|(_, name)| *name).collect())
}

/// The DLLs a PE file imports, by its import table and its delay-load import table, in small letters.
fn imported(pe: &[u8]) -> std::result::Result<Vec<String>, String> {
    let u16_at = |at: usize| pe.get(at..at + 2).map(|b| u16::from_le_bytes([b[0], b[1]])).ok_or("cut short");
    let u32_at = |at: usize| pe.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])).ok_or("cut short");
    if pe.get(..2) != Some(b"MZ") {
        return Err("not a program (no MZ)".into());
    }
    let header = u32_at(0x3c)? as usize;
    if pe.get(header..header + 4) != Some(b"PE\0\0") {
        return Err("not a program (no PE header)".into());
    }
    let coff = header + 4;
    let sections = usize::from(u16_at(coff + 2)?);
    let optional_size = usize::from(u16_at(coff + 16)?);
    let optional = coff + 20;
    // The data directories: after 112 bytes of a PE32+ (64-bit) optional header, 96 of a PE32 one.
    let (count_at, directories) = match u16_at(optional)? {
        0x20b => (optional + 108, optional + 112),
        0x10b => (optional + 92, optional + 96),
        other => return Err(format!("an optional header of a kind it doesn't know ({other:#x})")),
    };
    let count = u32_at(count_at)? as usize;
    let table = optional + optional_size;
    let offset = |rva: u32| -> std::result::Result<usize, String> {
        for s in 0..sections {
            let at = table + s * 40;
            let (size, address, raw_size, raw) = (u32_at(at + 8)?, u32_at(at + 12)?, u32_at(at + 16)?, u32_at(at + 20)?);
            if rva >= address && rva < address + size.max(raw_size) {
                return Ok((rva - address + raw) as usize);
            }
        }
        Err(format!("an address in no section ({rva:#x})"))
    };
    let name = |rva: u32| -> std::result::Result<String, String> {
        let at = offset(rva)?;
        let end = pe[at..].iter().position(|b| *b == 0).ok_or("a name with no end")?;
        Ok(String::from_utf8_lossy(&pe[at..at + end]).to_ascii_lowercase())
    };
    let mut dlls = Vec::new();
    // The import table (directory 1): 20 bytes a DLL, its name at 12, until one that's all zero. The delay-load one
    // (directory 13): 32 bytes a DLL, its name at 4.
    for (directory, entry, name_at) in [(1, 20, 12), (13, 32, 4)] {
        if directory >= count {
            continue;
        }
        let rva = u32_at(directories + directory * 8)?;
        if rva == 0 {
            continue;
        }
        let mut at = offset(rva)?;
        loop {
            let descriptor = pe.get(at..at + entry).ok_or("cut short")?;
            if descriptor.iter().all(|b| *b == 0) {
                break;
            }
            let dll = name(u32_at(at + name_at)?)?;
            if !dlls.contains(&dll) {
                dlls.push(dll);
            }
            at += entry;
        }
    }
    Ok(dlls)
}

/// Visual Studio, as vswhere finds the newest with the C++ tools, and CMake: its own, or one on the PATH.
struct VisualStudio {
    path: PathBuf,
    major: u32,
    generator: String,
    cmake: PathBuf,
}

/// Why there's no ROCK without Visual Studio, and how to build without it.
fn no_visual_studio(why: &str) -> String {
    format!(
        "ROCK (pms-rock.exe, the PIMPBOX's Cro-Mag Rally) is C and C++, built by CMake with Visual Studio's compiler: 2022 or later, with \"Desktop development with C++\" (or its Build Tools). {why}. Install it, or build everything else without ROCK: cargo xtask build --no-rock (and check --no-rock)"
    )
}

fn visual_studio() -> Result<VisualStudio> {
    let installer = std::env::var_os("ProgramFiles(x86)").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Program Files (x86)"));
    let vswhere = installer.join("Microsoft Visual Studio").join("Installer").join("vswhere.exe");
    if !vswhere.exists() {
        return Err(no_visual_studio(&format!("There's no {}", vswhere.display())));
    }
    let ask = |args: &[&str]| -> Option<String> {
        let out = Command::new(&vswhere).args(args).args(["-utf8", "-nologo"]).output().ok()?;
        let said = String::from_utf8_lossy(&out.stdout).lines().next().unwrap_or_default().trim().to_string();
        (out.status.success() && !said.is_empty()).then_some(said)
    };
    let path = ask(&["-latest", "-products", "*", "-requires", "Microsoft.VisualStudio.Component.VC.Tools.x86.x64", "-property", "installationPath"])
        .map(PathBuf::from)
        .ok_or_else(|| no_visual_studio("vswhere finds no Visual Studio with the C++ tools for x64"))?;
    let version = ask(&["-path", &path.to_string_lossy(), "-property", "installationVersion"]).unwrap_or_default();
    let major: u32 = version.split('.').next().and_then(|m| m.parse().ok()).ok_or_else(|| no_visual_studio(&format!("{} says no version", path.display())))?;
    // CMake's generator for each: GitHub's runners have 2022's, and this PC 2026's.
    let generator = match major {
        17 => "Visual Studio 17 2022",
        18 => "Visual Studio 18 2026",
        _ => return Err(no_visual_studio(&format!("Visual Studio {version}, at {}, is one this build doesn't know CMake's name for", path.display()))),
    }
    .to_string();
    let own = path.join(r"Common7\IDE\CommonExtensions\Microsoft\CMake\CMake\bin\cmake.exe");
    let cmake = if own.exists() {
        own
    } else if Command::new("cmake").arg("--version").output().is_ok_and(|o| o.status.success()) {
        PathBuf::from("cmake")
    } else {
        return Err(no_visual_studio(&format!("Visual Studio {version} has no CMake of its own, and there's none on the PATH")));
    };
    Ok(VisualStudio { path, major, generator, cmake })
}

/// One of Windows' own programs, by its full name, so that another of the same name on the PATH (Git's tar, which can't
/// unzip) isn't taken for it.
fn windows_program(name: &str) -> PathBuf {
    let system = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows")).join("System32").join(name);
    if system.exists() { system } else { PathBuf::from(name) }
}

/// `pinned`, unpacked in `into` (what's under the archive's first `strip` folders, and only `only`, if that's given; never
/// what's in `left_out`), unless it's there already, and what's unpacked checked against `tree`. The archive is fetched,
/// unpacked and thrown away. One that isn't the bytes pinned is taken if what's in it is.
fn unpacked(pinned: &Pinned, tree: &str, into: &Path, strip: u32, only: &[&str], left_out: &[&str]) -> Result {
    let stamp = into.join(".pms-fetched");
    let stamped = std::fs::read_to_string(&stamp).unwrap_or_default();
    if stamped.trim() == tree {
        return Ok(());
    }
    // Unpacked before what's unpacked was checked (its stamp's the archive's hash): kept if it's what's pinned.
    if stamped.trim() == pinned.sha256 && tree_sha256(into).is_ok_and(|t| t == tree) {
        return std::fs::write(&stamp, tree).map_err(|e| format!("{}: {e}", stamp.display()));
    }
    let downloads = sources().join("downloads");
    std::fs::create_dir_all(&downloads).map_err(|e| format!("{}: {e}", downloads.display()))?;
    let archive = downloads.join(pinned.name);
    // One fetched before, whose unpacking didn't finish, is as good as new.
    if sha256(&archive).ok() != Some((pinned.bytes, pinned.sha256.to_string())) {
        let (length, digest) = download(pinned, &archive)?;
        if (length, digest.as_str()) != (pinned.bytes, pinned.sha256) {
            println!("{} isn't the archive pinned ({length} bytes, SHA-256 {digest}): GitHub may have made it again, so what's in it is checked", pinned.url);
        }
    }
    let unpacking = into.with_extension("unpacking");
    let _ = std::fs::remove_dir_all(&unpacking);
    std::fs::create_dir_all(&unpacking).map_err(|e| format!("{}: {e}", unpacking.display()))?;
    let mut tar = Command::new(windows_program("tar.exe"));
    tar.arg("-xf").arg(&archive).arg("-C").arg(&unpacking).arg("--strip-components").arg(strip.to_string());
    for pattern in left_out {
        tar.args(["--exclude", pattern]);
    }
    run(tar.args(only))?;
    let unpacked = tree_sha256(&unpacking)?;
    if unpacked != tree {
        let _ = std::fs::remove_dir_all(&unpacking);
        let _ = std::fs::remove_file(&archive);
        return Err(format!("what's in {} isn't what's pinned: what's unpacked has the SHA-256 {unpacked}, where {tree} was expected", pinned.url));
    }
    if into.exists() {
        std::fs::remove_dir_all(into).map_err(|e| format!("{}: {e}", into.display()))?;
    }
    std::fs::rename(&unpacking, into).map_err(|e| format!("{}: {e}", into.display()))?;
    std::fs::write(&stamp, tree).map_err(|e| format!("{}: {e}", stamp.display()))?;
    let _ = std::fs::remove_file(&archive);
    Ok(())
}

/// Fetches `pinned` into `to`, and keeps it only if it's the length and hash pinned.
pub(crate) fn fetch(pinned: &Pinned, to: &Path) -> Result {
    let (length, digest) = download(pinned, to)?;
    if length != pinned.bytes || digest != pinned.sha256 {
        let _ = std::fs::remove_file(to);
        return Err(format!("{} isn't what's pinned: {length} bytes, SHA-256 {digest}, where {} bytes, {} was expected", pinned.url, pinned.bytes, pinned.sha256));
    }
    Ok(())
}

/// Fetches `pinned`'s URL into `to`, by Windows' curl (HTTPS only, redirects too), at most twice the length pinned: its length
/// and SHA-256, for whoever asked to check.
fn download(pinned: &Pinned, to: &Path) -> Result<(u64, String)> {
    let part = to.with_extension("part");
    let _ = std::fs::remove_file(&part);
    println!("fetching {} ({:.1} MB)", pinned.url, pinned.bytes as f64 / 1e6);
    run(Command::new(windows_program("curl.exe"))
        .args(["--fail", "--location", "--proto", "=https", "--proto-redir", "=https", "--tlsv1.2", "--silent", "--show-error", "--retry", "3", "--max-time", "1200", "--max-filesize"])
        .arg((pinned.bytes * 2).to_string())
        .arg("--output")
        .arg(&part)
        .arg(pinned.url))?;
    let got = sha256(&part)?;
    std::fs::rename(&part, to).map_err(|e| format!("{}: {e}", to.display()))?;
    Ok(got)
}

/// A file's length and SHA-256, in small hex.
pub(crate) fn sha256(path: &Path) -> Result<(u64, String)> {
    let mut file = std::fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let (mut hash, mut length, mut buffer) = (Sha256::new(), 0u64, vec![0u8; 1 << 20]);
    loop {
        let n = file.read(&mut buffer).map_err(|e| format!("{}: {e}", path.display()))?;
        if n == 0 {
            break;
        }
        hash.update(&buffer[..n]);
        length += n as u64;
    }
    Ok((length, hash.finalize().iter().map(|b| format!("{b:02x}")).collect()))
}

/// What's unpacked in `dir`, as one SHA-256: every file, in order of its path there (`/` between folders), by its path, a
/// zero, its length (8 bytes, little-endian) and its bytes. Not the stamp unpacking leaves.
fn tree_sha256(dir: &Path) -> Result<String> {
    let mut files = BTreeMap::new();
    read_tree(dir, "", &mut files)?;
    let mut hash = Sha256::new();
    for (name, bytes) in &files {
        hash.update(name.as_bytes());
        hash.update([0]);
        hash.update((bytes.len() as u64).to_le_bytes());
        hash.update(bytes);
    }
    Ok(hash.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// The tree that's built: the game's source, unpacked; Pomme's in it, at extern/Pomme; the patches applied (patches/game, then
/// patches/pomme); and the platform layer at PimpBox/. Only what differs from what's there is written, and what an earlier
/// tree had that this one hasn't is taken away, by name.
fn tree() -> Result<PathBuf> {
    let mut files = pristine()?;
    for (patch, prefix) in patches()? {
        let text = std::fs::read_to_string(&patch).map_err(|e| format!("{}: {e}", patch.display()))?;
        apply(&text, prefix, &mut files, Fit::Exact).map_err(|e| format!("{}: {e}", patch.display()))?;
    }
    read_tree(&rock().join("PimpBox"), "PimpBox/", &mut files)?;
    // What CMake writes into the tree itself (configure_file, with Windows' line ends), which would otherwise be written back
    // each time, and have everything compiled again.
    for made in MADE_BY_CMAKE {
        files.remove(*made);
    }

    let tree = sources().join("tree");
    // A tree from other pinned sources is made again from nothing, and CMake's folder with it.
    let made_from = format!("{GAME_TREE}\n{POMME_TREE}\n");
    let stamp = tree.join(".pms-made-from");
    if tree.exists() && std::fs::read_to_string(&stamp).ok().as_deref() != Some(made_from.as_str()) {
        std::fs::remove_dir_all(&tree).map_err(|e| format!("{}: {e}", tree.display()))?;
        let _ = std::fs::remove_dir_all(cmake_build());
    }
    let listed = tree.join(".pms-files");
    let before = std::fs::read_to_string(&listed).unwrap_or_default();
    for gone in before.lines().filter(|f| !f.is_empty() && !files.contains_key(*f)) {
        let _ = std::fs::remove_file(tree.join(gone));
    }
    let mut written = 0;
    for (name, bytes) in &files {
        let path = tree.join(name);
        if std::fs::read(&path).is_ok_and(|there| there == *bytes) {
            continue;
        }
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
        }
        std::fs::write(&path, bytes).map_err(|e| format!("{}: {e}", path.display()))?;
        written += 1;
    }
    std::fs::write(&listed, files.keys().map(|k| format!("{k}\n")).collect::<String>()).map_err(|e| format!("{}: {e}", listed.display()))?;
    std::fs::write(&stamp, made_from).map_err(|e| format!("{}: {e}", stamp.display()))?;
    println!("{}: {} files, {written} of them written", tree.display(), files.len());
    Ok(tree)
}

/// The game's source and Pomme's in it, at extern/Pomme, as they were fetched: every file by its path in the tree that's built.
/// SDL's headers are fetched too, beside them.
fn pristine() -> Result<BTreeMap<String, Vec<u8>>> {
    let pristine = sources().join("pristine");
    // Not the game's data (the PIMPBOX fetches the release's), its art's sources, or its documentation's pictures.
    unpacked(&GAME, GAME_TREE, &pristine.join("game"), 1, &[], &["*/Data/*", "*/rawdata/*", "*/docs/*"])?;
    unpacked(&POMME, POMME_TREE, &pristine.join("pomme"), 1, &[], &[])?;
    unpacked(&SDL, SDL_TREE, &pristine.join("sdl3"), 2, &["SDL3-3.2.8/include"], &[])?;
    let mut files = BTreeMap::new();
    read_tree(&pristine.join("game"), "", &mut files)?;
    read_tree(&pristine.join("pomme"), "extern/Pomme/", &mut files)?;
    Ok(files)
}

/// Our patches, in the order they're applied (patches/game, then patches/pomme), each with where its paths are in the tree.
fn patches() -> Result<Vec<(PathBuf, &'static str)>> {
    let mut all = Vec::new();
    for (series, prefix) in [("game", ""), ("pomme", "extern/Pomme/")] {
        let dir = rock().join("patches").join(series);
        let mut patches: Vec<PathBuf> = std::fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))?.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "patch")).collect();
        patches.sort();
        all.extend(patches.into_iter().map(|p| (p, prefix)));
    }
    Ok(all)
}

/// `cargo xtask rock --reindex`: each patch applied as near as it fits, and written again where what it says (each file's
/// blobs, each hunk's lines) isn't what it does, with the line ends it had.
fn reindex() -> Result {
    step("ROCK: the patches' index lines and hunk headers");
    let mut files = pristine()?;
    for (patch, prefix) in patches()? {
        let text = std::fs::read_to_string(&patch).map_err(|e| format!("{}: {e}", patch.display()))?;
        let fitted = apply(&text, prefix, &mut files, Fit::Near).map_err(|e| format!("{}: {e}", patch.display()))?;
        if fitted != text.replace("\r\n", "\n") {
            let written = if text.contains("\r\n") { fitted.replace('\n', "\r\n") } else { fitted };
            std::fs::write(&patch, written).map_err(|e| format!("{}: {e}", patch.display()))?;
            println!("{}: written again", patch.display());
        }
    }
    Ok(())
}

/// The files in the tree that CMake makes from others there, and that are left to it.
const MADE_BY_CMAKE: &[&str] = &["Source/Headers/version.h"];

/// Every file under `dir`, by its path from there with `/` between folders, after `prefix`; but not the stamps unpacking leaves.
fn read_tree(dir: &Path, prefix: &str, into: &mut BTreeMap<String, Vec<u8>>) -> Result {
    let entries = std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    for entry in entries.flatten() {
        let path = entry.path();
        let name = format!("{prefix}{}", entry.file_name().to_string_lossy());
        if path.is_dir() {
            read_tree(&path, &format!("{name}/"), into)?;
        } else if !name.ends_with(".pms-fetched") {
            into.insert(name, std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?);
        }
    }
    Ok(())
}

/// How a patch is applied: exactly as it says (the build), or as near as it fits (`reindex`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Fit {
    Exact,
    Near,
}

/// The blob id of nothing, as an index line has it for a file that's new or gone.
const NO_BLOB: &str = "0000000";

/// What Git names a file with `bytes` in it: the SHA-1 of "blob", its length, a zero and them, in small hex.
fn blob(bytes: &[u8]) -> String {
    let mut hash = sha1::Sha1::new();
    hash.update(format!("blob {}\0", bytes.len()).as_bytes());
    hash.update(bytes);
    hash.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// Whether an index line's `short` id names `id` (None for no file): a start of it, 7 hex digits or more, or zeros for none.
fn names(short: &str, id: Option<&str>) -> bool {
    match id {
        None => !short.is_empty() && short.bytes().all(|b| b == b'0'),
        Some(id) => short.len() >= 7 && id.starts_with(short),
    }
}

/// Applies a patch as `git format-patch` writes them (unified diffs, one or more files) to `files`, its paths under `prefix`,
/// and gives it back as it should say, with LF line ends. A patch whose lines came out of a checkout with CRLF in them (Git's
/// autocrlf) is read as the LF it was written with.
///
/// `Fit::Exact`: each file must be the blob its `index` line names before the patch and after, and each hunk's lines must be
/// at the line it says, or it fails. `Fit::Near`: a hunk may be up to 40 lines either side; what's given back has every index
/// line and hunk header as it was found, an index line written in where there was none.
fn apply(patch: &str, prefix: &str, files: &mut BTreeMap<String, Vec<u8>>, fit: Fit) -> Result<String> {
    let text = patch.replace("\r\n", "\n");
    let lines: Vec<&str> = text.split('\n').collect();
    let mut out: Vec<String> = Vec::new();
    let mut i = 0;
    let mut any = false;
    while i < lines.len() {
        if !lines[i].starts_with("diff --git ") {
            out.push(lines[i].to_string());
            i += 1;
            continue;
        }
        any = true;
        out.push(lines[i].to_string());
        i += 1;
        // The file's header: what it was (/dev/null for a new one), what it is, and the blobs it was and is, with its mode.
        let (mut old, mut new, mut index, mut paths_at) = (None, None, None, None);
        while i < lines.len() && !lines[i].starts_with("@@") && !lines[i].starts_with("diff --git ") {
            if let Some(path) = lines[i].strip_prefix("--- ") {
                old = Some(path.strip_prefix("a/").unwrap_or(path).to_string());
                paths_at.get_or_insert(out.len());
            } else if let Some(path) = lines[i].strip_prefix("+++ ") {
                new = Some(path.strip_prefix("b/").unwrap_or(path).to_string());
            } else if let Some(ids) = lines[i].strip_prefix("index ") {
                let (ids, mode) = ids.split_once(' ').map_or((ids, ""), |(ids, mode)| (ids, mode));
                let (was, is) = ids.split_once("..").ok_or_else(|| format!("an index line it can't read: {}", lines[i]))?;
                index = Some((out.len(), was.to_string(), is.to_string(), mode.to_string()));
            }
            out.push(lines[i].to_string());
            i += 1;
        }
        let (Some(old), Some(new), Some(paths_at)) = (old, new, paths_at) else { return Err(format!("a file with no ---/+++ before line {i}")) };
        let created = old == "/dev/null";
        let gone = new == "/dev/null";
        let name = format!("{prefix}{}", if gone { &old } else { &new });
        let mut content: Vec<String> = if created {
            Vec::new()
        } else {
            let bytes = files.get(&name).ok_or_else(|| format!("{name}: it changes a file that isn't there"))?;
            let text = String::from_utf8(bytes.clone()).map_err(|_| format!("{name}: not UTF-8"))?;
            text.split_inclusive('\n').map(str::to_string).collect()
        };
        let before = (!created).then(|| blob(content.concat().as_bytes()));
        if fit == Fit::Exact {
            let Some((_, was, _, _)) = &index else { return Err(format!("{name}: no index line naming the blobs it changes (cargo xtask rock --reindex writes one)")) };
            if !names(was, before.as_deref()) {
                return Err(format!("{name}: it's for the blob {was}, and the file here is {} (has what it's patched over changed?)", before.as_deref().unwrap_or("not there")));
            }
        }
        // How far the hunks so far have moved what's after them: by what they've added and taken away (`grown`), and, as near
        // as it fits, by where they were found.
        let (mut moved, mut grown): (isize, isize) = (0, 0);
        while i < lines.len() && lines[i].starts_with("@@") {
            let (from, old_count, new_count) = hunk_header(lines[i]).ok_or_else(|| format!("{name}: a hunk header it can't read: {}", lines[i]))?;
            let header_at = out.len();
            // What's after its second @@ (the function it's in, as Git says), kept as it is.
            let context = lines[i].get(2..).and_then(|rest| rest.find("@@").map(|at| rest[at + 2..].to_string())).unwrap_or_default();
            out.push(lines[i].to_string());
            i += 1;
            // As many lines as the header says of each side; a line that's only "\ No newline at end of file" says the one
            // before it has no end, and isn't counted.
            let (mut was, mut is): (Vec<String>, Vec<String>) = (Vec::new(), Vec::new());
            let mut last = ' ';
            while i < lines.len() && (was.len() < old_count || is.len() < new_count || lines[i].starts_with('\\')) {
                let line = lines[i];
                out.push(line.to_string());
                i += 1;
                if line.starts_with('\\') {
                    if last != '+' {
                        was.last_mut().and_then(String::pop);
                    }
                    if last != '-' {
                        is.last_mut().and_then(String::pop);
                    }
                    continue;
                }
                // A context line that had nothing on it may have lost its space too.
                let (kind, rest) = match line.chars().next() {
                    Some(c @ ('-' | '+')) => (c, &line[1..]),
                    Some(' ') => (' ', &line[1..]),
                    None => (' ', ""),
                    Some(_) => return Err(format!("{name}: a hunk at line {from} is shorter than its header says")),
                };
                last = kind;
                if kind != '+' {
                    was.push(format!("{rest}\n"));
                }
                if kind != '-' {
                    is.push(format!("{rest}\n"));
                }
            }
            if was.len() != old_count || is.len() != new_count {
                return Err(format!("{name}: a hunk at line {from} is shorter than its header says"));
            }
            // Where it goes: after line `from` for a hunk that takes nothing away (a new file's), else at it.
            let wanted = ((if old_count == 0 { from } else { from.saturating_sub(1) }) as isize + moved).max(0) as usize;
            let fits = |at: &usize| content.get(*at..*at + was.len()).is_some_and(|there| there == was.as_slice());
            let at = match fit {
                Fit::Exact => Some(wanted).filter(fits).ok_or_else(|| format!("{name}: a hunk at line {from} doesn't match what's there"))?,
                Fit::Near => (0..=40).flat_map(|d| [wanted.checked_add(d), wanted.checked_sub(d)]).flatten().find(fits).ok_or_else(|| format!("{name}: a hunk at line {from} doesn't match what's there, or near it"))?,
            };
            // Its header as it should say, Git's way: a count of one isn't written.
            let side = |line: isize, count: usize| if count == 1 { format!("{line}") } else { format!("{line},{count}") };
            let old_line = at as isize - grown + isize::from(old_count != 0);
            let new_line = at as isize + isize::from(new_count != 0);
            out[header_at] = format!("@@ -{} +{} @@{context}", side(old_line, old_count), side(new_line, new_count));
            moved += is.len() as isize - was.len() as isize + (at as isize - wanted as isize);
            grown += is.len() as isize - was.len() as isize;
            content.splice(at..at + was.len(), is);
        }
        let after = (!gone).then(|| blob(content.concat().as_bytes()));
        if fit == Fit::Exact
            && let Some((_, _, is, _)) = &index
            && !names(is, after.as_deref())
        {
            return Err(format!("{name}: it should make the blob {is}, and made {} (is the patch as it was written?)", after.as_deref().unwrap_or("nothing")));
        }
        // The index line as it should say: where it was, or, with a mode for a file that's changed, before the paths.
        let short = |id: &Option<String>| id.as_deref().map_or(NO_BLOB.to_string(), |id| id[..7].to_string());
        match index {
            Some((at, _, _, mode)) => out[at] = format!("index {}..{}{}", short(&before), short(&after), if mode.is_empty() { String::new() } else { format!(" {mode}") }),
            None => out.insert(paths_at, format!("index {}..{}{}", short(&before), short(&after), if created || gone { "" } else { " 100644" })),
        }
        if gone {
            files.remove(&name);
        } else {
            files.insert(name, content.concat().into_bytes());
        }
    }
    if any { Ok(out.join("\n")) } else { Err("no diff in it".into()) }
}

/// A hunk header's first line in the old file, and how many lines of the old and the new it has: `@@ -12,7 +12,9 @@`.
fn hunk_header(header: &str) -> Option<(usize, usize, usize)> {
    let mut sides = header.strip_prefix("@@ -")?.split(' ');
    let (old, new) = (sides.next()?, sides.next()?.strip_prefix('+')?);
    let count = |side: &str| -> Option<(usize, usize)> {
        let (from, count) = side.split_once(',').unwrap_or((side, "1"));
        Some((from.parse().ok()?, count.parse().ok()?))
    };
    let ((from, old_count), (_, new_count)) = (count(old)?, count(new)?);
    Some((from, old_count, new_count))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_blob_is_named_as_git_names_it() {
        // Git's own: `git hash-object` of nothing, and of "hello" and a line end.
        assert_eq!(blob(b""), "e69de29bb2d1d6434b8b29ae775ad8c2e48c5391");
        assert_eq!(blob(b"hello\n"), "ce013625030ba8dba906f756967f9e9ca394464a");
        let hello = blob(b"hello\n");
        assert!(names("ce01362", Some(&hello)) && names(&hello, Some(&hello)) && names("0000000", None));
        assert!(!names("ce0136", Some(&hello)) && !names("ce01362", None) && !names("0000000", Some(&hello)) && !names("", None));
    }

    #[test]
    fn a_patch_is_applied_as_git_wrote_it() {
        let files = || {
            let mut files = BTreeMap::new();
            files.insert("src/a.c".to_string(), b"one\ntwo\nthree\nfour\nfive\nsix\n".to_vec());
            files.insert("src/b.c".to_string(), b"last line has no end".to_vec());
            files
        };
        // As a patch changed by hand may be: no index lines, and a count of one written out.
        let patch = "From 0000 Mon Sep 17 00:00:00 2001\nSubject: [PATCH] x\n\n---\ndiff --git a/src/a.c b/src/a.c\n--- a/src/a.c\n+++ b/src/a.c\n@@ -1,3 +1,3 @@ int main()\n one\n-two\n+TWO\n three\n@@ -5,2 +5,3 @@\n five\n six\n+seven\ndiff --git a/src/b.c b/src/b.c\n--- a/src/b.c\n+++ b/src/b.c\n@@ -1,1 +1,1 @@\n-last line has no end\n\\ No newline at end of file\n+last line has one\ndiff --git a/new.h b/new.h\nnew file mode 100644\n--- /dev/null\n+++ b/new.h\n@@ -0,0 +1,2 @@\n+#pragma once\n+int x;\n";
        // Exactly, it wants to know the blobs.
        assert!(apply(patch, "", &mut files(), Fit::Exact).is_err_and(|e| e.contains("src/a.c") && e.contains("no index line")));
        // As near as it fits, it's applied, and given back as Git would have written it: with the blobs it was and made (Git's
        // own, above), and a count of one left out.
        let mut near = files();
        let fitted = apply(patch, "", &mut near, Fit::Near).unwrap();
        assert_eq!(near["src/a.c"], b"one\nTWO\nthree\nfour\nfive\nsix\nseven\n");
        assert_eq!(near["src/b.c"], b"last line has one\n");
        assert_eq!(near["new.h"], b"#pragma once\nint x;\n");
        assert!(fitted.contains("diff --git a/src/a.c b/src/a.c\nindex b566061..1981a8c 100644\n--- a/src/a.c\n"), "{fitted}");
        assert!(fitted.contains("new file mode 100644\nindex 0000000.."), "{fitted}");
        assert!(fitted.contains("@@ -1,3 +1,3 @@ int main()\n") && fitted.contains("\n@@ -1 +1 @@\n-last line"), "{fitted}");
        // And that, exactly, is the same again.
        let mut exact = files();
        assert_eq!(apply(&fitted, "", &mut exact, Fit::Exact).unwrap(), fitted);
        assert_eq!(exact, near);
        // With CRLF in it (a checkout with autocrlf), the same; under a prefix too.
        let mut prefixed: BTreeMap<String, Vec<u8>> = files().into_iter().map(|(k, v)| (format!("p/{k}"), v)).collect();
        apply(&fitted.replace('\n', "\r\n"), "p/", &mut prefixed, Fit::Exact).unwrap();
        assert_eq!(prefixed["p/src/a.c"], near["src/a.c"]);
        // Against a file that's moved on by a line: not exactly, for it isn't the blob the patch is for. As near as it fits,
        // yes, and the hunks' lines are given back as they were found.
        let moved = || {
            let mut files = files();
            files.insert("src/a.c".to_string(), b"zero\none\ntwo\nthree\nfour\nfive\nsix\n".to_vec());
            files
        };
        assert!(apply(&fitted, "", &mut moved(), Fit::Exact).is_err_and(|e| e.contains("src/a.c") && e.contains("b566061")));
        let refitted = apply(&fitted, "", &mut moved(), Fit::Near).unwrap();
        assert!(refitted.contains("@@ -2,3 +2,3 @@ int main()\n") && refitted.contains("@@ -6,2 +6,3 @@\n"), "{refitted}");
        // One whose lines aren't there fails either way, and says where.
        let wrong = "diff --git a/src/a.c b/src/a.c\n--- a/src/a.c\n+++ b/src/a.c\n@@ -1,2 +1,2 @@\n nothing\n-like it\n+at all\n";
        assert!(apply(wrong, "", &mut files(), Fit::Near).is_err_and(|e| e.contains("src/a.c") && e.contains("line 1")));
    }

    #[test]
    fn what_is_unpacked_is_hashed_by_path_and_bytes() {
        let dir = std::env::temp_dir().join(format!("pms-rock-tree-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::write(dir.join("a.txt"), b"a").unwrap();
        std::fs::write(dir.join("sub").join("b.txt"), b"b").unwrap();
        let first = tree_sha256(&dir).unwrap();
        // The stamp unpacking leaves isn't what's unpacked.
        std::fs::write(dir.join(".pms-fetched"), b"stamp").unwrap();
        assert_eq!(tree_sha256(&dir).unwrap(), first);
        // A file's bytes, or its name, are.
        std::fs::write(dir.join("sub").join("b.txt"), b"B").unwrap();
        let second = tree_sha256(&dir).unwrap();
        assert_ne!(second, first);
        std::fs::rename(dir.join("sub").join("b.txt"), dir.join("sub").join("c.txt")).unwrap();
        assert_ne!(tree_sha256(&dir).unwrap(), second);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_programs_defences_are_read() {
        // This test's own exe, as Rust links one on Windows: ASLR, high-entropy too, and DEP.
        let me = std::fs::read(std::env::current_exe().unwrap()).unwrap();
        let missing = undefended(&me).unwrap();
        assert!(missing.iter().all(|m| m.contains("guard:cf")), "{missing:?}");
        assert!(undefended(b"MZ not really").is_err());
    }

    #[test]
    fn rocks_patches_say_their_licence() {
        // ShareAlike: each of our changes is under the game's licence, and says so.
        for series in ["game", "pomme"] {
            let dir = rock().join("patches").join(series);
            let patches: Vec<PathBuf> = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "patch")).collect();
            assert!(!patches.is_empty(), "{}", dir.display());
            for patch in patches {
                let text = std::fs::read_to_string(&patch).unwrap();
                assert!(text.contains("diff --git ") && text.contains("CC BY-NC-SA 4.0"), "{} says under what licence it is", patch.display());
            }
        }
    }

    #[test]
    fn a_programs_imports_are_read() {
        // This test's own exe: Rust's standard library on Windows imports kernel32 among others.
        let me = std::fs::read(std::env::current_exe().unwrap()).unwrap();
        let dlls = imported(&me).unwrap();
        assert!(dlls.iter().any(|d| d == "kernel32.dll"), "{dlls:?}");
        assert!(dlls.iter().all(|d| d.ends_with(".dll") && *d == d.to_ascii_lowercase()), "{dlls:?}");
        assert!(imported(b"MZ not really").is_err());
        assert!(imported(b"nothing").is_err());
    }
}
