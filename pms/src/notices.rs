//! What PimpMyShell tells you itself: the rare troubles that need you, as cards of its own in the taskbar's toast
//! deck. A click on one explains, briefly, with the fix a button away. Where there's no deck (toasts off in the
//! config, the stock taskbar), a Windows notification says it instead.
//!
//! - Notification access is off: toasts can't come to the taskbar (they stay Windows'). Again every 5 minutes
//!   until it's on, or until you choose Windows' notifications (which turns `[toasts]` off: `enabled = false`).
//! - pms.toml didn't load (at the start, or a save since): once for each such save.
//! - Toasts couldn't start for another reason: once.
//! - ROCK draws in software because the graphics card's OpenGL fell over as it started (`rock_software`): each time it falls
//!   back, and once in a run of the daemon while that lasts, when ROCK first starts so.
//!
//! The rest has its own way: the watchdog giving up tells you with a Windows notification (the taskbar is stock by
//! then), as software update does when a version is ready or didn't install.

use std::path::Path;
use std::time::{Duration, Instant};

use crate::lang::notices as t;

/// How often a notice that lasts (notification access) comes again.
pub const AGAIN: Duration = Duration::from_secs(5 * 60);
/// Cards of our own take ids from here up, far above the notification platform's (which count up from 1), and
/// below `u32::MAX` (the id `toast show` takes without one).
const FIRST_ID: u32 = 0xFFF0_0000;
/// The sample cards (`Sample`) take the ids from here, one for each kind: ours too (`Notices::is_ours`), far above any a notice
/// will ever get, and far below the ones the TAP gives a card shown without one, which count down from `u32::MAX`.
const SAMPLE_ID: u32 = 0xFFFF_0000;

#[derive(Clone)]
pub struct Notice {
    /// What it's about: a newer notice with the same key takes the place of the old one.
    pub key: &'static str,
    /// The card's lines.
    pub title: String,
    pub body: String,
    /// The explanation a click opens: a heading over a few short paragraphs.
    pub heading: String,
    pub detail: String,
    /// The fix: a button's label, and what it opens (a URI or a file).
    pub fix: Option<(&'static str, String)>,
    /// A second button, "Keep Windows notifications": the taskbar's toasts off, so the notice is over too.
    pub keep_native: bool,
    /// Another thing to do about it, as `fix` is: a button's label, and what it does.
    pub also: Option<(&'static str, String)>,
    /// It's PTV telling you (Number One's news, say), not PimpMyShell: its card has PTV's logo, and PTV's style if the
    /// settings give it one (`[toasts] ptv_style`).
    pub ptv: bool,
    /// The card of PTV's own that it comes on, if the settings have PTV's cards their own way (`[toasts] ptv_style =
    /// "space"`): the TAP's `style=`, "ptv-fill" (the sea rises) or "ptv-drain" (it falls). scene.rs there.
    pub scene: Option<&'static str>,
    /// A picture of who it's about, for the card to show round where its logo would be, the logo small beside the name: a
    /// favorite's own, on the card that says they're live (twatch/faces.rs).
    pub face: Option<std::path::PathBuf>,
    /// What a click opens, in place of an explanation: there's nothing to explain.
    pub opens: Option<String>,
    /// A file to show in File Explorer, with a button of its own.
    pub reveal: Option<String>,
    /// One line on what to do, for where there's only a Windows notification to say it.
    pub hint: String,
    /// While it lasts, it comes again this often; None: once.
    pub again: Option<Duration>,
    /// Up for the toasts' usual time (`[toasts] duration_ms`), not Windows' long one: news with nothing to do about it.
    /// PTV's two (`scene`) have times of their own instead (`ptv_went_ms`, `ptv_flushed_ms`: daemon.rs's `front_ms`).
    pub brief: bool,
}

/// What the notices about Windows' own notification service are known by.
pub const SERVICE: &str = "notification service";

/// What the news of favorites going live is known by.
pub const FAVORITE_LIVE: &str = "favorite live";

/// Favorites that have just gone live, best first. There's nothing to do about it, so a click goes to the first one's channel.
/// `face`: the first one's own picture, if there's one to show.
pub fn favorite_live(handles: &[String], face: Option<std::path::PathBuf>) -> Notice {
    debug_assert!(!handles.is_empty());
    let title = match handles {
        [one] => t::LIVE_ONE.with(&[("one", one)]),
        [one, two] => t::LIVE_TWO.with(&[("one", one), ("two", two)]),
        [one, rest @ ..] => t::LIVE_MORE.with(&[("one", one), ("n", &rest.len())]),
        [] => String::new(),
    };
    Notice {
        key: FAVORITE_LIVE,
        title,
        body: t::LIVE_BODY.t().into(),
        heading: String::new(),
        detail: String::new(),
        fix: None,
        keep_native: false,
        also: None,
        ptv: false,
        scene: None,
        face,
        opens: handles.first().map(|h| format!("https://www.twitch.tv/{h}")),
        reveal: None,
        hint: t::LIVE_HINT.t().into(),
        again: None,
        brief: true,
    }
}

/// Memory is low, and the console would have gone, but it has a game someone's been playing.
pub fn console_spared() -> Notice {
    Notice {
        key: "console spared",
        title: t::SPARED_TITLE.t().into(),
        body: t::SPARED_BODY.t().into(),
        heading: t::SPARED_HEADING.t().into(),
        detail: t::SPARED_DETAIL.t().into(),
        fix: None,
        keep_native: false,
        also: None,
        ptv: false,
        scene: None,
        face: None,
        opens: None,
        reveal: None,
        hint: t::SPARED_BODY.t().into(),
        again: None,
        brief: false,
    }
}

/// What the news of ATTRACT stopping is known by. A key that starts `pimpbox ` is the PIMPBOX's (`Notice::pimpbox`).
pub const ATTRACT_STOPPED: &str = "pimpbox attract";

/// What the news of the station going over your house is known by.
const ISS_OVER: &str = "iss over";

impl Notice {
    /// It's the PIMPBOX telling you (ATTRACT's stopped), not PimpMyShell: its card has the PIMPBOX's name and mark on it, as
    /// PTV's has PTV's. By its key, `pimpbox ...`.
    pub fn pimpbox(&self) -> bool {
        self.key.starts_with("pimpbox ")
    }

    /// The logs say nothing of it, not even that it came: when the station goes over a house says about where the house is, and what comes
    /// from the shop says what was bought there.
    pub fn unlogged(&self) -> bool {
        [ISS_OVER, CLAIM, METERS_READ, MILES].contains(&self.key)
    }
}

/// ATTRACT has stopped going round the PIMPBOX's games, as somebody played (`played`) or picked a game: the console says so over
/// its picture, and this in the taskbar. `game` is what's in the console now, which stays. Only its key brings ATTRACT back, which
/// the explanation says.
pub fn attract_stopped(played: bool, game: &str) -> Notice {
    let body = if played { t::ATTRACT_PLAYED.with(&[("game", &game)]) } else { t::ATTRACT_PICKED.with(&[("game", &game)]) };
    Notice {
        key: ATTRACT_STOPPED,
        title: t::ATTRACT_TITLE.t().into(),
        body,
        heading: t::ATTRACT_HEADING.t().into(),
        detail: t::ATTRACT_DETAIL.t().into(),
        fix: None,
        keep_native: false,
        also: None,
        ptv: false,
        scene: None,
        face: None,
        opens: None,
        reveal: None,
        hint: t::ATTRACT_HINT.t().into(),
        again: None,
        brief: true,
    }
}

/// What the news of the internet being back is known by.
pub const CABLE_BACK: &str = "internet back";

/// The internet's back, after `seconds`: how long it was out and, if it was found, what was wrong.
pub fn cable_back(seconds: i64, why: Option<crate::outage::Why>) -> Notice {
    use crate::outage::Why;
    let minutes = (seconds + 30) / 60;
    let long = match minutes {
        ..2 => t::CABLE_MINUTE.t().to_string(),
        2..60 => t::CABLE_MINUTES.with(&[("n", &minutes)]),
        _ => t::CABLE_HOURS.with(&[("h", &(minutes / 60)), ("m", &(minutes % 60))]),
    };
    let was = why.map(|w| {
        match w {
            Why::Cable => t::CABLE_WAS_CABLE,
            Why::Wifi => t::CABLE_WAS_WIFI,
            Why::Address => t::CABLE_WAS_ADDRESS,
            Why::Router => t::CABLE_WAS_ROUTER,
            Why::SignIn => t::CABLE_WAS_SIGN_IN,
            Why::Dns => t::CABLE_WAS_DNS,
            Why::Theirs => t::CABLE_WAS_THEIRS,
        }
        .t()
    });
    let body = t::CABLE_BODY.with(&[("long", &long)]);
    Notice {
        key: CABLE_BACK,
        title: t::CABLE_TITLE.t().into(),
        body: was.map_or_else(|| body.clone(), |was| format!("{body} {was}")),
        heading: t::CABLE_HEADING.t().into(),
        detail: t::CABLE_DETAIL.t().into(),
        fix: None,
        keep_native: false,
        also: None,
        ptv: false,
        scene: None,
        face: None,
        opens: None,
        reveal: None,
        hint: t::CABLE_HINT.t().into(),
        again: None,
        brief: true,
    }
}

/// What the news of ROCK drawing in software is known by: the PIMPBOX's, by its key. A newer fall takes the place of an older.
pub const ROCK_SOFTWARE: &str = "pimpbox rock software";
/// Where having ROCK try the graphics card again is the fix.
const ROCK_TRY_CARD: &str = "pms:rock-try-card";

/// A time in seconds since 1970, as Windows says it where you are (with the date, if it isn't today).
fn when(at: std::time::SystemTime) -> String {
    crate::local_time(at.duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()))
}

/// ROCK draws in software because the graphics card's OpenGL fell over as it started (rock::fallback): until the console starts
/// again, after one fall, or for a week, after two within one. A click explains, with a button that has the next start try the
/// card, and one to the settings, on ROCK's page; where it fell over in its sandbox, it says switching that off may help.
pub fn rock_software(f: &crate::rock::Fallback) -> Notice {
    let (since, until) = (when(f.since), when(f.until));
    let words: [(&str, &dyn std::fmt::Display); 2] = [("since", &since), ("until", &until)];
    let (body, detail) = if f.once { (t::ROCK_SOFTWARE_ONCE_BODY, t::ROCK_SOFTWARE_ONCE_DETAIL) } else { (t::ROCK_SOFTWARE_WEEK_BODY, t::ROCK_SOFTWARE_WEEK_DETAIL) };
    let mut detail = detail.with(&words);
    if f.sandboxed {
        detail.push_str("\n\n");
        detail.push_str(t::ROCK_SOFTWARE_SANDBOXED.t());
    }
    Notice {
        key: ROCK_SOFTWARE,
        title: t::ROCK_SOFTWARE_TITLE.t().into(),
        body: body.with(&words),
        heading: t::ROCK_SOFTWARE_HEADING.t().into(),
        detail,
        fix: Some((t::ROCK_TRY_CARD.t(), ROCK_TRY_CARD.into())),
        keep_native: false,
        also: Some((t::OPEN_SETTINGS.t(), format!("{SETTINGS_ON}rock"))),
        ptv: false,
        scene: None,
        face: None,
        opens: None,
        reveal: None,
        hint: t::ROCK_SOFTWARE_HINT.t().into(),
        again: None,
        brief: false,
    }
}

/// What the first claim for a meteor's known by.
pub const CLAIM: &str = "claim";

/// And the meter reader's card, and the station's tank's miles.
pub const METERS_READ: &str = "meters-read";
pub const MILES: &str = "tank-miles";

/// The first claim's been paid, for whoever bought cover on the shopping channel (shop/). The rest are told of there.
pub fn claim() -> Notice {
    use crate::lang::shop as t;
    from_the_shop(CLAIM, t::CLAIM_TITLE.t().into(), t::CLAIM_TEXT.t().into())
}

/// Something that was bought there has news: said once, and there's nothing to do about it.
pub(crate) fn from_the_shop(key: &'static str, title: String, body: String) -> Notice {
    Notice {
        key,
        title,
        hint: body.clone(),
        body,
        heading: String::new(),
        detail: String::new(),
        fix: None,
        keep_native: false,
        also: None,
        ptv: false,
        scene: None,
        face: None,
        opens: None,
        reveal: None,
        again: None,
        brief: true,
    }
}

/// What the microwave's DING is known by, and what a click on it does: takes out what's done (the daemon, microwave/mod.rs).
pub const MICROWAVE: &str = "microwave";
pub const MICROWAVE_OPEN: &str = "pms:microwave";

/// The microwave's done, as `title` and `body` say, with a picture of what came out: up to three times for each thing that's been in it.
pub fn microwave(title: &str, body: &str, plate: Option<std::path::PathBuf>) -> Notice {
    Notice {
        key: MICROWAVE,
        title: title.into(),
        body: body.into(),
        heading: title.into(),
        detail: body.into(),
        fix: None,
        keep_native: false,
        also: None,
        ptv: false,
        scene: None,
        face: plate,
        opens: Some(MICROWAVE_OPEN.into()),
        reveal: None,
        hint: t::MICROWAVE_HINT.t().into(),
        again: None,
        brief: false,
    }
}

/// What the news of PimpMyShell's own updates is known by. Upgrayedd brings it: his card has his name, him and his plate on it.
pub const UPGRAYEDD: &str = "upgrayedd";
/// What a click on it does when there's a version to install: asks, as the tray's menu does (tray.rs).
pub const UPGRAYEDD_OPEN: &str = "pms:install";

/// What he has to say, each about a version.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Upgrayedd<'a> {
    /// It's downloaded and verified.
    Ready(&'a str),
    /// It's in place beside this one, and takes over by itself once nobody would notice; or when it's clicked.
    Waiting(&'a str),
    /// It took over, didn't work here, and this one's back.
    WentBack { version: &'a str, settings: bool },
    /// It's out, and this copy can't install it.
    Out(&'a str),
    /// It didn't install the last time.
    Stuck(&'a str),
    /// The newest there is, on the latest channel or on stable, and this one's it: a check that was asked for.
    UpToDate { newest: &'a str, latest: bool },
    /// It's this one, since just now.
    Been(&'a str),
}

pub fn upgrayedd(news: Upgrayedd) -> Notice {
    use crate::lang::{daemon as says, update as u};
    let have = crate::version::CURRENT;
    // In a Windows notification, where that's all there is, it's said plainly: there's nobody on it to say it.
    let mut fix = None;
    let (title, body, hint, opens) = match news {
        Upgrayedd::Ready(version) => (says::READY_TITLE.with(&[("version", &version)]), u::HIS_READY.t().into(), says::READY_TEXT.t().into(), Some(UPGRAYEDD_OPEN.to_string())),
        Upgrayedd::Waiting(version) => (u::HIS_WAITING_TITLE.with(&[("version", &version)]), u::HIS_WAITING.t().into(), u::HIS_WAITING_HINT.t().into(), Some(UPGRAYEDD_OPEN.to_string())),
        Upgrayedd::WentBack { version, settings } => {
            let hint = if settings { u::HIS_WENT_BACK_SETTINGS } else { u::HIS_WENT_BACK_HINT };
            // What a click says: that all's as it was, and where what's been changed since is. The page is a button away.
            fix = Some((u::HIS_WENT_BACK_LOOK.t(), crate::update::release_page(version)));
            (u::HIS_WENT_BACK_TITLE.with(&[("version", &version)]), u::HIS_WENT_BACK.with(&[("have", &have)]), hint.with(&[("have", &have), ("version", &version)]), None)
        }
        Upgrayedd::Out(version) => (says::AVAILABLE_TITLE.with(&[("version", &version)]), u::HIS_OUT.t().into(), says::AVAILABLE_TEXT.t().into(), Some(crate::update::release_page(version))),
        Upgrayedd::Stuck(version) => (says::NOT_INSTALLED_TITLE.with(&[("version", &version)]), u::HIS_STUCK.t().into(), says::STUCK_TEXT.t().into(), Some(crate::update::release_page(version))),
        Upgrayedd::UpToDate { newest, latest } => {
            let plainly = if latest { says::UP_TO_DATE_LATEST } else { says::UP_TO_DATE_STABLE };
            (says::UP_TO_DATE_TITLE.t().into(), u::HIS_UP_TO_DATE.with(&[("have", &have)]), plainly.with(&[("have", &have), ("version", &newest)]), None)
        }
        Upgrayedd::Been(version) => (u::HIS_BEEN_TITLE.with(&[("version", &version)]), u::HIS_BEEN.t().into(), u::HIS_BEEN_HINT.t().into(), Some(crate::update::release_page(version))),
    };
    Notice {
        key: UPGRAYEDD,
        heading: title.clone(),
        detail: hint.clone(),
        title,
        body,
        fix,
        keep_native: false,
        also: None,
        ptv: false,
        scene: None,
        face: None,
        opens,
        reveal: None,
        hint,
        again: None,
        brief: matches!(news, Upgrayedd::UpToDate { .. }),
    }
}

/// What NOVIDEO's nag is known by, and what a click on it opens: NOVIDEO's window (the daemon opens it, novideo.rs).
pub const NOVIDEO: &str = "novideo missing";
pub const NOVIDEO_OPEN: &str = "pms:novideo";

/// Jetsung Wang's interview has started on a TV, and his jacket reflects the missing texture (novideo.rs): each time it starts,
/// while it does. A click brings NOVIDEO's window back.
pub fn novideo_missing() -> Notice {
    Notice {
        key: NOVIDEO,
        title: t::NOVIDEO_TITLE.t().into(),
        body: t::NOVIDEO_BODY.t().into(),
        heading: t::NOVIDEO_TITLE.t().into(),
        detail: t::NOVIDEO_BODY.t().into(),
        fix: None,
        keep_native: false,
        also: None,
        ptv: false,
        scene: None,
        face: None,
        opens: Some(NOVIDEO_OPEN.into()),
        reveal: None,
        hint: t::NOVIDEO_HINT.t().into(),
        again: None,
        brief: false,
    }
}

/// What the news of the PIMPBOX's achievements is known by: the PIMPBOX's, by its key.
pub const ACHIEVEMENTS: &str = "pimpbox achievements";

/// Achievements of the PIMPBOX's unlocked (achievements.rs): one, its points, name and what it asked; or several, their names and
/// their points in all. The console says each over its picture too. A click explains, and opens the settings where they're listed:
/// the game's page, if they're all one game's, else the PIMPBOX's.
pub fn achievements(unlocked: &[&crate::achievements::Def]) -> Notice {
    use crate::lang::achievements as a;
    let points: u32 = unlocked.iter().map(|d| d.points).sum();
    let (title, body) = match unlocked {
        [one] => (a::CARD_ONE.t().to_string(), a::CARD_ONE_BODY.with(&[("points", &one.points), ("name", &one.name.t()), ("about", &one.about.t())])),
        _ => {
            let names: Vec<&str> = unlocked.iter().map(|d| d.name.t()).collect();
            let names = match names.split_last() {
                Some((last, rest)) if !rest.is_empty() => a::CARD_AND.with(&[("list", &rest.join(", ")), ("last", last)]),
                _ => names.concat(),
            };
            (a::CARD_MORE.with(&[("n", &unlocked.len())]), a::CARD_MORE_BODY.with(&[("names", &names), ("points", &crate::achievements::amount(points))]))
        }
    };
    let page = match unlocked.first().map(|d| d.game) {
        Some(game) if game != crate::achievements::Game::Pimpbox && unlocked.iter().all(|d| d.game == game) => game.key(),
        _ => "pimpbox",
    };
    Notice {
        key: ACHIEVEMENTS,
        title,
        body,
        heading: a::CARD_HEADING.t().into(),
        detail: a::CARD_DETAIL.t().into(),
        fix: Some((a::CARD_SEE.t(), format!("{SETTINGS_ON}{page}"))),
        keep_native: false,
        also: None,
        ptv: false,
        scene: None,
        face: None,
        opens: None,
        reveal: None,
        hint: a::CARD_HINT.t().into(),
        again: None,
        brief: true,
    }
}

/// The ISS has emptied its urine tank, down to `level` percent: Number One saw it (channel 37), and you asked to be told.
/// Somebody on the station's gone: the tank's up `by`, to `level`.
pub fn iss_went(level: f32, by: f32) -> Notice {
    let (level, by) = (level.round() as i64, (by.round() as i64).max(1));
    Notice {
        key: "iss went",
        title: t::ISS_WENT_TITLE.t().into(),
        body: t::ISS_WENT_BODY.with(&[("by", &by), ("level", &level)]),
        heading: t::ISS_WENT_HEADING.t().into(),
        detail: t::ISS_WENT_DETAIL.with(&[("by", &by), ("level", &level)]),
        fix: None,
        keep_native: false,
        also: None,
        ptv: true,
        scene: Some("ptv-fill"),
        face: None,
        opens: None,
        reveal: None,
        hint: t::ISS_FLUSHED_HINT.t().into(),
        again: None,
        brief: true,
    }
}

pub fn iss_flushed(level: f32) -> Notice {
    let level = level.round() as i64;
    Notice {
        key: "iss flushed",
        title: t::ISS_FLUSHED_TITLE.t().into(),
        body: t::ISS_FLUSHED_BODY.with(&[("level", &level)]),
        heading: t::ISS_FLUSHED_HEADING.t().into(),
        detail: t::ISS_FLUSHED_DETAIL.with(&[("level", &level)]),
        fix: None,
        keep_native: false,
        also: None,
        ptv: true,
        scene: Some("ptv-drain"),
        face: None,
        opens: None,
        reveal: None,
        hint: t::ISS_FLUSHED_HINT.t().into(),
        again: None,
        brief: false,
    }
}

/// The station's about to go over your house, where you can see it (iss/passes.rs): which way to look, and how full the tank going over
/// is.
pub fn iss_over(over: &crate::studio::Over) -> Notice {
    let round = ((over.from.rem_euclid(360.0) / 22.5).round() as usize) % 16;
    let way = crate::lang::thc::COMPASS.t().split_whitespace().nth(round).unwrap_or_default().to_string();
    let (minutes, high) = (over.minutes, over.high.round() as i64);
    let tank = over.tank.map(|t| t.round() as i64);
    let words: [(&str, &dyn std::fmt::Display); 4] = [("way", &way), ("minutes", &minutes), ("high", &high), ("tank", &tank.unwrap_or_default())];
    Notice {
        key: ISS_OVER,
        title: t::ISS_OVER_TITLE.t().into(),
        body: if tank.is_some() { t::ISS_OVER_BODY.with(&words) } else { t::ISS_OVER_BODY_UNHEARD.with(&words) },
        heading: t::ISS_OVER_HEADING.t().into(),
        detail: t::ISS_OVER_DETAIL.with(&words),
        fix: None,
        keep_native: false,
        also: None,
        ptv: true,
        scene: Some("ptv-over"),
        face: None,
        opens: None,
        reveal: None,
        hint: t::ISS_FLUSHED_HINT.t().into(),
        again: None,
        // Up for as long as it takes to get to a window.
        brief: false,
    }
}

/// A sample card, for seeing how a kind of card looks without waiting for one (the settings' Test buttons, `pms card`): the
/// daemon shows it as it does any other card (`daemon::sample_card` asks it to), for as long as the settings give notifications
/// (PTV's for as long as they give PTV's news of its kind).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sample {
    /// The plain card.
    Standard,
    /// The gold one, with the rings the settings give it.
    Pimped,
    /// PTV's own, a window on space: somebody went, and the sea rises.
    Went,
    /// And the tank's flushed: the sea drains.
    Flushed,
    /// And it's about to go over your house: the station crosses the card.
    Over,
}

impl Sample {
    pub const ALL: [Sample; 5] = [Sample::Standard, Sample::Pimped, Sample::Went, Sample::Flushed, Sample::Over];

    /// What it's called on the command line, and in the name of the event that asks the daemon for it.
    pub fn name(self) -> &'static str {
        match self {
            Sample::Standard => "standard",
            Sample::Pimped => "pimped",
            Sample::Went => "ptv-fill",
            Sample::Flushed => "ptv-drain",
            Sample::Over => "ptv-over",
        }
    }

    pub fn from_name(name: &str) -> Option<Sample> {
        Sample::ALL.into_iter().find(|kind| kind.name() == name)
    }

    /// The TAP's `style=` for it, whatever styles the settings give cards: none is the plain card.
    pub fn style(self) -> &'static str {
        if self == Sample::Standard { "" } else { self.name() }
    }

    /// One of PTV's cards: it has PTV's name and logo on it, not PimpMyShell's.
    pub fn ptv(self) -> bool {
        matches!(self, Sample::Went | Sample::Flushed | Sample::Over)
    }

    /// Its card's id, the same every time: one asked for again takes the place of the one that's up.
    pub fn id(self) -> u32 {
        SAMPLE_ID + self as u32
    }

    /// What its card says, a title and a body: PTV's in the words of the real news, with figures the tank could have.
    pub fn words(self) -> (String, String) {
        match self {
            Sample::Standard => (t::SAMPLE_TITLE.t().into(), t::SAMPLE_STANDARD_BODY.t().into()),
            Sample::Pimped => (t::SAMPLE_TITLE.t().into(), t::SAMPLE_PIMPED_BODY.t().into()),
            Sample::Went => {
                let n = iss_went(43.0, 2.0);
                (n.title, n.body)
            }
            Sample::Flushed => {
                let n = iss_flushed(4.0);
                (n.title, n.body)
            }
            Sample::Over => {
                let n = iss_over(&crate::studio::Over { minutes: 5, from: 293.0, high: 71.0, tank: Some(63.0) });
                (n.title, n.body)
            }
        }
    }
}

/// Where restarting one of PimpMyShell's programs is the fix (`leak`): followed by `once` or `always`, and the process's
/// number.
const END_LEAK: &str = "pms:end-leak:";

/// So many bytes, in gigabytes to one place.
fn gigabytes(bytes: u64) -> String {
    format!("{:.1}", bytes as f64 / (1u64 << 30) as f64)
}

/// One of PimpMyShell's programs is holding far more memory than it needs (leaks.rs). What to do about it is for you to
/// choose: restart it, or have that done by itself from now on. The settings window is yours to close: nothing's offered.
pub fn leak(found: &crate::leaks::Leak) -> Notice {
    let ours_to_end = !found.program.eq_ignore_ascii_case("pms-gui.exe") && !found.program.eq_ignore_ascii_case("pms.exe");
    let target = |how: &str| format!("{END_LEAK}{how}:{}", found.pid);
    let words = [("program", found.program.clone()), ("gigabytes", gigabytes(found.bytes)), ("usual", gigabytes(found.usual))];
    let words: Vec<(&str, &dyn std::fmt::Display)> = words.iter().map(|(key, value)| (*key, value as &dyn std::fmt::Display)).collect();
    Notice {
        key: "leak",
        title: t::LEAK_TITLE.with(&words),
        body: t::LEAK_BODY.t().into(),
        heading: t::LEAK_HEADING.with(&words),
        detail: if ours_to_end { t::LEAK_DETAIL } else { t::LEAK_DETAIL_SETTINGS }.with(&words),
        fix: ours_to_end.then(|| (t::LEAK_FIX.t(), target("once"))),
        keep_native: false,
        also: ours_to_end.then(|| (t::LEAK_ALWAYS.t(), target("always"))),
        ptv: false,
        scene: None,
        face: None,
        opens: None,
        reveal: None,
        hint: t::LEAK_HINT.t().into(),
        again: None,
        brief: false,
    }
}

/// One of PimpMyShell's programs was holding far more memory than it needs, and was restarted, as the settings say to.
pub fn leak_ended(found: &crate::leaks::Leak) -> Notice {
    let words = [("program", found.program.clone()), ("gigabytes", gigabytes(found.bytes))];
    let words: Vec<(&str, &dyn std::fmt::Display)> = words.iter().map(|(key, value)| (*key, value as &dyn std::fmt::Display)).collect();
    Notice {
        key: "leak",
        title: t::LEAK_ENDED_TITLE.with(&words),
        body: t::LEAK_ENDED_BODY.with(&words),
        heading: t::LEAK_ENDED_TITLE.with(&words),
        detail: t::LEAK_ENDED_DETAIL.with(&words),
        fix: Some((t::SAVE_REPORT.t(), REPORT.to_string())),
        keep_native: false,
        also: None,
        ptv: false,
        scene: None,
        face: None,
        opens: None,
        reveal: None,
        hint: t::LEAK_ENDED_BODY.with(&words),
        again: None,
        brief: false,
    }
}

/// Windows' own notification service is writing or holding far more than notifications need (leaks.rs): said, with the
/// figures, and a report offered, as PimpMyShell asks things of it and may be part of why.
pub fn service_busy(busy: &crate::leaks::Busy) -> Notice {
    let words: [(&str, &dyn std::fmt::Display); 3] = [("megabytes", &(busy.wrote >> 20)), ("holds", &(busy.holds >> 20)), ("arrived", &busy.arrived)];
    Notice {
        key: SERVICE,
        title: t::SERVICE_TITLE.t().into(),
        body: if busy.wrote > crate::leaks::WROTE_MUCH { t::SERVICE_BODY } else { t::SERVICE_BODY_HOLDS }.with(&words),
        heading: t::SERVICE_HEADING.t().into(),
        detail: t::SERVICE_DETAIL.with(&words),
        fix: Some((t::SAVE_REPORT.t(), REPORT.to_string())),
        keep_native: false,
        also: None,
        ptv: false,
        scene: None,
        face: None,
        opens: None,
        reveal: None,
        hint: t::SERVICE_HINT.t().into(),
        again: None,
        brief: false,
    }
}

/// Windows' own notification service held far too much memory (leaks.rs), and was ended: Windows has started another, or, which it
/// shouldn't come to, hasn't.
pub fn service_restarted(restarted: &crate::leaks::Restarted) -> Notice {
    let held = gigabytes(restarted.held);
    let words: [(&str, &dyn std::fmt::Display); 2] = [("gigabytes", &held), ("times", &restarted.times)];
    let (title, body, detail) = if restarted.back {
        (t::SERVICE_RESTARTED_TITLE, t::SERVICE_RESTARTED_BODY, if restarted.times > 1 { t::SERVICE_RESTARTED_AGAIN } else { t::SERVICE_RESTARTED_DETAIL })
    } else {
        (t::SERVICE_LOST_TITLE, t::SERVICE_LOST_BODY, t::SERVICE_LOST_DETAIL)
    };
    Notice {
        key: SERVICE,
        title: title.t().into(),
        body: body.with(&words),
        heading: title.t().into(),
        detail: detail.with(&words),
        fix: Some((t::SAVE_REPORT.t(), REPORT.to_string())),
        keep_native: false,
        also: None,
        ptv: false,
        scene: None,
        face: None,
        opens: None,
        reveal: None,
        hint: body.with(&words),
        again: None,
        brief: false,
    }
}

/// What a notice's button for a leak says to do (`END_LEAK`'s rest): which process, and whether always.
fn leak_asked(rest: &str) -> Option<(u32, bool)> {
    let (how, pid) = rest.split_once(':')?;
    Some((pid.parse().ok()?, match how {
        "once" => false,
        "always" => true,
        _ => return None,
    }))
}

/// Where a restart of Explorer is the fix.
const RESTART_EXPLORER: &str = "pms:restart-explorer";

/// Explorer is holding `taps` of ours and `megabytes` of memory. Restarting it is for you to choose: this only says so.
pub fn explorer_heavy(taps: usize, megabytes: u64) -> Notice {
    Notice {
        key: "explorer",
        title: t::EXPLORER_TITLE.t().into(),
        body: t::EXPLORER_BODY.t().into(),
        heading: t::EXPLORER_HEADING.t().into(),
        detail: t::EXPLORER_DETAIL.with(&[("taps", &taps), ("megabytes", &megabytes)]),
        fix: Some((t::EXPLORER_FIX.t(), RESTART_EXPLORER.into())),
        keep_native: false,
        also: None,
        ptv: false,
        scene: None,
        face: None,
        opens: None,
        reveal: None,
        hint: t::EXPLORER_HINT.t().into(),
        again: None,
        brief: false,
    }
}

/// The name of the file at `path`, or `otherwise`.
fn file_name(path: &Path, otherwise: &str) -> String {
    path.file_name().map_or(otherwise.into(), |n| n.to_string_lossy().into_owned())
}

/// After the first few of a list, how many more there are, on a line of its own: or nothing.
fn and_more(more: usize, gap: &str) -> String {
    if more > 0 { format!("{gap}{}", t::AND_MORE.with(&[("n", &more)])) } else { String::new() }
}

/// Lines of the watchlist at `path` that can't be channels: skipped, and the rest are in use.
pub fn watchlist(path: &Path, bad: &[(usize, String)]) -> Notice {
    let name = file_name(path, t::WATCHLIST_NAME.t());
    let lines: Vec<String> = bad.iter().take(6).map(|(n, text)| t::LINE.with(&[("n", n), ("text", text)])).collect();
    let lines = format!("{}{}", lines.join("\n"), and_more(bad.len().saturating_sub(lines.len()), "\n"));
    Notice {
        key: "watchlist",
        title: t::WATCHLIST_TITLE.t().into(),
        body: t::WATCHLIST_BODY.with(&[("name", &name)]),
        heading: t::PROBLEM_IN.with(&[("name", &name)]),
        detail: t::WATCHLIST_DETAIL.with(&[("lines", &lines)]),
        fix: Some((t::WATCHLIST_FIX.t(), path.display().to_string())),
        keep_native: false,
        also: None,
        ptv: false,
        scene: None,
        face: None,
        opens: None,
        reveal: Some(path.display().to_string()),
        hint: t::FIX_AND_SAVE.with(&[("name", &name)]),
        again: None,
        brief: false,
    }
}

/// Where the settings window opens on a page of its own: this, then the page's tag.
const SETTINGS_ON: &str = "pms:settings:";

/// Settings in the file at `path` that couldn't be used (`config.issues`): each back to its default, or left out, and the rest
/// loaded. Said once for each time the file changes and still has some, as an update can bring them about as easily as a slip.
pub fn settings_issues(path: &Path, issues: &[String]) -> Notice {
    let name = file_name(path, "pms.toml");
    let said: Vec<String> = issues.iter().take(6).map(|e| crate::problem::Problem::of(path, e).words()).collect();
    let said = format!("{}{}", said.join("\n\n"), and_more(issues.len().saturating_sub(said.len()), "\n\n"));
    let page = issues.first().map_or("general", |e| crate::config::settings_page(&crate::config::issue_setting(e)));
    Notice {
        key: "settings issues",
        title: t::ISSUES_TITLE.t().into(),
        body: t::ISSUES_BODY.with(&[("name", &name)]),
        heading: t::ISSUES_HEADING.with(&[("name", &name)]),
        detail: t::ISSUES_DETAIL.with(&[("issues", &said)]),
        fix: Some((t::OPEN_SETTINGS.t(), format!("{SETTINGS_ON}{page}"))),
        keep_native: false,
        also: None,
        ptv: false,
        scene: None,
        face: None,
        opens: None,
        reveal: Some(path.display().to_string()),
        hint: t::ISSUES_HINT.t().into(),
        again: None,
        brief: false,
    }
}

/// The settings file at `path` is from a newer PimpMyShell (config.rs, `newer`): it loaded, as far as this one knows it, but this
/// one won't save over it.
pub fn newer_settings(path: &Path) -> Notice {
    let name = file_name(path, "pms.toml");
    Notice {
        key: "newer settings",
        title: t::NEWER_TITLE.t().into(),
        body: t::NEWER_BODY.with(&[("name", &name)]),
        heading: t::NEWER_HEADING.with(&[("name", &name)]),
        detail: t::NEWER_DETAIL.with(&[("name", &name)]),
        fix: None,
        keep_native: false,
        also: None,
        ptv: false,
        scene: None,
        face: None,
        opens: None,
        reveal: Some(path.display().to_string()),
        hint: t::NEWER_HINT.t().into(),
        again: None,
        brief: false,
    }
}

/// The network settings' file at `path` won't load, so nothing goes online: there's no knowing whether a proxy was wanted, and
/// going without one might be what mustn't happen.
pub fn network_settings(path: &Path, error: &str) -> Notice {
    let name = file_name(path, "pms-network.toml");
    let problem = crate::problem::Problem::of(path, error).words();
    Notice {
        key: "network",
        title: t::NETWORK_TITLE.with(&[("name", &name)]),
        body: t::NETWORK_BODY.t().into(),
        heading: t::PROBLEM_IN.with(&[("name", &name)]),
        detail: t::NETWORK_DETAIL.with(&[("problem", &problem)]),
        fix: Some((t::OPEN_FILE.t(), path.display().to_string())),
        keep_native: false,
        also: None,
        ptv: false,
        scene: None,
        face: None,
        opens: None,
        reveal: Some(path.display().to_string()),
        hint: t::NETWORK_HINT.with(&[("name", &name)]),
        again: None,
        brief: false,
    }
}

/// Toasts can't come to the taskbar: Windows doesn't let apps read notifications.
pub fn notification_access() -> Notice {
    Notice {
        key: "notification access",
        title: t::TOASTS_TITLE.t().into(),
        body: t::ACCESS_BODY.t().into(),
        heading: t::ACCESS_HEADING.t().into(),
        detail: t::ACCESS_DETAIL.t().into(),
        fix: Some((t::ACCESS_FIX.t(), "ms-settings:privacy-notifications".into())),
        keep_native: true,
        also: None,
        ptv: false,
        scene: None,
        face: None,
        opens: None,
        reveal: None,
        hint: t::ACCESS_HINT.t().into(),
        again: Some(AGAIN),
        brief: false,
    }
}

/// Where a newer Streamlink is got: the fix that opens the settings.
const TWATCH_SETTINGS: &str = "pms:twatch";

/// Streamlink couldn't open a live channel, and there's a newer one. Nothing's been fetched: it's new code from elsewhere, so
/// it's for you to say, knowing what's been checked and what hasn't. `have` is the Streamlink there is, which whoever raises
/// this has just compared against.
pub fn newer_streamlink(version: &str, have: &str) -> Notice {
    Notice {
        key: "streamlink",
        title: t::NEWER_STREAMLINK_TITLE.with(&[("version", &version)]),
        body: t::NEWER_STREAMLINK_BODY.t().into(),
        heading: t::NEWER_STREAMLINK_HEADING.with(&[("version", &version)]),
        detail: t::NEWER_STREAMLINK_DETAIL.with(&[("have", &have), ("url", &crate::streamlink::URL)]),
        fix: Some((t::TWATCH_SETTINGS.t(), TWATCH_SETTINGS.into())),
        keep_native: false,
        also: None,
        ptv: false,
        scene: None,
        face: None,
        opens: None,
        reveal: None,
        hint: t::NEWER_STREAMLINK_HINT.with(&[("version", &version)]),
        again: None,
        brief: false,
    }
}

/// A favorite is live and a set would play it, but Streamlink isn't here. Once, and again only after Streamlink has been here and
/// gone (twatch/mod.rs): the set itself says so for as long as it lasts.
pub fn no_streamlink() -> Notice {
    Notice {
        key: "streamlink",
        title: t::NO_STREAMLINK_TITLE.t().into(),
        body: t::NO_STREAMLINK_BODY.t().into(),
        heading: t::NO_STREAMLINK_HEADING.t().into(),
        detail: t::NO_STREAMLINK_DETAIL.with(&[("url", &crate::streamlink::URL)]),
        fix: Some((t::TWATCH_SETTINGS.t(), TWATCH_SETTINGS.into())),
        keep_native: false,
        also: None,
        ptv: false,
        scene: None,
        face: None,
        opens: None,
        reveal: None,
        hint: t::NO_STREAMLINK_HINT.t().into(),
        again: None,
        brief: false,
    }
}

/// Part of PimpMyShell (`file`, from parts.rs) isn't beside the rest, so what needs it can't work.
pub fn missing_part(file: &'static str) -> Notice {
    let dir = crate::parts::path(file).and_then(|p| p.parent().map(crate::shown)).unwrap_or_default();
    let without = crate::parts::without(file);
    let with: &[(&str, &dyn std::fmt::Display)] = &[("file", &file), ("without", &without), ("dir", &dir)];
    Notice {
        key: file,
        title: t::MISSING_TITLE.t().into(),
        body: t::MISSING_BODY.with(with),
        heading: t::MISSING_HEADING.with(with),
        detail: t::MISSING_DETAIL.with(with),
        fix: Some((t::MISSING_FIX.t(), crate::update::RELEASES_PAGE.into())),
        keep_native: false,
        also: None,
        ptv: false,
        scene: None,
        face: None,
        opens: None,
        reveal: crate::parts::path("pmsd.exe").map(|p| p.display().to_string()),
        hint: t::MISSING_HINT.with(with),
        again: None,
        brief: false,
    }
}

/// The last run of the daemon stopped without being asked to (lastrun.rs), at `time` (as Windows says the time), of `cause` if
/// it's known (`pmsd.exe, 0xC0000005`, `daemon.rs:2050`): it's running again, and the log says what it was doing. Once.
pub fn stopped_unexpectedly(time: &str, cause: Option<&str>) -> Notice {
    let cause = cause.map(|c| format!("\n\n{}", t::CRASHED_CAUSE.with(&[("cause", &c)]))).unwrap_or_default();
    Notice {
        key: "stopped unexpectedly",
        title: t::CRASHED_TITLE.with(&[("time", &time)]),
        body: t::CRASHED_BODY.t().into(),
        heading: t::CRASHED_HEADING.t().into(),
        detail: t::CRASHED_DETAIL.with(&[("time", &time), ("cause", &cause)]),
        fix: Some((t::OPEN_LOG.t(), pms_tap::logfile::Log::Daemon.path().display().to_string())),
        keep_native: false,
        also: None,
        ptv: false,
        scene: None,
        face: None,
        opens: None,
        reveal: None,
        hint: t::CRASHED_HINT.t().into(),
        again: None,
        brief: false,
    }
}

/// Where a report goes: the fix that isn't a file or a page, but `save_report`.
const REPORT: &str = "pms:report";
/// A new issue, for a report to be attached to.
const NEW_ISSUE: &str = "https://github.com/bungholesurfers/PimpMyShell/issues/new";

/// Something that should work didn't (`what`, a sentence), more than once: we can't fix it from here, but whoever made
/// this can, with a report. Said plainly, and with what's in the report, so that sending it is an informed choice.
pub fn problem(what: &str, error: &str) -> Notice {
    Notice {
        key: "problem",
        title: what.to_string(),
        body: t::PROBLEM_BODY.t().into(),
        heading: t::PROBLEM_HEADING.t().into(),
        detail: t::PROBLEM_DETAIL.with(&[("what", &what), ("error", &error)]),
        fix: Some((t::SAVE_REPORT.t(), REPORT.to_string())),
        keep_native: false,
        also: None,
        ptv: false,
        scene: None,
        face: None,
        opens: None,
        reveal: None,
        hint: t::PROBLEM_HINT.t().into(),
        again: None,
        brief: false,
    }
}

/// Saves a report on the config at `config` and shows it in File Explorer. Every way to a report ends here, so this is
/// where its owner hears what posting it means, and GitHub opens only if they choose it.
pub fn save_report(config: &Path) {
    match crate::system::write_report(config) {
        Ok(file) => {
            crate::log(format!("report saved: {}", file.display()));
            let _ = pms_spawn::apart(|| std::process::Command::new("explorer.exe").arg("/select,").arg(&file).spawn());
            if wants_to_post() {
                let _ = crate::toasts::open(NEW_ISSUE);
            }
        }
        Err(e) => crate::log(format!("couldn't save a report: {e}")),
    }
}

/// id Software's licence for the shareware episode, and whether it's agreed to. Nothing is fetched otherwise. The licence is as
/// id Software wrote it, in English, whatever language the rest is in.
pub fn accepts_shareware_license() -> bool {
    crate::tray::explain(t::SHAREWARE_HEADING.t(), &reflowed(crate::wads::SHAREWARE_LICENSE), &[t::SHAREWARE_AGREE.t()]).is_some()
}

/// ROCK's data's licence, Creative Commons' BY-NC-SA 4.0, under what its port's README says of whose it is and where it's from,
/// and whether it's agreed to. Nothing is fetched otherwise. Both in English, as they're written, whatever language the rest is
/// in; the licence as plain text, without the marks its file has for headings and bold, which change no word of it.
pub fn accepts_rock_license() -> bool {
    let plain: String = crate::rock::LICENSE.replace("**", "").lines().map(|l| l.trim_start_matches('#').trim_start()).collect::<Vec<_>>().join("\n");
    let text = format!("{}\n\n{}\n\n{}", crate::rock::LEGAL, crate::rock::PORT, reflowed(&plain));
    crate::tray::explain(t::ROCK_HEADING.t(), &text, &[t::ROCK_AGREE.t()]).is_some()
}

/// `text` with each paragraph on one line, for a window to wrap: a text wrapped for a terminal, as a license is, breaks raggedly
/// in a window of any other width. Every word stays, and so do the paragraphs, as runs of non-blank lines.
fn reflowed(text: &str) -> String {
    let paragraphs: Vec<String> = text
        .replace("\r\n", "\n")
        .split("\n\n")
        .map(|p| p.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" "))
        .filter(|p| !p.is_empty())
        .collect();
    paragraphs.join("\n\n")
}

/// What posting a report means, and whether to go ahead.
pub fn wants_to_post() -> bool {
    crate::tray::explain(t::POST_HEADING.t(), t::POST_TEXT.t(), &[t::POST_OPEN.t()]).is_some()
}

/// What PimpMyShell works with, in the README.
const SUPPORTED: &str = "https://github.com/bungholesurfers/PimpMyShell#what-it-works-with";

/// Something else runs the taskbar (`name`, if we know it), so there's nothing for us to hook. Nothing's wrong, and
/// nothing we can do: this one's said kindly, and a little jive.
pub fn taskbar_replaced(name: Option<&str>) -> Notice {
    let (who, running, way_back) = match name {
        Some(n) => (n.to_string(), t::REPLACED_RUNNING.with(&[("name", &n)]), t::REPLACED_WAY_BACK.with(&[("name", &n)])),
        None => (t::REPLACED_SOMEONE.t().to_string(), t::REPLACED_RUNNING_UNKNOWN.t().to_string(), t::REPLACED_WAY_BACK_UNKNOWN.t().to_string()),
    };
    Notice {
        key: "taskbar replaced",
        title: t::REPLACED_TITLE.with(&[("who", &who)]),
        body: t::REPLACED_BODY.t().into(),
        heading: t::REPLACED_HEADING.t().into(),
        detail: t::REPLACED_DETAIL.with(&[("running", &running), ("way_back", &way_back)]),
        fix: Some((t::REPLACED_FIX.t(), SUPPORTED.to_string())),
        keep_native: false,
        also: None,
        ptv: false,
        scene: None,
        face: None,
        opens: None,
        reveal: None,
        hint: t::REPLACED_HINT.with(&[("way_back", &way_back)]),
        again: None,
        brief: false,
    }
}

/// The taskbar wouldn't take a toast: notifications went back to Windows, so that none go missing. `around`: what else
/// changes the taskbar here, which may well be why.
pub fn toasts_refused(error: &str, around: &[&str]) -> Notice {
    let why = if around.is_empty() {
        String::new()
    } else {
        let others = around.join(&format!(" {} ", t::AND.t()));
        format!("{}\n\n", t::REFUSED_WHY.with(&[("others", &others)]))
    };
    Notice {
        key: "toasts",
        title: t::TOASTS_TITLE.t().into(),
        body: t::REFUSED_BODY.t().into(),
        heading: t::POPUPS_HEADING.t().into(),
        detail: t::REFUSED_DETAIL.with(&[("why", &why), ("error", &error)]),
        fix: Some((t::SAVE_REPORT.t(), REPORT.to_string())),
        keep_native: false,
        also: None,
        ptv: false,
        scene: None,
        face: None,
        opens: None,
        reveal: None,
        hint: t::REFUSED_HINT.t().into(),
        again: None,
        brief: false,
    }
}

/// Toasts couldn't start, for a reason other than notification access.
pub fn toasts_failed(error: &str) -> Notice {
    Notice {
        key: "toasts",
        title: t::TOASTS_TITLE.t().into(),
        body: t::FAILED_BODY.t().into(),
        heading: t::POPUPS_HEADING.t().into(),
        detail: t::FAILED_DETAIL.with(&[("error", &error)]),
        fix: None,
        keep_native: false,
        also: None,
        ptv: false,
        scene: None,
        face: None,
        opens: None,
        reveal: None,
        hint: t::FAILED_HINT.t().into(),
        again: None,
        brief: false,
    }
}

/// The config at `path` didn't load. `kept`: the taskbar keeps the one that last did; otherwise PimpMyShell started
/// without one (a stock taskbar).
pub fn config(path: &Path, error: &str, kept: bool) -> Notice {
    let name = file_name(path, "pms.toml");
    let problem = crate::problem::Problem::of(path, error);
    let error = problem.words();
    let now = if kept { t::CONFIG_KEPT.t() } else { t::CONFIG_STOCK.t() };
    Notice {
        key: "config",
        title: t::CONFIG_TITLE.t().into(),
        body: t::CONFIG_BODY.with(&[("now", &now)]),
        heading: t::PROBLEM_IN.with(&[("name", &name)]),
        detail: t::CONFIG_DETAIL.with(&[("now", &now), ("error", &error)]),
        fix: Some((t::CONFIG_FIX.t(), path.display().to_string())),
        keep_native: false,
        also: None,
        ptv: false,
        scene: None,
        face: None,
        opens: None,
        reveal: Some(path.display().to_string()),
        hint: t::CONFIG_HINT.with(&[("now", &now), ("name", &name)]),
        again: None,
        brief: false,
    }
}

/// The notices raised and not cleared, and when each is due on screen.
#[derive(Default)]
pub struct Notices {
    list: Vec<Raised>,
    ids: u32,
}

struct Raised {
    notice: Notice,
    id: u32,
    due: Option<Instant>,
}

impl Notices {
    /// Raise `n`: on screen at once, unless the same notice is already up (then it keeps its turn). News (`brief`: a favorite's
    /// gone live, the tank's been flushed) is never the same notice twice: it's told every time it's raised.
    pub fn raise(&mut self, n: Notice) {
        self.raise_in(n, Duration::ZERO);
    }

    /// Raise `n` to come on screen after `delay`, unless it's cleared by then (a save that only half-wrote the
    /// config, say, then the rest).
    pub fn raise_in(&mut self, n: Notice, delay: Duration) {
        let due = Some(Instant::now() + delay);
        if let Some(r) = self.list.iter_mut().find(|r| r.notice.key == n.key) {
            // News has no explanation to tell one from the next by, so the second favorite to go live in a run of the daemon was
            // taken for the first one again, and never told.
            if n.brief || r.notice.detail != n.detail {
                r.notice = n;
                r.due = due;
            }
            return;
        }
        let id = FIRST_ID + self.ids;
        self.ids += 1;
        self.list.push(Raised { notice: n, id, due });
    }

    /// It's over (the config loaded, access was given).
    pub fn clear(&mut self, key: &str) {
        self.list.retain(|r| r.notice.key != key);
    }

    /// The card of the notice about `key`, on screen or not.
    pub fn card_of(&self, key: &str) -> Option<u32> {
        self.list.iter().find(|r| r.notice.key == key).map(|r| r.id)
    }

    /// Whether the notice about `key` is still to come on screen: raised, and not shown yet (Windows is holding notifications
    /// back, or the loop hasn't got to it).
    pub fn is_waiting(&self, key: &str) -> bool {
        self.list.iter().any(|r| r.notice.key == key && r.due.is_some())
    }

    pub fn is_raised(&self, key: &str) -> bool {
        self.list.iter().any(|r| r.notice.key == key)
    }

    pub fn any_due(&self, now: Instant) -> bool {
        self.list.iter().any(|r| r.due.is_some_and(|d| now >= d))
    }

    /// The notices due on screen now, each with its card's id; each then waits its `again`, or doesn't come again.
    pub fn due(&mut self, now: Instant) -> Vec<(u32, Notice)> {
        let mut out = Vec::new();
        for r in &mut self.list {
            if r.due.is_some_and(|d| now >= d) {
                r.due = r.notice.again.map(|a| now + a);
                out.push((r.id, r.notice.clone()));
            }
        }
        out
    }

    /// The notice whose card is `id`, if it's one of ours.
    pub fn by_card(&self, id: u32) -> Option<&Notice> {
        self.list.iter().find(|r| r.id == id).map(|r| &r.notice)
    }

    /// Whether `id` is one of our cards' ids (also one cleared since).
    pub fn is_ours(id: u32) -> bool {
        id >= FIRST_ID && id != u32::MAX
    }
}

/// A click on the notice's card: its explanation, and the fix if it's asked for. Waits, so: on a thread of its own.
pub fn explain(n: &Notice) {
    let asked = choose(n);
    match asked {
        Choice::KeepNative => crate::tray::queue(crate::tray::Command::KeepNativeToasts),
        Choice::Reveal => {
            if let Some(file) = &n.reveal {
                show_file(Path::new(file));
            }
        }
        Choice::Fix | Choice::Also => {
            let Some((_, target)) = (if asked == Choice::Also { &n.also } else { &n.fix }) else { return };
            if let Some((pid, always)) = target.strip_prefix(END_LEAK).and_then(leak_asked) {
                return crate::tray::queue(crate::tray::Command::EndLeak(pid, always));
            }
            if target == REPORT {
                return crate::tray::queue(crate::tray::Command::SaveReport);
            }
            if target == ROCK_TRY_CARD {
                if let Err(why) = crate::rock::try_the_card_again() {
                    crate::tray::explain(t::ROCK_TRY_FAILED.t(), &why, &[]);
                }
                return;
            }
            if target == TWATCH_SETTINGS {
                return crate::tray::open_settings_on("twatch");
            }
            if let Some(page) = target.strip_prefix(SETTINGS_ON) {
                return crate::tray::open_settings_on(page);
            }
            if target == RESTART_EXPLORER {
                // The heading says it wasn't, so the words only need say why.
                let asked = match crate::explorer::busy() {
                    Some(why) => Err(crate::explorer::why_not(why)),
                    None => crate::explorer::ask(),
                };
                if let Err(why) = asked {
                    crate::tray::explain(t::NOT_RESTARTED.t(), &why, &[]);
                }
                return;
            }
            let opened = if target.contains(':') && !Path::new(target).is_absolute() {
                crate::toasts::open(target)
            } else {
                open_file(target)
            };
            if let Err(e) = opened {
                crate::log(format!("notice {}: {e}", n.key));
            }
        }
        Choice::Close => {}
    }
}

/// What the explanation was answered with.
#[derive(Debug, PartialEq)]
pub enum Choice {
    /// Its fix (`fix`).
    Fix,
    /// The other thing to do about it (`also`).
    Also,
    /// *Keep Windows notifications* (`keep_native`).
    KeepNative,
    /// *Show in File Explorer* (`reveal`).
    Reveal,
    /// Close, its x, Esc.
    Close,
}

/// The notice's explanation, waiting for its answer (examples/dialogs.rs shows them so; `explain` acts on it).
pub fn choose(n: &Notice) -> Choice {
    // Told apart by which they are, not by what they say: the words are the language's.
    let mut choices: Vec<(&str, Choice)> = n.fix.iter().map(|(label, _)| (*label, Choice::Fix)).collect();
    choices.extend(n.also.iter().map(|(label, _)| (*label, Choice::Also)));
    if n.keep_native {
        choices.push((t::KEEP_NATIVE.t(), Choice::KeepNative));
    }
    if n.reveal.is_some() {
        choices.push((t::REVEAL.t(), Choice::Reveal));
    }
    let labels: Vec<&str> = choices.iter().map(|(label, _)| *label).collect();
    match crate::tray::explain(&n.heading, &n.detail, &labels) {
        Some(i) if i < choices.len() => choices.swap_remove(i).1,
        _ => Choice::Close,
    }
}

/// A file, picked out in a File Explorer window.
pub fn show_file(path: &Path) {
    let _ = pms_spawn::apart(|| std::process::Command::new("explorer.exe").arg("/select,").arg(path).spawn());
}

/// A file in whatever opens it, or Notepad where nothing does (a .toml often has no app).
pub fn open_file(path: &str) -> Result<(), String> {
    crate::toasts::open(path).or_else(|_| {
        pms_spawn::apart(|| std::process::Command::new("notepad.exe").arg(path).spawn()).map(drop).map_err(|e| format!("notepad {path}: {e}"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upgrayedds_news_says_which_version_and_a_click_does_what_it_says() {
        let page = crate::update::release_page("9.9.9");
        let ways = [
            (Upgrayedd::Ready("9.9.9"), Some(UPGRAYEDD_OPEN)),
            (Upgrayedd::Waiting("9.9.9"), Some(UPGRAYEDD_OPEN)),
            (Upgrayedd::WentBack { version: "9.9.9", settings: false }, None),
            (Upgrayedd::WentBack { version: "9.9.9", settings: true }, None),
            (Upgrayedd::Out("9.9.9"), Some(page.as_str())),
            (Upgrayedd::Stuck("9.9.9"), Some(page.as_str())),
            (Upgrayedd::Been("9.9.9"), Some(page.as_str())),
            (Upgrayedd::UpToDate { newest: "9.9.9", latest: false }, None),
            (Upgrayedd::UpToDate { newest: "9.9.9", latest: true }, None),
        ];
        for (news, opens) in ways {
            let n = upgrayedd(news);
            assert_eq!((n.key, n.opens.as_deref()), (UPGRAYEDD, opens), "{news:?}");
            assert_eq!(n.body.contains("lick"), opens.is_some() || n.fix.is_some(), "{news:?} asks for a click only where one does something: {}", n.body);
            if let Upgrayedd::WentBack { .. } = news {
                assert!(n.body.contains(crate::version::CURRENT), "it says what you're back on: {}", n.body);
                assert_eq!(n.fix.as_ref().map(|(_, to)| to.as_str()), Some(page.as_str()));
            }
            let named = if opens.is_some() { &n.title } else { &n.hint };
            assert!(named.contains("9.9.9"), "{news:?}: {named}");
            assert!(![&n.title, &n.body, &n.hint].iter().any(|t| t.is_empty() || t.contains('{')), "{news:?}");
        }
    }

    #[test]
    fn each_sample_card_has_a_name_an_id_of_ours_and_its_own_look() {
        for kind in Sample::ALL {
            assert_eq!(Sample::from_name(kind.name()), Some(kind));
            assert!(Notices::is_ours(kind.id()), "a click on one opens nothing, and it never waits its turn");
            assert_eq!(Sample::ALL.iter().filter(|other| other.id() == kind.id()).count(), 1);
            let (title, body) = kind.words();
            assert!(!title.is_empty() && !body.is_empty() && !body.contains('{'));
        }
        assert_eq!(Sample::from_name("gold"), None);
        // A notice's id never gets as far as theirs.
        let mut notices = Notices::default();
        notices.raise(console_spared());
        assert!(notices.due(Instant::now()).iter().all(|(id, _)| *id < Sample::Standard.id()));
        // PTV's two come on the same cards as the news they borrow the words of.
        assert_eq!((Sample::Standard.style(), Sample::Pimped.style()), ("", "pimped"));
        assert_eq!(iss_went(43.0, 2.0).scene, Some(Sample::Went.style()));
        assert_eq!(iss_flushed(4.0).scene, Some(Sample::Flushed.style()));
        // The station going over: which way to look, how high, how long and what's going over; and without the tank, if nothing's
        // been heard of it.
        let over = crate::studio::Over { minutes: 5, from: 355.0, high: 70.6, tank: Some(63.4) };
        let n = iss_over(&over);
        assert_eq!(n.scene, Some(Sample::Over.style()));
        assert!(n.unlogged() && claim().unlogged() && !iss_flushed(4.0).unlogged());
        assert!(["N", "71", "5", "63"].iter().all(|w| n.body.split(|c: char| !c.is_alphanumeric()).any(|said| said == *w)), "{}", n.body);
        assert!(!iss_over(&crate::studio::Over { tank: None, ..over }).body.contains('%'));
        assert!(Sample::Went.ptv() && Sample::Flushed.ptv() && !Sample::Standard.ptv() && !Sample::Pimped.ptv());
    }

    #[test]
    fn favorites_going_live_are_said_in_few_words() {
        let names = |list: &[&str]| list.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(favorite_live(&names(&["crab"]), None).title, "crab is live");
        assert_eq!(favorite_live(&names(&["crab", "lobster"]), None).title, "crab and lobster are live");
        assert_eq!(favorite_live(&names(&["crab", "lobster", "shrimp"]), None).title, "crab and 2 more are live");
        assert_eq!(favorite_live(&names(&["crab", "lobster"]), None).opens.as_deref(), Some("https://www.twitch.tv/crab"));
        // The first one's picture goes with it, when there's one; no other notice has anybody's.
        let face = std::path::PathBuf::from(r"C:\faces\crab.png");
        assert_eq!(favorite_live(&names(&["crab", "lobster"]), Some(face.clone())).face, Some(face));
        assert!(favorite_live(&names(&["crab"]), None).face.is_none() && console_spared().face.is_none());
    }

    #[test]
    fn asking_about_explorer_restarts_nothing_by_itself() {
        let n = explorer_heavy(44, 360);
        assert!(n.detail.contains("44") && n.detail.contains("360 MB"));
        assert_eq!(n.fix.as_ref().map(|f| f.1.as_str()), Some(RESTART_EXPLORER), "it's a button you press");
        assert_eq!(n.again, None, "and it's said once");
    }

    /// ROCK in software is the PIMPBOX's news, and a problem: it says since when, until the console starts again or until when,
    /// the sandbox where that's where it fell over, and offers the card again and the settings on ROCK's page.
    #[test]
    fn rock_in_software_is_a_problem_with_the_card_a_button_away() {
        let at = |unix: u64| std::time::UNIX_EPOCH + std::time::Duration::from_secs(unix);
        // A fall three days ago, its week ending in four: as one really is while it's said, and neither ever today (a time today is
        // said without its date, which the other's could have in it).
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
        let since = now - 3 * 24 * 3600;
        let until = since + 7 * 24 * 3600;
        let once = crate::rock::Fallback { since: at(since), until: at(until), once: true, sandboxed: false, why: "an access violation".into() };
        let week = crate::rock::Fallback { once: false, sandboxed: true, ..once.clone() };
        let (a, b) = (rock_software(&once), rock_software(&week));
        for n in [&a, &b] {
            assert!(n.pimpbox() && !n.brief && n.again.is_none());
            assert!(!n.title.is_empty() && !n.body.contains('{') && !n.detail.contains('{') && !n.detail.contains("access violation"), "{}", n.detail);
            assert!(n.detail.contains(&crate::local_time(since)), "{}", n.detail);
            assert_eq!(n.fix.as_ref().map(|f| f.1.as_str()), Some(ROCK_TRY_CARD));
            assert_eq!(n.also.as_ref().map(|f| f.1.as_str()), Some("pms:settings:rock"));
        }
        assert!(!a.body.contains(&crate::local_time(until)) && b.body.contains(&crate::local_time(until)), "a week's says till when");
        assert!(!a.detail.contains(t::ROCK_SOFTWARE_SANDBOXED.t()) && b.detail.ends_with(t::ROCK_SOFTWARE_SANDBOXED.t()));
        // The second fall takes the place of the first.
        let mut notices = Notices::default();
        notices.raise(a);
        notices.raise(b.clone());
        assert_eq!(notices.due(Instant::now()).iter().map(|(_, n)| n.detail.clone()).collect::<Vec<_>>(), [b.detail]);
    }

    #[test]
    fn a_favorite_going_live_is_up_for_the_usual_time_and_a_problem_for_the_long_one() {
        assert!(favorite_live(&["one".into()], None).brief);
        assert!(!console_spared().brief && !notification_access().brief);
    }

    #[test]
    fn attract_stopping_is_the_pimpboxs_news_and_says_what_stays_in() {
        let (played, picked) = (attract_stopped(true, "ROCK"), attract_stopped(false, "Doom II"));
        assert!(played.pimpbox() && picked.pimpbox() && played.brief && !played.ptv);
        assert!(played.body.contains("ROCK") && picked.body.contains("Doom II") && played.body != picked.body, "{} / {}", played.body, picked.body);
        assert!(!played.detail.is_empty() && played.opens.is_none(), "a click explains how it comes back");
        assert!(!console_spared().pimpbox() && !favorite_live(&["one".into()], None).pimpbox());
    }

    #[test]
    fn achievements_are_the_pimpboxs_news_one_or_more() {
        use crate::achievements::find;
        let one = achievements(&[find("poom.taskbar_violence").unwrap()]);
        assert!(one.pimpbox() && one.brief && one.body.contains("$10") && one.body.contains(find("poom.taskbar_violence").unwrap().name.t()), "{}", one.body);
        assert_eq!(one.fix.as_ref().map(|f| f.1.as_str()), Some("pms:settings:poom"), "its game's page");
        let more = achievements(&[find("rock.commute").unwrap(), find("rock.bronze").unwrap(), find("pimpbox.night_shift").unwrap()]);
        assert!(more.title.contains('3') && more.body.contains("$40") && more.body.matches(", ").count() == 1, "{} / {}", more.title, more.body);
        assert_eq!(more.fix.as_ref().map(|f| f.1.as_str()), Some("pms:settings:pimpbox"));
    }

    #[test]
    fn a_stop_nobody_asked_for_says_when_and_opens_the_log() {
        let n = stopped_unexpectedly("14:03", Some("pmsd.exe, 0xC0000005"));
        assert!(n.title.contains("14:03") && n.detail.contains("pmsd.exe, 0xC0000005"), "{} / {}", n.title, n.detail);
        assert!(n.fix.as_ref().is_some_and(|(_, target)| target.ends_with("daemon.log")));
        assert_eq!(n.again, None, "once");
        assert!(!stopped_unexpectedly("14:03", None).detail.contains("\n\n\n"));
    }

    #[test]
    fn a_long_explanation_has_no_gaps_in_it() {
        for n in [console_spared(), explorer_heavy(44, 360)] {
            assert!(!n.detail.contains("  "), "{}", n.detail);
        }
    }

    #[test]
    fn the_license_keeps_every_word_and_paragraph_when_reflowed() {
        let license = crate::wads::SHAREWARE_LICENSE;
        let shown = reflowed(license);
        let words = |t: &str| t.split_whitespace().map(str::to_string).collect::<Vec<_>>();
        assert_eq!(words(&shown), words(license), "not a word changed, added or lost");
        assert!(shown.contains("thatd"), "even the original's typo");
        assert!(shown.split("\n\n").count() > 5, "the paragraphs stay apart");
        assert!(!shown.split("\n\n").any(|p| p.contains('\n')), "each on one line, for the window to wrap");
    }

    #[test]
    fn raised_once_or_again() {
        let mut n = Notices::default();
        n.raise(notification_access());
        n.raise(config(Path::new(r"C:\x\pms.toml"), r"C:\x\pms.toml: TOML parse error at line 3", true));
        let now = Instant::now();
        let due = n.due(now);
        assert_eq!(due.len(), 2);
        assert!(due.iter().all(|(id, _)| Notices::is_ours(*id)));
        assert_eq!(due[1].1.detail.lines().nth(2), Some("Line 3"));
        // Shown: the config's doesn't come again, the access one does, AGAIN later.
        assert!(n.due(now + Duration::from_secs(1)).is_empty());
        let again = n.due(now + AGAIN);
        assert_eq!(again.len(), 1);
        assert_eq!(again[0].1.key, "notification access");
        // The same again keeps its turn; a different error comes at once; cleared, it's gone.
        n.raise(notification_access());
        assert!(n.due(now + AGAIN + Duration::from_secs(1)).is_empty());
        n.raise(config(Path::new(r"C:\x\pms.toml"), "line 4", true));
        assert!(n.is_raised("config"));
        n.clear("config");
        assert!(!n.is_raised("config"));
        assert!(n.by_card(due[0].0).is_some());
    }

    #[test]
    fn news_is_told_every_time_and_what_waits_is_known_to() {
        let names = |n: &[&str]| n.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let mut n = Notices::default();
        let now = Instant::now();
        n.raise(favorite_live(&names(&["crab"]), None));
        assert!(n.is_waiting(FAVORITE_LIVE), "raised, and not on screen yet");
        let first = n.due(now + Duration::from_secs(1));
        assert_eq!(first.len(), 1);
        assert!(!n.is_waiting(FAVORITE_LIVE) && n.is_raised(FAVORITE_LIVE), "shown: it doesn't come again by itself");
        assert!(n.due(now + Duration::from_secs(3600)).is_empty());
        // Another favorite, later in the same run: told too (it was taken for the first one's news again, and dropped), on the
        // same card's id, so it takes the place of the old one if that's still up.
        n.raise(favorite_live(&names(&["lobster"]), None));
        let second = n.due(now + Duration::from_secs(3601));
        assert_eq!(second.len(), 1);
        assert!(second[0].1.title.contains("lobster") && second[0].0 == first[0].0, "{}", second[0].1.title);
        // And the same one again, off and back on: news again.
        n.raise(favorite_live(&names(&["lobster"]), None));
        assert_eq!(n.due(now + Duration::from_secs(7200)).len(), 1);
        // What isn't news keeps its turn, as ever.
        n.raise(notification_access());
        assert_eq!(n.due(now + Duration::from_secs(7200)).len(), 1);
        n.raise(notification_access());
        assert!(n.due(now + Duration::from_secs(7201)).is_empty());
    }

}
