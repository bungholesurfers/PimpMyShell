//! PTV's world as you'd have it. Its four files (the city, the park's floodlights, the traffic, the level) are in the settings'
//! folder, under `ptv`, each beside its defaults: `<name>.defaults.toml` is the program's own, written again whenever it isn't
//! that, and `<name>.toml` is yours, laid over the defaults setting by setting (a table's settings one by one; a list, or anything
//! else, whole). One that doesn't read, or makes something that can't be, is left out, its defaults taken, and the log says why,
//! by the file's name only (its folder has your Windows user name in it).
//!
//! Taken up once, before anything's drawn (`take_up`): the daemon starts the studio again when one of yours changes (`stamp`).
//! What the files say of themselves, at their heads, is in the language PimpMyShell speaks (lang's `ptv_files`).

use crate::lang::ptv_files::{self as said, Id as Text};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Each file: its name, what it's of (for its comments), and what's built in.
const FILES: [(&str, Text, &str); 4] = [
    ("city", said::CITY, super::data::CITY_TOML),
    ("park", said::PARK, super::data::PARK_TOML),
    ("traffic", said::TRAFFIC, super::data::TRAFFIC_TOML),
    ("level", said::LEVEL, pms_skate::park::LEVEL),
];

/// Where they are: beside the settings.
pub(crate) fn folder() -> PathBuf {
    crate::config::beside_config("ptv")
}

/// `text` as TOML comments, a line each.
fn commented(text: &str) -> String {
    text.lines().map(|line| if line.is_empty() { "#\n".to_string() } else { format!("# {line}\n") }).collect()
}

/// What a defaults file says before what's built in.
fn defaults_head(name: &str, of: Text) -> String {
    let yours = format!("{name}.toml");
    commented(&said::DEFAULTS.with(&[("what", &of.t()), ("yours", &yours)])) + "#\n# " + &"-".repeat(100) + "\n\n"
}

/// What a file of yours says when it's made, and nothing else.
fn yours_head(name: &str, of: Text) -> String {
    let defaults = format!("{name}.defaults.toml");
    commented(&said::YOURS.with(&[("what", &of.t()), ("defaults", &defaults)]))
}

/// Writes each defaults file that isn't what's built in, and makes each of yours that isn't there; and says what each is to be
/// read as: the defaults with yours laid over them, or the defaults, with why, if yours can't be.
fn texts(dir: &Path) -> Vec<(&'static str, String, Option<String>)> {
    if let Err(e) = std::fs::create_dir_all(dir) {
        crate::log(format!("PTV: its files' folder (ptv) couldn't be made: {e}"));
    }
    FILES
        .iter()
        .map(|(name, of, own)| {
            let defaults = dir.join(format!("{name}.defaults.toml"));
            let whole = defaults_head(name, *of) + own;
            if std::fs::read_to_string(&defaults).ok().as_deref() != Some(whole.as_str())
                && let Err(e) = put(&defaults, &whole)
            {
                crate::log(format!("PTV: ptv\\{name}.defaults.toml couldn't be written: {e}"));
            }
            let mine = dir.join(format!("{name}.toml"));
            if !mine.exists()
                && let Err(e) = put(&mine, &yours_head(name, *of))
            {
                crate::log(format!("PTV: ptv\\{name}.toml couldn't be made: {e}"));
            }
            match std::fs::read_to_string(&mine) {
                Ok(text) => match laid_over(own, &text) {
                    Ok(Some(text)) => (*name, text, None),
                    Ok(None) => (*name, own.to_string(), None),
                    Err(why) => (*name, own.to_string(), Some(why)),
                },
                // None (just made, so there's no telling): the defaults. Unreadable (saved as "Unicode", say, which isn't UTF-8):
                // the defaults, and why.
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => (*name, own.to_string(), None),
                Err(e) => (*name, own.to_string(), Some(e.to_string())),
            }
        })
        .collect()
}

/// Written whole or not at all.
fn put(path: &Path, text: &str) -> std::io::Result<()> {
    let part = path.with_extension("toml-writing");
    std::fs::write(&part, text)?;
    std::fs::rename(&part, path)
}

/// What's wrong with `text`, on one line, and where: what TOML says of it comes with the line it's on, quoted, under it.
fn unread(text: &str, e: &toml::de::Error) -> String {
    let message = e.message().trim().replace(['\r', '\n'], " ");
    match e.span() {
        Some(at) => format!("line {}: {message}", text[..at.start.min(text.len())].matches('\n').count() + 1),
        None => message,
    }
}

/// `own` with `yours` laid over it, as text: none if yours sets nothing.
fn laid_over(own: &str, yours: &str) -> Result<Option<String>, String> {
    let over: toml::Table = yours.parse().map_err(|e| unread(yours, &e))?;
    if over.is_empty() {
        return Ok(None);
    }
    let mut base: toml::Table = own.parse().map_err(|e| unread(own, &e))?;
    lay(&mut base, over);
    toml::to_string(&base).map(Some).map_err(|e| e.to_string())
}

/// A table's settings one by one, each laid over what's there; anything else whole.
fn lay(base: &mut toml::Table, over: toml::Table) {
    for (key, value) in over {
        match (base.get_mut(&key), value) {
            (Some(toml::Value::Table(b)), toml::Value::Table(o)) => lay(b, o),
            (_, value) => {
                base.insert(key, value);
            }
        }
    }
}

/// Writes the defaults again where they aren't what's built in, said in the language PimpMyShell now speaks; and makes yours where
/// they're not there.
pub(crate) fn write() {
    texts(&folder());
}

/// Takes up yours, once, before anything's drawn: each file that's laid over its defaults and can be used is, and one that can't
/// is said in the log. Whether any of yours sets anything.
pub(crate) fn take_up() -> bool {
    let mut any = false;
    for (name, text, why) in laid() {
        any |= take(name, &text, why.as_deref());
    }
    any
}

/// Yours, each laid over its defaults: its name, what's laid together, and why it couldn't be read, if it couldn't. Read by the
/// daemon, and handed to the studio, which can't read the settings' folder.
pub(crate) fn laid() -> Vec<(&'static str, String, Option<String>)> {
    texts(&folder())
}

/// Takes up the file of yours called `name`, laid over its defaults as `text`, before anything's drawn; or says that it couldn't be
/// read, and why (`unread`). Whether it sets anything.
pub(crate) fn take(name: &str, text: &str, unread: Option<&str>) -> bool {
    if let Some(why) = unread {
        crate::log(format!("PTV: ptv\\{name}.toml can't be read ({why}): its defaults are taken"));
        return false;
    }
    // What TOML says is wrong with what's laid together is its last line: the lines before it quote that, not your file.
    let one_line = |why: String| why.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or_default().trim().to_string();
    let taken = match name {
        "level" => pms_skate::park::take_plan(text).map(|taken| taken.then_some(())),
        other => super::data::take(other, text),
    };
    match taken {
        Ok(Some(())) if text != FILES.iter().find(|f| f.0 == name).map_or("", |f| f.2) => {
            crate::log(format!("PTV: ptv\\{name}.toml is taken, over its defaults"));
            true
        }
        Ok(_) => false,
        Err(why) => {
            crate::log(format!("PTV: ptv\\{name}.toml can't be used ({}): its defaults are taken", one_line(why)));
            false
        }
    }
}

/// When yours were last changed, all four: the studio's started again when this changes.
pub(crate) fn stamp() -> Vec<Option<SystemTime>> {
    let dir = folder();
    FILES.iter().map(|(name, ..)| std::fs::metadata(dir.join(format!("{name}.toml"))).and_then(|m| m.modified()).ok()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yours_is_laid_over_the_defaults_setting_by_setting_and_a_list_whole() {
        let own = "top = 1\n[a]\nx = 1\ny = [1, 2]\n[a.b]\nz = 3\n[[flood]]\nat = 1\n[[flood]]\nat = 2\n";
        let laid = laid_over(own, "[a]\ny = [9]\n[a.b]\nw = 4\n[[flood]]\nat = 7\n").unwrap().unwrap();
        let t: toml::Table = laid.parse().unwrap();
        assert_eq!(t["top"].as_integer(), Some(1));
        assert_eq!(t["a"]["x"].as_integer(), Some(1));
        assert_eq!(t["a"]["y"].as_array().map(Vec::len), Some(1));
        assert_eq!(t["a"]["b"]["z"].as_integer(), Some(3));
        assert_eq!(t["a"]["b"]["w"].as_integer(), Some(4));
        assert_eq!(t["flood"].as_array().map(Vec::len), Some(1));
        // Nothing but comments sets nothing; what doesn't read says why.
        assert_eq!(laid_over(own, &yours_head("park", said::PARK)), Ok(None));
        let why = laid_over(own, "x = 1\n[a\n").unwrap_err();
        assert!(why.starts_with("line 2: ") && !why.contains('\n'), "{why}");
    }

    #[test]
    fn the_files_are_made_and_the_defaults_written_again_when_theyre_not_whats_built_in() {
        let dir = std::env::temp_dir().join(format!("pms-ptv-files-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let texts_now = texts(&dir);
        assert_eq!(texts_now.len(), FILES.len());
        for ((name, of, own), (said, text, why)) in FILES.iter().zip(&texts_now) {
            assert_eq!((name, why), (said, &None));
            assert_eq!(text, own, "{name}: nothing of yours, the defaults as they're built in");
            let defaults = std::fs::read_to_string(dir.join(format!("{name}.defaults.toml"))).unwrap();
            assert!(defaults.starts_with("# ") && defaults.contains(&format!("{name}.toml")) && defaults.ends_with(own));
            assert_eq!(std::fs::read_to_string(dir.join(format!("{name}.toml"))).unwrap(), yours_head(name, *of));
        }
        // A defaults file changed is written again; yours is left as it is, and laid over them.
        std::fs::write(dir.join("traffic.defaults.toml"), "nonsense").unwrap();
        std::fs::write(dir.join("traffic.toml"), "[driving]\nroad_most = 31.5\n").unwrap();
        std::fs::write(dir.join("city.toml"), "[[[").unwrap();
        let again = texts(&dir);
        assert!(std::fs::read_to_string(dir.join("traffic.defaults.toml")).unwrap().ends_with(super::super::data::TRAFFIC_TOML));
        let traffic = &again[2];
        assert!(traffic.2.is_none() && traffic.1.contains("road_most = 31.5"));
        let read: super::super::data::Traffic = toml::from_str(&traffic.1).expect("laid over, it's still the traffic's");
        assert_eq!(read.driving.road_most, 31.5);
        let city = &again[0];
        assert!(city.2.is_some() && city.1 == super::super::data::CITY_TOML, "yours doesn't read: the defaults, and why");
        assert_eq!(std::fs::read_to_string(dir.join("city.toml")).unwrap(), "[[[");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
