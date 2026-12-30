//! The PIMPBOX's achievements: lists of things to do in its games, POOM's and ROCK's, and in the console itself, each worth
//! points (dollars: the PIMPBOX's mark is a dollar sign). Most are earned by your own play; a few, for a joke, by watching
//! (sitting through an hour of ATTRACT). `ALL` has the list, and how each is told.
//!
//! What happens in a game somebody's playing comes from the game itself (POOM's events.rs, ROCK's patch 0007): `pms-poom: event
//! kill monster=troop weapon=pistol`, which the console passes on as `pms-pimpbox: POOM event kill ...`, and the TV's thread that
//! reads the console hands to `heard`. A game says nothing of a demo, ATTRACT, ROCK's self-running race, or a game it's been
//! cheated in; and nothing's taken from a console that hasn't been played since its game started (`played`). The watching comes
//! from the TVs (tv.rs): ATTRACT going round while the console's seen, on a TV or in its window (`watching`); a TV in Smart-o-Matic
//! that's seen (`smart_o_matic_seen`); a round of a game's demos shown (`round_shown`).
//!
//! Unlocked, one's said three ways: over the console's picture (its notify.rs, told on its screen: `console_lines`), on a card in
//! the taskbar (notices.rs's `achievements`, raised by the daemon: `card`), and in the settings, which read the file (`board`).
//!
//! What's been unlocked and counted is kept in `achievements.toml`, beside the console's other things in `vidya\pimpbox` (or in
//! PMS_POOM_HOME, where that's set, as PGO's training does), written whole. Nothing personal is in it: which achievements, when,
//! and counts. Nothing of it goes in the log. The settings' Reset empties it; the daemon sees the file's changed, and reads it
//! again before it writes.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime};

use serde::{Deserialize, Serialize};

use crate::lang::achievements as t;

/// Whose achievement it is: a game's, or the console's own.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Game {
    Poom,
    Rock,
    Pimpbox,
}

impl Game {
    /// As the console says it (`POOM`, `ROCK`).
    fn from_said(said: &str) -> Option<Game> {
        match said {
            "POOM" => Some(Game::Poom),
            "ROCK" => Some(Game::Rock),
            _ => None,
        }
    }

    /// As the settings and the file know it.
    pub fn key(self) -> &'static str {
        match self {
            Game::Poom => "poom",
            Game::Rock => "rock",
            Game::Pimpbox => "pimpbox",
        }
    }
}

/// How far one that takes a while has to go: a count (`counts` in the file), or how many different things have been seen (`seen`);
/// and how it's shown.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Goal {
    /// So many times.
    Times(&'static str, u64),
    /// So many seconds, shown in minutes.
    Seconds(&'static str, u64),
    /// So many different things.
    Kinds(&'static str, u64),
    /// So many other achievements unlocked.
    Unlocked(u64),
}

/// An achievement: its id (what the file keeps it as), whose, how many points, whether it's secret ("???" until it's unlocked),
/// its name and what it asks, and how far it has to go if it takes a while.
pub struct Def {
    pub id: &'static str,
    pub game: Game,
    pub points: u32,
    pub secret: bool,
    pub name: t::Id,
    pub about: t::Id,
    pub goal: Option<Goal>,
}

const fn def(id: &'static str, game: Game, points: u32, secret: bool, name: t::Id, about: t::Id, goal: Option<Goal>) -> Def {
    Def { id, game, points, secret, name, about, goal }
}

use Game::{Pimpbox, Poom, Rock};

// The counts and the kinds seen that some go by.
const KILLS: &str = "poom.kills";
const INFIGHTS: &str = "poom.infights";
const LAPS: &str = "rock.laps";
const THROWN: &str = "rock.thrown";
const NITRO: &str = "rock.nitro";
const TRACKS: &str = "rock.tracks";
const KINDS: &str = "rock.weapons";
const ATTRACT: &str = "pimpbox.attract";
const SMART: &str = "pimpbox.smart";
const ROUNDS: &str = "pimpbox.rounds";
const PLAYED: &str = "pimpbox.played";

/// Every achievement, each game's in the order the settings list them: POOM's (500 points), ROCK's (300) and the console's (200).
pub const ALL: [Def; 41] = [
    def("poom.taskbar_violence", Poom, 10, false, t::POOM_TASKBAR_VIOLENCE, t::POOM_TASKBAR_VIOLENCE_ABOUT, None),
    def("poom.pest_control", Poom, 25, false, t::POOM_PEST_CONTROL, t::POOM_PEST_CONTROL_ABOUT, Some(Goal::Times(KILLS, 100))),
    def("poom.downsizing", Poom, 40, false, t::POOM_DOWNSIZING, t::POOM_DOWNSIZING_ABOUT, Some(Goal::Times(KILLS, 1000))),
    def("poom.out_of_office", Poom, 10, false, t::POOM_OUT_OF_OFFICE, t::POOM_OUT_OF_OFFICE_ABOUT, None),
    def("poom.clocked_out_early", Poom, 30, false, t::POOM_CLOCKED_OUT_EARLY, t::POOM_CLOCKED_OUT_EARLY_ABOUT, None),
    def("poom.clean_desk", Poom, 35, false, t::POOM_CLEAN_DESK, t::POOM_CLEAN_DESK_ABOUT, None),
    def("poom.behind_the_couch", Poom, 10, false, t::POOM_BEHIND_THE_COUCH, t::POOM_BEHIND_THE_COUCH_ABOUT, None),
    def("poom.nosy_neighbor", Poom, 40, false, t::POOM_NOSY_NEIGHBOR, t::POOM_NOSY_NEIGHBOR_ABOUT, None),
    def("poom.shipped_it", Poom, 50, false, t::POOM_SHIPPED_IT, t::POOM_SHIPPED_IT_ABOUT, None),
    def("poom.overcompensating", Poom, 25, false, t::POOM_OVERCOMPENSATING, t::POOM_OVERCOMPENSATING_ABOUT, None),
    def("poom.hands_on", Poom, 35, false, t::POOM_HANDS_ON, t::POOM_HANDS_ON_ABOUT, None),
    def("poom.performance_review", Poom, 40, false, t::POOM_PERFORMANCE_REVIEW, t::POOM_PERFORMANCE_REVIEW_ABOUT, None),
    def("poom.office_politics", Poom, 20, false, t::POOM_OFFICE_POLITICS, t::POOM_OFFICE_POLITICS_ABOUT, Some(Goal::Times(INFIGHTS, 10))),
    def("poom.hanging_by_a_pixel", Poom, 25, false, t::POOM_HANGING_BY_A_PIXEL, t::POOM_HANGING_BY_A_PIXEL_ABOUT, None),
    def("poom.not_a_scratch", Poom, 35, false, t::POOM_NOT_A_SCRATCH, t::POOM_NOT_A_SCRATCH_ABOUT, None),
    def("poom.nightmare_shift", Poom, 30, false, t::POOM_NIGHTMARE_SHIFT, t::POOM_NIGHTMARE_SHIFT_ABOUT, None),
    def("poom.conscientious_objector", Poom, 15, false, t::POOM_CONSCIENTIOUS_OBJECTOR, t::POOM_CONSCIENTIOUS_OBJECTOR_ABOUT, None),
    def("poom.self_own", Poom, 10, true, t::POOM_SELF_OWN, t::POOM_SELF_OWN_ABOUT, None),
    def("poom.workplace_hazard", Poom, 10, true, t::POOM_WORKPLACE_HAZARD, t::POOM_WORKPLACE_HAZARD_ABOUT, None),
    def("poom.cheat_sheet", Poom, 5, true, t::POOM_CHEAT_SHEET, t::POOM_CHEAT_SHEET_ABOUT, None),
    def("rock.commute", Rock, 10, false, t::ROCK_COMMUTE, t::ROCK_COMMUTE_ABOUT, None),
    def("rock.food_chain", Rock, 25, false, t::ROCK_FOOD_CHAIN, t::ROCK_FOOD_CHAIN_ABOUT, None),
    def("rock.bronze", Rock, 15, false, t::ROCK_BRONZE, t::ROCK_BRONZE_ABOUT, None),
    def("rock.participation", Rock, 10, true, t::ROCK_PARTICIPATION, t::ROCK_PARTICIPATION_ABOUT, None),
    def("rock.circles", Rock, 15, false, t::ROCK_CIRCLES, t::ROCK_CIRCLES_ABOUT, Some(Goal::Times(LAPS, 100))),
    def("rock.world_tour", Rock, 40, false, t::ROCK_WORLD_TOUR, t::ROCK_WORLD_TOUR_ABOUT, Some(Goal::Kinds(TRACKS, 8))),
    def("rock.full_arsenal", Rock, 30, false, t::ROCK_FULL_ARSENAL, t::ROCK_FULL_ARSENAL_ABOUT, Some(Goal::Kinds(KINDS, 8))),
    def("rock.sticks_and_stones", Rock, 15, false, t::ROCK_STICKS_AND_STONES, t::ROCK_STICKS_AND_STONES_ABOUT, Some(Goal::Times(THROWN, 100))),
    def("rock.nitro", Rock, 10, false, t::ROCK_NITRO, t::ROCK_NITRO_ABOUT, Some(Goal::Times(NITRO, 25))),
    def("rock.scenic_route", Rock, 10, true, t::ROCK_SCENIC_ROUTE, t::ROCK_SCENIC_ROUTE_ABOUT, None),
    def("rock.ancient_history", Rock, 35, false, t::ROCK_ANCIENT_HISTORY, t::ROCK_ANCIENT_HISTORY_ABOUT, None),
    def("rock.history_major", Rock, 60, false, t::ROCK_HISTORY_MAJOR, t::ROCK_HISTORY_MAJOR_ABOUT, None),
    def("rock.rock_hard", Rock, 25, false, t::ROCK_ROCK_HARD, t::ROCK_ROCK_HARD_ABOUT, None),
    def("pimpbox.couch_potato", Pimpbox, 20, false, t::PIMPBOX_COUCH_POTATO, t::PIMPBOX_COUCH_POTATO_ABOUT, Some(Goal::Seconds(ATTRACT, 3600))),
    def("pimpbox.furniture", Pimpbox, 40, true, t::PIMPBOX_FURNITURE, t::PIMPBOX_FURNITURE_ABOUT, Some(Goal::Seconds(ATTRACT, 36_000))),
    def("pimpbox.channel_surfer", Pimpbox, 20, false, t::PIMPBOX_CHANNEL_SURFER, t::PIMPBOX_CHANNEL_SURFER_ABOUT, Some(Goal::Seconds(SMART, 3600))),
    def("pimpbox.backseat_gamer", Pimpbox, 20, false, t::PIMPBOX_BACKSEAT_GAMER, t::PIMPBOX_BACKSEAT_GAMER_ABOUT, Some(Goal::Times(ROUNDS, 20))),
    def("pimpbox.two_cartridges", Pimpbox, 25, false, t::PIMPBOX_TWO_CARTRIDGES, t::PIMPBOX_TWO_CARTRIDGES_ABOUT, Some(Goal::Kinds(PLAYED, 2))),
    def("pimpbox.night_shift", Pimpbox, 15, false, t::PIMPBOX_NIGHT_SHIFT, t::PIMPBOX_NIGHT_SHIFT_ABOUT, None),
    def("pimpbox.hunter", Pimpbox, 25, false, t::PIMPBOX_HUNTER, t::PIMPBOX_HUNTER_ABOUT, Some(Goal::Unlocked(10))),
    def("pimpbox.completionist", Pimpbox, 35, false, t::PIMPBOX_COMPLETIONIST, t::PIMPBOX_COMPLETIONIST_ABOUT, None),
];

/// The achievement called `id`.
pub fn find(id: &str) -> Option<&'static Def> {
    ALL.iter().find(|d| d.id == id)
}

/// POOM's monsters that are one of the big ones (for its fists), by the engine's names for them, and its two biggest bosses.
const BIG: [&str; 9] = ["head", "pain", "bruiser", "knight", "fatso", "baby", "vile", "spider", "cyborg"];
const BOSSES: [&str; 2] = ["spider", "cyborg"];
/// ROCK's eight land tracks, by number (the ninth, under the sea, has a submarine and no choice of car), and its weapons a car
/// can carry: all but the torpedo, the submarine's.
const LAND_TRACKS: u32 = 8;
const CAR_WEAPONS: [&str; 8] = ["bone", "oil", "nitro", "bird", "candle", "rocket", "freeze", "mine"];

/// What's kept in the file.
#[derive(Serialize, Deserialize, Default, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Kept {
    /// Each achievement unlocked, by its id, and when (seconds since 1970).
    pub unlocked: BTreeMap<String, u64>,
    /// The counts some go by.
    pub counts: BTreeMap<String, u64>,
    /// The different things some go by, seen.
    pub seen: BTreeMap<String, BTreeSet<String>>,
}

const HEADER: &str = "# The PIMPBOX's achievements: which have been unlocked, and when (seconds since 1970), and the counts some go by.\n# PimpMyShell's daemon writes this; the settings' Reset, on the PIMPBOX page, empties it.\n\n";

impl Kept {
    fn count(&self, key: &str) -> u64 {
        self.counts.get(key).copied().unwrap_or(0)
    }

    fn kinds(&self, key: &str) -> u64 {
        self.seen.get(key).map_or(0, |s| s.len() as u64)
    }

    /// How far `goal` has got.
    pub fn progress(&self, goal: Goal) -> (u64, u64) {
        match goal {
            Goal::Times(key, n) | Goal::Seconds(key, n) => (self.count(key), n),
            Goal::Kinds(key, n) => (self.kinds(key), n),
            Goal::Unlocked(n) => (self.unlocked.keys().filter(|id| find(id).is_some_and(|d| d.goal != Some(Goal::Unlocked(n)) && d.id != "pimpbox.completionist")).count() as u64, n),
        }
    }

    fn text(&self) -> String {
        format!("{HEADER}{}", toml::to_string(self).unwrap_or_default())
    }

    /// What the file has: nothing yet if there's none. One that's there and can't be read just now is an error, so that nothing's
    /// written over it; one that can be and makes no sense is put aside, and it starts again from nothing.
    fn read(path: &Path) -> Result<Kept, String> {
        let Some(text) = crate::config::what_it_says(path)? else { return Ok(Kept::default()) };
        toml::from_str(&text).or_else(|e| {
            let aside = path.with_extension("toml.broken");
            crate::log(format!("achievements: they don't load ({}): kept as {}, and begun again", crate::config::unquoted(&e.to_string()), aside.display()));
            crate::config::write_whole(&aside, text)?;
            Ok(Kept::default())
        })
    }
}

/// The file it's kept in: the PIMPBOX's own folder (wads.rs), wherever that is. In the
/// tests, one of their own, whatever else of the daemon's they run: never yours.
pub fn file() -> PathBuf {
    if cfg!(test) {
        return std::env::temp_dir().join(format!("pms-achievements-tests-{}.toml", std::process::id()));
    }
    crate::wads::achievements()
}

/// Seconds since 1970, now.
fn now() -> u64 {
    SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// The hour of the day where you are, 0 to 23.
fn hour() -> u32 {
    u32::from(unsafe { windows::Win32::System::SystemInformation::GetLocalTime() }.wHour)
}

/// How long an achievement's told on the console's screen, for the console to say over its picture: long enough for it to have
/// looked, however its screen was written meanwhile.
const TOLD_FOR: Duration = Duration::from_secs(60);
/// How often counts that changed are written, when nothing's been unlocked (an hour watched goes up every second).
const SAVE_EVERY: Duration = Duration::from_secs(60);
/// How much time counts towards the watching at once, at the most: a daemon that slept isn't a TV that was watched.
const MOST_AT_ONCE: Duration = Duration::from_secs(5);

/// What's kept, and what's to be said of what's been unlocked.
pub struct Tracker {
    path: PathBuf,
    kept: Kept,
    /// The file as it was when it was last read or written (when it was changed, and how long it was): changed since, somebody
    /// else wrote it (the settings' Reset), and it's read again.
    stamp: Option<(SystemTime, u64)>,
    /// What's changed that hasn't been written, and when it was last written; and whether something's been unlocked since, which
    /// is written at once.
    dirty: bool,
    saved: Instant,
    fresh: bool,
    /// It's there and hasn't been read, for all it was tried: it's not written over, and it's tried again.
    unread: bool,
    /// Unlocked, for the card (`card`): those not raised yet, and those on the card that's still to come on screen.
    news: Vec<&'static Def>,
    carded: Vec<&'static Def>,
    /// When the first of `news` was unlocked: the card waits for the console's toasts for them to have had their turn.
    news_since: Option<Instant>,
    /// Unlocked, for the console: each numbered, and when; the last number given, and the last the console's been told of.
    console: Vec<(u64, &'static Def, Instant)>,
    numbered: u64,
    told: u64,
    /// The watching: when it was last looked at, and the part of a second left over.
    watched: Option<Instant>,
    watched_ms: (u64, u64),
}

/// Kept as `Kept`, written as TOML.
fn stamp(path: &Path) -> Option<(SystemTime, u64)> {
    let meta = std::fs::metadata(path).ok()?;
    Some((meta.modified().ok()?, meta.len()))
}

impl Tracker {
    /// The tracker kept in `path`.
    pub fn at(path: PathBuf) -> Tracker {
        let stamp = stamp(&path);
        let read = Kept::read(&path);
        if let Err(e) = &read {
            crate::log(format!("achievements: {e}"));
        }
        let unread = read.is_err();
        Tracker { path, kept: read.unwrap_or_default(), stamp, dirty: false, saved: Instant::now(), fresh: false, unread, news: Vec::new(), carded: Vec::new(), news_since: None, console: Vec::new(), numbered: 0, told: 0, watched: None, watched_ms: (0, 0) }
    }

    /// The file's been changed by somebody else (or taken away) since it was read or written: it's read again.
    fn follow(&mut self) {
        let now = stamp(&self.path);
        if now != self.stamp || (self.unread && self.saved.elapsed() >= SAVE_EVERY) {
            let read = Kept::read(&self.path);
            self.unread = read.is_err();
            if let Ok(kept) = read {
                (self.kept, self.dirty) = (kept, false);
            }
            (self.stamp, self.saved) = (now, Instant::now());
        }
    }

    /// Writes what's changed: at once when something's been unlocked, else once a minute at most.
    fn save_if_due(&mut self) {
        if self.dirty && (self.fresh || self.saved.elapsed() >= SAVE_EVERY) {
            self.save();
        }
    }

    pub fn save(&mut self) {
        if !self.dirty {
            return;
        }
        self.follow_before_writing();
        if self.unread {
            return;
        }
        if let Some(folder) = self.path.parent() {
            let _ = std::fs::create_dir_all(folder);
        }
        let kept = crate::config::write_whole(&self.path, self.kept.text());
        if let Err(e) = &kept {
            crate::log(format!("achievements: couldn't keep them ({e}): tried again in a minute"));
        }
        (self.stamp, self.dirty, self.saved, self.fresh) = (stamp(&self.path), kept.is_err(), Instant::now(), false);
    }

    /// Before writing: what the file has now, if somebody else changed it, comes first; what's happened here since is lost with
    /// the rest (a Reset wins).
    fn follow_before_writing(&mut self) {
        if stamp(&self.path) != self.stamp {
            self.follow();
            self.dirty = true;
        }
    }

    fn unlocked(&self, id: &str) -> bool {
        self.kept.unlocked.contains_key(id)
    }

    /// Unlocks `id`, if it isn't already; and the achievements unlocked by others, then.
    fn unlock(&mut self, id: &str) {
        let Some(def) = find(id) else { return };
        if self.unlocked(id) {
            return;
        }
        self.kept.unlocked.insert(id.to_string(), now());
        (self.dirty, self.fresh) = (true, true);
        self.news.push(def);
        self.news_since.get_or_insert_with(Instant::now);
        self.numbered += 1;
        self.console.push((self.numbered, def, Instant::now()));
        // Those that go by how many others are.
        let due: Vec<&'static str> = ALL
            .iter()
            .filter(|other| !self.unlocked(other.id))
            .filter(|other| match other.goal {
                Some(goal @ Goal::Unlocked(_)) => {
                    let (have, need) = self.kept.progress(goal);
                    have >= need
                }
                _ => other.id == "pimpbox.completionist" && ALL.iter().all(|d| d.id == other.id || self.unlocked(d.id)),
            })
            .map(|other| other.id)
            .collect();
        for other in due {
            self.unlock(other);
        }
    }

    fn add(&mut self, key: &str, n: u64) -> u64 {
        let count = self.kept.counts.entry(key.to_string()).or_insert(0);
        *count = count.saturating_add(n);
        self.dirty = true;
        *count
    }

    fn see(&mut self, key: &str, what: &str) -> u64 {
        let seen = self.kept.seen.entry(key.to_string()).or_default();
        if seen.insert(what.to_string()) {
            self.dirty = true;
        }
        seen.len() as u64
    }

    /// Those that go by a count or the kinds seen, as they are now.
    fn goals(&mut self) {
        let due: Vec<&'static str> = ALL
            .iter()
            .filter(|d| !self.unlocked(d.id))
            .filter(|d| match d.goal {
                Some(goal @ (Goal::Times(..) | Goal::Seconds(..) | Goal::Kinds(..))) => {
                    let (have, need) = self.kept.progress(goal);
                    have >= need
                }
                _ => false,
            })
            .map(|d| d.id)
            .collect();
        for id in due {
            self.unlock(id);
        }
    }

    /// Something that happened in a game somebody's playing, as the game said it (`kill monster=troop weapon=pistol`), at `hour`
    /// o'clock where they are.
    pub fn event(&mut self, game: Game, said: &str, hour: u32) {
        self.follow();
        let mut words = said.split(' ');
        let what = words.next().unwrap_or_default();
        let args: BTreeMap<&str, &str> = words.filter_map(|w| w.split_once('=')).collect();
        let arg = |key: &str| args.get(key).copied().unwrap_or_default();
        let number = |key: &str| arg(key).parse::<i64>().ok();
        // Of so many: `kills=20/25`.
        let of = |key: &str| arg(key).split_once('/').and_then(|(a, b)| Some((a.parse::<i64>().ok()?, b.parse::<i64>().ok()?)));
        // Played, by its own word.
        self.see(PLAYED, game.key());
        if hour < 5 {
            self.unlock("pimpbox.night_shift");
        }
        match (game, what) {
            (Game::Poom, "kill") => {
                self.add(KILLS, 1);
                self.unlock("poom.taskbar_violence");
                let monster = arg("monster");
                if arg("weapon") == "fist" && BIG.contains(&monster) {
                    self.unlock("poom.hands_on");
                }
                if BOSSES.contains(&monster) {
                    self.unlock("poom.performance_review");
                }
            }
            (Game::Poom, "infight") => {
                self.add(INFIGHTS, 1);
            }
            (Game::Poom, "secret") => self.unlock("poom.behind_the_couch"),
            (Game::Poom, "weapon") if arg("got") == "bfg" => self.unlock("poom.overcompensating"),
            (Game::Poom, "died") => match arg("by") {
                "self" => self.unlock("poom.self_own"),
                "world" => self.unlock("poom.workplace_hazard"),
                _ => {}
            },
            (Game::Poom, "done") => {
                self.unlock("poom.out_of_office");
                let (kills, secrets) = (of("kills"), of("secrets"));
                if let (Some(time), Some(par)) = (number("time"), number("par"))
                    && par > 0
                    && time <= par
                {
                    self.unlock("poom.clocked_out_early");
                }
                let monsters = kills.is_some_and(|(_, all)| all > 0);
                if kills.is_some_and(|(n, all)| all > 0 && n >= all) {
                    self.unlock("poom.clean_desk");
                }
                if kills.is_some_and(|(n, all)| all > 0 && n == 0) {
                    self.unlock("poom.conscientious_objector");
                }
                if secrets.is_some_and(|(n, all)| all > 0 && n >= all) {
                    self.unlock("poom.nosy_neighbor");
                }
                if number("health").is_some_and(|h| (1..=5).contains(&h)) {
                    self.unlock("poom.hanging_by_a_pixel");
                }
                if monsters && arg("hurt") == "no" {
                    self.unlock("poom.not_a_scratch");
                }
                if number("skill") == Some(5) {
                    self.unlock("poom.nightmare_shift");
                }
            }
            (Game::Poom, "ended") => self.unlock("poom.shipped_it"),
            (Game::Poom, "cheat") => self.unlock("poom.cheat_sheet"),
            (Game::Rock, "finished") => {
                self.unlock("rock.commute");
                let (place, cars) = (number("place").unwrap_or(0), number("of").unwrap_or(0));
                if place == 1 {
                    self.unlock("rock.food_chain");
                    if arg("difficulty") == "hard" {
                        self.unlock("rock.rock_hard");
                    }
                }
                if (1..=3).contains(&place) {
                    self.unlock("rock.bronze");
                }
                if cars > 1 && place == cars {
                    self.unlock("rock.participation");
                }
                if let Some(track) = number("track").filter(|t| (0..i64::from(LAND_TRACKS)).contains(t)) {
                    self.see(TRACKS, &track.to_string());
                }
            }
            (Game::Rock, "lap") => {
                self.add(LAPS, 1);
            }
            (Game::Rock, "weapon") => {
                let kind = arg("kind");
                if kind == "nitro" {
                    self.add(NITRO, 1);
                } else {
                    self.add(THROWN, 1);
                }
                if let Some(kind) = CAR_WEAPONS.iter().find(|k| **k == kind) {
                    self.see(KINDS, kind);
                }
            }
            (Game::Rock, "wrongway") => self.unlock("rock.scenic_route"),
            (Game::Rock, "age") => self.unlock("rock.ancient_history"),
            (Game::Rock, "champion") => {
                self.unlock("rock.ancient_history");
                self.unlock("rock.history_major");
            }
            _ => {}
        }
        self.goals();
        self.save_if_due();
    }

    /// A round of a game's demos (or ROCK's self-running race) has been shown, which is to somebody watching: a game rests otherwise.
    pub fn round_shown(&mut self) {
        self.follow();
        self.add(ROUNDS, 1);
        self.goals();
        self.save_if_due();
    }

    /// The watching, as it is now: whether ATTRACT's going round the games while the console's seen, and whether a TV in
    /// Smart-o-Matic is. Each since the last time this was asked, but never more than a few seconds at once.
    pub fn watching(&mut self, attract: bool, smart: bool, now: Instant) {
        let since = self.watched.map_or(Duration::ZERO, |then| now.saturating_duration_since(then)).min(MOST_AT_ONCE);
        self.watched = Some(now);
        let ms = since.as_millis() as u64;
        let mut changed = false;
        for (on, key, left) in [(attract, ATTRACT, 0), (smart, SMART, 1)] {
            if !on {
                continue;
            }
            let part = if left == 0 { &mut self.watched_ms.0 } else { &mut self.watched_ms.1 };
            *part += ms;
            let seconds = *part / 1000;
            *part %= 1000;
            if seconds > 0 {
                if !changed {
                    self.follow();
                }
                self.add(key, seconds);
                changed = true;
            }
        }
        if changed {
            self.goals();
        }
        self.save_if_due();
    }

    /// The lines that tell the console of what's been unlocked lately, to go on its screen with what else it's told:
    /// `achievement\t<number>\t<points>\t<name>`, the name in the language PimpMyShell speaks.
    pub fn console_lines(&mut self) -> String {
        self.console.retain(|(_, _, at)| at.elapsed() < TOLD_FOR);
        self.console.iter().map(|(n, def, _)| format!("achievement\t{n}\t{}\t{}\n", def.points, def.name.t())).collect()
    }

    /// Whether something's been unlocked that the console hasn't been told of: it's to be told now.
    pub fn console_news(&mut self) -> bool {
        let news = self.numbered > self.told;
        self.told = self.numbered;
        news
    }

    /// What's to go on the taskbar's card: those unlocked since it was last asked, and those that were on the card before, if it
    /// hasn't come on screen yet (`waiting`), so that none is lost to the next. None if nothing new's been unlocked.
    pub fn card(&mut self, waiting: bool) -> Option<Vec<&'static Def>> {
        if self.news.is_empty() {
            return None;
        }
        if !waiting {
            self.carded.clear();
        }
        self.carded.append(&mut self.news);
        Some(self.carded.clone())
    }

    /// The card, once the console's toasts for what's on it have had their turn (`card`): each takes `TOAST` in the console's
    /// picture, one after another, and a card raised at once covered the TV while the first was still coming in. One unlocked while
    /// it waits goes on the same card. Never longer than `CARD_WAITS_AT_MOST`, whatever's queued.
    pub fn card_when_shown(&mut self, waiting: bool) -> Option<Vec<&'static Def>> {
        let wait = (TOAST * self.news.len() as u32).min(CARD_WAITS_AT_MOST);
        if self.news_since.is_some_and(|since| since.elapsed() < wait) {
            return None;
        }
        self.news_since = None;
        self.card(waiting)
    }

    pub fn kept(&self) -> &Kept {
        &self.kept
    }
}

/// How long the console's toast for one achievement is on its picture: notify.rs's `TAKES` (5.25 s), and a moment.
const TOAST: Duration = Duration::from_millis(5_500);
/// The longest the taskbar's card waits for the console's toasts, however many are queued.
const CARD_WAITS_AT_MOST: Duration = Duration::from_secs(30);

/// The daemon's tracker, made when it's first wanted.
static TRACKER: Mutex<Option<Tracker>> = Mutex::new(None);

fn with<T>(f: impl FnOnce(&mut Tracker) -> T) -> T {
    let mut tracker = TRACKER.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    f(tracker.get_or_insert_with(|| Tracker::at(file())))
}

/// When a TV in Smart-o-Matic was last seen (ms on pms_screen's clock), by any: the sets' threads say so as they draw.
static SMART_SEEN: AtomicU64 = AtomicU64::new(0);

/// For a set's thread: it's in Smart-o-Matic, and it's being drawn for somebody to see.
pub fn smart_o_matic_seen() {
    SMART_SEEN.store(pms_screen::now_ms(), Ordering::Relaxed);
}

/// What the console said happened in its game (`POOM`, `ROCK`): `event`, as the game said it. Only from a console somebody's
/// played since its game started (`played`): anything else isn't somebody's own play.
pub fn heard(game: &str, event: &str, played: bool) {
    let Some(game) = Game::from_said(game).filter(|_| played) else { return };
    with(|t| t.event(game, event, hour()));
}

/// A round of a game's demos, or a self-running race, has been shown (tv.rs, as the console says).
pub fn round_shown() {
    with(Tracker::round_shown);
}

/// Every turn of the daemon's loop (tv.rs): whether ATTRACT's going round while the console's seen; a TV in Smart-o-Matic's
/// seen if one's been drawn lately.
pub fn watching(attract: bool) {
    let smart = pms_screen::now_ms().saturating_sub(SMART_SEEN.load(Ordering::Relaxed)) < 2000;
    with(|t| t.watching(attract, smart, Instant::now()));
}

/// Whether the console's to be told of something unlocked; and what it's told (`Tracker::console_lines`).
pub fn console_news() -> bool {
    with(Tracker::console_news)
}

pub fn console_lines() -> String {
    with(Tracker::console_lines)
}

/// The card for what's been unlocked lately, if anything has (`Tracker::card`).
pub fn card(waiting: bool) -> Option<crate::notices::Notice> {
    with(|t| t.card_when_shown(waiting)).map(|unlocked| crate::notices::achievements(&unlocked))
}

/// What's unlocked, for the card, when it's to come up (`card`): the studio says it to the daemon by its ids.
pub fn to_show(waiting: bool) -> Option<Vec<&'static Def>> {
    with(|t| t.card_when_shown(waiting))
}

/// An achievement by its id.
pub fn by_id(id: &str) -> Option<&'static Def> {
    ALL.iter().find(|d| d.id == id)
}

/// What's changed is written now: the daemon's going.
pub fn save() {
    with(Tracker::save);
}

/// A number of dollars as the totals say it: `1,000`.
pub fn amount(n: u32) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// One achievement, as the settings show it.
pub struct Shown {
    pub def: &'static Def,
    /// When it was unlocked (seconds since 1970), if it has been.
    pub unlocked: Option<u64>,
    /// How far it's got, if it takes a while and isn't unlocked (nor a secret, which that would give away): what it has, and what
    /// it needs (minutes, for time).
    pub progress: Option<(u64, u64)>,
}

/// Every achievement of `game`'s, as the file has them now, and the points: those unlocked, and all there are.
pub fn board(game: Game) -> (Vec<Shown>, u32, u32) {
    board_in(&Kept::read(&file()).unwrap_or_default(), game)
}

fn board_in(kept: &Kept, game: Game) -> (Vec<Shown>, u32, u32) {
    let shown: Vec<Shown> = ALL
        .iter()
        .filter(|d| d.game == game)
        .map(|def| {
            let unlocked = kept.unlocked.get(def.id).copied();
            let progress = def.goal.filter(|_| unlocked.is_none() && !def.secret).map(|goal| {
                let (have, need) = kept.progress(goal);
                let (have, need) = if matches!(goal, Goal::Seconds(..)) { (have / 60, need / 60) } else { (have, need) };
                (have.min(need), need)
            });
            Shown { def, unlocked, progress }
        })
        .collect();
    let have = shown.iter().filter(|s| s.unlocked.is_some()).map(|s| s.def.points).sum();
    let all = shown.iter().map(|s| s.def.points).sum();
    (shown, have, all)
}

/// The points of every achievement there is: those unlocked, and all, and how many are, of how many.
pub fn total() -> (u32, u32, usize, usize) {
    let kept = Kept::read(&file()).unwrap_or_default();
    let have = ALL.iter().filter(|d| kept.unlocked.contains_key(d.id)).map(|d| d.points).sum();
    let all = ALL.iter().map(|d| d.points).sum();
    (have, all, ALL.iter().filter(|d| kept.unlocked.contains_key(d.id)).count(), ALL.len())
}

/// The settings' Reset: every achievement locked again, and every count back to nothing. The daemon sees the file's changed.
pub fn reset() -> Result<(), String> {
    let path = file();
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    }
    crate::config::write_whole(&path, Kept::default().text())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tracker of the test's own, in a file of its own (taken away by its name when it's done).
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(what: &str) -> Scratch {
            let path = std::env::temp_dir().join(format!("pms-achievements-test-{what}-{}.toml", std::process::id()));
            let _ = std::fs::remove_file(&path);
            Scratch(path)
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
        }
    }

    fn ids(defs: &[&Def]) -> Vec<&'static str> {
        defs.iter().map(|d| d.id).collect()
    }

    #[test]
    fn the_lists_add_up_and_each_is_whole() {
        let points = |game| ALL.iter().filter(|d| d.game == game).map(|d| d.points).sum::<u32>();
        assert_eq!((points(Game::Poom), points(Game::Rock), points(Game::Pimpbox)), (500, 300, 200));
        let count = |game| ALL.iter().filter(|d| d.game == game).count();
        assert!((12..=20).contains(&count(Game::Poom)) && (10..=15).contains(&count(Game::Rock)) && (6..=10).contains(&count(Game::Pimpbox)));
        for (i, d) in ALL.iter().enumerate() {
            assert!(d.id.starts_with(d.game.key()) && d.id.split_once('.').is_some(), "{}", d.id);
            assert!(ALL[..i].iter().all(|other| other.id != d.id), "{} twice", d.id);
            assert!(!d.name.t().is_empty() && !d.about.t().is_empty() && !d.about.t().contains('{'), "{}", d.id);
            assert!(d.points > 0 && d.points % 5 == 0, "{}", d.id);
        }
    }

    #[test]
    fn a_file_that_cant_be_read_isnt_written_over() {
        use std::os::windows::fs::OpenOptionsExt;
        let scratch = Scratch::new("unread");
        let kept = Kept::default().text();
        std::fs::write(&scratch.0, format!("{kept}\n# yours\n")).unwrap();
        // Another program has it to itself.
        let held = std::fs::OpenOptions::new().read(true).share_mode(0).open(&scratch.0).unwrap();
        let mut t = Tracker::at(scratch.0.clone());
        assert!(t.unread);
        t.dirty = true;
        t.save();
        drop(held);
        assert!(std::fs::read_to_string(&scratch.0).unwrap().ends_with("# yours\n"));
        // Let go of, it's read, in time.
        t.saved = Instant::now().checked_sub(SAVE_EVERY).unwrap();
        t.follow();
        assert!(!t.unread);
        // One that makes no sense is kept aside.
        std::fs::write(&scratch.0, "nonsense = [").unwrap();
        let t = Tracker::at(scratch.0.clone());
        let aside = scratch.0.with_extension("toml.broken");
        assert!(!t.unread && std::fs::read_to_string(&aside).unwrap() == "nonsense = [");
        std::fs::remove_file(aside).unwrap();
    }

    #[test]
    fn playing_poom_unlocks_what_it_does() {
        let scratch = Scratch::new("poom");
        let mut t = Tracker::at(scratch.0.clone());
        t.event(Game::Poom, "kill monster=troop weapon=pistol", 14);
        assert_eq!(ids(&t.card(false).unwrap()), ["poom.taskbar_violence"]);
        assert!(scratch.0.is_file(), "written at once");
        for _ in 0..99 {
            t.event(Game::Poom, "kill monster=possessed weapon=shotgun", 14);
        }
        assert_eq!(ids(&t.card(false).unwrap()), ["poom.pest_control"]);
        t.event(Game::Poom, "kill monster=cyborg weapon=fist", 14);
        assert_eq!(ids(&t.card(false).unwrap()), ["poom.hands_on", "poom.performance_review"]);
        t.event(Game::Poom, "done map=E1M1 skill=5 time=25 par=30 kills=20/20 items=0/10 secrets=3/3 health=4 hurt=yes exit=normal", 14);
        // The tenth unlocked is an achievement hunter's.
        assert_eq!(ids(&t.card(false).unwrap()), ["poom.out_of_office", "poom.clocked_out_early", "poom.clean_desk", "poom.nosy_neighbor", "poom.hanging_by_a_pixel", "poom.nightmare_shift", "pimpbox.hunter"]);
        t.event(Game::Poom, "done map=E1M2 skill=3 time=99 par=30 kills=0/12 items=0/10 secrets=0/0 health=100 hurt=no exit=normal", 14);
        assert_eq!(ids(&t.card(false).unwrap()), ["poom.conscientious_objector", "poom.not_a_scratch"]);
        // A level with nothing in it is nobody's clean desk.
        t.event(Game::Poom, "done map=E1M3 skill=3 time=99 par=0 kills=0/0 items=0/0 secrets=0/0 health=100 hurt=no exit=normal", 14);
        assert!(t.card(false).is_none());
        t.event(Game::Poom, "died by=self map=E1M3 time=10", 14);
        t.event(Game::Poom, "died by=troop map=E1M3 time=10", 14);
        t.event(Game::Poom, "cheat code=god", 14);
        assert_eq!(ids(&t.card(false).unwrap()), ["poom.self_own", "poom.cheat_sheet"]);
        for _ in 0..10 {
            t.event(Game::Poom, "infight monster=troop", 14);
        }
        t.event(Game::Poom, "weapon got=bfg", 14);
        t.event(Game::Poom, "ended episode=1 map=E1M8 skill=3", 2);
        assert_eq!(ids(&t.card(false).unwrap()), ["poom.office_politics", "poom.overcompensating", "pimpbox.night_shift", "poom.shipped_it"]);
        // Kept, and read back.
        t.save();
        let again = Tracker::at(scratch.0.clone());
        assert_eq!(again.kept, t.kept);
        assert_eq!(again.kept.count(KILLS), 101);
    }

    #[test]
    fn playing_rock_unlocks_what_it_does() {
        let scratch = Scratch::new("rock");
        let mut t = Tracker::at(scratch.0.clone());
        t.event(Game::Rock, "finished place=6 of=6 track=0 mode=practice difficulty=easy time=180", 14);
        assert_eq!(ids(&t.card(false).unwrap()), ["rock.commute", "rock.participation"]);
        t.event(Game::Rock, "finished place=1 of=6 track=1 mode=practice difficulty=hard time=180", 14);
        assert_eq!(ids(&t.card(false).unwrap()), ["rock.food_chain", "rock.rock_hard", "rock.bronze"]);
        for track in 2..8 {
            t.event(Game::Rock, &format!("finished place=4 of=6 track={track} mode=tournament difficulty=easy time=180"), 14);
        }
        t.event(Game::Rock, "finished place=4 of=6 track=8 mode=tournament difficulty=easy time=180", 14);
        assert_eq!(ids(&t.card(false).unwrap()), ["rock.world_tour"]);
        for kind in CAR_WEAPONS.iter().chain(&["torpedo"]) {
            t.event(Game::Rock, &format!("weapon kind={kind}"), 14);
        }
        assert_eq!(ids(&t.card(false).unwrap()), ["rock.full_arsenal"]);
        assert_eq!((t.kept.count(NITRO), t.kept.count(THROWN)), (1, 8), "the torpedo's thrown, though it isn't a car's");
        for _ in 0..100 {
            t.event(Game::Rock, "lap n=1 of=3", 14);
        }
        t.event(Game::Rock, "wrongway track=3", 14);
        t.event(Game::Rock, "champion difficulty=medium", 14);
        assert_eq!(ids(&t.card(false).unwrap()), ["rock.circles", "rock.scenic_route", "rock.ancient_history", "pimpbox.hunter", "rock.history_major"]);
        // Whatever ROCK says that isn't one of its words, and POOM's words from ROCK, do nothing but count as play.
        t.event(Game::Rock, "kill monster=cyborg weapon=fist", 14);
        t.event(Game::Rock, "finished place=one", 14);
        assert!(t.card(false).is_none());
    }

    #[test]
    fn watching_counts_time_and_rounds() {
        let scratch = Scratch::new("watching");
        let mut t = Tracker::at(scratch.0.clone());
        let start = Instant::now();
        t.watching(true, false, start);
        // An hour of ATTRACT, a second at a time, and Smart-o-Matic for part of it; a long gap counts a few seconds at most.
        for s in 1..=3599u64 {
            t.watching(true, s % 2 == 0, start + Duration::from_secs(s));
        }
        assert!(t.card(false).is_none());
        t.watching(true, false, start + Duration::from_secs(3600 + 3600));
        assert_eq!(ids(&t.card(false).unwrap()), ["pimpbox.couch_potato"]);
        assert_eq!(t.kept.count(ATTRACT), 3604);
        assert_eq!(t.kept.count(SMART), 1799);
        for _ in 0..20 {
            t.round_shown();
        }
        assert_eq!(ids(&t.card(false).unwrap()), ["pimpbox.backseat_gamer"]);
        let (shown, have, all) = board_in(&t.kept, Game::Pimpbox);
        assert_eq!((have, all), (40, 200));
        let surfer = shown.iter().find(|s| s.def.id == "pimpbox.channel_surfer").unwrap();
        assert_eq!(surfer.progress, Some((29, 60)), "in minutes");
        assert!(shown.iter().find(|s| s.def.id == "pimpbox.couch_potato").unwrap().progress.is_none(), "unlocked");
        assert!(shown.iter().find(|s| s.def.id == "pimpbox.furniture").unwrap().progress.is_none(), "a secret's progress would give it away");
        assert_eq!((amount(0), amount(200), amount(1000), amount(1_234_567)), ("0".into(), "200".into(), "1,000".into(), "1,234,567".into()));
    }

    #[test]
    fn both_games_and_everything_else() {
        let scratch = Scratch::new("all");
        let mut t = Tracker::at(scratch.0.clone());
        t.event(Game::Poom, "secret found=1 of=3", 14);
        t.event(Game::Rock, "lap n=1 of=3", 14);
        assert_eq!(ids(&t.card(false).unwrap()), ["poom.behind_the_couch", "pimpbox.two_cartridges"]);
        // Everything but the last: the last unlocks the completionist's too.
        for def in ALL.iter().filter(|d| d.id != "pimpbox.completionist" && d.id != "rock.bronze") {
            t.unlock(def.id);
        }
        assert!(!t.unlocked("pimpbox.completionist"));
        t.unlock("rock.bronze");
        assert!(t.unlocked("pimpbox.completionist"));
        assert_eq!(board_in(&t.kept, Game::Rock).1, 300);
    }

    #[test]
    fn the_console_is_told_each_once_and_the_card_gathers_what_waits() {
        let scratch = Scratch::new("told");
        let mut t = Tracker::at(scratch.0.clone());
        assert!(!t.console_news());
        t.event(Game::Poom, "kill monster=troop weapon=pistol", 14);
        assert!(t.console_news() && !t.console_news());
        let lines = t.console_lines();
        assert!(lines.starts_with("achievement\t1\t10\t") && lines.ends_with('\n'), "{lines}");
        t.event(Game::Poom, "secret found=1 of=3", 14);
        assert!(t.console_lines().lines().count() == 2 && t.console_lines().contains("achievement\t2\t10\t"));
        // The card: the first, then both while it's still to come on screen, then only what's new.
        t.news.clear();
        t.event(Game::Poom, "weapon got=bfg", 14);
        assert_eq!(ids(&t.card(false).unwrap()), ["poom.overcompensating"]);
        t.event(Game::Poom, "died by=world map=E1M1 time=3", 14);
        assert_eq!(ids(&t.card(true).unwrap()), ["poom.overcompensating", "poom.workplace_hazard"]);
        t.event(Game::Poom, "cheat code=god", 14);
        assert_eq!(ids(&t.card(false).unwrap()), ["poom.cheat_sheet"]);
    }

    #[test]
    fn the_card_waits_for_the_consoles_toasts_to_have_had_their_turn() {
        let scratch = Scratch::new("waits");
        let mut t = Tracker::at(scratch.0.clone());
        t.event(Game::Poom, "kill monster=troop weapon=pistol", 14);
        assert!(t.card_when_shown(false).is_none(), "not while its toast is still coming in");
        t.news_since = Some(Instant::now() - TOAST + Duration::from_millis(500));
        assert!(t.card_when_shown(false).is_none(), "nor just before it's gone");
        // Two queued: the second toast's turn too.
        t.event(Game::Poom, "secret found=1 of=3", 14);
        t.news_since = Some(Instant::now() - TOAST - Duration::from_millis(100));
        assert!(t.card_when_shown(false).is_none(), "the second is still to show");
        t.news_since = Some(Instant::now() - TOAST * 2 - Duration::from_millis(100));
        let card = t.card_when_shown(false).unwrap();
        assert_eq!(card.len(), 2, "both on the one card");
        assert!(t.news_since.is_none() && t.card_when_shown(false).is_none(), "and nothing more till the next");
        // However many queue, never more than half a minute.
        for _ in 0..40 {
            t.news.push(card[0]);
        }
        t.news_since = Some(Instant::now() - CARD_WAITS_AT_MOST - Duration::from_millis(100));
        assert!(t.card_when_shown(false).is_some());
    }

    #[test]
    fn a_reset_by_somebody_else_is_followed() {
        let scratch = Scratch::new("reset");
        let mut t = Tracker::at(scratch.0.clone());
        t.event(Game::Poom, "kill monster=troop weapon=pistol", 14);
        assert!(t.unlocked("poom.taskbar_violence"));
        // The settings' Reset, as it writes the file; a moment later, so that the file's time differs where its length might not.
        std::thread::sleep(Duration::from_millis(20));
        crate::config::write_whole(&scratch.0, Kept::default().text()).unwrap();
        t.event(Game::Poom, "infight monster=troop", 14);
        assert!(!t.unlocked("poom.taskbar_violence"), "read again");
        assert_eq!((t.kept.count(KILLS), t.kept.count(INFIGHTS)), (0, 1));
        // Taken away altogether, it's nothing.
        std::fs::remove_file(&scratch.0).unwrap();
        t.round_shown();
        assert_eq!(t.kept.count(INFIGHTS), 0);
    }

    #[test]
    fn the_file_is_plain_and_whatever_isnt_ours_in_it_is_nothing() {
        let scratch = Scratch::new("file");
        let mut t = Tracker::at(scratch.0.clone());
        t.event(Game::Rock, "weapon kind=bone", 14);
        t.save();
        let text = std::fs::read_to_string(&scratch.0).unwrap();
        assert!(text.starts_with("# The PIMPBOX's achievements") && text.contains("[counts]") && text.contains("\"rock.thrown\" = 1"), "{text}");
        std::fs::write(&scratch.0, "this isn't toml [").unwrap();
        assert_eq!(Tracker::at(scratch.0.clone()).kept, Kept::default());
        std::fs::write(&scratch.0, "[unlocked]\n\"poom.no_such_thing\" = 5\n\"poom.out_of_office\" = 6\n").unwrap();
        let (shown, have, _) = board_in(&Tracker::at(scratch.0.clone()).kept, Game::Poom);
        assert_eq!((have, shown.iter().filter(|s| s.unlocked.is_some()).count()), (10, 1));
    }

    #[test]
    fn the_daemons_own_is_never_yours_in_a_test() {
        assert!(file().starts_with(std::env::temp_dir()), "{}", file().display());
        assert_eq!((Game::from_said("POOM"), Game::from_said("ROCK"), Game::from_said("DOOM")), (Some(Game::Poom), Some(Game::Rock), None));
    }
}
