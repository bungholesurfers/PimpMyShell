//! A version of PimpMyShell on the disk, in a folder of its own (versions.rs): unpacked from the zip its list describes (package.rs),
//! looked over, and taken away again.
//!
//! Its list goes in first, under another name, then each file, checked as it's written and on the disk before the next; the list gets
//! its real name last. So a version with a list was whole when it got it, however the power went. (Not the folder: Windows won't
//! rename one while an antivirus is reading what's been put in it.) And only what its own list names is ever deleted, never a folder
//! with all that's in it.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use sha2::{Digest, Sha256};
use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_ABANDONED, WAIT_OBJECT_0};
use windows::Win32::System::Threading::{CreateMutexW, ReleaseMutex, WaitForSingleObject};

use crate::package::{self, LIST, Package};
use crate::signing;
use crate::versions::Place;

/// What a version's list is called until all it names is there.
const PARTIAL: &str = "pms-package.partial";
/// How long to go on trying to give it its name, or take a file away, that something's reading just then.
const TRIES: u32 = 50;
const BETWEEN: Duration = Duration::from_millis(100);

/// Does `it`, again for a while if something has the file open.
fn patiently<T>(mut it: impl FnMut() -> std::io::Result<T>) -> std::io::Result<T> {
    let mut tries = 0;
    loop {
        match it() {
            // Access denied, or a sharing violation.
            Err(e) if matches!(e.raw_os_error(), Some(5 | 32)) && tries < TRIES => std::thread::sleep(BETWEEN),
            done => return done,
        }
        tries += 1;
    }
}

/// Copies `from` to `to`, no more than `most` bytes; how many, and their SHA-256.
fn copy(from: &mut impl Read, to: &mut impl Write, most: u64) -> Result<(u64, String), String> {
    let (mut done, mut hash, mut buf) = (0u64, Sha256::new(), vec![0u8; 128 * 1024]);
    loop {
        let n = from.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            return Ok((done, signing::hex(&hash.finalize())));
        }
        done += n as u64;
        if done > most {
            return Err(format!("more than {most} bytes"));
        }
        hash.update(&buf[..n]);
        to.write_all(&buf[..n]).map_err(|e| e.to_string())?;
    }
}

/// Whether the file at `path` is `size` bytes with that SHA-256.
pub fn is(path: &Path, size: u64, sha256: &str) -> Result<(), String> {
    let said = |e: String| format!("{}: {e}", path.file_name().unwrap_or_default().to_string_lossy());
    let mut file = std::fs::File::open(path).map_err(|e| said(e.to_string()))?;
    match copy(&mut file, &mut std::io::sink(), size).map_err(said)? {
        (done, hash) if done == size && hash == sha256 => Ok(()),
        _ => Err(said("not as its list has it".into())),
    }
}

/// Whether the version in `dir` is the very one `list` is of, every byte of it.
pub fn is_that(dir: &Path, version: &str, list: &[u8]) -> bool {
    std::fs::read(dir.join(LIST)).is_ok_and(|there| there == list) && whole_through(dir, version).is_ok()
}

/// Unpacks `zip`, which `list` (checked, and read as `p`) describes, as the version it is. One that's there already, whole and of that
/// very list, is taken as it is.
pub fn unpack(zip: &Path, list: &[u8], p: &Package, place: &Place) -> Result<PathBuf, String> {
    let dir = place.folder(Some(&p.version));
    if is_that(&dir, &p.version, list) {
        return Ok(dir);
    }
    is(zip, p.size, &p.sha256)?;
    if dir.exists() && remove(&dir).is_err() {
        // Its own list may be what's broken: this one names the same files.
        for name in p.files.iter().map(|f| f.name.as_str()).chain([LIST, PARTIAL]) {
            let _ = std::fs::remove_file(dir.join(name));
        }
        std::fs::remove_dir(&dir).map_err(|e| format!("what's left of an earlier one couldn't go: {e}"))?;
    }
    let said = |what: &str, e: String| format!("{what}: {e}");
    std::fs::create_dir_all(&dir).map_err(|e| said("the version's folder", e.to_string()))?;
    let unpacked = (|| {
        let partial = dir.join(PARTIAL);
        std::fs::File::create_new(&partial).and_then(|mut out| out.write_all(list).and_then(|()| out.sync_all())).map_err(|e| said(PARTIAL, e.to_string()))?;
        let file = std::fs::File::open(zip).map_err(|e| said(&p.zip, e.to_string()))?;
        let mut archive = zip::ZipArchive::new(std::io::BufReader::new(file)).map_err(|e| said(&p.zip, e.to_string()))?;
        if archive.len() != p.files.len() {
            return Err(format!("{} has {} files, its list {}", p.zip, archive.len(), p.files.len()));
        }
        for f in &p.files {
            let mut from = archive.by_name(&f.name).map_err(|e| said(&f.name, e.to_string()))?;
            let mut out = std::fs::File::create_new(dir.join(&f.name)).map_err(|e| said(&f.name, e.to_string()))?;
            let (done, hash) = copy(&mut from, &mut out, f.size).map_err(|e| said(&f.name, e))?;
            if done != f.size || hash != f.sha256 {
                return Err(said(&f.name, "not as its list has it".into()));
            }
            out.sync_all().map_err(|e| said(&f.name, e.to_string()))?;
        }
        patiently(|| std::fs::rename(&partial, dir.join(LIST))).map_err(|e| said(LIST, e.to_string()))
    })();
    if let Err(e) = unpacked {
        let _ = remove(&dir);
        return Err(e);
    }
    Ok(dir)
}

/// The list in `dir`, a version's folder, if it's that version's.
fn list_of(dir: &Path, version: &str) -> Result<Package, String> {
    let p = patiently(|| std::fs::read(dir.join(LIST))).map_err(|e| format!("{LIST}: {e}")).and_then(|b| package::read(&b))?;
    if p.version == version { Ok(p) } else { Err(format!("the list is {}'s", p.version)) }
}

/// Whether everything `version`'s list names is in `dir`, as long as it says: a quick look, for every start.
pub fn whole(dir: &Path, version: &str) -> bool {
    list_of(dir, version).is_ok_and(|p| p.files.iter().all(|f| std::fs::metadata(dir.join(&f.name)).is_ok_and(|m| m.is_file() && m.len() == f.size)))
}

/// `whole`, but only of what there's no PimpMyShell without: one that's proven isn't given up for want of a helper, which the daemon
/// notices, and says.
pub fn runs(dir: &Path, version: &str) -> bool {
    let needed = |f: &&package::File| ["pmsd.exe", "pms_tap.dll"].contains(&f.name.as_str());
    list_of(dir, version).is_ok_and(|p| p.files.iter().filter(needed).all(|f| std::fs::metadata(dir.join(&f.name)).is_ok_and(|m| m.is_file() && m.len() == f.size)))
}

/// `whole`, every byte of it: before it's switched to.
pub fn whole_through(dir: &Path, version: &str) -> Result<(), String> {
    list_of(dir, version)?.files.iter().try_for_each(|f| is(&dir.join(&f.name), f.size, &f.sha256))
}

/// Takes a version's folder away: what its list names, then the list, then the folder, if that leaves it empty. One whose files are
/// in use keeps its list, for another time.
pub fn remove(dir: &Path) -> Result<(), String> {
    let gone = |path: &Path| match std::fs::remove_file(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(format!("{}: {e}", path.file_name().unwrap_or_default().to_string_lossy())),
        _ => Ok(()),
    };
    for list in [LIST, PARTIAL].map(|name| dir.join(name)) {
        match std::fs::read(&list) {
            Ok(bytes) => {
                match package::read(&bytes) {
                    Ok(p) => p.files.iter().try_for_each(|f| gone(&dir.join(&f.name)))?,
                    // Cut short as it was written, before anything was put in after it.
                    Err(_) if list.ends_with(PARTIAL) => {}
                    Err(e) => return Err(e),
                }
                gone(&list)?;
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("{LIST}: {e}")),
        }
    }
    std::fs::remove_dir(dir).map_err(|e| format!("the folder isn't empty, or in use: {e}"))
}

/// A place's versions, held while they're added to or taken away, by one process of this session's at a time: the daemon and the
/// settings both do either, and one that's just been unpacked, which the file doesn't name yet, is one that nothing seems to need.
pub struct Hold(HANDLE);

impl Hold {
    /// None if somebody else still has them once `patience` is over: then it's for another time. (Whoever has them can have them again.)
    pub fn take(place: &Place, patience: Duration) -> Option<Hold> {
        let path = place.base.to_string_lossy().to_lowercase();
        let name = windows_core::HSTRING::from(format!(r"Local\PimpMyShellVersions-{}", signing::hex(&Sha256::digest(path.as_bytes()))));
        let handle = unsafe { CreateMutexW(None, false, &name) }.map_err(|e| crate::log(format!("versions: they can't be held: {e}"))).ok()?;
        match unsafe { WaitForSingleObject(handle, patience.as_millis() as u32) } {
            // (Abandoned: its process ended with it. What that left half done is told by what's in the folders.)
            WAIT_OBJECT_0 | WAIT_ABANDONED => Some(Hold(handle)),
            _ => {
                let _ = unsafe { CloseHandle(handle) };
                None
            }
        }
    }
}

impl Drop for Hold {
    fn drop(&mut self) {
        unsafe {
            let _ = ReleaseMutex(self.0);
            let _ = CloseHandle(self.0);
        }
    }
}

/// Takes away every version nothing needs any more, one whose unpacking was cut short among them. What can't go yet goes next time;
/// and so does all of it, while somebody else is at them, or if which are needed can't be read.
pub fn sweep(place: &Place) {
    let Some(_held) = Hold::take(place, Duration::ZERO) else { return };
    let state = match place.state() {
        Ok(state) => state,
        Err(e) => return crate::log(format!("versions: couldn't read which are needed, so none goes now: {e}")),
    };
    for name in state.unneeded(&place.there()) {
        match remove(&place.folder(Some(&name))) {
            Ok(()) => crate::log(format!("versions: {name} isn't needed any more, and is gone")),
            Err(e) => crate::log(format!("versions: {name} isn't needed any more, but couldn't go: {e}")),
        }
    }
    crate::tray::forget_icons(&place.versions());
}

/// Takes every version away but the installed one, with the notes about them and the settings kept beside the ones at `settings`: for
/// the uninstaller. Whatever else is in the folder stays, and the folder with it.
pub fn remove_all(settings: &Path) -> Result<(), String> {
    let place = Place::here().ok_or("no folder")?;
    let failed: Vec<String> = place.there().iter().filter_map(|v| remove(&place.folder(Some(v))).err().map(|e| format!("{v}: {e}"))).collect();
    place.forget();
    crate::config::forget_kept(settings);
    if failed.is_empty() { Ok(()) } else { Err(failed.join("; ")) }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::package::File;
    use crate::versions::State;

    /// A base of its own, in the temporary folder, which goes when it's dropped.
    pub(crate) struct Base(pub Place);

    impl Base {
        pub(crate) fn new(name: &str) -> Base {
            let base = std::env::temp_dir().join(format!("pms-unpack-{name}-{}", std::process::id()));
            std::fs::create_dir_all(&base).unwrap();
            std::fs::write(base.join("pmsd.exe"), "the base").unwrap();
            Base(Place { base })
        }

        /// A zip of `files` as `version`, and the list of them.
        pub(crate) fn zip(&self, version: &str, files: &[(&str, &[u8])]) -> (PathBuf, Package) {
            let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
            for (name, bytes) in files {
                zip.start_file(*name, zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated)).unwrap();
                zip.write_all(bytes).unwrap();
            }
            let bytes = zip.finish().unwrap().into_inner();
            let sha = |b: &[u8]| signing::hex(&Sha256::digest(b));
            let path = self.0.base.join(package::zip_name(version));
            std::fs::write(&path, &bytes).unwrap();
            let files = files.iter().map(|(name, b)| File { name: name.to_string(), size: b.len() as u64, sha256: sha(b) }).collect();
            (path, Package { version: version.into(), format: crate::versions::FORMAT, zip: package::zip_name(version), size: bytes.len() as u64, sha256: sha(&bytes), files })
        }

        pub(crate) fn unpack(&self, version: &str, files: &[(&str, &[u8])]) -> Result<PathBuf, String> {
            let (zip, p) = self.zip(version, files);
            unpack(&zip, package::text(&p).as_bytes(), &p, &self.0)
        }
    }

    impl Drop for Base {
        fn drop(&mut self) {
            // The folder this test made, in the temporary folder, with nothing in it but the test's own.
            let _ = std::fs::remove_dir_all(&self.0.base);
        }
    }

    const FILES: &[(&str, &[u8])] = &[("pmsd.exe", b"a daemon"), ("pms_tap.dll", b"a tap"), ("LICENSE.txt", b"yes")];

    #[test]
    fn its_unpacked_whole_and_goes_without_a_trace() {
        let base = Base::new("whole");
        let dir = base.unpack("0.1.14", FILES).unwrap();
        assert_eq!(dir, base.0.folder(Some("0.1.14")));
        assert!(whole(&dir, "0.1.14") && whole_through(&dir, "0.1.14").is_ok() && !whole(&dir, "0.1.15"));
        assert_eq!(std::fs::read(dir.join("pms_tap.dll")).unwrap(), b"a tap");
        // Again, over itself.
        assert_eq!(base.unpack("0.1.14", FILES), Ok(dir.clone()));
        // A byte changed: only the longer look sees it. One gone: either does.
        std::fs::write(dir.join("pms_tap.dll"), b"a tip").unwrap();
        assert!(whole(&dir, "0.1.14") && whole_through(&dir, "0.1.14").is_err());
        std::fs::remove_file(dir.join("pms_tap.dll")).unwrap();
        assert!(!whole(&dir, "0.1.14"));
        // What's broken is unpacked afresh, its own list if that's what is.
        assert_eq!(base.unpack("0.1.14", FILES), Ok(dir.clone()));
        assert!(whole_through(&dir, "0.1.14").is_ok());
        std::fs::write(dir.join(LIST), "\0\0\0").unwrap();
        assert_eq!(base.unpack("0.1.14", FILES), Ok(dir.clone()));
        assert!(whole_through(&dir, "0.1.14").is_ok());
        // And so is one of the same number that was made again.
        let again: &[(&str, &[u8])] = &[("pmsd.exe", b"a daemon"), ("pms_tap.dll", b"a tap"), ("LICENSE.txt", b"yep")];
        assert_eq!(base.unpack("0.1.14", again), Ok(dir.clone()));
        assert_eq!(std::fs::read(dir.join("LICENSE.txt")).unwrap(), b"yep");
        // Without a helper it still runs; without its part in the taskbar it doesn't.
        std::fs::remove_file(dir.join("LICENSE.txt")).unwrap();
        assert!(runs(&dir, "0.1.14") && !whole(&dir, "0.1.14"));
        std::fs::remove_file(dir.join("pms_tap.dll")).unwrap();
        assert!(!runs(&dir, "0.1.14"));
        // Cut short at its very start, with a list that's no list.
        remove(&dir).unwrap();
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(PARTIAL), "").unwrap();
        assert_eq!(base.unpack("0.1.14", FILES), Ok(dir.clone()));
        remove(&dir).unwrap();
        assert!(!dir.exists());
    }

    #[test]
    fn a_zip_thats_not_as_its_list_says_leaves_nothing() {
        let base = Base::new("wrong");
        let (zip, good) = base.zip("0.1.14", FILES);
        let changes: [fn(&mut Package); 6] = [
            |p| p.sha256 = "00".repeat(32),
            |p| p.size += 1,
            |p| p.files[1].sha256 = "00".repeat(32),
            |p| p.files[1].size -= 1,
            |p| p.files[2].name = "OTHER.txt".into(),
            |p| drop(p.files.pop()),
        ];
        for change in changes {
            let mut p = good.clone();
            change(&mut p);
            assert!(unpack(&zip, package::text(&p).as_bytes(), &p, &base.0).is_err(), "{p:?}");
            assert!(std::fs::read_dir(base.0.versions()).into_iter().flatten().next().is_none(), "{p:?}");
        }
    }

    #[test]
    fn only_what_nothing_needs_goes_and_never_anything_of_yours() {
        let base = Base::new("sweep");
        for version in ["0.1.14", "0.1.15", "0.1.16"] {
            base.unpack(version, FILES).unwrap();
        }
        base.0.save(&State { current: Some("0.1.16".into()), previous: Some("0.1.15".into()), ..State::default() }).unwrap();
        // One cut short; a folder of somebody's; and a file of somebody's in a version's that can go.
        let part = base.0.folder(Some("0.1.17"));
        std::fs::create_dir(&part).unwrap();
        std::fs::copy(base.0.folder(Some("0.1.16")).join(LIST), part.join(PARTIAL)).unwrap();
        std::fs::write(part.join("pmsd.exe"), "half").unwrap();
        let yours = base.0.versions().join("yours");
        std::fs::create_dir(&yours).unwrap();
        std::fs::write(base.0.folder(Some("0.1.14")).join("notes.txt"), "yours").unwrap();
        assert!(!whole(&part, "0.1.17"));
        sweep(&base.0);
        let mut there = base.0.there();
        there.sort();
        assert_eq!(there, ["0.1.14", "0.1.15", "0.1.16"]);
        assert!(!part.exists() && yours.exists() && base.0.folder(Some("0.1.14")).join("notes.txt").exists());
        assert!(whole(&base.0.folder(Some("0.1.15")), "0.1.15") && !whole(&base.0.folder(Some("0.1.14")), "0.1.14"));
    }

    #[test]
    fn versions_stay_while_somebody_else_is_at_them() {
        let base = Base::new("held-by-another");
        let dir = base.unpack("0.1.14", FILES).unwrap();
        let place = base.0.clone();
        std::thread::scope(|s| {
            let (has, had) = std::sync::mpsc::channel();
            let (end, ends) = std::sync::mpsc::channel::<()>();
            // (Another thread will do for another process: it's a thread's to have.)
            s.spawn(move || {
                let held = Hold::take(&place, Duration::ZERO);
                has.send(held.is_some()).unwrap();
                let _ = ends.recv();
            });
            assert!(had.recv().unwrap());
            sweep(&base.0);
            assert!(whole(&dir, "0.1.14") && Hold::take(&base.0, Duration::from_millis(50)).is_none());
            drop(end);
        });
        // Whoever's at them can sweep them, and which are needed has to be known.
        let _held = Hold::take(&base.0, Duration::ZERO).unwrap();
        base.0.save(&State { current: Some("0.1.14".into()), ..State::default() }).unwrap();
        let unread = std::os::windows::fs::OpenOptionsExt::share_mode(std::fs::OpenOptions::new().read(true), 0).open(base.0.versions().join("state.txt")).unwrap();
        sweep(&base.0);
        assert!(whole(&dir, "0.1.14"));
        drop(unread);
        base.0.save(&State::default()).unwrap();
        sweep(&base.0);
        assert!(!dir.exists());
    }

    #[test]
    fn a_file_in_use_keeps_the_rest_for_another_time() {
        use std::os::windows::fs::OpenOptionsExt;
        let base = Base::new("used");
        let dir = base.unpack("0.1.14", FILES).unwrap();
        let held = std::fs::OpenOptions::new().read(true).share_mode(1).open(dir.join("pms_tap.dll")).unwrap();
        assert!(remove(&dir).is_err());
        assert!(dir.join(LIST).exists() && !whole(&dir, "0.1.14"));
        drop(held);
        remove(&dir).unwrap();
    }
}
