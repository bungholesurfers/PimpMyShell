//! PimpMyShell's settings: edits `pms.toml` while you watch. Every change is validated and saved half a second after
//! you stop, and the running daemon applies it within a second, so the taskbar follows along.
//!
//! Like Nagare's panel, settings go by their config names: what you see here is what the file says, and a name can be
//! looked up in pms.example.toml for the whole story. Hover a name for a hint; a name in amber differs from its
//! default, and ↺ puts the default back.

#![windows_subsystem = "windows"]

mod achievements;
mod built;
mod copy;
mod model;
mod dollars;
mod novideo;
mod nvml;
mod faces;
mod flag;
mod winui;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use eframe::egui::{self, Color32, RichText};
use pms::config::{self, Agg, AppGlow, Backdrop, Config, Exprs, Hotmic, Look, Max, MeterSpec, ShowWhen, StartGlow, Style, Toasts};
use pms::update::Status;
use pms::lang::settings as s;

use model::{Model, Section, Update, Widget, toml_meter};


const AMBER: Color32 = Color32::from_rgb(0xFF, 0xC1, 0x5A);
const ERROR: Color32 = Color32::from_rgb(0xFF, 0x8A, 0x80);
const OK: Color32 = Color32::from_rgb(0x81, 0xC7, 0x84);
const DIM: Color32 = Color32::from_gray(150);
/// The config-name column.
const KEY_WIDTH: f32 = 170.0;
/// How wide each of the whole PC's tiles is inside, under the table of what each process asks of Windows.
const PC_TILE: f32 = 132.0;
/// How wide a process's name is in the table of what each asks of Windows, before it goes onto another line.
const NAME_WIDTH: f32 = 230.0;

/// `pms-gui [--egui | --winui] [config]`: the WinUI 3 window where the PC has the Windows App Runtime (winui.rs),
/// else the egui one; `--egui` asks for the egui one, `--winui` for WinUI 3 whatever (failing without the runtime).
fn main() -> eframe::Result {
    // The daemon's questions (winui.rs): answered by the exit code; 255 where there's no WinUI 3 (the daemon then asks
    // with a task dialog of its own).
    pms::rehearsal::if_asked();
    let raw: Vec<String> = std::env::args().skip(1).collect();
    // The version that runs may be in a folder of its own (pms's versions.rs), and shortcuts name this one: its settings are the ones.
    // (It's started by hand, so it's let come to the front.)
    if let Some(theirs) = pms::versions::in_place_of_ours("pms-gui.exe")
        && let Ok(gui) = std::process::Command::new(theirs).args(std::env::args_os().skip(1)).spawn()
    {
        let _ = unsafe { windows::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(gui.id()) };
        return Ok(());
    }
    if raw.first().is_some_and(|a| a == "--ask") {
        // What to ask comes down stdin (pms::question_lines), or, run by hand, after `--ask`.
        let args = if raw.len() > 1 {
            raw[1..].to_vec()
        } else {
            let mut text = String::new();
            let _ = std::io::Read::read_to_string(&mut std::io::stdin(), &mut text);
            pms::question_args(&text)
        };
        std::process::exit(if winui::available() { winui::ask(winui::Question::from_args(&args)) } else { 255 });
    }
    // NOVIDEO's window, which the daemon opens (pms/src/novideo.rs), in the language it speaks.
    if raw.first().is_some_and(|a| a == "--novideo") {
        let language = raw.iter().position(|a| a == "--language").and_then(|i| raw.get(i + 1));
        std::process::exit(novideo::run(language.map(String::as_str), raw.iter().any(|a| a == "--lena-here")));
    }
    pms::daemon::migrate();
    let args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    let flag = |f: &str| args.iter().any(|a| a == f);
    let path = config::given(args.iter().find(|a| !a.to_string_lossy().starts_with("--")).cloned());
    // `--page=tv`: to that page, in the window that's open if there is one.
    let page = args.iter().find_map(|a| a.to_string_lossy().strip_prefix("--page=").map(str::to_string));
    if page.as_deref().is_some_and(model::go_to_page) {
        return Ok(());
    }
    if flag("--welcome") || flag("--whats-new") {
        std::process::exit(if winui::available() { winui::welcome(path, flag("--whats-new")) } else { 255 });
    }
    // One settings window for the user's own settings: starting another brings that one to the front.
    if config::is_default(&path) && !model::only_window(flag("--egui") || flag("--winui")) {
        return Ok(());
    }
    // `--no-winui` acts as if the Windows App Runtime weren't here.
    let runtime = !flag("--no-winui") && winui::available();
    let mut fallback = None;
    if !flag("--egui") {
        if flag("--winui") || runtime {
            match winui::run(path.clone(), page.as_deref()) {
                Ok(()) => return Ok(()),
                // It can't start (only once a process: Application::Start), so the egui one does.
                Err(e) => {
                    eprintln!("WinUI 3: {e}; the egui window instead");
                    fallback = Some(copy::CLASSIC_FAILED);
                }
            }
        } else {
            fallback = Some(copy::CLASSIC_NO_RUNTIME);
        }
    }
    egui_main(path, runtime, fallback, page.as_deref().and_then(page_tagged).unwrap_or(Page::General))
}

fn page_tagged(tag: &str) -> Option<Page> {
    match tag {
        "general" => Some(Page::General),
        "widgets" => Some(Page::Widgets),
        "meters" => Some(Page::Meters),
        "counters" => Some(Page::Counters),
        "look" => Some(Page::Backdrop),
        "tv" => Some(Page::Tv),
        "thc" => Some(Page::Thc),
        "pd" => Some(Page::PAndD),
        // The PIMPBOX's games have a page each in the WinUI window; here, they're on the PIMPBOX's.
        "pimpbox" | "poom" | "rock" => Some(Page::Pimpbox),
        "iss" => Some(Page::NumberOne),
        "twatch" => Some(Page::Twatch),
        "hotmic" => Some(Page::Hotmic),
        "toasts" => Some(Page::Toasts),
        "network" => Some(Page::Network),
        "power" => Some(Page::Power),
        "logs" => Some(Page::Logs),
        "sandbox" => Some(Page::Sandbox),
        _ => None,
    }
}

fn egui_main(path: PathBuf, runtime: bool, fallback: Option<pms::lang::settings::Id>, page: Page) -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: {
            let v = egui::ViewportBuilder::default().with_title(model::WINDOW_TITLE).with_inner_size([960.0, 700.0]).with_min_inner_size([760.0, 460.0]);
            // The logo in the title bar and Alt+Tab (pms-art renders it).
            match eframe::icon_data::from_png_bytes(include_bytes!("../../assets/icon/pms-64.png")) {
                Ok(icon) => v.with_icon(icon),
                Err(_) => v,
            }
        },
        ..Default::default()
    };
    eframe::run_native(
        "PimpMyShell",
        options,
        Box::new(move |cc| {
            fonts(&cc.egui_ctx);
            style(&cc.egui_ctx);
            Ok(Box::new(Gui::open(path, runtime, fallback, page)))
        }),
    )
}

/// Segoe UI, like the rest of Windows, Cascadia Mono for config names, and Segoe UI Symbol for arrows and such.
fn fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let dir = std::path::Path::new(r"C:\Windows\Fonts");
    for (name, file, family, first) in [
        ("segoe", "segoeui.ttf", egui::FontFamily::Proportional, true),
        ("cascadia", "CascadiaMono.ttf", egui::FontFamily::Monospace, true),
        ("symbols", "seguisym.ttf", egui::FontFamily::Proportional, false),
        ("symbols", "seguisym.ttf", egui::FontFamily::Monospace, false),
    ] {
        let Ok(data) = std::fs::read(dir.join(file)) else { continue };
        fonts.font_data.entry(name.into()).or_insert_with(|| Arc::new(egui::FontData::from_owned(data)));
        let list = fonts.families.entry(family).or_default();
        if first { list.insert(0, name.into()) } else { list.push(name.into()) }
    }
    ctx.set_fonts(fonts);
}

/// Flat and dark, square widgets, a quiet stripe: in the manner of Nagare's panel.
fn style(ctx: &egui::Context) {
    ctx.set_visuals(egui::Visuals::dark());
    ctx.global_style_mut(|s| {
        s.spacing.item_spacing = egui::vec2(8.0, 6.0);
        s.spacing.button_padding = egui::vec2(8.0, 3.0);
        s.spacing.interact_size.y = 22.0;
        let v = &mut s.visuals;
        v.panel_fill = Color32::from_rgb(0x1B, 0x1C, 0x20);
        v.window_fill = Color32::from_rgb(0x22, 0x23, 0x28);
        v.faint_bg_color = Color32::from_rgb(0x20, 0x21, 0x26);
        v.extreme_bg_color = Color32::from_rgb(0x12, 0x13, 0x16);
        let w = &mut v.widgets;
        for w in [&mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open, &mut w.noninteractive] {
            w.corner_radius = egui::CornerRadius::ZERO;
        }
        w.inactive.weak_bg_fill = Color32::from_rgb(0x2A, 0x2B, 0x31);
        w.inactive.bg_fill = Color32::from_rgb(0x2E, 0x2F, 0x35);
        w.inactive.fg_stroke.color = Color32::from_gray(230);
        w.hovered.weak_bg_fill = Color32::from_rgb(0x37, 0x38, 0x3F);
        w.hovered.bg_fill = Color32::from_rgb(0x3B, 0x3C, 0x43);
        w.hovered.bg_stroke = egui::Stroke::new(1.0_f32, Color32::from_gray(0x60));
        w.hovered.fg_stroke.color = Color32::from_gray(250);
        w.active.weak_bg_fill = Color32::from_rgb(0x48, 0x49, 0x52);
        w.active.bg_fill = Color32::from_rgb(0x4C, 0x4D, 0x56);
        w.noninteractive.bg_stroke = egui::Stroke::new(1.0_f32, Color32::from_rgb(0x2C, 0x2D, 0x33));
        w.noninteractive.fg_stroke.color = Color32::from_gray(205);
        v.selection.bg_fill = Color32::from_rgb(0x2C, 0x6B, 0xA3);
        v.selection.stroke = egui::Stroke::new(1.0_f32, Color32::WHITE);
    });
}

#[derive(PartialEq, Clone, Copy)]
enum Page {
    General,
    Widgets,
    Meters,
    Counters,
    Backdrop,
    Tv,
    Thc,
    NumberOne,
    Pimpbox,
    PAndD,
    Twatch,
    Hotmic,
    Toasts,
    Network,
    Power,
    Sandbox,
    Logs,
}

impl Page {
    /// Whether it goes under another page in the list, as what it's on: THC, Number One, the console and P&D are channels of the
    /// TV.
    fn is_under(self) -> bool {
        matches!(self, Page::Thc | Page::NumberOne | Page::Pimpbox | Page::PAndD)
    }
}

const PAGES: [(Page, s::Id, s::Id); 17] = [
    (Page::General, s::GENERAL, s::CLASSIC_STYLE_STATUS_STARTUP_AND_UPDATES),
    (Page::Widgets, s::WIDGETS, s::CLASSIC_STYLE_WHATS_ALONG_THE_TASKBAR),
    (Page::Meters, s::METERS, s::CLASSIC_STYLE_THE_METERS_NEXT_TO),
    (Page::Counters, s::COUNTERS, s::CLASSIC_STYLE_WHAT_YOUR_METERS_READ),
    (Page::Backdrop, s::LOOK, s::CLASSIC_STYLE_BACKGROUND_AND_GLOWS),
    (Page::Tv, s::TV, s::CLASSIC_STYLE_THE_LITTLE_SCREEN_IN),
    (Page::Thc, s::THC, s::CLASSIC_STYLE_THE_WEATHER_ON_CHANNEL),
    (Page::NumberOne, s::NUMBER_ONE, s::CLASSIC_STYLE_THE_ISS_ON_CHANNEL),
    (Page::Pimpbox, s::PIMPBOX, s::CLASSIC_STYLE_THE_CONSOLE_ON_CHANNEL),
    (Page::PAndD, s::P_AND_D, s::CLASSIC_STYLE_THE_MONEY_SHOW_ON),
    (Page::Twatch, s::TWATCH, s::CLASSIC_STYLE_YOUR_FAVORITE_CHANNELS_LIVE),
    (Page::Hotmic, s::HOTMIC, s::CLASSIC_STYLE_KNOW_WHEN_AN_APP),
    (Page::Toasts, s::TOASTS, s::CLASSIC_STYLE_NOTIFICATIONS_IN_THE_TASKBAR),
    (Page::Network, s::NETWORK, s::CLASSIC_STYLE_WHAT_GOES_ONLINE_AND),
    (Page::Power, s::POWER, s::CLASSIC_STYLE_WHEN_PIMPMYSHELL_GETS_OUT),
    (Page::Sandbox, s::SANDBOX, s::SANDBOX_CLASSIC_HINT),
    (Page::Logs, s::LOGS, s::CLASSIC_STYLE_WHAT_IT_WRITES_DOWN),
];

/// The egui window: the model (model.rs, which the WinUI 3 window shares), and which page and meter it shows.
/// A small button under a section that puts it back, once `update` has asked.
fn reset_line(ui: &mut egui::Ui, ask: &mut Option<Section>, section: Section) {
    ui.horizontal(|ui| {
        ui.add_space(12.0);
        if ui.small_button(s::CLASSIC_RESET_SECTION.with(&[("section", &section.name())])).clicked() {
            *ask = Some(section);
        }
    });
    ui.add_space(6.0);
}

struct Gui {
    m: Model,
    page: Page,
    meter: usize,
    /// This PC can show the new (WinUI 3) window: the General page offers it.
    winui: bool,
    /// The section whose reset is waiting to be confirmed.
    confirm: Option<Section>,
    /// Resetting every setting is waiting to be confirmed.
    confirm_all: bool,
    /// Clearing the console's compiled shaders is waiting to be confirmed.
    confirm_shaders: bool,
    /// Why this window is showing instead of the WinUI 3 one, unless it was asked for.
    fallback: Option<pms::lang::settings::Id>,
}

impl Gui {
    fn open(path: PathBuf, runtime: bool, fallback: Option<pms::lang::settings::Id>, page: Page) -> Gui {
        Gui { m: Model::open(path), page, meter: 0, winui: runtime, confirm: None, confirm_all: false, confirm_shaders: false, fallback }
    }
}

impl std::ops::Deref for Gui {
    type Target = Model;
    fn deref(&self) -> &Model {
        &self.m
    }
}

impl std::ops::DerefMut for Gui {
    fn deref_mut(&mut self) -> &mut Model {
        &mut self.m
    }
}

impl eframe::App for Gui {
    /// What's waiting to be saved is saved: a favorite just moved, most of all, which waits longer than the rest.
    fn on_exit(&mut self) {
        self.save_now();
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // The panels go on the window's own ui; what else wants the context (windows, styles) has it.
        let ctx = &ui.ctx().clone();
        self.speak();
        if self.polled.elapsed() > model::POLL_EVERY {
            // This window has no table of the processes but the one of what they ask of Windows: so they're looked at only
            // while that's being counted, and its page is the one showing.
            self.m.watching_procs = self.page == Page::General && self.m.counting;
            self.poll_daemon();
            if let Some(page) = model::page_asked().as_deref().and_then(page_tagged) {
                self.page = page;
            }
        }
        let status_bar = egui::Frame::new().inner_margin(egui::Margin::symmetric(12, 6)).fill(Color32::from_rgb(0x15, 0x16, 0x19));
        egui::Panel::bottom("status").frame(status_bar).show(ui, |ui| {
            let (text, error) = &self.message;
            ui.label(RichText::new(text).color(if *error { ERROR } else { DIM }));
        });
        let sidebar = egui::Frame::new().fill(Color32::from_rgb(0x16, 0x17, 0x1A)).inner_margin(12);
        egui::Panel::left("pages").resizable(false).exact_size(180.0).frame(sidebar).show(ui, |ui| {
            ui.add_space(4.0);
            ui.label(RichText::new("PimpMyShell").size(22.0).strong().color(Color32::WHITE));
            ui.label(RichText::new(s::GENERAL_VERSION.with(&[("version", &pms::version::CURRENT)])).small().color(DIM));
            if let Some(built) = built::line() {
                ui.label(RichText::new(built).small().color(DIM));
            }
            ui.add_space(14.0);
            let issues = self.m.issues();
            for (page, name, hint) in PAGES {
                let (name, hint) = (name.t(), hint.t());
                let selected = self.page == page;
                // A page with a setting that couldn't be used says so in red.
                let marked = issues.iter().any(|(_, on, _)| page_tagged(on) == Some(page));
                let r = if page == Page::General {
                    // The first stop, larger, with the one thing to know at a glance: whether the daemon runs.
                    let (state, color) = if self.daemon_running { (s::STATE_RUNNING.t(), OK) } else { (s::STATE_NOT_RUNNING.t(), AMBER) };
                    let mut job = egui::text::LayoutJob::default();
                    let (style, align) = (ui.style().clone(), egui::Align::LEFT);
                    RichText::new(name).size(17.0).strong().color(if marked { Color32::LIGHT_RED } else { Color32::WHITE }).append_to(&mut job, &style, egui::FontSelection::Default, align);
                    RichText::new(format!("\n{state}")).size(12.5).color(color).append_to(&mut job, &style, egui::FontSelection::Default, align);
                    let fill = if selected { Color32::from_rgb(0x2C, 0x30, 0x38) } else { Color32::from_rgb(0x21, 0x23, 0x28) };
                    let button = egui::Button::new(job).fill(fill).corner_radius(6.0).min_size(egui::vec2(156.0, 54.0));
                    let r = ui.add(button);
                    ui.add_space(6.0);
                    ui.separator();
                    ui.add_space(2.0);
                    r
                } else {
                    // Left-aligned, the width of the pane (a justified layout); a page that goes under another, indented.
                    // And one that warns of something (ROCK drawing in software, on the PIMPBOX's), in amber.
                    let warned = page == Page::Pimpbox && self.m.rock_software.is_some();
                    let ink = if marked { Color32::LIGHT_RED } else if warned { AMBER } else if selected { Color32::WHITE } else { Color32::from_gray(185) };
                    let text = RichText::new(name).size(if page.is_under() { 14.0 } else { 15.0 }).color(ink);
                    let indent = if page.is_under() { 16.0 } else { 0.0 };
                    ui.horizontal(|ui| {
                        ui.add_space(indent);
                        ui.with_layout(egui::Layout::top_down_justified(egui::Align::Min), |ui| {
                            ui.add(egui::Button::new(text).selected(selected).fill(if selected { Color32::from_rgb(0x2C, 0x6B, 0xA3) } else { Color32::TRANSPARENT }).min_size(egui::vec2(156.0 - indent, 30.0)))
                        })
                        .inner
                    })
                    .inner
                };
                if r.clicked() {
                    self.page = page;
                }
                r.on_hover_text(hint);
            }
            // The way back to the WinUI 3 window, on every page. On a PC without the Windows App Runtime, it says so.
            ui.with_layout(egui::Layout::bottom_up(egui::Align::Min).with_cross_justify(true), |ui| {
                ui.add_space(4.0);
                let open = ui
                    .add_enabled(self.winui, egui::Button::new(RichText::new(s::CLASSIC_UI_NEW_SETTINGS_WINDOW.t()).size(14.0)).min_size(egui::vec2(156.0, 32.0)))
                    .on_hover_text(s::CLASSIC_UI_THE_WINDOWS_11_STYLE.t())
                    .on_disabled_hover_text(s::CLASSIC_UI_NEEDS_THE_WINDOWS_APP.t());
                if open.clicked() {
                    self.m.open_new();
                }
            });
        });
        let body = egui::Frame::new().fill(Color32::from_rgb(0x1B, 0x1C, 0x20)).inner_margin(egui::Margin::symmetric(18, 10));
        if self.problem.is_none() && !self.config.issues.is_empty() {
            let issues = self.m.issues();
            let unusable = self.config.issues.iter().any(|e| !pms::config::issue_is_unknown(e));
            egui::Panel::top("ignored").show(ui, |ui| {
                ui.add_space(6.0);
                let (said, color) = if unusable { (s::CLASSIC_UI_SOME_SETTINGS_IN_YOUR.t(), Color32::LIGHT_RED) } else { (s::CLASSIC_UI_SOME_LINES_IN_YOUR.t(), Color32::from_rgb(0xE0, 0xB0, 0x40)) };
                ui.colored_label(color, format!("{said} {}", copy::IGNORED_LINES.t()));
                for (_, on, words) in issues {
                    ui.horizontal(|ui| {
                        if let Some(page) = page_tagged(on)
                            && ui.button(s::CLASSIC_UI_GO_TO_IT.t()).clicked()
                        {
                            self.page = page;
                        }
                        ui.label(RichText::new(words).monospace());
                    });
                }
                if ui.button(s::PROBLEM_BANNER_OPEN_SETTINGS_FILE.t()).clicked() {
                    self.open_config();
                }
                ui.add_space(4.0);
            });
        }
        if let Some(p) = self.problem.clone() {
            egui::Panel::top("problem").show(ui, |ui| {
                ui.add_space(6.0);
                ui.colored_label(egui::Color32::LIGHT_RED, s::CLASSIC_UI_THERES_A_PROBLEM_IN.t());
                ui.label(RichText::new(p.words()).monospace());
                ui.horizontal(|ui| {
                    if ui.button(s::PROBLEM_BANNER_OPEN_SETTINGS_FILE.t()).clicked() {
                        self.open_config();
                    }
                    if ui.button(s::GENERAL_SHOW_IN_FILE_EXPLORER.t()).clicked() {
                        self.show_config();
                    }
                    if ui.add_enabled(self.has_last_good(), egui::Button::new(s::PROBLEM_BANNER_RESTORE_LAST_WORKING_SETTINGS.t())).clicked() {
                        self.restore_last_good();
                    }
                });
                ui.add_space(6.0);
            });
        }
        // What the console's kept compiled is looked at as its page comes up, and for as long as it shows: not for every frame.
        self.m.watch_shaders(self.page == Page::Pimpbox);
        egui::CentralPanel::default().frame(body).show(ui, |ui| {
            if let Some(why) = self.fallback {
                let note = egui::Frame::new().fill(Color32::from_rgb(0x2B, 0x28, 0x1C)).stroke(egui::Stroke::new(1.0f32, AMBER)).corner_radius(6).inner_margin(10);
                note.show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new(why.t()).color(Color32::from_gray(230)));
                    if why == copy::CLASSIC_NO_RUNTIME {
                        ui.hyperlink_to(copy::RUNTIME_DOWNLOAD.0.t(), copy::RUNTIME_DOWNLOAD.1);
                    }
                });
                ui.add_space(8.0);
            }
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| match self.page {
                Page::General => self.general(ui),
                Page::Widgets => self.widgets(ui),
                Page::Meters => self.meters(ui),
                Page::Counters => self.counter_rows(ui),
                Page::Backdrop => {
                    let mut ask = None;
                    backdrop(ui, &mut self.config);
                    reset_line(ui, &mut ask, Section::Backdrop);
                    start_glow(ui, &mut self.config.start_glow);
                    reset_line(ui, &mut ask, Section::StartGlow);
                    app_glow(ui, &mut self.config.app_glow);
                    reset_line(ui, &mut ask, Section::AppGlow);
                    self.confirm = ask.or(self.confirm);
                }
                Page::Tv => tv(ui, &mut self.m),
                Page::Thc => {
                    ui.label(copy::THC.1.t());
                    thc(ui, &mut self.m);
                }
                Page::PAndD => {
                    ui.label(copy::P_AND_D.1.t());
                    novideo(ui, &mut self.m);
                }
                Page::Pimpbox => pimpbox(ui, &mut self.m, &mut self.confirm_shaders),
                Page::NumberOne => {
                    ui.label(copy::NUMBER_ONE.1.t());
                    number_one(ui, &mut self.m);
                }
                Page::Twatch => {
                    twatch(ui, &mut self.m);
                    let mut ask = None;
                    reset_line(ui, &mut ask, Section::Twatch);
                    self.confirm = ask.or(self.confirm);
                }
                Page::Hotmic => {
                    hotmic(ui, &mut self.config.hotmic);
                    let mut ask = None;
                    reset_line(ui, &mut ask, Section::Hotmic);
                    self.confirm = ask.or(self.confirm);
                }
                Page::Toasts => {
                    toasts(ui, &mut self.m);
                    let mut ask = None;
                    reset_line(ui, &mut ask, Section::Toasts);
                    self.confirm = ask.or(self.confirm);
                }
                Page::Network => network(ui, &mut self.m),
                Page::Power => {
                    power(ui, &mut self.m);
                    let mut ask = None;
                    reset_line(ui, &mut ask, Section::Performance);
                    self.confirm = ask.or(self.confirm);
                }
                Page::Logs => self.logs(ui),
                Page::Sandbox => sandbox(ui, &mut self.m),
            });
        });
        // Asking before a section goes back to its defaults.
        if let Some(section) = self.confirm {
            egui::Window::new(s::VIEW_RESET_SECTION.with(&[("section", &section.name())])).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
                ui.set_max_width(340.0);
                ui.label(self.m.warning(section));
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button(s::VIEW_RESET.t()).clicked() {
                        self.m.reset(section);
                        self.confirm = None;
                    }
                    if ui.button(s::VIEW_CANCEL.t()).clicked() {
                        self.confirm = None;
                    }
                });
            });
        }
        if self.confirm_all {
            egui::Window::new(s::VIEW_RESET_EVERY_SETTING.t()).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
                ui.set_max_width(340.0);
                ui.label(copy::RESET_ALL_ASK.t());
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button(s::VIEW_RESET.t()).clicked() {
                        self.m.reset_all();
                        self.confirm_all = false;
                    }
                    if ui.button(s::VIEW_CANCEL.t()).clicked() {
                        self.confirm_all = false;
                    }
                });
            });
        }
        // Asking before the console's switched off for its shaders to be cleared: that ends a game.
        if self.confirm_shaders {
            egui::Window::new(s::VIEW_SWITCH_THE_PIMPBOX_OFF.t()).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
                // Wide enough for its title, which is the question, to be read whole.
                ui.set_width(420.0);
                ui.label(copy::CLEAR_SHADERS_ASK.t());
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button(s::VIEW_SWITCH_OFF_AND_CLEAR.t()).clicked() {
                        self.m.clear_shaders();
                        self.confirm_shaders = false;
                    }
                    if ui.button(s::VIEW_CANCEL.t()).clicked() {
                        self.confirm_shaders = false;
                    }
                });
            });
        }
        self.autosave();
        // Keep ticking while a save or an update is under way, and now and then for the daemon status.
        let busy = self.updating();
        ctx.request_repaint_after(if self.edited_at.is_some() || busy { Duration::from_millis(100) } else { Duration::from_secs(2) });
    }
}

// ---------------------------------------------------------------------------------------------
// Rows: a config name, its control, and ↺ back to the default.

fn heading(ui: &mut egui::Ui, title: &str, help: &str) {
    ui.add_space(6.0);
    ui.label(RichText::new(title).size(20.0).strong().color(Color32::WHITE));
    if !help.is_empty() {
        ui.label(RichText::new(help).color(DIM));
    }
    ui.add_space(6.0);
}

/// A collapsible section of rows, named for its config table.
fn section(ui: &mut egui::Ui, title: &str, body: impl FnOnce(&mut egui::Ui)) {
    egui::CollapsingHeader::new(RichText::new(title).size(15.0).strong().color(Color32::WHITE)).default_open(true).show(ui, |ui| {
        egui::Grid::new(title).num_columns(3).striped(true).spacing([10.0, 6.0]).min_col_width(KEY_WIDTH).show(ui, body);
    });
    ui.add_space(6.0);
}

/// One setting, by its id (copy.rs): its title (amber when it isn't the default; pointing to it shows what it does and
/// its key in the file), its control, and ↺ to put the default back.
fn row<T: PartialEq + Clone>(ui: &mut egui::Ui, id: &str, value: &mut T, default: T, control: impl FnOnce(&mut egui::Ui, &mut T)) {
    let changed = *value != default;
    let (title, help) = copy::setting(id);
    let text = RichText::new(title).color(if changed { AMBER } else { Color32::from_gray(225) });
    let hover = if help.is_empty() { format!("pms.toml: {}", copy::key(id)) } else { format!("{help}\n\npms.toml: {}", copy::key(id)) };
    ui.add(egui::Label::new(text).sense(egui::Sense::hover())).on_hover_text(hover);
    ui.horizontal_top(|ui| control(ui, value));
    if changed && ui.small_button("↺").on_hover_text(s::RESET_BUTTON_RESET_TO_DEFAULT.t()).clicked() {
        *value = default;
    } else if !changed {
        ui.label("");
    }
    ui.end_row();
}

/// A setting the file may leave out: it shows what's in effect, the default, until changed; changed back to the
/// default, it's left out again.
fn opt_row<T: PartialEq + Clone>(ui: &mut egui::Ui, id: &str, value: &mut Option<T>, default: T, control: impl FnOnce(&mut egui::Ui, &mut T)) {
    let mut v = value.clone().unwrap_or_else(|| default.clone());
    row(ui, id, &mut v, default.clone(), control);
    if value.as_ref() != Some(&v) && (value.is_some() || v != default) {
        *value = (v != default).then_some(v);
    }
}

/// An optional setting of a meter: as `opt_row`, but changed (and Reset) against what the shipped meter of the same
/// name has (`shipped`); unset, it still means the code's `default`.
fn opt_row_base<T: PartialEq + Clone>(ui: &mut egui::Ui, id: &str, shipped: Option<T>, value: &mut Option<T>, default: T, control: impl FnOnce(&mut egui::Ui, &mut T)) {
    let mut v = value.clone().unwrap_or_else(|| default.clone());
    let before = v.clone();
    row(ui, id, &mut v, shipped.unwrap_or_else(|| default.clone()), control);
    if v != before {
        *value = (v != default).then_some(v);
    }
}

fn parse_color(s: &str) -> Color32 {
    let hex = s.trim_start_matches('#');
    let n = u32::from_str_radix(hex, 16).unwrap_or(0xFFFFFF);
    match hex.len() {
        8 => Color32::from_rgba_unmultiplied((n >> 16) as u8, (n >> 8) as u8, n as u8, (n >> 24) as u8),
        _ => Color32::from_rgb((n >> 16) as u8, (n >> 8) as u8, n as u8),
    }
}

fn format_color(c: Color32) -> String {
    let [r, g, b, a] = c.to_srgba_unmultiplied();
    if a == 255 { format!("#{r:02X}{g:02X}{b:02X}") } else { format!("#{a:02X}{r:02X}{g:02X}{b:02X}") }
}

/// A swatch that opens a picker, and the hex the config keeps (`#RRGGBB` / `#AARRGGBB`).
fn color(ui: &mut egui::Ui, value: &mut String) {
    let mut c = parse_color(value);
    if egui::color_picker::color_edit_button_srgba(ui, &mut c, egui::color_picker::Alpha::OnlyBlend).changed() {
        *value = format_color(c);
    }
    ui.add(egui::TextEdit::singleline(value).desired_width(92.0).font(egui::TextStyle::Monospace));
}

fn text(ui: &mut egui::Ui, value: &mut String, hint: &str, width: f32) {
    // Sized outright: in a grid a text box would shrink to the column as it was last frame, and never grow.
    ui.add_sized([width, ui.spacing().interact_size.y], egui::TextEdit::singleline(value).hint_text(hint).font(egui::TextStyle::Monospace));
}

fn number<T: egui::emath::Numeric>(ui: &mut egui::Ui, value: &mut T, range: std::ops::RangeInclusive<T>, suffix: &str) {
    ui.add(egui::DragValue::new(value).range(range).suffix(suffix));
}

/// One of `options` (the file's value, what the window calls it: copy.rs).
fn choice(ui: &mut egui::Ui, id: &str, value: &mut String, options: &[(&str, pms::lang::settings::Id)]) {
    let shown = options.iter().find(|(o, _)| *o == value.as_str()).map_or(value.clone(), |(_, label)| label.t().to_string());
    egui::ComboBox::from_id_salt(id).width(170.0).selected_text(shown).show_ui(ui, |ui| {
        for (o, label) in options {
            ui.selectable_value(value, o.to_string(), label.t());
        }
    });
}

/// A list of strings, one per line with ✕, and + to add.
fn string_list(ui: &mut egui::Ui, id: &str, items: &mut Vec<String>, hint: &str) {
    ui.push_id(id, |ui| {
        ui.vertical(|ui| {
            let mut remove = None;
            for (i, item) in items.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    text(ui, item, hint, 280.0);
                    if ui.small_button("✕").clicked() {
                        remove = Some(i);
                    }
                });
            }
            if let Some(i) = remove {
                items.remove(i);
            }
            if ui.small_button(s::CLASSIC_STRING_LIST_ADD.t()).clicked() {
                items.push(String::new());
            }
        });
    });
}


/// A color per part a meter draws (`parts`, by name). No add or remove: how many there are is the meter's.
fn color_slots(ui: &mut egui::Ui, parts: &[String], items: &mut Vec<String>) {
    ui.vertical(|ui| {
        for (k, part) in parts.iter().enumerate() {
            // A part without a color yet shows the new one; only a change writes it (and fills in any before it).
            let mut c = items.get(k).cloned().unwrap_or_else(|| "#4FC3F7".into());
            let before = c.clone();
            ui.horizontal(|ui| {
                ui.add_sized([110.0, 18.0], egui::Label::new(part.as_str()).truncate());
                ui.push_id(k, |ui| color(ui, &mut c));
            });
            if c != before {
                if items.len() <= k {
                    items.resize(k + 1, "#4FC3F7".into());
                }
                items[k] = c;
            }
        }
    });
}
/// `max` / `show_above`: none, a number, or an expression.
fn max_editor(ui: &mut egui::Ui, id: &str, value: &mut Option<Max>) {
    ui.push_id(id, |ui| {
        let kind = match value {
            None => 0,
            Some(Max::Number(_)) => 1,
            Some(Max::Expr(_)) => 2,
        };
        let mut new_kind = kind;
        egui::ComboBox::from_id_salt("kind").width(100.0).selected_text([s::UNITS_NONE.t(), s::MAX_EDITOR_NUMBER.t(), s::METER_EXPR.t()][kind]).show_ui(ui, |ui| {
            ui.selectable_value(&mut new_kind, 0, s::UNITS_NONE.t());
            ui.selectable_value(&mut new_kind, 1, s::MAX_EDITOR_NUMBER.t());
            ui.selectable_value(&mut new_kind, 2, s::METER_EXPR.t());
        });
        if new_kind != kind {
            *value = match new_kind {
                1 => Some(Max::Number(100.0)),
                2 => Some(Max::Expr(String::new())),
                _ => None,
            };
        }
        match value {
            Some(Max::Number(n)) => {
                ui.add(egui::DragValue::new(n).speed(1.0));
            }
            Some(Max::Expr(e)) => text(ui, e, s::MAX_EDITOR_FOR_EXAMPLE_RAM_TOTAL.t(), 200.0),
            None => {}
        }
    });
}

/// A table that's in the file or not (`[hotmic]`, say): a switch, and its rows when on.
fn switch<T>(ui: &mut egui::Ui, label: &str, value: &mut Option<T>, make: impl FnOnce() -> T) {
    let mut on = value.is_some();
    if ui.checkbox(&mut on, RichText::new(label).size(14.0)).changed() {
        *value = on.then(make);
    }
    ui.add_space(4.0);
}

// ---------------------------------------------------------------------------------------------
// Pages


impl Gui {
    fn general(&mut self, ui: &mut egui::Ui) {
        heading(ui, copy::GENERAL.0.t(), copy::GENERAL.1.t());
        section(ui, "PimpMyShell", |ui| {
            ui.label(s::CLASSIC_GENERAL_STATUS.t());
            ui.horizontal(|ui| {
                if self.daemon_running {
                    ui.label(RichText::new(s::STATE_RUNNING.t()).color(OK));
                    if ui.button(s::GENERAL_STOP.t()).on_hover_text(s::GENERAL_STOP_PIMPMYSHELL_AND_RESTORE.t()).clicked() {
                        self.stop_daemon();
                    }
                } else {
                    ui.label(RichText::new(s::STATE_NOT_RUNNING.t()).color(AMBER));
                    if ui.button(s::GENERAL_START.t()).clicked() {
                        self.start_daemon();
                    }
                }
            });
            ui.label("");
            ui.end_row();

            ui.label(s::GENERAL_SETTINGS_FILE.t());
            ui.horizontal(|ui| {
                // The button first: a long path gives way to it, not the other way around.
                ui.set_max_width(520.0);
                if ui.small_button(s::GENERAL_SHOW_IN_FILE_EXPLORER.t()).clicked() {
                    self.show_config();
                }
                ui.add(egui::Label::new(RichText::new(pms::shown(&self.path)).monospace().small()).truncate());
            });
            ui.label("");
            ui.end_row();

            ui.label(s::GENERAL_TWATCH_TV_WATCHLIST.t());
            ui.horizontal(|ui| {
                ui.set_max_width(520.0);
                if ui.small_button(s::GENERAL_SHOW_IN_FILE_EXPLORER.t()).clicked() {
                    self.show_watchlist();
                }
                ui.add(egui::Label::new(RichText::new(pms::shown(&pms::config::watchlist_path(&self.path))).monospace().small()).truncate());
            });
            ui.label("");
            ui.end_row();

            ui.label(s::GENERAL_NETWORK_SETTINGS.t());
            ui.horizontal(|ui| {
                ui.set_max_width(520.0);
                if ui.small_button(s::GENERAL_SHOW_IN_FILE_EXPLORER.t()).clicked() {
                    self.show_network();
                }
                ui.add(egui::Label::new(RichText::new(pms::shown(&pms::config::network_path(&self.path))).monospace().small()).truncate());
            });
            ui.label(copy::PRIVATE_FILES.t());
            ui.end_row();

            ui.label(s::CLASSIC_GENERAL_EXPLORER.t());
            ui.horizontal(|ui| {
                if ui.small_button(s::GENERAL_RESTART_NOW.t()).on_hover_text(s::GENERAL_GIVES_BACK_WHAT_EXPLORERS.t()).clicked() {
                    self.restart_explorer();
                }
                ui.checkbox(&mut self.config.notify_explorer, copy::setting("notify_explorer").0).on_hover_text(copy::setting("notify_explorer").1);
                ui.checkbox(&mut self.config.restart_notification_service, copy::setting("restart_notification_service").0).on_hover_text(copy::setting("restart_notification_service").1);
            });
            ui.label("");
            ui.end_row();

            ui.label(copy::RESET_ALL.0.t());
            if ui.small_button(s::GENERAL_RESET.t()).on_hover_text(copy::RESET_ALL.1.t()).clicked() {
                self.confirm_all = true;
            }
            ui.label("");
            ui.end_row();

            ui.label(s::GENERAL_START_WHEN_I_SIGN.t()).on_hover_text(s::GENERAL_RUN_PIMPMYSHELL_AUTOMATICALLY_WHEN.t());
            let mut on = self.autostarts();
            if ui.checkbox(&mut on, "").changed() {
                self.set_autostart(on);
            }
            ui.label("");
            ui.end_row();
        });

        self.activity(ui);

        let c = &mut self.config;
        section(ui, s::GENERAL_TASKBAR.t(), |ui| {
            row(ui, "theme", &mut c.theme, "auto".into(), |ui, v| choice(ui, "theme", v, copy::THEMES));
            row(ui, "meter_height", &mut c.meter_height, "tall".into(), |ui, v| {
                choice(ui, "height", v, copy::HEIGHTS)
            });
            row(ui, "bar_height", &mut c.bar_height, "full".into(), |ui, v| {
                choice(ui, "bar-height", v, copy::HEIGHTS)
            });
            row(ui, "interval_ms", &mut c.interval_ms, 1000, |ui, v| number(ui, v, 16..=60_000, " ms"));
            row(ui, "software_gpus", &mut c.software_gpus, false, |ui, v| {
                ui.checkbox(v, "");
            });
            row(ui, "meter_top_users", &mut c.meter_top_users, true, |ui, v| {
                ui.checkbox(v, "");
            });
            row(ui, "value_font", &mut c.value_font, None, |ui, v| {
                let mut s = v.clone().unwrap_or_default();
                text(ui, &mut s, "Cascadia Mono", 200.0);
                *v = Some(s).filter(|s| !s.is_empty());
            });
        });

        let mut ask = None;
        reset_line(ui, &mut ask, Section::Taskbar);
        self.software_update(ui);
        reset_line(ui, &mut ask, Section::Updates);
        self.confirm = ask.or(self.confirm);
    }

    /// What each process asks of Windows (pms::activity): a switch that nothing saves, and while it's on, a table of
    /// PimpMyShell's processes, Explorer with its taskbar thread and the Desktop Window Manager, each figure so many a second;
    /// then, apart, what's the whole PC's. Pointing at a heading says what it counts and why that costs.
    fn activity(&mut self, ui: &mut egui::Ui) {
        let (title, help) = copy::ACTIVITY;
        let mut on = self.counting;
        if ui.checkbox(&mut on, RichText::new(title.t()).size(14.0)).on_hover_text(help.t()).changed() {
            self.set_counting(on);
        }
        if !self.counting {
            ui.add_space(6.0);
            return;
        }
        ui.label(RichText::new(copy::ACTIVITY_CAPTION.t()).small().color(DIM));
        // A figure, at the right of its column, with what it says to whoever points at it. Each column is as wide as its
        // heading wants: a grid's last column has no width of its own for anything to be at the right of.
        const WIDE: [f32; 6] = [52.0, 72.0, 92.0, 88.0, 72.0, 124.0];
        let place = |ui: &mut egui::Ui, wide: f32, text: RichText, hint: &str| {
            ui.allocate_ui_with_layout(egui::vec2(wide, ui.spacing().interact_size.y), egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let said = ui.label(text);
                if !hint.is_empty() {
                    said.on_hover_text(hint);
                }
            });
        };
        // On a PC with both kinds of core (pms::cores), the share of the processors is two figures, what was had on the
        // performance cores and what on the efficient ones: each at the right of its half of a place twice as wide, with a
        // dashed line between the two, which runs on into the gap between one row and the next. A row that has only the one
        // figure (the taskbar thread's, which Windows doesn't count by core) has it across both halves. The halves are as
        // narrow as a share under a hundred allows, and the last column gives up the room its heading doesn't use, so that
        // the table stays in the window.
        const HALF: f32 = 46.0;
        const BETWEEN: f32 = 13.0;
        let two = self.m.cores.split().is_some();
        let figure = |ui: &mut egui::Ui, column: usize, text: RichText, hint: &str| place(ui, if two && column == WIDE.len() - 1 { WIDE[column] - 12.0 } else { WIDE[column] }, text, hint);
        let halves = |ui: &mut egui::Ui, performance: (RichText, &str), efficient: (RichText, &str)| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                place(ui, HALF, performance.0, performance.1);
                let (line, _) = ui.allocate_exact_size(egui::vec2(BETWEEN, ui.spacing().interact_size.y), egui::Sense::hover());
                let (top, bottom) = (line.center_top() - egui::vec2(0.0, 2.5), line.center_bottom() + egui::vec2(0.0, 2.5));
                ui.painter().extend(egui::Shape::dashed_line(&[top, bottom], egui::Stroke::new(1.0, Color32::from_gray(95)), 3.0, 3.0));
                place(ui, HALF, efficient.0, efficient.1);
            });
        };
        let across = |ui: &mut egui::Ui, text: RichText, hint: &str| place(ui, 2.0 * HALF + BETWEEN, text, hint);
        // None of something, to the last place shown, is said quietly, as the other window's tables say it.
        let faded = |text: String| {
            let nothing = text.starts_with(|c: char| c.is_ascii_digit()) && text.chars().all(|c| matches!(c, '0' | '.' | '%'));
            let said = RichText::new(text).monospace();
            if nothing { said.color(Color32::from_gray(95)) } else { said }
        };
        egui::Grid::new("activity").num_columns(7).striped(true).spacing([16.0, 5.0]).show(ui, |ui| {
            ui.label(RichText::new(s::GENERAL_NAME.t()).color(DIM));
            for (i, (heading, help)) in copy::ACTIVITY_COLUMNS.into_iter().enumerate() {
                if i == 0 && two {
                    let [performance, efficient] = copy::CORES.map(|(heading, help)| (RichText::new(heading.t()).color(DIM), help.t()));
                    halves(ui, performance, efficient);
                } else {
                    figure(ui, i, RichText::new(heading.t()).color(DIM), help.t());
                }
            }
            ui.end_row();
            let (procs, theirs) = (&self.m.procs, &self.m.theirs);
            for (at, p) in procs.iter().chain(theirs).enumerate() {
                let rates = p.activity.unwrap_or(pms::activity::Rates::SOON);
                let kinds = copy::activity_kinds(&rates).unwrap_or_default();
                // No wider than a name needs to be, and onto a second line beyond that: Explorer's can say a lot.
                let named = ui.scope(|ui| {
                    ui.set_max_width(NAME_WIDTH);
                    ui.add(egui::Label::new(format!("{}{}", "    ".repeat(p.depth), p.name)).wrap())
                }).inner;
                // Explorer's says what of PimpMyShell's is in it, to whoever points.
                if !p.hint.is_empty() {
                    named.on_hover_text(&p.hint);
                }
                for (i, text) in copy::activity_row(p.cpu, &rates).into_iter().enumerate() {
                    match copy::cpu(p.cpu, p.split) {
                        copy::Cpu::Two(performance, efficient) if i == 0 => halves(ui, (faded(performance), ""), (faded(efficient), "")),
                        copy::Cpu::One(_) if i == 0 && two => across(ui, faded(text), ""),
                        _ => figure(ui, i, faded(text), if i == copy::ACTIVITY_GPU_JOBS { &kinds } else { "" }),
                    }
                }
                ui.end_row();
                // Under Explorer's row, which is the first of what isn't ours whenever there's a taskbar: the thread that draws it.
                if let Some(thread) = self.m.taskbar.as_ref().filter(|_| at == procs.len()) {
                    let (name, about) = copy::ACTIVITY_THREAD;
                    ui.label(format!("    {}", name.t())).on_hover_text(about.t());
                    for (i, text) in copy::activity_thread_row(thread).into_iter().enumerate() {
                        if i == 0 && two { across(ui, faded(text), "") } else { figure(ui, i, faded(text), "") }
                    }
                    ui.end_row();
                }
            }
        });
        // What's said under it, in lines about as wide as the table: left to themselves they'd run off the window's edge.
        // As wide as what's on show, at most: the table above may have made the page wider than the window.
        let room = (ui.clip_rect().right() - ui.cursor().left()).clamp(200.0, 700.0);
        ui.vertical(|ui| {
            ui.set_width(room);
            let said = |ui: &mut egui::Ui, text: RichText| {
                ui.add(egui::Label::new(text).wrap());
            };
            said(ui, RichText::new(copy::ACTIVITY_DASH.t()).small().color(DIM));
            // On a PC with both kinds of core: what the two columns of CPU are, and that it's a try-out where it is one.
            for note in copy::cores_note(self.m.cores) {
                said(ui, RichText::new(note).small().color(DIM));
            }
            // The whole PC's, which are everybody's: apart from the table, and said to be. A tile for each, its figure first and
            // big, a few words under it, and the rest of what it is for whoever points at it; onto another row where the window's
            // too narrow for them side by side.
            if let Some(pc) = &self.m.pc {
                let (title, about) = copy::ACTIVITY_WHOLE_PC;
                ui.add_space(8.0);
                ui.label(RichText::new(title.t()).strong().color(Color32::WHITE));
                // As many to a row as there's room for, each row's tiles lined up at their tops.
                const GAP: f32 = 8.0;
                let wide = PC_TILE + 26.0;
                let in_a_row = ((room + GAP) / (wide + GAP)).floor().max(1.0) as usize;
                for row in copy::activity_pc(pc).chunks(in_a_row) {
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = GAP;
                        for stat in row {
                            let tile = egui::Frame::new().fill(Color32::from_rgb(0x22, 0x23, 0x28)).stroke(egui::Stroke::new(1.0f32, Color32::from_rgb(0x2C, 0x2D, 0x33))).corner_radius(4).inner_margin(egui::Margin::symmetric(12, 6));
                            let shown = tile.show(ui, |ui| {
                                ui.set_width(PC_TILE);
                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = 0.0;
                                    // The figure, and what goes after it small, at its foot.
                                    let mut line = egui::text::LayoutJob::default();
                                    let at_foot = |size: f32, color: Color32| egui::TextFormat { font_id: egui::FontId::proportional(size), color, valign: egui::Align::BOTTOM, ..Default::default() };
                                    line.append(&stat.figure, 0.0, at_foot(22.0, Color32::WHITE));
                                    line.append(&stat.unit, 5.0, at_foot(11.0, DIM));
                                    ui.label(line);
                                    ui.label(RichText::new(stat.label).small().color(DIM));
                                });
                            });
                            shown.response.on_hover_text(&stat.help);
                        }
                    });
                    ui.add_space(GAP);
                }
                said(ui, RichText::new(about.t()).small().color(DIM));
            }
            egui::CollapsingHeader::new(RichText::new(s::GENERAL_SHOW_MORE.t()).small()).id_salt("activity-more").show(ui, |ui| {
                said(ui, RichText::new(copy::ACTIVITY_ABOUT.t()).color(DIM));
                for (heading, help) in copy::CORES.iter().filter(|_| two).chain(copy::ACTIVITY_COLUMNS.iter().skip(1)).chain(&[copy::ACTIVITY_THREAD]) {
                    said(ui, RichText::new(format!("{}: {}", heading.t(), help.t())).color(DIM));
                }
            });
        });
        ui.add_space(8.0);
    }

    fn software_update(&mut self, ui: &mut egui::Ui) {
        let c = &mut self.config;
        section(ui, s::SOFTWARE_UPDATE_SOFTWARE_UPDATE.t(), |ui| {
            // On is the default, set or not: unset only means the first run's question hasn't been answered yet (and
            // until it is, nothing is checked). A change here answers it.
            let asked = c.update_check.is_some();
            let mut on = c.update_check != Some(false);
            row(ui, "update_check", &mut on, true, |ui, v| {
                ui.checkbox(v, if asked { "" } else { s::CLASSIC_SOFTWARE_UPDATE_YOU_HAVENT_CHOSEN_YET.t() });
            });
            if on != (c.update_check != Some(false)) {
                c.update_check = Some(on);
            }
            if on && pms::update::can_itself() && pms::update::installed() {
                // (A choice, not a setting: it has no default to go back to.)
                let chosen = c.update_itself;
                row(ui, "update_itself", &mut c.update_itself, chosen, |ui, v| {
                    ui.checkbox(v, "");
                });
            }
            row(ui, "update_channel", &mut c.update_channel, "stable".into(), |ui, v| {
                choice(ui, "update_channel", v, copy::CHANNELS)
            });
            row(ui, "update_warn", &mut c.update_warn, true, |ui, v| {
                ui.checkbox(v, "");
            });
        });
        let state = self.update.lock().unwrap().clone();
        let installed = pms::update::installed();
        let latest = self.config.latest_channel();
        let busy = matches!(state, Update::Checking | Update::Downloading(..));
        let not_installed = s::SOFTWARE_UPDATE_ONLY_AN_INSTALLED_COPY.t();
        let reinstall_help = s::SOFTWARE_UPDATE_DOWNLOAD_THIS_VERSION_EVEN.t();
        ui.horizontal(|ui| {
            ui.label(s::GENERAL_VERSION.with(&[("version", &pms::version::CURRENT)]));
            if ui.add_enabled(!busy, egui::Button::new(s::SOFTWARE_UPDATE_CHECK_FOR_UPDATES.t())).clicked() {
                self.start_check(pms::update::Ask { install: installed, automatic: false, force: false, latest, itself: false, own: false });
            }
            ui.separator();
            ui.label(s::CLASSIC_SOFTWARE_UPDATE_REINSTALL.t());
            for (label, latest) in [(s::SOFTWARE_UPDATE_STABLE_VERSION.t(), false), (s::SOFTWARE_UPDATE_LATEST_VERSION.t(), true)] {
                let button = ui.add_enabled(!busy && installed, egui::Button::new(label));
                if button.on_hover_text(reinstall_help).on_disabled_hover_text(not_installed).clicked() {
                    self.start_check(pms::update::Ask { install: true, automatic: false, force: true, latest, itself: false, own: false });
                }
            }
        });
        ui.label(RichText::new(pms::update::addresses()).small().color(DIM));
        match state {
            Update::Idle if !installed => {
                ui.label(RichText::new(s::CLASSIC_SOFTWARE_UPDATE_THIS_IS_A_PORTABLE.t()).color(DIM));
            }
            Update::Idle => {}
            Update::Checking => {
                ui.label(s::SOFTWARE_UPDATE_CHECKING_FOR_UPDATES.t());
            }
            Update::Downloading(done, total) => {
                let bar = egui::ProgressBar::new(done as f32 / total.max(1) as f32).desired_width(320.0);
                ui.add(bar.text(s::SOFTWARE_UPDATE_DOWNLOADING.with(&[("done", &(done / 1024)), ("total", &(total / 1024))])));
            }
            Update::Done(Status::UpToDate { stable }) => {
                let which = if latest { s::SOFTWARE_UPDATE_THE_LATEST_RELEASE.t() } else { s::SOFTWARE_UPDATE_THE_LATEST_STABLE_VERSION.t() };
                ui.label(RichText::new(s::CLASSIC_UP_TO_DATE.with(&[("which", &which), ("version", &stable)])).color(OK));
            }
            // (Only the daemon gets one in place, and says so itself.)
            Update::Done(Status::InPlace { .. } | Status::NotHere { .. }) => {}
            Update::Done(Status::Available { version }) => {
                ui.horizontal(|ui| {
                    ui.label(s::CLASSIC_AVAILABLE.with(&[("version", &version)]));
                    if ui.button(s::SOFTWARE_UPDATE_GO_TO_THE_RELEASE.t()).clicked() {
                        model::open_page(&pms::update::release_page(&version));
                    }
                });
            }
            Update::Done(Status::Stuck { version }) => {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(s::CLASSIC_DIDNT_INSTALL.with(&[("version", &version)])).color(ERROR));
                    if ui.button(s::SOFTWARE_UPDATE_GO_TO_THE_RELEASES.t()).clicked() {
                        model::open_page(pms::update::RELEASES_PAGE);
                    }
                });
            }
            Update::Done(Status::Ready { version, path, sha256 }) => {
                let note = if version == pms::version::CURRENT {
                    s::SOFTWARE_UPDATE_ITS_THE_VERSION_YOU.t().to_string()
                } else if pms::version::newer(pms::version::CURRENT, &version) {
                    s::SOFTWARE_UPDATE_OLDER.with(&[("version", &pms::version::CURRENT)])
                } else {
                    String::new()
                };
                ui.label(RichText::new(s::CLASSIC_READY.with(&[("version", &version), ("more", &note)])).color(OK));
                ui.horizontal(|ui| {
                    let install = ui.button(s::SOFTWARE_UPDATE_INSTALL_AND_RESTART.t());
                    if install.on_hover_text(s::SOFTWARE_UPDATE_THE_TASKBAR_RETURNS_TO.t()).clicked() {
                        self.install(&path, &version, &sha256);
                    }
                    if ui.button(s::SOFTWARE_UPDATE_NOT_NOW.t()).clicked() {
                        *self.update.lock().unwrap() = Update::Idle;
                    }
                });
            }
            Update::Failed(e) => {
                ui.label(RichText::new(s::CLASSIC_COULDNT_CHECK.with(&[("why", &e)])).color(ERROR));
            }
        }
    }

    fn meters(&mut self, ui: &mut egui::Ui) {
        heading(ui, copy::METERS.0.t(), copy::METERS.1.t());
        let mut ask = None;
        reset_line(ui, &mut ask, Section::Meters);
        self.confirm = ask.or(self.confirm);
        let interval = self.config.interval_ms;
        // What's shipped that you've removed, a click from coming back.
        let missing: Vec<String> = self.m.missing_meters().iter().map(|m| m.label.clone()).collect();
        let mut restore = None;
        // The meters, not the TVs (they're widgets of their own), and which is selected. What's asked of the list is done after it.
        let plain = self.m.plain_meters();
        if !plain.contains(&self.meter) {
            self.meter = plain.first().copied().unwrap_or(0);
        }
        let (mut action, mut add): (Option<(&str, usize)>, bool) = (None, false);
        let meters = &mut self.m.config.meters;
        let baseline = &self.m.baseline;
        ui.horizontal_top(|ui| {
            // The list, in the taskbar's order: a swatch, the label, its style.
            ui.vertical(|ui| {
                ui.set_width(230.0);
                let mut group: Option<&str> = None;
                for (n, &i) in plain.iter().enumerate() {
                    let m = &meters[i];
                    if n > 0 && m.group.as_deref() != group {
                        ui.add_space(4.0);
                    }
                    group = m.group.as_deref();
                    let swatch = m.color.as_ref().or(m.colors.first()).map(|c| parse_color(c)).unwrap_or(Color32::GRAY);
                    let selected = self.meter == i;
                    let fill = if selected { Color32::from_rgb(0x1F, 0x3F, 0x60) } else { Color32::from_rgb(0x23, 0x24, 0x29) };
                    let r = egui::Frame::new()
                        .fill(fill)
                        .inner_margin(egui::Margin::symmetric(8, 4))
                        .show(ui, |ui| {
                            ui.set_width(214.0);
                            ui.horizontal(|ui| {
                                let (rect, _) = ui.allocate_exact_size(egui::vec2(4.0, 18.0), egui::Sense::hover());
                                ui.painter().rect_filled(rect, 0.0, swatch.to_opaque());
                                ui.label(RichText::new(&m.label).strong().color(Color32::WHITE));
                                ui.label(RichText::new(format!("{:?}", m.style).to_lowercase()).small().color(DIM));
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if ui.small_button("✕").on_hover_text(s::LIST_REMOVE.t()).clicked() {
                                        action = Some(("remove", i));
                                    }
                                    if ui.add_enabled(n + 1 < plain.len(), egui::Button::new("↓").small()).on_hover_text(s::METERS_MOVE_DOWN.t()).clicked() {
                                        action = Some(("down", i));
                                    }
                                    if ui.add_enabled(n > 0, egui::Button::new("↑").small()).on_hover_text(s::METERS_MOVE_UP.t()).clicked() {
                                        action = Some(("up", i));
                                    }
                                });
                            });
                        })
                        .response
                        .interact(egui::Sense::click());
                    if r.clicked() {
                        self.meter = i;
                    }
                }
                ui.add_space(6.0);
                if ui.button(s::CLASSIC_METERS_ADD_METER.t()).clicked() {
                    add = true;
                }
                if !missing.is_empty() {
                    ui.add_space(10.0);
                    ui.label(RichText::new(s::METERS_ADD_BACK.t()).strong().color(Color32::WHITE));
                    ui.horizontal_wrapped(|ui| {
                        for label in &missing {
                            if ui.button(format!("+ {label}")).clicked() {
                                restore = Some(label.clone());
                            }
                        }
                    });
                }
            });
            ui.add_space(10.0);
            ui.vertical(|ui| match meters.get_mut(self.meter).filter(|m| !model::is_screen(m)) {
                Some(m) => {
                    let base = baseline.meters.iter().find(|b| b.label.eq_ignore_ascii_case(&m.label)).cloned();
                    meter_editor(ui, m, base.as_ref(), interval)
                }
                None => {
                    ui.label(s::CLASSIC_METERS_YOU_DONT_HAVE_ANY.t());
                }
            });
        });
        match action {
            Some(("remove", i)) => {
                self.m.config.meters.remove(i);
            }
            Some((way, i)) => self.meter = self.m.move_meter(i, way == "up"),
            None => {}
        }
        if add {
            let at = self.m.new_meter_at();
            self.m.config.meters.insert(at, toml_meter(model::NEW_METER));
            self.meter = at;
        }
        if let Some(at) = restore.and_then(|label: String| self.m.restore_meter(&label)) {
            self.meter = at;
        }
    }

    /// What's along the taskbar, in its order: the meters, together; each TV and Twatch TV; and the Hot Mic's label at an end.
    fn widgets(&mut self, ui: &mut egui::Ui) {
        heading(ui, copy::WIDGETS.0.t(), copy::WIDGETS.1.t());
        let widgets = self.m.widgets();
        if widgets.is_empty() {
            ui.label(copy::WIDGETS_NONE.t());
        }
        let mut moved = None;
        for (at, w) in widgets.iter().enumerate() {
            let meters = &self.m.config.meters;
            let (title, what) = match *w {
                Widget::Meters => (s::METERS.t().to_string(), self.m.plain_meters().iter().map(|&i| meters[i].label.as_str()).collect::<Vec<_>>().join(", ")),
                Widget::Screen(i) if model::is_twatch(&meters[i]) => (meters[i].label.clone(), s::TWATCH.t().to_string()),
                Widget::Screen(i) => (meters[i].label.clone(), s::TV.t().to_string()),
                Widget::Mic => (s::HOTMIC.t().to_string(), if at == 0 { copy::WIDGET_MIC_FIRST.t() } else { copy::WIDGET_MIC_LAST.t() }.to_string()),
            };
            let (left, right) = (self.m.can_move_widget(at, true), self.m.can_move_widget(at, false));
            egui::Frame::new().fill(Color32::from_rgb(0x23, 0x24, 0x29)).inner_margin(egui::Margin::symmetric(10, 6)).show(ui, |ui| {
                ui.set_width(520.0);
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(RichText::new(title).strong().color(Color32::WHITE));
                        ui.label(RichText::new(what).small().color(DIM));
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.add_enabled(right, egui::Button::new("↓")).on_hover_text(s::WIDGET_ROW_FURTHER_RIGHT.t()).clicked() {
                            moved = Some((at, false));
                        }
                        if ui.add_enabled(left, egui::Button::new("↑")).on_hover_text(s::WIDGET_ROW_FURTHER_LEFT.t()).clicked() {
                            moved = Some((at, true));
                        }
                    });
                });
            });
            ui.add_space(2.0);
        }
        if let Some((at, left)) = moved {
            self.m.move_widget(at, left);
        }
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label(s::MICROWAVE.t()).on_hover_text(s::MICROWAVE_HELP.t());
            if ui.add_enabled(self.m.daemon_running, egui::Button::new(s::MICROWAVE_OUT.t())).clicked() {
                self.m.put_microwave_out();
            }
            ui.small(&self.m.microwave_note.0);
        });
        ui.add_space(6.0);
        if self.m.config.hotmic().is_none() {
            ui.small(copy::WIDGETS_NO_MIC.t());
        }
        ui.small(copy::ORDER_NOTE.t());
    }

    /// The logs: where they are, the last thing written, and what they can say about you.
    fn logs(&mut self, ui: &mut egui::Ui) {
        heading(ui, copy::LOGS.0.t(), copy::LOGS.1.t());
        egui::Grid::new("logs").num_columns(3).spacing([16.0, 8.0]).show(ui, |ui| {
            ui.label(s::LOGS.t());
            ui.horizontal(|ui| {
                ui.set_max_width(520.0);
                if ui.small_button(s::GENERAL_SHOW_IN_FILE_EXPLORER.t()).clicked() {
                    self.show_logs();
                }
                ui.add(egui::Label::new(RichText::new(pms::shown(&pms_tap::logfile::dir())).monospace().small()).truncate());
            });
            ui.label("");
            ui.end_row();

            ui.label(s::LOGS_LAST_LOG_ENTRY.t());
            ui.scope(|ui| {
                ui.set_max_width(520.0);
                ui.add(egui::Label::new(RichText::new(&self.last_log).monospace().small().color(DIM)).truncate());
            });
            ui.label("");
            ui.end_row();

            ui.label("");
            // One under another: a grid's cell would set them side by side, each a letter wide.
            ui.vertical(|ui| {
                ui.set_width(460.0);
                // In amber: worth a look before a log goes anywhere.
                let amber = Color32::from_rgb(0xF2, 0xB1, 0x4B);
                ui.add_space(4.0);
                ui.label(RichText::new(copy::LOG_PRIVACY.0.t()).strong().color(amber));
                ui.add(egui::Label::new(RichText::new(copy::LOG_PRIVACY.1.t()).small().color(amber)).wrap());
                ui.add(egui::Label::new(RichText::new(copy::log_contents()).small().color(amber)).wrap());
            });
            ui.label("");
            ui.end_row();

        });
    }

    fn counter_rows(&mut self, ui: &mut egui::Ui) {
        heading(ui, copy::COUNTERS.0.t(), copy::COUNTERS.1.t());
        let mut ask = None;
        reset_line(ui, &mut ask, Section::Counters);
        self.confirm = ask.or(self.confirm);
        let mut remove = None;
        egui::Grid::new("counters").num_columns(5).spacing([10.0, 6.0]).striped(true).show(ui, |ui| {
            for id in ["counter.name", "counter.path", "counter.agg", "counter.default", ""] {
                let (title, help) = if id.is_empty() { ("", "") } else { copy::setting(id) };
                ui.add(egui::Label::new(RichText::new(title).color(DIM)).sense(egui::Sense::hover())).on_hover_text(help);
            }
            ui.end_row();
            for (i, r) in self.counters.iter_mut().enumerate() {
                text(ui, &mut r.name, s::METER_LABEL.t(), 110.0);
                text(ui, &mut r.path, "\\Object(*)\\Counter", 380.0);
                let label = |a: Agg| copy::AGGS.iter().find(|(n, _)| *n == format!("{a:?}").to_lowercase()).map_or("", |(_, l)| l.t());
                egui::ComboBox::from_id_salt(("agg", i)).width(110.0).selected_text(label(r.agg)).show_ui(ui, |ui| {
                    for a in [Agg::Sum, Agg::Max, Agg::Min, Agg::Avg, Agg::Engine] {
                        ui.selectable_value(&mut r.agg, a, label(a));
                    }
                });
                ui.horizontal(|ui| {
                    let mut on = r.default.is_some();
                    if ui.checkbox(&mut on, "").changed() {
                        r.default = on.then_some(0.0);
                    }
                    if let Some(d) = &mut r.default {
                        ui.add(egui::DragValue::new(d));
                    }
                });
                if ui.small_button("✕").clicked() {
                    remove = Some(i);
                }
                ui.end_row();
            }
        });
        if let Some(i) = remove {
            self.counters.remove(i);
        }
        if ui.button(s::CLASSIC_COUNTER_ROWS_ADD_COUNTER.t()).clicked() {
            self.counters.push(model::new_counter());
        }
    }
}

/// The `[[meter]]` table's rows, those that apply to its style. `interval` is the top-level interval_ms.
// (The shipped values are cloned alike, Copy or not: one pattern for every setting.)
#[allow(clippy::clone_on_copy)]
fn meter_editor(ui: &mut egui::Ui, m: &mut MeterSpec, base: Option<&MeterSpec>, interval: u64) {
    let style = m.style;
    let (label, expr, colors) = (m.label.clone(), m.expr.clone(), m.colors.clone());
    section(ui, s::CLASSIC_METER_EDITOR_METER.t(), |ui| {
        row(ui, "meter.label", &mut m.label, label, |ui, v| text(ui, v, "", 200.0));
        opt_row_base(ui, "meter.group", base.and_then(|b| b.group.clone()), &mut m.group, String::new(), |ui, v| text(ui, v, s::METER_EDITOR_FOR_EXAMPLE_MEMORY.t(), 200.0));
        opt_row_base(ui, "meter.snug", base.and_then(|b| b.snug.clone()), &mut m.snug, false, |ui, v| {
            ui.checkbox(v, "");
        });
        opt_row_base(ui, "meter.caption", base.and_then(|b| b.caption.clone()), &mut m.caption, true, |ui, v| {
            ui.checkbox(v, "");
        });
        opt_row_base(ui, "meter.sideways", base.and_then(|b| b.sideways.clone()), &mut m.sideways, matches!(style, Style::Disks | Style::Nics), |ui, v| {
            ui.checkbox(v, "");
        });
        row(ui, "meter.style", &mut m.style, base.map_or(Style::History, |b| b.style), |ui, v| {
            let label = |s: Style| copy::STYLES.iter().find(|(n, _)| *n == format!("{s:?}").to_lowercase()).map_or("", |(_, l)| l.t());
            egui::ComboBox::from_id_salt("style").width(170.0).selected_text(label(*v)).show_ui(ui, |ui| {
                for s in [Style::History, Style::Bar, Style::Pie, Style::Bars, Style::Cores, Style::Engines, Style::Disks, Style::Nics] {
                    ui.selectable_value(v, s, label(s));
                }
            });
        });
        if matches!(style, Style::Disks | Style::Nics) {
            let id = if style == Style::Disks { "meter.names.disks" } else { "meter.names.nics" };
            row(ui, id, &mut m.names, Vec::new(), |ui, v| string_list(ui, "names", v, s::METER_LABEL.t()));
        }
        if !matches!(style, Style::Cores | Style::Engines | Style::Disks | Style::Nics) {
            let many = matches!(style, Style::Pie | Style::Bars);
            row(ui, "meter.expr", &mut m.expr, base.map_or(expr, |b| b.expr.clone()), |ui, v| {
                let mut list = v.as_ref().map(Exprs::list).unwrap_or_default();
                if many {
                    string_list(ui, "exprs", &mut list, s::METER_EXPR.t());
                } else {
                    list.resize(1, String::new());
                    text(ui, &mut list[0], s::METER_EXPR.t(), 320.0);
                }
                *v = match list.len() {
                    0 => None,
                    1 => Some(Exprs::One(list.remove(0))),
                    _ => Some(Exprs::Many(list)),
                };
            });
            if many {
                row(ui, "meter.names", &mut m.names, base.map_or(Vec::new(), |b| b.names.clone()), |ui, v| string_list(ui, "names", v, s::METER_LABEL.t()));
            }
        }
        if matches!(style, Style::Cores | Style::Pie | Style::Bars | Style::Disks | Style::Nics) {
            let id = match style {
                Style::Cores => "meter.colors.cores",
                Style::Disks => "meter.colors.disks",
                Style::Nics => "meter.colors.nics",
                _ => "meter.colors",
            };
            // A color per part the meter draws: two for threads, disks and adapters; one per slice or bar.
            let parts: Vec<String> = match style {
                Style::Cores => vec![s::METER_EDITOR_USER_TIME.t().into(), s::METER_KERNEL.t().into()],
                Style::Disks => vec![s::METER_EDITOR_WRITE.t().into(), s::METER_EDITOR_READ.t().into()],
                Style::Nics => vec![s::METER_EDITOR_SENT.t().into(), s::METER_EDITOR_RECEIVED.t().into()],
                _ => {
                    let exprs = m.expr.as_ref().map(Exprs::list).unwrap_or_default();
                    exprs.iter().enumerate().map(|(k, e)| m.names.get(k).filter(|n| !n.is_empty()).cloned().unwrap_or_else(|| e.clone())).collect()
                }
            };
            let shipped = base.map_or(colors, |b| b.colors.clone());
            row(ui, id, &mut m.colors, shipped, |ui, v| color_slots(ui, &parts, v));
        } else {
            opt_row_base(ui, "meter.color", base.and_then(|b| b.color.clone()), &mut m.color, "#4FC3F7".into(), color);
        }
        if !matches!(style, Style::Cores | Style::Engines) {
            row(ui, "meter.max", &mut m.max, base.and_then(|b| b.max.clone()), |ui, v| max_editor(ui, "max", v));
            row(ui, "meter.unit", &mut m.unit, base.map_or(String::new(), |b| b.unit.clone()), |ui, v| {
                choice(ui, "unit", v, copy::UNITS);
                text(ui, v, s::METER_EDITOR_OR_ANOTHER_SUFFIX.t(), 110.0);
            });
            let decimals = if m.unit == "%" { 0 } else { 1 };
            opt_row_base(ui, "meter.decimals", base.and_then(|b| b.decimals.clone()), &mut m.decimals, decimals, |ui, v| number(ui, v, 0..=4, ""));
        }
        opt_row_base(ui, "meter.interval_ms", base.and_then(|b| b.interval_ms.clone()), &mut m.interval_ms, interval, |ui, v| number(ui, v, 16..=60_000, " ms"));
        if style != Style::History {
            opt_row_base(ui, "meter.value", base.and_then(|b| b.value.clone()), &mut m.value, true, |ui, v| {
                ui.checkbox(v, "");
            });
        }
        opt_row_base(ui, "meter.tooltip", base.and_then(|b| b.tooltip.clone()), &mut m.tooltip, true, |ui, v| {
            ui.checkbox(v, "");
        });
        if matches!(style, Style::Cores | Style::Engines) {
            opt_row_base(ui, "meter.glow", base.and_then(|b| b.glow.clone()), &mut m.glow, "level".into(), |ui, v| {
                choice(ui, "glow", v, copy::GLOWS)
            });
        }
        if style == Style::Cores {
            opt_row_base(ui, "meter.kernel", base.and_then(|b| b.kernel.clone()), &mut m.kernel, "bottom".into(), |ui, v| {
                choice(ui, "kernel", v, copy::KERNELS)
            });
        }
        if matches!(style, Style::Cores | Style::Engines | Style::Bars | Style::Disks | Style::Nics) {
            row(ui, "meter.bar_width", &mut m.bar_width, base.and_then(|b| b.bar_width), |ui, v| {
                let mut on = v.is_some();
                if ui.checkbox(&mut on, "").changed() {
                    *v = on.then_some(5.0);
                }
                match v {
                    Some(w) => number(ui, w, 1.0..=20.0, ""),
                    None => {
                        ui.label(RichText::new("auto").color(DIM));
                    }
                }
            });
        }
        if style == Style::Engines {
            opt_row_base(ui, "meter.vendors", base.and_then(|b| b.vendors.clone()), &mut m.vendors, true, |ui, v| {
                ui.checkbox(v, "");
            });
            opt_row_base(ui, "meter.vendor_label", base.and_then(|b| b.vendor_label.clone()), &mut m.vendor_label, "short".into(), |ui, v| {
                choice(ui, "vendor_label", v, copy::VENDOR_LABELS)
            });
            opt_row_base(ui, "meter.hold_seconds", base.and_then(|b| b.hold_seconds.clone()), &mut m.hold_seconds, 15, |ui, v| number(ui, v, 0..=3600, " s"));
            opt_row_base(ui, "meter.engines_fall_off", base.and_then(|b| b.engines_fall_off.clone()), &mut m.engines_fall_off, false, |ui, v| {
                ui.checkbox(v, "");
            });
        }
        if matches!(style, Style::Disks | Style::Nics) {
            let id = if style == Style::Disks { "meter.hold_seconds.disks" } else { "meter.hold_seconds.nics" };
            opt_row_base(ui, id, base.and_then(|b| b.hold_seconds.clone()), &mut m.hold_seconds, 15, |ui, v| number(ui, v, 0..=3600, " s"));
        }
        if style == Style::Pie {
            opt_row_base(ui, "meter.per_gpu", base.and_then(|b| b.per_gpu.clone()), &mut m.per_gpu, false, |ui, v| {
                ui.checkbox(v, "");
            });
            opt_row_base(ui, "meter.label_inside", base.and_then(|b| b.label_inside.clone()), &mut m.label_inside, "never".into(), |ui, v| {
                choice(ui, "inside", v, copy::INSIDE)
            });
            opt_row_base(ui, "meter.slice_glow", base.and_then(|b| b.slice_glow.clone()), &mut m.slice_glow, String::new(), |ui, v| {
                ui.text_edit_singleline(v);
            });
            opt_row_base(ui, "meter.slice_glow_extend", base.and_then(|b| b.slice_glow_extend), &mut m.slice_glow_extend, 2.5, |ui, v| {
                ui.add(egui::Slider::new(v, 0.0..=8.0));
            });
            opt_row_base(ui, "meter.slice_glow_radius", base.and_then(|b| b.slice_glow_radius), &mut m.slice_glow_radius, 4.0, |ui, v| {
                ui.add(egui::Slider::new(v, 1.0..=24.0));
            });
            opt_row_base(ui, "meter.slice_glow_strength", base.and_then(|b| b.slice_glow_strength), &mut m.slice_glow_strength, 1.0, |ui, v| {
                ui.add(egui::Slider::new(v, 0.1..=1.0));
            });
            opt_row_base(ui, "meter.slice_glow_color", base.and_then(|b| b.slice_glow_color.clone()), &mut m.slice_glow_color, String::new(), |ui, v| {
                ui.text_edit_singleline(v);
            });
            opt_row_base(ui, "meter.slice_glow_pulse_ms", base.and_then(|b| b.slice_glow_pulse_ms), &mut m.slice_glow_pulse_ms, 0, |ui, v| {
                ui.add(egui::Slider::new(v, 0..=10_000));
            });
            opt_row_base(ui, "meter.pressure", base.and_then(|b| b.pressure.clone()), &mut m.pressure, 0.8, |ui, v| {
                ui.add(egui::Slider::new(v, 0.5..=0.99));
            });
        }
        if style == Style::History {
            opt_row_base(ui, "meter.time_axis", base.and_then(|b| b.time_axis.clone()), &mut m.time_axis, "log".into(), |ui, v| {
                choice(ui, "time", v, copy::TIME_AXES)
            });
            opt_row_base(ui, "meter.history_seconds", base.and_then(|b| b.history_seconds.clone()), &mut m.history_seconds, 300, |ui, v| number(ui, v, 10..=86_400, " s"));
        }
        row(ui, "meter.show_above", &mut m.show_above, base.and_then(|b| b.show_above.clone()), |ui, v| max_editor(ui, "show_above", v));
        row(ui, "meter.show_when", &mut m.show_when, base.and_then(|b| b.show_when.clone()), show_when_editor);
    });
}

/// `show_when`: off, or an expression with the level it shows at and the one it leaves under.
fn show_when_editor(ui: &mut egui::Ui, value: &mut Option<ShowWhen>) {
    let mut on = value.is_some();
    if ui.checkbox(&mut on, "").changed() {
        *value = on.then(|| ShowWhen { expr: "1 - mem_avail / ram_total".into(), at: 0.85, until: Some(0.8) });
    }
    if let Some(w) = value {
        text(ui, &mut w.expr, s::SHOW_WHEN_EDITOR_FOR_EXAMPLE_1_MEM.t(), 240.0);
        ui.label(s::SHOW_WHEN_EDITOR_SHOW_AT.t());
        ui.add(egui::DragValue::new(&mut w.at).speed(0.01));
        ui.label(s::SHOW_WHEN_EDITOR_HIDE_BELOW.t());
        let mut until = w.until.unwrap_or(w.at);
        if ui.add(egui::DragValue::new(&mut until).speed(0.01)).changed() {
            w.until = Some(until);
        }
    }
}

/// tint, grain and gaps, for the dark look (`[backdrop]`) or the light one (`[backdrop.light]`).
fn look_rows(ui: &mut egui::Ui, tint: &mut Option<String>, grain: &mut Option<f32>, gaps: &mut Option<String>, default_tint: &str) {
    // Each in its own table, which pointing at a title says.
    let light = default_tint == config::LIGHT_TINT;
    let (tint_id, grain_id, gaps_id) = if light { ("look.light.tint", "look.light.grain", "look.light.gaps") } else { ("look.tint", "look.grain", "look.gaps") };
    opt_row(ui, tint_id, tint, default_tint.into(), color);
    opt_row(ui, grain_id, grain, config::DEFAULT_GRAIN, |ui, v| {
        knob(ui, v, 0.2);
    });
    row(ui, gaps_id, gaps, None, |ui, v| {
        let mut on = v.is_some();
        if ui.checkbox(&mut on, "").changed() {
            *v = on.then(|| "#18FFFFFF".into());
        }
        if let Some(c) = v {
            color(ui, c);
        }
    });
}

fn backdrop(ui: &mut egui::Ui, c: &mut Config) {
    heading(ui, copy::LOOK.0.t(), copy::LOOK.1.t());
    switch(ui, s::LOOK_USE_A_CUSTOM_TASKBAR.t(), &mut c.backdrop, || Backdrop { tint: Some(config::DARK_TINT.into()), grain: Some(config::DEFAULT_GRAIN), gaps: None, light: None });
    section(ui, s::THEME.t(), |ui| {
        row(ui, "theme", &mut c.theme, "auto".into(), |ui, v| choice(ui, "theme", v, copy::THEMES));
    });
    let Some(b) = &mut c.backdrop else { return };
    section(ui, s::LOOK_DARK_MODE.t(), |ui| look_rows(ui, &mut b.tint, &mut b.grain, &mut b.gaps, config::DARK_TINT));
    let light = b.light.get_or_insert_with(Look::default);
    section(ui, s::LOOK_LIGHT_MODE.t(), |ui| look_rows(ui, &mut light.tint, &mut light.grain, &mut light.gaps, config::LIGHT_TINT));
    if *light == Look::default() {
        b.light = None;
    }
}

/// A favorite's own picture, round, left of its name in the list; or, for one that has none, the room for it, so that the names
/// stay in line. The file is one the daemon made (faces.rs), decoded as the window's own icon is; its texture is made once for
/// each picture and kept, in egui's memory, by whose it is.
fn face(ui: &mut egui::Ui, handle: &str) {
    type Textures = std::collections::HashMap<String, ((u64, Option<std::time::SystemTime>), egui::TextureHandle)>;
    let (size, id) = (egui::vec2(faces::SIZE, faces::SIZE), egui::Id::unique("the favorites' pictures"));
    let textured = faces::face(handle).and_then(|face| {
        let kept = ui.ctx().data_mut(|d| d.get_temp_mut_or_default::<Textures>(id).get(handle).filter(|(stamp, _)| *stamp == face.stamp).map(|(_, texture)| texture.clone()));
        kept.or_else(|| {
            let decoded = eframe::icon_data::from_png_bytes(&face.png).ok()?;
            let image = egui::ColorImage::from_rgba_unmultiplied([decoded.width as usize, decoded.height as usize], &decoded.rgba);
            let texture = ui.ctx().load_texture(format!("face {handle}"), image, egui::TextureOptions::LINEAR);
            ui.ctx().data_mut(|d| d.get_temp_mut_or_default::<Textures>(id).insert(handle.to_string(), (face.stamp, texture.clone())));
            Some(texture)
        })
    });
    match textured {
        Some(texture) => {
            ui.add(egui::Image::from_texture(&texture).fit_to_exact_size(size).corner_radius(faces::SIZE / 2.0));
        }
        None => {
            ui.allocate_exact_size(size, egui::Sense::hover());
        }
    }
}

fn twatch(ui: &mut egui::Ui, m: &mut model::Model) {
    ui.label(copy::TWATCH.1.t());
    missing_part(ui, pms::parts::TWATCH);
    ui.add_space(8.0);
    // Streamlink first: without it, there's no live video.
    let stuck = m.config.twatch.as_ref().is_some_and(|t| !t.favorites.is_empty() && t.pictures != "always");
    ui.strong("Streamlink");
    let job = m.streamlink_job.lock().unwrap().clone();
    let busy = matches!(job, model::WadJob::Getting(..));
    if stuck && !busy && pms::streamlink::exe().is_none() {
        ui.colored_label(egui::Color32::from_rgb(0xE0, 0xA0, 0x30), format!("{}. {}", copy::TWATCH_NO_STREAMLINK.0.t(), copy::TWATCH_NO_STREAMLINK.1.t()));
    }
    ui.label(s::TWATCH_STREAMLINK_NEEDED.with(&[("from", &pms::streamlink::URL)]));
    if let Some(version) = pms::streamlink::version() {
        ui.label(s::CLASSIC_STREAMLINK_INSTALLED.with(&[("version", &version), ("note", &*m.streamlink_note.lock().unwrap())]));
        ui.horizontal(|ui| {
            if ui.add_enabled(!busy, egui::Button::new(s::LIST_REMOVE.t())).clicked() {
                m.remove_streamlink();
            }
            if ui.add_enabled(!busy, egui::Button::new(s::TWATCH_GET_THE_NEWEST.t())).clicked() {
                m.get_streamlink();
            }
        });
    } else if ui.add_enabled(!busy, egui::Button::new(s::PIMPBOX_DOWNLOAD.t())).clicked() {
        m.get_streamlink();
    }
    match job {
        model::WadJob::Getting(done, total) => {
            ui.label(s::TWATCH_DOWNLOADING.with(&[("done", &(done >> 20)), ("total", &(total >> 20))]));
        }
        model::WadJob::Failed(e) => {
            ui.label(s::MODEL_DIDNT_WORK.with(&[("why", &e)]));
        }
        model::WadJob::Idle => {}
    }
    ui.add_space(8.0);
    let mut on = m.twatch_on();
    if ui.checkbox(&mut on, s::TWATCH_TWATCH_TV_ON_YOUR.t()).changed() {
        m.set_twatch_on(on);
    }
    ui.add_space(8.0);
    ui.strong(s::TWATCH_FAVORITES_2.t());
    ui.label(copy::TWATCH_FAVORITES.t());
    if m.favorites_text.is_some() {
        ui.label(copy::TWATCH_AS_TEXT.t());
        if let Some(text) = &mut m.favorites_text {
            ui.add(egui::TextEdit::multiline(text).desired_rows(8));
        }
        ui.horizontal(|ui| {
            if ui.button(s::FAVORITES_SAVE.t()).clicked() {
                m.save_favorites_text();
            }
            if ui.button(s::VIEW_CANCEL.t()).clicked() {
                m.cancel_favorites_text();
            }
        });
    }
    let as_text = m.favorites_text.is_some();
    let t = m.twatch();
    let mut swap = None;
    let count = if as_text { 0 } else { t.favorites.len() };
    let pictured = t.faces;
    for (i, favorite) in t.favorites.iter().enumerate().take(count) {
        ui.horizontal(|ui| {
            if ui.add_enabled(i > 0, egui::Button::new(s::CLASSIC_TWATCH_UP.t())).clicked() {
                swap = Some((i, i - 1));
            }
            if ui.add_enabled(i + 1 < count, egui::Button::new(s::CLASSIC_TWATCH_DOWN.t())).clicked() {
                swap = Some((i, i + 1));
            }
            ui.label(format!("{}.", i + 1));
            if pictured {
                face(ui, favorite);
            }
            ui.label(favorite.as_str());
        });
    }
    if let Some((a, b)) = swap {
        m.swap_favorites(a, b);
    }
    if !as_text {
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut m.new_favorite).hint_text(s::FAVORITES_A_CHANNELS_NAME_OR.t()));
            if ui.button(s::LIST_ADD.t()).clicked() {
                m.add_favorite();
            }
            if ui.button(s::FAVORITES_EDIT_AS_TEXT.t()).clicked() {
                m.favorites_as_text();
            }
        });
    }
    if !m.favorites_note.is_empty() {
        ui.label(m.favorites_note.as_str());
    }
    let t = m.twatch();
    ui.add_space(8.0);
    ui.strong(s::TWATCH_HOW_IT_PLAYS.t());
    ui.horizontal(|ui| {
        ui.label(copy::setting("twatch.volume").0).on_hover_text(copy::setting("twatch.volume").1);
        ui.add(egui::DragValue::new(&mut t.volume).range(0..=100).suffix("%"));
    });
    ui.horizontal(|ui| {
        ui.label(copy::setting("twatch.higher_favorite").0);
        egui::ComboBox::from_id_salt("twatch-higher").selected_text(copy::TWATCH_HIGHER.iter().find(|(v, _)| *v == t.higher_favorite).map_or("", |(_, l)| l.t())).show_ui(ui, |ui| {
            for (value, label) in copy::TWATCH_HIGHER {
                ui.selectable_value(&mut t.higher_favorite, value.to_string(), label.t());
            }
        });
    });
    ui.horizontal(|ui| {
        ui.label(copy::setting("twatch.check_seconds").0);
        egui::ComboBox::from_id_salt("twatch-check").selected_text(copy::TWATCH_CHECKS.iter().find(|(v, _)| v.parse() == Ok(t.check_seconds)).map_or("", |(_, l)| l.t())).show_ui(ui, |ui| {
            for (value, label) in copy::TWATCH_CHECKS {
                ui.selectable_value(&mut t.check_seconds, value.parse().unwrap_or(pms::twatch::live::USUAL_CHECK), label.t());
            }
        });
    });
    ui.horizontal(|ui| {
        ui.label(copy::setting("twatch.check_extra_seconds").0).on_hover_text(copy::setting("twatch.check_extra_seconds").1);
        egui::ComboBox::from_id_salt("twatch-check-extra").selected_text(copy::TWATCH_CHECK_EXTRAS.iter().find(|(v, _)| v.parse() == Ok(t.check_extra_seconds)).map_or("", |(_, l)| l.t())).show_ui(ui, |ui| {
            for (value, label) in copy::TWATCH_CHECK_EXTRAS {
                ui.selectable_value(&mut t.check_extra_seconds, value.parse().unwrap_or(pms::twatch::live::USUAL_CHECK_EXTRA), label.t());
            }
        });
    });
    ui.checkbox(&mut t.notify_live, copy::setting("twatch.notify_live").0);
    ui.checkbox(&mut t.faces, copy::setting("twatch.faces").0).on_hover_text(copy::setting("twatch.faces").1);
    ui.horizontal(|ui| {
        ui.label(s::TWATCH_TOP_QUALITY.t());
        egui::ComboBox::from_id_salt("twatch-quality").selected_text(t.top_quality.clone()).show_ui(ui, |ui| {
            for (value, label) in copy::TWATCH_QUALITIES {
                ui.selectable_value(&mut t.top_quality, value.to_string(), label.t());
            }
        });
    });
    ui.horizontal(|ui| {
        let (name, help) = copy::setting("twatch.frame_rate");
        ui.label(name).on_hover_text(help);
        let shown = copy::TWATCH_FRAME_RATES.iter().find(|(v, _)| v.parse() == Ok(t.frame_rate)).map_or("", |(_, l)| l.t());
        egui::ComboBox::from_id_salt("twatch-frame-rate").selected_text(shown).show_ui(ui, |ui| {
            for (value, label) in copy::TWATCH_FRAME_RATES {
                ui.selectable_value(&mut t.frame_rate, value.parse().unwrap_or(0), label.t());
            }
        });
    });
    ui.horizontal(|ui| {
        let (name, help) = copy::setting("twatch.twaterama_quality");
        ui.label(name).on_hover_text(help);
        egui::ComboBox::from_id_salt("twatch-twaterama-quality").selected_text(t.twaterama_quality.clone()).show_ui(ui, |ui| {
            for (value, label) in copy::TWATCH_TWATERAMA_QUALITIES {
                ui.selectable_value(&mut t.twaterama_quality, value.to_string(), label.t());
            }
        });
    });
    ui.horizontal(|ui| {
        let (name, help) = copy::setting("twatch.twaterama_view");
        ui.label(name).on_hover_text(help);
        let shown = copy::TWATCH_TWATERAMA_VIEWS.iter().find(|(v, _)| *v == t.twaterama_view).map_or("", |(_, l)| l.t());
        egui::ComboBox::from_id_salt("twatch-twaterama-view").selected_text(shown).show_ui(ui, |ui| {
            for (value, label) in copy::TWATCH_TWATERAMA_VIEWS {
                ui.selectable_value(&mut t.twaterama_view, value.to_string(), label.t());
            }
        });
    });
    let (name, help) = copy::setting("twatch.twaterama_favorites");
    ui.checkbox(&mut t.twaterama_favorites, name).on_hover_text(help);
    ui.horizontal(|ui| {
        let (name, help) = copy::setting("twatch.twaterama_most");
        ui.label(name).on_hover_text(help);
        ui.add(egui::DragValue::new(&mut t.twaterama_most).range(1..=pms::twatch::MOST_IN_TWATERAMA as u32));
    });
    ui.horizontal(|ui| {
        let (name, help) = copy::setting("twatch.twaterama_key");
        ui.label(name).on_hover_text(help);
        ui.add(egui::TextEdit::singleline(&mut t.twaterama_key).hint_text("Ctrl+Alt+T").desired_width(160.0));
    });
    ui.horizontal(|ui| {
        ui.label(copy::setting("twatch.media_controls").0).on_hover_text(copy::setting("twatch.media_controls").1);
        egui::ComboBox::from_id_salt("twatch-media").selected_text(copy::TWATCH_MEDIA_CONTROLS.iter().find(|(v, _)| *v == t.media_controls).map_or("", |(_, l)| l.t())).show_ui(ui, |ui| {
            for (value, label) in copy::TWATCH_MEDIA_CONTROLS {
                ui.selectable_value(&mut t.media_controls, value.to_string(), label.t());
            }
        });
    });
    let (name, help) = copy::setting("twatch.more_sets_on");
    ui.checkbox(&mut t.more_sets_on, name).on_hover_text(help);
    ui.horizontal(|ui| {
        ui.label(copy::setting("twatch.more_sets").0);
        ui.add(egui::Slider::new(&mut t.more_sets, 0..=pms::twatch::MOST_MORE_SETS));
    });
    ui.add_space(8.0);
    ui.small(copy::TWATCH_NETWORK.t());
    ui.small(copy::TWATCH_POWER.t());
    ui.small(copy::ORDER_HINT.t());
    ui.small(copy::TWATCH_NOTICE.t());
}

/// The proxy, and every way PimpMyShell uses the network, each with its switch.
fn network(ui: &mut egui::Ui, m: &mut model::Model) {
    use pms::net::Use;
    ui.label(copy::NETWORK.1.t());
    ui.add_space(8.0);
    if let Some(e) = pms::config::network_trouble(&m.path) {
        ui.colored_label(egui::Color32::LIGHT_RED, s::CLASSIC_NETWORK_UNREAD.with(&[("more", &copy::NETWORK_UNREAD.t())]));
        ui.label(RichText::new(pms::problem::Problem::of(&pms::config::network_path(&m.path), &e).words()).monospace());
        if ui.button(s::GENERAL_SHOW_IN_FILE_EXPLORER.t()).clicked() {
            m.show_network();
        }
        ui.add_space(8.0);
    }
    ui.strong(copy::PROXY.0.t());
    ui.label(copy::PROXY.1.t());
    let applied = m.config.network.as_ref().map(|n| n.proxy.clone()).filter(|p| p != pms::config::NETWORK_UNREAD).unwrap_or_default();
    let typed = m.proxy_text.trim().to_string();
    let wrong = (!typed.is_empty()).then(|| pms::net::check(&typed).err()).flatten();
    ui.horizontal(|ui| {
        ui.add(egui::TextEdit::singleline(&mut m.proxy_text).hint_text("socks5h://127.0.0.1:9050").desired_width(260.0));
        if ui.add_enabled(typed != applied && wrong.is_none(), egui::Button::new(if typed.is_empty() { s::LIST_REMOVE.t() } else { s::NETWORK_APPLY.t() })).clicked() {
            m.apply_proxy();
        }
        if ui.add_enabled(!applied.is_empty() && typed == applied, egui::Button::new(s::NETWORK_TEST.t())).clicked() {
            m.test_proxy();
        }
    });
    if let Some(wrong) = wrong {
        ui.colored_label(egui::Color32::from_rgb(0xE0, 0x60, 0x60), wrong);
    }
    if !applied.is_empty() && !m.uses_proxy() {
        ui.colored_label(egui::Color32::from_rgb(0xE0, 0xB0, 0x40), format!("{}. {}", copy::PROXY_UNUSED.0.t(), copy::PROXY_UNUSED.1.t()));
    }
    ui.small(copy::PROXY_LIMITS.t());
    let said = m.proxy_note.lock().unwrap().clone();
    if !said.is_empty() {
        ui.label(said);
    }
    ui.checkbox(&mut m.network().isolate, copy::PROXY_ISOLATE.0.t()).on_hover_text(copy::PROXY_ISOLATE.1.t());
    ui.add_space(8.0);
    let all_on = m.network().sends_everything();
    ui.horizontal(|ui| {
        ui.strong(s::NETWORK_WHAT_PIMPMYSHELL_USES_THE.t());
        if ui.button(if all_on { s::NETWORK_TURN_OFF_ALL.t() } else { s::NETWORK_TURN_ON_ALL.t() }).clicked() {
            m.all_through_proxy(!all_on);
        }
    });
    let notes = m.use_notes.lock().unwrap().clone();
    let mut last_who = None;
    for (at, (what, title, who, words)) in pms::net::USES.iter().enumerate() {
        let (title, words) = (title.t(), words.t());
        if Some(*who) != last_who {
            ui.add_space(4.0);
            ui.label(egui::RichText::new(who.t()).italics());
            last_who = Some(*who);
        }
        ui.horizontal(|ui| {
            let n = m.network();
            let on = match what {
                Use::Live => &mut n.live_checks,
                Use::Streams | Use::Video => &mut n.streams,
                Use::Updates => &mut n.updates,
                Use::Downloads => &mut n.downloads,
                Use::Iss => &mut n.iss,
                Use::Weather => &mut n.weather,
                Use::Clouds => &mut n.clouds,
            };
            ui.checkbox(on, s::CLASSIC_USE_PROXY.with(&[("title", &title)])).on_hover_text(words);
            if ui.add_enabled(notes[at] != s::MODEL_TRYING.t(), egui::Button::new(s::NETWORK_TEST.t())).clicked() {
                m.try_use(at);
            }
        });
        ui.small(words);
        ui.indent(("done-by", at), |ui| {
            for (program, does, agent) in copy::programs(*what) {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(*program).monospace().size(12.0));
                    ui.small(does.t());
                });
                // What it says it is to the servers it asks.
                ui.indent((program, does.t()), |ui| ui.small(copy::agent(*agent)));
            }
            // The SOCKS login it goes as now, in full, or why it has none.
            let n = m.config.network.clone().unwrap_or_default();
            ui.horizontal_wrapped(|ui| {
                ui.small(s::NET_LOGIN.t());
                match pms::net::login(&n, *what) {
                    pms::net::Login::As { user, password } => {
                        ui.small(s::NET_LOGIN_USER.t());
                        ui.label(RichText::new(user).monospace().size(12.0));
                        ui.small(s::NET_LOGIN_PASSWORD.t());
                        ui.label(RichText::new(password).monospace().size(12.0));
                        if n.isolate && !pms::daemon::running() {
                            ui.small(s::NET_LOGIN_OWN.t());
                        }
                        // Each stream's own, as the daemon has them now.
                        if n.isolate && *what == pms::net::Use::Streams {
                            ui.small(s::NET_LOGIN_STREAMS.t());
                            let streams = pms::net::stream_logins(&n);
                            if streams.is_empty() && pms::daemon::running() {
                                ui.small(s::NET_LOGIN_NO_STREAMS.t());
                            }
                            for (tv, user, password) in streams {
                                ui.small(s::NET_LOGIN_STREAM.with(&[("n", &tv)]));
                                ui.small(s::NET_LOGIN_USER.t());
                                ui.label(RichText::new(user).monospace().size(12.0));
                                ui.small(s::NET_LOGIN_PASSWORD.t());
                                ui.label(RichText::new(password).monospace().size(12.0));
                            }
                        }
                    }
                    pms::net::Login::Direct => {
                        ui.small(s::NET_LOGIN_DIRECT.t());
                    }
                    pms::net::Login::Nowhere => {
                        ui.small(s::NET_LOGIN_NOWHERE.t());
                    }
                    pms::net::Login::Without => {
                        ui.small(s::NET_LOGIN_WITHOUT.t());
                    }
                }
            });
        });
        if !notes[at].is_empty() {
            ui.label(notes[at].as_str());
        }
    }
    ui.add_space(8.0);
    ui.small(copy::PROXY_STRICT.t());
    // What never leaves the house, which no proxy could carry.
    ui.add_space(4.0);
    ui.label(pms::net::HOUSE.0.t());
    ui.small(pms::net::HOUSE.1.t());
    ui.indent("done-by-house", |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("pmsd.exe").monospace().size(12.0));
            ui.small(s::NET_HOUSE_ASKS.t());
        });
    });
    ui.small(copy::NETWORK_ELSE.t());
}

fn tv(ui: &mut egui::Ui, m: &mut model::Model) {
    ui.label(copy::TV.1.t());
    ui.add_space(8.0);
    let sets = m.tvs().len();
    ui.horizontal(|ui| {
        ui.strong(s::CLASSIC_TVS.with(&[("sets", &sets)]));
        if ui.button(s::TV_ADD_A_TV.t()).clicked() {
            m.add_tv();
        }
        if ui.add_enabled(sets > 0, egui::Button::new(s::TV_REMOVE_ONE.t())).clicked() {
            m.remove_tv();
        }
    });
    if sets == 1 && pms::tv::console_running() {
        ui.label(s::CLASSIC_TV_REMOVING_YOUR_LAST_TV.t());
    }
    ui.horizontal(|ui| {
        ui.checkbox(&mut m.config.cable_guy, copy::setting("cable_guy").0).on_hover_text(copy::setting("cable_guy").1);
        if ui.add_enabled(m.config.cable_guy && m.daemon_running && sets > 0, egui::Button::new(s::CABLE_GUY_TRY.t())).clicked() {
            m.try_cable_guy();
        }
        ui.small(&m.cable_guy_note.lock().unwrap().0);
    });
    ui.horizontal(|ui| {
        ui.checkbox(&mut m.config.captain_midnight, copy::setting("captain_midnight").0).on_hover_text(copy::setting("captain_midnight").1);
        if ui.add_enabled(m.config.captain_midnight && m.daemon_running && sets > 0, egui::Button::new(s::CABLE_GUY_TRY.t())).clicked() {
            m.try_captain_midnight();
        }
        ui.small(&m.captain_midnight_note.lock().unwrap().0);
    });
    ui.horizontal(|ui| {
        ui.checkbox(&mut m.config.crab_gets_out, copy::setting("crab_gets_out").0).on_hover_text(copy::setting("crab_gets_out").1);
        if ui.add_enabled(m.config.crab_gets_out && m.daemon_running && sets > 0, egui::Button::new(s::CRAB_GETS_OUT_TRY.t())).clicked() {
            m.try_crab();
        }
        ui.small(&m.crab_note.lock().unwrap().0);
    });
    ui.checkbox(&mut m.config.ph1_listens, copy::setting("ph1_listens").0).on_hover_text(copy::setting("ph1_listens").1);
    // What's been bought on channel 99 that's no setting of its own: there's nothing to say of what hasn't.
    for name in m.config.shop.clone().unwrap_or_default().bought {
        let id = format!("shop.bought.{name}");
        let (title, help) = copy::setting(&id);
        let mut there = true;
        if ui.checkbox(&mut there, title).on_hover_text(help).changed() {
            m.send_back(&name);
        }
    }
    ui.checkbox(&mut m.config.tv_intro, copy::setting("tv_intro").0).on_hover_text(copy::setting("tv_intro").1);
    if m.config.tv_intro {
        let named = |c: u32| copy::TV_CHANNELS.iter().find(|(v, _)| v.parse() == Ok(c)).map_or(String::new(), |(_, l)| l.t().to_string());
        for (id, salt, channel) in [("tv_intro_from", "surf-from", &mut m.config.tv_intro_from), ("tv_intro_to", "surf-to", &mut m.config.tv_intro_to)] {
            ui.horizontal(|ui| {
                ui.label(copy::setting(id).0).on_hover_text(copy::setting(id).1);
                egui::ComboBox::from_id_salt(salt).selected_text(named(*channel)).show_ui(ui, |ui| {
                    for (value, label) in copy::TV_CHANNELS {
                        ui.selectable_value(channel, value.parse().unwrap_or(0), label.t());
                    }
                });
            });
        }
    }
    // The Media Pimper's signal, which its View menu changes too.
    ui.add_space(8.0);
    ui.strong(s::TV_MEDIA_PIMPER.t());
    ui.horizontal(|ui| {
        ui.label(copy::setting("pimper_signal").0).on_hover_text(copy::setting("pimper_signal").1);
        choice(ui, "pimper_signal", &mut m.config.pimper_signal, &copy::PIMPER_SIGNALS);
    });
    // Smart-o-Matic: what it does, and its knobs.
    ui.add_space(8.0);
    ui.strong(s::TV_SMART_O_MATIC.t());
    ui.label(s::TV_SMART_O_MATIC_TITLE.t());
    ui.small(s::TV_SMART_O_MATIC_HELP.t());
    let smart = m.smart_o_matic();
    ui.checkbox(&mut smart.wait_for_the_end, copy::setting("smart_o_matic.wait_for_the_end").0).on_hover_text(copy::setting("smart_o_matic.wait_for_the_end").1);
    ui.horizontal(|ui| {
        ui.label(copy::setting("smart_o_matic.extra_percent").0).on_hover_text(copy::setting("smart_o_matic.extra_percent").1);
        ui.add(egui::DragValue::new(&mut smart.extra_percent).range(pms::config::SMART_EXTRA_PERCENT.0..=pms::config::SMART_EXTRA_PERCENT.1).suffix("%"));
    });
    ui.label(copy::setting("smart_o_matic.seconds").0).on_hover_text(copy::setting("smart_o_matic.seconds").1);
    ui.indent("smart-seconds", |ui| {
        for channel in pms::tv::CHANNELS {
            let id = format!("smart_o_matic.seconds.{channel}");
            let mut stay = m.config.smart_o_matic().seconds_on(channel);
            ui.horizontal(|ui| {
                ui.label(copy::setting(&id).0);
                if ui.add(egui::DragValue::new(&mut stay).range(pms::config::SMART_SECONDS.0..=pms::config::SMART_SECONDS.1).suffix(" s")).changed() {
                    m.set_stay(channel, stay);
                }
            });
        }
    });
    ui.add_space(8.0);
    ui.small(copy::TV_HELP.t());
    ui.small(copy::ORDER_HINT.t());
}

/// P&D's Jetsung Wang, and his jacket: what it reflects, and NOVIDEO's window, from the daemon.
fn novideo(ui: &mut egui::Ui, m: &mut model::Model) {
    ui.add_space(8.0);
    ui.strong(s::TV_NOVIDEO.t());
    ui.label(m.novideo_status());
    ui.small(s::TV_NOVIDEO_HELP.t());
    if ui.add_enabled(m.daemon_running, egui::Button::new(s::TV_NOVIDEO_OPEN.t())).clicked() {
        m.open_novideo();
    }
    if !m.novideo_note.is_empty() {
        ui.colored_label(egui::Color32::RED, &m.novideo_note);
    }
}

/// Channel 5's weather: where it's for, finding a place by its name, its units, and whose data it is.
fn thc(ui: &mut egui::Ui, m: &mut model::Model) {
    ui.add_space(8.0);
    ui.strong(copy::TV_THC.t());
    ui.horizontal_wrapped(|ui| {
        ui.label(s::THC_PLACE.t());
        let (said, set) = match &m.place {
            Ok(Some(p)) => (copy::place_chosen(p), true),
            Ok(None) => (s::THC_PLACE_NONE.t().to_string(), false),
            Err(e) => (s::THC_PLACE_TROUBLE.with(&[("why", e)]), true),
        };
        ui.small(said);
        if ui.add_enabled(set, egui::Button::new(s::THC_CLEAR.t())).clicked() {
            m.clear_place();
        }
    });
    let job = m.place_search.lock().unwrap().clone();
    let searching = matches!(job, model::PlaceSearch::Searching);
    ui.horizontal(|ui| {
        ui.label(s::THC_SEARCH.t()).on_hover_text(s::THC_SEARCH_HELP.t());
        ui.add(egui::TextEdit::singleline(&mut m.place_text).hint_text(s::THC_SEARCH_HINT.t()).desired_width(220.0));
        let typed = m.place_text.trim().chars().count();
        let can = !searching && (pms::weather::SEARCH_LENGTH.0..=pms::weather::SEARCH_LENGTH.1).contains(&typed);
        if ui.add_enabled(can, egui::Button::new(s::THC_SEARCH_BUTTON.t())).clicked() {
            m.search_place();
        }
    });
    ui.small(s::THC_SEARCH_HELP.t());
    match job {
        model::PlaceSearch::Idle => {}
        model::PlaceSearch::Searching => {
            ui.label(s::THC_SEARCHING.t());
        }
        model::PlaceSearch::Failed(e) => {
            ui.colored_label(egui::Color32::from_rgb(0xE0, 0x60, 0x60), s::THC_SEARCH_FAILED.with(&[("why", &e)]));
        }
        model::PlaceSearch::Found(found) if found.is_empty() => {
            ui.label(s::THC_FOUND_NONE.t());
        }
        model::PlaceSearch::Found(found) => {
            for (at, f) in found.iter().enumerate() {
                ui.horizontal(|ui| {
                    if ui.button(s::THC_USE.t()).clicked() {
                        m.choose_place(at);
                    }
                    ui.label(&f.name);
                    ui.small(copy::place_found(f));
                });
            }
        }
    }
    ui.horizontal(|ui| {
        ui.label(copy::setting("thc_units").0).on_hover_text(copy::setting("thc_units").1);
        choice(ui, "thc_units", &mut m.config.thc_units, &copy::THC_UNITS);
    });
    // Whose data it is, as Open-Meteo's licence asks: its credit, linked to it, and the licence's own link.
    ui.horizontal_wrapped(|ui| {
        ui.hyperlink_to(copy::THC_CREDIT.0.t(), copy::THC_CREDIT.1);
        ui.hyperlink_to(copy::CC_BY.0, copy::CC_BY.1);
    });
    ui.small(s::THC_ATTRIBUTION.t());
}

/// Channel 37: whether it goes online, its bumps, and a notification when the station flushes. On the TV page, and on a page of
/// its own.
fn number_one(ui: &mut egui::Ui, m: &mut model::Model) {
    ui.add_space(8.0);
    ui.strong(copy::TV_NUMBER_ONE.t());
    let iss = m.iss();
    ui.checkbox(&mut iss.online, copy::setting("iss.online").0).on_hover_text(copy::setting("iss.online").1);
    if iss.online {
        ui.horizontal(|ui| {
            ui.label(copy::setting("iss.bumps").0).on_hover_text(copy::setting("iss.bumps").1);
            choice(ui, "iss.bumps", &mut iss.bumps, &copy::ISS_BUMPS);
        });
        ui.checkbox(&mut iss.notify_flush, copy::setting("iss.notify_flush").0).on_hover_text(copy::setting("iss.notify_flush").1);
        ui.checkbox(&mut iss.notify_went, copy::setting("iss.notify_went").0).on_hover_text(copy::setting("iss.notify_went").1);
        ui.checkbox(&mut iss.notify_pass, copy::setting("iss.notify_pass").0).on_hover_text(copy::setting("iss.notify_pass").1);
        ui.checkbox(&mut iss.always_live, copy::setting("iss.always_live").0).on_hover_text(copy::setting("iss.always_live").1);
        iss.bought.retain(|name| {
            let id = format!("iss.bought.{name}");
            let (title, help) = copy::setting(&id);
            let mut there = true;
            ui.checkbox(&mut there, title).on_hover_text(help);
            there
        });
    }
}

/// The console on channel 304: which game is in it, more to get, and whether a TV tuning in switches it on.
/// When PimpMyShell gets out of the way: for a game, for the frame rate, on battery, and Twatch TV's pictures instead of video.
/// Using protection: a switch for each helper's sandbox.
fn sandbox(ui: &mut egui::Ui, m: &mut model::Model) {
    use pms::sandbox::Helper;
    ui.label(s::SANDBOX_ABOUT.t());
    ui.add_space(8.0);
    for helper in Helper::ALL {
        let id = format!("sandbox.{}", helper.key());
        // Changed is being other than it ships, which is on: ↺ shows for one that's been let out, and puts it back in. Only a
        // change is written down, so that looking at the page doesn't put a `[sandbox]` in the settings.
        let (on, usual) = m.sandbox(helper);
        let mut value = on;
        row(ui, &id, &mut value, usual, |ui, v| {
            ui.checkbox(v, "");
        });
        if value != on {
            m.set_sandbox(helper, value);
        }
        if value && let Some(why) = pms::sandbox::trouble(helper) {
            ui.colored_label(Color32::LIGHT_RED, s::SANDBOX_TROUBLE.with(&[("why", &why)]));
        }
    }
    ui.add_space(8.0);
    ui.small(s::SANDBOX_ALWAYS.t());
    ui.small(s::SANDBOX_CANT.t());
}

fn power(ui: &mut egui::Ui, m: &mut model::Model) {
    heading(ui, copy::POWER.0.t(), copy::POWER.1.t());
    let c = &mut m.config;
    section(ui, s::POWER_WHEN_NOBODY_CAN_SEE.t(), |ui| {
        row(ui, "rest_when_covered", &mut c.rest_when_covered, true, |ui, v| {
            ui.checkbox(v, "");
        });
    });
    section(ui, s::POWER_WHILE_YOU_PLAY.t(), |ui| {
        row(ui, "rest_for_games", &mut c.rest_for_games, true, |ui, v| {
            ui.checkbox(v, "");
        });
    });
    section(ui, s::POWER_ANIMATIONS.t(), |ui| {
        row(ui, "max_fps", &mut c.max_fps, None, |ui, v| {
            let mut on = v.is_some();
            if ui.checkbox(&mut on, "").changed() {
                *v = on.then_some(30);
            }
            match v {
                Some(f) => number(ui, f, 0..=240, " fps"),
                None => {
                    ui.label(RichText::new("auto").color(DIM));
                }
            }
        });
        opt_row(ui, "battery_fps", &mut c.battery_fps, 30, |ui, v| number(ui, v, 0..=240, " fps"));
    });
    // Twatch TV's, read without making it a section of the settings: that's only for changing one.
    let d = pms::config::Twatch::default();
    let mut t = c.twatch.clone().unwrap_or_default();
    let was = (t.pictures.clone(), t.metered_pictures);
    section(ui, s::TWATCH.t(), |ui| {
        row(ui, "twatch.pictures", &mut t.pictures, d.pictures.clone(), |ui, v| choice(ui, "twatch-pictures", v, &copy::TWATCH_PICTURES));
        row(ui, "twatch.metered_pictures", &mut t.metered_pictures, d.metered_pictures, |ui, v| {
            ui.checkbox(v, "");
        });
    });
    if (t.pictures.clone(), t.metered_pictures) != was {
        let mine = m.twatch();
        (mine.pictures, mine.metered_pictures) = (t.pictures, t.metered_pictures);
    }
    // Efficiency mode: read without making it a section of the settings, as above, and written only when it's changed.
    let d = pms::config::Efficiency::default();
    let mut e = m.config.efficiency.clone().unwrap_or_default();
    let was = e.clone();
    section(ui, s::POWER_EFFICIENCY.t(), |ui| {
        for (id, on, usual) in [("efficiency.daemon", &mut e.daemon, d.daemon), ("efficiency.twatch", &mut e.twatch, d.twatch), ("efficiency.helpers", &mut e.helpers, d.helpers)] {
            row(ui, id, on, usual, |ui, v| {
                ui.checkbox(v, "");
            });
        }
        row(ui, "efficiency.pimpbox", &mut e.pimpbox, d.pimpbox.clone(), |ui, v| choice(ui, "efficiency-pimpbox", v, &copy::EFFICIENCY_PIMPBOX));
    });
    if e != was {
        *m.efficiency() = e;
    }
    ui.add_space(6.0);
    ui.small(s::POWER_EFFICIENCY_NOTE.t());
    ui.small(copy::POWER_BY_ITSELF.t());
}

/// A program of PimpMyShell's that isn't beside this one (pms::parts), said at the top of the page of what needs it.
fn missing_part(ui: &mut egui::Ui, file: &'static str) {
    if !pms::parts::here(file) {
        ui.add_space(6.0);
        ui.label(RichText::new(s::MISSING_PART_IS_MISSING.with(&[("file", &file)])).strong().color(Color32::LIGHT_RED));
        ui.label(copy::part_missing(file));
    }
}

fn pimpbox(ui: &mut egui::Ui, m: &mut model::Model, ask_clear: &mut bool) {
    use pms::wads::Wad;
    ui.label(copy::PIMPBOX.1.t());
    missing_part(ui, pms::parts::PIMPBOX);
    missing_part(ui, pms::parts::POOM);
    let rock = pms::rock::installed();
    if rock {
        missing_part(ui, pms::parts::ROCK);
    }
    // ROCK drawing in software, where the card's OpenGL fell over: at the top, in a warning's yellow, since when and till when (why,
    // in the console's English, under the pointer), and the way to have it try the card again at its next start.
    if let Some(f) = m.rock_software.clone() {
        ui.add_space(6.0);
        ui.label(RichText::new(s::ROCK_SOFTWARE_TITLE.t()).strong().color(AMBER));
        let said = ui.label(copy::rock_software(&f));
        if !f.why.is_empty() {
            said.on_hover_text(f.why.as_str());
        }
        if ui.button(s::ROCK_TRY_CARD.t()).clicked() {
            m.try_rock_card();
        }
    }
    ui.add_space(8.0);
    let wads = pms::wads::list();
    let chosen = pms::cartridges::chosen();
    let playing = match &chosen {
        Some(pms::cartridges::Cartridge::Poom(iwad)) => iwad.file_name().map(|n| n.to_string_lossy().into_owned()),
        _ => None,
    };
    let rock_job = m.rock_job.lock().unwrap().clone();
    let rock_busy = m.removing_rock() || matches!(rock_job, model::WadJob::Getting(..));
    ui.strong(s::PIMPBOX_WHICH_GAME_PLAYS.t());
    if wads.is_empty() && !rock {
        ui.label(s::PIMPBOX_NO_GAMES_YET_GET.t());
    }
    for file in &wads {
        ui.horizontal(|ui| {
            let is_on = playing.as_deref() == Some(file.as_str());
            if ui.radio(is_on, pms::wads::title(file)).clicked() {
                m.choose_wad(file);
            }
            if ui.small_button(s::LIST_REMOVE.t()).clicked() {
                m.remove_wad(file);
            }
        });
    }
    if rock {
        ui.horizontal(|ui| {
            if ui.radio(chosen == Some(pms::cartridges::Cartridge::Rock), "ROCK").clicked() {
                m.choose_rock();
            }
            if ui.add_enabled(!rock_busy, egui::Button::new(s::LIST_REMOVE.t()).small()).clicked() {
                m.remove_rock();
            }
        });
        ui.small(s::PIMPBOX_ROCK_CREDITS.t());
    }
    ui.add_space(8.0);
    ui.strong(s::PIMPBOX_GET_MORE_GAMES.t());
    let job = m.wad_job.lock().unwrap().clone();
    let busy = matches!(job, model::WadJob::Getting(..));
    for (file, wad, title, help, label) in [
        ("freedoom1.wad", Wad::Freedoom, "Freedoom", s::CLASSIC_FREEDOOM.with(&[("from", &pms::wads::url(Wad::Freedoom))]), s::PIMPBOX_DOWNLOAD.t()),
        ("doom1.wad", Wad::Shareware, s::PIMPBOX_DOOM_SHAREWARE_EPISODE.t(), s::CLASSIC_SHAREWARE.with(&[("from", &pms::wads::url(Wad::Shareware))]), s::PIMPBOX_DOWNLOAD.t()),
    ] {
        if wads.iter().any(|w| w.eq_ignore_ascii_case(file)) {
            continue;
        }
        ui.label(format!("{title}: {help}"));
        if ui.add_enabled(!busy, egui::Button::new(label)).clicked() {
            m.get_wad(wad);
        }
        ui.add_space(6.0);
    }
    ui.label(s::CLASSIC_PIMPBOX_A_GAME_OF_YOUR.t());
    if ui.button(s::PIMPBOX_OPEN_FOLDER.t()).clicked() {
        m.show_wads();
    }
    // ROCK's data, until it's here: its licence first.
    if !rock {
        ui.add_space(6.0);
        ui.label(format!("ROCK: {}\n{}", s::PIMPBOX_ROCK_GET.t(), s::DOWNLOAD_CARD_FROM.with(&[("from", &pms::rock::url())])));
        ui.small(s::PIMPBOX_ROCK_CREDITS.t());
        ui.horizontal(|ui| {
            if ui.add_enabled(!rock_busy, egui::Button::new(s::PIMPBOX_DOWNLOAD.t())).clicked() {
                m.get_rock();
            }
            if pms::rock::any_here() && ui.add_enabled(!rock_busy, egui::Button::new(s::LIST_REMOVE.t())).clicked() {
                m.remove_rock();
            }
        });
    }
    if m.removing_rock() {
        ui.label(s::PIMPBOX_ROCK_REMOVING.t());
    }
    match rock_job {
        model::WadJob::Getting(0, 0) => {
            ui.label(s::PIMPBOX_WAITING_FOR_YOU.t());
        }
        model::WadJob::Getting(done, total) => {
            ui.add(egui::ProgressBar::new(done as f32 / total.max(1) as f32));
        }
        model::WadJob::Failed(e) => {
            ui.label(s::MODEL_DIDNT_WORK.with(&[("why", &e)]));
        }
        model::WadJob::Idle => {}
    }
    match job {
        model::WadJob::Getting(0, 0) => {
            ui.label(s::PIMPBOX_WAITING_FOR_YOU.t());
        }
        model::WadJob::Getting(done, total) => {
            ui.add(egui::ProgressBar::new(done as f32 / total.max(1) as f32));
        }
        model::WadJob::Failed(e) => {
            ui.label(s::MODEL_DIDNT_WORK.with(&[("why", &e)]));
        }
        model::WadJob::Idle => {}
    }
    // The console's own, whatever game's in it.
    ui.add_space(8.0);
    ui.strong(s::PIMPBOX_THE_CONSOLE.t());
    let p = m.pimpbox();
    ui.checkbox(&mut p.autostart, copy::setting("pimpbox.autostart").0).on_hover_text(copy::setting("pimpbox.autostart").1);
    ui.horizontal(|ui| {
        ui.label(copy::setting("pimpbox.video").0).on_hover_text(copy::setting("pimpbox.video").1);
        choice(ui, "pimpbox.video", &mut p.video, copy::CONSOLE_VIDEO);
    });
    // ATTRACT: whether it's on when PimpMyShell starts, and a box for each game it goes round.
    ui.add_space(8.0);
    ui.strong(s::PIMPBOX_ATTRACT_GROUP.t());
    ui.checkbox(&mut p.attract, copy::setting("pimpbox.attract").0).on_hover_text(copy::setting("pimpbox.attract").1);
    ui.label(copy::setting("pimpbox.attract_games").0).on_hover_text(copy::setting("pimpbox.attract_games").1);
    ui.horizontal(|ui| {
        for (id, (name, _)) in copy::GAMES {
            let mut on = m.config.pimpbox().attracts(id);
            let label = if model::game_here(id) { name.t().to_string() } else { s::PIMPBOX_ATTRACT_NOT_HERE.with(&[("game", &name.t())]) };
            if ui.checkbox(&mut on, label).changed() {
                m.set_attracts(id, on);
            }
        }
    });
    // What a round of each is: POOM's demos, ROCK's races.
    let round = &mut m.pimpbox().attract_round;
    for (id, value) in [("pimpbox.attract_round.poom", &mut round.poom), ("pimpbox.attract_round.rock", &mut round.rock)] {
        ui.horizontal(|ui| {
            ui.label(copy::setting(id).0).on_hover_text(copy::setting(id).1);
            ui.add(egui::DragValue::new(value).range(pms::config::ATTRACT_ROUND.0..=pms::config::ATTRACT_ROUND.1));
        });
    }
    // POOM's speed demos, for the game in the console, while they're wanted: how far checking's got, and each that plays here.
    ui.add_space(8.0);
    ui.strong(format!("{}: {}", s::POOM.t(), s::PIMPBOX_DEMOS.t()));
    let poom = m.poom();
    ui.checkbox(&mut poom.demos, copy::setting("poom.demos").0).on_hover_text(copy::setting("poom.demos").1);
    if m.config.poom().demos
        && let Some(iwad) = pms::wads::chosen()
    {
        // How much the archive's asked of, and when.
        ui.indent("demo-knobs", |ui| {
            let d = m.demos();
            ui.horizontal(|ui| {
                ui.label(copy::setting("poom.archive.when").0).on_hover_text(copy::setting("poom.archive.when").1);
                choice(ui, "poom.archive.when", &mut d.when, copy::DEMOS_WHEN);
            });
            for (id, value, least, most, suffix) in [
                ("poom.archive.every_hours", &mut d.every_hours, pms::config::DEMOS_EVERY_HOURS.0, pms::config::DEMOS_EVERY_HOURS.1, " h"),
                ("poom.archive.at_once", &mut d.at_once, pms::config::DEMOS_AT_ONCE.0, pms::config::DEMOS_AT_ONCE.1, ""),
                ("poom.archive.gap_seconds", &mut d.gap_seconds, pms::config::DEMOS_GAP_SECONDS.0, pms::config::DEMOS_GAP_SECONDS.1, " s"),
                ("poom.archive.most", &mut d.most, pms::config::DEMOS_MOST.0, pms::config::DEMOS_MOST.1, ""),
                ("poom.archive.list_days", &mut d.list_days, pms::config::DEMOS_LIST_DAYS.0, pms::config::DEMOS_LIST_DAYS.1, ""),
                ("poom.archive.fired_at_least", &mut d.fired_at_least, 0, 1000, ""),
            ] {
                ui.horizontal(|ui| {
                    ui.label(copy::setting(id).0).on_hover_text(copy::setting(id).1);
                    ui.add(egui::DragValue::new(value).range(least..=most).suffix(suffix));
                });
            }
        });
        let fired_at_least = m.config.demos().fired_at_least;
        ui.indent("demos", |ui| {
            if !pms::demos::might_have(&iwad) {
                ui.small(s::PIMPBOX_DEMOS_NONE_FOR_GAME.t());
                return;
            }
            let known = copy::demos_known(&iwad);
            ui.small(copy::demos_so_far(&known, fired_at_least));
            for demo in known.iter().filter(|d| pms::demos::shown(d, fired_at_least)) {
                ui.horizontal_wrapped(|ui| {
                    ui.hyperlink_to(copy::demo_title(demo), demo.page());
                    ui.small(copy::demo_about(demo));
                });
            }
        });
    }
    // What the console keeps compiled: what's there now (the model's last look at it, not one for every frame) and where, as
    // the General page says where your files are. With no folder yet, there's nothing to show in File Explorer.
    ui.add_space(8.0);
    ui.strong(copy::CLEAR_SHADERS.0.t());
    ui.label(copy::CLEAR_SHADERS.1.t());
    ui.label(copy::shaders_kept(&m.shaders));
    ui.horizontal(|ui| {
        // The buttons first: a long path gives way to them, not the other way around.
        ui.set_max_width(620.0);
        if ui.add_enabled(m.shaders.folder, egui::Button::new(s::PIMPBOX_SHOW_IN_FILE_EXPLORER.t()).small()).clicked() {
            m.show_shaders();
        }
        if ui.small_button(s::PIMPBOX_CLEAR.t()).clicked() {
            *ask_clear = true;
        }
        ui.add(egui::Label::new(RichText::new(pms::shown(&pms::wads::shaders())).monospace().small()).truncate());
    });
    ui.add_space(8.0);
    ui.small(copy::PIMPBOX_HELP.t());
    ui.small(pms::lang::settings::TV_NOTICE.t());
    ui.small(s::PIMPBOX_ROCK_LICENSE.t());
    achievements::page(ui);
}

fn hotmic(ui: &mut egui::Ui, h: &mut Option<Hotmic>) {
    heading(ui, copy::HOTMIC.0.t(), copy::HOTMIC.1.t());
    // Off with its settings kept, as the toasts are.
    let mut on = h.as_ref().is_some_and(|h| h.enabled);
    if ui.checkbox(&mut on, RichText::new(s::HOTMIC_ALERT_ME_WHEN_AN.t()).size(14.0)).changed() {
        if let Some(h) = h.as_mut() {
            h.enabled = on;
        } else if on {
            *h = Some(Hotmic::default());
        }
    }
    ui.add_space(4.0);
    let Some(h) = h.as_mut().filter(|h| h.enabled) else { return };
    let d = Hotmic::default();
    section(ui, s::HOTMIC_ALERT.t(), |ui| {
        row(ui, "hotmic.color", &mut h.color, d.color.clone(), color);
        row(ui, "hotmic.period_ms", &mut h.period_ms, d.period_ms, |ui, v| number(ui, v, 0..=10_000, " ms"));
        row(ui, "hotmic.low", &mut h.low, d.low, |ui, v| {
            knob(ui, v, 1.0);
        });
        row(ui, "hotmic.high", &mut h.high, d.high, |ui, v| {
            knob(ui, v, 1.0);
        });
        row(ui, "hotmic.broad_ms", &mut h.broad_ms, d.broad_ms, |ui, v| number(ui, v, 0..=60_000, " ms"));
        row(ui, "hotmic.position", &mut h.position, d.position.clone(), |ui, v| choice(ui, "mic-position", v, copy::MIC_POSITIONS));
        row(ui, "hotmic.ignore", &mut h.ignore, Vec::new(), |ui, v| string_list(ui, "ignore", v, s::HOTMIC_FOR_EXAMPLE_OBS64_EXE.t()));
    });
}

fn toasts(ui: &mut egui::Ui, m: &mut Model) {
    heading(ui, copy::TOASTS.0.t(), copy::TOASTS.1.t());
    // The buttons that try a card: whether they can be selected, what's said under them, and the one that was.
    let (running, said) = (m.daemon_running, m.card_line());
    let mut tried = None;
    let t = &mut m.config.toasts;
    // Off with its settings kept (`enabled = false`, as a notice's *Keep Windows notifications* leaves it), it comes
    // on again with them.
    let mut on = t.as_ref().is_some_and(|t| t.enabled);
    if ui.checkbox(&mut on, RichText::new(s::CLASSIC_TOASTS_NOTIFICATIONS_IN_THE_TASKBAR.t()).size(14.0)).changed() {
        match (on, t.as_mut()) {
            (true, Some(t)) => t.enabled = true,
            (true, None) => *t = Some(Toasts::default()),
            (false, Some(t)) => t.enabled = false,
            (false, None) => {}
        }
    }
    ui.add_space(4.0);
    let Some(t) = t.as_mut().filter(|t| t.enabled) else { return };
    let d = Toasts::default();
    section(ui, s::TOASTS_TASKBAR_NOTIFICATIONS.t(), |ui| {
        row(ui, "toasts.duration_ms", &mut t.duration_ms, d.duration_ms, |ui, v| number(ui, v, 1000..=60_000, " ms"));
        row(ui, "toasts.confirm_clicks", &mut t.confirm_clicks, d.confirm_clicks.clone(), |ui, v| choice(ui, "toast-confirm", v, copy::CONFIRMS));
        row(ui, "toasts.source", &mut t.source, d.source.clone(), |ui, v| choice(ui, "toast-source", v, copy::SOURCES));
        row(ui, "toasts.position", &mut t.position, d.position.clone(), |ui, v| choice(ui, "toast-position", v, copy::TOAST_POSITIONS));
        row(ui, "toasts.style", &mut t.style, d.style.clone(), |ui, v| choice(ui, "toast-style", v, copy::TOAST_STYLES));
        row(ui, "toasts.pimped_rings", &mut t.pimped_rings, d.pimped_rings.clone(), |ui, v| choice(ui, "toast-rings", v, copy::RINGS));
        row(ui, "toasts.ptv_style", &mut t.ptv_style, d.ptv_style.clone(), |ui, v| choice(ui, "toast-ptv-style", v, copy::PTV_STYLES));
        let ptv_ms = pms::config::PTV_MS.0..=pms::config::PTV_MS.1;
        row(ui, "toasts.ptv_went_ms", &mut t.ptv_went_ms, d.ptv_went_ms, |ui, v| number(ui, v, ptv_ms.clone(), " ms"));
        row(ui, "toasts.ptv_flushed_ms", &mut t.ptv_flushed_ms, d.ptv_flushed_ms, |ui, v| number(ui, v, ptv_ms.clone(), " ms"));
        // Not a setting, so with nothing to put back: a sample of each kind of card in the taskbar, now.
        ui.add(egui::Label::new(RichText::new(copy::TOASTS_TEST.0.t()).color(Color32::from_gray(225))).sense(egui::Sense::hover())).on_hover_text(copy::TOASTS_TEST.1.t());
        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                for (kind, label) in copy::SAMPLE_CARDS {
                    if ui.add_enabled(running, egui::Button::new(label.t())).clicked() {
                        tried = Some(*kind);
                    }
                }
            });
            if let Some((said, wrong)) = &said {
                ui.label(RichText::new(said).small().color(if *wrong { ERROR } else { DIM }));
            }
        });
        ui.label("");
        ui.end_row();
        row(ui, "toasts.ignore", &mut t.ignore, Vec::new(), |ui, v| string_list(ui, "toast-ignore", v, s::TOASTS_FOR_EXAMPLE_TEAMS.t()));
    });
    if let Some(kind) = tried {
        m.try_card(kind);
    }
}

fn start_glow(ui: &mut egui::Ui, g: &mut Option<StartGlow>) {
    ui.add_space(10.0);
    switch(ui, s::START_GLOW_GLOW_BEHIND_THE_START.t(), g, StartGlow::default);
    let Some(g) = g else { return };
    let d = StartGlow::default();
    section(ui, s::START_GLOW_START_BUTTON.t(), |ui| {
        row(ui, "start_glow.color", &mut g.color, d.color.clone(), color);
        row(ui, "start_glow.hover", &mut g.hover, d.hover, |ui, v| {
            knob(ui, v, 1.0);
        });
        row(ui, "start_glow.press", &mut g.press, d.press, |ui, v| {
            knob(ui, v, 1.0);
        });
        row(ui, "start_glow.hover_ms", &mut g.hover_ms, d.hover_ms, |ui, v| number(ui, v, 0..=2000, " ms"));
        row(ui, "start_glow.open", &mut g.open, d.open, |ui, v| {
            knob(ui, v, 1.0);
        });
        row(ui, "start_glow.press_ms", &mut g.press_ms, d.press_ms, |ui, v| number(ui, v, 0..=2000, " ms"));
        row(ui, "start_glow.hover_radius", &mut g.hover_radius, d.hover_radius, |ui, v| number(ui, v, 0.0..=600.0, " DIP"));
        row(ui, "start_glow.press_radius", &mut g.press_radius, d.press_radius, |ui, v| number(ui, v, 0.0..=600.0, " DIP"));
    });
}

fn app_glow(ui: &mut egui::Ui, g: &mut Option<AppGlow>) {
    ui.add_space(10.0);
    switch(ui, s::APP_GLOW_GLOW_BEHIND_APP_BUTTONS.t(), g, AppGlow::default);
    let Some(g) = g else { return };
    let d = AppGlow::default();
    section(ui, s::APP_GLOW_APP_BUTTONS.t(), |ui| {
        row(ui, "app_glow.hover", &mut g.hover, d.hover, |ui, v| {
            knob(ui, v, 1.0);
        });
        row(ui, "app_glow.press", &mut g.press, d.press, |ui, v| {
            knob(ui, v, 1.0);
        });
        row(ui, "app_glow.hover_ms", &mut g.hover_ms, d.hover_ms, |ui, v| number(ui, v, 0..=2000, " ms"));
        row(ui, "app_glow.press_ms", &mut g.press_ms, d.press_ms, |ui, v| number(ui, v, 0..=2000, " ms"));
        row(ui, "app_glow.hover_radius", &mut g.hover_radius, d.hover_radius, |ui, v| number(ui, v, 0.0..=600.0, " DIP"));
        row(ui, "app_glow.press_radius", &mut g.press_radius, d.press_radius, |ui, v| number(ui, v, 0.0..=600.0, " DIP"));
    });
}

/// A 0..`full` knob (pms-ui).
fn knob(ui: &mut egui::Ui, value: &mut f32, full: f32) {
    pms_ui::knob(ui, value, 0.0, full).on_hover_text(s::KNOB_HOW.t());
}
