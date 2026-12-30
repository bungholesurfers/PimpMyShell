//! Something true about the song that's on, now and then: most of it's true all day, and some of it only for a moment, and then that's when
//! it's said. Nothing's said that isn't known: a player that doesn't say how long the song is, a listener that's switched off or came in late,
//! a station nobody's heard from, each only leaves less to say.

use windows::Win32::Foundation::SYSTEMTIME;

use super::Song;
use super::cue::Scene;
use super::programme::{Brief, Known};
use crate::feed::motion::ease::chance;
use crate::lang::ph1 as t;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Fact {
    // For the moment they come true.
    BeganYesterday,
    NoKick,
    PastTheTank,
    FirstKick,
    GoneQuiet,
    HalfOver,
    // Of a few songs, or some of the time.
    EndsTomorrow,
    YearOver,
    Morning,
    Again,
    SameName,
    NoE,
    Parentheses,
    Remaster,
    Answer,
    Hit,
    Radio,
    Egg,
    Compressions,
    // Of nearly any song.
    Beats,
    Counted,
    Letters,
    InOrder,
    Tank,
    Speed,
    Floppies,
    Walked,
    SpedUp,
    OnHold,
    Laps,
    Modem,
    Sunlight,
    NotVideo,
    Crabs,
    OnThisOne,
}

const CUED: [Fact; 6] = [Fact::BeganYesterday, Fact::NoKick, Fact::PastTheTank, Fact::FirstKick, Fact::GoneQuiet, Fact::HalfOver];
const FEW: [Fact; 13] = [Fact::EndsTomorrow, Fact::YearOver, Fact::Morning, Fact::Again, Fact::SameName, Fact::NoE, Fact::Parentheses, Fact::Remaster, Fact::Answer, Fact::Hit, Fact::Radio, Fact::Egg, Fact::Compressions];
const MANY: [Fact; 16] = [Fact::Beats, Fact::Counted, Fact::Letters, Fact::InOrder, Fact::Tank, Fact::Speed, Fact::Floppies, Fact::Walked, Fact::SpedUp, Fact::OnHold, Fact::Laps, Fact::Modem, Fact::Sunlight, Fact::NotVideo, Fact::Crabs, Fact::OnThisOne];

/// What a fact's worked out from.
pub(super) struct Of<'a> {
    pub song: &'a Song,
    /// How far into it it is, in seconds, and how long it is, if its player says.
    pub into: f64,
    pub long: Option<f64>,
    pub known: &'a Known,
    pub scene: Scene,
    pub loud: f32,
    pub heat: f32,
    /// How full the station's tank is, in percent, if it's been said; and how long it takes round the Earth, in seconds.
    pub tank: Option<f64>,
    pub lap: Option<f64>,
    /// Whether there's a halftime, which says the same.
    pub half: bool,
    pub now: SYSTEMTIME,
}

impl<'a> Of<'a> {
    pub fn now(song: &'a Song, b: &'a Brief) -> Of<'a> {
        let station = crate::iss::now().reading;
        let lap = station.as_ref().and_then(|r| r.orbit).and_then(|o| {
            let long = |v: [f64; 3]| v.iter().map(|x| x * x).sum::<f64>().sqrt();
            let lap = long(o.r) * std::f64::consts::TAU / long(o.v);
            (4800.0..6600.0).contains(&lap).then_some(lap)
        });
        Of {
            song,
            into: b.into as f64 / 1000.0,
            long: (song.long > 0).then_some(song.long as f64 / 1000.0),
            known: &b.facts,
            scene: b.cue.scene,
            loud: b.cue.loud,
            heat: b.heat,
            tank: station.and_then(|r| r.urine).map(f64::from).filter(|t| (0.0..=100.0).contains(t)),
            lap,
            half: b.half.is_some(),
            now: unsafe { windows::Win32::System::SystemInformation::GetLocalTime() },
        }
    }

    /// Seconds since midnight.
    fn day(&self) -> f64 {
        f64::from(self.now.wHour) * 3600.0 + f64::from(self.now.wMinute) * 60.0 + f64::from(self.now.wSecond)
    }

    /// Which day of the year it is, the first 0, and how many there are in it.
    fn year(&self) -> (f64, f64) {
        let y = u32::from(self.now.wYear);
        let leap = u32::from(y.is_multiple_of(4) && (!y.is_multiple_of(100) || y.is_multiple_of(400)));
        const MONTHS: [u32; 12] = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
        let month = usize::from(self.now.wMonth).clamp(1, 12) - 1;
        let before: u32 = MONTHS[..month].iter().sum::<u32>() + if month > 1 { leap } else { 0 };
        (f64::from(before + u32::from(self.now.wDay).max(1) - 1), f64::from(365 + leap))
    }

    fn left(&self) -> Option<f64> {
        self.long.map(|l| (l - self.into).max(0.0))
    }
}

/// `secs` as a clock has it: 1:04.
fn clock(secs: f64) -> String {
    let s = secs.max(0.0) as u64;
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}

/// A CD's worth of a song fills a floppy disk in this many seconds.
const A_FLOPPY: f64 = 1_474_560.0 / 176_400.0;

impl Fact {
    /// What it says, if it's true: now, and again for as long as it's up, for one that counts.
    pub fn says(self, o: &Of) -> Option<String> {
        let (title, k) = (o.song.title.trim(), o.known);
        let letters = || title.chars().filter(|c| c.is_alphabetic()).count();
        let plain = |yes: bool, text: &str| yes.then(|| text.to_string());
        let lower = || title.to_lowercase();
        match self {
            Fact::BeganYesterday => plain(o.day() < 4.0 && k.unbroken && o.into > o.day() + 2.0, if (o.now.wMonth, o.now.wDay) == (1, 1) { t::BEGAN_LAST_YEAR.t() } else { t::BEGAN_YESTERDAY.t() }),
            Fact::NoKick => k.since_kick.filter(|s| *s >= 6.0 && k.kicks >= 40 && k.tempo.is_some() && k.sounds).map(|s| t::NO_KICK.with(&[("n", &(s as u32))])),
            Fact::PastTheTank => {
                let tank = o.tank.filter(|p| (10.0..=90.0).contains(p))?;
                let past = o.into - o.long.filter(|l| *l > 60.0)? * tank / 100.0;
                (0.0..7.0).contains(&past).then(|| t::PAST_THE_TANK.with(&[("n", &tank.round())]))
            }
            Fact::FirstKick => k.first_kick.filter(|first| k.whole && *first >= 40.0 && (4..12).contains(&k.kicks)).map(|first| t::FIRST_KICK.with(&[("at", &clock(f64::from(first)))])),
            Fact::GoneQuiet => plain(letters() >= 4 && title == title.to_uppercase() && title != lower() && k.sounds && o.into > 60.0 && o.loud < 0.2 && o.heat < 0.3, t::GONE_QUIET.t()),
            Fact::HalfOver => plain(!o.half && o.long.is_some_and(|l| l > 60.0 && (0.0..7.0).contains(&(o.into - l / 2.0))), t::HALF_OVER.t()),
            Fact::EndsTomorrow => {
                let ends = o.day() + o.left()?;
                plain(ends > 86_400.0, if (o.now.wMonth, o.now.wDay) == (12, 31) { t::ENDS_NEXT_YEAR.t() } else { t::ENDS_TOMORROW.t() })
            }
            Fact::YearOver => {
                let (day, days) = o.year();
                (o.now.wMonth >= 10).then(|| t::YEAR_OVER.with(&[("year", &o.now.wYear), ("n", &(((day + o.day() / 86_400.0) / days * 100.0) as u32))]))
            }
            Fact::Morning => (2..5).contains(&o.now.wHour).then(|| t::IN_THE_MORNING.with(&[("at", &format!("{}:{:02}", o.now.wHour, o.now.wMinute))])),
            Fact::Again => (k.plays > 1).then(|| t::AGAIN.with(&[("n", &k.plays)])),
            Fact::SameName => plain(!title.is_empty() && o.song.album.trim() == title, t::SAME_NAME.t()),
            Fact::NoE => plain(title.is_ascii() && letters() > 5 && !lower().contains('e'), t::NO_E.t()),
            Fact::Parentheses => {
                let (mut deep, mut inside) = (0u32, 0);
                for c in title.chars() {
                    match c {
                        '(' | '[' => deep += 1,
                        ')' | ']' => deep = deep.saturating_sub(1),
                        c if c.is_alphanumeric() && deep > 0 => inside += 1,
                        _ => {}
                    }
                }
                plain(inside * 2 > title.chars().filter(|c| c.is_alphanumeric()).count(), t::PARENTHESES.t())
            }
            Fact::Remaster => {
                let year = [title, o.song.album.as_str()].iter().filter(|l| l.to_lowercase().contains("remaster")).find_map(|l| l.split(|c: char| !c.is_ascii_digit()).find_map(|w| w.parse::<u16>().ok().filter(|y| w.len() == 4 && (1980..=o.now.wYear).contains(y))))?;
                (o.now.wYear - year >= 5).then(|| t::REMASTER.with(&[("n", &(o.now.wYear - year))]))
            }
            Fact::Answer => o.left().filter(|l| title.ends_with(['?', '？']) && *l > 20.0).map(|l| t::ANSWER.with(&[("at", &clock(l))])),
            Fact::Hit => plain(o.song.album.to_lowercase().split(|c: char| !c.is_alphanumeric()).any(|w| w == "hits"), t::A_HIT.t()),
            Fact::Radio => plain(lower().contains("radio edit"), t::FOR_THE_RADIO.t()),
            Fact::Egg => plain(o.long.is_some_and(|l| (300.0..=390.0).contains(&l)), t::AN_EGG.t()),
            Fact::Compressions => plain(k.tempo.is_some_and(|b| (100.0..=120.0).contains(&b)), t::COMPRESSIONS.t()),
            Fact::Beats => k.tempo.map(|b| t::BEATS.with(&[("n", &b.round())])),
            Fact::Counted => {
                let left = o.left().filter(|l| *l < o.into && *l > 12.0)?;
                (k.whole && k.kicks > 20 && k.snaps > 20).then(|| t::COUNTED.with(&[("n", &k.kicks), ("snares", &k.snaps), ("at", &clock(left))]))
            }
            Fact::Letters => (letters() > 0).then(|| t::LETTERS.with(&[("n", &letters())])),
            Fact::InOrder => {
                let mut all: Vec<char> = title.chars().filter(|c| !c.is_whitespace()).collect();
                let fits = (5..=16).contains(&all.len()) && all.iter().all(char::is_ascii_alphabetic);
                all.iter_mut().for_each(|c| c.make_ascii_uppercase());
                let was = all.clone();
                all.sort_unstable();
                (fits && was != all).then(|| t::IN_ORDER.with(&[("letters", &all.into_iter().collect::<String>())]))
            }
            Fact::Tank => o.tank.map(|p| t::TANK.with(&[("n", &p.round())])),
            Fact::Speed => k.unbroken.then(|| t::SPEED.with(&[("n", &((o.into * 7.7) as u32))])),
            Fact::Floppies => o.long.filter(|l| (60.0..=600.0).contains(l)).map(|l| t::FLOPPIES.with(&[("n", &((o.into.min(l) / A_FLOPPY) as u32 + 1)), ("all", &((l / A_FLOPPY).ceil() as u32))])),
            Fact::Walked => {
                let (long, tempo) = (o.long?, f64::from(k.tempo.filter(|b| (80.0..=140.0).contains(b))?));
                Some(t::WALKED.with(&[("n", &((long * tempo / 60.0 * 0.075).round() as u32 * 10))]))
            }
            Fact::SpedUp => {
                // Seven octaves up: how many half tones over middle C, and how far off one of them.
                let up = (f64::from(k.tempo?) / 60.0 * 128.0 / 261.626).log2() * 12.0;
                let note = t::NOTES.t().split(',').nth((up.round() as i32).rem_euclid(12) as usize)?.trim();
                ((up - up.round()).abs() < 0.4).then(|| t::SPED_UP.with(&[("note", &note)]))
            }
            Fact::OnHold => plain(k.bands[..3].iter().all(|b| *b > 0.25) && k.bands[17..].iter().all(|b| *b > 0.2), t::ON_HOLD.t()),
            Fact::Laps => o.long.filter(|l| (90.0..=900.0).contains(l)).zip(o.lap).map(|(l, lap)| t::LAPS.with(&[("n", &((lap / l).round() as u32))])),
            Fact::Modem => {
                let long = o.long.filter(|l| k.unbroken && (120.0..=1200.0).contains(l))?;
                let by = ((o.day() - o.into + long * 128.0 / 44.0).rem_euclid(86_400.0) / 60.0) as u32;
                Some(t::ON_A_MODEM.with(&[("at", &format!("{}:{:02}", by / 60, by % 60))]))
            }
            Fact::Sunlight => {
                // The Sun's nearest on about the 4th of January.
                let (day, _) = o.year();
                let far = 499.0 * (1.0 - 0.0167 * ((day - 3.0) / 365.25 * std::f64::consts::TAU).cos());
                let since = o.into - far;
                (k.unbroken && !(-10.0..8.0).contains(&since)).then(|| if since < 0.0 { t::SUNLIGHT_BEFORE.t().to_string() } else { t::SUNLIGHT.with(&[("at", &clock(since))]) })
            }
            Fact::NotVideo => Some(t::NOT_VIDEO.t().to_string()),
            Fact::Crabs => plain(!o.scene.drawn(), t::CRABS.t()),
            Fact::OnThisOne => Some(
                match o.scene {
                    Scene::Tunnel => t::ON_TUNNEL,
                    Scene::Litmus => t::ON_LITMUS,
                    Scene::Tank => t::ON_TANK,
                    Scene::Rave => t::ON_RAVE,
                    Scene::Mine => t::ON_MINE,
                    Scene::Country => t::ON_COUNTRY,
                    Scene::Dish => t::ON_DISH,
                    Scene::Wheel => t::ON_WHEEL,
                    Scene::Backline => t::ON_BACKLINE,
                    Scene::Fridge => t::ON_FRIDGE,
                    Scene::Downstairs => t::ON_DOWNSTAIRS,
                    Scene::Ubend => t::ON_UBEND,
                    Scene::Mud => t::ON_MUD,
                    Scene::Opera => t::ON_OPERA,
                    Scene::Podcast => t::ON_PODCAST,
                    Scene::Green => t::ON_GREEN,
                    Scene::Freeway => t::ON_FREEWAY,
                }
                .t()
                .to_string(),
            ),
        }
    }

    /// Whether what it says goes on counting while it's up. The rest is said once, and stays as it was said.
    pub fn counts(self) -> bool {
        matches!(self, Fact::NoKick | Fact::Answer | Fact::Counted | Fact::Floppies | Fact::Sunlight)
    }

    /// One that's just come true, if one has: `said` are the ones that have been said lately.
    pub fn cued(o: &Of, said: impl Fn(Fact) -> bool, seed: u32) -> Option<Fact> {
        CUED.into_iter().filter(|f| !said(*f)).filter(|f| *f != Fact::HalfOver || chance(seed, 31) < 0.4).find(|f| f.says(o).is_some())
    }

    /// The next one there's time for: sooner one that's only true of a few songs.
    pub fn next(o: &Of, said: impl Fn(Fact) -> bool, seed: u32) -> Option<Fact> {
        let of = |all: &[Fact], what: u32| {
            let can: Vec<Fact> = all.iter().copied().filter(|f| !said(*f) && f.says(o).is_some()).collect();
            (!can.is_empty()).then(|| can[(chance(seed, what) * can.len() as f32) as usize % can.len()])
        };
        let few = if chance(seed, 32) < 0.65 { of(&FEW, 33) } else { None };
        few.or_else(|| of(&MANY, 34)).or_else(|| of(&FEW, 35))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(month: u16, day: u16, hour: u16, minute: u16, second: u16) -> SYSTEMTIME {
        SYSTEMTIME { wYear: 2026, wMonth: month, wDay: day, wHour: hour, wMinute: minute, wSecond: second, ..Default::default() }
    }

    fn said(fact: Fact, song: &Song, into: f64, known: Known, now: SYSTEMTIME) -> Option<String> {
        let o = Of { song, into, long: (song.long > 0).then_some(song.long as f64 / 1000.0), known: &known, scene: Scene::Mine, loud: 0.8, heat: 0.6, tank: Some(60.0), lap: Some(5570.0), half: false, now };
        fact.says(&o)
    }

    fn song(title: &str, album: &str, long: i64) -> Song {
        Song { title: title.into(), album: album.into(), artist: "The Alkalines".into(), playing: true, long: long * 1000, ..Song::default() }
    }

    const NOON: (u16, u16) = (12, 0);

    #[test]
    fn what_it_says_of_a_title_is_true() {
        let noon = at(3, 4, NOON.0, NOON.1, 0);
        let of = |f: Fact, title: &str, album: &str| said(f, &song(title, album, 200), 30.0, Known::default(), noon);
        assert!(of(Fact::Parentheses, "Go (The Really Long Extended Night Mix)", "").is_some());
        assert!(of(Fact::Parentheses, "Going Down To The Sea (Live)", "").is_none());
        assert!(of(Fact::Remaster, "Song - 2011 Remaster", "").unwrap().contains("15"));
        assert!(of(Fact::Remaster, "Song", "Album (Remastered 2024)").is_none(), "that's nothing yet");
        assert!(of(Fact::Remaster, "1999", "").is_none());
        assert!(of(Fact::Hit, "Song", "Their Greatest Hits").is_some() && of(Fact::Hit, "Song", "Whitsun").is_none());
        assert!(of(Fact::InOrder, "Loving Doing It", "").is_some_and(|t| t.contains("DGGIIILNNOOTV")), "{:?}", of(Fact::InOrder, "Loving Doing It", ""));
        assert!(of(Fact::InOrder, "It's 5", "").is_none());
        assert!(of(Fact::NoE, "Down South", "").is_some() && of(Fact::NoE, "Down There", "").is_none());
        assert!(of(Fact::Answer, "Where Did It Go?", "").is_some_and(|t| t.contains("2:50")));
    }

    #[test]
    fn what_it_says_of_the_time_is_true() {
        let s = song("Song", "", 300);
        let whole = Known { unbroken: true, ..Known::default() };
        let ends = |into: f64, now| said(Fact::EndsTomorrow, &s, into, whole.clone(), now);
        assert!(ends(100.0, at(6, 1, 23, 57, 0)).is_some_and(|t| t == t::ENDS_TOMORROW.t()));
        assert!(ends(100.0, at(12, 31, 23, 57, 0)).is_some_and(|t| t == t::ENDS_NEXT_YEAR.t()));
        assert!(ends(100.0, at(6, 1, 23, 50, 0)).is_none());
        let began = |into: f64, now| said(Fact::BeganYesterday, &s, into, whole.clone(), now);
        assert!(began(100.0, at(6, 2, 0, 0, 1)).is_some() && began(100.0, at(6, 2, 0, 5, 1)).is_none());
        assert!(said(Fact::YearOver, &s, 1.0, Known::default(), at(12, 31, 23, 0, 0)).is_some_and(|t| t.contains("99")));
        assert!(said(Fact::YearOver, &s, 1.0, Known::default(), at(5, 31, 23, 0, 0)).is_none());
        assert!(said(Fact::Modem, &s, 60.0, whole.clone(), at(6, 1, 12, 1, 0)).is_some_and(|t| t.contains("12:14")), "five minutes of it take fourteen and a half");
        assert_eq!(said(Fact::Sunlight, &s, 60.0, whole.clone(), at(6, 1, 12, 1, 0)).as_deref(), Some(t::SUNLIGHT_BEFORE.t()));
        assert!(said(Fact::Sunlight, &song("Song", "", 900), 600.0, whole, at(1, 4, 12, 0, 0)).is_some_and(|t| t.contains("1:49")), "8:10 away, that day");
    }

    #[test]
    fn what_it_says_of_the_beat_is_true() {
        let s = song("Song", "", 240);
        let noon = at(3, 4, NOON.0, NOON.1, 0);
        let beat = |tempo: f32| Known { tempo: Some(tempo), ..Known::default() };
        assert!(said(Fact::Walked, &s, 9.0, beat(120.0), noon).is_some_and(|t| t.contains("360")));
        assert!(said(Fact::SpedUp, &s, 9.0, beat(120.0), noon).is_some_and(|t| t.contains(" C")), "256 Hz");
        assert!(said(Fact::SpedUp, &s, 9.0, beat(103.1), noon).is_some_and(|t| t.contains(" A.")), "220 Hz");
        assert!(said(Fact::Compressions, &s, 9.0, beat(110.0), noon).is_some() && said(Fact::Compressions, &s, 9.0, beat(130.0), noon).is_none());
        let quiet = |since: f32, kicks: usize| said(Fact::NoKick, &s, 99.0, Known { since_kick: Some(since), kicks, sounds: true, ..beat(120.0) }, noon);
        assert!(quiet(9.7, 60).is_some_and(|t| t.contains(" 9 ")) && quiet(3.0, 60).is_none() && quiet(9.0, 10).is_none());
    }

    #[test]
    fn theres_always_something_to_say_and_never_the_same_twice() {
        let known = Known::default();
        let s = song("Song", "", 240);
        let mut said: Vec<Fact> = Vec::new();
        for i in 0..8 {
            let o = Of { song: &s, into: 30.0, long: Some(240.0), known: &known, scene: Scene::Tunnel, loud: 0.8, heat: 0.6, tank: None, lap: None, half: true, now: at(3, 4, 12, 0, 0) };
            let Some(f) = Fact::next(&o, |f| said.contains(&f), i) else { break };
            assert!(f.says(&o).is_some_and(|t| t.chars().count() <= 96));
            said.push(f);
        }
        assert!(said.len() >= 4, "{said:?}");
    }
}
