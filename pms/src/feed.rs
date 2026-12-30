//! The Media Pimper's feeds: a channel as a PC's TV tuner card captured it, played in the card beside a TV's remote while the
//! TV's on, whatever channel it's on (the TAP's pimper.rs). THC's is pimpcast/feed.rs, P&D's money/feed.rs, Number One's
//! iss/feed.rs, the set's own channels' (the test card, the crab, static, Captain Midnight) tv/feed.rs; the console's is its own
//! picture, come down a component cable into a capture card instead (console.rs, component.rs). Each is drawn here, in the
//! daemon, only while that card's open, in step with the set's own picture, on a thread of its own (feed/thread.rs), and
//! presented straight to a surface of its own, so that no frame of it costs Explorer anything, nor holds up a set. As the set
//! goes from channel to channel the card goes with it: the tuner card tunes as the set does, showing the same static between.
//!
//! It's one chain, as a viewer with a tuner card got the channel: the channel draws its screen, 4:3 in square pixels
//! (`SCREEN_W` by `SCREEN_H`, as a PC-based box like the first IntelliStar drew its X screen, and its graphics for 4:3, inside
//! its safe areas: safe.rs); its TV encoder sends that as NTSC, over the air, and the card captures the whole line, 720 by 480
//! (`FEED_W` by `FEED_H`) with a subtle touch of analog on it (signal.rs); and the card's player shows that at 4:3, scaled
//! smoothly (the TAP).
//!
//! What they share is here: those sizes, the safe areas, the signal, the picture they're drawn on (pic.rs), their letters
//! (sans.rs: our own strokes, or Windows' faces by what the words are for, drawn by DirectWrite, fonts.rs), and what the card says
//! that's the same whatever's on: its title and menus, and the tuner card in its address bar, as it's the same PC watching
//! whichever channel.

pub(crate) mod analog;
pub(crate) mod component;
pub(crate) mod composite;
pub(crate) mod console;
pub(crate) mod fonts;
pub(crate) mod motion;
pub(crate) mod pace;
pub(crate) mod pic;
pub(crate) mod safe;
pub(crate) mod sans;
pub(crate) mod shape;
pub(crate) mod signal;
pub(crate) mod thread;

pub(crate) use pic::Rect;

use crate::lang::pimper as t;

/// How big a channel's screen is, as it draws it: 4:3, square pixels.
pub(crate) const SCREEN_W: usize = 640;
pub(crate) const SCREEN_H: usize = 480;
/// How big a feed is, every channel's: NTSC's frame as a tuner card captured it, the whole line, its pixels 10:11 (signal.rs).
pub(crate) const FEED_W: usize = 720;
pub(crate) const FEED_H: usize = 480;

/// Where the card's address bar says the feed comes in: a PC of the day watched TV through a tuner card on its PCI bus, and its
/// player opened the card by the name DirectShow gave the card's capture filter. This is such a name: a Bt878 card's vendor and
/// device (the tuner chip most cards of the day had), a card maker of our own in its subsystem, and the interface of a capture
/// device. A device's name, not words, so it isn't in lang/.
const TUNER: &str = r"@device:pnp:\\?\pci#ven_109e&dev_036e&subsys_00690069&rev_11#4&69a1f5c&0&20f0#{65e8773d-8f56-11d0-a3b9-00a0c9223196}\global";

/// Where it comes in from the console: not the tuner card, which has no component input, but a capture card that has, by the name
/// DirectShow gave its capture filter, as `TUNER` is: Conexant's CX23885 (its PCI Express vendor and device), whose decoder takes
/// Y, Pb and Pr on its inputs, on a board of our card maker's (its subsystem), and the interface of a capture device.
const COMPONENT: &str = r"@device:pnp:\\?\pci#ven_14f1&dev_8852&subsys_00690069&rev_02#5&2b8a6e12&0&0020e4#{65e8773d-8f56-11d0-a3b9-00a0c9223196}\global";

/// Which of the PC's inputs a feed comes in on: the tuner card's, off the air (every channel but the console's), or a capture
/// card's component input, from the console's own cable (component.rs).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Input {
    Broadcast,
    Component,
}

impl Input {
    /// The input `channel` comes in on.
    pub(crate) fn of(channel: u32) -> Input {
        if channel == crate::tv::GAME { Input::Component } else { Input::Broadcast }
    }

    /// As the card's words have it (`pimper\tinput\t<it>`): a word for the TAP, which its View menu goes by, not one people read.
    pub(crate) fn said(self) -> &'static str {
        match self {
            Input::Broadcast => "broadcast",
            Input::Component => "component",
        }
    }

    /// The device it comes in on, as the address bar has it.
    fn device(self) -> &'static str {
        match self {
            Input::Broadcast => TUNER,
            Input::Component => COMPONENT,
        }
    }
}

/// What the card round a feed coming in on `input` says that doesn't change while it does, a line each (`pimper\t<what>\t<says>`,
/// for the TAP's pimper.rs): its title, its menus, its address bar's name and what's in it (the device it comes in on), its words
/// for playing, connecting, stopped, paused and live, and what its pin does; and which input it is.
pub(crate) fn card_words(input: Input) -> String {
    let mut s = String::new();
    for (what, says) in [("title", t::TITLE), ("address", t::ADDRESS), ("playing", t::PLAYING), ("connecting", t::CONNECTING), ("stopped", t::STOPPED), ("paused", t::PAUSED), ("live", t::LIVE), ("pin", t::PIN)] {
        s.push_str(&format!("pimper\t{what}\t{}\n", says.t()));
    }
    s.push_str(&format!("pimper\tmenu\t{}\n", t::MENU.t().split_whitespace().collect::<Vec<_>>().join("\t")));
    s.push_str(&format!("pimper\tsource\t{}\n", input.device()));
    s.push_str(&format!("pimper\tinput\t{}\n", input.said()));
    // What its window's been fitted with (shop/), which the taskbar sees to.
    if crate::shop::lowered() {
        s.push_str("pimper\thydraulics\t1\n");
    }
    // Its View menu: the signals, and which is on (analog.rs).
    s.push_str(&analog::card_words());
    s
}

/// What the card says about what's playing: the clip that's on, for its title bar. (On one line: a song's title is whatever its player says.)
pub(crate) fn about(clip: &str) -> String {
    format!("pimper\tclip\t{}\n", clip.replace(['\r', '\n', '\t'], " "))
}

/// And the bit rate in its status bar: how much the player's reading a second of the pictures that come in (thread.rs's
/// `Job::reading`), in thousands of bits; in millions, from ten thousand. Each change of the card's words is a layout of
/// Explorer's XAML on the taskbar's thread, so it's said once a second, and only when it's changed.
pub(crate) fn rate(kbps: u64) -> String {
    let said = if kbps < 10_000 { t::KBPS.with(&[("n", &kbps)]) } else { t::MBPS.with(&[("n", &((kbps + 500) / 1000))]) };
    format!("pimper\trate\t{said}\n")
}

/// What the card says of the console's feed: the game that's in it, or, with none, the console.
pub(crate) fn about_console(game: &str) -> String {
    about(if game.trim().is_empty() { t::CLIP_CONSOLE.t() } else { game })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cards_words_are_a_line_each() {
        for input in [Input::Broadcast, Input::Component] {
            let words = card_words(input);
            for what in ["title", "address", "playing", "connecting", "stopped", "paused", "live", "menu", "source", "input"] {
                assert_eq!(words.lines().filter(|l| l.starts_with(&format!("pimper\t{what}\t"))).count(), 1, "{what}");
            }
            assert!(words.contains(&format!("pimper\tinput\t{}\n", input.said())));
        }
        // Each input its own device; the console's alone comes in on the component input.
        assert_ne!(Input::Broadcast.device(), Input::Component.device());
        assert!(Input::Component.device().starts_with(r"@device:pnp:\\?\") && Input::Component.device().ends_with(r"#{65e8773d-8f56-11d0-a3b9-00a0c9223196}\global"));
        assert_eq!(crate::tv::CHANNELS.map(Input::of).iter().filter(|i| **i == Input::Component).count(), 1);
        assert_eq!(Input::of(crate::tv::GAME), Input::Component);
        assert_eq!(about_console("FREEDOOM"), about_console("FREEDOOM"));
        assert!(about_console("").starts_with(&format!("pimper\tclip\t{}\n", t::CLIP_CONSOLE.t())));
        assert_eq!(about("BAD MONEY"), "pimper\tclip\tBAD MONEY\n");
        assert_eq!(about("a\nsong\tof two lines"), "pimper\tclip\ta song of two lines\n");
        // Its bit rate, in thousands, and from ten thousand in millions.
        assert_eq!(rate(270), format!("pimper\trate\t{}\n", t::KBPS.with(&[("n", &270)])));
        assert_eq!(rate(589_824), format!("pimper\trate\t{}\n", t::MBPS.with(&[("n", &590)])));
    }
}
