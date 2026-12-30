//! pms-approve: the key that lets a version of PimpMyShell install itself, and the approving of one (pms/src/package.rs).
//!
//! Releases are made and signed on GitHub, so whoever got into the account there could publish one. This key is never there: it's made
//! here, by whoever looks after PimpMyShell, and kept in a file that's no use without its passphrase. A version installs itself on
//! nobody's PC until it's been approved with it.
//!
//!   pms-approve key FILE
//!       Makes a key: writes it to FILE, sealed with a passphrase you choose, and prints its PUBLIC half, for signing.rs's
//!       APPROVAL_KEYS. It never writes over a file, nor into a source tree. Keep a copy of the file somewhere else than this PC,
//!       and the passphrase somewhere else than that. Without either, no more versions can be approved with it: a new key, whose
//!       public half goes out in a version people install by hand, is what there is then.
//!
//!   pms-approve check VERSION
//!       Before a release is installed to be tried, a draft too: looks whether it's what this copy of the source makes. Gets its list,
//!       the list's signature, its zip and its installer from GitHub (with `gh`), and checks that the tag on GitHub is the commit it is
//!       here, that GitHub vouches (its attestations) that release.yml built the zip and the installer of that very commit on a machine
//!       of GitHub's, that the release key signed the list, and that the zip and every file in it are as it says. Needs no key. The
//!       installer that was checked is kept, in target/checked: that's the one to install. Whoever got into the account could have put
//!       anything in a release, and what's tried runs on the PC where the passphrase is typed.
//!
//!   pms-approve sign VERSION FILE [FOLDER]
//!       Approves VERSION, a release that's published: checks all that `check` does but the installer, and that what's in the zip is, to
//!       the byte, the copy that was tried, in FOLDER (the installed one, without it); shows what it's about to approve; and once it has
//!       the passphrase, writes update/vVERSION.sig, to be committed. What's approved is so for good: every PC that has it switched on
//!       takes that version's word from then on. Where there's one already, by another key, this one's goes on a line of its own after
//!       it: the first has to be by a key the version itself knows, and a key that's no longer listed can sign after that, for the copies
//!       that know no other.
//!
//! `cargo xtask approval-key FILE`, `cargo xtask approve --check VERSION` and `cargo xtask approve VERSION FILE` build and run it. The
//! passphrase is only ever typed at a console: never taken from a pipe, a command line or an environment variable.

mod key;

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;

// The updater's own code for what it checks, as in pms-release.
#[allow(dead_code)]
#[path = "../../pms/src/package.rs"]
mod package;
#[allow(dead_code)]
#[path = "../../pms/src/signing.rs"]
mod signing;
#[allow(dead_code)]
#[path = "../../pms/src/version.rs"]
mod version;

const REPO: &str = "bungholesurfers/PimpMyShell";
/// The workflow that builds the releases, and has GitHub vouch for them.
const WORKFLOW: &str = ".github/workflows/release.yml";
const USAGE: &str = "usage:
  pms-approve key FILE            make an approval key, sealed with a passphrase (never overwrites a file)
  pms-approve check VERSION       before a release is installed to be tried: whether it was built of the source that's here
  pms-approve sign VERSION FILE [FOLDER]
                                  approve a published release to install itself, with the key in FILE, once it's been
                                  tried: FOLDER is where, if not the installed PimpMyShell";

type Result<T = ()> = std::result::Result<T, String>;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["key", file] => make(file),
        ["check", version] => check(version),
        ["sign", version, file] => approve(version, file, None),
        ["sign", version, file, folder] => approve(version, file, Some(folder)),
        _ => Err(USAGE.into()),
    };
    if let Err(e) = result {
        eprintln!("pms-approve: {e}");
        std::process::exit(1);
    }
}

/// The source tree this was built from.
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("pms-approve lies in the workspace").to_path_buf()
}

fn make(file: &str) -> Result {
    let path = std::path::absolute(file).map_err(|e| format!("{file}: {e}"))?;
    key::may_be_at(&path)?;
    println!("This makes the key that lets new versions of PimpMyShell install themselves.");
    println!("Its file is no use without the passphrase, and nobody can get either back for you.");
    println!();
    let passphrase = key::ask("Choose a passphrase (it isn't shown): ")?;
    key::good_enough(&passphrase)?;
    if *key::ask("The same again: ")? != *passphrase {
        return Err("those weren't the same; nothing was written".into());
    }
    let key = key::random()?;
    key::write(&path, &key, &passphrase)?;
    // Read back before anybody relies on it.
    if key::open(&path, &passphrase)?.to_bytes() != key.to_bytes() {
        return Err(format!("{} doesn't read back as it was written: don't use it", path.display()));
    }
    println!();
    println!("The key is in {}", path.display());
    println!("  Copy it somewhere that isn't this PC, and keep the passphrase somewhere that isn't that.");
    println!();
    println!("Its PUBLIC half, which anybody may see (it goes in APPROVAL_KEYS in pms/src/signing.rs):");
    println!("{}", signing::hex(&key.verifying_key().to_bytes()));
    Ok(())
}

/// Runs `program` in the source tree, and gives what it says.
fn said(program: &str, args: &[&str]) -> Result<String> {
    let out = Command::new(program).args(args).current_dir(root()).output().map_err(|e| format!("{program}: {e}"))?;
    if !out.status.success() {
        return Err(format!("{program} {}: {}", args.join(" "), String::from_utf8_lossy(&out.stderr).trim()));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// A folder in the temporary one for what's fetched, which goes, with what was put there, when this is dropped.
struct Fetched {
    dir: PathBuf,
    names: Vec<String>,
}

impl Fetched {
    fn new(names: Vec<String>) -> Result<Fetched> {
        let dir = std::env::temp_dir().join(format!("pms-approve-{}", std::process::id()));
        std::fs::create_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        Ok(Fetched { dir, names })
    }
}

impl Drop for Fetched {
    fn drop(&mut self) {
        for name in &self.names {
            let _ = std::fs::remove_file(self.dir.join(name));
        }
        let _ = std::fs::remove_dir(&self.dir);
    }
}

/// The size and SHA-256 of what `from` holds.
fn sum(from: &mut impl Read) -> Result<(u64, String)> {
    use sha2::{Digest, Sha256};
    let (mut size, mut hash, mut buf) = (0u64, Sha256::new(), vec![0u8; 128 * 1024]);
    loop {
        match from.read(&mut buf).map_err(|e| e.to_string())? {
            0 => return Ok((size, signing::hex(&hash.finalize()))),
            n => {
                size += n as u64;
                hash.update(&buf[..n]);
            }
        }
    }
}

/// Where the version `version` was tried, if nobody says: the installed copy, or its own folder there if it came by itself.
fn tried_in(version: &str) -> Result<PathBuf> {
    let local = std::env::var_os("LOCALAPPDATA").ok_or("no %LOCALAPPDATA%: say which folder it was tried in")?;
    let base = PathBuf::from(local).join("Programs").join("PimpMyShell");
    let own = base.join("versions").join(version);
    Ok(if own.is_dir() { own } else { base })
}

/// Whether what's in `folder` is what the list `p` is of. Whoever got into the account on GitHub could have released anything: the
/// copy that was tried has to be the very one that's approved.
fn was_tried(folder: &Path, p: &package::Package) -> Result {
    for f in &p.files {
        let path = folder.join(&f.name);
        let there = std::fs::File::open(&path).map_err(|e| format!("{}: {e}. Install {} and try it first, or say which folder it was tried in", path.display(), p.version))?;
        if sum(&mut std::io::BufReader::new(there))? != (f.size, f.sha256.clone()) {
            return Err(format!("{} isn't the released one: what was tried there is another build. Install the release and try that", path.display()));
        }
    }
    Ok(())
}

/// Whether `zip` is what the list `p` says, itself and every file in it, and has nothing else in it.
fn as_listed(zip: &Path, p: &package::Package) -> Result {
    let file = || std::fs::File::open(zip).map_err(|e| format!("{}: {e}", p.zip));
    if sum(&mut file()?)? != (p.size, p.sha256.clone()) {
        return Err(format!("{} isn't the one its list is of", p.zip));
    }
    let mut archive = zip::ZipArchive::new(std::io::BufReader::new(file()?)).map_err(|e| format!("{}: {e}", p.zip))?;
    if archive.len() != p.files.len() {
        return Err(format!("{} has {} files, its list {}", p.zip, archive.len(), p.files.len()));
    }
    for f in &p.files {
        // No more of it than there should be, and a byte, which is enough to tell: a small zip can unpack to more than there's memory for.
        let mut inside = Vec::new();
        archive.by_name(&f.name).map_err(|e| format!("{}: {e}", f.name))?.take(f.size + 1).read_to_end(&mut inside).map_err(|e| format!("{}: {e}", f.name))?;
        if sum(&mut &inside[..])? != (f.size, f.sha256.clone()) {
            return Err(format!("{} isn't as the list has it", f.name));
        }
        if signing::for_trials(&inside) {
            return Err(format!("{} is of a build for trying updates out: it takes versions that anybody could sign", f.name));
        }
    }
    Ok(())
}

/// `version` without its `v`, its tag, and which commit that is here, which has to be the one it is on GitHub.
fn tagged(version: &str) -> Result<(&str, String, String)> {
    let version = version.strip_prefix('v').unwrap_or(version);
    version::parse(version).ok_or(format!("{version:?} is not a version"))?;
    let tag = format!("v{version}");
    println!("Looking at {tag} on GitHub...");
    let there = said("gh", &["api", &format!("repos/{REPO}/commits/{tag}"), "--jq", ".sha"])?;
    let here = said("git", &["rev-parse", &format!("{tag}^{{commit}}")]).map_err(|e| format!("this copy of the source hasn't {tag} ({e})"))?;
    if there != here {
        return Err(format!("{tag} on GitHub is commit {there}, and here it's {here}. If you didn't move it, somebody else did: don't install it, nor approve it"));
    }
    Ok((version, tag, here))
}

/// Whether GitHub vouches for `file` (its attestation of it): that the release workflow built it, of `commit`, on a machine of GitHub's.
/// Whoever got into the account could sign what they like with the release key, but not have this said of what they built elsewhere.
fn vouched(file: &Path, commit: &str) -> Result {
    let (path, workflow) = (file.to_string_lossy(), format!("{REPO}/{WORKFLOW}"));
    said("gh", &["attestation", "verify", &path, "--repo", REPO, "--signer-workflow", &workflow, "--source-digest", commit, "--deny-self-hosted-runners"])
        .map(drop)
        .map_err(|e| format!("GitHub doesn't vouch that {WORKFLOW} built {} of {commit}, which the tag is here. Don't install it, nor approve it ({e})", file.file_name().unwrap_or_default().to_string_lossy()))
}

/// What's been fetched of a release, and found to be what this copy of the source makes.
struct Release {
    list: Vec<u8>,
    signature: String,
    package: package::Package,
    fetched: Fetched,
}

/// Fetches `version`'s list, that one's signature and the zip, and the `installer` if it's named, and looks whether they're what
/// `commit` makes.
fn fetch(version: &str, tag: &str, commit: &str, installer: Option<&str>) -> Result<Release> {
    let zip = package::zip_name(version);
    let names = [package::LIST, package::SIGNATURE, zip.as_str()].into_iter().chain(installer).map(String::from).collect();
    let fetched = Fetched::new(names)?;
    let dir = fetched.dir.to_string_lossy().into_owned();
    let patterns = fetched.names.iter().flat_map(|name| ["--pattern", name.as_str()]);
    let args: Vec<&str> = ["release", "download", tag, "--repo", REPO, "--dir", dir.as_str()].into_iter().chain(patterns).collect();
    said("gh", &args)?;
    // First of all, before anything's read of what's in them.
    for name in std::iter::once(zip.as_str()).chain(installer) {
        vouched(&fetched.dir.join(name), commit)?;
    }
    let read = |name: &str| std::fs::read(fetched.dir.join(name)).map_err(|e| format!("{tag}'s {name}: {e}"));
    let list = read(package::LIST)?;
    let signature = String::from_utf8(read(package::SIGNATURE)?).map_err(|_| "the list's signature is not text")?;
    signing::signed(&list, &signature, signing::PUBLIC_KEYS).map_err(|e| format!("the release key didn't sign {tag}'s list: {e}"))?;
    let p = package::read(&list)?;
    if p.version != version {
        return Err(format!("{tag}'s list is {}'s", p.version));
    }
    as_listed(&fetched.dir.join(&zip), &p)?;
    Ok(Release { list, signature, package: p, fetched })
}

fn check(version: &str) -> Result {
    let (version, tag, here) = tagged(version)?;
    let installer = signing::installer_name(version);
    let release = fetch(version, &tag, &here, Some(&installer))?;
    // The very file that was looked at is the one to install: what's on GitHub could be another by the time it's fetched again.
    let dir = root().join("target").join("checked");
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let kept = dir.join(&installer);
    std::fs::copy(release.fetched.dir.join(&installer), &kept).map_err(|e| format!("{}: {e}", kept.display()))?;
    println!();
    println!("{tag} is what this copy of the source makes: GitHub vouches that it built it of {}", said("git", &["log", "-1", "--format=%h, %s", &here])?);
    println!("  Install this one to try it: {}", kept.display());
    Ok(())
}

/// Whether a version whose pmsd.exe is `daemon` finds itself approved once the key `public` has signed too, `there` being the approvals
/// it has: one that didn't would be gone back from wherever it was taken. So the first to sign is a key that it knows, and one that
/// only the copies from before it know can sign beside that. `listed`: the keys there are.
fn finds_itself(daemon: &[u8], listed: &[&str], public: &str, approving: &[u8], there: &str) -> bool {
    let known: Vec<&str> = listed.iter().copied().filter(|k| signing::knows(daemon, k)).collect();
    signing::knows(daemon, public) || signing::signed(approving, there, &known).is_ok()
}

/// The approvals `there` are of a version, with `approval` on a line of its own after them.
fn beside(there: &str, approval: &str) -> Result<String> {
    let all: Vec<&str> = there.lines().map(str::trim).filter(|l| !l.is_empty()).chain([approval]).collect();
    let text = all.join("\n") + "\n";
    if text.len() as u64 > signing::MAX_SIGNATURES {
        return Err(format!("that would be {} approvals of it, more than are read", all.len()));
    }
    Ok(text)
}

fn approve(version: &str, file: &str, folder: Option<&str>) -> Result {
    let path = Path::new(file);
    let public = key::public(path)?;
    let (version, tag, here) = tagged(version)?;
    let out = root().join(package::approval_file(version));
    let there = match std::fs::read_to_string(&out) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        text => text.map_err(|e| format!("{}: {e}", out.display()))?,
    };
    if there.is_empty() && !signing::APPROVAL_KEYS.contains(&public.as_str()) {
        return Err(format!("this key's public half, {public}, isn't in APPROVAL_KEYS (pms/src/signing.rs): no version would take what it signs"));
    }
    let release: serde_json::Value = serde_json::from_str(&said("gh", &["release", "view", &tag, "--repo", REPO, "--json", "isDraft,publishedAt"])?).map_err(|e| format!("gh: {e}"))?;
    if release["isDraft"].as_bool() != Some(false) {
        return Err(format!("{tag} is still a draft: publish it first"));
    }
    let Release { list, signature, package: p, .. } = fetch(version, &tag, &here, None)?;
    let approving = package::approving(&list);
    if signing::signed(&approving, &there, &[public.as_str()]).is_ok() {
        return Err(format!("this key's approval is in {} already", out.display()));
    }
    let folder = folder.map_or_else(|| tried_in(version), |f| Ok(PathBuf::from(f)))?;
    was_tried(&folder, &p)?;
    let daemon = folder.join(package::DAEMON);
    let daemon = std::fs::read(&daemon).map_err(|e| format!("{}: {e}", daemon.display()))?;
    if !finds_itself(&daemon, signing::APPROVAL_KEYS, &public, &approving, &there) {
        return Err(format!("{version} doesn't know this key: its public half, {public}, isn't in its {}. It would find itself not approved, and be gone back from. Approve it first with a key that was in APPROVAL_KEYS when it was built", package::DAEMON));
    }
    println!();
    println!("  PimpMyShell {version}, published {}", release["publishedAt"].as_str().unwrap_or("?"));
    println!("  tag        {tag}, which is {}", said("git", &["log", "-1", "--format=%h, %s", &here])?);
    println!("  built      of that commit, by {WORKFLOW} on a machine of GitHub's, as GitHub vouches");
    println!("  {} files, {:.1} MB zipped, signed by the release key, each as its list says", p.files.len(), p.size as f64 / 1e6);
    println!("  SHA-256    {}", p.sha256);
    println!("  the same, to the byte, as what's in {}", folder.display());
    if !signing::knows(&daemon, &public) {
        println!("  approved already with a key that it knows; this one's for the copies from before it, which know no other");
    }
    println!();
    println!("Approved, it installs itself for everybody who has that switched on: on the latest channel as soon as the approval is on");
    println!("main, and on the stable one once stable.txt names it. It can't be taken back, only followed by a newer version.");
    println!("Stop here (Ctrl+C) unless you have used that copy for a while.");
    println!();
    let key = key::open(path, &key::ask("Your passphrase: ")?)?;
    let approval = key::sign(&key, &approving);
    package::verify(&list, &signature, &approval, signing::PUBLIC_KEYS, &[public.as_str()])?;
    std::fs::write(&out, beside(&there, &approval)?).map_err(|e| format!("{}: {e}", out.display()))?;
    println!();
    println!("Approved: {}", out.display());
    println!("  It counts once it's on main: at once on the latest channel, and on the stable one with update/stable.txt saying {tag}.");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_the_version_doesnt_know_signs_only_beside_one_it_does() {
        let (old, new) = (key::random().unwrap(), key::random().unwrap());
        let public = |k: &ed25519_dalek::SigningKey| signing::hex(&k.verifying_key().to_bytes());
        let (old_public, new_public) = (public(&old), public(&new));
        let listed = [old_public.as_str(), new_public.as_str()];
        let approving = package::approving(b"a list");
        let daemon = format!("MZ {new_public} and the rest");
        let finds = |public: &str, there: &str| finds_itself(daemon.as_bytes(), &listed, public, &approving, there);
        assert!(finds(&new_public, "") && !finds(&old_public, ""));
        let first = beside("", &key::sign(&new, &approving)).unwrap();
        assert!(finds(&old_public, &first));
        // Not beside its approval of something else, nor another that it doesn't know.
        for there in [key::sign(&new, b"another list"), key::sign(&old, &approving)] {
            assert!(!finds(&old_public, &there));
        }
        // Each finds its own then, however the file's lines ended.
        let both = beside(&first.replace('\n', "\r\n"), &key::sign(&old, &approving)).unwrap();
        assert_eq!(both.lines().count(), 2);
        for key in listed {
            assert_eq!(signing::signed(&approving, &both, &[key]), Ok(()));
        }
    }

    #[test]
    fn there_are_no_more_approvals_than_are_read() {
        let one = "ab".repeat(64);
        let mut there = String::new();
        for _ in 0..7 {
            there = beside(&there, &one).unwrap();
        }
        assert!(there.len() as u64 <= signing::MAX_SIGNATURES && beside(&there, &one).is_err());
    }
}
