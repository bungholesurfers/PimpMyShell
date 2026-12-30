//! pH1's card, beside the remote while its set's on channel 1: whose look is on, which video and how far along it is, and what's heard of the
//! song. Nothing on it is pressed: it only says. It's of the same plastic as the PIMPBOX's card and the remote, whose parts it's made of
//! (remote.rs); its words come from the set's `info` (pms's ph1/card.rs), as lines that begin "ph1_". UI thread only.

use std::cell::{Cell, RefCell};

use pms_screen::Status;
use pms_xaml::{Border, FrameworkElement, Orientation, Popup, StackPanel, TextBlock, TextTrimming, TextWrapping, UIElement, Visibility, XamlRoot};
use windows::UI::Color;
use windows_core::{HSTRING, Interface};

use crate::commands::R;
use crate::remote::{brush, label, raised, sunken, thickness, title_bar, ui, w};
use crate::said::{Said, t};

pub(crate) const WIDTH: f64 = crate::pimpbox::WIDTH;
const CHANNEL: u32 = 1;

const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color { A: 255, R: r, G: g, B: b }
}

const DARK: Color = rgb(0x00, 0x00, 0x00);
const GLASS: Color = rgb(0x10, 0x20, 0x10);
const GLASS_TEXT: Color = rgb(0x40, 0xFF, 0x60);
/// What test paper goes, from pH 1 to pH 7; and a square of it that isn't what the song is.
const PAPER: [Color; 7] = [rgb(0xE8, 0x1C, 0x1C), rgb(0xF2, 0x5A, 0x14), rgb(0xF8, 0x94, 0x10), rgb(0xFB, 0xC8, 0x14), rgb(0xF2, 0xEA, 0x26), rgb(0xB4, 0xDC, 0x30), rgb(0x4C, 0xB8, 0x3C)];
const DRY: f64 = 0.22;
/// The pieces of a bar that says how far along something is, as the day's were: this many, this wide, this far apart.
const PIECES: usize = 18;
const PIECE: f64 = 7.0;
const PIECE_COLOR: Color = rgb(0x00, 0x00, 0x80);

/// What the set says for the card, by what each line begins with.
const LINES: [&str; 10] = ["ph1_look", "ph1_about", "ph1_place", "ph1_stage", "ph1_next", "ph1_beats", "ph1_hits", "ph1_acid", "ph1_part", "ph1_clocks"];
type Words = [String; LINES.len()];

/// The card's lines out of a set's `info`; none, where it says nothing for it. One it leaves out is empty.
fn read(info: &str) -> Option<Words> {
    let words = LINES.map(|name| info.lines().find_map(|l| l.strip_prefix(name)?.strip_prefix('\t')).unwrap_or_default().to_string());
    (!words[0].is_empty()).then_some(words)
}

/// How many of a bar's pieces there are, `part` thousandths along: none only at its very start, and all of them only at its end.
fn pieces(part: u32) -> usize {
    (part.min(1000) as usize * PIECES).div_ceil(1000)
}

/// A heading, and what's under it: there only while there's something to say.
struct Part {
    whole: UIElement,
    shown: Cell<bool>,
}

impl Part {
    fn new(heading: t::Id, said: &mut Said, things: &[UIElement]) -> R<Part> {
        let head = label("", 9.0, DARK)?;
        said.keep(&head, heading)?;
        head.SetMargin(thickness(1.0, 0.0, 0.0, 2.0)).map_err(w)?;
        let all = crate::stage::stack_panel()?;
        all.Children().map_err(w)?.Append(&ui(&head)?).map_err(w)?;
        for thing in things {
            all.Children().map_err(w)?.Append(thing).map_err(w)?;
        }
        Ok(Part { whole: ui(&all)?, shown: Cell::new(true) })
    }

    fn show(&self, on: bool) -> R<()> {
        if self.shown.replace(on) != on {
            self.whole.SetVisibility(if on { Visibility::Visible } else { Visibility::Collapsed }).map_err(w)?;
        }
        Ok(())
    }
}

pub(crate) struct Card {
    pub(crate) popup: Popup,
    /// What each of `LINES` that's words is said in: the two that are figures have none.
    lines: [Option<TextBlock>; LINES.len()],
    paper: Vec<Border>,
    bar: Vec<Border>,
    bar_whole: UIElement,
    /// The video's, the sound's, the acidity's, the song's.
    parts: [Part; 4],
    said: Said,
    shown: RefCell<Option<Words>>,
    at: Cell<(f64, f64)>,
}

/// A line on the glass.
fn lit() -> R<TextBlock> {
    let line = label("", 10.0, GLASS_TEXT)?;
    line.SetFontFamily(&crate::stage::font("Cascadia Mono, Consolas")?).map_err(w)?;
    line.SetTextTrimming(TextTrimming::CharacterEllipsis).map_err(w)?;
    Ok(line)
}

/// A line of small print under a glass, which goes on to another where it has to.
fn small() -> R<TextBlock> {
    let line = label("", 9.0, DARK)?;
    line.SetTextWrapping(TextWrapping::Wrap).map_err(w)?;
    line.SetMargin(thickness(1.0, 0.0, 3.0, 3.0)).map_err(w)?;
    Ok(line)
}

/// A little screen set into the plastic, with `lines` on it.
fn glass(lines: &[&TextBlock]) -> R<UIElement> {
    let all = crate::stage::stack_panel()?;
    for line in lines {
        all.Children().map_err(w)?.Append(&ui(*line)?).map_err(w)?;
    }
    let glass = Border::new().map_err(w)?;
    glass.SetBackground(&brush(GLASS)?).map_err(w)?;
    glass.SetPadding(thickness(4.0, 2.0, 4.0, 2.0)).map_err(w)?;
    glass.SetWidth(WIDTH - 16.0).map_err(w)?;
    glass.SetChild(&ui(&all)?).map_err(w)?;
    let screen = sunken(&ui(&glass)?)?;
    screen.SetMargin(thickness(0.0, 0.0, 3.0, 2.0)).map_err(w)?;
    ui(&screen)
}

/// `count` little blocks in a row, `wide` by `tall`, set into the plastic; and the blocks.
fn blocks(count: usize, wide: f64, tall: f64, color: impl Fn(usize) -> Color) -> R<(UIElement, Vec<Border>)> {
    let row: StackPanel = crate::stage::stack_panel()?;
    row.SetOrientation(Orientation::Horizontal).map_err(w)?;
    let mut all = Vec::new();
    for i in 0..count {
        let block = Border::new().map_err(w)?;
        block.SetWidth(wide).map_err(w)?;
        block.SetHeight(tall).map_err(w)?;
        block.SetMargin(thickness(1.0, 1.0, 0.0, 1.0)).map_err(w)?;
        block.SetBackground(&brush(color(i))?).map_err(w)?;
        row.Children().map_err(w)?.Append(&ui(&block)?).map_err(w)?;
        all.push(block);
    }
    let ground = Border::new().map_err(w)?;
    ground.SetBackground(&brush(rgb(0xFF, 0xFF, 0xFF))?).map_err(w)?;
    ground.SetWidth(WIDTH - 16.0).map_err(w)?;
    ground.SetChild(&ui(&row)?).map_err(w)?;
    let set_in = sunken(&ui(&ground)?)?;
    set_in.SetMargin(thickness(0.0, 0.0, 3.0, 3.0)).map_err(w)?;
    Ok((ui(&set_in)?, all))
}

/// The card, built once with its remote, and hidden until its set's on the channel.
pub(crate) fn build(root: &XamlRoot) -> R<Card> {
    let mut said = Said::default();
    let bar = title_bar(&label("pH1", 10.0, crate::remote::LIGHT)?)?;

    let (look, about) = (lit()?, small()?);
    let (place, stage, next) = (lit()?, lit()?, small()?);
    let (beats, hits) = (lit()?, lit()?);
    let clocks = small()?;
    let (strip, paper) = blocks(PAPER.len(), (WIDTH - 16.0 - 1.0) / PAPER.len() as f64 - 1.0, 9.0, |i| PAPER[i])?;
    let (along, pieces) = blocks(PIECES, PIECE, 9.0, |_| PIECE_COLOR)?;
    for (i, piece) in pieces.iter().enumerate() {
        if i == 0 {
            piece.SetMargin(thickness(2.0, 1.0, 0.0, 1.0)).map_err(w)?;
        }
    }

    let first = Part::new(t::PH1_LOOK, &mut said, &[glass(&[&look])?, ui(&about)?])?;
    let parts = [
        Part::new(t::VIDEO, &mut said, &[glass(&[&place, &stage])?, ui(&next)?])?,
        Part::new(t::PH1_SOUND, &mut said, &[glass(&[&beats, &hits])?])?,
        Part::new(t::PH1_ACIDITY, &mut said, &[strip])?,
        Part::new(t::PH1_SONG, &mut said, &[along.clone(), ui(&clocks)?])?,
    ];

    let body = crate::stage::stack_panel()?;
    body.SetMargin(thickness(5.0, 5.0, 2.0, 2.0)).map_err(w)?;
    for part in std::iter::once(&first).chain(&parts) {
        body.Children().map_err(w)?.Append(&part.whole).map_err(w)?;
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
    let lines = [Some(look), Some(about), Some(place), Some(stage), Some(next), Some(beats), Some(hits), None, None, Some(clocks)];
    Ok(Card { popup, lines, paper, bar: pieces, bar_whole: along, parts, said, shown: RefCell::new(None), at: Cell::new((f64::NAN, f64::NAN)) })
}

impl Card {
    /// Shown beside the remote, for the set it's up for, while that set's on the channel; hidden otherwise. As THC's card is (motif.rs): `up`,
    /// the remote is; `placed`, where that went (its left, its bottom, the room across); `remote`, how wide it is.
    pub(crate) fn follow(&self, status: &Status, info: &str, up: bool, placed: (f64, f64, f64), remote: f64) -> R<()> {
        let Some(words) = read(info).filter(|_| up && status.tv_on && status.channel == CHANNEL) else {
            return self.hide();
        };
        self.said.follow()?;
        self.show_words(words)?;
        let child = self.popup.Child().map_err(w)?.cast::<FrameworkElement>().map_err(w)?;
        child.Measure(windows::Foundation::Size { Width: f32::INFINITY, Height: f32::INFINITY }).map_err(w)?;
        let tall = f64::from(child.DesiredSize().map_err(w)?.Height);
        let (left, bottom, room) = placed;
        let at = (crate::remote::beside(left, remote, WIDTH, room).floor(), crate::remote::above(bottom, tall));
        if self.at.replace(at) != at {
            self.popup.SetHorizontalOffset(at.0).map_err(w)?;
            self.popup.SetVerticalOffset(at.1).map_err(w)?;
        }
        if !self.popup.IsOpen().unwrap_or(false) {
            self.popup.SetIsOpen(true).map_err(w)?;
            crate::remote::float_popups();
        }
        Ok(())
    }

    /// What the set says, shown: only what's changed since the last time, as every change is a layout on the taskbar's own thread.
    fn show_words(&self, words: Words) -> R<()> {
        let mut shown = self.shown.borrow_mut();
        let is = |i: usize| shown.as_ref().is_some_and(|s| s[i] == words[i]);
        for (i, line) in self.lines.iter().enumerate() {
            let Some(line) = line.as_ref().filter(|_| !is(i)) else { continue };
            // What's on the glass is in capitals, as a display's.
            let text = if [0, 2, 3, 5, 6].contains(&i) { words[i].to_uppercase() } else { words[i].clone() };
            line.SetText(&HSTRING::from(text)).map_err(w)?;
            // A line with nothing on it takes no room.
            line.SetVisibility(if words[i].is_empty() { Visibility::Collapsed } else { Visibility::Visible }).map_err(w)?;
        }
        if !is(7) {
            let acid = words[7].parse::<usize>().ok();
            for (i, square) in self.paper.iter().enumerate() {
                square.SetOpacity(if acid == Some(i + 1) { 1.0 } else { DRY }).map_err(w)?;
            }
        }
        if !is(8) {
            let part = words[8].parse::<u32>().ok();
            self.bar_whole.SetVisibility(if part.is_some() { Visibility::Visible } else { Visibility::Collapsed }).map_err(w)?;
            let there = pieces(part.unwrap_or(0));
            for (i, piece) in self.bar.iter().enumerate() {
                piece.SetOpacity(if i < there { 1.0 } else { 0.0 }).map_err(w)?;
            }
        }
        let [video, sound, acidity, song] = &self.parts;
        video.show(!words[2].is_empty() || !words[3].is_empty())?;
        sound.show(!words[5].is_empty())?;
        acidity.show(!words[7].is_empty())?;
        song.show(!words[9].is_empty())?;
        *shown = Some(words);
        Ok(())
    }

    /// Hidden; nothing at all if it is already, as it is twice a second on every other channel.
    pub(crate) fn hide(&self) -> R<()> {
        if self.popup.IsOpen().unwrap_or(false) {
            self.popup.SetIsOpen(false).map_err(w)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_words_are_read_from_what_the_set_says() {
        let info = "alone\t1\ngame\tDOOM\nph1_look\tKrand\nph1_beats\t128 BPM\nph1_part\t289\nother\tx";
        let words = read(info).expect("it's on");
        assert_eq!((words[0].as_str(), words[5].as_str(), words[8].as_str(), words[2].as_str()), ("Krand", "128 BPM", "289", ""));
        assert_eq!(read("alone\t1\ngame\tDOOM"), None, "on another channel it says nothing");
    }

    #[test]
    fn a_bar_is_empty_only_at_the_start_and_full_only_at_the_end() {
        assert_eq!([0, 1, 500, 944, 945, 1000, 4000].map(pieces), [0, 1, 9, 17, 18, 18, 18]);
    }

    #[test]
    fn the_blocks_fit_the_card() {
        assert!(1.0 + PIECES as f64 * (PIECE + 1.0) <= WIDTH - 16.0);
    }
}
