//! The PIMPBOX's achievements in the egui window (pms::achievements; the WinUI window's are winui/achievements.rs): on its one
//! PIMPBOX page, the total of them all and the button that starts them over, then the console's, POOM's and ROCK's, each list
//! folded away under its points. Locked ones are dim; a secret one is "???" until it's unlocked.

use std::sync::atomic::{AtomicBool, Ordering};

use eframe::egui::{self, Color32, RichText};
use pms::achievements::{self as a, Game};
use pms::lang::achievements as t;

/// Starting over is waiting to be confirmed.
static ASKING: AtomicBool = AtomicBool::new(false);

const GOLD: Color32 = Color32::from_rgb(0xE8, 0xA3, 0x17);

/// One list, folded under what it's called and its points.
fn list(ui: &mut egui::Ui, game: Game, called: &str) {
    let (list, have, all) = a::board(game);
    let unlocked = list.iter().filter(|s| s.unlocked.is_some()).count();
    let title = format!("{called}: {} ({})", t::SCORE.with(&[("have", &a::amount(have)), ("all", &a::amount(all))]), t::UNLOCKED_COUNT.with(&[("have", &unlocked), ("all", &list.len())]));
    egui::CollapsingHeader::new(title).id_salt(("achievements", game.key())).show(ui, |ui| {
        for shown in &list {
            let def = shown.def;
            let hidden = def.secret && shown.unlocked.is_none();
            let (name, about) = if hidden { (t::SECRET_NAME.t(), t::SECRET_ABOUT.t()) } else { (def.name.t(), def.about.t()) };
            let more = match (shown.unlocked, shown.progress) {
                (Some(when), _) => t::UNLOCKED_ON.with(&[("when", &pms::local_time(when))]),
                (None, Some((have, need))) if matches!(def.goal, Some(a::Goal::Seconds(..))) => t::PROGRESS_MINUTES.with(&[("have", &have), ("need", &need)]),
                (None, Some((have, need))) => t::PROGRESS.with(&[("have", &have), ("need", &need)]),
                (None, None) => String::new(),
            };
            let points = RichText::new(t::POINTS.with(&[("points", &def.points)])).strong();
            ui.horizontal_wrapped(|ui| {
                if shown.unlocked.is_some() {
                    ui.label(points.color(GOLD));
                    ui.strong(name);
                } else {
                    ui.label(points.weak());
                    ui.label(RichText::new(name).weak());
                }
                ui.label(RichText::new(about).small().weak());
                if !more.is_empty() {
                    ui.label(RichText::new(more).small().weak());
                }
            });
        }
    });
}

/// The achievements, for the PIMPBOX's page.
pub fn page(ui: &mut egui::Ui) {
    ui.add_space(8.0);
    ui.strong(t::GROUP.t());
    let (have, all, unlocked, of) = a::total();
    ui.horizontal(|ui| {
        ui.label(RichText::new(t::SCORE.with(&[("have", &a::amount(have)), ("all", &a::amount(all))])).strong().color(GOLD));
        ui.label(t::UNLOCKED_COUNT.with(&[("have", &unlocked), ("all", &of)]));
        if ASKING.load(Ordering::Relaxed) {
            if ui.button(t::RESET_BUTTON.t()).clicked() {
                ASKING.store(false, Ordering::Relaxed);
                if let Err(e) = a::reset() {
                    ui.label(t::RESET_FAILED.with(&[("why", &e)]));
                }
            }
            if ui.button(pms::lang::settings::VIEW_CANCEL.t()).clicked() {
                ASKING.store(false, Ordering::Relaxed);
            }
        } else if ui.small_button(t::RESET.t()).on_hover_text(t::RESET_ABOUT.t()).clicked() {
            ASKING.store(true, Ordering::Relaxed);
        }
    });
    if ASKING.load(Ordering::Relaxed) {
        ui.label(t::RESET_ASK.t());
    }
    ui.small(t::TOTAL_ABOUT.t());
    list(ui, Game::Pimpbox, t::CONSOLE_TOTAL.t());
    list(ui, Game::Poom, "POOM");
    list(ui, Game::Rock, "ROCK");
}
