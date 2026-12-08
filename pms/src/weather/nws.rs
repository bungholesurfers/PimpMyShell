//! The US weather service, the National Weather Service (api.weather.gov), for a place in the US or its territories: the watches,
//! warnings and advisories in effect there, and its text forecast ("Tonight: Mostly clear, with a low around 28."). Open data,
//! free to use for any purpose; it asks only that every program say what it is, which PimpMyShell's User-Agent does (`fetch::agent`).
//!
//! The text forecast is two requests: where the place is on the service's grid (`/points`), which says where its forecast is, and
//! then that. Where it is is kept for the run, and asked again daily, as the service says it can change.
//!
//! What it answers is read here, in the daemon, as Open-Meteo's is (openmeteo.rs says why): JSON, capped, into types that take only
//! what's used, every string tidied and cut short, and a forecast's address taken only if it's the service's own.

use serde::Deserialize;

use super::place::Place;
use super::{Alert, Period, Units};

pub const API: &str = "https://api.weather.gov";
/// The most each answer may be. A forecast is about 15 KB; alerts can be long, and many, in a bad storm.
pub const POINTS_MOST: usize = 128 << 10;
pub const TEXT_MOST: usize = 512 << 10;
pub const ALERTS_MOST: usize = 2 << 20;
/// The most alerts and periods kept: a week of the forecast is 14 periods.
const MOST_ALERTS: usize = 8;
const MOST_PERIODS: usize = 14;

/// Whether the service has anything for `country` (ISO 3166): the US, and its territories, which have codes of their own.
pub fn covers(country: &str) -> bool {
    matches!(country, "US" | "PR" | "VI" | "GU" | "AS" | "MP" | "UM")
}

/// The place's coordinates as the service takes them: four places at most (it sends anything finer somewhere else), with no
/// zeros at the end.
fn point(place: &Place) -> String {
    let one = |v: f64| {
        let s = format!("{v:.4}");
        let s = s.trim_end_matches('0').trim_end_matches('.');
        if s == "-0" { "0".to_string() } else { s.to_string() }
    };
    format!("{},{}", one(place.latitude), one(place.longitude))
}

/// Where the place is on the service's grid.
pub fn points_url(place: &Place) -> String {
    format!("{API}/points/{}", point(place))
}

/// What's in effect at the place.
pub fn alerts_url(place: &Place) -> String {
    format!("{API}/alerts/active?point={}", point(place))
}

/// The text forecast at `forecast` (as `read_points` gave it), in `units`: the service's own words, which say °F and mph unless
/// they're asked for metric.
pub fn text_url(forecast: &str, units: Units) -> String {
    match units {
        Units::Imperial => forecast.to_string(),
        Units::Metric => format!("{forecast}?units=si"),
    }
}

/// A string from the service, as it's shown: a line, no longer than `most`.
fn tidy(text: &str, most: usize) -> String {
    super::openmeteo::tidy(text, most)
}

#[derive(Deserialize)]
struct Points {
    properties: PointsProperties,
}

#[derive(Deserialize)]
struct PointsProperties {
    forecast: Option<String>,
}

/// Where the place's text forecast is, from the answer to `points_url`: only an address of the service's own grid's.
pub fn read_points(body: &[u8]) -> Result<String, String> {
    if body.len() > POINTS_MOST {
        return Err("an answer bigger than it should be".into());
    }
    let points: Points = serde_json::from_slice(body).map_err(|e| format!("the weather service's point: {e}"))?;
    let forecast = points.properties.forecast.ok_or("the weather service has no forecast for the place")?;
    let path = forecast.strip_prefix(API).unwrap_or_default();
    let fine = |c: char| c.is_ascii_alphanumeric() || matches!(c, '/' | ',' | '-' | '_');
    if !path.starts_with("/gridpoints/") || !path.ends_with("/forecast") || path.len() > 80 || !path.chars().all(fine) {
        return Err("the weather service's point says its forecast is somewhere else".into());
    }
    Ok(forecast)
}

#[derive(Deserialize)]
struct Forecast {
    properties: ForecastProperties,
}

#[derive(Deserialize)]
struct ForecastProperties {
    periods: Vec<serde_json::Value>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawPeriod {
    name: String,
    #[serde(default)]
    detailed_forecast: String,
    #[serde(default)]
    short_forecast: String,
}

/// The text forecast's periods, as many as `MOST_PERIODS`: each one's name and what it says. One that can't be read is passed over.
pub fn read_text(body: &[u8]) -> Result<Vec<Period>, String> {
    if body.len() > TEXT_MOST {
        return Err("an answer bigger than it should be".into());
    }
    let forecast: Forecast = serde_json::from_slice(body).map_err(|e| format!("the weather service's forecast: {e}"))?;
    let periods: Vec<Period> = forecast
        .properties
        .periods
        .into_iter()
        .take(MOST_PERIODS)
        .filter_map(|p| serde_json::from_value::<RawPeriod>(p).ok())
        .map(|p| Period { name: tidy(&p.name, 40), text: tidy(if p.detailed_forecast.trim().is_empty() { &p.short_forecast } else { &p.detailed_forecast }, 600) })
        .filter(|p| !p.name.is_empty() && !p.text.is_empty())
        .collect();
    if periods.is_empty() {
        return Err("the weather service's forecast has nothing in it".into());
    }
    Ok(periods)
}

#[derive(Deserialize)]
struct Alerts {
    features: Vec<serde_json::Value>,
}

#[derive(Deserialize)]
struct Feature {
    properties: RawAlert,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawAlert {
    event: String,
    #[serde(default)]
    headline: Option<String>,
    #[serde(default)]
    severity: Option<String>,
    #[serde(default)]
    status: Option<String>,
    #[serde(default)]
    message_type: Option<String>,
    #[serde(default)]
    ends: Option<String>,
    #[serde(default)]
    expires: Option<String>,
}

/// The severities, as the service has them, worst first.
const SEVERITIES: [&str; 5] = ["Extreme", "Severe", "Moderate", "Minor", "Unknown"];

/// The alerts in effect at the place as of `now` (seconds since 1970), worst first, as many as `MOST_ALERTS`: real ones only (not
/// a test or an exercise), not one that's been called off, and not one that's over.
pub fn read_alerts(body: &[u8], now: i64) -> Result<Vec<Alert>, String> {
    if body.len() > ALERTS_MOST {
        return Err("an answer bigger than it should be".into());
    }
    let alerts: Alerts = serde_json::from_slice(body).map_err(|e| format!("the weather service's alerts: {e}"))?;
    let mut kept: Vec<Alert> = alerts
        .features
        .into_iter()
        .filter_map(|f| serde_json::from_value::<Feature>(f).ok())
        .map(|f| f.properties)
        .filter(|a| a.status.as_deref() == Some("Actual") && a.message_type.as_deref() != Some("Cancel"))
        .filter_map(|a| {
            let ends = a.ends.as_deref().or(a.expires.as_deref()).and_then(seconds);
            if ends.is_some_and(|e| e <= now) {
                return None;
            }
            let event = tidy(&a.event, 60);
            let severity = a.severity.as_deref().map(str::trim).filter(|s| SEVERITIES.contains(s)).unwrap_or("Unknown").to_string();
            let headline = tidy(a.headline.as_deref().unwrap_or(&a.event), 200);
            (!event.is_empty()).then_some(Alert { event, headline, severity, ends })
        })
        .collect();
    kept.sort_by_key(|a| SEVERITIES.iter().position(|s| *s == a.severity));
    kept.dedup_by(|a, b| a.event == b.event && a.headline == b.headline);
    kept.truncate(MOST_ALERTS);
    Ok(kept)
}

/// The days from 1970-01-01 to `y`-`m`-`d` (proleptic Gregorian).
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// A time as the service writes it, `2026-11-29T18:00:00-06:00` (or with `Z`, or a fraction of a second), as seconds since 1970.
pub fn seconds(text: &str) -> Option<i64> {
    let t = text.trim();
    let b = t.as_bytes();
    if b.len() < 20 || b[4] != b'-' || b[7] != b'-' || b[10] != b'T' || b[13] != b':' || b[16] != b':' {
        return None;
    }
    let num = |r: std::ops::Range<usize>| t.get(r).filter(|s| s.bytes().all(|c| c.is_ascii_digit())).and_then(|s| s.parse::<i64>().ok());
    let (y, mo, d, h, mi, s) = (num(0..4)?, num(5..7)?, num(8..10)?, num(11..13)?, num(14..16)?, num(17..19)?);
    if !(1..=12).contains(&mo) || !(1..=31).contains(&d) || h > 23 || mi > 59 || s > 60 {
        return None;
    }
    // A fraction of a second, if there's one, then where it is.
    let mut rest = &t[19..];
    if let Some(after) = rest.strip_prefix('.') {
        rest = after.trim_start_matches(|c: char| c.is_ascii_digit());
    }
    let offset = match rest {
        "Z" => 0,
        zone if zone.len() == 6 && (zone.starts_with('+') || zone.starts_with('-')) && &zone[3..4] == ":" => {
            let (oh, om) = (zone[1..3].parse::<i64>().ok()?, zone[4..6].parse::<i64>().ok()?);
            if oh > 14 || om > 59 {
                return None;
            }
            let o = oh * 3600 + om * 60;
            if zone.starts_with('-') { -o } else { o }
        }
        _ => return None,
    };
    Some(days_from_civil(y, mo, d) * 86_400 + h * 3600 + mi * 60 + s - offset)
}

#[cfg(test)]
mod tests {
    use super::*;

    const POINTS: &str = include_str!("samples/nws-points.json");
    const TEXT: &str = include_str!("samples/nws-forecast.json");
    const ALERTS: &str = include_str!("samples/nws-alerts.json");

    fn linn() -> Place {
        // The service's own example point, in Kansas.
        Place { name: "Linn".into(), country: "US".into(), latitude: 39.7456, longitude: -97.0892 }
    }

    #[test]
    fn a_point_is_four_places_at_most() {
        assert_eq!(points_url(&linn()), "https://api.weather.gov/points/39.7456,-97.0892");
        let rounder = Place { latitude: 39.80172, longitude: -89.6, ..linn() };
        assert_eq!(alerts_url(&rounder), "https://api.weather.gov/alerts/active?point=39.8017,-89.6");
        assert_eq!(point(&Place { latitude: -0.00001, longitude: 10.0, ..linn() }), "0,10");
        assert!(covers("US") && covers("PR") && !covers("CA") && !covers(""));
    }

    #[test]
    fn the_forecast_is_where_the_point_says_and_only_there() {
        let forecast = read_points(POINTS.as_bytes()).unwrap();
        assert_eq!(forecast, "https://api.weather.gov/gridpoints/TOP/32,81/forecast");
        assert_eq!(text_url(&forecast, Units::Metric), "https://api.weather.gov/gridpoints/TOP/32,81/forecast?units=si");
        let elsewhere = POINTS.replace("https://api.weather.gov/gridpoints/TOP/32,81/forecast\"", "https://example.com/gridpoints/TOP/32,81/forecast\"");
        assert!(read_points(elsewhere.as_bytes()).is_err());
        let sneaky = POINTS.replace("https://api.weather.gov/gridpoints/TOP/32,81/forecast\"", "https://api.weather.gov/gridpoints/../../x?y=1/forecast\"");
        assert!(read_points(sneaky.as_bytes()).is_err());
        assert!(read_points(b"{\"title\":\"Data Unavailable For Requested Point\",\"status\":404}").is_err());
    }

    #[test]
    fn the_text_forecast_is_its_periods_in_its_own_words() {
        let periods = read_text(TEXT.as_bytes()).unwrap();
        assert_eq!(periods.len(), 14);
        assert_eq!(periods[0].name, "Tonight");
        assert_eq!(periods[0].text, "Mostly clear, with a low around 28. South wind 5 to 10 mph.");
        assert_eq!(periods[1].name, "Monday");
        assert!(read_text(b"{\"properties\":{\"periods\":[]}}").is_err());
    }

    #[test]
    fn only_alerts_that_are_real_and_still_on_are_kept_worst_first() {
        let now = seconds("2026-11-29T21:30:00Z").unwrap();
        let alerts = read_alerts(ALERTS.as_bytes(), now).unwrap();
        // Of four: one's a test, one's over, and the warning comes before the advisory.
        assert_eq!(alerts.iter().map(|a| a.event.as_str()).collect::<Vec<_>>(), ["Winter Storm Warning", "Wind Advisory"]);
        assert_eq!(alerts[0].severity, "Severe");
        assert_eq!(alerts[1].ends, seconds("2026-11-30T18:00:00-06:00"));
        assert!(alerts[1].headline.starts_with("Wind Advisory issued November 29"));
        assert!(read_alerts(b"{\"features\":[]}", now).unwrap().is_empty());
        assert!(read_alerts(b"[]", now).is_err());
    }

    #[test]
    fn times_are_read_as_the_service_writes_them() {
        assert_eq!(seconds("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(seconds("2026-11-30T06:00:00-06:00"), Some(1_796_040_000));
        assert_eq!(seconds("2026-11-30T12:00:00+00:00"), Some(1_796_040_000));
        assert_eq!(seconds("2026-11-30T17:30:00.25+05:30"), Some(1_796_040_000));
        assert_eq!(seconds("2024-02-29T00:00:00Z"), Some(1_709_164_800), "a leap day");
        for bad in ["", "2026-11-30", "2026-13-01T00:00:00Z", "2026-11-30T06:00:00", "2026-11-30T06:00:00+6:00", "yyyy-11-30T06:00:00Z"] {
            assert_eq!(seconds(bad), None, "{bad}");
        }
    }
}
