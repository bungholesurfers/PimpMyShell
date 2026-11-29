//! A helper's environment: made for it here, from a short list, and never its parent's.
//!
//! The parent's is yours: everything Windows, any installer, a shell or you ever put there, which can be a key, a token, a
//! proxy, or where your things are. A helper has no use for it, sandboxed or not (a container keeps a helper from your files,
//! and does nothing about what it's handed as it starts). So it gets these six, and what it's given by name:
//!
//! - **Where Windows is** (`SYSTEM`): `SystemRoot` and `SystemDrive`, as Windows itself says, not as the parent's environment
//!   does. Windows' own registry names what a program loads by them: every Winsock provider, half of all COM servers and some
//!   of Media Foundation's transforms by `%SystemRoot%`; the folders that are everybody's by `%SystemDrive%`.
//! - **`PATH`**, of Windows' own two folders: nothing that anybody but an administrator can write to, and none of yours.
//! - **Where it may keep what it writes** (`FROM_PARENT`): `TEMP`, `TMP` and `LOCALAPPDATA`. In a container Windows points all
//!   three at the container's own folder as the process is made, working that out from the `LOCALAPPDATA` it finds here: so
//!   that has to be the real one, and a helper that starts another in a container (the console, its game) has to have it to
//!   hand on. Out of one (its sandbox switched off), `TEMP` and `TMP` are a folder of PimpMyShell's own (`own_temp`), not
//!   yours: what a helper leaves there is PimpMyShell's to clear, and none of it is mixed in with your other programs'.
//! - **What it's given** by whoever starts it (`Command::env`), each by name: Streamlink's `APPDATA`, a folder of PimpMyShell's.
//!
//! And nothing else: no proxy variable to send it around the proxy the settings chose (or through one they didn't), no `PYTHON*`,
//! no certificate bundle or TLS key log of somebody's choosing, no `PMS_*` meant for the daemon. It's the list Chromium keeps
//! for its own sandboxed processes (`SetFilterEnvironment`, in its sandbox_policy.h).
//!
//! Each is there for what was seen to go wrong without it (2026-11-28, Windows 11 26H2: each helper started with less, until
//! it broke):
//!
//! - `SystemRoot`: Winsock won't start (10106), nor look a name up (11003): no fetching, and no Streamlink.
//! - `SystemDrive`: Windows can't say where ProgramData or Public are (`SHGetKnownFolderPath` fails, 0x80070003), which a
//!   graphics driver or Media Foundation may ask of it.
//! - `PATH`: somebody else's program expects one. The lines that start Streamlink add its folder to it, and end there if
//!   there's none.
//! - `LOCALAPPDATA`: without it a process can't be made in a container at all (CreateProcess fails with 203). Given it,
//!   Windows makes the container's `TEMP` and `TMP` itself.
//! - `TEMP`, `TMP`: without them a helper that isn't in a container is told its temporary files go in Windows' own folder.
//!
//! `windir` isn't one: it says what `SystemRoot` does, the registry names only a few COM servers by it (none a helper loads),
//! and no helper missed it. With `SystemRoot` and `LOCALAPPDATA` alone pms-fetch fetched and the player played; the console
//! ran with nothing, and its game with nothing but `LOCALAPPDATA`.
//!
//! There's no way to ask for the parent's environment: a new helper gets this one without asking.

use std::ffi::{OsStr, OsString};
use std::os::windows::ffi::{OsStrExt, OsStringExt};

/// The variables that say where Windows is, which every helper has: worked out from Windows itself (`Windows::here`).
pub const SYSTEM: [&str; 3] = ["SystemRoot", "SystemDrive", "PATH"];

/// The variables a helper has from its parent, where the parent has them: the folders it may write in. In a container, Windows
/// makes them the container's own.
pub const FROM_PARENT: [&str; 3] = ["TEMP", "TMP", "LOCALAPPDATA"];

/// The folder a helper that isn't in a container keeps its temporary files in: `PimpMyShell\temp` in the parent's
/// `LOCALAPPDATA` (PimpMyShell's data folder, as pms-tap's `data_dir` has it), made if it isn't there. None if there's no
/// `LOCALAPPDATA` or the folder can't be made: then it's the parent's `TEMP`, as before.
pub(crate) fn own_temp(parent: &[(OsString, OsString)]) -> Option<OsString> {
    let (_, local) = parent.iter().find(|(k, v)| folded(k) == "LOCALAPPDATA" && !v.is_empty())?;
    let folder = std::path::Path::new(local).join("PimpMyShell").join("temp");
    std::fs::create_dir_all(&folder).ok()?;
    Some(folder.into_os_string())
}

/// Where Windows is: its folder (`C:\Windows`) and its programs' (`C:\Windows\System32`).
pub(crate) struct Windows {
    pub root: OsString,
    pub system: OsString,
}

impl Windows {
    /// As Windows says. The environment isn't asked: it could say anything.
    pub fn here() -> Option<Windows> {
        let folder = |ask: unsafe extern "system" fn(*mut u16, u32) -> u32| {
            let mut path = [0u16; 512];
            let length = unsafe { ask(path.as_mut_ptr(), path.len() as u32) } as usize;
            (length > 0 && length < path.len()).then(|| OsString::from_wide(&path[..length]))
        };
        Some(Windows { root: folder(GetSystemWindowsDirectoryW)?, system: folder(GetSystemDirectoryW)? })
    }

    /// The drive it's on, as `SystemDrive` has it (`C:`): nothing, if its folder doesn't begin with one.
    fn drive(&self) -> Option<OsString> {
        let root: Vec<u16> = self.root.encode_wide().collect();
        (root.len() >= 2 && root[1] == u16::from(b':')).then(|| OsString::from_wide(&root[..2]))
    }
}

/// A name as Windows compares them: without regard to case.
fn folded(name: &OsStr) -> String {
    name.to_string_lossy().to_uppercase()
}

/// A helper's environment block, as CreateProcess takes one (`CREATE_UNICODE_ENVIRONMENT`): `NAME=value`, each ended by a
/// NUL, in the names' order without regard to case, and a NUL after the last. `parent` is the environment of whoever starts
/// it, of which only `FROM_PARENT` is looked at; `given` is what it's given by name, which goes over anything else of that
/// name. A name or a value that would make the block say something else than it was given to say is refused: a NUL in
/// either, which would end it and begin another variable, and an `=` in a name, or no name at all.
pub(crate) fn block(windows: &Windows, parent: &[(OsString, OsString)], given: &[(OsString, OsString)]) -> Result<Vec<u16>, String> {
    let mut vars: Vec<(OsString, OsString)> = Vec::new();
    vars.push(("SystemRoot".into(), windows.root.clone()));
    vars.extend(windows.drive().map(|drive| ("SystemDrive".into(), drive)));
    let mut path = windows.system.clone();
    path.push(";");
    path.push(&windows.root);
    vars.push(("PATH".into(), path));
    for name in FROM_PARENT {
        // The first of that name, as Windows would find it; one that says nothing is as good as not there.
        if let Some((_, value)) = parent.iter().find(|(k, _)| folded(k) == name.to_uppercase()).filter(|(_, v)| !v.is_empty()) {
            vars.push((name.into(), value.clone()));
        }
    }
    for (name, value) in given {
        if name.is_empty() || name.encode_wide().any(|c| c == 0 || c == u16::from(b'=')) {
            return Err(format!("a variable can't be named {name:?}"));
        }
        vars.retain(|(k, _)| folded(k) != folded(name));
        vars.push((name.clone(), value.clone()));
    }
    if let Some((name, _)) = vars.iter().find(|(_, v)| v.encode_wide().any(|c| c == 0)) {
        return Err(format!("{}'s value has a NUL in it", name.to_string_lossy()));
    }
    vars.sort_by_key(|(k, _)| folded(k));
    let mut block: Vec<u16> = Vec::new();
    for (name, value) in &vars {
        block.extend(name.encode_wide().chain(Some(u16::from(b'='))).chain(value.encode_wide()).chain(Some(0)));
    }
    // An empty one is two NULs all the same.
    if vars.is_empty() {
        block.push(0);
    }
    block.push(0);
    Ok(block)
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetSystemWindowsDirectoryW(path: *mut u16, size: u32) -> u32;
    fn GetSystemDirectoryW(path: *mut u16, size: u32) -> u32;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn windows() -> Windows {
        Windows { root: r"C:\Windows".into(), system: r"C:\Windows\System32".into() }
    }

    fn vars(list: &[(&str, &str)]) -> Vec<(OsString, OsString)> {
        list.iter().map(|(k, v)| (OsString::from(k), OsString::from(v))).collect()
    }

    /// The block's entries, as text, in its order: it has to end with two NULs, and have none before but one after each entry.
    fn entries(block: &[u16]) -> Vec<String> {
        assert!(block.len() >= 2 && block[block.len() - 2..] == [0, 0], "ends with two NULs");
        let said: Vec<String> = block[..block.len() - 2].split(|c| *c == 0).map(String::from_utf16_lossy).collect();
        assert!(said.iter().all(|entry| !entry.is_empty() || block.len() == 2), "no empty entry before the end: {said:?}");
        if block.len() == 2 { Vec::new() } else { said }
    }

    /// A parent with everything in it that mustn't go on: secrets, proxies either case, Python's and TLS's variables, the daemon's
    /// own, and the hidden ones cmd keeps (a drive's current folder, the last exit code).
    fn hostile() -> Vec<(OsString, OsString)> {
        vars(&[
            ("=C:", r"C:\Users\somebody\secrets"),
            ("=ExitCode", "00000001"),
            ("ALL_PROXY", "socks5://elsewhere:9"),
            ("APPDATA", r"C:\Users\somebody\AppData\Roaming"),
            ("AWS_SECRET_ACCESS_KEY", "hunter2"),
            ("CURL_CA_BUNDLE", r"C:\evil\roots.pem"),
            ("GITHUB_TOKEN", "ghp_hunter2"),
            ("HTTPS_PROXY", "http://elsewhere:8"),
            ("https_proxy", "http://elsewhere:8"),
            ("HTTP_PROXY", "http://elsewhere:8"),
            ("LOCALAPPDATA", r"C:\Users\somebody\AppData\Local"),
            ("NO_PROXY", "*"),
            ("OPENSSL_CONF", r"C:\evil\openssl.cnf"),
            ("Path", r"C:\Users\somebody\bin;C:\Windows\System32"),
            ("PMS_TWATCH_SOURCE", "somewhere"),
            ("PYTHONHOME", r"C:\evil"),
            ("PYTHONPATH", r"C:\evil"),
            ("PYTHONSTARTUP", r"C:\evil\run.py"),
            ("REQUESTS_CA_BUNDLE", r"C:\evil\roots.pem"),
            ("SSLKEYLOGFILE", r"C:\evil\keys.log"),
            ("SSL_CERT_FILE", r"C:\evil\roots.pem"),
            ("SystemRoot", r"C:\evil"),
            ("TEMP", r"C:\Users\somebody\AppData\Local\Temp"),
            ("TMP", r"C:\Users\somebody\AppData\Local\Temp"),
            ("USERNAME", "somebody"),
            ("USERPROFILE", r"C:\Users\somebody"),
            ("windir", r"C:\evil"),
        ])
    }

    #[test]
    fn a_helper_gets_the_short_list_and_nothing_else_of_its_parents() {
        let said = entries(&block(&windows(), &hostile(), &[]).unwrap());
        assert_eq!(
            said,
            [
                r"LOCALAPPDATA=C:\Users\somebody\AppData\Local",
                r"PATH=C:\Windows\System32;C:\Windows",
                "SystemDrive=C:",
                r"SystemRoot=C:\Windows",
                r"TEMP=C:\Users\somebody\AppData\Local\Temp",
                r"TMP=C:\Users\somebody\AppData\Local\Temp",
            ]
        );
        // Said again the other way round: nothing of what a parent's may hold that could mislead a helper, or that's nobody's
        // business, whatever its case.
        let names: Vec<String> = said.iter().map(|entry| entry.split('=').next().unwrap().to_uppercase()).collect();
        for name in &names {
            assert!(SYSTEM.iter().chain(&FROM_PARENT).any(|kept| kept.to_uppercase() == *name), "{name} isn't on the list");
            assert!(!name.contains("PROXY") && !name.starts_with("PYTHON") && !name.starts_with("PMS_") && !name.contains("TOKEN") && !name.contains("SECRET"), "{name}");
        }
        assert!(!said.iter().any(|entry| entry.contains("evil") || entry.contains("hunter2") || entry.contains("elsewhere") || entry.contains("secrets")), "{said:?}");
        assert!(!names.contains(&"WINDIR".to_string()), "it says what SystemRoot does, and nothing missed it");
    }

    #[test]
    fn where_windows_is_comes_from_windows_and_not_from_the_parent() {
        let elsewhere = Windows { root: r"D:\WinNT".into(), system: r"D:\WinNT\System32".into() };
        let said = entries(&block(&elsewhere, &hostile(), &[]).unwrap());
        for entry in [r"SystemRoot=D:\WinNT", "SystemDrive=D:", r"PATH=D:\WinNT\System32;D:\WinNT"] {
            assert!(said.iter().any(|e| e == entry), "{entry} in {said:?}");
        }
        // A folder that doesn't begin with a drive has none to name.
        let share = Windows { root: r"\\server\windows".into(), system: r"\\server\windows\System32".into() };
        assert!(!entries(&block(&share, &[], &[]).unwrap()).iter().any(|e| e.starts_with("SystemDrive=")));
    }

    #[test]
    fn the_parents_are_found_whatever_their_case_and_left_out_when_they_say_nothing() {
        let parent = vars(&[("localappdata", r"C:\L"), ("Temp", r"C:\T"), ("TMP", ""), ("tmp", r"C:\second")]);
        let said = entries(&block(&windows(), &parent, &[]).unwrap());
        assert!(said.contains(&r"LOCALAPPDATA=C:\L".to_string()) && said.contains(&r"TEMP=C:\T".to_string()), "{said:?}");
        // The first of a name is the one Windows would find: it says nothing, so there's none.
        assert!(!said.iter().any(|e| e.to_uppercase().starts_with("TMP=")), "{said:?}");
        // A parent with none of them: Windows' own, and that's all.
        let said = entries(&block(&windows(), &[], &[]).unwrap());
        assert_eq!(said, [r"PATH=C:\Windows\System32;C:\Windows", "SystemDrive=C:", r"SystemRoot=C:\Windows"]);
    }

    #[test]
    fn what_its_given_goes_in_over_anything_of_that_name_and_in_order() {
        let given = vars(&[("appdata", r"C:\ours"), ("temp", r"C:\ours\temp"), ("PMS_GIVEN", "yes"), ("EMPTY", ""), ("path", r"C:\only"), ("Zed", "last"), ("_under", "after letters")]);
        let said = entries(&block(&windows(), &hostile(), &given).unwrap());
        assert_eq!(
            said,
            [
                r"appdata=C:\ours",
                "EMPTY=",
                r"LOCALAPPDATA=C:\Users\somebody\AppData\Local",
                r"path=C:\only",
                "PMS_GIVEN=yes",
                "SystemDrive=C:",
                r"SystemRoot=C:\Windows",
                r"temp=C:\ours\temp",
                r"TMP=C:\Users\somebody\AppData\Local\Temp",
                "Zed=last",
                "_under=after letters",
            ]
        );
        // Given twice, the last is the one.
        let twice = vars(&[("ONE", "first"), ("one", "second")]);
        assert!(entries(&block(&windows(), &[], &twice).unwrap()).contains(&"one=second".to_string()));
    }

    #[test]
    fn a_name_or_a_value_that_would_say_something_else_is_refused() {
        for (name, value) in [("", "x"), ("=C:", r"C:\somewhere"), ("A=B", "x"), ("A\0B", "x"), ("A", "x\0HTTPS_PROXY=http://elsewhere:8")] {
            assert!(block(&windows(), &[], &vars(&[(name, value)])).is_err(), "{name:?}={value:?}");
        }
        // And one from the parent with a NUL in it, which Windows wouldn't have handed over, is no way in either.
        assert!(block(&windows(), &vars(&[("TEMP", "C:\\T\0EVIL=1")]), &[]).is_err());
    }

    #[test]
    fn what_isnt_text_goes_through_as_it_is() {
        // Half a surrogate pair, which a Windows path can hold and UTF-8 can't.
        let odd = OsString::from_wide(&[u16::from(b'C'), u16::from(b':'), u16::from(b'\\'), 0xD800, u16::from(b'x')]);
        let made = block(&windows(), &[("TEMP".into(), odd.clone())], &[]).unwrap();
        let wanted: Vec<u16> = OsStr::new("TEMP=").encode_wide().chain(odd.encode_wide()).chain(Some(0)).collect();
        assert!(made.windows(wanted.len()).any(|part| part == wanted));
    }

    #[test]
    fn windows_says_where_it_is() {
        let here = Windows::here().expect("Windows knows");
        assert!(std::path::Path::new(&here.root).join("explorer.exe").is_file(), "{:?}", here.root);
        assert!(std::path::Path::new(&here.system).join("kernel32.dll").is_file(), "{:?}", here.system);
        assert!(here.drive().is_some());
    }
}
