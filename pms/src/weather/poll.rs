//! Fetching THC's weather, in the daemon: only while there's a place to fetch it for and a TV on the taskbar that could show it,
//! by way of pms-fetch (`Use::Weather`, through the proxy when the network settings say).
//!
//! - **How often.** Open-Meteo's forecast about every 30 minutes; in the US, the weather service's alerts about every 12, and its
//!   text forecast hourly (where the place is on its grid, which that needs, once a day). Twice as long between them on
//!   battery, or with nobody at the PC for 10 minutes; nothing at all once nobody's been at it for an hour, until somebody is.
//! - **When it fails** the last that came is kept, its `fetched` saying how old it is, and it's asked again after 2 minutes,
//!   then 4, 8 and so on to 2 hours; a server that answered and said no counts three times over, and is left alone for longer.
//! - **A new place, or new units,** and what was kept is for something else: it's let go of (THC shows its own forecast until the
//!   new one's in), and everything's asked for at once.
//!
//! The place and its coordinates are never logged: only that there's one, and how the services answered.

use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime};

use super::place::Place;
use super::{Alert, Period, Units, Weather, nws, openmeteo};

const FORECAST_EVERY: Duration = Duration::from_secs(30 * 60);
const ALERTS_EVERY: Duration = Duration::from_secs(12 * 60);
const TEXT_EVERY: Duration = Duration::from_secs(60 * 60);
/// How long where the place is on the weather service's grid is gone by before it's asked again.
const POINT_KEPT: Duration = Duration::from_secs(24 * 3600);
/// How long to wait for each answer.
const PATIENCE: Duration = Duration::from_secs(20);
/// Nobody's touched the PC for this long: it's twice as long between fetches. For this long: none at all.
const AWAY_MS: u64 = 10 * 60_000;
const GONE_MS: u64 = 60 * 60_000;
/// How often what's kept is handed on again even when nothing new has come, for the hours gone by to drop off its front.
const AGAIN: Duration = Duration::from_secs(5 * 60);

/// What the settings and the daemon say, every second or so.
#[derive(Clone, Default)]
struct Wanted {
    place: Option<Place>,
    units: Units,
    sets: usize,
    battery: bool,
}

static WANTED: Mutex<Option<Wanted>> = Mutex::new(None);
static RUNNING: AtomicBool = AtomicBool::new(false);

/// The place file as last read: when it was written then, and what it said.
static FILE: Mutex<Option<(Option<SystemTime>, Option<Place>)>> = Mutex::new(None);

/// The place chosen, from its file beside the settings at `path`: read again only when the file's been written since. One that
/// won't do is none, and said once (never what's in it).
fn place(path: &Path) -> Option<Place> {
    let file = crate::config::place_path(path);
    // In the studio, what the file says as the daemon last said it, which it does each time it's written: the studio can't read the
    // settings' folder. The times it's said, for when it was written.
    let given = crate::studio::inside().then(crate::studio::place);
    let written = match &given {
        Some((said, _)) => Some(SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(*said)),
        None => std::fs::metadata(&file).and_then(|m| m.modified()).ok(),
    };
    let mut known = FILE.lock().ok()?;
    if let Some((at, place)) = known.as_ref()
        && *at == written
    {
        return place.clone();
    }
    let had = known.as_ref().and_then(|(_, p)| p.clone());
    let read = match given {
        Some((_, text)) => super::place::parsed(text.as_deref()),
        None => super::place::read(path),
    };
    let place = match read {
        Ok(place) => place,
        Err(e) => {
            crate::log(format!("THC: {} won't do ({e}): no weather is fetched until it's chosen again under Settings > TV", file.file_name().unwrap_or_default().to_string_lossy()));
            None
        }
    };
    match (&had, &place) {
        (None, Some(_)) => crate::log("THC: a place is set for its weather"),
        (Some(was), Some(now)) if was != now => crate::log("THC: its weather's place has changed"),
        (Some(_), None) => crate::log("THC: no place for its weather any more: it shows its own forecast"),
        _ => {}
    }
    *known = Some((written, place.clone()));
    place
}

/// Where the weather's for, in degrees north and east, if there's a place: for what goes over it (iss/passes.rs). Never logged.
pub(crate) fn whereabouts() -> Option<(f64, f64)> {
    WANTED.lock().ok()?.as_ref()?.place.as_ref().map(|p| (p.latitude, p.longitude))
}

/// The units THC's weather comes in: as the settings say ("imperial", "metric"), or "auto", as Windows' region does: °F and mph
/// where it measures as the US does.
pub fn units_of(setting: &str) -> Units {
    match setting {
        "imperial" => Units::Imperial,
        "metric" => Units::Metric,
        _ if measures_as_the_us() => Units::Imperial,
        _ => Units::Metric,
    }
}

/// Whether Windows' region for whoever's signed in measures as the US does (its measurement system, which Region's settings can
/// change): `LOCALE_IMEASURE`, 1.
fn measures_as_the_us() -> bool {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetLocaleInfoEx(name: *const u16, what: u32, data: *mut u16, room: i32) -> i32;
    }
    const LOCALE_IMEASURE: u32 = 0x0D;
    let mut said = [0u16; 4];
    // No name: the user's own locale.
    let n = unsafe { GetLocaleInfoEx(std::ptr::null(), LOCALE_IMEASURE, said.as_mut_ptr(), said.len() as i32) };
    n > 0 && said[0] == u16::from(b'1')
}

/// Takes up what the settings say (`config`, from the file at `path`, with the place beside it), how many TVs there are that could
/// show THC (`sets`: none while PimpMyShell's paused), and whether the PC's on battery: every second or so. With a place and a set,
/// the fetching starts, if it hasn't; without a place, what was fetched is let go of, and THC shows its own forecast again.
pub fn follow(config: &crate::config::Config, path: &Path, sets: usize, battery: bool) {
    let place = place(path);
    if place.is_none() {
        super::forget();
    }
    let on = place.is_some() && sets > 0;
    if let Ok(mut w) = WANTED.lock() {
        *w = Some(Wanted { place, units: units_of(&config.thc_units), sets, battery });
    }
    if on && !fell_lately(Instant::now()) && !RUNNING.swap(true, Ordering::AcqRel) {
        // Started again should it panic; and should it panic too often for that, it isn't left "running" with nothing fetching.
        let fallen = Fallen(AtomicBool::new(true));
        crate::crash::keep_running("weather", || false, move || {
            fetcher();
            fallen.0.store(false, Ordering::Relaxed);
        });
    }
}

/// When the fetcher last fell over for good: it panicked again and again, and `keep_running` gave up on it.
static FELL: Mutex<Option<Instant>> = Mutex::new(None);
/// How long it's left after it fell over for good, before it's started again: an hour, rather than at once, to fall over again at
/// once, at somebody else's servers (what was fetched went with it, so everything's asked for again).
const FELL_FOR: Duration = Duration::from_secs(60 * 60);

/// Whether it fell over for good less than FELL_FOR before `now`.
fn fell_lately(now: Instant) -> bool {
    FELL.lock().ok().and_then(|f| *f).is_some_and(|at| now.duration_since(at) < FELL_FOR)
}

/// Held by what `keep_running` runs the fetcher in, and let go with it when that ends: if the fetcher didn't return (it's seen to
/// RUNNING itself then), it fell over for good, and isn't running any more, so `follow` may start it again, in a while.
struct Fallen(AtomicBool);

impl Drop for Fallen {
    fn drop(&mut self) {
        if self.0.load(Ordering::Relaxed) {
            if let Ok(mut fell) = FELL.lock() {
                *fell = Some(Instant::now());
            }
            RUNNING.store(false, Ordering::Release);
            crate::log(format!("THC: its weather's fetcher fell over for good: it's started again in {} minutes", FELL_FOR.as_secs() / 60));
        }
    }
}

fn wanted() -> Wanted {
    WANTED.lock().ok().and_then(|w| w.clone()).unwrap_or_default()
}

fn unix() -> i64 {
    (pms_screen::now_ms() / 1000) as i64
}

/// How long since anybody touched the keyboard or mouse, in ms.
fn idle_ms() -> u64 {
    use windows::Win32::System::SystemInformation::GetTickCount;
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
    let mut info = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    if !unsafe { GetLastInputInfo(&mut info) }.as_bool() {
        return 0;
    }
    u64::from(unsafe { GetTickCount() }.wrapping_sub(info.dwTime))
}

/// What went wrong with a fetch: it couldn't be had, or the server answered and said no (its HTTP status).
#[derive(Debug, PartialEq)]
enum Trouble {
    Unanswered(String),
    Refused(u16),
}

impl std::fmt::Display for Trouble {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Trouble::Unanswered(why) => f.write_str(why),
            Trouble::Refused(status) => write!(f, "HTTP {status}"),
        }
    }
}

/// After `n` failures in a row (a refusal counts three), at least this long before the next try: 2, 4, 8, 16, 32 and 64 minutes,
/// then 2 hours. Both are somebody else's servers, free to everybody: one that's struggling isn't asked again and again.
fn backoff(n: u32) -> Duration {
    match n {
        0 => Duration::ZERO,
        _ => Duration::from_secs(60 * (1u64 << n.min(7)).min(120)),
    }
}

/// One of the things fetched: when it's next due, and how many times in a row it's failed.
#[derive(Default)]
struct Source {
    name: &'static str,
    next: Option<Instant>,
    failures: u32,
}

impl Source {
    fn new(name: &'static str) -> Source {
        Source { name, ..Source::default() }
    }

    fn due(&self, now: Instant) -> bool {
        self.next.is_none_or(|next| now >= next)
    }

    fn done(&mut self, now: Instant, every: Duration) {
        if self.failures > 0 {
            crate::log(format!("THC: {} answered again", self.name));
        }
        (self.failures, self.next) = (0, Some(now + every));
    }

    fn failed(&mut self, now: Instant, why: &Trouble) {
        let before = self.failures;
        self.failures = before.saturating_add(if matches!(why, Trouble::Refused(_)) { 3 } else { 1 });
        if before == 0 {
            crate::log(format!("THC: nothing from {} ({why}): tried again in {} minutes", self.name, backoff(self.failures).as_secs() / 60));
        }
        self.next = Some(now + backoff(self.failures));
    }
}

/// An error from fetching, as it may be logged: anything that names where it went, and so where the place is, left out.
fn unnamed(error: &str, place: &Place) -> String {
    let near = |v: f64| [format!("{v:.4}"), format!("{v:.2}"), format!("{v}")];
    let names_it = error.contains("://") || error.contains("latitude") || error.contains("point") || near(place.latitude).iter().chain(&near(place.longitude)).any(|c| error.contains(c.as_str()));
    if names_it { "it went wrong in a way that names where it was going".to_string() } else { error.to_string() }
}

/// `url`, fetched for THC's weather: its bytes, if it answered 200. No more than `most` of them.
fn get(url: &str, most: usize, redirects: u32, place: &Place) -> Result<Vec<u8>, Trouble> {
    let got = crate::fetch::fetch(crate::net::Use::Weather, crate::fetch::Kind::Get, url, PATIENCE, redirects, most).map_err(|e| Trouble::Unanswered(unnamed(&e, place)))?;
    if got.status != 200 {
        return Err(Trouble::Refused(got.status));
    }
    Ok(got.body)
}

/// Everything fetched so far, for one place in one set of units.
struct Fetched {
    place: Place,
    units: Units,
    forecast: Option<(openmeteo::Forecast, i64)>,
    alerts: Vec<Alert>,
    text: Vec<Period>,
    /// Where the text forecast is (the weather service's grid), and when that was asked.
    grid: Option<(String, Instant)>,
    sources: [Source; 3],
    /// When what's kept was last handed on.
    handed: Option<Instant>,
}

const FORECAST: usize = 0;
const ALERTS: usize = 1;
const TEXT: usize = 2;

impl Fetched {
    fn new(place: Place, units: Units) -> Fetched {
        Fetched { place, units, forecast: None, alerts: Vec::new(), text: Vec::new(), grid: None, sources: [Source::new("Open-Meteo"), Source::new("the weather service's alerts"), Source::new("the weather service's forecast")], handed: None }
    }

    /// Fetches whatever's due, `slow` times as long between them as usual. Whether anything new came.
    fn fetch_due(&mut self, now: Instant, slow: u32) -> bool {
        let mut new = false;
        if self.sources[FORECAST].due(now) {
            let url = openmeteo::forecast_url(&self.place, self.units);
            match get(&url, openmeteo::FORECAST_MOST, 0, &self.place).and_then(|body| openmeteo::read_forecast(&body, self.units).map_err(Trouble::Unanswered)) {
                Ok(f) => {
                    self.forecast = Some((f, unix()));
                    self.sources[FORECAST].done(now, FORECAST_EVERY * slow);
                    new = true;
                }
                Err(e) => self.sources[FORECAST].failed(now, &e),
            }
        }
        if !nws::covers(&self.place.country) {
            return new;
        }
        if self.sources[ALERTS].due(now) {
            match get(&nws::alerts_url(&self.place), nws::ALERTS_MOST, 1, &self.place).and_then(|body| nws::read_alerts(&body, unix()).map_err(Trouble::Unanswered)) {
                Ok(alerts) => {
                    new |= alerts != self.alerts;
                    self.alerts = alerts;
                    self.sources[ALERTS].done(now, ALERTS_EVERY * slow);
                }
                Err(e) => self.sources[ALERTS].failed(now, &e),
            }
        }
        if self.sources[TEXT].due(now) {
            match self.text_forecast(now) {
                Ok(text) => {
                    new |= text != self.text;
                    self.text = text;
                    self.sources[TEXT].done(now, TEXT_EVERY * slow);
                }
                Err(e) => self.sources[TEXT].failed(now, &e),
            }
        }
        new
    }

    /// The weather service's text forecast: where the place is on its grid first, if that isn't known or is a day old.
    fn text_forecast(&mut self, now: Instant) -> Result<Vec<Period>, Trouble> {
        if self.grid.as_ref().is_none_or(|(_, at)| now.duration_since(*at) >= POINT_KEPT) {
            let body = get(&nws::points_url(&self.place), nws::POINTS_MOST, 1, &self.place)?;
            self.grid = Some((nws::read_points(&body).map_err(Trouble::Unanswered)?, now));
        }
        let Some((forecast, _)) = &self.grid else { return Err(Trouble::Unanswered("nowhere".into())) };
        match get(&nws::text_url(forecast, self.units), nws::TEXT_MOST, 1, &self.place) {
            Ok(body) => nws::read_text(&body).map_err(Trouble::Unanswered),
            // The grid moved: it's asked where the place is again next time.
            Err(e) => {
                if e == Trouble::Refused(404) {
                    self.grid = None;
                }
                Err(e)
            }
        }
    }

    /// What's kept, as THC draws it, as of `now` (seconds since 1970): none until Open-Meteo's answered once. The hours and days
    /// that are over, and the alerts that are, are left out.
    fn weather(&self, now: i64) -> Option<Weather> {
        let (f, fetched) = self.forecast.as_ref()?;
        let hour = f.hourly.iter().rposition(|h| h.at <= now).unwrap_or(0);
        Some(Weather {
            place: self.place.name.clone(),
            fetched: *fetched,
            units: self.units,
            current: Some(f.current.clone()),
            hourly: f.hourly[hour.min(f.hourly.len())..].to_vec(),
            daily: f.daily.iter().filter(|d| d.at + 86_400 > now).cloned().collect(),
            alerts: self.alerts.iter().filter(|a| a.ends.is_none_or(|e| e > now)).cloned().collect(),
            text: self.text.clone(),
            utc_offset: f.utc_offset,
            over: crate::iss::passes::next().map(|p| (p, now)),
        })
    }

    /// Hands what's kept on (weather::keep), if anything new came or it's a while since it was.
    fn hand_on(&mut self, new: bool, now: Instant) {
        if !(new || self.handed.is_none_or(|at| now.duration_since(at) >= AGAIN)) {
            return;
        }
        if let Some(w) = self.weather(unix()) {
            super::keep(w);
            self.handed = Some(now);
        }
    }
}

/// What's been fetched, and when each thing's next due, while the fetcher isn't running (no set for a while, or PimpMyShell paused):
/// started again, it carries on from there rather than ask for everything at once.
static KEPT: Mutex<Option<Fetched>> = Mutex::new(None);

/// Fetches, as often as it should, for as long as there's a place and a set.
fn fetcher() {
    let mut fetched: Option<Fetched> = KEPT.lock().ok().and_then(|mut k| k.take());
    loop {
        let w = wanted();
        let Some(place) = w.place.clone().filter(|_| w.sets > 0) else {
            // Kept for when there's a set again; but with no place, there's nothing to keep.
            if let Ok(mut kept) = KEPT.lock() {
                *kept = fetched.take().filter(|_| w.place.is_some());
            }
            RUNNING.store(false, Ordering::Release);
            // Wanted again just then, and found it running.
            let w = wanted();
            if w.place.is_some() && w.sets > 0 && !RUNNING.swap(true, Ordering::AcqRel) {
                fetched = KEPT.lock().ok().and_then(|mut k| k.take());
                continue;
            }
            return;
        };
        // Another place, or other units: what's kept is for something else.
        if fetched.as_ref().is_none_or(|f| f.place != place || f.units != w.units) {
            if fetched.is_some() {
                super::forget();
            }
            fetched = Some(Fetched::new(place, w.units));
        }
        let Some(f) = fetched.as_mut() else { return };
        let idle = idle_ms();
        if idle < GONE_MS {
            let now = Instant::now();
            let slow = if w.battery || idle >= AWAY_MS { 2 } else { 1 };
            let new = f.fetch_due(now, slow);
            f.hand_on(new, now);
        }
        std::thread::sleep(Duration::from_secs(1));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn springfield() -> Place {
        Place { name: "Springfield".into(), country: "US".into(), latitude: 39.80172, longitude: -89.64371 }
    }

    #[test]
    fn a_failure_is_asked_again_later_and_later() {
        assert_eq!([0, 1, 2, 3, 6, 7, 20].map(|n| backoff(n).as_secs() / 60), [0, 2, 4, 8, 64, 120, 120]);
        let now = Instant::now();
        let mut s = Source::new("Open-Meteo");
        assert!(s.due(now), "due at once, the first time");
        s.failed(now, &Trouble::Unanswered("timed out".into()));
        assert!(!s.due(now) && s.due(now + Duration::from_secs(120)));
        s.failed(now, &Trouble::Refused(503));
        assert_eq!(s.failures, 4, "a server that said no counts three times over");
        s.done(now, FORECAST_EVERY);
        assert!(s.failures == 0 && !s.due(now + Duration::from_secs(29 * 60)) && s.due(now + FORECAST_EVERY));
    }

    #[test]
    fn what_names_where_it_went_isnt_logged() {
        let place = springfield();
        assert_eq!(unnamed("timeout: global", &place), "timeout: global");
        for named in ["bad uri: https://api.open-meteo.com/v1/forecast?latitude=39.8017", "no route to 39.80", "-89.64371 refused"] {
            assert!(!unnamed(named, &place).contains("39.8") && !unnamed(named, &place).contains("89.6"), "{named}");
        }
    }

    #[test]
    fn what_thc_is_handed_is_what_isnt_over() {
        let mut f = Fetched::new(springfield(), Units::Imperial);
        assert!(f.weather(0).is_none(), "nothing until Open-Meteo's answered");
        let forecast = openmeteo::read_forecast(include_str!("samples/open-meteo-berlin-f.json").as_bytes(), Units::Imperial).unwrap();
        let first = forecast.hourly[0].at;
        f.forecast = Some((forecast, first));
        f.alerts = vec![Alert { event: "Wind Advisory".into(), ends: Some(first + 600), ..Alert::default() }, Alert { event: "Flood Watch".into(), ends: None, ..Alert::default() }];
        let w = f.weather(first + 2 * 3600 + 5).unwrap();
        assert_eq!((w.place.as_str(), w.fetched, w.utc_offset), ("Springfield", first, 3600));
        assert_eq!(w.hourly[0].at, first + 2 * 3600, "from the hour that's begun");
        assert_eq!(w.alerts.iter().map(|a| a.event.as_str()).collect::<Vec<_>>(), ["Flood Watch"], "the advisory's over");
        assert_eq!(w.daily.len(), 7);
        assert_eq!(f.weather(first + 30 * 3600).unwrap().daily.len(), 6, "yesterday's gone");
    }

    /// As `keep_running` lets go of the fetcher: one that returned has seen to RUNNING itself; one that fell over for good isn't
    /// left "running", and is started again, but only in a while.
    #[test]
    fn a_fetcher_that_fell_over_for_good_isnt_left_running() {
        let now = Instant::now();
        RUNNING.store(true, Ordering::Release);
        drop(Fallen(AtomicBool::new(false)));
        assert!(RUNNING.load(Ordering::Acquire) && !fell_lately(now), "it returned");
        drop(Fallen(AtomicBool::new(true)));
        assert!(!RUNNING.load(Ordering::Acquire), "for follow to start it again");
        assert!(fell_lately(Instant::now()) && !fell_lately(Instant::now() + FELL_FOR), "in an hour");
        *FELL.lock().unwrap() = None;
    }

    #[test]
    fn units_go_by_the_setting_or_by_windows() {
        assert_eq!(units_of("imperial"), Units::Imperial);
        assert_eq!(units_of("metric"), Units::Metric);
        // Whatever this PC's region is, auto is one of them.
        assert_eq!(units_of("auto"), if measures_as_the_us() { Units::Imperial } else { Units::Metric });
    }
}
