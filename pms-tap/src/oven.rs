//! The microwave's card, over it while the pointer's there: its clock and what it's doing, the keys with something's name on them, the
//! figures, START and STOP, half a minute more, and the key that puts it away. It's of the same plastic as a TV's remote, whose parts
//! it's made of (remote.rs). What's pressed goes to the microwave as a channel asked for (pms_screen's `OvenKey`), and what it says comes
//! back in its screen's `info`: "oven", its clock and its line, with tabs between. UI thread only.

use std::cell::RefCell;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use pms_screen::OvenKey;
use pms_xaml::{Border, Popup, TextBlock, TextTrimming, UIElement, XamlRoot};
use windows_core::HSTRING;

use crate::commands::R;
use crate::remote::{brush, key, label, raised, row, sunken, thickness, title_bar, ui, w};
use crate::said::{Said, t};

const WIDTH: f64 = 176.0;
/// How often it looks at the clock again: often enough that a second's never seen to be late.
const LOOKS: Duration = Duration::from_millis(200);

struct Card {
    popup: Popup,
    /// Its microwave's screen.
    source: String,
    placed: Option<(XamlRoot, f64, f64, f64)>,
    clock: TextBlock,
    line: TextBlock,
    said: Said,
    /// What the clock and the line say now.
    says: RefCell<(String, String)>,
}

thread_local! {
    static CARD: RefCell<Option<Card>> = const { RefCell::new(None) };
}
/// Counts its openings and closings: the look that goes with an earlier one stops.
static OPENED: AtomicU32 = AtomicU32::new(0);

/// Whether the screen called `source` is a microwave.
pub(crate) fn is_oven(source: &str) -> bool {
    crate::screen::info(source).is_some_and(|i| i.starts_with("oven\t"))
}

fn press(k: OvenKey) {
    if let Some(source) = CARD.with_borrow(|c| c.as_ref().map(|c| c.source.clone())) {
        crate::screen::tune(&source, k.tune());
    }
    if k == OvenKey::Away {
        // Not as a click on it: the pointer's on the card, not the oven, and a TV pointed at next is to have its remote.
        crate::remote::close();
        return;
    }
    crate::later::after(Duration::from_millis(60), || crate::meters::on_ui(refresh));
}

fn build(root: &XamlRoot) -> R<Card> {
    let mut said = Said::default();
    let title = label("", 10.0, crate::remote::LIGHT)?;
    said.keep(&title, t::OVEN_TITLE)?;
    let bar = title_bar(&title)?;

    let mono = crate::stage::font("Cascadia Mono, Consolas")?;
    let clock = label("", 24.0, crate::remote::DISPLAY_TEXT)?;
    clock.SetFontFamily(&mono).map_err(w)?;
    clock.SetHorizontalAlignment(pms_xaml::HorizontalAlignment::Right).map_err(w)?;
    let line = label("", 10.0, crate::remote::DISPLAY_TEXT)?;
    line.SetFontFamily(&mono).map_err(w)?;
    line.SetTextTrimming(TextTrimming::CharacterEllipsis).map_err(w)?;
    let both = crate::stage::stack_panel()?;
    both.Children().map_err(w)?.Append(&ui(&clock)?).map_err(w)?;
    both.Children().map_err(w)?.Append(&ui(&line)?).map_err(w)?;
    let glass = Border::new().map_err(w)?;
    glass.SetBackground(&brush(crate::remote::DISPLAY)?).map_err(w)?;
    glass.SetPadding(thickness(6.0, 0.0, 6.0, 3.0)).map_err(w)?;
    glass.SetChild(&ui(&both)?).map_err(w)?;
    let screen = sunken(&ui(&glass)?)?;
    screen.SetMargin(thickness(0.0, 0.0, 3.0, 4.0)).map_err(w)?;

    let mut parts: Vec<UIElement> = vec![ui(&screen)?];
    let mut keep = |text: t::Id, k: OvenKey, wide: f64| -> R<Border> {
        let (b, words) = key("", None, wide, move || press(k))?;
        said.keep(&words, text)?;
        Ok(b)
    };
    // What has a key of its own, with how long it's in for.
    const NAMED: [t::Id; 6] = [t::OVEN_POPCORN, t::OVEN_TEA, t::OVEN_EGG, t::OVEN_PIZZA, t::OVEN_NAP, t::OVEN_TOMATO];
    for pair in [0u8, 2, 4] {
        let made = [pair, pair + 1].map(|n| keep(NAMED[usize::from(n)], OvenKey::Preset(n), 79.0));
        let [a, b] = made;
        parts.push(ui(&row(&[&a?, &b?])?)?);
    }
    const FIGURE: f64 = 51.0;
    // However quick: 1, 0, 0.
    let figure = |d: u8| -> R<Border> {
        let b = key(&d.to_string(), None, FIGURE, move || press(OvenKey::Digit(d)))?.0;
        crate::remote_modern::every_tap_counts(&b, move || press(OvenKey::Digit(d)))?;
        Ok(b)
    };
    for from in [1u8, 4, 7] {
        let mut made = Vec::new();
        for d in from..from + 3 {
            made.push(figure(d)?);
        }
        parts.push(ui(&row(&made.iter().collect::<Vec<_>>())?)?);
    }
    let stop = keep(t::OVEN_STOP, OvenKey::Stop, FIGURE)?;
    let start = keep(t::OVEN_START, OvenKey::Start, FIGURE)?;
    let nought = figure(0)?;
    parts.push(ui(&row(&[&stop, &nought, &start])?)?);
    let (more, away) = (keep(t::OVEN_MORE, OvenKey::More, 161.0)?, keep(t::OVEN_AWAY, OvenKey::Away, 161.0)?);
    crate::remote_modern::every_tap_counts(&more, || press(OvenKey::More))?;
    parts.push(ui(&more)?);
    away.SetMargin(thickness(0.0, 4.0, 3.0, 3.0)).map_err(w)?;
    parts.push(ui(&away)?);

    let body = crate::stage::stack_panel()?;
    body.SetMargin(thickness(5.0, 5.0, 2.0, 2.0)).map_err(w)?;
    for part in &parts {
        body.Children().map_err(w)?.Append(part).map_err(w)?;
    }
    let window = crate::stage::stack_panel()?;
    window.Children().map_err(w)?.Append(&ui(&bar)?).map_err(w)?;
    window.Children().map_err(w)?.Append(&ui(&body)?).map_err(w)?;
    let (whole, _) = raised(&ui(&window)?)?;
    whole.SetWidth(WIDTH).map_err(w)?;
    let el = ui(&whole)?;
    crate::remote::follow_pointer(&el)?;
    let popup = Popup::new().map_err(w)?;
    popup.SetChild(&el).map_err(w)?;
    popup.SetShouldConstrainToRootBounds(false).map_err(w)?;
    popup.SetXamlRoot(root).map_err(w)?;
    Ok(Card { popup, source: String::new(), placed: None, clock, line, said, says: RefCell::default() })
}

fn say(c: &Card) -> R<()> {
    c.said.follow()?;
    let info = crate::screen::info(&c.source).unwrap_or_default();
    let mut parts = info.strip_prefix("oven\t").unwrap_or_default().trim_end().split('\t');
    let now = (parts.next().unwrap_or_default().to_string(), parts.next().unwrap_or_default().to_string());
    let mut says = c.says.borrow_mut();
    if now.0 != says.0 {
        // While it blinks there's nothing on it, and it's as tall as it was.
        c.clock.SetText(&HSTRING::from(if now.0.is_empty() { " " } else { &now.0 })).map_err(w)?;
    }
    if now.1 != says.1 {
        c.line.SetText(&HSTRING::from(now.1.as_str())).map_err(w)?;
    }
    *says = now;
    Ok(())
}

fn refresh() {
    CARD.with_borrow(|c| {
        if let Some(c) = c.as_ref().filter(|c| c.popup.IsOpen().unwrap_or(false))
            && let Err(e) = say(c)
        {
            crate::log(format!("microwave: {e}"));
        }
    });
}

pub(crate) fn any_up() -> bool {
    CARD.with_borrow(|c| c.as_ref().is_some_and(|c| c.popup.IsOpen().unwrap_or(false)))
}

pub(crate) fn is_up(source: &str) -> bool {
    CARD.with_borrow(|c| c.as_ref().is_some_and(|c| c.source == source && c.popup.IsOpen().unwrap_or(false)))
}

/// Opens it for the microwave whose screen is `source`, whose cell starts at `left` and `top` and is `width` wide.
pub(crate) fn show(root: &XamlRoot, source: &str, left: f64, top: f64, width: f64) -> R<()> {
    if CARD.with_borrow(Option::is_none) {
        let built = build(root)?;
        CARD.with_borrow_mut(|c| *c = Some(built));
    }
    CARD.with_borrow_mut(|c| -> R<()> {
        let c = c.as_mut().ok_or("no card")?;
        c.source = source.to_string();
        c.placed = Some((root.clone(), left, top, width));
        say(c)?;
        crate::remote::place(&c.popup, root, left, top, width)?;
        c.popup.SetIsOpen(true).map_err(w)
    })?;
    crate::remote::float_popups();
    crate::remote::watch_pointer();
    let mine = OPENED.fetch_add(1, Ordering::Relaxed) + 1;
    crate::later::every(LOOKS, move || {
        if OPENED.load(Ordering::Relaxed) != mine {
            return false;
        }
        crate::meters::on_ui(refresh);
        true
    });
    Ok(())
}

pub(crate) fn close() {
    OPENED.fetch_add(1, Ordering::Relaxed);
    CARD.with_borrow(|c| {
        if let Some(c) = c {
            let _ = c.popup.SetIsOpen(false);
        }
    });
}

/// For reset/detach.
pub(crate) fn off() {
    close();
    if let Some(c) = CARD.with_borrow_mut(Option::take) {
        crate::stage::unbuild_popup(&c.popup);
    }
}

/// What a named key says: what it's for, and how long it's in for.
#[cfg(test)]
mod tests {
    use super::*;
    use pms_screen::OVEN_SECS;

    #[test]
    fn every_named_key_has_its_time() {
        // The keys' own words have the times in them, in every language: they're what the microwave goes by.
        for language in 0..pms_lang::LANGUAGES.len() {
            for (id, secs) in [t::OVEN_POPCORN, t::OVEN_TEA, t::OVEN_EGG, t::OVEN_PIZZA, t::OVEN_NAP, t::OVEN_TOMATO].into_iter().zip(OVEN_SECS) {
                let words = id.of(language);
                assert!(words.ends_with(&format!(" {}:{:02}", secs / 60, secs % 60)), "{words}: {secs} s");
            }
        }
    }
}
