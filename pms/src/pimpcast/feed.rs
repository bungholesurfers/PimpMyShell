//! THC's feed, in the Media Pimper's card (crate::feed): the PimpCast box's own screen, 640 by 480 and 4:3 as a PC-based box like
//! the first IntelliStar drew it, which crate::feed sends as NTSC and a tuner card captures, as the card's media player plays it
//! (the TAP's pimper.rs). Where the set has room for a strip, a panel and a crawl, this has the whole programme
//! of the local-weather channels of the 2000s, in THC's own colors, letters (sans.rs) and icons (icons.rs):
//!
//! - down the left, the channel's plate, the date and the clock; what it's like now, where you are; and a little radar loop, with
//!   the cable company's name under it;
//! - the main panel, going round its panes: what it's like now in full, the local forecast in words, the week ahead, the next
//!   hours, the radar, the almanac, around the hood, and the weather service's bulletins when there are any, which also turn
//!   the crawl their color; under it, the panes there are, the one on now lit;
//! - along the bottom, the crawl (the cable company's ads, the hood's news and THC's own, shuffled each pass, each coming in as it
//!   does on the set: crawl.rs), and the line of conditions that changes every few
//!   seconds, with what the music would be if there were any.
//!
//! Laid out as broadcast graphics were (safe.rs): every word inside the title safe area, every box inside it too, and only the
//! sky and the bars' colors out to the edges of the frame.
//!
//! The weather's the real thing once the settings have a place (`weather::latest`), and THC's own made-up forecast until then, as
//! the set's is. The radar isn't: there's none to be had, so it's drawn from the hourly chances of rain, and says so.
//!
//! And it's the same box as the set's, in step with it: it shows whatever the set's box is doing (`Phase`), as it does it. Its
//! programme runs on the box's own clock (how long the forecast's been on), so the panes start over when the box comes back up,
//! and are where they'd be whenever the tooltip's opened; the plate says THC while the set's strip does, and the channel's name
//! goes by in it while it goes by on the set. While the box boots, crashes and comes back, the feed shows that, drawn for its own
//! size: the logo as shapes (logo.rs), the PC's screens in VGA's letters (console.rs), its X in X's (bigdesk.rs).
//!
//! It costs only what moves. The panes hold still between their changes; what moves each frame (the crawl, a change of pane, the
//! radar's loop, the clock once a second, the plate's name) is drawn where it is and nowhere else, and only those parts are sent
//! to the GPU (`dirty`). Nothing's drawn unless the tooltip's open: the set makes one of these when it is, and lets it go when it
//! isn't.

use std::collections::HashMap;
use std::sync::Arc;

use windows::Win32::Foundation::SYSTEMTIME;

use crate::lang::thc as t;
use crate::weather::{Alert, Current, Day, Hour, Period, Sky, Units, Weather};

use super::bigdesk;
use super::console::{self, Screen};
use super::icons::{self, Icon};
use super::logo::{self, Logo};
use super::pic::{Pic, Rect, Rgb, mix};
use super::safe;
use super::sans::{Face, Paint};
use super::crawl::Crawl;
use super::{Phase, Strip, hash, hash2};
use crate::feed::fonts::{Cast, Cut, NORMAL};

use crate::feed::{SCREEN_H as FEED_H, SCREEN_W as FEED_W};

const FULL: Rect = Rect::new(0, 0, FEED_W, FEED_H);

/// Where the words go, and where the boxes go: everything below is inside the first, but the bars and the sky behind them.
const SAFE: Rect = safe::title(FEED_W, FEED_H);

// Where everything is: down the left of the title safe area, a column `SIDE` wide; the panel in the rest of it, `GAP` across.
const SIDE: usize = 144;
const GAP: usize = 8;
/// The plate: its bar runs in from the left edge; its star and words are inside `SAFE`; the window its words change in.
const PLATE: Rect = Rect::new(SAFE.x, 48, SIDE, 44);
const PLATE_WORDS: Rect = Rect::new(SAFE.x + 42, 50, SIDE - 44, 40);
const CLOCK: Rect = Rect::new(SAFE.x, 96, SIDE, 34);
const NOW: Rect = Rect::new(SAFE.x, 134, SIDE, 136);
const MINI: Rect = Rect::new(SAFE.x, 276, SIDE, 62);
/// The little radar's map, inside `MINI`.
const MINI_MAP: Rect = Rect::new(SAFE.x + 2, 278, SIDE - 4, 42);
/// The cable company's logo's box (cable.rs), and the list of panes beside it, level with it.
const TAG: Rect = super::cable::BOX;
const PANEL: Rect = Rect::new(SAFE.x + SIDE + GAP, 48, SAFE.w - SIDE - GAP, 290);
const RUNDOWN: Rect = Rect::new(PANEL.x, TAG.y, PANEL.w, TAG.h);
/// The crawl's bar, edge to edge; its words go by in `SAFE`'s width of it.
const CRAWL: Rect = Rect::new(0, 364, FEED_W, 24);
const CRAWL_WORDS: Rect = Rect::new(SAFE.x, 364, SAFE.w, 24);
/// The lower display line's bar, to the bottom of the frame; the line of conditions in it, and the music's.
const LDL: Rect = Rect::new(0, 392, FEED_W, FEED_H - 392);
const LINE: Rect = Rect::new(SAFE.x, 396, SAFE.w, 17);
const MUSIC: Rect = Rect::new(SAFE.x, 415, SAFE.w, 15);
/// A pane's own picture, the panel's size: its tab, and its body under it; and where in it the radar's map is.
const PW: usize = PANEL.w;
const PH: usize = PANEL.h;
const BODY_Y: i32 = 30;
const MAP: Rect = Rect::new(12, 38, PW - 24, 204);

// The letters, by what they're for: Frutiger's, as the weather channels of the 2000s set their words, in Segoe UI (Windows' own,
// in the Frutiger manner: crate::feed::fonts), its bold for the titles, the headings and the figures, its black for the
// temperatures and the plate, and its semibold for the words; Tahoma's or Arial's where it isn't installed, and THC's own round
// letters (sans.rs) last. How tall a capital is, and how thick a stroke of the round letters.
static BOLD: Cast = Cast { role: "THC's headings", cuts: &[Cut::new("Segoe UI", 700, NORMAL), Cut::new("Tahoma", 700, NORMAL), Cut::new("Arial", 700, NORMAL)], track: 0.01 };
static WORDS: Cast = Cast { role: "THC's words", cuts: &[Cut::new("Segoe UI", 600, NORMAL), Cut::new("Tahoma", 700, NORMAL), Cut::new("Arial", 700, NORMAL)], track: 0.02 };
static BLACK: Cast = Cast { role: "THC's temperatures", cuts: &[Cut::new("Segoe UI", 900, NORMAL), Cut::new("Segoe UI", 700, NORMAL), Cut::new("Arial", 900, NORMAL)], track: 0.0 };
const TITLE: Face = Face::new(16.0, 3.0).cast(&BOLD);
const HEADING: Face = Face::new(14.0, 2.5).cast(&BOLD);
const TEXT: Face = Face::new(12.0, 1.75).cast(&WORDS);
const TEXT_BOLD: Face = Face::new(12.0, 2.5).cast(&BOLD);
const SMALL_BOLD: Face = Face::new(11.0, 2.2).cast(&BOLD);
const LABEL_TEXT: Face = Face::new(10.0, 1.6).cast(&WORDS);
const TINY: Face = Face::new(8.0, 1.35).cast(&BOLD);
const FIGURE: Face = Face::new(16.0, 3.0).cast(&BOLD);
const BIG: Face = Face::new(40.0, 6.2).cast(&BLACK);
const HUGE: Face = Face::new(46.0, 7.0).cast(&BLACK);
const PLATE_FACE: Face = Face::new(28.0, 5.4).cast(&BLACK);
const NAME_FACE: Face = Face::new(17.0, 3.0).cast(&BOLD);

const SKY_TOP: Rgb = [24, 52, 132];
const SKY_BOTTOM: Rgb = [96, 140, 212];
const NAVY_TOP: Rgb = [20, 40, 132];
const NAVY_BOTTOM: Rgb = [6, 14, 70];
const EDGE_LIGHT: Rgb = [110, 146, 230];
const EDGE_DARK: Rgb = [2, 6, 34];
const YELLOW: Rgb = [232, 216, 112];
const YELLOW_LIGHT: Rgb = [252, 244, 180];
const YELLOW_DARK: Rgb = [176, 150, 52];
const INK: Rgb = [16, 16, 24];
const WHITE: Rgb = [255, 255, 255];
const LABEL: Rgb = [168, 200, 255];
const AMBER: Rgb = [255, 204, 0];
const SHADOW: Rgb = [2, 6, 28];
const PALE_TOP: Rgb = [232, 240, 252];
const PALE_BOTTOM: Rgb = [140, 176, 228];
const CRAWL_BAR: Rgb = [20, 20, 28];
const LDL_TOP: Rgb = [24, 44, 128];
const LDL_BOTTOM: Rgb = [6, 10, 40];
const RAIN_BLUE: Rgb = [110, 186, 255];
const NAVY_TEXT: Rgb = [8, 16, 96];
const LOGO_BLUE: Rgb = [16, 80, 160];
const STRIKE: Rgb = [240, 64, 56];
const SUB_TOP: Rgb = [34, 60, 164];
const SUB_BOTTOM: Rgb = [16, 32, 112];
const RULE: Rgb = [44, 70, 168];
const RED: Rgb = [200, 24, 24];
const ORANGE: Rgb = [232, 120, 0];
const WATCH_YELLOW: Rgb = [240, 208, 40];

/// How long going from one pane to the next takes, in ms; how long a step of the line of conditions' roll is (and of the crawl on
/// the set's own picture, two pixels a step), how long a line of conditions stays and takes to change, and how long a tune is "on".
const TRANSITION: i64 = 700;
const CRAWL_STEP: i64 = 33;
const LINE_HOLDS: i64 = 4000;
const LINE_ROLL: i64 = 240;
const TUNE: i64 = 40_000;
/// The radar's loop: how many frames, how long each, and how long the last one's held; and the little one's.
const RADAR_FRAMES: usize = 8;
const RADAR_STEP: i64 = 250;
const RADAR_REST: i64 = 750;
const MINI_STEP: i64 = 500;

/// The panes the panel goes round.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Pane {
    Now,
    /// A page of the forecast in words: two periods a page.
    Local(usize),
    Week,
    Hourly,
    Radar,
    Almanac,
    /// The space station going over, if it's to.
    Over,
    Hood,
    /// One of the weather service's bulletins.
    Bulletin(usize),
}

impl Pane {
    fn holds(self) -> i64 {
        match self {
            Pane::Now | Pane::Week | Pane::Hourly | Pane::Over | Pane::Bulletin(_) => 10_000,
            Pane::Radar => 12_000,
            Pane::Local(_) | Pane::Almanac | Pane::Hood => 9_000,
        }
    }

    /// What the list under the panel calls it.
    fn short(self) -> t::Id {
        match self {
            Pane::Now => t::RUN_NOW,
            Pane::Local(_) => t::RUN_LOCAL,
            Pane::Week => t::RUN_WEEK,
            Pane::Hourly => t::RUN_HOURLY,
            Pane::Radar => t::RUN_RADAR,
            Pane::Almanac => t::RUN_ALMANAC,
            Pane::Over => t::RUN_OVER,
            Pane::Hood => t::RUN_HOOD,
            Pane::Bulletin(_) => t::RUN_ALERT,
        }
    }

    /// Its title, on its tab.
    fn title(self) -> t::Id {
        match self {
            Pane::Now => t::NOW_TITLE,
            Pane::Local(_) => t::LOCAL_TITLE,
            Pane::Week => t::WEEK_TITLE,
            Pane::Hourly => t::HOURLY_TITLE,
            Pane::Radar => t::RADAR_TITLE,
            Pane::Almanac => t::ALMANAC_TITLE,
            Pane::Over => t::OVER_TITLE,
            Pane::Hood => t::HOOD_TITLE,
            Pane::Bulletin(_) => t::BULLETIN_TITLE,
        }
    }
}

/// The panes, in the order they come round, for `w`: those it has what for, the bulletins first and again after the radar.
fn panes(w: &Weather, pages: usize) -> Vec<Pane> {
    let mut out = Vec::new();
    let alerts = w.alerts.len().min(3);
    if alerts > 0 {
        out.push(Pane::Bulletin(0));
    }
    out.push(Pane::Now);
    out.extend((0..pages).map(Pane::Local));
    if w.daily.len() >= 2 {
        out.push(Pane::Week);
    }
    if !w.hourly.is_empty() {
        out.push(Pane::Hourly);
        out.push(Pane::Radar);
    }
    if alerts > 0 {
        out.push(Pane::Bulletin(1 % alerts));
    }
    if w.over.is_some() {
        out.push(Pane::Over);
    }
    if !w.daily.is_empty() {
        out.push(Pane::Almanac);
        out.push(Pane::Hood);
    }
    out
}

/// What the screen's doing, as far as what's drawn goes: the programme, or the box being something else (booting, crashing),
/// and what of that's on it.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Mode {
    Programme,
    Other(Scene, u64),
}

/// Which of the box's other screens it's showing, as far as what's drawn goes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Scene {
    Boot,
    Glitch,
    Dark,
    Console,
    BareX,
    Desk,
    Blue,
    Roll,
}

impl Scene {
    /// The screen for `phase`: None for the programme.
    pub(super) fn of(phase: Phase) -> Option<Scene> {
        Some(match phase {
            Phase::Forecast(_) => return None,
            Phase::Boot(_) => Scene::Boot,
            Phase::Glitch(_) => Scene::Glitch,
            Phase::Dark(_) => Scene::Dark,
            Phase::Post(_) | Phase::Unix(_) => Scene::Console,
            Phase::X(ms) if ms < super::xdesk::BARE => Scene::BareX,
            Phase::X(_) => Scene::Desk,
            Phase::Blue(_) => Scene::Blue,
            Phase::Roll(_) => Scene::Roll,
        })
    }
}

/// The made-up forecast's place in time: it's always 69 and raining, from whenever it was made.
fn made_up(now: i64) -> Weather {
    let off = pc_offset(now);
    let hour = now / 3600 * 3600;
    let midnight = now - (now + i64::from(off)).rem_euclid(86_400);
    let rainy = [Sky::Rain, Sky::Showers, Sky::HeavyRain, Sky::Rain, Sky::Drizzle, Sky::Thunder, Sky::Rain];
    let periods = [(t::FAKE_1_NAME, t::FAKE_1), (t::FAKE_2_NAME, t::FAKE_2), (t::FAKE_3_NAME, t::FAKE_3), (t::FAKE_4_NAME, t::FAKE_4)];
    Weather {
        place: t::HOOD.t().to_string(),
        fetched: now,
        units: Units::Imperial,
        current: Some(Current {
            temp: 69,
            feels: 69,
            sky: Sky::Rain,
            day: (6..18).contains(&at_place(now, off).wHour),
            humidity: 69,
            dew_point: 69,
            wind_speed: 6,
            wind_gust: 9,
            wind_from: 225,
            pressure: 29.69,
            pressure_trend: -1,
            visibility: 6.9,
            uv_index: 0.0,
            clouds: 100,
        }),
        hourly: (0..48)
            .map(|h| {
                let at = hour + h * 3600;
                let lh = at_place(at, off).wHour;
                Hour { at, temp: 69, sky: rainy[(h as usize / 3) % rainy.len()], day: (6..18).contains(&lh), precip_chance: [69, 80, 90, 100, 95, 69][(h as usize / 2) % 6], wind_speed: 6 }
            })
            .collect(),
        daily: (0..7)
            .map(|d| {
                let at = midnight + d * 86_400;
                Day { at, high: 69, low: 69, sky: rainy[d as usize], precip_chance: 100, precip_amount: 6.9, wind_max: 9, uv_max: 0.0, sunrise: Some(at + 6 * 3600 + 9 * 60), sunset: Some(at + 18 * 3600 + 9 * 60) }
            })
            .collect(),
        alerts: Vec::new(),
        text: periods.iter().map(|(name, text)| Period { name: name.t().to_string(), text: text.t().to_string() }).collect(),
        utc_offset: off,
        over: None,
    }
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn FileTimeToSystemTime(file: *const windows::Win32::Foundation::FILETIME, system: *mut SYSTEMTIME) -> i32;
    fn SystemTimeToTzSpecificLocalTime(zone: *const std::ffi::c_void, utc: *const SYSTEMTIME, local: *mut SYSTEMTIME) -> i32;
}

/// `at` (seconds since 1970, UTC) as a date and a time of day.
fn utc(at: i64) -> SYSTEMTIME {
    let ticks = (at.max(0) as u64 + 11_644_473_600) * 10_000_000;
    let file = windows::Win32::Foundation::FILETIME { dwLowDateTime: ticks as u32, dwHighDateTime: (ticks >> 32) as u32 };
    let mut out = SYSTEMTIME::default();
    unsafe { FileTimeToSystemTime(&file, &mut out) };
    out
}

/// `at` where the weather's from, which is `off` seconds from UTC (`Weather::utc_offset`): its hours and days are said as they
/// are there, which needn't be where the PC is.
fn at_place(at: i64, off: i32) -> SYSTEMTIME {
    utc(at + i64::from(off))
}

/// The month and the day it was where the PC is at `at`.
pub(crate) fn day_here(at: i64) -> (u16, u16) {
    let day = utc(at + i64::from(pc_offset(at)));
    (day.wMonth, day.wDay)
}

/// How far the PC's clock is from UTC at `at`, in seconds: where THC's own forecast is, as it's wherever you are.
fn pc_offset(at: i64) -> i32 {
    let u = utc(at);
    let mut here = SYSTEMTIME::default();
    if unsafe { SystemTimeToTzSpecificLocalTime(std::ptr::null(), &u, &mut here) } == 0 {
        return 0;
    }
    let seconds = |s: &SYSTEMTIME| i64::from(s.wHour) * 3600 + i64::from(s.wMinute) * 60 + i64::from(s.wSecond);
    // The two dates differ by a day at most.
    let days = match (here.wYear, here.wMonth, here.wDay).cmp(&(u.wYear, u.wMonth, u.wDay)) {
        std::cmp::Ordering::Greater => 86_400,
        std::cmp::Ordering::Less => -86_400,
        std::cmp::Ordering::Equal => 0,
    };
    (seconds(&here) - seconds(&u) + days) as i32
}

fn word(list: t::Id, i: usize) -> String {
    list.t().split_whitespace().nth(i).unwrap_or("?").to_string()
}

/// A day's name, short ("SUN"), for `at`, where the weather is (`off`).
fn day_name(at: i64, off: i32) -> String {
    word(t::DAYS, at_place(at, off).wDayOfWeek as usize)
}

/// A time of day where the weather is (`off`): "3 PM" with miles and degrees F, "15:00" with kilometres; `minutes` says whether
/// it has its minutes.
fn time_of(at: i64, off: i32, units: Units, minutes: bool) -> String {
    let l = at_place(at, off);
    match units {
        Units::Metric => format!("{:02}:{:02}", l.wHour, l.wMinute),
        Units::Imperial => {
            let h = match l.wHour % 12 {
                0 => 12,
                h => h,
            };
            let half = if l.wHour < 12 { t::AM.t() } else { t::PM.t() };
            if minutes { format!("{h}:{:02} {half}", l.wMinute) } else { format!("{h} {half}") }
        }
    }
}

pub(super) fn sky_name(sky: Sky, day: bool) -> &'static str {
    match sky {
        Sky::Clear if day => t::SKY_SUNNY.t(),
        Sky::Clear => t::SKY_CLEAR.t(),
        Sky::MostlyClear if day => t::SKY_MOSTLY_SUNNY.t(),
        Sky::MostlyClear => t::SKY_MOSTLY_CLEAR.t(),
        Sky::PartlyCloudy => t::SKY_PARTLY_CLOUDY.t(),
        Sky::Cloudy => t::SKY_CLOUDY.t(),
        Sky::Fog => t::SKY_FOG.t(),
        Sky::Drizzle => t::SKY_DRIZZLE.t(),
        Sky::Rain => t::SKY_RAIN.t(),
        Sky::HeavyRain => t::SKY_HEAVY_RAIN.t(),
        Sky::FreezingRain => t::SKY_FREEZING_RAIN.t(),
        Sky::Showers => t::SKY_SHOWERS.t(),
        Sky::Snow => t::SKY_SNOW.t(),
        Sky::HeavySnow => t::SKY_HEAVY_SNOW.t(),
        Sky::SnowShowers => t::SKY_SNOW_SHOWERS.t(),
        Sky::Sleet => t::SKY_SLEET.t(),
        Sky::Thunder => t::SKY_THUNDER.t(),
        Sky::ThunderHail => t::SKY_THUNDER_HAIL.t(),
    }
}

fn snowy(sky: Sky) -> bool {
    matches!(sky, Sky::Snow | Sky::HeavySnow | Sky::SnowShowers | Sky::Sleet)
}

pub(super) fn deg(units: Units) -> &'static str {
    match units {
        Units::Imperial => "°F",
        Units::Metric => "°C",
    }
}

fn speed(units: Units, v: u32) -> String {
    format!("{v} {}", match units {
        Units::Imperial => t::MPH.t(),
        Units::Metric => t::KMH.t(),
    })
}

/// When the station goes over (`Weather::over`), as THC says it where that is: "TONIGHT 7:42 PM".
pub(super) fn over_when(w: &Weather, at: i64, said: i64) -> String {
    let day = |at: i64| (at + i64::from(w.utc_offset)).div_euclid(86_400);
    let hour = at_place(at, w.utc_offset).wHour;
    let when = match day(at) - day(said) {
        0 if hour >= 12 => t::TONIGHT.t().to_string(),
        0 => t::TODAY.t().to_string(),
        1 => t::TOMORROW.t().to_string(),
        _ => day_name(at, w.utc_offset),
    };
    format!("{when} {}", time_of(at, w.utc_offset, w.units, true))
}

/// Where the wind's from, as the compass says it.
pub(super) fn compass(from: u16) -> String {
    word(t::COMPASS, ((f32::from(from) / 22.5).round() as usize) % 16)
}

/// What the UV index means.
fn uv_word(uv: f32) -> &'static str {
    match uv {
        u if u < 3.0 => t::UV_LOW.t(),
        u if u < 6.0 => t::UV_MODERATE.t(),
        u if u < 8.0 => t::UV_HIGH.t(),
        u if u < 11.0 => t::UV_VERY_HIGH.t(),
        _ => t::UV_EXTREME.t(),
    }
}

/// THC's word on it, now.
fn verdict(w: &Weather, c: &Current) -> &'static str {
    let hot = match w.units {
        Units::Imperial => c.temp >= 88,
        Units::Metric => c.temp >= 31,
    };
    let cold = match w.units {
        Units::Imperial => c.temp <= 32,
        Units::Metric => c.temp <= 0,
    };
    match c.sky {
        Sky::Thunder | Sky::ThunderHail => t::VERDICT_STORM.t(),
        s if snowy(s) => t::VERDICT_SNOW.t(),
        Sky::Drizzle | Sky::Rain | Sky::HeavyRain | Sky::FreezingRain | Sky::Showers => t::VERDICT_RAIN.t(),
        _ if hot => t::VERDICT_HOT.t(),
        _ if cold => t::VERDICT_COLD.t(),
        Sky::Fog => t::VERDICT_FOG.t(),
        _ => t::VERDICT_NICE.t(),
    }
}

/// The color a bulletin's in, as the channels did it: red for a warning, yellow for a watch, orange for the rest.
fn alert_color(a: &Alert) -> Rgb {
    let e = a.event.to_ascii_lowercase();
    if e.contains("warning") || a.severity == "Extreme" {
        RED
    } else if e.contains("watch") {
        WATCH_YELLOW
    } else {
        ORANGE
    }
}

/// What reads on `bar`: dark letters on yellow, white on the rest.
fn text_on(bar: Rgb) -> Rgb {
    if bar == WATCH_YELLOW { INK } else { WHITE }
}

/// The forecast in words: the weather service's, where it has one, or made from the days and the hours.
fn periods(w: &Weather) -> Vec<(String, String)> {
    if !w.text.is_empty() {
        return w.text.iter().take(4).map(|p| (p.name.clone(), p.text.clone())).collect();
    }
    let mut out = Vec::new();
    if let Some(today) = w.daily.first() {
        let sky = sky_name(today.sky, true);
        out.push((t::TODAY.t().to_string(), t::SAYS_DAY.with(&[("sky", &sky), ("high", &today.high), ("pop", &today.precip_chance)])));
        // Tonight: the sky in the small hours, as the hours have it.
        let night = w.hourly.iter().find(|h| !h.day && h.at > w.fetched).map_or(today.sky, |h| h.sky);
        out.push((t::TONIGHT.t().to_string(), t::SAYS_NIGHT.with(&[("sky", &sky_name(night, false)), ("low", &today.low)])));
    }
    for d in w.daily.iter().skip(1).take(2) {
        let sky = sky_name(d.sky, true);
        out.push((day_name(d.at, w.utc_offset), t::SAYS_LATER.with(&[("sky", &sky), ("high", &d.high), ("low", &d.low), ("pop", &d.precip_chance)])));
    }
    out
}

/// The lines of conditions along the bottom, one at a time.
fn lines(w: &Weather) -> Vec<String> {
    let u = w.units;
    let mut out = Vec::new();
    if let Some(c) = &w.current {
        out.push(format!("{}: {}{} {}", w.place.to_uppercase(), c.temp, deg(u), sky_name(c.sky, c.day)));
        out.push(format!("{} {}{}   {} {}{}", t::FEELS.t(), c.feels, deg(u), t::DEW_POINT.t(), c.dew_point, deg(u)));
        out.push(format!("{} {}%   {} {}", t::HUMIDITY.t(), c.humidity, t::PRESSURE.t(), pressure(u, c)));
        let wind = if c.wind_speed == 0 { t::CALM.t().to_string() } else { format!("{} {}", compass(c.wind_from), speed(u, c.wind_speed)) };
        out.push(format!("{} {wind}   {} {}", t::WIND.t(), t::GUSTS.t(), speed(u, c.wind_gust)));
        out.push(format!("{} {}   {} {:.0} {}", t::VISIBILITY.t(), distance(u, c.visibility), t::UV.t(), c.uv_index, uv_word(c.uv_index)));
    }
    if let Some(d) = w.daily.first() {
        out.push(t::LINE_TODAY.with(&[("high", &d.high), ("low", &d.low), ("pop", &d.precip_chance)]));
    }
    if out.is_empty() {
        out.push(t::NO_DATA.t().to_string());
    }
    out
}

fn pressure(u: Units, c: &Current) -> String {
    let arrow = match c.pressure_trend {
        t if t > 0 => " ▲",
        t if t < 0 => " ▼",
        _ => "",
    };
    match u {
        Units::Imperial => format!("{:.2} {}{arrow}", c.pressure, t::INHG.t()),
        Units::Metric => format!("{:.0} {}{arrow}", c.pressure, t::HPA.t()),
    }
}

fn distance(u: Units, v: f32) -> String {
    match u {
        Units::Imperial => format!("{v:.0} {}", t::MI.t()),
        Units::Metric => format!("{v:.0} {}", t::KM.t()),
    }
}

fn amount(u: Units, v: f32) -> String {
    match u {
        Units::Imperial => format!("{v:.2} {}", t::IN.t()),
        Units::Metric => format!("{v:.0} {}", t::MM.t()),
    }
}

/// An item of the crawl (crawl.rs) on its bar, as wide as its slot goes by in: its words, and a dot in the middle of the gap after.
fn crawl_item(crawl: &Crawl, i: usize, bar: Rgb) -> Pic {
    let wide = (crawl.slot(i) * 60 / 1000).max(1) as usize;
    let mut p = Pic::new(wide, CRAWL.h);
    crawl_bar(&mut p, 0, wide as i32, bar);
    let y = ((CRAWL.h as f32 - TEXT.cap) / 2.0).round() as i32;
    let said = TEXT.width(crawl.item(i));
    TEXT.draw(&mut p, crawl.item(i), 0, y, text_on(bar));
    let dot = TEXT.width("•");
    TEXT.draw(&mut p, "•", (said + wide.saturating_sub(said) / 2) as i32 - dot as i32 / 2, y, text_on(bar));
    p
}

const TUNES: [t::Id; 6] = [t::TUNE_1, t::TUNE_2, t::TUNE_3, t::TUNE_4, t::TUNE_5, t::TUNE_6];

/// How far through the pane `ms` is: 0 to 1, slow at both ends.
fn ease(k: f32) -> f32 {
    let k = k.clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

/// A value from a place on a grid, smooth between its points, the same every time: what the made-up radar's showers are.
fn noise(x: f32, y: f32, seed: u32) -> f32 {
    let (xi, yi) = (x.floor(), y.floor());
    let (fx, fy) = (x - xi, y - yi);
    let at = |dx: i32, dy: i32| (hash2(seed ^ (xi as i32 + dx) as u32, (yi as i32 + dy) as u32) & 0xFFFF) as f32 / 65535.0;
    let (sx, sy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let top = at(0, 0) + (at(1, 0) - at(0, 0)) * sx;
    let bottom = at(0, 1) + (at(1, 1) - at(0, 1)) * sx;
    top + (bottom - top) * sy
}

/// The radar's colors, light to heavy; and in snow.
const RAIN_LEVELS: [Rgb; 5] = [[80, 200, 80], [24, 150, 40], [240, 220, 40], [240, 130, 20], [210, 30, 30]];
const SNOW_LEVELS: [Rgb; 5] = [[180, 220, 255], [110, 170, 250], [60, 110, 230], [190, 120, 240], [240, 120, 220]];

/// The made-up radar, a loop of `RADAR_FRAMES`, each a level (0 none, 1-5) a pixel, `w` by `h`: an hour of the hourly forecast a
/// frame, its chance of rain how much of the map's wet, its sky how hard and what kind. Showers drift across from the west.
struct Loop {
    w: usize,
    h: usize,
    levels: Vec<Vec<u8>>,
    snow: Vec<bool>,
    at: Vec<i64>,
}

fn simulate(w: &Weather, wide: usize, tall: usize) -> Loop {
    let hours: Vec<&Hour> = w.hourly.iter().take(RADAR_FRAMES).collect();
    let seed = hash(w.fetched as u32 ^ 0x7ad0);
    let mut levels = Vec::new();
    let (mut snow, mut at) = (Vec::new(), Vec::new());
    for k in 0..RADAR_FRAMES {
        let h = hours.get(k.min(hours.len().saturating_sub(1))).copied();
        let chance = h.map_or(0.0, |h| f32::from(h.precip_chance) / 100.0);
        let heavy = h.map_or(0.0, |h| match h.sky {
            Sky::Thunder | Sky::ThunderHail | Sky::HeavyRain | Sky::HeavySnow => 0.22,
            Sky::Rain | Sky::Snow | Sky::Sleet | Sky::FreezingRain => 0.1,
            _ => 0.0,
        });
        // The more likely the rain, the more of the map is wet: none under one chance in ten.
        let threshold = if chance < 0.1 { 2.0 } else { 0.78 - chance * 0.42 };
        let drift = k as f32 * 0.35;
        let mut frame = vec![0u8; wide * tall];
        for y in 0..tall {
            for x in 0..wide {
                let (u, v) = (x as f32 / wide as f32 * 6.0 - drift, y as f32 / tall as f32 * 3.6);
                let n = noise(u, v, seed) * 0.65 + noise(u * 2.3, v * 2.3, seed ^ 0x55) * 0.35;
                if n > threshold {
                    let wet = (n - threshold) / (1.0 - threshold).max(0.05) + heavy;
                    frame[y * wide + x] = (1.0 + wet * 4.2).min(5.0) as u8;
                }
            }
        }
        levels.push(frame);
        snow.push(h.is_some_and(|h| snowy(h.sky)));
        at.push(h.map_or(0, |h| h.at));
    }
    Loop { w: wide, h: tall, levels, snow, at }
}

/// A map of the hood, made up: land, a river and a bay, a few roads.
fn hood_map(wide: usize, tall: usize) -> Pic {
    let mut m = Pic::new(wide, tall);
    for y in 0..tall {
        for x in 0..wide {
            let (u, v) = (x as f32 / wide as f32, y as f32 / tall as f32);
            let river = (u - 0.62 - 0.08 * (v * 7.0).sin() - 0.03 * (v * 19.0).cos()).abs() < 0.018;
            let bay = (u - 0.95).powi(2) * 2.0 + (v - 0.85).powi(2) < 0.05;
            let texture = noise(u * 30.0, v * 18.0, 0x1a2d) * 0.12;
            let color = if river || bay { [40, 70, 150] } else { mix([62, 86, 60], [92, 108, 74], texture * 6.0) };
            m.set(x as i32, y as i32, color);
        }
    }
    // The roads: one across, one down, one on the slant.
    let road = [150, 140, 100];
    m.rect(0, (tall * 3 / 5) as i32, wide as i32, 1, road);
    m.rect((wide * 2 / 7) as i32, 0, 1, tall as i32, road);
    for x in 0..wide {
        let y = (tall as f32 * 0.15 + x as f32 * tall as f32 / wide as f32 * 0.8) as i32;
        m.set(x as i32, y, road);
    }
    m
}

/// The feed.
pub(crate) struct Feed {
    frame: Pic,
    /// What holds still: the sky, the plate, what it's like now, the frames round everything.
    base: Pic,
    /// The pane up now, and the next, drawn whole.
    panel: Pic,
    next: Pic,
    weather: Arc<Weather>,
    /// THC's own forecast, while there's no real one.
    made: Option<Arc<Weather>>,
    /// What it's drawn for: the weather, and the language.
    drawn_for: Option<(usize, usize)>,
    panes: Vec<Pane>,
    periods: Vec<(String, String)>,
    lines: Vec<String>,
    /// The crawl's items (crawl.rs), and the pictures of those going by now; and the run's deal of them, as the set's (`Moment`).
    pub(super) crawl: Option<Crawl>,
    crawl_pics: Vec<(usize, Pic)>,
    pub(super) deal: u32,
    icons: HashMap<(Sky, bool, usize), Icon>,
    map: Option<Pic>,
    mini_map: Option<Pic>,
    radar: Option<Loop>,
    mini: Option<Loop>,
    /// The programme's clock as last drawn: when, on the wall clock, and how long the box's forecast had been on then.
    programme_at: Option<(i64, i64)>,
    /// What's on the screen now, to draw only what's changed: the pane (and its step, going to the next), the second on the clock,
    /// the line of conditions (and its step), the crawl, the radar's frame, the little radar's, the tune, and the plate's words.
    pane_at: Option<(usize, i64)>,
    second: Option<i64>,
    line_at: Option<(usize, i64)>,
    crawl_at: Option<(i64, u32)>,
    radar_at: Option<usize>,
    mini_at: Option<usize>,
    tune_at: Option<usize>,
    plate_at: Option<Strip>,
    mode: Mode,
    /// The programme as it was when the box crashed, for the glitch.
    frozen: Option<Vec<u8>>,
    /// The box's logo, laid down once (logo.rs); the console's screen as it's drawn (console.rs); the X's sky, while it's up; and
    /// the boot's first picture, while it rolls in.
    logo: Option<Logo>,
    screen: Option<Screen>,
    sky: Option<Pic>,
    rolling: Option<Pic>,
    dirty: Vec<Rect>,
}

impl Feed {
    pub fn new() -> Feed {
        Feed {
            frame: Pic::new(FEED_W, FEED_H),
            base: Pic::new(FEED_W, FEED_H),
            panel: Pic::new(PW, PH),
            next: Pic::new(PW, PH),
            weather: Arc::new(Weather::default()),
            made: None,
            drawn_for: None,
            panes: Vec::new(),
            periods: Vec::new(),
            lines: Vec::new(),
            crawl: None,
            crawl_pics: Vec::new(),
            deal: 0,
            icons: HashMap::new(),
            map: None,
            mini_map: None,
            radar: None,
            mini: None,
            programme_at: None,
            pane_at: None,
            second: None,
            line_at: None,
            crawl_at: None,
            radar_at: None,
            mini_at: None,
            tune_at: None,
            plate_at: None,
            mode: Mode::Other(Scene::Dark, u64::MAX),
            frozen: None,
            logo: None,
            screen: None,
            sky: None,
            rolling: None,
            dirty: Vec::new(),
        }
    }

    /// Whether a glitch would have no picture of the forecast to break up: nothing's been drawn of it since the card opened.
    pub(super) fn nothing_frozen(&self) -> bool {
        self.frozen.is_none() && self.mode != Mode::Programme
    }

    pub fn pixels(&self) -> &[u8] {
        &self.frame.px
    }

    /// The parts of the picture the last frame changed.
    pub fn dirty(&self) -> &[Rect] {
        &self.dirty
    }

    /// The weather it's showing: the real thing, or THC's own, made once for as long as it's open.
    fn weather_now(&mut self, now_s: i64) -> (Arc<Weather>, bool) {
        if let Some(w) = crate::weather::latest() {
            return (w, false);
        }
        (self.made.get_or_insert_with(|| Arc::new(made_up(now_s))).clone(), true)
    }

    /// How long a round of the panes is.
    fn cycle(&self) -> i64 {
        self.panes.iter().map(|p| p.holds() + TRANSITION).sum::<i64>().max(1)
    }

    /// The pane up at `t` ms into the programme, and how far into going to the next it is (None: it's holding).
    fn pane_now(&self, t: i64) -> (usize, Option<f32>, i64) {
        let mut at = t.rem_euclid(self.cycle());
        for (i, p) in self.panes.iter().enumerate() {
            if at < p.holds() {
                return (i, None, at);
            }
            at -= p.holds();
            if at < TRANSITION {
                return (i, Some(at as f32 / TRANSITION as f32), at);
            }
            at -= TRANSITION;
        }
        (0, None, 0)
    }

    /// The programme's clock at `now` on the wall clock: how long the box's forecast has been on, from where it was last drawn.
    fn programme(&self, now: i64) -> i64 {
        self.programme_at.map_or(0, |(at, t)| t + (now - at)).max(0)
    }


    /// The next frame, at `now` (ms on the wall clock), with the box in `phase` (the set's: `PimpCast::last`). Whether anything
    /// changed: what did is in `dirty`. `weather` is what to show, and whether it's made up; None, as `weather::latest` has it.
    pub(super) fn draw(&mut self, now: i64, phase: Phase, weather: Option<(Arc<Weather>, bool)>) -> bool {
        self.dirty.clear();
        // The programme's clock is the box's: how long its forecast's been on, as the set has it.
        let Phase::Forecast(t) = phase else { return self.other(phase) };
        self.programme_at = Some((now, t));
        let (w, fake) = weather.unwrap_or_else(|| self.weather_now(now / 1000));
        let key = (Arc::as_ptr(&w) as usize, crate::lang::current());
        let all = self.mode != Mode::Programme || self.drawn_for != Some(key);
        if self.mode != Mode::Programme {
            // Back from the box's other screens: what they held goes.
            (self.frozen, self.screen, self.sky, self.rolling) = (None, None, None, None);
        }
        self.mode = Mode::Programme;
        if self.drawn_for != Some(key) {
            self.weather = w;
            self.setup(fake);
            self.drawn_for = Some(key);
            // The pane on now is drawn again, for the new weather.
            self.pane_at = None;
        }
        if all {
            self.frame.put(&self.base, 0, 0);
            self.dirty.push(FULL);
            (self.second, self.line_at, self.crawl_at, self.mini_at, self.tune_at, self.radar_at, self.plate_at) = (None, None, None, None, None, None, None);
            // The panel's picture is put back as it is, and the list under it, unless they're to be drawn anew.
            if let Some((i, _)) = self.pane_at {
                self.frame.put(&self.panel, PANEL.x as i32, PANEL.y as i32);
                self.rundown(i);
            }
        }
        self.panel_at(t);
        self.clock_at(now);
        self.line_at_time(t);
        self.crawl_at_time(t);
        self.mini_at_time(t);
        self.tune_at_time(t);
        self.plate_at_time(t);
        if all {
            self.dirty.truncate(1);
        }
        !self.dirty.is_empty()
    }

    /// Everything that's drawn from the weather, drawn for it: the base, the lines, the crawl, the radar's loops.
    fn setup(&mut self, fake: bool) {
        let w = self.weather.clone();
        self.periods = periods(&w);
        self.panes = panes(&w, self.periods.len().div_ceil(2).min(2));
        self.lines = lines(&w);
        self.crawl = Some(Crawl::new((!fake).then_some(&*w)));
        self.crawl_pics.clear();
        if self.map.is_none() {
            self.map = Some(hood_map(MAP.w, MAP.h));
            self.mini_map = Some(hood_map(MINI_MAP.w, MINI_MAP.h));
        }
        // The big loop's made when its pane first comes up (`radar_loop`): it's most of what setting up costs.
        self.radar = None;
        self.mini = (!w.hourly.is_empty()).then(|| simulate(&w, MINI_MAP.w, MINI_MAP.h));
        self.draw_base();
    }

    fn draw_icon(&mut self, on_panel: bool, sky: Sky, day: bool, size: usize, x: i32, y: i32) {
        let icon = self.icons.remove(&(sky, day, size)).unwrap_or_else(|| icons::icon(sky, day, size));
        if on_panel {
            icon.draw(&mut self.next, x, y);
        } else {
            icon.draw(&mut self.base, x, y);
        }
        self.icons.insert((sky, day, size), icon);
    }

    /// What holds still.
    fn draw_base(&mut self) {
        let w = self.weather.clone();
        let b = &mut self.base;
        b.vgradient(0, 0, FEED_W as i32, FEED_H as i32, SKY_TOP, SKY_BOTTOM);
        // What stands on the sky casts a little shadow on it.
        b.shadow(0, PLATE.y as i32, PLATE.right() as i32, PLATE.h as i32, SHADOW);
        for r in [NOW, MINI, PANEL] {
            b.shadow(r.x as i32, r.y as i32, r.w as i32, r.h as i32, SHADOW);
        }
        // The plate: its bar in from the left edge, lit from above, and the logo's star on it. (Its words: `plate_at_time`.)
        let p = PLATE;
        let (py, ph) = (p.y as i32, p.h as i32);
        glossy(b, 0, py, p.right() as i32, ph, (YELLOW_LIGHT, YELLOW, YELLOW_DARK));
        b.rect(0, py + ph - 1, p.right() as i32, 1, [120, 100, 30]);
        star(b, p.x as f32 + 20.0, py as f32 + ph as f32 / 2.0, 18.0);
        // Now, where you are.
        let n = NOW;
        let (nx, ny, nw, nh) = (n.x as i32, n.y as i32, n.w as i32, n.h as i32);
        glossy(b, nx, ny, nw, 20, (YELLOW_LIGHT, YELLOW, YELLOW_DARK));
        b.vgradient(nx, ny + 20, nw, nh - 20, PALE_TOP, PALE_BOTTOM);
        b.bevel(nx, ny, nw, nh, 1, (WHITE, [60, 80, 130]));
        let badge = if w.alerts.is_empty() { 0 } else { SMALL_BOLD.width(t::ALERT.t()) + 14 };
        let (face, place, down) = SMALL_BOLD.to_fit(&w.place.to_uppercase(), n.w - 14 - badge);
        face.draw(b, &place, nx + 6, ny + 5 + down, INK);
        LABEL_TEXT.draw(b, t::NOW.t(), nx + 7, ny + 26, [40, 56, 110]);
        let icon_x = nx + nw - 66;
        if let Some(c) = w.current.clone() {
            let temp = format!("{}°", c.temp);
            let big = BIG.shrunk_to(&temp, (icon_x - nx - 8) as usize, 20.0);
            big.draw(b, &temp, nx + 6, ny + 42 + (BIG.cap - big.cap) as i32 / 2, Paint::Down([56, 60, 84], INK));
            let (face, sky, down) = TEXT.to_fit(sky_name(c.sky, c.day), n.w - 14);
            face.draw(b, &sky, nx + 7, ny + 90 + down, INK);
            let feels = format!("{} {}°", t::FEELS.t(), c.feels);
            let (face, feels, down) = LABEL_TEXT.to_fit(&feels, n.w - 14);
            face.draw(b, &feels, nx + 7, ny + 108 + down, [36, 56, 120]);
            if let Some(d) = w.daily.first() {
                let hilo = t::HI_LO.with(&[("high", &d.high), ("low", &d.low)]);
                let (face, hilo, down) = LABEL_TEXT.to_fit(&hilo, n.w - 14);
                face.draw(b, &hilo, nx + 7, ny + 122 + down, [36, 56, 120]);
            }
            self.draw_icon(false, c.sky, c.day, 64, icon_x, ny + 22);
        } else {
            for (i, l) in TEXT.wrap(t::NO_DATA.t(), n.w - 14).iter().take(3).enumerate() {
                TEXT.draw(b, l, nx + 7, ny + 50 + i as i32 * 18, INK);
            }
        }
        let b = &mut self.base;
        if let Some(a) = w.alerts.first() {
            let color = alert_color(a);
            let word = t::ALERT.t();
            let wide = SMALL_BOLD.width(word) as i32 + 10;
            let x = nx + nw - wide - 2;
            b.rect(x, ny + 2, wide, 16, color);
            b.frame(x, ny + 2, wide, 16, INK);
            SMALL_BOLD.draw(b, word, x + 5, ny + 5, text_on(color));
        }
        // The little radar's frame, and what it is.
        let m = MINI;
        b.vgradient(m.x as i32, m.y as i32, m.w as i32, m.h as i32, [16, 26, 74], [6, 12, 44]);
        b.bevel(m.x as i32, m.y as i32, m.w as i32, m.h as i32, 1, (EDGE_LIGHT, EDGE_DARK));
        if let Some(map) = &self.mini_map {
            b.put(map, MINI_MAP.x as i32, MINI_MAP.y as i32);
        }
        let (fit_face, fit_said, fit_down) = LABEL_TEXT.to_fit(t::MINI_RADAR.t(), m.w - 12);
        fit_face.draw(b, &fit_said, m.x as i32 + 6, MINI_MAP.bottom() as i32 + 5 + fit_down, LABEL);
        // The cable company's logo, in its box, with a little shadow on the sky as the column's other boxes have.
        b.shadow(TAG.x as i32, TAG.y as i32, TAG.w as i32, TAG.h as i32, SHADOW);
        super::cable::draw(b, TAG);
        // Under the panel, the list's bar; the crawl's, edge to edge; and the lower display line's, to the bottom of the frame.
        b.vgradient(RUNDOWN.x as i32, RUNDOWN.y as i32, RUNDOWN.w as i32, RUNDOWN.h as i32, [14, 28, 92], [6, 12, 52]);
        b.frame(RUNDOWN.x as i32, RUNDOWN.y as i32, RUNDOWN.w as i32, RUNDOWN.h as i32, [40, 64, 150]);
        let bar = w.alerts.first().map_or(CRAWL_BAR, alert_color);
        crawl_bar(b, CRAWL.x as i32, CRAWL.w as i32, bar);
        b.vgradient(LDL.x as i32, LDL.y as i32, LDL.w as i32, LDL.h as i32, LDL_TOP, LDL_BOTTOM);
        b.rect(0, LDL.y as i32, FEED_W as i32, 1, [120, 150, 230]);
        b.rect(0, LDL.y as i32 + 1, FEED_W as i32, 1, [60, 84, 170]);
    }

    /// The panel at `t`: the pane holding (or its radar moving), or going to the next.
    fn panel_at(&mut self, t: i64) {
        if self.panes.is_empty() {
            return;
        }
        let (i, going, into) = self.pane_now(t);
        let step = match going {
            Some(_) => (into / CRAWL_STEP) + 1,
            None => 0,
        };
        let was = self.pane_at;
        if was.is_some_and(|(j, s)| j == i && s == step) {
            // Holding: only the radar moves.
            if going.is_none() && self.panes[i] == Pane::Radar {
                self.radar_frame(into);
            }
            return;
        }
        let first = was.is_none_or(|(j, _)| j != i);
        if first {
            // A pane that's new: the one going is drawn, if it isn't the one that was up (just opened, or the weather changed).
            // (The one coming in is in `next` already, if it came in from the last.)
            if was.is_none_or(|(j, s)| !(s > 0 && (j + 1) % self.panes.len() == i)) {
                self.render(self.panes[i]);
            }
            std::mem::swap(&mut self.panel, &mut self.next);
            self.radar_at = None;
            self.rundown(i);
        }
        match going {
            None => {
                self.frame.put(&self.panel, PANEL.x as i32, PANEL.y as i32);
                self.dirty.push(PANEL);
                if self.panes[i] == Pane::Radar {
                    self.radar_frame(into);
                }
            }
            Some(k) => {
                let j = (i + 1) % self.panes.len();
                if was.is_none_or(|(wi, s)| wi != i || s == 0) {
                    self.render(self.panes[j]);
                }
                self.transition(i, ease(k));
                self.dirty.push(PANEL);
            }
        }
        self.pane_at = Some((i, step));
    }

    /// The big radar's loop, made if it isn't yet, for the weather there is.
    fn radar_loop(&mut self) {
        if self.radar.is_none() && !self.weather.hourly.is_empty() {
            self.radar = Some(simulate(&self.weather, MAP.w, MAP.h));
        }
    }

    /// The radar's loop, `into` ms into its pane: its frame drawn on the pane, and the pane's map put up.
    fn radar_frame(&mut self, into: i64) {
        self.radar_loop();
        let Some(radar) = &self.radar else { return };
        let cycle = RADAR_STEP * (RADAR_FRAMES as i64 - 1) + RADAR_REST;
        let k = ((into.rem_euclid(cycle) / RADAR_STEP) as usize).min(RADAR_FRAMES - 1);
        if self.radar_at == Some(k) {
            return;
        }
        self.radar_at = Some(k);
        let Some(map) = &self.map else { return };
        paint_loop(&mut self.panel, map, radar, k, MAP.x as i32, MAP.y as i32);
        radar_places(&mut self.panel);
        // When it is, top right; and which hour of the loop it is.
        let units = self.weather.units;
        let when = if radar.at[k] != 0 { time_of(radar.at[k], self.weather.utc_offset, units, false) } else { String::new() };
        let wide = SMALL_BOLD.width(&when) as i32 + 12;
        let (x, y) = (MAP.right() as i32 - wide - 6, MAP.y as i32 + 6);
        self.panel.shade(x, y, wide, 20, [4, 8, 30], 0.8);
        self.panel.frame(x, y, wide, 20, [70, 90, 160]);
        SMALL_BOLD.draw(&mut self.panel, &when, x + 6, y + 5, WHITE);
        for f in 0..RADAR_FRAMES as i32 {
            let color = if f as usize == k { AMBER } else { [60, 70, 110] };
            self.panel.rect(MAP.x as i32 + 8 + f * 11, MAP.bottom() as i32 - 12, 9, 6, color);
        }
        let r = Rect::new(PANEL.x + MAP.x, PANEL.y + MAP.y, MAP.w, MAP.h);
        self.frame.blit(&self.panel, MAP, r.x as i32, r.y as i32);
        self.dirty.push(r);
    }

    /// The panel going from pane `i` (in `panel`) to the next (in `next`), `k` of the way.
    fn transition(&mut self, i: usize, k: f32) {
        let (px, py) = (PANEL.x as i32, PANEL.y as i32);
        let (w, h) = (PW as i32, PH as i32);
        match i % 4 {
            // Pushed off to the left by the next, as the boxes did it.
            0 => {
                let off = (k * w as f32) as i32;
                self.frame.blit(&self.panel, Rect::new(off as usize, 0, (w - off) as usize, PH), px, py);
                self.frame.blit(&self.next, Rect::new(0, 0, off as usize, PH), px + w - off, py);
            }
            // Wiped down, with a line of light at the edge.
            1 => {
                let edge = (k * h as f32) as i32;
                self.frame.blit(&self.next, Rect::new(0, 0, PW, edge as usize), px, py);
                self.frame.blit(&self.panel, Rect::new(0, edge as usize, PW, (h - edge) as usize), px, py + edge);
                if edge > 0 && edge < h {
                    self.frame.rect(px, py + edge - 1, w, 2.min(h - edge + 1), YELLOW_LIGHT);
                    self.frame.shade(px, py + edge + 1, w, 3.min(h - edge - 1), YELLOW_LIGHT, 0.3);
                }
            }
            // Dissolved in squares, the way a slide show of the day went to the next.
            2 => {
                const SQ: i32 = 17;
                let (across, down) = ((w + SQ - 1) / SQ, (h + SQ - 1) / SQ);
                for by in 0..down {
                    for bx in 0..across {
                        let n = (hash2(bx as u32, by as u32 ^ 0x5eed) % 1000) as f32 / 1000.0;
                        let from = if n < k { &self.next } else { &self.panel };
                        let r = Rect::new((bx * SQ) as usize, (by * SQ) as usize, SQ.min(w - bx * SQ) as usize, SQ.min(h - by * SQ) as usize);
                        self.frame.blit(from, r, px + r.x as i32, py + r.y as i32);
                    }
                }
            }
            // Blinds.
            _ => {
                const SLAT: i32 = 29;
                let open = (k * SLAT as f32) as i32;
                for s in 0..(h + SLAT - 1) / SLAT {
                    let top = s * SLAT;
                    let here = SLAT.min(h - top);
                    let shown = open.min(here);
                    self.frame.blit(&self.next, Rect::new(0, top as usize, PW, shown as usize), px, py + top);
                    self.frame.blit(&self.panel, Rect::new(0, (top + shown) as usize, PW, (here - shown) as usize), px, py + top + shown);
                }
            }
        }
    }

    /// The list of panes under the panel, the one up now lit.
    fn rundown(&mut self, i: usize) {
        let r = RUNDOWN;
        self.frame.blit(&self.base, r, r.x as i32, r.y as i32);
        let mut names: Vec<(String, bool)> = Vec::new();
        for (n, p) in self.panes.iter().enumerate() {
            let name = p.short().t().to_string();
            let on = n == i;
            // A pane that's in the list twice (a bulletin, the forecast's pages) is named once, lit when either is up.
            if let Some(same) = names.iter_mut().find(|(s, _)| *s == name) {
                same.1 |= on;
            } else {
                names.push((name, on));
            }
        }
        // As big as they all fit, spread along the bar.
        let room = r.w as i32 - 12;
        let mut face = LABEL_TEXT;
        while face.cap > 6.0 && names.iter().map(|(s, _)| face.width(s) as i32 + 10).sum::<i32>() > room {
            face = Face { cast: face.cast, ..Face::new(face.cap - 0.5, face.weight * (face.cap - 0.5) / face.cap) };
        }
        let used: i32 = names.iter().map(|(s, _)| face.width(s) as i32).sum();
        let gap = ((room - used) / names.len().max(1) as i32).clamp(10, 24);
        let mut x = r.x as i32 + 8;
        let y = r.y as i32 + ((r.h as f32 - face.cap) / 2.0).round() as i32;
        for (name, on) in &names {
            let wide = face.width(name) as i32;
            if *on {
                glossy(&mut self.frame, x - 5, r.y as i32 + 1, wide + 10, r.h as i32 - 2, (YELLOW_LIGHT, YELLOW, YELLOW_DARK));
            }
            face.draw(&mut self.frame, name, x, y, if *on { INK } else { LABEL });
            x += wide + gap;
        }
        self.dirty.push(r);
    }

    /// The date and the clock, each second.
    fn clock_at(&mut self, now: i64) {
        let second = now.div_euclid(1000);
        if self.second == Some(second) {
            return;
        }
        self.second = Some(second);
        let r = CLOCK;
        self.frame.blit(&self.base, r, r.x as i32, r.y as i32);
        let l = at_place(second, self.weather.utc_offset);
        let date = format!("{} {} {}", word(t::DAYS, l.wDayOfWeek as usize), word(t::MONTHS, (l.wMonth as usize).saturating_sub(1)), l.wDay);
        SMALL_BOLD.shadowed(&mut self.frame, &date, r.x as i32 + 2, r.y as i32 + 1, WHITE, SHADOW);
        let time = match self.weather.units {
            Units::Metric => format!("{:02}:{:02}:{:02}", l.wHour, l.wMinute, l.wSecond),
            Units::Imperial => {
                let h = match l.wHour % 12 {
                    0 => 12,
                    h => h,
                };
                format!("{h}:{:02}:{:02} {}", l.wMinute, l.wSecond, if l.wHour < 12 { t::AM.t() } else { t::PM.t() })
            }
        };
        // Its shadow too inside what's drawn again each second, or it'd pile up under it.
        let face = Face::new(15.0, 2.8).cast(&BOLD).shrunk_to(&time, r.w - 4, 10.0);
        face.shadowed(&mut self.frame, &time, r.x as i32 + 2, r.y as i32 + 15, Paint::Down(WHITE, [200, 216, 255]), SHADOW);
        self.dirty.push(r);
    }

    /// The plate's words, in step with the set's strip (`Strip`): THC while it holds, and then the channel's whole name going by,
    /// as far across as the set's has got, the letters that were struck out with a line through them.
    fn plate_at_time(&mut self, t: i64) {
        let strip = super::strip_at(t);
        if self.plate_at == Some(strip) {
            return;
        }
        self.plate_at = Some(strip);
        let r = PLATE_WORDS;
        let mut words = Pic::new(r.w, r.h);
        words.blit(&self.base, r, 0, 0);
        let ink = Paint::Down([30, 44, 150], NAVY_TEXT);
        match strip {
            Strip::Initials => {
                let y = ((r.h as f32 - PLATE_FACE.cap) / 2.0).round() as i32;
                PLATE_FACE.draw(&mut words, super::INITIALS, 4, y, ink);
            }
            Strip::Name { step, steps } => {
                let wide = NAME_FACE.width(super::NAME) as i64;
                let x = (r.w as i64 - (r.w as i64 + wide) * step / steps.max(1)) as i32;
                let y = ((r.h as f32 - NAME_FACE.cap) / 2.0).round() as i32;
                let struck: String = super::NAME.chars().take(super::STRUCK).collect();
                let rest: String = super::NAME.chars().skip(super::STRUCK).collect();
                let after = NAME_FACE.draw(&mut words, &struck, x, y, [150, 138, 92]);
                let line_y = y + (NAME_FACE.cap / 2.0) as i32 - 1;
                words.rect(x - 2, line_y, after - x + 4, 2, STRIKE);
                NAME_FACE.draw(&mut words, &rest, after + NAME_FACE.tracking().round() as i32, y, ink);
            }
        }
        self.frame.put(&words, r.x as i32, r.y as i32);
        self.dirty.push(r);
    }

    /// The line of conditions: each for a few seconds, rolling up to the next.
    fn line_at_time(&mut self, t: i64) {
        if self.lines.is_empty() {
            return;
        }
        let n = self.lines.len() as i64;
        let i = (t / LINE_HOLDS).rem_euclid(n) as usize;
        let into = t.rem_euclid(LINE_HOLDS);
        let step = if into < LINE_ROLL && t >= LINE_HOLDS { into / CRAWL_STEP + 1 } else { 0 };
        if self.line_at == Some((i, step)) {
            return;
        }
        self.line_at = Some((i, step));
        let r = LINE;
        let mut strip = Pic::new(r.w, r.h * 2);
        strip.blit(&self.base, r, 0, 0);
        strip.blit(&self.base, r, 0, r.h as i32);
        let before = (i + self.lines.len() - 1) % self.lines.len();
        let (top, bottom) = if step > 0 { (&self.lines[before], &self.lines[i]) } else { (&self.lines[i], &self.lines[i]) };
        let y = ((r.h as f32 - TEXT.cap) / 2.0).round() as i32;
        let (fit_face, fit_said, fit_down) = TEXT.to_fit(top, r.w);
        fit_face.shadowed(&mut strip, &fit_said, 0, y + fit_down, WHITE, SHADOW);
        let (fit_face, fit_said, fit_down) = TEXT.to_fit(bottom, r.w);
        fit_face.shadowed(&mut strip, &fit_said, 0, r.h as i32 + y + fit_down, WHITE, SHADOW);
        let up = if step > 0 { (ease(into as f32 / LINE_ROLL as f32) * r.h as f32) as usize } else { 0 };
        self.frame.blit(&strip, Rect::new(0, up, r.w, r.h), r.x as i32, r.y as i32);
        self.dirty.push(r);
    }

    /// The crawl, a pixel each 60th of a second of the forecast's time, so that on the card's clock, which draws each of its 60ths
    /// (crate::feed's thread), it steps once a picture; each item coming in at the right as the set's does, at the start of its slot
    /// (crawl.rs); going by in what's title safe of its bar and fading at the ends of that.
    fn crawl_at_time(&mut self, t: i64) {
        let Some(crawl) = &self.crawl else { return };
        let off = t * 60 / 1000;
        if self.crawl_at == Some((off, self.deal)) {
            return;
        }
        self.crawl_at = Some((off, self.deal));
        let r = CRAWL_WORDS;
        let bar = self.weather.alerts.first().map_or(CRAWL_BAR, alert_color);
        // On for as long as the widest slot takes to cross it and go.
        let seen = r.w as i64 * 1000 / 60 + (0..crawl.slot_count()).map(|i| crawl.slot(i)).max().unwrap_or(0);
        let going = crawl.going(self.deal, t, seen);
        self.crawl_pics.retain(|(i, _)| going.iter().any(|(g, _)| g == i));
        self.frame.blit(&self.base, r, r.x as i32, r.y as i32);
        for (i, from) in going {
            let x = r.right() as i64 - (t - from) * 60 / 1000;
            if x >= r.right() as i64 {
                continue;
            }
            let at = match self.crawl_pics.iter().position(|(k, _)| *k == i) {
                Some(at) => at,
                None => {
                    self.crawl_pics.push((i, crawl_item(crawl, i, bar)));
                    self.crawl_pics.len() - 1
                }
            };
            let pic = &self.crawl_pics[at].1;
            let (left, right) = (x.max(r.x as i64), (x + pic.w as i64).min(r.right() as i64));
            if right > left {
                self.frame.blit(pic, Rect::new((left - x) as usize, 0, (right - left) as usize, r.h), left as i32, r.y as i32);
            }
        }
        // Its ends fade into the bar.
        const FADE: i32 = 18;
        for i in 0..FADE {
            let k = 1.0 - (i as f32 + 0.5) / FADE as f32;
            for (cx, bx) in [(r.x as i32 + i, r.x as i32 - 1), (r.right() as i32 - 1 - i, r.right() as i32)] {
                for y in r.y as i32..r.bottom() as i32 {
                    let bar = self.base.get(bx.clamp(0, FEED_W as i32 - 1) as usize, y as usize);
                    self.frame.blend(cx, y, bar, k);
                }
            }
        }
        self.dirty.push(r);
    }

    /// The little radar's loop.
    fn mini_at_time(&mut self, t: i64) {
        let Some(mini) = &self.mini else { return };
        let k = ((t / MINI_STEP).rem_euclid(RADAR_FRAMES as i64 + 2) as usize).min(RADAR_FRAMES - 1);
        if self.mini_at == Some(k) {
            return;
        }
        self.mini_at = Some(k);
        let Some(map) = &self.mini_map else { return };
        paint_loop(&mut self.frame, map, mini, k, MINI_MAP.x as i32, MINI_MAP.y as i32);
        self.dirty.push(MINI_MAP);
    }

    /// What the music would be, if there were any.
    fn tune_at_time(&mut self, t: i64) {
        let i = (t / TUNE).rem_euclid(TUNES.len() as i64) as usize;
        if self.tune_at == Some(i) {
            return;
        }
        self.tune_at = Some(i);
        let r = MUSIC;
        self.frame.blit(&self.base, r, r.x as i32, r.y as i32);
        let y = r.y as i32 + ((r.h as f32 - LABEL_TEXT.cap) / 2.0).round() as i32;
        let x = LABEL_TEXT.draw(&mut self.frame, "♪", r.x as i32, y, AMBER);
        let line = t::PLAYING.with(&[("tune", &TUNES[i].t())]);
        let (fit_face, fit_said, fit_down) = LABEL_TEXT.to_fit(&line, r.w - 20);
        fit_face.draw(&mut self.frame, &fit_said, x + 8, y + fit_down, Paint::Down([255, 226, 110], AMBER));
        self.dirty.push(r);
    }

    /// The box doing something other than the programme: booting, or one of the crash's screens, drawn for the feed's size and
    /// only when what's on it changes; and what changed, in `dirty`.
    fn other(&mut self, phase: Phase) -> bool {
        let Some(scene) = Scene::of(phase) else { return false };
        if self.mode == Mode::Programme {
            self.frozen = Some(self.frame.px.clone());
        }
        let fresh = !matches!(self.mode, Mode::Other(s, _) if s == scene);
        if fresh {
            (self.screen, self.sky, self.rolling) = (None, None, None);
        }
        // The console draws only the letters that changed.
        if scene == Scene::Console {
            let screen = match phase {
                Phase::Post(ms) => console::post(ms),
                Phase::Unix(ms) => console::unix(ms),
                _ => return false,
            };
            self.mode = Mode::Other(scene, 0);
            if let Some(r) = screen.paint(&mut self.frame, self.screen.as_ref()) {
                self.dirty.push(r);
            }
            self.screen = Some(screen);
            return !self.dirty.is_empty();
        }
        let local = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
        let state = match phase {
            Phase::Boot(ms) => (ms / 33) as u64,
            Phase::Glitch(_) => super::crash_state(phase, FEED_H),
            Phase::X(ms) => bigdesk::state(ms, &local),
            Phase::Roll(ms) => (super::rolled(FEED_H, ms) + FEED_H as i64) as u64,
            _ => 0,
        };
        if !fresh && self.mode == Mode::Other(scene, state) {
            return false;
        }
        self.mode = Mode::Other(scene, state);
        let mut moved = FULL;
        match phase {
            Phase::Boot(ms) => {
                let logo = self.logo.get_or_insert_with(Logo::new);
                let moving = logo::boot(&mut self.frame, FULL, logo, ms, fresh);
                if !fresh {
                    moved = moving;
                }
            }
            Phase::Glitch(ms) => {
                let frozen = self.frozen.take().unwrap_or_else(|| self.base.px.clone());
                super::glitch(&frozen, FEED_W, FEED_H, &mut self.frame.canvas(), ms);
                self.frozen = Some(frozen);
            }
            Phase::Dark(_) => self.frame.canvas().fill([0, 0, 0]),
            Phase::X(ms) if ms < super::xdesk::BARE => bigdesk::bare(&mut self.frame),
            Phase::X(ms) => {
                let sky = self.sky.get_or_insert_with(|| bigdesk::sky(FEED_W, FEED_H));
                let logo = self.logo.get_or_insert_with(Logo::new);
                bigdesk::draw(&mut self.frame, sky, logo, ms, &local);
            }
            Phase::Blue(_) => self.frame.canvas().fill(super::BLUE_SCREEN),
            Phase::Roll(ms) => {
                // The boot rolling in with its logo turning on, from where the renderer's window had it: its band drawn once.
                let logo = self.logo.get_or_insert_with(Logo::new);
                let first = self.rolling.is_none();
                let from = self.rolling.get_or_insert_with(|| Pic::new(FEED_W, FEED_H));
                logo::boot(from, FULL, logo, super::SPUN + super::BLUE + ms, first);
                super::roll(&from.px, FEED_W, FEED_H, &mut self.frame.canvas(), ms);
            }
            Phase::Forecast(_) | Phase::Post(_) | Phase::Unix(_) => {}
        }
        self.dirty.push(moved);
        true
    }

    /// What the card round the feed says about it (crate::feed's `about`): the clip that's on, the pane's title or the box
    /// rebooting, which changes every ten seconds or so.
    pub fn about(&self, now: i64) -> String {
        let t = self.programme(now);
        let clip = match self.mode {
            Mode::Programme if !self.panes.is_empty() => {
                let (i, ..) = self.pane_now(t);
                self.panes[i].title().t()
            }
            Mode::Programme => "",
            Mode::Other(..) => t::CLIP_BOX.t(),
        };
        crate::feed::about(clip)
    }

    /// One pane, drawn whole into `next`.
    fn render(&mut self, pane: Pane) {
        let w = self.weather.clone();
        // The sky behind it, as the frame has it there.
        self.next.blit(&self.base, PANEL, 0, 0);
        let p = &mut self.next;
        let title = pane.title().t();
        let tab = match pane {
            Pane::Bulletin(i) => w.alerts.get(i).map_or(RED, alert_color),
            _ => YELLOW,
        };
        let face = TITLE.shrunk_to(title, PW - 28, 10.0);
        let tab_w = (face.width(title) + 28).min(PW) as i32;
        glossy(p, 0, 0, tab_w, BODY_Y - 2, (mix(tab, WHITE, 0.55), tab, mix(tab, INK, 0.3)));
        p.bevel(0, 0, tab_w, BODY_Y - 2, 1, (mix(tab, WHITE, 0.7), mix(tab, INK, 0.5)));
        let ink = if tab == YELLOW { INK } else { text_on(tab) };
        face.draw(p, title, 14, ((BODY_Y - 2) as f32 - face.cap).round() as i32 / 2, ink);
        p.vgradient(0, BODY_Y, PW as i32, PH as i32 - BODY_Y, NAVY_TOP, NAVY_BOTTOM);
        // A little light along the top of the body, as off glass.
        p.shade(2, BODY_Y + 2, PW as i32 - 4, 24, [120, 150, 255], 0.06);
        p.bevel(0, BODY_Y, PW as i32, PH as i32 - BODY_Y, 2, (EDGE_LIGHT, EDGE_DARK));
        match pane {
            Pane::Now => self.pane_now_conditions(&w),
            Pane::Local(page) => self.pane_local(page),
            Pane::Week => self.pane_week(&w),
            Pane::Hourly => self.pane_hourly(&w),
            Pane::Radar => {
                self.radar_loop();
                if let (Some(map), Some(radar)) = (&self.map, &self.radar) {
                    paint_loop(&mut self.next, map, radar, 0, MAP.x as i32, MAP.y as i32);
                }
                let p = &mut self.next;
                p.frame(MAP.x as i32 - 1, MAP.y as i32 - 1, MAP.w as i32 + 2, MAP.h as i32 + 2, EDGE_DARK);
                radar_places(p);
                for (i, line) in [t::RADAR_NOTE_1, t::RADAR_NOTE_2].iter().enumerate() {
                    let (face, s, down) = LABEL_TEXT.to_fit(line.t(), PW - 24);
                    face.centred(p, &s, PW as i32 / 2, MAP.bottom() as i32 + 10 + i as i32 * 16 + down, if i == 0 { LABEL } else { AMBER }, None);
                }
            }
            Pane::Almanac => self.pane_almanac(&w),
            Pane::Over => self.pane_over(&w, crate::iss::now().reading.and_then(|r| r.urine)),
            Pane::Hood => self.pane_hood(&w),
            Pane::Bulletin(i) => self.pane_bulletin(&w, i),
        }
    }

    fn pane_now_conditions(&mut self, w: &Weather) {
        let Some(c) = w.current.clone() else {
            TEXT.draw(&mut self.next, t::NO_DATA.t(), 16, 60, WHITE);
            return;
        };
        let u = w.units;
        self.draw_icon(true, c.sky, c.day, 96, 14, 36);
        let p = &mut self.next;
        let sky = TEXT.wrap(sky_name(c.sky, c.day), 118);
        for (i, l) in sky.iter().take(2).enumerate() {
            TEXT.centred(p, l, 62, 136 + i as i32 * 16, WHITE, Some(SHADOW));
        }
        let temp = format!("{}°", c.temp);
        let right = HUGE.shadowed(p, &temp, 136, 42, Paint::Down(WHITE, [196, 214, 255]), SHADOW);
        HEADING.shadowed(p, &deg(u)[2..], right + 6, 44, WHITE, SHADOW);
        TEXT.draw(p, &format!("{} {}°", t::FEELS.t(), c.feels), 138, 102, LABEL);
        if let Some(d) = w.daily.first() {
            TEXT.draw(p, &t::HI_LO.with(&[("high", &d.high), ("low", &d.low)]), 138, 120, LABEL);
        }
        let wind = if c.wind_speed == 0 { t::CALM.t().to_string() } else { format!("{} {}", compass(c.wind_from), speed(u, c.wind_speed)) };
        let rows: [(&str, String); 8] = [
            (t::HUMIDITY.t(), format!("{}%", c.humidity)),
            (t::DEW_POINT.t(), format!("{}°", c.dew_point)),
            (t::PRESSURE.t(), pressure(u, &c)),
            (t::VISIBILITY.t(), distance(u, c.visibility)),
            (t::WIND.t(), wind),
            (t::GUSTS.t(), speed(u, c.wind_gust)),
            (t::UV.t(), format!("{:.0} {}", c.uv_index, uv_word(c.uv_index))),
            (t::CLOUDS.t(), format!("{}%", c.clouds)),
        ];
        // Two columns of four, across the pane.
        let (pitch, wide) = ((PW as i32 - 28) / 2, (PW as i32 - 28) / 2 - 14);
        for (i, (label, value)) in rows.iter().enumerate() {
            let (col, row) = (i / 4, i % 4);
            let x0 = 14 + col as i32 * pitch;
            let y = 176 + row as i32 * 22;
            // The value, and its label in what room's left, each a little smaller where it'd be cut short otherwise.
            let (vface, value, vdown) = SMALL_BOLD.to_fit(value, (wide / 2 + 14) as usize);
            let vw = vface.width(&value) as i32;
            let room = (wide - 2 - vw - 8).max(24) as usize;
            let face = LABEL_TEXT.shrunk_to(label, room, 8.0);
            let label = face.fit(label, room);
            face.draw(p, &label, x0, y + 1 + ((LABEL_TEXT.cap - face.cap) / 2.0).round() as i32, LABEL);
            vface.draw(p, &value, x0 + wide - vw, y + vdown, WHITE);
            p.rect(x0, y + 16, wide, 1, RULE);
        }
        let (face, v, down) = TEXT_BOLD.to_fit(verdict(w, &c), PW - 32);
        face.centred(p, &v, PW as i32 / 2, 268 + down, Paint::Down([255, 230, 120], AMBER), Some(SHADOW));
    }

    fn pane_local(&mut self, page: usize) {
        let p = &mut self.next;
        let shown: Vec<&(String, String)> = self.periods.iter().skip(page * 2).take(2).collect();
        // As big as all of both periods fit, as the channels set their forecasts: a short one big, a long one smaller.
        let sizes = [(Face::new(17.0, 3.0).cast(&BOLD), Face::new(14.0, 2.0).cast(&WORDS), 21), (Face::new(15.0, 2.7).cast(&BOLD), Face::new(13.0, 1.9).cast(&WORDS), 19), (HEADING, TEXT, 18)];
        let tall = |(head, text, pitch): &(Face, Face, i32)| shown.iter().map(|(_, t)| head.cap as i32 + 10 + text.wrap(t, PW - 32).len() as i32 * pitch + 12).sum::<i32>();
        let (head, text, pitch) = *sizes.iter().find(|s| tall(s) <= PH as i32 - 64).unwrap_or(&sizes[2]);
        let mut y = 42;
        for (name, words) in shown {
            let (fit_face, fit_said, fit_down) = head.to_fit(&name.to_uppercase(), PW - 32);
            fit_face.shadowed(p, &fit_said, 16, y + fit_down, Paint::Down([255, 230, 120], AMBER), SHADOW);
            y += head.cap as i32 + 10;
            for line in text.wrap(words, PW - 32) {
                if y > PH as i32 - 22 {
                    break;
                }
                text.draw(p, &line, 16, y, WHITE);
                y += pitch;
            }
            y += 12;
        }
    }

    fn pane_week(&mut self, w: &Weather) {
        let start = if w.daily.len() > 5 { 1 } else { 0 };
        let days: Vec<Day> = w.daily.iter().skip(start).take(5).cloned().collect();
        let col = (PW as i32 - 24) / 5;
        for (i, d) in days.iter().enumerate() {
            let x0 = 12 + i as i32 * col;
            self.next.vgradient(x0 + 2, 38, col - 4, 242, SUB_TOP, SUB_BOTTOM);
            self.next.bevel(x0 + 2, 38, col - 4, 242, 1, (EDGE_LIGHT, EDGE_DARK));
            let mid = x0 + col / 2;
            let name = day_name(d.at, w.utc_offset);
            TEXT_BOLD.centred(&mut self.next, &name, mid, 46, WHITE, Some(SHADOW));
            self.draw_icon(true, d.sky, true, 56, mid - 28, 64);
            let p = &mut self.next;
            let lines = TINY.wrap(sky_name(d.sky, true), (col - 8) as usize);
            for (k, line) in lines.iter().take(2).enumerate() {
                TINY.centred(p, line, mid, 126 + k as i32 * 12, LABEL, None);
            }
            for (k, (label, value, color)) in [(t::HI.t(), d.high, WHITE), (t::LO.t(), d.low, LABEL)].iter().enumerate() {
                let y = 158 + k as i32 * 42;
                TINY.centred(p, label, mid, y, LABEL, None);
                FIGURE.centred(p, &format!("{value}°"), mid, y + 13, *color, Some(SHADOW));
            }
            LABEL_TEXT.centred(p, &format!("{}%", d.precip_chance), mid, 252, RAIN_BLUE, None);
        }
    }

    fn pane_hourly(&mut self, w: &Weather) {
        let u = w.units;
        let slots: Vec<Hour> = w.hourly.iter().skip(1).step_by(2).take(6).cloned().collect();
        let col = (PW as i32 - 24) / 6;
        for (i, h) in slots.iter().enumerate() {
            let mid = 12 + i as i32 * col + col / 2;
            let when = time_of(h.at, w.utc_offset, u, false);
            LABEL_TEXT.centred(&mut self.next, &when, mid, 40, LABEL, None);
            self.draw_icon(true, h.sky, h.day, 44, mid - 22, 54);
            FIGURE.centred(&mut self.next, &format!("{}°", h.temp), mid, 102, WHITE, Some(SHADOW));
        }
        let p = &mut self.next;
        let (fit_face, fit_said, fit_down) = LABEL_TEXT.to_fit(t::CHANCES.t(), PW - 32);
        fit_face.draw(p, &fit_said, 14, 132 + fit_down, AMBER);
        // The chances for the next day, an hour a bar, as wide as leaves room for the scale's figures at the right.
        let (x0, y0, tall) = (14, 152, 100);
        let bars: Vec<&Hour> = w.hourly.iter().take(24).collect();
        let bw = (PW as i32 - x0 - 40) / 24;
        for g in [0, 50, 100] {
            let y = y0 + tall - tall * g / 100;
            for x in (x0..x0 + bw * 24).step_by(4) {
                p.rect(x, y, 2, 1, [70, 96, 180]);
            }
            TINY.draw(p, &format!("{g}"), x0 + bw * 24 + 6, y - 4, [130, 160, 230]);
        }
        for (i, h) in bars.iter().enumerate() {
            let hgt = tall * i32::from(h.precip_chance.min(100)) / 100;
            let x = x0 + i as i32 * bw;
            p.vgradient(x + 2, y0 + tall - hgt, bw - 3, hgt, RAIN_BLUE, [30, 90, 210]);
            p.rect(x + 2, y0 + tall - hgt, bw - 3, 1.min(hgt), [200, 230, 255]);
            if i % 6 == 0 {
                let when = time_of(h.at, w.utc_offset, u, false);
                TINY.draw(p, &when, x + 2, y0 + tall + 8, LABEL);
            }
        }
    }

    fn pane_almanac(&mut self, w: &Weather) {
        let (u, off) = (w.units, w.utc_offset);
        let days: Vec<&Day> = w.daily.iter().take(2).collect();
        let p = &mut self.next;
        // The labels down the left, and today's and tomorrow's columns in the pane's right three fifths.
        let cols = [PW as i32 * 2 / 5, PW as i32 * 7 / 10];
        for (i, head) in [t::TODAY.t(), t::TOMORROW.t()].iter().enumerate() {
            let (fit_face, fit_said, fit_down) = SMALL_BOLD.to_fit(head, (PW as i32 * 3 / 10 - 8) as usize);
            fit_face.draw(p, &fit_said, cols[i], 42 + fit_down, AMBER);
        }
        // The sun's comings and goings, today and tomorrow, and how long it's up.
        let at = |when: Option<i64>| when.map_or("--".into(), |at| time_of(at, off, u, true));
        let long = |d: &Day| match (d.sunrise, d.sunset) {
            (Some(a), Some(b)) if b > a => t::HOURS_MINUTES.with(&[("h", &((b - a) / 3600)), ("m", &((b - a) % 3600 / 60))]),
            _ => "--".into(),
        };
        for (r, label) in [t::SUNRISE.t(), t::SUNSET.t(), t::DAYLIGHT.t()].iter().enumerate() {
            let y = 64 + r as i32 * 20;
            LABEL_TEXT.draw(p, label, 16, y + 1, LABEL);
            for (i, d) in days.iter().enumerate() {
                let value = match r {
                    0 => at(d.sunrise),
                    1 => at(d.sunset),
                    _ => long(d),
                };
                TEXT.draw(p, &value, cols[i], y, WHITE);
            }
        }
        p.rect(16, 128, PW as i32 - 32, 1, RULE);
        if let Some(d) = days.first() {
            LABEL_TEXT.draw(p, t::UV_MAX.t(), 16, 139, LABEL);
            TEXT.draw(p, &format!("{:.0} {}", d.uv_max, uv_word(d.uv_max)), cols[0], 138, WHITE);
            LABEL_TEXT.draw(p, t::RAIN_EXPECTED.t(), 16, 159, LABEL);
            TEXT.draw(p, &amount(u, d.precip_amount), cols[0], 158, WHITE);
        }
        // The moon tonight, worked out from the date: no fetching for that.
        let (name, lit) = moon_tonight(w.fetched.max(1));
        moon_disc(p, 36, 204, 19, lit);
        LABEL_TEXT.draw(p, t::MOON.t(), 66, 190, LABEL);
        let (fit_face, fit_said, fit_down) = TEXT.to_fit(name, PW - 84);
        fit_face.draw(p, &fit_said, 66, 206 + fit_down, WHITE);
        // The records, as THC keeps them.
        for (i, id) in [t::RECORD_1, t::RECORD_2, t::RECORD_3].iter().enumerate() {
            let (fit_face, fit_said, fit_down) = LABEL_TEXT.to_fit(id.t(), PW - 32);
            fit_face.draw(p, &fit_said, 16, 236 + i as i32 * 16 + fit_down, if i == 2 { AMBER } else { LABEL });
        }
    }

    /// The space station's next pass over the place (iss/passes.rs): when, and its way across the sky there over the houses, as
    /// somebody would see it who faced where it's highest; which way to look for it, for how long and how high; and how full the
    /// tank going over is.
    fn pane_over(&mut self, w: &Weather, tank: Option<f32>) {
        let Some((pass, said)) = w.over else { return };
        let clouded = pass.clouded(w);
        let p = &mut self.next;
        let when = over_when(w, pass.begins, said);
        let face = BIG.shrunk_to(&when, PW - 32, 14.0);
        face.centred(p, &when, PW as i32 / 2, 40, WHITE, Some(SHADOW));
        // The sky: dark above, a little light left along the ground.
        let sky = Rect::new(12, 76, PW - 24, 122);
        let (x0, y0, wide, tall) = (sky.x as i32, sky.y as i32, sky.w as i32, sky.h as i32);
        p.vgradient(x0, y0, wide, tall, [4, 6, 24], [44, 52, 104]);
        for i in 0..70 {
            let (u, v) = (hash2(i, 0x51a7) as f32 / u32::MAX as f32, hash2(i, 0x9e0d) as f32 / u32::MAX as f32);
            p.blend(x0 + (u * wide as f32) as i32, y0 + (v * v * (tall - 24) as f32) as i32, WHITE, 0.25 + 0.55 * hash2(i, 0x77) as f32 / u32::MAX as f32);
        }
        // Its way over: up from where it's first seen, over as high as it gets, and down to where it goes. The top of the picture's
        // straight up.
        let ground = y0 + tall - 16;
        let high = |up: f32| ground as f32 - (up / 90.0) * (tall - 30) as f32;
        let (left, right) = (x0 as f32 + 44.0, (x0 + wide) as f32 - 44.0);
        // East's on the right of somebody who faces north, and on the left of one who faces south.
        let turn = |from: f32| (from - pass.facing + 180.0).rem_euclid(360.0) - 180.0;
        let rightward = turn(pass.from) <= turn(pass.to);
        let way = |s: f32| -> (f32, f32) {
            let along = if rightward { s } else { 1.0 - s };
            (left + (right - left) * along, high(10.0 + (pass.high - 10.0) * (std::f32::consts::PI * s).sin()))
        };
        for i in 0..=240 {
            // Dots, as a map has a way that's to be gone.
            if i % 8 < 4 {
                let (x, y) = way(i as f32 / 240.0);
                p.blend(x as i32, y as i32, AMBER, 0.9);
                p.blend(x as i32, y as i32 + 1, AMBER, 0.45);
            }
        }
        let (x, y) = way(0.5);
        station(p, x as i32, y as i32);
        // The clouds, if that's how it is.
        if clouded == Some(true) {
            for i in 0..26 {
                let (u, v, r) = (hash2(i, 0xc1) as f32 / u32::MAX as f32, hash2(i, 0xc2) as f32 / u32::MAX as f32, 9 + (hash2(i, 0xc3) % 10) as i32);
                let (cx, cy) = (x0 + (u * wide as f32) as i32, y0 + 14 + (v * (tall - 54) as f32) as i32);
                for dy in -r / 2..=r / 2 {
                    for dx in -r * 2..=r * 2 {
                        let d = (dx as f32 / (2 * r) as f32).powi(2) + (dy as f32 / (r as f32 / 2.0)).powi(2);
                        let (x, y) = (cx + dx, cy + dy);
                        if d < 1.0 && (x0..x0 + wide).contains(&x) && (y0..ground).contains(&y) {
                            p.blend(x, y, [120, 126, 146], 0.5 * (1.0 - d));
                        }
                    }
                }
            }
        }
        // The houses, black against it, a light on in one or two.
        for x in 0..wide {
            let (house, along) = (x / 34, x % 34);
            let roof = 6 + (hash2(house as u32, 0x4057) % 7) as i32;
            let up = if along > 27 { 3 } else { roof + (7 - (along - 13).abs() / 2).max(0) };
            p.rect(x0 + x, y0 + tall - up, 1, up, [6, 8, 18]);
            if along == 8 && hash2(house as u32, 0x11).is_multiple_of(3) {
                p.rect(x0 + x, y0 + tall - 7, 3, 3, AMBER);
            }
        }
        p.frame(x0 - 1, y0 - 1, wide + 2, tall + 2, EDGE_DARK);
        // Which way it comes from and goes, at the ends of its way.
        let (from, to) = (compass(pass.from.round() as u16), compass(pass.to.round() as u16));
        let (at_left, at_right) = if rightward { (&from, &to) } else { (&to, &from) };
        SMALL_BOLD.shadowed(p, at_left, x0 + 6, ground - 22, if rightward { AMBER } else { LABEL }, SHADOW);
        SMALL_BOLD.right(p, at_right, x0 + wide - 6, ground - 22, if rightward { LABEL } else { AMBER }, Some(SHADOW));
        // What to do about it, in four columns.
        let tank = tank.map_or("--".to_string(), |u| format!("{}%", u.round() as i64));
        let cells = [(t::OVER_LOOK, from.clone()), (t::OVER_FOR, t::OVER_MINUTES.with(&[("n", &pass.minutes())])), (t::OVER_UP, format!("{}°", pass.high.round() as i64)), (t::OVER_TANK, tank)];
        let column = (PW as i32 - 24) / 4;
        for (i, (label, value)) in cells.iter().enumerate() {
            let middle = 12 + column * i as i32 + column / 2;
            let (face, said, down) = LABEL_TEXT.to_fit(label.t(), column as usize - 6);
            face.centred(p, &said, middle, 208 + down, LABEL, None);
            let (face, said, down) = FIGURE.to_fit(value, column as usize - 6);
            face.centred(p, &said, middle, 224 + down, if i == 0 { AMBER } else { WHITE }, Some(SHADOW));
        }
        p.rect(16, 249, PW as i32 - 32, 1, RULE);
        let verdict = match clouded {
            Some(true) => t::OVER_CLOUDED,
            Some(false) => t::OVER_CLEAR,
            None => t::OVER_UNSAID,
        };
        let (face, said, down) = TEXT_BOLD.to_fit(verdict.t(), PW - 32);
        face.centred(p, &said, PW as i32 / 2, 260 + down, AMBER, None);
    }

    fn pane_hood(&mut self, w: &Weather) {
        let Some(today) = w.daily.first().cloned() else { return };
        // The hood's corners: today's, give or take, as THC makes it out. None of them's a real place.
        const OFF: [(i32, i32); 6] = [(0, 0), (2, 1), (-1, -2), (3, 2), (-2, -3), (1, 0)];
        let names = [t::HOOD, t::HOOD_1, t::HOOD_2, t::HOOD_3, t::HOOD_4, t::HOOD_5];
        let skies = [today.sky, today.sky, worse(today.sky), today.sky, better(today.sky), worse(today.sky)];
        for (i, name) in names.iter().enumerate() {
            let y = 36 + i as i32 * 41;
            self.draw_icon(true, skies[i], true, 36, 12, y + 2);
            let p = &mut self.next;
            // The name and the sky, and the high and the low in the last two columns of the pane's right.
            let (lo_at, hi_at) = (PW as i32 - 14, PW as i32 - 74);
            let (fit_face, fit_said, fit_down) = SMALL_BOLD.to_fit(&name.t().to_uppercase(), (hi_at - 56 - 50) as usize);
            fit_face.shadowed(p, &fit_said, 56, y + 6 + fit_down, WHITE, SHADOW);
            let (fit_face, fit_said, fit_down) = TINY.to_fit(sky_name(skies[i], true), (hi_at - 56 - 50) as usize);
            fit_face.draw(p, &fit_said, 56, y + 23 + fit_down, LABEL);
            let (hi, lo) = (format!("{}°", today.high + OFF[i].0), format!("{}°", today.low + OFF[i].1));
            FIGURE.right(p, &hi, hi_at, y + 11, WHITE, Some(SHADOW));
            FIGURE.right(p, &lo, lo_at, y + 11, LABEL, Some(SHADOW));
            if i < 5 {
                p.rect(14, y + 39, PW as i32 - 28, 1, RULE);
            }
        }
    }

    fn pane_bulletin(&mut self, w: &Weather, i: usize) {
        let Some(a) = w.alerts.get(i).or(w.alerts.first()) else { return };
        let color = alert_color(a);
        let p = &mut self.next;
        p.bevel(4, BODY_Y + 4, PW as i32 - 8, PH as i32 - BODY_Y - 8, 3, (color, mix(color, INK, 0.5)));
        let mut y = 44;
        for line in HEADING.wrap(&a.event.to_uppercase(), PW - 120).iter().take(2) {
            HEADING.shadowed(p, line, 18, y, color, SHADOW);
            y += 20;
        }
        y += 6;
        for line in TEXT.wrap(&a.headline, PW - 120).iter().take(6) {
            TEXT.draw(p, line, 18, y, WHITE);
            y += 17;
        }
        if let Some(ends) = a.ends {
            y += 6;
            let when = format!("{} {}", day_name(ends, w.utc_offset), time_of(ends, w.utc_offset, w.units, true));
            TEXT_BOLD.draw(p, &t::UNTIL.with(&[("when", &when)]), 18, y, AMBER);
        }
        hazard(p, PW as i32 - 58, 60, 70, color);
        let (fit_face, fit_said, fit_down) = LABEL_TEXT.to_fit(&t::SEVERITY.with(&[("level", &a.severity.to_uppercase())]), PW - 40);
        fit_face.draw(p, &fit_said, 18, 228 + fit_down, LABEL);
        let (fit_face, fit_said, fit_down) = LABEL_TEXT.to_fit(t::BULLETIN_FROM.t(), PW - 40);
        fit_face.draw(p, &fit_said, 18, 244 + fit_down, LABEL);
        let (fit_face, fit_said, fit_down) = TEXT_BOLD.to_fit(t::STAY_SAFE.t(), PW - 40);
        fit_face.shadowed(p, &fit_said, 18, 264 + fit_down, Paint::Down([255, 230, 120], AMBER), SHADOW);
    }
}

/// How long until the feed of a box in `phase` next moves, in ms: its crawl's next step on the forecast's clock; and as often, in
/// the box's other screens.
pub(super) fn step_due(phase: Phase) -> i64 {
    match phase {
        Phase::Forecast(t) => CRAWL_STEP - t.rem_euclid(CRAWL_STEP),
        _ => CRAWL_STEP,
    }
}

/// A bar lit from above: `(light, mid, dark)`, the light at the top going to the mid by half way down, and to the dark at the foot;
/// a line of light along its top.
fn glossy(p: &mut Pic, x: i32, y: i32, w: i32, h: i32, (light, mid, dark): (Rgb, Rgb, Rgb)) {
    let half = (h * 9 / 20).max(1);
    p.vgradient(x, y, w, half, light, mid);
    p.vgradient(x, y + half, w, h - half, mid, dark);
    p.rect(x, y, w, 1, mix(light, [255, 255, 255], 0.5));
}

/// The crawl's bar, edge to edge from `x`, `w` wide: its color, a little lit at its top and darker at its foot.
fn crawl_bar(p: &mut Pic, x: i32, w: i32, color: Rgb) {
    let (y, h) = (if p.h == CRAWL.h { 0 } else { CRAWL.y as i32 }, CRAWL.h as i32);
    p.vgradient(x, y, w, h, mix(color, [255, 255, 255], 0.12), mix(color, [0, 0, 0], 0.25));
    p.rect(x, y, w, 1, mix(color, [255, 255, 255], 0.35));
}

/// A four-pointed star, the logo's (logo.rs), round (`cx`, `cy`), `r` to its points: smooth, blue from its top left.
fn star(p: &mut Pic, cx: f32, cy: f32, r: f32) {
    let points = logo::star_points(cx, cy, r);
    for y in (cy - r - 1.0) as i32..=(cy + r + 1.0) as i32 {
        for x in (cx - r - 1.0) as i32..=(cx + r + 1.0) as i32 {
            let (is_in, d) = logo::inside(&points, (x as f32 + 0.5, y as f32 + 0.5));
            let signed = if is_in { -d } else { d };
            let a = (0.5 - signed).clamp(0.0, 1.0);
            if a > 0.0 {
                let along = ((x as f32 - cx + r) + (y as f32 - cy + r)) / (4.0 * r);
                let edge = ((signed + 1.6) / 1.2).clamp(0.0, 1.0);
                p.blend(x, y, mix(mix([110, 176, 250], LOGO_BLUE, along * 1.3), [4, 22, 72], edge), a);
            }
        }
    }
}

/// The radar map's places, each a dot with its name.
fn radar_places(p: &mut Pic) {
    for (i, (u, v)) in [(0.45f32, 0.5f32), (0.2, 0.25), (0.78, 0.3), (0.3, 0.78)].iter().enumerate() {
        let (x, y) = (MAP.x as i32 + (u * MAP.w as f32) as i32, MAP.y as i32 + (v * MAP.h as f32) as i32);
        p.rect(x - 2, y - 2, 5, 5, WHITE);
        p.frame(x - 3, y - 3, 7, 7, INK);
        let name = [t::HOOD, t::HOOD_1, t::HOOD_2, t::HOOD_3][i].t();
        TINY.shadowed(p, &name.to_uppercase(), x + 7, y - 4, WHITE, INK);
    }
}

/// A warning sign: a triangle `side` across, its top at (`cx`, `top`), in `color`, with an outline and a mark in it; smooth.
fn hazard(p: &mut Pic, cx: i32, top: i32, side: i32, color: Rgb) {
    let tall = side as f32 * 0.87;
    let points = [(cx as f32, top as f32), (cx as f32 + side as f32 / 2.0, top as f32 + tall), (cx as f32 - side as f32 / 2.0, top as f32 + tall)];
    let ink = text_on(color);
    let mark = if ink == INK { INK } else { WHITE };
    for y in top - 2..top + tall as i32 + 3 {
        for x in cx - side / 2 - 2..=cx + side / 2 + 2 {
            let (is_in, d) = logo::inside(&points, (x as f32 + 0.5, y as f32 + 0.5));
            let signed = if is_in { -d } else { d };
            let a = (0.5 - signed).clamp(0.0, 1.0);
            if a > 0.0 {
                let fill = mix(mix(color, WHITE, 0.25), mix(color, INK, 0.15), (y - top) as f32 / tall);
                p.blend(x, y, if signed > -3.0 { INK } else { fill }, a);
            }
        }
    }
    let unit = (side / 14).max(1);
    p.rect(cx - unit, top + (tall * 0.34) as i32, 2 * unit + 1, (tall * 0.34) as i32, mark);
    p.rect(cx - unit, top + (tall * 0.76) as i32, 2 * unit + 1, 2 * unit + 1, mark);
}

/// A sky one worse: a cloud more, or wetter.
fn worse(sky: Sky) -> Sky {
    match sky {
        Sky::Clear => Sky::MostlyClear,
        Sky::MostlyClear => Sky::PartlyCloudy,
        Sky::PartlyCloudy => Sky::Cloudy,
        Sky::Cloudy => Sky::Drizzle,
        Sky::Drizzle | Sky::Showers => Sky::Rain,
        Sky::Rain => Sky::HeavyRain,
        Sky::HeavyRain => Sky::Thunder,
        Sky::Snow | Sky::SnowShowers => Sky::HeavySnow,
        s => s,
    }
}

/// And one better.
fn better(sky: Sky) -> Sky {
    match sky {
        Sky::MostlyClear => Sky::Clear,
        Sky::PartlyCloudy => Sky::MostlyClear,
        Sky::Cloudy => Sky::PartlyCloudy,
        Sky::Drizzle | Sky::Fog => Sky::Cloudy,
        Sky::Rain | Sky::Showers => Sky::Drizzle,
        Sky::HeavyRain => Sky::Rain,
        Sky::Thunder => Sky::HeavyRain,
        Sky::HeavySnow => Sky::Snow,
        Sky::Snow => Sky::SnowShowers,
        s => s,
    }
}

/// The moon's phase at `at` (seconds since 1970): its name, and how far round it is (0 new, 0.5 full).
fn moon_tonight(at: i64) -> (&'static str, f32) {
    // A new moon: 2000-01-06 18:14 UTC; and how long one month of it is, in days.
    const NEW: f64 = 947_182_440.0;
    const MONTH: f64 = 29.530_588_853;
    let age = (((at as f64 - NEW) / 86_400.0).rem_euclid(MONTH) / MONTH) as f32;
    let names = [t::MOON_NEW, t::MOON_WAXING_CRESCENT, t::MOON_FIRST_QUARTER, t::MOON_WAXING_GIBBOUS, t::MOON_FULL, t::MOON_WANING_GIBBOUS, t::MOON_LAST_QUARTER, t::MOON_WANING_CRESCENT];
    (names[((age * 8.0 + 0.5) as usize) % 8].t(), age)
}

/// The space station, small, with its middle at (`cx`, `cy`): its truss, its wings either side, its modules, and a glint.
fn station(p: &mut Pic, cx: i32, cy: i32) {
    for r in (1..10).rev() {
        for (dx, dy) in [(r, 0), (-r, 0), (0, r), (0, -r)] {
            p.blend(cx + dx, cy + dy, WHITE, 0.06 * (10 - r) as f32);
        }
    }
    p.rect(cx - 11, cy, 23, 1, [214, 218, 226]);
    for side in [-11, -7, 6, 10] {
        p.rect(cx + side, cy - 5, 2, 4, [214, 158, 66]);
        p.rect(cx + side, cy + 2, 2, 4, [214, 158, 66]);
    }
    p.rect(cx - 1, cy - 3, 3, 7, WHITE);
}

/// The moon, `r` round at (`cx`, `cy`), lit as it is `age` of the way round; its edge smooth.
fn moon_disc(p: &mut Pic, cx: i32, cy: i32, r: i32, age: f32) {
    let k = (age * std::f32::consts::TAU).cos();
    for y in -r - 1..=r + 1 {
        for x in -r - 1..=r + 1 {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            let cover = (r as f32 + 0.5 - (fx * fx + fy * fy).sqrt()).clamp(0.0, 1.0);
            if cover <= 0.0 {
                continue;
            }
            let half = ((r * r) as f32 - fy * fy).max(0.0).sqrt();
            let lit = if age < 0.5 { fx > k * half } else { fx < -k * half };
            // Lit, it's shaded as a ball is, from its top left.
            let shade = 1.0 - ((fx + fy) / (2.0 * r as f32) + 0.5).clamp(0.0, 1.0) * 0.3;
            let color = if lit { mix([150, 146, 120], [250, 246, 210], shade) } else { [40, 44, 70] };
            p.blend(cx + x, cy + y, color, cover);
        }
    }
}

/// Frame `k` of a radar loop over `map`, at (`x`, `y`) on `p`.
fn paint_loop(p: &mut Pic, map: &Pic, radar: &Loop, k: usize, x: i32, y: i32) {
    p.put(map, x, y);
    let levels = if radar.snow[k] { &SNOW_LEVELS } else { &RAIN_LEVELS };
    let frame = &radar.levels[k];
    for row in 0..radar.h {
        for col in 0..radar.w {
            let l = frame[row * radar.w + col];
            if l > 0 {
                p.blend(x + col as i32, y + row as i32, levels[(l - 1) as usize], 0.8);
            }
        }
    }
}

#[cfg(test)]
impl Feed {
    /// The pane it has up, if it's on the programme.
    pub(super) fn pane_shown(&self) -> Option<usize> {
        self.pane_at.map(|(i, _)| i)
    }

    /// What the plate shows.
    pub(super) fn plate_shown(&self) -> Option<Strip> {
        self.plate_at
    }

    /// What it's showing, as far as which of the box's screens goes: None on the programme.
    pub(super) fn scene_shown(&self) -> Option<Scene> {
        match self.mode {
            Mode::Programme => None,
            Mode::Other(s, _) => Some(s),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn feed_with(w: Weather) -> (Feed, Arc<Weather>) {
        (Feed::new(), Arc::new(w))
    }

    fn drawn(f: &mut Feed, w: &Arc<Weather>, now: i64) -> bool {
        f.draw(now, Phase::Forecast(now), Some((w.clone(), false)))
    }

    /// Every pane of the programme, the fixture's weather (and its bulletins) on them, each as raw RGB in `PMS_THC_PANES` (a folder),
    /// for looking at; with `PMS_FONTS_OFF`, in THC's round letters, as it was before Windows' faces. Nothing without the folder.
    #[test]
    #[ignore = "writes pictures, for looking at"]
    fn panes_preview() {
        let Some(dir) = std::env::var_os("PMS_THC_PANES").map(std::path::PathBuf::from) else { return };
        if std::env::var_os("PMS_FONTS_OFF").is_some() {
            crate::feed::fonts::off();
        }
        let (mut f, w) = feed_with(Weather::fixture());
        drawn(&mut f, &w, 0);
        let mut at = 0;
        for (i, pane) in f.panes.clone().into_iter().enumerate() {
            drawn(&mut f, &w, at + pane.holds() / 2);
            let rgb: Vec<u8> = f.pixels().chunks(4).flat_map(|p| [p[2], p[1], p[0]]).collect();
            std::fs::write(dir.join(format!("pane-{i}.rgb")), rgb).unwrap();
            at += pane.holds() + TRANSITION;
        }
        // The station's again, with nothing in its way and the tank known.
        let clear = Weather { hourly: w.hourly.iter().map(|h| Hour { sky: Sky::Clear, ..h.clone() }).collect(), ..Weather::fixture() };
        f.next.px.as_chunks_mut::<4>().0.fill([72, 18, 14, 255]);
        f.pane_over(&clear, Some(63.0));
        let rgb: Vec<u8> = f.next.px.chunks(4).flat_map(|p| [p[2], p[1], p[0]]).collect();
        println!("{} {}", f.next.w, f.next.h);
        std::fs::write(dir.join("over-clear.rgb"), rgb).unwrap();
    }

    #[test]
    fn the_first_frame_is_all_of_it_and_after_that_only_what_moves() {
        let (mut f, w) = feed_with(Weather::fixture());
        assert!(drawn(&mut f, &w, 0));
        assert_eq!(f.dirty(), [FULL]);
        // A 60th on: the crawl a pixel, and nothing of the panel.
        assert!(drawn(&mut f, &w, 17));
        assert!(f.dirty().contains(&CRAWL_WORDS), "{:?}", f.dirty());
        assert!(!f.dirty().contains(&PANEL));
        // Nothing new in the same 60th.
        assert!(!drawn(&mut f, &w, 18));
        assert_eq!(step_due(Phase::Forecast(CRAWL_STEP + 1)), CRAWL_STEP - 1);
    }

    #[test]
    fn the_panes_go_round_and_the_bulletin_comes_first_when_there_is_one() {
        let w = Weather::fixture();
        let list = panes(&w, 1);
        assert_eq!(list[0], Pane::Bulletin(0));
        for p in [Pane::Now, Pane::Local(0), Pane::Week, Pane::Hourly, Pane::Radar, Pane::Over, Pane::Almanac, Pane::Hood] {
            assert!(list.contains(&p), "{p:?}");
        }
        let calm = Weather { alerts: Vec::new(), ..Weather::fixture() };
        assert!(!panes(&calm, 1).iter().any(|p| matches!(p, Pane::Bulletin(_))));
        // A place with nothing but the conditions: just those.
        let bare = Weather { hourly: Vec::new(), daily: Vec::new(), alerts: Vec::new(), text: Vec::new(), over: None, ..Weather::fixture() };
        assert_eq!(panes(&bare, 0), [Pane::Now]);
        // And the station, if it's to go over it.
        assert_eq!(panes(&Weather { over: calm.over, ..bare }, 0), [Pane::Now, Pane::Over]);
    }

    #[test]
    fn when_it_goes_over_is_said_as_a_day_and_a_time_where_the_place_is() {
        let w = Weather::fixture();
        let (pass, noon) = w.over.unwrap();
        assert_eq!(over_when(&w, pass.begins, noon), format!("{} 7:42 {}", t::TONIGHT.t(), t::PM.t()));
        // Before dawn tomorrow; and once it's past midnight, that's today.
        let dawn = noon + 17 * 3600 + 20 * 60;
        assert_eq!(over_when(&w, dawn, noon), format!("{} 5:20 {}", t::TOMORROW.t(), t::AM.t()));
        assert_eq!(over_when(&w, dawn, noon + 13 * 3600), format!("{} 5:20 {}", t::TODAY.t(), t::AM.t()));
        // Its sky's as the forecast has it for that hour; an hour it says nothing of is nothing known.
        let sky = |sky: Sky| Weather { hourly: vec![Hour { at: pass.highest / 3600 * 3600, sky, ..Default::default() }], ..Weather::fixture() };
        assert_eq!([Sky::Clear, Sky::PartlyCloudy, Sky::Cloudy, Sky::Rain].map(|s| pass.clouded(&sky(s))), [Some(false), Some(false), Some(true), Some(true)]);
        assert_eq!(pass.clouded(&Weather { hourly: Vec::new(), ..Weather::fixture() }), None);
    }

    #[test]
    fn a_change_of_pane_redraws_the_panel_and_holding_still_does_not() {
        let (mut f, w) = feed_with(Weather { alerts: Vec::new(), ..Weather::fixture() });
        drawn(&mut f, &w, 0);
        let hold = f.panes[0].holds();
        drawn(&mut f, &w, hold - 100);
        assert!(!f.dirty().contains(&PANEL), "held");
        drawn(&mut f, &w, hold + TRANSITION / 2);
        assert!(f.dirty().contains(&PANEL), "going to the next");
        drawn(&mut f, &w, hold + TRANSITION + 50);
        assert!(f.dirty().contains(&PANEL), "the next, whole");
        let before = f.frame.px.clone();
        drawn(&mut f, &w, hold + TRANSITION + 2000);
        assert!(!f.dirty().contains(&PANEL));
        assert_ne!(before, f.frame.px, "the crawl moved");
    }

    #[test]
    fn the_made_up_forecast_is_69_and_raining_and_every_pane_draws() {
        let w = made_up(1_764_446_400);
        assert_eq!(w.current.as_ref().map(|c| c.temp), Some(69));
        assert!(w.alerts.is_empty() && w.text.len() == 4);
        let (mut f, w) = feed_with(w);
        let mut t = 0;
        drawn(&mut f, &w, 0);
        let cycle = f.cycle();
        while t < cycle {
            drawn(&mut f, &w, t);
            t += 97;
        }
    }

    #[test]
    fn every_text_fits_the_letters_in_every_language() {
        for language in 0..crate::lang::LANGUAGES.len() {
            for id in t::all() {
                // What's filled in is checked where it's from.
                let said: String = id.of(language).split('{').enumerate().map(|(i, part)| if i == 0 { part } else { part.split_once('}').map_or(part, |(_, rest)| rest) }).collect();
                assert!(super::super::sans::has_all(&said), "{} [thc] {}: {said:?} has a letter the font hasn't", crate::lang::LANGUAGES[language].code, id.key());
            }
        }
        assert_eq!(t::DAYS.t().split_whitespace().count(), 7);
        assert_eq!(t::MONTHS.t().split_whitespace().count(), 12);
        assert_eq!(t::COMPASS.t().split_whitespace().count(), 16);
    }

    #[test]
    fn every_crawl_item_fits_its_slot_with_room_for_its_dot_in_every_language() {
        for language in 0..crate::lang::LANGUAGES.len() {
            for id in t::all().filter(|id| id.key().starts_with("crawl_") || id.key() == "made_up") {
                let said = id.of(language);
                let (wide, room) = (TEXT.width(said), (super::super::crawl::slot_for(said) * 60 / 1000) as usize);
                assert!(wide + 30 <= room, "{}: {said:?} is {wide} wide in a slot of {room}", crate::lang::LANGUAGES[language].code);
            }
        }
    }

    #[test]
    fn the_wind_comes_from_where_the_compass_says() {
        assert_eq!(compass(0), word(t::COMPASS, 0));
        assert_eq!(compass(225), word(t::COMPASS, 10));
        assert_eq!(compass(359), word(t::COMPASS, 0));
    }

    #[test]
    fn the_moon_is_new_then_full() {
        assert_eq!(moon_tonight(947_182_440).0, t::MOON_NEW.t());
        assert_eq!(moon_tonight(947_182_440 + 14 * 86_400 + 18 * 3600).0, t::MOON_FULL.t());
    }

    #[test]
    fn the_radar_is_wetter_when_rain_is_likelier() {
        let wet = |chance: u8| {
            let w = Weather { hourly: (0..8).map(|h| Hour { at: h * 3600, precip_chance: chance, sky: Sky::Rain, ..Default::default() }).collect(), ..Weather::fixture() };
            simulate(&w, 100, 60).levels.iter().map(|f| f.iter().filter(|l| **l > 0).count()).sum::<usize>()
        };
        assert_eq!(wet(0), 0);
        assert!(wet(30) < wet(90), "{} {}", wet(30), wet(90));
    }

    #[test]
    fn the_crash_shows_on_the_feed_too_and_the_programme_comes_back_whole() {
        let (mut f, w) = feed_with(Weather::fixture());
        drawn(&mut f, &w, 0);
        assert!(f.draw(100, Phase::Post(2000), Some((w.clone(), false))));
        assert!(!f.draw(110, Phase::Post(2000), Some((w.clone(), false))), "the same screen: nothing new");
        assert!(f.draw(200, Phase::Blue(10), Some((w.clone(), false))));
        assert!(f.frame.px.chunks(4).all(|p| [p[2], p[1], p[0]] == super::super::BLUE_SCREEN));
        assert!(drawn(&mut f, &w, 300));
        assert_eq!(f.dirty(), [FULL], "back to the programme: all of it");
        let lit = (RUNDOWN.x..RUNDOWN.x + RUNDOWN.w).any(|x| matches!(f.frame.get(x, RUNDOWN.y + RUNDOWN.h / 2), [r, g, b] if r > 200 && g > 180 && b < 140));
        assert!(lit, "the list under the panel, the pane that's up lit");
        assert!(f.draw(400, Phase::Boot(500), Some((w.clone(), false))));
        assert!(f.draw(450, Phase::Boot(550), Some((w.clone(), false))), "the logo turns");
        assert!(f.dirty()[0].h < FEED_H, "only the gray, where it turns");
    }

    #[test]
    fn the_programme_is_laid_out_inside_the_safe_areas() {
        // Every box and every word's place is title safe; only the bars run out to the edges.
        for r in [PLATE, PLATE_WORDS, CLOCK, NOW, MINI, MINI_MAP, TAG, PANEL, RUNDOWN, CRAWL_WORDS, LINE, MUSIC] {
            assert!(SAFE.holds(r), "{r:?}");
        }
        assert_eq!((CRAWL.x, CRAWL.w, LDL.x, LDL.w, LDL.bottom()), (0, FEED_W, 0, FEED_W, FEED_H), "the bars bleed");
        // And nothing's drawn with words outside it: the frame's edges, outside the safe area, are only the sky and the bars.
        let (mut f, w) = feed_with(Weather::fixture());
        for t in [0, 12_000, 30_000] {
            drawn(&mut f, &w, t);
        }
        let base = f.base.px.clone();
        for y in 0..FEED_H {
            for x in 0..FEED_W {
                let outside = !SAFE.holds(Rect::new(x, y, 1, 1));
                let crawl_bar = (CRAWL.y..CRAWL.bottom()).contains(&y);
                if outside && !crawl_bar {
                    let i = (y * FEED_W + x) * 4;
                    assert_eq!(f.frame.px[i..i + 3], base[i..i + 3], "drawn on at {x},{y}");
                }
            }
        }
    }
}
