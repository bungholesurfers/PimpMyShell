//! What the card beside the remote says while a set's on pH1 (the TAP's `ph1.rs`): whose look is on, which video and how far along it is, and
//! what's heard of the song. A set's room writes down what it has just drawn (`On`), and this says it, as lines of the set's `info`.

use super::cue::Scene;
use super::house::IDENTS;
use super::shows::Kind;
use super::{Song, houses};
use crate::lang::ph1 as t;

/// What's between two videos, or that nothing is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Stage {
    Ident(usize),
    Show(Kind),
    Opening,
    Video,
    Closing,
}

/// What a room has just drawn of a song.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct On {
    /// Whose look it is, and who had the song before them, if it's been taken over.
    pub house: usize,
    pub before: Option<usize>,
    /// The video, by where it's set, and which of the song's it is, from 0; none before the first.
    pub video: Option<(i64, Scene)>,
    pub stage: Stage,
    /// How long until the next cut, in seconds, if there's to be one.
    pub next: Option<f32>,
    /// How far into the song it is, in ms.
    pub into: i64,
    /// Whether anybody listens; the beats a minute, once they're known; the kicks and snares so far; and how much has been going on, 0 to 1.
    pub listens: bool,
    pub tempo: Option<f32>,
    pub hits: (usize, u32),
    pub heat: f32,
}

/// `s` seconds, as a player shows it.
fn clock(s: i64) -> String {
    format!("{}:{:02}", s.max(0) / 60, s.max(0) % 60)
}

/// How acid a song is with so much going on in it: 7 for nothing at all, and 1 for everything.
fn acid(heat: f32) -> u32 {
    7 - (heat.clamp(0.0, 1.0) * 6.0).round() as u32
}

/// The card's lines for `song`, as `on` has it; or for nothing playing.
pub(super) fn lines(song: Option<&Song>, on: Option<&On>) -> String {
    let Some((song, on)) = song.zip(on) else {
        return format!("ph1_look\t{}\nph1_about\t{}\n", t::CARD_NO_SONG.t(), t::CARD_NO_SONG_SAYS.t());
    };
    let about = match on.before {
        Some(before) => t::CARD_TAKEN.with(&[("name", &houses::name(before))]),
        None => houses::about(on.house).to_string(),
    };
    let place = on.video.map_or_else(String::new, |(n, scene)| format!("{}. {}", n + 1, scene.name()));
    let stage = match on.stage {
        _ if !song.playing => t::CARD_PAUSED.t().to_string(),
        Stage::Ident(n) => t::CARD_IDENT.with(&[("n", &(n + 1)), ("all", &IDENTS)]),
        Stage::Show(kind) => kind.name().to_string(),
        Stage::Opening => t::CARD_OPENING.t().to_string(),
        Stage::Video => t::CARD_VIDEO.t().to_string(),
        Stage::Closing => t::CARD_CLOSING.t().to_string(),
    };
    let next = on.next.filter(|_| song.playing).map_or_else(String::new, |s| t::CARD_NEXT.with(&[("at", &clock(s.ceil() as i64))]));
    let (beats, hits) = match on.tempo {
        _ if !on.listens => (t::CARD_DEAF.t().to_string(), t::CARD_DEAF_SAYS.t().to_string()),
        Some(bpm) => (t::CARD_BEATS.with(&[("n", &(bpm.round() as u32))]), t::CARD_HITS.with(&[("n", &on.hits.0), ("snares", &on.hits.1)])),
        None => (t::CARD_NO_BEAT.t().to_string(), t::CARD_HITS.with(&[("n", &on.hits.0), ("snares", &on.hits.1)])),
    };
    let acid = if on.listens { acid(on.heat).to_string() } else { String::new() };
    // How far along, in thousandths, and as clocks: a stream has no end to be along to.
    let (part, clocks) = match song.long {
        long if long > 0 => ((on.into.clamp(0, long) * 1000 / long).to_string(), format!("{} / {}", clock(on.into / 1000), clock(long / 1000))),
        _ => (String::new(), clock(on.into / 1000)),
    };
    format!(
        "ph1_look\t{}\nph1_about\t{about}\nph1_place\t{place}\nph1_stage\t{stage}\nph1_next\t{next}\nph1_beats\t{beats}\nph1_hits\t{hits}\nph1_acid\t{acid}\nph1_part\t{part}\nph1_clocks\t{clocks}\n",
        houses::name(on.house)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn on() -> On {
        On { house: 9, before: None, video: Some((2, Scene::Mine)), stage: Stage::Video, next: Some(11.2), into: 64_000, listens: true, tempo: Some(127.6), hits: (96, 48), heat: 1.0 }
    }

    fn song() -> Song {
        Song { title: "A song".into(), playing: true, long: 221_000, ..Default::default() }
    }

    fn said<'a>(lines: &'a str, name: &str) -> &'a str {
        lines.lines().find_map(|l| l.strip_prefix(name)?.strip_prefix('\t')).unwrap_or_else(|| panic!("no {name}"))
    }

    #[test]
    fn it_says_whats_on() {
        let l = lines(Some(&song()), Some(&on()));
        assert_eq!(said(&l, "ph1_look"), houses::name(9));
        assert_eq!(said(&l, "ph1_about"), houses::about(9));
        assert!(said(&l, "ph1_place").starts_with("3. "), "{l}");
        assert!(said(&l, "ph1_next").contains("0:12"), "a cut that's 11.2 s off is 12 away, never 11: {l}");
        assert!(said(&l, "ph1_beats").contains("128"), "{l}");
        assert_eq!((said(&l, "ph1_acid"), said(&l, "ph1_part"), said(&l, "ph1_clocks")), ("1", "289", "1:04 / 3:41"));
        assert_eq!(l.lines().count(), 10, "no text of ours has a line's end in it: {l}");
    }

    #[test]
    fn what_isnt_known_isnt_said() {
        // Nobody listens, it's a stream, and it's before the first video.
        let deaf = On { listens: false, video: None, next: None, ..on() };
        let l = lines(Some(&Song { long: 0, ..song() }), Some(&deaf));
        for name in ["ph1_place", "ph1_next", "ph1_acid", "ph1_part"] {
            assert_eq!(said(&l, name), "", "{name}");
        }
        assert_eq!(said(&l, "ph1_clocks"), "1:04");
        // And nothing's playing.
        assert_eq!(lines(None, None).lines().count(), 2);
    }

    #[test]
    fn a_quiet_song_is_neutral_and_a_loud_one_is_ph1() {
        assert_eq!([0.0, 0.5, 1.0, 7.0, -1.0].map(acid), [7, 4, 1, 1, 7]);
    }
}
