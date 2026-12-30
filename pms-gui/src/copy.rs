//! What the settings say: each setting's title and description, the same in both windows (egui in main.rs, WinUI 3 in
//! winui.rs). Written as Microsoft's style guide has it: sentence case, "you", short and active, no period after a
//! fragment.
//!
//! A setting is known by its id, `table.key` as the config file has it (`meter.unit`, `hotmic.color`), or `key` for
//! a top-level one; a few say different things for different meter styles (`meter.names.disks`).

use pms::lang::shop;
use pms::lang::settings::{self as s, Id};

/// The title and description of setting `id`. An id with nothing written here shows itself.
pub fn setting(id: &str) -> (&str, &str) {
    // The light look's are the dark look's, in a table of their own.
    if let Some(rest) = id.strip_prefix("look.light.") {
        return setting(match rest {
            "tint" => "look.tint",
            "grain" => "look.grain",
            "gaps" => "look.gaps",
            _ => id,
        });
    }
    match id {
        // General
        "language" => (s::LANGUAGE.t(), s::LANGUAGE_HELP.t()),
        "theme" => (s::THEME.t(), s::THEME_HELP.t()),
        "meter_height" => (s::METER_HEIGHT.t(), s::METER_HEIGHT_HELP.t()),
        "bar_height" => (s::BAR_HEIGHT.t(), s::BAR_HEIGHT_HELP.t()),
        "interval_ms" => (s::INTERVAL_MS.t(), s::INTERVAL_MS_HELP.t()),
        "software_gpus" => (s::SOFTWARE_GPUS.t(), s::SOFTWARE_GPUS_HELP.t()),
        "meter_top_users" => (s::METER_TOP_USERS.t(), s::METER_TOP_USERS_HELP.t()),
        "rest_when_covered" => (s::REST_WHEN_COVERED.t(), s::REST_WHEN_COVERED_HELP.t()),
        "rest_for_games" => (s::REST_FOR_GAMES.t(), s::REST_FOR_GAMES_HELP.t()),
        "max_fps" => (s::MAX_FPS.t(), s::MAX_FPS_HELP.t()),
        "battery_fps" => (s::BATTERY_FPS.t(), s::BATTERY_FPS_HELP.t()),
        "value_font" => (s::VALUE_FONT.t(), s::VALUE_FONT_HELP.t()),
        "update_check" => (s::UPDATE_CHECK.t(), s::UPDATE_CHECK_HELP.t()),
        "update_itself" => (s::UPDATE_ITSELF.t(), s::UPDATE_ITSELF_HELP.t()),
        "update_channel" => (s::UPDATE_CHANNEL.t(), s::UPDATE_CHANNEL_HELP.t()),
        "update_warn" => (s::UPDATE_WARN.t(), s::UPDATE_WARN_HELP.t()),

        "notify_explorer" => (s::NOTIFY_EXPLORER.t(), s::NOTIFY_EXPLORER_HELP.t()),
        "restart_notification_service" => (s::RESTART_NOTIFICATION_SERVICE.t(), s::RESTART_NOTIFICATION_SERVICE_HELP.t()),

        // The PIMPBOX's own, and POOM's; each also by the name it had before 0.1.11, for what's said about a file that still has it.
        "pimpbox.video" | "console_video" => (s::CONSOLE_VIDEO.t(), s::CONSOLE_VIDEO_HELP.t()),
        "pimpbox.autostart" | "console_autostart" => (s::CONSOLE_AUTOSTART.t(), s::CONSOLE_AUTOSTART_HELP.t()),
        "pimpbox.attract" => (s::PIMPBOX_ATTRACT.t(), s::PIMPBOX_ATTRACT_HELP.t()),
        "pimpbox.attract_games" => (s::PIMPBOX_ATTRACT_GAMES.t(), s::PIMPBOX_ATTRACT_GAMES_HELP.t()),
        "pimpbox.attract_round.poom" => (s::PIMPBOX_ATTRACT_ROUND_POOM.t(), s::PIMPBOX_ATTRACT_ROUND_POOM_HELP.t()),
        "pimpbox.attract_round.rock" => (s::PIMPBOX_ATTRACT_ROUND_ROCK.t(), s::PIMPBOX_ATTRACT_ROUND_ROCK_HELP.t()),
        "poom.demos" | "console_demos" => (s::CONSOLE_DEMOS.t(), s::CONSOLE_DEMOS_HELP.t()),
        "poom.archive.when" | "demos.when" => (s::DEMOS_WHEN.t(), s::DEMOS_WHEN_HELP.t()),
        "poom.archive.every_hours" | "demos.every_hours" => (s::DEMOS_EVERY_HOURS.t(), s::DEMOS_EVERY_HOURS_HELP.t()),
        "poom.archive.at_once" | "demos.at_once" => (s::DEMOS_AT_ONCE.t(), s::DEMOS_AT_ONCE_HELP.t()),
        "poom.archive.gap_seconds" | "demos.gap_seconds" => (s::DEMOS_GAP_SECONDS.t(), s::DEMOS_GAP_SECONDS_HELP.t()),
        "poom.archive.most" | "demos.most" => (s::DEMOS_MOST.t(), s::DEMOS_MOST_HELP.t()),
        "poom.archive.list_days" | "demos.list_days" => (s::DEMOS_LIST_DAYS.t(), s::DEMOS_LIST_DAYS_HELP.t()),
        "poom.archive.fired_at_least" | "demos.fired_at_least" => (s::DEMOS_FIRED_AT_LEAST.t(), s::DEMOS_FIRED_AT_LEAST_HELP.t()),

        // TV and Twatch TV
        "cable_guy" => (s::CABLE_GUY.t(), s::CABLE_GUY_HELP.t()),
        "captain_midnight" => (s::CAPTAIN_MIDNIGHT.t(), s::CAPTAIN_MIDNIGHT_HELP.t()),
        "crab_gets_out" => (s::CRAB_GETS_OUT.t(), s::CRAB_GETS_OUT_HELP.t()),
        "ph1_listens" => (s::PH1_LISTENS.t(), s::PH1_LISTENS_HELP.t()),
        "tv_intro" => (s::TV_INTRO.t(), s::TV_INTRO_HELP.t()),
        "tv_intro_from" => (s::TV_INTRO_FROM.t(), s::TV_INTRO_FROM_HELP.t()),
        "tv_intro_to" => (s::TV_INTRO_TO.t(), s::TV_INTRO_TO_HELP.t()),
        "thc_units" => (s::THC_UNITS.t(), s::THC_UNITS_HELP.t()),
        "pimper_signal" => (s::PIMPER_SIGNAL.t(), s::PIMPER_SIGNAL_HELP.t()),
        "smart_o_matic.wait_for_the_end" => (s::SMART_O_MATIC_WAIT_FOR_THE_END.t(), s::SMART_O_MATIC_WAIT_FOR_THE_END_HELP.t()),
        "smart_o_matic.extra_percent" => (s::SMART_O_MATIC_EXTRA_PERCENT.t(), s::SMART_O_MATIC_EXTRA_PERCENT_HELP.t()),
        "smart_o_matic.seconds" => (s::SMART_O_MATIC_SECONDS.t(), s::SMART_O_MATIC_SECONDS_HELP.t()),
        // One channel's, by its number: what it's called.
        channel if channel.starts_with("smart_o_matic.seconds.") => {
            let number = &channel["smart_o_matic.seconds.".len()..];
            (TV_CHANNELS.iter().find(|(c, _)| *c == number).map_or(number, |(_, name)| name.t()), s::SMART_O_MATIC_SECONDS_HELP.t())
        }
        "iss.online" => (s::ISS_ONLINE.t(), s::ISS_ONLINE_HELP.t()),
        "iss.notify_flush" => (s::ISS_NOTIFY_FLUSH.t(), s::ISS_NOTIFY_FLUSH_HELP.t()),
        "iss.always_live" => (s::ISS_ALWAYS_LIVE.t(), s::ISS_ALWAYS_LIVE_HELP.t()),
        "iss.notify_pass" => (s::ISS_NOTIFY_PASS.t(), s::ISS_NOTIFY_PASS_HELP.t()),
        "iss.notify_went" => (s::ISS_NOTIFY_WENT.t(), s::ISS_NOTIFY_WENT_HELP.t()),
        "iss.bought" => (s::ISS_BOUGHT.t(), s::ISS_BOUGHT_HELP.t()),
        "iss.bought.tube_man" => (shop::TUBE_MAN.t(), s::ISS_BOUGHT_HELP.t()),
        "iss.bought.hot_tub" => (shop::HOT_TUB.t(), s::ISS_BOUGHT_HELP.t()),
        "iss.bought.gold_crab" => (shop::GOLD_CRAB.t(), s::ISS_BOUGHT_HELP.t()),
        "iss.bought.flamingos" => (shop::FLAMINGOS.t(), s::ISS_BOUGHT_HELP.t()),
        "iss.bought.duck" => (shop::DUCK.t(), s::ISS_BOUGHT_HELP.t()),
        "iss.bought.safety_sign" => (shop::SAFETY.t(), s::ISS_BOUGHT_HELP.t()),
        "iss.bought.lawn_chair" => (shop::COVER.t(), s::ISS_BOUGHT_HELP.t()),
        "shop.bought" => (s::BOUGHT.t(), s::BOUGHT_HELP.t()),
        "shop.bought.on_hold" => (shop::ON_HOLD.t(), s::BOUGHT_HELP.t()),
        "shop.bought.slow_cooker" => (shop::COOKER.t(), s::BOUGHT_HELP.t()),
        "shop.bought.tour_shirts" => (shop::SHIRTS.t(), s::BOUGHT_HELP.t()),
        "shop.bought.big_chain" => (shop::CHAIN.t(), s::BOUGHT_HELP.t()),
        "shop.bought.one_bug" => (shop::BUG.t(), s::BOUGHT_HELP.t()),
        "shop.bought.the_before" => (shop::GRAY.t(), s::BOUGHT_HELP.t()),
        "shop.bought.more_ram" => (shop::MORE_RAM.t(), s::BOUGHT_HELP.t()),
        "shop.bought.hydraulics" => (shop::HYDRAULICS.t(), s::BOUGHT_HELP.t()),
        "shop.bought.tall_rat" => (shop::TALL_RAT.t(), s::BOUGHT_HELP.t()),
        "shop.bought.factory_film" => (shop::FILM.t(), s::BOUGHT_HELP.t()),
        "shop.bought.meter_reader" => (shop::READER.t(), s::BOUGHT_HELP.t()),
        "shop.bought.tank_miles" => (shop::MILES.t(), s::BOUGHT_HELP.t()),
        "shop.bought.stuck_pixel" => (shop::PIXEL.t(), s::BOUGHT_HELP.t()),
        "iss.bumps" => (s::ISS_BUMPS.t(), s::ISS_BUMPS_HELP.t()),
        "twatch.media_controls" => (s::TWATCH_MEDIA_CONTROLS.t(), s::TWATCH_MEDIA_CONTROLS_HELP.t()),
        "twatch.pictures" => (s::TWATCH_PICTURES.t(), s::TWATCH_PICTURES_HELP.t()),
        "twatch.volume" => (s::TWATCH_VOLUME.t(), s::TWATCH_VOLUME_HELP.t()),
        "twatch.metered_pictures" => (s::TWATCH_METERED_PICTURES.t(), s::TWATCH_METERED_PICTURES_HELP.t()),
        "twatch.notify_live" => (s::TWATCH_NOTIFY_LIVE.t(), s::TWATCH_NOTIFY_LIVE_HELP.t()),
        "twatch.faces" => (s::TWATCH_FACES.t(), s::TWATCH_FACES_HELP.t()),
        "twatch.top_quality" => (s::TWATCH_TOP_QUALITY.t(), s::TWATCH_TOP_QUALITY_HELP.t()),
        "twatch.frame_rate" => (s::TWATCH_FRAME_RATE.t(), s::TWATCH_FRAME_RATE_HELP.t()),
        "twatch.twaterama_quality" => (s::TWATCH_TWATERAMA_QUALITY.t(), s::TWATCH_TWATERAMA_QUALITY_HELP.t()),
        "twatch.twaterama_key" => (s::TWATCH_TWATERAMA_KEY.t(), s::TWATCH_TWATERAMA_KEY_HELP.t()),
        "twatch.twaterama_view" => (s::TWATCH_TWATERAMA_VIEW.t(), s::TWATCH_TWATERAMA_VIEW_HELP.t()),
        "twatch.twaterama_favorites" => (s::TWATCH_TWATERAMA_FAVORITES.t(), s::TWATCH_TWATERAMA_FAVORITES_HELP.t()),
        "twatch.twaterama_most" => (s::TWATCH_TWATERAMA_MOST.t(), s::TWATCH_TWATERAMA_MOST_HELP.t()),
        "twatch.more_sets" => (s::TWATCH_MORE_SETS.t(), s::TWATCH_MORE_SETS_HELP.t()),
        "twatch.more_sets_on" => (s::TWATCH_MORE_SETS_ON.t(), s::TWATCH_MORE_SETS_ON_HELP.t()),
        "twatch.higher_favorite" => (s::TWATCH_HIGHER_FAVORITE.t(), s::TWATCH_HIGHER_FAVORITE_HELP.t()),
        "twatch.check_seconds" => (s::TWATCH_CHECK_SECONDS.t(), s::TWATCH_CHECK_SECONDS_HELP.t()),
        "twatch.check_extra_seconds" => (s::TWATCH_CHECK_EXTRA_SECONDS.t(), s::TWATCH_CHECK_EXTRA_SECONDS_HELP.t()),

        // Meters
        "meter.label" => (s::METER_LABEL.t(), s::METER_LABEL_HELP.t()),
        "meter.group" => (s::METER_GROUP.t(), s::METER_GROUP_HELP.t()),
        "meter.sideways" => (s::METER_SIDEWAYS.t(), s::METER_SIDEWAYS_HELP.t()),
        "meter.snug" => (s::METER_SNUG.t(), s::METER_SNUG_HELP.t()),
        "meter.caption" => (s::METER_CAPTION.t(), s::METER_CAPTION_HELP.t()),
        "meter.style" => (s::METER_STYLE.t(), s::METER_STYLE_HELP.t()),
        "meter.expr" => (s::METER_EXPR.t(), s::METER_EXPR_HELP.t()),
        "meter.names" => (s::METER_NAMES.t(), s::METER_NAMES_HELP.t()),
        "meter.names.disks" => (s::METER_NAMES_DISKS.t(), s::METER_NAMES_DISKS_HELP.t()),
        "meter.names.nics" => (s::METER_NAMES_NICS.t(), s::METER_NAMES_NICS_HELP.t()),
        "meter.colors" => (s::METER_COLORS.t(), s::METER_COLORS_HELP.t()),
        "meter.colors.cores" => (s::METER_COLORS_CORES.t(), s::METER_COLORS_CORES_HELP.t()),
        "meter.colors.disks" => (s::METER_COLORS_DISKS.t(), s::METER_COLORS_DISKS_HELP.t()),
        "meter.colors.nics" => (s::METER_COLORS_NICS.t(), s::METER_COLORS_NICS_HELP.t()),
        "meter.color" => (s::METER_COLOR.t(), s::METER_COLOR_HELP.t()),
        "meter.max" => (s::METER_MAX.t(), s::METER_MAX_HELP.t()),
        "meter.unit" => (s::METER_UNIT.t(), s::METER_UNIT_HELP.t()),
        "meter.decimals" => (s::METER_DECIMALS.t(), s::METER_DECIMALS_HELP.t()),
        "meter.interval_ms" => (s::METER_INTERVAL_MS.t(), s::METER_INTERVAL_MS_HELP.t()),
        "meter.value" => (s::METER_VALUE.t(), s::METER_VALUE_HELP.t()),
        "meter.tooltip" => (s::METER_TOOLTIP.t(), s::METER_TOOLTIP_HELP.t()),
        "meter.glow" => (s::METER_GLOW.t(), s::METER_GLOW_HELP.t()),
        "meter.kernel" => (s::METER_KERNEL.t(), s::METER_KERNEL_HELP.t()),
        "meter.bar_width" => (s::METER_BAR_WIDTH.t(), s::METER_BAR_WIDTH_HELP.t()),
        "meter.vendors" => (s::METER_VENDORS.t(), s::METER_VENDORS_HELP.t()),
        "meter.vendor_label" => (s::METER_VENDOR_LABEL.t(), s::METER_VENDOR_LABEL_HELP.t()),
        "meter.hold_seconds" => (s::METER_HOLD_SECONDS.t(), s::METER_HOLD_SECONDS_HELP.t()),
        "meter.hold_seconds.disks" => (s::METER_HOLD_SECONDS_DISKS.t(), s::METER_HOLD_SECONDS_DISKS_HELP.t()),
        "meter.hold_seconds.nics" => (s::METER_HOLD_SECONDS_NICS.t(), s::METER_HOLD_SECONDS_NICS_HELP.t()),
        "meter.engines_fall_off" => (s::METER_ENGINES_FALL_OFF.t(), s::METER_ENGINES_FALL_OFF_HELP.t()),
        "meter.per_gpu" => (s::METER_PER_GPU.t(), s::METER_PER_GPU_HELP.t()),
        "meter.label_inside" => (s::METER_LABEL_INSIDE.t(), s::METER_LABEL_INSIDE_HELP.t()),
        "meter.slice_glow" => (s::METER_SLICE_GLOW.t(), s::METER_SLICE_GLOW_HELP.t()),
        "meter.slice_glow_extend" => (s::METER_SLICE_GLOW_EXTEND.t(), s::METER_SLICE_GLOW_EXTEND_HELP.t()),
        "meter.slice_glow_radius" => (s::METER_SLICE_GLOW_RADIUS.t(), s::METER_SLICE_GLOW_RADIUS_HELP.t()),
        "meter.slice_glow_strength" => (s::METER_SLICE_GLOW_STRENGTH.t(), s::METER_SLICE_GLOW_STRENGTH_HELP.t()),
        "meter.slice_glow_color" => (s::METER_SLICE_GLOW_COLOR.t(), s::METER_SLICE_GLOW_COLOR_HELP.t()),
        "meter.slice_glow_pulse_ms" => (s::METER_SLICE_GLOW_PULSE_MS.t(), s::METER_SLICE_GLOW_PULSE_MS_HELP.t()),
        "meter.pressure" => (s::METER_PRESSURE.t(), s::METER_PRESSURE_HELP.t()),
        "meter.time_axis" => (s::METER_TIME_AXIS.t(), s::METER_TIME_AXIS_HELP.t()),
        "meter.history_seconds" => (s::METER_HISTORY_SECONDS.t(), s::METER_HISTORY_SECONDS_HELP.t()),
        "meter.show_above" => (s::METER_SHOW_ABOVE.t(), s::METER_SHOW_ABOVE_HELP.t()),
        "meter.show_when" => (s::METER_SHOW_WHEN.t(), s::METER_SHOW_WHEN_HELP.t()),

        // Counters
        "counter.name" => (s::COUNTER_NAME.t(), s::COUNTER_NAME_HELP.t()),
        "counter.path" => (s::COUNTER_PATH.t(), s::COUNTER_PATH_HELP.t()),
        "counter.agg" => (s::COUNTER_AGG.t(), s::COUNTER_AGG_HELP.t()),
        "counter.default" => (s::COUNTER_DEFAULT.t(), s::COUNTER_DEFAULT_HELP.t()),

        // Taskbar look
        "look.tint" => (s::LOOK_TINT.t(), s::LOOK_TINT_HELP.t()),
        "look.grain" => (s::LOOK_GRAIN.t(), s::LOOK_GRAIN_HELP.t()),
        "look.gaps" => (s::LOOK_GAPS.t(), s::LOOK_GAPS_HELP.t()),
        "start_glow.color" => (s::START_GLOW_COLOR.t(), s::START_GLOW_COLOR_HELP.t()),
        "start_glow.hover" => (s::START_GLOW_HOVER.t(), s::START_GLOW_HOVER_HELP.t()),
        "start_glow.press" => (s::START_GLOW_PRESS.t(), s::START_GLOW_PRESS_HELP.t()),
        "start_glow.open" => (s::START_GLOW_OPEN.t(), s::START_GLOW_OPEN_HELP.t()),
        "start_glow.hover_ms" => (s::START_GLOW_HOVER_MS.t(), s::START_GLOW_HOVER_MS_HELP.t()),
        "start_glow.press_ms" => (s::START_GLOW_PRESS_MS.t(), s::START_GLOW_PRESS_MS_HELP.t()),
        "start_glow.hover_radius" => (s::START_GLOW_HOVER_RADIUS.t(), s::START_GLOW_HOVER_RADIUS_HELP.t()),
        "start_glow.press_radius" => (s::START_GLOW_PRESS_RADIUS.t(), s::START_GLOW_PRESS_RADIUS_HELP.t()),
        "app_glow.hover" => (s::APP_GLOW_HOVER.t(), s::APP_GLOW_HOVER_HELP.t()),
        "app_glow.press" => (s::APP_GLOW_PRESS.t(), s::APP_GLOW_PRESS_HELP.t()),
        "app_glow.hover_ms" => (s::APP_GLOW_HOVER_MS.t(), s::APP_GLOW_HOVER_MS_HELP.t()),
        "app_glow.press_ms" => (s::APP_GLOW_PRESS_MS.t(), s::APP_GLOW_PRESS_MS_HELP.t()),
        "app_glow.hover_radius" => (s::APP_GLOW_HOVER_RADIUS.t(), s::APP_GLOW_HOVER_RADIUS_HELP.t()),
        "app_glow.press_radius" => (s::APP_GLOW_PRESS_RADIUS.t(), s::APP_GLOW_PRESS_RADIUS_HELP.t()),

        // Hot Mic
        "hotmic.color" => (s::HOTMIC_COLOR.t(), s::HOTMIC_COLOR_HELP.t()),
        "hotmic.period_ms" => (s::HOTMIC_PERIOD_MS.t(), s::HOTMIC_PERIOD_MS_HELP.t()),
        "hotmic.low" => (s::HOTMIC_LOW.t(), s::HOTMIC_LOW_HELP.t()),
        "hotmic.high" => (s::HOTMIC_HIGH.t(), s::HOTMIC_HIGH_HELP.t()),
        "hotmic.broad_ms" => (s::HOTMIC_BROAD_MS.t(), s::HOTMIC_BROAD_MS_HELP.t()),
        "hotmic.ignore" => (s::HOTMIC_IGNORE.t(), s::HOTMIC_IGNORE_HELP.t()),
        "hotmic.position" => (s::HOTMIC_POSITION.t(), s::HOTMIC_POSITION_HELP.t()),

        // Sandbox
        // Each by its program's file name, as Windows shows the process: not something that's translated.
        "sandbox.fetch" => ("pms-fetch.exe", s::SANDBOX_FETCH_HELP.t()),
        "sandbox.twatch" => ("pms-twatch.exe", s::SANDBOX_TWATCH_HELP.t()),
        "sandbox.streamlink" => ("python.exe", s::SANDBOX_STREAMLINK_HELP.t()),
        "sandbox.poom" => ("pms-poom.exe", s::SANDBOX_POOM_HELP.t()),
        "sandbox.rock" => ("pms-rock.exe", s::SANDBOX_ROCK_HELP.t()),
        "sandbox.novideo" => ("pms-novideo.exe", s::SANDBOX_NOVIDEO_HELP.t()),
        "sandbox.studio" => ("pms-studio.exe", s::SANDBOX_STUDIO_HELP.t()),
        "sandbox.twaterama" => ("pms-twaterama.exe", s::SANDBOX_TWATERAMA_HELP.t()),
        "sandbox.ears" => ("pms-ears.exe", s::SANDBOX_EARS_HELP.t()),
        "efficiency.daemon" => (s::EFFICIENCY_DAEMON.t(), s::EFFICIENCY_DAEMON_HELP.t()),
        "efficiency.twatch" => (s::EFFICIENCY_TWATCH.t(), s::EFFICIENCY_TWATCH_HELP.t()),
        "efficiency.helpers" => (s::EFFICIENCY_HELPERS.t(), s::EFFICIENCY_HELPERS_HELP.t()),
        "efficiency.pimpbox" => (s::EFFICIENCY_PIMPBOX.t(), s::EFFICIENCY_PIMPBOX_HELP.t()),

        // Notifications
        "toasts.duration_ms" => (s::TOASTS_DURATION_MS.t(), s::TOASTS_DURATION_MS_HELP.t()),
        "toasts.confirm_clicks" => (s::TOASTS_CONFIRM_CLICKS.t(), s::TOASTS_CONFIRM_CLICKS_HELP.t()),
        "toasts.source" => (s::TOASTS_SOURCE.t(), s::TOASTS_SOURCE_HELP.t()),
        "toasts.ptv_style" => (s::TOASTS_PTV_STYLE.t(), s::TOASTS_PTV_STYLE_HELP.t()),
        "toasts.ptv_went_ms" => (s::TOASTS_PTV_WENT_MS.t(), s::TOASTS_PTV_WENT_MS_HELP.t()),
        "toasts.ptv_flushed_ms" => (s::TOASTS_PTV_FLUSHED_MS.t(), s::TOASTS_PTV_FLUSHED_MS_HELP.t()),
        "toasts.position" => (s::TOASTS_POSITION.t(), s::TOASTS_POSITION_HELP.t()),
        "toasts.style" => (s::TOASTS_STYLE.t(), s::TOASTS_STYLE_HELP.t()),
        "toasts.pimped_rings" => (s::TOASTS_PIMPED_RINGS.t(), s::TOASTS_PIMPED_RINGS_HELP.t()),
        "toasts.ignore" => (s::TOASTS_IGNORE.t(), s::TOASTS_IGNORE_HELP.t()),

        _ => (id, ""),
    }
}

/// Where setting `id` is in pms.toml, written as the file has it, so that it can be found there: `language` at the top,
/// `[twatch] volume` in a table, `[[meter]] names` in each meter (`meter.names.disks` is a kind of `names`), `[backdrop] tint`
/// or `[backdrop.light] tint` for the looks, `[counters] path` inside a counter's own `{ ... }`.
pub fn key(id: &str) -> String {
    let mut parts = id.split('.');
    let first = parts.next().unwrap_or(id);
    let Some(second) = parts.next() else { return first.to_string() };
    match first {
        "meter" => format!("[[meter]] {second}"),
        "counter" if second == "name" => "[counters]".to_string(),
        "counter" => format!("[counters] {second}"),
        "look" if second == "light" => format!("[backdrop.light] {}", parts.next().unwrap_or_default()),
        "look" => format!("[backdrop] {second}"),
        // A table in a table: `poom.archive.when` is `[poom.archive] when`.
        table => match parts.next() {
            Some(third) => format!("[{table}.{second}] {third}"),
            None => format!("[{table}] {second}"),
        },
    }
}

/// Why the classic window is showing, where nobody asked for it.
pub const CLASSIC_NO_RUNTIME: Id = s::CLASSIC_NO_RUNTIME;
pub const CLASSIC_FAILED: Id = s::CLASSIC_FAILED;
pub const RUNTIME_DOWNLOAD: (Id, &str) = (s::RUNTIME_DOWNLOAD, "https://learn.microsoft.com/windows/apps/windows-app-sdk/downloads");

/// Lines of the settings file that aren't settings, which are left out so that the rest loads.
pub const IGNORED_LINES: Id = s::IGNORED_LINES;

/// Why the favorites and the network settings have files of their own.
pub const PRIVATE_FILES: Id = s::PRIVATE_FILES;

/// What's in the logs, and what isn't (logfile.rs, the daemon's lines on toasts, system.rs's report): its title, what's left out,
/// and what each file can say about you. Kept to what the code logs: a new kind of line that says something about somebody goes here.
pub const LOG_PRIVACY: (Id, Id) = (s::LOG_PRIVACY, s::LOG_PRIVACY_ABOUT);
pub const LOG_CONTENTS: &[(Id, &[Id])] = &[
    (s::LOG_DAEMON, &[s::LOG_DAEMON_1, s::LOG_DAEMON_2, s::LOG_DAEMON_3, s::LOG_DAEMON_4, s::LOG_DAEMON_5, s::LOG_DAEMON_6, s::LOG_DAEMON_7, s::LOG_DAEMON_8, s::LOG_DAEMON_9, s::LOG_DAEMON_10, s::LOG_DAEMON_11, s::LOG_DAEMON_12, s::LOG_DAEMON_13]),
    (s::LOG_TAP, &[s::LOG_TAP_1, s::LOG_TAP_2]),
    (s::LOG_REPORT, &[s::LOG_REPORT_1, s::LOG_REPORT_2]),
];

/// LOG_CONTENTS, as bulleted lines.
pub fn log_contents() -> String {
    LOG_CONTENTS.iter().map(|(file, lines)| format!("{}\n{}", file.t(), lines.iter().map(|l| format!("  •  {}", l.t())).collect::<Vec<_>>().join("\n"))).collect::<Vec<_>>().join("\n\n")
}

/// The count of what each process asks of Windows (pms::activity), on the General page. Its switch, and what the switch does.
pub const ACTIVITY: (Id, Id) = (s::ACTIVITY_SWITCH, s::ACTIVITY_SWITCH_HELP);
/// The switch under it, while it's on, that holds the settings' moving background still meanwhile (dollars.rs): the settings
/// are one of the processes counted.
pub const ACTIVITY_STILL: (Id, Id) = (s::ACTIVITY_STILL, s::ACTIVITY_STILL_HELP);
/// Its table's columns after the name, in order: each one's heading, and the line that says what it counts and why that
/// costs, for whoever points at it or asks for more.
pub const ACTIVITY_COLUMNS: [(Id, Id); 6] = [
    (s::GENERAL_CPU, s::ACTIVITY_CPU_HELP),
    (s::ACTIVITY_WAKEUPS, s::ACTIVITY_WAKEUPS_HELP),
    (s::ACTIVITY_KERNEL, s::ACTIVITY_KERNEL_HELP),
    (s::ACTIVITY_IO, s::ACTIVITY_IO_HELP),
    (s::ACTIVITY_GPU_JOBS, s::ACTIVITY_GPU_JOBS_HELP),
    (s::ACTIVITY_GPU_FRAMES, s::ACTIVITY_GPU_FRAMES_HELP),
];
/// Which of those is the GPU jobs, whose figure says what kinds they were to whoever points at it (`activity_kinds`).
pub const ACTIVITY_GPU_JOBS: usize = 4;
/// The row under Explorer's for the thread of it that draws the taskbar: its name, and what it is.
pub const ACTIVITY_THREAD: (Id, Id) = (s::ACTIVITY_TASKBAR_THREAD, s::ACTIVITY_TASKBAR_THREAD_HELP);
/// Over the table, what its figures are; under it, what a dash is, the whole PC's heading and what to make of its lines, and
/// the rest for whoever asks.
pub const ACTIVITY_CAPTION: Id = s::ACTIVITY_CAPTION;
pub const ACTIVITY_DASH: Id = s::ACTIVITY_DASH;
pub const ACTIVITY_WHOLE_PC: (Id, Id) = (s::ACTIVITY_WHOLE_PC, s::ACTIVITY_WHOLE_PC_HELP);
pub const ACTIVITY_ABOUT: Id = s::ACTIVITY_ABOUT;

/// What stands for a figure Windows wouldn't give: a dash, and never a nought.
pub const NO_SAYING: &str = "\u{2013}";

/// A figure of the activity table as it's shown, with `unit` after it: to one decimal place, which over its ten seconds is
/// every one that was counted. A dash for what Windows wouldn't say, and nothing at all for what isn't known yet.
fn figure(rate: pms::activity::Rate, decimals: usize, unit: &str) -> String {
    match rate {
        pms::activity::Rate::Soon => String::new(),
        pms::activity::Rate::Unknown => NO_SAYING.to_string(),
        pms::activity::Rate::Is(n) => format!("{n:.decimals$}{unit}"),
    }
}

/// The same within a sentence, where there's no leaving a place empty: what isn't known yet is a dash too.
fn told(rate: pms::activity::Rate, decimals: usize) -> String {
    Some(figure(rate, decimals, "")).filter(|said| !said.is_empty()).unwrap_or_else(|| NO_SAYING.to_string())
}

/// A process's figures, for `ACTIVITY_COLUMNS`: its share of the processors as the processes' table has it (`cpu`), then what
/// it's been asking of Windows.
pub fn activity_row(cpu: Option<f32>, rates: &pms::activity::Rates) -> [String; 6] {
    let cpu = cpu.map_or_else(String::new, |cpu| format!("{cpu:.2}%"));
    [cpu, figure(rates.woken, 1, ""), figure(rates.kernel, 2, "%"), figure(rates.asked, 1, ""), figure(rates.jobs, 1, ""), figure(rates.frames, 1, "")]
}

/// The taskbar thread's: its share of the processors and how often it's woken, which is all there is to know of a thread
/// from outside. The other places are left empty: they aren't figures that are missing.
pub fn activity_thread_row(rates: &pms::activity::ThreadRates) -> [String; 6] {
    [figure(rates.cpu, 2, "%"), figure(rates.woken, 1, ""), String::new(), String::new(), String::new(), String::new()]
}

/// What kinds a process's GPU jobs were, for whoever points at their figure. None where there are none to speak of.
pub fn activity_kinds(rates: &pms::activity::Rates) -> Option<String> {
    let kinds = || s::ACTIVITY_GPU_SPLIT.with(&[("drawing", &told(rates.drawing, 1)), ("waits", &told(rates.waits, 1)), ("frames", &told(rates.frames, 1))]);
    matches!(rates.jobs, pms::activity::Rate::Is(jobs) if jobs > 0.0).then(kinds)
}

/// One of the whole PC's figures, as a tile shows it: the figure, what goes small after it, a few words under it, and the rest
/// of what it is for whoever points at it.
#[derive(Clone, Debug, PartialEq)]
pub struct Stat {
    pub figure: String,
    pub unit: String,
    pub label: &'static str,
    pub help: String,
}

/// A count as a person reads one: to the nearest whole one, with a comma between each three digits ("28,096").
pub fn whole(n: f32) -> String {
    let digits = format!("{:.0}", n.max(0.0));
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// A share as a person reads one: a decimal place under ten, where it tells, and none from there on ("5.9%", "17%").
pub fn percent(n: f32) -> String {
    if n < 9.95 { format!("{n:.1}%") } else { format!("{n:.0}%") }
}

/// A whole-PC figure as a tile has it: nothing yet while it's still being counted, as in the table, and a dash for what
/// Windows wouldn't say.
fn stat_figure(rate: pms::activity::Rate, said: impl Fn(f32) -> String) -> String {
    match rate {
        pms::activity::Rate::Soon => String::new(),
        pms::activity::Rate::Unknown => NO_SAYING.to_string(),
        pms::activity::Rate::Is(n) => said(n),
    }
}

/// The whole PC's figures, a tile each: the frames the compositor put on the display, of how many the display shows where
/// Windows says; the interrupts; the deferred calls; and the share of the processors' time they took.
pub fn activity_pc(pc: &pms::activity::PcRates) -> [Stat; 4] {
    let refresh = pc.refresh.map(|hz| format!("{hz:.0}"));
    let frames_help = match &refresh {
        Some(refresh) => s::ACTIVITY_PC_FRAMES_OF_HELP.with(&[("refresh", refresh)]),
        None => s::ACTIVITY_PC_FRAMES_HELP.t().to_string(),
    };
    let stat = |figure: String, unit: String, (label, help): (Id, String)| Stat { figure, unit, label: label.t(), help };
    [
        stat(stat_figure(pc.frames, whole), refresh.map(|refresh| s::ACTIVITY_PC_FRAMES_OF.with(&[("refresh", &refresh)])).unwrap_or_default(), (s::ACTIVITY_PC_FRAMES, frames_help)),
        stat(stat_figure(pc.interrupts, whole), String::new(), (s::ACTIVITY_PC_INTERRUPTS, s::ACTIVITY_PC_INTERRUPTS_HELP.t().into())),
        stat(stat_figure(pc.deferred, whole), String::new(), (s::ACTIVITY_PC_DEFERRED, s::ACTIVITY_PC_DEFERRED_HELP.t().into())),
        stat(stat_figure(pc.in_them, percent), String::new(), (s::ACTIVITY_PC_TIME, s::ACTIVITY_PC_TIME_HELP.t().into())),
    ]
}

/// What Explorer's row is called, and what it says to whoever points at its name, as PimpMyShell's part in it (its TAP) is just
/// then. `serving`: a daemon's running, and a TAP serves its pipe, which is the daemon's, as only one TAP at a time can. `taps`:
/// the TAPs Explorer has loaded, where they could be counted. Explorer keeps every one it has loaded till it exits, so there
/// can be several, all but one of them idle; and none in use with a TAP or two loaded, while no daemon's running, say.
pub fn explorer(serving: bool, taps: Option<pms::system::Taps>) -> (String, String) {
    use pms::lang::procs as p;
    let loaded = taps.map(|t| t.loaded);
    // A TAP serving where none's loaded is something else with its pipe's name: then none is ours.
    let in_use = serving && loaded != Some(0);
    let name = match (in_use, loaded) {
        (true, Some(n)) if n > 1 => p::EXPLORER_COPIES.with(&[("n", &n)]),
        (true, _) => p::EXPLORER.t().to_string(),
        (false, Some(1)) => p::EXPLORER_IDLE_ONE.t().to_string(),
        (false, Some(n)) if n > 1 => p::EXPLORER_IDLE.with(&[("n", &n)]),
        _ => "explorer.exe".to_string(),
    };
    let idle = (!in_use).then(|| p::EXPLORER_NO_TAP.t().to_string());
    let copies = taps.filter(|t| t.loaded > 1).map(|t| p::EXPLORER_COPIES_HELP.with(&[("n", &t.loaded), ("megabytes", &format!("{:.1}", t.bytes as f64 / 1_048_576.0))]));
    (name, [idle, copies].into_iter().flatten().collect::<Vec<_>>().join("\n\n"))
}

/// A process's share of the processors on a PC with both kinds of core (pms::cores), where it's two columns, the
/// performance cores' first: each one's heading, and the line that says what it is to whoever points at it.
pub const CORES: [(Id, Id); 2] = [(s::GENERAL_P_CORES, s::GENERAL_P_CORES_HELP), (s::GENERAL_E_CORES, s::GENERAL_E_CORES_HELP)];

/// A process's share of the processors, as a table has it: one figure, or the two it had on each kind of core.
#[derive(Clone, Debug, PartialEq)]
pub enum Cpu {
    One(String),
    Two(String, String),
}

/// A process's share of the processors as a table has it. It's two figures only where both are known (`split`, which there
/// is only on a PC with both kinds of core): otherwise the one there always was, across both columns where there are two,
/// and nothing at all for a process that's only just been seen.
pub fn cpu(cpu: Option<f32>, split: Option<pms::cores::Split>) -> Cpu {
    let share = |share: f32| format!("{share:.2}%");
    match (cpu, split) {
        (Some(_), Some(split)) => Cpu::Two(share(split.performance), share(split.efficient)),
        (cpu, _) => Cpu::One(cpu.map_or_else(String::new, share)),
    }
}

/// What's said under the processes of the two columns, on a PC where there are two: what they are; before that, when it's
/// only being tried (`PMS_HYBRID`), that it is, and what's shown instead. And where there are both kinds of core and
/// still one column, why. Nothing on any other PC.
pub fn cores_note(how: pms::cores::How) -> Vec<String> {
    use pms::cores::How;
    let counted = |text: Id, kinds: pms::cores::Kinds| text.with(&[("performance", &kinds.performance), ("efficient", &kinds.efficient)]);
    match how {
        How::Whole => Vec::new(),
        How::Untold(kinds) => vec![counted(s::GENERAL_CORES_UNTOLD, kinds)],
        How::Mixed(kinds) => vec![counted(s::GENERAL_CORES, kinds)],
        How::TryOut(kinds) => vec![s::GENERAL_CORES_TRY_OUT.t().to_string(), counted(s::GENERAL_CORES, kinds)],
    }
}

/// The small print for what floats behind the settings window (dollars.rs).
pub const LEGAL: &str = include_str!("legal.txt");

/// The speed demos known for the game in `iwad`, in map order, then by category.
pub fn demos_known(iwad: &std::path::Path) -> Vec<pms::demos::Demo> {
    let mut known = pms::demos::known(iwad);
    known.sort_by(|a, b| (&a.level, &a.category).cmp(&(&b.level, &b.category)));
    known
}

/// How far finding and checking demos has got, and how many are shown, of those that play, with `fired_at_least`.
pub fn demos_so_far(known: &[pms::demos::Demo], fired_at_least: u32) -> String {
    let checked = known.iter().filter(|d| d.checked).count();
    let plays = known.iter().filter(|d| d.plays).count();
    let shown = known.iter().filter(|d| pms::demos::shown(d, fired_at_least)).count();
    let waiting = known.len() - checked;
    if known.is_empty() {
        s::PIMPBOX_DEMOS_LOOKING.t().to_string()
    } else {
        s::PIMPBOX_DEMOS_SO_FAR.with(&[("plays", &plays), ("checked", &checked), ("waiting", &waiting), ("shown", &shown)])
    }
}

/// What the console's kept compiled, in a line: how many shaders, what they take up (in whole KB, and never none for some),
/// and when the newest was made, as Windows says a time where you are; or that there's nothing yet.
pub fn shaders_kept(kept: &pms::wads::Kept) -> String {
    let Some(when) = kept.newest_said().filter(|_| kept.shaders > 0) else { return s::CLEAR_SHADERS_NONE.t().to_string() };
    let kb = kept.bytes.div_ceil(1024);
    if kept.shaders == 1 {
        s::CLEAR_SHADERS_KEPT_ONE.with(&[("kb", &kb), ("when", &when)])
    } else {
        s::CLEAR_SHADERS_KEPT.with(&[("shaders", &kept.shaders), ("kb", &kb), ("when", &when)])
    }
}

/// A demo, as its map, category and time: E1M2 · UV Speed · 0:21.94.
pub fn demo_title(d: &pms::demos::Demo) -> String {
    format!("{} · {} · {}", d.level, d.category, d.time)
}

/// Who played it, and with what, and how much shooting there is in it.
pub fn demo_about(d: &pms::demos::Demo) -> String {
    s::PIMPBOX_DEMO_BY.with(&[("players", &d.players.join(", ")), ("engine", &d.engine), ("fired", &d.fired)])
}

/// Every program that does each use of the network, by its file name, and what it does of it: for the Network page, so that
/// what goes online is never only "PimpMyShell". A new use, or a new program doing one, goes here as well as in net::USES.
pub fn programs(what: pms::net::Use) -> &'static [(&'static str, Id, Agent)] {
    use pms::net::Use;
    match what {
        Use::Live => &[("pms-fetch.exe", s::NET_LIVE_FETCH, Agent::Ours)],
        Use::Streams | Use::Video => &[
            ("python.exe", s::NET_STREAMS_STREAMLINK, Agent::Streamlink),
            ("pms-fetch.exe", s::NET_STREAMS_FETCH, Agent::Ours),
            ("pms-twatch.exe", s::NET_STREAMS_TWATCH, Agent::Player),
            ("pms-fetch.exe", s::NET_RELAY, Agent::None),
        ],
        Use::Updates => &[("pms-fetch.exe", s::NET_UPDATES_FETCH, Agent::Ours)],
        Use::Downloads => &[("pms-fetch.exe", s::NET_DOWNLOADS_FETCH, Agent::Ours)],
        Use::Iss => &[("pms-fetch.exe", s::NET_ISS_FETCH, Agent::Ours)],
        Use::Weather => &[("pms-fetch.exe", s::NET_WEATHER_FETCH, Agent::Ours)],
        Use::Clouds => &[("pms-fetch.exe", s::NET_CLOUDS_FETCH, Agent::Ours)],
    }
}

/// What a program says it is to the servers it asks, its User-Agent: whose it is to say.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Agent {
    /// PimpMyShell's own requests (pms-fetch): its name and version.
    Ours,
    /// Streamlink's own: a browser's, which it says without being told to.
    Streamlink,
    /// The Twatch TV player: its own fetching, and Windows' player where that plays instead.
    Player,
    /// It asks nothing over HTTP itself.
    None,
}

/// The line under what a program does, on the Network page: the User-Agent it sends, word for word where that's ours to know.
pub fn agent(agent: Agent) -> String {
    match agent {
        Agent::Ours => s::NET_AGENT.with(&[("agent", &pms::fetch::agent())]),
        Agent::Streamlink => match pms::streamlink::agent() {
            Some(agent) => s::NET_AGENT_STREAMLINK.with(&[("agent", &agent)]),
            None => s::NET_AGENT_STREAMLINK_UNREAD.t().to_string(),
        },
        Agent::Player => s::NET_AGENT_PLAYER.with(&[("agent", &pms::net::PLAYER_AGENT)]),
        Agent::None => s::NET_AGENT_NONE.t().to_string(),
    }
}

/// Choices: each value as the file has it, and what the window calls it.
pub const THEMES: &[(&str, Id)] = &[("auto", s::THEMES_AUTO), ("dark", s::THEMES_DARK), ("light", s::THEMES_LIGHT)];
pub const HEIGHTS: &[(&str, Id)] = &[("compact", s::HEIGHTS_COMPACT), ("tall", s::HEIGHTS_TALL), ("full", s::HEIGHTS_FULL)];
pub const CHANNELS: &[(&str, Id)] = &[("stable", s::CHANNELS_STABLE), ("latest", s::CHANNELS_LATEST)];
pub const CLEAR_SHADERS: (Id, Id) = (s::CLEAR_SHADERS, s::CLEAR_SHADERS_ABOUT);
pub const CLEAR_SHADERS_ASK: Id = s::CLEAR_SHADERS_ASK;
pub const DEMOS_WHEN: &[(&str, Id)] = &[("console", s::DEMOS_WHEN_CONSOLE), ("always", s::DEMOS_WHEN_ALWAYS)];
pub const CONSOLE_VIDEO: &[(&str, Id)] = &[("480p", s::CONSOLE_VIDEO_480P), ("720p", s::CONSOLE_VIDEO_720P), ("1080i", s::CONSOLE_VIDEO_1080I)];
pub const TOAST_STYLES: &[(&str, Id)] = &[("standard", s::TOAST_STYLES_STANDARD), ("pimped", s::TOAST_STYLES_PIMPED)];
pub const TOAST_POSITIONS: &[(&str, Id)] = &[("clock", s::TOAST_POSITIONS_CLOCK), ("tray", s::TOAST_POSITIONS_TRAY), ("tv", s::TOAST_POSITIONS_TV), ("mic", s::TOAST_POSITIONS_MIC)];
pub const CONFIRMS: &[(&str, Id)] = &[("card", s::CONFIRMS_CARD), ("window", s::CONFIRMS_WINDOW), ("off", s::CONFIRMS_OFF)];
pub const SOURCES: &[(&str, Id)] = &[("windows", s::SOURCES_WINDOWS), ("database", s::SOURCES_DATABASE)];
pub const RINGS: &[(&str, Id)] = &[("some", s::RINGS_SOME), ("many", s::RINGS_MANY), ("off", s::RINGS_OFF)];
pub const PTV_STYLES: &[(&str, Id)] = &[("space", s::PTV_STYLES_SPACE), ("same", s::PTV_STYLES_SAME), ("pimped", s::PTV_STYLES_PIMPED)];
pub const MIC_POSITIONS: &[(&str, Id)] = &[("tray", s::MIC_POSITIONS_TRAY), ("start", s::MIC_POSITIONS_START)];
pub const STYLES: &[(&str, Id)] = &[
    ("history", s::STYLES_HISTORY),
    ("bar", s::STYLES_BAR),
    ("pie", s::STYLES_PIE),
    ("bars", s::STYLES_BARS),
    ("cores", s::STYLES_CORES),
    ("engines", s::STYLES_ENGINES),
    ("disks", s::STYLES_DISKS),
    ("nics", s::STYLES_NICS),
];
pub const UNITS: &[(&str, Id)] = &[("", s::UNITS_NONE), ("%", s::UNITS_PERCENT), ("bytes", s::UNITS_BYTES), ("bytes/s", s::UNITS_BYTES_S), ("bits/s", s::UNITS_BITS_S)];
pub const GLOWS: &[(&str, Id)] = &[("level", s::GLOWS_LEVEL), ("heat", s::GLOWS_HEAT), ("off", s::GLOWS_OFF)];
pub const KERNELS: &[(&str, Id)] = &[("bottom", s::KERNELS_BOTTOM), ("top", s::KERNELS_TOP)];
pub const VENDOR_LABELS: &[(&str, Id)] = &[("short", s::VENDOR_LABELS_SHORT), ("ticker", s::VENDOR_LABELS_TICKER)];
pub const INSIDE: &[(&str, Id)] = &[("never", s::INSIDE_NEVER), ("auto", s::INSIDE_AUTO), ("always", s::INSIDE_ALWAYS)];
pub const TIME_AXES: &[(&str, Id)] = &[("log", s::TIME_AXES_LOG), ("linear", s::TIME_AXES_LINEAR)];
pub const AGGS: &[(&str, Id)] = &[("sum", s::AGGS_SUM), ("max", s::AGGS_MAX), ("min", s::AGGS_MIN), ("avg", s::AGGS_AVG), ("engine", s::AGGS_ENGINE)];

/// Pages: title, and what's on them.
pub const GENERAL: (Id, Id) = (s::GENERAL, s::GENERAL_ABOUT);
pub const METERS: (Id, Id) = (s::METERS, s::METERS_ABOUT);
/// When PimpMyShell gets out of the way, and what it does by itself.
pub const POWER: (Id, Id) = (s::POWER, s::POWER_ABOUT);
pub const POWER_BY_ITSELF: Id = s::POWER_BY_ITSELF;
/// Under Twatch TV's settings: where its pictures went.
pub const TWATCH_POWER: Id = s::TWATCH_POWER;
/// The logs' page.
pub const LOGS: (Id, Id) = (s::LOGS, s::LOGS_ABOUT);
/// The page of what's along the taskbar, and its notes.
pub const WIDGETS: (Id, Id) = (s::WIDGETS, s::WIDGETS_ABOUT);
pub const WIDGET_MIC_FIRST: Id = s::WIDGET_MIC_FIRST;
pub const WIDGET_MIC_LAST: Id = s::WIDGET_MIC_LAST;
pub const WIDGETS_NONE: Id = s::WIDGETS_NONE;
pub const WIDGETS_NO_MIC: Id = s::WIDGETS_NO_MIC;
/// A program of PimpMyShell's (`file`) isn't where the rest are.
pub fn part_missing(file: &str) -> String {
    let dir = pms::parts::path(file).and_then(|p| p.parent().map(pms::shown)).unwrap_or_default();
    s::PART_MISSING.with(&[("dir", &dir), ("so", &pms::parts::without(file))])
}
/// Under the list of what's in the taskbar.
pub const ORDER_NOTE: Id = s::ORDER_NOTE;
pub const COUNTERS: (Id, Id) = (s::COUNTERS, s::COUNTERS_ABOUT);
pub const LOOK: (Id, Id) = (s::LOOK, s::LOOK_ABOUT);
pub const TV: (Id, Id) = (s::TV, s::TV_ABOUT);
pub const TV_HELP: Id = s::TV_HELP;
pub const PIMPBOX: (Id, Id) = (s::PIMPBOX, s::PIMPBOX_ABOUT);
/// The PIMPBOX's games' pages, under its own.
pub const POOM: (Id, Id) = (s::POOM, s::POOM_ABOUT);
pub const ROCK: (Id, Id) = (s::ROCK, s::ROCK_ABOUT);
/// Each of them by the id the settings know it by (pms::config::PIMPBOX_GAMES), in the console's order.
pub const GAMES: [(&str, (Id, Id)); 2] = [("poom", POOM), ("rock", ROCK)];

/// ROCK drawing in software, since when, as Windows says a time where you are, and until when: the console starting again, after one
/// fall, or a time at the latest, after two within a week; and, where the card fell over in ROCK's sandbox, that switching it off
/// tries the card outside one.
pub fn rock_software(f: &pms::rock::Fallback) -> String {
    let said = |at: std::time::SystemTime| pms::local_time(at.duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()));
    let (since, until) = (said(f.since), said(f.until));
    let text = match (f.once, f.sandboxed) {
        (true, false) => s::ROCK_SOFTWARE_ONCE,
        (true, true) => s::ROCK_SOFTWARE_ONCE_SANDBOXED,
        (false, false) => s::ROCK_SOFTWARE,
        (false, true) => s::ROCK_SOFTWARE_SANDBOXED,
    };
    text.with(&[("since", &since), ("until", &until)])
}

/// What the PIMPBOX's game `id` (pms::config::PIMPBOX_GAMES) is, and whether there's anything of it here yet: on the PIMPBOX's page,
/// beside the way to its own.
pub fn game_has(id: &str) -> String {
    let here = crate::model::game_here(id);
    match id {
        "poom" if here => s::PIMPBOX_POOM_SHORT.t().to_string(),
        "poom" => s::PIMPBOX_POOM_NONE.t().to_string(),
        "rock" if here => s::PIMPBOX_ROCK_SHORT.t().to_string(),
        "rock" => s::PIMPBOX_ROCK_NONE.t().to_string(),
        other => other.to_string(),
    }
}
pub const NUMBER_ONE: (Id, Id) = (s::NUMBER_ONE, s::NUMBER_ONE_ABOUT);
pub const THC: (Id, Id) = (s::THC, s::THC_ABOUT);
pub const P_AND_D: (Id, Id) = (s::P_AND_D, s::P_AND_D_ABOUT);
pub const PIMPBOX_HELP: Id = s::PIMPBOX_HELP;
/// Where the order of what's in the taskbar is changed, for the pages of what's in it.
pub const ORDER_HINT: Id = s::ORDER_HINT;
pub const TWATCH: (Id, Id) = (s::TWATCH, s::TWATCH_ABOUT);
pub const TWATCH_FAVORITES: Id = s::TWATCH_FAVORITES;
/// And how the list is put in order, where it can be dragged.
pub const TWATCH_DRAG: Id = s::TWATCH_DRAG;
pub const TWATCH_AS_TEXT: Id = s::TWATCH_AS_TEXT;
pub const TWATCH_HIGHER: [(&str, Id); 2] = [("switch", s::TWATCH_HIGHER_SWITCH), ("stay", s::TWATCH_HIGHER_STAY)];
pub const TWATCH_CHECKS: [(&str, Id); 6] = [("60", s::TWATCH_CHECKS_60), ("120", s::TWATCH_CHECKS_120), ("300", s::TWATCH_CHECKS_300), ("600", s::TWATCH_CHECKS_600), ("900", s::TWATCH_CHECKS_900), ("1800", s::TWATCH_CHECKS_1800)];
pub const TWATCH_CHECK_EXTRAS: [(&str, Id); 5] = [("0", s::TWATCH_CHECK_EXTRAS_0), ("60", s::TWATCH_CHECK_EXTRAS_60), ("120", s::TWATCH_CHECK_EXTRAS_120), ("300", s::TWATCH_CHECK_EXTRAS_300), ("600", s::TWATCH_CHECK_EXTRAS_600)];
pub const TWATCH_QUALITIES: [(&str, Id); 6] = [("1080p60", s::TWATCH_QUALITIES_1080P60), ("720p60", s::TWATCH_QUALITIES_720P60), ("720p", s::TWATCH_QUALITIES_720P), ("480p", s::TWATCH_QUALITIES_480P), ("360p", s::TWATCH_QUALITIES_360P), ("160p", s::TWATCH_QUALITIES_160P)];
/// What Twaterama raises the streams to at the least (pms::config::TWATERAMA_QUALITIES): always sixty frames a second.
pub const TWATCH_TWATERAMA_QUALITIES: [(&str, Id); 2] = [("1080p60", s::TWATCH_QUALITIES_1080P60), ("720p60", s::TWATCH_QUALITIES_720P60)];
/// How Twaterama first shows the TVs, as the settings name the ways.
pub const TWATCH_TWATERAMA_VIEWS: [(&str, Id); 4] = [("row", s::TWATCH_TWATERAMA_VIEWS_ROW), ("grid", s::TWATCH_TWATERAMA_VIEWS_GRID), ("mosaic", s::TWATCH_TWATERAMA_VIEWS_MOSAIC), ("float", s::TWATCH_TWATERAMA_VIEWS_FLOAT)];
pub const TWATCH_FRAME_RATES: [(&str, Id); 3] = [("0", s::TWATCH_FRAME_RATES_0), ("30", s::TWATCH_FRAME_RATES_30), ("15", s::TWATCH_FRAME_RATES_15)];
/// When the PIMPBOX is in efficiency mode.
pub const EFFICIENCY_PIMPBOX: [(&str, Id); 3] = [("closed", s::EFFICIENCY_PIMPBOX_CLOSED), ("always", s::EFFICIENCY_PIMPBOX_ALWAYS), ("never", s::EFFICIENCY_PIMPBOX_NEVER)];
/// The TV's channels, as the settings name them.
pub const TV_CHANNELS: [(&str, Id); 10] = [("1295", s::TV_CHANNELS_1295), ("1", s::TV_CHANNELS_1), ("2", s::TV_CHANNELS_2), ("3", s::TV_CHANNELS_3), ("4", s::TV_CHANNELS_4), ("5", s::TV_CHANNELS_5), ("37", s::TV_CHANNELS_37), ("99", s::TV_CHANNELS_99), ("304", s::TV_CHANNELS_304), ("401", s::TV_CHANNELS_401)];
/// How often PTV's bumps come (pms::iss::BUMPS).
pub const ISS_BUMPS: [(&str, Id); 3] = [("often", s::ISS_BUMPS_OFTEN), ("quarterly", s::ISS_BUMPS_QUARTERLY), ("off", s::ISS_BUMPS_OFF)];
/// The heading over Number One's settings, on the TV page.
pub const TV_NUMBER_ONE: Id = s::TV_NUMBER_ONE;
/// THC's weather, on the TV page: its group, its units (as the file has them: config::THC_UNITS), and the credit Open-Meteo's
/// licence asks for, with a link to it, and to the licence.
pub const TV_THC: Id = s::TV_THC;
pub const THC_UNITS: [(&str, Id); 3] = [("auto", s::THC_UNITS_AUTO), ("imperial", s::THC_UNITS_IMPERIAL), ("metric", s::THC_UNITS_METRIC)];
/// The Media Pimper's signals, on the TV page (as the file has them: config::PIMPER_SIGNALS).
pub const PIMPER_SIGNALS: [(&str, Id); 5] = [("subtle", s::PIMPER_SIGNAL_SUBTLE), ("notch", s::PIMPER_SIGNAL_NOTCH), ("notch_comb", s::PIMPER_SIGNAL_NOTCH_COMB), ("old_tuner", s::PIMPER_SIGNAL_OLD_TUNER), ("comb", s::PIMPER_SIGNAL_COMB)];
pub const THC_CREDIT: (Id, &str) = (s::THC_CREDIT, "https://open-meteo.com/");
pub const CC_BY: (&str, &str) = ("CC BY 4.0", "https://creativecommons.org/licenses/by/4.0/");

/// A place the geocoder found, as it's listed to choose from: where it is (its region and country, as there are) and its
/// coordinates, to tell one Springfield from another.
pub fn place_found(f: &pms::weather::Found) -> String {
    let at: Vec<&str> = [f.region.as_str(), f.country.as_str()].into_iter().filter(|p| !p.is_empty()).collect();
    s::THC_MATCH.with(&[("where", &at.join(", ")), ("latitude", &format!("{:.2}", f.latitude)), ("longitude", &format!("{:.2}", f.longitude))])
}

/// The place chosen, as it's said: its name, country and coordinates.
pub fn place_chosen(p: &pms::weather::place::Place) -> String {
    let place: Vec<&str> = [p.name.as_str(), p.country.as_str()].into_iter().filter(|p| !p.is_empty()).collect();
    s::THC_PLACE_SET.with(&[("place", &place.join(", ")), ("latitude", &format!("{:.2}", p.latitude)), ("longitude", &format!("{:.2}", p.longitude))])
}
pub const TWATCH_MEDIA_CONTROLS: [(&str, Id); 3] = [("never", s::TWATCH_MEDIA_CONTROLS_NEVER), ("unmuted", s::TWATCH_MEDIA_CONTROLS_UNMUTED), ("playing", s::TWATCH_MEDIA_CONTROLS_PLAYING)];
/// Above the Twatch TV page while there are favorites, video is wanted, and Streamlink isn't here.
pub const TWATCH_NO_STREAMLINK: (Id, Id) = (s::TWATCH_NO_STREAMLINK, s::TWATCH_NO_STREAMLINK_ABOUT);
pub const TWATCH_PICTURES: [(&str, Id); 4] = [("never", s::TWATCH_PICTURES_NEVER), ("initial", s::TWATCH_PICTURES_INITIAL), ("low_memory", s::TWATCH_PICTURES_LOW_MEMORY), ("always", s::TWATCH_PICTURES_ALWAYS)];
pub const RESET_ALL: (Id, Id) = (s::RESET_ALL, s::RESET_ALL_ABOUT);
pub const RESET_ALL_ASK: Id = s::RESET_ALL_ASK;
pub const TWATCH_NETWORK: Id = s::TWATCH_NETWORK;
pub const TWATCH_NOTICE: Id = s::TWATCH_NOTICE;
pub const NETWORK: (Id, Id) = (s::NETWORK, s::NETWORK_ABOUT);
pub const PROXY: (Id, Id) = (s::PROXY, s::PROXY_ABOUT);
pub const PROXY_ISOLATE: (Id, Id) = (s::PROXY_ISOLATE, s::PROXY_ISOLATE_ABOUT);
/// What a proxy here can't promise, and what can.
pub const PROXY_LIMITS: Id = s::PROXY_LIMITS;
/// The network settings' file won't load.
pub const NETWORK_UNREAD: Id = s::NETWORK_UNREAD;

/// A proxy is set, and nothing goes through it.
pub const PROXY_UNUSED: (Id, Id) = (s::PROXY_UNUSED, s::PROXY_UNUSED_ABOUT);
pub const PROXY_STRICT: Id = s::PROXY_STRICT;
pub const NETWORK_ELSE: Id = s::NETWORK_ELSE;
pub const HOTMIC: (Id, Id) = (s::HOTMIC, s::HOTMIC_ABOUT);
pub const TOASTS: (Id, Id) = (s::TOASTS, s::TOASTS_ABOUT);
/// The buttons that show a sample of each kind of card in the taskbar: their row's title and description, and what each says
/// (the plain and the gold one as the card styles are called).
pub const TOASTS_TEST: (Id, Id) = (s::TOASTS_TEST, s::TOASTS_TEST_HELP);
pub const SAMPLE_CARDS: &[(pms::notices::Sample, Id)] = &[
    (pms::notices::Sample::Standard, s::TOAST_STYLES_STANDARD),
    (pms::notices::Sample::Pimped, s::TOAST_STYLES_PIMPED),
    (pms::notices::Sample::Went, s::TOASTS_TEST_WENT),
    (pms::notices::Sample::Flushed, s::TOASTS_TEST_FLUSHED),
    (pms::notices::Sample::Over, s::TOASTS_TEST_OVER),
];

#[cfg(test)]
mod tests {
    use super::*;

    /// UTF-8 read as Windows-1252 and saved again turns a middle dot, a bullet or a dash into pairs of odd letters. It still
    /// builds and runs, so nothing else would notice. (The pairs are spelled out by code point, or this file would trip.)
    #[test]
    fn no_garbled_text() {
        let garbled = [['\u{c2}', '\u{b7}'], ['\u{e2}', '\u{2014}'], ['\u{e2}', '\u{20ac}'], ['\u{c3}', '\u{a9}']].map(|p| p.iter().collect::<String>());
        let sources = [
            ("main.rs", include_str!("main.rs")),
            ("winui.rs", include_str!("winui.rs")),
            ("model.rs", include_str!("model.rs")),
            ("copy.rs", include_str!("copy.rs")),
            ("dollars.rs", include_str!("dollars.rs")),
            ("tooltip.rs", include_str!("../../pms-tap/src/tooltip.rs")),
            ("meters.rs", include_str!("../../pms-tap/src/meters.rs")),
            ("toast.rs", include_str!("../../pms-tap/src/toast.rs")),
            ("daemon meters.rs", include_str!("../../pms/src/meters.rs")),
            ("notices.rs", include_str!("../../pms/src/notices.rs")),
            ("tray.rs", include_str!("../../pms/src/tray.rs")),
        ];
        for (name, text) in sources {
            for g in &garbled {
                assert!(!text.contains(g.as_str()), "{name} has garbled text: {g}");
            }
        }
    }

    #[test]
    fn every_kind_of_card_has_a_button_to_try_it() {
        let buttons: Vec<_> = SAMPLE_CARDS.iter().map(|(kind, _)| *kind).collect();
        assert_eq!(buttons, pms::notices::Sample::ALL);
        let mut labels: Vec<&str> = SAMPLE_CARDS.iter().map(|(_, label)| label.t()).collect();
        labels.sort();
        labels.dedup();
        assert_eq!(labels.len(), SAMPLE_CARDS.len(), "no two say the same");
        let (title, desc) = TOASTS_TEST;
        assert!(!title.t().ends_with('.') && !desc.t().ends_with('.'));
    }

    #[test]
    fn what_the_console_keeps_compiled_is_said_in_a_line() {
        use pms::wads::Kept;
        // Nothing, with no folder or an empty one; then how many, how big (a part of a KB is a KB) and since when.
        let none = shaders_kept(&Kept::default());
        assert_eq!(none, shaders_kept(&Kept { folder: true, ..Kept::default() }));
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
        let one = shaders_kept(&Kept { folder: true, shaders: 1, bytes: 2049, newest: Some(now) });
        let three = shaders_kept(&Kept { folder: true, shaders: 3, bytes: 300_000, newest: Some(now) });
        assert!(one != none && one.contains('1') && one.contains("3 KB"), "{one}");
        assert!(three.contains('3') && three.contains("293 KB") && three != one, "{three}");
        for said in [&none, &one, &three] {
            assert!(!said.contains('{') && !said.ends_with('.'), "{said}");
        }
    }

    #[test]
    fn a_figure_windows_would_not_give_is_a_dash() {
        use pms::activity::{PcRates, Rate, Rates, ThreadRates};
        let rates = Rates { woken: Rate::Is(1423.74), kernel: Rate::Soon, asked: Rate::Is(0.0), jobs: Rate::Unknown, drawing: Rate::Unknown, waits: Rate::Unknown, frames: Rate::Unknown };
        // Known, not yet known (nothing), nought (which is a figure), and what Windows wouldn't say: never a nought for that.
        assert_eq!(activity_row(Some(1.5), &rates), ["1.50%", "1423.7", "", "0.0", NO_SAYING, NO_SAYING]);
        assert_eq!(activity_row(None, &Rates::SOON), ["", "", "", "", "", ""]);
        assert_eq!(activity_kinds(&rates), None);
        let busy = Rates { jobs: Rate::Is(1400.0), drawing: Rate::Is(670.5), waits: Rate::Is(700.0), frames: Rate::Is(30.04), kernel: Rate::Is(0.256), ..rates };
        assert_eq!(activity_row(Some(1.5), &busy)[2..], ["0.26%", "0.0", "1400.0", "30.0"]);
        let kinds = activity_kinds(&busy).expect("kinds");
        assert!(kinds.contains("670.5") && kinds.contains("700.0") && kinds.contains("30.0") && !kinds.contains('{'), "{kinds}");
        assert_eq!(activity_kinds(&Rates { jobs: Rate::Is(0.0), ..busy }), None, "nothing to split");
        assert_eq!(activity_thread_row(&ThreadRates { woken: Rate::Is(80.0), cpu: Rate::Unknown }), [NO_SAYING, "80.0", "", "", "", ""]);
        // The whole PC's tiles: counts as wholes with their thousands marked, a share to a place under ten; a dash for what
        // Windows wouldn't say, nothing for what's still being counted; and the display's rate only where Windows says it.
        let [frames, interrupts, deferred, time] = activity_pc(&PcRates { frames: Rate::Is(140.04), refresh: Some(239.76), interrupts: Rate::Is(28_096.4), deferred: Rate::Unknown, in_them: Rate::Soon });
        assert_eq!((frames.figure.as_str(), interrupts.figure.as_str(), deferred.figure.as_str(), time.figure.as_str()), ("140", "28,096", NO_SAYING, ""));
        assert!(frames.unit.contains("240") && frames.help.contains("240"), "{frames:?}");
        let [frames, .., time] = activity_pc(&PcRates { frames: Rate::Unknown, refresh: None, interrupts: Rate::Soon, deferred: Rate::Soon, in_them: Rate::Is(5.94) });
        assert!(frames.figure == NO_SAYING && frames.unit.is_empty() && !frames.help.contains("240"), "{frames:?}");
        assert_eq!(time.figure, "5.9%");
        for stat in [frames, time] {
            assert!(!stat.label.is_empty() && !stat.label.ends_with('.') && stat.help.ends_with('.') && !stat.help.contains('{'), "{stat:?}");
        }
        // Every column has a heading and a line of its own, which says what it is in a sentence or more.
        for (heading, help) in ACTIVITY_COLUMNS {
            assert!(!heading.t().is_empty() && !heading.t().ends_with('.') && help.t().ends_with('.') && help.t().len() > 40, "{}", heading.t());
        }
        assert!(ACTIVITY_COLUMNS[ACTIVITY_GPU_JOBS].0 == s::ACTIVITY_GPU_JOBS);
    }

    #[test]
    fn counts_read_as_people_read_them() {
        assert_eq!([0.0, 0.4, 7.0, 140.04, 999.5, 1000.0, 28_096.4, 1_234_567.0].map(whole), ["0", "0", "7", "140", "1,000", "1,000", "28,096", "1,234,567"]);
        assert_eq!(whole(-3.0), "0");
        assert_eq!([0.0, 5.94, 9.94, 9.96, 17.4].map(percent), ["0.0%", "5.9%", "9.9%", "10%", "17%"]);
    }

    /// Explorer's row says PimpMyShell's TAP is in it only while it is, and how many copies it has where that's more than one.
    #[test]
    fn explorer_says_what_is_in_it() {
        use pms::system::Taps;
        let taps = |loaded: usize| Some(Taps { loaded, bytes: (loaded as u64 * 3) << 20 });
        let named = |serving: bool, taps: Option<Taps>| explorer(serving, taps).0;
        let diddled = pms::lang::procs::EXPLORER.t();
        // In use: one copy, or copies that couldn't be counted, is the TAP; more than one is said, with the one in use.
        assert_eq!(named(true, taps(1)), diddled);
        assert_eq!(named(true, None), diddled);
        let three = named(true, taps(3));
        assert!(three != diddled && three.contains('3') && three.contains('1') && !three.contains('{'), "{three}");
        // Not in use: plain where nothing's loaded or nothing's known; idle copies said as idle.
        assert_eq!(named(false, taps(0)), "explorer.exe");
        assert_eq!(named(false, None), "explorer.exe");
        assert_eq!(named(true, taps(0)), "explorer.exe", "a pipe with nothing of ours loaded isn't ours");
        let one = named(false, taps(1));
        let two = named(false, taps(2));
        assert!(one != diddled && one.contains('1') && two.contains('2') && one != two && !two.contains('{'), "{one} / {two}");
        // What it says to whoever points: nothing for one copy in use; why the TAP isn't working where it isn't; and why there
        // are copies, how much they take and what clears them, where there's more than one.
        assert_eq!(explorer(true, taps(1)).1, "");
        let (_, idle) = explorer(false, taps(0));
        assert!(!idle.is_empty() && idle.ends_with('.'), "{idle}");
        let (_, copies) = explorer(true, taps(3));
        assert!(copies.contains('3') && copies.contains("9.0") && copies.ends_with('.') && !copies.contains('{'), "{copies}");
        let (_, both) = explorer(false, taps(2));
        assert!(both.starts_with(&idle) && both.contains("6.0"), "{both}");
    }

    #[test]
    fn a_share_is_two_figures_only_where_both_are_known() {
        use pms::cores::{How, Kinds, Split};
        // One figure, as on any PC; and nothing for a process that's only just been seen.
        assert_eq!(cpu(Some(1.5), None), Cpu::One("1.50%".into()));
        assert_eq!(cpu(None, None), Cpu::One(String::new()));
        assert_eq!(cpu(None, Some(Split { performance: 1.0, efficient: 2.0 })), Cpu::One(String::new()));
        // Two, the performance cores' first; and none of one is a figure like any other.
        assert_eq!(cpu(Some(1.5), Some(Split { performance: 0.25, efficient: 1.25 })), Cpu::Two("0.25%".into(), "1.25%".into()));
        assert_eq!(cpu(Some(0.004), Some(Split { performance: 0.0, efficient: 0.004 })), Cpu::Two("0.00%".into(), "0.00%".into()));
        // Under the table: nothing where the cores are alike; how many of each where they aren't; and a try-out says it is one first.
        let kinds = Kinds { performance: 8, efficient: 4 };
        assert!(cores_note(How::Whole).is_empty());
        for (how, lines) in [(How::Mixed(kinds), 1), (How::Untold(kinds), 1), (How::TryOut(kinds), 2)] {
            let note = cores_note(how);
            assert!(note.len() == lines && note.iter().all(|line| !line.contains('{') && line.ends_with('.')), "{note:?}");
            assert!(note.last().unwrap().contains('8') && note.last().unwrap().contains('4'), "{note:?}");
        }
        assert!(cores_note(How::TryOut(kinds))[0].contains("PMS_HYBRID") && cores_note(How::TryOut(kinds))[1] == cores_note(How::Mixed(kinds))[0]);
        for (heading, help) in CORES {
            assert!(!heading.t().is_empty() && !heading.t().ends_with('.') && help.t().ends_with('.') && help.t().len() > 40, "{}", heading.t());
        }
    }

    #[test]
    fn rock_in_software_says_since_when_and_till_when_and_its_sandbox_if_it_was_in_one() {
        let at = |unix: u64| std::time::UNIX_EPOCH + std::time::Duration::from_secs(unix);
        // A fall three days ago, its week ending in four: as one really is while it's said, and neither ever today (a time today is
        // said without its date, which the other's could have in it).
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
        let since = now - 3 * 24 * 3600;
        let until = since + 7 * 24 * 3600;
        let f = pms::rock::Fallback { since: at(since), until: at(until), once: false, sandboxed: false, why: "an access violation".into() };
        let plain = rock_software(&f);
        assert!(plain.contains(&pms::local_time(since)) && plain.contains(&pms::local_time(until)), "{plain}");
        assert!(!plain.contains("access violation"), "why is the console's English, for the tooltip");
        let boxed = rock_software(&pms::rock::Fallback { sandboxed: true, ..f.clone() });
        assert!(boxed != plain && boxed.contains(&pms::local_time(since)) && boxed.contains(&pms::local_time(until)), "{boxed}");
        // After one fall, until the console starts again: no time it's tried by.
        let once = rock_software(&pms::rock::Fallback { once: true, ..f.clone() });
        let once_boxed = rock_software(&pms::rock::Fallback { once: true, sandboxed: true, ..f });
        for said in [&once, &once_boxed] {
            assert!(said.contains(&pms::local_time(since)) && !said.contains(&pms::local_time(until)) && !said.contains('{'), "{said}");
        }
        assert!(once != plain && once_boxed != once && once_boxed.len() > once.len());
    }

    #[test]
    fn keys_and_style() {
        assert_eq!(key("interval_ms"), "interval_ms");
        assert_eq!(key("meter.names.disks"), "[[meter]] names");
        assert_eq!(key("start_glow.hover_ms"), "[start_glow] hover_ms");
        assert_eq!(key("iss.online"), "[iss] online");
        assert_eq!(key("look.tint"), "[backdrop] tint");
        assert_eq!(key("look.light.grain"), "[backdrop.light] grain");
        assert_eq!(key("counter.agg"), "[counters] agg");
        assert_eq!(setting("look.light.tint"), setting("look.tint"));
        // The PIMPBOX's own and POOM's, a table in a table among them; and each still known by its name from before 0.1.11.
        assert_eq!(key("pimpbox.attract_games"), "[pimpbox] attract_games");
        assert_eq!(key("poom.demos"), "[poom] demos");
        assert_eq!(key("poom.archive.at_once"), "[poom.archive] at_once");
        assert_eq!(key("pimpbox.attract_round.rock"), "[pimpbox.attract_round] rock");
        assert_eq!(key("smart_o_matic.seconds"), "[smart_o_matic] seconds");
        assert_eq!(key("smart_o_matic.seconds.304"), "[smart_o_matic.seconds] 304");
        // A channel's own stay is called what the channel is, and one there isn't by its number.
        assert_eq!(setting("smart_o_matic.seconds.304"), (s::TV_CHANNELS_304.t(), s::SMART_O_MATIC_SECONDS_HELP.t()));
        assert_eq!(setting("smart_o_matic.seconds.98").0, "98");
        for (new, old) in [("pimpbox.autostart", "console_autostart"), ("pimpbox.video", "console_video"), ("poom.demos", "console_demos"), ("poom.archive.when", "demos.when"), ("poom.archive.fired_at_least", "demos.fired_at_least")] {
            assert_eq!(setting(new), setting(old), "{new}");
        }
        // Every game has a page, a name, and a box in ATTRACT, in the console's order.
        assert_eq!(GAMES.map(|(id, _)| id), pms::config::PIMPBOX_GAMES);
        // Titles are sentence case without a period; descriptions don't end in one either (they're fragments, or
        // end with a fragment).
        for id in ["theme", "update_check", "update_itself", "meter.show_when", "hotmic.broad_ms", "toasts.ignore", "look.tint", "pimpbox.attract", "pimpbox.attract_games", "pimpbox.attract_round.poom", "pimpbox.attract_round.rock", "poom.archive.when", "smart_o_matic.wait_for_the_end", "smart_o_matic.extra_percent", "smart_o_matic.seconds"] {
            let (title, desc) = setting(id);
            assert!(!title.ends_with('.') && !desc.ends_with('.'), "{id}");
            assert!(title.chars().next().is_some_and(char::is_uppercase), "{id}");
        }
    }
}
