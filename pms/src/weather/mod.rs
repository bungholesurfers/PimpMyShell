//! THC's real weather, where you are: fetched now and then (Open-Meteo, and the US weather service's alerts and text forecast in
//! the US), kept here for whatever draws it. Until a place is set in the settings there's none, and THC shows its own made-up
//! forecast.
//!
//! The model (`model.rs`) is the contract between the fetching side and the drawing side.
//!
//! - Where it's for (`place.rs`): a place chosen in Settings > TV, kept in a file of its own beside the settings, never in
//!   pms.toml, and never logged.
//! - Where it comes from: Open-Meteo (`openmeteo.rs`), the conditions and the forecasts, everywhere, and its geocoder, which the
//!   settings search; and in the US the National Weather Service (`nws.rs`), its alerts and its text forecast. Each answer's
//!   read there, in the daemon (or the settings, for a search), capped and checked (openmeteo.rs says why there).
//! - When (`poll.rs`): only while there's a place and a TV to show it on; Open-Meteo every half hour, the alerts every 12
//!   minutes, the text forecast hourly, by way of pms-fetch (`Use::Weather`, on the settings' Network page).

pub mod model;
pub(crate) mod nws;
pub(crate) mod openmeteo;
pub mod place;
mod poll;

pub use model::{Alert, Current, Day, Hour, Period, Sky, Units, Weather};
pub use openmeteo::{Found, MOST_FOUND, SEARCH_LENGTH};
pub(crate) use poll::whereabouts;
pub use poll::{follow, units_of};

use std::sync::{Arc, Mutex};

static LATEST: Mutex<Option<Arc<Weather>>> = Mutex::new(None);

/// The latest weather fetched, if there is any: without the station's pass once that's over, which was put in with it.
pub fn latest() -> Option<Arc<Weather>> {
    let mut latest = LATEST.lock().ok()?;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    if let Some(w) = latest.as_mut().filter(|w| w.over.is_some_and(|(pass, _)| pass.ends <= now)) {
        Arc::make_mut(w).over = None;
    }
    latest.clone()
}

/// Keeps `w` as the latest, for whatever draws next.
pub fn keep(w: Weather) {
    if let Ok(mut latest) = LATEST.lock() {
        *latest = Some(Arc::new(w));
    }
}

/// No weather any more (no place, or a new one that hasn't come yet): THC shows its own forecast until there is.
pub fn forget() {
    if let Ok(mut latest) = LATEST.lock() {
        *latest = None;
    }
}

/// The places Open-Meteo's geocoder finds by `name` (a city or town, with its country or region after a comma if it likes), for
/// the settings to choose from: by way of pms-fetch, as the daemon's fetches go (`Use::Weather`). Takes seconds: not on a thread
/// that's drawing. What was looked for is never logged.
pub fn search(name: &str) -> Result<Vec<Found>, String> {
    let url = openmeteo::search_url(name)?;
    let got = crate::fetch::fetch(crate::net::Use::Weather, crate::fetch::Kind::Get, &url, std::time::Duration::from_secs(20), 0, openmeteo::SEARCH_MOST)?;
    if got.status != 200 {
        return Err(format!("HTTP {}", got.status));
    }
    openmeteo::read_search(&got.body)
}
