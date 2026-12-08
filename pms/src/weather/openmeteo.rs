//! Open-Meteo (https://open-meteo.com): the conditions and the forecasts for the place chosen, and its geocoder, which finds a
//! place by its name. Free, with no key, everywhere; its data under CC BY 4.0, which THC credits as "Weather data by Open-Meteo.com"
//! wherever it's described, the settings' Network page and Settings > TV.
//!
//! What it answers is read here, in the daemon (and the geocoder's in the settings), as the speed demos' list and Streamlink's
//! releases are: plain JSON, no more than `FORECAST_MOST` or `SEARCH_MOST` of it (pms-fetch reads no more, and fetch.rs believes
//! no more), into types that take only what's used, each value checked and held to what it can be before it's kept. A field
//! that's missing or of the wrong kind, arrays that don't line up, or units that aren't the ones asked for, and the whole answer
//! is refused.

use serde::Deserialize;

use super::place::Place;
use super::{Current, Day, Hour, Sky, Units};

/// The forecast.
pub const FORECAST: &str = "https://api.open-meteo.com/v1/forecast";
/// The geocoder.
pub const GEOCODER: &str = "https://geocoding-api.open-meteo.com/v1/search";
/// The most an answer may be: the forecast asked for is about 10 KB, and a search's ten places about 6.
pub const FORECAST_MOST: usize = 256 << 10;
pub const SEARCH_MOST: usize = 128 << 10;

const CURRENT: &str = "temperature_2m,apparent_temperature,relative_humidity_2m,dew_point_2m,weather_code,is_day,cloud_cover,pressure_msl,wind_speed_10m,wind_direction_10m,wind_gusts_10m,visibility,uv_index";
const HOURLY: &str = "temperature_2m,weather_code,is_day,precipitation_probability,wind_speed_10m,pressure_msl";
const DAILY: &str = "weather_code,temperature_2m_max,temperature_2m_min,precipitation_probability_max,precipitation_sum,wind_speed_10m_max,uv_index_max,sunrise,sunset";
/// The hours before now that are asked for too: the pressure then, for whether it's rising or falling.
const PAST_HOURS: usize = 3;

/// The forecast for `place`, in `units`: now, 48 hours, 7 days, with the hours before now that say how the pressure's going, and
/// times as seconds since 1970 (the days' at the place's own midnights).
pub fn forecast_url(place: &Place, units: Units) -> String {
    let (temperature, wind, precipitation) = match units {
        Units::Imperial => ("fahrenheit", "mph", "inch"),
        Units::Metric => ("celsius", "kmh", "mm"),
    };
    format!(
        "{FORECAST}?latitude={:.4}&longitude={:.4}&current={CURRENT}&hourly={HOURLY}&daily={DAILY}&timezone=auto&timeformat=unixtime&forecast_days=7&forecast_hours=48&past_hours={PAST_HOURS}&temperature_unit={temperature}&wind_speed_unit={wind}&precipitation_unit={precipitation}",
        place.latitude, place.longitude
    )
}

/// The units each kind of value should come in, as Open-Meteo names them: temperature, wind, rain, and the distances it can see.
fn said_units(units: Units) -> (&'static [&'static str], &'static [&'static str], &'static [&'static str], &'static [&'static str]) {
    match units {
        Units::Imperial => (&["°F"], &["mp/h", "mph"], &["inch"], &["ft", "m"]),
        Units::Metric => (&["°C"], &["km/h"], &["mm"], &["m"]),
    }
}

/// What a forecast comes to, in the units asked for.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Forecast {
    pub current: Current,
    pub hourly: Vec<Hour>,
    pub daily: Vec<Day>,
    /// The place's offset from UTC, seconds.
    pub utc_offset: i32,
}

#[derive(Deserialize)]
struct Answer {
    utc_offset_seconds: i32,
    current_units: CurrentUnits,
    current: CurrentRaw,
    hourly_units: HourlyUnits,
    hourly: HourlyRaw,
    daily_units: DailyUnits,
    daily: DailyRaw,
}

#[derive(Deserialize)]
struct CurrentUnits {
    temperature_2m: String,
    wind_speed_10m: String,
    visibility: String,
}

#[derive(Deserialize)]
struct HourlyUnits {
    temperature_2m: String,
    wind_speed_10m: String,
}

#[derive(Deserialize)]
struct DailyUnits {
    temperature_2m_max: String,
    precipitation_sum: String,
}

/// Each of these can be null: a value a model hasn't got.
#[derive(Deserialize)]
struct CurrentRaw {
    time: i64,
    temperature_2m: Option<f64>,
    apparent_temperature: Option<f64>,
    relative_humidity_2m: Option<f64>,
    dew_point_2m: Option<f64>,
    weather_code: Option<f64>,
    is_day: Option<f64>,
    cloud_cover: Option<f64>,
    pressure_msl: Option<f64>,
    wind_speed_10m: Option<f64>,
    wind_direction_10m: Option<f64>,
    wind_gusts_10m: Option<f64>,
    visibility: Option<f64>,
    uv_index: Option<f64>,
}

#[derive(Deserialize)]
struct HourlyRaw {
    time: Vec<i64>,
    temperature_2m: Vec<Option<f64>>,
    weather_code: Vec<Option<f64>>,
    is_day: Vec<Option<f64>>,
    precipitation_probability: Vec<Option<f64>>,
    wind_speed_10m: Vec<Option<f64>>,
    pressure_msl: Vec<Option<f64>>,
}

#[derive(Deserialize)]
struct DailyRaw {
    time: Vec<i64>,
    weather_code: Vec<Option<f64>>,
    temperature_2m_max: Vec<Option<f64>>,
    temperature_2m_min: Vec<Option<f64>>,
    precipitation_probability_max: Vec<Option<f64>>,
    precipitation_sum: Vec<Option<f64>>,
    wind_speed_10m_max: Vec<Option<f64>>,
    uv_index_max: Vec<Option<f64>>,
    sunrise: Vec<Option<i64>>,
    sunset: Vec<Option<i64>>,
}

/// The most hours and days an answer may have: more than were asked for is something else.
const MOST_HOURS: usize = 48 + PAST_HOURS + 2;
const MOST_DAYS: usize = 16;
/// Times before this (2001) or after this (2286) aren't times anybody's forecast is for.
const TIMES: std::ops::RangeInclusive<i64> = 1_000_000_000..=9_999_999_999;

/// A whole number of something, from what can be any number: rounded, and held to `lo..=hi`.
fn whole(v: Option<f64>, lo: i32, hi: i32) -> i32 {
    v.filter(|v| v.is_finite()).map_or(0, |v| v.round().clamp(f64::from(lo), f64::from(hi)) as i32)
}

fn count(v: Option<f64>, hi: u32) -> u32 {
    whole(v, 0, hi as i32) as u32
}

fn percent(v: Option<f64>) -> u8 {
    whole(v, 0, 100) as u8
}

/// A number with `places` decimals, held to `lo..=hi`.
fn decimals(v: Option<f64>, places: i32, lo: f64, hi: f64) -> f32 {
    let scale = 10f64.powi(places);
    v.filter(|v| v.is_finite()).map_or(0.0, |v| ((v.clamp(lo, hi) * scale).round() / scale) as f32)
}

/// Pressure at sea level, as THC says it: inches of mercury to two places, or whole hPa and a tenth.
fn pressure(hpa: f64, units: Units) -> f32 {
    match units {
        Units::Imperial => decimals(Some(hpa * 0.029_529_983), 2, 25.0, 32.5),
        Units::Metric => decimals(Some(hpa), 1, 850.0, 1100.0),
    }
}

/// How far it can see, in metres (or feet, as Open-Meteo has it with imperial units), as THC says it: miles or kilometres, to a
/// tenth.
fn visibility(v: Option<f64>, unit: &str, units: Units) -> f32 {
    let metres = v.map(|v| if unit == "ft" { v * 0.3048 } else { v });
    match units {
        Units::Imperial => decimals(metres.map(|m| m / 1609.344), 1, 0.0, 999.0),
        Units::Metric => decimals(metres.map(|m| m / 1000.0), 1, 0.0, 999.0),
    }
}

/// A WMO weather code, as Open-Meteo gives it (its docs list 0 to 99, not all of them), folded into what THC's icons tell apart.
/// One it doesn't list is taken by the kind it's among.
pub fn sky(code: u32) -> Sky {
    match code {
        0 => Sky::Clear,
        1 => Sky::MostlyClear,
        2 => Sky::PartlyCloudy,
        3 => Sky::Cloudy,
        4..=49 => Sky::Fog,
        50..=55 => Sky::Drizzle,
        56 | 57 | 66 | 67 => Sky::FreezingRain,
        // Rain and snow together, as rain or as showers, and ice pellets: what nothing else here is.
        68 | 69 | 79 | 83 | 84 | 87 | 88 => Sky::Sleet,
        58..=63 => Sky::Rain,
        64 | 65 | 82 => Sky::HeavyRain,
        70..=73 | 77 | 78 => Sky::Snow,
        74..=76 => Sky::HeavySnow,
        80 | 81 => Sky::Showers,
        85 | 86 => Sky::SnowShowers,
        89 | 90 | 96 | 99 => Sky::ThunderHail,
        91..=95 | 97 | 98 => Sky::Thunder,
        _ => Sky::Cloudy,
    }
}

fn sky_of(v: Option<f64>) -> Sky {
    sky(count(v, 99))
}

/// How the pressure's going: up or down a hectopascal or more since three hours ago (as a barometer's tendency is told), or steady.
fn trend(now: f64, then: Option<f64>) -> i8 {
    match then.filter(|t| t.is_finite()).map(|then| now - then) {
        Some(d) if d >= 1.0 => 1,
        Some(d) if d <= -1.0 => -1,
        _ => 0,
    }
}

/// What a forecast's answer says, in `units`, which it must be in. Refused whole if it isn't what was asked for.
pub fn read_forecast(body: &[u8], units: Units) -> Result<Forecast, String> {
    if body.len() > FORECAST_MOST {
        return Err("a forecast bigger than it should be".into());
    }
    let a: Answer = serde_json::from_slice(body).map_err(|e| format!("Open-Meteo's forecast: {e}"))?;
    let (temperature, wind, rain, distance) = said_units(units);
    let fits = |unit: &str, ok: &[&str]| ok.contains(&unit);
    if !(fits(&a.current_units.temperature_2m, temperature) && fits(&a.hourly_units.temperature_2m, temperature) && fits(&a.daily_units.temperature_2m_max, temperature)) {
        return Err("Open-Meteo's forecast isn't in the degrees asked for".into());
    }
    if !(fits(&a.current_units.wind_speed_10m, wind) && fits(&a.hourly_units.wind_speed_10m, wind) && fits(&a.daily_units.precipitation_sum, rain) && fits(&a.current_units.visibility, distance)) {
        return Err("Open-Meteo's forecast isn't in the units asked for".into());
    }
    if !(-14 * 3600..=14 * 3600).contains(&a.utc_offset_seconds) || !TIMES.contains(&a.current.time) {
        return Err("Open-Meteo's forecast isn't for anywhere, or any time".into());
    }
    let (h, d) = (&a.hourly, &a.daily);
    let hours = h.time.len();
    if hours > MOST_HOURS || [h.temperature_2m.len(), h.weather_code.len(), h.is_day.len(), h.precipitation_probability.len(), h.wind_speed_10m.len(), h.pressure_msl.len()].iter().any(|n| *n != hours) {
        return Err("Open-Meteo's hours don't line up".into());
    }
    let days = d.time.len();
    if days > MOST_DAYS || [d.weather_code.len(), d.temperature_2m_max.len(), d.temperature_2m_min.len(), d.precipitation_probability_max.len(), d.precipitation_sum.len(), d.wind_speed_10m_max.len(), d.uv_index_max.len(), d.sunrise.len(), d.sunset.len()].iter().any(|n| *n != days) {
        return Err("Open-Meteo's days don't line up".into());
    }
    if h.time.iter().chain(&d.time).any(|t| !TIMES.contains(t)) || h.time.windows(2).any(|w| w[0] >= w[1]) || d.time.windows(2).any(|w| w[0] >= w[1]) {
        return Err("Open-Meteo's times aren't in order".into());
    }
    let c = &a.current;
    let Some(hpa) = c.pressure_msl.filter(|p| p.is_finite()) else { return Err("Open-Meteo's forecast has no pressure".into()) };
    let (Some(_), Some(_)) = (c.temperature_2m, c.weather_code) else { return Err("Open-Meteo's forecast has no temperature or sky".into()) };
    // The hour now is the last that's begun: hours start where the place's do, which isn't always on UTC's.
    let now_at = h.time.iter().rposition(|t| *t <= c.time).unwrap_or(0);
    let then = now_at.checked_sub(PAST_HOURS).and_then(|i| h.pressure_msl[i]);
    let current = Current {
        temp: whole(c.temperature_2m, -150, 200),
        feels: whole(c.apparent_temperature.or(c.temperature_2m), -150, 200),
        sky: sky_of(c.weather_code),
        day: c.is_day.is_some_and(|d| d >= 0.5),
        humidity: percent(c.relative_humidity_2m),
        dew_point: whole(c.dew_point_2m, -150, 200),
        wind_speed: count(c.wind_speed_10m, 400),
        wind_gust: count(c.wind_gusts_10m.or(c.wind_speed_10m), 400),
        wind_from: (count(c.wind_direction_10m, 360) % 360) as u16,
        pressure: pressure(hpa, units),
        pressure_trend: trend(hpa, then),
        visibility: visibility(c.visibility, &a.current_units.visibility, units),
        uv_index: decimals(c.uv_index, 1, 0.0, 20.0),
        clouds: percent(c.cloud_cover),
    };
    let hourly = (now_at..hours)
        .take(48)
        .map(|i| Hour { at: h.time[i], temp: whole(h.temperature_2m[i], -150, 200), sky: sky_of(h.weather_code[i]), day: h.is_day[i].is_some_and(|d| d >= 0.5), precip_chance: percent(h.precipitation_probability[i]), wind_speed: count(h.wind_speed_10m[i], 400) })
        .collect();
    let daily = (0..days)
        .take(7)
        .map(|i| {
            let at = d.time[i];
            // In a polar day or night there's no sunrise or sunset that day: whatever's said, if it isn't one in the day, is none.
            let sun = match (d.sunrise[i], d.sunset[i]) {
                (Some(up), Some(down)) if at <= up && up < down && down <= at + 26 * 3600 && down - up < 86_400 => (Some(up), Some(down)),
                _ => (None, None),
            };
            let precip_most = if units == Units::Imperial { 100.0 } else { 2500.0 };
            Day {
                at,
                high: whole(d.temperature_2m_max[i], -150, 200),
                low: whole(d.temperature_2m_min[i], -150, 200),
                sky: sky_of(d.weather_code[i]),
                precip_chance: percent(d.precipitation_probability_max[i]),
                precip_amount: decimals(d.precipitation_sum[i], 2, 0.0, precip_most),
                wind_max: count(d.wind_speed_10m_max[i], 400),
                uv_max: decimals(d.uv_index_max[i], 1, 0.0, 20.0),
                sunrise: sun.0,
                sunset: sun.1,
            }
        })
        .collect();
    Ok(Forecast { current, hourly, daily, utc_offset: a.utc_offset_seconds })
}

/// A place the geocoder found: what the settings show of it, to choose by. Only its name, coordinates and country's code are
/// kept, once it's chosen (`place`).
#[derive(Clone, PartialEq)]
pub struct Found {
    pub name: String,
    /// Its state, province or region, if the geocoder said.
    pub region: String,
    /// Its country, by name, as the geocoder says it.
    pub country: String,
    /// The same, as ISO 3166 has it: "US".
    pub country_code: String,
    pub latitude: f64,
    pub longitude: f64,
}

impl Found {
    /// The place as it's kept.
    pub fn place(&self) -> Place {
        Place { name: self.name.clone(), country: self.country_code.clone(), latitude: self.latitude, longitude: self.longitude }
    }
}

/// The most places a search lists.
pub const MOST_FOUND: usize = 10;
/// The fewest and most characters a name to search for may have: the geocoder finds nothing for one.
pub const SEARCH_LENGTH: (usize, usize) = (2, 100);

/// `text` as it goes in an address: every byte but letters, digits and `-_.~` as `%XX`.
fn escaped(text: &str) -> String {
    text.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { char::from(b).to_string() } else { format!("%{b:02X}") }).collect()
}

/// The geocoder's address for places called `name` (with a country or region after a comma if it likes), in English. An error
/// if there's nothing to look for.
pub fn search_url(name: &str) -> Result<String, String> {
    let name = name.trim();
    let length = name.chars().count();
    if length < SEARCH_LENGTH.0 || length > SEARCH_LENGTH.1 || name.chars().any(char::is_control) {
        return Err("a name of 2 to 100 characters".into());
    }
    Ok(format!("{GEOCODER}?name={}&count={MOST_FOUND}&language=en&format=json", escaped(name)))
}

#[derive(Deserialize)]
struct Search {
    /// Not there at all when nothing's found.
    #[serde(default)]
    results: Vec<serde_json::Value>,
}

#[derive(Deserialize)]
struct Listed {
    name: String,
    latitude: f64,
    longitude: f64,
    #[serde(default)]
    country_code: String,
    #[serde(default)]
    country: String,
    #[serde(default)]
    admin1: String,
}

/// A string from an answer, as it's shown: no control characters, and no longer than `most` characters.
pub fn tidy(text: &str, most: usize) -> String {
    let plain: String = text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    let plain = plain.split_whitespace().collect::<Vec<_>>().join(" ");
    if plain.chars().count() <= most { plain } else { plain.chars().take(most - 1).chain(['…']).collect() }
}

/// The places a search's answer lists, as many as `MOST_FOUND`. One that can't be a place is passed over.
pub fn read_search(body: &[u8]) -> Result<Vec<Found>, String> {
    if body.len() > SEARCH_MOST {
        return Err("an answer bigger than it should be".into());
    }
    let search: Search = serde_json::from_slice(body).map_err(|e| format!("Open-Meteo's geocoder: {e}"))?;
    Ok(search
        .results
        .into_iter()
        .take(MOST_FOUND)
        .filter_map(|r| serde_json::from_value::<Listed>(r).ok())
        .filter_map(|r| {
            let code = r.country_code.trim().to_ascii_uppercase();
            let place = Place { name: tidy(&r.name, 100), country: code, latitude: r.latitude, longitude: r.longitude }.checked().ok()?;
            Some(Found { name: place.name, region: tidy(&r.admin1, 60), country: tidy(&r.country, 60), country_code: place.country, latitude: place.latitude, longitude: place.longitude })
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    const BERLIN_F: &str = include_str!("samples/open-meteo-berlin-f.json");
    const BERLIN_C: &str = include_str!("samples/open-meteo-berlin-c.json");
    const SPRINGFIELD: &str = include_str!("samples/geocoding-springfield.json");

    #[test]
    fn a_forecast_comes_in_the_units_asked_for_and_from_the_hour_now() {
        let f = read_forecast(BERLIN_F.as_bytes(), Units::Imperial).unwrap();
        let c = &f.current;
        assert_eq!((c.temp, c.feels, c.dew_point, c.humidity, c.clouds), (30, 23, 25, 79, 100), "rounded, as they're shown");
        assert_eq!((c.sky, c.day), (Sky::Cloudy, false));
        assert_eq!((c.wind_speed, c.wind_gust, c.wind_from), (6, 13, 165));
        // 1029.3 hPa, three hours after 1028.6: steady, in inches.
        assert!((c.pressure - 30.40).abs() < 0.005 && c.pressure_trend == 0, "{} {}", c.pressure, c.pressure_trend);
        // 102624.672 ft is 19.4 miles.
        assert!((c.visibility - 19.4).abs() < 0.05, "{}", c.visibility);
        assert_eq!(f.utc_offset, 3600);
        // The hours start with the one that's begun, not the three before it that are only there for the pressure.
        assert_eq!(f.hourly.len(), 48);
        assert_eq!(f.hourly[0].at, 1_796_004_000);
        assert!(f.hourly.windows(2).all(|w| w[1].at - w[0].at == 3600));
        assert_eq!(f.daily.len(), 7);
        let today = &f.daily[0];
        assert_eq!((today.at, today.high, today.sky), (1_795_993_200, 35, Sky::Cloudy));
        assert_eq!((today.sunrise, today.sunset), (Some(1_796_021_568), Some(1_796_050_612)));
        assert_eq!(f.daily[2].sky, Sky::Rain);
        assert_eq!(f.daily[4].sky, Sky::Fog);
        // The same in °C: and an answer in °F is refused where °C was asked for, and the other way round.
        let metric = read_forecast(BERLIN_C.as_bytes(), Units::Metric).unwrap();
        assert_eq!((metric.current.temp, metric.current.wind_speed), (-1, 10));
        assert!((metric.current.pressure - 1029.3).abs() < 0.01 && (metric.current.visibility - 31.3).abs() < 0.05, "{} {}", metric.current.pressure, metric.current.visibility);
        assert!(read_forecast(BERLIN_F.as_bytes(), Units::Metric).is_err());
        assert!(read_forecast(BERLIN_C.as_bytes(), Units::Imperial).is_err());
    }

    #[test]
    fn the_pressure_trend_is_three_hours_of_it() {
        assert_eq!(trend(1013.0, Some(1011.5)), 1);
        assert_eq!(trend(1013.0, Some(1014.0)), -1);
        assert_eq!(trend(1013.0, Some(1012.4)), 0);
        assert_eq!(trend(1013.0, None), 0, "nothing to go by is steady");
        let rising = BERLIN_C.replace("\"pressure_msl\":[1028.6,", "\"pressure_msl\":[1026.1,");
        assert_eq!(read_forecast(rising.as_bytes(), Units::Metric).unwrap().current.pressure_trend, 1);
    }

    #[test]
    fn a_forecast_that_isnt_one_is_refused_whole() {
        assert!(read_forecast(b"", Units::Imperial).is_err());
        assert!(read_forecast(b"{\"error\":true,\"reason\":\"Latitude must be in range of -90 to 90\"}", Units::Imperial).is_err());
        // An hour short in one of its arrays.
        let short = BERLIN_F.replace("\"precipitation_probability\":[0,", "\"precipitation_probability\":[");
        assert!(read_forecast(short.as_bytes(), Units::Imperial).is_err_and(|e| e.contains("line up")));
        // A value of the wrong kind.
        let wrong = BERLIN_F.replace("\"temperature_2m\":30.2", "\"temperature_2m\":\"warm\"");
        assert!(read_forecast(wrong.as_bytes(), Units::Imperial).is_err());
        // Too big to be one.
        assert!(read_forecast(&vec![b' '; FORECAST_MOST + 1], Units::Imperial).is_err());
        // What can't be is held to what can: a temperature of a million is no temperature.
        let hot = BERLIN_F.replace("\"temperature_2m\":30.2", "\"temperature_2m\":1000000");
        assert_eq!(read_forecast(hot.as_bytes(), Units::Imperial).unwrap().current.temp, 200);
        // A value that's null is none: no gust is the wind.
        let calm = BERLIN_F.replace("\"wind_gusts_10m\":12.5", "\"wind_gusts_10m\":null");
        assert_eq!(read_forecast(calm.as_bytes(), Units::Imperial).unwrap().current.wind_gust, 6);
    }

    #[test]
    fn every_code_is_some_sky() {
        assert_eq!([0, 1, 2, 3].map(sky), [Sky::Clear, Sky::MostlyClear, Sky::PartlyCloudy, Sky::Cloudy]);
        assert_eq!([45, 48].map(sky), [Sky::Fog; 2]);
        assert_eq!([51, 53, 55].map(sky), [Sky::Drizzle; 3]);
        assert_eq!([56, 57, 66, 67].map(sky), [Sky::FreezingRain; 4]);
        assert_eq!([61, 63, 65].map(sky), [Sky::Rain, Sky::Rain, Sky::HeavyRain]);
        assert_eq!([71, 73, 75, 77].map(sky), [Sky::Snow, Sky::Snow, Sky::HeavySnow, Sky::Snow]);
        assert_eq!([80, 81, 82].map(sky), [Sky::Showers, Sky::Showers, Sky::HeavyRain]);
        assert_eq!([85, 86].map(sky), [Sky::SnowShowers; 2]);
        assert_eq!([95, 96, 97, 99].map(sky), [Sky::Thunder, Sky::ThunderHail, Sky::Thunder, Sky::ThunderHail]);
        assert_eq!(sky(68), Sky::Sleet);
        assert_eq!(sky(1000), Sky::Cloudy);
    }

    #[test]
    fn a_search_finds_places_and_keeps_only_what_a_place_is() {
        let url = search_url(" São Paulo, BR ").unwrap();
        assert!(url.starts_with(GEOCODER) && url.contains("name=S%C3%A3o%20Paulo%2C%20BR&") && !url.contains(' '), "{url}");
        assert!(search_url("a").is_err() && search_url("   ").is_err() && search_url(&"x".repeat(101)).is_err());
        let found = read_search(SPRINGFIELD.as_bytes()).unwrap();
        assert_eq!(found.len(), 3);
        let illinois = &found[1];
        assert_eq!((illinois.name.as_str(), illinois.region.as_str(), illinois.country.as_str(), illinois.country_code.as_str()), ("Springfield", "Illinois", "United States", "US"));
        assert!(illinois.place() == Place { name: "Springfield".into(), country: "US".into(), latitude: 39.80172, longitude: -89.64371 });
        // Nothing found is no list at all, and one that isn't a place is passed over.
        assert!(read_search(b"{\"generationtime_ms\":0.2}").unwrap().is_empty());
        assert_eq!(read_search(b"{\"results\":[{\"name\":\"Nowhere\",\"latitude\":100,\"longitude\":0},{\"name\":\"Null Island\",\"latitude\":0,\"longitude\":0}]}").unwrap().len(), 1);
        assert!(read_search(b"<html>").is_err());
        assert_eq!(tidy("a\u{0}b  \n c", 100), "a b c");
        assert_eq!(tidy("abcdef", 4), "abc…");
    }
}
