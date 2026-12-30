//! The approval key's file: its secret half, sealed with a passphrase. Argon2id makes the sealing key of that, slowly and with a lot of
//! memory, so that guessing is dear; ChaCha20-Poly1305 seals with it, over the rest of the file too, so that a wrong passphrase or a
//! byte changed is said, and never gives another key.

use std::path::Path;

use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{ChaCha20Poly1305, Key, Nonce};
use ed25519_dalek::{Signer, SigningKey};
use zeroize::Zeroizing;

use crate::{Result, signing};

const HEADER: &str = "PimpMyShell approval key, format 1. No use without its passphrase; keep it private all the same.";
/// Argon2id's: 256 MB, 4 passes over them. (The file says which it was made with.)
const MEMORY_KB: u32 = 256 * 1024;
const PASSES: u32 = 4;
/// The most a file may ask for: one that asks for more isn't one of ours.
const MOST_MEMORY_KB: u32 = 1024 * 1024;
const MOST_PASSES: u32 = 32;
/// The fewest characters a passphrase may have.
const FEWEST: usize = 14;

/// Whether a passphrase will do.
pub fn good_enough(passphrase: &str) -> Result {
    let mut different: Vec<char> = passphrase.chars().collect();
    let long = different.len();
    different.sort_unstable();
    different.dedup();
    if long < FEWEST || different.len() < 6 {
        return Err(format!("that's too easy to guess: use {FEWEST} characters or more, such as four or five words that don't belong together"));
    }
    Ok(())
}

/// Whether a key may be written at `path`: nothing's there, and it's in no source tree, where it'd be one `git add .` from public.
pub fn may_be_at(path: &Path) -> Result {
    if path.exists() {
        return Err(format!("{} is there already, and may be a key: it's left alone. Name a new file.", path.display()));
    }
    if let Some(tree) = path.ancestors().skip(1).find(|dir| dir.join(".git").exists() || dir.join("Cargo.toml").exists()) {
        return Err(format!("{} is inside a source tree ({}): keep the key out of any repository", path.display(), tree.display()));
    }
    Ok(())
}

fn bytes<const N: usize>() -> Result<[u8; N]> {
    let mut out = [0u8; N];
    getrandom::fill(&mut out).map_err(|e| format!("no randomness: {e}"))?;
    Ok(out)
}

pub fn random() -> Result<SigningKey> {
    Ok(SigningKey::from_bytes(&Zeroizing::new(bytes::<32>()?)))
}

pub fn sign(key: &SigningKey, message: &[u8]) -> String {
    signing::hex(&key.sign(message).to_bytes())
}

/// What seals a key, made of the passphrase.
fn sealing(passphrase: &str, salt: &[u8], memory: u32, passes: u32) -> Result<ChaCha20Poly1305> {
    let params = Params::new(memory, passes, 1, Some(32)).map_err(|e| format!("Argon2: {e}"))?;
    let mut out = Zeroizing::new([0u8; 32]);
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params).hash_password_into(passphrase.as_bytes(), salt, &mut *out).map_err(|e| format!("Argon2: {e}"))?;
    Ok(ChaCha20Poly1305::new(&Key::from(*out)))
}

/// What the file says in the open, which is sealed over too.
fn open_part(public: &str, salt: &[u8], memory: u32, passes: u32, nonce: &[u8]) -> String {
    format!("{HEADER}\npublic = {public}\nsalt = {}\nmemory = {memory}\npasses = {passes}\nnonce = {}\n", signing::hex(salt), signing::hex(nonce))
}

fn text(key: &SigningKey, passphrase: &str, memory: u32, passes: u32) -> Result<String> {
    let (salt, nonce) = (bytes::<16>()?, bytes::<12>()?);
    let open = open_part(&signing::hex(&key.verifying_key().to_bytes()), &salt, memory, passes, &nonce);
    let secret = Zeroizing::new(key.to_bytes());
    let sealed = sealing(passphrase, &salt, memory, passes)?.encrypt(&Nonce::from(nonce), Payload { msg: &*secret, aad: open.as_bytes() }).map_err(|_| "couldn't seal the key")?;
    Ok(format!("{open}sealed = {}\n", signing::hex(&sealed)))
}

/// Writes `key` to a new file at `path`, sealed.
pub fn write(path: &Path, key: &SigningKey, passphrase: &str) -> Result {
    use std::io::Write;
    let said = |e: std::io::Error| format!("{}: {e}", path.display());
    let text = text(key, passphrase, MEMORY_KB, PASSES)?;
    let mut out = std::fs::OpenOptions::new().write(true).create_new(true).open(path).map_err(said)?;
    out.write_all(text.as_bytes()).and_then(|()| out.sync_all()).map_err(said)?;
    // Read-only, against writing over it by hand.
    if let Ok(meta) = out.metadata() {
        let mut permissions = meta.permissions();
        permissions.set_readonly(true);
        let _ = std::fs::set_permissions(path, permissions);
    }
    Ok(())
}

/// The value of `name` in a key file.
fn value<'a>(text: &'a str, name: &str) -> Result<&'a str> {
    text.lines().filter_map(|l| l.split_once(" = ")).find(|(k, _)| *k == name).map(|(_, v)| v.trim()).ok_or(format!("the key file has no {name}"))
}

fn read(path: &Path) -> Result<String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if text.lines().next() != Some(HEADER) { Err(format!("{} is not an approval key's file", path.display())) } else { Ok(text) }
}

/// The public half of the key in the file at `path`, as it says itself.
pub fn public(path: &Path) -> Result<String> {
    value(&read(path)?, "public").map(str::to_string)
}

fn unseal(text: &str, passphrase: &str) -> Result<SigningKey> {
    let hex = |name: &str| value(text, name).and_then(|v| signing::unhex(v).ok_or(format!("the key file's {name} is not hex")));
    let number = |name: &str, most: u32| value(text, name).and_then(|v| v.parse::<u32>().ok().filter(|n| (1..=most).contains(n)).ok_or(format!("the key file's {name} makes no sense")));
    let (salt, nonce, sealed, public) = (hex("salt")?, hex("nonce")?, hex("sealed")?, value(text, "public")?);
    let nonce: [u8; 12] = nonce.try_into().map_err(|_| "the key file's nonce makes no sense")?;
    let (memory, passes) = (number("memory", MOST_MEMORY_KB)?, number("passes", MOST_PASSES)?);
    let open = open_part(public, &salt, memory, passes, &nonce);
    let secret = sealing(passphrase, &salt, memory, passes)?.decrypt(&Nonce::from(nonce), Payload { msg: &sealed, aad: open.as_bytes() });
    let secret = Zeroizing::new(secret.map_err(|_| "that's not its passphrase (or the file has been changed)")?);
    let secret: Zeroizing<[u8; 32]> = Zeroizing::new(secret.as_slice().try_into().map_err(|_| "the key file holds no key")?);
    let key = SigningKey::from_bytes(&secret);
    if signing::hex(&key.verifying_key().to_bytes()) != public { Err("the key file's halves don't belong together".into()) } else { Ok(key) }
}

/// The key in the file at `path`.
pub fn open(path: &Path, passphrase: &str) -> Result<SigningKey> {
    unseal(&read(path)?, passphrase)
}

/// Asks for a passphrase at the console, showing nothing of it. Anywhere else than a console it's refused, so that it's never in a
/// script, a pipe, or some other program's hands.
#[cfg(windows)]
pub fn ask(what: &str) -> Result<Zeroizing<String>> {
    use std::io::Write;
    use windows::Win32::System::Console::*;
    const NO_CONSOLE: &str = "the passphrase has to be typed at a console: run this in a terminal window of your own";
    let input = unsafe { GetStdHandle(STD_INPUT_HANDLE) }.map_err(|_| NO_CONSOLE)?;
    let mut mode = CONSOLE_MODE(0);
    unsafe { GetConsoleMode(input, &mut mode) }.map_err(|_| NO_CONSOLE)?;
    print!("{what}");
    let _ = std::io::stdout().flush();
    let mut buf = Zeroizing::new([0u16; 512]);
    let mut n = 0u32;
    let read = unsafe {
        SetConsoleMode(input, ENABLE_LINE_INPUT | ENABLE_PROCESSED_INPUT).map_err(|e| format!("the console: {e}"))?;
        let _ = FlushConsoleInputBuffer(input);
        let read = ReadConsoleW(input, buf.as_mut_ptr().cast(), buf.len() as u32, &mut n, None);
        let _ = SetConsoleMode(input, mode);
        read
    };
    println!();
    read.map_err(|e| format!("the console: {e}"))?;
    let line = &buf[..n as usize];
    if !line.ends_with(&[13, 10]) {
        return Err("that wasn't a whole line".into());
    }
    String::from_utf16(&line[..line.len() - 2]).map(Zeroizing::new).map_err(|_| "that isn't text".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Little memory and one pass: these are to try the file, not to keep anything.
    fn sealed(key: &SigningKey, passphrase: &str) -> String {
        text(key, passphrase, 64, 1).unwrap()
    }

    #[test]
    fn a_key_comes_back_with_its_passphrase_and_no_other() {
        let key = random().unwrap();
        let text = sealed(&key, "correct horse battery");
        assert_eq!(unseal(&text, "correct horse battery").unwrap().to_bytes(), key.to_bytes());
        for wrong in ["", "correct horse", "correct horse battery ", "Correct horse battery"] {
            assert!(unseal(&text, wrong).is_err_and(|e| e.contains("not its passphrase")), "{wrong:?}");
        }
        assert!(!text.contains(&signing::hex(&key.to_bytes())), "its secret isn't in the open");
        assert_ne!(sealed(&key, "correct horse battery"), text, "salted afresh each time");
    }

    #[test]
    fn a_file_thats_been_changed_is_no_key() {
        let key = random().unwrap();
        let good = sealed(&key, "p");
        let other = signing::hex(&random().unwrap().verifying_key().to_bytes());
        for (name, to) in [("public", other.as_str()), ("salt", "00112233445566778899aabbccddeeff"), ("memory", "65"), ("passes", "2"), ("nonce", "000000000000000000000000"), ("memory", "4294967295"), ("passes", "0")] {
            let was = value(&good, name).unwrap();
            assert!(unseal(&good.replace(&format!("{name} = {was}"), &format!("{name} = {to}")), "p").is_err(), "{name} = {to}");
        }
        assert!(unseal(&good[..good.len() - 4], "p").is_err());
    }

    #[test]
    fn the_file_is_new_and_out_of_any_source_tree() {
        let path = std::env::temp_dir().join(format!("pms-approve-key-{}.txt", std::process::id()));
        may_be_at(&path).unwrap();
        std::fs::write(&path, "x").unwrap();
        assert!(may_be_at(&path).is_err() && public(&path).is_err());
        std::fs::remove_file(&path).unwrap();
        assert!(may_be_at(&crate::root().join("target").join("key.txt")).is_err());
    }

    #[test]
    fn a_short_passphrase_wont_do() {
        for bad in ["", "hunter2", "aaaaaaaaaaaaaaaaaaaa", "abababababababab"] {
            assert!(good_enough(bad).is_err(), "{bad}");
        }
        good_enough("tank crab floodlight upgrayedd").unwrap();
    }
}
