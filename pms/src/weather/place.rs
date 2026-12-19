//! Where THC's weather is for: the place chosen in Settings > TV, and nothing else of it but its name, its coordinates and its
//! country's code. It's kept in a file of its own beside the settings (`config::place_path`), as the favorites and the network
//! settings are, so that pms.toml can be shared without it; and it's never logged, nor shown by `Debug`.

use std::path::Path;

use serde::{Deserialize, Serialize};

/// A place, as the file has it.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Place {
    /// As it's shown: "Springfield".
    pub name: String,
    /// Its country, as ISO 3166 has it ("US"), which says whether the US weather service has anything for it. Empty if the geocoder
    /// didn't say.
    #[serde(default)]
    pub country: String,
    pub latitude: f64,
    pub longitude: f64,
}

/// Never what it is: it's for the settings and the forecast, not for anything that might be logged.
impl std::fmt::Debug for Place {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Place { .. }")
    }
}

/// The longest name kept.
const MOST_NAME: usize = 100;

impl Place {
    /// The place, if it can be one: a name that's there, a country that's two capital letters (or none), and coordinates on the Earth.
    pub fn checked(mut self) -> Result<Place, String> {
        self.name = self.name.trim().to_string();
        if self.name.is_empty() || self.name.chars().count() > MOST_NAME || self.name.chars().any(char::is_control) {
            return Err("a place with no name, or one that can't be".into());
        }
        if !(self.country.is_empty() || (self.country.len() == 2 && self.country.bytes().all(|b| b.is_ascii_uppercase()))) {
            return Err("a country that isn't two letters".into());
        }
        if !(self.latitude.is_finite() && self.longitude.is_finite() && (-90.0..=90.0).contains(&self.latitude) && (-180.0..=180.0).contains(&self.longitude)) {
            return Err("coordinates that aren't on the Earth".into());
        }
        Ok(self)
    }
}

const HEADER: &str = "# Where THC's weather is for: the place you chose under Settings > TV, its name, coordinates and country, and nothing else.
# It's kept out of pms.toml so that that can be shared without it. Settings > TV changes it, or clears it, which deletes this file.

";

/// The place chosen, from its file beside the settings at `settings`: None if there's no file. An error if there's one that won't
/// do, which never says what's in it: an error from reading TOML quotes the line.
pub fn read(settings: &Path) -> Result<Option<Place>, String> {
    let file = crate::config::place_path(settings);
    let text = match std::fs::read_to_string(&file) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.to_string()),
    };
    parse(&text).map(Some)
}

/// What a place file says (`text`, none where there's no file), as `read` has it.
pub(crate) fn parsed(text: Option<&str>) -> Result<Option<Place>, String> {
    text.map(parse).transpose()
}

/// A place file's text, as a place.
fn parse(text: &str) -> Result<Place, String> {
    toml::from_str::<Place>(text).map_err(|_| "it isn't a place as Settings > TV writes one".to_string())?.checked()
}

/// Keeps `place` as the one THC's weather is for, in its file beside the settings at `settings`.
pub fn save(settings: &Path, place: &Place) -> Result<(), String> {
    let place = place.clone().checked()?;
    let body = toml::to_string(&place).map_err(|e| e.to_string())?;
    crate::config::write_whole(&crate::config::place_path(settings), format!("{HEADER}{body}"))
}

/// No place any more: its file's deleted, by its name, if it's there.
pub fn clear(settings: &Path) -> Result<(), String> {
    match std::fs::remove_file(crate::config::place_path(settings)) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn springfield() -> Place {
        Place { name: "Springfield".into(), country: "US".into(), latitude: 39.80172, longitude: -89.64371 }
    }

    #[test]
    fn a_place_is_kept_beside_the_settings_and_cleared_by_its_name() {
        let dir = std::env::temp_dir().join(format!("pms-place-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let settings = dir.join("pms.toml");
        assert!(read(&settings).unwrap().is_none(), "none until one's chosen");
        save(&settings, &springfield()).unwrap();
        let file = crate::config::place_path(&settings);
        assert_eq!(file.file_name().unwrap(), "pms-thc-place.toml");
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.starts_with("# Where THC's weather is for") && text.contains("name = \"Springfield\"") && text.contains("country = \"US\""), "{text}");
        assert!(read(&settings).unwrap() == Some(springfield()));
        // A file that won't do says so, and never what's in it.
        std::fs::write(&file, "name = \"Springfield\"\nlatitude = \"somewhere\"\nlongitude = 1\n").unwrap();
        let e = read(&settings).unwrap_err();
        assert!(!e.contains("Springfield") && !e.contains("somewhere"), "{e}");
        clear(&settings).unwrap();
        assert!(!file.exists() && read(&settings).unwrap().is_none());
        clear(&settings).unwrap();
        std::fs::remove_dir(&dir).unwrap();
    }

    #[test]
    fn only_a_place_that_can_be_is_one() {
        assert!(springfield().checked().is_ok());
        assert!(Place { country: String::new(), ..springfield() }.checked().is_ok(), "a country isn't a must");
        assert!(Place { name: "  ".into(), ..springfield() }.checked().is_err());
        assert!(Place { name: "a\nb".into(), ..springfield() }.checked().is_err());
        assert!(Place { country: "usa".into(), ..springfield() }.checked().is_err());
        assert!(Place { latitude: 91.0, ..springfield() }.checked().is_err());
        assert!(Place { longitude: f64::NAN, ..springfield() }.checked().is_err());
        assert!(parse("name = \"x\"\nlatitude = 1\nlongitude = 2\nwho = \"me\"\n").is_err(), "nothing else is kept in it");
        assert_eq!(format!("{:?}", springfield()), "Place { .. }", "its Debug never says where");
    }
}
