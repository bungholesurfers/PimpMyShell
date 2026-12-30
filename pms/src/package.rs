//! A whole version of PimpMyShell, as an update that installs itself takes it: the release's portable zip, and a list of what's in it,
//! `pms-package.json`, published beside it. Shared with the release tool, which writes and signs the list (pms-release compiles this
//! file in, as it does signing.rs), and so nothing but the list is here: unpacking it is unpack.rs.
//!
//! The list names each file, its size and its SHA-256, and the zip's own. The release key signs it (`pms-package.json.sig`), as it
//! does the manifest an installer comes with. That's enough for an update somebody clicks. For one that installs itself a second
//! signature has to be there too: `update/v0.1.14.sig` in the repository, by the approval key, which GitHub never has. Its owner signs
//! only what GitHub vouches was built of the very source they have (pms-approve), so whoever got into the account the releases are
//! made with can't have a version of their own put itself on anybody's PC. They could have one that was approved before do it, where
//! what's there is older: an approval is for good.

use crate::{signing, version};

/// Which format of `state.txt` this version goes by (versions.rs), and says in its list that it does.
pub const FORMAT: u32 = 1;
/// The list's file name in a release, and its signature's.
pub const LIST: &str = "pms-package.json";
pub const SIGNATURE: &str = "pms-package.json.sig";
/// What the approval key signs is this, and the list's bytes after it: a signature of its for anything else is no approval.
const APPROVES: &[u8] = b"This version of PimpMyShell may install itself:\n";
/// The daemon, which every version has.
pub const DAEMON: &str = "pmsd.exe";
/// The most files a version may be of, and the most bytes one, or the zip, may have.
pub(crate) const MOST_FILES: usize = 64;
pub(crate) const MOST_BYTES: u64 = 256 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq)]
pub struct File {
    pub name: String,
    pub size: u64,
    pub sha256: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Package {
    pub version: String,
    /// Which format of `state.txt` it goes by (versions.rs): the version that installs it has to know that one.
    pub format: u32,
    pub zip: String,
    pub size: u64,
    pub sha256: String,
    pub files: Vec<File>,
}

/// The zip's file name for `version`, the only one a list may name.
pub fn zip_name(version: &str) -> String {
    format!("pms-portable-{version}.zip")
}

/// Where `version`'s approval is, in the repository.
pub fn approval_file(version: &str) -> String {
    format!("update/v{version}.sig")
}

/// The list's bytes, as the release tool writes and signs them.
pub fn text(p: &Package) -> String {
    let files: Vec<_> = p.files.iter().map(|f| serde_json::json!({ "name": f.name, "size": f.size, "sha256": f.sha256 })).collect();
    serde_json::json!({ "version": p.version, "format": p.format, "zip": p.zip, "size": p.size, "sha256": p.sha256, "files": files }).to_string()
}

/// What's signed to approve the list in `bytes`.
pub fn approving(bytes: &[u8]) -> Vec<u8> {
    [APPROVES, bytes].concat()
}

/// Whether `name` can only be a file in the folder it's put in: letters, digits, `.`, `-` and `_`, and none of the names Windows keeps
/// for devices.
fn plain_name(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or_default().to_ascii_uppercase();
    let device = ["CON", "PRN", "AUX", "NUL"].contains(&stem.as_str()) || (stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")) && stem.ends_with(|c: char| c.is_ascii_digit()));
    (1..=64).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b)) && name.starts_with(|c: char| c.is_ascii_alphanumeric()) && !name.ends_with('.') && !device
}

/// The list in `bytes`, if it's well formed: a plain version, the zip named for it, plain file names, each once, the daemon among them.
/// Whoever calls it has checked who signed it, or put it there.
pub fn read(bytes: &[u8]) -> Result<Package, String> {
    let v: serde_json::Value = serde_json::from_slice(bytes).map_err(|e| format!("the package's list is not JSON: {e}"))?;
    let word = |v: &serde_json::Value, k: &str| v[k].as_str().map(str::to_string).ok_or(format!("the package's list has no {k}"));
    let number = |v: &serde_json::Value, k: &str| v[k].as_u64().ok_or(format!("the package's list has no {k}"));
    let hash = |v: &serde_json::Value| {
        let h = word(v, "sha256")?.to_lowercase();
        (h.len() == 64 && signing::unhex(&h).is_some()).then_some(h).ok_or("a SHA-256 in the package's list is not 32 bytes of hex".to_string())
    };
    let size = |v: &serde_json::Value| number(v, "size").and_then(|n| (n <= MOST_BYTES).then_some(n).ok_or(format!("the package's list has a file of {n} bytes")));
    let files = v["files"].as_array().ok_or("the package's list has no files")?;
    let files = files.iter().map(|f| Ok(File { name: word(f, "name")?, size: size(f)?, sha256: hash(f)? })).collect::<Result<Vec<_>, String>>()?;
    let p = Package { version: word(&v, "version")?, format: number(&v, "format")?.try_into().map_err(|_| "the package's format is no format")?, zip: word(&v, "zip")?, size: size(&v)?, sha256: hash(&v)?, files };
    let (a, b, c) = version::parse(&p.version).ok_or(format!("the package's version {:?} is not a version", p.version))?;
    if p.version != format!("{a}.{b}.{c}") || p.zip != zip_name(&p.version) {
        return Err(format!("the package's list names an unexpected zip, {:?}", p.zip));
    }
    if p.files.len() > MOST_FILES {
        return Err(format!("the package's list has {} files", p.files.len()));
    }
    let mut seen = Vec::new();
    for f in &p.files {
        let name = f.name.to_ascii_lowercase();
        if !plain_name(&f.name) || name == LIST || seen.contains(&name) {
            return Err(format!("the package's list has an unexpected file, {:?}", f.name));
        }
        seen.push(name);
    }
    if !p.files.iter().any(|f| f.name == DAEMON) {
        return Err(format!("the package's list has no {DAEMON}"));
    }
    Ok(p)
}

/// The list in `bytes`, if it may install itself: one of `keys` has signed it, and one of `approvals` has approved it. `approval` can
/// hold several signatures, one a line (`signing::signed`).
pub fn verify(bytes: &[u8], signature: &str, approval: &str, keys: &[&str], approvals: &[&str]) -> Result<Package, String> {
    signing::signed(bytes, signature, keys)?;
    signing::signed(&approving(bytes), approval, approvals).map_err(|e| format!("not approved to install itself: {e}"))?;
    read(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    fn some() -> Package {
        let file = |name: &str| File { name: name.into(), size: 3, sha256: "ab".repeat(32) };
        Package { version: "0.1.14".into(), format: 1, zip: zip_name("0.1.14"), size: 9, sha256: "cd".repeat(32), files: ["pmsd.exe", "pms_tap.dll", "LICENSE.txt"].map(file).to_vec() }
    }

    #[test]
    fn it_reads_back_as_it_was_written() {
        assert_eq!(read(text(&some()).as_bytes()), Ok(some()));
    }

    #[test]
    fn it_takes_both_signatures() {
        let (release, approval) = (SigningKey::from_bytes(&[7; 32]), SigningKey::from_bytes(&[9; 32]));
        let public = |k: &SigningKey| signing::hex(&k.verifying_key().to_bytes());
        let (keys, approvals) = (public(&release), public(&approval));
        let sign = |k: &SigningKey, bytes: &[u8]| signing::hex(&k.sign(bytes).to_bytes());
        let list = text(&some());
        let bytes = list.as_bytes();
        let (good, ok) = (sign(&release, bytes), sign(&approval, &approving(bytes)));
        assert_eq!(verify(bytes, &good, &ok, &[&keys], &[&approvals]), Ok(some()));
        // The release key alone, whatever it signs, is no approval; nor is the approval key's word for something else.
        for bad in [good.clone(), sign(&release, &approving(bytes)), sign(&approval, bytes), String::new()] {
            assert!(verify(bytes, &good, &bad, &[&keys], &[&approvals]).is_err());
        }
        // Nor does the approval key stand for the release's; and a build that knows no approval key takes none.
        assert!(verify(bytes, &sign(&approval, bytes), &ok, &[&keys], &[&approvals]).is_err());
        assert!(verify(bytes, &good, &ok, &[&keys], &[]).is_err());
        assert!(verify(list.replace("0.1.14", "0.1.15").as_bytes(), &good, &ok, &[&keys], &[&approvals]).is_err());
    }

    /// A key's been changed for another: a version approved with both is taken by a copy that knows either, and by nobody else.
    #[test]
    fn approved_with_two_keys_its_taken_by_who_knows_either() {
        let (release, old, new) = (SigningKey::from_bytes(&[7; 32]), SigningKey::from_bytes(&[9; 32]), SigningKey::from_bytes(&[10; 32]));
        let public = |k: &SigningKey| signing::hex(&k.verifying_key().to_bytes());
        let sign = |k: &SigningKey, bytes: &[u8]| signing::hex(&k.sign(bytes).to_bytes());
        let list = text(&some());
        let bytes = list.as_bytes();
        let good = sign(&release, bytes);
        let approved = |by: &[&SigningKey], known: &SigningKey| {
            let lines: String = by.iter().map(|k| sign(k, &approving(bytes)) + "\n").collect();
            assert!(lines.len() as u64 <= signing::MAX_SIGNATURES);
            verify(bytes, &good, &lines, &[&public(&release)], &[&public(known)]).is_ok()
        };
        assert!(approved(&[&old], &old) && !approved(&[&old], &new));
        for by in [[&old, &new], [&new, &old]] {
            assert!(approved(&by, &old) && approved(&by, &new) && !approved(&by, &release));
        }
    }

    #[test]
    fn nothing_in_it_can_be_put_anywhere_else() {
        for bad in ["../pms.exe", "..\\pms.exe", "a/b", "C:x", "pms.exe:stream", "", ".", "..", ".hidden", "name.", "nul.txt", "COM1", "pms-package.json", "PMSD.EXE", "é.exe"] {
            let mut p = some();
            p.files.push(File { name: bad.into(), ..p.files[0].clone() });
            assert!(read(text(&p).as_bytes()).is_err(), "{bad:?}");
        }
        let changes: [fn(&mut Package); 6] = [|p| p.zip = "other.zip".into(), |p| p.version = "v0.1.14".into(), |p| p.sha256 = "cd".into(), |p| p.size = MOST_BYTES + 1, |p| drop(p.files.remove(0)), |p| p.files[1].sha256 = "zz".repeat(32)];
        for change in changes {
            let mut p = some();
            change(&mut p);
            assert!(read(text(&p).as_bytes()).is_err(), "{p:?}");
        }
        assert!(read(b"[]").is_err() && read(b"").is_err());
    }
}
