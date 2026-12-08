//! The PIMPBOX's achievements in the settings (pms::achievements): each game's on its own page, POOM's and ROCK's, and the
//! console's own on the PIMPBOX's, with the total of them all and the button that starts them all over. A card each: a star,
//! filled once it's unlocked, its name and what it asks, when it was unlocked or how far it's got, and its points. Locked ones are
//! greyed, and a secret one is "???", with a lock, until it's unlocked. What's shown is the file as it is (the daemon writes it).

use std::sync::atomic::{AtomicBool, Ordering};

use pms::achievements::{self as a, Game};
use pms::lang::achievements as t;

use super::*;

/// Starting over is waiting to be confirmed.
static ASKING: AtomicBool = AtomicBool::new(false);

/// The gold of points unlocked: the console's notice's own.
const GOLD: Color = Color::rgb(0xE8, 0xA3, 0x17);

/// The points of so many achievements: those unlocked of all there are, and how many are unlocked of how many.
fn score(have: u32, all: u32, unlocked: usize, of: usize) -> View {
    StackPanel::new()
        .spacing(0.0)
        .children((
            TextBlock::new().text(t::SCORE.with(&[("have", &a::amount(have)), ("all", &a::amount(all))])).font_size(20.0).font_weight(FontWeight::SEMI_BOLD).foreground(Brush::Solid(GOLD)).horizontal_alignment(HorizontalAlignment::Right),
            TextBlock::new().text(t::UNLOCKED_COUNT.with(&[("have", &unlocked), ("all", &of)])).font_size(11.0).opacity(0.6).horizontal_alignment(HorizontalAlignment::Right),
        ))
}

/// One achievement's card.
fn one(shown: &a::Shown) -> View {
    let def = shown.def;
    let unlocked = shown.unlocked.is_some();
    let hidden = def.secret && !unlocked;
    let (name, about) = if hidden { (t::SECRET_NAME.t(), t::SECRET_ABOUT.t()) } else { (def.name.t(), def.about.t()) };
    let mut lines = card_lines(name, about, None);
    let more = match (shown.unlocked, shown.progress) {
        (Some(when), _) => Some(t::UNLOCKED_ON.with(&[("when", &pms::local_time(when))])),
        (None, Some((have, need))) if matches!(def.goal, Some(a::Goal::Seconds(..))) => Some(t::PROGRESS_MINUTES.with(&[("have", &have), ("need", &need)])),
        (None, Some((have, need))) => Some(t::PROGRESS.with(&[("have", &have), ("need", &need)])),
        (None, None) => None,
    };
    if let Some(more) = more {
        lines.push(TextBlock::new().text(more).font_size(11.0).opacity(0.55).into());
    }
    let glyph = if unlocked {
        "\u{E735}"
    } else if hidden {
        "\u{E72E}"
    } else {
        "\u{E734}"
    };
    let points = TextBlock::new().text(t::POINTS.with(&[("points", &def.points)])).font_weight(FontWeight::SEMI_BOLD);
    let points = if unlocked { points.foreground(Brush::Solid(GOLD)) } else { points };
    Border::new().opacity(if unlocked { 1.0 } else { 0.5 }).content(lined_card(Some(glyph), lines, points))
}

/// A game's achievements, for its page (`game` is what it's called): their points so far, and each.
pub(super) fn game(game: Game, called: &str) -> View {
    let (list, have, all) = a::board(game);
    let unlocked = list.iter().filter(|s| s.unlocked.is_some()).count();
    let mut cards = vec![settings_card(None, &t::GAME_TOTAL.with(&[("game", &called)]), t::GAME_TOTAL_ABOUT.t(), None, score(have, all, unlocked, list.len()))];
    cards.extend(list.iter().map(one));
    group(t::GROUP.t(), cards)
}

/// The console's own, for the PIMPBOX's page: the total of them all, with the button that starts them over, then the console's.
pub(super) fn console(cx: &Cx) -> View {
    let (have, all, unlocked, of) = a::total();
    let (list, mine, mine_all) = a::board(Game::Pimpbox);
    let start_over = Button::new().on_click(act(cx, |_| ASKING.store(true, Ordering::Relaxed))).content(t::RESET.t());
    let total = StackPanel::new().orientation(Orientation::Horizontal).spacing(16.0).children((score(have, all, unlocked, of), Border::new().vertical_alignment(VerticalAlignment::Center).content(start_over)));
    let mut cards = vec![
        settings_card(Some("\u{E7FC}"), t::TOTAL.t(), t::TOTAL_ABOUT.t(), None, total),
        settings_card(None, t::CONSOLE_TOTAL.t(), t::CONSOLE_TOTAL_ABOUT.t(), None, score(mine, mine_all, list.iter().filter(|s| s.unlocked.is_some()).count(), list.len())),
    ];
    cards.extend(list.iter().map(one));
    group(t::GROUP.t(), cards)
}

/// The question before starting over, for the window, which has it with its other questions.
pub(super) fn ask(cx: &Cx) -> View {
    ContentDialog::new()
        .is_open(ASKING.load(Ordering::Relaxed))
        .title(t::RESET_TITLE.t())
        .primary_button_text(t::RESET_BUTTON.t())
        .close_button_text(s::VIEW_CANCEL.t())
        .on_closed(edit(cx, |s, answer: ContentDialogResult| {
            if ASKING.swap(false, Ordering::Relaxed)
                && answer == ContentDialogResult::Primary
                && let Err(e) = a::reset()
            {
                s.m.message = (t::RESET_FAILED.with(&[("why", &e)]), true);
            }
        }))
        .content(TextBlock::new().text(t::RESET_ASK.t()).text_wrapping(TextWrapping::Wrap))
}
