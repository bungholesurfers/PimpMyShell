//! pms-release: makes the updater's release key, and writes and signs each release's manifest (pms/src/signing.rs).
//!
//!   pms-release keygen SECRET_FILE
//!       Makes a new Ed25519 key: writes its SECRET half, in hex, to SECRET_FILE and prints its PUBLIC half, for
//!       signing.rs's PUBLIC_KEYS. It never writes over a file that exists, nor into a source tree (a folder with a
//!       .git or Cargo.toml above it). Keep the secret somewhere safe: whoever holds it can publish updates every
//!       installed PimpMyShell will take.
//!
//!   pms-release pubkey [SECRET_FILE]
//!       Prints the PUBLIC half of the secret in SECRET_FILE (or, without one, in PMS_UPDATE_KEY), and whether
//!       signing.rs's PUBLIC_KEYS lists it. Writes nothing.
//!
//!   pms-release manifest INSTALLER VERSION OUT_DIR
//!       Writes OUT_DIR\pms-update.json for INSTALLER, which must be named for VERSION, and signs it into
//!       OUT_DIR\pms-update.json.sig with the secret in the environment variable PMS_UPDATE_KEY. It checks
//!       the signature against signing.rs's PUBLIC_KEYS, so a key the app doesn't know fails the release.
//!
//!   pms-release list FOLDER ZIP VERSION OUT_FILE
//!       Writes the list of what's in the portable ZIP, which was made of the files in FOLDER, for a version that
//!       installs itself (pms/src/package.rs). Needs no key.
//!
//!   pms-release package LIST ZIP VERSION OUT_DIR
//!       Checks that LIST, as `list` writes one, is VERSION's and ZIP's, and writes it as OUT_DIR\pms-package.json, signed
//!       into OUT_DIR\pms-package.json.sig as the manifest is. That alone lets nothing install itself: it takes the
//!       approval key's signature too, which is made by hand, elsewhere (pms-approve).

use ed25519_dalek::SigningKey;

// The updater's own code for what it checks, compiled in here rather than had from the pms crate: building this builds
// nothing else of PimpMyShell's, and nothing of anybody else's but the crates in its Cargo.toml. So the job that signs a
// release with its key (release.yml's sign) runs none of the build code the rest of the build does.
#[allow(dead_code)]
#[path = "../../pms/src/signing.rs"]
mod signing;
#[allow(dead_code)]
#[path = "../../pms/src/version.rs"]
mod version;
#[allow(dead_code)]
#[path = "../../pms/src/package.rs"]
mod package;

const USAGE: &str = "usage:
  pms-release keygen SECRET_FILE                  make a new release key (never overwrites a file)
  pms-release pubkey [SECRET_FILE]                print a secret key's public half (default: PMS_UPDATE_KEY)
  pms-release manifest INSTALLER VERSION OUT_DIR  write and sign a release's manifest (with PMS_UPDATE_KEY)
  pms-release list FOLDER ZIP VERSION OUT_FILE    write the list of what's in the portable zip
  pms-release package LIST ZIP VERSION OUT_DIR    check that list and sign it (with PMS_UPDATE_KEY)";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["keygen", file] => keygen(file),
        ["pubkey"] => pubkey(None),
        ["pubkey", file] => pubkey(Some(file)),
        ["manifest", installer, version, out] => manifest(installer, version, out),
        ["list", folder, zip, version, out] => list(folder, zip, version, out),
        ["package", list, zip, version, out] => package(list, zip, version, out),
        _ => Err(USAGE.into()),
    };
    if let Err(e) = result {
        eprintln!("pms-release: {e}");
        std::process::exit(1);
    }
}

fn keygen(file: &str) -> Result<(), String> {
    use std::io::Write;
    let path = std::path::absolute(file).map_err(|e| format!("{file}: {e}"))?;
    if path.exists() {
        return Err(format!("{} already exists; it may be a key that signs releases, so it is left alone. Name a new file.", path.display()));
    }
    // A secret inside a source tree is one `git add .` away from being published.
    if let Some(tree) = path.ancestors().skip(1).find(|dir| dir.join(".git").exists() || dir.join("Cargo.toml").exists()) {
        return Err(format!("{} is inside a source tree ({}); keep the secret key outside any repository.", path.display(), tree.display()));
    }
    let mut seed = [0u8; 32];
    getrandom::fill(&mut seed).map_err(|e| format!("no randomness: {e}"))?;
    let key = SigningKey::from_bytes(&seed);
    // create_new too, should the file appear between the check above and here.
    let mut out = std::fs::OpenOptions::new().write(true).create_new(true).open(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    writeln!(out, "{}", signing::hex(&key.to_bytes())).map_err(|e| format!("{}: {e}", path.display()))?;
    drop(out);
    // Read-only, a second guard against writing over it by hand.
    if let Ok(meta) = std::fs::metadata(&path) {
        let mut permissions = meta.permissions();
        permissions.set_readonly(true);
        let _ = std::fs::set_permissions(&path, permissions);
    }
    println!("SECRET key written to {} (read-only).", path.display());
    println!("  Keep it private and backed up. It goes in one place only: GitHub's PMS_UPDATE_KEY secret.");
    println!();
    println!("PUBLIC key (this one goes into PUBLIC_KEYS in pms/src/signing.rs):");
    println!("{}", signing::hex(&key.verifying_key().to_bytes()));
    Ok(())
}

fn pubkey(file: Option<&str>) -> Result<(), String> {
    let (key, from) = match file {
        Some(file) => (secret(&std::fs::read_to_string(file).map_err(|e| format!("{file}: {e}"))?, file)?, file.to_string()),
        None => (secret(&std::env::var("PMS_UPDATE_KEY").map_err(|_| "name a SECRET_FILE, or set PMS_UPDATE_KEY")?, "PMS_UPDATE_KEY")?, "PMS_UPDATE_KEY".to_string()),
    };
    let public = signing::hex(&key.verifying_key().to_bytes());
    println!("PUBLIC key of the secret in {from} (this one goes into PUBLIC_KEYS in pms/src/signing.rs):");
    println!("{public}");
    if signing::PUBLIC_KEYS.contains(&public.as_str()) {
        println!("  This build's signing.rs lists it: releases signed with it update this build.");
    } else {
        println!("  This build's signing.rs does NOT list it: releases signed with it would fail.");
    }
    Ok(())
}

/// The secret key in `text` (hex, as keygen writes it); `from` names where it came from, for errors.
fn secret(text: &str, from: &str) -> Result<SigningKey, String> {
    let bytes: [u8; 32] = signing::unhex(text.trim()).and_then(|b| b.try_into().ok()).ok_or(format!("{from} does not hold a secret key (32 bytes of hex)"))?;
    Ok(SigningKey::from_bytes(&bytes))
}

/// `version` without its `v`, if it is one.
fn plain(version: &str) -> Result<&str, String> {
    let version = version.strip_prefix('v').unwrap_or(version);
    version::parse(version).map(|_| version).ok_or(format!("{version:?} is not a version"))
}

/// A file's size and SHA-256.
fn sum(path: &std::path::Path) -> Result<(u64, String), String> {
    use sha2::{Digest, Sha256};
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok((bytes.len() as u64, signing::hex(&Sha256::digest(&bytes))))
}

/// Signs `text` with the secret in PMS_UPDATE_KEY, and writes both into `out`: as `name`, and `signature_name`.
fn sign(text: &str, out: &str, name: &str, signature_name: &str) -> Result<(), String> {
    use ed25519_dalek::Signer;
    let key = secret(&std::env::var("PMS_UPDATE_KEY").map_err(|_| "PMS_UPDATE_KEY is not set")?, "PMS_UPDATE_KEY")?;
    let signature = signing::hex(&key.sign(text.as_bytes()).to_bytes());
    signing::signed(text.as_bytes(), &signature, signing::PUBLIC_KEYS)
        .map_err(|e| format!("{e} (is the key's public half, {}, in signing.rs?)", signing::hex(&key.verifying_key().to_bytes())))?;
    let out = std::path::Path::new(out);
    std::fs::write(out.join(name), text).map_err(|e| e.to_string())?;
    std::fs::write(out.join(signature_name), &signature).map_err(|e| e.to_string())?;
    println!("{text}");
    Ok(())
}

fn list(folder: &str, zip: &str, version: &str, out: &str) -> Result<(), String> {
    let version = plain(version)?;
    let mut files = Vec::new();
    for entry in std::fs::read_dir(folder).map_err(|e| format!("{folder}: {e}"))? {
        let path = entry.map_err(|e| format!("{folder}: {e}"))?.path();
        let (size, sha256) = sum(&path)?;
        if std::fs::read(&path).is_ok_and(|b| signing::for_trials(&b)) {
            return Err(format!("{} is of a build for trying updates out (--features trial): no release may be", path.display()));
        }
        files.push(package::File { name: path.file_name().unwrap_or_default().to_string_lossy().into(), size, sha256 });
    }
    files.sort_by(|a, b| a.name.cmp(&b.name));
    let (size, sha256) = sum(std::path::Path::new(zip))?;
    let text = package::text(&package::Package { version: version.into(), format: package::FORMAT, zip: package::zip_name(version), size, sha256, files });
    package::read(text.as_bytes())?;
    std::fs::write(out, &text).map_err(|e| format!("{out}: {e}"))
}

fn package(list: &str, zip: &str, version: &str, out: &str) -> Result<(), String> {
    let text = std::fs::read_to_string(list).map_err(|e| format!("{list}: {e}"))?;
    let p = package::read(text.as_bytes())?;
    if p.version != plain(version)? {
        return Err(format!("{list} is {}'s, not {version}'s", p.version));
    }
    if sum(std::path::Path::new(zip))? != (p.size, p.sha256.clone()) {
        return Err(format!("{zip} is not the zip {list} is of"));
    }
    sign(&text, out, package::LIST, package::SIGNATURE)
}

fn manifest(installer: &str, version: &str, out: &str) -> Result<(), String> {
    let version = plain(version)?;
    let path = std::path::Path::new(installer);
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or_default();
    if name != signing::installer_name(version) {
        return Err(format!("the installer {name:?} is not named for {version}"));
    }
    let (size, sha256) = sum(path)?;
    let m = signing::Manifest { version: version.into(), installer: name.into(), size, sha256 };
    sign(&signing::manifest_json(&m), out, signing::MANIFEST, signing::SIGNATURE)
}
