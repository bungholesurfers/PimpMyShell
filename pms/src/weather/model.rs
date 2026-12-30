//! What THC knows about the weather where you are, as it's drawn: the values already in the units the settings give (`Units`),
//! so whatever draws them only formats. The fetching side (Open-Meteo for the conditions and the forecasts, the US weather
//! service for alerts and its text forecast) fills it; the drawing side (pimpcast.rs on the sets, the tooltip's feed) reads it.
//!
//! This is the two sides' contract: change it only by adding to it.

/// Degrees, speeds and lengths as the settings have them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Units {
    /// °F, mph, inches of mercury, miles, inches of rain.
    #[default]
    Imperial,
    /// °C, km/h, hPa, kilometres, millimetres of rain.
    Metric,
}

/// The sky, as THC draws it: the WMO weather codes Open-Meteo gives, folded into what a forecast's icons can tell apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Sky {
    #[default]
    Clear,
    MostlyClear,
    PartlyCloudy,
    Cloudy,
    Fog,
    Drizzle,
    Rain,
    HeavyRain,
    FreezingRain,
    Showers,
    Snow,
    HeavySnow,
    SnowShowers,
    Sleet,
    Thunder,
    ThunderHail,
}

/// Right now.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Current {
    pub temp: i32,
    pub feels: i32,
    pub sky: Sky,
    /// Day or night where you are (the sun's up), for the sun or the moon.
    pub day: bool,
    pub humidity: u8,
    pub dew_point: i32,
    pub wind_speed: u32,
    pub wind_gust: u32,
    /// Where the wind comes from, in degrees: 0 north, 90 east.
    pub wind_from: u16,
    /// Pressure at sea level: inches of mercury (e.g. 29.92) or hPa (1013), and whether it's rising, falling or steady.
    pub pressure: f32,
    pub pressure_trend: i8,
    /// Miles or kilometres.
    pub visibility: f32,
    pub uv_index: f32,
    /// Cloud cover, percent.
    pub clouds: u8,
}

/// One hour of the forecast.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Hour {
    /// The hour's start, seconds since 1970.
    pub at: i64,
    pub temp: i32,
    pub sky: Sky,
    pub day: bool,
    /// Chance of rain or snow, percent.
    pub precip_chance: u8,
    pub wind_speed: u32,
}

/// One day of the forecast.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Day {
    /// Local midnight starting the day, seconds since 1970.
    pub at: i64,
    pub high: i32,
    pub low: i32,
    pub sky: Sky,
    pub precip_chance: u8,
    /// Inches or millimetres expected.
    pub precip_amount: f32,
    pub wind_max: u32,
    pub uv_max: f32,
    /// Sunrise and sunset, seconds since 1970 (None in a polar day or night).
    pub sunrise: Option<i64>,
    pub sunset: Option<i64>,
}

/// A watch, warning or advisory from the US weather service.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Alert {
    /// "Winter Storm Warning", as the service names it.
    pub event: String,
    /// Its one-line headline.
    pub headline: String,
    /// "Extreme", "Severe", "Moderate", "Minor" or "Unknown", as the service says.
    pub severity: String,
    /// When it ends, seconds since 1970, if it says.
    pub ends: Option<i64>,
}

/// A period of the US weather service's text forecast: "Tonight", "Monday", and what it says about it.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Period {
    pub name: String,
    pub text: String,
}

/// Everything THC has for one place.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Weather {
    /// The place as it's shown: "Springfield". Never logged.
    pub place: String,
    /// When it was fetched, seconds since 1970.
    pub fetched: i64,
    pub units: Units,
    pub current: Option<Current>,
    /// From the current hour on, 48 at most.
    pub hourly: Vec<Hour>,
    /// From today on, 7 at most.
    pub daily: Vec<Day>,
    /// Only in the US, and only where the service has any; empty otherwise.
    pub alerts: Vec<Alert>,
    /// Only in the US; empty otherwise.
    pub text: Vec<Period>,
    /// The place's own offset from UTC, in seconds, as the forecast has it (-28800 for a place eight hours behind): for saying its
    /// hours and days as they are there, which needn't be where the PC is. 0 until a forecast's said.
    pub utc_offset: i32,
    /// The space station's next pass over the place worth going out for, if there's one in the next day or so (iss/passes.rs), and
    /// when that was said: kept with the weather, so that the set and its feed say the same of it at the same moment.
    pub over: Option<(crate::iss::passes::Pass, i64)>,
}

impl Weather {
    /// A believable day, for tests and pictures: the same every time.
    pub fn fixture() -> Weather {
        const NOON: i64 = 1_764_446_400; // 2025-11-29 20:00 UTC, noon eight hours behind.
        Weather {
            place: "Springfield".into(),
            fetched: NOON,
            units: Units::Imperial,
            current: Some(Current {
                temp: 58,
                feels: 55,
                sky: Sky::PartlyCloudy,
                day: true,
                humidity: 64,
                dew_point: 46,
                wind_speed: 9,
                wind_gust: 17,
                wind_from: 225,
                pressure: 30.02,
                pressure_trend: -1,
                visibility: 10.0,
                uv_index: 3.0,
                clouds: 40,
            }),
            hourly: (0..48)
                .map(|h| Hour {
                    at: NOON + h * 3600,
                    temp: 58 - ((h % 24) - 2).abs() as i32 / 2,
                    sky: [Sky::PartlyCloudy, Sky::Cloudy, Sky::Showers, Sky::Rain][(h as usize / 6) % 4],
                    day: (h % 24) < 5 || (h % 24) > 18,
                    precip_chance: [10, 20, 60, 80][(h as usize / 6) % 4],
                    wind_speed: 8 + (h % 5) as u32,
                })
                .collect(),
            daily: (0..7)
                .map(|d| Day {
                    at: NOON - 12 * 3600 + d * 86_400,
                    high: [61, 57, 52, 55, 63, 66, 60][d as usize],
                    low: [47, 45, 41, 40, 46, 50, 48][d as usize],
                    sky: [Sky::PartlyCloudy, Sky::Rain, Sky::Thunder, Sky::Showers, Sky::MostlyClear, Sky::Clear, Sky::Cloudy][d as usize],
                    precip_chance: [20, 80, 90, 40, 10, 0, 30][d as usize],
                    precip_amount: [0.0, 0.6, 1.1, 0.2, 0.0, 0.0, 0.05][d as usize],
                    wind_max: [12, 22, 30, 15, 8, 6, 10][d as usize],
                    uv_max: [3.0, 1.0, 1.0, 2.0, 4.0, 5.0, 3.0][d as usize],
                    sunrise: Some(NOON - 12 * 3600 + d * 86_400 + 6 * 3600 + 58 * 60),
                    sunset: Some(NOON - 12 * 3600 + d * 86_400 + 16 * 3600 + 51 * 60),
                })
                .collect(),
            alerts: vec![Alert { event: "Wind Advisory".into(), headline: "Wind Advisory until 10 PM PST Sunday".into(), severity: "Moderate".into(), ends: Some(NOON + 34 * 3600) }],
            text: vec![
                Period { name: "This Afternoon".into(), text: "Partly sunny, with a high near 58. Southwest wind 5 to 10 mph.".into() },
                Period { name: "Tonight".into(), text: "Showers likely after midnight. Low around 47. Chance of precipitation is 60%.".into() },
            ],
            utc_offset: -8 * 3600,
            over: Some((crate::iss::passes::Pass { begins: NOON + 7 * 3600 + 42 * 60, highest: NOON + 7 * 3600 + 44 * 60 + 40, ends: NOON + 7 * 3600 + 47 * 60, from: 293.0, facing: 20.0, to: 98.0, high: 71.0 }, NOON)),
        }
    }
}
