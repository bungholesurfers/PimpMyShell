//! The update manifest and its signature, shared by the updater (`update.rs`) and the release tool
//! (pms-release/src/main.rs, which compiles this file in), which writes and signs the manifest for each release.
//!
//! The manifest is a small JSON file, `pms-update.json`, published with each release: the version, the
//! installer's file name, its size and its SHA-256. `pms-update.json.sig` beside it is an Ed25519 signature of
//! the manifest's exact bytes, in hex, made with the release key (PMS_UPDATE_KEY). The updater believes a
//! manifest only if one of PUBLIC_KEYS verifies it, so neither GitHub nor anything between it and the user can hand
//! PimpMyShell an installer the key's holder did not publish. Several keys may be listed, to change keys without
//! stranding the copies that know only the old one.

/// The manifest's file name in a release, and its signature's.
pub const MANIFEST: &str = "pms-update.json";
pub const SIGNATURE: &str = "pms-update.json.sig";

/// The keys a manifest may be signed with, as hex: the public halves of the release key (`pms-release keygen`
/// prints one, `pms-release pubkey` again from the secret file). Never a secret half: this file is public.
pub const PUBLIC_KEYS: &[&str] = &["940d82074be3a2ab46657a0a0e4daa7f6fc4fd3d3711210e4035a0e694e7c68e"];

/// The keys that approve a version to install itself, as hex: public halves again. The secret half is never on GitHub, nor on any
/// machine that builds a release, and its holder signs each version by hand (package.rs). With none listed, nothing installs itself.
/// A new key goes beside the old one, or takes its place, and each version is approved with both (`signed`) for as long as anybody
/// has a copy that knows only the old.
pub const APPROVAL_KEYS: &[&str] = &["64af804a96722de03c6093332e1b9f04495bfff9346310bf41df14f9c2d34cc9"];

/// The most bytes a signature's file may have: one signature a line (`signed`), and room for seven.
pub const MAX_SIGNATURES: u64 = 1024;

/// The public halves of the keys that sign for a build made for trying updates out (`--features trial`): `[1; 32]` and `[2; 32]`, which
/// are secret from nobody. No other build has these in it, and what makes and approves releases looks (`for_trials`).
pub const TRIAL_KEYS: &[&str] = &["8a88e3dd7409f195fd52db2d3cba5d72ca6709bf1d94121bf3748801b40f6f5c", "8139770ea87d175f56a35466c34c7ecccb8d8a91b4ee37a25df60f5b8fc9b394"];

/// Whether `program` is of a build made for trying updates out.
pub fn for_trials(program: &[u8]) -> bool {
    TRIAL_KEYS.iter().any(|k| knows(program, k))
}

/// Whether `program` has `key` (a public half, in hex) in it, as one that takes what that key signs has to.
pub fn knows(program: &[u8], key: &str) -> bool {
    !key.is_empty() && program.windows(key.len()).any(|w| w == key.as_bytes())
}

/// What a manifest says.
#[derive(Clone, Debug, PartialEq)]
pub struct Manifest {
    pub version: String,
    pub installer: String,
    pub size: u64,
    pub sha256: String,
}

/// The installer's file name for `version`, the only one a manifest may name.
pub fn installer_name(version: &str) -> String {
    format!("pms-setup-{version}.exe")
}

/// The manifest's bytes, as the release tool writes and signs them.
pub fn manifest_json(m: &Manifest) -> String {
    serde_json::json!({ "version": m.version, "installer": m.installer, "size": m.size, "sha256": m.sha256 }).to_string()
}

/// Whether one of `signatures` (hex, one a line) is one of `keys`' (hex) over exactly `bytes`; why not, if none is. There may be several,
/// so that a key can be changed for another: a copy that knows only the old one finds that one's, and one that knows only the new one
/// finds its. A line that's no signature is passed over.
pub fn signed(bytes: &[u8], signatures: &str, keys: &[&str]) -> Result<(), String> {
    use ed25519_dalek::{Signature, VerifyingKey};
    if keys.is_empty() {
        return Err("this build knows no release key, so it takes no updates".into());
    }
    let one = |line: &str| unhex(line.trim()).and_then(|b| <[u8; 64]>::try_from(b).ok()).map(|b| Signature::from_bytes(&b));
    let signatures: Vec<Signature> = signatures.lines().filter_map(one).collect();
    if signatures.is_empty() {
        return Err("the signature is not 64 bytes of hex".into());
    }
    let trusted = keys.iter().any(|k| {
        unhex(k)
            .and_then(|b| <[u8; 32]>::try_from(b).ok())
            .and_then(|b| VerifyingKey::from_bytes(&b).ok())
            .is_some_and(|key| signatures.iter().any(|s| key.verify_strict(bytes, s).is_ok()))
    });
    if !trusted {
        return Err("the update's signature does not match PimpMyShell's key".into());
    }
    Ok(())
}

/// The manifest in `bytes`, if one of `keys` (hex) verifies `signature` (hex) over exactly those bytes, and it is
/// well formed: a plain version, the installer named for it, a SHA-256 in hex.
pub fn verify(bytes: &[u8], signature: &str, keys: &[&str]) -> Result<Manifest, String> {
    signed(bytes, signature, keys)?;
    let v: serde_json::Value = serde_json::from_slice(bytes).map_err(|e| format!("the manifest is not JSON: {e}"))?;
    let text = |k: &str| v[k].as_str().map(str::to_string).ok_or(format!("the manifest has no {k}"));
    let m = Manifest {
        version: text("version")?,
        installer: text("installer")?,
        size: v["size"].as_u64().ok_or("the manifest has no size")?,
        sha256: text("sha256")?.to_lowercase(),
    };
    if crate::version::parse(&m.version).is_none() {
        return Err(format!("the manifest's version {:?} is not a version", m.version));
    }
    if m.installer != installer_name(&m.version) {
        return Err(format!("the manifest names an unexpected installer, {:?}", m.installer));
    }
    if m.sha256.len() != 64 || unhex(&m.sha256).is_none() {
        return Err("the manifest's SHA-256 is not 32 bytes of hex".into());
    }
    Ok(m)
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn unhex(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) || !text.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    (0..text.len()).step_by(2).map(|i| u8::from_str_radix(&text[i..i + 2], 16).ok()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::Signer;

    #[test]
    fn manifests() {
        let key = ed25519_dalek::SigningKey::from_bytes(&[7u8; 32]);
        let public = hex(&key.verifying_key().to_bytes());
        let m = Manifest { version: "0.1.1".into(), installer: installer_name("0.1.1"), size: 3, sha256: "ab".repeat(32) };
        let json = manifest_json(&m);
        let sig = hex(&key.sign(json.as_bytes()).to_bytes());
        assert_eq!(verify(json.as_bytes(), &sig, &[&public]), Ok(m.clone()));
        assert!(verify(json.as_bytes(), &sig, PUBLIC_KEYS).is_err());
        assert!(verify(json.replace("0.1.1", "0.1.2").as_bytes(), &sig, &[&public]).is_err());
        let odd = Manifest { installer: "evil.exe".into(), ..m };
        let json = manifest_json(&odd);
        let sig = hex(&key.sign(json.as_bytes()).to_bytes());
        assert!(verify(json.as_bytes(), &sig, &[&public]).is_err());
    }

    /// Every listed key is a public key: 32 bytes of hex that decode to a point.
    #[test]
    fn keys() {
        for k in PUBLIC_KEYS.iter().chain(APPROVAL_KEYS) {
            let b: [u8; 32] = unhex(k).and_then(|b| b.try_into().ok()).expect("32 bytes of hex");
            assert!(ed25519_dalek::VerifyingKey::from_bytes(&b).is_ok(), "{k} is not a public key");
        }
    }

    /// No key is listed twice: the release's, which GitHub has, among those that approve would do away with the second signature, and a
    /// trial's among either would let anybody sign.
    #[test]
    fn no_key_has_two_uses() {
        let all: Vec<String> = PUBLIC_KEYS.iter().chain(APPROVAL_KEYS).chain(TRIAL_KEYS).map(|k| k.to_lowercase()).collect();
        for (at, key) in all.iter().enumerate() {
            assert!(!all[..at].contains(key), "{key} is listed twice");
        }
    }

    #[test]
    fn one_of_several_signatures_will_do() {
        let key = |n: u8| ed25519_dalek::SigningKey::from_bytes(&[n; 32]);
        let public = |n: u8| hex(&key(n).verifying_key().to_bytes());
        let sign = |n: u8| hex(&key(n).sign(b"it").to_bytes());
        // However the lines end, and whatever else is on one.
        let both = format!("{}\r\n\nsomething newer\n {} \n", sign(7), sign(9));
        for n in [7, 9] {
            assert_eq!(signed(b"it", &both, &[&public(n)]), Ok(()));
            assert_eq!(signed(b"it", &sign(n), &[&public(7), &public(9)]), Ok(()));
            assert!(signed(b"that", &both, &[&public(n)]).is_err());
        }
        assert!(signed(b"it", &both, &[&public(8)]).is_err() && signed(b"it", &both, &[]).is_err());
        for none in ["", "\n", "abcd", "something newer"] {
            assert!(signed(b"it", none, &[&public(7)]).is_err(), "{none:?}");
        }
    }

    #[test]
    fn a_program_knows_the_keys_that_are_in_it() {
        let program = format!("MZ..{}..", TRIAL_KEYS[0]);
        assert!(knows(program.as_bytes(), TRIAL_KEYS[0]) && for_trials(program.as_bytes()));
        assert!(!knows(program.as_bytes(), TRIAL_KEYS[1]) && !knows(program.as_bytes(), "") && !for_trials(b"MZ"));
    }
}
